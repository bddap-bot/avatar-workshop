//! The sRGB transfer function, and an sRGB texture's mip levels as Unity builds them.

pub fn decode(c: f32) -> f32 {
    if c <= 0.04045 { c / 12.92 } else { libm::powf((c + 0.055) / 1.055, 2.4) }
}

pub fn encode(l: f32) -> f32 {
    if l <= 0.003_130_8 { 12.92 * l } else { 1.055 * libm::powf(l, 1.0 / 2.4) - 0.055 }
}

fn byte(c: f32) -> u8 {
    (c.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// The mip chain of a `width` × `height` texture of 8-bit RGB (`channels` 3) or RGBA (4) texels, sRGB-encoded,
/// row by row, as Godot lays out an image's levels: the base level as given, then each level half the size of the
/// one before (an odd texel past the last pair dropped), down to one texel. Each texel is the box average of the
/// texels it covers in the level before, its colour in linear light and its alpha as stored, taken before either
/// level is rounded to 8 bits.
pub fn mip_chain(width: usize, height: usize, channels: usize, base: &[u8]) -> Vec<u8> {
    assert!(matches!(channels, 3 | 4) && base.len() == width * height * channels && width > 0 && height > 0);
    let mut out = base.to_vec();
    let mut level: Vec<f32> = base.iter().enumerate().map(|(i, &v)| if i % channels == 3 { v as f32 / 255.0 } else { decode(v as f32 / 255.0) }).collect();
    let (mut w, mut h) = (width, height);
    while w > 1 || h > 1 {
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let mut next = vec![0.0; nw * nh * channels];
        for y in 0..nh {
            for x in 0..nw {
                for c in 0..channels {
                    let at = |sx: usize, sy: usize| level[(sy.min(h - 1) * w + sx.min(w - 1)) * channels + c];
                    next[(y * nw + x) * channels + c] =
                        (at(2 * x, 2 * y) + at(2 * x + 1, 2 * y) + at(2 * x, 2 * y + 1) + at(2 * x + 1, 2 * y + 1)) / 4.0;
                }
            }
        }
        out.extend(next.iter().enumerate().map(|(i, &v)| byte(if i % channels == 3 { v } else { encode(v) })));
        (level, w, h) = (next, nw, nh);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_average_linear_light() {
        let base = [255, 0, 0, 255, 0, 255, 0, 0, 0, 0, 255, 255, 255, 255, 255, 0];
        let chain = mip_chain(2, 2, 4, &base);
        assert_eq!(chain.len(), 20);
        assert_eq!(&chain[16..], &[188, 188, 188, 128]);
    }

    /// Every level of an odd, non-square texture of differing texels against the float average of the base texels
    /// each covers, for RGB and RGBA.
    #[test]
    fn every_level_is_the_linear_average_of_the_base_it_covers() {
        for channels in [3, 4] {
            let (w, h) = (12, 5);
            let base: Vec<u8> = (0..w * h * channels).map(|i| ((i * 97 + i / 7 * 31) % 256) as u8).collect();
            let chain = mip_chain(w, h, channels, &base);
            let (mut lw, mut lh, mut at, mut span) = (w, h, 0, (1, 1));
            loop {
                for y in 0..lh {
                    for x in 0..lw {
                        for c in 0..channels {
                            let mut sum = 0.0;
                            for sy in y * span.1..(y + 1) * span.1 {
                                for sx in x * span.0..(x + 1) * span.0 {
                                    let v = base[(sy * w + sx) * channels + c] as f32 / 255.0;
                                    sum += if c == 3 { v } else { decode(v) };
                                }
                            }
                            let mean = sum / (span.0 * span.1) as f32;
                            let want = byte(if c == 3 { mean } else { encode(mean) });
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
    fn every_byte_survives_the_round_trip() {
        assert!((0..=255u8).all(|v| byte(encode(decode(v as f32 / 255.0))) == v));
    }
}
