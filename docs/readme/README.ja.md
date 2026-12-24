<h1 align="center">Quiet</h1>

<p align="center">
  <b>Quiet — 軽量で美しく、高性能な Rust 製ローカルノート。</b><br>
  <b>人とエージェントが一緒に働くために。</b><br>
  ノートはあなたのコンピューター上のただのファイルです。Rust + GPUI でネイティブに描画し、Quiet のクラウド同期でも自分のサーバーでも同期でき、AI エージェントは <code>quiet</code> コマンドでノートを読み書きできます。無料のオープンソースです。
</p>

<p align="center">
  <b>自分の Cloudflare アカウントで無料同期</b>。クレジットカード不要、ウェブからも接続できます。<a href="../../cloud/selfhost/README.md">ワンクリックでセルフホスト →</a>
</p>

<p align="center">
  <a href="../../README.md">English</a> · <a href="../../README.zh-CN.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文</a> · 日本語 · <a href="README.ko.md">한국어</a> · <a href="README.es.md">Español</a> · <a href="README.fr.md">Français</a>
</p>

<p align="center">
  <a href="https://github.com/s1dashu/quiet-md/releases/latest"><img src="https://img.shields.io/github/v/release/s1dashu/quiet-md?label=release&color=2f6feb" alt="最新リリース"></a>
  <a href="https://github.com/s1dashu/quiet-md/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/s1dashu/quiet-md/ci.yml?branch=main&event=schedule&label=CI" alt="CI のステータス"></a>
  <img src="https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-lightgrey" alt="macOS、Windows、Linux">
  <img src="https://img.shields.io/badge/built%20with-Rust%20%2B%20GPUI-dea584?logo=rust" alt="Rust と GPUI で構築">
  <a href="../../LICENSE"><img src="https://img.shields.io/github/license/s1dashu/quiet-md?color=green" alt="MIT ライセンス"></a>
  <img src="https://img.shields.io/badge/status-beta-orange" alt="ベータ版">
</p>

<p align="center">
  <a href="https://download.quiet.md/latest/quiet-md-macos-arm64.dmg"><img src="../../docs/images/download-macos.svg" height="56" alt="macOS 版をダウンロード"></a>
  &nbsp;
  <a href="https://download.quiet.md/latest/quiet-md-windows-x64-setup.exe"><img src="../../docs/images/download-windows.svg" height="56" alt="Windows 版をダウンロード"></a>
  &nbsp;
  <a href="https://download.quiet.md/latest/quiet-md-x86_64.AppImage"><img src="../../docs/images/download-linux.svg" height="56" alt="Linux 版をダウンロード"></a>
</p>

<p align="center">
  <a href="https://quiet.md/?lang=en"><b>Web サイト</b></a> ·
  <a href="#ダウンロード"><b>ダウンロード</b></a> ·
  <a href="#機能">機能</a> ·
  <a href="#パフォーマンス">パフォーマンス</a> ·
  <a href="../../CONTRIBUTING.md">コントリビュート</a>
</p>

<p align="center">
  <img src="../../docs/images/readme-home.webp" width="100%" alt="ドット絵の草原を背景にした Quiet。左のサイドバーにフォルダが並び、最上位フォルダのページでは各フォルダが画像入りのノートカードの束として表示されています。">
</p>

> [!NOTE]
> Quiet は**ベータ版**で、急速に変化しています。バグを見つけたり、アイデアがあったりしたら、[issue を作成](https://github.com/s1dashu/quiet-md/issues)してください。現在、PR のレビューに割ける時間が限られているため、プルリクエストよりも issue をおすすめします。

## Quiet を選ぶ理由

**📁 ノートはただのファイル。** アカウントは不要です。同期をオンにしない限り、既定ではネットワークに何も送りません（任意のアップデート確認、アプリとコマンドラインツール `quiet` が 1 日 1 回送る匿名の使用回数（アプリを開いた回数などの回数だけに、バージョン、OS、CPU アーキテクチャ、ランダムな ID を添えて送ります。「設定 › ネットワークとプライバシー › 匿名の使用状況統計」でオフにできます）、Quiet がエラーで終了した後の次回起動時に送るクラッシュレポート（エラーの場所、バージョン、OS だけで、書類の内容は含みません。「設定 › ネットワークとプライバシー › クラッシュレポートを送信」でオフにできます）、ホワイトボードで初めて中国語・日本語・韓国語の手書きフォントが必要になったとき、またはダウンロード可能なドキュメントフォントを選んだときのフォントのダウンロードを除く）。サイドバーのフォルダはどれもディスク上の本物のフォルダで、ノートはそれぞれタイトル名のファイルです。Markdown は `.md`、リッチなドキュメントは `.xml`。iCloud でも Git でも、好きな方法で同期できます。Quiet を使わなくなっても、ファイルはそのまま残ります。

**⚡ ネイティブで、速い。** インターフェース全体を Rust と [GPUI](https://www.gpui.rs/) が GPU で描画します。Electron も WebView も使いません。100 万文字のノートでも、入力は 1 フレームあたり約 5 ms。120 Hz のディスプレイが 1 フレームに使える時間は 8.3 ms です。

**✍️ 書くことと描くことを、ひとつの場所で。** `#`、`-`、`[]`、`>` と打てば Markdown がその場で整います。言葉で足りないときは、ノートにそのままホワイトボードを置けます。リッチなノートは Feishu（Lark）の DocxXML 形式で保存されるので、Feishu や Web ページから貼り付けても構造が保たれます。

## 機能

### 書く

<p align="center">
  <img src="../../docs/images/readme-write.webp" width="100%" alt="Quiet で開いた長いノート。見出し、インラインの数式、イオン濃度の表があります。">
</p>

見出し、リスト、ToDo、引用、コールアウト、段組み、セル結合できる表、シンタックスハイライト付きのコード、LaTeX 数式、画像、ファイル、カバー。書きながら Markdown のショートカットが使え、それ以外は `/` メニューにあります。別のノートをメンションするとリンクになり、相手のノートにはバックリンクが表示されます。データベースは単一選択、日付、数値、数式、ルックアップ、リンクなどのフィールドで記録を管理し、ビューで絞り込み・並べ替え・グループ化ができます。「メモ」列のセルはそれぞれ本物のノートです。「…」メニューには集中モードとタイプライターモードがあり、⌘⇧F で段落フォーカスをオンにでき、「表示」›「拡大」は本文だけを大きくします。

### 描く

<p align="center">
  <img src="../../docs/images/readme-board.webp" width="100%" alt="Quiet のボード。画像や地図が手書きのラベル、ボックス、つながった矢印とともに並んでいます。">
</p>

ボードは Excalidraw から移植したホワイトボードです。図形、つながったままの矢印、フリーハンド、テキスト、付箋、フレーム、画像。ノートの中に置くことも、excalidraw.com で開ける `.excalidraw` ファイルとして保存することもできます。トラックパッドのピンチでズームでき、10,000 個の図形があってもなめらかに動きます。

### 本物のフォルダで整理する

サイドバーはトップレベルのフォルダごとにまとまります。フォルダを開くと、そのページにサブフォルダが中身の見える紙の束として並び、リスト表示では好きな列で並べ替えられます。コンピューター上のどのフォルダも「フォルダを追加」でその場のまま使えます。ノートをフォルダの上でしばらく止めるとフォルダが開き、フォルダの中にさらにフォルダを入れられます。ページやフォルダは別のトップレベルフォルダへも移動でき、移動はいつでも取り消せます。ノートはサイドバーの一番上にピン留めでき、検索アイコンか `⌘ J` ですべてのタイトルと本文を検索、ノート内では検索と置換ができ、正規表現も使えます。削除したノートはまずゴミ箱へ入り、何日残すかは自分で決められます。単独で開いた Markdown ファイルは新しいタブで開き、その場で編集できます。

### ノートを連れてくる

「他のアプリから読み込む…」（「ファイル」メニュー）は、このコンピュータにある Obsidian、Logseq、iA Writer、Typora のライブラリと SiYuan のワークスペースを探してコピーします。元のファイルには手を触れません。Obsidian の `[[ウィキリンク]]` もそのまま使え、クリックするとリンク先のノートが開きます。あとからでも、Markdown ファイルやフォルダをフォルダのページに、あるいはサイドバーのフォルダに直接ドラッグできます。ノートは Markdown や PDF に書き出すことも、そのまま印刷することもできます。

### ほかにも

- **バージョン履歴**：ノートは保存のたびにスナップショットを残します（既定で 20 件、最大 30 件）。開くと変更箇所がその場でわかり、ワンクリックで復元でき、名前も付けられます。
- **クイックノート**：macOS では、グローバルショートカット（既定は `⌥ Space`）でどのアプリの上にも小さなノートウィンドウを開けます。
- **見た目**：Craft、Feishu、Notion、Obsidian の 4 つの組み込みスタイルに、それぞれダークモード付き。CSS で自作もできます（[docs/THEMES.md](../../docs/THEMES.md)）。インターフェースとドキュメントのフォントも選べます。
- **キー**：`⌘ /` ですべてのショートカットを表示でき、どれでも割り当てを変えたり消したりできます。Windows と Linux では ⌘ の代わりに Ctrl、⌥ の代わりに Alt を使います。
- **コマンドラインとエージェント**：アプリに同梱のコマンドラインツール `quiet` で、Claude Code や Codex などの AI エージェントがアプリと同じエンジンでライブラリを読み書きできます。「設定 › エージェント」にはエージェントに渡す一文があり、エージェントが自分でセットアップします。macOS ではコマンドラインツールをワンクリックでインストールできます。詳しくは[英語版 README](../../README.md#work-with-agents) へ。
- **Codex と Claude で Quiet を使う**：Quiet プラグイン（`codex plugin marketplace add s1dashu/quiet-md`、Claude Code は `claude plugin marketplace add s1dashu/quiet-md`）を入れると、Quiet そのものが Codex の会話のサイドパネルで開き、デスクトップ版と同じファイルを編集します。文書、データテーブル、ボードをその場で編集でき、文章や表の行、ボードの図形を選んで「Codex に聞く」を押すと、場所付きの引用が入力欄に入ります。詳しくは [integrations/codex](../../integrations/codex/README.md)。
- **言語**：英語、簡体字中国語、繁体字中国語、日本語、韓国語、スペイン語、フランス語、アラビア語、トルコ語。アラビア語は文字がつながり、右から左に表示されます。
- **お掃除**：「設定 › 同期」の各フォルダの ⋯ メニューで、どのノートにも使われなくなった画像やファイルを見つけ、確認してから移動します。
- **アップデート**：新しいバージョンは署名を検証したうえでアプリ内からインストールされます。自動確認はオフにできます。

## ロードマップ

- [x] リッチなドキュメント：見出し、リスト、コールアウト、表、段組み、コード、数式、画像、ファイル
- [x] Markdown ファイルを、その場で開いてそのまま編集
- [x] ボード：手描き風の図やスケッチを、ノートの中にも単独でも
- [x] どのフォルダもその場のまま開き、サイドバーに並べて表示
- [x] Obsidian、Logseq、SiYuan（データベースはデータテーブルに）、Typora、iA Writer、任意の Markdown フォルダからの読み込み
- [x] 執筆モード：集中モード、タイプライターモード、段落フォーカス
- [x] テーマ、ダークモード、9 つの言語
- [x] AI エージェント向けの `quiet` CLI とスキル
- [ ] データベース（進行中）
- [ ] Mermaid 図（進行中）
- [ ] モバイル対応：iPhone、iPad、Android（進行中）
- [ ] デバイス間の同期（進行中）
- [x] ドキュメントのプロパティ
- [ ] Web クリッパー

## ダウンロード

<p align="center">
  <a href="https://download.quiet.md/latest/quiet-md-macos-arm64.dmg"><img src="../../docs/images/download-macos.svg" height="56" alt="macOS 版をダウンロード"></a>
  &nbsp;
  <a href="https://download.quiet.md/latest/quiet-md-windows-x64-setup.exe"><img src="../../docs/images/download-windows.svg" height="56" alt="Windows 版をダウンロード"></a>
  &nbsp;
  <a href="https://download.quiet.md/latest/quiet-md-x86_64.AppImage"><img src="../../docs/images/download-linux.svg" height="56" alt="Linux 版をダウンロード"></a>
</p>

| プラットフォーム | パッケージ | 要件 |
|---|---|---|
| **macOS**（Apple シリコン） | [quiet-md-macos-arm64.dmg](https://download.quiet.md/latest/quiet-md-macos-arm64.dmg) | macOS 13 以降 |
| **Windows**（x64） | [quiet-md-windows-x64-setup.exe](https://download.quiet.md/latest/quiet-md-windows-x64-setup.exe) | Windows 10 バージョン 1809 以降 |
| **Windows**（x64、ポータブル版） | [quiet-md-windows-x64-portable.zip](https://download.quiet.md/latest/quiet-md-windows-x64-portable.zip) | Windows 10 バージョン 1809 以降 |
| **Linux**（x86_64、試験的） | [quiet-md-x86_64.AppImage](https://download.quiet.md/latest/quiet-md-x86_64.AppImage) | glibc 2.35 以降（Ubuntu 22.04 以降） |
| **Linux**（x86_64、試験的） | [quiet-md_amd64.deb](https://download.quiet.md/latest/quiet-md_amd64.deb) | Debian/Ubuntu x86_64 |
| **macOS**（Intel） | [quiet-md-macos-x86_64.dmg](https://download.quiet.md/latest/quiet-md-macos-x86_64.dmg) | macOS 13 以降 |

- **macOS**: `.dmg` を開き、Quiet を隣の「アプリケーション」へのショートカットにドラッグして、アプリケーションフォルダーから開きます。アプリとディスクイメージは Apple によって署名・公証されています。Releases ページの `.zip` は同じアプリで、アプリ内アップデートがダウンロードするものです。Homebrew でもインストールできます：`brew install --cask quiet-md`（`quiet` も PATH に入ります）。
- **Windows**: インストーラーを実行します。デフォルトでは現在のユーザーだけにインストールされ、アンインストールしてもノートが削除されることはありません。初回の起動時に SmartScreen が表示された場合は、**詳細情報 → 実行** をクリックしてください。
- **Windows ポータブル版**: ZIP を展開すれば、インストールせずに使えます。設定、ログ、キャッシュ、クラウド同期のサインインはプログラムの隣の `data` フォルダーに保存されるので、フォルダーごと USB ドライブや別のパソコンに持ち運べます（サインインも入っているので、人に渡す前にサインアウトしてください）。ライブラリは選んだフォルダーのままです。自動では更新されないので、新しい ZIP を上書きで展開してください。
- **Linux**（試験的）: `chmod +x quiet-md-*.AppImage` を実行してから起動します。FUSE がない場合は `--appimage-extract-and-run` を付けてください。AppImage 0.1.10 以降はアプリ内更新に対応します。以前の Linux 版からは一度手動でインストールしてください。現在の対話的なテストは Wayland 上の Omarchy のみです。詳しくは [Linux の説明](../../CONTRIBUTING.md#linux-experimental)を参照してください。
- **Linux .deb**（Debian、Ubuntu）: `sudo apt install ./quiet-md_*_amd64.deb` でインストールします。`quiet` コマンドラインツールも入っています。アプリ内では更新されないので、新しい .deb を上書きでインストールしてください。アプリ内更新を使うなら AppImage を選んでください。
- **Arch Linux**: [最新リリース](https://github.com/s1dashu/quiet-md/releases/latest)から `quiet-md-bin-*-x86_64.pkg.tar.zst` をダウンロードし、`sudo pacman -U ./quiet-md-bin-*-x86_64.pkg.tar.zst` でインストールします。`quiet` コマンドラインツールも入っています。アプリ内では更新されないので、新しいリリースのパッケージを同じ方法でインストールしてください。AUR の `quiet-md-bin` は古いままです（AUR の新規登録が停止中のため、再開後に引き継ぎます）。

[quiet.md](https://quiet.md/?lang=en) からもダウンロードできます。すべてのリリースとその SHA-256 チェックサムは [GitHub Releases](https://github.com/s1dashu/quiet-md/releases) にあります。

初回起動では、書類フォルダの **Quiet Notes** フォルダ（以前のバージョンが作った `Quiet.md` フォルダがあればそれ）がそのまま開き、**Getting started** ガイドが入っています。主な機能を 10 分で紹介するツアーです。既存のノートが上書きされることはありません。ほかのフォルダの追加や他のアプリからの読み込みは、いつでも「ファイル」メニューからできます。

## 自分のサーバで同期する

Quiet アカウントを使いたくない場合は、Quiet の同期サービスを自分の Cloudflare アカウントにデプロイできます。無料プランで足ります。Quiet アカウントも Google ログインも要らず、ファイルは自分のアカウントだけを通ります。

1. パソコンの Quiet で「設定 › 同期 › **自分のサーバ** › Cloudflare にデプロイ」を開きます。「Cloudflare を開く」を押すと、必要な権限が入力済みの API トークン作成ページが開きます。トークンを貼り付けて「デプロイ」を押すと、20 秒ほどでこのパソコンがつながります。
2. 別のパソコンでは、このパソコンで「デバイスを追加」を押し、そのリンクを同じページに貼り付けます。

中国本土で使う場合は `workers.dev` にアクセスできないため、デプロイ時に Cloudflare で管理しているドメインのホスト名を入力してください。コマンドラインでは `quiet sync deploy --token-stdin < token.txt` のあとに `quiet sync pair` を実行します。[Deploy to Cloudflare](https://deploy.workers.cloudflare.com/?url=https://github.com/s1dashu/quiet-md/tree/main/cloud/selfhost) ボタンからもデプロイできます。詳しくは [cloud/selfhost](../../cloud/selfhost/README.md) を見てください。

## パフォーマンス

**100 万文字**、549 章の混在したドキュメントで、100 回連続して操作したときのフレームの処理時間：

| 操作 | P50 | P95 |
|---|---:|---:|
| ⌨️ 入力 | **5.06 ms** | 5.78 ms |
| ⌫ Backspace | **4.99 ms** | 5.55 ms |
| 🖱️ スクロール | **2.08 ms** | 4.14 ms |

120 Hz のディスプレイでは、1 フレームに 8.3 ms が与えられます。100 万文字のドキュメントの P95 でも、まだ余裕があります。

| | |
|---|---|
| macOS 版のダウンロード | 約 18 MB |
| Windows 版のインストーラー | 約 14 MB |
| ランタイム | WebView なし、Electron なし、バックグラウンドサービスなし |

<sub>Apple M5 Pro / 48 GiB、macOS 26.5、リリースビルド。測定方法と再現用のスクリプト：[docs/PERFORMANCE.md](../../docs/PERFORMANCE.md)。</sub>

## コントリビューター

Quiet の開発に協力してくださったすべての方に感謝します。issue を歓迎します。現在はプルリクエストよりも issue をおすすめしています。ビルド、テスト、コードの規約については [CONTRIBUTING.md](../../CONTRIBUTING.md) をご覧ください。

[![コントリビューター](https://raw.githubusercontent.com/s1dashu/quiet-md/contributors-assets/docs/images/contributors.svg?v=1)](https://github.com/s1dashu/quiet-md/graphs/contributors)

## 最近の更新

- **0.2.17**（12 月 25 日）デスクトップ版の「設定 → 外観 → ウインドウのレイアウト」で「3 カラム」を選ぶと、フォルダ、ノートの一覧、本文を並べて表示できます。Web 画像の貼り付け、GIF の再生、ボードの画像更新、Markdown の表、SiYuan からのリンクと子文書の並び順の取り込み、Linux での PDF リンクを改善しました。
- **0.2.16**（12 月 22 日）大きなファイルの表示と入力がスムーズになり、ノートは既定で新しいタブに開きます。
- **0.2.15**（12 月 21 日）: 単独でコピーした画像は、大きな写真や Web の画像でも他のアプリに画像として貼り付け可能に。通知を設定したカウントダウンは終了時にシステム通知。データベースのセル内の改行が重ならない。Windows でボードのテキストに中国語を入力可能に。フォルダーのカードのホバーアニメーションが復活。
- **0.2.14**（12 月 20 日）: .html ファイルをそのままプレビュー。別のドキュメントを埋め込んでその場で編集。書式のコピー。画像はドキュメントの横の「名前.assets」フォルダーに。マルチカーソル。PicGo で画像をアップロード。100 万字のドキュメントでも入力が軽快。Linux で PDF 書き出しと印刷。同期はエンドツーエンド暗号化をやめてアカウント認証に（古いバージョンには影響なし）。
- **0.2.13**（12 月 18 日）: ドキュメントとフォルダーをロックできる。入力の遅延が半分に、パッケージは約 3 分の 1 小さく。フォルダーを zip で書き出し。同期で編集が黙って失われない。アップデートの確認をオフにすると Quiet は通信しない（#771）。`quiet window` と `quiet render`。
- **0.2.12**（12 月 14 日）: [TOC] の行に目次。読んでいる位置をマークでき、前回の続きから開く。右から左の文字を正しくレイアウト。計算結果、なめらかなカーソル、ページ番号をオプションで。
- **0.2.11**（12 月 13 日）: macOS 26 / 27 でボードを開いても落ちない。Windows と Linux でもリマインダーが届く。スペルチェックは既定でオフ。「再起動して更新」がすぐ開く。フォルダーもピン留めできる。
- **0.2.10**（12 月 11 日）: 大きなライブラリの暗号化がやり直しにならない。並べ替えボタンと「フォルダーを先に」。AI チャットから貼り付けても余分な空行が入らない。
- **0.2.9**（12 月 11 日）: 0.2.8 の修正版。暗号化への移行が中断されたフォルダーが再び同期。フレームの端にあるボードのグラフが切れない。
- **0.2.8**（12 月 11 日）: 自分の Cloudflare アカウントで無料同期。Codex と Claude のプラグイン。Excalidraw に揃えたボード。テンプレート。Linux の .deb と Windows のポータブル版。
- **0.2.7**（12 月 11 日）: Windows と Linux のシステムトレイ。すべてのデスクトップで Fluent 3D 絵文字。自分の名前と写真。設定で見られる変更履歴。
- **0.2.6**（12 月 10 日）: フォルダーの表ビュー。プロパティにタグ、エイリアス、日付。HTML ブロックと .mdx をそのまま保持。表の行と列をドラッグ。
- **0.2.5**（12 月 9 日）: 設定 › 同期がシンプルに。競合を一か所で解決。変更ごとに誰が行ったかがわかるバージョン履歴。より速い同期。
- **0.2.4**（12 月 9 日）: タブと分割表示。コメント。スペルチェック。画像のマソンリー表示。初回の同期がずっと速く。Android ベータ版。
- **0.2.3**（12 月 5 日）: デスクトップ版で Google アカウントによる同期のサインインができなかった問題（0.2.2）を修正。
- **0.2.2**（12 月 5 日）: デバイス間の同期（ベータ）。Vim モード。ピンイン検索。アイドル時の CPU 使用はほぼゼロ。Markdown をずっと忠実に保持。
- **0.2.1**（12 月 1 日）: アプリの名前が Quiet に。大きなライブラリでのメモリー使用量が大きく減少。0.2.0 以降に寄せられた問題を修正。
- **0.2.0**（11 月 28 日）: フォルダーが最上位に。誰でも使えるデータベース。集中・タイプライター・段落フォーカスのモード。`quiet` コマンドライン。shadcn/ui に倣った新しいインターフェース。
- **0.1.14**（11 月 22 日）: 正規表現による検索と置換、Obsidian の `[[ウィキリンク]]` からノートを開く、トルコ語と右から左に表示するアラビア語のインターフェース、インターフェースと書類のフォントの選択、使われていない画像とファイルの整理、大きなライブラリでの検索とまとめて削除の高速化。
- **0.1.13**（11 月 17 日）: ボード（Excalidraw から移植したホワイトボード）をノートの中でも `.excalidraw` ファイルとしても。すべてのノートにバージョン履歴、フランス語とアラビア語のインターフェース、Markdown としてコピー、Web から貼り付けた画像はライブラリに保存。
- **0.1.12**（11 月 14 日）: Finder からサイドバーのフォルダーへ直接ドラッグ、ホームのカードを連続曲線の角に、「Finder で開く」、ノートの領域を確保するウインドウの最小幅。
- **0.1.11**（11 月 13 日）: ライブラリがタイトル名のファイルを持つ本物のフォルダーに（バックアップを取って自動移行）、Obsidian からの読み込みを備えた新しい初回起動、日本語・スペイン語・韓国語のインターフェース、Markdown のディスプレイ数式、より速い起動と少ないメモリー使用量。
- **0.1.10**（11 月 10 日）: 「新規」メニューで書類の種類を選択、幅の広い表の横スクロール、Markdown の列揃えの保持。
- **0.1.9**（11 月 8 日）: macOS の Cmd+Q、Windows のウインドウボタン、ハイライトで選択範囲が見えない問題を修正。
- **0.1.8**（11 月 9 日）: ローカル Markdown ファイルをその場で編集、ドラッグと取り消しに対応した階層フォルダー、画像のメモリー削減、実験的な Linux AppImage。
- **0.1.7**（11 月 6 日）: より安全な複数ウインドウでの保存と競合からの復元、Markdown エクスポートでのインライン添付ファイルの保持。
- **0.1.6**（11 月 6 日）: より滑らかな入力とウインドウ切り替え、より広い表、macOS では ⌥ Space でクイックノート、Windows で画像の貼り付け・PDF エクスポート・印刷。
- **0.1.5**（11 月 5 日）: 名前を Quiet.md に変更、複数の書類をまとめて管理、ゴミ箱をワンステップで空に。
- **0.1.4**（11 月 5 日）: 署名で検証されるアプリ内アップデート、すべてのテーマにダークモード。
- **0.1.3**（11 月 4 日）: macOS のダークモードでもサイドバーの文字が読みやすく。
- **0.1.2**（11 月 4 日）: macOS 標準のメニューとショートカット、Dock アイコンでウインドウを再び開く。
- **0.1.1**（11 月 3 日）: 初の Windows x64 リリース。

各バージョンの詳しいリリースノートは [Releases](https://github.com/s1dashu/quiet-md/releases) にあります。

## ライセンス

コードは [MIT](../../LICENSE) のもとでライセンスされています。サードパーティーのコード、フォント、アセットは [THIRD_PARTY.md](../../THIRD_PARTY.md) に記載しています。

次のものは MIT ライセンスの対象外で、フォークでは置き換える必要があります。

- `assets/icons/` の 82 個と `assets/editor-icons/` の 24 個の Nucleo アイコンは、Nucleo の商用ライセンスのもとにあります。単独で取り出したり再配布したりしないでください。
- 「Quiet」という名前と、アプリのアイコン。

## Star History

<a href="https://www.star-history.com/#s1dashu/quiet-md&type=date">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=s1dashu/quiet-md&type=date&theme=dark" />
    <img alt="Star History Chart" src="https://api.star-history.com/svg?repos=s1dashu/quiet-md&type=date" />
  </picture>
</a>
