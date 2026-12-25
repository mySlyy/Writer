import Foundation

public extension String {
    /// Safe inside HTML text and double-quoted attributes.
    var htmlEscaped: String {
        replacingOccurrences(of: "&", with: "&amp;").replacingOccurrences(of: "<", with: "&lt;")
            .replacingOccurrences(of: ">", with: "&gt;").replacingOccurrences(of: "\"", with: "&quot;")
    }

    var trimmed: String { trimmingCharacters(in: .whitespacesAndNewlines) }

    /// "#RRGGBB" as [red, green, blue] (0–255; black for anything else).
    var rgb: [Int] {
        let v = Int(dropFirst(), radix: 16) ?? 0
        return [v >> 16 & 0xFF, v >> 8 & 0xFF, v & 0xFF]
    }

    /// A text file's content without loss: UTF-16 with a byte order mark, UTF-8, else Windows-1252 if it has no NUL
    /// byte (that means UTF-16 without a mark). nil when none fits: the file is refused, not damaged when saved.
    static func decoding(file data: Data) -> String? {
        let marks: [[UInt8]: Encoding] = [[0xFF, 0xFE]: .utf16LittleEndian, [0xFE, 0xFF]: .utf16BigEndian]
        if let mark = marks[Array(data.prefix(2))] {
            return String(data: data.dropFirst(2), encoding: mark)
        }
        return String(data: data, encoding: .utf8) ?? (data.contains(0) ? nil : String(data: data, encoding: .windowsCP1252))
    }

    /// The mark in the exports of the document `owner` (its path or window): a hash, so paths stay private.
    var pdfMark: String { "Slyy Writer " + String(format: "%016llx", utf8.reduce(UInt64(5381)) { $0 &* 33 &+ UInt64($1) }) }

    /// Writes `pdf` as "<title>.pdf", "<title> 2.pdf", … in `folder`: over a file with `mark` (this document's earlier
    /// export) or as a new file. Never over another file, not even one that appeared while the PDF was made.
    func writePDF(_ pdf: Data, in folder: URL, mark: String, number: Int = 1) throws -> URL {
        let url = folder.appendingPathComponent((number == 1 ? self : "\(self) \(number)") + ".pdf")
        let ours = (try? Data(contentsOf: url))?.range(of: Data(mark.utf8)) != nil
        do {
            try pdf.write(to: url, options: ours ? .atomic : .withoutOverwriting)
            return url
        } catch let error as CocoaError where error.code == .fileWriteFileExists {
            return try writePDF(pdf, in: folder, mark: mark, number: number + 1)
        }
    }
}

extension NSRegularExpression {
    /// A pattern written in the code: a typo is a programming error caught by the tests.
    convenience init(constant pattern: String) {
        try! self.init(pattern: pattern)
    }

    /// Every match replaced by what `f` makes of its groups ([0] the whole match; "" for a group that didn't take part).
    func replacing(in s: String, using f: ([String]) -> String) -> String {
        let ns = s as NSString
        var out = "", last = 0
        for m in matches(in: s, range: NSRange(location: 0, length: ns.length)) {
            out += ns.substring(with: NSRange(location: last, length: m.range.location - last))
            out += f(Self.groups(of: m, in: ns))
            last = NSMaxRange(m.range)
        }
        return out + ns.substring(from: last)
    }

    /// The groups of the first match, or nil.
    func groups(_ s: String) -> [String]? {
        allGroups(s).first
    }

    /// The groups of every match.
    func allGroups(_ s: String) -> [[String]] {
        let ns = s as NSString
        return matches(in: s, range: NSRange(location: 0, length: ns.length)).map { Self.groups(of: $0, in: ns) }
    }

    private static func groups(of m: NSTextCheckingResult, in ns: NSString) -> [String] {
        (0..<m.numberOfRanges).map { m.range(at: $0).location == NSNotFound ? "" : ns.substring(with: m.range(at: $0)) }
    }
}
