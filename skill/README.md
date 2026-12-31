---
name: cgsr
description: Make analytical report documents (`report.document`) as Markdown (`document.md`) with `cds` design rules, contracted parts (`outline.plan`, `text.passage`, `graphic.*`, `table.sheet`), and `chapter`/`figure`/`table` marks.
---

# cgsr: analytical reports

1. **Look at `works/` first.** Run `cgsr list --store .` and `cgsr find --store . <words>` to inspect earlier reports and `works/<name>/notes.md`. Where derived `cds` entry fields disagree with the person's verbatim `words`, the person's words win.
2. **Code joins.** `cgsr` joins executive summaries, chapters, tables, figures, callouts, notes, appendices, and contracted parts deterministically in code (`Determinism::Repeatable`). It never calls a model itself. Use `cgso`, `cgst`, `cgsg`, or `cgsx` via `make.parts` when outlines, prose, charts/diagrams, or computed sheets need to be created.

## Kind & borders

| Use `cgsr` (`report.document`) when | Does not belong here |
|---|---|
| Output is a structured analytical report (`document`, `text/markdown`) with executive summary, chapters, figures, tables, notes, appendix, and `chapter`/`figure`/`table` marks | Editorial blog posts (`cgsb`), paged print PDFs (`cgsp`), spreadsheet workbooks (`cgsx`), standalone prose (`cgst`), outlines (`cgso`), charts/diagrams (`cgsg`), web sites (`cgsw`) |

## Brief, `cds`, parts, and `rough`

- **Schema**: `schema/report.document.brief.json` (`cgsr schema report.document`).
- **Required fields**: `title`, `summary` (executive summary), `rights` (`holder`, SPDX `license`, `territories`, `audience`), plus at least one item in `chapters` (or `outlinePart` / `outlineInput`, or `"rough": true` on the order).
- **`cds` categories (`uses.toml`)**: Follows `brand` (`polarity`, `display-name`, `slogan`, `short-name`), `look` (`brand`, `polarity`), `page` (`look`, `page-types`, `notes-placement`, `header-*`, `footer-*`, `paragraph-gap`), `graphic` (`look`, `number-format`), `outline` (`unit`, `size`, `role`, `part-size`, `level`, `transition`), and `tone` (`language-tag`, `prefer-words`, `heading-case`). Without entries, `cgsr` uses `cgs-neutral-light`. All other fields are reported in `notFollowed` and forwarded to contracted parts.
- **Contracted parts (`make.parts`)**: Attach `outlinePart` (`outline.plan`), `textPart` (`text.passage`), `graphicPart` (`graphic.*`), or `tablePart` (`table.sheet`). Hand down `entries` names and `words`, never retellings; paid parts carry `share`, `model`, `tier`. Single-part revisions (`order.part`) replace only that part.
- **Rough wholes**: Set `"rough": true` on the order for a complete Markdown skeleton and `chapter`/`figure`/`table` marks without spending. Rough versions never enter `latest`.

## Examples (`brief` payloads)

### Direct analytical report brief

```json
{
  "title": "Q4 Storage Latency Audit",
  "subtitle": "Read and write p95 behaviour across cluster nodes",
  "summary": "Median write latency dropped 18% after separating metadata journals onto dedicated NVMe pools.",
  "reference": "RPT-2026-Q4",
  "author": "Infrastructure Review",
  "date": "2026-12-28",
  "chapters": [
    {
      "id": "findings",
      "title": "Measured pool latency",
      "paragraphs": [
        "Separating journal writes removed tail stalls during nightly snapshot compaction."
      ],
      "tables": [
        {
          "id": "pool-metrics",
          "caption": "Observed p95 latency before and after isolation.",
          "headers": ["Pool", "Before (ms)", "After (ms)"],
          "rows": [["metadata", "42", "19"], ["bulk", "1240", "1180"]]
        }
      ]
    }
  ],
  "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "internal" }
}
```

### Contracting outline, prose, chart, and table parts

```json
{
  "title": "Annual Reliability Report",
  "summary": "Synthesises uptime budgets, incident drivers, and quarterly table sheets.",
  "outlinePart": {
    "role": "report-outline",
    "brief": { "topic": "Annual reliability review", "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" } }
  },
  "chapters": [
    {
      "id": "availability",
      "title": "Service availability",
      "textPart": {
        "role": "availability-prose",
        "brief": { "topic": "Summarise 99.94% annual uptime across core services" }
      },
      "tables": [
        {
          "id": "uptime-sheet",
          "caption": "Quarterly uptime by tier.",
          "tablePart": {
            "role": "uptime-table",
            "brief": {
              "title": "Quarterly uptime",
              "summary": "Annual service availability by tier.",
              "sheets": [
                {
                  "id": "summary",
                  "name": "Summary",
                  "columns": [
                    { "id": "tier", "header": "Tier", "kind": "text" },
                    { "id": "uptime", "header": "Uptime (%)", "kind": "number" }
                  ],
                  "rows": [{ "tier": "Core", "uptime": 99.94 }]
                }
              ]
            }
          }
        }
      ],
      "figures": [
        {
          "id": "uptime-trend",
          "caption": "Monthly availability trend across four quarters.",
          "graphicPart": {
            "role": "uptime-chart",
            "kind": "graphic.chart",
            "brief": {
              "chart": "line",
              "title": "Monthly availability (%)",
              "takeaway": "Steady above 99.9% after Q1.",
              "series": [
                { "name": "Core", "points": [{ "x": "Q1", "y": 99.91 }, { "x": "Q2", "y": 99.96 }] }
              ]
            }
          }
        }
      ]
    }
  ],
  "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
}
```
