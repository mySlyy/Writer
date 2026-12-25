import XCTest
@testable import WriterKit

final class ExportTests: XCTestCase {
    /// Export PDF replaces only its own earlier export of the same document, never another file of that name.
    func testPDFNeverReplacesAnotherFile() throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let mark = "/Users/a/Report.md".pdfMark
        XCTAssertFalse(mark.contains("Users"), "the path stays private")
        XCTAssertEqual(mark, "/Users/a/Report.md".pdfMark, "the same document keeps its mark")
        func pdf(_ mark: String) -> Data { Data("%PDF /Creator (\(mark))".utf8) }
        func names() throws -> [String] {
            try FileManager.default.contentsOfDirectory(atPath: folder.path).sorted()
        }

        let foreign = Data("%PDF someone else's".utf8)
        try foreign.write(to: folder.appendingPathComponent("Report.pdf"))
        let first = try "Report".writePDF(pdf(mark), in: folder, mark: mark)
        XCTAssertEqual(first.lastPathComponent, "Report 2.pdf", "an unrelated Report.pdf stays")
        XCTAssertEqual(try Data(contentsOf: folder.appendingPathComponent("Report.pdf")), foreign)

        let again = try "Report".writePDF(pdf(mark) + Data(" v2".utf8), in: folder, mark: mark)
        XCTAssertEqual(again, first, "its own earlier export is replaced")
        XCTAssertEqual(try Data(contentsOf: first), pdf(mark) + Data(" v2".utf8))
        XCTAssertEqual(try names(), ["Report 2.pdf", "Report.pdf"], "no pile of copies")

        let otherMark = "/Users/a/Old/Report.md".pdfMark
        XCTAssertNotEqual(otherMark, mark)
        let other = try "Report".writePDF(pdf(otherMark), in: folder, mark: otherMark)
        XCTAssertEqual(other.lastPathComponent, "Report 3.pdf", "another document with the same name")
        XCTAssertEqual(try Data(contentsOf: first), pdf(mark) + Data(" v2".utf8))

        // Two untitled windows: both export at once, neither replaces the other's PDF.
        let (a, b) = ("window A".pdfMark, "window B".pdfMark)
        let untitledA = try "Untitled".writePDF(pdf(a), in: folder, mark: a)
        let untitledB = try "Untitled".writePDF(pdf(b), in: folder, mark: b)
        XCTAssertEqual([untitledA.lastPathComponent, untitledB.lastPathComponent], ["Untitled.pdf", "Untitled 2.pdf"])
        XCTAssertEqual(try Data(contentsOf: untitledA), pdf(a))
        XCTAssertEqual(try "Untitled".writePDF(pdf(b), in: folder, mark: b), untitledB)
    }
}
