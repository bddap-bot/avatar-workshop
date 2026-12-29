//! Particle systems: emission, lifetime, world-space simulation, birth sub-emitters, activation and the properties
//! clips animate.

use std::collections::BTreeMap;
use std::path::Path;

use avatar_core::evaluate::{Evaluator, Input};
use avatar_core::model::{AnimationCurve, Binding, Curve, Gradient, GradientAlphaKey, GradientColorKey, GradientMode, Keyframe, LayerContent, NodeIndex, ParticleSystem, PlayableLayerType, Serialized, WeightedMode};
use avatar_core::particles::RenderMode;
use avatar_core::physbones::Transform;
use glam::{Quat, Vec3};

fn fixture() -> avatar_core::Avatar {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    avatar_core::read(&std::fs::read(root.join("fixtures/unity-synthetic.glb")).unwrap()).unwrap()
}

fn fields(pairs: Vec<(&str, Serialized)>) -> Serialized {
    Serialized::Struct(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

fn constant(v: f32) -> Serialized {
    fields(vec![("minMaxState", Serialized::Int(0)), ("scalar", Serialized::Float(v))])
}

/// A world-space system on `node` that bursts `count` particles at its start, each living `lifetime` seconds and
/// leaving along +Z at 1 m/s, emitting `subs` at each particle's birth.
fn system(node: u32, count: f32, lifetime: f32, subs: &[u32]) -> ParticleSystem {
    let Serialized::Struct(system) = fields(vec![
        ("lengthInSec", Serialized::Float(1.0)),
        ("looping", Serialized::Bool(false)),
        ("playOnAwake", Serialized::Bool(true)),
        ("moveWithTransform", Serialized::Int(1)),
        ("randomSeed", Serialized::Int(7)),
        (
            "InitialModule",
            fields(vec![
                ("enabled", Serialized::Bool(true)),
                ("startLifetime", constant(lifetime)),
                ("startSpeed", constant(1.0)),
                ("startSize", constant(0.1)),
                ("maxNumParticles", Serialized::Int(100)),
            ]),
        ),
        (
            "EmissionModule",
            fields(vec![
                ("enabled", Serialized::Bool(true)),
                ("rateOverTime", constant(0.0)),
                (
                    "m_Bursts",
                    Serialized::Array(vec![fields(vec![
                        ("time", Serialized::Float(0.0)),
                        ("countCurve", constant(count)),
                        ("cycleCount", Serialized::Int(1)),
                        ("repeatInterval", Serialized::Float(0.01)),
                        ("probability", Serialized::Float(1.0)),
                    ])]),
                ),
            ]),
        ),
        (
            "SubModule",
            fields(vec![
                ("enabled", Serialized::Bool(!subs.is_empty())),
                (
                    "subEmitters",
                    Serialized::Array(
                        subs.iter()
                            .map(|s| fields(vec![("emitter", Serialized::Node(NodeIndex(*s))), ("type", Serialized::Int(0)), ("emitProbability", Serialized::Float(1.0))]))
                            .collect(),
                    ),
                ),
            ]),
        ),
    ]) else {
        unreachable!()
    };
    ParticleSystem { node: NodeIndex(node), system, renderer: BTreeMap::new() }
}

fn input(dt: f32, root: Transform) -> Input<'static> {
    Input { dt, root, poses: &[], held: &[], senders: &[], hands: &[], sockets: &[] }
}

fn counts(ev: &Evaluator) -> Vec<usize> {
    (0..ev.particles().len()).map(|s| ev.particles().drawn(s).len()).collect()
}

#[test]
fn a_burst_lives_its_lifetime_and_its_birth_sub_emitter_follows_each_particle() {
    let mut avatar = fixture();
    avatar.model.particle_systems = vec![system(1, 4.0, 0.5, &[2]), system(2, 3.0, 2.0, &[])];
    let mut ev = Evaluator::new(&avatar).unwrap();
    ev.evaluate(&input(1.0 / 60.0, Transform::IDENTITY));
    assert_eq!(counts(&ev), vec![4, 12], "the burst, and each particle's sub-emitter's own burst; the sub-emitter does not play on its own");
    for _ in 0..30 {
        ev.evaluate(&input(1.0 / 60.0, Transform::IDENTITY));
    }
    assert_eq!(counts(&ev), vec![0, 12], "the parents die after their lifetime, what they emitted lives on");
    for _ in 0..100 {
        ev.evaluate(&input(1.0 / 60.0, Transform::IDENTITY));
    }
    assert_eq!(counts(&ev), vec![0, 0], "a non-looping system emits once");
}

#[test]
fn world_space_particles_stay_where_they_were_emitted() {
    let mut avatar = fixture();
    avatar.model.particle_systems = vec![system(1, 1.0, 5.0, &[])];
    let mut ev = Evaluator::new(&avatar).unwrap();
    ev.evaluate(&input(1.0 / 60.0, Transform::IDENTITY));
    let before = ev.particles().drawn(0)[0];
    let moved = Transform { translation: Vec3::new(2.0, 0.0, 0.0), rotation: Quat::from_rotation_y(0.5), scale: Vec3::ONE };
    ev.evaluate(&input(0.0, moved));
    let after = ev.particles().drawn(0)[0];
    let world = |p: Vec3, t: &Transform| t.point(p);
    assert!(world(before.position, &Transform::IDENTITY).distance(world(after.position, &moved)) < 1e-5, "{before:?} {after:?}");
}

#[test]
fn an_inactive_system_holds_no_particles() {
    let mut avatar = fixture();
    avatar.model.particle_systems = vec![system(1, 2.0, 5.0, &[])];
    avatar.model.nodes[1].active = false;
    let mut ev = Evaluator::new(&avatar).unwrap();
    ev.evaluate(&input(1.0 / 60.0, Transform::IDENTITY));
    assert_eq!(counts(&ev), vec![0]);
}

/// A root moved, turned, scaled by `scale` and mirrored where `mirrored`.
fn scaled_root(scale: f32, mirrored: bool) -> Transform {
    Transform { translation: Vec3::new(1.0, 0.5, -2.0), rotation: Quat::from_rotation_y(0.3) * Quat::from_rotation_x(0.2), scale: Vec3::new(if mirrored { -scale } else { scale }, scale, scale) }
}

/// Where a drawn particle is in the world: drawn relative to the root's position and rotation alone.
fn in_world(ev: &Evaluator, p: Vec3) -> Vec3 {
    ev.root().point(p)
}

/// Systems simulate under the whole root: still particles are born where the scaled and mirrored root puts their node,
/// and world-space ones stay there while it moves, turns and rescales.
#[test]
fn particles_simulate_in_the_world_under_a_scaled_and_mirrored_root() {
    for (scale, mirrored) in [(1.0, false), (1.5, false), (1.5, true)] {
        let mut avatar = fixture();
        let mut still = system(10, 3.0, 5.0, &[]);
        set(&mut still, "InitialModule", vec![("startSpeed", constant(0.0))]);
        avatar.model.particle_systems = vec![still];
        let mut ev = Evaluator::new(&avatar).unwrap();
        let root = scaled_root(scale, mirrored);
        ev.evaluate(&input(1.0 / 60.0, root));
        let node = root.point(ev.output().space[10].translation);
        let born: Vec<Vec3> = ev.particles().drawn(0).iter().map(|d| in_world(&ev, d.position)).collect();
        assert!(born.len() == 3 && born.iter().all(|p| p.distance(node) < 1e-5), "scale {scale}, mirrored {mirrored}: {born:?} at {node}");
        let moved = Transform { translation: Vec3::new(-3.0, 1.0, 4.0), rotation: Quat::from_rotation_z(1.1), scale: Vec3::splat(2.0 * scale) };
        ev.evaluate(&input(1.0 / 60.0, moved));
        let after: Vec<Vec3> = ev.particles().drawn(0).iter().map(|d| in_world(&ev, d.position)).collect();
        assert!(after.len() == 3 && after.iter().all(|p| p.distance(node) < 1e-5), "scale {scale}, mirrored {mirrored}: world-space particles stay: {after:?} at {node}");
    }
}

/// Under a root scaled by 2, hierarchy scaling doubles a particle's size and speed, local scaling, which reads the
/// node's own scale alone, and shape scaling leave them.
#[test]
fn scaling_modes_read_the_root_scale_as_unity_does() {
    let run = |mode: i64, scale: f32| {
        let mut avatar = fixture();
        let mut s = system(10, 1.0, 5.0, &[]);
        s.system.insert("scalingMode".into(), Serialized::Int(mode));
        avatar.model.particle_systems = vec![s];
        let mut ev = Evaluator::new(&avatar).unwrap();
        ev.evaluate(&input(1.0 / 60.0, scaled_root(scale, false)));
        ev.particles().drawn(0)[0]
    };
    for (mode, grows) in [(0, true), (1, false), (2, false)] {
        let (one, two) = (run(mode, 1.0), run(mode, 2.0));
        let by = if grows { 2.0 } else { 1.0 };
        assert!((two.size - one.size * by).length() < 1e-6 && (two.velocity.length() - one.velocity.length() * by).abs() < 1e-5, "scaling mode {mode}: {one:?} {two:?}");
    }
}

/// The synthetic fixture, its default FX state left to play its first clip and nothing else, with one looping system on
/// the emitter that clip animates, 60 particles a second when emission is on, and that clip binding only `property` on
/// it, at `value`.
fn clip_driven(emission: bool, property: &str, value: f32) -> avatar_core::Avatar {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut avatar = avatar_core::read(&std::fs::read(root.join("fixtures/synthetic.glb")).unwrap()).unwrap();
    let emitter = avatar.model.particle_systems[0].node;
    let Serialized::Struct(system) = fields(vec![
        ("lengthInSec", Serialized::Float(1.0)),
        ("looping", Serialized::Bool(true)),
        ("moveWithTransform", Serialized::Int(1)),
        ("randomSeed", Serialized::Int(3)),
        (
            "InitialModule",
            fields(vec![
                ("startLifetime", constant(5.0)),
                ("startSpeed", constant(0.0)),
                ("startSize", constant(0.1)),
                ("startColor", fields(vec![("minMaxState", Serialized::Int(0)), ("maxColor", Serialized::Color([1.0, 1.0, 1.0, 1.0]))])),
                ("maxNumParticles", Serialized::Int(1000)),
            ]),
        ),
        ("EmissionModule", fields(vec![("enabled", Serialized::Bool(emission)), ("rateOverTime", constant(60.0))])),
    ]) else {
        unreachable!()
    };
    avatar.model.particle_systems = vec![ParticleSystem { node: emitter, system, renderer: BTreeMap::new() }];
    let fx = avatar.model.layers.get_mut(&PlayableLayerType::Fx).and_then(|l| l.controller.as_mut()).unwrap();
    let LayerContent::StateMachine { state_machine } = &mut fx.layers[0].content else { unreachable!() };
    state_machine.states[0].transitions.clear();
    state_machine.states[0].behaviours.clear();
    let clip = &mut avatar.model.clips[0];
    clip.curves.retain(|c| !matches!(&c.binding, Binding::NodeActive { node } | Binding::ParticleSystem { node, .. } if *node == emitter));
    let key = Keyframe { time: 0.0, value, in_tangent: 0.0, out_tangent: 0.0, in_weight: 1.0 / 3.0, out_weight: 1.0 / 3.0, weighted_mode: WeightedMode::None };
    clip.curves.push(Curve { binding: Binding::ParticleSystem { node: emitter, property: property.into() }, curve: AnimationCurve { keys: vec![key] } });
    avatar
}

fn run(avatar: &avatar_core::Avatar, frames: usize) -> Evaluator {
    let mut ev = Evaluator::new(avatar).unwrap();
    for _ in 0..frames {
        ev.evaluate(&input(1.0 / 60.0, Transform::IDENTITY));
    }
    ev
}

#[test]
fn a_clip_enabling_emission_starts_births_at_a_system_silent_at_rest() {
    assert_eq!(counts(&run(&clip_driven(false, "EmissionModule.enabled", 0.0), 30)), vec![0], "emission off at rest births nothing");
    let on = counts(&run(&clip_driven(false, "EmissionModule.enabled", 1.0), 30))[0];
    assert!((25..=31).contains(&on), "the clip turns emission on from its first frame: {on} births in half a second at 60 a second");
}

#[test]
fn a_clip_setting_a_start_colour_colours_new_particles() {
    let white = run(&clip_driven(true, "InitialModule.startColor.maxColor.r", 1.0), 10);
    let cyan = run(&clip_driven(true, "InitialModule.startColor.maxColor.r", 0.0), 10);
    let reds = |ev: &Evaluator| ev.particles().drawn(0).iter().map(|d| d.color.x).collect::<Vec<_>>();
    assert!(!reds(&white).is_empty() && reds(&white).iter().all(|r| *r == 1.0), "{:?}", reds(&white));
    assert!(!reds(&cyan).is_empty() && reds(&cyan).iter().all(|r| *r == 0.0), "{:?}", reds(&cyan));
}

fn set(p: &mut ParticleSystem, module: &str, pairs: Vec<(&str, Serialized)>) {
    let entry = p
        .system
        .entry(module.to_string())
        .or_insert_with(|| fields(vec![("enabled", Serialized::Bool(true))]));
    let Serialized::Struct(m) = entry else {
        unreachable!()
    };
    m.extend(pairs.into_iter().map(|(k, v)| (k.to_string(), v)));
}

/// Unity's radius thickness, measured from 4000 particles each of a cone (4), circle (10), sphere (0), hemisphere (2)
/// and donut (17), radius 1 (a donut's tube 0.25), thickness 0.75: the 5th, 25th, 50th, 75th and 95th percentiles of
/// each particle's distance from the centre (a donut's from its ring, over the tube's radius).
#[test]
fn shell_thickness_places_particles_as_unity_does() {
    let unity: [(i64, [f32; 5]); 5] = [
        (4, [0.529, 0.652, 0.785, 0.9, 0.982]),
        (10, [0.331, 0.545, 0.731, 0.878, 0.979]),
        (0, [0.407, 0.648, 0.799, 0.913, 0.984]),
        (2, [0.403, 0.641, 0.811, 0.916, 0.984]),
        (17, [0.287, 0.438, 0.625, 0.815, 0.966]),
    ];
    for (shape, want) in unity {
        let mut avatar = fixture();
        let mut p = system(1, 4000.0, 5.0, &[]);
        set(
            &mut p,
            "InitialModule",
            vec![
                ("startSpeed", constant(0.0)),
                ("maxNumParticles", Serialized::Int(4000)),
            ],
        );
        set(
            &mut p,
            "ShapeModule",
            vec![
                ("type", Serialized::Int(shape)),
                ("radius", fields(vec![("value", Serialized::Float(1.0))])),
                ("radiusThickness", Serialized::Float(0.75)),
                ("arc", fields(vec![("value", Serialized::Float(360.0))])),
                ("donutRadius", Serialized::Float(0.25)),
            ],
        );
        avatar.model.particle_systems = vec![p];
        let mut ev = Evaluator::new(&avatar).unwrap();
        ev.evaluate(&input(1.0 / 60.0, Transform::IDENTITY));
        let at = ev.output().space[1];
        let mut r: Vec<f32> = ev
            .particles()
            .drawn(0)
            .iter()
            .map(|d| {
                let l = at.rotation.inverse() * (d.position - at.translation) / at.scale;
                match shape {
                    4 | 10 => l.truncate().length(),
                    17 => Vec3::new(l.truncate().length() - 1.0, l.z, 0.0).length() / 0.25,
                    _ => l.length(),
                }
            })
            .collect();
        assert_eq!(r.len(), 4000);
        r.sort_by(f32::total_cmp);
        let got: Vec<f32> = [0.05, 0.25, 0.5, 0.75, 0.95]
            .iter()
            .map(|q| r[(q * 3999.0) as usize])
            .collect();
        assert!(
            got.iter().zip(want).all(|(g, w)| (g - w).abs() < 0.03),
            "shape {shape}: {got:?}, Unity {want:?}"
        );
    }
}

/// Unity offsets a mesh particle by its pivot times the mesh's bounds' size, as its drawn particle meshes showed: two
/// meshes of different heights under one pivot moved by that pivot times each one's height. A billboard's stays in
/// units of its size.
#[test]
fn a_mesh_pivot_is_scaled_by_the_mesh_bounds() {
    let mut avatar = fixture();
    let accessors = avatar.gltf["accessors"].as_array_mut().unwrap();
    let mut taller = accessors[0].clone();
    taller["min"] = serde_json::json!([-0.75, 0.5, -0.5]);
    taller["max"] = serde_json::json!([0.75, 2.5, 0.3]);
    accessors.push(taller);
    let added = accessors.len() - 1;
    avatar.gltf["meshes"][0]["primitives"][1]["attributes"]["POSITION"] = serde_json::json!(added);
    let look = |mode: i64| {
        let mut avatar = avatar.clone();
        let mut p = system(1, 1.0, 5.0, &[]);
        p.renderer = [("m_RenderMode", Serialized::Int(mode)), ("m_Mesh", Serialized::Mesh(avatar_core::model::MeshIndex(0))), ("m_Pivot", Serialized::Vector3([0.2, 0.31, -0.5]))]
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect();
        avatar.model.particle_systems = vec![p];
        Evaluator::new(&avatar).unwrap().particles().look(0).pivot
    };
    let pivot = Vec3::new(-0.2, 0.31, -0.5);
    assert!((look(4) - pivot * Vec3::new(1.5, 2.508_460_5, 0.8)).length() < 1e-5, "the bounds of every primitive: {}", look(4));
    assert_eq!(look(0), pivot);
}

/// A velocity-aligned particle turns as Unity's `Quaternion.LookRotation(velocity, up)` and then by its own rotation:
/// unturned, its Z along its travel, its X level and its Y up, which Unity's own drawn meshes showed.
#[test]
fn a_velocity_aligned_particle_turns_as_look_rotation_then_its_own() {
    let avatar = fixture();
    let mut p = system(1, 1.0, 5.0, &[]);
    set(&mut p, "ShapeModule", vec![
        ("type", Serialized::Int(4)),
        ("angle", Serialized::Float(0.0)),
        ("radius", fields(vec![("value", Serialized::Float(0.0))])),
        ("m_Rotation", Serialized::Vector3([-30.0, 40.0, 0.0])),
    ]);
    p.renderer = [("m_RenderMode", Serialized::Int(4)), ("m_RenderAlignment", Serialized::Int(4))].into_iter().map(|(k, v)| (k.to_string(), v)).collect();
    let turned = |roll: f32| {
        let mut avatar = avatar.clone();
        let mut p = p.clone();
        set(&mut p, "InitialModule", vec![("startRotation", constant(roll))]);
        avatar.model.particle_systems = vec![p];
        let mut ev = Evaluator::new(&avatar).unwrap();
        ev.evaluate(&input(1.0 / 60.0, Transform::IDENTITY));
        ev.particles().drawn(0)[0]
    };
    let d = turned(0.0);
    let travel = d.velocity.normalize();
    assert!(travel.y.abs() > 0.3, "a travel off the horizontal plane tests the roll: {travel}");
    assert!((d.rotation * Vec3::Z).distance(travel) < 1e-4, "{d:?}");
    assert!((d.rotation * Vec3::X).y.abs() < 1e-4 && (d.rotation * Vec3::Y).y > 0.0, "{d:?}");
    let rolled = turned(0.7);
    assert!((rolled.rotation * Vec3::Z).distance(travel) < 1e-4, "the own roll turns about the travel: {rolled:?}");
}

/// The corners a quad of one particle draws at its size: its texture's top left and top right, relative to the particle.
fn corners(p: ParticleSystem, root: Transform) -> ([Vec3; 2], Vec3) {
    let mut avatar = fixture();
    avatar.model.particle_systems = vec![p];
    let mut ev = Evaluator::new(&avatar).unwrap();
    ev.evaluate(&input(1.0 / 60.0, root));
    let d = ev.particles().drawn(0)[0];
    ([-0.5, 0.5].map(|x| d.rotation * (Vec3::new(x, 0.5, 0.0) * d.size)), d.velocity)
}

/// A system of one particle of size 1 turned by `angles` in degrees, leaving along +Z turned by `aim` in the simulation
/// space (`local` or the world's), its quads in `mode` under `alignment`.
fn quad(mode: i64, alignment: i64, angles: [f32; 3], aim: [f32; 3], local: bool) -> ParticleSystem {
    let mut p = system(0, 1.0, 5.0, &[]);
    p.system.insert("moveWithTransform".to_string(), Serialized::Int(if local { 0 } else { 1 }));
    set(&mut p, "InitialModule", vec![
        ("startSize", constant(1.0)),
        ("rotation3D", Serialized::Bool(true)),
        ("startRotationX", constant(angles[0].to_radians())),
        ("startRotationY", constant(angles[1].to_radians())),
        ("startRotation", constant(angles[2].to_radians())),
    ]);
    set(&mut p, "ShapeModule", vec![
        ("type", Serialized::Int(4)),
        ("angle", Serialized::Float(0.0)),
        ("radius", fields(vec![("value", Serialized::Float(0.0))])),
        ("m_Rotation", Serialized::Vector3(aim)),
    ]);
    p.renderer = [("m_RenderMode", Serialized::Int(mode)), ("m_RenderAlignment", Serialized::Int(alignment))].into_iter().map(|(k, v)| (k.to_string(), v)).collect();
    p
}

fn near(drawn: [Vec3; 2], unity: [[f32; 3]; 2], why: &str) {
    for (drawn, unity) in drawn.iter().zip(unity) {
        let unity = Vec3::new(-unity[0], unity[1], unity[2]);
        assert!(drawn.distance(unity) < 1e-3, "{why}: drawn at {drawn}, Unity's at {unity}");
    }
}

/// The corners Unity 2022 baked of the same quads, in its axes.
#[test]
fn a_quad_turns_by_its_angles_as_unity_bakes_it() {
    for (mode, alignment, angles, unity) in [
        (0, 1, [0.0; 3], [[-0.5, 0.5, 0.0], [0.5, 0.5, 0.0]]),
        (0, 1, [0.0, 0.0, 30.0], [[-0.1830, 0.6830, 0.0], [0.6830, 0.1830, 0.0]]),
        (0, 1, [20.0, 30.0, 40.0], [[0.0671, 0.6619, -0.2395], [0.6206, 0.0579, 0.3340]]),
        (0, 4, [0.0, 90.0, 90.0], [[0.0, 0.5, 0.5], [0.0, -0.5, 0.5]]),
        (2, 0, [0.0; 3], [[-0.3536, 0.0, 0.3536], [0.3536, 0.0, 0.3536]]),
        (2, 0, [20.0, 30.0, 40.0], [[-0.0436, 0.0, 0.4981], [0.4981, 0.0, 0.0436]]),
    ] {
        let (drawn, _) = corners(quad(mode, alignment, angles, [0.0; 3], false), Transform::IDENTITY);
        near(drawn, unity, &format!("render mode {mode}, alignment {alignment}, angles {angles:?}"));
    }
    let turned = Transform { rotation: Quat::from_rotation_y(1.0), ..Transform::IDENTITY };
    near(corners(quad(0, 2, [0.0; 3], [0.0; 3], false), turned).0, [[-0.5, 0.5, 0.0], [0.5, 0.5, 0.0]], "aligned to its node under a turned root");
    // Import mirrors a mesh along X, so these two are Unity's top right, then its top left.
    near(corners(quad(4, 1, [20.0, 30.0, 40.0], [0.0; 3], false), Transform::IDENTITY).0, [[0.1738, 0.6619, 0.1779], [-0.5995, 0.0579, 0.3705]], "a mesh");
    let tilted = Quat::from_rotation_z(0.5);
    let (drawn, _) = corners(quad(2, 0, [0.0; 3], [0.0; 3], true), Transform { rotation: tilted, ..Transform::IDENTITY });
    near(drawn.map(|corner| tilted * corner), [[-0.3536, 0.0, 0.3536], [0.3536, 0.0, 0.3536]], "level under a tilted root");
}

#[test]
fn a_velocity_aligned_quad_keeps_the_simulation_spaces_forward_up() {
    let travels = |aim: [f32; 3]| corners(quad(0, 4, [0.0; 3], aim, false), Transform::IDENTITY);
    near(travels([0.0; 3]).0, [[-0.5, 0.5, 0.0], [0.5, 0.5, 0.0]], "straight forward");
    near(travels([-90.0, 0.0, 0.0]).0, [[0.5, 0.0, 0.5], [-0.5, 0.0, 0.5]], "straight up");
    near(travels([0.0, 90.0, 0.0]).0, [[0.0, -0.5, 0.5], [0.0, 0.5, 0.5]], "sideways");
    // A travel of 1.7 normalizes to a hair short of 1.
    for speed in [-1.0, -1.7] {
        let mut back = quad(0, 4, [0.0; 3], [0.0; 3], false);
        set(&mut back, "InitialModule", vec![("startSpeed", constant(speed))]);
        near(corners(back, Transform::IDENTITY).0, [[-0.5, -0.5, 0.0], [0.5, -0.5, 0.0]], "straight back");
    }
    let aim = [-(2.0f32 / 14f32.sqrt()).asin().to_degrees(), (1.0f32 / 3.0).atan().to_degrees(), 0.0];
    let (drawn, velocity) = travels(aim);
    assert!(velocity.normalize().distance(Vec3::new(-1.0, 2.0, 3.0).normalize()) < 1e-3, "{velocity}");
    near(drawn, [[0.2680, -0.5820, 0.2988], [-0.6264, -0.1348, 0.2988]], "along 1, 2, 3");
    let turned = Transform { rotation: Quat::from_rotation_y(1.0), ..Transform::IDENTITY };
    let (local, _) = corners(quad(0, 4, [0.0; 3], aim, true), turned);
    near(local, [[0.2680, -0.5820, 0.2988], [-0.6264, -0.1348, 0.2988]], "in its node's space, under a turned root");
}

/// Unity bakes a horizontal or vertical billboard of size 1 with a diagonal of 1, limited or not by its share of the view.
#[test]
fn a_horizontal_or_vertical_billboards_size_is_its_diagonal() {
    for (mode, side) in [(0, 1.0), (2, 0.7071), (3, 0.7071), (4, 1.0)] {
        let mut avatar = fixture();
        let mut p = quad(mode, 0, [0.0; 3], [0.0; 3], false);
        p.renderer.insert("m_MaxParticleSize".to_string(), Serialized::Float(0.05));
        avatar.model.particle_systems = vec![p];
        let mut ev = Evaluator::new(&avatar).unwrap();
        ev.evaluate(&input(1.0 / 60.0, Transform::IDENTITY));
        assert!((ev.particles().drawn(0)[0].size.x - side).abs() < 1e-4, "render mode {mode}");
        assert!((ev.particles().look(0).max_size - 0.05 * side).abs() < 1e-5, "render mode {mode}");
    }
}

/// A looping world-space system on node 1 birthing still particles at 30 a second, `module` set on it as given.
fn still(module: Option<(&str, Vec<(&str, Serialized)>)>) -> ParticleSystem {
    let mut p = system(1, 0.0, 5.0, &[]);
    p.system.insert("looping".to_string(), Serialized::Bool(true));
    set(&mut p, "InitialModule", vec![("startSpeed", constant(0.0))]);
    set(&mut p, "EmissionModule", vec![("rateOverTime", constant(30.0))]);
    if let Some((name, pairs)) = module {
        set(&mut p, name, pairs);
    }
    p
}

/// The drawn particles after a second of the root moving along +X at 1 m/s.
fn carried(p: ParticleSystem) -> Vec<avatar_core::particles::Drawn> {
    let mut avatar = fixture();
    avatar.model.particle_systems = vec![p];
    let mut ev = Evaluator::new(&avatar).unwrap();
    for i in 0..60 {
        ev.evaluate(&input(1.0 / 60.0, Transform { translation: Vec3::new(i as f32 / 60.0, 0.0, 0.0), ..Transform::IDENTITY }));
    }
    ev.particles().drawn(0)
}

/// Unity's inherit velocity module: in Initial mode each particle born from a moving emitter leaves at its share of
/// the emitter's velocity; in Current mode each moves with that share of the emitter's present velocity, in the
/// system's own time, which its simulation speed runs. A local-space
/// system, whose particles move with the emitter already, inherits none.
#[test]
fn particles_inherit_their_share_of_a_moving_emitter_velocity() {
    let share = |mode: i64, v: f32| Some(("InheritVelocityModule", vec![("m_Mode", Serialized::Int(mode)), ("m_Curve", constant(v))]));
    let speeds = |d: &[avatar_core::particles::Drawn]| d.iter().map(|d| d.velocity).collect::<Vec<_>>();
    let plain = carried(still(None));
    assert!(plain.len() > 20 && speeds(&plain).iter().all(|v| *v == Vec3::ZERO), "{:?}", speeds(&plain));
    let initial = carried(still(share(0, 0.5)));
    assert!(initial.len() > 20, "{}", initial.len());
    assert!(speeds(&initial[1..]).iter().all(|v| v.distance(Vec3::new(0.5, 0.0, 0.0)) < 1e-3), "half the emitter's 1 m/s along +X: {:?}", speeds(&initial));
    let behind = |d: &[avatar_core::particles::Drawn]| d.iter().map(|d| d.position.x).fold(f32::MAX, f32::min);
    assert!(behind(&initial) > behind(&plain) + 0.3, "the oldest particle has travelled after the emitter: {} {}", behind(&initial), behind(&plain));
    let current = carried(still(share(1, 1.0)));
    let newest = current.last().unwrap().position;
    assert!(current.len() > 20 && current.iter().all(|d| d.position.distance(newest) < 0.02), "every particle keeps up with the emitter: {:?}", current.iter().map(|d| d.position).collect::<Vec<_>>());
    assert!(current[..current.len() - 1].iter().all(|d| d.velocity.distance(Vec3::new(1.0, 0.0, 0.0)) < 1e-3), "and is drawn moving with it, as velocity alignment reads it: {:?}", speeds(&current));
    let mut fast = still(share(1, 0.5));
    fast.system.insert("simulationSpeed".to_string(), Serialized::Float(2.0));
    let fast = carried(fast);
    let newest = fast.last().unwrap().position;
    assert!(fast.len() > 20 && fast.iter().all(|d| d.position.distance(newest) < 0.02), "at twice the simulation speed, half the share keeps up: {:?}", fast.iter().map(|d| d.position).collect::<Vec<_>>());
    let mut local = still(share(0, 1.0));
    local.system.insert("moveWithTransform".to_string(), Serialized::Int(0));
    let local = carried(local);
    assert!(local.iter().all(|d| d.velocity == Vec3::ZERO), "{:?}", speeds(&local));
}

/// Unity's noise module moves particles through a smooth field: still particles born across a sphere drift apart, each
/// by its own path, at a mean of twice the strength, the same on every run, and only where the module is enabled.
#[test]
fn noise_moves_particles_smoothly_bounded_and_deterministically() {
    let spread = |noise: Option<Vec<(&str, Serialized)>>, count: f32| {
        let mut p = system(1, count, 5.0, &[]);
        set(&mut p, "InitialModule", vec![("startSpeed", constant(0.0))]);
        set(&mut p, "ShapeModule", vec![("type", Serialized::Int(0)), ("radius", fields(vec![("value", Serialized::Float(2.0))]))]);
        if let Some(n) = noise {
            set(&mut p, "NoiseModule", n);
        }
        let mut avatar = fixture();
        avatar.model.particle_systems = vec![p];
        let mut ev = Evaluator::new(&avatar).unwrap();
        ev.evaluate(&input(1.0 / 60.0, Transform::IDENTITY));
        let born: Vec<Vec3> = ev.particles().drawn(0).iter().map(|d| d.position).collect();
        let mut path = vec![];
        for _ in 0..60 {
            ev.evaluate(&input(1.0 / 60.0, Transform::IDENTITY));
            path.push(ev.particles().drawn(0).iter().map(|d| d.position).collect::<Vec<_>>());
        }
        (born, path)
    };
    let module = || vec![("strength", constant(0.2)), ("frequency", Serialized::Float(1.5)), ("damping", Serialized::Bool(false)), ("scrollSpeed", constant(0.3))];
    let (born, path) = spread(Some(module()), 40.0);
    let last = path.last().unwrap();
    assert_eq!(born.len(), 40);
    let moved: Vec<Vec3> = born.iter().zip(last).map(|(a, b)| *b - *a).collect();
    assert!(moved.iter().filter(|m| m.length() > 0.05).count() > 30, "the field moves particles: {moved:?}");
    let top = 0.2 * 1.5 * 3.1;
    assert!(moved.iter().all(|m| m.abs().max_element() <= top + 1e-4), "no axis faster than the field over a second: {moved:?}");
    assert!(moved.windows(2).filter(|w| w[0].distance(w[1]) > 0.05).count() > 30, "each particle by its own path: {moved:?}");
    for w in path.windows(2) {
        assert!(w[0].iter().zip(&w[1]).all(|(a, b)| a.distance(*b) < top * 3f32.sqrt() / 60.0 + 1e-4), "a smooth step");
    }
    assert_eq!(spread(Some(module()), 40.0).1, path, "the same on every run");
    let (calm, still) = spread(None, 40.0);
    assert_eq!(&calm, still.last().unwrap(), "without the module still particles stay");
    let mut octaves = module();
    octaves.extend([("octaves", Serialized::Int(3)), ("octaveMultiplier", Serialized::Float(0.5)), ("octaveScale", Serialized::Float(2.0))]);
    let (born, path) = spread(Some(octaves), 40.0);
    assert!(born.iter().zip(path.last().unwrap()).all(|(a, b)| (*b - *a).abs().max_element() <= top * 1.75 + 1e-4), "three octaves add at most 1 + 0.5 + 0.25 of the strength");
    assert!(born.iter().zip(path.last().unwrap()).zip(&moved).any(|((a, b), m)| (*b - *a).distance(*m) > 0.01), "octaves change the paths");
    let mean = |damping: bool, frequency: f32| {
        let (born, path) = spread(Some(vec![("strength", constant(0.2)), ("frequency", Serialized::Float(frequency)), ("damping", Serialized::Bool(damping))]), 2000.0);
        born.iter().zip(&path[0]).map(|(a, b)| a.distance(*b) * 60.0).sum::<f32>() / born.len() as f32
    };
    for (damping, frequency, speed) in [(true, 1.0, 0.4), (true, 8.0, 0.4), (false, 1.0, 0.4), (false, 8.0, 3.2)] {
        let m = mean(damping, frequency);
        assert!((m / speed - 1.0).abs() < 0.1, "twice the strength, times the frequency undamped: {m} for {speed}");
    }
}

/// Unity's drag takes `drag` m/s off a particle's speed each second down to rest, times the area of its disc and its
/// speed squared where the module says so, both by default.
#[test]
fn drag_slows_particles_as_unity_does() {
    let travelled = |by_size: bool, by_speed: bool, speed: f32, size: f32| {
        let mut p = system(1, 1.0, 5.0, &[]);
        set(&mut p, "InitialModule", vec![("startSpeed", constant(speed)), ("startSize", constant(size))]);
        let mut pairs = vec![("magnitude", constant(100.0)), ("dampen", Serialized::Float(0.0)), ("drag", constant(1.0))];
        if !by_size {
            pairs.push(("multiplyDragByParticleSize", Serialized::Bool(false)));
        }
        if !by_speed {
            pairs.push(("multiplyDragByParticleVelocity", Serialized::Bool(false)));
        }
        set(&mut p, "ClampVelocityModule", pairs);
        let mut avatar = fixture();
        avatar.model.particle_systems = vec![p];
        let mut ev = Evaluator::new(&avatar).unwrap();
        ev.evaluate(&input(0.001, Transform::IDENTITY));
        for _ in 0..1000 {
            ev.evaluate(&input(0.001, Transform::IDENTITY));
        }
        ev.particles().drawn(0)[0].velocity.length()
    };
    let area = std::f32::consts::PI / 4.0;
    for (by_size, by_speed, speed, size, left) in [
        (false, false, 2.0, 1.0, 1.0),
        (false, false, 0.5, 1.0, 0.0),
        (true, false, 2.0, 1.0, 2.0 - area),
        (true, false, 2.0, 0.5, 2.0 - area / 4.0),
        (false, true, 2.0, 1.0, 1.0 / (1.0 / 2.0 + 1.0)),
        (true, true, 2.0, 1.0, 1.0 / (1.0 / 2.0 + area)),
    ] {
        let v = travelled(by_size, by_speed, speed, size);
        assert!((v - left).abs() < 0.01, "by size {by_size}, by speed {by_speed}, from {speed} at size {size}: {v}, not {left}");
    }
}

/// Unity scales a shape's emission directions with the shape: a hemisphere flattened along its axis emits outward, at
/// the start speed still.
#[test]
fn a_scaled_shape_scales_its_emission_directions() {
    let mut p = system(1, 800.0, 5.0, &[]);
    set(&mut p, "InitialModule", vec![("startSpeed", constant(1.0)), ("maxNumParticles", Serialized::Int(800))]);
    set(&mut p, "ShapeModule", vec![("type", Serialized::Int(2)), ("radius", fields(vec![("value", Serialized::Float(0.5))])), ("m_Scale", Serialized::Vector3([1.0, 1.0, 0.3]))]);
    let mut avatar = fixture();
    avatar.model.particle_systems = vec![p];
    let mut ev = Evaluator::new(&avatar).unwrap();
    ev.evaluate(&input(1.0 / 60.0, Transform::IDENTITY));
    let v: Vec<Vec3> = ev.particles().drawn(0).iter().map(|d| d.velocity).collect();
    assert!(v.len() == 800 && v.iter().all(|v| (v.length() - 1.0).abs() < 1e-3));
    let along = v.iter().map(|v| v.z.abs()).sum::<f32>() / v.len() as f32;
    assert!((along - 0.23).abs() < 0.02, "Unity's mean share along the axis is 0.23, a round hemisphere's 0.5: {along}");
}

/// A rectangle flattened to nothing along its axis still emits along it.
#[test]
fn a_shape_flat_along_its_axis_emits_along_it() {
    let mut p = system(1, 10.0, 5.0, &[]);
    set(&mut p, "InitialModule", vec![("startSpeed", constant(1.0))]);
    set(&mut p, "ShapeModule", vec![("type", Serialized::Int(18)), ("m_Scale", Serialized::Vector3([2.0, 2.0, 0.0]))]);
    let mut avatar = fixture();
    avatar.model.particle_systems = vec![p];
    let mut ev = Evaluator::new(&avatar).unwrap();
    ev.evaluate(&input(1.0 / 60.0, Transform::IDENTITY));
    let v: Vec<Vec3> = ev.particles().drawn(0).iter().map(|d| d.velocity).collect();
    assert!(v.len() == 10 && v.iter().all(|v| (v.length() - 1.0).abs() < 1e-3), "{v:?}");
}

/// A system bursting particles at random start speeds, its layout after a second under `seed` (none keeps the saved
/// seed).
fn layout(seed: Option<u32>) -> Vec<Vec3> {
    let mut p = system(1, 8.0, 5.0, &[]);
    let speed = fields(vec![("minMaxState", Serialized::Int(3)), ("minScalar", Serialized::Float(0.5)), ("scalar", Serialized::Float(2.0))]);
    set(&mut p, "InitialModule", vec![("startSpeed", speed)]);
    let mut avatar = fixture();
    avatar.model.particle_systems = vec![p];
    let mut ev = Evaluator::new(&avatar).unwrap();
    if let Some(seed) = seed {
        ev.reseed_particles(seed);
    }
    for _ in 0..60 {
        ev.evaluate(&input(1.0 / 60.0, Transform::IDENTITY));
    }
    ev.particles().drawn(0).iter().map(|d| d.position).collect()
}

#[test]
fn a_seed_draws_another_layout_and_zero_keeps_the_saved_one() {
    let saved = layout(None);
    assert_eq!(saved.len(), 8);
    assert_eq!(layout(Some(0)), saved);
    assert_eq!(layout(Some(5)), layout(Some(5)), "a seed draws one layout");
    for seed in [1, 2, 5] {
        let other = layout(Some(seed));
        assert_eq!(other.len(), 8);
        assert_ne!(other, saved, "seed {seed}");
    }
    assert_ne!(layout(Some(1)), layout(Some(2)));
}

/// Size and colour by speed read their curves by how far a particle's speed lies through the module's range, in the
/// space the system simulates in.
#[test]
fn a_particle_takes_the_size_and_colour_of_its_speed() {
    let key = |time: f32, value: f32| Keyframe { time, value, in_tangent: 1.0, out_tangent: 1.0, in_weight: 1.0 / 3.0, out_weight: 1.0 / 3.0, weighted_mode: WeightedMode::None };
    let ramp = AnimationCurve { keys: vec![key(0.0, 0.0), key(1.0, 1.0)] };
    let fade = Gradient {
        mode: GradientMode::Blend,
        color_keys: vec![GradientColorKey { time: 0.0, color: [1.0; 3] }],
        alpha_keys: vec![GradientAlphaKey { time: 0.0, alpha: 1.0 }, GradientAlphaKey { time: 1.0, alpha: 0.0 }],
    };
    let drawn = |speed: f32, local: bool, scale: f32| {
        let mut p = system(1, 1.0, 5.0, &[]);
        p.system.insert("moveWithTransform".to_string(), Serialized::Int(!local as i64));
        p.system.insert("scalingMode".to_string(), Serialized::Int(0));
        set(&mut p, "InitialModule", vec![("startSpeed", constant(speed))]);
        set(&mut p, "SizeBySpeedModule", vec![("range", Serialized::Vector2([1.0, 3.0])), ("curve", fields(vec![("minMaxState", Serialized::Int(1)), ("scalar", Serialized::Float(4.0)), ("maxCurve", Serialized::Curve(ramp.clone()))]))]);
        set(&mut p, "ColorBySpeedModule", vec![
            ("range", Serialized::Vector2([0.0, 4.0])),
            ("gradient", fields(vec![("minMaxState", Serialized::Int(1)), ("maxGradient", Serialized::Gradient(fade.clone()))])),
        ]);
        let mut avatar = fixture();
        avatar.model.particle_systems = vec![p];
        let mut ev = Evaluator::new(&avatar).unwrap();
        ev.evaluate(&input(1.0 / 60.0, Transform { scale: Vec3::splat(scale), ..Transform::IDENTITY }));
        let own = ev.output().space[1].scale.abs().max_element() * scale;
        let d = ev.particles().drawn(0)[0];
        (d.size.x / own, d.color.w)
    };
    for (speed, size, alpha) in [(1.0, 0.0, 0.75), (2.0, 0.2, 0.5), (3.0, 0.4, 0.25), (9.0, 0.4, 0.0)] {
        let (s, a) = drawn(speed, true, 1.0);
        assert!((s - size).abs() < 1e-4 && (a - alpha).abs() < 1e-3, "at {speed} m/s: size {s}, not {size}; alpha {a}, not {alpha}");
        let (s, a) = drawn(speed, true, 2.0);
        assert!((s - size).abs() < 1e-4 && (a - alpha).abs() < 1e-3, "a local-space system's speed is its own, whatever its scale: {s}, {a}");
    }
    let (s, a) = drawn(1.0, false, 2.0);
    assert!((s - 0.2).abs() < 1e-4 && (a - 0.5).abs() < 1e-3, "a world-space one's is the world's: {s}, {a}");
}

#[test]
fn a_restarted_system_plays_from_its_start_where_it_now_stands() {
    let mut avatar = fixture();
    let mut p = system(1, 4.0, 5.0, &[]);
    set(&mut p, "EmissionModule", vec![("rateOverDistance", constant(10.0))]);
    avatar.model.particle_systems = vec![p];
    let mut ev = Evaluator::new(&avatar).unwrap();
    for _ in 0..30 {
        ev.evaluate(&input(1.0 / 60.0, Transform::IDENTITY));
    }
    ev.restart_particles();
    assert_eq!(counts(&ev), [0]);
    let away = Transform { translation: Vec3::new(5.0, 0.0, 0.0), ..Transform::IDENTITY };
    ev.evaluate(&input(1.0 / 60.0, away));
    assert_eq!(counts(&ev), [4], "its burst again, and none for the way it came unseen");
    let node = ev.output().space[1].translation;
    assert!(ev.particles().drawn(0).iter().all(|d| d.position.distance(node) < 1.5));
}

#[test]
fn a_death_sub_emitter_plays_once_though_it_loops() {
    let mut avatar = fixture();
    let mut child = system(2, 3.0, 0.2, &[]);
    child.system.insert("looping".to_string(), Serialized::Bool(true));
    child.system.insert("lengthInSec".to_string(), Serialized::Float(0.3));
    let mut parent = system(1, 2.0, 0.1, &[2]);
    let Some(Serialized::Struct(subs)) = parent.system.get_mut("SubModule") else { unreachable!() };
    let Some(Serialized::Array(subs)) = subs.get_mut("subEmitters") else { unreachable!() };
    let Serialized::Struct(sub) = &mut subs[0] else { unreachable!() };
    sub.insert("type".to_string(), Serialized::Int(2));
    avatar.model.particle_systems = vec![parent, child];
    let mut ev = Evaluator::new(&avatar).unwrap();
    let mut most = 0;
    for _ in 0..30 {
        ev.evaluate(&input(1.0 / 60.0, Transform::IDENTITY));
        most = most.max(counts(&ev)[1]);
    }
    assert_eq!(most, 6, "three at each of the two deaths");
    for _ in 0..60 {
        ev.evaluate(&input(1.0 / 60.0, Transform::IDENTITY));
        assert_eq!(counts(&ev), [0, 0], "and none again");
    }
}

#[test]
fn a_burst_repeating_faster_than_a_step_ends_the_step() {
    let mut avatar = fixture();
    let mut p = system(1, 0.0, 5.0, &[]);
    p.system.insert("simulationSpeed".to_string(), Serialized::Float(1e7));
    p.system.insert("lengthInSec".to_string(), Serialized::Float(1e9));
    let Some(Serialized::Struct(emission)) = p.system.get_mut("EmissionModule") else { unreachable!() };
    let Some(Serialized::Array(bursts)) = emission.get_mut("m_Bursts") else { unreachable!() };
    let Serialized::Struct(burst) = &mut bursts[0] else { unreachable!() };
    burst.insert("cycleCount".to_string(), Serialized::Int(0));
    burst.insert("repeatInterval".to_string(), Serialized::Float(0.0));
    avatar.model.particle_systems = vec![p];
    let mut ev = Evaluator::new(&avatar).unwrap();
    for _ in 0..10 {
        ev.evaluate(&input(0.1, Transform::IDENTITY));
    }
    assert_eq!(counts(&ev), [0]);
}

#[test]
fn a_burst_cycle_that_emits_nothing_leaves_the_steps_others_to() {
    let mut avatar = fixture();
    let mut p = system(1, 1.0, 5.0, &[]);
    set(&mut p, "InitialModule", vec![("maxNumParticles", Serialized::Int(1))]);
    let Some(Serialized::Struct(emission)) = p.system.get_mut("EmissionModule") else { unreachable!() };
    let Some(Serialized::Array(bursts)) = emission.get_mut("m_Bursts") else { unreachable!() };
    let Serialized::Struct(burst) = &mut bursts[0] else { unreachable!() };
    burst.insert("cycleCount".to_string(), Serialized::Int(0));
    burst.insert("repeatInterval".to_string(), Serialized::Float(0.001));
    burst.insert("probability".to_string(), Serialized::Float(0.1));
    avatar.model.particle_systems = vec![p];
    let mut ev = Evaluator::new(&avatar).unwrap();
    ev.evaluate(&input(0.2, Transform::IDENTITY));
    assert_eq!(counts(&ev), [1]);
}

#[test]
fn a_renderer_says_how_long_and_large_its_billboards_draw() {
    let mut avatar = fixture();
    let mut p = system(1, 1.0, 5.0, &[]);
    p.renderer.insert("m_RenderMode".to_string(), Serialized::Int(1));
    for (name, value) in [("m_LengthScale", 3.0), ("m_VelocityScale", 0.25), ("m_MaxParticleSize", 0.125)] {
        p.renderer.insert(name.to_string(), Serialized::Float(value));
    }
    avatar.model.particle_systems = vec![p];
    let look = Evaluator::new(&avatar).unwrap().particles().look(0);
    assert_eq!((look.mode, look.length_scale, look.speed_scale, look.max_size), (RenderMode::Stretch, 3.0, 0.25, 0.125));
}

#[test]
fn a_billboard_limited_to_no_share_of_the_view_draws_nothing() {
    for (mode, share, drawn) in [(0, 0.0, RenderMode::None), (0, 0.5, RenderMode::Billboard), (4, 0.0, RenderMode::Mesh)] {
        let mut avatar = fixture();
        let mut p = system(1, 1.0, 5.0, &[]);
        p.renderer.insert("m_RenderMode".to_string(), Serialized::Int(mode));
        p.renderer.insert("m_MaxParticleSize".to_string(), Serialized::Float(share));
        avatar.model.particle_systems = vec![p];
        assert_eq!(Evaluator::new(&avatar).unwrap().particles().look(0).mode, drawn);
    }
}
