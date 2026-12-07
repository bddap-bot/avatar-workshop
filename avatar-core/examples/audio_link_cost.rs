//! Measures one AudioLink step: prints the median time of 500 steps at 90 Hz over noise.
//!
//! usage: audio_link_cost

use std::time::Instant;

use avatar_core::audio_link::{AudioLink, SAMPLES};

fn main() {
    let mut state = 0x9e37_79b9u32;
    let mut noise = || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state as f32 / u32::MAX as f32 - 0.5
    };
    let signal: Vec<[f32; 2]> = (0..SAMPLES + 600 * 534).map(|_| [noise(), noise()]).collect();
    let mut link = AudioLink::default();
    let mut times: Vec<f64> = (0..600)
        .map(|frame| {
            let window: &[[f32; 2]; SAMPLES] = signal[frame * 533..][..SAMPLES].try_into().unwrap();
            let start = Instant::now();
            link.step(1.0 / 90.0, window);
            std::hint::black_box(link.texture());
            start.elapsed().as_secs_f64()
        })
        .skip(100)
        .collect();
    times.sort_by(f64::total_cmp);
    println!("median step {:.1} µs over {} steps", times[times.len() / 2] * 1e6, times.len());
}
