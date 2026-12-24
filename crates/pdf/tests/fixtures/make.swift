// Remakes the fixtures that need Core Text and PDFKit (the rest are made by tests/support/mod.rs):
// swift crates/pdf/tests/fixtures/make.swift crates/pdf/tests/fixtures (from the repository's top).
// Chinese with an embedded font (a subset of Xiaolai SC, the board's CJK font, SIL OFL 1.1, which
// allows embedding in documents), then that file with a user password ("quiet", owner "owner") and
// with an owner password only.
import Foundation
import CoreGraphics
import CoreText
import PDFKit

let out = CommandLine.arguments[1]
func pdf(_ name: String, _ pages: Int, _ size: CGSize = CGSize(width: 595, height: 842), _ draw: (CGContext, Int) -> Void) {
    var box = CGRect(origin: .zero, size: size)
    let ctx = CGContext(URL(fileURLWithPath: "\(out)/\(name)") as CFURL, mediaBox: &box, nil)!
    for i in 0..<pages { ctx.beginPDFPage(nil); draw(ctx, i); ctx.endPDFPage() }
    ctx.closePDF()
}
// assets/fonts/excalidraw/Xiaolai-Regular.ttf.zlib is zlib: two header bytes, raw deflate, Adler-32.
let packed = try! Data(contentsOf: URL(fileURLWithPath: "assets/fonts/excalidraw/Xiaolai-Regular.ttf.zlib"))
let ttf = try! (packed.subdata(in: 2..<(packed.count - 4)) as NSData).decompressed(using: .zlib) as Data
let xiaolai = CGFont(CGDataProvider(data: ttf as CFData)!)!
func text(_ ctx: CGContext, _ s: String, _ rect: CGRect, size: CGFloat) {
    let f = CTFontCreateWithGraphicsFont(xiaolai, size, nil, nil)
    let a = NSAttributedString(string: s, attributes: [NSAttributedString.Key(kCTFontAttributeName as String): f])
    let fs = CTFramesetterCreateWithAttributedString(a)
    let frame = CTFramesetterCreateFrame(fs, CFRange(location: 0, length: 0), CGPath(rect: rect, transform: nil), nil)
    CTFrameDraw(frame, ctx)
}
// Chinese only: Xiaolai has no Latin, and Core Text would embed a system font for it.
let zh = "静水流深。这是一份用于测试的中文文档，包含常用汉字、标点符号（，。；：「」）和数字一二三四五。安静是一个本地优先的笔记应用。"
let numerals = ["一", "二", "三", "四", "五"]
pdf("cn-embedded.pdf", 5) { ctx, i in
    text(ctx, "第\(numerals[i])页\n\n" + String(repeating: zh + "\n", count: 18), CGRect(x: 60, y: 60, width: 475, height: 722), size: 14)
}
// encrypted: a user password ("quiet"), and an owner password only (opens with none)
let doc = PDFDocument(url: URL(fileURLWithPath: "\(out)/cn-embedded.pdf"))!
doc.write(to: URL(fileURLWithPath: "\(out)/encrypted-user.pdf"), withOptions: [.userPasswordOption: "quiet", .ownerPasswordOption: "owner"])
doc.write(to: URL(fileURLWithPath: "\(out)/encrypted-owner.pdf"), withOptions: [.ownerPasswordOption: "owner"])
print("ok")
