#!/usr/bin/env python3
"""Editing in Writer's real window: Find, Find Next, Replace, Replace All and Undo, through Windows' own dialogs.

usage: scripts/check_editing.py <debug Writer.exe>
No window, app, folder or setting of the user is touched (see desk.py)."""

import ctypes
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, str(pathlib.Path(__file__).parent))
from desk import UNDO, Writer, class_of, on_own_desktop, text_of, until, user32  # noqa: E402

FIND, FIND_NEXT, FIND_PREVIOUS, REPLACE = 17, 18, 19, 24
WHAT, WITH, NEXT, ONE, ALL, WORD, CASE, CANCEL = 0x480, 0x481, 1, 0x400, 0x401, 0x410, 0x411, 2
TEXT = "Größe und größe 😀\n\n| Tür | 文書 |\n|---|---|\n| tür | Türen |\n\nEnde: Tür"


def main(program: str) -> int:
    folder = pathlib.Path(tempfile.mkdtemp(prefix="writer-"))
    failures = []

    def check(what, got, wanted):
        print(f"{'ok  ' if got == wanted else 'FAIL'} {what}" + ("" if got == wanted else f"  [{got!r}, not {wanted!r}]"),
              flush=True)
        if got != wanted:
            failures.append(what)

    writer = Writer(program, folder)

    def dialog(command):
        writer.command(command)
        return until(lambda: next((h for h in writer.windows() if class_of(h) == "#32770" and any(
            user32.GetDlgCtrlID(c) == WHAT for c in writer.controls(h))), 0), "the dialog")

    def fill(h, control, text):
        c, b = writer.item(h, control), ctypes.create_unicode_buffer(text)
        user32.SendMessageW(c, 0xC, 0, ctypes.addressof(b))
        user32.SendMessageW(h, 0x111, control | 0x300 << 16, c)  # EN_CHANGE, as typing sends it

    def press(h, control):
        user32.SendMessageW(writer.item(h, control), 0xF5, 0, 0)

    def picked():
        """The selected text and where it begins."""
        at = user32.SendMessageW(writer.edit, 0xB0, 0, 0)
        first, last = at & 0xFFFF, at >> 16 & 0xFFFF
        units = writer.text().encode("utf-16-le")
        return units[first * 2:last * 2].decode("utf-16-le", "replace"), first

    try:
        # As screen readers and Task Manager ask whether a window still answers.
        user32.PostMessageW(writer.main, 0, 0, 0)
        time.sleep(0.5)
        check("a message without a meaning does nothing", writer.window("#32770"), 0)
        if writer.window("#32770"):
            writer.box(CANCEL)
        writer.type(TEXT)
        user32.SendMessageW(writer.edit, 0xB1, 0, 0)
        h = dialog(FIND)
        fill(h, WHAT, "tür")
        found = []
        for _ in range(5):
            press(h, NEXT)
            found.append(picked()[0])
        check("Find goes through all matches and on from the top", found, ["Tür", "tür", "Tür", "Tür", "Tür"])
        press(h, CASE)
        press(h, NEXT)
        check("Match case finds only the same letters", picked()[0], "tür")
        press(h, CASE)
        press(h, WORD)
        starts = set()
        for _ in range(6):
            press(h, NEXT)
            starts.add(picked()[1])
        check("whole words only leave out 'Türen'", len(starts), 3)
        press(h, CANCEL)
        until(lambda: not user32.IsWindow(h), "the dialog closing")
        user32.SendMessageW(writer.main, 0x111, FIND_NEXT, 0)
        first = picked()
        user32.SendMessageW(writer.main, 0x111, FIND_NEXT, 0)
        second = picked()
        user32.SendMessageW(writer.main, 0x111, FIND_PREVIOUS, 0)
        check("F3 and Shift+F3 work without the dialog", (first != second, picked()), (True, first))

        user32.SendMessageW(writer.edit, 0xB1, 16, 18)
        h = dialog(REPLACE)
        check("the selected text is what to look for", text_of(writer.item(h, WHAT)), "😀")
        # Windows writes as many letters as the dialog takes. Writer has room for 255 and the end.
        room = [user32.SendMessageW(writer.item(h, c), 0xD5, 0, 0) for c in (WHAT, WITH)]  # EM_GETLIMITTEXT
        check("the dialog takes no more letters than Writer has room for", room, [255, 255])
        fill(h, WITH, "文")
        user32.PostMessageW(writer.item(h, ONE), 0xF5, 0, 0)
        gone = until(lambda: next((b for b in writer.windows() if class_of(b) == "#32770" and b != h), 0), "the answer")
        user32.PostMessageW(gone, 0x111, 2, 0)  # there is no other one
        until(lambda: not user32.IsWindow(gone), "the answer closing")
        check("Replace changes the selected match", writer.text(), TEXT.replace("😀", "文"))
        writer.command(UNDO)
        until(lambda: writer.text() == TEXT, "Undo")
        press(h, WORD)
        fill(h, WHAT, "tür")
        fill(h, WITH, "Fenster & 😀")
        press(h, ALL)
        wanted = TEXT.replace("Tür", "Fenster & 😀").replace("tür", "Fenster & 😀")
        check("Replace All changes every match, in tables too", writer.text(), wanted)
        writer.command(UNDO)
        until(lambda: writer.text() != wanted, "Undo")
        check("one Undo takes Replace All back", writer.text(), TEXT)
        fill(h, WITH, "")
        press(h, ALL)
        check("Replace All with nothing deletes the matches", writer.text(), TEXT.replace("Tür", "").replace("tür", ""))
        fill(h, WHAT, "nirgends")
        user32.PostMessageW(writer.item(h, NEXT), 0xF5, 0, 0)
        box = until(lambda: next((b for b in writer.windows() if class_of(b) == "#32770" and b != h), 0), "the answer")
        said = [text_of(c) for c in writer.controls(box) if class_of(c) == "Static" and text_of(c)]
        check("a text that is not there is said", said, ['"nirgends" is not in this document.'])
        user32.PostMessageW(box, 0x111, 2, 0)
        until(lambda: not user32.IsWindow(box), "the answer closing")
        press(h, CANCEL)
        check("Writer closes", writer.close(), 0)
    finally:
        if writer.process.poll() is None:
            writer.end()
        subprocess.run(["reg", "delete", f"HKCU\\Software\\{folder.name}", "/f"], capture_output=True)
        shutil.rmtree(folder, ignore_errors=True)
    print(f"{len(failures)} failed" if failures else "all passed")
    return bool(failures)


if __name__ == "__main__":
    sys.exit(main(*sys.argv[1:]) if "WRITER_CHECK_DESKTOP" in os.environ else on_own_desktop())
