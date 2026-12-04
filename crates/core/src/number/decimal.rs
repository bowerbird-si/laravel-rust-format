//! Decimal quantities for the English number formats.

use crate::PhpNumber;

/// A magnitude expressed as a decimal coefficient and a power of ten.
pub(super) struct Decimal {
    coefficient: u128,
    exponent: i32,
}

impl Decimal {
    pub(super) fn from_number(number: PhpNumber) -> Self {
        match number {
            PhpNumber::Int(n) => Self {
                coefficient: u128::from(n.unsigned_abs()),
                exponent: 0,
            },
            PhpNumber::Float(n) => Self::from_float(n.abs()),
        }
    }

    // Callers supply finite magnitudes. LowerExp emits at most 17 digits and an i32 exponent.
    #[expect(clippy::expect_used, clippy::unwrap_used)]
    pub(super) fn from_float(n: f64) -> Self {
        let scientific = format!("{n:e}");
        let (mantissa, exponent) = scientific.split_once('e').expect("finite float");
        let (coefficient, places) = match mantissa.split_once('.') {
            Some((whole, fraction)) => (
                format!("{whole}{fraction}").parse::<u128>().unwrap(),
                fraction.len() as i32,
            ),
            None => (mantissa.parse().unwrap(), 0),
        };
        let exponent = exponent.parse::<i32>().unwrap() - places;

        // Rust's shortest formatter chooses the higher decimal on a tie. ICU and PHP's
        // JSON encoder choose the even last digit when both decimals round-trip.
        let midpoint = coefficient.saturating_mul(2).saturating_sub(1);
        let coefficient = if coefficient % 2 == 1
            && is_exact_midpoint(n, midpoint, exponent)
            && format!("{}e{exponent}", coefficient - 1).parse::<f64>() == Ok(n)
        {
            coefficient - 1
        } else {
            coefficient
        };
        Self { coefficient, exponent }
    }

    pub(super) fn scale(&mut self, exponent: i32) {
        self.exponent += exponent;
    }

    pub(super) fn round(&mut self, fraction_digits: i32) {
        let discarded = (-self.exponent).saturating_sub(fraction_digits);
        if discarded <= 0 {
            return;
        }
        self.exponent = -fraction_digits;
        // A coefficient starts with at most 19 significant digits.
        if discarded > 19 {
            self.coefficient = 0;
            return;
        }
        let divisor = 10_u128.pow(discarded as u32);
        let quotient = self.coefficient / divisor;
        let remainder = self.coefficient % divisor;
        self.coefficient =
            quotient + u128::from(remainder * 2 > divisor || (remainder * 2 == divisor && quotient % 2 == 1));
    }

    pub(super) fn is_zero(&self) -> bool {
        self.coefficient == 0
    }

    pub(super) fn write(&self, minimum: usize, grouping: bool) -> String {
        if self.is_zero() {
            return write_parts("0", "", minimum, grouping);
        }
        let digits = self.coefficient.to_string();
        let point = digits.len() as i32 + self.exponent;
        if point <= 0 {
            let fraction = format!("{}{}", "0".repeat((-point) as usize), digits);
            write_parts("0", &fraction, minimum, grouping)
        } else if point as usize >= digits.len() {
            let whole = format!("{}{}", digits, "0".repeat(self.exponent as usize));
            write_parts(&whole, "", minimum, grouping)
        } else {
            let (whole, fraction) = digits.split_at(point as usize);
            write_parts(whole, fraction, minimum, grouping)
        }
    }
}

fn is_exact_midpoint(n: f64, odd_decimal: u128, exponent: i32) -> bool {
    let bits = n.to_bits();
    let biased = ((bits >> 52) & 0x7ff) as i32;
    let mantissa = (bits & ((1 << 52) - 1)) | if biased == 0 { 0 } else { 1 << 52 };
    let trailing = mantissa.trailing_zeros();
    // Twice the input and the decimal midpoint must have the same power of two.
    if biased.max(1) - 1023 - 52 + trailing as i32 + 1 != exponent {
        return false;
    }
    let odd_binary = u128::from(mantissa >> trailing);
    match 5_u128.checked_pow(exponent.unsigned_abs()) {
        Some(factor) if exponent < 0 => odd_binary.checked_mul(factor) == Some(odd_decimal),
        Some(factor) => odd_decimal.checked_mul(factor) == Some(odd_binary),
        None => false,
    }
}

fn write_parts(whole: &str, fraction: &str, minimum: usize, grouping: bool) -> String {
    let fraction = fraction.trim_end_matches('0');
    let fraction_len = fraction.len().max(minimum);
    let mut output = String::with_capacity(whole.len() + whole.len() / 3 + fraction_len + 1);

    for (index, digit) in whole.bytes().enumerate() {
        if grouping && index != 0 && (whole.len() - index).is_multiple_of(3) {
            output.push(',');
        }
        output.push(char::from(digit));
    }

    if fraction_len > 0 {
        output.push('.');
        output.push_str(fraction);
        output.extend(std::iter::repeat_n('0', fraction_len - fraction.len()));
    }
    output
}
