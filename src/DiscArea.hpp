#pragma once
#include "Gen.hpp"

// The generators as discs: left–right is the pitch, up–down the Spread or the Gain (Y axis). A
// click on an empty spot adds one, dragging moves it (Ctrl: finely), a double click removes it, a
// right click opens its values.
struct DiscArea : widget::OpaqueWidget {
	Gen* module = NULL;

	void draw(const DrawArgs& args) override;
	void drawLayer(const DrawArgs& args, int layer) override;
	void onHover(const HoverEvent& e) override;
	void onLeave(const LeaveEvent& e) override;
	void onButton(const ButtonEvent& e) override;
	void onDragMove(const DragMoveEvent& e) override;
	void onDragEnd(const DragEndEvent& e) override;
	void onDoubleClick(const DoubleClickEvent& e) override;

private:
	struct Disc {
		float pitch;
		float gain;
		float spread;
	};
	int hovered = -1;
	// The disc being moved, and where the pointer has taken it.
	int dragged = -1;
	Vec dragPos;
	// The last disc a click added, and when.
	int added = -1;
	double addedAt = -1.0;
	// Every value an edit can change, as it was before.
	std::vector<float> before;

	int count();
	Disc disc(int k);
	bool yIsGain();
	Vec position(const Disc& d);
	float radius(const Disc& d);
	int discAt(Vec pos);
	void place(int k, Vec pos);
	void beginEdit();
	void endEdit(const std::string& name);
	void remove(int k);
	void openMenu(int k);
};
