# Architecture Decision Records (ADRs)

## ADR-001: Use `rust-anything new` + `spec` workflow for Dart/Flutter -> Rust port
Status: accepted (2026-12-01)
Context: `rust-anything analyze` (v5.1.0) does not support Dart/Flutter and only detects the 31 LOC macOS Swift runner stubs in `../nfs_station`.
Decision: Scaffold `/Users/suapapa/ws/nfs-station` with `rust-anything new` and `spec/SPEC.md` + `spec/cases/` for deterministic CLI verification of all core logic, while keeping `whole-app.md` governance docs (`DECISIONS.md`, `GLOSSARY.md`, `MAP.md`). Running `nfs-station` with no subcommand launches the GPUI GUI.
Consequences: Core logic (path resolution, mount/unmount command building, mount status parsing, YAML/JSON serialization, validation, plist migration, localization) is verified by both `cargo test` and `rust-anything spec check`.

## ADR-002: Use `gpui-kit 0.12.0` (`gpui-component`) for the desktop UI
Status: accepted (2026-12-01)
Context: `gpui-kit 0.12.0` (`gpui-pre 0.3.15`, `gpui-component 0.12.0`, `gpui-base 0.12.0`, `gpui-kit-assets 0.12.0`) is available in the local Cargo cache and provides native macOS rendering, Korean IME-capable text inputs, dialogs, notifications, radio/select controls, themes, and Lucide SVG icons.
Decision: Build the GUI on `gpui-kit 0.12.0` with `gpui_kit::assets::AllAssets`.
Consequences: Fast native macOS GPU-accelerated UI with no custom widget reimplementation for text editing, dialogs, or toasts.

## ADR-003: Config persistence in `config.json` with one-time Flutter plist migration
Status: accepted (2026-12-01)
Context: The original Flutter app stores `flutter.mount_points` and `flutter.theme_mode` in macOS `SharedPreferences` (`~/Library/Preferences/com.example.nfsMounter.plist` or container plist).
Decision: Persist Pure Rust app configuration in `~/Library/Application Support/nfs-station/config.json`. On first run when `config.json` does not exist, attempt a read-only one-time migration using `/usr/bin/plutil -convert json -o -` from the Flutter plist paths.
Consequences: Existing users keep their saved mount points and theme without mutating the original Flutter preferences.

## ADR-004: 100% YAML and JSON export/import format compatibility
Status: accepted (2026-12-01)
Context: Users may have exported single mount point `.json` files (camelCase fields: `id`, `name`, `serverAddress`, `serverPath`, `localPath`, `nfsVersion`) or bulk `.yaml` files (`mount_points:` with `name`, `server_address`, `server_path`, `local_path`, `nfs_version`).
Decision: Preserve exact field names, defaults (`nfsVersion = 4`), and structure for both JSON and YAML formats.
Consequences: Seamless bidirectional interchange with `../nfs_station`.

## ADR-005: `sudo -n` first with `osascript` fallback for privileged mount/unmount
Status: accepted (2026-12-01)
Context: macOS NFS mounts require administrator privileges and specific options (`nfsvers={3|4},resvport,rw,nfc`). Prompting for a password on every mount/unmount is tedious when the user opts into a scoped `sudoers.d` rule.
Decision: Try non-interactive `/usr/bin/sudo -n /sbin/mount -t nfs ...` (or `/sbin/umount -f ...`) first; only fall back to `osascript -e 'do shell script "..." with administrator privileges'` when `sudo -n` fails due to missing authorization (`should_fallback_to_osascript`), while surfacing real `mount`/`umount` failures directly. Expose the optional one-time `sudoers.d` command in Settings without modifying system `/etc/sudoers*` automatically.
Consequences: Zero password prompts when the user configures `sudoers.d/nfs-station`, and zero setup required for out-of-the-box `osascript` authentication.

## ADR-006: macOS `.app` bundle packaging
Status: accepted (2026-12-01)
Context: The original repo provides `make_release.sh` to build and package `NFS Station.app`.
Decision: Provide `make_release.sh` using `cargo build --release`, `sips` + `iconutil` with `assets/icon.png`, and `Contents/Info.plist` to produce `release/NFS Station.app` and `release/nfs-station-<version>.zip` (without auto-publishing to GitHub).
Consequences: Standalone Pure Rust macOS app bundle ready for local launch or distribution.
