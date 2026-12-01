use serde::{Deserialize, Serialize};

/// Supported UI locales matching `../nfs_station/lib/l10n/app_{en,ko,pl}.arb`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Locale {
    En,
    Ko,
    Pl,
}

impl Locale {
    /// Detect the user's preferred locale from the OS, defaulting to English.
    pub fn detect_system() -> Self {
        sys_locale::get_locale()
            .map(|tag| Self::from_tag(&tag))
            .unwrap_or(Self::En)
    }

    /// Map a BCP-47 / POSIX locale tag (e.g. `ko-KR`, `pl_PL`) to a supported [`Locale`].
    pub fn from_tag(tag: &str) -> Self {
        let lower = tag.to_ascii_lowercase();
        if lower.starts_with("ko") {
            Self::Ko
        } else if lower.starts_with("pl") {
            Self::Pl
        } else {
            Self::En
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Ko => "ko",
            Self::Pl => "pl",
        }
    }
}

/// Localized static strings for a given [`Locale`].
#[derive(Debug, Clone, Copy)]
pub struct Strings {
    pub locale: Locale,
}

pub const fn tr(locale: Locale) -> Strings {
    Strings { locale }
}

impl Strings {
    pub const fn app_title(self) -> &'static str {
        "NFS Station"
    }

    pub const fn add_mount_point(self) -> &'static str {
        match self.locale {
            Locale::En => "Add Mount Point",
            Locale::Ko => "마운트 포인트 추가",
            Locale::Pl => "Dodaj punkt montowania",
        }
    }

    pub const fn edit_mount_point(self) -> &'static str {
        match self.locale {
            Locale::En => "Edit Mount Point",
            Locale::Ko => "마운트 포인트 수정",
            Locale::Pl => "Edytuj punkt montowania",
        }
    }

    pub const fn delete_mount_point(self) -> &'static str {
        match self.locale {
            Locale::En => "Delete Mount Point",
            Locale::Ko => "마운트 포인트 삭제",
            Locale::Pl => "Usuń punkt montowania",
        }
    }

    pub fn delete_confirmation(self, name: &str) -> String {
        match self.locale {
            Locale::En => format!("Are you sure you want to delete '{name}'?"),
            Locale::Ko => format!("'{name}'을(를) 정말 삭제하시겠습니까?"),
            Locale::Pl => format!("Czy na pewno usunąć '{name}'?"),
        }
    }

    pub const fn name(self) -> &'static str {
        match self.locale {
            Locale::En => "Name",
            Locale::Ko => "이름",
            Locale::Pl => "Nazwa",
        }
    }

    pub const fn server_address(self) -> &'static str {
        match self.locale {
            Locale::En => "Server Address",
            Locale::Ko => "서버 주소",
            Locale::Pl => "Adres serwera",
        }
    }

    pub const fn server_path(self) -> &'static str {
        match self.locale {
            Locale::En => "Server Directory",
            Locale::Ko => "서버 디렉터리",
            Locale::Pl => "Ścieżka serwera",
        }
    }

    pub const fn local_path(self) -> &'static str {
        match self.locale {
            Locale::En => "Mount Directory",
            Locale::Ko => "마운트 디렉터리",
            Locale::Pl => "Katalog montowania",
        }
    }

    pub const fn cancel(self) -> &'static str {
        match self.locale {
            Locale::En => "Cancel",
            Locale::Ko => "취소",
            Locale::Pl => "Anuluj",
        }
    }

    pub const fn confirm(self) -> &'static str {
        match self.locale {
            Locale::En => "Confirm",
            Locale::Ko => "확인",
            Locale::Pl => "Potwierdź",
        }
    }

    pub const fn delete(self) -> &'static str {
        match self.locale {
            Locale::En => "Delete",
            Locale::Ko => "삭제",
            Locale::Pl => "Usuń",
        }
    }

    pub const fn mount(self) -> &'static str {
        match self.locale {
            Locale::En => "Mount",
            Locale::Ko => "마운트",
            Locale::Pl => "Montuj",
        }
    }

    pub const fn unmount(self) -> &'static str {
        match self.locale {
            Locale::En => "Unmount",
            Locale::Ko => "언마운트",
            Locale::Pl => "Odmontuj",
        }
    }

    pub const fn mounting(self) -> &'static str {
        match self.locale {
            Locale::En => "Mounting...",
            Locale::Ko => "마운트 중...",
            Locale::Pl => "Montowanie...",
        }
    }

    pub const fn unmounting(self) -> &'static str {
        match self.locale {
            Locale::En => "Unmounting...",
            Locale::Ko => "언마운트 중...",
            Locale::Pl => "Odmontowywanie...",
        }
    }

    pub const fn mount_success(self) -> &'static str {
        match self.locale {
            Locale::En => "Mount Success",
            Locale::Ko => "마운트 성공",
            Locale::Pl => "Pomyślnie zamontowano",
        }
    }

    pub const fn unmount_success(self) -> &'static str {
        match self.locale {
            Locale::En => "Unmount Success",
            Locale::Ko => "언마운트 성공",
            Locale::Pl => "Pomyślnie odmontowano",
        }
    }

    pub fn error(self, message: &str) -> String {
        match self.locale {
            Locale::En => format!("Error: {message}"),
            Locale::Ko => format!("오류: {message}"),
            Locale::Pl => format!("Błąd: {message}"),
        }
    }

    pub const fn no_mount_points(self) -> &'static str {
        match self.locale {
            Locale::En => "No mount points registered.",
            Locale::Ko => "등록된 마운트 포인트가 없습니다.",
            Locale::Pl => "Brak zarejestrowanych punktów montowania.",
        }
    }

    pub const fn edit_settings(self) -> &'static str {
        match self.locale {
            Locale::En => "Edit settings",
            Locale::Ko => "설정 변경",
            Locale::Pl => "Edytuj ustawienia",
        }
    }

    pub const fn settings(self) -> &'static str {
        match self.locale {
            Locale::En => "Settings",
            Locale::Ko => "설정",
            Locale::Pl => "Ustawienia",
        }
    }

    pub const fn theme(self) -> &'static str {
        match self.locale {
            Locale::En => "Theme",
            Locale::Ko => "테마",
            Locale::Pl => "Motyw",
        }
    }

    pub const fn system(self) -> &'static str {
        match self.locale {
            Locale::En => "System",
            Locale::Ko => "시스템 설정",
            Locale::Pl => "Systemowy",
        }
    }

    pub const fn light(self) -> &'static str {
        match self.locale {
            Locale::En => "Light",
            Locale::Ko => "밝은 테마",
            Locale::Pl => "Jasny",
        }
    }

    pub const fn dark(self) -> &'static str {
        match self.locale {
            Locale::En => "Dark",
            Locale::Ko => "어두운 테마",
            Locale::Pl => "Ciemny",
        }
    }

    pub const fn language(self) -> &'static str {
        match self.locale {
            Locale::En => "Language",
            Locale::Ko => "언어",
            Locale::Pl => "Język",
        }
    }

    pub const fn import_config(self) -> &'static str {
        match self.locale {
            Locale::En => "Import Config",
            Locale::Ko => "설정 가져오기",
            Locale::Pl => "Importuj konfigurację",
        }
    }

    pub const fn export_config(self) -> &'static str {
        match self.locale {
            Locale::En => "Export Config",
            Locale::Ko => "설정 내보내기",
            Locale::Pl => "Eksportuj konfigurację",
        }
    }

    pub const fn duplicate_name_error(self) -> &'static str {
        match self.locale {
            Locale::En => "A configuration with this name already exists.",
            Locale::Ko => "이미 같은 이름의 설정이 존재합니다.",
            Locale::Pl => "Konfiguracja o tej nazwie już istnieje.",
        }
    }

    pub const fn duplicate_path_error(self) -> &'static str {
        match self.locale {
            Locale::En => "A configuration using this mount directory already exists.",
            Locale::Ko => "이미 같은 마운트 디렉터리를 사용하는 설정이 존재합니다.",
            Locale::Pl => "Konfiguracja z tym katalogiem montowania już istnieje.",
        }
    }

    pub const fn invalid_json_error(self) -> &'static str {
        match self.locale {
            Locale::En => "Invalid configuration file.",
            Locale::Ko => "잘못된 설정 파일입니다.",
            Locale::Pl => "Nieprawidłowy plik konfiguracji.",
        }
    }

    pub const fn validation_error(self) -> &'static str {
        match self.locale {
            Locale::En => "Validation Error",
            Locale::Ko => "입력 오류",
            Locale::Pl => "Błąd walidacji",
        }
    }

    pub const fn nfs_version(self) -> &'static str {
        match self.locale {
            Locale::En => "NFS Version",
            Locale::Ko => "NFS 버전",
            Locale::Pl => "Wersja NFS",
        }
    }

    pub const fn open_in_finder(self) -> &'static str {
        match self.locale {
            Locale::En => "Open in Finder",
            Locale::Ko => "Finder에서 열기",
            Locale::Pl => "Otwórz w Finderze",
        }
    }

    pub const fn config_data(self) -> &'static str {
        match self.locale {
            Locale::En => "Configuration Data",
            Locale::Ko => "설정 데이터",
            Locale::Pl => "Dane konfiguracji",
        }
    }

    pub const fn export_success(self) -> &'static str {
        match self.locale {
            Locale::En => "Configuration exported successfully.",
            Locale::Ko => "설정을 내보냈습니다.",
            Locale::Pl => "Konfiguracja wyeksportowana pomyślnie.",
        }
    }

    pub const fn import_success(self) -> &'static str {
        match self.locale {
            Locale::En => "Configuration imported successfully.",
            Locale::Ko => "설정을 가져왔습니다.",
            Locale::Pl => "Konfiguracja zaimportowana pomyślnie.",
        }
    }

    pub fn import_confirmation(self, count: usize) -> String {
        match self.locale {
            Locale::En => format!(
                "This will replace all current mount points with {count} imported entries. Continue?"
            ),
            Locale::Ko => format!(
                "현재 모든 마운트 포인트가 가져온 {count}개의 항목으로 대체됩니다. 계속하시겠습니까?"
            ),
            Locale::Pl => format!(
                "Spowoduje to zastąpienie wszystkich bieżących punktów montowania {count} zaimportowanymi wpisami. Kontynuować?"
            ),
        }
    }

    pub const fn invalid_yaml_error(self) -> &'static str {
        match self.locale {
            Locale::En => "Invalid YAML configuration file.",
            Locale::Ko => "잘못된 YAML 설정 파일입니다.",
            Locale::Pl => "Nieprawidłowy plik konfiguracji YAML.",
        }
    }

    pub const fn refresh_status(self) -> &'static str {
        match self.locale {
            Locale::En => "Refresh Status",
            Locale::Ko => "상태 새로고침",
            Locale::Pl => "Odśwież status",
        }
    }

    pub const fn passwordless_mount(self) -> &'static str {
        match self.locale {
            Locale::En => "Passwordless Mount (Optional)",
            Locale::Ko => "비밀번호 없이 마운트 (선택)",
            Locale::Pl => "Montowanie bez hasła (opcjonalnie)",
        }
    }

    pub const fn passwordless_mount_hint(self) -> &'static str {
        match self.locale {
            Locale::En => {
                "Run once in Terminal to skip password prompts via sudo -n (falls back to prompt if unset):"
            }
            Locale::Ko => {
                "터미널에서 아래 명령을 1회 실행하면 이후 비밀번호 입력 없이 마운트/언마운트됩니다:"
            }
            Locale::Pl => {
                "Uruchom raz w Terminalu, aby montować przez sudo -n bez pytania o hasło:"
            }
        }
    }

    pub const fn copy_command(self) -> &'static str {
        match self.locale {
            Locale::En => "Copy command",
            Locale::Ko => "명령어 복사",
            Locale::Pl => "Kopiuj polecenie",
        }
    }

    pub const fn copied_to_clipboard(self) -> &'static str {
        match self.locale {
            Locale::En => "Copied command to clipboard.",
            Locale::Ko => "명령어를 클립보드에 복사했습니다.",
            Locale::Pl => "Skopiowano polecenie do schowka.",
        }
    }

    pub const fn search_placeholder(self) -> &'static str {
        match self.locale {
            Locale::En => "Filter mounts...",
            Locale::Ko => "마운트 검색...",
            Locale::Pl => "Filtruj punkty...",
        }
    }

    pub const fn mounted_status(self) -> &'static str {
        match self.locale {
            Locale::En => "Mounted",
            Locale::Ko => "연결됨",
            Locale::Pl => "Zamontowano",
        }
    }

    pub const fn disconnected_status(self) -> &'static str {
        match self.locale {
            Locale::En => "Disconnected",
            Locale::Ko => "연결 안 됨",
            Locale::Pl => "Rozłączono",
        }
    }

    pub fn active_summary(self, active: usize, total: usize) -> String {
        match self.locale {
            Locale::En => format!("{active} / {total} active"),
            Locale::Ko => format!("{active} / {total} 연결됨"),
            Locale::Pl => format!("{active} / {total} aktywnych"),
        }
    }

    pub fn sidebar_footer_summary(self, total: usize, active: usize) -> String {
        match self.locale {
            Locale::En => format!("{total} configured · {active} mounted"),
            Locale::Ko => format!("{total}개 등록 · {active}개 마운트됨"),
            Locale::Pl => format!("{total} skonfigurowano · {active} zamontowano"),
        }
    }

    pub const fn storage_capacity(self) -> &'static str {
        match self.locale {
            Locale::En => "Storage Capacity",
            Locale::Ko => "스토리지 용량",
            Locale::Pl => "Pojemność",
        }
    }

    pub fn storage_usage_summary(
        self,
        used: &str,
        free: &str,
        total: &str,
        percent: u32,
    ) -> String {
        match self.locale {
            Locale::En => format!("{used} used · {free} free · {total} total ({percent}%)"),
            Locale::Ko => format!("{used} 사용 · {free} 여유 · 전체 {total} ({percent}%)"),
            Locale::Pl => format!("{used} użyto · {free} wolne · łącznie {total} ({percent}%)"),
        }
    }

    pub const fn connection_details(self) -> &'static str {
        match self.locale {
            Locale::En => "Connection Details",
            Locale::Ko => "연결 상세 정보",
            Locale::Pl => "Szczegóły połączenia",
        }
    }

    pub const fn resolved_local_path(self) -> &'static str {
        match self.locale {
            Locale::En => "Resolved Path",
            Locale::Ko => "실제 경로",
            Locale::Pl => "Rozwiązana ścieżka",
        }
    }

    pub const fn mount_options(self) -> &'static str {
        match self.locale {
            Locale::En => "Mount Flags",
            Locale::Ko => "마운트 옵션",
            Locale::Pl => "Opcje montowania",
        }
    }

    pub const fn mount_command(self) -> &'static str {
        match self.locale {
            Locale::En => "Mount Command",
            Locale::Ko => "마운트 명령어",
            Locale::Pl => "Polecenie montowania",
        }
    }

    pub const fn no_search_results(self) -> &'static str {
        match self.locale {
            Locale::En => "No matching mount points.",
            Locale::Ko => "검색 결과와 일치하는 마운트 포인트가 없습니다.",
            Locale::Pl => "Brak pasujących punktów montowania.",
        }
    }

    pub const fn select_mount_point(self) -> &'static str {
        match self.locale {
            Locale::En => "Select a mount point from the sidebar to inspect or manage it.",
            Locale::Ko => "사이드바에서 마운트 포인트를 선택해 상태를 확인하거나 관리하세요.",
            Locale::Pl => "Wybierz punkt montowania z panelu bocznego.",
        }
    }

    pub const fn empty_hint(self) -> &'static str {
        match self.locale {
            Locale::En => "Add an NFS server share or import an existing YAML configuration.",
            Locale::Ko => "새 NFS 서버 공유 경로를 추가하거나 YAML 설정을 가져오세요.",
            Locale::Pl => "Dodaj udział NFS lub zaimportuj istniejącą konfigurację YAML.",
        }
    }

    /// Look up a static string by key name (used by CLI `l10n` subcommand).
    pub fn by_key(self, key: &str) -> Option<&'static str> {
        match key {
            "appTitle" => Some(self.app_title()),
            "addMountPoint" => Some(self.add_mount_point()),
            "editMountPoint" => Some(self.edit_mount_point()),
            "deleteMountPoint" => Some(self.delete_mount_point()),
            "name" => Some(self.name()),
            "serverAddress" => Some(self.server_address()),
            "serverPath" => Some(self.server_path()),
            "localPath" => Some(self.local_path()),
            "cancel" => Some(self.cancel()),
            "confirm" => Some(self.confirm()),
            "delete" => Some(self.delete()),
            "mount" => Some(self.mount()),
            "unmount" => Some(self.unmount()),
            "mounting" => Some(self.mounting()),
            "unmounting" => Some(self.unmounting()),
            "mountSuccess" => Some(self.mount_success()),
            "unmountSuccess" => Some(self.unmount_success()),
            "noMountPoints" => Some(self.no_mount_points()),
            "editSettings" => Some(self.edit_settings()),
            "settings" => Some(self.settings()),
            "theme" => Some(self.theme()),
            "system" => Some(self.system()),
            "light" => Some(self.light()),
            "dark" => Some(self.dark()),
            "language" => Some(self.language()),
            "importConfig" => Some(self.import_config()),
            "exportConfig" => Some(self.export_config()),
            "duplicateNameError" => Some(self.duplicate_name_error()),
            "duplicatePathError" => Some(self.duplicate_path_error()),
            "invalidJsonError" => Some(self.invalid_json_error()),
            "validationError" => Some(self.validation_error()),
            "nfsVersion" => Some(self.nfs_version()),
            "openInFinder" => Some(self.open_in_finder()),
            "configData" => Some(self.config_data()),
            "exportSuccess" => Some(self.export_success()),
            "importSuccess" => Some(self.import_success()),
            "invalidYamlError" => Some(self.invalid_yaml_error()),
            "refreshStatus" => Some(self.refresh_status()),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_tag_detection() {
        assert_eq!(Locale::from_tag("ko-KR"), Locale::Ko);
        assert_eq!(Locale::from_tag("ko_KR.UTF-8"), Locale::Ko);
        assert_eq!(Locale::from_tag("pl-PL"), Locale::Pl);
        assert_eq!(Locale::from_tag("en-US"), Locale::En);
        assert_eq!(Locale::from_tag("ja-JP"), Locale::En);
    }

    #[test]
    fn key_lookup_matches_flutter_arb() {
        assert_eq!(tr(Locale::En).by_key("mount"), Some("Mount"));
        assert_eq!(tr(Locale::Ko).by_key("mount"), Some("마운트"));
        assert_eq!(tr(Locale::Pl).by_key("mount"), Some("Montuj"));
        assert_eq!(tr(Locale::En).by_key("unknownKey"), None);
    }
}
