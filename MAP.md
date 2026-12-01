# Port Map: `nfs-station`

- **Goal**: Pure Rust + GPUI macOS desktop port of `../nfs_station`
- **Governance**: [DECISIONS.md](DECISIONS.md), [GLOSSARY.md](GLOSSARY.md), [spec/SPEC.md](spec/SPEC.md)

| Unit | State | Description |
| :--- | :--- | :--- |
| `model` (`src/model.rs`) | done | `MountPoint`, JSON/YAML serde, validation, reorder (`cargo test` + `yaml_roundtrip`/`validation` spec cases pass) |
| `nfs` (`src/nfs.rs`) | done | Path resolution, `mount`/`umount` command & AppleScript builders, status check, Finder (`cargo test` + `resolve_path`/`mount_commands`/`mount_status` spec cases pass) |
| `storage` (`src/storage.rs`) | done | `AppConfig`, `AppThemeMode`, atomic JSON store, Flutter plist migration (`cargo test` + `plist_migration` spec case pass) |
| `i18n` (`src/i18n.rs`) | done | `Locale` (`en`, `ko`, `pl`), system detection, all UI strings (`cargo test` + `l10n` spec case pass) |
| `cli` (`src/cli.rs`, `spec/cases/`) | done | `clap` subcommands + 7 `rust-anything spec check` cases passing |
| `ui` (`src/ui/`) | done | GPUI + `gpui-kit 0.12.0` GUI (`app_view`, `mount_dialog`, `settings_dialog`) |
| `packaging` (`make_release.sh`) | done | macOS `.app` bundle + `.icns` + `.zip` script |
