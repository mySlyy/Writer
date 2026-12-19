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
        XCTAssertEqual(store.all.map(\.id), ["simplify-erp", "slyy"])
        var brand = Brand(name: "ACME", primary: "#D1002A", secondary: "#0055AA",
                          approval: Approval(url: "https://acme.example", date: Date(timeIntervalSince1970: 0),
                                             taken: ["Name: ACME"]))
        try store.save(brand)
        try store.save(Brand.slyy)
        XCTAssertEqual(BrandStore(file: file).custom, [brand], "built-in brands are not stored")
        brand.approval?.revoked = Date()
        try store.save(brand)
        XCTAssertEqual(BrandStore(file: file).custom.first?.approval?.taken, ["Name: ACME"], "the record stays")
        XCTAssertEqual(BrandStore(file: file).usable.map(\.id), ["simplify-erp", "slyy"], "revoked: not usable")
        try store.remove(id: brand.id)
        XCTAssertEqual(BrandStore(file: file).custom, [])
    }

    func testPageTemplate() {
        let html = PageTemplate.html(markdown: "# Hi", title: "A<B", brand: .simplifyERP)
        XCTAssertTrue(html.contains("<title>A&lt;B</title>"))
        XCTAssertTrue(html.contains("family=Source+Sans+Pro&amp;family=Fira+Code&amp;display=swap"))
        XCTAssertTrue(html.contains("--primary: #0077B5"))
        XCTAssertTrue(html.contains("<img src=\"https://simplify-erp.de/images/brand/simplify-erp-logo.webp\""))
        XCTAssertTrue(html.contains("<div>Telefon: +49-711-7947-2394 · E-Mail: kontakt@simplify-erp.de</div>"))
        XCTAssertTrue(html.contains("<h1>Hi</h1>"))
        let plain = PageTemplate.html(markdown: "x", title: "x", brand: nil)
        XCTAssertFalse(plain.contains("class=\"brand\"") || plain.contains("googleapis"))
        let evil = Brand(name: "<b>", primary: "red;}", secondary: "#123456", bodyFont: "X');}")
        XCTAssertTrue(PageTemplate.css(evil).contains("--primary: #1A1A1A"))
        XCTAssertTrue(PageTemplate.css(evil).contains("font: 15px/1.55 'X', "))
        XCTAssertTrue(PageTemplate.header(evil).contains("<span>&lt;b&gt;</span>"))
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
