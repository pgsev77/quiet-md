# Architecture

Quiet is a single-process GPUI application with roughly 90,000 lines of Rust, including roughly 26,000 for whiteboards. A document is a tree of blocks in memory (`model.rs`) and a DocxXML file on disk (`docxml.rs`). The editor renders the tree as a virtualized list.

The Cargo workspace contains three crates:

- **`crates/core` (`fdl_core`, about 36,000 lines, including 20,000 for whiteboards)** contains the document model, DocxXML, editing and undo, the on-disk library, Markdown and HTML import, Markdown export, and whiteboard models and algorithms. It builds and tests independently of GPUI with `cargo test -p fdl_core`. The fuzzer lives here too.
- **The root crate (`quiet_md`)** owns windows, views, rendering, menus and overlays. `main.rs` re-exports the core modules at the crate root, and `editor/mod.rs` re-exports `editor::core` and `editor::table_ops`. The application can therefore use paths such as `crate::model` and `super::core`.
- **`crates/cli` (`quiet_cli`, the `quiet` binary)** is the library from the command line, for people and agents. Each command is one operation of `Session` (`session.rs`) with JSON in and out: documents and blocks there, 数据库 rows in `tables.rs`, boards in `boards.rs`, versions, the trash and import in `library.rs`. `quiet run` gives the same operations to a JavaScript script in an embedded QuickJS (`js.rs`, `prelude.js`) with no files or network; `quiet mcp` (`mcp.rs`) serves them as two MCP tools. Changes stay in memory until the command or script ends, then are written in one commit through `Store` (its write lock, versions and link rewriting); a file changed on disk in the meantime stops the commit. Edits go through `editor::Core`, as in the app. Block refs carry a fingerprint of the block (`#3~k7f2`) so a ref from an earlier read finds its block or fails. The agent skill lives at the top of the repository in `skills/quiet-md/` (installed with `npx skills add s1dashu/quiet-md`); its `references/guide.md` is compiled in and printed by `quiet guide`; `help.rs` holds each command's help. See [the CLI design](design/CLI.md).
- **`crates/pdf` (`quiet_pdf`)** reads PDF files: opening with a password, page sizes, rendering any region of a page at any scale, text with positions (selection, search), the outline, links, existing annotations, and a highlight added by incremental update. It depends on neither GPUI nor core, and nothing of its engine (hayro; its renderer ported into `src/raster/`) shows in its API, so the engine can be replaced. PDF is untrusted input: a call is bounded by `Limits` (pixel caps checked before allocating, a drawing budget, a deadline, cancelling), an engine panic comes back as an error, and on the desktop `worker::Client` runs the same calls in the `quiet-pdf-worker` process, whose heap is capped and which is killed past a deadline. Not a default member: `cargo test -p quiet_pdf`.

Dependencies flow from the application and the CLI to core. Within the workspace, core may reference only core modules.

```text
main.rs — window
  └─ app.rs — Workspace (window root view)
       ├─ store.rs — library directories and .quiet/meta/ (see FORMAT.md) [core]
       ├─ meta.rs — FORMAT 5/6: metadata, deletions and hand order split by device, merged field by field [core]
       ├─ sidebar / folder_page / search / trash / tree / docmenu / docinfo / modes
       └─ editor::Editor (view.rs) — open document
            └─ editor::Core (core.rs) — document, selection and undo stack [core]
```

## Layers

| Layer | Files | Responsibility |
|---|---|---|
| Model | `model.rs` | Plain data: `Document`, `Block`, `BlockKind`, `RichText` (text and style runs), and `Inline { kind, xml }`. `BlockKind::nests()` controls nesting. |
| Format | `docxml.rs` | Converts between DocxXML and `Document`. Keeps unknown elements as `Raw`, retains inline XML, parses its type once on read and produces stable output. See FORMAT.md. |
| Editing engine | `editor/core.rs`, `editor/table_ops.rs` | Typing, deletion, merging, indentation, conversion, dragging, tables, folding, inline objects and undo. Lives in `fdl_core` for unit testing and fuzzing without GPUI. |
| Editor view | `editor/view.rs` and other `editor/*` modules | Translates keyboard and pointer events into Core calls and handles overlays, menus and block interactions. |
| Rendering | `editor/render.rs`, `editor/text.rs` | Reads blocks and creates GPUI elements. `text.rs` draws rich text. |
| Application | `app.rs` and `src/app/` (the shell); the other top-level modules (the features) | The shell is the window: its panes, tabs and open page, and the library session. Each feature (the sidebar, folder pages, search, trash, history, import and export, printing…) holds its own state and asks the shell for what only the window does (see Layering). Disk I/O goes through `Store`. |

## Layering

Code is arranged in layers, and a module uses only the layers below it (and its own). `tools/dsm/dsm.py` draws the dependency structure matrix of the top-level modules (`crate::x` and `fdl_core::x`, tests left out), grouped as below and listed from the bottom up:

| Layer | Modules |
|---|---|
| Core: foundations | `time`, `lang`, `paths`, `vfs`, `disk` (atomic writes, files still only in iCloud), `app_dirs` (Quiet's own folders, `local_data_dir`), `proxy` (the route out: the environment's, Settings' or the system's proxy), `device` (this computer), `journal`, `hash`, `order_key`, `file_ids`, `provenance`, `emoji`, `natural`, `highlight` (code blocks' tokens)… |
| Core: entities | `model` (the document, its 评论 threads too), `doc_kind` (what a file holds, by its name), `feishu_link` (what a folder and its pages keep of their 飞书 connection), `table_model` (a 数据表's data), `board_model` (a 画板's), `object_model` (the objects sync and history store), `library_paths` (where things are in a library folder), `app_settings` (this computer's 应用级设置: where they're kept, which library a run opens, `Settings`, `FolderLook`, `PageWidth`; below the store, which re-exports them, so the preferences, shortcuts and themes don't reach it), `comments`, `props`, `block_ref`, `app_url`… |
| Core: the board engine | `board` |
| Core: formats, bytes ⇄ model | `markdown`, `docxml`, `comment_sidecar`, `whiteboard`, `paste`, `diff`, `merge` (three-way merge of documents)… |
| Core: engines, side by side | `editor` (with `editor::find`), `table` |
| Core: the library on disk | `store` (with its parts in `store/`), `search` (the library's search: terms, filters, hits), `objects`, `writers`, `meta`, `pins`, `shown`, `library_files`, `links` (links to files), `merge_file`, `conflict_record`, `zip_export`, `siyuan`, `clip_html`… |
| Core: sync and history | `remote`, `sync_base`, `history_ops`, `git_export`, `mirror`… |
| Core: the door | `api`: what the CLI and the web build use, by use case (`api::library`, `doc`, `session`, `table`, `board`, `convert`, `sync`, `render`, `util`). It names each item it lets through, never a whole module of the core, and nothing outside the core reaches past it: `crates/cli/tests/api_only.rs` checks both, for the CLI and `crates/web-sync`. |
| App: the bottom | `l10n` (the language and its strings), `prefs` (preferences), `shell` (the window's commands and shared words), `platform`, `assets`, `urls` (what a link is and how it opens), `pictures` (decoding images), `clipboard`, `bidi`, `agent_context`, `local_files`… |
| App: the design system | `design` (with its settings rows, tooltips and interface text), `ui`, `editor_ui`, `theme`, `themes`, `input`, `fonts`, `rich_text`… |
| App: data | `shared_store` (the library the windows share), `page_order` (how pages sort, the same in folder pages and the sidebar) |
| App: views, from the bottom up | the board, the editor view, the data table and the folder table |
| App: features, side by side | files (import, export), the sidebar and folders, sync, phone and web, the agent panel |
| App: the shell | `app` (`Workspace`, its parts in `src/app/`), `main`, `web`, `settings`, `update`, `tray`, `reminders`, `releases`, `changelog`… |

A use pointing up a layer (red in the matrix), or across between engines side by side, makes a cycle: change one module and the others in it may need changing too. The core has none: no use up a layer and no cycle between its modules, layer or not (`largest_cycle_core` is 1). Where a module must hear from one above it in the same layer, it takes a hook the upper one sets: `writers::on_flush`, which `objects::enable` sets so that the folder's history hears of each batch of writes. A feature that needs the window to do something sends it a command (an action in `shell.rs`, or an event the shell subscribes to); it doesn't call `Workspace`. A preference change reaches the window through `prefs::on_apply`, which the shell registers (`settings::install`).

Each feature owns its state and talks to the shell only that way. Where it must ask the window for something, it declares what it needs and the shell answers, set once at the start (`main.rs`, `start`): `cloud::on_ask` (`cloud::Ask`, answered by `app::cloud::answer`), `editor::HOST` and `table::notes::HOST` (`Workspace::host_views`), `update::HOST` (`app::update::host`), `tray::HANDLE`, `cloud::SYNCED`, `external_link::on_follow`, `history::CloudReads`, `prefs::Looks`. Where phone, web and desktop differ, a feature asks `platform` rather than testing the target itself, where it can.

### The shell and the features

The window is `Workspace` (`app.rs`). `impl Workspace` is written only in the shell's own files, listed in `tools/dsm/dsm.py` as `SHELL_FILES` and `src/app/session/`; `--check` counts a block anywhere else (`workspace_impls_in_features`, a ceiling at none that no baseline lifts) and any module outside the shell that names `app::Workspace` (`workspace_outside_shell`). The shell does what only the window can:

- putting the window together and laying it out: the sidebar sliding in and out (`app/sidebar_slide.rs`), the panes and tabs (`app/tabs.rs`, swapping each tab's state in and out), the open page and its header (`app/page.rs`), keyboard regions and focus (`app/regions.rs`, `app/focus.rs`), zoom, 置顶, reopening where it was (`app/restore.rs`), its confirmation dialog (`app/confirm.rs`), the quick-note windows (`app/quick_note.rs`), a phone's folder pages (`app/phone.rs`: the rows and cards it is given, what its buttons and gestures ask; the gestures, the drawer and the drawing are `phone`'s and `phone_nav`'s), following preferences and switching to 设置 (`app/settings.rs`), what only the window does with a page's versions (`app/versions.rs`);
- the library session (`app/session.rs`, `src/app/session/`): the rows every window shares (`Entries`) and the changes the window makes to the library itself, made and followed in one place: making, moving, renaming and deleting pages and folders and their 撤销, bringing files in, adding and removing top-level folders, writing the open page first (`Ask::WhenSaved`);
- answering what the features ask.

Every window's root is GPUI Kit's `Root` over its view (`design::kit::open`), so a window is found as the shell's through four helpers, never by downcasting its root: `app::Win` (a window showing a `Workspace`: `Win::of`, its `entity`), `app::workspaces` (every such window), `app::ws_in` (the `Workspace` under a root view) and `app::open_workspace` (a new one). They read which view a window shows from what `kit::open` recorded, as a window can't be read while it is being updated (a click in it asking for its own `Workspace`). The places that used to downcast a window's root (75 of them) all go through these; a downcast to `Workspace` finds nothing under `Root`, and `tools/dsm` counts one anywhere (`root_downcasts`, held at none).

The library session is part of the shell, not an entity of its own: it is the window's hold on the library it has open, and every change it makes moves the window too (the rows, the open page, its tabs, 撤销). As an entity, each feature's request would go through the window and on to it, twice for the same thing, and it would gain nothing in the layering, as the shell is already above every feature.

A feature (the sidebar's tree, a folder's page, search, the trash, 版本历史, the document menu, 设置's pages, cloud sync's interface…) is a top-level module of its own, in one of two shapes:

- **an entity** holding its state (`sidebar_tree::Sidebar`, `folder_page::FolderPage`, `search::SearchDialog`, `trash::TrashPage`, `history::Versions`, `settings::view::SettingsView`, `sidebar_batch::Batch`…), which the window keeps, draws and reads through `read` / `update`, and which asks it through an event (`shell::Ask`, or its own, such as `SearchAsk`);
- **functions** that draw from a snapshot the window reads when drawing, their rows asking through the feature's own `Act` (`docmenu::{Shown, Act, menu, sheet}`, `folder_tops::{Menu, Act, menu}`, `history::{drawer, Act}`, `sidebar_tree::{row_menu, footer}`); the shell answers in one method (`doc_act`, `tops_act`, `history_act`…). What the window shows of the library, such as the rows, is handed in as a parameter when drawn (`&Entries`), never held by the feature.

The conventions for asking:

- `Act` is a feature's own enum of what its rows and buttons ask, one variant per thing the window does, carrying the ids it needs (never a `Workspace` or a callback). The feature takes `OnAct = Rc<dyn Fn(Act, &mut Window, &mut App)>` and wires each control with a small `ask(to, Act::…)`; the shell builds `to` from its own weak handle and answers in one `*_act` method, closing the menu where the original did.
- `shell::Ask` is the window's shared vocabulary, for what more than one feature asks (open a page, show a toast, change the library through `Ask::WhenSaved`); an entity emits it as an event (`EventEmitter<Ask>`), a function sends it with `shell::ask`.
- A snapshot (`docmenu::Shown`, `folder_tops::Menu`) is plain data the window reads when drawing, rebuilt each frame; a part only something above the feature can draw (cloud sync's rows in a folder's menu) is handed in as built elements.
- A hook is a `fn` pointer or a small struct of them, set once at the start, for what a feature reads from above (`history::CloudReads`, `prefs::Looks`); without one (in tests) the feature behaves as if that part weren't there.

A feature drawn by a function and not answered by an `Act` (a menu row, a toast's button) asks through `shell::ask` (`shell::Ask`); a change it makes to the library goes through `Ask::WhenSaved`, which runs it once the open page is written and follows what it returns (`shell::Changed`: the rows listed again, the page it made opened, its files kept for 撤销).

A refactor may leave the code in between for a while; such a place says so with `// 过渡: …` and what it waits for. `--check` counts them (`transitional`) and fails on one, whatever the baseline: a step that needs one stays on its branch until it is gone.

### Where new code goes

- **A new feature, or a part of one**: a top-level module in `src/` (a file, or a folder with `mod.rs` or `name.rs`) holding its own state and drawing itself, in the layer of `dsm.py`'s `LAYERS` that fits it (a new name may need adding to that layer's pattern). It uses only the layers below it and its own; what it needs from above or from the window it gets as a parameter, a hook set at the start, or by asking (`shell::Ask`, its `Act`, an event).
- **What the window does for it**: in the shell, beside what is there: a method answering the feature's `Act` or event in `src/app/` (a file of the window's own, added to `SHELL_FILES`) or, for a change to the library, in `src/app/session/`.
- **The document, its formats, editing, the library on disk, sync**: `crates/core`, which knows nothing of GPUI; the CLI and the web build reach it only through `api`.
- `python3 tools/dsm/dsm.py --check` tells you if something went the wrong way: a use up a layer, a cycle, `impl Workspace` outside the shell, a `过渡` left behind, GPUI Kit named outside the design system, the propagation cost at its ceiling.

A use against the layering that is meant, and that no hook would make simpler, is listed in `EXCEPTIONS` at the top of `dsm.py` with its reason. There is one: a document embeds data tables (`editor/datatable.rs`) and a table opens its records' notes as documents (记录详情, `table/notes.rs`), one view inside the other both ways. Exceptions are drawn in the matrix but counted neither as uses up a layer nor as cycles.

The app has no use up a layer and no cycle (`largest_cycle_app` is 1). The propagation cost has a ceiling of 20%: `--check` fails at or above it whatever the baseline.

`python3 tools/dsm/dsm.py` prints the numbers (uses up a layer, the largest cycle in the app and in core, the propagation cost: how much of the code a change reaches on average) and the worst pairs; `--module app/x` lists what uses a module and what it uses; `--svg FILE` draws the matrix. `scripts/check.sh` (when Rust or the tool changed) runs `--check`, a ratchet against `tools/dsm/baseline.json`: the counts may only go down, and it names any new use up a layer. After lowering them, write the new baseline with `--update` in the same commit. The patterns that sort modules into layers are at the top of `dsm.py`: a new top-level module goes into one.

## Editing flow

1. On an edit event the view calls `core.checkpoint(kind)`. This takes an undo snapshot, increments `generation` and sets `dirty`. Consecutive typing in the same block coalesces when keystrokes are less than 700 ms apart.
2. A Core method updates `core.doc` and/or `core.sel`.
3. Choose the notification according to where the viewport should go:
   - Typing and navigation follow the caret. `Editor::changed()` calls `core.reveal_caret()` to unfold headings or list items hiding the selection and requests a scroll to the caret.
   - Actions on independent targets, such as toggling a checkbox or resizing a column, use `changed_preserving_viewport()` to preserve the caret, selection and viewport. If folding moves the caret to a heading, use `changed()` to reveal it.
   - Both paths emit `EditorEvent::Changed` for actual changes and refresh find results, the slash menu and the mention panel.
4. `Workspace` receives `Changed` and calls `schedule_save`. After 500 ms, `flush()` writes to disk. On failure the document stays unsaved, the top bar shows the error and the app prompts before switching documents, creating one or quitting. The dialog offers retry, reload from disk or save a recovery copy. Reload resets editor state across windows showing the document. Quit checks all windows again after each resolved conflict and waits while conflicts remain. If a save still fails during system shutdown, the app writes the body to local app data in `quiet-md/recovery/<library-id>/`. Reopening that library creates a new recovery document and preserves the original on disk.

After a successful write, `Store::save_now` snapshots the previous on-disk body in `history/<id>/`. Automatic snapshots of a library's own saves are throttled to one every five minutes; a text it read (opened, written elsewhere) is always kept, and so is what any other rewrite replaces (`Store::keep_version`: an external revision taken in, links rewritten by a move, a page back from the trash) and what the library wrote last when the document is left (`forget_loaded`). 1–30 snapshots per document and a 200 MiB library budget. A snapshot failure logs a warning without failing the save. Restoring a version first forces a snapshot of the current body, then uses the regular save path.

The version history drawer follows the Google Docs/Feishu pattern. Selecting a snapshot previews it read-only in place, with optional change highlighting. The workspace's `preview: Option<Preview>` holds the original `Core` (document, caret, selection and undo stack) and reinstates it on return. During preview, `flush`, `schedule_save` and `sync_document` short-circuit to avoid writing historical content or sending it to sibling windows as current content.

`changes.rs` computes a block-level longest common subsequence (LCS) to highlight new and rewritten blocks. `diff.rs` computes a line-level LCS for the drawer's added/deleted line counts. See [Storage format](FORMAT.md).

After each random edit, `crates/core/src/editor/fuzz_tests.rs` checks these invariants:

- Both selection endpoints are visible caret stops in the same scope (one table cell or the body).
- Block IDs are unique. Runs stay in bounds and do not overlap. Each inline object run contains only U+FFFC.
- Column proportions sum to one and merged table cells do not overlap.
- Only `nests()` blocks and containers (quotes, callouts, column groups and columns) have children.
- Code blocks have no styles or inline objects.
- Saving and reloading preserves the document.
- Undoing and then redoing every step returns to the same state.

`random_edits_vim_keys` does the same for Vim mode alone: random key sequences (counts, operators, text objects, Visual mode, `.`, `u`, and typing with Enter and Backspace in Insert) on the same seed document. It also checks that the Normal-mode caret never sits past a line's last character.

### Direct property changes

Core owns all structural edits, including adding, removing and moving blocks and merging or splitting text. A few view modules set individual block properties directly with `core.block_mut(id)`, bracketed by `checkpoint` and `changed`:

- Image size, crop and description (`image.rs`)
- Countdown settings (`countdown.rs`)
- Code block name (`caption.rs`)
- Icon and cover (`cover.rs`)
- Title changes (`view.rs`)
- Some checkbox and fold toggles (`view.rs`, `render.rs`)

These preserve tree structure. Implement new structural operations in Core and add a corresponding random operation to the fuzzer's `step`.

## Undo

Each `Snapshot` holds a complete `Document`. A `VecDeque` retains up to 500 steps with an approximate 256 MB budget and a minimum of 20 steps even for long documents. During undo and redo, `keep_outside_history` preserves the current document icon and fold state. Every change, including folding, increments `generation` so rendering caches, the table of contents and word counts can detect stale results.

An edit group (`begin_group` … `end_group`) makes everything in between one step, however many checkpoints it takes and however slowly it is typed. Vim mode uses it so that one command, or one Insert together with the command that began it, undoes as a unit. Undo and redo inside a group leave it open but make its next edit record a fresh snapshot, and a cloned `Core` starts outside any group.

This approach copies the entire document at each history step. A historical benchmark measured 5.06 ms median synchronous frame processing while typing in a million-character document. See the [method and build](PERFORMANCE.md) for measurement details, including the exclusion of display presentation latency.

## Comments

评论 follow Feishu's model ([design](design/comments.md)): the threads are kept beside the text and the text holds only anchors, so anchors need no position bookkeeping of their own.

- **Core** (`crates/core/src/comments.rs`, `model.rs`): `Document::comments` holds the threads (`Thread`: id, quote, `whole` for a 全文评论, `solved`, replies). An anchor on words is a mark, `Marks::comments`, in the same runs as bold or a colour, so typing, splitting and merging, dragging, cut and paste and undo carry it like any style; `typing_marks` leaves it out, so text typed at a comment's end is not part of it. A block without text a mark could go on (image, file, code block, board, 数据库, table, divider, countdown: `comments::whole_block`) carries the ids itself, `Block::comments`. `comments::spans` lists where every thread is anchored (block and range, or the whole block), `anchored` and `detached` say which threads have an anchor (one without is shown as 原文已删除 with its `quote`), `refresh_quotes` sets each quote to what its anchor covers when a document is saved.
- **Editing** (`editor/core.rs`): `add_comment` (on the selection: text ranges, or whole blocks for selected blocks of those kinds), `add_page_comment`, `reply_comment`, `edit_reply`, `delete_reply` (the first reply, or the last one left, takes the thread with it), `solve_comment` (Some to solve, None to reopen) and `delete_comment`. Threads are not undone: `keep_outside_history` keeps the current ones, and `add_comment` also puts the new anchor into every undo and redo snapshot where its words still are, so undoing another edit does not drop it; `delete_comment` takes the anchor out of them all. Changing a block's kind moves its anchors between marks and the block (`comments::refit`); pasted blocks keep only anchors of this page's threads not anchored elsewhere still (`pasted_comments`), so copying commented words copies no comment and cutting and pasting moves it. The fuzzer adds, replies to, solves and deletes threads among its random steps (`comment_step`).
- **Format** (`docxml.rs`): `<span comment-ids>` on words, `comment-ids` on a block's element, `<comments>` after the last block; an anchor whose thread is missing is dropped on read. See FORMAT.md, "Local extensions".
- **Markdown pages** (`store.rs`): the file cannot hold them, so `Store::read_comments` reads every device's `.quiet/comments/<device id>/<id>.json` (`comments::Sidecar`), merges them field by field by stamp, and puts the anchors back on the words as text quotes (`comments::extract` / `apply`, W3C's TextQuoteSelector); `write_comments` writes this device's file after each save. See FORMAT.md, "Comments on Markdown pages".
- **Merging** (`merge.rs`, `comments::merge3`): the three versions' anchors come off as quotes, the bare text merges block by block, the threads merge on their own (by id, replies by id, a field one side changed taken from it, a thread deleted on one side kept if the other changed it), and the anchors go back on the merged text, ours first. A comment added on one side and an edit of the same paragraph on the other is therefore not a conflict.
- **Sync** (`remote/engine.rs`): `synced` carries the sidecar folders; each device's folder is its own.
- **Interface** (`src/editor/comments.rs`): the highlight under commented words (stronger for the selected thread, none once solved, a thin line beside a whole block), the column of cards beside the page (each level with its anchor, pushed apart so none overlap), the card for a new comment (floating toolbar, context menu, block menu, ⌘⌥M), replies, solve, edit and delete; the top bar's button shows the column and its count. A narrow pane (a phone, a split iPad) shows a sheet at the bottom instead. Comments are signed with Settings › 通用 › 你的资料 (`src/profile.rs`: the name set there, else the cloud account's, else the system account's; the picture likewise), which also names this computer's commits in the version history (`Quiet-Person:`). 阅读模式 still allows comments, which are not edits of the text.
- **CLI** (`crates/cli/src/comments.rs`): `quiet comments` and `quiet comment …`, and the script API's `doc.comments()`, `doc.comment()`, `doc.reply()`… and `lib.comments()`, all through `editor::Core` as the app's buttons are. See [the CLI design](design/CLI.md).

## Rendering and virtualization

- A GPUI `List` contains the title area (`Item::Header`), visible top-level blocks and the references section (`Item::Below`).
- Children of text, heading and list blocks get separate rows (`flattens`). Containers draw children within the container row.
- `sync_items` uses `hash_block` as the row key. It compares keys with the previous frame and uses `splice` on the interval between the unchanged prefix and suffix. Only changed rows need new height measurements.
- `hash_block` hashes text length. The list remeasures visible rows each frame. A same-length change such as applying ⌘B to a paragraph may leave an offscreen cached height temporarily stale. Hashing the text itself added about 3 ms per keystroke for a million-character document. See the measurements in the comments in `render.rs`.
- The scrollbar uses the vendored GPUI method `ListState::estimated_scroll_metrics` to estimate unmeasured rows from average row height. See vendor/PATCHES.md.

## Memory and caches

- A shared cache protects document images visible in any window. Above 64 MiB of offscreen decoded images it evicts the least recently used first. Other offscreen entries expire after 30 seconds. A sweep every two seconds also cleans the GPU atlas. Up to two decodes run concurrently and stale queued requests are skipped. Original images retain full resolution and animated images keep their decoding and playback behavior.
- Images with explicit dimensions start loading when actually painted in the visible region. Images clipped out of folder page cards avoid early decoding. Folder pages cache up to 128 recently used document previews.
- A 数据库 on a folder page's card (a table file, or a block in a page) is the top-left of its grid in miniature (`table/still.rs`): `table::Still` holds only the rows and columns a card can show (the linked tables cut to the records named), read on the background executor and kept until the file changes (`folder_page::card_grid`, the 128 last asked for, as many as the previews); its grid is laid out once into fills, lines and shaped text in the grid's tokens and measures, and each frame paints that list where the card is, so scrolling a page of database cards costs no more than one of documents.
- The parse cache, window lists and file history share full-text search strings via `Arc<str>`. After a successful save when switching documents, the app releases the old document's full XML conflict-detection baseline if no other window uses it. Reopening reestablishes the baseline.
- Metal and DirectX allocate intermediate path textures on demand and reclaim them on subsequent frames without paths. Apple GPUs use on-chip memory for multisampling at the same antialiasing sample count.

## Module map

### Document engine (`crates/core/src/`)

| Module | Contents |
|---|---|
| `model.rs` | Document model, inline object types and `display_title` |
| `docxml.rs` | DocxXML parsing and serialization, including `to_inline` for inline objects |
| `store.rs` | Library I/O, index recovery, trash, settings and `image_path` |
| `shown.rs` | What a folder shows: the files it lists (`LIBRARY_FILES`, checked by content for `.xml` and `.sqlite`), the folders the scan does not go into (`skips_dir`), the `.gitignore` subset (`Ignore`) and the look before 添加文件夹 (`survey`). See FORMAT.md, "What a folder shows" |
| `guides.rs` / `guide_import.rs` | The 开始指南 built into the binaries (`build.rs` embeds `shared-mock/library` and `library-zh`), and `Store::import_guides`: 设置 › 关于 › 导入最新的开始指南 and `quiet guide import`, the guides as a new folder at a library's top with ids of their own, their pictures beside the ones there (`.assets/guides-2/` and what names them rewritten when a file of the same name differs) |
| `across.rs` | A page or folder moved into another top-level folder (`Store::move_across`): files renamed or copied over, ids and index fields kept, pictures copied into the target's `.assets/`, mentions across the edge written by id; see the last section |
| `comments.rs` | 评论: threads (`Thread`, `Reply`), anchors (`spans`, `refit`, `strip`), text quotes (`Quote`, `extract`, `apply`), the three-way merge of threads (`merge3`) and the Markdown sidecar (`Sidecar`). See "Comments" above |
| `pins.rs` | 置顶's own order across every top-level folder: each pin's `pin_order` key, new pins on top, keys for a drag that move only the moved pin. See docs/FORMAT.md |
| `top_folders.rs` | `TopFolders`: the top-level folders the sidebar lists (`TopFolder`, each its own `Store` and `.quiet/`), this computer's list of them (`folders.json`), nesting checks and ids unique across them. See docs/design/workspaces.md |
| `paste.rs` | HTML and Markdown to blocks, shared by paste and import |
| `markdown.rs` | Markdown export |
| `clip_html.rs` | Copied blocks as HTML for other apps, and Windows' CF_HTML envelope (written on copy, unwrapped on paste) |
| `lang.rs` | Code language table |
| `proofing.rs` | 拼写和语法检查 without the system: what of a paragraph is prose (code, links, formulas, tags, file names, addresses and Chinese blanked byte for byte, so a checker's offsets are the paragraph's), language detection, the user's dictionary format and words never worth flagging, and how issues follow a paragraph while it is typed in |
| `spacing.rs` | Where a space goes between 汉字 and Latin letters or digits (盘古之白), for typing with the preference on and Edit › 整理本文空格 |
| `palette.rs` | RGBA text, background and callout palettes independent of GPUI. `theme.rs` converts them to GPUI colors. |
| `time.rs` | Date conversion, local timezone and current time |
| `template.rs` | 模板: the templates folder's names in each language (`is_folder_name`) and the placeholders a copy fills (`{{date}}`, `{{time}}`, `{{weekday}}`, `{{title}}`, `{{date:FMT}}`, 日期/时间/星期/标题), keeping a placeholder's style; `Store::from_template` / `templates` / `save_as_template` copy with them |
| `editor/core.rs` | Editing engine |
| `editor/table_ops.rs` | Table operations and cell selection (`CellSel`) |
| `editor/vim.rs` | Vim 编辑模式's state machine: modes, motions, operators, text objects, counts, register, `.` repeat and Flash targets, editing only through `Core` |
| `editor/fuzz_tests.rs` | Random edit fuzzer |

Whiteboard and history modules in core:

| Module | Contents |
|---|---|
| `whiteboard.rs` | Board blocks (`BlockKind::Board`), standalone `.excalidraw` I/O, SVG and searchable text |
| `board/` model | Excalidraw ports: `types`, `new_element`, `mutate`, `scene`, `fractional_index`, `app_state`, `consts`, `random`, `color`, `utils`. I/O: `restore`, `json`, `encode`, `clipboard`, `transform`. See [Whiteboard design](design/whiteboard-excalidraw.md). |
| Geometry | `math`, `bounds`, `collision`, `deconstruct`, `shape`, `hachure`, `freehand`, `handles`, `size_helpers`, `viewport` |
| Editing | `drag`, `resize`, `selection`, `groups`, `zindex`, `duplicate`, `align`, `snapping`, `lasso`, `eraser`, `frame`, `crop`, `image`, `sticky`, `flowchart` |
| Lines and text | `linear`, `binding`, `elbow`, `heading`, `arrow_text`, `text`, `text_wrapping`, `text_measure`, `text_edit`, `list_marker` |
| Undo and actions | `history` (store, delta, history), `actions.rs` and `actions/` (one function per upstream action) |
| Output | `display` (shared backend display list), `export_svg` |
| `remote/` | Git sync without git (docs/design/sync.md §2.1): `SyncRemote` and its GitHub REST client (`github.rs`, HTTP through curl in `curl.rs`, tarballs in `tar.rs`), an in-memory `FakeRemote`, and `engine.rs`, one pull → merge → push of a folder; not wired into the app yet `feishu/` syncs a folder two ways with 飞书 / Lark docs and wiki (docs/design/feishu-sync.md), its pages through `feishu/pages.rs` over a `Store`. |
| `versions.rs` | Directory-indexed document snapshots, throttling, quotas and trash integration |
| `diff.rs` / `changes.rs` | Dependency-free line LCS and block-level LCS for snapshot highlighting |
| `provenance.rs` | Who writes: the app, the CLI (and the agent it runs in, from the environment), an MCP client, a script, a sync; an agent's last save of each file, named on the bar when a save in Quiet merges that change |
| `merge.rs` | Three-way merge of two versions of a document by block, for sync (docs/design/sync.md §3.2); not wired into the app yet |

### Application (`src/`)

| Module | Contents |
|---|---|
| `main.rs` | Entry point, `FDL_SCRIPT` mode (devtools builds only), `--self-test` and core module re-exports |
| `guides.rs` | Seeds an empty library with the bundled Getting Started guides once (core's `guides`), and gives 导入最新的开始指南 (`transfer.rs`) the documents as this system reads them |
| `l10n.rs` (with `l10n/`) | The interface language (`Lang`, `lang`), `tr` / `text` / `label` / `localized_format!`, the English strings (`l10n/en.rs`) and the other languages' tables; the bottom of the app, used by everything |
| `prefs.rs` | Preferences: the data (`Preferences`), reading and writing `preferences.json` and the top-level folder's look, and the switches read on every key and frame (`vim`, `typewriter`, `feishu`…); what a change does in the window is `settings::effects`, registered with `settings::install` before anything reads them |
| `shell.rs` | The window's shared words, at the bottom for the features: the commands (GPUI actions such as `NewDoc`, `ToggleSidebar`) a feature dispatches instead of calling `Workspace`, what the main pane shows (`View`), the save state, a row's menu, a drop to import. The header's sizes (`HEADER_H`…) are `design`'s |
| `settings.rs` | 设置: the settings view, one page per category, and what a preference change does in the window (theme, fonts, menus) |
| `app.rs` (with `app/`) | The shell: `Workspace`, the window, its panes and tabs, the open page and its save state (see The shell and the features); `src/app/session/` is the library session; the other files in `src/app/` answer the features' hooks (`app/cloud/`, `app/update.rs`, `app/reminders.rs`, `app/tray.rs`, `app/web_state.rs`…) |
| `page_order.rs` | How pages sort (`Order`, `PageSort`, `SortDir`, a folder's own sort) and 最近访问时间's visits held still on screen: the folder pages and the sidebar's tree sort by it |
| `urls.rs` / `pictures.rs` | What a link is and how it opens (URL rules, `follow`); decoding and storing pictures (raster, SVG, the board's) |
| `entries.rs` | `Entries`, the window's pages and folders: read as a slice, changed only through `set` / `edit` / `take`, which move its `generation`; the sidebar's rows and the folder page's cards are rebuilt when it moves |
| `shared_store.rs` | The `TopFolders` the windows share: each call goes to the top-level folder a document is in; each folder, one or many, shows as a row of the sidebar tree and a card on a folder page (`top_row`) |
| `html.rs` / `printing.rs` / `transfer.rs` | HTML/PDF export, printing and import/export UI |
| `clipboard.rs` | System clipboard HTML (macOS `public.html`, Windows CF_HTML, Linux `text/html`), our copies' clipboard item, and the simulated clipboard in script mode |
| `tree_writes.rs` | Sidebar drops, renames and a file name following its title: shown at once, written off the window's thread, one at a time and by id (see the last section) |
| `sidebar_tree/` / `tree.rs` | The sidebar's tree (`sidebar_tree::Sidebar`: open folders, folded sections, keyboard cursor, drop target and the rows' motion; its row menu and foot) and the document tree, including child pages (a folder's own document, see FORMAT.md and core's `subdocs.rs`) and Move to |
| `folder_page.rs` (with `folder_header.rs`, `thumb_style.rs`, `thumb_text.rs`) / `folder_card.rs` / `trash.rs` | A folder's page (header, cards or list, thumbnails), its folder cards and dragging into them, and the trash |
| `masonry/` | A folder page's 瀑布流: the folder's pictures (listed off the main thread, `scan.rs`) and pages in columns by each card's shape (`layout.rs`), only the cards near the view built, each riding a spring to its place; subfolders as tiles or chips above; the picture viewer that grows out of a card and back (`viewer.rs`). Each folder's view and settings are this computer's (`folder-views.json` in the settings folder) |
| `folder_tops.rs` | The top-level folders as the sidebar draws them: a top-level folder's row menu and the sidebar and main area with none open; adding, removing and renaming them is the library session's (`app/session/top_folders.rs`) |
| `templates.rs` | 新建 › 从模板新建 (the 新建 menu's submenu, the templates of the parent's top-level folder) and 存为模板 in the More and row menus |
| `search.rs` | Search dialog and advanced search |
| `docmenu.rs` / `docinfo.rs` / `modes.rs` | More menu, document information, edit/read mode switch and shortcut panel |
| `theme.rs` | `craft` scale, semantic `Theme::*` colors, named display colors, type scale and note panel dimensions |
| `design/` | Quiet's design system (shadcn/ui: Nova's colours, Vega's geometry). `mod.rs` holds the tokens (neutral ramp, semantic colours with light and dark values, option colours, radii, sizes, type, the shadows' elevation ladder); `button`, `menu`, `field`, `control`, `badge`, `dialog`, `card`, `toast` (each window's stack of toasts) the components, all shown live in the 组件库 panel (`gallery/`, `quiet_md --components`). Used across the app's controls, menus and dialogs (`table/style.rs` forwards to it for the 数据库); `focus` the keyboard's focus (rings, Tab order, dialogs' and menus' traps, focus given back; design/FOCUS.md); `kit` GPUI Kit's base (`gpui-base`, Base UI's primitives, unstyled), the one module that names it (`dsm.py`: `kit_outside_design`), and every window's root (GPUI Kit's `Root`: `kit::open`, `kit::content`; the shell's `app::Win` is a window showing a `Workspace`); `layer` the ladder overlays are painted on, from the document's own popups (`DOC`) through menus, dialogs, what is dragged over them and full-window viewers to toasts and the window's resize edges (`EDGE`): an overlay names its step (`deferred(…).with_priority(layer::MENU)`), a higher one paints over a lower, and a number written anywhere else fails `tools/dsm/dsm.py --check` |
| `regions.rs` | The window's parts for the keyboard: F6 / ⇧F6 between the sidebar, the header and the page, Esc back to the document |
| `page_keys.rs` | A folder page's cards or rows from the keyboard: one tab stop, a cursor item, arrows by the grid's rows and columns, ↩ / Space to open, F2, ⇧F10 |
| `tree_keys.rs` (answered in `app/session/tree_keys.rs`) | The sidebar's tree from the keyboard: a cursor row, ↑ ↓ Home End, → ← to open, shut and climb, ↩ / Space to open, F2 to rename, ⇧F10 for the row's menu |
| `ui.rs` / `input.rs` | Shared menu shells and rows, white pill buttons, hints and single-line input (tooltips and interface text are in `design/`, re-exported here) |
| `spelling/` | 拼写和语法检查 through the system's checker: NSSpellChecker (spelling and grammar) on macOS, ISpellChecker on Windows, Enchant or Hunspell (loaded at run time) on Linux, UITextChecker on iOS, the system's spell checker service on Android (`Spelling.kt`); the language a paragraph is checked in, the user's words (`spelling-words.txt` in the settings folder) and Settings › 编辑 › 拼写和语法. The web build has none (its text is drawn on a canvas, which browsers do not spell check) |
| `highlight.rs` | Code highlighting |
| `mermaid.rs` | Mermaid code blocks drawn as diagrams: pele-rs (`vendor/pele-rs`, pure Rust, no dependencies) writes the SVG on a background thread, coloured from the Theme tokens, text measured by GPUI's resvg, laid out for the text column's width; cached in memory by source, theme and width |
| `assets.rs` | Embedded icons, fonts and cover gallery |
| `fonts.rs` / `font_classes.rs` / `font_downloads.rs` | Installed families for the font settings and what each is (黑体, 宋体 …, scripts covered: read from the font files); fonts fetched on demand (the board's Xiaolai, downloadable document fonts). See [Downloadable fonts](FONTS.md). |
| `devtools.rs` | Script driver compiled with `--features devtools`. See tools/harness/README.md. |
| `selftest.rs` | Release self-test: fixed end-to-end scenarios that shipped builds run with `--self-test`. See tools/harness/README.md. |
| `history.rs` | Version drawer grouped by day, in-place read-only preview, change highlighting, naming, restore, save a copy and delete |
| `board/` view | `BoardView` replaces the document in the note area. `mod.rs` owns the scene, store and commit loop, `canvas.rs` dispatches pointers, `keys.rs` handles shortcuts, `run.rs` / `action.rs` implement actions and clipboard, `text_editor.rs` edits text and `frame_name.rs` renames frames. `fonts.rs` registers Excalidraw's fonts; `font_hint.rs` shows the CJK one downloading (`font_downloads.rs`, docs/FONTS.md). `editor/board.rs` handles thumbnails and entering/leaving the board. |
| `board/tools/` | Tool state machines: `selection` (drag, handles and marquee), `shape`, `linear`, `freedraw`, `text`, `eraser`, `lasso`, `image`, `crop`, `flowchart` |
| `board/` rendering | GPUI backend in `render.rs` and `render_geom.rs` (CPU clipping and image resampling), vello_cpu in `render_vello.rs`, overlays for selection bounds, handles and snap lines in `overlay.rs` |
| `board/chrome/` | Toolbar, properties, palettes, context menu, zoom controls and shortcut help |

### Editor (`src/editor/`)

| Module | Contents |
|---|---|
| `view.rs` | `Editor` state, keyboard and pointer handlers, and `changed()` |
| `keymap.rs` / `menus.rs` | Key bindings and data for slash and conversion menus |
| `render.rs` / `text.rs` | Page rendering and rich text elements |
| `overlays.rs` | Handles, slash and + menus, block menu and floating toolbar |
| `drag.rs` / `gap.rs` | Block dragging and clicks between blocks |
| `table.rs` / `grid.rs` | Table UI (operations live in core's `table_ops.rs`) and columns |
| `image.rs` / `file.rs` / `cover.rs` | Images, video and files, icons and covers |
| `math.rs` | Formula layout from katex-rs HTML |
| `link.rs` / `links.rs` | Link panels and cards, document mentions and references |
| `button.rs` / `countdown.rs` / `reminder.rs` / `subpages.rs` | Buttons, countdowns, date reminders and subpage lists |
| `emoji.rs` / `emoji_picker.rs` | Emoji data and picker |
| `proof.rs` | 拼写和语法检查 in the page: paragraphs checked as they are drawn, in background batches, the one typed in once typing pauses; the wavy lines and the right-click menu's corrections, 学习拼写 and 忽略 |
| `catalogue.rs` / `find.rs` / `reading.rs` / `scrollbar.rs` / `caption.rs` | Contents, find/replace, reading mode and info line, scrollbar, code block names and image captions |
| `comments.rs` | 评论 on the page: highlights, the column of cards, the new-comment card, the narrow pane's sheet |
| `vim.rs` | Vim 编辑模式 (off by default): keys into core's state machine, `j`/`k` by laid-out rows, Flash labels, the mode badge and which-key card |

## Interface languages

`l10n::Lang` supports Simplified Chinese, Traditional Chinese, English, Japanese, Korean, Spanish, French, Arabic, Turkish and Vietnamese. `Preferences::language` stores the choice. Older files fall back to `Preferences::english`, which the app still writes so older versions show English for other languages. Use `l10n::text` / `label` for mapped static strings, `l10n::tr` for paired strings and `localized_format!` for parameterized strings. Menu tables keep stable source labels and translate on display. Search matches both English labels and original keywords. Inputs retain their original placeholders and translate when rendered. Switching languages refreshes all windows. Arabic strings are translated, with the UI layout still left-to-right.

Chinese source strings serve as translation keys. English is written beside the Chinese (`tr`) or in `src/l10n/en.rs` (`text`, `label` and the core's diagnostics). The other languages' translations live in `src/l10n/strings/`, one file per feature (`shell`, `folders`, `editor`, `table`, `board`, `sync`, `files`, `mobile_web`, `agent`, `design`, `core`, and `common` for strings several features share): one row per key with its eight translations, so a new string is one line in its feature's file; `docs/l10n/glossary-<lang>.md` fixes each language's terms, tone and punctuation, so translate new keys by it. The helpers above use the table first and fall back to English, so new strings can ship before all translations are ready. `localized_format!` uses `l10n::refill` to recover arguments from formatted Chinese and fill the translated template without changing callers. Use `l10n::localized` when specifying the language without the macro, as in date reminder tests. `l10n::english()` means any language other than Chinese. Run `python3 tools/l10n/keys.py --missing ja` (or `zh_tw`, `ko`, `es`, `fr`, `ar`, `tr`, `vi`) to list missing keys. The `l10n` tests verify that keys still exist in source and placeholders come from the original template.

User titles, body text, attachment names and saved button labels are user content. Only UI defaults such as the empty-title label change language. The application translates core storage diagnostics from known templates, preserving paths, document IDs and OS error text. The document engine stays independent of interface language. Regression checks cover translation keys, menu tables, reminders, user content and diagnostic arguments.

## Undo for folders and file operations

Folders are `Meta::folder` index entries. Only folders can be parents. Core's `store/folders.rs` handles legacy tree migration, hierarchy checks and sibling order. The app's `folders.rs`, `sidebar_drag.rs` and `folder_card.rs` implement folder pages, dragging and animation, and `sidebar_tree.rs` is the sidebar's tree as an entity of its own (its open folders, keyboard cursor and drop target, its rows stepped and laid out each frame; a page's row menu, the 批量操作 menu and toolbar, the section headings and the foot with who is signed in, each asking the window through an Act enum; `sidebar_tree/host_rows.rs` is where an app embedding Quiet adds a group of rows after the folders, its rows handed back to it when clicked); a top-level folder's heading drags among the others (`TopFolders::arrange`, folders.json), and `pin_drag.rs` drags 置顶's rows (core's `pins.rs`).

Create, duplicate, rename, move, delete and restore operations have their own undo history. Under the write lock, the store records successful file operations so changes from other instances stay outside the current operation. After an asynchronous drop or rename reaches disk, the actual record replaces the preview record. Undo checks file state and hierarchy and reads current content from disk, leaving older body snapshots out of file-operation undo. When a management action changes a title, it adjusts caret boundaries in the editor and its history snapshots.

Renaming a folder rewrites every link into and out of it, each file synced to disk: over a second for a few hundred pages. So a drop in the sidebar, 移动到, 重命名 and the file name that follows a title typed in the editor are shown at once and written afterwards (`tree_writes.rs`): the rows change, the write is queued, and a copy of the library (`Store::tree_writer`) makes the queued writes one at a time off the window's thread. A write names its page by id, so one queued behind a rename finds the page where it then is. Until a write lands, the window's library still holds the old paths: opening, deleting or importing into a page it moves waits for it (`after_tree_writes`), as does the open document's autosave; a save that cannot wait (⌘S, leaving the document, quitting) first makes every queued write on the window's thread (`settle_tree_writes`); any other write takes the library lock behind it and reads the index again. When a rename lands, the library takes over the writer (`SharedStore::adopt_written`); when it fails, the rows go back, a toast says why and the row returns to its field with what was typed. A top-level folder's rename is one rename of one folder and stays on the window's thread.

A drop or 移动到 into another top-level folder is the same queued write with a writer of each library (`tree_writes.rs`, `save_cross_write`): `Store::move_across` hands the entries over (core's `across.rs`), both libraries take over their writers, and the window looks owners up again. The entries keep their ids, so the open document, the rows and the mentions from other top-level folders still find them; the open document's save baseline goes along (`SharedStore::hand_loaded`). Its undo record holds the move as one between the two libraries (`file_history.rs`, `Across`), undone by moving the page back to the folder and order numbers it had.

The queue belongs to the window that made the rename or move. Another window on the same library learns of it when the write has landed and it lists the library again: until then, opening a page of that folder there can fail (its file is no longer where that window's rows say), and opening it again works. Nothing is written to the wrong place meanwhile: every write waits for the library lock and reads the index again under it.

A move or rename writes only the files whose text changes (`Store::relocate`). A mention, a link and a Markdown file's pictures are paths from the file itself, so inside a folder that moves whole, whatever points inside it reads the same afterwards. What is rewritten is what crosses the folder's edge: files outside pointing in, files inside pointing out when their depth changes, and a DocxXML page's pictures named from the library's top through the folder. `relocate` tells which files those are from what `list` parsed (`Parsed::links`, `Parsed::files`) without reading the others. Pictures and attachments are read as paths on disk, so those that moved are pointed at their new place before the file is written.

## Legacy: the E2EE compatibility layer

End-to-end encryption was removed in 0.2.14; sync is now encrypted in transit (TLS) and at rest. What remains lets 0.2.7–0.2.13 keep syncing their encrypted folders until they update, and turns those folders into ordinary ones afterwards: read-only key opening, the sealed object codec and `decrypt_folder` in `crates/core/src/remote/cloud/`, the recovery-code dialog (`src/cloud/e2ee.rs`, `src/cloud/ui/e2ee.rs`), `quiet sync enter-code`, and on the service `/v1/keys/*`, `/encrypt`, `/decrypt`, `/v1/me/old-apps` and the `E2EE` variable. It is removed as a whole in a version the maintainer picks; [cloud-e2ee-removal.md](design/cloud-e2ee-removal.md) §4 lists every piece and the check to run first.
