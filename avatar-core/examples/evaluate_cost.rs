//! Measures the core's frame evaluation cost under a recording's script.
//!
//! usage: evaluate_cost RECORDING AVATAR.glb [--frames N] [--pace HZ] [--evict MB]
//!
//! Replays RECORDING as `run` does and prints the mean, p95 and max time of each frame's evaluation in milliseconds.
//! `--pace` sleeps until the next tick between frames, as a runtime evaluating once per display frame does; `--evict`
//! sweeps a buffer of that size between frames, so each frame finds the caches cold.

#[path = "../tests/reference/mod.rs"]
mod reference;

use std::time::{Duration, Instant};

fn main() {
    reference::names();
    let args = reference::args();
    let flag = |name: &str| args.iter().position(|a| a == name).map(|i| args[i + 1].parse::<f64>().unwrap());
    let frames = flag("--frames").map_or(usize::MAX, |n| n as usize);
    let tick = flag("--pace").map(|hz| Duration::from_secs_f64(1.0 / hz));
    let mut sweep = vec![0u8; flag("--evict").map_or(0, |mb| (mb * 1e6) as usize)];
    let avatar = avatar_core::read(&std::fs::read(&args[2]).unwrap()).unwrap();
    let (mut replay, mut evaluator) = reference::run::replay(&avatar, std::path::Path::new(&args[1]));
    let mut ms = Vec::new();
    let mut next = Instant::now();
    for _ in 0..frames {
        if let Some(tick) = tick {
            // A frame that overran starts the next tick from now rather than catching up back to back.
            next = (next + tick).max(Instant::now());
            std::thread::sleep(next.saturating_duration_since(Instant::now()));
        }
        for i in (0..sweep.len()).step_by(64) {
            sweep[i] = sweep[i].wrapping_add(1);
        }
        std::hint::black_box(&mut sweep);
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
