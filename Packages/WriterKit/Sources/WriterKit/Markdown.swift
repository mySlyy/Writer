import Foundation

/// Markdown → HTML for the preview and the PDF: # headings, paragraphs, **bold**, *italic*, ~~strike~~, `code`,
/// ``` fences, lists (nested by indent, - [ ] task lists), > quotes, | tables |, --- rules, links and images.
/// Raw HTML in the text is shown as text, never run. Adapted from Mailr's writer (HTMLText.fromPlain).
public enum Markdown {
    public static func html(_ text: String) -> String {
        blocks(text.replacingOccurrences(of: "\r\n", with: "\n").components(separatedBy: "\n")[...])
    }

    // MARK: Blocks

    private static let heading = NSRegularExpression(constant: "^ {0,3}(#{1,6}) +(.*?)(?: +#+)? *$")
    private static let rule = NSRegularExpression(constant: "^ {0,3}([-*_])(?: *\\1){2,} *$")
    private static let listItem = NSRegularExpression(constant: "^( {0,3})([-*+]|[0-9]{1,9}[.)])( +)(.*)$")
    private static let task = NSRegularExpression(constant: "^\\[([ xX])\\] +(.*)$")
    private static let tableRule = NSRegularExpression(constant: "^ *\\|? *:?-+:? *(?:\\| *:?-+:? *)*\\|? *$")

    static func blocks(_ lines: ArraySlice<String>) -> String {
        var out = "", para: [String] = [], i = lines.startIndex
        func flush() {
            if !para.isEmpty { out += "<p>\(inline(para.joined(separator: "\n")))</p>\n" }
            para = []
        }
        while i < lines.endIndex {
            let line = lines[i], trimmed = line.trimmed
            let isFence = trimmed.hasPrefix("```") || trimmed.hasPrefix("~~~")
            let startsTable = i + 1 < lines.endIndex && line.contains("|") && lines[i + 1].contains("|")
                && tableRule.groups(lines[i + 1]) != nil
            if !isFence, !trimmed.isEmpty, heading.groups(line) == nil, rule.groups(line) == nil,
               !trimmed.hasPrefix(">"), listItem.groups(line) == nil, !startsTable {
                para.append(line)
                i += 1
                continue
            }
            flush()
            if trimmed.isEmpty {
                i += 1
            } else if isFence {
                i = fence(lines, from: i, into: &out)
            } else if let g = heading.groups(line) {
                out += "<h\(g[1].count)>\(inline(g[2]))</h\(g[1].count)>\n"
                i += 1
            } else if rule.groups(line) != nil {
                out += "<hr>\n"
                i += 1
            } else if trimmed.hasPrefix(">") {
                i = quote(lines, from: i, into: &out)
            } else if startsTable {
                i = table(lines, from: i, into: &out)
            } else {
                i = list(lines, from: i, into: &out)
            }
        }
        flush()
        return out
    }

    /// A ``` or ~~~ block up to its closing fence (or the end): shown as written.
    private static func fence(_ lines: ArraySlice<String>, from start: Int, into out: inout String) -> Int {
        let open = lines[start].trimmed
        let marker = String(open.prefix(3)), lang = open.dropFirst(3).trimmingCharacters(in: .whitespaces)
        var i = start + 1, code: [String] = []
        while i < lines.endIndex, !lines[i].trimmed.hasPrefix(marker) {
            code.append(lines[i])
            i += 1
        }
        let cls = lang.isEmpty ? "" : " class=\"language-\(lang.htmlEscaped)\""
        out += "<pre><code\(cls)>\(code.joined(separator: "\n").htmlEscaped)</code></pre>\n"
        return min(i + 1, lines.endIndex)
    }

    /// Consecutive "> " lines; their content is Markdown again (nested quotes, lists, code).
    private static func quote(_ lines: ArraySlice<String>, from start: Int, into out: inout String) -> Int {
        var i = start, inner: [String] = []
        while i < lines.endIndex, lines[i].trimmed.hasPrefix(">") {
            let rest = lines[i].trimmed.dropFirst()
            inner.append(String(rest.hasPrefix(" ") ? rest.dropFirst() : rest))
            i += 1
        }
        out += "<blockquote>\n\(blocks(inner[...]))</blockquote>\n"
        return i
    }

    /// Items of one kind (bullets or numbers). Lines indented under an item belong to it (nested lists, more text);
    /// a blank line ends the list unless the list goes on after it.
    private static func list(_ lines: ArraySlice<String>, from start: Int, into out: inout String) -> Int {
        let first = listItem.groups(lines[start])!
        let ordered = first[2].first!.isNumber
        func sameKind(_ m: [String]?) -> Bool { m.map { $0[2].first!.isNumber == ordered } ?? false }
        func indent(_ line: String) -> Int { line.prefix { $0 == " " }.count }
        var items: [[String]] = [], width = 0, i = start
        while i < lines.endIndex {
            let line = lines[i], m = listItem.groups(line)
            if sameKind(m), let m, items.isEmpty || m[1].count < width {
                items.append([m[4]])
                width = m[1].count + m[2].count + m[3].count
            } else if line.trimmed.isEmpty, i + 1 < lines.endIndex,
                      sameKind(listItem.groups(lines[i + 1])) || indent(lines[i + 1]) >= 2 {
                items[items.count - 1].append("")
            } else if indent(line) >= 2 {
                items[items.count - 1].append(String(line.dropFirst(min(width, indent(line)))))
            } else {
                break
            }
            i += 1
        }
        let tag = ordered ? "ol" : "ul", number = Int(first[2].dropLast()) ?? 1
        out += "<\(tag)\(ordered && number != 1 ? " start=\"\(number)\"" : "")>\n"
        for item in items {
            out += itemHTML(item)
        }
        out += "</\(tag)>\n"
        return i
    }

    /// One <li>: its first line inline (with a checkbox for "[ ]" / "[x]"), the lines under it as blocks.
    private static func itemHTML(_ lines: [String]) -> String {
        var head = lines[0], open = "<li>"
        if let t = task.groups(head) {
            open = "<li class=\"task\"><input type=\"checkbox\" disabled\(t[1] == " " ? "" : " checked")> "
            head = t[2]
        }
        let rest = lines.dropFirst()
        return open + inline(head) + (rest.allSatisfy(\.isEmpty) ? "" : "\n" + blocks(rest)) + "</li>\n"
    }

    /// A header row, a |---|:--:| rule (column alignment), then rows while lines have a "|".
    private static func table(_ lines: ArraySlice<String>, from start: Int, into out: inout String) -> Int {
        let align = cells(lines[start + 1]).map { c -> String in
            switch (c.hasPrefix(":"), c.hasSuffix(":")) {
            case (true, true): return " style=\"text-align:center\""
            case (false, true): return " style=\"text-align:right\""
            case (true, false): return " style=\"text-align:left\""
            default: return ""
            }
        }
        func row(_ line: String, _ tag: String) -> String {
            let cs = cells(line)
            let html = align.indices.map { "<\(tag)\(align[$0])>\(inline($0 < cs.count ? cs[$0] : ""))</\(tag)>" }
            return "<tr>\(html.joined())</tr>\n"
        }
        out += "<table>\n<thead>\n\(row(lines[start], "th"))</thead>\n<tbody>\n"
        var i = start + 2
        while i < lines.endIndex, lines[i].contains("|") {
            out += row(lines[i], "td")
            i += 1
        }
        out += "</tbody>\n</table>\n"
        return i
    }

    private static func cells(_ line: String) -> [String] {
        var t = line.trimmed
        if t.hasPrefix("|") { t.removeFirst() }
        if t.hasSuffix("|") { t.removeLast() }
        return t.components(separatedBy: "|").map(\.trimmed)
    }

    // MARK: Inline

    private static let placeholder = NSRegularExpression(constant: "\u{2}([0-9]+)\u{2}")
    private static let codeSpan = NSRegularExpression(constant: "`([^`\n]+)`")
    private static let image = NSRegularExpression(constant: "!\\[([^\\]]*)\\]\\(([^)\\s]+)(?: +&quot;(.*?)&quot;)?\\)")
    private static let link = NSRegularExpression(constant: "\\[([^\\]]+)\\]\\(([^)\\s]+)(?: +&quot;(.*?)&quot;)?\\)")
    private static let autoLink = NSRegularExpression(constant: "&lt;((?:https?://|mailto:)[^\\s<>]+?)&gt;")
    private static let bareURL = NSRegularExpression(
        constant: "(?<![\\w/\"=])(https?://(?:(?!&quot;|&gt;)[^\\s<])*[^\\s<.,:;!?)\\]'])")
    private static let hardBreak = NSRegularExpression(constant: "(?: {2,}|\\\\)\n")
    /// Markers open only after a non-letter and close only before one, so snake_case and 2*3*4 stay as they are.
    private static let emphasisRules: [(NSRegularExpression, String)] = [
        ("(?<![\\p{L}\\p{N}*])\\*\\*(?![\\s*])([^\\n]*?[^\\s*])\\*\\*(?![\\p{L}\\p{N}*])", "strong"),
        ("(?<![\\p{L}\\p{N}_])__(?![\\s_])([^\\n]*?[^\\s_])__(?![\\p{L}\\p{N}_])", "strong"),
        ("(?<![\\p{L}\\p{N}*])\\*(?![\\s*])([^\\n*]*?[^\\s*])\\*(?![\\p{L}\\p{N}*])", "em"),
        ("(?<![\\p{L}\\p{N}_])_(?![\\s_])([^\\n_]*?[^\\s_])_(?![\\p{L}\\p{N}_])", "em"),
        ("~~(?!\\s)([^\\n]*?[^\\s])~~", "del"),
    ].map { (NSRegularExpression(constant: $0.0), $0.1) }

    /// Code, images and links are parked as placeholders, so later rules (bare URLs, emphasis) don't touch them.
    static func inline(_ text: String) -> String {
        var parked: [String] = []
        func park(_ html: String) -> String {
            parked.append(html)
            return "\u{2}\(parked.count - 1)\u{2}"
        }
        func title(_ t: String) -> String { t.isEmpty ? "" : " title=\"\(t)\"" }
        var s = codeSpan.replacing(in: text.htmlEscaped) { park("<code>\($0[1])</code>") }
        s = image.replacing(in: s) { park("<img src=\"\(safe($0[2]))\" alt=\"\($0[1])\"\(title($0[3]))>") }
        s = link.replacing(in: s) { park("<a href=\"\(safe($0[2]))\"\(title($0[3]))>\(emphasis($0[1]))</a>") }
        s = autoLink.replacing(in: s) { park("<a href=\"\($0[1])\">\($0[1])</a>") }
        s = bareURL.replacing(in: s) { park("<a href=\"\($0[1])\">\($0[1])</a>") }
        s = hardBreak.replacing(in: emphasis(s), with: "<br>\n")
        func unpark(_ t: String) -> String { placeholder.replacing(in: t) { unpark(parked[Int($0[1])!]) } }
        return unpark(s)
    }

    private static func emphasis(_ s: String) -> String {
        emphasisRules.reduce(s) { s, rule in rule.0.replacing(in: s) { "<\(rule.1)>\($0[1])</\(rule.1)>" } }
    }

    /// No script links: javascript: and vbscript: URLs go nowhere.
    private static func safe(_ url: String) -> String {
        let u = url.lowercased()
        return u.hasPrefix("javascript:") || u.hasPrefix("vbscript:") ? "#" : url
    }
}

// MARK: Editor colours

public extension Markdown {
    /// The Markdown syntax the editor colours in the brand's colours.
    enum Mark { case heading, quote, listMarker, emphasis, link, code }

    /// Where the editor colours `text` (UTF-16 ranges); later marks are drawn over earlier ones.
    static func marks(_ text: String) -> [(range: NSRange, mark: Mark)] {
        let all = NSRange(location: 0, length: (text as NSString).length)
        return markPatterns.flatMap { mark, pattern in pattern.matches(in: text, range: all).map { ($0.range, mark) } }
    }

    private static let markPatterns: [(Mark, NSRegularExpression)] = [
        (.heading, NSRegularExpression(constant: "(?m)^#{1,6} .*$")),
        (.quote, NSRegularExpression(constant: "(?m)^>.*$")),
        (.listMarker, NSRegularExpression(constant: "(?m)^[ \\t]*([-*+]|\\d+\\.)(?= )")),
        (.emphasis, NSRegularExpression(constant: "(\\*\\*|__|~~)\\S.*?\\1|(?<![*\\w])[*_][^*_\\s][^*_\\n]*[*_]")),
        (.link, NSRegularExpression(constant: "!?\\[[^\\]\\n]*\\]\\([^)\\n]*\\)")),
        (.code, NSRegularExpression(constant: "(?ms)^```.*?^```[^\\n]*$|`[^`\\n]+`")),
    ]
}
