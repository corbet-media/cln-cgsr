//! `cgsr-own`: built-in report formatting tool binary answering `facts` and
//! `build --plan <plan.json> --out <dir>` over the shared `cgsr` library.

#![forbid(unsafe_code)]

use cgs::tools::program::Out;
use cgs::{Refusal, Result};
use cgsr::plan::{ToolBuildPlan, ToolBuildResult};
use cgsr::render::render_build_plan;
use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    cgs::tools::program::main("cgsr-own", include_str!("tool.toml"), build)
}

fn build(plan: &[u8], _: &Path, out: &mut Out<'_>) -> Result<()> {
    let build_plan: ToolBuildPlan = serde_json::from_slice(plan)
        .map_err(|e| Refusal::invalid(format!("invalid build plan JSON: {e}")))?;
    if build_plan.contract != cgs::CONTRACT {
        return Err(Refusal::invalid(format!(
            "unsupported build plan contract {} (expected {})",
            build_plan.contract,
            cgs::CONTRACT
        )));
    }

    let (markdown, marks, body_words) = render_build_plan(&build_plan);

    let document_path = "document.md".to_owned();
    out.write(&document_path, markdown.as_bytes())?;

    let result = ToolBuildResult {
        document_path,
        marks,
        body_words,
        settings: Default::default(),
    };
    out.result(&result)
}
