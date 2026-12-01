use crate::model::MountPoint;
use std::fs;
use std::process::Command;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum NfsError {
    #[error("failed to create local directory: {0}")]
    CreateDir(#[from] std::io::Error),
    #[error("mount failed: {0}")]
    MountFailed(String),
    #[error("unmount failed: {0}")]
    UnmountFailed(String),
    #[error("failed to open Finder: {0}")]
    OpenFinderFailed(String),
}

/// Expand leading `~` or `~/` using `home` (or `$HOME` when `home` is `None`).
pub fn resolve_path(path: &str, home: Option<&str>) -> String {
    let resolved_home = home
        .map(str::to_string)
        .or_else(|| std::env::var("HOME").ok());

    if let Some(h) = resolved_home {
        if path == "~" {
            return h;
        }
        if let Some(rest) = path.strip_prefix("~/") {
            return format!("{h}/{rest}");
        }
    }
    path.to_string()
}

/// Check whether `resolved_local_path` appears as an active mount in `mount` stdout.
/// Uses the exact `' on <path> ('` pattern from the original Flutter implementation.
pub fn is_mounted_in_output(mount_stdout: &str, resolved_local_path: &str) -> bool {
    let needle = format!(" on {resolved_local_path} (");
    mount_stdout.contains(&needle)
}

/// Build the macOS `mount -t nfs` shell command.
pub fn build_mount_command(mp: &MountPoint, resolved_local_path: &str) -> String {
    format!(
        "mount -t nfs -o nfsvers={},resvport,rw,nfc \"{}:{}\" \"{}\"",
        mp.nfs_version, mp.server_address, mp.server_path, resolved_local_path
    )
}

/// Build the macOS `umount -f` shell command.
pub fn build_unmount_command(resolved_local_path: &str) -> String {
    format!("umount -f \"{resolved_local_path}\"")
}

/// Wrap a shell command in an AppleScript `do shell script ... with administrator privileges` call.
pub fn build_applescript(command: &str) -> String {
    let escaped = command.replace('\\', "\\\\").replace('"', "\\\"");
    format!("do shell script \"{escaped}\" with administrator privileges")
}

/// Build arguments for non-interactive `sudo -n /sbin/mount ...`.
pub fn build_sudo_mount_args(mp: &MountPoint, resolved_local_path: &str) -> Vec<String> {
    vec![
        "-n".to_string(),
        "/sbin/mount".to_string(),
        "-t".to_string(),
        "nfs".to_string(),
        "-o".to_string(),
        format!("nfsvers={},resvport,rw,nfc", mp.nfs_version),
        format!("{}:{}", mp.server_address, mp.server_path),
        resolved_local_path.to_string(),
    ]
}

/// Build arguments for non-interactive `sudo -n /sbin/umount -f ...`.
pub fn build_sudo_unmount_args(resolved_local_path: &str) -> Vec<String> {
    vec![
        "-n".to_string(),
        "/sbin/umount".to_string(),
        "-f".to_string(),
        resolved_local_path.to_string(),
    ]
}

/// Return true when `sudo -n` failed due to missing `NOPASSWD` authorization
/// rather than an underlying `mount` / `umount` failure.
pub fn should_fallback_to_osascript(sudo_stderr: &str) -> bool {
    let trimmed = sudo_stderr.trim();
    if trimmed.is_empty() {
        return true;
    }
    let lower = trimmed.to_ascii_lowercase();
    lower.contains("a password is required")
        || lower.contains("a terminal is required")
        || lower.contains("not in the sudoers")
        || lower.contains("not allowed to run sudo")
        || lower.starts_with("sudo:")
}

/// Return the shell command a user can run once to enable passwordless `sudo -n`
/// for NFS mounts and unmounts.
pub fn sudoers_setup_command() -> &'static str {
    "printf '%s ALL=(ALL) NOPASSWD: /sbin/mount -t nfs *, /sbin/umount -f *\\n' \"$USER\" | sudo tee /etc/sudoers.d/nfs-station >/dev/null && sudo chmod 0440 /etc/sudoers.d/nfs-station && sudo visudo -c"
}

fn run_privileged_command(sudo_args: &[String], osascript_shell_cmd: &str) -> Result<(), String> {
    if let Ok(output) = Command::new("/usr/bin/sudo").args(sudo_args).output() {
        if output.status.success() {
            return Ok(());
        }
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        if !should_fallback_to_osascript(&stderr) {
            return Err(stderr);
        }
    }

    let script = build_applescript(osascript_shell_cmd);
    let output = Command::new("osascript")
        .args(["-e", &script])
        .output()
        .map_err(|e| e.to_string())?;

    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    Ok(())
}

/// Disk space statistics for a mounted NFS share (in bytes).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MountSpaceStats {
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub available_bytes: u64,
    pub used_percent: f32,
}

/// Runtime status snapshot for a configured mount point.
#[derive(Debug, Clone, PartialEq)]
pub struct MountRuntimeStatus {
    pub id: String,
    pub is_mounted: bool,
    pub mount_options: Option<String>,
    pub space_stats: Option<MountSpaceStats>,
}

/// Extract the parenthesized mount flags (e.g. `nfs, nodev, nosuid`) from `mount` stdout.
pub fn extract_mount_details(mount_stdout: &str, resolved_local_path: &str) -> Option<String> {
    let needle = format!(" on {resolved_local_path} (");
    for line in mount_stdout.lines() {
        if let Some(pos) = line.find(&needle) {
            let after_paren = &line[pos + needle.len()..];
            if let Some(end) = after_paren.rfind(')') {
                return Some(after_paren[..end].trim().to_string());
            }
        }
    }
    None
}

/// Parse `df -P -k <path>` output into [`MountSpaceStats`].
pub fn parse_df_posix_kb(stdout: &str) -> Option<MountSpaceStats> {
    let data_line = stdout.lines().nth(1)?.trim();
    if data_line.is_empty() {
        return None;
    }
    let cols: Vec<&str> = data_line.split_whitespace().collect();
    // POSIX `df -P -k`: Filesystem 1024-blocks Used Available Capacity Mounted-on...
    if cols.len() < 5 {
        return None;
    }
    let total_kb: u64 = cols[1].parse().ok()?;
    let used_kb: u64 = cols[2].parse().ok()?;
    let avail_kb: u64 = cols[3].parse().ok()?;
    let total_bytes = total_kb.saturating_mul(1024);
    let used_bytes = used_kb.saturating_mul(1024);
    let available_bytes = avail_kb.saturating_mul(1024);
    let denom = used_bytes.saturating_add(available_bytes);
    let used_percent = if denom > 0 {
        ((used_bytes as f64 / denom as f64) * 100.0) as f32
    } else if total_bytes > 0 {
        ((used_bytes as f64 / total_bytes as f64) * 100.0) as f32
    } else {
        0.0
    };
    Some(MountSpaceStats {
        total_bytes,
        used_bytes,
        available_bytes,
        used_percent: used_percent.clamp(0.0, 100.0),
    })
}

/// Format a byte count into human-readable units (B, KB, MB, GB, TB).
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut val = bytes as f64;
    let mut unit_idx = 0;
    while val >= 1024.0 && unit_idx < UNITS.len() - 1 {
        val /= 1024.0;
        unit_idx += 1;
    }
    if unit_idx == 0 {
        format!("{bytes} B")
    } else {
        format!("{val:.1} {}", UNITS[unit_idx])
    }
}

/// Service executing macOS NFS mount, unmount, status check, and Finder actions.
#[derive(Debug, Default, Clone, Copy)]
pub struct NfsService;

impl NfsService {
    /// Query `mount` once and inspect mount flags + `df -P -k` space usage for mounted targets.
    pub fn inspect_all(paths: Vec<(String, String)>) -> Vec<MountRuntimeStatus> {
        let mount_stdout = Command::new("mount")
            .output()
            .ok()
            .filter(|out| out.status.success())
            .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
            .unwrap_or_default();

        paths
            .into_iter()
            .map(|(id, local_path)| {
                let resolved = resolve_path(&local_path, None);
                let is_mounted = is_mounted_in_output(&mount_stdout, &resolved);
                let mount_options = if is_mounted {
                    extract_mount_details(&mount_stdout, &resolved)
                } else {
                    None
                };
                let space_stats = if is_mounted {
                    Command::new("df")
                        .args(["-P", "-k", &resolved])
                        .output()
                        .ok()
                        .filter(|out| out.status.success())
                        .and_then(|out| parse_df_posix_kb(&String::from_utf8_lossy(&out.stdout)))
                } else {
                    None
                };

                MountRuntimeStatus {
                    id,
                    is_mounted,
                    mount_options,
                    space_stats,
                }
            })
            .collect()
    }

    /// Query the system `mount` command to see if `local_path` is currently mounted.
    pub fn is_mounted(local_path: &str) -> bool {
        let resolved = resolve_path(local_path, None);
        let Ok(output) = Command::new("mount").output() else {
            return false;
        };
        if !output.status.success() {
            return false;
        }
        let stdout = String::from_utf8_lossy(&output.stdout);
        is_mounted_in_output(&stdout, &resolved)
    }

    /// Mount an NFS share, creating `local_path` first if missing.
    /// Attempts passwordless `sudo -n` first and falls back to `osascript`.
    pub fn mount(mp: &MountPoint) -> Result<(), NfsError> {
        if Self::is_mounted(&mp.local_path) {
            return Ok(());
        }

        let resolved = resolve_path(&mp.local_path, None);
        fs::create_dir_all(&resolved)?;

        let sudo_args = build_sudo_mount_args(mp, &resolved);
        let cmd = build_mount_command(mp, &resolved);
        run_privileged_command(&sudo_args, &cmd).map_err(NfsError::MountFailed)
    }

    /// Unmount an NFS share via `umount -f`.
    /// Attempts passwordless `sudo -n` first and falls back to `osascript`.
    pub fn unmount(mp: &MountPoint) -> Result<(), NfsError> {
        if !Self::is_mounted(&mp.local_path) {
            return Ok(());
        }

        let resolved = resolve_path(&mp.local_path, None);
        let sudo_args = build_sudo_unmount_args(&resolved);
        let cmd = build_unmount_command(&resolved);

        if let Err(stderr) = run_privileged_command(&sudo_args, &cmd) {
            if !Self::is_mounted(&mp.local_path) {
                return Ok(());
            }
            return Err(NfsError::UnmountFailed(stderr));
        }
        Ok(())
    }

    /// Open the resolved local directory in macOS Finder (`open <path>`).
    pub fn open_in_finder(local_path: &str) -> Result<(), NfsError> {
        let resolved = resolve_path(local_path, None);
        let status = Command::new("open").arg(&resolved).status()?;
        if !status.success() {
            return Err(NfsError::OpenFinderFailed(format!(
                "open exited with status {status}"
            )));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_path_expands_tilde() {
        assert_eq!(
            resolve_path("~/mnt/nas", Some("/Users/alice")),
            "/Users/alice/mnt/nas"
        );
        assert_eq!(resolve_path("~", Some("/Users/alice")), "/Users/alice");
        assert_eq!(resolve_path("/nfs/data", Some("/Users/alice")), "/nfs/data");
    }

    #[test]
    fn mount_output_matching_is_exact() {
        let sample = "\
/dev/disk3s1 on / (apfs, sealed, local, read-only)
192.168.1.10:/srv/share on /nfs/share (nfs, nodev, nosuid, mounted by alice)
";
        assert!(is_mounted_in_output(sample, "/nfs/share"));
        assert!(!is_mounted_in_output(sample, "/nfs/share2"));
        assert!(!is_mounted_in_output(sample, "/nfs"));
    }

    #[test]
    fn command_and_applescript_building() {
        let mp = MountPoint {
            id: "1".into(),
            name: "test".into(),
            server_address: "192.168.1.10".into(),
            server_path: "/srv/nfs".into(),
            local_path: "/nfs/test".into(),
            is_mounted: false,
            nfs_version: 3,
        };
        let cmd = build_mount_command(&mp, "/nfs/test");
        assert_eq!(
            cmd,
            "mount -t nfs -o nfsvers=3,resvport,rw,nfc \"192.168.1.10:/srv/nfs\" \"/nfs/test\""
        );
        let script = build_applescript(&cmd);
        assert_eq!(
            script,
            "do shell script \"mount -t nfs -o nfsvers=3,resvport,rw,nfc \\\"192.168.1.10:/srv/nfs\\\" \\\"/nfs/test\\\"\" with administrator privileges"
        );
        assert_eq!(
            build_unmount_command("/nfs/test"),
            "umount -f \"/nfs/test\""
        );
        assert_eq!(
            build_sudo_mount_args(&mp, "/nfs/test"),
            vec![
                "-n",
                "/sbin/mount",
                "-t",
                "nfs",
                "-o",
                "nfsvers=3,resvport,rw,nfc",
                "192.168.1.10:/srv/nfs",
                "/nfs/test",
            ]
        );
        assert_eq!(
            build_sudo_unmount_args("/nfs/test"),
            vec!["-n", "/sbin/umount", "-f", "/nfs/test"]
        );
    }

    #[test]
    fn sudo_fallback_detection_distinguishes_auth_from_mount_errors() {
        assert!(should_fallback_to_osascript("sudo: a password is required"));
        assert!(should_fallback_to_osascript(
            "sudo: a terminal is required to read the password"
        ));
        assert!(should_fallback_to_osascript(""));
        assert!(!should_fallback_to_osascript(
            "mount_nfs: can't mount /srv/nfs from 192.168.1.10 onto /nfs/test: Operation timed out"
        ));
    }

    #[test]
    fn mount_details_and_df_parsing() {
        let sample = "\
/dev/disk3s1 on / (apfs, sealed, local, read-only)
192.168.1.10:/srv/share on /nfs/share (nfs, nodev, nosuid, mounted by alice)
";
        assert_eq!(
            extract_mount_details(sample, "/nfs/share").as_deref(),
            Some("nfs, nodev, nosuid, mounted by alice")
        );
        assert_eq!(extract_mount_details(sample, "/nfs/other"), None);

        let df_out = "\
Filesystem     1024-blocks      Used Available Capacity  Mounted on
192.168.1.10:/srv/share 104857600  26214400  78643200    25%    /nfs/share
";
        let stats = parse_df_posix_kb(df_out).expect("df parsed");
        assert_eq!(stats.total_bytes, 100 * 1024 * 1024 * 1024);
        assert_eq!(stats.used_bytes, 25 * 1024 * 1024 * 1024);
        assert_eq!(stats.available_bytes, 75 * 1024 * 1024 * 1024);
        assert!((stats.used_percent - 25.0).abs() < 0.1);
        assert_eq!(format_bytes(stats.used_bytes), "25.0 GB");
    }
}
