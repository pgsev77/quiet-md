//! Test PDFs written by hand: objects numbered from 1, a classic or stream cross-reference section.
#![allow(dead_code)]

pub enum Obj { Plain(String), Stream(String, Vec<u8>) }
pub use Obj::{Plain, Stream};

pub fn deflate(b: &[u8]) -> Vec<u8> { miniz_oxide::deflate::compress_to_vec_zlib(b, 6) }

/// A flate stream (`dict` without its /Length or /Filter).
pub fn flate(dict: &str, content: &[u8]) -> Obj { Stream(format!("{dict} /Filter /FlateDecode"), deflate(content)) }

/// The file: `objs[0]` is object 1, the catalog. `xref_stream` writes the cross-reference section as
/// an (uncompressed) stream, as PDF 1.5 and later writers do.
pub fn file(objs: &[Obj], xref_stream: bool) -> Vec<u8> { file_in(objs, xref_stream, &(0..objs.len()).collect::<Vec<_>>()) }

/// `file` with the objects written in `order` (indices into `objs`): pdfTeX, Word and Chrome write
/// the catalog and page tree last, so a download cut short loses them first.
pub fn file_in(objs: &[Obj], xref_stream: bool, order: &[usize]) -> Vec<u8> {
    let mut b = b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut offs = vec![0; objs.len()];
    for &i in order {
        let o = &objs[i];
        offs[i] = b.len();
        match o {
            Plain(d) => b.extend(format!("{} 0 obj\n{d}\nendobj\n", i + 1).bytes()),
            Stream(d, s) => {
                b.extend(format!("{} 0 obj\n<< {d} /Length {} >>\nstream\n", i + 1, s.len()).bytes());
                b.extend(s);
                b.extend(b"\nendstream\nendobj\n");
            }
        }
    }
    let x = b.len();
    let n = objs.len() + 1;
    if xref_stream {
        let mut rows = vec![0u8, 0, 0, 0, 0, 255, 255];
        for o in &offs { rows.push(1); rows.extend((*o as u32).to_be_bytes()); rows.extend([0, 0]) }
        rows.push(1); rows.extend((x as u32).to_be_bytes()); rows.extend([0, 0]);
        b.extend(format!("{n} 0 obj\n<< /Type /XRef /Size {} /W [1 4 2] /Root 1 0 R /Length {} >>\nstream\n", n + 1, rows.len()).bytes());
        b.extend(rows);
        b.extend(b"\nendstream\nendobj\n");
    } else {
        b.extend(format!("xref\n0 {n}\n0000000000 65535 f \n").bytes());
        for o in &offs { b.extend(format!("{o:010} 00000 n \n").bytes()) }
        b.extend(format!("trailer\n<< /Size {n} /Root 1 0 R >>\n").bytes());
    }
    b.extend(format!("startxref\n{x}\n%%EOF\n").bytes());
    b
}

pub const A4: &str = "/MediaBox [0 0 595 842]";
pub const HELVETICA: &str = "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>";

/// A document of `pages` (content, page dict extras), with `extra` objects after the catalog (3,
/// 4…), fonts and other resources from `resources`, and catalog extras `catalog`. Pages and their
/// contents come after the extras, a pair each: page k is object 3 + extra.len() + 2k.
pub fn doc(pages: &[(&[u8], &str)], resources: &str, extra: Vec<Obj>, catalog: &str) -> Vec<Obj> {
    let first = 3 + extra.len();
    let kids: Vec<String> = (0..pages.len()).map(|k| format!("{} 0 R", first + 2 * k)).collect();
    let mut objs = vec![Plain(format!("<< /Type /Catalog /Pages 2 0 R {catalog} >>")), Plain(format!("<< /Type /Pages /Count {} /Kids [{}] >>", pages.len(), kids.join(" ")))];
    objs.extend(extra);
    for (k, (content, more)) in pages.iter().enumerate() {
        objs.push(Plain(format!("<< /Type /Page /Parent 2 0 R /Contents {} 0 R /Resources << {resources} >> {more} >>", first + 2 * k + 1)));
        objs.push(flate("", content));
    }
    objs
}

/// Page k's object number in a `doc` with `extra` extras.
pub fn page_obj(extra: usize, k: usize) -> usize { 3 + extra + 2 * k }

pub fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))).expect("fixture")
}

/// Rotated pages: each draws a blue bar up the page (x 287–307, y 200–640) and a 20pt inset frame.
pub fn rotated() -> Vec<u8> {
    let c = b"0 0 1 rg 287 200 20 440 re f BT /F1 48 Tf 120 100 Td (Rotate) Tj ET 1 0 0 RG 20 20 555 802 re S".as_slice();
    let pages: Vec<(&[u8], String)> = [0, 90, 180, 270].iter().map(|r| (c, format!("{A4} /Rotate {r}")))
        .chain([(c, format!("{A4} /CropBox [50 50 545 792]"))]).collect();
    let pages: Vec<(&[u8], &str)> = pages.iter().map(|(c, m)| (*c, m.as_str())).collect();
    file(&doc(&pages, "/Font << /F1 3 0 R >>", vec![Plain(HELVETICA.into())], ""), false)
}

/// Helvetica text: "Hello Quiet world" at (72, 700) 24pt, a second line "Second line here" 30pt below.
pub fn hello(xref_stream: bool) -> Vec<u8> {
    let c = b"BT /F1 24 Tf 72 700 Td (Hello Quiet world) Tj 0 -30 Td (Second line here) Tj ET";
    file(&doc(&[(c, A4), (b"BT /F1 12 Tf 72 700 Td (Page two) Tj ET", A4)], "/Font << /F1 3 0 R >>", vec![Plain(HELVETICA.into())], ""), xref_stream)
}

/// `n` zero bytes as a zlib stream, compressed a megabyte at a time: a bomb that is never held whole.
pub fn zeros(n: usize) -> Vec<u8> {
    use miniz_oxide::deflate::core::{CompressorOxide, TDEFLFlush, TDEFLStatus, compress, create_comp_flags_from_zip_params};
    let mut c = CompressorOxide::new(create_comp_flags_from_zip_params(1, 15, 0));
    let chunk = vec![0u8; 1 << 20];
    let (mut out, mut buf, mut left) = (Vec::new(), vec![0u8; 1 << 16], n);
    loop {
        let take = left.min(chunk.len());
        left -= take;
        let flush = if left == 0 { TDEFLFlush::Finish } else { TDEFLFlush::None };
        let mut input = &chunk[..take];
        loop {
            let (st, used, made) = compress(&mut c, input, &mut buf, flush);
            out.extend_from_slice(&buf[..made]);
            input = &input[used..];
            if st == TDEFLStatus::Done { return out }
            if flush == TDEFLFlush::None && input.is_empty() { break }
        }
    }
}
