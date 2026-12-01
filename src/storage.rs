use crate::i18n::Locale;
use crate::model::MountPoint;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use thiserror::Error;

/// Theme mode preference matching Flutter's `ThemeMode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AppThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

/// Persisted application configuration.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default)]
    pub mount_points: Vec<MountPoint>,
    #[serde(default)]
    pub theme_mode: AppThemeMode,
    #[serde(default)]
    pub locale: Option<Locale>,
}

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),
}

/// Manages loading, migrating, and atomically saving `config.json`.
#[derive(Debug, Clone)]
pub struct ConfigStore {
    path: PathBuf,
}

impl ConfigStore {
    /// Create a store using the default macOS Application Support path.
    pub fn default_store() -> Self {
        let base = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
        Self {
            path: base.join("nfs-station").join("config.json"),
        }
    }

    /// Create a store backed by a specific file path (useful for tests).
    pub fn with_path(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// Return the path of `config.json`.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Load `config.json` if present; otherwise try one-time read-only migration
    /// from the original Flutter `SharedPreferences` plist.
    pub fn load_or_migrate(&self) -> AppConfig {
        if self.path.exists() {
            match fs::read_to_string(&self.path) {
                Ok(raw) => match serde_json::from_str::<AppConfig>(&raw) {
                    Ok(cfg) => return cfg,
                    Err(err) => {
                        eprintln!(
                            "warning: failed to parse {}: {err}; using defaults",
                            self.path.display()
                        );
                        return AppConfig::default();
                    }
                },
                Err(err) => {
                    eprintln!(
                        "warning: failed to read {}: {err}; using defaults",
                        self.path.display()
                    );
                    return AppConfig::default();
                }
            }
        }

        if let Some(migrated) = Self::try_migrate_flutter_plist() {
            if let Err(err) = self.save(&migrated) {
                eprintln!(
                    "warning: failed to persist migrated config to {}: {err}",
                    self.path.display()
                );
            }
            return migrated;
        }

        AppConfig::default()
    }

    /// Atomically write `config` as pretty JSON to `self.path`.
    pub fn save(&self, config: &AppConfig) -> Result<(), StorageError> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(config)?;
        let tmp_path = self.path.with_extension("json.tmp");
        fs::write(&tmp_path, json)?;
        fs::rename(&tmp_path, &self.path)?;
        Ok(())
    }

    fn try_migrate_flutter_plist() -> Option<AppConfig> {
        let home = dirs::home_dir()?;
        let candidates = [
            home.join("Library/Preferences/com.example.nfsMounter.plist"),
            home.join(
                "Library/Containers/com.example.nfsMounter/Data/Library/Preferences/com.example.nfsMounter.plist",
            ),
        ];

        for plist_path in candidates {
            if !plist_path.exists() {
                continue;
            }
            let Ok(output) = Command::new("/usr/bin/plutil")
                .args(["-convert", "json", "-o", "-"])
                .arg(&plist_path)
                .output()
            else {
                continue;
            };
            if !output.status.success() {
                continue;
            }
            let json_str = String::from_utf8_lossy(&output.stdout);
            if let Some(cfg) = parse_flutter_plist_json(&json_str) {
                return Some(cfg);
            }
        }
        None
    }
}

/// Parse JSON produced by `plutil -convert json` on Flutter's `SharedPreferences` plist.
pub fn parse_flutter_plist_json(json_str: &str) -> Option<AppConfig> {
    let root: serde_json::Value = serde_json::from_str(json_str).ok()?;
    let obj = root.as_object()?;

    let mut found_any = false;
    let mut config = AppConfig::default();

    if let Some(mp_json) = obj.get("flutter.mount_points").and_then(|v| v.as_str())
        && let Ok(points) = serde_json::from_str::<Vec<MountPoint>>(mp_json)
    {
        config.mount_points = points;
        found_any = true;
    }

    if let Some(theme_str) = obj.get("flutter.theme_mode").and_then(|v| v.as_str()) {
        config.theme_mode = match theme_str {
            "light" => AppThemeMode::Light,
            "dark" => AppThemeMode::Dark,
            _ => AppThemeMode::System,
        };
        found_any = true;
    }

    if found_any { Some(config) } else { None }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flutter_plist_json_migration_parses_mount_points_and_theme() {
        let plist_json = r#"{
            "flutter.mount_points": "[{\"id\":\"1\",\"name\":\"NAS\",\"serverAddress\":\"10.0.0.1\",\"serverPath\":\"/srv\",\"localPath\":\"/nfs/nas\",\"nfsVersion\":3}]",
            "flutter.theme_mode": "dark",
            "NSOSPLastRootDirectory": "file:///Users/alice"
        }"#;
        let cfg = parse_flutter_plist_json(plist_json).expect("migrated");
        assert_eq!(cfg.theme_mode, AppThemeMode::Dark);
        assert_eq!(cfg.mount_points.len(), 1);
        assert_eq!(cfg.mount_points[0].name, "NAS");
        assert_eq!(cfg.mount_points[0].nfs_version, 3);
    }

    #[test]
    fn config_store_save_and_load_roundtrip() {
        let dir = std::env::temp_dir().join(format!(
            "nfs_station_test_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let path = dir.join("config.json");
        let store = ConfigStore::with_path(&path);

        let cfg = AppConfig {
            mount_points: vec![MountPoint {
                id: "1".into(),
                name: "Work".into(),
                server_address: "192.168.1.2".into(),
                server_path: "/srv/work".into(),
                local_path: "/nfs/work".into(),
                is_mounted: false,
                nfs_version: 4,
            }],
            theme_mode: AppThemeMode::Light,
            locale: Some(Locale::Ko),
        };
        store.save(&cfg).expect("save");
        let loaded = store.load_or_migrate();
        assert_eq!(cfg, loaded);

        let _ = fs::remove_dir_all(&dir);
    }
}
