//! Markdown to HTML, the rules of WriterKit/Markdown.swift without regular expressions: # headings, paragraphs,
//! **bold**, *italic*, ~~strike~~, `code`, ``` fences, lists (nested by indent, - [ ] task lists), > quotes,
//! | tables |, --- rules, links and images. Raw HTML in the text is shown as text, never run.
//! tests/markdown.rs runs the cases of MarkdownTests.swift against it.

use alloc::{format, string::String, vec, vec::Vec};
use core::cell::Cell;

pub fn html(text: &str) -> String {
    let text = text.replace("\r\n", "\n");
    let lines: Vec<&str> = text.split('\n').collect();
    blocks(&lines, 0)
}

/// Safe inside HTML text and double-quoted attributes.
pub fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

// Blocks

/// Quotes and lists nest at most this deep; deeper markers are text (a line of a thousand ">" must not overflow
/// the stack).
const MAX_DEPTH: usize = 64;

fn blocks(lines: &[&str], depth: usize) -> String {
    let (mut out, mut para, mut i) = (String::new(), Vec::new(), 0);
    let flush = |out: &mut String, para: &mut Vec<&str>| {
        if !para.is_empty() {
            out.push_str(&format!("<p>{}</p>\n", inline(&para.join("\n"))));
        }
        para.clear();
    };
    while i < lines.len() {
        let (line, trimmed) = (lines[i], lines[i].trim());
        let mut html = String::new();
        if trimmed.is_empty() {
            i += 1;
        } else if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            i = fence(lines, i, &mut html);
        } else if let Some((level, text)) = heading(line) {
            html = format!("<h{level}>{}</h{level}>\n", inline(text));
            i += 1;
        } else if is_rule(line) {
            html.push_str("<hr>\n");
            i += 1;
        } else if trimmed.starts_with('>') && depth < MAX_DEPTH {
            i = quote(lines, i, &mut html, depth);
        } else if i + 1 < lines.len() && line.contains('|') && lines[i + 1].contains('|') && is_table_rule(lines[i + 1])
        {
            i = table(lines, i, &mut html);
        } else if depth < MAX_DEPTH && list_item(line).is_some() {
            i = list(lines, i, &mut html, depth);
        } else {
            para.push(line);
            i += 1;
            continue;
        }
        // A block or a blank line ends the paragraph before it.
        flush(&mut out, &mut para);
        out.push_str(&html);
    }
    flush(&mut out, &mut para);
    out
}

/// What follows up to three leading spaces (None for four or more).
fn indent3(line: &str) -> Option<&str> {
    let rest = line.trim_start_matches(' ');
    (line.len() - rest.len() <= 3).then_some(rest)
}

/// `^ {0,3}(#{1,6}) +(.*?)(?: +#+)? *$`: level and text.
fn heading(line: &str) -> Option<(usize, &str)> {
    let s = indent3(line)?;
    let level = s.bytes().take_while(|&b| b == b'#').count();
    let rest = &s[level..];
    if level == 0 || level > 6 || !rest.starts_with(' ') {
        return None;
    }
    let text = rest.trim_start_matches(' ').trim_end_matches(' ');
    let open = text.trim_end_matches('#');
    Some((level, if open.len() < text.len() && open.ends_with(' ') { open.trim_end_matches(' ') } else { text }))
}

/// `^ {0,3}([-*_])(?: *\1){2,} *$`
fn is_rule(line: &str) -> bool {
    let Some(s) = indent3(line) else { return false };
    let Some(c) = s.chars().next().filter(|c| "-*_".contains(*c)) else { return false };
    s.chars().all(|x| x == c || x == ' ') && s.chars().filter(|&x| x == c).count() >= 3
}

/// `^ *\|? *:?-+:? *(?:\| *:?-+:? *)*\|? *$`
fn is_table_rule(line: &str) -> bool {
    let t = line.trim_matches(' ');
    let t = t.strip_prefix('|').unwrap_or(t);
    t.strip_suffix('|').unwrap_or(t).split('|').all(|c| {
        let c = c.trim_matches(' ');
        let c = c.strip_prefix(':').unwrap_or(c);
        let c = c.strip_suffix(':').unwrap_or(c);
        !c.is_empty() && c.bytes().all(|b| b == b'-')
    })
}

/// `^( {0,3})([-*+]|[0-9]{1,9}[.)])( +)(.*)$`: indent, marker, spaces, text.
fn list_item(line: &str) -> Option<(usize, &str, usize, &str)> {
    let s = indent3(line)?;
    let digits = s.bytes().take_while(u8::is_ascii_digit).count();
    let marker = match s.as_bytes().first()? {
        b'-' | b'*' | b'+' => 1,
        _ if (1..=9).contains(&digits) && matches!(s.as_bytes().get(digits), Some(b'.' | b')')) => digits + 1,
        _ => return None,
    };
    let text = s[marker..].trim_start_matches(' ');
    let spaces = s.len() - marker - text.len();
    (spaces > 0).then_some((line.len() - s.len(), &s[..marker], spaces, text))
}

/// A ``` or ~~~ block up to its closing fence (or the end): shown as written.
fn fence(lines: &[&str], start: usize, out: &mut String) -> usize {
    let open = lines[start].trim();
    let (marker, lang) = (&open[..3], open[3..].trim());
    let mut i = start + 1;
    while i < lines.len() && !lines[i].trim().starts_with(marker) {
        i += 1;
    }
    let cls = if lang.is_empty() { String::new() } else { format!(" class=\"language-{}\"", escape(lang)) };
    out.push_str(&format!("<pre><code{cls}>{}</code></pre>\n", escape(&lines[start + 1..i].join("\n"))));
    (i + 1).min(lines.len())
}

/// Consecutive "> " lines; their content is Markdown again (nested quotes, lists, code).
fn quote(lines: &[&str], start: usize, out: &mut String, depth: usize) -> usize {
    let (mut i, mut inner) = (start, Vec::new());
    while i < lines.len() && lines[i].trim().starts_with('>') {
        let rest = &lines[i].trim()[1..];
        inner.push(rest.strip_prefix(' ').unwrap_or(rest));
        i += 1;
    }
    out.push_str(&format!("<blockquote>\n{}</blockquote>\n", blocks(&inner, depth + 1)));
    i
}

/// Items of one kind (bullets or numbers). Lines indented under an item belong to it (nested lists, more text);
/// a blank line ends the list unless the list goes on after it.
fn list(lines: &[&str], start: usize, out: &mut String, depth: usize) -> usize {
    let first = list_item(lines[start]).unwrap_or((0, "-", 1, ""));
    let ordered = first.1.as_bytes()[0].is_ascii_digit();
    let same_kind = |line: &str| list_item(line).is_some_and(|m| m.1.as_bytes()[0].is_ascii_digit() == ordered);
    let indent = |line: &str| line.len() - line.trim_start_matches(' ').len();
    let (mut items, mut width, mut i): (Vec<Vec<String>>, usize, usize) = (Vec::new(), 0, start);
    while i < lines.len() {
        let line = lines[i];
        match (list_item(line), items.last_mut()) {
            (Some(m), last) if same_kind(line) && (last.is_none() || m.0 < width) => {
                items.push(vec![String::from(m.3)]);
                width = m.0 + m.1.len() + m.2;
            }
            (_, Some(last))
                if line.trim().is_empty()
                    && i + 1 < lines.len()
                    && (same_kind(lines[i + 1]) || indent(lines[i + 1]) >= 2) =>
            {
                last.push(String::new());
            }
            (_, Some(last)) if indent(line) >= 2 => last.push(String::from(&line[width.min(indent(line))..])),
            _ => break,
        }
        i += 1;
    }
    let tag = if ordered { "ol" } else { "ul" };
    let number: usize = first.1[..first.1.len() - 1].parse().unwrap_or(1);
    let start_attr = if ordered && number != 1 { format!(" start=\"{number}\"") } else { String::new() };
    out.push_str(&format!("<{tag}{start_attr}>\n"));
    items.iter().for_each(|item| out.push_str(&item_html(item, depth)));
    out.push_str(&format!("</{tag}>\n"));
    i
}

/// One <li>: its first line inline (with a checkbox for "[ ]" / "[x]"), the lines under it as blocks.
fn item_html(lines: &[String], depth: usize) -> String {
    let (mut head, mut open) = (lines[0].as_str(), String::from("<li>"));
    // `^\[([ xX])\] +(.*)$`
    let b = head.as_bytes();
    if b.len() > 3 && b[0] == b'[' && matches!(b[1], b' ' | b'x' | b'X') && b[2] == b']' && b[3] == b' ' {
        let checked = if b[1] == b' ' { "" } else { " checked" };
        open = format!("<li class=\"task\"><input type=\"checkbox\" disabled{checked}> ");
        head = head[3..].trim_start_matches(' ');
    }
    let rest: Vec<&str> = lines[1..].iter().map(String::as_str).collect();
    let inner =
        if rest.iter().all(|l| l.is_empty()) { String::new() } else { format!("\n{}", blocks(&rest, depth + 1)) };
    format!("{open}{}{inner}</li>\n", inline(head))
}

/// A header row, a |---|:--:| rule (column alignment), then rows while lines have a "|".
fn table(lines: &[&str], start: usize, out: &mut String) -> usize {
    let align: Vec<&str> = cells(lines[start + 1])
        .iter()
        .map(|c| match (c.starts_with(':'), c.ends_with(':')) {
            (true, true) => " style=\"text-align:center\"",
            (true, false) => " style=\"text-align:left\"",
            (false, true) => " style=\"text-align:right\"",
            _ => "",
        })
        .collect();
    let row = |line: &str, tag: &str| {
        let cs = cells(line);
        let html: String = (0..align.len())
            .map(|n| format!("<{tag}{}>{}</{tag}>", align[n], inline(cs.get(n).copied().unwrap_or(""))))
            .collect();
        format!("<tr>{html}</tr>\n")
    };
    out.push_str(&format!("<table>\n<thead>\n{}</thead>\n<tbody>\n", row(lines[start], "th")));
    let mut i = start + 2;
    while i < lines.len() && lines[i].contains('|') {
        out.push_str(&row(lines[i], "td"));
        i += 1;
    }
    out.push_str("</tbody>\n</table>\n");
    i
}

fn cells(line: &str) -> Vec<&str> {
    let t = line.trim();
    let t = t.strip_prefix('|').unwrap_or(t);
    t.strip_suffix('|').unwrap_or(t).split('|').map(str::trim).collect()
}

// Inline

/// Code, images and links are parked as placeholders, so later rules (bare URLs, emphasis) don't touch them.
/// The characters placeholders are made of are replaced in the text, so it cannot name one.
pub fn inline(text: &str) -> String {
    let text = text.replace(['\u{1}', '\u{2}'], "\u{FFFD}");
    let mut parked: Vec<String> = Vec::new();
    let mut park = |html: String| {
        parked.push(html);
        format!("\u{2}{}\u{2}", parked.len() - 1)
    };
    let title = |t: &str| if t.is_empty() { String::new() } else { format!(" title=\"{t}\"") };
    let mut s = replace(&escape(&text), '`', |s, i, _| code_span(s, i), |code| park(format!("<code>{code}</code>")));
    s = replace(
        &s,
        '!',
        |s, i, ahead| link_at(s, i, true, ahead),
        |m| {
            let (alt, url, t) = split3(&m);
            park(format!("<img src=\"{}\" alt=\"{alt}\"{}>", safe(url), title(t)))
        },
    );
    s = replace(
        &s,
        '[',
        |s, i, ahead| link_at(s, i, false, ahead),
        |m| {
            let (label, url, t) = split3(&m);
            park(format!("<a href=\"{}\"{}>{}</a>", safe(url), title(t), emphasis(label)))
        },
    );
    s = replace(&s, '&', auto_link, |url| park(format!("<a href=\"{url}\">{url}</a>")));
    s = replace(&s, 'h', |s, i, _| bare_url(s, i), |url| park(format!("<a href=\"{url}\">{url}</a>")));
    let s = hard_breaks(&emphasis(&s));
    unpark(&s, &parked)
}

/// \u{2}N\u{2} back to what was parked as N (which may hold placeholders of what was parked before it).
fn unpark(s: &str, parked: &[String]) -> String {
    let (mut out, mut rest) = (String::new(), s);
    while let Some(a) = rest.find('\u{2}') {
        out.push_str(&rest[..a]);
        let after = &rest[a + 1..];
        match after.find('\u{2}').and_then(|b| Some((b, after[..b].parse::<usize>().ok()?))) {
            Some((b, n)) if n < parked.len() => {
                out.push_str(&unpark(&parked[n], &parked[..n]));
                rest = &after[b + 1..];
            }
            _ => {
                out.push('\u{2}');
                rest = after;
            }
        }
    }
    out + rest
}

/// Where a search from some place ended, which is also where one from any place between the two ends. So a long line of
/// openings without an end is read once, not again to its end from each of them.
struct Ahead(Cell<(usize, usize)>);

impl Ahead {
    /// Nothing searched yet.
    fn new<const N: usize>() -> [Ahead; N] {
        [(); N].map(|_| Ahead(Cell::new((1, 0))))
    }

    fn end(&self, from: usize, search: impl FnOnce() -> usize) -> usize {
        let (start, end) = self.0.get();
        if start <= from && from <= end {
            return end;
        }
        let end = search();
        self.0.set((from, end));
        end
    }
}

/// Every match of `find` (tried at each `first`, leftmost first; it gives the match's end and text) replaced by what
/// `with` makes of it.
fn replace(
    s: &str,
    first: char,
    find: impl Fn(&str, usize, &[Ahead; 3]) -> Option<(usize, String)>,
    mut with: impl FnMut(String) -> String,
) -> String {
    let (mut out, mut i, ahead) = (String::new(), 0, Ahead::new());
    while let Some(n) = s[i..].find(first) {
        out.push_str(&s[i..i + n]);
        i += n;
        if let Some((end, m)) = find(s, i, &ahead) {
            out.push_str(&with(m));
            i = end;
        } else {
            out.push(first);
            i += first.len_utf8();
        }
    }
    out + &s[i..]
}

fn split3(m: &str) -> (&str, &str, &str) {
    let mut parts = m.splitn(3, '\u{1}');
    (parts.next().unwrap_or(""), parts.next().unwrap_or(""), parts.next().unwrap_or(""))
}

/// `` `([^`\n]+)` ``
fn code_span(s: &str, i: usize) -> Option<(usize, String)> {
    let rest = s[i..].strip_prefix('`')?;
    let end = rest.find(['`', '\n'])?;
    (end > 0 && rest.as_bytes()[end] == b'`').then(|| (i + end + 2, String::from(&rest[..end])))
}

/// `!\[([^\]]*)\]\(([^)\s]+)(?: +&quot;(.*?)&quot;)?\)` for an image, `\[([^\]]+)\]...` for a link: the label,
/// URL and title, joined by \u{1}.
fn link_at(s: &str, i: usize, image: bool, ahead: &[Ahead; 3]) -> Option<(usize, String)> {
    let open = if image { "![" } else { "[" };
    let from = i + s[i..].strip_prefix(open).map(|_| open.len())?;
    let close = ahead[0].end(from, || s[from..].find(']').map_or(s.len(), |n| from + n));
    let (label, to) = (&s[from..close], close + 2);
    if !s[close..].starts_with("](") || (!image && label.is_empty()) {
        return None;
    }
    let end = |c: char| c == ')' || c.is_whitespace();
    let base = ahead[1].end(to, || s[to..].find(end).map_or(s.len(), |n| to + n));
    let (url, tail) = (&s[to..base], &s[base..]);
    if url.is_empty() {
        return None;
    }
    let found = |end: usize, title: &str| Some((end, format!("{label}\u{1}{url}\u{1}{title}")));
    if tail.starts_with(')') {
        return found(base + 1, "");
    }
    let quoted = tail.trim_start_matches(' ').strip_prefix("&quot;").filter(|_| tail.starts_with(' '))?;
    let (from, last) = (s.len() - quoted.len(), "&quot;)");
    let to = ahead[2].end(from, || {
        let line = quoted.find('\n').unwrap_or(quoted.len());
        from + quoted[..line].find(last).unwrap_or(line)
    });
    s[to..].starts_with(last).then(|| found(to + last.len(), &s[from..to])).flatten()
}

/// `&lt;((?:https?://|mailto:)[^\s<>]+?)&gt;`
fn auto_link(s: &str, i: usize, ahead: &[Ahead; 3]) -> Option<(usize, String)> {
    let rest = s[i..].strip_prefix("&lt;")?;
    let scheme = ["https://", "http://", "mailto:"].into_iter().find(|p| rest.starts_with(p))?;
    let from = i + 4 + scheme.len();
    let outside = |c: char| c.is_whitespace() || c == '<' || c == '>';
    let from = from + s[from..].chars().next().filter(|c| !outside(*c))?.len_utf8();
    let end = ahead[0].end(from, || {
        let to = s[from..].find(outside).map_or(s.len(), |n| from + n);
        s[from..to].find("&gt;").map_or(to, |n| from + n)
    });
    s[end..].starts_with("&gt;").then(|| (end + 4, String::from(&s[i + 4..end])))
}

/// `(?<![\w/"=])(https?://(?:(?!&quot;|&gt;)[^\s<])*[^\s<.,:;!?)\]'])`, but never ending on the & of an entity
/// (WriterKit takes it: `"https://x.org"` there links "https://x.org&" and shows "quot;") or a placeholder.
fn bare_url(s: &str, i: usize) -> Option<(usize, String)> {
    let rest = &s[i..];
    let scheme = ["https://", "http://"].into_iter().find(|p| rest.starts_with(p))?;
    if s[..i].chars().next_back().is_some_and(|c| c.is_alphanumeric() || "_/\"=".contains(c)) {
        return None;
    }
    let mut end = scheme.len();
    let mut k = end;
    while let Some(c) = rest[k..].chars().next() {
        if c.is_whitespace()
            || c == '<'
            || c == '\u{2}'
            || rest[k..].starts_with("&quot;")
            || rest[k..].starts_with("&gt;")
        {
            break;
        }
        k += c.len_utf8();
        if !".,:;!?)]'".contains(c) {
            end = k;
        }
    }
    (end > scheme.len()).then(|| (i + end, String::from(&rest[..end])))
}

/// `(?: {2,}|\\)\n` as a <br>.
fn hard_breaks(s: &str) -> String {
    let lines: Vec<&str> = s.split('\n').collect();
    let mut out = String::new();
    for (n, line) in lines.iter().enumerate() {
        let trimmed = line.trim_end_matches(' ');
        if n + 1 == lines.len() {
            out.push_str(line);
        } else if line.len() - trimmed.len() >= 2 {
            out.push_str(trimmed);
            out.push_str("<br>\n");
        } else if let Some(text) = line.strip_suffix('\\') {
            out.push_str(text);
            out.push_str("<br>\n");
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

/// Markers open only after a non-letter and close only before one, so snake_case and 2*3*4 stay as they are.
fn emphasis(s: &str) -> String {
    let rules =
        [("**", true, "strong"), ("__", true, "strong"), ("*", true, "em"), ("_", true, "em"), ("~~", false, "del")];
    rules.iter().fold(String::from(s), |s, &(delim, guard, tag)| {
        let first = delim.chars().next().unwrap_or(' ');
        let find = |s: &str, i: usize, ahead: &[Ahead; 3]| emphasis_at(s, i, delim, guard, &ahead[0]);
        replace(&s, first, find, |inner| format!("<{tag}>{inner}</{tag}>"))
    })
}

/// `(?<![\p{L}\p{N}m])DELIM(?![\s m])(.*?[^\s m])DELIM(?![\p{L}\p{N}m])` on one line, m the marker; a single
/// marker never appears inside, and ~~ has no rules about letters and markers.
fn emphasis_at(s: &str, i: usize, delim: &str, guard: bool, ahead: &Ahead) -> Option<(usize, String)> {
    let mark = delim.chars().next()?;
    let blocked = |c: Option<char>| c.is_some_and(|c| guard && (c.is_alphanumeric() || c == mark));
    if !s[i..].starts_with(delim) || blocked(s[..i].chars().next_back()) {
        return None;
    }
    let from = i + delim.len();
    let first = s[from..].chars().next()?;
    if first.is_whitespace() || (guard && first == mark) {
        return None;
    }
    // The next place that ends one, or behind which none can end.
    let closes = |j: usize, last: char| {
        s[j..].starts_with(delim)
            && !last.is_whitespace()
            && !(guard && last == mark)
            && !blocked(s[j + delim.len()..].chars().next())
    };
    let stops = |last: char| last == '\n' || (delim.len() == 1 && last == mark);
    let end = ahead.end(from + first.len_utf8(), || {
        let mut ends = s[from..].char_indices().map(|(n, c)| (from + n + c.len_utf8(), c));
        ends.find(|&(j, last)| stops(last) || closes(j, last)).map_or(s.len(), |(j, _)| j)
    });
    let last = s[..end].chars().next_back()?;
    (!stops(last) && closes(end, last)).then(|| (end + delim.len(), String::from(&s[from..end])))
}

/// No script links: javascript: and vbscript: URLs go nowhere.
fn safe(url: &str) -> &str {
    let u = url.to_ascii_lowercase();
    if u.starts_with("javascript:") || u.starts_with("vbscript:") {
        "#"
    } else {
        url
    }
}

// Editor colours

/// The Markdown syntax the editor colours in the brand's colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Mark {
    Heading,
    Quote,
    ListMarker,
    Emphasis,
    Link,
    Code,
}

/// The stretch of the text to colour again. `old` and `new` are its length and marks, last time and now; nothing was
/// typed or deleted in its first `untouched.0` and last `untouched.1` characters. That is what lies between them, and
/// every mark that came, went or reaches elsewhere now. All other text kept its colours.
pub fn changed(old: (usize, &[Marked]), new: (usize, &[Marked]), untouched: (usize, usize)) -> (usize, usize) {
    let shorter = old.0.min(new.0);
    let from = untouched.0.min(shorter);
    let kept = untouched.1.min(shorter - from);
    let (end, to) = (old.0 - kept, new.0 - kept);
    let moved = |x: usize| x.max(end) - end + to;
    let shift = |&(f, t, m): &Marked| (if f < from { f } else { moved(f) }, if t <= from { t } else { moved(t) }, m);
    let mut were: Vec<Marked> = old.1.iter().map(shift).collect();
    let mut are = Vec::from(new.1);
    were.sort_unstable();
    are.sort_unstable();
    let only = |m: &&Marked, others: &[Marked]| others.binary_search(m).is_err();
    let differ = were.iter().filter(|m| only(m, &are)).chain(are.iter().filter(|m| only(m, &were)));
    differ.fold((from, to), |(from, to), m| (from.min(m.0), to.max(m.1)))
}

/// From where to where, and as what.
pub type Marked = (usize, usize, Mark);

/// Where the editor colours `text` (UTF-16 offsets, as RichEdit counts them; a line ends in \r or \n); later
/// marks are drawn over earlier ones. The patterns of Markdown.swift's markPatterns, in their order.
pub fn marks(text: &[u16]) -> Vec<Marked> {
    let at = |i: usize| text.get(i).copied().unwrap_or(0);
    let is = |i: usize, c: u8| at(i) == c as u16;
    let line_end = |i: usize| (i..text.len()).find(|&k| eol(text[k])).unwrap_or(text.len());
    let starts: Vec<usize> =
        core::iter::once(0).chain((0..text.len()).filter(|&k| eol(text[k])).map(|k| k + 1)).collect();
    let mut out = Vec::new();
    for &s in &starts {
        let hashes = (s..text.len()).take_while(|&k| is(k, b'#')).count();
        if (1..=6).contains(&hashes) && is(s + hashes, b' ') {
            out.push((s, line_end(s), Mark::Heading));
        }
    }
    for &s in &starts {
        if is(s, b'>') {
            out.push((s, line_end(s), Mark::Quote));
        }
    }
    for &s in &starts {
        let k = (s..text.len()).find(|&k| !is(k, b' ') && !is(k, b'\t')).unwrap_or(text.len());
        let digits = (k..text.len()).take_while(|&d| (0x30..=0x39).contains(&at(d))).count();
        let end = if is(k, b'-') || is(k, b'*') || is(k, b'+') {
            k + 1
        } else if digits > 0 && is(k + digits, b'.') {
            k + digits + 1
        } else {
            continue;
        };
        if is(end, b' ') {
            out.push((s, end, Mark::ListMarker));
        }
    }
    scan(text, &mut out, Mark::Emphasis, |i| emphasis_mark(text, i));
    // Each pattern looks for its first character before scanning on: a long line without one (a data: picture)
    // is not scanned again from every character.
    let ahead: [Ahead; 2] = Ahead::new();
    let find = |which: usize, c: u8, from: usize| {
        ahead[which].end(from, || (from..text.len()).find(|&j| is(j, c) || eol(at(j))).unwrap_or(text.len()))
    };
    scan(text, &mut out, Mark::Link, |i| {
        let k = if is(i, b'!') { i + 1 } else { i };
        if !is(k, b'[') {
            return None;
        }
        let close = find(0, b']', k + 1);
        if !is(close, b']') || !is(close + 1, b'(') {
            return None;
        }
        let paren = find(1, b')', close + 2);
        is(paren, b')').then_some(paren + 1)
    });
    scan(text, &mut out, Mark::Code, |i| {
        if !is(i, b'`') {
            return None;
        }
        let fence = |k: usize| is(k, b'`') && is(k + 1, b'`') && is(k + 2, b'`');
        if (i == 0 || eol(at(i - 1))) && fence(i) {
            let mut line = line_end(i);
            while line < text.len() {
                if fence(line + 1) {
                    return Some(line_end(line + 1));
                }
                line = line_end(line + 1);
            }
        }
        let end = (i + 1..text.len()).find(|&j| is(j, b'`') || eol(at(j)))?;
        (end > i + 1 && is(end, b'`')).then_some(end + 1)
    });
    out
}

fn eol(c: u16) -> bool {
    c == 10 || c == 13
}

/// Non-overlapping matches of `find` (the end of a match at `i`), leftmost first.
fn scan(text: &[u16], out: &mut Vec<Marked>, mark: Mark, find: impl Fn(usize) -> Option<usize>) {
    let mut i = 0;
    while i < text.len() {
        match find(i) {
            Some(end) => {
                out.push((i, end, mark));
                i = end.max(i + 1);
            }
            None => i += 1,
        }
    }
}

/// `(\*\*|__|~~)\S.*?\1|(?<![*\w])[*_][^*_\s][^*_\n]*[*_]`
fn emphasis_mark(text: &[u16], i: usize) -> Option<usize> {
    let at = |k: usize| text.get(k).copied().unwrap_or(0);
    let space = |c: u16| c == 0 || char::from_u32(c as u32).is_some_and(char::is_whitespace);
    let word = |c: u16| c == 0x5F || char::from_u32(c as u32).is_some_and(char::is_alphanumeric);
    let marker = |c: u16| c == 0x2A || c == 0x5F;
    let c = at(i);
    if (marker(c) || c == 0x7E) && at(i + 1) == c && !space(at(i + 2)) {
        let mut k = i + 3;
        while k < text.len() && !eol(at(k)) {
            if at(k) == c && at(k + 1) == c {
                return Some(k + 2);
            }
            k += 1;
        }
    }
    if !marker(c) || (i > 0 && (at(i - 1) == 0x2A || word(at(i - 1)))) || marker(at(i + 1)) || space(at(i + 1)) {
        return None;
    }
    let k = (i + 2..text.len()).find(|&k| marker(at(k)) || eol(at(k)))?;
    marker(at(k)).then_some(k + 1)
}
