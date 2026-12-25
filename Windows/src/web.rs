//! A website's brand colours for Settings' "Refresh Colours from Website", ported from WriterKit/WebsiteColours.swift:
//! the logo's colours where the logo can be read, else the CSS's. Fetching and decoding are the app's, so the tests
//! run on the same fixtures as the Swift ones.

use alloc::{format, string::String, vec::Vec};

/// Fetching a URL's text, and a logo's pixels as 0xRRGGBBAA (None when the format can't be read).
pub trait Site {
    fn fetch(&mut self, url: &str) -> Option<String>;
    fn pixels(&mut self, url: &str) -> Option<Vec<u32>>;
}

/// The site's colours: headings, links, text.
pub fn colours(site: &mut dyn Site, url: &str) -> Option<[String; 3]> {
    let home = site.fetch(url)?;
    let mut read = |files: Vec<String>| files.iter().take(2).filter_map(|f| site.fetch(f)).collect::<String>();
    let css = format!("{home}{}", read(links(&home, url, "stylesheet")));
    let scripts = read(links(&home, url, "script"));
    let from_css = css_colours(&css, &home);
    let found = logo(&home, url, &scripts).and_then(|logo| {
        if path_of(&logo).to_ascii_lowercase().ends_with(".svg") {
            site.fetch(&logo).map(|svg| strong(ranked(&svg)))
        } else {
            site.pixels(&logo).map(|p| logo_colours(&p))
        }
    });
    let Some(primary) = found.as_ref().and_then(|f| f.first()).cloned() else { return from_css };
    let secondary = found.and_then(|f| f.get(1).cloned());
    let secondary = secondary.or_else(|| from_css.as_ref().map(|c| c[1].clone())).unwrap_or_else(|| primary.clone());
    let ink = from_css.map(|c| c[2].clone()).unwrap_or_else(|| "#1A1A1A".into());
    Some([primary, secondary, ink])
}

/// A logo's colours, most used first: opaque pixels that are not white, grey or black, near shades (anti-aliasing)
/// merged into the colour they belong to; colours under 2 % of the logo left out.
pub fn logo_colours(pixels: &[u32]) -> Vec<String> {
    let counts = count(pixels.iter().filter(|p| *p & 0xFF > 200).map(|p| p >> 8));
    let mut picked: Vec<([i32; 3], usize)> = Vec::new();
    for (rgb, n) in &counts {
        let c = [(rgb >> 16 & 0xFF) as i32, (rgb >> 8 & 0xFF) as i32, (rgb & 0xFF) as i32];
        if spread(c) < 24 || c.iter().min() >= Some(&230) {
            continue;
        }
        match picked.iter_mut().find(|(p, _)| (0..3).all(|i| (p[i] - c[i]).abs() < 40)) {
            Some(p) => p.1 += n,
            None => picked.push((c, *n)),
        }
    }
    let total: usize = counts.iter().map(|c| c.1).sum();
    picked.retain(|p| p.1 * 50 >= total);
    picked.sort_by_key(|p| core::cmp::Reverse(p.1));
    picked.iter().map(|(c, _)| format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])).collect()
}

/// Values with how often they occur, most frequent first, ties in value order.
fn count<T: Ord + Clone>(values: impl Iterator<Item = T>) -> Vec<(T, usize)> {
    let mut all: Vec<T> = values.collect();
    all.sort_unstable();
    let mut counts: Vec<(T, usize)> = Vec::new();
    for v in all {
        match counts.last_mut() {
            Some((last, n)) if *last == v => *n += 1,
            _ => counts.push((v, 1)),
        }
    }
    counts.sort_by_key(|c| core::cmp::Reverse(c.1));
    counts
}

fn spread(c: [i32; 3]) -> i32 {
    c.iter().max().unwrap_or(&0) - c.iter().min().unwrap_or(&0)
}

/// Attributes of every <img>, <link>, <meta> and <script> tag, keys lowercased, with "tag" for the tag's name.
pub fn tags(html: &str) -> Vec<Vec<(String, String)>> {
    let mut all = Vec::new();
    let mut rest = html;
    while let Some(at) = rest.find('<') {
        rest = &rest[at + 1..];
        let name_len = rest.bytes().take_while(u8::is_ascii_alphabetic).count();
        // "</p>", "<!--" and "1 < 2" name no tag: passing them before a name is made keeps a page of "<" quick.
        if name_len == 0 {
            continue;
        }
        let name = rest[..name_len].to_ascii_lowercase();
        // Only a wanted tag looks for its end, then reading goes on from there: every character is read once.
        if !matches!(name.as_str(), "img" | "link" | "meta" | "script") {
            continue;
        }
        let Some(end) = rest.find('>') else { break };
        let mut attrs = Vec::from([(String::from("tag"), name)]);
        attrs.extend(attributes(&rest[name_len..end]));
        all.push(attrs);
        rest = &rest[end..];
    }
    all
}

/// name="value" and name='value' pairs.
fn attributes(mut s: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let name_char = |c: char| c.is_alphanumeric() || matches!(c, '_' | ':' | '-');
    while let Some(start) = s.find(name_char) {
        s = &s[start..];
        let len = s.find(|c| !name_char(c)).unwrap_or(s.len());
        let (name, after) = (&s[..len], s[len..].trim_start());
        s = after;
        let Some(value) = after.strip_prefix('=').map(str::trim_start) else { continue };
        let Some(quote) = value.chars().next().filter(|q| *q == '"' || *q == '\'') else { continue };
        let Some(close) = value[1..].find(quote) else { break };
        out.push((name.to_ascii_lowercase(), String::from(&value[1..1 + close])));
        s = &value[close + 2..];
    }
    out
}

fn get<'a>(tag: &'a [(String, String)], key: &str) -> Option<&'a str> {
    tag.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

/// The page's stylesheets (Google Fonts' left out) or, for rel "script", its own scripts (not analytics').
pub fn links(html: &str, base: &str, rel: &str) -> Vec<String> {
    let wanted = |t: &Vec<(String, String)>| match get(t, "tag") {
        Some("script") => rel == "script",
        _ => get(t, "rel").unwrap_or("").to_ascii_lowercase().contains(rel),
    };
    tags(html)
        .iter()
        .filter(|t| wanted(t))
        .filter_map(|t| get(t, "href").or_else(|| get(t, "src")).and_then(|u| resolve(base, u)))
        .filter(|u| if rel == "script" { host(u) == host(base) } else { host(u) != "fonts.googleapis.com" })
        .collect()
}

/// An image whose source, alt text, class or id says "logo"; else one the scripts name (pages built by JavaScript);
/// else the touch icon; else the share image.
pub fn logo(html: &str, base: &str, scripts: &str) -> Option<String> {
    let all = tags(html);
    let named = all.iter().find(|t| {
        matches!(get(t, "tag"), Some("img" | "link"))
            && t[1..].iter().any(|(_, v)| v.to_ascii_lowercase().contains("logo"))
    });
    let find = |key: &str, value: &str, wanted: &str| {
        all.iter().find(|t| get(t, key) == Some(value)).and_then(|t| get(t, wanted)).map(String::from)
    };
    let src = named
        .and_then(|t| get(t, "src").or_else(|| get(t, "href")))
        .map(String::from)
        .or_else(|| script_logo(scripts))
        .or_else(|| find("rel", "apple-touch-icon", "href"))
        .or_else(|| find("property", "og:image", "content"));
    resolve(base, &src?)
}

/// The first image path in a script that says "logo", as `[\w/.%:-]*logo[\w.%-]*\.(png|jpe?g|webp|svg)\b` finds it.
fn script_logo(text: &str) -> Option<String> {
    let path = |c: u8| c.is_ascii_alphanumeric() || b"_/.%:-".contains(&c);
    let b = text.as_bytes();
    // Each byte is read once: the path's start is carried from one "logo" to the next, and a "logo" inside the name
    // after one that had no image ending has none either.
    let (mut start, mut seen, mut tried) = (0, 0, 0);
    for (at, _) in text.match_indices("logo") {
        if let Some(i) = b[seen..at].iter().rposition(|c| !path(*c)) {
            start = seen + i + 1;
        }
        seen = at;
        if at + 4 <= tried {
            continue;
        }
        let run = at + 4 + b[at + 4..].iter().take_while(|c| path(**c) && !b"/:".contains(c)).count();
        tried = run;
        for end in (at + 4..=run).rev() {
            let word_after = b.get(end).is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_');
            if !word_after && [".png", ".jpg", ".jpeg", ".webp", ".svg"].iter().any(|e| text[..end].ends_with(e)) {
                return Some(text[start..end].into());
            }
        }
    }
    None
}

/// Primary: the page's theme-color if strong, else its most used strong colour; secondary: the next strong colour;
/// ink: the most used dark colour.
pub fn css_colours(css: &str, home: &str) -> Option<[String; 3]> {
    let ranked = ranked(css);
    let strong = strong(ranked.clone());
    let all = tags(home);
    let theme = all.iter().find(|t| get(t, "name") == Some("theme-color")).and_then(|t| get(t, "content"));
    let is_strong = |t: &String| t.len() == 7 && !self::strong(Vec::from([t.clone()])).is_empty();
    let theme = theme.map(str::to_ascii_uppercase).filter(is_strong);
    let primary = theme.or_else(|| strong.first().cloned())?;
    let secondary = strong.iter().find(|c| **c != primary).cloned().unwrap_or_else(|| primary.clone());
    let ink = ranked.iter().find(|c| rgb(c).iter().max() < Some(&80)).cloned().unwrap_or_else(|| "#1A1A1A".into());
    Some([primary, secondary, ink])
}

/// Every #hex and rgb() colour in `text` as #RRGGBB, most used first.
pub fn ranked(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let b = text.as_bytes();
    for (i, _) in text.match_indices('#') {
        let before_ok = i == 0 || !(b[i - 1] == b'&' || b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_');
        let digits = b[i + 1..].iter().take_while(|c| c.is_ascii_hexdigit()).count();
        let word_end = b.get(i + 1 + digits).is_none_or(|c| !(c.is_ascii_alphanumeric() || *c == b'_'));
        if before_ok && word_end && (digits == 3 || digits == 6) {
            let v = u32::from_str_radix(&text[i + 1..i + 1 + digits], 16).unwrap_or(0);
            if digits == 6 {
                found.push(v);
            } else {
                // #ABC is #AABBCC: each digit doubled.
                found.push((v >> 8) * 0x11_0000 + ((v >> 4) & 0xF) * 0x1100 + (v & 0xF) * 0x11);
            }
        }
    }
    for (i, _) in text.match_indices("rgb") {
        let rest = &text[i + 3..];
        let rest = rest.strip_prefix('a').unwrap_or(rest);
        if let Some(c) = rest.strip_prefix('(').and_then(rgb_args) {
            found.push(c[0] << 16 | c[1] << 8 | c[2]);
        }
    }
    // The Swift lists the hex colours before the rgb() ones; counting makes the order irrelevant.
    count(found.into_iter()).into_iter().map(|(c, _)| format!("#{c:06X}")).collect()
}

/// "  1, 2  3 )": three numbers separated by spaces or commas, then ")".
fn rgb_args(s: &str) -> Option<[u32; 3]> {
    // Up to the first other character, which must be ")": not to the next ")" (read again for every "rgb(").
    let end = s.find(|c: char| !(c.is_ascii_digit() || c == ',' || c.is_whitespace()))?;
    let inner = s[end..].starts_with(')').then(|| &s[..end])?;
    let mut parts = inner.split(|c: char| c == ',' || c.is_whitespace()).filter(|p| !p.is_empty());
    let mut v = [0u32; 3];
    for x in &mut v {
        *x = parts.next()?.parse::<u32>().ok()?.min(255);
    }
    parts.next().is_none().then_some(v)
}

/// Social networks' colours (share and follow icons).
const SOCIAL: [&str; 8] = ["#0A66C2", "#0077B5", "#1877F2", "#3B5998", "#1DA1F2", "#25D366", "#E4405F", "#026466"];

/// Strong colours (not white, grey or black), social networks' left out.
pub fn strong(colours: Vec<String>) -> Vec<String> {
    colours.into_iter().filter(|c| spread(rgb(c)) >= 60 && !SOCIAL.contains(&c.as_str())).collect()
}

fn rgb(hex: &str) -> [i32; 3] {
    let c = crate::brand::rgb(hex).unwrap_or((0, 0, 0));
    [c.0 as i32, c.1 as i32, c.2 as i32]
}

/// An absolute http(s) URL for `link` on the page at `base`; None for other schemes.
pub fn resolve(base: &str, link: &str) -> Option<String> {
    let link = link.trim();
    let scheme_char = |c: char| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.');
    if let Some(i) = link.find(':').filter(|i| *i > 0 && link[..*i].chars().all(scheme_char)) {
        let scheme = link[..i].to_ascii_lowercase();
        return (scheme == "http" || scheme == "https").then(|| String::from(link));
    }
    let (scheme, rest) = base.split_once("://")?;
    let authority = &rest[..rest.find(['/', '?', '#']).unwrap_or(rest.len())];
    if let Some(net) = link.strip_prefix("//") {
        return Some(format!("{scheme}://{net}"));
    }
    if link.starts_with('/') {
        return Some(format!("{scheme}://{authority}{link}"));
    }
    let path = path_of(base);
    let dir = &path[..path.rfind('/').map_or(0, |i| i + 1)];
    let joined = format!("{}{link}", if dir.is_empty() { "/" } else { dir });
    let mut parts: Vec<&str> = Vec::new();
    for p in joined.split('/').skip(1) {
        match p {
            "." => {}
            ".." => {
                parts.pop();
            }
            p => parts.push(p),
        }
    }
    Some(format!("{scheme}://{authority}/{}", parts.join("/")))
}

/// A URL's host, lowercased ("" when it has none).
pub fn host(url: &str) -> String {
    let rest = url.split_once("://").map_or("", |r| r.1);
    let authority = &rest[..rest.find(['/', '?', '#']).unwrap_or(rest.len())];
    let host = authority.rsplit_once('@').map_or(authority, |a| a.1);
    let host = match host.find(']') {
        Some(i) if host.starts_with('[') => &host[..=i],
        _ => host.split(':').next().unwrap_or(""),
    };
    host.to_ascii_lowercase()
}

/// This machine, as `host` gives it: localhost, [::1] or an IPv4 address 127.x.x.x (not a name that starts so).
pub fn loopback(host: &str) -> bool {
    let octets: Vec<Option<u8>> = host.split('.').map(|p| p.parse().ok()).collect();
    host == "localhost" || host == "[::1]" || (octets.len() == 4 && octets[0] == Some(127) && !octets.contains(&None))
}

/// A URL's path, without the query or fragment ("/" when empty).
pub fn path_of(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |r| r.1);
    let Some(start) = rest.find('/') else { return "/" };
    let path = &rest[start..];
    &path[..path.find(['?', '#']).unwrap_or(path.len())]
}
