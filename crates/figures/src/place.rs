//! Where a figure holds: a value for each dimension that matters to it.

use std::collections::BTreeMap;
use std::fmt;

/// Dimension names with their values, such as `owner=quince, shop=alder`. A dimension that is
/// not named: the figure holds all along it.
///
/// It has the form of the place of the typed-text base and is not that type, so that whoever
/// writes or labels figures needs nothing of the base. Which value a page shows is decided
/// there, not here.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place(pub BTreeMap<String, String>);

impl Place {
    /// This place with only these dimensions; one it does not name stays unnamed.
    #[must_use]
    pub fn cut<'a>(&self, dimensions: impl IntoIterator<Item = &'a String>) -> Self {
        dimensions
            .into_iter()
            .filter_map(|d| Some((d.clone(), self.0.get(d)?.clone())))
            .collect()
    }

    /// Whether everything this place names is also so in `other`. Only for the checks here:
    /// which value a page shows is not decided by this crate.
    pub(crate) fn within(&self, other: &Self) -> bool {
        self.0.iter().all(|(d, v)| other.0.get(d) == Some(v))
    }
}

impl<K: Into<String>, V: Into<String>> FromIterator<(K, V)> for Place {
    fn from_iter<I: IntoIterator<Item = (K, V)>>(values: I) -> Self {
        Self(
            values
                .into_iter()
                .map(|(dimension, value)| (dimension.into(), value.into()))
                .collect(),
        )
    }
}

impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("{")?;
        for (i, (dimension, value)) in self.0.iter().enumerate() {
            let comma = if i == 0 { "" } else { ", " };
            write!(f, "{comma}{dimension}={value}")?;
        }
        f.write_str("}")
    }
}
