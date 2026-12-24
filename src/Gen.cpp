#include "Gen.hpp"

// 1.0 in the engine is 5 V.
static const float VOLTS = 5.f;
// A CV of 10 V moves a parameter over its whole range.
static const float CV_RANGE = 10.f;

float ratioOf(float param) {
	return 4.f * param * param;
}

float reactOf(float param) {
	return 5.f * param * param * param;
}

static const char* const NOTES[] = {"C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"};

std::string noteName(float hz) {
	if (!(hz > 0.f))
		return "";
	float semitones = 69.f + 12.f * std::log2(hz / 440.f);
	int note = std::round(semitones);
	int cents = std::round(100.f * (semitones - note));
	std::string s = NOTES[eucMod(note, 12)] + std::to_string(eucDiv(note, 12) - 1);
	if (cents)
		s += string::f(" %+d ct", cents);
	return s;
}

// value = scale × param^power: fine steps near 0, and 0 itself.
struct PowerQuantity : ParamQuantity {
	float power = 1.f;
	float scale = 1.f;
	float getDisplayValue() override {
		return scale * std::pow(getValue(), power);
	}
	void setDisplayValue(float v) override {
		setImmediateValue(std::pow(std::max(v, 0.f) / scale, 1.f / power));
	}
};

// Octaves from A4, shown in Hz with the nearest note; takes a frequency or a note (F#3).
struct PitchQuantity : ParamQuantity {
	std::string getUnit() override {
		return " Hz (" + noteName(getDisplayValue()) + ")";
	}
	void setDisplayValueString(std::string s) override {
		s = string::trim(s);
		static const int STEPS[] = {9, 11, 0, 2, 4, 5, 7};
		int letter = s.empty() ? -1 : std::toupper(s[0]) - 'A';
		if (letter >= 0 && letter < 7 && s.size() > 1) {
			size_t i = 1;
			int note = STEPS[letter];
			if (s[i] == '#' || s[i] == 'b')
				note += s[i++] == '#' ? 1 : -1;
			char* end;
			long octave = std::strtol(s.c_str() + i, &end, 10);
			if (i < s.size() && *end == '\0' && octave >= -2 && octave <= 12) {
				setImmediateValue((note + 12 * (octave + 1) - 69) / 12.f);
				return;
			}
		}
		ParamQuantity::setDisplayValueString(s);
	}
};

// Each generator's own Gain until it is changed (dB).
static const float LOCAL_GAINS[GEN_MAX] = {0, -6, -9.5, -12, -14, -15.5, -17, -18, -19, -20, -21, -21.5, -22.5, -23, -23.5, -24};

Gen::Gen() {
	config(PARAMS_LEN, INPUTS_LEN, OUTPUTS_LEN, LIGHTS_LEN);

	ParamQuantity* generators = configParam(GENERATORS, 1.f, GEN_MAX, 4.f, "Generators");
	generators->snapEnabled = true;
	configGlobal(GENERATORS, generators, "How many generators play. A disc added or removed changes it too.");
	PowerQuantity* ratio = configParam<PowerQuantity>(RATIO, 0.f, 1.f, 0.5f, "Ratio", "×");
	ratio->power = 2.f;
	ratio->scale = 4.f;
	configGlobal(RATIO, ratio, "Multiplies every pitch. Near 0× the generators become slow clicks.");
	configGlobal(SHAPE, configParam(SHAPE, 0.f, 100.f, 0.f, "Shape", " %"), "Wavefolder: from smooth to bright, metallic and vocal.");
	configGlobal(SPREAD, configParam(SPREAD, 0.f, 100.f, 0.f, "Spread", " %"), "How far each generator reaches the other channels.");
	configGlobal(GAIN, configParam(GAIN, -60.f, 12.f, -10.f, "Gain", " dB"), "Level of all generators together.");
	configGlobal(SINE_GAIN, configParam(SINE_GAIN, 0.f, 100.f, 100.f, "Sine level", " %"), "The sine in each generator's waveform.");
	configGlobal(TRI_GAIN, configParam(TRI_GAIN, 0.f, 100.f, 0.f, "Triangle level", " %"), "The triangle (or saw) in each generator's waveform.");
	configGlobal(RECT_GAIN, configParam(RECT_GAIN, 0.f, 100.f, 0.f, "Rectangle level", " %"), "The rectangle (pulse) in each generator's waveform.");
	configGlobal(NOISE_GAIN, configParam(NOISE_GAIN, 0.f, 100.f, 0.f, "Noise level", " %"), "The filtered noise in each generator's waveform.");
	configGlobal(SINE_TIMBRE, configParam(SINE_TIMBRE, 0.f, 100.f, 0.f, "Sine timbre", " %"), "Phase modulation of the sine by itself: from pure to a bright buzz.");
	configGlobal(TRI_TIMBRE, configParam(TRI_TIMBRE, 0.f, 100.f, 100.f, "Triangle timbre", " %"), "0 % is a saw, 100 % a triangle.");
	configGlobal(RECT_TIMBRE, configParam(RECT_TIMBRE, 0.f, 100.f, 0.f, "Rectangle timbre", " %"), "0 % is a square, 100 % a click of one sample.");
	configGlobal(NOISE_TIMBRE, configParam(NOISE_TIMBRE, 0.f, 100.f, 50.f, "Noise timbre", " %"), "0 % is a low-pass, 100 % a narrow band that almost sings the pitch.");
	configGlobal(DUCK_FOLLOW, configParam(DUCK_FOLLOW, -100.f, 100.f, 0.f, "Duck/Follow", " %"), "Above 0 the generators follow the input around their pitch, below 0 they duck under it.");
	PowerQuantity* react = configParam<PowerQuantity>(REACT, 0.f, 1.f, std::cbrt(0.1f / 5.f), "React", " s");
	react->power = 3.f;
	react->scale = 5.f;
	configGlobal(REACT, react, "How fast Duck/Follow reacts to the input.");
	configGlobal(SELECT, configParam(SELECT, std::log2(0.5f), std::log2(100.f), 2.f, "Select", " Q", 2.f), "How narrowly each generator listens to the input around its pitch.");
	configGlobal(MIX, configParam(MIX, 0.f, 100.f, 100.f, "Mix", " %"), "The input (0 %) or the generators (100 %).");
	configGlobal(QUANTIZE, configSwitch(QUANTIZE, 0.f, 1.f, 0.f, "Quantize", {"Off", "On"}), "Every pitch goes to the nearest note of Scale.");

	for (int k = 0; k < GEN_MAX; k++) {
		std::string name = string::f("Generator %d ", k + 1);
		configParam<PitchQuantity>(PITCH_PARAMS + k, std::log2(20.f / 440.f), std::log2(8000.f / 440.f), std::log2((k + 1) / 4.f), name + "pitch", " Hz", 2.f, 440.f);
		configParam(LOCAL_GAIN_PARAMS + k, -60.f, 0.f, LOCAL_GAINS[k], name + "gain", " dB");
		configParam(LOCAL_SPREAD_PARAMS + k, 0.f, 100.f, 0.f, name + "spread", " %");
		configParam(LOCAL_SHAPE_PARAMS + k, 0.f, 100.f, 0.f, name + "shape", " %");
	}

	// The order of the engine's GRIDS.
	configSwitch(QUANTIZE_TO_PARAM, 0.f, 13.f, 0.f, "Scale", {"Semitone", "Quarter tone", "Harmonic series", "Major", "Minor", "Major pentatonic", "Minor pentatonic", "Whole tone", "Chromatic", "Dorian", "Phrygian", "Lydian", "Mixolydian", "Locrian"});
	configSwitch(ROOT_PARAM, 0.f, 11.f, 9.f, "Root", std::vector<std::string>(NOTES, NOTES + 12));
	configSwitch(Y_AXIS_PARAM, 0.f, 1.f, Y_SPREAD, "Y axis", {"Gain", "Spread"});
	// Randomize changes the sound, not its level, its scale or how CV is patched.
	for (int id : {(int) GAIN, (int) MIX, (int) DUCK_FOLLOW, (int) QUANTIZE, (int) QUANTIZE_TO_PARAM, (int) ROOT_PARAM, (int) Y_AXIS_PARAM})
		paramQuantities[id]->randomizeEnabled = false;

	configInput(AUDIO_INPUT, "Audio")->description = "Mix blends it with the generators; Duck/Follow listens to it.";
	configInput(PITCH_INPUT, "Pitch (1 V/oct)");
	configInput(LOCAL_GAIN_INPUT, "Gain (1 V is 6 dB)");
	configInput(LOCAL_SPREAD_INPUT, "Spread (10 V is 100 %)");
	configInput(LOCAL_SHAPE_INPUT, "Shape (10 V is 100 %)");
	for (int i = PITCH_INPUT; i <= LOCAL_SHAPE_INPUT; i++)
		inputInfos[i]->description = "Channel 1 moves generator 1, channel 2 generator 2… A mono cable moves them all.";
	configOutput(LEFT_OUTPUT, "Left (channel 1)")->description = "Channels 1 and 2 together while Right has no cable.";
	configOutput(RIGHT_OUTPUT, "Right (channel 2)");
	configOutput(POLY_OUTPUT, "All channels (polyphonic)")->description = "The module's menu sets how many there are.";

	p = GenParams();
	engine = gen_new(48000.0, DEFAULT_CHANNELS);
}

Gen::~Gen() {
	gen_free(engine);
}

void Gen::configGlobal(Global g, ParamQuantity* q, const char* description) {
	q->description = description;
	low[g] = q->minValue;
	high[g] = q->maxValue;
	configParam(CV_PARAMS + g, -1.f, 1.f, 0.f, q->name + " CV", " %", 0.f, 100.f)->randomizeEnabled = false;
	configInput(CV_INPUTS + g, q->name)->description = "Its attenuverter sets how far 10 V moves it: 100 % is the whole range.";
}

void Gen::onReset(const ResetEvent& e) {
	Module::onReset(e);
	channels = DEFAULT_CHANNELS;
}

json_t* Gen::dataToJson() {
	json_t* rootJ = json_object();
	json_object_set_new(rootJ, "channels", json_integer(channels));
	return rootJ;
}

void Gen::dataFromJson(json_t* rootJ) {
	json_t* channelsJ = json_object_get(rootJ, "channels");
	if (json_is_integer(channelsJ))
		channels = clamp((int) json_integer_value(channelsJ), 1, PORT_MAX_CHANNELS);
}

int Gen::count() {
	return clamp((int) std::round(params[GENERATORS].getValue()), 1, GEN_MAX);
}

void Gen::process(const ProcessArgs& args) {
	Input& audio = inputs[AUDIO_INPUT];
	// The channels of the block are those at its start.
	if (frame == 0)
		inChannels = audio.getChannels();
	for (int c = 0; c < inChannels; c++)
		in[c * GEN_FRAMES + frame] = audio.getVoltage(c) / VOLTS;

	int n = engineChannels;
	float left = out[frame] * VOLTS;
	float right = n > 1 ? out[GEN_FRAMES + frame] * VOLTS : left;
	// Left alone: both channels, as loud as one for a generator that plays on both.
	if (n > 1 && !outputs[RIGHT_OUTPUT].isConnected())
		left = (left + right) * float(M_SQRT1_2);
	outputs[LEFT_OUTPUT].setVoltage(left);
	outputs[RIGHT_OUTPUT].setVoltage(right);
	if (outputs[POLY_OUTPUT].isConnected()) {
		outputs[POLY_OUTPUT].setChannels(std::max(n, 1));
		for (int c = 0; c < n; c++)
			outputs[POLY_OUTPUT].setVoltage(out[c * GEN_FRAMES + frame] * VOLTS, c);
	}

	if (++frame == GEN_FRAMES) {
		frame = 0;
		render(args.sampleRate);
	}
}

// Bypassed: the input goes through.
void Gen::processBypass(const ProcessArgs& args) {
	Input& audio = inputs[AUDIO_INPUT];
	int n = std::max(audio.getChannels(), 1);
	outputs[LEFT_OUTPUT].setVoltage(audio.getVoltage(0));
	outputs[RIGHT_OUTPUT].setVoltage(audio.getVoltage(n > 1 ? 1 : 0));
	outputs[POLY_OUTPUT].setChannels(n);
	for (int c = 0; c < n; c++)
		outputs[POLY_OUTPUT].setVoltage(audio.getVoltage(c), c);
}

// A parameter with its CV.
float Gen::global(Global g) {
	float v = params[g].getValue();
	Input& cv = inputs[CV_INPUTS + g];
	if (cv.isConnected())
		v += params[CV_PARAMS + g].getValue() * cv.getVoltage() / CV_RANGE * (high[g] - low[g]);
	return clamp(v, low[g], high[g]);
}

void Gen::render(float sampleRate) {
	int n = channels;
	if (n != engineChannels || sampleRate != engineRate) {
		gen_configure(engine, sampleRate, n);
		engineChannels = n;
		engineRate = sampleRate;
	}
	int grid = std::round(params[QUANTIZE_TO_PARAM].getValue());
	int root = std::round(params[ROOT_PARAM].getValue());
	if (grid != engineGrid || root != engineRoot) {
		gen_set_quantize(engine, grid, root);
		engineGrid = grid;
		engineRoot = root;
	}

	p.generators = global(GENERATORS);
	p.quantize = global(QUANTIZE);
	p.mix = global(MIX);
	p.gain = global(GAIN);
	p.spread = global(SPREAD);
	p.shape = global(SHAPE);
	p.ratio = ratioOf(global(RATIO));
	p.sineGain = global(SINE_GAIN);
	p.triGain = global(TRI_GAIN);
	p.rectGain = global(RECT_GAIN);
	p.noiseGain = global(NOISE_GAIN);
	p.sineTimbre = global(SINE_TIMBRE);
	p.triTimbre = global(TRI_TIMBRE);
	p.rectTimbre = global(RECT_TIMBRE);
	p.noiseTimbre = global(NOISE_TIMBRE);
	p.duckFollow = global(DUCK_FOLLOW);
	p.react = reactOf(global(REACT));
	p.select = std::exp2(global(SELECT));
	for (int k = 0; k < GEN_MAX; k++) {
		float octaves = params[PITCH_PARAMS + k].getValue() + inputs[PITCH_INPUT].getPolyVoltage(k);
		p.pitch[k] = 440.f * std::exp2(clamp(octaves, -20.f, 5.5f));
		p.localGain[k] = clamp(params[LOCAL_GAIN_PARAMS + k].getValue() + 6.f * inputs[LOCAL_GAIN_INPUT].getPolyVoltage(k), -60.f, 12.f);
		p.localSpread[k] = clamp(params[LOCAL_SPREAD_PARAMS + k].getValue() + 10.f * inputs[LOCAL_SPREAD_INPUT].getPolyVoltage(k), 0.f, 100.f);
		p.localShape[k] = clamp(params[LOCAL_SHAPE_PARAMS + k].getValue() + 10.f * inputs[LOCAL_SHAPE_INPUT].getPolyVoltage(k), 0.f, 100.f);
	}
	gen_process(engine, &p, in, inChannels, out, GEN_FRAMES);
}
