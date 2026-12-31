//! Find, Find Next and Replace in the Markdown, with Windows' own dialogs. A search goes on from the other end of the
//! text; Replace All is one edit, which one Undo takes back.

use super::app::{app, editor_text};
use super::sys::*;
use alloc::{format, vec::Vec};
use core::cell::{Cell, UnsafeCell};

const DOWN: u32 = 1;
const WHOLE_WORD: u32 = 2;
const MATCH_CASE: u32 = 4;
const REPLACE: u32 = 0x10;
const REPLACE_ALL: u32 = 0x20;
const CLOSED: u32 = 0x40;
const LONGEST: usize = 256;

/// What the user looks for. The open dialog writes here, so it stays where it is; only the UI thread uses it.
struct Search {
    form: UnsafeCell<FindReplace>,
    what: UnsafeCell<[u16; LONGEST]>,
    with: UnsafeCell<[u16; LONGEST]>,
    dialog: Cell<H>,
    message: Cell<u32>,
}
unsafe impl Sync for Search {}

static SEARCH: Search = Search {
    form: UnsafeCell::new(FindReplace {
        size: size_of::<FindReplace>() as u32,
        owner: null_mut(),
        instance: null_mut(),
        flags: DOWN,
        what: null_mut(),
        with: null_mut(),
        // Documented as bytes, but Windows takes them as letters.
        what_size: LONGEST as u16,
        with_size: LONGEST as u16,
        data: 0,
        hook: null_mut(),
        template: null(),
    }),
    what: UnsafeCell::new([0; LONGEST]),
    with: UnsafeCell::new([0; LONGEST]),
    dialog: Cell::new(null_mut()),
    message: Cell::new(0),
};

/// The open dialog's message to the window. Its number is not known before the first dialog.
pub fn is_message(m: u32) -> bool {
    !SEARCH.dialog.get().is_null() && m == SEARCH.message.get()
}

/// Opens Find or, with `replace`, Replace, with the selected text (of one line) as what to look for.
pub fn show(replace: bool) {
    let open = SEARCH.dialog.replace(null_mut());
    if !open.is_null() {
        unsafe { DestroyWindow(open) };
    }
    let picked = selection();
    let text = editor_text();
    let picked = text.get(picked.min as usize..picked.max as usize).unwrap_or(&[]);
    unsafe {
        if !picked.is_empty() && picked.len() < LONGEST && !picked.contains(&13) {
            let what = &mut *SEARCH.what.get();
            what[..picked.len()].copy_from_slice(picked);
            what[picked.len()] = 0;
        }
        SEARCH.message.set(RegisterWindowMessageW(wide("commdlg_FindReplace").as_ptr()));
        let form = &mut *SEARCH.form.get();
        (form.owner, form.what, form.with) = (app().window.get(), SEARCH.what.get().cast(), SEARCH.with.get().cast());
        form.flags &= DOWN | WHOLE_WORD | MATCH_CASE;
        SEARCH.dialog.set(if replace { ReplaceTextW(form) } else { FindTextW(form) });
    }
}

/// F3, or Shift+F3 for the one before; without anything to look for, Find opens.
pub fn next(forward: bool) {
    if unsafe { (*SEARCH.what.get())[0] } == 0 {
        return show(false);
    }
    let flags = unsafe { (*SEARCH.form.get()).flags } & (WHOLE_WORD | MATCH_CASE);
    find(flags | if forward { DOWN } else { 0 });
}

/// A button of the dialog.
pub fn pressed() {
    let flags = unsafe { (*SEARCH.form.get()).flags };
    if flags & CLOSED != 0 {
        SEARCH.dialog.set(null_mut());
    } else if flags & REPLACE_ALL != 0 {
        replace_all(flags | DOWN);
    } else {
        // Replace changes the match that is selected, then goes to the next; without one it only goes there.
        let at = selection();
        if flags & REPLACE != 0 && at.max > at.min && search(flags | DOWN, at.min, at.max) == Some(at) {
            send(app().editor.get(), EM_REPLACESEL, 1, SEARCH.with.get() as isize);
        }
        find(if flags & REPLACE != 0 { flags | DOWN } else { flags });
    }
}

fn selection() -> Range {
    let mut at = Range::default();
    send(app().editor.get(), EM_EXGETSEL, 0, &mut at as *mut Range as isize);
    at
}

/// The first match from `from` on (without DOWN: the last one before it), as far as `to`.
fn search(flags: u32, from: i32, to: i32) -> Option<Range> {
    let mut f =
        FindText { range: Range { min: from, max: to }, text: SEARCH.what.get().cast(), found: Range::default() };
    let flags = (flags & (DOWN | WHOLE_WORD | MATCH_CASE)) as usize;
    let at = send(app().editor.get(), EM_FINDTEXTEXW, flags, &mut f as *mut FindText as isize);
    (at >= 0).then_some(f.found)
}

/// Selects the next match after the selection, or says that there is none.
fn find(flags: u32) {
    let (now, end) = (selection(), editor_text().len() as i32);
    let found = if flags & DOWN != 0 {
        search(flags, now.max, -1).or_else(|| search(flags, 0, -1))
    } else {
        search(flags, now.min, 0).or_else(|| search(flags, end, 0))
    };
    match found {
        Some(at) => {
            send(app().editor.get(), EM_EXSETSEL, 0, &at as *const Range as isize);
            send(app().editor.get(), EM_SCROLLCARET, 0, 0);
        }
        None => nothing(),
    }
}

fn nothing() {
    let dialog = SEARCH.dialog.get();
    let owner = if dialog.is_null() { app().window.get() } else { dialog };
    let what = narrow(unsafe { &*SEARCH.what.get() });
    ask(owner, &format!("\"{what}\" is not in this document."), MB_OK | MB_ICONINFO);
}

/// Every match replaced: the text from the first to the last of them is put in anew, as one edit.
fn replace_all(flags: u32) {
    let (text, mut found) = (editor_text(), Vec::new());
    while let Some(at) = search(flags, found.last().map_or(0, |r: &Range| r.max), -1).filter(|at| at.max > at.min) {
        found.push(at);
    }
    let (Some(first), Some(last)) = (found.first(), found.last()) else { return nothing() };
    let all = Range { min: first.min, max: last.max };
    let with = unsafe { &*SEARCH.with.get() };
    let with = &with[..with.iter().position(|&c| c == 0).unwrap_or(LONGEST)];
    let (mut new, mut at) = (Vec::new(), all.min);
    for r in &found {
        new.extend_from_slice(&text[at as usize..r.min as usize]);
        new.extend_from_slice(with);
        at = r.max;
    }
    new.push(0);
    let editor = app().editor.get();
    send(editor, EM_EXSETSEL, 0, &all as *const Range as isize);
    send(editor, EM_REPLACESEL, 1, new.as_ptr() as isize);
}
