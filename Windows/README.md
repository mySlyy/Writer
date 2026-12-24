# Slyy Writer for Windows

A native Win32 build of Slyy Writer: the same Markdown editor, branded preview and PDF export as the macOS app, in
one executable of about 230 KB with nothing else to install.

## Build

Needs rustup and the Windows SDK from the Visual Studio Build Tools. `rust-toolchain.toml` picks Rust 1.99.0 with the
MSVC toolchain, which rustup installs on first use. From this folder:

```
cargo build --release
cargo test
```

The program is `target\release\Writer.exe`. For the brand fonts (Hanken Grotesk, Martian Mono), copy
`..\App\Resources\Fonts` next to it as `Fonts`; without them the page uses Segoe UI and Consolas.

## Layout

- `src/`, the `writer` library: Markdown to HTML, the page, HTML to RTF for the preview, brands, JSON and the Haven
  protocol. It makes no Windows calls, so `cargo test` covers it.
- `src/win/`: the program itself: window, files, preview, PDF export, settings and the Haven assistant. `sys.rs`
  declares the parts of the Windows API it uses.

## Haven

The Haven menu talks to a Slyy Haven on this computer over its named pipe (`haven.v1`). Writer holds no model keys
and calls no model itself. Without Haven everything else works.
