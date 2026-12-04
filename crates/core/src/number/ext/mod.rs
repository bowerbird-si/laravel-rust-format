//! Locale-aware extensions to Laravel's `Illuminate\Support\Number`.
//!
//! | Rust | Laravel 13 |
//! | --- | --- |
//! | [`spell`], [`spell_with`], [`Locale::spell`] | `Number::spell()` |
//! | [`spell_ordinal`], [`Locale::spell_ordinal`] | `Number::spellOrdinal()` |
//! | [`parse`], [`parse_with`], [`parse_int`], [`parse_float`], [`Locale::parse`], [`Locale::parse_int`], [`Locale::parse_float`] | `Number::parse()`, `parseInt()`, `parseFloat()` |
//! | [`Locale::format`], [`Locale::percentage`], [`Locale::currency`] | `Number::format()`, `Number::percentage()`, `Number::currency()` |
//! | [`Locale::ordinal`] | `Number::ordinal()` |
//! | [`Locale::new`], [`Locale::with_currency`], [`Locale::id`], [`Locale::default_currency`] | `Number::useLocale()`, `withLocale()`, `defaultLocale()`, `useCurrency()`, `withCurrency()`, `defaultCurrency()` |

mod locale;
mod localized;
mod parse;
mod plural;
mod rbnf;

use super::{IcuData, Precision};
use crate::{Error, PhpNumber, Result};
use locale::{LocalePatterns, Tables, default_english, tables};
use rbnf::Kind;

/// English `Number::spell($number)`.
///
/// ~~~
/// use laravel_rust_format_core::number::spell;
/// assert_eq!(spell(-21.05), "minus twenty-one point zero five");
/// ~~~
pub fn spell(number: impl Into<PhpNumber>) -> String {
    english_spell(number.into(), Kind::Spell)
}

/// English `Number::spell($number, after: $after, until: $until)`.
///
/// Both thresholds are inclusive cutoffs for ordinary decimal formatting.
///
/// ~~~
/// use laravel_rust_format_core::number::spell_with;
/// assert_eq!(spell_with(5, Some(5), Some(10)), "5");
/// assert_eq!(spell_with(6, Some(5), Some(10)), "six");
/// assert_eq!(spell_with(10, Some(5), Some(10)), "10");
/// ~~~
pub fn spell_with(number: impl Into<PhpNumber>, after: Option<i64>, until: Option<i64>) -> String {
    let n = number.into();
    if use_decimal(n, after, until) {
        super::format(n)
    } else {
        spell(n)
    }
}

/// English `Number::spellOrdinal($number)`.
///
/// The English rules display nonintegral numbers as decimals with up to one fractional digit.
///
/// ~~~
/// use laravel_rust_format_core::number::spell_ordinal;
/// assert_eq!(spell_ordinal(123), "one hundred twenty-third");
/// assert_eq!(spell_ordinal(1.25), "1.2");
/// ~~~
pub fn spell_ordinal(number: impl Into<PhpNumber>) -> String {
    english_spell(number.into(), Kind::SpellOrdinal)
}

/// The output type for `Number::parse($string, $type)`.
///
/// Laravel defaults to [`Self::Float`] when its type argument is omitted. PHP rejects an explicit
/// `TYPE_DEFAULT` or `null` type.
///
/// ~~~
/// use laravel_rust_format_core::{PhpNumber, number::{IcuData, ParseType, parse_with}};
/// assert_eq!(parse_with("12.9", ParseType::Int64, IcuData::Icu76), Ok(Some(PhpNumber::Int(12))));
/// ~~~
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ParseType {
    /// PHP's `NumberFormatter::TYPE_INT32`.
    ///
    /// ~~~
    /// use laravel_rust_format_core::number::{IcuData, ParseType, parse_with};
    /// assert_eq!(parse_with("2147483648", ParseType::Int32, IcuData::Icu76), Ok(None));
    /// ~~~
    Int32,
    /// PHP's `NumberFormatter::TYPE_INT64`.
    ///
    /// ~~~
    /// use laravel_rust_format_core::{PhpNumber, number::{IcuData, ParseType, parse_with}};
    /// assert_eq!(parse_with("2147483648", ParseType::Int64, IcuData::Icu76), Ok(Some(PhpNumber::Int(2147483648))));
    /// ~~~
    Int64,
    /// PHP's `NumberFormatter::TYPE_DOUBLE`.
    ///
    /// ~~~
    /// use laravel_rust_format_core::{PhpNumber, number::{IcuData, ParseType, parse_with}};
    /// assert_eq!(parse_with(".75", ParseType::Float, IcuData::Icu76), Ok(Some(PhpNumber::Float(0.75))));
    /// ~~~
    #[default]
    Float,
}

impl ParseType {
    fn bits(self) -> Option<u32> {
        match self {
            Self::Int32 => Some(32),
            Self::Int64 => Some(64),
            Self::Float => None,
        }
    }
}

/// English `Number::parse($string)` with its default double output.
///
/// ICU accepts a numeric prefix and validates the grouping within it. PHP's `false` maps to `None`.
///
/// ~~~
/// use laravel_rust_format_core::number::parse;
/// assert_eq!(parse("1,234.50 kg"), Some(1234.5));
/// assert_eq!(parse("12,34"), None);
/// ~~~
pub fn parse(input: &str) -> Option<f64> {
    parse_float(input)
}

/// English `Number::parse($string, $type)` with explicit ICU data.
///
/// A missing ICU extension table returns [`crate::ErrorKind::Unsupported`].
///
/// ~~~
/// use laravel_rust_format_core::{PhpNumber, number::{IcuData, ParseType, parse_with}};
/// assert_eq!(parse_with("1,234.5", ParseType::Int64, IcuData::Icu76), Ok(Some(PhpNumber::Int(1234))));
/// ~~~
pub fn parse_with(input: &str, output: ParseType, icu: IcuData) -> Result<Option<PhpNumber>> {
    Ok(require_tables(icu)?.parse_number(input, output.bits()))
}

/// English `Number::parseInt($string)`.
///
/// ~~~
/// use laravel_rust_format_core::number::parse_int;
/// assert_eq!(parse_int("−1,234.5"), Some(-1234));
/// assert_eq!(parse_int(" 1234"), None);
/// ~~~
pub fn parse_int(input: &str) -> Option<i64> {
    match default_english().parse_number(input, Some(64))? {
        PhpNumber::Int(n) => Some(n),
        PhpNumber::Float(_) => None,
    }
}

/// English `Number::parseFloat($string)`.
///
/// ~~~
/// use laravel_rust_format_core::number::parse_float;
/// assert_eq!(parse_float("١٢٣.٤٥"), Some(123.45));
/// assert_eq!(parse_float("-0").unwrap().to_bits(), (-0.0_f64).to_bits());
/// ~~~
pub fn parse_float(input: &str) -> Option<f64> {
    default_english().parse_number(input, None).map(PhpNumber::as_f64)
}

/// A locale and currency context for Laravel's `Number` methods.
///
/// Construct another context for a temporary locale and use [`Self::with_currency`] for a temporary
/// currency. The context can be copied into a request or closure.
///
/// ~~~
/// use laravel_rust_format_core::number::{IcuData, Locale};
/// let german = Locale::new("de-DE", IcuData::Icu76).unwrap().with_currency("EUR");
/// assert_eq!(german.format(1234.56, None), "1.234,56");
/// ~~~
#[derive(Clone, Copy)]
pub struct Locale<'a> {
    id: &'static str,
    icu: IcuData,
    tables: &'static Tables,
    patterns: LocalePatterns,
    currency: &'a str,
}

impl Locale<'static> {
    /// Selects the locale that PHP's `Number::useLocale()` or `Number::withLocale()` would set.
    ///
    /// The table must contain the locale. Hyphens and ASCII case variants are accepted.
    ///
    /// ~~~
    /// use laravel_rust_format_core::number::{IcuData, Locale};
    /// assert_eq!(Locale::new("en-in", IcuData::Icu76).unwrap().id(), "en_IN");
    /// ~~~
    pub fn new(id: &str, icu: IcuData) -> Result<Self> {
        let tables = require_tables(icu)?;
        let entry = tables.find(id).or_else(|| {
            let normalized = id.replace('-', "_");
            locale::rows(tables.locales)
                .filter_map(|row| row.split_once('\t'))
                .find(|(candidate, _)| candidate.eq_ignore_ascii_case(&normalized))
                .and_then(|(candidate, _)| tables.find(candidate))
        });
        let (id, patterns) = entry.ok_or_else(|| Error::unsupported(format!("unsupported ICU locale {id:?}")))?;
        Ok(Self {
            id,
            icu,
            tables,
            patterns,
            currency: "USD",
        })
    }
}

impl Locale<'_> {
    /// Reads the selected locale, like `Number::defaultLocale()`, using the table's canonical spelling.
    ///
    /// ~~~
    /// use laravel_rust_format_core::number::{IcuData, Locale};
    /// assert_eq!(Locale::new("fr-CH", IcuData::Icu76).unwrap().id(), "fr_CH");
    /// ~~~
    pub fn id(&self) -> &'static str {
        self.id
    }

    /// Reads the currency context, like `Number::defaultCurrency()`.
    ///
    /// ~~~
    /// use laravel_rust_format_core::number::{IcuData, Locale};
    /// assert_eq!(Locale::new("ja", IcuData::Icu76).unwrap().default_currency(), "USD");
    /// ~~~
    pub fn default_currency(&self) -> &str {
        self.currency
    }

    /// Returns a context with a different default currency, like the setting used by
    /// `Number::withCurrency()` or `Number::useCurrency()`.
    ///
    /// ~~~
    /// use laravel_rust_format_core::number::{IcuData, Locale};
    /// let locale = Locale::new("de", IcuData::Icu76).unwrap().with_currency("EUR");
    /// assert_eq!(locale.currency(1234.5, None, None).as_deref(), Some("1.234,50\u{a0}€"));
    /// ~~~
    pub fn with_currency<'a>(self, currency: &'a str) -> Locale<'a> {
        Locale { currency, ..self }
    }

    /// Laravel's `Number::fileSize($bytes, $precision, $maxPrecision)` in this locale.
    ///
    /// ```
    /// use laravel_rust_format_core::number::{IcuData, Locale, Precision};
    /// let fr = Locale::new("fr", IcuData::Icu76).unwrap();
    /// assert_eq!(fr.file_size(2560, Precision::Exact(1)), "2,5 KB");
    /// ```
    pub fn file_size(&self, bytes: impl Into<PhpNumber>, precision: Precision) -> String {
        super::format_file_size(bytes.into(), |value| self.format(value, Some(precision)))
    }

    /// Laravel's `Number::abbreviate($number, $precision, $maxPrecision)` in this locale.
    ///
    /// ```
    /// use laravel_rust_format_core::number::{IcuData, Locale};
    /// let fr = Locale::new("fr", IcuData::Icu76).unwrap();
    /// assert_eq!(fr.abbreviate(1250, 0, Some(2)), "1,25K");
    /// ```
    pub fn abbreviate(&self, number: impl Into<PhpNumber>, precision: i64, max_precision: Option<i64>) -> String {
        self.summarize(number, precision, max_precision, true)
    }

    /// Laravel's `Number::forHumans($number, $precision, $maxPrecision)` in this locale. For
    /// `forHumans(..., abbreviate: true)`, use [`Locale::abbreviate`].
    ///
    /// The locale controls the decimal formatting. Laravel uses the same unit names in all locales.
    /// When both precisions are passed, the base precision also controls whether zero is localized.
    ///
    /// ```
    /// use laravel_rust_format_core::number::{IcuData, Locale};
    /// let fr = Locale::new("fr", IcuData::Icu76).unwrap();
    /// assert_eq!(fr.for_humans(1250, 2, None), "1,25 thousand");
    /// ```
    pub fn for_humans(&self, number: impl Into<PhpNumber>, precision: i64, max_precision: Option<i64>) -> String {
        self.summarize(number, precision, max_precision, false)
    }

    fn summarize(
        &self,
        number: impl Into<PhpNumber>,
        precision: i64,
        max_precision: Option<i64>,
        abbreviate: bool,
    ) -> String {
        let digits = max_precision.map_or(Precision::Exact(precision), Precision::Max);
        super::summarize(number.into(), precision, abbreviate, |value| {
            self.format(value, Some(digits))
        })
    }

    /// Formats a decimal as `Number::format($number, $precision, $maxPrecision, $locale)`.
    ///
    /// ~~~
    /// use laravel_rust_format_core::number::{IcuData, Locale, Precision};
    /// let locale = Locale::new("en_IN", IcuData::Icu76).unwrap();
    /// assert_eq!(locale.format(1234567.5, Some(Precision::Exact(2))), "12,34,567.50");
    /// ~~~
    pub fn format(&self, number: impl Into<PhpNumber>, precision: Option<Precision>) -> String {
        self.patterns.format(number.into(), precision)
    }

    /// Formats an existing percentage as `Number::percentage($number, $precision, $maxPrecision, $locale)`.
    ///
    /// ~~~
    /// use laravel_rust_format_core::number::{IcuData, Locale, Precision};
    /// let locale = Locale::new("fr", IcuData::Icu76).unwrap();
    /// assert_eq!(locale.percentage(12.5, Precision::Exact(1)), "12,5\u{a0}%");
    /// ~~~
    pub fn percentage(&self, number: impl Into<PhpNumber>, precision: Precision) -> String {
        self.patterns.percentage(number.into(), precision)
    }

    /// Formats a currency as `Number::currency($number, $in, $locale, $precision)`.
    ///
    /// An omitted or PHP-empty code uses this context's default. An invalid code returns `None`.
    ///
    /// ~~~
    /// use laravel_rust_format_core::number::{IcuData, Locale};
    /// let locale = Locale::new("de_CH", IcuData::Icu76).unwrap();
    /// assert_eq!(locale.currency(-1234.5, Some("CHF"), None).as_deref(), Some("CHF-1’234.50"));
    /// ~~~
    pub fn currency(&self, number: impl Into<PhpNumber>, code: Option<&str>, precision: Option<i64>) -> Option<String> {
        let code = code.filter(|s| !s.is_empty() && *s != "0").unwrap_or(self.currency);
        self.patterns
            .currency(self.tables, number.into(), code, self.icu, precision)
    }

    /// Parses a localized decimal as `Number::parse($string, $type, $locale)`.
    ///
    /// ICU can stop after a valid prefix. Invalid leading text, invalid grouping and
    /// integer overflow return `None`, which represents PHP's `false`.
    ///
    /// ~~~
    /// use laravel_rust_format_core::{PhpNumber, number::{IcuData, Locale, ParseType}};
    /// let fr = Locale::new("fr", IcuData::Icu76).unwrap();
    /// assert_eq!(fr.parse("1 234,50 kg", ParseType::Float), Some(PhpNumber::Float(1234.5)));
    /// assert_eq!(fr.parse("kg 1 234", ParseType::Float), None);
    /// ~~~
    pub fn parse(&self, input: &str, output: ParseType) -> Option<PhpNumber> {
        let parser = localized::data(self.icu).parser(self.tables)?;
        let style = self.patterns.decimal();
        parser.parse(self.id, input, output.bits(), style.infinity, style.nan)
    }

    /// Parses an integer as `Number::parseInt($string, $locale)`.
    ///
    /// PHP's `false` maps to `None`. Fractional values truncate toward zero.
    ///
    /// ~~~
    /// use laravel_rust_format_core::number::{IcuData, Locale};
    /// let de = Locale::new("de", IcuData::Icu76).unwrap();
    /// assert_eq!(de.parse_int("−1.234,9"), Some(-1234));
    /// ~~~
    pub fn parse_int(&self, input: &str) -> Option<i64> {
        match self.parse(input, ParseType::Int64)? {
            PhpNumber::Int(value) => Some(value),
            PhpNumber::Float(_) => None,
        }
    }

    /// Parses a double as `Number::parseFloat($string, $locale)`.
    ///
    /// PHP's `false` maps to `None`. A successful parse preserves negative zero.
    ///
    /// ~~~
    /// use laravel_rust_format_core::number::{IcuData, Locale};
    /// let fr = Locale::new("fr", IcuData::Icu76).unwrap();
    /// assert_eq!(fr.parse_float("1\u{202f}234,50"), Some(1234.5));
    /// ~~~
    pub fn parse_float(&self, input: &str) -> Option<f64> {
        self.parse(input, ParseType::Float).map(PhpNumber::as_f64)
    }

    /// Spells a number as `Number::spell($number, $locale, $after, $until)`.
    ///
    /// Numbers outside the exclusive spelling range use localized decimal formatting.
    /// Additional rule sets are available with the `number-locale-all` feature.
    ///
    /// ~~~
    /// use laravel_rust_format_core::number::{IcuData, Locale};
    /// let fr = Locale::new("fr", IcuData::Icu76).unwrap();
    /// assert_eq!(fr.spell(30, None, Some(50)).as_deref(), Ok("trente"));
    /// assert_eq!(fr.spell(1234, None, Some(1234)).as_deref(), Ok("1\u{202f}234"));
    /// ~~~
    pub fn spell(&self, number: impl Into<PhpNumber>, after: Option<i64>, until: Option<i64>) -> Result<String> {
        let number = number.into();
        if use_decimal(number, after, until) {
            return Ok(self.format(number, None));
        }
        self.spellout(number, Kind::Spell)
    }

    /// Spells an ordinal as `Number::spellOrdinal($number, $locale)`.
    ///
    /// If ICU rejects the requested public rule set, Laravel uses the locale's ordinary spellout.
    ///
    /// ~~~
    /// use laravel_rust_format_core::number::{IcuData, Locale};
    /// let de = Locale::new("de", IcuData::Icu76).unwrap();
    /// assert_eq!(de.spell_ordinal(12).as_deref(), Ok("zwölfte"));
    /// ~~~
    pub fn spell_ordinal(&self, number: impl Into<PhpNumber>) -> Result<String> {
        self.spellout(number.into(), Kind::SpellOrdinal)
    }

    /// Formats an ordinal as `Number::ordinal($number, $locale)`.
    ///
    /// The displayed digits and ordinal affix follow the locale's ICU rules.
    ///
    /// ~~~
    /// use laravel_rust_format_core::number::{IcuData, Locale};
    /// let es = Locale::new("es", IcuData::Icu76).unwrap();
    /// assert_eq!(es.ordinal(22).as_deref(), Ok("22.º"));
    /// ~~~
    pub fn ordinal(&self, number: impl Into<PhpNumber>) -> Result<String> {
        self.spellout(number.into(), Kind::Ordinal)
    }

    fn spellout(&self, number: PhpNumber, kind: Kind) -> Result<String> {
        let formats = localized::data(self.icu)
            .formats(self.id)
            .ok_or_else(|| Error::unsupported(format!("unsupported ICU spellout or ordinal locale {:?}", self.id)))?;
        if number == PhpNumber::Int(i64::MIN) {
            return Ok(self.format(number, None));
        }
        formats
            .format(number, self.patterns.decimal(), kind)
            .ok_or_else(|| Error::unsupported(format!("unsupported ICU rule in locale {:?}", self.id)))
    }
}

fn english_spell(number: PhpNumber, kind: Kind) -> String {
    Locale::new("en", IcuData::default())
        .or_else(|_| Locale::new("en", IcuData::Icu76))
        .and_then(|locale| locale.spellout(number, kind))
        .unwrap_or_else(|_| super::format(number))
}

fn require_tables(icu: IcuData) -> Result<&'static Tables> {
    tables(icu).ok_or_else(|| Error::unsupported(format!("ICU {} locale data has not been generated", icu.version())))
}

fn use_decimal(n: PhpNumber, after: Option<i64>, until: Option<i64>) -> bool {
    match n {
        PhpNumber::Int(n) => after.is_some_and(|after| n <= after) || until.is_some_and(|until| n >= until),
        PhpNumber::Float(n) => {
            after.is_some_and(|after| n <= after as f64) || until.is_some_and(|until| n >= until as f64)
        }
    }
}
