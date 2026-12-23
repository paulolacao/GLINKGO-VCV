# glinkgo for VCV Rack

**Gen**, the generator bank of the glinkgo sound workbench, as a module for
[VCV Rack 2](https://vcvrack.com/Rack): up to 16 generators that sound all the time, for dense,
evolving textures. Each one mixes a sine, a triangle, a rectangle and filtered noise at its own
pitch, and can fold that mix into a brighter shape.

**In development.** This first version proves the sound engine inside Rack: only Generators, Ratio,
Shape, Gain, the audio input and V/Oct are there. The panel in
[design/panel-mockup.png](design/panel-mockup.png), with every parameter, its CV and an area to drag
the generators in, comes next.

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
