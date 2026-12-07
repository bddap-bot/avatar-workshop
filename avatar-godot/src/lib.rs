//! The evaluation core for Godot: `AvatarModel` reads a model file or a VRM, `AvatarEvaluator` runs its frames and
//! applies their output to the scene Godot's glTF importer built from `AvatarModel.glb()`, and `AvatarAudioLink`
//! computes the AudioLink texture its materials read.

use std::collections::HashMap;

use avatar_core::audio_link::{self, AudioLink};
use avatar_core::evaluate::{Evaluator, Input};
use avatar_core::particles::{Alignment, Look, RenderMode};
use glam::{Quat, Vec3};
use avatar_core::physbones::{HandCollider, Toucher, Transform};
use avatar_core::replay::Replay;
use avatar_core::sps::{Socket, SAMPLES};
use avatar_core::Avatar;
use godot::classes::image::Format;
use godot::classes::{Image, ImageTexture, Json, Material, MeshInstance3D, MultiMeshInstance3D, Node3D, RenderingServer, ShaderMaterial, Skeleton3D};
use godot::prelude::*;

struct AvatarCore;

#[gdextension]
unsafe impl ExtensionLibrary for AvatarCore {}

/// A model, from a model file or a VRM through the core's importer.
#[derive(GodotClass)]
#[class(no_init, base = RefCounted)]
pub struct AvatarModel {
    avatar: Avatar,
    glb: PackedByteArray,
}

#[godot_api]
impl AvatarModel {
    /// The model a `.glb` with `AW_avatar` or a VRM 0.x/1.0 holds, or why it holds none.
    #[func]
    fn read(bytes: PackedByteArray) -> Variant {
        let b = bytes.as_slice();
        let read = match avatar_core::read(b) {
            Ok(a) => Ok((a, bytes.clone())),
            Err(avatar_core::Error::MissingExtension) => avatar_core::vrm::import(b)
                .map_err(|e| e.to_string())
                .and_then(|a| avatar_core::write(&a).map(|g| (a, PackedByteArray::from(g.as_slice()))).map_err(|e| e.to_string())),
            Err(e) => Err(e.to_string()),
        };
        match read {
            Ok((avatar, glb)) => Gd::from_object(AvatarModel { avatar, glb }).to_variant(),
            Err(e) => GString::from(e.as_str()).to_variant(),
        }
    }

    /// The glTF binary whose nodes, meshes, skins and materials the model's indices name.
    #[func]
    fn glb(&self) -> PackedByteArray {
        self.glb.clone()
    }

    /// The `AW_avatar` extension as JSON.
    #[func]
    fn model(&self) -> GString {
        GString::from(serde_json::to_string(&self.avatar.model).expect("a model serializes").as_str())
    }

    /// Material `material`'s Poiyomi AudioLink terms as a dictionary of `avatar_core::audio_link::poiyomi::Terms`'
    /// fields, an absent term null; null for a material without them or out of range.
    #[func]
    fn audio_link(&self, material: i32) -> Variant {
        let terms = usize::try_from(material).ok().and_then(|m| self.avatar.model.materials.get(m)).and_then(audio_link::poiyomi::terms);
        terms.map_or(Variant::nil(), |t| Json::parse_string(serde_json::to_string(&t).expect("terms serialize").as_str()))
    }
}

#[derive(GodotClass)]
#[class(init, base = RefCounted)]
pub struct AvatarAudioLink {
    link: AudioLink,
}

#[godot_api]
impl AvatarAudioLink {
    #[constant]
    const WIDTH: i32 = audio_link::WIDTH as i32;
    #[constant]
    const HEIGHT: i32 = audio_link::HEIGHT as i32;
    #[constant]
    const SAMPLES: i32 = audio_link::SAMPLES as i32;

    /// Steps `delta` seconds after the last step, hearing `samples` as `avatar_core::audio_link::AudioLink::step`
    /// does, and returns the texture's `WIDTH` × `HEIGHT` texels row by row.
    #[func]
    fn step(&mut self, delta: f32, samples: PackedVector2Array) -> PackedFloat32Array {
        let heard = samples.as_slice();
        let heard: Vec<[f32; 2]> = heard[heard.len().saturating_sub(audio_link::SAMPLES)..].iter().map(|s| [s.x, s.y]).collect();
        self.link.step(delta, &heard);
        PackedFloat32Array::from(self.link.texture().as_slice())
    }
}

/// One avatar's hand and finger colliders after a frame, in the world, for the avatars around it.
#[derive(GodotClass)]
#[class(no_init, base = RefCounted)]
pub struct AvatarHands {
    hands: Vec<HandCollider>,
}

/// One avatar's sockets after a frame, in the world, for the plugs of the avatars around it.
#[derive(GodotClass)]
#[class(no_init, base = RefCounted)]
pub struct AvatarSockets {
    sockets: Vec<Socket>,
}

/// One avatar's frames through [`Evaluator`].
#[derive(GodotClass)]
#[class(no_init, base = RefCounted)]
pub struct AvatarEvaluator {
    model: Gd<AvatarModel>,
    evaluator: Evaluator,
    slots: Vec<Vec<u32>>,
    physbones: usize,
    poses: Vec<(usize, Transform)>,
    scene: Option<Scene>,
    replay: Option<Replay>,
}

struct Scene {
    bones: Vec<Option<(Gd<Skeleton3D>, i32)>>,
    nodes: Vec<Option<Gd<Node3D>>>,
    renderers: Vec<Option<Gd<MeshInstance3D>>>,
    materials: Vec<Gd<Material>>,
    shapes: HashMap<(u32, String), i32>,
    renderer_of: HashMap<u32, usize>,
    /// Each plug's bending materials, outline passes included.
    plugs: Vec<Vec<Gd<ShaderMaterial>>>,
    markers: Vec<bool>,
    particles: Vec<Option<Gd<MultiMeshInstance3D>>>,
}

/// A material and the passes drawn after it.
fn passes(m: &Gd<Material>) -> Vec<Gd<ShaderMaterial>> {
    std::iter::successors(m.clone().try_cast::<ShaderMaterial>().ok(), |m| m.get_next_pass().and_then(|n| n.try_cast::<ShaderMaterial>().ok())).collect()
}

/// A plug's rest pose as the vertex shader reads it, its texels in rows of up to 4096.
fn bake_texture(texels: &[[f32; 4]]) -> Option<Gd<ImageTexture>> {
    let width = texels.len().clamp(1, 4096);
    let height = texels.len().div_ceil(width).max(1);
    let mut bytes: Vec<u8> = texels.iter().flatten().flat_map(|f| f.to_le_bytes()).collect();
    bytes.resize(width * height * 16, 0);
    let image = Image::create_from_data(width as i32, height as i32, false, Format::RGBAF, &PackedByteArray::from(bytes.as_slice()))?;
    ImageTexture::create_from_image(&image)
}

/// Scale as column lengths, the sign of a mirror on the first; the rotation from the two longest independent columns,
/// so a bone shrunk to almost nothing (a hidden hand), sheared or flattened along one axis still crosses the boundary.
fn from_godot(t: Transform3D) -> Transform {
    let col = |v: Vector3| Vec3::new(v.x, v.y, v.z);
    let (a, b, c) = (col(t.basis.col_a()), col(t.basis.col_b()), col(t.basis.col_c()));
    let mirror = if a.cross(b).dot(c) < 0.0 { -1.0 } else { 1.0 };
    let scale = Vec3::new(a.length() * mirror, b.length(), c.length());
    let (x, y, z) = ((a * mirror).normalize_or_zero(), b.normalize_or_zero(), c.normalize_or_zero());
    let frame = |u: Vec3, v: Vec3| {
        let w = u.cross(v).normalize_or_zero();
        (w != Vec3::ZERO).then(|| (u, w.cross(u), w))
    };
    let axes = frame(x, y).or_else(|| frame(y, z).map(|(y, z, x)| (x, y, z))).or_else(|| frame(z, x).map(|(z, x, y)| (x, y, z)));
    let rotation = axes.map_or(Quat::IDENTITY, |(x, y, z)| Quat::from_mat3(&glam::Mat3::from_cols(x, y, z)).normalize());
    Transform { translation: Vec3::new(t.origin.x, t.origin.y, t.origin.z), rotation, scale }
}

/// A pose from its parts as given: the quaternion is not normalised.
fn parts(position: Vector3, rotation: Quaternion, scale: Vector3) -> Transform {
    Transform { translation: Vec3::new(position.x, position.y, position.z), rotation: Quat::from_xyzw(rotation.x, rotation.y, rotation.z, rotation.w), scale: Vec3::new(scale.x, scale.y, scale.z) }
}

fn to_godot(t: &Transform) -> Transform3D {
    let (p, q, s) = (t.translation, t.rotation, t.scale);
    let basis = Basis::from_quaternion(Quaternion::new(q.x, q.y, q.z, q.w)) * Basis::from_scale(Vector3::new(s.x, s.y, s.z));
    Transform3D::new(basis, Vector3::new(p.x, p.y, p.z))
}

/// One multimesh instance of a drawn particle, as Godot's buffer holds it: the transform's three rows, the colour, and
/// custom data whose first value is a camera-facing billboard's roll. Stretched billboards draw as plain ones.
fn instance(look: &Look, d: &avatar_core::particles::Drawn, out: &mut [f32]) {
    let size = glam::Mat3::from_diagonal(d.size);
    let faced = look.mode == RenderMode::Stretch || look.mode == RenderMode::Billboard && matches!(look.alignment, Alignment::View | Alignment::Facing);
    let (basis, origin) = match look.mode {
        RenderMode::Mesh => {
            let m = glam::Mat3::from_quat(d.rotation) * size;
            (m, d.position - m * look.pivot)
        }
        RenderMode::HorizontalBillboard => (glam::Mat3::from_rotation_x(-std::f32::consts::FRAC_PI_2) * glam::Mat3::from_rotation_z(d.roll) * size, d.position),
        RenderMode::VerticalBillboard => (size, d.position),
        _ if faced => (size, d.position),
        _ => (glam::Mat3::from_quat(d.rotation) * size, d.position),
    };
    for r in 0..3 {
        out[r * 4..r * 4 + 4].copy_from_slice(&[basis.x_axis[r], basis.y_axis[r], basis.z_axis[r], origin[r]]);
    }
    out[12..16].copy_from_slice(&d.color.to_array());
    out[16] = if faced { d.roll } else { 0.0 };
}

fn who(other: bool) -> Toucher {
    if other {
        Toucher::Other
    } else {
        Toucher::Wearer
    }
}

#[godot_api]
impl AvatarEvaluator {
    /// An evaluator for `model`, or why the core refuses it.
    #[func]
    fn create(model: Gd<AvatarModel>) -> Variant {
        let m = model.bind();
        match Evaluator::new(&m.avatar) {
            Ok(evaluator) => Gd::from_object(AvatarEvaluator {
                model: model.clone(),
                evaluator,
                slots: m.avatar.model.renderers.iter().map(|r| r.materials.iter().map(|x| x.0).collect()).collect(),
                physbones: m.avatar.model.physbones.len(),
                poses: vec![],
                scene: None,
                replay: None,
            })
            .to_variant(),
            Err(e) => GString::from(e.to_string().as_str()).to_variant(),
        }
    }

    /// Binds the scene `apply` writes, once, by glTF node: the skeleton holding it (null for none) and its bone there,
    /// or its own node; each model renderer's mesh instance; and the glTF materials by index. Each renderer takes its
    /// own material slots.
    #[func]
    fn bind(&mut self, skeletons: Array<Variant>, bones: PackedInt32Array, nodes: Array<Variant>, renderers: Array<Variant>, materials: Array<Gd<Material>>) {
        if self.scene.is_some() {
            godot_error!("avatar: a scene is already bound");
            return;
        }
        let count = self.evaluator.parents().len();
        let drawn = self.evaluator.renderer_nodes().len();
        let node = |v: Variant| v.try_to::<Gd<Node3D>>().ok();
        self.scene = Some(Scene {
            bones: (0..count)
                .map(|n| Some((skeletons.get(n)?.try_to::<Gd<Skeleton3D>>().ok()?, bones.get(n).filter(|b| *b >= 0)?)))
                .collect(),
            nodes: (0..count).map(|n| nodes.get(n).and_then(node)).collect(),
            renderers: (0..drawn).map(|r| renderers.get(r).and_then(|v| v.try_to::<Gd<MeshInstance3D>>().ok())).collect(),
            materials: materials.iter_shared().collect(),
            shapes: HashMap::new(),
            renderer_of: self.evaluator.renderer_nodes().iter().enumerate().map(|(r, n)| (*n, r)).collect(),
            plugs: vec![],
            markers: (0..drawn).map(|r| self.evaluator.markers().any(|m| m == r)).collect(),
            particles: vec![],
        });
        let s = self.scene.as_mut().expect("bound");
        for (r, slots) in self.slots.iter().enumerate() {
            let Some(m) = &mut s.renderers[r] else { continue };
            for (slot, material) in slots.iter().enumerate() {
                if let Some(mat) = s.materials.get(*material as usize).filter(|_| (slot as i32) < m.get_surface_override_material_count()) {
                    m.set_surface_override_material(slot as i32, mat);
                }
            }
        }
        for plug in self.evaluator.plugs() {
            let bending: Vec<Gd<ShaderMaterial>> = plug.materials.iter().filter_map(|i| s.materials.get(*i as usize)).flat_map(passes).collect();
            let texture = bake_texture(&plug.texels);
            for m in &bending {
                let mut m = m.clone();
                m.set_shader_parameter("sps_bake", &texture.to_variant());
                m.set_shader_parameter("sps_vertices", &(plug.vertices as i64).to_variant());
            }
            s.plugs.push(bending);
        }
    }

    /// The glTF materials whose vertex shader bends a plug: `AvatarScene` draws each with `sps.gdshaderinc`.
    #[func]
    fn sps_materials(&self) -> PackedInt32Array {
        self.evaluator.plugs().iter().flat_map(|p| p.materials.iter().map(|m| *m as i32)).collect()
    }

    /// The samples of a plug's curve each frame, the size of `sps.gdshaderinc`'s table.
    #[func]
    fn sps_samples() -> i64 {
        SAMPLES as i64
    }

    /// This avatar's sockets after the last frame, named `player` for the avatars around it.
    #[func]
    fn sockets(&self, player: i64) -> Gd<AvatarSockets> {
        Gd::from_object(AvatarSockets { sockets: self.evaluator.sockets(player.cast_unsigned()) })
    }

    /// Binds, after `bind`, each particle system's multimesh, in the model's particle system order: `apply` writes its
    /// live particles into it, a mesh renderer's as its mesh, the rest as unit quads.
    #[func]
    fn bind_particles(&mut self, systems: Array<Variant>) {
        let Some(s) = &mut self.scene else {
            godot_error!("avatar: bind the scene before its particle systems");
            return;
        };
        s.particles = (0..self.evaluator.particles().len()).map(|i| systems.get(i).and_then(|v| v.try_to::<Gd<MultiMeshInstance3D>>().ok())).collect();
    }

    /// Particle system `system`'s renderer settings: `mode`, `alignment` (Unity's names), `mesh`, the glTF mesh a mesh
    /// renderer draws or -1, and `node`, the system's node.
    #[func]
    fn particle_look(&self, system: i32) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some(s) = usize::try_from(system).ok().filter(|s| *s < self.evaluator.particles().len()) else { return d };
        let look = self.evaluator.particles().look(s);
        d.set("mode", format!("{:?}", look.mode));
        d.set("alignment", format!("{:?}", look.alignment));
        d.set("mesh", look.mesh.map_or(-1, |m| m as i64));
        d.set("node", self.evaluator.particles().node(s) as i64);
        d
    }

    fn node(&self, node: i32) -> Option<usize> {
        let n = usize::try_from(node).ok().filter(|n| *n < self.evaluator.parents().len());
        if n.is_none() {
            godot_error!("avatar: no node {node}");
        }
        n
    }

    fn physbone(&self, physbone: i32) -> Option<usize> {
        let p = usize::try_from(physbone).ok().filter(|p| *p < self.physbones);
        if p.is_none() {
            godot_error!("avatar: no PhysBone {physbone}");
        }
        p
    }

    #[func]
    fn set_parameter(&mut self, name: GString, value: f32) {
        self.evaluator.set(&name.to_string(), value)
    }

    /// Whether `name` is a built-in the core knows.
    #[func]
    fn set_builtin(&mut self, name: GString, value: f32) -> bool {
        self.evaluator.set_builtin(&name.to_string(), value)
    }

    #[func]
    fn set_eyes(&mut self, blink: f32, look_y: f32) {
        self.evaluator.set_eyes(blink, look_y)
    }

    /// The head's animated pose in the avatar's root space.
    #[func]
    fn set_head(&mut self, head: Transform3D) {
        self.evaluator.set_head(from_godot(head))
    }

    /// `set_head` from the parts of its pose, as given: no basis decomposed.
    #[func]
    fn set_head_parts(&mut self, position: Vector3, rotation: Quaternion) {
        self.evaluator.set_head(parts(position, rotation, Vector3::ONE))
    }

    /// Sets a node's pose in the avatar's root space for the next `evaluate`, after animation and before dynamics.
    #[func]
    fn pose(&mut self, node: i32, at: Transform3D) {
        let Some(n) = self.node(node) else { return };
        self.poses.push((n, from_godot(at)));
    }

    /// `pose` for each of `nodes`, at the pose of the same index.
    #[func]
    fn pose_all(&mut self, nodes: PackedInt32Array, poses: Array<Transform3D>) {
        if nodes.len() != poses.len() {
            godot_error!("avatar: {} nodes for {} poses", nodes.len(), poses.len());
            return;
        }
        for (node, at) in nodes.as_slice().iter().zip(poses.iter_shared()) {
            if let Some(n) = self.node(*node) {
                self.poses.push((n, from_godot(at)));
            }
        }
    }

    /// `pose` for each of `nodes`, at `frame` times the global pose of the `skeleton` bone of the same index: the
    /// bones are read here, so a host poses many in one call rather than reading each across the boundary itself.
    #[func]
    fn pose_bones(&mut self, skeleton: Gd<Skeleton3D>, frame: Transform3D, bones: PackedInt32Array, nodes: PackedInt32Array) {
        if nodes.len() != bones.len() {
            godot_error!("avatar: {} nodes for {} bones", nodes.len(), bones.len());
            return;
        }
        let count = skeleton.get_bone_count();
        for (bone, node) in bones.as_slice().iter().zip(nodes.as_slice()) {
            if !(0..count).contains(bone) {
                godot_error!("avatar: no bone {bone}");
                continue;
            }
            if let Some(n) = self.node(*node) {
                self.poses.push((n, from_godot(frame * skeleton.get_bone_global_pose(*bone))));
            }
        }
    }

    /// `pose` from the parts of its pose, as given.
    #[func]
    fn pose_parts(&mut self, node: i32, position: Vector3, rotation: Quaternion, scale: Vector3) {
        let Some(n) = self.node(node) else { return };
        self.poses.push((n, parts(position, rotation, scale)));
    }

    /// `evaluate` with the root from the parts of its pose, as given, the animator advancing `animator_dt` seconds while
    /// PhysBones and contacts advance `dt`, as a replay of a recording whose animator clock runs apart.
    #[func]
    fn evaluate_parts(&mut self, dt: f32, animator_dt: f32, position: Vector3, rotation: Quaternion, others: VarArray) {
        self.frame(dt, animator_dt, parts(position, rotation, Vector3::ONE), others)
    }

    /// Before the first frame: the avatar stood loaded `frames` PhysBones steps already, as a recording's did.
    #[func]
    fn stand(&mut self, frames: i64) {
        if self.evaluator.evaluated() || self.replay.is_some() {
            godot_error!("avatar: the avatar has already been evaluated or is replaying");
            return;
        }
        self.evaluator.stand(frames.clamp(0, u32::MAX as i64) as u32);
    }

    /// Before the first frame: plays the script of the reference recording in the directory `dir` (`reference/run.sh`
    /// output) through the core's `Replay`, a frame each `step`, in place of `evaluate`. Why it cannot, or "".
    #[func]
    fn replay(&mut self, dir: GString) -> GString {
        if self.replay.is_some() {
            return GString::from("avatar: a replay is already playing");
        }
        let dir = std::path::PathBuf::from(dir.to_string());
        let model = self.model.clone();
        let made = Replay::new(&model.bind().avatar, &mut self.evaluator, |name| std::fs::read_to_string(dir.join(name)).map_err(|e| format!("{name}: {e}")));
        match made {
            Ok(r) => {
                self.replay = Some(r);
                GString::new()
            }
            Err(e) => GString::from(e.as_str()),
        }
    }

    /// Evaluates the replay's next frame: the recording's frame number, null once its script has ended, or why it
    /// failed.
    #[func]
    fn step(&mut self) -> Variant {
        let Some(r) = &mut self.replay else { return GString::from("avatar: no replay is playing").to_variant() };
        match r.step(&mut self.evaluator) {
            Ok(Some(f)) => (f as i64).to_variant(),
            Ok(None) => Variant::nil(),
            Err(e) => GString::from(e.as_str()).to_variant(),
        }
    }

    /// The avatar root in the world on the replay's last frame.
    #[func]
    fn replay_root(&self) -> Transform3D {
        self.replay.as_ref().map_or(Transform3D::IDENTITY, |r| to_godot(&r.fed().root))
    }

    /// Evaluates a frame `dt` seconds after the last, the avatar root at `root` in the world, with the poses set
    /// since the last frame and `others`: each other avatar's `hands(player)` and `sockets(player)`.
    #[func]
    fn evaluate(&mut self, dt: f32, root: Transform3D, others: VarArray) {
        self.frame(dt, dt, from_godot(root), others)
    }

    fn frame(&mut self, dt: f32, animator_dt: f32, root: Transform, others: VarArray) {
        if self.replay.is_some() {
            godot_error!("avatar: a replay's frames come from `step`");
            return;
        }
        let poses = std::mem::take(&mut self.poses);
        let sockets: Vec<Socket> = others.iter_shared().filter_map(|s| s.try_to::<Gd<AvatarSockets>>().ok()).flat_map(|s| s.bind().sockets.clone()).collect();
        let hands: Vec<HandCollider> = others.iter_shared().filter_map(|h| h.try_to::<Gd<AvatarHands>>().ok()).flat_map(|h| h.bind().hands.clone()).collect();
        self.evaluator.evaluate_clocked(&Input { dt, root, poses: &poses, held: &[], senders: &[], hands: &hands, sockets: &sockets }, animator_dt);
    }

    /// This avatar's hand and finger colliders after the last frame, named `player` for the avatars around it.
    #[func]
    fn hands(&self, player: i64) -> Gd<AvatarHands> {
        Gd::from_object(AvatarHands { hands: self.evaluator.hands(player.cast_unsigned()) })
    }

    /// Writes the last frame's output to the bound scene.
    #[func]
    fn apply(&mut self) {
        let Some(s) = &mut self.scene else { return };
        let e = &self.evaluator;
        let out = e.output();
        for (n, t) in out.locals.iter().enumerate() {
            if let Some((sk, b)) = &mut s.bones[n] {
                let q = t.rotation;
                sk.set_bone_pose_position(*b, Vector3::new(t.translation.x, t.translation.y, t.translation.z));
                sk.set_bone_pose_rotation(*b, Quaternion::new(q.x, q.y, q.z, q.w));
                sk.set_bone_pose_scale(*b, Vector3::new(t.scale.x, t.scale.y, t.scale.z));
            } else if let Some(node) = &mut s.nodes[n] {
                node.set_transform(to_godot(t));
            }
        }
        let renderer = |node: &u32| s.renderer_of.get(node).copied();
        let mut server = RenderingServer::singleton();
        for (r, m) in s.renderers.iter().enumerate() {
            if let Some(m) = m {
                server.instance_set_visible(m.get_instance(), e.shown(r) && !s.markers[r] && m.is_visible_in_tree());
            }
        }
        for (node, shape, w) in &out.blendshapes {
            let Some(m) = renderer(node).and_then(|r| s.renderers[r].as_mut()) else { continue };
            let i = *s.shapes.entry((*node, shape.clone())).or_insert_with(|| m.find_blend_shape_by_name(shape.as_str()));
            if i >= 0 {
                m.set_blend_shape_value(i, w / 100.0);
            }
        }
        for (k, m) in s.particles.iter_mut().enumerate() {
            let Some(m) = m else { continue };
            let p = e.particles();
            let shown = renderer(&(p.node(k) as u32)).is_some_and(|r| e.shown(r));
            server.instance_set_visible(m.get_instance(), shown && m.is_visible_in_tree());
            let Some(mut mm) = m.get_multimesh() else { continue };
            let drawn = if shown { p.drawn(k) } else { vec![] };
            if (mm.get_instance_count() as usize) < drawn.len() {
                mm.set_instance_count(drawn.len().next_power_of_two() as i32);
            }
            let capacity = mm.get_instance_count() as usize;
            mm.set_visible_instance_count(drawn.len() as i32);
            if capacity == 0 {
                continue;
            }
            let mut buffer = vec![0.0f32; capacity * 20];
            for (d, out) in drawn.iter().zip(buffer.chunks_exact_mut(20)) {
                instance(&p.look(k), d, out);
            }
            server.multimesh_set_buffer(mm.get_rid(), &PackedFloat32Array::from(buffer.as_slice()));
        }
        for (node, slot, material) in &out.slots {
            let Some(m) = renderer(node).and_then(|r| s.renderers[r].as_mut()) else { continue };
            if let Some(mat) = s.materials.get(*material as usize).filter(|_| (*slot as i32) < m.get_surface_override_material_count()) {
                m.set_surface_override_material(*slot as i32, mat);
            }
        }
        for (bend, bending) in out.plugs.iter().zip(&s.plugs) {
            let at = bend.as_ref().map_or(Vector4::ZERO, |b| Vector4::new(b.weight, b.scale, b.span, b.shapes.len() as f32)).to_variant();
            let v = |x: Vec3, w: f32| Vector4::new(x.x, x.y, x.z, w);
            let table = bend.as_ref().map(|b| b.samples.iter().flat_map(|s| [v(s.position, s.radius), v(s.forward, 0.0), v(s.up, 0.0)]).collect::<PackedVector4Array>().to_variant());
            let shapes = bend.as_ref().filter(|b| !b.shapes.is_empty()).map(|b| {
                b.shapes.chunks(4).map(|c| Vector4::new(c[0], c.get(1).copied().unwrap_or(0.0), c.get(2).copied().unwrap_or(0.0), c.get(3).copied().unwrap_or(0.0))).collect::<PackedVector4Array>().to_variant()
            });
            for m in bending {
                let mut m = m.clone();
                m.set_shader_parameter("sps_frame", &at);
                if let Some(t) = &table {
                    m.set_shader_parameter("sps_table", t);
                }
                if let Some(c) = &shapes {
                    m.set_shader_parameter("sps_shapes", c);
                }
            }
        }
    }

    /// A node's parent, -1 for one at the top: the core holds a top node at the avatar's root.
    #[func]
    fn parent(&self, node: i32) -> i32 {
        self.node(node).and_then(|n| self.evaluator.parents()[n]).map_or(-1, |p| p as i32)
    }

    /// Whether renderer `r`, in the model's order, draws after the last frame.
    #[func]
    fn shown(&self, r: i32) -> bool {
        usize::try_from(r).ok().filter(|r| *r < self.evaluator.renderer_nodes().len()).is_some_and(|r| self.evaluator.shown(r))
    }

    /// A node's pose in the avatar's root space after the last frame.
    #[func]
    fn space(&self, node: i32) -> Transform3D {
        self.node(node).map_or(Transform3D::IDENTITY, |n| to_godot(&self.evaluator.output().space[n]))
    }

    /// A node's local pose after the last frame.
    #[func]
    fn local(&self, node: i32) -> Transform3D {
        self.node(node).map_or(Transform3D::IDENTITY, |n| to_godot(&self.evaluator.output().locals[n]))
    }

    /// Every animator parameter's value.
    #[func]
    fn parameters(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        for p in self.evaluator.animator().parameters() {
            d.set(&GString::from(p.name.as_str()).to_variant(), &p.value.to_variant());
        }
        d
    }

    /// The saved expression parameters' values.
    #[func]
    fn saved(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        for (n, v) in self.evaluator.animator().saved() {
            d.set(&GString::from(n.as_str()).to_variant(), &v.to_variant());
        }
        d
    }

    /// Each layer's state as `playable:layer:name` → `current` or `current -> next`.
    #[func]
    fn states(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        for s in self.evaluator.animator().states() {
            let at = match &s.next {
                Some(n) => format!("{} -> {n}", s.current),
                None => s.current.clone(),
            };
            d.set(&GString::from(format!("{}:{}:{}", s.playable, s.layer, s.name).as_str()).to_variant(), &GString::from(at.as_str()).to_variant());
        }
        d
    }

    /// The material properties the animator binds after the last frame, each `[renderer node, property, value]`.
    #[func]
    fn materials(&self) -> VarArray {
        self.evaluator.output().materials.iter().map(|(n, p, v)| { let mut a = VarArray::new(); a.push(&(*n as i64).to_variant()); a.push(&GString::from(p.as_str()).to_variant()); a.push(&v.to_variant()); a }.to_variant()).collect()
    }

    /// The nodes each PhysBone moves, root first.
    #[func]
    fn physbone_bones(&self, physbone: i32) -> PackedInt32Array {
        self.physbone(physbone).map_or_else(PackedInt32Array::new, |p| self.evaluator.physbones().bones(p).map(|n| n as i32).collect())
    }

    /// Grabs `node` of `physbone` with a hand at `at` in the world; whether the grab filter lets it hold.
    #[func]
    fn grab(&mut self, physbone: i32, node: i32, at: Vector3, other: bool) -> bool {
        let (Some(p), Some(n)) = (self.physbone(physbone), self.node(node)) else { return false };
        self.evaluator.grab(p, n, Vec3::new(at.x, at.y, at.z), who(other))
    }

    #[func]
    fn hold(&mut self, physbone: i32, at: Vector3) {
        if let Some(p) = self.physbone(physbone) {
            self.evaluator.hold(p, Vec3::new(at.x, at.y, at.z))
        }
    }

    #[func]
    fn release(&mut self, physbone: i32, pose: bool, other: bool) {
        if let Some(p) = self.physbone(physbone) {
            self.evaluator.release(p, pose, who(other))
        }
    }
}
