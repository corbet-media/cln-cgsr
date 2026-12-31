use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use cgs::Result;
use cgs::kit::{Check, Finding, Generator, Made, Make};
use cgs::noun::{Declaration, Order};
use cgs::reason::ReasonCode;
use cgs::store::{OrderState, Store as _};
use cgsr::checks::all as all_checks;
use cgsr::generator::Report;
use serde_json::{Value, json};

use crate::common::{World, door_with_entries, load_bundle_door, make_order};

fn run_expect_abandoned_with_gen(
    generator: &dyn Generator,
    entries: BTreeMap<String, Value>,
    brief: Value,
    rough: bool,
    expected_code: ReasonCode,
    expected_check: &str,
) {
    let world = World::new("chk-fail");
    let door = load_bundle_door(&world.root, &door_with_entries(entries));
    let mut ord: Order = make_order(brief);
    ord.rough = rough;
    let out = cgs::kit::run(generator, &ord, &world.env(&ord, &door)).unwrap();
    assert_eq!(out.state, OrderState::Abandoned, "{out:#?}");
    assert!(
        out.reasons.iter().any(|r| r.code == expected_code),
        "expected {expected_code:?} failure in {:?}",
        out.reasons
    );
    let chain_file = std::fs::read_to_string(
        world
            .root
            .join("store/works")
            .join(out.work.as_deref().unwrap())
            .join("versions/1/chain.toml"),
    )
    .unwrap();
    assert!(
        chain_file.contains(expected_check),
        "expected {expected_check} in chain.toml:\n{chain_file}"
    );
}

fn minimal_brief() -> Value {
    json!({
        "title": "Check verification report",
        "summary": "Verify that code checks measure document.md bytes directly.",
        "chapters": [
            {
                "id": "ch-one",
                "title": "Chapter one",
                "paragraphs": [
                    "Short concrete paragraph with six words.",
                    "Second paragraph separated by configured spacing."
                ],
                "notes": [{ "id": "n1", "text": "Note text." }]
            }
        ],
        "rights": {
            "holder": "House",
            "license": "CC-BY-4.0",
            "territories": ["001"],
            "audience": "general"
        }
    })
}

/// Delegating wrapper over [`Report`] that replaces emitted `document.md` bytes (and optionally
/// `reportPlan.totalWords`) to prove checks measure `document.md` directly rather than trusting
/// `settings.reportPlan`.
struct ForgedMdReport {
    bytes: Vec<u8>,
    fake_total_words: Option<u32>,
}

impl Generator for ForgedMdReport {
    fn declaration(&self) -> Declaration {
        Report.declaration()
    }

    fn corrects_itself(&self) -> bool {
        Report.corrects_itself()
    }

    fn checks(&self) -> Vec<Box<dyn Check>> {
        Report.checks()
    }

    fn uses(&self) -> Result<Option<cgs::descriptions::Uses>> {
        Report.uses()
    }

    fn tools(&self) -> Result<Option<cgs::tools::ToolCatalog>> {
        Report.tools()
    }

    fn assemble(&self, make: &Make<'_>) -> Result<Made> {
        let mut made = Report.assemble(make)?;
        made.outputs[0].bytes = self.bytes.clone();
        if let Some(total) = self.fake_total_words
            && let Some(Value::Object(plan)) = made.settings.get_mut("reportPlan")
        {
            plan.insert("totalWords".to_owned(), json!(total));
        }
        Ok(made)
    }
}

struct CaptureCheck {
    inner: Box<dyn Check>,
    captured: Arc<Mutex<Option<Finding>>>,
}

impl Check for CaptureCheck {
    fn id(&self) -> &str {
        self.inner.id()
    }

    fn code(&self) -> ReasonCode {
        self.inner.code()
    }

    fn commit(&self) -> Option<String> {
        self.inner.commit()
    }

    fn run(&self, made: &Made, make: &Make<'_>) -> Finding {
        let f = self.inner.run(made, make);
        *self.captured.lock().unwrap() = Some(f.clone());
        f
    }
}

struct SpyBrandReport(Arc<Mutex<Option<Finding>>>);

impl Generator for SpyBrandReport {
    fn declaration(&self) -> Declaration {
        Report.declaration()
    }

    fn corrects_itself(&self) -> bool {
        Report.corrects_itself()
    }

    fn checks(&self) -> Vec<Box<dyn Check>> {
        all_checks()
            .into_iter()
            .map(|c| {
                if c.id() == "r.brand_text" {
                    Box::new(CaptureCheck {
                        inner: c,
                        captured: Arc::clone(&self.0),
                    }) as Box<dyn Check>
                } else {
                    c
                }
            })
            .collect()
    }

    fn assemble(&self, make: &Make<'_>) -> Result<Made> {
        Report.assemble(make)
    }

    fn uses(&self) -> Result<Option<cgs::descriptions::Uses>> {
        Report.uses()
    }

    fn tools(&self) -> Result<Option<cgs::tools::ToolCatalog>> {
        Report.tools()
    }
}

#[test]
fn real_cdsq_tone_checks_format_does_not_fail_kit_run() {
    let world = World::new("real-cdsq-tone");
    let cdsq_dir = world.root.join("cdsq");
    let checks_dir = cdsq_dir.join("checks");
    std::fs::create_dir_all(&checks_dir).unwrap();
    // Matches real cdsq/checks/tone.toml schema: model check has no `tool` (open = false),
    // unimplemented code check has `tool = ""` (open = true).
    std::fs::write(
        checks_dir.join("tone.toml"),
        r#"contract = 1
category = "tone"

[[check]]
field = "character"
who = "model"
how = "Does the voice hold its character?"
ask = "Does the prose hold the stated character?"
kept = "Matches character."

[[check]]
field = "heading-case"
who = "code"
tool = ""
how = "Check heading capitalization matches heading-case."
measure = "text.heading_case"
kept = "Headings match heading-case."

[[check]]
field = "language-tag"
who = "code"
tool = ""
how = "Check language tag matches prose language."
measure = "text.language"
kept = "Language matches language-tag."
"#,
    )
    .unwrap();

    let mut entries = BTreeMap::new();
    entries.insert(
        "tone".to_owned(),
        json!({
            "piece": "cdst",
            "commit": "9999999999999999999999999999999999999999",
            "digest": "sha256:0000000000000000000000000000000000000000000000000000000000000099",
            "asked": "house-prose",
            "resolved": "house-prose",
            "about": "House prose tone",
            "state": "agreed",
            "fields": [
                { "id": "character", "value": ["direct", "plain"] },
                { "id": "heading-case", "value": "sentence" },
                { "id": "language-tag", "value": "en" }
            ],
            "words": [],
            "examples": [],
            "references": {}
        }),
    );

    let door = load_bundle_door(&world.root, &door_with_entries(entries));
    let ord: Order = make_order(minimal_brief());
    let mut env = world.env(&ord, &door);
    env.cdsq = Some(cdsq_dir);
    let out = cgs::kit::run(&Report, &ord, &env).unwrap();
    assert_eq!(out.state, OrderState::Made, "{out:#?}");
    assert!(
        out.open_checks.iter().any(|c| c.category == "tone"),
        "expected open tone checks recorded by root: {:?}",
        out.open_checks
    );
}

#[test]
fn outline_size_check_measures_document_md_bytes_not_settings_totals() {
    let mut entries = BTreeMap::new();
    entries.insert(
        "outline".to_owned(),
        json!({
            "piece": "cdso",
            "commit": "8888888888888888888888888888888888888888",
            "digest": "sha256:0000000000000000000000000000000000000000000000000000000000000012",
            "asked": "long-report",
            "resolved": "long-report",
            "about": "Expects 100..200 words",
            "state": "agreed",
            "fields": [
                { "id": "unit", "value": "words" },
                { "id": "size", "value": [100, 200] }
            ],
            "words": [],
            "examples": [],
            "references": {}
        }),
    );
    // ~115 words, so the described length is kept and stays; then ForgedMdReport
    // replaces document.md with "# X\n\n## Chapter one\n\nHi\n" while falsely claiming 150
    // words in settings.reportPlan.totalWords, proving r.outline_size measures bytes directly.
    let long_para = "word ".repeat(110);
    let long_brief = json!({
        "title": "Check verification report",
        "summary": "Verify that code checks measure document.md bytes directly.",
        "chapters": [
            {
                "id": "ch-one",
                "title": "Chapter one",
                "paragraphs": [long_para.trim()]
            }
        ],
        "rights": {
            "holder": "House",
            "license": "CC-BY-4.0",
            "territories": ["001"],
            "audience": "general"
        }
    });
    let forged = ForgedMdReport {
        bytes: b"# X\n\n## Chapter one\n\nHi\n".to_vec(),
        fake_total_words: Some(150),
    };
    run_expect_abandoned_with_gen(
        &forged,
        entries,
        long_brief,
        false,
        ReasonCode::Size,
        "r.outline_size",
    );
}

#[test]
fn brand_text_is_unproven_when_both_header_and_footer_suppressed_and_fails_when_missing() {
    let mut entries = BTreeMap::new();
    entries.insert(
        "brand".to_owned(),
        json!({
            "piece": "cdsb",
            "commit": "2222222222222222222222222222222222222222",
            "digest": "sha256:0000000000000000000000000000000000000000000000000000000000000021",
            "asked": "house",
            "resolved": "house",
            "about": "House brand",
            "state": "agreed",
            "fields": [
                { "id": "display-name", "value": "Acme Analytical" },
                { "id": "slogan", "value": "Evidence only" },
                { "id": "short-name", "value": "ACME" }
            ],
            "words": [],
            "examples": [],
            "references": {}
        }),
    );
    entries.insert(
        "page".to_owned(),
        json!({
            "piece": "cdsp",
            "commit": "3333333333333333333333333333333333333333",
            "digest": "sha256:0000000000000000000000000000000000000000000000000000000000000022",
            "asked": "no-chrome",
            "resolved": "no-chrome",
            "about": "Header and footer disabled",
            "state": "agreed",
            "fields": [
                { "id": "header-place", "value": "none" },
                { "id": "footer-place", "value": "none" }
            ],
            "words": [],
            "examples": [],
            "references": {}
        }),
    );

    let captured = Arc::new(Mutex::new(None));
    let spy = SpyBrandReport(Arc::clone(&captured));
    let world = World::new("brand-unproven");
    let door = load_bundle_door(&world.root, &door_with_entries(entries.clone()));
    let ord = make_order(minimal_brief());
    let out = cgs::kit::run(&spy, &ord, &world.env(&ord, &door)).unwrap();
    assert_eq!(out.state, OrderState::Made);
    let finding = captured.lock().unwrap().take().unwrap();
    assert!(
        matches!(finding, Finding::Unproven { .. }),
        "expected Finding::Unproven when header-place=none and footer-place=none, got {finding:?}"
    );

    // Partial suppression: header-place="none" while brand only sets display-name must stay
    // Unproven rather than falsely returning Pass.
    entries.insert(
        "brand".to_owned(),
        json!({
            "piece": "cdsb",
            "commit": "2222222222222222222222222222222222222222",
            "digest": "sha256:0000000000000000000000000000000000000000000000000000000000000020",
            "asked": "header-only-brand",
            "resolved": "header-only-brand",
            "about": "Brand with display-name only",
            "state": "agreed",
            "fields": [
                { "id": "display-name", "value": "House" }
            ],
            "words": [],
            "examples": [],
            "references": {}
        }),
    );
    entries.insert(
        "page".to_owned(),
        json!({
            "piece": "cdsp",
            "commit": "3333333333333333333333333333333333333333",
            "digest": "sha256:0000000000000000000000000000000000000000000000000000000000000029",
            "asked": "no-header-footer-on",
            "resolved": "no-header-footer-on",
            "about": "Header suppressed while footer enabled",
            "state": "agreed",
            "fields": [
                { "id": "header-place", "value": "none" },
                { "id": "footer-place", "value": "full-width" }
            ],
            "words": [],
            "examples": [],
            "references": {}
        }),
    );
    let captured_partial = Arc::new(Mutex::new(None));
    let spy_partial = SpyBrandReport(Arc::clone(&captured_partial));
    let world_partial = World::new("brand-partial-unproven");
    let door_partial = load_bundle_door(&world_partial.root, &door_with_entries(entries.clone()));
    let ord_partial = make_order(minimal_brief());
    let out_partial = cgs::kit::run(
        &spy_partial,
        &ord_partial,
        &world_partial.env(&ord_partial, &door_partial),
    )
    .unwrap();
    assert_eq!(out_partial.state, OrderState::Made);
    let finding_partial = captured_partial.lock().unwrap().take().unwrap();
    assert!(
        matches!(finding_partial, Finding::Unproven { .. }),
        "expected Finding::Unproven when header-place=none suppresses only set brand field, got {finding_partial:?}"
    );

    // When header is enabled, omitting brand text from document.md fails r.brand_text.
    entries.insert(
        "page".to_owned(),
        json!({
            "piece": "cdsp",
            "commit": "3333333333333333333333333333333333333333",
            "digest": "sha256:0000000000000000000000000000000000000000000000000000000000000022",
            "asked": "with-header",
            "resolved": "with-header",
            "about": "Header enabled",
            "state": "agreed",
            "fields": [{ "id": "header-place", "value": "full-width" }],
            "words": [],
            "examples": [],
            "references": {}
        }),
    );
    let forged = ForgedMdReport {
        bytes: b"# Title\n\n## Chapter one\n\nBody without brand strip.\n".to_vec(),
        fake_total_words: None,
    };
    run_expect_abandoned_with_gen(
        &forged,
        entries,
        minimal_brief(),
        false,
        ReasonCode::TextWrong,
        "r.brand_text",
    );
}

#[test]
fn format_and_figures_alt_and_layout_reject_broken_markdown_directly() {
    let mut entries = BTreeMap::new();
    entries.insert(
        "page".to_owned(),
        json!({
            "piece": "cdsp",
            "commit": "3333333333333333333333333333333333333333",
            "digest": "sha256:0000000000000000000000000000000000000000000000000000000000000023",
            "asked": "strict-page",
            "resolved": "strict-page",
            "about": "Strict layout rules",
            "state": "agreed",
            "fields": [
                { "id": "header-place", "value": "full-width" },
                { "id": "header-rule", "value": "hairline" },
                { "id": "footer-place", "value": "full-width" },
                { "id": "footer-rule", "value": "hairline" },
                { "id": "notes-placement", "value": "none" },
                { "id": "paragraph-gap", "value": 2 }
            ],
            "words": [],
            "examples": [],
            "references": {}
        }),
    );
    entries.insert(
        "outline".to_owned(),
        json!({
            "piece": "cdso",
            "commit": "8888888888888888888888888888888888888888",
            "digest": "sha256:0000000000000000000000000000000000000000000000000000000000000024",
            "asked": "deep-level",
            "resolved": "deep-level",
            "about": "Level 2 chapters become h3",
            "state": "agreed",
            "fields": [],
            "parts": [
                {
                    "id": "ch-one",
                    "about": "Main",
                    "fields": [{ "id": "level", "value": 2 }]
                }
            ],
            "words": [],
            "examples": [],
            "references": {}
        }),
    );

    // 1. Finished order with rough:// URI and mismatched Markdown table columns -> r.format
    let bad_format = ForgedMdReport {
        bytes: concat!(
            "*RPT*\n\n---\n\n",
            "# Check verification report\n\n",
            "## Contents\n- [Chapter one](#chapter-one)\n\n",
            "### Chapter one\n\nPara 1\n\n\nPara 2\n\n",
            "![ok](rough://figure/fig1)\n\n",
            "| A | B |\n| --- | --- |\n| one-cell |\n\n",
            "---\n\n*footer*\n",
        )
        .as_bytes()
        .to_vec(),
        fake_total_words: None,
    };
    run_expect_abandoned_with_gen(
        &bad_format,
        entries.clone(),
        minimal_brief(),
        false,
        ReasonCode::Format,
        "r.format",
    );

    // 2. Empty image alt text -> r.figures_alt
    let bad_alt = ForgedMdReport {
        bytes: concat!(
            "*RPT*\n\n---\n\n",
            "# Check verification report\n\n",
            "## Contents\n- [Chapter one](#chapter-one)\n\n",
            "### Chapter one\n\nPara 1\n\n\nPara 2\n\n",
            "![](cgs://fig/v1/svg)\n\n",
            "---\n\n*footer*\n",
        )
        .as_bytes()
        .to_vec(),
        fake_total_words: None,
    };
    run_expect_abandoned_with_gen(
        &bad_alt,
        entries.clone(),
        minimal_brief(),
        false,
        ReasonCode::AltText,
        "r.figures_alt",
    );

    // 3. Missing header/footer rule, leaked notes with notes-placement="none", wrong gap,
    // and wrong heading '#' count -> r.layout.
    let bad_layout = ForgedMdReport {
        bytes: concat!(
            "# Check verification report\n\n",
            "## Contents\n- [Chapter one](#chapter-one)\n\n",
            "## Chapter one[^n1]\n\nPara 1\n\nPara 2\n\n",
            "[^n1]: Leaked footnote.\n",
        )
        .as_bytes()
        .to_vec(),
        fake_total_words: None,
    };
    run_expect_abandoned_with_gen(
        &bad_layout,
        entries,
        minimal_brief(),
        false,
        ReasonCode::OffStyle,
        "r.layout",
    );
}

#[test]
fn outline_size_excludes_trailing_brand_footer_and_code_captions_and_handles_nested_fences() {
    let mut entries = BTreeMap::new();
    entries.insert(
        "brand".to_owned(),
        json!({
            "piece": "cdsb",
            "commit": "2222222222222222222222222222222222222222",
            "digest": "sha256:0000000000000000000000000000000000000000000000000000000000000025",
            "asked": "house",
            "resolved": "house",
            "about": "House brand",
            "state": "agreed",
            "fields": [{ "id": "short-name", "value": "Harbor Labs Inc" }],
            "words": [],
            "examples": [],
            "references": {}
        }),
    );
    entries.insert(
        "outline".to_owned(),
        json!({
            "piece": "cdso",
            "commit": "8888888888888888888888888888888888888888",
            "digest": "sha256:0000000000000000000000000000000000000000000000000000000000000026",
            "asked": "tight-budget",
            "resolved": "tight-budget",
            "about": "Tight 7..10 word budget",
            "state": "agreed",
            "fields": [
                { "id": "unit", "value": "words" },
                { "id": "size", "value": [7, 10] }
            ],
            "parts": [
                {
                    "id": "ch-one",
                    "about": "Main",
                    "fields": [{ "id": "part-size", "value": [7, 10] }]
                }
            ],
            "words": [],
            "examples": [],
            "references": {}
        }),
    );

    // 2 heading words ("Chapter one") + 6 prose words = 8 words; brand footer (5+ words),
    // code-block caption (4 words), and nested triple-backtick code block must NOT push past 10.
    let brief = json!({
        "title": "Tight word budget check",
        "summary": "Verify trailing brand footer and code captions stay out of prose counts.",
        "reference": "RPT-FOOTER-CAP",
        "chapters": [
            {
                "id": "ch-one",
                "title": "Chapter one",
                "paragraphs": ["Exactly six measured prose words here."],
                "codeBlocks": [
                    {
                        "caption": "Four words in caption",
                        "language": "markdown",
                        "code": "```\nnested ![bad]() and eleven extra code words inside fence\n```"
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
    let world = World::new("footer-caption-count");
    let door = load_bundle_door(&world.root, &door_with_entries(entries));
    let ord = make_order(brief);
    let out = cgs::kit::run(&Report, &ord, &world.env(&ord, &door)).unwrap();
    assert_eq!(out.state, OrderState::Made, "{out:#?}");
    let md = std::fs::read_to_string(
        world
            .root
            .join("store/works")
            .join(out.work.as_deref().unwrap())
            .join("versions/1/document.md"),
    )
    .unwrap();
    assert!(
        md.contains("````markdown\n"),
        "expected 4-backtick fence:\n{md}"
    );
}

#[test]
fn upper_heading_case_appendix_counts_toward_outline_size() {
    let entries = BTreeMap::from([
        (
            "outline".to_owned(),
            json!({
                "piece": "cdso",
                "commit": "8888888888888888888888888888888888888888",
                "digest": "sha256:0000000000000000000000000000000000000000000000000000000000000090",
                "asked": "appendix-budget",
                "resolved": "appendix-budget",
                "about": "Expects 10..20 words across chapter and appendix",
                "state": "agreed",
                "fields": [
                    { "id": "unit", "value": "words" },
                    { "id": "size", "value": [10, 20] }
                ],
                "words": [],
                "examples": [],
                "references": {}
            }),
        ),
        (
            "tone".to_owned(),
            json!({
                "piece": "cdst",
                "commit": "9999999999999999999999999999999999999999",
                "digest": "sha256:0000000000000000000000000000000000000000000000000000000000000091",
                "asked": "upper-heads",
                "resolved": "upper-heads",
                "about": "Uppercase headings",
                "state": "agreed",
                "fields": [{ "id": "heading-case", "value": "upper" }],
                "words": [],
                "examples": [],
                "references": {}
            }),
        ),
    ]);

    // 8 chapter words ("Chapter one" + 6 prose words) + 5 appendix words = 13 words in [10, 20].
    let brief = json!({
        "title": "Appendix upper heading check",
        "summary": "Verify ## APPENDIX words count toward r.outline_size.",
        "chapters": [
            {
                "id": "ch-one",
                "title": "Chapter one",
                "paragraphs": ["Exactly six measured prose words here."]
            }
        ],
        "appendix": ["Snapshot methodology frozen at Q4."],
        "rights": {
            "holder": "House",
            "license": "CC-BY-4.0",
            "territories": ["001"],
            "audience": "general"
        }
    });

    let world = World::new("upper-appendix-size");
    let door = load_bundle_door(&world.root, &door_with_entries(entries));
    let ord = make_order(brief);
    let out = cgs::kit::run(&Report, &ord, &world.env(&ord, &door)).unwrap();
    assert_eq!(out.state, OrderState::Made, "{out:#?}");
}

#[test]
fn layout_rejects_leaked_footer_and_excess_gap_and_leaves_unexercised_gap_unproven() {
    let mut entries = BTreeMap::new();
    entries.insert(
        "page".to_owned(),
        json!({
            "piece": "cdsp",
            "commit": "3333333333333333333333333333333333333333",
            "digest": "sha256:0000000000000000000000000000000000000000000000000000000000000027",
            "asked": "single-gap-no-footer",
            "resolved": "single-gap-no-footer",
            "about": "No footer and paragraph-gap=1",
            "state": "agreed",
            "fields": [
                { "id": "header-place", "value": "none" },
                { "id": "footer-place", "value": "none" },
                { "id": "paragraph-gap", "value": 1 }
            ],
            "words": [],
            "examples": [],
            "references": {}
        }),
    );

    // 1. Leaked footer strip when footer-place = "none" fails r.layout.
    let leaked_footer = ForgedMdReport {
        bytes: concat!(
            "# Check verification report\n\n",
            "## Contents\n- [Chapter one](#chapter-one)\n\n",
            "## Chapter one\n\nPara 1\n\nPara 2\n\n",
            "---\n\n*© House · Leaked Footer*\n",
        )
        .as_bytes()
        .to_vec(),
        fake_total_words: None,
    };
    run_expect_abandoned_with_gen(
        &leaked_footer,
        entries.clone(),
        minimal_brief(),
        false,
        ReasonCode::OffStyle,
        "r.layout",
    );

    // 2. Excess 2 blank lines between paragraphs when paragraph-gap = 1 fails r.layout.
    let excess_gap = ForgedMdReport {
        bytes: concat!(
            "# Check verification report\n\n",
            "## Contents\n- [Chapter one](#chapter-one)\n\n",
            "## Chapter one\n\nPara 1\n\n\nPara 2\n",
        )
        .as_bytes()
        .to_vec(),
        fake_total_words: None,
    };
    run_expect_abandoned_with_gen(
        &excess_gap,
        entries.clone(),
        minimal_brief(),
        false,
        ReasonCode::OffStyle,
        "r.layout",
    );

    // 3. Single-paragraph report leaves paragraph-gap Unproven on r.layout.
    let single_para_brief = json!({
        "title": "Single para",
        "summary": "Only one paragraph in the chapter.",
        "chapters": [
            {
                "id": "ch-one",
                "title": "Chapter one",
                "paragraphs": ["Single paragraph only."]
            }
        ],
        "rights": {
            "holder": "House",
            "license": "CC-BY-4.0",
            "territories": ["001"],
            "audience": "general"
        }
    });
    let captured = Arc::new(Mutex::new(None));
    struct SpyLayoutReport(Arc<Mutex<Option<Finding>>>);
    impl Generator for SpyLayoutReport {
        fn declaration(&self) -> Declaration {
            Report.declaration()
        }
        fn corrects_itself(&self) -> bool {
            Report.corrects_itself()
        }
        fn checks(&self) -> Vec<Box<dyn Check>> {
            all_checks()
                .into_iter()
                .map(|c| {
                    if c.id() == "r.layout" {
                        Box::new(CaptureCheck {
                            inner: c,
                            captured: Arc::clone(&self.0),
                        }) as Box<dyn Check>
                    } else {
                        c
                    }
                })
                .collect()
        }
        fn assemble(&self, make: &Make<'_>) -> Result<Made> {
            Report.assemble(make)
        }
        fn uses(&self) -> Result<Option<cgs::descriptions::Uses>> {
            Report.uses()
        }
        fn tools(&self) -> Result<Option<cgs::tools::ToolCatalog>> {
            Report.tools()
        }
    }
    let spy = SpyLayoutReport(Arc::clone(&captured));
    let world = World::new("layout-unproven");
    let door = load_bundle_door(&world.root, &door_with_entries(entries));
    let ord = make_order(single_para_brief);
    let out = cgs::kit::run(&spy, &ord, &world.env(&ord, &door)).unwrap();
    assert_eq!(out.state, OrderState::Made);
    let finding = captured.lock().unwrap().take().unwrap();
    assert!(
        matches!(finding, Finding::Unproven { .. }),
        "expected r.layout Unproven when paragraph-gap is active with <2 paragraphs, got {finding:?}"
    );
}

#[test]
fn tone_checks_exercise_fail_unproven_frontmatter_lines_and_all_four_heading_cases() {
    let tone_entry = |fields: Value| {
        BTreeMap::from([(
            "tone".to_owned(),
            json!({
                "piece": "cdst",
                "commit": "6666666666666666666666666666666666666666",
                "digest": "sha256:0000000000000000000000000000000000000000000000000000000000000061",
                "asked": "tone-test",
                "resolved": "tone-test",
                "about": "Tone test",
                "state": "agreed",
                "fields": fields,
                "words": [],
                "examples": [],
                "references": {}
            }),
        )])
    };

    // 1. r.tone_language_tag fails on US spelling under en-GB and preserves exact frontmatter line
    // numbers in `place`.
    let en_gb = tone_entry(json!([{ "id": "language-tag", "value": "en-GB" }]));
    let bad_us_brief = json!({
        "title": "Latency report",
        "summary": "Brief summary.",
        "frontmatter": true,
        "chapters": [
            { "id": "c1", "title": "Color check", "paragraphs": ["Color calibration passed."] }
        ],
        "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
    });
    let world_lang = World::new("tone-lang-fail");
    let door_lang = load_bundle_door(&world_lang.root, &door_with_entries(en_gb.clone()));
    let ord_lang = make_order(bad_us_brief);
    let out_lang =
        cgs::kit::run(&Report, &ord_lang, &world_lang.env(&ord_lang, &door_lang)).unwrap();
    assert_eq!(out_lang.state, OrderState::Abandoned);
    let _lang_reason = out_lang
        .reasons
        .iter()
        .find(|r| r.code == ReasonCode::Language)
        .expect("expected Language fault");
    let chain_txt = std::fs::read_to_string(
        world_lang
            .root
            .join("store/works")
            .join(out_lang.work.as_deref().unwrap())
            .join("versions/1/chain.toml"),
    )
    .unwrap();
    assert!(chain_txt.contains("r.tone_language_tag"), "{chain_txt}");
    let ab_md_line = chain_txt
        .lines()
        .find_map(|l| {
            l.trim()
                .strip_prefix("place = \"line-")
                .and_then(|s| s.strip_suffix('"'))
                .and_then(|n| n.parse::<usize>().ok())
        })
        .expect("expected line-<n> place on language fault in chain.toml");
    assert!(
        ab_md_line > 5,
        "frontmatter padding must keep fault line below YAML fence, got {ab_md_line:?}"
    );

    // 2. order.language = "en-US" overrides tone.language-tag = "en-GB" and checks US spelling.
    let mut uk_under_us = make_order(json!({
        "title": "Latency report",
        "summary": "Brief summary.",
        "chapters": [
            { "id": "c1", "title": "Summary", "paragraphs": ["Colour calibration failed."] }
        ],
        "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
    }));
    uk_under_us.language = Some("en-US".to_owned());
    let out_us = cgs::kit::run(
        &Report,
        &uk_under_us,
        &world_lang.env(&uk_under_us, &door_lang),
    )
    .unwrap();
    assert_eq!(out_us.state, OrderState::Abandoned);
    assert!(
        out_us
            .reasons
            .iter()
            .any(|r| r.code == ReasonCode::Language)
    );

    // 3. r.tone_prefer_words fails when forged output keeps avoided word, and passes on real
    // Report while rewriting notes/captions and protecting inline code & link URLs.
    let pw_entries = tone_entry(json!([{ "id": "prefer-words", "value": ["utilize -> use"] }]));
    let forged_pw = ForgedMdReport {
        bytes: b"# Latency report\n\n## Overview\n\nWe utilize raw bytes.\n".to_vec(),
        fake_total_words: None,
    };
    run_expect_abandoned_with_gen(
        &forged_pw,
        pw_entries.clone(),
        minimal_brief(),
        false,
        ReasonCode::OffStyle,
        "r.tone_prefer_words",
    );

    let pw_ok_brief = json!({
        "title": "Utilize clean locks",
        "summary": "We utilize atomic renames.",
        "chapters": [
            {
                "id": "locks",
                "title": "Lock rules",
                "paragraphs": [
                    "Workers utilize locks, keep `utilize --flag`, and read [guide](https://example.org/utilize)."
                ],
                "codeBlocks": [
                    {
                        "language": "sh",
                        "caption": "How to utilize flock safely",
                        "code": "flock utilize.lock true"
                    }
                ],
                "notes": [
                    { "id": "n1", "text": "Operators utilize temporary paths." }
                ]
            }
        ],
        "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
    });
    let world_pw = World::new("tone-pw-ok");
    let door_pw = load_bundle_door(&world_pw.root, &door_with_entries(pw_entries));
    let ord_pw = make_order(pw_ok_brief);
    let out_pw = cgs::kit::run(&Report, &ord_pw, &world_pw.env(&ord_pw, &door_pw)).unwrap();
    assert_eq!(out_pw.state, OrderState::Made, "{:?}", out_pw.reasons);
    let info_pw = world_pw
        .store
        .info(
            out_pw.creations[0].creation,
            cgs::store::VersionQuery::Version(out_pw.creations[0].version),
        )
        .unwrap();
    let md_pw = String::from_utf8(
        world_pw
            .store
            .read_blob(&info_pw.outputs[0].descriptor.digest, 0, None)
            .unwrap(),
    )
    .unwrap();
    assert!(md_pw.contains("Workers use locks"), "{md_pw}");
    assert!(md_pw.contains("`utilize --flag`"), "{md_pw}");
    assert!(md_pw.contains("https://example.org/utilize"), "{md_pw}");
    assert!(md_pw.contains("*How to use flock safely*"), "{md_pw}");
    assert!(md_pw.contains("Operators use temporary paths."), "{md_pw}");

    // 4. All four heading-case modes pass end-to-end; mismatched forged heading fails; custom
    // value becomes Unproven.
    for (mode, title, ch_title, expected_h2) in [
        (
            "upper",
            "Systems to rely on",
            "Incident: the root cause",
            "## INCIDENT: THE ROOT CAUSE",
        ),
        (
            "title-ap",
            "Systems to rely on",
            "Incident: the root cause",
            "## Incident: The Root Cause",
        ),
        (
            "title-chicago",
            "Systems to rely on",
            "Incident: the root cause",
            "## Incident: The Root Cause",
        ),
        (
            "sentence",
            "storage latency audit",
            "Latency For storage",
            "## Latency for storage",
        ),
    ] {
        let entries = tone_entry(json!([{ "id": "heading-case", "value": mode }]));
        let w = World::new(&format!("hc-{mode}"));
        let d = load_bundle_door(&w.root, &door_with_entries(entries));
        let o = make_order(json!({
            "title": title,
            "summary": "Heading case check.",
            "chapters": [{ "id": "ch", "title": ch_title, "paragraphs": ["Plain prose."] }],
            "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
        }));
        let res = cgs::kit::run(&Report, &o, &w.env(&o, &d)).unwrap();
        assert_eq!(
            res.state,
            OrderState::Made,
            "heading-case={mode}: {:?}",
            res.reasons
        );
        let info = w
            .store
            .info(
                res.creations[0].creation,
                cgs::store::VersionQuery::Version(res.creations[0].version),
            )
            .unwrap();
        let md = String::from_utf8(
            w.store
                .read_blob(&info.outputs[0].descriptor.digest, 0, None)
                .unwrap(),
        )
        .unwrap();
        assert!(
            md.contains(expected_h2),
            "mode={mode}, expected {expected_h2:?} in:\n{md}"
        );
    }

    let hc_upper = tone_entry(json!([{ "id": "heading-case", "value": "upper" }]));
    let forged_hc = ForgedMdReport {
        bytes: b"# lower heading\n\n## lower chapter\n\nBody.\n".to_vec(),
        fake_total_words: None,
    };
    run_expect_abandoned_with_gen(
        &forged_hc,
        hc_upper,
        minimal_brief(),
        false,
        ReasonCode::Type,
        "r.tone_heading_case",
    );

    let custom_hc = tone_entry(json!([{ "id": "heading-case", "value": "kebab-only" }]));
    let w_cust = World::new("hc-custom");
    let d_cust = load_bundle_door(&w_cust.root, &door_with_entries(custom_hc));
    let o_cust = make_order(minimal_brief());
    let out_cust = cgs::kit::run(&Report, &o_cust, &w_cust.env(&o_cust, &d_cust)).unwrap();
    assert_eq!(out_cust.state, OrderState::Made);
    assert!(
        out_cust
            .unproven_checks
            .iter()
            .any(|u| u.check == "r.tone_heading_case" || u.check == "cdsq.tone.heading-case"),
        "expected unproven heading-case for custom value: {:?}",
        out_cust.unproven_checks
    );
}
