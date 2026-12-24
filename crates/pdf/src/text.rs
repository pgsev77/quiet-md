//! A page's text in reading order, with where each character is, for selection, copying and search.
//!
//! Glyphs come from a device that draws nothing, each with its box (origin to advance, 0.2 em below
//! the baseline to 0.8 em above, in view space) and the way its pen moves (along the baseline, or
//! down for vertical writing). Content-stream order is not trusted: writers draw a line in pieces,
//! out of order, twice for fake bold, or both columns of a page a line at a time. So:
//! 1. glyphs drawn again on top of themselves are dropped, and a ligature ("ﬁ", or a glyph mapped
//!    to "fi") becomes one glyph per character, its box shared out;
//! 2. glyphs are grouped by direction, then into lines by baseline, each line sorted along its
//!    baseline and broken at gutters: a gap of 0.8 em or more with one in the same place on one of
//!    the three lines above or below (columns' gutters are 1 to 2 em, a justified line's widest space under 1, but
//!    those don't line up), or any gap over 3 em. Pieces on one baseline that end up next to each
//!    other are joined again with a space (a table's cells);
//! 3. the lines are put in reading order by cutting the page at gaps (an XY cut): at a gutter that
//!    runs the whole height of a block first, so a two-column page reads one column then the other;
//!    else between bands of lines, keeping together runs of bands that share a gutter (a title over
//!    two columns). Vertical writing reads its columns right to left.
//!
//! A space goes in where the gap between glyphs is over a quarter em (an em between CJK characters,
//! which are often spaced out), a line break between lines. Not handled: right-to-left scripts
//! (Arabic, Hebrew) come out in drawing order; a table reads column by column when its columns are
//! wide (6 em or more) and row by row when not.

use crate::geometry::Geometry;
use crate::guard::Guard;
use crate::Rect;
use hayro_interpret::font::GlyphRun;
use hayro_interpret::hayro_cmap::WritingMode;
use hayro_interpret::hayro_syntax::page::Page;
use hayro_interpret::{BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, Image, ImageDrawProps, InterpreterCache, InterpreterSettings, SoftMask};
use kurbo::{Affine, BezPath, Point, Vec2};
use serde::{Deserialize, Serialize};
use std::ops::Range;

/// One glyph's text (`start..end` in `TextPage::text`, bytes), its box, and the line it is on.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Glyph { pub start: u32, pub end: u32, pub rect: Rect, pub line: u32 }

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TextPage {
    /// In reading order, lines ending in '\n'.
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

    /// Where `query` occurs, as byte ranges of `text`: case ignored, ligatures spelt out, any run of
    /// white space matching any other, a word hyphenated across a line break matching it whole, and
    /// spaces between CJK characters ignored.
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

fn cjk(c: char) -> bool {
    matches!(c as u32, 0x2E80..=0x9FFF | 0xAC00..=0xD7AF | 0xF900..=0xFAFF | 0xFE10..=0xFE1F | 0xFE30..=0xFE4F | 0xFF00..=0xFFEF | 0x20000..=0x3FFFF)
}

/// The Kangxi radicals (U+2F00–2FD5) as the ideographs they stand for (their compatibility
/// decompositions), and below the simplified ones from the radicals supplement (U+2E80–2EF3). Fonts map their radical
/// glyphs to these code points, and macOS and Chrome both write files that copy "文" as "⽂".
const KANGXI: &str = "一丨丶丿乙亅二亠人儿入八冂冖冫几凵刀力勹匕匚匸十卜卩厂厶又口囗土士夂夊夕大女子宀寸小尢尸屮山巛工己巾干幺广廴廾弋弓彐彡彳心戈戶手支攴文斗斤方无日曰月木欠止歹殳毋比毛氏气水火爪父爻爿片牙牛犬玄玉瓜瓦甘生用田疋疒癶白皮皿目矛矢石示禸禾穴立竹米糸缶网羊羽老而耒耳聿肉臣自至臼舌舛舟艮色艸虍虫血行衣襾見角言谷豆豕豸貝赤走足身車辛辰辵邑酉釆里金長門阜隶隹雨靑非面革韋韭音頁風飛食首香馬骨高髟鬥鬯鬲鬼魚鳥鹵鹿麥麻黃黍黑黹黽鼎鼓鼠鼻齊齒龍龜龠";

const SIMPLIFIED: [(char, char); 26] = [('⺟', '母'), ('⻅', '见'), ('⻆', '角'), ('⻉', '贝'), ('⻋', '车'), ('⻓', '长'), ('⻔', '门'), ('⻙', '韦'),
    ('⻚', '页'), ('⻛', '风'), ('⻜', '飞'), ('⻢', '马'), ('⻥', '鱼'), ('⻦', '鸟'), ('⻧', '卤'), ('⻨', '麦'), ('⻩', '黄'), ('⻪', '黾'),
    ('⻫', '斉'), ('⻬', '齐'), ('⻭', '歯'), ('⻮', '齿'), ('⻯', '竜'), ('⻰', '龙'), ('⻲', '亀'), ('⻳', '龟')];

/// Punctuation's vertical presentation forms (U+FE10–FE19, FE35–FE48), as the full-width marks they
/// are drawn for in vertical writing.
const VERTICAL: [&str; 2] = ["，、。：；！？〖〗…", "（）｛｝〔〕【】《》〈〉「」『』﹅﹆［］"];

/// `c` as text should have it: a radical as its ideograph, a vertical form as its mark.
fn plain(c: char) -> char {
    match c as u32 {
        n @ 0x2F00..=0x2FD5 => KANGXI.chars().nth((n - 0x2F00) as usize).unwrap_or(c),
        n @ 0xFE10..=0xFE19 => VERTICAL[0].chars().nth((n - 0xFE10) as usize).unwrap_or(c),
        n @ 0xFE35..=0xFE48 => VERTICAL[1].chars().nth((n - 0xFE35) as usize).unwrap_or(c),
        // The simplified radicals that are whole characters (not 纟 or 讠, which stand for themselves).
        0x2E80..=0x2EF3 => SIMPLIFIED.iter().find(|(r, _)| *r == c).map_or(c, |(_, i)| *i),
        _ => c,
    }
}

fn ligature(c: char) -> Option<&'static str> {
    Some(match c { 'ﬀ' => "ff", 'ﬁ' => "fi", 'ﬂ' => "fl", 'ﬃ' => "ffi", 'ﬄ' => "ffl", 'ﬅ' | 'ﬆ' => "st", _ => return None })
}

/// `s` for matching (see `find`), and for each byte of the result the byte of `s` it came from (one
/// past the end included).
fn fold(s: &str) -> (String, Vec<usize>) {
    let (mut out, mut map) = (String::new(), Vec::new());
    let chars: Vec<(usize, char)> = s.char_indices().collect();
    let mut k = 0;
    while k < chars.len() {
        let (i, c) = chars[k];
        if c.is_whitespace() {
            let mut j = k;
            while j < chars.len() && chars[j].1.is_whitespace() { j += 1 }
            let between_cjk = k > 0 && cjk(chars[k - 1].1) && chars.get(j).is_some_and(|(_, c)| cjk(*c));
            if !between_cjk { out.push(' '); map.push(i) }
            k = j;
            continue;
        }
        // "exam-\nple": the hyphen and the break go.
        if c == '-' && k > 0 && chars[k - 1].1.is_alphabetic() && chars.get(k + 1).is_some_and(|(_, c)| *c == '\n')
            && chars.get(k + 2).is_some_and(|(_, c)| c.is_lowercase()) { k += 2; continue }
        let push = |out: &mut String, map: &mut Vec<usize>, t: &str| { for l in t.chars().flat_map(char::to_lowercase) { let n = out.len(); out.push(l); map.extend(std::iter::repeat_n(i, out.len() - n)) } };
        match ligature(c) { Some(l) => push(&mut out, &mut map, l), None => push(&mut out, &mut map, c.encode_utf8(&mut [0; 4])) }
        k += 1;
    }
    map.push(s.len());
    (out, map)
}

/// A glyph as drawn.
#[derive(Clone)]
struct Raw {
    text: String,
    /// Its box corners in view space: baseline start, baseline end, top end, top start.
    quad: [Point; 4],
    origin: Point,
    /// Unit vector the pen moves along (in view space), and the em size there.
    dir: Vec2,
    em: f64,
    /// Pen advance, in view space.
    advance: f64,
    vertical: bool,
}

impl Raw {
    fn bbox(&self) -> kurbo::Rect { self.quad.iter().skip(1).fold(kurbo::Rect::from_points(self.quad[0], self.quad[0]), |r, p| r.union_pt(*p)) }
    fn along(&self, d: Vec2) -> f64 { self.origin.to_vec2().dot(d) }
}

struct Collect<'g> {
    guard: &'g Guard,
    glyphs: Vec<Raw>,
    /// Where each text has been drawn, on a grid of a twentieth of its em: for fake bold.
    seen: std::collections::HashSet<(String, i64, i64)>,
    /// Horizontal rules drawn (x0, x1, y in view space): a table's lines between rows.
    rules: Vec<Rule>,
}

#[derive(Clone, Copy)]
struct Rule { x0: f64, x1: f64, y: f64 }

impl Collect<'_> {
    /// Keeps the horizontal lines of `path`: its level segments 20pt or longer, stroked or as the
    /// edges of a filled shape (a thin filled rectangle is a rule too).
    fn rules(&mut self, path: &BezPath, t: Affine) {
        use kurbo::{PathEl, Shape};
        if self.rules.len() > 20_000 { return }
        let b = t.transform_rect_bbox(path.bounding_box());
        if b.height() <= 2.5 && b.width() >= 20. { self.rules.push(Rule { x0: b.x0, x1: b.x1, y: b.center().y }); return }
        let (mut last, mut start) = (Point::ORIGIN, Point::ORIGIN);
        let seg = |a: Point, c: Point, rules: &mut Vec<Rule>| {
            if (a.y - c.y).abs() < 0.5 && (a.x - c.x).abs() >= 20. { rules.push(Rule { x0: a.x.min(c.x), x1: a.x.max(c.x), y: a.y }) }
        };
        for el in path.elements() {
            match *el {
                PathEl::MoveTo(p) => { last = t * p; start = last }
                PathEl::LineTo(p) => { let q = t * p; seg(last, q, &mut self.rules); last = q }
                PathEl::QuadTo(_, p) | PathEl::CurveTo(_, _, p) => last = t * p,
                PathEl::ClosePath => { seg(last, start, &mut self.rules); last = start }
            }
        }
    }
}

impl Collect<'_> {
    fn glyph(&mut self, text: &str, t: Affine, advance: f64, vertical: bool) {
        if text.chars().all(|c| c.is_control()) { return }
        let origin = t * Point::ORIGIN;
        let em = ((t * Point::new(0., 1000.)) - origin).length();
        if !(em.is_finite() && em > 0. && em < 1e5) { return }
        let side = t * Point::new(advance, 0.) - origin;
        // Vertical writing: the pen moves down the glyph's em box, not along its width.
        let pen = if vertical { (t * Point::new(0., -1000.)) - origin } else { side };
        let dir = if pen.length() > 1e-6 { pen.normalize() } else { Vec2::new(1., 0.) };
        let quad = [Point::new(0., -200.), Point::new(advance, -200.), Point::new(advance, 800.), Point::new(0., 800.)].map(|p| t * p);
        // Fake bold, shadows: the same text again where it already is.
        let cell = em * 0.05;
        let (cx, cy) = ((origin.x / cell).round() as i64, (origin.y / cell).round() as i64);
        if (-1..=1).any(|dx| (-1..=1).any(|dy| self.seen.contains(&(text.to_string(), cx + dx, cy + dy)))) { return }
        self.seen.insert((text.to_string(), cx, cy));
        let chars: Vec<char> = text.chars().map(plain).flat_map(|c| ligature(c).map_or_else(|| vec![c], |l| l.chars().collect())).collect();
        let n = chars.len().max(1) as f64;
        for (k, c) in chars.iter().enumerate() {
            let (a, b) = (k as f64 / n, (k + 1) as f64 / n);
            let lerp = |p: Point, q: Point, f: f64| p + (q - p) * f;
            let q = [lerp(quad[0], quad[1], a), lerp(quad[0], quad[1], b), lerp(quad[3], quad[2], b), lerp(quad[3], quad[2], a)];
            let o = if vertical { origin + pen * a } else { lerp(origin, origin + side, a) };
            self.glyphs.push(Raw { text: c.to_string(), quad: q, origin: o, dir, em, advance: pen.length() / n, vertical });
        }
    }
}

impl<'a> Device<'a> for Collect<'_> {
    fn draw_path(&mut self, path: &BezPath, props: DrawProps<'a>, mode: &DrawMode) {
        if self.guard.step() && !matches!(mode, DrawMode::Invisible) { self.rules(path, props.transform) }
    }
    fn push_clip_path(&mut self, _: &ClipPath) {}
    fn push_transparency_group(&mut self, _: f32, _: Option<SoftMask<'a>>, _: BlendMode, _: bool, _: bool) {}
    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, 'a>, props: DrawProps<'a>, _: &DrawMode) {
        if !self.guard.step() { return }
        let vertical = matches!(run.writing_mode(), WritingMode::Vertical);
        for g in run.glyphs() {
            let Some(u) = g.as_unicode() else { continue };
            let advance = match &**g {
                hayro_interpret::font::Glyph::Outline(o) => o.advance_width(),
                hayro_interpret::font::Glyph::Type3(t) => t.advance_width(),
            }.filter(|a| a.is_finite() && *a > 0.).unwrap_or(500.) as f64;
            let s = match u { hayro_interpret::hayro_cmap::BfString::Char(c) => c.to_string(), hayro_interpret::hayro_cmap::BfString::String(s) => s };
            self.glyph(&s, props.transform * g.transform(), advance, vertical);
        }
    }
    fn draw_image(&mut self, _: Image<'a, '_>, _: ImageDrawProps<'a>) {}
    fn pop_clip(&mut self) {}
    fn pop_transparency_group(&mut self) {}
}

/// Marks as vertical writing the runs of three or more CJK glyphs, set with a horizontal font, that
/// each sit an em or so below the one drawn before (browsers lay out `writing-mode: vertical-rl`
/// this way).
fn stacked(g: &mut [Raw]) {
    let below = |a: &Raw, b: &Raw| {
        let d = b.origin - a.origin;
        !a.vertical && a.dir.x > 0.999 && b.dir.x > 0.999 && d.x.abs() < a.em * 0.25 && d.y > a.em * 0.7 && d.y < a.em * 1.8
            && a.text.chars().all(cjk) && b.text.chars().all(cjk)
    };
    let mut i = 0;
    while i < g.len() {
        let mut j = i;
        while j + 1 < g.len() && below(&g[j], &g[j + 1]) { j += 1 }
        if j >= i + 2 {
            for k in i..=j {
                let pitch = if k < j { g[k + 1].origin.y - g[k].origin.y } else { g[k].em };
                g[k].dir = Vec2::new(0., 1.);
                g[k].vertical = true;
                g[k].advance = pitch.min(g[k].em);
                // The pen moves down from the glyph's top: its origin is its top-left corner.
                let b = g[k].bbox();
                g[k].origin = Point::new(b.x0, b.y0);
            }
        }
        i = j + 1;
    }
}

/// A piece of a line: glyphs on one baseline, sorted along it, up to a gutter.
struct Line { glyphs: Vec<usize>, bbox: kurbo::Rect, em: f64, vertical: bool, dir: Vec2, band: usize }

/// Groups `g` into lines (step 2 of the module docs).
fn lines(g: &[Raw]) -> Vec<Line> {
    // Directions to the nearest degree.
    let mut groups: Vec<(Vec2, Vec<usize>)> = Vec::new();
    for (i, r) in g.iter().enumerate() {
        match groups.iter_mut().find(|(d, _)| d.dot(r.dir) > 0.9998) {
            Some((_, v)) => v.push(i),
            None => groups.push((r.dir, vec![i])),
        }
    }
    let mut out = Vec::new();
    for (d, mut idx) in groups {
        // Across the baseline: for horizontal text, how far down the page.
        let across = Vec2::new(-d.y, d.x);
        let v = |i: usize| g[i].origin.to_vec2().dot(across);
        idx.sort_by(|a, b| v(*a).total_cmp(&v(*b)));
        let mut bands: Vec<Vec<usize>> = Vec::new();
        let mut mean = 0.;
        for i in idx {
            match bands.last_mut() {
                Some(b) if (v(i) - mean).abs() <= g[i].em.max(g[b[0]].em) * 0.4 => { b.push(i); mean += (v(i) - mean) / b.len() as f64 }
                _ => { bands.push(vec![i]); mean = v(i) }
            }
        }
        for b in &mut bands { b.sort_by(|x, y| g[*x].along(d).total_cmp(&g[*y].along(d))) }
        // Each band's gaps of 0.8 em or more between inked glyphs (spaces don't count): where the
        // ink ends, where it starts again, and the glyph after the gap.
        let ink = |i: usize| !g[i].text.chars().all(char::is_whitespace);
        let gaps: Vec<Vec<(f64, f64, usize)>> = bands.iter().map(|b| {
            let mut out = Vec::new();
            let mut last: Option<usize> = None;
            for (k, &i) in b.iter().enumerate() {
                if !ink(i) { continue }
                if let Some(p) = last {
                    let (a, z) = (g[p].along(d) + g[p].advance, g[i].along(d));
                    if z - a >= 0.8 * g[i].em.max(g[p].em) { out.push((a, z, k)) }
                }
                last = Some(i);
            }
            out
        }).collect();
        let place: Vec<f64> = bands.iter().map(|b| v(b[0])).collect();
        let at = |j: usize| place[j];
        for (j, b) in bands.into_iter().enumerate() {
            let band = out.len();
            let em = g[b[0]].em;
            // A gap is a gutter when it is very wide, or when one of the three lines above or below
            // has one in the same place (columns side by side need not share baselines).
            let gutter = |(a, z, _): &(f64, f64, usize)| z - a > 3. * em || (j.saturating_sub(3)..(j + 4).min(gaps.len())).any(|n| {
                n != j && (at(n) - at(j)).abs() < 4. * em && gaps[n].iter().any(|(a2, z2, _)| z.min(*z2) - a.max(*a2) >= 0.5 * em)
            });
            let cuts: Vec<usize> = gaps[j].iter().filter(|x| gutter(x)).map(|x| x.2).collect();
            let mut cur: Vec<usize> = Vec::new();
            let flush = |cur: &mut Vec<usize>, out: &mut Vec<Line>, band: usize| {
                if cur.is_empty() { return }
                let bbox = cur.iter().skip(1).fold(g[cur[0]].bbox(), |r, i| r.union(g[*i].bbox()));
                let mut ems: Vec<f64> = cur.iter().map(|i| g[*i].em).collect();
                ems.sort_by(f64::total_cmp);
                let vertical = g[cur[0]].vertical;
                out.push(Line { glyphs: std::mem::take(cur), bbox, em: ems[ems.len() / 2], vertical, dir: d, band });
            };
            for (k, i) in b.into_iter().enumerate() {
                if cuts.contains(&k) {
                    // The spaces before the gap stay with the piece before it.
                    flush(&mut cur, &mut out, band);
                }
                cur.push(i);
            }
            flush(&mut cur, &mut out, band);
        }
    }
    out
}

/// Gaps of at least `min` in the projections of `boxes` onto one axis (`lo`, `hi` pick it), as
/// (start, end) intervals, and the projection's extent.
fn gaps(boxes: &[kurbo::Rect], lo: fn(&kurbo::Rect) -> f64, hi: fn(&kurbo::Rect) -> f64, min: f64) -> Vec<(f64, f64)> {
    let mut iv: Vec<(f64, f64)> = boxes.iter().map(|b| (lo(b), hi(b))).collect();
    iv.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out = Vec::new();
    let mut end = f64::MIN;
    for (s, e) in iv {
        if end != f64::MIN && s - end >= min { out.push((end, s)) }
        end = end.max(e);
    }
    out
}

/// The lines `idx` in reading order (step 3 of the module docs).
fn order(lines: &[Line], rules: &[Rule], idx: Vec<usize>, depth: usize, out: &mut Vec<usize>) {
    if idx.len() <= 1 || depth > 64 { out.extend(idx); return }
    let boxes: Vec<kurbo::Rect> = idx.iter().map(|i| lines[*i].bbox).collect();
    let mut ems: Vec<f64> = idx.iter().map(|i| lines[*i].em).collect();
    ems.sort_by(f64::total_cmp);
    let em = ems[ems.len() / 2];
    let vertical = idx.iter().filter(|i| lines[**i].vertical).count() * 2 > idx.len();
    let x = (|b: &kurbo::Rect| b.x0) as fn(&kurbo::Rect) -> f64;
    let x1 = (|b: &kurbo::Rect| b.x1) as fn(&kurbo::Rect) -> f64;
    let y = (|b: &kurbo::Rect| b.y0) as fn(&kurbo::Rect) -> f64;
    let y1 = (|b: &kurbo::Rect| b.y1) as fn(&kurbo::Rect) -> f64;
    let (width, height) = {
        let all = boxes.iter().skip(1).fold(boxes[0], |r, b| r.union(*b));
        (all.width(), all.height())
    };
    // Columns: a gutter of an em or more down the whole block, each side at least 6 em wide (a
    // narrower one is a table's cell or a margin note: read across). Vertical writing: every gap
    // between its columns, read right to left.
    let split = |cuts: &[(f64, f64)], key: fn(&kurbo::Rect) -> f64, rev: bool| -> Vec<Vec<usize>> {
        let mut parts: Vec<Vec<usize>> = vec![Vec::new(); cuts.len() + 1];
        for (k, i) in idx.iter().enumerate() {
            let c = cuts.iter().filter(|(s, _)| key(&boxes[k]) >= *s).count();
            parts[c].push(*i);
        }
        if rev { parts.reverse() }
        parts.into_iter().filter(|p| !p.is_empty()).collect()
    };
    if vertical {
        let rows = gaps(&boxes, y, y1, em);
        if !rows.is_empty() && height > 0. {
            for p in split(&rows, y, false) { order(lines, rules, p, depth + 1, out) }
            return;
        }
        let cols = gaps(&boxes, x, x1, 0.);
        if !cols.is_empty() {
            for p in split(&cols, x, true) { order(lines, rules, p, depth + 1, out) }
            return;
        }
    } else {
        let cols: Vec<(f64, f64)> = gaps(&boxes, x, x1, em);
        // ...and side by side: at least two bands have text on both sides of each gutter (not a heading
        // and a paragraph on the left, a picture's caption on the right, one after the other).
        let wide = |cuts: &[(f64, f64)]| {
            let parts = split(cuts, x, false);
            let bands = split(&gaps(&boxes, y, y1, 0.), y, false);
            let sided = |(s, e): &(f64, f64)| bands.iter().filter(|b| {
                let bx = || b.iter().map(|i| lines[*i].bbox);
                bx().any(|r| r.x1 <= *s + em * 0.25) && bx().any(|r| r.x0 >= *e - em * 0.25)
            }).count() >= 2;
            parts.len() > 1 && cuts.iter().all(sided) && parts.iter().all(|p| {
                let b = p.iter().map(|i| lines[*i].bbox).reduce(|a, b| a.union(b)).unwrap_or_default();
                b.width() >= 6. * em
            })
        };
        // A table: rules across the gutters `cuts` between its rows (across one of them at least, for
        // a merged cell, which goes in the row its middle is in). Read a row at a time, each cell
        // whole, left to right.
        let table = |ls: &[usize], cuts: &[(f64, f64)]| -> Option<Vec<Vec<usize>>> {
            let (top, bottom) = ls.iter().map(|i| lines[*i].bbox).fold((f64::MAX, f64::MIN), |(t, b), r| (t.min(r.y0), b.max(r.y1)));
            let mut ys: Vec<f64> = rules.iter().filter(|u| u.y > top && u.y < bottom && cuts.iter().any(|(s, e)| u.x0 <= s + em * 0.5 && u.x1 >= e - em * 0.5)).map(|u| u.y).collect();
            ys.sort_by(f64::total_cmp);
            ys.dedup_by(|a, b| (*a - *b).abs() < em * 0.5);
            if ys.is_empty() { return None }
            let mut cells: Vec<Vec<usize>> = vec![Vec::new(); (ys.len() + 1) * (cuts.len() + 1)];
            for i in ls {
                let b = lines[*i].bbox;
                let row = ys.iter().filter(|y| b.center().y > **y).count();
                let col = cuts.iter().filter(|(s, _)| b.x0 >= *s).count();
                cells[row * (cuts.len() + 1) + col].push(*i);
            }
            Some(cells.into_iter().filter(|c| !c.is_empty()).collect())
        };
        let rows = gaps(&boxes, y, y1, 0.);
        let widest = |g: &[(f64, f64)]| g.iter().map(|(s, e)| e - s).fold(0., f64::max);
        let (gutter, row) = (if wide(&cols) { widest(&cols) } else { 0. }, widest(&rows));
        // A gap between rows wider than any gutter (a footer, a figure across the page) comes
        // first: what is above it is read before what is below.
        if row > gutter && row > 2. * em {
            let big: Vec<(f64, f64)> = rows.iter().copied().filter(|(s, e)| e - s > gutter.max(2. * em)).collect();
            for p in split(&big, y, false) { order(lines, rules, p, depth + 1, out) }
            return;
        }
        if gutter > 0. {
            for p in table(&idx, &cols).unwrap_or_else(|| split(&cols, x, false)) { order(lines, rules, p, depth + 1, out) }
            return;
        }
        // Bands of lines, top to bottom. Columns that don't span the whole block (under a title, over
        // a paragraph across the page, balanced so one starts higher): a run of bands whose free
        // space shares a gutter is read a column at a time, once two of its bands have text on both
        // sides of it; a band with nothing on one side (a column's last lines) goes on with the run.
        if !rows.is_empty() && width > 0. {
            let all = boxes.iter().skip(1).fold(boxes[0], |r, b| r.union(*b));
            let min = 0.8 * em;
            // A band's free intervals across the block, and which of them have text on both sides.
            let free = |b: &[usize]| -> Vec<(f64, f64, bool)> {
                if b.iter().any(|i| lines[*i].vertical) { return Vec::new() }
                let mut bx: Vec<kurbo::Rect> = b.iter().map(|i| lines[*i].bbox).collect();
                bx.sort_by(|a, b| a.x0.total_cmp(&b.x0));
                let (mut out, mut end) = (Vec::new(), all.x0);
                for r in &bx {
                    if r.x0 - end >= min { out.push((end, r.x0, end > all.x0)) }
                    end = end.max(r.x1);
                }
                if all.x1 - end >= min { out.push((end, all.x1, false)) }
                out
            };
            struct Run { lines: Vec<usize>, common: Vec<(f64, f64)>, sided: usize }
            let mut runs: Vec<Run> = Vec::new();
            for b in split(&rows, y, false) {
                let f = free(&b);
                let both = |c: &[(f64, f64)]| c.iter().any(|(s, e)| f.iter().any(|(a, z, two)| *two && z.min(*e) - a.max(*s) >= min));
                if let Some(r) = runs.last_mut().filter(|r| !r.common.is_empty()) {
                    let common: Vec<(f64, f64)> = r.common.iter().flat_map(|(s, e)| f.iter().filter_map(move |(a, z, _)| { let (p, q) = (s.max(*a), e.min(*z)); (q - p >= min).then_some((p, q)) })).collect();
                    if !common.is_empty() {
                        r.sided += both(&common) as usize;
                        r.lines.extend(b);
                        r.common = common;
                        continue;
                    }
                }
                let common: Vec<(f64, f64)> = f.iter().map(|(a, z, _)| (*a, *z)).collect();
                runs.push(Run { sided: both(&common) as usize, lines: b, common });
            }
            let columns = |r: &Run| -> Option<Vec<Vec<usize>>> {
                if r.sided == 0 { return None }
                let (lo, hi) = r.lines.iter().map(|i| lines[*i].bbox).fold((f64::MAX, f64::MIN), |(l, h), b| (l.min(b.x0), h.max(b.x1)));
                let cuts: Vec<(f64, f64)> = r.common.iter().copied().filter(|(s, e)| *s > lo && *e < hi).collect();
                if cuts.is_empty() { return None }
                let mut parts: Vec<Vec<usize>> = vec![Vec::new(); cuts.len() + 1];
                for i in &r.lines { parts[cuts.iter().filter(|(s, _)| lines[*i].bbox.x0 >= *s).count()].push(*i) }
                let parts: Vec<Vec<usize>> = parts.into_iter().filter(|p| !p.is_empty()).collect();
                if parts.len() < 2 { return None }
                // Framed by rules across its gutters (a table's row, cells of any width): its cells.
                let (top, bottom) = r.lines.iter().map(|i| lines[*i].bbox).fold((f64::MAX, f64::MIN), |(t, b), r| (t.min(r.y0), b.max(r.y1)));
                let framed = rules.iter().any(|u| u.y > top - 2. * em && u.y < bottom + 2. * em && cuts.iter().all(|(s, e)| u.x0 <= s + em * 0.5 && u.x1 >= e - em * 0.5));
                // Otherwise two bands side by side at least, each column 6 em or wider (narrower is a
                // table without rules: read across).
                let wide = parts.iter().all(|p| p.iter().map(|i| lines[*i].bbox).reduce(|a, b| a.union(b)).is_some_and(|b| b.width() >= 6. * em));
                if !framed && (r.sided < 2 || !wide) { return None }
                Some(table(&r.lines, &cuts).unwrap_or(parts))
            };
            if runs.len() > 1 || runs.first().is_some_and(|r| columns(r).is_some()) {
                for r in runs {
                    match columns(&r) {
                        Some(parts) => for p in parts { order(lines, rules, p, depth + 1, out) },
                        None if r.lines.len() < idx.len() => order(lines, rules, r.lines, depth + 1, out),
                        None => { let mut l = r.lines; l.sort_by(|a, b| (lines[*a].bbox.y0, lines[*a].bbox.x0).partial_cmp(&(lines[*b].bbox.y0, lines[*b].bbox.x0)).unwrap_or(std::cmp::Ordering::Equal)); out.extend(l) }
                    }
                }
                return;
            }
            // One band with a gutter (a single row of a table): read across.
        }
    }
    let mut idx = idx;
    let key = |i: &usize| { let b = lines[*i].bbox; if vertical { (-b.x1, b.y0) } else { (b.y0, b.x0) } };
    idx.sort_by(|a, b| key(a).partial_cmp(&key(b)).unwrap_or(std::cmp::Ordering::Equal));
    out.extend(idx);
}

pub(crate) fn extract(page: &Page<'_>, g: &Geometry, settings: &InterpreterSettings, guard: &Guard) -> TextPage {
    let (w, h) = g.size;
    let cache = InterpreterCache::new();
    let mut ctx = Context::new(g.to_view, kurbo::Rect::new(0., 0., w, h), &cache, page.xref(), settings.clone());
    let mut dev = Collect { guard, glyphs: Vec::new(), seen: Default::default(), rules: Vec::new() };
    hayro_interpret::interpret_page(page, &mut ctx, &mut dev);
    let (mut raw, mut rules) = (dev.glyphs, dev.rules);
    // Cells' borders are drawn a cell at a time: one rule where they meet end to end.
    rules.sort_by(|a, b| (a.y, a.x0).partial_cmp(&(b.y, b.x0)).unwrap_or(std::cmp::Ordering::Equal));
    let mut merged: Vec<Rule> = Vec::new();
    for r in rules {
        match merged.last_mut() {
            Some(m) if (m.y - r.y).abs() < 0.75 && r.x0 <= m.x1 + 1.5 => m.x1 = m.x1.max(r.x1),
            _ => merged.push(r),
        }
    }
    let rules = merged;
    stacked(&mut raw);
    let lines = lines(&raw);
    let mut seq = Vec::new();
    order(&lines, &rules, (0..lines.len()).collect(), 0, &mut seq);

    let mut page = TextPage::default();
    let mut n = 0;
    let mut last: Option<&Line> = None;
    for li in &seq {
        let line = &lines[*li];
        if let Some(l) = last {
            let (a, b) = (&raw[*l.glyphs.last().unwrap()], &raw[line.glyphs[0]]);
            if l.band == line.band && b.along(line.dir) > a.along(line.dir) {
                if !page.text.ends_with(' ') { page.text.push(' ') }
            } else {
                trim(&mut page);
                if !page.text.is_empty() && !page.text.ends_with('\n') { page.text.push('\n') }
                n += 1;
            }
        }
        last = Some(line);
        let mut prev: Option<&Raw> = None;
        for (k, i) in line.glyphs.iter().enumerate() {
            let r = &raw[*i];
            // A space the next glyph starts inside takes no room: an invisible glyph mapped to a
            // space (Chrome writes its soft hyphens so).
            if r.text == " " && line.glyphs.get(k + 1).is_some_and(|n| raw[*n].along(line.dir) < r.along(line.dir) + r.advance * 0.5) { continue }
            if let Some(p) = prev {
                let gap = r.along(line.dir) - (p.along(line.dir) + p.advance);
                let both_cjk = p.text.chars().all(cjk) && r.text.chars().all(cjk);
                let wide = gap > line.em.max(r.em) * if both_cjk { 1.0 } else { 0.25 };
                if wide && !page.text.ends_with(' ') && !r.text.starts_with(' ') { page.text.push(' ') }
            }
            let start = page.text.len() as u32;
            page.text.push_str(&r.text);
            page.glyphs.push(Glyph { start, end: page.text.len() as u32, rect: Rect::of(r.bbox()), line: n as u32 });
            prev = Some(r);
        }
    }
    trim(&mut page);
    page
}

/// Drops the spaces at the end of the text (a line drawn with its trailing blanks, as plain-text
/// printing does) and the glyphs that were them; a line that was only spaces goes with them.
fn trim(page: &mut TextPage) {
    let keep = page.text.trim_end_matches([' ', '\u{a0}', '\u{3000}', '\n']).len();
    if keep == page.text.len() { return }
    page.text.truncate(keep);
    while page.glyphs.last().is_some_and(|g| g.start as usize >= keep) { page.glyphs.pop(); }
}
