# Slyy Writer

A Markdown writer for macOS 14+: Markdown on the left, the rendered page on the right in a brand's colours,
fonts, logo, header and footer.

- **Brands** (Settings → Brands): New Brand copies the selected brand, or starts from a template, to edit: name,
  colours, fonts, logo URL and footer. Refresh Colours from Website reads the colours of the brand's website (its
  logo's, else its CSS's). The footer has left, middle and right parts; "n/N" prints the page number ("1/3", the
  right part's default; write e.g. "Page n/N"). Brands can be switched off or deleted. The brand you last picked
  sticks for new windows; the first brand if it is switched off or deleted. Without a brand the page is plain.
- **The editor colours the Markdown** in the brand's colours: headings, quotes and code in the headings colour; links,
  list marks and emphasis in the link colour; toned to stay readable in dark and light mode.
- **Fonts ship with the app** and are embedded in the page. Nothing loads from Google.
- **Apply branding** in the toolbar switches the brand's look, header and footer on or off.
- **Export PDF** (⌘P; A4, header and footer on every page) writes the PDF to Downloads and opens it in Preview;
  print it from there, or attach it (or the .md) to a mail, e.g. in Slyy Mailr.
- Opens `.md` files by double-click (Settings → General → Open .md Files with Slyy Writer).
- **Revise with Haven** (⇧⌘R): say what should change in the selected text, or in the whole document. Your Slyy server has
  its AI model write the revision; the model may run at a provider, e.g. Melious, which then receives the text. Nothing
  changes until you choose Replace, and Undo takes it back. The way there is Slyy Haven, which all Slyy apps share:
  Writer brings it along, the first app installs it, and it goes with the last.
  Writer holds no AI key. Without Haven everything else works.

## Layout

- `Packages/WriterKit`: Markdown → HTML, brands, website colours, page template, Haven client.
  Pure Foundation; `swift test --package-path Packages/WriterKit` (also on Linux; `WRITER_NET=1` adds a live
  read of a real website's colours).
- `App/Sources`: the SwiftUI app. `project.yml` → `xcodegen generate` → `SlyyWriter.xcodeproj`.
- CI (`.github/workflows/build.yml`) builds, tests, signs, notarizes, writes the Sparkle appcast and releases
  each new `MARKETING_VERSION` pushed to main.
