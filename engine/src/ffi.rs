//! The C API (declared in `src/engine.hpp`). Audio is planar: channel after channel, `frames`
//! samples each.

use crate::channels::MAX_CHANNELS;
use crate::engine::{Engine, MAX_FRAMES, Params};
use std::slice;

/// A new engine; free it with [`gen_free`]. Allocates: not for the audio thread.
#[unsafe(no_mangle)]
pub extern "C" fn gen_new(sample_rate: f64, channels: u32) -> *mut Engine {
    Box::into_raw(Box::new(Engine::new(sample_rate, channels as usize)))
}

/// # Safety
/// `engine` is null, or comes from [`gen_new`] and is not used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gen_free(engine: *mut Engine) {
    if !engine.is_null() {
        // SAFETY: made by `Box::into_raw` in `gen_new`, and the caller gives it up.
        drop(unsafe { Box::from_raw(engine) });
    }
}

/// Another sample rate or number of channels (1–16). Allocates nothing.
///
/// # Safety
/// `engine` comes from [`gen_new`], and nothing else uses it during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gen_configure(engine: *mut Engine, sample_rate: f64, channels: u32) {
    // SAFETY: the caller gives a live engine that nothing else uses now.
    if let Some(engine) = unsafe { engine.as_mut() } {
        engine.configure(sample_rate, channels as usize);
    }
}

/// Quantize to (its place in the menu) and Root (semitones above C).
///
/// # Safety
/// `engine` comes from [`gen_new`], and nothing else uses it during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gen_set_quantize(engine: *mut Engine, grid: u32, root: u32) {
    // SAFETY: the caller gives a live engine that nothing else uses now.
    if let Some(engine) = unsafe { engine.as_mut() } {
        engine.set_quantize(grid as usize, root as usize);
    }
}

/// Renders `frames` samples (at most 32) of every channel into `output`. `input` holds
/// `input_channels` channels; 0 of them: nothing connected.
///
/// # Safety
/// `engine` comes from [`gen_new`], and nothing else uses it during the call; `params` points to a
/// `Params`; `input` is readable for `input_channels × frames` floats, `output` writable for the
/// engine's channels × `frames`, and they don't overlap.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gen_process(
    engine: *mut Engine,
    params: *const Params,
    input: *const f32,
    input_channels: u32,
    output: *mut f32,
    frames: u32,
) {
    let frames = frames as usize;
    // SAFETY: the caller gives a live engine that nothing else uses now, and valid parameters.
    let (Some(engine), Some(params)) = (unsafe { engine.as_mut() }, unsafe { params.as_ref() })
    else {
        return;
    };
    if output.is_null() || frames == 0 || frames > MAX_FRAMES {
        return;
    }
    let sources = if input.is_null() {
        0
    } else {
        (input_channels as usize).min(MAX_CHANNELS)
    };
    let mut ins: [&[f32]; MAX_CHANNELS] = [&[]; MAX_CHANNELS];
    for (c, x) in ins[..sources].iter_mut().enumerate() {
        // SAFETY: channel `c` is within the `input_channels × frames` floats the caller promises.
        *x = unsafe { slice::from_raw_parts(input.add(c * frames), frames) };
    }
    let channels = engine.channels();
    // SAFETY: `output` is writable for every channel, and overlaps nothing.
    let out = unsafe { slice::from_raw_parts_mut(output, channels * frames) };
    let mut outs: [&mut [f32]; MAX_CHANNELS] = Default::default();
    for (o, x) in outs.iter_mut().zip(out.chunks_exact_mut(frames)) {
        *o = x;
    }
    engine.process(&mut outs[..channels], &ins[..sources], params);
}
