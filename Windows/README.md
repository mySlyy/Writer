# Slyy Writer for Windows

A native Win32 build of Slyy Writer: the same Markdown editor, branded preview and PDF export as the macOS app, in
one executable of about 220 KB with nothing else to install.

## Build

Needs rustup and the Windows SDK from the Visual Studio Build Tools. `rust-toolchain.toml` picks Rust 1.99.0 with the
MSVC toolchain. rustup will not install it from that file, because its channel names the MSVC host, so install it
once by name:

```
rustup toolchain install 1.99.0-x86_64-pc-windows-msvc --component rustfmt,clippy
```

Then, from this folder:

```
cargo build --release
cargo test
```

The program is `target\release\Writer.exe`. For the brand fonts (Hanken Grotesk, Martian Mono), copy
`..\App\Resources\Fonts` next to it as `Fonts`; without them the page uses Segoe UI and Consolas.

## Package

```
.\package.ps1
```

builds `target\package\SlyyWriter-<version>-windows-x64.zip` with Writer.exe, the fonts and their licences (SIL Open
Font License 1.1), the MIT licence and the read-me for users (`package\README.txt`), and `SHA256SUMS.txt` beside it.
The same Writer.exe gives the same zip; outside a git checkout, set `SOURCE_DATE_EPOCH` to date it.

## Checks

`.github/workflows/windows.yml` runs rustfmt, clippy, the tests (release and debug) and the package, and fails when
Writer.exe grows past 250 KB. These drive the real window, on a desktop nobody sees, with a debug build and settings of
their own:

| Script | What it checks |
| --- | --- |
| `scripts\check_editing.py` | find, replace, undo, moving text with the mouse |
| `scripts\check_documents.py files` | opening, saving, changes by others, long paths |
| `scripts\check_documents.py recovery` | text after a crash |
| `scripts\check_documents.py exports` | PDF export, read with pypdfium2 where that is installed; not in CI |
| `scripts\check_look.py` | light, dark and a contrast theme, and pictures of every window (needs Pillow) |
| `scripts\check_scale.py` | every window at 100 to 200 percent, as on a screen of another scale |

## Layout

- `src/`, the `writer` library: Markdown to HTML, the page, HTML to RTF for the preview, brands, JSON and the Haven
  protocol. It makes no Windows calls, so `cargo test` covers it.
- `src/win/`: the program itself: window, files, preview, PDF export, settings and the Haven assistant. `sys.rs`
  declares the parts of the Windows API it uses.

## Haven

The Haven menu talks to a Slyy Haven on this computer over its named pipe, `\\.\pipe\slyy-haven-<user SID>` or
the pipe in `HAVEN_SOCKET`, with the `haven.v1` messages. Writer holds no model keys and calls no model itself.
Without Haven everything else works.
