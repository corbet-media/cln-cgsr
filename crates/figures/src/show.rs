//! A number as finished text. Rounding happens here, once, and only for showing: everything that
//! compares or adds works on the exact value.

use rust_decimal::{Decimal, RoundingStrategy};

use crate::Fault;

/// How numbers read. There is no default: a report that did not say would pick a country.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Style {
    /// The language of the decimal and grouping marks, such as `en` or `de-CH`.
    pub language: String,
    /// What stands between the number and its unit.
    pub between: String,
    /// The number of digits before the point from which they are grouped in threes: with 4,
    /// `4'000`; with 5, `4000` and `40'000`. How a number reads is the design's to say.
    pub group_from: usize,
}

/// A value rounded half away from zero to `digits` places, trailing zeros kept, with its unit.
///
/// # Errors
///
/// A language the number library has no marks for, or a number too long to carry that many
/// places.
pub fn shown(value: Decimal, digits: u32, unit: &str, style: &Style) -> Result<String, Fault> {
    // Without this an unknown language would silently read as English.
    if !cnumber::is_supported(&style.language) {
        return Err(Fault::new(format!(
            "no number marks for the language `{}`: use one of {}",
            style.language,
            cnumber::available_locales().join(", ")
        )));
    }
    let mut rounded = value.round_dp_with_strategy(digits, RoundingStrategy::MidpointAwayFromZero);
    if rounded.is_zero() {
        // -0.4 to no digits is 0, not -0.
        rounded.set_sign_positive(true);
    }
    // Pads with zeros to the digits asked for; it gives up silently where the number is too
    // long to hold them, which is why the scale is looked at.
    rounded.rescale(digits);
    let number = (rounded.scale() == digits)
        .then(|| {
            let canonical = rounded.to_string();
            cnumber::format_number_group_from(
                &style.language,
                &canonical,
                true,
                "cldr",
                style.group_from,
            )
        })
        .flatten()
        .ok_or_else(|| Fault::new(format!("{value} is too long to show with {digits} digits")))?;
    Ok(format!("{number}{}{unit}", style.between))
}
