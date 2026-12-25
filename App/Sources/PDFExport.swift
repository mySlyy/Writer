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

    static func export(_ webView: WKWebView?, brand: Brand?, mark: String) async throws -> Data {
        guard let webView, let window = webView.window else { throw CocoaError(.fileWriteUnknown) }
        let pages = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString + ".pdf")
        defer { try? FileManager.default.removeItem(at: pages) }
        try await printPages(webView, window: window, to: pages)
        return try stamp(pages, brand: brand, logo: await logoImage(brand), mark: mark)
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

    /// Every page of `source` with header, footer and `mark` as Creator, in memory: no file is touched before it is whole.
    private static func stamp(_ source: URL, brand: Brand?, logo: NSImage?, mark: String) throws -> Data {
        let pdf = NSMutableData(), info = [kCGPDFContextCreator: mark] as CFDictionary
        guard let document = PDFDocument(url: source), var box = document.page(at: 0)?.bounds(for: .mediaBox),
              let consumer = CGDataConsumer(data: pdf as CFMutableData),
              let context = CGContext(consumer: consumer, mediaBox: &box, info) else { throw CocoaError(.fileWriteUnknown) }
        NSGraphicsContext.current = NSGraphicsContext(cgContext: context, flipped: false)
        defer { NSGraphicsContext.current = nil }
        for index in 0..<document.pageCount {
            guard let page = document.page(at: index) else { continue }
            context.beginPDFPage(nil)
            page.draw(with: .mediaBox, to: context)
            if let brand {
                decorate(box, brand: brand, logo: logo)
            }
            // No brand: the template's footer, just the page number.
            let parts = (brand ?? .template).footerParts(page: index + 1, of: document.pageCount)
            footer(box, parts, rule: brand.map { NSColor(hex: $0.primary) })
            context.endPDFPage()
        }
        context.closePDF()
        return pdf as Data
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
    private static func footer(_ box: CGRect, _ parts: [[String]], rule: NSColor?) {
        let small: [NSAttributedString.Key: Any] = [.font: NSFont.systemFont(ofSize: 7.5), .foregroundColor: NSColor.gray]
        let rows = parts.map(\.count).max() ?? 0
        guard rows > 0 else { return }
        let width = box.width - 2 * side
        for (column, lines) in parts.enumerated() {
            for (row, line) in lines.enumerated() {
                let text = NSAttributedString(string: line, attributes: small)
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
        let c = hex.rgb.map { CGFloat($0) / 255 }
        self.init(srgbRed: c[0], green: c[1], blue: c[2], alpha: 1)
    }
}
