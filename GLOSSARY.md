# Glossary: `../nfs_station` (Dart/Flutter) -> `nfs-station` (Pure Rust + GPUI)

| Original (Dart / Flutter) | Rust Module / Type | Notes |
| :--- | :--- | :--- |
| `MountPoint` (`lib/data/models/mount_point.dart`) | `model::MountPoint` (`src/model.rs`) | CamelCase JSON + snake_case YAML (`mount_points:`) |
| `MountPointDialog._validate` | `model::validate_mount_point` | Trims `name` and `local_path`, checks empty, duplicate name/path, version 3\|4 |
| `HomeViewModel.reorderMountPoints` | `model::reorder_mount_points` | Reorders `Vec<MountPoint>` |
| `NfsService` (`lib/data/services/nfs_service.dart`) | `nfs::NfsService` & pure helpers (`src/nfs.rs`) | `resolve_path`, `is_mounted_in_output`, `build_mount_command`, `mount`, `unmount`, `open_in_finder` |
| `LocalStorageService` + `MountPointRepository` + `SettingsRepository` | `storage::ConfigStore`, `storage::AppConfig` (`src/storage.rs`) | JSON config at Application Support + one-time `plutil` migration |
| `ThemeMode` / `ThemeViewModel` | `storage::AppThemeMode` (`src/storage.rs`) | `System`, `Light`, `Dark` synced to `gpui_component::Theme` |
| `AppLocalizations` (`lib/l10n/*.arb`) | `i18n::Locale`, `i18n::Strings` (`src/i18n.rs`) | `en`, `ko`, `pl` with system locale detection |
| `HomeScreen` (`home_screen.dart`) | `ui::app_view::NfsStationView` (`src/ui/app_view.rs`) | Main window, header, drag-and-drop card list, notifications |
| `MountPointListItem` (`mount_point_list_item.dart`) | Rendered in `ui::app_view` | Expandable card, status badge, Finder, Mount/Unmount, Edit/Delete |
| `MountPointDialog` (`mount_point_dialog.dart`) | `ui::mount_dialog` (`src/ui/mount_dialog.rs`) | Modal dialog with `InputState` fields, NFSv3/4 toggle, single JSON import/export |
| `HomeScreen._showSettingsDialog` | `ui::settings_dialog` (`src/ui/settings_dialog.rs`) | Theme, Language, bulk YAML export/import |
| `make_release.sh` | `make_release.sh` | Builds release binary, `.icns`, `NFS Station.app`, `.zip` |
