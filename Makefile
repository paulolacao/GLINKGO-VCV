# The Rack SDK (https://vcvrack.com/manual/Building). Pass RACK_DIR=... if it is elsewhere.
RACK_DIR ?= ../tools/Rack-SDK

SOURCES += $(wildcard src/*.cpp)
DISTRIBUTABLES += res LICENSE

include $(RACK_DIR)/arch.mk

# Gen's sound engine: a Rust static library built for the same system as the plugin.
ifdef ARCH_WIN
	RUST_TARGET := x86_64-pc-windows-gnu
	RUST_LIBS := -lws2_32 -luserenv -lntdll -ldbghelp -lsynchronization
endif
ifdef ARCH_LIN
	RUST_TARGET := x86_64-unknown-linux-gnu
	RUST_LIBS := -lpthread -ldl -lm
endif
ifdef ARCH_X64
	# What Rack itself needs.
	RUST_ENV := RUSTFLAGS="-C target-cpu=nehalem"
endif
ifdef ARCH_MAC
ifdef ARCH_ARM64
	RUST_TARGET := aarch64-apple-darwin
	RUST_ENV += MACOSX_DEPLOYMENT_TARGET=11.0
else
	RUST_TARGET := x86_64-apple-darwin
	RUST_ENV += MACOSX_DEPLOYMENT_TARGET=10.12
endif
endif

CARGO ?= cargo
ENGINE := engine/target/$(RUST_TARGET)/release/libglinkgo_gen.a
OBJECTS += $(ENGINE)
LDFLAGS += $(RUST_LIBS)

include $(RACK_DIR)/plugin.mk

$(ENGINE): engine/Cargo.toml engine/Cargo.lock $(wildcard engine/src/*.rs)
	cd engine && $(RUST_ENV) $(CARGO) rustc --release --lib --locked --crate-type staticlib --target $(RUST_TARGET)
	touch $@

# Loads the built plugin as Rack does and checks its sound (tests/host.cpp). On Windows, Rack's own
# folder (libRack.dll) must be on the PATH.
ifdef ARCH_LIN
HOST_LDFLAGS := -ldl
endif
test: all
	$(CXX) $(filter-out -municode -MMD -MP,$(CXXFLAGS)) tests/host.cpp -o build/host -L$(RACK_DIR) -lRack $(HOST_LDFLAGS)
	DYLD_LIBRARY_PATH="$(RACK_DIR)" LD_LIBRARY_PATH="$(RACK_DIR)" build/host $(TARGET)

.PHONY: test
