#!/usr/bin/env python3
"""Writer's windows at every scale Windows offers, 100 to 200 %: each open window is told, as Windows does when it is
moved to another screen, that its scale changed. Then every control has its place, its text the right size, and nothing
is cut off or lies over something else.

usage: scripts/check_scale.py <debug Writer.exe> [folder for pictures]
No window, app, folder or setting of the user is touched (see desk.py). The scale of the screen itself stays: the frame
of a window and the fine lines of its buttons keep it."""

import ctypes
import ctypes.wintypes as w
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, str(pathlib.Path(__file__).parent))
from check_look import BRAND, TEXT  # noqa: E402
from desk import (  # noqa: E402
    REVISE, ROAMING, SETTINGS, Writer, class_of, gdi32, kernel32, on_own_desktop, picture, text_of, until, user32)

WM_TEST_DPI = 0x8006  # a debug build takes it for WM_DPICHANGED, which Windows delivers from no other program
SCALES = (96, 120, 144, 168, 192)
PRIMARY = "Export PDF", "Revise", "Save"  # semibold, on blue
kernel32.VirtualAllocEx.restype = ctypes.c_void_p
kernel32.VirtualAllocEx.argtypes = [w.HANDLE, ctypes.c_void_p, ctypes.c_size_t, w.DWORD, w.DWORD]
kernel32.WriteProcessMemory.argtypes = [w.HANDLE, ctypes.c_void_p, ctypes.c_void_p, ctypes.c_size_t, ctypes.c_void_p]
gdi32.CreateFontIndirectW.restype = w.HANDLE


def rect(h: int) -> w.RECT:
    r = w.RECT()
    user32.GetWindowRect(w.HWND(h), ctypes.byref(r))
    return r


def move_to_scale(writer: Writer, h: int, before: int, dpi: int) -> None:
    """What Windows sends a window whose scale changes: the scale, and the place where it would be as large as before
    (here no wider than the screen, as Windows draws nothing beyond it)."""
    r = rect(h)
    place = w.RECT(0, 0, min((r.right - r.left) * dpi // before, user32.GetSystemMetrics(0)),
                   (r.bottom - r.top) * dpi // before)
    handle = w.HANDLE(int(writer.process._handle))
    there = kernel32.VirtualAllocEx(handle, None, 16, 0x3000, 4)
    assert there and kernel32.WriteProcessMemory(handle, there, ctypes.byref(place), 16, None)
    user32.PostMessageW(h, WM_TEST_DPI, dpi | dpi << 16, there)


def wanted(text: str, dpi: int, width: int, heading=False, semibold=False) -> tuple:
    """How wide and tall `text` is in Windows' font for `dpi`, broken into lines of `width`."""
    font = (ctypes.c_char * 92)()
    user32.SystemParametersInfoForDpi(0x1F, 92, font, 0, dpi)
    if heading:
        ctypes.memmove(font, ctypes.byref(ctypes.c_int32(int(-11 * dpi / 96))), 4)
    if heading or semibold:
        ctypes.memmove(ctypes.byref(font, 16), ctypes.byref(ctypes.c_int32(600)), 4)
    dc = gdi32.CreateCompatibleDC(None)
    made = gdi32.CreateFontIndirectW(font)
    old = gdi32.SelectObject(dc, made)
    r = w.RECT(0, 0, width, 0)
    user32.DrawTextW(w.HDC(dc), text, -1, ctypes.byref(r), 0x400 | 0x10)  # DT_CALCRECT, DT_WORDBREAK
    gdi32.SelectObject(dc, old)
    gdi32.DeleteObject(w.HANDLE(made))
    gdi32.DeleteDC(w.HANDLE(dc))
    return r.right, r.bottom


def drawn(image, box) -> int:
    """How wide the ink in `box` is."""
    part = image.crop(box)
    ground = max(part.getcolors(1 << 24))[1]
    far = part.point(lambda v: v).convert("RGB")
    columns = [x for x in range(far.width)
               if any(sum(abs(a - b) for a, b in zip(far.getpixel((x, y)), ground)) > 120 for y in range(far.height))]
    return columns[-1] - columns[0] + 1 if columns else 0


def main(program: str, pictures: str = "") -> int:
    from PIL import Image
    user32.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
    folder = pathlib.Path(tempfile.mkdtemp(prefix="writer-"))
    shots = pathlib.Path(pictures) if pictures else folder / "pictures"
    shots.mkdir(parents=True, exist_ok=True)
    screen = user32.GetSystemMetrics(0) - 20, user32.GetSystemMetrics(1) - 80
    failures, scale_of = [], {}

    def check(what, wrong):
        print(f"{'FAIL' if wrong else 'ok  '} {what}" + (f"  {wrong}" if wrong else ""), flush=True)
        if wrong:
            failures.append(what)

    def boxes(h) -> dict:
        """The controls that show, each with its place inside the window."""
        origin = w.POINT(0, 0)
        user32.ClientToScreen(w.HWND(h), ctypes.byref(origin))
        found = {}
        for c in Writer.controls(h):
            r = rect(c)
            if user32.IsWindowVisible(w.HWND(c)) and r.right - r.left > 2:
                found[c] = (r.left - origin.x, r.top - origin.y, r.right - origin.x, r.bottom - origin.y)
        return found

    def look(name, h, dpi, first, first_dpi):
        time.sleep(0.4)
        picture(h, shots / f"{name}-{dpi * 100 // 96}.png")
        image = Image.open(shots / f"{name}-{dpi * 100 // 96}.png").convert("RGB")
        now, frame, client = boxes(h), rect(h), w.RECT()
        user32.GetClientRect(w.HWND(h), ctypes.byref(client))
        origin = w.POINT(0, 0)
        user32.ClientToScreen(w.HWND(h), ctypes.byref(origin))
        dx, dy = origin.x - frame.left, origin.y - frame.top
        called = {c: f"{class_of(c)} {text_of(c)[:20]!r}" for c in now}
        if name == "settings":
            wrong = {called[c]: (box, first[c]) for c, box in now.items()
                     if any(abs(a - b * dpi / first_dpi) > 2 for a, b in zip(box, first[c]))}
            check(f"{name} at {dpi * 100 // 96} %: every control is where it was, to scale", wrong)
        else:
            wrong = [called[c] for c, b in now.items()
                     if b[0] < 0 or b[1] < 0 or b[2] > client.right or b[3] > client.bottom]
            check(f"{name} at {dpi * 100 // 96} %: every control is inside the window", wrong)
        pairs = [(called[a], called[b]) for a in now for b in now if a < b
                 and min(now[a][2], now[b][2]) > max(now[a][0], now[b][0])
                 and min(now[a][3], now[b][3]) > max(now[a][1], now[b][1])]
        check(f"{name} at {dpi * 100 // 96} %: nothing lies over something else", pairs)
        wrong = {}
        for c, box in now.items():
            text, kind = text_of(c).replace("&", ""), class_of(c)
            if kind not in ("Static", "Button") or not text:
                continue
            tick = 22 * first_dpi // 96 if kind == "Button" and user32.GetWindowLongW(w.HWND(c), -16) & 0xE == 2 else 0
            style = text.isupper(), kind == "Button" and text in PRIMARY
            wide, tall = wanted(text, dpi, box[2] - box[0] - tick, *style)
            if wide > box[2] - box[0] - tick or tall > box[3] - box[1]:
                wrong[called[c]] = f"needs {wide} x {tall}, has {box[2] - box[0] - tick} x {box[3] - box[1]}"
            one_line = tall < 2 * wanted("x", dpi, 1000, *style)[1]
            # Windows draws nothing of a window that is off the screen.
            if one_line and box[2] <= min(client.right, screen[0]) and box[3] <= min(client.bottom, screen[1]):
                edge = 4 if kind == "Button" else 0
                seen = drawn(image, (box[0] + dx + tick + edge, box[1] + dy + edge, box[2] + dx - edge, box[3] + dy - edge))
                if abs(seen - wide) > max(4, wide * 0.08):
                    wrong[called[c]] = f"drawn {seen} wide instead of {wide}"
        check(f"{name} at {dpi * 100 // 96} %: every text has its size and fits", wrong)

    def lines(h) -> list:
        """How wide the first line of the text and of the page is drawn."""
        image, frame = Image.open(shots / "now.png").convert("RGB"), rect(h)
        found = []
        for c in Writer.controls(h):
            if class_of(c) == "RICHEDIT50W":
                r, dpi = rect(c), scale_of[h]
                found.append(drawn(image, (r.left - frame.left, r.top - frame.top, r.right - frame.left - 30 * dpi // 96,
                                           r.top - frame.top + (30 if not found else 50) * dpi // 96)))
        return found

    def margins(h) -> list:
        """The space left of the text, and left and right of the page, as at 100 %. The page's rules are as wide as it."""
        image, frame, dpi = Image.open(shots / "now.png").convert("L"), rect(h), scale_of[h]
        found = []
        for c in Writer.controls(h):
            if class_of(c) == "RICHEDIT50W":
                r, client = rect(c), w.RECT()
                user32.GetClientRect(w.HWND(c), ctypes.byref(client))  # without the scroll bar
                end = r.left + client.right
                right = min(end, user32.GetSystemMetrics(0))  # Windows draws nothing beyond the screen
                part = image.crop((r.left - frame.left + 2, r.top - frame.top + 2, right - frame.left - 2,
                                   r.bottom - frame.top - 2))
                dark = part.point(lambda v: 255 if v < 110 else 0).getbbox()
                found.append(dark[0] * 96 // dpi)
                if len(found) == 2 and right == end:
                    found.append((client.right - dark[2]) * 96 // dpi)
        return found

    def bars(h) -> tuple:
        """Whether a window has a scroll bar across and down."""
        style = user32.GetWindowLongW(w.HWND(h), -16)
        return bool(style & 0x100000), bool(style & 0x200000)

    data = folder / ROAMING / "Slyy Writer"
    data.mkdir(parents=True)
    (data / "brands.json").write_text(BRAND, encoding="utf-8")
    (folder / "letter.md").write_text(TEXT, encoding="utf-8")
    writer = Writer(program, folder, str(folder / "letter.md"))
    try:
        windows = {"writer": writer.main}
        for name, n, kind in (("settings", SETTINGS, "SlyyWriterSettings"), ("revise", REVISE, "SlyyWriterHaven")):
            writer.command(n)
            windows[name] = until(lambda: writer.window(kind), kind)
        settings = windows["settings"]
        until(lambda: "Checking" not in text_of(writer.item(settings, 101)), "Haven's status")
        user32.SendMessageW(writer.item(settings, 102), 0x186, 0, 0)
        writer.command(102 | 1 << 16, settings)
        until(lambda: text_of(writer.item(settings, 110)) == "Example GmbH", "the brand's form")
        for name, h in windows.items():
            user32.SetForegroundWindow(w.HWND(h))
            before = start = scale_of[h] = user32.GetDpiForWindow(w.HWND(h))
            first, first_bars = boxes(h), bars(h)
            if name == "writer":
                time.sleep(0.5)
                picture(h, shots / "now.png")
                first_lines, first_margins = lines(h), margins(h)
            for dpi in (*SCALES, start):
                move_to_scale(writer, h, before, dpi)
                look(name, h, dpi, first, start)
                before = scale_of[h] = dpi
                if name == "writer":
                    picture(h, shots / "now.png")
                    now, right = lines(h), [n * dpi // start for n in first_lines]
                    check(f"writer at {dpi * 100 // 96} %: the text and the page grow with it",
                          "" if all(abs(a - b) <= b * 0.08 for a, b in zip(now, right)) else f"{now} instead of {right}")
                    now = margins(h)
                    check(f"writer at {dpi * 100 // 96} %: their margins grow with them",
                          "" if all(abs(a - b) <= 4 for a, b in zip(now, first_margins))
                          else f"{now} instead of {first_margins}")
            if name == "writer":
                page = [c for c in Writer.controls(h) if class_of(c) == "RICHEDIT50W"][1]
                for what, text, bar in (("longer", "Text\n\n" * 200, True), ("shorter", "Text", False)):
                    writer.type(text)
                    until(lambda: bars(page)[1] == bar, "the page's scroll bar")
                    time.sleep(0.3)
                    picture(h, shots / "now.png")
                    now = margins(h)
                    check(f"writer: a {what} text, and the page keeps its margins",
                          "" if all(abs(a - b) <= 4 for a, b in zip(now, first_margins))
                          else f"{now} instead of {first_margins}")
                writer.type(TEXT)
            check(f"{name}: back on the first screen, as many scroll bars as before",
                  "" if bars(h) == first_bars else f"{bars(h)} instead of {first_bars}")
        writer.close()
        writer = None
    finally:
        if writer:
            writer.end()
        shutil.rmtree(folder, ignore_errors=True)
        subprocess.run(["reg", "delete", f"HKCU\\Software\\{folder.name}", "/f"], capture_output=True)
    print(f"{len(failures)} failed" if failures else "all passed")
    return bool(failures)


if __name__ == "__main__":
    sys.exit(main(*sys.argv[1:]) if "WRITER_CHECK_DESKTOP" in os.environ else on_own_desktop())
