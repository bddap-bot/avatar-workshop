//! A texture's mip levels as Unity builds them from its import settings.
//!
//! Unity builds each level from the one before held in floating point, neither rounded nor clamped, its colour in
//! linear light for an sRGB texture and its alpha as stored, and rounds each level to the nearest 8-bit step as it
//! stores it, half a step up.

use std::ops::Range;

use crate::model::{ImageMipmaps, MipSettings};
use crate::srgb::{decode, encode};

const DEFAULT: MipSettings = MipSettings { border: false, fade: None, preserve_coverage: None };

/// The mip chain of a `width` × `height` texture of 8-bit RGB (`channels` 3) or RGBA (4) texels, row by row, as
/// Godot lays out an image's levels: the base level as given, then each level half the size of the one before (an
/// odd texel past the last pair dropped), down to one texel; the base alone for `ImageMipmaps::None`. `srgb` names a
/// texture whose colour is sRGB-encoded; `mipmaps` its import's settings, `None` for an export made before them,
/// which Unity's default import (box-filtered levels) stands for. Unity's coverage preservation is not applied.
pub fn chain(width: usize, height: usize, channels: usize, base: &[u8], srgb: bool, mipmaps: Option<&ImageMipmaps>) -> Vec<u8> {
    assert!(matches!(channels, 3 | 4) && base.len() == width * height * channels && width > 0 && height > 0);
    let mut out = base.to_vec();
    let (taps, settings) = match mipmaps {
        Some(ImageMipmaps::None {}) => return out,
        None => (&BOX_TAPS[..], &DEFAULT),
        Some(ImageMipmaps::Box(s)) => (&BOX_TAPS[..], s),
        Some(ImageMipmaps::Kaiser(s)) => (&kaiser_taps()[..], s),
    };
    let colour = |c: usize| srgb && c != 3;
    let plain: [f32; 256] = std::array::from_fn(|v| v as f32 / 255.0);
    let linear = plain.map(decode);
    let stored = Stored { bytes: base, channels: std::array::from_fn(|c| if colour(c) { &linear } else { &plain }) };
    let base = Level { w: width, h: height, channels, texels: stored };
    let mut next = (width > 1 || height > 1).then(|| base.next(taps, settings.border));
    let mut index = 0;
    while let Some(level) = next {
        index += 1;
        let fade = settings.fade.map_or(0.0, |[start, end]| ((index as f32 - start as f32) / (end as f32 - start as f32)).clamp(0.0, 1.0));
        out.extend(level.texels.iter().enumerate().map(|(i, &v)| {
            let c = i % channels;
            let stored = if colour(c) { encode(v.max(0.0)) } else { v }.clamp(0.0, 1.0);
            byte(if c == 3 { stored } else { stored + (0.5 - stored) * fade })
        }));
        next = (level.w > 1 || level.h > 1).then(|| level.next(taps, settings.border));
    }
    out
}

/// The 8-bit step nearest `c`, half a step up: an average of 8-bit values often lies half a step between two, and
/// within float error of it.
fn byte(c: f32) -> u8 {
    (c.clamp(0.0, 1.0) * 255.0 + 0.5 + 1e-4).floor() as u8
}

/// One side of a filter's taps for a level half the size, at the texels 0.5, 1.5, … texel widths from a new texel's
/// centre, mirrored on the other side.
const BOX_TAPS: [f32; 1] = [0.5];

/// The Kaiser-windowed sinc of width 2 and alpha 4 in the new level's texels, which Unity's Kaiser mip filter
/// matches to within one 8-bit step at every level of the textures `tests/mipmaps.rs` reads.
fn kaiser_taps() -> [f32; 4] {
    const WIDTH: f64 = 2.0;
    const ALPHA: f64 = 4.0;
    let at = |x: f64| {
        let sinc = if x == 0.0 { 1.0 } else { (std::f64::consts::PI * x).sin() / (std::f64::consts::PI * x) };
        let t = x / WIDTH;
        sinc * bessel_i0(ALPHA * (1.0 - t * t).max(0.0).sqrt()) / bessel_i0(ALPHA)
    };
    let raw: [f64; 4] = std::array::from_fn(|i| at((i as f64 + 0.5) / 2.0));
    let sum: f64 = raw.iter().sum::<f64>() * 2.0;
    raw.map(|w| (w / sum) as f32)
}

fn bessel_i0(x: f64) -> f64 {
    let (mut sum, mut term, mut k) = (1.0, 1.0, 1.0);
    while term > 1e-17 * sum {
        term *= (x / (2.0 * k)) * (x / (2.0 * k));
        sum += term;
        k += 1.0;
    }
    sum
}

#[derive(Clone, Copy)]
enum Axis {
    X,
    Y,
}

struct Level<T> {
    w: usize,
    h: usize,
    channels: usize,
    texels: T,
}

trait Texels {
    /// Value `i`, of channel `c`.
    fn value(&self, i: usize, c: usize) -> f32;
}

impl Texels for Vec<f32> {
    fn value(&self, i: usize, _c: usize) -> f32 {
        self[i]
    }
}

/// A base level read where it lies, as floats would weigh four times the image: its bytes, and what each byte stands
/// for in each channel.
struct Stored<'a> {
    bytes: &'a [u8],
    channels: [&'a [f32; 256]; 4],
}

impl Texels for Stored<'_> {
    fn value(&self, i: usize, c: usize) -> f32 {
        self.channels[c][self.bytes[i] as usize]
    }
}

impl<T: Texels> Level<T> {
    fn at(&self, x: usize, y: usize, c: usize) -> f32 {
        self.texels.value((y * self.w + x) * self.channels + c, c)
    }

    fn next(&self, taps: &[f32], border: bool) -> Level<Vec<f32>> {
        let mut next = self.down(Axis::Y, taps).down(Axis::X, taps);
        if border && self.w > 1 && self.h > 1 {
            for (row, from) in [(0, 0), (next.h - 1, self.h - 1)] {
                let edge = self.part(0..self.w, from..from + 1).down(Axis::X, &BOX_TAPS);
                next.put(&edge, 0, row);
            }
            for (column, from) in [(0, 0), (next.w - 1, self.w - 1)] {
                let edge = self.part(from..from + 1, 0..self.h).down(Axis::Y, &BOX_TAPS);
                next.put(&edge, column, 0);
            }
        }
        next
    }

    /// Half the size along `axis` (one texel stays one), each new texel the taps' weighted sum of the texels around
    /// its centre, an index past either end reflected back into the level as Unity's filters read it.
    fn down(&self, axis: Axis, taps: &[f32]) -> Level<Vec<f32>> {
        let n = match axis {
            Axis::X => self.w,
            Axis::Y => self.h,
        };
        if n == 1 {
            return self.part(0..self.w, 0..self.h);
        }
        let m = n / 2;
        let (w, h) = match axis {
            Axis::X => (m, self.h),
            Axis::Y => (self.w, m),
        };
        let reflect = |i: isize| {
            let i = i.rem_euclid(2 * n as isize) as usize;
            if i >= n { 2 * n - 1 - i } else { i }
        };
        let mut texels = vec![0.0; w * h * self.channels];
        for y in 0..h {
            for x in 0..w {
                let along = match axis {
                    Axis::X => x,
                    Axis::Y => y,
                } as isize;
                for c in 0..self.channels {
                    let mut sum = 0.0;
                    for (t, weight) in taps.iter().enumerate() {
                        for source in [2 * along - t as isize, 2 * along + 1 + t as isize] {
                            let s = reflect(source);
                            sum += weight * match axis {
                                Axis::X => self.at(s, y, c),
                                Axis::Y => self.at(x, s, c),
                            };
                        }
                    }
                    texels[(y * w + x) * self.channels + c] = sum;
                }
            }
        }
        Level { w, h, channels: self.channels, texels }
    }

    fn part(&self, xs: Range<usize>, ys: Range<usize>) -> Level<Vec<f32>> {
        let mut texels = Vec::with_capacity(xs.len() * ys.len() * self.channels);
        for y in ys.clone() {
            for x in xs.clone() {
                texels.extend((0..self.channels).map(|c| self.at(x, y, c)));
            }
        }
        Level { w: xs.len(), h: ys.len(), channels: self.channels, texels }
    }
}

impl Level<Vec<f32>> {
    fn put(&mut self, part: &Level<Vec<f32>>, x: usize, y: usize) {
        for py in 0..part.h {
            for px in 0..part.w {
                let at = ((y + py) * self.w + x + px) * self.channels;
                let from = (py * part.w + px) * self.channels;
                self.texels[at..at + self.channels].copy_from_slice(&part.texels[from..from + self.channels]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_average_linear_light() {
        let base = [255, 0, 0, 255, 0, 255, 0, 0, 0, 0, 255, 255, 255, 255, 255, 0];
        let chain = chain(2, 2, 4, &base, true, None);
        assert_eq!(chain.len(), 20);
        assert_eq!(&chain[16..], &[188, 188, 188, 128]);
    }

    /// Every box level of an odd, non-square texture, and of ones a texel wide and high, of differing texels against the float average of the base
    /// texels each covers, for RGB and RGBA, sRGB and linear.
    #[test]
    fn every_box_level_is_the_average_of_the_base_it_covers() {
        for ((w, h), channels, srgb) in [((12, 5), 3, true), ((12, 5), 4, true), ((12, 5), 4, false), ((1, 4), 3, false), ((4, 1), 3, false)] {
            let base: Vec<u8> = (0..w * h * channels).map(|i| ((i * 97 + i / 7 * 31) % 256) as u8).collect();
            let chain = chain(w, h, channels, &base, srgb, None);
            let (mut lw, mut lh, mut at, mut span) = (w, h, 0, (1, 1));
            loop {
                for y in 0..lh {
                    for x in 0..lw {
                        for c in 0..channels {
                            let linear = srgb && c != 3;
                            let mut sum = 0.0;
                            for sy in y * span.1..(y + 1) * span.1 {
                                for sx in x * span.0..(x + 1) * span.0 {
                                    let v = base[(sy * w + sx) * channels + c] as f32 / 255.0;
                                    sum += if linear { decode(v) } else { v };
                                }
                            }
                            let mean = sum / (span.0 * span.1) as f32;
                            let want = byte(if linear { encode(mean) } else { mean });
                            let got = chain[at + (y * lw + x) * channels + c];
                            assert!(got.abs_diff(want) <= 1, "{channels} channels, {lw}x{lh} texel ({x}, {y}) channel {c}: {got}, want {want}");
                        }
                    }
                }
                at += lw * lh * channels;
                if lw == 1 && lh == 1 {
                    break;
                }
                span = (if lw > 1 { span.0 * 2 } else { span.0 }, if lh > 1 { span.1 * 2 } else { span.1 });
                (lw, lh) = ((lw / 2).max(1), (lh / 2).max(1));
            }
            assert_eq!(at, chain.len());
        }
    }

    #[test]
    fn kaiser_taps_sum_to_one() {
        let taps = kaiser_taps();
        assert!((taps.iter().sum::<f32>() * 2.0 - 1.0).abs() < 1e-6);
        assert!(taps[2] < 0.0 && taps[3] < 0.0);
    }

    #[test]
    fn no_mipmaps_keeps_the_base_alone() {
        let base = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];
        assert_eq!(chain(2, 2, 3, &base, true, Some(&ImageMipmaps::None {})), base);
    }
}
