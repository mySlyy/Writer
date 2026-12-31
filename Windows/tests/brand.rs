//! WriterKit's BrandTests on the same fixtures: website colours, the brand store, the page's header and footer.

use writer::brand::{
    footer_html, header_html, logo_size, new_id, readable, safe_colour, safe_font, sane_size, Brand, BrandStore,
};
use writer::web::{self, Site};

const HOME: &str = r##"<html><head><title>ACME Tools | Home</title><meta name="theme-color" content="#d1002a">
<link rel="stylesheet" href="/main.css"><link rel="apple-touch-icon" href="/touch.png">
<link href="https://fonts.googleapis.com/css2?family=Open+Sans:wght@400;700&display=swap" rel="stylesheet">
</head><body><img class="site-logo" src="img/acme.png" alt="ACME"></body></html>"##;
const CSS: &str = "body { font-family: Arial, sans-serif; color: #222; }
a { color: #0055aa; } .btn { background: rgb(0, 85, 170); } h1 { color: #222; } .x { color: #fafafa; }";
const SITE: &str = "https://acme.example/";

/// Fixture pages by URL; every fetch is recorded.
struct Fixture {
    pages: Vec<(&'static str, String)>,
    logo: Option<(&'static str, Vec<u32>)>,
    fetched: Vec<String>,
}

impl Site for Fixture {
    fn fetch(&mut self, url: &str) -> Option<String> {
        self.fetched.push(url.into());
        self.pages.iter().find(|p| p.0 == url).map(|p| p.1.clone())
    }

    fn pixels(&mut self, url: &str) -> Option<Vec<u32>> {
        let (expected, pixels) = self.logo.clone()?;
        assert_eq!(url, expected);
        Some(pixels)
    }
}

fn acme(logo: Option<Vec<u32>>) -> Fixture {
    let pages = vec![(SITE, HOME.into()), ("https://acme.example/main.css", CSS.into())];
    Fixture { pages, logo: logo.map(|p| ("https://acme.example/img/acme.png", p)), fetched: vec![] }
}

fn px(rgb: u32, n: usize) -> Vec<u32> {
    vec![rgb << 8 | 0xFF; n]
}

#[test]
fn website_colours() {
    let mut site = acme(None);
    assert_eq!(web::colours(&mut site, SITE).unwrap(), ["#D1002A", "#0055AA", "#222222"]);
    assert_eq!(site.fetched, [SITE, "https://acme.example/main.css"]);
}

#[test]
fn colours_come_from_the_logo() {
    let mut logo = [px(0x284E5F, 60), px(0xEE5564, 30), px(0xFFFFFF, 5), px(0x2A505F, 3)].concat();
    logo.extend(px(0x808080, 1).into_iter().chain(px(0x00FF00, 1)));
    logo.push(0xFF000000);
    assert_eq!(web::logo_colours(&logo), ["#284E5F", "#EE5564"], "merged, white/grey/rare/clear out");
    assert_eq!(web::colours(&mut acme(Some(logo)), SITE).unwrap(), ["#284E5F", "#EE5564", "#222222"]);
    let mut unreadable = acme(None);
    unreadable.logo = None;
    assert_eq!(web::colours(&mut unreadable, SITE).unwrap()[0], "#D1002A", "an unreadable logo falls back to the CSS");
}

/// Greys and near whites of a logo are no colours, however many there are, and 2 % of it is enough for one.
#[test]
fn colours_a_logo_has() {
    let logo = [px(0x808080, 400), px(0xE6FFE6, 400), px(0x284E5F, 180), px(0xEE5564, 20)].concat();
    assert_eq!(web::logo_colours(&logo), ["#284E5F", "#EE5564"]);
}

/// What a stylesheet calls a colour, and what only looks like one.
#[test]
fn colours_in_text() {
    for (text, colour) in [
        ("#D1002A", "#D1002A"),
        ("a:#abc;", "#AABBCC"),
        ("#123 g", "#112233"),
        ("rgb(1, 2,3)", "#010203"),
        ("rgba( 1 2 300 )", "#0102FF"),
    ] {
        assert_eq!(web::ranked(text), [colour], "{text}");
    }
    for text in [
        "&#123456;",
        "a#123456",
        "_#123456",
        "#1234",
        "#1234567",
        "#123g",
        "#123_",
        "#12345g", // hex
        "rgb(1,2)",
        "rgb(1,2,3,4)",
        "rgba(1,2,3,0.5)",
        "rgb(1,2,3",
        "rgb(-1,2,3)", // rgb
    ] {
        assert!(web::ranked(text).is_empty(), "{text}");
    }
}

#[test]
fn svg_logo_and_social_colours() {
    let page = r##"<meta name="theme-color" content="#ffffff"><img id="logo" src="/logo.svg">"##;
    let css = ".in { color: #0A66C2 } .in2 { color: #0a66c2 } .cta { color: #7c3aed } p { color: #0f172a }";
    let svg = r##"<svg><path fill="#2b3bff"/><path fill="#2B3BFF"/><circle fill="#fff"/><path fill="#EE5564"/></svg>"##;
    let pages = vec![(SITE, format!("{page}<style>{css}</style>")), ("https://acme.example/logo.svg", svg.into())];
    let mut site = Fixture { pages, logo: None, fetched: vec![] };
    assert_eq!(web::colours(&mut site, SITE).unwrap(), ["#2B3BFF", "#EE5564", "#0F172A"]);
    let from_css = web::css_colours(css, page).unwrap();
    assert_eq!([&from_css[0], &from_css[1]], ["#7C3AED", "#7C3AED"], "no white primary, no LinkedIn blue");
}

#[test]
fn logo_named_in_script() {
    let page = concat!(
        r##"<meta name="theme-color" content="#7c3aed"><script type="module" src="/assets/app.js"></script>"##,
        r#"<script src="https://stats.example/s.js"></script>"#
    );
    let script = r#"x({src:"https://cdn.example/u/1/acme-horizontal-logo.png",alt:"logo"})"#;
    let pages = vec![(SITE, page.into()), ("https://acme.example/assets/app.js", script.into())];
    let pixels = [vec![0xC84770FF; 50], vec![0x111111FF; 10]].concat();
    let mut site =
        Fixture { pages, logo: Some(("https://cdn.example/u/1/acme-horizontal-logo.png", pixels)), fetched: vec![] };
    assert_eq!(web::colours(&mut site, SITE).unwrap()[0], "#C84770");
    assert!(!site.fetched.iter().any(|u| u == "https://stats.example/s.js"));
}

/// The path of a script's logo: its file is called so, not only a folder, and ends as a picture's name does.
#[test]
fn logo_paths_in_scripts() {
    for (script, found) in [
        ("'a/logo/x.png','/b/my-logo_2.svg'", Some("https://acme.example/b/my-logo_2.svg")),
        ("'logo.pngx' + 'logo.png_1'", None),
    ] {
        assert_eq!(web::logo("", SITE, script).as_deref(), found, "{script}");
    }
}

#[test]
fn fallbacks() {
    let touch = web::logo(r#"<link rel="apple-touch-icon" href="/t.png">"#, SITE, "");
    assert_eq!(touch.as_deref(), Some("https://acme.example/t.png"));
    assert_eq!(web::css_colours("color: #333; background: #fff", ""), None);
}

/// A page made to be slow to read takes no longer than its size: each of these took minutes when every "<", "logo"
/// or "rgb(" was read to the end of the page again.
#[test]
fn hostile_pages_are_read_in_one_pass() {
    let n = 1 << 18;
    let pages = ["<".repeat(4 * n) + ">", "logo".repeat(n), "logo/".repeat(n), "rgb(".repeat(n) + ")"];
    for page in &pages {
        let start = std::time::Instant::now();
        assert!(web::tags(page).is_empty());
        assert_eq!(web::logo(page, SITE, page), None);
        assert_eq!(web::css_colours(page, page), None);
        assert!(start.elapsed() < std::time::Duration::from_secs(2), "{} took {:?}", &page[..5], start.elapsed());
    }
}

/// A "<" that starts no tag name, as in "1 < 2", "<<", "</p>" or "<3", is passed over and the tag after it still read.
#[test]
fn stray_brackets_are_passed_over() {
    let page = r#"1 < 2 <<img src="a.png"> </p><3 <link rel="icon" href="/i.ico"><>"#;
    let pair = |k: &str, v: &str| (String::from(k), String::from(v));
    let expected = vec![
        vec![pair("tag", "img"), pair("src", "a.png")],
        vec![pair("tag", "link"), pair("rel", "icon"), pair("href", "/i.ico")],
    ];
    assert_eq!(web::tags(page), expected);
}

/// Other tags are left out, and a value without quotes does not cost the ones after it.
#[test]
fn tags_read() {
    let pair = |k: &str, v: &str| (String::from(k), String::from(v));
    let page = r#"<div id="logo"><img width=10 SRC='a "b".png'></div>"#;
    assert_eq!(web::tags(page), [[pair("tag", "img"), pair("src", "a \"b\".png")]]);
}

#[test]
fn urls() {
    assert_eq!(web::resolve("https://a.example/x/y.html", "../z.png").as_deref(), Some("https://a.example/z.png"));
    assert_eq!(
        web::resolve("https://a.example/x/", "//cdn.example/l.png").as_deref(),
        Some("https://cdn.example/l.png")
    );
    assert_eq!(web::resolve("https://a.example/", "javascript:alert(1)"), None, "only http and https are fetched");
    assert_eq!(web::resolve("https://a.example/", "file:///C:/Windows/win.ini"), None);
    for (base, link, url) in [
        ("https://a.example", "x.png", "https://a.example/x.png"),
        ("https://a.example/b?q=/c/", "/x.png", "https://a.example/x.png"),
        ("https://a.example/b/", "c/d:e.png", "https://a.example/b/c/d:e.png"),
        ("https://a.example/", ":e.png", "https://a.example/:e.png"),
    ] {
        assert_eq!(web::resolve(base, link).as_deref(), Some(url), "{link}");
    }
    assert_eq!(web::host("https://user@A.example:8443/p"), "a.example");
}

#[test]
fn store_keeps_brands() {
    let mut store = BrandStore::default();
    assert_eq!(store.usable_brand(""), None, "no brand: a plain page");
    let mut brand = Brand::new(&new_id([7; 16]), "ACME", "#D1002A", "#0055AA");
    let other = Brand::new(&new_id([9; 16]), "Other", "#000000", "#000000");
    store.save(brand.clone());
    store.save(other.clone());
    assert_eq!(BrandStore::parse(&store.to_json()).all, [brand.clone(), other.clone()]);
    assert_eq!(store.usable_brand("gone").map(|b| &b.id), Some(&brand.id), "a deleted default falls back to the first");
    assert_eq!(store.usable_brand(&other.id), Some(&other));
    assert_eq!((store.brand(&other.id), store.brand("gone")), (Some(&other), None));
    brand.inactive = true;
    store.save(brand.clone());
    let reread = BrandStore::parse(&store.to_json());
    assert_eq!(reread.usable().map(|b| &b.id).collect::<Vec<_>>(), [&other.id], "switched off: kept, not offered");
    assert_eq!(store.usable_brand(&brand.id).map(|b| &b.id), Some(&other.id), "a switched-off default falls back");
    store.remove(&brand.id);
    assert_eq!(BrandStore::parse(&store.to_json()).all, [other]);
    assert_eq!(BrandStore::parse("not json").all, [], "an unreadable file is no brands");
}

/// Every key of a brand, the optional ones too, in the order JSONEncoder's sorted keys give.
#[test]
fn keys_in_sorted_order() {
    let mut brand = Brand::new("1", "ACME", "#D1002A", "#0055AA");
    brand.footer_middle = Some(vec!["m".into()]);
    brand.footer_right = Some(vec!["r".into()]);
    brand.inactive = true;
    let writer::json::Json::Obj(items) = brand.to_json() else { panic!("not an object") };
    let keys: Vec<&str> = items.iter().map(|(k, _)| k.as_str()).collect();
    let mut sorted = keys.clone();
    sorted.sort();
    assert_eq!((keys.len(), &keys), (13, &sorted));
}

/// brands.json as the macOS app writes it (JSONEncoder, pretty printed, sorted keys) reads the same here.
#[test]
fn reads_the_mac_file() {
    let mac = r##"[
  {
    "bodyFont" : "Hanken Grotesk",
    "footerLines" : [
      "ACME GmbH · Hauptstraße 1"
    ],
    "id" : "6E0B1C2A-3D4E-4F50-8A6B-7C8D9E0F1A2B",
    "ink" : "#1A1A1A",
    "logoURL" : "https:\/\/acme.example\/logo.png",
    "monoFont" : "",
    "name" : "ACME",
    "primary" : "#D1002A",
    "secondary" : "#0055AA",
    "website" : "https:\/\/acme.example"
  }
]"##;
    let store = BrandStore::parse(mac);
    assert_eq!(store.all[0].logo_url, "https://acme.example/logo.png");
    assert_eq!(store.all[0].footer_lines, ["ACME GmbH · Hauptstraße 1"]);
    assert_eq!(store.to_json(), mac.replace("\\/", "/"), "written back the same, slashes unescaped");
}

#[test]
fn page_template() {
    let mut acme = Brand::new("1", "ACME", "#0077B5", "#005A8C");
    acme.logo_url = "https://acme.example/logo.webp".into();
    acme.footer_lines = vec!["ACME GmbH · Hauptstraße 1, 10115 Berlin".into(), "Telefon: +49 30 123456".into()];
    assert!(header_html(&acme).contains("<img src=\"https://acme.example/logo.webp\""));
    assert!(footer_html(&acme).contains("<div>ACME GmbH · Hauptstraße 1, 10115 Berlin<br>Telefon: +49 30 123456</div>"));
    let mut parts = acme.clone();
    let [left, _, right] = parts.footer_columns();
    parts.set_footer_columns([left.clone(), vec!["".into(), "Mitte".into()], right]);
    assert!(footer_html(&parts).ends_with("<div>Mitte</div><div>1/1</div></footer>"), "n/N by default");
    parts.footer_right = Some(vec!["a<b".into(), "Page n/N".into()]);
    assert!(footer_html(&parts).ends_with("<div>Mitte</div><div>a&lt;b<br>Page 1/1</div></footer>"));
    assert_eq!(parts.footer_parts(2, 3)[2], ["a<b", "Page 2/3"]);
    let mut bare = Brand::new("3", "ACME", "#0077B5", "#005A8C");
    bare.set_footer_columns([vec![], vec![], vec![]]);
    assert_eq!(footer_html(&bare), "", "no empty footer under a rule");
    let evil = Brand::new("2", "<b>", "red;}", "#123456");
    assert_eq!(safe_colour(&evil.primary, (0x1A, 0x1A, 0x1A)), (0x1A, 0x1A, 0x1A));
    for bad in ["123456", "#123", "#1234567", "#12345g", "#+12345"] {
        assert_eq!(safe_colour(bad, (1, 2, 3)), (1, 2, 3), "{bad}");
    }
    assert_eq!(safe_font("X');}"), "X");
    assert!(header_html(&evil).contains("<span>&lt;b&gt;</span>"));
}

#[test]
fn template_and_ids() {
    let t = Brand::template();
    assert_eq!([&t.name, &t.primary, &t.secondary, &t.ink], ["New Brand", "#1F5F6B", "#2B3BFF", "#0A0A0A"]);
    assert_eq!([&t.body_font, &t.mono_font], ["Hanken Grotesk", "Martian Mono"]);
    let id = new_id([0xAB; 16]);
    assert_eq!(id, "ABABABAB-ABAB-4BAB-ABAB-ABABABABABAB");
}

/// MarkdownEditor.swift's toning: dark brand colours lightened on a dark editor, light ones darkened on a light one.
#[test]
fn readable_colours() {
    assert_eq!(readable((0x1F, 0x5F, 0x6B), true), (0x8F, 0xAF, 0xB5));
    assert_eq!(readable((0x1F, 0x5F, 0x6B), false), (0x1F, 0x5F, 0x6B));
    assert_eq!(readable((0xFF, 0xEE, 0x00), false), (0x99, 0x8F, 0x00));
}

/// Plain http is allowed only to this machine, so "this machine" must be an address, not a name that starts like one.
#[test]
fn loopback_hosts() {
    for host in ["localhost", "127.0.0.1", "127.1.2.3", "[::1]"] {
        assert!(web::loopback(host), "{host}");
    }
    for host in
        ["127.0.0.1.example.com", "127.example.com", "localhost.example.com", "1270.0.0.1", "128.0.0.1", "[::2]", ""]
    {
        assert!(!web::loopback(host), "{host}");
    }
}

/// Only PNG, JPEG, GIF and BMP logos reach GDI+ (it would also read TIFF, icons and metafiles), and only of a size
/// that can be decoded: a small file can claim a picture of gigabytes.
#[test]
fn logo_formats_and_sizes() {
    let png = |w: u32, h: u32| {
        [&b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR"[..], &w.to_be_bytes(), &h.to_be_bytes(), &[8, 6, 0, 0, 0]].concat()
    };
    assert_eq!(logo_size(&png(120, 40)), Some((120, 40)));
    assert_eq!(logo_size(&png(4096, 4096)), Some((4096, 4096)));
    assert_eq!(logo_size(&png(0, 40)), None);
    assert_eq!(logo_size(&png(20_000, 20_000)), None);
    assert_eq!(logo_size(&png(100_000, 10)), None);
    assert_eq!(logo_size(&png(120, 40)[..20]), None);
    // JPEG: the size in the frame header, after other segments.
    let jpeg =
        [&[0xFF, 0xD8, 0xFF, 0xE0, 0, 4, 0, 0, 0xFF, 0xC0, 0, 11, 8][..], &[0, 50, 0, 200], &[1, 1, 0x11, 0]].concat();
    assert_eq!(logo_size(&jpeg), Some((200, 50)));
    assert_eq!(logo_size(&jpeg[..12]), None);
    // Fill bytes (FF) before a marker are skipped, as a decoder skips them.
    let filled = [
        &[0xFF, 0xD8, 0xFF, 0xE0, 0, 4, 0, 0, 0xFF, 0xFF, 0xFF, 0xC0, 0, 11, 8][..],
        &[0, 50, 0, 200],
        &[1, 1, 0x11, 0],
    ]
    .concat();
    assert_eq!(logo_size(&filled), Some((200, 50)));
    // A frame header after the scan, after a marker without a length, or a length under 2: not believed.
    let tiny_sof = [0xFF, 0xC0, 0, 11, 8, 0, 1, 0, 1, 1, 1, 0x11, 0];
    let after_scan = [&[0xFF, 0xD8, 0xFF, 0xDA, 0, 8, 1, 1, 0, 0, 0x3F, 0][..], &tiny_sof].concat();
    assert_eq!(logo_size(&after_scan), None);
    assert_eq!(logo_size(&[&[0xFF, 0xD8, 0xFF, 0xD0][..], &tiny_sof].concat()), None);
    assert_eq!(logo_size(&[&[0xFF, 0xD8, 0xFF, 0xE0, 0, 1][..], &tiny_sof].concat()), None);
    // Something else where a marker must be, and a PNG that does not begin with its header.
    assert_eq!(logo_size(&[&[0xFF, 0xD8, 0][..], &tiny_sof[1..]].concat()), None);
    assert_eq!(logo_size(&[&b"\x89PNG\r\n\x1a\n\0\0\0\x0dtEXt"[..], &[0, 0, 0, 9, 0, 0, 0, 9]].concat()), None);
    let gif = [&b"GIF89a"[..], &[64, 0, 32, 0, 0, 0, 0]].concat();
    assert_eq!(logo_size(&gif), Some((64, 32)));
    // BMP: a bottom-up and a top-down (negative height) BITMAPINFOHEADER, and the old 12-byte header.
    let bmp =
        |w: i32, h: i32| [&b"BM"[..], &[0; 12], &40u32.to_le_bytes(), &w.to_le_bytes(), &h.to_le_bytes()].concat();
    assert_eq!(logo_size(&bmp(30, 20)), Some((30, 20)));
    assert_eq!(logo_size(&bmp(30, -20)), Some((30, 20)));
    assert_eq!(logo_size(&bmp(-30, 20)), None);
    let core = [&b"BM"[..], &[0; 12], &12u32.to_le_bytes(), &30u16.to_le_bytes(), &20u16.to_le_bytes()].concat();
    assert_eq!(logo_size(&core), Some((30, 20)));
    for other in
        [&b"II*\0\x08\0\0\0"[..], b"MM\0*\0\0\0\x08", b"\x01\0\0\0\x6c\0\0\0 EMF", b"\0\0\x01\0\x01\0", b"<svg/>", b""]
    {
        assert_eq!(logo_size(other), None, "{other:?}");
    }
    assert!(sane_size(16384, 1024) && sane_size(4096, 4096) && sane_size(1, 1));
    assert!(!sane_size(16385, 1) && !sane_size(4097, 4096) && !sane_size(0, 1) && !sane_size(1, 0));
}
