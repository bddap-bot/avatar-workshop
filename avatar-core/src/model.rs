// Model records exist once per avatar, so variant size does not matter.
#![allow(clippy::large_enum_variant)]

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub type Vec2 = [f32; 2];
pub type Vec3 = [f32; 3];
pub type Vec4 = [f32; 4];
/// x, y, z, w
pub type Quat = [f32; 4];
/// Column-major, as glTF.
pub type Mat4 = [f32; 16];

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
pub struct NodeIndex(pub u32);

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
pub struct MaterialIndex(pub u32);

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
pub struct TextureIndex(pub u32);

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
pub struct ImageIndex(pub u32);

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
pub struct MeshIndex(pub u32);

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
pub struct CubemapIndex(pub u32);

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
pub struct ClipIndex(pub u32);

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
pub struct BehaviourIndex(pub u32);

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
pub struct ColliderIndex(pub u32);

/// Unique among the states of one controller.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
pub struct StateId(pub u32);

/// The `AW_avatar` extension on the glTF root.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schemars(title = "AW_avatar")]
pub struct AwAvatar {
    pub source: Source,
    pub humanoid: Humanoid,
    pub descriptor: Descriptor,
    pub renderers: Vec<Renderer>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub particle_systems: Vec<ParticleSystem>,
    /// One entry per glTF node, in node order.
    pub nodes: Vec<Node>,
    /// One entry per glTF material, in material order.
    pub materials: Vec<Material>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cubemaps: Vec<Cubemap>,
    /// The glTF images Unity holds sRGB-encoded, whose mip levels it builds in linear light. Every other image
    /// (a normal map, a linear import, any image of an export made before this list) has its levels built as
    /// stored.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub srgb_images: Vec<ImageIndex>,
    /// One entry per glTF image, in image order: how Unity builds its mip levels from its texture's import. Empty
    /// in an export made before this list, whose images each take box-filtered levels.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub image_mipmaps: Vec<ImageMipmaps>,
    /// One entry per glTF texture, in texture order: its import's anisotropic filtering level, Unity's `anisoLevel`
    /// (0 to 16). Each texture's filter mode is its glTF sampler's. Empty in an export made before this list.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub texture_aniso_levels: Vec<u8>,
    /// The project's Anisotropic Textures quality setting the avatar was exported under; absent, no texture is
    /// sampled anisotropically.
    #[serde(default, skip_serializing_if = "AnisotropicTextures::is_disabled")]
    pub anisotropic_textures: AnisotropicTextures,
    pub physbones: Vec<PhysBone>,
    pub colliders: Vec<Collider>,
    pub contacts: Contacts,
    pub constraints: Vec<Constraint>,
    pub parameters: Vec<Parameter>,
    pub menu: Menu,
    pub layers: BTreeMap<PlayableLayerType, PlayableLayer>,
    pub behaviours: Vec<Behaviour>,
    pub clips: Vec<Clip>,
    /// Empty for an avatar whose faces its controllers draw.
    #[serde(default, skip_serializing_if = "Faces::is_empty")]
    pub faces: Faces,
    pub unsupported: Vec<Unsupported>,
}

/// Whole faces, each a clip whose value at time zero a host mixes in by weight.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Faces {
    pub moods: BTreeMap<Mood, ClipIndex>,
    /// The avatar's own, which draw no mood.
    pub own: Vec<ClipIndex>,
}

impl Faces {
    fn is_empty(&self) -> bool {
        *self == Faces::default()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Mood {
    Happy,
    Angry,
    Sad,
    Relaxed,
    Surprised,
}

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
pub struct StateMachineId(pub u32);

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
pub struct PhysBoneIndex(pub u32);

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
pub struct ConstraintIndex(pub u32);

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
pub struct ContactSenderIndex(pub u32);

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
pub struct ContactReceiverIndex(pub u32);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Source {
    pub importer: String,
    pub importer_version: String,
    pub format: SourceFormat,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub licence: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum SourceFormat {
    Vrchat,
    Vrm0,
    Vrm1,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Humanoid {
    pub bones: BTreeMap<HumanBodyBone, HumanBone>,
    /// The source's rest pose as given.
    pub skeleton: Vec<SkeletonBone>,
    pub arm_stretch: f32,
    pub leg_stretch: f32,
    pub upper_arm_twist: f32,
    pub lower_arm_twist: f32,
    pub upper_leg_twist: f32,
    pub lower_leg_twist: f32,
    pub feet_spacing: f32,
    pub has_translation_do_f: bool,
    /// The body and IK goals with every muscle at rest, as Unity's humanoid stream holds them: in its humanoid
    /// space, like the humanoid curves. Absent on an avatar with no humanoid definition.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rest: Option<HumanRest>,
    /// How Unity's humanoid Avatar, built from this rest pose and these limits, turns the human stream into bone
    /// poses. Absent on an avatar Unity did not build, whose humanoid curves then pose no bone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub muscles: Option<HumanMuscles>,
}

/// Unity's humanoid Avatar as it poses bones, in node space.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HumanMuscles {
    /// The height of the T-pose's centre of mass: `RootT` is the body's centre of mass in these units.
    pub scale: f32,
    /// The body frame of Unity's T-pose skeleton: `RootQ` is the posed body frame relative to it.
    pub t_pose_body: Quat,
    /// The share of its own twist the upper arm, the forearm and each leg bone keep; the rest turns its child.
    pub arm_twist: f32,
    pub forearm_twist: f32,
    pub leg_twist: f32,
    pub bones: BTreeMap<HumanBodyBone, MuscleFrame>,
}

/// A bone's local rotation is `pre · r · post⁻¹`, `r` turning by each degree of freedom's angle times `sign`: twist
/// about x, then y and z.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MuscleFrame {
    pub pre: Quat,
    pub post: Quat,
    pub sign: Vec3,
    /// Degrees per degree of freedom at muscle −1 and 1.
    pub min: Vec3,
    pub max: Vec3,
    /// The bone's share of the body's mass.
    pub mass: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HumanRest {
    pub body: HumanTransform,
    pub left_foot: HumanTransform,
    pub right_foot: HumanTransform,
    pub left_hand: HumanTransform,
    pub right_hand: HumanTransform,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HumanTransform {
    pub position: Vec3,
    pub rotation: Quat,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HumanBone {
    pub node: NodeIndex,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<MuscleLimit>,
    /// The bone's local transform in the pose the VRChat client computes automatic descriptor colliders on, as Unity
    /// poses the avatar; absent where the exporter did not pose it (a VRM import), which the core then takes at rest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collider_pose: Option<HumanTransform>,
}

/// Degrees; absent on a bone that uses Unity's default limits.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MuscleLimit {
    pub min: Vec3,
    pub max: Vec3,
    pub center: Vec3,
    pub axis_length: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SkeletonBone {
    pub node: NodeIndex,
    pub position: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
pub enum HumanBodyBone {
    Hips,
    LeftUpperLeg,
    RightUpperLeg,
    LeftLowerLeg,
    RightLowerLeg,
    LeftFoot,
    RightFoot,
    Spine,
    Chest,
    UpperChest,
    Neck,
    Head,
    LeftShoulder,
    RightShoulder,
    LeftUpperArm,
    RightUpperArm,
    LeftLowerArm,
    RightLowerArm,
    LeftHand,
    RightHand,
    LeftToes,
    RightToes,
    LeftEye,
    RightEye,
    Jaw,
    LeftThumbProximal,
    LeftThumbIntermediate,
    LeftThumbDistal,
    LeftIndexProximal,
    LeftIndexIntermediate,
    LeftIndexDistal,
    LeftMiddleProximal,
    LeftMiddleIntermediate,
    LeftMiddleDistal,
    LeftRingProximal,
    LeftRingIntermediate,
    LeftRingDistal,
    LeftLittleProximal,
    LeftLittleIntermediate,
    LeftLittleDistal,
    RightThumbProximal,
    RightThumbIntermediate,
    RightThumbDistal,
    RightIndexProximal,
    RightIndexIntermediate,
    RightIndexDistal,
    RightMiddleProximal,
    RightMiddleIntermediate,
    RightMiddleDistal,
    RightRingProximal,
    RightRingIntermediate,
    RightRingDistal,
    RightLittleProximal,
    RightLittleIntermediate,
    RightLittleDistal,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Descriptor {
    /// In metres from the root, along its axes.
    pub view_position: Vec3,
    pub lip_sync: LipSync,
    pub eyes: Eyes,
    pub colliders: DescriptorColliders,
}

/// The descriptor's body colliders, on which VRChat places the avatar's standard contact senders, tagged by
/// part and, for the mirrored ones, by side. Each is a capsule on its bone at its offsets; a finger's runs from
/// its bone's parent to its bone and on to its height, ignoring its offsets.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DescriptorColliders {
    pub head: DescriptorCollider,
    pub torso: DescriptorCollider,
    pub hand_left: DescriptorCollider,
    pub hand_right: DescriptorCollider,
    pub foot_left: DescriptorCollider,
    pub foot_right: DescriptorCollider,
    pub finger_index_left: DescriptorCollider,
    pub finger_middle_left: DescriptorCollider,
    pub finger_ring_left: DescriptorCollider,
    pub finger_little_left: DescriptorCollider,
    pub finger_index_right: DescriptorCollider,
    pub finger_middle_right: DescriptorCollider,
    pub finger_ring_right: DescriptorCollider,
    pub finger_little_right: DescriptorCollider,
}

/// As the descriptor stores it: an automatic collider's values are the ones the SDK last computed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DescriptorCollider {
    pub state: DescriptorColliderState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bone: Option<NodeIndex>,
    pub radius: f32,
    pub height: f32,
    pub position: Vec3,
    pub rotation: Quat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum DescriptorColliderState {
    Automatic,
    Custom,
    Disabled,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "mode", rename_all = "camelCase", deny_unknown_fields)]
pub enum LipSync {
    Default {},
    #[serde(rename_all = "camelCase")]
    JawFlapBone {
        bone: NodeIndex,
        closed: Quat,
        open: Quat,
    },
    #[serde(rename_all = "camelCase")]
    JawFlapBlendShape {
        mesh: NodeIndex,
        blend_shape: String,
    },
    #[serde(rename_all = "camelCase")]
    VisemeBlendShape {
        mesh: NodeIndex,
        visemes: Visemes,
    },
    VisemeParameterOnly {},
    /// Blend shape weights at time zero of each viseme's pose clip, in VRChat's viseme order; none where no shape draws
    /// it. A host eases from one mouth to the next.
    Expressions { visemes: [Option<ClipIndex>; 15] },
}

/// Blendshape names, in VRChat's viseme order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Visemes {
    pub sil: String,
    #[serde(rename = "PP")]
    pub pp: String,
    #[serde(rename = "FF")]
    pub ff: String,
    #[serde(rename = "TH")]
    pub th: String,
    #[serde(rename = "DD")]
    pub dd: String,
    pub kk: String,
    #[serde(rename = "CH")]
    pub ch: String,
    #[serde(rename = "SS")]
    pub ss: String,
    pub nn: String,
    #[serde(rename = "RR")]
    pub rr: String,
    pub aa: String,
    #[serde(rename = "E")]
    pub e: String,
    pub ih: String,
    pub oh: String,
    pub ou: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Eyes {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<EyeLook>,
    pub eyelids: Eyelids,
    pub eye_movement: EyeMovement,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EyeMovement {
    pub confidence: f32,
    pub excitement: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EyeLook {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left_eye: Option<NodeIndex>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub right_eye: Option<NodeIndex>,
    pub straight: EyeRotations,
    pub up: EyeRotations,
    pub down: EyeRotations,
    pub left: EyeRotations,
    pub right: EyeRotations,
    /// Absent, an eye follows its target up to its turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gaze: Option<GazeRange>,
}

/// How far off straight ahead a target is, in degrees, when it turns an eye the whole way toward the eye's own side,
/// toward the nose, up and down; a nearer one turns it in proportion.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GazeRange {
    pub outward: f32,
    pub inward: f32,
    pub up: f32,
    pub down: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EyeRotations {
    pub linked: bool,
    pub left: Quat,
    pub right: Quat,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Eyelids {
    /// Blend shape weights at time zero of each pose clip.
    Expressions {
        blink: Option<ClipIndex>,
        up: Option<ClipIndex>,
        down: Option<ClipIndex>,
        left: Option<ClipIndex>,
        right: Option<ClipIndex>,
    },
    None {},
    #[serde(rename_all = "camelCase")]
    Bones {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        left_upper: Option<NodeIndex>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        right_upper: Option<NodeIndex>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        left_lower: Option<NodeIndex>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        right_lower: Option<NodeIndex>,
        default: EyelidRotations,
        closed: EyelidRotations,
        looking_up: EyelidRotations,
        looking_down: EyelidRotations,
    },
    #[serde(rename_all = "camelCase")]
    BlendShapes {
        mesh: NodeIndex,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        blink: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        looking_up: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        looking_down: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EyelidRotations {
    pub upper: EyeRotations,
    pub lower: EyeRotations,
}

/// The shader properties `model`'s clips set on each of its materials, component suffixes dropped: those bound on a
/// renderer that draws the material in a slot, a clip's swap included.
pub fn clipped_properties(model: &AwAvatar) -> Vec<BTreeSet<String>> {
    let mut by_node: BTreeMap<u32, BTreeSet<&str>> = BTreeMap::new();
    let mut drawn: BTreeSet<(u32, usize)> = BTreeSet::new();
    for r in &model.renderers {
        drawn.extend(r.materials.iter().map(|m| (r.node.0, m.0 as usize)));
    }
    for clip in &model.clips {
        for c in &clip.curves {
            if let Binding::MaterialProperty { node, property } = &c.binding {
                by_node.entry(node.0).or_default().insert(property.split('.').next().unwrap_or(property));
            }
        }
        for s in &clip.slot_curves {
            drawn.extend(s.keys.iter().map(|k| (s.renderer.0, k.material.0 as usize)));
        }
    }
    let mut out = vec![BTreeSet::new(); model.materials.len()];
    for (node, material) in drawn {
        if let (Some(names), Some(set)) = (by_node.get(&node), out.get_mut(material)) {
            set.extend(names.iter().map(|n| n.to_string()));
        }
    }
    out
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Renderer {
    pub node: NodeIndex,
    pub enabled: bool,
    /// The renderer's material slots, in slot order. A mesh shared by several renderers keeps
    /// its own primitive materials as the generic viewer's fallback. A particle system's renderer
    /// has Unity's slots: the particles' material, then the trails'.
    pub materials: Vec<MaterialIndex>,
}

/// A ParticleSystem and the ParticleSystemRenderer beside it on its node. The renderer's enabled
/// flag and materials are its entry in `renderers`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ParticleSystem {
    pub node: NodeIndex,
    /// Every serialized property of the ParticleSystem, every module included, by the names
    /// Unity serializes and animation curves bind them with.
    pub system: BTreeMap<String, Serialized>,
    /// The ParticleSystemRenderer's own serialized properties, those every Renderer has left out.
    /// Animation curves bind only its enabled flag, material properties and slots, through `renderers`.
    pub renderer: BTreeMap<String, Serialized>,
}

impl ParticleSystem {
    /// The number a curve binding `property` reads in the ParticleSystem.
    pub fn value(&self, property: &str) -> Option<f32> {
        serialized_value(&self.system, property)
    }
}

/// The number at a serialized property path, as a curve binding names it: a float, an integer, a
/// flag as 0 or 1, or one component of a vector or colour.
pub fn serialized_value(fields: &BTreeMap<String, Serialized>, property: &str) -> Option<f32> {
    SerializedPath::resolve(fields, property).map(|(_, v)| v)
}

/// Where a curve binding's serialized property path names a number in the properties it was resolved against.
#[derive(Clone, Debug)]
pub struct SerializedPath {
    keys: Vec<PathKey>,
    component: Option<usize>,
}

#[derive(Clone, Debug)]
enum PathKey {
    Field(String),
    Index(usize),
}

impl SerializedPath {
    /// The path `property` names in `fields` and the number there, as [`serialized_value`] reads it.
    pub fn resolve(fields: &BTreeMap<String, Serialized>, property: &str) -> Option<(SerializedPath, f32)> {
        let mut parts = property.split('.').peekable();
        let first = parts.next()?;
        let mut keys = vec![PathKey::Field(first.into())];
        let mut at = fields.get(first)?;
        let mut component = None;
        while let Some(part) = parts.next() {
            at = match at {
                Serialized::Struct(inner) => {
                    keys.push(PathKey::Field(part.into()));
                    inner.get(part)?
                }
                Serialized::Array(items) if part == "Array" => {
                    let index = parts.next()?.strip_prefix("data[")?.strip_suffix(']')?.parse::<usize>().ok()?;
                    keys.push(PathKey::Index(index));
                    items.get(index)?
                }
                Serialized::Vector2(_) | Serialized::Vector3(_) | Serialized::Color(_) if parts.peek().is_none() => {
                    component = Some(channel(part)?);
                    at
                }
                _ => return None,
            };
        }
        let value = match (at, component) {
            (Serialized::Vector2(v), Some(i)) => *v.get(i)?,
            (Serialized::Vector3(v), Some(i)) => *v.get(i)?,
            (Serialized::Color(v), Some(i)) => *v.get(i)?,
            (Serialized::Bool(b), None) => *b as u8 as f32,
            (Serialized::Int(i), None) => *i as f32,
            (Serialized::Float(f), None) => *f,
            _ => return None,
        };
        Some((SerializedPath { keys, component }, value))
    }

    /// Writes `value` at this path in `fields`, which hold the shape it was resolved against, as an animation curve
    /// sets it: a flag on when nonzero, an integer rounded.
    pub fn set(&self, fields: &mut BTreeMap<String, Serialized>, value: f32) {
        let mut at: Option<&mut Serialized> = None;
        for key in &self.keys {
            at = match (at, key) {
                (None, PathKey::Field(k)) => fields.get_mut(k),
                (Some(Serialized::Struct(inner)), PathKey::Field(k)) => inner.get_mut(k),
                (Some(Serialized::Array(items)), PathKey::Index(i)) => items.get_mut(*i),
                _ => None,
            };
        }
        match (at, self.component) {
            (Some(Serialized::Vector2(v)), Some(i)) => v[i] = value,
            (Some(Serialized::Vector3(v)), Some(i)) => v[i] = value,
            (Some(Serialized::Color(v)), Some(i)) => v[i] = value,
            (Some(Serialized::Bool(b)), None) => *b = value != 0.0,
            (Some(Serialized::Int(i)), None) => *i = value.round() as i64,
            (Some(Serialized::Float(f)), None) => *f = value,
            _ => unreachable!("a serialized path written over properties of another shape"),
        }
    }
}

fn channel(c: &str) -> Option<usize> {
    if c.len() != 1 {
        return None;
    }
    "rgbaxyzw".find(c).map(|i| i % 4)
}

/// A material property binding's property and the component it names.
pub fn material_channel(property: &str) -> (&str, Option<usize>) {
    match property.rsplit_once('.').and_then(|(base, c)| Some((base, channel(c)?))) {
        Some((base, c)) => (base, Some(c)),
        None => (property, None),
    }
}

/// A serialized Unity value as Unity's serialization holds it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Serialized {
    Bool(bool),
    /// Every integer and enum, as its number.
    Int(i64),
    Float(f32),
    Vector2(Vec2),
    Vector3(Vec3),
    Color(Vec4),
    String(String),
    Curve(AnimationCurve),
    Gradient(Gradient),
    /// A reference to a GameObject, a Transform or a component, by the node holding it.
    Node(NodeIndex),
    Mesh(MeshIndex),
    Texture(TextureIndex),
    /// An empty object reference.
    Null {},
    Struct(BTreeMap<String, Serialized>),
    Array(Vec<Serialized>),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Gradient {
    pub mode: GradientMode,
    pub color_keys: Vec<GradientColorKey>,
    pub alpha_keys: Vec<GradientAlphaKey>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum GradientMode {
    Blend,
    Fixed,
    PerceptualBlend,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GradientColorKey {
    pub time: f32,
    /// RGB as Unity holds it.
    pub color: Vec3,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GradientAlphaKey {
    pub time: f32,
    pub alpha: f32,
}

/// A cube texture as Unity holds it: each mip level six glTF images, its faces in Unity's order (+X, -X, +Y, -Y,
/// +Z, -Z), each its texels in `Cubemap.GetPixels` order with the first row last, as Unity's PNG encoder writes a
/// texture. The faces stay in Unity's axes: a glTF direction samples them with its X negated.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Cubemap {
    /// The base level first, each next one half as wide, down to the last Unity holds: one level, or every level
    /// to one texel. Each face is a 16-bit RGBA PNG of linear values, each sample the bits of an IEEE 754 half
    /// float. A convolved cube texture's levels are Unity's blurred ones, which no runtime derives.
    pub levels: Vec<[ImageIndex; 6]>,
    pub filter: Filter,
}

/// A texture import's mip settings, as Unity's `TextureImporter` holds them: the filter each level is built from the
/// one before with.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "filter", rename_all = "camelCase", deny_unknown_fields)]
pub enum ImageMipmaps {
    /// The base level alone.
    None {},
    Box(MipSettings),
    /// A Kaiser-windowed sinc.
    Kaiser(MipSettings),
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MipSettings {
    /// Unity's `borderMipmap`: each level's outermost rows and columns are box-averaged from the level before's
    /// alone.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub border: bool,
    /// Unity's `fadeout` with its `mipmapFadeDistanceStart` and `End`: level `l`'s colour fades to mid grey by
    /// `(l - start) / (end - start)`, clamped to 0..1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fade: Option<[u32; 2]>,
    /// Unity's `mipMapsPreserveCoverage` with its `alphaTestReferenceValue`: Unity scales each level's alpha to keep
    /// the share of texels past this reference. No runtime draws it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preserve_coverage: Option<f32>,
}

/// Unity's `QualitySettings.anisotropicFiltering`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum AnisotropicTextures {
    #[default]
    Disable,
    /// Each texture at its own `anisoLevel`.
    Enable,
    /// Each texture whose `anisoLevel` is 1 to 9 at 9, one above at its own up to 16; one at 0 at none.
    ForceEnable,
}

impl AnisotropicTextures {
    fn is_disabled(&self) -> bool {
        *self == Self::Disable
    }

    /// The anisotropy Unity samples a texture of import level `level` with: 1 for none.
    pub fn anisotropy(self, level: u8) -> u8 {
        match self {
            Self::Disable => 1,
            Self::Enable => level.clamp(1, 16),
            Self::ForceEnable if level == 0 => 1,
            Self::ForceEnable => level.clamp(9, 16),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Filter {
    Point,
    Bilinear,
    Trilinear,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Node {
    /// As the uploaded avatar holds it; the animator's default states apply at runtime.
    pub active: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Material {
    pub shader: ShaderFamily,
    /// The source shader's own name.
    pub shader_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    pub properties: BTreeMap<String, MaterialProperty>,
    /// Each property the shader declares, at the value the material resolves for it: the saved value, else
    /// what Unity supplies. A locked shader declares fewer than the material saved. An MToon 0.x material from a VRM file
    /// declares the MToon 1.0 properties that draw the same.
    pub declared: BTreeMap<String, MaterialProperty>,
    /// The declared properties a locked shader still reads from the material, and the `_ST` of each texture whose tiling
    /// and offset it reads. Its code holds every other as a constant: a clip moves the value and nothing drawn. Absent
    /// for a shader that is not locked, which reads all it declares.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub live: Option<BTreeSet<String>>,
    pub keywords: Vec<String>,
    /// The render state the shader pass resolves from its properties.
    pub render_queue: i32,
    pub cull: Cull,
    /// Absent where the pass blends nothing. A pass that blends destination alpha alone draws opaque.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blend: Option<Blend>,
    pub depth_write: bool,
    pub depth_test: CompareFunction,
}

impl Material {
    /// The property `name` as the material's shader reads it (`resolve`).
    pub fn property(&self, name: &str) -> Option<&MaterialProperty> {
        self.resolve(name).map(|(_, value)| value)
    }

    /// Whether the material's shader reads `name`, a property or a texture's `_ST`, from the material (`live`).
    pub fn reads(&self, name: &str) -> bool {
        self.live.as_ref().is_none_or(|live| live.contains(name))
    }

    /// The property `name` as the material's shader reads it, with the name it reads it under: declared under its own
    /// name, unless the shader holds that as a constant and reads another in its place; else declared under its name,
    /// `_` and a suffix where exactly one it reads is (a locked shader renames the properties it lets animation set);
    /// else saved (a locked shader bakes in the saved value of a property it no longer declares).
    pub fn resolve(&self, name: &str) -> Option<(&str, &MaterialProperty)> {
        let own = self.declared.get_key_value(name);
        let prefix = format!("{name}_");
        let mut renamed = self.declared.range(prefix.clone()..).take_while(|(key, _)| key.starts_with(&prefix)).filter(|(key, _)| self.reads(key));
        own.filter(|(key, _)| self.reads(key))
            .or_else(|| renamed.next().filter(|_| renamed.next().is_none()))
            .or(own)
            .or_else(|| self.properties.get_key_value(name))
            .map(|(key, value)| (key.as_str(), value))
    }

    /// Each property name `resolve` reads under another, with that name.
    pub fn renamed(&self) -> BTreeMap<String, String> {
        let mut out = BTreeMap::new();
        for key in self.declared.keys() {
            for (at, _) in key.match_indices('_').filter(|(at, _)| *at > 0) {
                let name = &key[..at];
                if let Some((read, _)) = self.resolve(name).filter(|(read, _)| *read != name) {
                    out.insert(name.to_string(), read.to_string());
                }
            }
        }
        out
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum ShaderFamily {
    Poiyomi,
    Liltoon,
    VrchatMobile,
    Mtoon,
    Standard,
    /// Unity's built-in particle shaders.
    Particles,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum MaterialProperty {
    Float(f32),
    Int(i32),
    Color(Vec4),
    Vector(Vec4),
    Texture(TextureProperty),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TextureProperty {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texture: Option<TextureIndex>,
    /// A cube texture in the property's place; a property holds a texture or a cubemap, never both.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cubemap: Option<CubemapIndex>,
    pub tiling: Vec2,
    pub offset: Vec2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Cull {
    Off,
    Front,
    Back,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Blend {
    pub src_color: BlendFactor,
    pub dst_color: BlendFactor,
    pub src_alpha: BlendFactor,
    pub dst_alpha: BlendFactor,
    pub color_op: BlendOp,
    pub alpha_op: BlendOp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum BlendFactor {
    Zero,
    One,
    DstColor,
    SrcColor,
    OneMinusDstColor,
    SrcAlpha,
    OneMinusSrcColor,
    DstAlpha,
    OneMinusDstAlpha,
    SrcAlphaSaturate,
    OneMinusSrcAlpha,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum BlendOp {
    Add,
    Subtract,
    ReverseSubtract,
    Min,
    Max,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum CompareFunction {
    Never,
    Less,
    Equal,
    LessEqual,
    Greater,
    NotEqual,
    GreaterEqual,
    Always,
}

/// Unity's `AnimationCurve`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AnimationCurve {
    pub keys: Vec<Keyframe>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Keyframe {
    pub time: f32,
    pub value: f32,
    /// An infinite tangent is Unity's stepped (constant) key.
    #[serde(with = "slope")]
    #[schemars(schema_with = "slope::schema")]
    pub in_tangent: f32,
    #[serde(with = "slope")]
    #[schemars(schema_with = "slope::schema")]
    pub out_tangent: f32,
    pub in_weight: f32,
    pub out_weight: f32,
    pub weighted_mode: WeightedMode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum WeightedMode {
    None,
    In,
    Out,
    Both,
}

/// A VRChat field with its optional curve over the chain.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Curved {
    pub value: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub curve: Option<AnimationCurve>,
}

/// Who may collide with, grab or pose a component.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Permission {
    pub allow_self: bool,
    pub allow_others: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PhysBone {
    /// The node the component sits on.
    pub node: NodeIndex,
    pub enabled: bool,
    pub version: PhysBoneVersion,
    pub root: NodeIndex,
    pub ignore_transforms: Vec<NodeIndex>,
    /// The chain stops at another PhysBone's root instead of simulating its bones too.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ignore_other_phys_bones: bool,
    pub endpoint_position: Vec3,
    pub multi_child_type: MultiChildType,
    pub integration_type: IntegrationType,
    pub pull: Curved,
    /// Called momentum under the advanced integration type.
    pub spring: Curved,
    pub stiffness: Curved,
    pub gravity: Curved,
    pub gravity_falloff: Curved,
    pub immobile_type: ImmobileType,
    pub immobile: Curved,
    pub limit: Limit,
    pub radius: Curved,
    pub max_stretch: Curved,
    pub stretch_motion: Curved,
    pub max_squish: Curved,
    pub colliders: Vec<ColliderIndex>,
    pub collision: Permission,
    pub grabbing: Permission,
    pub posing: Permission,
    pub grab_movement: f32,
    pub snap_to_hand: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parameter: Option<String>,
    pub is_animated: bool,
    pub reset_when_disabled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum PhysBoneVersion {
    #[serde(rename = "1.0")]
    V1_0,
    #[serde(rename = "1.1")]
    V1_1,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum MultiChildType {
    Ignore,
    First,
    Average,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum IntegrationType {
    Simplified,
    Advanced,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum ImmobileType {
    AllMotion,
    World,
    /// A node's motion, which VRChat has no type for: a VRM spring's center, in whose space the chain's bone ends
    /// keep their velocity.
    Node(NodeIndex),
}

/// Angles in degrees.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Limit {
    None {},
    #[serde(rename_all = "camelCase")]
    Angle {
        max_angle_x: Curved,
        rotation: LimitRotation,
    },
    #[serde(rename_all = "camelCase")]
    Hinge {
        max_angle_x: Curved,
        rotation: LimitRotation,
    },
    #[serde(rename_all = "camelCase")]
    Polar {
        max_angle_x: Curved,
        max_angle_z: Curved,
        rotation: LimitRotation,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LimitRotation {
    pub value: Vec3,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x_curve: Option<AnimationCurve>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y_curve: Option<AnimationCurve>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub z_curve: Option<AnimationCurve>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Collider {
    /// The component's object, whose activity decides whether the collider pushes.
    pub node: NodeIndex,
    /// The object the shape is placed on, when it is not the component's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root: Option<NodeIndex>,
    pub shape: ColliderShape,
    pub position: Vec3,
    pub rotation: Quat,
    pub bones_as_spheres: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum ColliderShape {
    #[serde(rename_all = "camelCase")]
    Sphere {
        radius: f32,
        inside_bounds: bool,
    },
    #[serde(rename_all = "camelCase")]
    Capsule {
        radius: f32,
        height: f32,
        inside_bounds: bool,
    },
    Plane {},
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Contacts {
    pub senders: Vec<ContactSender>,
    pub receivers: Vec<ContactReceiver>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum ContactShape {
    Sphere { radius: f32 },
    Capsule { radius: f32, height: f32 },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ContactSender {
    pub node: NodeIndex,
    pub enabled: bool,
    pub shape: ContactShape,
    pub position: Vec3,
    pub rotation: Quat,
    pub collision_tags: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ContactReceiver {
    pub node: NodeIndex,
    pub enabled: bool,
    pub shape: ContactShape,
    pub position: Vec3,
    pub rotation: Quat,
    pub collision_tags: Vec<String>,
    pub allow_self: bool,
    pub allow_others: bool,
    pub local_only: bool,
    pub receiver_type: ReceiverType,
    pub parameter: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum ReceiverType {
    Constant {},
    #[serde(rename_all = "camelCase")]
    OnEnter {
        min_velocity: f32,
    },
    Proximity {},
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Constraint {
    /// The node the component sits on.
    pub node: NodeIndex,
    pub enabled: bool,
    pub is_active: bool,
    /// The node the constraint moves.
    pub target: NodeIndex,
    pub weight: f32,
    pub sources: Vec<ConstraintSource>,
    pub solve_in_local_space: bool,
    pub freeze_to_world: bool,
    pub rebake_offsets_when_unfrozen: bool,
    pub kind: ConstraintKind,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConstraintSource {
    pub source: SourceTarget,
    pub weight: f32,
    /// Parent constraints only.
    pub position_offset: Vec3,
    /// Parent constraints only; Euler degrees.
    pub rotation_offset: Vec3,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum SourceTarget {
    Node(NodeIndex),
    World(Mat4),
}

/// At-rest and offset values with the axes the constraint affects.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Channel {
    pub at_rest: Vec3,
    pub offset: Vec3,
    pub affects: [bool; 3],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum ConstraintKind {
    Parent {
        position: Channel,
        rotation: Channel,
    },
    Position {
        position: Channel,
    },
    Rotation {
        rotation: Channel,
    },
    #[serde(rename_all = "camelCase")]
    Aim {
        rotation: Channel,
        aim_axis: Vec3,
        up_axis: Vec3,
        world_up: WorldUp,
    },
    #[serde(rename_all = "camelCase")]
    LookAt {
        rotation: Channel,
        roll: f32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        world_up_node: Option<NodeIndex>,
    },
    Scale {
        scale: Channel,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum WorldUp {
    SceneUp {},
    ObjectUp { node: NodeIndex },
    ObjectRotationUp { node: NodeIndex, vector: Vec3 },
    Vector { vector: Vec3 },
    None {},
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Parameter {
    pub name: String,
    pub default: ParameterValue,
    pub saved: bool,
    pub synced: bool,
}

/// The variant is the parameter's type.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum ParameterValue {
    Int(i32),
    Float(f32),
    Bool(bool),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Menu {
    pub controls: Vec<Control>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Control {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<TextureIndex>,
    pub kind: ControlKind,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum ControlKind {
    Button {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        parameter: Option<String>,
        value: f32,
    },
    Toggle {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        parameter: Option<String>,
        value: f32,
    },
    #[serde(rename_all = "camelCase")]
    SubMenu {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        parameter: Option<String>,
        value: f32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sub_menu: Option<Menu>,
    },
    /// Labels are up, right, down, left.
    #[serde(rename_all = "camelCase")]
    TwoAxisPuppet {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        parameter: Option<String>,
        value: f32,
        sub_parameters: [Option<String>; 2],
        labels: [Label; 4],
    },
    /// Sub-parameters and labels are up, right, down, left.
    #[serde(rename_all = "camelCase")]
    FourAxisPuppet {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        parameter: Option<String>,
        value: f32,
        sub_parameters: [Option<String>; 4],
        labels: [Label; 4],
    },
    #[serde(rename_all = "camelCase")]
    RadialPuppet {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        parameter: Option<String>,
        value: f32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sub_parameter: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Label {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<TextureIndex>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PlayableLayer {
    /// The controller VRChat runs for this layer: the avatar's own, or the SDK's default for a layer left
    /// at the default. Absent when none runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub controller: Option<Controller>,
    /// The mask the layer runs under: its own, or the one imposed on a default layer and on an FX layer
    /// without one, as Av3Emulator imposes it. Absent lets everything through.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mask: Option<AvatarMask>,
}

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "camelCase")]
pub enum PlayableLayerType {
    Base,
    Additive,
    Gesture,
    Action,
    #[serde(rename = "fx")]
    Fx,
    Sitting,
    TPose,
    IkPose,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Controller {
    pub name: String,
    pub parameters: Vec<AnimatorParameter>,
    pub layers: Vec<AnimatorLayer>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AnimatorParameter {
    pub name: String,
    pub default: AnimatorParameterValue,
}

/// The variant is the parameter's type.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum AnimatorParameterValue {
    Float(f32),
    Int(i32),
    Bool(bool),
    Trigger(bool),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AnimatorLayer {
    pub name: String,
    pub default_weight: f32,
    pub blending: LayerBlending,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mask: Option<AvatarMask>,
    pub ik_pass: bool,
    pub content: LayerContent,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum LayerContent {
    #[serde(rename_all = "camelCase")]
    StateMachine { state_machine: StateMachine },
    /// Runs the state machine of the layer at index `layer` with this layer's own motion and
    /// behaviours for each state it lists.
    #[serde(rename_all = "camelCase")]
    Synced {
        layer: u32,
        affects_timing: bool,
        states: Vec<SyncedState>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SyncedState {
    pub state: StateId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub motion: Option<Motion>,
    pub behaviours: Vec<BehaviourIndex>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum LayerBlending {
    Override,
    Additive,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AvatarMask {
    /// Humanoid body parts the mask lets through.
    #[serde(deserialize_with = "unique")]
    pub body_parts: BTreeSet<BodyPart>,
    /// Transforms the mask names, each let through or not.
    pub transforms: Vec<MaskTransform>,
}

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
pub enum BodyPart {
    Root,
    Body,
    Head,
    LeftLeg,
    RightLeg,
    LeftArm,
    RightArm,
    LeftFingers,
    RightFingers,
    LeftFootIK,
    RightFootIK,
    LeftHandIK,
    RightHandIK,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MaskTransform {
    pub node: NodeIndex,
    pub active: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StateMachine {
    pub id: StateMachineId,
    pub name: String,
    pub states: Vec<State>,
    pub state_machines: Vec<StateMachine>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_state: Option<StateId>,
    pub any_state_transitions: Vec<Transition>,
    pub entry_transitions: Vec<EntryTransition>,
    /// Transitions from this machine's exit node, which Unity keeps on its parent.
    pub state_machine_transitions: Vec<EntryTransition>,
    pub behaviours: Vec<BehaviourIndex>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct State {
    pub id: StateId,
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub tag: String,
    pub speed: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed_parameter: Option<String>,
    pub cycle_offset: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cycle_offset_parameter: Option<String>,
    pub mirror: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mirror_parameter: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time_parameter: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub motion: Option<Motion>,
    pub write_defaults: bool,
    pub ik_on_feet: bool,
    pub behaviours: Vec<BehaviourIndex>,
    pub transitions: Vec<Transition>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Destination {
    State { id: StateId },
    StateMachine { id: StateMachineId },
    Exit {},
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Transition {
    pub destination: Destination,
    pub conditions: Vec<Condition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_time: Option<f32>,
    pub duration: Duration,
    pub offset: f32,
    pub interruption_source: InterruptionSource,
    pub ordered_interruption: bool,
    pub can_transition_to_self: bool,
    pub mute: bool,
    pub solo: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EntryTransition {
    pub destination: Destination,
    pub conditions: Vec<Condition>,
    pub mute: bool,
    pub solo: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Duration {
    /// Seconds.
    Fixed(f32),
    /// A fraction of the source state's length.
    Normalized(f32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum InterruptionSource {
    None,
    Source,
    Destination,
    SourceThenDestination,
    DestinationThenSource,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Condition {
    pub mode: ConditionMode,
    pub parameter: String,
    pub threshold: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum ConditionMode {
    If,
    IfNot,
    Greater,
    Less,
    Equals,
    NotEqual,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Motion {
    Clip(ClipIndex),
    BlendTree(Box<BlendTree>),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BlendTree {
    pub name: String,
    pub algorithm: BlendAlgorithm,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum BlendAlgorithm {
    #[serde(rename_all = "camelCase")]
    Simple1D {
        blend_parameter: String,
        children: Vec<Child1D>,
    },
    #[serde(rename = "simpleDirectional2D", rename_all = "camelCase")]
    SimpleDirectional2D {
        blend_parameter: String,
        blend_parameter_y: String,
        children: Vec<Child2D>,
    },
    #[serde(rename = "freeformDirectional2D", rename_all = "camelCase")]
    FreeformDirectional2D {
        blend_parameter: String,
        blend_parameter_y: String,
        children: Vec<Child2D>,
    },
    #[serde(rename = "freeformCartesian2D", rename_all = "camelCase")]
    FreeformCartesian2D {
        blend_parameter: String,
        blend_parameter_y: String,
        children: Vec<Child2D>,
    },
    #[serde(rename_all = "camelCase")]
    Direct {
        normalized_blend_values: bool,
        children: Vec<ChildDirect>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Child1D {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub motion: Option<Motion>,
    pub threshold: f32,
    pub time_scale: f32,
    pub cycle_offset: f32,
    pub mirror: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Child2D {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub motion: Option<Motion>,
    pub position: Vec2,
    pub time_scale: f32,
    pub cycle_offset: f32,
    pub mirror: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChildDirect {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub motion: Option<Motion>,
    pub direct_blend_parameter: String,
    pub time_scale: f32,
    pub cycle_offset: f32,
    pub mirror: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Behaviour {
    #[serde(rename_all = "camelCase")]
    ParameterDriver {
        local_only: bool,
        parameters: Vec<DriverEntry>,
    },
    #[serde(rename_all = "camelCase")]
    TrackingControl {
        head: TrackingType,
        left_hand: TrackingType,
        right_hand: TrackingType,
        hip: TrackingType,
        left_foot: TrackingType,
        right_foot: TrackingType,
        left_fingers: TrackingType,
        right_fingers: TrackingType,
        eyes: TrackingType,
        mouth: TrackingType,
    },
    #[serde(rename_all = "camelCase")]
    LocomotionControl { disable_locomotion: bool },
    #[serde(rename_all = "camelCase")]
    PlayableLayerControl {
        layer: ControlledLayer,
        goal_weight: f32,
        blend_duration: f32,
    },
    #[serde(rename_all = "camelCase")]
    AnimatorLayerControl {
        playable: ControlledLayer,
        layer: u32,
        goal_weight: f32,
        blend_duration: f32,
    },
    #[serde(rename_all = "camelCase")]
    TemporaryPoseSpace {
        enter_pose_space: bool,
        fixed_delay: bool,
        delay_time: f32,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum DriverEntry {
    Set {
        name: String,
        value: f32,
    },
    Add {
        name: String,
        value: f32,
    },
    /// A bool destination uses `chance`; int and float destinations draw from `min..=max`.
    #[serde(rename_all = "camelCase")]
    Random {
        name: String,
        value_min: f32,
        value_max: f32,
        chance: f32,
    },
    #[serde(rename_all = "camelCase")]
    Copy {
        source: String,
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        convert_range: Option<ConvertRange>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConvertRange {
    pub source_min: f32,
    pub source_max: f32,
    pub dest_min: f32,
    pub dest_max: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum TrackingType {
    NoChange,
    Tracking,
    Animation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum ControlledLayer {
    Action,
    #[serde(rename = "fx")]
    Fx,
    Gesture,
    Additive,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Clip {
    pub name: String,
    /// Seconds; zero for a clip without curves, which Unity reports as a second long and counts as none in a blend's duration.
    pub length: f32,
    /// Frames per second of the clip's frame grid, Unity's clip sample rate.
    pub sample_rate: f32,
    /// Unity's `m_UseHighQualityCurve`. Off, Unity samples each curve no two of whose keys lie less than a frame
    /// apart, a transform property's components counted as one curve, on its frames and linearly between them, in
    /// place of the curve's own Hermite cubic.
    pub high_quality_curve: bool,
    #[serde(rename = "loop")]
    pub looping: bool,
    /// A fraction of the length, added to the time the clip is sampled at.
    pub cycle_offset: f32,
    /// The pose an additive layer measures this clip's change from, in place of its first frame.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub additive_reference_pose: Option<ReferencePose>,
    /// Present on a clip with humanoid curves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub humanoid: Option<HumanoidClip>,
    pub curves: Vec<Curve>,
    pub slot_curves: Vec<SlotCurve>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReferencePose {
    pub clip: ClipIndex,
    /// Seconds into `clip`.
    pub time: f32,
}

/// A humanoid clip's mirror and root-motion settings, as Unity's clip settings hold them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HumanoidClip {
    pub mirror: bool,
    /// Loop Pose: the end blends into the start.
    pub loop_pose: bool,
    pub rotation: RootRotation,
    pub height: RootHeight,
    pub xz: RootXz,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RootRotation {
    pub bake_into_pose: bool,
    pub based_upon: RotationBasis,
    pub offset_degrees: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum RotationBasis {
    Original,
    BodyOrientation,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RootHeight {
    pub bake_into_pose: bool,
    pub based_upon: HeightBasis,
    /// In the humanoid space's units, like `RootT`.
    pub offset: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum HeightBasis {
    Original,
    CenterOfMass,
    Feet,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RootXz {
    pub bake_into_pose: bool,
    pub based_upon: XzBasis,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum XzBasis {
    Original,
    CenterOfMass,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Curve {
    pub binding: Binding,
    pub curve: AnimationCurve,
}

/// A material swap: which material fills a renderer's slot over time.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SlotCurve {
    pub renderer: NodeIndex,
    pub slot: u32,
    pub keys: Vec<SlotKey>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SlotKey {
    pub time: f32,
    pub material: MaterialIndex,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Binding {
    NodeActive {
        node: NodeIndex,
    },
    RendererEnabled {
        node: NodeIndex,
    },
    BlendShape {
        node: NodeIndex,
        name: String,
    },
    /// `property` is the shader property, with `.r`/`.x`-style component suffixes as Unity binds them.
    MaterialProperty {
        node: NodeIndex,
        property: String,
    },
    Transform {
        node: NodeIndex,
        property: TransformProperty,
        component: Axis,
    },
    /// Unity's humanoid muscle or root curve name.
    Muscle {
        name: String,
    },
    AnimatorParameter {
        name: String,
    },
    PhysBone {
        index: PhysBoneIndex,
        field: String,
    },
    Constraint {
        index: ConstraintIndex,
        field: String,
    },
    ContactSender {
        index: ContactSenderIndex,
        field: String,
    },
    ContactReceiver {
        index: ContactReceiverIndex,
        field: String,
    },
    /// `property` is the serialized property path as Unity binds it, e.g. `EmissionModule.rateOverTime.scalar`.
    ParticleSystem {
        node: NodeIndex,
        property: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum TransformProperty {
    Translation,
    Rotation,
    EulerRotation,
    Scale,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Axis {
    X,
    Y,
    Z,
    W,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Unsupported {
    pub kind: String,
    pub count: u32,
}

fn unique<'de, D, T>(deserializer: D) -> Result<BTreeSet<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de> + Ord,
{
    let items = Vec::<T>::deserialize(deserializer)?;
    let count = items.len();
    let set = BTreeSet::from_iter(items);
    if set.len() != count {
        return Err(serde::de::Error::custom("duplicate entries in a set"));
    }
    Ok(set)
}

/// A tangent as a JSON number, or `"Infinity"`/`"-Infinity"`, which JSON numbers cannot carry.
mod slope {
    use schemars::{json_schema, Schema, SchemaGenerator};
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(value: &f32, serializer: S) -> Result<S::Ok, S::Error> {
        match *value {
            f32::INFINITY => serializer.serialize_str("Infinity"),
            f32::NEG_INFINITY => serializer.serialize_str("-Infinity"),
            finite => serializer.serialize_f32(finite),
        }
    }

    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Repr {
        Number(f32),
        Infinite(Infinite),
    }

    #[derive(Deserialize)]
    enum Infinite {
        #[serde(rename = "Infinity")]
        Positive,
        #[serde(rename = "-Infinity")]
        Negative,
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<f32, D::Error> {
        Ok(match Repr::deserialize(deserializer)? {
            Repr::Number(value) => value,
            Repr::Infinite(Infinite::Positive) => f32::INFINITY,
            Repr::Infinite(Infinite::Negative) => f32::NEG_INFINITY,
        })
    }

    pub fn schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({ "oneOf": [{ "type": "number" }, { "enum": ["Infinity", "-Infinity"] }] })
    }
}
