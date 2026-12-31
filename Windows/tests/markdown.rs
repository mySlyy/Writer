//! WriterKit's MarkdownTests, the same inputs and expectations.

use writer::markdown::{changed, html, inline, marks, Mark, Marked};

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

/// Not in the Swift tests: the edges of each pattern of Markdown.swift, what just matches it and what just does not.
#[test]
fn edges_of_the_block_rules() {
    for (text, expected) in [
        ("   ## Two", "<h2>Two</h2>\n"),
        ("    ## Two", "<p>    ## Two</p>\n"),
        ("###### Six", "<h6>Six</h6>\n"),
        ("####### Seven", "<p>####### Seven</p>\n"),
        ("# C#", "<h1>C#</h1>\n"),
        ("- - -", "<hr>\n"),
        ("   ___", "<hr>\n"),
        ("--", "<p>--</p>\n"),
        ("-a-b-", "<p>-a-b-</p>\n"),
        ("a|b", "<p>a|b</p>\n"),
        ("a|b\n-|x", "<p>a|b\n-|x</p>\n"),
        ("a|b\n-|-x", "<p>a|b\n-|-x</p>\n"),
        ("a|b\n-|-", "<table>\n<thead>\n<tr><th>a</th><th>b</th></tr>\n</thead>\n<tbody>\n</tbody>\n</table>\n"),
        ("* a", "<ul>\n<li>a</li>\n</ul>\n"),
        ("+ a", "<ul>\n<li>a</li>\n</ul>\n"),
        ("-a", "<p>-a</p>\n"),
        ("1. a", "<ol>\n<li>a</li>\n</ol>\n"),
        ("0) a", "<ol start=\"0\">\n<li>a</li>\n</ol>\n"),
        ("12  a", "<p>12  a</p>\n"),
        ("1234567890. a", "<p>1234567890. a</p>\n"),
        ("- a\n\n- b", "<ul>\n<li>a</li>\n<li>b</li>\n</ul>\n"),
        ("- a\n\n  b", "<ul>\n<li>a\n<p>b</p>\n</li>\n</ul>\n"),
        ("- a\n\nb", "<ul>\n<li>a</li>\n</ul>\n<p>b</p>\n"),
        ("- [ ]", "<ul>\n<li>[ ]</li>\n</ul>\n"),
        ("- [X] a", "<ul>\n<li class=\"task\"><input type=\"checkbox\" disabled checked> a</li>\n</ul>\n"),
        ("~~~\na\n~~~", "<pre><code>a</code></pre>\n"),
    ] {
        assert_eq!(html(text), expected, "{text:?}");
    }
}

/// The same for text within a line. What does not match stays as it was written.
#[test]
fn edges_of_the_inline_rules() {
    for (text, expected) in [
        ("[a]()", "[a]()"),
        ("![a]()", "![a]()"),
        ("<https://a.b c>", "&lt;<a href=\"https://a.b\">https://a.b</a> c&gt;"),
        ("https://a.b`x`", "<a href=\"https://a.b\">https://a.b</a><code>x</code>"),
        ("(https://a.b)", "(<a href=\"https://a.b\">https://a.b</a>)"),
        ("a~~b~~c", "a<del>b</del>c"),
        ("**two words**", "<strong>two words</strong>"),
        ("**a*b**", "<strong>a*b</strong>"),
        ("*it* x**", "<em>it</em> x**"),
    ] {
        assert_eq!(inline(text), expected, "{text:?}");
    }
    for text in [
        "``",
        "`a",
        "`a\nb`", // code: something between two backticks of one line
        "xhttps://a.b",
        "_https://a.b",
        "/https://a.b",
        "=https://a.b",
        "https://",
        "https://.", // bare URLs
        "a**b** c",
        "**b**c",
        "a__b__ c",
        "__b__c", // marks beside a letter
        "** b**",
        "**b **",
        "* b*",
        "*b *",
        "~~ b~~", // marks beside a space
        "**a\nb**",
        "*a\nb*",
        "*a*b*", // another line, another mark
    ] {
        assert_eq!(inline(text), text);
    }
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

/// The edges of the editor's patterns.
#[test]
fn edges_of_the_editor_marks() {
    use Mark::*;
    let cases: [(&str, &[Marked]); 14] = [
        ("####### a", &[]),
        ("#a", &[]),
        ("\t- a", &[(0, 2, ListMarker)]),
        ("* a", &[(0, 1, ListMarker)]),
        ("+ a", &[(0, 1, ListMarker)]),
        ("1 a", &[]),
        (". a", &[]),
        ("*a* _b_", &[(0, 3, Emphasis), (4, 7, Emphasis)]),
        ("[a] (b)", &[]),
        ("[](b)", &[(0, 5, Link)]),
        ("`a\nb`", &[]),
        ("``a`", &[(1, 4, Code)]),
        ("`a`\nxy`\n`b`", &[(0, 3, Code), (8, 11, Code)]),
        ("```\n\n```", &[(0, 8, Code)]),
    ];
    for (text, expected) in cases {
        assert_eq!(marks(&utf16(text)), expected, "{text:?}");
    }
}

/// No more than the edit: a character typed between two marks leaves both as they are, and one typed into a row of the
/// same character, where it could be any of them, is one character.
#[test]
fn an_edit_colours_no_more_than_it_must() {
    let (before, after) = ((0, 3, Mark::Code), (3, 6, Mark::Code));
    assert_eq!(changed((6, &[before, after]), (7, &[before, (4, 7, Mark::Code)]), (3, 3)), (3, 4));
    assert_eq!(changed((3, &[]), (4, &[]), (3, 3)), (3, 4));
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

/// Colours only what an edit changed, and still ends with the colours of the whole text: for random edits, of texts
/// full of marks, whatever colours the typed text brings along.
#[test]
fn an_edit_colours_only_what_changed() {
    let paint = |colours: &mut [Vec<Mark>], (from, to): (usize, usize), marks: &[(usize, usize, Mark)]| {
        colours[from..to].iter_mut().for_each(Vec::clear);
        for &(f, t, m) in marks {
            colours.iter_mut().take(t.min(to)).skip(f.max(from)).for_each(|c| c.push(m));
        }
    };
    let parts = ["a", "aa", "*", "**", "`", "```", "\r", "# ", "> ", "- ", "[a](b)", "[", "](", ")", " ", "~~", "_"];
    let mut seed = 7u64;
    let mut random = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n as u64) as usize
    };
    let mut least = 0;
    for _ in 0..3000 {
        let mut some = |most: usize| -> Vec<u16> {
            (0..random(most)).flat_map(|_| parts[random(parts.len())].encode_utf16()).collect()
        };
        let old = some(40);
        let was = marks(&old);
        let mut colours = vec![vec![]; old.len()];
        paint(&mut colours, (0, old.len()), &was);
        let (mut new, mut untouched) = (old.clone(), (usize::MAX, usize::MAX));
        for typed in [some(3), some(3), some(2)] {
            let at = random(new.len() + 1);
            let end = at + random(4).min(new.len() - at);
            untouched = (untouched.0.min(at), untouched.1.min(new.len() - end));
            new.splice(at..end, typed.iter().copied());
            colours.splice(at..end, typed.iter().map(|_| vec![Mark::Heading]));
        }
        let now = marks(&new);
        let range = changed((old.len(), &was), (new.len(), &now), untouched);
        paint(&mut colours, range, &now);
        let mut whole = vec![vec![]; new.len()];
        paint(&mut whole, (0, new.len()), &now);
        assert_eq!(colours, whole, "{} -> {}", String::from_utf16_lossy(&old), String::from_utf16_lossy(&new));
        least += usize::from(range.1 - range.0 < new.len());
    }
    assert!(least > 1500, "most edits leave some of the text alone: {least}");
    // One letter in a long text, inside a mark and outside of one.
    let text: Vec<u16> = "a **b** c\r".repeat(100).encode_utf16().collect();
    let (now, long) = (marks(&text), text.len());
    assert_eq!(changed((long, &now), (long, &now), (504, long - 505)), (504, 505));
    assert_eq!(changed((long, &now), (long, &now), (500, long - 501)), (500, 501));
}

/// A long line of openings without an end, as in pasted data, is read once. Read to its end again from each of them,
/// one of these took minutes.
#[test]
fn openings_without_an_end_take_no_time() {
    let start = std::time::Instant::now();
    for opening in ["~~a ", "**a ", "__a ", "[a ", "![a ", "[a](", "[a](b \"c ", "<https://a", "*a", "`"] {
        let text = opening.repeat(200_000 / opening.len());
        html(&text);
        marks(&text.encode_utf16().collect::<Vec<u16>>());
    }
    assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
}
