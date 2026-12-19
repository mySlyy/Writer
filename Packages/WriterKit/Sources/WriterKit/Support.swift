import Foundation

public extension String {
    /// Safe inside HTML text and double-quoted attributes.
    var htmlEscaped: String {
        replacingOccurrences(of: "&", with: "&amp;").replacingOccurrences(of: "<", with: "&lt;")
            .replacingOccurrences(of: ">", with: "&gt;").replacingOccurrences(of: "\"", with: "&quot;")
    }

    var trimmed: String { trimmingCharacters(in: .whitespacesAndNewlines) }
}

extension NSRegularExpression {
    /// A pattern written in the code: a typo is a programming error caught by the tests.
    convenience init(constant pattern: String) {
        try! self.init(pattern: pattern)
    }

    /// Every match replaced by `template` ($1 … for the groups).
    func replacing(in s: String, with template: String) -> String {
        stringByReplacingMatches(in: s, range: NSRange(s.startIndex..., in: s), withTemplate: template)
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
        let ns = s as NSString
        return firstMatch(in: s, range: NSRange(location: 0, length: ns.length)).map { Self.groups(of: $0, in: ns) }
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
