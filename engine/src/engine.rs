//! The bank as the module uses it: blocks of up to [`MAX_FRAMES`] samples, one value per
//! parameter and block, glided over the block so that knobs and CV never step.

use crate::bank::{GEN_MAX, GEN_SEED, GenBank, GenBankParams};
use crate::channels::MAX_CHANNELS;
use crate::pitch_grid::{PitchGrid, root_semitone};

/// Longest block [`Engine::process`] takes.
pub const MAX_FRAMES: usize = 32;

/// Quantize to's options, in the order of the module's menu.
pub const GRIDS: [&str; 14] = [
    "semitone",
    "quarter_tone",
    "harmonic",
    "major",
    "minor",
    "major_pentatonic",
    "minor_pentatonic",
    "whole_tone",
    "chromatic",
    "dorian",
    "phrygian",
    "lydian",
    "mixolydian",
    "locrian",
];

/// A block's parameter values. The C++ side has the same struct (`GenParams`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Params {
    pub generators: f32,
    pub quantize: f32,
    /// %, dB, %, %, ×.
    pub mix: f32,
    pub gain: f32,
    pub spread: f32,
    pub shape: f32,
    pub ratio: f32,
    /// Level of each source (%).
    pub sine_gain: f32,
    pub tri_gain: f32,
    pub rect_gain: f32,
    pub noise_gain: f32,
    /// Timbre of each source (%).
    pub sine_timbre: f32,
    pub tri_timbre: f32,
    pub rect_timbre: f32,
    pub noise_timbre: f32,
    /// %, seconds, Q.
    pub duck_follow: f32,
    pub react: f32,
    pub select: f32,
    /// Each generator's own: Hz, dB, %, %.
    pub pitch: [f32; GEN_MAX],
    pub local_gain: [f32; GEN_MAX],
    pub local_spread: [f32; GEN_MAX],
    pub local_shape: [f32; GEN_MAX],
}

/// Values in [`Params`].
pub const VALUES: usize = 18 + 4 * GEN_MAX;
/// Those before this one switch at the start of a block instead of gliding (Generators, Quantize).
const FIRST_GLIDING: usize = 2;

impl Params {
    fn to_array(self) -> [f32; VALUES] {
        let mut a = [0.0; VALUES];
        a[..18].copy_from_slice(&[
            self.generators,
            self.quantize,
            self.mix,
            self.gain,
            self.spread,
            self.shape,
            self.ratio,
            self.sine_gain,
            self.tri_gain,
            self.rect_gain,
            self.noise_gain,
            self.sine_timbre,
            self.tri_timbre,
            self.rect_timbre,
            self.noise_timbre,
            self.duck_follow,
            self.react,
            self.select,
        ]);
        let locals = [
            self.pitch,
            self.local_gain,
            self.local_spread,
            self.local_shape,
        ];
        for (l, values) in locals.iter().enumerate() {
            a[18 + l * GEN_MAX..][..GEN_MAX].copy_from_slice(values);
        }
        a
    }
}

fn valid_rate(sample_rate: f64) -> f64 {
    if sample_rate.is_finite() && sample_rate >= 1000.0 {
        sample_rate
    } else {
        48000.0
    }
}

/// The bank with its parameter glides and the input matched to its channels. Allocation-free
/// after construction.
#[derive(Debug, Clone)]
pub struct Engine {
    bank: GenBank,
    /// The last block's values (`None` before the first).
    last: Option<[f32; VALUES]>,
    ramps: Box<[[f32; MAX_FRAMES]]>,
    /// The input on the bank's channels.
    fan: Box<[[f32; MAX_FRAMES]]>,
}

impl Engine {
    pub fn new(sample_rate: f64, channels: usize) -> Self {
        let channels = channels.clamp(1, MAX_CHANNELS);
        Self {
            bank: GenBank::new(valid_rate(sample_rate), GEN_SEED, channels),
            last: None,
            ramps: vec![[0.0; MAX_FRAMES]; VALUES].into_boxed_slice(),
            fan: vec![[0.0; MAX_FRAMES]; MAX_CHANNELS].into_boxed_slice(),
        }
    }

    /// Another sample rate or number of channels, without allocating.
    pub fn configure(&mut self, sample_rate: f64, channels: usize) {
        self.bank
            .configure(valid_rate(sample_rate), channels.clamp(1, MAX_CHANNELS));
    }

    pub fn channels(&self) -> usize {
        self.bank.channels()
    }

    /// Quantize's notes: an index into [`GRIDS`] and a Root (semitones above C).
    pub fn set_quantize(&mut self, grid: usize, root: usize) {
        let grid = GRIDS
            .get(grid)
            .map_or(PitchGrid::Semitone, |g| PitchGrid::from_choice(g));
        let root = u8::try_from(root).ok().filter(|&r| r < 12);
        self.bank
            .set_quantize(grid, root.unwrap_or_else(|| root_semitone("A")));
    }

    /// Renders up to [`MAX_FRAMES`] samples (the length of `outs`' channels) into `outs`, one
    /// slice per channel. `ins`: the input's channels (none: nothing connected), spread over the
    /// bank's when there are fewer and folded onto them when there are more.
    pub fn process(&mut self, outs: &mut [&mut [f32]], ins: &[&[f32]], params: &Params) {
        let frames = outs.iter().map(|o| o.len()).min().unwrap_or(0);
        let frames = frames.min(MAX_FRAMES);
        if frames == 0 {
            return;
        }
        // Not a number (from a cable): the last good value.
        let mut now = params.to_array();
        let before = self.last.unwrap_or(now);
        for (v, &b) in now.iter_mut().zip(&before) {
            if !v.is_finite() {
                *v = if b.is_finite() { b } else { 0.0 };
            }
        }
        self.last = Some(now);
        let mut lens = [1; VALUES];
        for i in 0..VALUES {
            let (a, b) = (before[i], now[i]);
            let ramp = &mut self.ramps[i];
            if i < FIRST_GLIDING || a == b || !a.is_finite() {
                ramp[0] = b;
                continue;
            }
            lens[i] = frames;
            for (s, r) in ramp[..frames].iter_mut().enumerate() {
                *r = a + (b - a) * (s + 1) as f32 / frames as f32;
            }
            // A block of one sample is a constant.
            ramp[frames - 1] = b;
        }

        let n = self.bank.channels();
        for (c, sum) in self.fan.iter_mut().enumerate().take(n) {
            sum.fill(0.0);
            let sources = ins.len();
            let own = if sources > n {
                c..sources
            } else if sources > 0 {
                c % sources..c % sources + 1
            } else {
                0..0
            };
            for x in own.step_by(n).map(|s| ins[s]) {
                for (s, &v) in sum[..frames].iter_mut().zip(x) {
                    if v.is_finite() {
                        *s += v;
                    }
                }
            }
        }
        let mut views: [Option<&[f32]>; MAX_CHANNELS] = [None; MAX_CHANNELS];
        if !ins.is_empty() {
            for (view, x) in views.iter_mut().zip(self.fan.iter()) {
                *view = Some(&x[..frames]);
            }
        }

        let ramps = &self.ramps;
        let get = |i: usize| &ramps[i][..lens[i]];
        let all = |i: usize| [get(i); GEN_MAX];
        let own = |l: usize| std::array::from_fn(|k| get(18 + l * GEN_MAX + k));
        let p = GenBankParams {
            generators: get(0),
            quantize: all(1),
            mix: get(2),
            gain: all(3),
            spread: all(4),
            shape: all(5),
            ratio: all(6),
            sine_gain: all(7),
            tri_gain: all(8),
            rect_gain: all(9),
            noise_gain: all(10),
            sine_timbre: all(11),
            tri_timbre: all(12),
            rect_timbre: all(13),
            noise_timbre: all(14),
            duck_follow: all(15),
            react: all(16),
            select: all(17),
            pitch: own(0),
            local_gain: own(1),
            local_spread: own(2),
            local_shape: own(3),
        };
        self.bank.process(outs, &views[..n], &p, frames);
    }
}
