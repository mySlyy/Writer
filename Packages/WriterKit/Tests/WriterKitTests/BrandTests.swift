import XCTest
@testable import WriterKit

final class BrandTests: XCTestCase {
    private let site = URL(string: "https://acme.example/")!
    private let home = """
    <html><head><title>ACME Tools | Home</title><meta name="theme-color" content="#d1002a">
    <link rel="stylesheet" href="/main.css"><link rel="apple-touch-icon" href="/touch.png">
    <link href="https://fonts.googleapis.com/css2?family=Open+Sans:wght@400;700&display=swap" rel="stylesheet">
    </head><body><img class="site-logo" src="img/acme.png" alt="ACME"></body></html>
    """
    private let stylesheet = """
    body { font-family: Arial, sans-serif; color: #222; }
    a { color: #0055aa; } .btn { background: rgb(0, 85, 170); } h1 { color: #222; } .x { color: #fafafa; }
    """

    private func website(fetched: @escaping (URL) -> Void = { _ in },
                         logoPixels: WebsiteColours.LogoPixels? = nil) -> WebsiteColours {
        WebsiteColours(fetch: { url in
            fetched(url)
            switch url.absoluteString {
            case "https://acme.example/": return self.home
            case "https://acme.example/main.css": return self.stylesheet
            default: throw URLError(.badURL)
            }
        }, logoPixels: logoPixels)
    }

    /// From the CSS: theme-color, the next strong colour, the most used dark one; Google's stylesheet is not read.
    func testWebsiteColours() async throws {
        var fetched: [String] = []
        let c = try await website { fetched.append($0.absoluteString) }.colours(of: site)
        XCTAssertEqual([c?.primary, c?.secondary, c?.ink], ["#D1002A", "#0055AA", "#222222"])
        XCTAssertEqual(fetched, ["https://acme.example/", "https://acme.example/main.css"])
    }

    /// The logo's colours win over the CSS's (simplify-erp.de: teal and coral logo, UI-blue stylesheet).
    func testColoursComeFromTheLogo() async throws {
        func px(_ rgb: UInt32, _ n: Int) -> [UInt32] { Array(repeating: rgb << 8 | 0xFF, count: n) }
        var logo: [UInt32] = px(0x284E5F, 60) + px(0xEE5564, 30)
        logo += px(0xFFFFFF, 5) + px(0x2A505F, 3)
        logo += px(0x808080, 1) + px(0x00FF00, 1)
        logo.append(0xFF000000)
        XCTAssertEqual(WebsiteColours.logoColours(logo), ["#284E5F", "#EE5564"], "merged, white/grey/rare/clear out")
        let withLogo = website(logoPixels: { url in
            XCTAssertEqual(url.absoluteString, "https://acme.example/img/acme.png")
            return logo
        })
        let c = try await withLogo.colours(of: site)
        XCTAssertEqual([c?.primary, c?.secondary, c?.ink], ["#284E5F", "#EE5564", "#222222"])
        let unreadable = try await website(logoPixels: { _ in nil }).colours(of: site)
        XCTAssertEqual(unreadable?.primary, "#D1002A", "an unreadable logo falls back to the CSS")
    }

    /// An SVG logo's colours come from its text; social icons' colours (LinkedIn's blue) and a white theme-color are
    /// not the brand's.
    func testSVGLogoAndSocialColours() async throws {
        let page = "<meta name=\"theme-color\" content=\"#ffffff\"><img id=\"logo\" src=\"/logo.svg\">"
        let css = ".in { color: #0A66C2 } .in2 { color: #0a66c2 } .cta { color: #7c3aed } p { color: #0f172a }"
        let svg = "<svg><path fill=\"#2b3bff\"/><path fill=\"#2B3BFF\"/><circle fill=\"#fff\"/>"
            + "<path fill=\"#EE5564\"/></svg>"
        let colours = WebsiteColours(fetch: { url in
            switch url.path {
            case "/": return page + "<style>\(css)</style>"
            case "/logo.svg": return svg
            default: throw URLError(.badURL)
            }
        })
        let c = try await colours.colours(of: site)
        XCTAssertEqual([c?.primary, c?.secondary, c?.ink], ["#2B3BFF", "#EE5564", "#0F172A"])
        let fromCSS = WebsiteColours.colours(css, home: page)
        XCTAssertEqual([fromCSS?.0, fromCSS?.1], ["#7C3AED", "#7C3AED"], "no white primary, no LinkedIn blue")
    }

    /// A page built by JavaScript (re-cloud.io): no logo in the HTML, its own violet theme-color; the logo its
    /// script names wins. Other hosts' scripts (analytics) are not read.
    func testLogoNamedInScript() async throws {
        let page = "<meta name=\"theme-color\" content=\"#7c3aed\"><script type=\"module\" src=\"/assets/app.js\"></script>"
            + "<script src=\"https://stats.example/s.js\"></script>"
        let script = "x({src:\"https://cdn.example/u/1/acme-horizontal-logo.png\",alt:\"logo\"})"
        var fetched: [String] = []
        let colours = WebsiteColours(fetch: { url in
            fetched.append(url.absoluteString)
            switch url.path {
            case "/": return page
            case "/assets/app.js": return script
            default: throw URLError(.badURL)
            }
        }, logoPixels: { url in
            XCTAssertEqual(url.absoluteString, "https://cdn.example/u/1/acme-horizontal-logo.png")
            return Array(repeating: 0xC84770FF, count: 50) + Array(repeating: 0x111111FF, count: 10)
        })
        let c = try await colours.colours(of: site)
        XCTAssertEqual(c?.primary, "#C84770")
        XCTAssertFalse(fetched.contains("https://stats.example/s.js"))
    }

    func testFallbacks() {
        XCTAssertEqual(WebsiteColours.logo("<link rel=\"apple-touch-icon\" href=\"/t.png\">", base: site)?.absoluteString,
                       "https://acme.example/t.png")
        XCTAssertNil(WebsiteColours.colours("color: #333; background: #fff", home: ""))
    }

    func testStoreKeepsBrands() throws {
        let file = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString + "/brands.json")
        var store = BrandStore(file: file)
        XCTAssertEqual(store.all, [], "no built-in brand")
        XCTAssertNil(store.usableBrand(id: ""), "no brand: a plain page")
        var brand = Brand(name: "ACME", primary: "#D1002A", secondary: "#0055AA")
        let other = Brand(name: "Other", primary: "#000000", secondary: "#000000")
        try store.save(brand)
        try store.save(other)
        XCTAssertEqual(BrandStore(file: file).all, [brand, other])
        XCTAssertEqual(store.usableBrand(id: "gone")?.id, brand.id, "a deleted default falls back to the first")
        brand.inactive = true
        try store.save(brand)
        XCTAssertEqual(BrandStore(file: file).usable.map(\.id), [other.id], "switched off: kept, not offered")
        XCTAssertEqual(store.usableBrand(id: brand.id)?.id, other.id, "a switched-off default falls back")
        try store.remove(id: brand.id)
        XCTAssertEqual(BrandStore(file: file).all, [other])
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
        XCTAssertTrue(html.contains("<div>ACME GmbH · Hauptstraße 1, 10115 Berlin<br>Telefon: +49 30 123456</div>"))
        var parts = acme
        parts.footerColumns[1] = ["", "Mitte"]
        XCTAssertTrue(PageTemplate.footer(parts).hasSuffix("<div>Mitte</div><div>1/1</div></footer>"), "n/N by default")
        parts.footerRight = ["a<b", "Page n/N"]
        XCTAssertTrue(PageTemplate.footer(parts).hasSuffix("<div>Mitte</div><div>a&lt;b<br>Page 1/1</div></footer>"))
        XCTAssertEqual(parts.footerParts(page: 2, of: 3)[2], ["a<b", "Page 2/3"])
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
