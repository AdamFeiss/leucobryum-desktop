# Needs: libwebkit2gtk-4.1-dev libsoup-3.0-dev build-essential libssl-dev (Debian/Ubuntu)
# Bundles need: cargo install tauri-cli --version '^2'
RUNNER ?= $(HOME)/github/leucobryum

.PHONY: run build bundle runner
run:        ## dev run, runner from PATH or JAR_BIN
	cargo run
build:      ## release binary only
	cargo build --release
runner:     ## build the runner and put it next to the desktop binary
	cd $(RUNNER) && npm ci && npm run build && cargo build --release
	mkdir -p target/release && cp $(RUNNER)/target/release/leucobryum target/release/
bundle: runner  ## .deb and AppImage
	cargo tauri build
