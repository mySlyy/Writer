# Slyy Writer (macOS): handover for the next developer

You're taking over development of the macOS app. Read this file first, then `CLAUDE.md` in the repo: its rules are binding.

## What it is
A small native Markdown writer for macOS 14+ (Swift/SwiftUI). Markdown is on the left and the rendered page on the right, styled with a **brand**: colours, fonts, logo, header, and a footer in three parts with `n/N` page numbers.
- **Brands:** managed in Settings → Brands. They can be switched off or deleted, and the brand last used sticks for new windows. "Refresh Colours from Website" reads a brand's colours from its logo or CSS.
- **Editor:** the Markdown is coloured in the brand's colours, readable in light and dark mode.
- **PDF export (⌘P):** A4, written to Downloads and opened in Preview.
- **Fonts** ship inside the app; nothing loads from Google.
- **`.md` files:** Writer can be the default app for them.
- **Haven:** Writer installs or updates the shared Slyy Haven when it starts, once `HAVEN_VERSION` is set in `build.yml` (slyy-haven: `docs/desktop_apps.md`). Writer does not use it yet: a seam is prepared (`HavenAssistant` in WriterKit) but not connected.
- **Latest release:** 0.1.7, which added a double-click on the divider for a 50/50 split.

## Repository
`https://github.com/mySlyy/Writer`, branch `main`. Work directly on `main`; open no PRs unless the owner asks.

| Path | What |
| --- | --- |
| `Packages/WriterKit` | Pure Foundation: Markdown → HTML, `Brand`, `WebsiteColours`, `PageTemplate`, fonts, the Haven seam. Builds and tests on macOS and Linux. |
| `App/Sources` | The SwiftUI app: `SlyyWriterApp`, `EditorView`, `MarkdownEditor` (NSTextView), `PreviewView` (WKWebView), `PDFExport`, `BrandLibrary`, `SettingsView`, `MarkdownDocument`. |
| `project.yml` | The XcodeGen spec. `xcodegen generate` writes `SlyyWriter.xcodeproj`. |
| `.github/workflows/build.yml` | The build-and-release pipeline. |

## Build locally
```sh
brew install xcodegen
xcodegen generate && open SlyyWriter.xcodeproj
swift test --package-path Packages/WriterKit          # WRITER_NET=1 adds a live website-colour test
```
Until now development ran without a Mac, so app files were only parse-checked. With a Mac, run the app and smoke-test:
- the brand editor;
- PDF export;
- the double-click divider reset;
- "Refresh Colours from Website" (e.g. https://re-cloud.io should give #C84770 / #06B6D4 / #0F172A).

## CI and release (fully automatic)
Every push to `main` runs `build.yml` on `macos-15`, in this order:
1. Line cap check.
2. WriterKit tests.
3. Xcode project generated.
4. App build (arm64).
5. Developer ID signing.
6. DMG packaging.
7. Notarization.
8. Sparkle appcast written.
9. **Release.** It runs only when `MARKETING_VERSION` in `project.yml` has no GitHub release yet.

**To release:**
1. Bump `MARKETING_VERSION` in `project.yml`.
2. Replace `RELEASE_NOTES.md` with this version's notes.
3. Commit as `Release X.Y.Z: <summary>`.
4. Push to `main`.

**Release only when the owner says so** ("release", "build & release").

**Never push while a CI run on `main` is in progress or queued.**

**Secrets** (`MACOS_CERT_P12`, `MACOS_CERT_PASSWORD`, `ASC_KEY_P8`, `ASC_KEY_ID`, `ASC_ISSUER_ID`, `SPARKLE_PRIVATE_KEY`) live only as GitHub repo secrets, never in chat, code or commits.

## Hard limits (CI fails otherwise)
- **Swift line cap: 1300, tests excluded.** Count it with:
  `find . -name '*.swift' -not -path '*/.build/*' -not -path '*/Tests/*' -print0 | xargs -0 cat | wc -l`
  The count is at or near the cap. The cap stays.
  - Pay for every new line with real refactors.
  - Never jam statements, blocks or modifier chains onto one line.
  - Never lose functionality.
- **Lines at most 125 columns.**

## How the owner works
- **Defects:** for every defect, find the code-level root cause (file:line) and report it. Then refactor the touched code to save lines if that's possible with no behaviour change.
- **Brand data:** never invent addresses or legal lines for real companies; leave footer lines empty if you can't find them.
- **When unsure:** ask. No Java. No paid services.
- **Answers:** short and dense. Tags:
  - `#short` / `#1l` / `#1w`: very short;
  - `#jaa`: just answer;
  - `#CRIE`: code review;
  - `#mem`: remember.

## Code conventions worth knowing
- **Keep the split:** logic and anything testable goes in WriterKit (testable on Linux); the app layer stays thin.
- **Brands:** persisted by `BrandLibrary` (Application Support).
- **Settings window:** resizable (`.windowResizability(.contentMinSize)`); Esc closes it.
- **Website colours** (`WebsiteColours`), in order of preference:
  1. the logo's colours (SVG as text, or raster pixels);
  2. a logo found in the site's own scripts (for single-page-app sites);
  3. CSS colours, skipping social-network colours and colours that are too weak.

  Keep that order when you change it.
- **Old crash reports:** reports from 0.1.2 (BindingOperations.ForceUnwrapping on Brand) are fixed since 0.1.3.
