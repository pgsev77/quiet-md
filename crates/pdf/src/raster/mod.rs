// Ported from hayro 0.10.0 (crates.io `hayro`, src/), Copyright (c) The Hayro Authors, MIT or
// Apache-2.0 (LICENSE-MIT here; THIRD_PARTY.md, Ported source). hayro's CPU renderer: a
// `hayro_interpret::Device` drawing into a vello_cpu context. Quiet's changes, all in this file and
// marked `quiet:` where they touch the other files: every device call goes through a `Guard` (draw
// budget, deadline, cancel, child canvases and images over a pixel cap), and the page is clipped to
// the crop box the caller worked out (`crate::geometry`), not hayro's (A4 for a missing MediaBox).
// The public `render`, `render_pdf` and settings structs are gone: `crate::render` is the way in.

use fearless_simd::Level;
use glyph_cache::GlyphCache;
use hayro_interpret::font::{GlyphRun, HintingCache};
use hayro_interpret::hayro_syntax::page::Page;
use hayro_interpret::{BlendMode, Context, DrawMode, DrawProps, ImageDrawProps, SoftMask};
use hayro_interpret::{ClipPath, Device, FillRule, InterpreterCache, InterpreterSettings, interpret_page};
use kurbo::{Affine, BezPath, Rect};
use pic_scale::Scaler;
use rustc_hash::FxHashMap;
use std::cell::RefCell;
use std::rc::Rc;
use vello_cpu::peniko::{Compose, Fill, Mix};
use vello_cpu::{Mask, RenderContext, peniko};

use crate::guard::Guard;

mod clip;
mod glyph;
mod glyph_cache;
mod image;
mod mask;
mod paint;
mod path;
mod tiling;

type OutlineCache = FxHashMap<(u128, u32), Option<Rc<BezPath>>>;

pub(crate) struct GlobalState<'g> {
    level: Level,
    outline_cache: Rc<RefCell<OutlineCache>>,
    glyph_cache: Rc<RefCell<GlyphCache>>,
    hinting_cache: HintingCache,
    scaler: Scaler,
    force_image_interpolation: bool,
    aliasing_threshold: Option<u8>,
    hinting: bool,
    glyph_caching: bool,
    pub(crate) guard: &'g Guard,
}

impl<'g> GlobalState<'g> {
    fn new(cache: &RenderCache<'_>, guard: &'g Guard) -> Self {
        Self {
            level: Level::new(),
            outline_cache: cache.outline_cache.clone(),
            glyph_cache: cache.glyph_cache.clone(),
            hinting_cache: cache.hinting_cache.clone(),
            scaler: Scaler::new(image::RESAMPLING_FUNCTION),
            force_image_interpolation: false,
            aliasing_threshold: None,
            hinting: true,
            glyph_caching: true,
            guard,
        }
    }
}

pub(crate) struct Renderer<'a> {
    global: &'a GlobalState<'a>,
    pub(crate) ctx: &'a mut RenderContext,
    pub(crate) inside_pattern: bool,
    pub(crate) soft_mask_cache: FxHashMap<u128, Mask>,
    pub(crate) in_type3_glyph: bool,
    /// quiet: outline given to this canvas so far (`outline`). Counted a canvas at a time: a
    /// pattern cell's or soft mask's canvas is its own, and a cell's is freed once it is drawn.
    ink: f64,
    /// quiet: the outline of each clip pushed and not yet popped (a popped clip is freed, so it
    /// stops counting: some writers clip around every object).
    clip_ink: Vec<f64>,
}

impl<'r> Renderer<'r> {
    pub(crate) fn new(ctx: &'r mut RenderContext, global: &'r GlobalState<'r>) -> Self {
        Self { global, ctx, inside_pattern: false, soft_mask_cache: FxHashMap::default(), in_type3_glyph: false, ink: 0., clip_ink: Vec::new() }
    }

    fn canvas(&self) -> Rect { Rect::new(0.0, 0.0, self.ctx.width() as f64, self.ctx.height() as f64) }

    fn misses_target(&self, bbox: Rect) -> bool { !bbox.overlaps(self.canvas()) }

    // quiet: a pattern cell or stencil canvas is sized by the file; one past the pixel cap stops the page.
    fn child_context(&self, width: u16, height: u16) -> RenderContext {
        self.global.guard.canvas(width as u64 * height as u64);
        let mut ctx = RenderContext::new_with(width.max(1), height.max(1), derive_settings(self.ctx.render_settings()));
        ctx.set_aliasing_threshold(self.global.aliasing_threshold);
        ctx
    }

    /// quiet: charges the guard for the outline a path gives the rasteriser (twice for a stroke,
    /// whose outline runs down both sides); nothing for one that misses the canvas. False once the
    /// budget is spent.
    fn inked(&mut self, path: &BezPath, t: Affine, mode: &DrawMode) -> bool {
        use kurbo::Shape;
        let k = match mode { DrawMode::Fill(_) => 1., DrawMode::Stroke(_) | DrawMode::FillAndStroke(..) => 2., DrawMode::Invisible => 0. };
        if k == 0. || self.misses_target(t.transform_rect_bbox(path.bounding_box())) { return true }
        let px = k * outline(path, t, self.canvas());
        self.ink += px;
        self.global.guard.inked(px);
        self.global.guard.ink(self.ink)
    }

    fn apply_draw_props(&mut self, props: &DrawProps<'_>) {
        self.ctx.set_transform(props.transform);
        self.apply_soft_mask(props.soft_mask.as_ref());
        self.ctx.set_blend_mode(convert_blend_mode(props.blend_mode));
    }

    fn apply_image_props(&mut self, props: &ImageDrawProps<'_>) {
        self.ctx.set_transform(props.transform);
        self.apply_soft_mask(props.soft_mask.as_ref());
        self.ctx.set_blend_mode(convert_blend_mode(props.blend_mode));
    }
}

// quiet: each call is one step of the guard's budget; once it has tripped, drawing calls do nothing
// (where unwinding is off, as in the web build, the interpreter runs on to the end of the page).
// Clips and groups are still pushed and popped so vello's stacks stay balanced.
impl<'a, 'r> Device<'a> for Renderer<'r> {
    fn draw_image(&mut self, image: hayro_interpret::Image<'a, '_>, props: ImageDrawProps<'a>) {
        if !self.global.guard.step() || !self.global.guard.image(image.width() as u64 * image.height() as u64) { return }
        Self::draw_pdf_image(self, image, props);
    }

    fn push_clip_path(&mut self, clip_path: &ClipPath) {
        self.global.guard.step();
        let px = outline(&clip_path.path, Affine::IDENTITY, self.canvas());
        self.ink += px;
        self.clip_ink.push(px);
        self.global.guard.ink(self.ink);
        Self::push_clip_path(self, clip_path);
    }

    fn push_clip_rect(&mut self, rect: &Rect) {
        self.global.guard.step();
        self.clip_ink.push(0.);
        Self::push_clip_rect(self, rect);
    }

    fn push_transparency_group(&mut self, opacity: f32, mask: Option<SoftMask<'a>>, blend_mode: BlendMode, _: bool, _: bool) {
        self.global.guard.step();
        Self::push_transparency_group(self, opacity, mask, blend_mode);
    }

    fn pop_clip(&mut self) {
        self.ink -= self.clip_ink.pop().unwrap_or(0.);
        Self::pop_clip(self);
    }

    fn pop_transparency_group(&mut self) {
        Self::pop_transparency_group(self);
    }

    fn draw_path(&mut self, path: &BezPath, props: DrawProps<'a>, draw_mode: &DrawMode) {
        if !self.global.guard.step() || !self.inked(path, props.transform, draw_mode) { return }
        Self::draw_path(self, path, props, draw_mode);
    }

    fn draw_rect(&mut self, rect: &Rect, props: DrawProps<'a>, draw_mode: &DrawMode) {
        if !self.global.guard.step() || !self.inked(&kurbo::Shape::to_path(rect, 0.1), props.transform, draw_mode) { return }
        Self::draw_rect(self, rect, props, draw_mode);
    }

    fn draw_glyph_run(&mut self, glyph_run: &GlyphRun<'_, 'a>, props: DrawProps<'a>, draw_mode: &DrawMode) {
        if !self.global.guard.step() { return }
        Self::draw_glyph_run(self, glyph_run, props, draw_mode);
    }
}

/// What rendering keeps between calls for one document: parsed fonts, glyph outlines and bitmaps.
#[derive(Default)]
pub(crate) struct RenderCache<'a> {
    pub(crate) interpreter_cache: InterpreterCache<'a>,
    pub(crate) outline_cache: Rc<RefCell<OutlineCache>>,
    pub(crate) glyph_cache: Rc<RefCell<GlyphCache>>,
    pub(crate) hinting_cache: HintingCache,
}

impl RenderCache<'_> {
    pub(crate) fn new() -> Self {
        Self {
            interpreter_cache: InterpreterCache::new(),
            outline_cache: Rc::new(RefCell::new(FxHashMap::default())),
            glyph_cache: Rc::new(RefCell::new(GlyphCache::default())),
            hinting_cache: HintingCache::new(),
        }
    }
}

/// Draws `page` into `ctx` with `transform` (user space to the context's pixels), clipped to `crop`
/// (user space). hayro's `render_into`, with the guard and the caller's crop box.
pub(crate) fn render_into<'a>(page: &'a Page<'a>, crop: Rect, cache: &RenderCache<'a>, settings: &InterpreterSettings,
    guard: &Guard, ctx: &mut RenderContext, transform: Affine) {
    let target = Rect::new(0.0, 0.0, ctx.width() as f64, ctx.height() as f64);
    let mut state = Context::new(transform, target, &cache.interpreter_cache, page.xref(), settings.clone());
    ctx.take_current_state();
    ctx.reset_mask();
    ctx.reset_filter_effect();
    ctx.set_aliasing_threshold(None);

    let global = GlobalState::new(cache, guard);
    let mut device = Renderer::new(ctx, &global);
    let [a, b, c, d, _, _] = transform.as_coeffs();
    let axis_aligned = (b == 0.0 && c == 0.0) || (a == 0.0 && d == 0.0);
    let mapped = transform.transform_rect_bbox(crop).inflate(1.0 / 256.0, 1.0 / 256.0);
    let clip = !axis_aligned || !mapped.contains_rect(target);
    if clip {
        device.ctx.set_transform(transform);
        device.ctx.push_clip_rect(&crop);
    }
    interpret_page(page, &mut state, &mut device);
    if clip { device.pop_clip() }
}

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

/// The length of the segment a–b inside `r` (Liang–Barsky).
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

pub(crate) fn derive_settings(settings: &vello_cpu::RenderSettings) -> vello_cpu::RenderSettings {
    vello_cpu::RenderSettings { num_threads: 0, ..*settings }
}

fn convert_fill_rule(fill_rule: FillRule) -> Fill {
    match fill_rule {
        FillRule::NonZero => Fill::NonZero,
        FillRule::EvenOdd => Fill::EvenOdd,
    }
}

fn convert_blend_mode(blend_mode: BlendMode) -> peniko::BlendMode {
    let mix = match blend_mode {
        BlendMode::Normal => Mix::Normal,
        BlendMode::Multiply => Mix::Multiply,
        BlendMode::Screen => Mix::Screen,
        BlendMode::Overlay => Mix::Overlay,
        BlendMode::Darken => Mix::Darken,
        BlendMode::Lighten => Mix::Lighten,
        BlendMode::ColorDodge => Mix::ColorDodge,
        BlendMode::ColorBurn => Mix::ColorBurn,
        BlendMode::HardLight => Mix::HardLight,
        BlendMode::SoftLight => Mix::SoftLight,
        BlendMode::Difference => Mix::Difference,
        BlendMode::Exclusion => Mix::Exclusion,
        BlendMode::Hue => Mix::Hue,
        BlendMode::Saturation => Mix::Saturation,
        BlendMode::Color => Mix::Color,
        BlendMode::Luminosity => Mix::Luminosity,
    };
    peniko::BlendMode::new(mix, Compose::SrcOver)
}
