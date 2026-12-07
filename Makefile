# Needs: libwebkit2gtk-4.1-dev libsoup-3.0-dev build-essential libssl-dev (Debian/Ubuntu)
# Bundles need: cargo install tauri-cli --version '^2'
RUNNER ?= $(HOME)/github/leucobryum
BUNDLES ?= deb,appimage

.PHONY: run build bundle runner dev desktop dev-ui ui release
ui:         ## build the start page in the runner repo and copy it to ui/
	cd $(RUNNER) && npm run build:launcher
	rm -rf ui && cp -r $(RUNNER)/dist-launcher ui
run: ui     ## dev run, runner from PATH or JAR_BIN
	cargo run --features custom-protocol
build: ui   ## release binary only
	cargo build --release
runner:     ## build the runner and put it next to the desktop binary
	cd $(RUNNER) && npm ci && npm run build && cargo build --release
	mkdir -p target/release && cp $(RUNNER)/target/release/leucobryum target/release/
bundle: runner ui  ## .deb and AppImage (BUNDLES=deb for the .deb only)
	cargo tauri build --bundles $(BUNDLES)
dev:        ## build runner frontend and binary, start Postgres, run the desktop app
	cd $(RUNNER) && npm run build && cargo build --release
	cd $(RUNNER) && docker compose up -d postgres
	$(MAKE) ui
	JAR_BIN=$(RUNNER)/target/release/leucobryum JAR_DIR=$(RUNNER) cargo run --features custom-protocol
desktop:    ## run the desktop shell only: no builds, no runner, no Postgres. Stays on the start page
	@test -f ui/index.html || { echo "No start page yet. Run 'make ui' once."; exit 1; }
	JAR_NO_AUTO_OPEN=1 JAR_BIN=$(RUNNER)/target/release/leucobryum JAR_DIR=$(RUNNER) cargo run --features custom-protocol
dev-ui:     ## desktop window with hot reload for the start page and the runner pages
	RUNNER=$(RUNNER) scripts/dev-ui.sh
release:    ## prepare a release: `make release VERSION=0.2.0` bumps the version, commits and tags it. Push to publish
	@test -n "$(VERSION)" || { echo "Usage: make release VERSION=x.y.z"; exit 1; }
	@test "$$(git branch --show-current)" = master || { echo "Release from master."; exit 1; }
	@test -z "$$(git status --porcelain)" || { echo "The working tree is not clean."; exit 1; }
	sed -i '0,/^version = ".*"/s//version = "$(VERSION)"/' Cargo.toml
	sed -i '0,/"version": ".*"/s//"version": "$(VERSION)"/' tauri.conf.json
	cargo update --workspace --offline
	git commit -am "Release $(VERSION)"
	git tag -a v$(VERSION) -m "Release $(VERSION)"
	@echo "Now: git push origin master v$(VERSION)"
