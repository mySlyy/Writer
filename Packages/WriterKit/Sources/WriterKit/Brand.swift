import Foundation

/// A corporate identity for the preview and the PDF: colours, fonts, logo, footer lines.
public struct Brand: Codable, Identifiable, Hashable {
    public var id = UUID().uuidString
    public var name: String
    public var website = ""
    /// Headings, rules, table heads (#RRGGBB).
    public var primary: String
    /// Links.
    public var secondary: String
    /// Body text.
    public var ink = "#1A1A1A"
    /// Font family names (shipped with the app, or copied for brands imported earlier); "" = system font.
    public var bodyFont = ""
    public var monoFont = ""
    /// https: or data: URL; "" = the brand name as a word mark.
    public var logoURL = ""
    /// The footer's left lines: address, contact and legal lines.
    public var footerLines: [String] = []
    /// The footer's middle and right lines; nil: none in the middle, the page number ("n/N") on the right.
    public var footerMiddle: [String]?
    public var footerRight: [String]?
    /// Switched off in Settings: kept, but not offered (nil = active, as for brands stored before the switch).
    public var inactive: Bool?

    /// The footer's left (`footerLines`: address and legal lines), middle and right lines.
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

    /// Usable unless switched off.
    public var isUsable: Bool { inactive != true }
}

public extension Brand {
    /// Where New Brand starts when no brand is selected: the fonts that ship with the app.
    static let template = Brand(name: "New Brand", primary: "#1F5F6B", secondary: "#2B3BFF", ink: "#0A0A0A",
                                bodyFont: "Hanken Grotesk", monoFont: "Martian Mono")
}

/// The user's brands in one JSON file (usable or not: Settings shows all).
public struct BrandStore {
    public let file: URL
    public private(set) var all: [Brand]

    public init(file: URL) {
        self.file = file
        let data = try? Data(contentsOf: file)
        all = data.flatMap { try? JSONDecoder().decode([Brand].self, from: $0) } ?? []
    }

    public var usable: [Brand] { all.filter(\.isUsable) }

    public func brand(id: String) -> Brand? { all.first { $0.id == id } }

    /// The brand to use for an id: itself while usable, else the first usable one (a deleted or switched-off
    /// default falls back); nil when there is none.
    public func usableBrand(id: String) -> Brand? { usable.first { $0.id == id } ?? usable.first }

    /// Adds or replaces a brand (by id) and writes the file.
    public mutating func save(_ brand: Brand) throws {
        if let i = all.firstIndex(where: { $0.id == brand.id }) {
            all[i] = brand
        } else {
            all.append(brand)
        }
        try write()
    }

    public mutating func remove(id: String) throws {
        all.removeAll { $0.id == id }
        try write()
    }

    private func write() throws {
        try FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        try encoder.encode(all).write(to: file, options: .atomic)
    }
}
