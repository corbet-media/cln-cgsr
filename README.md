# cgsr: media, reports

Analytical reports (`report.document`) planned from `cds` descriptions (`brand`, `page`, `outline`, `graphic`, `tone`, `look`), optional contracted parts (`outline.plan`, `text.passage`, `graphic.*`, `table.sheet`), and joined in code to Markdown (`role: "document"`, `text/markdown`) on [cgs](https://git.corbet.ch/corbet-media/cln-cgs).

## What `cgsr` makes — and where the border is

The figures of a report are read, checked and shown by a crate of its own, [`crates/figures`](crates/figures/README.md).

- **Makes**: `report.document` (`Determinism::Repeatable`, `rough: true`) — `document` (`text/markdown`, written as `document.md`), plus `chapter` (`MarkKind::Place`), `figure` (`MarkKind::Place`), and `table` (`MarkKind::Place`) marks. Supports YAML frontmatter metadata, executive summary, table of contents navigation, chapters with inline or contracted prose, figures (`cgs://<work>/v<ver>/<role>` or `cgs://blob/<digest>`), inline or contracted `table.sheet` tables, tone-highlighted callouts, notes (`footnote`, `sidenote`, `endnote`, `none`), code blocks, appendix references, and header/footer brand strips.
- **Does NOT make**:
  - Web-native editorial blog posts (`cgsb`).
  - Paged print PDFs with trim boxes, bleed, or fold marks (`cgsp`, which may consume a finished `report.document`).
  - Spreadsheet workbooks or financial models (`cgsx`, which `cgsr` contracts via `make.parts` for `table.sheet`).
  - Standalone prose (`cgst`), outlines (`cgso`), or charts/diagrams (`cgsg`), which `cgsr` contracts via `make.parts` when needed.
  - Web pages or delivery, which belong to `cgsw` and `cgs propose` / `cgse`.

## Commands

| Command | What it does |
|---|---|
| `cgsr declaration` | Print the `cgs` declaration JSON (kind, brief schema, marks, `needs`, `cdsq` check answers) |
| `cgsr schema [--write \| --check \| <kind>]` | Print, write, or verify `schema/report.document.brief.json` |
| `cgsr run --order <file> --store <dir> --door <cds or bundle.json>` | Plan, contract parts, assemble `document.md`, emit marks, and run code checks |
| `cgsr info \| read \| list \| find \| parts \| note \| offer \| pick \| plan \| send \| approve \| manifest \| reasons \| propose \| conform` | Root `cgs` store and workflow commands |

Exit codes: `0` done, `1` refused, `2` usage, `3` abandoned or stale schema.

## `cds` categories, parts, `words`, and `rough`

| Item | Behaviour |
|---|---|
| `cds` categories (`uses.toml`) | Follows the 27 fields across `brand`, `look`, `page`, `graphic`, `outline`, and `tone` that directly affect `document.md`, `Made.language`, `marks`, or contracted part briefs (`cgs-neutral-light` fallback). Person verbatim `words` win over derived entry fields (with negation guards); unsupported open-choice values and all visual/print/colour/typography fields are reported by the root in `notFollowed` |
| Parts (`make.parts`) | Contracts `outline.plan`, `text.passage`, `graphic.*`, and `table.sheet` with `entries` and `MarkDep`s (`part`, `paragraph`, `canvas`, `sheet`, `cell-range`), reading `pw.marks` and `pw.read_output` when joining; single-part revisions (`order.part`) keep unchanged parts byte for byte |
| `rough: true` | Builds complete report skeleton, metadata, and `chapter`/`figure`/`table` marks (and rough contracted parts) without spending; `current` points to rough versions, never `latest` |
| Checks (`cdsq`) | Code measures `r.format`, `r.marks`, `r.figures_alt`, `r.brand_text`, `r.layout`, `r.outline_size`, `r.tone_language_tag`, `r.tone_prefer_words`, and `r.tone_heading_case` (via `cgs-tone`) directly from `document.md` bytes and marks, answering matching `brand`, `page`, `outline`, and `tone` checks; visual/palette/typography checks and tone examples or unfollowed rules remain `open` / `Unproven` until a renderer or model judge runs |
