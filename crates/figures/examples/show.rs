//! Prints a figures file as a table, or its faults.
//!
//! ```sh
//! d=crates/figures/examples/data
//! cargo run -p cgsr_figures --example show -- $d/report.toml $d/places.toml $d/2031-05.csv en ' ' 5
//! ```
//!
//! The last three words: the language of the numbers, what stands between number and unit, and
//! the number of digits from which a number is grouped.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fmt::Write;
use std::process::ExitCode;

use cgsr_figures::{Place, Rules, Style, read};
use serde::Deserialize;

#[derive(Deserialize)]
struct Places {
    place: Vec<BTreeMap<String, String>>,
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match run(&arguments) {
        Ok(table) => {
            print!("{table}");
            ExitCode::SUCCESS
        }
        Err(faults) => {
            eprintln!("{faults}");
            ExitCode::FAILURE
        }
    }
}

fn run(arguments: &[String]) -> Result<String, String> {
    let [rules, places, figures, language, between, group_from] = arguments else {
        return Err(
            "usage: show <report.toml> <places.toml> <figures.csv> <language> <between> <group from>"
                .into(),
        );
    };
    let group_from = group_from
        .parse()
        .map_err(|_| format!("`{group_from}` is no number of digits"))?;
    let load = |path: &str| std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"));
    let rules: Rules = toml::from_str(&load(rules)?).map_err(|e| format!("{rules}: {e}"))?;
    let places: Places = toml::from_str(&load(places)?).map_err(|e| format!("{places}: {e}"))?;
    let places: Vec<Place> = places.place.into_iter().map(Place).collect();
    let file = std::fs::read(figures).map_err(|e| format!("{figures}: {e}"))?;
    let figures = read(&rules, &places, &file).map_err(|faults| {
        let lines: Vec<String> = faults.iter().map(ToString::to_string).collect();
        lines.join("\n")
    })?;
    let style = Style {
        language: language.clone(),
        between: between.clone(),
        group_from,
    };
    let mut rows = vec![["name", "place", "shown", "source"].map(str::to_owned)];
    for figure in figures.all() {
        rows.push([
            figure.name.clone(),
            figure.place.to_string(),
            figures.show(figure, &style).map_err(|e| e.to_string())?,
            figure.source.clone(),
        ]);
    }
    let width: Vec<usize> = (0..4)
        .map(|i| rows.iter().map(|r| r[i].chars().count()).max().unwrap_or(0))
        .collect();
    let mut table = String::new();
    for [name, place, text, source] in &rows {
        let [w0, w1, w2] = [width[0], width[1], width[2]];
        writeln!(table, "{name:<w0$}  {place:<w1$}  {text:>w2$}  {source}")
            .map_err(|e| e.to_string())?;
    }
    Ok(table)
}
