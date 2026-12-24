//! In process (no worker to take the blow), what a page may make the engine decompress. hayro
//! decodes a stream whole, with no cap and no hook, so a 1 MB stream that inflates to 4 GB takes the
//! app with it. Before a page is drawn or read, every stream it reaches (contents, forms, images,
//! fonts, patterns, annotation appearances…) is counted here without keeping what it decodes to:
//! Flate through a 64 KB ring, LZW and RunLength by code lengths alone, ASCII layers decoded (they
//! shrink). Images count what their decoder will allocate: by /Width and /Height, except JPEG 2000,
//! whose decoder goes by its own SIZ segment (hayro patches a JPEG's SOF down to the dictionary's
//! size before decoding, so JPEG needs nothing more). Over
//! `Limits::max_decoded` for the page, the page is refused before hayro touches it. Counts are kept
//! per stream, so a font shared by 500 pages is counted once. Not covered: JBIG2's own segment sizes
//! (counted by /Width × /Height), object streams decoded while the file opens.

use crate::Error;
use hayro_interpret::hayro_syntax::object::{Array, Dict, MaybeRef, Name, Object, ObjectIdentifier, Stream};
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

/// The most objects one page's walk visits; past it the page is refused (a file made to hide a
/// bomb behind a maze).
const MAX_NODES: usize = 100_000;
const MAX_DEPTH: usize = 64;

/// Keys that lead away from what the page draws.
const SKIP: &[&[u8]] = &[b"Parent", b"P", b"Popup", b"IRT", b"Prev", b"Next", b"First", b"Last", b"Kids", b"Dest", b"A", b"PA", b"B",
    b"Metadata", b"Thumb", b"PieceInfo", b"StructParent", b"StructParents", b"Threads", b"OpenAction", b"AA"];

#[derive(Default)]
pub(crate) struct Budget {
    /// Bytes each stream decodes to (u64::MAX: over any cap).
    streams: Mutex<HashMap<ObjectIdentifier, u64>>,
    /// Pages already counted, with what they came to.
    pages: Mutex<HashMap<usize, Result<(), Error>>>,
    /// Images that alone would go past what was left of a page's budget: left out when drawn
    /// (`Guard::image`), as images over the pixel cap are, so the rest of the page still shows.
    pub(crate) refused: std::sync::Arc<Mutex<HashSet<ObjectIdentifier>>>,
}

struct Walk<'b> {
    cap: u64,
    total: u64,
    nodes: usize,
    seen: HashSet<ObjectIdentifier>,
    known: &'b Mutex<HashMap<ObjectIdentifier, u64>>,
    refused: &'b Mutex<HashSet<ObjectIdentifier>>,
}

impl Budget {
    /// Whether page `index` (its dictionary `page`) stays within `cap` bytes decoded.
    pub(crate) fn page(&self, index: usize, page: &Dict<'_>, cap: u64) -> Result<(), Error> {
        if let Some(r) = self.pages.lock().unwrap_or_else(|e| e.into_inner()).get(&index) { return r.clone() }
        let mut w = Walk { cap, total: 0, nodes: 0, seen: HashSet::new(), known: &self.streams, refused: &self.refused };
        // hayro decodes each entry of /Contents and joins them, so a stream named 300 times is 300
        // copies: count every entry, then walk the rest.
        let r = (|| {
            match page.get::<Object<'_>>(b"Contents") {
                Some(Object::Stream(s)) => w.count(&s)?,
                Some(Object::Array(a)) => for s in a.iter::<Stream<'_>>() { w.visit(None, 1)?; w.count(&s)? },
                _ => {}
            }
            w.dict(page, 0, None)
        })();
        self.pages.lock().unwrap_or_else(|e| e.into_inner()).insert(index, r.clone());
        r
    }
}

impl Walk<'_> {
    fn visit(&mut self, id: Option<ObjectIdentifier>, depth: usize) -> Result<bool, Error> {
        self.nodes += 1;
        if self.nodes > MAX_NODES || depth > MAX_DEPTH { return Err(Error::TooComplex) }
        Ok(id.is_none_or(|id| self.seen.insert(id)))
    }

    /// Walks `d`, inside the indirect object `owner`. hayro gives a dictionary written inline the
    /// number of the object it is in, so only one with a number of its own is an object that can be
    /// reached twice (and is walked once); an inline one is walked each time its owner is.
    fn dict(&mut self, d: &Dict<'_>, depth: usize, owner: Option<ObjectIdentifier>) -> Result<(), Error> {
        let id = d.obj_id().filter(|id| Some(*id) != owner);
        if !self.visit(id, depth)? { return Ok(()) }
        let owner = d.obj_id();
        for (k, v) in d.entries() {
            if SKIP.contains(&k.as_ref()) || (depth == 0 && k.as_ref() == b"Contents") { continue }
            let o = match v { MaybeRef::NotRef(o) => Some(o), MaybeRef::Ref(_) => d.get::<Object<'_>>(k.as_ref()) };
            if let Some(o) = o { self.object(&o, depth + 1, owner)? }
        }
        Ok(())
    }

    fn object(&mut self, o: &Object<'_>, depth: usize, owner: Option<ObjectIdentifier>) -> Result<(), Error> {
        match o {
            Object::Dict(d) => self.dict(d, depth, owner),
            Object::Array(a) => self.array(a, depth, owner),
            Object::Stream(s) => self.stream(s, depth),
            _ => Ok(()),
        }
    }

    fn array(&mut self, a: &Array<'_>, depth: usize, owner: Option<ObjectIdentifier>) -> Result<(), Error> {
        if !self.visit(None, depth)? { return Ok(()) }
        for o in a.iter::<Object<'_>>() { self.object(&o, depth + 1, owner)? }
        Ok(())
    }

    fn stream(&mut self, s: &Stream<'_>, depth: usize) -> Result<(), Error> {
        if !self.visit(Some(s.obj_id()), depth)? { return Ok(()) }
        self.count(s)?;
        // Its dictionary leads on: a form's /Resources, a font file's descriptor…
        self.dict(s.dict(), depth + 1, Some(s.obj_id()))
    }

    /// Adds what `s` decodes to.
    fn count(&mut self, s: &Stream<'_>) -> Result<(), Error> {
        let id = s.obj_id();
        let left = self.cap - self.total;
        let known = self.known.lock().unwrap_or_else(|e| e.into_inner()).get(&id).copied();
        let n = match known {
            Some(n) => n,
            None => {
                let n = decoded_len(s, left).unwrap_or(u64::MAX);
                // A count cut short at `left` is only good for caps up to it.
                if n != u64::MAX { self.known.lock().unwrap_or_else(|e| e.into_inner()).insert(id, n); }
                n
            }
        };
        if n > left && s.dict().get::<Name<'_>>(b"Subtype").is_some_and(|t| t.as_ref() == b"Image") {
            self.refused.lock().unwrap_or_else(|e| e.into_inner()).insert(id);
            return Ok(());
        }
        self.total = self.total.saturating_add(n);
        if self.total > self.cap { return Err(Error::TooLarge) }
        Ok(())
    }
}

/// A stream filter (hayro-syntax keeps its own enum private), by its name or abbreviation.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Filter { AsciiHexDecode, Ascii85Decode, LzwDecode, FlateDecode, RunLengthDecode, CcittFaxDecode, Jbig2Decode, DctDecode, JpxDecode, Crypt, Unknown }

fn filter(n: &Name<'_>) -> Filter {
    match n.as_ref() {
        b"ASCIIHexDecode" | b"AHx" => Filter::AsciiHexDecode, b"ASCII85Decode" | b"A85" => Filter::Ascii85Decode,
        b"LZWDecode" | b"LZW" => Filter::LzwDecode, b"FlateDecode" | b"Fl" => Filter::FlateDecode,
        b"RunLengthDecode" | b"RL" => Filter::RunLengthDecode, b"CCITTFaxDecode" | b"CCF" => Filter::CcittFaxDecode,
        b"JBIG2Decode" => Filter::Jbig2Decode, b"DCTDecode" | b"DCT" => Filter::DctDecode, b"JPXDecode" => Filter::JpxDecode,
        b"Crypt" => Filter::Crypt, _ => Filter::Unknown,
    }
}

fn filters(d: &Dict<'_>) -> Vec<Filter> {
    let key = if d.contains_key(b"Filter") { b"Filter".as_slice() } else { b"F".as_slice() };
    match d.get::<Name<'_>>(key) {
        Some(n) => vec![filter(&n)],
        None => d.get::<Array<'_>>(key).map(|a| a.iter::<Name<'_>>().map(|n| filter(&n)).collect()).unwrap_or_default(),
    }
}

fn params<'a>(d: &Dict<'a>, i: usize) -> Option<Dict<'a>> {
    let key = if d.contains_key(b"DecodeParms") { b"DecodeParms".as_slice() } else { b"DP".as_slice() };
    d.get::<Dict<'a>>(key).filter(|_| i == 0).or_else(|| d.get::<Array<'a>>(key).and_then(|a| a.iter::<Object<'a>>().nth(i)).and_then(|o| match o { Object::Dict(d) => Some(d), _ => None }))
}

fn int(d: Option<&Dict<'_>>, key: &[u8]) -> Option<i64> { d.and_then(|d| d.get::<i64>(key)) }

/// The bytes the engine will hold once `s` is decoded, if no more than `cap`.
pub(crate) fn decoded_len(s: &Stream<'_>, cap: u64) -> Option<u64> {
    let filters = filters(s.dict());
    let raw = s.raw_data();
    let mut cur: std::borrow::Cow<'_, [u8]> = std::borrow::Cow::Borrowed(raw.as_ref());
    let dict = s.dict();
    for (i, f) in filters.iter().enumerate() {
        let last = filters[i + 1..].iter().all(|f| is_image(*f));
        let p = params(dict, i);
        match f {
            Filter::AsciiHexDecode => cur = hex(&cur).into(),
            Filter::Ascii85Decode => cur = a85(&cur).into(),
            Filter::FlateDecode if last => return image_or(flate_len(&cur, cap)?, &filters[i + 1..], s, &cur, cap),
            Filter::LzwDecode if last => return image_or(lzw_len(&cur, int(p.as_ref(), b"EarlyChange").unwrap_or(1) != 0, cap)?, &filters[i + 1..], s, &cur, cap),
            Filter::RunLengthDecode if last => return image_or(rle_len(&cur, cap)?, &filters[i + 1..], s, &cur, cap),
            // A compression layer under another: decoded for real, but never past the cap.
            Filter::FlateDecode => cur = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(&cur, cap as usize).ok()?.into(),
            Filter::LzwDecode | Filter::RunLengthDecode => return None,
            Filter::Crypt => {}
            // hayro can't decode it either: nothing comes of it.
            Filter::Unknown => return Some(0),
            image => return image_len(*image, s, &cur, cap),
        }
    }
    let n = cur.len() as u64;
    (n <= cap).then_some(n)
}

fn is_image(f: Filter) -> bool { matches!(f, Filter::DctDecode | Filter::JpxDecode | Filter::Jbig2Decode | Filter::CcittFaxDecode) }

/// `n` bytes decoded, or, with an image filter still to come, what that decoder holds.
fn image_or(n: u64, rest: &[Filter], s: &Stream<'_>, cur: &[u8], cap: u64) -> Option<u64> {
    match rest.first() {
        // The image layer reads the compressed layer's output: its header is in there, but only the
        // size matters, so count it by /Width × /Height and leave the header out.
        Some(f) => image_len(*f, s, &cur[..0], cap).map(|m| m.saturating_add(n)),
        None => (n <= cap).then_some(n),
    }
}

/// What an image decoder holds for `data`: width × height × components, from the image's own
/// header where the decoder goes by it, else from the stream's dictionary.
fn image_len(f: Filter, s: &Stream<'_>, data: &[u8], cap: u64) -> Option<u64> {
    let d = s.dict();
    let w = d.get::<i64>(b"Width").or_else(|| d.get::<i64>(b"W")).unwrap_or(0).max(0) as u64;
    let h = d.get::<i64>(b"Height").or_else(|| d.get::<i64>(b"H")).unwrap_or(0).max(0) as u64;
    let (hw, hh, c, extra) = match f {
        Filter::DctDecode => (w, h, 3, 0),
        Filter::JpxDecode => siz(data).unwrap_or((w, h, 3, 0)),
        Filter::CcittFaxDecode => {
            let p = params(d, 0);
            (int(p.as_ref(), b"Columns").unwrap_or(1728).max(0) as u64, int(p.as_ref(), b"Rows").map_or(h, |r| r.max(0) as u64), 1, 0)
        }
        _ => (w, h, 1, 0),
    };
    // The decoder holds its own planes and hayro an RGBA copy: count four bytes a pixel at least.
    let n = hw.max(w).saturating_mul(hh.max(h)).saturating_mul(c.max(4)).saturating_add(extra);
    (n <= cap).then_some(n)
}

/// A JPEG 2000 image's size and components, from its SIZ segment (in a JP2 file or a bare code
/// stream), and the bytes its tiles cost on top: a tiny tile over a huge image is millions of tile
/// structures, a few hundred bytes each.
fn siz(b: &[u8]) -> Option<(u64, u64, u64, u64)> {
    let at = b.windows(4).take(1 << 20).position(|w| w == [0xFF, 0x4F, 0xFF, 0x51])? + 4;
    let r = |o: usize| -> Option<u64> { Some(u32::from_be_bytes(b.get(at + o..at + o + 4)?.try_into().ok()?) as u64) };
    let (x, y, xo, yo, xt, yt, xto, yto) = (r(4)?, r(8)?, r(12)?, r(16)?, r(20)?, r(24)?, r(28)?, r(32)?);
    let c = u16::from_be_bytes(b.get(at + 36..at + 38)?.try_into().ok()?) as u64;
    let tiles = x.saturating_sub(xto).div_ceil(xt.max(1)).saturating_mul(y.saturating_sub(yto).div_ceil(yt.max(1)));
    Some((x.saturating_sub(xo), y.saturating_sub(yo), c.max(1), tiles.saturating_mul(256)))
}

/// Inflated length through a ring buffer, stopping past `cap`. A stream cut short counts what it
/// gave; a raw deflate stream (no zlib header) is tried too, as hayro does.
fn flate_len(data: &[u8], cap: u64) -> Option<u64> {
    use miniz_oxide::inflate::TINFLStatus;
    use miniz_oxide::inflate::core::{DecompressorOxide, decompress, inflate_flags::TINFL_FLAG_PARSE_ZLIB_HEADER};
    // Err(true): over the cap; Err(false): not this kind of stream.
    let run = |zlib: bool| -> Result<u64, bool> {
        let mut r = Box::<DecompressorOxide>::default();
        let mut ring = vec![0u8; 1 << 16];
        let (mut i, mut o, mut total) = (0usize, 0usize, 0u64);
        let flags = if zlib { TINFL_FLAG_PARSE_ZLIB_HEADER } else { 0 };
        loop {
            let (st, used, made) = decompress(&mut r, &data[i..], &mut ring, o, flags);
            i += used;
            total += made as u64;
            o = (o + made) & (ring.len() - 1);
            if total > cap { return Err(true) }
            match st {
                TINFLStatus::HasMoreOutput => continue,
                TINFLStatus::Done | TINFLStatus::NeedsMoreInput => return Ok(total),
                // Broken part way: hayro keeps what came out, so does the count.
                _ if total > 0 || !zlib => return Ok(total),
                _ => return Err(false),
            }
        }
    };
    match run(true) { Ok(n) => Some(n), Err(true) => None, Err(false) => run(false).ok() }
}

/// LZW's decoded length from code lengths alone (9 to 12 bit codes, 256 clears, 257 ends).
fn lzw_len(data: &[u8], early: bool, cap: u64) -> Option<u64> {
    let mut len = vec![1u32; 4096];
    let (mut next, mut width, mut prev): (usize, u32, Option<usize>) = (258, 9, None);
    let (mut acc, mut bits, mut total) = (0u32, 0u32, 0u64);
    for &byte in data {
        acc = (acc << 8) | byte as u32;
        bits += 8;
        while bits >= width {
            let code = ((acc >> (bits - width)) & ((1 << width) - 1)) as usize;
            bits -= width;
            match code {
                256 => { next = 258; width = 9; prev = None; continue }
                257 => return Some(total),
                _ => {}
            }
            let n = if code < next { len[code] as u64 } else { prev.map_or(1, |p| len[p] as u64 + 1) };
            if let Some(p) = prev && next < 4096 { len[next] = len[p] + 1; next += 1 }
            total += n;
            if total > cap { return None }
            prev = Some(code.min(next.saturating_sub(1)));
            let grow = if early { next + 1 } else { next };
            if grow >= (1 << width) && width < 12 { width += 1 }
        }
    }
    Some(total)
}


fn rle_len(data: &[u8], cap: u64) -> Option<u64> {
    let (mut i, mut total) = (0, 0u64);
    while i < data.len() {
        let n = data[i] as u64;
        match n {
            128 => break,
            0..=127 => { total += n + 1; i += n as usize + 2 }
            _ => { total += 257 - n; i += 2 }
        }
        if total > cap { return None }
    }
    Some(total)
}

fn hex(b: &[u8]) -> Vec<u8> {
    let d: Vec<u8> = b.iter().take_while(|c| **c != b'>').filter_map(|c| (*c as char).to_digit(16).map(|v| v as u8)).collect();
    d.chunks(2).map(|p| p[0] << 4 | p.get(1).copied().unwrap_or(0)).collect()
}

fn a85(b: &[u8]) -> Vec<u8> {
    let (mut out, mut group, mut n) = (Vec::with_capacity(b.len()), 0u64, 0);
    for &c in b.strip_prefix(b"<~").unwrap_or(b) {
        match c {
            b'~' => break,
            b'z' if n == 0 => out.extend([0; 4]),
            b'!'..=b'u' => {
                group = group * 85 + (c - b'!') as u64;
                n += 1;
                if n == 5 { out.extend((group as u32).to_be_bytes()); group = 0; n = 0 }
            }
            _ => {}
        }
    }
    if n > 1 {
        for _ in n..5 { group = group * 85 + 84 }
        out.extend(&(group as u32).to_be_bytes()[..n - 1]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths_without_decoding() {
        // The LZW example of the PDF reference (7.4.4.2): 45 45 45 45 45 65 45 45 45 66.
        assert_eq!(lzw_len(&[0x80, 0x0B, 0x60, 0x50, 0x22, 0x0C, 0x0C, 0x85, 0x01], true, 100), Some(10));
        let text: Vec<u8> = (0..200_000u32).map(|i| b"the quick brown fox "[(i % 20) as usize]).collect();
        let z = miniz_oxide::deflate::compress_to_vec_zlib(&text, 6);
        assert_eq!(flate_len(&z, u64::MAX), Some(200_000));
        assert_eq!(flate_len(&z, 199_999), None);
        assert_eq!(flate_len(&miniz_oxide::deflate::compress_to_vec(&text, 6), u64::MAX), Some(200_000), "raw deflate");
        assert_eq!(flate_len(&z[..z.len() / 2], u64::MAX).map(|n| n > 0 && n < 200_000), Some(true), "cut short");
        assert_eq!(rle_len(&[2, b'a', b'b', b'c', 254, b'x', 128], 100), Some(6));
        assert_eq!(hex(b"48 65 6c6C6f>"), b"Hello");
        assert_eq!(a85(b"<~87cURD]i,\"Ebo80~>"), b"Hello World!");
    }

    #[test]
    fn image_headers() {
        // A JPEG 2000 code stream: SOC, SIZ of 100 000 × 100 000, one tile, 3 components.
        let mut j2k = vec![0xFF, 0x4F, 0xFF, 0x51, 0, 47, 0, 0];
        for v in [100_000u32, 100_000, 0, 0, 100_000, 100_000, 0, 0] { j2k.extend(v.to_be_bytes()) }
        j2k.extend(3u16.to_be_bytes());
        assert_eq!(siz(&j2k), Some((100_000, 100_000, 3, 256)));
    }
}
