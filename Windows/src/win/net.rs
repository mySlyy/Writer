//! The web, for the page's pictures and Settings' Refresh Colours: WinHTTP on worker threads, GDI+ to decode a
//! logo. Results reach the window as posted messages; nothing here touches the UI.

use super::app::{app, WM_PICTURE};
use super::{page, sys::*};
use alloc::{boxed::Box, string::String, vec::Vec};
use core::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};

/// Runs `job` on a new thread; false when none could be made.
pub fn thread(job: impl FnOnce() + Send + 'static) -> bool {
    type Job = Box<dyn FnOnce() + Send>;
    unsafe extern "system" fn run(p: H) -> u32 {
        Box::from_raw(p as *mut Job)();
        0
    }
    let job: *mut Job = Box::into_raw(Box::new(Box::new(job)));
    let h = unsafe { CreateThread(null_mut(), 0, run, job.cast(), 0, null_mut()) };
    if h.is_null() {
        drop(unsafe { Box::from_raw(job) });
    } else {
        unsafe { CloseHandle(h) };
    }
    !h.is_null()
}

/// Hands `value` to a window's thread (lParam: the Box); dropped here if the window is gone.
pub fn post<T>(window: usize, message: u32, value: T) {
    let p = Box::into_raw(Box::new(value));
    if unsafe { PostMessageW(window as H, message, 0, p as isize) } == 0 {
        drop(unsafe { Box::from_raw(p) });
    }
}

/// For WM_DESTROY: frees what `post` sent that the window will never handle (DestroyWindow drops those messages).
pub fn discard<T>(window: H, message: u32) {
    let mut m = unsafe { core::mem::zeroed::<Msg>() };
    while unsafe { PeekMessageW(&mut m, window, message, message, PM_REMOVE) } != 0 {
        drop(unsafe { Box::from_raw(m.lp as *mut T) });
    }
}

fn scheme(url: &str, scheme: &str) -> bool {
    url.get(..scheme.len()).is_some_and(|s| s.eq_ignore_ascii_case(scheme))
}

/// https anywhere, plain http only to this machine (no network in between to rewrite a page or a logo). macOS
/// gives the Mac app the same rule through App Transport Security.
pub fn allowed(url: &str) -> bool {
    scheme(url, "https://") || (scheme(url, "http://") && writer::web::loopback(&writer::web::host(url)))
}

/// A GET of an allowed URL: the body of a 2xx answer of at most `limit` bytes, else None. WinHTTP follows
/// redirects, but by default never from https to http, and plain http here is never redirected.
fn fetch(url: &str, limit: usize) -> Option<Vec<u8>> {
    if !allowed(url) {
        return None;
    }
    let secure = scheme(url, "https://");
    let rest = &url[if secure { 8 } else { 7 }..];
    let rest = rest.split('#').next().unwrap_or("");
    let split = rest.find(['/', '?']).unwrap_or(rest.len());
    let authority = rest[..split].rsplit_once('@').map_or(&rest[..split], |a| a.1);
    let path = match &rest[split..] {
        "" => String::from("/"),
        p if p.starts_with('?') => alloc::format!("/{p}"),
        p => String::from(p),
    };
    let (host, port) = match authority.rfind(':').filter(|i| !authority[*i..].contains(']')) {
        Some(i) => (&authority[..i], authority[i + 1..].parse().ok()?),
        None => (authority, if secure { 443 } else { 80 }),
    };
    let host = host.trim_start_matches('[').trim_end_matches(']');
    let agent = wide("Mozilla/5.0 (Windows NT 10.0) SlyyWriter");
    let mut body = Vec::new();
    let mut ok = false;
    unsafe {
        let session = WinHttpOpen(agent.as_ptr(), 4, null(), null(), 0); // WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY
        WinHttpSetTimeouts(session, 10_000, 10_000, 20_000, 20_000);
        let connection = WinHttpConnect(session, wide(host).as_ptr(), port, 0);
        let flags = if secure { 0x0080_0000 } else { 0 }; // WINHTTP_FLAG_SECURE
        let request =
            WinHttpOpenRequest(connection, wide("GET").as_ptr(), wide(&path).as_ptr(), null(), null(), null(), flags);
        if !request.is_null() && !secure {
            let never = 0u32; // WINHTTP_OPTION_REDIRECT_POLICY_NEVER
            WinHttpSetOption(request, 88, (&never as *const u32).cast(), 4); // WINHTTP_OPTION_REDIRECT_POLICY
        }
        if !request.is_null()
            && WinHttpSendRequest(request, null(), 0, null_mut(), 0, 0, 0) != 0
            && WinHttpReceiveResponse(request, null_mut()) != 0
        {
            let (mut status, mut n) = (0u32, 4u32);
            let query = 19 | 0x2000_0000; // WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER
            WinHttpQueryHeaders(request, query, null(), (&mut status as *mut u32).cast(), &mut n, null_mut());
            ok = (200..300).contains(&status);
            let mut buf = [0u8; 16 * 1024];
            while ok {
                let mut read = 0u32;
                if WinHttpReadData(request, buf.as_mut_ptr(), buf.len() as u32, &mut read) == 0 {
                    ok = false;
                } else if read == 0 {
                    break;
                } else if body.len() + read as usize > limit {
                    ok = false;
                } else {
                    body.extend_from_slice(&buf[..read as usize]);
                }
            }
        }
        for h in [request, connection, session] {
            if !h.is_null() {
                WinHttpCloseHandle(h);
            }
        }
    }
    ok.then_some(body)
}

// A page can name thousands of web pictures of up to 8 MB each: a few download at a time, and past 32 MB kept no
// more are downloaded (they show their alt text). Both only change on the UI thread.
static FETCHING: AtomicUsize = AtomicUsize::new(0);
static WAITING: AtomicBool = AtomicBool::new(false);

/// A web picture for the page: from the cache, else None now and a download that renders the page again.
pub fn picture(url: &str) -> Option<Vec<u8>> {
    let a = app();
    if let Some((_, bytes)) = a.pictures.borrow().iter().find(|p| p.0 == url) {
        return bytes.clone();
    }
    let kept: usize = a.pictures.borrow().iter().filter_map(|p| p.1.as_ref().map(Vec::len)).sum();
    if kept >= 32 << 20 {
        return None;
    }
    if FETCHING.load(Ordering::Relaxed) >= 4 {
        WAITING.store(true, Ordering::Relaxed); // asked for again when a download ends
        return None;
    }
    a.pictures.borrow_mut().push((url.into(), None));
    let (url, window) = (String::from(url), a.window.get() as usize);
    let started = thread(move || {
        let bytes = fetch(&url, 8 << 20);
        post(window, WM_PICTURE, (url, bytes));
    });
    if started {
        FETCHING.fetch_add(1, Ordering::Relaxed);
    }
    None
}

pub fn arrived((url, bytes): (String, Option<Vec<u8>>)) {
    FETCHING.fetch_sub(1, Ordering::Relaxed);
    let got = bytes.is_some();
    if let Some(slot) = app().pictures.borrow_mut().iter_mut().find(|p| p.0 == url) {
        slot.1 = bytes;
    }
    if got || WAITING.swap(false, Ordering::Relaxed) {
        page::render();
    }
}

/// A GDI+ image of PNG, JPEG, GIF or BMP bytes, given to `use_it` (the stream must outlive the image).
pub fn with_image<T>(bytes: &[u8], use_it: impl FnOnce(H) -> T) -> Option<T> {
    writer::brand::logo_size(bytes)?;
    // 0 not started, 1 starting, 2 ready: a second thread waits, as GDI+ refuses images before it has started.
    static GDIPLUS: AtomicU8 = AtomicU8::new(0);
    if GDIPLUS.compare_exchange(0, 1, Ordering::SeqCst, Ordering::SeqCst).is_ok() {
        let mut token = 0usize;
        unsafe { GdiplusStartup(&mut token, &[1, 0, 0], null_mut()) };
        GDIPLUS.store(2, Ordering::SeqCst);
    }
    while GDIPLUS.load(Ordering::SeqCst) != 2 {
        unsafe { Sleep(1) };
    }
    let stream = unsafe { SHCreateMemStream(bytes.as_ptr(), bytes.len() as u32) };
    if stream.is_null() {
        return None;
    }
    let mut image = null_mut();
    let result = (unsafe { GdipCreateBitmapFromStream(stream, &mut image) } == 0).then(|| {
        // The size GDI+ found, which may differ from what the header walk read.
        let (mut w, mut h) = (0u32, 0u32);
        unsafe {
            GdipGetImageWidth(image, &mut w);
            GdipGetImageHeight(image, &mut h);
        }
        let r = writer::brand::sane_size(w, h).then(|| use_it(image));
        unsafe { GdipDisposeImage(image) };
        r
    });
    unsafe { super::app::com::<unsafe extern "system" fn(H) -> u32>(stream, 2)(stream) };
    result.flatten()
}

/// A logo's pixels as 0xRRGGBBAA (premultiplied), scaled to at most 256 px as the macOS app reads them.
pub fn pixels(bytes: &[u8]) -> Option<Vec<u32>> {
    with_image(bytes, |image| unsafe {
        let (mut w, mut h) = (0u32, 0u32);
        GdipGetImageWidth(image, &mut w);
        GdipGetImageHeight(image, &mut h);
        if w == 0 || h == 0 {
            return None;
        }
        let s = (256.0 / w.max(h) as f32).min(1.0);
        let (tw, th) = (((w as f32 * s) as u32).max(1), ((h as f32 * s) as u32).max(1));
        let mut thumb = null_mut();
        if GdipGetImageThumbnail(image, tw, th, &mut thumb, null_mut(), null_mut()) != 0 {
            return None;
        }
        let mut data: BitmapData = core::mem::zeroed();
        let mut out = Vec::with_capacity((tw * th) as usize);
        if GdipBitmapLockBits(thumb, &[0, 0, tw as i32, th as i32], 1, 0xE200B, &mut data) == 0 {
            for y in 0..th as usize {
                let row = data.scan0.offset(y as isize * data.stride as isize) as *const u32;
                out.extend((0..tw as usize).map(|x| (*row.add(x)).rotate_left(8)));
                // ARGB to RGBA
            }
            GdipBitmapUnlockBits(thumb, &mut data);
        }
        GdipDisposeImage(thumb);
        (!out.is_empty()).then_some(out)
    })
    .flatten()
}

/// The website as WriterKit's WebsiteColours reads it. An https page's stylesheets, scripts and logo must be
/// https too, so a page on the web cannot point Writer at this machine.
struct Web(bool);

impl Web {
    fn get(&self, url: &str, limit: usize) -> Option<Vec<u8>> {
        (!self.0 || scheme(url, "https://")).then(|| fetch(url, limit))?
    }
}

impl writer::web::Site for Web {
    fn fetch(&mut self, url: &str) -> Option<String> {
        self.get(url, 4 << 20).map(|b| String::from_utf8_lossy(&b).into_owned())
    }

    fn pixels(&mut self, url: &str) -> Option<Vec<u32>> {
        pixels(&self.get(url, 8 << 20)?)
    }
}

pub fn website_colours(url: &str) -> Option<[String; 3]> {
    writer::web::colours(&mut Web(scheme(url, "https://")), url)
}
