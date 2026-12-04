# PortaDesk v0.1

포터블 앱(exe / AppImage / 실행 파일)을 진짜 데스크톱 앱처럼 만들어주는 메이커.
사용자가 앱 이름, 실행 파일 경로, 아이콘을 입력하면 **시작 메뉴·앱 메뉴 등록 + 바탕화면 바로가기**를 만들어준다.

- 기술: **Tauri v2** (Rust 백엔드 + 순수 HTML/CSS/JS 프론트, 빌드 도구 없음)
- 대상: **Windows + Linux**
- 버전: 0.1.0 · identifier: `com.yeongdolee.portadesk`

> 원래 이름 후보는 DeskApp Maker였다. PortaDesk / DeskForge / CrossDesk 중에서
> PortaDesk로 최종 결정 (2026-12-04, 영도).

## 구조

```
portadesk/
├── src/                          # 프론트 (빌드 도구 없음, 있는 그대로 배포)
│   ├── index.html                # 등록 폼 + 등록된 앱 목록
│   ├── styles.css
│   └── main.js                   # window.__TAURI__.core.invoke 로 Rust 호출
├── src-tauri/
│   ├── Cargo.toml                # tauri 2, tauri-plugin-dialog, serde
│   ├── tauri.conf.json           # productName/identifier/bundle 설정
│   ├── build.rs
│   ├── icons/                    # icon.png, 32x32, 128x128, icon.ico (플레이스홀더)
│   └── src/
│       ├── main.rs               # 진입점 → lib::run()
│       ├── lib.rs                # Tauri 커맨드: pick_*, register/list/unregister
│       ├── registry.rs           # 등록 목록 JSON 저장 (app_data_dir/portadesk/)
│       ├── platform_linux.rs     # .desktop 생성/삭제 — 실동작
│       └── platform_windows.rs   # .lnk 생성 (PowerShell + WScript.Shell)
└── tools/
    └── make_icons.py             # 아이콘 재생성 스크립트 (PIL)
```

## PortaDesk가 하는 일 (v0.1)

1. 폼 입력: 앱 이름, 실행 파일 경로(파일 선택 다이얼로그), 아이콘(선택),
   옵션 체크박스 — 바탕화면 바로가기 / 시작 메뉴·앱 메뉴 등록
2. 등록:
   - **Linux**: `~/.local/share/applications/<slug>.desktop` 생성 (앱 메뉴·검색에 나옴),
     `~/Desktop/<slug>.desktop` 생성 (+x, `gio set metadata::trusted true` 시도).
     아이콘은 앱 데이터 디렉토리로 복사해서 원본이 옮겨져도 유지됨.
   - **Windows**: `%APPDATA%\Microsoft\Windows\Start Menu\Programs\<이름>.lnk`,
     `%USERPROFILE%\Desktop\<이름>.lnk` 를 PowerShell + `WScript.Shell`로 생성.
3. 등록된 앱 목록을 보여주고, **등록 해제**(메뉴 항목 + 바로가기 삭제)도 된다.
4. 등록 목록은 로컬 JSON(`<app_data_dir>/portadesk/registered.json`)에 저장.
   서버 없음, 계정 없음.

## 빌드

### 공통 준비

```sh
# Rust (rustup stable)
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
# 또는 이미 설치돼 있으면 PATH만: export PATH="$HOME/.cargo/bin:$PATH"

# Tauri CLI (npm 경유, 이 프로젝트는 프론트 빌드가 없어 CLI만 쓴다)
npm install

# 아이콘은 바이너리라 저장소에 안 들어간다. 새로 클론했으면 빌드 전에 생성:
pip install pillow
python3 tools/make_icons.py
```

### Linux (Ubuntu 24.04 기준)

```sh
sudo apt update
sudo apt install -y libwebkit2gtk-4.1-dev build-essential curl wget file \
  libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev libgtk-3-dev patchelf

# 이 VM처럼 umask가 0007이면 AppImage 단계에서 권한 에러가 나므로 umask 0022로 빌드
umask 0022 && npm run build        # = cargo tauri build
# 산출물: src-tauri/target/release/bundle/
#   appimage/PortaDesk_0.1.0_amd64.AppImage
#   deb/PortaDesk_0.1.0_amd64.deb
#   rpm/PortaDesk-0.1.0-1.x86_64.rpm
#   pacman/PortaDesk_0.1.0_x86_64.tar.gz
```

개발 모드: `npm run dev` (cargo tauri dev)

테스트: `cargo test` (src-tauri에서 실행, 4개 테스트 — E2E 포함)

### Windows

```sh
# Rust stable + WebView2 (Windows 10/11에는 기본 포함)
# NSIS 설치본을 만들려면 NSIS가 필요 (Tauri가 자동으로 안내함)
npm install
npm run build
# 산출물: src-tauri/target/release/bundle/
#   nsis/PortaDesk_0.1.0_x64-setup.exe   ← 시작 메뉴 등록 + 바탕화면 바로가기 옵션
#   msi/PortaDesk_0.1.0_x64_en-US.msi
```

> Windows 실동작 테스트는 Linux VM에서 못 한다. `platform_windows.rs` 주석 참고.
> Windows 머신에서 빌드 후: NSIS 설치본 설치 → exe 등록 → 시작 메뉴 검색·바탕화면 .lnk 확인.

## 배포 형태 (포터블 vs 설치본)

| OS | 포터블 | 설치본 (등록·검색·바로가기) |
|---|---|---|
| Windows | `portadesk.exe` 하나짜리 zip — 아무 데서나 실행, 등록 안 됨 | **NSIS setup.exe** — 시작 메뉴 등록 + 바탕화면 바로가기 체크박스. MSI도 함께 나옴 |
| Linux | **AppImage** 하나 — 실행 권한만 주면 어디서든 실행, 등록 안 됨 | **.deb** (또는 .rpm) — 설치하면 `.desktop`이 자동 등록돼 앱 메뉴·검색에 나옴 |

핵심: **포터블 파일만으로는 검색에 안 나온다.** 등록은 설치본(.deb / NSIS)이
만드는 `.desktop` / 시작 메뉴 항목이 해준다. PortaDesk 본인도 이 규칙을 그대로 따른다.

## 검증 상태 (v0.1, 2026-12-04, Ubuntu 24.04 VM에서 확인)

- `cargo check` — ✅ 통과 (경고 0개)
- `cargo test` — ✅ **4/4 통과**: `slugify_basics`, `desktop_entry_has_required_keys`,
  `desktop_entry_without_icon_uses_fallback`, `register_unregister_end_to_end`
  (가짜 HOME에서 실제 등록 → `.desktop` 2개 생성 확인 → 등록 해제 → 파일 삭제 확인)
- `npm run build` (`cargo tauri build`) — ✅ **exit 0**. 산출물:
  - `bundle/appimage/PortaDesk_0.1.0_amd64.AppImage` (81MB)
  - `bundle/deb/PortaDesk_0.1.0_amd64.deb` (2.7MB)
  - `bundle/rpm/PortaDesk-0.1.0-1.x86_64.rpm` (2.7MB)
  - `bundle/pacman/PortaDesk_0.1.0_x86_64.tar.gz` (보너스, `targets: "all"`이라 같이 나옴)
- `.deb` 설치 — ✅ `apt install ./PortaDesk_0.1.0_amd64.deb` 성공.
  `/usr/share/applications/PortaDesk.desktop` 생성됨 → 앱 메뉴·검색에 PortaDesk 자체가 등록됨.
- 앱 실행 — ✅ Xvfb에서 `/usr/bin/portadesk` 실행, 12초 이상 정상 동작,
  WebKit 프로세스 생성 확인. 스크린샷: `docs/screenshot-v0.1.png`
  (900x600 창, 등록 폼 + 빈 목록 정상 렌더링)
- AppImage — ✅ `--appimage-extract`로 내용 검증 (바이너리 + `.desktop` 포함).
  단, 이 VM에는 FUSE가 없어 AppImage를 직접 실행은 못 함 (추출만 가능).
- Windows 실동작: 미검증 — Windows 머신 필요 (`platform_windows.rs` 참조)

### 이 VM에서 빌드하며 해결한 문제들 (나중에 같은 함정에 빠지지 않으려면)

1. **Rust가 PATH에 없음**: rustup 툴체인은 이미 있음 (`~/.cargo/bin`,
   rustc 1.100.1). 빌드 전에 `export PATH="$HOME/.cargo/bin:$PATH"` 필요.
2. **Tauri Linux 의존성**: `libwebkit2gtk-4.1-dev libgtk-3-dev
   libayatana-appindicator3-dev librsvg2-dev libxdo-dev libssl-dev patchelf
   build-essential`을 apt로 설치. `patchelf`가 없으면 AppImage 단계에서
   linuxdeploy가 `Could not find patchelf`로 죽는다.
3. **libzstd1 충돌**: 이미지에 `libzstd1 1.5.5+dfsg2-2build1.1+hatch2`가 깔려 있어
   `libzstd-dev` 설치가 막힘. `apt-get install -y --allow-downgrades
   libzstd1=1.5.5+dfsg2-2build1.1`로 스톡 버전으로 내린 뒤 해결.
4. **FUSE 없음**: 이 VM 커널에는 fuse 모듈이 없어(`/dev/fuse` 없음)
   AppImage를 마운트 실행할 수 없다. 다행히 Tauri 번들러는 linuxdeploy를
   `--appimage-extract-and-run` + `APPIMAGE_EXTRACT_AND_RUN=1`로 실행해서
   FUSE 없이도 동작한다. linuxdeploy를 직접 실행할 때는 추출본을 쓰지 말 것
   (번들러가 `dd`로 파일 오프셋 8에 3바이트를 0으로 덮어 AppImage 매직을
   지우는데, 추출한 ELF에는 무해하지만 래퍼 스크립트는 깨진다).
5. **umask 0007**: 이 VM 기본 umask가 0007이라 번들러가 만드는 파일이
   0660/0770이 되고, appimagetool이 "other가 읽을 수 없다"며 AppImage 생성을
   거부한다. 빌드 전에 반드시 `umask 0022`로 바꿀 것
   (`umask 0022 && npm run build`). 일반 개발 머신(기본 umask 0022)에서는 문제없음.
6. **tauri.conf.json 주의**: Tauri v2.13 NSIS 설정에는 `createDesktopShortcut`,
   `startMenuShortcut` 필드가 **없다** (스키마 + `tauri-utils` docs.rs 확인).
   기본 NSIS 템플릿이 시작 메뉴 바로가기와 바탕화면 바로가기를 만든다
   (바탕화면 바로가기는 설치 완료 페이지의 체크박스로 끌 수 있음).
   `tauri-plugin-dialog` v2.9의 `pick_file()`은 콜백 방식이라 값을 못 받는다.
   `blocking_pick_file()`을 `spawn_blocking` 안에서 쓸 것.
7. **appimagetool**: linuxdeploy-plugin-appimage 추출본을 직접 쓰면
   `appimagetool`을 PATH에서 찾지 못한다. 원본 AppImage + extract-and-run
   조합에서는 내부 appimagetool이 쓰이므로 별도 설치는 필요 없다.
   (참고용으로 `/usr/local/bin/appimagetool` 래퍼를 이 VM에 설치해둠.)

## 아직 안 된 것 (v0.1 이후)

- Windows `.lnk` 실동작 테스트 (Windows 머신에서 빌드·확인 필요)
- macOS 타깃 (지금은 Windows/Linux만)
- 아이콘 정식 디자인 (지금은 `tools/make_icons.py` 플레이스홀더)
- 실행 파일 유효성 검사 강화 (Linux 실행 권한 확인 등)
- 등록된 앱 실행(launch) 버튼, 앱 수정(이름·아이콘 변경)
- 시스템 트레이 / 자동 시작 옵션
