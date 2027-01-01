//! What exists along each dimension, as lists somebody wrote: the shops, the owners and which
//! shops each owner has. It is what says which places a figure can stand at.
//!
//! The names of the dimensions are the caller's; none is known here. An entry of a list may name
//! entries of another list, as an owner names its shops: the places are then each shop, and each
//! shop as each owner who has it sees it.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::Place;

/// The keys every entry has of its own. An entry names others under their dimension's name, so
/// no dimension can be called like one of these.
const OWN: [&str; 2] = ["id", "name"];

/// Something wrong in the lists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListFault {
    /// Where in the table: a dimension (`shop`), an entry (`shop 2`), a key of one
    /// (`owner medlar.shop`).
    pub at: String,
    /// What is wrong and what to do.
    pub message: String,
}

impl fmt::Display for ListFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.at, self.message)
    }
}

impl std::error::Error for ListFault {}

/// One entry of a list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// What the figures file and every place call it.
    pub id: String,
    /// What a reader calls it.
    pub name: String,
}

/// The lists, read and checked.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lists {
    entries: BTreeMap<String, Vec<Entry>>,
    places: Vec<Place>,
}

impl Lists {
    /// Reads the list of each of `dimensions` from `table`, such as
    /// `shop = [{ id = "alder", name = "Alder" }]`. Keys of `table` that are none of these are
    /// the caller's and are passed over. A dimension along which the caller itself says what
    /// exists, such as the month of a run, is not among them: add it to each place.
    ///
    /// # Errors
    ///
    /// Every fault of every list at once.
    pub fn read(table: &toml::Table, dimensions: &[&str]) -> Result<Self, Vec<ListFault>> {
        let mut faults = Vec::new();
        let lists: BTreeMap<&str, Vec<Listed>> = dimensions
            .iter()
            .map(|&dimension| {
                (
                    dimension,
                    entries(table, dimension, dimensions, &mut faults),
                )
            })
            .collect();
        let places = places(&lists, &mut faults);
        if !faults.is_empty() {
            return Err(faults);
        }
        let entries = lists
            .into_iter()
            .map(|(dimension, listed)| {
                let entries = listed.into_iter().map(|listed| listed.entry).collect();
                (dimension.to_owned(), entries)
            })
            .collect();
        Ok(Self { entries, places })
    }

    /// Every place that exists: each entry of each list, with each entry it names of another.
    /// A figure is needed at each of these, cut to what it is counted by, so one counted by shop
    /// is needed once for a shop, however many own it.
    #[must_use]
    pub fn places(&self) -> &[Place] {
        &self.places
    }

    /// The entries of one dimension in the order of its list; none for a dimension that was not
    /// read.
    #[must_use]
    pub fn entries(&self, dimension: &str) -> &[Entry] {
        self.entries.get(dimension).map_or(&[], Vec::as_slice)
    }

    /// Every entry with its dimension.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Entry)> {
        self.entries
            .iter()
            .flat_map(|(dimension, entries)| entries.iter().map(|e| (dimension.as_str(), e)))
    }
}

/// An entry as it is read: what is kept of it, and all it says, which names the others.
struct Listed<'a> {
    entry: Entry,
    table: &'a toml::Table,
}

fn fault(faults: &mut Vec<ListFault>, at: impl Into<String>, message: impl Into<String>) {
    faults.push(ListFault {
        at: at.into(),
        message: message.into(),
    });
}

/// The list of one dimension: each entry with an `id` of its own and a `name`.
fn entries<'a>(
    table: &'a toml::Table,
    dimension: &str,
    dimensions: &[&str],
    faults: &mut Vec<ListFault>,
) -> Vec<Listed<'a>> {
    if OWN.contains(&dimension) {
        fault(
            faults,
            dimension,
            "no dimension can be called this: every entry says its own under it",
        );
        return Vec::new();
    }
    let form = format!("{dimension} = [{{ id = \"..\", name = \"..\" }}]");
    let Some(array) = table.get(dimension).and_then(toml::Value::as_array) else {
        fault(faults, dimension, format!("write the list: {form}"));
        return Vec::new();
    };
    // Without an entry nothing exists along the dimension, and its figures are needed nowhere.
    if array.is_empty() {
        fault(faults, dimension, format!("name at least one: {form}"));
    }
    let others = dimensions.iter().copied().filter(|d| *d != dimension);
    let known: Vec<&str> = OWN.into_iter().chain(others).collect();
    let mut seen = BTreeSet::new();
    let mut entries = Vec::new();
    for (i, value) in array.iter().enumerate() {
        let at = format!("{dimension} {}", i + 1);
        let Some(table) = value.as_table() else {
            fault(faults, at, "write { id = \"..\", name = \"..\" }");
            continue;
        };
        // A misspelled key would otherwise be a shop that its owner silently does not have.
        for key in table.keys().filter(|key| !known.contains(&key.as_str())) {
            let message = format!("unknown field; an entry takes {}", known.join(", "));
            fault(faults, format!("{at}.{key}"), message);
        }
        let name = table.get("name").and_then(toml::Value::as_str);
        if name.is_none() {
            fault(faults, &at, "write its name = \"..\"");
        }
        let Some(id) = table.get("id").and_then(toml::Value::as_str) else {
            fault(faults, at, "write its id = \"..\"");
            continue;
        };
        // An id stands in the figures file, in places and in what is written about them.
        if id.is_empty()
            || !id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            let message = format!("\"{id}\" is no id: letters, digits, `-`, `_`");
            fault(faults, at, message);
        } else if seen.insert(id) {
            entries.push(Listed {
                entry: Entry {
                    id: id.to_owned(),
                    // Without one there is a fault already, and nothing comes of these lists.
                    name: name.unwrap_or_default().to_owned(),
                },
                table,
            });
        } else {
            let message = format!("`{id}` stands twice: give each its own");
            fault(faults, at, message);
        }
    }
    entries
}

/// The places the lists make, those of lists that name nothing first, so that along a dimension
/// the order is that of its own list.
fn places(lists: &BTreeMap<&str, Vec<Listed>>, faults: &mut Vec<ListFault>) -> Vec<Place> {
    // Which other dimensions the entries of each list name.
    let names: BTreeMap<&str, Vec<&str>> = lists
        .iter()
        .map(|(&dimension, entries)| {
            let named = lists.keys().copied().filter(|&other| {
                other != dimension && entries.iter().any(|e| e.table.contains_key(other))
            });
            (dimension, named.collect())
        })
        .collect();
    let mut order: Vec<&str> = lists.keys().copied().collect();
    order.sort_by_key(|dimension| !names[dimension].is_empty());
    let mut places = Vec::new();
    for dimension in order {
        for &other in &names[dimension] {
            // One level only: a chain or a circle of lists would need rules of its own, and a
            // place left out of them is a figure that is never asked for.
            if !names[other].is_empty() {
                let message = format!(
                    "names `{other}`, whose entries name `{}` themselves: write which goes with which in one list only",
                    names[other].join(", ")
                );
                fault(faults, dimension, message);
            }
        }
        for listed in &lists[dimension] {
            let mut points = vec![vec![(dimension, listed.entry.id.as_str())]];
            for &other in &names[dimension] {
                let ids = named(listed, dimension, other, &lists[other], faults);
                // One that has none of the others still exists.
                if ids.is_empty() {
                    continue;
                }
                points = points
                    .iter()
                    .flat_map(|point| {
                        ids.iter()
                            .map(|&id| point.iter().copied().chain([(other, id)]).collect())
                    })
                    .collect();
            }
            places.extend(points.into_iter().map(Place::from_iter));
        }
    }
    places
}

/// The entries of `other` that one entry names. Every entry of a list names the same
/// dimensions: one that is silent about them is more likely forgotten than without any.
fn named<'a>(
    listed: &Listed<'a>,
    dimension: &str,
    other: &str,
    others: &[Listed],
    faults: &mut Vec<ListFault>,
) -> Vec<&'a str> {
    let at = format!("{dimension} {}.{other}", listed.entry.id);
    let Some(list) = listed.table.get(other).and_then(toml::Value::as_array) else {
        let message = format!("write {other} = [\"..\"]; an empty list says there is none");
        fault(faults, at, message);
        return Vec::new();
    };
    let mut ids = Vec::new();
    for value in list {
        match value.as_str() {
            Some(id) if others.iter().any(|known| known.entry.id == id) => ids.push(id),
            _ => fault(faults, &at, format!("{value} is no {other} of this file")),
        }
    }
    ids
}
