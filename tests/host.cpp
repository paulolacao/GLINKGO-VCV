// Loads the built plugin the way Rack does and plays its Gen: the module, the engine and the link
// between them, without a window or a sound card.
// This is a small Rack, not a plugin: it makes Rack's own objects, which rack.hpp keeps to itself.
#include <history.hpp>
#include <engine/Engine.hpp>
#undef PRIVATE
#include "../src/Gen.hpp"
#include <cstdio>
#include <chrono>
#if defined ARCH_WIN
#include <windows.h>
#else
#include <dlfcn.h>
#endif

static int failures = 0;
static void check(bool ok, const char* what) {
	std::printf("%s %s\n", ok ? "ok  " : "FAIL", what);
	if (!ok)
		failures++;
}

static void* symbol(const char* path, const char* name) {
#if defined ARCH_WIN
	HMODULE lib = LoadLibraryA(path);
	return lib ? (void*) GetProcAddress(lib, name) : NULL;
#else
	void* lib = dlopen(path, RTLD_NOW | RTLD_LOCAL);
	if (!lib)
		std::printf("%s\n", dlerror());
	return lib ? dlsym(lib, name) : NULL;
#endif
}

struct Take {
	double rms[2] = {0, 0};
	double peak = 0;
	int crossings = 0;
	bool finite = true;
	double load = 0;
};

static Take play(engine::Module* m, float sampleRate, float seconds) {
	engine::Module::ProcessArgs args;
	args.sampleRate = sampleRate;
	args.sampleTime = 1.f / sampleRate;
	args.frame = 0;
	Take t;
	int n = sampleRate * seconds;
	float last = 0;
	auto start = std::chrono::steady_clock::now();
	for (int i = 0; i < n; i++) {
		m->process(args);
		args.frame++;
		for (int c = 0; c < 2; c++) {
			float v = m->outputs[c].getVoltage();
			t.finite &= std::isfinite(v);
			t.rms[c] += v * v / n;
			t.peak = std::fmax(t.peak, std::fabs(v));
		}
		float v = m->outputs[0].getVoltage();
		t.crossings += last < 0 && v >= 0;
		last = v;
	}
	t.load = std::chrono::duration<double>(std::chrono::steady_clock::now() - start).count() / seconds;
	for (int c = 0; c < 2; c++)
		t.rms[c] = std::sqrt(t.rms[c]);
	return t;
}

static engine::Module* create(plugin::Model* model, float sampleRate) {
	engine::Module* m = model->createModule();
	for (engine::Output& o : m->outputs)
		o.channels = 1;
	play(m, sampleRate, 0.1f);
	return m;
}

static bool about(float a, float b, float tolerance) {
	return std::fabs(a - b) <= tolerance;
}

static void testSound(plugin::Model* model, float sampleRate) {
	std::printf("--- %g Hz\n", sampleRate);
	engine::Module* m = create(model, sampleRate);

	// One generator: A2 on both channels.
	m->params[Gen::GENERATORS].setValue(1);
	play(m, sampleRate, 0.3f);
	Take one = play(m, sampleRate, 1);
	check(one.finite && about(one.crossings, 110, 1), "one generator plays 110 Hz");
	check(one.rms[0] > 0.1 && about(one.rms[0], one.rms[1], 0.01), "on both channels");

	m->inputs[Gen::PITCH_INPUT].channels = 1;
	m->inputs[Gen::PITCH_INPUT].setVoltage(1.f);
	play(m, sampleRate, 0.1f);
	check(about(play(m, sampleRate, 1).crossings, 220, 1), "1 V is one octave");
	m->inputs[Gen::PITCH_INPUT].channels = 0;

	// Sixteen, every source, folded hard.
	m->params[Gen::GENERATORS].setValue(16);
	m->params[Gen::SHAPE].setValue(80);
	play(m, sampleRate, 0.3f);
	Take all = play(m, sampleRate, 1);
	check(all.finite && all.peak < 12 && all.rms[1] > 0.1, "sixteen generators sound and stay bounded");
	std::printf("     peak %.2f V, %.1f %% of one core\n", all.peak, 100 * all.load);
	for (int id : {Gen::TRI_GAIN, Gen::RECT_GAIN, Gen::NOISE_GAIN, Gen::SINE_TIMBRE, Gen::RECT_TIMBRE})
		m->params[id].setValue(50);
	play(m, sampleRate, 0.3f);
	Take most = play(m, sampleRate, 1);
	check(most.finite && most.peak < 24, "with every source too");
	std::printf("     peak %.2f V, %.1f %% of one core\n", most.peak, 100 * most.load);
	delete m;
}

static void testCables(plugin::Model* model) {
	std::printf("--- cables\n");
	const float SR = 48000.f;
	engine::Module* m = create(model, SR);
	m->params[Gen::GENERATORS].setValue(1);
	auto crossings = [&]() {
		play(m, SR, 0.1f);
		return play(m, SR, 1).crossings;
	};

	// Ratio: 1× is the middle; +2.5 V at 100 % is 0.75, 4 × 0.75² = 2.25×.
	engine::Input& ratio = m->inputs[Gen::CV_INPUTS + Gen::RATIO];
	ratio.channels = 1;
	ratio.setVoltage(2.5f);
	check(about(crossings(), 110, 1), "a CV does nothing with its attenuverter at 0");
	m->params[Gen::CV_PARAMS + Gen::RATIO].setValue(1.f);
	check(about(crossings(), 247.5, 1.5), "at 100 % it moves Ratio");
	m->params[Gen::CV_PARAMS + Gen::RATIO].setValue(-1.f);
	check(about(crossings(), 27.5, 1), "at -100 % the other way");
	ratio.channels = 0;

	// Quantize from a gate.
	m->params[Gen::PITCH_PARAMS].setValue(std::log2(113.f / 440.f));
	engine::Input& quantize = m->inputs[Gen::CV_INPUTS + Gen::QUANTIZE];
	quantize.channels = 1;
	m->params[Gen::CV_PARAMS + Gen::QUANTIZE].setValue(1.f);
	quantize.setVoltage(0.f);
	check(about(crossings(), 113, 1), "Quantize is off without its gate");
	quantize.setVoltage(10.f);
	check(about(crossings(), 110, 1), "and on with it");
	m->params[Gen::QUANTIZE_TO_PARAM].setValue(2);
	m->params[Gen::ROOT_PARAM].setValue(0);
	check(about(crossings(), 98.1, 1), "Scale and Root: a harmonic of C1");
	quantize.channels = 0;

	// Generators 1 (left) and 2 (right), each with its own pitch.
	m->params[Gen::GENERATORS].setValue(2);
	engine::Input& pitch = m->inputs[Gen::PITCH_INPUT];
	pitch.channels = 2;
	pitch.setVoltage(2.f, 0);
	pitch.setVoltage(0.f, 1);
	check(about(crossings(), 452, 2), "a polyphonic V/Oct moves each generator on its own");
	pitch.channels = 0;
	engine::Input& gain = m->inputs[Gen::LOCAL_GAIN_INPUT];
	gain.channels = 2;
	gain.setVoltage(-10.f, 0);
	gain.setVoltage(0.f, 1);
	play(m, SR, 0.1f);
	Take t = play(m, SR, 0.5f);
	check(t.rms[0] < 1e-4 && t.rms[1] > 0.05, "and its Gain silences only the first");
	gain.channels = 0;

	m->outputs[Gen::RIGHT_OUTPUT].channels = 0;
	gain.channels = 2;
	play(m, SR, 0.1f);
	check(play(m, SR, 0.5f).rms[0] > 0.05, "Left alone carries both channels");
	m->outputs[Gen::RIGHT_OUTPUT].channels = 1;
	gain.channels = 0;

	// The input through Mix, and through a bypassed module.
	m->params[Gen::MIX].setValue(0);
	engine::Input& audio = m->inputs[Gen::AUDIO_INPUT];
	audio.channels = 2;
	audio.setVoltage(2.f, 0);
	audio.setVoltage(-3.f, 1);
	play(m, SR, 0.1f);
	check(about(m->outputs[Gen::LEFT_OUTPUT].getVoltage(), 2, 0.001) && about(m->outputs[Gen::RIGHT_OUTPUT].getVoltage(), -3, 0.001), "Mix at 0 % is the input");
	engine::Module::ProcessArgs args;
	m->processBypass(args);
	check(m->outputs[Gen::RIGHT_OUTPUT].getVoltage() == -3.f && m->outputs[Gen::POLY_OUTPUT].getChannels() == 2, "bypassed, the input goes through");
	audio.channels = 0;
	audio.channels = 1;
	audio.setVoltage(NAN);
	play(m, SR, 0.1f);
	audio.setVoltage(0.f);
	m->params[Gen::MIX].setValue(100);
	play(m, SR, 0.1f);
	check(play(m, SR, 0.1f).finite, "a bad input does no lasting harm");
	delete m;
}

static void testSaving(plugin::Model* model) {
	std::printf("--- saving\n");
	engine::Module* a = create(model, 48000);
	json_t* data = json_pack("{s:i}", "channels", 8);
	a->dataFromJson(data);
	json_decref(data);
	a->params[Gen::SHAPE].setValue(37);
	a->params[Gen::PITCH_PARAMS + 5].setValue(0.25f);
	a->id = 7;
	json_t* saved = a->toJson();
	engine::Module* b = create(model, 48000);
	b->fromJson(saved);
	json_decref(saved);
	play(b, 48000, 0.1f);
	check(b->params[Gen::SHAPE].getValue() == 37.f && b->params[Gen::PITCH_PARAMS + 5].getValue() == 0.25f, "a patch keeps the parameters");
	check(b->outputs[Gen::POLY_OUTPUT].getChannels() == 8, "and the number of channels");
	b->onReset(engine::Module::ResetEvent());
	play(b, 48000, 0.1f);
	check(b->outputs[Gen::POLY_OUTPUT].getChannels() == 2 && b->params[Gen::SHAPE].getValue() == 0.f, "Initialize brings the defaults back");

	engine::ParamQuantity* pitch = b->paramQuantities[Gen::PITCH_PARAMS];
	pitch->setDisplayValueString("F#3");
	check(about(pitch->getDisplayValue(), 185.f, 0.1f), "a pitch takes a note");
	pitch->setDisplayValueString("432");
	check(about(pitch->getDisplayValue(), 432.f, 0.1f) && pitch->getUnit() == " Hz (A4 -32 ct)", "or a frequency");
	engine::ParamQuantity* ratio = b->paramQuantities[Gen::RATIO];
	check(ratio->getDisplayValue() == 1.f, "Ratio starts at 1x");
	ratio->setDisplayValueString("2");
	check(about(ratio->getDisplayValue(), 2.f, 1e-3f), "and takes a number");
	delete a;
	delete b;
}

// The mouse: as Rack does, the control on top at its place gets the events (the panel itself needs
// a window).
struct Mouse {
	widget::Widget* panel;
	widget::Widget* target = NULL;

	bool press(Vec at) {
		widget::EventContext c;
		widget::Widget::ButtonEvent e;
		e.context = &c;
		e.button = GLFW_MOUSE_BUTTON_LEFT;
		e.action = GLFW_PRESS;
		e.mods = 0;
		for (auto it = panel->children.rbegin(); it != panel->children.rend() && !c.target; ++it) {
			if (!(*it)->box.contains(at))
				continue;
			e.pos = at.minus((*it)->box.pos);
			(*it)->onButton(e);
		}
		target = c.target;
		if (!target)
			return false;
		widget::EventContext c2;
		widget::Widget::DragStartEvent d;
		d.context = &c2;
		d.button = GLFW_MOUSE_BUTTON_LEFT;
		target->onDragStart(d);
		return true;
	}
	void drag(Vec by) {
		for (int i = 0; i < 10; i++) {
			widget::EventContext c;
			widget::Widget::DragMoveEvent e;
			e.context = &c;
			e.button = GLFW_MOUSE_BUTTON_LEFT;
			e.mouseDelta = by.div(10);
			target->onDragMove(e);
		}
	}
	void release() {
		widget::EventContext c;
		widget::Widget::DragEndEvent e;
		e.context = &c;
		e.button = GLFW_MOUSE_BUTTON_LEFT;
		target->onDragEnd(e);
	}
	void click(Vec at) {
		if (press(at))
			release();
	}
	void doubleClick(Vec at) {
		click(at);
		press(at);
		widget::EventContext c;
		widget::Widget::DoubleClickEvent e;
		e.context = &c;
		target->onDoubleClick(e);
		release();
	}
};

static void testPanel(plugin::Model* model) {
	std::printf("--- panel\n");
	engine::Module* m = model->createModule();
	APP->engine->addModule(m);
	app::ModuleWidget* w = model->createModuleWidget(m);
	check(about(w->box.size.x, 24 * RACK_GRID_WIDTH, 0.5f), "24 HP wide");
	int params = 0, ports = 0;
	for (widget::Widget* c : w->children) {
		params += dynamic_cast<app::ParamWidget*>(c) != NULL;
		ports += dynamic_cast<app::PortWidget*>(c) != NULL;
	}
	check(params == 2 * Gen::GLOBALS + 3 && ports == Gen::INPUTS_LEN + Gen::OUTPUTS_LEN, "every control and jack is there");

	auto count = [&]() { return (int) m->params[Gen::GENERATORS].getValue(); };
	auto pitch = [&](int k) { return m->params[Gen::PITCH_PARAMS + k].getValue(); };
	auto spread = [&](int k) { return m->params[Gen::LOCAL_SPREAD_PARAMS + k].getValue(); };
	// A place in the disc area: octaves from A4, and 0…1 upwards.
	float width = 24 * 5.08f - 3.6f - 6.f;
	auto at = [&](float octaves, float y) {
		return mm2px(Vec(1.8f + 3.f + width * (octaves - std::log2(20.f / 440.f)) / std::log2(400.f), 10.5f + 28.8f - 18.3f * y));
	};
	Mouse mouse;
	mouse.panel = w;

	mouse.click(at(1.f, 0.5f));
	check(count() == 5 && about(pitch(4), 1.f, 0.01f) && about(spread(4), 50, 0.5f), "a click on an empty spot adds a generator there");
	APP->history->undo();
	check(count() == 4 && about(pitch(4), std::log2(5 / 4.f), 1e-4f), "undo takes it back");
	APP->history->redo();
	check(count() == 5 && about(pitch(4), 1.f, 0.01f), "redo brings it again");

	mouse.press(at(-2.f, 0.f));
	mouse.drag(at(-1.5f, 0.8f).minus(at(-2.f, 0.f)));
	mouse.release();
	check(count() == 5 && about(pitch(0), -1.5f, 0.01f) && about(spread(0), 80, 0.5f), "a drag moves a disc");
	APP->history->undo();
	check(about(pitch(0), -2.f, 1e-4f) && spread(0) == 0.f, "in one step of the history");
	mouse.press(at(-2.f, 0.f));
	mouse.drag(Vec(-5000, 5000));
	mouse.release();
	check(about(pitch(0), std::log2(20.f / 440.f), 1e-3f) && spread(0) == 0.f, "a disc stays inside");
	APP->history->undo();

	float third = pitch(2);
	mouse.doubleClick(at(pitch(1), 0.f));
	check(count() == 4 && pitch(1) == third, "a double click removes a generator, and the others close up");
	APP->history->undo();
	check(count() == 5 && pitch(2) == third && about(pitch(1), -1.f, 1e-4f), "undo brings it back");
	mouse.doubleClick(at(3.f, 0.9f));
	check(count() == 6, "a double click on an empty spot only adds");
	for (int i = 0; i < 12; i++)
		mouse.click(at(-4.f + 0.6f * i, 1.f));
	check(count() == 16, "no more than sixteen");

	mouse.click(mm2px(Vec(10, 14)));
	check(m->params[Gen::Y_AXIS_PARAM].getValue() == 0.f, "a click on Y axis changes it");
	mouse.press(at(pitch(0), 1.f));
	mouse.drag(at(0, 0.5f).minus(at(0, 1.f)));
	mouse.release();
	check(about(m->params[Gen::LOCAL_GAIN_PARAMS].getValue(), -30, 0.5f), "and a drag then sets the Gain");
}

int main(int argc, char** argv) {
	std::setvbuf(stdout, NULL, _IONBF, 0);
	std::string path = argc > 1 ? argv[1] : "plugin";
	path = "./" + path;
	typedef void (*Init)(plugin::Plugin*);
	Init init = (Init) symbol(path.c_str(), "init");
	if (!init)
		init = (Init) symbol(path.c_str(), "_Z4initPN4rack6plugin6PluginE");
	check(init != NULL, "the plugin loads");
	if (!init)
		return 1;
	plugin::Plugin p;
	init(&p);
	check(p.models.size() == 1 && p.models.front()->slug == "Gen", "it has the module Gen");

	p.path = ".";
	p.slug = "glinkgo";
	plugin::plugins.push_back(&p);
	plugin::Model* model = p.models.front();
	// What the module asks Rack for: its engine, the history and the events, without a window.
	contextSet(new Context);
	APP->engine = new engine::Engine;
	APP->history = new history::State;
	APP->event = new widget::EventState;

	for (float sampleRate : {44100.f, 48000.f, 96000.f})
		testSound(model, sampleRate);
	testCables(model);
	testSaving(model);
	testPanel(model);
	std::printf("%s\n", failures ? "FAILED" : "all passed");
	std::fflush(stdout);
	// Without taking Rack apart.
	std::_Exit(failures ? 1 : 0);
}
