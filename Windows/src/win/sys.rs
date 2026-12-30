//! The Win32 functions, structures and constants the app uses, declared by hand (no bindings crate), and the few
//! helpers every module needs: UTF-16 strings, messages to controls, message boxes.

#![allow(non_snake_case, clippy::upper_case_acronyms)]

use alloc::{string::String, vec::Vec};
use core::ffi::c_void;
pub use core::ptr::{null, null_mut};

pub type H = *mut c_void;
pub type Proc = unsafe extern "system" fn(H, u32, usize, isize) -> isize;

#[repr(C)]
pub struct WndClass {
    pub style: u32,
    pub proc_: Proc,
    pub extra: [i32; 2],
    pub instance: H,
    pub icon: H,
    pub cursor: H,
    pub brush: H,
    pub menu: *const u16,
    pub name: *const u16,
}

#[repr(C)]
pub struct Msg {
    pub hwnd: H,
    pub message: u32,
    pub wp: usize,
    pub lp: isize,
    pub time: u32,
    pub pt: [i32; 2],
    pub private: u32,
}

#[repr(C)]
pub struct Accel {
    pub virt: u8,
    pub key: u16,
    pub cmd: u16,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[repr(C)]
#[derive(Default)]
pub struct MonitorInfo {
    pub size: u32,
    pub monitor: Rect,
    pub work: Rect,
    pub flags: u32,
}

#[repr(C)]
#[derive(Default)]
pub struct ScrollInfo {
    pub size: u32,
    pub mask: u32,
    pub min: i32,
    pub max: i32,
    pub page: u32,
    pub pos: i32,
    pub track: i32,
}

#[repr(C)]
pub struct CharFormat {
    pub size: u32,
    pub mask: u32,
    pub effects: u32,
    pub height: i32,
    pub offset: i32,
    pub colour: u32,
    pub charset: u8,
    pub pitch: u8,
    pub face: [u16; 32],
    pub weight: u16,
    pub spacing: i16,
    pub back: u32,
    pub lcid: u32,
    pub cookie: u32,
    pub style: i16,
    pub kerning: u16,
    pub underline: u8,
    pub animation: u8,
    pub author: u8,
    pub underline_colour: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Range {
    pub min: i32,
    pub max: i32,
}

// richedit.h packs its structures to 4 bytes: on x64 a pointer after a 32-bit field is not 8-aligned.

#[repr(C, packed(4))]
pub struct GetText {
    pub bytes: u32,
    pub flags: u32,
    pub codepage: u32,
    pub default_char: *const u8,
    pub used_default: *mut i32,
}

#[repr(C)]
pub struct FormatRange {
    pub dc: H,
    pub target: H,
    pub rc: Rect,
    pub page: Rect,
    pub chrg: Range,
}

#[repr(C)]
pub struct NmHdr {
    pub from: H,
    pub id: usize,
    pub code: u32,
}

#[repr(C, packed(4))]
pub struct EnLink {
    pub hdr: NmHdr,
    pub msg: u32,
    pub wp: usize,
    pub lp: isize,
    pub chrg: Range,
}

#[repr(C, packed(4))]
pub struct EditStream {
    pub cookie: usize,
    pub error: u32,
    pub callback: unsafe extern "system" fn(usize, *mut u8, i32, *mut i32) -> u32,
}

/// FORMATETC: which form of a dragged or copied thing is wanted.
#[repr(C)]
pub struct FormatEtc {
    pub format: u16,
    pub device: H,
    pub aspect: u32,
    pub index: i32,
    pub medium: u32,
}

const _: () = assert!(size_of::<CharFormat>() == 116 && size_of::<GetText>() == 28);
const _: () = assert!(size_of::<EnLink>() == 52 && size_of::<EditStream>() == 20 && size_of::<DocInfo>() == 40);
const _: () = assert!(size_of::<FormatEtc>() == 32);

#[repr(C)]
pub struct TextRange {
    pub chrg: Range,
    pub text: *mut u16,
}

#[repr(C)]
pub struct OpenFile {
    pub size: u32,
    pub owner: H,
    pub instance: H,
    pub filter: *const u16,
    pub custom: *mut u16,
    pub max_custom: u32,
    pub filter_index: u32,
    pub file: *mut u16,
    pub max_file: u32,
    pub title: *mut u16,
    pub max_title: u32,
    pub dir: *const u16,
    pub caption: *const u16,
    pub flags: u32,
    pub offset: u16,
    pub ext_offset: u16,
    pub def_ext: *const u16,
    pub data: isize,
    pub hook: H,
    pub template: *const u16,
    pub reserved: H,
    pub reserved2: u32,
    pub flags_ex: u32,
}

#[repr(C)]
pub struct DocInfo {
    pub size: i32,
    pub name: *const u16,
    pub output: *const u16,
    pub datatype: *const u16,
    pub kind: u32,
}

#[repr(C)]
pub struct Guid(pub u32, pub u16, pub u16, pub [u8; 8]);

#[repr(C)]
pub struct BitmapData {
    pub width: u32,
    pub height: u32,
    pub stride: i32,
    pub format: i32,
    pub scan0: *mut u8,
    pub reserved: usize,
}

#[repr(C)]
pub struct BitmapInfoHeader {
    pub size: u32,
    pub width: i32,
    pub height: i32,
    pub planes: u16,
    pub bits: u16,
    pub compression: u32,
    pub image_size: u32,
    pub x_per_metre: i32,
    pub y_per_metre: i32,
    pub colours_used: u32,
    pub colours_important: u32,
}

#[link(name = "kernel32")]
extern "system" {
    pub fn GetProcessHeap() -> H;
    pub fn HeapAlloc(heap: H, flags: u32, size: usize) -> *mut u8;
    pub fn HeapReAlloc(heap: H, flags: u32, p: *mut u8, size: usize) -> *mut u8;
    pub fn HeapFree(heap: H, flags: u32, p: *mut u8) -> i32;
    pub fn ExitProcess(code: u32) -> !;
    pub fn GetModuleHandleW(name: *const u16) -> H;
    pub fn GetModuleFileNameW(module: H, buf: *mut u16, len: u32) -> u32;
    pub fn LoadLibraryExW(name: *const u16, file: H, flags: u32) -> H;
    pub fn SetDefaultDllDirectories(flags: u32) -> i32;
    pub fn GetCommandLineW() -> *const u16;
    pub fn GetLastError() -> u32;
    pub fn lstrlenW(s: *const u16) -> i32;
    pub fn GetCurrentProcessId() -> u32;
    pub fn GetCurrentProcess() -> H;
    pub fn GetTickCount64() -> u64;
    pub fn Sleep(ms: u32);
    pub fn CreateThread(sa: H, stack: usize, start: unsafe extern "system" fn(H) -> u32, p: H, f: u32, id: H) -> H;
    pub fn CreateFileW(name: *const u16, access: u32, share: u32, sa: H, disp: u32, flags: u32, tpl: H) -> H;
    pub fn ReadFile(h: H, buf: *mut u8, len: u32, done: *mut u32, ov: H) -> i32;
    pub fn WriteFile(h: H, buf: *const u8, len: u32, done: *mut u32, ov: H) -> i32;
    pub fn FlushFileBuffers(h: H) -> i32;
    pub fn GetFileSizeEx(h: H, size: *mut i64) -> i32;
    pub fn CloseHandle(h: H) -> i32;
    pub fn GetFileAttributesExW(name: *const u16, level: u32, data: *mut [u32; 9]) -> i32;
    pub fn GetFullPathNameW(name: *const u16, len: u32, buf: *mut u16, file: *mut *mut u16) -> u32;
    pub fn DeleteFileW(name: *const u16) -> i32;
    pub fn MoveFileExW(from: *const u16, to: *const u16, flags: u32) -> i32;
    pub fn ReplaceFileW(to: *const u16, from: *const u16, backup: *const u16, flags: u32, a: H, b: H) -> i32;
    pub fn CreateDirectoryW(name: *const u16, sa: H) -> i32;
    pub fn FindFirstFileW(pattern: *const u16, data: *mut [u16; 296]) -> H;
    pub fn FindNextFileW(h: H, data: *mut [u16; 296]) -> i32;
    pub fn FindClose(h: H) -> i32;
    pub fn MultiByteToWideChar(cp: u32, flags: u32, s: *const u8, n: i32, out: *mut u16, len: i32) -> i32;
    pub fn FormatMessageW(flags: u32, src: H, id: u32, lang: u32, buf: *mut u16, len: u32, args: H) -> u32;
    pub fn GetEnvironmentVariableW(name: *const u16, buf: *mut u16, len: u32) -> u32;
    pub fn PeekNamedPipe(h: H, buf: H, len: u32, read: *mut u32, avail: *mut u32, left: *mut u32) -> i32;
    pub fn GetNamedPipeServerProcessId(h: H, pid: *mut u32) -> i32;
    pub fn OpenProcess(access: u32, inherit: i32, pid: u32) -> H;
    pub fn LocalFree(p: H) -> H;
}

#[link(name = "user32")]
extern "system" {
    pub fn RegisterClassW(c: *const WndClass) -> u16;
    pub fn CreateWindowExW(
        ex: u32,
        class: *const u16,
        title: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: H,
        menu: H,
        instance: H,
        param: H,
    ) -> H;
    pub fn DefWindowProcW(w: H, m: u32, wp: usize, lp: isize) -> isize;
    pub fn GetMessageW(m: *mut Msg, w: H, a: u32, b: u32) -> i32;
    pub fn PeekMessageW(m: *mut Msg, w: H, a: u32, b: u32, remove: u32) -> i32;
    pub fn TranslateMessage(m: *const Msg) -> i32;
    pub fn DispatchMessageW(m: *const Msg) -> isize;
    pub fn TranslateAcceleratorW(w: H, a: H, m: *const Msg) -> i32;
    pub fn IsDialogMessageW(w: H, m: *const Msg) -> i32;
    pub fn GetNextDlgTabItem(dialog: H, control: H, previous: i32) -> H;
    pub fn GetKeyState(key: i32) -> i16;
    pub fn CreateAcceleratorTableW(a: *const Accel, n: i32) -> H;
    pub fn PostQuitMessage(code: i32);
    pub fn PostMessageW(w: H, m: u32, wp: usize, lp: isize) -> i32;
    pub fn SendMessageW(w: H, m: u32, wp: usize, lp: isize) -> isize;
    pub fn MoveWindow(w: H, x: i32, y: i32, cx: i32, cy: i32, repaint: i32) -> i32;
    pub fn SetWindowPos(w: H, after: H, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> i32;
    pub fn ShowWindow(w: H, cmd: i32) -> i32;
    pub fn DestroyWindow(w: H) -> i32;
    pub fn EnableWindow(w: H, on: i32) -> i32;
    pub fn SetWindowTextW(w: H, t: *const u16) -> i32;
    pub fn GetWindowTextW(w: H, t: *mut u16, n: i32) -> i32;
    pub fn GetWindowTextLengthW(w: H) -> i32;
    pub fn GetClientRect(w: H, r: *mut Rect) -> i32;
    pub fn GetWindowRect(w: H, r: *mut Rect) -> i32;
    pub fn InvalidateRect(w: H, r: *const Rect, erase: i32) -> i32;
    pub fn SetFocus(w: H) -> H;
    pub fn GetFocus() -> H;
    pub fn IsChild(parent: H, w: H) -> i32;
    pub fn IsWindowEnabled(w: H) -> i32;
    pub fn GetWindow(w: H, cmd: u32) -> H;
    pub fn GetWindowLongPtrW(w: H, index: i32) -> isize;
    pub fn SetWindowLongPtrW(w: H, index: i32, value: isize) -> isize;
    pub fn NotifyWinEvent(event: u32, w: H, object: i32, child: i32);
    pub fn GetAncestor(w: H, flags: u32) -> H;
    pub fn SetForegroundWindow(w: H) -> i32;
    pub fn IsIconic(w: H) -> i32;
    pub fn FindWindowExW(parent: H, after: H, class: *const u16, title: *const u16) -> H;
    pub fn SetPropW(w: H, name: *const u16, data: H) -> i32;
    pub fn GetPropW(w: H, name: *const u16) -> H;
    pub fn CharUpperBuffW(text: *mut u16, len: u32) -> u32;
    pub fn SetCapture(w: H) -> H;
    pub fn ReleaseCapture() -> i32;
    pub fn LoadCursorW(instance: H, name: *const u16) -> H;
    pub fn SetCursor(c: H) -> H;
    pub fn LoadIconW(instance: H, name: *const u16) -> H;
    pub fn CreateMenu() -> H;
    pub fn CreatePopupMenu() -> H;
    pub fn AppendMenuW(m: H, flags: u32, id: usize, text: *const u16) -> i32;
    pub fn TrackPopupMenu(m: H, flags: u32, x: i32, y: i32, r: i32, w: H, rc: *const Rect) -> i32;
    pub fn SetTimer(w: H, id: usize, ms: u32, f: H) -> usize;
    pub fn KillTimer(w: H, id: usize) -> i32;
    pub fn MessageBoxW(w: H, text: *const u16, caption: *const u16, kind: u32) -> i32;
    pub fn GetDpiForWindow(w: H) -> u32;
    pub fn SystemParametersInfoForDpi(action: u32, param: u32, data: H, ini: u32, dpi: u32) -> i32;
    pub fn GetSysColor(i: i32) -> u32;
    pub fn GetSysColorBrush(i: i32) -> H;
    pub fn FillRect(dc: H, r: *const Rect, brush: H) -> i32;
    pub fn FrameRect(dc: H, r: *const Rect, brush: H) -> i32;
    pub fn DrawFocusRect(dc: H, r: *const Rect) -> i32;
    pub fn SystemParametersInfoW(action: u32, param: u32, data: H, ini: u32) -> i32;
    pub fn BeginPaint(w: H, ps: *mut [u8; 72]) -> H;
    pub fn EndPaint(w: H, ps: *const [u8; 72]) -> i32;
    pub fn DrawTextW(dc: H, t: *const u16, n: i32, r: *mut Rect, flags: u32) -> i32;
    pub fn GetCursorPos(p: *mut [i32; 2]) -> i32;
    pub fn GetMessagePos() -> u32;
    pub fn ScreenToClient(w: H, p: *mut [i32; 2]) -> i32;
    pub fn GetDlgItem(w: H, id: i32) -> H;
    pub fn GetDlgCtrlID(w: H) -> i32;
    pub fn AdjustWindowRectExForDpi(r: *mut Rect, style: u32, menu: i32, ex: u32, dpi: u32) -> i32;
    pub fn GetSystemMetricsForDpi(index: i32, dpi: u32) -> i32;
    pub fn MonitorFromWindow(w: H, flags: u32) -> H;
    pub fn GetMonitorInfoW(monitor: H, info: *mut MonitorInfo) -> i32;
    pub fn SetScrollInfo(w: H, bar: i32, info: *const ScrollInfo, redraw: i32) -> i32;
    pub fn ScrollWindowEx(w: H, dx: i32, dy: i32, a: *const Rect, b: *const Rect, rgn: H, c: *mut Rect, f: u32) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    pub fn CreateFontIndirectW(lf: *const [u8; 92]) -> H;
    pub fn CreateFontW(
        h: i32,
        w: i32,
        esc: i32,
        orient: i32,
        weight: i32,
        italic: u32,
        underline: u32,
        strike: u32,
        charset: u32,
        precision: u32,
        clip: u32,
        quality: u32,
        pitch: u32,
        face: *const u16,
    ) -> H;
    pub fn DeleteObject(o: H) -> i32;
    pub fn SelectObject(dc: H, o: H) -> H;
    pub fn CreateSolidBrush(c: u32) -> H;
    pub fn SetTextColor(dc: H, c: u32) -> u32;
    pub fn SetBkColor(dc: H, c: u32) -> u32;
    pub fn SetBkMode(dc: H, mode: i32) -> i32;
    pub fn GetStockObject(i: i32) -> H;
    pub fn SetDCBrushColor(dc: H, c: u32) -> u32;
    pub fn GetObjectW(o: H, n: i32, out: H) -> i32;
    pub fn CreatePen(style: i32, width: i32, c: u32) -> H;
    pub fn Polyline(dc: H, points: *const [i32; 2], n: i32) -> i32;
    pub fn AddFontResourceExW(name: *const u16, flags: u32, reserved: H) -> i32;
    pub fn CreateDCW(driver: *const u16, device: *const u16, port: *const u16, mode: *const u8) -> H;
    pub fn DeleteDC(dc: H) -> i32;
    pub fn GetDeviceCaps(dc: H, i: i32) -> i32;
    pub fn StretchDIBits(
        dc: H,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        sx: i32,
        sy: i32,
        sw: i32,
        sh: i32,
        bits: *const u8,
        info: *const BitmapInfoHeader,
        usage: u32,
        rop: u32,
    ) -> i32;
    pub fn StartDocW(dc: H, d: *const DocInfo) -> i32;
    pub fn EndDoc(dc: H) -> i32;
    pub fn AbortDoc(dc: H) -> i32;
    pub fn StartPage(dc: H) -> i32;
    pub fn EndPage(dc: H) -> i32;
}

#[link(name = "comdlg32")]
extern "system" {
    pub fn GetOpenFileNameW(o: *mut OpenFile) -> i32;
    pub fn GetSaveFileNameW(o: *mut OpenFile) -> i32;
}

#[link(name = "shell32")]
extern "system" {
    pub fn ShellExecuteW(w: H, verb: *const u16, file: *const u16, args: *const u16, dir: *const u16, show: i32) -> H;
    pub fn SHGetKnownFolderPath(id: *const Guid, flags: u32, token: H, path: *mut *mut u16) -> i32;
    pub fn DragAcceptFiles(w: H, accept: i32);
    pub fn DragQueryFileW(drop: H, i: u32, buf: *mut u16, len: u32) -> u32;
    pub fn DragFinish(drop: H);
    pub fn SHChangeNotify(event: i32, flags: u32, a: H, b: H);
    pub fn CommandLineToArgvW(line: *const u16, n: *mut i32) -> *mut *mut u16;
}

#[link(name = "ole32")]
extern "system" {
    pub fn OleInitialize(reserved: H) -> i32;
    pub fn CoCreateInstance(class: *const Guid, outer: H, context: u32, iid: *const Guid, object: *mut H) -> i32;
    pub fn CoTaskMemFree(p: H);
    pub fn CoCreateGuid(guid: *mut Guid) -> i32;
}

#[link(name = "advapi32")]
extern "system" {
    pub fn RegGetValueW(key: isize, sub: *const u16, name: *const u16, f: u32, t: H, d: H, n: *mut u32) -> i32;
    pub fn RegSetKeyValueW(key: isize, sub: *const u16, name: *const u16, t: u32, d: *const u8, n: u32) -> i32;
    pub fn OpenProcessToken(process: H, access: u32, token: *mut H) -> i32;
    pub fn GetTokenInformation(token: H, class: u32, buf: H, len: u32, out: *mut u32) -> i32;
    pub fn ConvertSidToStringSidW(sid: H, out: *mut *mut u16) -> i32;
    pub fn EqualSid(a: H, b: H) -> i32;
    pub fn GetSidSubAuthorityCount(sid: H) -> *mut u8;
    pub fn GetSidSubAuthority(sid: H, n: u32) -> *mut u32;
    pub fn GetSecurityInfo(
        h: H,
        kind: u32,
        info: u32,
        owner: *mut H,
        group: H,
        dacl: H,
        sacl: *mut H,
        sd: *mut H,
    ) -> u32;
    pub fn GetAce(acl: H, i: u32, ace: *mut H) -> i32;
}

#[link(name = "winhttp")]
extern "system" {
    pub fn WinHttpOpen(agent: *const u16, access: u32, proxy: *const u16, bypass: *const u16, flags: u32) -> H;
    pub fn WinHttpConnect(session: H, host: *const u16, port: u16, reserved: u32) -> H;
    pub fn WinHttpOpenRequest(
        c: H,
        verb: *const u16,
        path: *const u16,
        version: *const u16,
        referrer: *const u16,
        types: *const *const u16,
        flags: u32,
    ) -> H;
    pub fn WinHttpSetOption(h: H, option: u32, buf: *const core::ffi::c_void, len: u32) -> i32;
    pub fn WinHttpSetTimeouts(h: H, resolve: i32, connect: i32, send: i32, receive: i32) -> i32;
    pub fn WinHttpSendRequest(r: H, headers: *const u16, len: u32, data: H, n: u32, total: u32, ctx: usize) -> i32;
    pub fn WinHttpReceiveResponse(r: H, reserved: H) -> i32;
    pub fn WinHttpQueryHeaders(r: H, level: u32, name: *const u16, buf: H, len: *mut u32, index: *mut u32) -> i32;
    pub fn WinHttpReadData(r: H, buf: *mut u8, len: u32, read: *mut u32) -> i32;
    pub fn WinHttpCloseHandle(h: H) -> i32;
}

#[link(name = "gdiplus")]
extern "system" {
    pub fn GdiplusStartup(token: *mut usize, input: *const [usize; 3], output: H) -> i32;
    pub fn GdipCreateBitmapFromStream(stream: H, bitmap: *mut H) -> i32;
    pub fn GdipGetImageWidth(image: H, w: *mut u32) -> i32;
    pub fn GdipGetImageHeight(image: H, h: *mut u32) -> i32;
    pub fn GdipGetImageThumbnail(image: H, w: u32, h: u32, thumb: *mut H, cb: H, data: H) -> i32;
    pub fn GdipBitmapLockBits(bitmap: H, rect: *const [i32; 4], mode: u32, format: i32, data: *mut BitmapData) -> i32;
    pub fn GdipBitmapUnlockBits(bitmap: H, data: *mut BitmapData) -> i32;
    pub fn GdipDisposeImage(image: H) -> i32;
    pub fn GdipCreateBitmapFromScan0(w: i32, h: i32, stride: i32, format: i32, scan0: *mut u8, bitmap: *mut H) -> i32;
    pub fn GdipGetImageGraphicsContext(image: H, graphics: *mut H) -> i32;
    pub fn GdipSetInterpolationMode(graphics: H, mode: i32) -> i32;
    pub fn GdipGraphicsClear(graphics: H, argb: u32) -> i32;
    pub fn GdipDrawImageRectI(graphics: H, image: H, x: i32, y: i32, w: i32, h: i32) -> i32;
    pub fn GdipDeleteGraphics(graphics: H) -> i32;
}

#[link(name = "shlwapi")]
extern "system" {
    pub fn SHCreateMemStream(data: *const u8, len: u32) -> H;
}

// Window messages and styles.
pub const WM_CREATE: u32 = 0x0001;
pub const WM_DESTROY: u32 = 0x0002;
pub const WM_SIZE: u32 = 0x0005;
pub const WM_ACTIVATE: u32 = 0x0006;
pub const WM_SETFOCUS: u32 = 0x0007;
pub const WM_SETREDRAW: u32 = 0x000B;
pub const WM_PAINT: u32 = 0x000F;
pub const WM_CLOSE: u32 = 0x0010;
pub const WM_QUERYENDSESSION: u32 = 0x0011;
pub const WM_SETCURSOR: u32 = 0x0020;
pub const WM_GETMINMAXINFO: u32 = 0x0024;
pub const WM_SETFONT: u32 = 0x0030;
pub const WM_GETFONT: u32 = 0x0031;
pub const WM_NOTIFY: u32 = 0x004E;
pub const WM_ERASEBKGND: u32 = 0x0014;
pub const WM_CONTEXTMENU: u32 = 0x007B;
pub const WM_GETDLGCODE: u32 = 0x0087;
pub const WM_KEYDOWN: u32 = 0x0100;
pub const WM_COMMAND: u32 = 0x0111;
pub const WM_TIMER: u32 = 0x0113;
pub const WM_CTLCOLORBTN: u32 = 0x0135;
pub const WM_HSCROLL: u32 = 0x0114;
pub const WM_VSCROLL: u32 = 0x0115;
pub const WM_MOUSEWHEEL: u32 = 0x020A;
pub const WM_CTLCOLORSTATIC: u32 = 0x0138;
pub const WM_MOUSEMOVE: u32 = 0x0200;
pub const WM_LBUTTONDOWN: u32 = 0x0201;
pub const WM_LBUTTONUP: u32 = 0x0202;
pub const WM_LBUTTONDBLCLK: u32 = 0x0203;
pub const WM_DROPFILES: u32 = 0x0233;
pub const WM_DPICHANGED: u32 = 0x02E0;
pub const WM_CUT: u32 = 0x0300;
pub const WM_COPY: u32 = 0x0301;
pub const WM_CLEAR: u32 = 0x0303;
pub const WM_UNDO: u32 = 0x0304;
pub const WM_APP: u32 = 0x8000;

pub const WS_OVERLAPPEDWINDOW: u32 = 0x00CF_0000;
pub const WS_CHILD: u32 = 0x4000_0000;
pub const WS_VISIBLE: u32 = 0x1000_0000;
pub const WS_VSCROLL: u32 = 0x0020_0000;
pub const WS_TABSTOP: u32 = 0x0001_0000;
pub const WS_CAPTION: u32 = 0x00C0_0000;
pub const WS_SYSMENU: u32 = 0x0008_0000;
pub const WS_THICKFRAME: u32 = 0x0004_0000;
pub const WS_EX_CLIENTEDGE: u32 = 0x200;
pub const CW_USEDEFAULT: i32 = i32::MIN;
pub const ES_MULTILINE: u32 = 0x4;
pub const ES_CENTER: u32 = 0x1;
pub const ES_RIGHT: u32 = 0x2;
pub const ES_AUTOVSCROLL: u32 = 0x40;
pub const ES_AUTOHSCROLL: u32 = 0x80;
pub const ES_NOHIDESEL: u32 = 0x100;
pub const ES_READONLY: u32 = 0x800;
pub const ES_WANTRETURN: u32 = 0x1000;
pub const ES_SAVESEL: u32 = 0x8000;
pub const BS_PUSHBUTTON: u32 = 0;
pub const BS_DEFPUSHBUTTON: u32 = 1;
pub const BS_AUTOCHECKBOX: u32 = 3;
pub const CBS_DROPDOWNLIST: u32 = 3;
pub const LBS_NOTIFY: u32 = 1;
pub const SS_NOPREFIX: u32 = 0x80;
pub const SS_NOTIFY: u32 = 0x100;
pub const SS_CENTERIMAGE: u32 = 0x200;

pub const BM_GETCHECK: u32 = 0xF0;
pub const BM_SETCHECK: u32 = 0xF1;
pub const CB_ADDSTRING: u32 = 0x143;
pub const CB_GETCURSEL: u32 = 0x147;
pub const CB_RESETCONTENT: u32 = 0x14B;
pub const CB_SETCURSEL: u32 = 0x14E;
pub const CBN_SELCHANGE: u32 = 1;
pub const LB_ADDSTRING: u32 = 0x180;
pub const LB_RESETCONTENT: u32 = 0x184;
pub const LB_SETCURSEL: u32 = 0x186;
pub const LB_GETCURSEL: u32 = 0x188;
pub const LB_GETITEMDATA: u32 = 0x199;
pub const LB_SETITEMDATA: u32 = 0x19A;
pub const LBN_SELCHANGE: u32 = 1;
pub const EN_CHANGE: u32 = 0x300;
pub const EN_LINK: u32 = 0x70B;
pub const EM_SETSEL: u32 = 0xB1;
pub const EM_REPLACESEL: u32 = 0xC2;
pub const EM_SETLIMITTEXT: u32 = 0xC5;
pub const EM_SETREADONLY: u32 = 0xCF;
pub const EM_EXGETSEL: u32 = 0x434;
pub const EM_EXLIMITTEXT: u32 = 0x435;
pub const EM_EXSETSEL: u32 = 0x437;
pub const EM_FORMATRANGE: u32 = 0x439;
pub const EM_EXLINEFROMCHAR: u32 = 0x436;
pub const EM_LINEINDEX: u32 = 0xBB;
pub const EM_SETTARGETDEVICE: u32 = 0x448;
pub const EM_GETPARAFORMAT: u32 = 0x43D;
pub const EM_SETCHARFORMAT: u32 = 0x444;
pub const EM_SETEVENTMASK: u32 = 0x445;
pub const EM_GETOLEINTERFACE: u32 = 0x43C;
pub const EM_SETOLECALLBACK: u32 = 0x446;
pub const EM_GETTEXTRANGE: u32 = 0x44B;
pub const EM_SETBKGNDCOLOR: u32 = 0x443;
pub const EM_SETRECT: u32 = 0xB3;
pub const EM_PASTESPECIAL: u32 = 0x440;
pub const EM_REDO: u32 = 0x454;
pub const EM_SETTEXTEX: u32 = 0x461;
pub const EM_GETTEXTEX: u32 = 0x45E;
pub const EM_GETTEXTLENGTHEX: u32 = 0x45F;
pub const PM_REMOVE: u32 = 1;
pub const EM_GETSCROLLPOS: u32 = 0x4DD;
pub const EM_SETSCROLLPOS: u32 = 0x4DE;
pub const EM_SETEDITSTYLE: u32 = 0x4CC;
pub const EM_SETEDITSTYLEEX: u32 = 0x513;
pub const EM_SETTYPOGRAPHYOPTIONS: u32 = 0x4CA;
pub const ENM_CHANGE: u32 = 1;
pub const ENM_LINK: u32 = 0x0400_0000;
pub const CFM_ALL: u32 = 0xF800_003F;
pub const CFM_BACKCOLOR: u32 = 0x0400_0000;
pub const CFE_BOLD: u32 = 1;
pub const CFE_AUTOBACKCOLOR: u32 = 0x0400_0000;
pub const CF_UNICODETEXT: usize = 13;
pub const CF_HDROP: u16 = 15;
pub const E_NOTIMPL: i32 = 0x8000_4001_u32 as i32;
pub const E_NOINTERFACE: i32 = 0x8000_4002_u32 as i32;
pub const E_FAIL: i32 = 0x8000_4005_u32 as i32;

pub const MB_OK: u32 = 0;
pub const MB_YESNO: u32 = 4;
pub const MB_YESNOCANCEL: u32 = 3;
pub const MB_ICONERROR: u32 = 0x10;
pub const MB_ICONWARNING: u32 = 0x30;
pub const MB_ICONINFO: u32 = 0x40;
pub const IDYES: i32 = 6;
pub const IDNO: i32 = 7;
pub const IDOK: usize = 1;
pub const IDCANCEL: usize = 2;

pub const COLOR_WINDOW: i32 = 5;
pub const COLOR_WINDOWTEXT: i32 = 8;
pub const COLOR_HIGHLIGHT: i32 = 13;
pub const COLOR_BTNFACE: i32 = 15;

pub const GENERIC_READ: u32 = 0x8000_0000;
pub const GENERIC_WRITE: u32 = 0x4000_0000;
pub const INVALID: H = -1isize as H;
pub const HKCU: isize = 0x8000_0001u32 as i32 as isize;

/// A Rust string as a NUL-terminated UTF-16 one.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// UTF-16 up to its NUL (or the end) as a Rust string; unpaired surrogates become U+FFFD.
pub fn narrow(w: &[u16]) -> String {
    let end = w.iter().position(|&c| c == 0).unwrap_or(w.len());
    char::decode_utf16(w[..end].iter().copied()).map(|c| c.unwrap_or('\u{FFFD}')).collect()
}

/// A NUL-terminated UTF-16 string from the system, without its NUL.
pub unsafe fn from_ptr(p: *const u16) -> Vec<u16> {
    core::slice::from_raw_parts(p, lstrlenW(p) as usize).to_vec()
}

/// CreateWindowExW with Rust strings, at `(x, y, width, height)`; `id` is a control's ID or a window's menu.
pub fn new_window(ex: u32, class: &str, text: &str, style: u32, at: (i32, i32, i32, i32), parent: H, id: H) -> H {
    let (class, text, (x, y, cx, cy)) = (wide(class), wide(text), at);
    let instance = unsafe { GetModuleHandleW(null()) };
    unsafe { CreateWindowExW(ex, class.as_ptr(), text.as_ptr(), style, x, y, cx, cy, parent, id, instance, null_mut()) }
}

/// A child control in `font`; edits and lists get the sunken border of a dialog's fields.
pub fn control(parent: H, class: &str, text: &str, style: u32, id: u16, at: (i32, i32, i32, i32), font: H) -> H {
    let ex = if class == "EDIT" || class == "LISTBOX" { WS_EX_CLIENTEDGE } else { 0 };
    let c = new_window(ex, class, text, WS_CHILD | WS_VISIBLE | style, at, parent, id as usize as H);
    send(c, WM_SETFONT, font as usize, 0);
    c
}

/// A window's rectangle as `get` gives it: GetClientRect (from 0, 0) or GetWindowRect (on the screen).
pub fn rect(w: H, get: unsafe extern "system" fn(H, *mut Rect) -> i32) -> Rect {
    let mut r = Rect::default();
    unsafe { get(w, &mut r) };
    r
}

/// A colour as Windows takes it (COLORREF): red in the low byte.
pub fn colorref((r, g, b): (u8, u8, u8)) -> u32 {
    r as u32 | (g as u32) << 8 | (b as u32) << 16
}

// Slyy's colours, as Slyy Shot for Windows has them (Brand.cs, from slyy.ai's tokens), as COLORREFs.
pub const ACCENT: u32 = 0xFF3B2B; // #2B3BFF, for action and selection only
pub const PRESSED: u32 = 0xD02E1F; // #1F2ED0
pub const INK: u32 = 0x0A0A0A;
pub const MUTED: u32 = 0x5C5C5C; // secondary text, 6.7:1 on white
pub const LINE: u32 = 0xA3A3A3; // a control's edge
pub const RULE: u32 = 0xE2E2E2; // a divider
pub const PAPER: u32 = 0xF2F4F4; // #F4F4F2
pub const DANGER: u32 = 0x1B26C0; // #C0261B, errors and Delete, 5.9:1 on white
pub const WHITE: u32 = 0xFF_FFFF;

/// True in a contrast theme, where every colour is the user's and Windows draws the controls.
pub fn contrast() -> bool {
    let mut hc = [16u32, 0, 0, 0]; // HIGHCONTRASTW: cbSize, dwFlags, then a pointer
    unsafe { SystemParametersInfoW(0x42, 16, hc.as_mut_ptr().cast(), 0) }; // SPI_GETHIGHCONTRAST
    hc[1] & 1 != 0 // HCF_HIGHCONTRASTON
}

/// The DC brush in `colour`, for filling on `dc`.
pub fn brush(dc: H, colour: u32) -> H {
    unsafe {
        SetDCBrushColor(dc, colour);
        GetStockObject(18) // DC_BRUSH
    }
}

/// WM_CTLCOLORSTATIC and WM_CTLCOLORBTN: a label in `text` on `back`, or in a contrast theme the user's colours.
pub fn label_colours(dc: H, text: u32, back: u32) -> isize {
    unsafe {
        if contrast() {
            SetTextColor(dc, GetSysColor(COLOR_WINDOWTEXT));
            SetBkColor(dc, GetSysColor(COLOR_WINDOW));
            return GetSysColorBrush(COLOR_WINDOW) as isize;
        }
        SetTextColor(dc, text);
        SetBkColor(dc, back);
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
pub fn draw_button(lp: isize, primary: bool, danger: bool, back: u32) -> Option<isize> {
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
    let fill = |r: &Rect, c: u32| unsafe { FillRect(dc, r, brush(dc, c)) };
    let frame = |r: Rect, c: u32, n: i32| {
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
    let check = unsafe { GetWindowLongPtrW(w, -16) } & 0xE == 2; // BS_CHECKBOX, BS_AUTOCHECKBOX
    let ink = if check {
        fill(&r, back);
        let (side, on) = (px(14), send(w, BM_GETCHECK, 0, 0) == 1);
        let top = (r.top + r.bottom - side) / 2;
        let tick = Rect { left: r.left + px(1), top, right: r.left + px(1) + side, bottom: top + side };
        if on {
            fill(&tick, if off { LINE } else { ACCENT });
            let at = |x: i32, y: i32| [tick.left + side * x / 100, tick.top + side * y / 100];
            unsafe {
                let pen = CreatePen(0, px(2), WHITE);
                let before = SelectObject(dc, pen);
                Polyline(dc, [at(22, 52), at(42, 72), at(78, 30)].as_ptr(), 3);
                DeleteObject(SelectObject(dc, before));
            }
        } else {
            fill(&tick, WHITE);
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
        fill(&r, if pressed && !off { PAPER } else { WHITE });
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
        SetTextColor(dc, ink);
        DrawTextW(dc, text.as_ptr(), n, &mut r, flags | if check { 0 } else { 1 }); // DT_CENTER
        DeleteObject(SelectObject(dc, old));
    }
    Some(4) // CDRF_SKIPDEFAULT
}

/// WM_ACTIVATE for a window of controls. Going inactive, it remembers the focused control (in GWLP_USERDATA);
/// coming back, that control has the focus again, as in a dialog. False when there was none to give it back.
pub fn keep_focus(w: H, wp: usize) -> bool {
    const GWLP_USERDATA: i32 = -21;
    unsafe {
        if wp & 0xFFFF == 0 {
            let focus = GetFocus();
            SetWindowLongPtrW(w, GWLP_USERDATA, if IsChild(w, focus) != 0 { focus as isize } else { 0 });
            return false;
        }
        let focus = GetWindowLongPtrW(w, GWLP_USERDATA) as H;
        let usable = !focus.is_null() && IsChild(w, focus) != 0 && IsWindowEnabled(focus) != 0;
        if usable {
            SetFocus(focus);
        }
        usable
    }
}

pub fn send(w: H, m: u32, wp: usize, lp: isize) -> isize {
    unsafe { SendMessageW(w, m, wp, lp) }
}

pub fn text_of(w: H) -> String {
    let n = unsafe { GetWindowTextLengthW(w) } as usize;
    let mut buf = alloc::vec![0u16; n + 1];
    unsafe { GetWindowTextW(w, buf.as_mut_ptr(), buf.len() as i32) };
    narrow(&buf)
}

pub fn set_text(w: H, s: &str) {
    unsafe { SetWindowTextW(w, wide(s).as_ptr()) };
}

/// An environment variable of at most 511 characters; None when it is not set, or empty.
pub fn env(name: &str) -> Option<String> {
    let mut buf = [0u16; 512];
    let n = unsafe { GetEnvironmentVariableW(wide(name).as_ptr(), buf.as_mut_ptr(), 512) } as usize;
    (1..512).contains(&n).then(|| narrow(&buf[..n]))
}

/// What a check of the window sets, so that it leaves the user's files and settings alone. Debug builds only.
pub fn test(name: &str) -> Option<String> {
    if cfg!(debug_assertions) {
        env(name)
    } else {
        None
    }
}

/// Opens a file or an address with the app the user chose for it; false when none took it.
pub fn open(target: &str) -> bool {
    if let Some(folder) = test("WRITER_TEST_FOLDER") {
        let opened = alloc::format!("{folder}\\opened.txt");
        return super::file::write_atomic(&opened, target.as_bytes()).is_ok();
    }
    let done = unsafe { ShellExecuteW(null_mut(), wide("open").as_ptr(), wide(target).as_ptr(), null(), null(), 1) };
    done as usize > 32 // above 32: an app took it
}

pub fn ask(owner: H, text: &str, kind: u32) -> i32 {
    unsafe { MessageBoxW(owner, wide(text).as_ptr(), wide("Slyy Writer").as_ptr(), kind) }
}

/// The system's message for an error code.
pub fn error_text(code: u32) -> String {
    let mut buf = [0u16; 512];
    let n = unsafe { FormatMessageW(0x1200, null_mut(), code, 0, buf.as_mut_ptr(), 512, null_mut()) } as usize;
    let text = narrow(&buf[..n]);
    if text.trim().is_empty() {
        alloc::format!("Error {code}.")
    } else {
        String::from(text.trim())
    }
}

/// 16 bytes for a new id: a new GUID's (122 of its bits random), as macOS takes `UUID()`. Not SystemFunction036:
/// advapi32 hands that to CRYPTBASE.DLL, which Windows looks for beside Writer.exe before System32, so a
/// CRYPTBASE.DLL left in Downloads ran inside Writer started from there.
pub fn random() -> [u8; 16] {
    let mut g = Guid(0, 0, 0, [0; 8]);
    unsafe {
        CoCreateGuid(&mut g);
        core::mem::transmute::<Guid, [u8; 16]>(g) // a repr(C) Guid is 16 bytes, no padding
    }
}
