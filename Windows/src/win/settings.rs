//! Settings, as on macOS: General (open .md files with Writer, Haven's status) and Brands (the list, New Brand, and
//! the selected brand's form: kept with Save; Active, New and Delete take effect at once). Esc closes it.

use super::app::{self, app};
use super::look::*;
use super::{assist, file, net, sys::*};
use alloc::{format, string::String, vec::Vec};
use core::sync::atomic::{AtomicI32, AtomicPtr, Ordering};
use writer::brand::{new_id, rgb, Brand, BrandStore};

const ASSOCIATE: u16 = 100;
const HAVEN: u16 = 101;
const LIST: u16 = 102;
const NEW: u16 = 103;
const REFRESH: u16 = 104;
const ACTIVE: u16 = 105;
const DELETE: u16 = 106;
const SAVE: u16 = IDOK as u16;
const CLOSE: u16 = IDCANCEL as u16;
const ERROR: u16 = 107;
const HEADING: u16 = 108;
const DIVIDER: u16 = 109;
const NOTE: u16 = 125;
/// Shown in the error line, but not an error.
const HINT: &str = "Choose a brand, or make one with New Brand.";
/// The form's fields, in order.
const FIELDS: [u16; 11] = [110, 111, 112, 113, 114, 115, 116, 117, 118, 119, 120];
const SWATCHES: [u16; 3] = [130, 131, 132];
const WM_COLOURS: u32 = WM_APP + 2;
const WM_STATUS: u32 = WM_APP + 3;
/// What Refresh Colours sends back: heading, link and text colours, or the error line.
type Colours = Result<[String; 3], String>;

static WINDOW: AtomicPtr<core::ffi::c_void> = AtomicPtr::new(null_mut());
/// Its own scale, as it can be on another screen than the main window.
static DPI: AtomicI32 = AtomicI32::new(96);
/// Its font, and the small semibold of a section's name.
static FONTS: [AtomicPtr<core::ffi::c_void>; 2] = [AtomicPtr::new(null_mut()), AtomicPtr::new(null_mut())];
/// How far the form is scrolled across and down, in pixels: only when the screen is too small for the form (1080p at
/// 150% is too short, 1366 x 768 at 175% too narrow as well).
static SCROLLED: [AtomicI32; 2] = [AtomicI32::new(0), AtomicI32::new(0)];
/// The form's width and height. Its controls stay where they are; the window scrolls over them.
const SIZE: [i32; 2] = [840, 650];

const STYLE: u32 = WS_CAPTION | WS_SYSMENU;

pub const CLASS: &str = "SlyyWriterSettings";

fn scale(n: i32) -> i32 {
    n * DPI.load(Ordering::Relaxed) / 96
}

pub fn show() {
    let open = WINDOW.load(Ordering::Relaxed);
    if !open.is_null() {
        unsafe { SetForegroundWindow(open) };
        return;
    }
    let main = app().window.get();
    DPI.store(app::dpi(), Ordering::Relaxed);
    let w = new_window(0, CLASS, "Settings", STYLE, app::beside(size(main), 40), main, null_mut());
    unsafe { ShowWindow(w, 1) };
}

/// The window's width and height on the screen  is on. On a screen too narrow or too short for the form, as wide or
/// as tall as the screen with room for a scroll bar, and the form scrolls.
fn size(w: H) -> (i32, i32) {
    let (work, dpi) = (app::work_area(w), DPI.load(Ordering::Relaxed) as u32);
    let (fit_x, fit_y) = (work.right - work.left, work.bottom - work.top);
    let mut r = Rect { left: 0, top: 0, right: scale(SIZE[0]), bottom: scale(SIZE[1]) };
    unsafe {
        AdjustWindowRectExForDpi(&mut r, STYLE, 0, 0, dpi);
        if r.right - r.left > fit_x {
            r.bottom += GetSystemMetricsForDpi(3, dpi); // SM_CYHSCROLL
        }
        if r.bottom - r.top > fit_y {
            r.right += GetSystemMetricsForDpi(2, dpi); // SM_CXVSCROLL
        }
    }
    ((r.right - r.left).min(fit_x), (r.bottom - r.top).min(fit_y))
}

/// The window on a screen of another scale: its controls where they were, to that scale, in a font for it.
fn rescale(w: H, dpi: i32, at: &Rect) {
    for bar in [0, 1] {
        scroll(w, bar, 0);
    }
    let old = DPI.swap(dpi, Ordering::Relaxed);
    // First back to the designed number, which scale() rounded down: so nothing drifts from screen to screen.
    let to = |n: i32| scale((n * 96 + old - 1) / old);
    let fonts = take_fonts();
    let mut origin = [0, 0];
    unsafe { ScreenToClient(w, &mut origin) };
    for c in controls(w) {
        let r = rect(c, GetWindowRect);
        let (x, y) = (to(r.left + origin[0]), to(r.top + origin[1]));
        unsafe { MoveWindow(c, x, y, to(r.right - r.left), to(r.bottom - r.top), 0) };
        send(c, WM_SETFONT, ui_font(unsafe { GetDlgCtrlID(c) } as u16 == HEADING) as usize, 0);
    }
    fonts.iter().for_each(|f| unsafe {
        DeleteObject(*f);
    });
    let (width, height) = size(w);
    place(w, &Rect { right: at.left + width, bottom: at.top + height, ..*at });
    set_bars(w);
    unsafe { InvalidateRect(w, null(), 1) };
}

/// The form's scroll bars, each shown only when the form is larger than the window that way. Each is set twice, as a
/// bar that shows makes the window's inside smaller the other way; for the same reason both begin hidden.
fn set_bars(w: H) {
    unsafe { ShowScrollBar(w, 3, 0) }; // SB_BOTH
    for bar in [0, 1, 0, 1] {
        let client = rect(w, GetClientRect);
        let page = [client.right, client.bottom][bar] as u32;
        // SIF_RANGE | SIF_PAGE
        let info = ScrollInfo { size: 28, mask: 3, max: scale(SIZE[bar]) - 1, page, ..Default::default() };
        unsafe { SetScrollInfo(w, bar as i32, &info, 1) };
    }
}

/// Scrolls the form across (`bar` 0, SB_HORZ) or down (1, SB_VERT) to `to` pixels, kept within the bar's range, and
/// its controls with it.
fn scroll(w: H, bar: usize, to: i32) {
    let info = ScrollInfo { size: 28, mask: 4, pos: to, ..Default::default() }; // SIF_POS
    let now = unsafe { SetScrollInfo(w, bar as i32, &info, 1) };
    let by = SCROLLED[bar].swap(now, Ordering::Relaxed) - now;
    let (dx, dy) = if bar == 0 { (by, 0) } else { (0, by) };
    unsafe { ScrollWindowEx(w, dx, dy, null(), null(), null_mut(), null_mut(), 7) };
    // children, redraw
}

/// After a key in `w`: when it is this window and the form scrolls, the focused control is scrolled into view.
pub fn reveal(w: H) {
    let focus = unsafe { GetFocus() };
    if w != WINDOW.load(Ordering::Relaxed) || focus.is_null() {
        return;
    }
    let (client, f, mut origin) = (rect(w, GetClientRect), rect(focus, GetWindowRect), [0, 0]);
    unsafe { ScreenToClient(w, &mut origin) };
    for bar in 0..2 {
        let (start, end) = ([f.left, f.top][bar] + origin[bar], [f.right, f.bottom][bar] + origin[bar]);
        let (edge, now) = ([client.right, client.bottom][bar], SCROLLED[bar].load(Ordering::Relaxed));
        if start < 0 {
            scroll(w, bar, now + start - scale(8));
        } else if end > edge {
            // A control larger than the window keeps its start in view.
            scroll(w, bar, now + (end - edge + scale(8)).min(start - scale(8)));
        }
    }
}

pub fn window() -> H {
    WINDOW.load(Ordering::Relaxed)
}

fn item(id: u16) -> H {
    unsafe { GetDlgItem(WINDOW.load(Ordering::Relaxed), id as i32) }
}

fn add(w: H, class: &str, text: &str, style: u32, id: u16, (x, y, cx, cy): (i32, i32, i32, i32)) -> H {
    control(w, class, text, style, id, (scale(x), scale(y), scale(cx), scale(cy)), ui_font(false))
}

/// One of the two FONTS, made when it is first needed.
fn ui_font(heading: bool) -> H {
    let slot = &FONTS[heading as usize];
    if slot.load(Ordering::Relaxed).is_null() {
        slot.store(app::ui_font(DPI.load(Ordering::Relaxed) as u32, heading), Ordering::Relaxed);
    }
    slot.load(Ordering::Relaxed)
}

/// The two FONTS, for the caller to delete once no control uses them.
fn take_fonts() -> [H; 2] {
    FONTS.each_ref().map(|slot| slot.swap(null_mut(), Ordering::Relaxed))
}

/// A section's name as slyy.ai sets one: capitals, muted, over a 1 px rule across the window. The rule comes first,
/// so the name stays right before the section's first control and names it for screen readers (the Brands list).
fn heading(w: H, text: &str, (x, y): (i32, i32)) {
    add(w, "STATIC", "", 0, DIVIDER, (x, y + 16, 804, 1));
    send(add(w, "STATIC", text, 0, HEADING, (x, y, 200, 15)), WM_SETFONT, ui_font(true) as usize, 0);
}

fn create(w: H) {
    WINDOW.store(w, Ordering::Relaxed);
    let tab = WS_TABSTOP;
    heading(w, "GENERAL", (16, 12));
    add(w, "STATIC", "Markdown files", 0, 0, (32, 42, 120, 20));
    add(w, "BUTTON", "O&pen .md Files with Slyy Writer", tab, ASSOCIATE, (160, 37, 260, 28));
    add(w, "STATIC", "Slyy Haven", 0, 0, (32, 76, 120, 20));
    add(w, "STATIC", "Checking...", SS_NOPREFIX, HAVEN, (160, 76, 660, 20));
    // Alt and the underlined letter of a label go to its field (or the list), as in any Windows dialog.
    heading(w, "&BRANDS", (16, 110));
    add(w, "LISTBOX", "", LBS_NOTIFY | LBS_NOINTEGRALHEIGHT | WS_VSCROLL | tab, LIST, (16, 136, 190, 428));
    add(w, "BUTTON", "N&ew Brand", tab, NEW, (16, 572, 190, 28));
    let labels = [
        "&Name",
        "&Website",
        "&Headings colour",
        "&Link colour",
        "Te&xt colour",
        "Text &font",
        "&Code font",
        "L&ogo URL",
    ];
    let rows = [136, 168, 236, 268, 300, 332, 364, 396];
    // A label is level with its field's text, which an edit draws inside its border and a pixel lower.
    let down = unsafe { GetSystemMetricsForDpi(46, DPI.load(Ordering::Relaxed) as u32) } + 1; // SM_CYEDGE
    let label = |text: &str, y: i32| {
        let c = add(w, "STATIC", text, 0, 0, (222, y, 116, 20));
        unsafe { MoveWindow(c, scale(222), scale(y) + down, scale(116), scale(20), 0) };
    };
    for (n, (text, y)) in labels.iter().zip(rows).enumerate() {
        label(text, y);
        let width = if (2..5).contains(&n) { 100 } else { 480 };
        add(w, "EDIT", "", ES_AUTOHSCROLL | tab, FIELDS[n], (340, y, width, 24));
        if (2..5).contains(&n) {
            add(w, "STATIC", "", SS_NOTIFY | WS_BORDER, SWATCHES[n - 2], (448, y + 2, 20, 20));
        }
        if n == 1 {
            // Next in the Tab order after the website it reads.
            add(w, "BUTTON", "Refresh Colo&urs from Website", tab, REFRESH, (580, 200, 240, 28));
        }
    }
    label("Foote&r", 428);
    for (n, align) in [0, ES_CENTER, ES_RIGHT].iter().enumerate() {
        let style = ES_MULTILINE | ES_WANTRETURN | ES_AUTOVSCROLL | align | tab;
        // A label of no size names each box for screen readers, as on macOS.
        add(w, "STATIC", ["Footer, left", "Footer, middle", "Footer, right"][n], 0, 0, (340, 428, 0, 0));
        add(w, "EDIT", "", style, FIELDS[8 + n], (340 + n as i32 * 162, 428, 156, 84));
    }
    add(w, "STATIC", "Left, middle, right; n/N is the page number.", 0, NOTE, (340, 516, 480, 20));
    add(w, "BUTTON", "Ac&tive (offered in the brand menus)", BS_AUTOCHECKBOX | tab, ACTIVE, (340, 540, 480, 22));
    add(w, "BUTTON", "&Delete Brand", tab, DELETE, (340, 572, 120, 28));
    add(w, "BUTTON", "&Save", BS_DEFPUSHBUTTON | tab, SAVE, (700, 572, 120, 28));
    add(w, "STATIC", "", SS_NOPREFIX, ERROR, (222, 610, 600, 34));
    for line in [HAVEN, ERROR] {
        app::live_region(item(line), true);
    }
    fill_list(None);
    show_form();
    dress(w);
    // Keys go to a control from the start: the list, where a brand is chosen.
    unsafe { SetFocus(item(LIST)) };
    let status = w as usize;
    net::thread(move || net::post(status, WM_STATUS, assist::status()));
}

/// The brands, inactive ones marked, each entry holding its brand's key; `select` selected.
fn fill_list(select: Option<&str>) {
    let list = item(LIST);
    send(list, LB_RESETCONTENT, 0, 0);
    let store = app().store.borrow();
    let mut at = usize::MAX;
    for b in &store.all {
        let name = if b.inactive { format!("{} (switched off)", b.name) } else { b.name.clone() };
        let n = send(list, LB_ADDSTRING, 0, wide(&name).as_ptr() as isize) as usize;
        send(list, LB_SETITEMDATA, n, key(&b.id) as isize);
        if Some(b.id.as_str()) == select {
            at = n;
        }
    }
    drop(store);
    send(list, LB_SETCURSEL, at, 0);
}

/// The store was read again (another window saved brands.json): the list again with the same brand selected, and
/// the form as typed. A brand deleted elsewhere leaves an empty form.
pub fn listed() {
    if !WINDOW.load(Ordering::Relaxed).is_null() {
        let id = selected().map(|b| b.id);
        fill_list(id.as_deref());
        if id.is_none() {
            show_form();
        }
    }
}

/// A brand's id as a number for its list entry (FNV-1a), so the entry finds its brand by id, also after the store
/// was read again and the brands moved.
fn key(id: &str) -> usize {
    id.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)) as usize
}

fn selected() -> Option<Brand> {
    let n = usize::try_from(send(item(LIST), LB_GETCURSEL, 0, 0)).ok()?;
    let key_of_entry = send(item(LIST), LB_GETITEMDATA, n, 0) as usize;
    app().store.borrow().all.iter().find(|b| key(&b.id) == key_of_entry).cloned()
}

/// Switches a control on or off. One with the focus first hands it to the brand list, or the keys would go nowhere.
fn enable(id: u16, on: bool) {
    let c = item(id);
    unsafe {
        if !on && GetFocus() == c {
            SetFocus(item(LIST));
        }
        EnableWindow(c, on as i32);
    }
}

/// The error line, which screen readers read out when it changes.
fn error(text: &str) {
    app::announce(item(ERROR), text);
}

/// The selected brand in the form, or an empty form that can't be used.
fn show_form() {
    let brand = selected();
    let on = brand.is_some();
    let b = brand.unwrap_or_else(|| Brand::new("", "", "", ""));
    let [left, middle, right] = b.footer_columns().map(|lines| lines.join("\r\n"));
    let values = [&b.name, &b.website, &b.primary, &b.secondary, &b.ink, &b.body_font, &b.mono_font, &b.logo_url];
    for (id, v) in FIELDS.iter().zip(values.into_iter().chain([&left, &middle, &right])) {
        set_text(item(*id), if on { v } else { "" });
    }
    send(item(ACTIVE), BM_SETCHECK, (on && !b.inactive) as usize, 0);
    for id in FIELDS.iter().chain(&[ACTIVE, DELETE, SAVE]) {
        enable(*id, on);
    }
    update_refresh();
    error(if on { "" } else { HINT });
}

/// The form as a brand (the selected one's id).
fn form() -> Option<Brand> {
    let mut b = selected()?;
    let v: Vec<String> = FIELDS.iter().map(|id| text_of(item(*id))).collect();
    (b.name, b.website, b.primary, b.secondary, b.ink) =
        (v[0].clone(), v[1].clone(), v[2].clone(), v[3].clone(), v[4].clone());
    (b.body_font, b.mono_font, b.logo_url) = (v[5].clone(), v[6].clone(), v[7].clone());
    let lines = |s: &String| s.split('\n').map(|l| String::from(l.trim_end_matches('\r'))).collect();
    b.set_footer_columns([lines(&v[8]), lines(&v[9]), lines(&v[10])]);
    b.inactive = send(item(ACTIVE), BM_GETCHECK, 0, 0) != 1;
    Some(b)
}

fn store(brand: Brand) {
    let id = brand.id.clone();
    change_brands(|brands| brands.save(brand), Some(&id));
}

/// One change to the brands, saved, then the list (`select` selected) and the form again. Another window may have
/// saved brands since: the change is made to what the file holds now, so only this brand changes.
fn change_brands(change: impl FnOnce(&mut BrandStore), select: Option<&str>) {
    app::load_brands();
    change(&mut app().store.borrow_mut());
    let result = app::save_brands();
    fill_list(select);
    show_form();
    if let Err(e) = result {
        error(&format!("The brands could not be saved: {e}"));
    }
}

/// "example.com" or a full link as an https URL with a host; None without one.
fn website() -> Option<String> {
    let text = text_of(item(FIELDS[1]));
    let text = text.trim();
    let url = if text.contains("://") { String::from(text) } else { format!("https://{text}") };
    let host = writer::web::host(&url);
    (!host.is_empty() && !host.contains(' ') && (url.starts_with("https://") || url.starts_with("http://")))
        .then_some(url)
}

fn update_refresh() {
    let busy = text_of(item(REFRESH)).starts_with("Refreshing");
    enable(REFRESH, !busy && selected().is_some() && website().is_some());
}

fn command(id: u16, code: u32) {
    match id {
        ASSOCIATE => {
            if !file::associate() {
                error("Windows did not accept the file association.");
            }
        }
        LIST if code == LBN_SELCHANGE => show_form(),
        NEW => {
            // A copy of the selected brand as edited, else the template.
            let copy = form();
            let mut b = copy.clone().unwrap_or_else(Brand::template);
            b.id = new_id(random());
            if copy.is_some() {
                b.name += " copy";
            }
            store(b);
        }
        SAVE | ACTIVE => {
            if let Some(b) = form() {
                store(b);
            }
        }
        DELETE => {
            if let Some(b) = selected() {
                change_brands(|brands| brands.remove(&b.id), None);
            }
        }
        REFRESH => {
            let Some(url) = website() else { return };
            if !net::allowed(&url) {
                return error("Writer reads websites over https only.");
            }
            set_text(item(REFRESH), "Refreshing...");
            error("");
            update_refresh();
            let window = WINDOW.load(Ordering::Relaxed) as usize;
            net::thread(move || {
                let found = net::website_colours(&url).ok_or_else(|| format!("No colours found on {url}."));
                net::post(window, WM_COLOURS, found);
            });
        }
        CLOSE => unsafe {
            DestroyWindow(WINDOW.load(Ordering::Relaxed));
        },
        id if code == EN_CHANGE => {
            if let Some(n) = FIELDS[2..5].iter().position(|f| *f == id) {
                unsafe { InvalidateRect(item(SWATCHES[n]), null(), 1) };
            }
            if id == FIELDS[1] {
                update_refresh();
            }
        }
        _ => {}
    }
}

pub unsafe extern "system" fn settings_proc(w: H, m: u32, wp: usize, lp: isize) -> isize {
    match m {
        WM_CREATE => {
            SCROLLED.iter().for_each(|s| s.store(0, Ordering::Relaxed));
            create(w);
            set_bars(w);
        }
        WM_DPICHANGED => rescale(w, (wp & 0xFFFF) as i32, &*(lp as *const Rect)),
        WM_HSCROLL | WM_VSCROLL => {
            let (bar, client) = ((m == WM_VSCROLL) as usize, rect(w, GetClientRect));
            let (now, page) = (SCROLLED[bar].load(Ordering::Relaxed), [client.right, client.bottom][bar]);
            let to = match wp & 0xFFFF {
                0 => now - scale(24),
                1 => now + scale(24),
                2 => now - page,
                3 => now + page,
                4 | 5 => (wp >> 16) as i32,
                6 => 0,
                7 => i32::MAX,
                _ => now,
            };
            scroll(w, bar, to);
        }
        WM_MOUSEWHEEL => {
            scroll(w, 1, SCROLLED[1].load(Ordering::Relaxed) - ((wp >> 16) as i16 as i32) * scale(48) / 120)
        }
        WM_COMMAND => command((wp & 0xFFFF) as u16, (wp >> 16) as u32),
        WM_ACTIVATE => {
            if wp & 0xFFFF != 0 {
                app::reload_brands();
            }
            if !keep_focus(w, wp) {
                return DefWindowProcW(w, m, wp, lp);
            }
        }
        WM_CTLCOLORSTATIC => {
            let id = GetDlgCtrlID(lp as H) as u16;
            // A switched-off field: Windows' grey, or dark as the window behind it.
            if FIELDS.contains(&id) && !dark() {
                return DefWindowProcW(w, m, wp, lp);
            }
            let problem = id == ERROR && text_of(lp as H) != HINT;
            let text = if problem {
                DANGER
            } else if [HEADING, NOTE, ERROR].contains(&id) {
                MUTED
            } else {
                INK
            };
            let plain = colours(wp as H, text, if id == DIVIDER { RULE } else { GROUND });
            let swatches = SWATCHES.iter().position(|s| *s == id);
            let filled = swatches.and_then(|n| swatch(n, rgb(&text_of(item(FIELDS[2 + n]))).map(colorref)));
            return filled.unwrap_or(plain);
        }
        WM_CTLCOLORBTN => return colours(wp as H, INK, GROUND),
        WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => return colours(wp as H, INK, FIELD),
        WM_ERASEBKGND => return erase(w, wp as H, GROUND),
        WM_NOTIFY => {
            let id = GetDlgCtrlID(core::ptr::read_unaligned(lp as *const NmHdr).from) as u16;
            if let Some(r) = draw_button(lp, id == SAVE, id == DELETE, GROUND) {
                return r;
            }
        }
        WM_COLOURS => {
            match *alloc::boxed::Box::from_raw(lp as *mut Colours) {
                Ok(c) => {
                    for (n, value) in c.iter().enumerate() {
                        set_text(item(FIELDS[2 + n]), value);
                    }
                }
                Err(e) => error(&e),
            }
            set_text(item(REFRESH), "Refresh Colo&urs from Website");
            update_refresh();
        }
        WM_STATUS => app::announce(item(HAVEN), &alloc::boxed::Box::from_raw(lp as *mut String)),
        WM_DESTROY => {
            for line in [HAVEN, ERROR] {
                app::live_region(item(line), false);
            }
            WINDOW.store(null_mut(), Ordering::Relaxed);
            net::discard::<Colours>(w, WM_COLOURS);
            net::discard::<String>(w, WM_STATUS);
            for n in 0..3 {
                swatch(n, None);
            }
        }
        WM_NCDESTROY => {
            // Its controls, which used them, are gone.
            take_fonts().iter().for_each(|f| {
                DeleteObject(*f);
            });
        }
        _ => return DefWindowProcW(w, m, wp, lp),
    }
    0
}

/// The swatch's brush for a colour (the last one deleted); None for none.
fn swatch(n: usize, colour: Option<u32>) -> Option<isize> {
    static BRUSHES: [AtomicPtr<core::ffi::c_void>; 3] =
        [AtomicPtr::new(null_mut()), AtomicPtr::new(null_mut()), AtomicPtr::new(null_mut())];
    let new = colour.map_or(null_mut(), |c| unsafe { CreateSolidBrush(c) });
    let old = BRUSHES[n].swap(new, Ordering::Relaxed);
    if !old.is_null() {
        unsafe { DeleteObject(old) };
    }
    colour.map(|_| new as isize)
}
