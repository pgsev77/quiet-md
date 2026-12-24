//! Adding a highlight by incremental update (PDF 2.0 §7.5.6): the original bytes stay as they are
//! and a new section after them holds the annotation, its appearance, the page (or its /Annots array)
//! with the annotation added, and a cross-reference section pointing back at the old one, of the same
//! kind as the old one (a table or a stream). The page is copied byte for byte with only its /Annots
//! changed. Encrypted files, and files whose last cross-reference section can't be found where the
//! file says, are refused: a proof that the write works, not yet a general writer.

use crate::geometry::Geometry;
use crate::{Error, Rect};
use hayro_interpret::hayro_syntax::object::{Array, Dict, FromBytes, MaybeRef, ObjectIdentifier};
use hayro_interpret::hayro_syntax::page::Page;
use kurbo::Point;
use std::fmt::Write as _;

struct Tail<'a> {
    /// Where the last cross-reference section starts.
    xref: usize,
    stream: bool,
    trailer: Dict<'a>,
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> { hay.windows(needle.len()).position(|w| w == needle) }
fn rfind(hay: &[u8], needle: &[u8]) -> Option<usize> { hay.windows(needle.len()).rposition(|w| w == needle) }
fn skip_ws(b: &[u8], mut i: usize) -> usize { while i < b.len() && b[i].is_ascii_whitespace() { i += 1 } i }

fn tail(data: &[u8]) -> Option<Tail<'_>> {
    let at = rfind(&data[data.len().saturating_sub(4096)..], b"startxref")? + data.len().saturating_sub(4096);
    let i = skip_ws(data, at + 9);
    let n = data[i..].iter().take_while(|c| c.is_ascii_digit()).count();
    let xref: usize = std::str::from_utf8(&data[i..i + n]).ok()?.parse().ok()?;
    let rest = data.get(xref..)?;
    if rest.starts_with(b"xref") {
        let t = find(rest, b"trailer")? + 7;
        let trailer = Dict::from_bytes(&rest[skip_ws(rest, t)..])?;
        Some(Tail { xref, stream: false, trailer })
    } else {
        let o = find(&rest[..rest.len().min(64)], b"obj")? + 3;
        let trailer = Dict::from_bytes(&rest[skip_ws(rest, o)..])?;
        Some(Tail { xref, stream: true, trailer })
    }
}

fn reference(id: ObjectIdentifier) -> String { format!("{} {} R", id.obj_number, id.gen_number) }

fn num(v: f64) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

fn hex_text(s: &str) -> String {
    let mut out = String::from("<FEFF");
    for u in s.encode_utf16() { let _ = write!(out, "{u:04X}"); }
    out.push('>');
    out
}

/// The page dictionary `raw` with `add` put at the end of its /Annots array `inner` (the array's
/// contents, a slice of `raw`: hayro's arrays leave out their brackets), or as a new /Annots entry
/// before the dictionary's closing `>>` when there is none.
fn splice(raw: &[u8], inner: Option<&[u8]>, add: &str) -> Option<Vec<u8>> {
    let at = match inner {
        Some(a) => {
            let end = (a.as_ptr() as usize).checked_sub(raw.as_ptr() as usize)? + a.len();
            (raw.get(end) == Some(&b']')).then_some(end)?
        }
        None => rfind(raw, b">>")?,
    };
    let ins = if inner.is_some() { format!(" {add}") } else { format!(" /Annots [{add}] ") };
    Some([&raw[..at], ins.as_bytes(), &raw[at..]].concat())
}

pub(crate) fn highlight(data: &[u8], page: &Page<'_>, g: &Geometry, rects: &[Rect], color: [f32; 3], note: Option<&str>) -> Result<Vec<u8>, Error> {
    if rects.is_empty() { return Err(Error::Unsupported("no rectangles to highlight".into())) }
    let t = tail(data).ok_or_else(|| Error::Unsupported("the file's cross-reference section isn't where it says".into()))?;
    if t.trailer.contains_key(b"Encrypt") { return Err(Error::Unsupported("writing into an encrypted file".into())) }
    let size = t.trailer.get::<i64>(b"Size".as_slice()).filter(|s| *s > 0).ok_or_else(|| Error::Unsupported("no /Size in the trailer".into()))? as u32;
    let root = t.trailer.get_ref(b"Root").ok_or_else(|| Error::Unsupported("no /Root in the trailer".into()))?;
    let page_id = page.raw().obj_id().ok_or_else(|| Error::Unsupported("a page that isn't an indirect object".into()))?;

    // View space → user space, for the quads.
    let to_user = g.to_view.inverse();
    let (annot, ap) = (size, size + 1);
    let mut quads = String::new();
    let mut paths = String::new();
    let mut bbox = kurbo::Rect::new(f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for r in rects {
        // Upper left, upper right, lower left, lower right, as Acrobat writes them.
        let ps = [(r.x0, r.y0), (r.x1, r.y0), (r.x0, r.y1), (r.x1, r.y1)].map(|(x, y)| to_user * Point::new(x as f64, y as f64));
        for p in ps { let _ = write!(quads, "{} {} ", num(p.x), num(p.y)); bbox = bbox.union_pt(p) }
        let _ = writeln!(paths, "{} {} m {} {} l {} {} l {} {} l h f", num(ps[0].x), num(ps[0].y), num(ps[1].x), num(ps[1].y), num(ps[3].x), num(ps[3].y), num(ps[2].x), num(ps[2].y));
    }
    let b = format!("{} {} {} {}", num(bbox.x0), num(bbox.y0), num(bbox.x1), num(bbox.y1));
    let [r, gr, bl] = color.map(|c| num(c.clamp(0., 1.) as f64));
    let content = format!("/G0 gs {r} {gr} {bl} rg\n{paths}");
    let contents = note.map(|n| format!(" /Contents {}", hex_text(n))).unwrap_or_default();

    let mut out = data.to_vec();
    if !out.ends_with(b"\n") { out.push(b'\n') }
    let mut offsets: Vec<(ObjectIdentifier, usize)> = Vec::new();
    let mut object = |out: &mut Vec<u8>, id: ObjectIdentifier, body: &[u8]| {
        offsets.push((id, out.len()));
        out.extend_from_slice(format!("{} {} obj\n", id.obj_number, id.gen_number).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    };
    let annot_id = ObjectIdentifier::new(annot, 0);
    object(&mut out, annot_id, format!("<< /Type /Annot /Subtype /Highlight /Rect [{b}] /QuadPoints [{}] /C [{r} {gr} {bl}] /CA 1 /F 4 /P {} /T {}{contents} /AP << /N {ap} 0 R >> >>",
        quads.trim_end(), reference(page_id), hex_text("Quiet")).as_bytes());
    object(&mut out, ObjectIdentifier::new(ap, 0), format!("<< /Type /XObject /Subtype /Form /BBox [{b}] /Resources << /ExtGState << /G0 << /Type /ExtGState /BM /Multiply /CA 1 /ca 1 >> >> >> /Length {} >>\nstream\n{content}endstream",
        content.len()).as_bytes());
    // The page, or the array its /Annots points at, with the annotation added.
    let add = reference(annot_id);
    match page.raw().get_raw::<Array<'_>>(b"Annots") {
        Some(MaybeRef::Ref(r)) => {
            let id = ObjectIdentifier::from(r);
            let arr = page.xref().get::<Array<'_>>(id).ok_or_else(|| Error::Unsupported("an /Annots array that can't be read".into()))?;
            object(&mut out, id, &[b"[", arr.data(), b" ", add.as_bytes(), b"]"].concat());
        }
        other => {
            let raw = page.raw().data();
            let inner = match &other { Some(MaybeRef::NotRef(a)) => Some(a.data()), _ => None };
            let body = splice(raw, inner, &add).ok_or_else(|| Error::Unsupported("a page dictionary that can't be copied".into()))?;
            object(&mut out, page_id, &body);
        }
    }

    // The trailer entries carried over.
    let mut keep = format!(" /Root {}", reference(root.into()));
    if let Some(info) = t.trailer.get_ref(b"Info") { let _ = write!(keep, " /Info {}", reference(info.into())); }
    if let Some(id) = t.trailer.get::<Array<'_>>(b"ID".as_slice()) { let _ = write!(keep, " /ID [{}]", String::from_utf8_lossy(id.data())); }
    let start = out.len();
    if t.stream {
        let xid = size + 2;
        offsets.push((ObjectIdentifier::new(xid, 0), start));
        offsets.sort_by_key(|(id, _)| id.obj_number);
        let (mut rows, mut index) = (Vec::new(), String::new());
        for (id, off) in &offsets {
            rows.push(1u8);
            rows.extend_from_slice(&(*off as u32).to_be_bytes());
            rows.extend_from_slice(&(id.gen_number as u16).to_be_bytes());
            let _ = write!(index, "{} 1 ", id.obj_number);
        }
        out.extend_from_slice(format!("{xid} 0 obj\n<< /Type /XRef /Size {} /W [1 4 2] /Index [{}] /Prev {}{keep} /Length {} >>\nstream\n",
            xid + 1, index.trim_end(), t.xref, rows.len()).as_bytes());
        out.extend_from_slice(&rows);
        out.extend_from_slice(b"\nendstream\nendobj\n");
    } else {
        offsets.sort_by_key(|(id, _)| id.obj_number);
        out.extend_from_slice(b"xref\n");
        for (id, off) in &offsets {
            out.extend_from_slice(format!("{} 1\n{off:010} {:05} n \n", id.obj_number, id.gen_number).as_bytes());
        }
        out.extend_from_slice(format!("trailer\n<< /Size {} /Prev {}{keep} >>\n", size + 2, t.xref).as_bytes());
    }
    out.extend_from_slice(format!("startxref\n{start}\n%%EOF\n").as_bytes());
    Ok(out)
}
