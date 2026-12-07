//! AudioLink's analysis of what plays (llealloo/audiolink 6bd3938d, MIT; its notice is
//! `addons/avatar_workshop/LICENSE-AudioLink`), pass for pass as its render texture computes it, for shaders made to
//! read the `_AudioTexture` a VRChat world publishes. Every pass reads the texture of the frame before, as AudioLink's
//! double-buffered texture does, with its controller's defaults: gain and EQ 1, fade length 0.25, fade falloff 0.75,
//! crossovers 0, 0.25, 0.5 and 0.75, thresholds 0.45, autogain on at derate 0.1, source volume 1.

pub mod poiyomi;

use crate::lerp;

pub const WIDTH: usize = 128;
pub const HEIGHT: usize = 32;
pub const TEXELS: usize = WIDTH * HEIGHT;
/// The stereo samples at [`RATE`] a step hears, oldest first.
pub const SAMPLES: usize = 4092;
pub const RATE: u32 = 48000;

/// AudioLink's texture coordinates of what this analysis writes, `(column, row)`.
pub const BANDS: (usize, usize) = (0, 0);
pub const SPECTRUM: (usize, usize) = (0, 4);
pub const WAVEFORM: (usize, usize) = (0, 6);
pub const VU: (usize, usize) = (8, 22);
pub const AUTOGAIN: (usize, usize) = (11, 22);
pub const HISTORY_TIMING: (usize, usize) = (4, 23);
pub const FILTERED: (usize, usize) = (0, 28);

const WAVE: usize = SAMPLES / 2;
/// The 24 kHz samples the spectrum reads.
const SPAN: usize = 3069 / 2;
const BINS: usize = 240;
const VU_SAMPLES: usize = 1024;
const GAIN: f32 = 1.0;
const FADE_LENGTH: f32 = 0.25;
const FADE_EXP_FALLOFF: f32 = 0.75;
const CROSSOVERS: [f32; 4] = [0.0, 0.25, 0.5, 0.75];
const THRESHOLDS: [f32; 4] = [0.45; 4];
const AUTOGAIN_DERATE: f32 = 0.1;
const SOURCE_VOLUME: f32 = 1.0;
const LOG_ATTENUATION: f32 = 0.68;
const CONTRAST_SLOPE: f32 = 0.63;
const CONTRAST_OFFSET: f32 = 0.62;
const WAVE_CLAMP: f32 = 2.0;
const HISTORY_RATE: f32 = 90.0;

const TREBLE_CORRECTION: [f32; BINS] = [
    0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
    0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
    0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.001, 0.002, 0.003, 0.004, 0.005, 0.006, 0.008, 0.01,
    0.012, 0.014, 0.017, 0.02, 0.022, 0.025, 0.029, 0.032, 0.036, 0.04, 0.044, 0.048, 0.053, 0.057, 0.062, 0.067, 0.072, 0.078, 0.083, 0.089,
    0.095, 0.101, 0.107, 0.114, 0.121, 0.128, 0.135, 0.142, 0.149, 0.157, 0.164, 0.172, 0.18, 0.188, 0.196, 0.205, 0.213, 0.222, 0.23, 0.239,
    0.248, 0.257, 0.266, 0.276, 0.285, 0.294, 0.304, 0.313, 0.323, 0.333, 0.342, 0.352, 0.362, 0.372, 0.381, 0.391, 0.401, 0.411, 0.421, 0.431,
    0.441, 0.451, 0.46, 0.47, 0.48, 0.49, 0.499, 0.509, 0.519, 0.528, 0.538, 0.547, 0.556, 0.565, 0.575, 0.584, 0.593, 0.601, 0.61, 0.619,
    0.627, 0.636, 0.644, 0.652, 0.66, 0.668, 0.676, 0.684, 0.691, 0.699, 0.706, 0.713, 0.72, 0.727, 0.734, 0.741, 0.747, 0.754, 0.76, 0.766,
    0.772, 0.778, 0.784, 0.79, 0.795, 0.801, 0.806, 0.811, 0.816, 0.821, 0.826, 0.831, 0.835, 0.84, 0.844, 0.848, 0.853, 0.857, 0.861, 0.864,
    0.868, 0.872, 0.875, 0.879, 0.882, 0.885, 0.888, 0.891, 0.894, 0.897, 0.899, 0.902, 0.904, 0.906, 0.909, 0.911, 0.913, 0.914, 0.916, 0.918,
    0.919, 0.921, 0.922, 0.924, 0.925, 0.926, 0.927, 0.928, 0.928, 0.929, 0.929, 0.93, 0.93, 0.93, 0.931, 0.931, 0.93, 0.93, 0.93, 0.93,
    0.929, 0.929, 0.928, 0.927, 0.926, 0.925, 0.924, 0.923, 0.922, 0.92, 0.919, 0.917, 0.915, 0.913, 0.911, 0.909, 0.907, 0.905, 0.903, 0.9
];

/// HLSL's `saturate`, which reads NaN as 0, as the log attenuation gives for a band too loud for it.
fn saturate(value: f32) -> f32 {
    if value > 0.0 {
        value.min(1.0)
    } else {
        0.0
    }
}

/// One bin's triangle window times its sine and cosine over the samples where the window is nonzero, and what
/// scales the magnitude they measure. At bass and treble EQ 1 the EQ'd spectrum the bands average is the filtered one.
struct Bin {
    start: usize,
    sine: Vec<f32>,
    cosine: Vec<f32>,
    scale: f32,
}

fn bins() -> &'static [Bin] {
    static TABLE: std::sync::OnceLock<Vec<Bin>> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        use std::f64::consts::TAU;
        (0..BINS)
            .map(|note| {
                let step = libm::pow(2.0, note as f64 / 24.0) * 13.75 / RATE as f64 * TAU * 2.0;
                let half = 4.0 / (step / TAU);
                let window = |at: usize| (half - (at as f64 - (SPAN as f64 - half)).abs()).max(0.0);
                let start = (0..SPAN).find(|&at| window(at) > 0.0).unwrap_or(SPAN);
                let total: f64 = (start..SPAN).map(window).sum();
                let phase = |at: usize| -step * 3069.0 / 2.0 + step * at as f64;
                Bin {
                    start,
                    sine: (start..SPAN).map(|at| (libm::sin(phase(at)) * window(at)) as f32).collect(),
                    cosine: (start..SPAN).map(|at| (libm::cos(phase(at)) * window(at)) as f32).collect(),
                    scale: (2.5 / total * GAIN as f64 * (TREBLE_CORRECTION[note] as f64 * 5.0 + 1.0)) as f32,
                }
            })
            .collect()
    })
}

fn band_edges() -> [(usize, usize); 4] {
    let floor = 0.123 * BINS as f32;
    let remap = |at: f32| (floor + at * (BINS as f32 - floor)) as usize;
    std::array::from_fn(|band| (remap(CROSSOVERS[band]), if band == 3 { BINS } else { remap(CROSSOVERS[band + 1]) }))
}

/// Summed in eight lanes, an order the compiler may vectorize.
fn dot(a: &[f32], b: &[f32]) -> f32 {
    let mut lanes = [0.0f32; 8];
    for (a, b) in a.chunks_exact(8).zip(b.chunks_exact(8)) {
        for lane in 0..8 {
            lanes[lane] += a[lane] * b[lane];
        }
    }
    let rest = a.len() / 8 * 8;
    lanes.iter().sum::<f32>() + a[rest..].iter().zip(&b[rest..]).map(|(a, b)| a * b).sum::<f32>()
}

fn at((column, row): (usize, usize)) -> usize {
    row * WIDTH + column
}

/// AudioLink's texture and what its other channels hold between frames. The texture is each texel's first channel
/// (red), row by row from row 0, [`WIDTH`] by [`HEIGHT`]: the four bands, newest in column 0 and their history to the
/// right, the spectrum, the 24 kHz waveform, the VU, the autogain, the history timing and the filtered bands, at the
/// coordinates the constants above name. The rest of the texture stays 0.
#[derive(Clone)]
pub struct AudioLink {
    texture: Box<[f32; TEXELS]>,
    /// The filtered spectrum, the spectrum's blue channel.
    filtered_spectrum: [f32; BINS],
    /// Left minus right at 24 kHz, the waveform's alpha channel, as far as the VU reads it.
    difference: [f32; VU_SAMPLES],
}

impl Default for AudioLink {
    fn default() -> Self {
        AudioLink { texture: Box::new([0.0; TEXELS]), filtered_spectrum: [0.0; BINS], difference: [0.0; VU_SAMPLES] }
    }
}

impl AudioLink {
    /// Steps once per rendered frame, `delta` seconds after the last, hearing `samples`: the newest left and right
    /// samples at [`RATE`], oldest first, of which the newest [`SAMPLES`] count and fewer are preceded by silence. A
    /// mono source passes its channel as both; a source at another rate is resampled to 48 kHz first, since
    /// AudioLink's bins and time constants assume it. A non-finite sample counts as silence and a non-finite or
    /// negative `delta` as 0, since the texture feeds each back into every later frame.
    pub fn step(&mut self, delta: f32, samples: &[[f32; 2]]) {
        let delta = if delta > 0.0 && delta.is_finite() { delta } else { 0.0 };
        let heard = &samples[samples.len().saturating_sub(SAMPLES)..];
        let silence = SAMPLES - heard.len();
        let sample = |at: usize| at.checked_sub(silence).map_or([0.0; 2], |at| heard[at].map(|s| if s.is_finite() { s } else { 0.0 }));
        let previous = &*self.texture;

        let bands: [f32; 4] = {
            let edges = band_edges();
            std::array::from_fn(|band| {
                let (start, end) = edges[band];
                let total: f32 = self.filtered_spectrum[start..end].iter().sum();
                band_value(total / (end - start) as f32, previous[at((0, band))], THRESHOLDS[band])
            })
        };

        let filtered: [[f32; 16]; 4] = {
            let keep = libm::powf(0.55, delta);
            std::array::from_fn(|band| {
                std::array::from_fn(|k| lerp(previous[at((0, band))], previous[at((k, FILTERED.1 + band))], libm::powf(keep, k as f32 + 1.0)))
            })
        };

        let wave = &previous[at(WAVEFORM)..][..WAVE];
        let mut spectrum = [0.0f32; BINS];
        let mut filtered_spectrum = [0.0f32; BINS];
        let delay = lerp(0.3, 0.9, FADE_LENGTH);
        for (bin, b) in bins().iter().enumerate() {
            let heard = &wave[b.start..SPAN];
            spectrum[bin] = libm::hypotf(dot(&b.sine, heard), dot(&b.cosine, heard)) * b.scale;
            filtered_spectrum[bin] = lerp(spectrum[bin], self.filtered_spectrum[bin], delay);
        }

        let (mut total, mut peak) = (0.0f32, 0.0f32);
        for (mono, difference) in wave[..VU_SAMPLES].iter().zip(&self.difference) {
            let left = mono + difference;
            total += left * left;
            peak = peak.max(left.abs());
        }
        let vu = libm::sqrtf(total / VU_SAMPLES as f32);
        let last_autogain = previous[at(AUTOGAIN)];
        let derated = peak * (last_autogain + AUTOGAIN_DERATE);
        let autogain = lerp(derated, last_autogain, if derated > last_autogain { 0.5 } else { 0.995 });

        let gain = 1.0 / SOURCE_VOLUME.clamp(0.001, 1.0) * (1.0 / (last_autogain + AUTOGAIN_DERATE));
        let timing = previous[at(HISTORY_TIMING)] + delta * HISTORY_RATE;
        let roll = libm::floorf(timing);

        let texture = &mut *self.texture;
        for (band, &now) in bands.iter().enumerate() {
            let row = &mut texture[band * WIDTH..][..WIDTH];
            let (last, next) = (row[0], row[1]);
            if roll >= 1.0 {
                let rolled = roll as usize;
                for column in (1..WIDTH).rev() {
                    row[column] = if column > rolled { row[column - rolled] } else { lerp(last, next, (column - 1) as f32 / roll) };
                }
            }
            row[0] = now;
        }
        for (band, values) in filtered.iter().enumerate() {
            texture[at((0, FILTERED.1 + band))..][..16].copy_from_slice(values);
        }
        texture[at(SPECTRUM)..][..BINS].copy_from_slice(&spectrum);
        texture[at(VU)] = vu;
        texture[at(AUTOGAIN)] = autogain;
        texture[at(HISTORY_TIMING)] = timing - roll;
        let wave = &mut texture[at(WAVEFORM)..][..WAVE];
        for frame in 0..WAVE {
            let ([l0, r0], [l1, r1]) = (sample(2 * frame), sample(2 * frame + 1));
            wave[frame] = ((l0 + r0 + l1 + r1) / 4.0 * gain).clamp(-WAVE_CLAMP, WAVE_CLAMP);
            if frame < VU_SAMPLES {
                self.difference[frame] = ((l0 - r0 + l1 - r1) / 4.0 * gain).clamp(-WAVE_CLAMP, WAVE_CLAMP);
            }
        }
        self.filtered_spectrum = filtered_spectrum;
    }

    /// The texture after the last step, as [`AudioLink`] describes it.
    pub fn texture(&self) -> &[f32; TEXELS] {
        &self.texture
    }
}

/// A band's newest value from its averaged spectrum and its last value: log attenuation, contrast, then the fade.
fn band_value(magnitude: f32, last: f32, threshold: f32) -> f32 {
    let attenuation = libm::logf(1.1) / libm::logf(1.1 + libm::powf(LOG_ATTENUATION, 4.0) * (1.0 - magnitude));
    let magnitude = saturate(magnitude * attenuation) / libm::powf(threshold, 2.0);
    let slope = libm::tanf(1.57 * CONTRAST_SLOPE);
    let magnitude = saturate(magnitude * slope + magnitude + CONTRAST_OFFSET * slope - slope);
    let last = last - -libm::powf(FADE_LENGTH - 1.0, 3.0);
    let last = saturate(last * (1.0 + libm::powf(last - 1.0, 4.0) * FADE_EXP_FALLOFF - FADE_EXP_FALLOFF));
    last.max(magnitude)
}

#[cfg(test)]
mod tests {
    use super::band_value;

    #[test]
    fn a_band_too_loud_for_the_log_attenuation_reads_as_silence_as_in_hlsl() {
        assert_eq!(band_value(2.0, 0.0, 0.45), 0.0);
        assert_eq!(band_value(8.0, 0.0, 0.45), 0.0);
        assert_eq!(band_value(1.0, 0.0, 0.45), 1.0);
    }
}
