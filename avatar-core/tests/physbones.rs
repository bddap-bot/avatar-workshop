//! The core's PhysBones against reference traces recorded by `reference/` from the VRChat SDK's own simulation:
//! the probe (one chain per field value), the fixture's scripted motion, and the fixture's grabs.
//! `fixtures/reference/` holds the recordings, trimmed to what the replays read.

mod reference;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use reference::{errors, median, parameters, Replay};

fn path(p: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(p)
}

fn replay(recording: &str, model: &str, frames: std::ops::Range<usize>) -> Replay {
    let avatar = avatar_core::read(&std::fs::read(path(model)).unwrap()).unwrap();
    Replay::load(&path(recording), avatar, frames)
}

/// Each probe, the fields it isolates, and the largest tip RMS error over chain length any of its bones may
/// show (each measured, with a margin). The error grows where the motion is chaotic: a chain this lightly
/// damped turns a small difference into a different swing, as the plane probe's bouncing does.
const PROBES: &[(&str, &str, f32)] = &[
    ("Base", "pull 0.2 and spring 0.2, simplified", 0.02),
    ("Pull05", "pull", 0.025),
    ("Pull50", "pull", 0.01),
    ("Pull90", "pull", 0.015),
    ("PullCurve", "a curve along the chain", 0.01),
    ("Spring0", "spring", 0.01),
    ("Spring60", "spring", 0.015),
    ("Spring95", "spring", 0.09),
    ("Version10", "version 1.0", 0.01),
    ("Momentum20Stiff0", "advanced integration: momentum", 0.005),
    ("Momentum20Stiff50", "advanced integration: stiffness", 0.008),
    ("Momentum80Stiff20", "advanced integration: momentum and stiffness", 0.003),
    ("Momentum80Stiff80", "advanced integration: momentum and stiffness", 0.012),
    ("Advanced10", "advanced integration, version 1.0", 0.028),
    ("Gravity30", "gravity, version 1.1", 0.01),
    ("Gravity100", "gravity, version 1.1", 0.01),
    ("Gravity50Down", "gravity along the rest direction", 0.01),
    ("Gravity50Falloff50", "gravity falloff", 0.05),
    ("Gravity50Falloff100", "gravity falloff", 0.015),
    ("Gravity50Version10", "gravity, version 1.0", 0.02),
    ("Gravity50Advanced", "gravity, advanced integration", 0.006),
    ("Immobile50", "immobile, all motion", 0.01),
    ("Immobile100", "immobile, all motion", 0.01),
    ("Immobile50World", "immobile, world", 0.01),
    ("Angle30", "angle limit", 0.01),
    ("Angle30Rotated", "angle limit with rotation", 0.01),
    ("Hinge40", "hinge limit", 0.01),
    ("Hinge40Rotated", "hinge limit with rotation", 0.02),
    ("Polar50x10", "polar limit", 0.01),
    ("Stretch50", "max stretch without stretch motion", 0.01),
    ("Stretch50Motion100", "max stretch with stretch motion", 0.075),
    ("Squish50Motion100", "max squish", 0.05),
    ("Stretch50Motion25", "max stretch with partial stretch motion", 0.04),
    ("Stretch50Motion50", "max stretch with partial stretch motion", 0.05),
    ("Stretch50Motion75", "max stretch with partial stretch motion", 0.05),
    ("Stretch50Motion50Spring60", "partial stretch motion with spring", 0.04),
    ("Stretch50Motion50Level", "partial stretch motion, level", 0.05),
    ("Stretch50Motion50LevelRight", "partial stretch motion, level, across the motion", 0.045),
    ("Stretch50Motion100Level", "full stretch motion, level", 0.05),
    ("Stretch50Motion50Sphere", "partial stretch motion against a sphere collider", 0.05),
    ("Squish50Motion50", "max squish with partial stretch motion", 0.015),
    ("Stretch50Advanced", "max stretch without stretch motion, advanced integration", 0.006),
    ("Stretch50Motion50Advanced", "partial stretch motion, advanced integration", 0.013),
    ("Stretch50Motion100Advanced", "full stretch motion, advanced integration", 0.016),
    ("Stretch50Motion50Stiff70Advanced", "partial stretch motion, advanced integration, high stiffness", 0.017),
    ("Stretch50Motion50LevelAdvanced", "partial stretch motion, level, advanced integration", 0.024),
    ("Stretch50Motion50LevelRightAdvanced", "partial stretch motion, level, across the motion, advanced integration", 0.021),
    ("Stretch50Motion100LevelAdvanced", "full stretch motion, level, advanced integration", 0.034),
    ("Stretch50Motion50LevelStiff70Advanced", "partial stretch motion, level, advanced integration, high stiffness", 0.035),
    ("Stretch30Squish40Motion50Advanced", "stretch and squish with partial stretch motion, advanced integration", 0.033),
    ("Endpoint", "endpoint position", 0.01),
    ("Sphere", "sphere collider, bone radius 0", 0.01),
    ("SphereInside", "inside-bounds sphere collider", 0.01),
    ("Capsule", "rotated capsule collider, bone radius 0", 0.01),
    ("CapsuleRadius", "capsule collider, bone radius", 0.04),
    ("CapsuleBonesAsSpheres", "capsule collider treating bones as spheres", 0.025),
    ("Plane", "rotated plane collider", 0.27),
    ("BentGravity", "a bent version 1.0 chain: gravity", 0.015),
    ("BentGravity11", "a bent chain: gravity, version 1.1", 0.01),
    ("BentGravityCurve", "a bent chain: gravity curve", 0.015),
    ("BentPullCurve", "a bent chain: pull curve", 0.015),
    ("BentFalloff", "a bent chain: gravity falloff", 0.05),
    ("BentFalloff11", "a bent chain: gravity falloff, version 1.1", 0.04),
    ("BentAngle", "a bent chain: angle limit", 0.01),
    ("BentAngleRotated", "a bent chain: angle limit with rotation", 0.025),
    ("BentAngle11", "a bent chain: angle limit, version 1.1", 0.01),
    ("BentRootInside", "a bent chain: its root inside a sphere collider", 0.03),
    ("BentRootInside11", "a bent chain: its root inside a sphere collider, version 1.1", 0.05),
    ("DeepPullCurve", "a bent chain whose root starts inside a sphere: a pull curve", 0.030),
    ("DeepGravityCurve", "a bent chain whose root starts inside a sphere: a gravity curve", 0.035),
    ("DeepFalloff", "a bent chain whose root starts inside a sphere: gravity falloff", 0.035),
    ("DeepImmobile", "a bent chain whose root starts inside a sphere: immobile with a curve", 0.025),
    ("DeepAngle", "a bent chain whose root starts inside a sphere: a rotated angle limit with a curve", 0.115),
    ("DeepRadiusFalling", "a bent chain whose root starts inside a sphere: a falling radius curve", 0.035),
    ("DeepTail", "a bent chain whose root starts inside a sphere: the fixture tail's fields", 0.025),
    ("DeepTailButPullCurve", "a bent chain whose root starts inside a sphere: the fixture tail's fields but a pull curve", 0.025),
    ("DeepTailButGravityCurve", "a bent chain whose root starts inside a sphere: the fixture tail's fields but a gravity curve", 0.025),
    ("DeepTailButFalloff", "a bent chain whose root starts inside a sphere: the fixture tail's fields but gravity falloff", 0.025),
    ("DeepTailButImmobile", "a bent chain whose root starts inside a sphere: the fixture tail's fields but immobile with a curve", 0.035),
    ("DeepTailButAngle", "a bent chain whose root starts inside a sphere: the fixture tail's fields but a rotated angle limit with a curve", 0.025),
    ("DeepTailButRadiusFalling", "a bent chain whose root starts inside a sphere: the fixture tail's fields but a falling radius curve", 0.025),
    ("DeepGravity20", "a bent chain whose root starts inside a sphere: gravity 0.2", 0.030),
    ("DeepRadiusRising", "a bent chain whose root starts inside a sphere: a rising radius curve", 0.045),
    ("DeepTail11", "a bent chain whose root starts inside a sphere: the fixture tail's fields, version 1.1", 0.030),
    ("BentTail", "a bent chain: the fixture tail's fields but its colliders", 0.025),
    ("Swung11SimplifiedRisingSphere", "a rising radius curve, swung against a sphere, version 1.1, simplified", 0.02),
    ("Swung11SimplifiedRisingCapsule", "a rising radius curve, swung against a capsule, version 1.1, simplified", 0.03),
    ("Swung11SimplifiedFallingSphere", "a falling radius curve, swung against a sphere, version 1.1, simplified", 0.015),
    ("Swung11SimplifiedFallingCapsule", "a falling radius curve, swung against a capsule, version 1.1, simplified", 0.035),
    ("Swung11SimplifiedConstantSphere", "no radius curve, swung against a sphere, version 1.1, simplified", 0.01),
    ("Swung11SimplifiedConstantCapsule", "no radius curve, swung against a capsule, version 1.1, simplified", 0.015),
    ("Swung11AdvancedRisingSphere", "a rising radius curve, swung against a sphere, version 1.1, advanced", 0.006),
    ("Swung11AdvancedRisingCapsule", "a rising radius curve, swung against a capsule, version 1.1, advanced", 0.006),
    ("Swung11AdvancedFallingSphere", "a falling radius curve, swung against a sphere, version 1.1, advanced", 0.006),
    ("Swung11AdvancedFallingCapsule", "a falling radius curve, swung against a capsule, version 1.1, advanced", 0.006),
    ("Swung11AdvancedConstantSphere", "no radius curve, swung against a sphere, version 1.1, advanced", 0.006),
    ("Swung11AdvancedConstantCapsule", "no radius curve, swung against a capsule, version 1.1, advanced", 0.006),
    ("Swung10SimplifiedRisingSphere", "a rising radius curve, swung against a sphere, version 1.0, simplified", 0.025),
    ("Swung10SimplifiedRisingCapsule", "a rising radius curve, swung against a capsule, version 1.0, simplified", 0.045),
    ("Swung10SimplifiedFallingSphere", "a falling radius curve, swung against a sphere, version 1.0, simplified", 0.02),
    ("Swung10SimplifiedFallingCapsule", "a falling radius curve, swung against a capsule, version 1.0, simplified", 0.04),
    ("Swung10SimplifiedConstantSphere", "no radius curve, swung against a sphere, version 1.0, simplified", 0.02),
    ("Swung10SimplifiedConstantCapsule", "no radius curve, swung against a capsule, version 1.0, simplified", 0.05),
    ("Swung10AdvancedRisingSphere", "a rising radius curve, swung against a sphere, version 1.0, advanced", 0.008),
    ("Swung10AdvancedRisingCapsule", "a rising radius curve, swung against a capsule, version 1.0, advanced", 0.008),
    ("Swung10AdvancedFallingSphere", "a falling radius curve, swung against a sphere, version 1.0, advanced", 0.008),
    ("Swung10AdvancedFallingCapsule", "a falling radius curve, swung against a capsule, version 1.0, advanced", 0.008),
    ("Swung10AdvancedConstantSphere", "no radius curve, swung against a sphere, version 1.0, advanced", 0.008),
    ("Swung10AdvancedConstantCapsule", "no radius curve, swung against a capsule, version 1.0, advanced", 0.008),
];

#[test]
fn each_field_against_its_probe() {
    let dir = path("fixtures/reference/probe");
    let replay = replay("fixtures/reference/probe", "fixtures/unity-probe.glb", 0..usize::MAX);
    let errors = errors(&dir, &replay.run(60.0), reference::window(&dir)).into_iter().map(|(e, tip)| (e, chain(&tip).to_string()));
    check_bounds(PROBES.iter().map(|&(probe, field, bound)| (probe, bound, field)), errors);
}

/// Each chain of the probe's jump rows (`Fixture.JumpChains`) and the largest tip RMS error over chain length any of
/// its bones may show from the frame before its parent's jump through the 150 after, in either row (each measured, with
/// a margin). One row jumps on the step after the first recorded frame, the other once its chains have settled; a chain
/// without gravity misses alike in both. A bound above `GAP` is a gap in the core, not a tolerance.
const JUMPS: &[(&str, f32)] = &[
    ("Advanced", 0.005),
    ("AdvancedLevel", 0.005),
    ("Angle45", 0.01),
    ("Branches", 0.02),
    ("BranchesHair30", 0.02),
    ("FiveBones", 0.015),
    ("Gravity100", 0.015),
    ("Gravity100Falloff100", 0.01),
    ("HairSpring30", 0.025),
    ("HairSpring70", 0.01),
    ("HairSpring70Curves", 0.02),
    ("HairSpring70Gravity", 0.01),
    ("Immobile30", 0.005),
    ("OneBone", 0.005),
    ("OneBoneSpring100", 0.02),
    ("OneBoneSpring100Polar", 0.045),
    ("OneBoneSpring85", 0.015),
    ("OneBoneSpring90", 0.015),
    ("OneBoneSpring95", 0.015),
    ("OneBoneSpring98", 0.015),
    ("Polar60x20", 0.005),
    ("ShortBones", 0.01),
    ("ShortBonesHair30", 0.02),
    ("Simplified", 0.005),
    ("SimplifiedWorld", 0.015),
    ("Spring100", 0.025),
    ("Spring70", 0.005),
    ("Spring70Stiff15", 0.005),
    ("Spring90", 0.01),
    ("Spring95", 0.015),
    ("Stretch50Motion10", 0.005),
    ("Tail", 0.01),
    ("TailEnd", 0.015),
];

/// The chain a tip of `errors` belongs to.
fn chain(tip: &str) -> &str {
    tip.split('|').next().unwrap().rsplit('/').next().unwrap()
}

/// A bound above this records a gap in the core, not a tolerance.
const GAP: f32 = 0.05;

/// The largest tip RMS error over chain length the fixture's tail, whose root starts inside the hip sphere, may show over
/// the motion (measured, with a margin).
const FIXTURE_TAIL: f32 = 0.013;

/// The tips under the parent of `row`, which jumps on `jump`: each one's RMS error over chain length from the frame before
/// the jump through the 150 after, with its chain's name.
fn jump_row(dir: &Path, trace: &reference::Trace, row: &str, jump: usize) -> Vec<(f32, String)> {
    row_errors(dir, trace, row, jump - 1..jump + 150)
}

/// The tips under the parent of `row`: each one's RMS error over chain length in `window`, with its chain's name.
fn row_errors(dir: &Path, trace: &reference::Trace, row: &str, window: std::ops::Range<usize>) -> Vec<(f32, String)> {
    let on_row = |tip: &str| tip.split('/').next() == Some(row);
    let errors: Vec<(f32, String)> = errors(dir, trace, window).into_iter().filter(|(_, t)| on_row(t)).collect();
    let tips = reference::rows(&dir.join("chains.tsv"));
    assert_eq!(errors.len(), tips.iter().filter(|r| on_row(&r[0])).count(), "{row}: a recorded tip is missing from the window");
    errors.into_iter().map(|(e, tip)| (e, chain(&tip).to_string())).collect()
}

/// Each named chain's worst error against its bound (and a note printed beside it): every chain in `errors` has a bound,
/// and every bound a chain.
fn check_bounds<'a>(bounds: impl IntoIterator<Item = (&'a str, f32, &'a str)>, errors: impl IntoIterator<Item = (f32, String)>) {
    let bounds: Vec<_> = bounds.into_iter().collect();
    let mut worst = BTreeMap::<String, f32>::new();
    for (e, name) in errors {
        assert!(e.is_finite(), "{name}: {e}");
        assert!(bounds.iter().any(|b| b.0 == name), "{name} has no bound");
        let w = worst.entry(name).or_default();
        *w = w.max(e);
    }
    let mut failed = vec![];
    for (name, bound, note) in bounds {
        let e = *worst.get(name).unwrap_or_else(|| panic!("the recording has no {name} tips"));
        eprintln!("{name:<26} {e:.4} (bound {bound}) {note}");
        if e > bound {
            failed.push(format!("{name} {note}: {e:.4} over {bound}"));
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

#[test]
fn chains_under_a_jumping_parent() {
    let dir = path("fixtures/reference/probe");
    let replay = replay("fixtures/reference/probe", "fixtures/unity-probe.glb", 0..450);
    let trace = replay.run(60.0);
    let errors = [("Jump", replay.first + 1), ("JumpLate", replay.first + 300)].into_iter().flat_map(|(row, jump)| {
        jump_row(&dir, &trace, row, jump)
            .into_iter()
            .map(move |(e, chain)| (e, chain.strip_prefix(row).unwrap_or_else(|| panic!("{chain} is not on its row")).to_string()))
    });
    check_bounds(JUMPS.iter().map(|&(name, bound)| (name, bound, "")), errors);
}

/// The probe's falloff rows (`Fixture.FalloffChains` and `Fixture.BentChains`, a long bone and eight short ones under full
/// gravity with full falloff, an angle limit and stretch, or with one of them left out) and the largest tip RMS error over
/// chain length any of its bones may show from the frame before its parent's jump through the 150 after (each measured,
/// with a margin). `Falloff` and `Bent` jump on the step after the first recorded frame, the `Late` rows once their chains
/// have settled. A bound above `GAP` is a gap in the core, not a tolerance.
const FALLOFFS: &[(&str, f32)] = &[
    ("FalloffFalloffBack", 0.005),
    ("FalloffFalloffDown", 0.045),
    ("FalloffFalloffSide", 0.02),
    ("FalloffHairBack", 0.005),
    ("FalloffHairBranchesBack", 0.01),
    ("FalloffHairBranchesDown", 0.01),
    ("FalloffHairBranchesSide", 0.015),
    ("FalloffHairDown", 0.01),
    ("FalloffHairEndpointBack", 0.01),
    ("FalloffHairEndpointDown", 0.01),
    ("FalloffHairEndpointSide", 0.01),
    ("FalloffHairNoFalloffBack", 0.01),
    ("FalloffHairNoFalloffDown", 0.01),
    ("FalloffHairNoFalloffSide", 0.01),
    ("FalloffHairNoLimitBack", 0.005),
    ("FalloffHairNoLimitDown", 0.015),
    ("FalloffHairNoLimitSide", 0.02),
    ("FalloffHairNoStretchBack", 0.005),
    ("FalloffHairNoStretchDown", 0.005),
    ("FalloffHairNoStretchSide", 0.005),
    ("FalloffHairRadiusBack", 0.005),
    ("FalloffHairRadiusDown", 0.01),
    ("FalloffHairRadiusSide", 0.02),
    ("FalloffHairSide", 0.01),
    ("FalloffHairSphereBack", 0.01),
    ("FalloffHairSphereDown", 0.015),
    ("FalloffHairSphereSide", 0.015),
    ("FalloffPlainBack", 0.005),
    ("FalloffPlainDown", 0.015),
    ("FalloffPlainSide", 0.005),
    ("FalloffStretchBack", 0.005),
    ("FalloffStretchDown", 0.02),
    ("FalloffStretchSide", 0.01),
    ("FalloffLateFalloffBack", 0.005),
    ("FalloffLateFalloffDown", 0.045),
    ("FalloffLateFalloffSide", 0.02),
    ("FalloffLateHairBack", 0.005),
    ("FalloffLateHairBranchesBack", 0.01),
    ("FalloffLateHairBranchesDown", 0.01),
    ("FalloffLateHairBranchesSide", 0.015),
    ("FalloffLateHairDown", 0.01),
    ("FalloffLateHairEndpointBack", 0.01),
    ("FalloffLateHairEndpointDown", 0.01),
    ("FalloffLateHairEndpointSide", 0.01),
    ("FalloffLateHairNoFalloffBack", 0.005),
    ("FalloffLateHairNoFalloffDown", 0.01),
    ("FalloffLateHairNoFalloffSide", 0.01),
    ("FalloffLateHairNoLimitBack", 0.005),
    ("FalloffLateHairNoLimitDown", 0.015),
    ("FalloffLateHairNoLimitSide", 0.02),
    ("FalloffLateHairNoStretchBack", 0.005),
    ("FalloffLateHairNoStretchDown", 0.005),
    ("FalloffLateHairNoStretchSide", 0.005),
    ("FalloffLateHairRadiusBack", 0.005),
    ("FalloffLateHairRadiusDown", 0.01),
    ("FalloffLateHairRadiusSide", 0.02),
    ("FalloffLateHairSide", 0.01),
    ("FalloffLateHairSphereBack", 0.03),
    ("FalloffLateHairSphereDown", 0.015),
    ("FalloffLateHairSphereSide", 0.01),
    ("FalloffLatePlainBack", 0.005),
    ("FalloffLatePlainDown", 0.015),
    ("FalloffLatePlainSide", 0.005),
    ("FalloffLateStretchBack", 0.005),
    ("FalloffLateStretchDown", 0.02),
    ("FalloffLateStretchSide", 0.01),
    ("BentAngleCurlBack", 0.005),
    ("BentAngleCurlDown", 0.005),
    ("BentAngleCurlSide", 0.005),
    ("BentAngleInBack", 0.005),
    ("BentAngleInDown", 0.01),
    ("BentAngleInSide", 0.005),
    ("BentAngleOutBack", 0.005),
    ("BentAngleOutDown", 0.01),
    ("BentAngleOutSide", 0.005),
    ("BentFalloffAngleCurlBack", 0.01),
    ("BentFalloffAngleCurlDown", 0.005),
    ("BentFalloffAngleCurlSide", 0.015),
    ("BentFalloffAngleInBack", 0.005),
    ("BentFalloffAngleInDown", 0.01),
    ("BentFalloffAngleInSide", 0.005),
    ("BentFalloffAngleOutBack", 0.005),
    ("BentFalloffAngleOutDown", 0.01),
    ("BentFalloffAngleOutSide", 0.01),
    ("BentHairCurlBack", 0.01),
    ("BentHairCurlDown", 0.01),
    ("BentHairCurlSide", 0.01),
    ("BentHairInBack", 0.005),
    ("BentHairInDown", 0.015),
    ("BentHairInSide", 0.005),
    ("BentHairNoFalloffCurlBack", 0.01),
    ("BentHairNoFalloffCurlDown", 0.01),
    ("BentHairNoFalloffCurlSide", 0.015),
    ("BentHairNoFalloffInBack", 0.01),
    ("BentHairNoFalloffInDown", 0.01),
    ("BentHairNoFalloffInSide", 0.01),
    ("BentHairNoFalloffOutBack", 0.01),
    ("BentHairNoFalloffOutDown", 0.005),
    ("BentHairNoFalloffOutSide", 0.01),
    ("BentHairNoLimitCurlBack", 0.005),
    ("BentHairNoLimitCurlDown", 0.005),
    ("BentHairNoLimitCurlSide", 0.017),
    ("BentHairNoLimitInBack", 0.005),
    ("BentHairNoLimitInDown", 0.005),
    ("BentHairNoLimitInSide", 0.015),
    ("BentHairNoLimitOutBack", 0.005),
    ("BentHairNoLimitOutDown", 0.015),
    ("BentHairNoLimitOutSide", 0.015),
    ("BentHairOutBack", 0.005),
    ("BentHairOutDown", 0.01),
    ("BentHairOutSide", 0.01),
    ("BentLateAngleCurlBack", 0.005),
    ("BentLateAngleCurlDown", 0.005),
    ("BentLateAngleCurlSide", 0.005),
    ("BentLateAngleInBack", 0.005),
    ("BentLateAngleInDown", 0.01),
    ("BentLateAngleInSide", 0.005),
    ("BentLateAngleOutBack", 0.005),
    ("BentLateAngleOutDown", 0.01),
    ("BentLateAngleOutSide", 0.005),
    ("BentLateFalloffAngleCurlBack", 0.01),
    ("BentLateFalloffAngleCurlDown", 0.005),
    ("BentLateFalloffAngleCurlSide", 0.015),
    ("BentLateFalloffAngleInBack", 0.005),
    ("BentLateFalloffAngleInDown", 0.01),
    ("BentLateFalloffAngleInSide", 0.005),
    ("BentLateFalloffAngleOutBack", 0.005),
    ("BentLateFalloffAngleOutDown", 0.01),
    ("BentLateFalloffAngleOutSide", 0.01),
    ("BentLateHairCurlBack", 0.01),
    ("BentLateHairCurlDown", 0.01),
    ("BentLateHairCurlSide", 0.01),
    ("BentLateHairInBack", 0.005),
    ("BentLateHairInDown", 0.015),
    ("BentLateHairInSide", 0.005),
    ("BentLateHairNoFalloffCurlBack", 0.01),
    ("BentLateHairNoFalloffCurlDown", 0.01),
    ("BentLateHairNoFalloffCurlSide", 0.01),
    ("BentLateHairNoFalloffInBack", 0.005),
    ("BentLateHairNoFalloffInDown", 0.01),
    ("BentLateHairNoFalloffInSide", 0.01),
    ("BentLateHairNoFalloffOutBack", 0.005),
    ("BentLateHairNoFalloffOutDown", 0.01),
    ("BentLateHairNoFalloffOutSide", 0.01),
    ("BentLateHairNoLimitCurlBack", 0.005),
    ("BentLateHairNoLimitCurlDown", 0.005),
    ("BentLateHairNoLimitCurlSide", 0.02),
    ("BentLateHairNoLimitInBack", 0.005),
    ("BentLateHairNoLimitInDown", 0.005),
    ("BentLateHairNoLimitInSide", 0.015),
    ("BentLateHairNoLimitOutBack", 0.005),
    ("BentLateHairNoLimitOutDown", 0.015),
    ("BentLateHairNoLimitOutSide", 0.015),
    ("BentLateHairOutBack", 0.005),
    ("BentLateHairOutDown", 0.01),
    ("BentLateHairOutSide", 0.01),
];

/// The falloff rows and the frame each one's parent jumps on, after the first recorded frame.
const FALLOFF_ROWS: [(&str, usize); 4] = [("Falloff", 1), ("FalloffLate", 300), ("Bent", 1), ("BentLate", 300)];

#[test]
fn chains_with_falloff_under_a_jumping_parent() {
    let dir = path("fixtures/reference/probe");
    let replay = replay("fixtures/reference/probe", "fixtures/unity-probe.glb", 0..450);
    let trace = replay.run(60.0);
    let errors = FALLOFF_ROWS.iter().flat_map(|&(row, jump)| jump_row(&dir, &trace, row, replay.first + jump));
    check_bounds(FALLOFFS.iter().map(|&(name, bound)| (name, bound, "")), errors);
}

/// The probe's settle rows (`Fixture.SettleChains`: a 10 cm bone, or two 5 cm bones with the second bent 30° from the
/// first, leading forward and level, 45° down or up, or to the side, at gravity and falloff in hundredths as their names
/// give), each tilted at load by the degrees its name gives about X, Y or Z (`m` for negative) and levelled on frame 300,
/// so each bone's rest turns from its orientation at reset. A bound is the largest tip RMS error over chain length any of
/// a chain's bones may show from the frame before the turn through the 150 after (each measured, with a margin); one
/// above `GAP` is a gap in the core, not a tolerance. Levelling the rows turned about Y or Z also carries each root away
/// from the row's middle through the turn, up to 0.85 m in one step on the 90° row; most of the gaps are on the rows
/// turned 60° and 90° about the vertical, where a level bone swings in the level plane, out of gravity's reach.
const SETTLES: &[(&str, f32)] = &[
    ("SettleX10BentG100F100Down45", 0.005),
    ("SettleX10BentG100F100Level", 0.005),
    ("SettleX10BentG100F100Side", 0.005),
    ("SettleX10BentG100F100Up45", 0.005),
    ("SettleX10BentG100F50Down45", 0.005),
    ("SettleX10BentG100F50Level", 0.005),
    ("SettleX10BentG100F50Side", 0.005),
    ("SettleX10BentG100F50Up45", 0.005),
    ("SettleX10BentG50F100Down45", 0.005),
    ("SettleX10BentG50F100Level", 0.005),
    ("SettleX10BentG50F100Side", 0.005),
    ("SettleX10BentG50F100Up45", 0.005),
    ("SettleX10OneG100F100Down45", 0.005),
    ("SettleX10OneG100F100Level", 0.005),
    ("SettleX10OneG100F100Side", 0.005),
    ("SettleX10OneG100F100Up45", 0.005),
    ("SettleX10OneG100F50Down45", 0.005),
    ("SettleX10OneG100F50Level", 0.005),
    ("SettleX10OneG100F50Side", 0.005),
    ("SettleX10OneG100F50Up45", 0.005),
    ("SettleX10OneG50F100Down45", 0.005),
    ("SettleX10OneG50F100Level", 0.005),
    ("SettleX10OneG50F100Side", 0.005),
    ("SettleX10OneG50F100Up45", 0.005),
    ("SettleXm10BentG100F100Down45", 0.005),
    ("SettleXm10BentG100F100Level", 0.005),
    ("SettleXm10BentG100F100Side", 0.005),
    ("SettleXm10BentG100F100Up45", 0.005),
    ("SettleXm10BentG100F50Down45", 0.005),
    ("SettleXm10BentG100F50Level", 0.005),
    ("SettleXm10BentG100F50Side", 0.005),
    ("SettleXm10BentG100F50Up45", 0.005),
    ("SettleXm10BentG50F100Down45", 0.005),
    ("SettleXm10BentG50F100Level", 0.005),
    ("SettleXm10BentG50F100Side", 0.005),
    ("SettleXm10BentG50F100Up45", 0.005),
    ("SettleXm10OneG100F100Down45", 0.005),
    ("SettleXm10OneG100F100Level", 0.005),
    ("SettleXm10OneG100F100Side", 0.005),
    ("SettleXm10OneG100F100Up45", 0.005),
    ("SettleXm10OneG100F50Down45", 0.005),
    ("SettleXm10OneG100F50Level", 0.005),
    ("SettleXm10OneG100F50Side", 0.005),
    ("SettleXm10OneG100F50Up45", 0.005),
    ("SettleXm10OneG50F100Down45", 0.005),
    ("SettleXm10OneG50F100Level", 0.005),
    ("SettleXm10OneG50F100Side", 0.005),
    ("SettleXm10OneG50F100Up45", 0.005),
    ("SettleX30BentG100F100Down45", 0.005),
    ("SettleX30BentG100F100Level", 0.005),
    ("SettleX30BentG100F100Side", 0.005),
    ("SettleX30BentG100F100Up45", 0.005),
    ("SettleX30BentG100F50Down45", 0.005),
    ("SettleX30BentG100F50Level", 0.01),
    ("SettleX30BentG100F50Side", 0.005),
    ("SettleX30BentG100F50Up45", 0.005),
    ("SettleX30BentG50F100Down45", 0.005),
    ("SettleX30BentG50F100Level", 0.005),
    ("SettleX30BentG50F100Side", 0.005),
    ("SettleX30BentG50F100Up45", 0.005),
    ("SettleX30OneG100F100Down45", 0.005),
    ("SettleX30OneG100F100Level", 0.005),
    ("SettleX30OneG100F100Side", 0.005),
    ("SettleX30OneG100F100Up45", 0.005),
    ("SettleX30OneG100F50Down45", 0.005),
    ("SettleX30OneG100F50Level", 0.01),
    ("SettleX30OneG100F50Side", 0.005),
    ("SettleX30OneG100F50Up45", 0.005),
    ("SettleX30OneG50F100Down45", 0.005),
    ("SettleX30OneG50F100Level", 0.005),
    ("SettleX30OneG50F100Side", 0.005),
    ("SettleX30OneG50F100Up45", 0.005),
    ("SettleXm30BentG100F100Down45", 0.005),
    ("SettleXm30BentG100F100Level", 0.03),
    ("SettleXm30BentG100F100Side", 0.015),
    ("SettleXm30BentG100F100Up45", 0.055),
    ("SettleXm30BentG100F50Down45", 0.005),
    ("SettleXm30BentG100F50Level", 0.005),
    ("SettleXm30BentG100F50Side", 0.005),
    ("SettleXm30BentG100F50Up45", 0.005),
    ("SettleXm30BentG50F100Down45", 0.005),
    ("SettleXm30BentG50F100Level", 0.005),
    ("SettleXm30BentG50F100Side", 0.005),
    ("SettleXm30BentG50F100Up45", 0.005),
    ("SettleXm30OneG100F100Down45", 0.005),
    ("SettleXm30OneG100F100Level", 0.03),
    ("SettleXm30OneG100F100Side", 0.005),
    ("SettleXm30OneG100F100Up45", 0.055),
    ("SettleXm30OneG100F50Down45", 0.005),
    ("SettleXm30OneG100F50Level", 0.005),
    ("SettleXm30OneG100F50Side", 0.005),
    ("SettleXm30OneG100F50Up45", 0.005),
    ("SettleXm30OneG50F100Down45", 0.005),
    ("SettleXm30OneG50F100Level", 0.005),
    ("SettleXm30OneG50F100Side", 0.005),
    ("SettleXm30OneG50F100Up45", 0.005),
    ("SettleY10BentG100F100Down45", 0.005),
    ("SettleY10BentG100F100Level", 0.005),
    ("SettleY10BentG100F100Side", 0.01),
    ("SettleY10BentG100F100Up45", 0.005),
    ("SettleY10BentG100F50Down45", 0.005),
    ("SettleY10BentG100F50Level", 0.02),
    ("SettleY10BentG100F50Side", 0.015),
    ("SettleY10BentG100F50Up45", 0.005),
    ("SettleY10BentG50F100Down45", 0.005),
    ("SettleY10BentG50F100Level", 0.005),
    ("SettleY10BentG50F100Side", 0.01),
    ("SettleY10BentG50F100Up45", 0.005),
    ("SettleY10OneG100F100Down45", 0.005),
    ("SettleY10OneG100F100Level", 0.005),
    ("SettleY10OneG100F100Side", 0.005),
    ("SettleY10OneG100F100Up45", 0.005),
    ("SettleY10OneG100F50Down45", 0.005),
    ("SettleY10OneG100F50Level", 0.015),
    ("SettleY10OneG100F50Side", 0.005),
    ("SettleY10OneG100F50Up45", 0.005),
    ("SettleY10OneG50F100Down45", 0.005),
    ("SettleY10OneG50F100Level", 0.005),
    ("SettleY10OneG50F100Side", 0.005),
    ("SettleY10OneG50F100Up45", 0.005),
    ("SettleY30BentG100F100Down45", 0.01),
    ("SettleY30BentG100F100Level", 0.055),
    ("SettleY30BentG100F100Side", 0.07),
    ("SettleY30BentG100F100Up45", 0.075),
    ("SettleY30BentG100F50Down45", 0.005),
    ("SettleY30BentG100F50Level", 0.03),
    ("SettleY30BentG100F50Side", 0.085),
    ("SettleY30BentG100F50Up45", 0.02),
    ("SettleY30BentG50F100Down45", 0.005),
    ("SettleY30BentG50F100Level", 0.045),
    ("SettleY30BentG50F100Side", 0.08),
    ("SettleY30BentG50F100Up45", 0.15),
    ("SettleY30OneG100F100Down45", 0.01),
    ("SettleY30OneG100F100Level", 0.03),
    ("SettleY30OneG100F100Side", 0.015),
    ("SettleY30OneG100F100Up45", 0.005),
    ("SettleY30OneG100F50Down45", 0.005),
    ("SettleY30OneG100F50Level", 0.02),
    ("SettleY30OneG100F50Side", 0.01),
    ("SettleY30OneG100F50Up45", 0.005),
    ("SettleY30OneG50F100Down45", 0.01),
    ("SettleY30OneG50F100Level", 0.025),
    ("SettleY30OneG50F100Side", 0.015),
    ("SettleY30OneG50F100Up45", 0.005),
    ("SettleY60BentG100F100Down45", 0.055),
    ("SettleY60BentG100F100Level", 0.21),
    ("SettleY60BentG100F100Side", 0.395),
    ("SettleY60BentG100F100Up45", 0.04),
    ("SettleY60BentG100F50Down45", 0.01),
    ("SettleY60BentG100F50Level", 0.175),
    ("SettleY60BentG100F50Side", 0.205),
    ("SettleY60BentG100F50Up45", 0.125),
    ("SettleY60BentG50F100Down45", 0.03),
    ("SettleY60BentG50F100Level", 0.195),
    ("SettleY60BentG50F100Side", 0.385),
    ("SettleY60BentG50F100Up45", 0.41),
    ("SettleY60OneG100F100Down45", 0.055),
    ("SettleY60OneG100F100Level", 0.145),
    ("SettleY60OneG100F100Side", 0.07),
    ("SettleY60OneG100F100Up45", 0.005),
    ("SettleY60OneG100F50Down45", 0.025),
    ("SettleY60OneG100F50Level", 0.095),
    ("SettleY60OneG100F50Side", 0.11),
    ("SettleY60OneG100F50Up45", 0.01),
    ("SettleY60OneG50F100Down45", 0.04),
    ("SettleY60OneG50F100Level", 0.13),
    ("SettleY60OneG50F100Side", 0.09),
    ("SettleY60OneG50F100Up45", 0.005),
    ("SettleY90BentG100F100Down45", 0.135),
    ("SettleY90BentG100F100Level", 0.205),
    ("SettleY90BentG100F100Side", 0.3),
    ("SettleY90BentG100F100Up45", 0.11),
    ("SettleY90BentG100F50Down45", 0.025),
    ("SettleY90BentG100F50Level", 0.29),
    ("SettleY90BentG100F50Side", 0.31),
    ("SettleY90BentG100F50Up45", 0.3),
    ("SettleY90BentG50F100Down45", 0.075),
    ("SettleY90BentG50F100Level", 0.185),
    ("SettleY90BentG50F100Side", 0.28),
    ("SettleY90BentG50F100Up45", 0.625),
    ("SettleY90OneG100F100Down45", 0.135),
    ("SettleY90OneG100F100Level", 0.16),
    ("SettleY90OneG100F100Side", 0.205),
    ("SettleY90OneG100F100Up45", 0.01),
    ("SettleY90OneG100F50Down45", 0.07),
    ("SettleY90OneG100F50Level", 0.225),
    ("SettleY90OneG100F50Side", 0.29),
    ("SettleY90OneG100F50Up45", 0.02),
    ("SettleY90OneG50F100Down45", 0.1),
    ("SettleY90OneG50F100Level", 0.175),
    ("SettleY90OneG50F100Side", 0.25),
    ("SettleY90OneG50F100Up45", 0.005),
    ("SettleZ10BentG100F100Down45", 0.005),
    ("SettleZ10BentG100F100Level", 0.025),
    ("SettleZ10BentG100F100Side", 0.005),
    ("SettleZ10BentG100F100Up45", 0.005),
    ("SettleZ10BentG100F50Down45", 0.005),
    ("SettleZ10BentG100F50Level", 0.005),
    ("SettleZ10BentG100F50Side", 0.035),
    ("SettleZ10BentG100F50Up45", 0.005),
    ("SettleZ10BentG50F100Down45", 0.005),
    ("SettleZ10BentG50F100Level", 0.01),
    ("SettleZ10BentG50F100Side", 0.01),
    ("SettleZ10BentG50F100Up45", 0.005),
    ("SettleZ10OneG100F100Down45", 0.005),
    ("SettleZ10OneG100F100Level", 0.015),
    ("SettleZ10OneG100F100Side", 0.005),
    ("SettleZ10OneG100F100Up45", 0.005),
    ("SettleZ10OneG100F50Down45", 0.005),
    ("SettleZ10OneG100F50Level", 0.005),
    ("SettleZ10OneG100F50Side", 0.005),
    ("SettleZ10OneG100F50Up45", 0.005),
    ("SettleZ10OneG50F100Down45", 0.005),
    ("SettleZ10OneG50F100Level", 0.01),
    ("SettleZ10OneG50F100Side", 0.005),
    ("SettleZ10OneG50F100Up45", 0.005),
    ("SettleZ30BentG100F100Down45", 0.01),
    ("SettleZ30BentG100F100Level", 0.13),
    ("SettleZ30BentG100F100Side", 0.195),
    ("SettleZ30BentG100F100Up45", 0.01),
    ("SettleZ30BentG100F50Down45", 0.005),
    ("SettleZ30BentG100F50Level", 0.04),
    ("SettleZ30BentG100F50Side", 0.59),
    ("SettleZ30BentG100F50Up45", 0.015),
    ("SettleZ30BentG50F100Down45", 0.005),
    ("SettleZ30BentG50F100Level", 0.04),
    ("SettleZ30BentG50F100Side", 0.095),
    ("SettleZ30BentG50F100Up45", 0.015),
    ("SettleZ30OneG100F100Down45", 0.01),
    ("SettleZ30OneG100F100Level", 0.09),
    ("SettleZ30OneG100F100Side", 0.035),
    ("SettleZ30OneG100F100Up45", 0.005),
    ("SettleZ30OneG100F50Down45", 0.01),
    ("SettleZ30OneG100F50Level", 0.025),
    ("SettleZ30OneG100F50Side", 0.02),
    ("SettleZ30OneG100F50Up45", 0.005),
    ("SettleZ30OneG50F100Down45", 0.01),
    ("SettleZ30OneG50F100Level", 0.02),
    ("SettleZ30OneG50F100Side", 0.015),
    ("SettleZ30OneG50F100Up45", 0.005),
];

/// The settle rows, which the harness levels on frame 300.
const SETTLE_ROWS: [&str; 10] = ["SettleX10", "SettleXm10", "SettleX30", "SettleXm30", "SettleY10", "SettleY30", "SettleY60", "SettleY90", "SettleZ10", "SettleZ30"];

#[test]
fn chains_with_falloff_whose_parent_turns_after_reset() {
    let dir = path("fixtures/reference/probe");
    let replay = replay("fixtures/reference/probe", "fixtures/unity-probe.glb", 0..450);
    let trace = replay.run(60.0);
    let errors = SETTLE_ROWS.iter().flat_map(|row| jump_row(&dir, &trace, row, replay.first + 300));
    check_bounds(SETTLES.iter().map(|&(name, bound)| (name, bound, "")), errors);
}

/// The rows of `Fixture.JumpCases`, each jumping its parent by the size its name gives in cm, along the bones, against
/// them or across them, once its chains have settled. The first nine hold pull 0.1 and spring 0.3; the next 24 hold the pull
/// and spring their names give in hundredths; the next 60 hold pull 0.1 and vary one of stiffness, immobile, stretch with
/// stretch motion, or gravity with falloff, at the spring their names give, each value in hundredths; the next six hold
/// bones shorter than the jump hanging from a simulated bone (`Fixture.JumpBehind`); the last 48 hold pull 0.1 and the
/// stiffness, immobile and spring their names give together (`Fixture.JumpStiffImmobile`).
const CASE_ROWS: &[&str] = &[
    "JumpAlong3", "JumpAlong8", "JumpAlong20", "JumpAgainst3", "JumpAgainst8", "JumpAgainst20", "JumpAcross3", "JumpAcross8", "JumpAcross20",
    "JumpAlong8Pull0Spring0", "JumpAlong8Pull0Spring90", "JumpAlong8Pull30Spring0", "JumpAlong8Pull30Spring90",
    "JumpAlong20Pull0Spring0", "JumpAlong20Pull0Spring90", "JumpAlong20Pull30Spring0", "JumpAlong20Pull30Spring90",
    "JumpAgainst8Pull0Spring0", "JumpAgainst8Pull0Spring90", "JumpAgainst8Pull30Spring0", "JumpAgainst8Pull30Spring90",
    "JumpAgainst20Pull0Spring0", "JumpAgainst20Pull0Spring90", "JumpAgainst20Pull30Spring0", "JumpAgainst20Pull30Spring90",
    "JumpAcross8Pull0Spring0", "JumpAcross8Pull0Spring90", "JumpAcross8Pull30Spring0", "JumpAcross8Pull30Spring90",
    "JumpAcross20Pull0Spring0", "JumpAcross20Pull0Spring90", "JumpAcross20Pull30Spring0", "JumpAcross20Pull30Spring90",
    "JumpAlong8Stiff10Spring30", "JumpAlong8Stiff10Spring70", "JumpAlong8Stiff30Spring30", "JumpAlong8Stiff30Spring70", "JumpAlong8Immobile10Spring30",
    "JumpAlong8Immobile10Spring70", "JumpAlong8Immobile40Spring30", "JumpAlong8Immobile40Spring70", "JumpAlong8Stretch50Motion15Spring30", "JumpAlong8Gravity90Falloff80Spring30",
    "JumpAlong20Stiff10Spring30", "JumpAlong20Stiff10Spring70", "JumpAlong20Stiff30Spring30", "JumpAlong20Stiff30Spring70", "JumpAlong20Immobile10Spring30",
    "JumpAlong20Immobile10Spring70", "JumpAlong20Immobile40Spring30", "JumpAlong20Immobile40Spring70", "JumpAlong20Stretch50Motion15Spring30", "JumpAlong20Gravity90Falloff80Spring30",
    "JumpAgainst8Stiff10Spring30", "JumpAgainst8Stiff10Spring70", "JumpAgainst8Stiff30Spring30", "JumpAgainst8Stiff30Spring70", "JumpAgainst8Immobile10Spring30",
    "JumpAgainst8Immobile10Spring70", "JumpAgainst8Immobile40Spring30", "JumpAgainst8Immobile40Spring70", "JumpAgainst8Stretch50Motion15Spring30", "JumpAgainst8Gravity90Falloff80Spring30",
    "JumpAgainst20Stiff10Spring30", "JumpAgainst20Stiff10Spring70", "JumpAgainst20Stiff30Spring30", "JumpAgainst20Stiff30Spring70", "JumpAgainst20Immobile10Spring30",
    "JumpAgainst20Immobile10Spring70", "JumpAgainst20Immobile40Spring30", "JumpAgainst20Immobile40Spring70", "JumpAgainst20Stretch50Motion15Spring30", "JumpAgainst20Gravity90Falloff80Spring30",
    "JumpAcross8Stiff10Spring30", "JumpAcross8Stiff10Spring70", "JumpAcross8Stiff30Spring30", "JumpAcross8Stiff30Spring70", "JumpAcross8Immobile10Spring30",
    "JumpAcross8Immobile10Spring70", "JumpAcross8Immobile40Spring30", "JumpAcross8Immobile40Spring70", "JumpAcross8Stretch50Motion15Spring30", "JumpAcross8Gravity90Falloff80Spring30",
    "JumpAcross20Stiff10Spring30", "JumpAcross20Stiff10Spring70", "JumpAcross20Stiff30Spring30", "JumpAcross20Stiff30Spring70", "JumpAcross20Immobile10Spring30",
    "JumpAcross20Immobile10Spring70", "JumpAcross20Immobile40Spring30", "JumpAcross20Immobile40Spring70", "JumpAcross20Stretch50Motion15Spring30", "JumpAcross20Gravity90Falloff80Spring30",
    "JumpAlong8Behind", "JumpAlong20Behind", "JumpAgainst8Behind", "JumpAgainst20Behind", "JumpAcross8Behind", "JumpAcross20Behind",
    "JumpAlong8Stiff10Immobile10Spring30", "JumpAlong8Stiff10Immobile10Spring70", "JumpAlong8Stiff10Immobile40Spring30", "JumpAlong8Stiff10Immobile40Spring70",
    "JumpAlong8Stiff30Immobile10Spring30", "JumpAlong8Stiff30Immobile10Spring70", "JumpAlong8Stiff30Immobile40Spring30", "JumpAlong8Stiff30Immobile40Spring70",
    "JumpAlong20Stiff10Immobile10Spring30", "JumpAlong20Stiff10Immobile10Spring70", "JumpAlong20Stiff10Immobile40Spring30", "JumpAlong20Stiff10Immobile40Spring70",
    "JumpAlong20Stiff30Immobile10Spring30", "JumpAlong20Stiff30Immobile10Spring70", "JumpAlong20Stiff30Immobile40Spring30", "JumpAlong20Stiff30Immobile40Spring70",
    "JumpAgainst8Stiff10Immobile10Spring30", "JumpAgainst8Stiff10Immobile10Spring70", "JumpAgainst8Stiff10Immobile40Spring30", "JumpAgainst8Stiff10Immobile40Spring70",
    "JumpAgainst8Stiff30Immobile10Spring30", "JumpAgainst8Stiff30Immobile10Spring70", "JumpAgainst8Stiff30Immobile40Spring30", "JumpAgainst8Stiff30Immobile40Spring70",
    "JumpAgainst20Stiff10Immobile10Spring30", "JumpAgainst20Stiff10Immobile10Spring70", "JumpAgainst20Stiff10Immobile40Spring30", "JumpAgainst20Stiff10Immobile40Spring70",
    "JumpAgainst20Stiff30Immobile10Spring30", "JumpAgainst20Stiff30Immobile10Spring70", "JumpAgainst20Stiff30Immobile40Spring30", "JumpAgainst20Stiff30Immobile40Spring70",
    "JumpAcross8Stiff10Immobile10Spring30", "JumpAcross8Stiff10Immobile10Spring70", "JumpAcross8Stiff10Immobile40Spring30", "JumpAcross8Stiff10Immobile40Spring70",
    "JumpAcross8Stiff30Immobile10Spring30", "JumpAcross8Stiff30Immobile10Spring70", "JumpAcross8Stiff30Immobile40Spring30", "JumpAcross8Stiff30Immobile40Spring70",
    "JumpAcross20Stiff10Immobile10Spring30", "JumpAcross20Stiff10Immobile10Spring70", "JumpAcross20Stiff10Immobile40Spring30", "JumpAcross20Stiff10Immobile40Spring70",
    "JumpAcross20Stiff30Immobile10Spring30", "JumpAcross20Stiff30Immobile10Spring70", "JumpAcross20Stiff30Immobile40Spring30", "JumpAcross20Stiff30Immobile40Spring70",
];

/// Each chain of `CASE_ROWS` by row and name, and the largest tip RMS error over chain length any of its bones may show
/// from the frame before its parent's jump through the 150 after (each measured, with a margin). A bound above `GAP` is a
/// gap in the core, not a tolerance.
const CASES: &[(&str, f32)] = &[
    ("JumpAlong3OneBone2", 0.015),
    ("JumpAlong3OneBone2Angle", 0.01),
    ("JumpAlong3Endpoint2", 0.01),
    ("JumpAlong3Endpoint2Angle", 0.005),
    ("JumpAlong3Branches2", 0.01),
    ("JumpAlong3Branches2Angle", 0.005),
    ("JumpAlong3OneBone4", 0.005),
    ("JumpAlong3OneBone4Angle", 0.005),
    ("JumpAlong3Endpoint4", 0.005),
    ("JumpAlong3Endpoint4Angle", 0.005),
    ("JumpAlong3Branches4", 0.005),
    ("JumpAlong3Branches4Angle", 0.005),
    ("JumpAlong3OneBone6", 0.005),
    ("JumpAlong3OneBone6Angle", 0.005),
    ("JumpAlong3Endpoint6", 0.005),
    ("JumpAlong3Endpoint6Angle", 0.005),
    ("JumpAlong3Branches6", 0.005),
    ("JumpAlong3Branches6Angle", 0.005),
    ("JumpAlong3OneBone10", 0.005),
    ("JumpAlong3OneBone10Angle", 0.005),
    ("JumpAlong3Endpoint10", 0.005),
    ("JumpAlong3Endpoint10Angle", 0.005),
    ("JumpAlong3Branches10", 0.005),
    ("JumpAlong3Branches10Angle", 0.005),
    ("JumpAlong3OneBone20", 0.005),
    ("JumpAlong3OneBone20Angle", 0.005),
    ("JumpAlong3Endpoint20", 0.005),
    ("JumpAlong3Endpoint20Angle", 0.005),
    ("JumpAlong3Branches20", 0.005),
    ("JumpAlong3Branches20Angle", 0.005),
    ("JumpAlong8OneBone2", 0.015),
    ("JumpAlong8OneBone2Angle", 0.01),
    ("JumpAlong8Endpoint2", 0.015),
    ("JumpAlong8Endpoint2Angle", 0.01),
    ("JumpAlong8Branches2", 0.01),
    ("JumpAlong8Branches2Angle", 0.005),
    ("JumpAlong8OneBone4", 0.015),
    ("JumpAlong8OneBone4Angle", 0.01),
    ("JumpAlong8Endpoint4", 0.01),
    ("JumpAlong8Endpoint4Angle", 0.01),
    ("JumpAlong8Branches4", 0.01),
    ("JumpAlong8Branches4Angle", 0.005),
    ("JumpAlong8OneBone6", 0.015),
    ("JumpAlong8OneBone6Angle", 0.01),
    ("JumpAlong8Endpoint6", 0.01),
    ("JumpAlong8Endpoint6Angle", 0.005),
    ("JumpAlong8Branches6", 0.01),
    ("JumpAlong8Branches6Angle", 0.005),
    ("JumpAlong8OneBone10", 0.005),
    ("JumpAlong8OneBone10Angle", 0.005),
    ("JumpAlong8Endpoint10", 0.005),
    ("JumpAlong8Endpoint10Angle", 0.01),
    ("JumpAlong8Branches10", 0.005),
    ("JumpAlong8Branches10Angle", 0.005),
    ("JumpAlong8OneBone20", 0.005),
    ("JumpAlong8OneBone20Angle", 0.005),
    ("JumpAlong8Endpoint20", 0.005),
    ("JumpAlong8Endpoint20Angle", 0.005),
    ("JumpAlong8Branches20", 0.005),
    ("JumpAlong8Branches20Angle", 0.005),
    ("JumpAlong20OneBone2", 0.015),
    ("JumpAlong20OneBone2Angle", 0.01),
    ("JumpAlong20Endpoint2", 0.01),
    ("JumpAlong20Endpoint2Angle", 0.01),
    ("JumpAlong20Branches2", 0.01),
    ("JumpAlong20Branches2Angle", 0.01),
    ("JumpAlong20OneBone4", 0.015),
    ("JumpAlong20OneBone4Angle", 0.01),
    ("JumpAlong20Endpoint4", 0.015),
    ("JumpAlong20Endpoint4Angle", 0.01),
    ("JumpAlong20Branches4", 0.01),
    ("JumpAlong20Branches4Angle", 0.01),
    ("JumpAlong20OneBone6", 0.015),
    ("JumpAlong20OneBone6Angle", 0.01),
    ("JumpAlong20Endpoint6", 0.015),
    ("JumpAlong20Endpoint6Angle", 0.01),
    ("JumpAlong20Branches6", 0.01),
    ("JumpAlong20Branches6Angle", 0.005),
    ("JumpAlong20OneBone10", 0.015),
    ("JumpAlong20OneBone10Angle", 0.01),
    ("JumpAlong20Endpoint10", 0.01),
    ("JumpAlong20Endpoint10Angle", 0.01),
    ("JumpAlong20Branches10", 0.01),
    ("JumpAlong20Branches10Angle", 0.005),
    ("JumpAlong20OneBone20", 0.01),
    ("JumpAlong20OneBone20Angle", 0.01),
    ("JumpAlong20Endpoint20", 0.01),
    ("JumpAlong20Endpoint20Angle", 0.01),
    ("JumpAlong20Branches20", 0.005),
    ("JumpAlong20Branches20Angle", 0.005),
    ("JumpAgainst3OneBone2", 0.005),
    ("JumpAgainst3OneBone2Angle", 0.005),
    ("JumpAgainst3Endpoint2", 0.005),
    ("JumpAgainst3Endpoint2Angle", 0.005),
    ("JumpAgainst3Branches2", 0.005),
    ("JumpAgainst3Branches2Angle", 0.005),
    ("JumpAgainst3OneBone4", 0.005),
    ("JumpAgainst3OneBone4Angle", 0.005),
    ("JumpAgainst3Endpoint4", 0.005),
    ("JumpAgainst3Endpoint4Angle", 0.005),
    ("JumpAgainst3Branches4", 0.005),
    ("JumpAgainst3Branches4Angle", 0.005),
    ("JumpAgainst3OneBone6", 0.005),
    ("JumpAgainst3OneBone6Angle", 0.005),
    ("JumpAgainst3Endpoint6", 0.005),
    ("JumpAgainst3Endpoint6Angle", 0.005),
    ("JumpAgainst3Branches6", 0.005),
    ("JumpAgainst3Branches6Angle", 0.005),
    ("JumpAgainst3OneBone10", 0.005),
    ("JumpAgainst3OneBone10Angle", 0.005),
    ("JumpAgainst3Endpoint10", 0.005),
    ("JumpAgainst3Endpoint10Angle", 0.005),
    ("JumpAgainst3Branches10", 0.005),
    ("JumpAgainst3Branches10Angle", 0.005),
    ("JumpAgainst3OneBone20", 0.005),
    ("JumpAgainst3OneBone20Angle", 0.005),
    ("JumpAgainst3Endpoint20", 0.005),
    ("JumpAgainst3Endpoint20Angle", 0.005),
    ("JumpAgainst3Branches20", 0.005),
    ("JumpAgainst3Branches20Angle", 0.005),
    ("JumpAgainst8OneBone2", 0.005),
    ("JumpAgainst8OneBone2Angle", 0.005),
    ("JumpAgainst8Endpoint2", 0.005),
    ("JumpAgainst8Endpoint2Angle", 0.005),
    ("JumpAgainst8Branches2", 0.005),
    ("JumpAgainst8Branches2Angle", 0.005),
    ("JumpAgainst8OneBone4", 0.005),
    ("JumpAgainst8OneBone4Angle", 0.005),
    ("JumpAgainst8Endpoint4", 0.005),
    ("JumpAgainst8Endpoint4Angle", 0.005),
    ("JumpAgainst8Branches4", 0.005),
    ("JumpAgainst8Branches4Angle", 0.005),
    ("JumpAgainst8OneBone6", 0.005),
    ("JumpAgainst8OneBone6Angle", 0.005),
    ("JumpAgainst8Endpoint6", 0.005),
    ("JumpAgainst8Endpoint6Angle", 0.005),
    ("JumpAgainst8Branches6", 0.005),
    ("JumpAgainst8Branches6Angle", 0.005),
    ("JumpAgainst8OneBone10", 0.005),
    ("JumpAgainst8OneBone10Angle", 0.005),
    ("JumpAgainst8Endpoint10", 0.005),
    ("JumpAgainst8Endpoint10Angle", 0.005),
    ("JumpAgainst8Branches10", 0.005),
    ("JumpAgainst8Branches10Angle", 0.005),
    ("JumpAgainst8OneBone20", 0.005),
    ("JumpAgainst8OneBone20Angle", 0.005),
    ("JumpAgainst8Endpoint20", 0.005),
    ("JumpAgainst8Endpoint20Angle", 0.005),
    ("JumpAgainst8Branches20", 0.005),
    ("JumpAgainst8Branches20Angle", 0.005),
    ("JumpAgainst20OneBone2", 0.015),
    ("JumpAgainst20OneBone2Angle", 0.01),
    ("JumpAgainst20Endpoint2", 0.015),
    ("JumpAgainst20Endpoint2Angle", 0.005),
    ("JumpAgainst20Branches2", 0.01),
    ("JumpAgainst20Branches2Angle", 0.005),
    ("JumpAgainst20OneBone4", 0.005),
    ("JumpAgainst20OneBone4Angle", 0.005),
    ("JumpAgainst20Endpoint4", 0.005),
    ("JumpAgainst20Endpoint4Angle", 0.005),
    ("JumpAgainst20Branches4", 0.005),
    ("JumpAgainst20Branches4Angle", 0.005),
    ("JumpAgainst20OneBone6", 0.005),
    ("JumpAgainst20OneBone6Angle", 0.005),
    ("JumpAgainst20Endpoint6", 0.005),
    ("JumpAgainst20Endpoint6Angle", 0.005),
    ("JumpAgainst20Branches6", 0.005),
    ("JumpAgainst20Branches6Angle", 0.005),
    ("JumpAgainst20OneBone10", 0.005),
    ("JumpAgainst20OneBone10Angle", 0.005),
    ("JumpAgainst20Endpoint10", 0.005),
    ("JumpAgainst20Endpoint10Angle", 0.005),
    ("JumpAgainst20Branches10", 0.005),
    ("JumpAgainst20Branches10Angle", 0.005),
    ("JumpAgainst20OneBone20", 0.005),
    ("JumpAgainst20OneBone20Angle", 0.005),
    ("JumpAgainst20Endpoint20", 0.005),
    ("JumpAgainst20Endpoint20Angle", 0.005),
    ("JumpAgainst20Branches20", 0.005),
    ("JumpAgainst20Branches20Angle", 0.005),
    ("JumpAcross3OneBone2", 0.01),
    ("JumpAcross3OneBone2Angle", 0.01),
    ("JumpAcross3Endpoint2", 0.01),
    ("JumpAcross3Endpoint2Angle", 0.01),
    ("JumpAcross3Branches2", 0.01),
    ("JumpAcross3Branches2Angle", 0.005),
    ("JumpAcross3OneBone4", 0.01),
    ("JumpAcross3OneBone4Angle", 0.01),
    ("JumpAcross3Endpoint4", 0.005),
    ("JumpAcross3Endpoint4Angle", 0.005),
    ("JumpAcross3Branches4", 0.005),
    ("JumpAcross3Branches4Angle", 0.005),
    ("JumpAcross3OneBone6", 0.01),
    ("JumpAcross3OneBone6Angle", 0.01),
    ("JumpAcross3Endpoint6", 0.005),
    ("JumpAcross3Endpoint6Angle", 0.005),
    ("JumpAcross3Branches6", 0.005),
    ("JumpAcross3Branches6Angle", 0.005),
    ("JumpAcross3OneBone10", 0.005),
    ("JumpAcross3OneBone10Angle", 0.005),
    ("JumpAcross3Endpoint10", 0.005),
    ("JumpAcross3Endpoint10Angle", 0.005),
    ("JumpAcross3Branches10", 0.005),
    ("JumpAcross3Branches10Angle", 0.005),
    ("JumpAcross3OneBone20", 0.005),
    ("JumpAcross3OneBone20Angle", 0.005),
    ("JumpAcross3Endpoint20", 0.005),
    ("JumpAcross3Endpoint20Angle", 0.005),
    ("JumpAcross3Branches20", 0.005),
    ("JumpAcross3Branches20Angle", 0.005),
    ("JumpAcross8OneBone2", 0.01),
    ("JumpAcross8OneBone2Angle", 0.01),
    ("JumpAcross8Endpoint2", 0.01),
    ("JumpAcross8Endpoint2Angle", 0.01),
    ("JumpAcross8Branches2", 0.01),
    ("JumpAcross8Branches2Angle", 0.01),
    ("JumpAcross8OneBone4", 0.01),
    ("JumpAcross8OneBone4Angle", 0.01),
    ("JumpAcross8Endpoint4", 0.01),
    ("JumpAcross8Endpoint4Angle", 0.01),
    ("JumpAcross8Branches4", 0.01),
    ("JumpAcross8Branches4Angle", 0.005),
    ("JumpAcross8OneBone6", 0.01),
    ("JumpAcross8OneBone6Angle", 0.01),
    ("JumpAcross8Endpoint6", 0.005),
    ("JumpAcross8Endpoint6Angle", 0.01),
    ("JumpAcross8Branches6", 0.01),
    ("JumpAcross8Branches6Angle", 0.005),
    ("JumpAcross8OneBone10", 0.01),
    ("JumpAcross8OneBone10Angle", 0.01),
    ("JumpAcross8Endpoint10", 0.005),
    ("JumpAcross8Endpoint10Angle", 0.005),
    ("JumpAcross8Branches10", 0.005),
    ("JumpAcross8Branches10Angle", 0.005),
    ("JumpAcross8OneBone20", 0.005),
    ("JumpAcross8OneBone20Angle", 0.005),
    ("JumpAcross8Endpoint20", 0.005),
    ("JumpAcross8Endpoint20Angle", 0.005),
    ("JumpAcross8Branches20", 0.005),
    ("JumpAcross8Branches20Angle", 0.005),
    ("JumpAcross20OneBone2", 0.015),
    ("JumpAcross20OneBone2Angle", 0.015),
    ("JumpAcross20Endpoint2", 0.01),
    ("JumpAcross20Endpoint2Angle", 0.015),
    ("JumpAcross20Branches2", 0.01),
    ("JumpAcross20Branches2Angle", 0.01),
    ("JumpAcross20OneBone4", 0.01),
    ("JumpAcross20OneBone4Angle", 0.01),
    ("JumpAcross20Endpoint4", 0.01),
    ("JumpAcross20Endpoint4Angle", 0.01),
    ("JumpAcross20Branches4", 0.01),
    ("JumpAcross20Branches4Angle", 0.01),
    ("JumpAcross20OneBone6", 0.01),
    ("JumpAcross20OneBone6Angle", 0.01),
    ("JumpAcross20Endpoint6", 0.01),
    ("JumpAcross20Endpoint6Angle", 0.01),
    ("JumpAcross20Branches6", 0.01),
    ("JumpAcross20Branches6Angle", 0.01),
    ("JumpAcross20OneBone10", 0.01),
    ("JumpAcross20OneBone10Angle", 0.01),
    ("JumpAcross20Endpoint10", 0.01),
    ("JumpAcross20Endpoint10Angle", 0.01),
    ("JumpAcross20Branches10", 0.01),
    ("JumpAcross20Branches10Angle", 0.005),
    ("JumpAcross20OneBone20", 0.01),
    ("JumpAcross20OneBone20Angle", 0.01),
    ("JumpAcross20Endpoint20", 0.005),
    ("JumpAcross20Endpoint20Angle", 0.005),
    ("JumpAcross20Branches20", 0.005),
    ("JumpAcross20Branches20Angle", 0.005),
    ("JumpAlong8Pull0Spring0OneBone2", 0.005),
    ("JumpAlong8Pull0Spring0OneBone2Angle", 0.005),
    ("JumpAlong8Pull0Spring0Endpoint2", 0.005),
    ("JumpAlong8Pull0Spring0Endpoint2Angle", 0.005),
    ("JumpAlong8Pull0Spring0OneBone4", 0.005),
    ("JumpAlong8Pull0Spring0OneBone4Angle", 0.005),
    ("JumpAlong8Pull0Spring0Endpoint4", 0.005),
    ("JumpAlong8Pull0Spring0Endpoint4Angle", 0.005),
    ("JumpAlong8Pull0Spring0OneBone6", 0.005),
    ("JumpAlong8Pull0Spring0OneBone6Angle", 0.005),
    ("JumpAlong8Pull0Spring0Endpoint6", 0.005),
    ("JumpAlong8Pull0Spring0Endpoint6Angle", 0.005),
    ("JumpAlong8Pull0Spring0OneBone10", 0.005),
    ("JumpAlong8Pull0Spring0OneBone10Angle", 0.005),
    ("JumpAlong8Pull0Spring0Endpoint10", 0.005),
    ("JumpAlong8Pull0Spring0Endpoint10Angle", 0.01),
    ("JumpAlong8Pull0Spring0OneBone20", 0.005),
    ("JumpAlong8Pull0Spring0OneBone20Angle", 0.005),
    ("JumpAlong8Pull0Spring0Endpoint20", 0.005),
    ("JumpAlong8Pull0Spring0Endpoint20Angle", 0.005),
    ("JumpAlong8Pull0Spring90OneBone2", 0.015),
    ("JumpAlong8Pull0Spring90OneBone2Angle", 0.02),
    ("JumpAlong8Pull0Spring90Endpoint2", 0.01),
    ("JumpAlong8Pull0Spring90Endpoint2Angle", 0.02),
    ("JumpAlong8Pull0Spring90OneBone4", 0.01),
    ("JumpAlong8Pull0Spring90OneBone4Angle", 0.015),
    ("JumpAlong8Pull0Spring90Endpoint4", 0.005),
    ("JumpAlong8Pull0Spring90Endpoint4Angle", 0.015),
    ("JumpAlong8Pull0Spring90OneBone6", 0.01),
    ("JumpAlong8Pull0Spring90OneBone6Angle", 0.01),
    ("JumpAlong8Pull0Spring90Endpoint6", 0.005),
    ("JumpAlong8Pull0Spring90Endpoint6Angle", 0.01),
    ("JumpAlong8Pull0Spring90OneBone10", 0.005),
    ("JumpAlong8Pull0Spring90OneBone10Angle", 0.005),
    ("JumpAlong8Pull0Spring90Endpoint10", 0.005),
    ("JumpAlong8Pull0Spring90Endpoint10Angle", 0.01),
    ("JumpAlong8Pull0Spring90OneBone20", 0.005),
    ("JumpAlong8Pull0Spring90OneBone20Angle", 0.005),
    ("JumpAlong8Pull0Spring90Endpoint20", 0.005),
    ("JumpAlong8Pull0Spring90Endpoint20Angle", 0.005),
    ("JumpAlong8Pull30Spring0OneBone2", 0.025),
    ("JumpAlong8Pull30Spring0OneBone2Angle", 0.01),
    ("JumpAlong8Pull30Spring0Endpoint2", 0.02),
    ("JumpAlong8Pull30Spring0Endpoint2Angle", 0.01),
    ("JumpAlong8Pull30Spring0OneBone4", 0.025),
    ("JumpAlong8Pull30Spring0OneBone4Angle", 0.01),
    ("JumpAlong8Pull30Spring0Endpoint4", 0.02),
    ("JumpAlong8Pull30Spring0Endpoint4Angle", 0.01),
    ("JumpAlong8Pull30Spring0OneBone6", 0.015),
    ("JumpAlong8Pull30Spring0OneBone6Angle", 0.01),
    ("JumpAlong8Pull30Spring0Endpoint6", 0.01),
    ("JumpAlong8Pull30Spring0Endpoint6Angle", 0.01),
    ("JumpAlong8Pull30Spring0OneBone10", 0.01),
    ("JumpAlong8Pull30Spring0OneBone10Angle", 0.01),
    ("JumpAlong8Pull30Spring0Endpoint10", 0.005),
    ("JumpAlong8Pull30Spring0Endpoint10Angle", 0.005),
    ("JumpAlong8Pull30Spring0OneBone20", 0.005),
    ("JumpAlong8Pull30Spring0OneBone20Angle", 0.005),
    ("JumpAlong8Pull30Spring0Endpoint20", 0.005),
    ("JumpAlong8Pull30Spring0Endpoint20Angle", 0.005),
    ("JumpAlong8Pull30Spring90OneBone2", 0.03),
    ("JumpAlong8Pull30Spring90OneBone2Angle", 0.015),
    ("JumpAlong8Pull30Spring90Endpoint2", 0.025),
    ("JumpAlong8Pull30Spring90Endpoint2Angle", 0.015),
    ("JumpAlong8Pull30Spring90OneBone4", 0.035),
    ("JumpAlong8Pull30Spring90OneBone4Angle", 0.015),
    ("JumpAlong8Pull30Spring90Endpoint4", 0.03),
    ("JumpAlong8Pull30Spring90Endpoint4Angle", 0.015),
    ("JumpAlong8Pull30Spring90OneBone6", 0.015),
    ("JumpAlong8Pull30Spring90OneBone6Angle", 0.015),
    ("JumpAlong8Pull30Spring90Endpoint6", 0.015),
    ("JumpAlong8Pull30Spring90Endpoint6Angle", 0.015),
    ("JumpAlong8Pull30Spring90OneBone10", 0.01),
    ("JumpAlong8Pull30Spring90OneBone10Angle", 0.01),
    ("JumpAlong8Pull30Spring90Endpoint10", 0.01),
    ("JumpAlong8Pull30Spring90Endpoint10Angle", 0.01),
    ("JumpAlong8Pull30Spring90OneBone20", 0.005),
    ("JumpAlong8Pull30Spring90OneBone20Angle", 0.005),
    ("JumpAlong8Pull30Spring90Endpoint20", 0.005),
    ("JumpAlong8Pull30Spring90Endpoint20Angle", 0.005),
    ("JumpAlong20Pull0Spring0OneBone2", 0.005),
    ("JumpAlong20Pull0Spring0OneBone2Angle", 0.005),
    ("JumpAlong20Pull0Spring0Endpoint2", 0.005),
    ("JumpAlong20Pull0Spring0Endpoint2Angle", 0.005),
    ("JumpAlong20Pull0Spring0OneBone4", 0.005),
    ("JumpAlong20Pull0Spring0OneBone4Angle", 0.005),
    ("JumpAlong20Pull0Spring0Endpoint4", 0.005),
    ("JumpAlong20Pull0Spring0Endpoint4Angle", 0.005),
    ("JumpAlong20Pull0Spring0OneBone6", 0.005),
    ("JumpAlong20Pull0Spring0OneBone6Angle", 0.005),
    ("JumpAlong20Pull0Spring0Endpoint6", 0.005),
    ("JumpAlong20Pull0Spring0Endpoint6Angle", 0.005),
    ("JumpAlong20Pull0Spring0OneBone10", 0.005),
    ("JumpAlong20Pull0Spring0OneBone10Angle", 0.005),
    ("JumpAlong20Pull0Spring0Endpoint10", 0.005),
    ("JumpAlong20Pull0Spring0Endpoint10Angle", 0.005),
    ("JumpAlong20Pull0Spring0OneBone20", 0.005),
    ("JumpAlong20Pull0Spring0OneBone20Angle", 0.005),
    ("JumpAlong20Pull0Spring0Endpoint20", 0.005),
    ("JumpAlong20Pull0Spring0Endpoint20Angle", 0.005),
    ("JumpAlong20Pull0Spring90OneBone2", 0.015),
    ("JumpAlong20Pull0Spring90OneBone2Angle", 0.015),
    ("JumpAlong20Pull0Spring90Endpoint2", 0.015),
    ("JumpAlong20Pull0Spring90Endpoint2Angle", 0.015),
    ("JumpAlong20Pull0Spring90OneBone4", 0.015),
    ("JumpAlong20Pull0Spring90OneBone4Angle", 0.015),
    ("JumpAlong20Pull0Spring90Endpoint4", 0.01),
    ("JumpAlong20Pull0Spring90Endpoint4Angle", 0.015),
    ("JumpAlong20Pull0Spring90OneBone6", 0.01),
    ("JumpAlong20Pull0Spring90OneBone6Angle", 0.015),
    ("JumpAlong20Pull0Spring90Endpoint6", 0.01),
    ("JumpAlong20Pull0Spring90Endpoint6Angle", 0.015),
    ("JumpAlong20Pull0Spring90OneBone10", 0.01),
    ("JumpAlong20Pull0Spring90OneBone10Angle", 0.015),
    ("JumpAlong20Pull0Spring90Endpoint10", 0.005),
    ("JumpAlong20Pull0Spring90Endpoint10Angle", 0.015),
    ("JumpAlong20Pull0Spring90OneBone20", 0.01),
    ("JumpAlong20Pull0Spring90OneBone20Angle", 0.01),
    ("JumpAlong20Pull0Spring90Endpoint20", 0.005),
    ("JumpAlong20Pull0Spring90Endpoint20Angle", 0.01),
    ("JumpAlong20Pull30Spring0OneBone2", 0.025),
    ("JumpAlong20Pull30Spring0OneBone2Angle", 0.01),
    ("JumpAlong20Pull30Spring0Endpoint2", 0.02),
    ("JumpAlong20Pull30Spring0Endpoint2Angle", 0.01),
    ("JumpAlong20Pull30Spring0OneBone4", 0.025),
    ("JumpAlong20Pull30Spring0OneBone4Angle", 0.01),
    ("JumpAlong20Pull30Spring0Endpoint4", 0.02),
    ("JumpAlong20Pull30Spring0Endpoint4Angle", 0.01),
    ("JumpAlong20Pull30Spring0OneBone6", 0.025),
    ("JumpAlong20Pull30Spring0OneBone6Angle", 0.01),
    ("JumpAlong20Pull30Spring0Endpoint6", 0.02),
    ("JumpAlong20Pull30Spring0Endpoint6Angle", 0.01),
    ("JumpAlong20Pull30Spring0OneBone10", 0.025),
    ("JumpAlong20Pull30Spring0OneBone10Angle", 0.01),
    ("JumpAlong20Pull30Spring0Endpoint10", 0.02),
    ("JumpAlong20Pull30Spring0Endpoint10Angle", 0.01),
    ("JumpAlong20Pull30Spring0OneBone20", 0.01),
    ("JumpAlong20Pull30Spring0OneBone20Angle", 0.01),
    ("JumpAlong20Pull30Spring0Endpoint20", 0.005),
    ("JumpAlong20Pull30Spring0Endpoint20Angle", 0.005),
    ("JumpAlong20Pull30Spring90OneBone2", 0.01),
    ("JumpAlong20Pull30Spring90OneBone2Angle", 0.015),
    ("JumpAlong20Pull30Spring90Endpoint2", 0.02),
    ("JumpAlong20Pull30Spring90Endpoint2Angle", 0.02),
    ("JumpAlong20Pull30Spring90OneBone4", 0.01),
    ("JumpAlong20Pull30Spring90OneBone4Angle", 0.015),
    ("JumpAlong20Pull30Spring90Endpoint4", 0.01),
    ("JumpAlong20Pull30Spring90Endpoint4Angle", 0.02),
    ("JumpAlong20Pull30Spring90OneBone6", 0.035),
    ("JumpAlong20Pull30Spring90OneBone6Angle", 0.015),
    ("JumpAlong20Pull30Spring90Endpoint6", 0.03),
    ("JumpAlong20Pull30Spring90Endpoint6Angle", 0.015),
    ("JumpAlong20Pull30Spring90OneBone10", 0.035),
    ("JumpAlong20Pull30Spring90OneBone10Angle", 0.015),
    ("JumpAlong20Pull30Spring90Endpoint10", 0.03),
    ("JumpAlong20Pull30Spring90Endpoint10Angle", 0.015),
    ("JumpAlong20Pull30Spring90OneBone20", 0.01),
    ("JumpAlong20Pull30Spring90OneBone20Angle", 0.01),
    ("JumpAlong20Pull30Spring90Endpoint20", 0.01),
    ("JumpAlong20Pull30Spring90Endpoint20Angle", 0.01),
    ("JumpAgainst8Pull0Spring0OneBone2", 0.005),
    ("JumpAgainst8Pull0Spring0OneBone2Angle", 0.005),
    ("JumpAgainst8Pull0Spring0Endpoint2", 0.01),
    ("JumpAgainst8Pull0Spring0Endpoint2Angle", 0.01),
    ("JumpAgainst8Pull0Spring0OneBone4", 0.005),
    ("JumpAgainst8Pull0Spring0OneBone4Angle", 0.005),
    ("JumpAgainst8Pull0Spring0Endpoint4", 0.005),
    ("JumpAgainst8Pull0Spring0Endpoint4Angle", 0.005),
    ("JumpAgainst8Pull0Spring0OneBone6", 0.005),
    ("JumpAgainst8Pull0Spring0OneBone6Angle", 0.005),
    ("JumpAgainst8Pull0Spring0Endpoint6", 0.005),
    ("JumpAgainst8Pull0Spring0Endpoint6Angle", 0.005),
    ("JumpAgainst8Pull0Spring0OneBone10", 0.005),
    ("JumpAgainst8Pull0Spring0OneBone10Angle", 0.005),
    ("JumpAgainst8Pull0Spring0Endpoint10", 0.005),
    ("JumpAgainst8Pull0Spring0Endpoint10Angle", 0.005),
    ("JumpAgainst8Pull0Spring0OneBone20", 0.005),
    ("JumpAgainst8Pull0Spring0OneBone20Angle", 0.005),
    ("JumpAgainst8Pull0Spring0Endpoint20", 0.005),
    ("JumpAgainst8Pull0Spring0Endpoint20Angle", 0.005),
    ("JumpAgainst8Pull0Spring90OneBone2", 0.02),
    ("JumpAgainst8Pull0Spring90OneBone2Angle", 0.01),
    ("JumpAgainst8Pull0Spring90Endpoint2", 0.015),
    ("JumpAgainst8Pull0Spring90Endpoint2Angle", 0.015),
    ("JumpAgainst8Pull0Spring90OneBone4", 0.01),
    ("JumpAgainst8Pull0Spring90OneBone4Angle", 0.01),
    ("JumpAgainst8Pull0Spring90Endpoint4", 0.005),
    ("JumpAgainst8Pull0Spring90Endpoint4Angle", 0.015),
    ("JumpAgainst8Pull0Spring90OneBone6", 0.01),
    ("JumpAgainst8Pull0Spring90OneBone6Angle", 0.01),
    ("JumpAgainst8Pull0Spring90Endpoint6", 0.01),
    ("JumpAgainst8Pull0Spring90Endpoint6Angle", 0.01),
    ("JumpAgainst8Pull0Spring90OneBone10", 0.005),
    ("JumpAgainst8Pull0Spring90OneBone10Angle", 0.005),
    ("JumpAgainst8Pull0Spring90Endpoint10", 0.005),
    ("JumpAgainst8Pull0Spring90Endpoint10Angle", 0.005),
    ("JumpAgainst8Pull0Spring90OneBone20", 0.005),
    ("JumpAgainst8Pull0Spring90OneBone20Angle", 0.005),
    ("JumpAgainst8Pull0Spring90Endpoint20", 0.005),
    ("JumpAgainst8Pull0Spring90Endpoint20Angle", 0.005),
    ("JumpAgainst8Pull30Spring0OneBone2", 0.005),
    ("JumpAgainst8Pull30Spring0OneBone2Angle", 0.005),
    ("JumpAgainst8Pull30Spring0Endpoint2", 0.005),
    ("JumpAgainst8Pull30Spring0Endpoint2Angle", 0.005),
    ("JumpAgainst8Pull30Spring0OneBone4", 0.005),
    ("JumpAgainst8Pull30Spring0OneBone4Angle", 0.005),
    ("JumpAgainst8Pull30Spring0Endpoint4", 0.005),
    ("JumpAgainst8Pull30Spring0Endpoint4Angle", 0.005),
    ("JumpAgainst8Pull30Spring0OneBone6", 0.005),
    ("JumpAgainst8Pull30Spring0OneBone6Angle", 0.005),
    ("JumpAgainst8Pull30Spring0Endpoint6", 0.005),
    ("JumpAgainst8Pull30Spring0Endpoint6Angle", 0.005),
    ("JumpAgainst8Pull30Spring0OneBone10", 0.005),
    ("JumpAgainst8Pull30Spring0OneBone10Angle", 0.005),
    ("JumpAgainst8Pull30Spring0Endpoint10", 0.005),
    ("JumpAgainst8Pull30Spring0Endpoint10Angle", 0.005),
    ("JumpAgainst8Pull30Spring0OneBone20", 0.005),
    ("JumpAgainst8Pull30Spring0OneBone20Angle", 0.005),
    ("JumpAgainst8Pull30Spring0Endpoint20", 0.005),
    ("JumpAgainst8Pull30Spring0Endpoint20Angle", 0.005),
    ("JumpAgainst8Pull30Spring90OneBone2", 0.03),
    ("JumpAgainst8Pull30Spring90OneBone2Angle", 0.015),
    ("JumpAgainst8Pull30Spring90Endpoint2", 0.03),
    ("JumpAgainst8Pull30Spring90Endpoint2Angle", 0.015),
    ("JumpAgainst8Pull30Spring90OneBone4", 0.015),
    ("JumpAgainst8Pull30Spring90OneBone4Angle", 0.015),
    ("JumpAgainst8Pull30Spring90Endpoint4", 0.015),
    ("JumpAgainst8Pull30Spring90Endpoint4Angle", 0.015),
    ("JumpAgainst8Pull30Spring90OneBone6", 0.01),
    ("JumpAgainst8Pull30Spring90OneBone6Angle", 0.01),
    ("JumpAgainst8Pull30Spring90Endpoint6", 0.01),
    ("JumpAgainst8Pull30Spring90Endpoint6Angle", 0.01),
    ("JumpAgainst8Pull30Spring90OneBone10", 0.005),
    ("JumpAgainst8Pull30Spring90OneBone10Angle", 0.005),
    ("JumpAgainst8Pull30Spring90Endpoint10", 0.005),
    ("JumpAgainst8Pull30Spring90Endpoint10Angle", 0.005),
    ("JumpAgainst8Pull30Spring90OneBone20", 0.005),
    ("JumpAgainst8Pull30Spring90OneBone20Angle", 0.005),
    ("JumpAgainst8Pull30Spring90Endpoint20", 0.005),
    ("JumpAgainst8Pull30Spring90Endpoint20Angle", 0.005),
    ("JumpAgainst20Pull0Spring0OneBone2", 0.005),
    ("JumpAgainst20Pull0Spring0OneBone2Angle", 0.005),
    ("JumpAgainst20Pull0Spring0Endpoint2", 0.005),
    ("JumpAgainst20Pull0Spring0Endpoint2Angle", 0.005),
    ("JumpAgainst20Pull0Spring0OneBone4", 0.005),
    ("JumpAgainst20Pull0Spring0OneBone4Angle", 0.005),
    ("JumpAgainst20Pull0Spring0Endpoint4", 0.005),
    ("JumpAgainst20Pull0Spring0Endpoint4Angle", 0.005),
    ("JumpAgainst20Pull0Spring0OneBone6", 0.005),
    ("JumpAgainst20Pull0Spring0OneBone6Angle", 0.005),
    ("JumpAgainst20Pull0Spring0Endpoint6", 0.005),
    ("JumpAgainst20Pull0Spring0Endpoint6Angle", 0.005),
    ("JumpAgainst20Pull0Spring0OneBone10", 0.005),
    ("JumpAgainst20Pull0Spring0OneBone10Angle", 0.005),
    ("JumpAgainst20Pull0Spring0Endpoint10", 0.005),
    ("JumpAgainst20Pull0Spring0Endpoint10Angle", 0.005),
    ("JumpAgainst20Pull0Spring0OneBone20", 0.005),
    ("JumpAgainst20Pull0Spring0OneBone20Angle", 0.005),
    ("JumpAgainst20Pull0Spring0Endpoint20", 0.005),
    ("JumpAgainst20Pull0Spring0Endpoint20Angle", 0.005),
    ("JumpAgainst20Pull0Spring90OneBone2", 0.035),
    ("JumpAgainst20Pull0Spring90OneBone2Angle", 0.02),
    ("JumpAgainst20Pull0Spring90Endpoint2", 0.01),
    ("JumpAgainst20Pull0Spring90Endpoint2Angle", 0.015),
    ("JumpAgainst20Pull0Spring90OneBone4", 0.02),
    ("JumpAgainst20Pull0Spring90OneBone4Angle", 0.015),
    ("JumpAgainst20Pull0Spring90Endpoint4", 0.015),
    ("JumpAgainst20Pull0Spring90Endpoint4Angle", 0.01),
    ("JumpAgainst20Pull0Spring90OneBone6", 0.015),
    ("JumpAgainst20Pull0Spring90OneBone6Angle", 0.01),
    ("JumpAgainst20Pull0Spring90Endpoint6", 0.01),
    ("JumpAgainst20Pull0Spring90Endpoint6Angle", 0.015),
    ("JumpAgainst20Pull0Spring90OneBone10", 0.01),
    ("JumpAgainst20Pull0Spring90OneBone10Angle", 0.01),
    ("JumpAgainst20Pull0Spring90Endpoint10", 0.005),
    ("JumpAgainst20Pull0Spring90Endpoint10Angle", 0.015),
    ("JumpAgainst20Pull0Spring90OneBone20", 0.005),
    ("JumpAgainst20Pull0Spring90OneBone20Angle", 0.005),
    ("JumpAgainst20Pull0Spring90Endpoint20", 0.005),
    ("JumpAgainst20Pull0Spring90Endpoint20Angle", 0.005),
    ("JumpAgainst20Pull30Spring0OneBone2", 0.005),
    ("JumpAgainst20Pull30Spring0OneBone2Angle", 0.005),
    ("JumpAgainst20Pull30Spring0Endpoint2", 0.005),
    ("JumpAgainst20Pull30Spring0Endpoint2Angle", 0.005),
    ("JumpAgainst20Pull30Spring0OneBone4", 0.005),
    ("JumpAgainst20Pull30Spring0OneBone4Angle", 0.005),
    ("JumpAgainst20Pull30Spring0Endpoint4", 0.005),
    ("JumpAgainst20Pull30Spring0Endpoint4Angle", 0.005),
    ("JumpAgainst20Pull30Spring0OneBone6", 0.005),
    ("JumpAgainst20Pull30Spring0OneBone6Angle", 0.005),
    ("JumpAgainst20Pull30Spring0Endpoint6", 0.005),
    ("JumpAgainst20Pull30Spring0Endpoint6Angle", 0.005),
    ("JumpAgainst20Pull30Spring0OneBone10", 0.005),
    ("JumpAgainst20Pull30Spring0OneBone10Angle", 0.005),
    ("JumpAgainst20Pull30Spring0Endpoint10", 0.005),
    ("JumpAgainst20Pull30Spring0Endpoint10Angle", 0.005),
    ("JumpAgainst20Pull30Spring0OneBone20", 0.005),
    ("JumpAgainst20Pull30Spring0OneBone20Angle", 0.005),
    ("JumpAgainst20Pull30Spring0Endpoint20", 0.005),
    ("JumpAgainst20Pull30Spring0Endpoint20Angle", 0.005),
    ("JumpAgainst20Pull30Spring90OneBone2", 0.035),
    ("JumpAgainst20Pull30Spring90OneBone2Angle", 0.02),
    ("JumpAgainst20Pull30Spring90Endpoint2", 0.03),
    ("JumpAgainst20Pull30Spring90Endpoint2Angle", 0.02),
    ("JumpAgainst20Pull30Spring90OneBone4", 0.035),
    ("JumpAgainst20Pull30Spring90OneBone4Angle", 0.015),
    ("JumpAgainst20Pull30Spring90Endpoint4", 0.03),
    ("JumpAgainst20Pull30Spring90Endpoint4Angle", 0.02),
    ("JumpAgainst20Pull30Spring90OneBone6", 0.035),
    ("JumpAgainst20Pull30Spring90OneBone6Angle", 0.015),
    ("JumpAgainst20Pull30Spring90Endpoint6", 0.03),
    ("JumpAgainst20Pull30Spring90Endpoint6Angle", 0.02),
    ("JumpAgainst20Pull30Spring90OneBone10", 0.015),
    ("JumpAgainst20Pull30Spring90OneBone10Angle", 0.015),
    ("JumpAgainst20Pull30Spring90Endpoint10", 0.015),
    ("JumpAgainst20Pull30Spring90Endpoint10Angle", 0.015),
    ("JumpAgainst20Pull30Spring90OneBone20", 0.005),
    ("JumpAgainst20Pull30Spring90OneBone20Angle", 0.005),
    ("JumpAgainst20Pull30Spring90Endpoint20", 0.01),
    ("JumpAgainst20Pull30Spring90Endpoint20Angle", 0.01),
    ("JumpAcross8Pull0Spring0OneBone2", 0.005),
    ("JumpAcross8Pull0Spring0OneBone2Angle", 0.005),
    ("JumpAcross8Pull0Spring0Endpoint2", 0.005),
    ("JumpAcross8Pull0Spring0Endpoint2Angle", 0.005),
    ("JumpAcross8Pull0Spring0OneBone4", 0.005),
    ("JumpAcross8Pull0Spring0OneBone4Angle", 0.005),
    ("JumpAcross8Pull0Spring0Endpoint4", 0.005),
    ("JumpAcross8Pull0Spring0Endpoint4Angle", 0.005),
    ("JumpAcross8Pull0Spring0OneBone6", 0.005),
    ("JumpAcross8Pull0Spring0OneBone6Angle", 0.005),
    ("JumpAcross8Pull0Spring0Endpoint6", 0.005),
    ("JumpAcross8Pull0Spring0Endpoint6Angle", 0.005),
    ("JumpAcross8Pull0Spring0OneBone10", 0.005),
    ("JumpAcross8Pull0Spring0OneBone10Angle", 0.005),
    ("JumpAcross8Pull0Spring0Endpoint10", 0.005),
    ("JumpAcross8Pull0Spring0Endpoint10Angle", 0.005),
    ("JumpAcross8Pull0Spring0OneBone20", 0.005),
    ("JumpAcross8Pull0Spring0OneBone20Angle", 0.005),
    ("JumpAcross8Pull0Spring0Endpoint20", 0.005),
    ("JumpAcross8Pull0Spring0Endpoint20Angle", 0.005),
    ("JumpAcross8Pull0Spring90OneBone2", 0.015),
    ("JumpAcross8Pull0Spring90OneBone2Angle", 0.015),
    ("JumpAcross8Pull0Spring90Endpoint2", 0.02),
    ("JumpAcross8Pull0Spring90Endpoint2Angle", 0.015),
    ("JumpAcross8Pull0Spring90OneBone4", 0.02),
    ("JumpAcross8Pull0Spring90OneBone4Angle", 0.015),
    ("JumpAcross8Pull0Spring90Endpoint4", 0.015),
    ("JumpAcross8Pull0Spring90Endpoint4Angle", 0.015),
    ("JumpAcross8Pull0Spring90OneBone6", 0.01),
    ("JumpAcross8Pull0Spring90OneBone6Angle", 0.015),
    ("JumpAcross8Pull0Spring90Endpoint6", 0.01),
    ("JumpAcross8Pull0Spring90Endpoint6Angle", 0.015),
    ("JumpAcross8Pull0Spring90OneBone10", 0.01),
    ("JumpAcross8Pull0Spring90OneBone10Angle", 0.01),
    ("JumpAcross8Pull0Spring90Endpoint10", 0.005),
    ("JumpAcross8Pull0Spring90Endpoint10Angle", 0.005),
    ("JumpAcross8Pull0Spring90OneBone20", 0.01),
    ("JumpAcross8Pull0Spring90OneBone20Angle", 0.01),
    ("JumpAcross8Pull0Spring90Endpoint20", 0.005),
    ("JumpAcross8Pull0Spring90Endpoint20Angle", 0.005),
    ("JumpAcross8Pull30Spring0OneBone2", 0.015),
    ("JumpAcross8Pull30Spring0OneBone2Angle", 0.01),
    ("JumpAcross8Pull30Spring0Endpoint2", 0.01),
    ("JumpAcross8Pull30Spring0Endpoint2Angle", 0.01),
    ("JumpAcross8Pull30Spring0OneBone4", 0.015),
    ("JumpAcross8Pull30Spring0OneBone4Angle", 0.01),
    ("JumpAcross8Pull30Spring0Endpoint4", 0.01),
    ("JumpAcross8Pull30Spring0Endpoint4Angle", 0.01),
    ("JumpAcross8Pull30Spring0OneBone6", 0.01),
    ("JumpAcross8Pull30Spring0OneBone6Angle", 0.01),
    ("JumpAcross8Pull30Spring0Endpoint6", 0.01),
    ("JumpAcross8Pull30Spring0Endpoint6Angle", 0.01),
    ("JumpAcross8Pull30Spring0OneBone10", 0.01),
    ("JumpAcross8Pull30Spring0OneBone10Angle", 0.01),
    ("JumpAcross8Pull30Spring0Endpoint10", 0.01),
    ("JumpAcross8Pull30Spring0Endpoint10Angle", 0.01),
    ("JumpAcross8Pull30Spring0OneBone20", 0.01),
    ("JumpAcross8Pull30Spring0OneBone20Angle", 0.01),
    ("JumpAcross8Pull30Spring0Endpoint20", 0.005),
    ("JumpAcross8Pull30Spring0Endpoint20Angle", 0.005),
    ("JumpAcross8Pull30Spring90OneBone2", 0.03),
    ("JumpAcross8Pull30Spring90OneBone2Angle", 0.02),
    ("JumpAcross8Pull30Spring90Endpoint2", 0.03),
    ("JumpAcross8Pull30Spring90Endpoint2Angle", 0.02),
    ("JumpAcross8Pull30Spring90OneBone4", 0.025),
    ("JumpAcross8Pull30Spring90OneBone4Angle", 0.02),
    ("JumpAcross8Pull30Spring90Endpoint4", 0.02),
    ("JumpAcross8Pull30Spring90Endpoint4Angle", 0.02),
    ("JumpAcross8Pull30Spring90OneBone6", 0.02),
    ("JumpAcross8Pull30Spring90OneBone6Angle", 0.015),
    ("JumpAcross8Pull30Spring90Endpoint6", 0.02),
    ("JumpAcross8Pull30Spring90Endpoint6Angle", 0.02),
    ("JumpAcross8Pull30Spring90OneBone10", 0.015),
    ("JumpAcross8Pull30Spring90OneBone10Angle", 0.015),
    ("JumpAcross8Pull30Spring90Endpoint10", 0.015),
    ("JumpAcross8Pull30Spring90Endpoint10Angle", 0.015),
    ("JumpAcross8Pull30Spring90OneBone20", 0.01),
    ("JumpAcross8Pull30Spring90OneBone20Angle", 0.01),
    ("JumpAcross8Pull30Spring90Endpoint20", 0.005),
    ("JumpAcross8Pull30Spring90Endpoint20Angle", 0.005),
    ("JumpAcross20Pull0Spring0OneBone2", 0.005),
    ("JumpAcross20Pull0Spring0OneBone2Angle", 0.005),
    ("JumpAcross20Pull0Spring0Endpoint2", 0.005),
    ("JumpAcross20Pull0Spring0Endpoint2Angle", 0.005),
    ("JumpAcross20Pull0Spring0OneBone4", 0.005),
    ("JumpAcross20Pull0Spring0OneBone4Angle", 0.005),
    ("JumpAcross20Pull0Spring0Endpoint4", 0.005),
    ("JumpAcross20Pull0Spring0Endpoint4Angle", 0.005),
    ("JumpAcross20Pull0Spring0OneBone6", 0.005),
    ("JumpAcross20Pull0Spring0OneBone6Angle", 0.005),
    ("JumpAcross20Pull0Spring0Endpoint6", 0.005),
    ("JumpAcross20Pull0Spring0Endpoint6Angle", 0.005),
    ("JumpAcross20Pull0Spring0OneBone10", 0.005),
    ("JumpAcross20Pull0Spring0OneBone10Angle", 0.005),
    ("JumpAcross20Pull0Spring0Endpoint10", 0.005),
    ("JumpAcross20Pull0Spring0Endpoint10Angle", 0.005),
    ("JumpAcross20Pull0Spring0OneBone20", 0.005),
    ("JumpAcross20Pull0Spring0OneBone20Angle", 0.005),
    ("JumpAcross20Pull0Spring0Endpoint20", 0.005),
    ("JumpAcross20Pull0Spring0Endpoint20Angle", 0.005),
    ("JumpAcross20Pull0Spring90OneBone2", 0.015),
    ("JumpAcross20Pull0Spring90OneBone2Angle", 0.035),
    ("JumpAcross20Pull0Spring90Endpoint2", 0.015),
    ("JumpAcross20Pull0Spring90Endpoint2Angle", 0.03),
    ("JumpAcross20Pull0Spring90OneBone4", 0.01),
    ("JumpAcross20Pull0Spring90OneBone4Angle", 0.025),
    ("JumpAcross20Pull0Spring90Endpoint4", 0.02),
    ("JumpAcross20Pull0Spring90Endpoint4Angle", 0.02),
    ("JumpAcross20Pull0Spring90OneBone6", 0.02),
    ("JumpAcross20Pull0Spring90OneBone6Angle", 0.015),
    ("JumpAcross20Pull0Spring90Endpoint6", 0.02),
    ("JumpAcross20Pull0Spring90Endpoint6Angle", 0.015),
    ("JumpAcross20Pull0Spring90OneBone10", 0.02),
    ("JumpAcross20Pull0Spring90OneBone10Angle", 0.02),
    ("JumpAcross20Pull0Spring90Endpoint10", 0.015),
    ("JumpAcross20Pull0Spring90Endpoint10Angle", 0.015),
    ("JumpAcross20Pull0Spring90OneBone20", 0.01),
    ("JumpAcross20Pull0Spring90OneBone20Angle", 0.01),
    ("JumpAcross20Pull0Spring90Endpoint20", 0.005),
    ("JumpAcross20Pull0Spring90Endpoint20Angle", 0.01),
    ("JumpAcross20Pull30Spring0OneBone2", 0.015),
    ("JumpAcross20Pull30Spring0OneBone2Angle", 0.01),
    ("JumpAcross20Pull30Spring0Endpoint2", 0.01),
    ("JumpAcross20Pull30Spring0Endpoint2Angle", 0.01),
    ("JumpAcross20Pull30Spring0OneBone4", 0.015),
    ("JumpAcross20Pull30Spring0OneBone4Angle", 0.01),
    ("JumpAcross20Pull30Spring0Endpoint4", 0.01),
    ("JumpAcross20Pull30Spring0Endpoint4Angle", 0.01),
    ("JumpAcross20Pull30Spring0OneBone6", 0.015),
    ("JumpAcross20Pull30Spring0OneBone6Angle", 0.01),
    ("JumpAcross20Pull30Spring0Endpoint6", 0.01),
    ("JumpAcross20Pull30Spring0Endpoint6Angle", 0.01),
    ("JumpAcross20Pull30Spring0OneBone10", 0.015),
    ("JumpAcross20Pull30Spring0OneBone10Angle", 0.01),
    ("JumpAcross20Pull30Spring0Endpoint10", 0.01),
    ("JumpAcross20Pull30Spring0Endpoint10Angle", 0.01),
    ("JumpAcross20Pull30Spring0OneBone20", 0.01),
    ("JumpAcross20Pull30Spring0OneBone20Angle", 0.01),
    ("JumpAcross20Pull30Spring0Endpoint20", 0.01),
    ("JumpAcross20Pull30Spring0Endpoint20Angle", 0.01),
    ("JumpAcross20Pull30Spring90OneBone2", 0.03),
    ("JumpAcross20Pull30Spring90OneBone2Angle", 0.025),
    ("JumpAcross20Pull30Spring90Endpoint2", 0.025),
    ("JumpAcross20Pull30Spring90Endpoint2Angle", 0.02),
    ("JumpAcross20Pull30Spring90OneBone4", 0.03),
    ("JumpAcross20Pull30Spring90OneBone4Angle", 0.02),
    ("JumpAcross20Pull30Spring90Endpoint4", 0.03),
    ("JumpAcross20Pull30Spring90Endpoint4Angle", 0.02),
    ("JumpAcross20Pull30Spring90OneBone6", 0.035),
    ("JumpAcross20Pull30Spring90OneBone6Angle", 0.015),
    ("JumpAcross20Pull30Spring90Endpoint6", 0.025),
    ("JumpAcross20Pull30Spring90Endpoint6Angle", 0.02),
    ("JumpAcross20Pull30Spring90OneBone10", 0.025),
    ("JumpAcross20Pull30Spring90OneBone10Angle", 0.02),
    ("JumpAcross20Pull30Spring90Endpoint10", 0.02),
    ("JumpAcross20Pull30Spring90Endpoint10Angle", 0.02),
    ("JumpAcross20Pull30Spring90OneBone20", 0.015),
    ("JumpAcross20Pull30Spring90OneBone20Angle", 0.015),
    ("JumpAcross20Pull30Spring90Endpoint20", 0.015),
    ("JumpAcross20Pull30Spring90Endpoint20Angle", 0.015),
    ("JumpAlong8Stiff10Spring30OneBone2", 0.015),
    ("JumpAlong8Stiff10Spring30OneBone2Angle", 0.01),
    ("JumpAlong8Stiff10Spring30Endpoint2", 0.01),
    ("JumpAlong8Stiff10Spring30Endpoint2Angle", 0.005),
    ("JumpAlong8Stiff10Spring30OneBone4", 0.01),
    ("JumpAlong8Stiff10Spring30OneBone4Angle", 0.005),
    ("JumpAlong8Stiff10Spring30Endpoint4", 0.01),
    ("JumpAlong8Stiff10Spring30Endpoint4Angle", 0.01),
    ("JumpAlong8Stiff10Spring30OneBone6", 0.01),
    ("JumpAlong8Stiff10Spring30OneBone6Angle", 0.005),
    ("JumpAlong8Stiff10Spring30Endpoint6", 0.005),
    ("JumpAlong8Stiff10Spring30Endpoint6Angle", 0.005),
    ("JumpAlong8Stiff10Spring30OneBone10", 0.005),
    ("JumpAlong8Stiff10Spring30OneBone10Angle", 0.005),
    ("JumpAlong8Stiff10Spring30Endpoint10", 0.005),
    ("JumpAlong8Stiff10Spring30Endpoint10Angle", 0.005),
    ("JumpAlong8Stiff10Spring30OneBone20", 0.005),
    ("JumpAlong8Stiff10Spring30OneBone20Angle", 0.005),
    ("JumpAlong8Stiff10Spring30Endpoint20", 0.005),
    ("JumpAlong8Stiff10Spring30Endpoint20Angle", 0.005),
    ("JumpAlong8Stiff10Spring70OneBone2", 0.015),
    ("JumpAlong8Stiff10Spring70OneBone2Angle", 0.01),
    ("JumpAlong8Stiff10Spring70Endpoint2", 0.01),
    ("JumpAlong8Stiff10Spring70Endpoint2Angle", 0.01),
    ("JumpAlong8Stiff10Spring70OneBone4", 0.015),
    ("JumpAlong8Stiff10Spring70OneBone4Angle", 0.005),
    ("JumpAlong8Stiff10Spring70Endpoint4", 0.01),
    ("JumpAlong8Stiff10Spring70Endpoint4Angle", 0.005),
    ("JumpAlong8Stiff10Spring70OneBone6", 0.01),
    ("JumpAlong8Stiff10Spring70OneBone6Angle", 0.005),
    ("JumpAlong8Stiff10Spring70Endpoint6", 0.005),
    ("JumpAlong8Stiff10Spring70Endpoint6Angle", 0.005),
    ("JumpAlong8Stiff10Spring70OneBone10", 0.005),
    ("JumpAlong8Stiff10Spring70OneBone10Angle", 0.005),
    ("JumpAlong8Stiff10Spring70Endpoint10", 0.005),
    ("JumpAlong8Stiff10Spring70Endpoint10Angle", 0.005),
    ("JumpAlong8Stiff10Spring70OneBone20", 0.005),
    ("JumpAlong8Stiff10Spring70OneBone20Angle", 0.005),
    ("JumpAlong8Stiff10Spring70Endpoint20", 0.005),
    ("JumpAlong8Stiff10Spring70Endpoint20Angle", 0.005),
    ("JumpAlong8Stiff30Spring30OneBone2", 0.01),
    ("JumpAlong8Stiff30Spring30OneBone2Angle", 0.005),
    ("JumpAlong8Stiff30Spring30Endpoint2", 0.01),
    ("JumpAlong8Stiff30Spring30Endpoint2Angle", 0.005),
    ("JumpAlong8Stiff30Spring30OneBone4", 0.01),
    ("JumpAlong8Stiff30Spring30OneBone4Angle", 0.005),
    ("JumpAlong8Stiff30Spring30Endpoint4", 0.005),
    ("JumpAlong8Stiff30Spring30Endpoint4Angle", 0.005),
    ("JumpAlong8Stiff30Spring30OneBone6", 0.005),
    ("JumpAlong8Stiff30Spring30OneBone6Angle", 0.005),
    ("JumpAlong8Stiff30Spring30Endpoint6", 0.005),
    ("JumpAlong8Stiff30Spring30Endpoint6Angle", 0.005),
    ("JumpAlong8Stiff30Spring30OneBone10", 0.005),
    ("JumpAlong8Stiff30Spring30OneBone10Angle", 0.005),
    ("JumpAlong8Stiff30Spring30Endpoint10", 0.005),
    ("JumpAlong8Stiff30Spring30Endpoint10Angle", 0.005),
    ("JumpAlong8Stiff30Spring30OneBone20", 0.005),
    ("JumpAlong8Stiff30Spring30OneBone20Angle", 0.005),
    ("JumpAlong8Stiff30Spring30Endpoint20", 0.005),
    ("JumpAlong8Stiff30Spring30Endpoint20Angle", 0.005),
    ("JumpAlong8Stiff30Spring70OneBone2", 0.015),
    ("JumpAlong8Stiff30Spring70OneBone2Angle", 0.005),
    ("JumpAlong8Stiff30Spring70Endpoint2", 0.01),
    ("JumpAlong8Stiff30Spring70Endpoint2Angle", 0.005),
    ("JumpAlong8Stiff30Spring70OneBone4", 0.015),
    ("JumpAlong8Stiff30Spring70OneBone4Angle", 0.005),
    ("JumpAlong8Stiff30Spring70Endpoint4", 0.01),
    ("JumpAlong8Stiff30Spring70Endpoint4Angle", 0.005),
    ("JumpAlong8Stiff30Spring70OneBone6", 0.005),
    ("JumpAlong8Stiff30Spring70OneBone6Angle", 0.005),
    ("JumpAlong8Stiff30Spring70Endpoint6", 0.005),
    ("JumpAlong8Stiff30Spring70Endpoint6Angle", 0.005),
    ("JumpAlong8Stiff30Spring70OneBone10", 0.005),
    ("JumpAlong8Stiff30Spring70OneBone10Angle", 0.005),
    ("JumpAlong8Stiff30Spring70Endpoint10", 0.005),
    ("JumpAlong8Stiff30Spring70Endpoint10Angle", 0.005),
    ("JumpAlong8Stiff30Spring70OneBone20", 0.005),
    ("JumpAlong8Stiff30Spring70OneBone20Angle", 0.005),
    ("JumpAlong8Stiff30Spring70Endpoint20", 0.005),
    ("JumpAlong8Stiff30Spring70Endpoint20Angle", 0.005),
    ("JumpAlong8Immobile10Spring30OneBone2", 0.015),
    ("JumpAlong8Immobile10Spring30OneBone2Angle", 0.01),
    ("JumpAlong8Immobile10Spring30Endpoint2", 0.01),
    ("JumpAlong8Immobile10Spring30Endpoint2Angle", 0.01),
    ("JumpAlong8Immobile10Spring30OneBone4", 0.015),
    ("JumpAlong8Immobile10Spring30OneBone4Angle", 0.01),
    ("JumpAlong8Immobile10Spring30Endpoint4", 0.01),
    ("JumpAlong8Immobile10Spring30Endpoint4Angle", 0.005),
    ("JumpAlong8Immobile10Spring30OneBone6", 0.015),
    ("JumpAlong8Immobile10Spring30OneBone6Angle", 0.01),
    ("JumpAlong8Immobile10Spring30Endpoint6", 0.01),
    ("JumpAlong8Immobile10Spring30Endpoint6Angle", 0.005),
    ("JumpAlong8Immobile10Spring30OneBone10", 0.005),
    ("JumpAlong8Immobile10Spring30OneBone10Angle", 0.005),
    ("JumpAlong8Immobile10Spring30Endpoint10", 0.005),
    ("JumpAlong8Immobile10Spring30Endpoint10Angle", 0.005),
    ("JumpAlong8Immobile10Spring30OneBone20", 0.005),
    ("JumpAlong8Immobile10Spring30OneBone20Angle", 0.005),
    ("JumpAlong8Immobile10Spring30Endpoint20", 0.005),
    ("JumpAlong8Immobile10Spring30Endpoint20Angle", 0.005),
    ("JumpAlong8Immobile10Spring70OneBone2", 0.015),
    ("JumpAlong8Immobile10Spring70OneBone2Angle", 0.015),
    ("JumpAlong8Immobile10Spring70Endpoint2", 0.015),
    ("JumpAlong8Immobile10Spring70Endpoint2Angle", 0.01),
    ("JumpAlong8Immobile10Spring70OneBone4", 0.015),
    ("JumpAlong8Immobile10Spring70OneBone4Angle", 0.01),
    ("JumpAlong8Immobile10Spring70Endpoint4", 0.015),
    ("JumpAlong8Immobile10Spring70Endpoint4Angle", 0.01),
    ("JumpAlong8Immobile10Spring70OneBone6", 0.015),
    ("JumpAlong8Immobile10Spring70OneBone6Angle", 0.005),
    ("JumpAlong8Immobile10Spring70Endpoint6", 0.01),
    ("JumpAlong8Immobile10Spring70Endpoint6Angle", 0.005),
    ("JumpAlong8Immobile10Spring70OneBone10", 0.01),
    ("JumpAlong8Immobile10Spring70OneBone10Angle", 0.01),
    ("JumpAlong8Immobile10Spring70Endpoint10", 0.005),
    ("JumpAlong8Immobile10Spring70Endpoint10Angle", 0.005),
    ("JumpAlong8Immobile10Spring70OneBone20", 0.005),
    ("JumpAlong8Immobile10Spring70OneBone20Angle", 0.005),
    ("JumpAlong8Immobile10Spring70Endpoint20", 0.005),
    ("JumpAlong8Immobile10Spring70Endpoint20Angle", 0.005),
    ("JumpAlong8Immobile40Spring30OneBone2", 0.015),
    ("JumpAlong8Immobile40Spring30OneBone2Angle", 0.01),
    ("JumpAlong8Immobile40Spring30Endpoint2", 0.02),
    ("JumpAlong8Immobile40Spring30Endpoint2Angle", 0.01),
    ("JumpAlong8Immobile40Spring30OneBone4", 0.02),
    ("JumpAlong8Immobile40Spring30OneBone4Angle", 0.01),
    ("JumpAlong8Immobile40Spring30Endpoint4", 0.015),
    ("JumpAlong8Immobile40Spring30Endpoint4Angle", 0.005),
    ("JumpAlong8Immobile40Spring30OneBone6", 0.01),
    ("JumpAlong8Immobile40Spring30OneBone6Angle", 0.01),
    ("JumpAlong8Immobile40Spring30Endpoint6", 0.01),
    ("JumpAlong8Immobile40Spring30Endpoint6Angle", 0.005),
    ("JumpAlong8Immobile40Spring30OneBone10", 0.01),
    ("JumpAlong8Immobile40Spring30OneBone10Angle", 0.01),
    ("JumpAlong8Immobile40Spring30Endpoint10", 0.005),
    ("JumpAlong8Immobile40Spring30Endpoint10Angle", 0.005),
    ("JumpAlong8Immobile40Spring30OneBone20", 0.005),
    ("JumpAlong8Immobile40Spring30OneBone20Angle", 0.005),
    ("JumpAlong8Immobile40Spring30Endpoint20", 0.005),
    ("JumpAlong8Immobile40Spring30Endpoint20Angle", 0.005),
    ("JumpAlong8Immobile40Spring70OneBone2", 0.02),
    ("JumpAlong8Immobile40Spring70OneBone2Angle", 0.015),
    ("JumpAlong8Immobile40Spring70Endpoint2", 0.02),
    ("JumpAlong8Immobile40Spring70Endpoint2Angle", 0.01),
    ("JumpAlong8Immobile40Spring70OneBone4", 0.025),
    ("JumpAlong8Immobile40Spring70OneBone4Angle", 0.005),
    ("JumpAlong8Immobile40Spring70Endpoint4", 0.015),
    ("JumpAlong8Immobile40Spring70Endpoint4Angle", 0.01),
    ("JumpAlong8Immobile40Spring70OneBone6", 0.01),
    ("JumpAlong8Immobile40Spring70OneBone6Angle", 0.01),
    ("JumpAlong8Immobile40Spring70Endpoint6", 0.01),
    ("JumpAlong8Immobile40Spring70Endpoint6Angle", 0.01),
    ("JumpAlong8Immobile40Spring70OneBone10", 0.01),
    ("JumpAlong8Immobile40Spring70OneBone10Angle", 0.01),
    ("JumpAlong8Immobile40Spring70Endpoint10", 0.005),
    ("JumpAlong8Immobile40Spring70Endpoint10Angle", 0.005),
    ("JumpAlong8Immobile40Spring70OneBone20", 0.005),
    ("JumpAlong8Immobile40Spring70OneBone20Angle", 0.005),
    ("JumpAlong8Immobile40Spring70Endpoint20", 0.005),
    ("JumpAlong8Immobile40Spring70Endpoint20Angle", 0.005),
    ("JumpAlong8Stretch50Motion15Spring30OneBone2", 0.015),
    ("JumpAlong8Stretch50Motion15Spring30OneBone2Angle", 0.02),
    ("JumpAlong8Stretch50Motion15Spring30Endpoint2", 0.01),
    ("JumpAlong8Stretch50Motion15Spring30Endpoint2Angle", 0.01),
    ("JumpAlong8Stretch50Motion15Spring30OneBone4", 0.015),
    ("JumpAlong8Stretch50Motion15Spring30OneBone4Angle", 0.01),
    ("JumpAlong8Stretch50Motion15Spring30Endpoint4", 0.01),
    ("JumpAlong8Stretch50Motion15Spring30Endpoint4Angle", 0.01),
    ("JumpAlong8Stretch50Motion15Spring30OneBone6", 0.015),
    ("JumpAlong8Stretch50Motion15Spring30OneBone6Angle", 0.01),
    ("JumpAlong8Stretch50Motion15Spring30Endpoint6", 0.01),
    ("JumpAlong8Stretch50Motion15Spring30Endpoint6Angle", 0.01),
    ("JumpAlong8Stretch50Motion15Spring30OneBone10", 0.005),
    ("JumpAlong8Stretch50Motion15Spring30OneBone10Angle", 0.005),
    ("JumpAlong8Stretch50Motion15Spring30Endpoint10", 0.005),
    ("JumpAlong8Stretch50Motion15Spring30Endpoint10Angle", 0.01),
    ("JumpAlong8Stretch50Motion15Spring30OneBone20", 0.005),
    ("JumpAlong8Stretch50Motion15Spring30OneBone20Angle", 0.005),
    ("JumpAlong8Stretch50Motion15Spring30Endpoint20", 0.005),
    ("JumpAlong8Stretch50Motion15Spring30Endpoint20Angle", 0.005),
    ("JumpAlong8Gravity90Falloff80Spring30OneBone2", 0.055),
    ("JumpAlong8Gravity90Falloff80Spring30OneBone2Angle", 0.01),
    ("JumpAlong8Gravity90Falloff80Spring30Endpoint2", 0.02),
    ("JumpAlong8Gravity90Falloff80Spring30Endpoint2Angle", 0.005),
    ("JumpAlong8Gravity90Falloff80Spring30OneBone4", 0.04),
    ("JumpAlong8Gravity90Falloff80Spring30OneBone4Angle", 0.01),
    ("JumpAlong8Gravity90Falloff80Spring30Endpoint4", 0.03),
    ("JumpAlong8Gravity90Falloff80Spring30Endpoint4Angle", 0.005),
    ("JumpAlong8Gravity90Falloff80Spring30OneBone6", 0.015),
    ("JumpAlong8Gravity90Falloff80Spring30OneBone6Angle", 0.01),
    ("JumpAlong8Gravity90Falloff80Spring30Endpoint6", 0.015),
    ("JumpAlong8Gravity90Falloff80Spring30Endpoint6Angle", 0.005),
    ("JumpAlong8Gravity90Falloff80Spring30OneBone10", 0.005),
    ("JumpAlong8Gravity90Falloff80Spring30OneBone10Angle", 0.005),
    ("JumpAlong8Gravity90Falloff80Spring30Endpoint10", 0.005),
    ("JumpAlong8Gravity90Falloff80Spring30Endpoint10Angle", 0.005),
    ("JumpAlong8Gravity90Falloff80Spring30OneBone20", 0.005),
    ("JumpAlong8Gravity90Falloff80Spring30OneBone20Angle", 0.005),
    ("JumpAlong8Gravity90Falloff80Spring30Endpoint20", 0.005),
    ("JumpAlong8Gravity90Falloff80Spring30Endpoint20Angle", 0.005),
    ("JumpAlong20Stiff10Spring30OneBone2", 0.015),
    ("JumpAlong20Stiff10Spring30OneBone2Angle", 0.01),
    ("JumpAlong20Stiff10Spring30Endpoint2", 0.01),
    ("JumpAlong20Stiff10Spring30Endpoint2Angle", 0.005),
    ("JumpAlong20Stiff10Spring30OneBone4", 0.015),
    ("JumpAlong20Stiff10Spring30OneBone4Angle", 0.01),
    ("JumpAlong20Stiff10Spring30Endpoint4", 0.01),
    ("JumpAlong20Stiff10Spring30Endpoint4Angle", 0.005),
    ("JumpAlong20Stiff10Spring30OneBone6", 0.01),
    ("JumpAlong20Stiff10Spring30OneBone6Angle", 0.005),
    ("JumpAlong20Stiff10Spring30Endpoint6", 0.01),
    ("JumpAlong20Stiff10Spring30Endpoint6Angle", 0.01),
    ("JumpAlong20Stiff10Spring30OneBone10", 0.01),
    ("JumpAlong20Stiff10Spring30OneBone10Angle", 0.005),
    ("JumpAlong20Stiff10Spring30Endpoint10", 0.01),
    ("JumpAlong20Stiff10Spring30Endpoint10Angle", 0.01),
    ("JumpAlong20Stiff10Spring30OneBone20", 0.005),
    ("JumpAlong20Stiff10Spring30OneBone20Angle", 0.005),
    ("JumpAlong20Stiff10Spring30Endpoint20", 0.005),
    ("JumpAlong20Stiff10Spring30Endpoint20Angle", 0.005),
    ("JumpAlong20Stiff10Spring70OneBone2", 0.005),
    ("JumpAlong20Stiff10Spring70OneBone2Angle", 0.01),
    ("JumpAlong20Stiff10Spring70Endpoint2", 0.005),
    ("JumpAlong20Stiff10Spring70Endpoint2Angle", 0.01),
    ("JumpAlong20Stiff10Spring70OneBone4", 0.015),
    ("JumpAlong20Stiff10Spring70OneBone4Angle", 0.01),
    ("JumpAlong20Stiff10Spring70Endpoint4", 0.015),
    ("JumpAlong20Stiff10Spring70Endpoint4Angle", 0.01),
    ("JumpAlong20Stiff10Spring70OneBone6", 0.015),
    ("JumpAlong20Stiff10Spring70OneBone6Angle", 0.01),
    ("JumpAlong20Stiff10Spring70Endpoint6", 0.01),
    ("JumpAlong20Stiff10Spring70Endpoint6Angle", 0.01),
    ("JumpAlong20Stiff10Spring70OneBone10", 0.015),
    ("JumpAlong20Stiff10Spring70OneBone10Angle", 0.005),
    ("JumpAlong20Stiff10Spring70Endpoint10", 0.01),
    ("JumpAlong20Stiff10Spring70Endpoint10Angle", 0.005),
    ("JumpAlong20Stiff10Spring70OneBone20", 0.005),
    ("JumpAlong20Stiff10Spring70OneBone20Angle", 0.005),
    ("JumpAlong20Stiff10Spring70Endpoint20", 0.005),
    ("JumpAlong20Stiff10Spring70Endpoint20Angle", 0.005),
    ("JumpAlong20Stiff30Spring30OneBone2", 0.01),
    ("JumpAlong20Stiff30Spring30OneBone2Angle", 0.01),
    ("JumpAlong20Stiff30Spring30Endpoint2", 0.01),
    ("JumpAlong20Stiff30Spring30Endpoint2Angle", 0.005),
    ("JumpAlong20Stiff30Spring30OneBone4", 0.01),
    ("JumpAlong20Stiff30Spring30OneBone4Angle", 0.005),
    ("JumpAlong20Stiff30Spring30Endpoint4", 0.01),
    ("JumpAlong20Stiff30Spring30Endpoint4Angle", 0.005),
    ("JumpAlong20Stiff30Spring30OneBone6", 0.01),
    ("JumpAlong20Stiff30Spring30OneBone6Angle", 0.005),
    ("JumpAlong20Stiff30Spring30Endpoint6", 0.01),
    ("JumpAlong20Stiff30Spring30Endpoint6Angle", 0.005),
    ("JumpAlong20Stiff30Spring30OneBone10", 0.01),
    ("JumpAlong20Stiff30Spring30OneBone10Angle", 0.005),
    ("JumpAlong20Stiff30Spring30Endpoint10", 0.005),
    ("JumpAlong20Stiff30Spring30Endpoint10Angle", 0.005),
    ("JumpAlong20Stiff30Spring30OneBone20", 0.005),
    ("JumpAlong20Stiff30Spring30OneBone20Angle", 0.005),
    ("JumpAlong20Stiff30Spring30Endpoint20", 0.005),
    ("JumpAlong20Stiff30Spring30Endpoint20Angle", 0.005),
    ("JumpAlong20Stiff30Spring70OneBone2", 0.005),
    ("JumpAlong20Stiff30Spring70OneBone2Angle", 0.01),
    ("JumpAlong20Stiff30Spring70Endpoint2", 0.005),
    ("JumpAlong20Stiff30Spring70Endpoint2Angle", 0.01),
    ("JumpAlong20Stiff30Spring70OneBone4", 0.015),
    ("JumpAlong20Stiff30Spring70OneBone4Angle", 0.01),
    ("JumpAlong20Stiff30Spring70Endpoint4", 0.01),
    ("JumpAlong20Stiff30Spring70Endpoint4Angle", 0.005),
    ("JumpAlong20Stiff30Spring70OneBone6", 0.01),
    ("JumpAlong20Stiff30Spring70OneBone6Angle", 0.005),
    ("JumpAlong20Stiff30Spring70Endpoint6", 0.01),
    ("JumpAlong20Stiff30Spring70Endpoint6Angle", 0.005),
    ("JumpAlong20Stiff30Spring70OneBone10", 0.015),
    ("JumpAlong20Stiff30Spring70OneBone10Angle", 0.005),
    ("JumpAlong20Stiff30Spring70Endpoint10", 0.01),
    ("JumpAlong20Stiff30Spring70Endpoint10Angle", 0.005),
    ("JumpAlong20Stiff30Spring70OneBone20", 0.005),
    ("JumpAlong20Stiff30Spring70OneBone20Angle", 0.005),
    ("JumpAlong20Stiff30Spring70Endpoint20", 0.005),
    ("JumpAlong20Stiff30Spring70Endpoint20Angle", 0.005),
    ("JumpAlong20Immobile10Spring30OneBone2", 0.015),
    ("JumpAlong20Immobile10Spring30OneBone2Angle", 0.015),
    ("JumpAlong20Immobile10Spring30Endpoint2", 0.01),
    ("JumpAlong20Immobile10Spring30Endpoint2Angle", 0.01),
    ("JumpAlong20Immobile10Spring30OneBone4", 0.015),
    ("JumpAlong20Immobile10Spring30OneBone4Angle", 0.01),
    ("JumpAlong20Immobile10Spring30Endpoint4", 0.01),
    ("JumpAlong20Immobile10Spring30Endpoint4Angle", 0.01),
    ("JumpAlong20Immobile10Spring30OneBone6", 0.015),
    ("JumpAlong20Immobile10Spring30OneBone6Angle", 0.01),
    ("JumpAlong20Immobile10Spring30Endpoint6", 0.015),
    ("JumpAlong20Immobile10Spring30Endpoint6Angle", 0.005),
    ("JumpAlong20Immobile10Spring30OneBone10", 0.01),
    ("JumpAlong20Immobile10Spring30OneBone10Angle", 0.01),
    ("JumpAlong20Immobile10Spring30Endpoint10", 0.01),
    ("JumpAlong20Immobile10Spring30Endpoint10Angle", 0.005),
    ("JumpAlong20Immobile10Spring30OneBone20", 0.01),
    ("JumpAlong20Immobile10Spring30OneBone20Angle", 0.01),
    ("JumpAlong20Immobile10Spring30Endpoint20", 0.01),
    ("JumpAlong20Immobile10Spring30Endpoint20Angle", 0.01),
    ("JumpAlong20Immobile10Spring70OneBone2", 0.005),
    ("JumpAlong20Immobile10Spring70OneBone2Angle", 0.015),
    ("JumpAlong20Immobile10Spring70Endpoint2", 0.01),
    ("JumpAlong20Immobile10Spring70Endpoint2Angle", 0.015),
    ("JumpAlong20Immobile10Spring70OneBone4", 0.015),
    ("JumpAlong20Immobile10Spring70OneBone4Angle", 0.015),
    ("JumpAlong20Immobile10Spring70Endpoint4", 0.015),
    ("JumpAlong20Immobile10Spring70Endpoint4Angle", 0.015),
    ("JumpAlong20Immobile10Spring70OneBone6", 0.02),
    ("JumpAlong20Immobile10Spring70OneBone6Angle", 0.01),
    ("JumpAlong20Immobile10Spring70Endpoint6", 0.015),
    ("JumpAlong20Immobile10Spring70Endpoint6Angle", 0.01),
    ("JumpAlong20Immobile10Spring70OneBone10", 0.02),
    ("JumpAlong20Immobile10Spring70OneBone10Angle", 0.01),
    ("JumpAlong20Immobile10Spring70Endpoint10", 0.015),
    ("JumpAlong20Immobile10Spring70Endpoint10Angle", 0.01),
    ("JumpAlong20Immobile10Spring70OneBone20", 0.01),
    ("JumpAlong20Immobile10Spring70OneBone20Angle", 0.01),
    ("JumpAlong20Immobile10Spring70Endpoint20", 0.01),
    ("JumpAlong20Immobile10Spring70Endpoint20Angle", 0.01),
    ("JumpAlong20Immobile40Spring30OneBone2", 0.015),
    ("JumpAlong20Immobile40Spring30OneBone2Angle", 0.015),
    ("JumpAlong20Immobile40Spring30Endpoint2", 0.01),
    ("JumpAlong20Immobile40Spring30Endpoint2Angle", 0.01),
    ("JumpAlong20Immobile40Spring30OneBone4", 0.015),
    ("JumpAlong20Immobile40Spring30OneBone4Angle", 0.01),
    ("JumpAlong20Immobile40Spring30Endpoint4", 0.03),
    ("JumpAlong20Immobile40Spring30Endpoint4Angle", 0.01),
    ("JumpAlong20Immobile40Spring30OneBone6", 0.015),
    ("JumpAlong20Immobile40Spring30OneBone6Angle", 0.01),
    ("JumpAlong20Immobile40Spring30Endpoint6", 0.01),
    ("JumpAlong20Immobile40Spring30Endpoint6Angle", 0.01),
    ("JumpAlong20Immobile40Spring30OneBone10", 0.02),
    ("JumpAlong20Immobile40Spring30OneBone10Angle", 0.01),
    ("JumpAlong20Immobile40Spring30Endpoint10", 0.015),
    ("JumpAlong20Immobile40Spring30Endpoint10Angle", 0.005),
    ("JumpAlong20Immobile40Spring30OneBone20", 0.01),
    ("JumpAlong20Immobile40Spring30OneBone20Angle", 0.01),
    ("JumpAlong20Immobile40Spring30Endpoint20", 0.005),
    ("JumpAlong20Immobile40Spring30Endpoint20Angle", 0.005),
    ("JumpAlong20Immobile40Spring70OneBone2", 0.005),
    ("JumpAlong20Immobile40Spring70OneBone2Angle", 0.015),
    ("JumpAlong20Immobile40Spring70Endpoint2", 0.005),
    ("JumpAlong20Immobile40Spring70Endpoint2Angle", 0.015),
    ("JumpAlong20Immobile40Spring70OneBone4", 0.02),
    ("JumpAlong20Immobile40Spring70OneBone4Angle", 0.015),
    ("JumpAlong20Immobile40Spring70Endpoint4", 0.03),
    ("JumpAlong20Immobile40Spring70Endpoint4Angle", 0.015),
    ("JumpAlong20Immobile40Spring70OneBone6", 0.02),
    ("JumpAlong20Immobile40Spring70OneBone6Angle", 0.015),
    ("JumpAlong20Immobile40Spring70Endpoint6", 0.015),
    ("JumpAlong20Immobile40Spring70Endpoint6Angle", 0.01),
    ("JumpAlong20Immobile40Spring70OneBone10", 0.025),
    ("JumpAlong20Immobile40Spring70OneBone10Angle", 0.01),
    ("JumpAlong20Immobile40Spring70Endpoint10", 0.015),
    ("JumpAlong20Immobile40Spring70Endpoint10Angle", 0.01),
    ("JumpAlong20Immobile40Spring70OneBone20", 0.01),
    ("JumpAlong20Immobile40Spring70OneBone20Angle", 0.01),
    ("JumpAlong20Immobile40Spring70Endpoint20", 0.005),
    ("JumpAlong20Immobile40Spring70Endpoint20Angle", 0.005),
    ("JumpAlong20Stretch50Motion15Spring30OneBone2", 0.05),
    ("JumpAlong20Stretch50Motion15Spring30OneBone2Angle", 0.07),
    ("JumpAlong20Stretch50Motion15Spring30Endpoint2", 0.04),
    ("JumpAlong20Stretch50Motion15Spring30Endpoint2Angle", 0.045),
    ("JumpAlong20Stretch50Motion15Spring30OneBone4", 0.02),
    ("JumpAlong20Stretch50Motion15Spring30OneBone4Angle", 0.045),
    ("JumpAlong20Stretch50Motion15Spring30Endpoint4", 0.015),
    ("JumpAlong20Stretch50Motion15Spring30Endpoint4Angle", 0.025),
    ("JumpAlong20Stretch50Motion15Spring30OneBone6", 0.015),
    ("JumpAlong20Stretch50Motion15Spring30OneBone6Angle", 0.01),
    ("JumpAlong20Stretch50Motion15Spring30Endpoint6", 0.01),
    ("JumpAlong20Stretch50Motion15Spring30Endpoint6Angle", 0.01),
    ("JumpAlong20Stretch50Motion15Spring30OneBone10", 0.015),
    ("JumpAlong20Stretch50Motion15Spring30OneBone10Angle", 0.01),
    ("JumpAlong20Stretch50Motion15Spring30Endpoint10", 0.01),
    ("JumpAlong20Stretch50Motion15Spring30Endpoint10Angle", 0.01),
    ("JumpAlong20Stretch50Motion15Spring30OneBone20", 0.01),
    ("JumpAlong20Stretch50Motion15Spring30OneBone20Angle", 0.01),
    ("JumpAlong20Stretch50Motion15Spring30Endpoint20", 0.01),
    ("JumpAlong20Stretch50Motion15Spring30Endpoint20Angle", 0.01),
    ("JumpAlong20Gravity90Falloff80Spring30OneBone2", 0.045),
    ("JumpAlong20Gravity90Falloff80Spring30OneBone2Angle", 0.01),
    ("JumpAlong20Gravity90Falloff80Spring30Endpoint2", 0.025),
    ("JumpAlong20Gravity90Falloff80Spring30Endpoint2Angle", 0.005),
    ("JumpAlong20Gravity90Falloff80Spring30OneBone4", 0.075),
    ("JumpAlong20Gravity90Falloff80Spring30OneBone4Angle", 0.01),
    ("JumpAlong20Gravity90Falloff80Spring30Endpoint4", 0.08),
    ("JumpAlong20Gravity90Falloff80Spring30Endpoint4Angle", 0.005),
    ("JumpAlong20Gravity90Falloff80Spring30OneBone6", 0.05),
    ("JumpAlong20Gravity90Falloff80Spring30OneBone6Angle", 0.01),
    ("JumpAlong20Gravity90Falloff80Spring30Endpoint6", 0.05),
    ("JumpAlong20Gravity90Falloff80Spring30Endpoint6Angle", 0.005),
    ("JumpAlong20Gravity90Falloff80Spring30OneBone10", 0.045),
    ("JumpAlong20Gravity90Falloff80Spring30OneBone10Angle", 0.01),
    ("JumpAlong20Gravity90Falloff80Spring30Endpoint10", 0.03),
    ("JumpAlong20Gravity90Falloff80Spring30Endpoint10Angle", 0.005),
    ("JumpAlong20Gravity90Falloff80Spring30OneBone20", 0.005),
    ("JumpAlong20Gravity90Falloff80Spring30OneBone20Angle", 0.005),
    ("JumpAlong20Gravity90Falloff80Spring30Endpoint20", 0.005),
    ("JumpAlong20Gravity90Falloff80Spring30Endpoint20Angle", 0.005),
    ("JumpAgainst8Stiff10Spring30OneBone2", 0.005),
    ("JumpAgainst8Stiff10Spring30OneBone2Angle", 0.005),
    ("JumpAgainst8Stiff10Spring30Endpoint2", 0.005),
    ("JumpAgainst8Stiff10Spring30Endpoint2Angle", 0.005),
    ("JumpAgainst8Stiff10Spring30OneBone4", 0.005),
    ("JumpAgainst8Stiff10Spring30OneBone4Angle", 0.005),
    ("JumpAgainst8Stiff10Spring30Endpoint4", 0.005),
    ("JumpAgainst8Stiff10Spring30Endpoint4Angle", 0.005),
    ("JumpAgainst8Stiff10Spring30OneBone6", 0.005),
    ("JumpAgainst8Stiff10Spring30OneBone6Angle", 0.005),
    ("JumpAgainst8Stiff10Spring30Endpoint6", 0.005),
    ("JumpAgainst8Stiff10Spring30Endpoint6Angle", 0.005),
    ("JumpAgainst8Stiff10Spring30OneBone10", 0.005),
    ("JumpAgainst8Stiff10Spring30OneBone10Angle", 0.005),
    ("JumpAgainst8Stiff10Spring30Endpoint10", 0.005),
    ("JumpAgainst8Stiff10Spring30Endpoint10Angle", 0.005),
    ("JumpAgainst8Stiff10Spring30OneBone20", 0.005),
    ("JumpAgainst8Stiff10Spring30OneBone20Angle", 0.005),
    ("JumpAgainst8Stiff10Spring30Endpoint20", 0.005),
    ("JumpAgainst8Stiff10Spring30Endpoint20Angle", 0.005),
    ("JumpAgainst8Stiff10Spring70OneBone2", 0.015),
    ("JumpAgainst8Stiff10Spring70OneBone2Angle", 0.01),
    ("JumpAgainst8Stiff10Spring70Endpoint2", 0.01),
    ("JumpAgainst8Stiff10Spring70Endpoint2Angle", 0.01),
    ("JumpAgainst8Stiff10Spring70OneBone4", 0.005),
    ("JumpAgainst8Stiff10Spring70OneBone4Angle", 0.005),
    ("JumpAgainst8Stiff10Spring70Endpoint4", 0.005),
    ("JumpAgainst8Stiff10Spring70Endpoint4Angle", 0.005),
    ("JumpAgainst8Stiff10Spring70OneBone6", 0.005),
    ("JumpAgainst8Stiff10Spring70OneBone6Angle", 0.005),
    ("JumpAgainst8Stiff10Spring70Endpoint6", 0.005),
    ("JumpAgainst8Stiff10Spring70Endpoint6Angle", 0.005),
    ("JumpAgainst8Stiff10Spring70OneBone10", 0.005),
    ("JumpAgainst8Stiff10Spring70OneBone10Angle", 0.005),
    ("JumpAgainst8Stiff10Spring70Endpoint10", 0.005),
    ("JumpAgainst8Stiff10Spring70Endpoint10Angle", 0.005),
    ("JumpAgainst8Stiff10Spring70OneBone20", 0.005),
    ("JumpAgainst8Stiff10Spring70OneBone20Angle", 0.005),
    ("JumpAgainst8Stiff10Spring70Endpoint20", 0.005),
    ("JumpAgainst8Stiff10Spring70Endpoint20Angle", 0.005),
    ("JumpAgainst8Stiff30Spring30OneBone2", 0.005),
    ("JumpAgainst8Stiff30Spring30OneBone2Angle", 0.005),
    ("JumpAgainst8Stiff30Spring30Endpoint2", 0.005),
    ("JumpAgainst8Stiff30Spring30Endpoint2Angle", 0.005),
    ("JumpAgainst8Stiff30Spring30OneBone4", 0.005),
    ("JumpAgainst8Stiff30Spring30OneBone4Angle", 0.005),
    ("JumpAgainst8Stiff30Spring30Endpoint4", 0.005),
    ("JumpAgainst8Stiff30Spring30Endpoint4Angle", 0.005),
    ("JumpAgainst8Stiff30Spring30OneBone6", 0.005),
    ("JumpAgainst8Stiff30Spring30OneBone6Angle", 0.005),
    ("JumpAgainst8Stiff30Spring30Endpoint6", 0.005),
    ("JumpAgainst8Stiff30Spring30Endpoint6Angle", 0.005),
    ("JumpAgainst8Stiff30Spring30OneBone10", 0.005),
    ("JumpAgainst8Stiff30Spring30OneBone10Angle", 0.005),
    ("JumpAgainst8Stiff30Spring30Endpoint10", 0.005),
    ("JumpAgainst8Stiff30Spring30Endpoint10Angle", 0.005),
    ("JumpAgainst8Stiff30Spring30OneBone20", 0.005),
    ("JumpAgainst8Stiff30Spring30OneBone20Angle", 0.005),
    ("JumpAgainst8Stiff30Spring30Endpoint20", 0.005),
    ("JumpAgainst8Stiff30Spring30Endpoint20Angle", 0.005),
    ("JumpAgainst8Stiff30Spring70OneBone2", 0.01),
    ("JumpAgainst8Stiff30Spring70OneBone2Angle", 0.01),
    ("JumpAgainst8Stiff30Spring70Endpoint2", 0.01),
    ("JumpAgainst8Stiff30Spring70Endpoint2Angle", 0.01),
    ("JumpAgainst8Stiff30Spring70OneBone4", 0.005),
    ("JumpAgainst8Stiff30Spring70OneBone4Angle", 0.005),
    ("JumpAgainst8Stiff30Spring70Endpoint4", 0.005),
    ("JumpAgainst8Stiff30Spring70Endpoint4Angle", 0.005),
    ("JumpAgainst8Stiff30Spring70OneBone6", 0.005),
    ("JumpAgainst8Stiff30Spring70OneBone6Angle", 0.005),
    ("JumpAgainst8Stiff30Spring70Endpoint6", 0.005),
    ("JumpAgainst8Stiff30Spring70Endpoint6Angle", 0.005),
    ("JumpAgainst8Stiff30Spring70OneBone10", 0.005),
    ("JumpAgainst8Stiff30Spring70OneBone10Angle", 0.005),
    ("JumpAgainst8Stiff30Spring70Endpoint10", 0.005),
    ("JumpAgainst8Stiff30Spring70Endpoint10Angle", 0.005),
    ("JumpAgainst8Stiff30Spring70OneBone20", 0.005),
    ("JumpAgainst8Stiff30Spring70OneBone20Angle", 0.005),
    ("JumpAgainst8Stiff30Spring70Endpoint20", 0.005),
    ("JumpAgainst8Stiff30Spring70Endpoint20Angle", 0.005),
    ("JumpAgainst8Immobile10Spring30OneBone2", 0.005),
    ("JumpAgainst8Immobile10Spring30OneBone2Angle", 0.005),
    ("JumpAgainst8Immobile10Spring30Endpoint2", 0.005),
    ("JumpAgainst8Immobile10Spring30Endpoint2Angle", 0.005),
    ("JumpAgainst8Immobile10Spring30OneBone4", 0.005),
    ("JumpAgainst8Immobile10Spring30OneBone4Angle", 0.005),
    ("JumpAgainst8Immobile10Spring30Endpoint4", 0.005),
    ("JumpAgainst8Immobile10Spring30Endpoint4Angle", 0.005),
    ("JumpAgainst8Immobile10Spring30OneBone6", 0.005),
    ("JumpAgainst8Immobile10Spring30OneBone6Angle", 0.005),
    ("JumpAgainst8Immobile10Spring30Endpoint6", 0.005),
    ("JumpAgainst8Immobile10Spring30Endpoint6Angle", 0.005),
    ("JumpAgainst8Immobile10Spring30OneBone10", 0.005),
    ("JumpAgainst8Immobile10Spring30OneBone10Angle", 0.005),
    ("JumpAgainst8Immobile10Spring30Endpoint10", 0.005),
    ("JumpAgainst8Immobile10Spring30Endpoint10Angle", 0.005),
    ("JumpAgainst8Immobile10Spring30OneBone20", 0.005),
    ("JumpAgainst8Immobile10Spring30OneBone20Angle", 0.005),
    ("JumpAgainst8Immobile10Spring30Endpoint20", 0.005),
    ("JumpAgainst8Immobile10Spring30Endpoint20Angle", 0.005),
    ("JumpAgainst8Immobile10Spring70OneBone2", 0.02),
    ("JumpAgainst8Immobile10Spring70OneBone2Angle", 0.01),
    ("JumpAgainst8Immobile10Spring70Endpoint2", 0.015),
    ("JumpAgainst8Immobile10Spring70Endpoint2Angle", 0.015),
    ("JumpAgainst8Immobile10Spring70OneBone4", 0.005),
    ("JumpAgainst8Immobile10Spring70OneBone4Angle", 0.005),
    ("JumpAgainst8Immobile10Spring70Endpoint4", 0.005),
    ("JumpAgainst8Immobile10Spring70Endpoint4Angle", 0.005),
    ("JumpAgainst8Immobile10Spring70OneBone6", 0.005),
    ("JumpAgainst8Immobile10Spring70OneBone6Angle", 0.005),
    ("JumpAgainst8Immobile10Spring70Endpoint6", 0.005),
    ("JumpAgainst8Immobile10Spring70Endpoint6Angle", 0.005),
    ("JumpAgainst8Immobile10Spring70OneBone10", 0.005),
    ("JumpAgainst8Immobile10Spring70OneBone10Angle", 0.005),
    ("JumpAgainst8Immobile10Spring70Endpoint10", 0.005),
    ("JumpAgainst8Immobile10Spring70Endpoint10Angle", 0.005),
    ("JumpAgainst8Immobile10Spring70OneBone20", 0.005),
    ("JumpAgainst8Immobile10Spring70OneBone20Angle", 0.005),
    ("JumpAgainst8Immobile10Spring70Endpoint20", 0.005),
    ("JumpAgainst8Immobile10Spring70Endpoint20Angle", 0.005),
    ("JumpAgainst8Immobile40Spring30OneBone2", 0.005),
    ("JumpAgainst8Immobile40Spring30OneBone2Angle", 0.005),
    ("JumpAgainst8Immobile40Spring30Endpoint2", 0.005),
    ("JumpAgainst8Immobile40Spring30Endpoint2Angle", 0.005),
    ("JumpAgainst8Immobile40Spring30OneBone4", 0.005),
    ("JumpAgainst8Immobile40Spring30OneBone4Angle", 0.005),
    ("JumpAgainst8Immobile40Spring30Endpoint4", 0.005),
    ("JumpAgainst8Immobile40Spring30Endpoint4Angle", 0.005),
    ("JumpAgainst8Immobile40Spring30OneBone6", 0.005),
    ("JumpAgainst8Immobile40Spring30OneBone6Angle", 0.005),
    ("JumpAgainst8Immobile40Spring30Endpoint6", 0.005),
    ("JumpAgainst8Immobile40Spring30Endpoint6Angle", 0.005),
    ("JumpAgainst8Immobile40Spring30OneBone10", 0.005),
    ("JumpAgainst8Immobile40Spring30OneBone10Angle", 0.005),
    ("JumpAgainst8Immobile40Spring30Endpoint10", 0.005),
    ("JumpAgainst8Immobile40Spring30Endpoint10Angle", 0.005),
    ("JumpAgainst8Immobile40Spring30OneBone20", 0.005),
    ("JumpAgainst8Immobile40Spring30OneBone20Angle", 0.005),
    ("JumpAgainst8Immobile40Spring30Endpoint20", 0.005),
    ("JumpAgainst8Immobile40Spring30Endpoint20Angle", 0.005),
    ("JumpAgainst8Immobile40Spring70OneBone2", 0.005),
    ("JumpAgainst8Immobile40Spring70OneBone2Angle", 0.005),
    ("JumpAgainst8Immobile40Spring70Endpoint2", 0.01),
    ("JumpAgainst8Immobile40Spring70Endpoint2Angle", 0.01),
    ("JumpAgainst8Immobile40Spring70OneBone4", 0.005),
    ("JumpAgainst8Immobile40Spring70OneBone4Angle", 0.005),
    ("JumpAgainst8Immobile40Spring70Endpoint4", 0.005),
    ("JumpAgainst8Immobile40Spring70Endpoint4Angle", 0.005),
    ("JumpAgainst8Immobile40Spring70OneBone6", 0.005),
    ("JumpAgainst8Immobile40Spring70OneBone6Angle", 0.005),
    ("JumpAgainst8Immobile40Spring70Endpoint6", 0.005),
    ("JumpAgainst8Immobile40Spring70Endpoint6Angle", 0.005),
    ("JumpAgainst8Immobile40Spring70OneBone10", 0.005),
    ("JumpAgainst8Immobile40Spring70OneBone10Angle", 0.005),
    ("JumpAgainst8Immobile40Spring70Endpoint10", 0.005),
    ("JumpAgainst8Immobile40Spring70Endpoint10Angle", 0.005),
    ("JumpAgainst8Immobile40Spring70OneBone20", 0.005),
    ("JumpAgainst8Immobile40Spring70OneBone20Angle", 0.005),
    ("JumpAgainst8Immobile40Spring70Endpoint20", 0.005),
    ("JumpAgainst8Immobile40Spring70Endpoint20Angle", 0.005),
    ("JumpAgainst8Stretch50Motion15Spring30OneBone2", 0.02),
    ("JumpAgainst8Stretch50Motion15Spring30OneBone2Angle", 0.02),
    ("JumpAgainst8Stretch50Motion15Spring30Endpoint2", 0.015),
    ("JumpAgainst8Stretch50Motion15Spring30Endpoint2Angle", 0.015),
    ("JumpAgainst8Stretch50Motion15Spring30OneBone4", 0.01),
    ("JumpAgainst8Stretch50Motion15Spring30OneBone4Angle", 0.01),
    ("JumpAgainst8Stretch50Motion15Spring30Endpoint4", 0.01),
    ("JumpAgainst8Stretch50Motion15Spring30Endpoint4Angle", 0.01),
    ("JumpAgainst8Stretch50Motion15Spring30OneBone6", 0.005),
    ("JumpAgainst8Stretch50Motion15Spring30OneBone6Angle", 0.005),
    ("JumpAgainst8Stretch50Motion15Spring30Endpoint6", 0.005),
    ("JumpAgainst8Stretch50Motion15Spring30Endpoint6Angle", 0.005),
    ("JumpAgainst8Stretch50Motion15Spring30OneBone10", 0.01),
    ("JumpAgainst8Stretch50Motion15Spring30OneBone10Angle", 0.01),
    ("JumpAgainst8Stretch50Motion15Spring30Endpoint10", 0.005),
    ("JumpAgainst8Stretch50Motion15Spring30Endpoint10Angle", 0.005),
    ("JumpAgainst8Stretch50Motion15Spring30OneBone20", 0.01),
    ("JumpAgainst8Stretch50Motion15Spring30OneBone20Angle", 0.01),
    ("JumpAgainst8Stretch50Motion15Spring30Endpoint20", 0.005),
    ("JumpAgainst8Stretch50Motion15Spring30Endpoint20Angle", 0.005),
    ("JumpAgainst8Gravity90Falloff80Spring30OneBone2", 0.005),
    ("JumpAgainst8Gravity90Falloff80Spring30OneBone2Angle", 0.005),
    ("JumpAgainst8Gravity90Falloff80Spring30Endpoint2", 0.005),
    ("JumpAgainst8Gravity90Falloff80Spring30Endpoint2Angle", 0.005),
    ("JumpAgainst8Gravity90Falloff80Spring30OneBone4", 0.005),
    ("JumpAgainst8Gravity90Falloff80Spring30OneBone4Angle", 0.005),
    ("JumpAgainst8Gravity90Falloff80Spring30Endpoint4", 0.005),
    ("JumpAgainst8Gravity90Falloff80Spring30Endpoint4Angle", 0.005),
    ("JumpAgainst8Gravity90Falloff80Spring30OneBone6", 0.005),
    ("JumpAgainst8Gravity90Falloff80Spring30OneBone6Angle", 0.005),
    ("JumpAgainst8Gravity90Falloff80Spring30Endpoint6", 0.005),
    ("JumpAgainst8Gravity90Falloff80Spring30Endpoint6Angle", 0.005),
    ("JumpAgainst8Gravity90Falloff80Spring30OneBone10", 0.005),
    ("JumpAgainst8Gravity90Falloff80Spring30OneBone10Angle", 0.005),
    ("JumpAgainst8Gravity90Falloff80Spring30Endpoint10", 0.005),
    ("JumpAgainst8Gravity90Falloff80Spring30Endpoint10Angle", 0.005),
    ("JumpAgainst8Gravity90Falloff80Spring30OneBone20", 0.005),
    ("JumpAgainst8Gravity90Falloff80Spring30OneBone20Angle", 0.005),
    ("JumpAgainst8Gravity90Falloff80Spring30Endpoint20", 0.005),
    ("JumpAgainst8Gravity90Falloff80Spring30Endpoint20Angle", 0.005),
    ("JumpAgainst20Stiff10Spring30OneBone2", 0.005),
    ("JumpAgainst20Stiff10Spring30OneBone2Angle", 0.005),
    ("JumpAgainst20Stiff10Spring30Endpoint2", 0.005),
    ("JumpAgainst20Stiff10Spring30Endpoint2Angle", 0.005),
    ("JumpAgainst20Stiff10Spring30OneBone4", 0.005),
    ("JumpAgainst20Stiff10Spring30OneBone4Angle", 0.005),
    ("JumpAgainst20Stiff10Spring30Endpoint4", 0.005),
    ("JumpAgainst20Stiff10Spring30Endpoint4Angle", 0.005),
    ("JumpAgainst20Stiff10Spring30OneBone6", 0.005),
    ("JumpAgainst20Stiff10Spring30OneBone6Angle", 0.005),
    ("JumpAgainst20Stiff10Spring30Endpoint6", 0.005),
    ("JumpAgainst20Stiff10Spring30Endpoint6Angle", 0.005),
    ("JumpAgainst20Stiff10Spring30OneBone10", 0.005),
    ("JumpAgainst20Stiff10Spring30OneBone10Angle", 0.005),
    ("JumpAgainst20Stiff10Spring30Endpoint10", 0.005),
    ("JumpAgainst20Stiff10Spring30Endpoint10Angle", 0.005),
    ("JumpAgainst20Stiff10Spring30OneBone20", 0.005),
    ("JumpAgainst20Stiff10Spring30OneBone20Angle", 0.005),
    ("JumpAgainst20Stiff10Spring30Endpoint20", 0.005),
    ("JumpAgainst20Stiff10Spring30Endpoint20Angle", 0.005),
    ("JumpAgainst20Stiff10Spring70OneBone2", 0.015),
    ("JumpAgainst20Stiff10Spring70OneBone2Angle", 0.015),
    ("JumpAgainst20Stiff10Spring70Endpoint2", 0.015),
    ("JumpAgainst20Stiff10Spring70Endpoint2Angle", 0.01),
    ("JumpAgainst20Stiff10Spring70OneBone4", 0.015),
    ("JumpAgainst20Stiff10Spring70OneBone4Angle", 0.01),
    ("JumpAgainst20Stiff10Spring70Endpoint4", 0.015),
    ("JumpAgainst20Stiff10Spring70Endpoint4Angle", 0.01),
    ("JumpAgainst20Stiff10Spring70OneBone6", 0.015),
    ("JumpAgainst20Stiff10Spring70OneBone6Angle", 0.01),
    ("JumpAgainst20Stiff10Spring70Endpoint6", 0.015),
    ("JumpAgainst20Stiff10Spring70Endpoint6Angle", 0.01),
    ("JumpAgainst20Stiff10Spring70OneBone10", 0.005),
    ("JumpAgainst20Stiff10Spring70OneBone10Angle", 0.005),
    ("JumpAgainst20Stiff10Spring70Endpoint10", 0.005),
    ("JumpAgainst20Stiff10Spring70Endpoint10Angle", 0.005),
    ("JumpAgainst20Stiff10Spring70OneBone20", 0.005),
    ("JumpAgainst20Stiff10Spring70OneBone20Angle", 0.005),
    ("JumpAgainst20Stiff10Spring70Endpoint20", 0.005),
    ("JumpAgainst20Stiff10Spring70Endpoint20Angle", 0.005),
    ("JumpAgainst20Stiff30Spring30OneBone2", 0.005),
    ("JumpAgainst20Stiff30Spring30OneBone2Angle", 0.005),
    ("JumpAgainst20Stiff30Spring30Endpoint2", 0.005),
    ("JumpAgainst20Stiff30Spring30Endpoint2Angle", 0.005),
    ("JumpAgainst20Stiff30Spring30OneBone4", 0.005),
    ("JumpAgainst20Stiff30Spring30OneBone4Angle", 0.005),
    ("JumpAgainst20Stiff30Spring30Endpoint4", 0.005),
    ("JumpAgainst20Stiff30Spring30Endpoint4Angle", 0.005),
    ("JumpAgainst20Stiff30Spring30OneBone6", 0.005),
    ("JumpAgainst20Stiff30Spring30OneBone6Angle", 0.005),
    ("JumpAgainst20Stiff30Spring30Endpoint6", 0.005),
    ("JumpAgainst20Stiff30Spring30Endpoint6Angle", 0.005),
    ("JumpAgainst20Stiff30Spring30OneBone10", 0.005),
    ("JumpAgainst20Stiff30Spring30OneBone10Angle", 0.005),
    ("JumpAgainst20Stiff30Spring30Endpoint10", 0.005),
    ("JumpAgainst20Stiff30Spring30Endpoint10Angle", 0.005),
    ("JumpAgainst20Stiff30Spring30OneBone20", 0.005),
    ("JumpAgainst20Stiff30Spring30OneBone20Angle", 0.005),
    ("JumpAgainst20Stiff30Spring30Endpoint20", 0.005),
    ("JumpAgainst20Stiff30Spring30Endpoint20Angle", 0.005),
    ("JumpAgainst20Stiff30Spring70OneBone2", 0.015),
    ("JumpAgainst20Stiff30Spring70OneBone2Angle", 0.015),
    ("JumpAgainst20Stiff30Spring70Endpoint2", 0.01),
    ("JumpAgainst20Stiff30Spring70Endpoint2Angle", 0.01),
    ("JumpAgainst20Stiff30Spring70OneBone4", 0.015),
    ("JumpAgainst20Stiff30Spring70OneBone4Angle", 0.01),
    ("JumpAgainst20Stiff30Spring70Endpoint4", 0.01),
    ("JumpAgainst20Stiff30Spring70Endpoint4Angle", 0.01),
    ("JumpAgainst20Stiff30Spring70OneBone6", 0.005),
    ("JumpAgainst20Stiff30Spring70OneBone6Angle", 0.005),
    ("JumpAgainst20Stiff30Spring70Endpoint6", 0.01),
    ("JumpAgainst20Stiff30Spring70Endpoint6Angle", 0.005),
    ("JumpAgainst20Stiff30Spring70OneBone10", 0.005),
    ("JumpAgainst20Stiff30Spring70OneBone10Angle", 0.005),
    ("JumpAgainst20Stiff30Spring70Endpoint10", 0.005),
    ("JumpAgainst20Stiff30Spring70Endpoint10Angle", 0.005),
    ("JumpAgainst20Stiff30Spring70OneBone20", 0.005),
    ("JumpAgainst20Stiff30Spring70OneBone20Angle", 0.005),
    ("JumpAgainst20Stiff30Spring70Endpoint20", 0.005),
    ("JumpAgainst20Stiff30Spring70Endpoint20Angle", 0.005),
    ("JumpAgainst20Immobile10Spring30OneBone2", 0.005),
    ("JumpAgainst20Immobile10Spring30OneBone2Angle", 0.005),
    ("JumpAgainst20Immobile10Spring30Endpoint2", 0.005),
    ("JumpAgainst20Immobile10Spring30Endpoint2Angle", 0.005),
    ("JumpAgainst20Immobile10Spring30OneBone4", 0.005),
    ("JumpAgainst20Immobile10Spring30OneBone4Angle", 0.005),
    ("JumpAgainst20Immobile10Spring30Endpoint4", 0.005),
    ("JumpAgainst20Immobile10Spring30Endpoint4Angle", 0.005),
    ("JumpAgainst20Immobile10Spring30OneBone6", 0.005),
    ("JumpAgainst20Immobile10Spring30OneBone6Angle", 0.005),
    ("JumpAgainst20Immobile10Spring30Endpoint6", 0.005),
    ("JumpAgainst20Immobile10Spring30Endpoint6Angle", 0.005),
    ("JumpAgainst20Immobile10Spring30OneBone10", 0.005),
    ("JumpAgainst20Immobile10Spring30OneBone10Angle", 0.005),
    ("JumpAgainst20Immobile10Spring30Endpoint10", 0.005),
    ("JumpAgainst20Immobile10Spring30Endpoint10Angle", 0.005),
    ("JumpAgainst20Immobile10Spring30OneBone20", 0.005),
    ("JumpAgainst20Immobile10Spring30OneBone20Angle", 0.005),
    ("JumpAgainst20Immobile10Spring30Endpoint20", 0.005),
    ("JumpAgainst20Immobile10Spring30Endpoint20Angle", 0.005),
    ("JumpAgainst20Immobile10Spring70OneBone2", 0.015),
    ("JumpAgainst20Immobile10Spring70OneBone2Angle", 0.02),
    ("JumpAgainst20Immobile10Spring70Endpoint2", 0.015),
    ("JumpAgainst20Immobile10Spring70Endpoint2Angle", 0.015),
    ("JumpAgainst20Immobile10Spring70OneBone4", 0.015),
    ("JumpAgainst20Immobile10Spring70OneBone4Angle", 0.01),
    ("JumpAgainst20Immobile10Spring70Endpoint4", 0.015),
    ("JumpAgainst20Immobile10Spring70Endpoint4Angle", 0.015),
    ("JumpAgainst20Immobile10Spring70OneBone6", 0.015),
    ("JumpAgainst20Immobile10Spring70OneBone6Angle", 0.01),
    ("JumpAgainst20Immobile10Spring70Endpoint6", 0.015),
    ("JumpAgainst20Immobile10Spring70Endpoint6Angle", 0.015),
    ("JumpAgainst20Immobile10Spring70OneBone10", 0.005),
    ("JumpAgainst20Immobile10Spring70OneBone10Angle", 0.005),
    ("JumpAgainst20Immobile10Spring70Endpoint10", 0.005),
    ("JumpAgainst20Immobile10Spring70Endpoint10Angle", 0.005),
    ("JumpAgainst20Immobile10Spring70OneBone20", 0.005),
    ("JumpAgainst20Immobile10Spring70OneBone20Angle", 0.005),
    ("JumpAgainst20Immobile10Spring70Endpoint20", 0.005),
    ("JumpAgainst20Immobile10Spring70Endpoint20Angle", 0.005),
    ("JumpAgainst20Immobile40Spring30OneBone2", 0.005),
    ("JumpAgainst20Immobile40Spring30OneBone2Angle", 0.005),
    ("JumpAgainst20Immobile40Spring30Endpoint2", 0.005),
    ("JumpAgainst20Immobile40Spring30Endpoint2Angle", 0.005),
    ("JumpAgainst20Immobile40Spring30OneBone4", 0.005),
    ("JumpAgainst20Immobile40Spring30OneBone4Angle", 0.005),
    ("JumpAgainst20Immobile40Spring30Endpoint4", 0.005),
    ("JumpAgainst20Immobile40Spring30Endpoint4Angle", 0.005),
    ("JumpAgainst20Immobile40Spring30OneBone6", 0.005),
    ("JumpAgainst20Immobile40Spring30OneBone6Angle", 0.005),
    ("JumpAgainst20Immobile40Spring30Endpoint6", 0.005),
    ("JumpAgainst20Immobile40Spring30Endpoint6Angle", 0.005),
    ("JumpAgainst20Immobile40Spring30OneBone10", 0.005),
    ("JumpAgainst20Immobile40Spring30OneBone10Angle", 0.005),
    ("JumpAgainst20Immobile40Spring30Endpoint10", 0.005),
    ("JumpAgainst20Immobile40Spring30Endpoint10Angle", 0.005),
    ("JumpAgainst20Immobile40Spring30OneBone20", 0.005),
    ("JumpAgainst20Immobile40Spring30OneBone20Angle", 0.005),
    ("JumpAgainst20Immobile40Spring30Endpoint20", 0.005),
    ("JumpAgainst20Immobile40Spring30Endpoint20Angle", 0.005),
    ("JumpAgainst20Immobile40Spring70OneBone2", 0.015),
    ("JumpAgainst20Immobile40Spring70OneBone2Angle", 0.02),
    ("JumpAgainst20Immobile40Spring70Endpoint2", 0.02),
    ("JumpAgainst20Immobile40Spring70Endpoint2Angle", 0.02),
    ("JumpAgainst20Immobile40Spring70OneBone4", 0.015),
    ("JumpAgainst20Immobile40Spring70OneBone4Angle", 0.015),
    ("JumpAgainst20Immobile40Spring70Endpoint4", 0.015),
    ("JumpAgainst20Immobile40Spring70Endpoint4Angle", 0.015),
    ("JumpAgainst20Immobile40Spring70OneBone6", 0.005),
    ("JumpAgainst20Immobile40Spring70OneBone6Angle", 0.005),
    ("JumpAgainst20Immobile40Spring70Endpoint6", 0.01),
    ("JumpAgainst20Immobile40Spring70Endpoint6Angle", 0.01),
    ("JumpAgainst20Immobile40Spring70OneBone10", 0.005),
    ("JumpAgainst20Immobile40Spring70OneBone10Angle", 0.005),
    ("JumpAgainst20Immobile40Spring70Endpoint10", 0.005),
    ("JumpAgainst20Immobile40Spring70Endpoint10Angle", 0.005),
    ("JumpAgainst20Immobile40Spring70OneBone20", 0.005),
    ("JumpAgainst20Immobile40Spring70OneBone20Angle", 0.005),
    ("JumpAgainst20Immobile40Spring70Endpoint20", 0.005),
    ("JumpAgainst20Immobile40Spring70Endpoint20Angle", 0.005),
    ("JumpAgainst20Stretch50Motion15Spring30OneBone2", 0.025),
    ("JumpAgainst20Stretch50Motion15Spring30OneBone2Angle", 0.025),
    ("JumpAgainst20Stretch50Motion15Spring30Endpoint2", 0.015),
    ("JumpAgainst20Stretch50Motion15Spring30Endpoint2Angle", 0.015),
    ("JumpAgainst20Stretch50Motion15Spring30OneBone4", 0.02),
    ("JumpAgainst20Stretch50Motion15Spring30OneBone4Angle", 0.02),
    ("JumpAgainst20Stretch50Motion15Spring30Endpoint4", 0.01),
    ("JumpAgainst20Stretch50Motion15Spring30Endpoint4Angle", 0.01),
    ("JumpAgainst20Stretch50Motion15Spring30OneBone6", 0.015),
    ("JumpAgainst20Stretch50Motion15Spring30OneBone6Angle", 0.015),
    ("JumpAgainst20Stretch50Motion15Spring30Endpoint6", 0.01),
    ("JumpAgainst20Stretch50Motion15Spring30Endpoint6Angle", 0.01),
    ("JumpAgainst20Stretch50Motion15Spring30OneBone10", 0.01),
    ("JumpAgainst20Stretch50Motion15Spring30OneBone10Angle", 0.01),
    ("JumpAgainst20Stretch50Motion15Spring30Endpoint10", 0.01),
    ("JumpAgainst20Stretch50Motion15Spring30Endpoint10Angle", 0.01),
    ("JumpAgainst20Stretch50Motion15Spring30OneBone20", 0.005),
    ("JumpAgainst20Stretch50Motion15Spring30OneBone20Angle", 0.005),
    ("JumpAgainst20Stretch50Motion15Spring30Endpoint20", 0.005),
    ("JumpAgainst20Stretch50Motion15Spring30Endpoint20Angle", 0.005),
    ("JumpAgainst20Gravity90Falloff80Spring30OneBone2", 0.015),
    ("JumpAgainst20Gravity90Falloff80Spring30OneBone2Angle", 0.01),
    ("JumpAgainst20Gravity90Falloff80Spring30Endpoint2", 0.01),
    ("JumpAgainst20Gravity90Falloff80Spring30Endpoint2Angle", 0.005),
    ("JumpAgainst20Gravity90Falloff80Spring30OneBone4", 0.005),
    ("JumpAgainst20Gravity90Falloff80Spring30OneBone4Angle", 0.005),
    ("JumpAgainst20Gravity90Falloff80Spring30Endpoint4", 0.005),
    ("JumpAgainst20Gravity90Falloff80Spring30Endpoint4Angle", 0.005),
    ("JumpAgainst20Gravity90Falloff80Spring30OneBone6", 0.005),
    ("JumpAgainst20Gravity90Falloff80Spring30OneBone6Angle", 0.005),
    ("JumpAgainst20Gravity90Falloff80Spring30Endpoint6", 0.005),
    ("JumpAgainst20Gravity90Falloff80Spring30Endpoint6Angle", 0.005),
    ("JumpAgainst20Gravity90Falloff80Spring30OneBone10", 0.005),
    ("JumpAgainst20Gravity90Falloff80Spring30OneBone10Angle", 0.005),
    ("JumpAgainst20Gravity90Falloff80Spring30Endpoint10", 0.005),
    ("JumpAgainst20Gravity90Falloff80Spring30Endpoint10Angle", 0.005),
    ("JumpAgainst20Gravity90Falloff80Spring30OneBone20", 0.005),
    ("JumpAgainst20Gravity90Falloff80Spring30OneBone20Angle", 0.005),
    ("JumpAgainst20Gravity90Falloff80Spring30Endpoint20", 0.005),
    ("JumpAgainst20Gravity90Falloff80Spring30Endpoint20Angle", 0.005),
    ("JumpAcross8Stiff10Spring30OneBone2", 0.01),
    ("JumpAcross8Stiff10Spring30OneBone2Angle", 0.005),
    ("JumpAcross8Stiff10Spring30Endpoint2", 0.005),
    ("JumpAcross8Stiff10Spring30Endpoint2Angle", 0.005),
    ("JumpAcross8Stiff10Spring30OneBone4", 0.005),
    ("JumpAcross8Stiff10Spring30OneBone4Angle", 0.005),
    ("JumpAcross8Stiff10Spring30Endpoint4", 0.005),
    ("JumpAcross8Stiff10Spring30Endpoint4Angle", 0.005),
    ("JumpAcross8Stiff10Spring30OneBone6", 0.005),
    ("JumpAcross8Stiff10Spring30OneBone6Angle", 0.005),
    ("JumpAcross8Stiff10Spring30Endpoint6", 0.005),
    ("JumpAcross8Stiff10Spring30Endpoint6Angle", 0.005),
    ("JumpAcross8Stiff10Spring30OneBone10", 0.01),
    ("JumpAcross8Stiff10Spring30OneBone10Angle", 0.01),
    ("JumpAcross8Stiff10Spring30Endpoint10", 0.005),
    ("JumpAcross8Stiff10Spring30Endpoint10Angle", 0.005),
    ("JumpAcross8Stiff10Spring30OneBone20", 0.005),
    ("JumpAcross8Stiff10Spring30OneBone20Angle", 0.005),
    ("JumpAcross8Stiff10Spring30Endpoint20", 0.005),
    ("JumpAcross8Stiff10Spring30Endpoint20Angle", 0.005),
    ("JumpAcross8Stiff10Spring70OneBone2", 0.015),
    ("JumpAcross8Stiff10Spring70OneBone2Angle", 0.01),
    ("JumpAcross8Stiff10Spring70Endpoint2", 0.015),
    ("JumpAcross8Stiff10Spring70Endpoint2Angle", 0.01),
    ("JumpAcross8Stiff10Spring70OneBone4", 0.01),
    ("JumpAcross8Stiff10Spring70OneBone4Angle", 0.01),
    ("JumpAcross8Stiff10Spring70Endpoint4", 0.005),
    ("JumpAcross8Stiff10Spring70Endpoint4Angle", 0.01),
    ("JumpAcross8Stiff10Spring70OneBone6", 0.01),
    ("JumpAcross8Stiff10Spring70OneBone6Angle", 0.01),
    ("JumpAcross8Stiff10Spring70Endpoint6", 0.005),
    ("JumpAcross8Stiff10Spring70Endpoint6Angle", 0.005),
    ("JumpAcross8Stiff10Spring70OneBone10", 0.005),
    ("JumpAcross8Stiff10Spring70OneBone10Angle", 0.005),
    ("JumpAcross8Stiff10Spring70Endpoint10", 0.005),
    ("JumpAcross8Stiff10Spring70Endpoint10Angle", 0.005),
    ("JumpAcross8Stiff10Spring70OneBone20", 0.005),
    ("JumpAcross8Stiff10Spring70OneBone20Angle", 0.005),
    ("JumpAcross8Stiff10Spring70Endpoint20", 0.005),
    ("JumpAcross8Stiff10Spring70Endpoint20Angle", 0.005),
    ("JumpAcross8Stiff30Spring30OneBone2", 0.005),
    ("JumpAcross8Stiff30Spring30OneBone2Angle", 0.005),
    ("JumpAcross8Stiff30Spring30Endpoint2", 0.005),
    ("JumpAcross8Stiff30Spring30Endpoint2Angle", 0.005),
    ("JumpAcross8Stiff30Spring30OneBone4", 0.005),
    ("JumpAcross8Stiff30Spring30OneBone4Angle", 0.005),
    ("JumpAcross8Stiff30Spring30Endpoint4", 0.005),
    ("JumpAcross8Stiff30Spring30Endpoint4Angle", 0.005),
    ("JumpAcross8Stiff30Spring30OneBone6", 0.005),
    ("JumpAcross8Stiff30Spring30OneBone6Angle", 0.005),
    ("JumpAcross8Stiff30Spring30Endpoint6", 0.005),
    ("JumpAcross8Stiff30Spring30Endpoint6Angle", 0.005),
    ("JumpAcross8Stiff30Spring30OneBone10", 0.005),
    ("JumpAcross8Stiff30Spring30OneBone10Angle", 0.005),
    ("JumpAcross8Stiff30Spring30Endpoint10", 0.005),
    ("JumpAcross8Stiff30Spring30Endpoint10Angle", 0.005),
    ("JumpAcross8Stiff30Spring30OneBone20", 0.005),
    ("JumpAcross8Stiff30Spring30OneBone20Angle", 0.005),
    ("JumpAcross8Stiff30Spring30Endpoint20", 0.005),
    ("JumpAcross8Stiff30Spring30Endpoint20Angle", 0.005),
    ("JumpAcross8Stiff30Spring70OneBone2", 0.015),
    ("JumpAcross8Stiff30Spring70OneBone2Angle", 0.01),
    ("JumpAcross8Stiff30Spring70Endpoint2", 0.01),
    ("JumpAcross8Stiff30Spring70Endpoint2Angle", 0.01),
    ("JumpAcross8Stiff30Spring70OneBone4", 0.01),
    ("JumpAcross8Stiff30Spring70OneBone4Angle", 0.01),
    ("JumpAcross8Stiff30Spring70Endpoint4", 0.005),
    ("JumpAcross8Stiff30Spring70Endpoint4Angle", 0.005),
    ("JumpAcross8Stiff30Spring70OneBone6", 0.01),
    ("JumpAcross8Stiff30Spring70OneBone6Angle", 0.005),
    ("JumpAcross8Stiff30Spring70Endpoint6", 0.005),
    ("JumpAcross8Stiff30Spring70Endpoint6Angle", 0.005),
    ("JumpAcross8Stiff30Spring70OneBone10", 0.005),
    ("JumpAcross8Stiff30Spring70OneBone10Angle", 0.005),
    ("JumpAcross8Stiff30Spring70Endpoint10", 0.005),
    ("JumpAcross8Stiff30Spring70Endpoint10Angle", 0.005),
    ("JumpAcross8Stiff30Spring70OneBone20", 0.005),
    ("JumpAcross8Stiff30Spring70OneBone20Angle", 0.005),
    ("JumpAcross8Stiff30Spring70Endpoint20", 0.005),
    ("JumpAcross8Stiff30Spring70Endpoint20Angle", 0.005),
    ("JumpAcross8Immobile10Spring30OneBone2", 0.01),
    ("JumpAcross8Immobile10Spring30OneBone2Angle", 0.01),
    ("JumpAcross8Immobile10Spring30Endpoint2", 0.01),
    ("JumpAcross8Immobile10Spring30Endpoint2Angle", 0.01),
    ("JumpAcross8Immobile10Spring30OneBone4", 0.01),
    ("JumpAcross8Immobile10Spring30OneBone4Angle", 0.01),
    ("JumpAcross8Immobile10Spring30Endpoint4", 0.005),
    ("JumpAcross8Immobile10Spring30Endpoint4Angle", 0.01),
    ("JumpAcross8Immobile10Spring30OneBone6", 0.01),
    ("JumpAcross8Immobile10Spring30OneBone6Angle", 0.01),
    ("JumpAcross8Immobile10Spring30Endpoint6", 0.01),
    ("JumpAcross8Immobile10Spring30Endpoint6Angle", 0.005),
    ("JumpAcross8Immobile10Spring30OneBone10", 0.01),
    ("JumpAcross8Immobile10Spring30OneBone10Angle", 0.01),
    ("JumpAcross8Immobile10Spring30Endpoint10", 0.005),
    ("JumpAcross8Immobile10Spring30Endpoint10Angle", 0.005),
    ("JumpAcross8Immobile10Spring30OneBone20", 0.005),
    ("JumpAcross8Immobile10Spring30OneBone20Angle", 0.005),
    ("JumpAcross8Immobile10Spring30Endpoint20", 0.005),
    ("JumpAcross8Immobile10Spring30Endpoint20Angle", 0.005),
    ("JumpAcross8Immobile10Spring70OneBone2", 0.025),
    ("JumpAcross8Immobile10Spring70OneBone2Angle", 0.015),
    ("JumpAcross8Immobile10Spring70Endpoint2", 0.015),
    ("JumpAcross8Immobile10Spring70Endpoint2Angle", 0.015),
    ("JumpAcross8Immobile10Spring70OneBone4", 0.015),
    ("JumpAcross8Immobile10Spring70OneBone4Angle", 0.015),
    ("JumpAcross8Immobile10Spring70Endpoint4", 0.01),
    ("JumpAcross8Immobile10Spring70Endpoint4Angle", 0.015),
    ("JumpAcross8Immobile10Spring70OneBone6", 0.01),
    ("JumpAcross8Immobile10Spring70OneBone6Angle", 0.01),
    ("JumpAcross8Immobile10Spring70Endpoint6", 0.005),
    ("JumpAcross8Immobile10Spring70Endpoint6Angle", 0.01),
    ("JumpAcross8Immobile10Spring70OneBone10", 0.01),
    ("JumpAcross8Immobile10Spring70OneBone10Angle", 0.01),
    ("JumpAcross8Immobile10Spring70Endpoint10", 0.01),
    ("JumpAcross8Immobile10Spring70Endpoint10Angle", 0.01),
    ("JumpAcross8Immobile10Spring70OneBone20", 0.01),
    ("JumpAcross8Immobile10Spring70OneBone20Angle", 0.01),
    ("JumpAcross8Immobile10Spring70Endpoint20", 0.005),
    ("JumpAcross8Immobile10Spring70Endpoint20Angle", 0.005),
    ("JumpAcross8Immobile40Spring30OneBone2", 0.01),
    ("JumpAcross8Immobile40Spring30OneBone2Angle", 0.01),
    ("JumpAcross8Immobile40Spring30Endpoint2", 0.01),
    ("JumpAcross8Immobile40Spring30Endpoint2Angle", 0.01),
    ("JumpAcross8Immobile40Spring30OneBone4", 0.015),
    ("JumpAcross8Immobile40Spring30OneBone4Angle", 0.01),
    ("JumpAcross8Immobile40Spring30Endpoint4", 0.01),
    ("JumpAcross8Immobile40Spring30Endpoint4Angle", 0.01),
    ("JumpAcross8Immobile40Spring30OneBone6", 0.015),
    ("JumpAcross8Immobile40Spring30OneBone6Angle", 0.01),
    ("JumpAcross8Immobile40Spring30Endpoint6", 0.01),
    ("JumpAcross8Immobile40Spring30Endpoint6Angle", 0.005),
    ("JumpAcross8Immobile40Spring30OneBone10", 0.01),
    ("JumpAcross8Immobile40Spring30OneBone10Angle", 0.01),
    ("JumpAcross8Immobile40Spring30Endpoint10", 0.01),
    ("JumpAcross8Immobile40Spring30Endpoint10Angle", 0.01),
    ("JumpAcross8Immobile40Spring30OneBone20", 0.01),
    ("JumpAcross8Immobile40Spring30OneBone20Angle", 0.01),
    ("JumpAcross8Immobile40Spring30Endpoint20", 0.005),
    ("JumpAcross8Immobile40Spring30Endpoint20Angle", 0.005),
    ("JumpAcross8Immobile40Spring70OneBone2", 0.015),
    ("JumpAcross8Immobile40Spring70OneBone2Angle", 0.015),
    ("JumpAcross8Immobile40Spring70Endpoint2", 0.01),
    ("JumpAcross8Immobile40Spring70Endpoint2Angle", 0.02),
    ("JumpAcross8Immobile40Spring70OneBone4", 0.015),
    ("JumpAcross8Immobile40Spring70OneBone4Angle", 0.015),
    ("JumpAcross8Immobile40Spring70Endpoint4", 0.01),
    ("JumpAcross8Immobile40Spring70Endpoint4Angle", 0.01),
    ("JumpAcross8Immobile40Spring70OneBone6", 0.015),
    ("JumpAcross8Immobile40Spring70OneBone6Angle", 0.01),
    ("JumpAcross8Immobile40Spring70Endpoint6", 0.01),
    ("JumpAcross8Immobile40Spring70Endpoint6Angle", 0.005),
    ("JumpAcross8Immobile40Spring70OneBone10", 0.01),
    ("JumpAcross8Immobile40Spring70OneBone10Angle", 0.01),
    ("JumpAcross8Immobile40Spring70Endpoint10", 0.01),
    ("JumpAcross8Immobile40Spring70Endpoint10Angle", 0.01),
    ("JumpAcross8Immobile40Spring70OneBone20", 0.01),
    ("JumpAcross8Immobile40Spring70OneBone20Angle", 0.01),
    ("JumpAcross8Immobile40Spring70Endpoint20", 0.005),
    ("JumpAcross8Immobile40Spring70Endpoint20Angle", 0.005),
    ("JumpAcross8Stretch50Motion15Spring30OneBone2", 0.02),
    ("JumpAcross8Stretch50Motion15Spring30OneBone2Angle", 0.035),
    ("JumpAcross8Stretch50Motion15Spring30Endpoint2", 0.02),
    ("JumpAcross8Stretch50Motion15Spring30Endpoint2Angle", 0.03),
    ("JumpAcross8Stretch50Motion15Spring30OneBone4", 0.01),
    ("JumpAcross8Stretch50Motion15Spring30OneBone4Angle", 0.01),
    ("JumpAcross8Stretch50Motion15Spring30Endpoint4", 0.01),
    ("JumpAcross8Stretch50Motion15Spring30Endpoint4Angle", 0.01),
    ("JumpAcross8Stretch50Motion15Spring30OneBone6", 0.01),
    ("JumpAcross8Stretch50Motion15Spring30OneBone6Angle", 0.01),
    ("JumpAcross8Stretch50Motion15Spring30Endpoint6", 0.01),
    ("JumpAcross8Stretch50Motion15Spring30Endpoint6Angle", 0.01),
    ("JumpAcross8Stretch50Motion15Spring30OneBone10", 0.01),
    ("JumpAcross8Stretch50Motion15Spring30OneBone10Angle", 0.01),
    ("JumpAcross8Stretch50Motion15Spring30Endpoint10", 0.005),
    ("JumpAcross8Stretch50Motion15Spring30Endpoint10Angle", 0.005),
    ("JumpAcross8Stretch50Motion15Spring30OneBone20", 0.005),
    ("JumpAcross8Stretch50Motion15Spring30OneBone20Angle", 0.005),
    ("JumpAcross8Stretch50Motion15Spring30Endpoint20", 0.005),
    ("JumpAcross8Stretch50Motion15Spring30Endpoint20Angle", 0.005),
    ("JumpAcross8Gravity90Falloff80Spring30OneBone2", 0.01),
    ("JumpAcross8Gravity90Falloff80Spring30OneBone2Angle", 0.005),
    ("JumpAcross8Gravity90Falloff80Spring30Endpoint2", 0.01),
    ("JumpAcross8Gravity90Falloff80Spring30Endpoint2Angle", 0.005),
    ("JumpAcross8Gravity90Falloff80Spring30OneBone4", 0.01),
    ("JumpAcross8Gravity90Falloff80Spring30OneBone4Angle", 0.01),
    ("JumpAcross8Gravity90Falloff80Spring30Endpoint4", 0.005),
    ("JumpAcross8Gravity90Falloff80Spring30Endpoint4Angle", 0.01),
    ("JumpAcross8Gravity90Falloff80Spring30OneBone6", 0.005),
    ("JumpAcross8Gravity90Falloff80Spring30OneBone6Angle", 0.01),
    ("JumpAcross8Gravity90Falloff80Spring30Endpoint6", 0.005),
    ("JumpAcross8Gravity90Falloff80Spring30Endpoint6Angle", 0.005),
    ("JumpAcross8Gravity90Falloff80Spring30OneBone10", 0.01),
    ("JumpAcross8Gravity90Falloff80Spring30OneBone10Angle", 0.01),
    ("JumpAcross8Gravity90Falloff80Spring30Endpoint10", 0.005),
    ("JumpAcross8Gravity90Falloff80Spring30Endpoint10Angle", 0.005),
    ("JumpAcross8Gravity90Falloff80Spring30OneBone20", 0.005),
    ("JumpAcross8Gravity90Falloff80Spring30OneBone20Angle", 0.005),
    ("JumpAcross8Gravity90Falloff80Spring30Endpoint20", 0.005),
    ("JumpAcross8Gravity90Falloff80Spring30Endpoint20Angle", 0.005),
    ("JumpAcross20Stiff10Spring30OneBone2", 0.01),
    ("JumpAcross20Stiff10Spring30OneBone2Angle", 0.01),
    ("JumpAcross20Stiff10Spring30Endpoint2", 0.005),
    ("JumpAcross20Stiff10Spring30Endpoint2Angle", 0.01),
    ("JumpAcross20Stiff10Spring30OneBone4", 0.01),
    ("JumpAcross20Stiff10Spring30OneBone4Angle", 0.01),
    ("JumpAcross20Stiff10Spring30Endpoint4", 0.005),
    ("JumpAcross20Stiff10Spring30Endpoint4Angle", 0.005),
    ("JumpAcross20Stiff10Spring30OneBone6", 0.005),
    ("JumpAcross20Stiff10Spring30OneBone6Angle", 0.005),
    ("JumpAcross20Stiff10Spring30Endpoint6", 0.005),
    ("JumpAcross20Stiff10Spring30Endpoint6Angle", 0.005),
    ("JumpAcross20Stiff10Spring30OneBone10", 0.005),
    ("JumpAcross20Stiff10Spring30OneBone10Angle", 0.005),
    ("JumpAcross20Stiff10Spring30Endpoint10", 0.005),
    ("JumpAcross20Stiff10Spring30Endpoint10Angle", 0.005),
    ("JumpAcross20Stiff10Spring30OneBone20", 0.005),
    ("JumpAcross20Stiff10Spring30OneBone20Angle", 0.005),
    ("JumpAcross20Stiff10Spring30Endpoint20", 0.005),
    ("JumpAcross20Stiff10Spring30Endpoint20Angle", 0.005),
    ("JumpAcross20Stiff10Spring70OneBone2", 0.015),
    ("JumpAcross20Stiff10Spring70OneBone2Angle", 0.02),
    ("JumpAcross20Stiff10Spring70Endpoint2", 0.015),
    ("JumpAcross20Stiff10Spring70Endpoint2Angle", 0.01),
    ("JumpAcross20Stiff10Spring70OneBone4", 0.015),
    ("JumpAcross20Stiff10Spring70OneBone4Angle", 0.015),
    ("JumpAcross20Stiff10Spring70Endpoint4", 0.015),
    ("JumpAcross20Stiff10Spring70Endpoint4Angle", 0.01),
    ("JumpAcross20Stiff10Spring70OneBone6", 0.015),
    ("JumpAcross20Stiff10Spring70OneBone6Angle", 0.01),
    ("JumpAcross20Stiff10Spring70Endpoint6", 0.01),
    ("JumpAcross20Stiff10Spring70Endpoint6Angle", 0.01),
    ("JumpAcross20Stiff10Spring70OneBone10", 0.01),
    ("JumpAcross20Stiff10Spring70OneBone10Angle", 0.01),
    ("JumpAcross20Stiff10Spring70Endpoint10", 0.005),
    ("JumpAcross20Stiff10Spring70Endpoint10Angle", 0.01),
    ("JumpAcross20Stiff10Spring70OneBone20", 0.005),
    ("JumpAcross20Stiff10Spring70OneBone20Angle", 0.005),
    ("JumpAcross20Stiff10Spring70Endpoint20", 0.005),
    ("JumpAcross20Stiff10Spring70Endpoint20Angle", 0.005),
    ("JumpAcross20Stiff30Spring30OneBone2", 0.005),
    ("JumpAcross20Stiff30Spring30OneBone2Angle", 0.01),
    ("JumpAcross20Stiff30Spring30Endpoint2", 0.005),
    ("JumpAcross20Stiff30Spring30Endpoint2Angle", 0.01),
    ("JumpAcross20Stiff30Spring30OneBone4", 0.005),
    ("JumpAcross20Stiff30Spring30OneBone4Angle", 0.005),
    ("JumpAcross20Stiff30Spring30Endpoint4", 0.005),
    ("JumpAcross20Stiff30Spring30Endpoint4Angle", 0.005),
    ("JumpAcross20Stiff30Spring30OneBone6", 0.005),
    ("JumpAcross20Stiff30Spring30OneBone6Angle", 0.005),
    ("JumpAcross20Stiff30Spring30Endpoint6", 0.005),
    ("JumpAcross20Stiff30Spring30Endpoint6Angle", 0.005),
    ("JumpAcross20Stiff30Spring30OneBone10", 0.005),
    ("JumpAcross20Stiff30Spring30OneBone10Angle", 0.005),
    ("JumpAcross20Stiff30Spring30Endpoint10", 0.005),
    ("JumpAcross20Stiff30Spring30Endpoint10Angle", 0.005),
    ("JumpAcross20Stiff30Spring30OneBone20", 0.005),
    ("JumpAcross20Stiff30Spring30OneBone20Angle", 0.005),
    ("JumpAcross20Stiff30Spring30Endpoint20", 0.005),
    ("JumpAcross20Stiff30Spring30Endpoint20Angle", 0.005),
    ("JumpAcross20Stiff30Spring70OneBone2", 0.01),
    ("JumpAcross20Stiff30Spring70OneBone2Angle", 0.015),
    ("JumpAcross20Stiff30Spring70Endpoint2", 0.015),
    ("JumpAcross20Stiff30Spring70Endpoint2Angle", 0.01),
    ("JumpAcross20Stiff30Spring70OneBone4", 0.015),
    ("JumpAcross20Stiff30Spring70OneBone4Angle", 0.015),
    ("JumpAcross20Stiff30Spring70Endpoint4", 0.015),
    ("JumpAcross20Stiff30Spring70Endpoint4Angle", 0.01),
    ("JumpAcross20Stiff30Spring70OneBone6", 0.01),
    ("JumpAcross20Stiff30Spring70OneBone6Angle", 0.01),
    ("JumpAcross20Stiff30Spring70Endpoint6", 0.005),
    ("JumpAcross20Stiff30Spring70Endpoint6Angle", 0.01),
    ("JumpAcross20Stiff30Spring70OneBone10", 0.01),
    ("JumpAcross20Stiff30Spring70OneBone10Angle", 0.01),
    ("JumpAcross20Stiff30Spring70Endpoint10", 0.005),
    ("JumpAcross20Stiff30Spring70Endpoint10Angle", 0.005),
    ("JumpAcross20Stiff30Spring70OneBone20", 0.005),
    ("JumpAcross20Stiff30Spring70OneBone20Angle", 0.005),
    ("JumpAcross20Stiff30Spring70Endpoint20", 0.005),
    ("JumpAcross20Stiff30Spring70Endpoint20Angle", 0.005),
    ("JumpAcross20Immobile10Spring30OneBone2", 0.01),
    ("JumpAcross20Immobile10Spring30OneBone2Angle", 0.02),
    ("JumpAcross20Immobile10Spring30Endpoint2", 0.005),
    ("JumpAcross20Immobile10Spring30Endpoint2Angle", 0.01),
    ("JumpAcross20Immobile10Spring30OneBone4", 0.01),
    ("JumpAcross20Immobile10Spring30OneBone4Angle", 0.01),
    ("JumpAcross20Immobile10Spring30Endpoint4", 0.01),
    ("JumpAcross20Immobile10Spring30Endpoint4Angle", 0.01),
    ("JumpAcross20Immobile10Spring30OneBone6", 0.01),
    ("JumpAcross20Immobile10Spring30OneBone6Angle", 0.01),
    ("JumpAcross20Immobile10Spring30Endpoint6", 0.01),
    ("JumpAcross20Immobile10Spring30Endpoint6Angle", 0.01),
    ("JumpAcross20Immobile10Spring30OneBone10", 0.01),
    ("JumpAcross20Immobile10Spring30OneBone10Angle", 0.01),
    ("JumpAcross20Immobile10Spring30Endpoint10", 0.01),
    ("JumpAcross20Immobile10Spring30Endpoint10Angle", 0.01),
    ("JumpAcross20Immobile10Spring30OneBone20", 0.01),
    ("JumpAcross20Immobile10Spring30OneBone20Angle", 0.01),
    ("JumpAcross20Immobile10Spring30Endpoint20", 0.005),
    ("JumpAcross20Immobile10Spring30Endpoint20Angle", 0.005),
    ("JumpAcross20Immobile10Spring70OneBone2", 0.02),
    ("JumpAcross20Immobile10Spring70OneBone2Angle", 0.025),
    ("JumpAcross20Immobile10Spring70Endpoint2", 0.015),
    ("JumpAcross20Immobile10Spring70Endpoint2Angle", 0.015),
    ("JumpAcross20Immobile10Spring70OneBone4", 0.02),
    ("JumpAcross20Immobile10Spring70OneBone4Angle", 0.02),
    ("JumpAcross20Immobile10Spring70Endpoint4", 0.015),
    ("JumpAcross20Immobile10Spring70Endpoint4Angle", 0.015),
    ("JumpAcross20Immobile10Spring70OneBone6", 0.015),
    ("JumpAcross20Immobile10Spring70OneBone6Angle", 0.015),
    ("JumpAcross20Immobile10Spring70Endpoint6", 0.015),
    ("JumpAcross20Immobile10Spring70Endpoint6Angle", 0.015),
    ("JumpAcross20Immobile10Spring70OneBone10", 0.015),
    ("JumpAcross20Immobile10Spring70OneBone10Angle", 0.015),
    ("JumpAcross20Immobile10Spring70Endpoint10", 0.01),
    ("JumpAcross20Immobile10Spring70Endpoint10Angle", 0.015),
    ("JumpAcross20Immobile10Spring70OneBone20", 0.01),
    ("JumpAcross20Immobile10Spring70OneBone20Angle", 0.01),
    ("JumpAcross20Immobile10Spring70Endpoint20", 0.01),
    ("JumpAcross20Immobile10Spring70Endpoint20Angle", 0.005),
    ("JumpAcross20Immobile40Spring30OneBone2", 0.015),
    ("JumpAcross20Immobile40Spring30OneBone2Angle", 0.02),
    ("JumpAcross20Immobile40Spring30Endpoint2", 0.01),
    ("JumpAcross20Immobile40Spring30Endpoint2Angle", 0.01),
    ("JumpAcross20Immobile40Spring30OneBone4", 0.01),
    ("JumpAcross20Immobile40Spring30OneBone4Angle", 0.015),
    ("JumpAcross20Immobile40Spring30Endpoint4", 0.01),
    ("JumpAcross20Immobile40Spring30Endpoint4Angle", 0.01),
    ("JumpAcross20Immobile40Spring30OneBone6", 0.015),
    ("JumpAcross20Immobile40Spring30OneBone6Angle", 0.01),
    ("JumpAcross20Immobile40Spring30Endpoint6", 0.01),
    ("JumpAcross20Immobile40Spring30Endpoint6Angle", 0.01),
    ("JumpAcross20Immobile40Spring30OneBone10", 0.015),
    ("JumpAcross20Immobile40Spring30OneBone10Angle", 0.01),
    ("JumpAcross20Immobile40Spring30Endpoint10", 0.01),
    ("JumpAcross20Immobile40Spring30Endpoint10Angle", 0.01),
    ("JumpAcross20Immobile40Spring30OneBone20", 0.01),
    ("JumpAcross20Immobile40Spring30OneBone20Angle", 0.01),
    ("JumpAcross20Immobile40Spring30Endpoint20", 0.01),
    ("JumpAcross20Immobile40Spring30Endpoint20Angle", 0.01),
    ("JumpAcross20Immobile40Spring70OneBone2", 0.02),
    ("JumpAcross20Immobile40Spring70OneBone2Angle", 0.03),
    ("JumpAcross20Immobile40Spring70Endpoint2", 0.02),
    ("JumpAcross20Immobile40Spring70Endpoint2Angle", 0.02),
    ("JumpAcross20Immobile40Spring70OneBone4", 0.015),
    ("JumpAcross20Immobile40Spring70OneBone4Angle", 0.02),
    ("JumpAcross20Immobile40Spring70Endpoint4", 0.015),
    ("JumpAcross20Immobile40Spring70Endpoint4Angle", 0.015),
    ("JumpAcross20Immobile40Spring70OneBone6", 0.015),
    ("JumpAcross20Immobile40Spring70OneBone6Angle", 0.02),
    ("JumpAcross20Immobile40Spring70Endpoint6", 0.015),
    ("JumpAcross20Immobile40Spring70Endpoint6Angle", 0.015),
    ("JumpAcross20Immobile40Spring70OneBone10", 0.015),
    ("JumpAcross20Immobile40Spring70OneBone10Angle", 0.015),
    ("JumpAcross20Immobile40Spring70Endpoint10", 0.01),
    ("JumpAcross20Immobile40Spring70Endpoint10Angle", 0.01),
    ("JumpAcross20Immobile40Spring70OneBone20", 0.01),
    ("JumpAcross20Immobile40Spring70OneBone20Angle", 0.01),
    ("JumpAcross20Immobile40Spring70Endpoint20", 0.01),
    ("JumpAcross20Immobile40Spring70Endpoint20Angle", 0.01),
    ("JumpAcross20Stretch50Motion15Spring30OneBone2", 0.05),
    ("JumpAcross20Stretch50Motion15Spring30OneBone2Angle", 0.045),
    ("JumpAcross20Stretch50Motion15Spring30Endpoint2", 0.045),
    ("JumpAcross20Stretch50Motion15Spring30Endpoint2Angle", 0.065),
    ("JumpAcross20Stretch50Motion15Spring30OneBone4", 0.025),
    ("JumpAcross20Stretch50Motion15Spring30OneBone4Angle", 0.055),
    ("JumpAcross20Stretch50Motion15Spring30Endpoint4", 0.025),
    ("JumpAcross20Stretch50Motion15Spring30Endpoint4Angle", 0.055),
    ("JumpAcross20Stretch50Motion15Spring30OneBone6", 0.015),
    ("JumpAcross20Stretch50Motion15Spring30OneBone6Angle", 0.02),
    ("JumpAcross20Stretch50Motion15Spring30Endpoint6", 0.015),
    ("JumpAcross20Stretch50Motion15Spring30Endpoint6Angle", 0.02),
    ("JumpAcross20Stretch50Motion15Spring30OneBone10", 0.01),
    ("JumpAcross20Stretch50Motion15Spring30OneBone10Angle", 0.01),
    ("JumpAcross20Stretch50Motion15Spring30Endpoint10", 0.01),
    ("JumpAcross20Stretch50Motion15Spring30Endpoint10Angle", 0.01),
    ("JumpAcross20Stretch50Motion15Spring30OneBone20", 0.01),
    ("JumpAcross20Stretch50Motion15Spring30OneBone20Angle", 0.01),
    ("JumpAcross20Stretch50Motion15Spring30Endpoint20", 0.005),
    ("JumpAcross20Stretch50Motion15Spring30Endpoint20Angle", 0.005),
    ("JumpAcross20Gravity90Falloff80Spring30OneBone2", 0.01),
    ("JumpAcross20Gravity90Falloff80Spring30OneBone2Angle", 0.015),
    ("JumpAcross20Gravity90Falloff80Spring30Endpoint2", 0.015),
    ("JumpAcross20Gravity90Falloff80Spring30Endpoint2Angle", 0.01),
    ("JumpAcross20Gravity90Falloff80Spring30OneBone4", 0.01),
    ("JumpAcross20Gravity90Falloff80Spring30OneBone4Angle", 0.01),
    ("JumpAcross20Gravity90Falloff80Spring30Endpoint4", 0.005),
    ("JumpAcross20Gravity90Falloff80Spring30Endpoint4Angle", 0.01),
    ("JumpAcross20Gravity90Falloff80Spring30OneBone6", 0.01),
    ("JumpAcross20Gravity90Falloff80Spring30OneBone6Angle", 0.01),
    ("JumpAcross20Gravity90Falloff80Spring30Endpoint6", 0.01),
    ("JumpAcross20Gravity90Falloff80Spring30Endpoint6Angle", 0.01),
    ("JumpAcross20Gravity90Falloff80Spring30OneBone10", 0.01),
    ("JumpAcross20Gravity90Falloff80Spring30OneBone10Angle", 0.01),
    ("JumpAcross20Gravity90Falloff80Spring30Endpoint10", 0.005),
    ("JumpAcross20Gravity90Falloff80Spring30Endpoint10Angle", 0.005),
    ("JumpAcross20Gravity90Falloff80Spring30OneBone20", 0.01),
    ("JumpAcross20Gravity90Falloff80Spring30OneBone20Angle", 0.01),
    ("JumpAcross20Gravity90Falloff80Spring30Endpoint20", 0.005),
    ("JumpAcross20Gravity90Falloff80Spring30Endpoint20Angle", 0.005),
    ("JumpAlong8BehindBone10Then2", 0.005),
    ("JumpAlong8BehindBone10Then2Stretch50Motion15", 0.01),
    ("JumpAlong8BehindBone10Then2Gravity90Falloff80", 0.005),
    ("JumpAlong8BehindBone10Then2Angle30", 0.005),
    ("JumpAlong8BehindBone10Then4", 0.005),
    ("JumpAlong8BehindBone10Then4Stretch50Motion15", 0.01),
    ("JumpAlong8BehindBone10Then4Gravity90Falloff80", 0.015),
    ("JumpAlong8BehindBone10Then4Angle30", 0.005),
    ("JumpAlong8BehindBone10Then6", 0.01),
    ("JumpAlong8BehindBone10Then6Stretch50Motion15", 0.01),
    ("JumpAlong8BehindBone10Then6Gravity90Falloff80", 0.01),
    ("JumpAlong8BehindBone10Then6Angle30", 0.005),
    ("JumpAlong8BehindFiveBones6Spring70Stiff10", 0.01),
    ("JumpAlong8BehindFiveBones6Spring70Stiff10SpringCurve", 0.01),
    ("JumpAlong8BehindFiveBones6Spring70Stiff10StiffCurve", 0.01),
    ("JumpAlong8BehindFiveBones6Spring70Stiff10Angle40", 0.01),
    ("JumpAlong8BehindFiveBones6Spring70Stiff10Angle40Rotated20", 0.005),
    ("JumpAlong20BehindBone10Then2", 0.01),
    ("JumpAlong20BehindBone10Then2Stretch50Motion15", 0.02),
    ("JumpAlong20BehindBone10Then2Gravity90Falloff80", 0.04),
    ("JumpAlong20BehindBone10Then2Angle30", 0.01),
    ("JumpAlong20BehindBone10Then4", 0.03),
    ("JumpAlong20BehindBone10Then4Stretch50Motion15", 0.025),
    ("JumpAlong20BehindBone10Then4Gravity90Falloff80", 0.195),
    ("JumpAlong20BehindBone10Then4Angle30", 0.01),
    ("JumpAlong20BehindBone10Then6", 0.01),
    ("JumpAlong20BehindBone10Then6Stretch50Motion15", 0.015),
    ("JumpAlong20BehindBone10Then6Gravity90Falloff80", 0.05),
    ("JumpAlong20BehindBone10Then6Angle30", 0.01),
    ("JumpAlong20BehindFiveBones6Spring70Stiff10", 0.015),
    ("JumpAlong20BehindFiveBones6Spring70Stiff10SpringCurve", 0.015),
    ("JumpAlong20BehindFiveBones6Spring70Stiff10StiffCurve", 0.015),
    ("JumpAlong20BehindFiveBones6Spring70Stiff10Angle40", 0.01),
    ("JumpAlong20BehindFiveBones6Spring70Stiff10Angle40Rotated20", 0.01),
    ("JumpAgainst8BehindBone10Then2", 0.005),
    ("JumpAgainst8BehindBone10Then2Stretch50Motion15", 0.015),
    ("JumpAgainst8BehindBone10Then2Gravity90Falloff80", 0.005),
    ("JumpAgainst8BehindBone10Then2Angle30", 0.005),
    ("JumpAgainst8BehindBone10Then4", 0.005),
    ("JumpAgainst8BehindBone10Then4Stretch50Motion15", 0.01),
    ("JumpAgainst8BehindBone10Then4Gravity90Falloff80", 0.005),
    ("JumpAgainst8BehindBone10Then4Angle30", 0.005),
    ("JumpAgainst8BehindBone10Then6", 0.005),
    ("JumpAgainst8BehindBone10Then6Stretch50Motion15", 0.01),
    ("JumpAgainst8BehindBone10Then6Gravity90Falloff80", 0.005),
    ("JumpAgainst8BehindBone10Then6Angle30", 0.005),
    ("JumpAgainst8BehindFiveBones6Spring70Stiff10", 0.005),
    ("JumpAgainst8BehindFiveBones6Spring70Stiff10SpringCurve", 0.005),
    ("JumpAgainst8BehindFiveBones6Spring70Stiff10StiffCurve", 0.005),
    ("JumpAgainst8BehindFiveBones6Spring70Stiff10Angle40", 0.005),
    ("JumpAgainst8BehindFiveBones6Spring70Stiff10Angle40Rotated20", 0.005),
    ("JumpAgainst20BehindBone10Then2", 0.01),
    ("JumpAgainst20BehindBone10Then2Stretch50Motion15", 0.02),
    ("JumpAgainst20BehindBone10Then2Gravity90Falloff80", 0.005),
    ("JumpAgainst20BehindBone10Then2Angle30", 0.005),
    ("JumpAgainst20BehindBone10Then4", 0.005),
    ("JumpAgainst20BehindBone10Then4Stretch50Motion15", 0.025),
    ("JumpAgainst20BehindBone10Then4Gravity90Falloff80", 0.005),
    ("JumpAgainst20BehindBone10Then4Angle30", 0.005),
    ("JumpAgainst20BehindBone10Then6", 0.005),
    ("JumpAgainst20BehindBone10Then6Stretch50Motion15", 0.025),
    ("JumpAgainst20BehindBone10Then6Gravity90Falloff80", 0.005),
    ("JumpAgainst20BehindBone10Then6Angle30", 0.005),
    ("JumpAgainst20BehindFiveBones6Spring70Stiff10", 0.015),
    ("JumpAgainst20BehindFiveBones6Spring70Stiff10SpringCurve", 0.01),
    ("JumpAgainst20BehindFiveBones6Spring70Stiff10StiffCurve", 0.015),
    ("JumpAgainst20BehindFiveBones6Spring70Stiff10Angle40", 0.01),
    ("JumpAgainst20BehindFiveBones6Spring70Stiff10Angle40Rotated20", 0.015),
    ("JumpAcross8BehindBone10Then2", 0.01),
    ("JumpAcross8BehindBone10Then2Stretch50Motion15", 0.01),
    ("JumpAcross8BehindBone10Then2Gravity90Falloff80", 0.01),
    ("JumpAcross8BehindBone10Then2Angle30", 0.01),
    ("JumpAcross8BehindBone10Then4", 0.01),
    ("JumpAcross8BehindBone10Then4Stretch50Motion15", 0.01),
    ("JumpAcross8BehindBone10Then4Gravity90Falloff80", 0.01),
    ("JumpAcross8BehindBone10Then4Angle30", 0.01),
    ("JumpAcross8BehindBone10Then6", 0.01),
    ("JumpAcross8BehindBone10Then6Stretch50Motion15", 0.01),
    ("JumpAcross8BehindBone10Then6Gravity90Falloff80", 0.01),
    ("JumpAcross8BehindBone10Then6Angle30", 0.01),
    ("JumpAcross8BehindFiveBones6Spring70Stiff10", 0.01),
    ("JumpAcross8BehindFiveBones6Spring70Stiff10SpringCurve", 0.005),
    ("JumpAcross8BehindFiveBones6Spring70Stiff10StiffCurve", 0.01),
    ("JumpAcross8BehindFiveBones6Spring70Stiff10Angle40", 0.005),
    ("JumpAcross8BehindFiveBones6Spring70Stiff10Angle40Rotated20", 0.01),
    ("JumpAcross20BehindBone10Then2", 0.01),
    ("JumpAcross20BehindBone10Then2Stretch50Motion15", 0.02),
    ("JumpAcross20BehindBone10Then2Gravity90Falloff80", 0.01),
    ("JumpAcross20BehindBone10Then2Angle30", 0.005),
    ("JumpAcross20BehindBone10Then4", 0.01),
    ("JumpAcross20BehindBone10Then4Stretch50Motion15", 0.02),
    ("JumpAcross20BehindBone10Then4Gravity90Falloff80", 0.01),
    ("JumpAcross20BehindBone10Then4Angle30", 0.005),
    ("JumpAcross20BehindBone10Then6", 0.01),
    ("JumpAcross20BehindBone10Then6Stretch50Motion15", 0.02),
    ("JumpAcross20BehindBone10Then6Gravity90Falloff80", 0.01),
    ("JumpAcross20BehindBone10Then6Angle30", 0.005),
    ("JumpAcross20BehindFiveBones6Spring70Stiff10", 0.015),
    ("JumpAcross20BehindFiveBones6Spring70Stiff10SpringCurve", 0.01),
    ("JumpAcross20BehindFiveBones6Spring70Stiff10StiffCurve", 0.015),
    ("JumpAcross20BehindFiveBones6Spring70Stiff10Angle40", 0.015),
    ("JumpAcross20BehindFiveBones6Spring70Stiff10Angle40Rotated20", 0.015),
    ("JumpAcross20Stiff10Immobile10Spring30Endpoint10", 0.005),
    ("JumpAcross20Stiff10Immobile10Spring30Endpoint10Angle", 0.005),
    ("JumpAcross20Stiff10Immobile10Spring30Endpoint2", 0.005),
    ("JumpAcross20Stiff10Immobile10Spring30Endpoint20", 0.005),
    ("JumpAcross20Stiff10Immobile10Spring30Endpoint20Angle", 0.005),
    ("JumpAcross20Stiff10Immobile10Spring30Endpoint2Angle", 0.01),
    ("JumpAcross20Stiff10Immobile10Spring30Endpoint4", 0.005),
    ("JumpAcross20Stiff10Immobile10Spring30Endpoint4Angle", 0.005),
    ("JumpAcross20Stiff10Immobile10Spring30Endpoint6", 0.005),
    ("JumpAcross20Stiff10Immobile10Spring30Endpoint6Angle", 0.005),
    ("JumpAcross20Stiff10Immobile10Spring30OneBone10", 0.005),
    ("JumpAcross20Stiff10Immobile10Spring30OneBone10Angle", 0.005),
    ("JumpAcross20Stiff10Immobile10Spring30OneBone2", 0.01),
    ("JumpAcross20Stiff10Immobile10Spring30OneBone20", 0.01),
    ("JumpAcross20Stiff10Immobile10Spring30OneBone20Angle", 0.005),
    ("JumpAcross20Stiff10Immobile10Spring30OneBone2Angle", 0.015),
    ("JumpAcross20Stiff10Immobile10Spring30OneBone4", 0.01),
    ("JumpAcross20Stiff10Immobile10Spring30OneBone4Angle", 0.01),
    ("JumpAcross20Stiff10Immobile10Spring30OneBone6", 0.01),
    ("JumpAcross20Stiff10Immobile10Spring30OneBone6Angle", 0.005),
    ("JumpAcross20Stiff10Immobile10Spring70Endpoint10", 0.005),
    ("JumpAcross20Stiff10Immobile10Spring70Endpoint10Angle", 0.01),
    ("JumpAcross20Stiff10Immobile10Spring70Endpoint2", 0.015),
    ("JumpAcross20Stiff10Immobile10Spring70Endpoint20", 0.005),
    ("JumpAcross20Stiff10Immobile10Spring70Endpoint20Angle", 0.005),
    ("JumpAcross20Stiff10Immobile10Spring70Endpoint2Angle", 0.01),
    ("JumpAcross20Stiff10Immobile10Spring70Endpoint4", 0.015),
    ("JumpAcross20Stiff10Immobile10Spring70Endpoint4Angle", 0.01),
    ("JumpAcross20Stiff10Immobile10Spring70Endpoint6", 0.01),
    ("JumpAcross20Stiff10Immobile10Spring70Endpoint6Angle", 0.01),
    ("JumpAcross20Stiff10Immobile10Spring70OneBone10", 0.01),
    ("JumpAcross20Stiff10Immobile10Spring70OneBone10Angle", 0.01),
    ("JumpAcross20Stiff10Immobile10Spring70OneBone2", 0.015),
    ("JumpAcross20Stiff10Immobile10Spring70OneBone20", 0.005),
    ("JumpAcross20Stiff10Immobile10Spring70OneBone20Angle", 0.005),
    ("JumpAcross20Stiff10Immobile10Spring70OneBone2Angle", 0.02),
    ("JumpAcross20Stiff10Immobile10Spring70OneBone4", 0.01),
    ("JumpAcross20Stiff10Immobile10Spring70OneBone4Angle", 0.015),
    ("JumpAcross20Stiff10Immobile10Spring70OneBone6", 0.01),
    ("JumpAcross20Stiff10Immobile10Spring70OneBone6Angle", 0.015),
    ("JumpAcross20Stiff10Immobile40Spring30Endpoint10", 0.005),
    ("JumpAcross20Stiff10Immobile40Spring30Endpoint10Angle", 0.005),
    ("JumpAcross20Stiff10Immobile40Spring30Endpoint2", 0.005),
    ("JumpAcross20Stiff10Immobile40Spring30Endpoint20", 0.01),
    ("JumpAcross20Stiff10Immobile40Spring30Endpoint20Angle", 0.01),
    ("JumpAcross20Stiff10Immobile40Spring30Endpoint2Angle", 0.01),
    ("JumpAcross20Stiff10Immobile40Spring30Endpoint4", 0.01),
    ("JumpAcross20Stiff10Immobile40Spring30Endpoint4Angle", 0.005),
    ("JumpAcross20Stiff10Immobile40Spring30Endpoint6", 0.01),
    ("JumpAcross20Stiff10Immobile40Spring30Endpoint6Angle", 0.005),
    ("JumpAcross20Stiff10Immobile40Spring30OneBone10", 0.01),
    ("JumpAcross20Stiff10Immobile40Spring30OneBone10Angle", 0.005),
    ("JumpAcross20Stiff10Immobile40Spring30OneBone2", 0.01),
    ("JumpAcross20Stiff10Immobile40Spring30OneBone20", 0.01),
    ("JumpAcross20Stiff10Immobile40Spring30OneBone20Angle", 0.01),
    ("JumpAcross20Stiff10Immobile40Spring30OneBone2Angle", 0.015),
    ("JumpAcross20Stiff10Immobile40Spring30OneBone4", 0.01),
    ("JumpAcross20Stiff10Immobile40Spring30OneBone4Angle", 0.01),
    ("JumpAcross20Stiff10Immobile40Spring30OneBone6", 0.01),
    ("JumpAcross20Stiff10Immobile40Spring30OneBone6Angle", 0.005),
    ("JumpAcross20Stiff10Immobile40Spring70Endpoint10", 0.01),
    ("JumpAcross20Stiff10Immobile40Spring70Endpoint10Angle", 0.005),
    ("JumpAcross20Stiff10Immobile40Spring70Endpoint2", 0.015),
    ("JumpAcross20Stiff10Immobile40Spring70Endpoint20", 0.005),
    ("JumpAcross20Stiff10Immobile40Spring70Endpoint20Angle", 0.005),
    ("JumpAcross20Stiff10Immobile40Spring70Endpoint2Angle", 0.015),
    ("JumpAcross20Stiff10Immobile40Spring70Endpoint4", 0.01),
    ("JumpAcross20Stiff10Immobile40Spring70Endpoint4Angle", 0.015),
    ("JumpAcross20Stiff10Immobile40Spring70Endpoint6", 0.01),
    ("JumpAcross20Stiff10Immobile40Spring70Endpoint6Angle", 0.01),
    ("JumpAcross20Stiff10Immobile40Spring70OneBone10", 0.01),
    ("JumpAcross20Stiff10Immobile40Spring70OneBone10Angle", 0.01),
    ("JumpAcross20Stiff10Immobile40Spring70OneBone2", 0.015),
    ("JumpAcross20Stiff10Immobile40Spring70OneBone20", 0.01),
    ("JumpAcross20Stiff10Immobile40Spring70OneBone20Angle", 0.01),
    ("JumpAcross20Stiff10Immobile40Spring70OneBone2Angle", 0.025),
    ("JumpAcross20Stiff10Immobile40Spring70OneBone4", 0.015),
    ("JumpAcross20Stiff10Immobile40Spring70OneBone4Angle", 0.015),
    ("JumpAcross20Stiff10Immobile40Spring70OneBone6", 0.015),
    ("JumpAcross20Stiff10Immobile40Spring70OneBone6Angle", 0.015),
    ("JumpAcross20Stiff30Immobile10Spring30Endpoint10", 0.005),
    ("JumpAcross20Stiff30Immobile10Spring30Endpoint10Angle", 0.005),
    ("JumpAcross20Stiff30Immobile10Spring30Endpoint2", 0.005),
    ("JumpAcross20Stiff30Immobile10Spring30Endpoint20", 0.005),
    ("JumpAcross20Stiff30Immobile10Spring30Endpoint20Angle", 0.005),
    ("JumpAcross20Stiff30Immobile10Spring30Endpoint2Angle", 0.01),
    ("JumpAcross20Stiff30Immobile10Spring30Endpoint4", 0.005),
    ("JumpAcross20Stiff30Immobile10Spring30Endpoint4Angle", 0.005),
    ("JumpAcross20Stiff30Immobile10Spring30Endpoint6", 0.005),
    ("JumpAcross20Stiff30Immobile10Spring30Endpoint6Angle", 0.005),
    ("JumpAcross20Stiff30Immobile10Spring30OneBone10", 0.005),
    ("JumpAcross20Stiff30Immobile10Spring30OneBone10Angle", 0.005),
    ("JumpAcross20Stiff30Immobile10Spring30OneBone2", 0.01),
    ("JumpAcross20Stiff30Immobile10Spring30OneBone20", 0.005),
    ("JumpAcross20Stiff30Immobile10Spring30OneBone20Angle", 0.005),
    ("JumpAcross20Stiff30Immobile10Spring30OneBone2Angle", 0.01),
    ("JumpAcross20Stiff30Immobile10Spring30OneBone4", 0.01),
    ("JumpAcross20Stiff30Immobile10Spring30OneBone4Angle", 0.005),
    ("JumpAcross20Stiff30Immobile10Spring30OneBone6", 0.005),
    ("JumpAcross20Stiff30Immobile10Spring30OneBone6Angle", 0.005),
    ("JumpAcross20Stiff30Immobile10Spring70Endpoint10", 0.005),
    ("JumpAcross20Stiff30Immobile10Spring70Endpoint10Angle", 0.005),
    ("JumpAcross20Stiff30Immobile10Spring70Endpoint2", 0.015),
    ("JumpAcross20Stiff30Immobile10Spring70Endpoint20", 0.005),
    ("JumpAcross20Stiff30Immobile10Spring70Endpoint20Angle", 0.005),
    ("JumpAcross20Stiff30Immobile10Spring70Endpoint2Angle", 0.01),
    ("JumpAcross20Stiff30Immobile10Spring70Endpoint4", 0.015),
    ("JumpAcross20Stiff30Immobile10Spring70Endpoint4Angle", 0.01),
    ("JumpAcross20Stiff30Immobile10Spring70Endpoint6", 0.005),
    ("JumpAcross20Stiff30Immobile10Spring70Endpoint6Angle", 0.01),
    ("JumpAcross20Stiff30Immobile10Spring70OneBone10", 0.01),
    ("JumpAcross20Stiff30Immobile10Spring70OneBone10Angle", 0.01),
    ("JumpAcross20Stiff30Immobile10Spring70OneBone2", 0.01),
    ("JumpAcross20Stiff30Immobile10Spring70OneBone20", 0.005),
    ("JumpAcross20Stiff30Immobile10Spring70OneBone20Angle", 0.005),
    ("JumpAcross20Stiff30Immobile10Spring70OneBone2Angle", 0.02),
    ("JumpAcross20Stiff30Immobile10Spring70OneBone4", 0.02),
    ("JumpAcross20Stiff30Immobile10Spring70OneBone4Angle", 0.015),
    ("JumpAcross20Stiff30Immobile10Spring70OneBone6", 0.01),
    ("JumpAcross20Stiff30Immobile10Spring70OneBone6Angle", 0.01),
    ("JumpAcross20Stiff30Immobile40Spring30Endpoint10", 0.01),
    ("JumpAcross20Stiff30Immobile40Spring30Endpoint10Angle", 0.005),
    ("JumpAcross20Stiff30Immobile40Spring30Endpoint2", 0.01),
    ("JumpAcross20Stiff30Immobile40Spring30Endpoint20", 0.005),
    ("JumpAcross20Stiff30Immobile40Spring30Endpoint20Angle", 0.005),
    ("JumpAcross20Stiff30Immobile40Spring30Endpoint2Angle", 0.01),
    ("JumpAcross20Stiff30Immobile40Spring30Endpoint4", 0.01),
    ("JumpAcross20Stiff30Immobile40Spring30Endpoint4Angle", 0.01),
    ("JumpAcross20Stiff30Immobile40Spring30Endpoint6", 0.01),
    ("JumpAcross20Stiff30Immobile40Spring30Endpoint6Angle", 0.01),
    ("JumpAcross20Stiff30Immobile40Spring30OneBone10", 0.01),
    ("JumpAcross20Stiff30Immobile40Spring30OneBone10Angle", 0.005),
    ("JumpAcross20Stiff30Immobile40Spring30OneBone2", 0.01),
    ("JumpAcross20Stiff30Immobile40Spring30OneBone20", 0.01),
    ("JumpAcross20Stiff30Immobile40Spring30OneBone20Angle", 0.01),
    ("JumpAcross20Stiff30Immobile40Spring30OneBone2Angle", 0.015),
    ("JumpAcross20Stiff30Immobile40Spring30OneBone4", 0.01),
    ("JumpAcross20Stiff30Immobile40Spring30OneBone4Angle", 0.01),
    ("JumpAcross20Stiff30Immobile40Spring30OneBone6", 0.01),
    ("JumpAcross20Stiff30Immobile40Spring30OneBone6Angle", 0.005),
    ("JumpAcross20Stiff30Immobile40Spring70Endpoint10", 0.01),
    ("JumpAcross20Stiff30Immobile40Spring70Endpoint10Angle", 0.005),
    ("JumpAcross20Stiff30Immobile40Spring70Endpoint2", 0.015),
    ("JumpAcross20Stiff30Immobile40Spring70Endpoint20", 0.005),
    ("JumpAcross20Stiff30Immobile40Spring70Endpoint20Angle", 0.005),
    ("JumpAcross20Stiff30Immobile40Spring70Endpoint2Angle", 0.015),
    ("JumpAcross20Stiff30Immobile40Spring70Endpoint4", 0.01),
    ("JumpAcross20Stiff30Immobile40Spring70Endpoint4Angle", 0.015),
    ("JumpAcross20Stiff30Immobile40Spring70Endpoint6", 0.01),
    ("JumpAcross20Stiff30Immobile40Spring70Endpoint6Angle", 0.01),
    ("JumpAcross20Stiff30Immobile40Spring70OneBone10", 0.015),
    ("JumpAcross20Stiff30Immobile40Spring70OneBone10Angle", 0.005),
    ("JumpAcross20Stiff30Immobile40Spring70OneBone2", 0.01),
    ("JumpAcross20Stiff30Immobile40Spring70OneBone20", 0.01),
    ("JumpAcross20Stiff30Immobile40Spring70OneBone20Angle", 0.01),
    ("JumpAcross20Stiff30Immobile40Spring70OneBone2Angle", 0.025),
    ("JumpAcross20Stiff30Immobile40Spring70OneBone4", 0.015),
    ("JumpAcross20Stiff30Immobile40Spring70OneBone4Angle", 0.015),
    ("JumpAcross20Stiff30Immobile40Spring70OneBone6", 0.015),
    ("JumpAcross20Stiff30Immobile40Spring70OneBone6Angle", 0.01),
    ("JumpAcross8Stiff10Immobile10Spring30Endpoint10", 0.005),
    ("JumpAcross8Stiff10Immobile10Spring30Endpoint10Angle", 0.005),
    ("JumpAcross8Stiff10Immobile10Spring30Endpoint2", 0.005),
    ("JumpAcross8Stiff10Immobile10Spring30Endpoint20", 0.005),
    ("JumpAcross8Stiff10Immobile10Spring30Endpoint20Angle", 0.005),
    ("JumpAcross8Stiff10Immobile10Spring30Endpoint2Angle", 0.005),
    ("JumpAcross8Stiff10Immobile10Spring30Endpoint4", 0.005),
    ("JumpAcross8Stiff10Immobile10Spring30Endpoint4Angle", 0.005),
    ("JumpAcross8Stiff10Immobile10Spring30Endpoint6", 0.005),
    ("JumpAcross8Stiff10Immobile10Spring30Endpoint6Angle", 0.005),
    ("JumpAcross8Stiff10Immobile10Spring30OneBone10", 0.01),
    ("JumpAcross8Stiff10Immobile10Spring30OneBone10Angle", 0.01),
    ("JumpAcross8Stiff10Immobile10Spring30OneBone2", 0.01),
    ("JumpAcross8Stiff10Immobile10Spring30OneBone20", 0.005),
    ("JumpAcross8Stiff10Immobile10Spring30OneBone20Angle", 0.005),
    ("JumpAcross8Stiff10Immobile10Spring30OneBone2Angle", 0.005),
    ("JumpAcross8Stiff10Immobile10Spring30OneBone4", 0.005),
    ("JumpAcross8Stiff10Immobile10Spring30OneBone4Angle", 0.005),
    ("JumpAcross8Stiff10Immobile10Spring30OneBone6", 0.005),
    ("JumpAcross8Stiff10Immobile10Spring30OneBone6Angle", 0.005),
    ("JumpAcross8Stiff10Immobile10Spring70Endpoint10", 0.005),
    ("JumpAcross8Stiff10Immobile10Spring70Endpoint10Angle", 0.005),
    ("JumpAcross8Stiff10Immobile10Spring70Endpoint2", 0.015),
    ("JumpAcross8Stiff10Immobile10Spring70Endpoint20", 0.005),
    ("JumpAcross8Stiff10Immobile10Spring70Endpoint20Angle", 0.005),
    ("JumpAcross8Stiff10Immobile10Spring70Endpoint2Angle", 0.01),
    ("JumpAcross8Stiff10Immobile10Spring70Endpoint4", 0.005),
    ("JumpAcross8Stiff10Immobile10Spring70Endpoint4Angle", 0.01),
    ("JumpAcross8Stiff10Immobile10Spring70Endpoint6", 0.005),
    ("JumpAcross8Stiff10Immobile10Spring70Endpoint6Angle", 0.005),
    ("JumpAcross8Stiff10Immobile10Spring70OneBone10", 0.005),
    ("JumpAcross8Stiff10Immobile10Spring70OneBone10Angle", 0.005),
    ("JumpAcross8Stiff10Immobile10Spring70OneBone2", 0.015),
    ("JumpAcross8Stiff10Immobile10Spring70OneBone20", 0.005),
    ("JumpAcross8Stiff10Immobile10Spring70OneBone20Angle", 0.005),
    ("JumpAcross8Stiff10Immobile10Spring70OneBone2Angle", 0.01),
    ("JumpAcross8Stiff10Immobile10Spring70OneBone4", 0.01),
    ("JumpAcross8Stiff10Immobile10Spring70OneBone4Angle", 0.01),
    ("JumpAcross8Stiff10Immobile10Spring70OneBone6", 0.01),
    ("JumpAcross8Stiff10Immobile10Spring70OneBone6Angle", 0.005),
    ("JumpAcross8Stiff10Immobile40Spring30Endpoint10", 0.005),
    ("JumpAcross8Stiff10Immobile40Spring30Endpoint10Angle", 0.005),
    ("JumpAcross8Stiff10Immobile40Spring30Endpoint2", 0.01),
    ("JumpAcross8Stiff10Immobile40Spring30Endpoint20", 0.005),
    ("JumpAcross8Stiff10Immobile40Spring30Endpoint20Angle", 0.005),
    ("JumpAcross8Stiff10Immobile40Spring30Endpoint2Angle", 0.01),
    ("JumpAcross8Stiff10Immobile40Spring30Endpoint4", 0.005),
    ("JumpAcross8Stiff10Immobile40Spring30Endpoint4Angle", 0.005),
    ("JumpAcross8Stiff10Immobile40Spring30Endpoint6", 0.01),
    ("JumpAcross8Stiff10Immobile40Spring30Endpoint6Angle", 0.005),
    ("JumpAcross8Stiff10Immobile40Spring30OneBone10", 0.005),
    ("JumpAcross8Stiff10Immobile40Spring30OneBone10Angle", 0.005),
    ("JumpAcross8Stiff10Immobile40Spring30OneBone2", 0.01),
    ("JumpAcross8Stiff10Immobile40Spring30OneBone20", 0.005),
    ("JumpAcross8Stiff10Immobile40Spring30OneBone20Angle", 0.005),
    ("JumpAcross8Stiff10Immobile40Spring30OneBone2Angle", 0.01),
    ("JumpAcross8Stiff10Immobile40Spring30OneBone4", 0.01),
    ("JumpAcross8Stiff10Immobile40Spring30OneBone4Angle", 0.005),
    ("JumpAcross8Stiff10Immobile40Spring30OneBone6", 0.01),
    ("JumpAcross8Stiff10Immobile40Spring30OneBone6Angle", 0.005),
    ("JumpAcross8Stiff10Immobile40Spring70Endpoint10", 0.005),
    ("JumpAcross8Stiff10Immobile40Spring70Endpoint10Angle", 0.005),
    ("JumpAcross8Stiff10Immobile40Spring70Endpoint2", 0.01),
    ("JumpAcross8Stiff10Immobile40Spring70Endpoint20", 0.005),
    ("JumpAcross8Stiff10Immobile40Spring70Endpoint20Angle", 0.005),
    ("JumpAcross8Stiff10Immobile40Spring70Endpoint2Angle", 0.015),
    ("JumpAcross8Stiff10Immobile40Spring70Endpoint4", 0.01),
    ("JumpAcross8Stiff10Immobile40Spring70Endpoint4Angle", 0.005),
    ("JumpAcross8Stiff10Immobile40Spring70Endpoint6", 0.005),
    ("JumpAcross8Stiff10Immobile40Spring70Endpoint6Angle", 0.005),
    ("JumpAcross8Stiff10Immobile40Spring70OneBone10", 0.01),
    ("JumpAcross8Stiff10Immobile40Spring70OneBone10Angle", 0.01),
    ("JumpAcross8Stiff10Immobile40Spring70OneBone2", 0.015),
    ("JumpAcross8Stiff10Immobile40Spring70OneBone20", 0.005),
    ("JumpAcross8Stiff10Immobile40Spring70OneBone20Angle", 0.005),
    ("JumpAcross8Stiff10Immobile40Spring70OneBone2Angle", 0.015),
    ("JumpAcross8Stiff10Immobile40Spring70OneBone4", 0.01),
    ("JumpAcross8Stiff10Immobile40Spring70OneBone4Angle", 0.01),
    ("JumpAcross8Stiff10Immobile40Spring70OneBone6", 0.01),
    ("JumpAcross8Stiff10Immobile40Spring70OneBone6Angle", 0.005),
    ("JumpAcross8Stiff30Immobile10Spring30Endpoint10", 0.005),
    ("JumpAcross8Stiff30Immobile10Spring30Endpoint10Angle", 0.005),
    ("JumpAcross8Stiff30Immobile10Spring30Endpoint2", 0.005),
    ("JumpAcross8Stiff30Immobile10Spring30Endpoint20", 0.005),
    ("JumpAcross8Stiff30Immobile10Spring30Endpoint20Angle", 0.005),
    ("JumpAcross8Stiff30Immobile10Spring30Endpoint2Angle", 0.005),
    ("JumpAcross8Stiff30Immobile10Spring30Endpoint4", 0.005),
    ("JumpAcross8Stiff30Immobile10Spring30Endpoint4Angle", 0.005),
    ("JumpAcross8Stiff30Immobile10Spring30Endpoint6", 0.005),
    ("JumpAcross8Stiff30Immobile10Spring30Endpoint6Angle", 0.005),
    ("JumpAcross8Stiff30Immobile10Spring30OneBone10", 0.005),
    ("JumpAcross8Stiff30Immobile10Spring30OneBone10Angle", 0.005),
    ("JumpAcross8Stiff30Immobile10Spring30OneBone2", 0.01),
    ("JumpAcross8Stiff30Immobile10Spring30OneBone20", 0.005),
    ("JumpAcross8Stiff30Immobile10Spring30OneBone20Angle", 0.005),
    ("JumpAcross8Stiff30Immobile10Spring30OneBone2Angle", 0.005),
    ("JumpAcross8Stiff30Immobile10Spring30OneBone4", 0.005),
    ("JumpAcross8Stiff30Immobile10Spring30OneBone4Angle", 0.005),
    ("JumpAcross8Stiff30Immobile10Spring30OneBone6", 0.005),
    ("JumpAcross8Stiff30Immobile10Spring30OneBone6Angle", 0.005),
    ("JumpAcross8Stiff30Immobile10Spring70Endpoint10", 0.005),
    ("JumpAcross8Stiff30Immobile10Spring70Endpoint10Angle", 0.005),
    ("JumpAcross8Stiff30Immobile10Spring70Endpoint2", 0.01),
    ("JumpAcross8Stiff30Immobile10Spring70Endpoint20", 0.005),
    ("JumpAcross8Stiff30Immobile10Spring70Endpoint20Angle", 0.005),
    ("JumpAcross8Stiff30Immobile10Spring70Endpoint2Angle", 0.01),
    ("JumpAcross8Stiff30Immobile10Spring70Endpoint4", 0.005),
    ("JumpAcross8Stiff30Immobile10Spring70Endpoint4Angle", 0.005),
    ("JumpAcross8Stiff30Immobile10Spring70Endpoint6", 0.005),
    ("JumpAcross8Stiff30Immobile10Spring70Endpoint6Angle", 0.005),
    ("JumpAcross8Stiff30Immobile10Spring70OneBone10", 0.005),
    ("JumpAcross8Stiff30Immobile10Spring70OneBone10Angle", 0.005),
    ("JumpAcross8Stiff30Immobile10Spring70OneBone2", 0.015),
    ("JumpAcross8Stiff30Immobile10Spring70OneBone20", 0.005),
    ("JumpAcross8Stiff30Immobile10Spring70OneBone20Angle", 0.005),
    ("JumpAcross8Stiff30Immobile10Spring70OneBone2Angle", 0.015),
    ("JumpAcross8Stiff30Immobile10Spring70OneBone4", 0.01),
    ("JumpAcross8Stiff30Immobile10Spring70OneBone4Angle", 0.01),
    ("JumpAcross8Stiff30Immobile10Spring70OneBone6", 0.01),
    ("JumpAcross8Stiff30Immobile10Spring70OneBone6Angle", 0.005),
    ("JumpAcross8Stiff30Immobile40Spring30Endpoint10", 0.005),
    ("JumpAcross8Stiff30Immobile40Spring30Endpoint10Angle", 0.005),
    ("JumpAcross8Stiff30Immobile40Spring30Endpoint2", 0.01),
    ("JumpAcross8Stiff30Immobile40Spring30Endpoint20", 0.005),
    ("JumpAcross8Stiff30Immobile40Spring30Endpoint20Angle", 0.005),
    ("JumpAcross8Stiff30Immobile40Spring30Endpoint2Angle", 0.01),
    ("JumpAcross8Stiff30Immobile40Spring30Endpoint4", 0.01),
    ("JumpAcross8Stiff30Immobile40Spring30Endpoint4Angle", 0.005),
    ("JumpAcross8Stiff30Immobile40Spring30Endpoint6", 0.005),
    ("JumpAcross8Stiff30Immobile40Spring30Endpoint6Angle", 0.005),
    ("JumpAcross8Stiff30Immobile40Spring30OneBone10", 0.01),
    ("JumpAcross8Stiff30Immobile40Spring30OneBone10Angle", 0.01),
    ("JumpAcross8Stiff30Immobile40Spring30OneBone2", 0.01),
    ("JumpAcross8Stiff30Immobile40Spring30OneBone20", 0.005),
    ("JumpAcross8Stiff30Immobile40Spring30OneBone20Angle", 0.005),
    ("JumpAcross8Stiff30Immobile40Spring30OneBone2Angle", 0.005),
    ("JumpAcross8Stiff30Immobile40Spring30OneBone4", 0.01),
    ("JumpAcross8Stiff30Immobile40Spring30OneBone4Angle", 0.005),
    ("JumpAcross8Stiff30Immobile40Spring30OneBone6", 0.01),
    ("JumpAcross8Stiff30Immobile40Spring30OneBone6Angle", 0.01),
    ("JumpAcross8Stiff30Immobile40Spring70Endpoint10", 0.005),
    ("JumpAcross8Stiff30Immobile40Spring70Endpoint10Angle", 0.005),
    ("JumpAcross8Stiff30Immobile40Spring70Endpoint2", 0.01),
    ("JumpAcross8Stiff30Immobile40Spring70Endpoint20", 0.005),
    ("JumpAcross8Stiff30Immobile40Spring70Endpoint20Angle", 0.005),
    ("JumpAcross8Stiff30Immobile40Spring70Endpoint2Angle", 0.01),
    ("JumpAcross8Stiff30Immobile40Spring70Endpoint4", 0.01),
    ("JumpAcross8Stiff30Immobile40Spring70Endpoint4Angle", 0.01),
    ("JumpAcross8Stiff30Immobile40Spring70Endpoint6", 0.005),
    ("JumpAcross8Stiff30Immobile40Spring70Endpoint6Angle", 0.005),
    ("JumpAcross8Stiff30Immobile40Spring70OneBone10", 0.01),
    ("JumpAcross8Stiff30Immobile40Spring70OneBone10Angle", 0.01),
    ("JumpAcross8Stiff30Immobile40Spring70OneBone2", 0.015),
    ("JumpAcross8Stiff30Immobile40Spring70OneBone20", 0.005),
    ("JumpAcross8Stiff30Immobile40Spring70OneBone20Angle", 0.005),
    ("JumpAcross8Stiff30Immobile40Spring70OneBone2Angle", 0.015),
    ("JumpAcross8Stiff30Immobile40Spring70OneBone4", 0.015),
    ("JumpAcross8Stiff30Immobile40Spring70OneBone4Angle", 0.005),
    ("JumpAcross8Stiff30Immobile40Spring70OneBone6", 0.01),
    ("JumpAcross8Stiff30Immobile40Spring70OneBone6Angle", 0.01),
    ("JumpAgainst20Stiff10Immobile10Spring30Endpoint10", 0.005),
    ("JumpAgainst20Stiff10Immobile10Spring30Endpoint10Angle", 0.005),
    ("JumpAgainst20Stiff10Immobile10Spring30Endpoint2", 0.005),
    ("JumpAgainst20Stiff10Immobile10Spring30Endpoint20", 0.005),
    ("JumpAgainst20Stiff10Immobile10Spring30Endpoint20Angle", 0.005),
    ("JumpAgainst20Stiff10Immobile10Spring30Endpoint2Angle", 0.005),
    ("JumpAgainst20Stiff10Immobile10Spring30Endpoint4", 0.005),
    ("JumpAgainst20Stiff10Immobile10Spring30Endpoint4Angle", 0.005),
    ("JumpAgainst20Stiff10Immobile10Spring30Endpoint6", 0.005),
    ("JumpAgainst20Stiff10Immobile10Spring30Endpoint6Angle", 0.005),
    ("JumpAgainst20Stiff10Immobile10Spring30OneBone10", 0.005),
    ("JumpAgainst20Stiff10Immobile10Spring30OneBone10Angle", 0.005),
    ("JumpAgainst20Stiff10Immobile10Spring30OneBone2", 0.005),
    ("JumpAgainst20Stiff10Immobile10Spring30OneBone20", 0.005),
    ("JumpAgainst20Stiff10Immobile10Spring30OneBone20Angle", 0.005),
    ("JumpAgainst20Stiff10Immobile10Spring30OneBone2Angle", 0.005),
    ("JumpAgainst20Stiff10Immobile10Spring30OneBone4", 0.005),
    ("JumpAgainst20Stiff10Immobile10Spring30OneBone4Angle", 0.005),
    ("JumpAgainst20Stiff10Immobile10Spring30OneBone6", 0.005),
    ("JumpAgainst20Stiff10Immobile10Spring30OneBone6Angle", 0.005),
    ("JumpAgainst20Stiff10Immobile10Spring70Endpoint10", 0.005),
    ("JumpAgainst20Stiff10Immobile10Spring70Endpoint10Angle", 0.005),
    ("JumpAgainst20Stiff10Immobile10Spring70Endpoint2", 0.015),
    ("JumpAgainst20Stiff10Immobile10Spring70Endpoint20", 0.005),
    ("JumpAgainst20Stiff10Immobile10Spring70Endpoint20Angle", 0.005),
    ("JumpAgainst20Stiff10Immobile10Spring70Endpoint2Angle", 0.01),
    ("JumpAgainst20Stiff10Immobile10Spring70Endpoint4", 0.015),
    ("JumpAgainst20Stiff10Immobile10Spring70Endpoint4Angle", 0.01),
    ("JumpAgainst20Stiff10Immobile10Spring70Endpoint6", 0.015),
    ("JumpAgainst20Stiff10Immobile10Spring70Endpoint6Angle", 0.01),
    ("JumpAgainst20Stiff10Immobile10Spring70OneBone10", 0.005),
    ("JumpAgainst20Stiff10Immobile10Spring70OneBone10Angle", 0.005),
    ("JumpAgainst20Stiff10Immobile10Spring70OneBone2", 0.02),
    ("JumpAgainst20Stiff10Immobile10Spring70OneBone20", 0.005),
    ("JumpAgainst20Stiff10Immobile10Spring70OneBone20Angle", 0.005),
    ("JumpAgainst20Stiff10Immobile10Spring70OneBone2Angle", 0.015),
    ("JumpAgainst20Stiff10Immobile10Spring70OneBone4", 0.02),
    ("JumpAgainst20Stiff10Immobile10Spring70OneBone4Angle", 0.01),
    ("JumpAgainst20Stiff10Immobile10Spring70OneBone6", 0.02),
    ("JumpAgainst20Stiff10Immobile10Spring70OneBone6Angle", 0.01),
    ("JumpAgainst20Stiff10Immobile40Spring30Endpoint10", 0.005),
    ("JumpAgainst20Stiff10Immobile40Spring30Endpoint10Angle", 0.005),
    ("JumpAgainst20Stiff10Immobile40Spring30Endpoint2", 0.01),
    ("JumpAgainst20Stiff10Immobile40Spring30Endpoint20", 0.005),
    ("JumpAgainst20Stiff10Immobile40Spring30Endpoint20Angle", 0.005),
    ("JumpAgainst20Stiff10Immobile40Spring30Endpoint2Angle", 0.01),
    ("JumpAgainst20Stiff10Immobile40Spring30Endpoint4", 0.005),
    ("JumpAgainst20Stiff10Immobile40Spring30Endpoint4Angle", 0.005),
    ("JumpAgainst20Stiff10Immobile40Spring30Endpoint6", 0.005),
    ("JumpAgainst20Stiff10Immobile40Spring30Endpoint6Angle", 0.005),
    ("JumpAgainst20Stiff10Immobile40Spring30OneBone10", 0.005),
    ("JumpAgainst20Stiff10Immobile40Spring30OneBone10Angle", 0.005),
    ("JumpAgainst20Stiff10Immobile40Spring30OneBone2", 0.005),
    ("JumpAgainst20Stiff10Immobile40Spring30OneBone20", 0.005),
    ("JumpAgainst20Stiff10Immobile40Spring30OneBone20Angle", 0.005),
    ("JumpAgainst20Stiff10Immobile40Spring30OneBone2Angle", 0.005),
    ("JumpAgainst20Stiff10Immobile40Spring30OneBone4", 0.005),
    ("JumpAgainst20Stiff10Immobile40Spring30OneBone4Angle", 0.005),
    ("JumpAgainst20Stiff10Immobile40Spring30OneBone6", 0.005),
    ("JumpAgainst20Stiff10Immobile40Spring30OneBone6Angle", 0.005),
    ("JumpAgainst20Stiff10Immobile40Spring70Endpoint10", 0.005),
    ("JumpAgainst20Stiff10Immobile40Spring70Endpoint10Angle", 0.005),
    ("JumpAgainst20Stiff10Immobile40Spring70Endpoint2", 0.015),
    ("JumpAgainst20Stiff10Immobile40Spring70Endpoint20", 0.005),
    ("JumpAgainst20Stiff10Immobile40Spring70Endpoint20Angle", 0.005),
    ("JumpAgainst20Stiff10Immobile40Spring70Endpoint2Angle", 0.015),
    ("JumpAgainst20Stiff10Immobile40Spring70Endpoint4", 0.02),
    ("JumpAgainst20Stiff10Immobile40Spring70Endpoint4Angle", 0.01),
    ("JumpAgainst20Stiff10Immobile40Spring70Endpoint6", 0.005),
    ("JumpAgainst20Stiff10Immobile40Spring70Endpoint6Angle", 0.005),
    ("JumpAgainst20Stiff10Immobile40Spring70OneBone10", 0.005),
    ("JumpAgainst20Stiff10Immobile40Spring70OneBone10Angle", 0.005),
    ("JumpAgainst20Stiff10Immobile40Spring70OneBone2", 0.02),
    ("JumpAgainst20Stiff10Immobile40Spring70OneBone20", 0.005),
    ("JumpAgainst20Stiff10Immobile40Spring70OneBone20Angle", 0.005),
    ("JumpAgainst20Stiff10Immobile40Spring70OneBone2Angle", 0.015),
    ("JumpAgainst20Stiff10Immobile40Spring70OneBone4", 0.02),
    ("JumpAgainst20Stiff10Immobile40Spring70OneBone4Angle", 0.01),
    ("JumpAgainst20Stiff10Immobile40Spring70OneBone6", 0.005),
    ("JumpAgainst20Stiff10Immobile40Spring70OneBone6Angle", 0.005),
    ("JumpAgainst20Stiff30Immobile10Spring30Endpoint10", 0.005),
    ("JumpAgainst20Stiff30Immobile10Spring30Endpoint10Angle", 0.005),
    ("JumpAgainst20Stiff30Immobile10Spring30Endpoint2", 0.005),
    ("JumpAgainst20Stiff30Immobile10Spring30Endpoint20", 0.005),
    ("JumpAgainst20Stiff30Immobile10Spring30Endpoint20Angle", 0.005),
    ("JumpAgainst20Stiff30Immobile10Spring30Endpoint2Angle", 0.005),
    ("JumpAgainst20Stiff30Immobile10Spring30Endpoint4", 0.005),
    ("JumpAgainst20Stiff30Immobile10Spring30Endpoint4Angle", 0.005),
    ("JumpAgainst20Stiff30Immobile10Spring30Endpoint6", 0.005),
    ("JumpAgainst20Stiff30Immobile10Spring30Endpoint6Angle", 0.005),
    ("JumpAgainst20Stiff30Immobile10Spring30OneBone10", 0.005),
    ("JumpAgainst20Stiff30Immobile10Spring30OneBone10Angle", 0.005),
    ("JumpAgainst20Stiff30Immobile10Spring30OneBone2", 0.005),
    ("JumpAgainst20Stiff30Immobile10Spring30OneBone20", 0.005),
    ("JumpAgainst20Stiff30Immobile10Spring30OneBone20Angle", 0.005),
    ("JumpAgainst20Stiff30Immobile10Spring30OneBone2Angle", 0.005),
    ("JumpAgainst20Stiff30Immobile10Spring30OneBone4", 0.005),
    ("JumpAgainst20Stiff30Immobile10Spring30OneBone4Angle", 0.005),
    ("JumpAgainst20Stiff30Immobile10Spring30OneBone6", 0.005),
    ("JumpAgainst20Stiff30Immobile10Spring30OneBone6Angle", 0.005),
    ("JumpAgainst20Stiff30Immobile10Spring70Endpoint10", 0.005),
    ("JumpAgainst20Stiff30Immobile10Spring70Endpoint10Angle", 0.005),
    ("JumpAgainst20Stiff30Immobile10Spring70Endpoint2", 0.015),
    ("JumpAgainst20Stiff30Immobile10Spring70Endpoint20", 0.005),
    ("JumpAgainst20Stiff30Immobile10Spring70Endpoint20Angle", 0.005),
    ("JumpAgainst20Stiff30Immobile10Spring70Endpoint2Angle", 0.01),
    ("JumpAgainst20Stiff30Immobile10Spring70Endpoint4", 0.01),
    ("JumpAgainst20Stiff30Immobile10Spring70Endpoint4Angle", 0.01),
    ("JumpAgainst20Stiff30Immobile10Spring70Endpoint6", 0.005),
    ("JumpAgainst20Stiff30Immobile10Spring70Endpoint6Angle", 0.005),
    ("JumpAgainst20Stiff30Immobile10Spring70OneBone10", 0.005),
    ("JumpAgainst20Stiff30Immobile10Spring70OneBone10Angle", 0.005),
    ("JumpAgainst20Stiff30Immobile10Spring70OneBone2", 0.015),
    ("JumpAgainst20Stiff30Immobile10Spring70OneBone20", 0.005),
    ("JumpAgainst20Stiff30Immobile10Spring70OneBone20Angle", 0.005),
    ("JumpAgainst20Stiff30Immobile10Spring70OneBone2Angle", 0.015),
    ("JumpAgainst20Stiff30Immobile10Spring70OneBone4", 0.015),
    ("JumpAgainst20Stiff30Immobile10Spring70OneBone4Angle", 0.01),
    ("JumpAgainst20Stiff30Immobile10Spring70OneBone6", 0.005),
    ("JumpAgainst20Stiff30Immobile10Spring70OneBone6Angle", 0.005),
    ("JumpAgainst20Stiff30Immobile40Spring30Endpoint10", 0.005),
    ("JumpAgainst20Stiff30Immobile40Spring30Endpoint10Angle", 0.005),
    ("JumpAgainst20Stiff30Immobile40Spring30Endpoint2", 0.005),
    ("JumpAgainst20Stiff30Immobile40Spring30Endpoint20", 0.005),
    ("JumpAgainst20Stiff30Immobile40Spring30Endpoint20Angle", 0.005),
    ("JumpAgainst20Stiff30Immobile40Spring30Endpoint2Angle", 0.005),
    ("JumpAgainst20Stiff30Immobile40Spring30Endpoint4", 0.005),
    ("JumpAgainst20Stiff30Immobile40Spring30Endpoint4Angle", 0.005),
    ("JumpAgainst20Stiff30Immobile40Spring30Endpoint6", 0.005),
    ("JumpAgainst20Stiff30Immobile40Spring30Endpoint6Angle", 0.005),
    ("JumpAgainst20Stiff30Immobile40Spring30OneBone10", 0.005),
    ("JumpAgainst20Stiff30Immobile40Spring30OneBone10Angle", 0.005),
    ("JumpAgainst20Stiff30Immobile40Spring30OneBone2", 0.005),
    ("JumpAgainst20Stiff30Immobile40Spring30OneBone20", 0.005),
    ("JumpAgainst20Stiff30Immobile40Spring30OneBone20Angle", 0.005),
    ("JumpAgainst20Stiff30Immobile40Spring30OneBone2Angle", 0.005),
    ("JumpAgainst20Stiff30Immobile40Spring30OneBone4", 0.005),
    ("JumpAgainst20Stiff30Immobile40Spring30OneBone4Angle", 0.005),
    ("JumpAgainst20Stiff30Immobile40Spring30OneBone6", 0.005),
    ("JumpAgainst20Stiff30Immobile40Spring30OneBone6Angle", 0.005),
    ("JumpAgainst20Stiff30Immobile40Spring70Endpoint10", 0.005),
    ("JumpAgainst20Stiff30Immobile40Spring70Endpoint10Angle", 0.005),
    ("JumpAgainst20Stiff30Immobile40Spring70Endpoint2", 0.015),
    ("JumpAgainst20Stiff30Immobile40Spring70Endpoint20", 0.005),
    ("JumpAgainst20Stiff30Immobile40Spring70Endpoint20Angle", 0.005),
    ("JumpAgainst20Stiff30Immobile40Spring70Endpoint2Angle", 0.015),
    ("JumpAgainst20Stiff30Immobile40Spring70Endpoint4", 0.005),
    ("JumpAgainst20Stiff30Immobile40Spring70Endpoint4Angle", 0.005),
    ("JumpAgainst20Stiff30Immobile40Spring70Endpoint6", 0.005),
    ("JumpAgainst20Stiff30Immobile40Spring70Endpoint6Angle", 0.005),
    ("JumpAgainst20Stiff30Immobile40Spring70OneBone10", 0.005),
    ("JumpAgainst20Stiff30Immobile40Spring70OneBone10Angle", 0.005),
    ("JumpAgainst20Stiff30Immobile40Spring70OneBone2", 0.02),
    ("JumpAgainst20Stiff30Immobile40Spring70OneBone20", 0.005),
    ("JumpAgainst20Stiff30Immobile40Spring70OneBone20Angle", 0.005),
    ("JumpAgainst20Stiff30Immobile40Spring70OneBone2Angle", 0.015),
    ("JumpAgainst20Stiff30Immobile40Spring70OneBone4", 0.005),
    ("JumpAgainst20Stiff30Immobile40Spring70OneBone4Angle", 0.005),
    ("JumpAgainst20Stiff30Immobile40Spring70OneBone6", 0.005),
    ("JumpAgainst20Stiff30Immobile40Spring70OneBone6Angle", 0.005),
    ("JumpAgainst8Stiff10Immobile10Spring30Endpoint10", 0.005),
    ("JumpAgainst8Stiff10Immobile10Spring30Endpoint10Angle", 0.005),
    ("JumpAgainst8Stiff10Immobile10Spring30Endpoint2", 0.005),
    ("JumpAgainst8Stiff10Immobile10Spring30Endpoint20", 0.005),
    ("JumpAgainst8Stiff10Immobile10Spring30Endpoint20Angle", 0.005),
    ("JumpAgainst8Stiff10Immobile10Spring30Endpoint2Angle", 0.005),
    ("JumpAgainst8Stiff10Immobile10Spring30Endpoint4", 0.005),
    ("JumpAgainst8Stiff10Immobile10Spring30Endpoint4Angle", 0.005),
    ("JumpAgainst8Stiff10Immobile10Spring30Endpoint6", 0.005),
    ("JumpAgainst8Stiff10Immobile10Spring30Endpoint6Angle", 0.005),
    ("JumpAgainst8Stiff10Immobile10Spring30OneBone10", 0.005),
    ("JumpAgainst8Stiff10Immobile10Spring30OneBone10Angle", 0.005),
    ("JumpAgainst8Stiff10Immobile10Spring30OneBone2", 0.005),
    ("JumpAgainst8Stiff10Immobile10Spring30OneBone20", 0.005),
    ("JumpAgainst8Stiff10Immobile10Spring30OneBone20Angle", 0.005),
    ("JumpAgainst8Stiff10Immobile10Spring30OneBone2Angle", 0.005),
    ("JumpAgainst8Stiff10Immobile10Spring30OneBone4", 0.005),
    ("JumpAgainst8Stiff10Immobile10Spring30OneBone4Angle", 0.005),
    ("JumpAgainst8Stiff10Immobile10Spring30OneBone6", 0.005),
    ("JumpAgainst8Stiff10Immobile10Spring30OneBone6Angle", 0.005),
    ("JumpAgainst8Stiff10Immobile10Spring70Endpoint10", 0.005),
    ("JumpAgainst8Stiff10Immobile10Spring70Endpoint10Angle", 0.005),
    ("JumpAgainst8Stiff10Immobile10Spring70Endpoint2", 0.015),
    ("JumpAgainst8Stiff10Immobile10Spring70Endpoint20", 0.005),
    ("JumpAgainst8Stiff10Immobile10Spring70Endpoint20Angle", 0.005),
    ("JumpAgainst8Stiff10Immobile10Spring70Endpoint2Angle", 0.01),
    ("JumpAgainst8Stiff10Immobile10Spring70Endpoint4", 0.005),
    ("JumpAgainst8Stiff10Immobile10Spring70Endpoint4Angle", 0.005),
    ("JumpAgainst8Stiff10Immobile10Spring70Endpoint6", 0.005),
    ("JumpAgainst8Stiff10Immobile10Spring70Endpoint6Angle", 0.005),
    ("JumpAgainst8Stiff10Immobile10Spring70OneBone10", 0.005),
    ("JumpAgainst8Stiff10Immobile10Spring70OneBone10Angle", 0.005),
    ("JumpAgainst8Stiff10Immobile10Spring70OneBone2", 0.015),
    ("JumpAgainst8Stiff10Immobile10Spring70OneBone20", 0.005),
    ("JumpAgainst8Stiff10Immobile10Spring70OneBone20Angle", 0.005),
    ("JumpAgainst8Stiff10Immobile10Spring70OneBone2Angle", 0.01),
    ("JumpAgainst8Stiff10Immobile10Spring70OneBone4", 0.005),
    ("JumpAgainst8Stiff10Immobile10Spring70OneBone4Angle", 0.005),
    ("JumpAgainst8Stiff10Immobile10Spring70OneBone6", 0.005),
    ("JumpAgainst8Stiff10Immobile10Spring70OneBone6Angle", 0.005),
    ("JumpAgainst8Stiff10Immobile40Spring30Endpoint10", 0.005),
    ("JumpAgainst8Stiff10Immobile40Spring30Endpoint10Angle", 0.005),
    ("JumpAgainst8Stiff10Immobile40Spring30Endpoint2", 0.01),
    ("JumpAgainst8Stiff10Immobile40Spring30Endpoint20", 0.005),
    ("JumpAgainst8Stiff10Immobile40Spring30Endpoint20Angle", 0.005),
    ("JumpAgainst8Stiff10Immobile40Spring30Endpoint2Angle", 0.01),
    ("JumpAgainst8Stiff10Immobile40Spring30Endpoint4", 0.005),
    ("JumpAgainst8Stiff10Immobile40Spring30Endpoint4Angle", 0.005),
    ("JumpAgainst8Stiff10Immobile40Spring30Endpoint6", 0.005),
    ("JumpAgainst8Stiff10Immobile40Spring30Endpoint6Angle", 0.005),
    ("JumpAgainst8Stiff10Immobile40Spring30OneBone10", 0.005),
    ("JumpAgainst8Stiff10Immobile40Spring30OneBone10Angle", 0.005),
    ("JumpAgainst8Stiff10Immobile40Spring30OneBone2", 0.005),
    ("JumpAgainst8Stiff10Immobile40Spring30OneBone20", 0.005),
    ("JumpAgainst8Stiff10Immobile40Spring30OneBone20Angle", 0.005),
    ("JumpAgainst8Stiff10Immobile40Spring30OneBone2Angle", 0.005),
    ("JumpAgainst8Stiff10Immobile40Spring30OneBone4", 0.005),
    ("JumpAgainst8Stiff10Immobile40Spring30OneBone4Angle", 0.005),
    ("JumpAgainst8Stiff10Immobile40Spring30OneBone6", 0.005),
    ("JumpAgainst8Stiff10Immobile40Spring30OneBone6Angle", 0.005),
    ("JumpAgainst8Stiff10Immobile40Spring70Endpoint10", 0.005),
    ("JumpAgainst8Stiff10Immobile40Spring70Endpoint10Angle", 0.005),
    ("JumpAgainst8Stiff10Immobile40Spring70Endpoint2", 0.005),
    ("JumpAgainst8Stiff10Immobile40Spring70Endpoint20", 0.005),
    ("JumpAgainst8Stiff10Immobile40Spring70Endpoint20Angle", 0.005),
    ("JumpAgainst8Stiff10Immobile40Spring70Endpoint2Angle", 0.005),
    ("JumpAgainst8Stiff10Immobile40Spring70Endpoint4", 0.005),
    ("JumpAgainst8Stiff10Immobile40Spring70Endpoint4Angle", 0.005),
    ("JumpAgainst8Stiff10Immobile40Spring70Endpoint6", 0.005),
    ("JumpAgainst8Stiff10Immobile40Spring70Endpoint6Angle", 0.005),
    ("JumpAgainst8Stiff10Immobile40Spring70OneBone10", 0.005),
    ("JumpAgainst8Stiff10Immobile40Spring70OneBone10Angle", 0.005),
    ("JumpAgainst8Stiff10Immobile40Spring70OneBone2", 0.005),
    ("JumpAgainst8Stiff10Immobile40Spring70OneBone20", 0.005),
    ("JumpAgainst8Stiff10Immobile40Spring70OneBone20Angle", 0.005),
    ("JumpAgainst8Stiff10Immobile40Spring70OneBone2Angle", 0.005),
    ("JumpAgainst8Stiff10Immobile40Spring70OneBone4", 0.005),
    ("JumpAgainst8Stiff10Immobile40Spring70OneBone4Angle", 0.005),
    ("JumpAgainst8Stiff10Immobile40Spring70OneBone6", 0.005),
    ("JumpAgainst8Stiff10Immobile40Spring70OneBone6Angle", 0.005),
    ("JumpAgainst8Stiff30Immobile10Spring30Endpoint10", 0.005),
    ("JumpAgainst8Stiff30Immobile10Spring30Endpoint10Angle", 0.005),
    ("JumpAgainst8Stiff30Immobile10Spring30Endpoint2", 0.005),
    ("JumpAgainst8Stiff30Immobile10Spring30Endpoint20", 0.005),
    ("JumpAgainst8Stiff30Immobile10Spring30Endpoint20Angle", 0.005),
    ("JumpAgainst8Stiff30Immobile10Spring30Endpoint2Angle", 0.005),
    ("JumpAgainst8Stiff30Immobile10Spring30Endpoint4", 0.005),
    ("JumpAgainst8Stiff30Immobile10Spring30Endpoint4Angle", 0.005),
    ("JumpAgainst8Stiff30Immobile10Spring30Endpoint6", 0.005),
    ("JumpAgainst8Stiff30Immobile10Spring30Endpoint6Angle", 0.005),
    ("JumpAgainst8Stiff30Immobile10Spring30OneBone10", 0.005),
    ("JumpAgainst8Stiff30Immobile10Spring30OneBone10Angle", 0.005),
    ("JumpAgainst8Stiff30Immobile10Spring30OneBone2", 0.005),
    ("JumpAgainst8Stiff30Immobile10Spring30OneBone20", 0.005),
    ("JumpAgainst8Stiff30Immobile10Spring30OneBone20Angle", 0.005),
    ("JumpAgainst8Stiff30Immobile10Spring30OneBone2Angle", 0.005),
    ("JumpAgainst8Stiff30Immobile10Spring30OneBone4", 0.005),
    ("JumpAgainst8Stiff30Immobile10Spring30OneBone4Angle", 0.005),
    ("JumpAgainst8Stiff30Immobile10Spring30OneBone6", 0.005),
    ("JumpAgainst8Stiff30Immobile10Spring30OneBone6Angle", 0.005),
    ("JumpAgainst8Stiff30Immobile10Spring70Endpoint10", 0.005),
    ("JumpAgainst8Stiff30Immobile10Spring70Endpoint10Angle", 0.005),
    ("JumpAgainst8Stiff30Immobile10Spring70Endpoint2", 0.015),
    ("JumpAgainst8Stiff30Immobile10Spring70Endpoint20", 0.005),
    ("JumpAgainst8Stiff30Immobile10Spring70Endpoint20Angle", 0.005),
    ("JumpAgainst8Stiff30Immobile10Spring70Endpoint2Angle", 0.01),
    ("JumpAgainst8Stiff30Immobile10Spring70Endpoint4", 0.005),
    ("JumpAgainst8Stiff30Immobile10Spring70Endpoint4Angle", 0.005),
    ("JumpAgainst8Stiff30Immobile10Spring70Endpoint6", 0.005),
    ("JumpAgainst8Stiff30Immobile10Spring70Endpoint6Angle", 0.005),
    ("JumpAgainst8Stiff30Immobile10Spring70OneBone10", 0.005),
    ("JumpAgainst8Stiff30Immobile10Spring70OneBone10Angle", 0.005),
    ("JumpAgainst8Stiff30Immobile10Spring70OneBone2", 0.015),
    ("JumpAgainst8Stiff30Immobile10Spring70OneBone20", 0.005),
    ("JumpAgainst8Stiff30Immobile10Spring70OneBone20Angle", 0.005),
    ("JumpAgainst8Stiff30Immobile10Spring70OneBone2Angle", 0.01),
    ("JumpAgainst8Stiff30Immobile10Spring70OneBone4", 0.005),
    ("JumpAgainst8Stiff30Immobile10Spring70OneBone4Angle", 0.005),
    ("JumpAgainst8Stiff30Immobile10Spring70OneBone6", 0.005),
    ("JumpAgainst8Stiff30Immobile10Spring70OneBone6Angle", 0.005),
    ("JumpAgainst8Stiff30Immobile40Spring30Endpoint10", 0.005),
    ("JumpAgainst8Stiff30Immobile40Spring30Endpoint10Angle", 0.005),
    ("JumpAgainst8Stiff30Immobile40Spring30Endpoint2", 0.005),
    ("JumpAgainst8Stiff30Immobile40Spring30Endpoint20", 0.005),
    ("JumpAgainst8Stiff30Immobile40Spring30Endpoint20Angle", 0.005),
    ("JumpAgainst8Stiff30Immobile40Spring30Endpoint2Angle", 0.005),
    ("JumpAgainst8Stiff30Immobile40Spring30Endpoint4", 0.005),
    ("JumpAgainst8Stiff30Immobile40Spring30Endpoint4Angle", 0.005),
    ("JumpAgainst8Stiff30Immobile40Spring30Endpoint6", 0.005),
    ("JumpAgainst8Stiff30Immobile40Spring30Endpoint6Angle", 0.005),
    ("JumpAgainst8Stiff30Immobile40Spring30OneBone10", 0.005),
    ("JumpAgainst8Stiff30Immobile40Spring30OneBone10Angle", 0.005),
    ("JumpAgainst8Stiff30Immobile40Spring30OneBone2", 0.005),
    ("JumpAgainst8Stiff30Immobile40Spring30OneBone20", 0.005),
    ("JumpAgainst8Stiff30Immobile40Spring30OneBone20Angle", 0.005),
    ("JumpAgainst8Stiff30Immobile40Spring30OneBone2Angle", 0.005),
    ("JumpAgainst8Stiff30Immobile40Spring30OneBone4", 0.005),
    ("JumpAgainst8Stiff30Immobile40Spring30OneBone4Angle", 0.005),
    ("JumpAgainst8Stiff30Immobile40Spring30OneBone6", 0.005),
    ("JumpAgainst8Stiff30Immobile40Spring30OneBone6Angle", 0.005),
    ("JumpAgainst8Stiff30Immobile40Spring70Endpoint10", 0.005),
    ("JumpAgainst8Stiff30Immobile40Spring70Endpoint10Angle", 0.005),
    ("JumpAgainst8Stiff30Immobile40Spring70Endpoint2", 0.005),
    ("JumpAgainst8Stiff30Immobile40Spring70Endpoint20", 0.005),
    ("JumpAgainst8Stiff30Immobile40Spring70Endpoint20Angle", 0.005),
    ("JumpAgainst8Stiff30Immobile40Spring70Endpoint2Angle", 0.005),
    ("JumpAgainst8Stiff30Immobile40Spring70Endpoint4", 0.005),
    ("JumpAgainst8Stiff30Immobile40Spring70Endpoint4Angle", 0.005),
    ("JumpAgainst8Stiff30Immobile40Spring70Endpoint6", 0.005),
    ("JumpAgainst8Stiff30Immobile40Spring70Endpoint6Angle", 0.005),
    ("JumpAgainst8Stiff30Immobile40Spring70OneBone10", 0.005),
    ("JumpAgainst8Stiff30Immobile40Spring70OneBone10Angle", 0.005),
    ("JumpAgainst8Stiff30Immobile40Spring70OneBone2", 0.005),
    ("JumpAgainst8Stiff30Immobile40Spring70OneBone20", 0.005),
    ("JumpAgainst8Stiff30Immobile40Spring70OneBone20Angle", 0.005),
    ("JumpAgainst8Stiff30Immobile40Spring70OneBone2Angle", 0.005),
    ("JumpAgainst8Stiff30Immobile40Spring70OneBone4", 0.005),
    ("JumpAgainst8Stiff30Immobile40Spring70OneBone4Angle", 0.005),
    ("JumpAgainst8Stiff30Immobile40Spring70OneBone6", 0.005),
    ("JumpAgainst8Stiff30Immobile40Spring70OneBone6Angle", 0.005),
    ("JumpAlong20Stiff10Immobile10Spring30Endpoint10", 0.01),
    ("JumpAlong20Stiff10Immobile10Spring30Endpoint10Angle", 0.005),
    ("JumpAlong20Stiff10Immobile10Spring30Endpoint2", 0.005),
    ("JumpAlong20Stiff10Immobile10Spring30Endpoint20", 0.005),
    ("JumpAlong20Stiff10Immobile10Spring30Endpoint20Angle", 0.005),
    ("JumpAlong20Stiff10Immobile10Spring30Endpoint2Angle", 0.005),
    ("JumpAlong20Stiff10Immobile10Spring30Endpoint4", 0.01),
    ("JumpAlong20Stiff10Immobile10Spring30Endpoint4Angle", 0.005),
    ("JumpAlong20Stiff10Immobile10Spring30Endpoint6", 0.01),
    ("JumpAlong20Stiff10Immobile10Spring30Endpoint6Angle", 0.005),
    ("JumpAlong20Stiff10Immobile10Spring30OneBone10", 0.01),
    ("JumpAlong20Stiff10Immobile10Spring30OneBone10Angle", 0.005),
    ("JumpAlong20Stiff10Immobile10Spring30OneBone2", 0.01),
    ("JumpAlong20Stiff10Immobile10Spring30OneBone20", 0.005),
    ("JumpAlong20Stiff10Immobile10Spring30OneBone20Angle", 0.005),
    ("JumpAlong20Stiff10Immobile10Spring30OneBone2Angle", 0.015),
    ("JumpAlong20Stiff10Immobile10Spring30OneBone4", 0.01),
    ("JumpAlong20Stiff10Immobile10Spring30OneBone4Angle", 0.005),
    ("JumpAlong20Stiff10Immobile10Spring30OneBone6", 0.01),
    ("JumpAlong20Stiff10Immobile10Spring30OneBone6Angle", 0.01),
    ("JumpAlong20Stiff10Immobile10Spring70Endpoint10", 0.01),
    ("JumpAlong20Stiff10Immobile10Spring70Endpoint10Angle", 0.005),
    ("JumpAlong20Stiff10Immobile10Spring70Endpoint2", 0.005),
    ("JumpAlong20Stiff10Immobile10Spring70Endpoint20", 0.005),
    ("JumpAlong20Stiff10Immobile10Spring70Endpoint20Angle", 0.005),
    ("JumpAlong20Stiff10Immobile10Spring70Endpoint2Angle", 0.01),
    ("JumpAlong20Stiff10Immobile10Spring70Endpoint4", 0.015),
    ("JumpAlong20Stiff10Immobile10Spring70Endpoint4Angle", 0.01),
    ("JumpAlong20Stiff10Immobile10Spring70Endpoint6", 0.01),
    ("JumpAlong20Stiff10Immobile10Spring70Endpoint6Angle", 0.01),
    ("JumpAlong20Stiff10Immobile10Spring70OneBone10", 0.015),
    ("JumpAlong20Stiff10Immobile10Spring70OneBone10Angle", 0.005),
    ("JumpAlong20Stiff10Immobile10Spring70OneBone2", 0.005),
    ("JumpAlong20Stiff10Immobile10Spring70OneBone20", 0.005),
    ("JumpAlong20Stiff10Immobile10Spring70OneBone20Angle", 0.005),
    ("JumpAlong20Stiff10Immobile10Spring70OneBone2Angle", 0.01),
    ("JumpAlong20Stiff10Immobile10Spring70OneBone4", 0.015),
    ("JumpAlong20Stiff10Immobile10Spring70OneBone4Angle", 0.01),
    ("JumpAlong20Stiff10Immobile10Spring70OneBone6", 0.015),
    ("JumpAlong20Stiff10Immobile10Spring70OneBone6Angle", 0.01),
    ("JumpAlong20Stiff10Immobile40Spring30Endpoint10", 0.01),
    ("JumpAlong20Stiff10Immobile40Spring30Endpoint10Angle", 0.005),
    ("JumpAlong20Stiff10Immobile40Spring30Endpoint2", 0.01),
    ("JumpAlong20Stiff10Immobile40Spring30Endpoint20", 0.005),
    ("JumpAlong20Stiff10Immobile40Spring30Endpoint20Angle", 0.005),
    ("JumpAlong20Stiff10Immobile40Spring30Endpoint2Angle", 0.01),
    ("JumpAlong20Stiff10Immobile40Spring30Endpoint4", 0.025),
    ("JumpAlong20Stiff10Immobile40Spring30Endpoint4Angle", 0.005),
    ("JumpAlong20Stiff10Immobile40Spring30Endpoint6", 0.01),
    ("JumpAlong20Stiff10Immobile40Spring30Endpoint6Angle", 0.005),
    ("JumpAlong20Stiff10Immobile40Spring30OneBone10", 0.015),
    ("JumpAlong20Stiff10Immobile40Spring30OneBone10Angle", 0.005),
    ("JumpAlong20Stiff10Immobile40Spring30OneBone2", 0.01),
    ("JumpAlong20Stiff10Immobile40Spring30OneBone20", 0.005),
    ("JumpAlong20Stiff10Immobile40Spring30OneBone20Angle", 0.005),
    ("JumpAlong20Stiff10Immobile40Spring30OneBone2Angle", 0.015),
    ("JumpAlong20Stiff10Immobile40Spring30OneBone4", 0.01),
    ("JumpAlong20Stiff10Immobile40Spring30OneBone4Angle", 0.01),
    ("JumpAlong20Stiff10Immobile40Spring30OneBone6", 0.015),
    ("JumpAlong20Stiff10Immobile40Spring30OneBone6Angle", 0.01),
    ("JumpAlong20Stiff10Immobile40Spring70Endpoint10", 0.01),
    ("JumpAlong20Stiff10Immobile40Spring70Endpoint10Angle", 0.005),
    ("JumpAlong20Stiff10Immobile40Spring70Endpoint2", 0.005),
    ("JumpAlong20Stiff10Immobile40Spring70Endpoint20", 0.005),
    ("JumpAlong20Stiff10Immobile40Spring70Endpoint20Angle", 0.005),
    ("JumpAlong20Stiff10Immobile40Spring70Endpoint2Angle", 0.01),
    ("JumpAlong20Stiff10Immobile40Spring70Endpoint4", 0.025),
    ("JumpAlong20Stiff10Immobile40Spring70Endpoint4Angle", 0.01),
    ("JumpAlong20Stiff10Immobile40Spring70Endpoint6", 0.01),
    ("JumpAlong20Stiff10Immobile40Spring70Endpoint6Angle", 0.01),
    ("JumpAlong20Stiff10Immobile40Spring70OneBone10", 0.02),
    ("JumpAlong20Stiff10Immobile40Spring70OneBone10Angle", 0.005),
    ("JumpAlong20Stiff10Immobile40Spring70OneBone2", 0.005),
    ("JumpAlong20Stiff10Immobile40Spring70OneBone20", 0.005),
    ("JumpAlong20Stiff10Immobile40Spring70OneBone20Angle", 0.005),
    ("JumpAlong20Stiff10Immobile40Spring70OneBone2Angle", 0.015),
    ("JumpAlong20Stiff10Immobile40Spring70OneBone4", 0.015),
    ("JumpAlong20Stiff10Immobile40Spring70OneBone4Angle", 0.01),
    ("JumpAlong20Stiff10Immobile40Spring70OneBone6", 0.015),
    ("JumpAlong20Stiff10Immobile40Spring70OneBone6Angle", 0.01),
    ("JumpAlong20Stiff30Immobile10Spring30Endpoint10", 0.01),
    ("JumpAlong20Stiff30Immobile10Spring30Endpoint10Angle", 0.005),
    ("JumpAlong20Stiff30Immobile10Spring30Endpoint2", 0.005),
    ("JumpAlong20Stiff30Immobile10Spring30Endpoint20", 0.005),
    ("JumpAlong20Stiff30Immobile10Spring30Endpoint20Angle", 0.005),
    ("JumpAlong20Stiff30Immobile10Spring30Endpoint2Angle", 0.005),
    ("JumpAlong20Stiff30Immobile10Spring30Endpoint4", 0.005),
    ("JumpAlong20Stiff30Immobile10Spring30Endpoint4Angle", 0.005),
    ("JumpAlong20Stiff30Immobile10Spring30Endpoint6", 0.01),
    ("JumpAlong20Stiff30Immobile10Spring30Endpoint6Angle", 0.005),
    ("JumpAlong20Stiff30Immobile10Spring30OneBone10", 0.01),
    ("JumpAlong20Stiff30Immobile10Spring30OneBone10Angle", 0.005),
    ("JumpAlong20Stiff30Immobile10Spring30OneBone2", 0.01),
    ("JumpAlong20Stiff30Immobile10Spring30OneBone20", 0.005),
    ("JumpAlong20Stiff30Immobile10Spring30OneBone20Angle", 0.005),
    ("JumpAlong20Stiff30Immobile10Spring30OneBone2Angle", 0.01),
    ("JumpAlong20Stiff30Immobile10Spring30OneBone4", 0.01),
    ("JumpAlong20Stiff30Immobile10Spring30OneBone4Angle", 0.005),
    ("JumpAlong20Stiff30Immobile10Spring30OneBone6", 0.01),
    ("JumpAlong20Stiff30Immobile10Spring30OneBone6Angle", 0.005),
    ("JumpAlong20Stiff30Immobile10Spring70Endpoint10", 0.01),
    ("JumpAlong20Stiff30Immobile10Spring70Endpoint10Angle", 0.005),
    ("JumpAlong20Stiff30Immobile10Spring70Endpoint2", 0.005),
    ("JumpAlong20Stiff30Immobile10Spring70Endpoint20", 0.005),
    ("JumpAlong20Stiff30Immobile10Spring70Endpoint20Angle", 0.005),
    ("JumpAlong20Stiff30Immobile10Spring70Endpoint2Angle", 0.01),
    ("JumpAlong20Stiff30Immobile10Spring70Endpoint4", 0.01),
    ("JumpAlong20Stiff30Immobile10Spring70Endpoint4Angle", 0.005),
    ("JumpAlong20Stiff30Immobile10Spring70Endpoint6", 0.01),
    ("JumpAlong20Stiff30Immobile10Spring70Endpoint6Angle", 0.005),
    ("JumpAlong20Stiff30Immobile10Spring70OneBone10", 0.015),
    ("JumpAlong20Stiff30Immobile10Spring70OneBone10Angle", 0.005),
    ("JumpAlong20Stiff30Immobile10Spring70OneBone2", 0.005),
    ("JumpAlong20Stiff30Immobile10Spring70OneBone20", 0.005),
    ("JumpAlong20Stiff30Immobile10Spring70OneBone20Angle", 0.005),
    ("JumpAlong20Stiff30Immobile10Spring70OneBone2Angle", 0.01),
    ("JumpAlong20Stiff30Immobile10Spring70OneBone4", 0.01),
    ("JumpAlong20Stiff30Immobile10Spring70OneBone4Angle", 0.01),
    ("JumpAlong20Stiff30Immobile10Spring70OneBone6", 0.015),
    ("JumpAlong20Stiff30Immobile10Spring70OneBone6Angle", 0.005),
    ("JumpAlong20Stiff30Immobile40Spring30Endpoint10", 0.005),
    ("JumpAlong20Stiff30Immobile40Spring30Endpoint10Angle", 0.005),
    ("JumpAlong20Stiff30Immobile40Spring30Endpoint2", 0.01),
    ("JumpAlong20Stiff30Immobile40Spring30Endpoint20", 0.005),
    ("JumpAlong20Stiff30Immobile40Spring30Endpoint20Angle", 0.005),
    ("JumpAlong20Stiff30Immobile40Spring30Endpoint2Angle", 0.005),
    ("JumpAlong20Stiff30Immobile40Spring30Endpoint4", 0.025),
    ("JumpAlong20Stiff30Immobile40Spring30Endpoint4Angle", 0.005),
    ("JumpAlong20Stiff30Immobile40Spring30Endpoint6", 0.01),
    ("JumpAlong20Stiff30Immobile40Spring30Endpoint6Angle", 0.01),
    ("JumpAlong20Stiff30Immobile40Spring30OneBone10", 0.015),
    ("JumpAlong20Stiff30Immobile40Spring30OneBone10Angle", 0.015),
    ("JumpAlong20Stiff30Immobile40Spring30OneBone2", 0.01),
    ("JumpAlong20Stiff30Immobile40Spring30OneBone20", 0.005),
    ("JumpAlong20Stiff30Immobile40Spring30OneBone20Angle", 0.005),
    ("JumpAlong20Stiff30Immobile40Spring30OneBone2Angle", 0.01),
    ("JumpAlong20Stiff30Immobile40Spring30OneBone4", 0.01),
    ("JumpAlong20Stiff30Immobile40Spring30OneBone4Angle", 0.005),
    ("JumpAlong20Stiff30Immobile40Spring30OneBone6", 0.02),
    ("JumpAlong20Stiff30Immobile40Spring30OneBone6Angle", 0.005),
    ("JumpAlong20Stiff30Immobile40Spring70Endpoint10", 0.005),
    ("JumpAlong20Stiff30Immobile40Spring70Endpoint10Angle", 0.005),
    ("JumpAlong20Stiff30Immobile40Spring70Endpoint2", 0.01),
    ("JumpAlong20Stiff30Immobile40Spring70Endpoint20", 0.005),
    ("JumpAlong20Stiff30Immobile40Spring70Endpoint20Angle", 0.005),
    ("JumpAlong20Stiff30Immobile40Spring70Endpoint2Angle", 0.01),
    ("JumpAlong20Stiff30Immobile40Spring70Endpoint4", 0.025),
    ("JumpAlong20Stiff30Immobile40Spring70Endpoint4Angle", 0.005),
    ("JumpAlong20Stiff30Immobile40Spring70Endpoint6", 0.01),
    ("JumpAlong20Stiff30Immobile40Spring70Endpoint6Angle", 0.01),
    ("JumpAlong20Stiff30Immobile40Spring70OneBone10", 0.015),
    ("JumpAlong20Stiff30Immobile40Spring70OneBone10Angle", 0.015),
    ("JumpAlong20Stiff30Immobile40Spring70OneBone2", 0.02),
    ("JumpAlong20Stiff30Immobile40Spring70OneBone20", 0.005),
    ("JumpAlong20Stiff30Immobile40Spring70OneBone20Angle", 0.005),
    ("JumpAlong20Stiff30Immobile40Spring70OneBone2Angle", 0.015),
    ("JumpAlong20Stiff30Immobile40Spring70OneBone4", 0.015),
    ("JumpAlong20Stiff30Immobile40Spring70OneBone4Angle", 0.01),
    ("JumpAlong20Stiff30Immobile40Spring70OneBone6", 0.025),
    ("JumpAlong20Stiff30Immobile40Spring70OneBone6Angle", 0.01),
    ("JumpAlong8Stiff10Immobile10Spring30Endpoint10", 0.005),
    ("JumpAlong8Stiff10Immobile10Spring30Endpoint10Angle", 0.005),
    ("JumpAlong8Stiff10Immobile10Spring30Endpoint2", 0.01),
    ("JumpAlong8Stiff10Immobile10Spring30Endpoint20", 0.005),
    ("JumpAlong8Stiff10Immobile10Spring30Endpoint20Angle", 0.005),
    ("JumpAlong8Stiff10Immobile10Spring30Endpoint2Angle", 0.005),
    ("JumpAlong8Stiff10Immobile10Spring30Endpoint4", 0.01),
    ("JumpAlong8Stiff10Immobile10Spring30Endpoint4Angle", 0.005),
    ("JumpAlong8Stiff10Immobile10Spring30Endpoint6", 0.005),
    ("JumpAlong8Stiff10Immobile10Spring30Endpoint6Angle", 0.005),
    ("JumpAlong8Stiff10Immobile10Spring30OneBone10", 0.005),
    ("JumpAlong8Stiff10Immobile10Spring30OneBone10Angle", 0.005),
    ("JumpAlong8Stiff10Immobile10Spring30OneBone2", 0.01),
    ("JumpAlong8Stiff10Immobile10Spring30OneBone20", 0.005),
    ("JumpAlong8Stiff10Immobile10Spring30OneBone20Angle", 0.005),
    ("JumpAlong8Stiff10Immobile10Spring30OneBone2Angle", 0.01),
    ("JumpAlong8Stiff10Immobile10Spring30OneBone4", 0.01),
    ("JumpAlong8Stiff10Immobile10Spring30OneBone4Angle", 0.01),
    ("JumpAlong8Stiff10Immobile10Spring30OneBone6", 0.01),
    ("JumpAlong8Stiff10Immobile10Spring30OneBone6Angle", 0.005),
    ("JumpAlong8Stiff10Immobile10Spring70Endpoint10", 0.005),
    ("JumpAlong8Stiff10Immobile10Spring70Endpoint10Angle", 0.005),
    ("JumpAlong8Stiff10Immobile10Spring70Endpoint2", 0.015),
    ("JumpAlong8Stiff10Immobile10Spring70Endpoint20", 0.005),
    ("JumpAlong8Stiff10Immobile10Spring70Endpoint20Angle", 0.005),
    ("JumpAlong8Stiff10Immobile10Spring70Endpoint2Angle", 0.01),
    ("JumpAlong8Stiff10Immobile10Spring70Endpoint4", 0.01),
    ("JumpAlong8Stiff10Immobile10Spring70Endpoint4Angle", 0.005),
    ("JumpAlong8Stiff10Immobile10Spring70Endpoint6", 0.005),
    ("JumpAlong8Stiff10Immobile10Spring70Endpoint6Angle", 0.005),
    ("JumpAlong8Stiff10Immobile10Spring70OneBone10", 0.005),
    ("JumpAlong8Stiff10Immobile10Spring70OneBone10Angle", 0.005),
    ("JumpAlong8Stiff10Immobile10Spring70OneBone2", 0.015),
    ("JumpAlong8Stiff10Immobile10Spring70OneBone20", 0.005),
    ("JumpAlong8Stiff10Immobile10Spring70OneBone20Angle", 0.005),
    ("JumpAlong8Stiff10Immobile10Spring70OneBone2Angle", 0.01),
    ("JumpAlong8Stiff10Immobile10Spring70OneBone4", 0.015),
    ("JumpAlong8Stiff10Immobile10Spring70OneBone4Angle", 0.005),
    ("JumpAlong8Stiff10Immobile10Spring70OneBone6", 0.01),
    ("JumpAlong8Stiff10Immobile10Spring70OneBone6Angle", 0.005),
    ("JumpAlong8Stiff10Immobile40Spring30Endpoint10", 0.005),
    ("JumpAlong8Stiff10Immobile40Spring30Endpoint10Angle", 0.005),
    ("JumpAlong8Stiff10Immobile40Spring30Endpoint2", 0.015),
    ("JumpAlong8Stiff10Immobile40Spring30Endpoint20", 0.005),
    ("JumpAlong8Stiff10Immobile40Spring30Endpoint20Angle", 0.005),
    ("JumpAlong8Stiff10Immobile40Spring30Endpoint2Angle", 0.005),
    ("JumpAlong8Stiff10Immobile40Spring30Endpoint4", 0.01),
    ("JumpAlong8Stiff10Immobile40Spring30Endpoint4Angle", 0.01),
    ("JumpAlong8Stiff10Immobile40Spring30Endpoint6", 0.005),
    ("JumpAlong8Stiff10Immobile40Spring30Endpoint6Angle", 0.005),
    ("JumpAlong8Stiff10Immobile40Spring30OneBone10", 0.005),
    ("JumpAlong8Stiff10Immobile40Spring30OneBone10Angle", 0.005),
    ("JumpAlong8Stiff10Immobile40Spring30OneBone2", 0.01),
    ("JumpAlong8Stiff10Immobile40Spring30OneBone20", 0.005),
    ("JumpAlong8Stiff10Immobile40Spring30OneBone20Angle", 0.005),
    ("JumpAlong8Stiff10Immobile40Spring30OneBone2Angle", 0.01),
    ("JumpAlong8Stiff10Immobile40Spring30OneBone4", 0.015),
    ("JumpAlong8Stiff10Immobile40Spring30OneBone4Angle", 0.005),
    ("JumpAlong8Stiff10Immobile40Spring30OneBone6", 0.01),
    ("JumpAlong8Stiff10Immobile40Spring30OneBone6Angle", 0.01),
    ("JumpAlong8Stiff10Immobile40Spring70Endpoint10", 0.005),
    ("JumpAlong8Stiff10Immobile40Spring70Endpoint10Angle", 0.005),
    ("JumpAlong8Stiff10Immobile40Spring70Endpoint2", 0.015),
    ("JumpAlong8Stiff10Immobile40Spring70Endpoint20", 0.005),
    ("JumpAlong8Stiff10Immobile40Spring70Endpoint20Angle", 0.005),
    ("JumpAlong8Stiff10Immobile40Spring70Endpoint2Angle", 0.01),
    ("JumpAlong8Stiff10Immobile40Spring70Endpoint4", 0.01),
    ("JumpAlong8Stiff10Immobile40Spring70Endpoint4Angle", 0.005),
    ("JumpAlong8Stiff10Immobile40Spring70Endpoint6", 0.005),
    ("JumpAlong8Stiff10Immobile40Spring70Endpoint6Angle", 0.005),
    ("JumpAlong8Stiff10Immobile40Spring70OneBone10", 0.005),
    ("JumpAlong8Stiff10Immobile40Spring70OneBone10Angle", 0.005),
    ("JumpAlong8Stiff10Immobile40Spring70OneBone2", 0.015),
    ("JumpAlong8Stiff10Immobile40Spring70OneBone20", 0.005),
    ("JumpAlong8Stiff10Immobile40Spring70OneBone20Angle", 0.005),
    ("JumpAlong8Stiff10Immobile40Spring70OneBone2Angle", 0.01),
    ("JumpAlong8Stiff10Immobile40Spring70OneBone4", 0.02),
    ("JumpAlong8Stiff10Immobile40Spring70OneBone4Angle", 0.005),
    ("JumpAlong8Stiff10Immobile40Spring70OneBone6", 0.01),
    ("JumpAlong8Stiff10Immobile40Spring70OneBone6Angle", 0.01),
    ("JumpAlong8Stiff30Immobile10Spring30Endpoint10", 0.005),
    ("JumpAlong8Stiff30Immobile10Spring30Endpoint10Angle", 0.005),
    ("JumpAlong8Stiff30Immobile10Spring30Endpoint2", 0.01),
    ("JumpAlong8Stiff30Immobile10Spring30Endpoint20", 0.005),
    ("JumpAlong8Stiff30Immobile10Spring30Endpoint20Angle", 0.005),
    ("JumpAlong8Stiff30Immobile10Spring30Endpoint2Angle", 0.005),
    ("JumpAlong8Stiff30Immobile10Spring30Endpoint4", 0.01),
    ("JumpAlong8Stiff30Immobile10Spring30Endpoint4Angle", 0.005),
    ("JumpAlong8Stiff30Immobile10Spring30Endpoint6", 0.005),
    ("JumpAlong8Stiff30Immobile10Spring30Endpoint6Angle", 0.005),
    ("JumpAlong8Stiff30Immobile10Spring30OneBone10", 0.005),
    ("JumpAlong8Stiff30Immobile10Spring30OneBone10Angle", 0.005),
    ("JumpAlong8Stiff30Immobile10Spring30OneBone2", 0.01),
    ("JumpAlong8Stiff30Immobile10Spring30OneBone20", 0.005),
    ("JumpAlong8Stiff30Immobile10Spring30OneBone20Angle", 0.005),
    ("JumpAlong8Stiff30Immobile10Spring30OneBone2Angle", 0.005),
    ("JumpAlong8Stiff30Immobile10Spring30OneBone4", 0.01),
    ("JumpAlong8Stiff30Immobile10Spring30OneBone4Angle", 0.005),
    ("JumpAlong8Stiff30Immobile10Spring30OneBone6", 0.005),
    ("JumpAlong8Stiff30Immobile10Spring30OneBone6Angle", 0.005),
    ("JumpAlong8Stiff30Immobile10Spring70Endpoint10", 0.005),
    ("JumpAlong8Stiff30Immobile10Spring70Endpoint10Angle", 0.005),
    ("JumpAlong8Stiff30Immobile10Spring70Endpoint2", 0.015),
    ("JumpAlong8Stiff30Immobile10Spring70Endpoint20", 0.005),
    ("JumpAlong8Stiff30Immobile10Spring70Endpoint20Angle", 0.005),
    ("JumpAlong8Stiff30Immobile10Spring70Endpoint2Angle", 0.005),
    ("JumpAlong8Stiff30Immobile10Spring70Endpoint4", 0.01),
    ("JumpAlong8Stiff30Immobile10Spring70Endpoint4Angle", 0.005),
    ("JumpAlong8Stiff30Immobile10Spring70Endpoint6", 0.005),
    ("JumpAlong8Stiff30Immobile10Spring70Endpoint6Angle", 0.005),
    ("JumpAlong8Stiff30Immobile10Spring70OneBone10", 0.005),
    ("JumpAlong8Stiff30Immobile10Spring70OneBone10Angle", 0.005),
    ("JumpAlong8Stiff30Immobile10Spring70OneBone2", 0.01),
    ("JumpAlong8Stiff30Immobile10Spring70OneBone20", 0.005),
    ("JumpAlong8Stiff30Immobile10Spring70OneBone20Angle", 0.005),
    ("JumpAlong8Stiff30Immobile10Spring70OneBone2Angle", 0.01),
    ("JumpAlong8Stiff30Immobile10Spring70OneBone4", 0.015),
    ("JumpAlong8Stiff30Immobile10Spring70OneBone4Angle", 0.005),
    ("JumpAlong8Stiff30Immobile10Spring70OneBone6", 0.005),
    ("JumpAlong8Stiff30Immobile10Spring70OneBone6Angle", 0.005),
    ("JumpAlong8Stiff30Immobile40Spring30Endpoint10", 0.005),
    ("JumpAlong8Stiff30Immobile40Spring30Endpoint10Angle", 0.005),
    ("JumpAlong8Stiff30Immobile40Spring30Endpoint2", 0.01),
    ("JumpAlong8Stiff30Immobile40Spring30Endpoint20", 0.005),
    ("JumpAlong8Stiff30Immobile40Spring30Endpoint20Angle", 0.005),
    ("JumpAlong8Stiff30Immobile40Spring30Endpoint2Angle", 0.005),
    ("JumpAlong8Stiff30Immobile40Spring30Endpoint4", 0.005),
    ("JumpAlong8Stiff30Immobile40Spring30Endpoint4Angle", 0.005),
    ("JumpAlong8Stiff30Immobile40Spring30Endpoint6", 0.005),
    ("JumpAlong8Stiff30Immobile40Spring30Endpoint6Angle", 0.005),
    ("JumpAlong8Stiff30Immobile40Spring30OneBone10", 0.005),
    ("JumpAlong8Stiff30Immobile40Spring30OneBone10Angle", 0.005),
    ("JumpAlong8Stiff30Immobile40Spring30OneBone2", 0.015),
    ("JumpAlong8Stiff30Immobile40Spring30OneBone20", 0.005),
    ("JumpAlong8Stiff30Immobile40Spring30OneBone20Angle", 0.005),
    ("JumpAlong8Stiff30Immobile40Spring30OneBone2Angle", 0.005),
    ("JumpAlong8Stiff30Immobile40Spring30OneBone4", 0.015),
    ("JumpAlong8Stiff30Immobile40Spring30OneBone4Angle", 0.015),
    ("JumpAlong8Stiff30Immobile40Spring30OneBone6", 0.005),
    ("JumpAlong8Stiff30Immobile40Spring30OneBone6Angle", 0.005),
    ("JumpAlong8Stiff30Immobile40Spring70Endpoint10", 0.005),
    ("JumpAlong8Stiff30Immobile40Spring70Endpoint10Angle", 0.005),
    ("JumpAlong8Stiff30Immobile40Spring70Endpoint2", 0.01),
    ("JumpAlong8Stiff30Immobile40Spring70Endpoint20", 0.005),
    ("JumpAlong8Stiff30Immobile40Spring70Endpoint20Angle", 0.005),
    ("JumpAlong8Stiff30Immobile40Spring70Endpoint2Angle", 0.005),
    ("JumpAlong8Stiff30Immobile40Spring70Endpoint4", 0.005),
    ("JumpAlong8Stiff30Immobile40Spring70Endpoint4Angle", 0.005),
    ("JumpAlong8Stiff30Immobile40Spring70Endpoint6", 0.005),
    ("JumpAlong8Stiff30Immobile40Spring70Endpoint6Angle", 0.005),
    ("JumpAlong8Stiff30Immobile40Spring70OneBone10", 0.005),
    ("JumpAlong8Stiff30Immobile40Spring70OneBone10Angle", 0.005),
    ("JumpAlong8Stiff30Immobile40Spring70OneBone2", 0.015),
    ("JumpAlong8Stiff30Immobile40Spring70OneBone20", 0.005),
    ("JumpAlong8Stiff30Immobile40Spring70OneBone20Angle", 0.005),
    ("JumpAlong8Stiff30Immobile40Spring70OneBone2Angle", 0.01),
    ("JumpAlong8Stiff30Immobile40Spring70OneBone4", 0.015),
    ("JumpAlong8Stiff30Immobile40Spring70OneBone4Angle", 0.015),
    ("JumpAlong8Stiff30Immobile40Spring70OneBone6", 0.005),
    ("JumpAlong8Stiff30Immobile40Spring70OneBone6Angle", 0.005),
];

#[test]
fn chains_meeting_one_jump() {
    let dir = path("fixtures/reference/probe");
    let replay = replay("fixtures/reference/probe", "fixtures/unity-probe.glb", 0..450);
    let trace = replay.run(60.0);
    let errors: Vec<(f32, String)> = CASE_ROWS.iter().flat_map(|row| jump_row(&dir, &trace, row, replay.first + 300)).collect();
    let chains = reference::text(&dir.join("chains.tsv"));
    let recorded: BTreeSet<&str> = chains
        .lines()
        .skip(1)
        .filter_map(|l| l.split('/').next())
        .filter(|r| r.starts_with("Jump"))
        .collect();
    assert_eq!(recorded, ["Jump", "JumpLate"].iter().chain(CASE_ROWS).copied().collect(), "the recording's jump rows");
    check_bounds(CASES.iter().map(|&(name, bound)| (name, bound, "")), errors);
}

/// Each chain of the rows that rest under a parent tilted 8° and 4° or 20° and 10° from vertical and never jump
/// (`Fixture.Resting`), and the largest tip RMS error over chain length any of its bones may show over the frames the
/// rows jumping on frame 300 are measured on (each measured, with a margin). A bound above `GAP` is a gap in the core, not a tolerance.
const RESTING: &[(&str, f32)] = &[
    ("Rest20x10FiveBones6Pull10Gravity50Falloff0", 0.005),
    ("Rest20x10FiveBones6Pull10Gravity50Falloff0Immobile40", 0.005),
    ("Rest20x10FiveBones6Pull10Gravity50Falloff0Stiff25", 0.005),
    ("Rest20x10FiveBones6Pull10Gravity50Falloff0Stiff25Immobile40", 0.005),
    ("Rest20x10FiveBones6Pull10Gravity50Falloff60", 0.005),
    ("Rest20x10FiveBones6Pull10Gravity50Falloff60Immobile40", 0.005),
    ("Rest20x10FiveBones6Pull10Gravity50Falloff60Stiff25", 0.005),
    ("Rest20x10FiveBones6Pull10Gravity50Falloff60Stiff25Immobile40", 0.005),
    ("Rest20x10FiveBones6Pull5Gravity50Falloff0", 0.005),
    ("Rest20x10FiveBones6Pull5Gravity50Falloff0Immobile40", 0.005),
    ("Rest20x10FiveBones6Pull5Gravity50Falloff0Stiff25", 0.01),
    ("Rest20x10FiveBones6Pull5Gravity50Falloff0Stiff25Immobile40", 0.01),
    ("Rest20x10FiveBones6Pull5Gravity50Falloff60", 0.005),
    ("Rest20x10FiveBones6Pull5Gravity50Falloff60Immobile40", 0.005),
    ("Rest20x10FiveBones6Pull5Gravity50Falloff60Stiff25", 0.005),
    ("Rest20x10FiveBones6Pull5Gravity50Falloff60Stiff25Immobile40", 0.005),
    ("Rest20x10OneBone6Pull10Gravity50Falloff0", 0.005),
    ("Rest20x10OneBone6Pull10Gravity50Falloff0Immobile40", 0.005),
    ("Rest20x10OneBone6Pull10Gravity50Falloff0Stiff25", 0.005),
    ("Rest20x10OneBone6Pull10Gravity50Falloff0Stiff25Immobile40", 0.005),
    ("Rest20x10OneBone6Pull10Gravity50Falloff60", 0.005),
    ("Rest20x10OneBone6Pull10Gravity50Falloff60Immobile40", 0.005),
    ("Rest20x10OneBone6Pull10Gravity50Falloff60Stiff25", 0.005),
    ("Rest20x10OneBone6Pull10Gravity50Falloff60Stiff25Immobile40", 0.005),
    ("Rest20x10OneBone6Pull5Gravity50Falloff0", 0.005),
    ("Rest20x10OneBone6Pull5Gravity50Falloff0Immobile40", 0.005),
    ("Rest20x10OneBone6Pull5Gravity50Falloff0Stiff25", 0.005),
    ("Rest20x10OneBone6Pull5Gravity50Falloff0Stiff25Immobile40", 0.005),
    ("Rest20x10OneBone6Pull5Gravity50Falloff60", 0.005),
    ("Rest20x10OneBone6Pull5Gravity50Falloff60Immobile40", 0.005),
    ("Rest20x10OneBone6Pull5Gravity50Falloff60Stiff25", 0.005),
    ("Rest20x10OneBone6Pull5Gravity50Falloff60Stiff25Immobile40", 0.005),
    ("Rest8x4FiveBones6Pull10Gravity50Falloff0", 0.005),
    ("Rest8x4FiveBones6Pull10Gravity50Falloff0Immobile40", 0.005),
    ("Rest8x4FiveBones6Pull10Gravity50Falloff0Stiff25", 0.01),
    ("Rest8x4FiveBones6Pull10Gravity50Falloff0Stiff25Immobile40", 0.01),
    ("Rest8x4FiveBones6Pull10Gravity50Falloff60", 0.005),
    ("Rest8x4FiveBones6Pull10Gravity50Falloff60Immobile40", 0.005),
    ("Rest8x4FiveBones6Pull10Gravity50Falloff60Stiff25", 0.005),
    ("Rest8x4FiveBones6Pull10Gravity50Falloff60Stiff25Immobile40", 0.005),
    ("Rest8x4FiveBones6Pull5Gravity50Falloff0", 0.005),
    ("Rest8x4FiveBones6Pull5Gravity50Falloff0Immobile40", 0.005),
    ("Rest8x4FiveBones6Pull5Gravity50Falloff0Stiff25", 0.005),
    ("Rest8x4FiveBones6Pull5Gravity50Falloff0Stiff25Immobile40", 0.005),
    ("Rest8x4FiveBones6Pull5Gravity50Falloff60", 0.005),
    ("Rest8x4FiveBones6Pull5Gravity50Falloff60Immobile40", 0.005),
    ("Rest8x4FiveBones6Pull5Gravity50Falloff60Stiff25", 0.005),
    ("Rest8x4FiveBones6Pull5Gravity50Falloff60Stiff25Immobile40", 0.01),
    ("Rest8x4OneBone6Pull10Gravity50Falloff0", 0.005),
    ("Rest8x4OneBone6Pull10Gravity50Falloff0Immobile40", 0.005),
    ("Rest8x4OneBone6Pull10Gravity50Falloff0Stiff25", 0.005),
    ("Rest8x4OneBone6Pull10Gravity50Falloff0Stiff25Immobile40", 0.005),
    ("Rest8x4OneBone6Pull10Gravity50Falloff60", 0.005),
    ("Rest8x4OneBone6Pull10Gravity50Falloff60Immobile40", 0.005),
    ("Rest8x4OneBone6Pull10Gravity50Falloff60Stiff25", 0.005),
    ("Rest8x4OneBone6Pull10Gravity50Falloff60Stiff25Immobile40", 0.005),
    ("Rest8x4OneBone6Pull5Gravity50Falloff0", 0.005),
    ("Rest8x4OneBone6Pull5Gravity50Falloff0Immobile40", 0.005),
    ("Rest8x4OneBone6Pull5Gravity50Falloff0Stiff25", 0.005),
    ("Rest8x4OneBone6Pull5Gravity50Falloff0Stiff25Immobile40", 0.005),
    ("Rest8x4OneBone6Pull5Gravity50Falloff60", 0.005),
    ("Rest8x4OneBone6Pull5Gravity50Falloff60Immobile40", 0.005),
    ("Rest8x4OneBone6Pull5Gravity50Falloff60Stiff25", 0.005),
    ("Rest8x4OneBone6Pull5Gravity50Falloff60Stiff25Immobile40", 0.01),
];

#[test]
fn chains_resting_on_a_tilted_parent() {
    let dir = path("fixtures/reference/probe");
    let replay = replay("fixtures/reference/probe", "fixtures/unity-probe.glb", 0..450);
    let trace = replay.run(60.0);
    let errors = ["Rest8x4", "Rest20x10"].into_iter().flat_map(|row| jump_row(&dir, &trace, row, replay.first + 300));
    check_bounds(RESTING.iter().map(|&(name, bound)| (name, bound, "")), errors);
}

/// At spring 1 without stiffness or pull, nothing takes from a bone's velocity.
#[test]
fn undamped_advanced_chains_stay_finite() {
    let mut avatar = avatar_core::read(&std::fs::read(path("fixtures/unity-synthetic.glb")).unwrap()).unwrap();
    for pb in &mut avatar.model.physbones {
        pb.version = avatar_core::model::PhysBoneVersion::V1_1;
        pb.integration_type = avatar_core::model::IntegrationType::Advanced;
        for (field, value) in [(&mut pb.stiffness, 0.0), (&mut pb.pull, 0.0), (&mut pb.spring, 1.0), (&mut pb.max_stretch, 0.5), (&mut pb.stretch_motion, 1.0)] {
            field.value = value;
        }
    }
    let trace = Replay::load(&path("fixtures/reference/fixture"), avatar, 0..60).run(60.0);
    assert!(trace.all_tips().all(|tips| tips.iter().all(|(_, at)| at.is_finite())));
}

#[test]
fn fixture_median_and_multi_child_types() {
    let dir = path("fixtures/reference/fixture");
    let replay = replay("fixtures/reference/fixture", "fixtures/unity-synthetic.glb", 0..usize::MAX);
    let errors = errors(&dir, &replay.run(60.0), reference::window(&dir));
    for (e, tip) in &errors {
        eprintln!("{e:.4} {tip}");
    }
    assert_eq!(errors.len(), 13);
    let median = median(&errors);
    assert!(median <= 0.05, "median {median}");
    assert!(errors.iter().all(|(e, _)| e.is_finite()));
    let worst = |chain: &str| {
        let chain: Vec<f32> = errors.iter().filter(|(_, t)| t.starts_with(chain)).map(|(e, _)| *e).collect();
        assert!(!chain.is_empty(), "no tips of {chain:?}");
        chain.into_iter().fold(0.0f32, f32::max)
    };
    assert!(worst("Armature/Hips/Spine/Chest/Neck/Head/Hair|") <= 0.035, "first child drives the root");
    assert!(worst("Armature/Hips/Skirt|") <= 0.03, "the children's average drives the root");
    assert!(worst("Armature/Hips/Spine/Chest/Neck/Head/Antenna|") <= 0.12, "a root with several children stays");
    assert!(worst("Armature/Hips/Tail.0|") <= FIXTURE_TAIL, "the tail whose root starts inside the hip sphere");
}

#[test]
fn grabs_poses_and_their_filters() {
    let dir = path("fixtures/reference/fixture-grabs");
    let (grab, ear, end) = (reference::step(&dir, "grab Tail"), reference::step(&dir, "grab EarL"), reference::step(&dir, "final"));
    let replay = replay("fixtures/reference/fixture-grabs", "fixtures/unity-synthetic.glb", grab - 103..end);
    assert!(replay.grabs.values().any(|g| g.event == "miss"), "the antenna, which allows no grabbing, refuses its grab");
    let trace = replay.run(60.0);
    let recorded = parameters(&dir);
    for name in ["Tail_IsGrabbed", "Tail_IsPosed", "EarL_IsGrabbed"] {
        for (f, ours) in trace.frames.iter().zip(&trace.parameters) {
            let f = f.round() as usize;
            assert_eq!(ours[name], reference::at(&recorded[name], f), "{name} at frame {f}");
        }
    }
    let tips = |id: &str, frames: std::ops::Range<usize>| -> Vec<glam::Vec3> {
        frames.map(|f| trace.tips(f - replay.first)[id]).collect()
    };
    let recorded_tips = |id: &str, frames: std::ops::Range<usize>| -> Vec<glam::Vec3> {
        let text = reference::text(&dir.join("tips.tsv"));
        let rows: BTreeMap<usize, glam::Vec3> = text
            .lines()
            .map(|l| l.split('\t').collect::<Vec<_>>())
            .filter(|r| r[1] == id)
            .map(|r| (r[0].parse().unwrap(), glam::Vec3::new(r[2].parse().unwrap(), r[3].parse().unwrap(), r[4].parse().unwrap())))
            .collect();
        frames.map(|f| rows[&f]).collect()
    };
    let held = "Armature/Hips/Spine/Chest/Neck/Head/EarL.0|Armature/Hips/Spine/Chest/Neck/Head/EarL.0/EarL.1/EarL.2/EarL.3";
    let (ours, theirs) = (tips(held, ear..end), recorded_tips(held, ear..end));
    let rms = (ours.iter().zip(&theirs).map(|(a, b)| a.distance_squared(*b)).sum::<f32>() / ours.len() as f32).sqrt();
    assert!(rms / 0.1746 <= 0.2, "held ear tip RMS error {rms} m");
    let tail = "Armature/Hips/Tail.0|Armature/Hips/Tail.0/Tail.1/Tail.2/Tail.3/Tail.4";
    let moved = |p: Vec<glam::Vec3>| p[p.len() - 1] - p[0];
    let (ours, theirs) = (moved(tips(tail, grab..grab + 47)), moved(recorded_tips(tail, grab..grab + 47)));
    assert!(ours.distance(theirs) <= 0.03, "the held tail moved {ours}, the reference's {theirs}");
}

#[test]
fn angle_stretch_and_squish_parameters() {
    let dir = path("fixtures/reference/fixture");
    let replay = replay("fixtures/reference/fixture", "fixtures/unity-synthetic.glb", 0..usize::MAX);
    let trace = replay.run(60.0);
    let recorded = parameters(&dir);
    let window = reference::window(&dir);
    for (name, bound) in [("EarL_Angle", 0.02), ("Tail_Angle", 0.1), ("EarL_Stretch", 0.06), ("EarL_Squish", 0.02), ("Tail_Stretch", 0.0)] {
        let diffs: Vec<f32> = trace
            .frames
            .iter()
            .zip(&trace.parameters)
            .filter(|(f, _)| window.contains(&(f.round() as usize)))
            .map(|(f, p)| (p[name] - reference::at(&recorded[name], f.round() as usize)).abs())
            .collect();
        let mean = diffs.iter().sum::<f32>() / diffs.len() as f32;
        eprintln!("{name} mean |difference| {mean:.4}");
        assert!(mean <= bound, "{name}: mean difference {mean} over {bound}");
    }
}

/// A case-row chain with no pull or at spring 0.9, or a jump-row chain at spring 1, keeps the difference the jump's place
/// between steps makes, so its runs at other host rates part from the 60 Hz run by up to this share of its length
/// (measured, with a margin).
const UNDAMPED_RATES: f32 = 0.265;

/// A case-row chain that varies stiffness, immobile, stretch or gravity, or stiffness and immobile together, parts from
/// the 60 Hz run by up to this share of its length, its 2 cm bones the most, and so does a turn-row chain, its 2 cm
/// bones under stiffness and immobile by 1.2% at 72 Hz (measured, with a margin).
const FIELD_RATES: f32 = 0.03;

/// A radius curve chain whose tip leans on an inside-bounds wall beside its root, swung by the probe's motion, parts from
/// the 60 Hz run by up to this share of its length, the five-bone chain at 72 Hz the most (measured, with a margin).
const WALL_RATES: f32 = 0.06;

/// A version 1.0 simplified chain swung over a capsule turns over it in one step, so at a host rate whose frame lands
/// beside that step it parts from the 60 Hz run on that frame alone, the falling radius curve chain at 72 Hz by 13% of
/// its length there and 1.3% (RMS) over the motion (measured, with a margin).
const TURN_OVER_RATES: f32 = 0.02;

/// The bent chain under full falloff with no limit that curls toward the side, whose short bones swing with nothing to
/// stop them, parts from its 60 Hz run by 2.3% of chain length (RMS) at 72 Hz (measured, with a margin).
const FREE_FALLOFF_RATES: f32 = 0.025;

/// The one-bone chain at spring 0.98 under a parent that jumps after settling comes near enough its rest to be put on it
/// (`AT_REST` in the core) at different swings at different rates, and parts from the 60 Hz run by up to 1.3% of its
/// length, at 72 Hz (measured, with a margin).
const LATE_REST_RATES: f32 = 0.015;

fn rate_bound(tip: &str, bound: f32) -> f32 {
    let row = tip.split('/').next().unwrap();
    let case = CASE_ROWS.contains(&row);
    match row {
        "Jump" | "JumpLate" if chain(tip).contains("Spring100") => UNDAMPED_RATES,
        "JumpLate" if chain(tip) == "JumpLateOneBoneSpring98" => LATE_REST_RATES,
        _ if chain(tip).starts_with("Swung10Simplified") && chain(tip).ends_with("Capsule") => TURN_OVER_RATES,
        "RadiusCurve" | "RadiusCurve10" if ["InsideRisingThree", "InsideRisingFive"].iter().any(|c| chain(tip) == format!("{row}{c}")) => WALL_RATES,
        _ if case && (row.contains("Pull0Spring") || row.ends_with("Spring90")) => UNDAMPED_RATES,
        _ if case && ["Stiff", "Immobile", "Stretch", "Gravity"].iter().any(|f| row.contains(f)) => FIELD_RATES,
        _ if row.starts_with("Turn") => FIELD_RATES,
        "Bent" if chain(tip) == "BentHairNoLimitCurlSide" => FREE_FALLOFF_RATES,
        _ => bound,
    }
}

/// Runs at 72, 90 and 120 Hz agree with the 60 Hz run, at the times both hold a frame, within 1% of chain length over
/// the motion, or the bound `rate_bound` names for a chain; over the hand probe's sweeps, whose hands move at constant
/// speeds so steps between host frames meet them exactly where they are, within 0.1%.
#[test]
fn host_rates_agree() {
    for (recording, model) in [
        ("fixtures/reference/fixture", "fixtures/unity-synthetic.glb"),
        ("fixtures/reference/probe", "fixtures/unity-probe.glb"),
        ("fixtures/reference/hands", "fixtures/unity-hands.glb"),
    ] {
        let dir = path(recording);
        let hands = recording.ends_with("hands");
        let window = if hands { reference::step(&dir, "self sweep")..reference::step(&dir, "final") } else { reference::window(&dir) };
        let bound = if hands { 0.001 } else { 0.01 };
        let replay = replay(recording, model, 0..window.end);
        // A jump-row chain whose bound records a gap in the core swings apart at another host rate, as the chains of the
        // push rows the core does not yet follow do.
        let jumping = |t: &str| {
            let (row, chain) = (t.split('/').next().unwrap(), chain(t));
            let gap = |bounds: &[(&str, f32)], name: &str| bounds.iter().any(|(n, b)| *b > GAP && *n == name);
            match row {
                "Jump" | "JumpLate" => chain.strip_prefix(row).is_some_and(|c| gap(JUMPS, c)),
                _ if FALLOFF_ROWS.iter().any(|(r, _)| *r == row) => gap(FALLOFFS, chain),
                _ if SETTLE_ROWS.contains(&row) => gap(SETTLES, chain),
                _ if PUSH_ROWS.iter().any(|(push, _)| *push == row) => !FOLLOWED_PUSH_ROWS.contains(&row),
                _ => CASE_ROWS.contains(&row) && gap(CASES, chain),
            }
        };
        let lengths: BTreeMap<String, f32> = reference::text(&dir.join("chains.tsv"))
            .lines()
            .skip(1)
            .map(|l| l.split_once('\t').unwrap())
            .filter(|(t, _)| !jumping(t))
            .map(|(t, l)| (t.to_string(), l.parse().unwrap()))
            .collect();
        let base = replay.run(60.0);
        let at60: BTreeMap<usize, reference::Tips> = base.frames.iter().zip(base.all_tips()).map(|(f, t)| (f.round() as usize, t)).collect();
        for rate in [72.0, 90.0, 120.0] {
            let run = replay.run(rate);
            let mut sums = BTreeMap::<&str, (f32, usize)>::new();
            for (f, tips) in run.frames.iter().zip(run.all_tips()) {
                if (f - f.round()).abs() > 1e-6 || !window.contains(&(f.round() as usize)) {
                    continue;
                }
                for (tip, p) in tips.iter() {
                    let Some(length) = lengths.get(tip) else { continue };
                    let d = p.distance(at60[&(f.round() as usize)][tip]) / length;
                    let s = sums.entry(tip).or_default();
                    s.0 += d * d;
                    s.1 += 1;
                }
            }
            assert_eq!(sums.len(), lengths.len(), "{recording} at {rate} Hz compared every tip");
            assert!(sums.values().all(|(s, _)| s.is_finite()));
            for limit in [bound, FIELD_RATES, UNDAMPED_RATES, WALL_RATES, TURN_OVER_RATES, FREE_FALLOFF_RATES, LATE_REST_RATES] {
                let worst = sums
                    .iter()
                    .filter(|(tip, _)| rate_bound(tip, bound) == limit)
                    .map(|(tip, (s, n))| ((s / *n as f32).sqrt(), *tip))
                    .fold((0.0f32, ""), |a, b| if b.0 > a.0 { b } else { a });
                if worst.1.is_empty() {
                    continue;
                }
                eprintln!("{recording} at {rate} Hz: largest RMS difference from 60 Hz {:.5} of chain length, bound {limit} ({})", worst.0, worst.1);
                assert!(worst.0 <= limit, "{recording} at {rate} Hz: {} differs from 60 Hz by {} of its length", worst.1, worst.0);
            }
        }
    }
}

/// The filters decide by who touches: a grab or pose refused to that toucher leaves the chain free.
#[test]
fn filters_decide_by_toucher() {
    let mut avatar = avatar_core::read(&std::fs::read(path("fixtures/unity-synthetic.glb")).unwrap()).unwrap();
    let tail = avatar.model.physbones.iter().position(|p| p.parameter.as_deref() == Some("Tail")).unwrap();
    avatar.model.physbones[tail].grabbing.allow_others = false;
    avatar.model.physbones[tail].posing.allow_self = false;
    let start = reference::step(&path("fixtures/reference/fixture-grabs"), "grab Tail") - 103;
    let replay = Replay::load(&path("fixtures/reference/fixture-grabs"), avatar, start..start + 10);
    let mut pb = avatar_core::physbones::PhysBones::new(&replay.avatar).unwrap();
    pb.advance(0.0, replay.frames().next().unwrap().clone());
    let node = pb.bones(tail).last().unwrap();
    let at = glam::Vec3::new(0.0, 0.6, -0.3);
    assert!(!pb.grab(tail, node, at, avatar_core::physbones::Toucher::Other));
    assert!(!pb.parameters(tail).is_grabbed);
    assert!(pb.grab(tail, node, at, avatar_core::physbones::Toucher::Wearer));
    assert!(pb.parameters(tail).is_grabbed);
    pb.release(tail, true, avatar_core::physbones::Toucher::Wearer);
    let p = pb.parameters(tail);
    assert!(!p.is_grabbed && !p.is_posed, "posing is not the wearer's");
}

#[test]
fn tracked_capsules_replace_only_their_side_until_tracking_stops() {
    use avatar_core::physbones::{PhysBones, Transform};
    use glam::Vec3;
    let avatar = avatar_core::read(&std::fs::read(path("fixtures/unity-synthetic.glb")).unwrap()).unwrap();
    let mut pb = PhysBones::new(&avatar).unwrap();
    let hands = |pb: &PhysBones| pb.hands(7, &Transform { translation: Vec3::Z, ..Transform::IDENTITY }, &[]);
    let original = hands(&pb);
    assert_eq!(original.len(), 2); // Left palm and index.
    pb.track_hand(true, &[(Vec3::X, Vec3::Z, 0.01)]);
    let both = hands(&pb);
    assert_eq!(both.len(), 3);
    assert_eq!(both[..2], original);
    let right = both[2];
    assert_eq!(right.player, 7);
    assert_eq!(right.radius, 0.01);
    let half = right.at.rotation * Vec3::Y * (right.height * 0.5 - right.radius);
    assert!((right.at.translation + half).distance(Vec3::Z) < 1e-6);
    assert!((right.at.translation - half).distance(Vec3::X) < 1e-6);
    pb.track_hand(false, &[(Vec3::Y, Vec3::Y, 0.02)]);
    let replaced = hands(&pb);
    assert_eq!(replaced.len(), 2);
    assert!(original.iter().all(|h| h.part != replaced[0].part));
    assert_ne!(replaced[0].part, right.part);
    assert_eq!(replaced[1], right);
    pb.track_hand(true, &[(Vec3::Z, Vec3::Z, 0.01), (Vec3::Y, Vec3::X, 0.02)]);
    let moved = hands(&pb);
    assert_eq!(moved.len(), 3);
    assert_eq!(moved[1].part, right.part);
    assert_eq!(moved[1].at.translation, Vec3::Z);
    assert_ne!(moved[2].part, right.part);
    pb.track_hand(false, &[]);
    pb.track_hand(true, &[]);
    assert_eq!(hands(&pb), original);
}

/// Hands push a chain only when its collision filter admits their owner, whatever the chain's own colliders: the
/// wearer's own hand collider, its node moved beside the tail's tip, and another player's beside it, the avatar moved
/// and turned in the world.
#[test]
fn hands_push_only_chains_their_filter_admits() {
    use avatar_core::model::Permission;
    use avatar_core::physbones::{HandCollider, PhysBones, Toucher, Transform};
    let dir = path("fixtures/reference/fixture-grabs");
    let start = reference::step(&dir, "grab Tail") - 103;
    let mut base = avatar_core::read(&std::fs::read(path("fixtures/unity-synthetic.glb")).unwrap()).unwrap();
    let tail = base.model.physbones.iter().position(|p| p.parameter.as_deref() == Some("Tail")).unwrap();
    base.model.physbones[tail].radius.value = 0.03;
    base.model.physbones[tail].radius.curve = None;
    let hand = base.model.descriptor.colliders.hand_left.bone.unwrap().0 as usize;
    let run = |collision: Permission, toucher: Option<Toucher>| -> Vec<Vec<Transform>> {
        let mut avatar = base.clone();
        avatar.model.physbones[tail].collision = collision;
        let replay = Replay::load(&dir, avatar, start..start + 40);
        let placed = Transform { translation: glam::Vec3::new(1.0, 0.0, 2.0), rotation: glam::Quat::from_rotation_y(1.2), scale: glam::Vec3::ONE };
        let frames: Vec<_> = replay
            .frames()
            .map(|mut frame| {
                frame.root = placed.mul(&frame.root);
                frame
            })
            .collect();
        let mut pb = PhysBones::new(&replay.avatar).unwrap();
        let first = &frames[0];
        let tip = pb.bones(tail).last().unwrap();
        let rigid = Transform { scale: glam::Vec3::ONE, ..first.root };
        let beside = rigid.mul(&first.nodes[tip]).translation + glam::Vec3::new(0.02, 0.0, 0.0);
        let own = pb.hands(0, &first.root, &first.nodes)[0];
        let shift = rigid.rotation.inverse() * (beside - own.at.point(own.position));
        pb.advance(0.0, first.clone());
        let mut poses = vec![];
        for frame in &frames[1..] {
            let mut frame = frame.clone();
            match toucher {
                Some(Toucher::Wearer) => frame.nodes[hand].translation += shift,
                Some(Toucher::Other) => frame.hands = vec![HandCollider {
                    player: 1,
                    part: 0,
                    at: Transform { translation: beside, ..Transform::IDENTITY },
                    radius: 0.05,
                    height: 0.2,
                    position: glam::Vec3::ZERO,
                    rotation: glam::Quat::IDENTITY,
                }],
                None => {}
            }
            pb.advance(1.0 / 60.0, frame);
            poses.push(pb.local(tail));
        }
        poses
    };
    let moved = |a: &[Vec<Transform>], b: &[Vec<Transform>]| {
        a.iter().flatten().zip(b.iter().flatten()).map(|(x, y)| x.rotation.angle_between(y.rotation)).fold(0.0f32, f32::max)
    };
    for (allow_self, allow_others) in [(false, false), (true, false), (false, true), (true, true)] {
        let collision = Permission { allow_self, allow_others };
        let free = run(collision, None);
        for (owner, allowed) in [(Toucher::Wearer, allow_self), (Toucher::Other, allow_others)] {
            let touched = run(collision, Some(owner));
            let turn = moved(&free, &touched);
            eprintln!("self {allow_self} others {allow_others}, {owner:?}'s hand: largest turn {:.2} degrees", turn.to_degrees());
            if allowed {
                assert!(turn.to_degrees() > 1.0, "a {owner:?} hand the filter admits pushed the tail {} degrees", turn.to_degrees());
            } else {
                assert!(free == touched, "a {owner:?} hand the filter refuses moved the tail");
            }
        }
    }
}

/// The recordings' stand-ins for the wearer's hand and finger colliders sit where the core puts them: the probe's
/// custom hands and fingers, and the fixture's custom hand and index finger (the fixture's automatic fingers have no
/// finger bones to stand on).
#[test]
fn wearer_hand_stand_ins_sit_where_the_core_puts_hands() {
    for (dir, model, count) in [("fixtures/reference/hands", "fixtures/unity-hands.glb", 7), ("fixtures/reference/fixture-animator", "fixtures/unity-synthetic.glb", 2)] {
        let avatar = avatar_core::read(&std::fs::read(path(model)).unwrap()).unwrap();
        let (stood, off) = reference::wearer_hand_mismatches(&path(dir), &avatar);
        assert!(off.is_empty(), "{dir}: {off:#?}");
        assert_eq!(stood, count, "{dir}");
    }
}

/// The hand collider probe: the wearer's hand, another player's and both sweep through one chain per collision filter
/// setting. Over every frame each tip's RMS error is within 5% of its chain's length of the recording, M5's bar, and
/// no frame's error passes 7% (measured: 6.6%, on three-frame runs where a chain swings back over the hand); each
/// sweep moves exactly the chains whose filter admits its hands, in the recording and in the core.
#[test]
fn hands_push_each_chain_their_filter_admits() {
    let dir = path("fixtures/reference/hands");
    let replay = replay("fixtures/reference/hands", "fixtures/unity-hands.glb", 0..usize::MAX);
    assert_eq!(replay.hands.len(), 1, "the other player's hand");
    let trace = replay.run(60.0);
    let lengths: BTreeMap<String, f32> = reference::rows(&dir.join("chains.tsv"))[1..].iter().map(|r| (r[0].clone(), r[1].parse().unwrap())).collect();
    let mut recorded = BTreeMap::<String, BTreeMap<usize, glam::Vec3>>::new();
    for r in reference::rows(&dir.join("tips.tsv")) {
        recorded.entry(r[1].clone()).or_default().insert(r[0].parse().unwrap(), glam::Vec3::new(r[2].parse().unwrap(), r[3].parse().unwrap(), r[4].parse().unwrap()));
    }
    let ours: BTreeMap<usize, reference::Tips> = trace.frames.iter().zip(trace.all_tips()).map(|(f, t)| (f.round() as usize, t)).collect();
    let mut failed = vec![];
    for (tip, length) in lengths.iter().filter(|(t, _)| t.starts_with("HandRow/")) {
        let errors: Vec<(f32, usize)> = recorded[tip].iter().map(|(f, p)| (ours[f][tip].distance(*p) / length, *f)).collect();
        assert_eq!(errors.len(), ours.len(), "{tip}: every frame compared");
        let rms = (errors.iter().map(|(e, _)| e * e).sum::<f32>() / errors.len() as f32).sqrt();
        let (worst, at) = errors.iter().copied().fold((0.0f32, 0), |a, b| if b.0 > a.0 { b } else { a });
        eprintln!("{tip:<60} RMS {rms:.4}, worst {worst:.4} at frame {at}, of its length");
        if rms > 0.05 || worst > 0.07 {
            failed.push(format!("{tip}: RMS {rms:.4}, worst {worst:.4} at frame {at}"));
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
    for (step, wearer, other) in [("self sweep", true, false), ("other sweep", false, true), ("both sweep", true, true)] {
        let (start, end) = (reference::step(&dir, step), reference::step(&dir, &step.replace("sweep", "away")));
        for (chain, allow_self, allow_others) in [
            ("CollideAll", true, true),
            ("CollideNone", false, false),
            ("SelfOnly", true, false),
            ("OthersOnly", false, true),
            ("SelfAndOthers", true, true),
            ("Nobody", false, false),
        ] {
            let pushed = (wearer && allow_self) || (other && allow_others);
            for (who, tips) in [("the recording", None), ("the core", Some(&ours))] {
                let moved = lengths
                    .keys()
                    .filter(|t| t.starts_with(&format!("HandRow/{chain}|")))
                    .map(|t| {
                        let at = |f: usize| tips.map_or(recorded[t][&f], |o| o[&f][t]);
                        (start..end).map(|f| at(f).distance(at(start))).fold(0.0f32, f32::max)
                    })
                    .fold(0.0f32, f32::max);
                eprintln!("{step}: {chain} moved {moved:.4} m in {who}");
                assert_eq!(moved > 0.005, pushed, "{step}: {chain} moved {moved} m in {who}");
            }
        }
    }
}

/// The core's reference run, fed only the recording's script and its body pose, meets the 5% bar on the fixture's
/// recording, and its tips start the motion where the recording's do: each within 5% of its chain's length, the
/// median within 1%. On the recording's first frame, the one the SDK's PhysBones start on, the same, and every tip
/// within 1%.
#[test]
fn the_scripted_run_meets_the_bar_on_the_fixture() {
    let dir = path("fixtures/reference/fixture-animator");
    let avatar = avatar_core::read(&std::fs::read(path("fixtures/unity-synthetic.glb")).unwrap()).unwrap();
    let window = reference::window(&dir);
    let run = reference::run::run(&avatar, &dir, Some(window.end));
    let mut tips = BTreeMap::<usize, BTreeMap<String, glam::Vec3>>::new();
    for line in run.tips.lines() {
        let r: Vec<&str> = line.split('\t').collect();
        tips.entry(r[0].parse().unwrap()).or_default().insert(r[1].to_string(), glam::Vec3::new(r[2].parse().unwrap(), r[3].parse().unwrap(), r[4].parse().unwrap()));
    }
    let (frames, parameters) = (tips.keys().map(|&f| f as f64).collect(), vec![BTreeMap::new(); tips.len()]);
    let trace = reference::Trace::new(frames, tips.into_values().collect(), parameters);
    let motion = errors(&dir, &trace, window.clone());
    for (e, tip) in &motion {
        eprintln!("{e:.4} {tip}");
    }
    assert_eq!(motion.len(), reference::rows(&dir.join("chains.tsv")).len() - 1);
    assert!(median(&motion) <= 0.05, "median {}", median(&motion));
    let tail = motion.iter().find(|(_, t)| t.starts_with("Armature/Hips/Tail.0|")).unwrap().0;
    assert!(tail <= FIXTURE_TAIL, "the tail whose root starts inside the hip sphere: {tail}");
    let first = *trace.frames.first().unwrap() as usize;
    assert_eq!(first, 0, "the recording starts on the frame the emulator attaches");
    for (at, label) in [(window.start, "the motion's start"), (first, "the first frame")] {
        let start = errors(&dir, &trace, at..at + 1);
        for (e, tip) in &start {
            eprintln!("{label} {e:.4} {tip}");
        }
        assert!(median(&start) <= 0.01, "median at {label} {}", median(&start));
        let far: Vec<_> = start.iter().filter(|(e, _)| *e > 0.05).collect();
        assert!(far.is_empty(), "tips over 5% of their chain length from the recording's at {label}: {far:?}");
    }
    let held = errors(&dir, &trace, first..first + 1);
    assert!(held.len() >= 10 && held.iter().all(|(_, tip)| trace.tips(0).contains_key(tip)), "{} tips held to 1%, each from the run", held.len());
    let off: Vec<_> = held.iter().filter(|(e, _)| *e > 0.01).collect();
    assert!(off.is_empty(), "tips over 1% of their chain length from the recording's at the first frame: {off:?}");
}

/// Two components on one root: VRChat poses the bones by the first alone, as the second, which would hold them still,
/// does not run, nor report its parameters over the first's, nor take a grab.
#[test]
fn a_second_component_on_a_root_poses_nothing() {
    let dir = path("fixtures/reference/fixture-animator");
    let avatar = avatar_core::read(&std::fs::read(path("fixtures/unity-synthetic.glb")).unwrap()).unwrap();
    let tail = avatar.model.physbones.iter().position(|p| p.parameter.as_deref() == Some("Tail")).unwrap();
    let mut doubled = avatar.clone();
    let mut still = doubled.model.physbones[tail].clone();
    still.gravity.value = 0.0;
    still.pull.value = 1.0;
    still.limit = avatar_core::model::Limit::None {};
    still.endpoint_position = [0.0, 0.1, 0.0];
    doubled.model.physbones.push(still);
    let frames = Some(reference::window(&dir).end);
    let (one, two) = (reference::run::run(&avatar, &dir, frames), reference::run::run(&doubled, &dir, frames));
    let root = format!("{}|", reference::paths(&avatar, &avatar_core::physbones::Nodes::read(&avatar).unwrap())[avatar.model.physbones[tail].root.0 as usize].as_deref().unwrap());
    let of = |log: &str, key: &str| log.lines().filter(|l| l.contains(key)).map(str::to_string).collect::<Vec<_>>();
    assert!(of(&one.tips, &root).len() > 100);
    assert_eq!(of(&one.tips, &root), of(&two.tips, &root));
    assert!(of(&one.parameters, "Tail_Angle").len() > 10);
    assert_eq!(of(&one.parameters, "Tail_"), of(&two.parameters, "Tail_"));
    let mut pb = avatar_core::physbones::PhysBones::new(&doubled).unwrap();
    let shadowed = doubled.model.physbones.len() - 1;
    let node = pb.bones(tail).last().unwrap();
    assert!(!pb.grab(shadowed, node, glam::Vec3::ZERO, avatar_core::physbones::Toucher::Wearer));
}

/// Behind the hand collider probe's body, each of the wearer's right hand and finger colliders stands on a bone of its
/// own, crossed by chains hanging from that bone, its parent, a further ancestor or its child, which lead out across the
/// collider's middle or from a root within its reach, under varied settings and directions: over the rest before the
/// sweeps, the tip of each is within 5% of its chain's length of the recording's (RMS), and the core pushes the chains
/// the SDK pushes. A bone crossing the finger collider's axis at an angle is pushed only when its point nearest the
/// collider's point nearest its end is within reach: one crossing 2.9 cm above the axis, within reach of it, is not.
#[test]
fn wearer_hands_push_chains_from_whichever_bone_they_hang() {
    let dir = path("fixtures/reference/hands");
    let end = reference::step(&dir, "self sweep");
    let trace = replay("fixtures/reference/hands", "fixtures/unity-hands.glb", 0..end).run(60.0);
    let ours: BTreeMap<usize, reference::Tips> = trace.frames.iter().map(|f| f.round() as usize).zip(trace.all_tips()).collect();
    let lengths: BTreeMap<String, f32> = reference::rows(&dir.join("chains.tsv"))[1..].iter().map(|r| (r[0].clone(), r[1].parse().unwrap())).collect();
    let mut recorded = BTreeMap::<String, BTreeMap<usize, glam::Vec3>>::new();
    for r in reference::rows(&dir.join("tips.tsv")) {
        recorded.entry(r[1].clone()).or_default().insert(r[0].parse().unwrap(), glam::Vec3::new(r[2].parse().unwrap(), r[3].parse().unwrap(), r[4].parse().unwrap()));
    }
    let reaches: Vec<(&String, &f32)> = lengths.iter().filter(|(t, _)| t.split('/').next().unwrap().contains("Run.")).collect();
    for relation in ["FingerOwn", "FingerParent", "FingerAncestor", "FingerChild", "HandOwn"] {
        for shape in ["Across", "Inside", "Mid", "Rim"] {
            assert_eq!(reaches.iter().filter(|(t, _)| t.split('|').next().unwrap().ends_with(&format!("/{relation}{shape}"))).count(), 1, "{relation}{shape}");
        }
    }
    assert_eq!(reaches.len(), 236, "chains behind the body");
    assert_eq!(reaches.iter().filter(|(t, _)| t.split('|').next().unwrap().contains("/FingerOwnCross")).count(), 60, "chains crossing the finger collider's axis at an angle");
    let mut failed = vec![];
    for (tip, length) in reaches {
        let chain = chain(tip);
        let frames: Vec<usize> = (0..end).filter(|f| ours.contains_key(f) && recorded[tip].contains_key(f)).collect();
        assert_eq!(frames.len(), end, "{chain}: every frame of the rest compared");
        let rms = (frames.iter().map(|f| (ours[f][tip].distance(recorded[tip][f]) / length).powi(2)).sum::<f32>() / end as f32).sqrt();
        let pushed = |at: &dyn Fn(usize) -> glam::Vec3| frames.iter().map(|&f| at(f).distance(at(0)) / length).fold(0.0f32, f32::max);
        let (by_sdk, by_core) = (pushed(&|f| recorded[tip][&f]), pushed(&|f| ours[&f][tip]));
        eprintln!("{chain:<34} RMS {rms:.4}; largest distance from its first tip: recording {by_sdk:.4}, core {by_core:.4}, of its length");
        let must_push = chain.ends_with("Across") || chain.contains("CrossH5A") || chain.contains("CrossH15A");
        let must_not_push = chain.ends_with("CrossH29A45F3");
        if rms > 0.05 || (by_sdk > 0.05) != (by_core > 0.05) || (must_push && by_sdk <= 0.05) || (must_not_push && by_sdk > 0.0) {
            failed.push(format!("{chain}: RMS {rms:.4}, pushed {by_sdk:.4} in the recording, {by_core:.4} in the core"));
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

/// The row whose parent never moves (`Fixture.Starting`), where before the first recorded frame only the collider a chain
/// starts against, or gravity, moves it: at that frame every tip of every chain is within 1% of its chain's length of
/// the recording's.
#[test]
fn chains_starting_against_a_collider() {
    let dir = path("fixtures/reference/probe");
    let replay = replay("fixtures/reference/probe", "fixtures/unity-probe.glb", 0..1);
    let start: Vec<(f32, String)> =
        errors(&dir, &replay.run(60.0), replay.first..replay.first + 1).into_iter().filter(|(_, t)| t.starts_with("Start/")).collect();
    let chains: BTreeSet<&str> = start.iter().map(|(_, t)| chain(t)).collect();
    assert_eq!(chains.len(), 39, "the row's chains: {chains:?}");
    let far: Vec<&(f32, String)> = start.iter().filter(|(e, _)| *e > 0.01).collect();
    assert!(far.is_empty(), "{far:#?}");
}

/// The row whose parent never moves (`Fixture.StartingFields`): the Start row's root contacts under a head chain's spring,
/// pull, stiffness, immobile and angle limit, one at a time and together, each with its largest tip error over chain length
/// at the first recorded frame.
const START_FIELDS: &[(&str, f32)] = &[
    ("StartFieldsAngle45CapsuleRoot75Depth4", 0.01),
    ("StartFieldsAngle45SphereRoot75Depth4", 0.01),
    ("StartFieldsFieldsCapsuleRoot45Depth4", 0.01),
    ("StartFieldsFieldsCapsuleRoot75Depth1", 0.01),
    ("StartFieldsFieldsCapsuleRoot75Depth10", DEEP_START),
    ("StartFieldsFieldsCapsuleRoot75Depth4", 0.01),
    ("StartFieldsFieldsGravity57CapsuleRoot75Depth4", 0.01),
    ("StartFieldsFieldsNestedCapsuleRoot75Depth4", 0.01),
    ("StartFieldsFieldsNestedCapsuleRoot75Depth4.1.1", 0.01),
    ("StartFieldsFieldsShortCapsuleRoot75Depth4", 0.01),
    ("StartFieldsFieldsSphereRoot75Depth4", 0.01),
    ("StartFieldsImmobile7CapsuleRoot75Depth4", 0.01),
    ("StartFieldsImmobile7SphereRoot75Depth4", 0.01),
    ("StartFieldsPull5CapsuleRoot75Depth4", 0.01),
    ("StartFieldsPull5SphereRoot75Depth4", 0.01),
    ("StartFieldsSpring73CapsuleRoot75Depth4", 0.01),
    ("StartFieldsSpring73Pull5CapsuleRoot75Depth4", 0.01),
    ("StartFieldsSpring73Pull5SphereRoot75Depth4", 0.01),
    ("StartFieldsSpring73SphereRoot75Depth4", 0.01),
    ("StartFieldsStiff13CapsuleRoot75Depth4", 0.01),
    ("StartFieldsStiff13SphereRoot75Depth4", 0.01),
];

/// The chain whose first bone starts wholly inside the capsule: the core stops that bone at its angle limit as the SDK
/// does, and its later bones miss by 0.0227 as measured.
const DEEP_START: f32 = 0.023;

#[test]
fn chains_starting_against_a_collider_with_head_fields() {
    let dir = path("fixtures/reference/probe");
    let replay = replay("fixtures/reference/probe", "fixtures/unity-probe.glb", 0..1);
    let errors = errors(&dir, &replay.run(60.0), replay.first..replay.first + 1);
    let row = errors.into_iter().filter(|(_, t)| t.starts_with("StartFields/")).map(|(e, t)| (e, chain(&t).to_string()));
    check_bounds(START_FIELDS.iter().map(|&(name, bound)| (name, bound, "")), row);
}

/// An avatar that stood loaded a frame before its first evaluated one takes one more step at the file's pose by that frame:
/// a chain under gravity moves on, and a chain that starts at rest against nothing stays where it was.
#[test]
fn a_standing_frame_steps_at_the_files_pose() {
    let mut replay = replay("fixtures/reference/probe", "fixtures/unity-probe.glb", 0..1);
    assert_eq!(replay.standing, 0);
    let tips = |trace: &reference::Trace, chain: &str| -> Vec<glam::Vec3> {
        trace.tips(0).iter().filter(|(t, _)| t.split('|').next().is_some_and(|r| r.ends_with(&format!("/{chain}")))).map(|(_, p)| p).collect()
    };
    let loaded = replay.run(60.0);
    replay.standing = 1;
    let stood = replay.run(60.0);
    let (gravity, still) = ("StartGravity50Branches", "StartFieldsFieldsNestedCapsuleRoot75Depth4");
    let moved = tips(&loaded, gravity).iter().zip(tips(&stood, gravity)).map(|(a, b)| a.distance(b)).fold(0.0f32, f32::max);
    assert!(moved > 1e-3, "the gravity chain's tips moved {moved} m");
    assert!(!tips(&loaded, still).is_empty());
    assert_eq!(tips(&loaded, still), tips(&stood, still));
}

/// The chains whose radius curves rise or fall along them (`Fixture.RadiusCurves`), at version 1.1 on the `RadiusCurve`
/// row and at version 1.0 on the `RadiusCurve10` row.
const RADIUS_CURVES: &[&str] = &[
    "CapsuleFallingEndpoint",
    "CapsuleFallingFive",
    "CapsuleFallingThree",
    "CapsuleRisingEndpoint",
    "CapsuleRisingFive",
    "CapsuleRisingThree",
    "InsideFallingEndpoint",
    "InsideFallingFive",
    "InsideFallingFiveInterior",
    "InsideFallingThree",
    "InsideFallingUneven",
    "InsideRisingEndpoint",
    "InsideRisingFive",
    "InsideRisingThree",
];

/// The frames the radius curve and sibling rows are recorded for.
const SETTLING_FRAMES: usize = 151;

/// The largest tip error over chain length any radius curve or sibling chain may show.
const SETTLING_BOUND: f32 = 0.01;

/// Each of `names` on each of `rows`, rows whose parent never moves, is within [`SETTLING_BOUND`] of chain length of the
/// recording's at the first recorded frame and over the [`SETTLING_FRAMES`] from it while the chain settles.
fn rows_settle_within_bound(rows: &[&str], names: &[&str]) {
    let dir = path("fixtures/reference/probe");
    let replay = replay("fixtures/reference/probe", "fixtures/unity-probe.glb", 0..SETTLING_FRAMES);
    let trace = replay.run(60.0);
    let worst = |window: std::ops::Range<usize>| {
        let (mut by, mut seen) = (BTreeMap::<(&str, String), f32>::new(), BTreeMap::<&str, BTreeSet<String>>::new());
        for (e, tip) in errors(&dir, &trace, window) {
            let Some(&row) = rows.iter().find(|r| tip.split('/').next() == Some(**r)) else { continue };
            let name = chain(&tip).strip_prefix(row).unwrap().to_string();
            seen.entry(row).or_default().insert(name.clone());
            let at = by.entry((row, name)).or_default();
            *at = at.max(e);
        }
        let names: BTreeSet<String> = names.iter().map(|c| c.to_string()).collect();
        assert_eq!(seen, rows.iter().map(|r| (*r, names.clone())).collect(), "the rows' chains");
        by
    };
    let (first, settling) = (worst(replay.first..replay.first + 1), worst(replay.first..replay.first + SETTLING_FRAMES));
    let mut failed = vec![];
    for (key, f) in &first {
        let m = settling[key];
        eprintln!("{}{:<30} first frame {f:.4}, settling {m:.4}", key.0, key.1);
        if *f > SETTLING_BOUND || m > SETTLING_BOUND {
            failed.push(format!("{}{}: first frame {f:.4}, settling {m:.4}", key.0, key.1));
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

/// Every radius curve chain of both versions meets the bound.
#[test]
fn chains_with_a_radius_curve_starting_against_a_collider() {
    rows_settle_within_bound(&["RadiusCurve", "RadiusCurve10"], RADIUS_CURVES);
}

/// The sibling row's chains (`Fixture.SiblingChains`): the SDK pushes every one whose sphere's object is active, and
/// leaves the two whose sphere's object is inactive where they are.
const SIBLINGS: &[&str] = &[
    "InsideAverage2",
    "InsideAverage2Rising",
    "InsideAverage3",
    "InsideAverage3Rising",
    "InsideFirst2",
    "InsideFirst2Rising",
    "InsideFirst3",
    "InsideFirst3Rising",
    "InsideIgnore1",
    "InsideIgnore1Inactive",
    "InsideIgnore2",
    "InsideIgnore2Deep",
    "InsideIgnore2DeepRising",
    "InsideIgnore2Inactive",
    "InsideIgnore2Rising",
    "InsideIgnore2RisingPolarImmobile40",
    "InsideIgnore3",
    "InsideIgnore3Rising",
];

/// Every sibling chain meets the bound.
#[test]
fn sibling_chains_inside_a_sphere() {
    rows_settle_within_bound(&["Siblings"], SIBLINGS);
}

/// The switch probe's chains (`Fixture.SwitchChains`): each way an FX clip switches a chain off, under a parent that stands
/// still and one that swings, for each of the fields, and each reset when disabled or not.
const SWITCH_WAYS: &[&str] = &["Object", "Component", "Both", "Apart", "Bones"];
const SWITCH_FIELDS: &[&str] = &[
    "Advanced",
    "AdvancedFalloff",
    "Animated",
    "Branches",
    "Collided",
    "CollidedAdvanced",
    "CollidedBranches",
    "CollidedHolderOut",
    "CollidedLate",
    "CollidedLongBranches",
    "CollidedNever",
    "CollidedOut",
    "CollidedRootOut",
    "Early",
    "EarlyFalloff",
    "EarlyLongBranches",
    "Endpoint",
    "Falloff",
    "FalloffFull",
    "Immobile",
    "ImmobileWorld",
    "Keyed",
    "KeyedAnimated",
    "Late",
    "LateFalloff",
    "LateKeyed",
    "Limit",
    "Long",
    "LongBranches",
    "Plain",
    "Stretch",
    "Version10",
    "Weightless",
];

/// The frames the clip switches the chains back on at.
const SWITCH_RETURNS: [usize; 2] = [269, 486];

/// The largest tip error over chain length, as an RMS over the 150 frames from a return, any switched chain may show.
const SWITCH_BOUND: f32 = 0.03;

/// The same over a return's first 5 frames, which its first step and the frame a chain first stands still show in.
const SWITCH_START_BOUND: f32 = 0.022;

/// The mean over the switched chains of their error over the 150 frames.
const SWITCH_MEAN: f32 = 0.0013;

#[test]
fn chains_switched_off_and_on_again() {
    let dir = path("fixtures/reference/switch");
    let trace = replay("fixtures/reference/switch", "fixtures/unity-switch.glb", 0..SWITCH_RETURNS[1] + 150).run(60.0);
    let mut names = BTreeSet::new();
    for swung in ["Still", "Swung"] {
        for way in SWITCH_WAYS {
            for field in SWITCH_FIELDS {
                names.extend(["", "Reset"].map(|reset| format!("{swung}{way}{field}{reset}")));
            }
        }
    }
    let mut failed = vec![];
    for back in SWITCH_RETURNS {
        let errors = errors(&dir, &trace, back..back + 150);
        assert_eq!(errors.iter().map(|(_, t)| chain(t).to_string()).collect::<BTreeSet<_>>(), names, "the switched chains");
        let (worst, tip) = errors.last().unwrap();
        let mean = errors.iter().map(|e| e.0).sum::<f32>() / errors.len() as f32;
        let start = self::errors(&dir, &trace, back..back + 5);
        eprintln!("switched on at {back}: {} tips, mean {mean:.5}, worst {worst:.4} ({}), {:.4} at the start", errors.len(), chain(tip), start.last().unwrap().0);
        failed.extend(errors.iter().filter(|(e, _)| *e > SWITCH_BOUND).map(|(e, t)| format!("{t} from {back}: {e:.4}")));
        failed.extend(start.iter().filter(|(e, _)| *e > SWITCH_START_BOUND).map(|(e, t)| format!("{t} at {back}: {e:.4}")));
        failed.extend((mean > SWITCH_MEAN).then(|| format!("the mean from {back}: {mean:.5}")));
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

/// The rows tilted 15°, 30° and 45° about the line their roots lie on and levelled in one step on frame 300
/// (`Fixture.Turned`): every bone's tip error over chain length is within this on the first frame after the turn and,
/// as an RMS, from the frame before the turn through the 150 after, as the jump rows are measured.
const TURN_BOUND: f32 = 0.01;

#[test]
fn chains_whose_parent_turns_in_one_step() {
    let dir = path("fixtures/reference/probe");
    let replay = replay("fixtures/reference/probe", "fixtures/unity-probe.glb", 0..450);
    let trace = replay.run(60.0);
    let turn = replay.first + 300;
    let rows = ["Turn15", "Turn30", "Turn45"];
    let on = |t: &str| rows.contains(&t.split('/').next().unwrap());
    let mut failed = vec![];
    for (window, what) in [
        (turn - 1..turn, "the frame before the turn"),
        (turn..turn + 1, "the frame after the turn"),
        (turn - 1..turn + 150, "the 150 frames after"),
    ] {
        let errors: Vec<(f32, String)> = errors(&dir, &trace, window).into_iter().filter(|(_, t)| on(t)).collect();
        assert_eq!(errors.len(), 3 * 18 * 3, "every bone of the turn rows over {what}");
        let worst = errors.iter().fold((0.0f32, ""), |a, (e, t)| if *e > a.0 { (*e, t.as_str()) } else { a });
        eprintln!("turn rows, {what}: worst {:.4} ({})", worst.0, worst.1);
        failed.extend(errors.iter().filter(|(e, _)| *e > TURN_BOUND).map(|(e, t)| format!("{t} {what}: {e:.4}")));
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

/// The rows of `Fixture.PushRows`, whose chains a collider takes past their first bone's limit, each with the frame
/// their chains first meet it: at load, or on frame 300, when the harness brings the colliders onto resting chains, onto
/// chains sagging under gravity, or the chains onto resting colliders by a jump of their parent along their bones or down
/// onto the collider from above.
const PUSH_ROWS: &[(&str, usize)] = &[("LimitPush", 0), ("LatePush", 300), ("LatePushGravity", 300), ("SlidePush", 300), ("SwingPush", 300)];

/// The push rows whose advanced chains with the collider straight across the core follows: every bone of those chains is
/// within `PUSHED_PAST_LIMIT_BOUND` of chain length, as an RMS over the 150 frames from first contact.
const FOLLOWED_PUSH_ROWS: [&str; 2] = ["LimitPush", "LatePush"];
const PUSHED_PAST_LIMIT_BOUND: f32 = 0.005;

/// Each chain of the push rows and the largest tip RMS error over chain length any of its bones may show in the 150
/// frames from its first contact: `PUSHED_PAST_LIMIT_BOUND`, or as measured, so that a change to the core shows here
/// which way it moves each row. The other rows' bounds, within `GAP` or not, record a gap: their chains swing apart at
/// another host rate, which the host-rate test leaves out.
const PUSHES: &[(&str, f32)] = &[
    ("LimitPushAngle45AdvancedCapsuleAround0Depth10", 0.005),
    ("LimitPushAngle45AdvancedCapsuleAround0Depth15", 0.005),
    ("LimitPushAngle45AdvancedCapsuleAround45Depth10", 0.0019),
    ("LimitPushAngle45AdvancedCapsuleAround45Depth15", 0.0042),
    ("LimitPushAngle45AdvancedSphereAround0Depth10", 0.005),
    ("LimitPushAngle45AdvancedSphereAround0Depth15", 0.005),
    ("LimitPushAngle45AdvancedSphereAround45Depth10", 0.0019),
    ("LimitPushAngle45AdvancedSphereAround45Depth15", 0.0042),
    ("LimitPushAngle45SimplifiedCapsuleAround0Depth10", 0.0047),
    ("LimitPushAngle45SimplifiedCapsuleAround0Depth15", 0.0101),
    ("LimitPushAngle45SimplifiedCapsuleAround45Depth10", 0.0047),
    ("LimitPushAngle45SimplifiedCapsuleAround45Depth15", 0.01),
    ("LimitPushAngle45SimplifiedSphereAround0Depth10", 0.0047),
    ("LimitPushAngle45SimplifiedSphereAround0Depth15", 0.0101),
    ("LimitPushAngle45SimplifiedSphereAround45Depth10", 0.0047),
    ("LimitPushAngle45SimplifiedSphereAround45Depth15", 0.0101),
    ("LimitPushHinge45AdvancedCapsuleAround0Depth10", 0.005),
    ("LimitPushHinge45AdvancedCapsuleAround0Depth15", 0.005),
    ("LimitPushHinge45AdvancedCapsuleAround45Depth10", 0.002),
    ("LimitPushHinge45AdvancedCapsuleAround45Depth15", 0.02),
    ("LimitPushHinge45AdvancedSphereAround0Depth10", 0.005),
    ("LimitPushHinge45AdvancedSphereAround0Depth15", 0.005),
    ("LimitPushHinge45AdvancedSphereAround45Depth10", 0.0033),
    ("LimitPushHinge45AdvancedSphereAround45Depth15", 0.0203),
    ("LimitPushHinge45SimplifiedCapsuleAround0Depth10", 0.0047),
    ("LimitPushHinge45SimplifiedCapsuleAround0Depth15", 0.0101),
    ("LimitPushHinge45SimplifiedCapsuleAround45Depth10", 0.0048),
    ("LimitPushHinge45SimplifiedCapsuleAround45Depth15", 0.0417),
    ("LimitPushHinge45SimplifiedSphereAround0Depth10", 0.0047),
    ("LimitPushHinge45SimplifiedSphereAround0Depth15", 0.0101),
    ("LimitPushHinge45SimplifiedSphereAround45Depth10", 0.0096),
    ("LimitPushHinge45SimplifiedSphereAround45Depth15", 0.0509),
    ("LimitPushPolar45x30AdvancedCapsuleAround0Depth10", 0.005),
    ("LimitPushPolar45x30AdvancedCapsuleAround0Depth15", 0.005),
    ("LimitPushPolar45x30AdvancedCapsuleAround45Depth10", 0.0031),
    ("LimitPushPolar45x30AdvancedCapsuleAround45Depth15", 0.0113),
    ("LimitPushPolar45x30AdvancedSphereAround0Depth10", 0.005),
    ("LimitPushPolar45x30AdvancedSphereAround0Depth15", 0.005),
    ("LimitPushPolar45x30AdvancedSphereAround45Depth10", 0.0031),
    ("LimitPushPolar45x30AdvancedSphereAround45Depth15", 0.0121),
    ("LimitPushPolar45x30SimplifiedCapsuleAround0Depth10", 0.0047),
    ("LimitPushPolar45x30SimplifiedCapsuleAround0Depth15", 0.01),
    ("LimitPushPolar45x30SimplifiedCapsuleAround45Depth10", 0.0079),
    ("LimitPushPolar45x30SimplifiedCapsuleAround45Depth15", 0.0084),
    ("LimitPushPolar45x30SimplifiedSphereAround0Depth10", 0.0047),
    ("LimitPushPolar45x30SimplifiedSphereAround0Depth15", 0.01),
    ("LimitPushPolar45x30SimplifiedSphereAround45Depth10", 0.0079),
    ("LimitPushPolar45x30SimplifiedSphereAround45Depth15", 0.0084),
    ("LatePushAngle45AdvancedCapsuleAround0Depth10", 0.005),
    ("LatePushAngle45AdvancedCapsuleAround0Depth15", 0.005),
    ("LatePushAngle45AdvancedCapsuleAround45Depth10", 0.0022),
    ("LatePushAngle45AdvancedCapsuleAround45Depth15", 0.0044),
    ("LatePushAngle45AdvancedSphereAround0Depth10", 0.005),
    ("LatePushAngle45AdvancedSphereAround0Depth15", 0.005),
    ("LatePushAngle45AdvancedSphereAround45Depth10", 0.0022),
    ("LatePushAngle45AdvancedSphereAround45Depth15", 0.0044),
    ("LatePushAngle45SimplifiedCapsuleAround0Depth10", 0.0047),
    ("LatePushAngle45SimplifiedCapsuleAround0Depth15", 0.0101),
    ("LatePushAngle45SimplifiedCapsuleAround45Depth10", 0.0047),
    ("LatePushAngle45SimplifiedCapsuleAround45Depth15", 0.0101),
    ("LatePushAngle45SimplifiedSphereAround0Depth10", 0.0047),
    ("LatePushAngle45SimplifiedSphereAround0Depth15", 0.0101),
    ("LatePushAngle45SimplifiedSphereAround45Depth10", 0.0047),
    ("LatePushAngle45SimplifiedSphereAround45Depth15", 0.0101),
    ("LatePushHinge45AdvancedCapsuleAround0Depth10", 0.005),
    ("LatePushHinge45AdvancedCapsuleAround0Depth15", 0.005),
    ("LatePushHinge45AdvancedCapsuleAround45Depth10", 0.0022),
    ("LatePushHinge45AdvancedCapsuleAround45Depth15", 0.02),
    ("LatePushHinge45AdvancedSphereAround0Depth10", 0.005),
    ("LatePushHinge45AdvancedSphereAround0Depth15", 0.005),
    ("LatePushHinge45AdvancedSphereAround45Depth10", 0.0033),
    ("LatePushHinge45AdvancedSphereAround45Depth15", 0.0203),
    ("LatePushHinge45SimplifiedCapsuleAround0Depth10", 0.0047),
    ("LatePushHinge45SimplifiedCapsuleAround0Depth15", 0.0101),
    ("LatePushHinge45SimplifiedCapsuleAround45Depth10", 0.0051),
    ("LatePushHinge45SimplifiedCapsuleAround45Depth15", 0.0417),
    ("LatePushHinge45SimplifiedSphereAround0Depth10", 0.0047),
    ("LatePushHinge45SimplifiedSphereAround0Depth15", 0.0101),
    ("LatePushHinge45SimplifiedSphereAround45Depth10", 0.0096),
    ("LatePushHinge45SimplifiedSphereAround45Depth15", 0.0509),
    ("LatePushPolar45x30AdvancedCapsuleAround0Depth10", 0.005),
    ("LatePushPolar45x30AdvancedCapsuleAround0Depth15", 0.005),
    ("LatePushPolar45x30AdvancedCapsuleAround45Depth10", 0.0033),
    ("LatePushPolar45x30AdvancedCapsuleAround45Depth15", 0.0114),
    ("LatePushPolar45x30AdvancedSphereAround0Depth10", 0.005),
    ("LatePushPolar45x30AdvancedSphereAround0Depth15", 0.005),
    ("LatePushPolar45x30AdvancedSphereAround45Depth10", 0.0034),
    ("LatePushPolar45x30AdvancedSphereAround45Depth15", 0.0122),
    ("LatePushPolar45x30SimplifiedCapsuleAround0Depth10", 0.0047),
    ("LatePushPolar45x30SimplifiedCapsuleAround0Depth15", 0.0101),
    ("LatePushPolar45x30SimplifiedCapsuleAround45Depth10", 0.0079),
    ("LatePushPolar45x30SimplifiedCapsuleAround45Depth15", 0.0084),
    ("LatePushPolar45x30SimplifiedSphereAround0Depth10", 0.0047),
    ("LatePushPolar45x30SimplifiedSphereAround0Depth15", 0.0101),
    ("LatePushPolar45x30SimplifiedSphereAround45Depth10", 0.0079),
    ("LatePushPolar45x30SimplifiedSphereAround45Depth15", 0.0084),
    ("LatePushGravityAngle45AdvancedCapsuleAround0Depth10", 0.0697),
    ("LatePushGravityAngle45AdvancedCapsuleAround0Depth15", 0.0782),
    ("LatePushGravityAngle45AdvancedCapsuleAround45Depth10", 0.125),
    ("LatePushGravityAngle45AdvancedCapsuleAround45Depth15", 0.0912),
    ("LatePushGravityAngle45AdvancedSphereAround0Depth10", 0.0697),
    ("LatePushGravityAngle45AdvancedSphereAround0Depth15", 0.0782),
    ("LatePushGravityAngle45AdvancedSphereAround45Depth10", 0.0594),
    ("LatePushGravityAngle45AdvancedSphereAround45Depth15", 0.0697),
    ("LatePushGravityAngle45SimplifiedCapsuleAround0Depth10", 0.0674),
    ("LatePushGravityAngle45SimplifiedCapsuleAround0Depth15", 0.0718),
    ("LatePushGravityAngle45SimplifiedCapsuleAround45Depth10", 0.1171),
    ("LatePushGravityAngle45SimplifiedCapsuleAround45Depth15", 0.1084),
    ("LatePushGravityAngle45SimplifiedSphereAround0Depth10", 0.0674),
    ("LatePushGravityAngle45SimplifiedSphereAround0Depth15", 0.0718),
    ("LatePushGravityAngle45SimplifiedSphereAround45Depth10", 0.0585),
    ("LatePushGravityAngle45SimplifiedSphereAround45Depth15", 0.0627),
    ("LatePushGravityHinge45AdvancedCapsuleAround0Depth10", 0.0697),
    ("LatePushGravityHinge45AdvancedCapsuleAround0Depth15", 0.0782),
    ("LatePushGravityHinge45AdvancedCapsuleAround45Depth10", 0.0329),
    ("LatePushGravityHinge45AdvancedCapsuleAround45Depth15", 0.0606),
    ("LatePushGravityHinge45AdvancedSphereAround0Depth10", 0.0697),
    ("LatePushGravityHinge45AdvancedSphereAround0Depth15", 0.0782),
    ("LatePushGravityHinge45AdvancedSphereAround45Depth10", 0.0639),
    ("LatePushGravityHinge45AdvancedSphereAround45Depth15", 0.0775),
    ("LatePushGravityHinge45SimplifiedCapsuleAround0Depth10", 0.0674),
    ("LatePushGravityHinge45SimplifiedCapsuleAround0Depth15", 0.0718),
    ("LatePushGravityHinge45SimplifiedCapsuleAround45Depth10", 0.0288),
    ("LatePushGravityHinge45SimplifiedCapsuleAround45Depth15", 0.0566),
    ("LatePushGravityHinge45SimplifiedSphereAround0Depth10", 0.0674),
    ("LatePushGravityHinge45SimplifiedSphereAround0Depth15", 0.0718),
    ("LatePushGravityHinge45SimplifiedSphereAround45Depth10", 0.0617),
    ("LatePushGravityHinge45SimplifiedSphereAround45Depth15", 0.0762),
    ("LatePushGravityPolar45x30AdvancedCapsuleAround0Depth10", 0.0697),
    ("LatePushGravityPolar45x30AdvancedCapsuleAround0Depth15", 0.0782),
    ("LatePushGravityPolar45x30AdvancedCapsuleAround45Depth10", 0.0855),
    ("LatePushGravityPolar45x30AdvancedCapsuleAround45Depth15", 0.0942),
    ("LatePushGravityPolar45x30AdvancedSphereAround0Depth10", 0.0697),
    ("LatePushGravityPolar45x30AdvancedSphereAround0Depth15", 0.0782),
    ("LatePushGravityPolar45x30AdvancedSphereAround45Depth10", 0.0625),
    ("LatePushGravityPolar45x30AdvancedSphereAround45Depth15", 0.0774),
    ("LatePushGravityPolar45x30SimplifiedCapsuleAround0Depth10", 0.0674),
    ("LatePushGravityPolar45x30SimplifiedCapsuleAround0Depth15", 0.0718),
    ("LatePushGravityPolar45x30SimplifiedCapsuleAround45Depth10", 0.0972),
    ("LatePushGravityPolar45x30SimplifiedCapsuleAround45Depth15", 0.0989),
    ("LatePushGravityPolar45x30SimplifiedSphereAround0Depth10", 0.0674),
    ("LatePushGravityPolar45x30SimplifiedSphereAround0Depth15", 0.0718),
    ("LatePushGravityPolar45x30SimplifiedSphereAround45Depth10", 0.0626),
    ("LatePushGravityPolar45x30SimplifiedSphereAround45Depth15", 0.0662),
    ("SlidePushAngle45AdvancedCapsuleAround0Depth10", 0.0068),
    ("SlidePushAngle45AdvancedCapsuleAround0Depth15", 0.0435),
    ("SlidePushAngle45AdvancedCapsuleAround45Depth10", 0.0068),
    ("SlidePushAngle45AdvancedCapsuleAround45Depth15", 0.0435),
    ("SlidePushAngle45AdvancedSphereAround0Depth10", 0.0068),
    ("SlidePushAngle45AdvancedSphereAround0Depth15", 0.0435),
    ("SlidePushAngle45AdvancedSphereAround45Depth10", 0.0068),
    ("SlidePushAngle45AdvancedSphereAround45Depth15", 0.0435),
    ("SlidePushAngle45SimplifiedCapsuleAround0Depth10", 0.0032),
    ("SlidePushAngle45SimplifiedCapsuleAround0Depth15", 0.0349),
    ("SlidePushAngle45SimplifiedCapsuleAround45Depth10", 0.0032),
    ("SlidePushAngle45SimplifiedCapsuleAround45Depth15", 0.0349),
    ("SlidePushAngle45SimplifiedSphereAround0Depth10", 0.0032),
    ("SlidePushAngle45SimplifiedSphereAround0Depth15", 0.0349),
    ("SlidePushAngle45SimplifiedSphereAround45Depth10", 0.0032),
    ("SlidePushAngle45SimplifiedSphereAround45Depth15", 0.0349),
    ("SlidePushHinge45AdvancedCapsuleAround0Depth10", 0.0068),
    ("SlidePushHinge45AdvancedCapsuleAround0Depth15", 0.0435),
    ("SlidePushHinge45AdvancedCapsuleAround45Depth10", 0.0075),
    ("SlidePushHinge45AdvancedCapsuleAround45Depth15", 0.0425),
    ("SlidePushHinge45AdvancedSphereAround0Depth10", 0.0068),
    ("SlidePushHinge45AdvancedSphereAround0Depth15", 0.0435),
    ("SlidePushHinge45AdvancedSphereAround45Depth10", 0.0078),
    ("SlidePushHinge45AdvancedSphereAround45Depth15", 0.0429),
    ("SlidePushHinge45SimplifiedCapsuleAround0Depth10", 0.0032),
    ("SlidePushHinge45SimplifiedCapsuleAround0Depth15", 0.0349),
    ("SlidePushHinge45SimplifiedCapsuleAround45Depth10", 0.0056),
    ("SlidePushHinge45SimplifiedCapsuleAround45Depth15", 0.0361),
    ("SlidePushHinge45SimplifiedSphereAround0Depth10", 0.0032),
    ("SlidePushHinge45SimplifiedSphereAround0Depth15", 0.0349),
    ("SlidePushHinge45SimplifiedSphereAround45Depth10", 0.0029),
    ("SlidePushHinge45SimplifiedSphereAround45Depth15", 0.0429),
    ("SlidePushPolar45x30AdvancedCapsuleAround0Depth10", 0.0068),
    ("SlidePushPolar45x30AdvancedCapsuleAround0Depth15", 0.0435),
    ("SlidePushPolar45x30AdvancedCapsuleAround45Depth10", 0.0071),
    ("SlidePushPolar45x30AdvancedCapsuleAround45Depth15", 0.0487),
    ("SlidePushPolar45x30AdvancedSphereAround0Depth10", 0.0068),
    ("SlidePushPolar45x30AdvancedSphereAround0Depth15", 0.0435),
    ("SlidePushPolar45x30AdvancedSphereAround45Depth10", 0.0071),
    ("SlidePushPolar45x30AdvancedSphereAround45Depth15", 0.0487),
    ("SlidePushPolar45x30SimplifiedCapsuleAround0Depth10", 0.0032),
    ("SlidePushPolar45x30SimplifiedCapsuleAround0Depth15", 0.0349),
    ("SlidePushPolar45x30SimplifiedCapsuleAround45Depth10", 0.0037),
    ("SlidePushPolar45x30SimplifiedCapsuleAround45Depth15", 0.0369),
    ("SlidePushPolar45x30SimplifiedSphereAround0Depth10", 0.0032),
    ("SlidePushPolar45x30SimplifiedSphereAround0Depth15", 0.0349),
    ("SlidePushPolar45x30SimplifiedSphereAround45Depth10", 0.0037),
    ("SlidePushPolar45x30SimplifiedSphereAround45Depth15", 0.0369),
    ("SwingPushAngle45AdvancedCapsuleAround0Depth10", 0.075),
    ("SwingPushAngle45AdvancedCapsuleAround0Depth15", 0.0811),
    ("SwingPushAngle45AdvancedCapsuleAround45Depth10", 0.0821),
    ("SwingPushAngle45AdvancedCapsuleAround45Depth15", 0.0724),
    ("SwingPushAngle45AdvancedSphereAround0Depth10", 0.075),
    ("SwingPushAngle45AdvancedSphereAround0Depth15", 0.0811),
    ("SwingPushAngle45AdvancedSphereAround45Depth10", 0.1104),
    ("SwingPushAngle45AdvancedSphereAround45Depth15", 0.1097),
    ("SwingPushAngle45SimplifiedCapsuleAround0Depth10", 0.0623),
    ("SwingPushAngle45SimplifiedCapsuleAround0Depth15", 0.064),
    ("SwingPushAngle45SimplifiedCapsuleAround45Depth10", 0.0869),
    ("SwingPushAngle45SimplifiedCapsuleAround45Depth15", 0.0944),
    ("SwingPushAngle45SimplifiedSphereAround0Depth10", 0.0623),
    ("SwingPushAngle45SimplifiedSphereAround0Depth15", 0.064),
    ("SwingPushAngle45SimplifiedSphereAround45Depth10", 0.0594),
    ("SwingPushAngle45SimplifiedSphereAround45Depth15", 0.06),
    ("SwingPushHinge45AdvancedCapsuleAround0Depth10", 0.075),
    ("SwingPushHinge45AdvancedCapsuleAround0Depth15", 0.0811),
    ("SwingPushHinge45AdvancedCapsuleAround45Depth10", 0.0768),
    ("SwingPushHinge45AdvancedCapsuleAround45Depth15", 0.0712),
    ("SwingPushHinge45AdvancedSphereAround0Depth10", 0.075),
    ("SwingPushHinge45AdvancedSphereAround0Depth15", 0.0811),
    ("SwingPushHinge45AdvancedSphereAround45Depth10", 0.1307),
    ("SwingPushHinge45AdvancedSphereAround45Depth15", 0.1296),
    ("SwingPushHinge45SimplifiedCapsuleAround0Depth10", 0.0623),
    ("SwingPushHinge45SimplifiedCapsuleAround0Depth15", 0.064),
    ("SwingPushHinge45SimplifiedCapsuleAround45Depth10", 0.0703),
    ("SwingPushHinge45SimplifiedCapsuleAround45Depth15", 0.0779),
    ("SwingPushHinge45SimplifiedSphereAround0Depth10", 0.0623),
    ("SwingPushHinge45SimplifiedSphereAround0Depth15", 0.064),
    ("SwingPushHinge45SimplifiedSphereAround45Depth10", 0.0564),
    ("SwingPushHinge45SimplifiedSphereAround45Depth15", 0.0563),
    ("SwingPushPolar45x30AdvancedCapsuleAround0Depth10", 0.075),
    ("SwingPushPolar45x30AdvancedCapsuleAround0Depth15", 0.0811),
    ("SwingPushPolar45x30AdvancedCapsuleAround45Depth10", 0.0798),
    ("SwingPushPolar45x30AdvancedCapsuleAround45Depth15", 0.072),
    ("SwingPushPolar45x30AdvancedSphereAround0Depth10", 0.075),
    ("SwingPushPolar45x30AdvancedSphereAround0Depth15", 0.0811),
    ("SwingPushPolar45x30AdvancedSphereAround45Depth10", 0.1091),
    ("SwingPushPolar45x30AdvancedSphereAround45Depth15", 0.1087),
    ("SwingPushPolar45x30SimplifiedCapsuleAround0Depth10", 0.0623),
    ("SwingPushPolar45x30SimplifiedCapsuleAround0Depth15", 0.064),
    ("SwingPushPolar45x30SimplifiedCapsuleAround45Depth10", 0.0749),
    ("SwingPushPolar45x30SimplifiedCapsuleAround45Depth15", 0.0758),
    ("SwingPushPolar45x30SimplifiedSphereAround0Depth10", 0.0623),
    ("SwingPushPolar45x30SimplifiedSphereAround0Depth15", 0.064),
    ("SwingPushPolar45x30SimplifiedSphereAround45Depth10", 0.0609),
    ("SwingPushPolar45x30SimplifiedSphereAround45Depth15", 0.0589),
];

#[test]
fn chains_a_collider_pushes_past_their_limit() {
    let dir = path("fixtures/reference/probe");
    let replay = replay("fixtures/reference/probe", "fixtures/unity-probe.glb", 0..450);
    let trace = replay.run(60.0);
    let errors = PUSH_ROWS.iter().flat_map(|&(row, contact)| {
        let at = replay.first + contact;
        row_errors(&dir, &trace, row, at..at + 150)
    });
    let row = |name: &str| PUSH_ROWS.iter().map(|&(row, _)| row).filter(|row| name.starts_with(row)).max_by_key(|row| row.len());
    let held: Vec<f32> = PUSHES
        .iter()
        .filter(|(name, _)| row(name).is_some_and(|r| FOLLOWED_PUSH_ROWS.contains(&r)) && name.contains("Advanced") && name.contains("Around0"))
        .map(|&(_, bound)| bound)
        .collect();
    assert_eq!(held, vec![PUSHED_PAST_LIMIT_BOUND; 24], "the rows' advanced chains with the collider straight across");
    check_bounds(PUSHES.iter().map(|&(name, bound)| (name, bound, "")), errors);
}

/// AW_GRIPS on the fixture. Compare each pull, pose request, second grip and ordinary release
/// separately so that waiting at rest cannot mask a wrong follow speed or release.
#[test]
fn grip_settings() {
    let dir = path("fixtures/reference/grips");
    let replay = replay("fixtures/reference/grips", "fixtures/unity-grips.glb", 0..usize::MAX);
    let trace = replay.run(60.0);
    let mut recorded = BTreeMap::new();
    for r in reference::rows(&dir.join("tips.tsv")) {
        let f: usize = r[0].parse().unwrap();
        recorded.insert((r[1].clone(), f), glam::Vec3::new(r[2].parse().unwrap(), r[3].parse().unwrap(), r[4].parse().unwrap()));
    }
    for i in 0..7 {
        let tip = format!("Armature/Grip{i}|Armature/Grip{i}/End{i}");
        let start = reference::step(&dir, &format!("pull {i}"));
        let mut worst = 0.0f32;
        for f in start..start + 135 {
            let error = trace.tips(f - replay.first)[&tip].distance(recorded[&(tip.clone(), f)]);
            assert!(error <= 0.01, "{tip} at frame {f} differs by {error} m");
            worst = worst.max(error);
        }
        eprintln!("grip {i}: worst tip difference {worst:.6} m");
    }
}

#[test]
fn a_fresh_hand_contact_ends_a_pose() {
    use avatar_core::physbones::{HandCollider, PhysBones, Toucher, STEP};
    let replay = replay("fixtures/reference/grips", "fixtures/unity-grips.glb", 0..1);
    let chain = replay.avatar.model.physbones.iter().position(|p| p.parameter.as_deref() == Some("Grip4")).unwrap();
    let mut pb = PhysBones::new(&replay.avatar).unwrap();
    let node = pb.bones(chain).last().unwrap();
    let mut frame = replay.frames().next().unwrap();
    let tip = frame.nodes[node];
    let mut hand = HandCollider { player: 1, part: 0, at: tip, radius: 0.05, height: 0.1, position: glam::Vec3::ZERO, rotation: glam::Quat::IDENTITY };
    for _ in 0..5 {
        pb.advance(STEP, frame.clone());
    }
    assert!(pb.grab(chain, node, tip.translation, Toucher::Other));
    hand.at.translation.x += 0.08;
    pb.hold(chain, hand.at.translation);
    frame.hands.push(hand);
    for _ in 0..5 {
        pb.advance(STEP, frame.clone());
    }
    let held = pb.local(chain)[0];
    pb.release(chain, true, Toucher::Other);
    pb.advance(STEP, frame.clone());
    assert!(pb.parameters(chain).is_posed);
    assert!(pb.local(chain)[0].rotation.angle_between(held.rotation) < 0.001);
    frame.hands.push(HandCollider { part: 1, ..hand });
    pb.advance(STEP, frame.clone());
    assert!(!pb.parameters(chain).is_posed);
    frame.hands.clear();
    for _ in 0..40 {
        pb.advance(STEP, frame.clone());
    }
    assert!(pb.local(chain)[0].rotation.angle_between(held.rotation) > 0.2);
}

/// A sphere on another chain's bone, over the tip of a chain at rest: the two chains' avatar, the chain, the sphere's
/// node, and the frame.
fn sphere_over_a_tip() -> (avatar_core::Avatar, usize, usize, avatar_core::physbones::Frame) {
    use avatar_core::model::{Collider, ColliderIndex, ColliderShape, NodeIndex};
    let replay = replay("fixtures/reference/grips", "fixtures/unity-grips.glb", 0..1);
    let frame = replay.frames().next().unwrap();
    let mut avatar = replay.avatar.clone();
    let find = |name: &str| avatar.model.physbones.iter().position(|p| p.parameter.as_deref() == Some(name)).unwrap();
    let (chain, other) = (find("Grip4"), find("Grip2"));
    let pb = avatar_core::physbones::PhysBones::new(&avatar).unwrap();
    let (tip, node) = (pb.bones(chain).last().unwrap(), pb.bones(other).last().unwrap());
    let at = &frame.nodes[node];
    let beside = frame.nodes[tip].translation + glam::Vec3::X * 0.02;
    let position = (at.rotation.inverse() * (beside - at.translation) / at.scale).to_array();
    avatar.model.colliders.push(Collider {
        node: NodeIndex(node as u32),
        root: None,
        shape: ColliderShape::Sphere { radius: 0.05 / at.scale.x.abs(), inside_bounds: false },
        position,
        rotation: [0.0, 0.0, 0.0, 1.0],
        bones_as_spheres: false,
    });
    avatar.model.physbones[chain].colliders = vec![ColliderIndex(avatar.model.colliders.len() as u32 - 1)];
    (avatar, chain, node, frame)
}

/// How far, in radians, the chain's first bone stands from `from` after `steps` steps at `frame`.
fn turned(pb: &mut avatar_core::physbones::PhysBones, chain: usize, frame: &avatar_core::physbones::Frame, steps: usize, from: glam::Quat) -> f32 {
    for _ in 0..steps {
        pb.advance(avatar_core::physbones::STEP, frame.clone());
    }
    pb.local(chain)[0].rotation.angle_between(from)
}

#[test]
fn a_collider_placed_on_another_object_pushes_while_its_own_is_active() {
    let (mut avatar, chain, placed, frame) = sphere_over_a_tip();
    let rest = frame.locals[avatar.model.physbones[chain].root.0 as usize].rotation;
    let parent = avatar_core::physbones::Nodes::read(&avatar).unwrap().parent;
    let above = |n: usize| std::iter::successors(Some(n), |&p| parent[p]);
    let needed: Vec<usize> = above(placed).chain(above(avatar.model.physbones[chain].node.0 as usize)).collect();
    let own = (0..parent.len()).find(|&n| !needed.contains(&n) && parent[n].is_some_and(|p| !needed.contains(&p))).unwrap();
    let collider = avatar.model.colliders.last_mut().unwrap();
    (collider.node, collider.root) = (avatar_core::model::NodeIndex(own as u32), Some(avatar_core::model::NodeIndex(placed as u32)));
    let push = |off: &[usize]| {
        let mut frame = frame.clone();
        off.iter().for_each(|&n| frame.active[n] = false);
        turned(&mut avatar_core::physbones::PhysBones::new(&avatar).unwrap(), chain, &frame, 30, rest)
    };
    let pushed = push(&[]);
    assert_eq!(push(&[placed, parent[placed].unwrap()]), pushed, "what it is placed on off");
    for off in [own, parent[own].unwrap()] {
        assert!(pushed - push(&[off]) > 0.02, "its own object or that object's parent off");
    }
}

/// Dropping its parent by 0.6 of a bone's length along it leaves 0.4 of it, so a swing kept from one step more than
/// doubles in the next. A bone that has swung and come back is put on its rest direction, and each step's small move
/// across it does not take it off; the larger move about the axis its limit locks does not count.
#[test]
fn a_bone_back_at_rest_stays_under_a_parent_dropping_along_it() {
    use avatar_core::model::{Curved, IntegrationType, Limit, LimitRotation};
    use avatar_core::physbones::{PhysBones, STEP};
    let (mut avatar, chain, _, mut frame) = sphere_over_a_tip();
    let still = |value| Curved { value, curve: None };
    let pb = &mut avatar.model.physbones[chain];
    pb.colliders.clear();
    pb.integration_type = IntegrationType::Simplified;
    (pb.pull, pb.spring, pb.gravity) = (still(0.08), still(0.0), still(0.0));
    pb.limit = Limit::Polar { max_angle_x: still(0.0), max_angle_z: still(90.0), rotation: LimitRotation { value: [0.0; 3], x_curve: None, y_curve: None, z_curve: None } };
    let mut pb = PhysBones::new(&avatar).unwrap();
    let bones: Vec<usize> = pb.bones(chain).collect();
    let along = frame.nodes[bones[1]].translation - frame.nodes[bones[0]].translation;
    let axes = frame.nodes[bones[0]].rotation * glam::Quat::from_rotation_arc(glam::Vec3::Y, frame.locals[bones[1]].translation.normalize());
    let (free, locked) = (axes * glam::Vec3::X * along.length(), axes * glam::Vec3::Z * along.length());
    let rest = frame.locals[bones[0]].rotation;
    pb.advance(STEP, frame.clone());
    frame.root.translation += free * 0.5;
    assert!(turned(&mut pb, chain, &frame, 1, rest) > 0.1);
    assert!(turned(&mut pb, chain, &frame, 100, rest) < 1e-3);
    for step in 0..40 {
        frame.root.translation += along * 0.6 + locked * 0.2 + free * 2e-4;
        let off = turned(&mut pb, chain, &frame, 1, rest);
        assert!(off < 1e-3, "{off} rad off rest at step {step}");
    }
}

#[test]
fn a_chain_started_again_rests_where_it_was_held() {
    use avatar_core::physbones::{PhysBones, STEP};
    let (avatar, chain, node, frame) = sphere_over_a_tip();
    let rest = frame.locals[avatar.model.physbones[chain].root.0 as usize].rotation;
    for (stopped_for, started_after) in [(2.0 * STEP, STEP), (1.0 / 45.0, 1.0 / 45.0), (2.0 * STEP, 0.3), (0.3, STEP)] {
        let mut frame = frame.clone();
        let mut pb = PhysBones::new(&avatar).unwrap();
        turned(&mut pb, chain, &frame, 30, rest);
        let held = pb.local(chain);
        frame.active[node] = false;
        frame.enabled[chain] = false;
        pb.advance(stopped_for, frame.clone());
        let bones: Vec<usize> = pb.bones(chain).collect();
        bones.iter().zip(&held).for_each(|(&n, l)| frame.locals[n] = *l);
        frame.enabled[chain] = true;
        pb.advance(started_after, frame.clone());
        let from_held = turned(&mut pb, chain, &frame, 120, held[0].rotation);
        let from_rest = held[0].rotation.angle_between(rest);
        assert!(from_held < from_rest * 0.25, "stopped for {stopped_for} s, started after {started_after} s: {from_held} from the held pose, which stands {from_rest} from the file's");
    }
}
