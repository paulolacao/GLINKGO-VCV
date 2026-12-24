#include "DiscArea.hpp"
#include "widgets.hpp"

static const float LOW = -4.4594316f; // 20 Hz, in octaves from A4
static const float HIGH = 4.1844246f; // 8 kHz
// Room around the discs' positions (mm).
static const float SIDE = 3.f;
static const float TOP = 10.5f;
static const float BOTTOM = 7.f;

// The discs shown where there is no module (Rack's browser): Hz, Spread, Gain.
static const float DEMO[][3] = {{55, 0, 0}, {82.4, 12, -3}, {110, 35, -2}, {164.8, 5, -6}, {220, 60, -4}, {277.2, 22, -8}, {329.6, 85, -7}, {440, 42, -9}, {659.3, 66, -12}, {880, 100, -13}, {1318.5, 30, -16}, {2637, 70, -20}};

int DiscArea::count() {
	return module ? module->count() : LENGTHOF(DEMO);
}

DiscArea::Disc DiscArea::disc(int k) {
	if (!module)
		return {std::log2(DEMO[k][0] / 440.f), DEMO[k][2], DEMO[k][1]};
	return {
		module->params[Gen::PITCH_PARAMS + k].getValue(),
		module->params[Gen::LOCAL_GAIN_PARAMS + k].getValue(),
		module->params[Gen::LOCAL_SPREAD_PARAMS + k].getValue(),
	};
}

bool DiscArea::yIsGain() {
	return module && module->params[Gen::Y_AXIS_PARAM].getValue() < 0.5f;
}

Vec DiscArea::position(const Disc& d) {
	float x = (d.pitch - LOW) / (HIGH - LOW);
	float y = yIsGain() ? d.gain / 60.f + 1.f : d.spread / 100.f;
	return Vec(
		math::rescale(x, 0.f, 1.f, mm2px(SIDE), box.size.x - mm2px(SIDE)),
		math::rescale(y, 0.f, 1.f, box.size.y - mm2px(BOTTOM), mm2px(TOP))
	);
}

// Louder is larger.
float DiscArea::radius(const Disc& d) {
	return mm2px(math::rescale(clamp(d.gain, -40.f, 0.f), -40.f, 0.f, 1.5f, 2.7f));
}

int DiscArea::discAt(Vec pos) {
	// The last drawn is on top.
	for (int k = count() - 1; k >= 0; k--) {
		Disc d = disc(k);
		if (position(d).minus(pos).norm() <= radius(d) + mm2px(0.7f))
			return k;
	}
	return -1;
}

void DiscArea::place(int k, Vec pos) {
	float x = math::rescale(pos.x, mm2px(SIDE), box.size.x - mm2px(SIDE), 0.f, 1.f);
	float y = clamp(math::rescale(pos.y, box.size.y - mm2px(BOTTOM), mm2px(TOP), 0.f, 1.f), 0.f, 1.f);
	module->paramQuantities[Gen::PITCH_PARAMS + k]->setValue(LOW + clamp(x, 0.f, 1.f) * (HIGH - LOW));
	if (yIsGain())
		module->paramQuantities[Gen::LOCAL_GAIN_PARAMS + k]->setValue(60.f * (y - 1.f));
	else
		module->paramQuantities[Gen::LOCAL_SPREAD_PARAMS + k]->setValue(100.f * y);
}

/* ---------- drawing ---------- */

// Channel c's colour among n: 1 green, 2 red, 3 blue… around the colour wheel.
static NVGcolor channelColor(int c, int n) {
	float hue = 120.f - c * 360.f / std::max(n, 3);
	return nvgHSL(eucMod(hue, 360.f) / 360.f, 0.62f, 0.6f);
}

// Its channels' colours together, fading to white as it spreads to the others.
static NVGcolor discColor(int k, int count, int n, float spread) {
	NVGcolor color = channelColor(k % n, n);
	if (count < n) {
		int i = 1;
		for (int c = k + count; c < n; c += count)
			color = nvgLerpRGBA(color, channelColor(c, n), 1.f / ++i);
	}
	return nvgLerpRGBA(color, nvgRGB(0xf7, 0xf3, 0xea), clamp(spread, 0.f, 1.f));
}

void DiscArea::draw(const DrawArgs& args) {
	float left = mm2px(SIDE), right = box.size.x - mm2px(SIDE);
	float top = mm2px(TOP), bottom = box.size.y - mm2px(BOTTOM);
	nvgStrokeColor(args.vg, look::GRID);
	nvgStrokeWidth(args.vg, mm2px(0.25f));
	nvgBeginPath(args.vg);
	for (float y : {top, (top + bottom) / 2, bottom}) {
		nvgMoveTo(args.vg, left, y);
		nvgLineTo(args.vg, right, y);
	}
	for (int octave = 1; octave <= 8; octave++) {
		// C4 is 9 semitones below A4.
		float x = math::rescale(octave - 4 - 0.75f, LOW, HIGH, left, right);
		nvgMoveTo(args.vg, x, mm2px(7.5f));
		nvgLineTo(args.vg, x, box.size.y - mm2px(4.3f));
	}
	nvgStroke(args.vg);
	for (int octave = 1; octave <= 8; octave++) {
		float x = math::rescale(octave - 4 - 0.75f, LOW, HIGH, left, right);
		drawText(args.vg, Vec(x, box.size.y - mm2px(1.4f)), string::f("C%d", octave), 2.4f, look::MUTED);
	}
	OpaqueWidget::draw(args);
}

void DiscArea::drawLayer(const DrawArgs& args, int layer) {
	if (layer == 1) {
		int n = module ? (int) module->channels : Gen::DEFAULT_CHANNELS;
		float spread = module ? module->params[Gen::SPREAD].getValue() : 0.f;
		int active = dragged >= 0 ? dragged : hovered;
		for (int k = 0; k < count(); k++) {
			Disc d = disc(k);
			Vec c = position(d);
			float r = radius(d);
			NVGcolor color = discColor(k, count(), n, (d.spread + spread) / 100.f);
			nvgBeginPath(args.vg);
			nvgCircle(args.vg, c.x, c.y, r + mm2px(0.9f));
			nvgFillColor(args.vg, color::alpha(color, k == active ? 0.5f : 0.18f));
			nvgFill(args.vg);
			nvgBeginPath(args.vg);
			nvgCircle(args.vg, c.x, c.y, r);
			nvgFillColor(args.vg, color);
			nvgFill(args.vg);
			drawText(args.vg, c.plus(Vec(0, mm2px(0.8f))), std::to_string(k + 1), 2.4f, look::INK);
		}
		if (module && active >= 0 && active < count()) {
			Disc d = disc(active);
			float hz = 440.f * std::exp2(d.pitch);
			std::string y = yIsGain() ? string::f("%.1f dB", d.gain) : string::f("Spread %.0f %%", d.spread);
			std::string text = string::f("%d:  %s  %.1f Hz  %s", active + 1, noteName(hz).c_str(), hz, y.c_str());
			drawText(args.vg, Vec(mm2px(49.f), mm2px(4.5f)), text, 2.4f, look::TEXT);
		}
	}
	OpaqueWidget::drawLayer(args, layer);
}

/* ---------- editing ---------- */

void DiscArea::beginEdit() {
	before.clear();
	for (engine::Param& p : module->params)
		before.push_back(p.getValue());
}

// What changed since beginEdit, as one step of the history.
void DiscArea::endEdit(const std::string& name) {
	if (before.empty())
		return;
	history::ComplexAction* all = new history::ComplexAction;
	all->name = name;
	for (size_t i = 0; i < before.size(); i++) {
		float now = module->params[i].getValue();
		if (now == before[i])
			continue;
		history::ParamChange* h = new history::ParamChange;
		h->moduleId = module->id;
		h->paramId = i;
		h->oldValue = before[i];
		h->newValue = now;
		all->push(h);
	}
	before.clear();
	if (all->isEmpty())
		delete all;
	else
		APP->history->push(all);
}

// The generators after it close up.
void DiscArea::remove(int k) {
	int n = count();
	if (n <= 1)
		return;
	for (int bank : {Gen::PITCH_PARAMS, Gen::LOCAL_GAIN_PARAMS, Gen::LOCAL_SPREAD_PARAMS, Gen::LOCAL_SHAPE_PARAMS}) {
		for (int i = k; i + 1 < n; i++)
			module->paramQuantities[bank + i]->setValue(module->params[bank + i + 1].getValue());
	}
	module->paramQuantities[Gen::GENERATORS]->setValue(n - 1);
	hovered = -1;
}

void DiscArea::onHover(const HoverEvent& e) {
	hovered = module ? discAt(e.pos) : -1;
	OpaqueWidget::onHover(e);
}

void DiscArea::onLeave(const LeaveEvent& e) {
	hovered = -1;
	OpaqueWidget::onLeave(e);
}

void DiscArea::onButton(const ButtonEvent& e) {
	// Without a module (Rack's browser) or on a right click beside the discs: the module's.
	if (!module)
		return;
	int k = discAt(e.pos);
	if (e.button == GLFW_MOUSE_BUTTON_RIGHT) {
		if (k < 0)
			return;
		e.consume(this);
		if (e.action == GLFW_PRESS)
			openMenu(k);
		return;
	}
	if (e.button != GLFW_MOUSE_BUTTON_LEFT)
		return;
	e.consume(this);
	if (e.action != GLFW_PRESS)
		return;
	beginEdit();
	if (k >= 0) {
		dragged = k;
		dragPos = position(disc(k));
		return;
	}
	int n = count();
	if (n >= GEN_MAX) {
		before.clear();
		return;
	}
	place(n, e.pos);
	module->paramQuantities[Gen::GENERATORS]->setValue(n + 1);
	dragged = n;
	dragPos = e.pos;
	added = n;
	addedAt = system::getTime();
}

void DiscArea::onDragMove(const DragMoveEvent& e) {
	if (dragged < 0 || e.button != GLFW_MOUSE_BUTTON_LEFT)
		return;
	bool fine = APP->window && (APP->window->getMods() & RACK_MOD_MASK) == RACK_MOD_CTRL;
	dragPos = dragPos.plus(e.mouseDelta.div(getAbsoluteZoom()).mult(fine ? 0.1f : 1.f));
	dragPos = dragPos.max(Vec(mm2px(SIDE), mm2px(TOP))).min(box.size.minus(Vec(mm2px(SIDE), mm2px(BOTTOM))));
	place(dragged, dragPos);
}

void DiscArea::onDragEnd(const DragEndEvent& e) {
	if (dragged < 0)
		return;
	dragged = -1;
	endEdit(module->params[Gen::GENERATORS].getValue() != before[Gen::GENERATORS] ? "add generator" : "move generator");
}

void DiscArea::onDoubleClick(const DoubleClickEvent& e) {
	// Not the disc that the first of the two clicks added.
	if (dragged < 0 || (dragged == added && system::getTime() - addedAt < 0.5))
		return;
	int k = dragged;
	dragged = -1;
	remove(k);
	endEdit("remove generator");
}

struct ValueSlider : ui::Slider {
	engine::ParamQuantity* q;
	float old = 0.f;
	ValueSlider(engine::ParamQuantity* q) : q(q) {
		quantity = q;
		box.size.x = 220.f;
	}
	void onDragStart(const DragStartEvent& e) override {
		old = q->getValue();
		Slider::onDragStart(e);
	}
	void onDragEnd(const DragEndEvent& e) override {
		Slider::onDragEnd(e);
		push();
	}
	void push() {
		if (q->getValue() == old)
			return;
		history::ParamChange* h = new history::ParamChange;
		h->moduleId = q->module->id;
		h->paramId = q->paramId;
		h->oldValue = old;
		h->newValue = q->getValue();
		APP->history->push(h);
	}
};

// A value typed in: a number, or a note for the pitch.
struct ValueField : ui::TextField {
	engine::ParamQuantity* q;
	ValueField(engine::ParamQuantity* q) : q(q) {
		box.size.x = 220.f;
		text = q->getDisplayValueString();
		selectAll();
	}
	void onSelectKey(const SelectKeyEvent& e) override {
		if (e.action == GLFW_PRESS && (e.key == GLFW_KEY_ENTER || e.key == GLFW_KEY_KP_ENTER)) {
			float old = q->getValue();
			q->setDisplayValueString(text);
			float now = q->getValue();
			q->setValue(old);
			changeParam(q, now);
			getAncestorOfType<ui::MenuOverlay>()->requestDelete();
			e.consume(this);
			return;
		}
		TextField::onSelectKey(e);
	}
};

void DiscArea::openMenu(int k) {
	ui::Menu* menu = createMenu();
	menu->addChild(createMenuLabel(string::f("Generator %d", k + 1)));
	ValueField* field = new ValueField(module->paramQuantities[Gen::PITCH_PARAMS + k]);
	field->placeholder = "Pitch: Hz or a note (F#3)";
	menu->addChild(field);
	for (int bank : {Gen::PITCH_PARAMS, Gen::LOCAL_GAIN_PARAMS, Gen::LOCAL_SPREAD_PARAMS, Gen::LOCAL_SHAPE_PARAMS})
		menu->addChild(new ValueSlider(module->paramQuantities[bank + k]));
	menu->addChild(new ui::MenuSeparator);
	menu->addChild(createMenuItem("Remove", "double click", [=]() {
		beginEdit();
		remove(k);
		endEdit("remove generator");
	}, count() <= 1));
}
