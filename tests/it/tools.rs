//! Kitchen integration tests: tool catalog validation, plain numbers in build plans,
//! and dispatching an invented second tool (`alt-md`) beside `own`.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use cgs::cal::convention::agent::{Context, IdempotencyKey};
use cgs::cal::convention::envelope::{Actor, Cause};
use cgs::cal::convention::external::External;
use cgs::descriptions::Uses;
use cgs::door::FileDoor;
use cgs::kit::{self, Check, Generator, Made, Make};
use cgs::noun::{Declaration, Order, OrderId, PickBy};
use cgs::operation::{self, Chooser, PickDecision, PickRequest};
use cgs::store::{OrderState, Store as _, VersionQuery};
use cgs::tools::{LocalTools, ToolBuilt, ToolCatalog, ToolFacts};
use cgsr::brief::KIND_REPORT;
use cgsr::generator::{Report, TOOL_OWN_TOML, TOOLS_DEFAULT_TOML, USES_TOML};
use cgsr::plan::{ToolBuildPlan, ToolBuildResult};
use cgsr::render::render_build_plan;
use serde_json::{Map, json};

use crate::common::{World, door_with_entries, load_bundle_door, make_order};

const ALT_MD_TOML: &str = r#"
contract = 1
name = "alt-md"
version = "0.2.0"
license = "MIT"
state = "ready"
needs = []
kinds = ["report.document"]

[uses.further]
[uses.less_far]
"#;

#[test]
fn report_tools_catalog_on_disk_validates_cleanly() {
    let findings = ToolCatalog::validate_dir(Path::new("tools"), Some(&Report.declaration()));
    assert!(
        findings.is_empty(),
        "unexpected tools/ validation findings: {findings:#?}"
    );
}

#[test]
fn second_invented_tool_runs_and_plan_carries_plain_numbers() {
    struct MultiToolReport;
    impl Generator for MultiToolReport {
        fn declaration(&self) -> Declaration {
            Report.declaration()
        }
        fn corrects_itself(&self) -> bool {
            false
        }
        fn uses(&self) -> cgs::Result<Option<Uses>> {
            Uses::from_toml(USES_TOML).map(Some)
        }
        fn tools(&self) -> cgs::Result<Option<ToolCatalog>> {
            ToolCatalog::from_texts(
                TOOLS_DEFAULT_TOML,
                &[("own", TOOL_OWN_TOML), ("alt-md", ALT_MD_TOML)],
            )
            .map(Some)
        }
        fn mistakes(&self) -> cgs::Result<Option<String>> {
            Report.mistakes()
        }
        fn checks(&self) -> Vec<Box<dyn Check>> {
            Report.checks()
        }
        fn assemble(&self, make: &Make<'_>) -> cgs::Result<Made> {
            Report.assemble(make)
        }
    }

    fn render_via_own(
        plan_val: &serde_json::Value,
        dir: &Path,
        extra_note: Option<&str>,
    ) -> cgs::Result<ToolBuilt> {
        let mut plan: ToolBuildPlan = serde_json::from_value(plan_val.clone()).unwrap();
        if let Some(note) = extra_note {
            plan.report.appendix.push(note.to_owned());
            plan.report.include_appendix = true;
        }
        let (md, marks, body_words) = render_build_plan(&plan);
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join("document.md"), md.as_bytes()).unwrap();
        let mut settings = Map::new();
        if extra_note.is_some() {
            settings.insert("toolMarker".to_owned(), json!("alt-md-rendered"));
        }
        let res = ToolBuildResult {
            document_path: "document.md".to_owned(),
            marks,
            body_words,
            settings,
        };
        Ok(ToolBuilt {
            result: serde_json::to_value(res).unwrap(),
            out_dir: dir.to_path_buf(),
        })
    }

    let own_calls = Arc::new(AtomicUsize::new(0));
    let alt_calls = Arc::new(AtomicUsize::new(0));
    let seen_plain = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let own_ctr = Arc::clone(&own_calls);
    let alt_ctr = Arc::clone(&alt_calls);
    let seen_plain_clone = Arc::clone(&seen_plain);

    let port = LocalTools::new()
        .register(
            "own",
            Ok(ToolFacts {
                name: "own".to_owned(),
                version: "0.1.0".to_owned(),
                extra: Map::new(),
            }),
            move |plan_val, dir| {
                own_ctr.fetch_add(1, Ordering::SeqCst);
                render_via_own(plan_val, dir, None)
            },
        )
        .register(
            "alt-md",
            Ok(ToolFacts {
                name: "alt-md".to_owned(),
                version: "0.2.0".to_owned(),
                extra: Map::new(),
            }),
            move |plan_val, dir| {
                alt_ctr.fetch_add(1, Ordering::SeqCst);
                let plan: ToolBuildPlan = serde_json::from_value(plan_val.clone()).unwrap();
                for r in &plan.report.chapters[0].tables[0].rows {
                    seen_plain_clone.lock().unwrap().extend(r.iter().cloned());
                }
                render_via_own(plan_val, dir, Some("Alternative tool marker note."))
            },
        );

    let world = World::new("second-r-tool");
    let door: FileDoor = load_bundle_door(&world.root, &door_with_entries(BTreeMap::new()));

    // 1. Explicit `order.tool = "alt-md"` runs through src/generator.rs and receives plain numbers.
    let mut ord: Order = make_order(json!({
        "title": "Plain numbers to tool",
        "summary": "Tool plans carry plain numbers like 28800 and 31881.6 before rendering.",
        "chapters": [
            {
                "id": "metrics",
                "title": "Plain metric counts",
                "paragraphs": ["Verifies unformatted values arrive at tools."],
                "tables": [
                    {
                        "id": "plain-tbl",
                        "headers": ["Metric", "Value"],
                        "rows": [["Seconds", "28800"], ["Energy", "31881.6"]]
                    }
                ]
            }
        ],
        "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
    }));
    ord.tool = Some("alt-md".to_owned());
    ord.work = Some("alt-report".to_owned());
    let mut env = world.env(&ord, &door);
    env.tools = Some(&port);
    let out = kit::run(&MultiToolReport, &ord, &env).unwrap();
    assert_eq!(out.state, OrderState::Made, "{:?}", out.reasons);
    assert_eq!(own_calls.load(Ordering::SeqCst), 0);
    assert_eq!(alt_calls.load(Ordering::SeqCst), 1);
    assert_eq!(out.tool.as_ref().unwrap().name, "alt-md");

    {
        let captured = seen_plain.lock().unwrap();
        assert!(captured.contains(&"28800".to_owned()), "{captured:?}");
        assert!(captured.contains(&"31881.6".to_owned()), "{captured:?}");
        assert!(!captured.contains(&"28,800".to_owned()), "{captured:?}");
    }

    let info = world
        .store
        .info(out.creations[0].creation, VersionQuery::Latest)
        .unwrap();
    let md = String::from_utf8(
        world
            .store
            .read_blob(&info.outputs[0].descriptor.digest, 0, None)
            .unwrap(),
    )
    .unwrap();
    assert!(md.contains("| Seconds | 28,800 |"), "{md}");
    assert!(md.contains("| Energy | 31,881.6 |"), "{md}");

    let chain_text = std::fs::read_to_string(
        world
            .root
            .join("store/works/alt-report/versions/1/chain.toml"),
    )
    .unwrap();
    assert!(chain_text.contains("name = \"alt-md\""), "{chain_text}");
    assert!(
        chain_text.contains("toolMarker = \"alt-md-rendered\""),
        "{chain_text}"
    );

    // 2. Side-by-side comparison (`tools = ["own", "alt-md"]`, `candidates = 2`) with person pick.
    let mut ord_cmp: Order = serde_json::from_value(json!({
        "contract": 1,
        "order": OrderId::mint().unwrap(),
        "kind": KIND_REPORT,
        "work": "compare-r-tools",
        "candidates": 2,
        "tools": ["own", "alt-md"],
        "pick": "person",
        "brief": {
            "title": "Compare report tools",
            "summary": "Compares own against alt-md side by side.",
            "chapters": [
                {
                    "id": "lead",
                    "title": "Finding",
                    "paragraphs": ["Side by side body."],
                    "tables": [
                        {
                            "id": "m",
                            "headers": ["K", "V"],
                            "rows": [["Count", "1200"]]
                        }
                    ]
                }
            ],
            "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
        },
        "requestedAt": "2027-01-04T09:00:00.000Z[UTC]"
    }))
    .unwrap();
    ord_cmp.pick = Some(PickBy::Person);
    let mut env_cmp = world.env(&ord_cmp, &door);
    env_cmp.tools = Some(&port);
    let out_cmp = kit::run(&MultiToolReport, &ord_cmp, &env_cmp).unwrap();
    assert_eq!(
        out_cmp.state,
        OrderState::NeedsChoice,
        "{:?}",
        out_cmp.reasons
    );
    assert_eq!(own_calls.load(Ordering::SeqCst), 1);
    assert_eq!(alt_calls.load(Ordering::SeqCst), 2);
    assert!(out_cmp.tool.is_none());

    let offer = operation::offer(&world.store, "compare-r-tools").unwrap();
    assert_eq!(offer.candidates.len(), 2);
    assert_ne!(
        offer.candidates[0].file.as_ref().unwrap().digest,
        offer.candidates[1].file.as_ref().unwrap().digest
    );
    let picked = operation::pick(
        &world.store,
        &world.sink,
        &Context {
            actor: Actor::rule("cgs.r.test"),
            cause: Cause::Outside(External::new("test", "pick", "compare-r-tools").unwrap()),
            run: None,
            key: IdempotencyKey::new("test/pick/compare-r-tools").unwrap(),
        },
        &PickRequest {
            target: "compare-r-tools".to_owned(),
            chooser: Chooser::Person("Ada".to_owned()),
            decision: PickDecision::Choose("b".to_owned()),
            note: Some("picked candidate b".to_owned()),
        },
    )
    .unwrap();
    assert_eq!(picked.state, OrderState::Made);
    assert!(matches!(
        picked.tool.as_ref().map(|t| t.name.as_str()),
        Some("own" | "alt-md")
    ));
}

#[test]
fn cgsr_own_refuses_symlinks_parent_dirs_and_contract_mismatch() {
    let world = World::new("own-symlinks");
    let bin = env!("CARGO_BIN_EXE_cgsr-own");

    let ord = make_order(json!({
        "title": "Clean Plan",
        "summary": "Valid plan for cgsr-own path checks.",
        "chapters": [
            { "id": "lead", "title": "Lead", "paragraphs": ["Plain body."] }
        ],
        "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
    }));
    let (plan_json, _) = crate::common::run_with_door(
        &ord,
        &FileDoor::new(Path::new("tests/it/fixtures/door.json").to_path_buf()),
    );
    let build_plan_val = json!({
        "contract": cgs::CONTRACT,
        "report": plan_json,
        "options": {
            "polarity": "light",
            "notesPlacement": "footnote",
            "headerRule": "hairline",
            "footerRule": "hairline",
            "paragraphGapLines": 1.0,
            "numberFormat": "grouped",
            "headingCase": null
        }
    });

    let outside_dir = world.root.join("outside");
    let work_dir = world.root.join("work");
    std::fs::create_dir_all(&outside_dir).unwrap();
    std::fs::create_dir_all(&work_dir).unwrap();
    let real_plan = outside_dir.join("plan.json");
    std::fs::write(
        &real_plan,
        serde_json::to_vec_pretty(&build_plan_val).unwrap(),
    )
    .unwrap();

    // Baseline: real_plan succeeds and emits document.md before testing each negative case.
    let baseline_out = work_dir.join("out-ok");
    let res_ok = std::process::Command::new(bin)
        .args(["build", "--plan"])
        .arg(&real_plan)
        .arg("--out")
        .arg(&baseline_out)
        .output()
        .unwrap();
    assert!(
        res_ok.status.success(),
        "baseline cgsr-own build failed: {}",
        String::from_utf8_lossy(&res_ok.stderr)
    );
    assert!(baseline_out.join("document.md").is_file());

    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;

        let link_plan = work_dir.join("link-plan.json");
        symlink(&real_plan, &link_plan).unwrap();
        let out_ok = work_dir.join("out-1");
        std::fs::create_dir_all(&out_ok).unwrap();
        let res = std::process::Command::new(bin)
            .args(["build", "--plan"])
            .arg(&link_plan)
            .arg("--out")
            .arg(&out_ok)
            .output()
            .unwrap();
        assert!(!res.status.success(), "expected symlinked --plan refusal");
        assert!(
            String::from_utf8_lossy(&res.stderr).contains("symbolic link"),
            "{}",
            String::from_utf8_lossy(&res.stderr)
        );

        let link_parent = work_dir.join("link-parent");
        symlink(&outside_dir, &link_parent).unwrap();
        let out_ok2 = work_dir.join("out-2");
        std::fs::create_dir_all(&out_ok2).unwrap();
        let res_p = std::process::Command::new(bin)
            .args(["build", "--plan"])
            .arg(link_parent.join("plan.json"))
            .arg("--out")
            .arg(&out_ok2)
            .output()
            .unwrap();
        assert!(
            !res_p.status.success(),
            "expected symlinked --plan ancestor refusal"
        );
        assert!(
            String::from_utf8_lossy(&res_p.stderr).contains("symbolic link"),
            "{}",
            String::from_utf8_lossy(&res_p.stderr)
        );

        let nested_outside = outside_dir.join("existing-out");
        std::fs::create_dir_all(&nested_outside).unwrap();
        let res_out_anc = std::process::Command::new(bin)
            .args(["build", "--plan"])
            .arg(&real_plan)
            .arg("--out")
            .arg(link_parent.join("existing-out"))
            .output()
            .unwrap();
        assert!(
            !res_out_anc.status.success(),
            "expected symlinked --out ancestor refusal"
        );
        assert!(
            String::from_utf8_lossy(&res_out_anc.stderr).contains("symbolic link"),
            "{}",
            String::from_utf8_lossy(&res_out_anc.stderr)
        );
        assert!(
            !nested_outside.join("document.md").exists(),
            "must not write document.md outside via symlinked ancestor"
        );

        let out_leaf_link = work_dir.join("out-leaf-link");
        symlink(&nested_outside, &out_leaf_link).unwrap();
        let res_out_leaf = std::process::Command::new(bin)
            .args(["build", "--plan"])
            .arg(&real_plan)
            .arg("--out")
            .arg(&out_leaf_link)
            .output()
            .unwrap();
        assert!(
            !res_out_leaf.status.success(),
            "expected symlinked --out leaf refusal"
        );
        assert!(
            String::from_utf8_lossy(&res_out_leaf.stderr).contains("symbolic link"),
            "{}",
            String::from_utf8_lossy(&res_out_leaf.stderr)
        );

        let out_doc_link_dir = work_dir.join("out-doc-link");
        std::fs::create_dir_all(&out_doc_link_dir).unwrap();
        symlink(
            outside_dir.join("target.md"),
            out_doc_link_dir.join("document.md"),
        )
        .unwrap();
        let res_doc = std::process::Command::new(bin)
            .args(["build", "--plan"])
            .arg(&real_plan)
            .arg("--out")
            .arg(&out_doc_link_dir)
            .output()
            .unwrap();
        assert!(
            !res_doc.status.success(),
            "expected symlinked out/document.md refusal"
        );
        assert!(
            String::from_utf8_lossy(&res_doc.stderr).contains("symbolic link"),
            "{}",
            String::from_utf8_lossy(&res_doc.stderr)
        );
    }

    let dotdot_plan = work_dir.join("../outside/plan.json");
    let out_dotdot = work_dir.join("out-dd");
    std::fs::create_dir_all(&out_dotdot).unwrap();
    let res_dd = std::process::Command::new(bin)
        .args(["build", "--plan"])
        .arg(&dotdot_plan)
        .arg("--out")
        .arg(&out_dotdot)
        .output()
        .unwrap();
    assert!(!res_dd.status.success(), "expected '..' in --plan refusal");
    assert!(
        String::from_utf8_lossy(&res_dd.stderr).contains("'..'"),
        "{}",
        String::from_utf8_lossy(&res_dd.stderr)
    );

    let mut bad_contract = build_plan_val;
    bad_contract["contract"] = json!(99);
    let bad_plan = work_dir.join("bad-contract.json");
    std::fs::write(&bad_plan, serde_json::to_vec_pretty(&bad_contract).unwrap()).unwrap();
    let out_bad_c = work_dir.join("out-bad-c");
    std::fs::create_dir_all(&out_bad_c).unwrap();
    let res_bc = std::process::Command::new(bin)
        .args(["build", "--plan"])
        .arg(&bad_plan)
        .arg("--out")
        .arg(&out_bad_c)
        .output()
        .unwrap();
    assert!(!res_bc.status.success(), "expected bad contract refusal");
    assert!(
        String::from_utf8_lossy(&res_bc.stderr).contains("unsupported build plan contract"),
        "{}",
        String::from_utf8_lossy(&res_bc.stderr)
    );
}

#[test]
fn second_tool_declaring_uses_less_far_clears_style_and_keeps_checks_unproven() {
    const LESS_FAR_TOOL_TOML: &str = r#"
contract = 1
name = "plain-md"
version = "0.1.0"
license = "MIT"
state = "ready"
needs = []
kinds = ["report.document"]

[uses.further]

[uses.less_far]
"page.header-rule" = "omits hairline header rules"
"page.paragraph-gap" = "keeps arbitrary spacing between paragraphs"
"page.notes-placement" = "emits endnotes instead of footnotes"
"outline.level" = "renders flat chapter headings ignoring nested level"
"tone.heading-case" = "keeps brief heading casing unchanged"
"#;

    const DEFAULT_LESS_FAR_TOML: &str = r#"
contract = 1

[kind."report.document"]
tool = "plain-md"
reason = "test tool omitting header rules and heading case"
"#;

    struct LessFarReport;
    impl Generator for LessFarReport {
        fn declaration(&self) -> Declaration {
            Report.declaration()
        }
        fn corrects_itself(&self) -> bool {
            false
        }
        fn uses(&self) -> cgs::Result<Option<Uses>> {
            Uses::from_toml(USES_TOML).map(Some)
        }
        fn tools(&self) -> cgs::Result<Option<ToolCatalog>> {
            ToolCatalog::from_texts(DEFAULT_LESS_FAR_TOML, &[("plain-md", LESS_FAR_TOOL_TOML)])
                .map(Some)
        }
        fn checks(&self) -> Vec<Box<dyn Check>> {
            cgsr::checks::all()
        }
        fn assemble(&self, make: &Make<'_>) -> cgs::Result<Made> {
            Report.assemble(make)
        }
    }

    let entries = BTreeMap::from([
        (
            "brand".to_owned(),
            json!({
                "piece": "cdsb",
                "commit": "1111111111111111111111111111111111111111",
                "digest": "sha256:0000000000000000000000000000000000000000000000000000000000000101",
                "asked": "house",
                "resolved": "house",
                "about": "House brand",
                "state": "agreed",
                "fields": [
                    { "id": "display-name", "value": "House" }
                ],
                "words": [],
                "examples": [],
                "references": {}
            }),
        ),
        (
            "page".to_owned(),
            json!({
                "piece": "cdsp",
                "commit": "3333333333333333333333333333333333333333",
                "digest": "sha256:0000000000000000000000000000000000000000000000000000000000000102",
                "asked": "hairline-header",
                "resolved": "hairline-header",
                "about": "Page layout with hairline header rule",
                "state": "agreed",
                "fields": [
                    { "id": "header-place", "value": "full-width" },
                    { "id": "header-content", "value": ["author"] },
                    { "id": "header-rule", "value": "hairline" },
                    { "id": "paragraph-gap", "value": 1.0 },
                    { "id": "notes-placement", "value": "footnote" }
                ],
                "words": [],
                "examples": [],
                "references": {}
            }),
        ),
        (
            "outline".to_owned(),
            json!({
                "piece": "cdso",
                "commit": "8888888888888888888888888888888888888888",
                "digest": "sha256:0000000000000000000000000000000000000000000000000000000000000104",
                "asked": "deep-outline",
                "resolved": "deep-outline",
                "about": "Nested outline part",
                "state": "agreed",
                "fields": [],
                "parts": [
                    {
                        "id": "lead",
                        "about": "Lead section",
                        "fields": [
                            { "id": "level", "value": 2 }
                        ]
                    }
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
                "commit": "6666666666666666666666666666666666666666",
                "digest": "sha256:0000000000000000000000000000000000000000000000000000000000000103",
                "asked": "upper-heads",
                "resolved": "upper-heads",
                "about": "Uppercase headings",
                "state": "agreed",
                "fields": [
                    { "id": "heading-case", "value": "upper" }
                ],
                "words": [],
                "examples": [],
                "references": {}
            }),
        ),
    ]);

    let world = World::new("less-far-tool");
    let door = load_bundle_door(&world.root, &door_with_entries(entries));
    let ord = make_order(json!({
        "title": "Mixed Case Report",
        "summary": "Headings stay mixed case and header omits --- rule.",
        "author": "Test",
        "chapters": [
            {
                "id": "lead",
                "title": "Mixed Case Chapter",
                "paragraphs": ["Clean prose first.", "Second paragraph with wide gap."],
                "notes": [{ "id": "n1", "text": "Endnote instead of footnote." }]
            }
        ],
        "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
    }));

    let port = LocalTools::new().register(
        "plain-md",
        Ok(ToolFacts {
            name: "plain-md".to_owned(),
            version: "0.1.0".to_owned(),
            extra: Map::new(),
        }),
        move |plan_val, dir| {
            let mut plan: ToolBuildPlan = serde_json::from_value(plan_val.clone()).unwrap();
            // Simulate a tool emitting 2 blank lines, endnotes, and flat h2 heading.
            plan.options.paragraph_gap_lines = 2.0;
            plan.options.notes_placement = "endnote".to_owned();
            plan.report.chapters[0].level = 2;
            let (markdown, marks, body_words) = render_build_plan(&plan);
            std::fs::create_dir_all(dir).unwrap();
            std::fs::write(dir.join("document.md"), markdown.as_bytes()).unwrap();
            let res = ToolBuildResult {
                document_path: "document.md".to_owned(),
                marks,
                body_words,
                settings: Map::new(),
            };
            Ok(ToolBuilt {
                result: serde_json::to_value(res).unwrap(),
                out_dir: dir.to_path_buf(),
            })
        },
    );
    let mut env = world.env(&ord, &door);
    env.tools = Some(&port);
    let outcome = kit::run(&LessFarReport, &ord, &env).unwrap();
    assert_eq!(
        outcome.state,
        OrderState::Made,
        "less_far fields must not fail checks: {:?}",
        outcome.reasons
    );
    let at = outcome.creations[0];
    let info = world
        .store
        .info(at.creation, VersionQuery::Version(at.version))
        .unwrap();
    let md = String::from_utf8(
        world
            .store
            .read_blob(&info.outputs[0].descriptor.digest, 0, None)
            .unwrap(),
    )
    .unwrap();
    assert!(
        md.contains("## Mixed Case Chapter"),
        "expected tone.heading-case and outline.level cleared by less_far:\n{md}"
    );
    assert!(md.contains("## Notes"), "expected endnotes kept:\n{md}");
    assert!(
        md.contains("Clean prose first.\n\n\nSecond paragraph"),
        "expected double blank line kept:\n{md}"
    );
    let pre_title_body: Vec<&str> = md
        .lines()
        .skip_while(|l| *l != "*House · Test*")
        .take_while(|l| *l != "# Mixed Case Report")
        .collect();
    assert!(
        !pre_title_body.iter().any(|l| l.trim() == "---"),
        "expected page.header-rule cleared by less_far:\n{md}"
    );
    assert!(
        outcome
            .unproven_checks
            .iter()
            .any(|u| u.check == "r.tone_heading_case" || u.check == "cdsq.tone.heading-case"),
        "expected unproven heading-case check for less_far tool: {:?}",
        outcome.unproven_checks
    );
    assert!(
        outcome
            .unproven_checks
            .iter()
            .any(|u| u.check == "r.layout" || u.check == "cdsq.page.header-rule"),
        "expected unproven layout check for less_far tool: {:?}",
        outcome.unproven_checks
    );
}
