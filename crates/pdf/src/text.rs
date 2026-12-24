//! A page's text with where each character is, for selection, copying and search. Glyphs come in
//! content-stream order from a device that draws nothing; a space goes in where the gap to the
//! previous glyph on the same baseline is wider than a quarter of the font size, a line break where
//! the baseline moves. Each glyph's box runs from its origin to its advance, and from 0.2 em below
//! the baseline to 0.8 em above, in view space.

use crate::geometry::Geometry;
use crate::guard::Guard;
use crate::Rect;
use hayro_interpret::font::GlyphRun;
use hayro_interpret::hayro_syntax::page::Page;
use hayro_interpret::{BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, Image, ImageDrawProps, InterpreterCache, InterpreterSettings, SoftMask};
use kurbo::{Affine, BezPath, Point, Vec2};
use serde::{Deserialize, Serialize};
use std::ops::Range;

/// One glyph's text (`start..end` in `TextPage::text`, bytes) and its box.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Glyph { pub start: u32, pub end: u32, pub rect: Rect, pub line: u32 }

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TextPage {
    pub text: String,
    /// In text order; the spaces and line breaks put in between have none.
    pub glyphs: Vec<Glyph>,
}

impl TextPage {
    /// The boxes covering `range` (bytes of `text`), one per line.
    pub fn rects(&self, range: Range<usize>) -> Vec<Rect> {
        let mut out: Vec<(u32, Rect)> = Vec::new();
        for g in self.glyphs.iter().filter(|g| (g.start as usize) < range.end && (g.end as usize) > range.start) {
            match out.last_mut() {
                Some((line, r)) if *line == g.line => *r = r.union(&g.rect),
                _ => out.push((g.line, g.rect)),
            }
        }
        out.into_iter().map(|(_, r)| r).collect()
    }

    /// The glyph under `p` (view space), if any: for clicks and drags.
    pub fn glyph_at(&self, x: f32, y: f32) -> Option<&Glyph> {
        self.glyphs.iter().find(|g| x >= g.rect.x0 && x <= g.rect.x1 && y >= g.rect.y0 && y <= g.rect.y1)
    }

    /// Where `query` occurs, as byte ranges of `text`: case ignored, and any run of white space
    /// matching any other.
    pub fn find(&self, query: &str) -> Vec<Range<usize>> {
        let (q, _) = fold(query);
        let q = q.trim();
        if q.is_empty() { return Vec::new() }
        let (t, map) = fold(&self.text);
        let mut out = Vec::new();
        let mut from = 0;
        while let Some(i) = t[from..].find(q) {
            let s = from + i;
            let e = s + q.len();
            out.push(map[s]..map.get(e).copied().unwrap_or(self.text.len()));
            from = s + q[..q.chars().next().map_or(1, char::len_utf8)].len();
        }
        out
    }
}

/// `s` lower-cased with white space runs made one space, and for each byte of the result the byte
/// of `s` it came from (one past the end included).
fn fold(s: &str) -> (String, Vec<usize>) {
    let (mut out, mut map) = (String::new(), Vec::new());
    let mut space = false;
    for (i, c) in s.char_indices() {
        if c.is_whitespace() {
            if !space { out.push(' '); map.push(i) }
            space = true;
            continue;
        }
        space = false;
        for l in c.to_lowercase() { let n = out.len(); out.push(l); map.extend(std::iter::repeat_n(i, out.len() - n)) }
    }
    map.push(s.len());
    (out, map)
}

struct Collect<'g> {
    guard: &'g Guard,
    page: TextPage,
    line: u32,
    /// The previous glyph: its origin, where its advance ends, its baseline direction and em size.
    last: Option<(Point, Point, Vec2, f64)>,
}

impl Collect<'_> {
    fn glyph(&mut self, text: &str, t: Affine, advance: f64) {
        if text.chars().all(|c| c.is_control()) { return }
        let origin = t * Point::ORIGIN;
        let end = t * Point::new(advance, 0.);
        let up = (t * Point::new(0., 1000.)) - origin;
        let em = up.length();
        if !(em.is_finite() && em > 0.) { return }
        let dir = if (end - origin).length() > 1e-6 { (end - origin).normalize() } else { Vec2::new(1., 0.) };
        if let Some((o, e, d, size)) = self.last {
            let off = origin - o;
            let across = (off.x * d.y - off.y * d.x).abs(); // distance from the last baseline
            let along = (origin - e).dot(d);
            if across > size * 0.5 || along < -size * 2. {
                self.page.text.push('\n');
                self.line += 1;
            } else if along > size.max(em) * 0.25 && !self.page.text.ends_with(' ') && !text.starts_with(' ') {
                self.page.text.push(' ');
            }
        }
        let corners = [Point::new(0., -200.), Point::new(advance, -200.), Point::new(advance, 800.), Point::new(0., 800.)].map(|p| t * p);
        let (mut r, start) = (kurbo::Rect::from_points(corners[0], corners[2]), self.page.text.len() as u32);
        for c in corners { r = r.union_pt(c) }
        self.page.text.push_str(text);
        self.page.glyphs.push(Glyph { start, end: self.page.text.len() as u32, rect: Rect::of(r), line: self.line });
        self.last = Some((origin, end, dir, em));
    }
}

impl<'a> Device<'a> for Collect<'_> {
    fn draw_path(&mut self, _: &BezPath, _: DrawProps<'a>, _: &DrawMode) { self.guard.step(); }
    fn push_clip_path(&mut self, _: &ClipPath) {}
    fn push_transparency_group(&mut self, _: f32, _: Option<SoftMask<'a>>, _: BlendMode, _: bool, _: bool) {}
    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, 'a>, props: DrawProps<'a>, _: &DrawMode) {
        if !self.guard.step() { return }
        for g in run.glyphs() {
            let Some(u) = g.as_unicode() else { continue };
            let advance = match &**g {
                hayro_interpret::font::Glyph::Outline(o) => o.advance_width(),
                hayro_interpret::font::Glyph::Type3(t) => t.advance_width(),
            }.filter(|a| a.is_finite() && *a > 0.).unwrap_or(500.) as f64;
            let s = match u { hayro_interpret::hayro_cmap::BfString::Char(c) => c.to_string(), hayro_interpret::hayro_cmap::BfString::String(s) => s };
            self.glyph(&s, props.transform * g.transform(), advance);
        }
    }
    fn draw_image(&mut self, _: Image<'a, '_>, _: ImageDrawProps<'a>) {}
    fn pop_clip(&mut self) {}
    fn pop_transparency_group(&mut self) {}
}

pub(crate) fn extract(page: &Page<'_>, g: &Geometry, settings: &InterpreterSettings, guard: &Guard) -> TextPage {
    let (w, h) = g.size;
    let cache = InterpreterCache::new();
    let mut ctx = Context::new(g.to_view, kurbo::Rect::new(0., 0., w, h), &cache, page.xref(), settings.clone());
    let mut dev = Collect { guard, page: TextPage::default(), line: 0, last: None };
    hayro_interpret::interpret_page(page, &mut ctx, &mut dev);
    dev.page
}
