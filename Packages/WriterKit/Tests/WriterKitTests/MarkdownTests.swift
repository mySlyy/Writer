import XCTest
@testable import WriterKit

final class MarkdownTests: XCTestCase {
    func testHeadingsParagraphsAndRules() {
        XCTAssertEqual(Markdown.html("# Title\n\nOne\ntwo\n\n---\n### Three ###"),
                       "<h1>Title</h1>\n<p>One\ntwo</p>\n<hr>\n<h3>Three</h3>\n")
        XCTAssertEqual(Markdown.html("#hashtag"), "<p>#hashtag</p>\n")
    }

    func testInline() {
        XCTAssertEqual(Markdown.inline("**b** *i* _e_ ~~d~~ `x*y*`"),
                       "<strong>b</strong> <em>i</em> <em>e</em> <del>d</del> <code>x*y*</code>")
        XCTAssertEqual(Markdown.inline("snake_case_name and 2*3*4"), "snake_case_name and 2*3*4")
        XCTAssertEqual(Markdown.inline("a  \nb"), "a<br>\nb")
    }

    /// U+0002 is the placeholder marker: placeholders typed in the text must not crash or loop.
    func testTypedPlaceholdersAreText() {
        XCTAssertEqual(Markdown.html("a\u{2}0\u{2}b"), "<p>a0b</p>\n")
        XCTAssertEqual(Markdown.inline("`x` \u{2}5\u{2}"), "<code>x</code> 5")
        XCTAssertEqual(Markdown.inline("`\u{2}0\u{2}`"), "<code>0</code>")
        XCTAssertEqual(Markdown.inline("\u{2}99999999999999999999\u{2}"), "99999999999999999999")
    }

    func testLinksAndImages() {
        XCTAssertEqual(Markdown.inline("[**Slyy**](https://slyy.ai \"Home\")"),
                       "<a href=\"https://slyy.ai\" title=\"Home\"><strong>Slyy</strong></a>")
        XCTAssertEqual(Markdown.inline("![logo](a.png)"), "<img src=\"a.png\" alt=\"logo\">")
        XCTAssertEqual(Markdown.inline("see https://x.org/a_b_c."),
                       "see <a href=\"https://x.org/a_b_c\">https://x.org/a_b_c</a>.")
        XCTAssertEqual(Markdown.inline("<mailto:a@b.de>"), "<a href=\"mailto:a@b.de\">mailto:a@b.de</a>")
        XCTAssertEqual(Markdown.inline("[x](javascript:alert(1))"), "<a href=\"#\">x</a>)")
    }

    func testRawHTMLIsText() {
        XCTAssertEqual(Markdown.html("<script>x</script>"), "<p>&lt;script&gt;x&lt;/script&gt;</p>\n")
    }

    func testCodeFence() {
        XCTAssertEqual(Markdown.html("```swift\nlet a = 1 < 2\n**no**\n```\nafter"),
                       "<pre><code class=\"language-swift\">let a = 1 &lt; 2\n**no**</code></pre>\n<p>after</p>\n")
    }

    func testListsNestedAndTasks() {
        let html = Markdown.html("- one\n  - inner\n- [x] done\n- [ ] open\n\n3. three\n4. four")
        XCTAssertEqual(html, """
        <ul>
        <li>one
        <ul>
        <li>inner</li>
        </ul>
        </li>
        <li class="task"><input type="checkbox" disabled checked> done</li>
        <li class="task"><input type="checkbox" disabled> open</li>
        </ul>
        <ol start="3">
        <li>three</li>
        <li>four</li>
        </ol>

        """)
    }

    func testBlockquoteNests() {
        XCTAssertEqual(Markdown.html("> a\n> > b\n> - c"), "<blockquote>\n<p>a</p>\n"
                       + "<blockquote>\n<p>b</p>\n</blockquote>\n<ul>\n<li>c</li>\n</ul>\n</blockquote>\n")
    }

    func testTable() {
        XCTAssertEqual(Markdown.html("| A | B |\n|:--|--:|\n| 1 | *2* |\n| 3 |"), """
        <table>
        <thead>
        <tr><th style="text-align:left">A</th><th style="text-align:right">B</th></tr>
        </thead>
        <tbody>
        <tr><td style="text-align:left">1</td><td style="text-align:right"><em>2</em></td></tr>
        <tr><td style="text-align:left">3</td><td style="text-align:right"></td></tr>
        </tbody>
        </table>

        """)
    }

    /// The editor's colours: each piece of syntax, by kind, over the right text.
    func testEditorMarks() {
        let text = "# Title\n> quote\n- **bold** and *it* with `code`\n1. [a](https://a.example)\n```\nx = 1\n```\n"
        let marks = Markdown.marks(text).map { ((text as NSString).substring(with: $0.range), $0.mark) }
        XCTAssertEqual(marks.map(\.0), ["# Title", "> quote", "-", "1.", "**bold**", "*it*", "[a](https://a.example)",
                                       "`code`", "```\nx = 1\n```"])
        XCTAssertEqual(marks.map(\.1), [.heading, .quote, .listMarker, .listMarker, .emphasis, .emphasis, .link,
                                       .code, .code])
        XCTAssertTrue(Markdown.marks("2 * 3 * 4, snake_case_name").isEmpty, "no emphasis without a closing mark")
    }
}
