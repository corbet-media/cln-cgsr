//! Resolved `cds` descriptions (`brand`, `look`, `page`, `graphic`, `outline`, `tone`) backed
//! by `cgs-design`. Person's verbatim words win over derived fields.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use cgs::descriptions::{EntryView, MadeNotFollowed, Uses};
use cgs::door::Usual;
use cgs::noun::PersonNote;
use cgs_design::words::{find_phrase_pos, has_affirmative_phrase, last_affirmative};
use cgs_design::{
    BrandTokens, DesignReader, OpenChoice, OutlineSpec, Palette, PaletteOptions, Polarity,
};
use cgs_tone::{ExampleWordsRef, FieldInput, HeadingCase, Tone, ToneSetting, WordSwap};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::usual;

pub const NEUTRAL_DESCRIPTION: &str = "cgs-neutral-light";

pub type BrandParams = BrandTokens;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LookParams {
    pub brand: Option<String>,
    pub polarity: String,
}

impl Default for LookParams {
    fn default() -> Self {
        Self {
            brand: None,
            polarity: Palette::neutral(Polarity::Light)
                .polarity
                .as_str()
                .to_owned(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageParams {
    pub look_ref: Option<String>,
    pub page_types: Vec<String>,
    pub notes_placement: String,
    pub header_place: String,
    pub header_content: Vec<String>,
    pub header_rule: String,
    pub footer_place: String,
    pub footer_content: Vec<String>,
    pub footer_rule: String,
    pub paragraph_gap_lines: f64,
}

impl Default for PageParams {
    fn default() -> Self {
        let usual = usual::copy();
        // What an order brings (reference, author, date, appendix ...) stands in the report unless
        // a description names what shall stand there.
        Self {
            look_ref: None,
            page_types: vec![
                "title".to_owned(),
                "front-matter".to_owned(),
                "body".to_owned(),
                "appendix".to_owned(),
            ],
            notes_placement: usual.copied("page.notes-placement"),
            header_place: usual.copied("page.header-place"),
            header_content: vec![
                "document-title".to_owned(),
                "reference".to_owned(),
                "author".to_owned(),
                "date".to_owned(),
            ],
            header_rule: usual.copied("page.header-rule"),
            footer_place: usual.copied("page.footer-place"),
            footer_content: vec!["copyright".to_owned(), "reference".to_owned()],
            footer_rule: usual.copied("page.footer-rule"),
            paragraph_gap_lines: usual.copied("page.paragraph-gap"),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphicParams {
    pub look_ref: Option<String>,
    pub number_format: String,
}

impl Default for GraphicParams {
    fn default() -> Self {
        Self {
            look_ref: None,
            number_format: usual::copy().copied("graphic.number-format"),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutlinePartGuidance {
    pub id: String,
    pub about: String,
    pub role: Option<String>,
    pub part_size: Option<[u32; 2]>,
    pub level: Option<u32>,
    pub transition: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutlineParams {
    pub unit: String,
    pub size: Option<[u32; 2]>,
    pub parts: Vec<OutlinePartGuidance>,
}

impl Default for OutlineParams {
    fn default() -> Self {
        Self {
            unit: usual::copy().copied("outline.unit"),
            size: None,
            parts: Vec::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct ResolvedReportStyle {
    pub description_name: String,
    pub colours: Palette,
    pub brand: BrandParams,
    pub look: LookParams,
    pub page: PageParams,
    pub graphic: GraphicParams,
    pub outline: OutlineParams,
    pub tone: Tone,
    pub entry_words: Vec<String>,
    pub person_words: Vec<String>,
    pub verbatim_overrides: Vec<String>,
    pub force_frontmatter: Option<bool>,
    pub force_toc: Option<bool>,
    pub used_fields: BTreeMap<String, Vec<String>>,
    pub not_followed: Vec<MadeNotFollowed>,
    pub less_far_fields: BTreeSet<(String, String)>,
}

impl ResolvedReportStyle {
    /// Resolves followed `cds` entries and applies verbatim person words on top.
    pub fn resolve(entries: &BTreeMap<String, EntryView>, person_words: &[PersonNote]) -> Self {
        Self::resolve_for_order(entries, person_words, None, None, usual::copy())
    }

    /// Resolves followed `cds` entries for a specific order, honouring `order.language` override on
    /// `tone.language-tag` and skipping fields listed in a selected tool's `uses.less_far`.
    pub fn resolve_for_order(
        entries: &BTreeMap<String, EntryView>,
        person_words: &[PersonNote],
        order_language: Option<&str>,
        less_far: Option<&BTreeMap<String, String>>,
        usual: &Usual,
    ) -> Self {
        let uses = Uses::from_toml(crate::generator::USES_TOML).ok();
        let less_far_fields: BTreeSet<(String, String)> = less_far
            .into_iter()
            .flat_map(|lf| lf.keys())
            .filter_map(|cf| cf.split_once('.'))
            .map(|(cat, field)| (cat.to_owned(), field.to_owned()))
            .collect();

        let mut reader = DesignReader::new(entries, person_words, uses.as_ref())
            .with_usual(usual.or(usual::copy()));
        if let Some(lf) = less_far {
            reader = reader.without_less_far(lf.keys());
        }
        reader.delegate_category("tone");
        reader.follow_ref("page", "look");
        reader.follow_ref("graphic", "look");
        reader.follow_ref("look", "brand");

        let brand = BrandTokens::read(&mut reader);
        let look_brand_ref = reader
            .reference(&["look.brand"], "brand", true)
            .map(|r| r.expr);
        let colours = Palette::read(
            &mut reader,
            PaletteOptions {
                allow_substrate: false,
                graphic_polarity_fallback: false,
                graphic_overrides_look_polarity: false,
            },
        );
        let look = LookParams {
            brand: look_brand_ref,
            polarity: colours.polarity.as_str().to_owned(),
        };
        let mut page = resolve_page(&mut reader);
        let graphic = resolve_graphic(&mut reader);
        let outline = resolve_outline(&mut reader, entries, &less_far_fields);

        let mut verbatim_overrides = Vec::new();
        let mut force_frontmatter = None;
        let mut force_toc = None;
        apply_report_person_words(
            &mut reader,
            person_words,
            &mut page,
            &mut force_frontmatter,
            &mut force_toc,
            &mut verbatim_overrides,
        );
        clear_less_far_page_defaults(&less_far_fields, &mut page);

        let entry_words = reader.collect_entry_words(&[]);
        let description_name = reader.joined_description_name(
            &["brand", "look", "page", "graphic", "outline", "tone"],
            "+",
            NEUTRAL_DESCRIPTION,
        );

        let mut record = reader.finish();
        let tone = resolve_tone_via_cgs_tone(
            entries,
            order_language,
            &less_far_fields,
            &mut record.used_fields,
            &mut record.not_followed,
        );

        Self {
            description_name,
            colours,
            brand,
            look,
            page,
            graphic,
            outline,
            tone,
            entry_words,
            person_words: person_words.iter().map(|n| n.text.clone()).collect(),
            verbatim_overrides,
            force_frontmatter,
            force_toc,
            used_fields: record.used_fields,
            not_followed: record.not_followed,
            less_far_fields,
        }
    }

    pub fn has_less_far(&self, cat: &str, field: &str) -> bool {
        self.less_far_fields
            .iter()
            .any(|(c, f)| c == cat && f == field)
    }

    pub fn tone_language_tag(&self) -> Option<&str> {
        self.tone
            .language_tag
            .as_ref()
            .and_then(ToneSetting::as_value)
            .map(String::as_str)
    }

    pub fn tone_prefer_words(&self) -> &[WordSwap] {
        self.tone
            .prefer_words
            .as_ref()
            .and_then(ToneSetting::as_value)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    pub fn tone_heading_case(&self) -> Option<&HeadingCase> {
        self.tone
            .heading_case
            .as_ref()
            .and_then(ToneSetting::as_value)
    }

    pub fn design_json(&self) -> Value {
        json!({
            "description": self.description_name,
            "brand": self.brand,
            "look": self.look,
            "page": self.page,
            "graphic": self.graphic,
            "outline": self.outline,
            "tone": self.tone,
            "verbatimOverrides": self.verbatim_overrides,
        })
    }
}

fn resolve_page(reader: &mut DesignReader<'_>) -> PageParams {
    let mut out = PageParams {
        look_ref: reader
            .reference(&["page.look"], "look", false)
            .map(|r| r.expr),
        ..PageParams::default()
    };

    if let Some(list) = reader.opt_choices(
        &["page.page-types"],
        &[
            "cover",
            "title",
            "front-matter",
            "opener",
            "body",
            "first-page",
            "appendix",
            "blank",
        ],
        false,
    ) {
        out.page_types = list;
    }
    out.notes_placement = reader.choice(
        &["page.notes-placement"],
        &["none", "footnote", "sidenote", "endnote"],
        &out.notes_placement,
    );
    out.header_place = reader.choice(
        &["page.header-place"],
        &["none", "outer", "inner", "centre", "split", "full-width"],
        &out.header_place,
    );
    if let Some(list) = reader.opt_choices(
        &["page.header-content"],
        &[
            "document-title",
            "reference",
            "author",
            "date",
            "section-title",
        ],
        false,
    ) {
        out.header_content = list;
    }
    out.header_rule = reader.choice(
        &["page.header-rule"],
        &["none", "hairline"],
        &out.header_rule,
    );
    out.footer_place = reader.choice(
        &["page.footer-place"],
        &["none", "outer", "inner", "centre", "split", "full-width"],
        &out.footer_place,
    );
    if let Some(list) = reader.opt_choices(
        &["page.footer-content"],
        &[
            "copyright",
            "reference",
            "date",
            "document-title",
            "section-title",
            "contact",
        ],
        false,
    ) {
        out.footer_content = list;
    }
    out.footer_rule = reader.choice(
        &["page.footer-rule"],
        &["none", "hairline"],
        &out.footer_rule,
    );
    out.paragraph_gap_lines = reader.number(
        &["page.paragraph-gap"],
        Some("lines"),
        Some(0.0),
        None,
        out.paragraph_gap_lines,
    );
    out
}

fn resolve_graphic(reader: &mut DesignReader<'_>) -> GraphicParams {
    let mut out = GraphicParams {
        look_ref: reader
            .reference(&["graphic.look"], "look", false)
            .map(|r| r.expr),
        ..GraphicParams::default()
    };
    out.number_format = reader.choice(
        &["graphic.number-format"],
        &["compact-si", "grouped", "plain", "scientific"],
        &out.number_format,
    );
    out
}

fn range_to_u32(range: [f64; 2]) -> Option<[u32; 2]> {
    let [lo, hi] = range;
    if lo >= 0.0 && lo.fract() == 0.0 && hi.fract() == 0.0 && hi <= u32::MAX as f64 {
        Some([lo as u32, hi as u32])
    } else {
        None
    }
}

fn resolve_outline(
    reader: &mut DesignReader<'_>,
    entries: &BTreeMap<String, EntryView>,
    less_far_fields: &BTreeSet<(String, String)>,
) -> OutlineParams {
    let mut spec = OutlineSpec::read(reader);
    if spec.entry.is_none() {
        return OutlineParams::default();
    }
    let unit_suppressed = less_far_fields.contains(&("outline".to_owned(), "unit".to_owned()));
    let raw_unit = entries
        .get("outline")
        .and_then(|ev| ev.value("unit"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let unit = if unit_suppressed {
        raw_unit.unwrap_or("suppressed").to_owned()
    } else {
        spec.unit.unwrap_or_else(|| "words".to_owned())
    };
    let words_unit = !unit_suppressed && unit == "words";

    if !words_unit {
        let size_reason = if unit_suppressed && raw_unit.is_none_or(|u| u == "words") {
            "outline.unit is not followed by this tool".to_owned()
        } else {
            format!("report.document measures outline.size only in \"words\", not {unit:?}")
        };
        let part_reason = if unit_suppressed && raw_unit.is_none_or(|u| u == "words") {
            "outline.unit is not followed by this tool".to_owned()
        } else {
            format!("report.document measures outline.part-size only in \"words\", not {unit:?}")
        };
        if spec.size.take().is_some() {
            reader.reject("outline", "size", size_reason);
        }
        if spec.parts.iter().any(|p| p.part_size.is_some()) {
            for p in &mut spec.parts {
                p.part_size = None;
            }
            reader.reject("outline", "part-size", part_reason);
        }
    }

    let size = spec.size.and_then(|r| {
        let converted = range_to_u32(r);
        if converted.is_none() {
            reader.reject("outline", "size", "word count must be a whole integer");
        }
        converted
    });

    let mut bad_part_size = false;
    let mut bad_transition = false;
    let mut parts = Vec::with_capacity(spec.parts.len());
    for part in spec.parts {
        let part_size = part.part_size.and_then(|r| {
            let converted = range_to_u32(r);
            if converted.is_none() {
                bad_part_size = true;
            }
            converted
        });
        let transition = part.transition.and_then(|tr| match tr {
            OpenChoice::Known(s) if matches!(s.as_str(), "direct" | "signpost" | "pause") => {
                Some(s)
            }
            _ => {
                bad_transition = true;
                None
            }
        });
        parts.push(OutlinePartGuidance {
            id: part.id,
            about: part.about,
            role: part.role,
            part_size,
            level: part.level,
            transition,
        });
    }
    if bad_part_size {
        for p in &mut parts {
            p.part_size = None;
        }
        reader.reject("outline", "part-size", "word count must be a whole integer");
    }
    if bad_transition {
        for p in &mut parts {
            p.transition = None;
        }
        reader.reject(
            "outline",
            "transition",
            "Markdown report chapters support direct, signpost, and pause transitions",
        );
    }

    OutlineParams { unit, size, parts }
}

/// Checks explicit suppression phrases (`no toc`, `without frontmatter`, `omit header`, ...)
/// while respecting negators (`do not omit header`, `instead of no header`).
fn has_suppression_phrase(lower: &str, phrase: &str) -> bool {
    let Some(pos) = find_phrase_pos(lower, phrase) else {
        return false;
    };
    let prefix = &lower[..pos];
    if prefix.contains("instead of ")
        || prefix.contains("rather than ")
        || (!phrase.starts_with("without ") && prefix.contains("without "))
    {
        return false;
    }
    if phrase.starts_with("no ") || phrase.starts_with("without ") {
        !["do not ", "don't ", "dont ", "never "]
            .iter()
            .any(|neg| prefix.contains(neg))
    } else {
        ![
            "do not ", "don't ", "dont ", "not ", "never ", "avoid ", "no ",
        ]
        .iter()
        .any(|neg| prefix.contains(neg))
    }
}

fn apply_report_person_words(
    reader: &mut DesignReader<'_>,
    notes: &[PersonNote],
    page: &mut PageParams,
    force_frontmatter: &mut Option<bool>,
    force_toc: &mut Option<bool>,
    verbatim_overrides: &mut Vec<String>,
) {
    let prev_header = page.header_place.clone();
    let prev_footer = page.footer_place.clone();
    let prev_notes = page.notes_placement.clone();

    for note in notes {
        for clause in note.text.split(['.', ';', ',', '\n', '\r']) {
            let lower = clause.trim().to_ascii_lowercase();
            if lower.is_empty() {
                continue;
            }
            if [
                "no toc",
                "without table of contents",
                "omit table of contents",
            ]
            .iter()
            .any(|p| has_suppression_phrase(&lower, p))
            {
                *force_toc = Some(false);
                verbatim_overrides.push("toc=false".to_owned());
            } else if [
                "include toc",
                "with table of contents",
                "show table of contents",
            ]
            .iter()
            .any(|p| has_affirmative_phrase(&lower, p))
            {
                *force_toc = Some(true);
                verbatim_overrides.push("toc=true".to_owned());
            }

            if ["no frontmatter", "without frontmatter"]
                .iter()
                .any(|p| has_suppression_phrase(&lower, p))
            {
                *force_frontmatter = Some(false);
                verbatim_overrides.push("frontmatter=false".to_owned());
            } else if ["with frontmatter", "include frontmatter"]
                .iter()
                .any(|p| has_affirmative_phrase(&lower, p))
            {
                *force_frontmatter = Some(true);
                verbatim_overrides.push("frontmatter=true".to_owned());
            }

            if ["no header", "omit header"]
                .iter()
                .any(|p| has_suppression_phrase(&lower, p))
            {
                page.header_place = "none".to_owned();
                verbatim_overrides.push("page.header-place=none".to_owned());
            }
            if ["no footer", "omit footer"]
                .iter()
                .any(|p| has_suppression_phrase(&lower, p))
            {
                page.footer_place = "none".to_owned();
                verbatim_overrides.push("page.footer-place=none".to_owned());
            }
        }
    }

    if let Some(placement) = last_affirmative(
        notes,
        &[
            ("use endnotes", "endnote"),
            ("endnotes instead", "endnote"),
            ("use footnotes", "footnote"),
            ("footnotes instead", "footnote"),
            ("use sidenotes", "sidenote"),
            ("sidenotes instead", "sidenote"),
        ],
    ) {
        page.notes_placement = placement.to_owned();
        verbatim_overrides.push(format!("page.notes-placement={placement}"));
    }

    if page.header_place != prev_header {
        reader.override_used_by_person("page", "header-place");
    }
    if page.header_place == "none" && prev_header != "none" {
        reader.override_used_by_person("page", "header-content");
        reader.override_used_by_person("page", "header-rule");
    }
    if page.footer_place != prev_footer {
        reader.override_used_by_person("page", "footer-place");
    }
    if page.footer_place == "none" && prev_footer != "none" {
        reader.override_used_by_person("page", "footer-content");
        reader.override_used_by_person("page", "footer-rule");
    }
    if page.notes_placement != prev_notes {
        reader.override_used_by_person("page", "notes-placement");
    }
}

/// Clears report-specific page defaults (such as `hairline` rules or `full-width` strips) when
/// a tool declares them in `uses.less_far`.
fn clear_less_far_page_defaults(less_far: &BTreeSet<(String, String)>, page: &mut PageParams) {
    for (cat, field) in less_far {
        if cat != "page" {
            continue;
        }
        match field.as_str() {
            "page-types" => page.page_types.clear(),
            "header-place" => page.header_place = "none".to_owned(),
            "header-content" => page.header_content.clear(),
            "header-rule" => page.header_rule = "none".to_owned(),
            "footer-place" => page.footer_place = "none".to_owned(),
            "footer-content" => page.footer_content.clear(),
            "footer-rule" => page.footer_rule = "none".to_owned(),
            _ => {}
        }
    }
}

fn followed_tone_fields() -> &'static BTreeSet<String> {
    static FIELDS: OnceLock<BTreeSet<String>> = OnceLock::new();
    FIELDS.get_or_init(|| {
        Uses::from_toml(crate::generator::USES_TOML)
            .expect("valid uses.toml")
            .category
            .get("tone")
            .map(|m| m.keys().cloned().collect())
            .unwrap_or_default()
    })
}

fn resolve_tone_via_cgs_tone(
    entries: &BTreeMap<String, EntryView>,
    order_language: Option<&str>,
    less_far_fields: &BTreeSet<(String, String)>,
    used_fields: &mut BTreeMap<String, Vec<String>>,
    not_followed: &mut Vec<MadeNotFollowed>,
) -> Tone {
    let Some(entry) = entries.get("tone") else {
        return Tone::default();
    };
    let allowed = followed_tone_fields();
    let mut read = Tone::read(
        entry
            .fields
            .iter()
            .filter(|f| {
                allowed.contains(f.id.as_str())
                    && !less_far_fields.contains(&("tone".to_owned(), f.id.clone()))
            })
            .map(|f| FieldInput {
                id: &f.id,
                value: f.value.as_ref(),
                example: f.example.as_ref().map(|ex| ExampleWordsRef {
                    id: &ex.id,
                    level: &ex.level,
                    note: &ex.note,
                }),
            }),
    );

    if let Some(ord_lang) = order_language
        && let Some(setting) = read.tone.language_tag.clone()
    {
        let overrides = match &setting {
            ToneSetting::Value(entry_lang) => !entry_lang.eq_ignore_ascii_case(ord_lang),
            ToneSetting::Example(_) => true,
        };
        if overrides {
            let raw_val = entry
                .fields
                .iter()
                .find(|f| f.id == "language-tag")
                .and_then(|f| f.value.clone())
                .unwrap_or_else(|| match &setting {
                    ToneSetting::Value(v) => json!(v),
                    ToneSetting::Example(ex) => json!(ex.id),
                });
            read.tone.language_tag = None;
            read.used_fields.retain(|f| f != "language-tag");
            not_followed.push(MadeNotFollowed {
                category: "tone".to_owned(),
                field: "language-tag".to_owned(),
                value: raw_val,
                reason: format!("order.language {ord_lang:?} overrides entry tone.language-tag"),
            });
        }
    }

    if let Some(ToneSetting::Value(HeadingCase::Custom(raw))) = read.tone.heading_case.clone() {
        let raw_val = entry
            .fields
            .iter()
            .find(|f| f.id == "heading-case")
            .and_then(|f| f.value.clone())
            .unwrap_or_else(|| json!(raw));
        read.tone.heading_case = None;
        read.used_fields.retain(|f| f != "heading-case");
        not_followed.push(MadeNotFollowed {
            category: "tone".to_owned(),
            field: "heading-case".to_owned(),
            value: raw_val,
            reason: format!("unsupported open heading-case value {raw:?}"),
        });
    }

    for nf in read.not_followed {
        not_followed.push(MadeNotFollowed {
            category: "tone".to_owned(),
            field: nf.field,
            value: nf.value,
            reason: nf.reason,
        });
    }
    if !read.used_fields.is_empty() {
        used_fields.insert("tone".to_owned(), read.used_fields);
    }
    read.tone
}
