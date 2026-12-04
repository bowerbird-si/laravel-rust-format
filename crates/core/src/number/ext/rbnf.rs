//! Interpreter for the normalized rule text from ICU's PHP NumberFormatter.
//!
//! The generator retains ICU's expanded optional rules and restores substitution
//! flags lost when ICU serializes them. This module does not consume raw CLDR XML.

use std::collections::BTreeMap;

use super::super::Decimal;
use super::locale::Style;
use super::plural;
use crate::PhpNumber;

const FLOAT_SUBSTITUTION_LIMIT: f64 = (1_u64 << 54) as f64;
const RECURSION_LIMIT: usize = 64;

#[derive(Clone, Copy)]
pub(super) enum Kind {
    Spell,
    SpellOrdinal,
    Ordinal,
}

pub(super) struct Formats {
    defaults: [&'static str; 3],
    plurals: [&'static str; 2],
    spell: RuleBook,
    ordinal: RuleBook,
}

impl Formats {
    pub(super) fn read(record: &'static str) -> Option<Self> {
        let mut fields = record.split('\x1f');
        let defaults = [fields.next()?, fields.next()?, fields.next()?];
        let plurals = [fields.next()?, fields.next()?];
        let spell = RuleBook::read(fields.next()?)?;
        let ordinal = RuleBook::read(fields.next()?)?;
        Some(Self {
            defaults,
            plurals,
            spell,
            ordinal,
        })
    }

    pub(super) fn format(&self, n: PhpNumber, style: &Style, kind: Kind) -> Option<String> {
        let (book, set) = match kind {
            Kind::Spell => (&self.spell, self.defaults[0]),
            Kind::SpellOrdinal => (&self.spell, self.defaults[1]),
            Kind::Ordinal => (&self.ordinal, self.defaults[2]),
        };
        book.format(n, style, set, self.plurals)
    }
}

struct RuleBook {
    sets: BTreeMap<&'static str, RuleSet>,
}

#[derive(Default)]
struct RuleSet {
    numeric: Vec<Rule>,
    special: Vec<(&'static str, Rule)>,
}

struct Rule {
    base: u64,
    divisor: u64,
    parts: Vec<Part>,
    substitutions: usize,
    has_remainder: bool,
}

enum Part {
    Literal(&'static str),
    Substitution(Substitution),
    Plural { ordinal: bool, choices: &'static str },
}

#[derive(Clone, Copy)]
struct Substitution {
    operator: char,
    target: &'static str,
    triple: bool,
    pad: bool,
}

#[derive(Clone, Copy)]
enum Context {
    Number {
        divisor: u64,
        previous: Option<usize>,
        has_remainder: bool,
    },
    Negative,
    Decimal,
    Fraction {
        denominator: u64,
        numerator: u64,
    },
    Special,
}

impl RuleBook {
    fn format(&self, n: PhpNumber, style: &Style, set: &str, plurals: [&str; 2]) -> Option<String> {
        let mut render = Render {
            book: self,
            style,
            plurals,
            default: set,
            output: String::new(),
        };
        render.number(n, set, 0)?;
        Some(render.output)
    }

    fn read(data: &'static str) -> Option<Self> {
        let mut sets = BTreeMap::<_, RuleSet>::new();
        let mut name = "";
        for line in super::locale::rows(data).filter(|line| !line.is_empty()) {
            if let Some(set) = line.strip_suffix(':').filter(|_| line.starts_with('%')) {
                name = set;
                continue;
            }

            let (selector, text) = line.split_once(": ")?;
            let text = text.strip_suffix(';')?;
            let text = text.strip_prefix('\'').unwrap_or(text);
            let rules = sets.entry(name).or_default();
            if matches!(
                selector,
                "-x" | "x.x" | "x,x" | "0.x" | "0,x" | "x.0" | "x,0" | "Inf" | "NaN"
            ) {
                rules.special.push((selector, Rule::new(0, 1, text)));
            } else {
                let descriptor = selector.trim_end_matches('>');
                let (base, radix) = descriptor.split_once('/').unwrap_or((descriptor, "10"));
                let base: u64 = base.parse().ok()?;
                let radix: u64 = radix.parse().ok()?;
                if radix < 2 {
                    return None;
                }
                let exponent = base.checked_ilog(radix).unwrap_or_default();
                let exponent = exponent.saturating_sub((selector.len() - descriptor.len()) as u32);
                rules.numeric.push(Rule::new(base, radix.checked_pow(exponent)?, text));
            }
        }
        Some(Self { sets })
    }
}

impl Rule {
    fn new(base: u64, divisor: u64, mut text: &'static str) -> Self {
        let mut parts = Vec::new();
        let mut literal_start = 0;
        let mut substitutions = 0;
        let mut has_remainder = false;
        while let Some(at) = text[literal_start..].find(['<', '>', '=', '$']) {
            let at = literal_start + at;
            let rest = &text[at..];
            let parsed = if rest.starts_with("$(") {
                rest.find(")$").and_then(|end| {
                    let (kind, choices) = rest[2..end].split_once(',')?;
                    Some((
                        Part::Plural {
                            ordinal: kind == "ordinal",
                            choices,
                        },
                        end + 2,
                    ))
                })
            } else {
                Substitution::read(rest).map(|(substitution, end)| {
                    substitutions += 1;
                    has_remainder |= substitution.operator == '>';
                    (Part::Substitution(substitution), end)
                })
            };
            if let Some((part, end)) = parsed {
                parts.push(Part::Literal(&text[..at]));
                parts.push(part);
                text = &rest[end..];
                literal_start = 0;
            } else {
                literal_start = at + 1;
            }
        }
        parts.push(Part::Literal(text));
        Self {
            base,
            divisor,
            parts,
            substitutions,
            has_remainder,
        }
    }
}

impl Substitution {
    fn read(text: &'static str) -> Option<(Self, usize)> {
        let operator = char::from(*text.as_bytes().first()?);
        let rest = &text[1..];
        if rest.starts_with(operator) {
            let triple = operator == '>' && rest.starts_with(">>");
            return Some((
                Self {
                    operator,
                    target: "",
                    triple,
                    pad: false,
                },
                if triple { 3 } else { 2 },
            ));
        }
        if !rest.starts_with(['%', '#', '0']) {
            return None;
        }
        let end = rest.find(operator)? + 1;
        let pad = operator == '<' && text[end + 1..].starts_with('<');
        Some((
            Self {
                operator,
                target: &text[1..end],
                triple: false,
                pad,
            },
            end + 1 + usize::from(pad),
        ))
    }
}

impl RuleSet {
    fn special(&self, selector: &str) -> Option<&Rule> {
        self.special
            .iter()
            .find_map(|(name, rule)| (*name == selector).then_some(rule))
    }

    fn decimal(&self, point: &str, prefix: char, suffix: char) -> Option<&Rule> {
        let mut matching = self
            .special
            .iter()
            .filter(|(selector, _)| selector.starts_with(prefix) && selector.ends_with(suffix) && selector.len() == 3);
        let (first, fallback) = matching.next()?;
        if first.get(1..2) == Some(point) {
            return Some(fallback);
        }
        matching
            .find(|(selector, _)| selector.get(1..2) == Some(point))
            .map_or(Some(fallback), |(_, rule)| Some(rule))
    }

    fn numeric(&self, n: u64) -> Option<usize> {
        let index = self.numeric.partition_point(|rule| rule.base <= n).checked_sub(1)?;
        let rule = self.numeric.get(index)?;
        // ICU serializes an optional remainder as a second numeric rule. For exact
        // multiples, roll back to the rule that omits that remainder.
        if rule.substitutions == 2
            && rule.has_remainder
            && !rule.base.is_multiple_of(rule.divisor)
            && n.is_multiple_of(rule.divisor)
        {
            index.checked_sub(1)
        } else {
            Some(index)
        }
    }
}

struct Render<'a> {
    book: &'a RuleBook,
    style: &'a Style,
    plurals: [&'a str; 2],
    default: &'a str,
    output: String,
}

impl Render<'_> {
    fn number(&mut self, n: PhpNumber, name: &str, depth: usize) -> Option<()> {
        if depth >= RECURSION_LIMIT {
            return None;
        }
        let rules = self.book.sets.get(name)?;
        let value = n.as_f64();
        if value.is_nan() {
            if let Some(rule) = rules.special("NaN") {
                return self.expand(n, name, rule, Context::Special, depth);
            }
            self.output.push_str(self.style.nan);
            return Some(());
        }
        if value < 0.0
            && let Some(rule) = rules.special("-x")
        {
            return self.expand(n, name, rule, Context::Negative, depth);
        }
        if value.is_infinite() {
            if let Some(rule) = rules.special("Inf") {
                return self.expand(n, name, rule, Context::Special, depth);
            }
            self.output.push_str(self.style.infinity);
            return Some(());
        }
        if value.fract() != 0.0 {
            let point = self.style.point;
            let proper = (value.abs() < 1.0).then(|| rules.decimal(point, '0', 'x')).flatten();
            if let Some(rule) = proper.or_else(|| rules.decimal(point, 'x', 'x')) {
                return self.expand(n, name, rule, Context::Decimal, depth);
            }
        }
        if let Some(rule) = rules.decimal(self.style.point, 'x', '0') {
            return self.expand(n, name, rule, Context::Decimal, depth);
        }
        // The double overload bounds the value used for lookup. Decimal-pattern
        // substitutions can still see the original double.
        let magnitude = match n {
            PhpNumber::Int(n) => n.unsigned_abs(),
            PhpNumber::Float(n) => n.abs().min(FLOAT_SUBSTITUTION_LIMIT).round() as u64,
        };
        if let Some(index) = rules.numeric(magnitude) {
            self.numeric_rule(n, name, index, depth)?;
        }
        // Some auxiliary remainder sets start at one and emit no text for zero.
        Some(())
    }

    fn numeric_rule(&mut self, n: PhpNumber, name: &str, index: usize, depth: usize) -> Option<()> {
        let rule = self.book.sets.get(name)?.numeric.get(index)?;
        let context = Context::Number {
            divisor: rule.divisor,
            previous: index.checked_sub(1),
            has_remainder: rule.has_remainder,
        };
        self.expand(n, name, rule, context, depth)
    }

    fn expand(&mut self, n: PhpNumber, name: &str, rule: &Rule, context: Context, depth: usize) -> Option<()> {
        if depth >= RECURSION_LIMIT {
            return None;
        }
        for part in &rule.parts {
            match *part {
                Part::Literal(text) => self.output.push_str(text),
                Part::Plural { ordinal, choices } => {
                    let category = plural::category(self.plurals[usize::from(ordinal)], plural_operand(n, context));
                    let text = plural_choice(choices, category).or_else(|| plural_choice(choices, "other"))?;
                    self.output.push_str(text);
                }
                Part::Substitution(substitution) => self.substitute(n, name, substitution, context, depth + 1)?,
            }
        }
        Some(())
    }

    fn substitute(
        &mut self,
        n: PhpNumber,
        name: &str,
        sub: Substitution,
        context: Context,
        depth: usize,
    ) -> Option<()> {
        let target = if sub.target.is_empty() { name } else { sub.target };
        let decimal_pattern = target.starts_with(['#', '0']);
        let replacement = match (sub.operator, context) {
            ('=', _) if !decimal_pattern => match n {
                PhpNumber::Float(n) if n.fract() == 0.0 => {
                    PhpNumber::Int(n.clamp(-FLOAT_SUBSTITUTION_LIMIT, FLOAT_SUBSTITUTION_LIMIT) as i64)
                }
                _ => n,
            },
            ('=', _) => n,
            ('>', Context::Negative) => match n {
                PhpNumber::Int(n) => PhpNumber::Int(n.checked_abs()?),
                PhpNumber::Float(n) if !decimal_pattern && n.fract() == 0.0 => {
                    PhpNumber::Int((-n).min(FLOAT_SUBSTITUTION_LIMIT) as i64)
                }
                PhpNumber::Float(n) => PhpNumber::Float(-n),
            },
            ('<', Context::Decimal) => PhpNumber::Int(n.as_f64().floor() as i64),
            ('>', Context::Decimal) if decimal_pattern => PhpNumber::Float(n.as_f64().fract()),
            ('>', Context::Decimal) if target == name => {
                let mut decimal = Decimal::from_float(n.as_f64().abs());
                decimal.round(20);
                let body = decimal.write(0, false);
                let digits = body.split_once('.').map_or("0", |(_, digits)| digits);
                for (i, digit) in digits.bytes().enumerate() {
                    if i != 0 && !sub.triple {
                        self.output.push(' ');
                    }
                    self.number(PhpNumber::Int(i64::from(digit - b'0')), target, depth)?;
                }
                return Some(());
            }
            ('>', Context::Decimal) => return self.fraction(n.as_f64().fract(), target, depth),
            ('<', Context::Fraction { denominator, numerator }) => {
                let target = if sub.target.is_empty() { self.default } else { target };
                if sub.pad && numerator != 0 {
                    let mut scaled = numerator.saturating_mul(10);
                    while scaled < denominator {
                        self.number(PhpNumber::Int(0), target, depth)?;
                        self.output.push(' ');
                        scaled = scaled.saturating_mul(10);
                    }
                }
                if !decimal_pattern {
                    return self.number(PhpNumber::Int(numerator as i64), target, depth);
                }
                PhpNumber::Int(numerator as i64)
            }
            (
                '<',
                Context::Number {
                    divisor, has_remainder, ..
                },
            ) => {
                if decimal_pattern && !has_remainder {
                    PhpNumber::Float(n.as_f64().abs() / divisor as f64)
                } else {
                    PhpNumber::Int(match n {
                        PhpNumber::Int(n) => (n.unsigned_abs() / divisor) as i64,
                        PhpNumber::Float(n) => (n.abs() / divisor as f64).floor().min(FLOAT_SUBSTITUTION_LIMIT) as i64,
                    })
                }
            }
            ('>', Context::Number { divisor, previous, .. }) => {
                let remainder = match n {
                    PhpNumber::Int(n) => PhpNumber::Int((n.unsigned_abs() % divisor) as i64),
                    PhpNumber::Float(n) if decimal_pattern => PhpNumber::Float(n.abs() % divisor as f64),
                    PhpNumber::Float(n) => PhpNumber::Int((n.abs() % divisor as f64) as i64),
                };
                if sub.triple {
                    return self.numeric_rule(remainder, name, previous?, depth);
                }
                remainder
            }
            _ => return None,
        };
        if decimal_pattern {
            self.output.push_str(&self.style.format_rule(replacement, target));
        } else {
            self.number(replacement, target, depth)?;
        }
        Some(())
    }

    fn fraction(&mut self, value: f64, target: &str, depth: usize) -> Option<()> {
        let rules = self.book.sets.get(target)?;
        // Choose the first denominator with the smallest rounding distance. A duplicated
        // denominator supplies a different rule for numerators other than one.
        let mut best = None;
        let mut distance = f64::INFINITY;
        for (index, rule) in rules.numeric.iter().enumerate() {
            let exact = value * rule.base as f64;
            let numerator = exact.round();
            let error = (exact - numerator).abs() / rule.base as f64;
            if error + 1e-16 < distance {
                best = Some((index, numerator as u64));
                distance = error;
            }
        }
        let (index, numerator) = best?;
        let denominator = rules.numeric.get(index)?.base;
        let index = if numerator != 1
            && rules
                .numeric
                .get(index + 1)
                .is_some_and(|rule| rule.base == denominator)
        {
            index + 1
        } else {
            index
        };
        self.expand(
            PhpNumber::Float(value),
            target,
            rules.numeric.get(index)?,
            Context::Fraction { denominator, numerator },
            depth,
        )
    }
}

fn plural_operand(n: PhpNumber, context: Context) -> u64 {
    let divisor = match context {
        Context::Number { divisor, .. } => divisor,
        Context::Fraction { numerator, .. } => return numerator,
        _ => 1,
    };
    match n {
        PhpNumber::Int(n) => ((n.unsigned_abs() / divisor) as i32).unsigned_abs().into(),
        PhpNumber::Float(n) => {
            let n = n.abs();
            if n < 1.0 {
                (n * divisor as f64).round() as u64
            } else if n / divisor as f64 <= f64::from(i32::MAX) {
                (n / divisor as f64) as u64
            } else {
                0
            }
        }
    }
}

fn plural_choice<'a>(mut choices: &'a str, category: &str) -> Option<&'a str> {
    while let Some((key, rest)) = choices.split_once('{') {
        let (text, rest) = rest.split_once('}')?;
        if key.trim() == category {
            return Some(text);
        }
        choices = rest;
    }
    None
}
