//! Small, allocation-free math helpers. Parameter values arrive as `&[f32]` of length 1 (constant
//! over the block) or of the block's length.

/// Decibels → linear amplitude. −∞ dB → 0.
pub fn db_to_gain(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}

/// Rounds to the nearest integer (ties towards +∞).
#[inline]
pub fn round_half_up(x: f64) -> f64 {
    (x + 0.5).floor()
}

/// `x.sin()` within 1e-9 (−180 dB), several times faster: a polynomial on the nearest half turn.
/// For |x| up to a few thousand.
#[inline]
pub fn fast_sin(x: f64) -> f64 {
    let n = (x * std::f64::consts::FRAC_1_PI).round_ties_even();
    let r = x - n * std::f64::consts::PI;
    let r2 = r * r;
    // Taylor up to r¹³; every other half turn is upside down.
    let p = 1.0 / 6_227_020_800.0;
    let p = p * r2 - 1.0 / 39_916_800.0;
    let p = p * r2 + 1.0 / 362_880.0;
    let p = p * r2 - 1.0 / 5040.0;
    let p = p * r2 + 1.0 / 120.0;
    let p = p * r2 - 1.0 / 6.0;
    let y = r + r * r2 * p;
    let odd = n - 2.0 * (n * 0.5).floor();
    y - 2.0 * odd * y
}

/// A count from a parameter: `round_half_up(x)` limited to `lo…hi` (NaN gives 0).
#[inline]
pub fn round_count(x: f64, lo: usize, hi: usize) -> usize {
    if x.is_nan() {
        return 0;
    }
    clamp(round_half_up(x), lo as f64, hi as f64) as usize
}

/// `x` limited to `lo…hi` (NaN stays NaN).
pub fn clamp(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

/// One-pole smoothing coefficient for a time constant in seconds: `y += (target - y) * coef`
/// reaches ~63 % of a step after `seconds`.
pub fn smoothing_coef(seconds: f64, sample_rate: f64) -> f64 {
    if seconds <= 0.0 {
        return 1.0;
    }
    1.0 - (-1.0 / (seconds * sample_rate)).exp()
}

/// Sample `i` of a parameter array (length 1 when constant over the block).
#[inline]
pub fn param_at(values: &[f32], i: usize) -> f64 {
    f64::from(if values.len() > 1 {
        values[i]
    } else {
        values[0]
    })
}
