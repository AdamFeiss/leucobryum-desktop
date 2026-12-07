//! Saved runner instances: `instances.json` in the app config directory.
use std::net::TcpListener;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Target {
    /// A runner this app starts on this machine.
    Local { root: String, port: u16 },
    /// A runner somebody else started. `address` is `host:port`.
    Remote { address: String },
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Instance {
    pub name: String,
    #[serde(flatten)]
    pub target: Target,
}

#[derive(Default, Debug, Serialize, Deserialize)]
pub struct Store {
    pub instances: Vec<Instance>,
    /// Name of the instance opened last. It opens by default on the next start.
    pub last: Option<String>,
    #[serde(skip)]
    path: PathBuf,
}

impl Store {
    pub fn load(path: &Path) -> Self {
        let mut store: Store = std::fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        store.path = path.to_path_buf();
        store
    }

    pub fn save(&self) -> Result<(), String> {
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(&self.path, text).map_err(|e| e.to_string())
    }

    pub fn get(&self, name: &str) -> Option<&Instance> {
        self.instances.iter().find(|i| i.name == name)
    }

    pub fn add(&mut self, instance: Instance) -> Result<(), String> {
        validate_name(&instance.name)?;
        if self.get(&instance.name).is_some() {
            return Err(format!(
                "An instance named `{}` exists already.",
                instance.name
            ));
        }
        self.instances.push(instance);
        self.save()
    }

    pub fn remove(&mut self, name: &str) -> Result<(), String> {
        self.instances.retain(|i| i.name != name);
        if self.last.as_deref() == Some(name) {
            self.last = None;
        }
        self.save()
    }

    pub fn set_last(&mut self, name: &str) -> Result<(), String> {
        self.last = Some(name.to_string());
        self.save()
    }
}

/// Same rule as the runner: the name becomes a database name and a directory name.
pub fn validate_name(name: &str) -> Result<(), String> {
    let ok = !name.is_empty()
        && name.len() <= 40
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
    if ok {
        Ok(())
    } else {
        Err("The name must be 1-40 characters of a-z, 0-9, `-` or `_`.".into())
    }
}

/// `192.168.1.5`, `host:8001` or `http://host:8001/` give `host:port`. The port defaults to 8000.
pub fn normalize_address(input: &str) -> Result<String, String> {
    let rest = input
        .trim()
        .trim_start_matches("http://")
        .trim_end_matches('/');
    if rest.is_empty() || rest.contains('/') || rest.contains(' ') || rest.starts_with("https://") {
        return Err("Enter an address like `192.168.1.5` or `192.168.1.5:8001`.".into());
    }
    match rest.rsplit_once(':') {
        Some((host, port)) if !host.is_empty() && port.parse::<u16>().is_ok() => {
            Ok(rest.to_string())
        }
        Some(_) => Err("The port is not a number.".into()),
        None => Ok(format!("{rest}:8000")),
    }
}

/// A free port on this machine, taken once when the instance is created and then kept.
pub fn free_port() -> Result<u16, String> {
    TcpListener::bind(("127.0.0.1", 0))
        .and_then(|l| l.local_addr())
        .map(|a| a.port())
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses() {
        assert_eq!(normalize_address("10.0.0.5").unwrap(), "10.0.0.5:8000");
        assert_eq!(
            normalize_address(" http://10.0.0.5:8001/ ").unwrap(),
            "10.0.0.5:8001"
        );
        assert!(normalize_address("").is_err());
        assert!(normalize_address("host:abc").is_err());
        assert!(normalize_address("https://host").is_err());
    }

    #[test]
    fn store_round_trip() {
        let path =
            std::env::temp_dir().join(format!("jar-desktop-{}/instances.json", std::process::id()));
        let mut store = Store::load(&path);
        store
            .add(Instance {
                name: "a".into(),
                target: Target::Local {
                    root: "/r".into(),
                    port: 8001,
                },
            })
            .unwrap();
        store
            .add(Instance {
                name: "b".into(),
                target: Target::Remote {
                    address: "h:8000".into(),
                },
            })
            .unwrap();
        assert!(store
            .add(Instance {
                name: "a".into(),
                target: Target::Remote {
                    address: "x:1".into()
                }
            })
            .is_err());
        store.set_last("b").unwrap();
        let again = Store::load(&path);
        assert_eq!(again.instances.len(), 2);
        assert_eq!(again.last.as_deref(), Some("b"));
        assert_eq!(
            again.get("a").unwrap().target,
            Target::Local {
                root: "/r".into(),
                port: 8001
            }
        );
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }
}
