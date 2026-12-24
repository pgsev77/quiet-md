//! A file the engine can't open, rebuilt from the objects still in it. pdfTeX, Word and Chrome
//! write the catalog and the page tree after the pages, so a download cut short loses them first and
//! leaves every page before the cut whole; hayro then finds no /Root and gives up on all of them.
//! Here every `n g obj` is looked up (in object streams too), the pages among them are put in a new
//! page tree in file order, and a catalog and a cross-reference stream for all of it are appended.
//! Pages keep their own /Resources and /MediaBox; what they inherited from the lost tree is gone
//! (a missing MediaBox is Letter, `geometry`). Encrypted files aren't rebuilt.

use std::collections::HashMap;
use std::fmt::Write as _;

/// The largest object stream inflated while looking for pages.
const MAX_OBJSTM: usize = 64 << 20;

/// Where an object was found: at an offset, or as the `i`th object of object stream `stm`.
#[derive(Clone, Copy)]
enum At { Plain(usize), Packed(u32, u32) }

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> { hay.windows(needle.len()).position(|w| w == needle) }
fn delimiter(c: u8) -> bool { c.is_ascii_whitespace() || b"()<>[]{}/%".contains(&c) }

/// The number at `b[..end]`'s end, after white space: its value and where it starts.
fn number_before(b: &[u8], end: usize) -> Option<(u32, usize)> {
    let mut i = end;
    while i > 0 && b[i - 1].is_ascii_whitespace() { i -= 1 }
    let e = i;
    while i > 0 && b[i - 1].is_ascii_digit() { i -= 1 }
    if i == e || e - i > 10 { return None }
    Some((std::str::from_utf8(&b[i..e]).ok()?.parse().ok()?, i))
}

/// Whether the dictionary at the start of `body` says `/Type /Page` (not /Pages).
fn is_type(body: &[u8], ty: &[u8]) -> bool {
    let dict = &body[..find(body, b"stream").unwrap_or(body.len()).min(body.len())];
    let mut at = 0;
    while let Some(i) = find(&dict[at..], b"/Type") {
        let mut j = at + i + 5;
        while j < dict.len() && dict[j].is_ascii_whitespace() { j += 1 }
        let rest = &dict[j..];
        if rest.starts_with(b"/") && rest[1..].starts_with(ty) && rest.get(1 + ty.len()).is_none_or(|c| delimiter(*c)) { return true }
        at = at + i + 5;
    }
    false
}

/// Whether `body` is an encryption dictionary (the standard handler or a public-key one).
fn encryption(body: &[u8]) -> bool {
    let dict = &body[..find(body, b"stream").unwrap_or(body.len())];
    let handler = [b"/Standard".as_slice(), b"/Adobe.PubSec", b"/Entrust.PPKEF", b"/CICI.SignIt"].iter().any(|h| find(dict, h).is_some());
    handler && (find(dict, b"/U").is_some() || find(dict, b"/Recipients").is_some()) && find(dict, b"/Filter").is_some()
}

/// Whether the stream in object body `body` starts with zlib data that inflates.
fn inflates(body: &[u8]) -> bool {
    use miniz_oxide::inflate::TINFLStatus;
    use miniz_oxide::inflate::core::{DecompressorOxide, decompress, inflate_flags::{TINFL_FLAG_PARSE_ZLIB_HEADER, TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF}};
    let Some(s) = find(body, b"stream") else { return false };
    let mut d = s + 6;
    if body.get(d) == Some(&b'\r') { d += 1 }
    if body.get(d) == Some(&b'\n') { d += 1 }
    let data = &body[d.min(body.len())..body.len().min(d + 4096)];
    let mut out = [0u8; 256];
    let (st, _, made) = decompress(&mut DecompressorOxide::default(), data, &mut out, 0, TINFL_FLAG_PARSE_ZLIB_HEADER | TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF);
    made > 0 && !matches!(st, TINFLStatus::Failed | TINFLStatus::FailedCannotMakeProgress | TINFLStatus::BadParam | TINFLStatus::Adler32Mismatch)
        || st == TINFLStatus::HasMoreOutput
}

/// An integer entry `/key n` of the dictionary at the start of `body`.
fn int(body: &[u8], key: &[u8]) -> Option<usize> {
    let mut at = 0;
    while let Some(i) = find(&body[at..], key) {
        let j = at + i + key.len();
        if body.get(j).is_some_and(|c| delimiter(*c)) {
            let rest = &body[j..];
            let s = rest.iter().position(|c| !c.is_ascii_whitespace())?;
            let n = rest[s..].iter().take_while(|c| c.is_ascii_digit()).count();
            if n > 0 { return std::str::from_utf8(&rest[s..s + n]).ok()?.parse().ok() }
        }
        at = j;
    }
    None
}

/// The objects packed in an object stream whose object body is `body`: (number, index, dictionary).
fn unpack(body: &[u8]) -> Vec<(u32, u32, Vec<u8>)> {
    let Some(s) = find(body, b"stream") else { return Vec::new() };
    let dict = &body[..s];
    let mut d = s + 6;
    if body.get(d) == Some(&b'\r') { d += 1 }
    if body.get(d) == Some(&b'\n') { d += 1 }
    let raw = &body[d..];
    let raw = &raw[..int(dict, b"/Length").filter(|n| *n <= raw.len()).unwrap_or(raw.len())];
    let flate = find(dict, b"/FlateDecode").is_some();
    if !flate && find(dict, b"/Filter").is_some() { return Vec::new() }
    let data = if flate {
        match miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(raw, MAX_OBJSTM) { Ok(v) => v, Err(e) => e.output }
    } else { raw.to_vec() };
    let (Some(n), Some(first)) = (int(dict, b"/N"), int(dict, b"/First")) else { return Vec::new() };
    let head = std::str::from_utf8(data.get(..first).unwrap_or(&[])).unwrap_or("");
    let nums: Vec<usize> = head.split_ascii_whitespace().filter_map(|t| t.parse().ok()).collect();
    let pairs: Vec<(usize, usize)> = nums.as_chunks::<2>().0.iter().take(n).map(|p| (p[0], p[1])).collect();
    pairs.iter().enumerate().filter_map(|(k, &(num, off))| {
        let from = first.checked_add(off)?;
        let to = pairs.get(k + 1).map_or(data.len(), |p| first.saturating_add(p.1)).min(data.len());
        Some((u32::try_from(num).ok()?, k as u32, data.get(from..to)?.to_vec()))
    }).collect()
}

/// `data` with a new catalog, page tree and cross-reference section appended, holding the pages
/// still in it; None when it has none or is encrypted.
pub(crate) fn rebuild(data: &[u8]) -> Option<Vec<u8>> {
    if find(data, b"/Encrypt").is_some() { return None }
    let mut objects: HashMap<u32, (u16, At)> = HashMap::new();
    // (position in the file, number) of each page, the first time it is seen.
    let mut pages: Vec<(usize, u32)> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    // Flate streams tried, and those that inflate: encrypted ones are noise.
    let (mut tried, mut inflate) = (0, 0);
    let mut i = 0;
    while let Some(k) = find(&data[i..], b"obj") {
        let at = i + k;
        i = at + 3;
        if data.get(at + 3).is_some_and(|c| !delimiter(*c)) || (at > 0 && !data[at - 1].is_ascii_whitespace()) { continue }
        let Some((generation, g0)) = number_before(data, at) else { continue };
        if g0 == 0 || !data[g0 - 1].is_ascii_whitespace() { continue }
        let Some((num, start)) = number_before(data, g0) else { continue };
        if num == 0 || (start > 0 && !delimiter(data[start - 1])) || generation > u16::MAX as u32 { continue }
        let rest = &data[at + 3..];
        let body = &rest[..find(rest, b"endobj").unwrap_or(rest.len())];
        objects.insert(num, (generation as u16, At::Plain(start)));
        // The encryption dictionary, whose trailer (/Encrypt) the cut may have taken: rebuilt
        // without it, every stream would read as noise.
        if encryption(body) { return None }
        if tried < 8 && find(body, b"/FlateDecode").is_some() && !is_type(body, b"ObjStm") {
            tried += 1;
            if inflates(body) { inflate += 1 }
        }
        if is_type(body, b"Page") {
            if seen.insert(num) { pages.push((start, num)) }
        } else if is_type(body, b"ObjStm") {
            for (n, idx, obj) in unpack(body) {
                // An object written plainly later (an update) wins; one packed later wins too.
                if objects.get(&n).is_none_or(|(_, a)| matches!(a, At::Plain(p) if *p < start)) { objects.insert(n, (0, At::Packed(num, idx))); }
                if is_type(&obj, b"Page") && seen.insert(n) { pages.push((start, n)) }
            }
        }
        i = at + 3 + body.len();
    }
    // Not one stream inflates: encrypted with its encryption dictionary cut off, or not a PDF.
    if tried > 0 && inflate == 0 { return None }
    // A page whose own object is gone (cut in half) can't be read.
    pages.retain(|(_, n)| objects.contains_key(n));
    if pages.is_empty() { return None }
    pages.sort_by_key(|(p, _)| *p);

    let max = *objects.keys().max()?;
    let (catalog, tree, xref) = (max + 1, max + 2, max + 3);
    let mut out = data.to_vec();
    if !out.ends_with(b"\n") { out.push(b'\n') }
    let kids: String = pages.iter().map(|(_, n)| format!("{n} {} R ", objects[n].0)).collect();
    objects.insert(catalog, (0, At::Plain(out.len())));
    out.extend(format!("{catalog} 0 obj\n<< /Type /Catalog /Pages {tree} 0 R >>\nendobj\n").bytes());
    objects.insert(tree, (0, At::Plain(out.len())));
    out.extend(format!("{tree} 0 obj\n<< /Type /Pages /Count {} /Kids [{}] >>\nendobj\n", pages.len(), kids.trim_end()).bytes());
    let start = out.len();
    objects.insert(xref, (0, At::Plain(start)));
    // Rows of 1 + 4 + 2 bytes: type 1 (offset, generation) or 2 (object stream, index), in runs.
    let mut nums: Vec<u32> = objects.keys().copied().collect();
    nums.sort_unstable();
    let (mut rows, mut index) = (vec![0u8, 0, 0, 0, 0, 255, 255], String::from("0 1"));
    let mut run: Option<(u32, u32)> = None;
    for n in nums {
        let (generation, at) = objects[&n];
        match at {
            At::Plain(o) => { rows.push(1); rows.extend((o as u32).to_be_bytes()); rows.extend(generation.to_be_bytes()) }
            At::Packed(s, k) => { rows.push(2); rows.extend(s.to_be_bytes()); rows.extend((k as u16).to_be_bytes()) }
        }
        run = match run {
            Some((from, len)) if from + len == n => Some((from, len + 1)),
            Some((from, len)) => { let _ = write!(index, " {from} {len}"); Some((n, 1)) }
            None => Some((n, 1)),
        };
    }
    if let Some((from, len)) = run { let _ = write!(index, " {from} {len}"); }
    out.extend(format!("{xref} 0 obj\n<< /Type /XRef /Size {} /W [1 4 2] /Index [{index}] /Root {catalog} 0 R /Length {} >>\nstream\n", xref + 1, rows.len()).bytes());
    out.extend(rows);
    out.extend(format!("\nendstream\nendobj\nstartxref\n{start}\n%%EOF\n").bytes());
    Some(out)
}

