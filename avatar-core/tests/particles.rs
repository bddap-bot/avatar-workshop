//! Particle systems: emission, lifetime, world-space simulation, birth sub-emitters and activation.

use std::collections::BTreeMap;
use std::path::Path;

use avatar_core::evaluate::{Evaluator, Input};
use avatar_core::model::{NodeIndex, ParticleSystem, Serialized};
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
