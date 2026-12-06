//! Measures the core's frame evaluation cost under a recording's script.
//!
//! usage: evaluate_cost RECORDING AVATAR.glb [--frames N]
//!
//! Replays RECORDING as `run` does and prints the mean, p95 and max time of each frame's evaluation in milliseconds.

#[path = "../tests/reference/mod.rs"]
mod reference;

use std::time::Instant;

fn main() {
    reference::names();
    let args = reference::args();
    let frames = args.iter().position(|a| a == "--frames").map_or(usize::MAX, |i| args[i + 1].parse().unwrap());
    let avatar = avatar_core::read(&std::fs::read(&args[2]).unwrap()).unwrap();
    let mut replay = reference::run::replay(&avatar, std::path::Path::new(&args[1]));
    let mut evaluator = avatar_core::evaluate::Evaluator::new(&avatar).unwrap();
    let mut ms = Vec::new();
    for _ in 0..frames {
        let t = Instant::now();
        if replay.step(&mut evaluator).unwrap().is_none() {
            break;
        }
        ms.push(t.elapsed().as_secs_f64() * 1e3);
    }
    assert!(!ms.is_empty(), "the recording plays no frame");
    let mean = ms.iter().sum::<f64>() / ms.len() as f64;
    ms.sort_by(f64::total_cmp);
    println!("frames {} mean {mean:.3} p95 {:.3} max {:.3} ms", ms.len(), ms[ms.len() * 95 / 100], ms[ms.len() - 1]);
}
