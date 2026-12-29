//! Unity's particle systems, simulated from their serialized modules in Unity's axes, as `docs/model.md` ("Particle
//! systems") lists what each module contributes and what is not simulated.

use std::collections::{BTreeMap, HashMap};
use std::f32::consts::{FRAC_1_SQRT_2, FRAC_PI_2, PI};
use std::sync::Arc;

use glam::{EulerRot, Quat, Vec3, Vec4};

use crate::constraints::look_rotation;
use crate::model::{AnimationCurve, Gradient, GradientMode, ParticleSystem, Serialized, SerializedPath};
use crate::physbones::Transform;
use crate::{lerp, srgb, Avatar};

const GRAVITY: Vec3 = Vec3::new(0.0, -9.81, 0.0);

/// A live particle as renderers draw it: in glTF axes, relative to the avatar root's position and rotation, not its
/// scale, which the simulation has already applied.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drawn {
    pub position: Vec3,
    /// The particle's rotation, its renderer's World, Local or Velocity alignment included, or a horizontal billboard's;
    /// under View and Facing alignment, the particle's own rotation, which a billboard replaces by facing the camera and
    /// turning by `roll`. A quad takes it from facing +Z, its texture upright.
    pub rotation: Quat,
    /// The rotation about the axis a billboard faces along, in radians.
    pub roll: f32,
    pub size: Vec3,
    /// Linear RGBA.
    pub color: Vec4,
    pub velocity: Vec3,
}

/// How a particle system renderer draws its particles, from its serialized properties.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub mode: RenderMode,
    pub alignment: Alignment,
    /// Unity's pivot in glTF axes, in units of particle size and, for a mesh, of the mesh's bounds' size too.
    pub pivot: Vec3,
    /// The glTF mesh a mesh renderer draws.
    pub mesh: Option<u32>,
    /// A stretched billboard's length: this many times its size, and this many metres for each metre a second.
    pub length_scale: f32,
    pub speed_scale: f32,
    /// The share of the view's height a billboard's side may span.
    pub max_size: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenderMode {
    Billboard,
    Stretch,
    HorizontalBillboard,
    VerticalBillboard,
    Mesh,
    None,
}

impl RenderMode {
    /// The side of the quad, or a mesh's scale, a particle of size 1 draws at: in the meshes Unity bakes, a horizontal or
    /// vertical billboard's size is its diagonal.
    fn side(self) -> f32 {
        match self {
            RenderMode::HorizontalBillboard | RenderMode::VerticalBillboard => FRAC_1_SQRT_2,
            _ => 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alignment {
    View,
    World,
    Local,
    Facing,
    Velocity,
}

/// Which transform scale a system takes: its node's in the world, its node's own, or only its shape's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scaling {
    Hierarchy,
    Local,
    Shape,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Space {
    Local,
    World,
}

#[derive(Clone, Debug)]
enum MinMax {
    Constant(f32),
    Curve(f32, AnimationCurve),
    Curves(f32, AnimationCurve, AnimationCurve),
    Constants(f32, f32),
}

impl MinMax {
    fn read(s: Option<&Serialized>) -> MinMax {
        let Some(Serialized::Struct(f)) = s else { return MinMax::Constant(0.0) };
        let scalar = float(f.get("scalar")).unwrap_or(0.0);
        let curve = |k: &str| match f.get(k) {
            Some(Serialized::Curve(c)) => c.clone(),
            _ => AnimationCurve { keys: vec![] },
        };
        match int(f.get("minMaxState")).unwrap_or(0) {
            1 => MinMax::Curve(scalar, curve("maxCurve")),
            2 => MinMax::Curves(scalar, curve("minCurve"), curve("maxCurve")),
            3 => MinMax::Constants(float(f.get("minScalar")).unwrap_or(0.0), scalar),
            _ => MinMax::Constant(scalar),
        }
    }

    fn at(&self, t: f32, r: f32) -> f32 {
        match self {
            MinMax::Constant(v) => *v,
            MinMax::Curve(s, c) => s * c.evaluate(t),
            MinMax::Curves(s, a, b) => s * lerp(a.evaluate(t), b.evaluate(t), r),
            MinMax::Constants(a, b) => lerp(*a, *b, r),
        }
    }
}

/// A curve for each axis, or the first for all.
#[derive(Clone, Debug)]
struct Axes {
    curves: [MinMax; 3],
    separate: bool,
}

impl Axes {
    fn read(f: &BTreeMap<String, Serialized>, names: [&str; 3]) -> Axes {
        Axes { curves: names.map(|name| MinMax::read(f.get(name))), separate: matches!(f.get("separateAxes"), Some(Serialized::Bool(true))) }
    }

    fn size(&self, t: f32, r: f32) -> Vec3 {
        let x = self.curves[0].at(t, r);
        if self.separate { Vec3::new(x, self.curves[1].at(t, r), self.curves[2].at(t, r)) } else { Vec3::splat(x) }
    }
}

#[derive(Clone, Debug)]
enum Colors {
    Color(Vec4),
    Gradient(Gradient),
    Colors(Vec4, Vec4),
    Gradients(Gradient, Gradient),
    Random(Gradient),
}

impl Colors {
    fn read(s: Option<&Serialized>) -> Colors {
        let Some(Serialized::Struct(f)) = s else { return Colors::Color(Vec4::ONE) };
        let color = |k: &str| match f.get(k) {
            Some(Serialized::Color(c)) => Vec4::new(c[0], c[1], c[2], c.get(3).copied().unwrap_or(1.0)),
            _ => Vec4::ONE,
        };
        let gradient = |k: &str| match f.get(k) {
            Some(Serialized::Gradient(g)) => g.clone(),
            _ => Gradient { mode: GradientMode::Blend, color_keys: vec![], alpha_keys: vec![] },
        };
        match int(f.get("minMaxState")).unwrap_or(0) {
            1 => Colors::Gradient(gradient("maxGradient")),
            2 => Colors::Colors(color("minColor"), color("maxColor")),
            3 => Colors::Gradients(gradient("minGradient"), gradient("maxGradient")),
            4 => Colors::Random(gradient("maxGradient")),
            _ => Colors::Color(color("maxColor")),
        }
    }

    /// Unity's colour, gamma-encoded as it holds it.
    fn at(&self, t: f32, r: f32) -> Vec4 {
        match self {
            Colors::Color(c) => *c,
            Colors::Gradient(g) => sample(g, t),
            Colors::Colors(a, b) => a.lerp(*b, r),
            Colors::Gradients(a, b) => sample(a, t).lerp(sample(b, t), r),
            Colors::Random(g) => sample(g, r),
        }
    }
}

fn sample(g: &Gradient, t: f32) -> Vec4 {
    let fixed = g.mode == GradientMode::Fixed;
    let rgb = keyed(&g.color_keys.iter().map(|k| (k.time, Vec4::new(k.color[0], k.color[1], k.color[2], 0.0))).collect::<Vec<_>>(), t, fixed, Vec4::ONE);
    let a = keyed(&g.alpha_keys.iter().map(|k| (k.time, Vec4::splat(k.alpha))).collect::<Vec<_>>(), t, fixed, Vec4::ONE);
    Vec4::new(rgb.x, rgb.y, rgb.z, a.w)
}

fn keyed(keys: &[(f32, Vec4)], t: f32, fixed: bool, none: Vec4) -> Vec4 {
    let Some(first) = keys.first() else { return none };
    if t <= first.0 {
        return first.1;
    }
    for w in keys.windows(2) {
        let ((t0, a), (t1, b)) = (w[0], w[1]);
        if t <= t1 {
            return if fixed { b } else if t1 > t0 { a.lerp(b, (t - t0) / (t1 - t0)) } else { b };
        }
    }
    keys[keys.len() - 1].1
}

#[derive(Clone, Debug)]
struct Burst {
    time: f32,
    count: MinMax,
    cycles: u32,
    interval: f32,
    probability: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    Sphere,
    Hemisphere,
    Cone,
    ConeVolume,
    Box,
    Circle,
    Edge,
    Donut,
    Rectangle,
    Point,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Event {
    Birth,
    Death,
}

/// When a particle takes its share of its emitter's velocity: once at its birth, or each step while it lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Inherit {
    Initial,
    Current,
}

#[derive(Clone, Debug)]
struct Limit {
    speed: MinMax,
    dampen: f32,
    drag: MinMax,
    drag_by_size: bool,
    drag_by_speed: bool,
}

/// Unity's noise module: a smooth field over the simulation space, scrolled over time, that moves each particle as a
/// velocity it does not keep.
#[derive(Clone, Debug)]
struct Noise {
    strength: [MinMax; 3],
    separate: bool,
    frequency: f32,
    damping: bool,
    octaves: u32,
    octave_multiplier: f32,
    octave_scale: f32,
    scroll: MinMax,
    amount: MinMax,
}

#[derive(Clone, Debug, PartialEq)]
struct SubEmitter {
    system: usize,
    event: Event,
    probability: f32,
}

/// A particle system's modules, read once from its serialized properties.
#[derive(Clone, Debug)]
struct Spec {
    node: usize,
    duration: f32,
    looping: bool,
    play_on_awake: bool,
    delay: MinMax,
    speed_scale: f32,
    space: Space,
    scaling: Scaling,
    seed: u32,
    max: usize,
    lifetime: MinMax,
    speed: MinMax,
    size: [MinMax; 3],
    size3d: bool,
    rotation: [MinMax; 3],
    rotation3d: bool,
    color: Colors,
    gravity: MinMax,
    rate: MinMax,
    rate_distance: MinMax,
    bursts: Vec<Burst>,
    shape: Option<(Shape, ShapeSpec)>,
    velocity: Option<([MinMax; 3], Space, MinMax)>,
    force: Option<([MinMax; 3], Space)>,
    limit: Option<Limit>,
    inherit: Option<(Inherit, MinMax)>,
    noise: Option<Noise>,
    size_over: Option<Axes>,
    rotation_over: Option<Axes>,
    color_over: Option<Colors>,
    size_by: Option<(Axes, [f32; 2])>,
    color_by: Option<(Colors, [f32; 2])>,
    subs: Vec<SubEmitter>,
    look: Look,
}

#[derive(Clone, Debug)]
struct ShapeSpec {
    radius: f32,
    thickness: f32,
    angle: f32,
    length: f32,
    arc: f32,
    donut: f32,
    transform: Transform,
    random_direction: f32,
    spherical_direction: f32,
    random_position: f32,
}

#[derive(Clone, Debug)]
struct Particle {
    id: u64,
    position: Vec3,
    velocity: Vec3,
    /// What it moved at over the last step: its velocity with what it does not keep (velocity over lifetime, noise,
    /// an emitter's current velocity), as velocity alignment reads it.
    moving: Vec3,
    rotation: Vec3,
    size: Vec3,
    color: Vec4,
    gravity: f32,
    age: f32,
    lifetime: f32,
    random: u32,
}

/// An emitter: a system played on its node, or a sub-emitter at a parent particle.
#[derive(Clone, Debug)]
struct Emitter {
    system: usize,
    time: f32,
    emitting: bool,
    carry: f32,
    last: Option<Vec3>,
    follow: Option<(usize, u64)>,
    at: Option<Vec3>,
}

/// Every particle system of one avatar.
pub struct Particles {
    index: HashMap<usize, usize>,
    /// Each system's renderer's mesh bounds' size, for its pivot as a clip rereads the system.
    bounds: Vec<Vec3>,
    specs: Vec<Arc<Spec>>,
    driven: Vec<Driven>,
    plan: Plan,
    parent: Vec<Option<usize>>,
    was_active: Vec<bool>,
    particles: Vec<Vec<Particle>>,
    emitters: Vec<Emitter>,
    rng: Vec<u32>,
    next_id: u64,
    /// Each system's node in the world, unscaled, and the scale its scaling mode gives it.
    worlds: Vec<Transform>,
    scales: Vec<Vec3>,
    /// Each system's node's velocity in the world over the last step.
    velocities: Vec<Vec3>,
    /// Each system's clock and how far its noise field has scrolled.
    scroll: Vec<[f32; 2]>,
    root: Transform,
}

impl Particles {
    /// Every system of `avatar`, each node's parent in `parent`, and the clip bindings that drive them, each an
    /// animator value index, a system's node and a serialized property; a binding naming no system or no number the
    /// system holds is dropped.
    pub fn new(avatar: &Avatar, parent: &[Option<usize>], clip_bindings: &[(usize, u32, String)]) -> Particles {
        let systems = &avatar.model.particle_systems;
        let index: HashMap<usize, usize> = systems.iter().enumerate().map(|(i, p)| (p.node.0 as usize, i)).collect();
        let bounds: Vec<Vec3> = systems.iter().map(|p| mesh_bounds(avatar, p)).collect();
        let specs: Vec<Arc<Spec>> = systems.iter().zip(&bounds).map(|(p, b)| Arc::new(Spec::read(p, &index, *b))).collect();
        let mut driven: Vec<Driven> = vec![];
        for (value, node, property) in clip_bindings {
            let Some(&system) = index.get(&(*node as usize)) else { continue };
            let Some((path, last)) = SerializedPath::resolve(&systems[system].system, property) else { continue };
            let bound = Bound { value: *value, path, last };
            match driven.iter_mut().find(|d| d.system == system) {
                Some(d) => d.bindings.push(bound),
                None => driven.push(Driven { system, source: systems[system].clone(), bindings: vec![bound] }),
            }
        }
        Particles {
            rng: specs.iter().map(|s| s.seed.max(1)).collect(),
            particles: vec![vec![]; specs.len()],
            velocities: vec![Vec3::ZERO; specs.len()],
            scroll: vec![[0.0; 2]; specs.len()],
            was_active: vec![false; specs.len()],
            plan: Plan::of(&specs),
            index,
            bounds,
            specs,
            driven,
            parent: parent.to_vec(),
            emitters: vec![],
            next_id: 0,
            worlds: vec![],
            scales: vec![],
            root: Transform::IDENTITY,
        }
    }

    /// Reads again each system whose bound values in the animator's `values` changed since it was last read, with
    /// them written over its serialized properties. A system keeps its living particles and emitters; a lower maximum
    /// drops its newest.
    pub fn animate(&mut self, values: &[f32]) {
        let mut replan = false;
        for d in &mut self.driven {
            let mut changed = false;
            for b in &mut d.bindings {
                let v = values[b.value];
                if v != b.last {
                    b.last = v;
                    b.path.set(&mut d.source.system, v);
                    changed = true;
                }
            }
            if !changed {
                continue;
            }
            let spec = Spec::read(&d.source, &self.index, self.bounds[d.system]);
            replan |= spec.subs != self.specs[d.system].subs;
            self.particles[d.system].truncate(spec.max);
            self.specs[d.system] = Arc::new(spec);
        }
        if replan {
            self.plan = Plan::of(&self.specs);
        }
    }

    /// Draws every system's random values from its saved seed mixed with `seed`, one layout of many where a system's
    /// saved layout is one Unity picks anew each play; 0 keeps the saved seeds.
    pub fn reseed(&mut self, seed: u32) {
        for (rng, spec) in self.rng.iter_mut().zip(&self.specs) {
            *rng = (spec.seed ^ seed.wrapping_mul(0x9e37_79b9)).max(1);
        }
    }

    /// Clears every particle and emitter; the next step plays each active system from its start.
    pub fn restart(&mut self) {
        self.particles.iter_mut().for_each(Vec::clear);
        self.emitters.clear();
        self.was_active.fill(false);
        self.scroll.fill([0.0; 2]);
        self.worlds.clear();
    }

    pub fn len(&self) -> usize {
        self.specs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.specs.is_empty()
    }

    /// The node system `s` sits on.
    pub fn node(&self, s: usize) -> usize {
        self.specs[s].node
    }

    pub fn look(&self, s: usize) -> Look {
        self.specs[s].look
    }

    /// Advances every system `dt` seconds in the world, the avatar root at `root` there, its scale and mirror included,
    /// each node at `space` in its root space and `locals` in its parent's, `active` each node's own flag.
    pub fn step(&mut self, dt: f32, root: &Transform, space: &[Transform], locals: &[Transform], active: &[bool]) {
        let root = unity(root);
        self.root = Transform { scale: Vec3::ONE, ..root };
        let worlds: Vec<Transform> = self.specs.iter().map(|s| root.mul(&unity(&space[s.node]))).collect();
        self.scales = self.specs.iter().zip(&worlds).map(|(s, w)| if s.scaling == Scaling::Local { locals[s.node].scale } else { w.scale }).collect();
        let worlds: Vec<Transform> = worlds.into_iter().map(|w| Transform { scale: Vec3::ONE, ..w }).collect();
        self.velocities = match self.worlds.len() == worlds.len() && dt > 0.0 {
            true => self.worlds.iter().zip(&worlds).map(|(a, b)| (b.translation - a.translation) / dt).collect(),
            false => vec![Vec3::ZERO; worlds.len()],
        };
        self.worlds = worlds;
        for k in 0..self.plan.order.len() {
            let s = self.plan.order[k];
            let on = crate::active_in_hierarchy(active, &self.parent, self.specs[s].node);
            if !on {
                self.particles[s].clear();
                self.emitters.retain(|e| e.system != s);
            } else if !self.was_active[s] && !self.plan.sub[s] && self.specs[s].play_on_awake {
                self.emitters.retain(|e| e.system != s || e.follow.is_some() || e.at.is_some());
                let r = self.random(s);
                let delay = self.specs[s].delay.at(0.0, r);
                self.emitters.push(Emitter { system: s, time: -delay, emitting: true, carry: 0.0, last: None, follow: None, at: None });
            }
            self.was_active[s] = on;
            if on {
                self.advance(s, dt);
            }
        }
        self.emitters.retain(|e| e.emitting || e.follow.is_some());
    }

    /// The live particles of system `s` after the last step.
    pub fn drawn(&self, s: usize) -> Vec<Drawn> {
        let spec = &self.specs[s];
        let Some(world) = self.worlds.get(s) else { return vec![] };
        let to_root = self.root.rotation.inverse();
        let scale = self.size_scale(s);
        self.particles[s]
            .iter()
            .map(|p| {
                let t = (p.age / p.lifetime).clamp(0.0, 1.0);
                let r = unit_random(p.random);
                let (position, velocity) = match spec.space {
                    Space::World => (p.position, p.moving),
                    Space::Local => (world.point(p.position), world.rotation * p.moving),
                };
                let mut size = p.size * scale;
                if let Some(axes) = &spec.size_over {
                    size *= axes.size(t, r);
                }
                let mut color = p.color;
                if let Some(c) = &spec.color_over {
                    color *= c.at(t, r);
                }
                // Read in the space the system simulates in, which its node scales.
                let speed = if spec.space == Space::Local && scale > 0.0 { p.moving.length() / scale } else { p.moving.length() };
                if let Some((axes, range)) = &spec.size_by {
                    size *= axes.size(within(speed, *range), r);
                }
                if let Some((c, range)) = &spec.color_by {
                    color *= c.at(within(speed, *range), r);
                }
                // The space the particle moves in, turned as its node where that is its own.
                let space = if spec.space == Space::Local { world.rotation } else { Quat::IDENTITY };
                let turned = |r: Vec3| Quat::from_euler(EulerRot::YXZ, r.y, r.x, r.z);
                let aligned = |own: Quat, travel: Quat| match spec.look.alignment {
                    Alignment::World | Alignment::View | Alignment::Facing => own,
                    Alignment::Local => world.rotation * own,
                    Alignment::Velocity => travel * own,
                };
                let rotation = match spec.look.mode {
                    RenderMode::Mesh => mirror_rotation(to_root * aligned(turned(p.rotation), along(velocity, Vec3::Y))),
                    mode => {
                        let quad = if mode == RenderMode::HorizontalBillboard {
                            Quat::from_rotation_x(FRAC_PI_2) * Quat::from_rotation_z(-p.rotation.z)
                        } else {
                            // Unity turns a quad by its particle's angles the other way from a mesh.
                            aligned(turned(-p.rotation), space * along(p.moving, Vec3::Z))
                        };
                        // Mirroring X leaves a quad's texture running the other way along it, as half a turn about Y does.
                        mirror_rotation(to_root * quad) * Quat::from_rotation_y(PI)
                    }
                };
                Drawn {
                    position: mirror(to_root * (position - self.root.translation)),
                    rotation,
                    roll: -p.rotation.z,
                    size: size * spec.look.mode.side(),
                    color: Vec4::new(srgb::decode(color.x), srgb::decode(color.y), srgb::decode(color.z), color.w),
                    velocity: mirror(to_root * velocity),
                }
            })
            .collect()
    }

    /// What a system's particle sizes and speeds scale by.
    fn size_scale(&self, s: usize) -> f32 {
        if self.specs[s].scaling == Scaling::Shape { 1.0 } else { self.scales[s].abs().max_element() }
    }

    fn random(&mut self, s: usize) -> f32 {
        next(&mut self.rng[s])
    }

    fn advance(&mut self, s: usize, real: f32) {
        let spec = self.specs[s].clone();
        let world = self.worlds[s];
        let dt = real * spec.speed_scale;
        let mut died: Vec<Vec3> = vec![];
        let to_world = |p: Vec3| match spec.space {
            Space::World => p,
            Space::Local => world.point(p),
        };
        let gravity = match spec.space {
            Space::World => GRAVITY,
            Space::Local => world.rotation.inverse() * GRAVITY,
        };
        let scrolled = match &spec.noise {
            Some(noise) => {
                let [clock, offset] = &mut self.scroll[s];
                let d = spec.duration.max(1e-4);
                *offset += noise.scroll.at((*clock % d) / d, 0.5) * dt;
                *clock += dt;
                *offset
            }
            None => 0.0,
        };
        // A local-space particle already moves with its emitter, so only a world-space one inherits its velocity.
        let carried = match (&spec.inherit, spec.space) {
            (Some((Inherit::Current, share)), Space::World) => Some((share, self.velocities[s])),
            _ => None,
        };
        self.particles[s].retain_mut(|p| {
            p.age += dt;
            if p.age >= p.lifetime {
                died.push(to_world(p.position));
                return false;
            }
            let t = p.age / p.lifetime;
            let r = unit_random(p.random);
            p.velocity += gravity * p.gravity * dt;
            if let Some((f, f_space)) = &spec.force {
                p.velocity += in_space(Vec3::new(f[0].at(t, r), f[1].at(t, r), f[2].at(t, r)), *f_space, spec.space, &world) * dt;
            }
            if let Some(Limit { speed: limit, dampen, drag, drag_by_size, drag_by_speed }) = &spec.limit {
                let speed = p.velocity.length();
                let l = limit.at(t, r);
                if speed > l && speed > 0.0 {
                    p.velocity *= (speed - (speed - l) * dampen) / speed;
                }
                let speed = p.velocity.length();
                if speed > 0.0 {
                    let disc = if *drag_by_size { std::f32::consts::PI * (p.size / 2.0).max_element().powi(2) } else { 1.0 };
                    let slowed = drag.at(t, r) * disc * if *drag_by_speed { speed * speed } else { 1.0 };
                    p.velocity *= (1.0 - slowed * dt / speed).max(0.0);
                }
            }
            let mut v = p.velocity;
            if let Some((c, v_space, modifier)) = &spec.velocity {
                v += in_space(Vec3::new(c[0].at(t, r), c[1].at(t, r), c[2].at(t, r)), *v_space, spec.space, &world);
                v *= modifier.at(t, r);
            }
            if let Some(noise) = &spec.noise {
                v += noise.velocity(p.position, scrolled, t, r);
            }
            if let Some((share, velocity)) = carried {
                v += velocity * share.at(t, r);
            }
            p.moving = v;
            p.position += v * dt;
            if let Some(Axes { curves: c, separate }) = &spec.rotation_over {
                let z = c[2].at(t, r);
                p.rotation += if *separate { Vec3::new(c[0].at(t, r), c[1].at(t, r), z) } else { Vec3::new(0.0, 0.0, z) } * dt;
            }
            true
        });
        for at in died {
            for e in spec.subs.iter().filter(|e| e.event == Event::Death) {
                if self.random(s) <= e.probability {
                    self.emitters.push(Emitter { system: e.system, time: 0.0, emitting: true, carry: 0.0, last: None, follow: None, at: Some(at) });
                }
            }
        }
        for k in 0..self.emitters.len() {
            if self.emitters[k].system != s {
                continue;
            }
            let mut origin = world;
            if let Some((ps, id)) = self.emitters[k].follow {
                match self.particles[ps].iter().find(|p| p.id == id) {
                    Some(p) => {
                        let ws = self.worlds[ps];
                        origin.translation = match self.specs[ps].space {
                            Space::World => p.position,
                            Space::Local => ws.point(p.position),
                        };
                    }
                    None => {
                        self.emitters[k].follow = None;
                        self.emitters[k].emitting = false;
                        continue;
                    }
                }
            } else if let Some(at) = self.emitters[k].at {
                origin.translation = at;
            }
            if !self.emitters[k].emitting {
                continue;
            }
            let (t0, t1) = (self.emitters[k].time, self.emitters[k].time + dt);
            self.emitters[k].time = t1;
            if t1 <= 0.0 {
                continue;
            }
            // A particle's death plays the system once, though it loops.
            let looping = spec.looping && self.emitters[k].at.is_none();
            let d = spec.duration.max(1e-4);
            let a = t0.max(0.0);
            if !looping && a >= d {
                self.emitters[k].emitting = false;
                continue;
            }
            let b = if looping { t1 } else { t1.min(d) };
            let tn = if looping { (a % d) / d } else { a / d };
            let travel = self.emitters[k].last.map_or(Vec3::ZERO, |l| origin.translation - l);
            let moved = travel.length();
            let velocity = if real > 0.0 { travel / real } else { Vec3::ZERO };
            self.emitters[k].last = Some(origin.translation);
            let (r1, r2) = (self.random(s), self.random(s));
            let e = &mut self.emitters[k];
            e.carry += spec.rate.at(tn, r1) * (b - a) + spec.rate_distance.at(tn, r2) * moved;
            let mut count = e.carry.floor().max(0.0) as usize;
            e.carry -= count as f32;
            if !looping && t1 >= d {
                e.emitting = false;
            }
            for burst in &spec.bursts {
                for (lo, hi) in loop_spans(a, b, d, looping) {
                    let end = hi >= d && !looping;
                    let interval = burst.interval.max(1e-4);
                    let first = ((lo - burst.time) / interval).ceil().max(0.0) as u32;
                    for c in (first..u32::MAX).take(MAX_CYCLES) {
                        let tb = burst.time + c as f32 * interval;
                        if burst.cycles > 0 && c >= burst.cycles || tb > hi || tb == hi && !end {
                            break;
                        }
                        if tb >= lo && self.random(s) <= burst.probability {
                            let r = self.random(s);
                            count += burst.count.at(tn, r).round().max(0.0) as usize;
                        }
                    }
                }
            }
            self.emit(s, count, &origin, velocity, tn, dt);
        }
    }

    /// Births `count` particles at `origin`, an emitter moving at `moving` in the world, `tn` through its duration.
    fn emit(&mut self, s: usize, count: usize, origin: &Transform, moving: Vec3, tn: f32, dt: f32) {
        let spec = self.specs[s].clone();
        let scale = self.size_scale(s);
        let shape_scale = self.scales[s];
        for _ in 0..count {
            if self.particles[s].len() >= spec.max {
                break;
            }
            let mut seed = self.rng[s];
            let mut r = || next(&mut seed);
            let lifetime = spec.lifetime.at(tn, r()).max(1e-4);
            let speed = spec.speed.at(tn, r()) * scale;
            let size = if spec.size3d { Vec3::new(spec.size[0].at(tn, r()), spec.size[1].at(tn, r()), spec.size[2].at(tn, r())) } else { Vec3::splat(spec.size[0].at(tn, r())) };
            let rotation = if spec.rotation3d { Vec3::new(spec.rotation[0].at(tn, r()), spec.rotation[1].at(tn, r()), spec.rotation[2].at(tn, r())) } else { Vec3::new(0.0, 0.0, spec.rotation[2].at(tn, r())) };
            let color = spec.color.at(tn, r());
            let gravity = spec.gravity.at(tn, r());
            let inherited = match &spec.inherit {
                Some((Inherit::Initial, share)) if spec.space == Space::World => moving * share.at(tn, r()),
                _ => Vec3::ZERO,
            };
            let (local, direction) = match &spec.shape {
                Some((shape, shape_spec)) => place(*shape, shape_spec, &mut r),
                None => (Vec3::ZERO, Vec3::Z),
            };
            let random = (r() * u32::MAX as f32) as u32;
            let age = r() * dt;
            self.rng[s] = seed;
            let position = origin.translation + origin.rotation * (shape_scale * local);
            let velocity = origin.rotation * (direction * speed) + inherited;
            let (position, velocity) = match spec.space {
                Space::World => (position, velocity),
                Space::Local => {
                    let inverse = self.worlds[s].rotation.inverse();
                    (inverse * (position - self.worlds[s].translation), inverse * velocity)
                }
            };
            let id = self.next_id;
            self.next_id += 1;
            self.particles[s].push(Particle { id, position: position + velocity * age, velocity, moving: velocity, rotation, size, color, gravity, age, lifetime, random });
            for e in spec.subs.iter().filter(|e| e.event == Event::Birth) {
                if self.random(s) <= e.probability {
                    self.emitters.push(Emitter { system: e.system, time: 0.0, emitting: true, carry: 0.0, last: None, follow: Some((s, id)), at: None });
                }
            }
        }
    }
}

struct Driven {
    system: usize,
    source: ParticleSystem,
    bindings: Vec<Bound>,
}

struct Bound {
    value: usize,
    path: SerializedPath,
    last: f32,
}

struct Plan {
    /// Systems in an order that steps each after every system that emits it as a sub-emitter.
    order: Vec<usize>,
    sub: Vec<bool>,
}

impl Plan {
    fn of(specs: &[Arc<Spec>]) -> Plan {
        let mut sub = vec![false; specs.len()];
        for s in specs {
            for e in &s.subs {
                sub[e.system] = true;
            }
        }
        let mut depth = vec![0usize; specs.len()];
        for _ in 0..specs.len() {
            for (i, s) in specs.iter().enumerate() {
                for e in &s.subs {
                    depth[e.system] = depth[e.system].max(depth[i] + 1).min(specs.len());
                }
            }
        }
        let mut order: Vec<usize> = (0..specs.len()).collect();
        order.sort_by_key(|&i| depth[i]);
        Plan { order, sub }
    }
}

/// The next of an xorshift sequence, in [0, 1).
fn next(x: &mut u32) -> f32 {
    *x ^= *x << 13;
    *x ^= *x >> 17;
    *x ^= *x << 5;
    (*x >> 8) as f32 / (1u32 << 24) as f32
}

/// Brings `value_noise`'s mean magnitude to that of Unity's field, twice the strength.
const NOISE_SPEED: f32 = 3.1;

impl Noise {
    /// The field's velocity at `at` in the simulation's space, `scrolled` along it, `t` through the particle's life.
    /// Unity's field is a slope, so its speed grows with the frequency; damping divides that growth out.
    fn velocity(&self, at: Vec3, scrolled: f32, t: f32, r: f32) -> Vec3 {
        let x = self.strength[0].at(t, r);
        let mut strength = if self.separate { Vec3::new(x, self.strength[1].at(t, r), self.strength[2].at(t, r)) } else { Vec3::splat(x) };
        strength *= NOISE_SPEED * if self.damping { 1.0 } else { self.frequency };
        let mut q = at * self.frequency + Vec3::splat(scrolled);
        let (mut weight, mut field) = (1.0, Vec3::ZERO);
        for _ in 0..self.octaves {
            field += weight * value_noise(q);
            weight *= self.octave_multiplier;
            q *= self.octave_scale;
        }
        strength * field * self.amount.at(t, r)
    }
}

/// Smooth value noise in [-1, 1] on each axis, the three fields independent: random values on the integer lattice
/// blended by the quintic fade, so the field and its slope are continuous.
fn value_noise(q: Vec3) -> Vec3 {
    let i = q.floor();
    let f = q - i;
    let w = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let (x, y, z) = (i.x as i32, i.y as i32, i.z as i32);
    let at = |dx: i32, dy: i32, dz: i32| {
        let h = (x.wrapping_add(dx) as u32).wrapping_mul(0x8da6_b343) ^ (y.wrapping_add(dy) as u32).wrapping_mul(0xd816_3841) ^ (z.wrapping_add(dz) as u32).wrapping_mul(0xcb1a_b31f);
        2.0 * Vec3::new(unit_random(h), unit_random(h ^ 0x1656_67b1), unit_random(h ^ 0x2d2d_d3a5)) - Vec3::ONE
    };
    let edge = |dy: i32, dz: i32| at(0, dy, dz).lerp(at(1, dy, dz), w.x);
    let face = |dz: i32| edge(0, dz).lerp(edge(1, dz), w.y);
    face(0).lerp(face(1), w.z)
}

/// How far `value` lies through `range`, 0 to 1.
fn within(value: f32, [low, high]: [f32; 2]) -> f32 {
    if high > low { ((value - low) / (high - low)).clamp(0.0, 1.0) } else { (value > low) as u8 as f32 }
}

/// The most cycles of one burst a step plays, which only a file's absurd speed and interval pass.
const MAX_CYCLES: usize = 10_000;

fn loop_spans(a: f32, b: f32, d: f32, looping: bool) -> Vec<(f32, f32)> {
    if !looping {
        return vec![(a, b)];
    }
    let (la, lb) = (a % d, a % d + (b - a));
    if lb <= d { vec![(la, lb)] } else { vec![(la, d), (0.0, lb - d)] }
}

/// A point on the shape and its emission direction, in the system's frame, Unity's axes.
fn place(shape: Shape, s: &ShapeSpec, r: &mut impl FnMut() -> f32) -> (Vec3, Vec3) {
    let on_sphere = |r: &mut dyn FnMut() -> f32| {
        let z = 2.0 * r() - 1.0;
        let a = std::f32::consts::TAU * r();
        let q = (1.0 - z * z).max(0.0).sqrt();
        Vec3::new(q * a.cos(), q * a.sin(), z)
    };
    // As Unity's own particles lie: a sphere's and a circle's shell filled evenly, a cone's base from
    // sqrt(1 - thickness) of its radius out, a donut's tube linearly in radius.
    let inner = 1.0 - s.thickness;
    let radial = |r: &mut dyn FnMut() -> f32, from: f32, dims: f32| s.radius * lerp(from, 1.0, r()).powf(1.0 / dims);
    let arc = |r: &mut dyn FnMut() -> f32| s.arc.to_radians() * r();
    let (mut p, mut d) = match shape {
        Shape::Sphere | Shape::Hemisphere => {
            let mut d = on_sphere(r);
            if shape == Shape::Hemisphere {
                d.z = d.z.abs();
            }
            (d * radial(r, inner.powi(3), 3.0), d)
        }
        Shape::Cone | Shape::ConeVolume => {
            let a = arc(r);
            let rad = radial(r, inner, 2.0);
            let (c, sn) = (a.cos(), a.sin());
            let spread = if s.radius > 0.0 { rad / s.radius } else { 0.0 };
            let tilt = s.angle.to_radians() * spread;
            let d = Vec3::new(c * tilt.sin(), sn * tilt.sin(), tilt.cos());
            let p = Vec3::new(c * rad, sn * rad, 0.0);
            if shape == Shape::ConeVolume { (p + d * s.length * r(), d) } else { (p, d) }
        }
        Shape::Box => (Vec3::new(r() - 0.5, r() - 0.5, r() - 0.5), Vec3::Z),
        Shape::Circle => {
            let a = arc(r);
            let d = Vec3::new(a.cos(), a.sin(), 0.0);
            (d * radial(r, inner * inner, 2.0), d)
        }
        Shape::Edge => (Vec3::new(s.radius * (2.0 * r() - 1.0), 0.0, 0.0), Vec3::Y),
        Shape::Donut => {
            let a = arc(r);
            let ring = Vec3::new(a.cos(), a.sin(), 0.0);
            let b = std::f32::consts::TAU * r();
            let tube = (ring * b.cos() + Vec3::Z * b.sin()) * s.donut * lerp(inner, 1.0, r());
            (ring * s.radius + tube, tube.normalize_or_zero())
        }
        Shape::Rectangle => (Vec3::new(r() - 0.5, r() - 0.5, 0.0), Vec3::Z),
        Shape::Point => (Vec3::ZERO, Vec3::Z),
    };
    if s.random_position > 0.0 {
        p += on_sphere(r) * s.random_position * r().cbrt();
    }
    if s.spherical_direction > 0.0 {
        d = d.lerp(p.normalize_or_zero(), s.spherical_direction).normalize_or_zero();
    }
    if s.random_direction > 0.0 {
        d = d.lerp(on_sphere(r), s.random_direction).normalize_or_zero();
    }
    let t = &s.transform;
    // A flat shape emits along the axis its scale leaves nothing of.
    (t.point(p), (t.rotation * (t.scale * d).normalize_or(d)).normalize_or_zero())
}

impl Spec {
    /// `bounds` is the size of the bounds of the mesh the renderer draws, which scales a mesh's pivot.
    fn read(p: &ParticleSystem, index: &HashMap<usize, usize>, bounds: Vec3) -> Spec {
        let s = &p.system;
        let m = module(s, "InitialModule");
        let mm = |f: &BTreeMap<String, Serialized>, k: &str| MinMax::read(f.get(k));
        let enabled = |name: &str| module(s, name).filter(|f| matches!(f.get("enabled"), Some(Serialized::Bool(true))));
        let initial = m.unwrap_or_default();
        let emission = enabled("EmissionModule").unwrap_or_default();
        let bursts = match emission.get("m_Bursts") {
            Some(Serialized::Array(items)) => items
                .iter()
                .filter_map(|b| match b {
                    Serialized::Struct(b) => Some(Burst {
                        time: float(b.get("time")).unwrap_or(0.0),
                        count: MinMax::read(b.get("countCurve")),
                        cycles: int(b.get("cycleCount")).unwrap_or(1).max(0) as u32,
                        interval: float(b.get("repeatInterval")).unwrap_or(0.01),
                        probability: float(b.get("probability")).unwrap_or(1.0),
                    }),
                    _ => None,
                })
                .collect(),
            _ => vec![],
        };
        let shape = enabled("ShapeModule").map(|f| {
            let value = |k: &str| match f.get(k) {
                Some(Serialized::Struct(v)) => float(v.get("value")).unwrap_or(0.0),
                other => float(other).unwrap_or(0.0),
            };
            let kind = match int(f.get("type")).unwrap_or(4) {
                0 | 1 => Shape::Sphere,
                2 | 3 => Shape::Hemisphere,
                4 | 7 => Shape::Cone,
                8 | 9 => Shape::ConeVolume,
                5 | 15 | 16 => Shape::Box,
                10 | 11 => Shape::Circle,
                12 => Shape::Edge,
                17 => Shape::Donut,
                18 => Shape::Rectangle,
                _ => Shape::Point,
            };
            let shell = matches!(int(f.get("type")), Some(1 | 3 | 7 | 9 | 11));
            let v3 = |k: &str, d: Vec3| match f.get(k) {
                Some(Serialized::Vector3(v)) => Vec3::new(v[0], v[1], v[2]),
                _ => d,
            };
            let e = v3("m_Rotation", Vec3::ZERO);
            let spec = ShapeSpec {
                radius: value("radius"),
                thickness: if shell { 0.0 } else { float(f.get("radiusThickness")).unwrap_or(1.0) },
                angle: float(f.get("angle")).unwrap_or(25.0),
                length: float(f.get("length")).unwrap_or(5.0),
                arc: value("arc"),
                donut: float(f.get("donutRadius")).unwrap_or(0.2),
                transform: Transform { translation: v3("m_Position", Vec3::ZERO), rotation: euler(e), scale: v3("m_Scale", Vec3::ONE) },
                random_direction: float(f.get("randomDirectionAmount")).unwrap_or(0.0),
                spherical_direction: float(f.get("sphericalDirectionAmount")).unwrap_or(0.0),
                random_position: float(f.get("randomPositionAmount")).unwrap_or(0.0),
            };
            (kind, spec)
        });
        let space = |f: &BTreeMap<String, Serialized>, k: &str| if matches!(f.get(k), Some(Serialized::Bool(true)) | Some(Serialized::Int(1))) { Space::World } else { Space::Local };
        let velocity = enabled("VelocityModule").map(|f| ([mm(&f, "x"), mm(&f, "y"), mm(&f, "z")], space(&f, "inWorldSpace"), if f.contains_key("speedModifier") { mm(&f, "speedModifier") } else { MinMax::Constant(1.0) }));
        let force = enabled("ForceModule").map(|f| ([mm(&f, "x"), mm(&f, "y"), mm(&f, "z")], space(&f, "inWorldSpace")));
        let limit = enabled("ClampVelocityModule").map(|f| Limit {
            speed: mm(&f, "magnitude"),
            dampen: float(f.get("dampen")).unwrap_or(0.0),
            drag: mm(&f, "drag"),
            drag_by_size: !matches!(f.get("multiplyDragByParticleSize"), Some(Serialized::Bool(false))),
            drag_by_speed: !matches!(f.get("multiplyDragByParticleVelocity"), Some(Serialized::Bool(false))),
        });
        let inherit = enabled("InheritVelocityModule").map(|f| (if int(f.get("m_Mode")) == Some(1) { Inherit::Current } else { Inherit::Initial }, mm(&f, "m_Curve")));
        let noise = enabled("NoiseModule").map(|f| Noise {
            strength: [mm(&f, "strength"), mm(&f, "strengthY"), mm(&f, "strengthZ")],
            separate: matches!(f.get("separateAxes"), Some(Serialized::Bool(true))),
            frequency: float(f.get("frequency")).unwrap_or(0.5).max(0.0),
            damping: !matches!(f.get("damping"), Some(Serialized::Bool(false))),
            octaves: int(f.get("octaves")).unwrap_or(1).clamp(1, 4) as u32,
            octave_multiplier: float(f.get("octaveMultiplier")).unwrap_or(0.5),
            octave_scale: float(f.get("octaveScale")).unwrap_or(2.0),
            scroll: mm(&f, "scrollSpeed"),
            amount: if f.contains_key("positionAmount") { mm(&f, "positionAmount") } else { MinMax::Constant(1.0) },
        });
        let size_over = enabled("SizeModule").map(|f| Axes::read(&f, ["curve", "y", "z"]));
        let rotation_over = enabled("RotationModule").map(|f| Axes::read(&f, ["x", "y", "curve"]));
        let color_over = enabled("ColorModule").map(|f| Colors::read(f.get("gradient")));
        let range = |f: &BTreeMap<String, Serialized>| match f.get("range") {
            Some(Serialized::Vector2(v)) => *v,
            _ => [0.0, 1.0],
        };
        let size_by = enabled("SizeBySpeedModule").map(|f| (Axes::read(&f, ["curve", "y", "z"]), range(&f)));
        let color_by = enabled("ColorBySpeedModule").map(|f| (Colors::read(f.get("gradient")), range(&f)));
        let subs = enabled("SubModule")
            .and_then(|f| match f.get("subEmitters") {
                Some(Serialized::Array(items)) => Some(
                    items
                        .iter()
                        .filter_map(|e| {
                            let Serialized::Struct(e) = e else { return None };
                            let Some(Serialized::Node(n)) = e.get("emitter") else { return None };
                            let event = match int(e.get("type")) {
                                Some(0) => Event::Birth,
                                Some(2) => Event::Death,
                                _ => return None,
                            };
                            Some(SubEmitter { system: *index.get(&(n.0 as usize))?, event, probability: float(e.get("emitProbability")).unwrap_or(1.0) })
                        })
                        .collect(),
                ),
                _ => None,
            })
            .unwrap_or_default();
        let r = &p.renderer;
        let mesh = match r.get("m_Mesh") {
            Some(Serialized::Mesh(m)) => Some(m.0),
            _ => None,
        };
        let max_size = float(r.get("m_MaxParticleSize")).unwrap_or(0.5);
        let mode = match int(r.get("m_RenderMode")) {
            Some(1) => RenderMode::Stretch,
            Some(2) => RenderMode::HorizontalBillboard,
            Some(3) => RenderMode::VerticalBillboard,
            Some(4) => RenderMode::Mesh,
            Some(5) => RenderMode::None,
            // A billboard draws no larger than this share of the view.
            _ if max_size <= 0.0 => RenderMode::None,
            _ => RenderMode::Billboard,
        };
        let bounds = if mode == RenderMode::Mesh { bounds } else { Vec3::ONE };
        let pivot = match r.get("m_Pivot") {
            Some(Serialized::Vector3(v)) => Vec3::new(-v[0], v[1], v[2]) * bounds,
            _ => Vec3::ZERO,
        };
        let look = Look {
            mode,
            alignment: match int(r.get("m_RenderAlignment")) {
                Some(1) => Alignment::World,
                Some(2) => Alignment::Local,
                Some(3) => Alignment::Facing,
                Some(4) => Alignment::Velocity,
                _ => Alignment::View,
            },
            pivot,
            mesh,
            length_scale: float(r.get("m_LengthScale")).unwrap_or(2.0),
            speed_scale: float(r.get("m_VelocityScale")).unwrap_or(0.0),
            max_size: max_size * mode.side(),
        };
        Spec {
            node: p.node.0 as usize,
            duration: float(s.get("lengthInSec")).unwrap_or(5.0),
            looping: matches!(s.get("looping"), Some(Serialized::Bool(true))),
            play_on_awake: !matches!(s.get("playOnAwake"), Some(Serialized::Bool(false))),
            delay: MinMax::read(s.get("startDelay")),
            speed_scale: float(s.get("simulationSpeed")).unwrap_or(1.0),
            space: if int(s.get("moveWithTransform")) == Some(0) { Space::Local } else { Space::World },
            scaling: match int(s.get("scalingMode")) {
                Some(0) => Scaling::Hierarchy,
                Some(2) => Scaling::Shape,
                _ => Scaling::Local,
            },
            seed: int(s.get("randomSeed")).unwrap_or(0) as u32 ^ 0x9e37_79b9,
            max: int(initial.get("maxNumParticles")).unwrap_or(1000).max(0) as usize,
            lifetime: mm(&initial, "startLifetime"),
            speed: mm(&initial, "startSpeed"),
            size: [mm(&initial, "startSize"), mm(&initial, "startSizeY"), mm(&initial, "startSizeZ")],
            size3d: matches!(initial.get("size3D"), Some(Serialized::Bool(true))),
            rotation: [mm(&initial, "startRotationX"), mm(&initial, "startRotationY"), mm(&initial, "startRotation")],
            rotation3d: matches!(initial.get("rotation3D"), Some(Serialized::Bool(true))),
            color: Colors::read(initial.get("startColor")),
            gravity: mm(&initial, "gravityModifier"),
            rate: if emission.is_empty() { MinMax::Constant(0.0) } else { mm(&emission, "rateOverTime") },
            rate_distance: if emission.is_empty() { MinMax::Constant(0.0) } else { mm(&emission, "rateOverDistance") },
            bursts,
            shape,
            velocity,
            force,
            limit,
            inherit,
            noise,
            size_over,
            rotation_over,
            color_over,
            size_by,
            color_by,
            subs,
            look,
        }
    }
}

/// The size of the bounds of the glTF mesh `p`'s renderer draws, from its primitives' position bounds; one without a
/// mesh or bounds, 1.
fn mesh_bounds(avatar: &Avatar, p: &ParticleSystem) -> Vec3 {
    match p.renderer.get("m_Mesh") {
        Some(Serialized::Mesh(m)) => bounds_size(avatar, m.0 as usize).unwrap_or(Vec3::ONE),
        _ => Vec3::ONE,
    }
}

fn bounds_size(avatar: &Avatar, mesh: usize) -> Option<Vec3> {
    let g = &avatar.gltf;
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for primitive in g.get("meshes")?.get(mesh)?.get("primitives")?.as_array()? {
        let accessor = g.get("accessors")?.get(primitive.get("attributes")?.get("POSITION")?.as_u64()? as usize)?;
        let corner = |k: &str| -> Option<Vec3> {
            let v = accessor.get(k)?.as_array()?;
            Some(Vec3::new(v.first()?.as_f64()? as f32, v.get(1)?.as_f64()? as f32, v.get(2)?.as_f64()? as f32))
        };
        lo = lo.min(corner("min")?);
        hi = hi.max(corner("max")?);
    }
    hi.cmpge(lo).all().then_some(hi - lo)
}

fn module(s: &BTreeMap<String, Serialized>, name: &str) -> Option<BTreeMap<String, Serialized>> {
    match s.get(name) {
        Some(Serialized::Struct(f)) => Some(f.clone()),
        _ => None,
    }
}

fn float(s: Option<&Serialized>) -> Option<f32> {
    match s? {
        Serialized::Float(f) => Some(*f),
        Serialized::Int(i) => Some(*i as f32),
        _ => None,
    }
}

fn int(s: Option<&Serialized>) -> Option<i64> {
    match s? {
        Serialized::Int(i) => Some(*i),
        Serialized::Bool(b) => Some(*b as i64),
        Serialized::Float(f) => Some(*f as i64),
        _ => None,
    }
}

/// Unity's Euler degrees, applied Z, then X, then Y.
fn euler(e: Vec3) -> Quat {
    Quat::from_euler(EulerRot::YXZ, e.y.to_radians(), e.x.to_radians(), e.z.to_radians())
}

fn in_space(v: Vec3, given: Space, sim: Space, world: &Transform) -> Vec3 {
    match (given, sim) {
        (Space::World, Space::Local) => world.rotation.inverse() * v,
        (Space::Local, Space::World) => world.rotation * v,
        _ => v,
    }
}

/// The turn that takes a particle along its travel, `up` as near up as it can be; along `up` or standing still, the
/// shortest turn from Z, about X where that is a half turn.
fn along(travel: Vec3, up: Vec3) -> Quat {
    look_rotation(travel, up).unwrap_or_else(|| match travel.normalize_or(Vec3::Z) {
        way if way.z < 1e-6 - 1.0 => Quat::from_rotation_x(PI),
        way => Quat::from_rotation_arc(Vec3::Z, way),
    })
}

fn unit_random(seed: u32) -> f32 {
    let mut x = seed.wrapping_mul(747796405).wrapping_add(2891336453);
    x = ((x >> ((x >> 28) + 4)) ^ x).wrapping_mul(277803737);
    ((x >> 22) ^ x) as f32 / u32::MAX as f32
}

fn mirror(v: Vec3) -> Vec3 {
    Vec3::new(-v.x, v.y, v.z)
}

fn mirror_rotation(q: Quat) -> Quat {
    Quat::from_xyzw(q.x, -q.y, -q.z, q.w)
}

/// A pose in glTF axes in Unity's, or back.
fn unity(t: &Transform) -> Transform {
    Transform { translation: mirror(t.translation), rotation: mirror_rotation(t.rotation), scale: t.scale }
}
