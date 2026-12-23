// Loads the built plugin the way Rack does and plays its Gen: the module, the engine and the link
// between them, without a window or a sound card.
#include <rack.hpp>
#include <cstdio>
#include <chrono>
#if defined ARCH_WIN
#include <windows.h>
#else
#include <dlfcn.h>
#endif

using namespace rack;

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

int main(int argc, char** argv) {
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

	for (float sampleRate : {44100.f, 48000.f, 96000.f}) {
		engine::Module* m = p.models.front()->createModule();
		for (engine::Output& o : m->outputs)
			o.channels = 1;
		engine::Module::SampleRateChangeEvent e;
		e.sampleRate = sampleRate;
		e.sampleTime = 1.f / sampleRate;
		m->onSampleRateChange(e);
		std::printf("--- %g Hz\n", sampleRate);

		// One generator: A2 on both channels.
		m->params[0].setValue(1);
		play(m, sampleRate, 0.3f);
		Take one = play(m, sampleRate, 1);
		check(one.finite && std::abs(one.crossings - 110) <= 1, "one generator plays 110 Hz");
		check(one.rms[0] > 0.1 && std::fabs(one.rms[0] - one.rms[1]) < 0.01, "on both channels");

		// One octave up from the V/Oct input.
		m->inputs[1].channels = 1;
		m->inputs[1].setVoltage(1.f);
		play(m, sampleRate, 0.1f);
		check(std::abs(play(m, sampleRate, 1).crossings - 220) <= 1, "1 V is one octave");
		m->inputs[1].channels = 0;

		// Sixteen, folded hard.
		m->params[0].setValue(16);
		m->params[2].setValue(80);
		play(m, sampleRate, 0.3f);
		Take all = play(m, sampleRate, 2);
		check(all.finite && all.peak < 12 && all.rms[1] > 0.1, "sixteen generators sound and stay bounded");
		std::printf("     peak %.2f V, %.1f %% of one core\n", all.peak, 100 * all.load);
		delete m;
	}
	return failures ? 1 : 0;
}
