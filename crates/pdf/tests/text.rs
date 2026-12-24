//! Reading order and what text extraction does with the ways writers draw text: columns, lines drawn
//! out of order, fake bold, ligatures, CJK (spaced out, and vertical), text turned on the page, and
//! hyphenation in search. Each case is a file made here; what still goes wrong is at the end.

mod support;

use quiet_pdf::*;
use support::*;

fn open(b: Vec<u8>) -> Document { Document::open(b, None, &Options::default()).expect("opens") }

/// One A4 page of Helvetica (F1) with `content`.
fn page(content: &str) -> String { text_of(file(&doc(&[(content.as_bytes(), A4)], "/Font << /F1 3 0 R >>", vec![Plain(HELVETICA.into())], ""), false)) }
fn text_of(b: Vec<u8>) -> String { open(b).text(0).unwrap().text }

/// A line of text at (x, y), 11pt.
fn at(x: i32, y: i32, s: &str) -> String { format!("BT /F1 11 Tf {x} {y} Td ({s}) Tj ET ") }

#[test]
fn two_columns_drawn_a_row_at_a_time() {
    // Writers that lay out a row at a time draw left and right lines in turn.
    let mut c = at(72, 780, "A Title Over Both Columns");
    for k in 0..4 {
        let y = 740 - 14 * k;
        c += &at(72, y, &format!("left column line {k}"));
        c += &at(320, y, &format!("right column line {k}"));
    }
    c += &at(72, 60, "a footer under both");
    let t = page(&c);
    let want = "A Title Over Both Columns\nleft column line 0\nleft column line 1\nleft column line 2\nleft column line 3\n\
        right column line 0\nright column line 1\nright column line 2\nright column line 3\na footer under both";
    assert_eq!(t, want);
}

#[test]
fn columns_of_different_lengths() {
    // As Chrome prints CSS columns: a 2 em gutter, the right column starting a little higher and
    // ending sooner, a paragraph break in each, and a paragraph across the page under them.
    let mut c = String::new();
    for k in 0..7 { if k != 3 { c += &at(72, 740 - 13 * k, &format!("left {k} of the longer column")) } }
    for k in 0..4 { if k != 2 { c += &at(72 + 160 + 22, 750 - 13 * k, &format!("right {k} ends sooner")) } }
    c += &at(72, 640, "Under both columns, a paragraph runs across the whole width of the page.");
    let t = page(&c);
    let want = "left 0 of the longer column\nleft 1 of the longer column\nleft 2 of the longer column\nleft 4 of the longer column\n\
        left 5 of the longer column\nleft 6 of the longer column\nright 0 ends sooner\nright 1 ends sooner\nright 3 ends sooner\n\
        Under both columns, a paragraph runs across the whole width of the page.";
    assert_eq!(t, want);
}

#[test]
fn narrow_gutters() {
    // Three columns 150pt wide with 15pt (1.4 em) between them, as Quiet's 分栏 prints, each line
    // filled to its column's edge; then a line with a wide space alone, which stays one line.
    let fill = |head: String| {
        let w = |c: char| match c { 'c' | 'x' => 500, 'l' => 222, ' ' => 278, _ => 556 };
        let mut s = head;
        while s.chars().map(w).sum::<i32>() + 500 <= 150 * 1000 / 11 { s.push('x') }
        s
    };
    let mut c = String::new();
    for col in 0..3 { for r in 0..3 { c += &at(72 + 165 * col, 700 - 14 * r, &fill(format!("c{col}l{r} "))) } }
    c += "BT /F1 11 Tf 72 600 Td (a wide) Tj 48 0 Td (gap) Tj ET"; // 16pt between "wide" and "gap"
    let t = page(&c);
    let lines: Vec<String> = t.lines().map(|l| l.split(' ').next().unwrap().to_string()).collect();
    assert_eq!(lines, ["c0l0", "c0l1", "c0l2", "c1l0", "c1l1", "c1l2", "c2l0", "c2l1", "c2l2", "a"], "{t}");
    assert!(t.ends_with("a wide gap"), "{t}");
}

#[test]
fn a_line_drawn_in_pieces_out_of_order() {
    // "world" first, then "Hello " to its left; then the same words again 0.2pt over (fake bold).
    let w = 72 + 30; // "Hello " at 11pt is 30.6pt wide
    let c = format!("BT /F1 11 Tf {w}.6 700 Td (world) Tj ET {} BT /F1 11 Tf 72.2 700 Td (Hello ) Tj ET BT /F1 11 Tf {w}.8 700 Td (world) Tj ET", at(72, 700, "Hello "));
    assert_eq!(page(&c), "Hello world");
    // A space with the next letter drawn over it, as Chrome writes a soft hyphen: no space.
    assert_eq!(page("BT /F1 11 Tf 72 700 Td [(Hyphen ) 278 (ation)] TJ ET"), "Hyphenation");
    // Kerned with TJ: the gaps are a few thousandths of an em, not spaces; a big one is.
    assert_eq!(page("BT /F1 11 Tf 72 700 Td [(W) 80 (ave) -300 (form)] TJ ET"), "Wave form");
}

#[test]
fn ligatures_spelt_out() {
    // Code 1 is the glyph "fi", which the glyph list maps to U+FB01.
    let font = "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding << /Type /Encoding /Differences [1 /fi 2 /fl] >> >>";
    let b = file(&doc(&[(b"BT /F1 11 Tf 72 700 Td (\\001nd the \\002ow) Tj ET".as_slice(), A4)], "/Font << /F1 3 0 R >>", vec![Plain(font.into())], ""), false);
    let d = open(b);
    let t = d.text(0).unwrap();
    assert_eq!(t.text, "find the flow");
    // Each letter has half the ligature's box.
    let (f, i) = (t.glyphs[0].rect, t.glyphs[1].rect);
    assert!((f.x1 - i.x0).abs() < 0.01 && (f.width() - i.width()).abs() < 0.01 && f.width() > 1., "{f:?} {i:?}");
    assert_eq!(t.find("find").len(), 1);
}

#[test]
fn hyphenated_words_are_found_whole() {
    let t = open(file(&doc(&[(format!("{}{}", at(72, 700, "an exam-"), at(72, 686, "ple of it")).as_bytes(), A4)], "/Font << /F1 3 0 R >>", vec![Plain(HELVETICA.into())], ""), false)).text(0).unwrap();
    assert_eq!(t.text, "an exam-\nple of it");
    assert_eq!(t.find("example"), vec![3..12]);
    assert!(t.find("well-known").is_empty());
}

/// STSong-Light (not embedded) in `encoding`: UniGB-UCS2-H, or -V for vertical writing.
fn song(content: &str, encoding: &str) -> Vec<u8> {
    let fonts = vec![
        Plain(format!("<< /Type /Font /Subtype /Type0 /BaseFont /STSong-Light /Encoding /{encoding} /DescendantFonts [4 0 R] >>")),
        Plain("<< /Type /Font /Subtype /CIDFontType0 /BaseFont /STSong-Light /CIDSystemInfo << /Registry (Adobe) /Ordering (GB1) /Supplement 4 >> /FontDescriptor 5 0 R /DW 1000 >>".into()),
        Plain("<< /Type /FontDescriptor /FontName /STSong-Light /Flags 6 /FontBBox [-25 -254 1000 880] /ItalicAngle 0 /Ascent 880 /Descent -120 /CapHeight 880 /StemV 93 >>".into()),
    ];
    file(&doc(&[(content.as_bytes(), A4)], "/Font << /F1 3 0 R >>", fonts, ""), false)
}
fn hex(s: &str) -> String { s.encode_utf16().map(|u| format!("{u:04X}")).collect() }

#[test]
fn chinese_spaced_out_and_mixed() {
    // Character spacing of a third of an em (centred titles, justified lines): no spaces put in.
    let c = format!("BT /F1 18 Tf 6 Tc 50 780 Td <{}> Tj ET", hex("静水流深"));
    assert_eq!(text_of(song(&c, "UniGB-UCS2-H")), "静水流深");
    // A real gap still is one.
    let c = format!("BT /F1 18 Tf 50 780 Td <{}> Tj 120 0 Td <{}> Tj ET", hex("第一章"), hex("总则"));
    assert_eq!(text_of(song(&c, "UniGB-UCS2-H")), "第一章 总则");
    // Search ignores spaces between Chinese characters.
    let c = format!("BT /F1 18 Tf 50 780 Td <{}> Tj 60 0 Td <{}> Tj ET", hex("中文"), hex("字体"));
    let t = open(song(&c, "UniGB-UCS2-H")).text(0).unwrap();
    assert_eq!(t.text, "中文 字体");
    assert_eq!(t.find("中文字体").len(), 1);
}

#[test]
fn vertical_writing_right_to_left() {
    // Three columns of vertical text, drawn left to right; read right to left, each top down.
    let cols = ["第三列文字", "第二列文字", "第一列文字"];
    let mut c = String::new();
    for (k, s) in cols.iter().enumerate() { c += &format!("BT /F1 20 Tf {} 780 Td <{}> Tj ET ", 100 + 40 * k, hex(s)) }
    let t = text_of(song(&c, "UniGB-UCS2-V"));
    assert_eq!(t, "第一列文字\n第二列文字\n第三列文字");
}

#[test]
fn vertical_writing_set_upright() {
    // As browsers draw `writing-mode: vertical-rl`: a horizontal font, each character placed below
    // the one before; the first column on the right, the second (shorter) on its left.
    let mut c = String::new();
    for (k, s) in ["竖排第一列。第二", "列接着读。"].iter().enumerate() {
        for (j, ch) in s.chars().enumerate() { c += &format!("BT /F1 14 Tf {} {} Td <{}> Tj ET ", 300 - 20 * k, 780 - 14 * j as i32, hex(&ch.to_string())) }
    }
    assert_eq!(text_of(song(&c, "UniGB-UCS2-H")), "竖排第一列。第二\n列接着读。");
}

#[test]
fn turned_text() {
    // A line turned 90° (up the page, as a spine label or a rotated table header) reads as one line,
    // and so does one at 30°; neither breaks into letters.
    let c = format!("BT /F1 14 Tf 0 1 -1 0 300 200 Tm (Up the page) Tj ET BT /F1 14 Tf 0.866 0.5 -0.5 0.866 100 500 Tm (At thirty degrees) Tj ET {}", at(72, 760, "Upright"));
    let t = page(&c);
    for want in ["Upright", "Up the page", "At thirty degrees"] { assert!(t.lines().any(|l| l == want), "{want:?} in {t:?}") }
    // On a page turned with /Rotate the text comes out the same as on an upright one.
    let d = open(rotated());
    assert_eq!(d.text(1).unwrap().text, d.text(0).unwrap().text);
}

#[test]
fn table_rows_read_across() {
    // Narrow columns (under 6 em): a row is a line.
    let mut c = String::new();
    for (r, row) in [["Name", "Qty", "Price"], ["Apple", "3", "1.20"], ["Pear", "10", "0.80"]].iter().enumerate() {
        for (k, cell) in row.iter().enumerate() { c += &at(72 + 60 * k as i32, 700 - 14 * r as i32, cell) }
    }
    assert_eq!(page(&c), "Name Qty Price\nApple 3 1.20\nPear 10 0.80");
}

#[test]
fn ruled_table_reads_by_row() {
    // Wide columns (more than 6 em) with lines drawn between the rows, as browsers print a table's
    // borders: a row at a time, a cell's lines in order.
    let mut c = String::from("0.5 w 60 714 m 520 714 l S 60 686 m 520 686 l S 1 0 0 rg 60 657.5 460 1 re f ");
    c += &at(72, 718, "Quarterly figures"); c += &at(272, 718, "Revenue in total");
    c += &at(72, 700, "First quarter"); c += &at(272, 700, "one hundred and"); c += &at(272, 690, "twenty thousand");
    c += &at(72, 670, "Second quarter"); c += &at(272, 670, "ninety");
    // Cells on one baseline are joined with a space, as Preview copies them.
    assert_eq!(page(&c), "Quarterly figures Revenue in total\nFirst quarter one hundred and\ntwenty thousand\nSecond quarter ninety");
}

/// What still goes wrong, kept as tests so a fix shows up: each asserts today's output.
#[test]
fn known_wrong() {
    // Right-to-left scripts come out in drawing order, which is visual order for most writers.
    let font = "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding << /Type /Encoding /Differences [1 /afii57409 2 /afii57425 3 /afii57414] >> >>";
    let b = file(&doc(&[(b"BT /F1 11 Tf 72 700 Td (\\003\\002\\001) Tj ET".as_slice(), A4)], "/Font << /F1 3 0 R >>", vec![Plain(font.into())], ""), false);
    let t = text_of(b);
    assert_eq!(t.chars().count(), 3, "{t:?}");
    // A table with wide columns (6 em or more) reads column by column.
    let mut c = String::new();
    for (r, row) in [["Quarterly figures", "Revenue in total"], ["First quarter", "one hundred"]].iter().enumerate() {
        for (k, cell) in row.iter().enumerate() { c += &at(72 + 200 * k as i32, 700 - 14 * r as i32, cell) }
    }
    assert_eq!(page(&c), "Quarterly figures\nFirst quarter\nRevenue in total\none hundred");
}
