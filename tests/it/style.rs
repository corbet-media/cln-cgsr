use std::collections::{BTreeMap, BTreeSet};

use cgs::cal::convention::time::Instant;
use cgs::descriptions::Uses;
use cgs::door::Usual;
use cgs::noun::{PersonNote, PersonNoteKind};
use cgs::store::{OrderState, Store as _};
use cgsr::generator::{Report, USES_TOML};
use cgsr::style::{NEUTRAL_DESCRIPTION, ResolvedReportStyle};
use serde_json::{Value, json};

use crate::common::{
    World, door_with_entries, load_bundle_door, make_order, run_outcome_with_door, run_with_door,
};

fn brand_entry(name: &str, display_name: &str, polarity: &str) -> Value {
    json!({
        "piece": "cdsb",
        "commit": "2222222222222222222222222222222222222222",
        "digest": "sha256:0000000000000000000000000000000000000000000000000000000000000001",
        "asked": name,
        "resolved": name,
        "about": "House brand",
        "state": "agreed",
        "fields": [
            { "id": "character", "value": ["crisp", "factual"] },
            { "id": "polarity", "value": polarity },
            { "id": "mark-form", "value": "wordmark" },
            { "id": "clear-space", "value": 1.5 },
            { "id": "display-name", "value": display_name },
            { "id": "slogan", "value": "Built to trace" },
            { "id": "short-name", "value": "Harbor" }
        ],
        "words": [],
        "examples": [],
        "references": {}
    })
}

fn look_entry(name: &str, brand_ref: &str, polarity: &str) -> Value {
    json!({
        "piece": "cdsl",
        "commit": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        "digest": "sha256:0000000000000000000000000000000000000000000000000000000000000002",
        "asked": name,
        "resolved": name,
        "about": "Editorial look",
        "state": "agreed",
        "fields": [
            { "id": "brand", "value": brand_ref },
            { "id": "character", "value": ["calm", "analytical"] },
            { "id": "polarity", "value": polarity },
            { "id": "surface", "value": "#F8FAFC" },
            { "id": "type-base", "value": 16 }
        ],
        "words": [],
        "examples": [],
        "references": {}
    })
}

fn full_entries() -> BTreeMap<String, Value> {
    let mut m = BTreeMap::new();
    m.insert(
        "brand".to_owned(),
        brand_entry("house", "Harbor House", "light"),
    );
    let mut look = look_entry("editorial-light", "house", "light");
    look.as_object_mut().unwrap().insert(
        "references".to_owned(),
        json!({
            "brand/house": brand_entry("house", "Harbor House", "light"),
            "brand/alt-brand": brand_entry("alt-brand", "Northwind Lab", "dark")
        }),
    );
    m.insert("look".to_owned(), look);
    m.insert(
        "page".to_owned(),
        json!({
            "piece": "cdsp",
            "commit": "3333333333333333333333333333333333333333",
            "digest": "sha256:0000000000000000000000000000000000000000000000000000000000000003",
            "asked": "technical-report",
            "resolved": "technical-report",
            "about": "Analytical report page design",
            "state": "agreed",
            "fields": [
                { "id": "look", "value": "editorial-light" },
                { "id": "bleed", "value": 3 },
                { "id": "fold-marks", "value": "din-5008-a" },
                { "id": "columns", "value": 1 },
                { "id": "page-types", "value": ["title", "front-matter", "body", "appendix"] },
                { "id": "notes-placement", "value": "footnote" },
                { "id": "header-place", "value": "full-width" },
                { "id": "header-content", "value": ["document-title", "reference", "author", "date"] },
                { "id": "header-rule", "value": "hairline" },
                { "id": "footer-place", "value": "full-width" },
                { "id": "footer-content", "value": ["copyright", "reference", "date"] },
                { "id": "footer-rule", "value": "hairline" },
                { "id": "paragraph-gap", "value": 1 }
            ],
            "words": [],
            "examples": [],
            "references": {
                "look/editorial-light": look_entry("editorial-light", "house", "light"),
                "look/dark-slate": look_entry("dark-slate", "house", "dark")
            }
        }),
    );
    m.insert(
        "graphic".to_owned(),
        json!({
            "piece": "cdsg",
            "commit": "7777777777777777777777777777777777777777",
            "digest": "sha256:0000000000000000000000000000000000000000000000000000000000000007",
            "asked": "clean-chart",
            "resolved": "clean-chart",
            "about": "Clean chart and table policy",
            "state": "agreed",
            "fields": [
                { "id": "look", "value": "editorial-light" },
                { "id": "stroke-width", "value": 1.5 },
                { "id": "number-format", "value": "grouped" },
                { "id": "spines", "value": ["bottom", "left"] }
            ],
            "words": [],
            "examples": [],
            "references": {
                "look/editorial-light": look_entry("editorial-light", "house", "light"),
                "look/dark-slate": look_entry("dark-slate", "house", "dark")
            }
        }),
    );
    m.insert(
        "outline".to_owned(),
        json!({
            "piece": "cdso",
            "commit": "8888888888888888888888888888888888888888",
            "digest": "sha256:0000000000000000000000000000000000000000000000000000000000000008",
            "asked": "answer-first",
            "resolved": "answer-first",
            "about": "Answer-first report outline",
            "state": "agreed",
            "fields": [
                { "id": "aim", "value": "inform" },
                { "id": "unit", "value": "words" },
                { "id": "size", "value": [10, 220] }
            ],
            "parts": [
                {
                    "id": "finding-lead",
                    "about": "Main finding and metrics",
                    "fields": [
                        { "id": "role", "value": "claim" },
                        { "id": "part-size", "value": [5, 140] },
                        { "id": "level", "value": 2 },
                        { "id": "transition", "value": "direct" }
                    ]
                }
            ],
            "words": [],
            "examples": [],
            "references": {}
        }),
    );
    m.insert(
        "tone".to_owned(),
        json!({
            "piece": "cdst",
            "commit": "9999999999999999999999999999999999999999",
            "digest": "sha256:0000000000000000000000000000000000000000000000000000000000000009",
            "asked": "house-prose",
            "resolved": "house-prose",
            "about": "Direct analytical prose",
            "state": "agreed",
            "fields": [
                { "id": "formality", "value": "neutral" },
                { "id": "language-tag", "value": "en" },
                { "id": "rhyme", "value": "none" },
                { "id": "prefer-words", "value": ["utilize -> use"] },
                { "id": "heading-case", "value": "sentence" }
            ],
            "words": [],
            "examples": [],
            "references": {}
        }),
    );
    m
}

fn sample_brief() -> Value {
    json!({
        "title": "How we utilize telemetry checks",
        "subtitle": "Measuring outputs directly",
        "summary": "Show how every followed design field alters the Markdown output or checks.",
        "reference": "RPT-2026-STYLE",
        "author": "Ops Desk",
        "date": "2026-12-28",
        "contact": "reports@house.invalid",
        "tags": ["telemetry"],
        "chapters": [
            {
                "id": "lead",
                "title": "Direct measurement first",
                "paragraphs": [
                    "Code checks read the rendered Markdown bytes rather than trusting summaries.",
                    "A second paragraph ensures paragraph-gap spacing is directly visible."
                ],
                "tables": [
                    {
                        "id": "metrics",
                        "headers": ["Year", "Metric", "Count"],
                        "rows": [["2026", "Samples", "12500"]]
                    }
                ],
                "notes": [
                    { "id": "n1", "text": "Measured in bytes and word counts." }
                ]
            },
            {
                "id": "followup",
                "role": "claim",
                "title": "Keeping chapters clear",
                "paragraphs": [
                    "Clear headings and predictable notes let readers scan fast."
                ]
            }
        ],
        "appendix": ["Snapshot methodology frozen at Q4."],
        "rights": {
            "holder": "House",
            "license": "CC-BY-4.0",
            "territories": ["001"],
            "audience": "general"
        }
    })
}

fn set_field_in_entry(
    entries: &mut BTreeMap<String, Value>,
    cat: &str,
    field: &str,
    new_val: Value,
) {
    let entry = entries.get_mut(cat).unwrap().as_object_mut().unwrap();
    if let Some(refs) = entry.get_mut("references").and_then(Value::as_object_mut)
        && let Some(target) = new_val.as_str()
    {
        let matched = refs
            .keys()
            .find(|k| *k == target || k.ends_with(&format!("/{target}")))
            .cloned();
        if let Some(k) = matched {
            refs.retain(|rk, _| rk == &k);
        }
    }
    if let Some(fields) = entry.get_mut("fields").and_then(Value::as_array_mut)
        && let Some(item) = fields
            .iter_mut()
            .find(|f| f.get("id").and_then(Value::as_str) == Some(field))
    {
        item.as_object_mut()
            .unwrap()
            .insert("value".to_owned(), new_val);
        return;
    }
    if let Some(parts) = entry.get_mut("parts").and_then(Value::as_array_mut) {
        for part in parts {
            if let Some(pfields) = part.get_mut("fields").and_then(Value::as_array_mut)
                && let Some(item) = pfields
                    .iter_mut()
                    .find(|f| f.get("id").and_then(Value::as_str) == Some(field))
            {
                item.as_object_mut()
                    .unwrap()
                    .insert("value".to_owned(), new_val);
                return;
            }
        }
    }
    panic!("field {cat}.{field} not found in test fixture");
}

#[test]
fn uses_toml_validates_and_neutral_fallback_works() {
    let uses = Uses::from_toml(USES_TOML).expect("uses.toml must parse cleanly");
    assert_eq!(uses.contract, cgs::CONTRACT);
    for cat in ["brand", "look", "page", "graphic", "outline", "tone"] {
        assert!(uses.category.contains_key(cat), "missing category {cat}");
    }

    let world = World::new("neutral");
    let door = load_bundle_door(&world.root, &door_with_entries(BTreeMap::new()));
    let ord = make_order(sample_brief());
    let (plan, md) = run_with_door(&ord, &door);
    assert_eq!(
        plan["design"]["description"].as_str(),
        Some(NEUTRAL_DESCRIPTION)
    );
    assert!(md.contains("# How we utilize telemetry checks"));
}

#[test]
fn unfollowed_and_unknown_open_choice_fields_are_reported_never_dropped() {
    let mut entries = full_entries();
    set_field_in_entry(
        &mut entries,
        "page",
        "notes-placement",
        json!("margin-rail"),
    );
    set_field_in_entry(&mut entries, "page", "header-rule", json!("dotted"));
    set_field_in_entry(&mut entries, "tone", "heading-case", json!("camel"));
    set_field_in_entry(&mut entries, "outline", "unit", json!("pages"));

    let world = World::new("not-followed");
    let door = load_bundle_door(&world.root, &door_with_entries(entries));
    let ord = make_order(sample_brief());
    let outcome = cgs::kit::run(&Report, &ord, &world.env(&ord, &door)).unwrap();
    assert_eq!(outcome.state, OrderState::Made);

    let pairs: BTreeSet<(String, String)> = outcome
        .not_followed
        .iter()
        .map(|nf| (nf.category.clone(), nf.field.clone()))
        .collect();
    for expected in [
        ("brand", "mark-form"),
        ("brand", "clear-space"),
        ("look", "surface"),
        ("look", "type-base"),
        ("page", "bleed"),
        ("page", "fold-marks"),
        ("page", "columns"),
        ("page", "notes-placement"),
        ("page", "header-rule"),
        ("graphic", "spines"),
        ("graphic", "stroke-width"),
        ("outline", "aim"),
        ("outline", "size"),
        ("outline", "part-size"),
        ("tone", "formality"),
        ("tone", "rhyme"),
        ("tone", "heading-case"),
    ] {
        assert!(
            pairs.contains(&(expected.0.to_owned(), expected.1.to_owned())),
            "expected unfollowed field {expected:?} in {pairs:?}"
        );
    }
}

#[test]
fn every_single_followed_field_in_uses_toml_has_observable_effect() {
    let uses = Uses::from_toml(USES_TOML).unwrap();
    let world = World::new("all-27-fields");
    let base_entries = full_entries();
    let base_door = load_bundle_door(&world.root, &door_with_entries(base_entries.clone()));
    let (base_out, _base_plan, base_md) =
        run_outcome_with_door(&make_order(sample_brief()), &base_door);
    assert_eq!(base_out.state, OrderState::Made);

    // Every single entry tests mutating ONE field alone (with distracting override entries
    // removed only when testing fallback chains like brand.polarity / look.brand / page.look / graphic.look).
    let single_field_cases: Vec<(&str, &str, Vec<&str>, Value, bool)> = vec![
        (
            "brand",
            "polarity",
            vec!["look", "page", "graphic"],
            json!("dark"),
            false,
        ),
        ("brand", "display-name", vec![], json!("Acme Press"), false),
        (
            "brand",
            "slogan",
            vec![],
            json!("Words with evidence"),
            false,
        ),
        ("brand", "short-name", vec![], json!("ACME"), false),
        ("look", "brand", vec!["brand"], json!("alt-brand"), false),
        ("look", "polarity", vec![], json!("dark"), false),
        ("page", "look", vec!["look"], json!("dark-slate"), false),
        (
            "page",
            "page-types",
            vec![],
            json!(["title", "body"]),
            false,
        ),
        ("page", "notes-placement", vec![], json!("endnote"), false),
        ("page", "header-place", vec![], json!("none"), false),
        ("page", "header-content", vec![], json!(["author"]), false),
        ("page", "header-rule", vec![], json!("none"), false),
        ("page", "footer-place", vec![], json!("none"), false),
        (
            "page",
            "footer-content",
            vec![],
            json!(["date", "contact"]),
            false,
        ),
        ("page", "footer-rule", vec![], json!("none"), false),
        ("page", "paragraph-gap", vec![], json!(2), false),
        (
            "graphic",
            "look",
            vec!["look", "page"],
            json!("dark-slate"),
            false,
        ),
        (
            "graphic",
            "number-format",
            vec![],
            json!("compact-si"),
            false,
        ),
        ("outline", "unit", vec![], json!("pages"), false),
        ("outline", "size", vec![], json!([150, 220]), true),
        ("outline", "role", vec![], json!("other"), false),
        ("outline", "part-size", vec![], json!([120, 200]), true),
        ("outline", "level", vec![], json!(3), false),
        ("outline", "transition", vec![], json!("pause"), false),
        ("tone", "language-tag", vec![], json!("de"), false),
        (
            "tone",
            "prefer-words",
            vec![],
            json!(["telemetry -> metrics"]),
            false,
        ),
        ("tone", "heading-case", vec![], json!("upper"), false),
    ];

    let tested: BTreeSet<(&str, &str)> = single_field_cases
        .iter()
        .map(|(cat, field, ..)| (*cat, *field))
        .collect();
    for (cat, fields) in &uses.category {
        for field in fields.keys() {
            assert!(
                tested.contains(&(cat.as_str(), field.as_str())),
                "uses.toml field {cat}.{field} missing from single-field mutation test"
            );
        }
    }

    for (idx, (cat, field, omit_entries, new_val, expect_left_out)) in
        single_field_cases.into_iter().enumerate()
    {
        let mut baseline = base_entries.clone();
        for k in &omit_entries {
            baseline.remove(*k);
        }
        let mut mutated = baseline.clone();
        // Keep only the active target in `references` just as real `cds door` resolves it.
        if let Some(entry) = baseline.get_mut(cat).and_then(Value::as_object_mut)
            && let Some(active) = entry
                .get("fields")
                .and_then(Value::as_array)
                .and_then(|fs| {
                    fs.iter()
                        .find(|f| f.get("id").and_then(Value::as_str) == Some(field))
                })
                .and_then(|f| f.get("value"))
                .and_then(Value::as_str)
                .map(str::to_owned)
            && let Some(refs) = entry.get_mut("references").and_then(Value::as_object_mut)
            && let Some(k) = refs
                .keys()
                .find(|k| *k == &active || k.ends_with(&format!("/{active}")))
                .cloned()
        {
            refs.retain(|rk, _| rk == &k);
        }
        set_field_in_entry(&mut mutated, cat, field, new_val);

        let base_sub = world.root.join(format!("b-{idx}"));
        let mut_sub = world.root.join(format!("m-{idx}"));
        std::fs::create_dir_all(&base_sub).unwrap();
        std::fs::create_dir_all(&mut_sub).unwrap();

        let b_door = load_bundle_door(&base_sub, &door_with_entries(baseline));
        let m_door = load_bundle_door(&mut_sub, &door_with_entries(mutated));
        let ord_b = make_order(sample_brief());
        let ord_m = make_order(sample_brief());

        let (b_out, _b_plan, b_md) = run_outcome_with_door(&ord_b, &b_door);
        let (m_out, _m_plan, m_md) = run_outcome_with_door(&ord_m, &m_door);
        if expect_left_out {
            // A length the ordered text does not have never stops the report: it is told.
            assert!(
                m_out
                    .not_followed
                    .iter()
                    .any(|told| (told.category.as_str(), told.field.as_str()) == (cat, field)),
                "{cat}.{field} is told: {:?}",
                m_out.not_followed
            );
        } else {
            assert!(
                m_md != b_md || m_out.not_followed != b_out.not_followed,
                "single-field mutation {cat}.{field} had no observable effect on document.md or notFollowed!\n{base_md}"
            );
        }
    }
}

#[test]
fn person_verbatim_words_win_and_respect_negation() {
    let mut entries = full_entries();
    entries
        .get_mut("look")
        .unwrap()
        .as_object_mut()
        .unwrap()
        .insert(
            "words".to_owned(),
            json!([{ "level": "entry", "path": "words.md", "text": "Use dark background." }]),
        );

    let world = World::new("words-negation");
    let door = load_bundle_door(&world.root, &door_with_entries(entries));

    // Negated phrase in person words must NOT flip light to dark, while other person
    // instructions still override cds fields.
    let mut ord = make_order(sample_brief());
    ord.words = Some(
        "Do not use dark background. Omit header, no toc, no frontmatter, and use endnotes."
            .to_owned(),
    );
    let (plan, md) = run_with_door(&ord, &door);
    assert_eq!(plan["design"]["look"]["polarity"].as_str(), Some("light"));
    assert!(!md.starts_with("---\n"), "no frontmatter expected:\n{md}");
    assert!(!md.contains("## Contents"), "no TOC expected:\n{md}");
    assert!(md.contains("## Notes"), "endnotes expected:\n{md}");
    assert!(
        !md.contains("Harbor House"),
        "omit header should suppress header strip:\n{md}"
    );

    // Positive person words override entry light look.
    let mut ord_dark = make_order(sample_brief());
    ord_dark.words = Some("Use dark background.".to_owned());
    let (_plan2, md2) = run_with_door(&ord_dark, &door);
    assert!(
        md2.contains("polarity: \"dark\""),
        "expected dark polarity:\n{md2}"
    );

    // When cds look polarity is dark, person words asking for light mode override it back to light.
    let mut dark_entries = full_entries();
    set_field_in_entry(&mut dark_entries, "look", "polarity", json!("dark"));
    let neg_dir = world.root.join("neg");
    std::fs::create_dir_all(&neg_dir).unwrap();
    let dark_door = load_bundle_door(&neg_dir, &door_with_entries(dark_entries));
    let mut ord_neg = make_order(sample_brief());
    ord_neg.words = Some("Use light background; do not use dark background.".to_owned());
    let (plan_neg, md_neg) = run_with_door(&ord_neg, &dark_door);
    assert_eq!(
        plan_neg["design"]["look"]["polarity"].as_str(),
        Some("light")
    );
    assert!(
        md_neg.contains("polarity: \"light\""),
        "person words asking for light background must force polarity=light:\n{md_neg}"
    );
}

#[test]
fn mixed_supported_and_unsupported_outline_transitions_report_not_followed_without_conflict() {
    let mut entries = full_entries();
    entries.insert(
        "outline".to_owned(),
        json!({
            "piece": "cdso",
            "commit": "8888888888888888888888888888888888888888",
            "digest": "sha256:0000000000000000000000000000000000000000000000000000000000000088",
            "asked": "mixed-transitions",
            "resolved": "mixed-transitions",
            "about": "Mixed direct and preview transitions",
            "state": "agreed",
            "fields": [{ "id": "unit", "value": "words" }],
            "parts": [
                {
                    "id": "p1",
                    "about": "Lead",
                    "fields": [
                        { "id": "role", "value": "claim" },
                        { "id": "transition", "value": "pause" }
                    ]
                },
                {
                    "id": "p2",
                    "about": "Second",
                    "fields": [
                        { "id": "role", "value": "detail" },
                        { "id": "transition", "value": "preview" }
                    ]
                }
            ],
            "words": [],
            "examples": [],
            "references": {}
        }),
    );

    let world = World::new("mixed-transitions");
    let door = load_bundle_door(&world.root, &door_with_entries(entries));
    let ord = make_order(sample_brief());
    let outcome = cgs::kit::run(&Report, &ord, &world.env(&ord, &door)).unwrap();
    assert_eq!(outcome.state, OrderState::Made);
    assert!(
        outcome
            .not_followed
            .iter()
            .any(|nf| nf.category == "outline" && nf.field == "transition"),
        "expected outline.transition in notFollowed without used/notFollowed conflict: {:?}",
        outcome.not_followed
    );
    let at = outcome.creations[0];
    let info = world
        .store
        .info(at.creation, cgs::store::VersionQuery::Version(at.version))
        .unwrap();
    let md = String::from_utf8(
        world
            .store
            .read_blob(&info.outputs[0].descriptor.digest, 0, None)
            .unwrap(),
    )
    .unwrap();
    let between_chapters: Vec<&str> = md
        .lines()
        .skip_while(|l| !l.starts_with("## Direct measurement first"))
        .take_while(|l| !l.starts_with("## Keeping chapters clear"))
        .collect();
    assert!(
        !between_chapters.is_empty(),
        "expected chapter body between headings:\n{md}"
    );
    assert!(
        !between_chapters.iter().any(|l| l.trim() == "---"),
        "cleared outline.transition must not emit pause rule between chapters:\n{md}"
    );
}

#[test]
fn number_format_preserves_year_and_text_columns_while_formatting_metrics() {
    let entries = full_entries();
    let world = World::new("table-year");
    let door = load_bundle_door(&world.root, &door_with_entries(entries));
    let (_plan, md) = run_with_door(&make_order(sample_brief()), &door);
    assert!(
        md.contains("| 2026 | Samples | 12,500 |"),
        "expected Year column preserved and metric Count grouped:\n{md}"
    );

    // Also test explicit columnTypes overriding heuristic on generic headers.
    let mut explicit_brief = sample_brief();
    explicit_brief["chapters"][0]["tables"] = json!([
        {
            "id": "ids",
            "headers": ["Code", "Total"],
            "columnTypes": ["text", "number"],
            "rows": [["2026", "4000"]]
        }
    ]);
    let (_p2, md2) = run_with_door(&make_order(explicit_brief), &door);
    assert!(
        md2.contains("| 2026 | 4,000 |"),
        "expected columnTypes to keep '2026' ungrouped and format '4,000':\n{md2}"
    );
}

#[test]
fn resolved_report_style_applies_person_words_and_cgs_tone_examples() {
    let notes = vec![PersonNote {
        at: Instant::parse("2027-01-04T09:00:00Z").unwrap(),
        kind: PersonNoteKind::Order,
        text: "omit header".to_owned(),
        by: Some("person".to_owned()),
        decision: None,
        chosen: None,
    }];
    let style = ResolvedReportStyle::resolve(&BTreeMap::new(), &notes);
    assert_eq!(style.page.header_place, "none");
    assert!(style.tone_language_tag().is_none());

    // 1. Example override on cdst.prefer-words stays recorded and wins over set `"value"`.
    let mut entries = full_entries();
    let tone_fields = entries
        .get_mut("tone")
        .unwrap()
        .as_object_mut()
        .unwrap()
        .get_mut("fields")
        .unwrap()
        .as_array_mut()
        .unwrap();
    let pw = tone_fields
        .iter_mut()
        .find(|f| f.get("id").and_then(Value::as_str) == Some("prefer-words"))
        .unwrap()
        .as_object_mut()
        .unwrap();
    pw.insert("value".to_owned(), json!(["utilize -> use"]));
    pw.insert(
        "example".to_owned(),
        json!({
            "id": "ex-tone-01",
            "level": "entry",
            "note": "Prefer plain verbs from sample"
        }),
    );

    let world = World::new("tone-example");
    let door = load_bundle_door(&world.root, &door_with_entries(entries.clone()));
    let mut brief = sample_brief();
    brief["chapters"][0]["paragraphs"] = json!(["We utilize direct locks for the journal."]);
    let ord = make_order(brief);
    let outcome = cgs::kit::run(&Report, &ord, &world.env(&ord, &door)).unwrap();
    assert_eq!(outcome.state, OrderState::Made);
    let at = outcome.creations[0];
    let info = world
        .store
        .info(at.creation, cgs::store::VersionQuery::Version(at.version))
        .unwrap();
    let md = String::from_utf8(
        world
            .store
            .read_blob(&info.outputs[0].descriptor.digest, 0, None)
            .unwrap(),
    )
    .unwrap();
    assert!(
        md.contains("We utilize direct locks"),
        "expected example override on prefer-words to suppress value swap:\n{md}"
    );
    assert!(
        outcome
            .unproven_checks
            .iter()
            .any(|u| u.check == "r.tone_prefer_words" || u.check == "cdsq.tone.prefer-words"),
        "expected unproven prefer-words check when overridden by example, got: {:?}",
        outcome.unproven_checks
    );

    // 2. order.language overrides tone.language-tag, removing it from used_fields and recording
    // it in notFollowed (`docs/TONE.md` item 1).
    let mut ord_lang = make_order(json!({
        "title": "Latenzbericht",
        "summary": "Kurze Messung ueber alle vier Knoten.",
        "chapters": [
            {
                "id": "finding-lead",
                "title": "Latenz",
                "paragraphs": ["Alle vier Knoten arbeiten durchgehend ohne Paketverlust und halten konstante Laufzeiten ein."]
            }
        ],
        "rights": {
            "holder": "House",
            "license": "CC-BY-4.0",
            "territories": ["001"],
            "audience": "general"
        }
    }));
    ord_lang.language = Some("de".to_owned());
    let world_lang = World::new("tone-lang-override");
    let door_lang = load_bundle_door(&world_lang.root, &door_with_entries(entries));
    let out_lang =
        cgs::kit::run(&Report, &ord_lang, &world_lang.env(&ord_lang, &door_lang)).unwrap();
    assert_eq!(out_lang.state, OrderState::Made);
    let at_lang = out_lang.creations[0];
    let info_lang = world_lang
        .store
        .info(
            at_lang.creation,
            cgs::store::VersionQuery::Version(at_lang.version),
        )
        .unwrap();
    assert_eq!(info_lang.language.as_deref(), Some("de"));
    assert!(
        out_lang
            .not_followed
            .iter()
            .any(|nf| nf.category == "tone" && nf.field == "language-tag"),
        "expected tone.language-tag in notFollowed when overridden by order.language, got: {:?}",
        out_lang.not_followed
    );
    let chain = world_lang
        .store
        .chain_of(at_lang.creation, at_lang.version)
        .unwrap()
        .unwrap();
    assert!(
        !chain
            .design_entries
            .iter()
            .filter(|de| de.part == "tone")
            .flat_map(|de| de.fields_used.iter())
            .any(|f| f == "language-tag"),
        "expected overridden tone.language-tag removed from fields_used: {:?}",
        chain.design_entries
    );
}

#[test]
fn brand_polarity_substrate_is_not_followed_with_and_without_look() {
    let entries_with_look = full_entries();
    let mut sub_with_look = entries_with_look;
    set_field_in_entry(&mut sub_with_look, "brand", "polarity", json!("substrate"));

    let world = World::new("substrate-with-look");
    let door = load_bundle_door(&world.root, &door_with_entries(sub_with_look));
    let ord = make_order(sample_brief());
    let outcome = cgs::kit::run(&Report, &ord, &world.env(&ord, &door)).unwrap();
    assert_eq!(outcome.state, OrderState::Made);
    assert!(
        outcome
            .not_followed
            .iter()
            .any(|nf| nf.category == "brand" && nf.field == "polarity"),
        "brand.polarity=substrate with look must be in notFollowed, got: {:?}",
        outcome.not_followed
    );

    let mut sub_alone = BTreeMap::new();
    sub_alone.insert(
        "brand".to_owned(),
        brand_entry("house", "Harbor House", "substrate"),
    );
    let alone_dir = world.root.join("alone");
    std::fs::create_dir_all(&alone_dir).unwrap();
    let alone_door = load_bundle_door(&alone_dir, &door_with_entries(sub_alone));
    let ord2 = make_order(sample_brief());
    let outcome2 = cgs::kit::run(&Report, &ord2, &world.env(&ord2, &alone_door)).unwrap();
    assert_eq!(outcome2.state, OrderState::Made);
    assert!(
        outcome2
            .not_followed
            .iter()
            .any(|nf| nf.category == "brand" && nf.field == "polarity"),
        "brand.polarity=substrate alone must be in notFollowed, got: {:?}",
        outcome2.not_followed
    );
}

#[test]
fn brand_alone_and_overruled_brand_polarity_accounting() {
    // When brand stands alone with light polarity, all 4 brand fields in uses.toml are used.
    let mut brand_alone = BTreeMap::new();
    brand_alone.insert(
        "brand".to_owned(),
        brand_entry("house", "Harbor House", "light"),
    );
    let world = World::new("brand-alone");
    let door = load_bundle_door(&world.root, &door_with_entries(brand_alone));
    let ord = make_order(sample_brief());
    let outcome = cgs::kit::run(&Report, &ord, &world.env(&ord, &door)).unwrap();
    assert_eq!(outcome.state, OrderState::Made);
    let at = outcome.creations[0];
    let chain = world
        .store
        .chain_of(at.creation, at.version)
        .unwrap()
        .unwrap();
    let brand_used: BTreeSet<&str> = chain
        .design_entries
        .iter()
        .filter(|de| de.part == "brand")
        .flat_map(|de| de.fields_used.iter().map(String::as_str))
        .collect();
    for field in ["polarity", "display-name", "slogan", "short-name"] {
        assert!(
            brand_used.contains(field),
            "brand.{field} must be used when brand stands alone: {brand_used:?}"
        );
    }

    // When look sets light polarity and brand sets dark polarity, look overrules brand.polarity
    // and the reader records brand.polarity in notFollowed.
    let mut overruled = full_entries();
    set_field_in_entry(&mut overruled, "brand", "polarity", json!("dark"));
    let over_dir = world.root.join("overruled");
    std::fs::create_dir_all(&over_dir).unwrap();
    let over_door = load_bundle_door(&over_dir, &door_with_entries(overruled));
    let ord2 = make_order(sample_brief());
    let out2 = cgs::kit::run(&Report, &ord2, &world.env(&ord2, &over_door)).unwrap();
    assert_eq!(out2.state, OrderState::Made);
    assert!(
        out2.not_followed
            .iter()
            .any(|nf| nf.category == "brand" && nf.field == "polarity"),
        "overruled brand.polarity must be in notFollowed: {:?}",
        out2.not_followed
    );
}

#[test]
fn a_length_the_ordered_text_does_not_have_is_left_out_and_told() {
    let mut entries = full_entries();
    set_field_in_entry(&mut entries, "outline", "size", json!([250, 500]));

    let world = World::new("outline-size-250-500");
    let door = load_bundle_door(&world.root, &door_with_entries(entries));
    let ord = make_order(sample_brief());
    let (out, _plan, _md) = run_outcome_with_door(&ord, &door);
    assert_eq!(out.state, OrderState::Made, "{out:#?}");
    assert!(told(&out, "size").contains("outside outline.size [250, 500]"));
    // The length of the parts is kept, so it stays.
    assert_eq!(told(&out, "part-size"), "");
}

/// Why a field of the outline was not followed, or nothing.
fn told(out: &cgs::kit::Outcome, field: &str) -> String {
    let told = out.not_followed.iter();
    told.filter(|n| n.category == "outline" && n.field == field)
        .filter_map(|n| n.reason.clone())
        .collect()
}

#[test]
fn less_far_outline_unit_does_not_treat_pages_size_as_words() {
    use cgs::descriptions::EntryView;
    use cgs::door::{EntryState, ResolvedField, ResolvedPart};

    let entries = BTreeMap::from([(
        "outline".to_owned(),
        EntryView {
            category: "outline".to_owned(),
            piece: "cdso".to_owned(),
            commit: "8888888888888888888888888888888888888888".to_owned(),
            digest: "sha256:0000000000000000000000000000000000000000000000000000000000000008"
                .to_owned(),
            asked: "pages-outline".to_owned(),
            resolved: "pages-outline".to_owned(),
            about: "Pages unit outline".to_owned(),
            state: EntryState::Agreed,
            fallbacks: Vec::new(),
            fields: vec![
                ResolvedField {
                    id: "unit".to_owned(),
                    value: Some(json!("pages")),
                    unit: None,
                    category: None,
                    level: "entry".to_owned(),
                    about: String::new(),
                    value_about: None,
                    example: None,
                },
                ResolvedField {
                    id: "size".to_owned(),
                    value: Some(json!([2, 5])),
                    unit: None,
                    category: None,
                    level: "entry".to_owned(),
                    about: String::new(),
                    value_about: None,
                    example: None,
                },
            ],
            parts: vec![ResolvedPart {
                id: "lead".to_owned(),
                about: "Lead".to_owned(),
                level: "entry".to_owned(),
                fields: vec![ResolvedField {
                    id: "part-size".to_owned(),
                    value: Some(json!([1, 2])),
                    unit: None,
                    category: None,
                    level: "entry".to_owned(),
                    about: String::new(),
                    value_about: None,
                    example: None,
                }],
            }],
            words: Vec::new(),
            examples: Vec::new(),
            references: BTreeMap::new(),
        },
    )]);
    let lf = BTreeMap::from([("outline.unit".to_owned(), "ignores unit".to_owned())]);
    let style =
        ResolvedReportStyle::resolve_for_order(&entries, &[], None, Some(&lf), &Usual::default());

    assert_ne!(style.outline.unit, "words");
    assert!(
        style.outline.size.is_none(),
        "outline.size [2, 5] pages must not be treated as a 2..5 word budget"
    );
    assert!(
        style.outline.parts.iter().all(|p| p.part_size.is_none()),
        "outline.part-size must not be treated as a word budget when outline.unit is less_far"
    );
    assert!(
        style
            .not_followed
            .iter()
            .any(|nf| nf.category == "outline" && nf.field == "size"),
        "expected outline.size in not_followed: {:?}",
        style.not_followed
    );
}

#[test]
fn person_omit_header_moves_content_and_rule_and_respects_instead_of() {
    let entries = full_entries();
    let world = World::new("omit-header-fields");
    let door = load_bundle_door(&world.root, &door_with_entries(entries));

    let mut ord_omit = make_order(sample_brief());
    ord_omit.words = Some("Omit header.".to_owned());
    let out_omit = cgs::kit::run(&Report, &ord_omit, &world.env(&ord_omit, &door)).unwrap();
    assert_eq!(out_omit.state, OrderState::Made);
    let nf_page: BTreeSet<&str> = out_omit
        .not_followed
        .iter()
        .filter(|nf| nf.category == "page")
        .map(|nf| nf.field.as_str())
        .collect();
    for field in ["header-place", "header-content", "header-rule"] {
        assert!(
            nf_page.contains(field),
            "page.{field} must move to not_followed when header is omitted: {nf_page:?}"
        );
    }

    let mut ord_instead = make_order(sample_brief());
    ord_instead.words = Some("Keep title instead of no header.".to_owned());
    let (_plan, md) = run_with_door(&ord_instead, &door);
    assert!(
        md.contains("Harbor House"),
        "\"instead of no header\" must not suppress the header strip:\n{md}"
    );
}

#[test]
fn fenced_code_and_subheading_in_chapter_prose_match_outline_size() {
    let brief_for = || {
        json!({
            "title": "Fenced prose budget",
            "summary": "Verify pre-draw prose word count matches measure_markdown_words.",
            "chapters": [
                {
                    "id": "ch1",
                    "title": "Chapter one",
                    "paragraphs": [
                        "### Setup\n\n```rust\nlet x = 1;\nlet y = 2;\n```\n\nBody has five words here."
                    ]
                }
            ],
            "rights": {
                "holder": "House",
                "license": "CC-BY-4.0",
                "territories": ["001"],
                "audience": "general"
            }
        })
    };

    // 2 ("Chapter one") + 1 ("Setup") + 5 ("Body has five words here.") = 8 words;
    // fenced code lines must not inflate the count past [6, 12].
    let mut ok_entries = full_entries();
    set_field_in_entry(&mut ok_entries, "outline", "size", json!([6, 12]));
    set_field_in_entry(&mut ok_entries, "outline", "part-size", json!([6, 12]));
    let world = World::new("fenced-budget-ok");
    let ok_door = load_bundle_door(&world.root, &door_with_entries(ok_entries));
    let ord_ok = make_order(brief_for());
    let out_ok = cgs::kit::run(&Report, &ord_ok, &world.env(&ord_ok, &ok_door)).unwrap();
    assert_eq!(out_ok.state, OrderState::Made, "{out_ok:#?}");

    // With [15, 25] the same eight words are too few: the length is left out and told.
    let mut bad_entries = full_entries();
    set_field_in_entry(&mut bad_entries, "outline", "size", json!([15, 25]));
    set_field_in_entry(&mut bad_entries, "outline", "part-size", json!([1, 50]));
    let bad_dir = world.root.join("bad");
    std::fs::create_dir_all(&bad_dir).unwrap();
    let bad_door = load_bundle_door(&bad_dir, &door_with_entries(bad_entries));
    let ord_bad = make_order(brief_for());
    let out = cgs::kit::run(&Report, &ord_bad, &world.env(&ord_bad, &bad_door)).unwrap();
    assert_eq!(out.state, OrderState::Made, "{out:#?}");
    assert!(told(&out, "size").contains("word count 8 is outside"));
}

#[test]
fn signpost_transition_prefix_counts_toward_part_size() {
    let mut entries = full_entries();
    set_field_in_entry(&mut entries, "outline", "size", json!([5, 40]));
    set_field_in_entry(&mut entries, "outline", "part-size", json!([5, 10]));
    set_field_in_entry(&mut entries, "outline", "transition", json!("signpost"));

    let brief = json!({
        "title": "Signpost word budget",
        "summary": "Verify signpost numbering counts toward chapter part-size.",
        "chapters": [
            {
                "id": "intro",
                "title": "Lead",
                "paragraphs": ["Two words."]
            },
            {
                "id": "second",
                "role": "claim",
                "title": "Summary",
                "paragraphs": ["Three prose words."]
            }
        ],
        "rights": {
            "holder": "House",
            "license": "CC-BY-4.0",
            "territories": ["001"],
            "audience": "general"
        }
    });

    let world = World::new("signpost-part-size");
    let door = load_bundle_door(&world.root, &door_with_entries(entries));
    let ord = make_order(brief);
    let (out, _plan, md) = run_outcome_with_door(&ord, &door);
    assert_eq!(out.state, OrderState::Made);
    assert!(md.contains("## 2. Summary"), "{md}");
}

#[test]
fn a_german_report_writes_its_table_numbers_the_german_way() {
    let world = World::new("german-numbers");
    let door = load_bundle_door(&world.root, &door_with_entries(full_entries()));
    let mut brief = sample_brief();
    brief["chapters"][0]["tables"] = json!([{
        "id": "werte",
        "headers": ["Standort", "Pakete", "Laufzeit (ms)"],
        "rows": [["Basel", "1234567", "0.6"]]
    }]);
    let mut order = make_order(brief);
    order.language = Some("de".to_owned());
    let (_, md) = run_with_door(&order, &door);
    assert!(md.contains("| Basel | 1.234.567 | 0,6 |"), "{md}");
}
