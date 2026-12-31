//! Files, JSON, haven.v1 lines and the RTF page: the parts of the Windows app that do not need a window.

use writer::haven::{self, Event};
use writer::json::{obj, s, Json};
use writer::rtf::{self, Look, Picture};
use writer::text::{self, decode, encode, fingerprint, Encoding, Format, Problem};

#[test]
fn files_keep_their_encoding_and_line_ends() {
    let cases: [(&[u8], Encoding, bool); 5] = [
        (b"# Hi\nwelt \xC3\xA4\n", Encoding::Utf8, false),
        (b"# Hi\r\nwelt\r\n", Encoding::Utf8, true),
        (b"\xEF\xBB\xBF# Hi\n", Encoding::Utf8Bom, false),
        (b"\xFF\xFE#\0 \0\x3D\xD8\x00\xDE\r\0\n\0", Encoding::Utf16Le, true),
        (b"\xFE\xFF\0#\0 \0\xE4\0\n", Encoding::Utf16Be, false),
    ];
    for (bytes, encoding, crlf) in cases {
        let (text, format) = decode(bytes).unwrap();
        assert_eq!(format, Format { encoding, crlf }, "{bytes:?}");
        assert!(!text.contains('\r'));
        assert_eq!(encode(&text, format), bytes, "written back byte for byte");
    }
    assert_eq!(decode(b"\xFF\xFE#\0 \0\x3D\xD8\x00\xDE").unwrap().0, "# \u{1F600}");
    assert_eq!(decode(b"").unwrap(), (String::new(), Format::default()));
}

#[test]
fn line_ends_are_normalised() {
    let (text, format) = decode(b"a\r\nb\nc\rd").unwrap();
    assert_eq!((text.as_str(), format.crlf), ("a\nb\nc\nd", true));
    assert_eq!(encode("a\nb\r\nc", format), b"a\r\nb\r\nc", "the first line's ending is used for all");
    assert_eq!(encode("a\r\nb", Format::default()), b"a\nb");
}

#[test]
fn fingerprints() {
    assert_eq!(fingerprint(&[]), 0xcbf29ce484222325, "FNV-1a's offset basis");
    assert_eq!(fingerprint(&[0x61]), 0x089be207b544f1e4);
    let text: Vec<u16> = "Hello\r".encode_utf16().collect();
    assert_eq!(fingerprint(&text), 0x1d41362863be4bca);
    assert_ne!(fingerprint(&[0x61, 0x62]), fingerprint(&[0x62, 0x61]));
}

#[test]
fn what_is_not_text_is_refused() {
    assert_eq!(decode(b"PK\x03\x04\0\0"), Err(Problem::NotText), "NUL bytes without a UTF-16 mark");
    let picture = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR";
    assert_eq!(decode(picture), Err(Problem::NotText), "nor is it left to the app's code page");
    assert_eq!(decode(b"\xFF\xFEa\0b"), Err(Problem::NotText), "odd UTF-16 length");
    assert_eq!(decode(b"\xFF\xFE\x00\xD8a\0"), Err(Problem::NotText), "lone surrogate");
    assert_eq!(decode(b"\xFF\xFEa\0\0\0"), Err(Problem::NotText), "NUL character");
    assert_eq!(decode(b"Gr\xFC\xDFe"), Err(Problem::NotUtf8), "Windows-1252 is left to the app");
    assert_eq!(decode(b"\xEF\xBB\xBFGr\xFC"), Err(Problem::NotUtf8));
}

/// A file that is not all UTF-8: what is UTF-8 stays so (RichEdit turns U+FFFD into a space, so a bad byte is
/// read in the code page, here Latin-1), and a file in a code page is read in it as a whole.
#[test]
fn files_not_all_utf8() {
    let latin1 = |b: &[u8]| b.iter().map(|&c| c as char).collect::<String>();
    let read = |b: &[u8]| text::not_utf8(b, latin1);
    let format = |encoding, crlf| Format { encoding, crlf };
    let bom = read(b"\xEF\xBB\xBF# Caf\xC3\xA9\r\n\xFF na\xC3\xAFve\r\n");
    assert_eq!(bom, ("# Caf\u{E9}\n\u{FF} na\u{EF}ve\n".into(), format(Encoding::Utf8Bom, true)), "the BOM is no text");
    assert_eq!(read(b"\xEF\xBB\xBFGr\xFC\xDFe"), ("Gr\u{FC}\u{DF}e".into(), format(Encoding::Utf8Bom, false)));
    let mostly = read(b"Caf\xC3\xA9, cr\xC3\xA8me\n\xE9 end\n");
    assert_eq!(mostly, ("Caf\u{E9}, cr\u{E8}me\n\u{E9} end\n".into(), format(Encoding::Utf8, false)));
    assert_eq!(read(b"\xC3\xA9 \xE9").0, "\u{E9} \u{E9}", "as many valid as invalid: UTF-8");
    let ansi = read(b"Caf\xE9 \xC3\xA9 cr\xE8me\r\n");
    assert_eq!(
        ansi,
        ("Caf\u{E9} \u{C3}\u{A9} cr\u{E8}me\n".into(), format(Encoding::Utf8, true)),
        "all in the code page"
    );
}

#[test]
fn json_reads_and_writes() {
    let v = Json::parse(r#" {"a": [1, -2.5e1, true, null], "b": "x\"\\\/\n\u00e9\ud83d\ude00", "c": {}} "#).unwrap();
    assert_eq!(v.get("a").unwrap().arr()[1].num(), Some(-25.0));
    assert_eq!(v.get("b").and_then(Json::str), Some("x\"\\/\n\u{e9}\u{1F600}"));
    assert_eq!(v.get("c"), Some(&Json::Obj(vec![])));
    assert_eq!(v.get("missing"), None);
    // Numbers as JSON writes them (Writer reads only whole ones: ids, error codes, stamps).
    let num = |t: &str| Json::parse(t).and_then(|v| v.num());
    assert_eq!(
        (num("0"), num("-32003"), num("4294967295"), num("1E3")),
        (Some(0.0), Some(-32003.0), Some(4294967295.0), Some(1000.0))
    );
    assert_eq!((num("12.5"), num("2e-1"), num("-0.25e+2")), (Some(12.5), Some(0.2), Some(-25.0)));
    for bad in ["+1", ".5", "-", "1e", "0x10", "1.2.3"] {
        assert_eq!(num(bad), None, "{bad:?}");
    }
    assert_eq!(Json::parse("\"\\ud83d\""), Some(s("\u{FFFD}")), "a lone surrogate is replaced");
    for bad in ["", "{", "[1,]", "{\"a\" 1}", "\"a\u{1}\"", "1 2", "nul", "[1] x"] {
        assert_eq!(Json::parse(bad), None, "{bad:?}");
    }
    for bad in ["{\"a\":1 \"b\":2}", "[1 2]", "{a\":1}", "\"abc", "\"\\ud83d\\u0041\""] {
        assert_eq!(Json::parse(bad), None, "{bad:?}");
    }
    let nested = |n: usize| "{\"a\":".repeat(n) + "1" + &"}".repeat(n);
    assert!(Json::parse(&nested(63)).is_some() && Json::parse(&nested(64)).is_none());
    assert_eq!(obj([("a", Json::Arr(vec![])), ("n", Json::Num(0.0))]).to_pretty(), "{\n  \"a\" : [],\n  \"n\" : 0\n}");
    let deep = |n: usize| "[".repeat(n) + &"]".repeat(n);
    assert!(Json::parse(&deep(64)).is_some());
    assert_eq!(Json::parse(&deep(65)), None, "too deep");
    assert_eq!(Json::parse(&deep(100_000)), None, "no stack overflow");
    let out = obj([("k", s("a\"b\\c\n\u{1}é")), ("n", Json::Num(-12.0)), ("l", Json::Arr(vec![Json::Bool(false)]))]);
    assert_eq!(out.to_line(), r#"{"k":"a\"b\\c\n\u0001é","n":-12,"l":[false]}"#);
    assert_eq!(Json::parse(&out.to_pretty()), Some(out.clone()));
    assert_eq!(obj([("a", Json::Arr(vec![s("x")]))]).to_pretty(), "{\n  \"a\" : [\n    \"x\"\n  ]\n}");
}

#[test]
fn haven_requests() {
    let line = haven::request(1, "haven/initialize", haven::initialize("0.1.7"));
    assert_eq!(
        line,
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"haven/initialize\",\"params\":{\"protocol\":\"haven.v1\",\
         \"app\":{\"name\":\"Slyy Writer\",\"version\":\"0.1.7\"},\"capabilities\":{}}}\n"
    );
    assert_eq!(
        haven::request(2, "grants/request", haven::grant()).trim_end(),
        r#"{"jsonrpc":"2.0","id":2,"method":"grants/request","params":{"classes":["smart"]}}"#
    );
    let chat = haven::revise("# Doc\n", "Shorter");
    assert_eq!(chat.get("class").and_then(Json::str), Some("smart"));
    let messages = chat.get("messages").unwrap().arr();
    assert_eq!(messages[0].get("role").and_then(Json::str), Some("system"));
    assert_eq!(messages[1].get("content").and_then(Json::str), Some("Instruction: Shorter\n\nDocument:\n# Doc\n"));
    assert_eq!(haven::cancel("s1").to_line(), r#"{"stream_id":"s1"}"#);
}

#[test]
fn haven_events() {
    let ok = haven::event(r#"{"jsonrpc":"2.0","id":3,"result":{"stream_id":"s1"}}"#);
    assert_eq!(ok, Some(Event::Reply(3, Ok(obj([("stream_id", s("s1"))])))));
    let denied = haven::event(r#"{"jsonrpc":"2.0","id":2,"error":{"code":-32003,"message":"grant denied"}}"#);
    assert_eq!(denied, Some(Event::Reply(2, Err((-32003, "grant denied".into())))));
    let delta = haven::event(r#"{"jsonrpc":"2.0","method":"chat/delta","params":{"stream_id":"s1","text":"Hi"}}"#);
    assert_eq!(delta, Some(Event::Delta { stream: "s1".into(), text: "Hi".into(), finish: None, error: None }));
    let failed = haven::event(concat!(
        r#"{"jsonrpc":"2.0","method":"chat/delta","params":{"stream_id":"s1","finish":"error","#,
        r#""error":{"code":-32007,"message":"slyyd down"}}}"#
    ));
    assert_eq!(
        failed,
        Some(Event::Delta {
            stream: "s1".into(),
            text: "".into(),
            finish: Some("error".into()),
            error: Some("slyyd down".into())
        })
    );
    let decided =
        haven::event(r#"{"jsonrpc":"2.0","method":"grants/decided","params":{"request_id":"r1","allowed":true}}"#);
    assert_eq!(decided, Some(Event::Decided { request: "r1".into(), allowed: true }));
    assert_eq!(haven::event(r#"{"jsonrpc":"2.0","method":"grants/decided","params":{}}"#), None);
    assert_eq!(haven::event(r#"{"jsonrpc":"2.0","method":"other/thing"}"#), Some(Event::Other));
    assert_eq!(haven::event("not json"), None);
    assert_eq!(haven::explain(-32003, "x"), "Slyy Haven did not allow Writer to use AI. You can allow it in Haven.");
    assert_eq!(haven::explain(-32603, "boom"), "Slyy Haven: boom");
}

#[test]
fn haven_versions_and_pipes() {
    // Spec 003 S4: the same major is fine, any other is a protocol mismatch.
    for ok in ["haven.v1", "haven.v1.1", "haven.v1.12"] {
        assert!(haven::compatible(ok), "{ok}");
    }
    for bad in ["haven.v2", "haven.v10", "haven.v1.", "haven.v1.x", "haven.v1.1.1", ""] {
        assert!(!haven::compatible(bad), "{bad}");
    }
    // HAVEN_SOCKET names a pipe on this computer, never a path that leaves the pipe namespace.
    assert_eq!(haven::local_pipe("slyy-haven-test").as_deref(), Some(r"\\.\pipe\slyy-haven-test"));
    assert_eq!(haven::local_pipe(r"\\.\pipe\slyy-haven-test").as_deref(), Some(r"\\.\pipe\slyy-haven-test"));
    for bad in [r"\\.\pipe\..\UNC\host\pipe\x", "../UNC/host/pipe/x", r"\\host\pipe\x", "a\\b", "..", "", r"\\.\pipe\"]
    {
        assert_eq!(haven::local_pipe(bad), None, "{bad}");
    }
}

#[test]
fn revised_text() {
    assert_eq!(haven::revised("  # New  \n", "# Old\n"), "# New\n");
    assert_eq!(haven::revised("# New\n", "# Old"), "# New", "no line end when the original had none");
    assert_eq!(haven::revised("```markdown\n# New\n```", "x\n"), "# New\n");
    assert_eq!(haven::revised("```\n# New\n```\n", "x"), "# New");
    let code = "```rust\nfn main() {}\n```";
    assert_eq!(haven::revised(code, "x"), code, "a code block is the document, not a wrapper");
    let inner = "```md\nText\n```\ncode\n```\n```";
    assert_eq!(haven::revised(inner, "x"), inner, "a fence inside is kept as written");
}

fn png(width: u32, height: u32) -> Vec<u8> {
    let mut b = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    b.extend(width.to_be_bytes());
    b.extend(height.to_be_bytes());
    b.extend([8, 6, 0, 0, 0]);
    b
}

#[test]
fn pictures() {
    let p = Picture::new(png(200, 100)).unwrap();
    assert_eq!((p.png, p.width, p.height), (true, 200, 100));
    assert_eq!(p.fit(Some(390), 10_000), (780, 390), "26 pt high");
    assert_eq!(p.fit(None, 1500), (1500, 750), "own size, narrowed to the text width");
    let tall = Picture::new(png(300, 5000)).unwrap();
    let page = "at most a PDF page of text high with its paragraph's space above, in proportion";
    assert_eq!(tall.fit(None, 9000), (794, 13_240), "{page}");
    assert!(p.rtf(780, 390).starts_with("{\\pict\\pngblip\\picw200\\pich100\\picwgoal780\\pichgoal390 89504e47"));
    let jpeg = [&[0xFF, 0xD8, 0xFF, 0xE0, 0, 4, 0, 0][..], &[0xFF, 0xC0, 0, 11, 8, 0, 50, 0, 80, 3, 1, 0]].concat();
    let j = Picture::new(jpeg).unwrap();
    assert_eq!((j.png, j.width, j.height), (false, 80, 50));
    assert!(Picture::new(b"GIF89a\x01\0\x01\0".to_vec()).is_none());
    assert!(Picture::new(b"<svg/>".to_vec()).is_none());
    assert!(Picture::new(png(0, 10)).is_none());
    assert!(Picture::new(vec![0xFF, 0xD8, 0xFF]).is_none(), "truncated");
    // RichEdit decodes what a small file claims: past 16384 px a side or 16 megapixels it is not a picture.
    assert!(Picture::new(png(20_000, 20_000)).is_none());
    assert!(Picture::new(png(5000, 5000)).is_none());
    let huge = [&[0xFF, 0xD8, 0xFF, 0xC0, 0, 11, 8][..], &[0xFF, 0xFF, 0xFF, 0xFF], &[3, 1, 0x11, 0]].concat();
    assert!(Picture::new(huge).is_none());
}

#[test]
fn data_urls() {
    assert_eq!(rtf::data_url("data:image/png;base64,iVBORw0KGgo=").unwrap(), b"\x89PNG\r\n\x1a\n");
    assert_eq!(rtf::data_url("data:text/plain,a%20b").unwrap(), b"a b");
    assert_eq!(rtf::data_url("data:text/plain;base64,QUJD").unwrap(), b"ABC", "no padding");
    assert_eq!(rtf::data_url("data:image/png;base64,!!"), None);
    assert_eq!(rtf::percent_decoded("my%20logo%zz.png%"), "my logo%zz.png%");
}

#[test]
fn rtf_page() {
    let look = Look::of(None, 9000);
    let html = "<h1>Title</h1><p>a{b}\\ \u{e9} \u{1F600} <a href=\"https://x.org/?q=&quot;\">x</a> \
                <a href=\"javascript:alert(1)\">bad</a></p>";
    let doc = rtf::document(html, &look, &mut |_| None);
    assert!(doc.starts_with(
        "{\\rtf1\\ansi\\deff0\\uc1{\\fonttbl{\\f0\\fnil Segoe UI;}{\\f1\\fmodern Consolas;}{\\f2\\fnil Segoe UI;}}"
    ));
    assert!(doc.contains("\\fs45") && doc.contains("Title"), "h1 at 30px");
    assert!(doc.contains("a\\{b\\}\\\\ \\u233? \\u-10179?\\u-8704?"), "escaped: {doc}");
    assert!(doc.contains("HYPERLINK \"https://x.org/?q=%22\""));
    assert!(!doc.contains("javascript"), "only http, https and mailto links");
    assert!(doc.contains("bad"), "the text of a refused link stays");
    assert_eq!(
        doc.matches('{').count() - doc.matches("\\{").count(),
        doc.matches('}').count() - doc.matches("\\}").count()
    );

    let doc = rtf::document("<h1>T</h1><p>x</p>", &look, &mut |_| None);
    assert!(doc.contains("\\plain\\fs22\\cf1 x\\par"), "a heading's size and weight end with it");
    let table = "<table><tr><th>Item</th><th>A</th></tr><tr><td>Outline</td><td>B</td></tr></table>";
    let doc = rtf::document(table, &look, &mut |_| None);
    assert!(doc.contains("\\cellx1230") && doc.contains("\\cellx1650"), "columns as wide as their text: {doc}");
    let cells: Vec<&str> = doc.split("\\pard\\intbl").skip(1).collect();
    assert!(cells[0].contains("\\keepn") && cells[1].contains("\\keepn"), "the header row stays with the next");
    assert!(!cells[2].contains("\\keepn") && !cells[3].contains("\\keepn"));
    // As markdown.rs writes a table: the line ends between its tags are not text (no wider column, no blank
    // paragraph after it), and a quote or code block right after it is not one of its rows.
    for after in ["> q", "```\nq\n```"] {
        let md = writer::markdown::html(&format!("| Item | A |\n|---|---|\n| Outline | B |\n\n{after}\n"));
        let doc = rtf::document(&md, &look, &mut |_| None);
        assert!(doc.contains("\\cellx1230") && doc.contains("\\cellx1650"), "{doc}");
        let after = concat!(
            "B\\cell\\row\n\\pard\\sb0\\sa0\\sl-1\\slmult0\\fs2\\par\n",
            "\\pard\\sb0\\sa0\\sl-225\\slmult0\\keepn\\fs2\\par\n\\trowd"
        );
        assert!(doc.contains(after), "{doc}");
        assert_eq!(doc.matches("\\row").count(), 3, "{doc}");
    }
    let doc = rtf::document(&format!("<h2>Costs</h2>{table}"), &look, &mut |_| None);
    assert!(doc.contains("Costs\\par\n\\pard\\sb0\\sa0\\sl-280\\slmult0\\keepn\\fs2\\par\n\\trowd"), "{doc}");
    // A code block is a row per line, so one longer than a page goes on over pages (rows are never split); its
    // padding is above the first line and below the last.
    let doc = rtf::document("<pre><code>a\n\nc</code></pre>", &look, &mut |_| None);
    let rows: Vec<&str> = doc.split("\\trowd").skip(1).collect();
    assert_eq!(rows.len(), 3, "{doc}");
    assert!(rows[0].contains("\\trpaddt150\\trpaddb0") && rows[0].contains("\\f1\\fs20 a\\cell"), "{doc}");
    assert!(rows[1].contains("\\trpaddt0\\trpaddb0") && rows[1].contains("\\sb0") && rows[1].contains("\\fs20 \\cell"));
    assert!(rows[2].contains("\\trpaddt0\\trpaddb150") && rows[2].contains("\\f1\\fs20 c\\cell"), "{doc}");
    // The text before a code block in a list item or a quote is not one of its rows.
    for md in ["- item\n\n  ```\n  code\n  ```\n", "> item\n>\n> ```\n> code\n> ```\n"] {
        let doc = rtf::document(&writer::markdown::html(md), &look, &mut |_| None);
        assert_eq!(doc.matches("\\clcbpat5").count(), 1, "{doc}");
        let item = doc.split("\\trowd").find(|row| row.contains("item")).unwrap_or("");
        assert!(doc.contains("\\f1\\fs20 code\\cell") && !item.contains("\\clcbpat5"), "{doc}");
    }
    // As on the macOS page, the space above a quote or a code block is outside its bar or shading (a row of the
    // same kind goes on inside it), and code in a list is indented once, by its row.
    let md = "Text\n\n> q1\n>\n> q2\n\n```\nc\n```\n\n- item\n\n  ```\n  d\n  ```\n";
    let doc = rtf::document(&writer::markdown::html(md), &look, &mut |_| None);
    let rows: Vec<&str> = doc.split("\\trowd").skip(1).collect();
    assert_eq!(rows.len(), 4, "{doc}");
    let spaced = |row: &str| doc.contains(&format!("\\slmult0\\keepn\\fs2\\par\n\\trowd{row}"));
    assert!(spaced(rows[0]) && rows[0].contains("\\sb0") && rows[0].contains("q1"), "{doc}");
    assert!(!spaced(rows[1]) && rows[1].contains("\\sb225") && rows[1].contains("q2"), "{doc}");
    assert!(spaced(rows[2]) && rows[2].contains("\\sb0") && rows[2].contains(" c\\cell"), "{doc}");
    assert!(rows[3].contains("\\trleft600") && rows[3].contains("\\li0") && rows[3].contains(" d\\cell"), "{doc}");
    let doc = rtf::document("<pre><code>a</code></pre><blockquote><p>q</p></blockquote>", &look, &mut |_| None);
    assert!(doc.contains("\\trpaddt150\\trpaddb150") && doc.contains("\\trpaddt0\\trpaddb0"), "{doc}");
    // A space after bold or italic text is inside it, where it is as wide: the PDF driver drops a space that starts
    // a run in another font, and the PDF's text read "boldnext".
    let doc = rtf::document("<p><strong>a</strong> b <em>c</em>\nd <code>e</code> f</p>", &look, &mut |_| None);
    assert!(doc.contains("{\\b a }b {\\i c }d {\\f1\\fs19 e} f\\par"), "{doc}");
    let doc = rtf::document("<table><tr><td><strong>a</strong> b</td></tr></table>", &look, &mut |_| None);
    assert!(doc.contains("{\\b a }b\\cell"), "{doc}");
    let doc = rtf::document("<h2>Next steps</h2><p>x</p><blockquote><h3>Q</h3></blockquote>", &look, &mut |_| None);
    let spaces = doc.matches("\\slmult0\\keepn\\fs2\\par").count();
    assert_eq!(doc.matches("\\keepn").count() - spaces, 1, "a heading stays with the next, except in a quote's row");
    let wide = format!("<table><tr><td>{}</td><td>{}</td></tr></table>", "a".repeat(200), "b".repeat(100));
    let doc = rtf::document(&wide, &look, &mut |_| None);
    assert!(doc.contains("\\cellx9000"), "narrowed to the page");

    // A short word stays on one line, whatever its letters: its width in Segoe UI, 8 px on each side, 15 twips a px.
    for (cell, word, px) in [
        ("th", "Sum", 31),
        ("th", "MwSt", 40),
        ("td", "good", 35),
        ("td", "WWW", 42),
        ("td", "GmbH", 42),
        ("td", "文書", 30),
    ] {
        let doc = rtf::document(&format!("<table><tr><{cell}>{word}</{cell}></tr></table>"), &look, &mut |_| None);
        let end = doc.split("\\cellx").nth(1).and_then(|s| s.split(['\\', '\n']).next()).map(|n| n.parse::<i32>());
        assert!(matches!(end, Some(Ok(n)) if n >= (px + 16) * 15), "{word}: {end:?}");
    }

    let mut brand = writer::brand::Brand::new("1", "ACME", "#D1002A", "zz");
    brand.body_font = "Evil}{\\rtf;Font".into();
    let look = Look::of(Some(&brand), 9000);
    assert_eq!(
        (look.primary, look.secondary, look.body_font.as_str()),
        ((0xD1, 0, 0x2A), (0x0B, 0x57, 0xD0), "EvilrtfFont")
    );
    let mut asked = Vec::new();
    let doc = rtf::document("<p><img src=\"logo.png\" alt=\"L\"></p>", &look, &mut |src| {
        asked.push(src.to_string());
        Picture::new(png(10, 10))
    });
    assert_eq!(asked, ["logo.png"]);
    assert!(doc.contains("\\pngblip"));
}

/// Lists, pictures, links, quotes and tables, each on a page of its own, by what RichEdit is to show.
#[test]
fn rtf_blocks() {
    let look = Look::of(None, 9000);
    let page = |html: &str| rtf::document(html, &look, &mut |_| Picture::new(png(10, 10)));
    let count = |doc: &str, what: &str| doc.matches(what).count();

    let doc = page("<ol start=\"3\"><li>c</li><li>d</li></ol><ul><li>e</li></ul>");
    assert!(doc.contains("3.\\tab c\\par") && doc.contains("4.\\tab d\\par"), "{doc}");
    assert_eq!(count(&doc, "\\u8226?"), 1, "a bullet for the other list only: {doc}");
    let doc = page("<ul><li>a<ul><li>b</li></ul></li><li>c</li></ul><p>d</p>");
    let spaces: Vec<&str> = doc.split("\\pard\\sb").skip(1).filter_map(|p| p.split('\\').next()).collect();
    assert_eq!(spaces, ["225", "0", "0", "225"], "space around the outer list only: {doc}");
    assert!(page("<ul><li>a</li></ul><hr>").contains("\\sl-225"), "and below it, whatever follows");
    let task = |checked: &str| page(&format!("<ul><li class=\"task\"><input{checked}> a</li></ul>"));
    assert!(task(" checked").contains("\\u9745?") && !task(" checked").contains("\\u9744?"));
    assert!(task("").contains("\\u9744?") && !task("").contains("\\u9745?"));

    let own_size = "\\picwgoal150\\pichgoal150";
    let doc = page("<p><img src=\"a.png\"></p>");
    assert!(doc.contains(own_size), "{doc}");
    let doc = page("<header><img src=\"logo.png\"></header><p><img src=\"a.png\"></p>");
    assert!(doc.contains("\\picwgoal540\\pichgoal540"), "the logo is 36 px high: {doc}");
    assert!(doc.contains(own_size), "a picture after it is not: {doc}");

    for (href, close) in [("https://x.org", "x}}}}\\par"), ("file:///x", "\\cf3 x}\\par")] {
        let doc = page(&format!("<p><a href=\"{href}\">x</a></p>"));
        assert!(doc.contains(close) && count(&doc, "{") == count(&doc, "}"), "{doc}");
    }

    let doc = page("<blockquote><p>a</p><blockquote><p>b</p></blockquote></blockquote>");
    let edges = |row: &str| [row.contains("\\trleft0\\"), row.contains("\\trleft240\\"), row.contains("\\cellx9000\n")];
    let rows: Vec<[bool; 3]> = doc.split("\\trowd").skip(1).map(edges).collect();
    assert_eq!(rows, [[true, false, true], [false, true, true]], "both end at the page's edge: {doc}");
    assert!(
        page("<h2>a</h2>").contains("\\sl0\\keepn")
            && !page("<blockquote><h2>a</h2></blockquote>").contains("\\sl0\\keepn")
    );

    // Rows of different lengths, the header shaded, cells without an alignment on the left, no paragraph of its own
    // before the table, and the text after it in full.
    let doc = page("<table><tr><th>a</th></tr><tr><td>b</td><td>c</td></tr></table><p>d\ne</p>");
    assert!(doc.contains("\\fs22\\cf1\n\\trowd") && doc.contains("d e\\par"), "{doc}");
    assert_eq!((count(&doc, "\\clcbpat2"), count(&doc, "\\cellx"), count(&doc, "\\ql")), (1, 3, 3), "{doc}");
    assert!(!doc.contains("\\sl-0"), "no space, no paragraph for it: {doc}");
    assert_eq!(count(&doc, "\\par\n"), 2, "the one that ends the table and the text: {doc}");

    let doc = page("<footer><div>a</div><div>b</div><div>c</div></footer><p>d\ne</p>");
    for (align, end, text) in [("\\ql", 3000, "a"), ("\\qc", 6000, "b"), ("\\qr", 9000, "c")] {
        assert!(doc.contains(&format!("\\cellx{end}")), "{doc}");
        assert!(
            doc.contains(&format!("\\pard\\intbl{align}\\sb120\\sa0\\plain\\fs22\\cf1 \\fs15\\cf8 {text}\\cell")),
            "{doc}"
        );
    }
    assert!(doc.contains("\\keepn\\fs2\\par\n\\trowd\\trgaph0\\clbrdrt") && doc.contains("d e\\par"), "{doc}");
    assert_eq!(count(&doc, "\\par\n"), 2, "the space above it and the text: {doc}");
}

/// Pictures beside the document or on a drive. Never a server share or a device path: Windows would open those
/// over SMB and send this user's credentials to whoever a document names.
#[test]
fn local_picture_paths() {
    let dir = r"C:\Docs";
    assert_eq!(rtf::picture_path("logo.png", dir).as_deref(), Some(r"C:\Docs\logo.png"));
    assert_eq!(rtf::picture_path("img/my%20logo.png", dir).as_deref(), Some(r"C:\Docs\img\my logo.png"));
    assert_eq!(rtf::picture_path("../shared/logo.png", dir).as_deref(), Some(r"C:\Docs\..\shared\logo.png"));
    assert_eq!(rtf::picture_path("D:/Pictures/logo.png", dir).as_deref(), Some(r"D:\Pictures\logo.png"));
    // A document opened from a share may show the pictures beside it.
    assert_eq!(rtf::picture_path("a.png", r"\\nas\team").as_deref(), Some(r"\\nas\team\a.png"));
    let refused = [
        "//server/share/x:y.png",
        r"\\server\share\logo.png",
        "%5C%5Cserver/share/a.png",
        r"\/server/share/a.png",
        r"\\?\C:\x.png",
        r"\\.\pipe\x",
        "/root.png",
        "C:",
        "C:logo.png",
        "file://server/share/a.png",
        "x:y.png",
    ];
    for src in refused {
        assert_eq!(rtf::picture_path(src, dir), None, "{src}");
    }
}

/// Microsoft Print to PDF gives the Windows account's full name as the PDF's author: blanked where it stands, so
/// the cross-reference table's offsets stay right. Not in a stream, which comes before the document information.
#[test]
fn pdf_author_blanked() {
    let streams = &b"1 0 obj\n<< /Length 20 >>\nstream\n/Author (in a stream)\nendstream\nendobj\n9 0 obj\n<<\n"[..];
    let entry = &b"/Author (\xfe\xff\x00a\\)(b) c)"[..];
    let rest = &b"\n/Title (t)\n>>\nendobj\nxref\n"[..];
    let mut pdf = [streams, entry, rest].concat();
    assert!(rtf::blank_pdf_author(&mut pdf));
    assert_eq!(pdf, [streams, &vec![b' '; entry.len()], rest].concat());
    assert!(!rtf::blank_pdf_author(&mut pdf), "blanked once");
    let mut hex = b"endstream\n<< /Author <FEFF0041> /Title (t) >>".to_vec();
    assert!(rtf::blank_pdf_author(&mut hex));
    assert_eq!(hex, b"endstream\n<<                    /Title (t) >>");
    let mut close = b"endstream\n<</Author<FEFF>/Title(t)>>".to_vec();
    assert!(rtf::blank_pdf_author(&mut close));
    assert_eq!(close, b"endstream\n<<             /Title(t)>>", "nothing after it");
    for other in [&b"endstream\n<< /Author <FEFF"[..], b"endstream\n<< /Author 5 0 R >>", b"endstream\n<< /Author"] {
        let mut pdf = other.to_vec();
        assert!(!rtf::blank_pdf_author(&mut pdf) && pdf == other);
    }
    let mut open = b"endstream\n<< /Author (no end >>".to_vec();
    assert!(!rtf::blank_pdf_author(&mut open));
    assert_eq!(open, b"endstream\n<< /Author (no end >>", "left as it is");
}
