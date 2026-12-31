//! The document window: the toolbar (brand, "Apply branding", Export PDF), the Markdown editor with its syntax in the
//! brand's colours, the splitter, the page preview, the menus and their shortcuts.

use super::look::{self, *};
use super::{assist, file, find, net, page, settings, sys::*};
use alloc::{boxed::Box, format, string::String, vec::Vec};
use core::cell::{Cell, RefCell, UnsafeCell};
use writer::brand::{readable, rgb, Brand, BrandStore};
use writer::markdown::{changed, marks, Mark, Marked};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

// Commands: menus, shortcuts and toolbar.
pub const NEW: u16 = 1;
pub const NEW_WINDOW: u16 = 2;
pub const OPEN: u16 = 3;
pub const SAVE: u16 = 4;
pub const SAVE_AS: u16 = 5;
pub const EXPORT: u16 = 6;
pub const SETTINGS: u16 = 7;
pub const CLOSE: u16 = 8;
const UNDO: u16 = 10;
const REDO: u16 = 11;
const CUT: u16 = 12;
const COPY: u16 = 13;
const PASTE: u16 = 14;
const DELETE: u16 = 15;
const SELECT_ALL: u16 = 16;
const FIND: u16 = 17;
const FIND_NEXT: u16 = 18;
const FIND_PREVIOUS: u16 = 19;
const REVISE: u16 = 20;
const ABOUT: u16 = 21;
const NEXT_PANE: u16 = 22;
const PREVIOUS_PANE: u16 = 23;
const REPLACE: u16 = 24;
const BRANDS: u16 = 30;
const APPLY: u16 = 31;

const RENDER_TIMER: usize = 1;
const RECOVERY_TIMER: usize = 2;
const LAYOUT_TIMER: usize = 3;
/// A picture arrived from the web (lParam: Box<(String, Option<Vec<u8>>)>).
pub const WM_PICTURE: u32 = WM_APP + 1;
/// Debug builds only, posted by scripts/check_scale.py: WM_DPICHANGED, which Windows takes from no other program.
const WM_TEST_DPI: u32 = WM_APP + 6;

/// The window's state. Only the UI thread touches it; every field is a Cell, so a control's notification arriving
/// while a message to it is being handled can never alias a mutable borrow.
pub struct App {
    pub window: Cell<H>,
    pub editor: Cell<H>,
    pub preview: Cell<H>,
    label: Cell<H>,
    brands: Cell<H>,
    apply: Cell<H>,
    export: Cell<H>,
    edit_menu: Cell<H>,
    font: Cell<H>,
    dpi: Cell<u32>,
    ratio: Cell<f32>,
    dragging: Cell<bool>,
    /// The file ("" while untitled), how it was encoded, and its time and size when read or saved.
    pub path: RefCell<String>,
    pub format: Cell<writer::text::Format>,
    pub stamp: Cell<Option<[u32; 3]>>,
    pub dirty: Cell<bool>,
    /// The text as last read or saved, as a fingerprint: undoing back to it leaves no unsaved changes.
    pub saved: Cell<u64>,
    /// The colouring of the editor: the text's length and marks when it was last coloured, and how much of its start
    /// and end nobody touched since. Anything but typing touches all of it: what it puts in brings its own colours.
    coloured: RefCell<(usize, Vec<Marked>)>,
    untouched: Cell<(usize, usize)>,
    /// How long the last colouring and page took. The next wait for a pause in typing that long.
    slow: Cell<u32>,
    /// Changes the app makes itself (loading, colouring) are not edits.
    pub quiet: Cell<bool>,
    pub store: RefCell<BrandStore>,
    store_stamp: Cell<Option<[u32; 3]>>,
    /// This window's brand ("" until one is picked: the default) and its branding switch.
    brand: RefCell<String>,
    branded: Cell<bool>,
    /// Pictures from the web by URL: None while loading or when they could not be read.
    pub pictures: RefCell<Vec<(String, Option<Vec<u8>>)>>,
    tom: Cell<H>,
    /// The preview's text width (twips) the page was last laid out at.
    pub laid_out: Cell<i32>,
}

struct Global(UnsafeCell<Option<App>>);
unsafe impl Sync for Global {}
static APP: Global = Global(UnsafeCell::new(None));

pub fn app() -> &'static App {
    unsafe { (*APP.0.get()).as_ref().unwrap_unchecked() }
}

pub fn dpi() -> i32 {
    app().dpi.get() as i32
}

pub fn scale(n: i32) -> i32 {
    n * dpi() / 96
}

pub fn run() -> u32 {
    let a = App {
        window: Cell::new(null_mut()),
        editor: Cell::new(null_mut()),
        preview: Cell::new(null_mut()),
        label: Cell::new(null_mut()),
        brands: Cell::new(null_mut()),
        apply: Cell::new(null_mut()),
        export: Cell::new(null_mut()),
        edit_menu: Cell::new(null_mut()),
        font: Cell::new(null_mut()),
        dpi: Cell::new(96),
        ratio: Cell::new(0.5),
        dragging: Cell::new(false),
        path: RefCell::new(String::new()),
        format: Cell::new(Default::default()),
        stamp: Cell::new(None),
        dirty: Cell::new(false),
        saved: Cell::new(writer::text::fingerprint(&[])),
        coloured: RefCell::new((0, Vec::new())),
        untouched: Cell::new((0, 0)),
        slow: Cell::new(0),
        quiet: Cell::new(false),
        store: RefCell::new(BrandStore::default()),
        store_stamp: Cell::new(None),
        brand: RefCell::new(String::new()),
        branded: Cell::new(true),
        pictures: RefCell::new(Vec::new()),
        tom: Cell::new(null_mut()),
        laid_out: Cell::new(0),
    };
    if file::open_elsewhere() {
        return 0;
    }
    unsafe {
        *APP.0.get() = Some(a);
        OleInitialize(null_mut());
        LoadLibraryExW(wide("msftedit.dll").as_ptr(), null_mut(), 0x800); // only from System32
    }
    page::load_fonts();
    load_brands();
    look::follow();
    register(&wide("SlyyWriter"), window_proc, 0x8); // CS_DBLCLKS: double-clicking the splitter splits 50/50
    register(&wide(settings::CLASS), settings::settings_proc, 0);
    register(&wide(assist::CLASS), assist::assist_proc, 0);
    let style = WS_OVERLAPPEDWINDOW | 0x0200_0000; // WS_CLIPCHILDREN
    let at = (CW_USEDEFAULT, CW_USEDEFAULT, CW_USEDEFAULT, CW_USEDEFAULT);
    let window = new_window(0, "SlyyWriter", "Slyy Writer", style, at, null_mut(), menu());
    if window.is_null() {
        return 1;
    }
    // The designed size, but no bigger than the screen it opens on, and all of the window on that screen.
    let (r, work) = (rect(window, GetWindowRect), work_area(window));
    let (sx, sy) = (scale(1100).min(work.right - work.left), scale(720).min(work.bottom - work.top));
    let (x, y) = (r.left.min(work.right - sx).max(work.left), r.top.min(work.bottom - sy).max(work.top));
    unsafe { SetWindowPos(window, null_mut(), x, y, sx, sy, 0x4) }; // SWP_NOZORDER
    file::start();
    unsafe { ShowWindow(window, 1) };
    file::offer_recovery(window);
    message_loop()
}

fn message_loop() -> u32 {
    let a = app();
    let k = |virt: u8, key: u16, cmd: u16| Accel { virt: virt | 1, key, cmd }; // FVIRTKEY
    let (ctrl, shift) = (8, 4);
    let keys = [
        k(ctrl, b'N' as u16, NEW),
        k(ctrl | shift, b'N' as u16, NEW_WINDOW),
        k(ctrl, b'O' as u16, OPEN),
        k(ctrl, b'S' as u16, SAVE),
        k(ctrl | shift, b'S' as u16, SAVE_AS),
        k(ctrl, b'P' as u16, EXPORT),
        k(ctrl, 0xBC, SETTINGS), // VK_OEM_COMMA
        k(ctrl, b'W' as u16, CLOSE),
        k(ctrl, b'V' as u16, PASTE),
        k(shift, 0x2D, PASTE), // VK_INSERT
        k(ctrl | shift, b'Z' as u16, REDO),
        k(ctrl, b'F' as u16, FIND),
        k(0, 0x72, FIND_NEXT), // VK_F3
        k(shift, 0x72, FIND_PREVIOUS),
        k(ctrl, b'H' as u16, REPLACE),
        k(ctrl | shift, b'H' as u16, REVISE),
        k(0, 0x75, NEXT_PANE), // VK_F6
        k(shift, 0x75, PREVIOUS_PANE),
    ];
    let table = unsafe { CreateAcceleratorTableW(keys.as_ptr(), keys.len() as i32) };
    let mut msg: Msg = unsafe { core::mem::zeroed() };
    while unsafe { GetMessageW(&mut msg, null_mut(), 0, 0) } > 0 {
        if cfg!(debug_assertions) && msg.message == WM_TEST_DPI {
            send(msg.hwnd, WM_DPICHANGED, msg.wp, msg.lp);
            continue;
        }
        let root = unsafe { GetAncestor(msg.hwnd, 2) }; // GA_ROOT
        if root == a.window.get() {
            if unsafe { TranslateAcceleratorW(root, table, &msg) } != 0 || toolbar_tab(&msg) {
                continue;
            }
        } else if !root.is_null() && (tab_out(root, &msg) || unsafe { IsDialogMessageW(root, &msg) } != 0) {
            if msg.message == WM_KEYDOWN {
                settings::reveal(root);
            }
            continue;
        }
        let before = types(&msg).then(|| (a.untouched.get(), selection()));
        unsafe {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if let (Some((untouched, was)), (0, 0)) = (before, a.untouched.get()) {
            let (now, length) = (selection(), rich_length(msg.hwnd));
            let start = was.min.min(now.min) as usize;
            a.untouched.set((untouched.0.min(start), untouched.1.min(length.saturating_sub(now.max as usize))));
        }
    }
    msg.wp as u32
}

/// Whether a message types or deletes in the editor. Then only the text from the old selection to the new changes.
fn types(msg: &Msg) -> bool {
    const RETURN: usize = 13;
    let key = msg.message == WM_KEYDOWN && [8, 0x2E].contains(&msg.wp); // VK_BACK, VK_DELETE
    msg.hwnd == app().editor.get() && (key || msg.message == WM_CHAR && (msg.wp >= 32 || msg.wp == RETURN))
}

/// The editor's selection.
pub fn selection() -> Range {
    let mut range = Range::default();
    send(app().editor.get(), EM_EXGETSEL, 0, &mut range as *mut Range as isize);
    range
}

/// A multi-line box asks for every key, so IsDialogMessage leaves Tab to it and focus stays there. Tab and Shift+Tab
/// move on from it as from any other control, as on macOS; Return and Ctrl+Tab stay with the box.
fn tab_out(root: H, msg: &Msg) -> bool {
    const DLGC_WANTALLKEYS: isize = 4;
    let tab = msg.message == WM_KEYDOWN && msg.wp == 9 && unsafe { GetKeyState(0x11) } >= 0; // VK_TAB, VK_CONTROL
    if !tab || send(msg.hwnd, WM_GETDLGCODE, msg.wp, msg as *const Msg as isize) & DLGC_WANTALLKEYS == 0 {
        return false;
    }
    let next = unsafe { GetNextDlgTabItem(root, msg.hwnd, (GetKeyState(0x10) < 0) as i32) }; // VK_SHIFT
    unsafe { SetFocus(next) };
    send(next, EM_SETSEL, 0, -1);
    true
}

/// Tab and Shift+Tab move between the toolbar's controls, the editor and the preview, as in a dialog. The editor
/// keeps Tab for itself (F6 leaves it).
fn toolbar_tab(msg: &Msg) -> bool {
    let a = app();
    let tab = msg.message == WM_KEYDOWN && msg.wp == 9 && unsafe { GetKeyState(0x11) } >= 0; // VK_TAB, VK_CONTROL
    if !tab || ![a.brands.get(), a.apply.get(), a.export.get(), a.preview.get()].contains(&msg.hwnd) {
        return false;
    }
    unsafe { SetFocus(GetNextDlgTabItem(a.window.get(), msg.hwnd, (GetKeyState(0x10) < 0) as i32)) }; // VK_SHIFT
    true
}

/// Registers a window class with the app's icon (the system copies the name).
fn register(name: &[u16], proc_: Proc, style: u32) {
    let instance = unsafe { GetModuleHandleW(null()) };
    let class = WndClass {
        style,
        proc_,
        extra: [0, 0],
        instance,
        icon: unsafe { LoadIconW(instance, core::ptr::without_provenance(1)) }, // MAKEINTRESOURCE(1)
        cursor: unsafe { LoadCursorW(null_mut(), 32512 as *const u16) },        // IDC_ARROW
        brush: (COLOR_WINDOW + 1) as H,
        menu: null(),
        name: name.as_ptr(),
    };
    unsafe { RegisterClassW(&class) };
}

fn menu() -> H {
    let bar = unsafe { CreateMenu() };
    let popup = |title: &str, items: &[(u16, &str)]| {
        let m = unsafe { CreatePopupMenu() };
        for (id, text) in items {
            let flags = if *id == 0 { 0x800 } else { 0 }; // MF_SEPARATOR
            unsafe { AppendMenuW(m, flags, *id as usize, wide(text).as_ptr()) };
        }
        unsafe { AppendMenuW(bar, 0x10, m as usize, wide(title).as_ptr()) }; // MF_POPUP
        m
    };
    popup(
        "&File",
        &[
            (NEW, "&New\tCtrl+N"),
            (NEW_WINDOW, "New &Window\tCtrl+Shift+N"),
            (OPEN, "&Open...\tCtrl+O"),
            (SAVE, "&Save\tCtrl+S"),
            (SAVE_AS, "Save &As...\tCtrl+Shift+S"),
            (0, ""),
            (EXPORT, "&Export PDF\tCtrl+P"),
            (0, ""),
            (SETTINGS, "Se&ttings...\tCtrl+,"),
            (0, ""),
            (CLOSE, "&Close\tCtrl+W"),
        ],
    );
    let edit = popup(
        "&Edit",
        &[
            (UNDO, "&Undo\tCtrl+Z"),
            (REDO, "&Redo\tCtrl+Y"),
            (0, ""),
            (CUT, "Cu&t\tCtrl+X"),
            (COPY, "&Copy\tCtrl+C"),
            (PASTE, "&Paste\tCtrl+V"),
            (DELETE, "&Delete\tDel"),
            (0, ""),
            (SELECT_ALL, "Select &All\tCtrl+A"),
            (0, ""),
            (FIND, "&Find...\tCtrl+F"),
            (FIND_NEXT, "Find &Next\tF3"),
            (REPLACE, "R&eplace...\tCtrl+H"),
        ],
    );
    app().edit_menu.set(edit);
    popup("Ha&ven", &[(REVISE, "&Revise with Haven...\tCtrl+Shift+H")]);
    popup("&Help", &[(ABOUT, "&About Slyy Writer")]);
    bar
}

fn child(class: &str, text: &str, style: u32, id: u16) -> H {
    control(app().window.get(), class, text, style, id, (0, 0, 0, 0), app().font.get())
}

fn create(window: H) {
    let a = app();
    a.window.set(window);
    a.dpi.set(unsafe { GetDpiForWindow(window) });
    a.font.set(ui_font(a.dpi.get(), false));
    // Names for screen readers: a control's name is the label before it.
    a.label.set(child("STATIC", "Brand", SS_CENTERIMAGE, 0));
    a.brands.set(child("COMBOBOX", "", CBS_DROPDOWNLIST | WS_VSCROLL | WS_TABSTOP, BRANDS));
    a.apply.set(child("BUTTON", "Apply branding", BS_AUTOCHECKBOX | WS_TABSTOP, APPLY));
    a.export.set(child("BUTTON", "Export PDF", BS_PUSHBUTTON | WS_TABSTOP, EXPORT));
    send(a.apply.get(), BM_SETCHECK, 1, 0);
    child("STATIC", "Markdown", 0, 0);
    let rich = ES_MULTILINE | ES_AUTOVSCROLL | ES_NOHIDESEL | ES_SAVESEL | WS_VSCROLL | WS_TABSTOP;
    let editor = child("RICHEDIT50W", "", rich | ES_WANTRETURN, 0);
    child("STATIC", "Preview", 0, 0);
    let preview = child("RICHEDIT50W", "", rich | ES_READONLY, 0);
    a.editor.set(editor);
    a.preview.set(preview);
    zoom_panes(unsafe { GetDpiForSystem() }, a.dpi.get());
    send(editor, EM_EXLIMITTEXT, 0, 0x7FFF_FFFE);
    send(editor, EM_SETEVENTMASK, 0, ENM_CHANGE as isize);
    send(editor, EM_SETOLECALLBACK, 0, &EDITOR_CALLBACK as *const &OleCallback as isize);
    // Tables and maths from pasted or dropped rich text stay out of the Markdown.
    send(editor, EM_SETEDITSTYLEEX, 0x44, 0x44);
    send(editor, EM_SETTYPOGRAPHYOPTIONS, 1, 1);
    send(preview, EM_EXLIMITTEXT, 0, 0x7FFF_FFFE);
    send(preview, EM_SETEVENTMASK, 0, ENM_LINK as isize);
    send(preview, EM_SETEDITSTYLE, 0x20000, 0x20000); // SES_HIDEGRIDLINES
    send(preview, EM_SETBKGNDCOLOR, 0, 0xFFFFFF);
    send(preview, EM_SETTYPOGRAPHYOPTIONS, 1, 1);
    editor_look();
    let mut tom: H = null_mut();
    send(editor, EM_GETOLEINTERFACE, 0, &mut tom as *mut H as isize);
    if !tom.is_null() {
        // IID_ITextDocument {8CC497C0-A1DF-11CE-8098-00AA0047BE5D}
        let iid = Guid(0x8CC497C0, 0xA1DF, 0x11CE, [0x80, 0x98, 0x00, 0xAA, 0x00, 0x47, 0xBE, 0x5D]);
        let mut doc: H = null_mut();
        unsafe {
            com::<unsafe extern "system" fn(H, *const Guid, *mut H) -> i32>(tom, 0)(tom, &iid, &mut doc);
            com::<unsafe extern "system" fn(H) -> u32>(tom, 2)(tom);
        }
        a.tom.set(doc);
    }
    unsafe {
        DragAcceptFiles(window, 1);
        SetTimer(window, RECOVERY_TIMER, 30_000, null_mut());
    }
    fill_brands();
    dress(window);
}

/// The editor's ground and its text as typed: Slyy's, or in a contrast theme the user's colours.
fn editor_look() {
    let ed = app().editor.get();
    send(ed, EM_SETBKGNDCOLOR, contrast() as usize, GROUND.now() as isize);
    let mut base = char_format();
    base.mask = CFM_ALL | CFM_BACKCOLOR;
    (base.effects, base.colour) = plain_text();
    base.height = 210; // 10.5 pt, the macOS editor's 14 px
    base.face[..8].copy_from_slice(&wide("Consolas")[..8]);
    send(ed, EM_SETCHARFORMAT, 0, &base as *const _ as isize); // SCF_DEFAULT
}

/// CHARFORMAT2's effects and colour for text without a mark.
fn plain_text() -> (u32, u32) {
    (CFE_AUTOBACKCOLOR | if contrast() { CFE_AUTOCOLOR } else { 0 }, INK.now())
}

/// Screen readers read a live line (a status) out when its text changes: UIA's LiveSetting, polite, set on the
/// control through oleacc's IAccPropServices. `on` false takes it off again, before the control goes.
pub fn live_region(control: H, on: bool) {
    #[repr(C)]
    struct Variant(u64, u64, u64); // VARIANT: the type (3, VT_I4), then the value
    const CLSID: Guid = Guid(0xb5f8350b, 0x0548, 0x48b1, [0xa6, 0xee, 0x88, 0xbd, 0x00, 0xb4, 0xa5, 0xe7]);
    const IID: Guid = Guid(0x6e26e776, 0x04f0, 0x495d, [0x80, 0xe4, 0x33, 0x30, 0x35, 0x2e, 0x31, 0x69]);
    const LIVE: Guid = Guid(0xc12bcd8e, 0x2a8e, 0x4950, [0x8a, 0xe7, 0x36, 0x25, 0x11, 0x1d, 0x58, 0xeb]);
    let mut p = null_mut();
    if unsafe { CoCreateInstance(&CLSID, null_mut(), 1, &IID, &mut p) } < 0 {
        return;
    }
    // SetHwndProp and ClearHwndProps, for the control itself (OBJID_CLIENT -4, CHILDID_SELF 0).
    unsafe {
        if on {
            let set: unsafe extern "system" fn(H, H, i32, i32, Guid, Variant) -> i32 = com(p, 6);
            set(p, control, -4, 0, LIVE, Variant(3, 1, 0));
        } else {
            let clear: unsafe extern "system" fn(H, H, i32, i32, *const Guid, i32) -> i32 = com(p, 9);
            clear(p, control, -4, 0, &LIVE, 1);
        }
        com::<unsafe extern "system" fn(H) -> u32>(p, 2)(p); // Release
    }
}

/// New text for a live line, which screen readers then read out (EVENT_OBJECT_LIVEREGIONCHANGED).
pub fn announce(control: H, text: &str) {
    set_text(control, text);
    unsafe { NotifyWinEvent(0x8019, control, -4, 0) };
}

/// A COM method: the `index`th entry of the object's vtable.
pub unsafe fn com<F: Copy>(object: H, index: usize) -> F {
    let table = *(object as *const *const usize);
    core::mem::transmute_copy(&*table.add(index))
}

pub fn char_format() -> CharFormat {
    let mut cf: CharFormat = unsafe { core::mem::zeroed() };
    cf.size = core::mem::size_of::<CharFormat>() as u32;
    cf
}

/// The system's UI font at `dpi`; a `heading`, a section's name, in it semibold at 11 px.
pub fn ui_font(dpi: u32, heading: bool) -> H {
    let mut lf = [0u8; 92];
    unsafe {
        SystemParametersInfoForDpi(0x1F, 92, lf.as_mut_ptr().cast(), 0, dpi); // SPI_GETICONTITLELOGFONT
        if heading {
            lf[0..4].copy_from_slice(&(-11 * dpi as i32 / 96).to_le_bytes()); // LOGFONTW.lfHeight
            lf[16..20].copy_from_slice(&600i32.to_le_bytes()); // lfWeight
        }
        CreateFontIndirectW(&lf)
    }
}

/// Where a window of this size opens: a little into the main window, and all of it on that window's screen, whose
/// size is its largest.
pub fn beside((width, height): (i32, i32), by: i32) -> (i32, i32, i32, i32) {
    let (main, work) = (rect(app().window.get(), GetWindowRect), work_area(app().window.get()));
    let (width, height) = (width.min(work.right - work.left), height.min(work.bottom - work.top));
    let x = (main.left + scale(by)).min(work.right - width).max(work.left);
    (x, (main.top + scale(by)).min(work.bottom - height).max(work.top), width, height)
}

/// The screen a window is on, without the taskbar.
pub fn work_area(w: H) -> Rect {
    let mut screen = MonitorInfo { size: 40, ..Default::default() };
    unsafe { GetMonitorInfoW(MonitorFromWindow(w, 2), &mut screen) }; // MONITOR_DEFAULTTONEAREST
    screen.work
}

/// The text of both panes from the scale `from` to the scale `to`. Their control draws at the scale of the first
/// screen, wherever the window is; its zoom makes up for that, times what the user zoomed with Ctrl and the wheel.
fn zoom_panes(from: u32, to: u32) {
    for pane in [app().editor.get(), app().preview.get()] {
        let (n, d) = match page::zoom(pane) {
            (_, 0) => (to, from),
            (n, d) => (n * to, d * from),
        };
        let common = (1..=n.min(d)).rev().find(|c| n % c == 0 && d % c == 0).unwrap_or(1);
        send(pane, EM_SETZOOM, (n / common) as usize, (d / common) as isize);
    }
}

/// Lays out the toolbar, the editor, the splitter and the preview.
fn layout() {
    let a = app();
    let rc = rect(a.window.get(), GetClientRect);
    let (width, height, bar, gap) = (rc.right, rc.bottom, scale(40), scale(6));
    let has_brands = a.store.borrow().usable().next().is_some();
    for w in [a.label.get(), a.brands.get(), a.apply.get()] {
        unsafe { ShowWindow(w, has_brands as i32 * 5) };
    }
    let place = |w: H, x: i32, y: i32, cx: i32, cy: i32| unsafe { MoveWindow(w, x, y, cx, cy, 1) };
    // On the bar's middle line. A drop-down list is as tall as its font makes it; its label and the box beside it
    // take its height, so their text lines up with the brand's name.
    let list = rect(a.brands.get(), GetWindowRect);
    let (cy, mid) = (list.bottom - list.top, bar / 2);
    place(a.label.get(), scale(10), mid - cy / 2, scale(44), cy);
    place(a.brands.get(), scale(56), mid - cy / 2, scale(200), scale(300));
    place(a.apply.get(), scale(268), mid - cy / 2, scale(140), cy);
    place(a.export.get(), width - scale(118), mid - cy / 2, scale(110), cy);
    let free = (width - gap).max(0);
    let left = ((free as f32 * a.ratio.get()) as i32)
        .clamp(scale(280).min(free), (free - scale(320)).max(scale(280)).min(free));
    place(a.editor.get(), 0, bar + 1, left, height - bar - 1);
    place(a.preview.get(), left + gap, bar + 1, width - left - gap, height - bar - 1);
    // As NSTextView on macOS: an inset of 8 and the text container's 5 beside the text, 10 above it.
    inset(a.editor.get(), 13, 10);
    inset(a.preview.get(), 36, 28);
    unsafe { InvalidateRect(a.window.get(), null(), 1) };
}

/// Keeps a pane's text away from its edges. The control enlarges this with the text, whose zoom has the difference
/// between the screens already (zoom_panes): it is in the first screen's scale.
fn inset(w: H, x: i32, y: i32) {
    let (rc, dpi) = (rect(w, GetClientRect), unsafe { GetDpiForSystem() } as i32);
    let (x, y) = (x * dpi / 96, y * dpi / 96);
    let r = Rect { left: x, top: y, right: (rc.right - x).max(x + 1), bottom: rc.bottom - y / 2 };
    send(w, EM_SETRECT, 0, &r as *const Rect as isize);
}

/// The splitter: the gap after the editor, scroll bar included (the editor starts at the window's left edge).
fn splitter() -> (i32, i32) {
    let r = rect(app().editor.get(), GetWindowRect);
    (r.right - r.left, r.right - r.left + scale(6))
}

fn on_splitter(lp: isize) -> bool {
    let (x, y) = ((lp & 0xFFFF) as i16 as i32, (lp >> 16 & 0xFFFF) as i16 as i32);
    let (from, to) = splitter();
    y > scale(40) && x >= from && x < to
}

/// The brand menu: the usable brands, this window's one selected.
pub fn fill_brands() {
    let a = app();
    let combo = a.brands.get();
    send(combo, CB_RESETCONTENT, 0, 0);
    let store = a.store.borrow();
    let picked = picked_id(&store);
    for (n, b) in store.usable().enumerate() {
        send(combo, CB_ADDSTRING, 0, wide(&b.name).as_ptr() as isize);
        if b.id == picked {
            send(combo, CB_SETCURSEL, n, 0);
        }
    }
    drop(store);
    layout();
}

/// This window's brand id, else the default's, falling back as the store does; "" when there is no brand.
fn picked_id(store: &BrandStore) -> String {
    let own = app().brand.borrow().clone();
    let id = if own.is_empty() { file::default_brand() } else { own };
    store.usable_brand(&id).map(|b| b.id.clone()).unwrap_or_default()
}

/// The brand the page uses: the picked one while branding is applied.
pub fn brand() -> Option<Brand> {
    let a = app();
    let store = a.store.borrow();
    if !a.branded.get() {
        return None;
    }
    let id = picked_id(&store);
    store.brand(&id).cloned()
}

/// brands.json again when it changed (another window may have saved it); true when it did.
pub fn load_brands() -> bool {
    let a = app();
    let path = file::data_file("brands.json");
    let stamp = file::stamp(&path);
    if stamp == a.store_stamp.get() {
        return false;
    }
    a.store_stamp.set(stamp);
    let text = file::read(&path).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    *a.store.borrow_mut() = BrandStore::parse(&text);
    true
}

/// brands.json again if another window saved it: the brand menu, the page and an open Settings follow.
pub fn reload_brands() {
    if load_brands() {
        fill_brands();
        changed_look();
        settings::listed();
    }
}

/// Writes brands.json (atomically) and shows the brands again.
pub fn save_brands() -> Result<(), String> {
    let a = app();
    let path = file::data_file("brands.json");
    let json = a.store.borrow().to_json();
    let result = file::write_atomic(&path, json.as_bytes()).map_err(error_text);
    a.store_stamp.set(file::stamp(&path));
    fill_brands();
    changed_look();
    result
}

/// The brand or its use changed: colours and page again.
pub fn changed_look() {
    recolour(true);
    page::render();
}

/// The text as the editor holds it (UTF-16, paragraphs ending in \r).
pub fn editor_text() -> Vec<u16> {
    let ed = app().editor.get();
    rich_text(ed, 0, unsafe { GetWindowTextLengthW(ed) } as usize)
}

/// The length of a RichEdit's text as ranges count it: a paragraph ends once, not as CR LF.
pub fn rich_length(w: H) -> usize {
    send(w, EM_GETTEXTLENGTHEX, [10u32, 1200].as_ptr() as usize, 0) as usize // GTL_PRECISE | GTL_NUMCHARS
}

/// Up to `n` characters of a RichEdit; `flags` 4 (GT_RAWTEXT) keeps the marks of table rows and cells.
pub fn rich_text(w: H, flags: u32, n: usize) -> Vec<u16> {
    let mut buf = alloc::vec![0u16; n + 1];
    let bytes = (buf.len() * 2) as u32;
    let get = GetText { bytes, flags, codepage: 1200, default_char: null(), used_default: null_mut() };
    let got = send(w, EM_GETTEXTEX, &get as *const GetText as usize, buf.as_mut_ptr() as isize) as usize;
    buf.truncate(got.min(n));
    buf
}

/// The document's Markdown, lines ending in \n.
pub fn markdown() -> String {
    markdown_of(&editor_text())
}

/// The editor's text as Markdown: paragraph ends and line breaks (U+000B, from Shift+Enter) as \n.
pub fn markdown_of(units: &[u16]) -> String {
    String::from_utf16_lossy(units).replace(['\r', '\u{b}'], "\n")
}

/// Replaces the editor's text, as plain text (a file starting with "{\rtf" stays text), without undo.
pub fn set_editor_text(text: &str) {
    let a = app();
    a.quiet.set(true);
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut state = (units.as_ptr() as *const u8, units.len() * 2);
    let mut stream = EditStream { cookie: &mut state as *mut _ as usize, error: 0, callback: stream_in };
    send(a.editor.get(), 0x449, 0x11, &mut stream as *mut EditStream as isize); // EM_STREAMIN, SF_TEXT | SF_UNICODE
    send(a.editor.get(), EM_SETSEL, 0, 0);
    a.quiet.set(false);
    recolour(true);
    page::render();
}

unsafe extern "system" fn stream_in(cookie: usize, buf: *mut u8, len: i32, done: *mut i32) -> u32 {
    let state = &mut *(cookie as *mut (*const u8, usize));
    let n = state.1.min(len as usize & !1);
    core::ptr::copy_nonoverlapping(state.0, buf, n);
    *state = (state.0.add(n), state.1 - n);
    *done = n as i32;
    0
}

/// The editor's colours for the Markdown marks: the brand's (toned to stay readable), else the system accent.
fn mark_colours() -> (u32, u32, u32) {
    let background = if contrast() { unsafe { GetSysColor(COLOR_WINDOW) } } else { GROUND.now() };
    let bg = (background as u8, (background >> 8) as u8, (background >> 16) as u8);
    let dark = 0.2126 * bg.0 as f32 + 0.7152 * bg.1 as f32 + 0.0722 * (bg.2 as f32) < 128.0;
    let accent = unsafe { GetSysColor(COLOR_HIGHLIGHT) };
    let accent = (accent as u8, (accent >> 8) as u8, (accent >> 16) as u8);
    let (primary, secondary) = match brand() {
        Some(b) => (rgb(&b.primary).unwrap_or(accent), rgb(&b.secondary).unwrap_or(accent)),
        None => (accent, accent),
    };
    let (p, s) = (readable(primary, dark), readable(secondary, dark));
    let mix = |c: u8, b: u8| (b as f32 * 0.88 + c as f32 * 0.12) as u32;
    let tint = mix(p.0, bg.0) | mix(p.1, bg.1) << 8 | mix(p.2, bg.2) << 16;
    (colorref(p), colorref(s), tint)
}

/// Colours the text again, `whole` or what changed (marks span lines, as code fences do), outside undo, keeping selection
/// and scroll. Setting 4,000 marks takes over half a second, so typing sets only those it changed.
pub fn recolour(whole: bool) {
    let a = app();
    let (ed, doc) = (a.editor.get(), a.tom.get());
    let text = editor_text();
    let found = marks(&text);
    let (length, old) = a.coloured.take();
    let untouched = if whole { (0, 0) } else { a.untouched.get() };
    let (start, end) = changed((length, &old), (text.len(), &found), untouched);
    a.untouched.set((usize::MAX, usize::MAX));
    let end = if end == text.len() { end + 1 } else { end }; // what is typed at the end takes the last mark's colours
    let (primary, secondary, tint) = mark_colours();
    a.quiet.set(true);
    // ITextDocument's Freeze (18) and Unfreeze (19), and Undo (22).
    let freeze = |index: usize| unsafe {
        if !doc.is_null() {
            com::<unsafe extern "system" fn(H, *mut i32) -> i32>(doc, index)(doc, &mut 0);
        }
    };
    let undo = |value: i32| unsafe {
        if !doc.is_null() {
            com::<unsafe extern "system" fn(H, i32, *mut i32) -> i32>(doc, 22)(doc, value, null_mut());
        }
    };
    freeze(18);
    undo(-9999995); // tomSuspend
    let (selection, mut scroll) = (selection(), [0i32; 2]);
    send(ed, EM_GETSCROLLPOS, 0, scroll.as_mut_ptr() as isize);
    let apply = |from: usize, to: usize, cf: &CharFormat| {
        let r = Range { min: from.max(start) as i32, max: to.min(end) as i32 };
        send(ed, EM_EXSETSEL, 0, &r as *const Range as isize);
        send(ed, EM_SETCHARFORMAT, 1, cf as *const CharFormat as isize); // SCF_SELECTION
    };
    let mut plain = char_format();
    plain.mask = 0x4000_0000 | 1 | CFM_BACKCOLOR; // CFM_COLOR | CFM_BOLD
    (plain.effects, plain.colour) = plain_text();
    apply(start, end, &plain);
    for &(from, to, mark) in found.iter().filter(|m| m.0 < end && m.1 > start) {
        let mut cf = char_format();
        cf.mask = 0x4000_0000 | 1;
        cf.colour = match mark {
            Mark::Heading | Mark::Quote | Mark::Code => primary,
            Mark::ListMarker | Mark::Emphasis | Mark::Link => secondary,
        };
        cf.effects = if matches!(mark, Mark::Heading | Mark::ListMarker) { CFE_BOLD } else { 0 };
        if mark == Mark::Code {
            cf.mask |= CFM_BACKCOLOR;
            cf.back = tint;
        }
        apply(from, to, &cf);
    }
    a.coloured.replace((text.len(), found));
    send(ed, EM_EXSETSEL, 0, &selection as *const Range as isize);
    send(ed, EM_SETSCROLLPOS, 0, scroll.as_ptr() as isize);
    undo(-9999994); // tomResume
    freeze(19);
    a.quiet.set(false);
}

/// "*Name - Slyy Writer" while there are unsaved changes.
pub fn update_title() {
    let a = app();
    let mark = if a.dirty.get() { "*" } else { "" };
    set_text(a.window.get(), &format!("{mark}{} - Slyy Writer", file::title()));
}

fn edit(command: u16) {
    let a = app();
    let focus = unsafe { GetFocus() };
    let target = if focus == a.preview.get() { focus } else { a.editor.get() };
    let message = match command {
        UNDO => WM_UNDO,
        REDO => EM_REDO,
        CUT => WM_CUT,
        COPY => WM_COPY,
        DELETE => WM_CLEAR,
        SELECT_ALL => {
            send(target, EM_SETSEL, 0, -1);
            return;
        }
        _ => {
            // Paste is plain text only: Markdown, not fonts, tables or pictures.
            send(a.editor.get(), EM_PASTESPECIAL, CF_UNICODETEXT, 0);
            return;
        }
    };
    if target == a.editor.get() || message == WM_COPY {
        send(target, message, 0, 0);
    }
}

/// F6 and Shift+F6: editor, preview, then the toolbar's controls.
fn cycle(forward: bool) {
    let a = app();
    let mut panes = alloc::vec![a.editor.get(), a.preview.get()];
    if a.store.borrow().usable().next().is_some() {
        panes.extend([a.brands.get(), a.apply.get()]);
    }
    panes.push(a.export.get());
    let now = panes.iter().position(|&w| w == unsafe { GetFocus() }).unwrap_or(0);
    let next = if forward { (now + 1) % panes.len() } else { (now + panes.len() - 1) % panes.len() };
    unsafe { SetFocus(panes[next]) };
}

fn command(id: u16, code: u32) {
    let a = app();
    match id {
        NEW => file::new_document(),
        NEW_WINDOW => file::spawn(""),
        OPEN => file::open(),
        SAVE => {
            file::save();
        }
        SAVE_AS => {
            file::save_as();
        }
        EXPORT => page::export(),
        SETTINGS => settings::show(),
        CLOSE => {
            send(a.window.get(), WM_CLOSE, 0, 0);
        }
        UNDO..=SELECT_ALL => edit(id),
        FIND | REPLACE => find::show(id == REPLACE),
        FIND_NEXT | FIND_PREVIOUS => find::next(id == FIND_NEXT),
        REVISE => assist::show(),
        ABOUT => {
            let about = format!(
                "Slyy Writer {VERSION} for Windows\n\nMarkdown with a branded preview and PDF export.\n\
                 AI revisions go through Slyy Haven only.\n\nCopyright (c) 2026 wapsol GmbH, MIT License."
            );
            ask(a.window.get(), &about, MB_OK | MB_ICONINFO);
        }
        NEXT_PANE | PREVIOUS_PANE => cycle(id == NEXT_PANE),
        BRANDS if code == CBN_SELCHANGE => {
            let n = send(a.brands.get(), CB_GETCURSEL, 0, 0);
            let id = a.store.borrow().usable().nth(n.max(0) as usize).map(|b| b.id.clone());
            if let Some(id) = id {
                // Picking a brand also makes it the default for new windows.
                file::set_default_brand(&id);
                *a.brand.borrow_mut() = id;
                changed_look();
            }
        }
        APPLY => {
            a.branded.set(send(a.apply.get(), BM_GETCHECK, 0, 0) == 1);
            changed_look();
        }
        0 if code == EN_CHANGE && !a.quiet.get() => {
            if !a.dirty.get() {
                a.dirty.set(true);
                update_title();
            }
            a.untouched.set((0, 0)); // more than this only if it was typed: message_loop
            file::touched();
            unsafe { SetTimer(a.window.get(), RENDER_TIMER, a.slow.get().max(150), null_mut()) };
        }
        _ => {}
    }
}

unsafe extern "system" fn window_proc(w: H, m: u32, wp: usize, lp: isize) -> isize {
    let a = app();
    match m {
        WM_CREATE => create(w),
        WM_SIZE => {
            layout();
            SetTimer(w, LAYOUT_TIMER, 150, null_mut());
        }
        WM_DPICHANGED => {
            let dpi = (wp & 0xFFFF) as u32;
            zoom_panes(a.dpi.replace(dpi), dpi);
            let old = a.font.replace(ui_font(a.dpi.get(), false));
            // Every label and button has the new font before the old one goes; the panes keep their own.
            for c in controls(w).filter(|c| ![a.editor.get(), a.preview.get()].contains(c)) {
                send(c, WM_SETFONT, a.font.get() as usize, 1);
            }
            DeleteObject(old);
            place(w, &*(lp as *const Rect));
            // Also when that place is as large as before, and Windows sends no WM_SIZE.
            layout();
            SetTimer(w, LAYOUT_TIMER, 150, null_mut());
        }
        WM_GETMINMAXINFO => {
            let info = lp as *mut [i32; 10];
            (*info)[6] = scale(640);
            (*info)[7] = scale(400);
        }
        WM_PAINT => {
            let mut ps = [0u8; 72];
            let dc = BeginPaint(w, &mut ps);
            let (rc, (from, to)) = (rect(w, GetClientRect), splitter());
            // Slyy's 1 px rules: under the toolbar, and down the middle of the splitter.
            let rule = if contrast() { GetSysColorBrush(COLOR_BTNFACE) } else { brush(dc, RULE) };
            let mid = (from + to) / 2;
            FillRect(dc, &Rect { left: 0, top: scale(40), right: rc.right, bottom: scale(40) + 1 }, rule);
            FillRect(dc, &Rect { left: mid, top: scale(40), right: mid + 1, bottom: rc.bottom }, rule);
            EndPaint(w, &ps);
        }
        WM_SETCURSOR if wp as H == w => {
            let mut p = [0i32; 2];
            GetCursorPos(&mut p);
            ScreenToClient(w, &mut p);
            if on_splitter((p[0] & 0xFFFF) as isize | ((p[1] & 0xFFFF) as isize) << 16) {
                SetCursor(LoadCursorW(null_mut(), 32644 as *const u16)); // IDC_SIZEWE
                return 1;
            }
            return DefWindowProcW(w, m, wp, lp);
        }
        WM_LBUTTONDOWN if on_splitter(lp) => {
            a.dragging.set(true);
            SetCapture(w);
        }
        WM_MOUSEMOVE if a.dragging.get() => {
            let (x, width) = ((lp & 0xFFFF) as i16 as f32, rect(w, GetClientRect).right);
            a.ratio.set((x / (width - scale(6)).max(1) as f32).clamp(0.05, 0.95));
            layout();
        }
        WM_LBUTTONUP if a.dragging.get() => {
            a.dragging.set(false);
            ReleaseCapture();
            page::render();
        }
        WM_LBUTTONDBLCLK if on_splitter(lp) => {
            a.ratio.set(0.5);
            layout();
            page::render();
        }
        WM_COMMAND => command((wp & 0xFFFF) as u16, (wp >> 16) as u32),
        WM_NOTIFY => {
            let hdr = core::ptr::read_unaligned(lp as *const NmHdr);
            if let Some(r) = draw_button(lp, hdr.from == a.export.get(), false, GROUND) {
                return r;
            }
            if hdr.code == EN_LINK {
                let link = core::ptr::read_unaligned(lp as *const EnLink);
                if link.msg == WM_LBUTTONUP {
                    page::follow(link.chrg);
                }
            }
        }
        WM_CONTEXTMENU if wp as H == a.editor.get() || wp as H == a.preview.get() => {
            let (mut x, mut y) = ((lp & 0xFFFF) as i16 as i32, (lp >> 16 & 0xFFFF) as i16 as i32);
            if lp == -1 {
                let r = rect(wp as H, GetWindowRect);
                (x, y) = (r.left + scale(20), r.top + scale(20));
            }
            SetFocus(wp as H);
            TrackPopupMenu(a.edit_menu.get(), 0, x, y, 0, w, null());
        }
        WM_TIMER if wp == RENDER_TIMER => {
            KillTimer(w, RENDER_TIMER);
            let start = GetTickCount64();
            file::compare_saved();
            recolour(false);
            page::render();
            a.slow.set((GetTickCount64() - start) as u32);
        }
        WM_TIMER if wp == RECOVERY_TIMER => file::keep(),
        WM_TIMER if wp == LAYOUT_TIMER => {
            KillTimer(w, LAYOUT_TIMER);
            page::relayout();
        }
        WM_ACTIVATE => {
            if wp & 0xFFFF != 0 {
                reload_brands();
            }
            if !keep_focus(w, wp) {
                return DefWindowProcW(w, m, wp, lp);
            }
        }
        WM_SETFOCUS => {
            SetFocus(a.editor.get());
        }
        WM_DROPFILES => {
            let mut buf = alloc::vec![0u16; file::LONGEST_PATH];
            DragQueryFileW(wp as H, 0, buf.as_mut_ptr(), buf.len() as u32);
            DragFinish(wp as H);
            file::show(&narrow(&buf));
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
            return colours(wp as H, if lp as H == a.label.get() { MUTED } else { INK }, GROUND)
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => return colours(wp as H, INK, FIELD),
        WM_ERASEBKGND => return erase(w, wp as H, GROUND),
        WM_DRAW_MENU | WM_DRAW_MENU_ITEM => {
            return menu_bar(w, m, lp).unwrap_or_else(|| DefWindowProcW(w, m, wp, lp));
        }
        WM_NCPAINT | WM_NCACTIVATE => {
            let r = DefWindowProcW(w, m, wp, lp);
            menu_line(w);
            return r;
        }
        // Light, dark or a contrast theme: every open window follows.
        WM_SETTINGCHANGE => {
            if look::follow() {
                [w, settings::window(), assist::window()].into_iter().filter(|w| !w.is_null()).for_each(dress);
            }
            editor_look();
            recolour(true);
        }
        WM_PICTURE => net::arrived(*Box::from_raw(lp as *mut (String, Option<Vec<u8>>))),
        WM_CLOSE => {
            if file::confirm_discard() {
                DestroyWindow(w);
            }
        }
        WM_QUERYENDSESSION => {
            file::keep();
            return 1;
        }
        WM_DESTROY => {
            file::finish();
            PostQuitMessage(0);
        }
        _ if find::is_message(m) => find::pressed(),
        _ => return DefWindowProcW(w, m, wp, lp),
    }
    0
}

/// The editor's IRichEditOleCallback, an object that lives as long as the program. Without it the editor takes a
/// dropped file and inserts nothing, so the file never reaches WM_DROPFILES.
#[repr(C)]
struct OleCallback {
    query_interface: unsafe extern "system" fn(H, *const Guid, *mut H) -> i32,
    add_ref: unsafe extern "system" fn(H) -> u32,
    release: unsafe extern "system" fn(H) -> u32,
    get_new_storage: unsafe extern "system" fn(H, *mut H) -> i32,
    get_in_place_context: unsafe extern "system" fn(H, *mut H, *mut H, H) -> i32,
    show_container_ui: unsafe extern "system" fn(H, i32) -> i32,
    query_insert_object: unsafe extern "system" fn(H, *mut Guid, H, i32) -> i32,
    delete_object: unsafe extern "system" fn(H, H) -> i32,
    query_accept_data: unsafe extern "system" fn(H, H, *mut u16, u32, i32, H) -> i32,
    context_sensitive_help: unsafe extern "system" fn(H, i32) -> i32,
    get_clipboard_data: unsafe extern "system" fn(H, *mut Range, u32, *mut H) -> i32,
    get_drag_drop_effect: unsafe extern "system" fn(H, i32, u32, *mut u32) -> i32,
    get_context_menu: unsafe extern "system" fn(H, u16, H, *mut Range, *mut H) -> i32,
}

static OLE_CALLBACK: OleCallback = OleCallback {
    query_interface,
    add_ref: one,
    release: one,
    get_new_storage: not_implemented,
    get_in_place_context: not_implemented3,
    show_container_ui: not_implemented,
    query_insert_object: not_implemented3,
    delete_object: not_implemented,
    query_accept_data,
    context_sensitive_help: not_implemented,
    get_clipboard_data: not_implemented3,
    get_drag_drop_effect: not_implemented3,
    get_context_menu: context_menu,
};

/// The object itself: a pointer to its methods.
static EDITOR_CALLBACK: &OleCallback = &OLE_CALLBACK;

unsafe extern "system" fn query_interface(this: H, iid: *const Guid, out: *mut H) -> i32 {
    // IUnknown {00000000-0000-0000-C000-000000000046} or IRichEditOleCallback {00020D03-0000-0000-C000-000000000046}
    let known = matches!(*iid, Guid(0 | 0x20D03, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]));
    let (object, result) = if known { (this, 0) } else { (null_mut(), E_NOINTERFACE) };
    *out = object;
    result
}

unsafe extern "system" fn one(_: H) -> u32 {
    1
}

unsafe extern "system" fn not_implemented<A>(_: H, _: A) -> i32 {
    E_NOTIMPL
}

unsafe extern "system" fn not_implemented3<A, B, C>(_: H, _: A, _: B, _: C) -> i32 {
    E_NOTIMPL
}

/// A right-click asks this rather than sending the window WM_CONTEXTMENU, so send it: the editor keeps its menu. The
/// menu opens where the mouse or touch was, and from the keyboard (-1) by the editor, as before.
unsafe extern "system" fn context_menu(_: H, kind: u16, _: H, _: *mut Range, _: *mut H) -> i32 {
    const GCM_TOUCHMENU_OR_MOUSEMENU: u16 = 0x4000 | 0x2000;
    let a = app();
    let at = if kind & GCM_TOUCHMENU_OR_MOUSEMENU != 0 { GetMessagePos() as isize } else { -1 };
    send(a.window.get(), WM_CONTEXTMENU, a.editor.get() as usize, at);
    E_NOTIMPL
}

/// A file dropped on the editor is refused, so nothing is inserted and the window gets WM_DROPFILES, as for a drop
/// anywhere else on it; a file still being dragged over is accepted. Anything else comes in as plain text, as a
/// paste does (and as on macOS): not fonts, sizes or line breaks of rich text.
unsafe extern "system" fn query_accept_data(_: H, data: H, cf: *mut u16, reco: u32, really: i32, _: H) -> i32 {
    const RECO_DROP: u32 = 1;
    let mut format = FormatEtc { format: CF_HDROP, device: null_mut(), aspect: 1, index: -1, medium: 1 };
    let query_get_data = com::<unsafe extern "system" fn(H, *mut FormatEtc) -> i32>(data, 5);
    if query_get_data(data, &mut format) != 0 {
        if !cf.is_null() {
            *cf = CF_UNICODETEXT as u16;
        }
        0
    } else if reco == RECO_DROP && really != 0 {
        E_FAIL
    } else {
        0
    }
}
