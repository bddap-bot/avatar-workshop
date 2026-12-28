//! Plugs bending into sockets, on synthetic plugs and sockets added to the synthetic fixture: which sockets a plug's
//! chain takes, a straight plug bending into a socket in front of it, and a plug left untouched with none in reach.
//! `fixtures/sps.glb` is the plug with a socket in front of it, for the Godot addon's test.

mod fixture;

use std::collections::BTreeMap;
use std::path::Path;

use avatar_core::evaluate::{Evaluator, Input};
use avatar_core::model::{CompareFunction, Cull, Material, MaterialIndex, MaterialProperty, Node, NodeIndex, Renderer, ShaderFamily, TextureIndex, TextureProperty};
use avatar_core::physbones::Transform;
use avatar_core::sps::{self, Bend, Reach, Rule, Rules, Sample, Socket};
use avatar_core::Avatar;
use glam::{Quat, Vec3};
use serde_json::json;

const LENGTH: f32 = 0.2;
const RADIUS: f32 = 0.02;
const RINGS: usize = 9;
const AROUND: usize = 8;
const SHARED: u32 = 1337;
const PLUG_ID: u32 = 0x0005_04d2;

/// Where the plug's base sits in the avatar's root space; it points along +Z.
const BASE: Vec3 = Vec3::new(0.0, 1.0, 0.0);

/// A socket the test places in the avatar, its normal (+Z) out of it.
struct Placed {
    position: Vec3,
    rotation: Quat,
    hole: bool,
    tags: [u32; 8],
    enabled: bool,
}

fn facing_back(position: Vec3) -> Placed {
    Placed { position, rotation: Quat::from_rotation_y(std::f32::consts::PI), hole: true, tags: shared(), enabled: true }
}

fn shared() -> [u32; 8] {
    [0, 0, 0, 0, 0, 0, 0, SHARED]
}

/// The plug's rest vertices in glTF axes, in its frame: rings of a cylinder along +Z.
fn rest() -> Vec<Vec3> {
    (0..RINGS)
        .flat_map(|r| {
            (0..AROUND).map(move |a| {
                let turn = a as f32 / AROUND as f32 * std::f32::consts::TAU;
                Vec3::new(RADIUS * turn.cos(), RADIUS * turn.sin(), LENGTH * r as f32 / (RINGS - 1) as f32)
            })
        })
        .collect()
}

/// The plug's one blendshape: its weight at the bake and now, and each vertex's position, normal and tangent deltas in
/// glTF axes.
const SHAPE_AT_BAKE: f32 = 25.0;
const SHAPE_NOW: f32 = 75.0;
const SHAPE_DELTAS: [Vec3; 3] = [Vec3::new(-0.002, 0.0, 0.01), Vec3::new(0.0, 0.1, 0.0), Vec3::new(0.3, 0.0, 0.0)];

/// The bake as VRCFury lays it out: one little-endian float per RGBA texel, Unity's axes, rows bottom first.
fn bake_png(width: u32) -> Vec<u8> {
    let mut floats = vec![0.0f32];
    for p in rest() {
        let radial = Vec3::new(p.x, p.y, 0.0).normalize();
        floats.extend([-p.x, p.y, p.z, -radial.x, radial.y, 0.0, 0.0, 0.0, 1.0, 1.0]);
    }
    floats.push(SHAPE_AT_BAKE);
    for _ in rest() {
        floats.extend(SHAPE_DELTAS.iter().flat_map(|d| [-d.x, d.y, d.z]));
    }
    let height = floats.len().div_ceil(width as usize) as u32;
    let mut texels = vec![[0u8; 4]; (width * height) as usize];
    for (i, f) in floats.iter().enumerate() {
        texels[i] = f.to_le_bytes();
    }
    let rows: Vec<u8> = (0..height as usize).rev().flat_map(|y| texels[y * width as usize..(y + 1) * width as usize].iter().flatten().copied().collect::<Vec<_>>()).collect();
    let mut out = vec![];
    let mut e = png::Encoder::new(&mut out, width, height);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    e.write_header().unwrap().write_image_data(&rows).unwrap();
    out
}

fn material(props: &[(&str, MaterialProperty)]) -> Material {
    let declared: BTreeMap<String, MaterialProperty> = props.iter().map(|(k, v)| (k.to_string(), v.clone())).collect();
    Material {
        shader: ShaderFamily::Unknown,
        shader_name: "Synthetic".into(),
        version: None,
        properties: declared.clone(),
        declared,
        live: None,
        keywords: vec![],
        render_queue: 2000,
        cull: Cull::Back,
        blend: None,
        depth_write: true,
        depth_test: CompareFunction::LessEqual,
    }
}

fn f(v: f32) -> MaterialProperty {
    MaterialProperty::Float(v)
}

fn split(name: &str, v: u32) -> [(String, MaterialProperty); 2] {
    [(format!("{name}Low"), f((v & 0xffff) as f32)), (format!("{name}High"), f((v >> 16) as f32))]
}

/// The synthetic fixture with a plug at [`BASE`] and `sockets` in its root space.
fn avatar(sockets: &[Placed]) -> Avatar {
    avatar_core::read(&file(sockets)).expect("the synthetic plug reads back")
}

fn file(sockets: &[Placed]) -> Vec<u8> {
    let mut a = fixture::avatar();
    let mut bin = a.bin.to_vec();
    let g = &mut a.gltf;
    let top = g["scenes"][0]["nodes"][0].as_u64().unwrap() as usize;
    let count = |g: &serde_json::Map<String, serde_json::Value>, k: &str| g.get(k).and_then(|v| v.as_array()).map_or(0, |v| v.len());
    let push_bin = |bin: &mut Vec<u8>, g: &mut serde_json::Map<String, serde_json::Value>, bytes: &[u8]| {
        while bin.len() % 4 != 0 {
            bin.push(0);
        }
        let view = json!({ "buffer": 0, "byteOffset": bin.len(), "byteLength": bytes.len() });
        bin.extend_from_slice(bytes);
        g["buffers"][0]["byteLength"] = json!(bin.len());
        g.entry("bufferViews").or_insert(json!([])).as_array_mut().unwrap().push(view);
        count(g, "bufferViews") - 1
    };
    let image_view = push_bin(&mut bin, g, &bake_png(64));
    let floats = |v: &[f32]| v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>();
    let positions = push_bin(&mut bin, g, &floats(&rest().iter().flat_map(|p| p.to_array()).collect::<Vec<_>>()));
    let normals = push_bin(&mut bin, g, &floats(&rest().iter().flat_map(|p| Vec3::new(p.x, p.y, 0.0).normalize().to_array()).collect::<Vec<_>>()));
    let tangents = push_bin(&mut bin, g, &floats(&rest().iter().flat_map(|_| [0.0, 0.0, 1.0, 1.0]).collect::<Vec<_>>()));
    let uvs = push_bin(&mut bin, g, &floats(&(0..RINGS).flat_map(|r| (0..AROUND).flat_map(move |k| [k as f32 / AROUND as f32, r as f32 / (RINGS - 1) as f32])).collect::<Vec<_>>()));
    let quads = (0..RINGS - 1).flat_map(|r| (0..AROUND).flat_map(move |k| {
        let at = |r: usize, k: usize| (r * AROUND + k % AROUND) as u16;
        [at(r, k), at(r, k + 1), at(r + 1, k + 1), at(r, k), at(r + 1, k + 1), at(r + 1, k)]
    }));
    let indices: Vec<u16> = quads.collect();
    let index_view = push_bin(&mut bin, g, &indices.iter().flat_map(|i| i.to_le_bytes()).collect::<Vec<u8>>());
    let marker = push_bin(&mut bin, g, &floats(&[-0.005, 0.0, 0.0, 0.005, 0.0, 0.0, 0.0, 0.005, 0.0]));
    while bin.len() % 4 != 0 {
        bin.push(0);
    }
    g["buffers"][0]["byteLength"] = json!(bin.len());
    a.bin = bin.into();
    let image = count(g, "images");
    g.entry("images").or_insert(json!([])).as_array_mut().unwrap().push(json!({ "bufferView": image_view, "mimeType": "image/png" }));
    let texture = count(g, "textures");
    g.entry("textures").or_insert(json!([])).as_array_mut().unwrap().push(json!({ "source": image }));
    let accessor = count(g, "accessors");
    let vertices = RINGS * AROUND;
    g["accessors"].as_array_mut().unwrap().extend([
        json!({ "bufferView": positions, "componentType": 5126, "count": vertices, "type": "VEC3", "min": [-RADIUS, -RADIUS, 0.0], "max": [RADIUS, RADIUS, LENGTH] }),
        json!({ "bufferView": normals, "componentType": 5126, "count": vertices, "type": "VEC3" }),
        json!({ "bufferView": tangents, "componentType": 5126, "count": vertices, "type": "VEC4" }),
        json!({ "bufferView": index_view, "componentType": 5123, "count": indices.len(), "type": "SCALAR" }),
        json!({ "bufferView": marker, "componentType": 5126, "count": 3, "type": "VEC3", "min": [-0.005, 0.0, 0.0], "max": [0.005, 0.005, 0.0] }),
        json!({ "bufferView": uvs, "componentType": 5126, "count": vertices, "type": "VEC2" }),
    ]);
    let materials = count(g, "materials");
    assert_eq!(materials, a.model.materials.len());
    let (plug_material, resolver_material) = (materials, materials + 1);
    for i in 0..2 {
        g["materials"].as_array_mut().unwrap().push(json!({ "name": format!("Sps{i}") }));
    }
    let mesh = count(g, "meshes");
    let drawn = |material: usize| json!({ "primitives": [{ "attributes": { "POSITION": accessor + 4 }, "material": material }] });
    g["meshes"].as_array_mut().unwrap().push(json!({ "primitives": [{ "attributes": { "POSITION": accessor, "NORMAL": accessor + 1, "TANGENT": accessor + 2, "TEXCOORD_0": accessor + 5 }, "indices": accessor + 3, "material": plug_material }] }));
    g["meshes"].as_array_mut().unwrap().push(drawn(resolver_material));
    for i in 0..sockets.len() {
        g["meshes"].as_array_mut().unwrap().push(drawn(materials + 2 + i));
    }
    let first = count(g, "nodes");
    let (resolver, plug) = (first, first + 1);
    let nodes = g["nodes"].as_array_mut().unwrap();
    nodes.push(json!({ "name": "Resolver", "translation": BASE.to_array(), "children": [plug], "mesh": mesh + 1 }));
    nodes.push(json!({ "name": "Plug", "mesh": mesh }));
    for (i, s) in sockets.iter().enumerate() {
        nodes.push(json!({ "name": format!("Socket{i}"), "translation": s.position.to_array(), "rotation": s.rotation.to_array(), "mesh": mesh + 2 + i }));
    }
    let children = g["nodes"][top].as_object_mut().unwrap().entry("children").or_insert(json!([]));
    children.as_array_mut().unwrap().push(json!(resolver));
    for i in 0..sockets.len() {
        children.as_array_mut().unwrap().push(json!(first + 2 + i));
    }
    let m = &mut a.model;
    let id: Vec<(String, MaterialProperty)> = split("_SPS_Id", PLUG_ID).into();
    let mut plug_props: Vec<(String, MaterialProperty)> = id.clone();
    plug_props.push(("_SPS_Bake".into(), MaterialProperty::Texture(TextureProperty { texture: Some(TextureIndex(texture as u32)), cubemap: None, tiling: [1.0, 1.0], offset: [0.0, 0.0] })));
    plug_props.push(("_SPS_Overrun".into(), f(1.0)));
    plug_props.push(("_SPS_BlendshapeCount".into(), f(1.0)));
    plug_props.push(("_SPS_Blendshape0".into(), f(SHAPE_NOW)));
    let mut resolver_props = id;
    resolver_props.extend([("_SPS_BakedLength".to_string(), f(LENGTH)), ("_SPS_BakedRadius".into(), f(RADIUS))]);
    resolver_props.extend(split("_SPS_TagInclude4", SHARED));
    resolver_props.extend([("_SPS_TagInclude4Self".to_string(), f(1.0)), ("_SPS_TagInclude4Others".into(), f(1.0))]);
    let props = |v: &[(String, MaterialProperty)]| material(&v.iter().map(|(k, x)| (k.as_str(), x.clone())).collect::<Vec<_>>());
    m.materials.push(props(&plug_props));
    m.materials.push(props(&resolver_props));
    m.nodes.push(Node { active: true });
    m.nodes.push(Node { active: true });
    m.renderers.push(Renderer { node: NodeIndex(resolver as u32), enabled: true, materials: vec![MaterialIndex(resolver_material as u32)] });
    m.renderers.push(Renderer { node: NodeIndex(plug as u32), enabled: true, materials: vec![MaterialIndex(plug_material as u32)] });
    for (i, s) in sockets.iter().enumerate() {
        let mut p: Vec<(String, MaterialProperty)> = vec![("_SPS_SocketHole".into(), f(s.hole as u8 as f32))];
        for (k, t) in s.tags.iter().enumerate() {
            p.extend(split(&format!("_SPS_SocketTag{}", k + 1), *t));
        }
        let index = m.materials.len();
        m.materials.push(props(&p));
        a.gltf["materials"].as_array_mut().unwrap().push(json!({ "name": format!("Socket{i}") }));
        m.nodes.push(Node { active: true });
        m.renderers.push(Renderer { node: NodeIndex((first + 2 + i) as u32), enabled: s.enabled, materials: vec![MaterialIndex(index as u32)] });
    }
    avatar_core::write(&a).expect("the synthetic plug writes")
}

/// The socket `fixtures/sps.glb` holds in front of its plug.
fn ahead() -> Placed {
    facing_back(BASE + Vec3::new(0.03, 0.02, 0.12))
}

/// `AW_BLESS=1 cargo test` rewrites the fixture instead of comparing.
#[test]
fn the_fixture_is_generated() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/sps.glb");
    let generated = file(&[ahead()]);
    if std::env::var_os("AW_BLESS").is_some() {
        std::fs::write(&path, &generated).unwrap();
        return;
    }
    assert!(std::fs::read(&path).unwrap_or_default() == generated, "fixtures/sps.glb differs from the generated one; regenerate with `AW_BLESS=1 cargo test --test sps`");
}

fn frame(avatar: &Avatar, others: &[Socket]) -> Option<Bend> {
    let mut e = Evaluator::new(avatar).unwrap();
    e.evaluate(&Input { dt: 1.0 / 60.0, root: Transform::IDENTITY, poses: &[], held: &[], senders: &[], hands: &[], sockets: others });
    assert_eq!(e.plugs().len(), 1, "one plug");
    e.output().plugs[0].clone()
}

/// The bent axis point nearest `to`, scanning the plug's length in tenth-millimetre steps.
fn nearest_on_axis(b: &Bend, to: Vec3) -> (f32, f32) {
    (0..=(LENGTH * 10000.0) as usize).map(|i| i as f32 / 10000.0).map(|d| (d, b.place(Vec3::new(0.0, 0.0, d)).0.distance(to))).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap()
}

#[test]
fn a_plug_reads_its_bake_exactly() {
    let a = avatar(&[ahead()]);
    let e = Evaluator::new(&a).unwrap();
    let p = &e.plugs()[0];
    let n = RINGS * AROUND;
    let r = a.model.renderers.len();
    assert_eq!((p.renderer, e.markers().collect::<Vec<_>>()), (r - 2, vec![r - 1, r - 3]), "the plug, then its socket's and resolver's markers, which no runtime draws");
    assert!(e.shown(p.renderer) && e.markers().all(|r| !e.shown(r)));
    assert_eq!((p.vertices, p.shapes, p.texels.len()), (n, 1, 6 * n));
    for (v, r) in rest().iter().enumerate() {
        let radial = Vec3::new(r.x, r.y, 0.0).normalize();
        assert_eq!(p.texels[3 * v..3 * v + 3], [[r.x, r.y, r.z, 1.0], [radial.x, radial.y, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]], "vertex {v}");
        assert_eq!(p.texels[3 * n + 3 * v..3 * n + 3 * v + 3], SHAPE_DELTAS.map(|d| d.extend(0.0).to_array()), "vertex {v}'s blendshape deltas");
    }
}

#[test]
fn a_straight_plug_bends_into_a_socket_in_front_of_it() {
    let socket = ahead().position;
    let f = frame(&avatar(&[ahead()]), &[]).expect("the plug bends");
    assert_eq!(f.weight, 1.0, "a socket well within reach bends the plug fully");
    assert_eq!(f.shapes, [(SHAPE_NOW - SHAPE_AT_BAKE) / 100.0], "its blendshape moved from its weight at the bake");
    assert!((f.span - LENGTH).abs() < 1e-6, "span {}", f.span);
    let (along, miss) = nearest_on_axis(&f, socket);
    assert!(miss < 5e-4, "the bent axis passes {miss} m from the socket");
    let straight = socket.distance(BASE);
    assert!(along > straight && along < straight * 1.2, "the axis reaches the socket {along} m along the plug, {straight} m in a straight line");
    for (v, r) in rest().iter().enumerate() {
        let bent = f.place(*r).0;
        if r.z == 0.0 {
            assert!(bent.distance(BASE + *r) < 1e-5, "vertex {v} at the base stays at its rest place");
        }
        if r.z > along + 0.1 * LENGTH + f.span / (sps::SAMPLES - 1) as f32 {
            let axis = f.place(Vec3::new(0.0, 0.0, r.z)).0;
            assert!(bent.distance(axis) < 1e-6, "vertex {v} more than a tenth of the plug past the hole narrows to its axis");
        }
        if r.z < along - 0.02 {
            let axis = f.place(Vec3::new(0.0, 0.0, r.z)).0;
            assert!((bent.distance(axis) - RADIUS).abs() < 1e-4, "vertex {v} before the socket keeps the plug's radius");
        }
    }
    let into = (f.place(Vec3::new(0.0, 0.0, along + 0.002)).0 - f.place(Vec3::new(0.0, 0.0, along - 0.002)).0).normalize();
    assert!(into.dot(Vec3::Z) > 0.999, "the plug enters along the socket's axis, {into}");
}

#[test]
fn a_plug_with_no_socket_in_reach_is_untouched() {
    let far = facing_back(BASE + Vec3::new(0.0, 0.0, 1.7 * LENGTH));
    let behind = Placed { rotation: Quat::IDENTITY, hole: false, ..facing_back(BASE - Vec3::new(0.0, 0.0, 0.12)) };
    let turned_away = Placed { rotation: Quat::IDENTITY, ..facing_back(BASE + Vec3::new(0.0, 0.0, 0.15)) };
    let hidden = Placed { enabled: false, ..facing_back(BASE + Vec3::new(0.0, 0.0, 0.1)) };
    let untagged = Placed { tags: [0; 8], ..facing_back(BASE + Vec3::new(0.0, 0.0, 0.1)) };
    for (what, s) in [("none", None), ("too far", Some(far)), ("behind", Some(behind)), ("turned away", Some(turned_away)), ("hidden", Some(hidden)), ("untagged", Some(untagged))] {
        assert_eq!(frame(&avatar(&s.into_iter().collect::<Vec<_>>()), &[]), None, "{what}: the plug is drawn untouched");
    }
    let f = frame(&avatar(&[facing_back(BASE + Vec3::new(0.0, 0.0, 1.58 * LENGTH))]), &[]).expect("a socket just in reach bends the plug");
    assert!(f.weight > 0.0 && f.weight < 1.0, "between 1.6 and 1.52 lengths away the plug fades in: {}", f.weight);
}

#[test]
fn a_plug_bends_into_another_avatars_socket() {
    let socket = avatar(&[facing_back(BASE + Vec3::new(0.0, 0.0, 0.1))]);
    let mut other = Evaluator::new(&socket).unwrap();
    let away = Transform { translation: Vec3::new(0.0, 0.0, 0.05), ..Transform::IDENTITY };
    other.evaluate(&Input { dt: 1.0 / 60.0, root: away, poses: &[], held: &[], senders: &[], hands: &[], sockets: &[] });
    let theirs = other.sockets(7);
    assert_eq!(theirs.len(), 1);
    assert!(theirs[0].position.distance(BASE + Vec3::new(0.0, 0.0, 0.15)) < 1e-6 && theirs[0].player == 7);
    let f = frame(&avatar(&[]), &theirs).expect("the plug bends");
    assert_eq!(f.weight, 1.0);
    assert!(nearest_on_axis(&f, theirs[0].position).1 < 5e-4, "the plug reaches the other avatar's socket");
}

fn socket(position: Vec3, normal: Vec3) -> Socket {
    Socket { player: 0, id: 0, next: 0, position, normal, up: Vec3::Y, hole: false, double_sided: false, radius_offset: false, tangent_in: Vec3::ZERO, tangent_out: Vec3::ZERO, tags: shared() }
}

fn plug() -> Reach {
    Reach { position: Vec3::ZERO, forward: Vec3::Z, up: Vec3::Y, length: LENGTH, radius: RADIUS, overrun: true }
}

fn rules() -> Rules {
    let mut r = Rules::default();
    r.include[3] = Rule { tag: SHARED, own: true, others: true };
    r
}

fn picked(own: &[Socket], others: &[Socket], rules: &Rules) -> Vec<usize> {
    sps::chain(&plug(), rules, own, others).iter().map(|l| l.socket).collect()
}

#[test]
fn a_chain_takes_the_nearest_socket_it_can_enter_and_ends_at_a_hole() {
    let back = -Vec3::Z;
    let ring = |z: f32| socket(Vec3::new(0.0, 0.0, z), back);
    let hole = |z: f32| Socket { hole: true, ..ring(z) };
    assert_eq!(picked(&[ring(0.2), ring(0.1)], &[], &rules()), [1, 0], "nearest first, then on through the ring");
    assert_eq!(picked(&[hole(0.1), ring(0.2)], &[], &rules()), [0], "a hole ends the chain");
    assert_eq!(picked(&[ring(0.4)], &[], &rules()), Vec::<usize>::new(), "past 1.6 lengths is out of reach");
    let side = socket(Vec3::new(0.0, 0.0, 0.05), Vec3::X);
    let beyond = socket(Vec3::new(-0.05, 0.0, 0.1), Vec3::X);
    assert_eq!(picked(&[socket(Vec3::new(0.0, 0.0, 0.06), Vec3::Z), side, beyond], &[], &rules()), [1, 2], "one facing away is passed over; one turned 90 degrees is entered, and the chain turns on from it");
    let double = Socket { double_sided: true, ..socket(Vec3::new(0.0, 0.0, 0.1), Vec3::Z) };
    let links = sps::chain(&plug(), &rules(), &[double], &[]);
    assert_eq!(links.len(), 1, "a double-sided ring is entered from behind");
    assert!(links[0].forward.dot(Vec3::Z) > 0.999, "and the plug goes through it the way it came");
    let near_hole = Socket { hole: true, ..socket(Vec3::new(0.0, 0.0, -0.05), Vec3::Z) };
    assert_eq!(picked(&[near_hole.clone()], &[], &rules()), [0], "a hole within half a length of the base is entered from any side");
    assert_eq!(picked(&[], &[near_hole], &rules()), [0], "another avatar's too");
    let crowd: Vec<Socket> = (0..10).map(|i| socket(Vec3::new(0.0, 0.001 * i as f32, -0.01), Vec3::Z)).collect();
    let mut all = crowd.clone();
    all.push(ring(0.1));
    assert_eq!(picked(&all, &[], &rules()), Vec::<usize>::new(), "only the ten nearest sockets are candidates");
}

#[test]
fn a_chain_follows_its_tag_rules_for_own_and_other_sockets() {
    let s = socket(Vec3::new(0.0, 0.0, 0.1), -Vec3::Z);
    let custom = Socket { tags: [77, 0, 0, 0, 0, 0, 0, 0], ..s.clone() };
    assert_eq!(picked(&[custom.clone()], &[], &rules()), Vec::<usize>::new(), "no included tag");
    let mut only_others = rules();
    only_others.include[0] = Rule { tag: 77, own: false, others: true };
    assert_eq!(picked(&[custom.clone()], &[], &only_others), Vec::<usize>::new(), "an include for others leaves own sockets out");
    assert_eq!(picked(&[], &[custom], &only_others), [0], "and lets others' in");
    let mut avoid = rules();
    avoid.exclude[3] = Rule { tag: 99, own: true, others: false };
    let marked = Socket { tags: [99, 0, 0, 0, 0, 0, 0, SHARED], ..s };
    assert_eq!(picked(&[marked.clone()], &[], &avoid), Vec::<usize>::new(), "an own-only exclude keeps the plug out of its own socket");
    assert_eq!(picked(&[], &[marked], &avoid), [0], "but not out of another avatar's");
}

#[test]
fn a_chain_follows_a_guided_path_to_its_end() {
    let back = -Vec3::Z;
    let entry = Socket { id: 11, next: 12, ..socket(Vec3::new(0.0, 0.0, 0.1), back) };
    let stop = Socket { id: 12, next: 13, tags: [0; 8], ..socket(Vec3::new(0.3, 0.0, 0.2), Vec3::X) };
    let last = Socket { id: 13, hole: true, tags: [0; 8], ..socket(Vec3::new(0.6, 0.0, -0.5), Vec3::Z) };
    let links = sps::chain(&plug(), &rules(), &[last.clone(), entry.clone(), stop.clone()], &[]);
    assert_eq!(links.iter().map(|l| (l.socket, l.guided)).collect::<Vec<_>>(), [(1, false), (2, true), (0, true)], "next stops past every rule and reach");
    let elsewhere = Socket { player: 3, ..stop };
    assert_eq!(picked(&[entry], &[elsewhere, last], &rules()), [0], "a next stop is looked for on the socket's own avatar");
}

#[test]
fn a_chain_reaches_no_further_than_1_6_plug_lengths() {
    assert!(sps::chain(&plug(), &rules(), &[socket(Vec3::new(0.0, 0.0, 1.65 * LENGTH), -Vec3::Z)], &[]).is_empty());
    assert_eq!(picked(&[socket(Vec3::new(0.0, 0.0, 1.55 * LENGTH), -Vec3::Z)], &[], &rules()), [0]);
}

#[test]
fn a_guided_next_stop_is_on_its_own_avatar_among_others() {
    let entry = Socket { player: 3, id: 11, next: 12, ..socket(Vec3::new(0.0, 0.0, 0.1), -Vec3::Z) };
    let stranger = Socket { player: 4, id: 12, tags: [0; 8], ..socket(Vec3::new(0.0, 0.0, 0.2), -Vec3::Z) };
    assert_eq!(picked(&[], &[entry.clone(), stranger.clone()], &rules()), [0], "a next stop on a third avatar is not followed");
    assert_eq!(picked(&[], &[entry, Socket { player: 3, ..stranger }], &rules()), [0, 1], "one on the entry's avatar is");
}

#[test]
fn past_a_hole_on_a_guided_path_the_plug_has_no_width() {
    let entry = Socket { id: 11, next: 12, hole: true, ..socket(Vec3::new(0.0, 0.0, 0.05), -Vec3::Z) };
    let stop = Socket { id: 12, tags: [0; 8], ..socket(Vec3::new(0.0, 0.0, 0.15), -Vec3::Z) };
    let links = sps::chain(&plug(), &rules(), &[entry, stop], &[]);
    assert_eq!(links.len(), 2);
    let b = sps::table(&plug(), &links, LENGTH).expect("the plug bends");
    assert_eq!((b.samples[3].radius, b.samples[15].radius), (1.0, 0.0), "full width before the hole, none after it");
}

#[test]
fn a_tip_runs_a_tenth_of_its_length_past_a_hole_only_with_overrun() {
    let hole = Socket { hole: true, ..socket(Vec3::new(0.0, 0.0, 0.1), -Vec3::Z) };
    for (overrun, past) in [(true, 0.1 * LENGTH), (false, 0.0)] {
        let p = Reach { overrun, ..plug() };
        let b = sps::table(&p, &sps::chain(&p, &rules(), &[hole.clone()], &[]), LENGTH).expect("the plug bends");
        let tip = b.place(Vec3::new(0.0, 0.0, LENGTH)).0;
        assert!(tip.distance(Vec3::new(0.0, 0.0, 0.1 + past)) < 1e-4, "overrun {overrun}: tip {tip}");
    }
}

#[test]
fn an_avatar_that_let_go_of_its_file_bends_alike() {
    let whole = avatar(&[ahead()]);
    let mut avatar = whole.clone();
    avatar.release_file();
    assert!(!avatar.bin.is_empty() && avatar.bin.len() < whole.bin.len());
    let texels = |a: &Avatar| Evaluator::new(a).unwrap().plugs().iter().map(|p| p.texels.clone()).collect::<Vec<_>>();
    assert_eq!(texels(&avatar).len(), 1);
    assert_eq!(texels(&avatar), texels(&whole));
}

#[test]
fn a_plugs_vertices_land_on_its_curve_turned_with_it() {
    let a = avatar(&[ahead()]);
    let mut e = Evaluator::new(&a).unwrap();
    e.evaluate(&Input { dt: 1.0 / 60.0, root: Transform::IDENTITY, poses: &[], held: &[], senders: &[], hands: &[], sockets: &[] });
    let (plug, bend) = (&e.plugs()[0], e.output().plugs[0].as_ref().unwrap());
    let moved = (SHAPE_NOW - SHAPE_AT_BAKE) / 100.0;
    for (v, r) in rest().iter().enumerate() {
        let bent = plug.bent(bend, v).expect("every vertex bends");
        let (position, frame) = bend.place(*r + SHAPE_DELTAS[0] * moved);
        assert_eq!((bent.weight, bent.position), (1.0, position), "vertex {v}, its blendshape applied");
        let radial = Vec3::new(r.x, r.y, 0.0).normalize();
        assert!(bent.normal.distance((frame * (radial + SHAPE_DELTAS[1] * moved)).normalize()) < 1e-5, "vertex {v}'s normal");
        assert!(bent.tangent.distance((frame * (Vec3::Z + SHAPE_DELTAS[2] * moved)).normalize()) < 1e-5, "vertex {v}'s tangent");
    }
    let half = Bend { weight: 0.5, ..bend.clone() };
    assert_eq!(plug.bent(&half, 0).unwrap().weight, 0.5);
    let grown = Bend { scale: 2.0, ..bend.clone() };
    assert_eq!(plug.bent(&grown, 5).unwrap().position, bend.place((rest()[5] + SHAPE_DELTAS[0] * moved) * 2.0).0, "a plug scaled since its bake");
    let mut second = plug.clone();
    second.texels.extend_from_within(3 * plug.vertices..);
    let spread = Bend { shapes: vec![0.0, moved], ..bend.clone() };
    assert_eq!(second.bent(&spread, 5), plug.bent(bend, 5), "each blendshape has its own deltas");
    let mut still = plug.clone();
    still.texels[4] = [0.0; 4];
    still.texels[3 * plug.vertices + 4] = [0.0; 4];
    assert_eq!(still.bent(bend, 1).unwrap().normal, Vec3::ZERO, "a bake may hold no normal");
    still.texels[0][3] = 0.0;
    assert_eq!(still.bent(bend, 0), None, "a vertex the bake holds still keeps its own pose");
}

#[test]
fn a_bend_carries_a_cross_section_turned_with_its_curve() {
    let sample = Sample { position: Vec3::new(1.0, 2.0, 3.0), forward: Vec3::X, up: Vec3::Y, radius: 0.5 };
    let bend = Bend { weight: 1.0, scale: 1.0, span: 0.2, samples: [sample; sps::SAMPLES], shapes: vec![] };
    let (position, frame) = bend.place(Vec3::new(0.1, 0.2, 0.7));
    assert!(position.distance(Vec3::new(1.5, 2.1, 2.95)) < 1e-6, "half the cross-section, half a metre past the span: {position}");
    assert!((frame * Vec3::X).distance(Vec3::NEG_Z) < 1e-6 && (frame * Vec3::Y).distance(Vec3::Y) < 1e-6 && (frame * Vec3::Z).distance(Vec3::X) < 1e-6);

    let start = Sample { position: Vec3::ZERO, forward: Vec3::Z, up: Vec3::Y, radius: 1.0 };
    let end = Sample { position: Vec3::new(1.0, 0.0, 1.0), forward: Vec3::X, up: Vec3::Z, radius: 3.0 };
    let bend = Bend { span: (sps::SAMPLES - 1) as f32, samples: std::array::from_fn(|k| if k == 0 { start } else { end }), ..bend };
    let (position, frame) = bend.place(Vec3::new(0.0, 1.0, 0.5));
    let up = Vec3::new(-1.0, 2.0, 1.0) / 6.0f32.sqrt();
    assert!(position.distance(Vec3::new(0.5, 0.0, 0.5) + up * 2.0) < 1e-6 && (frame * Vec3::Y).distance(up) < 1e-6, "half way between two samples: {position}");
}
