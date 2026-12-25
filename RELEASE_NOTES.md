Slyy Writer 0.1.8

- Files in UTF-16 or Windows-1252 open with their real letters. A file that can't be read safely is refused instead of
  being damaged when saved.
- Export PDF replaces only this document's own earlier export, never another file with the same name in Downloads: the new
  one is then called "Report 2.pdf".
- Opening a Markdown file with certain hidden control characters no longer crashes the app.
