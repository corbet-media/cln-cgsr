use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use cgs::cal::convention::agent::{Context, IdempotencyKey};
use cgs::cal::convention::envelope::{Actor, Cause};
use cgs::cal::convention::external::External;
use cgs::door::Door;
use cgs::kit::{Check, Env, Generator, Made, MadeOutput, Make, Outcome};
use cgs::noun::{By, Declaration, Determinism, KindDecl, Order, OrderId, Rights, Styles};
use cgs::parts::{LocalParts, Parts};
use cgs::sink::MemorySink;
use cgs::store::{FsStore, OrderState, Store as _};
use cgs::tools::CliTools;
use cgsr::brief::KIND_REPORT;
use cgsr::generator::Report;
use serde_json::{Map, Value, json};

pub fn temp_dir(label: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let p = std::env::temp_dir().join(format!("cgsr-it-{label}-{}-{id}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

struct NullPartGen(&'static str, &'static str);

impl Generator for NullPartGen {
    fn declaration(&self) -> Declaration {
        Declaration {
            contract: cgs::CONTRACT,
            letter: self.0.to_owned(),
            version: "0.1.0".to_owned(),
            kinds: vec![KindDecl {
                kind: self.1.to_owned(),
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
        Ok(Made {
            outputs: vec![MadeOutput {
                role: "text".to_owned(),
                bytes: b"stub".to_vec(),
                media_type: "text/plain".to_owned(),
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
            settings: Map::new(),
            prompt: None,
            seed: None,
            by: By::CODE,
            used_fields: BTreeMap::new(),
            not_followed: Vec::new(),
            adjustments: Vec::new(),
            check_results: Vec::new(),
            marks: Vec::new(),
        })
    }
}

pub fn default_parts(root: &Path) -> LocalParts {
    LocalParts::new()
        .route(
            "outline.plan",
            root.join("part-o"),
            root.join("part-store-o"),
            NullPartGen("o", "outline.plan"),
        )
        .route(
            "text.passage",
            root.join("part-t"),
            root.join("part-store-t"),
            NullPartGen("t", "text.passage"),
        )
        .route(
            "graphic.chart",
            root.join("part-g1"),
            root.join("part-store-g1"),
            NullPartGen("g", "graphic.chart"),
        )
        .route(
            "graphic.diagram",
            root.join("part-g2"),
            root.join("part-store-g2"),
            NullPartGen("g", "graphic.diagram"),
        )
        .route(
            "graphic.icon",
            root.join("part-g3"),
            root.join("part-store-g3"),
            NullPartGen("g", "graphic.icon"),
        )
        .route(
            "graphic.card",
            root.join("part-g4"),
            root.join("part-store-g4"),
            NullPartGen("g", "graphic.card"),
        )
        .route(
            "graphic.markup",
            root.join("part-g5"),
            root.join("part-store-g5"),
            NullPartGen("g", "graphic.markup"),
        )
        .route(
            "table.sheet",
            root.join("part-x"),
            root.join("part-store-x"),
            NullPartGen("x", "table.sheet"),
        )
}

pub struct World {
    pub root: PathBuf,
    pub store: FsStore,
    pub sink: MemorySink,
    pub parts: LocalParts,
    pub tools: CliTools,
}

impl World {
    pub fn new(label: &str) -> Self {
        let root = temp_dir(label);
        let store = FsStore::new(root.join("store"));
        let sink = MemorySink::default();
        let parts = default_parts(&root);
        let tools = CliTools::new()
            .with_letter("r")
            .with_program("own", env!("CARGO_BIN_EXE_cgsr-own"));
        Self {
            root,
            store,
            sink,
            parts,
            tools,
        }
    }

    pub fn env<'a>(&'a self, order: &Order, door: &'a dyn Door) -> Env<'a> {
        let mut env = Env::new(
            &self.store,
            &self.sink,
            door,
            Context {
                actor: Actor::rule("cgs.r.test"),
                cause: Cause::Outside(External::new("test", "it", "run").unwrap()),
                run: None,
                key: IdempotencyKey::new(&format!("it/{}", order.order)).unwrap(),
            },
        );
        env.parts = Some(&self.parts);
        env.tools = Some(&self.tools);
        env
    }

    pub fn env_with_parts<'a>(
        &'a self,
        order: &Order,
        door: &'a dyn Door,
        parts: &'a dyn Parts,
    ) -> Env<'a> {
        let mut env = self.env(order, door);
        env.parts = Some(parts);
        env
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

pub fn make_order(brief: Value) -> Order {
    serde_json::from_value(json!({
        "contract": 1,
        "order": OrderId::mint().unwrap(),
        "kind": KIND_REPORT,
        "brief": brief,
        "requestedAt": "2027-01-04T09:00:00.000Z[UTC]"
    }))
    .unwrap()
}

pub fn run_with_door(order: &Order, door: &dyn Door) -> (Value, String) {
    let (outcome, plan, md) = run_outcome_with_door(order, door);
    assert_eq!(outcome.state, OrderState::Made, "{outcome:#?}");
    (plan, md)
}

pub fn run_outcome_with_door(order: &Order, door: &dyn Door) -> (Outcome, Value, String) {
    let world = World::new("run");
    let report = Report;
    let outcome = cgs::kit::run(&report, order, &world.env(order, door)).unwrap();
    assert_eq!(outcome.state, OrderState::Made, "{outcome:#?}");
    let at = outcome.creations[0];
    let chain = world
        .store
        .chain_of(at.creation, at.version)
        .unwrap()
        .unwrap();
    let info = world
        .store
        .info(at.creation, cgs::store::VersionQuery::Version(at.version))
        .unwrap();
    let bytes = world
        .store
        .read_blob(&info.outputs[0].descriptor.digest, 0, None)
        .unwrap();
    let md = String::from_utf8(bytes).unwrap();
    let plan = chain
        .step
        .iter()
        .find_map(|s| match s {
            cgs::chain::Step::Make { settings, .. } => settings.get("reportPlan").cloned(),
            _ => None,
        })
        .unwrap();
    (outcome, plan, md)
}

fn normalize_field(val: &mut Value) {
    if let Some(obj) = val.as_object_mut() {
        obj.entry("level".to_owned())
            .or_insert_with(|| Value::String("entry".to_owned()));
        obj.entry("about".to_owned())
            .or_insert_with(|| Value::String(String::new()));
    }
}

fn normalize_entry_value(entry: &mut Value) {
    if let Some(obj) = entry.as_object_mut() {
        if let Some(fields) = obj.get_mut("fields").and_then(Value::as_array_mut) {
            for f in fields {
                normalize_field(f);
            }
        }
        if let Some(parts) = obj.get_mut("parts").and_then(Value::as_array_mut) {
            for p in parts {
                if let Some(pobj) = p.as_object_mut() {
                    pobj.entry("level".to_owned())
                        .or_insert_with(|| Value::String("entry".to_owned()));
                    pobj.entry("about".to_owned())
                        .or_insert_with(|| Value::String(String::new()));
                    if let Some(pfields) = pobj.get_mut("fields").and_then(Value::as_array_mut) {
                        for f in pfields {
                            normalize_field(f);
                        }
                    }
                }
            }
        }
        if let Some(refs) = obj.get_mut("references").and_then(Value::as_object_mut) {
            for r in refs.values_mut() {
                normalize_entry_value(r);
            }
        }
    }
}

pub fn door_with_entries(mut entries: BTreeMap<String, Value>) -> Value {
    for entry in entries.values_mut() {
        normalize_entry_value(entry);
    }
    let base: Value =
        serde_json::from_str(include_str!("fixtures/door.json")).expect("valid door fixture");
    let mut obj = base.as_object().unwrap().clone();
    obj.insert(
        "entries".to_owned(),
        Value::Object(entries.into_iter().collect()),
    );
    Value::Object(obj)
}

pub fn load_bundle_door(dir: &Path, bundle: &Value) -> cgs::door::FileDoor {
    let p = dir.join("bundle.json");
    std::fs::write(&p, serde_json::to_vec_pretty(bundle).unwrap()).unwrap();
    cgs::door::FileDoor::new(p)
}
