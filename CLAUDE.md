# Working notes for Claude

## Line cap
- HARD cap: 1600 Swift lines, tests excluded (the owner's decision of 30.12.2026, for Slyy Haven; was 1300, 1700, 1800, 1900, before that 2000 with tests). Count:
  `find . -name '*.swift' -not -path '*/.build/*' -not -path '*/Tests/*' -print0 | xargs -0 cat | wc -l`
  CI step "Swift LoC cap (1600, tests excluded)" fails above it. The cap stays; new code is paid for with real refactors.

## Reducing lines of code
- Only real refactors: remove duplication, extract shared helpers, simplify logic.
- Never jam statements, blocks or modifier chains onto one line to save lines. Code stays readable.
- Lines at most 125 columns.
- Every refactor, for any reason: no loss of functionality, ever.

## Checks on every defect
- Always find the code-level root cause (file:line, the exact path that produces the symptom), not just the symptom.
- Then ask: can the touched code be refactored to save lines without changing any existing behaviour? Do it if so,
  and report the saving.

## Slyy Haven
- Writer reaches the user's DART only through Slyy Haven (`Haven.swift`, haven.v1). It holds no key and calls no model.
- The build carries a released, notarized Slyy Haven.app in `Contents/Helpers`; `HAVEN_VERSION`, `HAVEN_TAG` and
  `HAVEN_SHA256` in build.yml name it. Haven installs, updates and removes itself (slyy-haven `docs/spec.md`).

## Building
- `Packages/WriterKit` builds and tests on Linux: `swift build --build-tests && swift test --skip-build`.
- `App/` compiles only on macOS (CI). Without a Mac, check app files with `swiftc -parse`.
- Brand data: never invent addresses or legal lines for real companies; leave footer lines empty if not found.
- Releasing: bump `MARKETING_VERSION` in project.yml (CI releases each new version on main) and update RELEASE_NOTES.md.
