//! Brands as WriterKit/Brand.swift has them, in the same brands.json, and the page's header and footer from
//! WriterKit/PageTemplate.swift. Reading and writing the file is the app's (atomic, in %APPDATA%).

use crate::json::{s, Json};
use crate::markdown::escape;
use alloc::{format, string::String, vec, vec::Vec};

/// A corporate identity for the preview and the PDF: colours, fonts, logo, footer lines.
#[derive(Clone, Debug, PartialEq)]
pub struct Brand {
    pub id: String,
    pub name: String,
    pub website: String,
    /// Headings, rules, table heads (#RRGGBB).
    pub primary: String,
    /// Links.
    pub secondary: String,
    /// Body text.
    pub ink: String,
    /// Font family names (shipped with the app or installed); "" = the system font.
    pub body_font: String,
    pub mono_font: String,
    /// https: or data: URL; "" = the brand name as a word mark.
    pub logo_url: String,
    /// The footer's left lines: address, contact and legal lines.
    pub footer_lines: Vec<String>,
    /// The footer's middle and right lines; None: none in the middle, the page number ("n/N") on the right.
    pub footer_middle: Option<Vec<String>>,
    pub footer_right: Option<Vec<String>>,
    /// Switched off in Settings: kept, but not offered.
    pub inactive: bool,
}

impl Brand {
    pub fn new(id: &str, name: &str, primary: &str, secondary: &str) -> Brand {
        Brand {
            id: id.into(),
            name: name.into(),
            website: String::new(),
            primary: primary.into(),
            secondary: secondary.into(),
            ink: "#1A1A1A".into(),
            body_font: String::new(),
            mono_font: String::new(),
            logo_url: String::new(),
            footer_lines: Vec::new(),
            footer_middle: None,
            footer_right: None,
            inactive: false,
        }
    }

    /// Where New Brand starts when no brand is selected: the fonts that ship with the app.
    pub fn template() -> Brand {
        let mut b = Brand::new("", "New Brand", "#1F5F6B", "#2B3BFF");
        b.ink = "#0A0A0A".into();
        b.body_font = "Hanken Grotesk".into();
        b.mono_font = "Martian Mono".into();
        b
    }

    /// The footer's left, middle and right lines.
    pub fn footer_columns(&self) -> [Vec<String>; 3] {
        let right = self.footer_right.clone().unwrap_or_else(|| vec!["n/N".into()]);
        [self.footer_lines.clone(), self.footer_middle.clone().unwrap_or_default(), right]
    }

    pub fn set_footer_columns(&mut self, columns: [Vec<String>; 3]) {
        let [left, middle, right] = columns;
        (self.footer_lines, self.footer_middle, self.footer_right) = (left, Some(middle), Some(right));
    }

    /// The footer as page `page` of `pages` shows it: blank lines left out, "n/N" as the page number ("1/3").
    pub fn footer_parts(&self, page: usize, pages: usize) -> [Vec<String>; 3] {
        let number = format!("{page}/{pages}");
        self.footer_columns()
            .map(|lines| lines.iter().filter(|l| !l.trim().is_empty()).map(|l| l.replace("n/N", &number)).collect())
    }

    pub fn from_json(v: &Json) -> Option<Brand> {
        let text = |k: &str| v.get(k).and_then(Json::str).map(String::from);
        let lines = |k: &str| v.get(k).map(|a| a.arr().iter().filter_map(Json::str).map(String::from).collect());
        let mut b = Brand::new(&text("id")?, &text("name")?, &text("primary")?, &text("secondary")?);
        b.website = text("website").unwrap_or_default();
        b.ink = text("ink").unwrap_or(b.ink);
        b.body_font = text("bodyFont").unwrap_or_default();
        b.mono_font = text("monoFont").unwrap_or_default();
        b.logo_url = text("logoURL").unwrap_or_default();
        b.footer_lines = lines("footerLines").unwrap_or_default();
        b.footer_middle = lines("footerMiddle");
        b.footer_right = lines("footerRight");
        b.inactive = v.get("inactive") == Some(&Json::Bool(true));
        Some(b)
    }

    /// Keys sorted, as WriterKit's JSONEncoder writes them; optional ones left out when unset.
    pub fn to_json(&self) -> Json {
        let lines = |l: &[String]| Json::Arr(l.iter().map(|x| s(x)).collect());
        let mut o = vec![("bodyFont", s(&self.body_font))];
        o.extend(self.footer_middle.as_ref().map(|l| ("footerMiddle", lines(l))));
        o.extend(self.footer_right.as_ref().map(|l| ("footerRight", lines(l))));
        o.push(("footerLines", lines(&self.footer_lines)));
        o.extend([("id", s(&self.id))]);
        o.extend(self.inactive.then_some(("inactive", Json::Bool(true))));
        o.extend([("ink", s(&self.ink)), ("logoURL", s(&self.logo_url)), ("monoFont", s(&self.mono_font))]);
        o.extend([("name", s(&self.name)), ("primary", s(&self.primary)), ("secondary", s(&self.secondary))]);
        o.push(("website", s(&self.website)));
        o.sort_by(|a, b| a.0.cmp(b.0));
        Json::Obj(o.into_iter().map(|(k, v)| (String::from(k), v)).collect())
    }
}

/// The user's brands (usable or not: Settings shows all).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BrandStore {
    pub all: Vec<Brand>,
}

impl BrandStore {
    /// brands.json as WriterKit writes it; an unreadable file is no brands, as there.
    pub fn parse(text: &str) -> BrandStore {
        let all = Json::parse(text).map(|v| v.arr().iter().filter_map(Brand::from_json).collect());
        BrandStore { all: all.unwrap_or_default() }
    }

    pub fn to_json(&self) -> String {
        Json::Arr(self.all.iter().map(Brand::to_json).collect()).to_pretty()
    }

    pub fn usable(&self) -> impl Iterator<Item = &Brand> {
        self.all.iter().filter(|b| !b.inactive)
    }

    pub fn brand(&self, id: &str) -> Option<&Brand> {
        self.all.iter().find(|b| b.id == id)
    }

    /// The brand to use for an id: itself while usable, else the first usable one (a deleted or switched-off
    /// default falls back); None when there is none.
    pub fn usable_brand(&self, id: &str) -> Option<&Brand> {
        self.usable().find(|b| b.id == id).or_else(|| self.usable().next())
    }

    /// Adds or replaces a brand (by id); the caller writes the file.
    pub fn save(&mut self, brand: Brand) {
        match self.all.iter_mut().find(|b| b.id == brand.id) {
            Some(b) => *b = brand,
            None => self.all.push(brand),
        }
    }

    pub fn remove(&mut self, id: &str) {
        self.all.retain(|b| b.id != id);
    }
}

/// The page's header: the logo (top left), else the brand name as a word mark.
pub fn header_html(brand: &Brand) -> String {
    let mark = if brand.logo_url.is_empty() {
        format!("<span>{}</span>", escape(&brand.name))
    } else {
        format!("<img src=\"{}\" alt=\"{}\">", escape(&brand.logo_url), escape(&brand.name))
    };
    format!("<header class=\"brand\">{mark}</header>")
}

/// Left, middle and right parts, one line per `<br>`; "" when all are empty.
pub fn footer_html(brand: &Brand) -> String {
    let parts = brand.footer_parts(1, 1);
    if parts.iter().all(Vec::is_empty) {
        return String::new();
    }
    let columns: String = parts
        .iter()
        .map(|lines| format!("<div>{}</div>", lines.iter().map(|l| escape(l)).collect::<Vec<_>>().join("<br>")))
        .collect();
    format!("<footer class=\"brand\">{columns}</footer>")
}

/// "#RRGGBB" as (red, green, blue); None for anything else.
pub fn rgb(hex: &str) -> Option<(u8, u8, u8)> {
    let digits = hex.strip_prefix('#').filter(|d| d.len() == 6 && d.bytes().all(|b| b.is_ascii_hexdigit()))?;
    let v = u32::from_str_radix(digits, 16).ok()?;
    Some(((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

/// Only #RRGGBB reaches the page.
pub fn safe_colour(hex: &str, fallback: (u8, u8, u8)) -> (u8, u8, u8) {
    rgb(hex).unwrap_or(fallback)
}

/// Only letters, digits and spaces reach the page's font table.
pub fn safe_font(name: &str) -> String {
    String::from(name.chars().filter(|c| c.is_alphanumeric() || *c == ' ').collect::<String>().trim())
}

/// A brand colour toned to stay readable on the editor's background (MarkdownEditor.swift): a dark colour is
/// lightened on a dark background, a light one darkened on a light background.
pub fn readable(c: (u8, u8, u8), dark_background: bool) -> (u8, u8, u8) {
    let (r, g, b) = (c.0 as f32 / 255.0, c.1 as f32 / 255.0, c.2 as f32 / 255.0);
    let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let mix = |v: u8, toward: f32, amount: f32| (v as f32 + (toward - v as f32) * amount + 0.5) as u8;
    if dark_background && luma < 0.45 {
        (mix(c.0, 255.0, 0.5), mix(c.1, 255.0, 0.5), mix(c.2, 255.0, 0.5))
    } else if !dark_background && luma > 0.6 {
        (mix(c.0, 0.0, 0.4), mix(c.1, 0.0, 0.4), mix(c.2, 0.0, 0.4))
    } else {
        c
    }
}

/// A new brand's id, a version 4 UUID as WriterKit makes them, from 16 random bytes.
pub fn new_id(mut random: [u8; 16]) -> String {
    random[6] = random[6] & 0x0F | 0x40;
    random[8] = random[8] & 0x3F | 0x80;
    let hex: Vec<String> = random.iter().map(|b| format!("{b:02X}")).collect();
    [&hex[0..4], &hex[4..6], &hex[6..8], &hex[8..10], &hex[10..16]].map(|g| g.concat()).join("-")
}

/// A picture's size in pixels from its header, for the formats Writer decodes: PNG, JPEG, GIF and BMP. None for any
/// other (GDI+ would also read TIFF, icons and metafiles) and for a size `sane_size` refuses.
pub fn logo_size(b: &[u8]) -> Option<(u32, u32)> {
    let be = |i: usize, n: usize| b.get(i..i + n).map(|s| s.iter().fold(0u32, |v, &x| v << 8 | x as u32));
    let le = |i: usize, n: usize| b.get(i..i + n).map(|s| s.iter().rev().fold(0u32, |v, &x| v << 8 | x as u32));
    let (w, h) = if b.starts_with(b"\x89PNG\r\n\x1a\n") && b.get(12..16) == Some(b"IHDR") {
        (be(16, 4)?, be(20, 4)?)
    } else if b.starts_with(&[0xFF, 0xD8]) {
        // Segments up to the frame header (SOF0 to SOF15; C4, C8 and CC are other segments), fill bytes skipped. The
        // scan (DA) or a marker without a length (01, D0 to D9) before it: not a header we can trust.
        let mut i = 2;
        loop {
            if *b.get(i)? != 0xFF {
                return None;
            }
            let marker = *b.get(i + 1)?;
            if marker == 0xFF {
                i += 1;
                continue;
            }
            let len = be(i + 2, 2)? as usize;
            if matches!(marker, 0x01 | 0xD0..=0xDA) || len < 2 {
                return None;
            }
            if (0xC0..=0xCF).contains(&marker) && !matches!(marker, 0xC4 | 0xC8 | 0xCC) {
                break (be(i + 7, 2)?, be(i + 5, 2)?);
            }
            i += 2 + len;
        }
    } else if b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a") {
        (le(6, 2)?, le(8, 2)?)
    } else if b.starts_with(b"BM") {
        match le(14, 4)? {
            12 => (le(18, 2)?, le(20, 2)?),
            _ => (le(18, 4)?, (le(22, 4)? as i32).unsigned_abs()), // a negative height: rows top-down
        }
    } else {
        return None;
    };
    sane_size(w, h).then_some((w, h))
}

/// Whether a picture of `w` x `h` pixels may be decoded: at most 16384 pixels a side and 16 megapixels (64 MB as
/// GDI+ and RichEdit hold it). A small file can claim far more.
pub fn sane_size(w: u32, h: u32) -> bool {
    (1..=16384).contains(&w) && (1..=16384).contains(&h) && w as u64 * h as u64 <= 1 << 24
}
