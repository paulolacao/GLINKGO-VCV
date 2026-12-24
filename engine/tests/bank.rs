//! The bank's sound: pitch, sources, Shape, Spread, the follower and Quantize.

mod common;

use common::*;
use glinkgo_gen::bank::*;
use glinkgo_gen::pitch_grid::{PitchGrid, root_semitone};
use std::f64::consts::{FRAC_1_SQRT_2, PI};

const SR: f64 = 48000.0;
const BLOCK: usize = 128;

fn bank_params(v: &Settings) -> GenBankParams<'_> {
    let mut p = GenBankParams {
        generators: v.k("generators"),
        mix: v.k("mix"),
        ..Default::default()
    };
    for g in 0..GEN_MAX {
        p.gain[g] = v.k("gain");
        p.spread[g] = v.k("spread");
        p.ratio[g] = v.k("ratio");
        p.sine_gain[g] = v.k("sine_gain");
        p.tri_gain[g] = v.k("tri_gain");
        p.rect_gain[g] = v.k("rect_gain");
        p.noise_gain[g] = v.k("noise_gain");
        p.sine_timbre[g] = v.k("sine_timbre");
        p.tri_timbre[g] = v.k("tri_timbre");
        p.rect_timbre[g] = v.k("rect_timbre");
        p.noise_timbre[g] = v.k("noise_timbre");
        p.duck_follow[g] = v.k("duck_follow");
        p.react[g] = v.k("react");
        p.select[g] = v.k("select");
        p.shape[g] = v.k("shape");
        p.quantize[g] = v.k("quantize");
        p.pitch[g] = v.unit("g#_pitch", g);
        p.local_gain[g] = v.unit("g#_gain", g);
        p.local_spread[g] = v.unit("g#_spread", g);
        p.local_shape[g] = v.unit("g#_shape", g);
    }
    p
}

/// One generator at 440 Hz, 0 dB overall, sine only, unless overridden.
const ONE: [(&str, f64); 6] = [
    ("generators", 1.0),
    ("spread", 0.0),
    ("gain", 0.0),
    ("g1_pitch", 440.0),
    ("g1_gain", 0.0),
    ("sine_gain", 100.0),
];

fn one(over: &[(&str, f64)]) -> Settings {
    let mut s = settings_of(&ONE);
    for (id, v) in over {
        s.set(id, *v);
    }
    s
}

struct Run<'a> {
    params: Settings,
    input: Option<&'a dyn Fn(usize) -> f64>,
    seconds: f64,
    prime: bool,
    /// Quantize to and Root (Quantize itself is a param).
    grid: Option<(&'a str, &'a str)>,
}

impl Run<'_> {
    fn new(params: Settings) -> Self {
        Self {
            params,
            input: None,
            seconds: 0.5,
            prime: true,
            grid: None,
        }
    }
}

fn render(run: Run) -> (Vec<f32>, Vec<f32>) {
    let mut g = GenBank::new(SR, GEN_SEED, 2);
    if let Some((to, root)) = run.grid {
        g.set_quantize(PitchGrid::from_choice(to), root_semitone(root));
    }
    let p = bank_params(&run.params);
    if run.prime {
        g.prime(f64::from(p.generators[0]));
    }
    let n = (SR * run.seconds).round() as usize;
    let mut l = vec![0.0f32; n];
    let mut r = vec![0.0f32; n];
    let mut in_buf = [0.0f32; BLOCK];
    let mut off = 0;
    while off < n {
        let len = BLOCK.min(n - off);
        if let Some(f) = run.input {
            for (i, v) in in_buf[..len].iter_mut().enumerate() {
                *v = f(off + i) as f32;
            }
        }
        let input = run.input.map(|_| &in_buf[..len]);
        g.process(
            &mut [&mut l[off..off + len], &mut r[off..off + len]],
            &[input, input],
            &p,
            len,
        );
        off += BLOCK;
    }
    (l, r)
}

fn mono(run: Run) -> Vec<f32> {
    render(run).0
}

fn mono_for(over: &[(&str, f64)], seconds: f64) -> Vec<f32> {
    mono(Run {
        seconds,
        ..Run::new(one(over))
    })
}

/// Normalized correlation of `x` with itself `lag` samples later (fractional: interpolated).
fn correlation_at(x: &[f32], lag: f64) -> f64 {
    let whole = lag.floor() as usize;
    let f = lag - whole as f64;
    let (mut xy, mut xx, mut yy) = (0.0, 0.0, 0.0);
    let mut i = 0;
    while i + whole + 1 < x.len() {
        let a = f64::from(x[i]);
        let b = f64::from(x[i + whole]) * (1.0 - f) + f64::from(x[i + whole + 1]) * f;
        xy += a * b;
        xx += a * a;
        yy += b * b;
        i += 1;
    }
    xy / (xx * yy).sqrt()
}

/// Share of the power within ±`width` Hz of `hz`.
fn share_within(x: &[f32], hz: f64, width: f64) -> f64 {
    let size = 32768;
    let p = power_spectrum(x, size);
    let (mut at, mut total) = (0.0, 0.0);
    for (b, &pb) in p.iter().enumerate().skip(1) {
        total += pb;
        if (b as f64 * SR / size as f64 - hz).abs() <= width {
            at += pb;
        }
    }
    at / total
}

fn share_at(x: &[f32], hz: f64) -> f64 {
    share_within(x, hz, 10.0)
}

#[test]
fn the_fast_sine_is_a_sine() {
    for i in -400_000..400_000 {
        let x = f64::from(i) * 0.0002;
        let e = (glinkgo_gen::math::fast_sin(x) - x.sin()).abs();
        assert!(e < 1e-9, "{x}: {e}");
    }
}

#[test]
fn sloped_triangle_is_a_triangle_or_a_saw_within_bounds() {
    let dt = 440.0 / SR;
    let mut max_abs = 0.0f64;
    for w in [0.5, 0.25, 2.0 * dt] {
        for i in 0..1000 {
            max_abs = max_abs.max(sloped_triangle(f64::from(i) / 1000.0, dt, w).abs());
        }
    }
    assert!(max_abs < 1.1);
    assert_close(sloped_triangle(0.25, dt, 0.5), 0.0, 5);
    assert_close(sloped_triangle(0.75, dt, 0.5), 0.0, 5);
}

#[test]
fn dc_free_pulse_has_no_dc() {
    let dt = 100.0 / SR;
    for pw in [0.5, 0.1, dt] {
        let n = 4800;
        let sum: f64 = (0..n)
            .map(|i| dc_free_pulse((f64::from(i) * dt) % 1.0, dt, pw))
            .sum();
        assert!((sum / f64::from(n)).abs() < 0.02);
    }
}

#[test]
fn one_sine_generator_plays_its_pitch_in_the_middle() {
    let (l, r) = render(Run {
        seconds: 1.0,
        ..Run::new(one(&[]))
    });
    assert!((rising_zero_crossings(&l) as i64 - 440).abs() <= 1);
    assert_close(rms(&l), FRAC_1_SQRT_2 * GEN_OUTPUT_LEVEL * FRAC_1_SQRT_2, 2);
    assert_close(rms(&r), rms(&l), 4);
}

#[test]
fn ratio_multiplies_the_pitch() {
    let hz = |ratio| rising_zero_crossings(&mono_for(&[("ratio", ratio)], 1.0)) as i64;
    assert!((hz(2.0) - 880).abs() <= 1);
    assert!((hz(0.5) - 220).abs() <= 1);
    assert!(hz(0.01) <= 5);
}

#[test]
fn several_generators_each_play_their_own_pitch() {
    let x = mono_for(
        &[
            ("generators", 2.0),
            ("g1_pitch", 300.0),
            ("g2_pitch", 700.0),
            ("g2_gain", 0.0),
            ("spread", 100.0),
        ],
        1.0,
    );
    assert!(share_at(&x, 300.0) > 0.3);
    assert!(share_at(&x, 700.0) > 0.3);
}

#[test]
fn generators_alternate_and_spread_puts_them_on_both_sides() {
    let base = [
        ("generators", 2.0),
        ("g1_pitch", 300.0),
        ("g2_pitch", 700.0),
        ("g2_gain", 0.0),
    ];
    let run = |extra: &[(&str, f64)]| {
        let mut o = base.to_vec();
        o.extend_from_slice(extra);
        render(Run {
            seconds: 1.0,
            ..Run::new(one(&o))
        })
    };
    let (l, r) = run(&[]);
    assert!(share_at(&l, 300.0) > 0.95);
    assert!(share_at(&r, 700.0) > 0.95);
    let (l, r) = run(&[("spread", 100.0)]);
    assert!(share_at(&l, 700.0) > 0.3);
    assert!(share_at(&r, 300.0) > 0.3);
    let (l, r) = run(&[("g2_spread", 100.0)]);
    assert!(share_at(&l, 700.0) > 0.3);
    assert!(share_at(&r, 300.0) < 0.01);
}

#[test]
fn global_and_local_gain_add_up_in_db() {
    let level = |over: &[(&str, f64)]| rms(&mono(Run::new(one(over))));
    let reference = level(&[]);
    assert_close(level(&[("gain", -6.0)]) / reference, 0.501, 2);
    assert_close(
        level(&[("gain", -3.0), ("g1_gain", -3.0)]) / reference,
        0.501,
        2,
    );
    assert_eq!(level(&[("g1_gain", -60.0)]), 0.0);
}

#[test]
fn generators_fade_in_without_clicks() {
    let x = mono(Run {
        prime: false,
        ..Run::new(one(&[("generators", 4.0), ("spread", 100.0)]))
    });
    assert!(x[0].abs() < 0.01);
    let jump = x
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0f32, f32::max);
    assert!(jump < 0.2);
}

#[test]
fn sine_timbre_brightens_the_sine_and_keeps_its_pitch() {
    let pure = mono_for(&[], 0.5);
    let bright = mono_for(&[("sine_timbre", 80.0)], 0.5);
    assert!(spectral_centroid(&bright, SR) > spectral_centroid(&pure, SR) * 1.5);
    let x = mono_for(&[("sine_timbre", 30.0)], 1.0);
    let x = &x[24000..];
    let period = SR / 440.0;
    assert!(correlation_at(x, period) > 0.95);
    assert!(correlation_at(x, period / 2.0) < 0.5);
}

#[test]
fn sine_timbre_gives_8_crests_per_cycle_at_49() {
    let x = mono_for(&[("sine_timbre", 49.1)], 1.0);
    let x = &x[24000..];
    let crests = x.windows(3).filter(|w| w[1] > w[0] && w[1] >= w[2]).count();
    assert_close(crests as f64 / (x.len() as f64 / SR) / 440.0, 8.0, 0);
}

#[test]
fn triangle_timbre_saw_is_brighter_than_triangle() {
    let c = |t| {
        spectral_centroid(
            &mono_for(
                &[("sine_gain", 0.0), ("tri_gain", 100.0), ("tri_timbre", t)],
                0.5,
            ),
            SR,
        )
    };
    assert!(c(0.0) > c(100.0) * 1.5);
}

#[test]
fn rectangle_timbre_narrows_the_pulse() {
    let rect = |extra: &[(&str, f64)], seconds| {
        let mut o = vec![("sine_gain", 0.0), ("rect_gain", 100.0)];
        o.extend_from_slice(extra);
        mono_for(&o, seconds)
    };
    let square = rect(&[("rect_timbre", 0.0)], 0.5);
    let narrow = rect(&[("rect_timbre", 70.0)], 0.5);
    assert!(spectral_centroid(&narrow, SR) > spectral_centroid(&square, SR) * 1.5);
    assert!(mean(&square).abs() < 0.01);
    let clicks = rect(
        &[("rect_timbre", 100.0), ("g1_pitch", 100.0), ("ratio", 0.04)],
        1.0,
    );
    assert!(peak(&clicks) > 0.05);
    let loud = clicks.iter().filter(|v| v.abs() > 0.05).count();
    assert!((3..100).contains(&loud), "{loud}");
}

#[test]
fn triangle_and_rectangle_stay_in_step_with_the_sine() {
    let fundamental = |x: &[f32]| {
        let (mut re, mut im) = (0.0, 0.0);
        for (i, &v) in x.iter().enumerate().skip(12000) {
            let a = 2.0 * PI * 440.0 * i as f64 / SR;
            re += f64::from(v) * a.sin();
            im += f64::from(v) * a.cos();
        }
        im.atan2(re)
    };
    let sine = fundamental(&mono_for(&[], 0.5));
    let off = |x: &[f32]| {
        let mut d = (fundamental(x) - sine).abs();
        if d > PI {
            d = 2.0 * PI - d;
        }
        d * 180.0 / PI
    };
    for t in [0.0, 25.0, 50.0, 100.0] {
        let tri = mono_for(
            &[("sine_gain", 0.0), ("tri_gain", 100.0), ("tri_timbre", t)],
            0.5,
        );
        assert!(off(&tri) < 3.0, "tri {t}");
        let rect = mono_for(
            &[("sine_gain", 0.0), ("rect_gain", 100.0), ("rect_timbre", t)],
            0.5,
        );
        assert!(off(&rect) < 3.0, "rect {t}");
    }
    let both = mono_for(&[("tri_gain", 100.0)], 0.5);
    assert!(rms(&both) > rms(&mono_for(&[], 0.5)) * 1.7);
}

#[test]
fn noise_is_about_as_loud_as_the_sine() {
    let sine = rms(&mono_for(&[], 1.0));
    for hz in [55.0, 440.0, 3000.0] {
        for t in [0.0, 50.0, 100.0] {
            let x = mono_for(
                &[
                    ("sine_gain", 0.0),
                    ("noise_gain", 100.0),
                    ("noise_timbre", t),
                    ("g1_pitch", hz),
                ],
                2.0,
            );
            let db = 20.0 * (rms(&x[24000..]) / sine).log10();
            assert!(db.abs() < 2.5, "{hz} Hz, timbre {t} %: {db}");
        }
    }
}

#[test]
fn noise_is_bounded_and_a_band_at_full_timbre() {
    let noise = |t| {
        mono_for(
            &[
                ("sine_gain", 0.0),
                ("noise_gain", 100.0),
                ("g1_pitch", 1000.0),
                ("noise_timbre", t),
            ],
            1.0,
        )
    };
    let (lp, bp) = (noise(0.0), noise(100.0));
    for x in [&lp, &bp] {
        assert!(x.iter().all(|v| v.is_finite()));
        assert!(mean(x).abs() < 0.02);
        assert!(peak(x) < 1.5);
        assert!(rms(x) > 0.02);
    }
    assert!(share_within(&bp, 1000.0, 100.0) > share_within(&lp, 1000.0, 100.0) * 2.0);
}

#[test]
fn mix_crossfades_the_input_with_the_generators() {
    let input = |i: usize| 0.3 * (2.0 * PI * 200.0 * i as f64 / SR).sin();
    let at = |mix| {
        mono(Run {
            input: Some(&input),
            seconds: 1.0,
            ..Run::new(one(&[("mix", mix)]))
        })
    };
    assert!(share_at(&at(0.0), 200.0) > 0.99);
    assert!(share_at(&at(100.0), 200.0) < 0.01);
    let half = at(50.0);
    assert!(share_at(&half, 200.0) > 0.2);
    assert!(share_at(&half, 440.0) > 0.2);
}

fn late_sine(i: usize) -> f64 {
    if i < 24000 {
        0.0
    } else {
        0.5 * (2.0 * PI * 440.0 * i as f64 / SR).sin()
    }
}

#[test]
fn follow_sounds_only_while_the_input_has_energy_at_its_pitch() {
    let x = mono(Run {
        input: Some(&late_sine),
        seconds: 1.0,
        ..Run::new(one(&[
            ("duck_follow", 100.0),
            ("react", 0.02),
            ("select", 4.0),
        ]))
    });
    assert!(rms(&x[6000..24000]) < 0.005);
    assert!(rms(&x[30000..]) > 0.05);
}

#[test]
fn follow_only_hears_the_input_near_the_pitch() {
    let input = |i: usize| 0.5 * (2.0 * PI * 3000.0 * i as f64 / SR).sin();
    let far = mono(Run {
        input: Some(&input),
        seconds: 1.0,
        ..Run::new(one(&[
            ("duck_follow", 100.0),
            ("react", 0.02),
            ("select", 20.0),
            ("mix", 100.0),
        ]))
    });
    assert!(rms(&far[24000..]) < 0.01);
}

#[test]
fn duck_makes_the_generator_quieter_while_the_input_is_loud() {
    let x = mono(Run {
        input: Some(&late_sine),
        seconds: 1.0,
        ..Run::new(one(&[
            ("duck_follow", -100.0),
            ("react", 0.02),
            ("select", 4.0),
        ]))
    });
    assert!(rms(&x[6000..24000]) > 0.1);
    assert!(rms(&x[30000..]) < rms(&x[6000..24000]) * 0.3);
}

#[test]
fn react_0_follows_the_input_instantly() {
    let input = |i: usize| 0.5 * (2.0 * PI * 440.0 * i as f64 / SR).sin();
    let x = mono(Run {
        input: Some(&input),
        seconds: 1.0,
        ..Run::new(one(&[
            ("duck_follow", 100.0),
            ("react", 0.0),
            ("select", 1.0),
        ]))
    });
    assert!(share_at(&x, 440.0) < 0.9);
    assert!(share_at(&x, 1320.0) > 0.01);
}

#[test]
fn sixteen_generators_of_every_source_stay_bounded() {
    let mut over = vec![
        ("generators", 16.0),
        ("gain", -10.0),
        ("tri_gain", 100.0),
        ("rect_gain", 100.0),
        ("noise_gain", 100.0),
        ("sine_timbre", 100.0),
        ("rect_timbre", 50.0),
    ];
    let mut s = settings_of(&over);
    for g in 1..=16 {
        s.set(&format!("g{g}_pitch"), 60.0 * f64::from(g) * 1.5);
        s.set(&format!("g{g}_gain"), 0.0);
    }
    over.clear();
    let (l, r) = render(Run::new(s));
    assert!(l.iter().chain(&r).all(|v| v.is_finite()));
    assert!(peak(&l) < 4.0);
    assert!(rms(&l) > 0.05);
}

#[test]
fn is_deterministic() {
    let o = [("generators", 3.0), ("noise_gain", 50.0)];
    assert_eq!(mono_for(&o, 0.5), mono_for(&o, 0.5));
}

#[test]
fn four_channels_one_generator_everywhere_four_one_each() {
    let run = |generators: f64| {
        let mut g = GenBank::new(SR, GEN_SEED, 4);
        g.prime(generators);
        let v = settings_of(&[("generators", generators), ("spread", 0.0)]);
        let p = bank_params(&v);
        let outs = render_bank(4, 12000, |o, ins, len| g.process(o, ins, &p, len));
        outs.iter().map(|o| rms(&o[6000..])).collect::<Vec<_>>()
    };
    let one_g = run(1.0);
    assert_close(one_g[1], one_g[0], 3);
    assert_close(one_g[3], one_g[0], 3);
    let four = run(4.0);
    assert!(four.iter().all(|&r| r > 0.01));
    assert_close(one_g[0] / four[0], 0.5, 1);
}

#[test]
fn shape_folds_from_nothing_to_eight_crests() {
    assert_eq!(gen_fold_drive(0.0), 0.0);
    assert_close(gen_fold_drive(1.0), GEN_MAX_FOLD, 9);
    assert_close(gen_fold_drive(2.0), GEN_MAX_FOLD, 9);
    for x in [-1.5, -0.3, 0.0, 0.7, 2.0] {
        assert_eq!(gen_fold(x, 0.0), x);
    }
    // Small drives are a soft saturation: close to x, a little below it.
    assert_close(gen_fold(0.5, 0.01), 0.5, 4);
    assert_close(gen_fold(1.0, 1.0), 1f64.sin(), 9);
    // A full-scale peak at 100 % comes back down (folded), never above 1.
    for i in -100..=100 {
        assert!(gen_fold(f64::from(i) * 0.01, GEN_MAX_FOLD).abs() <= 1.0);
    }
}

#[test]
fn shape_brightens_at_about_the_same_level() {
    let at = |shape: f64| mono_for(&[("g1_pitch", 220.0), ("shape", shape)], 0.5);
    let off = at(0.0);
    let centroids: Vec<f64> = [0.0, 30.0, 60.0, 100.0]
        .iter()
        .map(|&v| spectral_centroid(&at(v), SR))
        .collect();
    for w in centroids.windows(2) {
        assert!(w[1] > w[0] * 1.1, "{centroids:?}");
    }
    let level = rms(&at(100.0)) / rms(&off);
    assert!((0.5..1.5).contains(&level), "{level}");
}

#[test]
fn shape_is_continuous_from_zero() {
    let a = mono_for(&[("shape", 0.0)], 0.5);
    let b = mono_for(&[("shape", 1.0)], 0.5);
    let diff = a
        .iter()
        .zip(&b)
        .fold(0.0f32, |m, (x, y)| m.max((x - y).abs()));
    assert!(diff < 1e-3, "{diff}");
}

#[test]
fn shape_adds_each_generators_own_to_the_global_one() {
    let both = mono_for(&[("shape", 20.0), ("g1_shape", 40.0)], 0.5);
    let global = mono_for(&[("shape", 60.0)], 0.5);
    let own = mono_for(&[("g1_shape", 60.0)], 0.5);
    for i in (0..both.len()).step_by(97) {
        assert!((both[i] - global[i]).abs() < 1e-6);
        assert!((own[i] - global[i]).abs() < 1e-6);
    }
}

#[test]
fn shape_is_held_back_on_high_pitches() {
    // At 7 kHz Carson's limit leaves almost no room: Shape 100 % stays close to the plain sine.
    let plain = spectral_centroid(&mono_for(&[("g1_pitch", 7000.0)], 0.5), SR);
    let folded = spectral_centroid(
        &mono_for(&[("g1_pitch", 7000.0), ("shape", 100.0)], 0.5),
        SR,
    );
    assert!(folded < SR * 0.45);
    assert!(folded / plain < 2.2, "{plain} {folded}");
}

// Quantize.

fn quantized_hz(over: &[(&str, f64)], grid: Option<(&str, &str)>) -> f64 {
    rising_zero_crossings(&mono(Run {
        seconds: 1.0,
        grid,
        ..Run::new(one(over))
    })) as f64
}

#[test]
fn quantize_off_plays_the_pitch_on_the_nearest_semitone() {
    assert!((quantized_hz(&[("g1_pitch", 450.0)], None) - 450.0).abs() <= 1.0);
    let on = quantized_hz(&[("g1_pitch", 450.0), ("quantize", 1.0)], None);
    assert!((on - 440.0).abs() <= 1.0, "{on}");
}

#[test]
fn quantize_takes_pitch_times_ratio_to_a_harmonic_or_a_scale_note() {
    let h = quantized_hz(
        &[("g1_pitch", 170.0), ("quantize", 1.0)],
        Some(("harmonic", "A")),
    );
    assert!((h - 165.0).abs() <= 1.0, "{h}");
    // 233 Hz × 2 = A♯4, between A and B of C major: A4.
    let s = quantized_hz(
        &[("g1_pitch", 233.08), ("ratio", 2.0), ("quantize", 1.0)],
        Some(("major", "C")),
    );
    assert!((s - 440.0).abs() <= 1.0, "{s}");
}

#[test]
fn a_modulated_pitch_moves_only_from_note_to_note() {
    // The pitch sweeps 430 → 470 Hz over a second, a block at a time.
    let mut g = GenBank::new(SR, GEN_SEED, 2);
    let v = one(&[("quantize", 1.0)]);
    g.prime(1.0);
    let n = SR as usize;
    let mut l = vec![0.0f32; n];
    let mut r = vec![0.0f32; n];
    let mut off = 0;
    while off < n {
        let pitch = [(430.0 + 40.0 * off as f64 / n as f64) as f32];
        let mut p = bank_params(&v);
        p.pitch[0] = &pitch;
        let len = BLOCK.min(n - off);
        g.process(
            &mut [&mut l[off..off + len], &mut r[off..off + len]],
            &[None, None],
            &p,
            len,
        );
        off += BLOCK;
    }
    // 440 Hz until the sweep passes the quarter tone above it (452.9 Hz), then 466.2 Hz.
    let q = n / 4;
    let first = rising_zero_crossings(&l[..q]) as f64 * 4.0;
    let last = rising_zero_crossings(&l[n - q..]) as f64 * 4.0;
    assert!((first - 440.0).abs() <= 4.0, "{first}");
    assert!((last - 466.16).abs() <= 4.0, "{last}");
}

/// Renders `n` samples on `channels` channels with nothing on the input.
fn render_bank(
    channels: usize,
    n: usize,
    mut process: impl FnMut(&mut [&mut [f32]], &[Option<&[f32]>], usize),
) -> Vec<Vec<f32>> {
    let mut outs = vec![vec![0.0; n]; channels];
    let ins = vec![None; channels];
    for s in (0..n).step_by(BLOCK) {
        let len = BLOCK.min(n - s);
        let mut views: Vec<&mut [f32]> = outs.iter_mut().map(|o| &mut o[s..s + len]).collect();
        process(&mut views, &ins, len);
    }
    outs
}
