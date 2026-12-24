#include "widgets.hpp"

void drawText(NVGcontext* vg, Vec pos, const std::string& text, float size, NVGcolor color, int align, float spacing) {
	std::shared_ptr<window::Font> font = APP->window->loadFont(asset::system("res/fonts/Nunito-Bold.ttf"));
	if (!font)
		return;
	nvgFontFaceId(vg, font->handle);
	nvgFontSize(vg, mm2px(size));
	nvgTextLetterSpacing(vg, mm2px(spacing));
	nvgTextAlign(vg, align | NVG_ALIGN_BASELINE);
	nvgFillColor(vg, color);
	nvgText(vg, pos.x, pos.y, text.c_str(), NULL);
}

void changeParam(ParamQuantity* q, float value) {
	float old = q->getValue();
	q->setValue(value);
	if (q->getValue() == old)
		return;
	history::ParamChange* h = new history::ParamChange;
	h->name = "change " + string::lowercase(q->getLabel());
	h->moduleId = q->module->id;
	h->paramId = q->paramId;
	h->oldValue = old;
	h->newValue = q->getValue();
	APP->history->push(h);
}

static void circle(NVGcontext* vg, Vec c, float r, NVGcolor fill) {
	nvgBeginPath(vg);
	nvgCircle(vg, c.x, c.y, mm2px(r));
	nvgFillColor(vg, fill);
	nvgFill(vg);
}

static void ring(NVGcontext* vg, Vec c, float r, NVGcolor color, float width) {
	nvgBeginPath(vg);
	nvgCircle(vg, c.x, c.y, mm2px(r));
	nvgStrokeColor(vg, color);
	nvgStrokeWidth(vg, mm2px(width));
	nvgStroke(vg);
}

// `from` and `to` in radians, 0 at the top, clockwise.
static void arc(NVGcontext* vg, Vec c, float r, float from, float to, NVGcolor color, float width) {
	if (std::fabs(to - from) < 0.01f)
		return;
	nvgBeginPath(vg);
	nvgArc(vg, c.x, c.y, mm2px(r), std::min(from, to) - M_PI_2, std::max(from, to) - M_PI_2, NVG_CW);
	nvgStrokeColor(vg, color);
	nvgStrokeWidth(vg, mm2px(width));
	nvgLineCap(vg, NVG_ROUND);
	nvgStroke(vg);
}

static void pointer(NVGcontext* vg, Vec c, float from, float to, float angle, NVGcolor color, float width) {
	Vec dir = Vec(std::sin(angle), -std::cos(angle));
	Vec a = c.plus(dir.mult(mm2px(from)));
	Vec b = c.plus(dir.mult(mm2px(to)));
	nvgBeginPath(vg);
	nvgMoveTo(vg, a.x, a.y);
	nvgLineTo(vg, b.x, b.y);
	nvgStrokeColor(vg, color);
	nvgStrokeWidth(vg, mm2px(width));
	nvgLineCap(vg, NVG_ROUND);
	nvgStroke(vg);
}

// Where a parameter stands between its ends (0…1); without a module, `none`.
static float position(ParamQuantity* q, float none) {
	return q ? clamp((q->getValue() - q->getMinValue()) / q->getRange(), 0.f, 1.f) : none;
}

static const float SWEEP = 140.f * M_PI / 180.f;

ArcKnob::ArcKnob() {
	box.size = mm2px(Vec(8.8f, 8.8f));
	minAngle = -SWEEP;
	maxAngle = SWEEP;
}

void ArcKnob::draw(const DrawArgs& args) {
	Vec c = box.size.div(2.f);
	float angle = SWEEP * (2.f * position(getParamQuantity(), preview) - 1.f);
	arc(args.vg, c, radius, -SWEEP, SWEEP, look::TRACK, 0.8f);
	arc(args.vg, c, radius, bipolar ? 0.f : -SWEEP, angle, look::VALUE, 0.8f);
	circle(args.vg, c, radius - 1.2f, look::CAP);
	ring(args.vg, c, radius - 1.2f, look::EDGE, 0.25f);
	pointer(args.vg, c, (radius - 1.2f) * 0.45f, (radius - 1.2f) * 0.88f, angle, look::TEXT, 0.7f);
	ParamWidget::draw(args);
}

Attenuverter::Attenuverter() {
	box.size = mm2px(Vec(5.6f, 5.6f));
	minAngle = -SWEEP;
	maxAngle = SWEEP;
}

void Attenuverter::draw(const DrawArgs& args) {
	Vec c = box.size.div(2.f);
	float angle = SWEEP * (2.f * position(getParamQuantity(), 0.5f) - 1.f);
	circle(args.vg, c, 2.6f, look::CAP);
	ring(args.vg, c, 2.6f, look::CV, 0.3f);
	pointer(args.vg, c, 0.6f, 2.1f, angle, look::CV, 0.55f);
	ParamWidget::draw(args);
}

Jack::Jack() {
	box.size = mm2px(Vec(7.8f, 7.8f));
}

void Jack::draw(const DrawArgs& args) {
	Vec c = box.size.div(2.f);
	circle(args.vg, c, 3.9f, nvgRGB(0x8d, 0x93, 0x9b));
	circle(args.vg, c, 3.1f, nvgRGB(0x4b, 0x50, 0x58));
	circle(args.vg, c, 2.2f, nvgRGB(0x07, 0x08, 0x0a));
	PortWidget::draw(args);
}

LedButton::LedButton() {
	box.size = mm2px(Vec(6.4f, 6.4f));
}

void LedButton::draw(const DrawArgs& args) {
	Vec c = box.size.div(2.f);
	circle(args.vg, c, 3.f, look::CAP);
	ring(args.vg, c, 3.f, look::EDGE, 0.3f);
	circle(args.vg, c, 1.7f, look::TRACK);
	ParamWidget::draw(args);
}

void LedButton::drawLayer(const DrawArgs& args, int layer) {
	if (layer == 1 && position(getParamQuantity(), 0.f) >= 0.5f)
		circle(args.vg, box.size.div(2.f), 1.7f, look::VALUE);
	Switch::drawLayer(args, layer);
}

void ChoiceChip::draw(const DrawArgs& args) {
	nvgBeginPath(args.vg);
	nvgRoundedRect(args.vg, 0, 0, box.size.x, box.size.y, mm2px(1.f));
	nvgFillColor(args.vg, look::CAP);
	nvgFill(args.vg);
	nvgStrokeColor(args.vg, look::EDGE);
	nvgStrokeWidth(args.vg, mm2px(0.2f));
	nvgStroke(args.vg);
	ParamQuantity* q = getParamQuantity();
	std::string text = q ? q->getDisplayValueString() : preview;
	drawText(args.vg, Vec(box.size.x / 2, mm2px(3.05f)), prefix + text, 2.5f, color);
	ParamWidget::draw(args);
}

void ChoiceChip::onButton(const ButtonEvent& e) {
	engine::SwitchQuantity* q = dynamic_cast<engine::SwitchQuantity*>(getParamQuantity());
	if (!q || e.button != GLFW_MOUSE_BUTTON_LEFT) {
		ParamWidget::onButton(e);
		return;
	}
	e.consume(this);
	if (e.action != GLFW_PRESS)
		return;
	if (q->labels.size() == 2) {
		changeParam(q, q->getValue() < 0.5f ? 1.f : 0.f);
		return;
	}
	destroyTooltip();
	ui::Menu* menu = createMenu();
	menu->addChild(createMenuLabel(q->getLabel()));
	for (size_t i = 0; i < q->labels.size(); i++) {
		menu->addChild(createCheckMenuItem(q->labels[i], "",
			[=]() { return (size_t) std::round(q->getValue()) == i; },
			[=]() { changeParam(q, i); }
		));
	}
}
