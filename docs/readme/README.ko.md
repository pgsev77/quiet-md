<h1 align="center">Quiet</h1>

<p align="center">
  <b>Quiet — 가볍고 아름다운 고성능 Rust 로컬 노트.</b><br>
  <b>사람과 에이전트가 함께 일하도록 만들었습니다.</b><br>
  노트는 내 컴퓨터에 있는 평범한 파일입니다. Rust + GPUI로 직접 그리는 네이티브 앱이고, Quiet 클라우드 동기화나 직접 운영하는 서버로 동기화할 수 있으며, AI 에이전트는 <code>quiet</code> 명령으로 노트를 읽고 씁니다. 무료 오픈 소스입니다.
</p>

<p align="center">
  <b>내 Cloudflare 계정으로 무료 동기화</b>: 신용카드 없이, 웹에서도 연결됩니다. <a href="../../cloud/selfhost/README.md">클릭 한 번으로 셀프 호스팅 →</a>
</p>

<p align="center">
  <a href="../../README.md">English</a> · <a href="../../README.zh-CN.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文</a> · <a href="README.ja.md">日本語</a> · 한국어 · <a href="README.es.md">Español</a> · <a href="README.fr.md">Français</a>
</p>

<p align="center">
  <a href="https://github.com/s1dashu/quiet-md/releases/latest"><img src="https://img.shields.io/github/v/release/s1dashu/quiet-md?label=release&color=2f6feb" alt="최신 릴리스"></a>
  <a href="https://github.com/s1dashu/quiet-md/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/s1dashu/quiet-md/ci.yml?branch=main&event=schedule&label=CI" alt="CI 상태"></a>
  <img src="https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-lightgrey" alt="macOS, Windows, Linux 지원">
  <img src="https://img.shields.io/badge/built%20with-Rust%20%2B%20GPUI-dea584?logo=rust" alt="Rust와 GPUI로 제작">
  <a href="../../LICENSE"><img src="https://img.shields.io/github/license/s1dashu/quiet-md?color=green" alt="MIT 라이선스"></a>
  <img src="https://img.shields.io/badge/status-beta-orange" alt="베타">
</p>

<p align="center">
  <a href="https://download.quiet.md/latest/quiet-md-macos-arm64.dmg"><img src="../../docs/images/download-macos.svg" height="56" alt="macOS용 다운로드"></a>
  &nbsp;
  <a href="https://download.quiet.md/latest/quiet-md-windows-x64-setup.exe"><img src="../../docs/images/download-windows.svg" height="56" alt="Windows용 다운로드"></a>
  &nbsp;
  <a href="https://download.quiet.md/latest/quiet-md-x86_64.AppImage"><img src="../../docs/images/download-linux.svg" height="56" alt="Linux용 다운로드"></a>
</p>

<p align="center">
  <a href="https://quiet.md/?lang=en"><b>웹사이트</b></a> ·
  <a href="#다운로드"><b>다운로드</b></a> ·
  <a href="#기능">기능</a> ·
  <a href="#성능">성능</a> ·
  <a href="../../CONTRIBUTING.md">기여하기</a>
</p>

<p align="center">
  <img src="../../docs/images/readme-home.webp" width="100%" alt="픽셀 아트 초원을 배경으로 한 Quiet. 왼쪽 사이드바에 폴더가 있고, 최상위 폴더 페이지에서는 각 폴더가 그림이 든 노트 카드 묶음으로 보입니다.">
</p>

> [!NOTE]
> Quiet은 **베타** 단계이며 빠르게 바뀌고 있습니다. 버그를 발견했거나 아이디어가 있다면 [이슈를 남겨 주세요](https://github.com/s1dashu/quiet-md/issues). 지금은 PR을 검토할 여력이 부족해 풀 리퀘스트보다 이슈를 권장합니다.

## Quiet을 쓰는 이유

**📁 노트는 그냥 파일입니다.** 계정은 필요 없고, 동기화를 켜지 않으면 기본적으로 네트워크로 아무것도 보내지 않습니다(선택 사항인 업데이트 확인, 앱과 명령줄 도구 `quiet`가 하루에 한 번 보내는 익명 사용 횟수(앱을 연 횟수 같은 횟수만 버전, 운영체제, CPU 아키텍처, 무작위 ID와 함께 보내며, ‘설정 › 네트워크 및 개인정보 › 익명 사용 통계’에서 끌 수 있음), Quiet가 오류로 종료된 뒤 다음에 열 때 보내는 오류 보고서(오류 위치, 버전, 운영체제만 포함하고 문서 내용은 없으며 ‘설정 › 네트워크 및 개인정보 › 오류 보고서 보내기’에서 끌 수 있음), 화이트보드에 한중일 손글씨 글꼴이 처음 필요할 때나 내려받을 수 있는 문서 글꼴을 고를 때 받는 글꼴 파일 제외). 사이드바의 폴더는 모두 디스크에 있는 진짜 폴더이고, 노트는 각각 제목으로 이름 붙은 파일입니다. Markdown은 `.md`, 서식 있는 문서는 `.xml`입니다. iCloud, Git 등 원하는 방법으로 동기화하세요. Quiet을 그만 써도 파일은 그 자리에 그대로 있습니다.

**⚡ 네이티브라서 빠릅니다.** 인터페이스 전체를 Rust와 [GPUI](https://www.gpui.rs/)가 GPU로 그립니다. Electron도 WebView도 없습니다. 100만 자짜리 노트에서도 입력은 프레임당 약 5 ms이고, 120 Hz 디스플레이가 한 프레임에 주는 시간은 8.3 ms입니다.

**✍️ 쓰기와 그리기를 한곳에서.** `#`, `-`, `[]`, `>`를 입력하면 Markdown이 알아서 정리됩니다. 글로 부족할 땐 노트 안에 화이트보드를 바로 넣으세요. 서식 있는 노트는 Feishu(Lark) DocxXML 형식으로 저장되므로 Feishu나 웹 페이지에서 붙여 넣어도 구조가 유지됩니다.

## 기능

### 쓰기

<p align="center">
  <img src="../../docs/images/readme-write.webp" width="100%" alt="Quiet에서 연 긴 노트. 제목, 인라인 수식, 이온 농도 표가 있습니다.">
</p>

제목, 목록, 할 일, 인용, 콜아웃, 단 나누기, 셀 병합이 되는 표, 구문 강조 코드, LaTeX 수식, 이미지, 파일, 커버. 쓰는 동안 Markdown 단축 입력이 동작하고, 나머지는 `/` 메뉴에 있습니다. 다른 노트를 멘션하면 링크가 되고, 그 노트에는 백링크가 표시됩니다. 데이터베이스는 단일 선택, 날짜, 숫자, 수식, 조회, 관계 등의 필드로 기록을 담고, 보기마다 필터·정렬·그룹을 쓸 수 있으며, ‘노트’ 열의 각 칸은 진짜 노트입니다. ‘…’ 메뉴에는 집중 모드와 타자기 모드가 있고, ⌘⇧F로 문단 집중을 켤 수 있으며, ‘보기’ › ‘확대’는 본문만 키웁니다.

### 그리기

<p align="center">
  <img src="../../docs/images/readme-board.webp" width="100%" alt="Quiet의 보드. 이미지와 지도가 손글씨 라벨, 상자, 연결 화살표와 함께 배치되어 있습니다.">
</p>

보드는 Excalidraw에서 이식한 화이트보드입니다. 도형, 계속 붙어 있는 화살표, 자유 그리기, 텍스트, 스티커 메모, 프레임, 이미지. 노트 안에 넣거나, excalidraw.com에서 열리는 `.excalidraw` 파일로 따로 둘 수 있습니다. 트랙패드 핀치로 확대·축소되고, 도형 10,000개가 있는 보드도 부드럽게 움직입니다.

### 진짜 폴더로 정리하기

사이드바는 최상위 폴더별로 묶입니다. 폴더를 열면 그 페이지에 하위 폴더가 안이 들여다보이는 종이 묶음으로 보이고, 목록 보기는 원하는 열로 정렬됩니다. 컴퓨터의 어떤 폴더든 **폴더 추가**로 그 자리 그대로 씁니다. 노트를 폴더 위에 잠시 올려 두면 폴더가 열리고, 폴더 안에 폴더를 넣을 수 있으며, 페이지와 폴더를 다른 최상위 폴더로도 옮길 수 있고, 이동은 언제나 실행 취소할 수 있습니다. 노트를 사이드바 맨 위에 고정하고, 검색 아이콘이나 `⌘ J`로 모든 제목과 본문을 검색하고, 노트 안에서 찾아 바꾸기를 할 수 있습니다. 정규 표현식도 쓸 수 있습니다. 삭제한 노트는 먼저 휴지통으로 가고, 며칠 둘지는 직접 정합니다. 따로 연 Markdown 파일은 새 탭에서 열려 그 자리 그대로 편집합니다.

### 노트 가져오기

‘다른 앱에서 가져오기…’(파일 메뉴)는 이 컴퓨터의 Obsidian, Logseq, iA Writer, Typora 라이브러리와 SiYuan 작업 공간을 찾아 복사해 옵니다. 원본은 건드리지 않습니다. Obsidian의 `[[위키링크]]`도 그대로 동작해서, 클릭하면 가리키는 노트가 열립니다. 나중에도 Markdown 파일과 폴더를 폴더 페이지나 사이드바의 폴더로 바로 끌어다 놓을 수 있습니다. 노트는 Markdown이나 PDF로 내보내거나 바로 인쇄할 수 있습니다.

### 그 밖에

- **버전 기록**: 노트는 저장할 때마다 스냅숏을 남깁니다(기본 20개, 최대 30개). 하나를 열면 바뀐 부분을 그 자리에서 보여 주고, 클릭 한 번으로 복원하거나 이름을 붙일 수 있습니다.
- **빠른 노트**: macOS에서는 전역 단축키(기본 `⌥ Space`)로 어떤 앱 위에서든 작은 노트 창을 엽니다.
- **모양**: Craft, Feishu, Notion, Obsidian 네 가지 기본 스타일에 각각 다크 모드가 있고, CSS로 직접 만들 수도 있습니다([docs/THEMES.md](../../docs/THEMES.md)). 인터페이스 글꼴과 문서 글꼴도 고를 수 있습니다.
- **단축키**: `⌘ /`를 누르면 모든 단축키가 보이고, 무엇이든 바꾸거나 지울 수 있습니다. Windows와 Linux에서는 ⌘ 대신 Ctrl, ⌥ 대신 Alt를 씁니다.
- **명령줄과 에이전트**: 앱에 함께 들어 있는 명령줄 도구 `quiet`로 Claude Code, Codex 같은 AI 에이전트가 앱과 같은 엔진으로 라이브러리를 읽고 씁니다. ‘설정 › 에이전트’에는 에이전트에게 붙여 넣을 한 줄이 있어 에이전트가 스스로 설치하고, macOS에서는 명령줄 도구를 한 번에 설치합니다. 자세한 내용은 [영어 README](../../README.md#work-with-agents)를 보세요.
- **Codex와 Claude에서 Quiet 사용**: Quiet 플러그인(`codex plugin marketplace add s1dashu/quiet-md`, Claude Code는 `claude plugin marketplace add s1dashu/quiet-md`)을 설치하면 Quiet 자체가 Codex 대화의 사이드 패널에서 열리고 데스크톱 앱과 같은 파일을 편집합니다. 문서, 데이터 테이블, 보드를 바로 편집하고, 문장이나 표의 행, 보드의 도형을 선택해 「Codex에 묻기」를 누르면 위치가 담긴 인용이 입력창에 들어갑니다. 자세한 내용은 [integrations/codex](../../integrations/codex/README.md).
- **언어**: 영어, 중국어 간체, 중국어 번체, 일본어, 한국어, 스페인어, 프랑스어, 아랍어, 튀르키예어. 아랍어는 글자가 제대로 이어지고 오른쪽에서 왼쪽으로 표시됩니다.
- **정리**: **설정 › 동기화**에서 폴더마다 있는 ⋯ 메뉴로 어떤 노트도 더 이상 쓰지 않는 이미지와 파일을 찾아, 확인한 뒤에 옮깁니다.
- **업데이트**: 새 버전은 서명을 검증한 뒤 앱 안에서 설치됩니다. 자동 확인은 끌 수 있습니다.

## 로드맵

- [x] 서식 있는 문서: 제목, 목록, 콜아웃, 표, 단 나누기, 코드, 수식, 이미지, 파일
- [x] Markdown 파일을 그 자리에서 열고 편집
- [x] 보드: 손으로 그린 듯한 다이어그램과 스케치, 노트 안에서도 따로도
- [x] 어떤 폴더든 그 자리에서 열어 사이드바에 나란히
- [x] Obsidian, Logseq, SiYuan(데이터베이스는 데이터 테이블로), Typora, iA Writer, 아무 Markdown 폴더에서 가져오기
- [x] 글쓰기 모드: 집중 모드, 타자기 모드, 문단 집중
- [x] 테마, 다크 모드, 9개 언어
- [x] AI 에이전트를 위한 `quiet` CLI와 스킬
- [ ] 데이터베이스(진행 중)
- [ ] Mermaid 다이어그램(진행 중)
- [ ] 모바일 지원: iPhone, iPad, Android(진행 중)
- [ ] 기기 간 동기화(진행 중)
- [x] 문서 속성
- [ ] 웹 클리퍼

## 다운로드

<p align="center">
  <a href="https://download.quiet.md/latest/quiet-md-macos-arm64.dmg"><img src="../../docs/images/download-macos.svg" height="56" alt="macOS용 다운로드"></a>
  &nbsp;
  <a href="https://download.quiet.md/latest/quiet-md-windows-x64-setup.exe"><img src="../../docs/images/download-windows.svg" height="56" alt="Windows용 다운로드"></a>
  &nbsp;
  <a href="https://download.quiet.md/latest/quiet-md-x86_64.AppImage"><img src="../../docs/images/download-linux.svg" height="56" alt="Linux용 다운로드"></a>
</p>

| 플랫폼 | 패키지 | 요구 사항 |
|---|---|---|
| **macOS**(Apple Silicon) | [quiet-md-macos-arm64.dmg](https://download.quiet.md/latest/quiet-md-macos-arm64.dmg) | macOS 13 이상 |
| **Windows**(x64) | [quiet-md-windows-x64-setup.exe](https://download.quiet.md/latest/quiet-md-windows-x64-setup.exe) | Windows 10 버전 1809 이상 |
| **Windows**(x64, 포터블) | [quiet-md-windows-x64-portable.zip](https://download.quiet.md/latest/quiet-md-windows-x64-portable.zip) | Windows 10 버전 1809 이상 |
| **Linux**(x86_64, 실험적) | [quiet-md-x86_64.AppImage](https://download.quiet.md/latest/quiet-md-x86_64.AppImage) | glibc 2.35 이상(Ubuntu 22.04 이상) |
| **Linux**(x86_64, 실험적) | [quiet-md_amd64.deb](https://download.quiet.md/latest/quiet-md_amd64.deb) | Debian/Ubuntu x86_64 |
| **macOS**(Intel) | [quiet-md-macos-x86_64.dmg](https://download.quiet.md/latest/quiet-md-macos-x86_64.dmg) | macOS 13 이상 |

- **macOS**: `.dmg`를 열고 Quiet을 옆의 응용 프로그램 바로 가기로 끌어다 놓은 뒤, 응용 프로그램 폴더에서 엽니다. 앱과 디스크 이미지는 Apple의 서명과 공증을 받았습니다. Releases 페이지의 `.zip`은 같은 앱이며, 앱 내 업데이트가 내려받는 파일입니다. Homebrew로도 설치할 수 있습니다: `brew install --cask quiet-md` (`quiet`도 PATH에 들어갑니다).
- **Windows**: 설치 프로그램을 실행합니다. 기본적으로 현재 사용자에게만 설치되며, 제거해도 노트는 지워지지 않습니다. 처음 실행할 때 SmartScreen 창이 뜨면 **추가 정보 → 실행**을 누르세요.
- **Windows 포터블**: ZIP을 풀면 설치 없이 바로 씁니다. 설정, 로그, 캐시, 클라우드 동기화 로그인은 프로그램 옆 `data` 폴더에 저장되므로 폴더째 USB 드라이브나 다른 컴퓨터로 옮겨 쓸 수 있습니다(로그인 정보도 들어 있으니 남에게 주기 전에 로그아웃하세요). 라이브러리는 고른 폴더 그대로입니다. 자동으로 업데이트되지 않으니 새 ZIP을 덮어서 풀어 주세요.
- **Linux**(실험적): `chmod +x quiet-md-*.AppImage` 후 실행합니다. FUSE가 없으면 `--appimage-extract-and-run`을 붙이세요. AppImage 0.1.10부터는 앱 안에서 업데이트할 수 있고, 그 이전 Linux 버전은 한 번 직접 설치해야 합니다. 직접 써 보는 테스트는 지금까지 Wayland의 Omarchy에서만 했습니다. 자세한 내용은 [Linux 안내](../../CONTRIBUTING.md#linux-experimental)를 참고하세요.
- **Linux .deb**(Debian, Ubuntu): `sudo apt install ./quiet-md_*_amd64.deb`로 설치하며 `quiet` 명령줄 도구도 들어 있습니다. 앱 안에서 업데이트되지 않으니 새 .deb를 덮어서 설치하세요. 앱 안 업데이트가 필요하면 AppImage를 쓰세요.
- **Arch Linux**: [최신 릴리스](https://github.com/s1dashu/quiet-md/releases/latest)에서 `quiet-md-bin-*-x86_64.pkg.tar.zst`를 내려받아 `sudo pacman -U ./quiet-md-bin-*-x86_64.pkg.tar.zst`로 설치하며 `quiet` 명령줄 도구도 들어 있습니다. 앱 안에서 업데이트되지 않으니 새 릴리스의 패키지를 같은 방법으로 설치하세요. AUR의 `quiet-md-bin`은 아직 예전 버전입니다(AUR 가입이 멈춰 있어, 다시 열리면 저희가 넘겨받습니다).

[quiet.md](https://quiet.md/?lang=en)에서도 내려받을 수 있습니다. 모든 릴리스와 SHA-256 체크섬은 [GitHub Releases](https://github.com/s1dashu/quiet-md/releases)에 있습니다.

처음 실행하면 도큐멘트의 **Quiet Notes** 폴더(이전 버전이 만든 `Quiet.md` 폴더가 있으면 그 폴더)가 바로 열리고, 그 안에 **Getting started** 가이드가 들어 있습니다. 주요 기능을 10분 만에 둘러보는 안내입니다. 이미 있는 노트는 덮어쓰지 않습니다. 다른 폴더 추가나 다른 앱의 노트 가져오기는 언제든 파일 메뉴에서 할 수 있습니다.

## 내 서버로 동기화하기

Quiet 계정을 쓰고 싶지 않다면 Quiet의 동기화 서비스를 내 Cloudflare 계정에 배포할 수 있습니다. 무료 플랜으로 충분하고, Quiet 계정이나 Google 로그인이 필요 없으며, 파일은 내 계정만 거칩니다.

1. 컴퓨터의 Quiet에서 설정 › 동기화 › **내 서버** › Cloudflare에 배포를 엽니다. **Cloudflare 열기**를 누르면 필요한 권한이 채워진 API 토큰 생성 페이지가 열립니다. 토큰을 붙여 넣고 **배포**를 누르면 20초쯤 뒤 이 컴퓨터가 연결됩니다.
2. 다른 컴퓨터는 이 컴퓨터에서 **기기 추가**를 누르고 그 링크를 같은 페이지에 붙여 넣습니다.

중국 본토에서는 `workers.dev`에 접속할 수 없으므로, 배포할 때 Cloudflare에 있는 도메인의 호스트 이름을 입력하세요. 명령줄에서는 `quiet sync deploy --token-stdin < token.txt` 다음에 `quiet sync pair`를 실행합니다. [Deploy to Cloudflare](https://deploy.workers.cloudflare.com/?url=https://github.com/s1dashu/quiet-md/tree/main/cloud/selfhost) 버튼으로도 배포할 수 있고, 자세한 내용은 [cloud/selfhost](../../cloud/selfhost/README.md)에 있습니다.

## 성능

**100만 자**, 549개 장으로 이루어진 복합 문서에서 100번 연속으로 작업했을 때의 프레임 처리 시간입니다.

| 작업 | P50 | P95 |
|---|---:|---:|
| ⌨️ 입력 | **5.06 ms** | 5.78 ms |
| ⌫ Backspace | **4.99 ms** | 5.55 ms |
| 🖱️ 스크롤 | **2.08 ms** | 4.14 ms |

120 Hz 디스플레이에서 한 프레임에 쓸 수 있는 시간은 8.3 ms입니다. 100만 자 문서의 P95에서도 여유가 남습니다.

| | |
|---|---|
| macOS 다운로드 | 약 18 MB |
| Windows 설치 프로그램 | 약 14 MB |
| 런타임 | WebView 없음, Electron 없음, 백그라운드 서비스 없음 |

<sub>Apple M5 Pro / 48 GiB, macOS 26.5, 릴리스 빌드. 측정 방법과 재현 스크립트: [docs/PERFORMANCE.md](../../docs/PERFORMANCE.md)</sub>

## 기여자

Quiet을 함께 만들어 주신 모든 분께 감사드립니다. 이슈를 환영합니다. 지금은 풀 리퀘스트보다 이슈를 권장합니다. 빌드, 테스트, 코드 규칙은 [CONTRIBUTING.md](../../CONTRIBUTING.md)에 있습니다.

[![기여자](https://raw.githubusercontent.com/s1dashu/quiet-md/contributors-assets/docs/images/contributors.svg?v=1)](https://github.com/s1dashu/quiet-md/graphs/contributors)

## 최근 업데이트

- **0.2.17**(12월 25일) 데스크톱의 설정 → 모양 → 창 레이아웃에서 3단을 선택하면 폴더, 노트 목록, 본문을 나란히 볼 수 있습니다. 웹 이미지 붙여넣기, GIF 재생, 보드 이미지 갱신, Markdown 표, SiYuan에서 가져온 링크와 하위 문서 순서, Linux의 PDF 링크를 개선했습니다.
- **0.2.16**(12월 22일) 큰 파일이 더 빨리 열리고 입력이 부드러워졌습니다. 기본적으로 노트가 새 탭에서 열립니다.
- **0.2.15**(12월 21일): 단독으로 복사한 이미지는 큰 사진이나 웹 이미지도 다른 앱에 이미지로 붙여넣기. 알림을 켠 카운트다운은 끝나면 시스템 알림. 데이터베이스 셀의 줄바꿈이 겹치지 않음. Windows 보드 텍스트에 중국어 입력. 폴더 카드 호버 애니메이션 복원.
- **0.2.14**(12월 20일): .html 파일을 바로 미리 보기. 다른 문서를 삽입하고 그 자리에서 편집. 서식 복사. 이미지는 문서 옆 ‘문서이름.assets’ 폴더에. 다중 커서. PicGo로 이미지 업로드. 100만 자 문서에서도 빠른 입력. Linux에서 PDF 내보내기와 인쇄. 동기화는 종단 간 암호화 대신 계정 인증으로(이전 버전에는 영향 없음).
- **0.2.13**(12월 18일): 문서와 폴더 잠금. 입력이 약 두 배 빨라지고 패키지는 3분의 1 작아짐. 폴더를 zip으로 내보내기. 동기화가 수정 내용을 조용히 잃어버리지 않음. 업데이트 확인을 끄면 Quiet는 인터넷에 연결하지 않음(#771). `quiet window`와 `quiet render`.
- **0.2.12**(12월 14일): [TOC] 줄에 목차 표시. 읽던 위치를 표시하고 그만둔 곳에서 다시 열기. 오른쪽에서 왼쪽으로 쓰는 글자를 바르게 배치. 선택해서 켜는 계산 결과, 부드러운 커서, 쪽 번호.
- **0.2.11**(12월 13일): macOS 26 / 27에서 보드를 열어도 꺼지지 않음. Windows와 Linux에서도 알림이 뜸. 맞춤법 검사는 기본으로 꺼짐. ‘재시작하여 업데이트’가 바로 열림. 폴더도 고정할 수 있음.
- **0.2.10**(12월 11일): 큰 라이브러리를 암호화할 때 처음부터 다시 하는 일이 없음. 정렬 버튼과 ‘폴더 먼저’. AI 채팅에서 붙여 넣어도 빈 줄이 더 생기지 않음.
- **0.2.9**(12월 11일): 0.2.8의 긴급 수정. 암호화로 옮기다 중단된 폴더가 다시 동기화됨. 프레임 가장자리의 보드 차트가 더는 잘리지 않음.
- **0.2.8**(12월 11일): 내 Cloudflare 계정으로 무료 동기화. Codex와 Claude 플러그인. Excalidraw에 맞춘 보드. 템플릿. Linux .deb와 Windows 포터블 버전.
- **0.2.7**(12월 11일): Windows와 Linux의 시스템 트레이. 모든 데스크톱에서 Fluent 3D 이모지. 나만의 이름과 사진. 설정에서 보는 변경 사항.
- **0.2.6**(12월 10일): 폴더 표 보기. 속성에 태그, 별칭, 날짜. HTML 블록과 .mdx를 그대로 유지. 표의 행과 열 끌기.
- **0.2.5**(12월 9일): 더 간단해진 설정 › 동기화. 한곳에서 해결하는 충돌. 누가 바꿨는지 보여 주는 버전 기록. 더 빠른 동기화.
- **0.2.4**(12월 9일): 탭과 분할 화면. 댓글. 맞춤법 검사. 사진 메이슨리 보기. 훨씬 빨라진 첫 동기화. Android 베타.
- **0.2.3**(12월 5일): 데스크톱에서 Google 계정으로 동기화에 로그인하지 못하던 문제(0.2.2)를 고쳤습니다.
- **0.2.2**(12월 5일): 기기 간 동기화(베타). Vim 모드. 병음 검색. 쉴 때는 CPU를 거의 쓰지 않음. Markdown을 훨씬 충실하게 유지.
- **0.2.1**(12월 1일): 앱 이름이 Quiet로 바뀜. 큰 라이브러리에서 메모리를 훨씬 덜 씀. 0.2.0 이후 제보된 문제 수정.
- **0.2.0**(11월 28일): 폴더가 최상위로. 모두에게 열린 데이터베이스. 집중·타자기·문단 집중 모드. `quiet` 명령줄. shadcn/ui를 따른 새 인터페이스.
- **0.1.14**(11월 22일): 정규 표현식 찾아 바꾸기, Obsidian `[[위키링크]]`로 노트 열기, 튀르키예어와 오른쪽에서 왼쪽으로 쓰는 아랍어 인터페이스, 인터페이스·문서 글꼴 선택, 쓰지 않는 이미지와 파일 정리, 큰 라이브러리에서 더 빠른 검색과 일괄 삭제.
- **0.1.13**(11월 17일): Excalidraw에서 이식한 화이트보드인 보드를 노트 안에서도, `.excalidraw` 파일로도. 모든 노트에 버전 기록, 프랑스어와 아랍어 인터페이스, Markdown으로 복사, 웹에서 붙여 넣은 이미지는 라이브러리에 저장.
- **0.1.12**(11월 14일): Finder에서 사이드바 폴더로 바로 끌어 놓기, 연속 곡선 모서리의 홈 카드, Finder에서 열기, 노트 공간을 지키는 최소 창 너비.
- **0.1.11**(11월 13일): 라이브러리가 제목으로 이름 붙인 파일을 담은 실제 폴더로 바뀌고 백업과 함께 자동 이전, Obsidian 가져오기가 있는 새 첫 실행, 일본어·스페인어·한국어 인터페이스, Markdown 블록 수식, 더 빠른 시작과 적은 메모리.
- **0.1.10**(11월 10일): ‘새로 만들기’ 메뉴에서 문서 종류 선택, 넓은 표 가로 스크롤, Markdown 열 정렬 유지.
- **0.1.9**(11월 8일): macOS의 Cmd+Q, Windows의 창 버튼, 하이라이트에 가려지던 선택 영역 수정.
- **0.1.8**(11월 9일): 로컬 Markdown 파일을 그 자리에서 편집, 끌어 놓기와 실행 취소를 지원하는 중첩 폴더, 이미지 메모리 절감, 실험적인 Linux AppImage.
- **0.1.7**(11월 6일): 더 안전한 여러 창 저장과 충돌 복구, Markdown 내보내기에서 인라인 첨부 파일 유지.
- **0.1.6**(11월 6일): 더 매끄러운 입력과 창 전환, 더 넓은 표, macOS에서 ⌥ Space로 빠른 노트, Windows에서 이미지 붙여넣기·PDF 내보내기·인쇄.
- **0.1.5**(11월 5일): 이름을 Quiet.md로 변경, 여러 문서를 한 번에 관리, 휴지통 한 번에 비우기.
- **0.1.4**(11월 5일): 서명으로 검증하는 앱 내 업데이트, 모든 테마에 다크 모드.
- **0.1.3**(11월 4일): macOS 다크 모드에서도 잘 보이는 사이드바 글자.
- **0.1.2**(11월 4일): macOS 표준 메뉴와 단축키, Dock 아이콘으로 창 다시 열기.
- **0.1.1**(11월 3일): 첫 Windows x64 릴리스.

버전별 전체 릴리스 노트는 [Releases](https://github.com/s1dashu/quiet-md/releases)에 있습니다.

## 라이선스

코드는 [MIT](../../LICENSE) 라이선스를 따릅니다. 서드파티 코드, 글꼴, 에셋은 [THIRD_PARTY.md](../../THIRD_PARTY.md)에 정리되어 있습니다.

다음은 MIT 라이선스에 포함되지 않으므로, 포크에서는 다른 것으로 바꿔야 합니다.

- `assets/icons/`의 Nucleo 아이콘 82개와 `assets/editor-icons/`의 24개는 Nucleo 상용 라이선스를 따릅니다. 아이콘만 따로 추출하거나 재배포하지 마세요.
- "Quiet"라는 이름과 앱 아이콘.

## Star History

<a href="https://www.star-history.com/#s1dashu/quiet-md&type=date">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=s1dashu/quiet-md&type=date&theme=dark" />
    <img alt="Star History Chart" src="https://api.star-history.com/svg?repos=s1dashu/quiet-md&type=date" />
  </picture>
</a>
