#pragma once
#include <cstdint>

// The C API of the sound engine (engine/src/ffi.rs). Audio is planar: channel after channel.

static const int GEN_MAX = 16;
static const int GEN_FRAMES = 32;

// The same fields, in the same order, as `Params` in engine/src/engine.rs.
struct GenParams {
	float generators, quantize;
	float mix, gain, spread, shape, ratio;
	float sineGain, triGain, rectGain, noiseGain;
	float sineTimbre, triTimbre, rectTimbre, noiseTimbre;
	float duckFollow, react, select;
	float pitch[GEN_MAX];
	float localGain[GEN_MAX];
	float localSpread[GEN_MAX];
	float localShape[GEN_MAX];
};
static_assert(sizeof(GenParams) == (18 + 4 * GEN_MAX) * sizeof(float), "GenParams must match the engine's Params");

struct GenEngine;

extern "C" {
	// Allocates: not on the audio thread.
	GenEngine* gen_new(double sampleRate, uint32_t channels);
	void gen_free(GenEngine* engine);
	// 1 to 16 channels.
	void gen_configure(GenEngine* engine, double sampleRate, uint32_t channels);
	void gen_set_quantize(GenEngine* engine, uint32_t grid, uint32_t root);
	void gen_process(GenEngine* engine, const GenParams* params, const float* input, uint32_t inputChannels, float* output, uint32_t frames);
}
