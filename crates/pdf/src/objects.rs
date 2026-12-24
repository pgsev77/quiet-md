//! What the engine doesn't read for us: the outline, links and annotations, from the object tree
//! (PDF 2.0 §12.3 and §12.5). Every walk is bounded (items, depth, a seen set), since a file can make
//! its outline or name tree a loop.

use crate::geometry::Geometry;
use crate::{Annotation, Dest, Link, OutlineItem, Rect, Target};
use hayro_interpret::hayro_syntax::object::{Array, Dict, MaybeRef, Name, Object, ObjectIdentifier, Rect as PdfRect, String as PdfString};
use hayro_interpret::hayro_syntax::page::Page;
use hayro_interpret::hayro_syntax::Pdf;
use kurbo::Point;
use std::collections::{HashMap, HashSet};

const MAX_ITEMS: usize = 20_000;
const MAX_DEPTH: usize = 64;

/// A PDF text string: UTF-16 with a byte order mark, UTF-8 with one (PDF 2.0), or PDFDocEncoding.
pub(crate) fn text(b: &[u8]) -> String {
    if let Some(u) = b.strip_prefix(&[0xFE, 0xFF]) {
        return char::decode_utf16(u.as_chunks::<2>().0.iter().map(|c| u16::from_be_bytes(*c))).map(|c| c.unwrap_or('\u{FFFD}')).collect();
    }
    if let Some(u) = b.strip_prefix(&[0xFF, 0xFE]) {
        return char::decode_utf16(u.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c))).map(|c| c.unwrap_or('\u{FFFD}')).collect();
    }
    if let Some(u) = b.strip_prefix(&[0xEF, 0xBB, 0xBF]) { return String::from_utf8_lossy(u).into_owned() }
    b.iter().map(|&c| pdfdoc(c)).collect()
}

/// PDFDocEncoding (PDF 2.0 Annex D): Latin-1 but for 0x18–0x1F and 0x80–0x9F.
fn pdfdoc(c: u8) -> char {
    const LOW: [char; 8] = ['˘', 'ˇ', 'ˆ', '˙', '˝', '˛', '˚', '˜'];
    const HIGH: [char; 32] = ['•', '†', '‡', '…', '—', '–', 'ƒ', '⁄', '‹', '›', '−', '‰', '„', '“', '”', '‘', '’', '‚', '™', 'ﬁ', 'ﬂ', 'Ł', 'Œ', 'Š', 'Ÿ', 'Ž', 'ı', 'ł', 'œ', 'š', 'ž', '\u{FFFD}'];
    match c {
        0x18..=0x1F => LOW[(c - 0x18) as usize],
        0x80..=0x9F => HIGH[(c - 0x80) as usize],
        0xA0 => '€',
        _ => c as char,
    }
}

fn string(d: &Dict<'_>, key: &[u8]) -> Option<String> {
    d.get::<PdfString<'_>>(key).map(|s| text(s.as_bytes())).filter(|s| !s.is_empty())
}

fn name<'a>(d: &Dict<'a>, key: &[u8]) -> Option<String> {
    d.get::<Name<'a>>(key).map(|n| n.as_str().to_string())
}

/// A point of `page`'s user space in its view space.
fn view(g: &Geometry, x: f64, y: f64) -> Point { g.to_view * Point::new(x, y) }

fn view_rect(g: &Geometry, r: PdfRect) -> Rect {
    let r = kurbo::Rect::new(r.x0, r.y0, r.x1, r.y1);
    Rect::of(g.to_view.transform_rect_bbox(r))
}

struct Ctx<'p> {
    pdf: &'p Pdf,
    ids: &'p HashMap<ObjectIdentifier, usize>,
    geometry: &'p [Geometry],
}

impl Ctx<'_> {
    fn catalog(&self) -> Option<Dict<'_>> { self.pdf.xref().get::<Dict<'_>>(self.pdf.xref().root_id()) }

    /// An explicit destination: [page /XYZ left top zoom], [page /FitH top], [page /Fit]…
    fn explicit(&self, a: &Array<'_>) -> Option<Dest> {
        let mut it = a.raw_iter();
        let page = match it.next()? {
            MaybeRef::Ref(r) => *self.ids.get(&ObjectIdentifier::from(r))?,
            MaybeRef::NotRef(Object::Number(n)) => usize::try_from(n.as_i64()).ok()?,
            _ => return None,
        };
        let g = self.geometry.get(page)?;
        let num = |o: Option<MaybeRef<Object<'_>>>| match o { Some(MaybeRef::NotRef(Object::Number(n))) => Some(n.as_f64()), _ => None };
        let kind = match it.next() { Some(MaybeRef::NotRef(Object::Name(n))) => n.as_str().to_string(), _ => String::new() };
        let (mut x, mut y, mut zoom) = (None, None, None);
        match kind.as_str() {
            "XYZ" => { x = num(it.next()); y = num(it.next()); zoom = num(it.next()).filter(|z| *z > 0.) }
            "FitH" | "FitBH" => y = num(it.next()),
            "FitV" | "FitBV" => x = num(it.next()),
            "FitR" => { x = num(it.next()); let _b = num(it.next()); let _r = num(it.next()); y = num(it.next()) }
            _ => {}
        }
        // A missing coordinate keeps the viewer's: carry over only what the file gave.
        let p = view(g, x.unwrap_or(g.crop.x0), y.unwrap_or(g.crop.y1));
        Some(Dest { page, x: x.map(|_| p.x as f32), y: y.map(|_| p.y as f32), zoom: zoom.map(|z| z as f32) })
    }

    /// A destination given as an array, a name or a string (looked up in /Dests or the /Dests name tree).
    fn dest(&self, o: Object<'_>) -> Option<Dest> {
        match o {
            Object::Array(a) => self.explicit(&a),
            Object::Name(n) => self.named(n.as_ref()),
            Object::String(s) => self.named(s.as_bytes()),
            Object::Dict(d) => self.dest(d.get::<Object<'_>>(b"D".as_slice())?),
            _ => None,
        }
    }

    fn named(&self, key: &[u8]) -> Option<Dest> {
        let cat = self.catalog()?;
        let found = cat.get::<Dict<'_>>(b"Dests".as_slice()).and_then(|d| d.get::<Object<'_>>(key))
            .or_else(|| self.name_tree(&cat.get::<Dict<'_>>(b"Names".as_slice())?.get::<Dict<'_>>(b"Dests".as_slice())?, key))?;
        match found {
            Object::Array(a) => self.explicit(&a),
            Object::Dict(d) => self.explicit(&d.get::<Array<'_>>(b"D".as_slice())?),
            _ => None,
        }
    }

    fn name_tree<'a>(&self, root: &Dict<'a>, key: &[u8]) -> Option<Object<'a>> {
        let (mut stack, mut seen, mut steps) = (vec![root.clone()], HashSet::new(), 0);
        while let Some(node) = stack.pop() {
            steps += 1;
            if steps > MAX_ITEMS { return None }
            if let Some(id) = node.obj_id() && !seen.insert(id) { continue }
            if let Some(names) = node.get::<Array<'a>>(b"Names".as_slice()) {
                let mut it = names.flex_iter();
                while let Some(k) = it.next::<PdfString<'a>>() {
                    let v = it.next::<Object<'a>>()?;
                    if k.as_bytes() == key { return Some(v) }
                }
            }
            if let Some(kids) = node.get::<Array<'a>>(b"Kids".as_slice()) {
                for kid in kids.iter::<Dict<'a>>() {
                    // Skip subtrees whose /Limits rule the key out.
                    let skip = kid.get::<Array<'a>>(b"Limits".as_slice()).and_then(|l| {
                        let mut it = l.iter::<PdfString<'a>>();
                        let (lo, hi) = (it.next()?, it.next()?);
                        Some(key < lo.as_bytes() || key > hi.as_bytes())
                    }).unwrap_or(false);
                    if !skip { stack.push(kid) }
                }
            }
        }
        None
    }

    /// The target of an outline item or link annotation: its /Dest, or its action /A.
    fn target(&self, d: &Dict<'_>) -> Option<Target> {
        if let Some(o) = d.get::<Object<'_>>(b"Dest".as_slice()) { return self.dest(o).map(Target::Page) }
        let a = d.get::<Dict<'_>>(b"A".as_slice())?;
        match name(&a, b"S")?.as_str() {
            "GoTo" => self.dest(a.get::<Object<'_>>(b"D".as_slice())?).map(Target::Page),
            "URI" => a.get::<PdfString<'_>>(b"URI".as_slice()).map(|s| Target::Uri(String::from_utf8_lossy(s.as_bytes()).into_owned())),
            "GoToR" | "Launch" | "GoToE" => {
                let f = a.get::<Object<'_>>(b"F".as_slice())?;
                let file = match f { Object::String(s) => text(s.as_bytes()), Object::Dict(fs) => string(&fs, b"UF").or_else(|| string(&fs, b"F"))?, _ => return None };
                Some(Target::File(file))
            }
            "Named" => name(&a, b"N").map(Target::Named),
            _ => None,
        }
    }
}

pub(crate) fn outline(pdf: &Pdf, ids: &HashMap<ObjectIdentifier, usize>, geometry: &[Geometry]) -> Vec<OutlineItem> {
    let cx = Ctx { pdf, ids, geometry };
    let Some(first) = cx.catalog().and_then(|c| c.get::<Dict<'_>>(b"Outlines".as_slice())).and_then(|o| o.get::<Dict<'_>>(b"First".as_slice())) else { return Vec::new() };
    let (mut seen, mut count) = (HashSet::new(), 0);
    items(&cx, first, 0, &mut seen, &mut count)
}

fn items(cx: &Ctx<'_>, first: Dict<'_>, depth: usize, seen: &mut HashSet<ObjectIdentifier>, count: &mut usize) -> Vec<OutlineItem> {
    let mut out = Vec::new();
    let mut next = Some(first);
    while let Some(d) = next.take() {
        if *count >= MAX_ITEMS || d.obj_id().is_some_and(|id| !seen.insert(id)) { break }
        *count += 1;
        let children = match d.get::<Dict<'_>>(b"First".as_slice()) {
            Some(f) if depth + 1 < MAX_DEPTH => items(cx, f, depth + 1, seen, count),
            _ => Vec::new(),
        };
        out.push(OutlineItem {
            title: string(&d, b"Title").unwrap_or_default().replace(['\r', '\n'], " "),
            target: cx.target(&d),
            open: d.get::<i32>(b"Count".as_slice()).is_some_and(|c| c > 0),
            children,
        });
        next = d.get::<Dict<'_>>(b"Next".as_slice());
    }
    out
}

fn annots<'a>(page: &Page<'a>) -> Vec<Dict<'a>> {
    page.raw().get::<Array<'a>>(b"Annots".as_slice()).map(|a| a.iter::<Dict<'a>>().take(MAX_ITEMS).collect()).unwrap_or_default()
}

pub(crate) fn links(pdf: &Pdf, page: &Page<'_>, g: &Geometry, ids: &HashMap<ObjectIdentifier, usize>, geometry: &[Geometry]) -> Vec<Link> {
    let cx = Ctx { pdf, ids, geometry };
    annots(page).iter().filter(|a| name(a, b"Subtype").as_deref() == Some("Link")).filter_map(|a| {
        Some(Link { rect: view_rect(g, a.get::<PdfRect>(b"Rect".as_slice())?), target: cx.target(a)? })
    }).collect()
}

pub(crate) fn annotations(page: &Page<'_>, g: &Geometry) -> Vec<Annotation> {
    annots(page).iter().filter_map(|a| {
        let kind = name(a, b"Subtype")?;
        if matches!(kind.as_str(), "Link" | "Popup" | "Widget") { return None }
        let quads = a.get::<Vec<f64>>(b"QuadPoints".as_slice()).unwrap_or_default().as_chunks::<8>().0.iter().map(|q| {
            let ps: Vec<Point> = q.as_chunks::<2>().0.iter().map(|p| view(g, p[0], p[1])).collect();
            let mut r = kurbo::Rect::from_points(ps[0], ps[1]);
            for p in &ps[2..] { r = r.union_pt(*p) }
            Rect::of(r)
        }).collect();
        let color = a.get::<Vec<f32>>(b"C".as_slice()).and_then(|c| match c[..] {
            [r, g, b] => Some([r, g, b]),
            [k] => Some([k, k, k]),
            [c, m, y, k] => Some([(1. - c) * (1. - k), (1. - m) * (1. - k), (1. - y) * (1. - k)]),
            _ => None,
        });
        let modified = a.get::<PdfString<'_>>(b"M".as_slice()).map(|s| String::from_utf8_lossy(s.as_bytes()).into_owned());
        Some(Annotation { kind, rect: view_rect(g, a.get::<PdfRect>(b"Rect".as_slice())?), quads, color, contents: string(a, b"Contents"), author: string(a, b"T"), modified })
    }).collect()
}
