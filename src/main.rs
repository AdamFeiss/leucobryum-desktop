//! Desktop window for leucobryum.
//!
//! Starts the runner (`jar:start`), waits until the web UI answers, then points the window at it.
//! When the window closes, the runner and all its children are stopped.

use std::net::{SocketAddr, TcpStream};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use tauri::{Manager, RunEvent};

struct Runner(Mutex<Option<Child>>);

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

fn port() -> u16 {
    std::env::var("JAR_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8000)
}

fn up(port: u16) -> bool {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    TcpStream::connect_timeout(&addr, Duration::from_millis(300)).is_ok()
}

/// Start the runner in its own process group, so one signal stops it and its children.
/// Skipped when something already listens on the port (a runner started by hand).
fn spawn_runner(port: u16) -> std::io::Result<Option<Child>> {
    if up(port) {
        return Ok(None);
    }
    let mut cmd = Command::new(runner_bin());
    cmd.arg("jar:start").process_group(0);
    if let Some(dir) = std::env::var_os("JAR_DIR") {
        cmd.current_dir(dir);
    }
    cmd.spawn().map(Some)
}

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

fn main() {
    let port = port();
    let app = tauri::Builder::default()
        .setup(move |app| {
            let child = spawn_runner(port)?;
            app.manage(Runner(Mutex::new(child)));

            let window = app.get_webview_window("main").expect("main window");
            std::thread::spawn(move || {
                let deadline = Instant::now() + Duration::from_secs(90);
                while Instant::now() < deadline {
                    if up(port) {
                        let url = url::Url::parse(&format!("http://127.0.0.1:{port}/")).unwrap();
                        let _ = window.navigate(url);
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(300));
                }
                let _ = window.eval(
                    "document.getElementById('msg').outerHTML = '<div id=\"err\">Runner did not start within 90 s.\\nCheck that leucobryum is installed (JAR_BIN) and Postgres is up.</div>'",
                );
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("build app");

    app.run(|handle, event| {
        if let RunEvent::Exit = event {
            if let Some(runner) = handle.try_state::<Runner>() {
                if let Some(child) = runner.0.lock().unwrap().as_mut() {
                    stop(child);
                }
            }
        }
    });
}
