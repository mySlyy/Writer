import Foundation

/// Builds a brand from a website: its home page (+ up to two of its stylesheets) and one imprint page.
/// Fetching is injected, so tests run on fixtures. The result carries an `Approval` listing what was taken;
/// the app shows it and stores the brand only when the user approves.
public struct BrandImporter {
    /// What to take from the site (toggles in Settings).
    public struct Options: Codable, Equatable {
        public var logo = true
        public var colours = true
        public var fonts = true
        public var footer = true

        public init() {}
    }

    public typealias Fetch = (URL) async throws -> String
    /// A logo image's pixels as 0xRRGGBBAA (the app decodes images); nil when the format can't be read.
    public typealias LogoPixels = (URL) async throws -> [UInt32]?
    let fetch: Fetch
    let logoPixels: LogoPixels?

    public init(fetch: @escaping Fetch, logoPixels: LogoPixels? = nil) {
        self.fetch = fetch
        self.logoPixels = logoPixels
    }

    public func importBrand(from site: URL, options: Options, now: Date = Date()) async throws -> Brand {
        let (home, css) = try await pageAndStyles(site, styles: options.colours || options.fonts)
        var brand = Brand(name: Self.siteName(home, site: site), website: site.absoluteString,
                          primary: "#333333", secondary: "#333333")
        var taken = ["Name: \(brand.name)"]
        if options.logo, let logo = Self.logo(home, base: site) {
            brand.logoURL = logo.absoluteString
            taken.append("Logo: \(brand.logoURL)")
        }
        if options.colours, let c = await brandColours(home: home, css: css, site: site) {
            (brand.primary, brand.secondary, brand.ink) = c
            taken.append("Colours: \(c.0), \(c.1), \(c.2)")
        }
        if options.fonts {
            let fonts = await googleFonts(Self.fontCandidates(css))
            brand.bodyFont = fonts.first { !Self.isMono($0) } ?? ""
            brand.monoFont = fonts.first(where: Self.isMono) ?? ""
            taken.append("Fonts (copied from Google Fonts once, at approval): "
                         + (brand.bodyFont.isEmpty ? "–" : brand.bodyFont) + ", "
                         + (brand.monoFont.isEmpty ? "–" : brand.monoFont))
        }
        if options.footer {
            let imprint = Self.imprintLink(home, base: site)
            let page = imprint == nil ? nil : try? await fetch(imprint!)
            brand.footerLines = Self.footerLines(page ?? Self.footerElement(home) ?? "")
            let source = page == nil ? site.absoluteString : imprint!.absoluteString
            taken.append("Footer: \(brand.footerLines.count) lines from \(source)")
        }
        brand.approval = Approval(url: site.absoluteString, date: now, taken: taken)
        return brand
    }

    /// The site's current colours, read as an import reads them (a brand's Refresh in Settings).
    public func colours(of site: URL) async throws -> (primary: String, secondary: String, ink: String)? {
        let (home, css) = try await pageAndStyles(site)
        return await brandColours(home: home, css: css, site: site)
    }

    /// The logo's own colours when it can be read: a site's CSS is often a generic UI palette (simplify-erp.de:
    /// a UI blue, while its logo is teal and coral). Else, and for the text colour, the CSS.
    private func brandColours(home: String, css: String, site: URL) async -> (primary: String, secondary: String,
                                                                               ink: String)? {
        let fromCSS = Self.colours(css, home: home)
        guard let logo = Self.logo(home, base: site), let read = logoPixels,
              let pixels = try? await read(logo), let primary = Self.logoColours(pixels).first else { return fromCSS }
        let secondary = Self.logoColours(pixels).dropFirst().first ?? fromCSS?.1 ?? primary
        return (primary, secondary, fromCSS?.2 ?? "#1A1A1A")
    }

    /// A logo's colours, most used first: opaque pixels that are not white, grey or black, with near shades
    /// (anti-aliasing) merged into the colour they belong to; colours under 2 % of the logo are left out.
    static func logoColours(_ pixels: [UInt32]) -> [String] {
        var counts: [UInt32: Int] = [:]
        for p in pixels where p & 0xFF > 200 {
            counts[p >> 8, default: 0] += 1
        }
        var picked: [(rgb: [Int], count: Int)] = []
        for (rgb, n) in counts.sorted(by: { $0.value != $1.value ? $0.value > $1.value : $0.key < $1.key }) {
            let c = [Int(rgb >> 16 & 0xFF), Int(rgb >> 8 & 0xFF), Int(rgb & 0xFF)]
            guard c.max()! - c.min()! >= 24, c.min()! < 230 else { continue }
            if let i = picked.firstIndex(where: { zip($0.rgb, c).map { abs($0 - $1) }.max()! < 40 }) {
                picked[i].count += n
            } else {
                picked.append((c, n))
            }
        }
        let total = counts.values.reduce(0, +)
        return picked.filter { $0.count * 50 >= total }.sorted { $0.count > $1.count }
            .map { String(format: "#%02X%02X%02X", $0.rgb[0], $0.rgb[1], $0.rgb[2]) }
    }

    /// The home page, and the CSS to read colours and fonts from: the page with its first two stylesheets.
    private func pageAndStyles(_ site: URL, styles: Bool = true) async throws -> (home: String, css: String) {
        let home = try await fetch(site)
        var css = home
        for sheet in Self.links(home, base: site, rel: "stylesheet").prefix(styles ? 2 : 0) {
            css += (try? await fetch(sheet)) ?? ""
        }
        return (home, css)
    }

    /// The candidates that Google Fonts serves (free to embed); at most six are checked.
    private func googleFonts(_ candidates: [String]) async -> [String] {
        var found: [String] = []
        for name in candidates.prefix(6) {
            let query = name.replacingOccurrences(of: " ", with: "+")
            guard let url = URL(string: "https://fonts.googleapis.com/css2?family=\(query)") else { continue }
            // Unknown families get a generic "/l/font?kit=" stand-in; real ones are served from /s/<family>/.
            if let css = try? await fetch(url), css.contains("fonts.gstatic.com/s/") { found.append(name) }
        }
        return found
    }

    // MARK: Parsing (static, tested on fixtures)

    static func isMono(_ font: String) -> Bool {
        font.range(of: "mono|code", options: [.regularExpression, .caseInsensitive]) != nil
    }

    private static let tag = NSRegularExpression(constant: "<(img|link|meta)\\b([^>]*)>")
    private static let attribute = NSRegularExpression(constant: "([\\w:-]+)\\s*=\\s*(?:\"([^\"]*)\"|'([^']*)')")

    /// Attributes of every <img>, <link> and <meta> tag, keys lowercased, with "tag" for the tag's name.
    static func tags(_ html: String) -> [[String: String]] {
        tag.allGroups(html).map { g in
            var attrs = ["tag": g[1].lowercased()]
            for a in attribute.allGroups(g[2]) { attrs[a[1].lowercased()] = a[2] + a[3] }
            return attrs
        }
    }

    static func siteName(_ html: String, site: URL) -> String {
        if let name = tags(html).first(where: { $0["property"] == "og:site_name" })?["content"], !name.isEmpty {
            return decode(name)
        }
        let title = NSRegularExpression(constant: "(?is)<title[^>]*>(.*?)</title>").groups(html)?[1] ?? ""
        let first = title.components(separatedBy: " | ")[0].components(separatedBy: " – ")[0]
        return first.trimmed.isEmpty ? site.host ?? site.absoluteString : decode(first.trimmed)
    }

    static func links(_ html: String, base: URL, rel: String) -> [URL] {
        tags(html).filter { $0["tag"] == "link" && ($0["rel"] ?? "").lowercased().contains(rel) }
            .compactMap { $0["href"].flatMap { URL(string: $0, relativeTo: base)?.absoluteURL } }
            .filter { $0.host != "fonts.googleapis.com" }
    }

    /// An image whose source, alt text, class or id says "logo"; else the touch icon; else the share image.
    static func logo(_ html: String, base: URL) -> URL? {
        let all = tags(html)
        let named = all.first { t in
            (t["tag"] == "img" || t["tag"] == "link") && t.values.joined(separator: " ").lowercased().contains("logo")
        }
        let src = named.flatMap { $0["src"] ?? $0["href"] }
            ?? all.first { $0["rel"] == "apple-touch-icon" }?["href"]
            ?? all.first { $0["property"] == "og:image" }?["content"]
        return src.flatMap { URL(string: $0, relativeTo: base)?.absoluteURL }
    }

    private static let hexColour = NSRegularExpression(constant: "(?<![&\\w])#([0-9a-fA-F]{6}|[0-9a-fA-F]{3})\\b")
    private static let rgbColour = NSRegularExpression(constant: "rgba?\\(\\s*(\\d+)[\\s,]+(\\d+)[\\s,]+(\\d+)\\s*\\)")

    /// Primary: the page's theme-color, else its most used strong colour; secondary: the next strong colour;
    /// ink: the most used dark colour.
    static func colours(_ css: String, home: String) -> (String, String, String)? {
        var counts: [String: Int] = [:]
        for g in hexColour.allGroups(css) {
            let h = g[1].count == 3 ? g[1].map { "\($0)\($0)" }.joined() : g[1]
            counts["#" + h.uppercased(), default: 0] += 1
        }
        for g in rgbColour.allGroups(css) {
            let rgb = g[1...3].compactMap { Int($0) }.map { min($0, 255) }
            counts[String(format: "#%02X%02X%02X", rgb[0], rgb[1], rgb[2]), default: 0] += 1
        }
        let ranked = counts.sorted { $0.value != $1.value ? $0.value > $1.value : $0.key < $1.key }.map(\.key)
        let strong = ranked.filter { components($0).max()! - components($0).min()! >= 60 }
        let theme = tags(home).first { $0["name"] == "theme-color" }?["content"]?.uppercased()
        guard let primary = theme.flatMap({ $0.count == 7 && hexColour.groups($0) != nil ? $0 : nil }) ?? strong.first
        else { return nil }
        let secondary = strong.first { $0 != primary } ?? primary
        let ink = ranked.first { components($0).max()! < 80 } ?? "#1A1A1A"
        return (primary, secondary, ink)
    }

    private static func components(_ hex: String) -> [Int] {
        let v = Int(hex.dropFirst(), radix: 16) ?? 0
        return [v >> 16 & 0xFF, v >> 8 & 0xFF, v & 0xFF]
    }

    private static let googleFamily = NSRegularExpression(constant: "fonts\\.googleapis\\.com/css2?\\?[^\"')]*")
    private static let fontDeclaration = NSRegularExpression(constant: "(?:--font[\\w-]*|font-family)\\s*:\\s*([^;}]+)")
    private static let generic: Set = ["serif", "sans-serif", "monospace", "cursive", "fantasy", "system-ui", "inherit",
                                       "initial", "-apple-system", "blinkmacsystemfont", "segoe ui", "helvetica",
                                       "helvetica neue", "arial", "georgia", "times new roman", "courier new"]

    /// Font names in order of trust: Google Fonts links, --font-* variables, then font-family rules.
    static func fontCandidates(_ css: String) -> [String] {
        var names: [String] = []
        for link in googleFamily.allGroups(css) {
            for part in link[0].components(separatedBy: "family=").dropFirst() {
                names.append(String(part.prefix { $0 != "&" && $0 != ":" && $0 != "|" }))
            }
        }
        let declarations = fontDeclaration.allGroups(css).sorted { $0[0].hasPrefix("--") && !$1[0].hasPrefix("--") }
        for d in declarations {
            names += d[1].components(separatedBy: ",")
        }
        var seen = Set<String>()
        return names.map { $0.replacingOccurrences(of: "+", with: " ").trimmingCharacters(in: .init(charactersIn: " \"'")) }
            .filter { !$0.isEmpty && !$0.contains("(") && !$0.hasPrefix("ui-") && !generic.contains($0.lowercased()) }
            .filter { seen.insert($0.lowercased()).inserted }
    }

    private static let anchor = NSRegularExpression(
        constant: "(?is)<a\\b[^>]*href\\s*=\\s*[\"']([^\"']+)[\"'][^>]*>(.*?)</a>")
    private static let imprintWord = "impressum|imprint|legal[- ]notice|mentions[- ]l[ée]gales"

    static func imprintLink(_ html: String, base: URL) -> URL? {
        let a = anchor.allGroups(html).first { ($0[1] + " " + $0[2]).range(of: imprintWord, options: [
            .regularExpression, .caseInsensitive]) != nil }
        return a.flatMap { URL(string: $0[1], relativeTo: base)?.absoluteURL }
    }

    static func footerElement(_ html: String) -> String? {
        NSRegularExpression(constant: "(?is)<footer\\b.*?</footer>").groups(html)?[0]
    }

    private static let legalLine = NSRegularExpression(constant: "\\b(GmbH|AG|UG|SE|KG|OHG|e\\.\\s?K\\.|e\\.\\s?V\\.|"
        + "Ltd\\.?|LLC|Inc\\.?|B\\.V\\.)(?!\\w)|\\b\\d{4,5} +\\p{Lu}|(?i:\\b(tel|telefon|phone|fax)\\b.*\\d)|"
        + "\\S+@\\S+\\.\\w+|HRB|HRA|(?i:handelsregister|amtsgericht|registergericht)|(?i:\\bust-?id|\\bvat\\b)")

    /// Address, contact and register lines of an imprint (or footer), as written there; at most eight.
    static func footerLines(_ html: String) -> [String] {
        var seen = Set<String>()
        let lines = visibleText(html).components(separatedBy: "\n").map(\.trimmed)
        return Array(lines.filter { $0.count <= 90 && legalLine.groups($0) != nil && seen.insert($0).inserted }.prefix(8))
    }

    /// Text of a page, one line per block element; scripts, styles and markup removed.
    static func visibleText(_ html: String) -> String {
        let hidden = NSRegularExpression(constant: "(?is)<(script|style|noscript|svg|head|nav)\\b.*?</\\1>")
        var s = hidden.replacing(in: html, with: "")
        s = NSRegularExpression(constant: "(?i)<(br|/?(p|div|li|h[1-6]|tr|td|section|footer|address|ul|ol))\\b[^>]*>")
            .replacing(in: s, with: "\n")
        return decode(NSRegularExpression(constant: "<[^>]*>").replacing(in: s, with: ""))
    }

    static func decode(_ s: String) -> String {
        let named = [("&nbsp;", " "), ("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&amp;", "&")]
        let decoded = named.reduce(s) { $0.replacingOccurrences(of: $1.0, with: $1.1) }
        return NSRegularExpression(constant: "&#(\\d+);").replacing(in: decoded) { g in
            Int(g[1]).flatMap(Unicode.Scalar.init).map { String(Character($0)) } ?? g[0]
        }
    }
}
