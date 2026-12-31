use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

use cgs::CONTRACT;
use cgs::middle::conform::{GeneratorRun, conform_generator};
use cgs::noun::{Declaration, Determinism, KindDecl, Styles};
use serde_json::{Value, json};

use crate::common::temp_dir;

struct Cleanup(std::path::PathBuf);
impl Drop for Cleanup {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn conform_generator_passes_ordinary_orders() {
    let bin = env!("CARGO_BIN_EXE_cgsr");
    let _own_bin = env!("CARGO_BIN_EXE_cgsr-own");
    let orders_dir = Path::new("orders");
    let door_path = Path::new("tests/it/fixtures/door.json");

    let count = std::fs::read_dir(orders_dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .count();
    assert!(
        (8..=12).contains(&count),
        "expected 8..=12 orders in orders/, found {count}"
    );

    let work = Cleanup(temp_dir("conform-routes"));
    let needed = [
        "outline.plan",
        "text.passage",
        "graphic.chart",
        "graphic.diagram",
        "graphic.icon",
        "graphic.card",
        "graphic.markup",
        "table.sheet",
    ];
    let dummy_part = work.0.join("dummy-part");
    let decl = serde_json::to_string(&Declaration {
        contract: CONTRACT,
        letter: "t".to_owned(),
        version: "0.1.0".to_owned(),
        kinds: needed
            .iter()
            .map(|k| KindDecl {
                kind: (*k).to_owned(),
                brief: json!({ "type": "object" }),
                styles: Styles::none(),
                presets: BTreeMap::new(),
                determinism: Determinism::Repeatable,
                needs: Vec::new(),
                marks: Vec::new(),
                rough: true,
            })
            .collect(),
        checks: Vec::new(),
    })
    .unwrap();
    std::fs::write(
        &dummy_part,
        format!(
            "#!/bin/sh\ncase \"$1\" in\n  declaration) printf '%s\\n' '{}' ;;\n  *) exit 1 ;;\nesac\n",
            decl.replace('\'', "'\\''")
        ),
    )
    .unwrap();
    std::fs::set_permissions(&dummy_part, std::fs::Permissions::from_mode(0o755)).unwrap();

    let routes_path = work.0.join("routes.json");
    let route_entries: Vec<Value> = needed
        .iter()
        .enumerate()
        .map(|(i, k)| {
            let st = work.0.join(format!("part-store-{i}"));
            std::fs::create_dir_all(&st).unwrap();
            json!({"kind": k, "program": dummy_part, "store": st})
        })
        .collect();
    std::fs::write(&routes_path, serde_json::to_vec(&route_entries).unwrap()).unwrap();

    let findings = conform_generator(&GeneratorRun {
        program: Path::new(bin),
        orders: orders_dir,
        door: door_path,
        pieces: None,
        clients: None,
        campaigns: None,
        routes: Some(&routes_path),
        tools: Some(Path::new("tools")),
        cai: None,
    })
    .unwrap();
    assert!(
        findings.is_empty(),
        "cgs conform --generator findings: {findings:#?}"
    );

    let out = Command::new(bin)
        .args([
            "conform",
            "--generator",
            bin,
            "--door",
            door_path.to_str().unwrap(),
            "--routes",
            routes_path.to_str().unwrap(),
            orders_dir.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "cgsr conform failed:\n{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}
