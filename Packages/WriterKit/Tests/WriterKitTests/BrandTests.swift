import XCTest
@testable import WriterKit

final class BrandTests: XCTestCase {
    private let site = URL(string: "https://acme.example/")!
    private let home = """
    <html><head><title>ACME Tools | Home</title><meta name="theme-color" content="#d1002a">
    <link rel="stylesheet" href="/main.css"><link rel="apple-touch-icon" href="/touch.png">
    <link href="https://fonts.googleapis.com/css2?family=Open+Sans:wght@400;700&display=swap" rel="stylesheet">
    </head><body><img class="site-logo" src="img/acme.svg" alt="ACME">
    <a href="/de/impressum">Impressum</a><footer><p>ACME GmbH</p></footer></body></html>
    """
    private let stylesheet = """
    :root { --font-mono: 'JetBrains Mono', monospace; }
    body { font-family: "Comic Neue", Arial, sans-serif; color: #222; }
    a { color: #0055aa; } .btn { background: rgb(0, 85, 170); } h1 { color: #222; } .x { color: #fafafa; }
    """
    private let imprint = """
    <nav>Home</nav><h1>Impressum</h1><p>ACME Tools GmbH<br>Hauptstraße 1, 10115 Berlin</p>
    <p>Telefon: +49 30 123456<br>E-Mail: info@acme.example</p><p>Amtsgericht Berlin, HRB 12345<br>
    USt-IdNr.: DE123456789</p><p>Wir freuen uns auf Ihren Besuch &amp; Ihre Fragen.</p>
    <script>var phone = "Tel 1";</script>
    """

    private func importer(fetched: @escaping (URL) -> Void = { _ in }) -> BrandImporter {
        BrandImporter { url in
            fetched(url)
            switch url.absoluteString {
            case "https://acme.example/": return self.home
            case "https://acme.example/main.css": return self.stylesheet
            case "https://acme.example/de/impressum": return self.imprint
            case let s where s.contains("Comic+Neue"): return "src: url(https://fonts.gstatic.com/l/font?kit=x)"
            case let s where s.contains("fonts.googleapis.com"): return "src: url(https://fonts.gstatic.com/s/x/1.ttf)"
            default: throw URLError(.badURL)
            }
        }
    }

    func testImportTakesLogoColoursFontsAndImprint() async throws {
        let now = Date(timeIntervalSince1970: 1_800_000_000)
        let brand = try await importer().importBrand(from: site, options: .init(), now: now)
        XCTAssertEqual(brand.name, "ACME Tools")
        XCTAssertEqual(brand.logoURL, "https://acme.example/img/acme.svg")
        XCTAssertEqual([brand.primary, brand.secondary, brand.ink], ["#D1002A", "#0055AA", "#222222"])
        XCTAssertEqual(brand.bodyFont, "Open Sans", "Comic Neue is not a Google Font here")
        XCTAssertEqual(brand.monoFont, "JetBrains Mono")
        XCTAssertEqual(brand.footerLines, ["ACME Tools GmbH", "Hauptstraße 1, 10115 Berlin", "Telefon: +49 30 123456",
                                           "E-Mail: info@acme.example", "Amtsgericht Berlin, HRB 12345",
                                           "USt-IdNr.: DE123456789"])
        XCTAssertEqual(brand.approval?.url, "https://acme.example/")
        XCTAssertEqual(brand.approval?.date, now)
        XCTAssertEqual(brand.approval?.taken.last, "Footer: 6 lines from https://acme.example/de/impressum")
        XCTAssertTrue(brand.isUsable)
    }

    /// The logo's colours win over the CSS's (simplify-erp.de: teal and coral logo, UI-blue stylesheet).
    func testColoursComeFromTheLogo() async throws {
        func px(_ rgb: UInt32, _ n: Int) -> [UInt32] { Array(repeating: rgb << 8 | 0xFF, count: n) }
        var logo: [UInt32] = px(0x284E5F, 60) + px(0xEE5564, 30)
        logo += px(0xFFFFFF, 5) + px(0x2A505F, 3)
        logo += px(0x808080, 1) + px(0x00FF00, 1)
        logo.append(0xFF000000)
        XCTAssertEqual(BrandImporter.logoColours(logo), ["#284E5F", "#EE5564"], "merged, white/grey/rare/clear out")
        let base = importer()
        let withLogo = BrandImporter(fetch: base.fetch) { url in
            XCTAssertEqual(url.absoluteString, "https://acme.example/img/acme.svg")
            return logo
        }
        let brand = try await withLogo.importBrand(from: site, options: BrandImporter.Options())
        XCTAssertEqual([brand.primary, brand.secondary, brand.ink], ["#284E5F", "#EE5564", "#222222"])
        let unreadable = BrandImporter(fetch: base.fetch) { _ in nil }
        let c = try await unreadable.colours(of: site)
        XCTAssertEqual(c?.primary, "#D1002A", "an unreadable logo (SVG) falls back to the CSS")
    }

    func testRefreshReadsTheSiteColoursAgain() async throws {
        let c = try await importer().colours(of: site)
        XCTAssertEqual([c?.primary, c?.secondary, c?.ink], ["#D1002A", "#0055AA", "#222222"])
    }

    func testOptionsLimitWhatIsFetchedAndTaken() async throws {
        var fetched: [String] = []
        var options = BrandImporter.Options()
        (options.colours, options.fonts, options.footer) = (false, false, false)
        let brand = try await importer { fetched.append($0.absoluteString) }.importBrand(from: site, options: options)
        XCTAssertEqual(fetched, ["https://acme.example/"])
        XCTAssertEqual(brand.approval?.taken, ["Name: ACME Tools", "Logo: https://acme.example/img/acme.svg"])
        XCTAssertEqual(brand.footerLines, [])
    }

    func testFallbacks() {
        XCTAssertEqual(BrandImporter.logo("<link rel=\"apple-touch-icon\" href=\"/t.png\">", base: site)?.absoluteString,
                       "https://acme.example/t.png")
        XCTAssertEqual(BrandImporter.siteName("<title> </title>", site: site), "acme.example")
        XCTAssertNil(BrandImporter.colours("color: #333; background: #fff", home: ""))
        XCTAssertEqual(BrandImporter.footerLines("<footer>Muster AG · 80331 München</footer>"),
                       ["Muster AG · 80331 München"])
    }

    func testStoreKeepsCustomBrandsAndApprovals() throws {
        let file = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString + "/brands.json")
        var store = BrandStore(file: file)
        XCTAssertEqual(store.all.map(\.id), ["slyy"])
        var brand = Brand(name: "ACME", primary: "#D1002A", secondary: "#0055AA",
                          approval: Approval(url: "https://acme.example", date: Date(timeIntervalSince1970: 0),
                                             taken: ["Name: ACME"]))
        try store.save(brand)
        try store.save(Brand.slyy)
        XCTAssertEqual(BrandStore(file: file).custom, [brand], "built-in brands are not stored")
        brand.approval?.revoked = Date()
        try store.save(brand)
        XCTAssertEqual(BrandStore(file: file).custom.first?.approval?.taken, ["Name: ACME"], "the record stays")
        XCTAssertEqual(BrandStore(file: file).usable.map(\.id), ["slyy"], "revoked: not usable")
        XCTAssertEqual(store.usableBrand(id: brand.id).id, "slyy", "a revoked default falls back to Slyy")
        brand.approval?.revoked = nil
        brand.inactive = true
        try store.save(brand)
        XCTAssertEqual(BrandStore(file: file).usable.map(\.id), ["slyy"], "switched off: kept, not offered")
        try store.remove(id: brand.id)
        XCTAssertEqual(BrandStore(file: file).custom, [])
    }

    func testPageTemplate() throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        for name in ["Hanken Grotesk_200-900.ttf", "Martian Mono_400.woff2", "Comic Neue_400.ttf", "notes.txt"] {
            try Data([1, 2, 3]).write(to: folder.appendingPathComponent(name))
        }
        let acme = Brand(name: "ACME", primary: "#0077B5", secondary: "#005A8C", bodyFont: "Hanken Grotesk",
                         monoFont: "Martian Mono", logoURL: "https://acme.example/logo.webp",
                         footerLines: ["ACME GmbH · Hauptstraße 1, 10115 Berlin", "Telefon: +49 30 123456"])
        let html = PageTemplate.html(markdown: "# Hi", title: "A<B", brand: acme, fonts: FontLibrary(folders: [folder]))
        XCTAssertTrue(html.contains("<title>A&lt;B</title>"))
        XCTAssertTrue(html.contains("@font-face { font-family: 'Hanken Grotesk'; font-weight: 200 900; "
                                    + "src: url(data:font/ttf;base64,AQID); }"))
        XCTAssertTrue(html.contains("font-family: 'Martian Mono'; font-weight: 400; src: url(data:font/woff2;base64,AQID)"))
        XCTAssertFalse(html.contains("Comic Neue") || html.contains("googleapis"),
                       "only the brand's fonts, nothing from Google")
        XCTAssertTrue(html.contains("--primary: #0077B5"))
        XCTAssertTrue(html.contains("<img src=\"https://acme.example/logo.webp\""))
        XCTAssertTrue(html.contains("<div>Telefon: +49 30 123456</div>"))
        XCTAssertTrue(html.contains("<h1>Hi</h1>"))
        let plain = PageTemplate.html(markdown: "x", title: "x", brand: nil)
        XCTAssertFalse(plain.contains("class=\"brand\"") || plain.contains("googleapis"))
        let evil = Brand(name: "<b>", primary: "red;}", secondary: "#123456", bodyFont: "X');}")
        XCTAssertTrue(PageTemplate.css(evil).contains("--primary: #1A1A1A"))
        XCTAssertTrue(PageTemplate.css(evil).contains("font: 15px/1.55 'X', "))
        XCTAssertTrue(PageTemplate.header(evil).contains("<span>&lt;b&gt;</span>"))
    }

    /// Approval copies the brand's fonts once: one file per weight, the Latin subset of a split font.
    func testFontsAreCopiedOnceAtApproval() async throws {
        let css = """
        /* cyrillic */
        @font-face { font-weight: 400; src: url(https://fonts.gstatic.com/s/os/c.woff2) format('woff2'); }
        /* latin */
        @font-face { font-weight: 400; src: url(https://fonts.gstatic.com/s/os/l4.woff2) format('woff2'); }
        /* latin */
        @font-face { font-weight: 700; src: url(https://fonts.gstatic.com/s/os/l7.woff2) format('woff2'); }
        """
        let picked = BrandImporter.fontFiles(css).map { "\($0.weight) \($0.url.lastPathComponent)" }
        XCTAssertEqual(picked, ["400 l4.woff2", "700 l7.woff2"])
        let ttf = "@font-face { font-weight: 400; src: url(https://fonts.gstatic.com/s/x/r.ttf) format('truetype'); }"
        XCTAssertEqual(BrandImporter.fontFiles(ttf).map(\.url.lastPathComponent), ["r.ttf"])
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        var downloaded: [String] = []
        let importer = BrandImporter { _ in css }
        let brand = Brand(name: "A", primary: "#000000", secondary: "#000000", bodyFont: "Open Sans")
        try await importer.copyFonts(of: brand, into: folder) { url in
            downloaded.append(url.lastPathComponent)
            return Data(url.lastPathComponent.utf8)
        }
        XCTAssertEqual(downloaded, ["l4.woff2", "l7.woff2"])
        let files = try FileManager.default.contentsOfDirectory(atPath: folder.path).sorted()
        XCTAssertEqual(files, ["Open Sans_400.woff2", "Open Sans_700.woff2"])
        XCTAssertTrue(FontLibrary(folders: [folder]).faces(["Open Sans"]).contains("font-weight: 700"))
    }

    func testHavenIsAStub() async {
        let haven: HavenAssistant = HavenUnavailable()
        XCTAssertFalse(haven.isAvailable)
        do {
            _ = try await haven.revise("x", instruction: "shorten")
            XCTFail("no Haven yet")
        } catch {
            XCTAssertEqual(error as? HavenError, HavenError(message: "Slyy Haven is not connected yet."))
        }
    }
}
