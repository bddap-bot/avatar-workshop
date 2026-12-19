mod reference;

use std::path::Path;

use avatar_core::animator::Animator;
use reference::animator::{Mismatches, Run};

fn fixture() -> avatar_core::Avatar {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    avatar_core::read(&std::fs::read(root.join("fixtures/unity-synthetic.glb")).unwrap()).unwrap()
}

/// Every humanoid bone's local rotation within 0.1° and the hips' position within 1e-4 m of the recording on every
/// compared frame but those `causes` explain.
fn assert_humanoid(rep: &reference::animator::Report, compared: usize, causes: &[&str]) {
    assert!(rep.humanoid.compared >= compared, "{} humanoid samples compared", rep.humanoid.compared);
    let other: Vec<_> = rep.humanoid_causes.keys().filter(|c| !causes.contains(c)).collect();
    assert!(other.is_empty(), "humanoid bones past the bounds by {other:?}: {}", rep.humanoid.summary(20));
}

#[test]
fn fixture_follows_the_reference() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/reference/fixture-animator");
    let rep = Run::new(&dir, fixture()).run(None);
    assert_humanoid(&rep, 100_000, &["tracked"]);
    assert!(rep.frames > 4900, "{} frames", rep.frames);
    assert_eq!(rep.parameters.wrong, 0, "parameters: {}", rep.parameters.summary(20));
    assert_eq!(rep.states.wrong, 0, "states: {}", rep.states.summary(20));
    assert_eq!(rep.values.wrong, 0, "values: {}", rep.values.summary(20));
    let controls = rep.controls(&dir);
    assert!(controls.len() >= 9 && controls.iter().all(|c| c.1), "{controls:?}");
    let builtins = rep.builtins(&dir);
    assert!(builtins.len() == 15 && builtins.iter().all(|c| c.1), "{builtins:?}");
    // Only the transform components the animator binds are scored.
    assert!(rep.values.compared > 1_250_000, "{} values compared", rep.values.compared);
    assert!(rep.clocks.compared > 150_000, "{} state times compared", rep.clocks.compared);
    assert_eq!(rep.clock_bits_differ, 0, "state times not the recorded bits");
    assert!(rep.bindings.compared > 400_000, "{} bindings compared", rep.bindings.compared);
    for kind in ["muscle:", "constraint:", "sender:", "receiver:"] {
        assert!(rep.seen.keys().any(|k| k.starts_with(kind)), "no {kind} binding was compared");
    }
    assert_eq!(rep.clocks.wrong, 0, "state times: {}", rep.clocks.summary(20));
    assert_eq!(rep.bindings.wrong, 0, "bindings: {}", rep.bindings.summary(20));
}

/// The composition probe plays one composition of the human stream at a time. Nothing differs from the reference
/// while a case plays; the frames on which playables and layers change weight between cases are not yet exact.
#[test]
fn each_humanoid_composition_follows_its_reference_trace() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = root.join("fixtures/reference/human-animator");
    let avatar = avatar_core::read(&std::fs::read(root.join("fixtures/unity-human.glb")).unwrap()).unwrap();
    let rep = Run::new(&dir, avatar).run(None);
    assert_humanoid(&rep, 400_000, &[]);
    assert_eq!(rep.parameters.wrong, 0, "parameters: {}", rep.parameters.summary(20));
    assert_eq!(rep.states.wrong, 0, "states: {}", rep.states.summary(20));
    assert_eq!(rep.values.wrong, 0, "values: {}", rep.values.summary(20));
    assert_eq!(rep.clocks.wrong, 0, "state times: {}", rep.clocks.summary(20));
    assert!(rep.bindings.compared > 2_400_000, "{} bindings compared", rep.bindings.compared);
    let steps = reference::animator::steps(&dir);
    let cases: Vec<_> = steps.iter().filter(|s| s.label.starts_with("case ")).collect();
    assert_eq!(cases.len(), 116, "58 cases, each unmirrored and mirrored");
    for s in cases {
        let wrong: Vec<_> = rep.bindings.samples.range((s.frame + 1, String::new())..(s.frame + s.frames, String::new())).map(|w| w.0).collect();
        assert!(wrong.is_empty(), "{} differs at frames {wrong:?}", s.label);
    }
    assert!(rep.bindings.wrong <= 134, "bindings: {}", rep.bindings.summary(20));
}

/// The rotation probe turns the body and the IK goals about all three axes, one clip and root-motion setting at a
/// time, in Base and Action at full and partial weight. Every case follows the reference.
#[test]
fn each_humanoid_rotation_follows_its_reference_trace() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = root.join("fixtures/reference/rotation-animator");
    let avatar = avatar_core::read(&std::fs::read(root.join("fixtures/unity-rotation.glb")).unwrap()).unwrap();
    let rep = Run::new(&dir, avatar).run(None);
    assert_humanoid(&rep, 340_000, &[]);
    assert_eq!(rep.parameters.wrong, 0, "parameters: {}", rep.parameters.summary(20));
    assert_eq!(rep.states.wrong, 0, "states: {}", rep.states.summary(20));
    assert_eq!(rep.values.wrong, 0, "values: {}", rep.values.summary(20));
    assert_eq!(rep.clocks.wrong, 0, "state times: {}", rep.clocks.summary(20));
    assert!(rep.bindings.compared > 1_900_000, "{} bindings compared", rep.bindings.compared);
    let steps = reference::animator::steps(&dir);
    let cases: Vec<_> = steps.iter().filter(|s| s.label.starts_with("case ")).collect();
    assert_eq!(cases.len(), 96, "48 cases, each unmirrored and mirrored");
    assert_eq!(rep.bindings.wrong, 0, "bindings: {}", rep.bindings.summary(20));
}

/// The Loop Pose drift probe plays a looping walk under Loop Pose whose body ends turned from its start by 10, 45 or
/// 120 degrees about X, Y, Z, the X-Y diagonal or the diagonal of all three, with its rotation baked or not and based
/// upon body orientation or the original, in Base at full weight and Action at partial weight, unmirrored and
/// mirrored. Every case follows the reference.
#[test]
fn each_loop_pose_drift_follows_its_reference_trace() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = root.join("fixtures/reference/loopdrift-animator");
    let avatar = avatar_core::read(&std::fs::read(root.join("fixtures/unity-loopdrift.glb")).unwrap()).unwrap();
    let rep = Run::new(&dir, avatar).run(None);
    assert_humanoid(&rep, 850_000, &[]);
    assert_eq!(rep.parameters.wrong, 0, "parameters: {}", rep.parameters.summary(20));
    assert_eq!(rep.states.wrong, 0, "states: {}", rep.states.summary(20));
    assert_eq!(rep.values.wrong, 0, "values: {}", rep.values.summary(20));
    assert_eq!(rep.clocks.wrong, 0, "state times: {}", rep.clocks.summary(20));
    assert!(rep.bindings.compared > 4_900_000, "{} bindings compared", rep.bindings.compared);
    let steps = reference::animator::steps(&dir);
    assert_eq!(steps.iter().filter(|s| s.label.starts_with("case ")).count(), 240, "120 cases, each unmirrored and mirrored");
    assert_eq!(rep.bindings.wrong, 0, "bindings: {}", rep.bindings.summary(20));
}

/// The Feet height basis probe plays looping humanoid clips whose height is based upon Feet, turned by 10, 45 or 120
/// degrees about X, Y, Z or all three, as a walk over five cycles and as a zero-length pose, with Loop Pose on and off,
/// in Base at full weight and Action at partial weight, unmirrored and mirrored, each with its height left unbaked
/// beside the same clip with its height baked.
#[test]
fn each_feet_height_basis_follows_its_reference_trace() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = root.join("fixtures/reference/feet-animator");
    let avatar = avatar_core::read(&std::fs::read(root.join("fixtures/unity-feet.glb")).unwrap()).unwrap();
    let rep = Run::new(&dir, avatar).run(None);
    assert_humanoid(&rep, 1_370_000, &[]);
    assert_eq!(rep.parameters.wrong, 0, "parameters: {}", rep.parameters.summary(20));
    assert_eq!(rep.states.wrong, 0, "states: {}", rep.states.summary(20));
    assert_eq!(rep.values.wrong, 0, "values: {}", rep.values.summary(20));
    assert_eq!(rep.clocks.wrong, 0, "state times: {}", rep.clocks.summary(20));
    assert!(rep.bindings.compared > 7_900_000, "{} bindings compared", rep.bindings.compared);
    let steps = reference::animator::steps(&dir);
    assert_eq!(steps.iter().filter(|s| s.label.starts_with("case ")).count(), 384, "192 cases, each unmirrored and mirrored");
    assert_eq!(rep.bindings.wrong, 0, "bindings: {}", rep.bindings.summary(20));
}

/// The blend duration probe plays one blend tree at a time; the core keeps every state's time and every value,
/// released zero-length children of 2D trees, the frame each case's tree still shows as it returns to the empty state,
/// and the first tree without write defaults starting from what the trees before it last wrote included.
#[test]
fn each_blend_tree_follows_its_reference_trace() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = root.join("fixtures/reference/blend-animator");
    let avatar = avatar_core::read(&std::fs::read(root.join("fixtures/unity-blend.glb")).unwrap()).unwrap();
    let rep = Run::new(&dir, avatar).run(None);
    assert_humanoid(&rep, 280_000, &[]);
    assert_eq!(rep.parameters.wrong, 0, "parameters: {}", rep.parameters.summary(20));
    assert_eq!(rep.states.wrong, 0, "states: {}", rep.states.summary(20));
    assert!(rep.clocks.compared > 170_000, "{} state times compared", rep.clocks.compared);
    let steps = reference::animator::steps(&dir);
    assert_eq!(steps.iter().filter(|s| s.label.starts_with("case ")).count(), 78);
    assert_eq!(rep.clocks.wrong, 0, "state times: {}", rep.clocks.summary(20));
    assert!(rep.values.compared > 1_900_000, "{} values compared", rep.values.compared);
    assert_eq!(rep.values.wrong, 0, "values: {}", rep.values.summary(20));
}

/// The write-defaults layering probe plays one composition of write defaults across layers at a time. Every value
/// follows the reference, the first layer's toggle that Unity resets a frame late, while a later layer sits in a state
/// with neither a motion nor write defaults, included.
#[test]
fn each_write_defaults_layering_follows_its_reference_trace() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = root.join("fixtures/reference/layering-animator");
    let avatar = avatar_core::read(&std::fs::read(root.join("fixtures/unity-layering.glb")).unwrap()).unwrap();
    let rep = Run::new(&dir, avatar).run(None);
    assert_humanoid(&rep, 100_000, &[]);
    assert_eq!(rep.parameters.wrong, 0, "parameters: {}", rep.parameters.summary(20));
    assert_eq!(rep.states.wrong, 0, "states: {}", rep.states.summary(20));
    assert!(rep.clocks.compared > 110_000, "{} state times compared", rep.clocks.compared);
    assert_eq!(rep.clocks.wrong, 0, "state times: {}", rep.clocks.summary(20));
    let steps = reference::animator::steps(&dir);
    let cases: Vec<_> = steps.iter().filter(|s| s.label.starts_with("case ")).collect();
    assert_eq!(cases.len(), 29);
    assert!(rep.values.compared > 770_000, "{} values compared", rep.values.compared);
    assert_eq!(rep.values.wrong, 0, "values: {}", rep.values.summary(20));
}

/// The clip sample-time probe plays identity clips, whose value is the time Unity sampled them at, at every length,
/// speed, container and entry frame at once. State times and values are held to Unity's bits.
#[test]
fn each_clip_sample_time_follows_its_reference_trace() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = root.join("fixtures/reference/sampletime-animator");
    let avatar = avatar_core::read(&std::fs::read(root.join("fixtures/unity-sampletime.glb")).unwrap()).unwrap();
    let rep = Run::new(&dir, avatar).run(None);
    assert_humanoid(&rep, 69_000, &[]);
    assert_eq!(rep.parameters.wrong, 0, "parameters: {}", rep.parameters.summary(20));
    assert_eq!(rep.states.wrong, 0, "states: {}", rep.states.summary(20));
    assert!(rep.clocks.compared > 660_000, "{} state times compared", rep.clocks.compared);
    assert_eq!(rep.clocks.wrong, 0, "state times: {}", rep.clocks.summary(20));
    assert_eq!(rep.clock_bits_differ, 0, "state times not the recorded bits");
    assert!(rep.values.compared > 1_700_000, "{} values compared", rep.values.compared);
    assert_eq!(rep.values.wrong, 0, "values: {}", rep.values.summary(20));
    assert_eq!(rep.worst_value, 0.0, "values not the recorded bits");
}

/// The dense clip probe plays clips keyed on, between and off their frame grid, with high-quality curves and
/// without: a low-quality curve whose keys all lie on the grid is sampled on its frames and linearly between them.
#[test]
fn each_dense_clip_follows_its_reference_trace() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = root.join("fixtures/reference/dense-animator");
    let avatar = avatar_core::read(&std::fs::read(root.join("fixtures/unity-dense.glb")).unwrap()).unwrap();
    assert!(avatar.model.clips.iter().filter(|c| !c.high_quality_curve).count() >= 32);
    let rep = Run::new(&dir, avatar).run(None);
    assert_humanoid(&rep, 680_000, &[]);
    assert_eq!(rep.parameters.wrong, 0, "parameters: {}", rep.parameters.summary(20));
    assert_eq!(rep.states.wrong, 0, "states: {}", rep.states.summary(20));
    assert_eq!(rep.clocks.wrong, 0, "state times: {}", rep.clocks.summary(20));
    assert!(rep.values.compared > 4_000_000, "{} values compared", rep.values.compared);
    assert_eq!(rep.values.wrong, 0, "values: {}", rep.values.summary(20));
    assert!(rep.bindings.compared > 3_000_000, "{} bindings compared", rep.bindings.compared);
    assert_eq!(rep.bindings.wrong, 0, "bindings: {}", rep.bindings.summary(20));
}

/// The crossfade probe crossfades an additive humanoid layer between states with additive reference poses, whose
/// body rotation offsets lie in either hemisphere, over fixed and normalised durations and interrupted midway, with a
/// generic property one side writes, after walks played mirrored and unmirrored, their time driven by a parameter at
/// several values or by their own clock. Parameters, states, state times and pose bindings follow the reference. Each
/// case's wrong values are held to today's counts, zero where the core already has the rule; the core does not yet add
/// a generic property only one side of the fade writes as Unity does.
#[test]
fn each_additive_crossfade_and_scrubbed_mirror_follows_its_reference_trace() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = root.join("fixtures/reference/crossfade-animator");
    let avatar = avatar_core::read(&std::fs::read(root.join("fixtures/unity-crossfade.glb")).unwrap()).unwrap();
    let rep = Run::new(&dir, avatar).run(None);
    assert_humanoid(&rep, 100_000, &["animator"]);
    assert_eq!(rep.parameters.wrong, 0, "parameters: {}", rep.parameters.summary(20));
    assert_eq!(rep.states.wrong, 0, "states: {}", rep.states.summary(20));
    assert_eq!(rep.clocks.wrong, 0, "state times: {}", rep.clocks.summary(20));
    assert!(rep.clocks.compared > 60_000, "{} state times compared", rep.clocks.compared);
    assert!(rep.values.compared > 700_000, "{} values compared", rep.values.compared);
    assert!(rep.bindings.compared > 600_000, "{} bindings compared", rep.bindings.compared);
    assert_eq!(rep.bindings.wrong, 0, "pose bindings: {}", rep.bindings.summary(20));
    // (case label, wrong value samples) at most, in case order.
    let held: [(&str, usize); 29] = [
        ("scrub mirrored loop own_clock", 0),
        ("scrub mirrored loop time_0", 0),
        ("scrub mirrored loop time_25", 0),
        ("scrub mirrored loop time_60", 0),
        ("scrub mirrored loop time_100", 0),
        ("scrub mirrored loop time_ramp", 0),
        ("scrub mirrored once own_clock", 0),
        ("scrub mirrored once time_0", 0),
        ("scrub mirrored once time_25", 0),
        ("scrub mirrored once time_60", 0),
        ("scrub mirrored once time_100", 0),
        ("scrub mirrored once time_ramp", 0),
        ("scrub unmirrored loop own_clock", 0),
        ("scrub unmirrored loop time_0", 0),
        ("scrub unmirrored loop time_25", 0),
        ("scrub unmirrored loop time_ramp", 0),
        ("crossfade same fixed", 0),
        ("crossfade other fixed", 0),
        ("crossfade negative_alike fixed", 0),
        ("crossfade negative_pair fixed", 0),
        ("crossfade same normalized", 0),
        ("crossfade other normalized", 0),
        ("crossfade negative_alike normalized", 0),
        ("crossfade negative_pair normalized", 0),
        ("crossfade same fixed interrupted", 0),
        ("crossfade other fixed interrupted", 0),
        ("crossfade other normalized interrupted", 0),
        ("generic source only", 150),
        ("generic destination only", 150),
    ];
    let steps = reference::animator::steps(&dir);
    let cases: Vec<_> = steps.iter().filter(|s| s.label.starts_with("case ")).collect();
    assert_eq!(cases.len(), held.len());
    for (s, (name, values)) in cases.iter().zip(held) {
        assert!(s.label.ends_with(&format!(" {name}")) || s.label.contains(&format!(" {name} source;")), "{} is not {name}", s.label);
        let wrong = |samples: &std::collections::BTreeSet<(usize, String)>| samples.range((s.frame, String::new())..(s.frame + s.frames, String::new())).count();
        assert!(wrong(&rep.values.samples) <= values, "{}: {} wrong values", s.label, wrong(&rep.values.samples));
    }
}

/// A clip may hold its body rotation as a quaternion far from unit length, which Unity reads as its direction alone: an
/// additive layer's crossfade into it blends the turn, not the lengths. Scaling the body rotation curves of the
/// crossfade probe's destination clips leaves its pose bindings on the reference.
#[test]
fn an_additive_crossfade_reads_a_body_rotation_by_its_direction() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = root.join("fixtures/reference/crossfade-animator");
    let mut avatar = avatar_core::read(&std::fs::read(root.join("fixtures/unity-crossfade.glb")).unwrap()).unwrap();
    let mut scaled = 0;
    for c in avatar.model.clips.iter_mut().filter(|c| c.name.starts_with("Destination ")).flat_map(|c| c.curves.iter_mut()) {
        if matches!(&c.binding, avatar_core::model::Binding::Muscle { name } if name.starts_with("RootQ.")) {
            scaled += 1;
            for k in &mut c.curve.keys {
                k.value *= 100.0;
                k.in_tangent *= 100.0;
                k.out_tangent *= 100.0;
            }
        }
    }
    assert!(scaled >= 8, "{scaled} body rotation curves");
    let rep = Run::new(&dir, avatar).run(None);
    assert!(rep.bindings.compared > 600_000, "{} bindings compared", rep.bindings.compared);
    assert_eq!(rep.bindings.wrong, 0, "pose bindings: {}", rep.bindings.summary(20));
}

/// The curve probe samples clips through Unity's clip playable beside `AnimationCurve.Evaluate`, at identity curves of
/// the sample-time probe's lengths and at random curves of every span; both match to the bit.
#[test]
fn each_curve_sample_follows_its_reference_trace() {
    use avatar_core::model::{AnimationCurve, Keyframe, WeightedMode};
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/reference/curves");
    let curves: Vec<(bool, AnimationCurve)> = reference::text(&dir.join("curves.tsv"))
        .lines()
        .map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            let keys = f[2..]
                .iter()
                .map(|k| {
                    let v: Vec<f32> = k.split(',').map(|x| x.parse().unwrap()).collect();
                    Keyframe { time: v[0], value: v[1], in_tangent: v[2], out_tangent: v[3], in_weight: 1.0 / 3.0, out_weight: 1.0 / 3.0, weighted_mode: WeightedMode::None }
                })
                .collect();
            (f[1] == "loop", AnimationCurve { keys })
        })
        .collect();
    assert_eq!(curves.len(), 88);
    let (mut compared, mut clip_wrong, mut evaluate_wrong) = (0, Vec::new(), Vec::new());
    for l in reference::text(&dir.join("samples.tsv")).lines().skip(1) {
        let f: Vec<&str> = l.split('\t').collect();
        let (c, t, clip, evaluate): (usize, f32, f32, f32) = (f[0].parse().unwrap(), f[1].parse().unwrap(), f[2].parse().unwrap(), f[3].parse().unwrap());
        let (looping, curve) = &curves[c];
        let length = curve.keys.last().unwrap().time;
        compared += 1;
        let got = curve.evaluate(avatar_core::curve::clip_time(t, length, *looping));
        if got.to_bits() != clip.to_bits() {
            clip_wrong.push((c, t, got, clip));
        }
        if curve.evaluate(t).to_bits() != evaluate.to_bits() {
            evaluate_wrong.push((c, t, curve.evaluate(t), evaluate));
        }
    }
    assert_eq!(compared, 35_200);
    assert!(clip_wrong.is_empty(), "{} clip samples differ: {:?}", clip_wrong.len(), &clip_wrong[..clip_wrong.len().min(10)]);
    assert!(evaluate_wrong.is_empty(), "{} evaluations differ: {:?}", evaluate_wrong.len(), &evaluate_wrong[..evaluate_wrong.len().min(10)]);
}

/// A copy of the fixture's recording with one of its files rewritten.
fn edited_recording(name: &str, file: &str, edit: impl Fn(&str) -> bool) -> std::path::PathBuf {
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/reference/fixture-animator");
    let to = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::create_dir_all(&to).unwrap();
    for e in std::fs::read_dir(&from).unwrap() {
        let e = e.unwrap();
        std::fs::copy(e.path(), to.join(e.file_name())).unwrap();
    }
    let text = reference::text(&from.join(file));
    let kept: Vec<&str> = text.lines().filter(|l| edit(l)).collect();
    std::fs::write(to.join(file), kept.join("\n") + "\n").unwrap();
    to
}

#[test]
#[should_panic(expected = "no state times at frame 500")]
fn a_recording_missing_a_frames_state_times_fails() {
    let dir = edited_recording("clocks", "clocks.tsv", |l| !l.starts_with("500\t"));
    Run::new(&dir, fixture()).run(None);
}

#[test]
#[should_panic(expected = "no scripted inputs at frame 500")]
fn a_recording_missing_a_frames_inputs_fails() {
    let dir = edited_recording("inputs", "inputs.tsv", |l| !l.starts_with("500\t"));
    Run::new(&dir, fixture()).run(None);
}

#[test]
fn an_input_keeps_a_name_with_tabs_line_breaks_and_equals_signs() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("input-names");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("inputs.tsv"), "7\t0,0,0,0,0,0,1\t-\tA\\tB\\nC\\\\D=E=0.5\tPlain=1\n8\t-\t-\n").unwrap();
    let inputs = reference::animator::inputs(&dir);
    assert_eq!(inputs[&7], vec![("A\tB\nC\\D=E".to_string(), 0.5), ("Plain".to_string(), 1.0)]);
    assert!(inputs[&8].is_empty());
}

#[test]
#[should_panic(expected = "no value of the curve binding")]
fn a_recording_missing_a_binding_fails() {
    let dir = edited_recording("binding", "values.tsv", |l| !l.contains("\tsender:Probe#0:m_Enabled\t"));
    Run::new(&dir, fixture()).run(None);
}

/// Each semantic with the recorded keys that exercise it in the fixture's trace: every key must be compared with
/// the reference every frame, stay right, and take at least two values in the reference, so a semantic the recording
/// never drives cannot pass. A key starting with `=` is a state that stays put, only compared.
const SEMANTICS: &[(&str, &[&str])] = &[
    ("saved parameter", &["Hat"]),
    ("synced parameter", &["Smile"]),
    ("unsaved, unsynced parameter", &["Hue"]),
    (
        "built-in parameters",
        &["GestureLeft", "Viseme", "VelocityZ", "Upright", "Grounded", "Seated"],
    ),
    ("base playable", &["0:0:Locomotion"]),
    ("additive playable, which leaves the humanoid pose alone", &["=1:0:Breathe", "=muscle:Chest Front-Back"]),
    ("sitting playable", &["2:0:Sit", "playable:2"]),
    ("gesture playable", &["5:0:LeftHand", "5:1:RightHand"]),
    ("action playable", &["6:0:Action", "playable:6"]),
    ("fx playable", &["7:0:Hat"]),
    ("crossfade, fixed duration", &["7:0:Hat", "active:Hat"]),
    ("crossfade, normalized duration", &["7:1:Outfit"]),
    ("transition offset and exit time", &["7:8:Wave", "0:0:Locomotion"]),
    ("interruption source, ordered interruption", &["7:9:Gestures"]),
    ("sub-machine entry and exit", &["0:0:Locomotion"]),
    ("trigger parameter", &["7:23:Trigger"]),
    ("synced layer", &["7:14:HatSync", "xform:Orbs/Sync"]),
    ("transform mask", &["xform:Orbs/Unmasked"]),
    ("additive layer", &["=7:12:Additive", "xform:Orbs/Puppet"]),
    ("write defaults on and off", &["shape:Body:Smile", "shape:Body:Fist"]),
    ("blend tree, simple 1D", &["shape:Body:Smile"]),
    ("blend tree, simple directional 2D", &["shape:Body:LeanUp", "xform:Orbs/Puppet"]),
    ("blend tree, freeform directional and cartesian 2D", &["xform:Orbs/Free"]),
    ("blend tree, direct", &["shape:Body:Fist", "shape:Body:Open", "shape:Body:Point", "shape:Body:Victory"]),
    ("clip sampling and rotation curves", &["xform:Orbs/Bob", "xform:Orbs/Spin", "xform:Orbs/Pulse", "xform:Orbs/Scrub"]),
    ("curve binding: node active", &["active:Hat"]),
    ("curve binding: renderer enabled", &["enabled:Orbs/Sync", "enabled:Orbs/Rotation"]),
    ("curve binding: blend shape", &["shape:Body:vrc.v_aa"]),
    ("curve binding: material property", &["mat:Body:_Color"]),
    ("curve binding: material slot", &["slot:Body:0"]),
    ("curve binding: animator parameter", &["curve:7:Driven"]),
    ("curve binding: humanoid muscle", &["muscle:Left Upper Leg Front-Back", "muscle:Right Upper Leg Front-Back"]),
    ("mirror parameter", &["Flip", "muscle:Left Arm Down-Up", "muscle:Right Arm Down-Up", "muscle:Spine Twist Left-Right"]),
    ("clip mirror, combined with the state's", &["Flip", "muscle:Left Arm Down-Up", "muscle:Spine Twist Left-Right"]),
    ("clip cycle offset", &["muscle:Left Upper Leg Front-Back", "muscle:Right Upper Leg Front-Back"]),
    ("additive reference pose", &["=7:12:Additive", "xform:Orbs/Puppet"]),
    ("humanoid layer mask", &["muscle:Left Arm Down-Up", "muscle:Spine Front-Back"]),
    (
        "root motion: loop pose, baked rotation and height, the feet basis, both offsets, unbaked XZ",
        &["muscle:RootQ.y", "muscle:RootQ.w", "muscle:RootT.y"],
    ),
    ("root motion: an unbaked centre-of-mass height under the sitting playable", &["muscle:RootT.y", "playable:2"]),
    (
        "curve binding: constraint field",
        &["constraint:Probe#0:GlobalWeight", "constraint:Probe#0:Sources.source0.Weight", "constraint:Probe#0:PositionOffset.x"],
    ),
    ("curve binding: contact sender field", &["sender:Probe#0:m_Enabled"]),
    ("curve binding: contact receiver field", &["receiver:Probe#0:minVelocity", "receiver:Probe#0:allowSelf"]),
    ("driver: set", &["Setter"]),
    ("driver: add", &["Counter"]),
    ("driver: random", &["Rand", "Chance"]),
    ("driver: copy with range", &["Copied"]),
    ("driver: local only", &["Local"]),
    ("tracking control", &["tracking:head", "tracking:leftHand", "tracking:rightHand", "tracking:hip"]),
    ("locomotion control", &["locomotion:disabled"]),
    ("playable layer control", &["playable:2", "playable:6"]),
    ("animator layer control", &["weight:7:16:Bob"]),
    ("temporary pose space", &["view"]),
];

#[test]
fn each_semantic_follows_its_reference_trace() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/reference/fixture-animator");
    let rep = Run::new(&dir, fixture()).run(None);
    let wrong = |k: &str| [&rep.parameters, &rep.states, &rep.values, &rep.bindings].iter().any(|m| m.keys.contains_key(k));
    let mut problems = Vec::new();
    for (name, keys) in SEMANTICS {
        for key in *keys {
            let (key, varies) = key.strip_prefix('=').map_or((*key, true), |k| (k, false));
            match rep.seen.get(key) {
                None => problems.push(format!("{name}: {key} was never compared")),
                Some(values) if varies && values.len() < 2 => problems.push(format!("{name}: {key} never varies in the reference")),
                Some(_) if wrong(key) => problems.push(format!("{name}: {key} differs from the reference")),
                Some(_) => {}
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// A direct tree's weight parameter below zero plays its leaf at weight zero: it adds nothing, as the reference's
/// frame-time smoothing shows the frame a timer restarts, but still writes, as a ramp ending a hair below zero shows.
#[test]
fn a_negative_direct_weight_plays_its_leaf_at_zero() {
    use avatar_core::animator::motion::{leaves, Leaf};
    use avatar_core::model::{BlendAlgorithm, BlendTree, ChildDirect, ClipIndex, Motion};
    let child = |p: &str, c: u32| ChildDirect { motion: Some(Motion::Clip(ClipIndex(c))), direct_blend_parameter: p.into(), time_scale: 1.0, cycle_offset: 0.0, mirror: false };
    let tree = Motion::BlendTree(Box::new(BlendTree {
        name: String::new(),
        algorithm: BlendAlgorithm::Direct { normalized_blend_values: false, children: vec![child("a", 0), child("b", 1)] },
    }));
    let param = |n: &str| if n == "a" { -163.0 } else { 0.5 };
    let mut out = Vec::new();
    leaves(&tree, &param, Leaf { clip: 0, weight: 1.0, time_scale: 1.0, cycle_offset: 0.0, direct: false, id: 0, mirror: false, gate: 1.0, branch: 0 }, &mut out);
    assert_eq!(out.iter().map(|l| (l.clip, l.weight)).collect::<Vec<_>>(), vec![(0, 0.0), (1, 0.5)]);
}

fn wave(local: bool) -> Animator {
    let mut a = Animator::new(&fixture());
    a.set_builtin("IsLocal", local as u8 as f32);
    a.set("Wave", 1.0);
    for _ in 0..30 {
        a.step(1.0 / 60.0);
    }
    a
}

#[test]
fn local_only_drivers_run_for_the_wearer_alone() {
    let (worn, remote) = (wave(true), wave(false));
    assert_eq!((worn.get("Setter"), worn.get("Local")), (Some(1.0), Some(1.0)));
    assert_eq!((remote.get("Setter"), remote.get("Local")), (Some(1.0), Some(0.0)));
}

/// Sitting enters a pose space with a fixed delay of 0.2 s, which the SDK waits out and the emulator then waits again.
/// The fixture's recordings enter it at graph times 57.48 s and 70.23 s and move the view 24 and 25 frames later: the
/// SDK compares Unity's clock rounded to single precision, which from the second entry falls short of 0.2 s after 12
/// frames.
#[test]
fn a_fixed_pose_space_delay_counts_the_sdk_s_single_precision_clock() {
    let frames_to_view = |entered: usize| {
        let mut a = Animator::new(&fixture());
        let lowered = avatar_core::physbones::Transform { translation: glam::Vec3::new(0.0, -0.5, 0.0), ..avatar_core::physbones::Transform::IDENTITY };
        let mut step = |a: &mut Animator| {
            a.set_head(lowered);
            a.step(1.0 / 60.0);
        };
        for _ in 0..entered {
            step(&mut a);
        }
        let rest = a.view;
        a.set_builtin("Seated", 1.0);
        (0..60).find(|_| {
            step(&mut a);
            a.view != rest
        })
    };
    assert_eq!(frames_to_view(3448), Some(24));
    assert_eq!(frames_to_view(4213), Some(25));
}

#[test]
fn saved_parameters_survive_a_reload() {
    let mut a = Animator::new(&fixture());
    a.set("Hat", 1.0);
    a.set("Hue", 0.9);
    let saved = a.saved();
    assert!(saved.iter().any(|(n, _)| n == "Hat") && !saved.iter().any(|(n, _)| n == "Hue"));
    let mut b = Animator::new(&fixture());
    b.restore(&saved);
    b.restore(&[("Hue".to_string(), 0.9)]);
    assert_eq!((b.get("Hat"), b.get("Hue")), (Some(1.0), Some(0.25)));
}

#[test]
fn an_animated_material_property_defaults_from_the_first_material_declaring_it() {
    use avatar_core::animator::{authored, motion::Target};
    use avatar_core::model::{MaterialIndex, MaterialProperty};
    let mut avatar = fixture();
    let m = &mut avatar.model;
    let mut locked = m.materials[0].clone();
    locked.properties.insert("_Probe".into(), MaterialProperty::Float(1.0));
    locked.declared.remove("_Probe");
    locked.declared.insert("_Tint".into(), MaterialProperty::Color([0.1, 0.2, 0.3, 0.4]));
    let mut open = locked.clone();
    open.declared.insert("_Probe".into(), MaterialProperty::Float(2.0));
    m.materials.extend([locked, open]);
    let n = m.materials.len();
    m.renderers[0].materials = vec![MaterialIndex(n as u32 - 2), MaterialIndex(n as u32 - 1)];
    let node = m.renderers[0].node.0;
    let value = |avatar: &avatar_core::Avatar, prop: &str| authored(avatar, &Target::MaterialProperty(node, prop.into()));
    assert_eq!(value(&avatar, "_Probe"), 2.0);
    assert_eq!(value(&avatar, "_Tint.b"), 0.3);
    assert_eq!(value(&avatar, "_Unknown"), 0.0);
    avatar.model.materials[n - 2].declared.insert("_Probe".into(), MaterialProperty::Float(1.0));
    assert_eq!(value(&avatar, "_Probe"), 1.0);
}

fn constant(binding: avatar_core::model::Binding, value: f32) -> avatar_core::model::Curve {
    use avatar_core::model::{AnimationCurve, Curve, Keyframe, WeightedMode};
    let key = Keyframe { time: 0.0, value, in_tangent: 0.0, out_tangent: 0.0, in_weight: 1.0 / 3.0, out_weight: 1.0 / 3.0, weighted_mode: WeightedMode::None };
    Curve { binding, curve: AnimationCurve { keys: vec![key] } }
}

fn muscle(name: &str, value: f32) -> avatar_core::model::Curve {
    constant(avatar_core::model::Binding::Muscle { name: name.into() }, value)
}

fn blend_shape(name: &str, value: f32) -> avatar_core::model::Curve {
    constant(avatar_core::model::Binding::BlendShape { node: avatar_core::model::NodeIndex(BODY), name: name.into() }, value)
}

/// The fixture's face mesh.
const BODY: u32 = 75;

fn clip_mut<'a>(avatar: &'a mut avatar_core::Avatar, name: &str) -> &'a mut avatar_core::model::Clip {
    avatar.model.clips.iter_mut().find(|c| c.name == name).unwrap()
}

fn value(a: &Animator, name: &str) -> f32 {
    target_value(a, avatar_core::animator::motion::Target::Muscle(name.into()))
}

fn shape(a: &Animator, name: &str) -> f32 {
    target_value(a, avatar_core::animator::motion::Target::BlendShape(BODY, name.into()))
}

fn target_value(a: &Animator, t: avatar_core::animator::motion::Target) -> f32 {
    a.values()[a.targets().iter().position(|x| *x == t).unwrap()]
}

/// The fixture with left finger bones, whose base pose bends the index and ring fingers the gesture layer's clips
/// leave alone or set.
fn fingered() -> avatar_core::Avatar {
    use avatar_core::model::{HumanBodyBone, HumanBone};
    let mut avatar = fixture();
    let hand = avatar.model.humanoid.bones[&HumanBodyBone::LeftHand].node;
    for b in [HumanBodyBone::LeftIndexProximal, HumanBodyBone::LeftMiddleProximal, HumanBodyBone::LeftRingProximal] {
        avatar.model.humanoid.bones.insert(b, HumanBone { node: hand, limit: None, collider_pose: None });
    }
    clip_mut(&mut avatar, "Stand").curves.extend([muscle("LeftHand.Index.1 Stretched", 0.5), muscle("LeftHand.Ring.1 Stretched", 0.5)]);
    avatar
}

fn run(a: &mut Animator, frames: usize) {
    for _ in 0..frames {
        a.step(1.0 / 60.0);
    }
}

/// A humanoid clip is a whole pose: when the gesture layer's clips have curves for the index and middle fingers
/// alone, its open hand rests the ring finger over the base layer's bend.
#[test]
fn a_humanoid_clip_writes_a_whole_pose() {
    let mut avatar = fingered();
    for clip in ["LeftOpen", "LeftFist", "RightOpen", "RightFist"] {
        clip_mut(&mut avatar, clip).curves.retain(|c| matches!(&c.binding, avatar_core::model::Binding::Muscle { name } if name.contains("Index.1") || name.contains("Middle.1")));
    }
    let mut a = Animator::new(&avatar);
    run(&mut a, 10);
    assert_eq!((value(&a, "LeftHand.Index.1 Stretched"), value(&a, "LeftHand.Ring.1 Stretched")), (1.0, 0.0));
}

/// A controller's human pose is whole: while its right hand's layer plays a humanoid clip, its left hand's layer
/// playing a clip with no muscle curves rests the left fingers, over the gesture beneath and by the controller's
/// playable weight, as a corpus recording's FX hand layers show. A controller whose layers all stand in states playing
/// no humanoid clip leaves them be.
#[test]
fn a_controller_rests_the_muscles_no_layer_poses() {
    use avatar_core::model::{Behaviour, BehaviourIndex, BodyPart, ClipIndex, ControlledLayer, LayerContent, Motion, PlayableLayerType};
    let mut avatar = fingered();
    let mut faces = avatar.model.clips.iter().find(|c| c.name == "Empty").unwrap().clone();
    faces.curves = vec![blend_shape("Smile", 1.0)];
    avatar.model.clips.push(faces);
    let faces = Some(Motion::Clip(ClipIndex(avatar.model.clips.len() as u32 - 1)));
    let mut fx = avatar.model.layers[&PlayableLayerType::Gesture].clone();
    fx.mask.as_mut().unwrap().body_parts = [BodyPart::LeftFingers, BodyPart::RightFingers].into();
    let hands = |fx: &mut avatar_core::model::PlayableLayer, layers: usize, states: &[&str]| {
        for layer in &mut fx.controller.as_mut().unwrap().layers[..layers] {
            let LayerContent::StateMachine { state_machine } = &mut layer.content else { panic!() };
            state_machine.states.iter_mut().filter(|s| states.contains(&s.name.as_str())).for_each(|s| s.motion = faces.clone());
        }
    };
    let left_index = |avatar: &avatar_core::Avatar| {
        let mut a = Animator::new(avatar);
        run(&mut a, 10);
        value(&a, "LeftHand.Index.1 Stretched")
    };
    assert_eq!(left_index(&avatar), 1.0);
    let mut posing = fx.clone();
    hands(&mut posing, 1, &["Open", "Fist"]);
    let mut silent = fx;
    hands(&mut silent, 2, &["Open"]);
    avatar.model.layers.insert(PlayableLayerType::Fx, silent);
    assert_eq!(left_index(&avatar), 1.0);
    avatar.model.layers.insert(PlayableLayerType::Fx, posing);
    assert_eq!(left_index(&avatar), 0.0);
    avatar.model.behaviours.push(Behaviour::PlayableLayerControl { layer: ControlledLayer::Fx, goal_weight: 0.5, blend_duration: 0.0 });
    let half = BehaviourIndex(avatar.model.behaviours.len() as u32 - 1);
    let base = avatar.model.layers.get_mut(&PlayableLayerType::Base).unwrap();
    let LayerContent::StateMachine { state_machine } = &mut base.controller.as_mut().unwrap().layers[0].content else { panic!() };
    state_machine.states.iter_mut().for_each(|s| s.behaviours.push(half));
    assert_eq!(left_index(&avatar), 0.5);
}

/// A layer covers the muscles its controller binds with what it last wrote while a motionless state writes nothing.
#[test]
fn a_layer_holds_what_a_motionless_state_leaves() {
    let mut avatar = fingered();
    let gesture = avatar.model.layers.get_mut(&avatar_core::model::PlayableLayerType::Gesture).unwrap();
    let avatar_core::model::LayerContent::StateMachine { state_machine } = &mut gesture.controller.as_mut().unwrap().layers[0].content else { panic!() };
    state_machine.states.iter_mut().find(|s| s.name == "Open").unwrap().motion = None;
    let mut a = Animator::new(&avatar);
    a.set_builtin("GestureLeft", 1.0);
    run(&mut a, 30);
    assert_eq!(value(&a, "LeftHand.Index.1 Stretched"), -1.0);
    a.set_builtin("GestureLeft", 0.0);
    run(&mut a, 30);
    assert_eq!(value(&a, "LeftHand.Index.1 Stretched"), -1.0);
}

#[test]
fn body_and_goal_rotations_rest_at_the_identity_and_stay_unit() {
    use avatar_core::animator::{authored, motion::Target};
    let mut avatar = fixture();
    for (n, w) in [("RootQ.w", 1.0), ("LeftFootQ.w", 1.0), ("RootQ.x", 0.0), ("RootT.y", 0.0)] {
        assert_eq!(authored(&avatar, &Target::Muscle(n.into())), w, "{n}");
    }
    clip_mut(&mut avatar, "Stand").curves.extend([muscle("RootQ.x", 0.0), muscle("RootQ.y", 0.0), muscle("RootQ.z", 0.0), muscle("RootQ.w", 0.5)]);
    let mut a = Animator::new(&avatar);
    run(&mut a, 3);
    assert_eq!(value(&a, "RootQ.w"), 1.0);
}

#[test]
fn component_fields_default_to_their_authored_values() {
    use avatar_core::animator::{authored, motion::Target};
    let mut avatar = fixture();
    let m = &mut avatar.model;
    m.constraints[0].weight = 0.7;
    m.constraints[0].sources[0].weight = 0.4;
    m.contacts.receivers[0].enabled = true;
    m.physbones[0].collision = avatar_core::model::Permission { allow_self: true, allow_others: false };
    m.physbones[0].grabbing = avatar_core::model::Permission { allow_self: true, allow_others: true };
    let field = |t: Target| authored(&avatar, &t);
    assert_eq!(field(Target::Constraint(0, "GlobalWeight".into())), 0.7);
    assert_eq!(field(Target::Constraint(0, "Sources.source0.Weight".into())), 0.4);
    assert_eq!(field(Target::ContactReceiver(0, "m_Enabled".into())), 1.0);
    assert_eq!(field(Target::PhysBone(0, "allowCollision".into())), 2.0);
    assert_eq!(field(Target::PhysBone(0, "allowGrabbing".into())), 1.0);
}

/// An additive clip's reference pose subtracts only what the clip itself animates: a reference clip that also moves
/// another node leaves that node alone.
#[test]
fn a_reference_pose_subtracts_only_what_its_clip_animates() {
    use avatar_core::model::{AnimationCurve, Axis, Binding, Curve, Keyframe, NodeIndex, TransformProperty, WeightedMode};
    let plain = fixture();
    let mut wider = fixture();
    let bob = wider.gltf["nodes"].as_array().unwrap().iter().position(|n| n["name"] == "Bob").expect("a Bob node");
    let key = Keyframe { time: 0.0, value: 0.5, in_tangent: 0.0, out_tangent: 0.0, in_weight: 1.0 / 3.0, out_weight: 1.0 / 3.0, weighted_mode: WeightedMode::None };
    let reference = clip_mut(&mut wider, "AdditiveReference");
    reference.curves.push(Curve {
        binding: Binding::Transform { node: NodeIndex(bob as u32), property: TransformProperty::Translation, component: Axis::X },
        curve: AnimationCurve { keys: vec![key] },
    });
    assert!(fixture().model.clips.iter().any(|c| c.additive_reference_pose.is_some()));
    let (mut a, mut b) = (Animator::new(&plain), Animator::new(&wider));
    for _ in 0..120 {
        a.step(1.0 / 60.0);
        b.step(1.0 / 60.0);
        assert_eq!(a.values(), b.values());
    }
}

/// A layer starts in its machine's default state; the entry node's transitions apply only when a transition enters
/// the machine.
#[test]
fn a_layer_starts_in_its_default_state() {
    use avatar_core::model::{Destination, EntryTransition, LayerContent, PlayableLayerType};
    let mut avatar = fixture();
    let gesture = avatar.model.layers.get_mut(&PlayableLayerType::Gesture).unwrap();
    let LayerContent::StateMachine { state_machine } = &mut gesture.controller.as_mut().unwrap().layers[0].content else { panic!() };
    let default = state_machine.default_state.unwrap();
    let other = state_machine.states.iter().find(|s| s.id != default).unwrap();
    let (default_name, other_name) = (state_machine.states.iter().find(|s| s.id == default).unwrap().name.clone(), other.name.clone());
    state_machine.entry_transitions.push(EntryTransition { destination: Destination::State { id: other.id }, conditions: vec![], mute: false, solo: false });
    let mut a = Animator::new(&avatar);
    a.step(1.0 / 60.0);
    let gesture = a.playable_kinds().iter().position(|k| *k == PlayableLayerType::Gesture).unwrap();
    let state = a.states().into_iter().find(|s| s.playable == gesture && s.layer == 0).unwrap().current;
    assert!(state.ends_with(&format!(".{default_name}")), "started in {state}, not {default_name} (the entry node leads to {other_name})");
}

/// A 1D blend weights each end by its own distance, (b - x) / (b - a) and (x - a) / (b - a), which differs from one
/// less the other's weight in its last bits as the parameter nears either end.
#[test]
fn one_dimensional_weights_measure_each_end_by_its_own_distance() {
    use avatar_core::animator::motion::weights_1d;
    let (a, b) = (0.25f32, 1.0f32);
    for x in [b - 2f32.powi(-20), a + 2f32.powi(-20)] {
        let w = weights_1d(&[a, b], x);
        assert_eq!((w[0].unwrap(), w[1].unwrap()), ((b - x) / (b - a), (x - a) / (b - a)), "at {x}");
    }
}

/// A goal a humanoid clip's curves leave at the body sits at its rest offset from the clip's body; a mirrored clip
/// takes the mirror of the other side's offset and turns the goal's frame half a revolution, about Y for a foot.
#[test]
fn an_uncurved_goal_follows_the_body_and_mirrors_with_its_clip() {
    let mut avatar = fixture();
    let walk = clip_mut(&mut avatar, "Walk");
    walk.curves.extend(["LeftFootT.x", "LeftFootT.y", "LeftFootT.z", "LeftFootQ.x", "LeftFootQ.y", "LeftFootQ.z"].map(|n| muscle(n, 0.0)));
    walk.curves.push(muscle("LeftFootQ.w", 1.0));
    let rest = avatar.model.humanoid.rest.as_mut().unwrap();
    rest.left_foot.position[0] = -0.06;
    rest.right_foot.position[0] = 0.07;
    // Stand mirrors its clip, and the Flip parameter mirrors the state, undoing it.
    let standing = |mirrored: bool| {
        let mut a = Animator::new(&avatar);
        a.set("Flip", !mirrored as u8 as f32);
        run(&mut a, 10);
        ["RootT.x", "LeftFootT.x", "LeftFootQ.y", "LeftFootQ.w"].map(|n| value(&a, n))
    };
    let (plain, mirrored) = (standing(false), standing(true));
    assert_eq!(plain[1] - plain[0], -0.06, "{plain:?}");
    assert_eq!((plain[2].abs(), plain[3].abs()), (0.0, 1.0), "{plain:?}");
    assert!((mirrored[1] - mirrored[0] + 0.07).abs() < 1e-6, "{mirrored:?}");
    assert_eq!((mirrored[2].abs(), mirrored[3].abs()), (1.0, 0.0), "{mirrored:?}");
}

fn clip(name: &str, curves: Vec<avatar_core::model::Curve>) -> avatar_core::model::Clip {
    avatar_core::model::Clip { name: name.into(), length: 0.0, sample_rate: 60.0, high_quality_curve: true, looping: false, cycle_offset: 0.0, additive_reference_pose: None, humanoid: None, curves, slot_curves: vec![] }
}

/// Under a write-defaults direct tree, a shape only a 1D tree's end at weight zero writes is left to the layers
/// beneath: a toggle's off end, its other end binding the shape, keeps the radial below it. A transition out of the
/// state starts from that value, the source covering none of it.
#[test]
fn a_direct_trees_unweighted_end_leaves_the_value_beneath() {
    use avatar_core::model::{AnimatorLayer, AnimatorParameter, AnimatorParameterValue, PlayableLayerType};
    let mut avatar = fixture();
    let m = &mut avatar.model;
    let c = m.clips.len() as u32;
    m.clips.extend([clip("Below", vec![blend_shape("AwShape", 42.5)]), clip("Off", vec![blend_shape("AwOther", 0.0)]), clip("On", vec![blend_shape("AwShape", 100.0)])]);
    let state = |id: u32, wd: bool, motion: serde_json::Value, transitions: serde_json::Value| {
        serde_json::json!({"id": id, "name": format!("S{id}"), "speed": 1, "cycleOffset": 0, "mirror": false, "motion": motion, "writeDefaults": wd, "ikOnFeet": false, "behaviours": [], "transitions": transitions})
    };
    let layer = |id: u32, states: Vec<serde_json::Value>| -> AnimatorLayer {
        serde_json::from_value(serde_json::json!({"name": format!("L{id}"), "defaultWeight": 1, "blending": "override", "ikPass": false,
            "content": {"type": "stateMachine", "stateMachine": {"id": id, "name": format!("L{id}"), "states": states, "stateMachines": [], "defaultState": id, "anyStateTransitions": [], "entryTransitions": [], "stateMachineTransitions": [], "behaviours": []}}}))
        .unwrap()
    };
    let toggle = serde_json::json!({"blendTree": {"name": "T", "algorithm": {"type": "direct", "normalizedBlendValues": false, "children": [
        {"motion": {"blendTree": {"name": "Toggle", "algorithm": {"type": "simple1D", "blendParameter": "AwToggle", "children": [
            {"motion": {"clip": c + 1}, "threshold": 0, "timeScale": 1, "cycleOffset": 0, "mirror": false},
            {"motion": {"clip": c + 2}, "threshold": 1, "timeScale": 1, "cycleOffset": 0, "mirror": false}]}}},
         "directBlendParameter": "AwOne", "timeScale": 1, "cycleOffset": 0, "mirror": false}]}}});
    let leave = serde_json::json!([{"destination": {"type": "state", "id": 9102}, "conditions": [{"mode": "if", "parameter": "AwLeave", "threshold": 0}],
        "duration": {"fixed": 0.5}, "offset": 0, "interruptionSource": "none", "orderedInterruption": true, "canTransitionToSelf": false, "mute": false, "solo": false}]);
    let fx = m.layers.get_mut(&PlayableLayerType::Fx).unwrap().controller.as_mut().unwrap();
    for (name, default) in [("AwOne", 1.0), ("AwToggle", 0.0)] {
        fx.parameters.push(AnimatorParameter { name: name.into(), default: AnimatorParameterValue::Float(default) });
    }
    fx.parameters.push(AnimatorParameter { name: "AwLeave".into(), default: AnimatorParameterValue::Bool(false) });
    fx.layers.push(layer(9000, vec![state(9000, false, serde_json::json!({"clip": c}), serde_json::json!([]))]));
    fx.layers.push(layer(9100, vec![state(9100, true, toggle, leave), state(9102, true, serde_json::json!({"clip": c + 1}), serde_json::json!([]))]));
    let mut a = Animator::new(&avatar);
    run(&mut a, 3);
    assert_eq!(shape(&a, "AwShape"), 42.5);
    a.set("AwLeave", 1.0);
    let leaving: Vec<f32> = (0..4).map(|_| {
        run(&mut a, 1);
        shape(&a, "AwShape")
    }).collect();
    assert!(leaving.iter().all(|&v| v > 35.0), "{leaving:?}");
    run(&mut a, 40);
    assert_eq!(shape(&a, "AwShape"), 42.5);
    let mut b = Animator::new(&avatar);
    b.set("AwToggle", 1.0);
    run(&mut b, 3);
    assert_eq!(shape(&b, "AwShape"), 100.0);
}

/// A direct-tree child playing a looping clip starts it from the beginning when its direct weight rises from zero,
/// a negative weight counting as zero, but not when a 1D tree beneath that weight moves onto the clip, whether from
/// children that do not loop or back from another of its children.
#[test]
fn a_direct_leaf_restarts_by_its_direct_weight_alone() {
    use avatar_core::model::{AnimatorParameter, AnimatorParameterValue, AnimationCurve, Binding, Curve, Keyframe, NodeIndex, PlayableLayerType, WeightedMode};
    const LENGTH: f32 = 2.0;
    let ramp = |name: &str, shape: &str| {
        let key = |t: f32| Keyframe { time: t, value: t, in_tangent: 1.0, out_tangent: 1.0, in_weight: 1.0 / 3.0, out_weight: 1.0 / 3.0, weighted_mode: WeightedMode::None };
        let curve = Curve { binding: Binding::BlendShape { node: NodeIndex(BODY), name: shape.into() }, curve: AnimationCurve { keys: vec![key(0.0), key(LENGTH)] } };
        avatar_core::model::Clip { length: LENGTH, looping: true, ..clip(name, vec![curve]) }
    };
    let mut avatar = fixture();
    let m = &mut avatar.model;
    let c = m.clips.len() as u32;
    m.clips.extend([clip("AwRest", vec![blend_shape("AwSwitched", 0.0)]), ramp("AwSwitchedRamp", "AwSwitched"), ramp("AwOtherRamp", "AwSwitched"), ramp("AwGatedRamp", "AwGated")]);
    let child = |clip: u32, threshold: u32| serde_json::json!({"motion": {"clip": clip}, "threshold": threshold, "timeScale": 1, "cycleOffset": 0, "mirror": false});
    let tree = serde_json::json!({"blendTree": {"name": "T", "algorithm": {"type": "direct", "normalizedBlendValues": false, "children": [
        {"motion": {"blendTree": {"name": "Switch", "algorithm": {"type": "simple1D", "blendParameter": "AwSwitch", "children": [child(c, 0), child(c, 1), child(c + 1, 2), child(c + 2, 3), child(c, 4)]}}},
         "directBlendParameter": "AwOne", "timeScale": 1, "cycleOffset": 0, "mirror": false},
        {"motion": {"clip": c + 3}, "directBlendParameter": "AwGate", "timeScale": 1, "cycleOffset": 0, "mirror": false}]}}});
    let state = serde_json::json!({"id": 9400, "name": "S9400", "speed": 1, "cycleOffset": 0, "mirror": false, "motion": tree, "writeDefaults": true, "ikOnFeet": false, "behaviours": [], "transitions": []});
    let fx = m.layers.get_mut(&PlayableLayerType::Fx).unwrap().controller.as_mut().unwrap();
    for (name, default) in [("AwOne", 1.0), ("AwSwitch", 0.0), ("AwGate", -1.0)] {
        fx.parameters.push(AnimatorParameter { name: name.into(), default: AnimatorParameterValue::Float(default) });
    }
    fx.layers.push(base_layer("override", vec![state]));
    let state_time = |a: &Animator| a.states().into_iter().find(|s| s.current.ends_with("S9400")).unwrap().current_time;
    let unrestarted = |a: &Animator| state_time(a).fract() * LENGTH;
    let mut a = Animator::new(&avatar);
    run(&mut a, 90);
    a.set("AwSwitch", 2.0);
    a.set("AwGate", 1.0);
    run(&mut a, 1);
    let (switched, gated) = (shape(&a, "AwSwitched"), shape(&a, "AwGated"));
    assert!((switched - unrestarted(&a)).abs() < 1e-3 && switched > 0.5, "the 1D tree's leaf restarted: {switched}");
    assert!(gated < 0.1, "the direct leaf did not restart from a negative weight: {gated}");
    a.set("AwSwitch", 4.0);
    run(&mut a, 30);
    a.set("AwSwitch", 2.0);
    run(&mut a, 1);
    let back = shape(&a, "AwSwitched");
    assert!((back - unrestarted(&a)).abs() < 1e-3 && back > 0.5, "the 1D tree's leaf restarted on its return: {back}");
}

/// Handed to animation, lip sync stops writing: a viseme shape no controller binds keeps the value lip sync last gave
/// it, and one a controller binds is the animator's.
#[test]
fn lip_sync_handed_to_animation_leaves_its_last_shape() {
    let speak_then_hand_over = |avatar: &avatar_core::Avatar| {
        let mut a = Animator::new(avatar);
        a.set_builtin("Viseme", 10.0);
        run(&mut a, 3);
        assert_eq!(shape(&a, "vrc.v_aa"), 100.0);
        a.tracking[avatar_core::animator::MOUTH] = avatar_core::model::TrackingType::Animation;
        a.set_builtin("Viseme", 0.0);
        run(&mut a, 3);
        shape(&a, "vrc.v_aa")
    };
    assert_eq!(speak_then_hand_over(&fixture()), 100.0);
    let mut bound = fixture();
    clip_mut(&mut bound, "Spin").curves.push(blend_shape("vrc.v_aa", 25.0));
    assert_eq!(speak_then_hand_over(&bound), 25.0);
}

/// A layer playing no humanoid clip leaves the human pose to the layers beneath, as an emote under a state-tracking
/// layer of empty clips shows.
#[test]
fn a_layer_of_generic_clips_gives_no_human_pose() {
    use avatar_core::model::{AnimatorLayer, PlayableLayerType};
    let mut avatar = fingered();
    let mut a = Animator::new(&avatar);
    run(&mut a, 5);
    let beneath = value(&a, "Left Upper Leg Front-Back");
    assert_ne!(beneath, 0.0);
    let m = &mut avatar.model;
    let c = m.clips.len() as u32;
    m.clips.push(clip("Empty generic", vec![]));
    let layer: AnimatorLayer = serde_json::from_value(serde_json::json!({"name": "Regulator", "defaultWeight": 1, "blending": "override", "ikPass": false,
        "content": {"type": "stateMachine", "stateMachine": {"id": 9200, "name": "Regulator", "states": [{"id": 9200, "name": "Wait", "speed": 1, "cycleOffset": 0, "mirror": false,
            "motion": {"clip": c}, "writeDefaults": false, "ikOnFeet": false, "behaviours": [], "transitions": []}],
            "stateMachines": [], "defaultState": 9200, "anyStateTransitions": [], "entryTransitions": [], "stateMachineTransitions": [], "behaviours": []}}}))
    .unwrap();
    m.layers.get_mut(&PlayableLayerType::Base).unwrap().controller.as_mut().unwrap().layers.extend([layer.clone(), layer]);
    let mut a = Animator::new(&avatar);
    run(&mut a, 5);
    assert_eq!(value(&a, "Left Upper Leg Front-Back"), beneath);
}

#[test]
fn a_numbered_summary_holds_no_name() {
    let mut m = Mismatches::default();
    m.note("active:Armature/Tail", 7, "0 (want 1)".into());
    m.note("2:0:Sit", 9, "Upright (want Slouch)".into());
    m.note("2:0:Sit", 10, "Upright (want Slouch)".into());
    assert_eq!(m.numbered(20), "3 of 0 compared samples differ (0 first-frame samples not compared)\n  0: 1 frames, first at 7\n  1: 2 frames, first at 9");
    let named = m.summary(20);
    assert!(named.contains("\n  0 active:Armature/Tail: 1 frames, first at 7: 0 (want 1)"), "{named}");
    assert!(named.contains("\n  1 2:0:Sit: 2 frames, first at 9: Upright (want Slouch)"), "{named}");
}

/// A crossfade blends each IK goal from the source's rotation toward the destination's as it lies in the source's
/// hemisphere, as the die pose's foot goal (w below zero) shows on entering it from a standing pose; once the
/// transition ends the goal takes the clip's own sign.
#[test]
fn a_crossfade_turns_a_goal_the_short_way() {
    let mut avatar = fixture();
    let goal = |q: [f32; 4]| ["LeftFoot", "RightFoot"].into_iter().flat_map(move |g| ["x", "y", "z", "w"].into_iter().zip(q).map(move |(c, v)| muscle(&format!("{g}Q.{c}"), v)));
    clip_mut(&mut avatar, "Stand").curves.extend(goal([0.0, 0.0, 0.0, 1.0]));
    clip_mut(&mut avatar, "Walk").curves.extend(goal([0.6, 0.0, 0.0, -0.8]));
    let mut a = Animator::new(&avatar);
    a.set("Flip", 1.0);
    run(&mut a, 10);
    a.set_builtin("VelocityZ", 2.0);
    run(&mut a, 6);
    for g in ["LeftFoot", "RightFoot"] {
        let (x, w) = (value(&a, &format!("{g}Q.x")), value(&a, &format!("{g}Q.w")));
        assert!(x < -0.1 && w > 0.9, "{g} mid-transition: ({x}, {w})");
    }
    run(&mut a, 30);
    for g in ["LeftFoot", "RightFoot"] {
        let w = value(&a, &format!("{g}Q.w"));
        assert!(w < -0.5, "{g} after the transition keeps its clip's sign: {w}");
    }
}

/// A crossfade blends a node's rotation from the source's toward the destination's as it lies in the source's
/// hemisphere, so it turns the short way, as a corpus toggle crossfading from an empty write-defaults state into a
/// clip holding a bone half a revolution round shows. A transition interrupted midway starts from that short-way pose.
#[test]
fn a_crossfade_turns_a_node_the_short_way() {
    use avatar_core::animator::motion::Target;
    use avatar_core::model::{Axis, Binding, InterruptionSource, LayerContent, NodeIndex, PlayableLayerType, TransformProperty};
    const HAT: u32 = 76;
    let turned = [(Axis::X, 0.0), (Axis::Y, 0.0), (Axis::Z, std::f32::consts::FRAC_1_SQRT_2), (Axis::W, -std::f32::consts::FRAC_1_SQRT_2)];
    let angles = |interrupt: Option<usize>| {
        let mut avatar = fixture();
        let fx = avatar.model.layers.get_mut(&PlayableLayerType::Fx).unwrap().controller.as_mut().unwrap();
        let LayerContent::StateMachine { state_machine } = &mut fx.layers.iter_mut().find(|l| l.name == "Hat").unwrap().content else { panic!() };
        for s in &mut state_machine.states {
            s.write_defaults = true;
            s.transitions.iter_mut().for_each(|t| t.interruption_source = InterruptionSource::Destination);
        }
        clip_mut(&mut avatar, "HatOn")
            .curves
            .extend(turned.map(|(component, v)| constant(Binding::Transform { node: NodeIndex(HAT), property: TransformProperty::Rotation, component }, v)));
        let mut a = Animator::new(&avatar);
        run(&mut a, 10);
        a.set("Hat", 1.0);
        let mut angles = Vec::new();
        for frame in 0..60 {
            if Some(frame) == interrupt {
                a.set("Hat", 0.0);
            }
            run(&mut a, 1);
            let q = [Axis::X, Axis::Y, Axis::Z, Axis::W].map(|c| target_value(&a, Target::Rotation(HAT, c)));
            let len = q.iter().map(|x| x * x).sum::<f32>().sqrt();
            angles.push(2.0 * (q[3].abs() / len).min(1.0).acos().to_degrees());
        }
        angles
    };
    let through = angles(None);
    assert!(through.iter().any(|d| (10.0..80.0).contains(d)), "never mid-transition: {through:?}");
    assert!(through.iter().all(|d| *d < 90.01), "turned the long way: {through:?}");
    assert!((through.last().unwrap() - 90.0).abs() < 1e-2, "after the transition: {through:?}");
    let back = angles(Some(8));
    assert!(back.iter().all(|d| *d < 90.01), "interrupted, turned the long way: {back:?}");
    assert!(back.iter().all(|d| *d < 60.0) && back[9] > 30.0 && back.last().unwrap() < &20.0, "interrupted, never turned back: {back:?}");
}

fn ramp(name: &str) -> avatar_core::model::Curve {
    use avatar_core::model::{AnimationCurve, Binding, Curve, Keyframe, WeightedMode};
    let key = |t: f32| Keyframe { time: t, value: t, in_tangent: 1.0, out_tangent: 1.0, in_weight: 1.0 / 3.0, out_weight: 1.0 / 3.0, weighted_mode: WeightedMode::None };
    Curve { binding: Binding::Muscle { name: name.into() }, curve: AnimationCurve { keys: vec![key(0.0), key(1.0)] } }
}

fn base_layer(blending: &str, states: Vec<serde_json::Value>) -> avatar_core::model::AnimatorLayer {
    let id = states[0]["id"].clone();
    serde_json::from_value(serde_json::json!({"name": "Probe", "defaultWeight": 1, "blending": blending, "ikPass": false,
        "content": {"type": "stateMachine", "stateMachine": {"id": 9300, "name": "Probe", "states": states, "stateMachines": [], "defaultState": id,
            "anyStateTransitions": [], "entryTransitions": [], "stateMachineTransitions": [], "behaviours": []}}}))
    .unwrap()
}

/// An additive layer crossfading between two states adds each state's offset from its reference by its share of the
/// transition, the destination's rotation offset turned into the source's hemisphere until the transition ends, when
/// it takes its own sign: corpus 3 fades a sitting pose in so, its body rotation offset in the other hemisphere. A
/// destination whose clip and reference turn alike adds no turn, whatever hemisphere both lie in.
#[test]
fn an_additive_crossfade_blends_both_states_offsets() {
    use avatar_core::model::{AnimatorParameter, AnimatorParameterValue, PlayableLayerType};
    let half = 15f32.to_radians().sin_cos();
    let body = |w: f32| [muscle("RootQ.x", 0.0), muscle("RootQ.y", w * half.0), muscle("RootQ.z", 0.0), muscle("RootQ.w", w * half.1)];
    let fade = |reference_turned: bool| {
        let mut avatar = fixture();
        let m = &mut avatar.model;
        let c = m.clips.len() as u32;
        let settings: avatar_core::model::HumanoidClip = serde_json::from_value(serde_json::json!({"mirror": false, "loopPose": false,
            "rotation": {"bakeIntoPose": true, "basedUpon": "original", "offsetDegrees": 0},
            "height": {"bakeIntoPose": true, "basedUpon": "original", "offset": 0}, "xz": {"bakeIntoPose": true, "basedUpon": "original"}}))
        .unwrap();
        let mut still = clip("AwStill", vec![muscle("Spine Front-Back", 0.1)]);
        let mut reference = clip("AwReference", [vec![muscle("Spine Front-Back", 0.1)], body(if reference_turned { -1.0 } else { 0.0 }).into()].concat());
        if !reference_turned {
            reference.curves.last_mut().unwrap().curve.keys[0].value = 1.0;
        }
        let mut lean = clip("AwLean", [vec![muscle("Spine Front-Back", 0.6)], body(-1.0).into()].concat());
        for x in [&mut still, &mut reference, &mut lean] {
            x.humanoid = Some(settings.clone());
        }
        lean.additive_reference_pose = Some(serde_json::from_value(serde_json::json!({"clip": c + 1, "time": 0})).unwrap());
        m.clips.extend([still, reference, lean]);
        let go = serde_json::json!([{"destination": {"type": "state", "id": 9302}, "conditions": [{"mode": "if", "parameter": "AwGo", "threshold": 0}],
            "duration": {"fixed": 0.25}, "offset": 0, "interruptionSource": "none", "orderedInterruption": true, "canTransitionToSelf": false, "mute": false, "solo": false}]);
        let state = |id: u32, clip: u32, transitions: serde_json::Value| {
            serde_json::json!({"id": id, "name": format!("S{id}"), "speed": 1, "cycleOffset": 0, "mirror": false, "motion": {"clip": clip}, "writeDefaults": true, "ikOnFeet": false, "behaviours": [], "transitions": transitions})
        };
        let base = m.layers.get_mut(&PlayableLayerType::Base).unwrap().controller.as_mut().unwrap();
        base.parameters.push(AnimatorParameter { name: "AwGo".into(), default: AnimatorParameterValue::Bool(false) });
        base.layers.push(base_layer("additive", vec![state(9301, c, go), state(9302, c + 2, serde_json::json!([]))]));
        let mut a = Animator::new(&avatar);
        run(&mut a, 10);
        let beneath = value(&a, "Spine Front-Back");
        let turn = |a: &Animator| 2.0 * value(a, "RootQ.w").abs().min(1.0).acos().to_degrees();
        a.set("AwGo", 1.0);
        (0..20)
            .map(|_| {
                run(&mut a, 1);
                (value(&a, "Spine Front-Back") - beneath, turn(&a), value(&a, "RootQ.w"))
            })
            .collect::<Vec<_>>()
    };
    let fading = fade(false);
    let mid = fading.iter().find(|f| f.0 > 0.2).unwrap();
    assert!(mid.0 < 0.3 && (10.0..20.0).contains(&mid.1), "halfway: {fading:?}");
    assert!(fading.iter().all(|f| f.1 < 30.01 && (-0.01..0.51).contains(&f.0)), "{fading:?}");
    let end = fading.last().unwrap();
    assert!((end.0 - 0.5).abs() < 1e-5 && (end.1 - 30.0).abs() < 1e-2 && end.2 < 0.0, "after: {end:?}");
    let alike = fade(true);
    assert!(alike.iter().all(|f| f.1 < 1e-2), "turned by a destination that adds no turn: {alike:?}");
    assert!((alike.last().unwrap().0 - 0.5).abs() < 1e-5, "{alike:?}");
}

#[test]
fn an_action_crossfade_both_of_whose_rotations_lie_opposite_the_value_beneath_comes_out_negated() {
    use avatar_core::model::{AnimatorParameter, AnimatorParameterValue, BehaviourIndex, PlayableLayerType};
    let hand = |q: [f32; 4]| ["x", "y", "z", "w"].iter().zip(q).map(|(c, v)| muscle(&format!("RightHandQ.{c}"), v)).collect::<Vec<_>>();
    let turn = |axis: [f32; 3], degrees: f32| glam::Quat::from_axis_angle(glam::Vec3::from(axis).normalize(), degrees.to_radians()).to_array();
    let source = turn([-1.0, -2.0, -1.0], 190.0);
    const FADE: usize = 18;
    let fade = |playable: PlayableLayerType, source: [f32; 4], destination: [f32; 4]| {
        let mut avatar = fixture();
        let m = &mut avatar.model;
        let c = m.clips.len() as u32;
        m.clips.extend([clip("AwFrom", hand(source)), clip("AwTo", hand(destination))]);
        let full = m.behaviours.len() as u32;
        m.behaviours.push(serde_json::from_value(serde_json::json!({"type": "playableLayerControl", "layer": "action", "goalWeight": 1, "blendDuration": 0})).unwrap());
        let go = serde_json::json!([{"destination": {"type": "state", "id": 9302}, "conditions": [{"mode": "if", "parameter": "AwGo", "threshold": 0}],
            "duration": {"fixed": FADE as f32 / 60.0}, "offset": 0, "interruptionSource": "none", "orderedInterruption": true, "canTransitionToSelf": false, "mute": false, "solo": false}]);
        let state = |id: u32, clip: u32, transitions: serde_json::Value| {
            serde_json::json!({"id": id, "name": format!("S{id}"), "speed": 1, "cycleOffset": 0, "mirror": false, "motion": {"clip": clip}, "writeDefaults": true, "ikOnFeet": false, "behaviours": [], "transitions": transitions})
        };
        let controller = m.layers.get_mut(&playable).unwrap().controller.as_mut().unwrap();
        controller.parameters.push(AnimatorParameter { name: "AwGo".into(), default: AnimatorParameterValue::Bool(false) });
        let mut layer = base_layer("override", vec![state(9301, c, go), state(9302, c + 1, serde_json::json!([]))]);
        if let avatar_core::model::LayerContent::StateMachine { state_machine } = &mut layer.content {
            state_machine.states[0].behaviours.push(BehaviourIndex(full));
        }
        controller.layers.push(layer);
        let mut a = Animator::new(&avatar);
        run(&mut a, 10);
        let before = ["x", "y", "z", "w"].map(|k| value(&a, &format!("RightHandQ.{k}")));
        a.set("AwGo", 1.0);
        let during: Vec<[f32; 4]> = (0..30)
            .map(|_| {
                run(&mut a, 1);
                ["x", "y", "z", "w"].map(|k| value(&a, &format!("RightHandQ.{k}")))
            })
            .collect();
        (before, during)
    };
    let close = |a: [f32; 4], b: [f32; 4]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-5);
    let destination = turn([-2.0, -3.0, -2.0], 228.0);
    let (before, during) = fade(PlayableLayerType::Action, source, destination);
    assert!(close(before, source), "{before:?}");
    assert!(during[1..FADE - 1].iter().all(|q| q[3] > 0.0), "{during:?}");
    let dot = |a: [f32; 4], b: [f32; 4]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f32>();
    assert!(during[1..FADE - 1].iter().all(|q| dot(*q, source) < 0.0 && dot(*q, destination) < 0.0), "not the negated blend of its ends: {during:?}");
    assert!(close(*during.last().unwrap(), destination), "after: {:?}", during.last());
    let (_, during) = fade(PlayableLayerType::Action, source, [0.0, 0.0, 0.0, 1.0]);
    assert!(during[1..FADE - 1].iter().all(|q| q[3] < 0.0), "the source alone opposite turned over: {during:?}");
    let (_, during) = fade(PlayableLayerType::Action, [0.0, 0.0, 0.0, 1.0], destination);
    assert!(during[1..FADE / 2].iter().all(|q| q[3] > 0.0), "the destination alone opposite turned over: {during:?}");
    let (_, during) = fade(PlayableLayerType::Base, source, destination);
    assert!(during[1..FADE - 1].iter().all(|q| q[3] < 0.0), "a Base crossfade turned over: {during:?}");
}

/// A crossfade from a state whose clip keys a hand goal's w alone into a state whose goal is the identity takes the
/// destination's sign from its first blended frame. Keyed whole, the source keeps its sign.
#[test]
fn a_crossfade_from_a_goal_keyed_in_part_takes_the_destination_s_sign() {
    use avatar_core::model::{AnimatorParameter, AnimatorParameterValue, PlayableLayerType};
    const FADE: usize = 12;
    let fade = |source: Vec<avatar_core::model::Curve>, destination: Vec<avatar_core::model::Curve>| {
        let mut avatar = fixture();
        let m = &mut avatar.model;
        let c = m.clips.len() as u32;
        let goal = ["x", "y", "z", "w"].iter().map(|c| muscle(&format!("LeftHandQ.{c}"), 0.0)).collect();
        let settings: avatar_core::model::HumanoidClip = serde_json::from_value(serde_json::json!({"mirror": false, "loopPose": false,
            "rotation": {"bakeIntoPose": true, "basedUpon": "original", "offsetDegrees": 0},
            "height": {"bakeIntoPose": true, "basedUpon": "original", "offset": 0}, "xz": {"bakeIntoPose": true, "basedUpon": "original"}}))
        .unwrap();
        let mut clips = [clip("AwFrom", source), clip("AwTo", [vec![muscle("Spine Front-Back", 0.2)], destination].concat()), clip("AwUnplayed", goal)];
        clips.iter_mut().for_each(|c| c.humanoid = Some(settings.clone()));
        m.clips.extend(clips);
        let go = serde_json::json!([{"destination": {"type": "state", "id": 9302}, "conditions": [{"mode": "if", "parameter": "AwGo", "threshold": 0}],
            "duration": {"fixed": FADE as f32 / 60.0}, "offset": 0, "interruptionSource": "none", "orderedInterruption": true, "canTransitionToSelf": false, "mute": false, "solo": false}]);
        let state = |id: u32, clip: u32, transitions: serde_json::Value| {
            serde_json::json!({"id": id, "name": format!("S{id}"), "speed": 1, "cycleOffset": 0, "mirror": false, "motion": {"clip": clip}, "writeDefaults": true, "ikOnFeet": false, "behaviours": [], "transitions": transitions})
        };
        let base = m.layers.get_mut(&PlayableLayerType::Base).unwrap().controller.as_mut().unwrap();
        base.parameters.push(AnimatorParameter { name: "AwGo".into(), default: AnimatorParameterValue::Bool(false) });
        base.layers.push(base_layer("override", vec![state(9301, c, go), state(9302, c + 1, serde_json::json!([]))]));
        let mut a = Animator::new(&avatar);
        run(&mut a, 10);
        let hand = |a: &Animator| ["x", "y", "z", "w"].map(|k| value(a, &format!("LeftHandQ.{k}")));
        let before = hand(&a);
        a.set("AwGo", 1.0);
        let during: Vec<[f32; 4]> = (0..FADE + 4)
            .map(|_| {
                run(&mut a, 1);
                hand(&a)
            })
            .collect();
        (before, during)
    };
    let close = |a: [f32; 4], b: [f32; 4]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-5);
    let (identity, turned) = ([0.0, 0.0, 0.0, 1.0], [0.0, 0.0, 0.0, -1.0]);
    let whole = |w: f32| ["x", "y", "z", "w"].iter().zip([0.0, 0.0, 0.0, w]).map(|(c, v)| muscle(&format!("LeftHandQ.{c}"), v)).collect::<Vec<_>>();
    let (before, during) = fade(vec![muscle("LeftHandQ.w", -0.25)], whole(1.0));
    assert!(close(before, turned), "{before:?}");
    assert!(close(during[0], turned) && during[1..].iter().all(|q| close(*q, identity)), "{during:?}");
    let (_, during) = fade(whole(-0.25), whole(1.0));
    assert!(during[..FADE].iter().all(|q| close(*q, turned)), "a source keyed whole took the destination's sign: {during:?}");
}

/// A clip without high-quality curves samples a curve with two keys a float step apart as its Hermite cubic. Keys at the
/// same time still frame it.
#[test]
fn a_curve_with_keys_a_millionth_of_a_frame_apart_stays_hermite() {
    use avatar_core::model::{AnimationCurve, Binding, Curve, Keyframe, WeightedMode};
    let sample = |near: f32| {
        let mut avatar = fixture();
        let key = |frame: f32, value: f32, tangent: f32| Keyframe {
            time: frame / 30.0,
            value,
            in_tangent: tangent,
            out_tangent: tangent,
            in_weight: 1.0 / 3.0,
            out_weight: 1.0 / 3.0,
            weighted_mode: WeightedMode::None,
        };
        let keys = vec![key(8.0, 1.5, -0.5), key(10.0, 1.0, 0.0), key(12.0, 1.0, 0.0), key(near, 1.25, -1.5), key(13.0, 1.25, -2.0)];
        let mut c = clip("AwNod", vec![Curve { binding: Binding::Muscle { name: "Head Nod Down-Up".into() }, curve: AnimationCurve { keys } }]);
        (c.length, c.sample_rate, c.high_quality_curve) = (13.0 / 30.0, 30.0, false);
        avatar.model.clips.push(c);
        let (targets, clips) = avatar_core::animator::compile_clips(&avatar);
        let id = targets.list.iter().position(|t| *t == avatar_core::animator::motion::Target::Muscle("Head Nod Down-Up".into())).unwrap() as u32;
        let compiled = clips.last().unwrap();
        let mut got = None;
        compiled.sample(8.5 / 13.0, &vec![0.0; targets.list.len()], false, &mut |t, v| {
            if t == id {
                got = Some(v);
            }
        });
        got.unwrap()
    };
    let cubic = {
        let (t, span) = (0.25f32, 2.0 / 30.0);
        let (t2, t3) = (t * t, t * t * t);
        (2.0 * t3 - 3.0 * t2 + 1.0) * 1.5 + (t3 - 2.0 * t2 + t) * span * -0.5 + (-2.0 * t3 + 3.0 * t2) * 1.0
    };
    let hermite = sample(f32::from_bits(12f32.to_bits() + 1));
    assert!((hermite - cubic).abs() < 1e-5, "{hermite}, want {cubic}");
    let framed = sample(12.0);
    assert!((framed - cubic).abs() > 1e-2, "keys at one time kept the curve Hermite: {framed}");
}

/// A state's body and goal rotations leave it as directions. A crossfade from the identity into a blend tree whose
/// leaves turn the body far apart, while the Action playable's weight ramps over the same time, blends the identity
/// towards the tree's direction by the crossfade, then again by the playable's weight.
#[test]
fn a_blend_tree_state_s_body_rotation_enters_a_crossfade_as_a_direction() {
    use avatar_core::model::{AnimatorParameter, AnimatorParameterValue, BehaviourIndex, PlayableLayerType};
    let body = |half: f32| {
        ["T.x", "T.y", "T.z", "Q.x", "Q.y", "Q.z", "Q.w"].iter().zip([0.0, 0.0, 0.0, half.sin(), 0.0, 0.0, half.cos()]).map(|(c, v)| muscle(&format!("Root{c}"), v)).collect::<Vec<_>>()
    };
    let (towards, apart) = (0.6f32, 0.9f32.acos());
    let mut avatar = fixture();
    let m = &mut avatar.model;
    let c = m.clips.len() as u32;
    m.clips.extend([clip("AwRest", body(0.0)), clip("AwNear", body(towards - apart)), clip("AwFar", body(towards + apart))]);
    let ramp = m.behaviours.len() as u32;
    m.behaviours.push(serde_json::from_value(serde_json::json!({"type": "playableLayerControl", "layer": "action", "goalWeight": 1, "blendDuration": 0.25})).unwrap());
    let go = serde_json::json!([{"destination": {"type": "state", "id": 9302}, "conditions": [{"mode": "if", "parameter": "AwGo", "threshold": 0}],
        "duration": {"fixed": 0.25}, "offset": 0, "interruptionSource": "none", "orderedInterruption": true, "canTransitionToSelf": false, "mute": false, "solo": false}]);
    let tree = serde_json::json!({"blendTree": {"name": "Apart", "algorithm": {"type": "simple1D", "blendParameter": "AwBlend", "children": [
        {"motion": {"clip": c + 1}, "threshold": 0, "timeScale": 1, "cycleOffset": 0, "mirror": false},
        {"motion": {"clip": c + 2}, "threshold": 1, "timeScale": 1, "cycleOffset": 0, "mirror": false}]}}});
    let state = |id: u32, motion: serde_json::Value, transitions: serde_json::Value| {
        serde_json::json!({"id": id, "name": format!("S{id}"), "speed": 1, "cycleOffset": 0, "mirror": false, "motion": motion, "writeDefaults": true, "ikOnFeet": false, "behaviours": [], "transitions": transitions})
    };
    let action = m.layers.get_mut(&PlayableLayerType::Action).unwrap().controller.as_mut().unwrap();
    action.parameters.push(AnimatorParameter { name: "AwGo".into(), default: AnimatorParameterValue::Bool(false) });
    action.parameters.push(AnimatorParameter { name: "AwBlend".into(), default: AnimatorParameterValue::Float(0.5) });
    let mut layer = base_layer("override", vec![state(9301, serde_json::json!({"clip": c}), go), state(9302, tree, serde_json::json!([]))]);
    if let avatar_core::model::LayerContent::StateMachine { state_machine } = &mut layer.content {
        state_machine.states[1].behaviours.push(BehaviourIndex(ramp));
    }
    action.layers.push(layer);
    let mut a = Animator::new(&avatar);
    run(&mut a, 10);
    a.set("AwGo", 1.0);
    let during: Vec<[f32; 2]> = (0..20)
        .map(|_| {
            run(&mut a, 1);
            [value(&a, "RootQ.x"), value(&a, "RootQ.w")]
        })
        .collect();
    let toward = |w: f32, half: f32| (w * half.sin()).atan2(1.0 - w + w * half.cos());
    for (k, q) in during.iter().enumerate() {
        let w = (k as f32 / 15.0).min(1.0);
        let half = toward(w, toward(w, towards));
        assert!((q[0] - half.sin()).abs() < 1e-5 && (q[1] - half.cos()).abs() < 1e-5, "frame {k}: {q:?}, want {:?}", [half.sin(), half.cos()]);
    }
}

/// A mirrored state whose time a parameter drives plays its clip at that time, without the half cycle a mirrored
/// state's clock otherwise adds: corpus 3 scrubs mirrored sitting poses so.
#[test]
fn a_mirrored_state_driven_by_a_time_parameter_plays_at_that_time() {
    use avatar_core::model::{AnimatorParameter, AnimatorParameterValue, PlayableLayerType};
    let mut avatar = fixture();
    let m = &mut avatar.model;
    let c = m.clips.len() as u32;
    let mut scrub = clip("AwScrub", vec![ramp("Left Upper Leg Front-Back")]);
    scrub.length = 1.0;
    m.clips.push(scrub);
    let base = m.layers.get_mut(&PlayableLayerType::Base).unwrap().controller.as_mut().unwrap();
    base.parameters.push(AnimatorParameter { name: "AwTime".into(), default: AnimatorParameterValue::Float(0.0) });
    let state = |mirror: bool| {
        serde_json::json!({"id": 9301, "name": "Scrub", "speed": 1, "cycleOffset": 0, "mirror": mirror, "timeParameter": "AwTime", "motion": {"clip": c},
            "writeDefaults": true, "ikOnFeet": false, "behaviours": [], "transitions": []})
    };
    let leg = |mirror: bool, time: f32| {
        let mut avatar = avatar.clone();
        let base = avatar.model.layers.get_mut(&PlayableLayerType::Base).unwrap().controller.as_mut().unwrap();
        base.layers.push(base_layer("override", vec![state(mirror)]));
        let mut a = Animator::new(&avatar);
        a.set("AwTime", time);
        run(&mut a, 3);
        value(&a, if mirror { "Right Upper Leg Front-Back" } else { "Left Upper Leg Front-Back" })
    };
    for time in [0.0, 0.25] {
        assert!((leg(false, time) - time).abs() < 1e-5, "unmirrored at {time}: {}", leg(false, time));
        assert!((leg(true, time) - time).abs() < 1e-5, "mirrored at {time}: {}", leg(true, time));
    }
}

/// The generic probe plays a blendshape and a node's position through an additive layer in the Base, Additive and FX
/// playables, against a reference pose with and without the property, alone and written by only one side of a
/// crossfade; then clips with and without high-quality curves binding position, rotation, Euler rotation, scale and a
/// blendshape, stepped keys, curves on and off the frame grid in one clip, inner keys at offsets either side of the
/// grid threshold, and clips sampled at and past their end. Parameters, states, state times and pose bindings follow
/// the reference, and so does every value.
#[test]
fn each_generic_additive_and_curve_quality_case_follows_its_reference_trace() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = root.join("fixtures/reference/generic-animator");
    let avatar = avatar_core::read(&std::fs::read(root.join("fixtures/unity-generic.glb")).unwrap()).unwrap();
    assert_eq!(avatar.model.clips.iter().filter(|c| !c.high_quality_curve).count(), 15);
    let rep = Run::new(&dir, avatar).run(None);
    assert_humanoid(&rep, 230_000, &[]);
    assert_eq!(rep.parameters.wrong, 0, "parameters: {}", rep.parameters.summary(20));
    assert_eq!(rep.states.wrong, 0, "states: {}", rep.states.summary(20));
    assert_eq!(rep.clocks.wrong, 0, "state times: {}", rep.clocks.summary(20));
    assert_eq!(rep.bindings.wrong, 0, "pose bindings: {}", rep.bindings.summary(20));
    assert!(rep.clocks.compared > 130_000, "{} state times compared", rep.clocks.compared);
    assert!(rep.values.compared > 2_000_000, "{} values compared", rep.values.compared);
    assert_eq!(rep.values.wrong, 0, "values: {}", rep.values.summary(20));
}

/// The frame grid, fill and hold probe plays an additive body offset over a body a layer beneath holds turned or
/// turns; low-quality clips whose one curve lies 0.15 to 0.37 of a frame off the grid, alone, beside on-grid curves with
/// all, one or two inner keys off, stepped, or as a muscle curve; override states with and without write defaults
/// animating one position and one scale channel of a node, with and without an additive layer above; and an additive
/// layer idling after a motion in empty states with and without write defaults, and leaving a held empty state through
/// a fade. Parameters, states and state times follow the reference; each case's wrong samples of the values and pose
/// bindings it probes are held to today's counts.
#[test]
fn each_frame_grid_fill_and_hold_case_follows_its_reference_trace() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = root.join("fixtures/reference/gridhold-animator");
    let avatar = avatar_core::read(&std::fs::read(root.join("fixtures/unity-gridhold.glb")).unwrap()).unwrap();
    assert_eq!(avatar.model.clips.iter().filter(|c| !c.high_quality_curve).count(), 30);
    let rep = Run::new(&dir, avatar).run(None);
    assert_humanoid(&rep, 138_000, &["animator"]);
    assert_eq!(rep.parameters.wrong, 0, "parameters: {}", rep.parameters.summary(20));
    assert_eq!(rep.states.wrong, 0, "states: {}", rep.states.summary(20));
    assert_eq!(rep.clocks.wrong, 0, "state times: {}", rep.clocks.summary(20));
    assert!(rep.clocks.compared > 90_000, "{} state times compared", rep.clocks.compared);
    assert!(rep.values.compared > 1_000_000, "{} values compared", rep.values.compared);
    assert_eq!(rep.values.wrong, 10_620, "values: {}", rep.values.summary(20));
    assert_eq!(rep.bindings.wrong, 838, "pose bindings: {}", rep.bindings.summary(20));
    // (case label, wrong samples of its probed values, of its probed pose bindings), in case order.
    let held: [(&str, usize, usize); 38] = HELD;
    let probed = |id: usize, label: &str| -> Vec<String> {
        let w: Vec<&str> = label.split(' ').collect();
        match w[0] {
            "body" => ["x", "y", "z", "w"].iter().map(|a| format!("muscle:RootQ.{a}")).collect(),
            "grid" => ["GridOff", "GridOn", "GridOnOther"].iter().map(|s| format!("shape:Body:{s}")).collect(),
            "fill" => vec![format!("xform:Fill{id}"), format!("xform:Mover{id}")],
            _ => vec![format!("shape:Body:Hold{id}"), format!("xform:Holder{id}")],
        }
    };
    let steps = reference::animator::steps(&dir);
    let cases: Vec<_> = steps.iter().filter(|s| s.label.starts_with("case ")).collect();
    assert_eq!(cases.len(), held.len());
    let mut found = Vec::new();
    for (i, (s, (name, _, _))) in cases.iter().zip(held).enumerate() {
        assert!(s.label.contains(&format!(": {} {name}", i + 1)), "{} is not {name}", s.label);
        let keys = probed(i + 1, name);
        let within = |m: &Mismatches| m.samples.range((s.frame, String::new())..(s.frame + s.frames, String::new())).filter(|(_, k)| keys.contains(k)).count();
        found.push((name, within(&rep.values), within(&rep.bindings)));
    }
    assert_eq!(found, held, "wrong samples of each case's probed values and bindings");
}

const HELD: [(&str, usize, usize); 38] = [
    ("body turned", 0, 450),
    ("body turning", 0, 388),
    ("grid offset_0_15 alone", 0, 0),
    ("grid offset_0_20 alone", 0, 0),
    ("grid offset_0_25 alone", 0, 0),
    ("grid offset_0_30 alone", 0, 0),
    ("grid offset_0_37 alone", 0, 0),
    ("grid offset_0_15 beside_on_grid", 0, 0),
    ("grid offset_0_20 beside_on_grid", 0, 0),
    ("grid offset_0_25 beside_on_grid", 0, 0),
    ("grid offset_0_30 beside_on_grid", 0, 0),
    ("grid offset_0_37 beside_on_grid", 0, 0),
    ("grid offset_0_15 one_key", 0, 0),
    ("grid offset_0_20 one_key", 0, 0),
    ("grid offset_0_25 one_key", 0, 0),
    ("grid offset_0_30 one_key", 0, 0),
    ("grid offset_0_37 one_key", 0, 0),
    ("grid offset_0_15 two_keys", 0, 0),
    ("grid offset_0_20 two_keys", 0, 0),
    ("grid offset_0_25 two_keys", 0, 0),
    ("grid offset_0_30 two_keys", 0, 0),
    ("grid offset_0_37 two_keys", 0, 0),
    ("grid offset_0_15 stepped", 0, 0),
    ("grid offset_0_20 stepped", 0, 0),
    ("grid offset_0_25 stepped", 0, 0),
    ("grid offset_0_30 stepped", 0, 0),
    ("grid offset_0_37 stepped", 0, 0),
    ("grid offset_0_15 muscle", 0, 0),
    ("grid offset_0_20 muscle", 0, 0),
    ("grid offset_0_25 muscle", 0, 0),
    ("grid offset_0_30 muscle", 0, 0),
    ("grid offset_0_37 muscle", 0, 0),
    ("fill write_defaults alone", 0, 0),
    ("fill no_write_defaults alone", 0, 0),
    ("hold idle", 240, 0),
    ("hold fade_out", 60, 0),
    ("fill write_defaults additive_above", 0, 0),
    ("fill no_write_defaults additive_above", 150, 0),
];

/// The frame-grid rule probe plays 30 Hz clips without high-quality curves whose one off-grid curve, its inner keys
/// 0.37 of a frame after the grid, varies one property at a time: its value range at fixed key times and shape, its key
/// spacing at a fixed range and frame-line error, and the frame-sampled line's error at its keys relative to its range,
/// each bound to a blendshape, a node position channel, a node scale channel and an animator parameter; and a blendshape
/// curve and a position curve in one clip, each off the grid with the other on it. Parameters, states, state times and
/// pose bindings follow the reference, and so does each case's own binding while it plays and in the reset after it.
#[test]
fn each_frame_grid_rule_case_follows_its_reference_trace() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = root.join("fixtures/reference/gridrule-animator");
    let avatar = avatar_core::read(&std::fs::read(root.join("fixtures/unity-gridrule.glb")).unwrap()).unwrap();
    assert_eq!(avatar.model.clips.iter().filter(|c| !c.high_quality_curve).count(), 46);
    let rep = Run::new(&dir, avatar).run(None);
    assert_humanoid(&rep, 160_000, &[]);
    assert_eq!(rep.parameters.wrong, 0, "parameters: {}", rep.parameters.summary(20));
    assert_eq!(rep.states.wrong, 0, "states: {}", rep.states.summary(20));
    assert_eq!(rep.clocks.wrong, 0, "state times: {}", rep.clocks.summary(20));
    assert_eq!(rep.bindings.wrong, 0, "pose bindings: {}", rep.bindings.summary(20));
    assert!(rep.values.compared > 1_000_000, "{} values compared", rep.values.compared);
    for k in ["shape:Body:RuleShape", "xform:RuleMover", "xform:RuleScaled", "curve:7:Rule"] {
        assert!(rep.seen.contains_key(k), "{k} was never compared");
    }
    let own = |case: &str| match case.split(' ').next().unwrap() {
        "blendshape" => vec!["shape:Body:RuleShape"],
        "position" => vec!["xform:RuleMover"],
        "scale" => vec!["xform:RuleScaled"],
        "parameter" => vec!["curve:7:Rule"],
        _ => vec!["shape:Body:RuleShape", "xform:RuleMover"],
    };
    let steps = reference::animator::steps(&dir);
    let mut cases = Vec::new();
    for (i, s) in steps.iter().enumerate().filter(|(_, s)| s.label.starts_with("case ")) {
        let case = s.label.split(" rule ").nth(1).and_then(|r| r.split(" err_").next()).unwrap().to_string();
        let reset = &steps[i + 1];
        assert_eq!(reset.label, "reset");
        let keys = own(&case);
        let wrong = rep.values.samples.range((s.frame, String::new())..(reset.frame + reset.frames, String::new())).filter(|(_, k)| keys.contains(&k.as_str())).count();
        assert_eq!(wrong, 0, "{case}: wrong samples of its own bindings while it plays and in the reset after it");
        cases.push(case);
    }
    assert_eq!(cases.len(), 46);
    let kinds = ["blendshape", "position", "scale", "parameter"];
    for case in kinds.iter().flat_map(|k| ["spacing_1", "spacing_2", "spacing_3"].map(|s| format!("{k} {s}"))) {
        assert!(cases.contains(&case), "the recording lacks {case}");
    }
    assert!(cases.iter().filter(|c| c.starts_with("mixed ")).count() == 2, "the recording lacks a mixed case");
    assert_eq!(rep.values.wrong, RULE_HELD_FROM_EARLIER_CASES, "values: {}", rep.values.summary(20));
}

/// Wrong samples of bindings an earlier case left held through a later one.
const RULE_HELD_FROM_EARLIER_CASES: usize = 2040;

/// The generic-rig playable probe is the fixture's body under a generic avatar, so no playable carries a human pose. In
/// each of the Base, Additive, Gesture, Action and FX playables a case plays, in the controller's first layer, in one at
/// weight 0.5, or in the first layer with its playable at weight 0.5 (every playable but Base), a clip animating a blendshape, a node position and an animator parameter of its own, alone, under an
/// override layer at weight 0.5 holding them at other values, or under an additive layer offsetting them. Parameters,
/// states and state times follow the reference; each case's wrong samples of its own bindings, while it plays and in
/// the reset after it, are held to today's counts, as is the total.
#[test]
fn each_generic_rig_playable_case_follows_its_reference_trace() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = root.join("fixtures/reference/genericrig-animator");
    let avatar = avatar_core::read(&std::fs::read(root.join("fixtures/unity-genericrig.glb")).unwrap()).unwrap();
    assert!(avatar.model.humanoid.bones.is_empty(), "the probe has a humanoid rig");
    let rep = Run::new(&dir, avatar).run(None);
    assert_eq!(rep.parameters.wrong, 0, "parameters: {}", rep.parameters.summary(20));
    assert_eq!(rep.states.wrong, 0, "states: {}", rep.states.summary(20));
    assert_eq!(rep.clocks.wrong, 0, "state times: {}", rep.clocks.summary(20));
    assert_eq!(rep.bindings.wrong, 0, "pose bindings: {}", rep.bindings.summary(20));
    assert!(rep.values.compared > 1_500_000, "{} values compared", rep.values.compared);
    let playable = |name: &str| match name {
        "base" => 0,
        "additive" => 1,
        "gesture" => 5,
        "action" => 6,
        "fx" => 7,
        _ => panic!("no playable {name}"),
    };
    let steps = reference::animator::steps(&dir);
    let cases: Vec<_> = steps.iter().enumerate().filter(|(_, s)| s.label.starts_with("case ")).collect();
    assert_eq!(cases.len(), RIG_HELD.len());
    let mut found = Vec::new();
    for (n, ((i, s), (name, _, _))) in cases.iter().zip(RIG_HELD).enumerate() {
        let id = n + 1;
        assert!(s.label.contains(&format!(": {id} {name}")), "{} is not {name}", s.label);
        let reset = &steps[i + 1];
        assert_eq!(reset.label, "reset");
        let keys = [
            format!("shape:Body:Rig{id}"),
            format!("xform:RigNode{id}"),
            format!("curve:{}:RigParam{id}", playable(name.split(' ').next().unwrap())),
        ];
        for k in &keys {
            assert!(rep.seen.contains_key(k), "{k} was never compared");
        }
        let within = |frame: usize, frames: usize| {
            rep.values.samples.range((frame, String::new())..(frame + frames, String::new())).filter(|(_, k)| keys.contains(k)).count()
        };
        found.push((name, within(s.frame, s.frames), within(reset.frame, reset.frames)));
    }
    assert_eq!(found, RIG_HELD, "wrong samples of each case's own bindings while it plays and in the reset after it");
    assert_eq!(rep.values.samples.len(), RIG_WRONG_SAMPLES, "values: {}", rep.values.summary(20));
}

const RIG_WRONG_SAMPLES: usize = 335_400;

const RIG_HELD: [(&str, usize, usize); 42] = [
    ("base alone full", 0, 0),
    ("base under_override full", 0, 0),
    ("base under_additive full", 0, 0),
    ("base alone partial_layer", 0, 0),
    ("base under_override partial_layer", 0, 0),
    ("base under_additive partial_layer", 150, 20),
    ("additive alone full", 150, 20),
    ("additive under_override full", 150, 20),
    ("additive under_additive full", 150, 20),
    ("additive alone partial_layer", 150, 20),
    ("additive under_override partial_layer", 150, 20),
    ("additive under_additive partial_layer", 150, 20),
    ("additive alone partial_playable", 150, 20),
    ("additive under_override partial_playable", 150, 20),
    ("additive under_additive partial_playable", 300, 40),
    ("gesture alone full", 0, 0),
    ("gesture under_override full", 0, 0),
    ("gesture under_additive full", 0, 0),
    ("gesture alone partial_layer", 0, 0),
    ("gesture under_override partial_layer", 0, 0),
    ("gesture under_additive partial_layer", 150, 20),
    ("gesture alone partial_playable", 299, 21),
    ("gesture under_override partial_playable", 299, 21),
    ("gesture under_additive partial_playable", 300, 40),
    ("action alone full", 2, 38),
    ("action under_override full", 2, 38),
    ("action under_additive full", 2, 38),
    ("action alone partial_layer", 2, 38),
    ("action under_override partial_layer", 2, 38),
    ("action under_additive partial_layer", 151, 39),
    ("action alone partial_playable", 300, 40),
    ("action under_override partial_playable", 300, 40),
    ("action under_additive partial_playable", 300, 40),
    ("fx alone full", 0, 0),
    ("fx under_override full", 0, 0),
    ("fx under_additive full", 0, 0),
    ("fx alone partial_layer", 0, 0),
    ("fx under_override partial_layer", 0, 0),
    ("fx under_additive partial_layer", 150, 20),
    ("fx alone partial_playable", 299, 21),
    ("fx under_override partial_playable", 299, 21),
    ("fx under_additive partial_playable", 300, 40),
];

/// The generic-rig hold probe is the fixture's body under a generic avatar whose controllers rest every layer but the
/// first at weight 0 until a case raises it, so each case's layers are the only ones that compose. Each case plays, in
/// its controller's first layer, a clip animating a node's position, rotation and scale, a blendshape and an animator
/// parameter of its own. A hold case, in FX, adds one layer of its own raised to 0.25, 0.5 or 0.75 that holds those
/// properties in a state with no motion, before or after it has played a clip of them, alone or under an additive layer
/// that has played; a playable case lowers the Additive, Gesture, Action or FX playable to 0.25, 0.5 or 0.75, alone or
/// under a layer at 0.5. Parameters, states and state times follow the reference; each case's wrong samples of its own
/// bindings, while it plays and in the reset after it, are held to today's counts, as is the total.
#[test]
fn each_generic_rig_hold_case_follows_its_reference_trace() {
    held_cases_follow("generichold", &HOLD_HELD, HOLD_WRONG_SAMPLES);
}

/// The generic-rig playable-weight probe is the hold probe's playable-weight cases of the Additive, Gesture and Action
/// controllers alone, beside an FX controller that never plays a motion and with no additive layer: each lowers its
/// playable to 0.25, 0.5 or 0.75, alone or under a layer at 0.5. Every value follows the reference.
#[test]
fn each_generic_rig_playable_weight_case_follows_its_reference_trace() {
    held_cases_follow("genericweight", &WEIGHT_HELD, WEIGHT_WRONG_SAMPLES);
}

/// Replays a generic-rig probe whose case n plays, among others, `HeldNode<n>`, `Held<n>` and `HeldParam<n>`, and
/// compares each case's wrong samples of those bindings, while it plays and in the reset after it, and the total.
fn held_cases_follow(probe: &str, held: &[(&str, usize, usize)], wrong_samples: usize) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = root.join(format!("fixtures/reference/{probe}-animator"));
    let avatar = avatar_core::read(&std::fs::read(root.join(format!("fixtures/unity-{probe}.glb"))).unwrap()).unwrap();
    assert!(avatar.model.humanoid.bones.is_empty(), "the probe has a humanoid rig");
    let rep = Run::new(&dir, avatar).run(None);
    assert_eq!(rep.parameters.wrong, 0, "parameters: {}", rep.parameters.summary(20));
    assert_eq!(rep.states.wrong, 0, "states: {}", rep.states.summary(20));
    assert_eq!(rep.clocks.wrong, 0, "state times: {}", rep.clocks.summary(20));
    assert_eq!(rep.bindings.wrong, 0, "pose bindings: {}", rep.bindings.summary(20));
    let playable = |name: &str| match name {
        "hold" | "fx" => 7,
        "additive" => 1,
        "gesture" => 5,
        "action" => 6,
        _ => panic!("no playable {name}"),
    };
    let steps = reference::animator::steps(&dir);
    let cases: Vec<_> = steps.iter().enumerate().filter(|(_, s)| s.label.starts_with("case ")).collect();
    assert_eq!(cases.len(), held.len());
    let mut found = Vec::new();
    for (n, ((i, s), (name, _, _))) in cases.iter().zip(held).enumerate() {
        let id = n + 1;
        assert!(s.label.contains(&format!(": {id} {name}")), "{} is not {name}", s.label);
        let reset = &steps[i + 1];
        assert_eq!(reset.label, "reset");
        let words: Vec<_> = name.split(' ').collect();
        let owner = if words[0] == "hold" { "hold" } else { words[1] };
        let keys = [format!("shape:Body:Held{id}"), format!("xform:HeldNode{id}"), format!("curve:{}:HeldParam{id}", playable(owner))];
        for k in &keys {
            assert!(rep.seen.contains_key(k), "{k} was never compared");
        }
        let within = |frame: usize, frames: usize| {
            rep.values.samples.range((frame, String::new())..(frame + frames, String::new())).filter(|(_, k)| keys.contains(k)).count()
        };
        found.push((*name, within(s.frame, s.frames), within(reset.frame, reset.frames)));
    }
    assert_eq!(found, held, "wrong samples of each case's own bindings while it plays and in the reset after it");
    assert_eq!(rep.values.samples.len(), wrong_samples, "values: {}", rep.values.summary(20));
}

const HOLD_WRONG_SAMPLES: usize = 179_330;

const HOLD_HELD: [(&str, usize, usize); 36] = [
    ("hold w25 before alone", 0, 0),
    ("hold w50 before alone", 0, 0),
    ("hold w75 before alone", 0, 0),
    ("hold w25 after alone", 0, 0),
    ("hold w50 after alone", 0, 0),
    ("hold w75 after alone", 0, 0),
    ("hold w25 before under_additive", 137, 1),
    ("hold w50 before under_additive", 137, 1),
    ("hold w75 before under_additive", 137, 1),
    ("hold w25 after under_additive", 132, 1),
    ("hold w50 after under_additive", 144, 1),
    ("hold w75 after under_additive", 147, 1),
    ("playable additive w25 alone", 150, 20),
    ("playable additive w50 alone", 150, 20),
    ("playable additive w75 alone", 150, 20),
    ("playable additive w25 under_partial", 150, 20),
    ("playable additive w50 under_partial", 150, 20),
    ("playable additive w75 under_partial", 150, 20),
    ("playable gesture w25 alone", 150, 20),
    ("playable gesture w50 alone", 150, 20),
    ("playable gesture w75 alone", 150, 20),
    ("playable gesture w25 under_partial", 150, 20),
    ("playable gesture w50 under_partial", 150, 20),
    ("playable gesture w75 under_partial", 150, 20),
    ("playable action w25 alone", 150, 20),
    ("playable action w50 alone", 150, 20),
    ("playable action w75 alone", 150, 20),
    ("playable action w25 under_partial", 150, 20),
    ("playable action w50 under_partial", 150, 20),
    ("playable action w75 under_partial", 150, 20),
    ("playable fx w25 alone", 0, 0),
    ("playable fx w50 alone", 0, 0),
    ("playable fx w75 alone", 0, 0),
    ("playable fx w25 under_partial", 0, 0),
    ("playable fx w50 under_partial", 0, 0),
    ("playable fx w75 under_partial", 0, 0),
];

const WEIGHT_WRONG_SAMPLES: usize = 0;

const WEIGHT_HELD: [(&str, usize, usize); 18] = [
    ("playable additive w25 alone", 0, 0),
    ("playable additive w50 alone", 0, 0),
    ("playable additive w75 alone", 0, 0),
    ("playable additive w25 under_partial", 0, 0),
    ("playable additive w50 under_partial", 0, 0),
    ("playable additive w75 under_partial", 0, 0),
    ("playable gesture w25 alone", 0, 0),
    ("playable gesture w50 alone", 0, 0),
    ("playable gesture w75 alone", 0, 0),
    ("playable gesture w25 under_partial", 0, 0),
    ("playable gesture w50 under_partial", 0, 0),
    ("playable gesture w75 under_partial", 0, 0),
    ("playable action w25 alone", 0, 0),
    ("playable action w50 alone", 0, 0),
    ("playable action w75 alone", 0, 0),
    ("playable action w25 under_partial", 0, 0),
    ("playable action w50 under_partial", 0, 0),
    ("playable action w75 under_partial", 0, 0),
];

/// A step that finds everything its blend reads as a blend that changed nothing left it takes that blend again, and
/// gives the bits a step blending anew gives, through parameter changes, transitions and settling.
#[test]
fn a_settled_blend_is_the_blend_anew() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures");
    let mut settled = Vec::new();
    for entry in std::fs::read_dir(&root).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "glb") {
            continue;
        }
        let avatar = avatar_core::read(&std::fs::read(&path).unwrap()).unwrap();
        let (mut reused, mut anew) = (Animator::new(&avatar), Animator::new(&avatar));
        anew.settle(false);
        let names: Vec<(String, f32)> = reused.parameters().iter().filter(|p| p.expression).map(|p| (p.name.clone(), p.value)).collect();
        let mut count = 0;
        for f in 0..1200 {
            if f % 120 == 60 && !names.is_empty() {
                let (name, was) = &names[(f / 120) % names.len()];
                let to = if (f / 120 / names.len()) % 2 == 0 { 1.0 - was } else { *was };
                reused.set(name, to);
                anew.set(name, to);
            }
            reused.step(1.0 / 60.0);
            anew.step(1.0 / 60.0);
            count += reused.settled() as usize;
            assert!(!anew.settled());
            let bits = |a: &Animator| a.values().iter().map(|v| v.to_bits()).collect::<Vec<_>>();
            assert!(bits(&reused) == bits(&anew), "{path:?} frame {f}: a settled blend differs from blending anew");
        }
        settled.push((path.file_name().unwrap().to_string_lossy().into_owned(), count));
    }
    // A fixture's controllers rest between its parameter changes unless a layer loops through transitions.
    let total: usize = settled.iter().map(|s| s.1).sum();
    assert!(total * 4 > settled.len() * 1200, "frames settled per fixture: {settled:?}");
}

/// A direct tree of `n` still clips, leaf `i` writing shapes `i` and `i + 1` at its own weight parameter, alone in the
/// avatar's controllers on an unmasked FX layer; `whole` adds two leaves posing the body, one turning it the other way by two of its rotation's
/// components, and one ramping a shape leaf 0 also writes.
fn direct_tree_avatar(n: usize, whole: bool) -> avatar_core::Avatar {
    use avatar_core::model::{AnimationCurve, AnimatorParameter, AnimatorParameterValue, Binding, Controller, Curve, Keyframe, NodeIndex, PlayableLayerType, WeightedMode};
    let mut avatar = fixture();
    let m = &mut avatar.model;
    m.layers.values_mut().for_each(|l| l.controller = None);
    let c = m.clips.len();
    m.clips.extend((0..n).map(|i| clip(&format!("AwLeaf{i}"), vec![blend_shape(&format!("AwS{i}"), 1.3 + 0.37 * i as f32), blend_shape(&format!("AwS{}", i + 1), 7.1 - 0.29 * i as f32)])));
    if whole {
        let key = |t: f32, v: f32| Keyframe { time: t, value: v, in_tangent: 0.5, out_tangent: 0.5, in_weight: 1.0 / 3.0, out_weight: 1.0 / 3.0, weighted_mode: WeightedMode::None };
        let ramp = |shape: &str| Curve { binding: Binding::BlendShape { node: NodeIndex(BODY), name: shape.into() }, curve: AnimationCurve { keys: vec![key(0.0, 0.0), key(1.5, 50.0)] } };
        let body = |name: &str, q: &[(&str, f32)]| {
            let mut curves: Vec<_> = q.iter().map(|(a, v)| muscle(&format!("RootQ.{a}"), *v)).collect();
            curves.push(muscle("Spine Front-Back", q[0].1));
            clip(name, curves)
        };
        m.clips.extend([body("AwBody", &[("x", 0.1), ("y", 0.2), ("z", 0.0), ("w", 0.97)]), body("AwTurned", &[("y", -0.3), ("w", -0.95)])]);
        m.clips.push(avatar_core::model::Clip { length: 1.5, looping: true, ..clip("AwRamp", vec![ramp("AwS0"), ramp("AwRamp")]) });
    }
    let leaves = m.clips.len() - c;
    let children: Vec<serde_json::Value> = (0..leaves)
        .map(|i| serde_json::json!({"motion": {"clip": c + i}, "directBlendParameter": format!("AwW{i}"), "timeScale": 1, "cycleOffset": 0, "mirror": false}))
        .collect();
    let state = serde_json::json!({"id": 9300, "name": "S9300", "speed": 1, "cycleOffset": 0, "mirror": false, "writeDefaults": true, "ikOnFeet": false, "behaviours": [], "transitions": [],
        "motion": {"blendTree": {"name": "T", "algorithm": {"type": "direct", "normalizedBlendValues": false, "children": children}}}});
    let layer = serde_json::from_value(serde_json::json!({"name": "L9300", "defaultWeight": 1, "blending": "override", "ikPass": false,
        "content": {"type": "stateMachine", "stateMachine": {"id": 9300, "name": "L9300", "states": [state], "stateMachines": [], "defaultState": 9300, "anyStateTransitions": [], "entryTransitions": [], "stateMachineTransitions": [], "behaviours": []}}}))
    .unwrap();
    let parameters = (0..leaves).map(|i| AnimatorParameter { name: format!("AwW{i}"), default: AnimatorParameterValue::Float(0.03) }).collect();
    let fx = m.layers.get_mut(&PlayableLayerType::Fx).unwrap();
    fx.controller = Some(Controller { name: "AwTree".into(), parameters, layers: vec![layer] });
    fx.mask = None;
    avatar
}

/// A step on which some of a direct tree's leaves change weight blends again only the targets those leaves write, and
/// gives the bits blending the whole tree anew gives: through leaves leaving and rejoining the tree at weight zero or
/// below it, a share of the rest pose that moves with every weight, two body rotations in opposite hemispheres, and a
/// clip that moves every frame.
#[test]
fn a_reweighted_direct_tree_blends_only_what_the_moved_leaves_write() {
    let bits = |a: &Animator| a.values().iter().map(|v| v.to_bits()).collect::<Vec<_>>();
    for whole in [false, true] {
        let avatar = direct_tree_avatar(24, whole);
        let (mut part, mut anew) = (Animator::new(&avatar), Animator::new(&avatar));
        anew.settle(false);
        let leaves = 24 + 3 * whole as usize;
        let (mut moved, mut fewer) = (0, 0);
        for f in 0..600 {
            let leaf = (f * 7) % leaves;
            let to = [0.4 + 0.001 * f as f32, 0.0, 0.02, -0.5, 0.11][(f / leaves) % 5] * if whole { 0.08 } else { 1.0 };
            let was = part.get(&format!("AwW{leaf}")).unwrap();
            part.set(&format!("AwW{leaf}"), to);
            anew.set(&format!("AwW{leaf}"), to);
            part.step(1.0 / 60.0);
            anew.step(1.0 / 60.0);
            assert!(bits(&part) == bits(&anew), "whole {whole} frame {f}: a blend in part differs from blending anew");
            fewer += (part.recomputed() < anew.recomputed()) as usize;
            if !whole && f > 0 && was != 0.0 && to != 0.0 && was != to {
                assert_eq!((part.recomputed(), anew.recomputed()), (2, 25), "frame {f}: leaf {leaf} {was} to {to}");
                moved += 1;
            }
        }
        assert!(whole || moved > 300, "{moved} steps moved one leaf's weight");
        assert!(fewer > 100, "whole {whole}: {fewer} steps blended in part");
    }
}
