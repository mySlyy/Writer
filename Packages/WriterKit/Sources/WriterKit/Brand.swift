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
    /// Font family names (shipped with the app, or copied from Google Fonts at approval); "" = system font.
    public var bodyFont: String
    public var monoFont: String
    /// https: or data: URL; "" = the brand name as a word mark.
    public var logoURL: String
    /// Address, contact and legal lines for the page footer.
    public var footerLines: [String]
    /// What was taken from the website, when and from where; nil for built-in and hand-made brands.
    public var approval: Approval?

    public init(id: String = UUID().uuidString, name: String, website: String = "", primary: String,
                secondary: String, ink: String = "#1A1A1A", bodyFont: String = "", monoFont: String = "",
                logoURL: String = "", footerLines: [String] = [], approval: Approval? = nil) {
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
        self.approval = approval
    }

    public var isBuiltIn: Bool { Self.builtIn.contains { $0.id == id } }
    /// Usable unless its approval was revoked (built-in and hand-made brands have none).
    public var isUsable: Bool { approval?.revoked == nil }
}

/// The one-time approval of an imported brand: kept with the brand, shown in Settings, revocable.
public struct Approval: Codable, Hashable {
    public var url: String
    public var date: Date
    /// One line per item taken, e.g. "Colours: #0077B5, #005A8C, #0F172A".
    public var taken: [String]
    /// When the user withdrew the approval; the record stays, and approving again clears this.
    public var revoked: Date?

    public init(url: String, date: Date, taken: [String], revoked: Date? = nil) {
        self.url = url
        self.date = date
        self.taken = taken
        self.revoked = revoked
    }
}

public extension Brand {
    /// Slyy: Mailr's look (petrol signature colour, Slyy blue links, Hanken Grotesk + Martian Mono).
    static let slyy = Brand(id: "slyy", name: "Slyy", website: "https://slyy.ai", primary: "#1F5F6B",
                            secondary: "#2B3BFF", ink: "#0A0A0A", bodyFont: "Hanken Grotesk", monoFont: "Martian Mono")
    /// Simplify-ERP™ as published on simplify-erp.de (stylesheet, logo, Impressum), read December 2026.
    static let simplifyERP = Brand(
        id: "simplify-erp", name: "Simplify-ERP™", website: "https://simplify-erp.de", primary: "#0077B5",
        secondary: "#005A8C", ink: "#0F172A", bodyFont: "Source Sans Pro", monoFont: "Fira Code",
        logoURL: "https://simplify-erp.de/images/brand/simplify-erp-logo.webp",
        footerLines: ["Simplify-ERP™ eine Marke der Wapsol GmbH · Industriestrasse 24b, D-70565 Stuttgart",
                      "Telefon: +49-711-7947-2394 · E-Mail: kontakt@simplify-erp.de",
                      "Handelsregister: Amtsgericht Stuttgart · HRB 22736 · USt-IdNr.: DE215101721"])
    static let builtIn = [simplifyERP, slyy]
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
