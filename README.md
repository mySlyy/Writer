# Slyy Writer

A Markdown writer for macOS 14+: Markdown on the left, the rendered page on the right in a brand's colours,
fonts, logo, header and footer.

- **Brands**: Slyy built in. Your own brand comes from your website link (toolbar → Brand from Website…, or
  the top of Settings → Brands): logo, colours, free Google Fonts, footer lines from the imprint page. You approve once what
  was taken, and the record stays with the brand (Settings → Brands: review, edit, revoke, approve again,
  switch off or delete). The brand you last picked sticks for new windows; Slyy if it is switched off or deleted.
- **Fonts ship with the app**; an imported brand's fonts are copied once at approval. Nothing loads from Google.
- **Apply branding** in the toolbar switches the brand's look, header and footer on or off.
- **Export PDF** (A4, header, footer and page numbers on every page) writes the PDF to Downloads and opens it;
  attach it (or the .md) to a mail from there, e.g. in Slyy Mailr.
- Opens `.md` files by double-click (Settings → General → Open .md Files with Slyy Writer).
- Prepared for Slyy Haven, the local assistant (`HavenAssistant` in WriterKit; not connected yet).

## Layout

- `Packages/WriterKit`: Markdown → HTML, brands and approvals, website import, page template, Haven seam.
  Pure Foundation; `swift test --package-path Packages/WriterKit` (also on Linux; `WRITER_NET=1` adds a live
  import of a real website).
- `App/Sources`: the SwiftUI app. `project.yml` → `xcodegen generate` → `SlyyWriter.xcodeproj`.
- CI (`.github/workflows/build.yml`) builds, tests, signs, notarizes, writes the Sparkle appcast and releases
  each new `MARKETING_VERSION` pushed to main.
