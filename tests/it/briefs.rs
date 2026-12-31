use std::path::Path;

use cgs::Code;
use cgsr::brief::{KIND_REPORT, ReportBrief, schema_files, schema_for};
use serde_json::json;

#[test]
fn schema_file_matches_code() {
    for (name, expected) in schema_files() {
        let path = Path::new("schema").join(name);
        let actual = std::fs::read_to_string(&path).unwrap_or_else(|e| {
            panic!(
                "missing schema file {}: {e} (run `cgsr schema --write`)",
                path.display()
            )
        });
        assert_eq!(actual, expected, "stale schema {}", path.display());
    }
}

#[test]
fn schema_accepts_valid_brief_and_rejects_unknown_fields() {
    let schema_val = schema_for(KIND_REPORT).unwrap();
    let validator = jsonschema::validator_for(&schema_val).unwrap();
    let valid = json!({
        "title": "Deterministic reports",
        "summary": "Explain how cgsr joins chapters, figures, and table sheets.",
        "chapters": [
            {
                "id": "intro",
                "title": "Opening",
                "paragraphs": ["Short direct paragraph."]
            }
        ],
        "rights": {
            "holder": "House",
            "license": "CC-BY-4.0",
            "territories": ["001"],
            "audience": "general"
        }
    });
    assert!(validator.validate(&valid).is_ok());

    let mut bad = valid.clone();
    bad.as_object_mut()
        .unwrap()
        .insert("extraBogus".to_owned(), json!(true));
    assert!(validator.validate(&bad).is_err());
    let err = ReportBrief::from_map(bad.as_object().unwrap(), false).unwrap_err();
    assert_eq!(err.code, Code::Invalid);
}

#[test]
fn collects_all_validation_faults_at_once() {
    let bad = json!({
        "title": "   ",
        "summary": "",
        "reference": "  ",
        "chapters": [],
        "rights": {
            "holder": "",
            "license": "",
            "territories": [],
            "audience": ""
        }
    });
    let err = ReportBrief::from_map(bad.as_object().unwrap(), false).unwrap_err();
    assert_eq!(err.code, Code::Invalid);
    for expected in [
        "title:",
        "summary:",
        "reference:",
        "chapters:",
        "rights.holder:",
        "rights.license:",
        "rights.audience:",
        "rights.territories:",
    ] {
        assert!(
            err.reason.contains(expected),
            "expected fault {expected:?} in {:?}",
            err.reason
        );
    }
}

#[test]
fn rejects_double_hyphens_bad_alt_lang_reserved_part_roles_rough_share_and_column_types_mismatch() {
    let bad = json!({
        "title": "Fault matrix",
        "summary": "Collect every brief rule fault cleanly.",
        "outlinePart": {
            "role": "versions",
            "share": { "amount": "5.00", "currency": "USD" },
            "brief": { "topic": "x" }
        },
        "chapters": [
            {
                "id": "a--b",
                "title": "Broken",
                "level": 1,
                "textPart": {
                    "role": "Chart 1",
                    "share": { "amount": "10.00", "currency": "USD" },
                    "brief": { "topic": "y" }
                },
                "tables": [
                    {
                        "id": "t--1",
                        "headers": ["Metric", "Value"],
                        "rows": [["Uptime", "99"]],
                        "columnTypes": ["text"]
                    }
                ],
                "figures": [
                    {
                        "id": "f--1",
                        "caption": "Cap",
                        "graphicPart": {
                            "role": "latest",
                            "kind": "graphic.chart",
                            "brief": { "series": [] }
                        }
                    }
                ],
                "notes": [{ "id": "n--1", "text": "Note" }]
            }
        ],
        "alt": {
            "en_US": "Invalid underscore",
            "englishlong": "Primary tag too long"
        },
        "rights": {
            "holder": "House",
            "license": "CC-BY-4.0",
            "territories": ["001"],
            "audience": "general"
        }
    });
    let err = ReportBrief::from_map(bad.as_object().unwrap(), true).unwrap_err();
    assert_eq!(err.code, Code::Invalid);
    for expected in [
        "outlinePart.role",
        "outlinePart.share",
        "chapters[0].id",
        "chapters[0].level",
        "chapters[0].textPart.role",
        "chapters[0].textPart.share",
        "chapters[0].tables[0].id",
        "chapters[0].tables[0].columnTypes",
        "chapters[0].figures[0].id",
        "chapters[0].figures[0].graphicPart.role",
        "chapters[0].notes[0].id",
        "alt[\"en_US\"]",
        "alt[\"englishlong\"]",
    ] {
        assert!(
            err.reason.contains(expected),
            "expected fault {expected:?} in {:?}",
            err.reason
        );
    }
}

#[test]
fn rejects_invalid_graphic_markup_input_part_references() {
    let bad = json!({
        "title": "Markup inputPart faults",
        "summary": "Verify inputPart rejects unknown roles, markup chains, and non-markup targets.",
        "chapters": [
            {
                "id": "diagrams",
                "title": "Diagrams",
                "figures": [
                    {
                        "id": "base-diagram",
                        "caption": "Base diagram",
                        "graphicPart": {
                            "role": "fig-diagram",
                            "kind": "graphic.diagram",
                            "inputPart": "fig-other",
                            "brief": { "title": "Base", "nodes": [] }
                        }
                    },
                    {
                        "id": "other-markup",
                        "caption": "Other markup",
                        "graphicPart": {
                            "role": "fig-other",
                            "kind": "graphic.markup",
                            "inputPart": "fig-missing",
                            "brief": { "items": [] }
                        }
                    }
                ]
            }
        ],
        "rights": {
            "holder": "House",
            "license": "CC-BY-4.0",
            "territories": ["001"],
            "audience": "general"
        }
    });
    let err = ReportBrief::from_map(bad.as_object().unwrap(), true).unwrap_err();
    assert_eq!(err.code, Code::Invalid);
    assert_eq!(
        err.reason
            .matches("chapters[0].figures[0].graphicPart.inputPart")
            .count(),
        1,
        "expected non-duplicate inputPart fault: {}",
        err.reason
    );
    assert!(
        err.reason
            .contains("chapters[0].figures[1].graphicPart.inputPart"),
        "{}",
        err.reason
    );
}

#[test]
fn rejects_rough_order_finished_part_share_and_model_without_share() {
    let rough_bad = json!({
        "title": "Rough override share",
        "summary": "Rough orders must never allow spend even when part rough is false.",
        "outlinePart": {
            "role": "report-outline",
            "rough": false,
            "share": { "amount": "4.00", "currency": "USD" },
            "brief": { "topic": "x" }
        },
        "rights": {
            "holder": "House",
            "license": "CC-BY-4.0",
            "territories": ["001"],
            "audience": "general"
        }
    });
    let err_rough = ReportBrief::from_map(rough_bad.as_object().unwrap(), true).unwrap_err();
    assert_eq!(err_rough.code, Code::Invalid);
    assert!(
        err_rough.reason.contains("outlinePart.rough"),
        "{}",
        err_rough.reason
    );
    assert!(
        err_rough.reason.contains("outlinePart.share"),
        "{}",
        err_rough.reason
    );

    let model_no_share = json!({
        "title": "Model without share",
        "summary": "Model-named parts require explicit share.",
        "chapters": [
            {
                "id": "lead",
                "title": "Lead",
                "textPart": {
                    "role": "prose-lead",
                    "model": "gpt-5",
                    "brief": { "topic": "x" }
                }
            }
        ],
        "rights": {
            "holder": "House",
            "license": "CC-BY-4.0",
            "territories": ["001"],
            "audience": "general"
        }
    });
    let err_model = ReportBrief::from_map(model_no_share.as_object().unwrap(), false).unwrap_err();
    assert_eq!(err_model.code, Code::Invalid);
    assert!(
        err_model.reason.contains("chapters[0].textPart.share"),
        "{}",
        err_model.reason
    );
}
