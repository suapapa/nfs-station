<p align="center">
  <img src="assets/icon.png" width="128" alt="NFS Station Icon" />
</p>

<h1 align="center">NFS Station</h1>

<p align="center">
  macOS에서 NFS(Network File System) 공유 디렉터리를 빠르고 편리하게 마운트하고 관리할 수 있는 Pure Rust + GPUI 데스크톱 애플리케이션입니다.
</p>

---

## 주요 기능

- **모던 GPUI 데스크톱 인터페이스**: 통합 macOS 타이틀바, 크기 조절 가능한 2단 마스터-디테일 레이아웃, 실시간 검색 필터를 제공합니다.
- **원클릭 마운트 / 언마운트**: 사이드바 스위치 또는 상세 패널 버튼으로 NFS 공유 경로를 즉시 연결·해제하고, 로컬 마운트 디렉터리가 없으면 자동으로 생성합니다.
- **실시간 상태 및 용량 확인**: 마운트 상태, 커널 마운트 옵션(`nfsvers`, `resvport`, `rw`, `nfc`), 사용/여유 스토리지 용량(`df`)을 비동기로 확인합니다.
- **직관적인 순서 변경**: 목록 왼쪽 드래그 핸들을 끌어 두 항목 사이의 삽입 구분선 위치에 놓아 마운트 포인트 순서를 손쉽게 정리할 수 있습니다.
- **Finder 바로 열기 & 명령어 복사**: 마운트된 디렉터리를 Finder에서 바로 열거나, 동일한 `mount -t nfs` 명령어를 클립보드로 복사할 수 있습니다.
- **NFSv3 / NFSv4 선택**: 마운트 포인트별로 NFS 프로토콜 버전(v3 또는 v4)을 지정할 수 있습니다.
- **가져오기 / 내보내기**:
  - 개별 마운트 포인트: JSON 파일 내보내기 / 가져오기
  - 전체 마운트 목록: YAML 파일 일괄 내보내기 / 가져오기 (기존 Flutter 버전과 100% 호환)
- **Brick & Cloud 테마 & 다국어**: 앱 아이콘에서 영감을 받은 **Brick & Cloud** 라이트/다크/시스템 테마와 한국어(KO), 영어(EN), 폴란드어(PL)를 지원합니다.

---

## 단축키

| 단축키 | 동작 |
| :--- | :--- |
| `⌘ N` | 새 마운트 포인트 추가 |
| `⌘ F` | 마운트 목록 검색 포커스 |
| `⌘ R` | 전체 마운트 상태 및 용량 새로고침 |
| `⌘ ,` | 설정 열기 (테마 · 언어 · YAML · 비밀번호 없이 마운트) |
| `↑` / `↓` | 사이드바 마운트 포인트 선택 이동 |
| `⌘ M` | 선택한 마운트 포인트 마운트 / 언마운트 |
| `⌘ O` | 선택한 마운트 디렉터리를 Finder에서 열기 |
| `⌘ E` | 선택한 마운트 포인트 수정 |
| `⌘ Q` | 앱 종료 |

---

## 시작하기

### 1. Homebrew로 설치
```sh
brew tap suapapa/tools
brew install --cask nfs-station
```

### 2. macOS 앱(`.app`)으로 실행
빌드된 `release/NFS Station.app`을 응용 프로그램 폴더로 옮기거나 바로 실행할 수 있습니다.

```sh
open "release/NFS Station.app"
```

### 3. 소스에서 직접 실행 및 패키징
Rust 툴체인(`cargo`)이 설치되어 있다면 아래 명령으로 실행하거나 서명·공증된 `.app` / `.dmg` 패키지를 생성할 수 있습니다.

```sh
# 개발 모드 실행
cargo run

# 서명된 .app 및 .dmg 생성
make package

# 서명 + 공증(notarize) + 스테이플링 + .zip 생성 (~/Documents/apple-cert 활용)
make release

# 또는 기존 .app + .zip 스크립트 사용
./make_release.sh v0.5.0
```

---

## 비밀번호 없이 마운트하기 (선택 사항)

macOS에서 `mount -t nfs -o ... resvport ...` 및 `umount -f`는 관리자 권한이 필요합니다. 기본 상태에서는 마운트/언마운트 시 macOS 관리자 인증(Touch ID 또는 비밀번호) 창이 표시됩니다.

매번 인증 창을 띄우지 않으려면, 앱 **설정(`⌘,`) → 비밀번호 없이 마운트 (선택)** 에서 명령어를 복사해 터미널에서 1회 실행할 수 있습니다.

```sh
printf '%s ALL=(ALL) NOPASSWD: /sbin/mount -t nfs *, /sbin/umount -f *\n' "$USER" | sudo tee /etc/sudoers.d/nfs-station >/dev/null && sudo chmod 0440 /etc/sudoers.d/nfs-station && sudo visudo -c
```

- 설정 후 앱은 `sudo -n`으로 비밀번호 없이 먼저 마운트/언마운트를 시도하고, 설정이 없는 환경에서는 자동으로 macOS 인증 프롬프트로 폴백합니다.
- 원래대로 되돌리려면 아래 명령으로 설정 파일을 삭제하면 됩니다:
  ```sh
  sudo rm /etc/sudoers.d/nfs-station
  ```

---

## 설정 저장 위치 및 기존 앱 데이터 이전

- 설정 파일은 `~/Library/Application Support/nfs-station/config.json`에 저장됩니다.
- 최초 실행 시 해당 파일이 없고 기존 Flutter 버전(`com.example.nfsMounter.plist`)의 설정이 존재하면, 등록된 마운트 포인트와 테마 설정을 자동으로 읽어와 1회 이전합니다(기존 설정 파일은 수정하지 않습니다).

---

## 요구 사항

- **macOS 13.0** 이상
- 접근 가능한 NFS 서버
- 소스 빌드 시 Rust 툴체인 (`Edition 2024`)

---

## 라이선스

이 프로젝트는 [MIT License](LICENSE) 하에 배포됩니다.
