use std::collections::BTreeMap;

use super::super::{Decimal, PhpNumber, Precision, format_with, ordinal_suffix};
use super::locale::{Tables, rows};

const FLOAT_SUBSTITUTION_LIMIT: f64 = (1_u64 << 54) as f64;

pub(super) enum Spellout {
    Cardinal,
    Ordinal,
}

impl Tables {
    pub(super) fn spell(&self, number: PhpNumber, kind: Spellout, locale: &str) -> String {
        self.spell_with_rules(number, kind, locale)
            .unwrap_or_else(|_| super::super::format(number))
    }

    pub(super) fn spell_with_rules(&self, number: PhpNumber, kind: Spellout, locale: &str) -> crate::Result<String> {
        if number == PhpNumber::Int(i64::MIN) {
            return Ok(super::super::format(number));
        }
        let rules = if locale == "en_IN" {
            self.indian_rules.get_or_init(|| RuleBook::read(self.english_india))
        } else {
            self.rules.get_or_init(|| RuleBook::read(self.english))
        };
        let rules = rules
            .as_ref()
            .ok_or_else(|| crate::Error::unsupported("invalid ICU spellout data"))?;
        let rule_set = match kind {
            Spellout::Cardinal => "%spellout-numbering",
            Spellout::Ordinal => "%spellout-ordinal",
        };
        let mut output = String::new();
        rules.render(number, rule_set, &mut output);
        Ok(output)
    }
}

#[derive(Default)]
pub(super) struct RuleBook {
    sets: BTreeMap<&'static str, RuleSet>,
}

#[derive(Default)]
struct RuleSet {
    numeric: Vec<Rule>,
    negative: Option<&'static str>,
    decimal: Option<&'static str>,
    infinity: Option<&'static str>,
    nan: Option<&'static str>,
}

struct Rule {
    base: u64,
    divisor: u64,
    text: &'static str,
}

impl RuleBook {
    fn read(data: &'static str) -> Option<Self> {
        let mut book = Self::default();
        let mut current = "";
        for line in rows(data).filter(|line| !line.is_empty()) {
            if let Some(name) = line.strip_suffix(':') {
                current = name;
                continue;
            }

            let (selector, text) = line.split_once(": ")?;
            let text = text.strip_suffix(';')?;
            let text = text.strip_prefix('\'').unwrap_or(text);
            if ['<', '>', '=', '$']
                .into_iter()
                .any(|operator| !text.matches(operator).count().is_multiple_of(2))
            {
                return None;
            }
            let rules = book.sets.entry(current).or_default();
            match selector {
                "-x" => rules.negative = Some(text),
                "x.x" => rules.decimal = Some(text),
                "Inf" => rules.infinity = Some(text),
                "NaN" => rules.nan = Some(text),
                selector => {
                    let (base, radix) = selector.split_once('/').unwrap_or((selector, "10"));
                    let base = base.parse::<u64>().ok()?;
                    let radix = radix.parse::<u64>().ok().filter(|&radix| radix >= 2)?;
                    let divisor = if base == 0 { 1 } else { radix.pow(base.ilog(radix)) };
                    rules.numeric.push(Rule { base, divisor, text });
                }
            }
        }
        Some(book)
    }

    fn render(&self, n: PhpNumber, name: &str, output: &mut String) {
        let rules = &self.sets[name];
        let value = n.as_f64();
        let special = if value.is_nan() {
            rules.nan
        } else if value < 0.0 {
            rules.negative
        } else if value.is_infinite() {
            rules.infinity
        } else if value.fract() != 0.0 {
            rules.decimal
        } else {
            None
        };
        if let Some(text) = special {
            self.expand(n, name, 1, text, output);
        } else if value.is_finite() {
            let integer = match n {
                PhpNumber::Int(i) => i.unsigned_abs(),
                PhpNumber::Float(n) => n.min(FLOAT_SUBSTITUTION_LIMIT) as u64,
            };
            let mut index = rules.numeric.partition_point(|rule| rule.base <= integer) - 1;
            let rule = &rules.numeric[index];
            // getPattern() expands optional text into two rules. The lower rule applies
            // to exact multiples even when the higher rule's base was selected.
            if rule.text.contains('<')
                && rule.text.contains('>')
                && !rule.base.is_multiple_of(rule.divisor)
                && integer.is_multiple_of(rule.divisor)
            {
                index -= 1;
            }
            let rule = &rules.numeric[index];
            self.expand(n, name, rule.divisor, rule.text, output);
        } else {
            output.push_str(&super::super::format(n));
        }
    }

    fn expand(&self, n: PhpNumber, name: &str, divisor: u64, mut text: &str, output: &mut String) {
        let value = n.as_f64();
        while let Some(start) = text.find(['<', '>', '=', '$']) {
            output.push_str(&text[..start]);
            text = &text[start..];
            let operator = text.as_bytes()[0] as char;
            let Some(end) = text[1..].find(operator).map(|offset| offset + 1) else {
                output.push_str(text);
                return;
            };
            let target = &text[1..end];
            text = &text[end + 1..];

            if operator == '$' {
                // In the only plural substitution in English spellout, the operand is
                // the quotient of the number and the rule divisor.
                let indicator = match n {
                    PhpNumber::Int(i) => (i.unsigned_abs() / divisor) as u32,
                    PhpNumber::Float(f) => (f / divisor as f64) as u32,
                };
                output.push_str(ordinal_suffix(indicator));
                continue;
            }

            if operator == '>' && value.is_sign_positive() && value.fract() != 0.0 && value.is_finite() {
                let mut decimal = Decimal::from_float(value);
                decimal.round(20);
                let body = decimal.write(0, false);
                let digits = body.split_once('.').map_or("0", |(_, digits)| digits);
                for (i, digit) in digits.bytes().enumerate() {
                    if i != 0 {
                        output.push(' ');
                    }
                    self.render(PhpNumber::Int(i64::from(digit - b'0')), target, output);
                }
                continue;
            }

            let replacement = match (operator, n) {
                ('=', PhpNumber::Float(f)) if f.fract() == 0.0 && !target.starts_with('#') => {
                    PhpNumber::Int(f.min(FLOAT_SUBSTITUTION_LIMIT) as i64)
                }
                ('=', _) => n,
                ('<', PhpNumber::Int(i)) => PhpNumber::Int(i / divisor as i64),
                ('<', PhpNumber::Float(f)) => {
                    PhpNumber::Int((f / divisor as f64).floor().min(FLOAT_SUBSTITUTION_LIMIT) as i64)
                }
                ('>', PhpNumber::Int(i)) if i < 0 => PhpNumber::Int(-i),
                ('>', PhpNumber::Int(i)) => PhpNumber::Int(i % divisor as i64),
                ('>', PhpNumber::Float(f)) if f < 0.0 && f.fract() == 0.0 => {
                    PhpNumber::Int((-f).min(FLOAT_SUBSTITUTION_LIMIT) as i64)
                }
                ('>', PhpNumber::Float(f)) if f < 0.0 => PhpNumber::Float(-f),
                ('>', PhpNumber::Float(f)) => PhpNumber::Int((f % divisor as f64) as i64),
                _ => unreachable!("ICU English RBNF operator"),
            };
            if target.starts_with('#') {
                let places = i64::from(target.contains('.'));
                output.push_str(&format_with(replacement, Precision::Max(places)));
            } else {
                self.render(replacement, if target.is_empty() { name } else { target }, output);
            }
        }
        output.push_str(text);
    }
}
