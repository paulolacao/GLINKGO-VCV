#pragma once
#include "plugin.hpp"
#include "engine.hpp"
#include <atomic>

// Gen: up to 16 always-on generators. The sound is the engine's (engine/, in Rust); this is its
// parameters, CV and cables.
struct Gen : Module {
	// The parameters of every generator together. Each has an attenuverter and a CV input, in the
	// same order.
	enum Global {
		GENERATORS, RATIO, SHAPE, SPREAD, GAIN,
		SINE_GAIN, TRI_GAIN, RECT_GAIN, NOISE_GAIN,
		SINE_TIMBRE, TRI_TIMBRE, RECT_TIMBRE, NOISE_TIMBRE,
		DUCK_FOLLOW, REACT, SELECT, MIX, QUANTIZE,
		GLOBALS
	};
	enum ParamId {
		GLOBAL_PARAMS,
		CV_PARAMS = GLOBAL_PARAMS + GLOBALS,
		// Each generator's own.
		PITCH_PARAMS = CV_PARAMS + GLOBALS,
		LOCAL_GAIN_PARAMS = PITCH_PARAMS + GEN_MAX,
		LOCAL_SPREAD_PARAMS = LOCAL_GAIN_PARAMS + GEN_MAX,
		LOCAL_SHAPE_PARAMS = LOCAL_SPREAD_PARAMS + GEN_MAX,
		QUANTIZE_TO_PARAM = LOCAL_SHAPE_PARAMS + GEN_MAX,
		ROOT_PARAM,
		Y_AXIS_PARAM,
		PARAMS_LEN
	};
	enum InputId {
		CV_INPUTS,
		AUDIO_INPUT = CV_INPUTS + GLOBALS,
		PITCH_INPUT, LOCAL_GAIN_INPUT, LOCAL_SPREAD_INPUT, LOCAL_SHAPE_INPUT,
		INPUTS_LEN
	};
	enum OutputId { LEFT_OUTPUT, RIGHT_OUTPUT, POLY_OUTPUT, OUTPUTS_LEN };
	enum LightId { LIGHTS_LEN };
	// Y axis: what up–down in the disc area sets.
	enum YAxis { Y_GAIN, Y_SPREAD };

	static const int DEFAULT_CHANNELS = 2;

	// The channels the generators play on (chosen in the module's menu).
	std::atomic<int> channels{DEFAULT_CHANNELS};

	Gen();
	~Gen();

	void process(const ProcessArgs& args) override;
	void processBypass(const ProcessArgs& args) override;
	void onReset(const ResetEvent& e) override;
	json_t* dataToJson() override;
	void dataFromJson(json_t* rootJ) override;

	// How many generators the knob asks for.
	int count();

private:
	GenEngine* engine;
	GenParams p;
	// Set up in the engine now.
	float engineRate = 0.f;
	int engineChannels = 0;
	int engineGrid = -1;
	int engineRoot = -1;
	float low[GLOBALS];
	float high[GLOBALS];
	// The engine renders blocks: what arrives fills `in` while the last block plays from `out`.
	float in[PORT_MAX_CHANNELS * GEN_FRAMES] = {};
	int inChannels = 0;
	float out[PORT_MAX_CHANNELS * GEN_FRAMES] = {};
	int frame = 0;

	void configGlobal(Global g, ParamQuantity* q, const char* description);
	float global(Global g);
	void render(float sampleRate);
};

// Values between a parameter and what it means.
float ratioOf(float param);
float reactOf(float param);
// The note nearest to a frequency, such as "A2", or "A2 +12 ct" when it is off.
std::string noteName(float hz);
