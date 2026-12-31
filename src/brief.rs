//! Brief types, JSON Schema, and all-faults-at-once validation for `report.document`.

use std::collections::{BTreeMap, BTreeSet};

use cgs::noun::{Money, Rights, ThirdParty, is_language, is_plain_name, is_work_path};
use cgs::{Refusal, Result};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub const KIND_REPORT: &str = "report.document";

const GRAPHIC_KINDS: [&str; 5] = [
    "graphic.chart",
    "graphic.diagram",
    "graphic.icon",
    "graphic.card",
    "graphic.markup",
];

fn default_true() -> bool {
    true
}

/// Third-party rights entry declared on the brief.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BriefThirdParty {
    #[schemars(length(min = 1), regex(pattern = r"\S"))]
    pub what: String,
    #[schemars(length(min = 1), regex(pattern = r"\S"))]
    pub license: String,
    #[schemars(length(min = 1), regex(pattern = r"\S"))]
    pub source: String,
}

/// Rights carried into `CreationInfo.rights`, stated explicitly by whoever orders.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BriefRights {
    #[schemars(length(min = 1), regex(pattern = r"\S"))]
    pub holder: String,
    /// An SPDX licence expression.
    #[schemars(length(min = 1), regex(pattern = r"\S"))]
    pub license: String,
    /// ISO 3166-1 alpha-2 codes, or `001` for the world.
    #[schemars(length(min = 1))]
    pub territories: Vec<String>,
    #[schemars(length(min = 1), regex(pattern = r"\S"))]
    pub audience: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub third_party: Vec<BriefThirdParty>,
}

impl BriefRights {
    fn collect_faults(&self, faults: &mut Vec<String>) {
        if self.holder.trim().is_empty() {
            faults.push("rights.holder: must not be blank (state the rights holder)".to_owned());
        }
        if self.license.trim().is_empty() {
            faults.push("rights.license: must not be blank (state an SPDX licence)".to_owned());
        }
        if self.audience.trim().is_empty() {
            faults.push("rights.audience: must not be blank (state intended audience)".to_owned());
        }
        if self.territories.is_empty() || self.territories.iter().any(|t| t.trim().is_empty()) {
            faults.push(
                "rights.territories: list at least one territory (e.g. [\"001\"])".to_owned(),
            );
        }
        for (i, tp) in self.third_party.iter().enumerate() {
            if tp.what.trim().is_empty() {
                faults.push(format!("rights.thirdParty[{i}].what: must not be blank"));
            }
            if tp.license.trim().is_empty() {
                faults.push(format!("rights.thirdParty[{i}].license: must not be blank"));
            }
            if tp.source.trim().is_empty() {
                faults.push(format!("rights.thirdParty[{i}].source: must not be blank"));
            }
        }
    }

    pub fn to_cgs_rights(&self) -> Rights {
        Rights {
            holder: self.holder.clone(),
            license: self.license.clone(),
            territories: self.territories.clone(),
            audience: self.audience.clone(),
            third_party: self
                .third_party
                .iter()
                .map(|tp| ThirdParty {
                    what: tp.what.clone(),
                    license: tp.license.clone(),
                    source: tp.source.clone(),
                })
                .collect(),
        }
    }
}

/// Column type hint for formatting Markdown table cells (`text` preserves raw values such as
/// years or IDs; `number` applies `graphic.number-format`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum TableColumnKind {
    Text,
    Number,
}

/// Contracted `outline.plan` part specification.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OutlinePartSpec {
    #[schemars(
        length(min = 1, max = 64),
        regex(pattern = r"^[a-z0-9]+(-[a-z0-9]+)*$")
    )]
    pub role: String,
    #[serde(default)]
    pub brief: Map<String, Value>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub entries: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub share: Option<Money>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tier: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rough: Option<bool>,
    #[serde(default)]
    pub optional: bool,
}

/// Contracted `text.passage` part specification for a chapter.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TextPartSpec {
    #[schemars(
        length(min = 1, max = 64),
        regex(pattern = r"^[a-z0-9]+(-[a-z0-9]+)*$")
    )]
    pub role: String,
    #[serde(default)]
    pub brief: Map<String, Value>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub entries: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub share: Option<Money>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tier: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rough: Option<bool>,
    #[serde(default)]
    pub optional: bool,
}

/// Contracted `graphic.*` part specification for a figure.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GraphicPartSpec {
    #[schemars(
        length(min = 1, max = 64),
        regex(pattern = r"^[a-z0-9]+(-[a-z0-9]+)*$")
    )]
    pub role: String,
    #[schemars(length(min = 1), regex(pattern = r"\S"))]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_part: Option<String>,
    #[serde(default)]
    pub brief: Map<String, Value>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub entries: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rough: Option<bool>,
    #[serde(default)]
    pub optional: bool,
}

/// Contracted `table.sheet` part specification for an analytical table.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TablePartSpec {
    #[schemars(
        length(min = 1, max = 64),
        regex(pattern = r"^[a-z0-9]+(-[a-z0-9]+)*$")
    )]
    pub role: String,
    #[serde(default)]
    pub brief: Map<String, Value>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub entries: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rough: Option<bool>,
    #[serde(default)]
    pub optional: bool,
}

/// Figure embedded in the report from an input role or contracted `graphic.*` part.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FigureSpec {
    #[schemars(length(min = 1), regex(pattern = r"^[a-z0-9]+(-[a-z0-9]+)*$"))]
    pub id: String,
    #[schemars(length(min = 1), regex(pattern = r"\S"))]
    pub caption: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alt: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_role: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub graphic_part: Option<GraphicPartSpec>,
}

/// Structured data table rendered as a Markdown table, supplied inline, via `inputRole`, or
/// contracted from `table.sheet` (`tablePart`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TableSpec {
    #[schemars(length(min = 1), regex(pattern = r"^[a-z0-9]+(-[a-z0-9]+)*$"))]
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caption: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheet: Option<String>,
    #[serde(default)]
    pub headers: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub column_types: Vec<TableColumnKind>,
    #[serde(default)]
    pub rows: Vec<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_role: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table_part: Option<TablePartSpec>,
}

/// Callout tone level for report callout boxes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum CalloutTone {
    Info,
    Success,
    Warning,
    Danger,
}

impl CalloutTone {
    pub fn as_str(self) -> &'static str {
        match self {
            CalloutTone::Info => "info",
            CalloutTone::Success => "success",
            CalloutTone::Warning => "warning",
            CalloutTone::Danger => "danger",
        }
    }
}

/// Highlighted callout box inside a report chapter.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CalloutSpec {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[schemars(length(min = 1), regex(pattern = r"\S"))]
    pub body: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tone: Option<CalloutTone>,
}

/// Fenced code or methodology snippet inside a report chapter.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CodeBlockSpec {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[schemars(length(min = 1), regex(pattern = r"\S"))]
    pub code: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caption: Option<String>,
}

/// Footnote, sidenote, or endnote attached to a chapter.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NoteSpec {
    #[schemars(length(min = 1), regex(pattern = r"^[a-z0-9]+(-[a-z0-9]+)*$"))]
    pub id: String,
    #[schemars(length(min = 1), regex(pattern = r"\S"))]
    pub text: String,
}

/// One logical chapter of the analytical report.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChapterSpec {
    #[schemars(length(min = 1), regex(pattern = r"^[a-z0-9]+(-[a-z0-9]+)*$"))]
    pub id: String,
    #[schemars(length(min = 1), regex(pattern = r"\S"))]
    pub title: String,
    #[schemars(range(min = 2, max = 6))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    #[serde(default)]
    pub paragraphs: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_role: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_part: Option<TextPartSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub figures: Vec<FigureSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tables: Vec<TableSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub callouts: Vec<CalloutSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub code_blocks: Vec<CodeBlockSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<NoteSpec>,
}

/// Order brief for `report.document`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReportBrief {
    #[schemars(length(min = 1), regex(pattern = r"\S"))]
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    #[schemars(length(min = 1), regex(pattern = r"\S"))]
    pub summary: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contact: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(default = "default_true")]
    pub frontmatter: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub toc: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outline_part: Option<OutlinePartSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outline_input: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover_figure: Option<FigureSpec>,
    #[serde(default)]
    pub chapters: Vec<ChapterSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub appendix: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alt: Option<BTreeMap<String, String>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub people: Vec<String>,
    pub rights: BriefRights,
}

fn validate_part_role(
    role: &str,
    prefix: &str,
    seen_part_roles: &mut BTreeSet<String>,
    faults: &mut Vec<String>,
) {
    if !is_plain_name(role) || role.contains('/') || !is_work_path(role) {
        faults.push(format!(
            "{prefix}.role: {:?} must be a plain work segment ([a-z0-9-], <= 64 chars, not versions/latest/current/unnamed)",
            role
        ));
    } else if !seen_part_roles.insert(role.to_owned()) {
        faults.push(format!("{prefix}.role: duplicate part role {:?}", role));
    }
}

fn validate_spend_fields(
    prefix: &str,
    order_rough: bool,
    part_rough: Option<bool>,
    share: Option<&Money>,
    model: Option<&str>,
    tier: Option<&str>,
    faults: &mut Vec<String>,
) {
    if !order_rough && part_rough == Some(true) {
        faults.push(format!(
            "{prefix}.rough: finished report.document cannot request a rough part"
        ));
    }
    if order_rough && part_rough == Some(false) {
        faults.push(format!(
            "{prefix}.rough: rough report.document cannot request a finished part"
        ));
    }
    let effective_rough = order_rough || part_rough == Some(true);
    if let Some(m) = share {
        if !m.amount.is_zero() && effective_rough {
            faults.push(format!(
                "{prefix}.share: rough parts never spend; omit share or set 0"
            ));
        }
        if m.currency.len() != 3 || !m.currency.bytes().all(|b| b.is_ascii_uppercase()) {
            faults.push(format!(
                "{prefix}.share.currency: {:?} must be a 3-letter ISO 4217 code",
                m.currency
            ));
        }
    }
    if let Some(m) = model {
        if m.trim().is_empty() {
            faults.push(format!("{prefix}.model: must not be blank when set"));
        } else if effective_rough {
            faults.push(format!(
                "{prefix}.model: rough parts cannot name a model; omit model"
            ));
        } else if share.is_none() {
            faults.push(format!(
                "{prefix}.share: model-named part must declare share"
            ));
        }
    }
    if let Some(t) = tier
        && t.trim().is_empty()
    {
        faults.push(format!("{prefix}.tier: must not be blank when set"));
    }
}

fn validate_figure(
    fig: &FigureSpec,
    prefix: &str,
    rough: bool,
    seen_fig_ids: &mut BTreeSet<String>,
    seen_part_roles: &mut BTreeSet<String>,
    faults: &mut Vec<String>,
) {
    if !is_plain_name(&fig.id) {
        faults.push(format!("{prefix}.id: must be lowercase [a-z0-9-]"));
    } else if !seen_fig_ids.insert(fig.id.clone()) {
        faults.push(format!("{prefix}.id: duplicate figure id {:?}", fig.id));
    }
    if fig.caption.trim().is_empty() {
        faults.push(format!("{prefix}.caption: must not be blank"));
    }
    let source_count =
        usize::from(fig.input_role.is_some()) + usize::from(fig.graphic_part.is_some());
    if source_count > 1 {
        faults.push(format!(
            "{prefix}: specify at most one of inputRole or graphicPart"
        ));
    } else if source_count == 0 && !rough {
        faults.push(format!(
            "{prefix}: finished figure needs inputRole or graphicPart (or rough=true)"
        ));
    }
    if let Some(ir) = &fig.input_role
        && ir.trim().is_empty()
    {
        faults.push(format!("{prefix}.inputRole: must not be blank"));
    }
    if let Some(gp) = &fig.graphic_part {
        validate_part_role(
            &gp.role,
            &format!("{prefix}.graphicPart"),
            seen_part_roles,
            faults,
        );
        if !GRAPHIC_KINDS.contains(&gp.kind.as_str()) {
            faults.push(format!(
                "{prefix}.graphicPart.kind: {:?} must be one of {}",
                gp.kind,
                GRAPHIC_KINDS.join(", ")
            ));
        }
        if !rough && gp.rough == Some(true) {
            faults.push(format!(
                "{prefix}.graphicPart.rough: finished report.document cannot request a rough part"
            ));
        }
        if gp.input_part.is_some() && gp.kind != "graphic.markup" {
            faults.push(format!(
                "{prefix}.graphicPart.inputPart: only supported when kind is \"graphic.markup\""
            ));
        }
    }
}

fn validate_table(
    tbl: &TableSpec,
    prefix: &str,
    rough: bool,
    seen_table_ids: &mut BTreeSet<String>,
    seen_part_roles: &mut BTreeSet<String>,
    faults: &mut Vec<String>,
) {
    if !is_plain_name(&tbl.id) {
        faults.push(format!("{prefix}.id: must be lowercase [a-z0-9-]"));
    } else if !seen_table_ids.insert(tbl.id.clone()) {
        faults.push(format!("{prefix}.id: duplicate table id {:?}", tbl.id));
    }
    let has_inline = !tbl.headers.is_empty() || !tbl.rows.is_empty();
    let source_count = usize::from(has_inline)
        + usize::from(tbl.input_role.is_some())
        + usize::from(tbl.table_part.is_some());
    if source_count > 1 {
        faults.push(format!(
            "{prefix}: specify only one of inline headers/rows, inputRole, or tablePart"
        ));
    } else if source_count == 0 && !rough {
        faults.push(format!(
            "{prefix}: finished table needs inline headers/rows, inputRole, or tablePart (or rough=true)"
        ));
    }
    if has_inline {
        if tbl.headers.is_empty() || tbl.headers.iter().any(|h| h.trim().is_empty()) {
            faults.push(format!(
                "{prefix}.headers: require at least one non-blank column header"
            ));
        }
        if !tbl.column_types.is_empty()
            && !tbl.headers.is_empty()
            && tbl.column_types.len() != tbl.headers.len()
        {
            faults.push(format!(
                "{prefix}.columnTypes: expected {} items to match headers, got {}",
                tbl.headers.len(),
                tbl.column_types.len()
            ));
        }
        for (ri, row) in tbl.rows.iter().enumerate() {
            if !tbl.headers.is_empty() && row.len() != tbl.headers.len() {
                faults.push(format!(
                    "{prefix}.rows[{ri}]: expected {} cells, got {}",
                    tbl.headers.len(),
                    row.len()
                ));
            }
        }
    }
    if let Some(ir) = &tbl.input_role
        && ir.trim().is_empty()
    {
        faults.push(format!("{prefix}.inputRole: must not be blank"));
    }
    if let Some(tp) = &tbl.table_part {
        validate_part_role(
            &tp.role,
            &format!("{prefix}.tablePart"),
            seen_part_roles,
            faults,
        );
        if !rough && tp.rough == Some(true) {
            faults.push(format!(
                "{prefix}.tablePart.rough: finished report.document cannot request a rough table.sheet part"
            ));
        }
    }
}

impl ReportBrief {
    /// Parses `brief` and reports all validation faults at once.
    pub fn from_map(map: &Map<String, Value>, rough: bool) -> Result<Self> {
        let parsed: Self = serde_json::from_value(Value::Object(map.clone()))
            .map_err(|e| Refusal::invalid(format!("brief: {e}")))?;

        let mut faults = Vec::new();
        if parsed.title.trim().is_empty() {
            faults.push("title: must not be blank (provide a clear report title)".to_owned());
        }
        if parsed.summary.trim().is_empty() {
            faults
                .push("summary: must not be blank (state a concise executive summary)".to_owned());
        }
        if let Some(r) = &parsed.reference
            && r.trim().is_empty()
        {
            faults.push("reference: must not be blank when set".to_owned());
        }
        if let Some(c) = &parsed.contact
            && c.trim().is_empty()
        {
            faults.push("contact: must not be blank when set".to_owned());
        }
        for (i, tag) in parsed.tags.iter().enumerate() {
            if tag.trim().is_empty() {
                faults.push(format!("tags[{i}]: must not be blank"));
            }
        }
        for (i, item) in parsed.appendix.iter().enumerate() {
            if item.trim().is_empty() {
                faults.push(format!("appendix[{i}]: must not be blank"));
            }
        }
        if parsed.outline_part.is_some() && parsed.outline_input.is_some() {
            faults.push("specify either outlinePart or outlineInput, not both".to_owned());
        }
        if let Some(oi) = &parsed.outline_input
            && oi.trim().is_empty()
        {
            faults.push("outlineInput: must not be blank".to_owned());
        }

        let mut seen_part_roles = BTreeSet::new();
        if let Some(op) = &parsed.outline_part {
            validate_part_role(&op.role, "outlinePart", &mut seen_part_roles, &mut faults);
            validate_spend_fields(
                "outlinePart",
                rough,
                op.rough,
                op.share.as_ref(),
                op.model.as_deref(),
                op.tier.as_deref(),
                &mut faults,
            );
        }

        if parsed.chapters.is_empty()
            && parsed.outline_part.is_none()
            && parsed.outline_input.is_none()
            && !rough
        {
            faults.push(
                "chapters: supply at least one chapter, outlinePart, outlineInput, or rough=true"
                    .to_owned(),
            );
        }

        let mut seen_ch_ids = BTreeSet::new();
        let mut seen_fig_ids = BTreeSet::new();
        let mut seen_tbl_ids = BTreeSet::new();
        let mut seen_note_ids = BTreeSet::new();

        if let Some(cover) = &parsed.cover_figure {
            validate_figure(
                cover,
                "coverFigure",
                rough,
                &mut seen_fig_ids,
                &mut seen_part_roles,
                &mut faults,
            );
        }

        for (ci, ch) in parsed.chapters.iter().enumerate() {
            if !is_plain_name(&ch.id) {
                faults.push(format!("chapters[{ci}].id: must be lowercase [a-z0-9-]"));
            } else if !seen_ch_ids.insert(ch.id.clone()) {
                faults.push(format!(
                    "chapters[{ci}].id: duplicate chapter id {:?}",
                    ch.id
                ));
            }
            if ch.title.trim().is_empty() {
                faults.push(format!("chapters[{ci}].title: must not be blank"));
            }
            if let Some(lvl) = ch.level
                && !(2..=6).contains(&lvl)
            {
                faults.push(format!(
                    "chapters[{ci}].level: {lvl} must be between 2 and 6 (h1 is reserved for document title)"
                ));
            }
            if let Some(ir) = &ch.input_role
                && ir.trim().is_empty()
            {
                faults.push(format!("chapters[{ci}].inputRole: must not be blank"));
            }
            if let Some(tp) = &ch.text_part {
                let pfx = format!("chapters[{ci}].textPart");
                validate_part_role(&tp.role, &pfx, &mut seen_part_roles, &mut faults);
                validate_spend_fields(
                    &pfx,
                    rough,
                    tp.rough,
                    tp.share.as_ref(),
                    tp.model.as_deref(),
                    tp.tier.as_deref(),
                    &mut faults,
                );
            }
            if !rough
                && ch.paragraphs.is_empty()
                && ch.input_role.is_none()
                && ch.text_part.is_none()
                && ch.figures.is_empty()
                && ch.tables.is_empty()
                && ch.callouts.is_empty()
                && ch.code_blocks.is_empty()
            {
                faults.push(format!(
                    "chapters[{ci}]: chapter {:?} has no content, inputRole, textPart, figure, or table",
                    ch.id
                ));
            }

            for (fi, fig) in ch.figures.iter().enumerate() {
                validate_figure(
                    fig,
                    &format!("chapters[{ci}].figures[{fi}]"),
                    rough,
                    &mut seen_fig_ids,
                    &mut seen_part_roles,
                    &mut faults,
                );
            }
            for (ti, tbl) in ch.tables.iter().enumerate() {
                validate_table(
                    tbl,
                    &format!("chapters[{ci}].tables[{ti}]"),
                    rough,
                    &mut seen_tbl_ids,
                    &mut seen_part_roles,
                    &mut faults,
                );
            }
            for (coi, co) in ch.callouts.iter().enumerate() {
                if co.body.trim().is_empty() {
                    faults.push(format!(
                        "chapters[{ci}].callouts[{coi}].body: must not be blank"
                    ));
                }
            }
            for (cbi, cb) in ch.code_blocks.iter().enumerate() {
                if cb.code.trim().is_empty() {
                    faults.push(format!(
                        "chapters[{ci}].codeBlocks[{cbi}].code: must not be blank"
                    ));
                }
            }
            for (ni, note) in ch.notes.iter().enumerate() {
                if !is_plain_name(&note.id) {
                    faults.push(format!(
                        "chapters[{ci}].notes[{ni}].id: must be lowercase [a-z0-9-]"
                    ));
                } else if !seen_note_ids.insert(note.id.clone()) {
                    faults.push(format!(
                        "chapters[{ci}].notes[{ni}].id: duplicate note id {:?}",
                        note.id
                    ));
                }
                if note.text.trim().is_empty() {
                    faults.push(format!(
                        "chapters[{ci}].notes[{ni}].text: must not be blank"
                    ));
                }
            }
        }

        if let Some(alt_map) = &parsed.alt {
            for (lang, txt) in alt_map {
                if !is_language(lang) {
                    faults.push(format!(
                        "alt[{lang:?}]: key must be a valid BCP 47 language tag"
                    ));
                }
                if txt.trim().is_empty() {
                    faults.push(format!("alt[{lang:?}]: alt text must not be blank"));
                }
            }
        }
        for (i, p) in parsed.people.iter().enumerate() {
            if p.trim().is_empty() {
                faults.push(format!("people[{i}]: consent reference must not be blank"));
            }
        }
        parsed.rights.collect_faults(&mut faults);

        let all_non_markup_graphics: BTreeSet<&str> = parsed
            .cover_figure
            .iter()
            .chain(parsed.chapters.iter().flat_map(|c| c.figures.iter()))
            .filter_map(|f| f.graphic_part.as_ref())
            .filter(|gp| gp.kind != "graphic.markup")
            .map(|gp| gp.role.as_str())
            .collect();
        for (loc, fig) in parsed
            .cover_figure
            .iter()
            .map(|f| ("coverFigure".to_owned(), f))
            .chain(parsed.chapters.iter().enumerate().flat_map(|(ci, c)| {
                c.figures
                    .iter()
                    .enumerate()
                    .map(move |(fi, f)| (format!("chapters[{ci}].figures[{fi}]"), f))
            }))
        {
            if let Some(gp) = &fig.graphic_part
                && let Some(ip) = &gp.input_part
                && gp.kind == "graphic.markup"
                && !all_non_markup_graphics.contains(ip.as_str())
            {
                faults.push(format!(
                    "{loc}.graphicPart.inputPart: {ip:?} must name a non-markup graphicPart role in the same brief"
                ));
            }
        }

        if !faults.is_empty() {
            return Err(Refusal::invalid(faults.join("; ")));
        }
        Ok(parsed)
    }
}

/// Returns the JSON Schema (draft 2020-12) for `kind`.
pub fn schema_for(kind: &str) -> Result<Value> {
    if kind != KIND_REPORT {
        return Err(Refusal::invalid(format!("cgsr has no schema for {kind:?}")));
    }
    let schema = schemars::schema_for!(ReportBrief);
    let mut val = serde_json::to_value(schema)
        .map_err(|e| Refusal::unavailable(format!("cannot serialize schema: {e}")))?;
    if let Some(obj) = val.as_object_mut() {
        obj.insert(
            "$schema".to_owned(),
            Value::String("https://json-schema.org/draft/2020-12/schema".to_owned()),
        );
    }
    Ok(val)
}

/// Returns `(filename, pretty_json)` pairs for `schema --write` / `schema --check`.
pub fn schema_files() -> Vec<(&'static str, String)> {
    let val = schema_for(KIND_REPORT).expect("valid report brief schema");
    let mut txt = serde_json::to_string_pretty(&val).expect("serialize schema");
    txt.push('\n');
    vec![("report.document.brief.json", txt)]
}
