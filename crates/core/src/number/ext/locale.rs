use std::sync::OnceLock;

use super::super::{Decimal, IcuData, PhpNumber, Precision, Sign, divide, special};

pub(super) struct Tables {
    pub locales: &'static str,
    pub styles: &'static str,
    pub currencies: &'static str,
    pub english: &'static str,
    pub english_india: &'static str,
    pub parse: &'static str,
    pub rules: OnceLock<super::spell::RuleBook>,
    pub indian_rules: OnceLock<super::spell::RuleBook>,
    pub syntax: OnceLock<super::parse::Syntax>,
    index: OnceLock<Index>,
}

struct Index {
    locales: Vec<(&'static str, LocalePatterns)>,
    styles: Vec<&'static str>,
    currencies: Vec<&'static str>,
}

impl Tables {
    const fn new(
        locales: &'static str,
        styles: &'static str,
        currencies: &'static str,
        english: &'static str,
        english_india: &'static str,
        parse: &'static str,
    ) -> Self {
        Self {
            locales,
            styles,
            currencies,
            english,
            english_india,
            parse,
            index: OnceLock::new(),
            rules: OnceLock::new(),
            indian_rules: OnceLock::new(),
            syntax: OnceLock::new(),
        }
    }

    fn index(&self) -> &Index {
        self.index.get_or_init(|| Index {
            locales: rows(self.locales)
                .map(|row| {
                    let mut fields = row.split('\t');
                    let id = field(&mut fields);
                    let patterns = LocalePatterns {
                        decimal: integer(&mut fields),
                        percent: integer(&mut fields),
                        currency: integer(&mut fields),
                    };
                    (id, patterns)
                })
                .collect(),
            styles: rows(self.styles).collect(),
            currencies: rows(self.currencies).collect(),
        })
    }

    pub(super) fn find(&self, id: &str) -> Option<(&'static str, LocalePatterns)> {
        let locales = &self.index().locales;
        let position = locales.binary_search_by_key(&id, |(key, _)| key).ok()?;
        Some(locales[position])
    }

    fn style(&self, id: usize) -> Style {
        Style::from_row(self.index().styles[id])
    }
}

include!("data/registry.rs");

pub(super) fn default_english() -> &'static Tables {
    tables(IcuData::default())
        .or_else(|| tables(IcuData::Icu76))
        .expect("generated English ICU data")
}

pub(super) fn rows(input: &str) -> impl Iterator<Item = &str> {
    input.lines().filter(|row| !row.starts_with("# "))
}

fn field<'a>(fields: &mut impl Iterator<Item = &'a str>) -> &'a str {
    fields.next().expect("generated ICU locale field")
}

fn integer<'a, T: std::str::FromStr>(fields: &mut impl Iterator<Item = &'a str>) -> T {
    field(fields).parse().ok().expect("generated ICU locale integer")
}

#[derive(Debug, Clone, Copy)]
pub(super) struct LocalePatterns {
    decimal: usize,
    percent: usize,
    currency: usize,
}

impl LocalePatterns {
    pub fn format(&self, tables: &Tables, input: PhpNumber, precision: Option<Precision>) -> String {
        tables.style(self.decimal).render(input, precision, 0, None)
    }

    pub fn percentage(&self, tables: &Tables, input: PhpNumber, precision: Precision) -> String {
        tables
            .style(self.percent)
            .render(divide(input, 100), Some(precision), 2, None)
    }

    pub fn currency(
        &self,
        tables: &Tables,
        input: PhpNumber,
        code: &str,
        icu: IcuData,
        precision: Option<i64>,
    ) -> Option<String> {
        let data = icu.currency_data();
        let code = code.as_bytes().get(..3)?;
        if !code.iter().all(|byte| data.valid_ascii.contains(byte)) {
            return None;
        }
        let spacing = usize::from(data.unspaced_ascii.contains(&code[0]))
            + 2 * usize::from(data.unspaced_ascii.contains(&code[2]));
        let code = std::str::from_utf8(code).ok()?.to_ascii_uppercase();

        let mut map = tables.index().currencies[self.currency].split('\t');
        let fallback: [_; 4] = std::array::from_fn(|_| integer(&mut map));
        let pattern = map
            .filter_map(|row| row.split_once('='))
            .find_map(|(id, style)| (id == code).then(|| style.parse().expect("currency style ID")))
            .unwrap_or(fallback[spacing]);

        Some(tables.style(pattern).render(
            PhpNumber::Float(input.as_f64()),
            precision.map(Precision::Exact),
            0,
            Some(&code),
        ))
    }
}

type Affix = (&'static str, &'static str);

struct Style {
    zero: u32,
    primary: usize,
    secondary: usize,
    point: &'static str,
    separator: &'static str,
    minimum: usize,
    maximum: i32,
    infinity: &'static str,
    nan: &'static str,
    positive: Affix,
    negative: Affix,
    infinite: Affix,
    negative_infinite: Affix,
    not_a_number: Affix,
}

impl Style {
    fn from_row(row: &'static str) -> Self {
        let mut fields = row.split('\t');
        let zero = integer(&mut fields);
        let primary = integer(&mut fields);
        let secondary = integer(&mut fields);
        let point = field(&mut fields);
        let separator = field(&mut fields);
        let minimum = integer(&mut fields);
        let maximum = integer(&mut fields);
        let _plus = field(&mut fields);
        let _minus = field(&mut fields);
        let infinity = field(&mut fields);
        let nan = field(&mut fields);
        let mut affix = || (field(&mut fields), field(&mut fields));
        Self {
            zero,
            primary,
            secondary,
            point,
            separator,
            minimum,
            maximum,
            infinity,
            nan,
            positive: affix(),
            negative: affix(),
            infinite: affix(),
            negative_infinite: affix(),
            not_a_number: affix(),
        }
    }

    fn render(&self, input: PhpNumber, precision: Option<Precision>, power: i32, code: Option<&str>) -> String {
        let (body, sign) = match special(input.as_f64()) {
            Some((_, sign @ Sign::Nan)) => (self.nan.to_owned(), sign),
            Some((_, sign)) => (self.infinity.to_owned(), sign),
            None => {
                let (minimum, maximum) =
                    precision.map_or((self.minimum, self.maximum), |p| p.bounds(code.map(|_| self.maximum)));
                let mut decimal = Decimal::from_number(input);
                decimal.scale(power);
                decimal.round(maximum);
                let sign = if input.as_f64() < 0.0 && !decimal.is_zero() {
                    Sign::Negative
                } else {
                    Sign::Positive
                };
                (self.localize(&decimal.write(minimum, false)), sign)
            }
        };
        let (prefix, suffix) = match sign {
            Sign::Positive => self.positive,
            Sign::Negative => self.negative,
            Sign::Infinity => self.infinite,
            Sign::NegativeInfinity => self.negative_infinite,
            Sign::Nan => self.not_a_number,
        };

        if let Some(code) = code {
            format!(
                "{}{body}{}",
                prefix.replace("{code}", code),
                suffix.replace("{code}", code)
            )
        } else {
            format!("{prefix}{body}{suffix}")
        }
    }

    fn localize(&self, body: &str) -> String {
        let digit = |n: u8| char::from_u32(self.zero + u32::from(n - b'0')).expect("ICU decimal digit");
        let (whole, fraction) = body.split_once('.').unwrap_or((body, ""));
        let mut out = String::new();
        for (i, n) in whole.bytes().enumerate() {
            let remaining = whole.len() - i;
            if i != 0
                && self.primary != 0
                && remaining >= self.primary
                && (remaining - self.primary).is_multiple_of(self.secondary)
            {
                out.push_str(self.separator);
            }
            out.push(digit(n));
        }
        if !fraction.is_empty() {
            out.push_str(self.point);
            out.extend(fraction.bytes().map(digit));
        }
        out
    }
}
