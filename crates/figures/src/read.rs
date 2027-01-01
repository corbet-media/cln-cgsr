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

/// What a page shows where there is no number: a figure that somebody said there is none of, and
/// the value before where an earlier period never had the figure. A dash, so that it is not taken
/// for a value or for nothing at all.
pub const NO_NUMBER: &str = "\u{2013}";

/// A figure of which there is no number, said on purpose: its line has an empty value and says in
/// its source why. It is settled, not open: a report may go out with it. It is among no figures,
/// so nothing compares it or asks why it moved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoNumber {
    /// The figure's name.
    pub name: String,
    /// Where it holds, as [`Figure::place`]: the cells of its line, or for a total that no line
    /// gives the point it is needed at.
    pub place: Place,
    /// Why there is none: the source of its line, or for a total over a part without a number
    /// that part's.
    pub source: String,
    /// The line that says so.
    pub line: u64,
}

/// A checked file: every figure the rules need is there once, and the sums agree.
#[derive(Debug)]
// `figures` is what they are.
#[allow(clippy::struct_field_names)]
pub struct Figures {
    rules: Rules,
    places: Vec<Place>,
    figures: Vec<Figure>,
    without: Vec<NoNumber>,
    open: Vec<Open>,
    left_out: Vec<LeftOut>,
}

/// A figure that is not settled, at one of the points where it is needed: no line gives it, it is
/// a total that does not agree with its parts, or a total with a part that is not settled. Nothing
/// else about a file is open; anything else that is wrong refuses it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Open {
    /// The figure's name.
    pub name: String,
    /// The point: each dimension the figure is counted by, with its value.
    pub place: Place,
    /// What is not settled about it.
    pub why: Unsettled,
    /// What is wrong and what to do, with the total's line where there is one.
    pub fault: Fault,
}

/// What keeps a figure from being settled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unsettled {
    /// No line gives it.
    Missing,
    /// It is a total that is not the sum of its parts.
    Disagrees,
    /// It is a total with a part that is open: it could not be held against anything, so it is
    /// as open as the part, and so is every total above it.
    Part,
}

/// A line of an earlier period's file that today's rules or places know nothing of, such as a
/// shop that has closed since. It is among no figures, so nothing shows or compares it. It is
/// listed, so that whoever reads the file can be told: a misspelt name looks the same.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeftOut {
    /// The file line.
    pub line: u64,
    /// The figure's name as the line gives it.
    pub name: String,
    /// What today knows nothing of.
    pub unknown: Unknown,
    /// Whether it still counts in the totals of its file, as it did then.
    pub counted: bool,
}

/// What today's rules or places do not know about a line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unknown {
    /// The rules have no figure of this name.
    Figure,
    /// No place has this value along this dimension.
    Value {
        /// The dimension, such as `shop`.
        dimension: String,
        /// What the line names there.
        value: String,
    },
    /// Each value is known, and no place has them together: a shop that has changed its owner.
    Together(Place),
}

/// Why a file was not read by [`read_open`]: what is wrong with it, and what would have been
/// open in it besides, so that both can be said at once.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    /// Every fault of the file.
    pub faults: Vec<Fault>,
    /// What is not settled, as far as a faulty file lets it be told.
    pub open: Vec<Open>,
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

/// The lines of a file as the sums are made from them.
#[derive(Clone, Copy)]
struct Read<'a> {
    lines: &'a [Line],
    counted: &'a BTreeMap<String, Counted>,
    /// Lines of an earlier file at places today knows nothing of, by their index.
    gone: &'a BTreeSet<usize>,
    /// Lines with something wrong of their own, by their index.
    unsound: &'a BTreeSet<usize>,
}

impl Read<'_> {
    /// The one value at a point. Where there is none or several, that is already a fault or
    /// open, and the sum cannot be judged.
    fn value(&self, name: &str, point: &Place) -> Option<(Decimal, usize)> {
        match self.counted.get(name)?.holding(point).as_slice() {
            [i] => Some((self.lines[*i].value?, *i)),
            _ => None,
        }
    }
}

/// A line while it is being checked: its value may be unreadable.
struct Line {
    name: String,
    place: Place,
    value: Option<Decimal>,
    /// The value cell is empty, which says there is no number; not so a cell that cannot be read.
    empty: bool,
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
/// them can be judged. A figure that is missing and a total that does not agree are faults here:
/// whoever shows them as open reads with [`read_open`].
pub fn read(rules: &Rules, places: &[Place], file: &[u8]) -> Result<Figures, Vec<Fault>> {
    let (mut faults, open) = match read_open(rules, places, file) {
        Ok(figures) if figures.open.is_empty() => return Ok(figures),
        Ok(figures) => (Vec::new(), figures.open),
        Err(refused) => (refused.faults, refused.open),
    };
    for open in open {
        // One line can hold at several points; it is said once. A total over an open part is
        // not a fault of its own: the part is.
        if open.why != Unsettled::Part && !faults.contains(&open.fault) {
            faults.push(open.fault);
        }
    }
    Err(faults)
}

/// Like [`read`], for a draft: a figure that no line gives and a total that is not the sum of
/// its parts do not refuse the file. They are listed in [`Figures::open`], with every total above
/// them, and such a total is not among [`Figures::all`], so that it is shown and compared
/// nowhere.
///
/// # Errors
///
/// Every other fault of the file.
pub fn read_open(rules: &Rules, places: &[Place], file: &[u8]) -> Result<Figures, Refused> {
    judged(rules, places, None, file)
}

/// Like [`read_open`], for the file of an earlier period held against today's rules and places.
/// It is as it was then and nobody corrects it by hand:
///
/// - What it never speaks of was not there yet, and nothing is open about it. A place naming a
///   value that no line names, such as a shop that has opened since, is not one of its places; a
///   figure that no line gives, such as one the report did not have yet, is not missing.
/// - What today knows nothing of, such as a shop that has closed since or a figure the report no
///   longer has, is among no figures and listed in [`Figures::left_out`]. A line of a closed shop
///   still counts in the totals of the file. Where it does not say whose total it counted in, such
///   as a closed shop where totals are by owner, those totals are taken as the file says them.
///
/// `along` is the dimension of the periods, whose cells may be left empty. A line of another
/// period stays a fault.
///
/// # Errors
///
/// As [`read_open`].
pub fn read_earlier(
    rules: &Rules,
    places: &[Place],
    along: &str,
    file: &[u8],
) -> Result<Figures, Refused> {
    judged(rules, places, Some(along), file)
}

/// The places of `places` that the lines speak of. A dimension that no line names at all says
/// nothing about any of its values.
// Each value for itself, though a shop that changed its owner is then reported as missing: asking
// for the two on one line would show a dash for a forgotten line, without a word.
fn spoken(places: &[Place], along: &str, lines: &[Line]) -> Vec<Place> {
    let mut named: BTreeMap<&String, BTreeSet<&String>> = BTreeMap::new();
    for (dimension, value) in lines.iter().flat_map(|line| &line.place.0) {
        named.entry(dimension).or_default().insert(value);
    }
    places
        .iter()
        .filter(|place| {
            place.0.iter().all(|(dimension, value)| {
                dimension == along
                    || named
                        .get(dimension)
                        .is_none_or(|values| values.contains(value))
            })
        })
        .cloned()
        .collect()
}

/// What is unknown about a line's place that no place of today has; `None` when that is its
/// period, which makes it a line of another file.
fn unknown(places: &[Place], along: &str, place: &Place) -> Option<Unknown> {
    if let Some(period) = place.0.get(along)
        && !places.iter().any(|p| p.0.get(along) == Some(period))
    {
        return None;
    }
    let value = place.0.iter().find(|(dimension, value)| {
        *dimension != along && !places.iter().any(|p| p.0.get(*dimension) == Some(*value))
    });
    Some(match value {
        Some((dimension, value)) => Unknown::Value {
            dimension: dimension.clone(),
            value: value.clone(),
        },
        None => Unknown::Together(place.clone()),
    })
}

/// The file checked; `earlier` is the dimension of the periods when it is read as an earlier
/// period's.
fn judged(
    rules: &Rules,
    places: &[Place],
    earlier: Option<&str>,
    file: &[u8],
) -> Result<Figures, Refused> {
    let refused = |faults| Refused {
        faults,
        open: Vec::new(),
    };
    let mut faults = rules.faults();
    faults.extend(place_faults(rules, places));
    if !faults.is_empty() {
        return Err(refused(faults));
    }
    let (mut lines, all_read) = lines(rules, file, &mut faults).map_err(refused)?;
    let mut left_out = Vec::new();
    if earlier.is_some() {
        // A figure the report no longer has. A name no figure could have is still a fault.
        lines.retain(|line| {
            let gone = is_field_name(&line.name) && !rules.figure.contains_key(&line.name);
            if gone {
                left_out.push(LeftOut {
                    line: line.number,
                    name: line.name.clone(),
                    unknown: Unknown::Figure,
                    counted: false,
                });
            }
            !gone
        });
    }
    let (gone, unsound) = check_lines(
        rules,
        places,
        earlier,
        &mut lines,
        (&mut faults, &mut left_out),
    );
    left_out.sort_by_key(|left| left.line);
    let counted = lay_out(rules, &lines, &mut faults);
    // A line is judged against every place, what has to be there only against these.
    let there = earlier.map_or_else(|| places.to_vec(), |along| spoken(places, along, &lines));
    faults.sort_by_key(|fault| fault.lines.first().copied().unwrap_or(u64::MAX));
    let read = Read {
        lines: &lines,
        counted: &counted,
        gone: &gone,
        unsound: &unsound,
    };
    let (none, without) = without_number(rules, &there, &read, earlier, &mut faults);
    let mut open = Vec::new();
    // With a line that could not be read at all, "missing" might only mean that line.
    if all_read {
        check_needed(
            rules,
            (&there, earlier.is_some()),
            &read,
            &none,
            &mut faults,
            &mut open,
        );
    }
    let disputed = check_sums(rules, &there, (&read, &none), earlier, &mut open);
    if !faults.is_empty() {
        return Err(Refused { faults, open });
    }
    let figures = lines
        .drain(..)
        .enumerate()
        .filter(|(i, _)| !disputed.contains(i) && !gone.contains(i))
        .filter_map(|(_, line)| {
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
        places: there,
        figures,
        without,
        open,
        left_out,
    })
}

/// Says what is wrong with each line by itself and with its place. Returns, by their index, the
/// lines of an earlier file at places today knows nothing of, and those with something wrong of
/// their own.
fn check_lines(
    rules: &Rules,
    places: &[Place],
    earlier: Option<&str>,
    lines: &mut [Line],
    (faults, left_out): (&mut Vec<Fault>, &mut Vec<LeftOut>),
) -> (BTreeSet<usize>, BTreeSet<usize>) {
    let mut existing = BTreeMap::new();
    // The lines of an earlier file at places today knows nothing of, by their index.
    let mut gone = BTreeSet::new();
    // The lines with something wrong of their own, by their index.
    let mut unsound = BTreeSet::new();
    for (i, line) in lines.iter_mut().enumerate() {
        if !check_line(rules, line, faults) {
            unsound.insert(i);
        }
        if exists(places, &line.place, &mut existing) {
            continue;
        }
        match earlier.and_then(|along| unknown(places, along, &line.place)) {
            Some(unknown) => {
                gone.insert(i);
                left_out.push(LeftOut {
                    line: line.number,
                    name: line.name.clone(),
                    unknown,
                    counted: rules.sum.values().any(|part| *part == line.name),
                });
            }
            None => faults.push(Fault::at(
                line.number,
                format!("no place {} exists: check these cells", line.place),
            )),
        }
    }
    (gone, unsound)
}

fn place_faults(rules: &Rules, places: &[Place]) -> Vec<Fault> {
    if places.is_empty() {
        return vec![Fault::new(
            "no place exists: hand in the places the report is made for",
        )];
    }
    let named: BTreeSet<&String> = places.iter().flat_map(|place| place.0.keys()).collect();
    // A figure counted by a dimension that no place names is needed nowhere: its list is empty.
    // A caller that forgot one of its own is told of every line that names it.
    named
        .iter()
        .filter(|dimension| !rules.dimensions.contains_key(**dimension))
        .map(|dimension| {
            Fault::new(format!(
                "the places name `{dimension}`, which is no dimension of the report"
            ))
        })
        .collect()
}

/// The points at which a figure is needed: each place that exists, cut to what it is counted by.
pub(crate) fn needed(rule: &Rule, places: &[Place]) -> BTreeSet<Place> {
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
        let empty = value.is_empty();
        lines.push(Line {
            name: cell("name"),
            place: rules
                .dimensions
                .keys()
                .filter(|d| columns.contains_key(d.as_str()))
                .map(|d| (d.clone(), cell(d)))
                .filter(|(_, v)| !v.is_empty())
                .collect(),
            value: match (!empty).then(|| decimal(&value)) {
                Some(Ok(value)) => Some(value),
                Some(Err(message)) => {
                    faults.push(Fault::at(number, message));
                    None
                }
                None => None,
            },
            empty,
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
    // A dimension no figure is counted by has nothing to say in any line: its column may be left
    // out. Every other one has to be there, or a forgotten one would read as "for all of them".
    let needless =
        |column: &str| rules.dimensions.contains_key(column) && !counts_by(rules, column);
    for column in &wanted {
        if !found.contains_key(column) && !needless(column) {
            faults.push(Fault::at(1, format!("column `{column}` is missing: {all}")));
        }
    }
    if faults.is_empty() {
        Ok(found)
    } else {
        Err(faults)
    }
}

/// Whether any figure is counted by `dimension`.
pub(crate) fn counts_by(rules: &Rules, dimension: &str) -> bool {
    rules
        .figure
        .values()
        .any(|figure| figure.by.iter().any(|by| by == dimension))
}

/// Digits, at most one point with digits on both sides, at most a minus in front. A thousands
/// mark or a decimal comma would be read differently from country to country.
pub(crate) fn decimal(value: &str) -> Result<Decimal, String> {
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

/// Says what is wrong with the line by itself; `true` when nothing is.
fn check_line(rules: &Rules, line: &mut Line, faults: &mut Vec<Fault>) -> bool {
    let said = faults.len();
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
            "there is no figure `{name}`: the figures are {}",
            known.join(", ")
        ));
    }
    // Without a number there is nothing to be in a unit.
    if line.unit.is_empty() && !line.empty {
        let unit = rule.map_or("it", |rule| rule.unit.as_str());
        fault(format!("no unit: write {unit}"));
    }
    if line.source.is_empty() {
        fault(if line.empty {
            "no value: write the number, or say in `source` why there is none".to_owned()
        } else {
            "no source: say where the number comes from".to_owned()
        });
    }
    if let Some(rule) = rule {
        if !line.unit.is_empty() && line.unit != rule.unit {
            fault(format!(
                "{name} is in {}, this line says {}: nothing is converted, hand it in in {}",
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
    faults.len() == said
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
    (places, earlier): (&[Place], bool),
    read: &Read,
    none: &Nones,
    faults: &mut Vec<Fault>,
    open: &mut Vec<Open>,
) {
    let lines = read.lines;
    for (name, figure) in read.counted {
        // A figure an earlier period never gives was not one of its figures.
        if earlier && figure.lines.is_empty() {
            continue;
        }
        // Two lines that overlap do so at many points; once is enough to say it.
        let mut said = BTreeSet::new();
        for point in needed(&rules.figure[name], places) {
            match figure.holding(&point).as_slice() {
                // A total over a part without a number has none, with or without a line.
                [] if none.contains_key(&(name.clone(), point.clone())) => {}
                [] => open.push(Open {
                    fault: Fault::new(missing(name, &point, earlier)),
                    name: name.clone(),
                    place: point,
                    why: Unsettled::Missing,
                }),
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

/// Where a line at a place today knows nothing of stands to a total at `point`.
enum Stands {
    Under,
    Elsewhere,
    /// The line does not name what the total is for, and no place says it.
    Unsaid,
}

fn stands(line: &Place, point: &Place, along: Option<&str>) -> Stands {
    let mut stands = Stands::Under;
    // Its period is this file's: one of another is a fault.
    for (dimension, value) in point.0.iter().filter(|(d, _)| Some(d.as_str()) != along) {
        match line.0.get(dimension) {
            Some(named) if named != value => return Stands::Elsewhere,
            Some(_) => {}
            None => stands = Stands::Unsaid,
        }
    }
    stands
}

/// An earlier file is held against today's places and cannot say that something stood somewhere
/// else then, so what is said of it names that possibility too.
const MOVED: &str = "such as a shop that has changed its owner since";

/// What is said of a figure that no line gives.
fn missing(name: &str, point: &Place, earlier: bool) -> String {
    let or = if earlier {
        format!(", unless it stood somewhere else then, {MOVED}")
    } else {
        "; where there is no number, leave `value` empty and say why in `source`".to_owned()
    };
    format!("{name} is missing at {point}: add a line{or}")
}

/// What is said of a total that is not the sum of its parts.
fn disagrees(sums: &str, earlier: bool) -> String {
    let or = if earlier {
        format!(", or the parts stood somewhere else then, {MOVED}")
    } else {
        String::new()
    };
    format!("{sums}: one of them is wrong{or}")
}

/// The points without a number, by figure: why, and the line that says so.
type Nones = BTreeMap<(String, Place), (String, u64)>;

/// The figures without a number: those whose line says so, and every total over one of these,
/// which has none either. A total given all the same is a fault. Returns them by point, and as
/// they are listed: a line once, and each point of a total that no line gives.
fn without_number(
    rules: &Rules,
    places: &[Place],
    read: &Read,
    along: Option<&str>,
    faults: &mut Vec<Fault>,
) -> (Nones, Vec<NoNumber>) {
    // A line with a fault of its own says nothing: the file is refused for it.
    let said = |i: &usize| read.lines[*i].empty && !read.unsound.contains(i);
    let mut none = Nones::new();
    let mut listed = Vec::new();
    for (i, line) in read.lines.iter().enumerate() {
        if said(&i) && !read.gone.contains(&i) && rules.figure.contains_key(&line.name) {
            listed.push(NoNumber {
                name: line.name.clone(),
                place: line.place.clone(),
                source: line.source.clone(),
                line: line.number,
            });
        }
    }
    for (name, figure) in read.counted {
        for point in needed(&rules.figure[name], places) {
            if let [i] = figure.holding(&point).as_slice()
                && said(i)
            {
                let line = &read.lines[*i];
                none.insert((name.clone(), point), (line.source.clone(), line.number));
            }
        }
    }
    // Totals may be parts of totals: until no further one is found.
    loop {
        let known = none.len();
        for (total, part) in &rules.sum {
            // A total an earlier period never gives was not one of its figures.
            let never = read
                .counted
                .get(total)
                .is_some_and(|total| total.lines.is_empty());
            if along.is_some() && never {
                continue;
            }
            for point in needed(&rules.figure[total], places) {
                let key = (total.clone(), point.clone());
                if none.contains_key(&key) {
                    continue;
                }
                let under = parts(rules, places, part, &point);
                let below = under.iter().find_map(|at| {
                    let (why, line) = none.get(&(part.clone(), at.clone()))?;
                    Some((format!("{part} at {at}"), why.clone(), *line))
                });
                // A closed shop of an earlier period counts in the totals it stood under.
                let below = below.or_else(|| {
                    let closed = read.gone.iter().find(|i| {
                        let line = &read.lines[**i];
                        line.name == *part
                            && said(i)
                            && matches!(stands(&line.place, &point, along), Stands::Under)
                    })?;
                    let line = &read.lines[*closed];
                    let at = format!("{part} at {}", line.place);
                    Some((at, line.source.clone(), line.number))
                });
                let Some((below, why, line)) = below else {
                    continue;
                };
                match read.counted.get(total).map(|c| c.holding(&point)) {
                    Some(held) if !held.is_empty() => {
                        let given = &read.lines[held[0]];
                        if !given.empty {
                            faults.push(Fault::at(
                                given.number,
                                format!(
                                    "{total} at {point} is given a number, though {below} has none (line {line}): leave its `value` empty too and say why in `source`, or hand in a figure of its own that says what it counts"
                                ),
                            ));
                        }
                    }
                    _ => listed.push(NoNumber {
                        name: total.clone(),
                        place: point.clone(),
                        source: why.clone(),
                        line,
                    }),
                }
                none.insert(key, (why, line));
            }
        }
        if none.len() == known {
            break;
        }
    }
    (none, listed)
}

/// A total agrees with its parts, exactly and before any rounding. A total that does not, or
/// that has an open part, is open; the lines that give one are returned, by their index. `gone`
/// are the lines of an earlier file at places today knows nothing of: they count as parts, and
/// are no totals to check.
fn check_sums(
    rules: &Rules,
    places: &[Place],
    (read, none): (&Read, &Nones),
    along: Option<&str>,
    open: &mut Vec<Open>,
) -> BTreeSet<usize> {
    let Read {
        lines,
        gone,
        unsound,
        ..
    } = *read;
    let mut out = Out::new();
    // A part with a fault of its own is not added: "one of them is wrong" about a sum made of
    // it would only send the reader after a total that may well be right.
    let sound = |name: &str, point: &Place| {
        read.value(name, point)
            .filter(|(_, index)| !unsound.contains(index))
    };
    for (total, part) in &rules.sum {
        for point in needed(&rules.figure[total], places) {
            // Without a number there is no sum to hold it against, and one given all the same
            // is a fault of its own.
            if none.contains_key(&(total.clone(), point.clone())) {
                continue;
            }
            let Some((said, index)) = read.value(total, &point) else {
                continue;
            };
            let mut added = parts(rules, places, part, &point)
                .iter()
                .try_fold(Decimal::ZERO, |sum, at| sum.checked_add(sound(part, at)?.0));
            for (i, line) in gone.iter().map(|i| (i, &lines[*i])) {
                if line.name != *part {
                    continue;
                }
                added = match stands(&line.place, &point, along) {
                    Stands::Under if unsound.contains(i) => None,
                    Stands::Under => added.and_then(|sum| sum.checked_add(line.value?)),
                    Stands::Elsewhere => added,
                    // It may be in this total or not: the total is taken as the file says it.
                    Stands::Unsaid => None,
                };
            }
            if let Some(added) = added
                && added != said
            {
                let sums =
                    format!("{total} at {point} says {said}, {part} adds up to {added} there");
                let fault = Fault::at(lines[index].number, disagrees(&sums, along.is_some()));
                out.insert(index, (Unsettled::Disagrees, fault.clone()));
                open.push(Open {
                    name: total.clone(),
                    place: point,
                    why: Unsettled::Disagrees,
                    fault,
                });
            }
        }
    }
    spread(rules, places, (read, none), &mut out, open);
    out.into_keys().collect()
}

/// The lines that are not to be used, by their index, each with what is said about it.
type Out = BTreeMap<usize, (Unsettled, Fault)>;

/// What is open spreads: to every point a line that is left out holds at, and to every total
/// over an open part. Until nothing more becomes open, because totals may be parts of totals.
fn spread(
    rules: &Rules,
    places: &[Place],
    (read, none): (&Read, &Nones),
    out: &mut Out,
    open: &mut Vec<Open>,
) {
    loop {
        let known = open.len();
        for (total, part) in &rules.sum {
            // A total no line gives is missing or, in an earlier period, not there at all.
            if read
                .counted
                .get(total)
                .is_some_and(|total| total.lines.is_empty())
            {
                continue;
            }
            for point in needed(&rules.figure[total], places) {
                let is_open = |name: &str, point: &Place| {
                    open.iter()
                        .any(|one| one.name == name && one.place == *point)
                };
                // One without a number is settled, whatever else is open below it.
                if is_open(total, &point) || none.contains_key(&(total.clone(), point.clone())) {
                    continue;
                }
                let line = read.value(total, &point).map(|(_, index)| index);
                let found = line.and_then(|index| out.get(&index).cloned()).or_else(|| {
                    let below = parts(rules, places, part, &point)
                        .into_iter()
                        .find(|at| is_open(part, at))?;
                    let message =
                        format!("{total} at {point} cannot be checked: {part} at {below} is open");
                    let fault = line.map_or_else(
                        || Fault::new(message.clone()),
                        |index| Fault::at(read.lines[index].number, message.clone()),
                    );
                    Some((Unsettled::Part, fault))
                });
                if let Some((why, fault)) = found {
                    if let Some(index) = line {
                        out.entry(index).or_insert_with(|| (why, fault.clone()));
                    }
                    open.push(Open {
                        name: total.clone(),
                        place: point,
                        why,
                        fault,
                    });
                }
            }
        }
        if open.len() == known {
            break;
        }
    }
}

/// The points of the parts of a total at `point`: every place that exists under it.
pub(crate) fn parts(rules: &Rules, places: &[Place], part: &str, point: &Place) -> BTreeSet<Place> {
    let under: Vec<Place> = places
        .iter()
        .filter(|place| point.within(place))
        .cloned()
        .collect();
    needed(&rules.figure[part], &under)
}

impl Figures {
    /// The places it was read for: those that existed then.
    #[must_use]
    pub fn places(&self) -> &[Place] {
        &self.places
    }

    /// What is not settled; empty for a file read by [`read`].
    #[must_use]
    pub fn open(&self) -> &[Open] {
        &self.open
    }

    /// The lines of an earlier period's file that are among no figures, in the file's order;
    /// empty unless it was read by [`read_earlier`].
    #[must_use]
    pub fn left_out(&self) -> &[LeftOut] {
        &self.left_out
    }

    /// The figures of which there is no number, said on purpose; none of them is in
    /// [`Figures::all`] or open.
    #[must_use]
    pub fn without_number(&self) -> &[NoNumber] {
        &self.without
    }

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
            .ok_or_else(|| Fault::new(format!("there is no figure `{}`", figure.name)))?;
        shown(figure.value, rule.digits, &figure.unit, style)
    }
}
