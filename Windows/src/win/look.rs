//! How Writer looks: Slyy's colours in light and dark, the user's own in a contrast theme, and the buttons. Windows
//! draws everything else; `dress` tells it which of the two to draw.

use super::sys::*;
use core::sync::atomic::{AtomicBool, Ordering};

/// A colour (a COLORREF) in light windows and in dark ones.
#[derive(Clone, Copy)]
pub struct Tone(u32, u32);

// Light as Slyy Shot for Windows has them (Brand.cs, from slyy.ai's tokens), dark on Windows' own dark grey.
pub const GROUND: Tone = Tone(0xFFFFFF, 0x202020); // a window
pub const FIELD: Tone = Tone(0xFFFFFF, 0x2D2D2D); // what is typed in or pressed
pub const PAPER: Tone = Tone(0xF2F4F4, 0x202020); // #F4F4F2
pub const INK: Tone = Tone(0x0A0A0A, 0xF3F3F3);
pub const MUTED: Tone = Tone(0x5C5C5C, 0xC5C5C5); // secondary text, 6.7:1 on white, 9.4:1 on dark
const LINE: Tone = Tone(0xA3A3A3, 0x7A7A7A); // a control's edge
pub const RULE: Tone = Tone(0xE2E2E2, 0x3D3D3D); // a divider
pub const ACCENT: Tone = Tone(0xFF3B2B, 0xFF6153); // #2B3BFF and #5361FF, for action and selection only
const PRESSED: Tone = Tone(0xD02E1F, 0xE04D3F); // #1F2ED0 and #3F4DE0
pub const DANGER: Tone = Tone(0x1B26C0, 0x808AFF); // #C0261B and #FF8A80, errors and Delete
const WHITE: Tone = Tone(0xFFFFFF, 0xFFFFFF); // on ACCENT

/// Whether windows are dark now, as `follow` last found it.
static DARK: AtomicBool = AtomicBool::new(false);

impl Tone {
    pub fn now(self) -> u32 {
        if dark() {
            self.1
        } else {
            self.0
        }
    }
}

pub fn dark() -> bool {
    DARK.load(Ordering::Relaxed)
}

/// Looks up whether the user wants apps dark (never in a contrast theme); true when that changed. Windows' own menus
/// and file dialogs follow what SetPreferredAppMode says: uxtheme's 135th function, which has no name. Before Windows 10
/// 1903 that number was another function's; there they stay light.
pub fn follow() -> bool {
    const PERSONAL: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize";
    let now = !contrast() && super::file::number(PERSONAL, "AppsUseLightTheme") == Some(0);
    unsafe {
        let theme = LoadLibraryExW(wide("uxtheme.dll").as_ptr(), null_mut(), 0x800); // only from System32
        let mode = GetProcAddress(theme, core::ptr::without_provenance(135));
        if !mode.is_null() && build() >= 18362 {
            let set: unsafe extern "system" fn(i32) -> i32 = core::mem::transmute(mode);
            set(if now { 2 } else { 3 }); // ForceDark, ForceLight
        }
    }
    DARK.swap(now, Ordering::Relaxed) != now
}

/// The build number of this Windows.
fn build() -> u32 {
    let mut version = OsVersion { size: size_of::<OsVersion>() as u32, ..unsafe { core::mem::zeroed() } };
    unsafe { RtlGetVersion(&mut version) };
    version.build
}

/// A window's title bar, controls and scroll bars, light or dark, all drawn again.
pub fn dress(w: H) {
    unsafe {
        DwmSetWindowAttribute(w, 20, &(dark() as i32), 4); // DWMWA_USE_IMMERSIVE_DARK_MODE
        let mut c = GetWindow(w, 5); // GW_CHILD
        while !c.is_null() {
            let mut class = [0u16; 32];
            GetClassNameW(c, class.as_mut_ptr(), 32);
            let (class, style) = (narrow(&class), GetWindowLongPtrW(c, GWL_STYLE) as u32);
            // A list drops WS_VSCROLL while all of it shows.
            let scrolls = class == "ListBox" || class == "Edit" && style & WS_VSCROLL != 0;
            let field = !scrolls && (class == "Edit" || class == "ComboBox");
            let theme = wide(if field { "DarkMode_CFD" } else { "DarkMode_Explorer" });
            SetWindowTheme(c, if dark() { theme.as_ptr() } else { null() }, null());
            // Of a box with a scroll bar Windows darkens the bar or the edge, not both: a plain edge in the dark.
            if scrolls {
                let (style, edge) =
                    if dark() { (style | WS_BORDER, 0) } else { (style & !WS_BORDER, WS_EX_CLIENTEDGE) };
                SetWindowLongPtrW(c, GWL_STYLE, style as isize);
                SetWindowLongPtrW(c, GWL_EXSTYLE, edge as isize);
                SetWindowPos(c, null_mut(), 0, 0, 0, 0, 0x37); // NOSIZE, NOMOVE, NOZORDER, NOACTIVATE, FRAMECHANGED
            }
            c = GetWindow(c, 2); // GW_HWNDNEXT
        }
        RedrawWindow(w, null(), null_mut(), 0x485); // RDW_INVALIDATE | ERASE | ALLCHILDREN | FRAME
    }
}

/// WM_ERASEBKGND: the window filled with `back`, or in a contrast theme with the user's colour.
pub fn erase(w: H, dc: H, back: Tone) -> isize {
    let back = if contrast() { unsafe { GetSysColorBrush(COLOR_WINDOW) } } else { brush(dc, back) };
    unsafe { FillRect(dc, &rect(w, GetClientRect), back) };
    1
}

/// The menu bar of a dark window. Windows draws none itself, but asks the window with two messages it does not
/// document (WM_UAHDRAWMENU, WM_UAHDRAWMENUITEM). None: Windows draws the bar.
pub fn menu_bar(w: H, m: u32, lp: isize) -> Option<isize> {
    #[repr(C)]
    struct Bar {
        menu: H,
        dc: H,
        flags: u32,
    }
    #[repr(C)]
    struct Item {
        kind: [u32; 4],
        state: u32,
        window: H,
        dc: H,
        rc: Rect,
        data: usize,
        bar: Bar,
        at: u32,
    }
    const _: () = assert!(size_of::<Item>() == 96); // DRAWITEMSTRUCT, then the bar and the item's place in it
    if !dark() {
        return None;
    }
    if m == WM_DRAW_MENU {
        let (bar, mut info, at) =
            (lp as *const Bar, MenuBarInfo { size: 48, ..Default::default() }, rect(w, GetWindowRect));
        unsafe {
            GetMenuBarInfo(w, -3, 0, &mut info); // OBJID_MENU
            let r = info.bar;
            let r = Rect {
                left: r.left - at.left,
                top: r.top - at.top,
                right: r.right - at.left,
                bottom: r.bottom - at.top,
            };
            FillRect((*bar).dc, &r, brush((*bar).dc, GROUND));
        }
        return Some(0);
    }
    let item = unsafe { &mut *(lp as *mut Item) };
    let mut text = [0u16; 64];
    // ODS_GRAYED, ODS_DISABLED or ODS_INACTIVE; ODS_SELECTED or ODS_HOTLIGHT; ODS_NOACCEL
    let (off, hot, plain) = (item.state & 0x86 != 0, item.state & 0x41 != 0, item.state & 0x100 != 0);
    unsafe {
        let n = GetMenuStringW(item.bar.menu, item.at, text.as_mut_ptr(), 64, 0x400); // MF_BYPOSITION
        FillRect(item.dc, &item.rc, brush(item.dc, if hot { RULE } else { GROUND }));
        SetBkMode(item.dc, 1); // TRANSPARENT
        SetTextColor(item.dc, if off { MUTED } else { INK }.now());
        // DT_CENTER | DT_VCENTER | DT_SINGLELINE, DT_HIDEPREFIX until the keyboard is used
        DrawTextW(item.dc, text.as_ptr(), n, &mut item.rc, 0x25 | if plain { 0x10_0000 } else { 0 });
    }
    Some(0)
}

/// Windows' light line between the menu bar and a dark window, painted over after WM_NCPAINT and WM_NCACTIVATE.
pub fn menu_line(w: H) {
    if dark() {
        let (outer, mut inner) = (rect(w, GetWindowRect), [0, 0]);
        unsafe {
            ScreenToClient(w, &mut inner);
            let (left, top) = (-inner[0] - outer.left, -inner[1] - outer.top);
            let line = Rect { left, top: top - 1, right: left + rect(w, GetClientRect).right, bottom: top };
            let dc = GetWindowDC(w);
            FillRect(dc, &line, brush(dc, GROUND));
            ReleaseDC(w, dc);
        }
    }
}

/// True in a contrast theme, where every colour is the user's and Windows draws the controls.
pub fn contrast() -> bool {
    let mut hc = [16u32, 0, 0, 0]; // HIGHCONTRASTW: cbSize, dwFlags, then a pointer
    unsafe { SystemParametersInfoW(0x42, 16, hc.as_mut_ptr().cast(), 0) }; // SPI_GETHIGHCONTRAST
    hc[1] & 1 != 0 || test("WRITER_TEST_CONTRAST").is_some() // HCF_HIGHCONTRASTON
}

/// The DC brush in `colour`, for filling on `dc`.
pub fn brush(dc: H, colour: Tone) -> H {
    unsafe {
        SetDCBrushColor(dc, colour.now());
        GetStockObject(18) // DC_BRUSH
    }
}

/// The WM_CTLCOLOR messages: a control in `text` on `back`, or in a contrast theme the user's colours.
pub fn colours(dc: H, text: Tone, back: Tone) -> isize {
    unsafe {
        if contrast() {
            SetTextColor(dc, GetSysColor(COLOR_WINDOWTEXT));
            SetBkColor(dc, GetSysColor(COLOR_WINDOW));
            return GetSysColorBrush(COLOR_WINDOW) as isize;
        }
        SetTextColor(dc, text.now());
        SetBkColor(dc, back.now());
        brush(dc, back) as isize
    }
}

#[repr(C)]
struct CustomDraw {
    hdr: NmHdr,
    stage: u32,
    dc: H,
    rc: Rect,
    _item: usize,
    state: u32,
}
const _: () = assert!(size_of::<CustomDraw>() == 72); // NMCUSTOMDRAW up to uItemState

/// WM_NOTIFY: draws a button as Slyy's apps do (NM_CUSTOMDRAW), and None for any other notification. Square, the
/// window's one `primary` button filled blue, the others white in a grey edge (`danger` red), a check box a square
/// that fills blue. The button stays Windows', for keys and screen readers; in a contrast theme Windows draws it.
pub fn draw_button(lp: isize, primary: bool, danger: bool, back: Tone) -> Option<isize> {
    if unsafe { core::ptr::read_unaligned(lp as *const NmHdr) }.code != 0xFFFF_FFF4 {
        return None; // NM_CUSTOMDRAW; other notifications' structures can be smaller than NMCUSTOMDRAW
    }
    let cd = unsafe { core::ptr::read_unaligned(lp as *const CustomDraw) };
    if cd.stage != 1 || contrast() {
        return Some(0); // CDDS_PREPAINT; CDRF_DODEFAULT
    }
    let (dc, w, s, mut r) = (cd.dc, cd.hdr.from, cd.state, cd.rc);
    // CDIS_SELECTED, CDIS_DISABLED, CDIS_FOCUS, CDIS_HOT
    let (pressed, off, focus, hot) = (s & 1 != 0, s & 4 != 0, s & 0x10 != 0, s & 0x40 != 0);
    let px = |n: i32| n * unsafe { GetDpiForWindow(w) } as i32 / 96;
    let inset = |r: Rect, n: i32| Rect { left: r.left + n, top: r.top + n, right: r.right - n, bottom: r.bottom - n };
    let fill = |r: &Rect, c: Tone| unsafe { FillRect(dc, r, brush(dc, c)) };
    let frame = |r: Rect, c: Tone, n: i32| {
        for i in 0..n {
            unsafe { FrameRect(dc, &inset(r, i), brush(dc, c)) };
        }
    };
    let mut text = [0u16; 128];
    let n = unsafe { GetWindowTextW(w, text.as_mut_ptr(), 128) };
    let font = send(w, WM_GETFONT, 0, 0) as H;
    let mut lf = [0u8; 92];
    unsafe { GetObjectW(font, 92, lf.as_mut_ptr().cast()) };
    lf[16..20].copy_from_slice(&if primary { 600i32 } else { 400 }.to_le_bytes()); // lfWeight
    let font = unsafe { CreateFontIndirectW(&lf) };
    let old = unsafe { SelectObject(dc, font) };
    // DT_SINGLELINE | DT_VCENTER, DT_HIDEPREFIX until the keyboard is used (CDIS_SHOWKEYBOARDCUES)
    let flags = 0x24 | if s & 0x200 == 0 { 0x10_0000 } else { 0 };
    let check = unsafe { GetWindowLongPtrW(w, GWL_STYLE) } & 0xE == 2; // BS_CHECKBOX, BS_AUTOCHECKBOX
    let ink = if check {
        fill(&r, back);
        let (side, on) = (px(14), send(w, BM_GETCHECK, 0, 0) == 1);
        let top = (r.top + r.bottom - side) / 2;
        let tick = Rect { left: r.left + px(1), top, right: r.left + px(1) + side, bottom: top + side };
        if on {
            fill(&tick, if off { LINE } else { ACCENT });
            let at = |x: i32, y: i32| [tick.left + side * x / 100, tick.top + side * y / 100];
            unsafe {
                let pen = CreatePen(0, px(2), WHITE.now());
                let before = SelectObject(dc, pen);
                Polyline(dc, [at(22, 52), at(42, 72), at(78, 30)].as_ptr(), 3);
                DeleteObject(SelectObject(dc, before));
            }
        } else {
            fill(&tick, FIELD);
            frame(
                tick,
                if off {
                    RULE
                } else if hot {
                    INK
                } else {
                    MUTED // 6.7:1 on white, where a control's edge needs 3:1
                },
                1,
            );
        }
        r.left = tick.right + px(7);
        if focus {
            let mut f = r;
            unsafe { DrawTextW(dc, text.as_ptr(), n, &mut f, flags | 0x400) }; // DT_CALCRECT
            unsafe { DrawFocusRect(dc, &Rect { left: f.left - px(2), right: f.right + px(2), ..f }) };
        }
        if off {
            LINE
        } else {
            INK
        }
    } else if primary && !off {
        // Slyy Shot's: #1F2ED0 while pressed, no hover; with the focus, a white ring inside.
        fill(&r, if pressed { PRESSED } else { ACCENT });
        if focus {
            frame(inset(r, px(2)), WHITE, px(2));
        }
        WHITE
    } else {
        // Slyy Mailr's outline button: white, #F4F4F2 while pressed, red for Delete; the edge ink when hovered, as
        // Windows buttons show the pointer. Switched off, all grey.
        fill(&r, if pressed && !off { PAPER } else { FIELD });
        let edge = if off {
            RULE
        } else if focus {
            ACCENT
        } else if hot {
            INK
        } else if danger {
            DANGER
        } else {
            LINE
        };
        frame(r, edge, if focus && !off { px(2) } else { 1 });
        if off {
            LINE
        } else if danger {
            DANGER
        } else {
            INK
        }
    };
    unsafe {
        SetBkMode(dc, 1); // TRANSPARENT
        SetTextColor(dc, ink.now());
        DrawTextW(dc, text.as_ptr(), n, &mut r, flags | if check { 0 } else { 1 }); // DT_CENTER
        DeleteObject(SelectObject(dc, old));
    }
    Some(4) // CDRF_SKIPDEFAULT
}
