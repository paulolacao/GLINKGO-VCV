//! Gen: a bank of up to 16 always-on generators. The module is
//! `gen_mod` because `gen` is a reserved word in Rust 2024.

use crate::biquad::Biquad;
use crate::channels::{MAX_CHANNELS, unit_channel_weight};
use crate::math::{clamp, db_to_gain, fast_sin, param_at, round_count, smoothing_coef};
use crate::oscillator::{poly_blamp, poly_blep, uint_to_bipolar, xorshift32};
use crate::pitch_grid::{PitchGrid, quantize_hz};
use std::f64::consts::{FRAC_1_SQRT_2, PI, TAU};

/// Most generators in one Gen (a polyphonic cable carries as many).
pub const GEN_MAX: usize = 16;
/// Output level of one generator at 0 dB, leaving headroom for dense patches.
pub const GEN_OUTPUT_LEVEL: f64 = 0.5;
/// Peak self phase modulation (radians) at Sine timbre 100 %, rising linearly from 0 %: 8 crests
/// per cycle at 49 % (as sin(x + 8π · 0.49 · sin x)).
pub const GEN_MAX_PM_INDEX: f64 = 8.0 * PI;
/// Wavefolder drive at Shape 100 % (see [`gen_fold`]): a full-scale sine folds into about eight
/// crests per cycle.
pub const GEN_MAX_FOLD: f64 = 4.0 * PI;
/// Envelope follower: input level (rectified mean) that counts as "fully on".
pub const GEN_FOLLOW_SCALE: f64 = 3.0;
/// Default seed of the start phases and noise.
pub const GEN_SEED: u32 = 0x9e37_79b9;
/// Highest resonance of the noise filter (Noise timbre 100 %).
const NOISE_MAX_Q: f64 = 30.0;
/// The noise's level at Noise gain 100 %: the sine's (RMS of a full-scale sine).
const NOISE_RMS: f64 = FRAC_1_SQRT_2;
/// Highest gain given back to the noise: enough for the narrowest band at the lowest pitch.
const NOISE_MAX_NORM: f64 = 256.0;
/// Filter coefficients are updated every CONTROL samples.
const CONTROL: usize = 32;

const ZERO: &[f32] = &[0.0];

/// Per-sample parameter arrays (length 1 = constant for the block). The global parameters have
/// one array per generator (each generator's own copy of the modulation); Generators and Mix are
/// read from generator 0 only.
#[derive(Debug, Clone, Copy)]
pub struct GenBankParams<'a> {
    pub generators: &'a [f32],
    pub mix: &'a [f32],
    pub gain: [&'a [f32]; GEN_MAX],
    pub spread: [&'a [f32]; GEN_MAX],
    pub ratio: [&'a [f32]; GEN_MAX],
    pub sine_gain: [&'a [f32]; GEN_MAX],
    pub tri_gain: [&'a [f32]; GEN_MAX],
    pub rect_gain: [&'a [f32]; GEN_MAX],
    pub noise_gain: [&'a [f32]; GEN_MAX],
    pub sine_timbre: [&'a [f32]; GEN_MAX],
    pub tri_timbre: [&'a [f32]; GEN_MAX],
    pub rect_timbre: [&'a [f32]; GEN_MAX],
    pub noise_timbre: [&'a [f32]; GEN_MAX],
    pub duck_follow: [&'a [f32]; GEN_MAX],
    pub react: [&'a [f32]; GEN_MAX],
    pub select: [&'a [f32]; GEN_MAX],
    pub shape: [&'a [f32]; GEN_MAX],
    /// Quantize (on at 0.5 and above): the pitch × Ratio goes to the nearest note of the grid.
    pub quantize: [&'a [f32]; GEN_MAX],
    /// Local parameters of generator k (Hz, dB, %).
    pub pitch: [&'a [f32]; GEN_MAX],
    pub local_gain: [&'a [f32]; GEN_MAX],
    pub local_spread: [&'a [f32]; GEN_MAX],
    pub local_shape: [&'a [f32]; GEN_MAX],
}

impl Default for GenBankParams<'_> {
    fn default() -> Self {
        let list = [ZERO; GEN_MAX];
        Self {
            generators: ZERO,
            mix: ZERO,
            gain: list,
            spread: list,
            ratio: list,
            sine_gain: list,
            tri_gain: list,
            rect_gain: list,
            noise_gain: list,
            sine_timbre: list,
            tri_timbre: list,
            rect_timbre: list,
            noise_timbre: list,
            duck_follow: list,
            react: list,
            select: list,
            shape: list,
            quantize: list,
            pitch: list,
            local_gain: list,
            local_spread: list,
            local_shape: list,
        }
    }
}

/// Wavefolder drive for Shape `s` (0…1): on a square curve, so the soft rounding takes the first
/// quarter of the slider (drive 1 at about 28 %) and the folding the rest.
#[inline]
pub fn gen_fold_drive(s: f64) -> f64 {
    let c = clamp(s, 0.0, 1.0);
    GEN_MAX_FOLD * c * c
}

/// Gen's wavefolder: `sin(g·x) / min(g, 1)`. As `g` goes to 0 it becomes `x` (no change); up
/// to `g` = 1 it rounds the wave off, above it folds it back on itself, the level kept about the
/// same (at most 1 per sine of full scale).
#[inline]
pub fn gen_fold(x: f64, g: f64) -> f64 {
    if g > 0.0 {
        fast_sin(g * x) / g.min(1.0)
    } else {
        x
    }
}

/// Where a sloped triangle of rise `w` is read so its fundamental lines up with the sine's.
#[inline]
pub fn aligned_triangle_phase(phase: f64, w: f64) -> f64 {
    let p = phase + 0.5 * w;
    p - p.floor()
}

/// Where a pulse of width `pw` is read so its fundamental lines up with the sine's: the pulse is
/// centred on the sine's peak (a quarter cycle), whatever its width.
#[inline]
pub fn aligned_pulse_phase(phase: f64, pw: f64) -> f64 {
    let p = phase - 0.25 + 0.5 * pw;
    p - p.floor()
}

/// Resonance of the noise filter at Noise timbre `t` (0…1): a soft low-pass to a singing band.
pub fn gen_noise_q(t: f64) -> f64 {
    0.5 + (NOISE_MAX_Q - 0.5) * t * t
}

/// Power of white noise (uniform in −1…1) through Gen's noise filter at `hz`: a blend of the
/// state-variable low-pass (weight 1 − t) and its band-pass with unity peak (weight t), both at
/// resonance `q`.
pub fn gen_noise_power(hz: f64, q: f64, t: f64, sample_rate: f64) -> f64 {
    let density = 1.0 / 3.0 / (sample_rate / 2.0);
    let f = hz.min(sample_rate * 0.45);
    density * (PI / 2.0) * f * ((1.0 - t) * (1.0 - t) * q + t * t / q)
}

/// Variable-slope triangle: rises over `w` of the cycle, falls over the rest (band-limited).
#[inline]
pub fn sloped_triangle(phase: f64, dt: f64, w: f64) -> f64 {
    let y = if phase < w {
        -1.0 + 2.0 * phase / w
    } else {
        1.0 - 2.0 * (phase - w) / (1.0 - w)
    };
    // The slope jumps by ±(2/w + 2/(1−w)) per cycle at the two corners.
    let d = 2.0 / w + 2.0 / (1.0 - w);
    let mut t = phase - w;
    t -= t.floor();
    y + d * dt * 0.5 * (poly_blamp(phase, dt) - poly_blamp(t, dt))
}

/// Pulse of width `pw` (fraction of a cycle) without DC: high for `pw`, low for the rest.
#[inline]
pub fn dc_free_pulse(phase: f64, dt: f64, pw: f64) -> f64 {
    let naive = if phase < pw { 1.0 } else { -1.0 };
    let mut t = phase - pw;
    t -= t.floor();
    naive + poly_blep(phase, dt) - poly_blep(t, dt) - (2.0 * pw - 1.0)
}

/// Gen: a bank of up to 16 always-on generators. Each one mixes a sine (with self phase
/// modulation), a variable-slope triangle, a rectangle and filtered noise at its own pitch ×
/// Ratio. The triangle and the rectangle are read so their fundamentals stay in step with the
/// sine's at every timbre, and the noise is as loud as the sine. Generators and the patch's N
/// channels are matched by fanning and folding; Spread lets each sound on the other channels too,
/// the gains kept at equal power. An input can make a generator follow or duck the level of its
/// own channel around its pitch. Allocation-free after construction.
#[derive(Debug, Clone)]
pub struct GenBank {
    channels: usize,
    sample_rate: f64,
    phase: [f64; GEN_MAX],
    /// Fade in / out when Generators changes.
    fade: [f32; GEN_MAX],
    /// Gain of generator k on channel c (k * N + c): smoothed, and its target (Spread).
    ch_gain: Box<[f32]>,
    t_ch_gain: Box<[f32]>,
    noise: [u32; GEN_MAX],
    /// Noise state-variable filter: state and coefficients.
    ic1: [f64; GEN_MAX],
    ic2: [f64; GEN_MAX],
    svf_a1: [f64; GEN_MAX],
    svf_a2: [f64; GEN_MAX],
    svf_a3: [f64; GEN_MAX],
    svf_k: [f64; GEN_MAX],
    /// Level compensation for the noise.
    noise_norm: [f32; GEN_MAX],
    /// Envelope follower: band-pass at the generator's pitch, then a one-pole on |x|.
    bands: [Biquad; GEN_MAX],
    env: [f32; GEN_MAX],
    env_coef: [f32; GEN_MAX],
    last_react: [f32; GEN_MAX],
    /// Cached dB → gain conversion.
    last_db: [f32; GEN_MAX],
    lin: [f32; GEN_MAX],
    fade_coef: f64,
    pan_coef: f64,
    /// The rectangle's width, and what it was worked out from (narrowest width, timbre).
    pw: [f64; GEN_MAX],
    pw_of: [(f64, f64); GEN_MAX],
    /// Generators primed (their channel gains start at their targets).
    primed: usize,
    /// Quantize's notes (Quantize to) and Root (semitones above C).
    grid: PitchGrid,
    root: u8,
    /// The last pitch × Ratio quantized, and its note (one quantization while it holds).
    q_in: [f64; GEN_MAX],
    q_out: [f64; GEN_MAX],
}

impl GenBank {
    pub fn new(sample_rate: f64, seed: u32, channels: usize) -> Self {
        let n = channels.clamp(1, MAX_CHANNELS);
        let mut s = if seed == 0 { 1 } else { seed };
        let mut phase = [0.0; GEN_MAX];
        let mut noise = [1; GEN_MAX];
        for k in 0..GEN_MAX {
            // Deterministic, spread-out start phases: no loud click when all generators start
            // together.
            s = xorshift32(s);
            phase[k] = f64::from(s) / 4_294_967_296.0;
            s = xorshift32(s);
            noise[k] = if s == 0 { 1 } else { s };
        }
        Self {
            channels: n,
            sample_rate,
            phase,
            fade: [0.0; GEN_MAX],
            ch_gain: vec![0.0; GEN_MAX * MAX_CHANNELS].into_boxed_slice(),
            t_ch_gain: vec![0.0; GEN_MAX * MAX_CHANNELS].into_boxed_slice(),
            noise,
            ic1: [0.0; GEN_MAX],
            ic2: [0.0; GEN_MAX],
            svf_a1: [0.0; GEN_MAX],
            svf_a2: [0.0; GEN_MAX],
            svf_a3: [0.0; GEN_MAX],
            svf_k: [0.0; GEN_MAX],
            noise_norm: [1.0; GEN_MAX],
            bands: [Biquad::new(); GEN_MAX],
            env: [0.0; GEN_MAX],
            env_coef: [0.0; GEN_MAX],
            last_react: [f32::NAN; GEN_MAX],
            last_db: [f32::NAN; GEN_MAX],
            lin: [0.0; GEN_MAX],
            fade_coef: smoothing_coef(0.02, sample_rate),
            pan_coef: smoothing_coef(0.01, sample_rate),
            pw: [0.5; GEN_MAX],
            pw_of: [(f64::NAN, f64::NAN); GEN_MAX],
            primed: 0,
            grid: PitchGrid::Semitone,
            root: 9,
            q_in: [f64::NAN; GEN_MAX],
            q_out: [0.0; GEN_MAX],
        }
    }

    pub fn channels(&self) -> usize {
        self.channels
    }

    /// Another sample rate or number of channels, without allocating: the generators keep their
    /// phases and fade in on their new channels.
    pub fn configure(&mut self, sample_rate: f64, channels: usize) {
        self.channels = channels.clamp(1, MAX_CHANNELS);
        self.sample_rate = sample_rate;
        self.fade_coef = smoothing_coef(0.02, sample_rate);
        self.pan_coef = smoothing_coef(0.01, sample_rate);
        self.last_react = [f32::NAN; GEN_MAX];
        self.ch_gain.fill(0.0);
        self.t_ch_gain.fill(0.0);
    }

    /// Quantize's notes: a Quantize to option's grid and a Root (semitones above C).
    pub fn set_quantize(&mut self, grid: PitchGrid, root: u8) {
        self.grid = grid;
        self.root = root;
        self.q_in = [f64::NAN; GEN_MAX];
    }

    /// Starts with `count` generators already faded in (offline renders and tests).
    pub fn prime(&mut self, count: f64) {
        let n = round_count(count, 1, GEN_MAX).max(1);
        for (k, f) in self.fade.iter_mut().enumerate() {
            *f = if k < n { 1.0 } else { 0.0 };
        }
        self.primed = n;
    }

    /// Generator k's channel gains for Spread `spread` (0…1): 1 on its own channels, `spread` on
    /// the others, normalised to equal power.
    fn spread_gains(&mut self, k: usize, count: usize, spread: f64) {
        let n = self.channels;
        let sum: f64 = (0..n)
            .map(|c| unit_channel_weight(k, count, c, spread, n))
            .sum();
        let norm = if sum > 0.0 { 1.0 / sum.sqrt() } else { 0.0 };
        for c in 0..n {
            self.t_ch_gain[k * n + c] =
                (unit_channel_weight(k, count, c, spread, n).sqrt() * norm) as f32;
        }
    }

    /// Noise filter and envelope band-pass for generator k at `hz`.
    fn update_filters(&mut self, k: usize, hz: f64, timbre: f64, q: f64, follow: bool) {
        let sr = self.sample_rate;
        let fc = clamp(hz, 20.0, sr * 0.45);
        let nq = gen_noise_q(timbre);
        let g = (PI * fc / sr).tan();
        let kk = 1.0 / nq;
        let a1 = 1.0 / (1.0 + g * (g + kk));
        self.svf_a1[k] = a1;
        self.svf_a2[k] = g * a1;
        self.svf_a3[k] = g * g * a1;
        self.svf_k[k] = kk;
        // Give back what the filter takes, so Noise gain 100 % is as loud as the sine at every
        // pitch and every Noise timbre.
        self.noise_norm[k] =
            NOISE_MAX_NORM.min(NOISE_RMS / gen_noise_power(fc, nq, timbre, sr).sqrt()) as f32;
        if follow {
            self.bands[k].set_bandpass(fc, q, sr);
        }
    }

    /// Renders `block` samples into the channels of `outs` (those past its length are missing).
    /// `ins` holds the input's channels (`None` where nothing is connected).
    pub fn process(
        &mut self,
        outs: &mut [&mut [f32]],
        ins: &[Option<&[f32]>],
        p: &GenBankParams,
        block: usize,
    ) {
        let sr = self.sample_rate;
        let n = self.channels;
        for out in outs.iter_mut().take(n) {
            out[..block].fill(0.0);
        }
        let count = round_count(param_at(p.generators, 0), 1, GEN_MAX);
        if self.primed > 0 {
            for k in 0..GEN_MAX {
                let s = (param_at(p.spread[k], 0) + param_at(p.local_spread[k], 0)) * 0.01;
                self.spread_gains(k, count, clamp(s, 0.0, 1.0));
            }
            self.ch_gain.copy_from_slice(&self.t_ch_gain);
            self.primed = 0;
        }
        let fade_coef = self.fade_coef;
        let pan_coef = self.pan_coef;

        for k in 0..GEN_MAX {
            let target: f64 = if k < count { 1.0 } else { 0.0 };
            let mut fade = f64::from(self.fade[k]);
            if fade == 0.0 && target == 0.0 {
                continue;
            }
            let (pitch, ratio) = (p.pitch[k], p.ratio[k]);
            let (gain, local_gain) = (p.gain[k], p.local_gain[k]);
            let (spread, local_spread) = (p.spread[k], p.local_spread[k]);
            let (sine_gain, tri_gain) = (p.sine_gain[k], p.tri_gain[k]);
            let (rect_gain, noise_gain) = (p.rect_gain[k], p.noise_gain[k]);
            let (sine_timbre, tri_timbre) = (p.sine_timbre[k], p.tri_timbre[k]);
            let (rect_timbre, noise_timbre) = (p.rect_timbre[k], p.noise_timbre[k]);
            let (duck_follow, react, select) = (p.duck_follow[k], p.react[k], p.select[k]);
            let (shape, local_shape) = (p.shape[k], p.local_shape[k]);
            let quantize = p.quantize[k];
            // The follower listens to the generator's own channel.
            let input = ins.get(k % n).copied().flatten();
            let follows = input.is_some();

            let mut phase = self.phase[k];
            let mut rng = self.noise[k];
            let mut ic1 = self.ic1[k];
            let mut ic2 = self.ic2[k];
            let mut env = f64::from(self.env[k]);
            let (mut q_in, mut q_out) = (self.q_in[k], self.q_out[k]);
            let g0 = k * n;

            for i in 0..block {
                fade += (target - fade) * fade_coef;
                let mut hz = param_at(pitch, i) * param_at(ratio, i);
                // Quantize: only the grid's notes, wherever the modulators take the pitch.
                if param_at(quantize, i) >= 0.5 {
                    if hz != q_in {
                        q_in = hz;
                        q_out = quantize_hz(hz, self.grid, self.root);
                    }
                    hz = q_out;
                }
                let dt = (hz / sr).min(0.5);
                if i % CONTROL == 0 {
                    let s = (param_at(spread, i) + param_at(local_spread, i)) * 0.01;
                    self.spread_gains(k, count, clamp(s, 0.0, 1.0));
                    self.update_filters(
                        k,
                        hz,
                        clamp(param_at(noise_timbre, i) * 0.01, 0.0, 1.0),
                        param_at(select, i),
                        follows,
                    );
                }

                // Sine with self phase modulation (kept below Nyquist: Carson's rule).
                let x = TAU * phase;
                let beta = (GEN_MAX_PM_INDEX * clamp(param_at(sine_timbre, i) * 0.01, 0.0, 1.0))
                    .min(if dt > 0.0 {
                        (0.45 / dt - 1.0).max(0.0)
                    } else {
                        GEN_MAX_PM_INDEX
                    });
                let bent = if beta > 0.0 {
                    x + beta * fast_sin(x)
                } else {
                    x
                };
                let mut wave = param_at(sine_gain, i) * 0.01 * fast_sin(bent);

                let tg = param_at(tri_gain, i) * 0.01;
                if tg != 0.0 {
                    // 0 % saw (a two-sample rise) … 100 % triangle.
                    let min_w = 0.5f64.min((2.0 * dt).max(0.002));
                    let w = min_w + (0.5 - min_w) * clamp(param_at(tri_timbre, i) * 0.01, 0.0, 1.0);
                    wave += tg * sloped_triangle(aligned_triangle_phase(phase, w), dt, w);
                }

                let rg = param_at(rect_gain, i) * 0.01;
                if rg != 0.0 {
                    // 0 % square … 100 % one-sample click, on a log curve.
                    let min_pw = 0.5f64.min(dt.max(1e-6));
                    let timbre = param_at(rect_timbre, i);
                    if self.pw_of[k] != (min_pw, timbre) {
                        self.pw_of[k] = (min_pw, timbre);
                        self.pw[k] = 0.5 * (min_pw / 0.5).powf(clamp(timbre * 0.01, 0.0, 1.0));
                    }
                    let pw = self.pw[k];
                    wave += rg * dc_free_pulse(aligned_pulse_phase(phase, pw), dt, pw);
                }

                let ng = param_at(noise_gain, i) * 0.01;
                if ng != 0.0 {
                    rng = xorshift32(rng);
                    let white = uint_to_bipolar(rng);
                    // Topology-preserving state-variable filter (low-pass → band-pass by Noise
                    // timbre).
                    let v3 = white - ic2;
                    let v1 = self.svf_a1[k] * ic1 + self.svf_a2[k] * v3;
                    let v2 = ic2 + self.svf_a2[k] * ic1 + self.svf_a3[k] * v3;
                    ic1 = 2.0 * v1 - ic1;
                    ic2 = 2.0 * v2 - ic2;
                    let t = clamp(param_at(noise_timbre, i) * 0.01, 0.0, 1.0);
                    let bp = self.svf_k[k] * v1;
                    wave += ng * f64::from(self.noise_norm[k]) * (v2 + (bp - v2) * t);
                }

                // Shape: the wavefolder, held below Carson's limit for this pitch (as the sine's
                // PM).
                let s = (param_at(shape, i) + param_at(local_shape, i)) * 0.01;
                if s > 0.0 {
                    let g = gen_fold_drive(s).min(if dt > 0.0 {
                        (0.45 / dt - 1.0).max(0.0)
                    } else {
                        GEN_MAX_FOLD
                    });
                    wave = gen_fold(wave, g);
                }

                let mut next = phase + dt;
                next -= next.floor();
                phase = next;

                // Level: global + local gain (dB), then the envelope follower.
                let db = param_at(gain, i) + param_at(local_gain, i);
                if db != f64::from(self.last_db[k]) {
                    self.last_db[k] = db as f32;
                    self.lin[k] = if db <= -60.0 {
                        0.0
                    } else {
                        db_to_gain(db) as f32
                    };
                }
                let mut amp = f64::from(self.lin[k]) * fade * GEN_OUTPUT_LEVEL;
                if let Some(input) = input {
                    let r = param_at(react, i);
                    if r != f64::from(self.last_react[k]) {
                        self.last_react[k] = r as f32;
                        self.env_coef[k] = smoothing_coef(r, sr) as f32;
                    }
                    let b = self.bands[k].process(f64::from(input[i]));
                    env += (b.abs() - env) * f64::from(self.env_coef[k]);
                    let df = clamp(param_at(duck_follow, i) * 0.01, -1.0, 1.0);
                    if df != 0.0 {
                        let e = (env * GEN_FOLLOW_SCALE).min(1.0);
                        amp *= if df > 0.0 {
                            1.0 - df + df * e
                        } else {
                            1.0 + df * e
                        };
                    }
                }

                // Its channels (Spread), each gain smoothed.
                let y = wave * amp;
                for c in 0..n {
                    let j = g0 + c;
                    let t = f64::from(self.t_ch_gain[j]);
                    let mut cg = f64::from(self.ch_gain[j]);
                    if t == 0.0 && cg < 1e-6 {
                        continue;
                    }
                    cg += (t - cg) * pan_coef;
                    self.ch_gain[j] = cg as f32;
                    if let Some(out) = outs.get_mut(c) {
                        out[i] = (f64::from(out[i]) + y * cg) as f32;
                    }
                }
            }

            if fade < 1e-5 && target == 0.0 {
                fade = 0.0;
            }
            self.fade[k] = fade as f32;
            self.phase[k] = phase;
            self.noise[k] = rng;
            self.ic1[k] = ic1;
            self.ic2[k] = ic2;
            self.env[k] = env as f32;
            self.q_in[k] = q_in;
            self.q_out[k] = q_out;
        }

        // Mix: input (0 %) … generators (100 %).
        for (c, out) in outs.iter_mut().enumerate().take(n) {
            let x = ins.get(c).copied().flatten();
            for i in 0..block {
                let m = clamp(param_at(p.mix, i) * 0.01, 0.0, 1.0);
                out[i] =
                    (f64::from(out[i]) * m + x.map_or(0.0, |x| f64::from(x[i]) * (1.0 - m))) as f32;
            }
        }
    }
}
