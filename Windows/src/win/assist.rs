//! "Revise with Haven": the selection (or the whole document) and an instruction go to Slyy Haven over its named
//! pipe; Haven asks the user for a grant, slyyd runs the model the company configured, and the revision streams
//! back. Writer holds no model credentials and calls no provider. Nothing changes until the user picks Replace,
//! which is one undoable edit. Without Haven, Writer works as before and says why it can't revise.

use super::app::{self, announce, app, editor_text, live_region, VERSION};
use super::look::*;
use super::{file, net, sys::*};
use alloc::{
    boxed::Box,
    format,
    string::{String, ToString},
    sync::Arc,
    vec::Vec,
};
use core::sync::atomic::{AtomicBool, AtomicI32, AtomicPtr, Ordering};
use writer::haven::{self, Event};
use writer::json::Json;

const INSTRUCTION: u16 = 200;
const REVISE: u16 = IDOK as u16;
const STOP: u16 = IDCANCEL as u16;
const STATUS: u16 = 201;
const RESULT: u16 = 202;
const REPLACE: u16 = 203;
const WORKING: u16 = 204;
const WM_UPDATE: u32 = WM_APP + 4;

/// What the worker tells the window.
enum Update {
    Status(String),
    Text(String),
    Done(Option<String>),
    Failed(String),
}

/// The window's state: the text being revised (and where), the worker's stop flag, the answer so far.
struct Job {
    range: Range,
    original: String,
    stop: Arc<AtomicBool>,
    answer: String,
    busy: bool,
}

static WINDOW: AtomicPtr<core::ffi::c_void> = AtomicPtr::new(null_mut());
/// Its own scale, as it can be on another screen than the main window.
static DPI: AtomicI32 = AtomicI32::new(96);
static JOB: AtomicPtr<Job> = AtomicPtr::new(null_mut());
/// Whether the status line says something went wrong, which shows it in red.
static PROBLEM: AtomicBool = AtomicBool::new(false);

/// The open window's job. The UI thread only, one borrow at a time: nothing called while one is in use asks for
/// it again, and DestroyWindow, which frees it, is always the last use.
fn job() -> Option<&'static mut Job> {
    unsafe { JOB.load(Ordering::Relaxed).as_mut() }
}

pub const CLASS: &str = "SlyyWriterHaven";

fn scale(n: i32) -> i32 {
    n * DPI.load(Ordering::Relaxed) / 96
}

/// Opens the window for the current selection, or the whole document when nothing is selected.
pub fn show() {
    let open = WINDOW.load(Ordering::Relaxed);
    if !open.is_null() {
        unsafe { SetForegroundWindow(open) };
        return;
    }
    let ed = app().editor.get();
    let mut range = Range::default();
    send(ed, EM_EXGETSEL, 0, &mut range as *mut Range as isize);
    if range.min == range.max {
        range = Range { min: 0, max: editor_text().len() as i32 };
    }
    let original = file::editor_slice(range.min as usize, range.max as usize);
    let state =
        Box::new(Job { range, original, stop: Arc::new(AtomicBool::new(false)), answer: String::new(), busy: false });
    JOB.store(Box::into_raw(state), Ordering::Relaxed);
    DPI.store(app::dpi(), Ordering::Relaxed);
    let mut r = Rect { left: 0, top: 0, right: scale(560), bottom: scale(440) };
    let style = WS_CAPTION | WS_SYSMENU | WS_THICKFRAME | 0x0200_0000; // WS_CLIPCHILDREN, under the paper
    unsafe {
        AdjustWindowRectExForDpi(&mut r, style, 0, 0, app::dpi() as u32);
        let at = app::beside((r.right - r.left, r.bottom - r.top), 60);
        let w = new_window(0, CLASS, "Revise with Haven", style, at, app().window.get(), null_mut());
        ShowWindow(w, 1);
    }
}

pub fn window() -> H {
    WINDOW.load(Ordering::Relaxed)
}

fn item(id: u16) -> H {
    unsafe { GetDlgItem(WINDOW.load(Ordering::Relaxed), id as i32) }
}

fn create(w: H) {
    WINDOW.store(w, Ordering::Relaxed);
    PROBLEM.store(false, Ordering::Relaxed);
    let font = app::ui_font(app::dpi() as u32, false);
    let add = |class: &str, text: &str, style: u32, id: u16| {
        control(w, class, text, style, id, (0, 0, 0, 0), font);
    };
    let whole = job().is_some_and(|j| j.range.min == 0 && j.range.max as usize == editor_text().len());
    let what = if whole { "the whole document" } else { "the selected text" };
    add("STATIC", &format!("&What should change in {what}?"), 0, 0);
    add("EDIT", "", ES_AUTOHSCROLL | WS_TABSTOP, INSTRUCTION);
    add("BUTTON", "&Revise", BS_DEFPUSHBUTTON | WS_TABSTOP, REVISE);
    // As the bar of Ask Haven in Slyy Mailr turns blue: the revision's top edge, while Haven works.
    add("STATIC", "", 0, WORKING);
    add(
        "STATIC",
        "Runs on Slyy Haven with the model your company set up. Nothing changes until you choose Replace.",
        SS_NOPREFIX, // Haven's messages are shown as they are, an & included
        STATUS,
    );
    // A label of no size names the box for screen readers; without it, it takes the changing status line's text.
    add("STATIC", "Revision", 0, 0);
    add("EDIT", "", ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL | WS_VSCROLL | WS_TABSTOP, RESULT);
    add("BUTTON", "Re&place", WS_TABSTOP, REPLACE);
    // Last in the Tab order, as it is last on screen.
    add("BUTTON", "Close", WS_TABSTOP, STOP);
    send(item(RESULT), EM_SETLIMITTEXT, 0, 0); // the whole revision, past an edit's usual 32K characters
    live_region(item(STATUS), true);
    dress(w);
    unsafe {
        EnableWindow(item(REPLACE), 0);
        SetFocus(item(INSTRUCTION));
    }
}

fn layout(w: H) {
    let rc = rect(w, GetClientRect);
    let (width, height, pad) = (rc.right, rc.bottom, scale(12));
    let at = |id: u16, x: i32, y: i32, cx: i32, cy: i32| unsafe { MoveWindow(item(id), x, y, cx, cy, 1) };
    at(0, pad, pad, width - 2 * pad, scale(20));
    let button = scale(96);
    at(INSTRUCTION, pad, pad + scale(23), width - 3 * pad - button, scale(28));
    at(REVISE, width - pad - button, pad + scale(23), button, scale(28));
    at(STATUS, pad, pad + scale(60), width - 2 * pad, scale(36));
    at(WORKING, pad, pad + scale(98), width - 2 * pad, scale(2));
    at(RESULT, pad, pad + scale(100), width - 2 * pad, height - pad * 3 - scale(128));
    at(REPLACE, width - 2 * pad - 2 * button, height - pad - scale(28), button, scale(28));
    at(STOP, width - pad - button, height - pad - scale(28), button, scale(28));
}

fn show_status(text: &str) {
    PROBLEM.store(false, Ordering::Relaxed);
    announce(item(STATUS), text);
    unsafe { InvalidateRect(item(WORKING), null(), 1) };
}

fn show_problem(text: &str) {
    PROBLEM.store(true, Ordering::Relaxed);
    announce(item(STATUS), text);
    unsafe { InvalidateRect(item(WORKING), null(), 1) };
}

fn start() {
    let Some(j) = job() else { return };
    if j.busy {
        return; // Enter again while Haven works: the status line already says what is happening
    }
    let instruction = text_of(item(INSTRUCTION));
    if instruction.trim().is_empty() {
        return show_status("Type what should change, for example: Make it shorter and friendlier.");
    }
    // Haven gets the text as it is now, never what was deleted after this window opened.
    if file::editor_slice(j.range.min as usize, j.range.max as usize) != j.original {
        return show_problem("The document changed since this window opened. Close it and choose Revise again.");
    }
    if j.original.len() > haven::MAX_DOCUMENT {
        return show_problem("This text is too long to revise in one go. Select a part of it.");
    }
    (j.busy, j.answer) = (true, String::new());
    j.stop.store(false, Ordering::Relaxed);
    set_text(item(RESULT), "");
    set_text(item(STOP), "Stop");
    unsafe {
        // The keys go to Stop rather than to a button that is about to be switched off.
        if [item(REVISE), item(REPLACE)].contains(&GetFocus()) {
            SetFocus(item(STOP));
        }
        EnableWindow(item(REPLACE), 0);
        EnableWindow(item(REVISE), 0);
    }
    show_status("Connecting to Slyy Haven...");
    let (window, stop, text) = (WINDOW.load(Ordering::Relaxed) as usize, j.stop.clone(), j.original.clone());
    net::thread(move || {
        let tell = |u: Update| net::post(window, WM_UPDATE, u);
        tell(match revise(&text, &instruction, &stop, &tell) {
            Ok(finish) => Update::Done(finish),
            Err(e) if e == STOPPED => Update::Done(Some("cancelled".into())),
            Err(e) => Update::Failed(e),
        });
    });
}

fn update(u: Update) {
    let Some(j) = job() else { return };
    match u {
        Update::Status(s) => show_status(&s),
        Update::Text(t) => {
            j.answer.push_str(&t);
            let result = item(RESULT);
            let end = unsafe { GetWindowTextLengthW(result) } as usize;
            send(result, EM_SETSEL, end, end as isize);
            send(result, EM_REPLACESEL, 0, wide(&t.replace('\n', "\r\n")).as_ptr() as isize);
        }
        Update::Done(finish) => {
            j.busy = false;
            let usable = matches!(finish.as_deref(), Some("stop" | "length")) && !j.answer.trim().is_empty();
            match finish.as_deref() {
                Some("stop") if usable => {
                    show_status("Done. Replace puts the revision into the document; Undo takes it back.")
                }
                Some("length") => {
                    show_problem("The answer reached its length limit and may be cut off. Check it before Replace.")
                }
                Some("cancelled") => show_status("Stopped. The document is unchanged."),
                _ => show_problem("Haven sent no revision. The document is unchanged."),
            }
            finished(usable);
        }
        Update::Failed(e) => {
            j.busy = false;
            show_problem(&format!("{e} The document is unchanged."));
            finished(false);
        }
    }
}

fn finished(usable: bool) {
    set_text(item(STOP), "Close");
    unsafe {
        EnableWindow(item(REPLACE), usable as i32);
        EnableWindow(item(REVISE), 1);
        // From Stop, where the keys went when the revision began, to the revision: Tab goes on to Replace.
        if usable && GetFocus() == item(STOP) {
            SetFocus(item(RESULT));
        }
    }
}

/// The revision into the document as one undoable edit, unless the text changed meanwhile.
fn replace() {
    let Some(j) = job() else { return };
    if file::editor_slice(j.range.min as usize, j.range.max as usize) != j.original {
        return show_problem("The document changed since you asked. Revise again.");
    }
    let revised = haven::revised(&j.answer, &j.original);
    let ed = app().editor.get();
    send(ed, EM_EXSETSEL, 0, &j.range as *const Range as isize);
    send(ed, EM_REPLACESEL, 1, wide(&revised).as_ptr() as isize);
    unsafe { DestroyWindow(WINDOW.load(Ordering::Relaxed)) };
}

pub unsafe extern "system" fn assist_proc(w: H, m: u32, wp: usize, lp: isize) -> isize {
    match m {
        WM_CREATE => create(w),
        WM_SIZE => layout(w),
        WM_DPICHANGED => {
            let dpi = wp & 0xFFFF;
            DPI.store(dpi as i32, Ordering::Relaxed);
            let (old, font) = (send(item(STATUS), WM_GETFONT, 0, 0) as H, app::ui_font(dpi as u32, false));
            controls(w).for_each(|c| {
                send(c, WM_SETFONT, font as usize, 0);
            });
            DeleteObject(old);
            place(w, &*(lp as *const Rect));
            layout(w); // also when that place is as large as before
        }
        WM_COMMAND => match (wp & 0xFFFF) as u16 {
            REVISE => start(),
            REPLACE => replace(),
            STOP => match job() {
                Some(j) if j.busy => j.stop.store(true, Ordering::Relaxed),
                _ => {
                    DestroyWindow(w);
                }
            },
            _ => {}
        },
        WM_ACTIVATE => {
            if !keep_focus(w, wp) {
                return DefWindowProcW(w, m, wp, lp);
            }
        }
        WM_GETMINMAXINFO => {
            let info = lp as *mut [i32; 10];
            (*info)[6] = scale(440);
            (*info)[7] = scale(320);
        }
        // Slyy Mailr's Haven card: paper, with the revision on white.
        WM_ERASEBKGND => return erase(w, wp as H, PAPER),
        WM_CTLCOLOREDIT => return colours(wp as H, INK, FIELD),
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
            let busy = job().is_some_and(|j| j.busy);
            let (text, back) = match lp as H {
                c if c == item(STATUS) && PROBLEM.load(Ordering::Relaxed) => (DANGER, PAPER),
                c if c == item(STATUS) => (MUTED, PAPER),
                c if c == item(RESULT) => (INK, FIELD),
                c if c == item(WORKING) => (INK, if busy { ACCENT } else { PAPER }),
                _ => (INK, PAPER),
            };
            return colours(wp as H, text, back);
        }
        // One blue button: Revise, the one Enter presses.
        WM_NOTIFY => {
            let from = core::ptr::read_unaligned(lp as *const NmHdr).from;
            if let Some(r) = draw_button(lp, from == item(REVISE), false, PAPER) {
                return r;
            }
        }
        WM_UPDATE => update(*Box::from_raw(lp as *mut Update)),
        WM_DESTROY => {
            live_region(item(STATUS), false);
            DeleteObject(send(item(STATUS), WM_GETFONT, 0, 0) as H); // made for this window in create()
            WINDOW.store(null_mut(), Ordering::Relaxed);
            net::discard::<Update>(w, WM_UPDATE);
            let j = JOB.swap(null_mut(), Ordering::Relaxed);
            if !j.is_null() {
                Box::from_raw(j).stop.store(true, Ordering::Relaxed);
            }
        }
        _ => return DefWindowProcW(w, m, wp, lp),
    }
    0
}

// The pipe: verified to be served by this user's Haven before anything is sent.

struct Pipe {
    h: H,
    pending: Vec<u8>,
}

impl Drop for Pipe {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.h) };
    }
}

/// Haven's pipe: HAVEN_SOCKET, else \\.\pipe\slyy-haven-<this user's SID>.
fn pipe_name() -> Result<String, String> {
    if let Some(name) = env("HAVEN_SOCKET") {
        return haven::local_pipe(&name).ok_or_else(|| "HAVEN_SOCKET is not a pipe on this computer.".into());
    }
    let token = token(unsafe { GetCurrentProcess() }, 1).ok_or("Windows did not tell who you are.")?;
    let mut s = null_mut();
    if unsafe { ConvertSidToStringSidW(first_sid(&token), &mut s) } == 0 {
        return Err("Windows did not tell who you are.".into());
    }
    let sid = narrow(unsafe { &from_ptr(s) });
    unsafe { LocalFree(s.cast()) };
    Ok(format!(r"\\.\pipe\slyy-haven-{sid}"))
}

/// A process's token information (1: user, 25: integrity level), 8-byte aligned.
fn token(process: H, class: u32) -> Option<Vec<u64>> {
    let mut t = null_mut();
    if unsafe { OpenProcessToken(process, 0x8, &mut t) } == 0 {
        return None;
    }
    let mut len = 0u32;
    unsafe { GetTokenInformation(t, class, null_mut(), 0, &mut len) };
    let mut buf = alloc::vec![0u64; (len as usize).div_ceil(8).max(1)];
    let ok = unsafe { GetTokenInformation(t, class, buf.as_mut_ptr().cast(), len, &mut len) } != 0;
    unsafe { CloseHandle(t) };
    ok.then_some(buf)
}

/// TOKEN_USER and TOKEN_MANDATORY_LABEL begin with the SID's address.
fn first_sid(buf: &[u64]) -> H {
    buf[0] as H
}

fn level(sid: H) -> u32 {
    unsafe { *GetSidSubAuthority(sid, (*GetSidSubAuthorityCount(sid) as u32).saturating_sub(1)) }
}

/// As havend's winpipe::verify_server: the pipe belongs to this user, its label is not below medium (or below
/// this process), and the process serving it runs as this user. Only then can it be Haven.
fn verify(h: H) -> Result<(), String> {
    let refuse = |why: &str| Err(format!("The Haven pipe is not trustworthy: {why}."));
    let me = token(unsafe { GetCurrentProcess() }, 1).ok_or("no user token")?;
    let own_level = token(unsafe { GetCurrentProcess() }, 25).map_or(0x2000, |t| level(first_sid(&t)));
    let (mut owner, mut sacl, mut sd) = (null_mut(), null_mut(), null_mut());
    let rc = unsafe { GetSecurityInfo(h, 6, 0x1 | 0x10, &mut owner, null_mut(), null_mut(), &mut sacl, &mut sd) };
    if rc != 0 {
        return refuse("its owner can't be read");
    }
    let mine = unsafe { EqualSid(owner, first_sid(&me)) } != 0;
    let mut label = 0x2000;
    let mut ace = null_mut();
    let mut i = 0;
    while !sacl.is_null() && unsafe { GetAce(sacl, i, &mut ace) } != 0 {
        if unsafe { *(ace as *const u8) } == 0x11 {
            label = level(unsafe { (ace as *mut u8).add(8) }.cast());
            break;
        }
        i += 1;
    }
    unsafe { LocalFree(sd) };
    if !mine {
        return refuse("it belongs to another user");
    }
    if label < own_level.min(0x2000) {
        return refuse("it was made at a lower integrity level");
    }
    let mut pid = 0u32;
    let process = unsafe {
        GetNamedPipeServerProcessId(h, &mut pid);
        OpenProcess(0x1000, 0, pid)
    };
    let theirs = (!process.is_null()).then(|| token(process, 1)).flatten();
    unsafe { CloseHandle(process) };
    match theirs {
        Some(t) if unsafe { EqualSid(first_sid(&t), first_sid(&me)) } != 0 => Ok(()),
        _ => refuse("another user serves it"),
    }
}

impl Pipe {
    fn connect() -> Result<Pipe, String> {
        let name = wide(&pipe_name()?);
        // SECURITY_SQOS_PRESENT, anonymous: Haven learns who connects from the pipe, not by impersonating Writer.
        let h = unsafe {
            CreateFileW(name.as_ptr(), GENERIC_READ | GENERIC_WRITE, 0, null_mut(), 3, 0x0010_0000, null_mut())
        };
        if h == INVALID {
            return Err(match unsafe { GetLastError() } {
                2 => "Slyy Haven is not running.".into(),
                231 => "Slyy Haven is busy. Try again in a moment.".into(),
                e => format!("Slyy Haven could not be reached: {}", error_text(e)),
            });
        }
        let pipe = Pipe { h, pending: Vec::new() };
        verify(h)?;
        Ok(pipe)
    }

    fn send(&self, id: i64, method: &str, params: Json) -> Result<(), String> {
        let line = haven::request(id, method, params);
        let mut done = 0u32;
        let ok = unsafe { WriteFile(self.h, line.as_ptr(), line.len() as u32, &mut done, null_mut()) } != 0;
        if ok && done as usize == line.len() {
            Ok(())
        } else {
            Err("Slyy Haven closed the connection.".into())
        }
    }

    /// The next line from Haven; `poll` runs every 20 ms while waiting (to send a cancel), and true from it ends the
    /// wait with `Other`.
    fn next(&mut self, poll: &mut dyn FnMut(&Pipe) -> bool) -> Result<Event, String> {
        let mut idle = 0u32;
        loop {
            if let Some(end) = self.pending.iter().position(|&b| b == b'\n') {
                let line: Vec<u8> = self.pending.drain(..=end).collect();
                let text = String::from_utf8_lossy(&line);
                return haven::event(text.trim_end()).ok_or_else(|| "Slyy Haven sent something unreadable.".into());
            }
            let mut available = 0u32;
            if unsafe { PeekNamedPipe(self.h, null_mut(), 0, null_mut(), &mut available, null_mut()) } == 0 {
                return Err("Slyy Haven closed the connection.".into());
            }
            if available == 0 {
                if poll(self) {
                    return Ok(Event::Other);
                }
                idle += 20;
                if idle > 600_000 {
                    return Err("Slyy Haven stopped answering.".into());
                }
                unsafe { Sleep(20) };
                continue;
            }
            idle = 0;
            let mut buf = alloc::vec![0u8; available.min(1 << 16) as usize];
            let mut read = 0u32;
            if unsafe { ReadFile(self.h, buf.as_mut_ptr(), buf.len() as u32, &mut read, null_mut()) } == 0 {
                return Err("Slyy Haven closed the connection.".into());
            }
            self.pending.extend_from_slice(&buf[..read as usize]);
            if self.pending.len() > 8 << 20 {
                return Err("Slyy Haven sent too much at once.".into());
            }
        }
    }

    /// The answer to request `id` (notifications before it are passed to `other`). Stop ends the wait at once,
    /// with the error STOPPED: a Haven that never answers does not keep the window busy.
    fn answer(&mut self, id: i64, other: &mut Vec<Event>, stopped: &dyn Fn() -> bool) -> Result<Json, String> {
        loop {
            match self.next(&mut |_| stopped())? {
                Event::Reply(n, reply) if n == id => {
                    return reply.map_err(|(code, message)| haven::explain(code, &message))
                }
                Event::Other if stopped() => return Err(STOPPED.into()),
                e => other.push(e),
            }
        }
    }

    fn hello(&mut self, stopped: &dyn Fn() -> bool) -> Result<Json, String> {
        self.send(1, "haven/initialize", haven::initialize(VERSION))?;
        let hello = self.answer(1, &mut Vec::new(), stopped)?;
        match hello.get("protocol").and_then(Json::str) {
            Some(protocol) if haven::compatible(protocol) => Ok(hello),
            _ => Err(haven::explain(-32001, "")),
        }
    }
}

/// For Settings: whether Haven answers, and which.
pub fn status() -> String {
    match Pipe::connect().and_then(|mut pipe| pipe.hello(&|| false)) {
        Ok(hello) => {
            let server = hello.get("server");
            let name = server.and_then(|s| s.get("name")).and_then(Json::str).unwrap_or("Haven");
            let version = server.and_then(|s| s.get("version")).and_then(Json::str).unwrap_or("");
            let protocol = hello.get("protocol").and_then(Json::str).unwrap_or(haven::PROTOCOL);
            format!("Connected ({name} {version}, {protocol})")
        }
        Err(e) => format!("Not connected: {e}"),
    }
}

/// How a wait for Haven ends when the user presses Stop.
const STOPPED: &str = "stopped";

/// The worker: hello, the grant (waiting for the user's decision in Haven), then the streamed revision.
fn revise(text: &str, instruction: &str, stop: &AtomicBool, tell: &dyn Fn(Update)) -> Result<Option<String>, String> {
    let stopped = || stop.load(Ordering::Relaxed);
    let mut pipe = Pipe::connect()?;
    pipe.hello(&stopped)?;
    let mut early = Vec::new();
    pipe.send(2, "grants/request", haven::grant())?;
    let grant = pipe.answer(2, &mut early, &stopped)?;
    let status = grant.get("status").and_then(Json::str);
    if status != Some("granted") && status != Some("pending") {
        return Err(haven::explain(-32003, ""));
    }
    if status == Some("pending") {
        let request = grant.get("request_id").and_then(Json::str).unwrap_or("").to_string();
        tell(Update::Status("Waiting for you to allow Writer in Slyy Haven...".into()));
        let allowed = loop {
            if stopped() {
                return Ok(Some("cancelled".into()));
            }
            // Stop ends the wait at once; the request stays in Haven for the user to decide later.
            let event = if early.is_empty() { pipe.next(&mut |_| stopped())? } else { early.remove(0) };
            if let Event::Decided { request: r, allowed } = event {
                if r == request {
                    break allowed;
                }
            }
        };
        if !allowed {
            return Err(haven::explain(-32003, ""));
        }
    }
    if stopped() {
        return Err(STOPPED.into()); // Stop came with the grant: the text stays here
    }
    tell(Update::Status("Writing...".into()));
    pipe.send(3, "chat/stream", haven::revise(text, instruction))?;
    // Stopped before Haven names the stream: closing the pipe is the only way left to tell it.
    let reply = pipe.answer(3, &mut early, &stopped)?;
    let stream = reply.get("stream_id").and_then(Json::str).unwrap_or("").to_string();
    // Stop sends chat/cancel once. Haven then finishes the stream with "cancelled"; if it has not within a second
    // or two (50 polls), Writer stops waiting for it.
    let mut since_cancel: Option<u32> = None;
    let mut cancel = |p: &Pipe| {
        if !stopped() {
            return false;
        }
        let waited = since_cancel.get_or_insert_with(|| {
            let _ = p.send(4, "chat/cancel", haven::cancel(&stream));
            0
        });
        *waited += 20;
        *waited > 1000
    };
    loop {
        match if early.is_empty() { pipe.next(&mut cancel)? } else { early.remove(0) } {
            Event::Delta { stream: s, text, finish, error } if s == stream => {
                if !text.is_empty() {
                    tell(Update::Text(text));
                }
                if let Some(finish) = finish {
                    return match error {
                        Some(e) if finish == "error" => Err(format!("The model could not finish: {e}")),
                        _ => Ok(Some(finish)),
                    };
                }
            }
            Event::Other if stopped() => return Err(STOPPED.into()),
            _ => {}
        }
    }
}
