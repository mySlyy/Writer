import XCTest
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif
@testable import WriterKit

/// Imports a real website over the network (WRITER_NET=1 only): every part of a brand is found.
final class LiveImportTests: XCTestCase {
    func testRealSiteGivesAWholeBrand() async throws {
        try XCTSkipUnless(ProcessInfo.processInfo.environment["WRITER_NET"] == "1", "set WRITER_NET=1")
        let importer = BrandImporter { url in
            String(decoding: try Data(contentsOf: url), as: UTF8.self)
        }
        let brand = try await importer.importBrand(from: URL(string: "https://simplify-erp.de/de")!, options: .init())
        print(brand.approval?.taken ?? [], brand.footerLines)
        XCTAssertNotEqual(brand.primary, "#333333", "colours found")
        XCTAssertFalse(brand.bodyFont.isEmpty || brand.logoURL.isEmpty, "font and logo found")
        XCTAssertFalse(brand.footerLines.isEmpty, "imprint lines found")
    }
}
