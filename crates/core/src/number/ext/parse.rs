use std::str::Chars;

use super::locale::{Tables, rows};
use crate::PhpNumber;

#[derive(Debug)]
pub(super) struct Syntax {
    digits: Vec<u32>,
    ignored: Vec<u32>,
    decimal: Vec<u32>,
    grouping: Vec<u32>,
    minus: Vec<u32>,
    plus: Vec<u32>,
}

impl Syntax {
    fn from_table(input: &str) -> Self {
        let mut rows = rows(input).map(|row| {
            row.split('\t')
                .map(|s| s.parse().expect("ICU parser code point"))
                .collect()
        });
        Self {
            digits: rows.next().unwrap(),
            ignored: rows.next().unwrap(),
            decimal: rows.next().unwrap(),
            grouping: rows.next().unwrap(),
            minus: rows.next().unwrap(),
            plus: rows.next().unwrap(),
        }
    }

    fn digit(&self, c: char) -> Option<char> {
        let code = u32::from(c);
        let index = self.digits.partition_point(|&zero| zero <= code).checked_sub(1)?;
        let value = code - self.digits[index];
        (value < 10).then(|| (b'0' + value as u8) as char)
    }

    fn skip_marks(&self, cursor: &mut Chars<'_>) {
        while cursor.clone().next().is_some_and(|c| has(&self.ignored, c)) {
            cursor.next();
        }
    }

    fn take_digits(&self, cursor: &mut Chars<'_>, output: &mut String) -> usize {
        let start = output.len();
        while let Some(digit) = cursor.clone().next().and_then(|c| self.digit(c)) {
            cursor.next();
            output.push(digit);
        }
        output.len() - start
    }

    fn read(&self, input: &str) -> Option<Parsed> {
        let mut cursor = input.chars();
        self.skip_marks(&mut cursor);
        let negative = has(&self.minus, cursor.clone().next()?);
        if negative {
            cursor.next();
            self.skip_marks(&mut cursor);
        }
        let remaining = cursor.as_str();
        if remaining.starts_with('∞') {
            return Some(Parsed::Special(if negative {
                f64::NEG_INFINITY
            } else {
                f64::INFINITY
            }));
        }
        if remaining
            .as_bytes()
            .get(..3)
            .is_some_and(|s| s.eq_ignore_ascii_case(b"nan"))
        {
            return Some(Parsed::Special(f64::NAN));
        }

        let mut digits = String::new();
        let initial = self.take_digits(&mut cursor, &mut digits);
        let mut group = cursor.clone().next().filter(|&c| has(&self.grouping, c));
        let mut grouped = false;
        while let Some(separator) = group {
            let mut next = cursor.clone();
            next.next();
            let after = next.clone().next();
            if after.and_then(|c| self.digit(c)).is_none() {
                if after.is_some_and(|c| has(&self.decimal, c)) {
                    return None;
                }
                break;
            }
            if (!grouped && !(1..=3).contains(&initial)) || self.take_digits(&mut next, &mut digits) != 3 {
                return None;
            }
            cursor = next;
            grouped = true;
            group = cursor.clone().next().filter(|&c| c == separator);
        }
        let whole = digits.len();
        if cursor.clone().next().is_some_and(|c| has(&self.decimal, c)) {
            cursor.next();
            self.take_digits(&mut cursor, &mut digits);
        }
        if digits.is_empty() {
            return None;
        }
        let exponent = self.exponent(&mut cursor);
        Some(Parsed::Number {
            negative,
            digits,
            whole,
            exponent,
        })
    }

    fn exponent(&self, cursor: &mut Chars<'_>) -> i64 {
        // Bidi controls may separate the exponent from its sign or digits.
        self.skip_marks(cursor);
        if !matches!(cursor.next(), Some('e' | 'E')) {
            return 0;
        }
        self.skip_marks(cursor);
        let mut negative = false;
        if let Some(c) = cursor.clone().next()
            && (has(&self.minus, c) || has(&self.plus, c))
        {
            negative = has(&self.minus, c);
            cursor.next();
            self.skip_marks(cursor);
        }
        let mut exponent = 0_i64;
        for digit in cursor.clone().map_while(|c| self.digit(c)) {
            exponent = exponent
                .saturating_mul(10)
                .saturating_add(i64::from(digit as u8 - b'0'));
        }
        if negative { -exponent } else { exponent }
    }
}

fn has(codes: &[u32], c: char) -> bool {
    codes.binary_search(&u32::from(c)).is_ok()
}

enum Parsed {
    Special(f64),
    Number {
        negative: bool,
        digits: String,
        whole: usize,
        exponent: i64,
    },
}

impl Parsed {
    fn as_float(&self) -> Option<f64> {
        match self {
            Self::Special(value) => Some(*value),
            Self::Number {
                negative,
                digits,
                whole,
                exponent,
            } => {
                let sign = if *negative { "-" } else { "" };
                if *exponent >= i64::from(i32::MAX) {
                    return Some(if *negative { f64::NEG_INFINITY } else { f64::INFINITY });
                }
                let exponent = exponent.saturating_sub((digits.len() - whole) as i64);
                format!("{sign}{digits}e{exponent}").parse().ok()
            }
        }
    }

    fn as_int(&self, bits: u32) -> Option<i64> {
        let minimum = if bits == 32 { i64::from(i32::MIN) } else { i64::MIN };
        if bits == 32 {
            let value = self.as_float()?;
            if value.is_nan() {
                return Some(minimum);
            }
            return (f64::from(i32::MIN)..=f64::from(i32::MAX))
                .contains(&value)
                .then_some(value as i64);
        }
        let Self::Number {
            negative,
            digits,
            whole,
            exponent,
        } = self
        else {
            return match self {
                Self::Special(value) if value.is_nan() => Some(minimum),
                _ => None,
            };
        };
        let start = digits.len() - digits.trim_start_matches('0').len();
        let end = (*whole as i64).saturating_add(*exponent);
        let length = end.saturating_sub(start as i64);
        if *exponent >= i64::from(i32::MAX) || (length > 19 && start != digits.len()) {
            return None;
        }
        if length <= 0 || start == digits.len() {
            return self.as_float().map(|value| value as i64);
        }

        let integer_end = (end as usize).min(digits.len());
        let magnitude =
            digits[start..integer_end].parse::<i128>().ok()? * 10_i128.pow((end as usize - integer_end) as u32);
        let value = if *negative { -magnitude } else { magnitude };
        let has_fraction = digits[integer_end..].bytes().any(|b| b != b'0');
        let value = i64::try_from(value).ok()?;
        if value == i64::MIN && has_fraction {
            return None;
        }
        // ICU uses the parsed double for fractional values within its exact-integer range.
        if has_fraction && value.unsigned_abs() < (1_u64 << 53) {
            return self.as_float().map(|value| value as i64);
        }
        Some(value)
    }
}

impl Tables {
    pub(super) fn parse_number(&self, input: &str, bits: Option<u32>) -> Option<PhpNumber> {
        let syntax = self.syntax.get_or_init(|| Syntax::from_table(self.parse));
        let value = syntax.read(input)?;
        match bits {
            Some(bits) => value.as_int(bits).map(PhpNumber::Int),
            None => value.as_float().map(PhpNumber::Float),
        }
    }
}
