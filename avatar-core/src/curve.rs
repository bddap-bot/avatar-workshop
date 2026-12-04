use crate::model::{AnimationCurve, Keyframe, WeightedMode};

const DEFAULT_WEIGHT: f32 = 1.0 / 3.0;

impl AnimationCurve {
    /// Unity's evaluation, clamped to the first and last keys.
    pub fn evaluate(&self, time: f32) -> f32 {
        let keys = &self.keys;
        let Some(first) = keys.first() else { return 0.0 };
        if keys.len() == 1 || time <= first.time {
            return first.value;
        }
        let last = &keys[keys.len() - 1];
        if time >= last.time {
            return last.value;
        }
        let i = keys.partition_point(|k| k.time <= time).max(1);
        segment(&keys[i - 1], &keys[i], time)
    }

    /// Whether [`evaluate`](Self::evaluate) gives the same bits at every time: one finite value, and between keys
    /// either a step or a flat unweighted segment, whose Hermite terms vanish exactly unless the span's inverse cube
    /// overflows, but turn a negative zero positive.
    pub fn still(&self) -> bool {
        self.keys.windows(2).all(|w| {
            let (a, b) = (&w[0], &w[1]);
            let stepped = b.time <= a.time || !a.out_tangent.is_finite() || !b.in_tangent.is_finite();
            let weighted = matches!(a.weighted_mode, WeightedMode::Out | WeightedMode::Both) || matches!(b.weighted_mode, WeightedMode::In | WeightedMode::Both);
            let inv = 1.0 / (b.time - a.time);
            let flat = !weighted && a.out_tangent == 0.0 && b.in_tangent == 0.0 && a.value.to_bits() != (-0.0f32).to_bits() && inv != 0.0 && (inv * inv * inv).is_finite();
            a.value.is_finite() && a.value.to_bits() == b.value.to_bits() && (stepped || flat)
        })
    }

    /// Whether every key's tangents are finite: a stepped key keeps a curve off the frames.
    pub fn smooth(&self) -> bool {
        self.keys.iter().all(|k| k.in_tangent.is_finite() && k.out_tangent.is_finite())
    }

    /// The curve's value on each frame of `rate` from 0 to `length`, and the straight line between neighbouring frames.
    pub fn framed(&self, rate: f32, length: f32) -> AnimationCurve {
        if self.keys.len() < 2 || rate <= 0.0 || length <= 0.0 {
            return self.clone();
        }
        let frames = (length * rate - 1e-3).ceil().max(1.0) as usize;
        let times: Vec<f32> = (0..frames).map(|i| i as f32 / rate).chain([length]).collect();
        let values: Vec<f32> = times.iter().map(|&t| self.evaluate(t)).collect();
        let slope = |i: usize| (values[i + 1] - values[i]) / (times[i + 1] - times[i]);
        let keys = (0..times.len())
            .map(|i| Keyframe {
                time: times[i],
                value: values[i],
                in_tangent: if i == 0 { 0.0 } else { slope(i - 1) },
                out_tangent: if i + 1 == times.len() { 0.0 } else { slope(i) },
                in_weight: DEFAULT_WEIGHT,
                out_weight: DEFAULT_WEIGHT,
                weighted_mode: WeightedMode::None,
            })
            .collect();
        AnimationCurve { keys }
    }
}

/// Whether no two of `times` lie less than a frame of `rate` apart, which decides whether a clip without high-quality
/// curves samples a curve on its frames: keyed every second or third frame 0.37 of a frame off the grid it does, and
/// keyed every frame that far off, its last inner key 0.63 of a frame before its end key, it stays Hermite. Equal times
/// are one key; two keys a millionth of a frame apart keep the curve Hermite (corpus 4 to 6).
pub fn frame_spaced(mut times: Vec<f32>, rate: f32) -> bool {
    times.sort_by(f32::total_cmp);
    rate > 0.0
        && times.windows(2).all(|w| {
            let gap = (w[1] - w[0]) * rate;
            gap == 0.0 || gap > 1.0 - 1e-3
        })
}

/// The time Unity samples a clip's curves at, `seconds` into it, which differs from `seconds` by an ulp on most
/// lengths. A clip's curves are evaluated at it, never at `seconds`.
pub fn clip_time(seconds: f32, length: f32, looping: bool) -> f32 {
    if length <= 0.0 {
        return 0.0;
    }
    let q = seconds / length;
    let q = if (q as f64) * (length as f64) < seconds as f64 { q.next_up() } else { q };
    let q = if looping { q - q.floor() } else { q.clamp(0.0, 1.0) };
    q * length
}

fn segment(a: &Keyframe, b: &Keyframe, time: f32) -> f32 {
    let span = b.time - a.time;
    if span <= 0.0 || !a.out_tangent.is_finite() || !b.in_tangent.is_finite() {
        return a.value;
    }
    let out_weighted = matches!(a.weighted_mode, WeightedMode::Out | WeightedMode::Both);
    let in_weighted = matches!(b.weighted_mode, WeightedMode::In | WeightedMode::Both);
    let s = (time - a.time) / span;
    if !out_weighted && !in_weighted {
        let dy = b.value - a.value;
        // Unity's operation order, which a division by span * span changes in the last bit.
        let inv = 1.0 / span;
        let inv2 = inv * inv;
        let (d1, d2) = (a.out_tangent * span, b.in_tangent * span);
        let c0 = (d1 + d2 - dy - dy) * inv2 * inv;
        let c1 = (dy + dy + dy - d1 - d1 - d2) * inv2;
        let (c2, c3) = (a.out_tangent, a.value);
        let x = time - a.time;
        return x * (x * (x * c0 + c1) + c2) + c3;
    }
    let w0 = if out_weighted { a.out_weight } else { DEFAULT_WEIGHT };
    let w1 = if in_weighted { b.in_weight } else { DEFAULT_WEIGHT };
    let (x1, x2) = (w0, 1.0 - w1);
    let (y0, y1) = (a.value, a.value + a.out_tangent * span * w0);
    let (y2, y3) = (b.value - b.in_tangent * span * w1, b.value);
    let bezier = |p0: f32, p1: f32, p2: f32, p3: f32, u: f32| {
        let v = 1.0 - u;
        v * v * v * p0 + 3.0 * v * v * u * p1 + 3.0 * v * u * u * p2 + u * u * u * p3
    };
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..32 {
        let mid = 0.5 * (lo + hi);
        if bezier(0.0, x1, x2, 1.0, mid) < s {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    bezier(y0, y1, y2, y3, 0.5 * (lo + hi))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(time: f32, value: f32, slope: f32) -> Keyframe {
        Keyframe {
            time,
            value,
            in_tangent: slope,
            out_tangent: slope,
            in_weight: DEFAULT_WEIGHT,
            out_weight: DEFAULT_WEIGHT,
            weighted_mode: WeightedMode::None,
        }
    }

    #[test]
    fn hermite_linear_stepped_and_weighted() {
        let line = AnimationCurve { keys: vec![key(0.0, 1.0, -0.5), key(1.0, 0.5, -0.5)] };
        for t in [0.0, 0.25, 0.5, 1.0] {
            assert!((line.evaluate(t) - (1.0 - 0.5 * t)).abs() < 1e-6);
        }
        assert_eq!(line.evaluate(-1.0), 1.0);
        assert_eq!(line.evaluate(2.0), 0.5);
        let mut stepped = line.clone();
        stepped.keys[0].out_tangent = f32::INFINITY;
        assert_eq!(stepped.evaluate(0.7), 1.0);
        let mut weighted = line.clone();
        weighted.keys[0].weighted_mode = WeightedMode::Out;
        assert!((weighted.evaluate(0.5) - 0.75).abs() < 1e-4);
        let ease = AnimationCurve { keys: vec![key(0.0, 0.0, 0.0), key(1.0, 1.0, 0.0)] };
        assert!((ease.evaluate(0.5) - 0.5).abs() < 1e-6);
        assert!((ease.evaluate(0.25) - 0.15625).abs() < 1e-6);
    }

    #[test]
    fn framed_is_linear_between_frames() {
        let ease = AnimationCurve { keys: vec![key(0.0, 0.0, 0.0), key(0.05, 1.0, 0.0)] };
        assert!(frame_spaced(ease.keys.iter().map(|k| k.time).collect(), 60.0));
        let framed = ease.framed(60.0, 0.05);
        assert_eq!(framed.keys.iter().map(|k| k.time).collect::<Vec<_>>(), [0.0, 1.0 / 60.0, 2.0 / 60.0, 0.05]);
        for (i, k) in framed.keys.iter().enumerate() {
            assert_eq!(k.value, ease.evaluate(k.time), "frame {i}");
        }
        let first = ease.evaluate(1.0 / 60.0);
        assert!((framed.evaluate(0.5 / 60.0) - 0.5 * first).abs() < 1e-6);
        assert!((framed.evaluate(0.5 / 60.0) - ease.evaluate(0.5 / 60.0)).abs() > 1e-2);
        let off = AnimationCurve { keys: vec![key(0.0, 0.0, 0.0), key(1.37 / 60.0, 1.0, 0.0), key(2.0 / 60.0, 0.0, 0.0), key(0.05, 0.0, 0.0)] };
        assert!(!frame_spaced(off.keys.iter().map(|k| k.time).collect(), 60.0));
        assert!(frame_spaced(vec![0.0, 3.37 / 30.0, 6.37 / 30.0, 0.25], 30.0));
        let mut stepped = ease.clone();
        stepped.keys[0].out_tangent = f32::INFINITY;
        assert!(!stepped.smooth());
    }
}
