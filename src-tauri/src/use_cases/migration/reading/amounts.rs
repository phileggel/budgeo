//! The euro amounts the account exports give (IMP-230, IMP-295).

/// A value and the direction read beside it, until both are known.
#[derive(Default)]
pub(super) struct Money {
    pub value: Option<String>,
    pub out: bool,
}

impl Money {
    /// IMP-230: the euro value as given, in hundred-thousandths of a euro, with its own sign,
    /// turned when the money went out.
    pub fn amount(&self) -> Option<i64> {
        let units = units_of(self.value.as_deref()?)?;
        if self.out {
            units.checked_neg()
        } else {
            Some(units)
        }
    }
}

/// Whether a difference between amounts, in hundred-thousandths of a euro, is under a cent:
/// the last transaction line takes it (IMP-295).
pub(crate) fn under_a_cent(difference: i128) -> bool {
    difference.abs() < 1_000
}

/// Whether two amounts the export gives are less than a cent apart (IMP-295).
pub(super) fn within_a_cent(a: Option<i64>, b: Option<i64>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => under_a_cent(i128::from(a) - i128::from(b)),
        _ => false,
    }
}

/// The largest size of an amount Budgeo holds, in hundred-thousandths of a euro: past it, an
/// account export is refused (IMP-300).
const AMOUNT_MAX: i64 = (1 << 53) - 1;

/// A decimal number of euros, its decimals after a comma or a point, as hundred-thousandths of
/// a euro; none when it is no number, has more than five decimals, or is past what Budgeo
/// holds.
fn units_of(text: &str) -> Option<i64> {
    let text = text.trim();
    let (negative, digits) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let (whole, decimals) = digits.split_once([',', '.']).unwrap_or((digits, ""));
    let all_digits = |part: &str| part.chars().all(|c| c.is_ascii_digit());
    if whole.is_empty() || !all_digits(whole) || !all_digits(decimals) || decimals.len() > 5 {
        return None;
    }
    let whole: i64 = whole.parse().ok()?;
    let padded = format!("{decimals:0<5}");
    let decimals: i64 = padded.parse().ok()?;
    let units = whole.checked_mul(100_000)?.checked_add(decimals)?;
    if units > AMOUNT_MAX {
        return None;
    }
    // A value given with its sign keeps it; the direction beside it applies on top
    // (`Money::amount`).
    Some(if negative { -units } else { units })
}

#[cfg(test)]
#[path = "amounts_tests.rs"]
mod tests;
