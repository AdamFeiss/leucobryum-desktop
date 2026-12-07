# leucobryum-desktop

Desktop window for [leucobryum](https://github.com/AdamFeiss/leucobryum). It starts `leucobryum jar:start`, waits for the web UI on `127.0.0.1:8000`, and shows it in a native window. When you close the window, it stops the runner and its children.

The shell is a separate repository so the runner keeps its own dependencies. It uses Tauri 2. On Linux the window uses the system WebKitGTK, not Chromium.

## Build

The start page is a Vue page of the runner repository (`launcher/`, built with `npm run build:launcher`). `make ui` builds it and copies it to `ui/`, which is not committed. `make run`, `make build`, `make bundle` and `make dev` call `make ui` first, so the runner repository must be next to this one (`RUNNER=...`).

Install the system libraries (Debian/Ubuntu):

    sudo apt install build-essential libwebkit2gtk-4.1-dev libsoup-3.0-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev

| Command | Result |
| --- | --- |
| `make dev` | Builds the runner (frontend and binary), starts its Postgres container, runs the app. Use this day to day. |
| `make ui` | Builds the start page in the runner repository and copies it to `ui/`. |
| `make dev-ui` | Window with hot reload: the start page and the runner pages reload on every save. Uses the debug runner build, starts Postgres, stops leftover debug runners first, refuses to start twice, and removes `public/hot` of the runner repo on exit. |
| `make run` | Builds the start page, then a dev run. Uses the runner from `JAR_BIN` or `PATH`. |
| `make build` | Release binary in `target/release/`. |
| `make bundle` | Builds the runner too, then `.deb` and AppImage (needs `cargo install tauri-cli --version '^2'`). |

## Windows

The shell builds on Windows (NSIS installer, `cargo tauri build --bundles nsis`). The runner needs Linux (`/proc`, process groups), so the Windows app offers remote instances only: `local_runtime` is false there. CI builds and tests it on `windows-latest`. The installer is not signed, so Windows SmartScreen warns on first start.

## Instances

The app starts with a list of saved instances. The last opened one opens by default (`make desktop` skips that and stays on the list). **File > Switch instance** (Ctrl+Shift+I) returns to the list.
The list is stored in `instances.json` in the app config directory (`~/.config/io.github.adamfeiss.leucobryum/`). It holds no secrets.

| Choice | Input | What the app does |
| --- | --- | --- |
| Run locally (Linux only) | Instance name, root directory | Picks a free port once and keeps it. Starts `leucobryum jar:start --no-browser --mode local --instance <name> --root <dir> --port <port>`. Opening the instance again starts the runner with the same arguments. |
| Connect to a remote runner | Instance name, IP address (port optional, default 8000) | Opens `http://<address>/`. Starts and stops nothing. |

The runner creates the database `jar_<name>` and the directory layout, and applies the migrations (see the runner's README, section Architecture).
Instance settings such as the Jira credentials go in `<root>/.jar/.env`.
Closing the window, or switching instance, stops the runner this app started.

The sidebar of every runner page has an instance switcher. The app gives each page the instance list as `window.__JAR_SHELL__` after it loads. Choosing an instance sends the window to the start page with `?open=<name>`, which stops the current local runner and opens the other one. The page does not call the shell directly, so a remote runner cannot run shell commands.

## Settings (environment)

| Variable | Default | Meaning |
| --- | --- | --- |
| `JAR_BIN` | next to this binary, then `PATH` | Runner binary |
| `JAR_DIR` | current directory | Working directory of the runner. It holds the base `.env` (`DATABASE_URL` of the Postgres server) and the built frontend. |

If a runner already listens on the instance's port, the window uses it and does not stop it on exit.

Postgres must be running. A local instance uses the server in `DATABASE_URL`.

## Deployment status and open steps

The `.deb` and the AppImage contain the shell only. `make runner` copies the runner binary to `target/release/`, but `tauri.conf.json` does not list it, so it is not in the package (`dpkg -c` shows only the shell). The runner and these parts stay outside the package:

| Part | Current state | Gap |
| --- | --- | --- |
| Postgres | `compose.yaml` of the runner (port 5433). `DATABASE_URL` is in `.env`. | Not bundled. The user starts it by hand. |
| `.env` | Base `.env` from `JAR_DIR`, plus `<root>/.jar/.env` per instance. | A menu launch has no useful `JAR_DIR`. |
| Migrations | Compiled into the runner. `jar:start --instance` applies them. | None. |
| Frontend assets | `public/build` and `resources/views` of the runner. | Not in the bundle. Check whether the runner finds them outside its repository. |
| Agents | Child processes of the runner (`claude -p` in a git worktree). | They need `claude`, `git`, `glab` and, optionally, `docker` on the machine. |

Agents are not separate deployable units. They run on the user's machine and use the user's Claude, `glab` and git logins and repositories. The runner has no login, so it is a single-user, local application.

Open steps for an installable app:

1. **Postgres.** Add it as a package dependency, or let the shell start the compose container. Alternative: change the runner to SQLite.
2. **Config.** Done in part: each instance has `<root>/.jar/.env`. Still open: a base `.env` with `DATABASE_URL` and `APP_KEY` outside the repository, and a first-run screen for the `JIRA_*` values.
3. **Migrate.** Done: `jar:start --instance` creates the database and migrates it.
4. **Assets.** Verify where the runner looks for `public/build`. If it looks in the working directory, put the assets in the bundle resources and set the working directory.
5. **Prerequisites.** List `claude`, `git`, `glab` and `docker` in `Depends` or `Recommends` of the `.deb`. Or check for them at start-up and show an error.

For a shared team server, run the runner and Postgres on one host with `deploy/leucobryum.service` of the runner. The shell then only opens that URL.

## Pipelines

GitHub Actions, in `.github/workflows/`:

- **CI** (`ci.yml`): on every push to `master` and on pull requests. `cargo fmt --check`, `cargo clippy -D warnings` and `cargo test`, on Linux and on Windows.
- **Release** (`release.yml`): on a tag `vX.Y.Z`. It checks that the tag is on `master` and matches the version in `Cargo.toml` and `tauri.conf.json`. Then it builds the runner and the start page, runs `make bundle BUNDLES=deb`, and keeps the `.deb`, `SHA256SUMS` and the runner commit as the artifact `bundles`. It does not publish a GitHub release. The job `bundle-windows` builds the NSIS installer the same way, as the artifact `bundles-windows`. A manual run (Actions > Release > Run workflow) builds the same artifacts.

To release:

```
make release VERSION=0.2.0        # bumps the version, commits "Release 0.2.0", tags v0.2.0
git push origin master v0.2.0     # the tag starts the build
gh release create v0.2.0 <files> --notes-file RELEASE_NOTES.md   # upload the .deb and SHA256SUMS by hand
```

The runner repository is private. The release workflow needs a repository secret `RUNNER_REPO_TOKEN`: a fine-grained personal access token with read access to the contents of `AdamFeiss/leucobryum`.
