//! Particle systems: emission, lifetime, world-space simulation, birth sub-emitters, activation and the properties
//! clips animate.

use std::collections::BTreeMap;
use std::path::Path;

use avatar_core::evaluate::{Evaluator, Input};
use avatar_core::model::{AnimationCurve, Binding, Curve, Keyframe, LayerContent, NodeIndex, ParticleSystem, PlayableLayerType, Serialized, WeightedMode};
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

#[test]
fn the_root_scale_is_not_read() {
    let mut avatar = fixture();
    avatar.model.particle_systems = vec![system(1, 3.0, 5.0, &[])];
    let run = |scale: f32| {
        let mut ev = Evaluator::new(&avatar).unwrap();
        let root = Transform { translation: Vec3::new(1.0, 0.0, 0.0), rotation: Quat::from_rotation_y(0.3), scale: Vec3::splat(scale) };
        for _ in 0..10 {
            ev.evaluate(&input(1.0 / 60.0, root));
        }
        ev.particles().drawn(0)
    };
    let (a, b) = (run(1.0), run(2.0));
    assert!(a.iter().zip(&b).all(|(a, b)| a.position.distance(b.position) < 1e-5 && a.size == b.size), "{a:?} {b:?}");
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
