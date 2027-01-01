//! The core's frame evaluation: its reference run is deterministic, and dynamics reach the next frame's animator.

mod reference;

use std::path::Path;

use avatar_core::animator::motion::Target;
use avatar_core::evaluate::{Animated, Evaluator, Input};
use avatar_core::physbones::{Toucher, Transform};
use glam::{Quat, Vec3};

fn fixture() -> avatar_core::Avatar {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    avatar_core::read(&std::fs::read(root.join("fixtures/unity-synthetic.glb")).unwrap()).unwrap()
}

fn input(dt: f32) -> Input<'static> {
    Input { dt, root: Transform::IDENTITY, poses: &[], held: &[], senders: &[], hands: &[], sockets: &[] }
}

#[test]
fn host_inputs_are_visible_before_the_graph_advances() {
    use avatar_core::model::{Parameter, ParameterValue};
    let mut avatar = fixture();
    avatar.model.parameters.insert(0, Parameter { name: "VRMode".into(), default: ParameterValue::Int(0), synced: false, saved: false });
    let mut ev = Evaluator::new(&avatar).unwrap();
    ev.set_builtin("VRMode", 1.0);
    ev.evaluate(&input(0.0));
    assert_eq!(ev.animator().get("VRMode"), Some(1.0));
    assert!(ev.animator().states().iter().all(|s| s.current_time == 0.0 && s.next.is_none()));
}

#[test]
fn two_reference_runs_are_identical() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/reference/fixture-animator");
    let avatar = fixture();
    let a = reference::run::run(&avatar, &dir, Some(1200));
    let b = reference::run::run(&avatar, &dir, Some(1200));
    assert_eq!(a.tips.lines().count(), b.tips.lines().count());
    assert!(a == b, "two runs differ");
    assert!(a.tips.lines().count() >= 1200 * 13, "{} tip samples", a.tips.lines().count());
    for key in ["\tlocal:", "\tactive:", "\tshape:", "\tmat:", "\tslot:"] {
        assert!(a.output.contains(key), "the output logs no {key}");
    }
    assert!(a.parameters.lines().count() > 100 && a.states.lines().count() > 10);
}

#[test]
fn a_grab_reaches_the_animator_after_its_frame() {
    let avatar = fixture();
    let (c, name) = avatar
        .model
        .physbones
        .iter()
        .enumerate()
        .find_map(|(i, p)| p.parameter.clone().filter(|_| p.grabbing.allow_self).map(|n| (i, n)))
        .expect("the fixture has a grabbable PhysBone with a parameter");
    let mut ev = Evaluator::new(&avatar).unwrap();
    let key = format!("{name}_IsGrabbed");
    assert!(ev.animator().get(&key).is_some(), "the animator declares {key}");
    ev.evaluate(&input(0.0));
    ev.evaluate(&input(1.0 / 60.0));
    assert_eq!(ev.animator().get(&key), Some(0.0));
    let tip = ev.physbones().bones(c).last().unwrap();
    let at = ev.output().space[tip].translation;
    assert!(ev.grab(c, tip, at, Toucher::Wearer));
    ev.evaluate(&input(1.0 / 60.0));
    assert_eq!(ev.animator().get(&key), Some(1.0));
}

/// The animator and the dynamics keep their own clocks: a frame on which the animator does not advance still steps the
/// PhysBones by the input's `dt`, and the animator's state is the same as with no time passed.
#[test]
fn physbones_step_on_a_frame_the_animator_does_not_advance() {
    let avatar = fixture();
    let run = |dt: f32, animator_dt: f32| {
        let mut ev = Evaluator::new(&avatar).unwrap();
        ev.evaluate_clocked(&input(dt), animator_dt);
        let states: Vec<_> = ev.animator().states().iter().map(|s| (s.current.clone(), s.current_time)).collect();
        (ev.output().locals.clone(), states)
    };
    let still = run(0.0, 0.0);
    let stepped = run(1.0 / 60.0, 0.0);
    let animated = run(1.0 / 60.0, 1.0 / 60.0);
    assert_eq!(still.1, stepped.1, "the animator advanced on a frame it was given no time");
    assert_ne!(still.1, animated.1, "the animator's states show no time passing");
    let moved = still.0.iter().zip(&stepped.0).filter(|(a, b)| a != b).count();
    assert!(moved > 0, "no PhysBone stepped on a frame with dynamics time");
}

/// The root's motion in the world swings a chain in the avatar's root space, and the output carries it.
#[test]
fn moving_the_root_swings_a_chain() {
    let avatar = fixture();
    let mut ev = Evaluator::new(&avatar).unwrap();
    ev.evaluate(&input(0.0));
    let rest = ev.output().space.clone();
    let mut swing = 0.0f32;
    for k in 1..=30 {
        let root = Transform { translation: glam::Vec3::new(0.0, 0.0, k as f32 * 0.05), ..Transform::IDENTITY };
        ev.evaluate(&Input { root, ..input(1.0 / 60.0) });
        for n in ev.physbones().bones(0).skip(1) {
            swing = swing.max((ev.output().space[n].translation - rest[n].translation).length());
        }
    }
    assert!(swing > 1e-3, "the chain swung {swing} m");
}

/// Another avatar's hands, as its own evaluator places them and given as host input, push a chain that allows others
/// and none that refuses them; the avatar's own hand and finger are the descriptor's.
#[test]
fn another_avatars_hands_push_what_allows_others() {
    let mut base = fixture();
    let tail = base.model.physbones.iter().position(|p| p.parameter.as_deref() == Some("Tail")).unwrap();
    base.model.physbones[tail].radius.value = 0.03;
    let run = |allow_others: bool, hands: &[avatar_core::physbones::HandCollider]| -> Vec<glam::Vec3> {
        let mut avatar = base.clone();
        avatar.model.physbones[tail].collision = avatar_core::model::Permission { allow_self: true, allow_others };
        let mut ev = Evaluator::new(&avatar).unwrap();
        let tip = ev.physbones().bones(tail).last().unwrap();
        (0..40)
            .map(|k| {
                ev.evaluate(&Input { hands: if k < 10 { &[] } else { hands }, ..input(if k == 0 { 0.0 } else { 1.0 / 60.0 }) });
                ev.output().space[tip].translation
            })
            .collect()
    };
    let free = run(true, &[]);
    let mut other = Evaluator::new(&base).unwrap();
    let mut step = |root: glam::Vec3, dt: f32| {
        other.evaluate(&Input { root: Transform { translation: root, ..Transform::IDENTITY }, ..input(dt) });
        other.hands(1)
    };
    step(glam::Vec3::ZERO, 0.0);
    let mut hand = vec![];
    for _ in 0..10 {
        hand = step(glam::Vec3::ZERO, 1.0 / 60.0);
    }
    assert_eq!(hand.len(), 2, "the fixture's left hand and index finger");
    let shift = free[10] - hand[0].at.point(hand[0].position) + glam::Vec3::new(0.06, 0.0, 0.0);
    let hands = step(shift, 1.0 / 60.0);
    let moved = |a: &[glam::Vec3], b: &[glam::Vec3]| a.iter().zip(b).map(|(x, y)| x.distance(*y)).fold(0.0f32, f32::max);
    let pushed = moved(&free, &run(true, &hands));
    assert!(pushed > 0.01, "a hand that the chain allows moved its tip {pushed} m");
    assert!(run(false, &[]) == run(false, &hands), "a hand that the chain refuses moved its tip");
}

/// A pose a host's animation writes over a stopped chain's bones, beyond what the core's animator would, is the pose they
/// stand in and, once the chain is on again, its rest.
#[test]
fn a_pose_written_over_a_stopped_chain_is_its_rest_when_it_returns() {
    let mut avatar = fixture();
    let c = 0;
    avatar.model.physbones[c].gravity.value = 0.0;
    avatar.model.physbones[c].reset_when_disabled = false;
    let mut ev = Evaluator::new(&avatar).unwrap();
    ev.evaluate(&input(0.0));
    let mut locals = ev.output().locals.clone();
    let active = vec![true; locals.len()];
    let bone = ev.physbones().bones(c).nth(1).unwrap();
    let turned = Transform { rotation: glam::Quat::from_rotation_x(0.3) * locals[bone].rotation, ..locals[bone] };
    let mut frame = |on: bool, locals: &[Transform], written: &[usize]| {
        let mut flags = vec![true; avatar.model.physbones.len()];
        flags[c] = on;
        let written: Vec<bool> = (0..locals.len()).map(|n| written.contains(&n)).collect();
        ev.evaluate_animated(&input(1.0 / 60.0), &Animated { locals, active: &active, physbones: &flags, fields: &[], written: &written }).locals[bone].rotation
    };
    frame(true, &locals, &[]);
    let stopped = frame(false, &locals, &[]);
    locals[bone] = turned;
    assert!(frame(false, &locals, &[]).angle_between(stopped) < 1e-5, "a pose nothing wrote reached the stopped chain");
    assert!(frame(false, &locals, &[bone]).angle_between(turned.rotation) < 1e-5, "a written pose did not reach the stopped chain");
    assert!(frame(false, &locals, &[]).angle_between(turned.rotation) < 1e-5, "the chain dropped the written pose a frame later");
    let returned = (0..60).map(|_| frame(true, &locals, &[])).last().unwrap();
    assert!(returned.angle_between(turned.rotation) < 1e-3, "the chain returned to rest {} rad from the written pose", returned.angle_between(turned.rotation));
}

/// An animated chain that hung while it was off still rests on the pose the host gives its bones once it is back on.
#[test]
fn an_animated_chain_back_on_follows_the_hosts_poses() {
    let mut avatar = fixture();
    let c = 0;
    avatar.model.physbones[c].gravity.value = 0.0;
    avatar.model.physbones[c].reset_when_disabled = false;
    avatar.model.physbones[c].is_animated = true;
    let mut ev = Evaluator::new(&avatar).unwrap();
    ev.evaluate(&input(0.0));
    let (locals, space) = (ev.output().locals.clone(), ev.output().space.clone());
    let active = vec![true; locals.len()];
    let bone = ev.physbones().bones(c).next().unwrap();
    assert!(!ev.physbones().animates(bone), "the fixture's controller poses the chain's root");
    let mut frame = |on: bool, turn: f32| {
        let mut flags = vec![true; avatar.model.physbones.len()];
        flags[c] = on;
        let poses = [(bone, Transform { rotation: glam::Quat::from_rotation_x(turn) * space[bone].rotation, ..space[bone] })];
        let animated = Animated { locals: &locals, active: &active, physbones: &flags, fields: &[], written: &vec![false; locals.len()] };
        ev.evaluate_animated(&Input { poses: &poses, ..input(1.0 / 60.0) }, &animated).space[bone].rotation
    };
    for k in 0..30 {
        frame(!(10..20).contains(&k), 0.0);
    }
    let turned = (0..120).map(|_| frame(true, 0.3)).last().unwrap();
    let off = turned.angle_between(glam::Quat::from_rotation_x(0.3) * space[bone].rotation);
    assert!(off < 1e-2, "the chain's root stands {off} rad from the pose the host turned it to");
}

/// A chain that returns between a 120 Hz host's steps is drawn from the pose animation then has it in, not the one it left.
#[test]
fn a_chain_back_on_between_steps_is_drawn_from_its_current_pose() {
    let mut avatar = fixture();
    let c = 0;
    avatar.model.physbones[c].gravity.value = 0.0;
    avatar.model.physbones[c].reset_when_disabled = true;
    let mut ev = Evaluator::new(&avatar).unwrap();
    ev.evaluate(&input(0.0));
    let mut locals = ev.output().locals.clone();
    let active = vec![true; locals.len()];
    let bone = ev.physbones().bones(c).nth(1).unwrap();
    let mut frame = |on: bool, locals: &[Transform]| {
        let mut flags = vec![true; avatar.model.physbones.len()];
        flags[c] = on;
        ev.evaluate_animated(&input(1.0 / 120.0), &Animated { locals, active: &active, physbones: &flags, fields: &[], written: &vec![false; locals.len()] }).locals[bone].rotation
    };
    (0..9).for_each(|_| drop(frame(true, &locals)));
    (0..10).for_each(|_| drop(frame(false, &locals)));
    locals[bone].rotation = glam::Quat::from_rotation_x(0.3) * locals[bone].rotation;
    (0..10).for_each(|_| drop(frame(false, &locals)));
    for k in 0..6 {
        let off = frame(true, &locals).angle_between(locals[bone].rotation);
        assert!(off < 1e-2, "{off} rad from its pose {k} frames after it came on");
    }
}

/// A chain posed by a hand is where it was posed after it has been switched off and on again.
#[test]
fn a_posed_chain_returns_where_it_was_posed() {
    let mut avatar = fixture();
    let c = avatar.model.physbones.iter().position(|p| p.parameter.as_deref() == Some("Tail")).unwrap();
    avatar.model.physbones[c].reset_when_disabled = false;
    avatar.model.physbones[c].posing.allow_self = true;
    for rate in [60.0, 120.0] {
        let mut ev = Evaluator::new(&avatar).unwrap();
        ev.evaluate(&input(0.0));
        let rest = ev.output().locals.clone();
        let active = vec![true; rest.len()];
        let bones: Vec<usize> = ev.physbones().bones(c).collect();
        let tip = *bones.last().unwrap();
        let frame = |ev: &mut Evaluator, on: bool| {
            let mut flags = vec![true; avatar.model.physbones.len()];
            flags[c] = on;
            ev.evaluate_animated(&input(1.0 / rate), &Animated { locals: &rest, active: &active, physbones: &flags, fields: &[], written: &vec![false; rest.len()] }).space.clone()
        };
        let at = frame(&mut ev, true)[tip].translation;
        assert!(ev.grab(c, tip, at, Toucher::Wearer));
        ev.hold(c, at + glam::Vec3::new(0.1, 0.1, 0.0));
        (0..60).for_each(|_| drop(frame(&mut ev, true)));
        ev.release(c, true, Toucher::Wearer);
        let posed = (0..60).map(|_| frame(&mut ev, true)).last().unwrap();
        assert!(ev.physbones().parameters(c).is_posed && posed[tip].translation.distance(at) > 0.03, "the chain was not posed");
        for _ in 0..2 {
            (0..3).for_each(|_| drop(frame(&mut ev, false)));
            for k in 0..60 {
                let back = frame(&mut ev, true);
                for &n in &bones {
                    let off = back[n].translation.distance(posed[n].translation);
                    assert!(off < 1e-3, "at {rate} Hz node {n} is {off} m from where it was posed {k} frames after it came on");
                }
            }
        }
    }
}

/// A PhysBone disabled mid-swing leaves the bones it posed where its last step put them, as Unity leaves a transform
/// nothing writes, and goes back to its animated pose only when it resets on disable.
#[test]
fn a_disabled_chain_holds_its_last_pose() {
    let base = fixture();
    let c = 0;
    let run = |reset_when_disabled: bool| {
        let mut avatar = base.clone();
        avatar.model.physbones[c].reset_when_disabled = reset_when_disabled;
        let mut ev = Evaluator::new(&avatar).unwrap();
        ev.evaluate(&input(0.0));
        let rest = ev.output().locals.clone();
        let bones: Vec<usize> = ev.physbones().bones(c).collect();
        let mut flags = vec![true; avatar.model.physbones.len()];
        let active = vec![true; rest.len()];
        let root = |k: usize| Transform { translation: glam::Vec3::new(0.0, 0.0, k.min(20) as f32 * 0.05), ..Transform::IDENTITY };
        let frame = |ev: &mut Evaluator, k: usize, flags: &[bool]| {
            let animated = Animated { locals: &rest, active: &active, physbones: flags, fields: &[], written: &vec![false; rest.len()] };
            ev.evaluate_animated(&Input { root: root(k), ..input(1.0 / 60.0) }, &animated).locals.clone()
        };
        let mut last = vec![];
        for k in 1..=10 {
            last = frame(&mut ev, k, &flags);
        }
        flags[c] = false;
        let after: Vec<_> = (11..=40).map(|k| frame(&mut ev, k, &flags)).collect();
        (bones, rest, last, after)
    };
    let near = |a: &Transform, b: &Transform| a.translation.distance(b.translation) < 1e-6 && a.rotation.angle_between(b.rotation) < 1e-5;
    let (bones, rest, last, after) = run(false);
    let swung = bones.iter().skip(1).any(|&n| !near(&last[n], &rest[n]));
    assert!(swung, "the chain did not swing before it was disabled");
    for (k, locals) in after.iter().enumerate() {
        for &n in &bones {
            assert!(near(&locals[n], &last[n]), "node {n} moved {k} frames after its chain was disabled: {:?} to {:?}", last[n], locals[n]);
        }
    }
    let (bones, rest, _, after) = run(true);
    for &n in &bones {
        assert!(near(&after[29][n], &rest[n]), "node {n} kept its swing through a reset on disable");
    }
}

/// The probe's clip freezes a position and a parent constraint that have followed a hand for a second: each holds where
/// it stood in the world from then on, while its source and the avatar's root move.
#[test]
fn a_constraint_a_clip_freezes_holds_its_last_solved_pose() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let avatar = avatar_core::read(&std::fs::read(root.join("fixtures/unity-dynamics.glb")).unwrap()).unwrap();
    let names = avatar.gltf["nodes"].as_array().unwrap();
    let node = |name: &str| names.iter().position(|n| n["name"] == name).unwrap();
    let (hand, parent) = (node("LeftHand"), node("Constraints"));
    for (name, turns) in [("Position freeze keep", false), ("Parent freeze keep", true)] {
        let mut ev = Evaluator::new(&avatar).unwrap();
        let target = node(name);
        let constraint = ev.constraints().model().iter().position(|c| c.target.0 as usize == target).unwrap();
        let rest = ev.output().locals[target].translation;
        let mut solved = ev.output().locals[target];
        let mut frozen: Option<Transform> = None;
        let mut held = 0;
        for k in 0..120 {
            let t = k as f32 / 60.0;
            let at = Transform { translation: Vec3::new(0.3 * t, 1.0 + 0.2 * t, 0.1), rotation: Quat::from_rotation_y(0.4 * t), scale: Vec3::ONE };
            let root = Transform { translation: Vec3::new(0.0, 0.0, 0.5 * t), rotation: Quat::from_rotation_y(0.3 * t), scale: Vec3::ONE };
            ev.evaluate(&Input { root, poses: &[(hand, at)], ..input(1.0 / 60.0) });
            let (local, world) = (ev.output().locals[target], root.mul(&ev.output().space[target]));
            if !ev.constraints().model()[constraint].freeze_to_world {
                (solved, frozen) = (local, None);
                continue;
            }
            let hold = *frozen.get_or_insert_with(|| {
                assert!(k > 1, "the clip freezes {name} before it has solved");
                assert!((solved.translation - rest).length() > 0.1, "{name} has not followed the hand");
                root.mul(&ev.output().space[parent]).mul(&solved)
            });
            assert!((world.translation - hold.translation).length() < 1e-4, "{name}, frame {k}: {:?}, frozen at {:?}", world.translation, hold.translation);
            assert!(!turns || world.rotation.angle_between(hold.rotation) < 2e-3, "{name}, frame {k}: turned from where it froze");
            held += 1;
        }
        assert!(held > 30, "{name} froze for {held} frames");
    }
}

/// The probe's clip switching a position constraint on while it otherwise freezes it, its parent at `scale`
/// while it is on and the clip writing `x` to the target, if given: the target's rest, then whether the
/// constraint was on and the target's local position, by frame.
fn switched(scale: Vec3, x: Option<f32>) -> (Vec3, Vec<(bool, Vec3)>) {
    use avatar_core::model::{Axis, Binding, NodeIndex, TransformProperty};
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/unity-dynamics.glb");
    let mut avatar = avatar_core::read(&std::fs::read(path).unwrap()).unwrap();
    let names = avatar.gltf["nodes"].as_array().unwrap();
    let node = |name: &str| names.iter().position(|n| n["name"] == name).unwrap();
    let (hand, parent, target) = (node("LeftHand"), node("Constraints"), node("Position freeze keep"));
    let constraint = avatar.model.constraints.iter().position(|c| c.target.0 as usize == target).unwrap();
    let freezes = |b: &Binding| matches!(b, Binding::Constraint { index, field } if index.0 as usize == constraint && field == "FreezeToWorld");
    let clip = avatar.model.clips.iter_mut().find(|c| c.curves.iter().any(|c| freezes(&c.binding))).unwrap();
    let curve = clip.curves.iter_mut().find(|c| freezes(&c.binding)).unwrap();
    if let Binding::Constraint { field, .. } = &mut curve.binding {
        *field = "m_Enabled".into();
    }
    if let Some(x) = x {
        let mut bound = curve.clone();
        bound.binding = Binding::Transform { node: NodeIndex(target as u32), property: TransformProperty::Translation, component: Axis::X };
        bound.curve.keys.truncate(1);
        bound.curve.keys[0].value = x;
        clip.curves.push(bound);
    }
    let mut ev = Evaluator::new(&avatar).unwrap();
    let rest = ev.output().locals[target].translation;
    let mut on = false;
    let frames = (0..170)
        .map(|k| {
            let t = k as f32 / 60.0;
            let hand = (hand, Transform { translation: Vec3::new(0.3 * t, 1.0 + 0.2 * t, 0.1), ..Transform::IDENTITY });
            let parent = (parent, Transform { translation: Vec3::new(0.0, 0.1 * t, 0.0), scale: if on { scale } else { Vec3::ONE }, ..Transform::IDENTITY });
            ev.evaluate(&Input { poses: &[hand, parent], ..input(1.0 / 60.0) });
            on = ev.constraints().model()[constraint].enabled;
            (on, ev.output().locals[target].translation)
        })
        .collect();
    (rest, frames)
}

#[test]
fn a_constraint_switched_off_leaves_its_target_where_it_solved() {
    let (rest, frames) = switched(Vec3::ONE, None);
    let last = frames.iter().rposition(|f| f.0).unwrap();
    let solved = frames[last].1;
    assert!(solved.distance(rest) > 0.1, "the constraint never moved its target");
    assert!(frames.len() - last > 10, "the constraint stayed on");
    assert!(frames[last..].iter().all(|f| f.1 == solved), "the target left {solved}: {:?}", &frames[last..]);
}

#[test]
fn a_clip_writes_over_the_pose_a_constraint_left() {
    let (_, frames) = switched(Vec3::ONE, Some(-0.7));
    let last = frames.iter().rposition(|f| f.0).unwrap();
    assert!((frames[last].1.x + 0.7).abs() > 0.1, "the constraint never moved its target");
    assert!(frames[last + 1..].iter().all(|f| f.1.x == -0.7), "{:?}", &frames[last..]);
}

/// A chain that rests on its bones' animated poses would take its own swing for one.
#[test]
fn a_chain_swings_the_same_under_a_constraint_that_is_off() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/unity-dynamics.glb");
    let mut avatar = avatar_core::read(&std::fs::read(path).unwrap()).unwrap();
    avatar.model.physbones.truncate(1);
    avatar.model.physbones[0].is_animated = true;
    avatar.model.constraints.truncate(1);
    let bones: Vec<usize> = avatar_core::physbones::PhysBones::new(&avatar).unwrap().bones(0).collect();
    avatar.model.constraints[0].target.0 = bones[1] as u32;
    avatar.model.constraints[0].enabled = false;
    let swing = |avatar: &avatar_core::Avatar| {
        let mut ev = Evaluator::new(avatar).unwrap();
        for k in 0..90 {
            let root = Transform { translation: Vec3::new(0.0, 0.0, 0.05 * k as f32), ..Transform::IDENTITY };
            ev.evaluate(&Input { root, ..input(1.0 / 60.0) });
        }
        let rest = Evaluator::new(avatar).unwrap().output().locals[bones[1]].rotation;
        (ev.output().locals[bones[1]].rotation, rest)
    };
    let (constrained, rest) = swing(&avatar);
    assert!(constrained.angle_between(rest) > 0.01, "the chain did not swing");
    avatar.model.constraints.clear();
    assert_eq!(constrained, swing(&avatar).0);
}

#[test]
fn a_target_solved_under_a_parent_scaled_to_zero_returns() {
    let (rest, frames) = switched(Vec3::ZERO, None);
    assert!(frames.iter().any(|f| f.0 && !f.1.is_finite()), "no solve under the scaled parent");
    assert_eq!(frames.last(), Some(&(false, rest)));
}

#[test]
fn a_renderer_draws_only_under_active_ancestors() {
    let base = fixture();
    let parents = Evaluator::new(&base).unwrap().parents().to_vec();
    let (r, ancestor) = base
        .model
        .renderers
        .iter()
        .enumerate()
        .find_map(|(r, x)| parents[x.node.0 as usize].map(|p| (r, p)))
        .expect("a renderer below another node");
    let mut e = Evaluator::new(&base).unwrap();
    e.evaluate(&input(0.0));
    let mut hidden = base.clone();
    hidden.model.nodes[ancestor].active = false;
    let mut h = Evaluator::new(&hidden).unwrap();
    h.evaluate(&input(0.0));
    assert!(e.shown(r), "the renderer draws under active nodes");
    assert!(!h.shown(r), "a renderer below an inactive node does not draw");
}

#[test]
fn tracked_contacts_replace_one_side_for_self_and_others() {
    let mut avatar = fixture();
    let r = &mut avatar.model.contacts.receivers[0];
    r.collision_tags = vec!["Finger".into()];
    let node = r.node.0 as usize;
    let mut ev = Evaluator::new(&avatar).unwrap();
    let dt = 1.0 / 60.0;
    ev.evaluate(&input(dt));
    let descriptor = ev.body_senders(7);
    assert!(descriptor.iter().any(|s| s.tags == ["Head"]));
    assert!(descriptor.iter().any(|s| s.tags == ["Hand", "HandL"]));
    let at = ev.output().space[node].translation;
    let far = at + glam::Vec3::X;
    ev.track_hand(false, &[(far, far, 0.03), (at, at, 0.01)]);
    let peer = ev.body_senders(7);
    let index = peer.iter().find(|s| s.tags.iter().any(|t| t == "Finger")).unwrap();
    assert_eq!(index.tags, ["FingerIndex", "FingerIndexL", "Finger", "FingerL"]);
    assert_eq!(index.at.translation, at);
    assert_eq!(peer.len(), descriptor.len());
    assert!(peer.iter().all(|s| s.owner == Toucher::Other && s.id >> 32 == 7));
    for _ in 0..3 {
        ev.evaluate(&input(dt));
    }
    assert_eq!(ev.animator().get("Proximity"), Some(1.0));
    ev.track_hand(false, &[]);
    ev.evaluate(&Input { senders: &peer, ..input(dt) });
    ev.evaluate(&Input { senders: &peer, ..input(dt) });
    assert_eq!(ev.animator().get("Proximity"), Some(0.0), "self only");
    let r = &mut avatar.model.contacts.receivers[0];
    r.allow_self = false;
    r.allow_others = true;
    let mut visitor = Evaluator::new(&avatar).unwrap();
    visitor.evaluate(&input(0.0));
    for _ in 0..3 {
        visitor.evaluate(&Input { senders: &peer, ..input(dt) });
    }
    assert_eq!(visitor.animator().get("Proximity"), Some(1.0), "others only");
    assert_eq!(ev.body_senders(7).iter().map(|s| s.id).collect::<Vec<_>>(), descriptor.iter().map(|s| s.id).collect::<Vec<_>>());
}

/// A clip's property reaches every material its renderer draws, one a clip swaps in included, and no other renderer's.
#[test]
fn clipped_properties_follow_a_renderer_and_its_swaps() {
    use avatar_core::model::{clipped_properties, Binding, MaterialIndex, SlotCurve, SlotKey};
    let mut model = fixture().model;
    let node = model.renderers[0].node;
    let mut clip = model.clips.iter().find(|c| !c.curves.is_empty()).unwrap().clone();
    clip.curves.truncate(1);
    clip.curves[0].binding = Binding::MaterialProperty { node, property: "_Tint.r".into() };
    clip.slot_curves = vec![SlotCurve { renderer: node, slot: 0, keys: vec![SlotKey { time: 0.0, material: MaterialIndex(1) }] }];
    model.clips = vec![clip];
    model.renderers.truncate(2);
    model.renderers[0].materials = vec![MaterialIndex(0)];
    model.renderers[1].materials = vec![MaterialIndex(2)];
    let clipped = clipped_properties(&model);
    assert_eq!((0..clipped.len()).filter(|i| clipped[*i].contains("_Tint")).collect::<Vec<_>>(), [0, 1]);
}

#[test]
fn a_blendshape_past_its_ends_draws_at_them() {
    use avatar_core::model::Binding;
    for (scale, end) in [(1000.0, 100.0), (-1000.0, 0.0)] {
        let mut avatar = fixture();
        let curves = avatar.model.clips.iter_mut().flat_map(|c| &mut c.curves);
        for key in curves.filter(|c| matches!(c.binding, Binding::BlendShape { .. })).flat_map(|c| &mut c.curve.keys) {
            key.value *= scale;
        }
        let mut ev = Evaluator::new(&avatar).unwrap();
        let (mut past, mut drawn) = (false, vec![]);
        for _ in 0..120 {
            ev.evaluate(&input(1.0 / 60.0));
            let shapes = ev.animator().targets().iter().zip(ev.animator().values()).filter(|(t, _)| matches!(t, Target::BlendShape(..)));
            past |= shapes.into_iter().any(|(_, v)| (v - end) * scale > 0.0);
            drawn.extend(ev.output().blendshapes.iter().map(|(.., w)| *w));
        }
        assert!(past, "no clip holds a weight past {end}");
        assert!(drawn.contains(&end) && drawn.iter().all(|w| (0.0..=100.0).contains(w)), "drawn past {end}");
    }
}
