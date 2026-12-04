# leucobryum-desktop

Desktop window for [leucobryum](https://github.com/AdamFeiss/leucobryum). It starts `leucobryum jar:start`, waits for the web UI on `127.0.0.1:8000`, and shows it in a native window. When you close the window, it stops the runner and its children.

The shell is a separate repository so the runner keeps its own dependencies. It uses Tauri 2. On Linux the window uses the system WebKitGTK, not Chromium.

## Build

Install the system libraries (Debian/Ubuntu):

    sudo apt install build-essential libwebkit2gtk-4.1-dev libsoup-3.0-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev

| Command | Result |
| --- | --- |
| `make run` | Dev run. Uses the runner from `JAR_BIN` or `PATH`. |
| `make build` | Release binary in `target/release/`. |
| `make bundle` | Builds the runner too, then `.deb` and AppImage (needs `cargo install tauri-cli --version '^2'`). |

## Settings (environment)

| Variable | Default | Meaning |
| --- | --- | --- |
| `JAR_BIN` | next to this binary, then `PATH` | Runner binary |
| `JAR_PORT` | `8000` | Port of the web UI (same as `SERVER_PORT`) |
| `JAR_DIR` | current directory | Working directory of the runner (where `.env` is) |

If a runner already listens on the port, the window uses it and does not stop it on exit.

Postgres must be running. The runner reads its `.env` from `JAR_DIR`.

## Deployment status and open steps

The `.deb` and the AppImage contain the shell and the runner binary only. These parts stay outside the package:

| Part | Current state | Gap |
| --- | --- | --- |
| Postgres | `compose.yaml` of the runner (port 5433). `DATABASE_URL` is in `.env`. | Not bundled. The user starts it by hand. |
| `.env` | Read from `JAR_DIR` (default: current directory). | A menu launch has no useful working directory. |
| Migrations | Compiled into the runner. `migrate` applies them. | Nothing runs `migrate` on first start. |
| Frontend assets | `public/build` and `resources/views` of the runner. | Not in the bundle. Check whether the runner finds them outside its repository. |
| Agents | Child processes of the runner (`claude -p` in a git worktree). | They need `claude`, `git`, `glab` and, optionally, `docker` on the machine. |

Agents are not separate deployable units. They run on the user's machine and use the user's Claude, `glab` and git logins and repositories. The runner has no login, so it is a single-user, local application.

Open steps for an installable app:

1. **Postgres.** Add it as a package dependency, or let the shell start the compose container. Alternative: change the runner to SQLite.
2. **Config.** Set `JAR_DIR` to `~/.config/claude-code/`. On first run, create `.env` there and run `key:generate`. Add a first-run screen for the `JIRA_*` values.
3. **Migrate.** Run `leucobryum migrate` before `jar:start`.
4. **Assets.** Verify where the runner looks for `public/build`. If it looks in the working directory, put the assets in the bundle resources and set the working directory.
5. **Prerequisites.** List `claude`, `git`, `glab` and `docker` in `Depends` or `Recommends` of the `.deb`. Or check for them at start-up and show an error.

For a shared team server, run the runner and Postgres on one host with `deploy/leucobryum.service` of the runner. The shell then only opens that URL.
