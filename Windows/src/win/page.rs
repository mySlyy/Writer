//! The page: the preview (RichEdit showing the RTF of the branded page), its pictures and links, the fonts that
//! ship with the app, and the A4 PDF with the brand's header and footer on every page.

use super::app::{app, brand, dpi, markdown, rich_length, rich_text, scale};
use super::file::{self, known, FOLDERID_DOWNLOADS};
use super::{net, sys::*};
use alloc::{format, string::String, vec, vec::Vec};
use writer::brand::{footer_html, header_html, Brand};
use writer::rtf::{self, data_url, Look, Picture};

/// The app's fonts (Fonts beside Writer.exe) and the user's (%APPDATA%\Slyy Writer\Fonts), for this process only.
pub fn load_fonts() {
    let mut exe = [0u16; 1024];
    unsafe { GetModuleFileNameW(null_mut(), exe.as_mut_ptr(), 1024) };
    let exe = narrow(&exe);
    let dir = exe.rsplit_once('\\').map_or("", |d| d.0);
    for folder in [format!("{dir}\\Fonts"), file::data_file("Fonts")] {
        for name in file::names(&format!("{folder}\\*")) {
            let lower = name.to_ascii_lowercase();
            if lower.ends_with(".ttf") || lower.ends_with(".otf") {
                // FR_PRIVATE
                unsafe { AddFontResourceExW(wide(&format!("{folder}\\{name}")).as_ptr(), 0x10, null_mut()) };
            }
        }
    }
}

/// A picture's bytes: a data: URL, a file beside the document, or (once downloaded, never waited for) one from the
/// web. None for a file larger than `left` bytes, which is not read.
fn picture_bytes(src: &str, left: usize) -> Option<Vec<u8>> {
    let lower = src.to_ascii_lowercase();
    if lower.starts_with("data:") {
        return data_url(src);
    }
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return net::picture(src);
    }
    let path = app().path.borrow().clone();
    let dir = path.rsplit_once('\\').map(|d| d.0)?;
    let file = rtf::picture_path(src, dir)?;
    if file::stamp(&file)?[2] as usize > left {
        return None;
    }
    file::read(&file).ok()
}

/// The preview's text width in twips at the window's DPI.
fn preview_width() -> i32 {
    let px = (rect(app().preview.get(), GetClientRect).right - 2 * scale(36) - scale(4)).max(scale(120));
    px * 1440 / dpi()
}

/// RTF of the page: the brand's header and footer around the Markdown, or the Markdown alone.
fn page_rtf(brand: Option<&Brand>, width: i32, framed: bool) -> String {
    let mut html = String::new();
    if let (Some(b), true) = (brand, framed) {
        html += &header_html(b);
    }
    html += &writer::markdown::html(&markdown());
    if let (Some(b), true) = (brand, framed) {
        html += &footer_html(b);
    }
    let mut left = PICTURES;
    rtf::document(&html, &Look::of(brand, width), &mut |src: &str| {
        let bytes = picture_bytes(src, left)?;
        left = left.checked_sub(bytes.len())?;
        Picture::new(bytes)
    })
}

/// How much larger a pane shows its text, as a fraction. 0, 0: not at all.
pub fn zoom(pane: H) -> (u32, u32) {
    let (mut n, mut d) = (0, 0);
    send(pane, EM_GETZOOM, &mut n as *mut u32 as usize, &mut d as *mut u32 as isize);
    (n, d)
}

/// Lays the page out again, keeping the scroll position.
pub fn render() {
    show();
    // The scroll bar comes or goes with the new text, and takes its room from the page.
    if preview_width() != app().laid_out.get() {
        show();
    }
    // Narrower pictures can take it away again: then the page stays as narrow as it fits beside the bar.
    if preview_width() < app().laid_out.get() {
        show();
    }
}

fn show() {
    let (preview, width) = (app().preview.get(), preview_width());
    app().laid_out.set(width);
    let rtf = page_rtf(brand().as_ref(), width, true);
    // A new text takes the control back to its own size.
    let (mut scroll, (n, d)) = ([0i32; 2], zoom(preview));
    send(preview, EM_GETSCROLLPOS, 0, scroll.as_mut_ptr() as isize);
    send(preview, WM_SETREDRAW, 0, 0);
    set_rtf(preview, &rtf);
    send(preview, EM_SETZOOM, n as usize, d as isize);
    send(preview, EM_SETSCROLLPOS, 0, scroll.as_ptr() as isize);
    send(preview, WM_SETREDRAW, 1, 0);
    unsafe { InvalidateRect(preview, null(), 1) };
}

/// After a resize: the page again only if its width changed (a 1 MB document takes a second to lay out).
pub fn relayout() {
    if preview_width() != app().laid_out.get() {
        render();
    }
}

/// RTF into a RichEdit. Pictures only go into a control that is not read-only, so it is writable while loading.
fn set_rtf(w: H, rtf: &str) {
    let mut bytes = Vec::from(rtf.as_bytes());
    bytes.push(0);
    send(w, EM_SETREADONLY, 0, 0);
    let how = [0u32, 65001]; // SETTEXTEX: ST_DEFAULT, UTF-8
    send(w, EM_SETTEXTEX, how.as_ptr() as usize, bytes.as_ptr() as isize);
    send(w, EM_SETREADONLY, 1, 0);
}

/// A clicked link opens in the browser or the mail app; nothing else is opened.
pub fn follow(range: Range) {
    let mut buf = alloc::vec![0u16; (range.max - range.min).clamp(0, 4096) as usize + 1];
    let mut tr =
        TextRange { chrg: Range { min: range.min, max: range.min + buf.len() as i32 - 1 }, text: buf.as_mut_ptr() };
    send(app().preview.get(), EM_GETTEXTRANGE, 0, &mut tr as *mut TextRange as isize);
    let text = narrow(&buf);
    // A link field's text starts with its hidden instruction: HYPERLINK "url".
    let url = match text.split_once("HYPERLINK \"") {
        Some((_, rest)) => rest.split('"').next().unwrap_or(""),
        None => text.trim(),
    };
    let lower = url.to_ascii_lowercase();
    if ["http://", "https://", "mailto:"].iter().any(|p| lower.starts_with(p)) {
        open(url);
    }
}

// PDF: A4, as WriterKit's PDFExport: 56 pt side margins, 84 pt bands for header and footer.

/// At most 32 MB of pictures on a page, which its RTF holds twice over (as hex): the rest show their alt text.
const PICTURES: usize = 32 << 20;
const SIDE: i32 = 56;
const BAND: i32 = 84;
const A4: (i32, i32) = (595, 842);

struct Sheet {
    dc: H,
    dpi: (i32, i32),
    offset: (i32, i32),
}

impl Sheet {
    /// A point (1/72 inch) from the page's top left as device units.
    fn at(&self, x: f32, y: f32) -> (i32, i32) {
        ((x * self.dpi.0 as f32 / 72.0) as i32 - self.offset.0, (y * self.dpi.1 as f32 / 72.0) as i32 - self.offset.1)
    }

    fn fill(&self, x: f32, y: f32, w: f32, h: f32, colour: u32) {
        let (l, t) = self.at(x, y);
        let (r, b) = self.at(x + w, y + h);
        let brush = unsafe { CreateSolidBrush(colour) };
        unsafe {
            FillRect(self.dc, &Rect { left: l, top: t, right: r.max(l + 1), bottom: b.max(t + 1) }, brush);
            DeleteObject(brush);
        }
    }

    /// One line of text whose box ends `bottom` points from the top; `align` 0 left, 1 centre, 2 right.
    fn line(&self, text: &str, bottom: f32, size: f32, bold: bool, colour: u32, align: u32) {
        let height = -(size * self.dpi.1 as f32 / 72.0) as i32;
        let face = wide("Segoe UI");
        let weight = if bold { 700 } else { 400 };
        let font = unsafe { CreateFontW(height, 0, 0, 0, weight, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr()) };
        let (l, b) = self.at(SIDE as f32, bottom);
        let (r, t) = self.at((A4.0 - SIDE) as f32, bottom - 3.0 * size);
        let mut rc = Rect { left: l, top: t, right: r, bottom: b };
        let flags = 0x20 | 0x8 | 0x800 | align; // DT_SINGLELINE | DT_BOTTOM | DT_NOPREFIX
        let w: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            let old = SelectObject(self.dc, font);
            SetBkMode(self.dc, 1);
            SetTextColor(self.dc, colour);
            DrawTextW(self.dc, w.as_ptr(), w.len() as i32, &mut rc, flags);
            SelectObject(self.dc, old);
            DeleteObject(font);
        }
    }
}

fn colour_of(hex: &str) -> u32 {
    colorref(writer::brand::safe_colour(hex, (0, 0, 0)))
}

/// The PDF goes to Downloads, named once it is whole (as the document, replacing this document's earlier export,
/// never another file: then "<title> 2.pdf"), and opens at once.
pub fn export() {
    let a = app();
    let (title, folder) = (file::title(), known(&FOLDERID_DOWNLOADS, ""));
    let fail = |why: &str| file::problem(&format!("The PDF could not be made.\n\n{why}"));
    let temp_path = format!("{folder}\\{title}.{}.tmp", unsafe { GetCurrentProcessId() });
    let temp = wide(&temp_path);
    // DEVMODEW: dmSize, dmFields (DM_ORIENTATION | DM_PAPERSIZE), portrait, A4.
    let mut mode = [0u8; 220];
    mode[68..70].copy_from_slice(&220u16.to_le_bytes());
    mode[72..76].copy_from_slice(&3u32.to_le_bytes());
    mode[76..78].copy_from_slice(&1u16.to_le_bytes());
    mode[78..80].copy_from_slice(&9u16.to_le_bytes());
    let printer = wide("Microsoft Print to PDF");
    let dc = unsafe { CreateDCW(wide("WINSPOOL").as_ptr(), printer.as_ptr(), null(), mode.as_ptr()) };
    if dc.is_null() {
        return fail("Writer makes PDFs with the printer \"Microsoft Print to PDF\", which is not installed.");
    }
    let caps = |i: i32| unsafe { GetDeviceCaps(dc, i) };
    let sheet = Sheet { dc, dpi: (caps(88), caps(90)), offset: (caps(112), caps(113)) };
    let brand = brand();
    let width = (A4.0 - 2 * SIDE) * 20;
    // The body is laid out by a RichEdit no one sees, from the same RTF as the preview without header and footer.
    let body = new_window(0, "RICHEDIT50W", "", ES_MULTILINE, (0, 0, 800, 600), a.window.get(), null_mut());
    send(body, EM_EXLIMITTEXT, 0, 0x7FFF_FFFE);
    send(body, EM_SETEDITSTYLE, 0x20000, 0x20000);
    set_rtf(body, &page_rtf(brand.as_ref(), width, false));
    // Lines broken as the printer breaks them, so the control's line numbers are the pages' lines.
    send(body, EM_SETTARGETDEVICE, dc as usize, width as isize);
    let name = wide(&title);
    let size = core::mem::size_of::<DocInfo>() as i32;
    let doc = DocInfo { size, name: name.as_ptr(), output: temp.as_ptr(), datatype: null(), kind: 0 };
    let twips = |pt: i32, offset: i32, dpi: i32| pt * 20 - offset * 1440 / dpi;
    // A footer of more lines than the band holds pushes the body's foot up, as far above the footer's rule
    // (decorate) as with four lines, up to half the page.
    let footer = brand.clone().unwrap_or_else(Brand::template).footer_parts(1, 1);
    let foot = BAND.max(44 + 10 * footer.iter().map(Vec::len).max().unwrap_or(0) as i32).min(A4.1 / 2);
    let mut fr = FormatRange {
        dc,
        target: dc,
        rc: Rect {
            left: twips(SIDE, sheet.offset.0, sheet.dpi.0),
            top: twips(BAND, sheet.offset.1, sheet.dpi.1),
            right: twips(A4.0 - SIDE, sheet.offset.0, sheet.dpi.0),
            bottom: twips(A4.1 - foot, sheet.offset.1, sheet.dpi.1),
        },
        page: Rect { left: 0, top: 0, right: A4.0 * 20, bottom: A4.1 * 20 },
        chrg: Range { min: 0, max: -1 },
    };
    let rc = fr.rc;
    let length = rich_length(body) as i32;
    let story = rich_text(body, 4, length as usize);
    let mut starts = Vec::from([0]);
    // The first page with a row taller than a page (rows are never split): what does not fit is cut off.
    let mut cut = None;
    loop {
        let start = *starts.last().unwrap_or(&0);
        let top = repeat_header(body, &story, &mut fr, rc, start, false);
        let fit = lay_out(body, &mut fr, Rect { top, ..rc }, Range { min: start, max: -1 }, false);
        if cut.is_none() && (fr.rc.bottom > rc.bottom || (fit <= start && fit < length)) {
            cut = Some(starts.len());
        }
        if fit <= start || fit >= length {
            break;
        }
        starts.push(page_end(body, &story, start, fit));
    }
    let logo = brand.as_ref().filter(|b| !b.logo_url.is_empty()).and_then(|b| picture_bytes(&b.logo_url, PICTURES));
    let mut ok = unsafe { StartDocW(dc, &doc) } > 0;
    for (n, &start) in starts.iter().enumerate() {
        ok = ok && unsafe { StartPage(dc) } > 0;
        if !ok {
            break;
        }
        let top = repeat_header(body, &story, &mut fr, rc, start, true);
        let end = starts.get(n + 1).copied().unwrap_or(-1);
        lay_out(body, &mut fr, Rect { top, ..rc }, Range { min: start, max: end }, true);
        decorate(&sheet, brand.as_ref(), logo.as_deref(), n + 1, starts.len());
        ok = unsafe { EndPage(dc) } > 0;
    }
    send(body, EM_FORMATRANGE, 0, 0);
    unsafe {
        DestroyWindow(body);
        if ok {
            EndDoc(dc)
        } else {
            AbortDoc(dc)
        };
        DeleteDC(dc);
    }
    // Complete when EndDoc returns. The author the driver gives it, the Windows account's full name, goes; the mark
    // that says whose export it is comes last.
    let mark = file::export_mark();
    ok = ok
        && file::read(&temp_path).is_ok_and(|mut pdf| {
            rtf::blank_pdf_author(&mut pdf);
            pdf.extend_from_slice(mark.as_bytes());
            file::write_atomic(&temp_path, &pdf).is_ok()
        });
    if !ok {
        unsafe { DeleteFileW(temp.as_ptr()) };
        return fail("Windows could not print to \"Microsoft Print to PDF\".");
    }
    let out = match file::place(&temp_path, &format!("{folder}\\{title}"), ".pdf", mark.as_bytes()) {
        Ok(out) => out,
        Err((out, error)) => {
            unsafe { DeleteFileW(temp.as_ptr()) };
            let why = "If it is open in another program, close it, then export again.";
            return fail(&format!("{out} could not be written. {why}\n\n{}", error_text(error)));
        }
    };
    if let Some(page) = cut {
        let why = "A table row or a quote taller than a page is cut off at the foot of the page";
        let note = format!("The PDF is saved as {out}, but it is not complete.\n\n{why} (page {page}).");
        ask(a.window.get(), &note, MB_OK | MB_ICONWARNING);
    }
    if !open(&out) {
        let why = "no app is set for PDF files, or it could not start";
        let note = format!("The PDF is saved as {out}.\n\nWindows did not open it: {why}.");
        ask(a.window.get(), &note, MB_OK | MB_ICONINFO);
    }
}

/// Lays out the characters `chrg` in `rc`, printing them when `draw`: the first that did not fit, and in
/// `fr.rc.bottom` where they ended.
fn lay_out(body: H, fr: &mut FormatRange, rc: Rect, chrg: Range, draw: bool) -> i32 {
    (fr.rc, fr.chrg) = (rc, chrg);
    send(body, EM_FORMATRANGE, draw as usize, fr as *const FormatRange as isize) as i32
}

/// Where the page from `start` ends, given the first character that did not fit. As in a word processor, no
/// paragraph leaves one line alone at the foot or the top of a page, and a heading or a table's header row
/// (\keepn in rtf.rs, which EM_FORMATRANGE ignores) goes over with what follows it.
fn page_end(body: H, story: &[u16], start: i32, fit: i32) -> i32 {
    let line = |cp: i32| send(body, EM_EXLINEFROMCHAR, 0, cp as isize) as i32;
    let after_cr = |to: usize| story[..to].iter().rposition(|&c| c == 13).map_or(0, |i| i + 1);
    let mut end = fit;
    // The paragraph `fit` splits, unless it is in a table (rows are never split).
    let (from, to) = (after_cr(fit as usize), story[fit as usize..].iter().position(|&c| c == 13));
    let to = to.map_or(story.len(), |n| fit as usize + n);
    if from < fit as usize && !story[from..to].iter().any(|&c| c == 7 || (0xFFF9..=0xFFFB).contains(&c)) {
        let (above, below) = (line(fit) - line(from as i32), line(to as i32) - line(fit) + 1);
        if above == 1 || (below == 1 && above == 2) {
            end = from as i32;
        } else if below == 1 {
            end = send(body, EM_LINEINDEX, (line(fit) - 1) as usize, 0) as i32;
        }
    }
    while end > start {
        // The paragraph before the break; for a table row's cells, the row from its start.
        let mut before = after_cr(end as usize - 1);
        if story[before..end as usize].contains(&0xFFFB) {
            before = story[..before].iter().rposition(|&c| c == 0xFFF9).unwrap_or(before);
        }
        if !keeps_with_next(body, story, before) {
            break;
        }
        end = before as i32;
    }
    if end > start {
        end
    } else {
        fit
    }
}

/// Whether the paragraph that starts at `cp` goes on the page of the next one (PFE_KEEPNEXT). Read with its first
/// character selected: RichEdit moves a caret put at a table row's start, one way or the other by where it was.
fn keeps_with_next(body: H, story: &[u16], cp: usize) -> bool {
    // A row starts FFF9 CR, then its first cell, which carries the row's format.
    let at = if story.get(cp) == Some(&0xFFF9) { cp + 2 } else { cp };
    let mut para = [0u32; 47]; // PARAFORMAT2, 188 bytes; wEffects is the high half of the third word
    para[0] = 188;
    send(body, EM_SETSEL, at, at as isize + 1);
    send(body, EM_GETPARAFORMAT, 0, para.as_mut_ptr() as isize);
    (para[2] >> 16) & 4 != 0
}

/// A page that continues a table starts with the table's header row again: printed (or with `draw` false,
/// measured) at the top. Where the page's own text starts.
fn repeat_header(body: H, story: &[u16], fr: &mut FormatRange, rc: Rect, start: i32, draw: bool) -> i32 {
    // A row is FFF9 CR, its cells (each ending in 07), FFFB CR; the rows of a table follow each other.
    let mut first = start as usize;
    while story.get(first) == Some(&0xFFF9) && first >= 2 && story[first - 2] == 0xFFFB {
        let Some(row) = story[..first - 2].iter().rposition(|&c| c == 0xFFF9) else { break };
        first = row;
    }
    match story[first..].iter().position(|&c| c == 0xFFFB) {
        Some(end) if first < start as usize && keeps_with_next(body, story, first) => {
            let head = Range { min: first as i32, max: (first + end + 2) as i32 };
            lay_out(body, fr, rc, head, draw);
            fr.rc.bottom
        }
        _ => rc.top,
    }
}

/// Every page: the brand's logo or name and a rule on top, the footer with the page number below.
fn decorate(sheet: &Sheet, brand: Option<&Brand>, logo: Option<&[u8]>, page: usize, pages: usize) {
    if let Some(b) = brand {
        let primary = colour_of(&b.primary);
        if !logo.is_some_and(|l| draw_logo(sheet, l)) {
            sheet.line(&b.name, 50.0, 14.0, true, primary, 0);
        }
        sheet.fill(SIDE as f32, (BAND - 16) as f32 - 1.5, (A4.0 - 2 * SIDE) as f32, 1.5, primary);
    }
    let parts = brand.cloned().unwrap_or_else(Brand::template).footer_parts(page, pages);
    let rows = parts.iter().map(Vec::len).max().unwrap_or(0);
    for (column, lines) in parts.iter().enumerate() {
        for (row, text) in lines.iter().enumerate() {
            let bottom = (A4.1 - 30) as f32 - (rows - 1 - row) as f32 * 10.0;
            sheet.line(text, bottom, 7.5, false, 0x808080, column as u32);
        }
    }
    if let (Some(b), true) = (brand, rows > 0) {
        let y = (A4.1 - 30 - rows as i32 * 10 - 4) as f32 - 0.5;
        sheet.fill(SIDE as f32, y, (A4.0 - 2 * SIDE) as f32, 0.5, colour_of(&b.primary));
    }
}

/// The logo 26 pt high (at most 220 pt wide), 30 pt from the top; false when it can't be drawn.
///
/// GDI+ scales it onto white in memory at the printer's resolution and GDI copies those pixels to the page as they
/// are. GDI+ drawing on the printer itself scales by the screen's DPI in a DPI-aware app: at 125% the logo came out a
/// quarter too big and was cut at its box.
fn draw_logo(sheet: &Sheet, bytes: &[u8]) -> bool {
    net::with_image(bytes, |image, w, h| unsafe {
        let width = (w as f32 * 26.0 / h as f32).min(220.0);
        let height = width * h as f32 / w as f32;
        let (x, y) = sheet.at(SIDE as f32, 30.0);
        let (r, b) = sheet.at(SIDE as f32 + width, 30.0 + height);
        let (w, h) = ((r - x).max(1), (b - y).max(1));
        let mut pixels = vec![0u32; (w * h) as usize];
        let mut bitmap = null_mut();
        // PixelFormat32bppRGB, its rows top to bottom in `pixels`
        if GdipCreateBitmapFromScan0(w, h, w * 4, 0x22009, pixels.as_mut_ptr().cast(), &mut bitmap) != 0 {
            return false;
        }
        let mut graphics = null_mut();
        let drawn = GdipGetImageGraphicsContext(bitmap, &mut graphics) == 0 && {
            GdipSetInterpolationMode(graphics, 7); // HighQualityBicubic
            GdipGraphicsClear(graphics, 0xFFFF_FFFF);
            let done = GdipDrawImageRectI(graphics, image, 0, 0, w, h) == 0;
            GdipDeleteGraphics(graphics);
            done
        };
        GdipDisposeImage(bitmap);
        let header = BitmapInfoHeader { size: 40, width: w, height: -h, planes: 1, bits: 32, ..core::mem::zeroed() };
        // DIB_RGB_COLORS, SRCCOPY
        drawn && StretchDIBits(sheet.dc, x, y, w, h, 0, 0, w, h, pixels.as_ptr().cast(), &header, 0, 0xCC_0020) != 0
    })
    .unwrap_or(false)
}
