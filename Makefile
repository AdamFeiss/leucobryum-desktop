# Needs: libwebkit2gtk-4.1-dev libsoup-3.0-dev build-essential libssl-dev (Debian/Ubuntu)
# Bundles need: cargo install tauri-cli --version '^2'
RUNNER ?= $(HOME)/github/leucobryum

.PHONY: run build bundle runner dev dev-ui ui
ui:         ## build the start page in the runner repo and copy it to ui/
	cd $(RUNNER) && npm run build:launcher
	rm -rf ui && cp -r $(RUNNER)/dist-launcher ui
run: ui     ## dev run, runner from PATH or JAR_BIN
	cargo run
build: ui   ## release binary only
	cargo build --release
runner:     ## build the runner and put it next to the desktop binary
	cd $(RUNNER) && npm ci && npm run build && cargo build --release
	mkdir -p target/release && cp $(RUNNER)/target/release/leucobryum target/release/
bundle: runner ui  ## .deb and AppImage
	cargo tauri build
dev:        ## build runner frontend and binary, start Postgres, run the desktop app
	cd $(RUNNER) && npm run build && cargo build --release
	cd $(RUNNER) && docker compose up -d postgres
	$(MAKE) ui
	JAR_BIN=$(RUNNER)/target/release/leucobryum JAR_DIR=$(RUNNER) cargo run
dev-ui:     ## desktop window with hot reload for the start page and the runner pages
	RUNNER=$(RUNNER) scripts/dev-ui.sh
