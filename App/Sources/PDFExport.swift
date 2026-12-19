import AppKit
import PDFKit
import WebKit
import WriterKit

/// PDF of the preview on A4: WebKit lays out and pages the document (its print CSS hides the web header and footer),
/// then every page gets the brand's header (logo or name, top left), footer (left, middle, right; the page number
/// where it says "n/N"). Without branding, just the page number.
@MainActor
enum PDFExport {
    private static let side: CGFloat = 56
    private static let band: CGFloat = 84

    static func export(_ webView: WKWebView?, brand: Brand?, to url: URL) async throws {
        guard let webView, let window = webView.window else { throw CocoaError(.fileWriteUnknown) }
        let pages = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString + ".pdf")
        defer { try? FileManager.default.removeItem(at: pages) }
        try await printPages(webView, window: window, to: pages)
        let logo = await logoImage(brand)
        try stamp(pages, brand: brand, logo: logo, to: url)
    }

    private static func printPages(_ webView: WKWebView, window: NSWindow, to url: URL) async throws {
        let info = NSPrintInfo(dictionary: [.jobSavingURL: url])
        info.jobDisposition = .save
        info.paperSize = NSSize(width: 595, height: 842)
        (info.leftMargin, info.rightMargin, info.topMargin, info.bottomMargin) = (side, side, band, band)
        info.horizontalPagination = .fit
        info.isVerticallyCentered = false
        let operation = webView.printOperation(with: info)
        operation.showsPrintPanel = false
        operation.showsProgressPanel = false
        operation.view?.frame = webView.bounds
        let delegate = PrintDelegate()
        let done: Bool = await withCheckedContinuation { continuation in
            delegate.finished = { continuation.resume(returning: $0) }
            let didRun = #selector(PrintDelegate.printOperationDidRun(_:success:contextInfo:))
            operation.runModal(for: window, delegate: delegate, didRun: didRun, contextInfo: nil)
        }
        guard done else { throw CocoaError(.fileWriteUnknown) }
    }

    private static func logoImage(_ brand: Brand?) async -> NSImage? {
        guard let brand, !brand.logoURL.isEmpty, let url = URL(string: brand.logoURL),
              let data = try? await URLSession.shared.data(from: url).0 else { return nil }
        return NSImage(data: data)
    }

    /// Draws every page of `source` into `url` with the header and footer on top.
    private static func stamp(_ source: URL, brand: Brand?, logo: NSImage?, to url: URL) throws {
        guard let document = PDFDocument(url: source), var box = document.page(at: 0)?.bounds(for: .mediaBox),
              let context = CGContext(url as CFURL, mediaBox: &box, nil) else { throw CocoaError(.fileWriteUnknown) }
        NSGraphicsContext.current = NSGraphicsContext(cgContext: context, flipped: false)
        defer { NSGraphicsContext.current = nil }
        let small: [NSAttributedString.Key: Any] = [.font: NSFont.systemFont(ofSize: 7.5), .foregroundColor: NSColor.gray]
        for index in 0..<document.pageCount {
            guard let page = document.page(at: index) else { continue }
            context.beginPDFPage(nil)
            page.draw(with: .mediaBox, to: context)
            if let brand {
                decorate(box, brand: brand, logo: logo)
            }
            let (number, pages) = (index + 1, document.pageCount)
            let parts = brand?.footerParts(page: number, of: pages) ?? [[], [], ["\(number)/\(pages)"]]
            footer(box, parts, rule: brand.map { NSColor(hex: $0.primary) }, attributes: small)
            context.endPDFPage()
        }
        context.closePDF()
    }

    private static func decorate(_ box: CGRect, brand: Brand, logo: NSImage?) {
        let primary = NSColor(hex: brand.primary)
        if let logo, logo.size.height > 0 {
            let height: CGFloat = 26
            let width = min(logo.size.width * height / logo.size.height, 220)
            logo.draw(in: NSRect(x: side, y: box.maxY - 30 - height, width: width, height: height))
        } else {
            let name = NSAttributedString(string: brand.name, attributes: [.font: NSFont.boldSystemFont(ofSize: 14),
                                                                          .foregroundColor: primary])
            name.draw(at: NSPoint(x: side, y: box.maxY - 50))
        }
        primary.setFill()
        NSRect(x: side, y: box.maxY - band + 16, width: box.width - 2 * side, height: 1.5).fill()
    }

    /// Left, centred and right parts, top-aligned, under a thin `rule` line in the brand's colour.
    private static func footer(_ box: CGRect, _ parts: [[String]], rule: NSColor?,
                               attributes: [NSAttributedString.Key: Any]) {
        let rows = parts.map(\.count).max() ?? 0
        guard rows > 0 else { return }
        let width = box.width - 2 * side
        for (column, lines) in parts.enumerated() {
            for (row, line) in lines.enumerated() {
                let text = NSAttributedString(string: line, attributes: attributes)
                let x = side + (width - text.size().width) * CGFloat(column) / 2
                text.draw(at: NSPoint(x: x, y: 30 + CGFloat(rows - 1 - row) * 10))
            }
        }
        guard let rule else { return }
        rule.setFill()
        NSRect(x: side, y: 30 + CGFloat(rows) * 10 + 4, width: width, height: 0.5).fill()
    }
}

private final class PrintDelegate: NSObject {
    var finished: ((Bool) -> Void)?

    @objc func printOperationDidRun(_ operation: NSPrintOperation, success: Bool, contextInfo: UnsafeMutableRawPointer?) {
        finished?(success)
    }
}

extension NSColor {
    /// "#RRGGBB" → colour (black for anything else).
    convenience init(hex: String) {
        let v = Int(hex.dropFirst(), radix: 16) ?? 0
        self.init(srgbRed: CGFloat(v >> 16 & 0xFF) / 255, green: CGFloat(v >> 8 & 0xFF) / 255,
                  blue: CGFloat(v & 0xFF) / 255, alpha: 1)
    }
}
