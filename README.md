# glinkgo for VCV Rack

**Gen**, the generator bank of the glinkgo sound workbench, as a module for
[VCV Rack 2](https://vcvrack.com/Rack): up to 16 generators that sound all the time, for dense,
evolving textures. Each one mixes a sine, a triangle, a rectangle and filtered noise at its own
pitch, and can fold that mix into a brighter shape.

![The Gen module](design/panel.png)

## Using Gen

- **The discs are the generators.** Left–right is the pitch, up–down the Spread (how far a generator
  reaches the other channels) or, with **Y axis**, its Gain. Click an empty spot to add one, drag to
  move it (Ctrl: finely), double-click to remove it, right-click for all its values; the pitch also
  takes a note such as F#3.
- **Every knob has its CV right below it**, with an attenuverter that starts at 0: turn it up for the
  cable to do anything. At 100 %, 10 V moves the parameter over its whole range.
- **V/Oct, Gain, Spread and Shape at the bottom move each generator on its own:** channel 1 of a
  polyphonic cable moves generator 1, and so on. A mono cable moves them all.
- **Generators take turns over the channels** (green on the left, red on the right). Patch only L to
  hear both together. The module's menu sets 1 to 16 channels; Poly carries them all.
- **In** blends with the generators (Mix), and with Duck/Follow each generator follows the input
  around its own pitch, or ducks under it: at 100 %, with many sines, that is a vocoder.
- **Quantize** plays only the notes of the scale and root chosen in the disc area.

The sound comes out 32 samples late (0.7 ms at 48 kHz).

**In development:** not in the VCV Library yet. Each
[build](https://github.com/paulolacao/GLINKGO-VCV/actions) has the plugin for Windows, Linux and Mac.

## Building

You need [Rust](https://rustup.rs) and what Rack's manual lists under
[Building](https://vcvrack.com/manual/Building), with the Rack SDK. On Windows also run
`rustup target add x86_64-pc-windows-gnu` and build in the MSYS2 MinGW 64-bit shell.

```bash
make RACK_DIR=/path/to/Rack-SDK dist      # dist/*.vcvplugin
make RACK_DIR=/path/to/Rack-SDK install   # into your Rack
make RACK_DIR=/path/to/Rack-SDK test      # loads the plugin and checks its sound
(cd engine && cargo test)                 # the sound engine's tests
```

The sound engine (`engine/`) is Rust, linked into the plugin as a static library; the module and its
panel (`src/`) are C++.

## License

[GPL-3.0-or-later](LICENSE).
