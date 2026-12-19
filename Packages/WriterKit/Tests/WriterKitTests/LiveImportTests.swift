import XCTest
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif
@testable import WriterKit

/// Imports simplify-erp.de over the network (WRITER_NET=1 only): the built-in brand's data must still match the site.
final class LiveImportTests: XCTestCase {
    func testSimplifyERPMatchesBuiltIn() async throws {
        try XCTSkipUnless(ProcessInfo.processInfo.environment["WRITER_NET"] == "1", "set WRITER_NET=1")
        let importer = BrandImporter { url in
            String(decoding: try Data(contentsOf: url), as: UTF8.self)
        }
        let brand = try await importer.importBrand(from: URL(string: "https://simplify-erp.de/de")!, options: .init())
        print(brand.approval?.taken ?? [], brand.footerLines)
        let builtIn = Brand.simplifyERP
        // The second strong colour depends on the page (coral buttons on the home page): not compared.
        XCTAssertEqual([brand.primary, brand.ink], [builtIn.primary, builtIn.ink])
        XCTAssertEqual([brand.bodyFont, brand.monoFont], [builtIn.bodyFont, builtIn.monoFont])
        XCTAssertEqual(brand.logoURL, builtIn.logoURL)
        XCTAssertTrue(brand.footerLines.contains("USt-IdNr.: DE215101721"))
    }
}
