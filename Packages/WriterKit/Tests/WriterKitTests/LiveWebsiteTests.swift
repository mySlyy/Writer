import XCTest
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif
@testable import WriterKit

/// Reads a real website's colours over the network (WRITER_NET=1 only).
final class LiveWebsiteTests: XCTestCase {
    func testRealSiteGivesColours() async throws {
        try XCTSkipUnless(ProcessInfo.processInfo.environment["WRITER_NET"] == "1", "set WRITER_NET=1")
        let website = WebsiteColours { url in
            String(decoding: try Data(contentsOf: url), as: UTF8.self)
        }
        let colours = try await website.colours(of: URL(string: "https://simplify-erp.de/de")!)
        print(colours as Any)
        XCTAssertNotNil(colours, "colours found")
    }
}
