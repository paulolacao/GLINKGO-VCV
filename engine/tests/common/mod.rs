//! Helpers: the module's defaults, and measurements of a signal.

#![allow(dead_code)]

use std::collections::HashMap;
use std::f64::consts::PI;

/// Gen's parameter values by name (`g1_pitch` … for each generator's own).
#[derive(Debug, Clone)]
pub struct Settings(HashMap<String, f32>);

const DEFAULTS: [(&str, f32); 18] = [
    ("generators", 4.0),
    ("mix", 100.0),
    ("gain", -10.0),
    ("spread", 0.0),
    ("shape", 0.0),
    ("ratio", 1.0),
    ("sine_gain", 100.0),
    ("tri_gain", 0.0),
    ("rect_gain", 0.0),
    ("noise_gain", 0.0),
    ("sine_timbre", 0.0),
    ("tri_timbre", 100.0),
    ("rect_timbre", 0.0),
    ("noise_timbre", 50.0),
    ("duck_follow", 0.0),
    ("react", 0.1),
    ("select", 4.0),
    ("quantize", 0.0),
];

/// Each generator's own Gain (dB); its Pitch is the harmonic of 110 Hz.
const GAINS: [f32; 16] = [
    0.0, -6.0, -9.5, -12.0, -14.0, -15.5, -17.0, -18.0, -19.0, -20.0, -21.0, -21.5, -22.5, -23.0,
    -23.5, -24.0,
];

impl Settings {
    pub fn k(&self, id: &str) -> &[f32] {
        std::slice::from_ref(
            self.0
                .get(id)
                .unwrap_or_else(|| panic!("No setting \"{id}\"")),
        )
    }

    /// The value of a local id with `#` for the generator's number (`unit` is 0-based).
    pub fn unit(&self, id: &str, unit: usize) -> &[f32] {
        self.k(&id.replace('#', &(unit + 1).to_string()))
    }

    pub fn set(&mut self, id: &str, v: f64) {
        self.0.insert(id.to_string(), v as f32);
    }
}

/// The defaults, overridden by `over`.
pub fn settings_of(over: &[(&str, f64)]) -> Settings {
    let mut s = Settings(DEFAULTS.iter().map(|&(k, v)| (k.to_string(), v)).collect());
    for (k, &gain) in GAINS.iter().enumerate() {
        let g = k + 1;
        s.set(&format!("g{g}_pitch"), 110.0 * g as f64);
        s.set(&format!("g{g}_gain"), f64::from(gain));
        s.set(&format!("g{g}_spread"), 0.0);
        s.set(&format!("g{g}_shape"), 0.0);
    }
    for (id, v) in over {
        s.set(id, *v);
    }
    s
}

/// `actual` rounds to `expected` at `digits` decimals.
#[track_caller]
pub fn assert_close(actual: f64, expected: f64, digits: i32) {
    assert!(
        (actual - expected).abs() < 10f64.powi(-digits) / 2.0,
        "{actual} is not close to {expected} ({digits} digits)"
    );
}

pub fn rms(x: &[f32]) -> f64 {
    if x.is_empty() {
        return 0.0;
    }
    let s: f64 = x.iter().map(|&v| f64::from(v) * f64::from(v)).sum();
    (s / x.len() as f64).sqrt()
}

pub fn peak(x: &[f32]) -> f64 {
    x.iter().fold(0.0, |p: f64, &v| p.max(f64::from(v).abs()))
}

pub fn mean(x: &[f32]) -> f64 {
    if x.is_empty() {
        return 0.0;
    }
    x.iter().map(|&v| f64::from(v)).sum::<f64>() / x.len() as f64
}

/// Number of sign changes from negative to non-negative (≈ one per cycle for simple waves).
pub fn rising_zero_crossings(x: &[f32]) -> usize {
    x.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count()
}

/// Power spectrum (|X|², bins 0…N/2) of the first `size` samples (zero-padded) with a
/// Blackman-Harris window.
pub fn power_spectrum(x: &[f32], size: usize) -> Vec<f64> {
    let mut re = vec![0.0; size];
    let mut im = vec![0.0; size];
    for (i, r) in re.iter_mut().enumerate() {
        let t = 2.0 * PI * i as f64 / (size - 1) as f64;
        let w = 0.35875 - 0.48829 * t.cos() + 0.14128 * (2.0 * t).cos() - 0.01168 * (3.0 * t).cos();
        *r = x.get(i).map_or(0.0, |&v| f64::from(v)) * w;
    }
    Fft::new(size).forward(&mut re, &mut im);
    (0..=size / 2)
        .map(|k| re[k] * re[k] + im[k] * im[k])
        .collect()
}

/// Spectral centroid in Hz over 8192 samples.
pub fn spectral_centroid(x: &[f32], sample_rate: f64) -> f64 {
    spectral_centroid_with(x, sample_rate, 8192)
}

/// Spectral centroid in Hz over `size` samples.
pub fn spectral_centroid_with(x: &[f32], sample_rate: f64, size: usize) -> f64 {
    let p = power_spectrum(x, size);
    let (mut num, mut den) = (0.0, 0.0);
    for (k, &pk) in p.iter().enumerate().skip(1) {
        let mag = pk.sqrt();
        num += mag * (k as f64 * sample_rate / size as f64);
        den += mag;
    }
    if den > 0.0 { num / den } else { 0.0 }
}

#[derive(Debug, Clone)]
pub struct Fft {
    size: usize,
    rev: Box<[u32]>,
    cos: Box<[f64]>,
    sin: Box<[f64]>,
}

impl Fft {
    /// `size` must be a power of two ≥ 2.
    pub fn new(size: usize) -> Self {
        assert!(
            size >= 2 && size.is_power_of_two(),
            "FFT size must be a power of two"
        );
        let bits = size.trailing_zeros();
        let rev = (0..size as u32)
            .map(|i| i.reverse_bits() >> (32 - bits))
            .collect();
        let tw = |f: fn(f64) -> f64| {
            (0..size / 2)
                .map(|k| f(2.0 * PI * k as f64 / size as f64))
                .collect()
        };
        Self {
            size,
            rev,
            cos: tw(f64::cos),
            sin: tw(f64::sin),
        }
    }

    pub fn size(&self) -> usize {
        self.size
    }

    /// X[k] = Σ x[n]·e^(−2πikn/N), in place.
    pub fn forward(&self, re: &mut [f64], im: &mut [f64]) {
        self.run(re, im, -1.0);
    }

    /// x[n] = (1/N)·Σ X[k]·e^(2πikn/N), in place.
    pub fn inverse(&self, re: &mut [f64], im: &mut [f64]) {
        self.run(re, im, 1.0);
        let s = 1.0 / self.size as f64;
        for v in re[..self.size].iter_mut().chain(im[..self.size].iter_mut()) {
            *v *= s;
        }
    }

    fn run(&self, re: &mut [f64], im: &mut [f64], sign: f64) {
        let n = self.size;
        for i in 0..n {
            let j = self.rev[i] as usize;
            if i < j {
                re.swap(i, j);
                im.swap(i, j);
            }
        }
        let mut len = 2;
        while len <= n {
            let half = len >> 1;
            let step = n / len;
            for i in (0..n).step_by(len) {
                for k in 0..half {
                    let wr = self.cos[k * step];
                    let wi = sign * self.sin[k * step];
                    let a = i + k;
                    let b = a + half;
                    let (xr, xi) = (re[b], im[b]);
                    let tr = xr * wr - xi * wi;
                    let ti = xr * wi + xi * wr;
                    re[b] = re[a] - tr;
                    im[b] = im[a] - ti;
                    re[a] += tr;
                    im[a] += ti;
                }
            }
            len <<= 1;
        }
    }
}
