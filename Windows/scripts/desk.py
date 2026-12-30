"""Writer on a desktop nobody sees, for the checks beside this file: starting it, its windows and controls, the
boxes it shows, and pictures of them. The debug build keeps its files and settings where WRITER_TEST_FOLDER and
WRITER_TEST_REGISTRY say, and writes what it would have opened to opened.txt."""

import ctypes
import ctypes.wintypes as w
import msvcrt
import os
import pathlib
import subprocess
import sys
import time
import zlib

user32 = ctypes.WinDLL("user32", use_last_error=True)
gdi32 = ctypes.WinDLL("gdi32")
kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
sys.stdout.reconfigure(errors="backslashreplace")  # what a check saw may hold letters the console does not have
for f, result, words in (
    (user32.SendMessageW, ctypes.c_ssize_t, (w.HWND, w.UINT, ctypes.c_size_t, ctypes.c_ssize_t)),
    (user32.GetMenu, w.HMENU, (w.HWND,)),
    (user32.PostMessageW, w.BOOL, (w.HWND, w.UINT, ctypes.c_size_t, ctypes.c_ssize_t)),
    (user32.GetWindowDC, w.HDC, (w.HWND,)),
    (user32.PrintWindow, w.BOOL, (w.HWND, w.HDC, w.UINT)),
    (user32.CreateDesktopW, w.HANDLE, (w.LPCWSTR, w.LPVOID, w.LPVOID, w.DWORD, w.DWORD, w.LPVOID)),
    (gdi32.CreateCompatibleDC, w.HDC, (w.HDC,)),
    (gdi32.CreateCompatibleBitmap, w.HBITMAP, (w.HDC, ctypes.c_int, ctypes.c_int)),
    (gdi32.SelectObject, w.HGDIOBJ, (w.HDC, w.HGDIOBJ)),
    (gdi32.GetDIBits, ctypes.c_int, (w.HDC, w.HBITMAP, w.UINT, w.UINT, w.LPVOID, w.LPVOID, w.UINT)),
):
    f.restype, f.argtypes = result, words

NEW, NEW_WINDOW, OPEN, SAVE, SAVE_AS, EXPORT, SETTINGS, CLOSE = range(1, 9)
UNDO, REDO, REVISE = 10, 11, 20
WM_COMMAND = 0x111
YES, NO, CANCEL = 6, 7, 2
ROAMING, LOCAL, DOWNLOADS = "3eb685db", "f1b32785", "374de290"  # the folders in WRITER_TEST_FOLDER


class StartupInfo(ctypes.Structure):
    _fields_ = [("cb", w.DWORD), ("reserved", w.LPWSTR), ("desktop", w.LPWSTR), ("title", w.LPWSTR),
                ("numbers", w.DWORD * 8), ("show", w.WORD), ("reserved2", w.WORD), ("reserved3", w.LPVOID),
                ("input", w.HANDLE), ("output", w.HANDLE), ("error", w.HANDLE)]


def on_own_desktop() -> int:
    """Runs the calling script again on a desktop of its own; its exit code."""
    name = f"writer-check-{os.getpid()}"
    desktop = user32.CreateDesktopW(name, None, None, 0, 0x10000000, None)
    assert desktop, ctypes.get_last_error()
    si = StartupInfo(desktop=name)
    si.cb = ctypes.sizeof(si)
    handles = [msvcrt.get_osfhandle(f.fileno()) for f in (sys.stdout, sys.stderr)]
    for h in handles:
        kernel32.SetHandleInformation(w.HANDLE(h), 1, 1)
    si.numbers[7] = 0x100  # STARTF_USESTDHANDLES
    si.output, si.error = handles
    pi = (w.HANDLE * 3)()
    line = subprocess.list2cmdline([sys.executable, "-I", *map(str, sys.argv)])
    env = "".join(f"{k}={v}\0" for k, v in dict(os.environ, WRITER_CHECK_DESKTOP=name).items()) + "\0"
    made = kernel32.CreateProcessW(None, ctypes.create_unicode_buffer(line), None, None, True, 0x400,
                                   ctypes.create_unicode_buffer(env), None, ctypes.byref(si), pi)
    assert made, ctypes.get_last_error()
    kernel32.WaitForSingleObject(w.HANDLE(pi[0]), 0xFFFFFFFF)
    result = w.DWORD()
    kernel32.GetExitCodeProcess(w.HANDLE(pi[0]), ctypes.byref(result))
    return result.value


def until(there, what: str, seconds: float = 20):
    """What `there` gives as soon as it is something."""
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        found = there()
        if found:
            return found
        time.sleep(0.03)
    raise AssertionError(f"waited in vain for {what}")


def text_of(h: int) -> str:
    n = user32.SendMessageW(h, 0xE, 0, 0)
    b = ctypes.create_unicode_buffer(n + 1)
    user32.SendMessageW(h, 0xD, n + 1, ctypes.addressof(b))
    return b.value


def class_of(h: int) -> str:
    b = ctypes.create_unicode_buffer(64)
    user32.GetClassNameW(w.HWND(h), b, 64)
    return b.value


class Writer:
    """One running Writer and its windows."""

    def __init__(self, program: pathlib.Path, folder: pathlib.Path, *args, **env):
        for_checks = b"WRITER_TEST_FOLDER" in pathlib.Path(program).read_bytes()
        assert for_checks, "a release build would use the real settings and texts"
        self.folder = folder
        self.process = subprocess.Popen(
            [program, *args],
            env={**os.environ, "WRITER_TEST_FOLDER": str(folder), "WRITER_TEST_REGISTRY": f"Software\\{folder.name}", **env})
        try:
            self.main = until(lambda: self.window("SlyyWriter", hidden=True), "Writer's window")
            self.edit = until(lambda: next((h for h in self.controls(self.main) if class_of(h) == "RICHEDIT50W"), 0),
                              "the editor")
        except BaseException:
            self.end()
            raise

    def windows(self, hidden=False) -> list:
        found = []

        @ctypes.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)
        def each(h, _):
            pid = w.DWORD()
            user32.GetWindowThreadProcessId(w.HWND(h), ctypes.byref(pid))
            if pid.value == self.process.pid and (hidden or user32.IsWindowVisible(w.HWND(h))):
                found.append(h)
            return True
        user32.EnumDesktopWindows(None, each, 0)
        return found

    def window(self, name: str, hidden=False) -> int:
        return next((h for h in self.windows(hidden) if class_of(h) == name), 0)

    @staticmethod
    def controls(h: int) -> list:
        found = []

        @ctypes.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)
        def each(c, _):
            found.append(c)
            return True
        user32.EnumChildWindows(w.HWND(h), each, 0)
        return found

    def item(self, h: int, control: int) -> int:
        return next(c for c in self.controls(h) if user32.GetDlgCtrlID(w.HWND(c)) == control)

    def command(self, n: int, h: int = 0) -> None:
        user32.PostMessageW(h or self.main, WM_COMMAND, n, 0)

    def type(self, text: str) -> None:
        """`text` in place of everything in the editor, as one edit."""
        b = ctypes.create_unicode_buffer(text)
        user32.SendMessageW(self.edit, 0xB1, 0, -1)
        user32.SendMessageW(self.edit, 0xC2, 1, ctypes.addressof(b))

    def text(self) -> str:
        return text_of(self.edit).replace("\r\n", "\n").replace("\r", "\n")

    def title(self) -> str:
        return text_of(self.main)

    def box(self, button: int = 0, seconds: float = 20) -> str:
        """The text of the box Writer shows, which is then answered with `button` (0: left open)."""
        h = until(lambda: self.window("#32770"), "a box", seconds)
        said = "\n".join(text_of(c) for c in self.controls(h) if class_of(c) == "Static" and text_of(c))
        if button:
            user32.PostMessageW(h, WM_COMMAND, button, 0)
            until(lambda: not user32.IsWindow(w.HWND(h)), "the box closing")
        return said

    def end(self) -> None:
        """Ends it at once, as a crash would."""
        self.process.kill()
        self.process.wait()

    def close(self, answer: int = NO) -> int:
        user32.PostMessageW(self.main, 0x10, 0, 0)
        for _ in range(200):
            if self.process.poll() is not None:
                return self.process.returncode
            if self.window("#32770"):
                self.box(answer)
            time.sleep(0.05)
        self.end()
        raise AssertionError("Writer did not close")


def picture(h: int, path: pathlib.Path) -> None:
    """A window as it draws itself, without the invisible frame around it. Windows often copies it before the last thing
    drawn has arrived, so this is the fullest of several pictures."""
    from PIL import Image
    r = w.RECT()
    user32.GetWindowRect(w.HWND(h), ctypes.byref(r))
    cx, cy = r.right - r.left, r.bottom - r.top
    dc = user32.GetWindowDC(h)
    memory = gdi32.CreateCompatibleDC(dc)
    bitmap = gdi32.CreateCompatibleBitmap(dc, cx, cy)
    gdi32.SelectObject(memory, bitmap)
    info = (ctypes.c_int32 * 10)(40, cx, -cy, 1 | 32 << 16)
    data = ctypes.create_string_buffer(cx * cy * 4)
    taken = []
    for _ in range(8):
        user32.PrintWindow(h, memory, 0)
        gdi32.GetDIBits(memory, bitmap, 0, cy, data, info, 0)
        taken.append(data.raw)
    fullest = max(set(taken), key=lambda pixels: len(zlib.compress(pixels, 1)))
    Image.frombuffer("RGB", (cx, cy), fullest, "raw", "BGRX", 0, 1).save(path)
    gdi32.DeleteObject(w.HANDLE(bitmap))
    gdi32.DeleteDC(w.HANDLE(memory))
    user32.ReleaseDC(w.HWND(h), w.HDC(dc))
