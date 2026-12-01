# AGENTS.md - NFS Station (Pure Rust + GPUI)

AI-native context for building, maintaining, and extending **NFS Station** (`nfs-station`), a Pure Rust + GPUI macOS desktop application ported from `../nfs_station`.

## 1. Quick Context
| Attribute | Value |
| :--- | :--- |
| **Goal** | Pure Rust macOS GUI (with auxiliary CLI) for managing NFS mounts. |
| **Stack** | Rust (Edition 2024, `#![forbid(unsafe_code)]`), `gpui-kit 0.12.0` (`gpui-component`), `clap`, `serde_json`, `serde-saphyr`. |
| **Config** | `~/Library/Application Support/nfs-station/config.json` (+ one-time read-only migration from `com.example.nfsMounter.plist`). |
| **L10n** | `en`, `ko`, `pl` in `src/i18n.rs`. |
| **Spec** | `rust-anything` spec-first governance (`spec/SPEC.md`, `spec/cases/*.toml`, `DECISIONS.md`, `GLOSSARY.md`, `MAP.md`). |

## 2. Architecture & Boundaries
- **`src/model.rs`**: `MountPoint`, single JSON & bulk YAML (`mount_points:`) serialization, `validate_mount_point`, `reorder_mount_points`, `ModelError`, `ValidationError`.
- **`src/nfs.rs`**: `NfsService` and pure helpers (`resolve_path`, `is_mounted_in_output`, `build_mount_command`, `build_unmount_command`, `build_applescript`, `build_sudo_mount_args`, `build_sudo_unmount_args`, `should_fallback_to_osascript`). Executes `mount`, `sudo -n`, `osascript`, and `open` without blocking the UI thread.
- **`src/storage.rs`**: `AppConfig`, `AppThemeMode` (`System`, `Light`, `Dark`), `ConfigStore` (atomic JSON persistence + `parse_flutter_plist_json` migration).
- **`src/i18n.rs`**: `Locale` (`En`, `Ko`, `Pl`), `Locale::detect_system`, `Strings` / `tr(locale)`.
- **`src/cli.rs` & `src/main.rs`**: Launches `ui::run()` when invoked with no subcommand; otherwise dispatches deterministic CLI subcommands used by `rust-anything spec check`.
- **`src/ui/`**:
  - `mod.rs`: App boot (`AllAssets`), `Quit` action (`Cmd+Q`), `apply_theme_mode`, window setup.
  - `app_view.rs`: `NfsStationView` (header, drag-and-drop card list, expand/collapse, Finder, async mount/unmount with notifications).
  - `mount_dialog.rs`: Add/Edit modal (`MountFormState` with `InputState` entities, NFSv3/v4 toggle, single JSON export/import).
  - `settings_dialog.rs`: Settings modal (Theme radio group, Language radio group, bulk YAML export/import with `AlertDialog` confirmation).

## 3. Procedural Workflows

### 3.1. Adding a New UI String
1. Add the method to `Strings` in `src/i18n.rs` with `Locale::En`, `Locale::Ko`, and `Locale::Pl` arms.
2. If exposed to CLI spec checks, add it to `Strings::by_key` in `src/i18n.rs` and cover it in `spec/cases/l10n.toml`.

### 3.2. Modifying NFS Logic
1. Keep pure command/path/output logic in pure functions (`resolve_path`, `is_mounted_in_output`, `build_*`) in `src/nfs.rs` with unit tests.
2. Execute `NfsService::mount`, `unmount`, and `is_mounted` via `cx.background_executor().spawn(...)` in `src/ui/app_view.rs` so the GPUI main thread never blocks.

### 3.3. Adding or Updating `rust-anything` Spec Cases
1. Keep `spec/SPEC.md` up to date with zero open questions.
2. Add or update `.toml` cases in `spec/cases/`.
3. Verify with `rust-anything spec check .` (users approve edited cases via `rust-anything spec approve .`).

### 3.4. Packaging macOS `.app` Bundle
```sh
./make_release.sh v0.5.0
```
Produces `release/NFS Station.app` (with `AppIcon.icns` from `assets/icon.png`) and `release/nfs-station-v0.5.0.zip`.

## 4. Patterns & Snippets

### NFS Mount Command Pattern
```rust
// -o resvport: required on macOS for privileged port
// -o rw: read/write
// -o nfc: Unicode normalization for macOS/Linux interop
let cmd = format!(
    "mount -t nfs -o nfsvers={},resvport,rw,nfc \"{}:{}\" \"{}\"",
    mp.nfs_version, mp.server_address, mp.server_path, resolved_local_path
);
let script = build_applescript(&cmd);
```

### GPUI Dialog & Entity Borrow Rule
Inside `cx.listener(|this, _, window, cx| { ... })`, `this` (`NfsStationView`) is **already mutably borrowed** by GPUI.
- **DO** extract values (`let s = this.strings(); let points = this.config.mount_points.clone();`) and pass them by value into dialog helpers (`open_settings_dialog`, `open_mount_point_dialog`).
- **DON'T** call `entity.read(cx)` or `entity.update(cx, ...)` synchronously on the same entity from inside `cx.listener`; doing so causes a `RefCell` borrow panic and `SIGABRT` across the macOS event FFI boundary.
- **DO** create `Entity<InputState>` and form state entities *before* calling `window.open_dialog(...)`, never inside the dialog render closure.

## 5. Verification Checklist
Run after any code change:
```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
rust-anything spec check .
```

## 6. Guards & Constraints
| DON'T | DO |
| :--- | :--- |
| Use `unsafe`, `todo!()`, or `unimplemented!()`. | Keep `#![forbid(unsafe_code)]` and return typed `Result` errors. |
| Use `.unwrap()` / `.expect()` in production paths. | Propagate errors with `?` (`thiserror` / `anyhow`) or handle explicitly. |
| Call `view.read(cx)` synchronously inside `cx.listener`. | Pass needed state (`Strings`, clones) into modal builders by value. |
| Block GPUI main thread with `std::process::Command`. | Offload `NfsService` shell commands to `cx.background_executor()`. |
| Hardcode UI strings in views/dialogs. | Add localized strings to `Strings` in `src/i18n.rs`. |
