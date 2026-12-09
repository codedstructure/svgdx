.PHONY: all serve dev-serve check docs svgdx-server svgdx mdbook wasm examples clean

all: svgdx-server svgdx

SVGDX_SERVER := target/release/svgdx-server
SVGDX := target/release/svgdx

SRC_FILES := $(shell find src/ -type f) Cargo.toml Cargo.lock
EDITOR_FILES := $(shell find editor/ -type f)

svgdx-server: $(SVGDX_SERVER)
$(SVGDX_SERVER): $(SRC_FILES) $(EDITOR_FILES)
	cargo build --release --bin svgdx-server --no-default-features --features "server"

svgdx: $(SVGDX)
$(SVGDX): $(SRC_FILES)
	cargo build --release --bin svgdx --no-default-features --features "cli"

serve: svgdx-server
	$(SVGDX_SERVER) --stdlib --open

dev-serve:
	# dev-mode for allowing CSS / JS to be refreshed
	cargo run --bin svgdx-server -- --stdlib --open

check:
	sh scripts/check.sh

docs:
	sh scripts/docs.sh

mdbook:
	sh scripts/mdbook.sh serve --open docs/mdbook

wasm:
	sh scripts/wasm_build.sh

wasm-serve: wasm
	cd editor/ && python3 -m http.server --bind 127.0.0.1

examples:
	bash scripts/refresh_examples.sh

clean:
	cargo clean
	rm -rf editor/pkg
