//! The kernel on files made for it (tests/support) and three made by macOS (tests/fixtures): sizes,
//! rotation and crop boxes, rendering by region, text and search, Chinese, outline, links,
//! annotations, passwords, broken and hostile files, the worker process, and the incremental write.

mod support;

use quiet_pdf::worker::{Client, WorkerLimits};
use quiet_pdf::*;
use std::time::{Duration, Instant};
use support::*;

fn open(b: Vec<u8>) -> Document { Document::open(b, None, &Options::default()).expect("opens") }
fn px(b: &Bitmap, x: u32, y: u32) -> [u8; 4] { let i = ((y * b.width + x) * 4) as usize; [b.rgba[i], b.rgba[i + 1], b.rgba[i + 2], b.rgba[i + 3]] }
fn blue(p: [u8; 4]) -> bool { p[2] > 200 && p[0] < 60 && p[1] < 60 }
fn near(a: f32, b: f32) -> bool { (a - b).abs() < 0.6 }
fn worker() -> &'static str { env!("CARGO_BIN_EXE_quiet-pdf-worker") }

#[test]
fn pages_rotation_and_crop() {
    let d = open(rotated());
    let sizes: Vec<_> = d.pages().iter().map(|p| (p.width, p.height, p.rotation)).collect();
    assert_eq!(sizes, [(595., 842., 0), (842., 595., 90), (595., 842., 180), (842., 595., 270), (495., 742., 0)]);
    // The bar runs up the page (user y 200–640 at x 287–307): up becomes right at 90°, left at 270°.
    let at = |page, x, y| { let b = d.render(&RenderRequest::page(page, 1.), None).unwrap(); blue(px(&b, x, y)) };
    assert!(at(0, 297, 400) && !at(0, 400, 297));
    assert!(at(1, 400, 297) && !at(1, 297, 400));
    assert!(at(2, 297, 400));
    assert!(at(3, 400, 297));
    assert!(at(4, 247, 400) && !at(4, 297, 400), "the crop box moves the bar 50pt left");
}

#[test]
fn missing_media_box_is_letter() {
    let objs = doc(&[(b"0 0 1 rg 0 0 612 792 re f", "")], "", vec![], "");
    let d = open(file(&objs, false));
    assert_eq!((d.pages()[0].width, d.pages()[0].height), (612., 792.));
    let b = d.render(&RenderRequest::page(0, 1.), None).unwrap();
    assert!(blue(px(&b, 605, 5)), "drawn out to Letter's width, not clipped to A4's 595");
}

#[test]
fn region_matches_the_whole_page() {
    let d = open(rotated());
    let whole = d.render(&RenderRequest::page(1, 2.), None).unwrap();
    let r = Region { x: 700, y: 520, width: 300, height: 160 };
    let part = d.render(&RenderRequest::page(1, 2.).region(r), None).unwrap();
    assert_eq!((part.width, part.height), (300, 160));
    let mut worst = 0;
    for y in 0..r.height { for x in 0..r.width {
        let (a, b) = (px(&part, x, y), px(&whole, x + r.x as u32, y + r.y as u32));
        worst = worst.max((0..4).map(|i| a[i].abs_diff(b[i])).max().unwrap_or(0));
    } }
    assert!(worst <= 2, "a region is the same pixels as that part of the page (worst {worst})");
    assert!((0..r.height).any(|y| blue(px(&part, 100, y))), "and the bar is in it");
    // 400% of an A4 page is 9.5 MP: whole, fine; a tile of it at 1600%, fine too.
    assert!(d.render(&RenderRequest::page(0, 4.), None).is_ok());
    assert!(d.render(&RenderRequest::page(0, 16.).region(Region { x: 4000, y: 6000, width: 1024, height: 1024 }), None).is_ok());
}

#[test]
fn text_positions_and_search() {
    let d = open(hello(false));
    let t = d.text(0).unwrap();
    assert_eq!(t.text, "Hello Quiet world\nSecond line here");
    let hits = t.find("quiet");
    assert_eq!(hits, vec![6..11]);
    let r = t.rects(hits[0].clone());
    assert_eq!(r.len(), 1);
    // Helvetica: "Hello " is 2556/1000 em at 24pt; the baseline is at 842 - 700 = 142.
    assert!(near(r[0].x0, 72. + 2.556 * 24.), "{:?}", r[0]);
    assert!(near(r[0].y1, 142. + 0.2 * 24.) && near(r[0].y0, 142. - 0.8 * 24.), "{:?}", r[0]);
    assert_eq!(t.find("world second"), vec![12..24], "white space matches a line break");
    assert_eq!(t.rects(12..24).len(), 2, "one box a line");
    assert!(t.glyph_at(80., 135.).is_some_and(|g| &t.text[g.start as usize..g.end as usize] == "H"));
    let hits = search(&d, "page two", None).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].page, 1);
    // Text on a turned page comes out in view space too.
    let d = open(rotated());
    let t = d.text(1).unwrap();
    let r = t.rects(t.find("rotate")[0].clone());
    // At 90° user y becomes view x and user x view y: the 48pt line on the baseline y = 100 from
    // x = 120 is a column from view x 90.4 to 138.4 (0.2 em below, 0.8 above), running down from y 120.
    assert!(near(r[0].x0, 100. - 0.2 * 48.) && near(r[0].x1, 100. + 0.8 * 48.) && near(r[0].y0, 120.) && r[0].y1 > 250., "{:?}", r[0]);
}

#[test]
fn chinese_embedded_and_not() {
    let d = open(fixture("cn-embedded.pdf"));
    assert_eq!(d.pages().len(), 5);
    let t = d.text(0).unwrap();
    assert!(t.text.starts_with("第一页"), "{}", &t.text[..t.text.len().min(40)]);
    assert!(t.find("静水流深").len() >= 18);
    assert!(search(&d, "安静是一个本地优先的笔记应用", None).unwrap().len() >= 90);
    let b = d.render(&RenderRequest::page(0, 1.), None).unwrap();
    assert!(b.rgba.chunks(4).filter(|p| p[0] < 100).count() > 2000, "ink on the page");

    // STSong-Light through UniGB-UCS2-H, not embedded, as older Chinese files do.
    let zh = "静水流深，中文字体没有嵌入";
    let hex: String = zh.encode_utf16().map(|u| format!("{u:04X}")).collect();
    let content = format!("BT /F1 18 Tf 50 780 Td <{hex}> Tj ET");
    let fonts = vec![
        Plain("<< /Type /Font /Subtype /Type0 /BaseFont /STSong-Light /Encoding /UniGB-UCS2-H /DescendantFonts [4 0 R] >>".into()),
        Plain("<< /Type /Font /Subtype /CIDFontType0 /BaseFont /STSong-Light /CIDSystemInfo << /Registry (Adobe) /Ordering (GB1) /Supplement 4 >> /FontDescriptor 5 0 R /DW 1000 >>".into()),
        Plain("<< /Type /FontDescriptor /FontName /STSong-Light /Flags 6 /FontBBox [-25 -254 1000 880] /ItalicAngle 0 /Ascent 880 /Descent -120 /CapHeight 880 /StemV 93 >>".into()),
    ];
    let d = open(file(&doc(&[(content.as_bytes(), A4)], "/Font << /F1 3 0 R >>", fonts, ""), false));
    assert_eq!(d.text(0).unwrap().text, zh);
    let b = d.render(&RenderRequest::page(0, 1.), None).unwrap();
    let ink = b.rgba.chunks(4).filter(|p| p[0] < 100).count();
    // Drawn with the system's CJK font where there is one (macOS always has STHeiti).
    if cfg!(target_os = "macos") { assert!(ink > 300, "ink {ink}") }
}

/// A document with an outline (a loop in it), a name tree of destinations, links and annotations.
fn annotated() -> Vec<u8> {
    let (p0, p1) = (page_obj(6, 0), page_obj(6, 1));
    let extra = vec![
        Plain("<< /Type /Outlines /First 4 0 R /Last 5 0 R /Count 2 >>".into()),
        Plain(format!("<< /Title (Chapter One) /Parent 3 0 R /Next 5 0 R /Dest [{p0} 0 R /XYZ 72 700 0] /First 7 0 R /Last 7 0 R /Count 1 >>")),
        Plain("<< /Title <FEFF4E2D6587> /Parent 3 0 R /Prev 4 0 R /A << /S /GoTo /D (second) >> >>".into()),
        Plain(format!("<< /Names [(first) [{p0} 0 R /Fit] (second) [{p1} 0 R /Fit]] >>")),
        Plain(format!("<< /Title (Loop) /Parent 4 0 R /Next 4 0 R /Dest [{p1} 0 R /FitH 500] >>")),
        Plain(HELVETICA.into()),
    ];
    let annots = "/Annots [<< /Type /Annot /Subtype /Link /Rect [72 690 200 720] /A << /S /URI /URI (https://quiet.md) >> >> \
        << /Type /Annot /Subtype /Link /Rect [72 600 200 630] /Dest (second) >> \
        << /Type /Annot /Subtype /Highlight /Rect [70 690 210 725] /QuadPoints [72 720 200 720 72 690 200 690] /C [1 1 0] /Contents <FEFF6CE891CA> /T (Han) >> \
        << /Type /Annot /Subtype /Text /Rect [300 700 320 720] /Contents (Note) >>]";
    let more = format!("{A4} {annots}");
    file(&doc(&[(b"BT /F1 24 Tf 72 700 Td (Links) Tj ET", &more), (b"", A4)], "/Font << /F1 8 0 R >>", extra, "/Outlines 3 0 R /Names << /Dests 6 0 R >>"), false)
}

#[test]
fn outline_links_annotations() {
    let d = open(annotated());
    let o = d.outline().unwrap();
    let dest = |page, x: Option<f32>, y: Option<f32>| Some(Target::Page(Dest { page, x, y, zoom: None }));
    assert_eq!(o.len(), 2);
    assert_eq!((o[0].title.as_str(), &o[0].target, o[0].open), ("Chapter One", &dest(0, Some(72.), Some(142.)), true));
    assert_eq!(o[0].children.len(), 1, "the loop back to Chapter One stops there");
    assert_eq!((o[0].children[0].title.as_str(), &o[0].children[0].target), ("Loop", &dest(1, None, Some(342.))));
    assert_eq!((o[1].title.as_str(), &o[1].target), ("中文", &dest(1, None, None)));

    let l = d.links(0).unwrap();
    assert_eq!(l.len(), 2);
    assert_eq!(l[0], Link { rect: Rect { x0: 72., y0: 122., x1: 200., y1: 152. }, target: Target::Uri("https://quiet.md".into()) });
    assert_eq!(l[1].target, dest(1, None, None).unwrap());

    let a = d.annotations(0).unwrap();
    assert_eq!(a.iter().map(|a| a.kind.as_str()).collect::<Vec<_>>(), ["Highlight", "Text"]);
    assert_eq!(a[0].quads, [Rect { x0: 72., y0: 122., x1: 200., y1: 152. }]);
    assert_eq!((a[0].color, a[0].contents.as_deref(), a[0].author.as_deref()), (Some([1., 1., 0.]), Some("注释"), Some("Han")));
    assert_eq!(a[1].contents.as_deref(), Some("Note"));
    assert!(d.links(1).unwrap().is_empty() && d.annotations(1).unwrap().is_empty());
}

#[test]
fn passwords() {
    let user = fixture("encrypted-user.pdf");
    assert_eq!(Document::open(user.clone(), None, &Options::default()).err(), Some(Error::Password));
    assert_eq!(Document::open(user.clone(), Some("wrong"), &Options::default()).err(), Some(Error::Password));
    for pw in ["quiet", "owner"] {
        let d = Document::open(user.clone(), Some(pw), &Options::default()).unwrap_or_else(|e| panic!("{pw}: {e}"));
        assert!(d.text(0).unwrap().text.starts_with("第一页"));
    }
    let d = open(fixture("encrypted-owner.pdf"));
    assert!(d.text(0).unwrap().text.starts_with("第一页"));
    assert!(matches!(d.add_highlight(0, &[Rect { x0: 60., y0: 60., x1: 100., y1: 80. }], [1., 1., 0.], None), Err(Error::Unsupported(_))));
}

/// Every page rendered and read, whatever the file: an error is fine, a panic or a hang is not.
fn survive(b: Vec<u8>) -> Result<usize, Error> {
    let d = Document::open(b, None, &Options::default())?;
    for p in 0..d.pages().len() {
        let _ = d.render(&RenderRequest::page(p, 1.), None);
        let _ = d.text(p);
        let _ = d.links(p);
        let _ = d.annotations(p);
    }
    let _ = d.outline();
    Ok(d.pages().len())
}

#[test]
fn broken_files() {
    let good = fixture("cn-embedded.pdf");
    let mut flipped = good.clone();
    let mut r = 7u32;
    for _ in 0..200 { r = r.wrapping_mul(1664525).wrapping_add(1013904223); let i = r as usize % flipped.len(); flipped[i] = (r >> 24) as u8 }
    let xref = good.windows(9).rposition(|w| w == b"startxref").unwrap();
    let junk: Vec<u8> = (0..100_000u32).map(|i| (i.wrapping_mul(2654435761) >> 13) as u8).collect();
    let cases: Vec<(&str, Vec<u8>)> = vec![
        ("truncated", good[..good.len() * 6 / 10].to_vec()),
        ("flipped", flipped),
        ("bad xref offset", [&good[..xref], b"startxref\n12345\n%%EOF\n"].concat()),
        ("no header", good[good.iter().position(|&c| c == b'\n').unwrap()..].to_vec()),
        ("empty", Vec::new()),
        ("junk", junk),
    ];
    for (name, b) in cases {
        let t = Instant::now();
        let r = survive(b);
        assert!(t.elapsed() < Duration::from_secs(10), "{name}: {:?}", t.elapsed());
        eprintln!("{name}: {r:?}");
    }
    // A repaired cross-reference still gives all five pages.
    assert_eq!(survive([&good[..xref], b"startxref\n12345\n%%EOF\n"].concat()), Ok(5));
    assert!(matches!(survive(Vec::new()), Err(Error::Invalid(_))));
}

fn many_ops(n: usize) -> Vec<u8> {
    file(&doc(&[(b"0.1 w ".iter().chain(b"10 10 m 500 800 l S ".repeat(n).iter()).copied().collect::<Vec<u8>>().as_slice(), A4)], "", vec![], ""), false)
}

#[test]
fn hostile_files_in_process() {
    // A 14400pt page (200 inches): the whole page at 1× is 207 MP, refused before any allocation; a tile is fine.
    let d = open(file(&doc(&[(b"0 0 1 rg 0 0 14400 14400 re f", "/MediaBox [0 0 14400 14400] /UserUnit 75")], "", vec![], ""), false));
    assert_eq!(d.render(&RenderRequest::page(0, 1.), None).err(), Some(Error::TooLarge));
    assert!(blue(px(&d.render(&RenderRequest::page(0, 1.).region(Region { x: 7000, y: 7000, width: 512, height: 512 }), None).unwrap(), 10, 10)));
    assert_eq!(d.render(&RenderRequest::page(0, f32::NAN), None).err(), Some(Error::TooLarge));

    // A pattern whose cell is 60000 × 60000 pixels.
    let pattern = "<< /Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 60000 60000] /XStep 60000 /YStep 60000 /Resources << >> /Matrix [1 0 0 1 0 0] >>";
    let d = open(file(&doc(&[(b"/Pattern cs /P0 scn 0 0 595 842 re f", A4)], "/Pattern << /P0 3 0 R >>", vec![Stream(pattern.into(), b"0 0 1 rg 0 0 60000 60000 re f".to_vec())], ""), false));
    assert!(matches!(d.render(&RenderRequest::page(0, 1.), None), Err(Error::TooLarge) | Ok(_)));

    // An image that says it is 65536 × 65536 (4 GiB of grey): left out before it is decoded.
    let bomb = Stream("/Type /XObject /Subtype /Image /Width 65536 /Height 65536 /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /FlateDecode".into(), deflate(&vec![0u8; 1 << 22]));
    let d = open(file(&doc(&[(b"q 595 0 0 842 0 0 cm /Im1 Do Q", A4)], "/XObject << /Im1 3 0 R >>", vec![bomb], ""), false));
    let t = Instant::now();
    let b = d.render(&RenderRequest::page(0, 1.), None).unwrap();
    assert_eq!(b.skipped_images, 1);
    assert!(t.elapsed() < Duration::from_secs(2));

    // 400 000 strokes against a budget of 100 000 calls, then against 50 ms.
    let lim = |max_ops, time| Options { limits: Limits { max_ops, time, max_ink: f64::MAX, ..Limits::default() }, ..Options::default() };
    let d = Document::open(many_ops(400_000), None, &lim(100_000, Duration::from_secs(60))).unwrap();
    assert_eq!(d.render(&RenderRequest::page(0, 1.), None).err(), Some(Error::TooComplex));
    let d = Document::open(many_ops(400_000), None, &lim(u64::MAX, Duration::from_millis(50))).unwrap();
    let t = Instant::now();
    assert_eq!(d.render(&RenderRequest::page(0, 1.), None).err(), Some(Error::TimedOut));
    assert!(t.elapsed() < Duration::from_secs(5), "{:?}", t.elapsed());
    // Cancelled from another thread while it draws.
    let d = std::sync::Arc::new(Document::open(many_ops(400_000), None, &lim(u64::MAX, Duration::from_secs(60))).unwrap());
    let c = Cancel::new();
    let (d2, c2) = (d.clone(), c.clone());
    let h = std::thread::spawn(move || d2.render(&RenderRequest::page(0, 1.), Some(&c2)));
    std::thread::sleep(Duration::from_millis(20));
    let t = Instant::now();
    c.cancel();
    assert_eq!(h.join().unwrap().err(), Some(Error::Cancelled));
    assert!(t.elapsed() < Duration::from_secs(1), "stops soon after: {:?}", t.elapsed());

    // 200 000 strokes of 940pt each, under the call budget: stopped by the outline budget instead,
    // before the rasteriser's memory grows (each costs 2 × 940 × 2 = 3760 px of outline at 2×).
    let d = open(many_ops(200_000));
    let t = Instant::now();
    assert_eq!(d.render(&RenderRequest::page(0, 2.), None).err(), Some(Error::TooComplex));
    assert!(t.elapsed() < Duration::from_secs(2), "{:?}", t.elapsed());
    // A tile at 8× that misses the strokes costs nothing.
    assert!(d.render(&RenderRequest::page(0, 8.).region(Region { x: 4500, y: 0, width: 200, height: 200 }), None).is_ok());

    // A form that draws itself, and a page tree that is its own child.
    let d = open(file(&doc(&[(b"/X1 Do", A4)], "/XObject << /X1 3 0 R >>",
        vec![Stream("/Type /XObject /Subtype /Form /BBox [0 0 595 842] /Resources << /XObject << /X1 3 0 R >> >>".into(), b"0.9 0 0 0.9 10 10 cm 0 0 100 100 re S /X1 Do".to_vec())], ""), false));
    let _ = d.render(&RenderRequest::page(0, 1.), None);
    let looped = file(&[Plain("<< /Type /Catalog /Pages 2 0 R >>".into()), Plain("<< /Type /Pages /Count 3 /Kids [2 0 R 3 0 R] >>".into()), Plain("<< /Type /Pages /Parent 2 0 R /Count 1 /Kids [2 0 R] >>".into())], false);
    assert!(matches!(Document::open(looped, None, &Options::default()), Err(Error::Invalid(_))));
}

/// In process, what pages decompress to is counted before hayro decodes it; the worker doesn't.
#[test]
fn in_process_budget() {
    let page = |contents: &str, res: &str| vec![Plain("<< /Type /Catalog /Pages 2 0 R >>".into()), Plain("<< /Type /Pages /Count 1 /Kids [3 0 R] >>".into()),
        Plain(format!("<< /Type /Page /Parent 2 0 R {A4} /Contents {contents} /Resources << {res} >> >>"))];
    // A content stream of 280 MB of zeros (white space to a PDF reader), 280 kB in the file.
    let mut objs = page("4 0 R", "");
    objs.push(Stream("/Filter /FlateDecode".into(), zeros(280 << 20)));
    let bomb = file(&objs, false);
    let d = open(bomb.clone());
    assert!(!d.isolated());
    let t = Instant::now();
    assert_eq!(d.render(&RenderRequest::page(0, 1.), None).err(), Some(Error::TooLarge));
    assert_eq!(d.text(0).err(), Some(Error::TooLarge));
    assert!(t.elapsed() < Duration::from_secs(3), "{:?}", t.elapsed());
    // The worker has its memory cap instead, and reads it.
    let c = Client::open(worker(), bomb, None, Limits::default(), WorkerLimits::default()).unwrap();
    assert!(c.isolated());
    assert!(c.render(&RenderRequest::page(0, 0.5), None).is_ok());

    // One 1 MB stream named 300 times in /Contents: hayro decodes it 300 times.
    let mut objs = page(&format!("[{}]", "4 0 R ".repeat(300)), "");
    objs.push(Stream("/Filter /FlateDecode".into(), zeros(1 << 20)));
    assert_eq!(open(file(&objs, false)).render(&RenderRequest::page(0, 1.), None).err(), Some(Error::TooLarge));

    // A real 8 × 8 JPEG (red8.jpg, made with sips) whose SOF is changed to say 65 000 × 65 000, its
    // dictionary 10 × 10: hayro decodes it at the dictionary's size (it patches the SOF), so it
    // costs nothing and draws like the untouched one.
    let red = fixture("red8.jpg");
    let sof = red.windows(2).position(|w| w == [0xFF, 0xC0]).unwrap();
    let mut huge = red.clone();
    huge[sof + 5..sof + 9].copy_from_slice(&[0xFD, 0xE8, 0xFD, 0xE8]);
    for jpeg in [huge, red] {
        let mut objs = page("5 0 R", "/XObject << /Im1 4 0 R >>");
        objs.push(Stream("/Type /XObject /Subtype /Image /Width 10 /Height 10 /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode".into(), jpeg));
        objs.push(flate("", b"q 100 0 0 100 0 0 cm /Im1 Do Q 0 0 1 rg 300 300 50 50 re f"));
        let b = open(file(&objs, false)).render(&RenderRequest::page(0, 1.), None).unwrap();
        assert_eq!(b.skipped_images, 0);
        assert!(blue(px(&b, 320, 842 - 320)), "the rest is drawn");
        let p = px(&b, 50, 842 - 50);
        assert!(p[0] > 150 && p[1] < 90, "red: {p:?}");
    }

    // A JPEG 2000 image that says 4 × 4 in its dictionary and 4 × 100 million in its codestream
    // (the test file darkline fuzz-01-jpx-oom): left out before it is decoded, in a form too.
    let mut jpx = vec![0xFF, 0x4F, 0xFF, 0x51, 0, 41, 0, 0];
    for v in [4u32, 100_663_300, 0, 0, 4, 4, 0, 0] { jpx.extend(v.to_be_bytes()) }
    jpx.extend([0, 1, 7, 1, 1, 0xFF, 0xD9]);
    let im = "/Type /XObject /Subtype /Image /Width 4 /Height 4 /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /JPXDecode";
    for form in [false, true] {
        let mut objs = page("5 0 R", if form { "/XObject << /Fm 6 0 R >>" } else { "/XObject << /Im1 4 0 R >>" });
        objs.push(Stream(im.into(), jpx.clone()));
        objs.push(flate("", if form { b"/Fm Do 0 0 1 rg 300 300 50 50 re f".as_slice() } else { b"q 100 0 0 100 0 0 cm /Im1 Do Q 0 0 1 rg 300 300 50 50 re f" }));
        objs.push(flate("/Type /XObject /Subtype /Form /BBox [0 0 595 842] /Resources << /XObject << /Im1 4 0 R >> >>", b"q 100 0 0 100 0 0 cm /Im1 Do Q"));
        let t = Instant::now();
        let b = open(file(&objs, false)).render(&RenderRequest::page(0, 1.), None).unwrap();
        assert_eq!(b.skipped_images, 1, "form {form}");
        assert!(blue(px(&b, 320, 842 - 320)) && t.elapsed() < Duration::from_secs(1));
    }

    // An inline image that inflates to 280 MB: left out.
    let mut c = b"BI /W 10 /H 10 /CS /G /BPC 8 /F /Fl ID ".to_vec();
    c.extend(zeros(280 << 20));
    c.extend(b" EI 0 0 1 rg 300 300 50 50 re f");
    let mut objs = page("4 0 R", "");
    objs.push(Stream(String::new(), c));
    let b = open(file(&objs, false)).render(&RenderRequest::page(0, 1.), None).unwrap();
    assert_eq!(b.skipped_images, 1);
    assert!(blue(px(&b, 320, 842 - 320)));
}

#[test]
fn layer_budget() {
    // A form with a transparency group drawn 2500 times: each group is a layer in every wide tile of
    // the canvas. An A4 page at 1× is 489 tiles (1.2 million in all, under the in-process 2
    // million); at 2× four times that, refused; the worker's 6 million take it.
    let mut c = "/Fm Do ".repeat(2500);
    c += "0 0 1 rg 300 300 50 50 re f";
    let objs = vec![Plain("<< /Type /Catalog /Pages 2 0 R >>".into()), Plain("<< /Type /Pages /Count 1 /Kids [3 0 R] >>".into()),
        Plain(format!("<< /Type /Page /Parent 2 0 R {A4} /Contents 4 0 R /Resources << /XObject << /Fm 5 0 R >> >> >>")),
        flate("", c.as_bytes()),
        flate("/Type /XObject /Subtype /Form /BBox [0 0 10 10] /Group << /S /Transparency >>", b"0 0 0 rg 0 0 1 1 re f")];
    let f = file(&objs, false);
    let d = open(f.clone());
    assert!(d.render(&RenderRequest::page(0, 1.), None).is_ok());
    assert_eq!(d.render(&RenderRequest::page(0, 2.), None).err(), Some(Error::TooComplex));
    let c = Client::open(worker(), f, None, Limits::default(), WorkerLimits::default()).unwrap();
    assert!(blue(px(&c.render(&RenderRequest::page(0, 2.), None).unwrap(), 640, 2 * (842 - 320))));
}

#[test]
fn worker_process() {
    let lim = |memory, deadline| WorkerLimits { memory, deadline };
    let c = Client::open(worker(), rotated(), None, Limits::default(), WorkerLimits::default()).unwrap();
    assert_eq!(c.pages(), open(rotated()).pages());
    let req = RenderRequest::page(1, 1.5);
    assert_eq!(c.render(&req, None).unwrap().rgba, open(rotated()).render(&req, None).unwrap().rgba);
    assert_eq!(c.text(0).unwrap(), open(rotated()).text(0).unwrap());
    assert_eq!(c.outline().unwrap(), Vec::new());
    assert_eq!(Client::open(worker(), Vec::new(), None, Limits::default(), WorkerLimits::default()).err().map(|e| matches!(e, Error::Invalid(_))), Some(true));
    assert_eq!(Client::open(worker(), fixture("encrypted-user.pdf"), None, Limits::default(), WorkerLimits::default()).err(), Some(Error::Password));

    // An image under the pixel cap that inflates to 256 MiB, in a worker capped at 64 MiB: the worker
    // dies, the call says why, and the next call starts another worker that reopens the file.
    let bomb = Stream("/Type /XObject /Subtype /Image /Width 16384 /Height 16384 /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /FlateDecode".into(), deflate(&vec![0u8; 1 << 28]));
    let f = file(&doc(&[(b"q 595 0 0 842 0 0 cm /Im1 Do Q", A4), (b"0 0 1 rg 0 0 595 842 re f", A4)], "/XObject << /Im1 3 0 R >>", vec![bomb], ""), false);
    let c = Client::open(worker(), f, None, Limits { max_image_pixels: u64::MAX, ..Limits::default() }, lim(64 << 20, Duration::from_secs(20))).unwrap();
    assert_eq!(c.render(&RenderRequest::page(0, 1.), None).err(), Some(Error::OutOfMemory));
    assert!(blue(px(&c.render(&RenderRequest::page(1, 1.), None).unwrap(), 10, 10)));

    // Past the deadline the worker is killed; the next call works.
    let c = Client::open(worker(), many_ops(2_000_000), None, Limits { max_ops: u64::MAX, max_ink: f64::MAX, time: Duration::from_secs(600), ..Limits::default() }, lim(1 << 30, Duration::from_millis(300))).unwrap();
    let t = Instant::now();
    assert_eq!(c.render(&RenderRequest::page(0, 1.), None).err(), Some(Error::TimedOut));
    assert!(t.elapsed() < Duration::from_secs(3));
    assert!(c.text(0).is_ok());

    // Cancelling reaches the call running in the worker, which stays up.
    let c = std::sync::Arc::new(Client::open(worker(), many_ops(2_000_000), None, Limits { max_ops: u64::MAX, max_ink: f64::MAX, time: Duration::from_secs(600), ..Limits::default() }, WorkerLimits::default()).unwrap());
    let cancel = Cancel::new();
    let (c2, k2) = (c.clone(), cancel.clone());
    let h = std::thread::spawn(move || c2.render(&RenderRequest::page(0, 1.), Some(&k2)));
    std::thread::sleep(Duration::from_millis(100));
    let t = Instant::now();
    cancel.cancel();
    assert_eq!(h.join().unwrap().err(), Some(Error::Cancelled));
    assert!(t.elapsed() < Duration::from_secs(1), "{:?}", t.elapsed());
    assert!(c.links(0).is_ok());
}

fn yellow(b: &Bitmap) -> usize { b.rgba.chunks(4).filter(|p| p[0] > 230 && p[1] > 230 && p[2] < 60).count() }

#[test]
fn incremental_highlight() {
    for xref_stream in [false, true] {
        let original = hello(xref_stream);
        let d = open(original.clone());
        let t = d.text(0).unwrap();
        let rect = t.rects(t.find("quiet")[0].clone())[0];
        assert_eq!(yellow(&d.render(&RenderRequest::page(0, 1.), None).unwrap()), 0);
        let once = d.add_highlight(0, &[rect], [1., 1., 0.], Some("看这里")).unwrap();
        assert!(once.starts_with(&original), "the original bytes come first");
        let d = open(once.clone());
        let a = d.annotations(0).unwrap();
        assert_eq!(a.len(), 1);
        assert_eq!((a[0].kind.as_str(), a[0].contents.as_deref(), a[0].author.as_deref()), ("Highlight", Some("看这里"), Some("Quiet")));
        let q = a[0].quads[0];
        assert!(near(q.x0, rect.x0) && near(q.y0, rect.y0) && near(q.x1, rect.x1) && near(q.y1, rect.y1), "{q:?} {rect:?}");
        assert!(yellow(&d.render(&RenderRequest::page(0, 1.), None).unwrap()) > 200, "drawn from its appearance stream");
        assert_eq!(d.text(0).unwrap().text, t.text, "the page itself is unchanged");
        // A second one on top of the first update, on the second line and page two.
        let twice = d.add_highlight(0, &t.rects(t.find("second")[0].clone()), [0.5, 1., 0.5], None).unwrap();
        assert!(twice.starts_with(&once));
        let d = open(twice);
        assert_eq!(d.annotations(0).unwrap().len(), 2);
        let thrice = d.add_highlight(1, &[Rect { x0: 72., y0: 130., x1: 150., y1: 145. }], [1., 1., 0.], None).unwrap();
        let d = open(thrice);
        assert_eq!((d.annotations(0).unwrap().len(), d.annotations(1).unwrap().len()), (2, 1));
    }
    // On a turned page the quads still come back where they were put, in view space.
    let d = open(rotated());
    let r = Rect { x0: 390., y0: 280., x1: 450., y1: 320. };
    let d = open(d.add_highlight(1, &[r], [1., 1., 0.], None).unwrap());
    let q = d.annotations(1).unwrap()[0].quads[0];
    assert!(near(q.x0, r.x0) && near(q.y0, r.y0) && near(q.x1, r.x1) && near(q.y1, r.y1), "{q:?}");
    // A page with a direct /Annots array: spliced into the copied page.
    let d = open(annotated());
    let d = open(d.add_highlight(0, &[Rect { x0: 72., y0: 300., x1: 200., y1: 320. }], [1., 1., 0.], None).unwrap());
    assert_eq!(d.annotations(0).unwrap().len(), 3);
    assert_eq!(d.links(0).unwrap().len(), 2);
    // An /Annots that is an indirect array: the array object is the one rewritten.
    let extra = vec![Plain(HELVETICA.into()), Plain("[<< /Type /Annot /Subtype /Text /Rect [10 10 30 30] /Contents (old) >>]".into())];
    let d = open(file(&doc(&[(b"", &format!("{A4} /Annots 4 0 R"))], "", extra, ""), false));
    let d = open(d.add_highlight(0, &[Rect { x0: 72., y0: 300., x1: 200., y1: 320. }], [1., 1., 0.], None).unwrap());
    assert_eq!(d.annotations(0).unwrap().iter().map(|a| a.kind.as_str()).collect::<Vec<_>>(), ["Text", "Highlight"]);
}
