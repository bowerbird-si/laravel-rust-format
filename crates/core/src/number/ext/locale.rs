use std::sync::OnceLock;

use super::super::{Decimal, IcuData, PhpNumber, Precision, Sign, divide, special};

pub(super) struct Tables {
    pub locales: &'static str,
    pub styles: &'static str,
    pub currencies: &'static str,
    pub english: &'static str,
    pub english_india: &'static str,
    pub parse: &'static str,
    pub rules: OnceLock<Option<super::spell::RuleBook>>,
    pub indian_rules: OnceLock<Option<super::spell::RuleBook>>,
    pub syntax: OnceLock<Option<super::parse::Syntax>>,
    index: OnceLock<Index>,
}

struct Index {
    locales: Vec<(&'static str, [usize; 3])>,
    styles: Vec<Option<Style>>,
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
                .filter_map(|row| {
                    let mut fields = row.split('\t');
                    let id = fields.next()?;
                    Some((
                        id,
                        [integer(&mut fields)?, integer(&mut fields)?, integer(&mut fields)?],
                    ))
                })
                .collect(),
            styles: rows(self.styles).map(Style::from_row).collect(),
            currencies: rows(self.currencies).collect(),
        })
    }

    pub(super) fn find(&'static self, id: &str) -> Option<(&'static str, LocalePatterns)> {
        let locales = &self.index().locales;
        let position = locales.binary_search_by_key(&id, |(key, _)| key).ok()?;
        let (id, [decimal, percent, currency]) = locales[position];
        Some((
            id,
            LocalePatterns {
                decimal: self.style(decimal)?,
                percent: self.style(percent)?,
                currency: self.index().currencies.get(currency)?,
            },
        ))
    }

    fn style(&self, id: usize) -> Option<&Style> {
        self.index().styles.get(id)?.as_ref()
    }
}

include!("data/registry.rs");

// The generated registry always embeds ICU 76.
#[expect(clippy::expect_used)]
pub(super) fn default_english() -> &'static Tables {
    tables(IcuData::default())
        .or_else(|| tables(IcuData::Icu76))
        .expect("generated English ICU data")
}

pub(super) fn rows(input: &str) -> impl Iterator<Item = &str> {
    input.lines().filter(|row| !row.starts_with("# "))
}

fn integer<'a, T: std::str::FromStr>(fields: &mut impl Iterator<Item = &'a str>) -> Option<T> {
    fields.next()?.parse().ok()
}

#[derive(Debug, Clone, Copy)]
pub(super) struct LocalePatterns {
    decimal: &'static Style,
    percent: &'static Style,
    currency: &'static str,
}

impl LocalePatterns {
    pub fn format(&self, input: PhpNumber, precision: Option<Precision>) -> String {
        self.decimal.render(input, precision, 0, None)
    }

    pub fn percentage(&self, input: PhpNumber, precision: Precision) -> String {
        self.percent.render(divide(input, 100), Some(precision), 2, None)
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

        let mut map = self.currency.split('\t');
        let fallback = [
            integer(&mut map)?,
            integer(&mut map)?,
            integer(&mut map)?,
            integer(&mut map)?,
        ];
        let pattern = map
            .filter_map(|row| row.split_once('='))
            .find(|(id, _)| *id == code)
            .map_or(Some(fallback[spacing]), |(_, style)| style.parse().ok())?;

        Some(tables.style(pattern)?.render(
            PhpNumber::Float(input.as_f64()),
            precision.map(Precision::Exact),
            0,
            Some(&code),
        ))
    }
}

type Affix = (&'static str, &'static str);

#[derive(Debug)]
struct Style {
    digits: [char; 10],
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
    fn from_row(row: &'static str) -> Option<Self> {
        let mut fields = row.split('\t');
        let zero: u32 = integer(&mut fields)?;
        let mut digits = ['0'; 10];
        for (index, digit) in digits.iter_mut().enumerate() {
            *digit = char::from_u32(zero.checked_add(index as u32)?)?;
        }
        let primary = integer(&mut fields)?;
        let secondary = integer(&mut fields)?;
        let point = fields.next()?;
        let separator = fields.next()?;
        let minimum = integer(&mut fields)?;
        let maximum = integer(&mut fields)?;
        let _plus = fields.next()?;
        let _minus = fields.next()?;
        let infinity = fields.next()?;
        let nan = fields.next()?;
        let mut affix = || Some((fields.next()?, fields.next()?));
        Some(Self {
            digits,
            primary,
            secondary,
            point,
            separator,
            minimum,
            maximum,
            infinity,
            nan,
            positive: affix()?,
            negative: affix()?,
            infinite: affix()?,
            negative_infinite: affix()?,
            not_a_number: affix()?,
        })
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
        let digit = |n: u8| self.digits[usize::from(n - b'0')];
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
