//! Compiles a `report.document` brief + resolved `cds` style + inputs + contracted parts
//! (`outline.plan`, `text.passage`, `graphic.*`, `table.sheet`) into a deterministic
//! [`ReportPlan`].

use std::collections::{BTreeMap, BTreeSet};

use cgs::kit::{InputBlob, Make, PartsCall};
use cgs::noun::{Mark, MarkKind, MarkPosition};
use cgs::parts::{PartOrder, PartWork};
use cgs::{Refusal, Result};
use cgs_tone::{HeadingCase, WordSwap};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::brief::{
    BriefRights, CalloutSpec, ChapterSpec, CodeBlockSpec, FigureSpec, NoteSpec, ReportBrief,
    TableColumnKind, TableSpec,
};
use crate::style::ResolvedReportStyle;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanInput {
    pub role: String,
    pub media_type: String,
    pub digest: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachedPart {
    pub role: String,
    pub kind: String,
    pub work: String,
    pub version: u32,
    pub rough: bool,
    pub media_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_uri: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<Mark>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedFigure {
    pub id: String,
    pub caption: String,
    pub alt: Option<String>,
    pub asset_path: Option<String>,
    pub part_work: Option<String>,
    pub part_version: Option<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedTable {
    pub id: String,
    pub caption: Option<String>,
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub format_cells: Vec<Vec<bool>>,
    pub part_work: Option<String>,
    pub part_version: Option<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedChapter {
    pub id: String,
    pub title: String,
    pub level: u32,
    pub role: Option<String>,
    pub transition: Option<String>,
    pub paragraphs: Vec<String>,
    pub figures: Vec<PlannedFigure>,
    pub tables: Vec<PlannedTable>,
    pub callouts: Vec<CalloutSpec>,
    pub code_blocks: Vec<CodeBlockSpec>,
    pub notes: Vec<NoteSpec>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportPlan {
    pub contract: u16,
    pub kind: String,
    pub rough: bool,
    pub title: String,
    pub subtitle: Option<String>,
    pub summary: String,
    pub reference: Option<String>,
    pub author: Option<String>,
    pub date: Option<String>,
    pub contact: Option<String>,
    pub tags: Vec<String>,
    pub frontmatter: bool,
    pub include_toc: bool,
    pub include_appendix: bool,
    pub language: Option<String>,
    pub cover_figure: Option<PlannedFigure>,
    pub chapters: Vec<PlannedChapter>,
    pub appendix: Vec<String>,
    pub parts: Vec<AttachedPart>,
    pub inputs: Vec<PlanInput>,
    pub design: Value,
    pub words: Vec<String>,
    pub brand_header: Option<String>,
    pub brand_footer: Option<String>,
    pub total_words: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderOptions {
    pub polarity: String,
    pub notes_placement: String,
    pub header_rule: String,
    pub footer_rule: String,
    pub paragraph_gap_lines: f64,
    pub number_format: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heading_case: Option<HeadingCase>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolBuildPlan {
    pub contract: u16,
    pub report: ReportPlan,
    pub options: RenderOptions,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolBuildResult {
    pub document_path: String,
    pub marks: Vec<Mark>,
    pub body_words: u32,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub settings: Map<String, Value>,
}

pub struct CompiledReport {
    pub build_plan: ToolBuildPlan,
    pub brief_alt: Option<BTreeMap<String, String>>,
    pub people: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ParsedOutlinePart {
    #[serde(default)]
    id: String,
    #[serde(default)]
    about: String,
    #[serde(default)]
    role: Option<String>,
    #[serde(default)]
    level: Option<u32>,
    #[serde(default)]
    beats: Vec<String>,
    #[serde(default)]
    transition: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ParsedOutlineDoc {
    #[serde(default)]
    parts: Vec<ParsedOutlinePart>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ParsedSheetCell {
    row: u32,
    col: u32,
    #[serde(default)]
    display: String,
    #[serde(default)]
    value: Option<Value>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ParsedSheetDoc {
    #[serde(default)]
    name: String,
    #[serde(default)]
    cells: Vec<ParsedSheetCell>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ParsedTableJson {
    #[serde(default)]
    sheets: Vec<ParsedSheetDoc>,
    #[serde(default)]
    headers: Vec<String>,
    #[serde(default)]
    rows: Vec<Vec<String>>,
}

#[derive(Clone, Debug)]
struct ParsedCell {
    display: String,
    is_raw_number: bool,
}

pub fn compile(make: &Make<'_>, style: &ResolvedReportStyle) -> Result<CompiledReport> {
    let brief = ReportBrief::from_map(&make.order.brief, make.order.rough)?;
    let staged_inputs = collect_inputs(make.inputs);
    validate_inputs_and_budget(make, &brief, &staged_inputs)?;
    let mut words: Vec<String> = make.person_words.iter().map(|n| n.text.clone()).collect();
    words.extend(style.entry_words.iter().cloned());

    let mut attached_parts = Vec::new();
    let outline_parts = resolve_outline(make, &brief, &staged_inputs, &mut attached_parts)?;
    let (cover_figure, mut chapters) = resolve_chapters_and_parts(
        make,
        &brief,
        style,
        &staged_inputs,
        &outline_parts,
        &mut attached_parts,
    )?;

    if chapters.is_empty() {
        if make.order.rough {
            chapters.push(PlannedChapter {
                id: "rough-outline".to_owned(),
                title: format_doc_text(&brief.title, style),
                level: 2,
                role: None,
                transition: None,
                paragraphs: vec![apply_swaps(&brief.summary, style)],
                figures: Vec::new(),
                tables: Vec::new(),
                callouts: Vec::new(),
                code_blocks: Vec::new(),
                notes: Vec::new(),
            });
        } else {
            return Err(Refusal::invalid(
                "finished report.document has no chapters after outline resolution",
            ));
        }
    }

    let frontmatter = style.force_frontmatter.unwrap_or(brief.frontmatter);
    let page_has_front_matter = style.page.page_types.iter().any(|t| t == "front-matter");
    let include_toc = style
        .force_toc
        .or(brief.toc)
        .unwrap_or(page_has_front_matter);
    let page_has_appendix = style.page.page_types.iter().any(|t| t == "appendix");
    let include_appendix = page_has_appendix && !brief.appendix.is_empty();

    let language = make
        .order
        .language
        .clone()
        .or_else(|| style.tone_language_tag().map(str::to_owned));
    let brand_header = build_brand_header(&brief, &chapters, style);
    let brand_footer = build_brand_footer(&brief, &chapters, style);
    let appendix: Vec<String> = brief
        .appendix
        .iter()
        .map(|a| apply_swaps(a, style))
        .collect();

    let report_plan = ReportPlan {
        contract: cgs::CONTRACT,
        kind: make.order.kind.clone(),
        rough: make.order.rough,
        title: format_doc_text(&brief.title, style),
        subtitle: brief.subtitle.as_deref().map(|s| apply_swaps(s, style)),
        summary: apply_swaps(&brief.summary, style),
        reference: brief.reference.clone(),
        author: brief.author.clone(),
        date: brief.date.clone(),
        contact: brief.contact.clone(),
        tags: brief.tags.clone(),
        frontmatter,
        include_toc,
        include_appendix,
        language,
        cover_figure,
        chapters,
        appendix,
        parts: attached_parts,
        inputs: staged_inputs.into_values().collect(),
        design: style.design_json(),
        words,
        brand_header,
        brand_footer,
        total_words: 0,
    };

    let build_plan = ToolBuildPlan {
        contract: cgs::CONTRACT,
        report: report_plan,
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

    Ok(CompiledReport {
        build_plan,
        brief_alt: brief.alt.clone(),
        people: brief.people.clone(),
    })
}

fn apply_swaps(raw: &str, style: &ResolvedReportStyle) -> String {
    apply_prefer_words(raw, style.tone_prefer_words())
}

fn format_doc_text(raw: &str, style: &ResolvedReportStyle) -> String {
    let swapped = apply_swaps(raw, style);
    format_heading(&swapped, style.tone_heading_case())
}

fn matched_cdso_part<'a>(
    ch_id: &str,
    ch_role: Option<&str>,
    style: &'a ResolvedReportStyle,
) -> Option<&'a crate::style::OutlinePartGuidance> {
    style
        .outline
        .parts
        .iter()
        .find(|p| ch_role.is_some_and(|r| p.role.as_deref() == Some(r)) || p.id == ch_id)
}

fn resolve_chapter_title(
    idx: usize,
    raw_title: &str,
    transition: Option<&str>,
    style: &ResolvedReportStyle,
) -> String {
    let mut title = format_doc_text(raw_title, style);
    if idx > 0 && transition == Some("signpost") && !title.starts_with(&format!("{}.", idx + 1)) {
        title = format!("{}. {title}", idx + 1);
    }
    title
}

/// Validates all local `inputRole`/`outlineInput` references and part spending limits before any
/// contracted part runs (`make.parts.order`), so bad inputs or budget overruns cannot waste spend.
fn validate_inputs_and_budget(
    make: &Make<'_>,
    brief: &ReportBrief,
    staged_inputs: &BTreeMap<String, PlanInput>,
) -> Result<()> {
    if let Some(ir) = &brief.outline_input {
        let _ = staged_inputs
            .get(ir)
            .ok_or_else(|| Refusal::invalid(format!("unknown outlineInput role {ir:?}")))?;
        let blob = make
            .inputs
            .get(ir)
            .and_then(|v| v.first())
            .ok_or_else(|| Refusal::invalid(format!("unknown outlineInput role {ir:?}")))?;
        let _ = parse_outline_bytes(&blob.bytes, &blob.descriptor.media_type)?;
    }

    if let Some(cover) = &brief.cover_figure
        && let Some(ir) = &cover.input_role
        && !staged_inputs.contains_key(ir)
    {
        return Err(Refusal::invalid(format!(
            "figure {:?}: unknown inputRole {ir:?}",
            cover.id
        )));
    }

    for ch in &brief.chapters {
        if let Some(ir) = &ch.input_role {
            let blob = make.inputs.get(ir).and_then(|v| v.first()).ok_or_else(|| {
                Refusal::invalid(format!("chapter {:?}: unknown inputRole {ir:?}", ch.id))
            })?;
            std::str::from_utf8(&blob.bytes).map_err(|e| {
                Refusal::invalid(format!(
                    "chapter {:?} inputRole {ir:?} not UTF-8: {e}",
                    ch.id
                ))
            })?;
        }
        for fig in &ch.figures {
            if let Some(ir) = &fig.input_role
                && !staged_inputs.contains_key(ir)
            {
                return Err(Refusal::invalid(format!(
                    "figure {:?}: unknown inputRole {ir:?}",
                    fig.id
                )));
            }
        }
        for tbl in &ch.tables {
            if let Some(ir) = &tbl.input_role {
                let blob = make.inputs.get(ir).and_then(|v| v.first()).ok_or_else(|| {
                    Refusal::invalid(format!("table {:?}: unknown inputRole {ir:?}", tbl.id))
                })?;
                let _ = parse_table_bytes(
                    &blob.bytes,
                    &blob.descriptor.media_type,
                    make.order.rough,
                    &tbl.id,
                    tbl.sheet.as_deref(),
                    None,
                    None,
                )?;
            }
        }
    }

    let declared_shares: Vec<&cgs::noun::Money> = brief
        .outline_part
        .iter()
        .filter_map(|op| op.share.as_ref())
        .chain(
            brief
                .chapters
                .iter()
                .filter_map(|ch| ch.text_part.as_ref().and_then(|tp| tp.share.as_ref())),
        )
        .collect();
    if declared_shares.iter().any(|s| !s.amount.is_zero()) {
        if let Some(limit) = make.order.limits.cost_limit.as_ref() {
            let mut total = cgs::noun::Amount::parse("0")?;
            for share in declared_shares {
                if share.amount.is_zero() {
                    continue;
                }
                if share.currency != limit.currency {
                    return Err(Refusal::invalid(format!(
                        "part share currency {:?} does not match order costLimit currency {:?}",
                        share.currency, limit.currency
                    )));
                }
                total = total.checked_add(&share.amount).ok_or_else(|| {
                    Refusal::invalid("total declared part share overflows amount")
                })?;
            }
            if limit.amount.minus(&total).is_none() {
                return Err(Refusal::invalid(format!(
                    "total declared part share ({} {}) exceeds order.limits.costLimit ({} {})",
                    total.as_str(),
                    limit.currency,
                    limit.amount.as_str(),
                    limit.currency
                )));
            }
        } else if make.order.approval.is_none() {
            let aid = cgs::cal::convention::agent::ApprovalId::mint()?;
            return Err(Refusal::needs_approval(
                aid,
                "no yes at the top: a part below cannot cost anything",
            ));
        }
    }
    Ok(())
}

/// Applies `prefer-words` swaps case-insensitively on Unicode word boundaries while preserving
/// inline backtick code spans, fenced code blocks, Markdown link/image destinations `](...)`,
/// and tokens that already equal `prefer` verbatim (`cdst/form.toml`).
pub fn apply_prefer_words(text: &str, swaps: &[WordSwap]) -> String {
    if swaps.is_empty() || text.is_empty() {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len());
    let mut cursor = 0usize;
    let mut i = 0usize;
    let bytes = text.as_bytes();
    let mut in_fence: Option<(u8, usize)> = None;
    let mut at_line_start = true;

    while i < bytes.len() {
        if at_line_start {
            let line_rest = &text[i..];
            let trimmed = line_rest.trim_start_matches(' ');
            let indent = line_rest.len() - trimmed.len();
            let b = trimmed.as_bytes();
            let fence_char = b.first().copied().filter(|&c| c == b'`' || c == b'~');
            if let Some(fc) = fence_char {
                let run = trimmed.bytes().take_while(|&c| c == fc).count();
                if run >= 3 {
                    if let Some((open_c, open_run)) = in_fence {
                        if fc == open_c
                            && run >= open_run
                            && trimmed[run..]
                                .split('\n')
                                .next()
                                .unwrap_or("")
                                .trim()
                                .is_empty()
                        {
                            let end = text[i..].find('\n').map_or(text.len(), |n| i + n + 1);
                            out.push_str(&text[cursor..end]);
                            cursor = end;
                            i = end;
                            in_fence = None;
                            at_line_start = true;
                            continue;
                        }
                    } else {
                        let line_end = text[i..].find('\n').map_or(text.len(), |n| i + n + 1);
                        out.push_str(&apply_swaps_plain(&text[cursor..i], swaps));
                        out.push_str(&text[i..line_end]);
                        cursor = line_end;
                        i = line_end;
                        in_fence = Some((fc, run));
                        at_line_start = true;
                        continue;
                    }
                }
            }
            if in_fence.is_some() {
                let end = text[i..].find('\n').map_or(text.len(), |n| i + n + 1);
                i = end;
                at_line_start = true;
                continue;
            }
            let _ = indent;
        }

        if bytes[i] == b'\n' {
            i += 1;
            at_line_start = true;
            continue;
        }
        at_line_start = false;

        if bytes[i] == b'`' {
            let open_len = text[i..].bytes().take_while(|&b| b == b'`').count();
            let mut j = i + open_len;
            let mut close_end = None;
            while j < bytes.len() {
                if bytes[j] == b'\n' {
                    break;
                }
                if bytes[j] == b'`' {
                    let run = text[j..].bytes().take_while(|&b| b == b'`').count();
                    if run == open_len {
                        close_end = Some(j + run);
                        break;
                    }
                    j += run;
                } else {
                    j += text[j..].chars().next().map_or(1, char::len_utf8);
                }
            }
            if let Some(end) = close_end {
                out.push_str(&apply_swaps_plain(&text[cursor..i], swaps));
                out.push_str(&text[i..end]);
                cursor = end;
                i = end;
                continue;
            }
            i += open_len;
            continue;
        }

        if text[i..].starts_with("](") {
            let mut j = i + 2;
            let mut depth = 1usize;
            while j < bytes.len() && depth > 0 {
                match bytes[j] {
                    b'\n' => break,
                    b'(' => depth += 1,
                    b')' => depth -= 1,
                    _ => {}
                }
                j += text[j..].chars().next().map_or(1, char::len_utf8);
            }
            if depth == 0 {
                out.push_str(&apply_swaps_plain(&text[cursor..i + 2], swaps));
                out.push_str(&text[i + 2..j]);
                cursor = j;
                i = j;
                continue;
            }
        }

        i += text[i..].chars().next().map_or(1, char::len_utf8);
    }

    if in_fence.is_some() {
        out.push_str(&text[cursor..]);
    } else {
        out.push_str(&apply_swaps_plain(&text[cursor..], swaps));
    }
    out
}

fn apply_swaps_plain(text: &str, swaps: &[WordSwap]) -> String {
    let mut out = text.to_owned();
    for swap in swaps {
        if swap.avoid.is_empty() {
            continue;
        }
        let avoid_chars: Vec<char> = swap.avoid.chars().collect();
        let mut rebuilt = String::with_capacity(out.len());
        let mut idx = 0usize;
        while idx < out.len() {
            let slice = &out[idx..];
            let starts_on_boundary = out[..idx]
                .chars()
                .next_back()
                .is_none_or(|c| !c.is_alphanumeric() && c != '_');
            if starts_on_boundary && let Some(matched_len) = match_ci_chars(slice, &avoid_chars) {
                let end = idx + matched_len;
                let ends_on_boundary = out[end..]
                    .chars()
                    .next()
                    .is_none_or(|c| !c.is_alphanumeric() && c != '_');
                if ends_on_boundary {
                    let matched = &out[idx..end];
                    if matched == swap.prefer {
                        rebuilt.push_str(matched);
                    } else {
                        rebuilt.push_str(&swap.prefer);
                    }
                    idx = end;
                    continue;
                }
            }
            let ch = slice.chars().next().expect("non-empty slice");
            rebuilt.push(ch);
            idx += ch.len_utf8();
        }
        out = rebuilt;
    }
    out
}

fn match_ci_chars(haystack: &str, needle: &[char]) -> Option<usize> {
    let mut iter = haystack.char_indices();
    let mut end = 0usize;
    for &nc in needle {
        let (i, hc) = iter.next()?;
        if !hc.to_lowercase().eq(nc.to_lowercase()) {
            return None;
        }
        end = i + hc.len_utf8();
    }
    Some(end)
}

/// Formats a heading string according to `cdst.heading-case`, aligning with `cgs_tone::check`
/// (`AP`, `Chicago`, `sentence`, and `upper`).
pub fn format_heading(text: &str, heading_case: Option<&HeadingCase>) -> String {
    const AP_MINOR_WORDS: [&str; 20] = [
        "a", "an", "and", "as", "at", "but", "by", "for", "in", "nor", "of", "on", "or", "per",
        "so", "the", "to", "up", "via", "yet",
    ];
    const CHICAGO_MINOR_WORDS: [&str; 28] = [
        "a", "an", "and", "as", "at", "but", "by", "for", "from", "in", "into", "near", "nor",
        "of", "off", "on", "onto", "or", "over", "per", "so", "the", "through", "to", "under",
        "up", "upon", "with",
    ];
    let Some(case) = heading_case else {
        return text.to_owned();
    };
    match case {
        HeadingCase::Upper => text.to_uppercase(),
        HeadingCase::TitleAp | HeadingCase::TitleChicago => {
            let ap = matches!(case, HeadingCase::TitleAp);
            let minor: &[&str] = if ap {
                &AP_MINOR_WORDS
            } else {
                &CHICAGO_MINOR_WORDS
            };
            let words: Vec<&str> = text.split_whitespace().collect();
            let last = words.len().saturating_sub(1);
            let mut out = Vec::with_capacity(words.len());
            let mut after_sep = false;
            for (idx, w) in words.iter().enumerate() {
                let trimmed = w.trim_matches(|c: char| !c.is_alphanumeric());
                let ends_sep = w.trim_end().ends_with([':', '—', '–']);
                let is_edge = idx == 0 || idx == last || after_sep;
                if trimmed.chars().any(char::is_alphabetic) {
                    let low = trimmed.to_ascii_lowercase();
                    let is_minor =
                        !is_edge && minor.contains(&low.as_str()) && (!ap || trimmed.len() < 4);
                    if is_minor {
                        out.push(w.chars().flat_map(char::to_lowercase).collect());
                    } else {
                        out.push(capitalize_first_alpha(w));
                    }
                    after_sep = ends_sep;
                } else {
                    out.push((*w).to_owned());
                    if w.contains([':', '—', '–']) {
                        after_sep = true;
                    }
                }
            }
            out.join(" ")
        }
        HeadingCase::Sentence => {
            let words: Vec<&str> = text.split_whitespace().collect();
            words
                .iter()
                .enumerate()
                .map(|(idx, tok)| {
                    if idx == 0 {
                        return capitalize_first_alpha(tok);
                    }
                    let trimmed = tok.trim_matches(|c: char| !c.is_alphanumeric());
                    let low = trimmed.to_ascii_lowercase();
                    let is_all_caps = trimmed.chars().filter(|c| c.is_alphabetic()).count() >= 2
                        && !trimmed.chars().any(char::is_lowercase);
                    if !is_all_caps && CHICAGO_MINOR_WORDS.contains(&low.as_str()) {
                        tok.chars().flat_map(char::to_lowercase).collect()
                    } else {
                        (*tok).to_owned()
                    }
                })
                .collect::<Vec<_>>()
                .join(" ")
        }
        HeadingCase::Custom(_) => text.to_owned(),
    }
}

fn capitalize_first_alpha(word: &str) -> String {
    let mut out = String::with_capacity(word.len());
    let mut done = false;
    for ch in word.chars() {
        if !done && ch.is_alphabetic() {
            for up in ch.to_uppercase() {
                out.push(up);
            }
            done = true;
        } else {
            out.push(ch);
        }
    }
    out
}

fn collect_inputs(inputs: &BTreeMap<String, Vec<InputBlob>>) -> BTreeMap<String, PlanInput> {
    let mut out = BTreeMap::new();
    for (role, blobs) in inputs {
        if let Some(blob) = blobs.first() {
            out.insert(
                role.clone(),
                PlanInput {
                    role: role.clone(),
                    media_type: blob.descriptor.media_type.clone(),
                    digest: blob.descriptor.digest.to_string(),
                },
            );
        }
    }
    out
}

fn ensure_rights(brief_map: &mut Map<String, Value>, rights: &BriefRights) {
    if !brief_map.contains_key("rights") {
        brief_map.insert(
            "rights".to_owned(),
            json!({
                "holder": rights.holder,
                "license": rights.license,
                "territories": rights.territories,
                "audience": rights.audience,
            }),
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn build_part_order(
    make: &Make<'_>,
    role: &str,
    kind: &str,
    mut brief_map: Map<String, Value>,
    extra_entries: &BTreeMap<String, String>,
    words: Option<&String>,
    share: Option<&cgs::noun::Money>,
    model: Option<&str>,
    tier: Option<&str>,
    rough_override: Option<bool>,
    optional: bool,
    rights: &BriefRights,
) -> PartOrder {
    ensure_rights(&mut brief_map, rights);
    let mut po = PartOrder::new(role, kind).with_brief(brief_map);
    for cat in ["brand", "look", "page", "graphic", "outline", "tone"] {
        if let Some(expr) = make.order.entries.get(cat) {
            po = po.with_entry(cat, expr);
        } else if let Some(ev) = make.entries.get(cat) {
            po = po.with_entry(cat, &ev.asked);
        }
    }
    for (cat, expr) in extra_entries {
        po = po.with_entry(cat, expr);
    }
    if let Some(w) = words {
        po = po.with_words(w);
    } else if let Some(w) = &make.order.words {
        po = po.with_words(w);
    }
    if let Some(s) = share {
        po = po.with_share(s.clone());
    }
    if let Some(m) = model {
        po = po.with_model(m);
    }
    if let Some(t) = tier {
        po = po.with_tier(t);
    }
    if rough_override.unwrap_or(make.order.rough) {
        po = po.rough();
    }
    if optional {
        po = po.optional();
    }
    po
}

fn resolve_outline(
    make: &Make<'_>,
    brief: &ReportBrief,
    staged_inputs: &BTreeMap<String, PlanInput>,
    attached_parts: &mut Vec<AttachedPart>,
) -> Result<Vec<ParsedOutlinePart>> {
    if let Some(op) = &brief.outline_part {
        let mut bm = op.brief.clone();
        if !bm.contains_key("topic") {
            bm.insert("topic".to_owned(), json!(brief.summary));
        }
        if !bm.contains_key("title") {
            bm.insert("title".to_owned(), json!(brief.title));
        }
        let mut po = build_part_order(
            make,
            &op.role,
            "outline.plan",
            bm,
            &op.entries,
            op.words.as_ref(),
            op.share.as_ref(),
            op.model.as_deref(),
            op.tier.as_deref(),
            op.rough,
            op.optional,
            &brief.rights,
        );
        po = po.with_need_mark("part", Some(MarkKind::Place));
        let call: &PartsCall<'_> = make.parts.ok_or_else(|| {
            Refusal::unavailable(
                "brief contracts outlinePart via make.parts, but host gave no route list (--routes)",
            )
        })?;
        let results = call.order(&[po])?;
        if let Some(pw) = results.works.get(&op.role) {
            if !make.order.rough && pw.info.rough {
                return Err(Refusal::invalid(format!(
                    "finished report.document cannot embed rough outline.plan part {:?}",
                    op.role
                )));
            }
            let out = pw
                .info
                .outputs
                .iter()
                .find(|o| o.role == "outline")
                .or_else(|| pw.info.outputs.first())
                .ok_or_else(|| {
                    Refusal::unavailable(format!("outline part {:?} produced no output", op.role))
                })?;
            let bytes = pw.read_output(&out.role)?;
            attached_parts.push(AttachedPart {
                role: op.role.clone(),
                kind: "outline.plan".to_owned(),
                work: pw.work.clone(),
                version: pw.version,
                rough: pw.info.rough,
                media_type: out.descriptor.media_type.clone(),
                target_uri: Some(format!("cgs://{}/v{}/{}", pw.work, pw.version, out.role)),
                marks: pw.marks.clone(),
            });
            let mut parts = parse_outline_bytes(&bytes, &out.descriptor.media_type)?;
            enrich_outline_from_marks(&mut parts, &pw.marks);
            return Ok(parts);
        } else if !op.optional {
            return Err(Refusal::unavailable(format!(
                "outline part {:?} returned no work",
                op.role
            )));
        }
    } else if let Some(role) = &brief.outline_input {
        let _staged = staged_inputs
            .get(role)
            .ok_or_else(|| Refusal::invalid(format!("unknown outlineInput role {role:?}")))?;
        let blob = make
            .inputs
            .get(role)
            .and_then(|v| v.first())
            .ok_or_else(|| Refusal::invalid(format!("unknown outlineInput role {role:?}")))?;
        return parse_outline_bytes(&blob.bytes, &blob.descriptor.media_type);
    }
    Ok(Vec::new())
}

/// Applies `part:<id>` marks emitted by `outline.plan` so part titles/ids come from the
/// contracted part's marks.
fn enrich_outline_from_marks(parts: &mut Vec<ParsedOutlinePart>, marks: &[Mark]) {
    let mut seen_ids: BTreeSet<String> = parts.iter().map(|p| p.id.clone()).collect();
    for m in marks {
        let Some(mark_id) = m.id.strip_prefix("part:") else {
            continue;
        };
        if mark_id.is_empty() {
            continue;
        }
        if let Some(existing) = parts.iter_mut().find(|p| p.id == mark_id) {
            if existing.about.trim().is_empty()
                && let Some(w) = &m.words
                && !w.trim().is_empty()
            {
                existing.about = w.clone();
            }
        } else if seen_ids.insert(mark_id.to_owned()) {
            parts.push(ParsedOutlinePart {
                id: mark_id.to_owned(),
                about: m.words.clone().unwrap_or_else(|| mark_id.to_owned()),
                level: Some(1),
                ..ParsedOutlinePart::default()
            });
        }
    }
}

fn dedup_id(base: &str, seen: &mut BTreeSet<String>) -> String {
    if seen.insert(base.to_owned()) {
        return base.to_owned();
    }
    let mut n = 2usize;
    loop {
        let candidate = format!("{base}-{n}");
        if seen.insert(candidate.clone()) {
            return candidate;
        }
        n += 1;
    }
}

fn parse_outline_bytes(bytes: &[u8], media_type: &str) -> Result<Vec<ParsedOutlinePart>> {
    let text = std::str::from_utf8(bytes)
        .map_err(|e| Refusal::invalid(format!("outline input is not UTF-8: {e}")))?;
    if media_type == "application/json" || text.trim_start().starts_with('{') {
        let mut doc: ParsedOutlineDoc = serde_json::from_str(text)
            .map_err(|e| Refusal::invalid(format!("outline JSON invalid: {e}")))?;
        let mut seen = BTreeSet::new();
        for (idx, p) in doc.parts.iter_mut().enumerate() {
            let base = if p.id.trim().is_empty() {
                format!("chapter-{}", idx + 1)
            } else {
                p.id.trim().to_owned()
            };
            p.id = dedup_id(&base, &mut seen);
        }
        return Ok(doc.parts);
    }
    let mut parts = Vec::new();
    let mut seen = BTreeSet::new();
    for (idx, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix('#') {
            let hashes = 1 + rest.chars().take_while(|c| *c == '#').count();
            let title = rest.trim_start_matches('#').trim();
            if !title.is_empty() {
                let raw_id: String = title
                    .to_ascii_lowercase()
                    .chars()
                    .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                    .collect::<String>()
                    .split('-')
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join("-");
                let base = if raw_id.is_empty() {
                    format!("chapter-{}", idx + 1)
                } else {
                    raw_id
                };
                let id = dedup_id(&base, &mut seen);
                parts.push(ParsedOutlinePart {
                    id,
                    about: title.to_owned(),
                    level: Some(u32::try_from(hashes.clamp(1, 5)).unwrap_or(1)),
                    ..ParsedOutlinePart::default()
                });
            }
        }
    }
    Ok(parts)
}

fn resolve_chapters_and_parts(
    make: &Make<'_>,
    brief: &ReportBrief,
    style: &ResolvedReportStyle,
    staged_inputs: &BTreeMap<String, PlanInput>,
    outline_parts: &[ParsedOutlinePart],
    attached_parts: &mut Vec<AttachedPart>,
) -> Result<(Option<PlannedFigure>, Vec<PlannedChapter>)> {
    let mut part_orders: Vec<PartOrder> = Vec::new();
    let mut dependent_markups: Vec<(PartOrder, String)> = Vec::new();
    let mut part_kinds: BTreeMap<String, String> = BTreeMap::new();
    let outline_role = brief.outline_part.as_ref().map(|op| op.role.as_str());

    let push_figure_part = |fig: &FigureSpec,
                            part_orders: &mut Vec<PartOrder>,
                            dependent_markups: &mut Vec<(PartOrder, String)>,
                            part_kinds: &mut BTreeMap<String, String>| {
        if let Some(gp) = &fig.graphic_part {
            let mut bm = gp.brief.clone();
            if gp.kind == "graphic.icon" {
                if !bm.contains_key("name") {
                    bm.insert("name".to_owned(), json!(fig.caption));
                }
            } else if gp.kind != "graphic.markup" && !bm.contains_key("title") {
                bm.insert("title".to_owned(), json!(fig.caption));
            }
            if gp.input_part.is_some() && !bm.contains_key("picture") {
                bm.insert("picture".to_owned(), json!("picture"));
            }
            let mut po = build_part_order(
                make,
                &gp.role,
                &gp.kind,
                bm,
                &gp.entries,
                gp.words.as_ref(),
                None,
                None,
                None,
                gp.rough,
                gp.optional,
                &brief.rights,
            );
            po = po.with_need_mark("canvas", Some(MarkKind::Place));
            part_kinds.insert(gp.role.clone(), gp.kind.clone());
            if let Some(dep_role) = &gp.input_part {
                dependent_markups.push((po, dep_role.clone()));
            } else {
                part_orders.push(po);
            }
        }
    };

    if let Some(cover) = &brief.cover_figure {
        push_figure_part(
            cover,
            &mut part_orders,
            &mut dependent_markups,
            &mut part_kinds,
        );
    }

    for ch in &brief.chapters {
        if let Some(tp) = &ch.text_part {
            let mut bm = tp.brief.clone();
            if !bm.contains_key("topic") {
                bm.insert("topic".to_owned(), json!(ch.title));
            }
            if !bm.contains_key("format") {
                bm.insert("format".to_owned(), json!("prose"));
            }
            let mut po = build_part_order(
                make,
                &tp.role,
                "text.passage",
                bm,
                &tp.entries,
                tp.words.as_ref(),
                tp.share.as_ref(),
                tp.model.as_deref(),
                tp.tier.as_deref(),
                tp.rough,
                tp.optional,
                &brief.rights,
            );
            po = po.with_need_mark("paragraph", Some(MarkKind::Place));
            if let Some(orole) = outline_role {
                po = po.with_mark_dep(Some(orole), "part");
            }
            part_kinds.insert(tp.role.clone(), "text.passage".to_owned());
            part_orders.push(po);
        }
        for fig in &ch.figures {
            push_figure_part(
                fig,
                &mut part_orders,
                &mut dependent_markups,
                &mut part_kinds,
            );
        }
        for tbl in &ch.tables {
            if let Some(tp) = &tbl.table_part {
                let mut bm = tp.brief.clone();
                if !bm.contains_key("title") {
                    bm.insert(
                        "title".to_owned(),
                        json!(tbl.caption.as_deref().unwrap_or(&tbl.id)),
                    );
                }
                if !bm.contains_key("summary") {
                    bm.insert(
                        "summary".to_owned(),
                        json!(tbl.caption.as_deref().unwrap_or(&tbl.id)),
                    );
                }
                let mut po = build_part_order(
                    make,
                    &tp.role,
                    "table.sheet",
                    bm,
                    &tp.entries,
                    tp.words.as_ref(),
                    None,
                    None,
                    None,
                    tp.rough,
                    tp.optional,
                    &brief.rights,
                );
                po = po
                    .with_need_mark("sheet", Some(MarkKind::Place))
                    .with_need_mark("cell-range", Some(MarkKind::Place));
                part_kinds.insert(tp.role.clone(), "table.sheet".to_owned());
                part_orders.push(po);
            }
        }
    }

    let mut part_works_by_role: BTreeMap<String, PartWork> = BTreeMap::new();
    if !part_orders.is_empty() || !dependent_markups.is_empty() {
        let call: &PartsCall<'_> = make.parts.ok_or_else(|| {
            Refusal::unavailable(
                "brief contracts parts via make.parts, but host gave no route list (--routes)",
            )
        })?;
        if !part_orders.is_empty() {
            let results = call.order(&part_orders)?;
            for (role, pw) in results.works {
                part_works_by_role.insert(role, pw);
            }
        }
        if !dependent_markups.is_empty() {
            let mut batch2 = Vec::new();
            for (mut po, dep_role) in dependent_markups {
                if let Some(src_pw) = part_works_by_role.get(&dep_role) {
                    po = po.with_input(cgs::noun::Input::Creation {
                        role: "picture".to_owned(),
                        creation: src_pw.info.creation,
                        version: src_pw.info.version,
                    });
                    batch2.push(po);
                } else if !po.optional {
                    return Err(Refusal::not_found(format!(
                        "figure {:?}: inputPart {dep_role:?} was not built before graphic.markup",
                        po.role
                    )));
                }
            }
            if !batch2.is_empty() {
                let res2 = call.order(&batch2)?;
                for (role, pw) in res2.works {
                    part_works_by_role.insert(role, pw);
                }
            }
        }
    }

    let cover = if let Some(fig) = &brief.cover_figure {
        resolve_figure(
            fig,
            style,
            staged_inputs,
            &part_works_by_role,
            &part_kinds,
            make.order.rough,
            attached_parts,
        )?
    } else {
        None
    };

    let mut resolved_chapters = Vec::new();
    if brief.chapters.is_empty() && !outline_parts.is_empty() {
        for (idx, op) in outline_parts.iter().enumerate() {
            let level = op.level.map(|l| (l + 1).clamp(2, 6)).unwrap_or(2);
            let mut title = format_doc_text(&op.about, style);
            if idx > 0
                && op.transition.as_deref() == Some("signpost")
                && !title.starts_with(&format!("{}.", idx + 1))
            {
                title = format!("{}. {title}", idx + 1);
            }
            let para = if op.beats.is_empty() {
                apply_swaps(&op.about, style)
            } else {
                apply_swaps(&op.beats.join(" "), style)
            };
            resolved_chapters.push(PlannedChapter {
                id: op.id.clone(),
                title,
                level,
                role: op.role.clone(),
                transition: op.transition.clone(),
                paragraphs: vec![para],
                figures: Vec::new(),
                tables: Vec::new(),
                callouts: Vec::new(),
                code_blocks: Vec::new(),
                notes: Vec::new(),
            });
        }
        return Ok((cover, resolved_chapters));
    }

    for (idx, ch) in brief.chapters.iter().enumerate() {
        resolved_chapters.push(resolve_chapter(
            idx,
            ch,
            make,
            style,
            staged_inputs,
            outline_parts,
            &part_works_by_role,
            &part_kinds,
            attached_parts,
        )?);
    }

    Ok((cover, resolved_chapters))
}

#[allow(clippy::too_many_arguments)]
fn resolve_chapter(
    idx: usize,
    ch: &ChapterSpec,
    make: &Make<'_>,
    style: &ResolvedReportStyle,
    staged_inputs: &BTreeMap<String, PlanInput>,
    outline_parts: &[ParsedOutlinePart],
    part_works_by_role: &BTreeMap<String, PartWork>,
    part_kinds: &BTreeMap<String, String>,
    attached_parts: &mut Vec<AttachedPart>,
) -> Result<PlannedChapter> {
    let cdso_part = matched_cdso_part(&ch.id, ch.role.as_deref(), style);
    let part_outline = outline_parts.iter().find(|p| {
        ch.role
            .as_deref()
            .is_some_and(|r| p.role.as_deref() == Some(r))
            || p.id == ch.id
    });

    let level = ch
        .level
        .map(|l| l.clamp(2, 6))
        .or_else(|| part_outline.and_then(|p| p.level.map(|l| (l + 1).clamp(2, 6))))
        .or_else(|| cdso_part.and_then(|p| p.level.map(|l| (l + 1).clamp(2, 6))))
        .unwrap_or(2);

    let mut paragraphs: Vec<String> = ch
        .paragraphs
        .iter()
        .map(|p| apply_swaps(p, style))
        .collect();

    if let Some(ir) = &ch.input_role {
        let blob = make.inputs.get(ir).and_then(|v| v.first()).ok_or_else(|| {
            Refusal::invalid(format!("chapter {:?}: unknown inputRole {ir:?}", ch.id))
        })?;
        let txt = std::str::from_utf8(&blob.bytes).map_err(|e| {
            Refusal::invalid(format!(
                "chapter {:?} inputRole {ir:?} not UTF-8: {e}",
                ch.id
            ))
        })?;
        paragraphs.extend(ingest_prose_markdown(txt, &ch.title, level, style));
    }

    if let Some(tp) = &ch.text_part {
        if let Some(pw) = part_works_by_role.get(&tp.role) {
            if !make.order.rough && pw.info.rough {
                return Err(Refusal::invalid(format!(
                    "finished report.document cannot embed rough text.passage part {:?}",
                    tp.role
                )));
            }
            let txt_out = pw
                .info
                .outputs
                .iter()
                .find(|o| o.role == "text")
                .or_else(|| pw.info.outputs.first())
                .ok_or_else(|| {
                    Refusal::unavailable(format!("text part {:?} has no text output", tp.role))
                })?;
            let bytes = pw.read_output(&txt_out.role)?;
            let txt = String::from_utf8(bytes).map_err(|e| {
                Refusal::unavailable(format!("text part {:?} output is not UTF-8: {e}", tp.role))
            })?;
            attached_parts.push(AttachedPart {
                role: tp.role.clone(),
                kind: "text.passage".to_owned(),
                work: pw.work.clone(),
                version: pw.version,
                rough: pw.info.rough,
                media_type: txt_out.descriptor.media_type.clone(),
                target_uri: Some(format!(
                    "cgs://{}/v{}/{}",
                    pw.work, pw.version, txt_out.role
                )),
                marks: pw.marks.clone(),
            });
            let mut text_paras = ingest_prose_markdown(&txt, &ch.title, level, style);
            if text_paras.is_empty() && !pw.marks.is_empty() {
                for m in &pw.marks {
                    if let Some(w) = &m.words
                        && !w.trim().is_empty()
                    {
                        text_paras.push(apply_swaps(w, style));
                    }
                }
            }
            paragraphs.extend(text_paras);
        } else if !tp.optional {
            return Err(Refusal::unavailable(format!(
                "text part {:?} returned no work",
                tp.role
            )));
        }
    }

    let mut figures = Vec::new();
    for fig in &ch.figures {
        if let Some(resolved_fig) = resolve_figure(
            fig,
            style,
            staged_inputs,
            part_works_by_role,
            part_kinds,
            make.order.rough,
            attached_parts,
        )? {
            figures.push(resolved_fig);
        }
    }

    let mut tables = Vec::new();
    for tbl in &ch.tables {
        if let Some(resolved_tbl) =
            resolve_table(tbl, make, style, part_works_by_role, attached_parts)?
        {
            tables.push(resolved_tbl);
        }
    }

    if paragraphs.is_empty()
        && figures.is_empty()
        && tables.is_empty()
        && ch.callouts.is_empty()
        && ch.code_blocks.is_empty()
    {
        if make.order.rough {
            paragraphs.push(format!("[rough chapter: {}]", ch.title));
        } else {
            return Err(Refusal::invalid(format!(
                "chapter {:?} has no remaining content after optional parts",
                ch.id
            )));
        }
    }

    let transition = part_outline
        .and_then(|p| p.transition.clone())
        .or_else(|| cdso_part.and_then(|p| p.transition.clone()));

    let title = resolve_chapter_title(idx, &ch.title, transition.as_deref(), style);

    let callouts = ch
        .callouts
        .iter()
        .map(|co| CalloutSpec {
            title: co.title.as_deref().map(|t| apply_swaps(t, style)),
            body: apply_swaps(&co.body, style),
            tone: co.tone,
        })
        .collect();

    let code_blocks = ch
        .code_blocks
        .iter()
        .map(|cb| CodeBlockSpec {
            language: cb.language.clone(),
            caption: cb.caption.as_deref().map(|c| apply_swaps(c, style)),
            code: cb.code.clone(),
        })
        .collect();

    let notes = ch
        .notes
        .iter()
        .map(|n| NoteSpec {
            id: n.id.clone(),
            text: apply_swaps(&n.text, style),
        })
        .collect();

    Ok(PlannedChapter {
        id: ch.id.clone(),
        title,
        level,
        role: ch.role.clone(),
        transition,
        paragraphs,
        figures,
        tables,
        callouts,
        code_blocks,
        notes,
    })
}

fn resolve_figure(
    fig: &FigureSpec,
    style: &ResolvedReportStyle,
    staged_inputs: &BTreeMap<String, PlanInput>,
    part_works_by_role: &BTreeMap<String, PartWork>,
    part_kinds: &BTreeMap<String, String>,
    order_rough: bool,
    attached_parts: &mut Vec<AttachedPart>,
) -> Result<Option<PlannedFigure>> {
    let caption = apply_swaps(&fig.caption, style);

    if let Some(ir) = &fig.input_role {
        let staged = staged_inputs.get(ir).ok_or_else(|| {
            Refusal::invalid(format!("figure {:?}: unknown inputRole {ir:?}", fig.id))
        })?;
        let alt = fig
            .alt
            .as_deref()
            .map(|a| apply_swaps(a, style))
            .unwrap_or_else(|| caption.clone());
        return Ok(Some(PlannedFigure {
            id: fig.id.clone(),
            caption,
            alt: Some(alt),
            asset_path: Some(format!("cgs://blob/{}", staged.digest)),
            part_work: None,
            part_version: None,
        }));
    }

    if let Some(gp) = &fig.graphic_part {
        if let Some(pw) = part_works_by_role.get(&gp.role) {
            if !order_rough && pw.info.rough {
                return Err(Refusal::invalid(format!(
                    "finished report.document cannot embed rough graphic part {:?}",
                    gp.role
                )));
            }
            let out_meta = pw
                .info
                .outputs
                .iter()
                .find(|o| matches!(o.role.as_str(), "svg" | "png"))
                .or_else(|| pw.info.outputs.first())
                .ok_or_else(|| {
                    Refusal::unavailable(format!(
                        "graphic part {:?} produced no visual output",
                        gp.role
                    ))
                })?;
            // Verify graphic output bytes exist and pass digest check in part store.
            let bytes = pw.read_output(&out_meta.role)?;
            if bytes.is_empty() {
                return Err(Refusal::unavailable(format!(
                    "graphic part {:?} ({}) returned empty bytes",
                    gp.role, out_meta.role
                )));
            }
            let target = format!("cgs://{}/v{}/{}", pw.work, pw.version, out_meta.role);
            let mark_words = pw
                .mark("canvas")
                .and_then(|m| m.words.as_ref())
                .filter(|w| !w.trim().is_empty())
                .cloned();
            let part_alt = fig
                .alt
                .clone()
                .or_else(|| pw.info.alt.values().next().cloned())
                .or(mark_words)
                .map(|a| apply_swaps(&a, style));
            attached_parts.push(AttachedPart {
                role: gp.role.clone(),
                kind: part_kinds.get(&gp.role).cloned().unwrap_or_default(),
                work: pw.work.clone(),
                version: pw.version,
                rough: pw.info.rough,
                media_type: out_meta.descriptor.media_type.clone(),
                target_uri: Some(target.clone()),
                marks: pw.marks.clone(),
            });
            return Ok(Some(PlannedFigure {
                id: fig.id.clone(),
                caption,
                alt: part_alt,
                asset_path: Some(target),
                part_work: Some(pw.work.clone()),
                part_version: Some(pw.version),
            }));
        } else if !gp.optional {
            return Err(Refusal::unavailable(format!(
                "graphic part {:?} returned no work",
                gp.role
            )));
        } else if !order_rough {
            // Optional graphic part failed on a finished order: omit rather than emitting rough://.
            return Ok(None);
        }
    }

    if !order_rough {
        return Err(Refusal::invalid(format!(
            "finished figure {:?} has no inputRole or graphicPart",
            fig.id
        )));
    }
    let alt = fig
        .alt
        .as_deref()
        .map(|a| apply_swaps(a, style))
        .unwrap_or_else(|| caption.clone());
    Ok(Some(PlannedFigure {
        id: fig.id.clone(),
        caption,
        alt: Some(alt),
        asset_path: None,
        part_work: None,
        part_version: None,
    }))
}

fn resolve_table(
    tbl: &TableSpec,
    make: &Make<'_>,
    style: &ResolvedReportStyle,
    part_works_by_role: &BTreeMap<String, PartWork>,
    attached_parts: &mut Vec<AttachedPart>,
) -> Result<Option<PlannedTable>> {
    let caption = tbl.caption.as_deref().map(|c| apply_swaps(c, style));

    let (raw_headers, raw_rows, part_work, part_version) = if let Some(tp) = &tbl.table_part {
        if let Some(pw) = part_works_by_role.get(&tp.role) {
            if !make.order.rough && pw.info.rough {
                return Err(Refusal::invalid(format!(
                    "finished report.document cannot embed rough table.sheet part {:?}",
                    tp.role
                )));
            }
            let tbl_out = pw
                .info
                .outputs
                .iter()
                .find(|o| o.role == "table")
                .or_else(|| pw.info.outputs.first())
                .ok_or_else(|| {
                    Refusal::unavailable(format!("table part {:?} has no table output", tp.role))
                })?;
            let bytes = pw.read_output(&tbl_out.role)?;
            let mark_sheet = pw.marks.iter().find_map(|m| {
                if (m.id == "sheet" || m.id.starts_with("sheet:"))
                    && let MarkPosition::Text(name) = &m.position
                {
                    Some(name.as_str())
                } else {
                    None
                }
            });
            let mark_range = pw.marks.iter().find_map(|m| {
                if (m.id == "cell-range" || m.id.starts_with("cell-range:"))
                    && let MarkPosition::Text(r) = &m.position
                {
                    Some(r.as_str())
                } else {
                    None
                }
            });
            attached_parts.push(AttachedPart {
                role: tp.role.clone(),
                kind: "table.sheet".to_owned(),
                work: pw.work.clone(),
                version: pw.version,
                rough: pw.info.rough,
                media_type: tbl_out.descriptor.media_type.clone(),
                target_uri: Some(format!(
                    "cgs://{}/v{}/{}",
                    pw.work, pw.version, tbl_out.role
                )),
                marks: pw.marks.clone(),
            });
            let (h, r) = parse_table_bytes(
                &bytes,
                &tbl_out.descriptor.media_type,
                make.order.rough,
                &tbl.id,
                tbl.sheet.as_deref(),
                mark_sheet,
                mark_range,
            )?;
            (h, r, Some(pw.work.clone()), Some(pw.version))
        } else if !tp.optional {
            return Err(Refusal::unavailable(format!(
                "table part {:?} returned no work",
                tp.role
            )));
        } else if !make.order.rough {
            return Ok(None);
        } else {
            (
                vec!["Item".to_owned()],
                vec![vec![ParsedCell {
                    display: format!("[rough table: {}]", tbl.id),
                    is_raw_number: false,
                }]],
                None,
                None,
            )
        }
    } else if let Some(ir) = &tbl.input_role {
        let blob = make.inputs.get(ir).and_then(|v| v.first()).ok_or_else(|| {
            Refusal::invalid(format!("table {:?}: unknown inputRole {ir:?}", tbl.id))
        })?;
        let (h, r) = parse_table_bytes(
            &blob.bytes,
            &blob.descriptor.media_type,
            make.order.rough,
            &tbl.id,
            tbl.sheet.as_deref(),
            None,
            None,
        )?;
        (h, r, None, None)
    } else if !tbl.headers.is_empty() {
        let parsed_rows = tbl
            .rows
            .iter()
            .map(|r| {
                r.iter()
                    .map(|c| ParsedCell {
                        display: c.clone(),
                        is_raw_number: is_plain_numeric(c),
                    })
                    .collect()
            })
            .collect();
        (tbl.headers.clone(), parsed_rows, None, None)
    } else if make.order.rough {
        (
            vec!["Item".to_owned()],
            vec![vec![ParsedCell {
                display: format!("[rough table: {}]", tbl.id),
                is_raw_number: false,
            }]],
            None,
            None,
        )
    } else {
        return Err(Refusal::invalid(format!(
            "finished table {:?} has no headers, inputRole, or tablePart",
            tbl.id
        )));
    };

    // Keep plain numeric strings in the plan JSON so external tools receive unformatted
    // values; display formatting (`graphic.number-format`) happens only during rendering.
    let headers: Vec<String> = raw_headers.iter().map(|h| apply_swaps(h, style)).collect();
    let mut rows = Vec::with_capacity(raw_rows.len());
    let mut format_cells = Vec::with_capacity(raw_rows.len());
    for row in raw_rows {
        let mut out_row = Vec::with_capacity(row.len());
        let mut mask_row = Vec::with_capacity(row.len());
        for (ci, cell) in row.into_iter().enumerate() {
            let text_col = is_text_column(ci, &raw_headers, &tbl.column_types);
            mask_row.push(cell.is_raw_number && !text_col);
            out_row.push(apply_swaps(&cell.display, style));
        }
        rows.push(out_row);
        format_cells.push(mask_row);
    }

    Ok(Some(PlannedTable {
        id: tbl.id.clone(),
        caption,
        headers,
        rows,
        format_cells,
        part_work,
        part_version,
    }))
}

fn is_plain_numeric(raw: &str) -> bool {
    let t = raw.trim();
    !t.is_empty() && !t.contains(' ') && t.parse::<f64>().is_ok_and(f64::is_finite)
}

fn is_text_column(col_idx: usize, headers: &[String], col_types: &[TableColumnKind]) -> bool {
    if let Some(kind) = col_types.get(col_idx) {
        return *kind == TableColumnKind::Text;
    }
    headers.get(col_idx).is_some_and(|h| {
        let lower = h.trim().to_ascii_lowercase();
        matches!(
            lower.as_str(),
            "year" | "id" | "code" | "date" | "time" | "week"
        ) || lower.ends_with(" id")
            || lower.ends_with(" year")
    })
}

fn parse_a1_coords(s: &str) -> Option<(u32, u32)> {
    let s = s.trim();
    let split = s.find(|c: char| c.is_ascii_digit())?;
    let (col_str, row_str) = s.split_at(split);
    if col_str.is_empty() || row_str.is_empty() || !col_str.bytes().all(|b| b.is_ascii_alphabetic())
    {
        return None;
    }
    let mut col = 0u32;
    for b in col_str.bytes() {
        col = col
            .checked_mul(26)?
            .checked_add(u32::from(b.to_ascii_uppercase() - b'A') + 1)?;
    }
    let row = row_str.parse::<u32>().ok().filter(|&r| r >= 1)?;
    Some((col, row))
}

fn parse_range_bounds(
    range_str: Option<&str>,
    selected_sheet: Option<&str>,
) -> Option<(u32, u32, u32, u32)> {
    let raw = range_str?.trim();
    let (sheet_part, coords_part) = match raw.split_once('!') {
        Some((sh, rest)) => (Some(sh.trim()), rest.trim()),
        None => (None, raw),
    };
    if let (Some(want), Some(have)) = (selected_sheet, sheet_part)
        && !want.eq_ignore_ascii_case(have)
    {
        return None;
    }
    let (start_s, end_s) = coords_part.split_once(':')?;
    let (c1, r1) = parse_a1_coords(start_s)?;
    let (c2, r2) = parse_a1_coords(end_s)?;
    Some((c1.min(c2), r1.min(r2), c1.max(c2), r1.max(r2)))
}

fn parse_table_bytes(
    bytes: &[u8],
    media_type: &str,
    rough: bool,
    table_id: &str,
    explicit_sheet: Option<&str>,
    mark_sheet: Option<&str>,
    cell_range: Option<&str>,
) -> Result<(Vec<String>, Vec<Vec<ParsedCell>>)> {
    let text = std::str::from_utf8(bytes)
        .map_err(|e| Refusal::invalid(format!("table {table_id:?} is not UTF-8: {e}")))?;
    let selected_sheet = explicit_sheet.or(mark_sheet);
    let bounds = parse_range_bounds(cell_range, selected_sheet);

    if media_type == "application/json" || text.trim_start().starts_with('{') {
        let doc: ParsedTableJson = serde_json::from_str(text)
            .map_err(|e| Refusal::invalid(format!("table {table_id:?} JSON invalid: {e}")))?;
        if !doc.headers.is_empty() {
            if let Some(want) = explicit_sheet {
                return Err(Refusal::invalid(format!(
                    "table {table_id:?}: requested sheet {want:?}, but JSON input has flat headers/rows with no named sheets"
                )));
            }
            let rows = doc
                .rows
                .into_iter()
                .map(|r| {
                    r.into_iter()
                        .map(|c| ParsedCell {
                            is_raw_number: is_plain_numeric(&c),
                            display: c,
                        })
                        .collect()
                })
                .collect();
            return Ok((doc.headers, rows));
        }
        let sheet = if let Some(want) = explicit_sheet {
            let found = doc
                .sheets
                .iter()
                .find(|s| s.name.eq_ignore_ascii_case(want));
            if found.is_none() {
                let avail: Vec<&str> = doc.sheets.iter().map(|s| s.name.as_str()).collect();
                return Err(Refusal::invalid(format!(
                    "table {table_id:?}: sheet {want:?} not found (available: {avail:?})"
                )));
            }
            found
        } else if let Some(name) = mark_sheet {
            doc.sheets
                .iter()
                .find(|s| s.name.eq_ignore_ascii_case(name))
                .or_else(|| doc.sheets.first())
        } else {
            doc.sheets.first()
        };
        if let Some(sheet) = sheet {
            let min_c = bounds.map(|b| b.0).unwrap_or(1);
            let min_r = bounds.map(|b| b.1).unwrap_or(1);
            let max_col = bounds
                .map(|b| b.2)
                .unwrap_or_else(|| sheet.cells.iter().map(|c| c.col).max().unwrap_or(0));
            let max_row = bounds
                .map(|b| b.3)
                .unwrap_or_else(|| sheet.cells.iter().map(|c| c.row).max().unwrap_or(0));
            if max_row >= min_r && max_col >= min_c {
                let mut headers = Vec::with_capacity((max_col - min_c + 1) as usize);
                for c in min_c..=max_col {
                    let h = sheet
                        .cells
                        .iter()
                        .find(|cell| cell.row == min_r && cell.col == c)
                        .map(|cell| cell.display.clone())
                        .unwrap_or_else(|| format!("col-{c}"));
                    headers.push(h);
                }
                let mut rows = Vec::new();
                for r in (min_r + 1)..=max_row {
                    let mut row = Vec::with_capacity((max_col - min_c + 1) as usize);
                    for c in min_c..=max_col {
                        let cell_opt = sheet
                            .cells
                            .iter()
                            .find(|cell| cell.row == r && cell.col == c);
                        let parsed = match cell_opt {
                            Some(cell) => {
                                let is_num_val = cell
                                    .value
                                    .as_ref()
                                    .and_then(|v| v.get("type"))
                                    .and_then(Value::as_str)
                                    == Some("number");
                                ParsedCell {
                                    display: cell.display.clone(),
                                    is_raw_number: is_plain_numeric(&cell.display)
                                        && (cell.value.is_none() || is_num_val),
                                }
                            }
                            None => ParsedCell {
                                display: String::new(),
                                is_raw_number: false,
                            },
                        };
                        row.push(parsed);
                    }
                    rows.push(row);
                }
                return Ok((headers, rows));
            }
        }
        if rough {
            return Ok((
                vec!["Item".to_owned()],
                vec![vec![ParsedCell {
                    display: format!("[rough table: {table_id}]"),
                    is_raw_number: false,
                }]],
            ));
        }
        return Err(Refusal::invalid(format!(
            "table {table_id:?} JSON contains no headers or sheet cells"
        )));
    }

    // Parse RFC 4180 CSV records across quoted newlines, split by `# Sheet: <name>` sections.
    let sheets = parse_csv_sheets(text);

    let chosen_rows = if let Some(want) = explicit_sheet {
        let found = sheets.iter().find(|(name, _)| {
            name.as_deref()
                .is_some_and(|n| n.eq_ignore_ascii_case(want))
        });
        match found {
            Some((_, r)) => r.clone(),
            None if sheets.len() == 1
                && sheets[0].0.is_none()
                && mark_sheet.is_some_and(|m| m.eq_ignore_ascii_case(want)) =>
            {
                sheets[0].1.clone()
            }
            None => {
                let avail: Vec<&str> = sheets.iter().filter_map(|(n, _)| n.as_deref()).collect();
                return Err(Refusal::invalid(format!(
                    "table {table_id:?}: sheet {want:?} not found (available: {avail:?})"
                )));
            }
        }
    } else if let Some(want) = mark_sheet {
        sheets
            .iter()
            .find(|(name, _)| {
                name.as_deref()
                    .is_some_and(|n| n.eq_ignore_ascii_case(want))
            })
            .or_else(|| sheets.first())
            .map(|(_, r)| r.clone())
            .unwrap_or_default()
    } else {
        sheets
            .into_iter()
            .next()
            .map(|(_, r)| r)
            .unwrap_or_default()
    };

    let (min_c, min_r, max_c, max_r) = match bounds {
        Some((c1, r1, c2, r2)) => (
            (c1 as usize).saturating_sub(1),
            (r1 as usize).saturating_sub(1),
            c2 as usize,
            r2 as usize,
        ),
        None => (0, 0, usize::MAX, usize::MAX),
    };
    let sliced_rows: Vec<Vec<String>> = chosen_rows
        .into_iter()
        .enumerate()
        .filter(|(ri, _)| *ri >= min_r && *ri < max_r)
        .map(|(_, row)| {
            row.into_iter()
                .enumerate()
                .filter(|(ci, _)| *ci >= min_c && *ci < max_c)
                .map(|(_, c)| c)
                .collect()
        })
        .collect();

    if let Some((first, rest)) = sliced_rows.split_first() {
        let max_cols = std::iter::once(first.len())
            .chain(rest.iter().map(Vec::len))
            .max()
            .unwrap_or(1);
        let mut headers = first.clone();
        for c in headers.len()..max_cols {
            headers.push(format!("col-{}", c + 1));
        }
        let norm_rows = rest
            .iter()
            .map(|r| {
                let mut row: Vec<ParsedCell> = r
                    .iter()
                    .map(|c| ParsedCell {
                        is_raw_number: is_plain_numeric(c),
                        display: c.clone(),
                    })
                    .collect();
                row.resize_with(max_cols, || ParsedCell {
                    display: String::new(),
                    is_raw_number: false,
                });
                row
            })
            .collect();
        Ok((headers, norm_rows))
    } else if rough {
        Ok((
            vec!["Item".to_owned()],
            vec![vec![ParsedCell {
                display: format!("[rough table: {table_id}]"),
                is_raw_number: false,
            }]],
        ))
    } else {
        Err(Refusal::invalid(format!(
            "table {table_id:?} CSV input is empty"
        )))
    }
}

/// Parses RFC 4180 CSV records (preserving quoted newlines inside cells) grouped by
/// unquoted `# Sheet: <name>` section markers.
fn parse_csv_sheets(text: &str) -> Vec<(Option<String>, Vec<Vec<String>>)> {
    let mut sheets: Vec<(Option<String>, Vec<Vec<String>>)> = Vec::new();
    let mut cur_name: Option<String> = None;
    let mut cur_rows: Vec<Vec<String>> = Vec::new();

    let mut cur_row: Vec<String> = Vec::new();
    let mut cur_cell = String::new();
    let mut in_quotes = false;
    let mut at_record_start = true;
    let mut bytes_idx = 0usize;

    while bytes_idx < text.len() {
        if at_record_start && !in_quotes {
            let rest = &text[bytes_idx..];
            let trimmed_ws = rest.trim_start_matches([' ', '\t']);
            if let Some(after_prefix) = trimmed_ws.strip_prefix("# Sheet:") {
                let line_end = after_prefix.find('\n').unwrap_or(after_prefix.len());
                let name = after_prefix[..line_end].trim().to_owned();
                if !cur_rows.is_empty() || cur_name.is_some() {
                    sheets.push((cur_name.take(), std::mem::take(&mut cur_rows)));
                }
                cur_name = Some(name);
                let consumed = (rest.len() - after_prefix.len()) + line_end;
                bytes_idx += consumed;
                if text.as_bytes().get(bytes_idx) == Some(&b'\n') {
                    bytes_idx += 1;
                }
                continue;
            }
        }

        let ch = text[bytes_idx..].chars().next().expect("valid utf-8 char");
        bytes_idx += ch.len_utf8();
        at_record_start = false;

        if in_quotes {
            if ch == '"' {
                if text[bytes_idx..].starts_with('"') {
                    bytes_idx += 1;
                    cur_cell.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                cur_cell.push(ch);
            }
        } else {
            match ch {
                '"' if cur_cell.trim().is_empty() => {
                    cur_cell.clear();
                    in_quotes = true;
                }
                ',' => {
                    cur_row.push(cur_cell.trim().to_owned());
                    cur_cell.clear();
                }
                '\r' => {
                    if text[bytes_idx..].starts_with('\n') {
                        bytes_idx += 1;
                    }
                    cur_row.push(cur_cell.trim().to_owned());
                    cur_cell.clear();
                    if !(cur_row.len() == 1 && cur_row[0].is_empty()) {
                        cur_rows.push(std::mem::take(&mut cur_row));
                    } else {
                        cur_row.clear();
                    }
                    at_record_start = true;
                }
                '\n' => {
                    cur_row.push(cur_cell.trim().to_owned());
                    cur_cell.clear();
                    if !(cur_row.len() == 1 && cur_row[0].is_empty()) {
                        cur_rows.push(std::mem::take(&mut cur_row));
                    } else {
                        cur_row.clear();
                    }
                    at_record_start = true;
                }
                _ => cur_cell.push(ch),
            }
        }
    }

    if !cur_cell.is_empty() || !cur_row.is_empty() {
        cur_row.push(cur_cell.trim().to_owned());
        if !(cur_row.len() == 1 && cur_row[0].is_empty()) {
            cur_rows.push(cur_row);
        }
    }
    if !cur_rows.is_empty() || cur_name.is_some() {
        sheets.push((cur_name, cur_rows));
    }
    sheets
}

/// Splits Markdown prose into blocks while preserving fenced code blocks, strips a leading `#`
/// heading that duplicates `chapter_title`, demotes any retained ATX headings strictly below
/// `chapter_level` (clamped `<= 6`), and applies `prefer-words` + `heading-case`.
fn ingest_prose_markdown(
    raw: &str,
    chapter_title: &str,
    chapter_level: u32,
    style: &ResolvedReportStyle,
) -> Vec<String> {
    let mut blocks = Vec::new();
    let mut cur = Vec::new();
    let mut fence: Option<(char, usize)> = None;
    for line in raw.lines() {
        let trimmed = line.trim();
        if let Some((fc, frun)) = fence {
            cur.push(line);
            let close_run = trimmed.chars().take_while(|&c| c == fc).count();
            if close_run >= frun && trimmed[close_run..].trim().is_empty() {
                fence = None;
            }
            continue;
        }
        if let Some(first) = trimmed.chars().next().filter(|&c| c == '`' || c == '~') {
            let run = trimmed.chars().take_while(|&c| c == first).count();
            if run >= 3 {
                fence = Some((first, run));
                cur.push(line);
                continue;
            }
        }
        if trimmed.is_empty() {
            if !cur.is_empty() {
                blocks.push(cur.join("\n").trim().to_owned());
                cur.clear();
            }
        } else {
            cur.push(line);
        }
    }
    if !cur.is_empty() {
        blocks.push(cur.join("\n").trim().to_owned());
    }

    if blocks.first().is_some_and(|b| {
        !b.contains('\n')
            && parse_atx_heading(b)
                .is_some_and(|(lvl, t)| lvl == 1 && t.eq_ignore_ascii_case(chapter_title.trim()))
    }) {
        blocks.remove(0);
    }

    let mut fence_scan: Option<(char, usize)> = None;
    let mut min_heading_level = u32::MAX;
    for line in blocks.iter().flat_map(|b| b.lines()) {
        if step_markdown_fence(line.trim(), &mut fence_scan) || fence_scan.is_some() {
            continue;
        }
        if let Some((lvl, _)) = parse_atx_heading(line) {
            min_heading_level = min_heading_level.min(lvl);
        }
    }
    if min_heading_level == u32::MAX {
        min_heading_level = 1;
    }
    let target_base = (chapter_level + 1).clamp(3, 6);

    blocks
        .into_iter()
        .filter(|b| !b.is_empty())
        .map(|block| {
            let mut out_lines = Vec::new();
            let mut block_fence: Option<(char, usize)> = None;
            for line in block.lines() {
                if step_markdown_fence(line.trim(), &mut block_fence) || block_fence.is_some() {
                    out_lines.push(line.to_owned());
                    continue;
                }
                if let Some((lvl, heading_text)) = parse_atx_heading(line) {
                    let new_lvl = (target_base + lvl.saturating_sub(min_heading_level)).clamp(3, 6);
                    let formatted = format_doc_text(heading_text, style);
                    out_lines.push(format!("{} {formatted}", "#".repeat(new_lvl as usize)));
                } else {
                    out_lines.push(apply_swaps(line, style));
                }
            }
            out_lines.join("\n")
        })
        .collect()
}

fn step_markdown_fence(trimmed: &str, active: &mut Option<(char, usize)>) -> bool {
    let Some(first) = trimmed.chars().next().filter(|&c| c == '`' || c == '~') else {
        return false;
    };
    let run = trimmed.chars().take_while(|&c| c == first).count();
    if run < 3 {
        return false;
    }
    if let Some((fc, frun)) = *active {
        if first == fc && run >= frun && trimmed[run..].trim().is_empty() {
            *active = None;
            return true;
        }
        return false;
    }
    *active = Some((first, run));
    true
}

fn parse_atx_heading(line: &str) -> Option<(u32, &str)> {
    let t = line.trim();
    let hashes = t.chars().take_while(|&c| c == '#').count();
    if (1..=6).contains(&hashes) && t[hashes..].chars().next().is_some_and(char::is_whitespace) {
        Some((hashes as u32, t[hashes..].trim()))
    } else {
        None
    }
}

fn build_brand_header(
    brief: &ReportBrief,
    chapters: &[PlannedChapter],
    style: &ResolvedReportStyle,
) -> Option<String> {
    if style.page.header_place == "none" {
        return None;
    }
    let mut parts = Vec::new();
    if let Some(dn) = &style.brand.display_name {
        parts.push(dn.clone());
    }
    for item in &style.page.header_content {
        match item.as_str() {
            "document-title" => {
                let t = format_doc_text(&brief.title, style);
                if !parts.iter().any(|p| p == &t) {
                    parts.push(t);
                }
            }
            "reference" => {
                if let Some(r) = &brief.reference {
                    parts.push(r.clone());
                }
            }
            "author" => {
                if let Some(a) = &brief.author {
                    parts.push(a.clone());
                }
            }
            "date" => {
                if let Some(d) = &brief.date {
                    parts.push(d.clone());
                }
            }
            "section-title" => {
                if let Some(first) = chapters.first() {
                    parts.push(first.title.clone());
                }
            }
            _ => {}
        }
    }
    if let Some(slogan) = &style.brand.slogan {
        parts.push(slogan.clone());
    }
    (!parts.is_empty()).then(|| parts.join(" · "))
}

fn build_brand_footer(
    brief: &ReportBrief,
    chapters: &[PlannedChapter],
    style: &ResolvedReportStyle,
) -> Option<String> {
    if style.page.footer_place == "none" {
        return None;
    }
    let mut parts = Vec::new();
    if let Some(sn) = &style.brand.short_name {
        parts.push(sn.clone());
    } else if let Some(dn) = &style.brand.display_name {
        parts.push(dn.clone());
    }
    for item in &style.page.footer_content {
        match item.as_str() {
            "copyright" => parts.push(format!("© {}", brief.rights.holder)),
            "reference" => {
                if let Some(r) = &brief.reference {
                    parts.push(r.clone());
                }
            }
            "date" => {
                if let Some(d) = &brief.date {
                    parts.push(d.clone());
                }
            }
            "document-title" => parts.push(format_doc_text(&brief.title, style)),
            "section-title" => {
                if let Some(last) = chapters.last() {
                    parts.push(last.title.clone());
                }
            }
            "contact" => {
                if let Some(c) = &brief.contact {
                    parts.push(c.clone());
                }
            }
            _ => {}
        }
    }
    (!parts.is_empty()).then(|| parts.join(" · "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefer_words_respects_word_boundaries_and_casing() {
        let swaps = vec![
            WordSwap {
                avoid: "use".to_owned(),
                prefer: "apply".to_owned(),
            },
            WordSwap {
                avoid: "github".to_owned(),
                prefer: "GitHub".to_owned(),
            },
        ];
        assert_eq!(
            apply_prefer_words("House focused on Use of github and GitHub.", &swaps),
            "House focused on apply of GitHub and GitHub."
        );

        let german_swaps = vec![
            WordSwap {
                avoid: "ung".to_owned(),
                prefer: "x".to_owned(),
            },
            WordSwap {
                avoid: "ber".to_owned(),
                prefer: "x".to_owned(),
            },
            WordSwap {
                avoid: "über".to_owned(),
                prefer: "auf".to_owned(),
            },
        ];
        assert_eq!(
            apply_prefer_words("Prüfung über ber ung.", &german_swaps),
            "Prüfung auf x x."
        );
    }
}
