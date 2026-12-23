//! Band-limited oscillator corrections (PolyBLEP / PolyBLAMP) and the noise generator.
//! Phase is in cycles, 0 ≤ phase < 1; `dt` is the phase increment per sample (f / sample rate).

/// PolyBLEP residual for an upward step of height 2 at phase 0.
/// Add `h / 2 * poly_blep(t, dt)` to correct a step of height `h`.
#[inline]
pub fn poly_blep(t: f64, dt: f64) -> f64 {
    if dt <= 0.0 {
        return 0.0;
    }
    if t < dt {
        let x = t / dt;
        return x + x - x * x - 1.0;
    }
    if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        return x * x + x + x + 1.0;
    }
    0.0
}

/// PolyBLAMP residual (integrated PolyBLEP) for a slope change at phase 0.
/// Add `delta_slope * dt / 2 * poly_blamp(t, dt)` where `delta_slope` is in units per cycle.
#[inline]
pub fn poly_blamp(t: f64, dt: f64) -> f64 {
    if dt <= 0.0 {
        return 0.0;
    }
    if t < dt {
        let x = 1.0 - t / dt;
        return x * x * x / 3.0;
    }
    if t > 1.0 - dt {
        let x = (t - 1.0) / dt + 1.0;
        return x * x * x / 3.0;
    }
    0.0
}

/// xorshift32 step. `state` must be non-zero.
#[inline]
pub fn xorshift32(state: u32) -> u32 {
    let mut x = state;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    x
}

/// Maps a u32 to a float in [−1, 1).
#[inline]
pub fn uint_to_bipolar(x: u32) -> f64 {
    f64::from(x) / 2_147_483_648.0 - 1.0
}
