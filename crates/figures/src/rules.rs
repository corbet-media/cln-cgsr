//! What the report says about its figures, as plain data: the part of `report.toml` this crate
//! reads. Other keys of that file belong to others and are passed over.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use rust_decimal::Decimal;
use serde::Deserialize;
use serde::de::{self, Deserializer, Visitor};

use crate::Fault;

/// The columns every file has; a dimension cannot be called like one of them.
pub(crate) const COLUMNS: [&str; 4] = ["name", "value", "unit", "source"];
/// The most digits after the point an exact decimal holds.
const MOST_DIGITS: u32 = 28;

/// The rules of the figures of one report.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Rules {
    /// The dimensions of the report: the file has one column for each. The word beside a name
    /// (open or locked for the reader) is kept and not used here.
    pub dimensions: BTreeMap<String, String>,
    /// The figures, by name.
    #[serde(default)]
    pub figure: BTreeMap<String, Rule>,
    /// Totals that have to agree with their parts: the total's name, and the name of the figure
    /// that adds up to it over every place under the total's place.
    #[serde(default)]
    pub sum: BTreeMap<String, String>,
}

/// The rule of one figure.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
// A misspelled key would otherwise be a rule that silently does nothing.
#[serde(deny_unknown_fields)]
pub struct Rule {
    /// What a reader calls it.
    pub label: String,
    /// The unit the file has to give it in; nothing is converted.
    pub unit: String,
    /// Digits after the point when shown.
    pub digits: u32,
    /// The dimensions it is counted by. It is needed once at every combination of their values
    /// that exists, and a line may name no other dimension: a total for each owner that also
    /// named a shop would be a different figure.
    pub by: Vec<String>,
    /// A change of more than this percent of the value before asks why. See [`crate::moved`].
    #[serde(default, deserialize_with = "exact")]
    pub why_relative: Option<Decimal>,
    /// A change of more than this, in the figure's own unit, asks why.
    #[serde(default, deserialize_with = "exact")]
    pub why_by: Option<Decimal>,
}

/// A whole number or a decimal in quotes. A bare decimal is refused: the reader of the file has
/// already turned it into a binary float, which is not the number that was written.
fn exact<'de, D: Deserializer<'de>>(input: D) -> Result<Option<Decimal>, D::Error> {
    struct Exact;
    impl Visitor<'_> for Exact {
        type Value = Option<Decimal>;

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("a whole number or a decimal in quotes")
        }

        fn visit_i64<E: de::Error>(self, v: i64) -> Result<Self::Value, E> {
            Ok(Some(Decimal::from(v)))
        }

        fn visit_u64<E: de::Error>(self, v: u64) -> Result<Self::Value, E> {
            Ok(Some(Decimal::from(v)))
        }

        fn visit_f64<E: de::Error>(self, v: f64) -> Result<Self::Value, E> {
            Err(E::custom(format!("write \"{v}\" in quotes")))
        }

        fn visit_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> {
            Decimal::from_str_exact(v)
                .map(Some)
                .map_err(|_| E::custom(format!("\"{v}\" is no plain decimal")))
        }
    }
    input.deserialize_any(Exact)
}

/// A name that can stand in a field of a text: a letter, then letters, digits, `.`, `_`, `-`.
pub(crate) fn is_field_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

impl Rules {
    /// What is wrong with the rules themselves; empty when nothing is. [`crate::read`] says
    /// the same before it looks at a file. On its own it serves whoever checks a report's rules
    /// before there are figures, and names the file the rules stand in.
    #[must_use]
    pub fn faults(&self) -> Vec<Fault> {
        let mut faults = Vec::new();
        for dimension in self.dimensions.keys() {
            if COLUMNS.contains(&dimension.as_str()) {
                faults.push(Fault::new(format!(
                    "a dimension is called `{dimension}`, which is taken: give it another name"
                )));
            }
        }
        for (name, rule) in &self.figure {
            if !is_field_name(name) {
                faults.push(Fault::new(format!(
                    "figure.{name} cannot be a field's name: a letter, then letters, digits, `.`, `_` or `-`"
                )));
            }
            if rule.unit.trim().is_empty() {
                faults.push(Fault::new(format!(
                    "figure.{name} has no unit: write one, for a plain count too, such as unit = \"meals\""
                )));
            }
            if rule.digits > MOST_DIGITS {
                faults.push(Fault::new(format!(
                    "figure.{name} asks for {} digits: at most {MOST_DIGITS} can be held",
                    rule.digits
                )));
            }
            // Below 0, a figure that did not move at all would ask.
            for (key, limit) in [("why_relative", rule.why_relative), ("why_by", rule.why_by)] {
                if limit.is_some_and(|limit| limit < Decimal::ZERO) {
                    faults.push(Fault::new(format!(
                        "figure.{name} has a {key} below 0: write 0 or more"
                    )));
                }
            }
            let mut seen = BTreeSet::new();
            for dimension in &rule.by {
                if !self.dimensions.contains_key(dimension) {
                    faults.push(Fault::new(format!(
                        "figure.{name} is counted by `{dimension}`, which is no dimension of the report"
                    )));
                }
                if !seen.insert(dimension) {
                    faults.push(Fault::new(format!(
                        "figure.{name} is counted by `{dimension}` twice: name it once"
                    )));
                }
            }
        }
        for (total, part) in &self.sum {
            match (self.figure.get(total), self.figure.get(part)) {
                (Some(_), Some(_)) if total == part => faults.push(Fault::new(format!(
                    "{total} cannot be the sum of itself: name the figure of its parts"
                ))),
                (Some(a), Some(b)) if a.unit != b.unit => faults.push(Fault::new(format!(
                    "{total} is in {}, its parts {part} in {}: a sum needs one unit",
                    a.unit, b.unit
                ))),
                (a, b) => {
                    for (name, rule) in [(total, a), (part, b)] {
                        if rule.is_none() {
                            faults.push(Fault::new(format!(
                                "the sum of {total} names {name}, and there is no figure.{name}"
                            )));
                        }
                    }
                }
            }
        }
        faults
    }
}
