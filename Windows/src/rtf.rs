//! The page as RichEdit shows and prints it: the HTML that markdown.rs and brand.rs write, turned into RTF with
//! the look of WriterKit/PageTemplate.swift's CSS (sizes in CSS pixels, 15 twips each). Quotes, code blocks,
//! rules, the header and the footer are one-cell table rows, because RichEdit draws cell borders and shading but
//! not paragraph ones.

use crate::brand::{safe_colour, safe_font, Brand};
use alloc::{format, string::String, vec::Vec};

/// Twips per CSS pixel (at 96 dpi).
const PX: i32 = 15;
/// The tallest a picture is shown: the PDF's text height (A4's 842 pt less two 84 pt bands) less 12 pt for the
/// space above its paragraph (\sb225). RichEdit squashes a picture over 32,767 twips high, and a taller one would
/// not fit on a page.
const PICTURE_HEIGHT: i32 = (842 - 2 * 84 - 12) * 20;

/// Body text (15 px, ink): every paragraph and cell starts from it, as \\pard keeps the character formatting.
const PLAIN: &str = "\\plain\\fs22\\cf1 ";

/// What the page looks like: the brand's colours and fonts, or the plain page's.
pub struct Look {
    pub ink: (u8, u8, u8),
    pub primary: (u8, u8, u8),
    pub secondary: (u8, u8, u8),
    pub body_font: String,
    pub mono_font: String,
    /// The text width, in twips.
    pub width: i32,
}

impl Look {
    /// The page's look: the brand's colours and fonts (only safe ones reach the RTF), else WriterKit's plain page.
    pub fn of(brand: Option<&Brand>, width: i32) -> Look {
        let font = |name: &str, default: &str| {
            let name = safe_font(name);
            if name.is_empty() {
                String::from(default)
            } else {
                name
            }
        };
        let plain = (0x1A, 0x1A, 0x1A);
        match brand {
            Some(b) => Look {
                ink: safe_colour(&b.ink, plain),
                primary: safe_colour(&b.primary, plain),
                secondary: safe_colour(&b.secondary, (0x0B, 0x57, 0xD0)),
                body_font: font(&b.body_font, "Segoe UI"),
                mono_font: font(&b.mono_font, "Consolas"),
                width,
            },
            None => Look {
                ink: plain,
                primary: plain,
                secondary: (0x0B, 0x57, 0xD0),
                body_font: "Segoe UI".into(),
                mono_font: "Consolas".into(),
                width,
            },
        }
    }
}

/// A data: URL's bytes (base64 or percent-encoded).
pub fn data_url(url: &str) -> Option<Vec<u8>> {
    let (meta, data) = url.get(5..)?.split_once(',')?;
    if !meta.to_ascii_lowercase().ends_with(";base64") {
        return Some(percent_decoded(data).into_bytes());
    }
    let value = |c: u8| match c {
        b'A'..=b'Z' => Some(c - b'A'),
        b'a'..=b'z' => Some(c - b'a' + 26),
        b'0'..=b'9' => Some(c - b'0' + 52),
        b'+' | b'-' => Some(62),
        b'/' | b'_' => Some(63),
        _ => None,
    };
    let (mut out, mut bits, mut acc) = (Vec::new(), 0, 0u32);
    for c in data.bytes().filter(|c| !c.is_ascii_whitespace() && *c != b'=') {
        acc = acc << 6 | value(c)? as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Some(out)
}

/// Where a picture's `src` is on disk: beside the document in `dir`, or a full drive path. None for a server share,
/// a device path or anything else with a colon: opening \\server\share sends this user's Windows credentials to that
/// server, so a document must not be able to name one.
pub fn picture_path(src: &str, dir: &str) -> Option<String> {
    let path = percent_decoded(src).replace('/', "\\");
    let b = path.as_bytes();
    if b.len() > 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\' {
        return Some(path);
    }
    (!path.starts_with('\\') && !path.contains(':')).then(|| format!("{dir}\\{path}"))
}

/// %XX escapes decoded (a file name in a Markdown link: "my%20logo.png").
pub fn percent_decoded(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (Vec::new(), 0);
    while i < b.len() {
        let hex =
            b.get(i + 1..i + 3).and_then(|h| core::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
        match (b[i], hex) {
            (b'%', Some(v)) => {
                out.push(v);
                i += 3;
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// An image RichEdit can show: PNG or JPEG bytes and the size in pixels.
pub struct Picture {
    pub png: bool,
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

impl Picture {
    /// PNG or JPEG bytes with their size read from the header; None for other formats (SVG, WebP, GIF...).
    pub fn new(data: Vec<u8>) -> Option<Picture> {
        let be = |b: &[u8]| b.iter().fold(0u32, |v, &x| v << 8 | x as u32);
        if data.starts_with(b"\x89PNG\r\n\x1a\n") && data.len() > 24 && &data[12..16] == b"IHDR" {
            let (width, height) = (be(&data[16..20]), be(&data[20..24]));
            return (width > 0 && height > 0).then_some(Picture { png: true, width, height, data });
        }
        if !data.starts_with(&[0xFF, 0xD8]) {
            return None;
        }
        let mut i = 2;
        while i + 9 < data.len() && data[i] == 0xFF {
            let (kind, len) = (data[i + 1], be(&data[i + 2..i + 4]) as usize);
            if (0xC0..=0xCF).contains(&kind) && !matches!(kind, 0xC4 | 0xC8 | 0xCC) {
                let (height, width) = (be(&data[i + 5..i + 7]), be(&data[i + 7..i + 9]));
                return (width > 0 && height > 0).then_some(Picture { png: false, width, height, data });
            }
            i += 2 + len;
        }
        None
    }

    /// The picture at `width` x `height` twips.
    pub fn rtf(&self, width: i32, height: i32) -> String {
        let kind = if self.png { "pngblip" } else { "jpegblip" };
        let mut out = format!("{{\\pict\\{kind}\\picw{}\\pich{}", self.width, self.height);
        out.push_str(&format!("\\picwgoal{width}\\pichgoal{height} "));
        for b in &self.data {
            out.push(char::from_digit(*b as u32 >> 4, 16).unwrap_or('0'));
            out.push(char::from_digit(*b as u32 & 15, 16).unwrap_or('0'));
        }
        out + "}"
    }

    /// Its size for `height` twips (and at most `max_width`), or its own size within `max_width` and a page.
    pub fn fit(&self, height: Option<i32>, max_width: i32) -> (i32, i32) {
        let (w, h) = (self.width as i64, self.height as i64);
        let (mut tw, mut th) = match height {
            Some(t) => ((w * t as i64 / h) as i32, t),
            None => ((w * PX as i64) as i32, (h * PX as i64) as i32),
        };
        if tw > max_width {
            th = (th as i64 * max_width as i64 / tw as i64) as i32;
            tw = max_width;
        }
        if th > PICTURE_HEIGHT {
            tw = (tw as i64 * PICTURE_HEIGHT as i64 / th as i64) as i32;
            th = PICTURE_HEIGHT;
        }
        (tw.max(1), th.max(1))
    }
}

/// RTF for a whole page. `picture` gets an image's src and returns it when it can be shown.
pub fn document(html: &str, look: &Look, picture: &mut dyn FnMut(&str) -> Option<Picture>) -> String {
    let colour = |c: (u8, u8, u8)| format!("\\red{}\\green{}\\blue{};", c.0, c.1, c.2);
    let mut out = format!(
        "{{\\rtf1\\ansi\\deff0\\uc1{{\\fonttbl{{\\f0\\fnil {};}}{{\\f1\\fmodern {};}}{{\\f2\\fnil Segoe UI;}}}}",
        look.body_font, look.mono_font
    );
    out.push_str("{\\colortbl;");
    for c in [look.ink, look.primary, look.secondary, (85, 85, 85), (244, 245, 246), (221, 221, 221)] {
        out.push_str(&colour(c));
    }
    out.push_str(&colour((255, 255, 255)));
    out.push_str(&colour((102, 102, 102)));
    out.push_str("}\\f0\\fs22\\cf1\n");
    let mut w = Writer {
        look,
        out,
        picture,
        para: None,
        gap: 0,
        quotes: 0,
        lists: Vec::new(),
        pre: false,
        pads: (0, 0),
        row_end: (Frame::Plain, 0),
        size: 22,
        link: None,
        emphasis: false,
        rows: Vec::new(),
        in_table: false,
        header: false,
    };
    for token in Tokens(html) {
        w.token(token);
    }
    w.close();
    w.out + "}"
}

/// Text as RTF: control characters escaped, other than ASCII as \uN?.
pub fn escape(text: &str, out: &mut String) {
    for c in text.chars() {
        match c {
            '\\' | '{' | '}' => {
                out.push('\\');
                out.push(c);
            }
            '\t' => out.push_str("\\tab "),
            c if (c as u32) < 0x20 => {}
            c if c.is_ascii() => out.push(c),
            c => {
                let mut units = [0u16; 2];
                for u in c.encode_utf16(&mut units) {
                    out.push_str(&format!("\\u{}?", *u as i16));
                }
            }
        }
    }
}

enum Token<'a> {
    Open(&'a str, &'a str),
    Close(&'a str),
    Text(&'a str),
}

/// Tags and text of the HTML this crate writes (attributes double-quoted, text escaped).
struct Tokens<'a>(&'a str);

impl<'a> Iterator for Tokens<'a> {
    type Item = Token<'a>;

    fn next(&mut self) -> Option<Token<'a>> {
        let s = self.0;
        if s.is_empty() {
            return None;
        }
        if let Some(tag) = s.strip_prefix('<') {
            let end = tag.find('>').unwrap_or(tag.len());
            self.0 = tag.get(end + 1..).unwrap_or("");
            let tag = &tag[..end];
            if let Some(name) = tag.strip_prefix('/') {
                return Some(Token::Close(name));
            }
            let name_end = tag.find(' ').unwrap_or(tag.len());
            return Some(Token::Open(&tag[..name_end], &tag[name_end..]));
        }
        let end = s.find('<').unwrap_or(s.len());
        self.0 = &s[end..];
        Some(Token::Text(&s[..end]))
    }
}

/// An attribute's value (entities decoded), or "" when the tag doesn't have it.
fn attr(attrs: &str, name: &str) -> String {
    let key = format!(" {name}=\"");
    match attrs.find(&key) {
        Some(at) => {
            let v = &attrs[at + key.len()..];
            unescape(&v[..v.find('"').unwrap_or(v.len())])
        }
        None => String::new(),
    }
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&amp;", "&")
}

/// Where a paragraph sits: plain, in a quote (a row with the brand's bar), or a code block (a shaded row).
#[derive(Clone, Copy, PartialEq)]
enum Frame {
    Plain,
    Quote,
    Code,
}

struct Cell {
    header: bool,
    align: &'static str,
    runs: String,
    /// Characters of text, to size the column to its content as the page's table is.
    chars: usize,
}

struct Writer<'a> {
    look: &'a Look,
    out: String,
    picture: &'a mut dyn FnMut(&str) -> Option<Picture>,
    /// The open paragraph: its properties and text.
    para: Option<(String, String)>,
    /// Space owed before the next block (CSS margins collapse to the larger one).
    gap: i32,
    quotes: i32,
    lists: Vec<(bool, u32)>,
    pre: bool,
    /// Padding above and below the open row of a code block: the block's own is on its first and last rows.
    pads: (i32, i32),
    /// The kind of the last quote or code row and where it ends in `out`.
    row_end: (Frame, usize),
    /// The open paragraph's font size in half points, for inline code (0.9em).
    size: i32,
    /// Inside a link: its target when it can be opened.
    link: Option<bool>,
    /// The last token closed bold or italic text.
    emphasis: bool,
    /// A table or the footer, collected cell by cell.
    rows: Vec<Vec<Cell>>,
    in_table: bool,
    header: bool,
}

impl<'a> Writer<'a> {
    fn token(&mut self, token: Token) {
        let after_emphasis = core::mem::take(&mut self.emphasis);
        match token {
            Token::Text(t) => self.text(&unescape(t), after_emphasis),
            Token::Open(name, attrs) => self.open(name, attrs),
            Token::Close(name) => self.end(name),
        }
    }

    fn text(&mut self, t: &str, after_emphasis: bool) {
        // In a table the line ends between its tags are not text: a cell's text has none.
        if self.in_table && t.contains('\n') {
            return;
        }
        if !self.in_table && self.para.is_none() {
            if t.trim().is_empty() {
                return;
            }
            self.start("", 225);
        }
        if self.pre {
            // A row per line, so a code block longer than a page goes on over pages (rows are never split).
            for (n, line) in t.split('\n').enumerate() {
                if n > 0 {
                    self.pads.1 = 0;
                    self.close();
                    self.start("", 0);
                    self.pads = (0, 150);
                }
                escape(line, self.runs());
            }
            return;
        }
        let mut s = String::new();
        escape(&t.replace('\n', " "), &mut s);
        if let Some(cell) = self.rows.last_mut().and_then(|r| r.last_mut()) {
            cell.chars += t.chars().count();
        }
        // A space just after bold or italic text goes inside it, where it is as wide: the PDF driver drops a space
        // that starts a run in another font, and the PDF's text would read "boldnext".
        let runs = self.runs();
        if after_emphasis && s.starts_with(' ') && runs.ends_with('}') {
            runs.insert(runs.len() - 1, ' ');
            s.remove(0);
        }
        self.runs().push_str(&s);
    }

    /// The text of the open paragraph or table cell.
    fn runs(&mut self) -> &mut String {
        if let Some(cell) = self.rows.last_mut().and_then(|r| r.last_mut()) {
            return &mut cell.runs;
        }
        &mut self.para.get_or_insert_with(Default::default).1
    }

    /// Opens a paragraph with `pard` properties and `margin` twips above it.
    fn start(&mut self, pard: &str, margin: i32) {
        self.close();
        // A code block's row is indented for its list already.
        let indent = if self.pre { 0 } else { 600 * self.lists.len() as i32 };
        self.gap = self.gap.max(margin);
        // The space above a quote or a code block is outside its bar or shading, as on the macOS page, unless the
        // row goes on from one of the same kind.
        let frame = self.frame();
        if frame != Frame::Plain && self.row_end != (frame, self.out.len()) {
            self.spacer();
        }
        let sb = core::mem::take(&mut self.gap);
        let mut props = format!("\\sb{sb}\\sa0\\sl{}\\slmult0\\li{indent}", 17 * 20);
        props.push_str(pard);
        self.size = 22;
        let runs = String::from(match self.frame() {
            Frame::Quote => "\\cf4 ",
            Frame::Code => "\\f1\\fs20 ",
            Frame::Plain => "",
        });
        self.para = Some((props, runs));
    }

    fn frame(&self) -> Frame {
        if self.pre {
            Frame::Code
        } else if self.quotes > 0 {
            Frame::Quote
        } else {
            Frame::Plain
        }
    }

    /// Writes the open paragraph: a plain one, or a one-cell row in a quote or code block.
    fn close(&mut self) {
        let Some((props, runs)) = self.para.take() else { return };
        let left = 240 * (self.quotes - 1).max(0) + if self.pre { 600 * self.lists.len() as i32 } else { 0 };
        let row = match self.frame() {
            Frame::Plain => {
                self.out.push_str(&format!("\\pard{props}{PLAIN}{runs}\\par\n"));
                return;
            }
            Frame::Quote => "\\clbrdrl\\brdrs\\brdrw45\\brdrcf2",
            Frame::Code => "\\clcbpat5",
        };
        let (top, bottom) = core::mem::take(&mut self.pads);
        self.out.push_str(&format!(
            "\\trowd\\trgaph180\\trleft{left}\\trpaddt{top}\\trpaddb{bottom}\\trpaddft3\\trpaddfb3{row}\\cellx{}\n",
            left + self.look.width.max(1440) - left.min(self.look.width / 2)
        ));
        self.out.push_str(&format!("\\pard\\intbl{props}{PLAIN}{runs}\\cell\\row\n"));
        self.row_end = (self.frame(), self.out.len());
    }

    /// Empty space before a row (rows have no margins of their own), on the row's page: a heading before a table
    /// stays with it.
    fn spacer(&mut self) {
        self.close();
        if self.gap > 0 {
            self.out.push_str(&format!("\\pard\\sb0\\sa0\\sl-{}\\slmult0\\keepn\\fs2\\par\n", self.gap));
        }
        self.gap = 0;
    }

    fn margin(&mut self, twips: i32) {
        self.gap = self.gap.max(twips);
    }

    fn open(&mut self, name: &str, attrs: &str) {
        let heading = |n: &str| n.len() == 2 && n.starts_with('h') && (b'1'..=b'6').contains(&n.as_bytes()[1]);
        match name {
            "p" => self.start("", 225),
            n if heading(n) => {
                let size = [45, 34, 26, 22, 19, 15][(n.as_bytes()[1] - b'1') as usize];
                // Kept with the next paragraph on the PDF's pages (page.rs); a quote's rows have no such rule.
                self.start(if self.frame() == Frame::Plain { "\\sl0\\keepn" } else { "\\sl0" }, 280);
                self.size = size;
                self.runs().push_str(&format!("\\b\\cf2\\fs{size} "));
            }
            "ul" | "ol" => {
                self.close();
                if self.lists.is_empty() {
                    self.margin(225);
                }
                let start: u32 = attr(attrs, "start").parse().unwrap_or(1);
                self.lists.push((name == "ol", start));
            }
            "li" => {
                self.start("\\fi-300", 0);
                let depth = self.lists.len();
                let marker = match self.lists.last_mut() {
                    _ if attrs.contains("class=\"task\"") => String::new(),
                    Some((true, n)) => {
                        *n += 1;
                        format!("{}.\\tab ", *n - 1)
                    }
                    _ => format!("{{\\f2 {}}}\\tab ", ["\\u8226?", "\\u9702?", "\\u9642?"][(depth + 2) % 3]),
                };
                self.runs().push_str(&marker);
            }
            "input" => {
                let mark = if attrs.contains(" checked") { "\\u9745?" } else { "\\u9744?" };
                self.runs().push_str(&format!("{mark}\\tab "));
            }
            "blockquote" => {
                self.close();
                self.quotes += 1;
            }
            "pre" => {
                // The text before it (a list item's, a quote's) is closed as what it is, not as code.
                self.close();
                self.margin(225);
                self.pre = true;
                self.start("", 0);
                self.pads = (150, 150);
            }
            "hr" => {
                self.margin(120);
                self.spacer();
                self.out.push_str(&format!(
                    "\\trowd\\trgaph0\\clbrdrt\\brdrs\\brdrw15\\brdrcf2\\cellx{}\
                     \\pard\\intbl\\sl-30\\slmult0\\fs2\\cell\\row\n",
                    self.look.width
                ));
                self.margin(120);
            }
            "table" => {
                self.spacer();
                self.in_table = true;
            }
            "tr" => self.rows.push(Vec::new()),
            "th" | "td" | "div" => {
                let align = match attr(attrs, "style").as_str() {
                    "text-align:center" => "\\qc",
                    "text-align:right" => "\\qr",
                    _ if name == "div" => ["\\ql", "\\qc", "\\qr"][self.rows.last().map_or(0, Vec::len).min(2)],
                    _ => "\\ql",
                };
                if self.rows.is_empty() {
                    self.rows.push(Vec::new());
                }
                let cell = Cell { header: name == "th", align, runs: String::new(), chars: 0 };
                if let Some(row) = self.rows.last_mut() {
                    row.push(cell);
                }
            }
            "header" => {
                self.spacer();
                self.header = true;
                self.start("\\sa150", 0);
            }
            "footer" => {
                self.margin(480);
                self.spacer();
                self.in_table = true;
            }
            "span" => self.runs().push_str("{\\b\\cf2\\fs30 "),
            "strong" => self.runs().push_str("{\\b "),
            "em" => self.runs().push_str("{\\i "),
            "del" => self.runs().push_str("{\\strike "),
            "code" if !self.pre => {
                let size = self.size * 9 / 10;
                self.runs().push_str(&format!("{{\\f1\\fs{size} "));
            }
            "a" => {
                let href = attr(attrs, "href");
                let lower = href.to_ascii_lowercase();
                let opens = ["http://", "https://", "mailto:"].iter().any(|p| lower.starts_with(p));
                let mut s = String::new();
                if opens {
                    s.push_str("{\\field{\\*\\fldinst{HYPERLINK \"");
                    escape(&href.replace('"', "%22"), &mut s);
                    s.push_str("\"}}{\\fldrslt{");
                }
                s.push_str("{\\ul\\cf3 ");
                self.runs().push_str(&s);
                self.link = Some(opens);
            }
            "img" => self.image(attrs),
            "br" => self.runs().push_str("\\line "),
            _ => {}
        }
    }

    fn end(&mut self, name: &str) {
        let heading = name.len() == 2 && name.starts_with('h') && name != "hr";
        match name {
            "p" => {
                self.close();
                self.margin(225);
            }
            _ if heading => {
                self.close();
                self.margin(280);
            }
            "li" => self.close(),
            "ul" | "ol" => {
                self.close();
                self.lists.pop();
                if self.lists.is_empty() {
                    self.margin(225);
                }
            }
            "blockquote" => {
                self.close();
                self.quotes -= 1;
                self.margin(225);
            }
            "pre" => {
                self.close();
                self.pre = false;
                self.margin(225);
            }
            "table" => {
                self.table();
                self.in_table = false;
            }
            "header" => {
                let props = "\\sa150";
                let runs = self.para.take().map(|p| p.1).unwrap_or_default();
                self.out.push_str(&format!(
                    "\\trowd\\trgaph0\\clbrdrb\\brdrs\\brdrw30\\brdrcf2\\cellx{}\
                     \\pard\\intbl{props}{PLAIN}{runs}\\cell\\row\n",
                    self.look.width
                ));
                self.header = false;
                self.margin(360);
            }
            "footer" => {
                self.footer_row();
                self.in_table = false;
            }
            "strong" | "em" => {
                self.runs().push('}');
                self.emphasis = true;
            }
            "span" | "del" => self.runs().push('}'),
            "code" if !self.pre => self.runs().push('}'),
            "a" => {
                let close = if self.link == Some(true) { "}}}}" } else { "}" };
                self.runs().push_str(close);
                self.link = None;
            }
            _ => {}
        }
    }

    fn image(&mut self, attrs: &str) {
        let (src, alt) = (attr(attrs, "src"), attr(attrs, "alt"));
        let width = self.look.width - 600 * self.lists.len() as i32;
        match (self.picture)(&src) {
            Some(p) => {
                let (w, h) = p.fit(self.header.then_some(36 * PX), width);
                let pict = p.rtf(w, h);
                self.runs().push_str(&pict);
            }
            None => {
                let mut s = String::from("{\\i\\cf8 ");
                escape(&alt, &mut s);
                s.push('}');
                self.runs().push_str(&s);
            }
        }
    }

    /// The collected table: columns as wide as their text (about 8 px a character, 10 in the bold head, and 8 px
    /// padding each side), narrowed to fit the page; grey cell borders, head cells in the brand's colour.
    fn table(&mut self) {
        let rows = core::mem::take(&mut self.rows);
        let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
        let left = 600 * self.lists.len() as i32;
        let need = |cell: &Cell| cell.chars as i32 * if cell.header { 10 } else { 8 } * PX + 16 * PX;
        let mut widths: Vec<i32> =
            (0..columns).map(|c| rows.iter().filter_map(|r| r.get(c)).map(need).max().unwrap_or(0)).collect();
        let (total, room) = (widths.iter().sum::<i32>().max(1), self.look.width - left);
        if total > room {
            widths.iter_mut().for_each(|w| *w = (*w as i64 * room as i64 / total as i64) as i32);
            let rest = room - widths.iter().sum::<i32>();
            if let Some(last) = widths.last_mut() {
                *last += rest;
            }
        }
        let border = "\\brdrs\\brdrw15\\brdrcf6";
        for row in rows {
            self.out.push_str(&format!("\\trowd\\trgaph120\\trleft{left}\\trpaddt60\\trpaddb60\\trpaddft3\\trpaddfb3"));
            let mut x = left;
            for (n, cell) in row.iter().enumerate() {
                let shade = if cell.header { "\\clcbpat2" } else { "" };
                x += widths[n];
                self.out.push_str(&format!(
                    "\\clbrdrt{border}\\clbrdrl{border}\\clbrdrb{border}\\clbrdrr{border}{shade}\\cellx{x}"
                ));
            }
            for cell in &row {
                // The header row: kept with the first row, and repeated on the pages a long table continues on.
                let (keep, head) = if cell.header { ("\\keepn", "\\b\\cf7 ") } else { ("", "") };
                self.out.push_str(&format!("\\pard\\intbl{keep}{}\\sa0{PLAIN}{head}{}\\cell", cell.align, cell.runs));
            }
            self.out.push_str("\\row\n");
        }
        // Rows that follow (a quote, a code block) are not the table's: page.rs would repeat its header above them.
        self.out.push_str("\\pard\\sb0\\sa0\\sl-1\\slmult0\\fs2\\par\n");
        self.margin(225);
    }

    /// The footer: left, middle and right parts under a thin rule in the brand's colour, 10 px grey.
    fn footer_row(&mut self) {
        let cells = core::mem::take(&mut self.rows).into_iter().flatten().collect::<Vec<_>>();
        let width = self.look.width / 3;
        self.out.push_str("\\trowd\\trgaph0");
        for n in 0..cells.len() as i32 {
            self.out.push_str(&format!("\\clbrdrt\\brdrs\\brdrw15\\brdrcf2\\cellx{}", width * (n + 1)));
        }
        for cell in &cells {
            self.out
                .push_str(&format!("\\pard\\intbl{}\\sb120\\sa0{PLAIN}\\fs15\\cf8 {}\\cell", cell.align, cell.runs));
        }
        self.out.push_str("\\row\n");
    }
}

/// Blanks the author in a PDF's document information, which follows its streams: Microsoft Print to PDF gives the
/// Windows account's full name, and the macOS app's PDFs have none. Spaces of the same length keep the offsets in
/// the cross-reference table right. False when there is no author to blank.
pub fn blank_pdf_author(pdf: &mut [u8]) -> bool {
    let from = pdf.windows(9).rposition(|w| w == b"endstream").unwrap_or(0);
    let Some(at) = pdf[from..].windows(7).position(|w| w == b"/Author").map(|n| from + n) else { return false };
    let mut end = at + 7;
    while pdf.get(end).is_some_and(u8::is_ascii_whitespace) {
        end += 1;
    }
    match pdf.get(end) {
        // A string: backslash escapes, and parentheses that pair within it.
        Some(b'(') => {
            let mut depth = 0;
            while let Some(&c) = pdf.get(end) {
                end += 1;
                match c {
                    b'\\' => end += 1,
                    b'(' => depth += 1,
                    b')' => depth -= 1,
                    _ => {}
                }
                if depth == 0 {
                    break;
                }
            }
            if depth != 0 {
                return false;
            }
        }
        Some(b'<') => match pdf[end..].iter().position(|&c| c == b'>') {
            Some(n) => end += n + 1,
            None => return false,
        },
        _ => return false,
    }
    pdf[at..end].fill(b' ');
    true
}
