#pragma once
#include "plugin.hpp"

// The panel's controls, drawn as in design/panel-mockup.svg. Sizes are in mm.

namespace look {
	static const NVGcolor TEXT = nvgRGB(0xe8, 0xe6, 0xe1);
	static const NVGcolor MUTED = nvgRGB(0x9a, 0xa0, 0xa8);
	static const NVGcolor VALUE = nvgRGB(0xe5, 0x48, 0x4d);
	static const NVGcolor CV = nvgRGB(0xe8, 0xa2, 0x3a);
	static const NVGcolor TRACK = nvgRGB(0x34, 0x3a, 0x43);
	static const NVGcolor CAP = nvgRGB(0x23, 0x27, 0x2e);
	static const NVGcolor EDGE = nvgRGB(0x4a, 0x51, 0x5c);
	static const NVGcolor GRID = nvgRGB(0x26, 0x2b, 0x32);
	static const NVGcolor INK = nvgRGB(0x10, 0x16, 0x1a);
}

// Text of `size` mm with its baseline at `pos` (px).
void drawText(NVGcontext* vg, Vec pos, const std::string& text, float size, NVGcolor color, int align = NVG_ALIGN_CENTER, float spacing = 0.f);

// Sets a parameter as one step of the history.
void changeParam(ParamQuantity* q, float value);

// A knob with its value as an arc. `radius` is the arc's.
struct ArcKnob : app::Knob {
	float radius = 4.f;
	// The arc starts at the middle (Duck/Follow).
	bool bipolar = false;
	// Where it stands (0…1) without a module, in Rack's browser.
	float preview = 0.5f;
	ArcKnob();
	void draw(const DrawArgs& args) override;
};

// A CV attenuverter.
struct Attenuverter : app::Knob {
	Attenuverter();
	void draw(const DrawArgs& args) override;
};

struct Jack : app::PortWidget {
	Jack();
	void draw(const DrawArgs& args) override;
};

struct LedButton : app::Switch {
	LedButton();
	void draw(const DrawArgs& args) override;
	void drawLayer(const DrawArgs& args, int layer) override;
};

// A choice shown as text: a click opens its options, or switches between two.
struct ChoiceChip : app::ParamWidget {
	std::string prefix;
	std::string preview;
	NVGcolor color = look::TEXT;
	void draw(const DrawArgs& args) override;
	void onButton(const ButtonEvent& e) override;
};
