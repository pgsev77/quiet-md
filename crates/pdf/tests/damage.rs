//! Damage that real files come with: a download cut short, junk around the file, line ends changed
//! in transit, an offset gone stale. Each must open with what is left, or fail with an error.
mod support;
use quiet_pdf::{Document, Error, Options, Reader, RenderRequest};
use support::*;

/// Ten pages of text, each "Page n" plus a paragraph; the catalog and page tree written last.
fn book(catalog_last: bool, xref_stream: bool) -> Vec<u8> {
    let texts: Vec<Vec<u8>> = (1..=10).map(|n| format!("BT /F1 18 Tf 72 760 Td (Page {n}) Tj /F1 11 Tf 0 -30 Td (The quick brown fox jumps over the lazy dog, line after line of it.) Tj ET").into_bytes()).collect();
    let pages: Vec<(&[u8], &str)> = texts.iter().map(|t| (t.as_slice(), A4)).collect();
    let objs = doc(&pages, "/Font << /F1 3 0 R >>", vec![Plain(HELVETICA.into())], "");
    let order: Vec<usize> = if catalog_last { (2..objs.len()).chain([1, 0]).collect() } else { (0..objs.len()).collect() };
    file_in(&objs, xref_stream, &order)
}

fn open(b: Vec<u8>) -> Result<Document, Error> { Document::open(b, None, &Options::default()) }

/// The pages a document has, each rendered and read; the first page's text.
fn read_all(d: &Document) -> (usize, String) {
    for p in 0..d.pages().len() {
        d.render(&RenderRequest::page(p, 0.5), None).expect("render");
        d.text(p).expect("text");
    }
    (d.pages().len(), d.text(0).unwrap().text)
}

/// Where object `n`'s `endobj` ends in `b`.
fn end_of(b: &[u8], n: usize) -> usize {
    let head = format!("\n{n} 0 obj");
    let at = b.windows(head.len()).position(|w| w == head.as_bytes()).expect("object");
    at + b[at..].windows(6).position(|w| w == b"endobj").expect("endobj") + 6
}

#[test]
fn cut_downloads() {
    for catalog_last in [false, true] {
        for xs in [false, true] {
            let whole = book(catalog_last, xs);
            for tenth in 1..10 {
                let at = whole.len() * tenth / 10;
                let label = format!("catalog_last={catalog_last} xref_stream={xs} cut at {tenth}/10");
                // Pages whose dictionary, content and font (object 3) are all before the cut.
                let whole_pages = (0..10).filter(|k| [3, page_obj(1, *k), page_obj(1, *k) + 1].iter().all(|n| end_of(&whole, *n) <= at)).count();
                if whole_pages == 0 { continue }
                let d = open(whole[..at].to_vec()).unwrap_or_else(|e| panic!("{label}: {e:?}"));
                let (n, t) = read_all(&d);
                assert!(n >= whole_pages, "{label}: {n} pages, {whole_pages} whole");
                assert!(t.contains("Page 1"), "{label}: {t:?}");
                // Rebuilt exactly when the catalog was lost (hayro rebuilds a lost cross-reference
                // section itself).
                assert_eq!(d.repaired(), end_of(&whole, 1) > at, "{label}");
            }
        }
    }
}

/// pdfTeX and Word (PDF 1.5 on) pack page dictionaries into object streams: cut before the
/// cross-reference stream, the pages are found inside them.
#[test]
fn cut_with_object_streams() {
    let texts: Vec<Vec<u8>> = (1..=6).map(|n| format!("BT /F1 18 Tf 72 760 Td (Packed page {n}) Tj ET").into_bytes()).collect();
    let pages: Vec<(&[u8], &str)> = texts.iter().map(|t| (t.as_slice(), A4)).collect();
    let objs = doc(&pages, "/Font << /F1 3 0 R >>", vec![Plain(HELVETICA.into())], "");
    // Contents stay plain objects; every dictionary goes into one object stream after them.
    let mut b = b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let (mut head, mut body) = (String::new(), String::new());
    for (i, o) in objs.iter().enumerate() {
        match o {
            Plain(d) => { head += &format!("{} {} ", i + 1, body.len()); body += d; body.push('\n') }
            Stream(d, data) => {
                b.extend(format!("{} 0 obj\n<< {d} /Length {} >>\nstream\n", i + 1, data.len()).bytes());
                b.extend(data);
                b.extend(b"\nendstream\nendobj\n");
            }
        }
    }
    let packed = deflate(format!("{head}{body}").as_bytes());
    let n = objs.len() + 1;
    b.extend(format!("{n} 0 obj\n<< /Type /ObjStm /N {} /First {} /Filter /FlateDecode /Length {} >>\nstream\n", objs.len() - 6, head.len(), packed.len()).bytes());
    b.extend(&packed);
    b.extend(b"\nendstream\nendobj\n");
    let d = open(b).expect("rebuilt");
    assert!(d.repaired());
    assert_eq!(d.pages().len(), 6);
    assert!(d.text(5).unwrap().text.contains("Packed page 6"));
}

/// What can't be rebuilt fails cleanly: nothing but a header, a cut inside the only page, an
/// encrypted file cut short.
#[test]
fn hopeless_cuts_fail() {
    let whole = book(true, false);
    for at in [9, 40, end_of(&whole, 3)] {
        assert!(matches!(open(whole[..at].to_vec()), Err(Error::Invalid(_))), "cut at {at}");
    }
    // Cut before its trailer, an encrypted file loses the /Encrypt that says so. Never rebuilt by us;
    // hayro, finding the catalog, opens it as if plain, and its pages read as nothing: blank, no text.
    let enc = fixture("encrypted-user.pdf");
    for tenth in 3..10 {
        match open(enc[..enc.len() * tenth / 10].to_vec()) {
            Ok(d) => { assert!(!d.repaired()); let (_, t) = read_all(&d); assert!(!t.contains("Quiet"), "{t:?}") }
            Err(e) => assert!(matches!(e, Error::Invalid(_) | Error::Password), "{e:?}"),
        }
    }
}

#[test]
fn junk_around_and_line_ends() {
    let good = book(true, false);
    let mut tail = good.clone();
    tail.extend((0..4096u32).map(|i| (i.wrapping_mul(2654435761) >> 24) as u8));
    let mut html = good.clone();
    html.extend(b"\r\n<html><body>Download complete</body></html>\r\n");
    let mut head = b"Content-Type: application/pdf\r\nContent-Length: 12345\r\n\r\n".to_vec();
    head.extend(&good);
    let mut bom = b"\xef\xbb\xbf".to_vec();
    bom.extend(&good);
    // An FTP or mail gateway in text mode: every LF became CRLF, every offset is off.
    let crlf: Vec<u8> = good.iter().flat_map(|&c| if c == b'\n' { vec![b'\r', b'\n'] } else { vec![c] }).collect();
    let i = good.windows(9).rposition(|w| w == b"startxref").unwrap();
    let mut stale = good[..i].to_vec();
    stale.extend(b"startxref\n999999\n%%EOF\n");
    for (name, b) in [("trailing junk", tail), ("trailing html", html), ("http headers in front", head), ("utf-8 bom", bom), ("crlf", crlf), ("stale startxref", stale)] {
        let d = open(b).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        let (n, t) = read_all(&d);
        assert_eq!(n, 10, "{name}");
        assert!(t.contains("Page 1"), "{name}: {t:?}");
    }
}
