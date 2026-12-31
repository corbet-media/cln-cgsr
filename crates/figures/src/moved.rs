//! What moved from one run's figures to the next, far enough that a reader is owed a reason.

use std::collections::{BTreeMap, BTreeSet};

use rust_decimal::Decimal;

use crate::{Fault, Figure, Place, Rule, Rules};

/// A figure of the run, named without the dimension the runs follow each other along.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct At {
    /// The figure's name.
    pub name: String,
    /// Where it holds, such as `{shop=alder}`.
    pub place: Place,
}

/// A figure that moved further than its rule lets pass without a reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    /// Which figure.
    pub at: At,
    /// The value of the run before, exactly as handed in.
    pub before: Decimal,
    /// The value now, exactly as handed in.
    pub now: Decimal,
}

/// The figures of a run held against those of the run before.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Moved {
    /// Those that ask for a reason, ordered by name and place.
    pub asks: Vec<Change>,
    /// Those without a value before, such as a new shop or everything in a first report.
    /// Nothing is asked about them; whoever makes the report should still hear of them.
    pub new: Vec<At>,
}

/// Compares the figures of a run with those of the run before. `along` is the dimension the
/// runs follow each other along, such as `month`: its values are what differs between the two,
/// so it plays no part in finding a figure's value before.
///
/// A figure asks for a reason when it differs by **more than** `why_by`, in its own unit, or by
/// more than `why_relative` percent of the size of the value before; either is enough. A
/// percentage of 0 is 0, so with `why_relative` any move away from 0 asks. A figure with neither
/// limit never asks. The values are compared as handed in, not as shown.
///
/// Figures are matched by name and place. A line with an empty cell holds for several places; it
/// is then compared at each place where it meets a line of the other run. A value before in
/// another unit is no value before: nothing is converted.
///
/// # Errors
///
/// `along` is no dimension of the report, a figure has no rule, or a run holds two values of
/// `along` for a figure at one place. Each would otherwise end in something not being asked,
/// which looks the same as it not having moved.
pub fn moved(
    rules: &Rules,
    along: &str,
    before: &[Figure],
    now: &[Figure],
) -> Result<Moved, Fault> {
    if !rules.dimensions.contains_key(along) {
        let known: Vec<&str> = rules.dimensions.keys().map(String::as_str).collect();
        return Err(Fault::new(format!(
            "`{along}` is no dimension of the report: it has {}",
            known.join(", ")
        )));
    }
    let across: Vec<&String> = rules.dimensions.keys().filter(|d| *d != along).collect();
    let earlier = laid_out(before, along, &across, "the run before")?;
    // Only for its fault: two months now would end in one question, for either of them.
    laid_out(now, along, &across, "the run now")?;

    let mut asks = BTreeMap::new();
    let mut new = BTreeSet::new();
    for figure in now {
        let rule = rules
            .figure
            .get(&figure.name)
            .ok_or_else(|| Fault::new(format!("no rule for figure `{}`", figure.name)))?;
        let place = figure.place.cut(across.iter().copied());
        let mut compared = false;
        for (point, old) in meeting(earlier.get(figure.name.as_str()), &place) {
            if old.unit != figure.unit {
                continue;
            }
            compared = true;
            if asks_why(rule, old.value, figure.value) {
                let at = At {
                    name: figure.name.clone(),
                    place: point,
                };
                asks.insert(at, (old.value, figure.value));
            }
        }
        if !compared {
            new.insert(At {
                name: figure.name.clone(),
                place,
            });
        }
    }
    Ok(Moved {
        asks: asks
            .into_iter()
            .map(|(at, (before, now))| Change { at, before, now })
            .collect(),
        new: new.into_iter().collect(),
    })
}

/// The figures of one run by name, then by place without `along`.
///
/// A run holds each figure for one value of `along` at a place, or without one. Of two, the
/// later line would replace the earlier, or one of them be compared and the other not, and
/// nobody would hear of it.
fn laid_out<'a>(
    figures: &'a [Figure],
    along: &str,
    across: &[&String],
    run: &str,
) -> Result<BTreeMap<&'a str, BTreeMap<Place, &'a Figure>>, Fault> {
    let mut laid: BTreeMap<&str, BTreeMap<Place, &Figure>> = BTreeMap::new();
    for figure in figures {
        let place = figure.place.cut(across.iter().copied());
        for (point, other) in meeting(laid.get(figure.name.as_str()), &place) {
            let (one, two) = (other.place.0.get(along), figure.place.0.get(along));
            if one != two {
                let said = |value: Option<&String>| {
                    value.cloned().unwrap_or_else(|| format!("every {along}"))
                };
                return Err(Fault::new(format!(
                    "{run} holds {} at {point} for {} and for {}: hand in one",
                    figure.name,
                    said(one),
                    said(two)
                )));
            }
        }
        laid.entry(&figure.name).or_default().insert(place, figure);
    }
    Ok(laid)
}

/// The figures of the other lines that hold where one at `place` does, each with the place both
/// hold at. Without this a shop handed in on a line of its own this time, and last time together
/// with all others on one line, would pass as new and never be asked about.
fn meeting<'a>(
    others: Option<&BTreeMap<Place, &'a Figure>>,
    place: &Place,
) -> Vec<(Place, &'a Figure)> {
    let Some(others) = others else {
        return Vec::new();
    };
    // The same place, which is every figure of two runs handed in alike. Any other line that
    // meets it has met this one too, and was held against it.
    if let Some(old) = others.get(place) {
        return vec![(place.clone(), old)];
    }
    others
        .iter()
        .filter(|(there, _)| {
            there
                .0
                .iter()
                .all(|(d, v)| place.0.get(d).is_none_or(|here| here == v))
        })
        .map(|(there, old)| {
            let mut both = place.clone();
            both.0.extend(there.0.clone());
            (both, *old)
        })
        .collect()
}

/// Whether a move from `before` to `now` is more than the rule lets pass.
fn asks_why(rule: &Rule, before: Decimal, now: Decimal) -> bool {
    // A difference or a limit too large to be worked out: a person has to look.
    let Some(difference) = now.checked_sub(before).map(|d| d.abs()) else {
        return rule.why_by.is_some() || rule.why_relative.is_some();
    };
    let by = rule.why_by.is_some_and(|limit| difference > limit);
    let relative = rule.why_relative.is_some_and(|percent| {
        // A hundredth of the percentage first: that only moves the point, so no digit is lost
        // and the product stays small.
        percent
            .checked_mul(Decimal::new(1, 2))
            .and_then(|part| part.checked_mul(before.abs()))
            .is_none_or(|limit| difference > limit)
    });
    by || relative
}
