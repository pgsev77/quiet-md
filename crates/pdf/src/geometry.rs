//! Where a page is: its crop box in user space, its rotation, and the transform from user space to
//! the page as shown (points, origin top left, y down), the space every rectangle this crate hands
//! out is in. Worked out here rather than taken from the engine, which puts a page with no MediaBox
//! on A4: Acrobat, macOS, pdf.js and PDFium use US Letter, and 27 of the 846 test files differ by it.

use hayro_interpret::hayro_syntax::object::{Dict, Rect as PdfRect};
use hayro_interpret::hayro_syntax::page::{Page, Rotation};
use kurbo::{Affine, Rect};

const LETTER: Rect = Rect { x0: 0., y0: 0., x1: 612., y1: 792. };

#[derive(Clone, Copy, Debug)]
pub(crate) struct Geometry {
    /// The visible box (crop box within the media box), user space.
    pub crop: Rect,
    /// Width and height as shown, after rotation, in points.
    pub size: (f64, f64),
    /// Clockwise rotation, 0, 90, 180 or 270.
    pub rotation: u16,
    /// User space → view space.
    pub to_view: Affine,
}

/// A key looked up on the page and then up its Parent chain (MediaBox and CropBox are inherited).
fn inherited(page: &Dict<'_>, key: &[u8]) -> Option<Rect> {
    let mut d = page.clone();
    for _ in 0..64 {
        if let Some(r) = d.get::<PdfRect>(key) { return Some(rect(r)) }
        d = d.get::<Dict<'_>>(b"Parent".as_slice())?;
    }
    None
}

fn rect(r: PdfRect) -> Rect {
    Rect::new(r.x0, r.y0, r.x1, r.y1).abs()
}

fn usable(r: Rect) -> bool {
    r.width() >= 1. && r.height() >= 1. && r.width().is_finite() && r.height().is_finite()
}

pub(crate) fn of(page: &Page<'_>) -> Geometry {
    let media = inherited(page.raw(), b"MediaBox").filter(|r| usable(*r)).unwrap_or(LETTER);
    let crop = inherited(page.raw(), b"CropBox").map(|c| c.intersect(media)).filter(|r| usable(*r)).unwrap_or(media);
    let rotation = match page.rotation() { Rotation::None => 0, Rotation::Horizontal => 90, Rotation::Flipped => 180, Rotation::FlippedHorizontal => 270 };
    let (w, h) = (crop.width(), crop.height());
    // User space has y up: flip it and move the crop box's corner to the origin, then turn.
    let upright = Affine::new([1., 0., 0., -1., -crop.x0, crop.y1]);
    let turn = match rotation {
        90 => Affine::new([0., 1., -1., 0., h, 0.]),
        180 => Affine::new([-1., 0., 0., -1., w, h]),
        270 => Affine::new([0., -1., 1., 0., 0., w]),
        _ => Affine::IDENTITY,
    };
    let size = if rotation % 180 == 90 { (h, w) } else { (w, h) };
    Geometry { crop, size, rotation, to_view: turn * upright }
}
