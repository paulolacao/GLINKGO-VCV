//! Gen's sound engine for the VCV Rack module: a bank of up to 16 always-on generators, and the C
//! API the plugin calls (see `src/engine.hpp`).

pub mod bank;
pub mod biquad;
pub mod channels;
pub mod engine;
pub mod math;
pub mod oscillator;
pub mod pitch_grid;

pub mod ffi;
