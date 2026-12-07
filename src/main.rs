//! Desktop window for leucobryum.
//!
//! The start page lists saved instances. A local instance starts `leucobryum jar:start` with its name, root
//! and port, a remote one only opens its address. The window then shows the runner's web UI.
//! Switching instance or closing the window stops the runner this app started, and its children.

mod instances;

use std::net::{SocketAddr, TcpStream};
#[cfg(unix)]
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Manager, RunEvent, State};

use instances::{Instance, Store, Target};

/// The runner this app started for the open instance, if any.
struct Runner(Mutex<Option<Child>>);
struct Instances(Mutex<Store>);
/// Where the window started: the bundled start page, or the Vite server under `cargo tauri dev`.
struct StartUrl(url::Url);

/// Where to find the runner binary: `JAR_BIN`, next to this executable, then `PATH`.
fn runner_bin() -> PathBuf {
    if let Some(p) = std::env::var_os("JAR_BIN") {
        return p.into();
    }
    if let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|p| p.to_path_buf()))
    {
        let sibling = dir.join("leucobryum");
        if sibling.exists() {
            return sibling;
        }
    }
    "leucobryum".into()
}

/// Whether this machine can run a runner itself: Linux, with a runner binary to start. The start page offers local
/// instances only then. `JAR_NO_LOCAL` turns it off by hand.
fn local_runtime() -> bool {
    if !cfg!(target_os = "linux") || std::env::var_os("JAR_NO_LOCAL").is_some() {
        return false;
    }
    let bin = runner_bin();
    if bin.components().count() > 1 {
        return bin.is_file();
    }
    std::env::var_os("PATH")
        .is_some_and(|paths| std::env::split_paths(&paths).any(|dir| dir.join(&bin).is_file()))
}

/// How long one probe of a remote runner waits. The start page retries; see `Launcher.vue`.
const REMOTE_CHECK_TIMEOUT: Duration = Duration::from_secs(1);

fn up(addr: SocketAddr) -> bool {
    up_within(addr, Duration::from_millis(300))
}

fn up_within(addr: SocketAddr, timeout: Duration) -> bool {
    TcpStream::connect_timeout(&addr, timeout).is_ok()
}

fn local(port: u16) -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], port))
}

/// Start the runner in its own process group, so one signal stops it and its children.
/// Nothing starts when something already listens on the port (a runner started by hand).
fn spawn_runner(name: &str, root: &str, port: u16) -> std::io::Result<Option<Child>> {
    if up(local(port)) {
        return Ok(None);
    }
    let mut cmd = Command::new(runner_bin());
    cmd.args([
        "jar:start",
        "--no-browser",
        "--mode",
        "local",
        "--instance",
        name,
        "--root",
        root,
    ])
    .args(["--port", &port.to_string()]);
    #[cfg(unix)]
    cmd.process_group(0);
    if let Some(dir) = std::env::var_os("JAR_DIR") {
        cmd.current_dir(dir);
    }
    cmd.spawn().map(Some)
}

#[cfg(not(unix))]
fn stop(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

#[cfg(unix)]
fn stop(child: &mut Child) {
    unsafe { libc::kill(-(child.id() as i32), libc::SIGTERM) };
    let deadline = Instant::now() + Duration::from_secs(8);
    while Instant::now() < deadline {
        if matches!(child.try_wait(), Ok(Some(_))) {
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    unsafe { libc::kill(-(child.id() as i32), libc::SIGKILL) };
    let _ = child.wait();
}

fn stop_runner(runner: &Runner) {
    if let Some(mut child) = runner.0.lock().unwrap().take() {
        stop(&mut child);
    }
}

#[derive(serde::Serialize)]
struct Overview {
    instances: Vec<Instance>,
    last: Option<String>,
    home: Option<String>,
    /// False when `JAR_NO_AUTO_OPEN` is set: stay on the start page instead of reopening the last instance.
    auto_open: bool,
    /// False when no runner can start here: the start page then offers remote instances only.
    local_runtime: bool,
}

#[tauri::command]
fn list_instances(store: State<Instances>) -> Overview {
    let store = store.0.lock().unwrap();
    Overview {
        instances: store.instances.clone(),
        last: store.last.clone(),
        home: std::env::var("HOME")
            .or_else(|_| std::env::var("USERPROFILE"))
            .ok(),
        auto_open: std::env::var_os("JAR_NO_AUTO_OPEN").is_none(),
        local_runtime: local_runtime(),
    }
}

#[tauri::command]
fn add_local(store: State<Instances>, name: String, root: String) -> Result<(), String> {
    let root = root.trim();
    if root.is_empty() {
        return Err("Enter a root directory.".into());
    }
    let port = instances::free_port()?;
    store.0.lock().unwrap().add(Instance {
        name,
        target: Target::Local {
            root: root.to_string(),
            port,
        },
    })
}

#[tauri::command]
fn add_remote(store: State<Instances>, name: String, address: String) -> Result<(), String> {
    let address = instances::normalize_address(&address)?;
    store.0.lock().unwrap().add(Instance {
        name,
        target: Target::Remote { address },
    })
}

#[tauri::command]
fn remove_instance(store: State<Instances>, name: String) -> Result<(), String> {
    store.0.lock().unwrap().remove(&name)
}

/// Whether something answers on the saved address of a remote instance.
#[tauri::command]
async fn check_remote(store: State<'_, Instances>, name: String) -> Result<bool, String> {
    let address = match store.0.lock().unwrap().get(&name).map(|i| i.target.clone()) {
        Some(Target::Remote { address }) => address,
        _ => return Err("Not a remote instance.".into()),
    };
    tauri::async_runtime::spawn_blocking(move || {
        let found = std::net::ToSocketAddrs::to_socket_addrs(&address);
        found
            .map(|mut a| a.any(|s| up_within(s, REMOTE_CHECK_TIMEOUT)))
            .unwrap_or(false)
    })
    .await
    .map_err(|e| e.to_string())
}

/// Starts a local runner or checks a remote one, then shows its web UI in the window.
#[tauri::command]
async fn open_instance(app: AppHandle, name: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || open_blocking(&app, &name))
        .await
        .map_err(|e| e.to_string())?
}

fn open_blocking(app: &AppHandle, name: &str) -> Result<(), String> {
    let instance = app
        .state::<Instances>()
        .0
        .lock()
        .unwrap()
        .get(name)
        .cloned()
        .ok_or("Unknown instance.")?;
    stop_runner(&app.state::<Runner>());

    let (addr, wait) = match &instance.target {
        Target::Local { root, port } => {
            let child = spawn_runner(name, root, *port).map_err(|e| {
                format!(
                    "Cannot start {}: {e}\nSet JAR_BIN to the runner binary.",
                    runner_bin().display()
                )
            })?;
            *app.state::<Runner>().0.lock().unwrap() = child;
            (format!("127.0.0.1:{port}"), Duration::from_secs(90))
        }
        Target::Remote { address } => (address.clone(), Duration::from_secs(5)),
    };

    let socket = addr.parse::<SocketAddr>().ok();
    let deadline = Instant::now() + wait;
    loop {
        if reachable(&addr, socket) {
            break;
        }
        if Instant::now() > deadline {
            stop_runner(&app.state::<Runner>());
            return Err(match instance.target {
                Target::Local { .. } => "The runner did not start within 90 s. Check that Postgres is up and DATABASE_URL is set.".into(),
                Target::Remote { .. } => format!("Nothing answers on {addr}."),
            });
        }
        std::thread::sleep(Duration::from_millis(300));
    }

    app.state::<Instances>().0.lock().unwrap().set_last(name)?;
    let url = url::Url::parse(&format!("http://{addr}/")).map_err(|e| e.to_string())?;
    app.get_webview_window("main")
        .ok_or("No window.")?
        .navigate(url)
        .map_err(|e| e.to_string())
}

fn reachable(addr: &str, socket: Option<SocketAddr>) -> bool {
    match socket {
        Some(s) => up(s),
        None => std::net::ToSocketAddrs::to_socket_addrs(addr)
            .map(|mut a| a.any(up))
            .unwrap_or(false),
    }
}

/// Stops the local runner and shows the start page with the instance list.
fn show_instances(app: &AppHandle) {
    stop_runner(&app.state::<Runner>());
    if let Some(window) = app.get_webview_window("main") {
        let mut url = app.state::<StartUrl>().0.clone();
        url.set_query(Some("choose=1"));
        let _ = window.navigate(url);
    }
}

fn main() {
    #[cfg(target_os = "linux")]
    unsafe {
        libc::prctl(libc::PR_SET_NAME, c"jar-desktop".as_ptr());
    }
    let app = tauri::Builder::default()
        // Runner pages show an instance switcher. The page cannot call the shell, so the shell hands it the list and
        // the address of the start page, which opens the chosen instance (`?open=<name>`).
        .on_page_load(|webview, payload| {
            if payload.event() != PageLoadEvent::Finished {
                return;
            }
            let app = webview.app_handle();
            let start = app.state::<StartUrl>().0.clone();
            if payload.url().origin() == start.origin() {
                return;
            }
            let store = app.state::<Instances>();
            let store = store.0.lock().unwrap();
            let instances: Vec<_> = store
                .instances
                .iter()
                .map(|i| {
                    let kind = if matches!(i.target, Target::Local { .. }) { "local" } else { "remote" };
                    serde_json::json!({ "name": i.name, "kind": kind })
                })
                .collect();
            let info = serde_json::json!({ "start": start.as_str(), "instances": instances, "current": store.last });
            let _ = webview.eval(format!("window.__JAR_SHELL__ = {info};"));
        })
        .invoke_handler(tauri::generate_handler![
            list_instances,
            add_local,
            add_remote,
            remove_instance,
            open_instance,
            check_remote
        ])
        .setup(|app| {
            let path = app.path().app_config_dir()?.join("instances.json");
            app.manage(Instances(Mutex::new(Store::load(&path))));
            app.manage(Runner(Mutex::new(None)));
            // Ctrl+C or SIGTERM kill the app before `RunEvent::Exit`, which would leave the runner behind.
            #[cfg(unix)]
            {
                let handle = app.handle().clone();
                let mut signals = signal_hook::iterator::Signals::new([
                    signal_hook::consts::SIGINT,
                    signal_hook::consts::SIGTERM,
                ])?;
                std::thread::spawn(move || {
                    if signals.forever().next().is_some() {
                        stop_runner(&handle.state::<Runner>());
                        handle.exit(0);
                    }
                });
            }
            let window = app.get_webview_window("main").ok_or("no main window")?;
            app.manage(StartUrl(window.url()?));

            /*let switch = MenuItemBuilder::with_id("instances", "Switch instance…")
                .accelerator("CmdOrCtrl+Shift+I")
                .build(app)?;
            let file = SubmenuBuilder::new(app, "File")
                .item(&switch)
                .quit()
                .build()?;
            app.set_menu(MenuBuilder::new(app).item(&file).build()?)?;*/
            Ok(())
        })
        .on_menu_event(|app, event| {
            if event.id() == "instances" {
                let app = app.clone();
                std::thread::spawn(move || show_instances(&app));
            }
        })
        .build(tauri::generate_context!())
        .expect("build app");

    app.run(|handle, event| {
        if let RunEvent::Exit = event {
            if let Some(runner) = handle.try_state::<Runner>() {
                stop_runner(&runner);
            }
        }
    });
}
