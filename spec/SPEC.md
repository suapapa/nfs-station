# nfs-station

`nfs-station` is a pure Rust + GPUI macOS desktop application for managing NFS (Network File System) mounts, ported from `../nfs_station`.

When invoked without arguments, `nfs-station` launches the GPUI graphical interface.
When invoked with a subcommand, `nfs-station` runs deterministic core operations for scripting and `rust-anything spec check` verification.

## Inputs

- **GUI mode** (`nfs-station`):
  - Persistent config file: `~/Library/Application Support/nfs-station/config.json` (with one-time read-only migration from `~/Library/Preferences/com.example.nfsMounter.plist` or container plist if `config.json` does not exist).
  - User-selected `.json` (single mount point) or `.yaml`/`.yml` (bulk `mount_points:` config) files via native macOS file picker.
  - System `mount` stdout for mount status detection.
- **CLI subcommands**:
  - `resolve-path <PATH> [--home <HOME>]`
  - `cmd mount --server-address <ADDR> --server-path <SPATH> --local-path <LPATH> [--nfs-version <3|4>] [--home <HOME>] [--applescript]`
  - `cmd unmount --local-path <LPATH> [--home <HOME>] [--applescript]`
  - `check-mount-output --local-path <LPATH> [--home <HOME>]` (reads `mount` output from stdin)
  - `yaml-to-json` (reads YAML from stdin)
  - `json-to-yaml` (reads JSON array of mount points from stdin)
  - `validate --candidate <JSON> [--existing <JSON_ARRAY>] [--editing-id <ID>]`
  - `migrate-plist-json` (reads `plutil -convert json` output from stdin)
  - `l10n --locale <en|ko|pl> --key <KEY>`

## Outputs

- **GUI mode**: Native macOS GPUI window (`NFS Station`) with mount point list, drag-and-drop reordering, expandable details, Add/Edit dialog, Delete confirmation, Settings dialog (Theme: System/Light/Dark, Language: System/EN/KO/PL, YAML Export/Import, optional passwordless `sudoers` command copy), Open in Finder, and `sudo -n` -> `osascript` mount/unmount with toast notifications.
- **CLI subcommands**:
  - `resolve-path`, `cmd mount`, `cmd unmount`, `json-to-yaml`, `l10n`: prints result to stdout, exit code `0`.
  - `check-mount-output`: prints `mounted` (exit `0`) or `unmounted` (exit `1`).
  - `yaml-to-json`: prints JSON array to stdout, exit code `0`.
  - `validate`: prints `ok` to stdout, exit code `0`.
  - `migrate-plist-json`: prints migrated `AppConfig` JSON to stdout, exit code `0`.

## Errors

- Invalid arguments, invalid JSON/YAML, unsupported NFS version (not `3` or `4`), empty required fields, or duplicate `name`/`localPath` print a descriptive message to `stderr` and exit with non-zero status (`1` or `2` for clap parse errors).
- In GUI mode, validation errors keep the dialog open and display an error message; mount/unmount/IO errors show an error notification toast.

## Out of scope

- Windows or Linux NFS mounting (macOS `mount -t nfs`, `umount -f`, `osascript`, `open` are targeted).
- Automatic background polling daemon when the app is closed.
- Automatic GitHub release publishing in `make_release.sh`.

## Open questions

- [x] `rust-anything` workflow mode: `rust-anything new` + `spec` workflow with GPUI default entrypoint and CLI subcommands for `spec check`.
- [x] GPUI crate stack: `gpui-kit 0.12.0` (`gpui-component` + `gpui-kit-assets`).
- [x] Storage and migration: `~/Library/Application Support/nfs-station/config.json` with one-time read-only migration from `com.example.nfsMounter.plist`.
- [x] Feature scope and packaging: 100% feature parity + `make_release.sh` `.app` bundle script.
