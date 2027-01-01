//! An office's export made into a figures file: one line for each entry with a column for each
//! figure becomes one line for each figure. It writes our file and does not replace it: the
//! figures file stays what a report is made from, and a person reads it and adds to it.
//!
//! All it calculates is a total the export does not have, and only from every one of its parts.

use std::collections::{BTreeMap, BTreeSet};

use csv::{ReaderBuilder, StringRecord, Trim};
use rust_decimal::Decimal;

use crate::read::{counts_by, decimal, needed, parts};
use crate::{Fault, ListFault, Lists, Place, Rules};

/// The key of `[columns]` that names what is not taken.
const IGNORE: &str = "ignore";
/// The key of `[columns]` that shows how the export writes numbers.
const NUMBERS: &str = "numbers";
/// The key of `[columns]` that says which word the row of totals has.
const TOTAL_ROW: &str = "total_row";
/// Ways to write 1234.5, to offer for a number that is not plain. The one with the fewest marks
/// that reads a number stands first.
const WRITTEN: [&str; 5] = ["1'234.5", "1,234.5", "1234,5", "1.234,5", "1 234,5"];

/// Which column of an export is what, by the header it has there.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Columns {
    /// The header by the name of the dimension or figure that stands under it.
    named: BTreeMap<String, String>,
    /// The headers that are passed over, so that no column is left out without a word.
    ignore: BTreeSet<String>,
    /// How the export writes numbers, with the example that says so; `None` for plain decimals.
    numbers: Option<(Numbers, String)>,
    /// The word that stands in an entry's column of the row of totals.
    total_row: Option<String>,
}

/// How a number is written, told from one example of it and never guessed from the numbers
/// themselves: `1.234` is more than a thousand in one export and little more than one in another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Numbers {
    /// What stands between the thousands.
    between: Option<char>,
    decimal: char,
}

impl Default for Numbers {
    fn default() -> Self {
        Self {
            between: None,
            decimal: '.',
        }
    }
}

/// The one of two signs that a person takes for the same.
fn same(c: char) -> char {
    match c {
        '\u{2019}' => '\'',
        '\u{a0}' | '\u{202f}' | '\u{2007}' => ' ',
        c => c,
    }
}

fn digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

impl Numbers {
    /// From one thousand two hundred and thirty-four, with or without decimals.
    fn of(example: &str) -> Option<Self> {
        let example: String = example.trim().chars().map(same).collect();
        let rest = example.strip_prefix('1')?;
        let between = rest.chars().next().filter(|c| "' ,.".contains(*c));
        let rest = between.map_or(rest, |mark| &rest[mark.len_utf8()..]);
        let mut rest = rest.strip_prefix("234")?.chars();
        let decimal = match rest.next() {
            // No decimals shown: a point, unless the point stands between the thousands.
            None if between == Some('.') => ',',
            None => '.',
            Some(mark @ ('.' | ',')) if Some(mark) != between && digits(rest.as_str()) => mark,
            Some(_) => return None,
        };
        Some(Self { between, decimal })
    }

    /// A number written so as a plain decimal; `None` when it is not written so. Thousands
    /// stand in groups of three or not apart at all, the first group never begins with a 0 (`0,125`
    /// is an eighth and no hundred and twenty-five), and no mark stands in the decimals.
    fn plain(self, written: &str) -> Option<String> {
        let written: String = written.chars().map(same).collect();
        let (sign, number) = match written.strip_prefix('-') {
            Some(number) => ("-", number),
            None => ("", written.as_str()),
        };
        let (whole, decimals) = match number.split_once(self.decimal) {
            Some((whole, decimals)) => (whole, Some(decimals)),
            None => (number, None),
        };
        let groups: Vec<&str> = match self.between {
            Some(mark) => whole.split(mark).collect(),
            None => vec![whole],
        };
        let apart = groups.len() > 1
            && (groups[0].len() > 3
                || groups[0].starts_with('0')
                || groups[1..].iter().any(|group| group.len() != 3));
        if apart || !groups.iter().all(|group| digits(group)) || !decimals.is_none_or(digits) {
            return None;
        }
        let decimals = decimals.map_or_else(String::new, |decimals| format!(".{decimals}"));
        Some(format!("{sign}{}{decimals}", groups.concat()))
    }
}

/// Whether a cell without an example reads two ways: `3.655` is a plain decimal, and also how
/// an office that sets a point between the thousands writes 3655. Taken wrong it is a thousand
/// times off and still looks like a number.
fn two_ways(cell: &str) -> bool {
    let cell = cell.strip_prefix('-').unwrap_or(cell);
    cell.split_once('.').is_some_and(|(whole, part)| {
        // Nobody writes 125 as `0.125`.
        let whole_group = digits(whole) && whole.len() <= 3 && !whole.starts_with('0');
        whole_group && part.len() == 3 && digits(part)
    })
}

/// What to say of a cell that is no number as the export is said to write them. It never reads
/// it as one: where it could be two numbers, both are named.
fn no_number(cell: &str, numbers: Option<&(Numbers, String)>) -> String {
    let said = |example: &str| format!("numbers = {}", toml::Value::from(example));
    if let Some((_, example)) = numbers {
        return format!(
            "\"{cell}\" is not written like {} under [columns]",
            said(example)
        );
    }
    if two_ways(cell) {
        let thousands = cell.replace('.', "");
        return format!(
            "\"{cell}\" reads two ways: say under [columns] how the export writes numbers, {} if it means {thousands}, or {} if it means {cell}",
            said("1.234"),
            said("1234.567")
        );
    }
    let mut readings: Vec<(String, &str)> = Vec::new();
    for example in WRITTEN {
        let read = Numbers::of(example).and_then(|numbers| numbers.plain(cell));
        if let Some(read) = read
            && !readings.iter().any(|(known, _)| *known == read)
        {
            readings.push((read, example));
        }
    }
    match readings.as_slice() {
        [] => format!("\"{cell}\" is no number"),
        [(_, example)] => format!(
            "\"{cell}\" is no plain decimal: if the export writes its numbers like this, say so under [columns]: {}",
            said(example)
        ),
        several => {
            let several: Vec<String> = several
                .iter()
                .map(|(read, example)| format!("{} if it means {read}", said(example)))
                .collect();
            format!(
                "\"{cell}\" is no plain decimal: say under [columns] how the export writes numbers, {}",
                several.join(", or ")
            )
        }
    }
}

impl Columns {
    /// Reads the `columns` table of `table`:
    ///
    /// ```toml
    /// [columns]
    /// shop = "Branch"
    /// takings = "Takings (EUR)"
    /// ignore = ["Month"]
    /// numbers = "1'234.5"
    /// total_row = "Total"
    /// ```
    ///
    /// `numbers` is one thousand two hundred and thirty-four as the export writes it, with or
    /// without decimals; without it the numbers are plain decimals. `total_row` is the word that
    /// stands in the entry's column of a row of totals for all together.
    ///
    /// A table without one names nothing, and [`take`] then says each line to write.
    ///
    /// # Errors
    ///
    /// Every fault at once.
    pub fn read(table: &toml::Table, rules: &Rules) -> Result<Self, Vec<ListFault>> {
        let mut columns = Self::default();
        let mut faults = Vec::new();
        let mut fault = |at: &str, message: String| {
            let at = if at.is_empty() {
                "columns".to_owned()
            } else {
                format!("columns.{at}")
            };
            faults.push(ListFault { at, message });
        };
        let written = match table.get("columns") {
            None => return Ok(columns),
            Some(value) => value.as_table(),
        };
        let Some(written) = written else {
            fault("", "write a table: [columns]".to_owned());
            return Err(faults);
        };
        let mut headers = BTreeSet::new();
        for (key, says) in [
            (NUMBERS, "how the export writes numbers"),
            (TOTAL_ROW, "which row holds the totals"),
        ] {
            if rules.dimensions.contains_key(key) || rules.figure.contains_key(key) {
                fault(
                    key,
                    format!("says here {says}: give the figure of that name another"),
                );
            }
        }
        for (key, value) in written {
            if key == TOTAL_ROW {
                match value.as_str().map(str::trim) {
                    Some(word) if !word.is_empty() => columns.total_row = Some(word.to_owned()),
                    _ => fault(
                        key,
                        "write the word that stands in that row: total_row = \"Total\"".to_owned(),
                    ),
                }
                continue;
            }
            if key == NUMBERS {
                let example = value.as_str().unwrap_or_default();
                match Numbers::of(example) {
                    Some(numbers) => columns.numbers = Some((numbers, example.to_owned())),
                    None => fault(
                        key,
                        format!(
                            "{value} does not read as 1234: write one thousand two hundred and thirty-four as the export does, such as \"1'234.5\", \"1.234,5\" or \"1 234,5\""
                        ),
                    ),
                }
                continue;
            }
            let dimension = rules.dimensions.contains_key(key);
            let figure = rules.figure.contains_key(key);
            if let (IGNORE, Some(list)) = (key.as_str(), value.as_array()) {
                for header in list {
                    match header.as_str() {
                        Some(header) => {
                            columns.ignore.insert(header.trim().to_owned());
                        }
                        None => fault(key, format!("{header} is no header: write it in quotes")),
                    }
                }
            } else if key == IGNORE && !dimension && !figure {
                fault(key, "write a list: ignore = [\"..\"]".to_owned());
            } else if !dimension && !figure {
                let message = format!("there is no figure and no dimension `{key}`");
                fault(key, message);
            } else if let Some(header) = value.as_str() {
                if !headers.insert(header.trim()) {
                    fault(key, format!("\"{header}\" is named twice"));
                }
                columns.named.insert(key.clone(), header.trim().to_owned());
            } else {
                fault(key, "write the column's header in quotes".to_owned());
            }
        }
        for header in columns
            .ignore
            .iter()
            .filter(|h| headers.contains(h.as_str()))
        {
            fault(
                IGNORE,
                format!("\"{header}\" is named and ignored: one of the two"),
            );
        }
        if faults.is_empty() {
            Ok(columns)
        } else {
            Err(faults)
        }
    }
}

/// The export as its cells.
struct Export {
    header: Vec<String>,
    /// Each row with its line, the header being line 1. Rows with nothing in them are left out.
    rows: Vec<(u64, StringRecord)>,
}

/// Reads an export. What stands between the cells is told from the header: the one of `;`, tab
/// and `,` that finds the most of the headers named, and else the most columns.
fn export(columns: &Columns, bytes: &[u8]) -> Result<Export, Fault> {
    // Spreadsheet programs like to put a mark before the first header.
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let text = std::str::from_utf8(bytes)
        .map_err(|_| Fault::new("not UTF-8 text: save the export as UTF-8"))?;
    let reader = |between: u8| {
        ReaderBuilder::new()
            .delimiter(between)
            .has_headers(false)
            .flexible(true)
            .trim(Trim::All)
            .from_reader(text.as_bytes())
    };
    let between = *b",\t;";
    let between = between
        .into_iter()
        .max_by_key(|&between| {
            let header = reader(between).records().next().and_then(Result::ok);
            header.map_or((0, 0), |header| {
                let known = columns
                    .named
                    .values()
                    .filter(|name| header.iter().any(|cell| cell == name.as_str()));
                (known.count(), header.len())
            })
        })
        .unwrap_or(b',');
    let mut records = reader(between).into_records();
    let broken = |error: csv::Error| Fault::new(format!("the export cannot be read: {error}"));
    let header: Vec<String> = match records.next() {
        Some(record) => record.map_err(broken)?.iter().map(str::to_owned).collect(),
        None => return Err(Fault::new("the export is empty")),
    };
    // A title above the header: said once, before every row is found not to fit under it.
    if !columns.named.is_empty() && !columns.named.values().any(|name| header.contains(name)) {
        return Err(Fault::new(
            "line 1 has none of the headers named under [columns]: the header has to be the first line, take out what stands above it",
        ));
    }
    let mut rows = Vec::new();
    for record in records {
        let record = record.map_err(broken)?;
        let line = record.position().map_or(0, csv::Position::line);
        if record.iter().all(str::is_empty) {
            continue;
        }
        if record.len() != header.len() {
            return Err(Fault::at(
                line,
                format!(
                    "{} cells where the header has {} columns",
                    record.len(),
                    header.len()
                ),
            ));
        }
        rows.push((line, record));
    }
    Ok(Export { header, rows })
}

/// Says every column nobody named and every named one the export does not have. Returns where
/// each named one stands.
fn places_of<'a>(
    rules: &Rules,
    columns: &'a Columns,
    fixed: &Place,
    header: &[String],
    faults: &mut Vec<Fault>,
) -> BTreeMap<&'a str, usize> {
    let quoted = |names: &mut dyn Iterator<Item = &str>| {
        let names: Vec<String> = names.map(|name| format!("\"{name}\"")).collect();
        names.join(", ")
    };
    let mut seen = BTreeSet::new();
    for name in header {
        if !seen.insert(name) {
            let message = format!("two columns are called \"{name}\": give each its own header");
            faults.push(Fault::at(1, message));
        }
        if columns.ignore.contains(name) || columns.named.values().any(|named| named == name) {
            continue;
        }
        let free: Vec<&str> = rules
            .dimensions
            .keys()
            .filter(|dimension| !fixed.0.contains_key(*dimension))
            .chain(rules.figure.keys())
            .filter(|key| !columns.named.contains_key(*key))
            .map(String::as_str)
            .collect();
        let mut ignored = columns
            .ignore
            .iter()
            .map(String::as_str)
            .chain([name.as_str()]);
        let or_ignore = format!("or ignore = [{}]", quoted(&mut ignored));
        let message = if free.is_empty() {
            format!(
                "column \"{name}\" is not named: write under [columns] {}",
                &or_ignore[3..]
            )
        } else {
            format!(
                "column \"{name}\" is not named: write under [columns] what it is, such as {} = \"{name}\" (free: {}), {or_ignore}",
                free[0],
                free.join(", ")
            )
        };
        faults.push(Fault::at(1, message));
    }
    let mut at = BTreeMap::new();
    for (key, name) in &columns.named {
        if fixed.0.contains_key(key) {
            faults.push(Fault::new(format!(
                "{key} is set for every line here and comes from no column: put \"{name}\" under ignore"
            )));
        } else if let Some(i) = header.iter().position(|cell| cell == name) {
            at.insert(key.as_str(), i);
        } else {
            faults.push(Fault::at(
                1,
                format!(
                    "there is no column \"{name}\", which [columns] names as {key}: the export has {}",
                    quoted(&mut header.iter().map(String::as_str))
                ),
            ));
        }
    }
    at
}

/// The id of a new entry, made from its name.
fn id_of(name: &str) -> String {
    let mut id = String::new();
    for c in name.to_lowercase().chars() {
        let written = match c {
            'ä' => "ae",
            'ö' => "oe",
            'ü' => "ue",
            'ß' => "ss",
            'à' | 'á' | 'â' => "a",
            'ç' => "c",
            'è' | 'é' | 'ê' | 'ë' => "e",
            'ì' | 'í' | 'î' | 'ï' => "i",
            'ò' | 'ó' | 'ô' => "o",
            'ù' | 'ú' | 'û' => "u",
            c if c.is_ascii_alphanumeric() || c == '_' => {
                id.push(c);
                continue;
            }
            _ => "-",
        };
        if written != "-" || (!id.is_empty() && !id.ends_with('-')) {
            id.push_str(written);
        }
    }
    id.truncate(id.trim_end_matches('-').len());
    if id.is_empty() { "new".to_owned() } else { id }
}

/// A figure at the cells of its line: its value as it is written, and where it came from.
type Lines = BTreeMap<(String, Place), (String, String)>;

/// The figures the rows give, in the order of the columns and then of the rows.
struct Taken {
    order: Vec<(String, Place)>,
    lines: Lines,
    /// The row each came from, to name both when two give the same.
    row: BTreeMap<(String, Place), u64>,
}

impl Taken {
    fn add(&mut self, key: (String, Place), value: String, source: String) {
        self.order.push(key.clone());
        self.lines.insert(key, (value, source));
    }
}

/// The row of totals, by the word `total_row` gives in an entry's column. It is for all
/// together: one row, with nothing else in its entry columns.
fn total_row(
    rules: &Rules,
    columns: &Columns,
    export: &Export,
    at: &BTreeMap<&str, usize>,
    faults: &mut Vec<Fault>,
) -> Option<u64> {
    let word = columns.total_row.as_deref()?;
    let entries: Vec<usize> = at
        .iter()
        .filter(|(key, _)| rules.dimensions.contains_key(**key))
        .map(|(_, i)| *i)
        .collect();
    let mut found = None;
    for (line, row) in &export.rows {
        if !entries.iter().any(|&i| &row[i] == word) {
            continue;
        }
        if let Some(other) = entries
            .iter()
            .map(|&i| &row[i])
            .find(|cell| !cell.is_empty() && *cell != word)
        {
            faults.push(Fault::at(
                *line,
                format!(
                    "\"{word}\" and \"{other}\" in one row: only the row for all together is a row of totals, take subtotals out of the export"
                ),
            ));
            continue;
        }
        if let Some(first) = found {
            faults.push(Fault::between(
                first,
                *line,
                format!("two rows say \"{word}\": only one, for all together"),
            ));
        }
        found.get_or_insert(*line);
    }
    found
}

/// The totals of a figure for everything together: those `[sum]` makes of it, directly or by
/// way of other totals, that are counted by nothing but what is the same for every line.
fn totals_of_all<'a>(rules: &'a Rules, figure: &str, fixed: &Place) -> Vec<&'a str> {
    let mut over: BTreeSet<&str> = BTreeSet::new();
    loop {
        let known = over.len();
        for (total, part) in &rules.sum {
            if part == figure || over.contains(part.as_str()) {
                over.insert(total);
            }
        }
        if over.len() == known {
            break;
        }
    }
    over.retain(|total| {
        let by = &rules.figure[*total].by;
        by.iter().all(|dimension| fixed.0.contains_key(dimension))
    });
    over.into_iter().collect()
}

/// A cell under a figure's column as a plain decimal; `None` with the fault in `faults`.
fn number(
    columns: &Columns,
    (figure, line, cell): (&str, u64, &str),
    faults: &mut Vec<Fault>,
) -> Option<String> {
    let numbers = columns.numbers.as_ref();
    let plain = numbers.map_or_else(Numbers::default, |(numbers, _)| *numbers);
    let header = &columns.named[figure];
    let read = plain.plain(cell);
    let Some(value) = read.filter(|_| numbers.is_some() || !two_ways(cell)) else {
        let message = format!("\"{header}\": {}", no_number(cell, numbers));
        faults.push(Fault::at(line, message));
        return None;
    };
    // What is left to refuse is a number too long to hold.
    if let Err(message) = decimal(&value) {
        faults.push(Fault::at(line, format!("\"{header}\": {message}")));
        return None;
    }
    Some(value)
}

/// Says that a name is in no list, with the line to write. The last row of an export is often
/// its totals, which whoever is offered only a new entry would add to the list.
fn unknown_entry(columns: &Columns, dimension: &str, cell: &str, last: bool) -> String {
    let header = &columns.named[dimension];
    if cell.is_empty() {
        return format!("\"{header}\" is empty: say which {dimension} the row is of");
    }
    let total = if last {
        format!(
            "if this is the row of totals, say so under [columns]: total_row = {}; ",
            toml::Value::from(cell)
        )
    } else {
        String::new()
    };
    format!(
        "\"{cell}\" is in no list: {total}if it is a new {dimension}, add {{ id = \"{}\", name = {} }} to the list `{dimension}`",
        id_of(cell),
        toml::Value::from(cell)
    )
}

/// Every cell under a figure's column becomes a line; an empty one none. In the row of totals a
/// cell is the total for everything together of its figure, where `[sum]` has one; it is held
/// against the parts as any total that is handed in.
fn cells(
    rules: &Rules,
    columns: &Columns,
    lists: &Lists,
    fixed: &Place,
    (export, at): (&Export, &BTreeMap<&str, usize>),
    name: &str,
    faults: &mut Vec<Fault>,
) -> Taken {
    let mut taken = Taken {
        order: Vec::new(),
        lines: BTreeMap::new(),
        row: BTreeMap::new(),
    };
    let totals_at = total_row(rules, columns, export, at, faults);
    let last = export.rows.last().map(|(line, _)| *line);
    let mut together = Vec::new();
    let mut unknown = BTreeSet::new();
    let mut figures: Vec<(&str, usize)> = at
        .iter()
        .filter(|(key, _)| rules.figure.contains_key(**key))
        .map(|(key, i)| (*key, *i))
        .collect();
    figures.sort_by_key(|(_, i)| *i);
    for (figure, i) in figures {
        let by = &rules.figure[figure].by;
        let mut missing = false;
        for dimension in by {
            if !fixed.0.contains_key(dimension) && !columns.named.contains_key(dimension) {
                faults.push(Fault::new(format!(
                    "{figure} is counted by {dimension}, and [columns] names no column for it: write {dimension} = \"..\""
                )));
                missing = true;
            }
        }
        // A named column that the export does not have is said already.
        if missing
            || !by
                .iter()
                .all(|d| fixed.0.contains_key(d) || at.contains_key(d.as_str()))
        {
            continue;
        }
        'row: for (line, row) in &export.rows {
            let value = &row[i];
            if value.is_empty() {
                continue;
            }
            if totals_at == Some(*line) {
                let mut totals = totals_of_all(rules, figure, fixed);
                // One with a column of its own comes from there.
                totals.retain(|total| !columns.named.contains_key(*total));
                if !totals.is_empty()
                    && let Some(value) = number(columns, (figure, *line, value), faults)
                {
                    together.extend(totals.into_iter().map(|total| (total, value.clone())));
                }
                continue;
            }
            let mut place = Place::default();
            for dimension in by {
                if let Some(set) = fixed.0.get(dimension) {
                    place.0.insert(dimension.clone(), set.clone());
                    continue;
                }
                let cell = &row[at[dimension.as_str()]];
                // A second row of totals is said already.
                if columns.total_row.as_deref() == Some(cell) {
                    continue 'row;
                }
                let entries = lists.entries(dimension);
                let entry = entries
                    .iter()
                    .find(|entry| entry.id == cell)
                    .or_else(|| entries.iter().find(|entry| entry.name == cell));
                if let Some(entry) = entry {
                    place.0.insert(dimension.clone(), entry.id.clone());
                    continue;
                }
                // Said once for a name, however many figures its row has.
                if unknown.insert((dimension.clone(), cell.to_owned())) {
                    let last = last == Some(*line);
                    let message = unknown_entry(columns, dimension, cell, last);
                    faults.push(Fault::at(*line, message));
                }
                continue 'row;
            }
            let Some(value) = number(columns, (figure, *line, value), faults) else {
                continue;
            };
            let key = (figure.to_owned(), place);
            if let Some(&first) = taken.row.get(&key) {
                let message = format!("{figure} at {} comes twice: one row for each", key.1);
                faults.push(Fault::between(first, *line, message));
                continue;
            }
            taken.row.insert(key.clone(), *line);
            taken.add(key, value, name.to_owned());
        }
    }
    for (total, value) in together {
        let place = Place(
            rules.figure[total]
                .by
                .iter()
                .filter_map(|d| fixed.0.get(d).map(|set| (d.clone(), set.clone())))
                .collect(),
        );
        taken.add((total.to_owned(), place), value, name.to_owned());
    }
    taken
}

/// Adds up each total the export has no column for, where every one of its parts is there.
fn totals(rules: &Rules, columns: &Columns, places: &[Place], taken: &mut Taken, name: &str) {
    // Totals may be parts of totals: until no further one can be added up.
    loop {
        let known = taken.order.len();
        for (total, part) in &rules.sum {
            let from_export = columns.named.contains_key(total);
            // Nothing is added up from parts the export says nothing of.
            let of_export = columns.named.contains_key(part) || rules.sum.contains_key(part);
            if from_export || !of_export {
                continue;
            }
            for point in needed(&rules.figure[total], places) {
                let key = (total.clone(), point.clone());
                if taken.lines.contains_key(&key) {
                    continue;
                }
                let sum =
                    parts(rules, places, part, &point)
                        .iter()
                        .try_fold(Decimal::ZERO, |sum, at| {
                            let (value, _) = taken.lines.get(&(part.clone(), at.clone()))?;
                            sum.checked_add(decimal(value).ok()?)
                        });
                if let Some(sum) = sum {
                    taken.add(key, sum.to_string(), format!("added up from {name}"));
                }
            }
        }
        if taken.order.len() == known {
            break;
        }
    }
}

/// Makes a figures file of an office's export, which has a header and a row for each entry with
/// a column for each figure. `lists` says which entries there are, found by their id or their
/// name; `fixed` is what is the same for every line and comes from no column, such as the month
/// of a run; `name` is the export's file name, which each line gets as its source. Units come
/// from the rules, and the numbers are written as plain decimals whatever the export does. An
/// empty cell becomes no line, so that figure is open until somebody writes why there is none.
/// A total the export has no column for is added up where every part is there.
///
/// # Errors
///
/// Every fault at once, the lines being those of the export.
pub fn take(
    rules: &Rules,
    columns: &Columns,
    lists: &Lists,
    fixed: &Place,
    bytes: &[u8],
    name: &str,
) -> Result<Vec<u8>, Vec<Fault>> {
    let mut faults = rules.faults();
    if !faults.is_empty() {
        return Err(faults);
    }
    let export = export(columns, bytes).map_err(|fault| vec![fault])?;
    let at = places_of(rules, columns, fixed, &export.header, &mut faults);
    let mut taken = cells(
        rules,
        columns,
        lists,
        fixed,
        (&export, &at),
        name,
        &mut faults,
    );
    if !faults.is_empty() {
        return Err(faults);
    }
    let whole = [Place::default()];
    let listed = if lists.places().is_empty() {
        &whole[..]
    } else {
        lists.places()
    };
    let places: Vec<Place> = listed
        .iter()
        .map(|place| {
            let mut place = place.clone();
            place.0.extend(fixed.0.clone());
            place
        })
        .collect();
    totals(rules, columns, &places, &mut taken, name);
    write(rules, &taken).map_err(|error| vec![Fault::new(error.to_string())])
}

fn write(rules: &Rules, taken: &Taken) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut file = csv::Writer::from_writer(Vec::new());
    // Only the dimensions something is counted by: a column for another one is never filled.
    let dimensions = || {
        let all = rules.dimensions.keys().map(String::as_str);
        all.filter(|dimension| counts_by(rules, dimension))
    };
    file.write_record(
        ["name"]
            .into_iter()
            .chain(dimensions())
            .chain(["value", "unit", "source"]),
    )?;
    for key in &taken.order {
        let (figure, place) = key;
        let (value, source) = &taken.lines[key];
        let cells = dimensions().map(|d| place.0.get(d).map_or("", String::as_str));
        let unit = rules.figure[figure].unit.as_str();
        file.write_record([figure.as_str()].into_iter().chain(cells).chain([
            value.as_str(),
            unit,
            source.as_str(),
        ]))?;
    }
    Ok(file.into_inner()?)
}

/// The rows of a figures file, each as its cells by their header, with its line.
fn rows(file: &[u8]) -> Vec<(u64, Option<BTreeMap<String, String>>)> {
    let mut reader = ReaderBuilder::new()
        .flexible(true)
        .trim(Trim::All)
        .from_reader(file);
    let Ok(header) = reader.headers().cloned() else {
        return vec![(1, None)];
    };
    reader
        .records()
        .map(|record| match record {
            Ok(record) => {
                let line = record.position().map_or(0, csv::Position::line);
                let cells = (record.len() == header.len()).then(|| {
                    let cells = header.iter().zip(&record);
                    // An empty cell says the same as a column that is not there.
                    let filled = cells.filter(|(_, c)| !c.is_empty());
                    filled.map(|(h, c)| (h.to_owned(), c.to_owned())).collect()
                });
                (line, cells)
            }
            Err(error) => (error.position().map_or(0, csv::Position::line), None),
        })
        .collect()
}

/// The lines of the figures file `file` that are not among those of `taken`, which [`take`]
/// wrote when it was last written: somebody added or changed them by hand, and writing over the
/// file would lose them. Without a record of the last take, hand in nothing: every line is one.
#[must_use]
pub fn by_hand(file: &[u8], taken: &[u8]) -> Vec<Fault> {
    let written: BTreeSet<BTreeMap<String, String>> =
        rows(taken).into_iter().filter_map(|(_, row)| row).collect();
    rows(file)
        .into_iter()
        .filter(|(_, row)| row.as_ref().is_none_or(|row| !written.contains(row)))
        .map(|(line, row)| {
            let name = row.as_ref().and_then(|row| row.get("name"));
            let of = name.map_or_else(String::new, |name| format!(" of {name}"));
            Fault::at(
                line,
                format!("the line{of} was written or changed by hand, and would be lost"),
            )
        })
        .collect()
}
