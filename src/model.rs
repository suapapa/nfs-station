use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};
use thiserror::Error;

const DEFAULT_NFS_VERSION: u8 = 4;

const fn default_nfs_version() -> u8 {
    DEFAULT_NFS_VERSION
}

/// A single NFS mount point configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MountPoint {
    pub id: String,
    pub name: String,
    pub server_address: String,
    pub server_path: String,
    pub local_path: String,
    #[serde(skip)]
    pub is_mounted: bool,
    #[serde(default = "default_nfs_version")]
    pub nfs_version: u8,
}

#[derive(Debug, Error)]
pub enum ModelError {
    #[error("invalid JSON configuration: {0}")]
    InvalidJson(#[from] serde_json::Error),
    #[error("invalid YAML configuration: {0}")]
    InvalidYaml(#[from] serde_saphyr::Error),
    #[error("failed to serialize YAML configuration: {0}")]
    YamlSerialize(#[from] serde_saphyr::SerializeError),
    #[error("unsupported NFS version {0}; expected 3 or 4")]
    InvalidNfsVersion(u8),
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ValidationError {
    #[error("validation error: required fields must not be empty")]
    EmptyField,
    #[error("a configuration with this name already exists")]
    DuplicateName,
    #[error("a configuration using this mount directory already exists")]
    DuplicateLocalPath,
    #[error("unsupported NFS version {0}; expected 3 or 4")]
    InvalidNfsVersion(u8),
}

#[derive(Debug, Serialize, Deserialize)]
struct YamlConfig {
    mount_points: Vec<YamlMountPoint>,
}

#[derive(Debug, Serialize, Deserialize)]
struct YamlMountPoint {
    name: String,
    server_address: String,
    server_path: String,
    local_path: String,
    #[serde(default = "default_nfs_version")]
    nfs_version: u8,
}

/// Generate a unique ID for a new or imported mount point.
pub fn generate_id(salt: usize) -> String {
    let micros = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_micros())
        .unwrap_or(0);
    format!("{micros}-{salt}")
}

impl MountPoint {
    /// Serialize a single mount point to pretty JSON (compatible with Flutter export).
    pub fn to_json_string(&self) -> Result<String, ModelError> {
        Ok(serde_json::to_string_pretty(self)?)
    }

    /// Deserialize a single mount point from JSON (compatible with Flutter export).
    pub fn from_json_str(json: &str) -> Result<Self, ModelError> {
        let mp: Self = serde_json::from_str(json)?;
        if mp.nfs_version != 3 && mp.nfs_version != 4 {
            return Err(ModelError::InvalidNfsVersion(mp.nfs_version));
        }
        Ok(mp)
    }

    /// Serialize mount points to the Flutter-compatible YAML format (`mount_points:` list).
    pub fn mount_points_to_yaml(points: &[Self]) -> Result<String, ModelError> {
        let cfg = YamlConfig {
            mount_points: points
                .iter()
                .map(|mp| YamlMountPoint {
                    name: mp.name.clone(),
                    server_address: mp.server_address.clone(),
                    server_path: mp.server_path.clone(),
                    local_path: mp.local_path.clone(),
                    nfs_version: mp.nfs_version,
                })
                .collect(),
        };
        Ok(serde_saphyr::to_string(&cfg)?)
    }

    /// Deserialize mount points from YAML with generated unique IDs.
    pub fn mount_points_from_yaml(yaml: &str) -> Result<Vec<Self>, ModelError> {
        Self::mount_points_from_yaml_with_ids(yaml, generate_id)
    }

    /// Deserialize mount points from YAML using a custom ID generator (for deterministic tests/CLI).
    pub fn mount_points_from_yaml_with_ids<F>(
        yaml: &str,
        mut make_id: F,
    ) -> Result<Vec<Self>, ModelError>
    where
        F: FnMut(usize) -> String,
    {
        let cfg: YamlConfig = serde_saphyr::from_str(yaml)?;
        let mut out = Vec::with_capacity(cfg.mount_points.len());
        for (idx, item) in cfg.mount_points.into_iter().enumerate() {
            if item.nfs_version != 3 && item.nfs_version != 4 {
                return Err(ModelError::InvalidNfsVersion(item.nfs_version));
            }
            out.push(Self {
                id: make_id(idx),
                name: item.name,
                server_address: item.server_address,
                server_path: item.server_path,
                local_path: item.local_path,
                is_mounted: false,
                nfs_version: item.nfs_version,
            });
        }
        Ok(out)
    }
}

/// Validate a candidate mount point against existing entries, matching `MountPointDialog._validate`.
pub fn validate_mount_point(
    candidate: &MountPoint,
    existing: &[MountPoint],
    editing_id: Option<&str>,
) -> Result<(), ValidationError> {
    let name = candidate.name.trim();
    let local_path = candidate.local_path.trim();

    if name.is_empty()
        || candidate.server_address.is_empty()
        || candidate.server_path.is_empty()
        || local_path.is_empty()
    {
        return Err(ValidationError::EmptyField);
    }

    if candidate.nfs_version != 3 && candidate.nfs_version != 4 {
        return Err(ValidationError::InvalidNfsVersion(candidate.nfs_version));
    }

    for point in existing {
        if editing_id == Some(point.id.as_str()) {
            continue;
        }
        if point.name == name {
            return Err(ValidationError::DuplicateName);
        }
        if point.local_path == local_path {
            return Err(ValidationError::DuplicateLocalPath);
        }
    }

    Ok(())
}

/// Reorder a mount point from `from_index` to `to_index` (target slot index after removal or direct index).
/// Moves item at `from_index` so it sits at `to_index` in the resulting list.
pub fn reorder_mount_points(
    points: &mut Vec<MountPoint>,
    from_index: usize,
    to_index: usize,
) -> bool {
    if from_index >= points.len() || to_index >= points.len() || from_index == to_index {
        return false;
    }
    let item = points.remove(from_index);
    points.insert(to_index, item);
    true
}

/// Insert a mount point dragged from `from_index` into the gap `insert_slot` (`0..=points.len()`),
/// where `insert_slot` denotes the boundary before item `insert_slot` (or after the last item when `insert_slot == points.len()`).
pub fn insert_mount_point_at_slot(
    points: &mut Vec<MountPoint>,
    from_index: usize,
    insert_slot: usize,
) -> bool {
    if from_index >= points.len()
        || insert_slot > points.len()
        || insert_slot == from_index
        || insert_slot == from_index + 1
    {
        return false;
    }
    let item = points.remove(from_index);
    let target_index = if insert_slot > from_index {
        insert_slot - 1
    } else {
        insert_slot
    };
    points.insert(target_index, item);
    true
}

/// Build the default JSON export filename for a mount point, matching the Flutter app.
pub fn export_filename_for(name: &str) -> String {
    format!("nfs_config_{}.json", name.replace(' ', "_"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_mp(id: &str, name: &str, local_path: &str) -> MountPoint {
        MountPoint {
            id: id.to_string(),
            name: name.to_string(),
            server_address: "192.168.1.10".to_string(),
            server_path: "/srv/nfs/share".to_string(),
            local_path: local_path.to_string(),
            is_mounted: false,
            nfs_version: 4,
        }
    }

    #[test]
    fn json_roundtrip_and_default_nfs_version() {
        let json = r#"{
            "id": "123",
            "name": "Media",
            "serverAddress": "10.0.0.2",
            "serverPath": "/export/media",
            "localPath": "~/mnt/media"
        }"#;
        let mp = MountPoint::from_json_str(json).expect("valid json");
        assert_eq!(mp.nfs_version, 4);
        assert!(!mp.is_mounted);
        let serialized = mp.to_json_string().expect("serialize");
        let back = MountPoint::from_json_str(&serialized).expect("roundtrip");
        assert_eq!(mp, back);
    }

    #[test]
    fn flutter_yaml_roundtrip() {
        let flutter_yaml = r#"mount_points:
  - name: "homin.lan - media"
    server_address: "192.168.219.146"
    server_path: "/srv/nfs/media"
    local_path: "/nfs/media"
    nfs_version: 3
  - name: "backup"
    server_address: "10.0.0.5"
    server_path: "/backup"
    local_path: "~/mnt/backup"
"#;
        let parsed =
            MountPoint::mount_points_from_yaml_with_ids(flutter_yaml, |i| format!("id-{}", i + 1))
                .expect("parse flutter yaml");
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].nfs_version, 3);
        assert_eq!(parsed[1].nfs_version, 4);

        let dumped = MountPoint::mount_points_to_yaml(&parsed).expect("dump yaml");
        let reparsed =
            MountPoint::mount_points_from_yaml_with_ids(&dumped, |i| format!("id-{}", i + 1))
                .expect("reparse yaml");
        assert_eq!(parsed, reparsed);
    }

    #[test]
    fn invalid_yaml_returns_error() {
        let err = MountPoint::mount_points_from_yaml("foo: bar\n");
        assert!(err.is_err());
    }

    #[test]
    fn validation_checks_empty_duplicates_and_edit_self() {
        let existing = vec![sample_mp("1", "NAS", "/nfs/nas")];

        let empty = sample_mp("2", "   ", "/nfs/other");
        assert_eq!(
            validate_mount_point(&empty, &existing, None),
            Err(ValidationError::EmptyField)
        );

        let dup_name = sample_mp("2", "NAS", "/nfs/other");
        assert_eq!(
            validate_mount_point(&dup_name, &existing, None),
            Err(ValidationError::DuplicateName)
        );

        let dup_path = sample_mp("2", "NAS2", "/nfs/nas");
        assert_eq!(
            validate_mount_point(&dup_path, &existing, None),
            Err(ValidationError::DuplicateLocalPath)
        );

        let edit_self = sample_mp("1", "NAS", "/nfs/nas");
        assert_eq!(
            validate_mount_point(&edit_self, &existing, Some("1")),
            Ok(())
        );

        let bad_ver = MountPoint {
            nfs_version: 2,
            ..sample_mp("2", "NAS2", "/nfs/nas2")
        };
        assert_eq!(
            validate_mount_point(&bad_ver, &existing, None),
            Err(ValidationError::InvalidNfsVersion(2))
        );
    }

    #[test]
    fn reorder_moves_item_correctly() {
        let mut list = vec![
            sample_mp("1", "A", "/a"),
            sample_mp("2", "B", "/b"),
            sample_mp("3", "C", "/c"),
        ];
        assert!(reorder_mount_points(&mut list, 0, 2));
        let names: Vec<&str> = list.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, vec!["B", "C", "A"]);
        assert!(!reorder_mount_points(&mut list, 1, 1));
        assert!(!reorder_mount_points(&mut list, 0, 10));
    }

    #[test]
    fn insert_at_slot_handles_gaps_and_noops() {
        let mut list = vec![
            sample_mp("1", "A", "/a"),
            sample_mp("2", "B", "/b"),
            sample_mp("3", "C", "/c"),
        ];
        // No-op when inserting immediately before or after self.
        assert!(!insert_mount_point_at_slot(&mut list, 0, 0));
        assert!(!insert_mount_point_at_slot(&mut list, 0, 1));

        // Drag A (0) after B (slot 2) -> [B, A, C]
        assert!(insert_mount_point_at_slot(&mut list, 0, 2));
        let names: Vec<&str> = list.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, vec!["B", "A", "C"]);

        // Drag C (2) before B (slot 0) -> [C, B, A]
        assert!(insert_mount_point_at_slot(&mut list, 2, 0));
        let names: Vec<&str> = list.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, vec!["C", "B", "A"]);

        // Drag C (0) to end (slot 3) -> [B, A, C]
        assert!(insert_mount_point_at_slot(&mut list, 0, 3));
        let names: Vec<&str> = list.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, vec!["B", "A", "C"]);
    }

    #[test]
    fn export_filename_replaces_spaces() {
        assert_eq!(
            export_filename_for("My NAS Share"),
            "nfs_config_My_NAS_Share.json"
        );
    }
}
