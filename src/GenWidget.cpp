#include "DiscArea.hpp"
#include "widgets.hpp"

// The panel of design/panel-mockup.svg (24 HP): the disc area, then every parameter with its
// attenuverter and its CV input right below it. In mm.

static const float WIDTH = 24 * 5.08f;
static const float COLUMN = 12.9f;
static const float STRIPS[] = {47.6f, 79.6f};
static const float PORTS_Y = 119.5f;

static float column(float i) {
	return WIDTH / 2 + (i - 4) * COLUMN;
}

struct Control {
	Gen::Global id;
	const char* label;
	// Shown in Rack's browser.
	float preview;
};
static const Control CONTROLS[2][9] = {
	{{Gen::SINE_GAIN, "Sine", 0.8f}, {Gen::TRI_GAIN, "Triangle", 0.35f}, {Gen::RECT_GAIN, "Rect", 0.2f}, {Gen::NOISE_GAIN, "Noise", 0.1f}, {Gen::GENERATORS, "Number", 0.73f}, {Gen::RATIO, "Ratio", 0.62f}, {Gen::SHAPE, "Shape", 0.2f}, {Gen::SPREAD, "Spread", 0.1f}, {Gen::GAIN, "Gain", 0.69f}},
	{{Gen::SINE_TIMBRE, "Sine", 0.12f}, {Gen::TRI_TIMBRE, "Triangle", 1.f}, {Gen::RECT_TIMBRE, "Rect", 0.4f}, {Gen::NOISE_TIMBRE, "Noise", 0.5f}, {Gen::DUCK_FOLLOW, "Duck/Fol", 0.5f}, {Gen::REACT, "React", 0.35f}, {Gen::SELECT, "Select", 0.39f}, {Gen::MIX, "Mix", 1.f}, {Gen::QUANTIZE, "Quantize", 0.f}},
};

struct Heading {
	int strip;
	float middle;
	const char* text;
};
static const Heading HEADINGS[] = {{0, 1.5f, "SOURCE LEVEL"}, {0, 6.f, "ALL GENERATORS"}, {1, 1.5f, "SOURCE TIMBRE"}, {1, 5.f, "FOLLOWER"}, {1, 7.5f, "OUTPUT / PITCH"}};

struct PortLabel {
	float x;
	int id;
	const char* label;
};
static const PortLabel INPUTS[] = {
	{column(0), Gen::AUDIO_INPUT, "In"},
	{column(1.5f), Gen::PITCH_INPUT, "V/Oct"},
	{column(1.5f) + 10.6f, Gen::LOCAL_GAIN_INPUT, "Gain"},
	{column(1.5f) + 21.2f, Gen::LOCAL_SPREAD_INPUT, "Spread"},
	{column(1.5f) + 31.8f, Gen::LOCAL_SHAPE_INPUT, "Shape"},
};
static const PortLabel OUTPUTS[] = {
	{column(6) - 0.6f, Gen::LEFT_OUTPUT, "L"},
	{column(7) - 3.f, Gen::RIGHT_OUTPUT, "R"},
	{column(8) - 5.4f, Gen::POLY_OUTPUT, "Poly"},
};

// The panel's words, drawn once.
struct Labels : widget::Widget {
	void draw(const DrawArgs& args) override {
		drawText(args.vg, mm2px(Vec(WIDTH / 2 - 1.f, 7.4f)), "GEN", 5.4f, look::TEXT, NVG_ALIGN_RIGHT, 0.5f);
		drawText(args.vg, mm2px(Vec(WIDTH / 2 + 1.2f, 7.4f)), "glinkgo", 4.f, look::MUTED, NVG_ALIGN_LEFT);
		for (const Heading& h : HEADINGS)
			drawText(args.vg, mm2px(Vec(column(h.middle), STRIPS[h.strip] + 3.1f)), h.text, 2.2f, look::MUTED, NVG_ALIGN_CENTER, 0.2f);
		for (int s = 0; s < 2; s++) {
			for (int i = 0; i < 9; i++)
				drawText(args.vg, mm2px(Vec(column(i), STRIPS[s] + 6.4f)), CONTROLS[s][i].label, 2.75f, look::TEXT);
		}
		for (const PortLabel& p : INPUTS)
			drawText(args.vg, mm2px(Vec(p.x, PORTS_Y - 4.9f)), p.label, 2.7f, look::TEXT);
		for (const PortLabel& p : OUTPUTS)
			drawText(args.vg, mm2px(Vec(p.x, PORTS_Y - 4.9f)), p.label, 2.7f, look::INK);
		float x = column(1.5f) + 37.8f;
		drawText(args.vg, mm2px(Vec(x, PORTS_Y - 0.4f)), "per generator", 2.2f, look::CV, NVG_ALIGN_LEFT);
		drawText(args.vg, mm2px(Vec(x, PORTS_Y + 2.1f)), "(poly)", 2.2f, look::CV, NVG_ALIGN_LEFT);
	}
};

struct GenWidget : ModuleWidget {
	GenWidget(Gen* module) {
		setModule(module);
		setPanel(createPanel(asset::plugin(pluginInstance, "res/Gen.svg")));

		widget::FramebufferWidget* fb = new widget::FramebufferWidget;
		fb->box.size = box.size;
		Labels* labels = new Labels;
		labels->box.size = box.size;
		fb->addChild(labels);
		addChild(fb);

		DiscArea* area = new DiscArea;
		area->module = module;
		area->box.pos = mm2px(Vec(1.8f, 10.5f));
		area->box.size = mm2px(Vec(WIDTH - 3.6f, 35.8f));
		addChild(area);
		addChip(3.4f, 20.f, Gen::Y_AXIS_PARAM, "Y axis: ", "Spread", look::TEXT);
		addChip(WIDTH - 43.4f, 26.f, Gen::QUANTIZE_TO_PARAM, "", "Semitone", look::CV);
		addChip(WIDTH - 16.4f, 13.f, Gen::ROOT_PARAM, "Root: ", "A", look::CV);

		for (int s = 0; s < 2; s++) {
			for (int i = 0; i < 9; i++) {
				Gen::Global id = CONTROLS[s][i].id;
				float x = column(i), y = STRIPS[s];
				if (id == Gen::QUANTIZE) {
					addParam(createParamCentered<LedButton>(mm2px(Vec(x, y + 11.4f)), module, id));
				}
				else {
					ArcKnob* knob = createParamCentered<ArcKnob>(mm2px(Vec(x, y + 11.6f)), module, id);
					knob->bipolar = id == Gen::DUCK_FOLLOW;
					knob->preview = CONTROLS[s][i].preview;
					addParam(knob);
				}
				addParam(createParamCentered<Attenuverter>(mm2px(Vec(x, y + 18.8f)), module, Gen::CV_PARAMS + id));
				addInput(createInputCentered<Jack>(mm2px(Vec(x, y + 26.2f)), module, Gen::CV_INPUTS + id));
			}
		}
		for (const PortLabel& p : INPUTS)
			addInput(createInputCentered<Jack>(mm2px(Vec(p.x, PORTS_Y)), module, p.id));
		for (const PortLabel& p : OUTPUTS)
			addOutput(createOutputCentered<Jack>(mm2px(Vec(p.x, PORTS_Y)), module, p.id));
	}

	void addChip(float x, float width, int id, const char* prefix, const char* preview, NVGcolor color) {
		ChoiceChip* chip = createParam<ChoiceChip>(mm2px(Vec(x, 11.9f)), module, id);
		chip->box.size = mm2px(Vec(width, 4.4f));
		chip->prefix = prefix;
		chip->preview = preview;
		chip->color = color;
		addParam(chip);
	}

	void appendContextMenu(ui::Menu* menu) override {
		Gen* gen = getModule<Gen>();
		menu->addChild(new ui::MenuSeparator);
		std::vector<std::string> labels;
		for (int n = 1; n <= PORT_MAX_CHANNELS; n++)
			labels.push_back(n == 1 ? "1 (mono)" : n == 2 ? "2 (stereo)" : std::to_string(n));
		menu->addChild(createIndexSubmenuItem("Channels", labels,
			[=]() { return gen->channels - 1; },
			[=](int i) { gen->channels = i + 1; }
		));
	}
};

Model* modelGen = createModel<Gen, GenWidget>("Gen");
