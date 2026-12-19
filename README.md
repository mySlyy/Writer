# Slyy Writer

A Markdown writer for macOS 14+: Markdown on the left, the rendered page on the right in a brand's colours,
fonts, logo, header and footer.

- **Brands**: Simplify-ERP™ and Slyy built in. Settings → Import makes a brand from a website (logo, colours,
  free Google Fonts, footer lines from the imprint page); you approve once what was taken, and the record stays
  with the brand (Settings → Brands: review, edit, revoke, approve again).
- **Apply branding** in the toolbar switches the brand's look, header and footer on or off.
- **Export PDF** (A4, header, footer and page numbers on every page) and **Share** the .md or the PDF by the
  default mail app, or with Slyy Mailr (Settings → General).
- Opens `.md` files by double-click (Settings → General → Open .md Files with Slyy Writer).
- Prepared for Slyy Haven, the local assistant (`HavenAssistant` in WriterKit; not connected yet).

## Layout

- `Packages/WriterKit`: Markdown → HTML, brands and approvals, website import, page template, Haven seam.
  Pure Foundation; `swift test --package-path Packages/WriterKit` (also on Linux; `WRITER_NET=1` adds a live
  import of simplify-erp.de).
- `App/Sources`: the SwiftUI app. `project.yml` → `xcodegen generate` → `SlyyWriter.xcodeproj`.
- CI (`.github/workflows/build.yml`) builds, tests, signs, notarizes, writes the Sparkle appcast and releases
  each new `MARKETING_VERSION` pushed to main.
