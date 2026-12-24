"""port.py HAYRO_SRC: remakes crates/pdf/src/raster/ from hayro's src/ (the crates.io package, e.g.
~/.cargo/registry/src/*/hayro-0.10.0/src). The other files are copied with a header line and their
`crate::` imports pointed at the module; lib.rs becomes mod.rs with Quiet's changes, each an exact
replacement that fails loudly when upstream has moved. After a new hayro release: bump the version
below, run this, build, and look over what changed upstream in the device (`impl Device`) and in
`render_into`."""
import sys, re
from pathlib import Path
VERSION = "0.10.0"
src = Path(sys.argv[1]); out = Path(__file__).resolve().parent / "src" / "raster"
for f in ["clip", "glyph", "glyph_cache", "image", "mask", "paint", "path", "tiling"]:
    t = (src / f"{f}.rs").read_text()
    t = re.sub(r"^use crate::", "use super::", t, count=1, flags=re.M)
    (out / f"{f}.rs").write_text(f"// Ported from hayro {VERSION} (src/{f}.rs), Copyright (c) The Hayro Authors, MIT or Apache-2.0; see mod.rs.\n" + t)
s = (src / "lib.rs").read_text()
def rep(a, b, count=1):
    global s
    assert a in s, a[:80]
    s = s.replace(a, b, count)
def cut(start, end):
    """Removes from `start` up to (not including) `end`."""
    global s
    i = s.index(start); j = s.index(end, i)
    s = s[:i] + s[j:]

header = f"""// Ported from hayro {VERSION} (crates.io `hayro`, src/lib.rs), Copyright (c) The Hayro Authors, MIT or
// Apache-2.0 (LICENSE-MIT here; THIRD_PARTY.md). Made by crates/pdf/port.py: upstream's text as it
// is, Quiet's changes marked `quiet:`. hayro has no hook for a budget or for cancelling, and its
// renderer is crate-private, so the device itself is where every drawing call is charged to a
// `Guard` (draw budget, outline, deadline, cancel, child canvases, images over a pixel cap).
// `render_into` takes the crop box the caller worked out (`crate::geometry`; hayro takes A4 for a
// missing MediaBox). `render`, `render_pdf` and `PixmapSettings` are left out:
// `crate::Document::render` is the way in.

"""
s = header + s
# Inner attributes that only make sense at a crate root.
rep("#![forbid(unsafe_code)]\n#![deny(missing_docs)]\n", "#![forbid(unsafe_code)]\n")
rep("pub use hayro_interpret;\npub use hayro_interpret::hayro_syntax;\npub use kurbo;\npub use vello_cpu;\n", "")
rep("use hayro_interpret::hayro_syntax::Pdf;\n", "")
rep("use std::ops::RangeInclusive;\n", "")
rep("use hayro_interpret::util::{RectExt, TransformExt};\n", "")
rep("use vello_cpu::color::palette::css::{TRANSPARENT, WHITE};\nuse vello_cpu::color::{AlphaColor, Srgb};\n", "")
rep("use vello_cpu::{Mask, Pixmap, RenderContext, peniko};\n", "use vello_cpu::{Mask, RenderContext, peniko};\nuse crate::guard::Guard; // quiet\n")

rep("pub(crate) struct GlobalState {", "pub(crate) struct GlobalState<'g> {")
rep("    glyph_caching: bool,\n}\n\nimpl GlobalState {\n    pub(crate) fn new(cache: &RenderCache<'_>, settings: &RenderSettings) -> Self {",
    "    glyph_caching: bool,\n    // quiet: the budget every device call is charged to.\n    pub(crate) guard: &'g Guard,\n}\n\nimpl<'g> GlobalState<'g> {\n    pub(crate) fn new(cache: &RenderCache<'_>, settings: &RenderSettings, guard: &'g Guard) -> Self {")
rep("            glyph_caching: settings.glyph_caching,\n        }", "            glyph_caching: settings.glyph_caching,\n            guard,\n        }")
rep("    global: &'a GlobalState,\n", "    global: &'a GlobalState<'a>,\n")
rep("    pub(crate) in_type3_glyph: bool,\n}", """    pub(crate) in_type3_glyph: bool,
    // quiet: outline given to this canvas so far (`outline`). Counted a canvas at a time: a pattern
    // cell's or soft mask's canvas is its own, and a cell's is freed once it is drawn.
    ink: f64,
    // quiet: the outline of each clip pushed and not yet popped (a popped clip is freed, so it stops
    // counting: some writers clip around every object).
    clip_ink: Vec<f64>,
}""")
rep("            in_type3_glyph: false,\n        }", "            in_type3_glyph: false,\n            ink: 0.,\n            clip_ink: Vec::new(),\n        }")
rep("""    fn child_context(&self, width: u16, height: u16) -> RenderContext {
        let mut ctx =
            RenderContext::new_with(width, height, derive_settings(self.ctx.render_settings()));""",
"""    // quiet: charges the guard for the outline a path gives the rasteriser (twice for a stroke,
    // whose outline runs down both sides); nothing for one that misses the canvas. False once the
    // budget is spent.
    fn inked(&mut self, path: &BezPath, t: Affine, mode: &DrawMode) -> bool {
        use kurbo::Shape;
        let k = match mode { DrawMode::Fill(_) => 1., DrawMode::Stroke(_) | DrawMode::FillAndStroke(..) => 2., DrawMode::Invisible => 0. };
        if k == 0. || self.misses_target(t.transform_rect_bbox(path.bounding_box())) { return true }
        let px = k * outline(path, t, Rect::new(0.0, 0.0, self.ctx.width() as f64, self.ctx.height() as f64));
        self.ink += px;
        self.global.guard.inked(px);
        self.global.guard.ink(self.ink)
    }

    fn child_context(&self, width: u16, height: u16) -> RenderContext {
        // quiet: a pattern cell or stencil canvas is sized by the file: past the pixel cap the page
        // stops; vello panics on a canvas of no pixels.
        self.global.guard.canvas(width as u64 * height as u64);
        let (width, height) = (width.max(1), height.max(1));
        let mut ctx =
            RenderContext::new_with(width, height, derive_settings(self.ctx.render_settings()));""")

# The device: every call is a step; once tripped, drawing calls do nothing, clips and groups still
# push and pop so vello's stacks stay balanced.
rep("""impl<'a, 'r> Device<'a> for Renderer<'r> {
    fn draw_image(&mut self, image: hayro_interpret::Image<'a, '_>, props: ImageDrawProps<'a>) {
        Self::draw_pdf_image(self, image, props);""", """// quiet: each call is one step of the guard's budget; once it has tripped, drawing calls do nothing
// (where unwinding is off, as in the web build, the interpreter runs on to the end of the page).
// Clips and groups are still pushed and popped so vello's stacks stay balanced.
impl<'a, 'r> Device<'a> for Renderer<'r> {
    fn draw_image(&mut self, image: hayro_interpret::Image<'a, '_>, props: ImageDrawProps<'a>) {
        let s = match &image { hayro_interpret::Image::Stencil(s) => s.stream(), hayro_interpret::Image::Raster(r) => r.stream() }; // quiet
        if !self.global.guard.step() || !self.global.guard.image(image.width() as u64 * image.height() as u64, s) { return } // quiet
        Self::draw_pdf_image(self, image, props);""")
rep("""    fn push_clip_path(&mut self, clip_path: &ClipPath) {
        Self::push_clip_path(self, clip_path);""", """    fn push_clip_path(&mut self, clip_path: &ClipPath) {
        // quiet
        self.global.guard.step();
        let px = outline(&clip_path.path, Affine::IDENTITY, Rect::new(0.0, 0.0, self.ctx.width() as f64, self.ctx.height() as f64));
        self.ink += px;
        self.clip_ink.push(px);
        self.global.guard.ink(self.ink);
        Self::push_clip_path(self, clip_path);""")
rep("""    fn push_clip_rect(&mut self, rect: &Rect) {
        Self::push_clip_rect(self, rect);""", """    fn push_clip_rect(&mut self, rect: &Rect) {
        self.global.guard.step(); // quiet
        self.clip_ink.push(0.); // quiet
        Self::push_clip_rect(self, rect);""")
rep("""        Self::push_transparency_group(self, opacity, mask, blend_mode);""", """        self.global.guard.step(); // quiet
        self.global.guard.layer(self.ctx.width() as u64 * self.ctx.height() as u64); // quiet
        Self::push_transparency_group(self, opacity, mask, blend_mode);""")
rep("""    fn pop_clip(&mut self) {
        Self::pop_clip(self);""", """    fn pop_clip(&mut self) {
        self.ink -= self.clip_ink.pop().unwrap_or(0.); // quiet
        Self::pop_clip(self);""")
rep("""    fn draw_path(&mut self, path: &BezPath, props: DrawProps<'a>, draw_mode: &DrawMode) {
        Self::draw_path(self, path, props, draw_mode);""", """    fn draw_path(&mut self, path: &BezPath, props: DrawProps<'a>, draw_mode: &DrawMode) {
        if !self.global.guard.step() || !self.inked(path, props.transform, draw_mode) { return } // quiet
        Self::draw_path(self, path, props, draw_mode);""")
rep("""    fn draw_rect(&mut self, rect: &Rect, props: DrawProps<'a>, draw_mode: &DrawMode) {
        Self::draw_rect(self, rect, props, draw_mode);""", """    fn draw_rect(&mut self, rect: &Rect, props: DrawProps<'a>, draw_mode: &DrawMode) {
        if !self.global.guard.step() || !self.inked(&kurbo::Shape::to_path(rect, 0.1), props.transform, draw_mode) { return } // quiet
        Self::draw_rect(self, rect, props, draw_mode);""")
rep("""    ) {
        Self::draw_glyph_run(self, glyph_run, props, draw_mode);""", """    ) {
        if !self.global.guard.step() { return } // quiet
        Self::draw_glyph_run(self, glyph_run, props, draw_mode);""")

# quiet: what the caller doesn't use.
cut("/// Settings for the output pixmap.", "/// Render a page into the given [`RenderContext`]")
rep("""/// Render a page into the given [`RenderContext`] with the given transform.
pub fn render_into<'a>(
    page: &'a Page<'a>,
    cache: &RenderCache<'a>,
    interpreter_settings: &InterpreterSettings,
    render_settings: &RenderSettings,
    ctx: &mut RenderContext,
    transform: Affine,
) {""", """/// Render a page into the given [`RenderContext`] with the given transform.
// quiet: clipped to `crop` (user space), charged to `guard`.
pub(crate) fn render_into<'a>(
    page: &'a Page<'a>,
    crop: Rect,
    cache: &RenderCache<'a>,
    interpreter_settings: &InterpreterSettings,
    render_settings: &RenderSettings,
    guard: &Guard,
    ctx: &mut RenderContext,
    transform: Affine,
) {""")
rep("    let global = GlobalState::new(cache, render_settings);\n", "    let global = GlobalState::new(cache, render_settings, guard);\n")
rep("    let crop_box = page.intersected_crop_box().to_kurbo();\n", "    let crop_box = crop; // quiet\n")
cut("#[doc(hidden)]\npub fn render_pdf(", "pub(crate) fn derive_settings(")
s = s.rstrip("\n") + """

/// quiet: a path's length in device pixels inside `canvas`, measured along its control polygon
/// (never shorter than the curve). vello keeps coverage for every few pixels of outline on the
/// canvas until the page is finished, so this is what its memory grows with: 2 million long
/// strokes (the test file evil-manyops) took it to 2.8 GB. What runs off the canvas costs nothing
/// there and isn't counted (a line to a far-away point is common in real files).
fn outline(path: &BezPath, t: Affine, canvas: Rect) -> f64 {
    use kurbo::{PathEl, Point};
    let c = canvas.inflate(4., 4.);
    let mut len = 0.;
    let mut seg = |a: Point, b: Point| len += clipped(a, b, c);
    let (mut last, mut start) = (Point::ORIGIN, Point::ORIGIN);
    for el in path.elements() {
        match *el {
            PathEl::MoveTo(p) => { last = t * p; start = last }
            PathEl::LineTo(p) => { let q = t * p; seg(last, q); last = q }
            PathEl::QuadTo(a, p) => { let (a, q) = (t * a, t * p); seg(last, a); seg(a, q); last = q }
            PathEl::CurveTo(a, b, p) => { let (a, b, q) = (t * a, t * b, t * p); seg(last, a); seg(a, b); seg(b, q); last = q }
            PathEl::ClosePath => { seg(last, start); last = start }
        }
    }
    if len.is_finite() { len } else { f64::MAX }
}

/// quiet: the length of the segment a–b inside `r` (Liang–Barsky).
fn clipped(a: kurbo::Point, b: kurbo::Point, r: Rect) -> f64 {
    let d = b - a;
    let (mut t0, mut t1) = (0f64, 1f64);
    for (p, q) in [(-d.x, a.x - r.x0), (d.x, r.x1 - a.x), (-d.y, a.y - r.y0), (d.y, r.y1 - a.y)] {
        if p == 0. { if q < 0. { return 0. } continue }
        let t = q / p;
        if p < 0. { t0 = t0.max(t) } else { t1 = t1.min(t) }
        if t0 > t1 { return 0. }
    }
    (t1 - t0) * d.hypot()
}
"""
(out / "mod.rs").write_text(s)
