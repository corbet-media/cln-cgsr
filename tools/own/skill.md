# `own` tool (`cgsr-own`)

Built-in deterministic Rust Markdown formatter for `report.document`. Requires no external executables on `PATH`.

## Strengths

- Byte-identical `document.md` output across runs with YAML frontmatter, TOC slugs, escaped pipe/newline table cells, dynamic backtick fences, notes (`footnote`, `sidenote`, `endnote`, `none`), and 1-based line marks (`chapter`, `figure`, `table`).
- Receives plain numeric values (`28800`, `31881.6`) in the build plan JSON and formats display cells on render per `graphic.number-format`.

## Traps and rules

- **UTF-8 regular files only:** Plan and output paths must not traverse symbolic links.
- **Heading depth:** Chapters must stay in `2..=6` (`#` is reserved for the report title).
- **Rough placeholders:** `rough://` figure links are accepted only on `rough: true` plans; finished reports require `cgs://` asset or blob URIs.
