//! The figures file: comma separated, a header, one line for each figure. The columns are
//! `name`, one for each dimension of the report, `value`, `unit` and `source`, in any order.
//!
//! An empty cell of a dimension means the figure holds for all its values: its [`Place`] does not
//! name that dimension.

use std::collections::{BTreeMap, BTreeSet};

use csv::{ByteRecord, ReaderBuilder, Trim};
use rust_decimal::Decimal;

use crate::rules::{COLUMNS, Rule, is_field_name};
use crate::{Fault, Place, Rules, Style, shown};

/// One figure as handed in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Figure {
    /// The name texts ask for it by.
    pub name: String,
    /// Where it holds: the dimensions its cells name.
    pub place: Place,
    /// The number, exactly as written.
    pub value: Decimal,
    /// Its unit.
    pub unit: String,
    /// Where it comes from. It stays with whoever made the report and goes into no text.
    pub source: String,
    /// The line of the file.
    pub line: u64,
}

/// A checked file: every figure the rules need is there once, and the sums agree.
#[derive(Debug)]
pub struct Figures {
    rules: Rules,
    figures: Vec<Figure>,
}

/// The lines of one figure, found by place.
#[derive(Default)]
struct Counted {
    lines: BTreeMap<Place, usize>,
    /// The sets of dimensions that lines name, so that a point is looked up once for each set
    /// instead of being held against every line.
    shapes: BTreeSet<Vec<String>>,
}

impl Counted {
    /// The lines that hold at a point: those whose whole place is within it. The point names
    /// every dimension the figure is counted by.
    fn holding(&self, point: &Place) -> Vec<usize> {
        self.shapes
            .iter()
            .filter_map(|shape| self.lines.get(&point.cut(shape)).copied())
            .collect()
    }
}

/// A line while it is being checked: its value may be unreadable.
struct Line {
    name: String,
    place: Place,
    value: Option<Decimal>,
    unit: String,
    source: String,
    number: u64,
}

/// Reads a figures file and checks it. `places` are the places the report is made for, such as
/// owner `quince` with shop `alder` in month `2031-05`: a line has to lie at one of them or
/// hold for several, and each figure is needed at every one that it is counted by.
///
/// # Errors
///
/// Every fault of the file at once; wrong rules or a wrong header alone, because nothing below
/// them can be judged.
pub fn read(rules: &Rules, places: &[Place], file: &[u8]) -> Result<Figures, Vec<Fault>> {
    let mut faults = rules.faults();
    faults.extend(place_faults(rules, places));
    if !faults.is_empty() {
        return Err(faults);
    }
    let (mut lines, all_read) = lines(rules, file, &mut faults)?;
    let mut existing = BTreeMap::new();
    for line in &mut lines {
        check_line(rules, line, &mut faults);
        if !exists(places, &line.place, &mut existing) {
            faults.push(Fault::at(
                line.number,
                format!("no place {} exists: check these cells", line.place),
            ));
        }
    }
    let counted = lay_out(rules, &lines, &mut faults);
    faults.sort_by_key(|fault| fault.lines.first().copied().unwrap_or(u64::MAX));
    // With a line that could not be read at all, "missing" might only mean that line.
    if all_read {
        check_needed(rules, places, &lines, &counted, &mut faults);
    }
    check_sums(rules, places, &lines, &counted, &mut faults);
    if !faults.is_empty() {
        return Err(faults);
    }
    let figures = lines
        .drain(..)
        .filter_map(|line| {
            Some(Figure {
                value: line.value?,
                name: line.name,
                place: line.place,
                unit: line.unit,
                source: line.source,
                line: line.number,
            })
        })
        .collect();
    Ok(Figures {
        rules: rules.clone(),
        figures,
    })
}

fn place_faults(rules: &Rules, places: &[Place]) -> Vec<Fault> {
    if places.is_empty() {
        return vec![Fault::new(
            "no place exists: hand in the places the report is made for",
        )];
    }
    let named: BTreeSet<&String> = places.iter().flat_map(|place| place.0.keys()).collect();
    let mut faults: Vec<Fault> = named
        .iter()
        .filter(|dimension| !rules.dimensions.contains_key(**dimension))
        .map(|dimension| {
            Fault::new(format!(
                "the places name `{dimension}`, which is no dimension of the report"
            ))
        })
        .collect();
    // Without this a figure counted by a dimension no place names would be needed nowhere,
    // and a file without it would pass.
    for (name, rule) in &rules.figure {
        if needed(rule, places).is_empty() {
            faults.push(Fault::new(format!(
                "{name} is counted by {}, and no place that exists names all of it",
                rule.by.join(", ")
            )));
        }
    }
    faults
}

/// The points at which a figure is needed: each place that exists, cut to what it is counted by.
fn needed(rule: &Rule, places: &[Place]) -> BTreeSet<Place> {
    places
        .iter()
        .map(|place| place.cut(&rule.by))
        .filter(|point| point.0.len() == rule.by.len())
        .collect()
}

/// Whether some place that exists has all this one names. The places are cut to each set of
/// dimensions once: a file of thousands of lines is not held against thousands of places each.
fn exists(
    places: &[Place],
    place: &Place,
    known: &mut BTreeMap<Vec<String>, BTreeSet<Place>>,
) -> bool {
    let shape: Vec<String> = place.0.keys().cloned().collect();
    known
        .entry(shape)
        .or_insert_with_key(|shape| places.iter().map(|p| p.cut(shape)).collect())
        .contains(place)
}

/// The lines that could be read, and whether that is all of them.
fn lines(
    rules: &Rules,
    file: &[u8],
    faults: &mut Vec<Fault>,
) -> Result<(Vec<Line>, bool), Vec<Fault>> {
    let mut all_read = true;
    let mut reader = ReaderBuilder::new()
        .has_headers(false)
        // A wrong number of cells is reported below, with its line and in our words.
        .flexible(true)
        .trim(Trim::All)
        .from_reader(file);
    let mut records = reader.byte_records();
    let header = match records.next() {
        Some(Ok(record)) => text(&record).map_err(|fault| vec![fault])?,
        Some(Err(error)) => return Err(vec![Fault::at(1, error.to_string())]),
        None => Vec::new(),
    };
    let columns = columns(rules, &header)?;
    let mut lines = Vec::new();
    for record in records {
        let record = match record {
            Ok(record) => record,
            Err(error) => {
                faults.push(Fault::new(format!(
                    "the file cannot be read further: {error}"
                )));
                all_read = false;
                break;
            }
        };
        let number = record.position().map_or(0, csv::Position::line);
        let cells = match text(&record) {
            Ok(cells) => cells,
            Err(fault) => {
                faults.push(fault);
                all_read = false;
                continue;
            }
        };
        if cells.len() != header.len() {
            faults.push(Fault::at(
                number,
                format!(
                    "{} cells where the header has {} columns",
                    cells.len(),
                    header.len()
                ),
            ));
            all_read = false;
            continue;
        }
        let cell = |column: &str| cells[columns[column]].clone();
        let value = cell("value");
        lines.push(Line {
            name: cell("name"),
            place: rules
                .dimensions
                .keys()
                .map(|d| (d.clone(), cell(d)))
                .filter(|(_, v)| !v.is_empty())
                .collect(),
            value: match decimal(&value) {
                Ok(value) => Some(value),
                Err(message) => {
                    faults.push(Fault::at(number, message));
                    None
                }
            },
            unit: cell("unit"),
            source: cell("source"),
            number,
        });
    }
    Ok((lines, all_read))
}

fn text(record: &ByteRecord) -> Result<Vec<String>, Fault> {
    let line = record.position().map_or(1, csv::Position::line);
    record
        .iter()
        .map(|cell| {
            std::str::from_utf8(cell)
                .map(str::to_owned)
                .map_err(|_| Fault::at(line, "not UTF-8 text: save the file as UTF-8"))
        })
        .collect()
}

/// Where each column stands. The header has to name exactly the columns of the report.
fn columns<'a>(
    rules: &'a Rules,
    header: &'a [String],
) -> Result<BTreeMap<&'a str, usize>, Vec<Fault>> {
    let mut wanted = vec!["name"];
    wanted.extend(rules.dimensions.keys().map(String::as_str));
    wanted.extend(COLUMNS.iter().skip(1));
    let all = wanted.join(", ");
    let mut found = BTreeMap::new();
    let mut faults = Vec::new();
    for (i, column) in header.iter().enumerate() {
        if !wanted.contains(&column.as_str()) {
            faults.push(Fault::at(
                1,
                format!("column `{column}` is not one of this file's: {all}"),
            ));
        } else if found.insert(column.as_str(), i).is_some() {
            faults.push(Fault::at(
                1,
                format!("column `{column}` stands twice: keep one"),
            ));
        }
    }
    for column in &wanted {
        if !found.contains_key(column) {
            faults.push(Fault::at(1, format!("column `{column}` is missing: {all}")));
        }
    }
    if faults.is_empty() {
        Ok(found)
    } else {
        Err(faults)
    }
}

/// Digits, at most one point with digits on both sides, at most a minus in front. A thousands
/// mark or a decimal comma would be read differently from country to country.
fn decimal(value: &str) -> Result<Decimal, String> {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let unsigned = value.strip_prefix('-').unwrap_or(value);
    let plain = match unsigned.split_once('.') {
        Some((whole, part)) => digits(whole) && digits(part),
        None => digits(unsigned),
    };
    if !plain {
        return Err(format!(
            "value \"{value}\" is no plain decimal: write 4312.7 for 4'312.7"
        ));
    }
    // `from_str_exact` refuses what would have to be rounded to be held.
    Decimal::from_str_exact(value).map_err(|_| {
        format!("value \"{value}\" has more digits than can be held exactly: hand in at most 28")
    })
}

fn check_line(rules: &Rules, line: &mut Line, faults: &mut Vec<Fault>) {
    let mut fault = |message: String| faults.push(Fault::at(line.number, message));
    let name = &line.name;
    let rule = rules.figure.get(name);
    if !is_field_name(name) {
        fault(format!(
            "\"{name}\" cannot be a field's name: a letter, then letters, digits, `.`, `_` or `-`"
        ));
    } else if rule.is_none() {
        let known: Vec<&str> = rules.figure.keys().map(String::as_str).collect();
        fault(format!(
            "no rule for figure `{name}`: the rules have {}",
            known.join(", ")
        ));
    }
    if line.unit.is_empty() {
        fault("no unit: write it".to_owned());
    }
    if line.source.is_empty() {
        fault("no source: say where the number comes from".to_owned());
    }
    if let Some(rule) = rule {
        if !line.unit.is_empty() && line.unit != rule.unit {
            fault(format!(
                "{name} is in {} by its rule, this line says {}: nothing is converted, hand it in in {}",
                rule.unit, line.unit, rule.unit
            ));
            // In another unit it is not a number a sum can be made of.
            line.value = None;
        }
        for dimension in line.place.0.keys().filter(|d| !rule.by.contains(d)) {
            let by = if rule.by.is_empty() {
                "nothing".to_owned()
            } else {
                rule.by.join(", ")
            };
            fault(format!(
                "{name} is counted by {by}: leave `{dimension}` empty"
            ));
        }
    }
}

/// The lines of each figure by place; a line that repeats another's place is reported and left
/// out.
fn lay_out(rules: &Rules, lines: &[Line], faults: &mut Vec<Fault>) -> BTreeMap<String, Counted> {
    let mut counted: BTreeMap<String, Counted> = rules
        .figure
        .keys()
        .map(|name| (name.clone(), Counted::default()))
        .collect();
    for (i, line) in lines.iter().enumerate() {
        let (Some(figure), Some(rule)) =
            (counted.get_mut(&line.name), rules.figure.get(&line.name))
        else {
            continue;
        };
        // A dimension the figure is not counted by was reported above and plays no part.
        let place = line.place.cut(&rule.by);
        if let Some(first) = figure.lines.get(&place) {
            faults.push(Fault::between(
                lines[*first].number,
                line.number,
                format!("{} at {place} is handed in twice: keep one", line.name),
            ));
            continue;
        }
        figure.shapes.insert(place.0.keys().cloned().collect());
        figure.lines.insert(place, i);
    }
    counted
}

/// Each figure once at every point where it is needed.
fn check_needed(
    rules: &Rules,
    places: &[Place],
    lines: &[Line],
    counted: &BTreeMap<String, Counted>,
    faults: &mut Vec<Fault>,
) {
    for (name, figure) in counted {
        // Two lines that overlap do so at many points; once is enough to say it.
        let mut said = BTreeSet::new();
        for point in needed(&rules.figure[name], places) {
            match figure.holding(&point).as_slice() {
                [] => faults.push(Fault::new(format!(
                    "{name} is missing at {point}: add a line"
                ))),
                [_] => {}
                [first, second, ..] => {
                    let pair = (lines[*first].number, lines[*second].number);
                    let pair = (pair.0.min(pair.1), pair.0.max(pair.1));
                    if said.insert(pair) {
                        faults.push(Fault::between(
                            pair.0,
                            pair.1,
                            format!(
                                "both hold for {name} at {point}: keep one, or fill the empty cell"
                            ),
                        ));
                    }
                }
            }
        }
    }
}

/// A total agrees with its parts, exactly and before any rounding.
fn check_sums(
    rules: &Rules,
    places: &[Place],
    lines: &[Line],
    counted: &BTreeMap<String, Counted>,
    faults: &mut Vec<Fault>,
) {
    // The one value at a point. Where there is none or several, that is already a fault, and
    // the sum cannot be judged.
    let value = |name: &str, point: &Place| -> Option<(Decimal, u64)> {
        match counted.get(name)?.holding(point).as_slice() {
            [i] => Some((lines[*i].value?, lines[*i].number)),
            _ => None,
        }
    };
    for (total, part) in &rules.sum {
        for point in needed(&rules.figure[total], places) {
            let Some((said, line)) = value(total, &point) else {
                continue;
            };
            // The parts: every place that exists under the total's place.
            let under: Vec<Place> = places
                .iter()
                .filter(|place| point.within(place))
                .cloned()
                .collect();
            let mut added = Some(Decimal::ZERO);
            for at in needed(&rules.figure[part], &under) {
                added = added.and_then(|sum| sum.checked_add(value(part, &at)?.0));
            }
            if let Some(added) = added
                && added != said
            {
                faults.push(Fault::at(
                    line,
                    format!(
                        "{total} at {point} says {said}, {part} adds up to {added} there: one of them is wrong"
                    ),
                ));
            }
        }
    }
}

impl Figures {
    /// Every figure, in the order of the file.
    #[must_use]
    pub fn all(&self) -> &[Figure] {
        &self.figures
    }

    /// A figure as finished text: rounded once to the digits of its rule, with its unit.
    ///
    /// # Errors
    ///
    /// A language without number marks, a figure these rules do not know, or a number too
    /// long to show with its digits.
    pub fn show(&self, figure: &Figure, style: &Style) -> Result<String, Fault> {
        let rule = self
            .rules
            .figure
            .get(&figure.name)
            .ok_or_else(|| Fault::new(format!("no rule for figure `{}`", figure.name)))?;
        shown(figure.value, rule.digits, &figure.unit, style)
    }
}
