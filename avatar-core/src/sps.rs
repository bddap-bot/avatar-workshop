//! Plugs bending into sockets, as VRCFury's SPS draws them in VRChat. A socket and a plug's resolver are each a
//! renderer whose material properties, written by the avatar's animator, hold its record; a plug's own materials hold
//! its rest pose, the bake. Each frame a plug picks a chain of sockets near it, its own avatar's and others', and walks
//! a curve through them; the curve sampled along the plug's length is the table a vertex shader bends each vertex by.

use std::collections::BTreeSet;

use glam::{Mat3, Vec3, Vec4};

use crate::animator::material_default;
use crate::model::{Material, MaterialProperty};
use crate::physbones::Transform;
use crate::Avatar;

/// Samples of a plug's curve, evenly spaced from its base to its farthest bending vertex.
pub const SAMPLES: usize = 32;
const CHAIN: usize = 5;
/// The nearest sockets a plug considers, before its tag rules.
const CANDIDATES: usize = 10;
const STEPS: usize = 50;
/// Floats in the bake per vertex: position, normal, tangent and how much the vertex bends.
const VERTEX_FLOATS: usize = 10;
/// Floats in the bake per vertex of a blendshape: its position, normal and tangent deltas.
const SHAPE_FLOATS: usize = 9;
const MAX_SHAPES: usize = 16;

/// A socket in the world, as the plugs around it see it.
#[derive(Clone, Debug, PartialEq)]
pub struct Socket {
    /// The host's name for the avatar it belongs to; with `id`, names it as a guided path's next stop.
    pub player: u64,
    pub id: u32,
    /// The id of the socket a plug entering this one continues to, 0 for none.
    pub next: u32,
    pub position: Vec3,
    /// Out of the socket, toward a plug that would enter it.
    pub normal: Vec3,
    pub up: Vec3,
    /// A plug ends in it, its tip narrowing to nothing past it.
    pub hole: bool,
    /// Entered from either side.
    pub double_sided: bool,
    /// Its target sits a plug's radius above it.
    pub radius_offset: bool,
    /// The curve's control points into and out of it, in the world; zero for none.
    pub tangent_in: Vec3,
    pub tangent_out: Vec3,
    /// Tag hashes; zero is none.
    pub tags: [u32; 8],
}

/// A tag a plug's rule matches, and whether it applies to its own avatar's sockets and to others'.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rule {
    pub tag: u32,
    pub own: bool,
    pub others: bool,
}

/// Which sockets a plug may enter: one with a tag an applicable include names and none an applicable exclude names.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rules {
    pub include: [Rule; 4],
    pub exclude: [Rule; 4],
}

impl Rules {
    fn admits(&self, tags: &[u32; 8], own: bool) -> bool {
        let applies = |r: &Rule| r.tag != 0 && if own { r.own } else { r.others };
        let named = |rules: &[Rule; 4]| tags.iter().any(|t| rules.iter().any(|r| applies(r) && r.tag == *t));
        named(&self.include) && !named(&self.exclude)
    }
}

/// A plug where it is this frame, in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reach {
    pub position: Vec3,
    pub forward: Vec3,
    pub up: Vec3,
    pub length: f32,
    pub radius: f32,
    /// Its tip may run on past a hole it ends in.
    pub overrun: bool,
}

/// One socket of a plug's chain, as the curve enters it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Link {
    /// The socket's place among the plug's own avatar's sockets followed by the others'.
    pub socket: usize,
    /// Reached as the previous socket's next stop, past every rule.
    pub guided: bool,
    pub target: Vec3,
    /// Into the socket.
    pub forward: Vec3,
    pub up: Vec3,
    pub hole: bool,
    pub tangent_in: Vec3,
    pub tangent_out: Vec3,
}

/// A point of a plug's curve: where its axis passes, its frame there, and how much of its cross-section is left.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sample {
    pub position: Vec3,
    pub forward: Vec3,
    pub up: Vec3,
    pub radius: f32,
}

/// A plug's bend this frame: what its vertex shader bends its rest pose by. A plug with none is drawn untouched.
#[derive(Clone, Debug, PartialEq)]
pub struct Bend {
    /// How far the plug bends from its own pose, above 0 and at most 1.
    pub weight: f32,
    /// The bake's scale: rest positions times it are in world metres.
    pub scale: f32,
    /// The rest length of the farthest bending vertex in world metres, which the samples span; a vertex past it
    /// continues straight on.
    pub span: f32,
    /// In the world, the first at the plug's base.
    pub samples: [Sample; SAMPLES],
    /// Each blendshape in the bake: its weight now less its weight at the bake, as a fraction.
    pub shapes: Vec<f32>,
}

impl Bend {
    /// Where a point `rest` of the plug's frame lands, in world metres at rest and in the world bent, and the frame it
    /// is carried in there, its Z along the curve.
    pub fn place(&self, rest: Vec3) -> (Vec3, Mat3) {
        let along = rest.z.max(0.0);
        let u = (along / self.span).clamp(0.0, 1.0) * (SAMPLES - 1) as f32;
        let k = (u as usize).min(SAMPLES - 2);
        let f = u - k as f32;
        let (a, b) = (&self.samples[k], &self.samples[k + 1]);
        let forward = a.forward.lerp(b.forward, f).normalize();
        let up = a.up.lerp(b.up, f);
        let up = (up - forward * up.dot(forward)).normalize();
        let frame = Mat3::from_cols(up.cross(forward), up, forward);
        let axis = a.position.lerp(b.position, f) + forward * (along - self.span).max(0.0);
        (axis + frame * Vec3::new(rest.x, rest.y, 0.0) * (a.radius + (b.radius - a.radius) * f), frame)
    }
}

/// A plug's vertex as its bend leaves it, in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bent {
    /// How far the vertex goes from its own pose to this, above 0 and at most 1.
    pub weight: f32,
    pub position: Vec3,
    /// Unit, or zero where the bake holds none.
    pub normal: Vec3,
    pub tangent: Vec3,
}

/// A plug's static part: its renderer, the materials that bend it, and its rest pose as a shader reads it.
#[derive(Clone, Debug, PartialEq)]
pub struct Plug {
    /// In the model's renderer order.
    pub renderer: usize,
    /// The glTF materials whose vertex shader bends it.
    pub materials: Vec<u32>,
    pub vertices: usize,
    pub shapes: usize,
    /// Three per vertex, in vertex order: position and bend weight, normal, tangent; then three per vertex of each
    /// blendshape: its position, normal and tangent deltas. In glTF axes, positions in the plug's frame in metres at
    /// the bake.
    pub texels: Vec<[f32; 4]>,
    id: u32,
    /// The farthest a bending vertex lies along the plug, at the bake.
    reach: f32,
    at_bake: Vec<f32>,
    overrun: Prop,
    weights: Vec<Prop>,
}

impl Plug {
    /// Vertex `v` as `bend` leaves it, which `sps.gdshaderinc` computes on the GPU; none for one that does not bend.
    pub fn bent(&self, bend: &Bend, v: usize) -> Option<Bent> {
        let weight = bend.weight * self.texels[3 * v][3];
        if weight <= 0.0 {
            return None;
        }
        let [position, normal, tangent] = std::array::from_fn(|k| {
            let at = |shape: usize| Vec4::from(self.texels[3 * (shape * self.vertices + v) + k]).truncate();
            bend.shapes.iter().enumerate().fold(at(0), |sum, (s, change)| sum + at(s + 1) * change)
        });
        let (position, frame) = bend.place(position * bend.scale);
        Some(Bent { weight, position, normal: (frame * normal).normalize_or_zero(), tangent: (frame * tangent).normalize_or_zero() })
    }
}

/// A material property as the frame leaves it: the animator's value where it binds one, else the material's.
#[derive(Clone, Debug, PartialEq)]
struct Prop {
    bound: Option<usize>,
    authored: f32,
}

impl Prop {
    fn get(&self, values: &[(u32, String, f32)]) -> f32 {
        self.bound.and_then(|i| values.get(i)).map_or(self.authored, |v| v.2)
    }

    fn on(&self, values: &[(u32, String, f32)]) -> bool {
        self.get(values) > 0.5
    }
}

fn merged(low: f32, high: f32) -> u32 {
    (low.round() as u32 & 0xffff) | ((high.round() as u32) << 16)
}

struct Props<'a> {
    avatar: &'a Avatar,
    bound: &'a [(u32, String)],
    node: u32,
}

impl Props<'_> {
    fn get(&self, name: &str) -> Prop {
        Prop { bound: self.bound.iter().position(|(n, p)| *n == self.node && p == name), authored: material_default(self.avatar, self.node, name) }
    }
}

struct SocketSource {
    renderer: usize,
    node: usize,
    hole: Prop,
    double_sided: Prop,
    radius_offset: Prop,
    id: [Prop; 2],
    next: [Prop; 2],
    use_tangent: [Prop; 2],
    tangents: [[Prop; 3]; 2],
    tangent_scale: Prop,
    tags: Vec<[Prop; 2]>,
}

struct ResolverSource {
    renderer: usize,
    node: usize,
    id: [Prop; 2],
    length: Prop,
    radius: Prop,
    include: Vec<[Prop; 4]>,
    exclude: Vec<[Prop; 4]>,
}

/// Every socket and plug of one avatar, and its last frame.
#[derive(Default)]
pub struct Sps {
    sockets: Vec<SocketSource>,
    resolvers: Vec<ResolverSource>,
    plugs: Vec<Plug>,
    own: Vec<Socket>,
    frames: Vec<Option<Bend>>,
}

/// What a frame of the avatar leaves that its sockets and plugs read.
pub struct Scene<'a> {
    /// The avatar root in the world, unscaled.
    pub root: Transform,
    /// Every node in the avatar's root space.
    pub space: &'a [Transform],
    /// Whether each renderer draws.
    pub shown: &'a [bool],
    /// The animator's material values, in the order of the bindings [`Sps::new`] was given.
    pub materials: &'a [(u32, String, f32)],
}

fn declares(avatar: &Avatar, renderer: usize, name: &str) -> bool {
    let m = &avatar.model;
    m.renderers[renderer].materials.iter().filter_map(|i| m.materials.get(i.0 as usize)).any(|x| x.declared.contains_key(name))
}

impl Sps {
    /// Finds the model's sockets and plugs: a socket is a renderer whose material declares the socket record, a plug's
    /// resolver one that declares the plug's baked length, a plug a renderer drawn with materials holding a bake.
    /// `bound` lists the animator's material bindings in the order a frame's values come in.
    pub fn new(avatar: &Avatar, bound: &[(u32, String)]) -> Sps {
        let m = &avatar.model;
        let props = |r: usize| Props { avatar, bound, node: m.renderers[r].node.0 };
        let pair = |p: &Props, base: &str| [p.get(&format!("{base}Low")), p.get(&format!("{base}High"))];
        let sockets = (0..m.renderers.len())
            .filter(|&r| declares(avatar, r, "_SPS_SocketHole") && !declares(avatar, r, "_SPS_Bake"))
            .map(|r| {
                let p = props(r);
                let vector = |name: &str| ["x", "y", "z"].map(|c| p.get(&format!("{name}.{c}")));
                SocketSource {
                    renderer: r,
                    node: p.node as usize,
                    hole: p.get("_SPS_SocketHole"),
                    double_sided: p.get("_SPS_SocketDoubleSided"),
                    radius_offset: p.get("_SPS_SocketRadiusOffset"),
                    id: pair(&p, "_SPS_Id"),
                    next: pair(&p, "_SPS_GuidedTargetId"),
                    use_tangent: [p.get("_SPS_SocketUseTangentIn"), p.get("_SPS_SocketUseTangentOut")],
                    tangents: [vector("_SPS_SocketTangentIn"), vector("_SPS_SocketTangentOut")],
                    tangent_scale: p.get("_SPS_SocketScale"),
                    tags: (1..=8).map(|k| pair(&p, &format!("_SPS_SocketTag{k}"))).collect(),
                }
            })
            .collect();
        let resolvers = (0..m.renderers.len())
            .filter(|&r| declares(avatar, r, "_SPS_BakedLength") && !declares(avatar, r, "_SPS_Bake"))
            .map(|r| {
                let p = props(r);
                let rules = |kind: &str| {
                    (1..=4).map(|k| ["Low", "High", "Self", "Others"].map(|f| p.get(&format!("_SPS_Tag{kind}{k}{f}")))).collect()
                };
                ResolverSource {
                    renderer: r,
                    node: p.node as usize,
                    id: pair(&p, "_SPS_Id"),
                    length: p.get("_SPS_BakedLength"),
                    radius: p.get("_SPS_BakedRadius"),
                    include: rules("Include"),
                    exclude: rules("Exclude"),
                }
            })
            .collect();
        let mut plugs = vec![];
        for (r, renderer) in m.renderers.iter().enumerate() {
            let mut groups: Vec<(u32, u32, Vec<u32>)> = vec![];
            for slot in &renderer.materials {
                let Some(material) = m.materials.get(slot.0 as usize) else { continue };
                let Some(texture) = bake(material) else { continue };
                let float = |name: &str| match material.declared.get(name) {
                    Some(MaterialProperty::Float(v)) => *v,
                    Some(MaterialProperty::Int(v)) => *v as f32,
                    _ => 0.0,
                };
                let id = merged(float("_SPS_IdLow"), float("_SPS_IdHigh"));
                match groups.iter_mut().find(|g| g.0 == id) {
                    Some(g) if !g.2.contains(&slot.0) => g.2.push(slot.0),
                    Some(_) => {}
                    None => groups.push((id, texture, vec![slot.0])),
                }
            }
            for (id, texture, materials) in groups {
                let p = props(r);
                let count = p.get("_SPS_BlendshapeCount").authored.round().clamp(0.0, MAX_SHAPES as f32) as usize;
                let Some(vertices) = vertex_count(avatar, renderer.node.0 as usize) else { continue };
                let Some(bake) = texture_bytes(avatar, texture as usize) else { continue };
                let Some((texels, at_bake, reach)) = bake_texels(&bake, vertices, count) else { continue };
                plugs.push(Plug {
                    renderer: r,
                    materials,
                    vertices,
                    shapes: at_bake.len(),
                    texels,
                    id,
                    reach,
                    weights: (0..at_bake.len()).map(|i| p.get(&format!("_SPS_Blendshape{i}"))).collect(),
                    at_bake,
                    overrun: p.get("_SPS_Overrun"),
                });
            }
        }
        let frames = vec![None; plugs.len()];
        Sps { sockets, resolvers, plugs, own: vec![], frames }
    }

    pub fn plugs(&self) -> &[Plug] {
        &self.plugs
    }

    /// The socket and resolver renderers, which VRCFury draws only into the screen data its shaders pass between
    /// them: a runtime draws none of them.
    pub fn markers(&self) -> impl Iterator<Item = usize> + '_ {
        self.sockets.iter().map(|s| s.renderer).chain(self.resolvers.iter().map(|r| r.renderer))
    }

    /// Each plug's bend in the last frame, in [`Sps::plugs`] order.
    pub fn frames(&self) -> &[Option<Bend>] {
        &self.frames
    }

    /// The sockets that drew in the last frame, named by the host's `player` for this avatar: what the host gives the
    /// avatars around it.
    pub fn sockets(&self, player: u64) -> Vec<Socket> {
        self.own.iter().map(|s| Socket { player, ..s.clone() }).collect()
    }

    /// Reads this frame's sockets and bends each plug toward them and toward `others`, the sockets of the avatars
    /// around it.
    pub fn advance(&mut self, scene: &Scene, others: &[Socket]) {
        let values = scene.materials;
        let world = |node: usize| scene.root.mul(&scene.space[node]);
        self.own = self
            .sockets
            .iter()
            .filter(|s| scene.shown[s.renderer])
            .map(|s| {
                let w = world(s.node);
                let tangent = |k: usize| {
                    if !s.use_tangent[k].on(values) {
                        return Vec3::ZERO;
                    }
                    let [x, y, z] = s.tangents[k].each_ref().map(|p| p.get(values));
                    w.point(Vec3::new(-x, y, z) * s.tangent_scale.get(values))
                };
                Socket {
                    player: 0,
                    id: merged(s.id[0].get(values), s.id[1].get(values)),
                    next: merged(s.next[0].get(values), s.next[1].get(values)),
                    position: w.translation,
                    normal: axis(&w, Vec3::Z),
                    up: axis(&w, Vec3::Y),
                    hole: s.hole.on(values),
                    double_sided: s.double_sided.on(values),
                    radius_offset: s.radius_offset.on(values),
                    tangent_in: tangent(0),
                    tangent_out: tangent(1),
                    tags: std::array::from_fn(|k| merged(s.tags[k][0].get(values), s.tags[k][1].get(values))),
                }
            })
            .collect();
        for (plug, frame) in self.plugs.iter().zip(&mut self.frames) {
            let resolver = self.resolvers.iter().find(|r| scene.shown[r.renderer] && merged(r.id[0].get(values), r.id[1].get(values)) == plug.id);
            *frame = resolver.and_then(|r| {
                let w = world(r.node);
                let scale = (w.rotation * (w.scale * Vec3::Z)).length();
                let reach = Reach {
                    position: w.translation,
                    forward: axis(&w, Vec3::Z),
                    up: axis(&w, Vec3::Y),
                    length: r.length.get(values) * scale,
                    radius: r.radius.get(values) * scale,
                    overrun: plug.overrun.on(values),
                };
                let rule = |p: &[Prop; 4]| Rule { tag: merged(p[0].get(values), p[1].get(values)), own: p[2].on(values), others: p[3].on(values) };
                let rules = Rules { include: std::array::from_fn(|k| rule(&r.include[k])), exclude: std::array::from_fn(|k| rule(&r.exclude[k])) };
                let links = chain(&reach, &rules, &self.own, others);
                let mut bend = table(&reach, &links, plug.reach * scale)?;
                bend.scale = scale;
                bend.shapes = plug.weights.iter().zip(&plug.at_bake).map(|(now, then)| (now.get(values) - then) * 0.01).collect();
                Some(bend)
            });
        }
    }
}

/// The world direction of a local axis of `w`, Z where it has none.
fn axis(w: &Transform, local: Vec3) -> Vec3 {
    (w.rotation * (w.scale * local)).normalize_or(Vec3::Z)
}

/// `approximate` made perpendicular to `forward`.
fn perpendicular(forward: Vec3, approximate: Vec3) -> Vec3 {
    forward.cross(approximate.cross(forward)).normalize_or(Vec3::Z)
}

/// `value` from `[from, to]` onto `[0, 1]`, clamped.
fn ramp(value: f32, from: f32, to: f32) -> f32 {
    ((value - from) / (to - from)).clamp(0.0, 1.0)
}

fn vertex_count(avatar: &Avatar, node: usize) -> Option<usize> {
    let g = &avatar.gltf;
    let mesh = g.get("nodes")?.get(node)?.get("mesh")?.as_u64()? as usize;
    let accessor = g.get("meshes")?.get(mesh)?.get("primitives")?.get(0)?.get("attributes")?.get("POSITION")?.as_u64()? as usize;
    Some(g.get("accessors")?.get(accessor)?.get("count")?.as_u64()? as usize)
}

fn bake(material: &Material) -> Option<u32> {
    match material.declared.get("_SPS_Bake") {
        Some(MaterialProperty::Texture(t)) => t.texture.map(|t| t.0),
        _ => None,
    }
}

/// The glTF images [`Sps::new`] reads.
pub(crate) fn bake_images(avatar: &Avatar) -> BTreeSet<usize> {
    avatar.model.materials.iter().filter_map(bake).filter_map(|t| source(avatar, t as usize)).collect()
}

fn source(avatar: &Avatar, texture: usize) -> Option<usize> {
    Some(avatar.gltf.get("textures")?.get(texture)?.get("source")?.as_u64()? as usize)
}

/// A glTF texture's texels as 8-bit RGBA, rows bottom first as Unity numbers them.
fn texture_bytes(avatar: &Avatar, texture: usize) -> Option<Vec<[u8; 4]>> {
    let image = source(avatar, texture)?;
    let (width, height, buf) = avatar.png_rgba(image, png::BitDepth::Eight)?;
    let (width, height) = (width as usize, height as usize);
    let row = |y: usize| buf[(height - 1 - y) * width * 4..(height - y) * width * 4].chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]);
    Some((0..height).flat_map(row).collect())
}

/// The bake as a shader reads it, each blendshape's weight at the bake, and the farthest a bending vertex lies along
/// the plug. The bake holds one float per texel, its bytes little-endian: a version, then each vertex's position,
/// normal, tangent and bend weight in Unity's axes, then per blendshape its weight and each vertex's deltas.
fn bake_texels(bytes: &[[u8; 4]], vertices: usize, shapes: usize) -> Option<(Vec<[f32; 4]>, Vec<f32>, f32)> {
    let float = |i: usize| bytes.get(i).map(|b| f32::from_le_bytes(*b));
    let vector = |i: usize| Some(Vec3::new(-float(i)?, float(i + 1)?, float(i + 2)?));
    let mut texels = Vec::with_capacity(3 * vertices);
    let mut reach = 0.0f32;
    for v in 0..vertices {
        let at = 1 + VERTEX_FLOATS * v;
        let (p, n, t) = (vector(at)?, vector(at + 3)?, vector(at + 6)?);
        let active = if p.z < 0.0 { 0.0 } else { float(at + 9)? };
        if active > 0.0 {
            reach = reach.max(p.z);
        }
        texels.extend([p.extend(active), n.extend(0.0), t.extend(0.0)].map(|x| x.to_array()));
    }
    let mut at_bake = vec![];
    for s in 0..shapes {
        let start = 1 + VERTEX_FLOATS * vertices + s * (SHAPE_FLOATS * vertices + 1);
        let Some(weight) = float(start) else { break };
        let deltas: Option<Vec<[f32; 4]>> =
            (0..vertices).flat_map(|v| (0..3).map(move |k| start + 1 + SHAPE_FLOATS * v + 3 * k)).map(|i| vector(i).map(|d| d.extend(0.0).to_array())).collect();
        let Some(deltas) = deltas else { break };
        texels.extend(deltas);
        at_bake.push(weight);
    }
    Some((texels, at_bake, reach))
}

/// The chain a plug at `plug` enters: sockets of its own avatar (`own`) and of others, each next one the nearest
/// it could turn into from the last, or the last one's next stop, ending at a hole.
pub fn chain(plug: &Reach, rules: &Rules, own: &[Socket], others: &[Socket]) -> Vec<Link> {
    let all: Vec<(&Socket, bool)> = own.iter().map(|s| (s, true)).chain(others.iter().map(|s| (s, false))).collect();
    let mut near: Vec<usize> = (0..all.len()).collect();
    near.sort_by(|&a, &b| all[a].0.position.distance_squared(plug.position).total_cmp(&all[b].0.position.distance_squared(plug.position)));
    near.truncate(CANDIDATES);
    near.retain(|&i| rules.admits(&all[i].0.tags, all[i].1));
    let mut links: Vec<Link> = vec![];
    let (mut from, mut facing) = (plug.position, plug.forward);
    let mut last: Option<usize> = None;
    while links.len() < CHAIN {
        let previous = last.map(|i| all[i]);
        let next = previous.map_or(0, |(s, _)| s.next);
        let pick = if next > 0 {
            let (p, mine) = previous.expect("only a socket has a next stop");
            let Some(i) = all.iter().position(|(s, m)| *m == mine && (mine || s.player == p.player) && s.id == next) else { break };
            Some((i, enter(plug, all[i].0, from, facing, true, false).expect("a guided stop is always entered")))
        } else if previous.is_some_and(|(s, _)| s.hole) {
            None
        } else {
            near.iter()
                .filter(|i| !links.iter().any(|l| l.socket == **i))
                .filter_map(|&i| enter(plug, all[i].0, from, facing, false, links.is_empty()).map(|e| (i, e)))
                .min_by(|a, b| a.1.distance.total_cmp(&b.1.distance))
        };
        let Some((i, e)) = pick else { break };
        let s = all[i].0;
        let lift = if s.radius_offset { s.up * plug.radius } else { Vec3::ZERO };
        let offset = |t: Vec3| if t == Vec3::ZERO { t } else { t + lift };
        links.push(Link { socket: i, guided: next > 0, target: e.target, forward: -e.normal, up: e.up, hole: s.hole, tangent_in: offset(s.tangent_in), tangent_out: offset(s.tangent_out) });
        from = e.target;
        facing = -e.normal;
        last = Some(i);
    }
    links
}

struct Entry {
    target: Vec3,
    distance: f32,
    normal: Vec3,
    up: Vec3,
}

/// How a plug coming from `from` facing `facing` would enter `s`, if it can: within reach, without turning back, and
/// into its open side; a hole the plug's base is already within half its length of is entered from any side.
fn enter(plug: &Reach, s: &Socket, from: Vec3, facing: Vec3, guided: bool, first: bool) -> Option<Entry> {
    let target = if s.radius_offset { s.position + s.up * plug.radius } else { s.position };
    let offset = target - from;
    let toward = offset.normalize_or(Vec3::Z);
    let mut normal = s.normal.normalize_or(Vec3::Z);
    let up = perpendicular(-normal, s.up.normalize_or(Vec3::Z));
    if s.double_sided && normal.dot(toward) > 0.0 {
        normal = -normal;
    }
    let entry = Entry { target, distance: offset.length_squared(), normal, up };
    if guided {
        return Some(entry);
    }
    let entering = first && s.hole && s.position.distance_squared(from) <= (0.5 * plug.length).powi(2);
    // cos 108°: the plug would turn more than that to enter; cos 36°: it would, aimed straight at the socket.
    let turns = (-normal).dot(facing) < -0.309_017 || normal.dot(toward) > 0.809_017 || toward.dot(facing) <= 0.0;
    (!(turns && !entering) && entry.distance < (1.6 * plug.length).powi(2)).then_some(entry)
}

/// One cubic segment of the curve, measured in [`STEPS`] chords.
struct Segment {
    points: [Vec3; 4],
    /// The length walked at each step.
    lengths: [f32; STEPS + 1],
    /// The up carried along the curve at each step.
    ups: [Vec3; STEPS + 1],
    /// It starts at a hole, so the plug past it has narrowed to nothing.
    shrunk: bool,
}

impl Segment {
    fn at(&self, t: f32) -> Vec3 {
        let [p0, p1, p2, p3] = self.points;
        let u = 1.0 - t;
        p0 * (u * u * u) + p1 * (3.0 * u * u * t) + p2 * (3.0 * u * t * t) + p3 * (t * t * t)
    }

    fn direction(&self, t: f32) -> Vec3 {
        let [p0, p1, p2, p3] = self.points;
        let u = 1.0 - t;
        ((p1 - p0) * (3.0 * u * u) + (p2 - p1) * (6.0 * u * t) + (p3 - p2) * (3.0 * t * t)).normalize_or(Vec3::Z)
    }

    fn new(points: [Vec3; 4], up: Vec3, shrunk: bool) -> Segment {
        let mut s = Segment { points, lengths: [0.0; STEPS + 1], ups: [up; STEPS + 1], shrunk };
        let mut last = points[0];
        for k in 1..=STEPS {
            let t = k as f32 / STEPS as f32;
            let p = s.at(t);
            s.lengths[k] = s.lengths[k - 1] + (p - last).length();
            s.ups[k] = perpendicular(s.direction(t), s.ups[k - 1]);
            last = p;
        }
        s
    }

    fn total(&self) -> f32 {
        self.lengths[STEPS]
    }

    /// The point `d` along the segment, `d` within its length.
    fn sample(&self, d: f32) -> (Vec3, Vec3, Vec3) {
        if d <= 0.0 {
            let forward = self.direction(0.0);
            return (self.points[0], forward, perpendicular(forward, self.ups[0]));
        }
        let k = (1..=STEPS).find(|&k| d <= self.lengths[k]).unwrap_or(STEPS);
        let chord = self.lengths[k] - self.lengths[k - 1];
        let f = if chord > 0.0 { (d - self.lengths[k - 1]) / chord } else { 0.0 };
        let t = (k as f32 - 1.0 + f) / STEPS as f32;
        let forward = self.direction(t);
        (self.at(t), forward, perpendicular(forward, self.ups[k - 1].lerp(self.ups[k], f)))
    }
}

/// The curve a plug's axis follows through its chain, and how far it bends toward it.
struct Curve {
    segments: Vec<Segment>,
    /// Past the last socket: where the curve ends and its frame there.
    end: (Vec3, Vec3, Vec3),
    hole: bool,
    weight: f32,
    length: f32,
    overrun: bool,
}

fn curve(plug: &Reach, links: &[Link]) -> Curve {
    let l = plug.length;
    let forward = plug.forward.normalize_or(Vec3::Z);
    let mut up = perpendicular(forward, plug.up);
    let (mut from, mut facing, mut tangent_out, mut shrunk) = (plug.position, forward, Vec3::ZERO, false);
    let (mut walked, mut first) = (0.0, 0.0);
    let mut segments = vec![];
    let mut end = (from, forward, up);
    for (i, link) in links.iter().enumerate() {
        let span = link.target - from;
        let distance = span.length();
        let start = if facing == Vec3::ZERO { span.normalize_or(Vec3::Z) } else { facing };
        let finish = if link.forward == Vec3::ZERO { span.normalize_or(Vec3::Z) } else { link.forward };
        let left = (l - walked).max(0.0);
        // A socket still far off is reached for with a long straight handle, shortening as it nears.
        let apply = if link.guided { 1.0 } else { 1.0 - ramp(distance, left + 0.2 * l, left + 0.6 * l) };
        let handle = 0.5 * distance;
        let reach = 5.0 * l + (handle - 5.0 * l) * apply;
        let p1 = if tangent_out == Vec3::ZERO { from + start * reach } else { tangent_out };
        let p2 = if link.tangent_in == Vec3::ZERO { link.target - finish * handle } else { link.tangent_in };
        if i == 0 {
            first = apply;
        }
        let s = Segment::new([from, p1, p2, link.target], up, shrunk);
        walked += s.total();
        let forward = s.direction(1.0);
        up = perpendicular(forward, s.ups[STEPS]);
        end = (link.target, if link.tangent_out == Vec3::ZERO { forward } else { link.tangent_out.normalize_or(Vec3::Z) }, up);
        segments.push(s);
        (from, facing, tangent_out, shrunk) = (link.target, link.forward, link.tangent_out, link.hole);
    }
    Curve { segments, end, hole: links.last().is_some_and(|l| l.hole), weight: ramp(first, 0.0, 0.2), length: l, overrun: plug.overrun }
}

impl Curve {
    /// The plug's axis `d` from its base, its frame there and the share of its cross-section left.
    fn sample(&self, d: f32) -> Sample {
        let mut left = d.max(0.0);
        for s in &self.segments {
            if left <= s.total() {
                let (position, forward, up) = s.sample(left);
                return Sample { position, forward, up, radius: if s.shrunk { 0.0 } else { 1.0 } };
            }
            left -= s.total();
        }
        let (end, forward, up) = self.end;
        let mut radius = 1.0;
        if self.hole {
            left = left.min(0.1 * self.length);
            radius = ramp(left, 0.1 * self.length, 0.05 * self.length);
            if !self.overrun {
                left = 0.0;
            }
        }
        Sample { position: end + forward * left, forward, up, radius }
    }
}

/// A plug's bend through `links`, its curve sampled over `span`: none where it does not bend.
pub fn table(plug: &Reach, links: &[Link], span: f32) -> Option<Bend> {
    if links.is_empty() || span <= 0.0 {
        return None;
    }
    let c = curve(plug, links);
    (c.weight > 0.0).then(|| Bend { weight: c.weight, scale: 1.0, span, samples: std::array::from_fn(|k| c.sample(span * k as f32 / (SAMPLES - 1) as f32)), shapes: vec![] })
}
