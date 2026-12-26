//! Slyy Writer for Windows: Markdown on the left, the branded page on the right, PDF export, brands in Settings, and
//! revisions through Slyy Haven. Plain Win32 and RichEdit, without the C runtime's startup or Rust's std: the
//! portable part is the `writer` library, this is the window around it.

#![no_std]
#![no_main]
#![windows_subsystem = "windows"]

extern crate alloc;

mod win {
    pub mod app;
    pub mod assist;
    pub mod file;
    pub mod net;
    pub mod page;
    pub mod settings;
    pub mod sys;
}

use core::alloc::{GlobalAlloc, Layout};
use win::sys::*;

/// The process heap (16-byte aligned blocks, more than any type here needs).
struct Heap;

unsafe impl GlobalAlloc for Heap {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if l.align() > 16 {
            null_mut()
        } else {
            HeapAlloc(GetProcessHeap(), 0, l.size())
        }
    }

    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        if l.align() > 16 {
            null_mut()
        } else {
            HeapAlloc(GetProcessHeap(), 8, l.size())
        }
    }

    unsafe fn dealloc(&self, p: *mut u8, _: Layout) {
        HeapFree(GetProcessHeap(), 0, p);
    }

    unsafe fn realloc(&self, p: *mut u8, _: Layout, size: usize) -> *mut u8 {
        HeapReAlloc(GetProcessHeap(), 0, p, size)
    }
}

#[global_allocator]
static HEAP: Heap = Heap;

/// A bug: the text goes to the recovery folder, as it does every 30 seconds, then the process ends.
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    win::file::emergency();
    unsafe { ExitProcess(3) }
}

/// Tells the linker floating point is used (the C runtime's startup would).
#[no_mangle]
static _fltused: i32 = 0;

/// The prebuilt core and alloc name the C++ personality routine in their cleanup tables. Nothing ever unwinds
/// here (a panic ends the process), so the only callers are crashes, and for those there is nothing to run:
/// keep searching, which ends in the system's crash handling.
#[no_mangle]
extern "C" fn __CxxFrameHandler3(_: usize, _: usize, _: usize, _: usize) -> i32 {
    1
}

#[no_mangle]
extern "system" fn start() -> ! {
    // DLLs that Windows loads later by name (WindowsCodecs, say) also come from System32 only, never from the
    // folder Writer was started in (such as Downloads).
    unsafe {
        SetDefaultDllDirectories(0x800); // LOAD_LIBRARY_SEARCH_SYSTEM32
        ExitProcess(win::app::run())
    }
}
