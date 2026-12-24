//! 下载为 → Markdown: DocxXML document model to CommonMark/GFM text; and a
//! Markdown file read and written as itself (`parse_file` / `write_file`).

use crate::vfs::{PathExt as _, KindExt as _};
use crate::model::*;
use std::path::{Path, PathBuf};
use crate::paths::{file_url, found_source, percent_decode};

/// 导出 Markdown 设置.
#[derive(Default)]
pub struct Options<'a> {
    pub library_dir: Option<&'a std::path::Path>,
    /// Titles of the document's child pages (what 子页面列表 shows).
    pub sub_pages: &'a [String],
    /// 所有内容: images are kept, local ones copied into this folder next to
    /// the .md file. None is 仅文本（不含图片和附件）.
    pub assets: Option<&'a str>,
    /// Writing a Markdown file as itself: no title line, and images and file
    /// links keep their sources (made relative to `base` when under it).
    pub in_place: bool,
    /// The folder of a Markdown file outside the library; None: one in the library.
    pub base: Option<&'a Path>,
    /// In place, outside the library: the file's name (no extension). The
    /// library's own images and attachments it uses are copied beside it,
    /// into `<name>.assets/`.
    pub name: Option<&'a str>,
    /// Copies already made: library file → path relative to the .md file.
    pub copied: Option<&'a std::collections::HashMap<PathBuf, String>>,
    /// The file as it is on disk: blocks that did not change are written
    /// back exactly as they are there (with the blank lines between them).
    pub original: Option<&'a str>,
    /// With `in_place` and no `base`: local sources as absolute paths (复制为 Markdown).
    pub absolute: bool,
    /// The file's folder and its vault, when its `![[picture.png]]` embeds are
    /// read as pictures (`wiki_images`): `original` is read the same way, so an
    /// untouched embed is matched and written back as `![[…]]`.
    pub wiki: Option<(&'a Path, Option<&'a Path>)>,
    /// The folder of a library Markdown file written in place (`base` is None
    /// there): its pictures and files are written relative to it, as `base`'s
    /// are, and the original's relative sources read from it (`resolve_present`).
    pub dir: Option<&'a Path>,
    /// Writing the file itself (not a copy to paste): what a reader would
    /// lose stays (`BLANK` for an empty paragraph, `hold_end`).
    pub file: bool,
    /// A library file's `@` mentions: the link from the file to the page or
    /// folder of that id (#471: written as the title alone they came back as
    /// plain text); None, or no answer, keeps the title alone.
    pub mentions: Option<&'a dyn Fn(&str) -> Option<String>>,
    /// A library Markdown file in an Obsidian vault: the library's own pictures
    /// and files it uses are copied where the vault keeps attachments and linked
    /// the way the vault links (`Attach::of`). Written as `Export::files`.
    pub attach: Option<&'a Attach>,
    /// `original`'s link definitions (`paste::link_defs`), which its blocks read alone link by (#598).
    pub refs: Option<&'a std::collections::HashMap<String, String>>,
    /// The folder an export (`assets`) is written in: a copy there never takes the name of a
    /// different file already there (an earlier export's), which gets ` (2)`; the same file is used again.
    pub out_dir: Option<&'a Path>,
    /// A 数据表 block as Markdown, from the library folder it is in (`table::block_markdown`, which
    /// is above the formats); None writes nothing for one.
    pub tables: Option<Tables>,
}

/// How a 数据表 block is written as Markdown (`Options::tables`).
pub type Tables = fn(&Path, &crate::table_model::TableRef) -> String;

/// Where and how an Obsidian vault keeps new attachments (`.obsidian/app.json`):
/// `attachmentFolderPath`, `useMarkdownLinks`, `newLinkFormat`, with Obsidian's defaults.
pub struct Attach {
    pub vault: PathBuf,
    folder: String,
    wiki: bool,
    format: String,
    /// Obsidian shows a single line break as one (`strictLineBreaks` off, its default):
    /// a line of the file is what a paragraph is to Quiet.
    lines: bool,
}

impl Attach {
    pub fn of(vault: &Path) -> Attach {
        let set = |k: &str| obsidian_setting(vault, k);
        Attach {
            vault: vault.to_path_buf(),
            folder: set("attachmentFolderPath").and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default(),
            wiki: !set("useMarkdownLinks").and_then(|v| v.as_bool()).unwrap_or(false),
            format: set("newLinkFormat").and_then(|v| v.as_str().map(str::to_string)).unwrap_or_else(|| "shortest".into()),
            lines: !set("strictLineBreaks").and_then(|v| v.as_bool()).unwrap_or(false),
        }
    }

    /// The folder a file in `dir` puts a new attachment in: the vault's top
    /// (`/` or nothing), beside the file (`./`), a folder under it (`./x`), or one in the vault.
    pub fn folder(&self, dir: &Path) -> PathBuf {
        let f = self.folder.trim().trim_end_matches('/');
        match f.strip_prefix("./") {
            Some(sub) => dir.join(sub),
            None if f == "." => dir.to_path_buf(),
            None => self.vault.join(f.trim_start_matches('/')),
        }
    }

    /// A picture at `rel` (from `dir`) linked as the vault links: `![[…]]` or
    /// `![](…)`, by the shortest unique path, from the file, or from the vault's top.
    fn picture(&self, rel: &str, dir: &Path, width: Option<f32>) -> String {
        let abs = crate::paths::resolve(rel, dir);
        let in_vault = abs.strip_prefix(&self.vault).ok().map(|r| r.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/"));
        let path = match (self.format.as_str(), in_vault) {
            ("relative", _) | (_, None) => rel.to_string(),
            ("absolute", Some(v)) => v,
            (_, Some(v)) => {
                let name = abs.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let others = vault_names(&self.vault).get(&name.to_lowercase()).is_some_and(|all| all.iter().any(|p| p != &abs));
                if others { v } else { name }
            }
        };
        let size = width.map(|w| format!("|{}", w.round())).unwrap_or_default();
        if self.wiki { format!("![[{path}{size}]]") } else { format!("![{size}]({})", path.replace(' ', "%20").replace('(', "%28").replace(')', "%29")) }
    }
}

/// The name a library file had before it was copied in (`<8 hex>-<name>`);
/// None for a pasted picture (`<uuid>`); an attachment's own stem otherwise.
fn own_name(stem: &str, image: bool) -> Option<String> {
    let hex = |s: &str| s.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
    match stem.split_at_checked(9) {
        Some((head, rest)) if head.ends_with('-') && hex(head) && !rest.is_empty() && !(stem.len() == 36 && hex(stem)) => Some(rest.to_string()),
        _ if image => None,
        _ => Some(stem.to_string()),
    }
}

/// `Pasted image 20261202101500`, as Obsidian names a pasted picture, from when `src` was written.
fn pasted_name(src: &Path) -> String {
    let secs = crate::vfs::metadata(src).ok().and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(web_time::UNIX_EPOCH).ok()).map_or_else(crate::time::now, |d| d.as_secs());
    let (y, mo, d, h, mi) = crate::time::civil(secs);
    let sec = (secs as i64 + crate::time::local_offset()).rem_euclid(60);
    format!("Pasted image {y:04}{mo:02}{d:02}{h:02}{mi:02}{sec:02}")
}

pub struct Export {
    pub missing: usize,
    pub text: String,
    /// Local image files to copy: (source, path relative to the .md file).
    pub files: Vec<(PathBuf, String)>,
    /// Files made for the export (a 画板's SVG and `.excalidraw`): (path
    /// relative to the .md file, contents).
    pub generated: Vec<(String, String)>,
}

#[cfg(test)]
pub fn to_markdown(doc: &Document) -> String {
    export(doc, &Options { assets: Some("assets"), ..Default::default() }).text
}

pub fn export(doc: &Document, opts: &Options) -> Export {
    let mut w = Writer { opts, files: vec![], generated: vec![], missing: 0, nest: None };
    let mut out = String::new();
    let title = doc.title.text.trim();
    if !title.is_empty() && !opts.in_place {
        out.push_str(&format!("# {}\n\n", escape(title)));
    }
    out.push_str(&w.blocks(&doc.blocks));
    let trimmed = out.trim_end().len();
    out.truncate(trimmed);
    out.push('\n');
    Export { text: not_front_matter(out), files: w.files, generated: w.generated, missing: w.missing }
}

/// A text opening with a `---` line (a divider first) would read back as front matter
/// when a second `---` line follows: the first is written `***`.
fn not_front_matter(text: String) -> String {
    match text.strip_prefix("---\n").filter(|_| !front_matter(&text).0.is_empty()) {
        Some(rest) => format!("***\n{rest}"),
        None => text,
    }
}

/// 下载为 → Markdown, written out: the text to `path`; with `all` (所有内容) a 画板's SVG and
/// `.excalidraw` and the pictures and files of `library` it uses go into `assets/` beside it,
/// as a folder's own pictures are kept (by the library's names: `<uuid>.png`, `<8 hex>-name.png`;
/// another file there already of that name leaves it, the copy taking ` (2)`). How many of
/// those could not be copied (each loses only itself).
/// The folder beside an exported Markdown file its pictures and files go in (`export_to`).
pub const EXPORT_ASSETS: &str = "assets";

pub fn export_to(doc: &Document, path: &Path, sub_pages: &[String], all: bool, library: &Path, tables: Option<Tables>) -> anyhow::Result<usize> {
    let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
    let mut out = export(doc, &Options { sub_pages, assets: all.then_some(EXPORT_ASSETS), library_dir: Some(library), out_dir: Some(&dir), tables, ..Default::default() });
    // its 属性 as the file's front matter
    if let Some(yaml) = doc.props.as_deref().filter(|y| !crate::props::parse(y).is_empty()) { out.text = format!("{}{}", framed_front(yaml, ""), out.text); }
    let mut missing = out.missing;
    crate::vfs::write(path, &out.text)?;
    for (rel, text) in &out.generated {
        let to = dir.join(rel);
        if let Some(p) = to.parent() { crate::vfs::create_dir_all(p)?; }
        crate::vfs::write(&to, text)?;
    }
    for (src, rel) in &out.files {
        let to = dir.join(rel);
        if let Some(p) = to.parent() { crate::vfs::create_dir_all(p)?; }
        let copied = crate::library_paths::export_path_in(library, &src.to_string_lossy()).ok_or_else(|| anyhow::anyhow!("Asset outside library"))
            .and_then(|p| crate::vfs::read_bounded(&p, crate::vfs::EXPORT_FILE_LIMIT))
            .and_then(|bytes| Ok(crate::vfs::write(&to, bytes)?));
        if copied.is_err() { missing += 1; }
    }
    Ok(missing)
}

/// What of `blocks` a Markdown file can keep, for pasting into one: 高亮块
/// and 分栏 give way to what they hold; attachments, 画板, 数据表, 倒计时,
/// 子页面列表 and unknown blocks are left out, and so are inline 提醒,
/// buttons and file cards.
pub fn keepable(blocks: Vec<Block>) -> Vec<Block> {
    let mut out = vec![];
    for mut b in blocks {
        match &mut b.kind {
            BlockKind::Callout { .. } | BlockKind::Grid | BlockKind::Column { .. } => {
                if !b.text.text.is_empty() { out.push(Block { kind: BlockKind::Text, children: vec![], ..b.clone() }); }
                out.extend(keepable(b.children));
                continue;
            }
            BlockKind::Html(HtmlBlock { source, .. }) => { b.text = RichText::plain(source.as_ref()); b.kind = BlockKind::code("HTML"); }
            BlockKind::File(_) | BlockKind::Board(_) | BlockKind::DataTable(_) | BlockKind::Countdown(_) | BlockKind::SubPageList | BlockKind::Raw { .. } => continue,
            BlockKind::Table(t) => for c in t.rows.iter_mut().flatten() { c.blocks = keepable(std::mem::take(&mut c.blocks)); },
            _ => {}
        }
        let objects: Vec<std::ops::Range<usize>> = b.text.spans()
            .filter(|(_, m)| m.inline.as_ref().is_some_and(|o| matches!(o.kind, InlineKind::Reminder(_) | InlineKind::Button(_) | InlineKind::File(_))))
            .map(|(r, _)| r).collect();
        for r in objects.into_iter().rev() { b.text.replace(r, &RichText::default()); }
        b.children = keepable(std::mem::take(&mut b.children));
        out.push(b);
    }
    out
}

/// 复制为 Markdown (#60): `blocks` (and the title, for a whole document) as
/// Markdown text. Equations stay LaTeX; local images and attachments are
/// linked by their absolute paths, nothing is copied.
pub fn clipboard(title: Option<&str>, blocks: &[Block], library_dir: &Path, tables: Option<Tables>) -> String {
    let opts = Options { in_place: true, absolute: true, library_dir: Some(library_dir), tables, ..Default::default() };
    let mut w = Writer { opts: &opts, files: vec![], generated: vec![], missing: 0, nest: None };
    let mut out = title.map(str::trim).filter(|t| !t.is_empty()).map(|t| format!("# {}\n\n", escape(t))).unwrap_or_default();
    out.push_str(&w.blocks(blocks));
    let trimmed = out.trim_end().len();
    out.truncate(trimmed);
    out.push('\n');
    not_front_matter(out)
}

/// One top-level block as written, and the separator before it. `para`:
/// a plain paragraph, which a file may set off by one line break (#463).
struct Piece {
    sep: &'static str,
    text: String,
    para: bool,
    /// A list item.
    list: bool,
    /// A block with children: its own line and its children's pieces, so a
    /// file's edited item keeps the lines of the children that did not change.
    nest: Option<Box<(String, Vec<Piece>)>>,
    /// An HTML block written as it is (`Code { raw }`).
    html: bool,
    /// A picture.
    picture: bool,
}

struct Writer<'a> {
    missing: usize,
    opts: &'a Options<'a>,
    files: Vec<(PathBuf, String)>,
    generated: Vec<(String, String)>,
    /// What `block` last wrote through `nested`: its line and its children's pieces.
    nest: Option<(String, Vec<Piece>)>,
}

impl Writer<'_> {
    /// Blocks separated by blank lines; consecutive list items stay tight.
    fn blocks(&mut self, bs: &[Block]) -> String {
        joined_raw(&self.pieces(bs))
    }

    /// A callout's body: `blocks`, but lines a callout reads as words that
    /// open `>` (an Obsidian callout or quote inside it) stay together, as one
    /// quote: a blank line between them would split it.
    fn callout_body(&mut self, bs: &[Block]) -> String {
        let pieces = self.pieces(bs);
        let quoted = |p: &Piece| p.para && (p.text.starts_with('>') || p.text.starts_with("\\>"));
        let mut out = String::new();
        for (i, p) in pieces.iter().enumerate() {
            out.push_str(if i > 0 && quoted(p) && quoted(&pieces[i - 1]) { "\n" } else { p.sep });
            out.push_str(&p.text);
        }
        out
    }

    /// A file's top-level pieces: in an Obsidian vault that shows each line as one (`Attach::lines`),
    /// paragraphs follow one another one line break apart, as Obsidian writes lines — a
    /// paragraph typed after another there is the next line, not one after an empty line,
    /// and an empty paragraph one `&nbsp;` line (#463). The file reads each line as a paragraph.
    fn lines(&self, pieces: &mut [Piece]) {
        for i in 1..pieces.len() {
            if self.soft(&pieces[i - 1], &pieces[i]) { pieces[i].sep = "\n" }
        }
    }

    /// Two neighbouring pieces Obsidian's lines can hold apart either way (`lines`).
    /// (Where the two lines would read as something else together, a table's first rows, they stay a blank line apart.)
    fn soft(&self, a: &Piece, b: &Piece) -> bool {
        if !(self.opts.file && self.opts.attach.is_some_and(|x| x.lines) && a.para && b.para && !a.text.contains('\n') && !b.text.contains('\n')) { return false }
        // Two lines of words alone are two paragraphs.
        let plain = |s: &str| s.chars().next().is_some_and(char::is_alphanumeric) && !s.ends_with(' ') && s.chars().all(|c| c.is_alphanumeric() || !c.is_ascii() || " ,.;:!?()'\"%/-+=#@".contains(c));
        if plain(&a.text) && plain(&b.text) { return true }
        let read = |s: String| -> Vec<String> {
            let bs = crate::paste::markdown_to_blocks(&s, crate::paste::Off { file: true, alt: true, ..Default::default() });
            let mut w = Writer { opts: self.opts, files: vec![], generated: vec![], missing: 0, nest: None };
            w.pieces(&bs).into_iter().map(|p| p.text).collect()
        };
        read(format!("{}\n{}\n", a.text, b.text)) == [a.text.clone(), b.text.clone()]
    }

    /// `blocks`, one piece per block written (empty ones are left out).
    /// `pieces` to look at, not to write: the files it would copy and the pictures it would miss left uncounted.
    fn probe(&mut self, bs: &[Block]) -> Vec<Piece> {
        let (files, generated, missing, nest) = (self.files.len(), self.generated.len(), self.missing, self.nest.take());
        let out = self.pieces(bs);
        self.files.truncate(files);
        self.generated.truncate(generated);
        (self.missing, self.nest) = (missing, nest);
        out
    }

    fn pieces(&mut self, bs: &[Block]) -> Vec<Piece> {
        let mut out: Vec<Piece> = vec![];
        let mut prev_list = false;
        let mut prev: Option<&BlockKind> = None;
        let mut seq = 0u32;
        // A grid is what its columns hold, one after another, as it reads back: with the blocks around it.
        fn flat<'a>(bs: &'a [Block], out: &mut Vec<&'a Block>) {
            for b in bs {
                if b.kind == BlockKind::Grid { b.children.iter().for_each(|c| flat(&c.children, out)) } else { out.push(b) }
            }
        }
        let mut blocks = vec![];
        flat(bs, &mut blocks);
        for b in blocks {
            let list = b.kind.is_list();
            // Different kinds of list are separate lists.
            // An item numbered on its own starts a new list (read back, a tight one would continue the last).
            // Bullets and to-dos are both `- ` items: one list (Obsidian's `- [/]` read as a bullet among to-dos stays in it).
            let dash = |k: &BlockKind| matches!(k, BlockKind::Bullet | BlockKind::Todo { .. });
            let same = prev.is_some_and(|p| std::mem::discriminant(p) == std::mem::discriminant(&b.kind) || dash(p) && dash(&b.kind)) && !matches!(b.kind, BlockKind::Ordered { seq: Some(_) });
            let n = match &b.kind {
                BlockKind::Ordered { seq: Some(n) } => *n,
                BlockKind::Ordered { seq: None } => if prev_list && seq > 0 { seq + 1 } else { 1 },
                _ => 0,
            };
            self.nest = None;
            let s = self.block(b, n);
            let nest = self.nest.take();
            // A block written as nothing (a countdown) leaves the list around it as it was.
            if s.is_empty() && !list {
                continue;
            }
            // Under a list, a paragraph's first space would make it the last item's (a file keeps the
            // others; an export, which keeps no spaces at a block's ends, none).
            let s = match s.strip_prefix(' ') {
                Some(rest) if prev_list && !list && b.kind == BlockKind::Text => if self.opts.file { format!("&#32;{rest}") } else { rest.trim_start_matches(' ').to_string() },
                _ => s,
            };
            (prev, seq) = (Some(&b.kind), n);
            let sep = if out.is_empty() { "" } else if list && prev_list && same { "\n" } else { "\n\n" };
            // (only as it was written: not after a space first became `&#32;`)
            let nest = nest.filter(|(head, kids)| s.strip_prefix(head.as_str()).and_then(|r| r.strip_prefix('\n')) == Some(indent(&joined_raw(kids), "    ").as_str())).map(Box::new);
            let html = matches!(b.kind, BlockKind::Code { raw: true, .. }) && crate::paste::reads_as_html_block(&b.text.text);
            out.push(Piece { sep, text: s, para: b.kind == BlockKind::Text && b.children.is_empty(), list, nest, html, picture: matches!(b.kind, BlockKind::Image { .. }) });
            prev_list = list;
        }
        out
    }

    fn block(&mut self, b: &Block, seq: u32) -> String {
        // In a file, an equation of several lines among words is written on one: `$$` lines of
        // its own there would split the paragraph (each of a file's lines is one), and the
        // equation read back as words.
        let mut one_line = b.text.clone();
        if self.opts.file && b.text.text.chars().count() > 1 {
            let eqs: Vec<_> = b.text.spans().filter_map(|(r, m)| m.inline.as_ref().and_then(Inline::equation).filter(|s| s.contains('\n')).map(|s| (r, s.split('\n').map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ")))).collect();
            for (r, src) in eqs { one_line.update_marks(r, |m| m.inline = Some(crate::docxml::to_inline(InlineKind::Equation(src.clone())))) }
        }
        // (`[TOC]` is a mark other editors read, not words: no backslashes)
        let text = if b.is_toc() { b.text.text.clone() } else { inline(&one_line, &mut |k| self.object_link(k)) };
        let text = if !self.opts.file { text } else if b.kind == BlockKind::Text && b.text.is_empty() { BLANK.into() } else if text == BLANK { format!("\\{BLANK}") } else { hold_end(text) };
        // An item that is only a picture (`- ![alt](src)`, as read): the picture on the item's line, when it is one line.
        // What is written first under it, as read back: after children written as nothing (a 电子表格 alone),
        // out of a column (a grid is what its columns hold), or it would be read back as the item's.
        let item = self.opts.file && b.text.is_empty() && matches!(b.kind, BlockKind::Bullet | BlockKind::Ordered { .. } | BlockKind::Todo { .. });
        let mut kids = (item && !b.children.is_empty()).then(|| self.pieces(&b.children));
        let picture = kids.as_mut().filter(|ps| ps.first().is_some_and(|p| p.picture && !p.text.is_empty() && !p.text.contains('\n'))).map(|ps| {
            let p = ps.remove(0);
            // (the next one first under the item now, as written on its own)
            if let Some(next) = ps.first_mut() { next.sep = ""; }
            p.text
        });
        let nested = |w: &mut Self, head: String| -> String {
            // (children written as nothing, a 电子表格 alone, add no line)
            let pieces = match kids { Some(ps) => ps, None if b.children.is_empty() => vec![], None => w.pieces(&b.children) };
            let kids = joined_raw(&pieces);
            if kids.is_empty() {
                return head;
            }
            let s = format!("{head}\n{}", indent(&kids, "    "));
            w.nest = Some((head, pieces));
            s
        };
        // A centred paragraph of one equation is a display equation (`$$` on lines of its own, as read), one line or several.
        let lone = (b.kind == BlockKind::Text && b.align == Align::Center && b.text.text.chars().count() == 1)
            .then(|| b.text.spans().next().and_then(|(_, m)| m.inline.as_ref().and_then(Inline::equation).map(str::to_string))).flatten()
            .filter(|src| !src.trim().is_empty());
        let text = match lone { Some(src) => format!("$$\n{src}\n$$"), None => text };
        let text = match &b.kind {
            BlockKind::Text | BlockKind::Heading { .. } | BlockKind::Bullet | BlockKind::Ordered { .. } | BlockKind::Todo { .. } if self.opts.file => hold_lead(text, b.kind != BlockKind::Text),
            _ => text,
        };
        // A paragraph or item whose words open like another block would read back as that block.
        let text = if matches!(b.kind, BlockKind::Text | BlockKind::Bullet | BlockKind::Ordered { .. } | BlockKind::Todo { .. }) { hold_start(text) } else { text };
        // A paragraph opening like an HTML block (or a picture alone, or an `import` line) would read back as one.
        let text = if b.kind == BlockKind::Text { crate::paste::hold_html_start(&text).unwrap_or(text) } else { text };
        let text = picture.unwrap_or(text);
        match &b.kind {
            BlockKind::Text => nested(self, text),
            BlockKind::Heading { level, .. } => {
                // `#`s at its end after a space (or alone) would be the heading's closing ones: escaped.
                let mut text = text;
                let words = text.trim_end_matches('#').len();
                if words < text.len() && (words == 0 || text[..words].ends_with([' ', '\t'])) { text.insert(words, '\\') }
                nested(self, format!("{} {text}", "#".repeat((*level).clamp(1, 6) as usize)))
            }
            BlockKind::Bullet => nested(self, format!("- {text}")),
            BlockKind::Ordered { .. } => nested(self, format!("{seq}. {text}")),
            BlockKind::Todo { done } => nested(self, format!("- [{}] {text}", if *done { "x" } else { " " })),
            // A Markdown file's HTML block, as it is (fenced once it no longer reads as one).
            BlockKind::Code { raw: true, .. } if crate::paste::reads_as_html_block(&b.text.text) => b.text.text.clone(),
            BlockKind::Code { lang, .. } => {
                // A label we know no language by (`dataview`) is written as it was read.
                let lang = if lang.eq_ignore_ascii_case("plain text") { String::new() }
                    else if crate::lang::LANGS.iter().any(|(n, ..)| n == lang) { lang.to_lowercase().replace(' ', "") } else { lang.clone() };
                let fence = if b.text.text.contains("```") { "````" } else { "```" };
                format!("{fence}{lang}\n{}\n{fence}", b.text.text)
            }
            BlockKind::Quote => indent(&self.blocks(&b.children), "> "),
            // Read from `> [!tip]+ 标题`: written so again, a bold first paragraph its title.
            BlockKind::Callout { md: Some(ty), .. } => {
                // (the first block written, as read back: blocks Markdown has nothing for are none)
                let first = b.children.iter().position(|c| !self.probe(std::slice::from_ref(c)).is_empty());
                let (title, body) = match first.map(|k| (k, &b.children[k])) {
                    Some((k, t)) if callout_title(t) => {
                        let mut t = t.text.clone();
                        let n = t.len();
                        t.update_marks(0..n, |m| m.bold = false);
                        let rest: Vec<Block> = b.children.iter().enumerate().filter(|&(i, _)| i != k).map(|(_, c)| c.clone()).collect();
                        // (its spaces at the ends are none of it: a reader trims them)
                        (format!(" {}", inline(&t, &mut |k| self.object_link(k)).trim()), rest)
                    }
                    _ => (String::new(), b.children.clone()),
                };
                // A body of one empty paragraph is no body (`> [!tip]` alone), with blocks Markdown
                // has nothing for (written as nothing) too.
                let body = self.callout_body(&body);
                let body = if body.trim() == BLANK { String::new() } else { body };
                // `md` is the type and its folding sign: `[!tip]+`.
                let (ty, fold) = match ty.strip_suffix(['+', '-']) { Some(t) => (t, &ty[t.len()..]), None => (ty.as_str(), "") };
                let head = format!("[!{ty}]{fold}{title}");
                indent(&if body.is_empty() { head } else { format!("{head}\n{body}") }, "> ")
            }
            BlockKind::Callout { emoji, .. } => {
                let body = self.blocks(&b.children);
                indent(&format!("{emoji} {body}"), "> ")
            }
            BlockKind::Divider => "---".into(),
            // A width Markdown has no room for: an `<img>` line, as GitHub writes one (and as it is read).
            // In a file that writes Obsidian's `![alt|300](…)`, that.
            // In an Obsidian vault, a picture without a caption is linked the way the vault links.
            // A picture set to one side: an `<img align>` line, below, whatever else the file writes (#763).
            BlockKind::Image { src, caption, width, .. } if self.opts.in_place && b.align == Align::Center && self.opts.base.is_none() && caption.as_deref().is_none_or(str::is_empty)
                && let (Some(a), Some(dir)) = (self.opts.attach, self.opts.dir)
                && let rel = self.keep(src, true) && !rel.contains("://") && !Path::new(&rel).fs_is_absolute() && !rel.starts_with("data:") => {
                a.picture(&rel, dir, *width)
            }
            BlockKind::Image { src, caption, width: Some(w), .. } if self.opts.in_place && b.align == Align::Center && self.opts.original.is_some_and(pipe_widths) => {
                format!("![{}|{}]({})", escape(caption.as_deref().unwrap_or_default()), w.round(), link_target(&self.keep(src, true)))
            }
            BlockKind::Image { src, caption, width, share, .. } if self.opts.in_place && (width.is_some() || share.is_some() || matches!(b.align, Align::Left | Align::Right)) => {
                let attr = |s: &str| s.replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;");
                // (`alt`'s spaces at its ends are the attribute's, not words: a reader trims them)
                let alt = caption.as_deref().map(str::trim).filter(|c| !c.is_empty()).map(|c| format!(" alt=\"{}\"", attr(c))).unwrap_or_default();
                // set to a share of the page (50%): so, as GitHub reads it too
                let width = match (share, width) { (Some(r), _) => format!(" width=\"{}%\"", (r * 100.).round()), (None, Some(w)) => format!(" width=\"{}\"", w.round()), (None, None) => String::new() };
                let side = match b.align { Align::Left => " align=\"left\"", Align::Right => " align=\"right\"", _ => "" };
                format!("<img src=\"{}\"{alt}{width}{side}>", attr(&self.keep(src, true)))
            }
            BlockKind::Image { src, caption, .. } if self.opts.in_place => {
                format!("![{}]({})", escape(caption.as_deref().unwrap_or_default()), link_target(&self.keep(src, true)))
            }
            BlockKind::Image { src, caption, .. } => match self.opts.assets {
                Some(dir) => {
                    let alt = caption.clone().unwrap_or_default();
                    format!("![{}]({})", escape(&alt), link_target(&self.image(src, dir)))
                }
                None => String::new(),
            },
            BlockKind::Table(t) => table(t, self.opts.file, &mut |k| self.object_link(k)),
            BlockKind::Grid | BlockKind::Column { .. } => self.blocks(&b.children),
            // An add-on block: Markdown has nothing for it.
            BlockKind::Html(HtmlBlock { source, .. }) => {
                let fence = "`".repeat(source.lines().map(|l| l.trim_start().chars().take_while(|c| *c == '`').count() + 1).max().unwrap_or(0).max(3));
                format!("{fence}html\n{source}\n{fence}")
            }
            BlockKind::Countdown(_) => String::new(),
            // A 画板 with 所有内容: its SVG, linking to its `.excalidraw`;
            // otherwise its words.
            BlockKind::Board(bd) => match self.opts.assets.filter(|_| !self.opts.in_place) {
                Some(dir) => {
                    let root = self.opts.library_dir.map(Path::to_path_buf).unwrap_or_else(crate::library_paths::active_or_none);
                    let (svg_text, json) = (bd.svg_in(&root), bd.file_json_in(&root));
                    // numbered past the boards written already, here and by an earlier export to the folder
                    let mut n = self.generated.len() / 2 + 1;
                    let (svg, file) = loop {
                        let (svg, file) = (format!("{dir}/board-{n}.svg"), format!("{dir}/board-{n}.excalidraw"));
                        if !self.taken(&svg, Some(svg_text.as_bytes()), None) && !self.taken(&file, Some(json.as_bytes()), None) { break (svg, file) }
                        n += 1;
                    };
                    self.generated.push((svg.clone(), svg_text));
                    self.generated.push((file.clone(), json));
                    format!("[![]({})]({})", link_target(&svg), link_target(&file))
                }
                None => bd.plain_text().lines().map(escape).collect::<Vec<_>>().join("<br>"),
            },
            // A 数据表: the shown view as a Markdown table.
            BlockKind::DataTable(t) => self.opts.tables.map(|f| f(&self.opts.library_dir.map(Path::to_path_buf).unwrap_or_else(crate::library_paths::active_or_none), t)).unwrap_or_default(),
            BlockKind::File(f) => self.file_link(f).map(|url| format!("[{}]({url})", escape(&f.name))).unwrap_or_else(|| escape(&f.name)),
            // 嵌入: Obsidian's `![[…]]` as read, else the mention as a link with `!` before it
            BlockKind::Embed { .. } => match b.embed_target() {
                Some(crate::model::EmbedTarget::Wiki(_)) => b.text.text.trim().to_string(),
                Some(crate::model::EmbedTarget::Doc(l)) => format!("![[{}]]", l.title.replace(['[', ']', '|', '#'], " ").trim()),
                None => text,
            },
            BlockKind::SubPageList => {
                self.opts.sub_pages.iter().map(|t| format!("- {}", escape(&crate::model::display_title(t)))).collect::<Vec<_>>().join("\n")
            }
            BlockKind::Raw { xml, .. } => match crate::docxml::raw_summary(xml) {
                // written as a link in the text is (a bare address when it is its own words)
                (text, Some(link)) if crate::paste::link_ok(&link) => {
                    let mut t = RichText::default();
                    t.push(if text.is_empty() { &link } else { &text }, Marks { link: Some(link.clone()), ..Default::default() });
                    inline(&t, &mut |_| None)
                }
                (text, _) => escape(&text).replace('\n', "<br>"),
            },
        }
    }

    /// Where an inline object links to: a file card's file, a mention's page.
    fn object_link(&mut self, k: &InlineKind) -> Option<String> {
        match k {
            InlineKind::File(f) => self.file_link(f),
            InlineKind::DocLink(l) => self.opts.mentions.and_then(|m| m(&l.id)),
            _ => None,
        }
    }

    fn file_link(&mut self, file: &FileBlock) -> Option<String> {
        if self.opts.in_place {
            return (!file.src.is_empty()).then(|| link_target(&self.keep(&file.src, false)));
        }
        let dir = self.opts.assets.filter(|_| file.src_kind == "path")?;
        let link = self.image(&file.src, dir);
        (!link.is_empty()).then(|| link.replace(' ', "%20").replace(')', "%29").replace('(', "%28"))
    }

    /// A source as the file being written should say it: relative to the
    /// file's folder (`base`, or `dir` in the library), with `/` and `../` as
    /// needed, so it still works when the folder moves; a library asset used by
    /// a file outside the library is copied beside it. Absolute only where no
    /// relative path reaches (another drive) or when asked to (`absolute`).
    fn keep(&mut self, src: &str, image: bool) -> String {
        if src.contains("://") && !src.starts_with("file://") || src.starts_with("data:") {
            return src.to_string();
        }
        if self.opts.base.is_none() && self.opts.dir.is_none() && !self.opts.absolute { return src.to_string() }
        let url = file_url(src);
        let raw = url.as_deref().unwrap_or(Path::new(src));
        let root = self.opts.library_dir.map(Path::to_path_buf).unwrap_or_else(crate::library_paths::active_or_none);
        // Relative sources left after `parse_file` are the library's (`.assets/…`).
        let abs = if raw.fs_is_absolute() { raw.to_path_buf() } else { root.join(raw) };
        let Some(base) = self.opts.base.or(self.opts.dir) else { return abs.to_string_lossy().into_owned() };
        // In an Obsidian vault, the library's own file: a copy where the vault keeps attachments.
        if let Some(a) = self.opts.attach.filter(|_| self.opts.base.is_none())
            && abs.starts_with(crate::library_paths::assets_in(&root)) && abs.fs_is_file() {
            return self.attached(a, &abs, base, image);
        }
        if let Ok(rel) = abs.strip_prefix(base) {
            return rel.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/");
        }
        // The library's own image or attachment: a copy beside the file.
        let assets = crate::library_paths::assets_in(&root);
        match self.opts.name.filter(|_| self.opts.base.is_some() && abs.starts_with(&assets) && abs.fs_is_file()) {
            Some(name) => self.beside(&abs, base, name, image),
            None => crate::paths::portable(&abs, base).unwrap_or_else(|| abs.to_string_lossy().into_owned()),
        }
    }

    /// Where a library file goes beside a 本机文件: `<name>.assets/<name>-<n>.<ext>`
    /// for an image (pasted ones are named by a uuid), the attachment's own
    /// name otherwise; never over a file already there.
    fn beside(&mut self, src: &Path, base: &Path, name: &str, image: bool) -> String {
        if let Some(rel) = self.opts.copied.and_then(|c| c.get(src)).or_else(|| self.files.iter().find(|(p, _)| p == src).map(|(_, r)| r)) {
            return rel.clone();
        }
        let dir = format!("{}.assets", name.replace('/', "_"));
        let ext = src.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
        let stem = src.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "file".into());
        // A library image is `<uuid>` when pasted (no name), `<8 hex>-<name>` when it came from a file.
        let own = own_name(&stem, image);
        let taken = |rel: &str, files: &[(PathBuf, String)]| base.join(rel).fs_exists() || files.iter().any(|(_, r)| r == rel);
        let mut n = 1;
        let rel = loop {
            let file = match (&own, n) {
                (None, _) => format!("{name}-{n}{ext}"),
                (Some(own), 1) => format!("{own}{ext}"),
                (Some(own), _) => format!("{own}-{n}{ext}"),
            };
            let rel = format!("{dir}/{file}");
            if !taken(&rel, &self.files) { break rel; }
            n += 1;
        };
        self.files.push((src.to_path_buf(), rel.clone()));
        rel
    }

    /// Where a library file goes for a Markdown file in `dir` of an Obsidian
    /// vault: the vault's attachment folder, named as it was before it came in,
    /// a pasted picture `Pasted image <time>`, `name 1` on a clash, as Obsidian does.
    fn attached(&mut self, a: &Attach, src: &Path, dir: &Path, image: bool) -> String {
        if let Some(rel) = self.opts.copied.and_then(|c| c.get(src)).or_else(|| self.files.iter().find(|(p, _)| p == src).map(|(_, r)| r)) {
            return rel.clone();
        }
        let folder = a.folder(dir);
        let ext = src.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
        let stem = src.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "file".into());
        let first = own_name(&stem, image).unwrap_or_else(|| pasted_name(src));
        let mut n = 0;
        let rel = loop {
            let to = folder.join(if n == 0 { format!("{first}{ext}") } else { format!("{first} {n}{ext}") });
            let rel = crate::paths::portable(&to, dir).unwrap_or_else(|| to.to_string_lossy().into_owned());
            if !to.fs_exists() && !self.files.iter().any(|(_, r)| *r == rel) { break rel; }
            n += 1;
        };
        self.files.push((src.to_path_buf(), rel.clone()));
        rel
    }

    /// The link for an image: remote ones stay remote, local files get a
    /// copy in the assets folder (same name, numbered on clashes). An inline
    /// base64 image that couldn't be written out (too big, not a picture)
    /// stays inline, so saving never drops it (#133).
    fn image(&mut self, src: &str, dir: &str) -> String {
        if src.starts_with("http://") || src.starts_with("https://") || src.starts_with("data:image/") {
            return src.to_string();
        }
        let Some(path) = crate::library_paths::export_path_in(self.opts.library_dir.unwrap_or(&crate::library_paths::active_or_none()), src) else { self.missing += 1; return String::new() };
        if let Some((_, rel)) = self.files.iter().find(|(p, _)| *p == path) {
            return rel.clone();
        }
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("image").to_string();
        let ext = path.extension().and_then(|s| s.to_str()).map(|e| format!(".{e}")).unwrap_or_default();
        let mut rel = format!("{dir}/{stem}{ext}");
        let mut n = 1;
        while self.taken(&rel, None, Some(&path)) {
            n += 1;
            rel = format!("{dir}/{stem} ({n}){ext}");
        }
        self.files.push((path, rel.clone()));
        rel
    }

    /// Whether an export's file `rel` is spoken for: by another of this export's, or in `out_dir` by a
    /// file that isn't the same as what goes there (`bytes`, or the file `src`).
    fn taken(&self, rel: &str, bytes: Option<&[u8]>, src: Option<&Path>) -> bool {
        if self.files.iter().any(|(_, r)| r == rel) || self.generated.iter().any(|(r, _)| r == rel) { return true }
        let Some(at) = self.opts.out_dir.map(|d| d.join(rel)).filter(|p| p.fs_exists()) else { return false };
        let theirs = crate::vfs::read(&at).ok();
        let ours = bytes.map(<[u8]>::to_vec).or_else(|| src.and_then(|s| crate::vfs::read_bounded(s, crate::vfs::EXPORT_FILE_LIMIT).ok()));
        theirs.is_none() || theirs != ours
    }
}

/// The column widths of the tables in `blocks` (reading order, nested ones too) for a
/// Markdown file's Meta: an empty list for a table at the widths its text gives it
/// (`paste::pipe_table_widths`), none at all when every table is.
pub fn table_widths(blocks: &[Block]) -> Vec<Vec<f32>> {
    fn walk(blocks: &[Block], out: &mut Vec<Vec<f32>>) {
        for b in blocks {
            if let BlockKind::Table(t) = &b.kind {
                let own = crate::paste::pipe_table_widths(&t.rows, t.col_widths.len());
                out.push(if t.col_widths == own { vec![] } else { t.col_widths.clone() });
            }
            walk(&b.children, out);
        }
    }
    let mut out = vec![];
    walk(blocks, &mut out);
    if out.iter().all(Vec::is_empty) { out.clear(); }
    out
}

/// `table_widths` given back to the tables of `blocks`, in the same order: each only to a table
/// with as many columns (one added or removed in another editor starts from its text again).
pub fn apply_table_widths(blocks: &mut [Block], widths: &[Vec<f32>]) {
    fn walk(blocks: &mut [Block], widths: &[Vec<f32>], n: &mut usize) {
        for b in blocks {
            if let BlockKind::Table(t) = &mut b.kind {
                if let Some(w) = widths.get(*n).filter(|w| !w.is_empty() && w.len() == t.col_widths.len() && w.iter().all(|x| x.is_finite() && *x > 0.)) {
                    t.col_widths = w.iter().map(|x| x.max(Table::MIN_WIDTH)).collect();
                }
                *n += 1;
            }
            walk(&mut b.children, widths, n);
        }
    }
    walk(blocks, widths, &mut 0);
}

/// The tables of `blocks` with columns set not to wrap (自动换行 off), for a Markdown file's Meta,
/// in reading order as `table_widths`: each table's `Table::nowrap` (empty when every column
/// wraps), none at all when every table wraps.
pub fn table_nowrap(blocks: &[Block]) -> Vec<Vec<bool>> {
    fn walk(blocks: &[Block], out: &mut Vec<Vec<bool>>) {
        for b in blocks {
            if let BlockKind::Table(t) = &b.kind { out.push(t.nowrap.clone()); }
            walk(&b.children, out);
        }
    }
    let mut out = vec![];
    walk(blocks, &mut out);
    if out.iter().all(Vec::is_empty) { out.clear(); }
    out
}

/// `table_nowrap` given back to the tables of `blocks`, each only to a table with as many columns.
pub fn apply_table_nowrap(blocks: &mut [Block], nowrap: &[Vec<bool>]) {
    fn walk(blocks: &mut [Block], nowrap: &[Vec<bool>], n: &mut usize) {
        for b in blocks {
            if let BlockKind::Table(t) = &mut b.kind {
                if let Some(w) = nowrap.get(*n).filter(|w| w.len() == t.ncols()) {
                    t.set_nowrap((0..w.len()).filter(|&c| w[c]), true);
                }
                *n += 1;
            }
            walk(&mut b.children, nowrap, n);
        }
    }
    walk(blocks, nowrap, &mut 0);
}

/// The merged cells of the tables in `blocks` for a Markdown file's Meta (#615), which a pipe table
/// cannot hold: per table as `table_widths` lists them, `[row, col, rows, cols]` of each cell spanning
/// more than one slot, and beside them each table's `table_key`; none at all when no table has one.
pub fn table_merges(blocks: &[Block]) -> (Vec<Vec<[u32; 4]>>, Vec<u32>) {
    fn walk(blocks: &[Block], out: &mut (Vec<Vec<[u32; 4]>>, Vec<u32>)) {
        for b in blocks {
            if let BlockKind::Table(t) = &b.kind {
                out.0.push(t.cells().filter(|(_, _, c)| c.rowspan > 1 || c.colspan > 1).map(|(r, col, c)| [r as u32, col as u32, c.rowspan, c.colspan]).collect());
                out.1.push(table_key(t));
            }
            walk(&b.children, out);
        }
    }
    let mut out = (vec![], vec![]);
    walk(blocks, &mut out);
    if out.0.iter().all(Vec::is_empty) { out = (vec![], vec![]); }
    out
}

/// A table as its Markdown file shows it, to tell whether merges kept for it still belong to it:
/// its size and every slot's words, spaces aside (a slot a merge covers counts as empty, as the
/// file writes it). Changed in another editor, or another table in its place: a different key.
/// FNV-1a, so the same in every build.
fn table_key(t: &Table) -> u32 {
    fn eat(h: &mut u32, bytes: &[u8]) { for &x in bytes { *h ^= x as u32; *h = h.wrapping_mul(0x0100_0193); } }
    fn words(bs: &[Block], out: &mut String) { for b in bs { out.extend(b.text.text.chars().filter(|c| !c.is_whitespace())); words(&b.children, out); } }
    let mut h = 0x811c_9dc5;
    eat(&mut h, &(t.rows.len() as u32).to_le_bytes());
    eat(&mut h, &(t.ncols() as u32).to_le_bytes());
    for row in &t.rows {
        for cell in row {
            let mut s = String::new();
            if !cell.is_covered() { words(&cell.blocks, &mut s); }
            eat(&mut h, s.as_bytes());
            eat(&mut h, &[0x1f]);
        }
    }
    h
}

/// `table_merges` given back to the tables of `blocks`: only to a table whose key is still the one
/// kept beside its merges (none kept: none given back), and then a merge only where it still fits
/// and the slots it covers are empty, as the file writes them.
pub fn apply_table_merges(blocks: &mut [Block], merges: &[Vec<[u32; 4]>], keys: &[u32]) {
    if keys.len() != merges.len() { return }
    fn walk(blocks: &mut [Block], merges: &[Vec<[u32; 4]>], keys: &[u32], n: &mut usize) {
        for b in blocks {
            if let BlockKind::Table(t) = &mut b.kind {
                let mine = keys.get(*n).is_some_and(|k| *k == table_key(t));
                for &[r, c, rs, cs] in merges.get(*n).filter(|_| mine).map(Vec::as_slice).unwrap_or(&[]) {
                    let (r, c, rs, cs) = (r as usize, c as usize, rs.max(1) as usize, cs.max(1) as usize);
                    if r + rs > t.rows.len() || c + cs > t.ncols() || rs * cs < 2 { continue }
                    let fits = (r..r + rs).all(|row| (c..c + cs).all(|col| {
                        let cell = &t.rows[row][col];
                        !cell.is_covered() && cell.rowspan == 1 && cell.colspan == 1
                            && ((row, col) == (r, c) || cell.blocks.iter().all(|b| b.text.is_empty() && b.children.is_empty() && b.kind.has_text()))
                    }));
                    if fits { t.merge(CellRange { top: r, left: c, bottom: r + rs - 1, right: c + cs - 1 }); }
                }
                *n += 1;
            }
            walk(&mut b.children, merges, keys, n);
        }
    }
    walk(blocks, merges, keys, &mut 0);
}

/// The folded blocks of `blocks` for a Markdown file's Meta (#531), which its text cannot hold.
/// Its blocks have no ids, so each is known by what it says: its kind and text, numbered among
/// blocks that say the same (`fold_keys`). An edit elsewhere, here or in another editor, leaves a
/// fold where it was; one to the block's own text opens it again.
pub fn folds(blocks: &[Block]) -> Vec<String> {
    let mut out = vec![];
    fold_keys(blocks, &mut std::collections::HashMap::new(), &mut |b, key| if b.folded { out.push(key) });
    out
}

/// `folds` given back to the blocks of `blocks` that still say the same, and can still fold.
pub fn apply_folds(blocks: &mut [Block], folds: &[String]) {
    fn walk(blocks: &mut [Block], seen: &mut std::collections::HashMap<String, usize>, folds: &std::collections::HashSet<&str>) {
        for b in blocks {
            if let Some(key) = fold_key(b, seen) && folds.contains(key.as_str()) && fold_holds(b) { b.folded = true; }
            walk(&mut b.children, seen, folds);
        }
    }
    walk(blocks, &mut std::collections::HashMap::new(), &folds.iter().map(String::as_str).collect());
}

/// The code blocks of `blocks` set to wrap, for a Markdown file's Meta (#564), which its text
/// cannot hold either: each known by its `fold_key`.
pub fn wraps(blocks: &[Block]) -> Vec<String> {
    let mut out = vec![];
    fold_keys(blocks, &mut std::collections::HashMap::new(), &mut |b, key| if matches!(b.kind, BlockKind::Code { wrap: true, .. }) { out.push(key) });
    out
}

/// The code blocks of `blocks` set not to wrap, for a Markdown file's Meta when 代码块自动换行 is on
/// (a file read wraps them all then): each known by its `fold_key`.
pub fn unwraps(blocks: &[Block]) -> Vec<String> {
    let mut out = vec![];
    fold_keys(blocks, &mut std::collections::HashMap::new(), &mut |b, key| if matches!(b.kind, BlockKind::Code { wrap: false, .. }) { out.push(key) });
    out
}

/// What a Markdown file's Meta keeps of its code blocks' wrapping, `(wraps, unwraps)`: only those
/// set apart from 代码块自动换行 (`model::code_wrap`), which the rest follow when the file is read.
pub fn wrap_marks(blocks: &[Block]) -> (Vec<String>, Vec<String>) {
    if crate::model::code_wrap() { (vec![], unwraps(blocks)) } else { (wraps(blocks), vec![]) }
}

/// `wraps` given back to the code blocks of `blocks` that still say the same.
pub fn apply_wraps(blocks: &mut [Block], wraps: &[String]) { set_wraps(blocks, wraps, true) }

/// `unwraps` given back.
pub fn apply_unwraps(blocks: &mut [Block], unwraps: &[String]) { set_wraps(blocks, unwraps, false) }

fn set_wraps(blocks: &mut [Block], keys: &[String], on: bool) {
    fn walk(blocks: &mut [Block], seen: &mut std::collections::HashMap<String, usize>, keys: &std::collections::HashSet<&str>, on: bool) {
        for b in blocks {
            if let Some(key) = fold_key(b, seen) && keys.contains(key.as_str()) && let BlockKind::Code { wrap, .. } = &mut b.kind { *wrap = on; }
            walk(&mut b.children, seen, keys, on);
        }
    }
    walk(blocks, &mut std::collections::HashMap::new(), &keys.iter().map(String::as_str).collect(), on);
}

/// The named code blocks of `blocks` for a Markdown file's Meta (#587), which its text cannot
/// hold: each name beside the block's `fold_key`.
pub fn code_captions(blocks: &[Block]) -> Vec<(String, String)> {
    let mut out = vec![];
    fold_keys(blocks, &mut std::collections::HashMap::new(), &mut |b, key| if let BlockKind::Code { caption: Some(c), .. } = &b.kind { out.push((key, c.clone())) });
    out
}

/// `code_captions` given back to the code blocks of `blocks` that still say the same.
pub fn apply_code_captions(blocks: &mut [Block], captions: &[(String, String)]) {
    fn walk(blocks: &mut [Block], seen: &mut std::collections::HashMap<String, usize>, names: &std::collections::HashMap<&str, &str>) {
        for b in blocks {
            if let Some(key) = fold_key(b, seen) && let Some(name) = names.get(key.as_str()) && let BlockKind::Code { caption, .. } = &mut b.kind { *caption = Some(name.to_string()); }
            walk(&mut b.children, seen, names);
        }
    }
    walk(blocks, &mut std::collections::HashMap::new(), &captions.iter().map(|(k, c)| (k.as_str(), c.as_str())).collect());
}

/// Every block that could be folded, in reading order, with its key.
fn fold_keys(blocks: &[Block], seen: &mut std::collections::HashMap<String, usize>, f: &mut impl FnMut(&Block, String)) {
    for b in blocks {
        if let Some(key) = fold_key(b, seen) { f(b, key); }
        fold_keys(&b.children, seen, f);
    }
}

/// A block's key in `folds`: 16 hex digits of the SHA-1 of its kind and text, then `#n` for the
/// n-th block before it that says the same (from 1). Blocks of kinds that never fold have none.
fn fold_key(b: &Block, seen: &mut std::collections::HashMap<String, usize>) -> Option<String> {
    let kind = match b.kind {
        BlockKind::Heading { .. } => "h",
        BlockKind::Bullet | BlockKind::Ordered { .. } | BlockKind::Todo { .. } => "l",
        BlockKind::Text => "p",
        BlockKind::Code { .. } => "c",
        _ => return None,
    };
    let digest = sha1_smol::Sha1::from(format!("{kind}\n{}", b.text.text)).digest().bytes();
    let base: String = digest[..8].iter().map(|x| format!("{x:02x}")).collect();
    let n = seen.entry(base.clone()).or_insert(0);
    *n += 1;
    Some(if *n == 1 { base } else { format!("{base}#{}", *n - 1) })
}

/// Whether a fold on `b` hides anything: a heading's section and a code block's code always; a
/// list item or paragraph only its children.
fn fold_holds(b: &Block) -> bool {
    matches!(b.kind, BlockKind::Heading { .. } | BlockKind::Code { .. }) || !b.children.is_empty()
}

/// A link target that survives the parser: spaces and parentheses escaped.
/// `b` (or a block in it) is a picture whose relative source is not beside the
/// file (`resolve_present` left it) but is the library's own; `absolute`: instead one an older
/// build wrote as this computer's absolute path to a file in the library (#464), asked before
/// the sources are resolved (they are absolute then).
fn stale(b: &Block, opts: &Options, absolute: bool) -> bool {
    let root = opts.library_dir.map(Path::to_path_buf).unwrap_or_else(crate::library_paths::active_or_none);
    let here = |src: &str| !src.contains("://") && !src.starts_with("data:") && {
        let p = Path::new(src);
        if p.fs_is_absolute() != absolute { false }
        else if absolute { crate::paths::portable_in(&PathBuf::from(percent_decode(src)), &root).is_some() } else { crate::paths::resolve(&percent_decode(src), &root).fs_is_file() }
    };
    matches!(&b.kind, BlockKind::Image { src, .. } if here(src)) || b.children.iter().any(|c| stale(c, opts, absolute))
        || matches!(&b.kind, BlockKind::Table(t) if t.rows.iter().flatten().any(|c| c.blocks.iter().any(|c| stale(c, opts, absolute))))
}

/// `resolve_images` for a library Markdown file: a relative source is read
/// from the file's folder when the file is there; otherwise it stays as it
/// was, the library's own (`.assets/…`, as older builds wrote it).
pub fn resolve_present(blocks: &mut [Block], dir: &Path) {
    for b in blocks.iter_mut() {
        resolve_present(&mut b.children, dir);
        if let BlockKind::Table(t) = &mut b.kind {
            for cell in t.rows.iter_mut().flatten() { resolve_present(&mut cell.blocks, dir); }
        }
        let BlockKind::Image { src, .. } = &mut b.kind else { continue };
        if src.contains("://") || src.starts_with("data:") || Path::new(src.as_str()).fs_is_absolute() { continue }
        let path = from_dir(dir, src);
        if path.fs_is_file() || crate::vfs::lazy(&path) { *src = path.to_string_lossy().into_owned(); }
    }
}

/// A callout's first paragraph that is its `[!type] title`: a line all in bold.
fn callout_title(b: &Block) -> bool {
    // (an object in it, written as its words, is so read back: no object keeps it from being one)
    b.kind == BlockKind::Text && b.children.is_empty() && !b.text.text.trim().is_empty() && !b.text.text.contains('\n') && b.text.spans().all(|(_, m)| m.bold)
}

/// `text` sizes a picture Obsidian's way somewhere (`![alt|300](…)`).
fn pipe_widths(text: &str) -> bool {
    static PIPE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r"!\[[^\]\n]*\|\d+(?:x\d+)?\]\(").unwrap());
    PIPE.is_match(text)
}

/// A relative source `src` read from `dir`: percent-decoded, its query off when only that names
/// a file (`found_source`), and with Windows' `\` taken as a separator too when no file has the
/// name as written (a note written on Windows, #469).
fn from_dir(dir: &Path, src: &str) -> PathBuf {
    found_source(src, |s| {
        let s = percent_decode(s);
        let path = crate::paths::lexical(&dir.join(&s));
        if s.contains('\\') && !path.fs_exists() { crate::paths::resolve(&s, dir) } else { path }
    })
}

fn link_target(s: &str) -> String {
    s.replace(' ', "%20").replace('(', "%28").replace(')', "%29")
}

/// Splits off a leading YAML front matter block (`---` … `---`), kept
/// verbatim and written back unchanged.
pub fn front_matter(text: &str) -> (&str, &str) {
    let Some(rest) = text.strip_prefix("---\n").or_else(|| text.strip_prefix("---\r\n")) else { return ("", text) };
    let mut at = text.len() - rest.len();
    for line in rest.split_inclusive('\n') {
        at += line.len();
        if line.trim_end() == "---" {
            let tail = &text[at..];
            let blank = tail.len() - tail.trim_start_matches(['\n', '\r']).len();
            return (&text[..at + blank], &text[at + blank..]);
        }
    }
    ("", text)
}

/// The YAML lines of front matter (`front_matter`'s first part), between its `---`s.
pub fn front_yaml(front: &str) -> &str {
    let Some(rest) = front.strip_prefix("---\n").or_else(|| front.strip_prefix("---\r\n")) else { return "" };
    let body = rest.trim_end_matches(['\n', '\r']);
    match body.rfind('\n') { Some(i) if body[i + 1..].trim_end() == "---" => &rest[..i + 1], _ if body.trim_end() == "---" => "", _ => rest }
}

/// Front matter holding `yaml` (a page's `props`), framed as `disk` (the
/// file's own, maybe none) frames it: `disk` itself when it says the same,
/// its line breaks and the blank lines after it otherwise. None at all when
/// `yaml` says nothing.
pub fn framed_front(yaml: &str, disk: &str) -> String {
    if front_yaml(disk) == yaml && !disk.is_empty() { return disk.to_string() }
    if crate::props::is_empty(yaml) { return String::new() }
    let nl = if disk.contains("\r\n") || disk.is_empty() && yaml.contains("\r\n") { "\r\n" } else { "\n" };
    let tail = disk.trim_end_matches(['\n', '\r']);
    let blank = if disk.is_empty() { "" } else { &disk[tail.len()..] };
    let blank = blank.strip_prefix(nl).unwrap_or(blank);
    let sep = if yaml.ends_with('\n') { "" } else { nl };
    format!("---{nl}{yaml}{sep}---{nl}{blank}")
}

/// When front matter (`front_matter`'s first part) says its page was made
/// and last changed, in unix seconds, for an import to keep. Keys are read
/// in any case, with `-`, `_` and spaces ignored, the first that parses
/// winning: made from `created`, `createdAt`, `date created`,
/// `creation_date`, then `date` (Obsidian, Jekyll, Hugo); changed from
/// `updated`, `modified`, `lastmod`, `updatedAt`, `last_modified`,
/// `last_modified_at`, `date modified`, `date updated`.
pub fn front_matter_times(front: &str) -> (Option<u64>, Option<u64>) {
    const MADE: [&str; 5] = ["created", "createdat", "datecreated", "creationdate", "date"];
    const CHANGED: [&str; 8] = ["updated", "modified", "lastmod", "updatedat", "lastmodified", "lastmodifiedat", "datemodified", "dateupdated"];
    // Top-level `key: value` lines; a value in quotes may hold ` #`.
    let fields: Vec<(String, &str)> = front.lines().skip(1).filter(|l| !l.starts_with([' ', '\t', '#', '-'])).filter_map(|l| {
        let (k, v) = l.split_once(':')?;
        let key: String = k.trim().trim_matches(['"', '\'']).chars().filter(|c| !matches!(c, '-' | '_' | ' ')).flat_map(char::to_lowercase).collect();
        let v = v.trim();
        let v = if v.starts_with(['"', '\'']) { v } else { v.split(" #").next().unwrap_or(v).trim() };
        Some((key, v))
    }).collect();
    let first = |keys: &[&str]| keys.iter().find_map(|k| fields.iter().filter(|(f, _)| f == k).find_map(|(_, v)| crate::time::parse_date(v)));
    (first(&MADE), first(&CHANGED))
}


/// A heading's link anchor, GitHub's way: lower case, letters, digits, `-`
/// and `_` kept (any script), spaces made `-`, everything else dropped.
pub fn heading_slug(text: &str) -> String {
    text.trim().chars().filter_map(|c| match c {
        ' ' => Some('-'),
        c if c.is_alphanumeric() || c == '-' || c == '_' => Some(c),
        _ => None,
    }).flat_map(char::to_lowercase).collect()
}

/// Every heading of `doc` in order with its text and anchor; a repeated
/// anchor gets `-1`, `-2` … the way GitHub numbers them.
pub fn heading_anchors(doc: &Document) -> Vec<(BlockId, String, String)> {
    let mut out: Vec<(BlockId, String, String)> = vec![];
    let mut seen = std::collections::HashMap::<String, usize>::new();
    doc.for_each_block(|b| {
        if !matches!(b.kind, BlockKind::Heading { .. }) { return; }
        let text: String = b.text.text.chars().filter(|c| *c != '\u{FFFC}').collect::<String>().trim().to_string();
        let base = heading_slug(&text);
        let n = seen.entry(base.clone()).or_insert(0);
        let slug = if *n == 0 { base.clone() } else { format!("{base}-{n}") };
        *n += 1;
        out.push((b.id, text, slug));
    });
    out
}

/// The heading `#anchor` (percent-encoded or not, `#` or not) points at: its
/// slug, else its text as typed, letter case aside.
pub fn find_heading(doc: &Document, anchor: &str) -> Option<BlockId> {
    let key = percent_decode(anchor.trim_start_matches('#')).trim().to_lowercase();
    if key.is_empty() { return None; }
    let all = heading_anchors(doc);
    all.iter().find(|h| h.2 == key)
        .or_else(|| all.iter().find(|h| { let t = h.1.to_lowercase(); t == key || t.replace(' ', "-") == key }))
        .map(|h| h.0)
}

/// Relative and `file://` image sources made absolute against `base`.
pub fn resolve_images(blocks: &mut [Block], base: &Path) {
    for b in blocks.iter_mut() {
        resolve_images(&mut b.children, base);
        if let BlockKind::Table(t) = &mut b.kind {
            for cell in t.rows.iter_mut().flatten() {
                resolve_images(&mut cell.blocks, base);
            }
        }
        let BlockKind::Image { src, .. } = &mut b.kind else { continue };
        if src.contains("://") && !src.starts_with("file://") || src.starts_with("data:") {
            continue;
        }
        let path = match file_url(src) {
            Some(p) => p,
            None => from_dir(base, src),
        };
        *src = path.to_string_lossy().to_string();
    }
}



/// The picture formats the editor shows (`src/editor/image.rs`).
const PICTURES: [&str; 6] = ["jpeg", "jpg", "png", "gif", "webp", "bmp"];

/// On import: a paragraph that is just `![[name.png]]` (or `![[name.png|300]]`)
/// — how Obsidian and its exports embed a picture — as that picture. Looked up
/// the way Obsidian does: beside the page, in the vault's attachment folder,
/// at the vault's top, then anywhere in the vault by name, the file with the
/// shortest path (several that short: none, it can't be told which).
/// The vault is the nearest folder above the page holding `.obsidian`, else
/// `root` (the folder being imported). What can't be found or shown
/// (`![[page#heading]]`, a missing file, an svg) stays the text it was.
pub fn wiki_images(blocks: &mut [Block], page_dir: &Path, root: Option<&Path>) {
    let vault = page_dir.ancestors().find(|d| d.join(".obsidian").fs_is_dir()).or(root);
    let attachments = vault.and_then(|v| {
        let f = obsidian_setting(v, "attachmentFolderPath")?;
        let f = f.as_str()?.trim_end_matches('/');
        Some(match f.strip_prefix("./") { Some(r) => page_dir.join(r), None if f == "." => page_dir.to_path_buf(), None => v.join(f.trim_start_matches('/')) })
    });
    let mut by_name: Option<std::sync::Arc<Names>> = None;
    wiki_walk(blocks, &mut |name| {
        let p = Path::new(name);
        let found = [Some(page_dir), attachments.as_deref(), vault].into_iter().flatten().map(|d| d.join(p)).find(|p| p.fs_is_file());
        found.or_else(|| {
            let v = vault?;
            let key = p.file_name()?.to_string_lossy().to_lowercase();
            let names = by_name.get_or_insert_with(|| vault_names(v));
            // A name the folders a person sees have nothing for is looked for
            // in the hidden ones (#227); one they do have stays decided by
            // them, so a copy in `.cache` cannot make it ambiguous.
            match names.get(&key) {
                Some(all) => shortest(all),
                None => shortest(hidden_names(v).get(&key)?),
            }
        })
    });
}

/// Of files with one name, the one with the fewest folders above it; none on a tie.
fn shortest(all: &[PathBuf]) -> Option<PathBuf> {
    let depth = |p: &PathBuf| p.components().count();
    let min = all.iter().map(depth).min()?;
    let mut at = all.iter().filter(|p| depth(p) == min);
    match (at.next(), at.next()) { (Some(one), None) => Some(one.clone()), _ => None }
}

fn wiki_walk(blocks: &mut [Block], find: &mut dyn FnMut(&str) -> Option<PathBuf>) {
    for b in blocks.iter_mut() {
        wiki_walk(&mut b.children, find);
        if let BlockKind::Table(t) = &mut b.kind {
            for cell in t.rows.iter_mut().flatten() { wiki_walk(&mut cell.blocks, find); }
        }
        if !matches!(b.kind, BlockKind::Text) { continue; }
        let Some(inner) = b.text.text.trim().strip_prefix("![[").and_then(|r| r.strip_suffix("]]")) else { continue };
        let (name, size) = inner.split_once('|').map_or((inner, None), |(n, s)| (n, Some(s)));
        // `![[page#heading]]` embeds part of a page, not a file.
        let name = name.trim();
        if name.is_empty() || name.contains(['#', '^']) || name.contains("]]") { continue; }
        let ext = Path::new(name).extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase();
        if !PICTURES.contains(&ext.as_str()) { continue; }
        let Some(path) = find(name) else { continue };
        // `|300` or `|300x200`: the width.
        let width = size.and_then(|s| s.trim().split('x').next()?.trim().parse::<f32>().ok()).filter(|w| *w > 0.);
        b.kind = BlockKind::Image { src_kind: "src".into(), src: path.to_string_lossy().into_owned(), width, height: None, caption: None, crop: None, share: None };
        b.text = RichText::default();
        // centred, as any picture is read (a side would be written back as `<img align>`, #763)
        b.align = Align::Center;
    }
}

/// On reading a library's Markdown page: a paragraph that is just `![[page]]` (a page, or a
/// `.excalidraw` drawing, by name; a picture is `wiki_images`') is a 嵌入 (#831) of it, shown
/// editable; its words stay `![[…]]`, so the file reads and writes as before and a page renamed
/// retargets it as any embed (`retarget_embeds`).
pub fn wiki_page_embeds(blocks: &mut [Block]) {
    for b in blocks.iter_mut() {
        wiki_page_embeds(&mut b.children);
        if b.kind != BlockKind::Text || !b.children.is_empty() || b.text.runs.iter().any(|r| r.marks != Marks::default()) { continue }
        let Some(inner) = b.text.text.trim().strip_prefix("![[").and_then(|r| r.strip_suffix("]]")) else { continue };
        let name = inner.split(['#', '|']).next().unwrap_or(inner).trim();
        if name.is_empty() || name.contains(['[', ']', '^']) || inner.contains('#') { continue }
        let ext = Path::new(name).extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase();
        if !matches!(ext.as_str(), "" | "md" | "excalidraw") && !name.to_ascii_lowercase().ends_with(".excalidraw.md") { continue }
        b.kind = BlockKind::Embed { view: FileView::Preview, height: None };
        b.text = RichText::plain(b.text.text.trim());
    }
}

/// One of the settings Obsidian keeps for `vault` (`.obsidian/app.json`), as written there;
/// None when the vault has no such file or the file does not set it.
pub fn obsidian_setting(vault: &Path, key: &str) -> Option<serde_json::Value> {
    let app: serde_json::Value = serde_json::from_slice(&crate::vfs::read(vault.join(".obsidian").join("app.json")).ok()?).ok()?;
    app.get(key).cloned()
}

/// Whether a new document in `dir` is best a Markdown file: the folder is in
/// an Obsidian vault, or its own files are more Markdown than DocxXML.
pub fn markdown_by_default(dir: &Path) -> bool {
    if dir.ancestors().any(|d| d.join(".obsidian").fs_is_dir()) { return true }
    let (mut md, mut xml) = (0, 0);
    for e in crate::vfs::read_dir(dir).into_iter().flatten().flatten() {
        match e.path().extension().and_then(|x| x.to_str()).map(str::to_ascii_lowercase).as_deref() { Some("md" | "markdown" | "mdown" | "mdx") => md += 1, Some("xml") => xml += 1, _ => {} }
    }
    md > xml
}

static EMBED_RE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r"!\[\[([^\[\]\r\n]+)\]\]").unwrap());

/// Visits each run of words a block holds (not code, a link or an object), in
/// the blocks, their children and table cells; `f` gives a run's new words.
fn walk_words(blocks: &mut [Block], f: &mut dyn FnMut(&str) -> Option<String>) -> bool {
    let mut changed = false;
    for b in blocks.iter_mut() {
        changed |= walk_words(&mut b.children, f);
        if let BlockKind::Table(t) = &mut b.kind {
            for cell in t.rows.iter_mut().flatten() { changed |= walk_words(&mut cell.blocks, f); }
        }
        if matches!(b.kind, BlockKind::Code { .. }) || !b.text.text.contains("![[") { continue; }
        let mut fresh = RichText::default();
        let mut any = false;
        for (r, m) in b.text.spans() {
            let words = &b.text.text[r];
            let new = if m.code || m.link.is_some() || m.inline.is_some() { None } else { f(words) };
            match new {
                Some(new) => { any = true; fresh.push(&new, m.clone()); }
                None => fresh.push(words, m.clone()),
            }
        }
        if any { b.text = fresh; changed = true; }
    }
    changed
}

/// The `![[…]]` embeds a Markdown file says in words (a page, part of one, a
/// PDF, a picture not found; a found picture is an image block): each as written inside the brackets.
pub fn wiki_embeds(blocks: &[Block]) -> Vec<String> {
    fn walk(blocks: &[Block], out: &mut Vec<String>) {
        for b in blocks {
            walk(&b.children, out);
            if let BlockKind::Table(t) = &b.kind { for cell in t.rows.iter().flatten() { walk(&cell.blocks, out); } }
            if matches!(b.kind, BlockKind::Code { .. }) || !b.text.text.contains("![[") { continue; }
            for (r, _) in b.text.spans().filter(|(_, m)| !m.code && m.link.is_none() && m.inline.is_none()) {
                out.extend(EMBED_RE.captures_iter(&b.text.text[r]).map(|c| c[1].to_string()));
            }
        }
    }
    let mut out = vec![];
    walk(blocks, &mut out);
    out
}

/// `retarget_wiki` for `![[…]]` embeds in words: `to` gives an embed's new
/// target (before `#heading` or `|size`), which stay. True if any changed.
pub fn retarget_embeds(blocks: &mut [Block], to: &mut dyn FnMut(&str) -> Option<String>) -> bool {
    walk_words(blocks, &mut |w| {
        let mut hit = false;
        let out = EMBED_RE.replace_all(w, |c: &regex::Captures| {
            let raw = &c[1];
            let cut = raw.find(['#', '|']).unwrap_or(raw.len());
            match to(&raw[..cut]) { Some(t) => { hit = true; format!("![[{t}{}]]", &raw[cut..]) } None => c[0].to_string() }
        }).into_owned();
        hit.then_some(out)
    })
}

/// `[[…]]` links (`quiet-wiki:` as read) whose page moved or was renamed (#522): `to` gives a link's
/// new target (the page and its path, as written before any `#heading` or `|alias`), or None to leave
/// it. The heading and alias stay; a link shown as written (no alias) shows the new target too, so it
/// writes back as `[[new]]`. Code never holds one (it isn't read as a link). True if any changed.
pub fn retarget_wiki(blocks: &mut [Block], to: &mut dyn FnMut(&str) -> Option<String>) -> bool {
    let mut changed = false;
    for b in blocks.iter_mut() {
        changed |= retarget_wiki(&mut b.children, to);
        if let BlockKind::Table(t) = &mut b.kind {
            for cell in t.rows.iter_mut().flatten() { changed |= retarget_wiki(&mut cell.blocks, to); }
        }
        if !b.text.spans().any(|(_, m)| m.link.as_deref().is_some_and(|l| l.starts_with("quiet-wiki:"))) { continue }
        let mut fresh = RichText::default();
        for (r, m) in b.text.spans() {
            let shown = &b.text.text[r];
            let new = m.link.as_deref().and_then(|l| l.strip_prefix("quiet-wiki:")).and_then(|raw| {
                let cut = raw.find(['#', '|']).unwrap_or(raw.len());
                to(&raw[..cut]).map(|target| (format!("{target}{}", &raw[cut..]), raw))
            });
            match new {
                Some((raw2, raw)) => {
                    changed = true;
                    let mut m = m.clone();
                    m.link = Some(format!("quiet-wiki:{raw2}"));
                    fresh.push(if !raw.contains('|') && shown == raw { &raw2 } else { shown }, m);
                }
                None => fresh.push(shown, m.clone()),
            }
        }
        b.text = fresh;
    }
    changed
}

/// A `quiet-wiki:` link (`[[page#heading|alias]]` as read) split into the
/// page and the heading: the last of nested `#a#b`, none for a `#^block`.
pub fn wiki_parts(raw: &str) -> (&str, &str) {
    let target = raw.split('|').next().unwrap_or(raw);
    let (name, anchor) = target.split_once('#').unwrap_or((target, ""));
    let heading = anchor.rsplit('#').next().unwrap_or("").trim();
    (name.trim(), if heading.starts_with('^') { "" } else { heading })
}

/// The vault `[[page]]` links in the file `from` are looked up in: the nearest
/// folder holding `.obsidian`, else the mounted folder it is in, else (in the
/// library) the top folder it is in — where an imported vault lands — else
/// the folder it is in.
pub fn wiki_vault(from: &Path, library: Option<&Path>, mounts: &[PathBuf]) -> PathBuf {
    let dir = from.parent().unwrap_or(from);
    if let Some(v) = dir.ancestors().find(|d| d.join(".obsidian").fs_is_dir()) { return v.to_path_buf(); }
    if let Some(m) = mounts.iter().filter(|m| from.starts_with(m)).max_by_key(|m| m.components().count()) { return m.clone(); }
    if let Some(lib) = library && let Ok(rel) = from.strip_prefix(lib) {
        let mut parts = rel.components();
        return match (parts.next(), parts.next()) { (Some(top), Some(_)) => lib.join(top), _ => lib.to_path_buf() };
    }
    dir.to_path_buf()
}

/// The file `[[name]]` in `from` means, the way Obsidian resolves it: `name`
/// or `name.md`, any file in `vault` whose path ends with it, letter case
/// aside — one in the page's own folder first, then the shortest path; a name
/// starting `./` or `../` is a path from the page's folder. `#heading` and
/// `|alias` are already off (`wiki_parts`); an empty name is the page itself.
/// Only files found in the vault's listing count, so the path has their real
/// letter case (a case-blind disk would open `top.md` for `Top.md`).
pub fn resolve_wiki(name: &str, from: &Path, vault: &Path) -> Option<PathBuf> {
    use std::path::Component;
    let name = name.trim().trim_start_matches('/');
    if name.is_empty() { return Some(from.to_path_buf()); }
    let dir = from.parent()?;
    let mut wanted = vec![format!("{name}.md")];
    if Path::new(name).extension().is_some() { wanted.push(name.to_string()); }
    let norm = |p: &Path| {
        let mut out: Vec<String> = vec![];
        for c in p.components() {
            match c {
                Component::CurDir => {}
                Component::ParentDir => { out.pop(); }
                c => out.push(c.as_os_str().to_string_lossy().to_lowercase()),
            }
        }
        out
    };
    for hidden in [false, true] {
        let names = walk_names(vault, hidden);
        for w in &wanted {
            // A title the library had to rename on import (`:` and the like)
            // is found by the name it was given.
            let mut keys = vec![w.clone()];
            let base = Path::new(w).file_name()?.to_string_lossy().into_owned();
            let stem = base.strip_suffix(".md").unwrap_or(&base);
            let safe = format!("{}{}", crate::library_paths::file_name_for(stem), if base.ends_with(".md") { ".md" } else { "" });
            if safe != base { keys.push(Path::new(w).with_file_name(safe).to_string_lossy().into_owned()); }
            for key in keys {
                let relative = key.starts_with("./") || key.starts_with("../");
                let tail = if relative { norm(&dir.join(&key)) } else { norm(Path::new(&key)) };
                let Some(last) = tail.last() else { continue };
                let found = names.get(last).into_iter().flatten().filter(|p| {
                    let rel = if relative { norm(p) } else { norm(p.strip_prefix(vault).unwrap_or(p)) };
                    if relative { rel == tail } else { rel.len() >= tail.len() && rel[rel.len() - tail.len()..] == tail[..] }
                });
                if let Some(p) = found.min_by_key(|p| (p.parent() != Some(dir), p.components().count(), p.as_os_str().len(), p.as_path())) { return Some(p.clone()); }
            }
        }
    }
    None
}

/// The page `![[name]]` shows (嵌入, #831): `resolve_wiki`'s Markdown page, else a Quiet
/// document (`name.xml`) or a drawing (`name.excalidraw`) by that name, as the library names a
/// page's file by its title; a name that already says its file is just that.
pub fn resolve_wiki_page(name: &str, from: &Path, vault: &Path) -> Option<PathBuf> {
    resolve_wiki(name, from, vault).or_else(|| {
        if Path::new(name.trim()).extension().is_some_and(|e| e.eq_ignore_ascii_case("md")) || name.trim().is_empty() { return None }
        ["xml", "excalidraw"].into_iter().find_map(|ext| resolve_wiki(&format!("{}.{ext}", name.trim()), from, vault))
    })
}

type Names = std::collections::HashMap<String, Vec<PathBuf>>;

/// Every file in `vault` by lower-case name (folders starting with `.` skipped;
/// at most 50 000 entries). Kept a minute: a folder import asks once per page.
fn vault_names(vault: &Path) -> std::sync::Arc<Names> {
    static LAST: std::sync::Mutex<Option<(PathBuf, web_time::Instant, std::sync::Arc<Names>)>> = std::sync::Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((v, t, n)) = &*last && v == vault && t.elapsed().as_secs() < 60 { return n.clone(); }
    let n = std::sync::Arc::new(walk_names(vault, false));
    *last = Some((vault.to_path_buf(), web_time::Instant::now(), n.clone()));
    n
}

/// The same index for the folders the walk above does not go into (#227): a
/// vault may keep every picture in `.attachments` and configure nothing, and
/// `![[name.png]]` still means that file. Asked only for a name the visible
/// folders have nothing for — never to decide one they do have — so a copy in
/// `.cache` or `.stversions` cannot turn a picture that resolved into an
/// ambiguous one. Its own 50 000-entry cap. Kept a minute, like the walk above.
fn hidden_names(vault: &Path) -> std::sync::Arc<Names> {
    static LAST: std::sync::Mutex<Option<(PathBuf, web_time::Instant, std::sync::Arc<Names>)>> = std::sync::Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((v, t, n)) = &*last && v == vault && t.elapsed().as_secs() < 60 { return n.clone(); }
    let n = std::sync::Arc::new(walk_names(vault, true));
    *last = Some((vault.to_path_buf(), web_time::Instant::now(), n.clone()));
    n
}

/// Folders that hold an app's own files, never a vault's attachments: the
/// editor's configuration and local trash, a repository's, this app's library.
const INTERNAL_FOLDERS: [&str; 5] = [".obsidian", ".trash", ".git", ".quiet", ".assets"];

/// `vault` by name. `hidden`: go into the dot-folders the first pass skips,
/// an app's own ones aside. A file whose own name starts with `.` is not a
/// picture anyone wrote, in either pass.
fn walk_names(vault: &Path, hidden: bool) -> Names { scan_names(vault, hidden).0 }

/// Clicked bare links need every candidate, not the shortest or a minute-old index.
/// An incomplete walk cannot establish that a match is unique.
pub fn link_files(name: &str, vault: &Path, wiki: bool) -> Option<Vec<PathBuf>> {
    let mut keys = vec![];
    if !wiki || Path::new(name).extension().is_some() { keys.push(name.to_lowercase()); }
    if wiki {
        keys.push(format!("{name}.md").to_lowercase());
        keys.push(format!("{}.md", crate::library_paths::file_name_for(name)).to_lowercase());
    }
    for hidden in [false, true] {
        let (names, complete) = scan_names(vault, hidden);
        if !complete { return None }
        let mut paths: Vec<_> = keys.iter().filter_map(|k| names.get(k)).flatten().cloned().collect();
        if !paths.is_empty() {
            paths.sort();
            paths.dedup();
            return Some(paths)
        }
    }
    Some(vec![])
}

fn scan_names(vault: &Path, hidden: bool) -> (Names, bool) {
    // `inside`: this folder sits below a hidden one, so what it holds is that
    // folder's content and is walked whatever its own name.
    let (mut out, mut stack, mut seen) = (Names::new(), vec![(vault.to_path_buf(), false)], 0);
    let mut complete = true;
    while let Some((d, inside)) = stack.pop() {
        let Ok(rd) = crate::vfs::read_dir(&d) else { complete = false; continue };
        for e in rd {
            let Ok(e) = e else { complete = false; continue };
            seen += 1;
            if seen > 50_000 { return (out, false); }
            let name = e.file_name().to_string_lossy().into_owned();
            let dotted = name.starts_with('.');
            let Ok(kind) = e.file_type() else { complete = false; continue };
            if kind.fs_is_dir() {
                let enter = inside || if dotted { hidden && !INTERNAL_FOLDERS.contains(&name.to_ascii_lowercase().as_str()) } else { !hidden };
                if enter { stack.push((e.path(), inside || dotted)); }
            } else if kind.fs_is_file() && !dotted {
                out.entry(name.to_lowercase()).or_default().push(e.path());
            }
        }
    }
    (out, complete)
}

// Explicit breaks (a trailing backslash or an inline <br>) carry their
// own line structure. Don't reinterpret them while inferring text groups.
fn group_line(b: &Block, span: (usize, usize)) -> bool {
    b.kind == BlockKind::Text && !b.text.is_empty() && span.1 == span.0 + 1
        && !b.text.text.contains('\n') && !b.text.text.ends_with('\\')
}

/// A blank between two runs of consecutive text lines separates the groups (#676).
/// Give it its own editable row and source line. Ordinary single-paragraph spacing,
/// lists, code, and gaps containing invisible link definitions stay as they were.
fn file_blocks(body: &str) -> (Vec<Block>, Vec<(usize, usize)>) {
    let (blocks, spans) = crate::paste::markdown_to_blocks_with_lines(body, crate::paste::Off { file: true, alt: true, ..Default::default() });
    if blocks.len() < 4 || spans.len() != blocks.len() { return (blocks, spans) }
    let words = |i: usize| group_line(&blocks[i], spans[i]);
    let pair = |i: usize| spans[i].1 == spans[i + 1].0 && words(i) && words(i + 1);
    let mut gaps = (2..blocks.len() - 1).filter(|&i| spans[i - 1].1 < spans[i].0 && pair(i - 2) && pair(i)).peekable();
    if gaps.peek().is_none() { return (blocks, spans) }
    let norm = body.contains('\r').then(|| body.replace("\r\n", "\n").replace('\r', "\n"));
    let lines: Vec<_> = norm.as_deref().unwrap_or(body).split('\n').collect();
    let mut extra = vec![0; blocks.len()];
    for i in gaps {
        // Obsidian saves an extra separator when adjacent text would
        // otherwise become a pipe table. It isn't an editable blank row.
        if crate::paste::pipe_table(&[lines[spans[i - 1].0], lines[spans[i].0]]).is_some() { continue }
        let gap = &lines[spans[i - 1].1..spans[i].0];
        // A huge whitespace run must not allocate one Block per byte. The
        // unrepresented part stays in the original gap on disk.
        if gap.iter().all(|l| l.trim().is_empty()) { extra[i] = gap.len().min(8); }
    }
    let mut out = Vec::with_capacity(blocks.len());
    let mut ranges = Vec::with_capacity(blocks.len());
    for ((b, span), n) in blocks.into_iter().zip(spans).zip(extra) {
        for line in span.0 - n..span.0 {
            out.push(Block::text(""));
            ranges.push((line, line + 1));
        }
        out.push(b);
        ranges.push(span);
    }
    (out, ranges)
}

/// Where a big Markdown file can be read in two parts (the first to show at once, the rest
/// parsed meanwhile), at least `min` bytes in: the start of a `#` heading after a blank line,
/// outside code fences, `$$` blocks and HTML, past the front matter. None where the file has link
/// or footnote definitions (they reach back to links before them) or no such place: read whole.
/// The parts are checked against the whole file once it is parsed (`Editor::take_rest`).
pub fn split_point(text: &str, min: usize) -> Option<usize> {
    let front = text.len() - front_matter(text.trim_start_matches('\u{feff}')).1.len();
    // (`html`: in an HTML block, which this reader keeps whole across blank lines until its closing tag)
    let (mut at, mut fence, mut math, mut blank, mut html, mut closed, mut found) = (0usize, None::<(u8, usize)>, false, true, false, false, None);
    for line in text.split_inclusive('\n') {
        let start = at;
        at += line.len();
        let l = line.trim_end_matches(['\n', '\r']);
        let t = l.trim_start_matches(' ');
        let indent = l.len() - t.len();
        // a definition anywhere: the whole file at once
        if indent <= 3 && t.starts_with('[') && t.contains("]:") { return None }
        if found.is_some() { continue }
        if let Some((c, n)) = fence {
            let run = t.bytes().take_while(|b| *b == c).count();
            if run >= n && t[run..].trim().is_empty() { fence = None }
            blank = false;
            continue
        }
        let run = |c: u8| t.bytes().take_while(|b| *b == c).count();
        let (bt, tl) = (run(b'`'), run(b'~'));
        if bt >= 3 || tl >= 3 { fence = Some(if bt >= 3 { (b'`', bt) } else { (b'~', tl) }); blank = false; continue }
        if t.starts_with("$$") { if !(t.len() > 2 && t.trim_end().ends_with("$$")) { math = !math } blank = false; continue }
        if math { continue }
        if t.is_empty() { blank = true; if closed { html = false } continue }
        if blank && !html && t.starts_with('<') { (html, closed) = (true, false) }
        if html && t.starts_with("</") { closed = true }
        if blank && !html && indent == 0 && start >= min.max(front) && t.starts_with('#') && t.trim_start_matches('#').starts_with(' ') && t.len() - t.trim_start_matches('#').len() <= 6 {
            found = Some(start);
        }
        blank = false;
    }
    found
}

/// A Markdown file as a page: `title` is its name (a Markdown file has no
/// title of its own), the body every line after the front matter. `base`:
/// the folder of a file outside the library, which relative images resolve
/// against.
pub fn parse_file(text: &str, title: &str, base: Option<&Path>) -> Document {
    let text = text.trim_start_matches('\u{feff}');
    let (front, body) = front_matter(text);
    let mut blocks = file_blocks(body).0;
    if let Some(dir) = base {
        resolve_images(&mut blocks, dir);
    }
    if blocks.is_empty() {
        blocks.push(Block::text(""));
    }
    Document { title: RichText::plain(title), icon: None, cover: None, blocks, props: Some(front_yaml(front).to_string()), comments: vec![] }
}

/// `doc` written back as a Markdown file, after the file's `front` matter.
pub fn write_file(doc: &Document, front: &str, base: Option<&Path>) -> String {
    write_file_with(doc, front, &Options { in_place: true, base, ..Default::default() }).text
}

/// In a new file, write groups of short lines with real blank rows (#846).
/// In an existing file only remove a spacer marker when both runs are already
/// tight. Never reflow unrelated paragraphs to make an empty row fit.
fn grouped_lines(body: &str, opts: &Options) -> Option<String> {
    if !body.contains(BLANK) || opts.attach.is_some_and(|a| !a.lines) { return None }
    // Keep an untouched spacer in its original context. A marker elsewhere
    // (even in a code fence) shouldn't force new gaps to use HTML (#846).
    let mut kept = std::collections::HashSet::new();
    if let Some(old) = opts.original.filter(|o| o.contains(BLANK)) {
        let mut prev = None;
        let mut gap = false;
        for line in old.lines().map(str::trim).filter(|l| !l.is_empty()) {
            if line == BLANK { gap = true; continue }
            if gap && let Some(left) = prev { kept.insert((left, line)); }
            prev = Some(line);
            gap = false;
        }
    }
    let fresh = opts.original.is_none_or(|o| front_matter(o.trim_start_matches('\u{feff}')).1.trim().is_empty());
    let (blocks, spans) = crate::paste::markdown_to_blocks_with_lines(body, crate::paste::Off { file: true, alt: true, ..Default::default() });
    if blocks.len() < 5 || blocks.len() != spans.len() { return None }
    let lines: Vec<_> = body.split_inclusive('\n').collect();
    if lines.iter().any(|l| l.strip_suffix("\r\n").unwrap_or(l).contains('\r')) { return None }
    let plain = |i: usize| group_line(&blocks[i], spans[i]);
    let mut remove = vec![false; lines.len()];
    let mut changed = false;
    let spacer = |i: usize| blocks[i].kind == BlockKind::Text && blocks[i].text.is_empty() && lines[spans[i].0].trim_end() == BLANK;
    let mut i = 2;
    while i + 2 < blocks.len() {
        if !spacer(i) { i += 1; continue }
        let start = i;
        while i < blocks.len() && spacer(i) { i += 1; }
        if i + 1 >= blocks.len() { break }
        if ![start - 2, start - 1, i, i + 1].into_iter().all(plain) { continue }
        if kept.contains(&(lines[spans[start - 1].0].trim(), lines[spans[i].0].trim())) { continue }
        if !fresh && (spans[start - 2].1 != spans[start - 1].0 || spans[i].1 != spans[i + 1].0) { continue }
        let mut a = start - 2;
        let mut b = i + 1;
        if fresh {
            while a > 0 && plain(a - 1) { a -= 1; }
            while b + 1 < blocks.len() && plain(b + 1) { b += 1; }
        }
        for j in a..b {
            for k in spans[j].1..spans[j + 1].0 {
                if lines[k].trim().is_empty() { remove[k] = true; }
            }
        }
        for span in &spans[start..i] { remove[span.0] = true; }
        changed = true;
    }
    if !changed { return None }
    let mut out = String::with_capacity(body.len());
    for (line, strip) in lines.into_iter().zip(remove) {
        if !strip { out.push_str(line); }
        else if let Some(rest) = line.strip_prefix(BLANK) { out.push_str(rest); }
    }
    Some(out)
}

/// `write_file` with the copies to make beside a 本机文件 (`Export::files`,
/// relative to the file's folder).
pub fn write_file_with(doc: &Document, front: &str, opts: &Options) -> Export {
    let refs = opts.original.filter(|o| o.contains("]:")).map(|o| crate::paste::link_defs(&o.lines().collect::<Vec<_>>())).filter(|d| !d.is_empty());
    let opts = Options { in_place: true, file: true, library_dir: opts.library_dir, base: opts.base, name: opts.name, copied: opts.copied, original: opts.original, wiki: opts.wiki, dir: opts.dir, mentions: opts.mentions, attach: opts.attach, refs: refs.as_ref(), tables: opts.tables, ..Default::default() };
    let mut w = Writer { opts: &opts, files: vec![], generated: vec![], missing: 0, nest: None };
    let _bare = BareHtml::set(opts.original.is_none());
    let mut pieces = w.pieces(&doc.blocks);
    w.lines(&mut pieces);
    // Empty lines at the very end show nothing (the editor adds one for a click below the text),
    // nor does an empty one with only empty ones indented under it.
    // Those the file being saved ends with are its own, though (`&nbsp;` written last; a line of
    // spaces is none).
    let blank = |p: &Piece| p.text.lines().all(|l| l.trim() == BLANK);
    let own = opts.original.map_or(0, |o| front_matter(o.trim_start_matches('\u{feff}')).1.lines().map(str::trim).filter(|l| !l.is_empty()).rev().take_while(|l| *l == BLANK).count());
    while pieces.iter().rev().take_while(|p| blank(p)).count() > own { pieces.pop(); }
    let canonical = joined(&pieces);
    // Kept lines must still read back as the document; if a kept spacing
    // changes what a neighbour means, try again more strictly, then give up
    // on keeping anything.
    // Edited blocks first keep only the escapes the reader needs (`least_escaped`), then all of them.
    // Only when none of that reads back is the whole file written afresh, and
    // not even then where the fresh form misreads too (a construct the writer
    // cannot say): the file's untouched lines are worth more than a form that is wrong anyway.
    let body = match opts.original {
        Some(original) => [(false, true), (true, true), (false, false), (true, false)].into_iter().map(|(strict, least)| preserve(original, &pieces, &opts, strict, least))
            .find(|body| reads_as(body, &canonical, &opts))
            .unwrap_or_else(|| if reads_as(&canonical, &canonical, &opts) { canonical } else { preserve(original, &pieces, &opts, false, true) }),
        None => canonical,
    };
    let body = grouped_lines(&body, &opts).filter(|s| reads_as(s, &joined(&pieces), &opts)).unwrap_or(body);
    let body = if front.is_empty() { not_front_matter(body) } else { body };
    // (front matter whose closing `---` ends the file has no line break after it to start the body on)
    let text = if body.trim().is_empty() { front.to_string() } else if front.is_empty() || front.ends_with('\n') { format!("{front}{body}") } else { format!("{front}\n{body}") };
    Export { text, files: w.files, generated: vec![], missing: 0 }
}

/// The body of `original` (a whole file) rewritten to `pieces`: a piece
/// that matches one of the file's blocks (same text when written) is that
/// block's lines as they are; between two such neighbours the file's own
/// blank lines stay too. Only changed blocks take the written form.
fn preserve(original: &str, pieces: &[Piece], opts: &Options, strict: bool, least: bool) -> String {
    let (_, body) = front_matter(original.trim_start_matches('\u{feff}'));
    let crlf = body.contains("\r\n");
    let norm = body.replace("\r\n", "\n");
    let mut out = preserve_body(&norm, pieces, opts, strict, least);
    // Link definitions show nothing, so nothing in the editor removes them: those the
    // blocks around them took away go last, for the kept lines that link to them (#598).
    let lines: Vec<&str> = norm.lines().collect();
    let kept: std::collections::HashSet<&str> = out.lines().collect();
    let lost: Vec<&str> = crate::paste::unfenced(&lines).filter(|l| crate::paste::link_def(l).is_some() && !kept.contains(l)).collect();
    // A file of link definitions alone (no blocks): as it is, the blank lines between them too.
    if !lost.is_empty() && out.trim().is_empty() && lines.iter().all(|l| l.trim().is_empty() || crate::paste::link_def(l).is_some()) {
        out = norm.trim_start_matches('\n').to_string();
    } else if !lost.is_empty() {
        let n = out.trim_end().len();
        out.truncate(n);
        out = format!("{out}{}{}\n", if out.is_empty() { "" } else { "\n\n" }, lost.join("\n"));
        // (a file that did not end in a line break still does not)
        if !norm.ends_with('\n') && norm.trim_end().ends_with(lost[lost.len() - 1]) { out.pop(); }
    }
    if crlf { out.replace('\n', "\r\n") } else { out }
}

/// `preserve` of a body (no front matter, `\n` line breaks): the file's, or
/// the lines an edited item's children were written in, dedented (`nested_kept`).
fn preserve_body(norm: &str, pieces: &[Piece], opts: &Options, strict: bool, least: bool) -> String {
    let norm = norm.to_string();
    let (mut blocks, mut spans) = file_blocks(&norm);
    if blocks.len() != spans.len() { return joined(pieces); }
    // A fence left open runs to the end of the file, past its last line break into the nothing after
    // it: its lines end with the file's (which its ending below gives again), not with one more.
    let last = norm.split('\n').count() - norm.ends_with('\n') as usize;
    for (a, b) in &mut spans { (*a, *b) = ((*a).min(last), (*b).min(last)); }
    // As written, before the sources resolve and `![[…]]` embeds are found (as absolute paths):
    // those stay written as they are.
    let absolute: Vec<bool> = blocks.iter().map(|b| opts.dir.is_some() && stale(b, opts, true)).collect();
    if let Some(dir) = opts.base { resolve_images(&mut blocks, dir); }
    if let Some(dir) = opts.dir { resolve_present(&mut blocks, dir); }
    if let Some((dir, vault)) = opts.wiki { wiki_images(&mut blocks, dir, vault); }
    // The file's blocks as written now, each with the lines it came from.
    let mut old: Vec<(String, (usize, usize), bool)> = vec![];
    {
        let mut w = Writer { opts, files: vec![], generated: vec![], missing: 0, nest: None };
        let mut prev_list = false;
        let mut seq = 0u32;
        // `pieces` drops empty blocks; walk the same way to keep each span.
        for ((b, span), absolute) in blocks.iter().zip(&spans).zip(absolute) {
            let list = b.kind.is_list();
            match &b.kind {
                BlockKind::Ordered { seq: Some(n) } => seq = *n,
                BlockKind::Ordered { seq: None } => seq = if prev_list && seq > 0 { seq + 1 } else { 1 },
                _ => seq = 0,
            }
            let s = w.block(b, seq);
            if s.is_empty() && !list { continue; }
            // (as `pieces` writes it: a space first under a list held)
            let s = match s.strip_prefix(' ') { Some(rest) if prev_list && !list && opts.file && b.kind == BlockKind::Text => format!("&#32;{rest}"), _ => s };
            // A picture found only from the library (the file moved, or an older build
            // wrote `.assets/…` or an absolute path) is written again, relative to the file: never kept as it was.
            let s = if absolute || (opts.dir.is_some() && stale(b, opts, false)) { format!("{s}\u{0}") } else { s };
            old.push((s, *span, b.kind == BlockKind::Text && b.children.is_empty()));
            prev_list = list;
        }
    }
    let lines: Vec<&str> = norm.split('\n').collect();
    let text_of = |(a, b): (usize, usize)| lines[a..b].join("\n");
    // Lines `[a, b)` as the text between two blocks (each line plus its newline).
    let gap = |a: usize, b: usize| -> String { std::iter::once("\n".to_string()).chain(lines[a..b].iter().map(|l| format!("{l}\n"))).collect() };
    // Paragraphs `k - 1` and `k` of the file set off by one line break, as
    // Obsidian writes lines: a paragraph edited or added there is too (#463).
    let tight_at = |k: usize| k > 0 && k < old.len() && old[k - 1].2 && old[k].2 && gap(old[k - 1].1.1, old[k].1.0) == "\n";
    let matched = match_pieces(&old.iter().map(|o| o.0.as_str()).collect::<Vec<_>>(), &pieces.iter().map(|p| p.text.as_str()).collect::<Vec<_>>());
    // Where each piece sits in the file: its block, or for an edited one the
    // block it replaced (the next unmatched one), so the spacing around an
    // edit stays the file's too.
    let used: std::collections::HashSet<usize> = matched.iter().flatten().copied().collect();
    let mut at: Vec<Option<usize>> = vec![None; pieces.len()];
    for j in 0..pieces.len() {
        at[j] = matched[j].or_else(|| {
            let next = if j == 0 { 0 } else { at[j - 1]? + 1 };
            (next < old.len() && !used.contains(&next)).then_some(next)
        });
    }
    let mut out = String::new();
    // A paragraph's line whose `\` at its end is its break (`md_blocks`), the paragraph going on under it.
    let breaks = |k: usize| tight_at(k + 1) && { let t = text_of(old[k].1); crate::paste::escaped(t.as_bytes(), t.len()) };
    // What goes after the line just written if the paragraph goes on under it: the break's `\` it had, or one that
    // keeps a `\` ending its words a character. Elsewhere a break would be a character shown, so it isn't written.
    let mut hold_next = String::new();
    for (j, p) in pieces.iter().enumerate() {
        let m = matched[j];
        let end = out.len();
        // A changed paragraph after a paragraph, where the file's are tight:
        // the gap it took over, the one after its neighbour, or at the end
        // the one before that neighbour.
        let sep = if !strict && j > 0 && p.para && pieces[j - 1].para && p.sep == "\n\n"
            && (at[j].is_some_and(tight_at) || at[j - 1].is_some_and(|k| tight_at(k + 1) || (k + 1 == old.len() && tight_at(k)))) { "\n" } else { p.sep };
        match (j, at[j]) {
            (0, Some(0)) => out.push_str(&lines[..old[0].1.0].iter().map(|l| format!("{l}\n")).collect::<String>()),
            (0, _) => {}
            (_, Some(k)) if k > 0 && at[j - 1] == Some(k - 1) => {
                // The file's spacing, when it means the same: tight (one
                // line break) where the written form is tight, loose (a blank
                // line or more) where it is loose. Otherwise `- a` and a new
                // paragraph `b` would join, or one list read back as two.
                let g = gap(old[k - 1].1.1, old[k].1.0);
                let (lines, tight) = (g.matches('\n').count(), sep == "\n");
                let edited = m.is_none() || matched[j - 1].is_none();
                // Two lists the file set apart (`* a`, blank, `+ b`; `1)` then `1.`) stay apart: Obsidian reads them as two.
                let lists = pieces[j - 1].list && p.list;
                // Paragraphs Obsidian's lines hold apart either way keep the file's spacing, edited or not.
                let soft = Writer { opts, files: vec![], generated: vec![], missing: 0, nest: None }.soft(&pieces[j - 1], p);
                // An HTML block keeps the file's spacing to its neighbour too, edited or not (`<div>`
                // right under a paragraph, `</details>` right under its words, as Obsidian users write them).
                let html = pieces[j - 1].html || p.html;
                let keep = if soft || html && !strict { true } else if strict { (lines == 1) == tight } else { !edited || ((!tight || lists) && lines >= 2) };
                out.push_str(if keep { &g } else { sep });
            }
            _ => out.push_str(sep),
        }
        let hold = std::mem::take(&mut hold_next);
        if p.para && &out[end..] == "\n" { out.insert_str(end, &hold); }
        match m {
            Some(k) if breaks(k) => {
                let t = text_of(old[k].1);
                let words = t[..t.len() - 1].trim_end();
                out.push_str(words);
                hold_next = t[words.len()..].to_string();
            }
            // A group shortened to a single line can no longer carry a real
            // spacer. The strict retry keeps the row without rewriting the file.
            Some(k) if strict && p.text == BLANK && lines[old[k].1.0].trim().is_empty() => out.push_str(BLANK),
            Some(k) => out.push_str(&text_of(old[k].1)),
            None => {
                let was = at[j].map(|k| text_of(old[k].1)).unwrap_or_default();
                let edited = |text: &str, was: &str| if least { least_escaped(&as_written(text, was, opts), text, was, opts) } else { text.to_string() };
                match p.nest.as_deref().and_then(|(head, kids)| nested_kept(head, kids, &was, at[j].map(|k| old[k].0.as_str()), opts, strict, least, &edited)) {
                    Some(s) => out.push_str(&s),
                    None => out.push_str(&edited(&p.text, &was)),
                }
                if p.para && at[j].is_some_and(breaks) { hold_next.push('\\'); }
            }
        }
        if p.para && hold_next.is_empty() && crate::paste::escaped(out.as_bytes(), out.len()) { hold_next.push('\\'); }
    }
    // The file's own ending when its last block is still last.
    match (at.last().copied().flatten(), old.last()) {
        (Some(k), Some((_, (_, end), _))) if k + 1 == old.len() => {
            let tail = lines[*end..].join("\n");
            out.push('\n');
            out.push_str(&tail);
            if !out.ends_with('\n') { out.push('\n'); }
        }
        _ if out.is_empty() => {}
        _ => {
            let n = out.trim_end().len();
            out.truncate(n);
            out.push('\n');
        }
    }
    // A file that did not end in a line break still does not.
    if !norm.trim().is_empty() && !norm.ends_with('\n') && out.ends_with('\n') && !out.ends_with("\n\n") { out.pop(); }
    out
}

/// An edited block with children (`head`, its line, and `kids`, its children's
/// pieces) over `was`, the lines of the block it replaces (`was_written`, that
/// block as written now): the children kept as `preserve` keeps a file's blocks,
/// in the file's own indent, and the blank lines between them and the line
/// kept too (#562). None where `was` is not one line over children set in
/// by one indent, or the line is several.
#[allow(clippy::too_many_arguments)]
fn nested_kept(head: &str, kids: &[Piece], was: &str, was_written: Option<&str>, opts: &Options, strict: bool, least: bool, edited: &dyn Fn(&str, &str) -> String) -> Option<String> {
    let (was_head, rest) = was.split_once('\n')?;
    if head.contains('\n') || rest.trim().is_empty() { return None; }
    let first = rest.lines().find(|l| !l.trim().is_empty())?;
    let prefix = &first[..first.len() - first.trim_start().len()];
    if prefix.is_empty() || !rest.lines().all(|l| l.trim().is_empty() || l.starts_with(prefix)) { return None; }
    let inner: String = rest.lines().map(|l| l.strip_prefix(prefix).unwrap_or("")).collect::<Vec<_>>().join("\n");
    let kids = preserve_body(&inner, kids, opts, strict, least);
    let kids = kids.trim_end_matches('\n').lines().map(|l| if l.is_empty() { String::new() } else { format!("{prefix}{l}") }).collect::<Vec<_>>().join("\n");
    // The line as it was when only the children changed.
    let head = if was_written.and_then(|w| w.lines().next()) == Some(head) { was_head.to_string() } else { edited(head, was_head) };
    Some(format!("{head}\n{kids}"))
}

/// `text` (one block as written) in the ways `was` (the lines of the block it
/// replaces) wrote the same things: `*` or `+` items, `1)`, `[X]`, tabs for
/// nesting, a `~~~` fence, a language by the name the file gave it (`js`).
/// Each only where it reads back the same.
fn as_written(text: &str, was: &str, opts: &Options) -> String {
    if was.is_empty() { return text.to_string(); }
    let canonical = format!("{}\n", text.trim_end());
    let mut out = text.to_string();
    let try_it = |out: &mut String, next: String| if reads_as(&next, &canonical, opts) { *out = next };
    let was_t = was.trim_start();
    // Each item's marker, line by line where the lines pair up: `*` or `+`,
    // the number and `)` of `1)`, `[X]`.
    let (new_lines, was_lines): (Vec<&str>, Vec<&str>) = (out.lines().collect(), was.lines().collect());
    if new_lines.len() == was_lines.len() {
        let marker = |l: &str| -> Option<(usize, usize)> {
            let t = l.trim_start();
            let at = l.len() - t.len();
            let n = t.bytes().take_while(u8::is_ascii_digit).count();
            let len = if t.starts_with(['-', '*', '+']) { 1 } else if (1..=9).contains(&n) && t[n..].starts_with(['.', ')']) { n + 1 } else { return None };
            t[len..].starts_with([' ', '\t']).then_some((at, len))
        };
        let next = new_lines.iter().zip(&was_lines).map(|(l, w)| match (marker(l), marker(w)) {
            (Some((a, n)), Some((b, m))) => {
                let mut line = format!("{}{}{}", &l[..a], &w[b..b + m], &l[a + n..]);
                let box_at = a + m + 1;
                if line.get(box_at..box_at + 3) == Some("[x]") && w.get(b + m + 1..b + m + 4) == Some("[X]") { line.replace_range(box_at..box_at + 3, "[X]"); }
                line
            }
            _ => l.to_string(),
        }).collect::<Vec<_>>().join("\n");
        try_it(&mut out, next);
    }
    // A quote or callout whose lines went on without `>` blank lines between them.
    let blank_quote = |l: &str| !l.is_empty() && l.trim_end().chars().all(|c| c == '>' || c == ' ');
    if was_t.starts_with('>') && !was.lines().any(blank_quote) && out.lines().any(blank_quote) {
        let next = out.lines().filter(|l| !blank_quote(l)).collect::<Vec<_>>().join("\n");
        try_it(&mut out, next);
    }
    // A table's alignment row, as the file drew it.
    if let (Some(row), Some(was_row)) = (out.lines().nth(1), was.lines().nth(1)) && out.starts_with('|') && was_t.starts_with('|') {
        // By what each column reads as: `:--` and `--` are both the left.
        let aligns = |r: &str| -> Option<Vec<u8>> {
            let cells: Vec<&str> = r.trim().trim_matches('|').split('|').map(str::trim).collect();
            let rule = |c: &&str| !c.is_empty() && c.trim_matches(':').chars().all(|x| x == '-');
            cells.iter().all(rule).then(|| cells.iter().map(|c| match (c.starts_with(':'), c.ends_with(':')) { (true, true) => 2, (false, true) => 1, _ => 0 }).collect())
        };
        if aligns(row).is_some() && aligns(row) == aligns(was_row) && row != was_row {
            let next = out.replacen(row, was_row, 1);
            try_it(&mut out, next);
        }
    }
    // Nesting by tabs, as Obsidian writes it.
    if was.lines().any(|l| l.starts_with('\t')) && !was.lines().any(|l| l.starts_with("    ")) {
        let next = out.lines().map(|l| { let n = (l.len() - l.trim_start_matches(' ').len()) / 4; format!("{}{}", "\t".repeat(n), &l[n * 4..]) }).collect::<Vec<_>>().join("\n");
        try_it(&mut out, next);
    }
    // A fence: `~~~`, and the language's name as the file wrote it.
    if let (Some(first), Some(was_first)) = (out.lines().next().filter(|l| l.starts_with("```")), was_t.lines().next()) {
        let label = first.trim_start_matches('`');
        let was_label = was_first.trim_start_matches(['`', '~']).split_whitespace().next().unwrap_or("");
        let mut next = out.clone();
        if !label.is_empty() && label != was_label && crate::lang::from_token(label) == crate::lang::from_token(was_label) {
            next = next.replacen(first, &format!("{}{was_label}", &first[..first.len() - label.len()]), 1);
        }
        if was_first.starts_with("~~~") && !out.contains("~~~") && next.ends_with("```") {
            let ticks = first.len() - label.len();
            next = format!("{}{}{}", "~".repeat(ticks), &next[ticks..next.len() - ticks], "~".repeat(ticks));
        }
        try_it(&mut out, next);
    }
    // Reference links as the file wrote them (`[text][label]`), not as `[text](url)` (#598).
    if let Some(refs) = opts.refs {
        for (raw, text, url) in crate::paste::with_refs(refs, || crate::paste::ref_links(was)) {
            let head = format!("[{text}](");
            let Some(at) = out.find(&head) else { continue };
            let Some(end) = out[at + head.len()..].find(')').map(|e| at + head.len() + e + 1) else { continue };
            if !out[at + head.len()..end - 1].trim_matches(['<', '>']).contains(url.as_str()) { continue }
            let next = format!("{}{raw}{}", &out[..at], &out[end..]);
            try_it(&mut out, next);
        }
    }
    out
}

/// `text` (one block as written) without the backslash escapes it reads
/// back the same without: what this reader takes as words (`- [/]`,
/// `#my_tag`, `<mark>`, `^[note]`) another app may take as syntax, and an
/// edited block of a file says it as the file did. Escapes are tried one
/// by one, the first 64 of them; the rest stay. An escape `was` (the
/// block's lines before the edit) has before the same words stays too: the
/// author wrote `\<b>` to show the tag.
fn least_escaped(text: &str, canonical: &str, was: &str, opts: &Options) -> String {
    let escapes = |s: &str| -> Vec<usize> {
        let mut at = vec![];
        let mut it = s.char_indices().peekable();
        while let Some((i, c)) = it.next() {
            if c == '\\' && it.peek().is_some_and(|(_, n)| n.is_ascii_punctuation()) { at.push(i); it.next(); }
        }
        at
    };
    // An escape and the words after it, up to 12 bytes (fewer at the end of the block).
    let key = |s: &str, i: usize| { let mut e = (i + 12).min(s.len()); while !s.is_char_boundary(e) { e -= 1; } s[i..e].to_string() };
    let written: Vec<String> = escapes(was).into_iter().map(|i| key(was, i)).collect();
    let at: Vec<usize> = escapes(text).into_iter().filter(|&i| !written.iter().any(|k| text[i..].starts_with(k.as_str()))).collect();
    if at.is_empty() { return text.to_string(); }
    let canonical = format!("{}\n", canonical.trim_end());
    let without = |drop: &[usize]| -> String {
        let mut out = String::with_capacity(text.len());
        let mut last = 0;
        for &i in drop { out.push_str(&text[last..i]); last = i + 1; }
        out.push_str(&text[last..]);
        out
    };
    let ok = |drop: &[usize]| reads_as(&without(drop), &canonical, opts);
    if ok(&at) { return without(&at); }
    let mut drop: Vec<usize> = vec![];
    for &i in at.iter().take(64) {
        drop.push(i);
        if !ok(&drop) { drop.pop(); }
    }
    without(&drop)
}

/// Pieces joined as written.
fn joined_raw(pieces: &[Piece]) -> String {
    pieces.iter().flat_map(|p| [p.sep, p.text.as_str()]).collect()
}

/// Pieces joined as written, ending in one line break.
fn joined(pieces: &[Piece]) -> String {
    pieces.iter().flat_map(|p| [p.sep, p.text.as_str()]).collect::<String>().trim_end().to_string() + "\n"
}

/// Whether `body` reads back as the blocks that were written as `canonical`.
fn reads_as(body: &str, canonical: &str, opts: &Options) -> bool {
    let read = || file_blocks(body).0;
    let mut blocks = match opts.refs { Some(r) => crate::paste::with_refs(r, read), None => read() };
    if let Some(dir) = opts.base { resolve_images(&mut blocks, dir); }
    if let Some(dir) = opts.dir { resolve_present(&mut blocks, dir); }
    if let Some((dir, vault)) = opts.wiki { wiki_images(&mut blocks, dir, vault); }
    let mut w = Writer { opts, files: vec![], generated: vec![], missing: 0, nest: None };
    let mut pieces = w.pieces(&blocks);
    w.lines(&mut pieces);
    joined(&pieces) == canonical
}

/// For each new piece, the old one it is (longest common subsequence of
/// equal texts). The unchanged start and end are matched first, so a
/// typical edit leaves a small middle; a huge middle is left unmatched.
fn match_pieces(old: &[&str], new: &[&str]) -> Vec<Option<usize>> {
    let mut out = vec![None; new.len()];
    let mut a = 0;
    while a < old.len() && a < new.len() && old[a] == new[a] { out[a] = Some(a); a += 1; }
    let (mut eo, mut en) = (old.len(), new.len());
    while eo > a && en > a && old[eo - 1] == new[en - 1] { eo -= 1; en -= 1; out[en] = Some(eo); }
    let (o, n) = (&old[a..eo], &new[a..en]);
    if o.is_empty() || n.is_empty() || o.len() * n.len() > 4_000_000 { return out; }
    // lcs[i][j]: the longest common subsequence of o[i..] and n[j..].
    let w = n.len() + 1;
    let mut lcs = vec![0u32; (o.len() + 1) * w];
    for i in (0..o.len()).rev() {
        for j in (0..n.len()).rev() {
            lcs[i * w + j] = if o[i] == n[j] { lcs[(i + 1) * w + j + 1] + 1 } else { lcs[(i + 1) * w + j].max(lcs[i * w + j + 1]) };
        }
    }
    let (mut i, mut j) = (0, 0);
    while i < o.len() && j < n.len() {
        if o[i] == n[j] { out[a + j] = Some(a + i); i += 1; j += 1; }
        else if lcs[(i + 1) * w + j] >= lcs[i * w + j + 1] { i += 1; }
        else { j += 1; }
    }
    out
}

fn table(t: &Table, file: bool, files: &mut impl FnMut(&InlineKind) -> Option<String>) -> String {
    let cols = t.rows.iter().map(|r| r.len()).max().unwrap_or(0).max(1);
    let mut cell = |c: &TableCell| {
        // Flatten containers before deciding how to escape a cell. Without a to-do the
        // reader parses all lines together, so two literal dollars can form one equation.
        let mut flat = Vec::new();
        let nested = c.blocks.iter().any(|b| !b.children.is_empty() || matches!(b.kind, BlockKind::Table(_)));
        if nested {
            let mut stack: Vec<_> = c.blocks.iter().rev().collect();
            while let Some(b) = stack.pop() {
                stack.extend(b.children.iter().rev());
                if let BlockKind::Table(nested) = &b.kind {
                    stack.extend(nested.rows.iter().flatten().rev().flat_map(|c| c.blocks.iter().rev()));
                    continue
                }
                if b.text.is_empty() && !b.children.is_empty() && !matches!(b.kind, BlockKind::Todo { .. }) { continue }
                flat.push(b);
            }
        }
        let plain = if nested { &[][..] } else { &c.blocks[..] };
        let blocks = || plain.iter().chain(flat.iter().copied());
        let s = if blocks().any(|b| matches!(b.kind, BlockKind::Todo { .. })) {
            // A cell with a to-do: a block a line, `<br>` between, a to-do's marked `[ ]` / `[x]`, an
            // empty line an empty paragraph; each line written alone, as it is read back (a block's
            // own line breaks start blocks then: Loss::LineBreaks).
            let mut lines = vec![];
            for b in blocks() {
                let mut at = 0;
                for (n, line) in b.text.text.split('\n').enumerate() {
                    let s = inline(&b.text.slice(at..at + line.len()), files);
                    at += line.len() + 1;
                    lines.push(match b.kind {
                        BlockKind::Todo { done } if n == 0 => format!("{}{}{s}", if done { "[x]" } else { "[ ]" }, if s.is_empty() { "" } else { " " }),
                        _ => s,
                    });
                }
            }
            lines.join("<br>").replace('|', "\\|")
        } else {
            // Its paragraphs are lines of one (`<br>` between), as read back: written as one, escaped alike.
            let mut text = RichText::default();
            for (i, b) in blocks().filter(|b| nested || !inline(&b.text, files).is_empty()).enumerate() {
                if i > 0 { text.push("\n", Marks::default()) }
                text.append(&b.text);
            }
            inline(&text, files).replace('|', "\\|")
        };
        // A reader drops the spaces around a cell's words: a file holds them (`&#32;`).
        if file { hold_end(hold_lead(s, true)) } else { s }
    };
    let mut row = |r: &Vec<TableCell>| {
        let mut cells: Vec<String> = r.iter().map(&mut cell).collect();
        cells.resize(cols, String::new());
        format!("| {} |", cells.join(" | "))
    };
    // A column's alignment is its cells' most common one (ties go to the
    // header's), so a row added since keeps the column as it was.
    let sep = |c: usize| {
        let of = |r: &Vec<TableCell>| r.get(c).and_then(|x| x.blocks.first()).map(|b| b.align);
        let n = |a| t.rows.iter().filter(|r| of(r) == Some(a)).count();
        let head = t.rows.first().and_then(of).unwrap_or_default();
        let a = [Align::Left, Align::Center, Align::Right].into_iter().fold(head, |best, a| if n(a) > n(best) { a } else { best });
        match a {
            Align::Left => " --- |",
            Align::Center => " :---: |",
            Align::Right => " ---: |",
            // Markdown has no justified column; the cell loses it (Loss::Align).
            Align::Justify => " --- |",
        }
    };
    let mut lines = vec![];
    let mut rows = t.rows.iter();
    match rows.next() {
        Some(r) => lines.push(row(r)),
        None => lines.push(row(&vec![])),
    }
    lines.push(format!("|{}", (0..cols).map(sep).collect::<String>()));
    lines.extend(rows.map(row));
    let body = lines.join("\n");
    // 表注: Markdown has no caption slot of its own; a plain line above the
    // table, then a blank line, keeps the text (and its `$…$` source) beside
    // the table without claiming a new syntax.
    // Its words are escaped as a paragraph's are, reading back as one (its `$…$` as they are).
    match t.caption.as_deref().map(str::trim).filter(|c| !c.is_empty()) {
        Some(c) => {
            static MATH: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r"\$[^$\r\n]+\$").unwrap());
            let (mut out, mut end) = (String::new(), 0);
            for m in MATH.find_iter(c) {
                out.push_str(&escape(&c[end..m.start()]));
                out.push_str(m.as_str());
                end = m.end();
            }
            out.push_str(&escape(&c[end..]));
            format!("{}\n\n{body}", hold_start(out))
        }
        None => body,
    }
}

fn indent(s: &str, prefix: &str) -> String {
    s.lines()
        .map(|l| if l.is_empty() && prefix.trim().is_empty() { String::new() } else { format!("{prefix}{l}").trim_end().to_string() })
        .collect::<Vec<_>>()
        .join("\n")
}

use crate::paste::BLANK;

/// `s` with its last character as a character reference when it is a space
/// (a no-break space, a tab): a reader drops the end of a line's spaces, and
/// a line of only spaces is a blank one.
fn hold_end(s: String) -> String {
    match s.chars().next_back().filter(|c| c.is_whitespace()) {
        Some(c) => format!("{}&#{};", &s[..s.len() - c.len_utf8()], c as u32),
        None => s,
    }
}

/// `s` with the spaces and tabs it starts with as character references where a reader drops
/// them: all of them (no-break spaces too) after a heading's or an item's marker (`all`), a
/// paragraph's tabs (its spaces a file keeps).
fn hold_lead(s: String, all: bool) -> String {
    let n = s.len() - if all { s.trim_start() } else { s.trim_start_matches([' ', '\t']) }.len();
    if n == 0 || !all && !s[..n].contains('\t') { return s }
    format!("{}{}", s[..n].chars().map(|c| format!("&#{};", c as u32)).collect::<String>(), &s[n..])
}

/// `s` (a block's text as written) with what would open another block at
/// its start escaped: `# `, `> `, `- `, `+ `, `1. `, `1) `, `---`; after spaces too, which a
/// file keeps at a paragraph's start but are no indentation to a reader.
fn hold_start(s: String) -> String {
    // (no-break spaces too: a reader trims a line of them)
    let lead = s.len() - s.trim_start().len();
    if lead > 0 { return format!("{}{}", &s[..lead], hold_start(s[lead..].to_string())) }
    let rest = |n: usize| s[n..].chars().next().is_none_or(|c| c == ' ' || c == '\t');
    let digits = s.bytes().take_while(u8::is_ascii_digit).count();
    let hashes = s.bytes().take_while(|&b| b == b'#').count();
    let at = if hashes > 0 && rest(hashes) || s.starts_with('>')
        || (s.starts_with('-') || s.starts_with('+')) && (rest(1) || s.trim_end().chars().all(|c| c == '-' || c == ' ')) { Some(0) }
        else if (1..=9).contains(&digits) && matches!(s.as_bytes().get(digits), Some(b'.' | b')')) && rest(digits + 1) { Some(digits) }
        else { None };
    match at { Some(i) => format!("{}\\{}", &s[..i], &s[i..]), None => s }
}

thread_local! {
    /// HTML among a block's words is written bare (`<kbd>`, as GitHub shows it): but for a file
    /// saved over itself, where `least_escaped` takes off the escapes the file didn't write and
    /// keeps those it did (`\<b>`, to show the tag).
    static BARE_HTML: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
}

/// `BARE_HTML` while alive, then as it was.
struct BareHtml(bool);
impl BareHtml { fn set(on: bool) -> Self { BareHtml(BARE_HTML.with(|b| b.replace(on))) } }
impl Drop for BareHtml { fn drop(&mut self) { BARE_HTML.with(|b| b.set(self.0)) } }

/// An HTML tag a reader takes for a mark or a break (`<u>`, `</u>`, `<br>`), not words.
fn html_mark(tag: &str) -> bool {
    let name: String = tag.trim_start_matches(['<', '/']).chars().take_while(char::is_ascii_alphanumeric).collect::<String>().to_ascii_lowercase();
    name == "u" || name == "br"
}

fn escape(s: &str) -> String {
    escape_in(s, 0..s.len())
}

/// `escape` for `line[r]`, with the words around it in the line.
fn escape_in(line: &str, r: std::ops::Range<usize>) -> String {
    let mut out = String::with_capacity(r.len());
    for (i, c) in line[r.clone()].char_indices().map(|(i, c)| (r.start + i, c)) {
        // (a `$` wherever it might open an equation, the marks written around these words being
        // where one may start or end: money too, `$5` being one up to a `$` after it)
        // (a line break is written `<br>`: no space)
        // (and one only where a `$` after it might close it)
        let opens = |i: usize| (i == r.start || crate::paste::math_boundary(line[..i].chars().last())) && !line[i + 1..].starts_with(' ')
            && line[i + 1..].contains('$');
        // (but money, `$5 and $10`, stays as typed: the words up to the next `$` are this run's,
        // with no marks between, that `$` is written bare, and the reader takes `$5` for money)
        let money = || line[i + 1..].starts_with(|c: char| c.is_ascii_digit())
            && line[i + 1..].find('$').map(|k| i + 1 + k).is_some_and(|j| j < r.end && !opens(j) && !line[..j].ends_with('$')
                && crate::paste::math_at(line[..i].chars().last(), &line[i..]).is_none());
        let math = || opens(i) && !money()
            // (right after an equation's, it would keep that one from closing)
            || line[..i].ends_with('$');
        // (HTML among words reads back as these words, but for `<u>` and `<br>`, read as marks)
        let html = || c == '<' && BARE_HTML.with(std::cell::Cell::get) && crate::paste::inline_html(&line[i..]).is_some_and(|n| i + n <= r.end && !html_mark(&line[i..i + n]));
        if matches!(c, '\\' | '*' | '_' | '`' | '[' | ']' | '~') || c == '<' && !html() || c == '&' && crate::paste::char_ref(&line[i..]).is_some() || c == '$' && math() {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

#[derive(PartialEq, Clone, Default)]
struct Md {
    bold: bool,
    italic: bool,
    strike: bool,
    underline: bool,
    code: bool,
    link: Option<String>,
    /// An equation: its own run, written as it is (escaping would change the LaTeX).
    math: bool,
}

fn inline(t: &RichText, files: &mut impl FnMut(&InlineKind) -> Option<String>) -> String {
    // Merge runs that only differ in marks Markdown can't express (colors).
    let mut runs: Vec<(Md, String)> = vec![];
    let mut display_math = false;
    for (r, m) in t.spans() {
        let mut button = None;
        let s = match m.inline.as_ref().and_then(Inline::equation) {
            Some(src) if src.contains('\n') => {
                display_math = true;
                t.text[r].chars().map(|_| format!("$$\n{src}\n$$")).collect()
            }
            // (an empty one has no Markdown: `$$` is words, or opens one that takes in what follows)
            Some(src) if src.trim().is_empty() => String::new(),
            // (spaces just inside the `$`s would make it words: `$ x $` reads as text, #752)
            Some(src) => t.text[r].chars().map(|_| format!("${}$", src.trim())).collect(),
            None => match &m.inline {
                Some(Inline { kind: InlineKind::Footnote(id), .. }) => t.text[r].chars().map(|_| format!("[^{id}]")).collect(),
                Some(Inline { kind: InlineKind::File(f), .. }) => t.text[r].chars().map(|_| f.name.clone()).collect(),
                Some(obj) => {
                    // An 打开超链接 button exports as a link.
                    let (text, link) = crate::docxml::raw_summary(&obj.xml);
                    // (its words written as a link's, not as words with brackets in them)
                    button = link.filter(|l| matches!(obj.kind, InlineKind::Button(_)) && crate::paste::link_ok(l));
                    t.text[r].chars().map(|_| text.clone()).collect()
                }
                None => t.text[r].to_string(),
            },
        };
        let file_link = m.inline.as_ref().and_then(|obj| match &obj.kind { InlineKind::File(_) | InlineKind::DocLink(_) => files(&obj.kind), _ => None });
        let md = Md {
            bold: m.bold,
            italic: m.italic,
            strike: m.strike,
            underline: m.underline,
            code: m.code,
            link: file_link.or(button).or_else(|| m.link.clone().filter(|url| crate::paste::link_ok(url) || crate::paste::relative_link(url) || url.starts_with("quiet-wiki:") || crate::paste::outside_link(url))),
            math: m.inline.as_ref().and_then(Inline::equation).is_some(),
        };
        match runs.last_mut() {
            Some((last, text)) if *last == md && !md.math => text.push_str(&s),
            _ => runs.push((md, s)),
        }
    }
    let mut out = String::new();
    // (the spaces the last run kept outside its markers, to take back in when the next goes on with them)
    let mut held_next = 0;
    // (where the words the last runs wrote start: an address running on is looked for there)
    let mut last_at = 0;
    // (the line's words, for what they hold across runs: an equation's `$`s)
    let line: String = runs.iter().map(|(_, s)| s.as_str()).collect();
    let mut off = 0;
    for (m, s) in runs {
        let at = off;
        off += s.len();
        // (only just after it: a run written other than below keeps none)
        let mut held = std::mem::take(&mut held_next);
        // (none after a run written other than below, or as a link or code: no words of an address)
        let from = std::mem::replace(&mut last_at, usize::MAX);
        if s.is_empty() {
            continue;
        }
        // A `!` just before a link would make it a picture (`![…](…)`, `![[…]]`).
        let bang = |out: &mut String| if out.ends_with('!') && out.bytes().rev().skip(1).take_while(|&c| c == b'\\').count() % 2 == 0 { out.insert(out.len() - 1, '\\') };
        if let Some(raw) = m.link.as_deref().and_then(|l| l.strip_prefix("quiet-wiki:")) {
            bang(&mut out);
            let (target, label) = raw.split_once('|').unwrap_or((raw, raw));
            if s == label { out.push_str(&format!("[[{raw}]]")); }
            else { out.push_str(&format!("[[{target}|{s}]]")); }
            continue;
        }
        // Emphasis markers must hug the text: keep outer spaces outside (code's are its own).
        let own = m.code && !s.trim().is_empty();
        let body = if own { s.as_str() } else { s.trim() };
        let mut lead = if own { "" } else { &s[..s.len() - s.trim_start().len()] };
        let trail = if own { "" } else { &s[s.trim_end().len()..] };
        if m.math {
            // (an address before it would run on into its `$`)
            let _ = run_on(&mut out, from, &s);
            out.push_str(&s);
            continue;
        }
        if body.is_empty() {
            out.push_str(&s);
            // (emphasised spaces alone: between two runs of it, which take them in)
            if m.bold || m.italic || m.strike || m.underline { held_next = held + s.len() }
            continue;
        }
        // A bare address reads back as this link (in bold or the like too): written so again.
        // (an address with `(` or `)` in it, as written in a link, `%28`/`%29`, is the same address)
        let bare = m.link.as_ref().map(|url| url.replace("%28", "(").replace("%29", ")")).is_some_and(|url| !m.code && !body.contains(char::is_whitespace)
            && (url == body && (body.starts_with("https://") || body.starts_with("http://")) || body.starts_with("www.") && url == format!("https://{body}")));
        // (an address in it written as a link: no words of one after for the next run to look at)
        let mut wrapped = false;
        let mut x = if bare {
            body.to_string()
        } else if m.code {
            // Longer than any run of backticks inside, set off by spaces where one is at an end.
            let longest = body.split(|c| c != '`').map(str::len).max().unwrap_or(0);
            let tick = "`".repeat(longest + 1);
            // (a reader takes one space off each end where both have one)
            let pad = if body.starts_with('`') || body.ends_with('`') || body.starts_with(' ') && body.ends_with(' ') { " " } else { "" };
            format!("{tick}{pad}{body}{pad}{tick}")
        } else {
            // Embeds, and footnotes (`[^1]`, a definition's `[^1]:`), stay as written: escaped they would be text.
            static EMBED: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r"!\[\[[^\[\]\r\n]+\]\]|!\[[^\[\]\r\n]*\]\((?:<[^<>\r\n]*>[^()\r\n]*|[^()\r\n]+)\)|\[\^[^\[\]\^\\\s]+\]").unwrap());
            let mut escaped = String::new();
            let mut end = 0;
            // `[^1](x)` would read back as a link: that one is escaped.
            for span in EMBED.find_iter(body).filter(|m| !(m.as_str().starts_with("[^") && body[m.end()..].starts_with('('))) {
                escaped.push_str(&escape_in(&line, at + lead.len() + end..at + lead.len() + span.start()));
                wrapped |= run_on(&mut escaped, 0, span.as_str()).is_some();
                escaped.push_str(span.as_str());
                end = span.end();
            }
            escaped.push_str(&escape_in(&line, at + lead.len() + end..at + lead.len() + body.len()));
            escaped
        };
        if m.underline {
            x = format!("<u>{x}</u>");
        }
        if m.strike {
            x = format!("~~{x}~~");
        }
        if m.italic {
            x = format!("*{x}*");
        }
        if m.bold {
            x = format!("**{x}**");
        }
        if let Some(url) = m.link.as_ref().filter(|_| !bare) {
            x = format!("[{x}]({})", link_target(url));
            if lead.is_empty() { bang(&mut out) }
        }
        // Bold right after bold (italic after italic, a strike after one) that differs inside stays
        // open (`**d<u>中</u>**`): closed and opened again, the delimiters would run together into
        // `****`, which no reader takes apart. So does an underline, though `</u><u>` would read.
        // (outside in: bold and italic, a strike, an underline; with the spaces between, both runs'
        // own, inside: an address in it ends there as it did)
        loop {
            let base = out.len() - held;
            // (closing the last run's markers: the spaces after them, then this run's, held for the next kind in)
            let close = |out: &mut String, n: usize| { let gap = format!("{}{lead}", &out[base..]); out.truncate(base - n); out.push_str(&gap); gap.len() };
            if let Some(c) = x.chars().next().filter(|c| matches!(c, '*' | '~')) {
                let (mut a, b) = (base - out[..base].trim_end_matches(c).len(), x.len() - x.trim_start_matches(c).len());
                // (an escaped first one is the words', `*\**`)
                if out[..base - a].bytes().rev().take_while(|&c| c == b'\\').count() % 2 == 1 { a -= 1 }
                if a == b && (c == '*' && a <= 3 || c == '~' && a == 2) {
                    held = close(&mut out, a);
                    lead = "";
                    x.drain(..b);
                    continue;
                }
            } else if x.starts_with("<u>") && out[..base].ends_with("</u>") && out[..base - 4].bytes().rev().take_while(|&c| c == b'\\').count() % 2 == 0 {
                held = close(&mut out, 4);
                lead = "";
                x.drain(..3);
                continue;
            }
            break;
        }
        let from = run_on(&mut out, from, &format!("{lead}{x}")).unwrap_or(from);
        if !(m.code || m.link.is_some() && !bare || wrapped) { last_at = from.min(out.len()) }
        out.push_str(lead);
        out.push_str(&x);
        out.push_str(trail);
        held_next = trail.len();
    }
    if display_math {
        return out.replace("$$<br>", "$$\n").replace("<br>$$", "\n$$");
    }
    out.replace('\n', "<br>")
}

/// An address `out` ends with, from `from` on (a bare link's, or one in words, which reads back
/// as a link anyway; punctuation after it is none of it), that `next` would run on into when
/// read, written as a link, `[…](…)`, to end where it does.
fn run_on(out: &mut String, from: usize, next: &str) -> Option<usize> {
    let start = (out.len() - (out.len() - out.trim_end_matches(|c: char| !c.is_whitespace()).len())).max(from);
    let (p, n) = out.get(start..).into_iter().flat_map(|w| w.char_indices()).map(|(p, _)| start + p)
        .filter(|&p| !out[..p].ends_with(char::is_alphanumeric))
        .find_map(|p| crate::paste::bare_url(&out[p..]).filter(|&n| out[p + n..].chars().all(|c| ".,;:!?)]}*_~".contains(c))).map(|n| (p, n)))?;
    if crate::paste::bare_url(&format!("{}{next}", &out[p..])) == Some(n) { return None }
    let rest = out.split_off(p + n);
    let url = out.split_off(p);
    let href = if url.starts_with("www.") { format!("https://{url}") } else { url.clone() };
    // (a `!` before would make it a picture)
    if out.ends_with('!') && out.bytes().rev().skip(1).take_while(|&c| c == b'\\').count() % 2 == 0 { out.insert(out.len() - 1, '\\') }
    out.push_str(&format!("[{}]({})", escape(&url), link_target(&href)));
    // (where the link ends: no words of an address before it)
    let end = out.len();
    out.push_str(&rest);
    Some(end)
}

/// What a document holds that a Markdown file of it (`write_file`, read back
/// by `parse_file`) does not: 转换为 Markdown lists these before going ahead.
/// Measured on what the two actually do (see the test), leaving aside what
/// is not the writer's formatting: fold state, column widths (fitted to the
/// text on reading), empty paragraphs and whitespace.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Loss { IconCover, Colors, LineBreaks, Align, Indent, HeadingNumbers, DeepHeadings, CodeOptions, Callout, Grid, Table, ImageSize, Files, Embeds, Objects, Board, DataTable, Countdown, SubPages, Unknown,
    /// The other way: a Markdown file's front matter, which a document has no place for.
    FrontMatter }

pub fn losses(doc: &Document) -> Vec<Loss> {
    let mut out = std::collections::BTreeSet::new();
    if doc.icon.is_some() || doc.cover.is_some() { out.insert(Loss::IconCover); }
    lost_in(&doc.blocks, false, &mut out);
    out.into_iter().collect()
}

/// `b` written as Markdown reads back as it was.
fn round_trips(b: &Block) -> bool {
    let mut d = Document { title: RichText::plain("t"), icon: None, cover: None, blocks: vec![b.clone()], props: None, comments: vec![] };
    // 评论 are kept beside a Markdown file (`comment_sidecar::Sidecar`), not in it.
    crate::comments::strip(&mut d, |_| true);
    // an image's `href` (a link) and `src` (a file) read back alike
    let xml = |d: &Document| crate::docxml::serialize(d).replace(" href=", " src=");
    xml(&parse_file(&write_file(&d, "", None), "t", None)) == xml(&d)
}

fn lost_in(bs: &[Block], cell: bool, out: &mut std::collections::BTreeSet<Loss>) {
    for b in bs {
        // What the Markdown writer keeps (`> [!tip]`, `<u>`, an image's width …) loses nothing.
        if !cell && round_trips(b) { continue; }
        let mut add = |l| { out.insert(l); };
        if b.bg.is_some() { add(Loss::Colors); }
        // An image reads back centred; table cells take their column's alignment,
        // which has no justified form.
        // An image keeps its side as `<img align>` (#763); only justified, which it can't be, is lost.
        let image = matches!(b.kind, BlockKind::Image { .. });
        if !cell && if image { b.align == Align::Justify } else { b.align != Align::Left } { add(Loss::Align); }
        if cell && b.align == Align::Justify { add(Loss::Align); }
        match &b.kind {
            BlockKind::Text if !b.children.is_empty() => add(Loss::Indent),
            BlockKind::Heading { level, seq_auto } => {
                if *seq_auto { add(Loss::HeadingNumbers); }
                if *level > 6 { add(Loss::DeepHeadings); }
                if !b.children.is_empty() { add(Loss::Indent); }
            }
            BlockKind::Code { caption, wrap, show_code, lines, .. } if caption.is_some() || *wrap != crate::model::code_wrap() || *show_code || !*lines => add(Loss::CodeOptions),
            BlockKind::Callout { .. } => add(Loss::Callout),
            BlockKind::Grid | BlockKind::Column { .. } => add(Loss::Grid),
            BlockKind::Table(t) => {
                // (a cell with a to-do keeps its paragraphs and to-dos, a line each)
                let todo = |c: &TableCell| c.blocks.iter().any(|b| matches!(b.kind, BlockKind::Todo { .. }));
                let rich = |c: &TableCell| c.colspan > 1 || c.rowspan > 1 || c.bg.is_some() || c.valign.is_some()
                    || !todo(c) && c.blocks.iter().filter(|b| !b.text.text.trim().is_empty() || !matches!(b.kind, BlockKind::Text)).count() > 1
                    || c.blocks.iter().any(|b| !matches!(b.kind, BlockKind::Text | BlockKind::Todo { .. }) || !b.children.is_empty());
                if t.header_rows != 1 || t.header_col || t.rows.iter().flatten().any(rich) { add(Loss::Table); }
                for c in t.rows.iter().flatten() { lost_in(&c.blocks, true, out); }
            }
            BlockKind::Image { width, height, crop, .. } if width.is_some() || height.is_some() || crop.is_some() => add(Loss::ImageSize),
            BlockKind::File(_) => add(Loss::Files),
            BlockKind::Embed { view: FileView::Card, .. } | BlockKind::Embed { height: Some(_), .. } => add(Loss::Embeds),
            BlockKind::Board(_) => add(Loss::Board),
            BlockKind::DataTable(_) => add(Loss::DataTable),
            BlockKind::Countdown(_) => add(Loss::Countdown),
            BlockKind::SubPageList => add(Loss::SubPages),
            BlockKind::Html(_) | BlockKind::Raw { .. } => add(Loss::Unknown),
            _ => {}
        }
        if !matches!(b.kind, BlockKind::Code { .. }) {
            if b.text.text.contains('\n') { out.insert(Loss::LineBreaks); }
            for (_, m) in b.text.spans() {
                if m.text_color.is_some() || m.bg_color.is_some() { out.insert(Loss::Colors); }
                match m.inline.as_ref().map(|i| &i.kind) {
                    None | Some(InlineKind::Equation(_)) => {}
                    Some(InlineKind::File(_)) => { out.insert(Loss::Files); }
                    Some(_) => { out.insert(Loss::Objects); }
                }
            }
        }
        lost_in(&b.children, cell, out);
    }
}

#[cfg(test)]
mod tests {
    /// Typora's `[TOC]` (#709): a line of its own is the page's headings, and is written back as it was.
    #[test]
    fn a_toc_line_is_told_and_kept() {
        let md = "# A\n\n[TOC]\n\n## B\n\n[toc]\n\nsee \\[TOC\\] here\n\n`[TOC]`\n\n- \\[TOC\\]\n";
        let mut doc = parse_file(md, "t", None);
        let tocs = doc.blocks.iter().filter(|b| b.is_toc()).map(|b| b.text.text.clone()).collect::<Vec<_>>();
        assert_eq!(tocs, ["[TOC]", "[toc]"]);
        assert_eq!(write_file(&doc, "", None), md);
        // another line changed, and all of it written anew
        doc.blocks.last_mut().unwrap().text = RichText::plain("x");
        assert!(write_file(&doc, "", None).starts_with("# A\n\n[TOC]\n\n## B\n\n[toc]\n\n"), "{}", write_file(&doc, "", None));
        assert!(to_markdown(&doc).contains("\n\n[TOC]\n\n"), "{}", to_markdown(&doc));
    }

    /// What is and isn't a `[TOC]` line: spaces and case are let go, other words, marks, kinds of block and sub-blocks are not.
    #[test]
    fn a_toc_line_is_a_plain_line_of_its_own() {
        use super::*;
        for t in ["[TOC]", "[toc]", "[Toc]", " [TOC] "] { assert!(Block::text(t).is_toc(), "{t}") }
        for t in ["", "TOC", "[TOC", "[ TOC ]", "[TOC].", "[TOC][TOC]", "[TOC]\n[TOC]", "［TOC］"] { assert!(!Block::text(t).is_toc(), "{t}") }
        let mut bold = RichText::default();
        bold.push("[TOC]", Marks { bold: true, ..Default::default() });
        assert!(!Block::new(BlockKind::Text, bold).is_toc());
        assert!(!Block::new(BlockKind::Quote, RichText::plain("[TOC]")).is_toc());
        assert!(!Block::text("[TOC]").with_children(vec![Block::text("x")]).is_toc());
        // a Quiet document keeps the line too
        let doc = Document { blocks: vec![Block::text("[TOC]")], ..Default::default() };
        assert!(crate::docxml::parse(&crate::docxml::serialize(&doc)).unwrap().blocks[0].is_toc());
        // the first line of a file, the only one, and with Windows line ends
        for md in ["[TOC]\n", "[TOC]\r\n\r\n# A\r\n"] {
            let d = parse_file(md, "t", None);
            assert!(d.blocks[0].is_toc(), "{md:?}");
            assert_eq!(write_file_with(&d, "", &Options { original: Some(md), ..Default::default() }).text, md);
        }
    }

    /// What a page holds, as typed: an empty paragraph, a row of them, one of
    /// only spaces, spaces at the start, in the middle and at the end, a line
    /// break (and a blank line) inside a paragraph.
    #[test]
    fn blank_lines_and_spaces_read_back_as_typed() {
        use super::*;
        let doc = |t: &[&str]| Document { blocks: t.iter().map(|t| Block::text(t)).collect(), ..Default::default() };
        let texts = |d: &Document| d.blocks.iter().map(|b| b.text.text.clone()).collect::<Vec<_>>();
        let page = ["", "a", "", "", "", "   ", "   lead", "mid   space   ", "\u{a0}", "\t", "x\ny", "x\n\ny", "x   \ny", "&nbsp;", "&#32; and &#x20;", "<br>", "z"];
        let md = write_file(&doc(&page), "", None);
        assert_eq!(md, "&nbsp;\n\na\n\n&nbsp;\n\n&nbsp;\n\n&nbsp;\n\n  &#32;\n\n   lead\n\nmid   space  &#32;\n\n&#160;\n\n&#9;\n\nx<br>y\n\nx<br><br>y\n\nx   <br>y\n\n\\&nbsp;\n\n\\&#32; and \\&#x20;\n\n\\<br>\n\nz\n");
        assert_eq!(texts(&parse_file(&md, "t", None)), page);
        // Written again (kept lines and all) it is the same file.
        assert_eq!(write_file_with(&parse_file(&md, "t", None), "", &Options { original: Some(&md), ..Default::default() }).text, md);
        // Empty lines at the very end are not written: they show nothing.
        assert_eq!(write_file(&doc(&["a", "", "b", "", ""]), "", None), "a\n\n&nbsp;\n\nb\n");
        assert_eq!(write_file(&doc(&["", ""]), "", None), "");
        // (found by the format fuzzer: an empty paragraph indented under one read back as two, left out)
        let nested = Document { blocks: vec![Block::text("a"), Block::text("").with_children(vec![Block::text("")])], ..Default::default() };
        assert_eq!(write_file(&nested, "", None), "a\n");
        // Inside a quote too.
        let mut q = Block::new(BlockKind::Quote, RichText::default());
        q.children = doc(&["a", "", "b  "]).blocks;
        let md = write_file(&Document { blocks: vec![q.clone()], ..Default::default() }, "", None);
        assert_eq!(parse_file(&md, "t", None).blocks[0].children.iter().map(|b| b.text.text.as_str()).collect::<Vec<_>>(), ["a", "", "b  "], "{md}");
        // Another editor's spacer lines are empty paragraphs too; a paste, a copy are as before.
        assert_eq!(texts(&parse_file("a\n\n&nbsp;\n\nb\n", "t", None)), ["a", "", "b"]);
        assert_eq!(clipboard(None, &doc(&["a", "", "b "]).blocks, Path::new("/"), None), "a\n\nb\n");
    }
    /// A backslash ending a line with more under it is a line break (#676), not shown; the file keeps it,
    /// its line edited or not. At a paragraph's end, or escaped, it is the character.
    #[test]
    fn a_backslash_at_a_lines_end_is_a_break() {
        use super::*;
        let texts = |d: &Document| d.blocks.iter().map(|b| b.text.text.clone()).collect::<Vec<_>>();
        let src = "one\\\ntwo \\\nthree\n\nend\\\n\nkept\\\\\nlast\n";
        assert_eq!(texts(&parse_file(src, "t", None)), ["one", "two", "three", "end\\", "kept\\", "last"]);
        let save = |edit: &dyn Fn(&mut Document)| { let mut d = parse_file(src, "t", None); edit(&mut d); write_file_with(&d, "", &Options { original: Some(src), ..Default::default() }).text };
        assert_eq!(save(&|_| {}), src);
        assert_eq!(save(&|d| d.blocks[5].text = RichText::plain("new")), src.replace("last", "new"));
        assert_eq!(save(&|d| d.blocks[0].text = RichText::plain("ONE")), src.replace("one", "ONE"));
        // Where the paragraph no longer goes on, the break goes, and only it; a `\` that was a character stays one.
        for (src, left) in [("one \\\ntwo\n", "one\n"), ("one\\\ntwo\n\n- item  \n", "one\n\n- item  \n")] {
            let mut d = parse_file(src, "t", None);
            d.blocks.remove(1);
            assert_eq!(write_file_with(&d, "", &Options { original: Some(src), ..Default::default() }).text, left, "the line under it gone");
        }
        assert_eq!(save(&|d| { d.blocks.remove(2); }), src.replace("three\n\n", ""), "the next paragraph takes its place");
        assert_eq!(save(&|d| { d.blocks.remove(1); }), src.replace("two \\\n", ""), "the one between gone");
        let more = save(&|d| d.blocks.insert(4, Block::text("new")));
        assert_eq!(texts(&parse_file(&more, "t", None)), ["one", "two", "three", "end\\", "new", "kept\\", "last"], "{more}");
        assert!(more.starts_with("one\\\ntwo \\\nthree\n\n") && more.ends_with("kept\\\\\nlast\n"), "{more}");
        assert_eq!(texts(&parse_file("in C:\\dir\\\n- item\n", "t", None)), ["in C:\\dir\\", "item"], "a list ends the paragraph");
        // Typed at the end of a line, it is written so that it reads back.
        let d = Document { blocks: vec![Block::text("C:\\dir\\"), Block::text("next")], ..Default::default() };
        for vault in [None, Some(Attach::of(Path::new("/no-such-vault")))] {
            let md = write_file_with(&d, "", &Options { attach: vault.as_ref(), ..Default::default() }).text;
            assert_eq!(texts(&parse_file(&md, "t", None)), ["C:\\dir\\", "next"], "{md}");
        }
    }
    /// In an Obsidian vault, a paragraph typed after another is the next line of the file, as
    /// Obsidian writes lines, not one after an empty line (which Obsidian shows as one, #463):
    /// new files, lines added among a file's paragraphs set off by blank lines (which stay,
    /// edited or not), an empty paragraph one `&nbsp;` line. Whatever the words, they read back.
    #[test]
    fn paragraphs_in_an_obsidian_vault_are_lines() {
        use super::*;
        let vault = Attach::of(Path::new("/no-such-vault"));
        let opts = |original| Options { original, attach: Some(&vault), ..Default::default() };
        let doc = |t: &[&str]| Document { blocks: t.iter().map(|t| Block::text(t)).collect(), ..Default::default() };
        let texts = |d: &Document| d.blocks.iter().map(|b| b.text.text.clone()).collect::<Vec<_>>();
        assert_eq!(write_file_with(&doc(&["1", "2", "", "3", "x\ny"]), "", &opts(None)).text, "1\n2\n&nbsp;\n3\nx<br>y\n");
        // Elsewhere (and where Obsidian's strictLineBreaks is on) paragraphs stay a blank line apart.
        assert_eq!(write_file(&doc(&["1", "2"]), "", None), "1\n\n2\n");
        let strict = Attach { lines: false, ..Attach::of(Path::new("/no-such-vault")) };
        assert_eq!(write_file_with(&doc(&["1", "2"]), "", &Options { attach: Some(&strict), ..Default::default() }).text, "1\n\n2\n");
        // A file written by Obsidian with blank lines between paragraphs: three lines typed at its top.
        let ob = "# 标题\n\n第一段。\n\n第二段。\n\n- a\n- b\n\n最后一段\n";
        let save = |edit: &dyn Fn(&mut Document)| { let mut d = parse_file(ob, "t", None); edit(&mut d); write_file_with(&d, "", &opts(Some(ob))).text };
        assert_eq!(save(&|_| {}), ob);
        assert_eq!(save(&|d| for (i, t) in ["1", "2", "3"].iter().enumerate() { d.blocks.insert(1 + i, Block::text(t)) }), "# 标题\n\n1\n2\n3\n第一段。\n\n第二段。\n\n- a\n- b\n\n最后一段\n");
        assert_eq!(save(&|d| d.blocks[1].text = RichText::plain("第一段改了。")), "# 标题\n\n第一段改了。\n\n第二段。\n\n- a\n- b\n\n最后一段\n");
        assert_eq!(save(&|d| d.blocks.insert(2, Block::text(""))), "# 标题\n\n第一段。\n&nbsp;\n第二段。\n\n- a\n- b\n\n最后一段\n");
        assert_eq!(save(&|d| d.blocks.push(Block::text("新的一行"))), "# 标题\n\n第一段。\n\n第二段。\n\n- a\n- b\n\n最后一段\n新的一行\n");
        // Words that would open or close another block on the next line still read back.
        let words = ["===", "---", "- - -", "***", "___", "```", "~~~", "    four", "\tTab", "   three", "| a | b |", "|---|---|", "<div>", "</div>", "$$", "* star", "+ plus",
            "1. one", "1) one", "# h", "> q", "[^1]: note", "[x]: http://a.b", "&nbsp;", "<br>", "a  ", "\\", ":::", "- [ ] todo", "<!-- c -->", "![[p.png]]", "", " ", "\u{a0}", "x $$", "$x$", "x `code", "**bold", "x <b>", "</b> y", "a | b", "-|-", ":-", "x\\", "Setext", "中文段落", "[[链接]]", "#tag", "%%c%%", "x ==hi", "Words, then (more): yes!", "50% = 1/2 + x-y", "a # b", "x - y"];
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut rand = |n: usize| { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; (seed % n as u64) as usize };
        for _ in 0..3000 {
            let page: Vec<&str> = (0..2 + rand(4)).map(|_| words[rand(words.len())]).collect();
            let mut page = page;
            while page.len() > 1 && page.last().is_some_and(|t| t.is_empty()) { page.pop(); }
            let md = write_file_with(&doc(&page), "", &opts(None)).text;
            let back = parse_file(&md, "t", None);
            assert_eq!(texts(&back), page, "{md:?}");
            assert_eq!(write_file_with(&back, "", &Options { original: Some(&md), attach: Some(&vault), ..Default::default() }).text, md);
        }
    }
    #[test]
    fn front_matter_says_when_a_page_was_made_and_changed() {
        use super::front_matter_times as times;
        let t = |s| crate::time::parse_date(s);
        // Obsidian and Hugo spellings, any case; the first that parses wins.
        assert_eq!(times("---\ncreated: 2024-03-05\nupdated: 2024-03-06T10:00:00Z\n---\n"), (t("2024-03-05"), t("2024-03-06T10:00:00Z")));
        assert_eq!(times("---\ntitle: x\ndate: 2024-03-05T14:30:00+08:00\nlastmod: 2024-04-01\n---\n"), (t("2024-03-05T14:30:00+08:00"), t("2024-04-01")));
        assert_eq!(times("---\nCreatedAt: \"2024-03-05\"\nUpdated_At: '2024-03-07'\n---\n"), (t("2024-03-05"), t("2024-03-07")));
        assert_eq!(times("---\ndate created: 2024-03-05\ndate modified: 2024-03-08 # by Linter\n---\n"), (t("2024-03-05"), t("2024-03-08")));
        assert_eq!(times("---\nlast_modified_at: 2024-03-09\n---\n"), (None, t("2024-03-09")));
        // `created` before `date`, whichever comes first in the file.
        assert_eq!(times("---\ndate: 2020-01-01\ncreated: 2024-03-05\n---\n").0, t("2024-03-05"));
        // One that does not parse gives way to the next, or to nothing.
        assert_eq!(times("---\ncreated: last spring\ndate: 2024-03-05\n---\n").0, t("2024-03-05"));
        assert_eq!(times("---\ncreated: last spring\nmodified: {{date}}\n---\n"), (None, None));
        // Nested keys, list items and comments are not the page's.
        assert_eq!(times("---\nmeta:\n  created: 2024-03-05\n# date: 2024-03-05\ntags:\n- date: 2024-03-05\n---\n"), (None, None));
        assert_eq!(times(""), (None, None));
    }

    use super::*;

    /// `losses` names something exactly when a Markdown file of the block
    /// reads back as something else (fold state, column widths, empty
    /// paragraphs and spacing aside), for every block in the fixture and
    /// for the inline objects and plain blocks it lacks.
    #[test]
    fn losses_are_what_markdown_drops() {
        let fixture = crate::vfs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/all-blocks.xml")).unwrap();
        let extra = "<title>t</title>\n<table>\n  <thead>\n    <tr><th><p>A</p></th><th><p>B</p></th></tr>\n  </thead>\n  <tbody>\n    <tr><td><p>1 <b>x</b></p></td><td><p>2 <latex>y</latex></p></td></tr>\n  </tbody>\n</table>\n\
            <img src=\"https://x/y.png\" caption=\"c\"/>\n<img src=\"https://x/y.png\" align=\"left\"/>\n<img src=\"https://x/y.png\" width=\"20\"/>\n<p>a <a href=\"https://q.com\">q</a> <latex>a\\b</latex> <code>c</code></p>\n<p>a<u>u</u></p>\n<p><span text-color=\"red\">r</span></p>\n\
            <p><source path=\".assets/a.pdf\" name=\"a.pdf\"/></p>\n<figure><source path=\".assets/a.pdf\" name=\"a.pdf\"/></figure>\n<p>x<time date=\"1700000000000\"/></p>\n<p>x<cite type=\"user\" user-id=\"ou_1\"/></p>\n<p>x<button action=\"OpenLink\" href=\"https://a.b\">去</button></p>\n\
            <pre lang=\"go\" wrap=\"true\"><code>x</code></pre>\n<blockquote>\n  <p>q<span background-color=\"light-yellow\">h</span></p>\n</blockquote>\n<ul>\n  <li>a\n    <p>b\n      <p>c</p>\n    </p>\n  </li>\n</ul>\n<countdown duration=\"60\" start-time=\"0\"/>\n<sub-page-list/>\n<callout emoji=\"🐱\" background-color=\"light-purple\" border-color=\"purple\"><p>猫</p></callout>\n<img src=\"https://x/y.png\" width=\"20\" crop=\"0.1,0.1,0.9,0.9\"/>\n<p>纯文本 <b>粗</b> <em>斜</em> <del>删</del></p>\n";
        let blocks: Vec<Block> = [fixture.as_str(), extra].iter().flat_map(|x| crate::docxml::parse(x).unwrap().blocks).collect();
        let norm = |d: &Document| {
            let mut x = crate::docxml::serialize(d);
            for (re, to) in [(r"<p>[ \t]+", "<p>"), (r"[ \t]+</p>", "</p>"), (r"(?m)^\s*<p></p>\n", ""), (r" href=", " src="), (r"<img path=", "<img src="), (r#" folded="true""#, ""), (r"<colgroup>.*?</colgroup>\n\s*", "")] {
                x = regex::Regex::new(re).unwrap().replace_all(&x, to).into_owned();
            }
            x
        };
        let mut seen = std::collections::BTreeSet::new();
        for b in blocks {
            let mut d = Document { title: RichText::plain("t"), icon: None, cover: None, blocks: vec![b], props: None, comments: vec![] };
            // 评论 go to the sidecar, not the text.
            crate::comments::strip(&mut d, |_| true);
            let back = parse_file(&write_file(&d, "", None), "t", None);
            let lost = losses(&d);
            assert_eq!(norm(&d) != norm(&back), !lost.is_empty(), "{lost:?}\n{}\nread back as\n{}", norm(&d), norm(&back));
            seen.extend(lost);
        }
        // Every kind of loss is met above, except the document's icon and cover.
        assert_eq!(seen.len(), Loss::Unknown as usize, "{seen:?}");
        let doc = crate::docxml::parse(&fixture).unwrap();
        assert!(losses(&doc).contains(&Loss::IconCover));
    }

    #[test]
    fn inline_attachments_export_links_and_copies_including_tables() {
        let root = crate::vfs::TestDir::new("quiet-export");
        crate::vfs::create_dir_all(root.join("assets")).unwrap();
        crate::vfs::write(root.join("assets/report (1).pdf"), b"pdf").unwrap();
        let file = FileBlock { src_kind: "path".into(), src: "assets/report (1).pdf".into(), name: "Report [1]".into(), view: FileView::Card };
        let mut text = RichText::plain("before ");
        text.push("\u{fffc}", Marks { inline: Some(crate::docxml::to_inline(InlineKind::File(file))), ..Default::default() });
        text.push(" after", Marks::default());
        let mut table = Table { col_widths: vec![], header_rows: 0, header_col: false, caption: None, rows: vec![vec![TableCell::empty()]], nowrap: vec![] };
        table.rows[0][0].blocks = vec![Block::new(BlockKind::Text, text.clone())];
        let doc = Document { blocks: vec![Block::new(BlockKind::Text, text), Block::new(BlockKind::Table(table), RichText::default())], ..Default::default() };
        let out = export(&doc, &Options { assets: Some("out.assets"), library_dir: Some(&root), ..Default::default() });
        assert_eq!(out.files.len(), 1);
        assert_eq!(out.missing, 0);
        assert_eq!(out.text.matches("[Report \\[1\\]](out.assets/report%20%281%29.pdf)").count(), 2);
        let plain = export(&doc, &Options { library_dir: Some(&root), ..Default::default() });
        assert!(plain.files.is_empty());
        assert!(!plain.text.contains("out.assets"));
        crate::vfs::remove_dir_all(root).unwrap();
    }

    /// 下载为 → Markdown with 所有内容: the pictures in `assets/` beside the file by the library's names; a second
    /// export to the folder uses the same picture again, and a different file of that name there stays, the copy taking ` (2)`.
    #[test]
    fn exports_put_pictures_in_assets_beside_the_file() {
        let root = crate::vfs::TestDir::new("quiet-export-assets");
        let out = root.join("out");
        crate::vfs::create_dir_all(root.join(".assets")).unwrap();
        crate::vfs::create_dir_all(&out).unwrap();
        crate::vfs::write(root.join(".assets/6191bdf9-map.png"), b"map").unwrap();
        let doc = Document { blocks: vec![Block::new(BlockKind::Image { src_kind: "path".into(), src: ".assets/6191bdf9-map.png".into(), width: None, height: None, caption: None, crop: None, share: None }, RichText::default())], ..Default::default() };
        assert_eq!(export_to(&doc, &out.join("A.md"), &[], true, &root, None).unwrap(), 0);
        assert!(crate::vfs::read_to_string(out.join("A.md")).unwrap().contains("](assets/6191bdf9-map.png)"));
        assert_eq!(crate::vfs::read(out.join("assets/6191bdf9-map.png")).unwrap(), b"map");
        export_to(&doc, &out.join("B.md"), &[], true, &root, None).unwrap();
        assert!(crate::vfs::read_to_string(out.join("B.md")).unwrap().contains("](assets/6191bdf9-map.png)"));
        crate::vfs::write(out.join("assets/6191bdf9-map.png"), b"someone else's").unwrap();
        export_to(&doc, &out.join("C.md"), &[], true, &root, None).unwrap();
        assert!(crate::vfs::read_to_string(out.join("C.md")).unwrap().contains("](assets/6191bdf9-map%20%282%29.png)"), "{}", crate::vfs::read_to_string(out.join("C.md")).unwrap());
        assert_eq!(crate::vfs::read(out.join("assets/6191bdf9-map.png")).unwrap(), b"someone else's");
        assert_eq!(crate::vfs::read(out.join("assets/6191bdf9-map (2).png")).unwrap(), b"map");
        let _ = crate::vfs::remove_dir_all(&root);
    }

    /// Obsidian's footnotes: `[^id]` reads as a footnote (drawn as a superscript), its
    /// `[^id]: …` line stays text; both are written back as they were, never `\\[^1\\]`,
    /// also after the lines around them were edited.
    #[test]
    fn footnotes_are_written_back_as_they_are() {
        let src = "正文有脚注[^1]，还有一个[^note-2]。\n\n[^1]: 第一条说明\n\n[^note-2]: Another *one*\n";
        let doc = parse_file(src, "t", None);
        let notes: Vec<&str> = doc.blocks[0].text.spans().filter_map(|(_, m)| m.inline.as_ref()?.footnote()).collect();
        assert_eq!(notes, ["1", "note-2"]);
        assert_eq!(crate::paste::footnote_def(&doc.blocks[1].text.text), Some("1"));
        assert_eq!(doc.blocks[2].text.text, "[^note-2]: Another one");
        assert_eq!(write_file(&doc, "", None), src);
        // Every block edited: the canonical form is still the file's.
        let out = write_file_with(&parse_file(src, "t", None), "", &Options { original: Some(src), ..Default::default() }).text;
        assert_eq!(out, src);
        let mut doc = parse_file(src, "t", None);
        for b in &mut doc.blocks { b.text.push(" x", Marks::default()); }
        let out = write_file_with(&doc, "", &Options { original: Some(src), ..Default::default() }).text;
        assert_eq!(out, "正文有脚注[^1]，还有一个[^note-2]。 x\n\n[^1]: 第一条说明 x\n\n[^note-2]: Another *one* x\n");
        // Not footnotes: a space in the id, a link, brackets as text.
        for t in ["[^a b]", "[^1](https://x.y)", "a [b] c"] {
            let d = parse_file(t, "t", None);
            assert!(d.blocks[0].text.spans().all(|(_, m)| m.inline.is_none()), "{t}");
        }
        assert_eq!(write_file(&parse_file("\\[^a b\\] \\[^1\\](x)\n", "t", None), "", None), "\\[^a b\\] \\[^1\\](x)\n");
        // A Markdown export of a page with one writes it too.
        let mut t = RichText::plain("a");
        t.push(crate::model::EQUATION, Marks { inline: Some(crate::docxml::to_inline(InlineKind::Footnote("1".into()))), ..Default::default() });
        assert_eq!(to_markdown(&Document { blocks: vec![Block::new(BlockKind::Text, t)], ..Default::default() }), "a[^1]\n");
    }

    /// Reference links (#598): `[text][label]`, `[text][]` and `[label]` link to the file's
    /// `[label]: url "title"` lines, which show nothing; the file is written back as it is,
    /// and its definitions stay when the blocks around them change.
    #[test]
    fn reference_links() {
        let link = |b: &Block| -> Vec<(String, String)> { b.text.spans().filter_map(|(r, m)| Some((b.text.text[r].to_string(), m.link.clone()?))).collect() };
        let src = "See the [syntax][df-links], the [Docs][] and [Home] or [home].\n\n---\n\n[df-links]: https://daringfireball.net/projects/markdown/syntax#link\n[docs]: <https://docs.example.com/a> \"The docs\"\n  [HOME]: https://example.com \u{27}Home\u{27}\n";
        let doc = parse_file(src, "t", None);
        assert_eq!(doc.blocks.len(), 2, "{:?}", doc.blocks);
        assert_eq!(doc.blocks[0].text.text, "See the syntax, the Docs and Home or home.");
        assert_eq!(link(&doc.blocks[0]), [
            ("syntax".into(), "https://daringfireball.net/projects/markdown/syntax#link".into()),
            ("Docs".into(), "https://docs.example.com/a".into()),
            ("Home".into(), "https://example.com".into()),
            ("home".into(), "https://example.com".into()),
        ]);
        assert_eq!(doc.blocks[1].kind, BlockKind::Divider);
        // Untouched, the file as it was; every block edited, the definitions stay for the links.
        let opts = Options { original: Some(src), ..Default::default() };
        assert_eq!(write_file_with(&doc, "", &opts).text, src);
        let mut edited = doc.clone();
        edited.blocks[0].text.push(" x", Marks::default());
        let out = write_file_with(&edited, "", &opts).text;
        assert_eq!(out, src.replacen("[home].", "[home]. x", 1), "edited, its links as written");
        assert_eq!(parse_file(&out, "t", None).blocks.iter().map(&link).collect::<Vec<_>>(), edited.blocks.iter().map(&link).collect::<Vec<_>>());
        // A paragraph added after them, or the one using them gone: still kept.
        let mut more = doc.clone();
        more.blocks.push(Block::text("added"));
        let out = write_file_with(&more, "", &opts).text;
        assert!(out.starts_with("See the [syntax][df-links]") && out.contains("[docs]: <https://docs.example.com/a>") && out.contains("added"), "{out}");
        assert_eq!(parse_file(&out, "t", None).blocks.len(), 3, "{out}");
        // A picture by reference, alone on its line.
        let pic = parse_file("![A cat][cat]\n\n[cat]: cat.png\n", "t", None);
        assert!(matches!(&pic.blocks[0].kind, BlockKind::Image { src, .. } if src == "cat.png"), "{:?}", pic.blocks);
        assert_eq!(pic.blocks.len(), 1);
        // Not references: no definition, a footnote, code, a definition in a fence or indented
        // as code, an address no link may have; their lines stay words.
        for (t, words) in [
            ("[a][b] and [c]\n", vec!["[a][b] and [c]"]),
            ("x[^1]\n\n[^1]: note\n", vec!["x\u{fffc}", "[^1]: note"]),
            ("`[a]`\n\n[a]: https://a.b\n", vec!["[a]"]),
            ("[a]\n\n```\n[a]: https://a.b\n```\n", vec!["[a]", "[a]: https://a.b"]),
            ("[a]\n\n    [a]: https://a.b\n", vec!["[a]", "    [a]: https://a.b"]),
            ("[a]\n\n[a]: javascript:alert(1)\n", vec!["[a]", "[a]: javascript:alert(1)"]),
            ("[a]\n\n[a]: https://a.b trailing\n", vec!["[a]", "[a]: https://a.b trailing"]),
        ] {
            let d = parse_file(t, "t", None);
            assert_eq!(d.blocks.iter().map(|b| b.text.text.as_str()).collect::<Vec<_>>(), words, "{t}");
            assert!(d.blocks.iter().all(|b| link(b).is_empty()), "{t}");
            assert_eq!(write_file_with(&d, "", &Options { original: Some(t), ..Default::default() }).text, t);
        }
        // A paste of Markdown reads them too; a link typed in the editor keeps its inline form.
        let pasted = crate::paste::markdown_to_blocks("Read [this][1].\n\n[1]: https://a.b/c\n", Default::default());
        assert_eq!(link(&pasted[0]), [("this".into(), "https://a.b/c".into())]);
        assert!(pasted.iter().all(|b| !b.text.text.contains("https://a.b/c")), "{pasted:?}");
        assert_eq!(to_markdown(&parse_file(src, "t", None)).lines().find(|l| l.starts_with("See")), Some("See the [syntax](https://daringfireball.net/projects/markdown/syntax#link), the [Docs](https://docs.example.com/a) and [Home](https://example.com) or [home](https://example.com)."));
    }

    /// Obsidian / Typora pictures: a `file://` link with `?lastModify=…` (and a relative one with
    /// a query) reach the file, and `![alt|1260](…)` is a 1260px picture captioned `alt`; untouched
    /// it is written back byte for byte, resized it keeps the `|width` form.
    #[test]
    fn obsidian_picture_queries_and_widths() {
        let root = crate::vfs::TestDir::new("fdl-query");
        let dir = root.join("matplotlib讲义/images");
        crate::vfs::create_dir_all(&dir).unwrap();
        crate::vfs::write(dir.join("fig1_charts.png"), b"png").unwrap();
        let file = dir.join("fig1_charts.png");
        let url = format!("file://{}{}", if cfg!(windows) { "/" } else { "" }, file.to_string_lossy().replace('\\', "/").replace("讲义", "%E8%AE%B2%E4%B9%89"));
        let src = format!("![图 1-1 六种常用图表|1260]({url}?lastModify=1795682442)\n\n![b|300x200](matplotlib%E8%AE%B2%E4%B9%89/images/fig1_charts.png?v=2#x)\n\n![a|b](x.png)\n");
        let pics = |d: &Document| d.blocks.iter().filter_map(|b| match &b.kind { BlockKind::Image { src, width, caption, .. } => Some((src.clone(), *width, caption.clone())), _ => None }).collect::<Vec<_>>();
        // A library file: the `file://` source stays (the editor reads it), the relative one is found.
        let mut here = parse_file(&src, "t", None);
        resolve_present(&mut here.blocks, &root);
        let p = pics(&here);
        assert_eq!(file_url(&p[0].0), Some(file.clone()));
        assert_eq!((p[0].1, p[0].2.as_deref()), (Some(1260.), Some("图 1-1 六种常用图表")));
        assert_eq!(PathBuf::from(&p[1].0), file);
        assert_eq!((p[1].1, p[1].2.as_deref()), (Some(300.), Some("b")));
        assert_eq!((p[2].1, p[2].2.as_deref()), (None, Some("a|b")), "not a size");
        // An import (`base`): both are the file.
        let imported = pics(&parse_file(&src, "t", Some(&root)));
        assert_eq!(PathBuf::from(&imported[0].0), file);
        assert_eq!(PathBuf::from(&imported[1].0), file);
        // Saved untouched: the same bytes; resized: `|width` still.
        let opts = Options { original: Some(&src), dir: Some(&root), library_dir: Some(&root), ..Default::default() };
        assert_eq!(write_file_with(&here, "", &opts).text, src);
        let mut d = here.clone();
        if let BlockKind::Image { width, .. } = &mut d.blocks[1].kind { *width = Some(480.) }
        let out = write_file_with(&d, "", &opts).text;
        let first = &src[..src.find("\n\n").unwrap()];
        assert_eq!(out, format!("{first}\n\n![b|480](matplotlib讲义/images/fig1_charts.png)\n\n![a|b](x.png)\n"));
        // A file without that syntax keeps writing `<img width>`.
        let plain = "![b](matplotlib%E8%AE%B2%E4%B9%89/images/fig1_charts.png)\n";
        let mut d = parse_file(plain, "t", None);
        resolve_present(&mut d.blocks, &root);
        if let BlockKind::Image { width, .. } = &mut d.blocks[0].kind { *width = Some(480.) }
        let out = write_file_with(&d, "", &Options { original: Some(plain), dir: Some(&root), library_dir: Some(&root), ..Default::default() }).text;
        assert_eq!(out, "<img src=\"matplotlib讲义/images/fig1_charts.png\" alt=\"b\" width=\"480\">\n");
        let _ = crate::vfs::remove_dir_all(&root);
    }

    /// Obsidian / GitHub callouts in a library file are 高亮块 with their colour and icon,
    /// and are written back as written: type (an unknown one too), title, `+` / `-`.
    #[test]
    fn callouts_in_a_markdown_file_round_trip() {
        let src = "> [!tip] 小技巧 *斜*\n> 正文第一行\n> - 列表\n\n> [!NOTE]- 折叠的\n> 内容\n\n> [!custom-type]\n> 未知类型\n\n> [!warning]+\n\n> 普通引用\n";
        let doc = parse_file(src, "t", None);
        let kinds: Vec<(Option<&str>, &str, Option<&str>)> = doc.blocks.iter().map(|b| match &b.kind {
            BlockKind::Callout { md, emoji, border, .. } => (md.as_deref(), emoji.as_str(), border.as_ref().map(|c| c.0.as_str())),
            _ => (None, "quote", None),
        }).collect();
        assert_eq!(kinds, [(Some("tip"), "💡", Some("green")), (Some("NOTE-"), "ℹ️", Some("blue")), (Some("custom-type"), "💡", Some("orange")), (Some("warning+"), "⚠️", Some("yellow")), (None, "quote", None)]);
        let tip = &doc.blocks[0].children;
        assert_eq!(tip[0].text.text, "小技巧 斜");
        assert!(tip[0].text.spans().all(|(_, m)| m.bold));
        assert_eq!((tip[1].text.text.as_str(), &tip[2].kind), ("正文第一行", &BlockKind::Bullet));
        // Untouched: byte for byte.
        assert_eq!(preserved(src, |_| {}), src);
        // Edited: that callout is written again with its type and title, and its lines as the file set them (no `>` line between), the rest as it was.
        let out = preserved(src, |d| d.blocks[0].children[1].text = RichText::plain("改过"));
        assert_eq!(out, src.replace("正文第一行", "改过"));
        let out = preserved(src, |d| { d.blocks[1].children[1].text = RichText::plain("新"); d.blocks[2].children.push(Block::text("加")); d.blocks[3].children[0].text = RichText::plain("x"); });
        assert_eq!(out, "> [!tip] 小技巧 *斜*\n> 正文第一行\n> - 列表\n\n> [!NOTE]- 折叠的\n> 新\n\n> [!custom-type]\n> 未知类型\n> 加\n\n> [!warning]+\n> x\n\n> 普通引用\n");
        // The same through DocxXML (a copy, a conversion).
        let back = crate::docxml::parse(&crate::docxml::serialize(&doc)).unwrap();
        assert_eq!(write_file(&back, "", None), write_file(&doc, "", None));
    }

    #[test]
    fn inline_equations_are_not_escaped() {
        let text = "a $X_t + \\alpha*b*$ z\n";
        let mut out = text.to_string();
        for _ in 0..3 { out = write_file(&parse_file(&out, "t", None), "", None); }
        assert_eq!(out, text);
    }

    #[test]
    fn clipboard_keeps_structure_equations_and_local_paths() {
        let root = crate::vfs::temp_dir().join("quiet-clip-root");
        let mut eq = RichText::plain("e: ");
        eq.push("\u{fffc}", Marks { inline: Some(crate::docxml::to_inline(InlineKind::Equation("X_t".into()))), ..Default::default() });
        let blocks = vec![
            Block::new(BlockKind::Heading { level: 2, seq_auto: false }, RichText::plain("小节")),
            Block::new(BlockKind::Todo { done: true }, RichText::plain("done")),
            Block::new(BlockKind::Text, eq),
            { let mut b = Block::new(BlockKind::Image { src_kind: "path".into(), src: ".assets/a b.png".into(), width: None, height: None, caption: None, crop: None, share: None }, RichText::default()); b.align = Align::Center; b },
        ];
        let md = clipboard(Some("T"), &blocks, &root, None);
        let img = root.join(".assets/a b.png").to_string_lossy().replace(' ', "%20");
        assert!(md.starts_with("# T\n\n## 小节\n\n- [x] done\n\ne: $X_t$\n\n![]("), "{md}");
        assert!(md.contains(&img), "{md}");
        assert!(!clipboard(None, &blocks[..1], &root, None).contains("# T"));
    }

    #[test]
    fn exports_common_blocks() {
        let mut bold = RichText::plain("a ");
        bold.push("bold ", Marks { bold: true, ..Default::default() });
        bold.push("link", Marks { link: Some("https://x.y".into()), ..Default::default() });
        let doc = Document {
            title: RichText::plain("标题"),
            blocks: vec![
                Block::new(BlockKind::Heading { level: 2, seq_auto: false }, RichText::plain("小节")),
                Block::new(BlockKind::Text, bold),
                Block::new(BlockKind::Ordered { seq: None }, RichText::plain("one"))
                    .with_children(vec![Block::new(BlockKind::Bullet, RichText::plain("sub"))]),
                Block::new(BlockKind::Ordered { seq: None }, RichText::plain("two")),
                Block::new(BlockKind::Todo { done: true }, RichText::plain("done")),
                Block::new(BlockKind::Code { lang: "Rust".into(), caption: None, wrap: false, show_code: false, raw: false, lines: true }, RichText::plain("fn main() {}")),
                Block::new(BlockKind::Quote, RichText::default()).with_children(vec![Block::text("q")]),
                Block::new(BlockKind::Divider, RichText::default()),
            ],
            ..Default::default()
        };
        let md = to_markdown(&doc);
        assert_eq!(
            md,
            "# 标题\n\n## 小节\n\na **bold** [link](https://x.y)\n\n1. one\n    - sub\n2. two\n\n- [x] done\n\n```rust\nfn main() {}\n```\n\n> q\n\n---\n"
        );
    }

    /// What the editor writes back reads back the same, front matter and
    /// relative images included.
    #[test]
    fn markdown_files_round_trip() {
        let src = "---\ntitle: x\n---\n\n# Heading\n\nSome **bold**, *italic*, `code` and [a link](https://x.y).\n\n- one\n    - nested\n- two\n\n1. first\n2. second\n\n- [ ] todo\n- [x] done\n\n> quoted\n\n```rust\nfn main() {}\n```\n\n![alt](img/a%20b.png)\n\n| a | b |\n| --- | --- |\n| 1 | 2 |\n\n---\n";
        let base = Path::new(if cfg!(windows) { "C:/notes" } else { "/notes" });
        let doc = parse_file(src, "page", Some(base));
        assert_eq!(doc.title.text, "page");
        assert!(doc.blocks.iter().any(|b| matches!(&b.kind, BlockKind::Image { src, .. } if Path::new(src) == base.join("img").join("a b.png"))));
        let out = write_file(&doc, front_matter(src).0, Some(base));
        assert_eq!(out, src);
        assert_eq!(write_file(&parse_file(&out, "page", Some(base)), front_matter(&out).0, Some(base)), out);
    }

    /// A ```mermaid fence is a Mermaid code block (drawn as a diagram); either
    /// view saves back as the same fence.
    #[test]
    fn mermaid_fences_round_trip() {
        let src = "---\ntitle: x\n---\n\n```mermaid\nflowchart LR\n    A[开始] --> B{判断}\n```\n";
        let mut doc = parse_file(src, "page", None);
        let [b] = doc.blocks.as_mut_slice() else { panic!("{:?}", doc.blocks) };
        assert!(matches!(&b.kind, BlockKind::Code { lang, show_code: false, .. } if lang == "Mermaid"), "{:?}", b.kind);
        assert_eq!(write_file(&doc, front_matter(src).0, None), src);
        if let BlockKind::Code { show_code, .. } = &mut doc.blocks[0].kind { *show_code = true; }
        assert_eq!(write_file(&doc, front_matter(src).0, None), src);
        let doc = crate::docxml::parse(&crate::docxml::serialize(&doc)).unwrap();
        assert!(matches!(&doc.blocks[0].kind, BlockKind::Code { lang, show_code: true, .. } if lang == "Mermaid"));
    }

    /// Underline is written `<u>…</u>` and reads back as underline, nested in
    /// the other marks too; a `<u>` that was text (written `\<u>`) stays text.
    #[test]
    fn underline_round_trips() {
        let base = Path::new(if cfg!(windows) { "C:/notes" } else { "/notes" });
        let src = "Plain <u>under</u>, **<u>bold</u>**, *<u>it</u>*, ***<u>both</u>***, [<u>link</u>](https://x.y) and <u>a</u> **<u>b</u>** [<u>c</u>](https://x.y).\n\nOld \\<u>text\\</u> and `<u>code</u>`.\n\n```\n<u>fence</u>\n```\n";
        let doc = parse_file(src, "page", Some(base));
        let t = &doc.blocks[0].text;
        let under: String = t.spans().filter(|(_, m)| m.underline).map(|(r, _)| &t.text[r]).collect();
        assert_eq!(under, "underbolditbothlinkabc");
        assert!(t.spans().any(|(r, m)| m.underline && m.bold && m.italic && &t.text[r] == "both"));
        assert!(t.spans().any(|(r, m)| m.underline && m.link.as_deref() == Some("https://x.y") && &t.text[r] == "link"));
        let t = &doc.blocks[1].text;
        assert!(t.text.contains("<u>text</u>") && t.text.contains("<u>code</u>") && t.spans().all(|(_, m)| !m.underline), "{t:?}");
        assert!(doc.blocks[2].text.text.contains("<u>fence</u>"));
        // Saved as is, then edited (written fresh): the same text either way, and again after reopening.
        assert_eq!(write_file(&doc, front_matter(src).0, Some(base)), src);
        let fresh = to_markdown(&Document { blocks: doc.blocks.clone(), ..Default::default() });
        assert!(fresh.starts_with(src.lines().next().unwrap()) && fresh.contains("Old \\<u>text\\</u>"), "{fresh}");
        let again = to_markdown(&Document { blocks: parse_file(&fresh, "page", Some(base)).blocks, ..Default::default() });
        assert_eq!(again, fresh);
        // Copy as Markdown writes the same.
        let copied = clipboard(None, &doc.blocks[..1], base, None);
        assert_eq!(copied.trim_end(), src.lines().next().unwrap());
        // DocxXML keeps it.
        assert!(crate::docxml::serialize(&doc).contains("<u>under</u>"));
        // Marks inside one `<u>` (Typora, Obsidian) read the same; saving writes them run by run.
        let doc = parse_file("<u>a **b** [c](https://x.y)</u>\n", "page", None);
        let t = &doc.blocks[0].text;
        assert!(t.spans().all(|(_, m)| m.underline) && t.spans().any(|(r, m)| m.bold && &t.text[r] == "b"), "{t:?}");
        assert_eq!(to_markdown(&Document { blocks: doc.blocks.clone(), ..Default::default() }), "<u>a</u> **<u>b</u>** [<u>c</u>](https://x.y)\n");
    }

    /// Pasting into a Markdown file keeps what it can hold and nothing it can't.
    #[test]
    fn keepable_leaves_out_what_markdown_drops() {
        let xml = "<title>T</title>\n<p>交付 <time expire-time=\"1761200000000\" notify-time=\"1761199700000\" should-notify=\"false\">x</time> 前</p>\n<callout emoji=\"💡\">\n  <p>提示</p>\n</callout>\n<grid>\n  <column width-ratio=\"0.5\">\n    <p>左</p>\n  </column>\n  <column width-ratio=\"0.5\">\n    <blockquote>\n      <p>右引</p>\n    </blockquote>\n  </column>\n</grid>\n<countdown duration=\"60000\" start-time=\"0\" notify=\"false\" color=\"blue\" timing=\"false\"/>\n<p>公式 <latex>x^2</latex></p>\n";
        let doc = crate::docxml::parse(xml).unwrap();
        assert!(doc.blocks.iter().any(|b| matches!(b.kind, BlockKind::Countdown(_))), "{:?}", doc.blocks);
        let kept = keepable(doc.blocks);
        let out = crate::docxml::serialize(&Document { blocks: kept.clone(), ..Default::default() });
        assert!(!out.contains("<time") && !out.contains("<callout") && !out.contains("<grid") && !out.contains("<countdown"), "{out}");
        assert!(out.contains("<p>交付  前</p>") && out.contains("<p>提示</p>") && out.contains("<p>左</p>") && out.contains("<blockquote>") && out.contains("<latex>x^2</latex>"), "{out}");
        // Saved as Markdown and read back, nothing more goes missing.
        let md = write_file(&Document { blocks: kept.clone(), ..Default::default() }, "", None);
        assert_eq!(crate::docxml::serialize(&parse_file(&md, "", None)).matches("<p>").count(), out.matches("<p>").count(), "{md}");
    }

    #[test]
    fn display_math_round_trips() {
        let src = "---\ntitle: x\n---\n\n$$\nV &= I R \\\\\nQ_c &= 2I - I^2\n$$\n";
        let base = Path::new(if cfg!(windows) { "C:/notes" } else { "/notes" });
        let doc = parse_file(src, "page", Some(base));
        assert_eq!(write_file(&doc, front_matter(src).0, Some(base)), src);
    }

    /// #752: an equation in a heading, after Chinese with no space or with spaces inside its
    /// `$`s, came back from a .md file as `$…$` words.
    #[test]
    fn inline_math_after_cjk_round_trips() {
        let xml = "<title>T</title><h1>这是一号标题 <latex> 4^3 </latex></h1><h2>这是<latex>3^2</latex>标题</h2><p>价格$5和$6</p>";
        let doc = crate::docxml::parse(xml).unwrap();
        let md = write_file(&doc, "", None);
        let back = crate::docxml::serialize(&parse_file(&md, "T", None));
        assert!(back.contains("<h1>这是一号标题 <latex>4^3</latex></h1>"), "{md}\n{back}");
        assert!(back.contains("<h2>这是<latex>3^2</latex>标题</h2>"), "{md}\n{back}");
        assert!(back.contains("<p>价格$5和$6</p>"), "{md}\n{back}");
        assert_eq!(write_file(&parse_file(&md, "T", None), "", None), md);
    }

    #[test]
    fn display_math_export_keeps_surrounding_text() {
        let mut text = RichText::plain("before ");
        text.push(crate::model::EQUATION, Marks { inline: Some(crate::docxml::to_inline(InlineKind::Equation("V = I R\nQ = I^2".into()))), ..Default::default() });
        text.push(" after", Marks::default());
        let doc = Document { blocks: vec![Block::new(BlockKind::Text, text)], ..Default::default() };
        assert_eq!(to_markdown(&doc), "before $$\nV = I R\nQ = I^2\n$$ after\n");
    }

    #[test]
    fn an_edit_under_a_list_item_changes_its_own_line_only() {
        // Items over paragraphs and fenced code (with blank lines in it), set in by 4, by 3 and by a tab (#562).
        let file = "# 学习\n\n1. 第一步\n\n    先装好。\n\n    ```python\n    # 注释\n    print(1)\n\n    print(2)\n    ```\n\n2. 第二步\n\n    1. 整数\n\n        说明\n\n        ```python\n        x = 1\n\n        y = 2\n        ```\n\n    2. 字符串\n\n3. 三\n\n   三的说明\n\n- 点\n\n\t点的说明\n\n## 后面\n\n结尾。\n";
        fn count(bs: &[Block]) -> usize { bs.iter().map(|b| 1 + count(&b.children)).sum() }
        fn nth<'a>(bs: &'a mut [Block], n: &mut usize) -> Option<&'a mut Block> {
            for b in bs { if *n == 0 { return Some(b) } *n -= 1; if let Some(x) = nth(&mut b.children, n) { return Some(x) } }
            None
        }
        for crlf in [false, true] {
            let file = if crlf { file.replace('\n', "\r\n") } else { file.to_string() };
            for i in 0..count(&parse_file(&file, "t", Some(Path::new("/notes"))).blocks) {
                let out = preserved(&file, |d| {
                    let b = nth(&mut d.blocks, &mut i.clone()).unwrap();
                    b.text = RichText::plain(format!("{}z", b.text.plain_text()));
                });
                let (was, now): (Vec<&str>, Vec<&str>) = (file.lines().collect(), out.lines().collect());
                let changed: Vec<_> = was.iter().zip(&now).filter(|(a, b)| a != b).collect();
                assert!(now.len() == was.len() && changed.len() == 1, "block {i}:\n{out}");
            }
        }
    }

    #[test]
    fn nested_cell_escapes_dollars_across_lines() {
        let mut d = parse_file("| title |\n| --- |\n| body |\n", "t", None);
        let BlockKind::Table(t) = &mut d.blocks[0].kind else { panic!() };
        let mut quote = Block::text("");
        quote.kind = BlockKind::Quote;
        quote.children = vec![Block::text("$"), Block::new(BlockKind::Text, crate::paste::md_inline("<u>$</u>"))];
        t.rows[1][0].blocks = vec![quote];
        let md = write_file(&d, "", None);
        assert!(md.contains(r"\$<br><u>$</u>"), "{md}");
        assert_eq!(write_file(&parse_file(&md, "t", None), "", None), md);
    }

    #[test]
    fn markdown_table_keeps_nested_words_in_order() {
        let mut d = parse_file("| Kind | Content |\n| --- | --- |\n| sample | parent |\n", "t", None);
        let BlockKind::Table(t) = &mut d.blocks[0].kind else { panic!() };
        let cell = &mut t.rows[1][1];
        let mut parent = Block::text("parent");
        parent.kind = BlockKind::Todo { done: false };
        let mut child = Block::text("child");
        child.kind = BlockKind::Todo { done: true };
        parent.children.push(child);
        let mut quote = Block::text("");
        quote.kind = BlockKind::Quote;
        quote.children.push(Block::text("quoted | text"));
        cell.blocks = vec![parent, quote, Block::text("after")];
        let md = write_file(&d, "", None);
        assert!(md.contains("[ ] parent<br>[x] child<br>quoted \\| text<br>after"), "{md}");
        assert_eq!(write_file(&parse_file(&md, "t", None), "", None), md);
    }

    #[test]
    fn a_legacy_spacer_does_not_force_html_on_other_groups() {
        let original = "a\nb\n&nbsp;\nc\nd\n\n# More\n\ne\nf\ng\nh\n";
        assert_eq!(preserved(original, |_| {}), original);
        let saved = preserved(original, |d| d.blocks.insert(8, Block::text("")));
        assert_eq!(saved, "a\nb\n&nbsp;\nc\nd\n\n# More\n\ne\nf\n\ng\nh\n");
        assert_eq!(preserved(&saved, |_| {}), saved);
    }

    fn preserved(original: &str, edit: impl FnOnce(&mut Document)) -> String {
        let base = Path::new(if cfg!(windows) { "C:/notes" } else { "/notes" });
        let mut doc = parse_file(original, "t", Some(base));
        edit(&mut doc);
        let out = write_file_with(&doc, front_matter(original).0, &Options { base: Some(base), original: Some(original), ..Default::default() }).text;
        // Whatever was kept, the file reads back as the document.
        let canon = |d: &Document| write_file(d, "", Some(base));
        assert_eq!(canon(&parse_file(&out, "t", Some(base))), canon(&doc), "{out}");
        out
    }

    /// An `<img>` line is a picture like `![](…)`: relative paths resolve
    /// beside the file, and saving keeps the tag as written.
    #[test]
    fn html_images() {
        let src = "a\n\n<img src=\"img/a%20b.png\" width=\"240\">\n\n<img src=\"https://file.oss/image.png\" alt=\"\" width=\"auto\" height=\"auto\" >\n";
        let base = Path::new(if cfg!(windows) { "C:/notes" } else { "/notes" });
        let imgs: Vec<_> = parse_file(src, "t", Some(base)).blocks.into_iter().filter_map(|b| match b.kind {
            BlockKind::Image { src, width, .. } => Some((PathBuf::from(src), width)),
            _ => None,
        }).collect();
        assert_eq!(imgs, [(base.join("img").join("a b.png"), Some(240.)), (PathBuf::from("https://file.oss/image.png"), None)]);
        assert_eq!(preserved(src, |_| {}), src);
    }

    /// Only what changed is rewritten: other blocks keep their own syntax
    /// and the blank lines around them.
    #[test]
    fn saving_keeps_untouched_lines() {
        let src = "---\na: 1\n---\n* apple\n+ pear\n\n\nTitle\n\nfirst<br>second\n__bold__ text\n\n1. one\n1. two\n\n```\ncode\n```\n";
        // Nothing changed: byte for byte.
        assert_eq!(preserved(src, |_| {}), src);
        // One paragraph edited: only its line changes.
        let out = preserved(src, |d| {
            let b = d.blocks.iter_mut().find(|b| b.text.text == "Title").unwrap();
            b.text = RichText::plain("New title");
        });
        assert_eq!(out, src.replace("Title", "New title"));
        // A block added at the end and one removed in the middle.
        let out = preserved(src, |d| {
            d.blocks.retain(|b| b.text.text != "Title");
            d.blocks.push(Block::text("added"));
        });
        assert_eq!(out, "---\na: 1\n---\n* apple\n+ pear\n\nfirst<br>second\n__bold__ text\n\n1. one\n1. two\n\n```\ncode\n```\n\nadded\n");
        // Moving a block keeps its text.
        let out = preserved(src, |d| {
            let i = d.blocks.iter().position(|b| b.text.text == "Title").unwrap();
            let b = d.blocks.remove(i);
            d.blocks.insert(0, b);
        });
        assert!(out.starts_with("---\na: 1\n---\nTitle\n\n* apple\n+ pear\n"), "{out}");
        // Lines one break apart, as Obsidian writes them (#463): an edited or
        // added line keeps to that, also at the end; blank-line files keep theirs.
        assert_eq!(preserved("a\nb\nc\n", |d| d.blocks[1].text = RichText::plain("B")), "a\nB\nc\n");
        assert_eq!(preserved("a\nb\n", |d| d.blocks.insert(1, Block::text("new"))), "a\nnew\nb\n");
        assert_eq!(preserved("a\nb\n", |d| d.blocks.push(Block::text("new"))), "a\nb\nnew\n");
        assert_eq!(preserved("a\nb\n", |d| d.blocks.insert(0, Block::text("new"))), "new\n\na\nb\n");
        assert_eq!(preserved("a\n\nb\n", |d| d.blocks.insert(1, Block::text("new"))), "a\n\nnew\n\nb\n");
        assert_eq!(preserved("a\n\nb\n", |d| d.blocks[1].text = RichText::plain("B")), "a\n\nB\n");
        // Not a paragraph: set off as usual.
        assert_eq!(preserved("a\nb\n", |d| d.blocks.insert(1, Block::new(BlockKind::Heading { level: 2, seq_auto: false }, RichText::plain("h")))), "a\n\n## h\n\nb\n");
        assert!(out.contains("first<br>second\n__bold__ text"));
        // A list item turned into a paragraph gets its blank line.
        let out = preserved("- a\n- b\n", |d| d.blocks[1].kind = BlockKind::Text);
        assert_eq!(out, "- a\n\nb\n");
        // CRLF files stay CRLF.
        let crlf = src.replace('\n', "\r\n");
        assert_eq!(preserved(&crlf, |_| {}), crlf);
    }

    /// A block edited in a file keeps what this reader takes as words but
    /// Obsidian, Typora or a plugin may not: written back as it was, not escaped.
    #[test]
    fn edited_blocks_keep_what_the_reader_takes_as_words() {
        let typed = |src: &str| {
            let base = Path::new(if cfg!(windows) { "C:/notes" } else { "/notes" });
            let mut doc = parse_file(src, "t", Some(base));
            let b = doc.blocks.iter_mut().rev().find(|b| b.kind.has_text() && !b.text.is_empty()).unwrap();
            b.text.push(" Z", Marks::default());
            write_file_with(&doc, front_matter(src).0, &Options { base: Some(base), original: Some(src), ..Default::default() }).text
        };
        for src in ["- [/] half", "- [-] cancelled", "a #my_tag b", "text^[inline note] more", "x<sup>2</sup> <mark>hi</mark> <span style=\"color:red\">r</span>",
            "<div class=\"x\">", "<!-- c -->", "[a][r]", "<https://a.b>", "line one\\", "==hi== %%note%% ^abc123", "Key:: value", "snake_case and 2*3"] {
            assert_eq!(typed(&format!("{src}\n")), format!("{src} Z\n"), "{src}");
        }
        // An escape the author wrote stays, though this reader would not need it.
        assert_eq!(typed("say \\<b>hi\\</b>\n"), "say \\<b>hi\\</b> Z\n");
        // A bare address stays bare (not `[url](url)`), its `_` unescaped.
        assert_eq!(typed("see https://a.b/c_d x\n"), "see https://a.b/c_d x Z\n");
        assert_eq!(typed("see www.a.bc x\n"), "see www.a.bc x Z\n");
        // `~x~` is not an underline in a file (it is in a paste from Feishu).
        assert_eq!(typed("a ~x~ b\n"), "a ~x~ b Z\n");
        assert!(crate::paste::markdown_to_blocks("a ~x~ b", crate::paste::Off::default())[0].text.runs.iter().any(|r| r.marks.underline));
        // A fence label we know no language by stays; one we know keeps its language.
        assert_eq!(preserved("```dataview\nLIST\n```\n", |d| d.blocks[0].text = RichText::plain("TABLE x")), "```dataview\nTABLE x\n```\n");
        assert_eq!(preserved("```DataviewJS\ndv\n```\n", |d| d.blocks[0].text = RichText::plain("dv.x")), "```DataviewJS\ndv.x\n```\n");
        assert_eq!(preserved("```js\nx\n```\n", |d| d.blocks[0].text = RichText::plain("y")), "```js\ny\n```\n");
    }

    /// An edited block keeps how the file wrote its kind of block: item
    /// markers, `1)`, `[X]`, tabs for nesting, `~~~`, the language's name;
    /// Obsidian's lines inside a callout stay one quote; `#######` is words.
    #[test]
    fn edited_blocks_keep_how_the_file_wrote_them() {
        let typed = |src: &str| preserved(src, |d| {
            fn first(bs: &mut [Block]) -> Option<&mut Block> { bs.iter_mut().find_map(|b| if b.kind.has_text() && !b.text.is_empty() { Some(b) } else { first(&mut b.children) }) }
            // Typed at the end, as the editor does: with the marks there (a callout's title is bold).
            let b = first(&mut d.blocks).unwrap();
            let m = b.text.spans().last().map(|(_, m)| m.clone()).unwrap_or_default();
            b.text.push(" Z", m);
        });
        assert_eq!(typed("* a\n* b\n"), "* a Z\n* b\n");
        assert_eq!(typed("+ a\n"), "+ a Z\n");
        assert_eq!(typed("1) one\n2) two\n"), "1) one Z\n2) two\n");
        assert_eq!(typed("- [X] done\n"), "- [X] done Z\n");
        assert_eq!(typed("- a\n\t- b\n\t\t- c\n"), "- a Z\n\t- b\n\t\t- c\n");
        assert_eq!(typed("~~~py\nx\n~~~\n"), "~~~py\nx Z\n~~~\n");
        // Bullets and to-dos are one list: editing one leaves no blank line between.
        assert_eq!(typed("- [/] half\n- [ ] open\n"), "- [/] half Z\n- [ ] open\n");
        assert_eq!(preserved("- [/] half\n- [ ] open\n", |d| d.blocks[1].text.push(" Z", Marks::default())), "- [/] half\n- [ ] open Z\n");
        // A callout inside a callout, as Obsidian nests them: still nested after an edit.
        assert_eq!(typed("> [!note] Outer\n> > [!tip] Inner\n> > inner body\n"), "> [!note] Outer Z\n> > [!tip] Inner\n> > inner body\n");
        assert_eq!(preserved("> [!note] Outer\n> > [!tip] Inner\n> > inner body\n", |d| d.blocks[0].children[1].children[1].text.push(" Z", Marks::default())), "> [!note] Outer\n> > [!tip] Inner\n> > inner body Z\n");
        assert!(matches!(parse_file("> [!note] Outer\n> > [!tip] Inner\n", "t", None).blocks[0].children[1].kind, BlockKind::Callout { .. }));
        assert_eq!(typed("####### seven\n"), "####### seven Z\n");
        // A display equation of one line, its block written again: still a display equation.
        let eq = |d: &mut Document| { let b = &mut d.blocks[1]; let m = Marks { inline: Some(crate::docxml::to_inline(InlineKind::Equation("x^2".into()))), ..Default::default() }; b.text = RichText::default(); b.text.push(crate::model::EQUATION, m); };
        assert_eq!(preserved("a\n\n$$\nx\n$$\n", eq), "a\n\n$$\nx^2\n$$\n");
        assert_eq!(parse_file("####### seven\n", "t", None).blocks[0].kind, BlockKind::Text);
    }

    /// A paragraph or item that opens like another block is escaped there, so
    /// it reads back as itself; an escape a file has there stays when edited.
    #[test]
    fn words_that_open_like_a_block_stay_words() {
        let base = Path::new(if cfg!(windows) { "C:/notes" } else { "/notes" });
        for t in ["# not a heading", "## two", "#", "1. not a list", "12) nor this", "- nor", "+ nor", "> not a quote", "---", "--"] {
            let doc = Document { blocks: vec![Block::text(t), Block::new(BlockKind::Bullet, RichText::plain(t))], ..Default::default() };
            let out = write_file(&doc, "", Some(base));
            let back = parse_file(&out, "t", Some(base));
            assert_eq!(back.blocks.iter().map(|b| (b.kind.clone(), b.text.text.clone())).collect::<Vec<_>>(),
                [(BlockKind::Text, t.to_string()), (BlockKind::Bullet, t.to_string())], "{out}");
        }
        assert_eq!(write_file(&Document { blocks: vec![Block::text("#tag 2. x")], ..Default::default() }, "", Some(base)), "#tag 2. x\n");
        assert_eq!(preserved("1\\. not a list\n", |d| d.blocks[0].text.push(" Z", Marks::default())), "1\\. not a list Z\n");
        assert_eq!(preserved("\\# not a heading\n", |d| d.blocks[0].text.push(" Z", Marks::default())), "\\# not a heading Z\n");
    }

    /// Where not even the whole file written afresh would read back (the
    /// writer cannot say what the file does), saving keeps the untouched lines
    /// rather than rewriting all of them.
    #[test]
    fn untouched_lines_outlive_what_the_writer_cannot_say() {
        let src = "- [ ] todo\n\n~x~ ~~y~~\n\n\n* star\n    indented\n";
        let base = Path::new(if cfg!(windows) { "C:/notes" } else { "/notes" });
        let mut doc = parse_file(src, "t", Some(base));
        let i = doc.blocks.iter().position(|b| b.text.text == "star").unwrap();
        doc.blocks[i].text.push(" Z", Marks::default());
        let out = write_file_with(&doc, "", &Options { base: Some(base), original: Some(src), ..Default::default() }).text;
        assert!(out.starts_with("- [ ] todo\n\n~x~ ~~y~~\n\n\n"), "{out}");
    }

    /// Random files and random edits: the saved file always reads back as
    /// the edited document (`preserved` checks), and an untouched one is unchanged.
    #[test]
    fn random_edits_keep_files_readable() {
        let parts = ["* star", "- dash", "+ plus", "1. one", "3) three", "- [ ] todo", "- [x] done", "# Head", "Setext\n===", "para <b>html</b>", "__under__ bold",
            "> quote\n> more", "```\nfence\n\nblank\n```", "---", "| a | b |\n| - | - |\n| 1 | 2 |", "![alt](x.png)", "text\nlazy"];
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        let mut rand = |n: usize| { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; (seed % n as u64) as usize };
        for _ in 0..400 {
            let mut src = String::new();
            for _ in 0..1 + rand(8) {
                src.push_str(parts[rand(parts.len())]);
                src.push_str(["\n", "\n\n", "\n\n\n"][rand(3)]);
            }
            assert_eq!(preserved(&src, |_| {}).trim_end(), src.trim_end(), "untouched");
            preserved(&src, |d| {
                for _ in 0..1 + rand(3) {
                    let n = d.blocks.len();
                    match rand(4) {
                        0 if n > 1 => { d.blocks.remove(rand(n)); }
                        1 => d.blocks.insert(rand(n + 1), Block::text("new")),
                        2 => { let i = rand(n); if d.blocks[i].kind.has_text() { d.blocks[i].text = RichText::plain("edited"); } }
                        _ => { let i = rand(n); if d.blocks[i].kind.has_text() && !matches!(d.blocks[i].kind, BlockKind::Code { .. }) && d.blocks[i].children.is_empty() && d.blocks[i].text.text.trim() == d.blocks[i].text.text { d.blocks[i].kind = [BlockKind::Text, BlockKind::Bullet, BlockKind::Ordered { seq: None }][rand(3)].clone(); } }
                    }
                }
            });
        }
    }

    /// Found by the format fuzzer: an address in bold (italics, a strike) with words after it
    /// across a tab or a space read back as a link and the rest, written apart the next time.
    #[test]
    fn emphasis_stays_open_across_spaces_after_an_address() {
        for md in ["- [x] ***<u>)\thttp://a.b/</u>***\n", "*http://a.b/c?d=1&e=2\t\\`*\n", "###### **http://a.b/c?d=1&e=2+ \u{200b}**\n", "~~#\u{a0}http://a.b/~~\n", "**a** b **c**\n"] {
            assert_eq!(write_file(&parse_file(md, "", None), "", None), md);
        }
    }

    /// Found by the format fuzzer: a paragraph a space in, after a list and an empty line, read
    /// back as the last item's (CommonMark: it has to be in as far as the item's words).
    #[test]
    fn a_paragraph_less_in_than_an_items_words_is_not_the_items() {
        let doc = parse_file("- [ ] \n    -\n\n    [x](y.md)\n\n é\n", "t", None);
        assert_eq!(crate::docxml::serialize(&doc), "<title>t</title>\n<checkbox done=\"false\">\n  <ul>\n    <li></li>\n  </ul>\n  <p><a href=\"y.md\">x</a></p>\n</checkbox>\n<p> é</p>\n");
        let kids = |md: &str| parse_file(md, "t", None).blocks[0].children.len();
        assert_eq!((kids("1. a\n\n  b\n"), kids("1. a\n\n   b\n"), kids("- a\n\n  b\n")), (0, 1, 1));
    }

    /// Found by the format fuzzer: an Obsidian callout whose body was an empty paragraph and
    /// blocks Markdown has nothing for was written with that paragraph, `> &nbsp;`, read back as
    /// no body; one whose title started with a space had two after its type.
    #[test]
    fn an_obsidian_callouts_empty_body_and_title_read_back() {
        let doc = crate::docxml::parse("<title></title><callout emoji=\"💡\" md-type=\"note+\"><datatable src=\"a.sqlite\" height=\"258\"/><p></p></callout><callout emoji=\"💡\" md-type=\"warning-\"><p><b> -</b></p></callout>").unwrap();
        let md = write_file(&doc, "", None);
        assert_eq!(md, "> [!note]+\n\n> [!warning]- -\n");
        assert_eq!(write_file(&parse_file(&md, "", None), "", None), md);
        // a bold paragraph first after such blocks is its title, as read back
        let doc = crate::docxml::parse("<title></title><callout emoji=\"💡\" md-type=\"warning-\"><datatable src=\"a.sqlite\" height=\"258\"/><p><a href=\"https://a.com/\"><b>'</b></a></p></callout>").unwrap();
        let md = write_file(&doc, "", None);
        assert_eq!(md, "> [!warning]- ['](https://a.com/)\n");
        assert_eq!(write_file(&parse_file(&md, "", None), "", None), md);
    }

    /// Found by the format fuzzer: 下载为 Markdown wrote a paragraph after a list starting with
    /// spaces and then marked words (`  **^**x`) as it was, read back as the list's last item's.
    #[test]
    fn an_exported_paragraph_after_a_list_starts_with_no_space() {
        let doc = crate::docxml::parse("<title></title><checkbox done=\"false\">a</checkbox><p>  <b>^</b>x</p>").unwrap();
        assert_eq!(export(&doc, &Options::default()).text, "- [ ] a\n\n**^**x\n");
    }

    /// Found by the format fuzzer: a file of front matter alone, its closing `---` last with no
    /// line break, saved with words added had them on that line (`--- 改`): no front matter then.
    #[test]
    fn words_after_front_matter_ending_the_file_start_a_line() {
        let src = "---\na: 1\n---";
        let mut doc = parse_file(src, "t", None);
        doc.blocks = vec![Block::new(BlockKind::Text, RichText::plain("改"))];
        let out = write_file_with(&doc, front_matter(src).0, &Options { original: Some(src), ..Default::default() }).text;
        assert_eq!(out, "---\na: 1\n---\n改\n");
        assert_eq!(front_matter(&out).0, "---\na: 1\n---\n");
    }

    /// Found by the format fuzzer: an Obsidian callout's first line all in bold with an object in
    /// it (a citation, written as its words) was written as its body, and as its title the next
    /// time, read back as words.
    #[test]
    fn a_callouts_bold_first_line_with_an_object_is_its_title() {
        let doc = crate::docxml::parse("<title></title><callout emoji=\"📌\" md-type=\"tip\"><p><b><cite type=\"doc\" doc-id=\"doc-1\" file-type=\"docx\">`</cite> <latex>x</latex></b></p></callout>").unwrap();
        let md = write_file(&doc, "", None);
        assert_eq!(md, "> [!tip] \\` $x$\n");
        assert_eq!(write_file(&parse_file(&md, "", None), "", None), md);
    }

    /// Found by the format fuzzer: a `$` right after an equation, `$x$$`, kept it from closing
    /// when read.
    #[test]
    fn a_dollar_after_an_equation_is_escaped() {
        let doc = crate::docxml::parse("<title></title><p><latex>E=mc^2</latex>$ a</p>").unwrap();
        let md = write_file(&doc, "", None);
        assert_eq!(md, "$E=mc^2$\\$ a\n");
        assert_eq!(crate::docxml::serialize(&parse_file(&md, "", None)), crate::docxml::serialize(&doc));
    }

    /// Found by the format fuzzer: emphasis around code, after an escaped backtick, closed at its
    /// marker inside the code (the escaped one was taken for the only backtick before it).
    #[test]
    fn code_after_an_escaped_backtick_is_passed_over() {
        for md in ["- *<u>\\`</u>`中文*`*\n", "*\\`x^2`]*`*\n"] {
            assert_eq!(write_file(&parse_file(md, "", None), "", None), md);
        }
    }

    /// Found by the format fuzzer: code's spaces at its ends were written outside it, as
    /// emphasis's are, and the file was written afresh on saving untouched.
    #[test]
    fn codes_spaces_at_its_ends_are_its_own() {
        let doc = crate::docxml::parse("<title></title><p>a<code> ``a</code>b <b><code> x </code></b> <code>y </code></p>").unwrap();
        let md = write_file(&doc, "", None);
        assert_eq!(md, "a``` ``a```b **`  x  `** `y `\n");
        assert_eq!(crate::docxml::serialize(&parse_file(&md, "", None)), crate::docxml::serialize(&doc));
        let src = "` ``a`b`` a_b_c\n";
        assert_eq!(write_file_with(&parse_file(src, "t", None), "", &Options { original: Some(src), ..Default::default() }).text, src);
    }

    /// Found by the format fuzzer: a line starting with an equation, `$$y$$ words`, opened a
    /// display equation that went on to a line ending in `$$` further down, taking all between.
    #[test]
    fn an_equation_in_a_line_of_words_opens_no_display_one() {
        let doc = parse_file("$$y$$  &amp;  $$y$$\n", "t", None);
        assert_eq!(crate::docxml::serialize(&doc).matches("<latex>y</latex>").count(), 2);
        let src = "$$y$$ 红\n\n* a\n\n> b $$y$$\n";
        let doc = parse_file(src, "t", None);
        assert_eq!(doc.blocks.len(), 3);
        assert_eq!(write_file_with(&doc, "", &Options { original: Some(src), ..Default::default() }).text, src);
    }

    /// Found by the format fuzzer: words typed after a display equation (an equation of several
    /// lines) were written after its closing `$$`, which then closed nothing: the equation read
    /// back as words.
    #[test]
    fn an_equation_of_several_lines_among_words_is_written_on_one() {
        let src = "a\n\n$$\n\\frac{a}{b}\n+ c\n$$\n";
        let mut doc = parse_file(src, "t", None);
        doc.blocks[1].text.push(" 改", Marks::default());
        let out = write_file_with(&doc, "", &Options { original: Some(src), ..Default::default() }).text;
        assert_eq!(out, "a\n\n$\\frac{a}{b} + c$ 改\n");
        assert_eq!(write_file(&parse_file(&out, "t", None), "", None), out);
    }

    /// Found by the format fuzzer: a paragraph starting with spaces under a list (an item a tab
    /// in) wasn't kept as the file had it when saved untouched, but written afresh.
    #[test]
    fn a_paragraph_with_spaces_under_a_list_is_kept() {
        let src = "\t* a\n\n    code line\n    b\n";
        let doc = parse_file(src, "t", None);
        assert_eq!(write_file_with(&doc, "", &Options { original: Some(src), ..Default::default() }).text, src);
    }

    /// Found by the format fuzzer: a file ending in an empty paragraph (`\t&nbsp;`) lost it on
    /// saving untouched, as though it were the empty line the editor keeps at the end.
    #[test]
    fn a_files_own_last_empty_paragraph_stays() {
        let src = "a\n\n\t&nbsp;\n";
        let doc = parse_file(src, "t", None);
        assert_eq!(write_file_with(&doc, "", &Options { original: Some(src), ..Default::default() }).text, src);
        // (one the editor added is none of the file's)
        let mut more = doc.clone();
        more.blocks.push(Block::new(BlockKind::Text, RichText::default()));
        assert_eq!(write_file_with(&more, "", &Options { original: Some(src), ..Default::default() }).text, src);
        assert_eq!(write_file(&more, "", None), "a\n");
        let src = "---\na: 1\n---\n \n";
        assert_eq!(write_file_with(&parse_file(src, "t", None), "---\na: 1\n---\n", &Options { original: Some(src), ..Default::default() }).text, "---\na: 1\n---\n");
    }

    /// Found by the format fuzzer: a table cell's paragraphs were written each on its own, then
    /// joined (`<br>`): read back as one, its `$`s were escaped otherwise; and a `$` before a
    /// no-break space opens an equation as read.
    #[test]
    fn a_cells_paragraphs_are_written_as_one() {
        let doc = crate::docxml::parse("<title></title><table><tr><td><p><b>$</b></p><p>$</p><p></p><p>a</p></td></tr></table><p>$\u{a0}!<a href=\"#标题\">é*1.$</a></p>").unwrap();
        let md = write_file(&doc, "", None);
        assert_eq!(md, "| **\\$**<br>$<br>a |\n| --- |\n\n\\$\u{a0}\\![é\\*1.$](#标题)\n");
        assert_eq!(write_file(&parse_file(&md, "", None), "", None), md);
    }

    /// #793: a cell's to-dos are written `[ ]` / `[x]`, a block a line, and read back as to-dos, so
    /// a table read as Markdown and written back keeps them; words that look like one stay words.
    /// A to-do whose first line is empty is `[x]<br>…` (the format fuzzer's seeds 20, 84, 123, 242).
    #[test]
    fn a_cells_todos_round_trip() {
        let doc = crate::docxml::parse("<title></title><table><thead><tr><th><p>Task</p></th><th><p>[ ] words</p></th></tr></thead>\
            <tbody><tr><td><checkbox done=\"false\">open</checkbox><checkbox done=\"true\">done</checkbox><p>a note</p><p></p></td><td><checkbox done=\"true\"></checkbox></td></tr></tbody></table>").unwrap();
        assert!(losses(&doc).is_empty(), "{:?}", losses(&doc));
        let md = write_file(&doc, "", None);
        assert_eq!(md, "| Task | \\[ \\] words |\n| --- | --- |\n| [ ] open<br>[x] done<br>a note<br> | [x] |\n");
        let back = parse_file(&md, "", None);
        let cells = |d: &Document| { let BlockKind::Table(t) = &d.blocks[0].kind else { panic!() }; t.rows.iter().flatten().map(|c| c.blocks.iter().map(|b| (b.kind.clone(), b.text.text.clone())).collect::<Vec<_>>()).collect::<Vec<_>>() };
        assert_eq!(cells(&back), cells(&doc));
        assert_eq!(write_file(&back, "", None), md);
        let mut first_empty = doc.clone();
        let BlockKind::Table(t) = &mut first_empty.blocks[0].kind else { panic!() };
        t.rows[1][0].blocks[0].text = RichText::plain("\nnext");
        let md = write_file(&first_empty, "", None);
        assert!(md.contains("| [ ]<br>next<br>[x] done"), "{md}");
        assert_eq!(write_file(&parse_file(&md, "", None), "", None), md);
        assert!(losses(&first_empty).contains(&Loss::LineBreaks) && !losses(&first_empty).contains(&Loss::Table));
    }

    /// Found by the format fuzzer: a `$` before a line break in a table's cell (`$<br>**$**`).
    #[test]
    fn a_dollar_before_a_line_break_is_escaped() {
        let mut t = RichText::plain("$\n");
        t.push("$", Marks { bold: true, ..Default::default() });
        let mut table = crate::docxml::parse("<title></title><table><tr><td><p></p></td></tr></table>").unwrap();
        let BlockKind::Table(tb) = &mut table.blocks[0].kind else { panic!() };
        tb.rows[0][0].blocks[0].text = t;
        let md = write_file(&table, "", None);
        assert_eq!(md, "| \\$<br>**$** |\n| --- |\n");
        assert_eq!(write_file(&parse_file(&md, "", None), "", None), md);
    }

    /// Found by the format fuzzer: an empty equation was written `$$`, which read back as an
    /// equation of what came after it up to a `$`.
    #[test]
    fn an_empty_equation_is_written_as_nothing() {
        let doc = crate::docxml::parse("<title></title><p>a<latex/><a href=\"https://a.com/\"><b><em>$</em></b></a></p>").unwrap();
        let md = write_file(&doc, "", None);
        assert_eq!(md, "a[***$***](https://a.com/)\n");
        assert_eq!(write_file(&parse_file(&md, "", None), "", None), md);
        // a display one too (a centred paragraph of it alone)
        let doc = crate::docxml::parse("<title></title><p align=\"center\"><latex/></p><p>b</p>").unwrap();
        let md = write_file(&doc, "", None);
        assert_eq!(write_file(&parse_file(&md, "", None), "", None), md);
        assert!(!md.contains('$'), "{md}");
    }

    /// Found by the format fuzzer: a picture's caption with `](` in it, escaped, ended its alt there.
    #[test]
    fn a_pictures_caption_may_hold_brackets() {
        let doc = crate::docxml::parse("<title></title><img path=\"/lib/.assets/a b.png\" caption=\"]((\" align=\"center\"/>").unwrap();
        let md = write_file(&doc, "", None);
        assert_eq!(md, "![\\]((](/lib/.assets/a%20b.png)\n");
        assert_eq!(write_file(&parse_file(&md, "", None), "", None), md);
    }

    /// Found by the format fuzzer: an empty item after one with children read back as a paragraph
    /// line, `-` (an empty item can't interrupt a paragraph, but those lines were the item's).
    #[test]
    fn an_empty_item_after_one_with_children_stays_an_item() {
        let doc = crate::docxml::parse("<title></title><ul><li><p></p><p></p></li><li></li></ul>").unwrap();
        let md = write_file(&doc, "", None);
        assert_eq!(md, "- \n    &nbsp;\n-\n");
        assert_eq!(write_file(&parse_file(&md, "", None), "", None), md);
        assert_eq!(parse_file("a\n-\n", "", None).blocks[1].kind, BlockKind::Text);
    }

    /// Found by the format fuzzer: emphasised spaces alone between two runs of the same emphasis
    /// (code, then an address) were written outside it, the emphasis closed and opened again.
    #[test]
    fn emphasised_spaces_alone_stay_inside() {
        let doc = crate::docxml::parse("<title></title><p><em><code>&lt;</code>  http://a.b/</em> <b>a</b><span text-color=\"red\"><b> </b></span><b>b</b> <b>c</b> <i>d</i></p>").unwrap();
        let md = write_file(&doc, "", None);
        assert_eq!(md, "*`<`  http://a.b/* **a b** **c** *d*\n");
        assert_eq!(write_file(&parse_file(&md, "", None), "", None), md);
    }

    /// Found by the format fuzzer: a heading's words ending in `#`s after a space, or only `#`s,
    /// read back without them, as its closing `#`s.
    #[test]
    fn a_headings_closing_hashes_are_its_words() {
        let doc = crate::docxml::parse("<title></title><h5>#</h5><h2>a #</h2><h3>C#</h3><h1>a ##</h1>").unwrap();
        let md = write_file(&doc, "", None);
        assert_eq!(md, "##### \\#\n\n## a \\#\n\n### C#\n\n# a \\##\n");
        assert_eq!(crate::docxml::serialize(&parse_file(&md, "", None)), crate::docxml::serialize(&doc));
    }

    /// Found by the format fuzzer: an underline ending in a backslash (`\\`) was taken for an
    /// escaped `</u>` and closed and opened again before more of it.
    #[test]
    fn an_underline_ending_in_a_backslash_stays_open() {
        for md in ["<u>\\\\http://a.b/</u>\n", "<u>a\\\\</u> b\n"] {
            assert_eq!(write_file(&parse_file(md, "", None), "", None), md);
        }
    }

    /// Found by the format fuzzer: a 打开超链接 button, meant to be written as a link, was written
    /// as words with brackets escaped, `\[é'\](https://…)`, whose address ran on into what followed.
    #[test]
    fn a_link_button_is_written_as_a_link() {
        let doc = crate::docxml::parse("<title></title><p><button action=\"OpenLink\" src=\"https://x.cn/?a=1&amp;b\" background-color=\"light-blue\">é'*</button><em>h</em> <button action=\"FollowPage\">跟</button></p>").unwrap();
        let md = write_file(&doc, "", None);
        assert_eq!(md, "[é'\\*](https://x.cn/?a=1&b)*h* 跟\n");
        assert_eq!(write_file(&parse_file(&md, "", None), "", None), md);
    }

    /// Found by the format fuzzer: words like an equation, `$…$`, read back as one.
    #[test]
    fn words_like_an_equation_stay_words() {
        let doc = crate::docxml::parse("<title></title><ol><li><em>$http://a.b/c?d=1&amp;e=2]1.$</em> $x$ costs $5 and $$y$$</li></ol>").unwrap();
        let md = write_file(&doc, "", None);
        assert_eq!(md, "1. *\\$http://a.b/c?d=1&e=2\\]1.$* \\$x$ costs \\$5 and \\$\\$y$\\$\n");
        // (with no `$` after it, none: it can't open one)
        let doc = crate::docxml::parse("<title></title><p>costs $5</p>").unwrap();
        assert_eq!(write_file(&doc, "", None), "costs $5\n");
        // (nor money with a price after it, which the reader takes for money too)
        let doc = crate::docxml::parse("<title></title><p>costs $5 and $10</p>").unwrap();
        assert_eq!(write_file(&doc, "", None), "costs $5 and $10\n");
        assert!(!crate::docxml::serialize(&parse_file("costs $5 and $10\n", "", None)).contains("<latex"));
        let doc = crate::docxml::parse("<title></title><ol><li><a href=\"mailto:a@b.c\"><b><del>$é$</del></b></a><code>é</code></li></ol>").unwrap();
        assert_eq!(write_file(&doc, "", None), "1. [**~~\\$é$~~**](mailto:a@b.c)`é`\n");
        // (the address gets its link, as any in words)
        assert_eq!(write_file(&parse_file(&md, "", None), "", None), md);
        assert!(!crate::docxml::serialize(&parse_file(&md, "", None)).contains("<latex"));
    }

    /// Found by the format fuzzer: a run written apart (spaces alone, a wiki link) after one that
    /// kept spaces outside its markers left those counted, and the next cut into a character.
    #[test]
    fn spaces_kept_outside_markers_count_only_for_the_next_run() {
        let mut t = RichText::default();
        t.push("a\u{a0}", Marks { bold: true, ..Default::default() });
        t.push("页", Marks { link: Some("quiet-wiki:页".into()), ..Default::default() });
        t.push("\u{a0}", Marks { bold: true, ..Default::default() });
        t.push("b", Marks { bold: true, ..Default::default() });
        let doc = Document { blocks: vec![Block::new(BlockKind::Text, t)], ..Default::default() };
        assert_eq!(write_file(&doc, "", None), "**a**\u{a0}[[页]]\u{a0}**b**\n");
    }

    /// Found by the format fuzzer: a sized picture's caption with spaces at an end was written so
    /// in `alt`, which reads back without them.
    #[test]
    fn a_pictures_alt_is_written_trimmed() {
        let doc = crate::docxml::parse("<title></title><img href=\"pics/a.jpg\" width=\"330\" caption=\"  =$\"/><img href=\"pics/a.jpg\" width=\"330\" caption=\" \"/>").unwrap();
        let md = write_file(&doc, "", None);
        assert_eq!(md, "<img src=\"pics/a.jpg\" alt=\"=$\" width=\"330\">\n\n<img src=\"pics/a.jpg\" width=\"330\">\n");
        assert_eq!(write_file(&parse_file(&md, "", None), "", None), md);
    }

    /// Found by the format fuzzer: emphasis around code holding its delimiter ended inside the code.
    #[test]
    fn emphasis_around_code_with_its_marker_reads_back() {
        let doc = crate::docxml::parse("<title></title><ul><li><em><u><code>*</code></u></em> <b><code>a**b</code></b> <del><code>~~</code></del></li></ul>").unwrap();
        let md = write_file(&doc, "", None);
        assert_eq!(md, "- *<u>`*`</u>* **`a**b`** ~~`~~`~~\n");
        assert_eq!(crate::docxml::serialize(&parse_file(&md, "", None)), crate::docxml::serialize(&doc));
    }

    /// Found by the format fuzzer: emphasis ending in an escaped `*` was closed and opened again
    /// before more of it (`*\***…*`), which reads otherwise.
    #[test]
    fn emphasis_ending_in_an_escaped_star_stays_open() {
        for md in ["*\\*http://a.b/*\n", "**a\\*b** c\n", "~~a\\~http://a.b/~~\n"] {
            assert_eq!(write_file(&parse_file(md, "", None), "", None), md);
        }
    }

    /// Found by the format fuzzer: a link's words of code holding `]` ended the link there.
    #[test]
    fn a_links_code_may_hold_a_bracket() {
        let doc = crate::docxml::parse("<title></title><ul><li><a href=\"#标题\"><b><code>]</code></b></a> <a href=\"https://a.b\"><code>a]`b</code>c</a></li></ul>").unwrap();
        let md = write_file(&doc, "", None);
        assert_eq!(md, "- [**`]`**](#标题) [``a]`b``](https://a.b)[c](https://a.b)\n");
        assert_eq!(crate::docxml::serialize(&parse_file(&md, "", None)), crate::docxml::serialize(&doc));
        // (a code span going past the bracket is code, CommonMark too)
        assert_eq!(crate::docxml::serialize(&parse_file("[a`](https://a.b) `b]\n", "", None)), "<title></title>\n<p>[a<code>](https://a.b) </code>b]</p>\n");
    }

    /// Found by the format fuzzer: a bare address with words right after it that it would run on
    /// into (`#**$**`, `*Z*`) read back longer.
    #[test]
    fn an_address_the_words_after_would_run_into_is_a_link() {
        let doc = crate::docxml::parse("<title></title><p><a href=\"http://a.b/c?d=1&amp;e=2#\">http://a.b/c?d=1&amp;e=2#</a><b>$</b> x <a href=\"http://a.b/c\">http://a.b/c</a><em>Z</em> <a href=\"http://a.b/d\">http://a.b/d</a>, <a href=\"http://a.b/e_f\">http://a.b/e_f</a> y</p>").unwrap();
        let md = write_file(&doc, "", None);
        assert_eq!(md, "[http://a.b/c?d=1&e=2#](http://a.b/c?d=1&e=2#)**$** x [http://a.b/c](http://a.b/c)*Z* http://a.b/d, http://a.b/e_f y\n");
        assert_eq!(crate::docxml::serialize(&parse_file(&md, "", None)), crate::docxml::serialize(&doc));
        // An address in words, not yet a link, is written as the link it reads back as.
        for (xml, md) in [("http://a.b/c?d=1&amp;e=2#<b>$</b>", "[http://a.b/c?d=1&e=2#](http://a.b/c?d=1&e=2#)**$**\n"), ("see www.a.bc<em>x</em> y", "see [www.a.bc](https://www.a.bc)*x* y\n"),
            ("http://a.b/c?d=1&amp;e=2<a href=\"https://a.com\"><code>=</code></a>", "[http://a.b/c?d=1&e=2](http://a.b/c?d=1&e=2)[`=`](https://a.com)\n"), ("http://a.b/c <b>x</b>", "http://a.b/c **x**\n"),
            // (in emphasis going on, before a footnote)
            ("<em>http://a.b/c^|<del>-</del></em>", "*[http://a.b/c^|](http://a.b/c^|)~~-~~*\n"), ("http://a.b/c2a<footnote-ref id=\"note\"/>", "[http://a.b/c2a](http://a.b/c2a)[^note]\n"),
            ("http://a.b/c2a<footnote-ref id=\"1\"/><b>x</b>", "[http://a.b/c2a](http://a.b/c2a)[^1]**x**\n"),
            ("http://a.b/c21.<latex>a&lt;b &amp; c</latex>", "[http://a.b/c21](http://a.b/c21).$a<b & c$\n"),
            // (punctuation after it is none of it; one in a link before is no address in words)
            ("http://a.b/c?d=1&amp;e=2)<a href=\"../工作/周报.xml\"><u>=</u></a>", "[http://a.b/c?d=1&e=2](http://a.b/c?d=1&e=2))[<u>=</u>](../工作/周报.xml)\n"),
            ("<a href=\"https://a.com/?x=1&amp;y=2\">.</a>http://a.b/c?d=1&amp;e=2&amp;<a href=\"https://a.com/\"><b>x</b></a>", "[.](https://a.com/?x=1&y=2)[http://a.b/c?d=1&e=2&](http://a.b/c?d=1&e=2&)[**x**](https://a.com/)\n"),
            // (one written so is a link, no address in words to look at again; nor is a `!` before it a picture's)
            ("http://a.b/c?d=1&amp;e=2<b>1.http://a.b/</b>", "[http://a.b/c?d=1&e=2](http://a.b/c?d=1&e=2)**1.http://a.b/**\n"), ("!http://a.b/c<em><del>|</del></em>", "\\![http://a.b/c](http://a.b/c)*~~|~~*\n"),
            // (with a `)` in it, `%29` in the link)
            ("<em>http://a.b/c)|</em>(", "*[http://a.b/c)|](http://a.b/c%29|)*(\n")] {
            let once = write_file(&crate::docxml::parse(&format!("<title></title><p>{xml}</p>")).unwrap(), "", None);
            assert_eq!(once, md);
            assert_eq!(write_file(&parse_file(&once, "", None), "", None), md);
        }
    }

    /// Found by the format fuzzer: an item whose only child Markdown has nothing for was followed
    /// by an empty line too many.
    #[test]
    fn children_written_as_nothing_add_no_line() {
        let doc = crate::docxml::parse("<title></title><checkbox done=\"true\">a<sheet token=\"shtabc\"/></checkbox><ol><li seq=\"9\"><sheet token=\"shtabc\"/></li></ol><hr/>").unwrap();
        let md = write_file(&doc, "", None);
        assert_eq!(md, "- [x] a\n\n9. \n\n---\n");
        assert_eq!(write_file(&parse_file(&md, "", None), "", None), md);
    }

    /// Found by the format fuzzer: a link right after a `!` was written `![…](…)`, a picture's syntax,
    /// and read back as words.
    #[test]
    fn a_link_after_an_exclamation_mark_stays_a_link() {
        let doc = crate::docxml::parse("<title></title><p>Wow!<a href=\"https://a.com\">x</a> !<a href=\"#标题\"><b>!</b></a> \\!<a href=\"https://b.com\">y</a></p>").unwrap();
        let md = write_file(&doc, "", None);
        assert_eq!(md, "Wow\\![x](https://a.com) \\![**!**](#标题) \\\\\\![y](https://b.com)\n");
        assert_eq!(crate::docxml::serialize(&parse_file(&md, "", None)), crate::docxml::serialize(&doc));
        let mut t = RichText::plain("a!");
        t.push("页", Marks { link: Some("quiet-wiki:页".into()), ..Default::default() });
        let doc = Document { blocks: vec![Block::new(BlockKind::Text, t)], ..Default::default() };
        assert_eq!(write_file(&doc, "", None), "a\\![[页]]\n");
    }

    /// Found by the format fuzzer: a quote or callout inside a quote or callout, written `> > …`,
    /// read back as words starting with `>` (Obsidian nests them so too).
    #[test]
    fn quotes_and_callouts_nest_in_a_file() {
        let doc = crate::docxml::parse("<title></title><blockquote><blockquote><p>a</p></blockquote></blockquote><blockquote><blockquote><p></p></blockquote><p>b</p></blockquote><callout emoji=\"💡\" background-color=\"light-orange\" border-color=\"orange\"><p>x</p><blockquote><p>q</p></blockquote><callout emoji=\"📌\" background-color=\"light-orange\" border-color=\"orange\"><p>y</p></callout></callout>").unwrap();
        let md = write_file(&doc, "", None);
        assert_eq!(md, "> > a\n\n> > &nbsp;\n>\n> b\n\n> 💡 x\n>\n> > q\n>\n> > 📌 y\n");
        assert_eq!(crate::docxml::serialize(&parse_file(&md, "", None)), crate::docxml::serialize(&doc));
        // pasted, a quote's `>` lines are words in it, as before
        assert_eq!(crate::paste::markdown_to_blocks("> > a\n", Default::default())[0].children[0].kind, BlockKind::Text);
    }

    /// Found by the format fuzzer: a grid was written apart from the blocks around it, list items
    /// in it and next to it as separate lists, which read back (the grid gone) as one.
    #[test]
    fn a_grid_is_written_with_the_blocks_around_it() {
        let doc = crate::docxml::parse("<title></title><checkbox done=\"false\">a</checkbox><grid><column width-ratio=\"0.5\"><checkbox done=\"true\">b</checkbox></column><column width-ratio=\"0.5\"><ol><li>c</li></ol></column></grid><ol><li>d</li></ol>").unwrap();
        let md = write_file(&doc, "", None);
        assert_eq!(md, "- [ ] a\n- [x] b\n\n1. c\n2. d\n");
        assert_eq!(write_file(&parse_file(&md, "", None), "", None), md);
    }

    /// Found by the format fuzzer: a table's caption was written as it is, `_=` or `*a*` read back
    /// otherwise (as the paragraph it becomes) and was escaped at the next save.
    #[test]
    fn a_tables_caption_is_escaped_as_words() {
        let doc = |c: &str| crate::docxml::parse(&format!("<title></title><table caption=\"{c}\"><tr><td><p></p></td></tr></table>")).unwrap();
        let md = write_file(&doc("_= *a* # $x_1^2$ [b]"), "", None);
        assert_eq!(md, "\\_= \\*a\\* # $x_1^2$ \\[b\\]\n\n|  |\n| --- |\n");
        assert_eq!(write_file(&parse_file(&md, "", None), "", None), md);
        assert!(write_file(&doc("# x"), "", None).starts_with("\\# x\n"));
    }

    /// Found by the format fuzzer: an underlined address in italics read back as a link and an
    /// underlined `?`, written apart the next time (`*<u>…</u><u>?</u>*`); and one followed by a
    /// no-break space, the space outside the underline.
    #[test]
    fn underlines_stay_open_inside_emphasis() {
        let doc = crate::docxml::parse("<title></title><p><em><u>http://a.b/c?</u></em> <u>http://a.b/c?d=1\u{a0}x</u> <u>a </u>b</p>").unwrap();
        let md = write_file(&doc, "", None);
        assert_eq!(md, "*<u>http://a.b/c?</u>* <u>http://a.b/c?d=1\u{a0}x</u> <u>a</u> b\n");
        assert_eq!(write_file(&parse_file(&md, "", None), "", None), md);
    }

    /// Found by the format fuzzer: a paragraph starting with spaces, then words a block opens
    /// with, read back as that block.
    #[test]
    fn words_like_a_block_after_spaces_stay_words() {
        let doc = crate::docxml::parse("<title></title><p> # x</p><p>    - y</p><p>  &gt; z</p><p> 1. w</p><p> #</p>").unwrap();
        let md = write_file(&doc, "", None);
        assert_eq!(md, " \\# x\n\n    \\- y\n\n  \\> z\n\n 1\\. w\n\n \\#\n");
        assert_eq!(crate::docxml::serialize(&parse_file(&md, "", None)), crate::docxml::serialize(&doc));
        // after a no-break space
        let doc = crate::docxml::parse("<title></title><p>\u{a0}&gt;</p>").unwrap();
        assert_eq!(write_file(&doc, "", None), "\u{a0}\\>\n");
    }

    /// Found by the format fuzzer: inline code of a backtick was written `` ````` ``, which reads
    /// as a code fence; a line opening with three backticks and holding more read as one too.
    #[test]
    fn inline_code_with_backticks_reads_back() {
        let doc = crate::docxml::parse("<title></title><p><code>`</code></p><p><code>``x</code> and <code>a```b</code></p><p><code>x`</code></p>").unwrap();
        let md = write_file(&doc, "", None);
        assert_eq!(md, "`` ` ``\n\n``` ``x ``` and ````a```b````\n\n`` x` ``\n");
        assert_eq!(crate::docxml::serialize(&parse_file(&md, "", None)), crate::docxml::serialize(&doc));
        assert_eq!(parse_file("```rust\nx\n```\n", "", None).blocks[0].kind, BlockKind::Code { lang: "Rust".into(), caption: None, wrap: false, show_code: false, raw: false, lines: true });
    }

    /// Found by the format fuzzer: spaces around a table cell's words were lost on reading.
    #[test]
    fn spaces_around_a_cells_words_stay() {
        let doc = crate::docxml::parse("<title></title><table><tbody><tr><td><p> </p></td><td><h4>\u{a0}</h4></td><td><p> x  y </p></td></tr></tbody></table>").unwrap();
        let md = write_file(&doc, "", None);
        assert_eq!(md, "| &#32; | &#160; | &#32;x  y&#32; |\n| --- | --- | --- |\n");
        assert_eq!(write_file(&parse_file(&md, "", None), "", None), md);
        assert_eq!(export(&doc, &Options::default()).text, "|   | \u{a0} |  x  y  |\n| --- | --- | --- |\n");
    }

    /// Found by the format fuzzer: a paragraph starting with a space under a list read back as
    /// the last item's.
    #[test]
    fn a_paragraph_starting_with_a_space_under_a_list_stays_apart() {
        let doc = crate::docxml::parse("<title></title><ul><li></li></ul><p> x</p><ol><li>a</li></ol><p>  b</p>").unwrap();
        let md = write_file(&doc, "", None);
        assert_eq!(md, "- \n\n&#32;x\n\n1. a\n\n&#32; b\n");
        let back = parse_file(&md, "", None);
        assert_eq!(write_file(&back, "", None), md);
        assert_eq!(back.blocks.iter().map(|b| b.text.text.as_str()).collect::<Vec<_>>(), ["", " x", "a", "  b"]);
    }

    /// Found by the format fuzzer: a link whose words hold a bracket, written escaped, read the
    /// escaped bracket as the end of the words.
    #[test]
    fn a_bracket_in_a_links_words_reads_back() {
        let doc = crate::docxml::parse("<title></title><p><a href=\"https://a.com/?x=1&amp;y=2\">]</a> <a href=\"../a.md\">a [b] c\\</a></p>").unwrap();
        let md = write_file(&doc, "", None);
        assert_eq!(md, "[\\]](https://a.com/?x=1&y=2) [a \\[b\\] c\\\\](../a.md)\n");
        assert_eq!(crate::docxml::serialize(&parse_file(&md, "", None)), crate::docxml::serialize(&doc));
    }

    /// Found by the format fuzzer: a code block in a list item lost its blank lines, and with two in
    /// a row the item ended there, the rest of the code read as paragraphs and a fence.
    #[test]
    fn a_code_block_in_an_item_keeps_its_blank_lines() {
        let doc = crate::docxml::parse("<title></title><ul><li>a<pre lang=\"bash\"><code>x\n\n\ny\n\nz</code></pre><p>b</p></li></ul><p>c</p>").unwrap();
        let md = write_file(&doc, "", None);
        assert_eq!(md, "- a\n    ```bash\n    x\n\n\n    y\n\n    z\n    ```\n\n    b\n\nc\n");
        let back = parse_file(&md, "", None);
        assert_eq!(crate::docxml::serialize(&back), crate::docxml::serialize(&doc));
    }

    /// Found by the format fuzzer: a block Markdown has nothing for (a countdown) between two list
    /// items split them into two lists, which read back (without it) as one.
    #[test]
    fn a_block_written_as_nothing_leaves_its_list_alone() {
        let doc = crate::docxml::parse("<title></title><checkbox done=\"true\">a</checkbox><countdown duration=\"60\" start-time=\"0\" notify=\"true\" color=\"#FF8800\" timing=\"duration\"/><ul><li>b</li></ul><ol><li>c</li></ol><sub-page-list/><ol><li>d</li></ol>").unwrap();
        let md = write_file(&doc, "", None);
        assert_eq!(md, "- [x] a\n- b\n\n1. c\n2. d\n");
        assert_eq!(write_file(&parse_file(&md, "", None), "", None), md);
    }

    /// Found by the format fuzzer: bold text then bold underlined text was written `**d****<u>中</u>**`,
    /// which reads (here and in CommonMark) as one bold run with asterisks in it; and an escaped
    /// `\*` closed emphasis.
    #[test]
    fn emphasis_next_to_the_same_emphasis_reads_back() {
        let doc = crate::docxml::parse("<title></title><p><b>d</b><b><u>中</u></b> <em>a</em><em><del>b</del></em> <del>x</del><del><u>y</u></del> <b>p</b><em>q</em></p>\
            <p><em><u>*</u></em> <b>*</b>|<b>\\</b><b><em>*</em></b></p>").unwrap();
        let md = write_file(&doc, "", None);
        assert_eq!(md, "**d<u>中</u>** *a~~b~~* ~~x<u>y</u>~~ **p***q*\n\n*<u>\\*</u>* **\\***|**\\\\*****\\****\n");
        assert_eq!(crate::docxml::serialize(&parse_file(&md, "", None)), crate::docxml::serialize(&doc));
        // Bold italic next to bold italic, an underline next to one: an address there (a link once
        // read back) is written as it was before.
        let doc = crate::docxml::parse("<title></title><p><u>http://a.b/c?</u> <b><em>http://a.b/c?d=1*</em></b> <b><em>a</em></b><b><em><u>b</u></em></b></p>").unwrap();
        let md = write_file(&doc, "", None);
        assert_eq!(md, "<u>http://a.b/c?</u> ***http://a.b/c?d=1\\**** ***a<u>b</u>***\n");
        assert_eq!(write_file(&parse_file(&md, "", None), "", None), md);
    }

    /// Found by the format fuzzer: a bookmark without a title was written `[url](url)`, read back
    /// as a link in a paragraph, then written as the bare address.
    #[test]
    fn a_bookmark_is_written_as_its_link_would_be() {
        let doc = crate::docxml::parse("<title></title><bookmark href=\"https://e.com/?a&amp;b\"/><bookmark href=\"https://e.com/x y\" title=\"书 [签]\"/>").unwrap();
        let md = write_file(&doc, "", None);
        assert_eq!(md, "https://e.com/?a&b\n\n[https://e.com/x y](https://e.com/x%20y)\n");
        assert_eq!(write_file(&parse_file(&md, "", None), "", None), md);
    }

    /// Found by the format fuzzer: an address followed by an escaped character took the
    /// backslash into the link; a bold address (a link once read back) was written as a link
    /// the next time.
    #[test]
    fn addresses_in_text_read_back_alike() {
        let doc = crate::docxml::parse("<title></title><p>http://a.b/c?d=1&amp;e=2~ x</p><p><b>http://a.b/</b> and <a href=\"https://a.b/c\"><em>https://a.b/c</em></a></p>").unwrap();
        let md = write_file(&doc, "", None);
        assert_eq!(md, "http://a.b/c?d=1&e=2\\~ x\n\n**http://a.b/** and *https://a.b/c*\n");
        let back = parse_file(&md, "", None);
        assert_eq!(back.blocks[0].text.runs.iter().map(|r| r.marks.link.as_deref()).collect::<Vec<_>>(), [Some("http://a.b/c?d=1&e=2"), None]);
        assert_eq!(back.blocks[0].text.text, "http://a.b/c?d=1&e=2~ x");
        assert_eq!(back.blocks[1].text.runs[0].marks.link.as_deref(), Some("http://a.b/"));
        assert_eq!(write_file(&back, "", None), md);
    }

    /// Found by the format fuzzer: spaces and tabs a heading, an item or (tabs) a paragraph
    /// starts with were dropped on reading, or a tab read as a space; tabs inside a paragraph
    /// read as one space.
    #[test]
    fn leading_spaces_and_tabs_stay() {
        let doc = crate::docxml::parse("<title></title><p>\t&amp;</p><p>a\t\tb</p><p>   lead</p><h2> 中</h2><h3>\u{a0}-</h3><ul><li>  </li><li>\t a</li></ul><checkbox done=\"false\">  x</checkbox><blockquote><p>\tq</p></blockquote>").unwrap();
        let md = write_file(&doc, "", None);
        assert_eq!(md, "&#9;&\n\na\t\tb\n\n   lead\n\n## &#32;中\n\n### &#160;-\n\n- &#32;&#32;\n- &#9;&#32;a\n- [ ] &#32;&#32;x\n\n> &#9;q\n");
        let back = parse_file(&md, "", None);
        assert_eq!(crate::docxml::serialize(&back), crate::docxml::serialize(&doc));
        assert_eq!(write_file_with(&back, "", &Options { original: Some(&md), ..Default::default() }).text, md);
    }

    /// Found by the format fuzzer: an empty item last in a file is written `1.`, `-` or `- [x]`
    /// (nothing after the marker at the end of the file), which read back as words.
    #[test]
    fn an_empty_item_last_stays_an_item() {
        for x in ["<ol><li></li></ol>", "<ul><li></li></ul>", "<checkbox done=\"true\"></checkbox>", "<checkbox done=\"false\"></checkbox>", "<p>a</p><ul><li>b</li><li></li></ul>"] {
            let doc = crate::docxml::parse(&format!("<title></title>{x}")).unwrap();
            let md = write_file(&doc, "", None);
            assert_eq!(crate::docxml::serialize(&parse_file(&md, "", None)), crate::docxml::serialize(&doc), "{md}");
        }
        let kinds = |md: &str| parse_file(md, "", None).blocks.iter().map(|b| b.kind.clone()).collect::<Vec<_>>();
        assert_eq!(kinds("-\n\n*\n\n2)\n"), [BlockKind::Bullet, BlockKind::Bullet, BlockKind::Ordered { seq: Some(2) }]);
        // a marker alone right under a paragraph's line doesn't interrupt it, nor is `[x]` alone a task
        assert_eq!(kinds("a\n-\n\n[x]\n"), [BlockKind::Text, BlockKind::Text, BlockKind::Text]);
    }

    /// Found by the format fuzzer: an empty heading, written `### `, read back as a paragraph
    /// of `###`, and was saved as words from then on.
    #[test]
    fn an_empty_heading_stays_a_heading() {
        let doc = crate::docxml::parse("<title></title><h3></h3><p>###</p><p>#</p><h1>x</h1>").unwrap();
        let md = write_file(&doc, "", None);
        assert_eq!(md, "### \n\n\\###\n\n\\#\n\n# x\n");
        let back = parse_file(&md, "", None);
        assert_eq!(crate::docxml::serialize(&back), crate::docxml::serialize(&doc));
        assert!(matches!(parse_file("#\n\n###### \n", "", None).blocks.iter().map(|b| b.kind.clone()).collect::<Vec<_>>()[..],
            [BlockKind::Heading { level: 1, .. }, BlockKind::Heading { level: 6, .. }]));
        assert_eq!(parse_file("＃\n", "", None).blocks[0].kind, BlockKind::Text);
    }

    /// Found by the format fuzzer: 下载为 Markdown of a page opening with two dividers (no title)
    /// gave `---` … `---`, which reads back as front matter, everything between gone; a file
    /// already wrote the first `***`.
    #[test]
    fn a_divider_first_is_not_front_matter() {
        let doc = crate::docxml::parse("<title></title><hr/><p>a</p><hr/><p>b</p>").unwrap();
        let file = write_file(&doc, "", None);
        for text in [export(&doc, &Options::default()).text, clipboard(None, &doc.blocks, Path::new("/"), None), file.clone()] {
            assert!(text.starts_with("***\n"), "{text}");
            assert_eq!(write_file(&parse_file(&text, "", None), "", None), file);
        }
        // with front matter of its own, a divider is `---` as ever
        assert!(write_file(&doc, "---\nx: 1\n---\n", None).starts_with("---\nx: 1\n---\n---\n"));
    }

    #[test]
    fn front_matter_frames_its_properties() {
        for f in ["---\na: 1\n---\n\n", "---\na: 1\n---\n", "---\r\na: 1\r\n---\r\n", "---\n---\n", "---\na: 1\n# c\n---"] {
            assert_eq!(framed_front(front_yaml(f), f), f);
        }
        assert_eq!(front_yaml("---\na: 1\nb: 2\n---\n\n"), "a: 1\nb: 2\n");
        assert_eq!(framed_front("a: 2\n", "---\na: 1\n---\n\n"), "---\na: 2\n---\n\n");
        assert_eq!(framed_front("a: 2\r\n", "---\r\na: 1\r\n---\r\n"), "---\r\na: 2\r\n---\r\n");
        assert_eq!(framed_front("a: 2\n", ""), "---\na: 2\n---\n");
        assert_eq!(framed_front("", "---\na: 1\n---\n\n"), "");
        // what a page parsed from a file says is the file's, untouched
        let src = "---\ntags: [a]\n---\n\nbody\n";
        let doc = parse_file(src, "t", None);
        assert_eq!(doc.props.as_deref(), Some("tags: [a]\n"));
        assert_eq!(write_file(&doc, &framed_front(doc.props.as_deref().unwrap(), front_matter(src).0), None), src);
    }

    #[test]
    fn front_matter_needs_a_closing_line() {
        assert_eq!(front_matter("---\na: 1\n---\n\nbody"), ("---\na: 1\n---\n\n", "body"));
        assert_eq!(front_matter("---\nno end"), ("", "---\nno end"));
        assert_eq!(front_matter("body"), ("", "body"));
    }

    #[test]
    fn exports_tables() {
        let cell = |s: &str| TableCell { blocks: vec![Block::text(s)], ..TableCell::empty() };
        let t = Table { col_widths: vec![], header_rows: 1, header_col: false, caption: None, rows: vec![vec![cell("a"), cell("b|c")], vec![cell("1")]], nowrap: vec![] };
        assert_eq!(table(&t, false, &mut |_| None), "| a | b\\|c |\n| --- | --- |\n| 1 |  |");
        // 表注写在表格上一行,与表格隔一个空行;公式仍是 $…$ 源码。
        let mut captioned = t.clone();
        captioned.caption = Some("材料 $x^2$".into());
        assert_eq!(table(&captioned, false, &mut |_| None), "材料 $x^2$\n\n| a | b\\|c |\n| --- | --- |\n| 1 |  |");
        // Column alignment reads back from the delimiter row.
        let src = "| a | b | c |\n| :--- | :---: | ---: |\n| 1 | 2 | 3 |";
        let doc = parse_file(src, "t", None);
        assert_eq!(write_file(&doc, "", None).trim_end(), "| a | b | c |\n| --- | :---: | ---: |\n| 1 | 2 | 3 |");
    }

    /// 两端对齐的表格列在 Markdown 里没有写法：列回退为 `---`，
    /// 转换为 Markdown 时记一条 Loss::Align。
    #[test]
    fn justified_table_cells_lose_their_alignment() {
        let cell = |s: &str, align: Align| {
            let mut b = Block::new(BlockKind::Text, RichText::plain(s));
            b.align = align;
            TableCell { blocks: vec![b], ..TableCell::empty() }
        };
        let t = Table { col_widths: vec![], header_rows: 1, header_col: false, caption: None, rows: vec![vec![cell("h", Align::Left)], vec![cell("1", Align::Justify)]], nowrap: vec![] };
        let doc = Document { title: RichText::plain("t"), blocks: vec![Block::new(BlockKind::Table(t), RichText::default())], ..Default::default() };
        assert_eq!(write_file(&doc, "", None).trim_end(), "| h |\n| --- |\n| 1 |");
        assert!(losses(&doc).contains(&Loss::Align), "{:?}", losses(&doc));
    }

    /// `![[a.png]]`, as Obsidian and its exports write it: beside the page,
    /// in the vault's attachment folder, or by a name only one file has.
    #[test]
    fn wiki_embeds_become_pictures_when_the_file_is_there() {
        let root = crate::vfs::TestDir::new("fdl-embed");
        let notes = root.join("notes");
        for d in ["notes", ".obsidian", "files", "deep/er"] { crate::vfs::create_dir_all(root.join(d)).unwrap(); }
        crate::vfs::write(root.join(".obsidian/app.json"), r#"{"attachmentFolderPath":"files"}"#).unwrap();
        for f in ["notes/p 1.png", "files/att.png", "deep/er/far.png", "drawing.svg", "notes/twice.png", "files/twice.png"] { crate::vfs::write(root.join(f), b"png").unwrap(); }
        let src = "4、\n\n![[p 1.png]]\n\n![[p 1.png|300x200]]\n\n![[att.png]]\n\n![[far.png]]\n\n![[missing.png]]\n\n![[page#heading]]\n\n![[drawing.svg]]\n\n![[deep/er/far.png]]\n";
        let mut doc = parse_file(src, "page", Some(&notes));
        wiki_images(&mut doc.blocks, &notes, None);
        let pics: Vec<(PathBuf, Option<f32>)> = doc.blocks.iter().filter_map(|b| match &b.kind {
            BlockKind::Image { src, width, .. } => Some((PathBuf::from(src), *width)),
            _ => None,
        }).collect();
        let p1 = notes.join("p 1.png");
        assert_eq!(pics, vec![(p1.clone(), None), (p1, Some(300.)), (root.join("files/att.png"), None), (root.join("deep/er/far.png"), None), (root.join("deep/er/far.png"), None)]);
        let texts: Vec<&str> = doc.blocks.iter().map(|b| b.text.text.as_str()).filter(|t| !t.is_empty()).collect();
        assert_eq!(texts, vec!["4、", "![[missing.png]]", "![[page#heading]]", "![[drawing.svg]]"]);
        // Imported as a DocxXML page (not edited as Markdown) too.
        let mut blocks = crate::paste::markdown_to_blocks("![[att.png]]\n", crate::paste::Off { file: true, ..Default::default() });
        wiki_images(&mut blocks, &notes, None);
        assert!(matches!(&blocks[0].kind, BlockKind::Image { src, .. } if Path::new(src) == root.join("files/att.png")), "{blocks:?}");
        let _ = crate::vfs::remove_dir_all(&root);
    }

    /// A name several files have is the one with the shortest path, as in
    /// Obsidian; two equally short stay the text they were.
    #[test]
    fn wiki_embeds_take_the_shortest_path_of_a_shared_name() {
        let root = crate::vfs::TestDir::new("fdl-shortest");
        let notes = root.join("notes");
        for d in ["notes", ".obsidian", "a/b/c", "d", "e"] { crate::vfs::create_dir_all(root.join(d)).unwrap(); }
        for f in ["a/b/c/pic.png", "d/pic.png", "d/tie.png", "e/tie.png"] { crate::vfs::write(root.join(f), b"png").unwrap(); }
        let mut doc = parse_file("![[pic.png]]\n\n![[tie.png]]\n", "page", Some(&notes));
        wiki_images(&mut doc.blocks, &notes, None);
        assert!(matches!(&doc.blocks[0].kind, BlockKind::Image { src, .. } if Path::new(src) == root.join("d/pic.png")), "{:?}", doc.blocks[0]);
        assert_eq!(doc.blocks[1].text.text, "![[tie.png]]");
        let _ = crate::vfs::remove_dir_all(&root);
    }

    /// Read with `wiki` (as a library document is), the embeds are pictures;
    /// written back with the file as `original`, they keep `![[…]]`, also when
    /// a block beside them changed. Another picture in one's place is `![](…)`.
    /// 嵌入 (#831): a paragraph that is just `![[page]]` is the page shown in place, written back
    /// as it was; a picture, words around it or a heading's part are not; a page's 嵌入 exported
    /// to Markdown is `![[title]]`.
    #[test]
    fn wiki_page_embeds_read_and_write_back() {
        let src = "intro\n\n![[周报]]\n\n![[a.png]]\n\nsee ![[x]] here\n\n![[Note#Part]]\n\n![[图.excalidraw]]\n";
        let mut d = parse_file(src, "t", None);
        wiki_page_embeds(&mut d.blocks);
        let kinds: Vec<bool> = d.blocks.iter().map(|b| matches!(b.kind, BlockKind::Embed { view: FileView::Preview, .. })).collect();
        assert_eq!(kinds, [false, true, false, false, false, true]);
        assert_eq!(d.blocks[1].embed_target(), Some(EmbedTarget::Wiki("周报")));
        assert_eq!(write_file(&d, "", None), src);
        let link = InlineDocLink { id: "w".into(), title: "周报 [1]".into() };
        let e = Document { blocks: vec![crate::docxml::embed_block(link, FileView::Card)], ..parse_file("", "t", None) };
        assert_eq!(write_file(&e, "", None).trim(), "![[周报  1]]");
    }

    #[test]
    fn wiki_embeds_round_trip_in_place() {
        let root = crate::vfs::TestDir::new("fdl-embed-rt");
        let notes = root.join("notes");
        for d in ["notes", ".obsidian", "files"] { crate::vfs::create_dir_all(root.join(d)).unwrap(); }
        crate::vfs::write(root.join(".obsidian/app.json"), r#"{"attachmentFolderPath":"files"}"#).unwrap();
        crate::vfs::write(root.join("files/a.png"), b"png").unwrap();
        let src = "intro\n\n![[a.png|300]]\n\n![[a.png]]\n\n![[Note]]\n\nend\n";
        let opts = |o| Options { wiki: Some((notes.as_path(), None)), original: Some(o), dir: Some(&notes), ..Default::default() };
        // As `Store::parse_doc` reads a library file.
        let read = |text: &str| { let mut d = parse_file(text, "t", None); resolve_present(&mut d.blocks, &notes); wiki_images(&mut d.blocks, &notes, None); d };
        let mut doc = read(src);
        assert_eq!(doc.blocks.iter().filter(|b| matches!(b.kind, BlockKind::Image { .. })).count(), 2);
        assert_eq!(write_file_with(&doc, "", &opts(src)).text, src);
        doc.blocks[0] = Block::text("first");
        let out = write_file_with(&doc, "", &opts(src)).text;
        assert_eq!(out, src.replace("intro", "first"));
        // Read again, it is the same document; and stable from then on.
        assert_eq!(write_file_with(&read(&out), "", &opts(&out)).text, out);
        // Another picture in its place is written the way Markdown writes one,
        // relative to the file's folder (`../`, `/`), never as an absolute path.
        crate::vfs::write(root.join("files/b.png"), b"png").unwrap();
        if let BlockKind::Image { src, .. } = &mut doc.blocks[2].kind { *src = root.join("files").join("b.png").to_string_lossy().into_owned(); }
        let out = write_file_with(&doc, "", &opts(src)).text;
        assert_eq!(out, src.replace("intro", "first").replace("![[a.png]]", "![](../files/b.png)"));
        assert_relative(&out);
        // Read again (relative to the file's folder), it is the same picture.
        let again = read(&out);
        assert!(matches!(&again.blocks[2].kind, BlockKind::Image { src, .. } if Path::new(src) == root.join("files").join("b.png")), "{:?}", again.blocks[2]);
        // A width Markdown can't hold is an `<img>` line, which reads back with it.
        if let BlockKind::Image { width, .. } = &mut doc.blocks[1].kind { *width = Some(120.); }
        let out = write_file_with(&doc, "", &opts(src)).text;
        assert!(out.contains("<img src=\"../files/a.png\" width=\"120\">"), "{out}");
        assert_relative(&out);
        let a = root.join("files").join("a.png");
        assert!(read(&out).blocks.iter().any(|b| matches!(&b.kind, BlockKind::Image { src, width: Some(w), .. } if Path::new(src) == a && *w == 120.)));
        // Set to one side, it stays there (#763): `<img align>`, read back to the same side; centred again, `![](…)`.
        doc.blocks[1].align = Align::Right;
        let out = write_file_with(&doc, "", &opts(src)).text;
        assert!(out.contains("<img src=\"../files/a.png\" width=\"120\" align=\"right\">"), "{out}");
        assert!(read(&out).blocks.iter().any(|b| b.align == Align::Right && matches!(&b.kind, BlockKind::Image { width: Some(w), .. } if *w == 120.)));
        if let BlockKind::Image { width, .. } = &mut doc.blocks[1].kind { *width = None; }
        doc.blocks[1].align = Align::Left;
        let out = write_file_with(&doc, "", &opts(src)).text;
        assert!(out.contains("<img src=\"../files/a.png\" align=\"left\">"), "{out}");
        let again = read(&out);
        assert!(again.blocks.iter().any(|b| b.align == Align::Left && matches!(&b.kind, BlockKind::Image { src, width: None, .. } if Path::new(src) == a)), "{:?}", again.blocks);
        assert!(!crate::markdown::losses(&doc).contains(&Loss::Align));
        doc.blocks[1].align = Align::Center;
        assert!(!write_file_with(&doc, "", &opts(src)).text.contains("<img"));
        // Written fresh (an import into the library): the width as `<img>`, the rest as `![](…)`, both relative.
        let out = write_file_with(&read(src), "", &Options { dir: Some(&notes), ..Default::default() }).text;
        assert!(out.contains("<img src=\"../files/a.png\" width=\"300\">") && out.contains("![](../files/a.png)"), "{out}");
        assert_relative(&out);
        let _ = crate::vfs::remove_dir_all(&root);
    }

    /// No picture in `out` is an absolute path: no drive (`C:`), no leading `/` or `\\`.
    fn assert_relative(out: &str) {
        let srcs = out.lines().filter_map(|l| l.split_once("](").map(|(_, r)| r.trim_end_matches(')')).or_else(|| l.split_once("src=\"").map(|(_, r)| r.split('"').next().unwrap())));
        for s in srcs {
            let drive = s.as_bytes().get(1) == Some(&b':') && s.as_bytes()[0].is_ascii_alphabetic();
            assert!(!drive && !s.starts_with('/') && !s.starts_with('\\') && !s.contains('\\'), "{s} in {out}");
        }
    }

    /// Written in place, a picture is relative to the Markdown file's folder:
    /// one below it as `pics/a.png`, one beside a parent as `../files/b.png`,
    /// on any platform with `/`. A local file (`base`) the same way.
    #[test]
    fn in_place_pictures_are_relative_to_the_file() {
        let root = crate::vfs::TestDir::new("fdl-relative");
        let notes = root.join("notes");
        for d in ["notes/pics", "files", "far/away"] { crate::vfs::create_dir_all(root.join(d)).unwrap(); }
        for f in ["notes/pics/a.png", "files/b.png", "far/away/c.png"] { crate::vfs::write(root.join(f), b"png").unwrap(); }
        let pic = |p: PathBuf, w: Option<f32>| { let mut b = Block::new(BlockKind::Image { src_kind: "src".into(), src: p.to_string_lossy().into_owned(), width: w, height: None, caption: None, crop: None, share: None }, RichText::default()); b.align = Align::Center; b };
        let doc = Document { blocks: vec![pic(notes.join("pics").join("a.png"), None), pic(root.join("files").join("b.png"), Some(50.)), pic(root.join("far").join("away").join("c.png"), None)], ..Default::default() };
        let want = "![](pics/a.png)\n\n<img src=\"../files/b.png\" width=\"50\">\n\n![](../far/away/c.png)\n";
        assert_eq!(write_file_with(&doc, "", &Options { dir: Some(&notes), ..Default::default() }).text, want);
        assert_eq!(write_file(&doc, "", Some(&notes)), want);
        assert_relative(want);
        // Read back from the file's folder, each is the picture it was.
        let mut back = parse_file(want, "t", None);
        resolve_present(&mut back.blocks, &notes);
        let srcs: Vec<_> = back.blocks.iter().filter_map(|b| match &b.kind { BlockKind::Image { src, .. } => Some(PathBuf::from(src)), _ => None }).collect();
        assert_eq!(srcs, [notes.join("pics/a.png"), root.join("files/b.png"), root.join("far/away/c.png")]);
        // A local file's `../` source, read with `resolve_images`, is written back as it was.
        let local = parse_file("![](../files/b.png)\n", "t", Some(&notes));
        assert_eq!(write_file(&local, "", Some(&notes)), "![](../files/b.png)\n");
        assert!(srcs.iter().all(|p| p.fs_is_file()));
        let _ = crate::vfs::remove_dir_all(&root);
    }

    /// #469: a note written on Windows names its pictures with `\\` (alone or with `/`): read on
    /// any system, from the file's folder (a library note) or `base` (an import), each is the file.
    #[test]
    fn windows_separators_in_a_picture_reach_the_file() {
        let root = crate::vfs::TestDir::new("fdl-backslash");
        crate::vfs::create_dir_all(root.join("pics/sub")).unwrap();
        for f in ["pics/a.png", "pics/sub/b c.png"] { crate::vfs::write(root.join(f), b"png").unwrap(); }
        let text = "![](pics\\a.png)\n\n![](pics\\sub/b%20c.png)\n\n![](.\\pics\\a.png)\n";
        let want = [root.join("pics/a.png"), root.join("pics/sub/b c.png"), root.join("pics/a.png")];
        let srcs = |d: &Document| d.blocks.iter().filter_map(|b| match &b.kind { BlockKind::Image { src, .. } => Some(PathBuf::from(src)), _ => None }).collect::<Vec<_>>();
        let mut here = parse_file(text, "t", None);
        resolve_present(&mut here.blocks, &root);
        assert_eq!(srcs(&here), want);
        assert_eq!(srcs(&parse_file(text, "t", Some(&root))), want);
        let _ = crate::vfs::remove_dir_all(&root);
    }

    /// A vault may keep its pictures in a hidden folder (`.attachments`) and
    /// configure nothing, so the walk has to go on into it — #227. A name the
    /// folders a person sees already have keeps resolving to theirs, and the
    /// library's own folders are still not the vault's.
    #[test]
    fn wiki_embeds_reach_pictures_in_a_hidden_attachment_folder() {
        let root = crate::vfs::TestDir::new("fdl-hidden");
        let notes = root.join("notes");
        for d in ["notes", ".obsidian", ".attachments/sub", "normal", ".cache", ".backups", ".quiet", ".git"] {
            crate::vfs::create_dir_all(root.join(d)).unwrap();
        }
        for f in [".attachments/hidden.png", ".attachments/sub/deep.png", "normal/visible.png", ".cache/visible.png",
            ".cache/twice.png", ".backups/twice.png", ".quiet/quiet.png", ".git/ignored.png", ".obsidian/app.png"] {
            crate::vfs::write(root.join(f), b"png").unwrap();
        }
        let src = "![[hidden.png]]\n\n![[deep.png]]\n\n![[visible.png]]\n\n![[twice.png]]\n\n![[quiet.png]]\n\n![[ignored.png]]\n\n![[app.png]]\n";
        let mut doc = parse_file(src, "page", Some(&notes));
        wiki_images(&mut doc.blocks, &notes, None);
        let pics: Vec<PathBuf> = doc.blocks.iter().filter_map(|b| match &b.kind {
            BlockKind::Image { src, .. } => Some(PathBuf::from(src)),
            _ => None,
        }).collect();
        // `visible.png` is the visible one, though `.cache` has another; `twice.png`
        // is only in hidden folders, in two of them, so it is as unresolved as a
        // name nobody has.
        assert_eq!(pics, vec![root.join(".attachments/hidden.png"), root.join(".attachments/sub/deep.png"), root.join("normal/visible.png")]);
        let texts: Vec<&str> = doc.blocks.iter().map(|b| b.text.text.as_str()).filter(|t| !t.is_empty()).collect();
        assert_eq!(texts, vec!["![[twice.png]]", "![[quiet.png]]", "![[ignored.png]]", "![[app.png]]"]);
        let _ = crate::vfs::remove_dir_all(&root);
    }

    /// Obsidian's `[[page]]`, `[[page|alias]]` and `[[page#heading]]` read as
    /// links showing the alias (or the page), and are written back as they
    /// were — in paragraphs, lists, quotes and table cells.
    /// Links to a file or folder on this computer and to other apps (#581, #603) are read as links
    /// and written back as they were; the schemes that run script stay words.
    #[test]
    fn local_and_app_links_round_trip() {
        let src = "[报告](file:///Users/a/%E6%8A%A5%E5%91%8A%20v2.pdf) [夹](/Users/a/项目) [盘](file:///C:/a/b.docx) [聊](whatsapp://send?phone=1) [库](obsidian://open?vault=a&file=b) [电话](tel:+861380000)\n";
        let doc = parse_file(src, "page", None);
        let links: Vec<String> = doc.blocks[0].text.spans().filter_map(|(_, m)| m.link.clone()).collect();
        assert_eq!(links, ["file:///Users/a/%E6%8A%A5%E5%91%8A%20v2.pdf", "/Users/a/项目", "file:///C:/a/b.docx", "whatsapp://send?phone=1", "obsidian://open?vault=a&file=b", "tel:+861380000"]);
        assert_eq!(write_file(&doc, "", None), src);
        let doc = parse_file("[x](javascript:alert(1)) [y](ms-msdt:/id)\n", "page", None);
        assert!(doc.blocks[0].text.spans().all(|(_, m)| m.link.is_none()));
        let xml = crate::docxml::serialize(&parse_file(src, "x", None));
        assert!(xml.contains("whatsapp://send?phone=1") && xml.contains("file:///C:/a/b.docx"), "{xml}");
    }

    #[test]
    fn wiki_links_read_as_links_and_write_back() {
        let src = "See [[Page]], [[Other Note|the alias]] and [[Deep/Path/Note#Some Heading]].\n\n- [[a#^block]] and `[[code]]`\n\n> [[Quoted]]\n\n| a | b |\n| --- | --- |\n| [[Page\\|alias]] | [[Plain]] |\n\n![[embed]] text\n";
        let doc = parse_file(src, "page", None);
        let links: Vec<(String, String)> = doc.blocks.iter().flat_map(|b| {
            let mut texts = vec![&b.text];
            texts.extend(b.children.iter().map(|c| &c.text));
            if let BlockKind::Table(t) = &b.kind { texts.extend(t.rows.iter().flatten().flat_map(|c| c.blocks.iter().map(|b| &b.text))); }
            texts.into_iter().flat_map(|t| t.spans().filter_map(|(r, m)| Some((t.text[r].to_string(), m.link.clone()?))).collect::<Vec<_>>()).collect::<Vec<_>>()
        }).collect();
        assert_eq!(links, [("Page", "Page"), ("the alias", "Other Note|the alias"), ("Deep/Path/Note#Some Heading", "Deep/Path/Note#Some Heading"), ("a#^block", "a#^block"), ("Quoted", "Quoted"), ("alias", "Page|alias"), ("Plain", "Plain")]
            .map(|(t, l)| (t.to_string(), format!("quiet-wiki:{l}"))));
        assert_eq!(write_file(&doc, "", None), src);
        // Re-labelled in the editor: the target stays, the new text is the alias.
        let mut doc = parse_file("[[Page]] and [[Note|old]]\n", "page", None);
        let t = &mut doc.blocks[0].text;
        let text = t.text.replacen("old", "new label", 1);
        let marks: Vec<_> = t.spans().map(|(r, m)| (r, m.clone())).collect();
        let mut fresh = RichText::plain("");
        for (r, m) in marks { let s = &t.text[r]; fresh.push(if s == "old" { "new label" } else { s }, m); }
        assert_eq!(fresh.text, text);
        doc.blocks[0].text = fresh;
        assert_eq!(write_file(&doc, "", None), "[[Page]] and [[Note|new label]]\n");
        // A DocxXML page keeps the link too.
        let xml = crate::docxml::serialize(&parse_file("[[Page#H|alias]]\n", "x", None));
        let back = crate::docxml::parse(&xml).unwrap();
        assert_eq!(to_markdown(&back), "# x\n\n[[Page#H|alias]]\n");
    }

    /// Headings get GitHub's anchors (repeats numbered); `[x](#anchor)` finds
    /// them by anchor or by the text as typed, and round-trips through Markdown.
    #[test]
    fn heading_anchors_and_links() {
        assert_eq!(heading_slug("Hello, World!"), "hello-world");
        assert_eq!(heading_slug(" 第 3 节：安装 "), "第-3-节安装");
        assert_eq!(heading_slug("a_b-C"), "a_b-c");
        let src = "# 概述\n\n## Getting Started\n\n## 概述\n\n见[安装](#getting-started)和[第二个](#%E6%A6%82%E8%BF%B0-1)\n";
        let doc = parse_file(src, "t", None);
        let anchors: Vec<String> = heading_anchors(&doc).into_iter().map(|h| h.2).collect();
        assert_eq!(anchors, ["概述", "getting-started", "概述-1"]);
        let ids: Vec<BlockId> = heading_anchors(&doc).into_iter().map(|h| h.0).collect();
        assert_eq!(find_heading(&doc, "#getting-started"), Some(ids[1]));
        assert_eq!(find_heading(&doc, "#Getting Started"), Some(ids[1]));
        assert_eq!(find_heading(&doc, "#%E6%A6%82%E8%BF%B0-1"), Some(ids[2]));
        assert_eq!(find_heading(&doc, "概述"), Some(ids[0]));
        assert_eq!(find_heading(&doc, "#nope"), None);
        assert_eq!(find_heading(&doc, "#"), None);
        let link = doc.blocks.iter().flat_map(|b| b.text.spans()).find_map(|(_, m)| m.link.clone());
        assert_eq!(link.as_deref(), Some("#getting-started"));
        let out = write_file(&doc, "", None);
        assert!(out.contains("[安装](#getting-started)") && out.contains("[第二个](#%E6%A6%82%E8%BF%B0-1)"), "{out}");
        assert_eq!(write_file(&parse_file(&out, "t", None), "", None), out);
    }

    #[test]
    fn wiki_parts_split_page_heading_and_alias() {
        assert_eq!(wiki_parts("Page"), ("Page", ""));
        assert_eq!(wiki_parts("Page|alias"), ("Page", ""));
        assert_eq!(wiki_parts("Page#Heading|alias"), ("Page", "Heading"));
        assert_eq!(wiki_parts("Page#Outer#Inner"), ("Page", "Inner"));
        assert_eq!(wiki_parts("Page#^block1"), ("Page", ""));
        assert_eq!(wiki_parts("#Here"), ("", "Here"));
        assert_eq!(wiki_parts("a/b/Page "), ("a/b/Page", ""));
    }

    /// Obsidian's lookup: letter case aside, the path may be left out, a
    /// name in the page's own folder wins, then the shortest path; a partial
    /// path picks among same names; a missing page is nothing.
    #[test]
    fn wiki_links_resolve_like_obsidian() {
        let v = crate::vfs::TestDir::new("fdl-wiki");
        for f in ["Top.md", "notes/Page.md", "notes/deep/Page.md", "other/Same.md", "notes/Same.md", "x/y/Same.md", "a/b/Only Here.md",
            "Note v1.2.md", "files/report.pdf", "Ratio：Odds.md", ".trash/Gone.md", "notes/Here.md", ".attachments/hidden.pdf"] {
            let p = v.join(f);
            crate::vfs::create_dir_all(p.parent().unwrap()).unwrap();
            crate::vfs::write(&p, b"x").unwrap();
        }
        let from = v.join("notes/Here.md");
        let r = |name: &str| resolve_wiki(name, &from, &v).map(|p| p.strip_prefix(&v).unwrap().to_string_lossy().replace('\\', "/"));
        assert_eq!(r("Top").as_deref(), Some("Top.md"));
        assert_eq!(r("top").as_deref(), Some("Top.md"));
        assert_eq!(r("Page").as_deref(), Some("notes/Page.md"));
        assert_eq!(r("deep/Page").as_deref(), Some("notes/deep/Page.md"));
        assert_eq!(r("Same").as_deref(), Some("notes/Same.md"));
        assert_eq!(r("y/same").as_deref(), Some("x/y/Same.md"));
        assert_eq!(r("only here").as_deref(), Some("a/b/Only Here.md"));
        assert_eq!(r("/a/b/Only Here").as_deref(), Some("a/b/Only Here.md"));
        assert_eq!(r("Note v1.2").as_deref(), Some("Note v1.2.md"));
        assert_eq!(r("report.pdf").as_deref(), Some("files/report.pdf"));
        assert_eq!(r("Ratio:Odds").as_deref(), Some("Ratio：Odds.md"));
        assert_eq!(r("").as_deref(), Some("notes/Here.md"));
        assert_eq!(r("Missing"), None);
        assert_eq!(r("Gone"), None);
        assert_eq!(r("z/Same"), None);
        assert_eq!(r("../Top").as_deref(), Some("Top.md"));
        assert_eq!(r("./deep/page").as_deref(), Some("notes/deep/Page.md"));
        assert_eq!(r("../Page"), None);
        assert_eq!(r("hidden.pdf").as_deref(), Some(".attachments/hidden.pdf"));
        // From elsewhere the shortest path wins.
        let from = v.join("a/b/Only Here.md");
        assert_eq!(resolve_wiki("Same", &from, &v), Some(v.join("notes/Same.md")));
        assert_eq!(resolve_wiki("Page", &from, &v), Some(v.join("notes/Page.md")));
        let _ = crate::vfs::remove_dir_all(&v);
    }

    /// 嵌入 (#831): `![[name]]` in a Markdown page finds a Markdown page first, then a Quiet
    /// document or a drawing of that name; a link (`resolve_wiki`) still finds only Markdown.
    #[test]
    fn a_wiki_embed_finds_quiet_documents_too() {
        let v = crate::vfs::TestDir::new("fdl-wiki-page");
        for f in ["notes/Here.md", "notes/Plain.md", "Doc.xml", "work/周报.xml", "Both.md", "Both.xml", "Board.excalidraw"] {
            let p = v.join(f);
            crate::vfs::create_dir_all(p.parent().unwrap()).unwrap();
            crate::vfs::write(&p, b"x").unwrap();
        }
        let from = v.join("notes/Here.md");
        let r = |name: &str| resolve_wiki_page(name, &from, &v).map(|p| p.strip_prefix(&v).unwrap().to_string_lossy().replace('\\', "/"));
        assert_eq!(r("Plain").as_deref(), Some("notes/Plain.md"), ".md embeds .md");
        assert_eq!(r("Doc").as_deref(), Some("Doc.xml"), ".md embeds a Quiet document");
        assert_eq!(r("周报").as_deref(), Some("work/周报.xml"));
        assert_eq!(r("Both").as_deref(), Some("Both.md"), "Markdown first, as Obsidian");
        assert_eq!(r("Board").as_deref(), Some("Board.excalidraw"));
        assert_eq!(r("Doc.md"), None);
        assert_eq!(r("Missing"), None);
        assert_eq!(resolve_wiki("Doc", &from, &v), None, "a link is Obsidian's");
        let _ = crate::vfs::remove_dir_all(&v);
    }

    /// Where links are looked up: the vault, a mounted folder, an imported
    /// vault's top folder in the library, else the page's folder.
    #[test]
    fn attachments_follow_the_vaults_settings() {
        let v = crate::vfs::TestDir::new("fdl-attach");
        let dir = v.join("notes");
        for d in [".obsidian", "notes", "a", "b"] { crate::vfs::create_dir_all(v.join(d)).unwrap(); }
        let set = |json: &str| { crate::vfs::write(v.join(".obsidian/app.json"), json).unwrap(); Attach::of(&v) };
        // Where: the top (unset, `/`), beside the file (`./`), under it (`./x`), a folder in the vault.
        for (json, at) in [("{}", v.to_path_buf()), (r#"{"attachmentFolderPath":"/"}"#, v.to_path_buf()), (r#"{"attachmentFolderPath":"./"}"#, dir.clone()),
            (r#"{"attachmentFolderPath":"./img"}"#, dir.join("img")), (r#"{"attachmentFolderPath":"files/pics/"}"#, v.join("files/pics"))] {
            assert_eq!(set(json).folder(&dir), at, "{json}");
        }
        // How: the shortest unique path (the name, or from the top when another file has it), from the top, from the file.
        crate::vfs::write(v.join("a/x.png"), "x").unwrap();
        crate::vfs::write(v.join("a/y y.png"), "y").unwrap();
        crate::vfs::write(v.join("b/y y.png"), "y").unwrap();
        let a = set("{}");
        assert_eq!(a.picture("../a/x.png", &dir, None), "![[x.png]]");
        assert_eq!(a.picture("../a/y y.png", &dir, Some(300.)), "![[a/y y.png|300]]");
        assert_eq!(set(r#"{"newLinkFormat":"absolute"}"#).picture("../a/x.png", &dir, None), "![[a/x.png]]");
        let md = set(r#"{"newLinkFormat":"relative","useMarkdownLinks":true}"#);
        assert_eq!(md.picture("../a/y y.png", &dir, None), "![](../a/y%20y.png)");
        assert_eq!(md.picture("../a/x.png", &dir, Some(200.)), "![|200](../a/x.png)");
        let _ = crate::vfs::remove_dir_all(&v);
    }

    #[test]
    fn new_documents_are_markdown_where_markdown_lives() {
        let t = crate::vfs::TestDir::new("fdl-md-default");
        for d in ["vault/.obsidian", "vault/sub", "mixed", "docs", "empty"] { crate::vfs::create_dir_all(t.join(d)).unwrap(); }
        for f in ["mixed/a.md", "mixed/b.md", "mixed/c.xml", "docs/a.xml", "docs/b.md", "docs/c.xml"] { crate::vfs::write(t.join(f), "x").unwrap(); }
        assert!(markdown_by_default(&t.join("vault")) && markdown_by_default(&t.join("vault/sub")) && markdown_by_default(&t.join("mixed")));
        assert!(!markdown_by_default(&t.join("docs")) && !markdown_by_default(&t.join("empty")));
        let _ = crate::vfs::remove_dir_all(&t);
    }

    #[test]
    fn wiki_vault_is_the_nearest_sensible_root() {
        let t = crate::vfs::TestDir::new("fdl-vault");
        for d in ["obs/.obsidian", "obs/sub", "lib/Vault/notes", "mnt/a", "loose"] { crate::vfs::create_dir_all(t.join(d)).unwrap(); }
        let lib = t.join("lib");
        let mounts = [t.join("mnt")];
        assert_eq!(wiki_vault(&t.join("obs/sub/x.md"), Some(&lib), &mounts), t.join("obs"));
        assert_eq!(wiki_vault(&t.join("mnt/a/x.md"), Some(&lib), &mounts), t.join("mnt"));
        assert_eq!(wiki_vault(&t.join("lib/Vault/notes/x.md"), Some(&lib), &mounts), t.join("lib/Vault"));
        assert_eq!(wiki_vault(&t.join("lib/x.md"), Some(&lib), &mounts), lib);
        assert_eq!(wiki_vault(&t.join("loose/x.md"), Some(&lib), &mounts), t.join("loose"));
        let _ = crate::vfs::remove_dir_all(&t);
    }
}

#[cfg(test)]
mod html_blocks {
    use super::*;

    const README: &str = "# T\n\n<div align=\"center\">\n  <img src=\"logo.png\" width=\"100\">\n  <h1>Hi</h1>\n</div>\n\nText with <br> and <kbd>Ctrl</kbd>, a<sub>2</sub>, <a href=\"x\">a</a> and <!-- c -->.\n\n<details>\n<summary>More</summary>\n\nInside **bold**.\n\n</details>\n\n<p align=\"center\">\n  <b>centred</b>\n</p>\n\n<!--\nseveral\n\nlines\n-->\n\n<script>\nlet a = 1;\n\nlet b = 2;\n</script>\n\n- item\n    <div>in an item</div>\n";
    const MDX: &str = "---\ntitle: Quickstart\n---\n\nimport { Card } from '/snippets/card.mdx'\nimport Note from \"./note\";\nexport const meta = { a: 1 }\n\n# Start\n\n<CardGroup cols={2}>\n  <Card title=\"A\" icon=\"rocket\" />\n  <Card title=\"B\" />\n</CardGroup>\n\n<Note>\nA note with *words*.\n</Note>\n\n<>\nfragment\n</>\n";

    fn raw(doc: &Document) -> Vec<String> {
        let mut out = vec![];
        fn walk(bs: &[Block], out: &mut Vec<String>) { for b in bs { if let BlockKind::Code { raw: true, .. } = b.kind { out.push(b.text.text.clone()) } walk(&b.children, out) } }
        walk(&doc.blocks, &mut out);
        out
    }

    /// An HTML block (README's `<div align>`, `<details>`), and MDX's JSX and `import` lines, read
    /// as code that is written back as it is: a file read and written gives every byte back, with
    /// its old text or none, and with a block edited the others stay so.
    #[test]
    fn html_blocks_and_jsx_come_back_byte_for_byte() {
        for src in [README, MDX] {
            let (front, _) = front_matter(src);
            let doc = parse_file(src, "t", None);
            assert_eq!(write_file(&doc, front, None), src, "written anew");
            assert_eq!(write_file_with(&doc, front, &Options { original: Some(src), ..Default::default() }).text, src, "saved over itself");
        }
        let readme = parse_file(README, "t", None);
        assert_eq!(raw(&readme), ["<div align=\"center\">\n  <img src=\"logo.png\" width=\"100\">\n  <h1>Hi</h1>\n</div>", "<details>\n<summary>More</summary>", "</details>",
            "<p align=\"center\">\n  <b>centred</b>\n</p>", "<!--\nseveral\n\nlines\n-->", "<script>\nlet a = 1;\n\nlet b = 2;\n</script>", "<div>in an item</div>"]);
        // Markdown between the tags stays Markdown.
        assert!(readme.blocks.iter().any(|b| b.kind == BlockKind::Text && b.text.text == "Inside bold."));
        let mdx = parse_file(MDX, "t", None);
        assert_eq!(raw(&mdx).len(), 4);
        assert!(matches!(&mdx.blocks[0].kind, BlockKind::Code { lang, raw: true, .. } if lang == "JavaScript"));
        assert!(matches!(&mdx.blocks[2].kind, BlockKind::Code { lang, raw: true, .. } if lang == "HTML"));
        // One edited: written as edited, the rest of the file as it was.
        let mut doc = mdx.clone();
        doc.blocks[2].text = RichText::plain("<CardGroup cols={3}>\n  <Card title=\"A\" />\n</CardGroup>");
        let out = write_file_with(&doc, front_matter(MDX).0, &Options { original: Some(MDX), ..Default::default() }).text;
        assert_eq!(out, MDX.replace("cols={2}>\n  <Card title=\"A\" icon=\"rocket\" />\n  <Card title=\"B\" />", "cols={3}>\n  <Card title=\"A\" />"));
        // A block edited until it no longer reads as HTML is code in a fence; a picture alone stays a picture.
        doc.blocks[2].text = RichText::plain("plain words");
        assert!(write_file(&doc, "", None).contains("```html\nplain words\n```"));
        assert!(matches!(parse_file("<img src=\"a.png\" width=\"200\">\n", "t", None).blocks[0].kind, BlockKind::Image { .. }));
    }

    /// What isn't an HTML block stays words: a tag among words, or not alone on its line (kind 7),
    /// one going on from a paragraph's line, an indented one (code), an `import` in a sentence.
    #[test]
    fn words_with_tags_in_them_are_no_html_block() {
        for src in ["<span>a</span> and more", "a line\n<span>", "    <div>", "<kbd>Ctrl</kbd>+C", "import the notes", "export your notes", "<https://a.b>"] {
            assert!(raw(&parse_file(src, "t", None)).is_empty(), "{src}");
        }
        assert_eq!(raw(&parse_file("words\n<div>\n", "t", None)), ["<div>"], "a block tag interrupts a paragraph");
        assert_eq!(raw(&parse_file("<span>\n", "t", None)), ["<span>"], "a lone tag after nothing");
    }

    /// HTML among words is written as it is, as GitHub shows it, but for what this reader takes
    /// as a mark (`<u>`, `<br>`); a paragraph typed to open like an HTML block (or a picture, or an
    /// `import` line) is written so that it reads back as the words typed.
    #[test]
    fn tags_among_words_are_not_escaped_and_typed_ones_stay_words() {
        let p = |s: &str| Document { blocks: vec![Block::text(s)], ..Default::default() };
        let out = write_file(&p("press <kbd>Ctrl</kbd>, H<sub>2</sub>O, <a href=\"x\">a</a>, <!-- c -->"), "", None);
        assert_eq!(out, "press <kbd>Ctrl</kbd>, H<sub>2</sub>O, <a href=\"x\">a</a>, <!-- c -->\n");
        for typed in ["<div>", "<details>", "<Note>", "<!-- c -->", "<img src=\"a.png\">", "<span>", "import x from 'y'", "export const a = 1", "<u>x</u>", "a <br> b", "1 < 2 > 0", "<https://a.b>"] {
            let out = write_file(&p(typed), "", None);
            let back = parse_file(&out, "t", None);
            assert_eq!((back.blocks.len(), &back.blocks[0].kind, back.blocks[0].text.text.as_str()), (1, &BlockKind::Text, typed), "{typed} as {out}");
        }
    }

    /// An HTML block right under a paragraph (`<details>` under words, `</details>` under its
    /// words, as Obsidian users write them) keeps that spacing when either is edited: saved, the
    /// file differs only in what was typed, no blank line added between them.
    #[test]
    fn an_edited_html_block_keeps_its_spacing_to_a_paragraph() {
        let src = "Intro words\n<details>\n<summary>More</summary>\n\nHidden details.\n</details>\n\nEnd\n";
        let save = |edit: &dyn Fn(&mut Block) -> bool| {
            let mut doc = parse_file(src, "t", None);
            for b in &mut doc.blocks { if edit(b) { b.text.push(" Z", Marks::default()) } }
            write_file_with(&doc, "", &Options { original: Some(src), ..Default::default() }).text
        };
        let raw = |b: &Block| matches!(b.kind, BlockKind::Code { raw: true, .. });
        assert_eq!(save(&|_| true), "Intro words Z\n<details>\n<summary>More</summary> Z\n\nHidden details. Z\n</details> Z\n\nEnd Z\n");
        assert_eq!(save(&|b| raw(b)), "Intro words\n<details>\n<summary>More</summary> Z\n\nHidden details.\n</details> Z\n\nEnd\n");
        assert_eq!(save(&|b| !raw(b)), "Intro words Z\n<details>\n<summary>More</summary>\n\nHidden details. Z\n</details>\n\nEnd Z\n");
    }

    /// The flag goes through DocxXML (`md-raw`), so a page made from the file keeps it.
    #[test]
    fn the_raw_flag_round_trips_through_docxml() {
        let doc = parse_file(MDX, "t", None);
        let xml = crate::docxml::serialize(&doc);
        assert!(xml.contains("<pre lang=\"html\" md-raw=\"true\">"), "{xml}");
        let kinds = |bs: &[Block]| bs.iter().map(|b| (b.kind.clone(), b.text.text.clone())).collect::<Vec<_>>();
        assert_eq!(kinds(&crate::docxml::parse(&xml).unwrap().blocks), kinds(&doc.blocks));
    }

    #[test]
    fn chinese_bold_in_markdown_edits_and_round_trips() {
        use crate::editor::core::{Core, Pos, Selection};
        // Typing `**中文**` and `**中文**，`
        let mut c = Core::new(parse_file("", "t", None));
        let b = c.doc.blocks[0].id;
        c.sel = Selection::caret(Pos::new(b, 0));
        for ch in "**中文**，".chars() {
            c.insert_text(&ch.to_string());
            c.markdown_inline_shortcut();
        }
        let t = c.text_of(b).unwrap();
        assert_eq!(t.text, "中文，");
        assert!(t.marks_at(1).bold && !t.marks_at(t.len()).bold, "{:?}", t.runs);
        let saved = write_file(&c.doc, "", None);
        assert_eq!(saved, "**中文**，\n");
        let back = parse_file(&saved, "t", None);
        assert_eq!(back.blocks[0].text.text, "中文，");
        assert!(back.blocks[0].text.marks_at(1).bold && !back.blocks[0].text.marks_at(back.blocks[0].text.len()).bold);

        // ⌘B (`toggle_mark`) on Chinese + ASCII in a .md document
        let mut c = Core::new(parse_file("普通中文123abc", "t", None));
        let b = c.doc.blocks[0].id;
        c.sel = Selection { anchor: Pos::new(b, "普通".len()), head: Pos::new(b, "普通中文123abc".len()) };
        c.toggle_mark(|m| m.bold, |m, v| m.bold = v);
        let saved = write_file(&c.doc, "", None);
        assert_eq!(saved, "普通**中文123abc**\n");
        let back = parse_file(&saved, "t", None);
        assert_eq!(back.blocks[0].text.text, "普通中文123abc");
        assert!(!back.blocks[0].text.marks_at("普通".len()).bold && back.blocks[0].text.marks_at(back.blocks[0].text.len()).bold);
    }

    /// #747: CommonMark `<…>` link and image destinations with spaces and parentheses
    /// parse, resolve on disk, preserve untouched on save, and export round-trip stably.
    #[test]
    fn angle_bracket_paths_with_spaces_parse_resolve_and_round_trip() {
        let src = "[Local document](<./My Documents/example.md>)\n\n![Image](<./My Images/example.png>)\n\n![With parens](<./My Images/a (1).png> \"Title )\")\n\nSee ![Inline](<./My Images/a (1).png>) here.\n";
        let doc = parse_file(src, "t", None);
        assert_eq!(doc.blocks[0].text.text, "Local document");
        assert_eq!(doc.blocks[0].text.runs[0].marks.link.as_deref(), Some("./My Documents/example.md"));
        assert!(matches!(&doc.blocks[1].kind, BlockKind::Image { src, caption, .. } if src == "./My Images/example.png" && caption.as_deref() == Some("Image")));
        assert!(matches!(&doc.blocks[2].kind, BlockKind::Image { src, caption, .. } if src == "./My Images/a (1).png" && caption.as_deref() == Some("With parens")));
        assert_eq!(doc.blocks[3].text.text, "See ![Inline](<./My Images/a (1).png>) here.");
        assert!(doc.blocks[3].text.runs.iter().all(|r| r.marks.link.is_none()));
        // Saving with `original` preserves the `<…>` form verbatim.
        assert_eq!(write_file_with(&doc, "", &Options { original: Some(src), ..Default::default() }).text, src);
        // Fresh export encodes spaces and parentheses and round-trips stably.
        let md = write_file(&doc, "", None);
        assert_eq!(md, "[Local document](./My%20Documents/example.md)\n\n![Image](./My%20Images/example.png)\n\n![With parens](./My%20Images/a%20%281%29.png)\n\nSee ![Inline](<./My Images/a (1).png>) here.\n");
        assert_eq!(write_file(&parse_file(&md, "t", None), "", None), md);
        // With a base directory, relative `<…>` image paths resolve to disk.
        let root = std::env::temp_dir().join(format!("quiet-md-angle-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("My Images")).unwrap();
        let img = root.join("My Images/example.png");
        std::fs::write(&img, b"png").unwrap();
        let resolved = parse_file("![Image](<./My Images/example.png>)\n", "t", Some(&root));
        assert!(matches!(&resolved.blocks[0].kind, BlockKind::Image { src, .. } if Path::new(src) == img));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A list item that is only a picture (`- ![alt](src)`, as Obsidian writes it) reads as a bullet
    /// holding the image, and is written back the same, also when nothing hands the writer the original.
    /// A fence left open runs to the end of the file: saved untouched, the file ends as it did, with no
    /// line break more (format fuzz, seeds 5047 and 8024: an HTML block runs on to a blank line, so a
    /// fence right under it closes nothing and opens one). A file of link definitions alone keeps the
    /// blank lines between them (seeds 13171, 16482).
    #[test]
    fn a_fence_left_open_and_link_definitions_alone_keep_the_file() {
        for md in ["[r]: https://e.com/7\n\n[s]: https://e.com/6 \"t\"\n", "[r]: https://e.com/7\n\n\n[s]: https://e.com/6", "```\n", "a\n\n```\n", "a\n\n```c\nx\n", "```\nx\n\n", "a\n\n```\nx", "<div>\nh\n</div>\n```c\nx\n\n```\n", "a\n\n~~~\nb\n"] {
            let saved = write_file_with(&parse_file(md, "t", None), "", &Options { original: Some(md), ..Default::default() }).text;
            assert_eq!(saved, md, "{md:?}");
        }
    }

    #[test]
    fn a_list_items_sole_image_round_trips() {
        for md in ["- ![湖边](assets/a.jpg)\n- next\n", "1. ![](b.png)\n2. two\n", "- [ ] ![x](d.png)\n    under\n", "- <img src=\"e.png\" width=\"300\">\n"] {
            let d = parse_file(md, "t", None);
            assert!(matches!(d.blocks[0].children.first().map(|b| &b.kind), Some(BlockKind::Image { .. })), "{md}: {:?}", d.blocks[0]);
            assert_eq!(write_file(&d, "", None), md, "{md}");
        }
        // Obsidian's `|300` width, kept as the file wrote it.
        let md = "- ![a|300](c.png)\n";
        assert_eq!(write_file_with(&parse_file(md, "t", None), "", &Options { original: Some(md), ..Default::default() }).text, md);
        // A picture after children written as nothing (a quote of a 电子表格 alone) is still the
        // first thing under the item: on its line, or it reads back there (format fuzz, seed 408).
        let sheet = Block::new(BlockKind::Raw { tag: "sheet".into(), xml: "<sheet token=\"s\"/>".into() }, RichText::default());
        let picture = Block::new(BlockKind::Image { src_kind: "path".into(), src: "p.png".into(), width: None, height: None, caption: None, crop: None, share: None }, RichText::default());
        let item = Block::new(BlockKind::Bullet, RichText::default()).with_children(vec![Block::new(BlockKind::Quote, RichText::default()).with_children(vec![sheet]), picture.clone()]);
        let once = write_file(&Document { blocks: vec![item], ..Default::default() }, "", None);
        assert!(once.starts_with("- <img src=\"p.png\"") && once.lines().count() == 1, "{once}");
        assert_eq!(write_file(&parse_file(&once, "t", None), "", None), once);
        // … and one in a column (a grid is what its columns hold), with a block after it (seed 1400).
        let column = Block::new(BlockKind::Column { ratio: 0.5 }, RichText::default()).with_children(vec![picture]);
        let code = Block::new(BlockKind::Code { lang: "Rust".into(), caption: None, wrap: false, show_code: true, raw: false, lines: Default::default() }, RichText::plain("x"));
        let item = Block::new(BlockKind::Ordered { seq: None }, RichText::default()).with_children(vec![Block::new(BlockKind::Grid, RichText::default()).with_children(vec![column]), code]);
        let once = write_file(&Document { blocks: vec![item], ..Default::default() }, "", None);
        assert!(once.starts_with("1. <img src=\"p.png\"") && once.contains("\n    ```rust\n"), "{once}");
        assert_eq!(write_file(&parse_file(&once, "t", None), "", None), once);
    }
}

#[cfg(test)]
mod split_point_tests {
    use super::*;

    fn same(a: &[Block], b: &[Block]) -> bool { a.len() <= b.len() && a.iter().zip(b).all(|(x, y)| crate::model::same_but_ids(x, y)) }

    /// A file's first part (`split_point`) reads as the start of the whole file, at a heading
    /// past `min`, never inside a fence or a `$$` block; with a link definition, nowhere.
    #[test]
    fn first_part_reads_as_the_start_of_the_whole() {
        let chunk = "# Section\n\nSome *text* and a [link](https://x.y).\n\n- a\n- b\n\n  continued\n\n```rust\n# not a heading\n\nfn f() {}\n```\n\n$$\n\n# x\n$$\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n<div>\n\n# in html\n</div>\n\n> quote\n> # quoted\n\n";
        let text = format!("---\ntitle: t\n---\n{}", chunk.repeat(200));
        for min in [0, 100, 1000, 5000, 20000] {
            let at = split_point(&text, min).expect("a place to split");
            assert!(at >= min && text[at..].starts_with("# Section\n"), "{min}: {:?}", &text[at..at + 20]);
            let (first, whole) = (parse_file(&text[..at], "t", None), parse_file(&text, "t", None));
            assert!(same(&first.blocks, &whole.blocks), "{min}");
            assert_eq!(first.props, whole.props);
        }
        assert_eq!(split_point(&format!("{text}[ref]: https://x.y\n"), 100), None);
        assert_eq!(split_point(&format!("[^1]: note\n\n{text}"), 100), None);
        assert_eq!(split_point(&format!("```\n{}", "\n# in code\n".repeat(50)), 0), None);
        assert_eq!(split_point(&format!("$$\n{}", "\n# in math\n".repeat(50)), 0), None);
        assert_eq!(split_point(&text, text.len()), None);
    }
}
