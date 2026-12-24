//! A file's bytes as text and back, keeping what the file had: its byte order mark, its encoding and its line ends.
//! The macOS app reads UTF-8 (anything else lossily) and writes UTF-8; Windows files also come as UTF-16 or in the
//! ANSI code page, which `not_utf8` reads with the app's decoder when `decode` says NotUtf8.

use alloc::{string::String, vec::Vec};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Encoding {
    Utf8,
    Utf8Bom,
    Utf16Le,
    Utf16Be,
}

/// How a file is written back: as it was read (new files: UTF-8 without a BOM, LF).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Format {
    pub encoding: Encoding,
    pub crlf: bool,
}

impl Default for Format {
    fn default() -> Format {
        Format { encoding: Encoding::Utf8, crlf: false }
    }
}

#[derive(Debug, PartialEq)]
pub enum Problem {
    /// Not UTF-8 and without a UTF-16 mark: text in the ANSI code page, or not text.
    NotUtf8,
    /// NUL characters or broken UTF-16: not a text file, and an editor would lose part of it.
    NotText,
}

/// The text, its lines ending in "\n", and how to write it back.
pub fn decode(bytes: &[u8]) -> Result<(String, Format), Problem> {
    let utf16 = |b: &[u8], unit: fn([u8; 2]) -> u16| {
        let units = b.chunks(2).map(|c| unit([c[0], *c.get(1).unwrap_or(&0)]));
        let text = char::decode_utf16(units).collect::<Result<String, _>>().map_err(|_| Problem::NotText)?;
        if b.len() % 2 == 1 {
            Err(Problem::NotText)
        } else {
            Ok(text)
        }
    };
    let (text, encoding) = if let Some(rest) = bytes.strip_prefix(b"\xEF\xBB\xBF") {
        (String::from(core::str::from_utf8(rest).map_err(|_| Problem::NotUtf8)?), Encoding::Utf8Bom)
    } else if let Some(rest) = bytes.strip_prefix(b"\xFF\xFE") {
        (utf16(rest, u16::from_le_bytes)?, Encoding::Utf16Le)
    } else if let Some(rest) = bytes.strip_prefix(b"\xFE\xFF") {
        (utf16(rest, u16::from_be_bytes)?, Encoding::Utf16Be)
    } else if bytes.contains(&0) {
        return Err(Problem::NotText);
    } else {
        (String::from(core::str::from_utf8(bytes).map_err(|_| Problem::NotUtf8)?), Encoding::Utf8)
    };
    if text.contains('\0') {
        return Err(Problem::NotText);
    }
    let (text, crlf) = lines(&text);
    Ok((text, Format { encoding, crlf }))
}

/// A file `decode` found not UTF-8, with `ansi` reading bytes in the ANSI code page. Read as UTF-8 when a BOM says
/// so or most of it is (no fewer valid characters past ASCII than invalid bytes: a code page rarely gives a valid
/// one), its bytes that are not UTF-8 in the code page; any other file in the code page as a whole. Saved as UTF-8.
pub fn not_utf8(bytes: &[u8], ansi: impl Fn(&[u8]) -> String) -> (String, Format) {
    let (body, encoding) = match bytes.strip_prefix(b"\xEF\xBB\xBF") {
        Some(rest) => (rest, Encoding::Utf8Bom),
        None => (bytes, Encoding::Utf8),
    };
    let (mut valid, mut invalid) = (0, 0);
    for chunk in body.utf8_chunks() {
        valid += chunk.valid().chars().filter(|c| !c.is_ascii()).count();
        invalid += !chunk.invalid().is_empty() as usize;
    }
    let text = if encoding == Encoding::Utf8Bom || valid >= invalid {
        body.utf8_chunks().map(|chunk| String::from(chunk.valid()) + &ansi(chunk.invalid())).collect()
    } else {
        ansi(body)
    };
    let (text, crlf) = lines(&text);
    (text, Format { encoding, crlf })
}

/// The text with "\n" line ends, and whether its first line ended in "\r\n".
pub fn lines(text: &str) -> (String, bool) {
    let crlf = text.find('\n').is_some_and(|i| text[..i].ends_with('\r'));
    (text.replace("\r\n", "\n").replace('\r', "\n"), crlf)
}

/// The bytes to write for `text` (any line ends) in `format`.
pub fn encode(text: &str, format: Format) -> Vec<u8> {
    let (text, _) = lines(text);
    let text = if format.crlf { text.replace('\n', "\r\n") } else { text };
    let units = |be: bool| text.encode_utf16().flat_map(move |u| if be { u.to_be_bytes() } else { u.to_le_bytes() });
    match format.encoding {
        Encoding::Utf8 => text.into_bytes(),
        Encoding::Utf8Bom => [b"\xEF\xBB\xBF", text.as_bytes()].concat(),
        Encoding::Utf16Le => [0xFF, 0xFE].into_iter().chain(units(false)).collect(),
        Encoding::Utf16Be => [0xFE, 0xFF].into_iter().chain(units(true)).collect(),
    }
}

/// A 64-bit FNV-1a hash of UTF-16 text: the editor's text against the saved text, a file's path between windows.
pub fn fingerprint(units: &[u16]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in units.iter().flat_map(|u| u.to_le_bytes()) {
        hash = (hash ^ byte as u64).wrapping_mul(0x100_0000_01b3);
    }
    hash
}
