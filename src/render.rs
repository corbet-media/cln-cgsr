//! Deterministic Markdown renderer and `chapter`/`figure`/`table` mark emitter for
//! [`ReportPlan`].

use std::collections::BTreeMap;

use cgs::noun::{Mark, MarkKind, MarkPosition};

use crate::plan::{PlannedFigure, RenderOptions, ReportPlan, ToolBuildPlan, format_heading};
use crate::style::ResolvedReportStyle;

/// Renders `document.md` and collects exact 1-based line marks for `chapter`, `figure`, and
/// `table`.
pub fn render_markdown(plan: &ReportPlan, style: &ResolvedReportStyle) -> (String, Vec<Mark>, u32) {
    let build_plan = ToolBuildPlan {
        contract: cgs::CONTRACT,
        report: plan.clone(),
        options: RenderOptions {
            polarity: style.look.polarity.clone(),
            notes_placement: style.page.notes_placement.clone(),
            header_rule: style.page.header_rule.clone(),
            footer_rule: style.page.footer_rule.clone(),
            paragraph_gap_lines: style.page.paragraph_gap_lines,
            number_format: style.graphic.number_format.clone(),
            heading_case: style.tone_heading_case().cloned(),
        },
    };
    render_build_plan(&build_plan)
}

/// Deterministic renderer invoked by tool binaries over [`ToolBuildPlan`].
pub fn render_build_plan(build_plan: &ToolBuildPlan) -> (String, Vec<Mark>, u32) {
    let plan = &build_plan.report;
    let opts = &build_plan.options;
    let mut lines: Vec<String> = Vec::new();
    let heading_case = opts.heading_case.as_ref();
    let para_blanks = if opts.paragraph_gap_lines >= 2.0 {
        2usize
    } else {
        1usize
    };

    if plan.frontmatter {
        lines.push("---".to_owned());
        lines.push(format!("title: {}", yaml_quote(&plan.title)));
        if let Some(sub) = &plan.subtitle {
            lines.push(format!("subtitle: {}", yaml_quote(sub)));
        }
        lines.push(format!("summary: {}", yaml_quote(&plan.summary)));
        if let Some(rf) = &plan.reference {
            lines.push(format!("reference: {}", yaml_quote(rf)));
        }
        if let Some(author) = &plan.author {
            lines.push(format!("author: {}", yaml_quote(author)));
        }
        if let Some(date) = &plan.date {
            lines.push(format!("date: {}", yaml_quote(date)));
        }
        if let Some(contact) = &plan.contact {
            lines.push(format!("contact: {}", yaml_quote(contact)));
        }
        if !plan.tags.is_empty() {
            let quoted: Vec<String> = plan.tags.iter().map(|t| yaml_quote(t)).collect();
            lines.push(format!("tags: [{}]", quoted.join(", ")));
        }
        if let Some(lang) = &plan.language {
            lines.push(format!("language: {}", yaml_quote(lang)));
        }
        lines.push(format!("rough: {}", plan.rough));
        lines.push(format!("polarity: {}", yaml_quote(&opts.polarity)));
        lines.push(format!(
            "notes_placement: {}",
            yaml_quote(&opts.notes_placement)
        ));
        lines.push("---".to_owned());
        lines.push(String::new());
    }

    if let Some(header) = &plan.brand_header {
        lines.push(format!("*{header}*"));
        lines.push(String::new());
        if opts.header_rule != "none" {
            lines.push("---".to_owned());
            lines.push(String::new());
        }
    }

    lines.push(format!("# {}", plan.title));
    if let Some(sub) = &plan.subtitle {
        lines.push(String::new());
        lines.push(format!("*{sub}*"));
    }
    lines.push(String::new());
    lines.push(format!(
        "## {}",
        format_heading("Executive summary", heading_case)
    ));
    lines.push(String::new());
    lines.push(plan.summary.clone());
    lines.push(String::new());

    let mut marks: Vec<Mark> = Vec::new();
    let mut fig_count = 0u64;
    let mut tbl_count = 0u64;
    let mut first_fig_line: Option<(i64, String)> = None;
    let mut first_tbl_line: Option<(i64, String)> = None;
    let mut first_ch_line: Option<i64> = None;

    if let Some(cover) = &plan.cover_figure {
        let fig_line = push_figure(&mut lines, cover);
        fig_count += 1;
        if first_fig_line.is_none() {
            first_fig_line = Some((fig_line, cover.caption.clone()));
        }
        marks.push(Mark {
            id: format!("figure:{}", cover.id),
            kind: MarkKind::Place,
            position: MarkPosition::Number(fig_line),
            length: Some(1),
            words: Some(cover.caption.clone()),
        });
        lines.push(String::new());
    }

    if plan.include_toc && !plan.chapters.is_empty() {
        lines.push(format!("## {}", format_heading("Contents", heading_case)));
        lines.push(String::new());
        let mut slug_counts: BTreeMap<String, usize> = BTreeMap::new();
        for ch in &plan.chapters {
            let base = heading_slug(&ch.title);
            let count = slug_counts.entry(base.clone()).or_insert(0);
            let anchor = if *count == 0 {
                base
            } else {
                format!("{base}-{}", *count)
            };
            *count += 1;
            lines.push(format!("- [{}](#{anchor})", ch.title));
        }
        lines.push(String::new());
    }

    let mut collected_endnotes: Vec<(String, String)> = Vec::new();
    let mut collected_footnotes: Vec<(String, String)> = Vec::new();
    let mut total_words = 0u32;

    for (ch_idx, ch) in plan.chapters.iter().enumerate() {
        if ch_idx > 0 && ch.transition.as_deref() == Some("pause") {
            lines.push("---".to_owned());
            lines.push(String::new());
        }

        let hashes = "#".repeat(ch.level.clamp(2, 6) as usize);
        let heading_line = i64::try_from(lines.len() + 1).unwrap_or(1);
        if first_ch_line.is_none() {
            first_ch_line = Some(heading_line);
        }
        lines.push(format!("{hashes} {}", ch.title));
        lines.push(String::new());

        let mut ch_words = u32::try_from(ch.title.split_whitespace().count()).unwrap_or(0);
        let footnote_refs = if opts.notes_placement == "footnote" && !ch.notes.is_empty() {
            ch.notes
                .iter()
                .map(|n| format!("[^{}]", n.id))
                .collect::<Vec<_>>()
                .join("")
        } else {
            String::new()
        };

        if ch.paragraphs.is_empty() && !footnote_refs.is_empty() {
            lines.push(footnote_refs.clone());
            lines.push(String::new());
        }

        for (p_idx, para) in ch.paragraphs.iter().enumerate() {
            let mut text = para.clone();
            if p_idx == 0 && !footnote_refs.is_empty() {
                text = format!("{text} {footnote_refs}");
            }
            ch_words += u32::try_from(text.split_whitespace().count()).unwrap_or(0);
            for line in text.split('\n') {
                lines.push(line.to_owned());
            }
            for _ in 0..para_blanks {
                lines.push(String::new());
            }
        }

        for co in &ch.callouts {
            let tag = co
                .tone
                .map(|t| t.as_str().to_uppercase())
                .unwrap_or_else(|| "NOTE".to_owned());
            let heading = co
                .title
                .as_deref()
                .map(|t| format!("**[{tag}] {t}**: "))
                .unwrap_or_else(|| format!("**[{tag}]**: "));
            for (bi, line) in co.body.split('\n').enumerate() {
                if bi == 0 {
                    lines.push(format!("> {heading}{line}"));
                } else {
                    lines.push(format!("> {line}"));
                }
            }
            lines.push(String::new());
            ch_words += u32::try_from(co.body.split_whitespace().count()).unwrap_or(0);
        }

        for fig in &ch.figures {
            let fig_line = push_figure(&mut lines, fig);
            fig_count += 1;
            if first_fig_line.is_none() {
                first_fig_line = Some((fig_line, fig.caption.clone()));
            }
            marks.push(Mark {
                id: format!("figure:{}", fig.id),
                kind: MarkKind::Place,
                position: MarkPosition::Number(fig_line),
                length: Some(1),
                words: Some(fig.caption.clone()),
            });
            lines.push(String::new());
        }

        for tbl in &ch.tables {
            if let Some(cap) = &tbl.caption {
                lines.push(format!("*Table ({}): {cap}*", tbl.id));
                lines.push(String::new());
            }
            let tbl_line = i64::try_from(lines.len() + 1).unwrap_or(1);
            let tbl_words = tbl
                .caption
                .clone()
                .unwrap_or_else(|| format!("table {}", tbl.id));
            tbl_count += 1;
            if first_tbl_line.is_none() {
                first_tbl_line = Some((tbl_line, tbl_words.clone()));
            }
            let hdrs: Vec<String> = tbl.headers.iter().map(|h| md_table_cell(h)).collect();
            lines.push(format!("| {} |", hdrs.join(" | ")));
            let sep: Vec<&str> = tbl.headers.iter().map(|_| "---").collect();
            lines.push(format!("| {} |", sep.join(" | ")));
            for (ri, row) in tbl.rows.iter().enumerate() {
                let cells: Vec<String> = row
                    .iter()
                    .enumerate()
                    .map(|(ci, c)| {
                        let should_format = tbl
                            .format_cells
                            .get(ri)
                            .and_then(|mask| mask.get(ci))
                            .copied()
                            .unwrap_or(false);
                        let rendered = if should_format {
                            format_table_cell(c, &opts.number_format)
                        } else {
                            c.clone()
                        };
                        md_table_cell(&rendered)
                    })
                    .collect();
                lines.push(format!("| {} |", cells.join(" | ")));
            }
            marks.push(Mark {
                id: format!("table:{}", tbl.id),
                kind: MarkKind::Place,
                position: MarkPosition::Number(tbl_line),
                length: Some(u64::try_from(tbl.rows.len()).unwrap_or(0)),
                words: Some(tbl_words),
            });
            lines.push(String::new());
        }

        for cb in &ch.code_blocks {
            if let Some(cap) = &cb.caption {
                lines.push(format!("*{cap}*"));
                lines.push(String::new());
            }
            let lang = cb.language.as_deref().unwrap_or("");
            let fence = code_fence_for(&cb.code);
            lines.push(format!("{fence}{lang}"));
            for code_line in cb.code.lines() {
                lines.push(code_line.to_owned());
            }
            lines.push(fence);
            lines.push(String::new());
        }

        for note in &ch.notes {
            match opts.notes_placement.as_str() {
                "footnote" => collected_footnotes.push((note.id.clone(), note.text.clone())),
                "endnote" => collected_endnotes.push((note.id.clone(), note.text.clone())),
                "sidenote" => {
                    lines.push(format!("> *Sidenote ({}):* {}", note.id, note.text));
                    lines.push(String::new());
                }
                _ => {}
            }
        }

        total_words += ch_words;
        marks.push(Mark {
            id: format!("chapter:{}", ch.id),
            kind: MarkKind::Place,
            position: MarkPosition::Number(heading_line),
            length: Some(u64::from(ch_words)),
            words: Some(ch.title.clone()),
        });
    }

    if plan.include_appendix {
        lines.push(format!("## {}", format_heading("Appendix", heading_case)));
        lines.push(String::new());
        for entry in &plan.appendix {
            lines.push(format!("- {entry}"));
            total_words += u32::try_from(entry.split_whitespace().count()).unwrap_or(0);
        }
        lines.push(String::new());
    }

    if opts.notes_placement == "endnote" && !collected_endnotes.is_empty() {
        lines.push(format!("## {}", format_heading("Notes", heading_case)));
        lines.push(String::new());
        for (idx, (id, text)) in collected_endnotes.iter().enumerate() {
            lines.push(format!("{}. ({id}) {text}", idx + 1));
        }
        lines.push(String::new());
    }

    if opts.notes_placement == "footnote" && !collected_footnotes.is_empty() {
        for (id, text) in &collected_footnotes {
            lines.push(format!("[^{id}]: {text}"));
        }
        lines.push(String::new());
    }

    if let Some(footer) = &plan.brand_footer {
        if opts.footer_rule != "none" {
            lines.push("---".to_owned());
            lines.push(String::new());
        }
        lines.push(format!("*{footer}*"));
        lines.push(String::new());
    }

    let mut ordered_marks = Vec::new();
    ordered_marks.push(Mark {
        id: "chapter".to_owned(),
        kind: MarkKind::Place,
        position: MarkPosition::Number(first_ch_line.unwrap_or(1)),
        length: Some(u64::try_from(plan.chapters.len()).unwrap_or(0)),
        words: Some(plan.title.clone()),
    });
    let (fig_pos, fig_words) = match first_fig_line {
        Some((ln, cap)) => (MarkPosition::Number(ln), Some(cap)),
        None => (
            MarkPosition::Text("none".to_owned()),
            Some("no figures in report".to_owned()),
        ),
    };
    ordered_marks.push(Mark {
        id: "figure".to_owned(),
        kind: MarkKind::Place,
        position: fig_pos,
        length: Some(fig_count),
        words: fig_words,
    });
    let (tbl_pos, tbl_words) = match first_tbl_line {
        Some((ln, cap)) => (MarkPosition::Number(ln), Some(cap)),
        None => (
            MarkPosition::Text("none".to_owned()),
            Some("no tables in report".to_owned()),
        ),
    };
    ordered_marks.push(Mark {
        id: "table".to_owned(),
        kind: MarkKind::Place,
        position: tbl_pos,
        length: Some(tbl_count),
        words: tbl_words,
    });
    ordered_marks.extend(marks);

    let mut out = lines.join("\n");
    while out.ends_with("\n\n") {
        out.pop();
    }
    if !out.ends_with('\n') {
        out.push('\n');
    }

    (out, ordered_marks, total_words)
}

fn push_figure(lines: &mut Vec<String>, fig: &PlannedFigure) -> i64 {
    let line_no = i64::try_from(lines.len() + 1).unwrap_or(1);
    let alt = fig.alt.as_deref().unwrap_or(&fig.caption);
    let target = fig
        .asset_path
        .as_deref()
        .map(str::to_owned)
        .unwrap_or_else(|| format!("rough://figure/{}", fig.id));
    lines.push(format!("![{alt}]({target})"));
    lines.push(format!("*Figure ({}): {}*", fig.id, fig.caption));
    line_no
}

fn heading_slug(title: &str) -> String {
    let mut slug = String::new();
    for ch in title.chars() {
        if ch.is_alphanumeric() {
            for lc in ch.to_lowercase() {
                slug.push(lc);
            }
        } else if ch == ' ' || ch == '-' {
            slug.push('-');
        }
    }
    if slug.is_empty() {
        "section".to_owned()
    } else {
        slug
    }
}

fn code_fence_for(code: &str) -> String {
    let mut max_run = 0usize;
    let mut cur_run = 0usize;
    for ch in code.chars() {
        if ch == '`' {
            cur_run += 1;
            max_run = max_run.max(cur_run);
        } else {
            cur_run = 0;
        }
    }
    "`".repeat(max_run.max(2) + 1)
}

fn md_table_cell(raw: &str) -> String {
    raw.replace("\r\n", " ")
        .replace(['\n', '\r'], " ")
        .replace('|', "\\|")
}

fn yaml_quote(s: &str) -> String {
    let escaped = s
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\t', "\\t");
    format!("\"{escaped}\"")
}

/// Formats a pure numeric table cell according to `cdsg.number-format`.
pub fn format_table_cell(raw: &str, mode: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.contains(' ') {
        return raw.to_owned();
    }
    let Ok(val) = trimmed.parse::<f64>() else {
        return raw.to_owned();
    };
    if !val.is_finite() {
        return raw.to_owned();
    }
    match mode {
        "plain" => {
            if trimmed.contains('.') {
                trimmed.to_owned()
            } else if let Ok(iv) = trimmed.parse::<i64>() {
                iv.to_string()
            } else {
                trimmed.to_owned()
            }
        }
        "compact-si" => {
            let abs = val.abs();
            if abs >= 1_000_000_000.0 {
                trim_unit(val / 1_000_000_000.0, "B")
            } else if abs >= 1_000_000.0 {
                trim_unit(val / 1_000_000.0, "M")
            } else if abs >= 1_000.0 {
                trim_unit(val / 1_000.0, "k")
            } else {
                trimmed.to_owned()
            }
        }
        "scientific" => {
            if val == 0.0 {
                "0e0".to_owned()
            } else {
                format!("{val:.2e}")
            }
        }
        _ => group_thousands(trimmed),
    }
}

fn trim_unit(scaled: f64, suffix: &str) -> String {
    let s = format!("{scaled:.1}");
    let s = s.strip_suffix(".0").unwrap_or(&s);
    format!("{s}{suffix}")
}

fn group_thousands(s: &str) -> String {
    let (sign, rest) = if let Some(r) = s.strip_prefix('-') {
        ("-", r)
    } else {
        ("", s)
    };
    let (int_part, frac_part) = match rest.split_once('.') {
        Some((a, b)) => (a, Some(b)),
        None => (rest, None),
    };
    if int_part.len() < 4 || !int_part.bytes().all(|b| b.is_ascii_digit()) {
        return s.to_owned();
    }
    let mut grouped = String::with_capacity(int_part.len() + int_part.len() / 3);
    for (idx, ch) in int_part.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    let int_out: String = grouped.chars().rev().collect();
    match frac_part {
        Some(f) => format!("{sign}{int_out}.{f}"),
        None => format!("{sign}{int_out}"),
    }
}
