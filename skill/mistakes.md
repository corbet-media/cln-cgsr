# Typical mistakes with analytical reports

Handed to a fresh blind critic only (`cgs` `docs/LAYOUT.md`). Every entry reports what goes wrong, how to spot it, and what to do.

## 1. Buried executive summary or missing claim
- **what goes wrong**: Opening chapters recite methodology or background before stating the report's conclusion or measured outcome (`cdso/guide.md`).
- **how to spot it**: Read the title, Executive Summary, and first chapter alone; if the main finding and its evidence are not clear immediately, the lead is buried.
- **what to do**: State the primary conclusion and key figures in the Executive Summary (`answer-first`) before walking through supporting chapters.

## 2. Unstructured chapters, flat hierarchy, or missing contents
- **what goes wrong**: Multi-chapter reports omit a Table of Contents when `front-matter` is active, flatten all headings to one level, or leave out appendix citations (`cdsp/guide.md`, `cdso/form.toml`).
- **how to spot it**: Check `document.md` headings (`#`, `##`, `###`), verify `## Contents` links match every chapter when TOC is active, and verify `## Appendix` appears when `appendix` items exist.
- **what to do**: Preserve hierarchical heading levels from `outline.level`, render `## Contents` when `front-matter` or `toc` asks for it, and keep appendices separate from body chapters.

## 3. Tables with mismatched columns, inconsistent numbers, or missing marks
- **what goes wrong**: Markdown tables have mismatched cell counts, mix raw and grouped number formats against `graphic.number-format`, or lack `table:<id>` marks (`cdsg/guide.md`, `KINDS.md`).
- **how to spot it**: Check every `| ... |` table row column count, compare numeric cells against `graphic.number-format`, and verify `table:<id>` marks point to the exact table header line.
- **what to do**: Format numeric cells uniformly per `graphic.number-format`, validate rectangular table rows, and emit `table:<id>` marks on exact 1-based line numbers.

## 4. Figures without alt text, informative captions, or placement marks
- **what goes wrong**: Charts or diagrams appear with blank alt attributes (`![]()`), generic captions ("Figure 1"), or missing `figure:<id>` marks (`cdsg/guide.md`, `cgs` `CreationInfo.alt`).
- **how to spot it**: Inspect every `![...](...)` reference and caption line in `document.md` and check `CreationInfo.alt` for the visual takeaway.
- **what to do**: Require descriptive `alt` text and informative captions on every figure, and emit a `figure:<id>` mark pointing to its exact line.

## 5. Clashing notes placement or missing note targets
- **what goes wrong**: Inline footnotes (`[^id]`) lack matching definitions, `notes-placement = "endnote"` leaks `[^id]` markers, or `notes-placement = "none"` still renders note blocks (`cdsp/form.toml`).
- **how to spot it**: Match every note reference in chapters against rendered footnotes, sidenotes, or endnotes under the active `page.notes-placement`.
- **what to do**: Render notes strictly according to `page.notes-placement` (`footnote`, `sidenote`, `endnote`, or `none`) with matching IDs.

## 6. Weak contrast, missing brand identity, or print-only leakage
- **what goes wrong**: Design tokens fail `look.contrast-min` (`4.5:1`), `brand.display-name` / `short-name` / `slogan` vanish from header/footer strips when requested, or print-only imposition tokens leak into Markdown prose (`cdsb/form.toml`, `cdsl/guide.md`).
- **how to spot it**: Check resolved `ground`/`surface`/`ink` contrast ratios, verify header/footer brand text in `document.md`, and inspect `notFollowed` in `chain.toml`.
- **what to do**: Enforce WCAG 2 contrast on resolved tokens, render brand text per `page.header-content`/`footer-content`, and keep physical print fields in `notFollowed`.

## 7. Rough contracted parts embedded in finished reports or word-budget drift
- **what goes wrong**: A finished (`rough: false`) report embeds a `rough: true` outline, passage, graphic, or table part, or prose violates `outline.size` / `part-size` (`CONCEPT.md`, `cdso/form.toml`).
- **how to spot it**: Check `works_used` / `rough` flags and `marks.items` in `chain.toml`, and compare body word count against `[min, max]`.
- **what to do**: Reject rough contracted parts on finished orders, emit `chapter`, `figure`, and `table` base and item marks, and verify total/chapter word counts when `outline.unit = "words"`. A described length that the ordered text does not have never stops the report: it is left out and stands in `notFollowed`.
