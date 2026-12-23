# glinkgo-vcv — guide for Claude Code

glinkgo's modules for VCV Rack 2. Free and open source (GPL-3.0-or-later). **This repository is
public:** never commit secrets, private paths or code of the glinkgo apps, which are proprietary.

- **Independent of the apps.** Gen's kernel was copied from the desktop app once (2026-12-23) and
  evolves here. The apps' parity rule and shared version do not apply; nothing here may refer to
  their folders.
- **Version:** `plugin.json` and `engine/Cargo.toml` hold the same 2.x.y (Rack 2 needs major 2).
- `engine/`: Rust, no dependencies. `bank.rs` is the kernel, `engine.rs` the blocks and parameter
  glides, `ffi.rs` the C API. `Params` and `GenParams` (`src/engine.hpp`) must stay the same.
- `src/`: C++11 on the Rack SDK. `design/panel-mockup.svg` is the approved panel.
- **Audio thread** (`process` and what it calls): no allocation, locks, I/O or panics.
- UI text in English.

Checks before pushing: in `engine/`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`
and `cargo test`; then `make test` (on Windows: MSYS2 MinGW64 shell, Rack's folder on the PATH).
Builds for the four systems: GitHub Actions (`.github/workflows/build.yml`).
