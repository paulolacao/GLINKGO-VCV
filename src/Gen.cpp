#include "plugin.hpp"
#include "engine.hpp"

// First working version: a few of Gen's controls, to prove the engine inside Rack. The other
// parameters, their CV and the disc area come next.
struct Gen : Module {
	enum ParamId { GENERATORS_PARAM, RATIO_PARAM, SHAPE_PARAM, GAIN_PARAM, PARAMS_LEN };
	enum InputId { AUDIO_INPUT, PITCH_INPUT, INPUTS_LEN };
	enum OutputId { LEFT_OUTPUT, RIGHT_OUTPUT, POLY_OUTPUT, OUTPUTS_LEN };
	enum LightId { LIGHTS_LEN };

	// 1.0 in the engine is 5 V.
	static constexpr float VOLTS = 5.f;
	static const int CHANNELS = 2;

	GenEngine* engine = NULL;
	GenParams p;
	// The engine renders blocks: what arrives fills `in` while the last block plays from `out`.
	float in[PORT_MAX_CHANNELS][GEN_FRAMES] = {};
	float out[CHANNELS * GEN_FRAMES] = {};
	int frame = 0;

	Gen() {
		config(PARAMS_LEN, INPUTS_LEN, OUTPUTS_LEN, LIGHTS_LEN);
		configParam(GENERATORS_PARAM, 1.f, GEN_MAX, 4.f, "Generators")->snapEnabled = true;
		configParam(RATIO_PARAM, -3.f, 2.f, 0.f, "Ratio", "×", 2.f);
		configParam(SHAPE_PARAM, 0.f, 100.f, 0.f, "Shape", " %");
		configParam(GAIN_PARAM, -60.f, 12.f, -10.f, "Gain", " dB");
		configInput(AUDIO_INPUT, "Audio");
		configInput(PITCH_INPUT, "Pitch (1 V/oct, one channel per generator)");
		configOutput(LEFT_OUTPUT, "Left");
		configOutput(RIGHT_OUTPUT, "Right");
		configOutput(POLY_OUTPUT, "All channels (polyphonic)");

		p = GenParams();
		p.mix = 100.f;
		p.sineGain = 100.f;
		p.triTimbre = 100.f;
		p.noiseTimbre = 50.f;
		p.react = 0.1f;
		p.select = 4.f;
		for (int k = 0; k < GEN_MAX; k++)
			p.localGain[k] = std::max(-60.f, -20.f * std::log10(k + 1.f));
	}

	~Gen() {
		gen_free(engine);
	}

	void onSampleRateChange(const SampleRateChangeEvent& e) override {
		setSampleRate(e.sampleRate);
	}

	void setSampleRate(float sampleRate) {
		GenEngine* old = engine;
		engine = gen_new(sampleRate, CHANNELS);
		gen_free(old);
	}

	void process(const ProcessArgs& args) override {
		if (!engine)
			setSampleRate(args.sampleRate);

		int channels = inputs[AUDIO_INPUT].getChannels();
		for (int c = 0; c < channels; c++)
			in[c][frame] = inputs[AUDIO_INPUT].getVoltage(c) / VOLTS;

		outputs[LEFT_OUTPUT].setVoltage(out[frame] * VOLTS);
		outputs[RIGHT_OUTPUT].setVoltage(out[GEN_FRAMES + frame] * VOLTS);
		outputs[POLY_OUTPUT].setChannels(CHANNELS);
		for (int c = 0; c < CHANNELS; c++)
			outputs[POLY_OUTPUT].setVoltage(out[c * GEN_FRAMES + frame] * VOLTS, c);

		if (++frame == GEN_FRAMES) {
			frame = 0;
			render(channels);
		}
	}

	void render(int channels) {
		p.generators = params[GENERATORS_PARAM].getValue();
		p.ratio = dsp::exp2_taylor5(params[RATIO_PARAM].getValue());
		p.shape = params[SHAPE_PARAM].getValue();
		p.gain = params[GAIN_PARAM].getValue();
		for (int k = 0; k < GEN_MAX; k++) {
			float v = clamp(inputs[PITCH_INPUT].getPolyVoltage(k), -10.f, 10.f);
			p.pitch[k] = 110.f * (k + 1) * std::pow(2.f, v);
		}
		gen_process(engine, &p, in[0], channels, out, GEN_FRAMES);
	}
};

struct GenWidget : ModuleWidget {
	GenWidget(Gen* module) {
		setModule(module);
		setPanel(createPanel(asset::plugin(pluginInstance, "res/Gen.svg")));
		const float x = 15.24f;
		addParam(createParamCentered<RoundBlackSnapKnob>(mm2px(Vec(x, 22)), module, Gen::GENERATORS_PARAM));
		addParam(createParamCentered<RoundBlackKnob>(mm2px(Vec(x, 37)), module, Gen::RATIO_PARAM));
		addParam(createParamCentered<RoundBlackKnob>(mm2px(Vec(x, 52)), module, Gen::SHAPE_PARAM));
		addParam(createParamCentered<RoundBlackKnob>(mm2px(Vec(x, 67)), module, Gen::GAIN_PARAM));
		addInput(createInputCentered<PJ301MPort>(mm2px(Vec(8, 86)), module, Gen::AUDIO_INPUT));
		addInput(createInputCentered<PJ301MPort>(mm2px(Vec(22.48, 86)), module, Gen::PITCH_INPUT));
		addOutput(createOutputCentered<PJ301MPort>(mm2px(Vec(8, 100)), module, Gen::LEFT_OUTPUT));
		addOutput(createOutputCentered<PJ301MPort>(mm2px(Vec(22.48, 100)), module, Gen::RIGHT_OUTPUT));
		addOutput(createOutputCentered<PJ301MPort>(mm2px(Vec(x, 114)), module, Gen::POLY_OUTPUT));
	}
};

Model* modelGen = createModel<Gen, GenWidget>("Gen");
