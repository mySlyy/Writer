//! Files: open and save without data loss (the encoding and line ends kept, writes atomic, changes on disk noticed),
//! recovery of unsaved text after a crash or shutdown, the app's folders, its settings and the .md association.

use super::app::{app, editor_text, markdown, markdown_of, set_editor_text, update_title};
use super::sys::*;
use alloc::{format, string::String, vec::Vec};
use core::sync::atomic::{AtomicBool, AtomicPtr, Ordering};
use writer::json::{obj, s, Json};
use writer::text::{decode, encode, fingerprint, not_utf8, Format, Problem};

/// Larger files are not opened: RichEdit would hold them, but no one writes Markdown this long.
const MAX_FILE: i64 = 64 << 20;

const FOLDERID_ROAMING: Guid = Guid(0x3EB685DB, 0x65F9, 0x4CF6, [0xA0, 0x3A, 0xE3, 0xEF, 0x65, 0x72, 0x9F, 0x3D]);
const FOLDERID_LOCAL: Guid = Guid(0xF1B32785, 0x6FBA, 0x4FCF, [0x9D, 0x55, 0x7B, 0x8E, 0x7F, 0x15, 0x70, 0x91]);
pub const FOLDERID_DOWNLOADS: Guid = Guid(0x374DE290, 0x123F, 0x4565, [0x91, 0x64, 0x39, 0xC4, 0x92, 0x5E, 0x46, 0x7B]);

/// Unsaved changes since the last recovery copy; the editor, for the panic handler.
static TOUCHED: AtomicBool = AtomicBool::new(false);
static EDITOR: AtomicPtr<core::ffi::c_void> = AtomicPtr::new(null_mut());

/// A known folder's path, with `sub` appended (created when missing).
pub fn known(id: &Guid, sub: &str) -> String {
    let mut p = null_mut();
    let mut path = String::new();
    if let Some(folder) = test("WRITER_TEST_FOLDER") {
        path = format!("{folder}\\{:08x}", id.0);
        unsafe { CreateDirectoryW(wide(&path).as_ptr(), null_mut()) };
    } else if unsafe { SHGetKnownFolderPath(id, 0, null_mut(), &mut p) } == 0 {
        path = narrow(unsafe { &from_ptr(p) });
    }
    unsafe { CoTaskMemFree(p.cast()) };
    for part in sub.split('\\').filter(|s| !s.is_empty()) {
        path = format!("{path}\\{part}");
        unsafe { CreateDirectoryW(wide(&path).as_ptr(), null_mut()) };
    }
    path
}

/// A file in %APPDATA%\Slyy Writer (brands.json, as Application Support/Slyy Writer on macOS).
pub fn data_file(name: &str) -> String {
    format!("{}\\{name}", known(&FOLDERID_ROAMING, "Slyy Writer"))
}

pub fn read(path: &str) -> Result<Vec<u8>, u32> {
    let h = unsafe { CreateFileW(wide(path).as_ptr(), GENERIC_READ, 1 | 4, null_mut(), 3, 0, null_mut()) };
    if h == INVALID {
        return Err(unsafe { GetLastError() });
    }
    let mut size = 0i64;
    let mut out = Vec::new();
    let mut result = Ok(());
    let sized = unsafe { GetFileSizeEx(h, &mut size) } != 0;
    if !sized || !(0..=MAX_FILE).contains(&size) {
        result = Err(if sized { 8 } else { unsafe { GetLastError() } }); // 8: ERROR_NOT_ENOUGH_MEMORY
    } else {
        out.resize(size as usize, 0);
        let mut done = 0u32;
        let ok = unsafe { ReadFile(h, out.as_mut_ptr(), size as u32, &mut done, null_mut()) };
        if ok == 0 || done as i64 != size {
            result = Err(unsafe { GetLastError() });
        }
    }
    unsafe { CloseHandle(h) };
    result.map(|_| out)
}

/// Writes a new file beside the old one, flushes it to disk, then puts it in the old one's place (keeping that
/// one's attributes and permissions): a failure at any point leaves the old file as it was, or, where ReplaceFileW
/// failed after taking it away (ERROR_UNABLE_TO_MOVE_REPLACEMENT), the new one beside it.
pub fn write_atomic(path: &str, bytes: &[u8]) -> Result<(), u32> {
    // A file of its own (CREATE_NEW, else the next name): one someone left under the name in a shared folder would
    // stay theirs.
    let (target, pid, mut n) = (wide(path), unsafe { GetCurrentProcessId() }, 0);
    let (temp_w, h) = loop {
        let temp_w = wide(&format!("{path}.{pid}-{n}.tmp"));
        let h = unsafe { CreateFileW(temp_w.as_ptr(), GENERIC_WRITE, 0, null_mut(), 1, 0x80, null_mut()) };
        n += 1;
        if h != INVALID || n == 100 || unsafe { GetLastError() } != 80 {
            break (temp_w, h); // 80: ERROR_FILE_EXISTS
        }
    };
    if h == INVALID {
        return Err(unsafe { GetLastError() });
    }
    let mut done = 0u32;
    let wrote = unsafe { WriteFile(h, bytes.as_ptr(), bytes.len() as u32, &mut done, null_mut()) } != 0
        && done as usize == bytes.len()
        && unsafe { FlushFileBuffers(h) } != 0;
    let error = unsafe { GetLastError() };
    unsafe { CloseHandle(h) };
    let placed = wrote
        && (unsafe { ReplaceFileW(target.as_ptr(), temp_w.as_ptr(), null(), 2, null_mut(), null_mut()) } != 0
            || unsafe { MoveFileExW(temp_w.as_ptr(), target.as_ptr(), 1 | 8) } != 0); // REPLACE_EXISTING | WRITE_THROUGH
    if placed {
        return Ok(());
    }
    let error = if wrote { unsafe { GetLastError() } } else { error };
    if !wrote || stamp(path).is_some() {
        unsafe { DeleteFileW(temp_w.as_ptr()) };
    }
    Err(error)
}

/// Moves the finished file `from` to `name` + `ending`, `name` 2 + `ending` and so on: over a file that ends with
/// `mark`, or as a new one. Never over another file, not even one that appeared while this one was made. The path it
/// got, or the path that failed and why.
pub fn place(from: &str, name: &str, ending: &str, mark: &[u8]) -> Result<String, (String, u32)> {
    let mut n = 1;
    loop {
        let to = if n == 1 { format!("{name}{ending}") } else { format!("{name} {n}{ending}") };
        let ours = read(&to).is_ok_and(|bytes| bytes.ends_with(mark));
        // MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH
        if unsafe { MoveFileExW(wide(from).as_ptr(), wide(&to).as_ptr(), ours as u32 | 8) } != 0 {
            return Ok(to);
        }
        let error = unsafe { GetLastError() };
        if ours || ![80, 183].contains(&error) {
            return Err((to, error)); // ERROR_FILE_EXISTS, ERROR_ALREADY_EXISTS
        }
        n += 1;
    }
}

/// The mark at the end of this document's exports: a hash of its path, or of this window for untitled text, so the
/// PDF does not say where the document is. A comment after the end of a PDF, which readers pass over.
pub fn export_mark() -> String {
    let path = app().path.borrow();
    let owner = if path.is_empty() { fingerprint(&wide(&own_id())) } else { file_key(&path) as u64 };
    format!("\n%Slyy Writer {owner:016x}\n")
}

/// The names of the files `pattern` (a folder and a wildcard) matches.
pub fn names(pattern: &str) -> Vec<String> {
    let (mut found, mut names) = ([0u16; 296], Vec::new());
    let h = unsafe { FindFirstFileW(wide(pattern).as_ptr(), &mut found) };
    let mut more = h != INVALID;
    while more {
        names.push(narrow(&found[22..]));
        more = unsafe { FindNextFileW(h, &mut found) } != 0;
    }
    if h != INVALID {
        unsafe { FindClose(h) };
    }
    names
}

/// A file's last write time and size, to notice changes made elsewhere.
pub fn stamp(path: &str) -> Option<[u32; 3]> {
    let mut data = [0u32; 9];
    let ok = unsafe { GetFileAttributesExW(wide(path).as_ptr(), 0, &mut data) } != 0;
    ok.then(|| [data[5], data[6], data[8]])
}

/// The document's name: the file's, without the extension, else "Untitled".
pub fn title() -> String {
    let path = app().path.borrow();
    let name = path.rsplit(['\\', '/']).next().unwrap_or("");
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    String::from(if stem.is_empty() { "Untitled" } else { stem })
}

// Every window is a process of its own and names its file in a window property, so a file that is open already
// is brought forward instead of being opened twice, as on macOS.

const OPEN_FILE: &str = "SlyyWriterFile";

/// The file's full path in capitals (as NTFS compares names), as a fingerprint; 0 for no file.
fn file_key(path: &str) -> usize {
    let path = wide(path);
    let n = unsafe { GetFullPathNameW(path.as_ptr(), 0, null_mut(), null_mut()) };
    let mut full = alloc::vec![0u16; n as usize];
    let n = unsafe { GetFullPathNameW(path.as_ptr(), n, full.as_mut_ptr(), null_mut()) };
    full.truncate(n as usize);
    if full.is_empty() {
        return 0;
    }
    unsafe { CharUpperBuffW(full.as_mut_ptr(), n) };
    (fingerprint(&full) as usize).max(1)
}

/// The window's file, and the property other windows look for.
fn set_path(path: &str) {
    let a = app();
    *a.path.borrow_mut() = path.into();
    unsafe { SetPropW(a.window.get(), wide(OPEN_FILE).as_ptr(), file_key(path) as H) };
}

/// Brings forward the window that has `path` open; false when none has.
fn bring_forward(path: &str) -> bool {
    let (key, class, name) = (file_key(path), wide("SlyyWriter"), wide(OPEN_FILE));
    if key == 0 {
        return false;
    }
    let mut w = null_mut();
    loop {
        w = unsafe { FindWindowExW(null_mut(), w, class.as_ptr(), null()) };
        if w.is_null() {
            return false;
        }
        if unsafe { GetPropW(w, name.as_ptr()) } as usize == key {
            break;
        }
    }
    unsafe {
        if IsIconic(w) != 0 {
            ShowWindow(w, 9); // SW_RESTORE
        }
        SetForegroundWindow(w);
    }
    true
}

/// Before a start: the file on the command line is open in another window, which comes forward instead.
pub fn open_elsewhere() -> bool {
    let args = arguments();
    args.get(1).is_some_and(|path| path != "--recover" && bring_forward(path))
}

/// After a start: the file given on the command line, or recovered text.
pub fn start() {
    EDITOR.store(app().editor.get(), Ordering::Relaxed);
    let args = arguments();
    match args.get(1).map(String::as_str) {
        Some("--recover") => {
            if let Some(file) = args.get(2) {
                recover(file);
            }
        }
        Some(path) => open_path(path),
        None => set_editor_text(""),
    }
    update_title();
}

fn arguments() -> Vec<String> {
    let mut n = 0;
    let argv = unsafe { CommandLineToArgvW(GetCommandLineW(), &mut n) };
    if argv.is_null() {
        return Vec::new();
    }
    let args = (0..n as usize).map(|i| narrow(unsafe { &from_ptr(*argv.add(i)) })).collect();
    unsafe { LocalFree(argv.cast()) };
    args
}

/// Another window: a new process, as every window is one.
pub fn spawn(args: &str) {
    let mut exe = [0u16; 1024];
    unsafe {
        GetModuleFileNameW(null_mut(), exe.as_mut_ptr(), 1024);
        ShellExecuteW(null_mut(), wide("open").as_ptr(), exe.as_ptr(), wide(args).as_ptr(), null(), 1);
    }
}

/// The text is about to be replaced or the window closed: unsaved changes are saved, discarded or kept (Cancel).
pub fn confirm_discard() -> bool {
    let a = app();
    if !a.dirty.get() {
        return true;
    }
    let question = format!("Do you want to save the changes to {}?", title());
    match ask(a.window.get(), &question, MB_YESNOCANCEL | MB_ICONWARNING) {
        IDYES => save(),
        IDNO => true,
        _ => false,
    }
}

pub fn new_document() {
    if confirm_discard() {
        let a = app();
        set_path("");
        a.format.set(Format::default());
        a.stamp.set(None);
        set_editor_text("");
        mark_saved();
    }
}

pub fn open() {
    if let Some(path) = dialog(false) {
        show(&path);
    }
}

/// A chosen or dropped file: its window brought forward when one has it open, else here if this window is blank,
/// else in a new one. Opening never closes a document, as on macOS.
pub fn show(path: &str) {
    if bring_forward(path) {
        return;
    }
    if is_blank() {
        open_path(path);
    } else {
        spawn(&format!("\"{path}\""));
    }
}

/// Reads a file into the editor: UTF-8 or UTF-16 as they are; other bytes in the ANSI code page, saved as UTF-8.
pub fn open_path(path: &str) {
    let a = app();
    let bytes = match read(path) {
        Ok(b) => b,
        Err(e) => return problem(&format!("{path} could not be opened.\n\n{}", error_text(e))),
    };
    let ansi = |b: &[u8]| {
        let n = unsafe { MultiByteToWideChar(0, 0, b.as_ptr(), b.len() as i32, null_mut(), 0) };
        let mut w = alloc::vec![0u16; n.max(0) as usize];
        unsafe { MultiByteToWideChar(0, 0, b.as_ptr(), b.len() as i32, w.as_mut_ptr(), n) };
        String::from_utf16_lossy(&w)
    };
    let (text, format) = match decode(&bytes) {
        Ok(found) => found,
        Err(Problem::NotUtf8) => {
            let note = "Parts of this file are not UTF-8: they were read in the Windows code page. The file will be \
                        saved as UTF-8.";
            ask(a.window.get(), note, MB_OK | MB_ICONINFO);
            not_utf8(&bytes, ansi)
        }
        Err(Problem::NotText) => return problem(&format!("{path} is not a text file.")),
    };
    set_path(path);
    a.format.set(format);
    a.stamp.set(stamp(path));
    set_editor_text(&text);
    mark_saved();
}

pub fn save() -> bool {
    let path = app().path.borrow().clone();
    if path.is_empty() {
        return save_as();
    }
    write_document(&path)
}

pub fn save_as() -> bool {
    dialog(true).is_some_and(|path| write_document(&path))
}

fn write_document(path: &str) -> bool {
    let a = app();
    let same_file = *a.path.borrow() == path;
    let now = stamp(path);
    if same_file && now.is_some() && now != a.stamp.get() {
        let question = format!("{} was changed by another program since it was opened. Replace it?", title());
        if ask(a.window.get(), &question, MB_YESNO | MB_ICONWARNING) != IDYES {
            return false;
        }
    }
    let bytes = encode(&markdown(), a.format.get());
    if let Err(e) = write_atomic(path, &bytes) {
        problem(&format!("{path} could not be saved. Your text is still here.\n\n{}", error_text(e)));
        return false;
    }
    set_path(path);
    a.stamp.set(stamp(path));
    mark_saved();
    true
}

fn mark_saved() {
    app().dirty.set(false);
    app().saved.set(fingerprint(&editor_text()));
    TOUCHED.store(false, Ordering::Relaxed);
    let _ = remove(&recovery_file(&own_id()));
    update_title();
}

/// After a pause in typing: back at the saved text, as after undoing every change, nothing is unsaved.
pub fn compare_saved() {
    let a = app();
    let changed = fingerprint(&editor_text()) != a.saved.get();
    if changed != a.dirty.get() {
        a.dirty.set(changed);
        update_title();
    }
}

fn remove(path: &str) -> bool {
    unsafe { DeleteFileW(wide(path).as_ptr()) != 0 }
}

pub fn problem(text: &str) {
    ask(app().window.get(), text, MB_OK | MB_ICONERROR);
}

/// In characters, with the end.
pub const LONGEST_PATH: usize = 0x8000;

/// The Open or Save As dialog.
fn dialog(save: bool) -> Option<String> {
    let mut file = alloc::vec![0u16; LONGEST_PATH];
    if save {
        let name = wide(&title());
        let n = name.len().min(1000);
        file[..n].copy_from_slice(&name[..n]);
    }
    let filter = wide("Markdown (*.md, *.markdown)\0*.md;*.markdown;*.mdown\0Text (*.txt)\0*.txt\0All files\0*.*\0");
    let ext = wide("md");
    let mut o: OpenFile = unsafe { core::mem::zeroed() };
    o.size = core::mem::size_of::<OpenFile>() as u32;
    o.owner = app().window.get();
    o.filter = filter.as_ptr();
    o.file = file.as_mut_ptr();
    o.max_file = LONGEST_PATH as u32;
    o.def_ext = ext.as_ptr();
    // OFN_EXPLORER | OFN_NOCHANGEDIR, and OFN_OVERWRITEPROMPT or OFN_FILEMUSTEXIST
    o.flags = 0x80000 | 0x8 | if save { 0x2 } else { 0x1000 };
    let show = if save { GetSaveFileNameW } else { GetOpenFileNameW };
    let ok = unsafe { show(&mut o) };
    (ok != 0).then(|| narrow(&file))
}

// Recovery: every 30 seconds while there are unsaved changes, the text goes to
// %LOCALAPPDATA%\Slyy Writer\Recovery\<id>.json. A lock file this process holds open says it is alive.

fn recovery_folder() -> String {
    known(&FOLDERID_LOCAL, "Slyy Writer\\Recovery")
}

fn recovery_file(id: &str) -> String {
    format!("{}\\{id}.json", recovery_folder())
}

fn own_id() -> String {
    static ID: AtomicPtr<String> = AtomicPtr::new(null_mut());
    let mut p = ID.load(Ordering::Relaxed);
    if p.is_null() {
        let id = format!("{}-{}", unsafe { GetCurrentProcessId() }, unsafe { GetTickCount64() });
        let lock = wide(&format!("{}\\{id}.lock", recovery_folder()));
        // FILE_FLAG_DELETE_ON_CLOSE, no sharing: gone with the process, and no one else can remove it.
        unsafe { CreateFileW(lock.as_ptr(), GENERIC_WRITE, 0, null_mut(), 2, 0x0400_0000 | 0x2, null_mut()) };
        p = alloc::boxed::Box::into_raw(alloc::boxed::Box::new(id));
        ID.store(p, Ordering::Relaxed);
    }
    unsafe { (*p).clone() }
}

pub fn touched() {
    TOUCHED.store(true, Ordering::Relaxed);
}

/// A recovery copy: the file, its time and size when the text was read or saved (for Save's check), the text.
fn record(path: &str, text: &str) -> Vec<u8> {
    let was = app().stamp.get().map_or(Json::Null, |t| Json::Arr(t.iter().map(|&n| Json::Num(n as f64)).collect()));
    obj([("path", s(path)), ("stamp", was), ("text", s(text))]).to_line().into_bytes()
}

/// The recovery copy, when the text changed since the last one.
pub fn keep() {
    if TOUCHED.swap(false, Ordering::Relaxed) && app().dirty.get() {
        let record = record(&app().path.borrow(), &markdown());
        let _ = write_atomic(&recovery_file(&own_id()), &record);
    }
}

/// From the panic handler: the editor's text, read straight from the control.
pub fn emergency() {
    static ONCE: AtomicBool = AtomicBool::new(false);
    let editor = EDITOR.load(Ordering::Relaxed);
    if editor.is_null() || ONCE.swap(true, Ordering::Relaxed) || !TOUCHED.load(Ordering::Relaxed) {
        return;
    }
    let text = markdown();
    // The file, unless the panic came while it was being changed.
    let path = app().path.try_borrow().map(|p| p.clone()).unwrap_or_default();
    let _ = write_atomic(&recovery_file(&own_id()), &record(&path, &text));
}

/// The window closes: no recovery copy is needed any more (the user saved or chose not to).
pub fn finish() {
    let _ = remove(&recovery_file(&own_id()));
}

/// Text left by a process that is gone: open it (in a window of its own), discard it, or keep it for later.
pub fn offer_recovery(window: H) {
    let folder = recovery_folder();
    let mut orphans = Vec::new();
    for name in names(&format!("{folder}\\*.json")) {
        let id = name.trim_end_matches(".json");
        let own = id == own_id();
        // A live process holds its lock open, and the lock cannot be removed.
        let lock = format!("{folder}\\{id}.lock");
        if !own && (remove(&lock) || stamp(&lock).is_none()) {
            orphans.push(format!("{folder}\\{name}"));
        }
    }
    for file in orphans {
        let Some((path, _, _)) = recovered(&file) else { continue };
        let name = if path.is_empty() { "an untitled document" } else { &path };
        let question = format!(
            "Slyy Writer found unsaved text from {name}. Open it?\n\nNo discards it, Cancel keeps it for later."
        );
        match ask(window, &question, MB_YESNOCANCEL | MB_ICONWARNING) {
            IDYES if takes_back(&path) => recover(&file),
            IDYES => spawn(&format!("--recover \"{file}\"")),
            IDNO => {
                remove(&file);
            }
            _ => {}
        }
    }
}

fn is_blank() -> bool {
    let a = app();
    a.path.borrow().is_empty() && !a.dirty.get() && editor_text().is_empty()
}

/// Whether text recovered for `path` comes back into this window, not a new one: the window holds nothing, or it
/// has that file open without changes (as when the file is opened again after a crash).
fn takes_back(path: &str) -> bool {
    let a = app();
    let own = a.path.borrow();
    !a.dirty.get() && if own.is_empty() { editor_text().is_empty() } else { file_key(&own) == file_key(path) }
}

/// A recovery copy's file, the time and size the text was based on, and the text.
fn recovered(file: &str) -> Option<(String, Option<[u32; 3]>, String)> {
    let v = Json::parse(&String::from_utf8_lossy(&read(file).ok()?))?;
    let n = |i: usize| Some(v.get("stamp")?.arr().get(i)?.num()? as u32);
    let was = n(0).zip(n(1)).zip(n(2)).map(|((a, b), c)| [a, b, c]);
    Some((v.get("path")?.str()?.into(), was, v.get("text")?.str()?.into()))
}

/// Opens recovered text as unsaved changes to its file (or as untitled text), then takes the copy over.
fn recover(file: &str) {
    let Some((path, was, text)) = recovered(file) else { return };
    let a = app();
    // Unless this window has the file open already, as it was saved.
    if !path.is_empty() && file_key(&path) != file_key(&a.path.borrow()) {
        set_path(&path);
        if let Ok((_, format)) = read(&path).map_err(|_| ()).and_then(|b| decode(&b).map_err(|_| ())) {
            a.format.set(format);
        }
        a.saved.set(0); // unknown: the file's text was never in this editor
    }
    if !path.is_empty() {
        // The file as the text knew it: Save asks before replacing what another program changed since.
        a.stamp.set(was);
    }
    set_editor_text(&text);
    a.dirty.set(true);
    touched();
    keep();
    remove(file);
    update_title();
}

// Settings: the default brand, as @AppStorage("defaultBrand") on macOS.

const KEY: &str = "Software\\Slyy\\Writer";

/// A key below HKEY_CURRENT_USER.
fn key(path: &str) -> Vec<u16> {
    wide(&test("WRITER_TEST_REGISTRY").map_or(path.into(), |root| format!("{root}\\{path}")))
}

pub fn default_brand() -> String {
    let mut buf = [0u16; 128];
    let mut n = 256u32;
    let (key, name) = (key(KEY), wide("DefaultBrand"));
    let rc = unsafe { RegGetValueW(HKCU, key.as_ptr(), name.as_ptr(), 2, null_mut(), buf.as_mut_ptr().cast(), &mut n) };
    if rc == 0 {
        narrow(&buf)
    } else {
        String::new()
    }
}

/// A number in the registry.
pub fn number(path: &str, name: &str) -> Option<u32> {
    let (mut value, mut n) = (0u32, 4u32);
    let into = &mut value as *mut u32 as H;
    let rc = unsafe { RegGetValueW(HKCU, key(path).as_ptr(), wide(name).as_ptr(), 0x10, null_mut(), into, &mut n) };
    (rc == 0).then_some(value) // 0x10: RRF_RT_REG_DWORD
}

pub fn set_default_brand(id: &str) {
    registry(KEY, "DefaultBrand", id);
}

fn registry(path: &str, name: &str, value: &str) -> bool {
    let v = wide(value);
    let name = (!name.is_empty()).then(|| wide(name));
    let name_ptr = name.as_ref().map_or(null(), |n| n.as_ptr());
    let rc = unsafe { RegSetKeyValueW(HKCU, key(path).as_ptr(), name_ptr, 1, v.as_ptr().cast(), v.len() as u32 * 2) };
    rc == 0
}

/// Offers Slyy Writer for .md files (Open with) and opens Windows' default apps page, where the user confirms it:
/// Windows lets no program make itself the default.
pub fn associate() -> bool {
    let mut exe = [0u16; 1024];
    unsafe { GetModuleFileNameW(null_mut(), exe.as_mut_ptr(), 1024) };
    let exe = narrow(&exe);
    let classes = "Software\\Classes";
    let caps = "Software\\Slyy\\Writer\\Capabilities";
    let mut ok = registry(&format!("{classes}\\SlyyWriter.md"), "", "Markdown document");
    ok &= registry(&format!("{classes}\\SlyyWriter.md\\DefaultIcon"), "", &format!("\"{exe}\",0"));
    ok &= registry(&format!("{classes}\\SlyyWriter.md\\shell\\open\\command"), "", &format!("\"{exe}\" \"%1\""));
    for ext in [".md", ".markdown"] {
        ok &= registry(&format!("{classes}\\{ext}\\OpenWithProgids"), "SlyyWriter.md", "");
        ok &= registry(&format!("{caps}\\FileAssociations"), ext, "SlyyWriter.md");
    }
    ok &= registry(caps, "ApplicationName", "Slyy Writer");
    ok &= registry(caps, "ApplicationDescription", "Markdown with a branded preview and PDF export");
    ok &= registry("Software\\RegisteredApplications", "Slyy Writer", caps);
    unsafe { SHChangeNotify(0x0800_0000, 0, null_mut(), null_mut()) }; // SHCNE_ASSOCCHANGED
    super::sys::open("ms-settings:defaultapps?registeredAppUser=Slyy%20Writer");
    ok
}

/// The document as Haven's revision replaces part of it: `text` for UTF-16 offsets `range` of the editor.
pub fn editor_slice(from: usize, to: usize) -> String {
    let text = editor_text();
    markdown_of(&text[from.min(text.len())..to.min(text.len())])
}
