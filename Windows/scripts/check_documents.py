#!/usr/bin/env python3
"""Files and exports of Writer in its real window: nothing a user has may be lost or replaced unasked.

usage: scripts/check_documents.py <debug Writer.exe> files|recovery|exports
The PDFs are made with "Microsoft Print to PDF". No window, app or folder of the user is touched (see desk.py)."""

import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, str(pathlib.Path(__file__).parent))
from desk import (  # noqa: E402
    CANCEL, DOWNLOADS, EXPORT, LOCAL, NEW, NO, SAVE, YES, Writer, on_own_desktop, until, user32)


def main(program: str, part: str) -> int:
    user32.SetProcessDpiAwarenessContext(__import__("ctypes").c_void_p(-4))
    folder = pathlib.Path(tempfile.mkdtemp(prefix="writer-"))
    documents = folder / "Prüfung 文書"
    downloads = folder / DOWNLOADS
    documents.mkdir()
    downloads.mkdir()
    failures, running = [], []

    def check(what, ok, seen=""):
        print(f"{'ok  ' if ok else 'FAIL'} {what}" + ("" if ok else f"  [{seen}]"), flush=True)
        if not ok:
            failures.append(what)

    def start(*args):
        running.append(Writer(pathlib.Path(program), folder, *args))
        return running[-1]

    def opened():
        """The file Writer opened after an export."""
        path = folder / "opened.txt"
        name = until(lambda: path.exists() and path.read_text("utf-8"), "an export")
        until(lambda: not list(downloads.glob("*.tmp")), "the temporary file going")
        path.unlink()
        return pathlib.Path(name).name

    def files():
        # Files keep their encoding and line ends, and every letter.
        for name, raw, seen in (
            ("utf8.md", "# Größe\nzwei\n".encode(), "# Größe\nzwei\n"),
            ("utf8 bom crlf.md", b"\xef\xbb\xbf" + "eins\r\n文\r\n".encode(), "eins\n文\n"),
            ("utf16.md", b"\xff\xfe" + "eins\r\n€ 😀\r\n".encode("utf-16-le"), "eins\n€ 😀\n"),
        ):
            path = documents / name
            path.write_bytes(raw)
            a = start(path)
            check(f"{name} opens with its letters", a.text() == seen, a.text())
            a.type(seen + "x")
            a.command(SAVE)
            until(lambda: not a.title().startswith("*"), "saved")
            enc = {"utf8.md": lambda t: t.encode(), "utf16.md": lambda t: b"\xff\xfe" + t.replace("\n", "\r\n").encode("utf-16-le"),
                   "utf8 bom crlf.md": lambda t: b"\xef\xbb\xbf" + t.replace("\n", "\r\n").encode()}[name]
            check(f"{name} is saved as it was", path.read_bytes() == enc(seen + "x"), path.read_bytes())
            check(f"{name}: Writer closes without a question", a.close(CANCEL) == 0)
        # A path longer than the 260 characters Windows once allowed, as in a company's synchronized folders.
        # Windows allows it if its setting LongPathsEnabled is on, which this check cannot change.
        path = documents.joinpath(*["Ein Ordner mit einem langen Namen"] * 10) / "note.md"
        path.parent.mkdir(parents=True)
        path.write_text("one", "utf-8")
        a = start(path)
        check(f"a path of {len(str(path))} characters opens", a.text() == "one", a.text())
        a.type("two")
        a.command(SAVE)
        until(lambda: not a.title().startswith("*"), "saved")
        check("and is saved", path.read_text("utf-8") == "two" and a.close(CANCEL) == 0, path.read_text("utf-8"))
        path = documents / "binary.md"
        path.write_bytes(b"a\0b")
        a = start(path)
        check("a file that is not text is refused", "not a text file" in a.box(CANCEL) and a.text() == "")
        a.close()

        # Unsaved text and changes made elsewhere.
        path = documents / "note.md"
        path.write_text("one", "utf-8")
        a = start(path)
        a.type("two")
        until(lambda: a.title().startswith("*"), "the mark of unsaved changes")
        a.type("one")
        until(lambda: not a.title().startswith("*"), "the mark going")
        check("back at the saved text nothing is unsaved", a.title().startswith("note"), a.title())
        a.type("two")
        a.command(NEW)
        check("unsaved text is asked about", "save the changes to note" in a.box(CANCEL))
        check("Cancel keeps the text", a.text() == "two", a.text())
        path.write_text("changed elsewhere", "utf-8")
        a.command(SAVE)
        check("a change made elsewhere is asked about", "changed by another program" in a.box(NO))
        check("No keeps the other text", path.read_text("utf-8") == "changed elsewhere")
        a.command(SAVE)
        a.box(YES)
        until(lambda: path.read_text("utf-8") == "two", "saved")
        os.chmod(path, 0o444)
        a.type("three")
        a.command(SAVE)
        said = a.box(CANCEL)
        check("a save that fails says so and keeps the text", "could not be saved" in said and a.text() == "three", said)
        check("and leaves the file and its folder as they were", path.read_text("utf-8") == "two"
              and not list(documents.glob("*.tmp")), list(documents.iterdir()))
        os.chmod(path, 0o666)

    def recovery():
        # A crash: the text comes back.
        path = documents / "note.md"
        path.write_text("two", "utf-8")
        a = start(path)
        a.type("three")
        copies = folder / LOCAL / "Slyy Writer" / "Recovery"
        until(lambda: list(copies.glob("*.json")), "a recovery copy", 40)
        other = start()
        time.sleep(2)
        check("text of a Writer that still runs is not offered", not other.window("#32770"))
        other.close(NO)
        a.end()
        a = start()
        said = a.box(YES)
        check("text of a Writer that crashed is offered", "note.md" in said, said)
        until(lambda: a.text() == "three", "the text")
        check("it comes back as unsaved changes", a.title().startswith("*note"), a.title())
        a.close(NO)
        check("no copy is left after closing", not list(copies.glob("*.json")), list(copies.iterdir()))

    def exports():
        # Only an earlier export of the same document is replaced.
        report = documents / "Report.md"
        report.write_text("# Report\n\nText\n", "utf-8")
        (documents / "other").mkdir()
        same_name = documents / "other" / "Report.md"
        same_name.write_text("# Another\n", "utf-8")
        foreign = b"%PDF-1.7 somebody else's"
        (downloads / "Report.pdf").write_bytes(foreign)
        a = start(report)
        a.command(EXPORT)
        name = opened()
        check("an export never replaces another file", (downloads / "Report.pdf").read_bytes() == foreign
              and name == "Report 2.pdf", name)
        first = (downloads / name).read_bytes()
        check("it is a whole PDF", first.startswith(b"%PDF-") and b"%%EOF" in first[-256:], first[-256:])
        try:
            import pypdfium2  # the reader in Edge and Chrome
            page = pypdfium2.PdfDocument(first)[0]
            text = page.get_textpage().get_text_bounded()
            check("which a PDF reader opens, on A4", "Report" in text and [round(n) for n in page.get_size()] == [595, 842],
                  (text, page.get_size()))
        except ImportError:
            print("     (without pypdfium2 no PDF reader looks at it)")
        check("without the document's path or the user's name", str(documents).encode() not in first
              and os.environ["USERNAME"].encode() not in first)
        a.type("# Report\n\nNew text\n")
        a.command(EXPORT)
        name = opened()
        check("exporting again replaces this document's export", name == "Report 2.pdf"
              and len(list(downloads.iterdir())) == 2 and (downloads / name).read_bytes() != first, name)
        b = start(same_name)
        b.command(EXPORT)
        name = opened()
        check("another document of that name gets a file of its own", name == "Report 3.pdf", name)
        a.close(NO)
        b.close(NO)
        for text, wanted in (("one", "Untitled.pdf"), ("two", "Untitled 2.pdf")):
            a = start()
            a.type(text)
            a.command(EXPORT)
            name = opened()
            check(f"untitled text, window {text}: {wanted}", name == wanted, name)
            a.close(NO)

    try:
        {"files": files, "recovery": recovery, "exports": exports}[part]()
    finally:
        for a in running:
            if a.process.poll() is None:
                a.end()
        subprocess.run(["reg", "delete", f"HKCU\\Software\\{folder.name}", "/f"], capture_output=True)
        shutil.rmtree(folder, ignore_errors=True)
    print(f"{len(failures)} failed" if failures else "all passed")
    return 1 if failures else 0


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    sys.exit(main(*sys.argv[1:]) if os.environ.get("WRITER_CHECK_DESKTOP") else on_own_desktop())
