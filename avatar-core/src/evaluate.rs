//! One avatar's frame, evaluated in VRChat's order: the animator, the constraints that read nothing a PhysBone
//! moves, PhysBones, the constraints that do, then contacts. Receiver and PhysBone parameters reach the next frame's
//! animator. A runtime drives an [`Evaluator`] and applies its [`Output`]; it composes none of these itself.

use glam::{Quat, Vec3};

use crate::animator::motion::{axis_index, unit, Target};
use crate::animator::Animator;
use crate::constraints::{Constraints, Scene};
use crate::contacts::{Contacts, Sender};
use crate::humanoid::{muscle_names, Body, Human};
use crate::particles::Particles;
use crate::physbones::{Error, Frame, HandCollider, Motion, Nodes, PhysBones, Toucher, Transform, STEP};
use crate::sps::{Bend, Plug, Socket, Sps};
use crate::Avatar;

/// What the host gives each frame.
pub struct Input<'a> {
    /// Seconds since the last frame, by which PhysBones and contacts advance, and under [`Evaluator::evaluate`] the
    /// animator too, which does not on a frame with none.
    pub dt: f32,
    /// The avatar root in the world. Only particle systems read its scale, which they simulate under; the root node's
    /// local scale is the avatar's.
    pub root: Transform,
    /// Poses the host sets after animation and before dynamics, in the avatar's root space: tracked or IK-solved
    /// bones.
    pub poses: &'a [(usize, Transform)],
    /// Poses that replace what PhysBones leave and hold through the constraints solved after them, in the avatar's
    /// root space: a replay of recorded dynamics. A runtime passes none.
    pub held: &'a [(usize, Transform)],
    /// Contact senders outside the avatar: other avatars' and the hands'.
    pub senders: &'a [Sender],
    /// Other avatars' hand and finger colliders, each from its own avatar's [`Evaluator::hands`]; never this one's own,
    /// which it already holds.
    pub hands: &'a [HandCollider],
    /// Other avatars' sockets, each from its own avatar's [`Evaluator::sockets`]; never this one's own.
    pub sockets: &'a [Socket],
}

/// What animation leaves, given by a host that does not run the core's animator on this avatar.
pub struct Animated<'a> {
    /// Every node's local pose; one animation does not set stands where the last frame's output left it.
    pub locals: &'a [Transform],
    /// Every node's own active flag.
    pub active: &'a [bool],
    /// Every PhysBone's enabled flag.
    pub physbones: &'a [bool],
    /// The constraint and contact fields animation sets.
    pub fields: &'a [(Field, f32)],
    /// Whether animation set each node's local pose this frame.
    pub written: &'a [bool],
}

/// One frame's result. Blendshapes, material properties and slots are those the animator binds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Output {
    /// Every node's local pose.
    pub locals: Vec<Transform>,
    /// Every node's pose in the avatar's root space, the root node's local scale included.
    pub space: Vec<Transform>,
    /// Every node's own active flag.
    pub active: Vec<bool>,
    /// Each renderer's enabled flag, in the model's renderer order.
    pub renderers: Vec<bool>,
    /// (renderer node, blendshape, weight from 0 to 100).
    pub blendshapes: Vec<(u32, String, f32)>,
    /// (renderer node, property with its component, value), of the properties a controller plays a clip on.
    pub materials: Vec<(u32, String, f32)>,
    /// (renderer node, slot, material index).
    pub slots: Vec<(u32, u32, u32)>,
    /// (particle system node, serialized property, value).
    pub particles: Vec<(u32, String, f32)>,
    /// Each plug's bend, in [`Evaluator::plugs`] order; none for a plug drawn untouched.
    pub plugs: Vec<Option<Bend>>,
}

#[derive(Default)]
struct TransformTargets {
    translation: [Option<usize>; 3],
    rotation: [Option<usize>; 4],
    scale: [Option<usize>; 3],
}

/// A constraint or contact field an animation curve binds, by component index and the name the curve binds it with.
#[derive(Clone, Debug, PartialEq)]
pub enum Field {
    Constraint(usize, String),
    Sender(usize, String),
    Receiver(usize, String),
}

pub struct Evaluator {
    nodes: Nodes,
    /// Every node, each after its parent.
    order: Vec<usize>,
    animator: Animator,
    constraints: Constraints,
    physbones: PhysBones,
    contacts: Contacts,
    sps: Sps,
    transforms: Vec<(usize, TransformTargets)>,
    node_active: Vec<(usize, usize)>,
    physbone_enabled: Vec<(usize, usize)>,
    renderer_enabled: Vec<(usize, usize)>,
    fields: Vec<(usize, Field)>,
    blendshapes: Vec<(usize, u32, String)>,
    materials: Vec<(usize, u32, String)>,
    slots: Vec<(usize, u32, u32)>,
    particle_bindings: Vec<(usize, u32, String)>,
    systems: Particles,
    physbone_parameters: Vec<Option<[String; 5]>>,
    authored_active: Vec<bool>,
    authored_enabled: Vec<bool>,
    authored_renderers: Vec<bool>,
    renderer_nodes: Vec<u32>,
    human: Option<HumanTargets>,
    root: Transform,
    standing: u32,
    output: Output,
}

/// The humanoid bones' poser and where the animator holds what it reads.
struct HumanTargets {
    human: Human,
    muscles: Vec<Option<usize>>,
    body: [Option<usize>; 7],
    rest: [f32; 7],
}

impl Evaluator {
    pub fn new(avatar: &Avatar) -> Result<Evaluator, Error> {
        let nodes = Nodes::read(avatar)?;
        let animator = Animator::new(avatar);
        let m = &avatar.model;
        let count = nodes.parent.len();
        let mut transforms: Vec<Option<TransformTargets>> = (0..count).map(|_| None).collect();
        let particle_bindings: Vec<(usize, u32, String)> = animator
            .targets()
            .iter()
            .enumerate()
            .filter_map(|(i, t)| match t {
                Target::ParticleSystem(n, p) => Some((i, *n, p.clone())),
                _ => None,
            })
            .collect();
        let mut e = Evaluator {
            constraints: Constraints::new(avatar)?,
            physbones: PhysBones::new(avatar)?,
            contacts: Contacts::new(avatar)?,
            sps: Sps::default(),
            transforms: vec![],
            node_active: vec![],
            physbone_enabled: vec![],
            renderer_enabled: vec![],
            fields: vec![],
            blendshapes: vec![],
            materials: vec![],
            slots: vec![],
            systems: Particles::new(avatar, &nodes.parent, &particle_bindings),
            particle_bindings,
            physbone_parameters: m
                .physbones
                .iter()
                .map(|p| p.parameter.as_ref().map(|n| ["IsGrabbed", "IsPosed", "Angle", "Stretch", "Squish"].map(|s| format!("{n}_{s}"))))
                .collect(),
            authored_active: (0..count).map(|n| m.nodes.get(n).is_none_or(|x| x.active)).collect(),
            authored_enabled: m.physbones.iter().map(|p| p.enabled).collect(),
            authored_renderers: m.renderers.iter().map(|r| r.enabled).collect(),
            renderer_nodes: m.renderers.iter().map(|r| r.node.0).collect(),
            human: None,
            root: Transform::IDENTITY,
            standing: 0,
            output: Output {
                locals: nodes.rest.clone(),
                space: vec![Transform::IDENTITY; count],
                active: vec![true; count],
                ..Output::default()
            },
            order: parents_first(&nodes.parent),
            nodes,
            animator,
        };
        for (i, t) in e.animator.targets().iter().enumerate() {
            let slot = match t {
                Target::Translation(n, _) | Target::Rotation(n, _) | Target::Scale(n, _) => transforms.get_mut(*n as usize).map(|t| t.get_or_insert_with(TransformTargets::default)),
                _ => None,
            };
            match t {
                Target::Translation(_, a) => slot.into_iter().for_each(|t| t.translation[axis_index(*a)] = Some(i)),
                Target::Rotation(_, a) => slot.into_iter().for_each(|t| t.rotation[axis_index(*a)] = Some(i)),
                Target::Scale(_, a) => slot.into_iter().for_each(|t| t.scale[axis_index(*a)] = Some(i)),
                Target::NodeActive(n) if (*n as usize) < count => e.node_active.push((i, *n as usize)),
                Target::RendererEnabled(n) => {
                    if let Some(r) = e.renderer_nodes.iter().position(|x| x == n) {
                        e.renderer_enabled.push((i, r));
                    }
                }
                Target::PhysBone(p, f) if f == "m_Enabled" && (*p as usize) < e.authored_enabled.len() => e.physbone_enabled.push((i, *p as usize)),
                Target::Constraint(c, f) => e.fields.push((i, Field::Constraint(*c as usize, f.clone()))),
                Target::ContactSender(c, f) => e.fields.push((i, Field::Sender(*c as usize, f.clone()))),
                Target::ContactReceiver(c, f) => e.fields.push((i, Field::Receiver(*c as usize, f.clone()))),
                Target::BlendShape(n, s) => e.blendshapes.push((i, *n, s.clone())),
                Target::MaterialProperty(n, p) if e.animator.plays(i) => e.materials.push((i, *n, p.clone())),
                Target::Slot(n, s) => e.slots.push((i, *n, *s)),
                _ => {}
            }
        }
        e.human = Human::new(&m.humanoid).map(|human| {
            let find = |name: &str| e.animator.targets().iter().position(|t| matches!(t, Target::Muscle(n) if n == name));
            let rest = m.humanoid.rest.as_ref().map_or([0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0], |r| {
                let (p, q) = (r.body.position, r.body.rotation);
                [p[0], p[1], p[2], q[0], q[1], q[2], q[3]]
            });
            HumanTargets {
                human,
                muscles: muscle_names().into_iter().map(find).collect(),
                body: ["RootT.x", "RootT.y", "RootT.z", "RootQ.x", "RootQ.y", "RootQ.z", "RootQ.w"].map(find),
                rest,
            }
        });
        // The SDK's recordings show a frozen chain's bone taking all of its pose from animation when a clip binds only its
        // rotation, and keeping it under the skeleton positions the human pose restores on non-humanoid nodes.
        let mut animated: Vec<bool> = transforms.iter().map(Option::is_some).collect();
        for b in m.humanoid.bones.values().filter(|_| e.human.is_some()) {
            if let Some(a) = animated.get_mut(b.node.0 as usize) {
                *a = true;
            }
        }
        e.physbones.set_animated(animated);
        e.sps = Sps::new(avatar, &e.materials.iter().map(|(_, n, p)| (*n, p.clone())).collect::<Vec<_>>());
        e.output.plugs = e.sps.frames().to_vec();
        e.transforms = transforms.into_iter().enumerate().filter_map(|(n, t)| t.map(|t| (n, t))).collect();
        e.output.active.clone_from(&e.authored_active);
        e.output.renderers.clone_from(&e.authored_renderers);
        e.output.space = space(&e.nodes.parent, &e.order, &e.output.locals, &[]);
        e.write_bound();
        Ok(e)
    }

    pub fn animator(&self) -> &Animator {
        &self.animator
    }

    /// Sets an expression parameter; [`Animator::set`].
    pub fn set(&mut self, name: &str, value: f32) {
        self.animator.set(name, value)
    }

    /// Sets a built-in parameter from the host's input; [`Animator::set_builtin`]. `IsLocal` also decides which
    /// receivers run.
    pub fn set_builtin(&mut self, name: &str, value: f32) -> bool {
        self.animator.set_builtin(name, value)
    }

    /// [`Animator::set_eyes`].
    pub fn set_eyes(&mut self, blink: f32, look_x: f32, look_y: f32) {
        self.animator.set_eyes(blink, look_x, look_y)
    }

    /// Before the first evaluation, has it take `frames` more PhysBones steps at the file's pose after the load step, for an
    /// avatar that stood loaded that many frames before it: the SDK's chains step on each of them.
    pub fn stand(&mut self, frames: u32) {
        assert!(!self.evaluated(), "the avatar has already been evaluated");
        self.standing = frames;
    }

    /// Before the first evaluation, [`Particles::reseed`].
    pub fn reseed_particles(&mut self, seed: u32) {
        assert!(!self.evaluated(), "the avatar has already been evaluated");
        self.systems.reseed(seed);
    }

    /// Whether a frame has been evaluated.
    pub fn evaluated(&self) -> bool {
        self.physbones.started()
    }

    /// [`Animator::set_head`].
    pub fn set_head(&mut self, head: Transform) {
        self.animator.set_head(head)
    }

    /// [`Animator::bind_default`].
    pub fn bind_default(&mut self, target: &Target, value: f32) {
        self.animator.bind_default(target, value)
    }

    /// [`PhysBones::grab`].
    pub fn grab(&mut self, physbone: usize, node: usize, at: Vec3, who: Toucher) -> bool {
        self.physbones.grab(physbone, node, at, who)
    }

    /// [`PhysBones::hold`].
    pub fn hold(&mut self, physbone: usize, at: Vec3) {
        self.physbones.hold(physbone, at)
    }

    /// [`PhysBones::release`].
    pub fn release(&mut self, physbone: usize, pose: bool, who: Toucher) {
        self.physbones.release(physbone, pose, who)
    }

    /// Supply world capsules in palm, index, middle, ring, little order, or clear them on tracking loss.
    pub fn track_hand(&mut self, is_right: bool, capsules: &[(Vec3, Vec3, f32)]) {
        self.physbones.track_hand(is_right, capsules);
        self.contacts.track_hand(is_right, &self.physbones.tracked[is_right as usize]);
    }

    pub fn physbones(&self) -> &PhysBones {
        &self.physbones
    }

    pub fn constraints(&self) -> &Constraints {
        &self.constraints
    }

    pub fn contacts(&self) -> &Contacts {
        &self.contacts
    }

    /// [`Particles::restart`], for a host that stopped drawing the avatar and shows it again.
    pub fn restart_particles(&mut self) {
        self.systems.restart();
    }

    /// The particle systems after the last frame.
    pub fn particles(&self) -> &Particles {
        &self.systems
    }

    /// The avatar root in the world on the last frame, unscaled: the frame [`Particles::drawn`] places particles in.
    pub fn root(&self) -> Transform {
        Transform { scale: Vec3::ONE, ..self.root }
    }

    pub fn output(&self) -> &Output {
        &self.output
    }

    /// Each renderer's node, in the model's renderer order.
    pub fn renderer_nodes(&self) -> &[u32] {
        &self.renderer_nodes
    }

    /// Every node's parent.
    pub fn parents(&self) -> &[Option<usize>] {
        &self.nodes.parent
    }

    /// Whether a runtime draws renderer `r` after the last frame: enabled, on a node active with all its ancestors, and
    /// none of [`Evaluator::markers`].
    pub fn shown(&self, r: usize) -> bool {
        self.enabled(r) && !self.markers().any(|marker| marker == r)
    }

    fn enabled(&self, r: usize) -> bool {
        self.output.renderers[r] && crate::active_in_hierarchy(&self.output.active, &self.nodes.parent, self.renderer_nodes[r] as usize)
    }

    /// This avatar's hand and finger colliders after the last frame, in the world, named by the host's `player` for it:
    /// what the host gives the avatars around it in [`Input::hands`].
    pub fn hands(&self, player: u64) -> Vec<HandCollider> {
        self.physbones.hands(player, &self.root, &self.output.space)
    }

    /// The head, hands and fingers for other avatars' Input::senders. Player ids occupy the high 32 bits.
    pub fn body_senders(&self, player: u32) -> Vec<Sender> {
        self.contacts.body(player, Transform { scale: Vec3::ONE, ..self.root }, &self.output.space, &self.output.active)
    }

    /// This avatar's sockets that drew in the last frame, in the world, named by the host's `player` for it: what the
    /// host gives the avatars around it in [`Input::sockets`].
    pub fn sockets(&self, player: u64) -> Vec<Socket> {
        self.sps.sockets(player)
    }

    /// The model's plugs, whose bends [`Output::plugs`] holds.
    pub fn plugs(&self) -> &[Plug] {
        self.sps.plugs()
    }

    /// [`Sps::markers`].
    pub fn markers(&self) -> impl Iterator<Item = usize> + '_ {
        self.sps.markers()
    }

    /// Evaluates a frame, the core's animator posing the avatar.
    pub fn evaluate(&mut self, input: &Input) -> &Output {
        self.evaluate_clocked(input, input.dt)
    }

    /// [`Evaluator::evaluate`] with the animator advancing `animator_dt` seconds while PhysBones and contacts advance
    /// the input's `dt`: a replay of an emulator whose graph first plays frames after the SDK's dynamics first step.
    pub fn evaluate_clocked(&mut self, input: &Input, animator_dt: f32) -> &Output {
        if animator_dt > 0.0 {
            self.animator.step(animator_dt);
        } else {
            self.animator.read_builtins();
        }
        let values = self.animator.values();
        let mut locals = self.nodes.rest.clone();
        // A pose solved under a parent scaled to zero is not finite, and carried it would stay so.
        for &n in self.constraints.kept().iter().filter(|&&n| self.output.locals[n].is_finite()) {
            locals[n] = self.output.locals[n];
        }
        for (n, t) in &self.transforms {
            let r = &mut locals[*n];
            for a in 0..3 {
                if let Some(i) = t.translation[a] {
                    r.translation[a] = values[i];
                }
                if let Some(i) = t.scale[a] {
                    r.scale[a] = values[i];
                }
            }
            if t.rotation.iter().any(Option::is_some) {
                let mut q = r.rotation.to_array();
                for (a, i) in t.rotation.iter().enumerate() {
                    if let Some(i) = i {
                        q[a] = values[*i];
                    }
                }
                r.rotation = unit(Quat::from_array(q));
            }
        }
        if let Some(h) = &self.human {
            let muscles: Vec<f32> = h.muscles.iter().map(|i| i.map_or(0.0, |i| values[i])).collect();
            let b: Vec<f32> = h.body.iter().zip(h.rest).map(|(i, r)| i.map_or(r, |i| values[i])).collect();
            let body = Body { position: Vec3::new(b[0], b[1], b[2]), rotation: unit(Quat::from_xyzw(b[3], b[4], b[5], b[6])) };
            h.human.pose(&self.nodes.parent, &mut locals, &muscles, body);
        }
        let mut active = self.authored_active.clone();
        for (i, n) in &self.node_active {
            active[*n] = values[*i] != 0.0;
        }
        let mut physbones = self.authored_enabled.clone();
        for (i, p) in &self.physbone_enabled {
            physbones[*p] = values[*i] != 0.0;
        }
        for (i, f) in &self.fields {
            set_field(&mut self.constraints, &mut self.contacts, f, values[*i]);
        }
        self.start(input);
        self.dynamics(input, locals, active, &physbones, &[]);
        let values = self.animator.values();
        for (i, r) in &self.renderer_enabled {
            self.output.renderers[*r] = values[*i] != 0.0;
        }
        self.write_bound();
        self.bend(input);
        &self.output
    }

    /// Evaluates a frame from what the host's animation left instead of the core's animator, which does not run:
    /// the renderers and the animator-bound output stay as authored. The host's animation is taken to write what the
    /// core's own controller does and `written`; a frozen chain keeps its other bones' pose.
    pub fn evaluate_animated(&mut self, input: &Input, animated: &Animated) -> &Output {
        let count = self.nodes.parent.len();
        assert!(animated.locals.len() == count && animated.active.len() == count, "animation leaves {} locals and {} active flags for {count} nodes", animated.locals.len(), animated.active.len());
        assert_eq!(animated.written.len(), count, "a written flag for each node");
        assert_eq!(animated.physbones.len(), self.authored_enabled.len(), "a PhysBone flag for each PhysBone");
        for (f, v) in animated.fields {
            set_field(&mut self.constraints, &mut self.contacts, f, *v);
        }
        self.start(input);
        self.dynamics(input, animated.locals.to_vec(), animated.active.to_vec(), animated.physbones, animated.written);
        self.bend(input);
        &self.output
    }

    /// Bends each plug toward the sockets this frame left, its own avatar's and the input's.
    fn bend(&mut self, input: &Input) {
        let shown: Vec<bool> = (0..self.renderer_nodes.len()).map(|r| self.enabled(r)).collect();
        let scene = crate::sps::Scene { root: Transform { scale: Vec3::ONE, ..input.root }, space: &self.output.space, shown: &shown, materials: &self.output.materials };
        self.sps.advance(&scene, input.sockets);
        self.output.plugs.clone_from_slice(self.sps.frames());
    }

    /// Loads the avatar at the file's pose with what the file has switched on: the SDK's chains take their first step
    /// before animation first writes.
    fn start(&mut self, input: &Input) {
        if !self.physbones.started() {
            let o = &self.output;
            let file = Frame { root: input.root, nodes: o.space.clone(), locals: o.locals.clone(), active: self.authored_active.clone(), enabled: self.authored_enabled.clone(), hands: vec![] };
            self.physbones.advance(0.0, file.clone());
            self.physbones.advance(STEP, file.clone());
            self.physbones.carry_load(&file, self.standing);
        }
    }

    /// Gives each frozen chain not in `skip` the pose its last step left wherever the animator does not write them.
    fn freeze_stopped(&self, locals: &mut [Transform], skip: &[bool]) {
        for c in (0..self.physbone_parameters.len()).filter(|&c| self.physbones.motion(c) == Motion::Frozen && !skip[c]) {
            for (n, l) in self.physbones.bones(c).zip(self.physbones.local(c)) {
                if !self.physbones.animates(n) {
                    locals[n] = l;
                }
            }
        }
    }

    fn dynamics(&mut self, input: &Input, mut locals: Vec<Transform>, active: Vec<bool>, enabled: &[bool], written: &[bool]) {
        let none = vec![false; self.physbone_parameters.len()];
        let animated: Vec<Transform> = if written.is_empty() { vec![] } else { locals.clone() };
        self.physbones.hold_written(written, &animated);
        self.freeze_stopped(&mut locals, &none);
        // Poses and constraints write over a frozen bone as over any transform; only a chain frozen by this advance has
        // not yet stood under them.
        let frozen: Vec<bool> = (0..none.len()).map(|c| self.physbones.motion(c) == Motion::Frozen).collect();
        let parent = &self.nodes.parent;
        let posed = place(parent, &mut locals, input.poses);
        let rigid = Transform { scale: Vec3::ONE, ..input.root };
        let mut moved = vec![false; locals.len()];
        for n in self.constraints.solve_before_physbones(&mut Scene { root: rigid, locals: &mut locals, active: &active }) {
            moved[n] = true;
        }
        let nodes = space(parent, &self.order, &locals, &unmoved(parent, &posed, &moved));
        let frame = Frame { root: input.root, nodes, locals: locals.clone(), active: active.clone(), enabled: enabled.to_vec(), hands: input.hands.to_vec() };
        self.root = input.root;
        self.physbones.advance(input.dt, frame);
        self.physbones.hold_written(written, &animated);
        self.physbones.follow(|n| moved[n] || posed[n].is_some() || written.get(n) == Some(&true));
        self.freeze_stopped(&mut locals, &frozen);
        for c in (0..self.physbone_parameters.len()).filter(|&c| self.physbones.motion(c) == Motion::Running) {
            for (n, l) in self.physbones.bones(c).zip(self.physbones.local(c)) {
                locals[n] = l;
            }
        }
        place(parent, &mut locals, input.held);
        self.constraints.solve_after_physbones(&mut Scene { root: rigid, locals: &mut locals, active: &active });
        place(parent, &mut locals, input.held);
        let world: Vec<Transform> = worlds(parent, &self.order, &rigid, &locals);
        let local = self.animator.builtin("IsLocal").is_none_or(|v| v != 0.0);
        self.contacts.advance(input.dt, &world, &active, input.senders, local);
        for (c, names) in self.physbone_parameters.iter().enumerate() {
            let Some(names) = names.as_ref().filter(|_| !self.physbones.shadowed(c)) else { continue };
            let p = self.physbones.parameters(c);
            for (name, v) in names.iter().zip([p.is_grabbed as u8 as f32, p.is_posed as u8 as f32, p.angle, p.stretch, p.squish]) {
                self.animator.set(name, v);
            }
        }
        let mut received: Vec<(&str, f32)> = vec![];
        for (r, v) in self.contacts.receivers().iter().zip(self.contacts.values()) {
            let (false, Some(v)) = (r.parameter.is_empty(), v) else { continue };
            match received.iter_mut().find(|(n, _)| *n == r.parameter) {
                Some((_, w)) => *w = w.max(*v),
                None => received.push((&r.parameter, *v)),
            }
        }
        for (n, v) in received {
            self.animator.set(n, v);
        }
        self.output.space = space(parent, &self.order, &locals, &[]);
        self.systems.animate(self.animator.values());
        self.systems.step(input.dt, &input.root, &self.output.space, &locals, &active);
        self.output.locals = locals;
        self.output.active = active;
    }

    fn write_bound(&mut self) {
        let values = self.animator.values();
        refill(&mut self.output.blendshapes, &self.blendshapes, values);
        // VRChat's SDK turns on Unity's legacyClampBlendShapeWeights.
        self.output.blendshapes.iter_mut().for_each(|(.., w)| *w = w.clamp(0.0, 100.0));
        refill(&mut self.output.materials, &self.materials, values);
        refill(&mut self.output.particles, &self.particle_bindings, values);
        self.output.slots = self.slots.iter().filter(|(i, ..)| values[*i] >= 0.0).map(|(i, n, s)| (*n, *s, values[*i] as u32)).collect();
    }
}

/// Writes each bound value into `out`, which only this fills, with the bound names the first time.
fn refill(out: &mut Vec<(u32, String, f32)>, bound: &[(usize, u32, String)], values: &[f32]) {
    if out.len() == bound.len() {
        out.iter_mut().zip(bound).for_each(|(o, b)| o.2 = values[b.0]);
    } else {
        *out = bound.iter().map(|(i, n, s)| (*n, s.clone(), values[*i])).collect();
    }
}

fn set_field(constraints: &mut Constraints, contacts: &mut Contacts, f: &Field, v: f32) {
    match f {
        Field::Constraint(c, f) => constraints.set(*c, f, v),
        Field::Sender(c, f) => contacts.set_sender(*c, f, v),
        Field::Receiver(c, f) => contacts.set_receiver(*c, f, v),
    }
}

/// Places each node at its root-space pose by setting its local, whatever the order of `poses`, and returns the
/// poses by node.
fn place(parent: &[Option<usize>], locals: &mut [Transform], poses: &[(usize, Transform)]) -> Vec<Option<Transform>> {
    let mut posed = vec![None; locals.len()];
    for (n, t) in poses {
        posed[*n] = Some(*t);
    }
    for (n, t) in poses {
        locals[*n] = match parent[*n] {
            Some(p) => world(parent, locals, &posed, p).relative(t),
            None => *t,
        };
    }
    posed
}

/// A node's pose in the avatar's root space: a pose the host gave as given, the rest from the locals.
fn world(parent: &[Option<usize>], locals: &[Transform], posed: &[Option<Transform>], node: usize) -> Transform {
    if let Some(Some(t)) = posed.get(node) {
        return *t;
    }
    match parent[node] {
        Some(p) => world(parent, locals, posed, p).mul(&locals[node]),
        None => Transform { translation: Vec3::ZERO, rotation: Quat::IDENTITY, scale: locals[node].scale },
    }
}

/// The host's poses that no constraint moved, nor any node above them.
fn unmoved(parent: &[Option<usize>], posed: &[Option<Transform>], moved: &[bool]) -> Vec<Option<Transform>> {
    let above = |mut n: usize| loop {
        if moved[n] {
            return true;
        }
        match parent[n] {
            Some(p) => n = p,
            None => return false,
        }
    };
    posed.iter().enumerate().map(|(n, t)| t.filter(|_| !above(n))).collect()
}

/// Every node's pose in the avatar's root space.
fn space(parent: &[Option<usize>], order: &[usize], locals: &[Transform], posed: &[Option<Transform>]) -> Vec<Transform> {
    let mut out = vec![Transform::IDENTITY; locals.len()];
    for &n in order {
        out[n] = match (posed.get(n).copied().flatten(), parent[n]) {
            (Some(t), _) => t,
            (None, Some(p)) => out[p].mul(&locals[n]),
            (None, None) => Transform { translation: Vec3::ZERO, rotation: Quat::IDENTITY, scale: locals[n].scale },
        };
    }
    out
}

/// Every node's pose in the world, from the avatar root's.
fn worlds(parent: &[Option<usize>], order: &[usize], root: &Transform, locals: &[Transform]) -> Vec<Transform> {
    let mut out = vec![Transform::IDENTITY; locals.len()];
    for &n in order {
        out[n] = match parent[n] {
            Some(p) => out[p].mul(&locals[n]),
            None => Transform { scale: locals[n].scale, ..*root },
        };
    }
    out
}

/// Every node, each after its parent.
fn parents_first(parent: &[Option<usize>]) -> Vec<usize> {
    let mut order = Vec::with_capacity(parent.len());
    let mut placed = vec![false; parent.len()];
    for start in 0..parent.len() {
        if placed[start] {
            continue;
        }
        let mut path = vec![start];
        while let Some(p) = parent[*path.last().unwrap()].filter(|&p| !placed[p]) {
            path.push(p);
        }
        for &n in path.iter().rev() {
            placed[n] = true;
            order.push(n);
        }
    }
    order
}
