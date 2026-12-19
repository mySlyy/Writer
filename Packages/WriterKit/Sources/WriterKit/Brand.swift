import Foundation

/// A corporate identity for the preview and the PDF: colours, fonts, logo, footer lines.
public struct Brand: Codable, Identifiable, Hashable {
    public var id: String
    public var name: String
    public var website: String
    /// Headings, rules, table heads (#RRGGBB).
    public var primary: String
    /// Links.
    public var secondary: String
    /// Body text.
    public var ink: String
    /// Font family names (shipped with the app, or copied from Google Fonts at import); "" = system font.
    public var bodyFont: String
    public var monoFont: String
    /// https: or data: URL; "" = the brand name as a word mark.
    public var logoURL: String
    /// The footer's left lines: address, contact and legal lines.
    public var footerLines: [String]
    /// The footer's middle and right lines; nil: none in the middle, the page number ("n/N") on the right.
    public var footerMiddle: [String]?
    public var footerRight: [String]?
    /// Switched off in Settings: kept, but not offered (nil = active, as for brands stored before the switch).
    public var inactive: Bool?

    public init(id: String = UUID().uuidString, name: String, website: String = "", primary: String,
                secondary: String, ink: String = "#1A1A1A", bodyFont: String = "", monoFont: String = "",
                logoURL: String = "", footerLines: [String] = []) {
        self.id = id
        self.name = name
        self.website = website
        self.primary = primary
        self.secondary = secondary
        self.ink = ink
        self.bodyFont = bodyFont
        self.monoFont = monoFont
        self.logoURL = logoURL
        self.footerLines = footerLines
    }

    /// The footer's left (`footerLines`: address and legal lines from an import), middle and right lines.
    public var footerColumns: [[String]] {
        get { [footerLines, footerMiddle ?? [], footerRight ?? ["n/N"]] }
        set { (footerLines, footerMiddle, footerRight) = (newValue[0], newValue[1], newValue[2]) }
    }
    /// The footer as page `page` of `pages` shows it: blank lines left out, "n/N" as the page number ("1/3").
    public func footerParts(page: Int = 1, of pages: Int = 1) -> [[String]] {
        footerColumns.map { lines in
            lines.filter { !$0.trimmed.isEmpty }.map { $0.replacingOccurrences(of: "n/N", with: "\(page)/\(pages)") }
        }
    }

    public var isBuiltIn: Bool { Self.builtIn.contains { $0.id == id } }
    /// Usable unless switched off.
    public var isUsable: Bool { inactive != true }
}

public extension Brand {
    /// Slyy: Mailr's look (petrol signature colour, Slyy blue links, Hanken Grotesk + Martian Mono).
    static let slyy = Brand(id: "slyy", name: "Slyy", website: "https://slyy.ai", primary: "#1F5F6B",
                            secondary: "#2B3BFF", ink: "#0A0A0A", bodyFont: "Hanken Grotesk", monoFont: "Martian Mono")
    static let builtIn = [slyy]
}

/// The user's brands in one JSON file; built-in brands are not stored, only imported and edited ones.
public struct BrandStore {
    public let file: URL
    public private(set) var custom: [Brand]

    public init(file: URL) {
        self.file = file
        let data = try? Data(contentsOf: file)
        custom = data.flatMap { try? Self.decoder.decode([Brand].self, from: $0) } ?? []
    }

    /// Built-in brands first, then the user's own (usable or not: Settings shows all).
    public var all: [Brand] { Brand.builtIn + custom }
    public var usable: [Brand] { all.filter(\.isUsable) }

    public func brand(id: String) -> Brand? { all.first { $0.id == id } }

    /// The brand to use for an id: itself while usable, else Slyy (a deleted or switched-off default falls back).
    public func usableBrand(id: String) -> Brand { usable.first { $0.id == id } ?? .slyy }

    /// Adds or replaces a brand (by id) and writes the file.
    public mutating func save(_ brand: Brand) throws {
        guard !brand.isBuiltIn else { return }
        if let i = custom.firstIndex(where: { $0.id == brand.id }) {
            custom[i] = brand
        } else {
            custom.append(brand)
        }
        try write()
    }

    public mutating func remove(id: String) throws {
        custom.removeAll { $0.id == id }
        try write()
    }

    private func write() throws {
        try FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        encoder.dateEncodingStrategy = .iso8601
        try encoder.encode(custom).write(to: file, options: .atomic)
    }

    private static let decoder: JSONDecoder = {
        let d = JSONDecoder()
        d.dateDecodingStrategy = .iso8601
        return d
    }()
}
