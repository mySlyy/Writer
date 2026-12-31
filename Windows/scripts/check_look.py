#!/usr/bin/env python3
"""Writer's windows in light, dark and a contrast theme: every window follows Windows' setting, also while it is open,
text keeps enough contrast, and nothing is cut off. Windows' own contrast theme is not switched on, as it would change
the whole screen: Writer is told that there is one, and must then draw nothing in a colour of its own.

usage: scripts/check_look.py <debug Writer.exe> [folder for pictures]
No window, app, folder or setting of the user is touched (see desk.py)."""

import ctypes
import ctypes.wintypes as w
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import time
import winreg

sys.path.insert(0, str(pathlib.Path(__file__).parent))
from desk import (  # noqa: E402
    REVISE, ROAMING, SETTINGS, Writer, class_of, on_own_desktop, picture, text_of, until, user32)

PERSONAL = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"
TEXT = """# Quarterly letter

Dear *Ms Example*, the **figures** are in the [report](https://example.com).

- Revenue grew by 4 %
- Costs stayed `flat`

> Überblick, 文書, Ελλάδα

| Month | Sum |
|---|---|
| May | 12 |
"""
BRAND = """[{"id":"A","name":"Example GmbH","website":"example.com","primary":"#0B3D2E","secondary":"#8A5A00",
"ink":"#1A1A1A","bodyFont":"Segoe UI","monoFont":"Consolas","logoURL":"","footerLines":["Example GmbH"],"footerRight":["n/N"]}]"""


# Writer's grounds, edges, blue and red, light and dark (src/win/look.rs).
OWN = {(0xF4, 0xF4, 0xF2), (0x20, 0x20, 0x20), (0x2D, 0x2D, 0x2D), (0x2B, 0x3B, 0xFF), (0x53, 0x61, 0xFF),
       (0xC0, 0x26, 0x1B), (0xFF, 0x8A, 0x80)}


def luminance(c) -> float:
    r, g, b = ((v / 255 / 12.92) if v <= 10 else ((v / 255 + 0.055) / 1.055) ** 2.4 for v in c)
    return 0.2126 * r + 0.7152 * g + 0.0722 * b


def contrast(a, b) -> float:
    a, b = sorted((luminance(a), luminance(b)))
    return (b + 0.05) / (a + 0.05)


def look(image, box) -> tuple:
    """The commonest colour in `box`, and the contrast of the strongest colour on it."""
    colours = image.crop(box).getcolors(1 << 24)
    ground = max(colours)[1]
    return ground, max(contrast(ground, c) for _, c in colours)


def main(program: str, pictures: str = "") -> int:
    from PIL import Image
    user32.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
    folder = pathlib.Path(tempfile.mkdtemp(prefix="writer-"))
    shots = pathlib.Path(pictures) if pictures else folder / "pictures"
    shots.mkdir(parents=True, exist_ok=True)
    failures = []

    def check(what, ok, seen=""):
        print(f"{'ok  ' if ok else 'FAIL'} {what}" + ("" if ok else f"  [{seen}]"), flush=True)
        if not ok:
            failures.append(what)

    def theme(light: int) -> None:
        with winreg.CreateKey(winreg.HKEY_CURRENT_USER, rf"Software\{folder.name}\{PERSONAL}") as key:
            winreg.SetValueEx(key, "AppsUseLightTheme", 0, winreg.REG_DWORD, light)

    def shoot(h, name):
        picture(h, shots / f"{name}.png")
        return Image.open(shots / f"{name}.png").convert("RGB")

    def inside(h, c) -> tuple:
        """A control's box in the picture of its window."""
        a, b = w.RECT(), w.RECT()
        user32.GetWindowRect(w.HWND(h), ctypes.byref(a))
        user32.GetWindowRect(w.HWND(c), ctypes.byref(b))
        return b.left - a.left, b.top - a.top, b.right - a.left, b.bottom - a.top

    def unreadable(h, name, dark) -> dict:
        """The controls with text that are not on the ground of their theme or not readable, in a new picture."""
        image, bad = shoot(h, name), {}
        for c in Writer.controls(h):
            box = inside(h, c)
            if not user32.IsWindowVisible(w.HWND(c)) or box[2] - box[0] < 8 or not user32.IsWindowEnabled(w.HWND(c)):
                continue
            kind, text = class_of(c), text_of(c)
            if not text or kind == "ListBox" or c == paper:
                continue
            ground, strongest = look(image, box)
            blue = ground[2] > 200 and ground[0] < 100
            fine = strongest >= 4.5 and (blue or (luminance(ground) < 0.1) == dark)
            bad[f"{kind} {text[:24]!r}"] = None if fine else f"{ground} {strongest:.1f}"
        return bad

    def own_colours(h, name) -> list:
        """The colours of Writer's own that a window shows."""
        found = {c for _, c in Image.open(shots / f"{name}.png").convert("RGB").getcolors(1 << 24)}
        return sorted(found & OWN)

    def read(h, name, dark):
        """Every control of a window is readable. Windows fades a control from one look to the other, and a picture can
        miss what is just being drawn: only what stays wrong is a defect."""
        for _ in range(6):
            time.sleep(0.5)
            found = unreadable(h, name, dark)
            if not any(found.values()):
                break
        for what, wrong in found.items():
            check(f"{name}: {what} is readable", not wrong, wrong)
        if name.startswith("contrast") and h != writer.main:  # a brand's colours stay in the text
            check(f"{name}: no colour of Writer's own", not own_colours(h, name), own_colours(h, name))

    data = folder / ROAMING / "Slyy Writer"
    data.mkdir(parents=True)
    (data / "brands.json").write_text(BRAND, encoding="utf-8")
    (folder / "letter.md").write_text(TEXT, encoding="utf-8")
    writer = None
    try:
        # In a contrast theme "dark apps" says nothing: Writer takes Windows' colours, which here are black on white.
        for name, light, env in (("light", 1, {}), ("dark", 0, {}), ("contrast", 0, {"WRITER_TEST_CONTRAST": "1"})):
            dark, then = name == "dark", name == "light"
            theme(light)
            writer = Writer(program, folder, str(folder / "letter.md"), **env)
            panes = until(lambda: [p for p in [[c for c in writer.controls(writer.main) if class_of(c) == "RICHEDIT50W"]]
                                   if len(p) == 2], "both panes")[0]
            paper = panes[1]
            until(lambda: text_of(paper), "the page")
            read(writer.main, f"{name}-writer", dark)
            image = Image.open(shots / f"{name}-writer.png")
            check(f"{name}: the page is white paper", look(image, inside(writer.main, paper))[0] == (255, 255, 255))
            windows = {}
            for n, kind in ((SETTINGS, "SlyyWriterSettings"), (REVISE, "SlyyWriterHaven")):
                writer.command(n)
                windows[kind] = until(lambda: writer.window(kind), kind)
            settings = windows["SlyyWriterSettings"]
            until(lambda: "Checking" not in text_of(writer.item(settings, 101)), "Haven's status")
            read(settings, f"{name}-settings-empty", dark)
            user32.SendMessageW(writer.item(settings, 102), 0x186, 0, 0)
            writer.command(102 | 1 << 16, settings)
            until(lambda: text_of(writer.item(settings, 110)) == "Example GmbH", "the brand's form")
            read(settings, f"{name}-settings", dark)
            read(windows["SlyyWriterHaven"], f"{name}-revise", dark)
            # The setting changes while all three are open.
            theme(1 - light)
            user32.SendMessageW(writer.main, 0x1A, 0, 0)
            tall = inside(settings, writer.item(settings, 102))
            for h, what in ((writer.main, "writer"), (settings, "settings"), (windows["SlyyWriterHaven"], "revise")):
                read(h, f"{name}-then-{what}", then)
            theme(light)
            user32.SendMessageW(writer.main, 0x1A, 0, 0)
            check(f"{name}: the brand list keeps its size", inside(settings, writer.item(settings, 102)) == tall)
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
