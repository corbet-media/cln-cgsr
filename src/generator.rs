//! The `cgsr` implementation of `cgs::kit::Generator`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use cgs::descriptions::Uses;
use cgs::kit::{Check, Generator, Made, MadeOutput, Make};
use cgs::noun::{By, Declaration, Determinism, KindDecl, MarkDecl, MarkKind, Styles};
use cgs::tools::ToolCatalog;
use cgs::{CONTRACT, Refusal, Result};
use cgs_design::LeftOut;
use serde_json::{Map, json};

use crate::brief::{self, KIND_REPORT};
use crate::checks;
use crate::plan::{self, ToolBuildResult};

pub const USES_TOML: &str = include_str!("../uses.toml");
pub const MISTAKES_MD: &str = include_str!("../skill/mistakes.md");
pub const TOOLS_DEFAULT_TOML: &str = include_str!("../tools/default.toml");
pub const TOOL_OWN_TOML: &str = include_str!("../tools/own/tool.toml");

struct TempWorkDir(PathBuf);

impl TempWorkDir {
    fn new(label: &str) -> Result<Self> {
        #[cfg(unix)]
        use std::os::unix::fs::DirBuilderExt as _;

        static NEXT: AtomicU64 = AtomicU64::new(0);
        let base = std::env::temp_dir();
        loop {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = base.join(format!("cgsr-{label}-{}-{id}", std::process::id()));
            let mut builder = std::fs::DirBuilder::new();
            #[cfg(unix)]
            builder.mode(0o700);
            match builder.create(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => {
                    return Err(Refusal::unavailable(format!("{}: {e}", path.display())));
                }
            }
        }
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempWorkDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Code-joining analytical report generator (`report.document`).
pub struct Report;

impl Generator for Report {
    fn declaration(&self) -> Declaration {
        Declaration {
            contract: CONTRACT,
            letter: "r".to_owned(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            kinds: vec![KindDecl {
                kind: KIND_REPORT.to_owned(),
                brief: brief::schema_for(KIND_REPORT).expect("valid report brief schema"),
                styles: Styles::none(),
                presets: BTreeMap::new(),
                determinism: Determinism::Repeatable,
                // List all five concrete graphic.* kinds alongside outline.plan, text.passage, and
                // table.sheet so both `conform` (wildcard-aware) and `kit` (`contains`) accept them.
                needs: vec![
                    "outline.plan".to_owned(),
                    "text.passage".to_owned(),
                    "graphic.chart".to_owned(),
                    "graphic.diagram".to_owned(),
                    "graphic.icon".to_owned(),
                    "graphic.card".to_owned(),
                    "graphic.markup".to_owned(),
                    "table.sheet".to_owned(),
                ],
                marks: vec![
                    MarkDecl::new("chapter", MarkKind::Place),
                    MarkDecl::new("figure", MarkKind::Place).with_sometimes(),
                    MarkDecl::new("table", MarkKind::Place).with_sometimes(),
                ],
                rough: true,
            }],
            checks: checks::declared(),
        }
    }

    fn corrects_itself(&self) -> bool {
        false
    }

    fn uses(&self) -> Result<Option<Uses>> {
        Uses::from_toml(USES_TOML).map(Some)
    }

    fn tools(&self) -> Result<Option<ToolCatalog>> {
        ToolCatalog::from_texts(TOOLS_DEFAULT_TOML, &[("own", TOOL_OWN_TOML)]).map(Some)
    }

    fn mistakes(&self) -> Result<Option<String>> {
        Ok(Some(MISTAKES_MD.to_owned()))
    }

    fn build_commit(&self) -> Option<&'static str> {
        option_env!("CGS_BUILD_COMMIT")
    }

    fn checks(&self) -> Vec<Box<dyn Check>> {
        checks::all()
    }

    fn assemble(&self, make: &Make<'_>) -> Result<Made> {
        if make.order.kind != KIND_REPORT {
            return Err(Refusal::invalid(format!(
                "cgsr makes no kind {:?}",
                make.order.kind
            )));
        }

        let tc = make
            .tool
            .ok_or_else(|| Refusal::unavailable("no tool selected for report assembly"))?;

        let style = checks::style_of(make, make.entries);
        style.colours.refuse_contradictions()?;

        let brief = brief::ReportBrief::from_map(&make.order.brief, make.order.rough)?;
        let rights = brief.rights.to_cgs_rights();

        let mut compiled = plan::compile(make, &style)?;
        let work_dir = TempWorkDir::new("tool")?;
        let built = tc.build(&compiled.build_plan, work_dir.path())?;
        let res: ToolBuildResult = built.parse_result()?;
        let document_bytes = built.read_file(&res.document_path)?;
        compiled.build_plan.report.total_words = res.body_words;

        let lang = make
            .order
            .language
            .clone()
            .or_else(|| style.tone_language_tag().map(str::to_owned))
            .unwrap_or_else(|| "und".to_owned());

        let alt = match compiled.brief_alt {
            Some(map) if !map.is_empty() => map,
            _ => BTreeMap::from([(
                lang,
                format!(
                    "{}: {}",
                    compiled.build_plan.report.title, compiled.build_plan.report.summary
                ),
            )]),
        };

        let mut settings = Map::new();
        for (k, v) in res.settings {
            settings.insert(k, v);
        }
        settings.insert("rough".to_owned(), json!(make.order.rough));
        settings.insert("description".to_owned(), json!(style.description_name));
        settings.insert("parts".to_owned(), json!(compiled.build_plan.report.parts));
        settings.insert("reportPlan".to_owned(), json!(compiled.build_plan.report));
        if !style.person_words.is_empty() {
            settings.insert("personWords".to_owned(), json!(style.person_words));
        }

        let mut made = Made {
            outputs: vec![MadeOutput {
                role: "document".to_owned(),
                bytes: document_bytes,
                media_type: "text/markdown".to_owned(),
                pixels: None,
                duration_ms: None,
            }],
            alt,
            captions: Vec::new(),
            language: make
                .order
                .language
                .clone()
                .or_else(|| style.tone_language_tag().map(str::to_owned)),
            rights,
            people: compiled.people,
            settings,
            prompt: None,
            seed: None,
            by: By::CODE,
            used_fields: style.used_fields,
            not_followed: style.not_followed,
            // Root records open/unrun `cdsq` checks in `openChecks`/`unprovenChecks`;
            // `cgsr` outputs plain Markdown and shows no colours.
            adjustments: style.colours.adjustments(&[]),
            check_results: Vec::new(),
            marks: res.marks,
        };
        // The order brings the words. A described length that they do not have changes nothing in
        // the document, so nothing is made again; the length is left out and told.
        let ((), left) = LeftOut::make(
            make.entries,
            &["outline.size", "outline.part-size"],
            |_| Ok(()),
            |(), entries| checks::length_faults(&made, make, entries),
        )?;
        if left != LeftOut::default() {
            let kept = checks::style_of(make, &left.without(make.entries));
            made.used_fields = kept.used_fields;
            made.not_followed = kept.not_followed;
            left.tell(make.entries, &mut made.not_followed);
            left.note(&mut made.settings);
        }
        Ok(made)
    }
}
