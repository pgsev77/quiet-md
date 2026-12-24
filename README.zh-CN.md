<h1 align="center">Quiet</h1>

<p align="center">
  <b>Quiet，轻量、美观、高性能的 Rust 本地笔记。</b><br>
  <b>为人与 Agent 协作而生。</b><br>
  笔记是你自己电脑上的普通文件。用 Rust + GPUI 原生绘制，可以用 Quiet 的云同步，也可以部署到自己的服务器，AI Agent 用 <code>quiet</code> 命令就能读写你的笔记。免费开源。
</p>

<p align="center">
  <b>用你自己的 Cloudflare 账号免费同步</b>，不用信用卡，网页也能连。<a href="docs/selfhost/README.md">一键自部署 →</a>
</p>

<p align="center">
  <a href="README.md">English</a> · 简体中文 · <a href="docs/readme/README.zh-TW.md">繁體中文</a> · <a href="docs/readme/README.ja.md">日本語</a> · <a href="docs/readme/README.ko.md">한국어</a> · <a href="docs/readme/README.es.md">Español</a> · <a href="docs/readme/README.fr.md">Français</a>
</p>

<p align="center">
  <a href="https://github.com/s1dashu/quiet-md/releases/latest"><img src="https://img.shields.io/github/v/release/s1dashu/quiet-md?label=release&color=2f6feb" alt="最新版本"></a>
  <a href="https://github.com/s1dashu/quiet-md/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/s1dashu/quiet-md/ci.yml?branch=main&event=schedule&label=CI" alt="CI 状态"></a>
  <img src="https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-lightgrey" alt="支持 macOS、Windows 和 Linux">
  <img src="https://img.shields.io/badge/built%20with-Rust%20%2B%20GPUI-dea584?logo=rust" alt="使用 Rust 和 GPUI 构建">
  <a href="LICENSE"><img src="https://img.shields.io/github/license/s1dashu/quiet-md?color=green" alt="MIT 许可"></a>
  <img src="https://img.shields.io/badge/status-beta-orange" alt="Beta">
</p>

<p align="center">
  <a href="https://download.quiet.md/latest/quiet-md-macos-arm64.dmg"><img src="docs/images/download-macos.svg" height="56" alt="下载 macOS 版"></a>
  &nbsp;
  <a href="https://download.quiet.md/latest/quiet-md-windows-x64-setup.exe"><img src="docs/images/download-windows.svg" height="56" alt="下载 Windows 版"></a>
  &nbsp;
  <a href="https://download.quiet.md/latest/quiet-md-x86_64.AppImage"><img src="docs/images/download-linux.svg" height="56" alt="下载 Linux 版"></a>
</p>

<p align="center">
  <a href="https://quiet.md"><b>官网</b></a> ·
  <a href="#下载"><b>下载</b></a> ·
  <a href="#功能">功能</a> ·
  <a href="#性能">性能</a> ·
  <a href="CONTRIBUTING.md">参与开发</a>
</p>

<p align="center">
  <img src="docs/images/readme-home.webp" width="100%" alt="像素风草坡背景上的 Quiet：左侧侧栏列出文件夹，顶层文件夹页把每个文件夹显示成一叠带配图的笔记卡片。">
</p>

> [!NOTE]
> Quiet 目前是 **Beta 版本**，还在快速迭代。遇到 bug 或有想法，欢迎[提 issue](https://github.com/s1dashu/quiet-md/issues)。目前更推荐提 issue 而不是 PR：我们审核 PR 的精力有限。

## 为什么是 Quiet

**📁 笔记就是普通文件。** 不用注册账号；不开同步时，默认不联网（以下除外：可选的更新检查；应用和命令行工具 `quiet` 每天发送一次匿名使用次数，只有计数（例如应用打开了几次），外加版本号、操作系统、CPU 架构和一个随机 id，可在「设置 › 网络与隐私 › 匿名使用统计」关闭；Quiet 出错退出后，下次打开时发送一份崩溃报告，只包含出错位置、版本和系统，不含文档内容，可在「设置 › 网络与隐私 › 发送崩溃报告」关闭；白板第一次用到中日韩手写字体、或者你选择可下载的文档字体时，会下载对应的字体文件）。侧栏里的每个文件夹都是磁盘上真实的文件夹，每篇笔记都是一个以标题命名的文件：Markdown 是 `.md`，富文本文档是 `.xml`。用 iCloud、Git 或任何同步工具都行；哪天不用 Quiet 了，文件也还在原地。

**⚡ 原生，而且快。** 整个界面由 Rust 和 [GPUI](https://www.gpui.rs/) 直接用 GPU 绘制，不是 Electron，也不是网页套壳。在一篇 100 万字的笔记里打字，每帧约 5 ms；120 Hz 屏幕给每帧的时间是 8.3 ms。

**✍️ 写字和画图，在同一个地方。** 敲 `#`、`-`、`[]` 或 `>`，Markdown 自动排好版。文字说不清的时候，直接在笔记里放一块白板。富文本笔记以飞书文档的 DocxXML 格式保存，从飞书或网页粘贴都能保留结构。

## 功能

### 写

<p align="center">
  <img src="docs/images/readme-write.webp" width="100%" alt="Quiet 里打开的一篇长笔记，有标题、行内公式和一张离子浓度表。">
</p>

标题、列表、待办、引用、高亮块、分栏、可合并单元格的表格、带语法高亮的代码、LaTeX 公式、图片、附件和封面。边写边用 Markdown 快捷输入，其余的都在 `/` 菜单里。提及另一篇笔记就能链接过去，对方会列出反向引用。数据库用单选、日期、数字、公式、查找引用、关联等字段记录信息，视图可以筛选、排序、分组，「笔记」列的每一格都是一篇真实的笔记。「…」菜单里有专注模式和打字机模式，⌘⇧F 打开段落聚焦，「显示」›「放大」只放大正文。

从行内代码中复制文字后，用 `⌘⇧V`（Windows 和 Linux 用 `Ctrl+Shift+V`）粘贴为纯文本。只想输入单边括号时，可关闭「设置 › 编辑 › 自动配对括号和引号」。在「设置 › 外观 › 首行缩进」可开启或取消正文缩进，只影响显示和打印，不会往原文里插入空格。

### 画

<p align="center">
  <img src="docs/images/readme-board.webp" width="100%" alt="Quiet 里的一块画板：图片和地图排在一起，配着手写标注、方框和连线箭头。">
</p>

画板是按 Excalidraw 移植的白板：图形、始终连着的箭头、画笔、文字、便签、分区和图片。可以放进笔记里，也可以存成独立的 `.excalidraw` 文件，excalidraw.com 能直接打开。触控板双指捏合就能缩放；一万个图形的画板依然流畅。

### 用真实的文件夹整理

侧栏按顶层文件夹分组，侧栏顶部的排序按钮决定所有文件夹里的文档按手动、标题、创建时间、最近修改、最近访问或类型排列，某个文件夹也可以单独设自己的排序。打开一个文件夹，它的页面把子文件夹显示成一叠纸，里面有什么一眼就能看到；列表视图可以按任意一列排序。电脑上的任何文件夹都能用「添加文件夹」加进来，原地使用。把笔记拖到文件夹上停一下，文件夹会自己展开；文件夹里还能再放文件夹，页面和文件夹也能移到另一个顶层文件夹，每次移动都可以撤销。笔记可以置顶到侧栏最上面；点搜索图标或按 `⌘ J` 搜索所有标题和正文，在笔记里查找替换，也可以用正则表达式。删掉的笔记先进回收站，保留几天由你定。单独打开的 Markdown 文件在自己的窗口里原地编辑。

### 带上旧笔记

在 macOS 上，右键点击访达中的 Markdown 文件，选择「打开方式 › Quiet」就能在原位置编辑。要把 Quiet 设为这类文件的默认编辑器，选中文件后按 `⌘I`，在「打开方式」中选 Quiet，再点「全部更改」。

「从其他应用导入…」（在「文件」菜单里）会找到这台电脑上的 Obsidian、Logseq、iA Writer、Typora 笔记库和思源笔记工作空间并复制进来，原文件不会被改动。Obsidian 的 `[[双链]]` 照样能用，点一下就打开它指向的笔记。之后也可以把 Markdown 文件和文件夹拖到文件夹页，或者直接拖进侧栏的某个文件夹。笔记也能导出成 Markdown 或 PDF，或者直接打印。

### 还有

- **版本历史**：每篇笔记保存时都会留下快照（默认 20 份，最多 30 份）。点开一份就在原处看到改了什么，一键恢复，也可以给它起个名字。
- **快速笔记**：在 macOS 上，全局快捷键（默认 `⌥ Space`）在任何应用上方打开一个小笔记窗口。
- **外观**：内置 Craft、飞书、Notion、Obsidian 四种风格，每种都有由它的配色推算出的深色效果，也可以用 CSS 自己写（见 [docs/THEMES.md](docs/THEMES.md)）。界面字体和文档字体都能选。
- **快捷键**：按 `⌘ /` 查看全部快捷键，每一个都能改，也能清除。在 Windows 和 Linux 上，Ctrl 代替 ⌘，Alt 代替 ⌥。
- **命令行和 Agent**：随应用附带的命令行工具 `quiet` 让 Claude Code、Codex 等 AI Agent 读写你的文档库，和你用的是同一个引擎。「设置 › Agent」给出一句话发给 Agent，它会自己装好；macOS 上一键安装命令行工具。详见[英文 README](README.md#work-with-agents)。
- **在 Codex 和 Claude 里用 Quiet**：装上 Quiet 插件（`codex plugin marketplace add s1dashu/quiet-md`，Claude Code 用 `claude plugin marketplace add s1dashu/quiet-md`），Quiet 本身就开在 Codex 对话的侧栏里，和桌面版改的是同一批文件：文档、数据表、画板都能直接编辑；选中一段文字、几行表格或画板上的图形点「问 Codex」，带着位置引用进输入框。说明见 [integrations/codex](integrations/codex/README.md)。
- **语言**：英文、简体中文、繁体中文、日文、韩文、西班牙文、法文、阿拉伯文和土耳其文。阿拉伯文正确连写，从右往左排。
- **清理**：「设置 › 同步」里每个文件夹的 ⋯ 菜单能找出已经没有笔记在用的图片和文件，确认后才移出。
- **更新**：新版本在应用内安装，安装前会校验签名。自动检查可以关闭。

## 路线图

- [x] 富文本文档：标题、列表、高亮块、表格、分栏、代码、公式、图片和附件
- [x] Markdown 文件，原地打开、原地编辑
- [x] 画板：手绘风格的图示和草图，可以放进笔记，也可以单独存在
- [x] 原地打开任意文件夹，在侧栏里并排显示
- [x] 从 Obsidian、Logseq、思源笔记（数据库导成数据表）、Typora、iA Writer 和任意 Markdown 文件夹导入
- [x] 写作模式：专注模式、打字机模式和段落聚焦
- [x] 主题、深色模式和九种界面语言
- [x] 给 AI Agent 用的 `quiet` 命令行工具和 skill
- [ ] 数据库（进行中）
- [ ] Mermaid 图表（进行中）
- [ ] 移动端：iPhone、iPad 和 Android（进行中）
- [ ] 多设备同步（进行中）
- [x] 文档属性
- [ ] 网页剪藏

## 下载

<p align="center">
  <a href="https://download.quiet.md/latest/quiet-md-macos-arm64.dmg"><img src="docs/images/download-macos.svg" height="56" alt="下载 macOS 版"></a>
  &nbsp;
  <a href="https://download.quiet.md/latest/quiet-md-windows-x64-setup.exe"><img src="docs/images/download-windows.svg" height="56" alt="下载 Windows 版"></a>
  &nbsp;
  <a href="https://download.quiet.md/latest/quiet-md-x86_64.AppImage"><img src="docs/images/download-linux.svg" height="56" alt="下载 Linux 版"></a>
</p>

| 平台 | 安装包 | 系统要求 |
|---|---|---|
| **macOS**（Apple Silicon） | [quiet-md-macos-arm64.dmg](https://download.quiet.md/latest/quiet-md-macos-arm64.dmg) | macOS 13 及以上 |
| **Windows**（x64） | [quiet-md-windows-x64-setup.exe](https://download.quiet.md/latest/quiet-md-windows-x64-setup.exe) | Windows 10 1809 及以上 |
| **Windows**（x64，便携版） | [quiet-md-windows-x64-portable.zip](https://download.quiet.md/latest/quiet-md-windows-x64-portable.zip) | Windows 10 1809 及以上 |
| **Linux**（x86_64，实验性） | [quiet-md-x86_64.AppImage](https://download.quiet.md/latest/quiet-md-x86_64.AppImage) | glibc 2.35 及以上（Ubuntu 22.04 及更新） |
| **Linux**（x86_64，实验性） | [quiet-md_amd64.deb](https://download.quiet.md/latest/quiet-md_amd64.deb) | Debian/Ubuntu x86_64 |
| **macOS**（Intel） | [quiet-md-macos-x86_64.dmg](https://download.quiet.md/latest/quiet-md-macos-x86_64.dmg) | macOS 13 及以上 |

- **macOS**：打开 `.dmg`，把 Quiet 拖到旁边的「应用程序」快捷方式上，再从「应用程序」打开。应用和磁盘映像都已签名并通过 Apple 公证。Releases 页面上的 `.zip` 是同一个应用，供应用内更新下载。也可以用 Homebrew 安装：`brew install --cask quiet-md`（同时把 `quiet` 放进 PATH）。
- **Windows**：运行安装程序，默认只装到当前用户目录，卸载不会删除笔记。如果首次运行出现 SmartScreen 提示，点「更多信息 → 仍要运行」即可。
- **Windows 便携版**：解压 ZIP 就能用，不用安装。设置、日志、缓存和云同步登录都存在程序旁边的 `data` 文件夹里，整个文件夹可以拷到 U 盘或别的电脑接着用（登录信息也在里面，给别人之前先退出登录）；文档库仍是你选的文件夹。便携版不会自动更新，有新版时下载新的 ZIP 覆盖解压。
- **Linux**（实验性）：`chmod +x quiet-md-*.AppImage` 后直接运行；没有 FUSE 时加 `--appimage-extract-and-run`。AppImage 从 0.1.10 起支持应用内更新；更早的 Linux 版本需先手动安装本版。目前只在 Omarchy（Wayland）上做过交互测试，详见 [Linux 说明](CONTRIBUTING.md#linux-experimental)。
- **Linux .deb**（Debian、Ubuntu）：`sudo apt install ./quiet-md_*_amd64.deb`，自带 `quiet` 命令行工具。.deb 版不会在应用内自动更新，装新版 .deb 覆盖即可；想要应用内更新请用 AppImage。
- **Arch Linux**：从[最新 Release](https://github.com/s1dashu/quiet-md/releases/latest) 下载 `quiet-md-bin-*-x86_64.pkg.tar.zst`，运行 `sudo pacman -U ./quiet-md-bin-*-x86_64.pkg.tar.zst`，自带 `quiet` 命令行工具。它不会在应用内自动更新，新版发布后用同样的方法装新包即可。AUR 上的 `quiet-md-bin` 暂时过期，等 AUR 恢复注册、我们接手后再更新。

也可以在官网 [quiet.md](https://quiet.md) 下载。所有版本和 SHA-256 校验值见 [GitHub Releases](https://github.com/s1dashu/quiet-md/releases)。

首次启动会直接打开「文稿」里的 **Quiet Notes** 文件夹（以前的版本建过 `Quiet.md` 文件夹的，就用它），里面放着一套「开始指南」，十分钟带你过一遍主要功能；已有的笔记不会被覆盖。别的文件夹、其他应用里的笔记，随时可以从「文件」菜单添加或导入。

## 用自己的服务器同步

不想用 Quiet 账号？可以把 Quiet 的同步服务部署到你自己的 Cloudflare 账号上。免费套餐就够用，不需要 Quiet 账号，也不用 Google 登录，文件只经过你自己的账号。

1. 在电脑上的 Quiet 里打开 设置 › 同步 › **自己的服务器** › 部署到 Cloudflare。点「打开 Cloudflare」，在打开的页面里创建令牌，权限已经填好。把令牌粘贴回来，点「部署」，大约 20 秒，这台电脑就连上了。
2. 另一台电脑：在这台电脑上点「添加设备」，把它给的链接粘贴到同一个页面。

在中国大陆使用，部署时要填一个你托管在 Cloudflare 上的域名下的地址，因为 `workers.dev` 在大陆访问不了。命令行可以用 `quiet sync deploy --token-stdin < token.txt`，再用 `quiet sync pair`。也可以用 [Deploy to Cloudflare](https://deploy.workers.cloudflare.com/?url=https://github.com/s1dashu/quiet-md/tree/main/cloud/selfhost) 按钮部署。详细说明见 [cloud/selfhost](cloud/selfhost/README.md)。

## 性能

在一篇 **100 万字**、549 章的混合文档里连续操作 100 次，统计每帧处理耗时：

| 操作 | P50 | P95 |
|---|---:|---:|
| ⌨️ 连续输入 | **5.06 ms** | 5.78 ms |
| ⌫ 连续退格 | **4.99 ms** | 5.55 ms |
| 🖱️ 连续滚动 | **2.08 ms** | 4.14 ms |

120 Hz 屏幕每帧的预算是 8.3 ms，百万字文档下的 P95 也留有余量。

| | |
|---|---|
| macOS 安装包 | 约 18 MB |
| Windows 安装包 | 约 14 MB |
| 运行时 | 无 WebView、无 Electron、无后台服务 |

<sub>Apple M5 Pro / 48 GiB，macOS 26.5，Release 构建。测试方法和复现脚本见 [docs/PERFORMANCE.md](docs/PERFORMANCE.md)。</sub>

## 贡献者

感谢每一位参与 Quiet 的人。欢迎提 issue，目前更推荐 issue 而不是 PR。构建、测试和代码约定见 [CONTRIBUTING.md](CONTRIBUTING.md)。

[![Contributors](https://raw.githubusercontent.com/s1dashu/quiet-md/contributors-assets/docs/images/contributors.svg?v=1)](https://github.com/s1dashu/quiet-md/graphs/contributors)

## 近期更新

- **0.2.17**（12 月 25 日）在桌面端「设置 → 外观 → 窗口布局」开启三栏，同时查看文件夹、笔记摘要和正文，可选择是否包含子文件夹。优化网页多图粘贴、GIF 播放和画板图片刷新，修复 Markdown 表格内容丢失、思源导入链接和子文档排序、Linux 导出 PDF 链接等问题。
- **0.2.16**（12 月 22 日）大文件更快显示正文，长文输入更流畅，打开笔记默认保留当前标签页。
- **0.2.15**（12 月 21 日）：单独复制的图片在别的软件里粘贴就是图片，大照片和网页图片也一样；设了提醒的倒计时到点发系统通知；数据库单元格换行不再重叠；Windows 画板可以输入中文；文件夹卡片的悬停动画恢复。
- **0.2.14**（12 月 20 日）：.html 文件直接预览；文档里可以嵌入另一篇并直接编辑；格式刷；图片放在文档旁的「文档名.assets」里；多光标；PicGo 图床；百万字的文档打字也不卡；Linux 可以导出 PDF 和打印；同步改为按账号鉴权、不再端到端加密，旧版本不受影响。
- **0.2.13**（12 月 18 日）：文档和文件夹可以锁定；打字延迟减半，安装包小了约三分之一；文件夹可以导出为压缩包；同步不再悄悄丢改动；关掉检查更新后不再联网（#771）；新增 `quiet window` 和 `quiet render`。
- **0.2.12**（12 月 14 日）：[TOC] 行显示目录；可以标记阅读位置，退出后回到原处；阿拉伯文等从右到左的文字排版正确；可选算式出结果、平滑光标和打印页码。
- **0.2.11**（12 月 13 日）：macOS 26 / 27 上打开画板不再闪退；Windows 和 Linux 也会弹提醒；拼写检查默认关闭；更新后秒开；文件夹也能置顶。
- **0.2.10**（12 月 11 日）：大文档库开启加密不再从头再来；侧栏排序按钮和「文件夹优先」；从 AI 对话粘贴不再多出空行。
- **0.2.9**（12 月 11 日）：0.2.8 的热修：迁移到加密时被打断的文件夹恢复同步；画框边上的图表不再被裁掉。
- **0.2.8**（12 月 11 日）：用自己的 Cloudflare 账号免费同步；Codex 和 Claude 插件；对齐 Excalidraw 的画板；模板；Linux .deb 包和 Windows 便携版。
- **0.2.7**（12 月 11 日）：Windows 和 Linux 的系统托盘；各平台统一的 Fluent 3D 表情；自己的名字和头像；设置里的更新日志。
- **0.2.6**（12 月 10 日）：文件夹表格视图；属性支持标签、别名和日期；HTML 块和 .mdx 原样保留；表格可以拖动行列。
- **0.2.5**（12 月 9 日）：「设置 › 同步」更简单；冲突集中处理；版本历史写明是谁改的；同步更快。
- **0.2.4**（12 月 9 日）：多标签页和分屏；评论；拼写检查；图片瀑布流；第一次同步快好几倍；Android 测试版。
- **0.2.3**（12 月 5 日）：修复桌面版无法用 Google 登录同步的问题（0.2.2 中登录会失败）。
- **0.2.2**（12 月 5 日）：多端同步（测试版）；Vim 模式；拼音搜索；空闲几乎不占 CPU；Markdown 保留得更忠实。
- **0.2.1**（12 月 1 日）：应用改名为 Quiet；大文档库更省内存；修复 0.2.0 之后大家反馈的问题。
- **0.2.0**（11 月 28 日）：文件夹成为最上层；数据库正式开放；专注、打字机和段落聚焦模式；`quiet` 命令行；参照 shadcn/ui 的新界面。
- **0.1.14**（11 月 22 日）：查找替换支持正则表达式；Obsidian 的 `[[双链]]` 可以点击跳转；新增土耳其语界面，阿拉伯语从右往左排版；可以选择界面和文档字体，清理没有用到的图片和文件；大文档库搜索和批量删除更快。
- **0.1.13**（11 月 17 日）：新增画板，按 Excalidraw 移植，可以插在文档里或直接打开 `.excalidraw` 文件；每篇文档都有版本历史；新增法语和阿拉伯语界面；复制为 Markdown；从网页粘贴的图片存进文档库。
- **0.1.12**（11 月 14 日）：文件可以从访达直接拖进侧栏的文件夹；主页卡片改为连续圆角；新增「在访达中打开」；窗口最小宽度给文档区留足空间。
- **0.1.11**（11 月 13 日）：文档库改为真实文件夹，文件以标题命名，旧文档库自动迁移并留有备份；全新的首次启动，可从 Obsidian 导入；新增日语、西班牙语和韩语界面；Markdown 支持块级公式；启动更快、内存更省。
- **0.1.10**（11 月 10 日）：新建菜单可选择文档类型；宽表格横向滚动；Markdown 表格保存列对齐。
- **0.1.9**（11 月 8 日）：修复 macOS ⌘Q、Windows 窗口按钮和背景色遮挡选区的问题。
- **0.1.8**（11 月 9 日）：本机 Markdown 原地编辑；多级文件夹与拖动、撤销；图片更省内存；实验性 Linux AppImage。
- **0.1.7**（11 月 6 日）：加固多窗口保存和冲突恢复；Markdown 导出保留行内附件。
- **0.1.6**（11 月 6 日）：输入和切换窗口更顺，表格更宽，macOS 快速笔记改为 ⌥ Space；Windows 支持粘贴图片、导出 PDF 和打印。
- **0.1.5**（11 月 5 日）：更名为 Quiet.md；批量管理多篇文档；回收站一键清空。
- **0.1.4**（11 月 5 日）：应用内自动更新，校验签名；所有主题都有深色模式。
- **0.1.3**（11 月 4 日）：macOS 深色模式下侧栏文字清晰可读。
- **0.1.2**（11 月 4 日）：补齐 macOS 标准菜单和快捷键；点 Dock 图标可重新打开窗口。
- **0.1.1**（11 月 3 日）：推出 Windows x64 版。

每个版本的完整说明见 [Releases](https://github.com/s1dashu/quiet-md/releases)。

## 许可

代码使用 [MIT](LICENSE) 许可。第三方代码、字体和素材见 [THIRD_PARTY.md](THIRD_PARTY.md)。

以下内容不在 MIT 范围内，fork 时请替换：

- `assets/icons/` 里的 82 个和 `assets/editor-icons/` 里的 24 个 Nucleo 图标使用 Nucleo 商业授权，请勿单独提取再分发；
- 「Quiet」这个名字和应用图标。

## Star History

<a href="https://www.star-history.com/#s1dashu/quiet-md&type=date">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=s1dashu/quiet-md&type=date&theme=dark" />
    <img alt="Star History Chart" src="https://api.star-history.com/svg?repos=s1dashu/quiet-md&type=date" />
  </picture>
</a>
