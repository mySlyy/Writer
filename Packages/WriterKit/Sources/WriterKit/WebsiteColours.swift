import Foundation

/// A website's brand colours, for a brand's "Refresh Colours from Website" in Settings: its logo's colours where
/// the logo can be read, else its CSS's. Fetching is injected, so tests run on fixtures.
public struct WebsiteColours {
    public typealias Fetch = (URL) async throws -> String
    /// A logo image's pixels as 0xRRGGBBAA (the app decodes images); nil when the format can't be read.
    public typealias LogoPixels = (URL) async throws -> [UInt32]?
    let fetch: Fetch
    let logoPixels: LogoPixels?

    public init(fetch: @escaping Fetch, logoPixels: LogoPixels? = nil) {
        self.fetch = fetch
        self.logoPixels = logoPixels
    }

    /// The site's current colours: headings, links, text. The logo's own colours where it can be read: a site's CSS
    /// is often a generic UI palette (simplify-erp.de: a UI blue, while its logo is teal and coral). Else, and for
    /// the text colour, the CSS.
    public func colours(of site: URL) async throws -> (primary: String, secondary: String, ink: String)? {
        let home = try await fetch(site)
        let css = await home + text(of: Self.links(home, base: site, rel: "stylesheet"))
        let scripts = await text(of: Self.links(home, base: site, rel: "script"))
        let fromCSS = Self.colours(css, home: home)
        guard let logo = Self.logo(home, base: site, scripts: scripts), let found = await logoColours(logo),
              let primary = found.first else { return fromCSS }
        return (primary, found.dropFirst().first ?? fromCSS?.1 ?? primary, fromCSS?.2 ?? "#1A1A1A")
    }

    /// The first two files' text together (one that can't be read counts as empty).
    private func text(of files: [URL]) async -> String {
        var text = ""
        for file in files.prefix(2) {
            text += (try? await fetch(file)) ?? ""
        }
        return text
    }

    /// An SVG logo's colours from its text (macOS can't decode SVG to pixels), else from its pixels.
    private func logoColours(_ url: URL) async -> [String]? {
        if url.pathExtension.lowercased() == "svg" {
            return (try? await fetch(url)).map { Self.strong(Self.ranked($0)) }
        }
        return try? await logoPixels?(url).map(Self.logoColours)
    }

    /// A logo's colours, most used first: opaque pixels that are not white, grey or black, with near shades
    /// (anti-aliasing) merged into the colour they belong to; colours under 2 % of the logo are left out.
    static func logoColours(_ pixels: [UInt32]) -> [String] {
        let counts = Dictionary(pixels.filter { $0 & 0xFF > 200 }.map { ($0 >> 8, 1) }, uniquingKeysWith: +)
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
            .map { hexString($0.rgb) }
    }

    /// [red, green, blue] (0–255) as #RRGGBB.
    private static func hexString(_ rgb: [Int]) -> String {
        String(format: "#%02X%02X%02X", rgb[0], rgb[1], rgb[2])
    }

    // MARK: Parsing (static, tested on fixtures)

    private static let tag = NSRegularExpression(constant: "<(img|link|meta|script)\\b([^>]*)>")
    private static let attribute = NSRegularExpression(constant: "([\\w:-]+)\\s*=\\s*(?:\"([^\"]*)\"|'([^']*)')")

    /// Attributes of every <img>, <link>, <meta> and <script> tag, keys lowercased, with "tag" for the tag's name.
    static func tags(_ html: String) -> [[String: String]] {
        tag.allGroups(html).map { g in
            var attrs = ["tag": g[1].lowercased()]
            for a in attribute.allGroups(g[2]) { attrs[a[1].lowercased()] = a[2] + a[3] }
            return attrs
        }
    }

    /// The page's stylesheets (Google Fonts' left out) or, for rel "script", its own scripts (not analytics').
    static func links(_ html: String, base: URL, rel: String) -> [URL] {
        tags(html).filter { $0["tag"] == "script" ? rel == "script" : ($0["rel"] ?? "").lowercased().contains(rel) }
            .compactMap { ($0["href"] ?? $0["src"]).flatMap { URL(string: $0, relativeTo: base)?.absoluteURL } }
            .filter { rel == "script" ? $0.host == base.host : $0.host != "fonts.googleapis.com" }
    }

    /// A logo image's path or link in a script.
    private static let scriptLogo = NSRegularExpression(
        constant: "(?:https?:)?[\\w/.%:-]*logo[\\w.%-]*\\.(?:png|jpe?g|webp|svg)\\b")

    /// An image whose source, alt text, class or id says "logo"; else one the scripts name (pages built by
    /// JavaScript, e.g. re-cloud.io); else the touch icon; else the share image.
    static func logo(_ html: String, base: URL, scripts: String = "") -> URL? {
        let all = tags(html)
        let named = all.first { t in
            (t["tag"] == "img" || t["tag"] == "link") && t.values.joined(separator: " ").lowercased().contains("logo")
        }
        let src = named.flatMap { $0["src"] ?? $0["href"] }
            ?? scriptLogo.groups(scripts)?[0]
            ?? all.first { $0["rel"] == "apple-touch-icon" }?["href"]
            ?? all.first { $0["property"] == "og:image" }?["content"]
        return src.flatMap { URL(string: $0, relativeTo: base)?.absoluteURL }
    }

    private static let hexColour = NSRegularExpression(constant: "(?<![&\\w])#([0-9a-fA-F]{6}|[0-9a-fA-F]{3})\\b")
    private static let rgbColour = NSRegularExpression(constant: "rgba?\\(\\s*(\\d+)[\\s,]+(\\d+)[\\s,]+(\\d+)\\s*\\)")

    /// Primary: the page's theme-color if strong, else its most used strong colour; secondary: the next strong
    /// colour; ink: the most used dark colour.
    static func colours(_ css: String, home: String) -> (String, String, String)? {
        let ranked = ranked(css), strong = strong(ranked)
        let theme = tags(home).first { $0["name"] == "theme-color" }?["content"]?.uppercased()
        guard let primary = theme.flatMap({ $0.count == 7 ? Self.strong([$0]).first : nil }) ?? strong.first
        else { return nil }
        let secondary = strong.first { $0 != primary } ?? primary
        let ink = ranked.first { $0.rgb.max()! < 80 } ?? "#1A1A1A"
        return (primary, secondary, ink)
    }

    /// Every #hex and rgb() colour in `text` as #RRGGBB, most used first.
    static func ranked(_ text: String) -> [String] {
        let hex = hexColour.allGroups(text).map { g in
            "#" + (g[1].count == 3 ? g[1].map { "\($0)\($0)" }.joined() : g[1]).uppercased()
        }
        let rgb = rgbColour.allGroups(text).map { g in hexString(g[1...3].compactMap { Int($0) }.map { min($0, 255) }) }
        let counts = Dictionary((hex + rgb).map { ($0, 1) }, uniquingKeysWith: +)
        return counts.sorted { $0.value != $1.value ? $0.value > $1.value : $0.key < $1.key }.map(\.key)
    }

    /// Social networks' colours (share and follow icons: LinkedIn, Facebook, X/Twitter, WhatsApp, Instagram, Xing).
    private static let social: Set = ["#0A66C2", "#0077B5", "#1877F2", "#3B5998", "#1DA1F2", "#25D366", "#E4405F", "#026466"]

    /// Strong colours (not white, grey or black), social networks' left out.
    static func strong(_ colours: [String]) -> [String] {
        colours.filter { $0.rgb.max()! - $0.rgb.min()! >= 60 && !social.contains($0) }
    }
}
