use std::collections::BTreeMap;
use std::path::Path;

use cgs::Code;
use cgs::door::FileDoor;
use cgs::kit::{Check, Generator, Made, MadeOutput, Make};
use cgs::noun::{
    By, Declaration, Determinism, Input, KindDecl, Mark, MarkDecl, MarkKind, MarkPosition, Order,
    OrderId, Rights, Styles,
};
use cgs::parts::LocalParts;
use cgs::store::{OrderState, Store as _, VersionQuery};
use cgsr::brief::KIND_REPORT;
use cgsr::generator::Report;
use serde_json::{Map, json};

use crate::common::{World, make_order};

struct StandInPartGen {
    letter: &'static str,
    kind: &'static str,
    role: &'static str,
    media_type: &'static str,
    marks: Vec<(&'static str, &'static str)>,
    bytes: Vec<u8>,
}

impl Generator for StandInPartGen {
    fn declaration(&self) -> Declaration {
        Declaration {
            contract: cgs::CONTRACT,
            letter: self.letter.to_owned(),
            version: "0.1.0".to_owned(),
            kinds: vec![KindDecl {
                kind: self.kind.to_owned(),
                brief: json!({ "type": "object" }),
                styles: Styles::none(),
                presets: BTreeMap::new(),
                determinism: Determinism::Repeatable,
                needs: Vec::new(),
                marks: self
                    .marks
                    .iter()
                    .map(|(id, _)| MarkDecl::new((*id).to_owned(), MarkKind::Place))
                    .collect(),
                rough: true,
            }],
            checks: Vec::new(),
        }
    }

    fn corrects_itself(&self) -> bool {
        false
    }

    fn checks(&self) -> Vec<Box<dyn Check>> {
        Vec::new()
    }

    fn assemble(&self, make: &Make<'_>) -> cgs::Result<Made> {
        let rev_tag = make
            .order
            .brief
            .get("revisionTag")
            .and_then(|v| v.as_str())
            .unwrap_or("v1");
        let payload =
            if self.media_type.starts_with("text/") || self.media_type == "application/json" {
                String::from_utf8_lossy(&self.bytes)
                    .replace("{REV}", rev_tag)
                    .into_bytes()
            } else {
                self.bytes.clone()
            };
        Ok(Made {
            outputs: vec![MadeOutput {
                role: self.role.to_owned(),
                bytes: payload,
                media_type: self.media_type.to_owned(),
                pixels: None,
                duration_ms: None,
            }],
            alt: BTreeMap::from([("en".to_owned(), format!("Part {} ({rev_tag})", self.kind))]),
            captions: Vec::new(),
            language: Some("en".to_owned()),
            rights: Rights {
                holder: "House".to_owned(),
                license: "CC-BY-4.0".to_owned(),
                territories: vec!["001".to_owned()],
                audience: "general".to_owned(),
                third_party: Vec::new(),
            },
            people: Vec::new(),
            settings: Map::new(),
            prompt: None,
            seed: None,
            by: By::CODE,
            used_fields: BTreeMap::new(),
            not_followed: Vec::new(),
            adjustments: Vec::new(),
            check_results: Vec::new(),
            marks: self
                .marks
                .iter()
                .map(|(id, pos)| Mark {
                    id: (*id).to_owned(),
                    kind: MarkKind::Place,
                    position: MarkPosition::Text((*pos).to_owned()),
                    length: Some(1),
                    words: Some(format!("{} mark ({rev_tag})", self.kind)),
                })
                .collect(),
        })
    }
}

enum PartSlot {
    StandIn(StandInPartGen),
    Failing(FailingPartGen),
}

impl Generator for PartSlot {
    fn declaration(&self) -> Declaration {
        match self {
            PartSlot::StandIn(g) => g.declaration(),
            PartSlot::Failing(g) => g.declaration(),
        }
    }

    fn corrects_itself(&self) -> bool {
        match self {
            PartSlot::StandIn(g) => g.corrects_itself(),
            PartSlot::Failing(g) => g.corrects_itself(),
        }
    }

    fn checks(&self) -> Vec<Box<dyn Check>> {
        match self {
            PartSlot::StandIn(g) => g.checks(),
            PartSlot::Failing(g) => g.checks(),
        }
    }

    fn assemble(&self, make: &Make<'_>) -> cgs::Result<Made> {
        match self {
            PartSlot::StandIn(g) => g.assemble(make),
            PartSlot::Failing(g) => g.assemble(make),
        }
    }
}

fn build_parts_host_custom(
    root: &Path,
    outline_override: Option<StandInPartGen>,
    text_override: Option<PartSlot>,
    chart_override: Option<PartSlot>,
    table_override: Option<StandInPartGen>,
) -> LocalParts {
    let tiny_svg = b"<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"120\" height=\"80\"><rect width=\"120\" height=\"80\" fill=\"#1D4ED8\"/></svg>".to_vec();
    let outline_json = br#"{"parts":[{"id":"availability","about":"Availability {REV}","role":"lead","level":2,"transition":"direct","beats":["Contracted outline beat {REV}."]}]}"#.to_vec();
    let table_json = br#"{"sheets":[{"name":"Summary","cells":[{"row":1,"col":1,"display":"Metric"},{"row":1,"col":2,"display":"Value"},{"row":2,"col":1,"display":"Uptime {REV}"},{"row":2,"col":2,"display":"9994"}]}]}"#.to_vec();
    LocalParts::new()
        .route(
            "outline.plan",
            root.join("cgso"),
            root.join("store-o"),
            outline_override.unwrap_or(StandInPartGen {
                letter: "o",
                kind: "outline.plan",
                role: "outline",
                media_type: "application/json",
                marks: vec![("part", "availability")],
                bytes: outline_json,
            }),
        )
        .route(
            "text.passage",
            root.join("cgst"),
            root.join("store-t"),
            text_override.unwrap_or_else(|| {
                PartSlot::StandIn(StandInPartGen {
                    letter: "t",
                    kind: "text.passage",
                    role: "text",
                    media_type: "text/markdown",
                    marks: vec![("paragraph", "p1")],
                    bytes: b"Contracted prose chapter {REV} explaining cluster uptime.\n\nSecond paragraph of contracted passage {REV}.".to_vec(),
                })
            }),
        )
        .route(
            "graphic.chart",
            root.join("cgsg"),
            root.join("store-g"),
            chart_override.unwrap_or_else(|| {
                PartSlot::StandIn(StandInPartGen {
                    letter: "g",
                    kind: "graphic.chart",
                    role: "svg",
                    media_type: "image/svg+xml",
                    marks: vec![("canvas", "0,0,120,80")],
                    bytes: tiny_svg.clone(),
                })
            }),
        )
        .route(
            "graphic.diagram",
            root.join("cgsg-diag"),
            root.join("store-g"),
            StandInPartGen {
                letter: "g",
                kind: "graphic.diagram",
                role: "svg",
                media_type: "image/svg+xml",
                marks: vec![("canvas", "0,0,120,80")],
                bytes: tiny_svg.clone(),
            },
        )
        .route(
            "graphic.icon",
            root.join("cgsg-icon"),
            root.join("store-g"),
            StandInPartGen {
                letter: "g",
                kind: "graphic.icon",
                role: "svg",
                media_type: "image/svg+xml",
                marks: vec![("canvas", "0,0,120,80")],
                bytes: tiny_svg.clone(),
            },
        )
        .route(
            "graphic.card",
            root.join("cgsg-card"),
            root.join("store-g"),
            StandInPartGen {
                letter: "g",
                kind: "graphic.card",
                role: "svg",
                media_type: "image/svg+xml",
                marks: vec![("canvas", "0,0,120,80")],
                bytes: tiny_svg.clone(),
            },
        )
        .route(
            "graphic.markup",
            root.join("cgsg-mk"),
            root.join("store-g"),
            StandInPartGen {
                letter: "g",
                kind: "graphic.markup",
                role: "svg",
                media_type: "image/svg+xml",
                marks: vec![("canvas", "0,0,120,80")],
                bytes: tiny_svg,
            },
        )
        .route(
            "table.sheet",
            root.join("cgsx"),
            root.join("store-x"),
            table_override.unwrap_or(StandInPartGen {
                letter: "x",
                kind: "table.sheet",
                role: "table",
                media_type: "application/json",
                marks: vec![("sheet", "Summary"), ("cell-range", "Summary!A1:B2")],
                bytes: table_json,
            }),
        )
}

fn build_parts_host(root: &Path) -> LocalParts {
    build_parts_host_custom(root, None, None, None, None)
}

#[test]
fn contracts_all_four_needs_supports_rough_and_single_part_revision() {
    let door = FileDoor::new(Path::new("tests/it/fixtures/door.json").to_path_buf());
    let world = World::new("parts");
    let parts = build_parts_host(&world.root);
    let report = Report;

    // 1. Rough whole with all four contracted part kinds (`rough: true` forwards down to parts).
    let rough_order: Order = serde_json::from_value(json!({
        "contract": 1,
        "order": OrderId::mint().unwrap(),
        "kind": KIND_REPORT,
        "work": "annual-report",
        "rough": true,
        "brief": {
            "title": "Annual Reliability Report",
            "summary": "Combines contracted outline, passage, table sheet, and chart.",
            "outlinePart": {
                "role": "report-outline",
                "brief": { "topic": "reliability", "revisionTag": "r0" }
            },
            "chapters": [
                {
                    "id": "availability",
                    "title": "Service availability",
                    "textPart": {
                        "role": "prose-availability",
                        "brief": { "topic": "uptime", "revisionTag": "r0" }
                    },
                    "tables": [
                        {
                            "id": "uptime-sheet",
                            "caption": "Quarterly availability summary.",
                            "tablePart": {
                                "role": "tbl-uptime",
                                "brief": { "title": "Uptime", "revisionTag": "r0" }
                            }
                        }
                    ],
                    "figures": [
                        {
                            "id": "uptime-chart",
                            "caption": "Quarterly uptime trend.",
                            "graphicPart": {
                                "role": "fig-chart",
                                "kind": "graphic.chart",
                                "brief": { "chart": "bar" }
                            }
                        }
                    ]
                }
            ],
            "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
        },
        "requestedAt": "2027-01-04T09:00:00.000Z[UTC]"
    }))
    .unwrap();
    let r_out = cgs::kit::run(
        &report,
        &rough_order,
        &world.env_with_parts(&rough_order, &door, &parts),
    )
    .unwrap();
    assert_eq!(r_out.state, OrderState::Made);
    assert!(r_out.rough);
    let v1 = r_out.creations[0];

    // 2. Finished whole with all four parts finished.
    let fin_order: Order = serde_json::from_value(json!({
        "contract": 1,
        "order": OrderId::mint().unwrap(),
        "kind": KIND_REPORT,
        "revises": { "creation": v1.creation, "version": v1.version },
        "brief": {
            "title": "Annual Reliability Report",
            "summary": "Combines contracted outline, passage, table sheet, and chart.",
            "outlinePart": {
                "role": "report-outline",
                "brief": { "topic": "reliability", "revisionTag": "v1" }
            },
            "chapters": [
                {
                    "id": "availability",
                    "title": "Service availability",
                    "textPart": {
                        "role": "prose-availability",
                        "brief": { "topic": "uptime", "revisionTag": "v1" }
                    },
                    "tables": [
                        {
                            "id": "uptime-sheet",
                            "caption": "Quarterly availability summary.",
                            "tablePart": {
                                "role": "tbl-uptime",
                                "brief": { "title": "Uptime", "revisionTag": "v1" }
                            }
                        }
                    ],
                    "figures": [
                        {
                            "id": "uptime-chart",
                            "caption": "Quarterly uptime trend.",
                            "graphicPart": {
                                "role": "fig-chart",
                                "kind": "graphic.chart",
                                "brief": { "chart": "bar" }
                            }
                        }
                    ]
                }
            ],
            "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
        },
        "requestedAt": "2027-01-04T09:05:00.000Z[UTC]"
    }))
    .unwrap();
    let f_out = cgs::kit::run(
        &report,
        &fin_order,
        &world.env_with_parts(&fin_order, &door, &parts),
    )
    .unwrap();
    assert_eq!(f_out.state, OrderState::Made);
    assert!(!f_out.rough);
    let v2 = f_out.creations[0];

    let chain_v2 = std::fs::read_to_string(
        world
            .root
            .join("store/works/annual-report/versions/2/chain.toml"),
    )
    .unwrap();
    assert!(chain_v2.contains("report-outline"));
    assert!(chain_v2.contains("prose-availability"));
    assert!(chain_v2.contains("tbl-uptime"));
    assert!(chain_v2.contains("fig-chart"));
    assert!(chain_v2.contains("chapter:availability"));
    assert!(chain_v2.contains("table:uptime-sheet"));
    assert!(chain_v2.contains("figure:uptime-chart"));

    let md_v2 = std::fs::read_to_string(
        world
            .root
            .join("store/works/annual-report/versions/2/document.md"),
    )
    .unwrap();
    assert!(md_v2.contains("Contracted prose chapter v1"));
    assert!(md_v2.contains("| Uptime v1 | 9,994 |"));
    assert!(md_v2.contains("cgs://") && md_v2.contains("/svg"));
    assert!(!md_v2.contains("assets/fig-chart.svg"));

    // 3. Single-part revision (`order.part = "tbl-uptime"`): exchanges tbl-uptime while keeping other parts at exact recorded versions.
    let rev_part_order: Order = serde_json::from_value(json!({
        "contract": 1,
        "order": OrderId::mint().unwrap(),
        "kind": KIND_REPORT,
        "revises": { "creation": v2.creation, "version": v2.version },
        "part": "tbl-uptime",
        "brief": {
            "title": "Annual Reliability Report",
            "summary": "Combines contracted outline, passage, table sheet, and chart.",
            "outlinePart": {
                "role": "report-outline",
                "brief": { "topic": "reliability", "revisionTag": "IGNORED-UNTOUCHED" }
            },
            "chapters": [
                {
                    "id": "availability",
                    "title": "Service availability",
                    "textPart": {
                        "role": "prose-availability",
                        "brief": { "topic": "uptime", "revisionTag": "IGNORED-UNTOUCHED" }
                    },
                    "tables": [
                        {
                            "id": "uptime-sheet",
                            "caption": "Quarterly availability summary.",
                            "tablePart": {
                                "role": "tbl-uptime",
                                "brief": { "title": "Uptime", "revisionTag": "v2-updated" }
                            }
                        }
                    ],
                    "figures": [
                        {
                            "id": "uptime-chart",
                            "caption": "Quarterly uptime trend.",
                            "graphicPart": {
                                "role": "fig-chart",
                                "kind": "graphic.chart",
                                "brief": { "chart": "bar" }
                            }
                        }
                    ]
                }
            ],
            "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
        },
        "requestedAt": "2027-01-04T09:10:00.000Z[UTC]"
    }))
    .unwrap();
    let rp_out = cgs::kit::run(
        &report,
        &rev_part_order,
        &world.env_with_parts(&rev_part_order, &door, &parts),
    )
    .unwrap();
    assert_eq!(rp_out.state, OrderState::Made);
    let md_v3 = std::fs::read_to_string(
        world
            .root
            .join("store/works/annual-report/versions/3/document.md"),
    )
    .unwrap();
    assert!(md_v3.contains("| Uptime v2-updated | 9,994 |"));

    let chain_v2_parsed = world
        .store
        .chain_of(v2.creation, v2.version)
        .unwrap()
        .unwrap();
    let chain_v3_parsed = world
        .store
        .chain_of(rp_out.creations[0].creation, rp_out.creations[0].version)
        .unwrap()
        .unwrap();
    let find_used = |c: &cgs::chain::ChainFile, role: &str| {
        c.step
            .iter()
            .find_map(|s| match s {
                cgs::chain::Step::Order { works_used, .. } => works_used
                    .iter()
                    .find(|w| w.role.as_deref() == Some(role))
                    .cloned(),
                _ => None,
            })
            .unwrap()
    };
    assert_ne!(
        find_used(&chain_v2_parsed, "tbl-uptime").version_id,
        find_used(&chain_v3_parsed, "tbl-uptime").version_id
    );
    assert_eq!(
        find_used(&chain_v2_parsed, "report-outline").version_id,
        find_used(&chain_v3_parsed, "report-outline").version_id
    );
    assert_eq!(
        find_used(&chain_v2_parsed, "prose-availability").version_id,
        find_used(&chain_v3_parsed, "prose-availability").version_id
    );
    assert_eq!(
        find_used(&chain_v2_parsed, "fig-chart").version_id,
        find_used(&chain_v3_parsed, "fig-chart").version_id
    );

    // 4. Finished order requesting rough part is refused.
    let mut bad_rough = make_order(json!({
        "title": "Bad",
        "summary": "Bad rough child",
        "chapters": [
            {
                "id": "c1",
                "title": "C1",
                "textPart": {
                    "role": "t1",
                    "rough": true,
                    "brief": { "topic": "x" }
                }
            }
        ],
        "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
    }));
    bad_rough.rough = false;
    let err = cgs::kit::run(
        &report,
        &bad_rough,
        &world.env_with_parts(&bad_rough, &door, &parts),
    )
    .unwrap_err();
    assert_eq!(err.code, Code::Invalid);
}

#[test]
fn outline_only_part_generates_chapters_and_inputs_work() {
    let door = FileDoor::new(Path::new("tests/it/fixtures/door.json").to_path_buf());
    let world = World::new("outline-and-inputs");
    let parts = build_parts_host(&world.root);
    let report = Report;

    let outline_only: Order = serde_json::from_value(json!({
        "contract": 1,
        "order": OrderId::mint().unwrap(),
        "kind": KIND_REPORT,
        "brief": {
            "title": "Generated from outline",
            "summary": "Chapters derived directly from contracted outline.plan.",
            "outlinePart": {
                "role": "plan",
                "brief": { "topic": "outline test", "revisionTag": "v9" }
            },
            "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
        },
        "requestedAt": "2027-01-04T09:00:00.000Z[UTC]"
    }))
    .unwrap();
    let out = cgs::kit::run(
        &report,
        &outline_only,
        &world.env_with_parts(&outline_only, &door, &parts),
    )
    .unwrap();
    assert_eq!(out.state, OrderState::Made);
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
    assert!(md.contains("## Availability v9"));

    // Also test inputRole for prose, figure image, and CSV table input (backed by stored creations).
    let run_seed = |kind: &'static str, role: &'static str, media: &'static str, bytes: Vec<u8>| {
        let gen_in = StandInPartGen {
            letter: "g",
            kind,
            role,
            media_type: media,
            marks: Vec::new(),
            bytes,
        };
        let o: Order = serde_json::from_value(json!({
            "contract": 1,
            "order": OrderId::mint().unwrap(),
            "kind": kind,
            "brief": {},
            "requestedAt": "2027-01-04T09:00:00.000Z[UTC]"
        }))
        .unwrap();
        let res = cgs::kit::run(&gen_in, &o, &world.env(&o, &door)).unwrap();
        let info = world
            .store
            .info(res.creations[0].creation, VersionQuery::Latest)
            .unwrap();
        info.outputs[0].descriptor.clone()
    };
    let img_desc = run_seed(
        "graphic.chart",
        "svg",
        "image/svg+xml",
        b"<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"10\" height=\"10\"/>".to_vec(),
    );
    let txt_desc = run_seed(
        "text.passage",
        "text",
        "text/plain",
        b"Prose from input blob.".to_vec(),
    );
    let csv_desc = run_seed(
        "table.sheet",
        "table",
        "text/csv",
        b"# Sheet: Metrics\nRegion,Count\nNorth,1500\n".to_vec(),
    );
    let mut input_order = make_order(json!({
        "title": "From inputs",
        "summary": "Uses stored input descriptors.",
        "chapters": [
            {
                "id": "c1",
                "title": "Inputs chapter",
                "inputRole": "lead-prose",
                "tables": [
                    {
                        "id": "t1",
                        "caption": "Regional counts",
                        "inputRole": "lead-csv"
                    }
                ],
                "figures": [
                    {
                        "id": "f1",
                        "caption": "Input image",
                        "alt": "Input diagram",
                        "inputRole": "lead-pic"
                    }
                ]
            }
        ],
        "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
    }));
    input_order.inputs = vec![
        Input::Blob {
            role: "lead-prose".to_owned(),
            descriptor: txt_desc,
        },
        Input::Blob {
            role: "lead-pic".to_owned(),
            descriptor: img_desc,
        },
        Input::Blob {
            role: "lead-csv".to_owned(),
            descriptor: csv_desc,
        },
    ];
    let in_out = cgs::kit::run(&report, &input_order, &world.env(&input_order, &door)).unwrap();
    assert_eq!(in_out.state, OrderState::Made);
    let in_info = world
        .store
        .info(in_out.creations[0].creation, VersionQuery::Latest)
        .unwrap();
    let in_md = String::from_utf8(
        world
            .store
            .read_blob(&in_info.outputs[0].descriptor.digest, 0, None)
            .unwrap(),
    )
    .unwrap();
    assert!(in_md.contains("| North | 1,500 |"));
    assert!(in_md.contains("cgs://blob/sha256:"));
}

#[test]
fn skill_examples_parse_and_run_cleanly() {
    let door = FileDoor::new(Path::new("tests/it/fixtures/door.json").to_path_buf());
    let world = World::new("skill-examples");
    let parts = build_parts_host(&world.root);
    let report = Report;

    let direct_brief = json!({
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
    });
    let ord1 = make_order(direct_brief);
    let out1 = cgs::kit::run(&report, &ord1, &world.env(&ord1, &door)).unwrap();
    assert_eq!(out1.state, OrderState::Made);

    let contracted_brief = json!({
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
                            "brief": { "title": "Quarterly uptime" }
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
                            "brief": { "chart": "line", "title": "Monthly availability (%)", "takeaway": "Steady above 99.9% after Q1." }
                        }
                    }
                ]
            }
        ],
        "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
    });
    let ord2 = make_order(contracted_brief);
    let out2 = cgs::kit::run(&report, &ord2, &world.env_with_parts(&ord2, &door, &parts)).unwrap();
    assert_eq!(out2.state, OrderState::Made);
}

struct CaptureParts<P> {
    inner: P,
    seen: std::sync::Mutex<Vec<(String, Order)>>,
}

impl<P: cgs::parts::Parts> cgs::parts::Parts for CaptureParts<P> {
    fn routes(&self) -> &[cgs::parts::PartRoute] {
        self.inner.routes()
    }

    fn declaration(&self, route: &cgs::parts::PartRoute) -> cgs::Result<Declaration> {
        self.inner.declaration(route)
    }

    fn run_part(
        &self,
        route: &cgs::parts::PartRoute,
        order: &Order,
        ctx: &cgs::parts::PartContext<'_>,
    ) -> cgs::Result<cgs::parts::PartRun> {
        self.seen
            .lock()
            .unwrap()
            .push((route.kind.clone(), order.clone()));
        self.inner.run_part(route, order, ctx)
    }

    fn store(&self, route: &cgs::parts::PartRoute) -> Box<dyn cgs::store::Store> {
        self.inner.store(route)
    }
}

struct FailingPartGen {
    letter: &'static str,
    kind: &'static str,
}

impl Generator for FailingPartGen {
    fn declaration(&self) -> Declaration {
        Declaration {
            contract: cgs::CONTRACT,
            letter: self.letter.to_owned(),
            version: "0.1.0".to_owned(),
            kinds: vec![KindDecl {
                kind: self.kind.to_owned(),
                brief: json!({ "type": "object" }),
                styles: Styles::none(),
                presets: BTreeMap::new(),
                determinism: Determinism::Repeatable,
                needs: Vec::new(),
                marks: Vec::new(),
                rough: true,
            }],
            checks: Vec::new(),
        }
    }

    fn corrects_itself(&self) -> bool {
        false
    }

    fn checks(&self) -> Vec<Box<dyn Check>> {
        Vec::new()
    }

    fn assemble(&self, _make: &Make<'_>) -> cgs::Result<Made> {
        Err(cgs::Refusal::unavailable("stand-in part unavailable"))
    }
}

#[test]
fn rough_single_part_exchange_keeps_other_rough_parts_unchanged() {
    let door = FileDoor::new(Path::new("tests/it/fixtures/door.json").to_path_buf());
    let world = World::new("rough-part-exchange");
    let parts = build_parts_host(&world.root);
    let report = Report;

    let rough_v1: Order = serde_json::from_value(json!({
        "contract": 1,
        "order": OrderId::mint().unwrap(),
        "kind": KIND_REPORT,
        "work": "rough-report",
        "rough": true,
        "brief": {
            "title": "Rough Exchange Report",
            "summary": "Exercises exchanging one rough part before finishing.",
            "outlinePart": {
                "role": "report-outline",
                "brief": { "topic": "reliability", "revisionTag": "r1" }
            },
            "chapters": [
                {
                    "id": "availability",
                    "title": "Service availability",
                    "textPart": {
                        "role": "prose-availability",
                        "brief": { "topic": "uptime", "revisionTag": "r1" }
                    },
                    "tables": [
                        {
                            "id": "uptime-sheet",
                            "caption": "Quarterly availability summary.",
                            "tablePart": {
                                "role": "tbl-uptime",
                                "brief": { "title": "Uptime", "revisionTag": "r1" }
                            }
                        }
                    ]
                }
            ],
            "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
        },
        "requestedAt": "2027-01-04T09:00:00.000Z[UTC]"
    }))
    .unwrap();
    let out1 = cgs::kit::run(
        &report,
        &rough_v1,
        &world.env_with_parts(&rough_v1, &door, &parts),
    )
    .unwrap();
    assert_eq!(out1.state, OrderState::Made);
    assert!(out1.rough);
    let v1 = out1.creations[0];

    let rough_v2_part: Order = serde_json::from_value(json!({
        "contract": 1,
        "order": OrderId::mint().unwrap(),
        "kind": KIND_REPORT,
        "revises": { "creation": v1.creation, "version": v1.version },
        "part": "tbl-uptime",
        "rough": true,
        "brief": {
            "title": "Rough Exchange Report",
            "summary": "Exercises exchanging one rough part before finishing.",
            "outlinePart": {
                "role": "report-outline",
                "brief": { "topic": "reliability", "revisionTag": "r1" }
            },
            "chapters": [
                {
                    "id": "availability",
                    "title": "Service availability",
                    "textPart": {
                        "role": "prose-availability",
                        "brief": { "topic": "uptime", "revisionTag": "r1" }
                    },
                    "tables": [
                        {
                            "id": "uptime-sheet",
                            "caption": "Quarterly availability summary.",
                            "tablePart": {
                                "role": "tbl-uptime",
                                "brief": { "title": "Uptime", "revisionTag": "r2-exchanged" }
                            }
                        }
                    ]
                }
            ],
            "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
        },
        "requestedAt": "2027-01-04T09:02:00.000Z[UTC]"
    }))
    .unwrap();
    let out2 = cgs::kit::run(
        &report,
        &rough_v2_part,
        &world.env_with_parts(&rough_v2_part, &door, &parts),
    )
    .unwrap();
    assert_eq!(out2.state, OrderState::Made);
    assert!(out2.rough);
    let v2 = out2.creations[0];

    let c1 = world
        .store
        .chain_of(v1.creation, v1.version)
        .unwrap()
        .unwrap();
    let c2 = world
        .store
        .chain_of(v2.creation, v2.version)
        .unwrap()
        .unwrap();
    let find_used = |c: &cgs::chain::ChainFile, role: &str| {
        c.step
            .iter()
            .find_map(|s| match s {
                cgs::chain::Step::Order { works_used, .. } => works_used
                    .iter()
                    .find(|w| w.role.as_deref() == Some(role))
                    .cloned(),
                _ => None,
            })
            .unwrap()
    };
    assert_ne!(
        find_used(&c1, "tbl-uptime").version_id,
        find_used(&c2, "tbl-uptime").version_id
    );
    assert_eq!(
        find_used(&c1, "report-outline").version_id,
        find_used(&c2, "report-outline").version_id
    );
    assert_eq!(
        find_used(&c1, "prose-availability").version_id,
        find_used(&c2, "prose-availability").version_id
    );
}

#[test]
fn marks_from_parts_select_multi_sheet_csv_range_and_outline_parts() {
    let door = FileDoor::new(Path::new("tests/it/fixtures/door.json").to_path_buf());
    let world = World::new("marks-join");
    let report = Report;

    let multi_csv = concat!(
        "# Sheet: Overview\n",
        "Metric,Value\n",
        "Legacy,10\n",
        "Ignored,20\n",
        "# Sheet: Details\n",
        "Metric,Value\n",
        "Revenue,4500\n",
        "Cost,1200\n",
    )
    .as_bytes()
    .to_vec();

    let run_with_marks = |subdir: &str, sheet_mark: &'static str, range_mark: &'static str| {
        let sub = world.root.join(subdir);
        std::fs::create_dir_all(&sub).unwrap();
        let parts = build_parts_host_custom(
            &sub,
            Some(StandInPartGen {
                letter: "o",
                kind: "outline.plan",
                role: "outline",
                media_type: "application/json",
                marks: vec![
                    ("part", "availability"),
                    ("part:extra", "mark-derived section"),
                ],
                bytes: br#"{"parts":[{"id":"availability","about":"Availability {REV}","role":"lead","level":2,"transition":"direct","beats":["Beat one."]}]}"#.to_vec(),
            }),
            None,
            None,
            Some(StandInPartGen {
                letter: "x",
                kind: "table.sheet",
                role: "table",
                media_type: "text/csv",
                marks: vec![("sheet", sheet_mark), ("cell-range", range_mark)],
                bytes: multi_csv.clone(),
            }),
        );
        let ord: Order = serde_json::from_value(json!({
            "contract": 1,
            "order": OrderId::mint().unwrap(),
            "kind": KIND_REPORT,
            "brief": {
                "title": "Marks Driven Report",
                "summary": "Part marks govern sheet/range selection and outline extension.",
                "chapters": [
                    {
                        "id": "availability",
                        "title": "Service availability",
                        "paragraphs": ["Inline opening."],
                        "tables": [
                            {
                                "id": "sheet-tbl",
                                "caption": "Selected sheet range.",
                                "tablePart": {
                                    "role": "tbl-sheet",
                                    "brief": { "sheets": ["Overview", "Details"] }
                                }
                            }
                        ]
                    }
                ],
                "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
            },
            "requestedAt": "2027-01-04T09:00:00.000Z[UTC]"
        }))
        .unwrap();
        let out = cgs::kit::run(&report, &ord, &world.env_with_parts(&ord, &door, &parts)).unwrap();
        assert_eq!(out.state, OrderState::Made);
        let info = world
            .store
            .info(out.creations[0].creation, VersionQuery::Latest)
            .unwrap();
        String::from_utf8(
            world
                .store
                .read_blob(&info.outputs[0].descriptor.digest, 0, None)
                .unwrap(),
        )
        .unwrap()
    };

    let md_details = run_with_marks("details", "Details", "Details!A1:B2");
    assert!(md_details.contains("| Revenue | 4,500 |"), "{md_details}");
    assert!(
        !md_details.contains("Cost"),
        "range A1:B2 must slice row 3:\n{md_details}"
    );
    assert!(!md_details.contains("Legacy"), "{md_details}");

    let md_overview = run_with_marks("overview", "Overview", "Overview!A1:B2");
    assert!(md_overview.contains("| Legacy | 10 |"), "{md_overview}");
    assert!(!md_overview.contains("Revenue"), "{md_overview}");
    assert_ne!(md_details, md_overview);

    // Outline `part:<id>` marks drive chapters when brief.chapters is omitted.
    let sub_out = world.root.join("outline-marks");
    std::fs::create_dir_all(&sub_out).unwrap();
    let parts_out = build_parts_host_custom(
        &sub_out,
        Some(StandInPartGen {
            letter: "o",
            kind: "outline.plan",
            role: "outline",
            media_type: "application/json",
            marks: vec![
                ("part", "availability"),
                ("part:extra", "mark-derived section"),
            ],
            bytes: br#"{"parts":[{"id":"availability","about":"Availability {REV}","role":"lead","level":2,"transition":"direct","beats":["Beat one."]}]}"#.to_vec(),
        }),
        None,
        None,
        None,
    );
    let outline_ord: Order = serde_json::from_value(json!({
        "contract": 1,
        "order": OrderId::mint().unwrap(),
        "kind": KIND_REPORT,
        "brief": {
            "title": "Outline Marks Report",
            "summary": "Outline part marks contribute report sections.",
            "outlinePart": {
                "role": "report-outline",
                "brief": { "topic": "marks" }
            },
            "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
        },
        "requestedAt": "2027-01-04T09:00:00.000Z[UTC]"
    }))
    .unwrap();
    let out_m = cgs::kit::run(
        &report,
        &outline_ord,
        &world.env_with_parts(&outline_ord, &door, &parts_out),
    )
    .unwrap();
    assert_eq!(out_m.state, OrderState::Made);
    let info_m = world
        .store
        .info(out_m.creations[0].creation, VersionQuery::Latest)
        .unwrap();
    let md_outline_marks = String::from_utf8(
        world
            .store
            .read_blob(&info_m.outputs[0].descriptor.digest, 0, None)
            .unwrap(),
    )
    .unwrap();
    assert!(
        md_outline_marks.contains("## outline.plan mark (v1)"),
        "{md_outline_marks}"
    );
}

#[test]
fn icon_uses_name_and_optional_failing_parts_handle_finished_and_empty_chapters() {
    let door = FileDoor::new(Path::new("tests/it/fixtures/door.json").to_path_buf());
    let world = World::new("icon-and-optional");
    let report = Report;

    let parts = CaptureParts {
        inner: build_parts_host_custom(
            &world.root,
            None,
            None,
            Some(PartSlot::Failing(FailingPartGen {
                letter: "g",
                kind: "graphic.chart",
            })),
            None,
        ),
        seen: std::sync::Mutex::new(Vec::new()),
    };

    // 1. Optional failing graphicPart on finished order omits figure without rough:// leakage,
    // while graphic.icon receives `name` instead of `title`. Also checks model/tier forwarding.
    let mut fin_opt: Order = serde_json::from_value(json!({
        "contract": 1,
        "order": OrderId::mint().unwrap(),
        "kind": KIND_REPORT,
        "brief": {
            "title": "Optional Part & Icon Contract",
            "summary": "Verify graphic.icon name field and clean omission of failing optional parts.",
            "outlinePart": {
                "role": "report-outline",
                "tier": "draft",
                "brief": { "topic": "icon-and-optional" }
            },
            "chapters": [
                {
                    "id": "availability",
                    "title": "Service availability",
                    "paragraphs": ["Keep body non-empty while optional chart is unavailable."],
                    "figures": [
                        {
                            "id": "opt-chart",
                            "caption": "Optional chart that fails.",
                            "graphicPart": {
                                "role": "fig-opt-chart",
                                "kind": "graphic.chart",
                                "optional": true,
                                "brief": { "series": [] }
                            }
                        },
                        {
                            "id": "ok-icon",
                            "caption": "Status badge icon",
                            "graphicPart": {
                                "role": "fig-icon",
                                "kind": "graphic.icon",
                                "brief": { "shapes": ["circle"] }
                            }
                        }
                    ]
                }
            ],
            "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
        },
        "requestedAt": "2027-01-04T09:00:00.000Z[UTC]"
    }))
    .unwrap();
    fin_opt.rough = false;
    let out = cgs::kit::run(
        &report,
        &fin_opt,
        &world.env_with_parts(&fin_opt, &door, &parts),
    )
    .unwrap();
    assert_eq!(out.state, OrderState::Made);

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
    assert!(
        !md.contains("rough://"),
        "no rough:// in finished output:\n{md}"
    );
    assert!(!md.contains("Optional chart that fails."), "{md}");
    assert!(md.contains("Status badge icon"), "{md}");

    let seen = parts.seen.lock().unwrap();
    let icon_order = seen
        .iter()
        .find(|(k, _)| k == "graphic.icon")
        .map(|(_, o)| o)
        .expect("graphic.icon part order captured");
    assert_eq!(
        icon_order.brief.get("name").and_then(|v| v.as_str()),
        Some("Status badge icon")
    );
    assert!(
        !icon_order.brief.contains_key("title"),
        "graphic.icon brief must not inject unknown field `title`"
    );
    let outline_order = seen
        .iter()
        .find(|(k, _)| k == "outline.plan")
        .map(|(_, o)| o)
        .expect("outline.plan part order captured");
    assert_eq!(outline_order.tier.as_deref(), Some("draft"));

    // 2. Chapter left completely empty after failing optional textPart on finished order is refused.
    let sub2 = world.root.join("fail-text");
    std::fs::create_dir_all(&sub2).unwrap();
    let parts_fail_text = build_parts_host_custom(
        &sub2,
        None,
        Some(PartSlot::Failing(FailingPartGen {
            letter: "t",
            kind: "text.passage",
        })),
        None,
        None,
    );
    let mut empty_chap: Order = serde_json::from_value(json!({
        "contract": 1,
        "order": OrderId::mint().unwrap(),
        "kind": KIND_REPORT,
        "brief": {
            "title": "Empty Chapter Refusal",
            "summary": "Finished order must refuse chapter left with no content.",
            "chapters": [
                {
                    "id": "only-opt",
                    "title": "Empty after optional text fails",
                    "textPart": {
                        "role": "prose-opt",
                        "optional": true,
                        "brief": { "topic": "missing" }
                    }
                }
            ],
            "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
        },
        "requestedAt": "2027-01-04T09:00:00.000Z[UTC]"
    }))
    .unwrap();
    empty_chap.rough = false;
    let err = cgs::kit::run(
        &report,
        &empty_chap,
        &world.env_with_parts(&empty_chap, &door, &parts_fail_text),
    )
    .unwrap_err();
    assert_eq!(err.code, Code::Invalid);
}

struct TestApprovals {
    approval: cgs::spend::Approval,
    words: String,
    children: std::sync::Mutex<Vec<cgs::spend::Approval>>,
}

impl cgs::spend::Approvals for TestApprovals {
    fn approval(
        &self,
        id: cgs::cal::convention::agent::ApprovalId,
    ) -> cgs::Result<Option<cgs::spend::Approval>> {
        if id == self.approval.id {
            return Ok(Some(self.approval.clone()));
        }
        Ok(self
            .children
            .lock()
            .unwrap()
            .iter()
            .find(|a| a.id == id)
            .cloned())
    }

    fn children(
        &self,
        id: cgs::cal::convention::agent::ApprovalId,
    ) -> cgs::Result<Vec<cgs::spend::Approval>> {
        Ok(self
            .children
            .lock()
            .unwrap()
            .iter()
            .filter(|a| a.parent == Some(id))
            .cloned()
            .collect())
    }

    fn words(&self, digest: &cgs::noun::Digest) -> cgs::Result<Option<String>> {
        if *digest == self.approval.words_sha256 {
            Ok(Some(self.words.clone()))
        } else {
            Ok(None)
        }
    }
}

#[test]
fn paid_order_forwards_share_model_and_tier_on_outline_and_text_parts() {
    let door = FileDoor::new(Path::new("tests/it/fixtures/door.json").to_path_buf());
    let world = World::new("paid-share-model");
    let report = Report;
    let parts = CaptureParts {
        inner: build_parts_host(&world.root),
        seen: std::sync::Mutex::new(Vec::new()),
    };

    let oid = OrderId::mint().unwrap();
    let aid = cgs::cal::convention::agent::ApprovalId::mint().unwrap();
    let words = "Approve up to 20.00 USD.".to_owned();
    let approval = cgs::spend::Approval {
        contract: cgs::CONTRACT,
        id: aid,
        order: Some(oid),
        parent: None,
        ceiling: serde_json::from_value(json!({ "amount": "20.00", "currency": "USD" })).unwrap(),
        model: None,
        part_share: false,
        words_sha256: cgs::noun::Digest::of(words.as_bytes()),
        source: cgs::spend::Source {
            session: "test-session".to_owned(),
            message: "01a2c121-b34e-7d89-b680-2569abbc948c".to_owned(),
            form: cgs::spend::SaidAs::User,
            at: cgs::cal::convention::time::Instant::parse("2027-01-04T09:00:00Z").unwrap(),
        },
        recorded_at: cgs::cal::convention::time::Instant::parse("2027-01-04T09:00:00Z").unwrap(),
    };
    let approvals = TestApprovals {
        approval,
        words,
        children: std::sync::Mutex::new(Vec::new()),
    };

    let mut ord: Order = serde_json::from_value(json!({
        "contract": 1,
        "order": oid,
        "kind": KIND_REPORT,
        "approval": aid,
        "brief": {
            "title": "Share Forwarding Report",
            "summary": "Verify outlinePart and textPart forward share and tier.",
            "outlinePart": {
                "role": "report-outline",
                "share": { "amount": "4.00", "currency": "USD" },
                "tier": "standard",
                "brief": { "topic": "share" }
            },
            "chapters": [
                {
                    "id": "availability",
                    "title": "Service availability",
                    "textPart": {
                        "role": "prose-availability",
                        "share": { "amount": "6.00", "currency": "USD" },
                        "tier": "fast",
                        "brief": { "topic": "uptime" }
                    }
                }
            ],
            "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
        },
        "requestedAt": "2027-01-04T09:00:00.000Z[UTC]"
    }))
    .unwrap();
    ord.rough = false;
    let mut env = world.env_with_parts(&ord, &door, &parts);
    env.approvals = &approvals;
    let out = cgs::kit::run(&report, &ord, &env).unwrap();
    assert_eq!(out.state, OrderState::Made);

    let seen = parts.seen.lock().unwrap();
    let outline_ord = seen
        .iter()
        .find(|(k, _)| k == "outline.plan")
        .map(|(_, o)| o)
        .unwrap();
    assert_eq!(outline_ord.tier.as_deref(), Some("standard"));
    let outline_aid = outline_ord
        .approval
        .expect("carved child approval for outline");
    let o_route = cgs::parts::Parts::routes(&parts)
        .iter()
        .find(|r| r.kind == "outline.plan")
        .unwrap();
    let o_child_appr = cgs::parts::Parts::store(&parts, o_route)
        .approval(outline_aid)
        .unwrap()
        .expect("stored child approval for outline");
    assert_eq!(
        o_child_appr.ceiling,
        serde_json::from_value::<cgs::noun::Money>(json!({ "amount": "4.00", "currency": "USD" }))
            .unwrap()
    );
    assert!(o_child_appr.part_share);

    let text_ord = seen
        .iter()
        .find(|(k, _)| k == "text.passage")
        .map(|(_, o)| o)
        .unwrap();
    assert_eq!(text_ord.tier.as_deref(), Some("fast"));
    let text_aid = text_ord.approval.expect("carved child approval for text");
    let t_route = cgs::parts::Parts::routes(&parts)
        .iter()
        .find(|r| r.kind == "text.passage")
        .unwrap();
    let t_child_appr = cgs::parts::Parts::store(&parts, t_route)
        .approval(text_aid)
        .unwrap()
        .expect("stored child approval for text");
    assert_eq!(
        t_child_appr.ceiling,
        serde_json::from_value::<cgs::noun::Money>(json!({ "amount": "6.00", "currency": "USD" }))
            .unwrap()
    );
    assert!(t_child_appr.part_share);
}

#[test]
fn missing_explicit_sheet_refuses_and_multiline_quoted_csv_preserves_columns() {
    let door = FileDoor::new(Path::new("tests/it/fixtures/door.json").to_path_buf());
    let world = World::new("explicit-sheet-and-csv");
    let report = Report;

    let multi_csv = concat!(
        "# Sheet: Assumptions\n",
        "Item,Count\n",
        "\"line 1\nline 2\",42\n",
        "# Sheet: Q3-Summary\n",
        "Item,Count\n",
        "Throughput,900\n",
    )
    .as_bytes()
    .to_vec();

    let parts = build_parts_host_custom(
        &world.root,
        None,
        None,
        None,
        Some(StandInPartGen {
            letter: "x",
            kind: "table.sheet",
            role: "table",
            media_type: "text/csv",
            marks: vec![
                ("sheet", "Assumptions"),
                ("cell-range", "Assumptions!A1:B2"),
            ],
            bytes: multi_csv,
        }),
    );

    // 1. Explicit tbl.sheet = "Q4-Summary" must be refused cleanly, never substituting sheet 1.
    let mut bad_sheet: Order = serde_json::from_value(json!({
        "contract": 1,
        "order": OrderId::mint().unwrap(),
        "kind": KIND_REPORT,
        "brief": {
            "title": "Missing Sheet Refusal",
            "summary": "Explicit missing sheet must return Refusal::invalid.",
            "chapters": [
                {
                    "id": "metrics",
                    "title": "Metrics",
                    "tables": [
                        {
                            "id": "q4",
                            "sheet": "Q4-Summary",
                            "caption": "Q4 summary table",
                            "tablePart": {
                                "role": "tbl-q4",
                                "brief": { "sheets": ["Assumptions", "Q3-Summary"] }
                            }
                        }
                    ]
                }
            ],
            "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
        },
        "requestedAt": "2027-01-04T09:00:00.000Z[UTC]"
    }))
    .unwrap();
    bad_sheet.rough = false;
    let err = cgs::kit::run(
        &report,
        &bad_sheet,
        &world.env_with_parts(&bad_sheet, &door, &parts),
    )
    .unwrap_err();
    assert_eq!(err.code, Code::Invalid);
    assert!(
        err.reason.contains("Q4-Summary") && err.reason.contains("Assumptions"),
        "expected requested and available sheet names in refusal: {}",
        err.reason
    );

    // 2. Quoted multiline CSV record in "Assumptions" parses into one valid 2-column Markdown row.
    let ok_csv_ord: Order = serde_json::from_value(json!({
        "contract": 1,
        "order": OrderId::mint().unwrap(),
        "kind": KIND_REPORT,
        "brief": {
            "title": "Multiline CSV Table",
            "summary": "Preserve RFC 4180 quoted multiline cells.",
            "chapters": [
                {
                    "id": "metrics",
                    "title": "Metrics",
                    "tables": [
                        {
                            "id": "assumptions",
                            "sheet": "Assumptions",
                            "caption": "Assumptions table",
                            "tablePart": {
                                "role": "tbl-assump",
                                "brief": { "sheets": ["Assumptions"] }
                            }
                        }
                    ]
                }
            ],
            "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
        },
        "requestedAt": "2027-01-04T09:00:00.000Z[UTC]"
    }))
    .unwrap();
    let out = cgs::kit::run(
        &report,
        &ok_csv_ord,
        &world.env_with_parts(&ok_csv_ord, &door, &parts),
    )
    .unwrap();
    assert_eq!(out.state, OrderState::Made);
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
    assert!(md.contains("| line 1 line 2 | 42 |"), "{md}");
}

#[test]
fn graphic_markup_receives_diagram_input_part_creation() {
    let door = FileDoor::new(Path::new("tests/it/fixtures/door.json").to_path_buf());
    let world = World::new("parts-markup-dep");
    let parts = build_parts_host(&world.root);
    let report = Report;

    let ord: Order = serde_json::from_value(json!({
        "contract": 1,
        "order": OrderId::mint().unwrap(),
        "kind": KIND_REPORT,
        "brief": {
            "title": "Dependent Markup Figure",
            "summary": "Verify graphic.markup orders after its inputPart graphic.diagram and receives picture input.",
            "chapters": [
                {
                    "id": "architecture",
                    "title": "Architecture",
                    "paragraphs": ["Diagram and annotated markup overlay."],
                    "figures": [
                        {
                            "id": "base-diagram",
                            "caption": "Service topology.",
                            "graphicPart": {
                                "role": "fig-diagram",
                                "kind": "graphic.diagram",
                                "brief": {
                                    "title": "Service topology",
                                    "nodes": [
                                        { "id": "api", "label": "API" },
                                        { "id": "db", "label": "DB" }
                                    ]
                                }
                            }
                        },
                        {
                            "id": "annotated-diagram",
                            "caption": "Annotated topology.",
                            "graphicPart": {
                                "role": "fig-markup",
                                "kind": "graphic.markup",
                                "inputPart": "fig-diagram",
                                "brief": {
                                    "title": "Annotated topology",
                                    "items": [
                                        { "type": "frame", "id": "f1", "x": 100, "y": 100, "width": 200, "height": 200 }
                                    ]
                                }
                            }
                        }
                    ]
                }
            ],
            "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
        },
        "requestedAt": "2027-01-04T09:00:00.000Z[UTC]"
    }))
    .unwrap();

    let out = cgs::kit::run(&report, &ord, &world.env_with_parts(&ord, &door, &parts)).unwrap();
    assert_eq!(out.state, OrderState::Made);

    let r_info = world
        .store
        .info(out.creations[0].creation, VersionQuery::Latest)
        .unwrap();
    let g_store = cgs::store::FsStore::new(world.root.join("store-g"));
    let mut g_infos = Vec::new();
    for p in &r_info.parents {
        if let Ok(info) = g_store.info(p.creation, VersionQuery::Version(p.version)) {
            g_infos.push((*p, info));
        }
    }
    let diag_vref = g_infos
        .iter()
        .find(|(_, info)| info.kind == "graphic.diagram")
        .map(|(vref, _)| *vref)
        .expect("diagram parent in report CreationInfo.parents");
    let (_, mk_info) = g_infos
        .iter()
        .find(|(_, info)| info.kind == "graphic.markup")
        .expect("markup parent in report CreationInfo.parents");
    assert!(
        mk_info.parents.contains(&diag_vref),
        "expected graphic.markup parents to record diagram creation ({}/{}), got: {:?}",
        diag_vref.creation,
        diag_vref.version,
        mk_info.parents
    );
}

#[test]
fn pre_part_validation_refuses_bad_input_role_and_overspent_budget_before_paid_parts_run() {
    let world = World::new("pre-part-guard");
    let door = FileDoor::new(Path::new("tests/it/fixtures/door.json").to_path_buf());
    let parts = CaptureParts {
        inner: build_parts_host(&world.root),
        seen: std::sync::Mutex::new(Vec::new()),
    };

    let make_approval = |oid: OrderId| {
        let aid = cgs::cal::convention::agent::ApprovalId::mint().unwrap();
        let words = "Approve up to 20.00 USD.".to_owned();
        let app = TestApprovals {
            approval: cgs::spend::Approval {
                contract: cgs::CONTRACT,
                id: aid,
                order: Some(oid),
                parent: None,
                ceiling: serde_json::from_value(json!({ "amount": "20.00", "currency": "USD" }))
                    .unwrap(),
                model: None,
                part_share: false,
                words_sha256: cgs::noun::Digest::of(words.as_bytes()),
                source: cgs::spend::Source {
                    session: "test-session".to_owned(),
                    message: "01a2c121-b34e-7d89-b680-2569abbc948c".to_owned(),
                    form: cgs::spend::SaidAs::User,
                    at: cgs::cal::convention::time::Instant::parse("2027-01-04T09:00:00Z").unwrap(),
                },
                recorded_at: cgs::cal::convention::time::Instant::parse("2027-01-04T09:00:00Z")
                    .unwrap(),
            },
            words,
            children: std::sync::Mutex::new(Vec::new()),
        };
        (aid, app)
    };

    // 1. Misspelled figure inputRole fails before batch-1 outlinePart executes.
    let oid1 = OrderId::mint().unwrap();
    let (aid1, approvals1) = make_approval(oid1);
    let bad_input_ord: Order = serde_json::from_value(json!({
        "contract": 1,
        "order": oid1,
        "kind": KIND_REPORT,
        "approval": aid1,
        "limits": { "costLimit": { "amount": "10.00", "currency": "USD" } },
        "brief": {
            "title": "Pre-flight Missing Input",
            "summary": "Must fail before outlinePart spends.",
            "outlinePart": {
                "role": "report-outline",
                "share": { "amount": "4.00", "currency": "USD" },
                "brief": { "topic": "x" }
            },
            "chapters": [
                {
                    "id": "lead",
                    "title": "Lead",
                    "paragraphs": ["Ok body."],
                    "figures": [
                        { "id": "fig", "caption": "Missing", "inputRole": "missing-role" }
                    ]
                }
            ],
            "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
        },
        "requestedAt": "2027-01-04T09:00:00.000Z[UTC]"
    }))
    .unwrap();
    let mut env_inp = world.env_with_parts(&bad_input_ord, &door, &parts);
    env_inp.approvals = &approvals1;
    let err_inp = cgs::kit::run(&Report, &bad_input_ord, &env_inp).unwrap_err();
    assert_eq!(err_inp.code, Code::Invalid, "{err_inp:?}");
    assert!(parts.seen.lock().unwrap().is_empty());

    // 2. Declared part shares ($4 + $4 = $8) exceeding costLimit ($5) refuse before batch-1 runs.
    let oid2 = OrderId::mint().unwrap();
    let (aid2, approvals2) = make_approval(oid2);
    let over_budget_ord: Order = serde_json::from_value(json!({
        "contract": 1,
        "order": oid2,
        "kind": KIND_REPORT,
        "approval": aid2,
        "limits": { "costLimit": { "amount": "5.00", "currency": "USD" } },
        "brief": {
            "title": "Over Budget Parts",
            "summary": "Must refuse total share > costLimit before batch-1 runs.",
            "outlinePart": {
                "role": "report-outline",
                "share": { "amount": "4.00", "currency": "USD" },
                "brief": { "topic": "x" }
            },
            "chapters": [
                {
                    "id": "lead",
                    "title": "Lead",
                    "textPart": {
                        "role": "prose-lead",
                        "share": { "amount": "4.00", "currency": "USD" },
                        "brief": { "topic": "y" }
                    }
                }
            ],
            "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
        },
        "requestedAt": "2027-01-04T09:00:00.000Z[UTC]"
    }))
    .unwrap();
    let mut env_budget = world.env_with_parts(&over_budget_ord, &door, &parts);
    env_budget.approvals = &approvals2;
    let err_budget = cgs::kit::run(&Report, &over_budget_ord, &env_budget).unwrap_err();
    assert_eq!(err_budget.code, Code::Invalid, "{err_budget:?}");
    assert!(parts.seen.lock().unwrap().is_empty());

    // 3. Omitting both approval and costLimit returns Code::NeedsApproval before parts execute.
    let no_approval_ord: Order = serde_json::from_value(json!({
        "contract": 1,
        "order": OrderId::mint().unwrap(),
        "kind": KIND_REPORT,
        "brief": {
            "title": "Unapproved Paid Part",
            "summary": "Must return NeedsApproval cleanly.",
            "outlinePart": {
                "role": "report-outline",
                "share": { "amount": "4.00", "currency": "USD" },
                "brief": { "topic": "x" }
            },
            "chapters": [
                { "id": "lead", "title": "Lead", "paragraphs": ["Plain body."] }
            ],
            "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
        },
        "requestedAt": "2027-01-04T09:00:00.000Z[UTC]"
    }))
    .unwrap();
    let err_na = cgs::kit::run(
        &Report,
        &no_approval_ord,
        &world.env_with_parts(&no_approval_ord, &door, &parts),
    )
    .unwrap_err();
    assert_eq!(err_na.code, Code::NeedsApproval, "{err_na:?}");
    assert!(parts.seen.lock().unwrap().is_empty());
}

#[test]
fn text_passage_strips_duplicate_h1_demotes_subheadings_and_single_sheet_csv_matches_mark() {
    let world = World::new("text-headings-and-csv-mark");
    let tone_entries = BTreeMap::from([(
        "tone".to_owned(),
        json!({
            "piece": "cdst",
            "commit": "6666666666666666666666666666666666666666",
            "digest": "sha256:0000000000000000000000000000000000000000000000000000000000000068",
            "asked": "title-and-swap",
            "resolved": "title-and-swap",
            "about": "AP title casing and word swaps",
            "state": "agreed",
            "fields": [
                { "id": "heading-case", "value": "title-ap" },
                { "id": "prefer-words", "value": ["utilize -> use"] }
            ],
            "words": [],
            "examples": [],
            "references": {}
        }),
    )]);
    let door = crate::common::load_bundle_door(
        &world.root,
        &crate::common::door_with_entries(tone_entries),
    );
    let single_csv = b"Batch,Count\nalpha,10\n".to_vec();
    let parts = build_parts_host_custom(
        &world.root,
        None,
        Some(PartSlot::StandIn(StandInPartGen {
            letter: "t",
            kind: "text.passage",
            role: "text",
            media_type: "text/markdown",
            marks: vec![("paragraph", "p1")],
            bytes: b"# Cache locking rules\n\n```sh\n# shell comment should not lower min heading\necho ok\n```\n\n## Details on systems\n\nWorkers utilize locks.\n"
                .to_vec(),
        })),
        None,
        Some(StandInPartGen {
            letter: "x",
            kind: "table.sheet",
            role: "table",
            media_type: "text/csv",
            marks: vec![("sheet", "Batches"), ("cell-range", "Batches!A1:B2")],
            bytes: single_csv,
        }),
    );

    let ord: Order = serde_json::from_value(json!({
        "contract": 1,
        "order": OrderId::mint().unwrap(),
        "kind": KIND_REPORT,
        "brief": {
            "title": "Systems to rely on",
            "summary": "Verify text passage heading demotion and single-sheet CSV selection.",
            "chapters": [
                {
                    "id": "cache-locking",
                    "title": "Cache locking rules",
                    "textPart": {
                        "role": "prose-locking",
                        "brief": { "topic": "Cache locking" }
                    },
                    "tables": [
                        {
                            "id": "batches",
                            "sheet": "Batches",
                            "caption": "Batch summary",
                            "tablePart": {
                                "role": "tbl-batches",
                                "brief": { "sheets": ["Batches"] }
                            }
                        }
                    ]
                }
            ],
            "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
        },
        "requestedAt": "2027-01-04T09:00:00.000Z[UTC]"
    }))
    .unwrap();
    let out = cgs::kit::run(&Report, &ord, &world.env_with_parts(&ord, &door, &parts)).unwrap();
    assert_eq!(out.state, OrderState::Made, "{:?}", out.reasons);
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
    assert!(md.contains("# Systems to Rely On"), "{md}");
    assert!(md.contains("## Cache Locking Rules"), "{md}");
    assert!(
        !md.lines()
            .any(|l| l.eq_ignore_ascii_case("# Cache locking rules")),
        "duplicate H1 inside chapter must be stripped:\n{md}"
    );
    assert!(
        md.contains("# shell comment should not lower min heading"),
        "fenced shell comment must be preserved verbatim:\n{md}"
    );
    assert!(
        md.contains("### Details on Systems"),
        "nested heading must demote to h3 and follow title-ap:\n{md}"
    );
    assert!(md.contains("Workers use locks."), "{md}");
    assert!(md.contains("| alpha | 10 |"), "{md}");
}
