import XCTest
@testable import WriterKit

/// Opening a file must not turn its letters into U+FFFD: autosave would write that over the original.
final class TextFileTests: XCTestCase {
    private let text = "Grüße € café"

    private func utf16(_ littleEndian: Bool) -> Data {
        let mark: [UInt8] = littleEndian ? [0xFF, 0xFE] : [0xFE, 0xFF]
        return Data(mark + text.utf16.flatMap { u -> [UInt8] in
            let pair = [UInt8(u & 0xFF), UInt8(u >> 8)]
            return littleEndian ? pair : pair.reversed()
        })
    }

    func testUTF8() {
        XCTAssertEqual(String.decoding(file: Data(text.utf8)), text)
        XCTAssertEqual(String.decoding(file: Data()), "")
    }

    func testUTF16WithByteOrderMark() {
        XCTAssertEqual(String.decoding(file: utf16(true)), text)
        XCTAssertEqual(String.decoding(file: utf16(false)), text)
    }

    func testWindows1252() {
        let bytes: [UInt8] = [0x47, 0x72, 0xFC, 0xDF, 0x65, 0x20, 0x80, 0x20, 0x63, 0x61, 0x66, 0xE9]
        XCTAssertEqual(String.decoding(file: Data(bytes)), text)
    }

    func testUnreadableIsRefused() {
        // UTF-16 without a byte order mark: not UTF-8, and its NUL bytes rule out Windows-1252.
        XCTAssertNil(String.decoding(file: Data(utf16(true).dropFirst(2))))
    }
}
