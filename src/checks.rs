//! Output-measured quality checks for `cgsr`, measuring directly from `document.md` bytes.
//!
//! Only checks that plain Markdown bytes can actually prove are declared in [`cdsq_answers`];
//! colour, contrast, font, stroke, and unimplemented tone checks remain open/unproven.

use std::collections::BTreeMap;

use cgs::descriptions::EntryView;
use cgs::kit::{Check, Fault, Finding, Made, MadeOutput, Make};
use cgs::noun::{CdsqAnswer, CheckDecl, MarkKind, MarkPosition};
use cgs::reason::ReasonCode;
use cgs_design::LeftOut;
use cgs_tone::{CheckOptions, CheckOutcome};

use crate::plan::ReportPlan;
use crate::style::ResolvedReportStyle;

pub const CHECKS: [(&str, ReasonCode); 9] = [
    ("r.format", ReasonCode::Format),
    ("r.marks", ReasonCode::Mark),
    ("r.figures_alt", ReasonCode::AltText),
    ("r.brand_text", ReasonCode::TextWrong),
    ("r.layout", ReasonCode::OffStyle),
    ("r.outline_size", ReasonCode::Size),
    ("r.tone_language_tag", ReasonCode::Language),
    ("r.tone_prefer_words", ReasonCode::OffStyle),
    ("r.tone_heading_case", ReasonCode::Type),
];

fn ans(category: &str, field: &str, measure: &str) -> CdsqAnswer {
    CdsqAnswer {
        category: category.to_owned(),
        field: field.to_owned(),
        measure: Some(measure.to_owned()),
    }
}

fn tone_cdsq_id(id: &str) -> Option<&'static str> {
    match id {
        "r.tone_language_tag" => Some("cdsq.tone.language-tag"),
        "r.tone_prefer_words" => Some("cdsq.tone.prefer-words"),
        "r.tone_heading_case" => Some("cdsq.tone.heading-case"),
        _ => None,
    }
}

pub fn cdsq_answers(id: &str) -> Vec<CdsqAnswer> {
    if let Some(cdsq_id) = tone_cdsq_id(id)
        && let Some(info) = cgs_tone::CODE_CHECKS.iter().find(|c| c.id == cdsq_id)
    {
        return vec![ans("tone", info.field, info.measure)];
    }
    match id {
        "r.brand_text" => vec![
            ans("brand", "display-name", "text.exact_match"),
            ans("brand", "slogan", "text.exact_match"),
            ans("brand", "short-name", "text.exact_match"),
        ],
        "r.layout" => vec![
            ans("page", "header-place", "page.margin_place"),
            ans("page", "header-rule", "page.margin_rule"),
            ans("page", "footer-place", "page.margin_place"),
            ans("page", "footer-rule", "page.margin_rule"),
            ans("page", "paragraph-gap", "text.paragraph_gap"),
            ans("outline", "level", "structure.part_level"),
        ],
        "r.outline_size" => vec![
            ans("outline", "unit", "structure.unit"),
            ans("outline", "size", "structure.total_size"),
            ans("outline", "part-size", "structure.part_size"),
        ],
        _ => Vec::new(),
    }
}

pub fn declared() -> Vec<CheckDecl> {
    CHECKS
        .iter()
        .map(|&(id, code)| CheckDecl {
            id: id.to_owned(),
            code,
            answers: cdsq_answers(id),
        })
        .collect()
}

struct RCheck(&'static str, ReasonCode);

impl Check for RCheck {
    fn id(&self) -> &str {
        self.0
    }

    fn code(&self) -> ReasonCode {
        self.1
    }

    fn commit(&self) -> Option<String> {
        option_env!("CGS_BUILD_COMMIT").map(str::to_owned)
    }

    fn run(&self, made: &Made, make: &Make<'_>) -> Finding {
        run_check(self.0, made, make)
    }
}

pub fn all() -> Vec<Box<dyn Check>> {
    CHECKS
        .iter()
        .map(|&(id, code)| Box::new(RCheck(id, code)) as Box<dyn Check>)
        .collect()
}

fn find_document(outputs: &[MadeOutput]) -> Option<&MadeOutput> {
    outputs.iter().find(|o| o.role == "document")
}

fn extract_markdown(made: &Made) -> Result<&str, Finding> {
    let Some(out) = find_document(&made.outputs) else {
        return Err(Finding::Faults(vec![Fault::new(
            "missing output with role \"document\"",
            "emit a document output in Made::outputs",
        )]));
    };
    if out.media_type != "text/markdown" {
        return Err(Finding::Faults(vec![Fault::new(
            format!(
                "document output has media type {:?}, expected \"text/markdown\"",
                out.media_type
            ),
            "set document output media_type to \"text/markdown\"",
        )]));
    }
    let text = std::str::from_utf8(&out.bytes).map_err(|e| {
        Finding::Faults(vec![Fault::new(
            format!("document output is not valid UTF-8: {e}"),
            "emit valid UTF-8 Markdown bytes",
        )])
    })?;
    if text.trim().is_empty() {
        return Err(Finding::Faults(vec![Fault::new(
            "document output is empty",
            "render title, summary, and chapters into document.md",
        )]));
    }
    Ok(text)
}

fn parsed_plan(made: &Made) -> Option<ReportPlan> {
    made.settings
        .get("reportPlan")
        .and_then(|v| serde_json::from_value::<ReportPlan>(v.clone()).ok())
}

fn has_set_entry_field(make: &Make<'_>, cat: &str, field: &str) -> bool {
    make.entries.get(cat).is_some_and(|e| {
        e.fields
            .iter()
            .chain(e.parts.iter().flat_map(|p| p.fields.iter()))
            .any(|f| {
                f.id == field
                    && (f.value.as_ref().is_some_and(|v| !v.is_null()) || f.example.is_some())
            })
    })
}

fn has_skipped_cdsq_field(check_id: &str, make: &Make<'_>, style: &ResolvedReportStyle) -> bool {
    cdsq_answers(check_id).iter().any(|a| {
        style.has_less_far(&a.category, &a.field)
            && has_set_entry_field(make, &a.category, &a.field)
    })
}

/// The style of these entries for this order, as it was made and is checked.
pub(crate) fn style_of(
    make: &Make<'_>,
    entries: &BTreeMap<String, EntryView>,
) -> ResolvedReportStyle {
    ResolvedReportStyle::resolve_for_order(
        entries,
        make.person_words,
        make.order.language.as_deref(),
        make.tool.map(|t| &t.spec().uses.less_far),
        make.design.usual(),
    )
}

/// The described lengths that the finished text does not keep.
pub(crate) fn length_faults(
    made: &Made,
    make: &Make<'_>,
    entries: &BTreeMap<String, EntryView>,
) -> Vec<String> {
    match check_outline_size(made, make, &style_of(make, entries)) {
        Finding::Faults(faults) => faults.into_iter().map(|fault| fault.note).collect(),
        _ => Vec::new(),
    }
}

fn run_check(id: &str, made: &Made, make: &Make<'_>) -> Finding {
    let style = style_of(make, &LeftOut::noted(made).without(make.entries));
    if let Some(cdsq_id) = tone_cdsq_id(id) {
        return eval_tone_check(cdsq_id, made, make, &style);
    }
    let finding = match id {
        "r.format" => check_format(made, make.order.rough),
        "r.marks" => check_marks(made, make),
        "r.figures_alt" => check_figures_alt(made),
        "r.brand_text" => check_brand_text(made, Some(make), &style),
        "r.layout" => check_layout(made, &style),
        "r.outline_size" => check_outline_size(made, make, &style),
        other => Finding::fail(format!("unknown check {other}")),
    };
    if matches!(finding, Finding::Pass) && has_skipped_cdsq_field(id, make, &style) {
        return Finding::Unproven {
            note: format!("one or more answered fields in {id} are skipped by tool uses.less_far"),
        };
    }
    finding
}

fn strip_frontmatter_preserving_lines(md: &str) -> String {
    let lines: Vec<&str> = md.lines().collect();
    if lines.first().is_some_and(|l| l.trim() == "---")
        && let Some(end_rel) = lines.iter().skip(1).position(|l| l.trim() == "---")
    {
        let mut out = String::with_capacity(md.len());
        let cut = end_rel + 2;
        for _ in 0..cut {
            out.push('\n');
        }
        for line in &lines[cut..] {
            out.push_str(line);
            out.push('\n');
        }
        return out;
    }
    md.to_owned()
}

fn eval_tone_check(
    cdsq_id: &str,
    made: &Made,
    make: &Make<'_>,
    style: &ResolvedReportStyle,
) -> Finding {
    if let Some(field) = cdsq_id.strip_prefix("cdsq.tone.") {
        if style.has_less_far("tone", field)
            && has_set_entry_field(make, "tone", field)
            && !(field == "language-tag" && make.order.language.is_some())
        {
            return Finding::Unproven {
                note: format!("tone.{field} is skipped by tool uses.less_far"),
            };
        }
        if made
            .not_followed
            .iter()
            .any(|nf| nf.category == "tone" && nf.field == field)
            && !(field == "language-tag" && make.order.language.is_some())
        {
            return Finding::Unproven {
                note: format!("tone.{field} was not followed"),
            };
        }
    }
    let md = match extract_markdown(made) {
        Ok(s) => s,
        Err(f) => return f,
    };
    let clean_md = strip_frontmatter_preserving_lines(md);
    let known_proper: Vec<&str> = [
        style.brand.display_name.as_deref(),
        style.brand.short_name.as_deref(),
    ]
    .into_iter()
    .flatten()
    .collect();
    let opts = CheckOptions {
        language_override: make.order.language.as_deref(),
        bare_title: false,
        is_sung: false,
        known_proper_nouns: &known_proper,
    };
    match cgs_tone::check(cdsq_id, &style.tone, &clean_md, &opts) {
        CheckOutcome::Pass => Finding::Pass,
        CheckOutcome::Fail(faults) => Finding::Faults(
            faults
                .into_iter()
                .map(|f| Fault::new(f.note, f.fix).with_place(f.place))
                .collect(),
        ),
        CheckOutcome::Unproven { reason } => Finding::Unproven { note: reason },
    }
}

fn faults_or_pass(faults: Vec<Fault>) -> Finding {
    if faults.is_empty() {
        Finding::Pass
    } else {
        Finding::Faults(faults)
    }
}

/// Tracks fenced Markdown code blocks (`>= 3` backticks), closing only on a matching or longer
/// backtick fence so fences embedded inside code blocks do not end the block early.
fn step_fence(trimmed: &str, active_fence: &mut Option<usize>) -> bool {
    let bt = trimmed.bytes().take_while(|&b| b == b'`').count();
    match *active_fence {
        None if bt >= 3 => {
            *active_fence = Some(bt);
            true
        }
        None => false,
        Some(open_bt) => {
            if bt >= open_bt && trimmed[bt..].trim().is_empty() {
                *active_fence = None;
            }
            true
        }
    }
}

/// Counts unescaped `|` separators on a Markdown table line.
fn split_md_table_cells(line: &str) -> Option<usize> {
    let t = line.trim();
    if !t.starts_with('|') || !t.ends_with('|') || t.len() < 2 {
        return None;
    }
    let inner = &t[1..t.len() - 1];
    let mut cols = 1usize;
    let mut escaped = false;
    for ch in inner.chars() {
        if escaped {
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == '|' {
            cols += 1;
        }
    }
    Some(cols)
}

fn check_format(made: &Made, order_rough: bool) -> Finding {
    let md = match extract_markdown(made) {
        Ok(s) => s,
        Err(f) => return f,
    };
    let mut faults = Vec::new();
    let mut lines = md.lines();
    if let Some(first) = lines.next()
        && first.trim() == "---"
        && !lines.any(|l| l.trim() == "---")
    {
        faults.push(
            Fault::new(
                "unclosed YAML frontmatter delimiter '---'",
                "close frontmatter with a matching '---' line",
            )
            .with_place("frontmatter"),
        );
    }
    if !md.lines().any(|l| l.starts_with("# ")) {
        faults.push(
            Fault::new(
                "missing top-level '# Title' Markdown heading",
                "render the report title as '# <title>'",
            )
            .with_place("heading"),
        );
    }
    let mut active_fence = None;
    let mut table_cols: Option<usize> = None;
    for (idx, line) in md.lines().enumerate() {
        let trimmed = line.trim();
        if step_fence(trimmed, &mut active_fence) {
            table_cols = None;
            continue;
        }
        if trimmed.contains("![](") {
            faults.push(
                Fault::new(
                    format!("line {} has image syntax with empty alt text", idx + 1),
                    "provide descriptive alt text inside ![alt](path)",
                )
                .with_place(format!("line-{}", idx + 1)),
            );
        }
        if !order_rough && trimmed.contains("](rough://") {
            faults.push(
                Fault::new(
                    format!(
                        "line {} contains rough placeholder URI in finished report",
                        idx + 1
                    ),
                    "omit missing optional figures or resolve a real graphic target before finishing",
                )
                .with_place(format!("line-{}", idx + 1)),
            );
        }
        if let Some(cols) = split_md_table_cells(trimmed) {
            match table_cols {
                None => table_cols = Some(cols),
                Some(expected) if cols != expected => {
                    faults.push(
                        Fault::new(
                            format!(
                                "line {} has {cols} Markdown table columns, expected {expected}",
                                idx + 1
                            ),
                            "escape '|' inside cells and match header column count",
                        )
                        .with_place(format!("line-{}", idx + 1)),
                    );
                }
                _ => {}
            }
        } else {
            table_cols = None;
        }
    }
    faults_or_pass(faults)
}

fn check_marks(made: &Made, make: &Make<'_>) -> Finding {
    let md = match extract_markdown(made) {
        Ok(s) => s,
        Err(f) => return f,
    };
    let Some(plan) = parsed_plan(made) else {
        return Finding::Faults(vec![Fault::new(
            "missing reportPlan in settings",
            "include compiled reportPlan in Made::settings",
        )]);
    };
    let mut faults = Vec::new();
    for base in ["chapter", "figure", "table"] {
        if !made
            .marks
            .iter()
            .any(|m| m.id == base && m.kind == MarkKind::Place)
        {
            faults.push(Fault::new(
                format!("missing base '{base}' mark"),
                format!("emit a Place mark with id '{base}'"),
            ));
        }
    }

    let md_lines: Vec<&str> = md.lines().collect();
    for ch in &plan.chapters {
        let mid = format!("chapter:{}", ch.id);
        match made
            .marks
            .iter()
            .find(|m| m.id == mid && m.kind == MarkKind::Place)
        {
            None => faults.push(
                Fault::new(
                    format!("missing chapter mark {mid:?}"),
                    "emit chapter:<id> mark for every planned chapter",
                )
                .with_place(ch.id.clone()),
            ),
            Some(m) => {
                if let MarkPosition::Number(ln) = m.position {
                    let ok = usize::try_from(ln)
                        .ok()
                        .and_then(|n| md_lines.get(n.saturating_sub(1)))
                        .is_some_and(|line| line.trim_start().starts_with('#'));
                    if !ok {
                        faults.push(
                            Fault::new(
                                format!("mark {mid:?} points to line {ln}, which is not a heading"),
                                "record exact 1-based heading line numbers in chapter marks",
                            )
                            .with_place(ch.id.clone()),
                        );
                    }
                }
            }
        }
    }

    let all_figs = plan
        .cover_figure
        .iter()
        .chain(plan.chapters.iter().flat_map(|c| c.figures.iter()));
    for fig in all_figs {
        let fid = format!("figure:{}", fig.id);
        match made
            .marks
            .iter()
            .find(|m| m.id == fid && m.kind == MarkKind::Place)
        {
            None => faults.push(
                Fault::new(
                    format!("missing figure mark {fid:?}"),
                    "emit figure:<id> mark for every cover and chapter figure",
                )
                .with_place(fig.id.clone()),
            ),
            Some(m) => {
                if let MarkPosition::Number(ln) = m.position {
                    let ok = usize::try_from(ln)
                        .ok()
                        .and_then(|n| md_lines.get(n.saturating_sub(1)))
                        .is_some_and(|line| line.trim_start().starts_with("!["));
                    if !ok {
                        faults.push(
                            Fault::new(
                                format!(
                                    "mark {fid:?} points to line {ln}, which is not a Markdown image"
                                ),
                                "record exact 1-based image line numbers in figure marks",
                            )
                            .with_place(fig.id.clone()),
                        );
                    }
                }
            }
        }
    }

    for tbl in plan.chapters.iter().flat_map(|c| c.tables.iter()) {
        let tid = format!("table:{}", tbl.id);
        match made
            .marks
            .iter()
            .find(|m| m.id == tid && m.kind == MarkKind::Place)
        {
            None => faults.push(
                Fault::new(
                    format!("missing table mark {tid:?}"),
                    "emit table:<id> mark for every planned table",
                )
                .with_place(tbl.id.clone()),
            ),
            Some(m) => {
                if let MarkPosition::Number(ln) = m.position {
                    let ok = usize::try_from(ln)
                        .ok()
                        .and_then(|n| md_lines.get(n.saturating_sub(1)))
                        .is_some_and(|line| line.trim_start().starts_with('|'));
                    if !ok {
                        faults.push(
                            Fault::new(
                                format!(
                                    "mark {tid:?} points to line {ln}, which is not a Markdown table"
                                ),
                                "record exact 1-based table header line numbers in table marks",
                            )
                            .with_place(tbl.id.clone()),
                        );
                    }
                }
            }
        }
    }

    if !make.order.rough {
        for part in &plan.parts {
            if part.rough {
                faults.push(
                    Fault::new(
                        format!(
                            "finished report.document embeds rough part {:?} ({} v{})",
                            part.role, part.work, part.version
                        ),
                        "re-order finished versions of rough contracted parts before finishing the report",
                    )
                    .with_place(part.role.clone()),
                );
            }
        }
    }
    faults_or_pass(faults)
}

/// Measures alt text directly from rendered Markdown image lines in `document.md`.
fn check_figures_alt(made: &Made) -> Finding {
    let md = match extract_markdown(made) {
        Ok(s) => s,
        Err(f) => return f,
    };
    let mut faults = Vec::new();
    let mut active_fence = None;
    for (idx, line) in md.lines().enumerate() {
        let trimmed = line.trim();
        if step_fence(trimmed, &mut active_fence) {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("![")
            && let Some((alt, _target)) = rest.split_once("](")
            && alt.trim().is_empty()
        {
            faults.push(
                Fault::new(
                    format!("figure at line {} has blank alt text", idx + 1),
                    "supply descriptive alt text inside ![alt](target)",
                )
                .with_place(format!("line-{}", idx + 1)),
            );
        }
    }
    faults_or_pass(faults)
}

/// Measures brand text directly from `document.md` bytes; returns `Unproven` when header and
/// footer strips are suppressed so any set brand text field cannot be measured.
fn check_brand_text(made: &Made, make: Option<&Make<'_>>, style: &ResolvedReportStyle) -> Finding {
    let md = match extract_markdown(made) {
        Ok(s) => s,
        Err(f) => return f,
    };
    let has_brand_text = style.brand.display_name.is_some()
        || style.brand.slogan.is_some()
        || style.brand.short_name.is_some();
    if !has_brand_text {
        return Finding::Pass;
    }
    let header_off = style.page.header_place == "none";
    let footer_off = style.page.footer_place == "none";

    let mut faults = Vec::new();
    let mut suppressed_any = false;
    if header_off {
        if style.brand.display_name.is_some()
            || style.brand.slogan.is_some()
            || make.is_some_and(|m| {
                has_set_entry_field(m, "brand", "display-name")
                    || has_set_entry_field(m, "brand", "slogan")
            })
        {
            suppressed_any = true;
        }
    } else {
        if let Some(dn) = &style.brand.display_name
            && !md.contains(dn)
        {
            faults.push(
                Fault::new(
                    format!("brand display-name {dn:?} missing from rendered document.md"),
                    "include brand display-name in the report header strip",
                )
                .with_place("header"),
            );
        }
        if let Some(sl) = &style.brand.slogan
            && !md.contains(sl)
        {
            faults.push(
                Fault::new(
                    format!("brand slogan {sl:?} missing from rendered document.md"),
                    "include brand slogan in the report header strip",
                )
                .with_place("header"),
            );
        }
    }
    if footer_off {
        if style.brand.short_name.is_some()
            || make.is_some_and(|m| has_set_entry_field(m, "brand", "short-name"))
        {
            suppressed_any = true;
        }
    } else if let Some(sn) = &style.brand.short_name
        && !md.contains(sn)
    {
        faults.push(
            Fault::new(
                format!("brand short-name {sn:?} missing from rendered document.md"),
                "include brand short-name in the report footer strip",
            )
            .with_place("footer"),
        );
    }
    if !faults.is_empty() {
        return Finding::Faults(faults);
    }
    if suppressed_any {
        return Finding::Unproven {
            note:
                "header-place or footer-place is \"none\", so set brand text slot(s) are suppressed"
                    .to_owned(),
        };
    }
    Finding::Pass
}

/// Strips optional YAML frontmatter from `document.md` and returns the remaining lines.
fn strip_frontmatter_lines(md: &str) -> Vec<&str> {
    let lines: Vec<&str> = md.lines().collect();
    if lines.first().is_some_and(|l| l.trim() == "---")
        && let Some(end_idx) = lines.iter().skip(1).position(|l| l.trim() == "---")
    {
        return lines[end_idx + 2..].to_vec();
    }
    lines
}

fn check_layout(made: &Made, style: &ResolvedReportStyle) -> Finding {
    let md = match extract_markdown(made) {
        Ok(s) => s,
        Err(f) => return f,
    };
    let Some(plan) = parsed_plan(made) else {
        return Finding::Unproven {
            note: "missing reportPlan".to_owned(),
        };
    };
    let mut faults = Vec::new();
    let body_lines = strip_frontmatter_lines(md);

    let has_contents_heading = body_lines
        .iter()
        .any(|l| l.trim().eq_ignore_ascii_case("## contents"));
    if plan.include_toc && !plan.chapters.is_empty() && !has_contents_heading {
        faults.push(
            Fault::new(
                "Table of Contents is enabled but '## Contents' is absent",
                "render '## Contents' links when TOC is enabled",
            )
            .with_place("toc"),
        );
    }
    if !plan.include_toc && has_contents_heading {
        faults.push(
            Fault::new(
                "Table of Contents is disabled but '## Contents' was rendered",
                "omit '## Contents' when TOC is disabled",
            )
            .with_place("toc"),
        );
    }

    // Measure header strip & rule directly from body_lines before `# <title>`.
    let title_pos = body_lines
        .iter()
        .position(|l| l.starts_with("# "))
        .unwrap_or(body_lines.len());
    let pre_title = &body_lines[..title_pos];
    let has_header_strip = pre_title
        .iter()
        .any(|l| l.starts_with('*') && l.ends_with('*') && l.len() > 2);
    let has_header_rule = pre_title.iter().any(|l| l.trim() == "---");
    if style.page.header_place == "none"
        && !style.has_less_far("page", "header-place")
        && has_header_strip
    {
        faults.push(
            Fault::new(
                "page.header-place is \"none\" but a header strip was rendered",
                "omit the header strip when header-place is \"none\"",
            )
            .with_place("header"),
        );
    }
    if style.page.header_place != "none" && plan.brand_header.is_some() {
        if !has_header_strip && !style.has_less_far("page", "header-place") {
            faults.push(
                Fault::new(
                    "header strip missing above report title",
                    "render header strip before '# Title'",
                )
                .with_place("header"),
            );
        }
        if !style.has_less_far("page", "header-rule") {
            if style.page.header_rule == "hairline" && !has_header_rule {
                faults.push(
                    Fault::new(
                        "page.header-rule is \"hairline\" but no '---' rule follows the header strip",
                        "emit '---' after the header strip",
                    )
                    .with_place("header"),
                );
            }
            if style.page.header_rule == "none" && has_header_rule {
                faults.push(
                    Fault::new(
                        "page.header-rule is \"none\" but a '---' rule was emitted above '# Title'",
                        "omit '---' when header-rule is \"none\"",
                    )
                    .with_place("header"),
                );
            }
        }
    }

    // Measure footer strip & rule from the tail of body_lines.
    let tail_non_empty: Vec<&str> = body_lines
        .iter()
        .copied()
        .rev()
        .filter(|l| !l.trim().is_empty())
        .take(2)
        .collect();
    let has_footer_strip = plan.brand_footer.as_ref().is_some_and(|f| {
        tail_non_empty
            .first()
            .is_some_and(|l| *l == format!("*{f}*"))
    });
    let has_footer_rule = tail_non_empty.get(1).is_some_and(|l| *l == "---");
    let leaked_footer_strip = tail_non_empty.first().is_some_and(|l| {
        l.starts_with('*')
            && l.ends_with('*')
            && l.len() > 2
            && !l.starts_with("*Figure (")
            && !l.starts_with("*Table (")
            && !l.starts_with("*Sidenote (")
            && (has_footer_rule
                || l.contains('©')
                || style
                    .brand
                    .short_name
                    .as_deref()
                    .is_some_and(|sn| l.contains(sn))
                || plan
                    .chapters
                    .last()
                    .and_then(|c| c.paragraphs.last())
                    .is_none_or(|p| *l != p))
    });
    if style.page.footer_place == "none"
        && !style.has_less_far("page", "footer-place")
        && leaked_footer_strip
    {
        faults.push(
            Fault::new(
                "page.footer-place is \"none\" but a footer strip was rendered",
                "omit the footer strip when footer-place is \"none\"",
            )
            .with_place("footer"),
        );
    }
    if style.page.footer_place != "none" && plan.brand_footer.is_some() {
        if !has_footer_strip && !style.has_less_far("page", "footer-place") {
            faults.push(
                Fault::new(
                    "footer strip missing at end of document.md",
                    "render footer strip at the end of document.md",
                )
                .with_place("footer"),
            );
        }
        if !style.has_less_far("page", "footer-rule") {
            if style.page.footer_rule == "hairline" && !has_footer_rule {
                faults.push(
                    Fault::new(
                        "page.footer-rule is \"hairline\" but no '---' rule precedes the footer strip",
                        "emit '---' above the footer strip",
                    )
                    .with_place("footer"),
                );
            }
            if style.page.footer_rule == "none" && has_footer_rule {
                faults.push(
                    Fault::new(
                        "page.footer-rule is \"none\" but a '---' rule precedes the footer strip",
                        "omit '---' when footer-rule is \"none\"",
                    )
                    .with_place("footer"),
                );
            }
        }
    }

    // Measure notes placement (including "none").
    let has_notes = plan.chapters.iter().any(|c| !c.notes.is_empty());
    if has_notes && !style.has_less_far("page", "notes-placement") {
        match style.page.notes_placement.as_str() {
            "footnote" => {
                if !md.contains("[^")
                    || !md.lines().any(|l| l.starts_with("[^") && l.contains("]: "))
                {
                    faults.push(
                        Fault::new(
                            "notes-placement is \"footnote\" but matching '[^id]' reference/definition is missing",
                            "render inline '[^id]' references and '[^id]:' definitions",
                        )
                        .with_place("notes"),
                    );
                }
            }
            "endnote" => {
                let has_notes_heading = body_lines
                    .iter()
                    .any(|l| l.trim().eq_ignore_ascii_case("## notes"));
                if !has_notes_heading || md.lines().any(|l| l.starts_with("[^")) {
                    faults.push(
                        Fault::new(
                            "notes-placement is \"endnote\" but '## Notes' is missing or footnote syntax leaked",
                            "render '## Notes' at the end without '[^id]' footnotes",
                        )
                        .with_place("notes"),
                    );
                }
            }
            "sidenote" => {
                if !md.contains("*Sidenote (") {
                    faults.push(
                        Fault::new(
                            "notes-placement is \"sidenote\" but no sidenote blockquotes appear",
                            "render '> *Sidenote (id):* ...' when notes-placement is \"sidenote\"",
                        )
                        .with_place("notes"),
                    );
                }
            }
            "none"
                if md.contains("[^")
                    || body_lines
                        .iter()
                        .any(|l| l.trim().eq_ignore_ascii_case("## notes"))
                    || md.contains("*Sidenote (") =>
            {
                faults.push(
                    Fault::new(
                        "notes-placement is \"none\" but notes were rendered in document.md",
                        "omit footnotes, endnotes, and sidenotes when notes-placement is \"none\"",
                    )
                    .with_place("notes"),
                );
            }
            _ => {}
        }
    }

    // Measure paragraph-gap directly from blank lines strictly between consecutive prose
    // paragraphs inside multi-paragraph chapters.
    let md_lines: Vec<&str> = md.lines().collect();
    let doc_end = document_body_end(&md_lines, &plan);
    let ch_ranges = chapter_line_ranges(&plan, &made.marks, doc_end);
    let mut para_gaps = Vec::new();
    for (ch_id, start, end) in &ch_ranges {
        let Some(ch) = plan.chapters.iter().find(|c| &c.id == ch_id) else {
            continue;
        };
        if ch.paragraphs.len() < 2 {
            continue;
        }
        let mut active_fence = None;
        let mut prev_was_prose = false;
        let mut blank_run = 0usize;
        let slice = &md_lines[*start..*end];
        for (rel_idx, line) in slice.iter().enumerate() {
            let t = line.trim();
            if rel_idx == 0 && t.starts_with('#') {
                continue;
            }
            if step_fence(t, &mut active_fence) {
                prev_was_prose = false;
                blank_run = 0;
                continue;
            }
            if t.eq_ignore_ascii_case("## contents")
                || t.eq_ignore_ascii_case("## notes")
                || t.eq_ignore_ascii_case("## appendix")
            {
                break;
            }
            if t.is_empty() {
                if prev_was_prose {
                    blank_run += 1;
                }
                continue;
            }
            let is_italic_caption = is_italic_caption_line(t, &slice[rel_idx + 1..]);
            let is_non_prose = t.starts_with('#')
                || t.starts_with("![")
                || t.starts_with('|')
                || t.starts_with("[^")
                || t.starts_with('>')
                || t.starts_with("- ")
                || t == "---"
                || is_italic_caption;
            if is_non_prose {
                prev_was_prose = false;
                blank_run = 0;
            } else {
                if prev_was_prose {
                    para_gaps.push(blank_run);
                }
                prev_was_prose = true;
                blank_run = 0;
            }
        }
    }
    if !para_gaps.is_empty() && !style.has_less_far("page", "paragraph-gap") {
        if style.page.paragraph_gap_lines >= 2.0 && para_gaps.iter().any(|&g| g < 2) {
            faults.push(
                Fault::new(
                    "page.paragraph-gap >= 2 requires two blank lines between consecutive prose paragraphs",
                    "emit two blank lines after each paragraph when paragraph-gap >= 2",
                )
                .with_place("paragraph-gap"),
            );
        }
        if style.page.paragraph_gap_lines < 2.0 && para_gaps.iter().any(|&g| g >= 2) {
            faults.push(
                Fault::new(
                    "page.paragraph-gap < 2 expects a single blank line between consecutive prose paragraphs",
                    "emit one blank line between paragraphs when paragraph-gap < 2",
                )
                .with_place("paragraph-gap"),
            );
        }
    }

    // Measure chapter heading levels directly from `#` prefixes at chapter marks in document.md.
    if !style.has_less_far("outline", "level") {
        for ch in &plan.chapters {
            let mid = format!("chapter:{}", ch.id);
            if let Some(m) = made.marks.iter().find(|m| m.id == mid)
                && let MarkPosition::Number(ln) = m.position
                && let Some(line) = usize::try_from(ln)
                    .ok()
                    .and_then(|n| md_lines.get(n.saturating_sub(1)))
            {
                let hashes = line.trim_start().chars().take_while(|c| *c == '#').count() as u32;
                if hashes != ch.level {
                    faults.push(
                        Fault::new(
                            format!(
                                "chapter {:?} rendered heading level {hashes}, expected {}",
                                ch.id, ch.level
                            ),
                            "render chapter heading with '#' repeated to match outline level",
                        )
                        .with_place(ch.id.clone()),
                    );
                }
            }
        }
    }

    if !faults.is_empty() {
        return Finding::Faults(faults);
    }
    if para_gaps.is_empty()
        && style
            .used_fields
            .get("page")
            .is_some_and(|fields| fields.iter().any(|f| f == "paragraph-gap"))
    {
        return Finding::Unproven {
            note: "page.paragraph-gap cannot be verified because no chapter has two consecutive prose paragraphs".to_owned(),
        };
    }
    Finding::Pass
}

fn is_italic_caption_line(trimmed: &str, following: &[&str]) -> bool {
    if trimmed.starts_with("*Table (")
        || trimmed.starts_with("*Figure (")
        || trimmed.starts_with("*Sidenote (")
    {
        return true;
    }
    if trimmed.starts_with('*')
        && trimmed.ends_with('*')
        && trimmed.len() > 2
        && let Some(next_non_empty) = following.iter().map(|l| l.trim()).find(|l| !l.is_empty())
        && next_non_empty.bytes().take_while(|&b| b == b'`').count() >= 3
    {
        return true;
    }
    false
}

/// Returns the index in `lines` right before the trailing footer strip (and its preceding `---` rule).
fn document_body_end(lines: &[&str], plan: &ReportPlan) -> usize {
    let mut end = lines.len();
    while end > 0 && lines[end - 1].trim().is_empty() {
        end -= 1;
    }
    if end > 0 {
        let tail = lines[end - 1].trim();
        let expected_match = plan
            .brand_footer
            .as_ref()
            .is_some_and(|bf| tail == format!("*{bf}*"));
        let generic_footer = tail.starts_with('*')
            && tail.ends_with('*')
            && tail.len() > 2
            && !tail.starts_with("*Figure (")
            && !tail.starts_with("*Table (")
            && !tail.starts_with("*Sidenote (")
            && (end >= 2 && lines[end - 2].trim() == "---"
                || end >= 3 && lines[end - 2].trim().is_empty() && lines[end - 3].trim() == "---"
                || tail.contains('©'));
        if expected_match || generic_footer {
            end -= 1;
            while end > 0 && lines[end - 1].trim().is_empty() {
                end -= 1;
            }
            if end > 0 && lines[end - 1].trim() == "---" {
                end -= 1;
            }
        }
    }
    end
}

fn chapter_line_ranges(
    plan: &ReportPlan,
    marks: &[cgs::noun::Mark],
    doc_end: usize,
) -> Vec<(String, usize, usize)> {
    let mut ch_ranges: Vec<(String, usize, usize)> = Vec::new();
    for ch in &plan.chapters {
        let mid = format!("chapter:{}", ch.id);
        if let Some(m) = marks.iter().find(|m| m.id == mid)
            && let MarkPosition::Number(ln) = m.position
            && let Ok(idx) = usize::try_from(ln)
            && idx >= 1
        {
            ch_ranges.push((ch.id.clone(), idx - 1, doc_end));
        }
    }
    ch_ranges.sort_by_key(|(_, start, _)| *start);
    for i in 0..ch_ranges.len() {
        let start = ch_ranges[i].1.min(doc_end);
        let next_start = ch_ranges
            .get(i + 1)
            .map(|(_, s, _)| (*s).min(doc_end))
            .unwrap_or(doc_end);
        ch_ranges[i].1 = start;
        ch_ranges[i].2 = next_start.max(start);
    }
    ch_ranges
}

/// Counts prose words in a slice of rendered Markdown lines, skipping code fences, rules,
/// images, tables, footnote definitions, and italic captions, and stopping before trailing sections.
fn count_markdown_prose_lines(slice: &[&str]) -> u32 {
    let mut total = 0u32;
    let mut active_fence = None;
    for (rel_idx, line) in slice.iter().enumerate() {
        let t = line.trim();
        if step_fence(t, &mut active_fence) {
            continue;
        }
        if t.is_empty() || t == "---" {
            continue;
        }
        if t.starts_with("![") || t.starts_with('|') || t.starts_with("[^") {
            continue;
        }
        if is_italic_caption_line(t, &slice[rel_idx + 1..]) {
            continue;
        }
        if t.eq_ignore_ascii_case("## contents")
            || t.eq_ignore_ascii_case("## notes")
            || t.eq_ignore_ascii_case("## appendix")
        {
            break;
        }
        let cleaned = t.trim_start_matches('#').trim_start_matches('>').trim();
        total += u32::try_from(cleaned.split_whitespace().count()).unwrap_or(0);
    }
    total
}

/// Counts chapter prose words and total body prose words directly from `document.md` bytes,
/// without relying on `settings.reportPlan.total_words`.
fn measure_markdown_words(
    md: &str,
    plan: &ReportPlan,
    marks: &[cgs::noun::Mark],
) -> (u32, Vec<(String, u32)>) {
    let lines: Vec<&str> = md.lines().collect();
    let doc_end = document_body_end(&lines, plan);
    let ch_ranges = chapter_line_ranges(plan, marks, doc_end);

    let mut per_chapter = Vec::new();
    let mut total = 0u32;
    for (id, start, end) in ch_ranges {
        let w = count_markdown_prose_lines(&lines[start..end]);
        total += w;
        per_chapter.push((id, w));
    }
    // Also include appendix list words if `## Appendix` is rendered.
    if let Some(app_idx) = lines[..doc_end]
        .iter()
        .position(|l| l.trim().eq_ignore_ascii_case("## appendix"))
    {
        for line in &lines[app_idx + 1..doc_end] {
            let t = line.trim();
            if t.starts_with("## ") || t == "---" || t.starts_with('*') || t.starts_with("[^") {
                break;
            }
            if let Some(item) = t.strip_prefix("- ") {
                total += u32::try_from(item.split_whitespace().count()).unwrap_or(0);
            }
        }
    }
    (total, per_chapter)
}

fn check_outline_size(made: &Made, make: &Make<'_>, style: &ResolvedReportStyle) -> Finding {
    if make.order.rough {
        return Finding::Unproven {
            note: "rough skeleton omits final word-count budget check".to_owned(),
        };
    }
    let md = match extract_markdown(made) {
        Ok(s) => s,
        Err(f) => return f,
    };
    let Some(plan) = parsed_plan(made) else {
        return Finding::Unproven {
            note: "missing reportPlan".to_owned(),
        };
    };
    if style.outline.unit != "words" {
        return Finding::Unproven {
            note: format!(
                "outline unit {:?} is not \"words\"; word-count check skipped",
                style.outline.unit
            ),
        };
    }
    let (measured_total, measured_chapters) = measure_markdown_words(md, &plan, &made.marks);
    let mut faults = Vec::new();
    if let Some([raw_min, raw_max]) = style.outline.size {
        if raw_min > raw_max {
            faults.push(
                Fault::new(
                    format!("outline.size range [{raw_min}, {raw_max}] is inverted"),
                    "set outline.size to [min, max] with min <= max",
                )
                .with_place("outline.size"),
            );
        } else if measured_total < raw_min || measured_total > raw_max {
            faults.push(
                Fault::new(
                    format!(
                        "measured document.md prose word count {measured_total} is outside outline.size [{raw_min}, {raw_max}]"
                    ),
                    format!("adjust chapter prose to stay within {raw_min}..={raw_max} words"),
                )
                .with_place("outline.size"),
            );
        }
    }
    for ch in &plan.chapters {
        let matched = style.outline.parts.iter().find(|p| {
            ch.role
                .as_deref()
                .is_some_and(|r| p.role.as_deref() == Some(r))
                || p.id == ch.id
        });
        if let Some(op) = matched
            && let Some([raw_min, raw_max]) = op.part_size
        {
            let cw = measured_chapters
                .iter()
                .find(|(id, _)| id == &ch.id)
                .map(|(_, w)| *w)
                .unwrap_or(0);
            if raw_min > raw_max {
                faults.push(
                    Fault::new(
                        format!(
                            "chapter {:?} part-size range [{raw_min}, {raw_max}] is inverted",
                            ch.id
                        ),
                        "set part-size to [min, max] with min <= max",
                    )
                    .with_place(ch.id.clone()),
                );
            } else if cw < raw_min || cw > raw_max {
                faults.push(
                    Fault::new(
                        format!(
                            "measured chapter {:?} word count {cw} is outside part-size [{raw_min}, {raw_max}]",
                            ch.id
                        ),
                        format!("adjust chapter {:?} to {raw_min}..={raw_max} words", ch.id),
                    )
                    .with_place(ch.id.clone()),
                );
            }
        }
    }
    if style.outline.size.is_none() && style.outline.parts.iter().all(|p| p.part_size.is_none()) {
        return Finding::Pass;
    }
    faults_or_pass(faults)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use cgs::kit::{Finding, Made, MadeOutput};
    use cgs::noun::{By, Mark, MarkKind, MarkPosition, Rights};
    use serde_json::Map;

    use super::*;
    use crate::brief::NoteSpec;
    use crate::plan::{PlannedChapter, PlannedFigure, PlannedTable, ReportPlan};
    use crate::style::ResolvedReportStyle;

    #[test]
    fn unit_checks_catch_broken_format_brand_text_alt_and_layout() {
        let mut style = ResolvedReportStyle::resolve(&BTreeMap::new(), &[]);
        style.brand.display_name = Some("Harbor House".to_owned());
        style.brand.short_name = Some("Harbor".to_owned());
        let plan = ReportPlan {
            contract: cgs::CONTRACT,
            kind: "report.document".to_owned(),
            rough: false,
            title: "Broken".to_owned(),
            subtitle: None,
            summary: "Summary".to_owned(),
            reference: None,
            author: None,
            date: None,
            contact: None,
            tags: Vec::new(),
            frontmatter: false,
            include_toc: true,
            include_appendix: false,
            language: None,
            cover_figure: Some(PlannedFigure {
                id: "cover".to_owned(),
                caption: "Cover".to_owned(),
                alt: Some("Real alt".to_owned()),
                asset_path: Some("cgs://work/v1/svg".to_owned()),
                part_work: None,
                part_version: None,
            }),
            chapters: vec![PlannedChapter {
                id: "ch1".to_owned(),
                title: "Chapter 1".to_owned(),
                level: 2,
                role: None,
                transition: None,
                paragraphs: vec!["Body".to_owned()],
                figures: Vec::new(),
                tables: vec![PlannedTable {
                    id: "t1".to_owned(),
                    caption: None,
                    headers: vec!["A".to_owned()],
                    rows: vec![vec!["1".to_owned()]],
                    format_cells: Vec::new(),
                    part_work: None,
                    part_version: None,
                }],
                callouts: Vec::new(),
                code_blocks: Vec::new(),
                notes: vec![NoteSpec {
                    id: "n1".to_owned(),
                    text: "Missing footnote".to_owned(),
                }],
            }],
            appendix: Vec::new(),
            parts: Vec::new(),
            inputs: Vec::new(),
            design: style.design_json(),
            words: Vec::new(),
            brand_header: Some("Harbor House".to_owned()),
            brand_footer: Some("Harbor".to_owned()),
            total_words: 1,
        };
        let mut settings = Map::new();
        settings.insert(
            "reportPlan".to_owned(),
            serde_json::to_value(&plan).unwrap(),
        );
        let made = Made {
            outputs: vec![MadeOutput {
                role: "document".to_owned(),
                bytes: b"---\nunclosed\n![]()\n![ ](rough://figure/cover)\n".to_vec(),
                media_type: "text/markdown".to_owned(),
                pixels: None,
                duration_ms: None,
            }],
            alt: BTreeMap::new(),
            captions: Vec::new(),
            language: None,
            rights: Rights {
                holder: "House".to_owned(),
                license: "CC-BY-4.0".to_owned(),
                territories: vec!["001".to_owned()],
                audience: "general".to_owned(),
                third_party: Vec::new(),
            },
            people: Vec::new(),
            settings,
            prompt: None,
            seed: None,
            by: By::CODE,
            used_fields: BTreeMap::new(),
            not_followed: Vec::new(),
            adjustments: Vec::new(),
            check_results: Vec::new(),
            marks: vec![Mark {
                id: "chapter".to_owned(),
                kind: MarkKind::Place,
                position: MarkPosition::Number(1),
                length: Some(1),
                words: None,
            }],
        };

        assert!(matches!(check_format(&made, false), Finding::Faults(_)));
        assert!(matches!(check_figures_alt(&made), Finding::Faults(_)));
        assert!(matches!(
            check_brand_text(&made, None, &style),
            Finding::Faults(_)
        ));
        assert!(matches!(check_layout(&made, &style), Finding::Faults(_)));
    }
}
