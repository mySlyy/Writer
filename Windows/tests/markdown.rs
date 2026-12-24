//! WriterKit's MarkdownTests, the same inputs and expectations.

use writer::markdown::{html, inline, marks, Mark};

#[test]
fn headings_paragraphs_and_rules() {
    assert_eq!(
        html("# Title\n\nOne\ntwo\n\n---\n### Three ###"),
        "<h1>Title</h1>\n<p>One\ntwo</p>\n<hr>\n<h3>Three</h3>\n"
    );
    assert_eq!(html("#hashtag"), "<p>#hashtag</p>\n");
}

#[test]
fn inline_marks() {
    assert_eq!(
        inline("**b** *i* _e_ ~~d~~ `x*y*`"),
        "<strong>b</strong> <em>i</em> <em>e</em> <del>d</del> <code>x*y*</code>"
    );
    assert_eq!(inline("snake_case_name and 2*3*4"), "snake_case_name and 2*3*4");
    assert_eq!(inline("a  \nb"), "a<br>\nb");
}

#[test]
fn links_and_images() {
    assert_eq!(
        inline("[**Slyy**](https://slyy.ai \"Home\")"),
        "<a href=\"https://slyy.ai\" title=\"Home\"><strong>Slyy</strong></a>"
    );
    assert_eq!(inline("![logo](a.png)"), "<img src=\"a.png\" alt=\"logo\">");
    assert_eq!(inline("see https://x.org/a_b_c."), "see <a href=\"https://x.org/a_b_c\">https://x.org/a_b_c</a>.");
    assert_eq!(inline("<mailto:a@b.de>"), "<a href=\"mailto:a@b.de\">mailto:a@b.de</a>");
    assert_eq!(inline("[x](javascript:alert(1))"), "<a href=\"#\">x</a>)");
}

/// Not in the Swift tests: Markdown.swift links "https://x.org&" here and shows "quot;" after the link, because
/// its bare URL pattern runs into the entity the quote became. The port stops at the entity.
#[test]
fn bare_url_before_a_quote() {
    assert_eq!(inline("\"https://x.org\""), "&quot;<a href=\"https://x.org\">https://x.org</a>&quot;");
}

#[test]
fn raw_html_is_text() {
    assert_eq!(html("<script>x</script>"), "<p>&lt;script&gt;x&lt;/script&gt;</p>\n");
}

#[test]
fn code_fence() {
    assert_eq!(
        html("```swift\nlet a = 1 < 2\n**no**\n```\nafter"),
        "<pre><code class=\"language-swift\">let a = 1 &lt; 2\n**no**</code></pre>\n<p>after</p>\n"
    );
}

#[test]
fn lists_nested_and_tasks() {
    assert_eq!(
        html("- one\n  - inner\n- [x] done\n- [ ] open\n\n3. three\n4. four"),
        "<ul>\n<li>one\n<ul>\n<li>inner</li>\n</ul>\n</li>\n\
         <li class=\"task\"><input type=\"checkbox\" disabled checked> done</li>\n\
         <li class=\"task\"><input type=\"checkbox\" disabled> open</li>\n</ul>\n\
         <ol start=\"3\">\n<li>three</li>\n<li>four</li>\n</ol>\n"
    );
}

#[test]
fn blockquote_nests() {
    assert_eq!(
        html("> a\n> > b\n> - c"),
        "<blockquote>\n<p>a</p>\n<blockquote>\n<p>b</p>\n</blockquote>\n<ul>\n<li>c</li>\n</ul>\n</blockquote>\n"
    );
}

#[test]
fn table() {
    assert_eq!(
        html("| A | B |\n|:--|--:|\n| 1 | *2* |\n| 3 |"),
        "<table>\n<thead>\n<tr><th style=\"text-align:left\">A</th><th style=\"text-align:right\">B</th></tr>\n\
         </thead>\n<tbody>\n\
         <tr><td style=\"text-align:left\">1</td><td style=\"text-align:right\"><em>2</em></td></tr>\n\
         <tr><td style=\"text-align:left\">3</td><td style=\"text-align:right\"></td></tr>\n\
         </tbody>\n</table>\n"
    );
}

/// Not in the Swift tests: text that nests without end, or that looks like the placeholders inline() parks code
/// and links as, must not take the app down (a stack overflow writes no recovery copy).
#[test]
fn deep_nesting_and_placeholders() {
    let quotes = ">".repeat(100_000) + " x";
    let list: String = (0..300).map(|n| format!("{}- item {n}\n", "  ".repeat(n))).collect();
    // A quarter of the app's 1 MB main stack is plenty for the deepest page. Unoptimised frames are far bigger.
    let stack = if cfg!(debug_assertions) { 8 << 20 } else { 256 << 10 };
    let (quotes, list) = std::thread::Builder::new()
        .stack_size(stack)
        .spawn(move || (html(&quotes), html(&list)))
        .unwrap()
        .join()
        .unwrap();
    assert_eq!(quotes.matches("<blockquote>").count(), 64, "deeper quotes are text");
    assert!(quotes.contains("<blockquote>\n<p>&gt;&gt;&gt;") && quotes.contains(" x</p>\n</blockquote>"));
    assert_eq!(list.matches("<ul>").count(), 64, "deeper items are text");
    assert!(list.contains("<li>item 63\n<p>- item 64\n") && list.contains("item 299"));
    assert_eq!(inline("`\u{2}0\u{2}`"), "<code>\u{FFFD}0\u{FFFD}</code>");
    assert_eq!(inline("\u{2}0\u{2} `a`"), "\u{FFFD}0\u{FFFD} <code>a</code>", "not the parked code");
    assert_eq!(inline("[a\u{1}b](c)"), "<a href=\"c\">a\u{FFFD}b</a>");
}

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

#[test]
fn editor_marks() {
    let text = utf16("# Title\n> quote\n- **bold** and *it* with `code`\n1. [a](https://a.example)\n```\nx = 1\n```\n");
    let found = marks(&text);
    let pieces: Vec<String> = found.iter().map(|(s, e, _)| String::from_utf16(&text[*s..*e]).unwrap()).collect();
    assert_eq!(
        pieces,
        ["# Title", "> quote", "-", "1.", "**bold**", "*it*", "[a](https://a.example)", "`code`", "```\nx = 1\n```"]
    );
    use Mark::*;
    let kinds: Vec<Mark> = found.iter().map(|m| m.2).collect();
    assert_eq!(kinds, [Heading, Quote, ListMarker, ListMarker, Emphasis, Emphasis, Link, Code, Code]);
    assert!(marks(&utf16("2 * 3 * 4, snake_case_name")).is_empty(), "no emphasis without a closing mark");
}

/// RichEdit ends paragraphs in \r: the same marks over the same text.
#[test]
fn editor_marks_with_richedit_line_ends() {
    let lf = utf16("# Title\n> quote\n```\nx = 1\n```\n");
    let cr: Vec<u16> = lf.iter().map(|&c| if c == 10 { 13 } else { c }).collect();
    assert_eq!(marks(&lf), marks(&cr));
}

/// A long line without brackets or backticks (a data: picture, minified text) is coloured in one pass, not
/// scanned again from every character: the editor colours after each pause in typing.
#[test]
fn editor_marks_on_long_lines() {
    let started = std::time::Instant::now();
    let picture = utf16(&format!("![x](data:image/png;base64,{})\n", "A".repeat(200_000)));
    assert_eq!(marks(&picture), [(0, picture.len() - 1, Mark::Link)]);
    assert!(marks(&utf16(&"word ".repeat(40_000))).is_empty());
    assert!(started.elapsed().as_millis() < 1000, "{:?}", started.elapsed());
}
