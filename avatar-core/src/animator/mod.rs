//! VRChat's playable layers and parameters: Unity's state machines, blend trees and clip sampling, the
//! expression and built-in parameters, and the state behaviours, run as VRChat runs them.

mod face;
mod hash;
mod machine;
pub mod human;
pub mod motion;
mod random;

use hash::{Digest, HashMap, HashSet};
use std::rc::Rc;

/// A motion's value for each target it writes, and whether only an animated transform's undriven components put it
/// there, in target order.
pub(crate) struct Pose(Vec<(u32, f32, bool)>);

impl Pose {
    pub(crate) fn bits_eq(&self, other: &Pose) -> bool {
        self.0.len() == other.0.len() && self.0.iter().zip(&other.0).all(|(a, b)| a.0 == b.0 && a.1.to_bits() == b.1.to_bits() && a.2 == b.2)
    }

    fn get(&self, t: u32) -> Option<(f32, bool)> {
        self.0.binary_search_by_key(&t, |x| x.0).ok().map(|k| (self.0[k].1, self.0[k].2))
    }

    fn contains(&self, t: u32) -> bool {
        self.get(t).is_some()
    }

    fn iter(&self) -> impl Iterator<Item = (u32, f32, bool)> + '_ {
        self.0.iter().copied()
    }

    /// This pose with what `fresh` gives in place of every target `only` marks.
    fn merged(&self, only: &[bool], fresh: Pose) -> Pose {
        let mut out = Vec::with_capacity(self.0.len().max(fresh.0.len()));
        let mut fresh = fresh.0.into_iter().peekable();
        for &e in self.0.iter().filter(|e| !only[e.0 as usize]) {
            while let Some(f) = fresh.next_if(|f| f.0 < e.0) {
                out.push(f);
            }
            out.push(e);
        }
        out.extend(fresh);
        Pose(out)
    }
}


use crate::model::{
    Axis, Behaviour, BlendAlgorithm, BodyPart, ControlledLayer, DriverEntry, LayerBlending, MaterialProperty, Motion,
    ParameterValue, PlayableLayerType, TrackingType,
};
use crate::Avatar;

pub use machine::Kind;
use machine::{ControllerRt, Entered, From};
use motion::{axis_index, CompiledClip, Leaf, Target, Targets};
pub use random::UnityRandom;

/// VRChat's built-in parameters with the value each holds when the host gives none.
pub const BUILT_INS: &[(&str, Kind, f32)] = &[
    ("IsLocal", Kind::Bool, 1.0),
    ("Viseme", Kind::Int, 0.0),
    ("Voice", Kind::Float, 0.0),
    ("GestureLeft", Kind::Int, 0.0),
    ("GestureRight", Kind::Int, 0.0),
    ("GestureLeftWeight", Kind::Float, 0.0),
    ("GestureRightWeight", Kind::Float, 0.0),
    ("AngularY", Kind::Float, 0.0),
    ("VelocityX", Kind::Float, 0.0),
    ("VelocityY", Kind::Float, 0.0),
    ("VelocityZ", Kind::Float, 0.0),
    ("VelocityMagnitude", Kind::Float, 0.0),
    ("Upright", Kind::Float, 1.0),
    ("Grounded", Kind::Bool, 1.0),
    ("Seated", Kind::Bool, 0.0),
    ("AFK", Kind::Bool, 0.0),
    ("TrackingType", Kind::Int, 3.0),
    ("VRMode", Kind::Int, 0.0),
    ("MuteSelf", Kind::Bool, 0.0),
    ("InStation", Kind::Bool, 0.0),
    ("Earmuffs", Kind::Bool, 0.0),
    ("IsAnimatorEnabled", Kind::Bool, 1.0),
    ("PreviewMode", Kind::Int, 0.0),
    ("ScaleModified", Kind::Bool, 0.0),
    ("ScaleFactor", Kind::Float, 1.0),
    ("ScaleFactorInverse", Kind::Float, 1.0),
    ("EyeHeightAsMeters", Kind::Float, 0.0),
    ("EyeHeightAsPercent", Kind::Float, 0.0),
    ("IsOnFriendsList", Kind::Bool, 0.0),
    ("AvatarVersion", Kind::Int, 3.0),
];

const BUILT_IN_COUNT: usize = BUILT_INS.len();

/// Where a built-in stands in [`BUILT_INS`].
const fn built_in(name: &str) -> usize {
    let mut i = 0;
    loop {
        let (a, b) = (BUILT_INS[i].0.as_bytes(), name.as_bytes());
        let mut same = a.len() == b.len();
        let mut k = 0;
        while same && k < a.len() {
            same = a[k] == b[k];
            k += 1;
        }
        if same {
            return i;
        }
        i += 1;
    }
}

const VISEME: usize = built_in("Viseme");
const GESTURES: [(usize, usize); 2] = [(built_in("GestureLeft"), built_in("GestureLeftWeight")), (built_in("GestureRight"), built_in("GestureRightWeight"))];
const VELOCITY: [usize; 3] = [built_in("VelocityX"), built_in("VelocityY"), built_in("VelocityZ")];
const VELOCITY_MAGNITUDE: usize = built_in("VelocityMagnitude");
const SEATED: usize = built_in("Seated");
const TRACKING_TYPE: usize = built_in("TrackingType");
const IS_LOCAL: usize = built_in("IsLocal");
const IS_ON_FRIENDS_LIST: usize = built_in("IsOnFriendsList");
const AVATAR_VERSION: usize = built_in("AvatarVersion");
const EYE_HEIGHT: [usize; 2] = [built_in("EyeHeightAsMeters"), built_in("EyeHeightAsPercent")];

/// The playable layers in the order VRChat stacks them.
pub const PLAYABLE_ORDER: [PlayableLayerType; 8] = [
    PlayableLayerType::Base,
    PlayableLayerType::Additive,
    PlayableLayerType::Sitting,
    PlayableLayerType::TPose,
    PlayableLayerType::IkPose,
    PlayableLayerType::Gesture,
    PlayableLayerType::Action,
    PlayableLayerType::Fx,
];

/// A parameter as the avatar holds it: an expression parameter, or one only a controller declares.
#[derive(Clone, Debug)]
pub struct Parameter {
    pub name: String,
    pub kind: Kind,
    pub value: f32,
    pub synced: bool,
    pub saved: bool,
    pub expression: bool,
    last: Option<f32>,
}

enum Settled {
    Off,
    /// How many steps to blend before comparing signatures again: a frame that changed what it read rarely settles on
    /// the next, and the comparison reads all a blend reads.
    Cold(u8),
    /// The signature of a blend that left everything it reads as it found it, and what it gave.
    Warm(Digest, Vec<f32>),
}

/// Steps a blend that did not settle waits before trying again.
const SETTLE_BACKOFF: u8 = 8;

struct Blend {
    start: f32,
    goal: f32,
    duration: f32,
    began: f64,
}

impl Blend {
    fn at(&self, now: f64) -> (f32, bool) {
        if self.duration <= 0.0 {
            return (self.goal, true);
        }
        let amt = ((now - self.began) as f32) / self.duration;
        if amt >= 1.0 {
            return (self.goal, true);
        }
        (self.start + (self.goal - self.start) * amt.clamp(0.0, 1.0), false)
    }
}

struct Playable {
    /// What each layer last wrote of the human pose.
    layer_human: Vec<HashMap<u32, f32>>,
    /// What each layer last said, animator parameters included, with each target's cover, which a state without write
    /// defaults and without a motion repeats; a state without a motion that writes defaults clears it. An override
    /// layer's is its pose while a state with a motion played; an additive layer's the offsets it added on its last
    /// frame outside such a state.
    said: Vec<Said>,
    kind: PlayableLayerType,
    rt: ControllerRt,
    /// Per built-in, the controller parameter it sets.
    built_ins: [Option<usize>; BUILT_IN_COUNT],
    /// Per avatar parameter, the controller parameter of its name.
    parameters: Vec<Option<usize>>,
    weight: f32,
    blend: Option<Blend>,
    layer_blends: HashMap<usize, Blend>,
    /// Muscles the mask lets through; None passes everything.
    muscles: Option<Vec<BodyPart>>,
    bound: Vec<u32>,
    /// How many of the controller's layers bind each target.
    binders: Vec<u8>,
    first_bindings: Vec<u32>,
    /// Per layer, whether a clip it plays drives an animator parameter.
    drives_parameters: Vec<bool>,
    /// Per layer, the states that give the human pose: those whose motion holds a humanoid clip, at any weight, and
    /// those with no motion, which hold what the layer last wrote. None of a layer playing no humanoid clip.
    poses: Vec<HashSet<crate::model::StateId>>,
    /// Per layer, every slot of each renderer it binds a slot of: Unity writes a renderer's slots together.
    slots: Vec<Vec<u32>>,
    /// Whether an additive motion has played since the last empty state with write defaults.
    played: Vec<bool>,
    /// On a generic rig, the last controller output for positions and blendshapes and the last
    /// override for other properties. Idle layers can supply a blendshape instead.
    held: Vec<f32>,
    /// Whether one of its layers has entered a state with a motion or a transition, at some weight.
    sounded: bool,
    /// The targets an additive layer of this controller adds to: those it binds, and every generic property another
    /// controller binds that no later playable does, which would write over it. Without a humanoid rig, every generic
    /// property any controller binds, which its states without write defaults also hold.
    reach: Vec<u32>,
    /// What its states without write defaults repeat of what they hold: `bound` on a humanoid avatar, `reach`
    /// without, less what rests at its default unwritten, the human pose, and with a humanoid rig the animator
    /// parameters.
    repeats: Vec<u32>,
    layer_masks: Vec<Option<Mask>>,
    /// The humanoid targets the controller binds that its masks admit.
    human: Vec<u32>,
    /// Per target, where it first stands in `human`.
    human_at: Vec<u32>,
    /// Per target, whether it is one of `human`.
    whole: Vec<bool>,
}

/// What a layer last said: its own values, then, from a state without write defaults, what its playable repeats that
/// they leave out, at the held values of that frame.
#[derive(Clone, Default)]
struct Said {
    own: Vec<(u32, f32, f32)>,
    /// The targets of `own` in order.
    written: Vec<u32>,
    /// The layer's repeats as held then.
    repeats: Option<Rc<Vec<(u32, f32)>>>,
    /// Which remembered layer pose `own` came from.
    from: Option<u64>,
}

impl Said {
    fn iter(&self) -> impl Iterator<Item = (u32, f32, f32)> + '_ {
        let repeated = self.repeats.iter().flat_map(|held| held.iter().filter(|x| self.written.binary_search(&x.0).is_err()).map(|&(t, v)| (t, v, 1.0)));
        self.own.iter().copied().chain(repeated)
    }

    fn clear(&mut self) {
        *self = Said::default();
    }
}

#[derive(Clone)]
struct Mask {
    parts: Vec<BodyPart>,
    nodes: Option<HashMap<u32, bool>>,
}

impl Accum {
    /// Every target at its default, as far as `cov` covers it, and nothing written.
    fn reset(&mut self, cov: &[f32], defaults: &[f32]) {
        let n = cov.len();
        self.sum.clear();
        self.sum.extend(cov.iter().zip(defaults).map(|(c, d)| c * d));
        self.cov.clear();
        self.cov.extend_from_slice(cov);
        for v in [&mut self.touched, &mut self.wrote] {
            v.clear();
            v.resize(n, false);
        }
        self.overridden.clear();
        self.overridden.resize(n, None);
    }
}

#[derive(Default)]
struct Accum {
    sum: Vec<f32>,
    cov: Vec<f32>,
    touched: Vec<bool>,
    /// Whether a layer wrote the target this frame, with some weight.
    wrote: Vec<bool>,
    /// Idle layers' blendshape fill, then the value after the last override writing each target.
    overridden: Vec<Option<f32>>,
}

/// The parts a tracking-control behaviour sets, in the order of its fields.
pub const TRACKED_PARTS: [&str; 10] =
    ["head", "leftHand", "rightHand", "hip", "leftFoot", "rightFoot", "leftFingers", "rightFingers", "eyes", "mouth"];
const EYES: usize = 8;
pub const MOUTH: usize = 9;

/// A temporary pose space waiting out its delays: the SDK's, then the emulator's, which waits `delay_time` seconds
/// again from the frame the SDK applies it. The SDK measures a fixed delay on Unity's clock rounded to single precision,
/// the emulator on the clock itself, so the same delay entered on different frames can take one frame more.
struct PoseSpace {
    enter: bool,
    playable: usize,
    layer: usize,
    state: crate::model::StateId,
    sdk_wait: SdkWait,
    delay: f32,
    applied: Option<f64>,
}

enum SdkWait {
    Since(f32),
    Normalized { seconds: f32, waited: f32 },
}

pub struct Animator {
    targets: Targets,
    /// On a humanoid rig, what the frame's result last was for each target some layer wrote: a controller's first
    /// layer playing a motion without write defaults gives it to every target no layer up to it wrote. A
    /// write-defaults state's target counts as written only when a leaf at weight writes it, so a value such a state
    /// fills in for its unweighted leaves is not kept, as the blend duration probe's first tree without write
    /// defaults shows. Without a humanoid rig each playable holds its own (`Playable::held`), fed by every write: the
    /// generic-rig hold probes' held positions follow writes no leaf at weight made.
    kept: Vec<f32>,
    /// Whether some clip writes the target other than at its rest value beside an animated component.
    curved: Vec<bool>,
    /// Per target, 1 where the layers' blend starts from its default, 0 where it rests there unwritten.
    covered: Vec<f32>,
    /// The body's, root motion's and IK goals' targets.
    quads: Vec<[u32; 7]>,
    /// Each target's mask body part: a muscle's, Body for the rest.
    parts: Vec<BodyPart>,
    /// What tracking-control behaviours last set for each of [`TRACKED_PARTS`]; NoChange until one does.
    pub tracking: [TrackingType; 10],
    pub locomotion_disabled: bool,
    /// The view position in the avatar's space, moved by temporary pose spaces.
    pub view: glam::Vec3,
    default_view: glam::Vec3,
    /// The avatar root's scale, and the view position in metres in the head bone's rest space: the host gives the
    /// head's pose in metres from the root.
    head_view: Option<(glam::Vec3, glam::Vec3)>,
    /// The head bone's pose in the avatar's space after this frame's animation, from the host.
    head: Option<crate::physbones::Transform>,
    pose_spaces: Vec<PoseSpace>,
    /// Muscles of bones the avatar lacks, which Unity's human stream holds at rest.
    boneless: Vec<u32>,
    /// The rotation components a crossfade blends as quaternions, negating a destination in the other hemisphere from
    /// its source as Unity does: first the body's and IK goals', which Unity's human pose holds as unit quaternions,
    /// then each node's.
    rotations: Vec<[u32; 4]>,
    /// How many of `rotations` are the body's and IK goals'.
    human_rotations: usize,
    /// Per target, which of `rotations` it is a component of, and which component.
    quad_of: Vec<Option<(u32, u8)>>,
    /// The body's targets (position, then rotation), and each IK goal's with its rest from the body: the animator
    /// blends a goal as the body it follows, and Unity's human stream holds it at its rest from there.
    body: Option<[u32; 7]>,
    /// Without a humanoid rig no playable carries a human pose, and each controller runs its own stream.
    humanoid: bool,
    /// The root motion's targets, a transform like the body's.
    motion: Option<[u32; 7]>,
    goals: Vec<([u32; 7], glam::Vec3, glam::Quat)>,
    /// Every target as Unity's stream holds it.
    values: Vec<f32>,
    clips: Vec<CompiledClip>,
    defaults: Vec<f32>,
    /// Every target as the layers blend it: an IK goal before its rest offset.
    blended: Vec<f32>,
    playables: Vec<Playable>,
    parameters: Vec<Parameter>,
    index: HashMap<String, usize>,
    behaviours: Vec<Behaviour>,
    /// The built-ins in [`BUILT_INS`] order as the host last set them, and as normalized last frame.
    builtins: [f32; BUILT_IN_COUNT],
    normalized: [f32; BUILT_IN_COUNT],
    /// Per built-in, the avatar parameter of its name and kind that it sets.
    built_in_parameters: [Option<usize>; BUILT_IN_COUNT],
    old_weights: [f32; 2],
    prev_seated: bool,
    time: f64,
    random: UnityRandom,
    face: face::Face,
    /// Lip sync's and the eyelids' shapes no controller binds, which keep their last value once handed to animation.
    unbound_face: (Vec<u32>, Vec<u32>),
    blink: f32,
    look_x: f32,
    look_y: f32,
    /// The [`signature`](Self::signature) of a blend that left everything it reads as it found it, with what it gave:
    /// a frame that finds the same takes it again.
    settled: Settled,
    reused: bool,
    /// Reused by `evaluate` so a frame allocates no per-target flags: the Frame's musl malloc is slow.
    marks: std::cell::RefCell<Marks>,
    /// Reused by `mix`, so a frame writes the memory the last one did instead of new.
    mixing: Mixing,
}

#[derive(Default)]
struct Mixing {
    acc: Accum,
    /// A controller's own stream without a humanoid rig, beside the stack's.
    stream: Accum,
    /// The stack beneath a playable at each of its human targets.
    below: Vec<(f32, f32, bool)>,
}

#[derive(Default)]
struct Marks {
    written: Vec<bool>,
    keeps: Vec<bool>,
    /// All false between layers: each layer that sets some clears them.
    posed: Vec<bool>,
}

pub struct LayerState {
    pub playable: usize,
    pub layer: usize,
    pub name: String,
    pub current: String,
    pub current_time: f32,
    pub next: Option<String>,
    pub next_time: Option<f32>,
}

/// A target's value as the avatar was authored, which it keeps while nothing animates it.
pub fn authored(avatar: &Avatar, t: &Target) -> f32 {
    let rest = crate::physbones::Nodes::read(avatar).map(|n| n.rest).unwrap_or_default();
    default_of(avatar, t, &rest)
}

/// Each target's value as the avatar was authored.
pub fn authored_all(avatar: &Avatar, targets: &Targets) -> Vec<f32> {
    let rest = crate::physbones::Nodes::read(avatar).map(|n| n.rest).unwrap_or_default();
    targets.list.iter().map(|t| default_of(avatar, t, &rest)).collect()
}

/// What a material property binding on renderer `node` reads before animation writes it: the first of the renderer's
/// materials whose shader declares the property, a texture's `_ST` as its tiling and offset.
pub(crate) fn material_default(avatar: &Avatar, node: u32, prop: &str) -> f32 {
    let m = &avatar.model;
    let (base, i) = crate::model::material_channel(prop);
    let Some(r) = m.renderers.iter().find(|r| r.node.0 == node) else { return 0.0 };
    if let Some(texture) = base.strip_suffix("_ST") {
        let found = r.materials.iter().filter_map(|i| m.materials.get(i.0 as usize)).find_map(|x| x.declared.get(texture));
        if let Some(MaterialProperty::Texture(t)) = found {
            return [t.tiling[0], t.tiling[1], t.offset[0], t.offset[1]][i.unwrap_or(0)];
        }
    }
    let Some(p) = r.materials.iter().filter_map(|i| m.materials.get(i.0 as usize)).find_map(|x| x.declared.get(base)) else { return 0.0 };
    match (p, i) {
        (MaterialProperty::Float(v), _) => *v,
        (MaterialProperty::Int(v), _) => *v as f32,
        (MaterialProperty::Color(v) | MaterialProperty::Vector(v), Some(i)) => v[i],
        (MaterialProperty::Color(v) | MaterialProperty::Vector(v), None) => v[0],
        (MaterialProperty::Texture(_), _) => 0.0,
    }
}

fn default_of(avatar: &Avatar, t: &Target, rest: &[crate::physbones::Transform]) -> f32 {
    let m = &avatar.model;
    match t {
        Target::NodeActive(n) => m.nodes.get(*n as usize).map_or(1.0, |x| x.active as u8 as f32),
        Target::RendererEnabled(n) => m.renderers.iter().find(|r| r.node.0 == *n).map_or(1.0, |r| r.enabled as u8 as f32),
        Target::BlendShape(n, name) => {
            let node = &avatar.gltf["nodes"][*n as usize];
            let Some(mesh) = node["mesh"].as_u64() else { return 0.0 };
            let names = &avatar.gltf["meshes"][mesh as usize]["extras"]["targetNames"];
            let Some(i) = names.as_array().and_then(|a| a.iter().position(|x| x.as_str() == Some(name))) else { return 0.0 };
            let weights = if node["weights"].is_array() { &node["weights"] } else { &avatar.gltf["meshes"][mesh as usize]["weights"] };
            weights[i].as_f64().unwrap_or(0.0) as f32 * 100.0
        }
        Target::MaterialProperty(n, prop) => material_default(avatar, *n, prop),
        Target::Translation(n, a) => rest.get(*n as usize).map_or(0.0, |r| r.translation[axis_index(*a)]),
        Target::Rotation(n, a) => rest.get(*n as usize).map_or(0.0, |r| {
            let q = r.rotation;
            [q.x, q.y, q.z, q.w][axis_index(*a)]
        }),
        Target::Scale(n, a) => rest.get(*n as usize).map_or(1.0, |r| r.scale[axis_index(*a)]),
        Target::Slot(n, s) => m
            .renderers
            .iter()
            .find(|r| r.node.0 == *n)
            .and_then(|r| r.materials.get(*s as usize))
            .map_or(-1.0, |x| x.0 as f32),
        Target::PhysBone(i, f) => m.physbones.get(*i as usize).map_or(0.0, |p| {
            let permission = |x: &crate::model::Permission| match (x.allow_self, x.allow_others) {
                (false, false) => 0.0,
                (true, true) => 1.0,
                _ => 2.0,
            };
            match f.as_str() {
                "m_Enabled" => p.enabled as u8 as f32,
                "allowCollision" => permission(&p.collision),
                "allowGrabbing" => permission(&p.grabbing),
                "allowPosing" => permission(&p.posing),
                _ => 0.0,
            }
        }),
        Target::Muscle(n) if human::is_goal_w(n) => 1.0,
        Target::ParticleSystem(n, p) => m.particle_systems.iter().find(|s| s.node.0 == *n).and_then(|s| s.value(p)).unwrap_or(0.0),
        Target::Constraint(i, f) => m.constraints.get(*i as usize).map_or(0.0, |c| constraint_field(c, f)),
        Target::ContactSender(i, f) => m.contacts.senders.get(*i as usize).map_or(0.0, |c| match f.as_str() {
            "m_Enabled" => c.enabled as u8 as f32,
            _ => 0.0,
        }),
        Target::ContactReceiver(i, f) => m.contacts.receivers.get(*i as usize).map_or(0.0, |c| match f.as_str() {
            "m_Enabled" => c.enabled as u8 as f32,
            "allowSelf" => c.allow_self as u8 as f32,
            "allowOthers" => c.allow_others as u8 as f32,
            "localOnly" => c.local_only as u8 as f32,
            "minVelocity" => match c.receiver_type {
                crate::model::ReceiverType::OnEnter { min_velocity } => min_velocity,
                _ => 0.0,
            },
            _ => 0.0,
        }),
        _ => 0.0,
    }
}

/// A constraint field's authored value, by the name a curve binds it with, signed as the model holds it.
fn constraint_field(c: &crate::model::Constraint, field: &str) -> f32 {
    use crate::model::ConstraintKind::*;
    let (name, axis) = match field.rsplit_once('.') {
        Some((n, a)) if a.len() == 1 && "xyz".contains(a) => (n, Some("xyz".find(a).unwrap())),
        _ => (field, None),
    };
    if let Some(rest) = name.strip_prefix("Sources.source") {
        let Some((k, f)) = rest.split_once('.') else { return 0.0 };
        let Some(src) = k.parse::<usize>().ok().and_then(|k| c.sources.get(k)) else { return 0.0 };
        return match (f, axis) {
            ("Weight", None) => src.weight,
            ("ParentPositionOffset", Some(a)) => src.position_offset[a],
            ("ParentRotationOffset", Some(a)) => src.rotation_offset[a],
            _ => 0.0,
        };
    }
    let channel = |which: &str| match (&c.kind, which) {
        (Parent { position, .. } | Position { position }, "Position") => Some(position),
        (Parent { rotation, .. } | Rotation { rotation } | Aim { rotation, .. } | LookAt { rotation, .. }, "Rotation") => Some(rotation),
        (Scale { scale }, "Scale") => Some(scale),
        _ => None,
    };
    match (name, axis) {
        ("m_Enabled", None) => c.enabled as u8 as f32,
        ("IsActive", None) => c.is_active as u8 as f32,
        ("GlobalWeight", None) => c.weight,
        ("FreezeToWorld", None) => c.freeze_to_world as u8 as f32,
        ("SolveInLocalSpace", None) => c.solve_in_local_space as u8 as f32,
        (n, Some(a)) => {
            let (which, part) = ["Offset", "AtRest"].iter().find_map(|p| n.strip_suffix(p).map(|w| (w, *p))).unwrap_or((n, ""));
            match (channel(which), part) {
                (Some(ch), "Offset") => ch.offset[a],
                (Some(ch), "AtRest") => ch.at_rest[a],
                _ => 0.0,
            }
        }
        _ => 0.0,
    }
}

fn controlled(l: ControlledLayer) -> PlayableLayerType {
    match l {
        ControlledLayer::Action => PlayableLayerType::Action,
        ControlledLayer::Fx => PlayableLayerType::Fx,
        ControlledLayer::Gesture => PlayableLayerType::Gesture,
        ControlledLayer::Additive => PlayableLayerType::Additive,
    }
}

/// The model's clips as the animator samples them, in the model's order, and the targets they write.
pub fn compile_clips(avatar: &Avatar) -> (Targets, Vec<CompiledClip>) {
    let m = &avatar.model;
    let mut targets = Targets::default();
    let mut clips: Vec<CompiledClip> = m.clips.iter().map(|c| CompiledClip::compile(c, &mut targets)).collect();
    let muscle_targets: Vec<u32> =
        (0..targets.len() as u32).filter(|&t| matches!(&targets.list[t as usize], Target::Muscle(n) if human::goal(n).is_none())).collect();
    for c in &mut clips {
        c.complete_human_pose(&muscle_targets, &targets, m.humanoid.rest.as_ref());
    }
    for i in 0..clips.len() {
        let Some((r, _)) = clips[i].reference else { continue };
        let referenced = clips[r as usize].writes.clone();
        let unreferenced = |v: &CompiledClip| -> Vec<(u32, f32)> {
            v.writes.iter().filter(|t| targets.list[**t as usize].generic() && !v.fills(**t) && referenced.binary_search(t).is_err()).map(|&t| (t, targets.list[t as usize].identity())).collect()
        };
        let c = &mut clips[i];
        c.unreferenced = unreferenced(c);
        if let Some(m) = c.mirrored.as_deref_mut() {
            m.unreferenced = unreferenced(m);
        }
    }
    (targets, clips)
}

impl Animator {
    pub fn new(avatar: &Avatar) -> Animator {
        let m = &avatar.model;
        let humanoid = !m.humanoid.bones.is_empty();
        let (mut targets, clips) = compile_clips(avatar);
        let face = face::Face::new(&m.descriptor, &m.clips, &mut targets);
        let anim_params = |c: u32| -> Vec<String> {
            clips[c as usize]
                .writes
                .iter()
                .filter_map(|&t| match &targets.list[t as usize] {
                    Target::AnimatorParameter(n) => Some(n.clone()),
                    _ => None,
                })
                .collect()
        };
        let defaults = authored_all(avatar, &targets);
        let mut playables = Vec::new();
        for kind in PLAYABLE_ORDER {
            let Some(layer) = m.layers.get(&kind) else { continue };
            let Some(c) = &layer.controller else { continue };
            let rt = ControllerRt::new(c, &clips, &anim_params);
            let mut bound: Vec<u32> = rt.clip_ids().iter().flat_map(|&c| clips[c as usize].bindings()).collect();
            bound.sort_unstable();
            bound.dedup();
            let slots = (0..c.layers.len())
                .map(|li| {
                    let renderers: Vec<u32> = rt
                        .layer_clip_ids(li)
                        .iter()
                        .flat_map(|&c| clips[c as usize].writes.iter())
                        .filter_map(|&t| if let Target::Slot(n, _) = targets.list[t as usize] { Some(n) } else { None })
                        .collect();
                    (0..targets.len() as u32).filter(|&t| matches!(targets.list[t as usize], Target::Slot(n, _) if renderers.contains(&n))).collect()
                })
                .collect();
            let muscles = layer.mask.as_ref().map(|mk| mk.body_parts.iter().copied().collect());
            let layer_masks: Vec<Option<Mask>> = c
                .layers
                .iter()
                .map(|l| {
                    l.mask.as_ref().map(|mk| Mask {
                        parts: mk.body_parts.iter().copied().collect(),
                        nodes: (!mk.transforms.is_empty()).then(|| mk.transforms.iter().map(|t| (t.node.0, t.active)).collect()),
                    })
                })
                .collect();
            let weight = match kind {
                PlayableLayerType::Action | PlayableLayerType::Sitting | PlayableLayerType::TPose | PlayableLayerType::IkPose => 0.0,
                _ => 1.0,
            };
            let mut first_bindings = Vec::new();
            let mut binders = vec![0u8; targets.len()];
            let mut drives_parameters = Vec::new();
            let mut poses = Vec::new();
            for li in 0..c.layers.len() {
                let mut ts: Vec<u32> = rt.layer_clip_ids(li).iter().flat_map(|&c| clips[c as usize].bindings()).collect();
                drives_parameters.push(ts.iter().any(|&t| matches!(targets.list[t as usize], Target::AnimatorParameter(_))));
                let human = |m: &Motion| {
                    let mut ids = Vec::new();
                    machine::clip_ids(m, &mut ids);
                    ids.iter().any(|&c| clips[c as usize].is_human(&targets))
                };
                let states = rt.state_ids(li).into_iter().map(|s| (s, rt.motion(li, s)));
                let mut posing: HashSet<_> = states.filter(|(_, m)| m.is_none_or(human)).map(|(s, _)| s).collect();
                if !rt.layer_clip_ids(li).iter().any(|&c| clips[c as usize].is_human(&targets)) {
                    posing.clear();
                }
                poses.push(posing);
                ts.sort_unstable();
                ts.dedup();
                if li == 0 { first_bindings = ts.clone(); }
                for t in ts {
                    binders[t as usize] = binders[t as usize].saturating_add(1);
                }
            }
            let writable = |part: BodyPart| {
                muscles.as_ref().is_none_or(|ps: &Vec<BodyPart>| ps.contains(&part))
                    && c.layers.iter().any(|l| l.mask.as_ref().is_none_or(|mk| mk.body_parts.contains(&part)))
            };
            let human = bound
                .iter()
                .filter(|&&t| match &targets.list[t as usize] {
                    Target::Muscle(n) => writable(human::part(n)),
                    _ => false,
                })
                .copied()
                .collect::<Vec<_>>();
            let mut whole = vec![false; targets.len()];
            human.iter().for_each(|&t| whole[t as usize] = true);
            let mut human_at = vec![u32::MAX; targets.len()];
            human.iter().enumerate().rev().for_each(|(k, &t)| human_at[t as usize] = k as u32);
            playables.push(Playable {
                built_ins: std::array::from_fn(|k| rt.index.get(BUILT_INS[k].0).copied()),
                parameters: Vec::new(),
                kind,
                human,
                human_at,
                whole,
                rt,
                binders,
                first_bindings,
                drives_parameters,
                poses,
                weight,
                blend: None,
                layer_blends: HashMap::default(),
                muscles,
                bound,
                slots,
                played: vec![false; c.layers.len()],
                held: defaults.clone(),
                sounded: false,
                reach: Vec::new(),
                repeats: Vec::new(),
                layer_human: vec![HashMap::default(); c.layers.len()],
                said: vec![Said::default(); c.layers.len()],
                layer_masks,
            });
        }

        let mut parameters = Vec::new();
        let mut index = HashMap::default();
        for p in &m.parameters {
            if p.name.is_empty() || index.contains_key(&p.name) {
                continue;
            }
            let (kind, value) = match p.default {
                ParameterValue::Int(v) => (Kind::Int, v as f32),
                ParameterValue::Float(v) => (Kind::Float, v),
                ParameterValue::Bool(v) => (Kind::Bool, v as u8 as f32),
            };
            index.insert(p.name.clone(), parameters.len());
            parameters.push(Parameter { name: p.name.clone(), kind, value, synced: p.synced, saved: p.saved, expression: true, last: None });
        }
        for pl in &playables {
            for p in &pl.rt.params {
                if index.contains_key(&p.name) {
                    continue;
                }
                let kind = if p.kind == Kind::Trigger { Kind::Bool } else { p.kind };
                index.insert(p.name.clone(), parameters.len());
                parameters.push(Parameter {
                    name: p.name.clone(),
                    kind,
                    value: p.value,
                    synced: false,
                    saved: false,
                    expression: false,
                    last: Some(p.value),
                });
            }
        }
        for pl in &mut playables {
            pl.parameters = parameters.iter().map(|q| pl.rt.index.get(&q.name).copied()).collect();
        }
        let builtins: [f32; BUILT_IN_COUNT] = std::array::from_fn(|k| BUILT_INS[k].2);
        let built_in_parameters = std::array::from_fn(|k| {
            let (n, kind, _) = BUILT_INS[k];
            index.get(n).copied().filter(|&i| parameters[i].kind == kind && k != AVATAR_VERSION)
        });
        let view = m.descriptor.view_position;
        let view = glam::Vec3::new(view[0], view[1], view[2]);
        let head_view = m.humanoid.bones.get(&crate::model::HumanBodyBone::Head).and_then(|b| {
            let nodes = crate::physbones::Nodes::read(avatar).ok()?;
            let mut chain = vec![b.node.0 as usize];
            while let Some(p) = nodes.parent[*chain.last().unwrap()] {
                chain.push(p);
            }
            let root = nodes.rest[chain.pop()?];
            let rest = chain.iter().rev().fold(crate::physbones::Transform::IDENTITY, |t, &n| t.mul(&nodes.rest[n]));
            let s = root.scale;
            let rest_m = crate::physbones::Transform { translation: s * rest.translation, ..rest };
            Some((s, rest_m.rotation.inverse() * (s * view - rest_m.translation)))
        });
        for pi in 0..playables.len() {
            let bound_by = |ps: &[Playable], t: &u32| ps.iter().any(|p| p.bound.binary_search(t).is_ok());
            let mut reach: Vec<u32> = playables[pi].bound.clone();
            if humanoid {
                reach.extend(playables[..pi].iter().flat_map(|p| p.bound.iter().copied()).filter(|t| targets.list[*t as usize].generic() && !bound_by(&playables[pi..], t)));
            } else {
                reach.extend(playables.iter().flat_map(|p| p.bound.iter().copied()).filter(|t| targets.list[*t as usize].generic()));
            }
            reach.sort_unstable();
            reach.dedup();
            playables[pi].reach = reach;
        }
        let mut curved = vec![false; targets.list.len()];
        for c in clips.iter().flat_map(|c| std::iter::once(c).chain(c.mirrored.as_deref())) {
            for &t in c.writes.iter().filter(|&&t| !c.rests(t)) {
                curved[t as usize] = true;
            }
        }
        for p in &mut playables {
            let holds = if humanoid { &p.bound } else { &p.reach };
            p.repeats = holds.iter().copied().filter(|&t| holdable(&targets.list, &curved, &p.whole, t as usize) || (!humanoid && parameter(&targets.list, t as usize))).collect();
        }
        let parts = targets.list.iter().map(|t| if let Target::Muscle(n) = t { human::part(n) } else { BodyPart::Body }).collect();
        let mut rotations = human::GOALS
            .iter()
            .filter_map(|(g, _)| {
                let id = |c: &str| targets.index_of(&Target::Muscle(format!("{g}Q.{c}"))).map(|i| i as u32);
                Some([id("x")?, id("y")?, id("z")?, id("w")?])
            })
            .collect::<Vec<_>>();
        let human_rotations = rotations.len();
        rotations.extend((0..targets.len() as u32).filter_map(|t| {
            let &Target::Rotation(n, Axis::X) = &targets.list[t as usize] else { return None };
            let id = |a: Axis| targets.index_of(&Target::Rotation(n, a)).map(|i| i as u32);
            Some([t, id(Axis::Y)?, id(Axis::Z)?, id(Axis::W)?])
        }));
        let mut quad_of = vec![None; targets.len()];
        for (q, ids) in rotations.iter().enumerate() {
            for (j, &t) in ids.iter().enumerate() {
                quad_of[t as usize] = Some((q as u32, j as u8));
            }
        }
        let boneless = (0..targets.len() as u32)
            .filter(|&t| matches!(&targets.list[t as usize], Target::Muscle(n) if human::bone(n).is_some_and(|b| !m.humanoid.bones.contains_key(&b))))
            .collect();
        let ids = |g: &str| motion::goal_ids(&targets, g);
        let rests = motion::goal_rests(m.humanoid.rest.as_ref());
        let goals = human::GOALS.iter().filter(|(_, p)| *p != crate::model::BodyPart::Root).zip(rests).filter_map(|((g, _), (t, q))| Some((ids(g)?, t, q))).collect();
        let unbound = |v: Vec<u32>| -> Vec<u32> { v.into_iter().filter(|t| !playables.iter().any(|p| p.bound.binary_search(t).is_ok())).collect() };
        let (mouth, lids) = face.shapes();
        let unbound_face = (unbound(mouth), unbound(lids));
        let mut a = Animator {
            body: ids("Root"),
            humanoid,
            motion: ids("Motion"),
            goals,
            values: Vec::new(),
            boneless,
            rotations,
            human_rotations,
            quad_of,
            kept: defaults.clone(),
            covered: (0..targets.len()).map(|i| (!targets.list[i].rests_at_default() || curved[i]) as u8 as f32).collect(),
            quads: Vec::new(),
            curved,
            parts,
            tracking: [TrackingType::NoChange; 10],
            locomotion_disabled: false,
            view,
            default_view: view,
            head_view,
            head: None,
            pose_spaces: Vec::new(),
            blended: defaults.clone(),
            defaults,
            targets,
            clips,
            playables,
            parameters,
            index,
            behaviours: m.behaviours.clone(),
            normalized: builtins,
            builtins,
            built_in_parameters,
            old_weights: [0.0; 2],
            prev_seated: false,
            time: 0.0,
            random: UnityRandom::new(1),
            face,
            unbound_face,
            blink: 0.0,
            look_x: 0.0,
            look_y: 0.0,
            settled: Settled::Cold(0),
            reused: false,
            marks: Default::default(),
            mixing: Mixing::default(),
        };
        a.quads = a.body.into_iter().chain(a.motion).chain(a.goals.iter().map(|g| g.0)).collect();
        a.set_eye_height(avatar);
        a.place_goals();
        a
    }

    fn set_eye_height(&mut self, avatar: &Avatar) {
        let y = avatar.model.descriptor.view_position[1];
        self.builtins[EYE_HEIGHT[0]] = y;
        let percent = (y as f64 - 0.2f32 as f64) / (5.0f32 - 0.2f32) as f64;
        self.builtins[EYE_HEIGHT[1]] = (percent as f32).clamp(0.0, 1.0);
        self.normalized = self.builtins;
    }

    /// What a state without write defaults in playable `pi` holds a target at.
    fn hold(&self, pi: usize, i: usize) -> f32 {
        if self.humanoid { self.kept[i] } else { self.playables[pi].held[i] }
    }

    /// Whether a step may take its blend from the frame before when nothing the blend reads has changed since a blend
    /// that left everything as it found it, and a direct tree whose leaves only changed weight blend again only what
    /// those leaves write; on from the start. Off, every step blends anew.
    pub fn settle(&mut self, on: bool) {
        self.settled = if on { Settled::Cold(0) } else { Settled::Off };
        self.playables.iter_mut().for_each(|p| p.rt.partial = on);
    }

    /// Whether the last step took its blend from the frame before.
    pub fn settled(&self) -> bool {
        self.reused
    }

    /// How many target values the last step's motion samples computed.
    pub fn recomputed(&self) -> usize {
        self.playables.iter().map(|p| p.rt.recomputed.get()).sum()
    }

    pub fn targets(&self) -> &[Target] {
        &self.targets.list
    }

    pub fn values(&self) -> &[f32] {
        &self.values
    }

    fn place_goals(&mut self) {
        self.values.clone_from(&self.blended);
        let v = &self.blended;
        let read = |ids: &[u32; 7]| {
            let at = |i: usize| v[ids[i] as usize];
            (glam::Vec3::new(at(0), at(1), at(2)), glam::Quat::from_xyzw(at(3), at(4), at(5), at(6)))
        };
        for (ids, offset, turn) in &self.goals {
            let (t, q) = read(ids);
            let (gt, gq) = (t + q * *offset, q * *turn);
            for (id, x) in ids.iter().zip([gt.x, gt.y, gt.z, gq.x, gq.y, gq.z, gq.w]) {
                self.values[*id as usize] = x;
            }
        }
    }

    pub fn defaults(&self) -> &[f32] {
        &self.defaults
    }

    /// Sets a target's default as the host bound it, for a host that binds the animator after the avatar's serialized
    /// value has changed.
    pub fn bind_default(&mut self, target: &Target, value: f32) {
        if let Some(i) = self.targets.index_of(target) {
            self.defaults[i] = value;
            self.blended[i] = value;
            self.kept[i] = value;
            self.playables.iter_mut().for_each(|p| {
                p.held[i] = value;
                p.rt.forget_poses();
            });
            self.place_goals();
        }
    }

    /// The head bone's pose in the avatar's space after the last frame's animation and IK, for this step: a
    /// temporary pose space takes the view position from it.
    pub fn set_head(&mut self, head: crate::physbones::Transform) {
        self.head = Some(head);
    }

    /// Blink from 0 (open) to 1 (shut), gaze from -1 to 1 on each axis (+X avatar left, +Y up).
    pub fn set_eyes(&mut self, blink: f32, look_x: f32, look_y: f32) {
        self.blink = blink;
        self.look_x = look_x;
        self.look_y = look_y;
    }

    /// A built-in parameter as the host last set it, or its default.
    pub fn builtin(&self, name: &str) -> Option<f32> {
        BUILT_INS.iter().position(|b| b.0 == name).map(|k| self.builtins[k])
    }

    /// Sets a built-in parameter from the host's input; false for a name that is not one of [`BUILT_INS`].
    pub fn set_builtin(&mut self, name: &str, value: f32) -> bool {
        let Some(k) = BUILT_INS.iter().position(|b| b.0 == name) else { return false };
        self.builtins[k] = value;
        if VELOCITY.contains(&k) {
            let b = &self.builtins;
            self.builtins[VELOCITY_MAGNITUDE] = (b[VELOCITY[0]].powi(2) + b[VELOCITY[1]].powi(2) + b[VELOCITY[2]].powi(2)).sqrt();
        }
        true
    }

    /// The avatar's parameters: its expression parameters, then those only its controllers declare.
    pub fn parameters(&self) -> &[Parameter] {
        &self.parameters
    }

    /// The saved expression parameters' values, for the host to keep and restore when the avatar loads again.
    pub fn saved(&self) -> Vec<(String, f32)> {
        self.parameters.iter().filter(|p| p.saved).map(|p| (p.name.clone(), p.value)).collect()
    }

    /// Restores values `saved` gave; names that are not saved parameters are ignored.
    pub fn restore(&mut self, saved: &[(String, f32)]) {
        for (name, value) in saved {
            if self.index.get(name).is_some_and(|&i| self.parameters[i].saved) {
                self.set(name, *value);
            }
        }
    }

    /// Sets an expression parameter, as a menu control does.
    pub fn set(&mut self, name: &str, value: f32) {
        if let Some(&i) = self.index.get(name) {
            let p = &mut self.parameters[i];
            p.value = match p.kind {
                Kind::Int => value.trunc(),
                Kind::Bool | Kind::Trigger => (value != 0.0) as u8 as f32,
                Kind::Float => value,
            };
        }
    }

    pub fn get(&self, name: &str) -> Option<f32> {
        self.index.get(name).map(|&i| self.parameters[i].value)
    }

    /// Each playable's controller layers' states this frame, with their playable and layer indices.
    pub fn states(&self) -> Vec<LayerState> {
        let mut out = Vec::new();
        for (pi, p) in self.playables.iter().enumerate() {
            for (li, l) in p.rt.layers.iter().enumerate() {
                let name = |s| p.rt.names.get(&s).cloned().unwrap_or_default();
                let held = l.current.as_ref();
                let (current, current_time, next, next_time) = match &l.active {
                    Some(a) => {
                        let (cur, t) = match &a.from {
                            From::State(s) => (name(s.state), s.time),
                            From::Frozen(_) => (held.map(|c| name(c.state)).unwrap_or_default(), held.map_or(0.0, |c| c.time)),
                        };
                        (cur, t, Some(name(a.to.state)), Some(a.to.time))
                    }
                    None => {
                        // The graph exposes the default state before its first update runs entry behaviours.
                        let state = held.map(|c| c.state).or_else(|| p.rt.default_state(li));
                        (state.map_or_else(|| "#00000000".to_string(), name), held.map_or(0.0, |c| c.time), None, None)
                    }
                };
                out.push(LayerState { playable: pi, layer: li, name: p.rt.layer_defs[li].name.clone(), current, current_time, next, next_time });
            }
        }
        out
    }

    pub fn playable_kinds(&self) -> Vec<PlayableLayerType> {
        self.playables.iter().map(|p| p.kind).collect()
    }

    fn normalize_builtins(&mut self) {
        let b = &mut self.builtins;
        for (i, (side, weight)) in GESTURES.into_iter().enumerate() {
            let (mut w, mut g) = (b[weight], b[side]);
            if w != self.old_weights[i] {
                self.old_weights[i] = w;
                if w > 0.01 && (g == 0.0 || w < 0.99) {
                    g = 1.0;
                }
            }
            if g == 0.0 {
                w = 0.0;
            } else if g != 1.0 {
                w = 1.0;
            }
            (b[side], b[weight]) = (g, w);
        }
        if self.tracking[MOUTH] == TrackingType::Animation {
            b[VISEME] = self.normalized[VISEME];
        }
        b[IS_ON_FRIENDS_LIST] = 0.0;
    }

    fn convert(kind: Kind, value: f32) -> f32 {
        match kind {
            Kind::Float => value,
            Kind::Int => value.round_ties_even(),
            Kind::Bool => (value != 0.0) as u8 as f32,
            Kind::Trigger => 1.0,
        }
    }

    /// Sets avatar parameter `parameter`'s value on each controller declaring it.
    fn push(&mut self, parameter: usize, value: f32) {
        for p in &mut self.playables {
            if let Some(i) = p.parameters[parameter] {
                if p.rt.curve_controlled[i] {
                    continue;
                }
                let k = p.rt.params[i].kind;
                p.rt.params[i].value = Self::convert(k, value);
            }
        }
    }

    pub(crate) fn read_builtins(&mut self) {
        for (k, i) in self.built_in_parameters.iter().enumerate() {
            let Some(&i) = i.as_ref() else { continue };
            let lagging = k == VISEME || k == TRACKING_TYPE;
            self.parameters[i].value = if lagging { self.normalized[k] } else { self.builtins[k] };
        }
    }

    /// Advances the animator by `dt` seconds and evaluates it.
    pub fn step(&mut self, dt: f32) {
        self.read_builtins();
        for p in &mut self.parameters {
            if p.expression && p.synced {
                match p.kind {
                    Kind::Float => p.value = p.value.clamp(-1.0, 1.0),
                    Kind::Int => p.value = p.value.clamp(0.0, 255.0),
                    _ => {}
                }
            }
        }
        let seated = self.builtins[SEATED] != 0.0;
        if seated != self.prev_seated {
            if let Some(p) = self.playables.iter_mut().find(|p| p.kind == PlayableLayerType::Sitting) {
                p.blend = Some(Blend { start: p.weight, goal: if seated { 1.0 } else { 0.0 }, duration: 0.25, began: self.time + dt as f64 });
                self.prev_seated = seated;
            }
        }
        self.normalize_builtins();
        self.normalized = self.builtins;
        let rank = |k: Kind| match k {
            Kind::Float => 0,
            Kind::Int => 1,
            _ => 2,
        };
        let mut order: Vec<(u8, usize, f32)> =
            self.parameters.iter().enumerate().filter(|(_, p)| p.last != Some(p.value)).map(|(i, p)| (rank(p.kind), i, p.value)).collect();
        order.sort_by_key(|x| x.0);
        for (_, i, v) in order {
            self.push(i, v);
        }
        for p in &mut self.parameters {
            p.last = Some(p.value);
        }
        for p in &mut self.playables {
            for (k, i) in p.built_ins.iter().enumerate() {
                let Some(&i) = i.as_ref() else { continue };
                if !p.rt.curve_controlled[i] {
                    let kind = p.rt.params[i].kind;
                    p.rt.params[i].value = Self::convert(kind, self.builtins[k]);
                }
            }
        }
        self.time += dt as f64;
        self.advance_pose_spaces(dt);
        let now = self.time;
        for p in &mut self.playables {
            if let Some(b) = &p.blend {
                let (w, done) = b.at(now);
                p.weight = w;
                if done {
                    p.blend = None;
                }
            }
            let mut finished = Vec::new();
            for (l, b) in &p.layer_blends {
                let (w, done) = b.at(now);
                if let Some(layer) = p.rt.layers.get_mut(*l) {
                    layer.weight = w;
                }
                if done {
                    finished.push(*l);
                }
            }
            for l in finished {
                p.layer_blends.remove(&l);
            }
        }

        let prev = self.blended.clone();
        self.playables.iter().for_each(|p| p.rt.recomputed.set(0));
        let clips = std::mem::take(&mut self.clips);
        let mut all_entered = Vec::new();
        for pi in 0..self.playables.len() {
            let mut entered = Vec::new();
            {
                let defaults = &self.defaults;
                let prev_ref = &prev;
                let clips_ref = &clips;
                let Playable { rt, bound, slots, held, said, .. } = &mut self.playables[pi];
                let holds: &[f32] = if self.humanoid { &self.kept } else { held };
                let targets = &self.targets.list;
                let beneath = |t: u32| prev_ref[t as usize];
                let kept = |t: u32| holds[t as usize];
                let quats = &self.rotations;
                let body = self.body;
                let frozen = |rt: &ControllerRt, li: usize| {
                    if rt.layer_defs[li].blending == LayerBlending::Additive {
                        return additive_offsets(rt, li, clips_ref, defaults, body, quats, self.humanoid, &said[li].own).to_vec();
                    }
                    layer_pose(rt, li, clips_ref, defaults, bound, &slots[li], targets, quats, false, &beneath, &kept, &beneath, &beneath).0
                };
                rt.update(dt, &clips, &mut entered, &frozen);
            }
            all_entered.extend(entered.into_iter().map(|e| (pi, e)));
        }
        let resting = match self.settled {
            Settled::Cold(n) => n,
            _ => 0,
        };
        let trying = !matches!(self.settled, Settled::Off) && resting == 0 && self.steady();
        let now = trying.then(|| self.signature(&clips, &prev));
        self.reused = matches!((&now, &self.settled), (Some(now), Settled::Warm(then, _)) if now == then);
        let mut out = match &self.settled {
            Settled::Warm(_, mixed) if self.reused => mixed.clone(),
            _ => {
                let out = self.mix(&clips, &prev);
                if !matches!(self.settled, Settled::Off) {
                    self.settled = match now.filter(|s| *s == self.signature(&clips, &prev)) {
                        Some(s) => Settled::Warm(s, out.clone()),
                        None if trying => Settled::Cold(SETTLE_BACKOFF),
                        None => Settled::Cold(resting.saturating_sub(1)),
                    };
                }
                out
            }
        };
        for (pi, e) in all_entered {
            self.run_behaviours(pi, e, &clips);
        }
        if self.tracking[MOUTH] != TrackingType::Animation {
            self.face.speak(self.builtins[VISEME].max(0.0) as usize, &mut out);
        } else {
            self.unbound_face.0.iter().for_each(|&t| out[t as usize] = prev[t as usize]);
        }
        if self.tracking[EYES] != TrackingType::Animation {
            self.face.look(self.blink, self.look_x, self.look_y, &mut out);
        } else {
            self.unbound_face.1.iter().for_each(|&t| out[t as usize] = prev[t as usize]);
        }
        for &t in &self.boneless {
            out[t as usize] = self.defaults[t as usize];
        }
        for q in self.human_rotations() {
            let len = q.iter().map(|&t| out[t as usize] * out[t as usize]).sum::<f32>().sqrt();
            if len > 0.0 {
                q.iter().for_each(|&t| out[t as usize] /= len);
            }
        }
        self.clips = clips;
        self.blended = out;
        self.place_goals();
        self.head = None;
    }

    /// Whether no layer is in a transition, which every [`signature`](Self::signature) would tell apart.
    fn steady(&self) -> bool {
        self.playables.iter().all(|p| p.rt.layers.iter().all(|l| l.active.is_none()))
    }

    /// A digest of the bits of everything a steady blend reads or writes besides the model: the last frame's values,
    /// the held values, the defaults, and each playable's weights, states, parameters, the time each clip it plays is
    /// sampled at unless its samples never change, and what its layers last wrote.
    fn signature(&self, clips: &[CompiledClip], prev: &[f32]) -> Digest {
        let mut s = Digest::default();
        let floats = |s: &mut Digest, v: &[f32]| {
            s.word(v.len() as u32);
            s.words(v.iter().map(|x| x.to_bits()));
        };
        floats(&mut s, prev);
        floats(&mut s, &self.kept);
        floats(&mut s, &self.defaults);
        let state = |p: Option<&machine::Playing>| p.map_or(u32::MAX, |p| p.state.0);
        for p in &self.playables {
            s.words([p.weight.to_bits(), p.sounded as u32, p.rt.layers.len() as u32]);
            for (li, l) in p.rt.layers.iter().enumerate() {
                s.words([l.weight.to_bits(), l.started as u32, state(l.current.as_ref()), state(l.snapped.as_ref())]);
                for playing in l.current.iter().chain(&l.snapped) {
                    for (leaf, at) in leaf_samples(&p.rt, li, playing.state, playing.time, &playing.direct_starts, clips) {
                        let c = clips[leaf.clip as usize].variant(leaf.mirror);
                        s.words([leaf.clip, leaf.mirror as u32, if c.still { u32::MAX } else { c.time(at).to_bits() }]);
                    }
                }
            }
            s.words(p.rt.params.iter().map(|q| q.value.to_bits()));
            floats(&mut s, &p.held);
            s.words(p.played.iter().map(|&b| b as u32));
            // Each held repeats list once, by where it first appears: layers share them.
            let mut shared: Vec<&Rc<Vec<(u32, f32)>>> = Vec::new();
            for said in &p.said {
                s.word(said.own.len() as u32);
                s.words(said.own.iter().flat_map(|&(t, v, c)| [t, v.to_bits(), c.to_bits()]));
                let Some(held) = &said.repeats else {
                    s.word(u32::MAX);
                    continue;
                };
                match shared.iter().position(|h| Rc::ptr_eq(h, held)) {
                    Some(k) => s.word(k as u32),
                    None => {
                        s.word(shared.len() as u32);
                        shared.push(held);
                        s.word(held.len() as u32);
                        s.words(held.iter().flat_map(|&(t, v)| [t, v.to_bits()]));
                    }
                }
            }
            for human in &p.layer_human {
                s.unordered(human.iter().map(|(&t, v)| (t, v.to_bits())));
            }
        }
        s.finish()
    }

    /// Blends every playable's layers into the frame's values, before the face.
    fn mix(&mut self, clips: &[CompiledClip], prev: &[f32]) -> Vec<f32> {
        let n = self.targets.len();
        let cov = &self.covered;
        let Mixing { mut acc, mut stream, mut below } = std::mem::take(&mut self.mixing);
        acc.reset(cov, &self.defaults);
        for pi in 0..self.playables.len() {
            let pw = self.playables[pi].weight;
            below.clear();
            below.extend(self.playables[pi].human.iter().map(|&t| {
                let i = t as usize;
                let b = (acc.sum[i], acc.cov[i], acc.touched[i]);
                (acc.sum[i], acc.cov[i], acc.touched[i]) = (0.0, 0.0, false);
                b
            }));
            let mut layer_human = std::mem::take(&mut self.playables[pi].layer_human);
            let mut said = std::mem::take(&mut self.playables[pi].said);
            let mut played = std::mem::take(&mut self.playables[pi].played);
            // Without a humanoid rig, once a controller has played a motion every generic property reads its stream,
            // which starts from the defaults: Unity resets them all the frame it first does.
            if !self.humanoid {
                stream.reset(cov, &self.defaults);
                std::mem::swap(&mut acc, &mut stream);
            }
            let params = self.evaluate(pi, &clips, &prev, &mut acc, &mut layer_human, &mut said, &mut played);
            if !self.humanoid {
                std::mem::swap(&mut acc, &mut stream);
                let stream = &stream;
                let p = &mut self.playables[pi];
                p.sounded |= p.rt.layers.iter().enumerate().any(|(li, l)| {
                    let w = if li == 0 { 1.0 } else { l.weight } * pw;
                    w > 0.0 && (l.active.is_some() || l.current.as_ref().is_some_and(|c| p.rt.motion(li, c.state).is_some()))
                });
                if p.sounded {
                    let adds = p.kind == PlayableLayerType::Additive;
                    for i in (0..n).filter(|&i| self.targets.list[i].generic()) {
                        if self.targets.list[i].discrete() {
                            if stream.touched[i] && pw >= 0.5 {
                                acc.sum[i] = stream.sum[i];
                                acc.touched[i] = true;
                            }
                            continue;
                        }
                        let v = stream.sum[i] + (1.0 - stream.cov[i]) * self.defaults[i];
                        if adds {
                            // Unity adds the stream itself, not its offset from identity, as the generic-rig
                            // playable-weight probe shows; rotations compose below.
                            if !matches!(self.targets.list[i], Target::Rotation(..)) {
                                acc.sum[i] += v * pw;
                            }
                        } else {
                            acc.sum[i] = acc.sum[i] * (1.0 - pw) + v * pw;
                            acc.cov[i] = acc.cov[i] * (1.0 - pw) + pw;
                        }
                        acc.touched[i] |= pw > 0.0;
                    }
                    if adds && pw > 0.0 {
                        let bound = |q: &&[u32; 4]| self.playables.iter().any(|o| o.binders[q[0] as usize] > 0);
                        for q in self.rotations[self.human_rotations..].iter().filter(bound) {
                            let quat = |a: &Accum| {
                                let [x, y, z, w] = q.map(|t| a.sum[t as usize] + (1.0 - a.cov[t as usize]) * self.defaults[t as usize]);
                                motion::unit(glam::Quat::from_xyzw(x, y, z, w))
                            };
                            let r = quat(&acc) * motion::weighted(quat(&stream), pw);
                            for (&t, c) in q.iter().zip([r.x, r.y, r.z, r.w]) {
                                acc.sum[t as usize] = c;
                                acc.cov[t as usize] = 1.0;
                            }
                        }
                    }
                    for (w, &x) in acc.wrote.iter_mut().zip(&stream.wrote) {
                        *w |= x;
                    }
                }
                let held = &mut self.playables[pi].held;
                for i in (0..n).filter(|&i| stream.wrote[i]) {
                    let value = match self.targets.list[i] {
                        Target::Translation(..) | Target::BlendShape(..) => Some(stream.sum[i] + (1.0 - stream.cov[i]) * self.defaults[i]),
                        _ => stream.overridden[i],
                    };
                    if let Some(v) = value {
                        held[i] = v;
                    }
                }
            }
            self.playables[pi].layer_human = layer_human;
            self.playables[pi].said = said;
            self.playables[pi].played = played;
            if self.playables[pi].kind == PlayableLayerType::Additive {
                for &t in &self.playables[pi].human {
                    acc.sum[t as usize] += (1.0 - acc.cov[t as usize]) * self.defaults[t as usize];
                }
            }
            let quads = &self.quads;
            let p = &mut self.playables[pi];
            // The Additive playable appends its body and goals to the stack's as transforms, each scaled by its
            // weight, and adds its muscles.
            let mut appended: Vec<(u32, f32)> = Vec::new();
            if p.kind == PlayableLayerType::Additive {
                for ids in quads.iter().filter(|ids| ids.iter().all(|&t| p.whole[t as usize])) {
                    let under = |t: u32| p.human.iter().position(|&h| h == t).map(|k| below[k].0).unwrap();
                    let read = |f: &dyn Fn(u32) -> f32| (glam::Vec3::new(f(ids[0]), f(ids[1]), f(ids[2])), glam::Quat::from_xyzw(f(ids[3]), f(ids[4]), f(ids[5]), f(ids[6])));
                    let (bt, bq) = read(&under);
                    let (at, aq) = read(&|t| acc.sum[t as usize]);
                    let bq = motion::unit(bq);
                    let (t, q) = (bt + bq * (at * pw), bq * motion::weighted(motion::unit(aq), pw));
                    appended.extend(ids.iter().copied().zip([t.x, t.y, t.z, q.x, q.y, q.z, q.w]));
                }
            }
            if p.kind != PlayableLayerType::Additive {
                // A playable's own body and goal rotations enter the stack as directions: a crossfade inside it
                // between turns far apart sums short of unit length and would weigh less than the playable's weight
                // (corpus 4 and 6 entering an emote).
                for q in self.rotations[..self.human_rotations].iter().filter(|q| p.whole[q[3] as usize]) {
                    let (c, len) = (acc.cov[q[3] as usize], q.iter().map(|&t| acc.sum[t as usize].powi(2)).sum::<f32>().sqrt());
                    if c > 0.0 && len > 0.0 {
                        q.iter().for_each(|&t| acc.sum[t as usize] *= c / len);
                    }
                }
                for q in self.rotations[..self.human_rotations].iter().filter(|q| pw * acc.cov[q[3] as usize] < 1.0) {
                    let pos = |t: u32| Some(p.human_at[t as usize] as usize).filter(|&k| k != u32::MAX as usize);
                    let (Some(a), Some(b), Some(c), Some(d)) = (pos(q[0]), pos(q[1]), pos(q[2]), pos(q[3])) else { continue };
                    let k = [a, b, c, d];
                    let under = k.map(|j| below[j].0 + (1.0 - below[j].1) * self.defaults[p.human[j] as usize]);
                    if motion::opposed(q.map(|t| acc.sum[t as usize]), under) {
                        q.iter().for_each(|&t| acc.sum[t as usize] = -acc.sum[t as usize]);
                    }
                }
            }
            for (&t, &(s0, c0, t0)) in p.human.iter().zip(&below) {
                let i = t as usize;
                let (own, c) = (acc.sum[i], acc.cov[i]);
                (acc.sum[i], acc.cov[i], acc.touched[i]) = if p.kind == PlayableLayerType::Additive {
                    (appended.iter().find(|a| a.0 == t).map_or(s0 + (own - self.defaults[i]) * pw, |a| a.1), c0, t0 || pw > 0.0)
                } else {
                    let a = pw * c;
                    (s0 * (1.0 - a) + own * pw, c0 * (1.0 - a) + a, t0 || a > 0.0)
                };
            }
            if p.weight > 0.0 {
                for (i, v) in params {
                    let k = p.rt.params[i].kind;
                    p.rt.params[i].value = Self::convert(k, v);
                }
            }
        }
        let mut out = prev.to_vec();
        for i in 0..n {
            if self.targets.list[i].discrete() {
                out[i] = acc.sum[i];
                continue;
            }
            out[i] = acc.sum[i] + (1.0 - acc.cov[i]) * self.defaults[i];
        }
        for i in (0..n).filter(|&i| acc.wrote[i]) {
            self.kept[i] = out[i];
        }
        self.mixing = Mixing { acc, stream, below };
        out
    }

    /// Blends one playable's layers into the frame's accumulation, returning the values its animator-parameter
    /// curves give its own parameters.
    fn evaluate(&self, pi: usize, clips: &[CompiledClip], prev: &[f32], acc: &mut Accum, layer_human: &mut [HashMap<u32, f32>], said: &mut [Said], played: &mut [bool]) -> Vec<(usize, f32)> {
        let p = &self.playables[pi];
        let mut own: HashMap<u32, (f32, f32)> = HashMap::default();
        let mut marks = self.marks.borrow_mut();
        let Marks { written, keeps, posed } = &mut *marks;
        written.clear();
        written.resize(self.targets.len(), false);
        keeps.clear();
        keeps.resize(self.targets.len(), !self.humanoid);
        posed.clear();
        posed.resize(self.targets.len(), false);
        let mut held = false;
        // On a humanoid avatar the Base and Additive playables write the human pose and animator parameters alone.
        let writes_generic = !self.humanoid || !matches!(p.kind, PlayableLayerType::Base | PlayableLayerType::Additive);
        let parameter = |i: usize| parameter(&self.targets.list, i);
        let holdable = |i: usize| holdable(&self.targets.list, &self.curved, &p.whole, i);
        // Without a humanoid rig a layer also repeats the animator parameters it last wrote.
        let remembered = |i: usize| holdable(i) || (!self.humanoid && parameter(i));
        // Without a humanoid rig one animator binds every controller's generic properties, and each controller's
        // states without write defaults hold them all.
        let holds: &[u32] = if self.humanoid { &p.bound } else { &p.reach };
        // Only humanoid layers share repeats. A generic layer remembers the values beneath it.
        let mut repeated: Option<Rc<Vec<(u32, f32)>>> = None;
        let admits_node = |li: usize, i: usize| {
            let Some(nodes) = p.layer_masks[li].as_ref().and_then(|mk| mk.nodes.as_ref()) else { return true };
            node_of(&self.targets.list[i]).is_none_or(|n| nodes.get(&n).copied().unwrap_or(false))
        };
        let mut gave_pose = false;
        for li in 0..p.rt.layers.len() {
            let lw = if li == 0 { 1.0 } else { p.rt.layers[li].weight };
            if lw * p.weight <= 0.0 {
                continue;
            }
            // Without a humanoid rig `step` blends the generic stream by the playable's weight, and the weight never
            // reaches the controller's animator parameters.
            let wl = if self.humanoid { lw * p.weight } else { lw };
            if self.humanoid {
                if !kept_by(&p.rt, li, clips, keeps) {
                    keeps.fill(true);
                }
            }
            let playable_adds = p.kind == PlayableLayerType::Additive && self.humanoid;
            let additive = playable_adds || p.rt.layer_defs[li].blending == LayerBlending::Additive;
            // On a humanoid avatar the Additive playable's own override layers build a human pose like any
            // controller's, which the playable then adds to the stack; its other properties add layer by layer.
            let stacked = playable_adds && p.rt.layer_defs[li].blending != LayerBlending::Additive;
            let mask = &p.layer_masks[li];
            let passes = |i: usize| -> bool {
                if !writes_generic && self.targets.list[i].generic() {
                    return false;
                }
                if let (Target::Muscle(_), Some(parts)) = (&self.targets.list[i], &p.muscles) {
                    if !parts.contains(&self.parts[i]) {
                        return false;
                    }
                }
                let Some(mk) = mask else { return true };
                match &self.targets.list[i] {
                    Target::Muscle(_) => mk.parts.contains(&self.parts[i]),
                    _ => admits_node(li, i),
                }
            };
            let holding = p.rt.layers[li].current.as_ref().filter(|c| !held && !additive && p.rt.motion(li, c.state).is_some() && p.rt.state(li, c.state).is_some_and(|s| !s.write_defaults));
            // Without a humanoid rig the first layer also gives the controller's default to each animator parameter
            // it binds but does not animate.
            let resets_parameters = holding.is_some() && !self.humanoid && li == 0;
            let snaps_from_empty = self.humanoid && li == 0 && p.drives_parameters[li] && p.rt.layers[li].snapped.as_ref().is_some_and(|from| {
                p.rt.motion(li, from.state).is_none() && p.rt.state(li, from.state).is_some_and(|s| !s.write_defaults)
            });
            if let Some(c) = holding {
                held = true;
                // An active layer omitting a shape reads the idle layers above it over the defaults, even on
                // the frame they enter or leave. Without one it reads the last output, additive offsets included.
                if !self.humanoid {
                    for (li, l) in p.rt.layers.iter().enumerate().skip(li + 1) {
                        let Some(c) = &l.current else { continue };
                        if l.weight <= 0.0 || l.active.is_some() || p.rt.motion(li, c.state).is_some() || p.rt.state(li, c.state).is_some_and(|s| s.write_defaults) {
                            continue;
                        }
                        if p.rt.layer_defs[li].blending == LayerBlending::Additive {
                            if !played[li] { continue; }
                            for &t in &p.reach {
                                let i = t as usize;
                                if matches!(self.targets.list[i], Target::BlendShape(..)) && admits_node(li, i) {
                                    let h = acc.overridden[i].get_or_insert(self.defaults[i]);
                                    let (v, c) = offset_of(&said[li].own, t).unwrap_or((0.0, 0.0));
                                    *h += (v + (1.0 - c) * self.defaults[i]) * l.weight;
                                }
                            }
                        } else {
                            for (t, v, _) in said[li].iter() {
                                let i = t as usize;
                                if matches!(self.targets.list[i], Target::BlendShape(..)) && admits_node(li, i) {
                                    let h = acc.overridden[i].get_or_insert(self.defaults[i]);
                                    *h += (v - *h) * l.weight;
                                }
                            }
                        }
                    }
                }
                let own_keys = playing_pose(&p.rt, li, c, clips, &self.defaults, false);
                for &t in holds {
                    let i = t as usize;
                    if written[i] || own_keys.contains(t) || !holdable(i) || !passes(i) {
                        continue;
                    }
                    if self.targets.list[i].discrete() {
                        if wl < 0.5 {
                            continue;
                        }
                        acc.sum[i] = self.hold(pi, i);
                    } else {
                        let fill = if self.humanoid { self.kept[i] } else { acc.overridden[i].unwrap_or(p.held[i]) };
                        acc.sum[i] = acc.sum[i] * (1.0 - wl) + fill * wl;
                        acc.cov[i] = acc.cov[i] * (1.0 - wl) + wl;
                    }
                    acc.touched[i] = true;
                    written[i] = true;
                }
            }
            let own_now = &own;
            let beneath = |t: u32| {
                let i = t as usize;
                if let Target::AnimatorParameter(name) = &self.targets.list[i] {
                    let held = p.rt.index.get(name).map_or(0.0, |&j| p.rt.params[j].value);
                    return own_now.get(&t).map_or(held, |&(sum, cov)| sum + (1.0 - cov) * held);
                }
                if self.targets.list[i].discrete() {
                    return acc.sum[i];
                }
                acc.sum[i] + (1.0 - acc.cov[i]) * self.defaults[i]
            };
            let kept = |t: u32| self.hold(pi, t as usize);
            let through = |t: u32| if acc.touched[t as usize] { beneath(t) } else { prev[t as usize] };
            let reset = |t: u32| match (acc.touched[t as usize], p.binders[t as usize] > 1) {
                (true, _) => beneath(t),
                (false, true) => prev[t as usize],
                (false, false) => self.defaults[t as usize],
            };
            let whole_pose = (!additive || stacked).then(|| layer_pose(&p.rt, li, clips, &self.defaults, &p.bound, &p.slots[li], &self.targets.list, &self.rotations, p.kind == PlayableLayerType::Action, &beneath, &kept, &through, &reset));
            if additive {
                if let Some((mut pose, _)) = whole_pose.clone().filter(|_| p.drives_parameters[li]) {
                    self.pull_parameters(&p.rt, &pulled(&p.rt, li, clips, &self.defaults), &mut pose);
                    for (t, v, c) in pose {
                        if matches!(self.targets.list[t as usize], Target::AnimatorParameter(_)) {
                            let a = wl * c;
                            let e = own.entry(t).or_insert((0.0, 0.0));
                            e.0 = e.0 * (1.0 - a) + v * a;
                            e.1 = e.1 * (1.0 - a) + a;
                        }
                    }
                }
                let idle = match (&p.rt.layers[li].active, &p.rt.layers[li].current) {
                    (None, Some(c)) if !stacked => match (p.rt.motion(li, c.state).is_some(), p.rt.state(li, c.state).is_some_and(|s| s.write_defaults)) {
                        (true, _) => None,
                        (false, wd) => Some(wd),
                    },
                    _ => None,
                };
                let now: Rc<Offsets> = match idle {
                    Some(false) => Rc::new(offsets(said[li].iter())),
                    Some(true) => {
                        played[li] = false;
                        said[li].clear();
                        Rc::default()
                    }
                    None => {
                        played[li] = true;
                        let now = additive_offsets(&p.rt, li, clips, &self.defaults, self.body, &self.rotations, self.humanoid, &said[li].own);
                        if !stacked {
                            said[li] = Said { own: now.to_vec(), ..Said::default() };
                        }
                        now
                    }
                };
                // Until it has played a motion, a layer idle in an empty state without write defaults adds no generic
                // property's default.
                let adds_defaults = played[li];
                for &t in &p.reach {
                    let i = t as usize;
                    if !passes(i) || self.targets.list[i].discrete() || self.goals.iter().any(|g| g.0.contains(&t)) || (p.kind == PlayableLayerType::Additive && p.whole[i]) {
                        continue;
                    }
                    if self.quad_of[i].is_some() && (!self.humanoid || self.body.is_some_and(|b| b[3..].contains(&t))) {
                        continue;
                    }
                    let (v, c) = offset_of(&now, t).unwrap_or((0.0, 0.0));
                    let generic = self.targets.list[i].generic();
                    if c == 0.0 && generic && !adds_defaults {
                        continue;
                    }
                    let scale = if p.whole[i] { lw } else { wl };
                    // Unity's stream holds every generic property it binds at its default.
                    let cover = if generic { 1.0 } else { acc.cov[i] };
                    let unwritten = (self.defaults[i] - self.targets.list[i].identity()) * cover;
                    acc.sum[i] += (v + (1.0 - c) * unwritten) * scale;
                    if c > 0.0 || (self.humanoid && generic && adds_defaults) {
                        acc.touched[i] = true;
                        written[i] = true;
                    }
                }
                if !now.is_empty() && (p.kind != PlayableLayerType::Additive || !self.humanoid) {
                    let body = self.body.map(|[_, _, _, x, y, z, w]| [x, y, z, w]);
                    let turns = if self.humanoid { body.as_slice() } else { &self.rotations };
                    for q in turns {
                        let Some(delta) = whole(q.map(|t| offset_of(&now, t).map(|x| x.0))) else { continue };
                        if !passes(q[0] as usize) { continue; }
                        let [x, y, z, w] = delta;
                        let turn = motion::unit(glam::Quat::from_xyzw(x, y, z, 1.0 + w));
                        let under = q.map(|t| {
                            let i = t as usize;
                            acc.sum[i] + (1.0 - acc.cov[i]) * self.defaults[i]
                        });
                        let weight = if p.whole[q[0] as usize] { lw } else { wl };
                        let result = motion::unit(glam::Quat::from_array(under)) * motion::weighted(turn, weight);
                        for (&t, v) in q.iter().zip(result.to_array()) {
                            let i = t as usize;
                            acc.sum[i] = v;
                            acc.cov[i] = 1.0;
                            written[i] = true;
                            acc.touched[i] = true;
                        }
                    }
                }
                if !self.humanoid && adds_defaults {
                    for &t in p.bound.iter().filter(|&&t| parameter(t as usize)) {
                        let Target::AnimatorParameter(name) = &self.targets.list[t as usize] else { continue };
                        let Some(&j) = p.rt.index.get(name) else { continue };
                        let (v, c) = offset_of(&now, t).unwrap_or((0.0, 0.0));
                        let d = p.rt.params[j].default;
                        let e = own.entry(t).or_insert((0.0, 0.0));
                        *e = (e.0 + (1.0 - e.1) * d + (v + (1.0 - c) * d) * wl, 1.0);
                    }
                }
            }
            let Some((mut pose, remembered_pose)) = whole_pose else { continue };
            if stacked {
                pose.retain(|x| p.whole[x.0 as usize]);
            }
            if resets_parameters {
                self.pull_parameters(&p.rt, &p.bound, &mut pose);
            }
            if let (None, Some(c)) = (&p.rt.layers[li].active, &p.rt.layers[li].current) {
                let wd = p.rt.state(li, c.state).is_some_and(|s| s.write_defaults);
                if wd && snaps_from_empty && matches!(p.rt.motion(li, c.state), Some(Motion::Clip(_))) {
                    self.pull_parameters(&p.rt, &p.first_bindings, &mut pose);
                }
                match (p.rt.motion(li, c.state).is_some(), wd) {
                    (true, _) => {
                        // A pose the layer's memo gave again says what it said.
                        if remembered_pose.is_none() || said[li].from != remembered_pose {
                            let own: Vec<(u32, f32, f32)> = pose.iter().filter(|x| remembered(x.0 as usize) && x.2 > 0.0).map(|x| (x.0, x.1, 1.0)).collect();
                            let mut written: Vec<u32> = own.iter().map(|x| x.0).collect();
                            written.sort_unstable();
                            said[li] = Said { own, written, repeats: None, from: remembered_pose };
                        }
                        if !self.humanoid { repeated = None; }
                        said[li].repeats = (!wd).then(|| repeated.get_or_insert_with(|| Rc::new(p.repeats.iter().map(|&t| {
                            let i = t as usize;
                            let v = if !self.humanoid && written[i] && parameter(i) {
                                acc.overridden[i].unwrap_or_else(|| self.hold(pi, i))
                            } else if written[i] && !parameter(i) {
                                acc.sum[i] + (1.0 - acc.cov[i]) * self.defaults[i]
                            } else { self.hold(pi, i) };
                            (t, v)
                        }).collect())).clone());
                    }
                    (false, true) => said[li].clear(),
                    (false, false) => {
                        pose = said[li].iter().collect();
                        if li == 0 && self.humanoid && said[li].from.is_some() && said[li].repeats.is_none() {
                            for &t in &p.first_bindings {
                                let i = t as usize;
                                if holdable(i) && self.targets.list[i].rests_at_default() && said[li].written.binary_search(&t).is_err() {
                                    pose.push((t, self.kept[i], 1.0));
                                }
                            }
                        }
                    }
                }
            }
            // An override layer in a state gives the whole human pose: what the state does not write, or a
            // transition leaves uncovered, stays where the layer last wrote it, at rest until it has. A layer
            // without states, or in a state whose motion holds no humanoid clip, gives nothing.
            let posing = &p.poses[li];
            let l = &p.rt.layers[li];
            let gives_pose = match &l.active {
                Some(a) => posing.contains(&a.to.state) || matches!(&a.from, From::State(s) if posing.contains(&s.state)) || (matches!(&a.from, From::Frozen(_)) && !posing.is_empty()),
                None => l.current.as_ref().is_some_and(|c| posing.contains(&c.state)),
            };
            if gives_pose {
                gave_pose = true;
                let last = &mut layer_human[li];
                for x in pose.iter_mut().filter(|x| p.whole[x.0 as usize]) {
                    let kept = last.get(&x.0).copied().unwrap_or(self.defaults[x.0 as usize]);
                    *x = (x.0, x.1 * x.2 + kept * (1.0 - x.2), 1.0);
                    last.insert(x.0, x.1);
                }
                pose.iter().for_each(|x| posed[x.0 as usize] = true);
                let kept: Vec<(u32, f32, f32)> = p.bound
                    .iter()
                    .filter(|&&t| p.whole[t as usize] && !posed[t as usize])
                    .map(|&t| (t, last.get(&t).copied().unwrap_or(self.defaults[t as usize]), 1.0))
                    .collect();
                pose.iter().for_each(|x| posed[x.0 as usize] = false);
                pose.extend(kept);
            }
            self.align_rotations(&mut pose, acc, lw);
            if !stacked {
                self.pull_parameters(&p.rt, &pulled(&p.rt, li, clips, &self.defaults), &mut pose);
            }
            for (t, v, c) in pose {
                let i = t as usize;
                if !passes(i) {
                    continue;
                }
                let a = if p.whole[i] { lw } else { wl } * c;
                if let Target::AnimatorParameter(name) = &self.targets.list[i] {
                    let e = own.entry(t).or_insert((0.0, 0.0));
                    e.0 = e.0 * (1.0 - a) + v * a;
                    e.1 = e.1 * (1.0 - a) + a;
                    if a > 0.0 && !self.humanoid {
                        let current = p.rt.index.get(name).map_or(0.0, |&j| p.rt.params[j].value);
                        acc.overridden[i] = Some(e.0 + (1.0 - e.1) * current);
                        written[i] = true;
                    }
                    continue;
                }
                if self.targets.list[i].discrete() {
                    if a >= 0.5 {
                        acc.sum[i] = v;
                        acc.touched[i] = true;
                        written[i] = true;
                        }
                    continue;
                }
                acc.sum[i] = acc.sum[i] * (1.0 - a) + v * a;
                acc.cov[i] = acc.cov[i] * (1.0 - a) + a;
                acc.touched[i] = true;
                written[i] |= a > 0.0;
                if a > 0.0 {
                    acc.overridden[i] = Some(acc.sum[i] + (1.0 - acc.cov[i]) * self.defaults[i]);
                }
            }
        }
        // A controller giving a human pose gives it whole: a muscle its masks admit that no layer posed stands at rest.
        // Its whole muscles accumulate here at the controller's own scale; `mix` weighs them by the playable's weight.
        if gave_pose {
            for i in 0..self.targets.len() {
                if p.whole[i] && !written[i] {
                    (acc.sum[i], acc.cov[i]) = (self.defaults[i], 1.0);
                }
            }
        }
        for ((w, &x), &k) in acc.wrote.iter_mut().zip(written.iter()).zip(keeps.iter()) {
            *w |= x && k;
        }
        own.into_iter()
            .filter_map(|(t, (sum, cov))| {
                let Target::AnimatorParameter(name) = &self.targets.list[t as usize] else { return None };
                let &i = p.rt.index.get(name)?;
                Some((i, sum + (1.0 - cov) * p.rt.params[i].value))
            })
            .collect()
    }

    /// Animator parameters a transition pulls to their defaults take the controller's default for them.
    fn pull_parameters(&self, rt: &ControllerRt, pulled: &[u32], pose: &mut Vec<(u32, f32, f32)>) {
        for &t in pulled {
            let Target::AnimatorParameter(name) = &self.targets.list[t as usize] else { continue };
            if let (false, Some(&j)) = (pose.iter().any(|x| x.0 == t), rt.index.get(name)) {
                pose.push((t, rt.params[j].default, 1.0));
            }
        }
    }

    fn human_rotations(&self) -> &[[u32; 4]] {
        &self.rotations[..self.human_rotations]
    }

    /// Negates a layer's rotation lying in the other hemisphere from the rotation beneath it, as Unity's blend does.
    /// The body and the IK goals are negated only in a layer below full weight: a layer at full weight writes them
    /// with the sign its clips give.
    fn align_rotations(&self, pose: &mut [(u32, f32, f32)], acc: &Accum, weight: f32) {
        let mut quats: HashMap<u32, [Option<usize>; 4]> = HashMap::default();
        let mut human = vec![[None; 4]; self.human_rotations];
        for (k, &(t, _, _)) in pose.iter().enumerate() {
            match self.quad_of[t as usize] {
                Some((q, j)) if (q as usize) < self.human_rotations => human[q as usize][j as usize] = Some(k),
                Some((q, j)) => quats.entry(q).or_default()[j as usize] = Some(k),
                None => {}
            }
        }
        for (slots, q) in human.into_iter().zip(self.human_rotations()).filter(|_| weight < 1.0) {
            let [Some(x), Some(y), Some(z), Some(w)] = slots else { continue };
            let below = q.map(|t| acc.sum[t as usize] + (1.0 - acc.cov[t as usize]) * self.defaults[t as usize]);
            if motion::opposed([pose[x].1, pose[y].1, pose[z].1, pose[w].1], below) {
                [x, y, z, w].into_iter().for_each(|i| pose[i].1 = -pose[i].1);
            }
        }
        for (q, slots) in quats {
            let [Some(x), Some(y), Some(z), Some(w)] = slots else { continue };
            let below = |j: usize| {
                let i = self.rotations[q as usize][j] as usize;
                acc.sum[i] + (1.0 - acc.cov[i]) * self.defaults[i]
            };
            let dot = pose[x].1 * below(0) + pose[y].1 * below(1) + pose[z].1 * below(2) + pose[w].1 * below(3);
            if dot < 0.0 {
                for k in [x, y, z, w] {
                    pose[k].1 = -pose[k].1;
                }
            }
        }
    }

    fn run_behaviours(&mut self, pi: usize, e: Entered, clips: &[CompiledClip]) {
        for b in e.behaviours {
            let Some(beh) = self.behaviours.get(b.0 as usize).cloned() else { continue };
            match beh {
                Behaviour::ParameterDriver { local_only, parameters } => {
                    if local_only && self.builtins[IS_LOCAL] == 0.0 {
                        continue;
                    }
                    for entry in parameters {
                        self.drive(&entry);
                    }
                }
                Behaviour::PlayableLayerControl { layer, goal_weight, blend_duration } => {
                    let kind = controlled(layer);
                    let now = self.time;
                    if let Some(p) = self.playables.iter_mut().find(|p| p.kind == kind) {
                        p.blend = Some(Blend { start: p.weight, goal: goal_weight, duration: blend_duration, began: now });
                    }
                }
                Behaviour::AnimatorLayerControl { playable, layer, goal_weight, blend_duration } => {
                    let kind = controlled(playable);
                    let now = self.time;
                    if let Some(p) = self.playables.iter_mut().find(|p| p.kind == kind) {
                        if let Some(l) = p.rt.layers.get(layer as usize) {
                            let start = l.weight;
                            p.layer_blends.insert(layer as usize, Blend { start, goal: goal_weight, duration: blend_duration, began: now });
                        }
                    }
                }
                Behaviour::TrackingControl { head, left_hand, right_hand, hip, left_foot, right_foot, left_fingers, right_fingers, eyes, mouth } => {
                    let set = [head, left_hand, right_hand, hip, left_foot, right_foot, left_fingers, right_fingers, eyes, mouth];
                    for (cur, new) in self.tracking.iter_mut().zip(set) {
                        if new != TrackingType::NoChange {
                            *cur = new;
                        }
                    }
                }
                Behaviour::LocomotionControl { disable_locomotion } => self.locomotion_disabled = disable_locomotion,
                Behaviour::TemporaryPoseSpace { enter_pose_space, fixed_delay, delay_time } => {
                    let p = &self.playables[pi];
                    let sdk_wait = if fixed_delay {
                        SdkWait::Since(self.time as f32)
                    } else {
                        SdkWait::Normalized { seconds: delay_time * p.rt.duration(e.layer, e.state, clips), waited: 0.0 }
                    };
                    self.pose_spaces.retain(|s| !(s.playable == pi && s.layer == e.layer));
                    self.pose_spaces.push(PoseSpace {
                        enter: enter_pose_space,
                        playable: pi,
                        layer: e.layer,
                        state: e.state,
                        sdk_wait,
                        delay: delay_time,
                        applied: (delay_time <= 0.0).then_some(self.time),
                    });
                }
            }
        }
    }

    fn advance_pose_spaces(&mut self, dt: f32) {
        let now = self.time;
        let mut keep = Vec::new();
        for mut s in std::mem::take(&mut self.pose_spaces) {
            let Some(applied) = s.applied else {
                let l = &self.playables[s.playable].rt.layers[s.layer];
                let here = match &l.active {
                    Some(a) => a.to.state == s.state,
                    None => l.current.as_ref().is_some_and(|c| c.state == s.state),
                };
                if !here {
                    continue;
                }
                let due = match &mut s.sdk_wait {
                    SdkWait::Since(entered) => now as f32 - *entered >= s.delay,
                    SdkWait::Normalized { seconds, waited } => {
                        *waited += dt;
                        *waited >= *seconds
                    }
                };
                if due {
                    s.applied = Some(now);
                }
                keep.push(s);
                continue;
            };
            if now < applied + s.delay as f64 {
                keep.push(s);
                continue;
            }
            self.view = match (s.enter, self.head, self.head_view) {
                (true, Some(h), Some((scale, v))) => h.point(v) / scale,
                (true, _, _) => self.view,
                (false, _, _) => self.default_view,
            };
        }
        self.pose_spaces = keep;
    }

    /// Each playable's weight and its controller layers' weights, the first layer's always 1.
    pub fn weights(&self) -> Vec<(f32, Vec<f32>)> {
        self.playables
            .iter()
            .map(|p| (p.weight, p.rt.layers.iter().enumerate().map(|(i, l)| if i == 0 { 1.0 } else { l.weight }).collect()))
            .collect()
    }

    /// Each playable's animator parameters an animation curve drives, with their values.
    pub fn curve_parameters(&self) -> Vec<Vec<(String, f32)>> {
        self.playables
            .iter()
            .map(|p| {
                p.rt.params
                    .iter()
                    .zip(&p.rt.curve_controlled)
                    .filter(|(_, c)| **c)
                    .map(|(q, _)| (q.name.clone(), q.value))
                    .collect()
            })
            .collect()
    }

    fn source_value(&self, name: &str) -> f32 {
        self.get(name).unwrap_or(0.0)
    }

    fn drive(&mut self, entry: &DriverEntry) {
        let name = match entry {
            DriverEntry::Set { name, .. }
            | DriverEntry::Add { name, .. }
            | DriverEntry::Random { name, .. }
            | DriverEntry::Copy { name, .. } => name.clone(),
        };
        let Some(&i) = self.index.get(&name) else { return };
        let kind = self.parameters[i].kind;
        let old = self.parameters[i].value;
        let copy = |s: &Self, source: &str, r: &Option<crate::model::ConvertRange>| -> f32 {
            let v = s.source_value(source);
            match r {
                None => v,
                Some(r) => {
                    if r.dest_max != r.dest_min {
                        let t = if r.source_max != r.source_min { ((v - r.source_min) / (r.source_max - r.source_min)).clamp(0.0, 1.0) } else { 0.0 };
                        r.dest_min + (r.dest_max - r.dest_min) * t
                    } else {
                        r.dest_min
                    }
                }
            }
        };
        let new = match (kind, entry) {
            (Kind::Int, DriverEntry::Set { value, .. }) => value.trunc(),
            (Kind::Int, DriverEntry::Add { value, .. }) => old + value.trunc(),
            (Kind::Int, DriverEntry::Random { value_min, value_max, .. }) => {
                self.random.range_int(*value_min as i32, (*value_max as i32).saturating_add(1)) as f32
            }
            (Kind::Int, DriverEntry::Copy { source, convert_range, .. }) => copy(self, source, convert_range).trunc(),
            (Kind::Float, DriverEntry::Set { value, .. }) => *value,
            (Kind::Float, DriverEntry::Add { value, .. }) => old + value,
            (Kind::Float, DriverEntry::Random { value_min, value_max, .. }) => self.random.range_float(*value_min, *value_max),
            (Kind::Float, DriverEntry::Copy { source, convert_range, .. }) => copy(self, source, convert_range),
            (_, DriverEntry::Set { value, .. }) => (*value != 0.0) as u8 as f32,
            (_, DriverEntry::Add { value, .. }) => (((old != 0.0) as u8 as f64 + *value as f64) != 0.0) as u8 as f32,
            (_, DriverEntry::Random { chance, .. }) => (self.random.range_float(0.0, 1.0) < *chance) as u8 as f32,
            (_, DriverEntry::Copy { source, convert_range, .. }) => (copy(self, source, convert_range) != 0.0) as u8 as f32,
        };
        let p = &mut self.parameters[i];
        if matches!(kind, Kind::Bool | Kind::Trigger) && !p.synced {
            p.value = new;
            p.last = Some(new);
            for pl in &mut self.playables {
                if let Some(&j) = pl.rt.index.get(&name) {
                    if pl.rt.curve_controlled[j] {
                        continue;
                    }
                    let k = pl.rt.params[j].kind;
                    pl.rt.params[j].value = Self::convert(k, new);
                }
            }
            return;
        }
        p.value = new;
    }
}

fn node_of(t: &Target) -> Option<u32> {
    match t {
        Target::NodeActive(n)
        | Target::RendererEnabled(n)
        | Target::BlendShape(n, _)
        | Target::MaterialProperty(n, _)
        | Target::ParticleSystem(n, _)
        | Target::Translation(n, _)
        | Target::Rotation(n, _)
        | Target::Scale(n, _)
        | Target::Slot(n, _) => Some(*n),
        _ => None,
    }
}

/// What a zero-length transition from a blend tree into a state with a motion, both writing defaults, pulls to the
/// controller's defaults: the animator parameters among what the source animates and the destination does not.
fn pulled(rt: &ControllerRt, li: usize, clips: &[CompiledClip], defaults: &[f32]) -> Vec<u32> {
    let l = &rt.layers[li];
    let (None, Some(p), Some(to)) = (&l.active, &l.snapped, &l.current) else { return vec![] };
    let wd = |s: crate::model::StateId| rt.state(li, s).is_some_and(|s| s.write_defaults);
    if rt.motion(li, to.state).is_none() || matches!(rt.motion(li, p.state), Some(Motion::Clip(_))) || !wd(p.state) || !wd(to.state) {
        return vec![];
    }
    let dest = playing_pose(rt, li, to, clips, defaults, false);
    playing_pose(rt, li, p, clips, defaults, false).iter().map(|x| x.0).filter(|&t| !dest.contains(t)).collect()
}

/// What an additive layer adds this frame, by target: the sum of its shares' offsets and of their weights. A
/// crossfade's destination offset turns into the source's hemisphere, and an interrupted one fades from the offsets
/// the layer added when interrupted, as corpus 3's emote pack and the crossfade probe show.
fn additive_offsets(rt: &ControllerRt, li: usize, clips: &[CompiledClip], defaults: &[f32], body: Option<[u32; 7]>, rotations: &[[u32; 4]], humanoid: bool, last: &Offsets) -> Rc<Offsets> {
    let sampled = |c: &machine::Playing| (motion_pose(rt, li, c.state, Sample::Reference, &[], clips, defaults, true), playing_pose(rt, li, c, clips, defaults, true));
    let offset = |(reference, pose): (Rc<Pose>, Rc<Pose>)| -> Vec<(u32, f32)> {
        let r = |t: u32| reference.get(t).map_or(defaults[t as usize], |r| r.0);
        let mut d: Vec<(u32, f32)> = pose.iter().map(|(t, v, _)| (t, v - r(t))).collect();
        if !humanoid {
            for q in rotations {
                let Some(keys) = whole_at(q.map(|t| d.binary_search_by_key(&t, |x| x.0).ok())) else { continue };
                let from = motion::unit(glam::Quat::from_array(q.map(r)));
                let to = motion::unit(glam::Quat::from_array(q.map(|t| pose.get(t).unwrap().0)));
                let turn = from.conjugate() * to;
                for (k, v) in keys.into_iter().zip([turn.x, turn.y, turn.z, turn.w - 1.0]) {
                    d[k].1 = v;
                }
            }
        }
        if let Some(b) = body.filter(|b| b.iter().all(|&t| pose.contains(t))) {
            let read = |f: &dyn Fn(u32) -> f32| (glam::Vec3::new(f(b[0]), f(b[1]), f(b[2])), glam::Quat::from_xyzw(f(b[3]), f(b[4]), f(b[5]), f(b[6])));
            let ((clip_t, clip_q), (ref_t, ref_q)) = (read(&|t| pose.get(t).unwrap().0), read(&r));
            let back = motion::unit(ref_q).conjugate();
            let (dt, dq) = (back * (clip_t - ref_t), back * motion::unit(clip_q));
            for (&id, v) in b.iter().zip([dt.x, dt.y, dt.z, dq.x, dq.y, dq.z, dq.w - 1.0]) {
                let k = d.binary_search_by_key(&id, |x| x.0).unwrap();
                d[k].1 = v;
            }
        }
        d
    };
    let full = |d: Vec<(u32, f32)>| -> Offsets { d.into_iter().map(|(t, v)| (t, v, 1.0)).collect() };
    let l = &rt.layers[li];
    let (under, mut over, w) = match (&l.active, &l.current) {
        // An empty source without write defaults feeds the last blended offset back into the fade.
        (Some(a @ machine::Active { from: From::State(from), .. }), _)
            if rt.motion(li, from.state).is_none() && rt.state(li, from.state).is_some_and(|s| !s.write_defaults) =>
        {
            (last.clone(), offset(sampled(&a.to)), a.progress())
        }
        (Some(a @ machine::Active { from: From::State(from), .. }), _) if a.progress() > 0.0 => (full(offset(sampled(from))), offset(sampled(&a.to)), a.progress()),
        (Some(a @ machine::Active { from: From::Frozen(held), .. }), _) if rt.layer_defs[li].blending == LayerBlending::Additive => (offsets(held.iter().copied()), offset(sampled(&a.to)), a.progress()),
        (_, Some(c)) => {
            // Outside a transition the offsets are the same while both samples are.
            let (reference, pose) = sampled(c);
            if let Some((r, p, o)) = &rt.additive_memo.borrow()[li] {
                if Rc::ptr_eq(r, &reference) && Rc::ptr_eq(p, &pose) {
                    return o.clone();
                }
            }
            let o = Rc::new(full(offset((reference.clone(), pose.clone()))));
            rt.additive_memo.borrow_mut()[li] = Some((reference, pose, o.clone()));
            return o;
        }
        _ => return Rc::default(),
    };
    const UNIT: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
    let over_at = |over: &[(u32, f32)], t: u32| over.binary_search_by_key(&t, |x| x.0).ok();
    for q in rotations {
        let o = q.map(|t| over_at(&over, t).map(|k| over[k].1));
        let u = q.map(|t| offset_of(&under, t).map(|(v, c)| if c > 0.0 { v / c } else { 0.0 }));
        let (Some(o), Some(u)) = (whole(o), whole(u)) else { continue };
        let (o, u) = ([o[0], o[1], o[2], o[3] + 1.0], [u[0], u[1], u[2], u[3] + 1.0]);
        if motion::opposed(o, u) {
            for ((&t, v), unit) in q.iter().zip(o).zip(UNIT) {
                let k = over_at(&over, t).unwrap();
                over[k].1 = -v - unit;
            }
        }
    }
    let mut now = Vec::with_capacity(under.len() + over.len());
    let (mut under, mut over) = (under.into_iter().peekable(), over.into_iter().peekable());
    loop {
        let t = match (under.peek(), over.peek()) {
            (Some(u), Some(o)) => u.0.min(o.0),
            (Some(u), None) => u.0,
            (None, Some(o)) => o.0,
            (None, None) => break,
        };
        let mut e = (0.0f32, 0.0f32);
        if let Some((_, v, c)) = under.next_if(|u| u.0 == t) {
            e.0 += (1.0 - w) * v;
            e.1 += (1.0 - w) * c;
        }
        if let Some((_, v)) = over.next_if(|o| o.0 == t) {
            e.0 += w * v;
            e.1 += w;
        }
        now.push((t, e.0, e.1));
    }
    Rc::new(now)
}

/// Offsets from entries in any order, a target's last entry winning.
fn offsets(pairs: impl Iterator<Item = (u32, f32, f32)>) -> Offsets {
    let mut o: Offsets = pairs.collect();
    o.reverse();
    o.sort_by_key(|x| x.0);
    o.dedup_by_key(|x| x.0);
    o
}

/// A target's offset and weight in `o`.
fn offset_of(o: &Offsets, t: u32) -> Option<(f32, f32)> {
    o.binary_search_by_key(&t, |x| x.0).ok().map(|k| (o[k].1, o[k].2))
}

/// A playing state's pose, its motion sampled where its time parameter puts it.
fn playing_pose(rt: &ControllerRt, layer: usize, p: &machine::Playing, clips: &[CompiledClip], defaults: &[f32], additive: bool) -> Rc<Pose> {
    motion_pose(rt, layer, p.state, Sample::At(rt.sampled(layer, p.state, p.time)), &p.direct_starts, clips, defaults, additive)
}

fn parameter(targets: &[Target], i: usize) -> bool {
    matches!(targets[i], Target::AnimatorParameter(_))
}

/// Whether a state without write defaults holds a target: not a resting one no clip curves, an animator parameter, or
/// a part of the human pose.
fn holdable(targets: &[Target], curved: &[bool], whole: &[bool], i: usize) -> bool {
    !(targets[i].rests_at_default() && !curved[i]) && !parameter(targets, i) && !whole[i]
}

/// A leaf's normalized time when its state's is `time`: a direct child's looping clip counts from when it began.
fn leaf_at(l: &Leaf, c: &CompiledClip, time: f32, starts: &[(u32, f32)], offset: f32) -> f32 {
    let began = if l.direct && c.looping { starts.iter().find(|(id, _)| *id == l.branch).map_or(0.0, |&(_, t)| t) } else { 0.0 };
    let elapsed = time - began;
    if l.time_scale < 0.0 { 1.0 - (elapsed + offset) } else { elapsed + offset }
}

/// Where a playing leaf samples its clip, from its normalized time: a mirrored state plays its looping humanoid clips
/// half a cycle on, whatever drives its time.
fn sample_point(l: &Leaf, clips: &[CompiledClip], at: f32, mirror_phase: f32) -> f32 {
    let c = clips[l.clip as usize].variant(l.mirror);
    at + l.cycle_offset + c.cycle_offset + if clips[l.clip as usize].mirrored.is_some() && c.looping { mirror_phase } else { 0.0 }
}

/// Each leaf a playing state samples, with where it samples it, as [`playing_pose`] does.
fn leaf_samples(rt: &ControllerRt, layer: usize, state: crate::model::StateId, time: f32, starts: &[(u32, f32)], clips: &[CompiledClip]) -> Vec<(Leaf, f32)> {
    let time = rt.sampled(layer, state, time);
    let mut ls = Vec::new();
    rt.state_leaves(layer, state, &mut ls);
    let offset = rt.cycle_offset(layer, state);
    let mirror_phase = if rt.state_mirrors(layer, state) { 0.5 } else { 0.0 };
    ls.into_iter()
        .filter(|l| l.weight != 0.0 || l.direct)
        .map(|l| {
            let at = leaf_at(&l, clips[l.clip as usize].variant(l.mirror), time, starts, offset);
            (l, sample_point(&l, clips, at, mirror_phase))
        })
        .collect()
}

/// One motion at one normalized time: the value of every target it writes, and whether only an animated
/// transform's undriven components put it there. Under a direct blend tree a leaf at weight zero, its own weight
/// parameter below zero or its 1D tree's end, still writes its share, nothing, but for transforms and muscles; a
/// leaf whose parameter is zero does not play.
#[derive(Clone, Copy)]
enum Sample {
    /// A normalized state time.
    At(f32),
    /// The pose an additive layer subtracts: each clip's reference pose, or its first frame.
    Reference,
}

fn motion_pose(rt: &ControllerRt, layer: usize, state: crate::model::StateId, sample: Sample, starts: &[(u32, f32)], clips: &[CompiledClip], defaults: &[f32], additive: bool) -> Rc<Pose> {
    let time = match sample {
        Sample::At(t) => t,
        Sample::Reference => 0.0,
    };
    let offset = rt.cycle_offset(layer, state);
    let mirror_phase: f32 = if rt.state_mirrors(layer, state) { 0.5 } else { 0.0 };
    rt.leaves(layer, state, |ls| {
        // Where a still clip is sampled changes nothing it gives.
        let still = ls.iter().all(|l| still(l, clips));
        let mut key = Vec::with_capacity(5 + 2 * starts.len() + 8 * ls.len());
        if still {
            key.extend([ls.len() as u32, u32::MAX]);
        } else {
            key.extend([ls.len() as u32, time.to_bits(), offset.to_bits(), mirror_phase.to_bits(), starts.len() as u32]);
            key.extend(starts.iter().flat_map(|&(b, t)| [b, t.to_bits()]));
        }
        let sampled_at = key.len();
        key.extend(ls.iter().flat_map(|l| {
            [l.clip, l.weight.to_bits(), l.time_scale.to_bits(), l.cycle_offset.to_bits(), l.direct as u32 | (l.mirror as u32) << 1, l.id, l.gate.to_bits(), l.branch]
        }));
        rt.pose_memo((layer, state, matches!(sample, Sample::Reference), additive), key, |key, last| {
            let blend = |only: Option<&[bool]>| motion_pose_anew(ls, only, sample, time, offset, mirror_phase, starts, clips, defaults, additive);
            let part = last.filter(|_| rt.partial).and_then(|(was, pose)| Some((stale_targets(ls, key, was, sampled_at, clips, defaults.len())?, pose)));
            let (pose, recomputed) = match part {
                Some((only, last)) => {
                    let (fresh, recomputed) = blend(Some(&only));
                    (last.merged(&only, fresh), recomputed)
                }
                None => blend(None),
            };
            rt.recomputed.set(rt.recomputed.get() + recomputed);
            pose
        })
    })
}

/// The targets a direct tree's blend must compute again when only its leaves' weights or where it samples moved since
/// `was`, keyed as [`motion_pose`] keys them, leaf count first and the sample's bits before `sampled_at`: those the
/// reweighted leaves write, and the animated leaves too when the sample moved, and while the weights leave a share of
/// the rest pose every human slot. None when anything else changed. A target's blend reads only the leaves writing it
/// and, for a rotation, its other components, which every clip writes with it.
fn stale_targets(ls: &[Leaf], key: &[u32], was: &[u32], sampled_at: usize, clips: &[CompiledClip], targets: usize) -> Option<Vec<bool>> {
    const WEIGHT: usize = 1;
    const GATE: usize = 6;
    if !ls.iter().any(|l| l.direct) || was.len() != key.len() || was[0] != key[0] {
        return None;
    }
    let moved = !key[..sampled_at].iter().eq(&was[..sampled_at]);
    let (key, was) = (&key[sampled_at..], &was[sampled_at..]);
    let mut only = vec![false; targets];
    let variant = |l: &Leaf| clips[l.clip as usize].variant(l.mirror);
    for ((l, now), then) in ls.iter().zip(key.chunks(8)).zip(was.chunks(8)) {
        if (0..8).any(|j| j != WEIGHT && j != GATE && now[j] != then[j]) {
            return None;
        }
        if now[WEIGHT] != then[WEIGHT] || moved && !still(l, clips) {
            variant(l).writes.iter().for_each(|&t| only[t as usize] = true);
        }
    }
    let short = |w: &mut dyn Iterator<Item = f32>| 1.0 - w.sum::<f32>();
    let (now, then) = (short(&mut ls.iter().map(|l| l.weight)), short(&mut was.chunks(8).map(|c| f32::from_bits(c[WEIGHT]))));
    if now.to_bits() != then.to_bits() && (now > 0.0 || then > 0.0) {
        ls.iter().for_each(|l| variant(l).human_slots().iter().for_each(|&t| only[t as usize] = true));
    }
    Some(only)
}

/// Whether a leaf gives the same wherever its clip is sampled, mirrored or as its own first frame.
fn still(l: &Leaf, clips: &[CompiledClip]) -> bool {
    clips[l.clip as usize].variant(l.mirror).still && clips[l.clip as usize].variant(false).still
}

#[allow(clippy::too_many_arguments)]
fn motion_pose_anew(ls: &[Leaf], only: Option<&[bool]>, sample: Sample, time: f32, offset: f32, mirror_phase: f32, starts: &[(u32, f32)], clips: &[CompiledClip], defaults: &[f32], additive: bool) -> (Pose, usize) {
    let writes = |l: &Leaf| &clips[l.clip as usize].variant(l.mirror).writes;
    // Leaves that write none of `only` add nothing to it.
    let picked: Vec<&Leaf> = match only {
        Some(o) => ls.iter().filter(|l| writes(l).iter().any(|&t| o[t as usize])).collect(),
        None => ls.iter().collect(),
    };
    let mut keys: Vec<u32> = picked.iter().flat_map(|l| writes(l).iter().copied().filter(|&t| only.is_none_or(|o| o[t as usize]))).collect();
    keys.sort_unstable();
    keys.dedup();
    let at = |t: u32| keys.binary_search(&t).ok();
    let mut acc: Vec<(f32, bool)> = vec![(0.0, true); keys.len()];
    let direct = ls.iter().any(|l| l.direct);
    let mut rests = vec![false; keys.len()];
    for l in &picked {
        let c = clips[l.clip as usize].variant(l.mirror);
        let resting = || c.fill.iter().filter(|f| f.1.is_none()).filter_map(|f| at(f.0));
        resting().for_each(|k| rests[k] = true);
        for k in c.writes.iter().filter_map(|&t| at(t)) {
            acc[k].1 &= rests[k];
        }
        resting().for_each(|k| rests[k] = false);
    }
    let mut rotations: Vec<[u32; 4]> = picked.iter().flat_map(|l| clips[l.clip as usize].variant(l.mirror).rotations.iter().copied()).collect();
    rotations.sort_unstable();
    rotations.dedup();
    let rotations: Vec<([u32; 4], Option<[usize; 4]>)> = rotations.into_iter().map(|q| (q, whole_at(q.map(at)))).collect();
    let mut leads: Vec<Option<[usize; 4]>> = vec![None; keys.len()];
    rotations.iter().filter_map(|(_, k)| *k).for_each(|k| leads[k[0]] = Some(k));
    let mut started = false;
    let mut weighted = vec![false; keys.len()];
    let mut own: Vec<Option<f32>> = vec![None; keys.len()];
    let mut touched: Vec<usize> = Vec::new();
    for l in picked.iter().filter(|l| l.weight != 0.0 || l.direct) {
        let c = clips[l.clip as usize].variant(l.mirror);
        touched.iter().for_each(|&k| own[k] = None);
        touched.clear();
        let mut put = |t: u32, v: f32| {
            let Some(k) = at(t) else { return assert!(only.is_some(), "a clip samples only what the motion writes") };
            if own[k].replace(v).is_none() {
                touched.push(k);
            }
        };
        let at_time = leaf_at(l, c, time, starts, offset);
        match (sample, c.reference) {
            (Sample::Reference, Some((r, seconds))) => {
                let r = &clips[r as usize];
                let r = if c.mirror == r.mirror { r.variant(l.mirror) } else { r.variant(!l.mirror) };
                r.sample(if r.length > 0.0 { seconds / r.length } else { 0.0 }, defaults, additive, &mut |t, v| {
                    if c.writes.binary_search(&t).is_ok() {
                        put(t, v);
                    }
                });
                c.unreferenced.iter().for_each(|&(t, v)| put(t, v));
            }
            // The first frame an additive layer subtracts is the clip's own, whatever mirrors the state.
            (Sample::Reference, None) => clips[l.clip as usize].variant(false).sample(at_time + l.cycle_offset, defaults, additive, &mut put),
            (Sample::At(_), _) => c.sample(sample_point(l, clips, at_time, mirror_phase), defaults, additive, &mut put),
        }
        if !direct {
            for (k, (o, &t)) in own.iter_mut().zip(&keys).enumerate() {
                if o.is_none() {
                    *o = Some(defaults[t as usize]);
                    touched.push(k);
                }
            }
        }
        if started {
            for k in touched.iter().filter_map(|&k| leads[k]) {
                let Some(v) = whole(k.map(|k| own[k])) else { continue };
                if (0..4).map(|j| v[j] * acc[k[j]].0).sum::<f32>() < 0.0 {
                    k.iter().for_each(|&k| own[k] = own[k].map(|v| -v));
                }
            }
        }
        if l.weight == 0.0 {
            for &k in &touched {
                if c.resting.binary_search(&keys[k]).is_ok() {
                    own[k] = None;
                }
            }
        }
        for &k in &touched {
            let Some(v) = own[k] else { continue };
            acc[k].0 += l.weight * v;
            if direct {
                weighted[k] = true;
            }
        }
        started = true;
    }
    let kept: Vec<bool> = if direct { weighted.clone() } else { vec![true; keys.len()] };
    if direct {
        // Unity's human pose is whole: what a direct tree's weights leave short of one is the rest pose.
        let short = 1.0 - ls.iter().map(|l| l.weight).sum::<f32>();
        if short > 0.0 {
            for l in ls.iter().filter(|l| l.weight != 0.0) {
                for &t in clips[l.clip as usize].variant(l.mirror).human_slots() {
                    if let Some(k) = at(t).filter(|&k| kept[k] && std::mem::take(&mut weighted[k])) {
                        acc[k].0 += short * defaults[t as usize];
                    }
                }
            }
        }
    }
    // A state's body and goal rotations leave it as directions: a blend tree's sum of turns far apart falls short of
    // unit length, and a crossfade from the identity into it would weigh it less (corpus 4 to 6 entering an emote).
    let human = |q: &[u32; 4]| ls.iter().any(|l| clips[l.clip as usize].variant(l.mirror).human_slots().binary_search(&q[0]).is_ok());
    for (_, k) in rotations.iter().filter(|(q, _)| human(q)) {
        let Some(k) = k.filter(|k| k.iter().all(|&k| kept[k])) else { continue };
        let Some(v) = Some(glam::Quat::from_array(k.map(|k| acc[k].0))).filter(|v| v.length_squared() > 0.0) else { continue };
        k.iter().zip(v.normalize().to_array()).for_each(|(&k, c)| acc[k].0 = c);
    }
    let blended = keys.len();
    (Pose(keys.into_iter().zip(acc).zip(kept).filter(|x| x.1).map(|((t, (v, f)), _)| (t, v, f)).collect()), blended)
}

/// Where each of a quaternion's four components sits, when all are present.
fn whole_at(q: [Option<usize>; 4]) -> Option<[usize; 4]> {
    Some([q[0]?, q[1]?, q[2]?, q[3]?])
}

/// The targets a write-defaults state's direct-tree leaves write only at weight zero, which they cover not at all.
fn uncovered(rt: &ControllerRt, li: usize, state: crate::model::StateId, clips: &[CompiledClip], targets: &[Target]) -> Rc<Uncovered> {
    let wd = rt.state(li, state).is_some_and(|s| s.write_defaults);
    let anew = |ls: &[Leaf]| -> Uncovered {
        if !wd || !ls.iter().any(|l| l.direct) {
            return Uncovered::default();
        }
        let mut weight = vec![None::<f32>; targets.len()];
        for l in ls {
            for &t in &clips[l.clip as usize].variant(l.mirror).writes {
                *weight[t as usize].get_or_insert(0.0) += l.weight.abs();
            }
        }
        let zero = |t: usize| weight[t] == Some(0.0) && !matches!(targets[t], Target::AnimatorParameter(_) | Target::Slot(..));
        Uncovered((0..targets.len()).filter(|&t| zero(t)).map(|t| t as u32).collect())
    };
    rt.with_leaves(li, state, |m| {
        let pattern = || m.leaves.iter().flat_map(|l| [l.clip, l.mirror as u32 | (l.direct as u32) << 1 | ((l.weight.abs() == 0.0) as u32) << 2]);
        match &m.uncovered {
            Some((p, u)) if p.iter().copied().eq(pattern()) => u.clone(),
            _ => {
                let u = Rc::new(anew(&m.leaves));
                m.uncovered = Some((pattern().collect(), u.clone()));
                u
            }
        }
    })
    .unwrap_or_default()
}

/// The targets a write-defaults state's direct-tree leaves leave uncovered, in order.
#[derive(Default)]
pub(crate) struct Uncovered(Vec<u32>);

impl Uncovered {
    fn contains(&self, t: &u32) -> bool {
        self.0.binary_search(t).is_ok()
    }
}

/// Marks in `out` which targets a playable's writes this frame give to `kept` on a humanoid rig, by layer: those the
/// layer's leaves at weight write, the source's too during a transition and the state it shows on a snap frame; false,
/// every target, under
/// a motion without write defaults or a transition from a frozen pose, which no trace separates. The marks pool across
/// the playable's layers: the hold probe's held fill is kept while another layer plays a motion without write defaults.
fn kept_by(rt: &ControllerRt, li: usize, clips: &[CompiledClip], out: &mut [bool]) -> bool {
    let l = &rt.layers[li];
    let states: Vec<crate::model::StateId> = match (&l.active, &l.current) {
        (Some(a), _) => match &a.from {
            From::State(s) => vec![s.state, a.to.state],
            From::Frozen(_) => return false,
        },
        (None, Some(c)) => vec![snap_shown(rt, li).unwrap_or(c).state],
        (None, None) => vec![],
    };
    for state in states {
        if rt.motion(li, state).is_some() && rt.state(li, state).is_some_and(|s| !s.write_defaults) {
            return false;
        }
        rt.with_leaves(li, state, |m| {
            for l in m.leaves.iter().filter(|l| l.weight != 0.0) {
                clips[l.clip as usize].variant(l.mirror).writes.iter().for_each(|&t| out[t as usize] = true);
            }
        });
    }
    true
}

/// The source a layer still shows on a snap frame. On the frame a zero-length transition takes a controller's first
/// layer from a state with a motion into an empty state, both writing defaults, Unity shows the source, advanced, as
/// the blend duration and write-defaults layering probes show; a later layer returns at once.
fn snap_shown(rt: &ControllerRt, li: usize) -> Option<&machine::Playing> {
    let l = &rt.layers[li];
    let cur = l.current.as_ref()?;
    let wd = |s: crate::model::StateId| rt.state(li, s).is_some_and(|s| s.write_defaults);
    l.snapped.as_ref().filter(|p| li == 0 && l.active.is_none() && rt.motion(li, cur.state).is_none() && wd(cur.state) && rt.motion(li, p.state).is_some() && wd(p.state))
}

/// A layer's pose this frame: each target it writes, with how much of it the layer covers. Outside a transition a
/// state covers what its motion animates. During one, the source covers by the remaining weight what it animates, and
/// without write defaults also every other bound target but transforms at the value beneath; the destination covers
/// by the transition's weight what it animates, and under write defaults every other bound target at its rest value.
/// What a write-defaults state's motion binds but does not write this frame takes the value beneath, else last
/// frame's (`through`); under a direct blend tree, else last frame's only when another layer binds it, else its
/// default (`reset`): the traces show a lone direct-tree toggle returning to its default where a 2D tree's released
/// child with a length holds. A target other than an animator parameter or a material slot that only this state's
/// zero-length clips write takes the value beneath, else its default: the blend duration probe's 2D trees reset a
/// released zero-length child's shape the frame its weight reaches zero, alone or under a direct tree, while corpus
/// parameters driven by zero-length clips hold. The blend duration probe's trees without write defaults show a direct
/// tree feeding back each bound target from last frame, by the weight of the leaves that do not write it, with the
/// default making up what its weights leave short of one. Under write defaults a target only a direct tree's leaves
/// at weight zero write is covered by none of them, so it keeps the value beneath, as a toggle's far end over a
/// radial shows; an animator parameter they write still takes the zero share. A destination rotation of `quats` in the
/// other hemisphere from its source is negated before the two blend, unless, without `turns_over`, it is a humanoid
/// rotation only the source's clips key in part: then the source is negated (corpus 4 to 6). With `turns_over`, a crossfade from a playing
/// state whose humanoid source and destination rotations both lie in the other hemisphere from the value beneath
/// comes out negated. On a snap frame ([`snap_shown`]) the layer gives its source's pose, where what the source's
/// lasting clips bind but do not write this frame takes its default rather than last frame's.
#[allow(clippy::too_many_arguments)]
fn layer_pose(rt: &ControllerRt, li: usize, clips: &[CompiledClip], defaults: &[f32], bound: &[u32], slots: &[u32], targets: &[Target], quats: &[[u32; 4]], turns_over: bool, beneath: &dyn Fn(u32) -> f32, held: &dyn Fn(u32) -> f32, through: &dyn Fn(u32) -> f32, reset: &dyn Fn(u32) -> f32) -> (Vec<(u32, f32, f32)>, Option<u64>) {
    let l = &rt.layers[li];
    let Some(cur) = &l.current else { return (vec![], None) };
    let lag = snap_shown(rt, li);
    let steady = match &l.active {
        Some(a) if a.progress() > 0.0 => None,
        Some(a) => match &a.from {
            From::State(p) => Some(p),
            From::Frozen(v) => return (v.clone(), None),
        },
        None => Some(lag.unwrap_or(cur)),
    };
    let animated = |m: &Pose| -> HashMap<u32, f32> { m.iter().filter(|x| !x.2).map(|(t, v, _)| (t, v)).collect() };
    match (&l.active, steady) {
        (_, Some(cur)) => {
            let sampled = playing_pose(rt, li, cur, clips, defaults, false);
            let walked = rt.leaves_walked(li, cur.state);
            let read = |k: u8, t: u32| match k {
                0 => beneath(t),
                1 => held(t),
                2 => through(t),
                _ => reset(t),
            };
            if let Some(m) = &rt.layer_memo.borrow()[li] {
                if Rc::ptr_eq(&m.sampled, &sampled) && m.lag == lag.is_some() && m.walked == walked && m.reads.iter().all(|&(k, t, v)| read(k, t).to_bits() == v) {
                    return (m.pose.clone(), Some(m.generation));
                }
            }
            // The pose is the same while the sample and every value read below are.
            let reads = std::cell::RefCell::new(Vec::new());
            let read = |k: u8, t: u32| {
                let v = read(k, t);
                reads.borrow_mut().push((k, t, v.to_bits()));
                v
            };
            let (beneath, held, through, reset) = (|t| read(0, t), |t| read(1, t), |t| read(2, t), |t| read(3, t));
            let mut pose = rt.scratch.borrow_mut();
            pose.reset(defaults.len());
            sampled.iter().filter(|x| !x.2).for_each(|(t, v, _)| pose.insert(t, v));
            let wd = rt.state(li, cur.state).is_some_and(|s| s.write_defaults);
            let uncovered = uncovered(rt, li, cur.state, clips, targets);
            if rt.motion(li, cur.state).is_some() {
                let shown: HashSet<u32> =
                    pose.keys.iter().filter_map(|&t| if let Target::Slot(n, _) = targets[t as usize] { Some(n) } else { None }).collect();
                for &t in slots {
                    if !wd || matches!(targets[t as usize], Target::Slot(n, _) if shown.contains(&n)) {
                        pose.or_insert_with(t, || defaults[t as usize]);
                    }
                }
            }
            if let Some(m) = rt.motion(li, cur.state) {
                let direct = matches!(&m, Motion::BlendTree(b) if matches!(b.algorithm, BlendAlgorithm::Direct { .. }));
                let ids = rt.state_clips(li, cur.state, |ids| ids.sort_by_key(|&c| !(clips[c as usize].length > 0.0)));
                if direct && !wd {
                    let mut ls = Vec::new();
                    rt.state_leaves(li, cur.state, &mut ls);
                    let sum: f32 = ls.iter().map(|l| l.weight).sum();
                    for &t in bound.iter().filter(|&&t| !targets[t as usize].rests_at_default() && !targets[t as usize].discrete()) {
                        let covered: f32 = ls.iter().filter(|l| clips[l.clip as usize].variant(l.mirror).writes.binary_search(&t).is_ok()).map(|l| l.weight).sum();
                        let own = pose.get(t).unwrap_or(0.0);
                        pose.insert(t, own + (sum - covered) * held(t) + (1.0 - sum).max(0.0) * defaults[t as usize]);
                    }
                }
                for &c in ids.iter() {
                    let lasting = clips[c as usize].length > 0.0;
                    for &t in &clips[c as usize].writes {
                        if !targets[t as usize].rests_at_default() {
                            let shown = !matches!(targets[t as usize], Target::AnimatorParameter(_) | Target::Slot(..));
                            pose.or_insert_with(t, || if !wd {
                                held(t)
                            } else if !lasting && shown {
                                beneath(t)
                            } else if lag.is_some() {
                                defaults[t as usize]
                            } else if direct {
                                reset(t)
                            } else {
                                through(t)
                            });
                        }
                    }
                }
            }
            pose.keys.sort_unstable();
            let v: Vec<(u32, f32, f32)> = pose.keys.iter().map(|&t| (t, pose.values[t as usize], if uncovered.contains(&t) { 0.0 } else { 1.0 })).collect();
            drop(pose);
            let generation = rt.layer_generation.get() + 1;
            rt.layer_generation.set(generation);
            rt.layer_memo.borrow_mut()[li] = Some(machine::LayerMemo { sampled, lag: lag.is_some(), walked, reads: reads.into_inner(), pose: v.clone(), generation });
            (v, Some(generation))
        }
        (None, None) => (vec![], None),
        (Some(a), None) => {
            let w = a.progress();
            let (mut from, from_wd): (HashMap<u32, (f32, f32)>, bool) = match &a.from {
                From::State(p) => (
                    {
                        let uncovered = uncovered(rt, li, p.state, clips, targets);
                        animated(&playing_pose(rt, li, p, clips, defaults, false)).into_iter().map(|(t, v)| (t, (v, if uncovered.contains(&t) { 0.0 } else { 1.0 }))).collect()
                    },
                    rt.state(li, p.state).is_some_and(|s| s.write_defaults),
                ),
                From::Frozen(v) => (v.iter().map(|&(t, v, c)| (t, (v, c))).collect(), true),
            };
            let mut to = animated(&playing_pose(rt, li, &a.to, clips, defaults, false));
            // Measured only in Action: corpus 4 to 6 entering an AFK pose turn over there, while corpus 4 leaving an emote
            // (the source alone opposite) and the composition probe's mirrored goals in Base keep their sign. No trace
            // shows another playable, an interrupted crossfade or a generic rotation.
            if turns_over && matches!(a.from, From::State(_)) {
                for q in quats.iter().filter(|q| matches!(targets[q[0] as usize], Target::Muscle(_))) {
                    let (Some(src), Some(dst)) = (whole(q.map(|t| from.get(&t).map(|s| s.0))), whole(q.map(|t| to.get(&t).copied()))) else { continue };
                    let under = q.map(|t| beneath(t));
                    if motion::opposed(src, under) && motion::opposed(dst, under) {
                        q.iter().for_each(|t| from.get_mut(t).unwrap().0 *= -1.0);
                    }
                }
            }
            let to_wd = rt.state(li, a.to.state).is_some_and(|s| s.write_defaults);
            let source = |t: u32| {
                from.get(&t).copied().or_else(|| {
                    if from_wd && to_wd {
                        Some((defaults[t as usize], 1.0))
                    } else {
                        (!targets[t as usize].rests_at_default()).then(|| (beneath(t), 1.0))
                    }
                })
            };
            let leaves = |state: crate::model::StateId| {
                let mut ls = Vec::new();
                rt.state_leaves(li, state, &mut ls);
                ls.retain(|l| l.weight != 0.0);
                ls
            };
            let (from_leaves, to_leaves) = (match &a.from { From::State(p) => leaves(p.state), From::Frozen(_) => vec![] }, leaves(a.to.state));
            let keyed_in_part = |ls: &[Leaf], q: &[u32; 4]| ls.iter().any(|l| clips[l.clip as usize].variant(l.mirror).keys_in_part(q));
            let mut yielding = HashSet::default();
            for q in quats {
                let (Some(over), Some(under)) = (whole(q.map(|t| to.get(&t).copied())), whole(q.map(|t| source(t).map(|s| s.0)))) else { continue };
                if !motion::opposed(over, under) {
                    continue;
                }
                if !turns_over && matches!(targets[q[0] as usize], Target::Muscle(_)) && keyed_in_part(&from_leaves, q) && !keyed_in_part(&to_leaves, q) {
                    yielding.extend(q.iter().copied());
                } else {
                    q.iter().for_each(|t| *to.get_mut(t).unwrap() *= -1.0);
                }
            }
            let mut out = Vec::new();
            let written: Vec<u32> = if from_wd && to_wd {
                let mut w: Vec<u32> = from.keys().chain(to.keys()).copied().collect();
                w.sort_unstable();
                w.dedup();
                w
            } else {
                bound.to_vec()
            };
            for t in written {
                let (mut sum, mut cov) = (0.0, 0.0);
                let f = source(t);
                if let Some((v, c)) = f {
                    sum += if yielding.contains(&t) { -v } else { v } * c * (1.0 - w);
                    cov += c * (1.0 - w);
                }
                let d = to.get(&t).copied().or_else(|| {
                    if to_wd {
                        Some(defaults[t as usize])
                    } else {
                        (!targets[t as usize].rests_at_default()).then(|| beneath(t))
                    }
                });
                if let Some(v) = d {
                    sum += v * w;
                    cov += w;
                }
                if f.is_none() && d.is_none() {
                    continue;
                }
                if targets[t as usize].discrete() {
                    let v = match (f, d) {
                        (Some((v, _)), None) => v,
                        (None, Some(v)) => v,
                        (Some((a, _)), Some(b)) => if w >= 0.5 { b } else { a },
                        (None, None) => unreachable!(),
                    };
                    out.push((t, v, cov));
                    continue;
                }
                if cov > 0.0 {
                    out.push((t, sum / cov, cov));
                } else if let Some((v, _)) = f {
                    out.push((t, v, 0.0));
                }
            }
            (out, None)
        }
    }
}

/// What an additive layer adds: each target it adds to, in order, with the offset and its weight.
pub(crate) type Offsets = Vec<(u32, f32, f32)>;

/// A value for some targets, indexed by target.
#[derive(Default)]
pub(crate) struct Dense {
    values: Vec<f32>,
    has: Vec<bool>,
    /// The targets with a value, in the order they got one.
    keys: Vec<u32>,
}

impl Dense {
    /// Ready for `n` targets, none with a value, clearing only what the last use set.
    fn reset(&mut self, n: usize) {
        for &t in &self.keys {
            self.has[t as usize] = false;
        }
        self.keys.clear();
        self.values.resize(n, 0.0);
        self.has.resize(n, false);
    }

    fn get(&self, t: u32) -> Option<f32> {
        self.has[t as usize].then(|| self.values[t as usize])
    }

    fn insert(&mut self, t: u32, v: f32) {
        if !std::mem::replace(&mut self.has[t as usize], true) {
            self.keys.push(t);
        }
        self.values[t as usize] = v;
    }

    fn or_insert_with(&mut self, t: u32, v: impl FnOnce() -> f32) {
        if !self.has[t as usize] {
            self.insert(t, v());
        }
    }
}

/// A quaternion's four components, when all are present.
fn whole(q: [Option<f32>; 4]) -> Option<[f32; 4]> {
    Some([q[0]?, q[1]?, q[2]?, q[3]?])
}
