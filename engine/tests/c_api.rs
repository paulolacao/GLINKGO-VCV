//! The engine and its C API: the same sound as the bank, whatever arrives.

mod common;

use common::*;
use glinkgo_gen::bank::{GEN_MAX, GEN_SEED, GenBank, GenBankParams};
use glinkgo_gen::engine::{MAX_FRAMES, Params};
use glinkgo_gen::ffi::{gen_configure, gen_free, gen_new, gen_process, gen_set_quantize};

const SR: f64 = 48000.0;

fn params(s: &Settings) -> Params {
    let k = |id| s.k(id)[0];
    let own = |id| std::array::from_fn(|g| s.unit(id, g)[0]);
    Params {
        generators: k("generators"),
        quantize: k("quantize"),
        mix: k("mix"),
        gain: k("gain"),
        spread: k("spread"),
        shape: k("shape"),
        ratio: k("ratio"),
        sine_gain: k("sine_gain"),
        tri_gain: k("tri_gain"),
        rect_gain: k("rect_gain"),
        noise_gain: k("noise_gain"),
        sine_timbre: k("sine_timbre"),
        tri_timbre: k("tri_timbre"),
        rect_timbre: k("rect_timbre"),
        noise_timbre: k("noise_timbre"),
        duck_follow: k("duck_follow"),
        react: k("react"),
        select: k("select"),
        pitch: own("g#_pitch"),
        local_gain: own("g#_gain"),
        local_spread: own("g#_spread"),
        local_shape: own("g#_shape"),
    }
}

/// `blocks` blocks through the C API, `input(sample)` on `sources` channels.
fn render(
    channels: usize,
    blocks: usize,
    sources: usize,
    input: impl Fn(usize) -> f32,
    params: impl Fn(usize) -> Params,
) -> Vec<Vec<f32>> {
    // SAFETY: the engine is live until `gen_free`, used from here only, and the buffers hold
    // every channel's block.
    unsafe {
        let g = gen_new(SR, channels as u32);
        gen_set_quantize(g, 3, 0);
        let mut outs = vec![Vec::new(); channels];
        for b in 0..blocks {
            let x: Vec<f32> = (0..sources * MAX_FRAMES)
                .map(|i| input(b * MAX_FRAMES + i % MAX_FRAMES))
                .collect();
            let mut y = vec![0.0f32; channels * MAX_FRAMES];
            gen_process(
                g,
                &params(b),
                x.as_ptr(),
                sources as u32,
                y.as_mut_ptr(),
                MAX_FRAMES as u32,
            );
            for (o, y) in outs.iter_mut().zip(y.chunks_exact(MAX_FRAMES)) {
                o.extend_from_slice(y);
            }
        }
        gen_free(g);
        outs
    }
}

#[test]
fn the_c_api_plays_exactly_the_bank() {
    let s = settings_of(&[
        ("generators", 7.0),
        ("tri_gain", 40.0),
        ("noise_gain", 30.0),
        ("shape", 35.0),
        ("spread", 20.0),
        ("quantize", 1.0),
        ("duck_follow", 50.0),
    ]);
    let input = |i: usize| (i as f32 * 0.03).sin() * 0.4;
    for channels in [1, 2, 16] {
        let got = render(channels, 300, 1, input, |_| params(&s));
        let mut bank = GenBank::new(SR, GEN_SEED, channels);
        bank.set_quantize(glinkgo_gen::pitch_grid::PitchGrid::from_choice("major"), 0);
        let mut p = GenBankParams {
            generators: s.k("generators"),
            mix: s.k("mix"),
            ..Default::default()
        };
        for g in 0..GEN_MAX {
            p.gain[g] = s.k("gain");
            p.spread[g] = s.k("spread");
            p.ratio[g] = s.k("ratio");
            p.sine_gain[g] = s.k("sine_gain");
            p.tri_gain[g] = s.k("tri_gain");
            p.noise_gain[g] = s.k("noise_gain");
            p.sine_timbre[g] = s.k("sine_timbre");
            p.tri_timbre[g] = s.k("tri_timbre");
            p.noise_timbre[g] = s.k("noise_timbre");
            p.duck_follow[g] = s.k("duck_follow");
            p.react[g] = s.k("react");
            p.select[g] = s.k("select");
            p.shape[g] = s.k("shape");
            p.quantize[g] = s.k("quantize");
            p.pitch[g] = s.unit("g#_pitch", g);
            p.local_gain[g] = s.unit("g#_gain", g);
        }
        let mut want = vec![vec![0.0f32; 300 * MAX_FRAMES]; channels];
        for b in 0..300 {
            let at = b * MAX_FRAMES;
            let x: Vec<f32> = (at..at + MAX_FRAMES).map(input).collect();
            let mut outs: Vec<&mut [f32]> = want
                .iter_mut()
                .map(|o| &mut o[at..at + MAX_FRAMES])
                .collect();
            bank.process(&mut outs, &vec![Some(&x[..]); channels], &p, MAX_FRAMES);
        }
        assert!(rms(&want[0]) > 0.01);
        assert_eq!(got, want, "{channels} channels");
    }
}

#[test]
fn a_jump_of_a_parameter_glides_over_the_block() {
    let at = |gain| {
        params(&settings_of(&[
            ("generators", 1.0),
            ("gain", gain),
            ("g1_pitch", 100.0),
        ]))
    };
    let x = render(
        2,
        400,
        0,
        |_| 0.0,
        |b| at(if b / 50 % 2 == 0 { -10.0 } else { 0.0 }),
    );
    let steady = render(2, 400, 0, |_| 0.0, |_| at(0.0));
    let jump = |x: &[f32]| {
        x.windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f32::max)
    };
    assert!(jump(&x[0]) < jump(&steady[0]) * 3.0, "{}", jump(&x[0]));
}

#[test]
fn more_input_channels_than_the_banks_are_folded() {
    let s = settings_of(&[("mix", 0.0)]);
    let one = render(2, 20, 2, |i| (i as f32 * 0.05).sin() * 0.1, |_| params(&s));
    let two = render(2, 20, 4, |i| (i as f32 * 0.05).sin() * 0.1, |_| params(&s));
    for (a, b) in one[0].iter().zip(&two[0]) {
        assert!((2.0 * a - b).abs() < 1e-6);
    }
}

#[test]
fn stays_finite_at_the_extremes_and_recovers_from_bad_values() {
    let loud = [
        ("generators", 16.0),
        ("gain", 12.0),
        ("shape", 100.0),
        ("spread", 100.0),
        ("sine_timbre", 100.0),
        ("tri_gain", 100.0),
        ("rect_gain", 100.0),
        ("noise_gain", 100.0),
        ("rect_timbre", 100.0),
        ("noise_timbre", 100.0),
        ("tri_timbre", 0.0),
        ("select", 100.0),
        ("react", 0.0),
        ("duck_follow", 100.0),
    ];
    for hz in [0.0, 0.001, 20.0, 8000.0, 40000.0] {
        for ratio in [0.0, 4.0] {
            let mut s = settings_of(&loud);
            s.set("ratio", ratio);
            for g in 1..=16 {
                s.set(&format!("g{g}_pitch"), hz);
            }
            let input = |i: usize| match i {
                100 => f32::NAN,
                200 => f32::INFINITY,
                _ => (i as f32 * 0.1).sin(),
            };
            for channels in [1, 2, 16] {
                let x = render(channels, 60, 3, input, |b| {
                    let mut p = params(&s);
                    if b == 10 {
                        p.gain = f32::NAN;
                        p.pitch[3] = f32::INFINITY;
                        p.generators = f32::NAN;
                    }
                    p
                });
                assert!(
                    x.iter().flatten().all(|v| v.is_finite()),
                    "{hz} Hz × {ratio}"
                );
            }
        }
    }
}

#[test]
fn channels_and_sample_rate_change_while_it_plays() {
    let p = params(&settings_of(&[("generators", 1.0), ("g1_pitch", 1000.0)]));
    let block = |g, channels: usize| {
        let mut y = vec![0.0f32; channels * MAX_FRAMES];
        // SAFETY: `g` is live and `y` holds every channel's block.
        unsafe { gen_process(g, &p, std::ptr::null(), 0, y.as_mut_ptr(), 32) };
        y
    };
    // SAFETY: the engine is live until `gen_free` and used from here only.
    unsafe {
        let g = gen_new(SR, 2);
        for (rate, channels) in [(SR, 2), (SR, 16), (96000.0, 5), (44100.0, 1)] {
            gen_configure(g, rate, channels as u32);
            for _ in 0..200 {
                block(g, channels);
            }
            let mut last = vec![];
            while (last.len() as f64) < rate {
                last.extend_from_slice(&block(g, channels)[(channels - 1) * MAX_FRAMES..]);
            }
            let hz = rising_zero_crossings(&last) as f64;
            assert!(
                (hz - 1000.0).abs() <= 2.0,
                "{hz} Hz at {rate}, {channels} channels"
            );
        }
        gen_free(g);
    }
}

#[test]
fn wrong_calls_do_nothing() {
    let p = params(&settings_of(&[]));
    let mut y = [7.0f32; 2 * MAX_FRAMES];
    // SAFETY: null pointers and refused lengths are never read or written.
    unsafe {
        gen_free(std::ptr::null_mut());
        gen_set_quantize(std::ptr::null_mut(), 0, 0);
        let out = y.as_mut_ptr();
        gen_process(std::ptr::null_mut(), &p, std::ptr::null(), 0, out, 32);
        let g = gen_new(f64::NAN, 0);
        gen_process(g, std::ptr::null(), std::ptr::null(), 0, out, 32);
        gen_process(g, &p, std::ptr::null(), 0, out, 33);
        gen_process(g, &p, std::ptr::null(), 0, out, 0);
        gen_set_quantize(g, 99, 99);
        gen_free(g);
    }
    assert_eq!(y, [7.0; 2 * MAX_FRAMES]);
}
