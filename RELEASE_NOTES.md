# Leucobryum Desktop 1.0.0

First release. Leucobryum Desktop is a Tauri window for [Leucobryum](https://github.com/AdamFeiss/leucobryum), which turns assigned Jira tickets into agent runs. The window opens a runner's web UI, manages several instances, and can start and stop a local runner for you. On Linux it uses the system WebKitGTK, not Chromium.

## Highlights

- **Start page with saved instances.** Add a local instance (name and root directory) or connect to a remote runner (IP address, optional port). Reopening a local instance starts the runner with the same arguments and the same port.
- **Remote checks.** The start page checks a remote runner before it opens, with a 5 s retry window. It shows "remote offline" when the runner does not answer, and a refresh button (or F5) checks again.
- **Instance switcher.** Use File > Switch instance (Ctrl+Shift+I) or the sidebar switcher to change instance. The app stops the local runner it started when you switch or close the window.
- **Local runtime detection.** The start page offers "run locally" only where a runner can start.
- **Separate process name.** The shell shows as `jar-desktop` in process lists.
- **Pipelines.** CI checks formatting, clippy and tests on every push. A version tag on `master` builds this package.

## Install

    sudo apt install ./Leucobryum_1.0.0_amd64.deb

Check the download against `SHA256SUMS` first. The instance list is stored in `~/.config/io.github.adamfeiss.leucobryum/instances.json` and holds no secrets.

## Known limits

- **The package contains the desktop shell only.** The runner binary and its frontend are not bundled. To run instances locally, install the runner from the [leucobryum release](https://github.com/AdamFeiss/leucobryum/releases), and set `JAR_BIN` to its binary and `JAR_DIR` to its folder. Without a runner you can still connect to a remote one.
- **Postgres is not bundled.** A local instance uses the server in `DATABASE_URL`.
- **Linux only.** The `.deb` is built for amd64. No AppImage, Windows or macOS build.
- A remote runner has no access control. Connect only to runners on a trusted network.

## Upgrading from pre-release builds

The app identifier is now `io.github.adamfeiss.leucobryum`. Copy `~/.config/de.anders-ganz.jira-agent-runner/instances.json` to `~/.config/io.github.adamfeiss.leucobryum/`.
