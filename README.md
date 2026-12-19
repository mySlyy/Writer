# Slyy Writer

A Markdown writer for macOS 14+: Markdown on the left, the rendered page on the right in a brand's colours,
fonts, logo, header and footer.

- **Brands**: Slyy built in. Your own brand comes from your website link (the top of
  Settings → Brands): logo, colours, free Google Fonts, the imprint page's lines as the footer's left
  part. Middle and right parts are yours; "n/N" prints the page number ("1/3", the right part's default; write
  e.g. "Page n/N"). The brand is kept at once (Settings → Brands: edit, refresh colours, switch off or delete).
  The brand you last picked sticks for new windows; Slyy if it is switched off or deleted.
- **The editor colours the Markdown** in the brand's colours: headings, quotes and code in the headings colour; links,
  list marks and emphasis in the link colour; toned to stay readable in dark and light mode.
- **Fonts ship with the app**; an imported brand's fonts are copied once at import. Nothing loads from Google.
- **Apply branding** in the toolbar switches the brand's look, header and footer on or off.
- **Export PDF** (⌘P; A4, header and footer on every page) writes the PDF to Downloads and opens it in Preview;
  print it from there, or attach it (or the .md) to a mail, e.g. in Slyy Mailr.
- Opens `.md` files by double-click (Settings → General → Open .md Files with Slyy Writer).
- Prepared for Slyy Haven, the local assistant (`HavenAssistant` in WriterKit; not connected yet).

## Layout

- `Packages/WriterKit`: Markdown → HTML, brands, website import, page template, Haven seam.
  Pure Foundation; `swift test --package-path Packages/WriterKit` (also on Linux; `WRITER_NET=1` adds a live
  import of a real website).
- `App/Sources`: the SwiftUI app. `project.yml` → `xcodegen generate` → `SlyyWriter.xcodeproj`.
- CI (`.github/workflows/build.yml`) builds, tests, signs, notarizes, writes the Sparkle appcast and releases
  each new `MARKETING_VERSION` pushed to main.
