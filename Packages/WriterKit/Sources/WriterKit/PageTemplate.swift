import Foundation

/// The page around the rendered Markdown, shared by the preview and the PDF. With branding applied: the brand's
/// colours and fonts (embedded from `fonts`: nothing loads from Google), a header (logo top left) and a footer
/// (address and legal lines). The PDF draws header and footer on every page itself, so print hides them here.
public enum PageTemplate {
    public static func html(markdown: String, title: String, brand: Brand?,
                            fonts: FontLibrary = FontLibrary(folders: [])) -> String {
        let faces = fonts.faces([brand?.bodyFont, brand?.monoFont].compactMap { $0.map(safeFont) })
        return """
        <!DOCTYPE html>
        <html><head><meta charset="utf-8"><title>\(title.htmlEscaped)</title>
        <style>\(faces)\n\(css(brand))</style></head>
        <body>\(brand.map(header) ?? "")
        <main>\(Markdown.html(markdown))</main>
        \(brand.map(footer) ?? "")</body></html>
        """
    }

    static func header(_ brand: Brand) -> String {
        let mark = brand.logoURL.isEmpty ? "<span>\(brand.name.htmlEscaped)</span>"
            : "<img src=\"\(brand.logoURL.htmlEscaped)\" alt=\"\(brand.name.htmlEscaped)\">"
        return "<header class=\"brand\">\(mark)</header>"
    }

    /// Left, middle and right parts, one line per `<br>`.
    static func footer(_ brand: Brand) -> String {
        let parts = brand.footerParts()
        guard parts.contains(where: { !$0.isEmpty }) else { return "" }
        let columns = parts.map { "<div>\($0.map(\.htmlEscaped).joined(separator: "<br>"))</div>" }
        return "<footer class=\"brand\">\(columns.joined())</footer>"
    }

    static func css(_ brand: Brand?) -> String {
        let body = brand.map { safeFont($0.bodyFont) }.flatMap { $0.isEmpty ? nil : "'\($0)', " } ?? ""
        let mono = brand.map { safeFont($0.monoFont) }.flatMap { $0.isEmpty ? nil : "'\($0)', " } ?? ""
        return """
        :root { --primary: \(safeColour(brand?.primary, "#1A1A1A")); --secondary: \(safeColour(brand?.secondary, "#0B57D0"));
          --ink: \(safeColour(brand?.ink, "#1A1A1A")); }
        body { font: 15px/1.55 \(body)-apple-system, "Helvetica Neue", sans-serif; color: var(--ink);
          margin: 0; padding: 28px 36px; }
        header.brand { border-bottom: 2px solid var(--primary); padding-bottom: 10px; margin-bottom: 24px; }
        header.brand img { height: 36px; }
        header.brand span { font-size: 20px; font-weight: 700; color: var(--primary); }
        footer.brand { border-top: 1px solid var(--primary); margin-top: 32px; padding-top: 8px;
          font-size: 10px; color: #666; display: flex; gap: 16px; }
        footer.brand div { flex: 1; }
        footer.brand div:nth-child(2) { text-align: center; }
        footer.brand div:nth-child(3) { text-align: right; }
        h1, h2, h3, h4, h5, h6 { color: var(--primary); line-height: 1.25; }
        a { color: var(--secondary); }
        code, pre { font-family: \(mono)ui-monospace, Menlo, monospace; font-size: 0.9em; }
        pre { background: #F4F5F6; padding: 10px 12px; overflow-x: auto; }
        blockquote { margin: 0 0 1em; border-left: 3px solid var(--primary); padding-left: 12px; color: #555; }
        table { border-collapse: collapse; }
        th, td { border: 1px solid #DDD; padding: 4px 8px; }
        th { background: var(--primary); color: #FFF; }
        hr { border: 0; border-top: 1px solid var(--primary); }
        img { max-width: 100%; }
        li.task { list-style: none; }
        li.task input { margin-left: -1.4em; }
        @media print {
          header.brand, footer.brand { display: none; }
          body { padding: 0; }
        }
        """
    }

    /// Only #RRGGBB reaches the CSS.
    static func safeColour(_ hex: String?, _ fallback: String) -> String {
        guard let hex, hex.count == 7, hex.hasPrefix("#"), Int(hex.dropFirst(), radix: 16) != nil else { return fallback }
        return hex
    }

    /// Only letters, digits and spaces reach the CSS and the font URL.
    static func safeFont(_ name: String) -> String {
        String(name.filter { $0.isLetter || $0.isNumber || $0 == " " }).trimmed
    }
}
