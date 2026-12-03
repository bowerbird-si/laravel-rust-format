use jiff::ZonedDateTime;
use jiff::civil::Time;
use jiff::fmt::temporal::{DateTimeParser, PiecesOffset};
use jiff::tz::TimeZone;
use laravel::context::Context;
use laravel::view::minijinja::value::{ArgType, Kwargs, Rest, ValueKind};
use laravel::view::minijinja::{Environment, Error, ErrorKind, Value};

use crate::carbon::{self, DiffForHumans, DiffSyntax, Relative};
use crate::number::{self, Precision};
use crate::{FormattingConfig, PhpNumber, php, str};

/// Adds the PHP, Laravel Str and Number, and Carbon filters and the `plural` function
/// to an existing MiniJinja environment.
///
/// See the [crate-level filter reference](crate#filter-reference) for arguments and examples.
/// With no explicit comparison date, `diff_for_humans` requires a Laravel application context.
/// The functions keep MiniJinja's normal escaping rules.
///
/// ```
/// use laravel::view::minijinja::{Environment, context};
/// use laravel_rust_format::{FormattingConfig, register_filters};
///
/// let mut env = Environment::new();
/// register_filters(&mut env, &FormattingConfig::default());
/// assert_eq!(env.render_str("{{ 1234.5|number_format(2) }}", context! {}).unwrap(), "1,234.50");
/// ```
pub fn register_filters(env: &mut Environment<'static>, config: &FormattingConfig) {
    add_number_filter(env, "number_format", |value, args| {
        let decimals = args.optional("decimals")?.unwrap_or(0);
        let point = args.optional("dec_point")?.unwrap_or(".");
        let separator = args.optional("thousands_sep")?.unwrap_or(",");
        Ok(php::number_format_with(value, decimals, point, separator))
    });
    add_number_filter(env, "php_round", |value, args| {
        let rounded = php::round(value, args.optional("precision")?.unwrap_or(0));
        // The upper bound is exclusive since i64::MAX itself rounds to 2^63 as f64.
        if rounded.fract() == 0.0 && (i64::MIN as f64..-(i64::MIN as f64)).contains(&rounded) {
            Ok(Value::from(rounded as i64))
        } else {
            Ok(Value::from(rounded))
        }
    });
    add_number_filter(env, "php_echo", |value, _| Ok(php::echo(value)));

    for (name, transform) in [
        ("ucfirst", php::ucfirst as fn(&str) -> String),
        ("php_lcfirst", php::lcfirst),
        ("php_strtolower", php::strtolower),
        ("php_strtoupper", php::strtoupper),
        ("str_title", str::title),
        ("str_headline", str::headline),
        ("str_ucfirst", str::ucfirst),
        ("str_lcfirst", str::lcfirst),
        ("str_upper", str::upper),
        ("str_lower", str::lower),
        ("str_singular", str::singular),
    ] {
        add_text_filter(env, name, move |value, _| Ok(transform(value)));
    }
    add_text_filter(env, "php_ucwords", |value, args| {
        Ok(match args.optional("separators")? {
            Some(separators) => php::ucwords_with(value, separators),
            None => php::ucwords(value),
        })
    });
    add_text_filter(env, "str_limit", |value, args| {
        let limit = str::Limit::new(args.optional("limit")?.unwrap_or(100)).end(args.optional("end")?.unwrap_or("..."));
        let limit = if args.optional("preserve_words")?.unwrap_or(false) {
            limit.preserve_words()
        } else {
            limit
        };
        Ok(limit.apply(value))
    });
    add_text_filter(env, "str_words", |value, args| {
        let words = args.optional("words")?.unwrap_or(100);
        let end = args.optional("end")?.unwrap_or("...");
        Ok(str::words_with(value, words, end))
    });
    add_text_filter(env, "str_slug", |value, args| {
        let separator = args.optional("separator")?.unwrap_or("-");
        let language = args.next("language")?;
        let language = if language.is_undefined() {
            Some("en")
        } else if language.is_none() {
            None
        } else {
            Some(text(&language)?)
        };
        Ok(str::Slug::new().separator(separator).language(language).apply(value))
    });
    add_text_filter(env, "str_ascii", |value, args| {
        Ok(str::ascii_with(value, args.optional("language")?.unwrap_or("en")))
    });
    add_text_filter(env, "str_plural", |word, args| {
        let count = args
            .optional::<NumericArgument>("count")?
            .map_or(PhpNumber::Int(2), |number| number.0);
        if args.optional("prepend_count")?.unwrap_or(false) {
            Ok(str::plural_with_count(word, count))
        } else {
            Ok(str::plural(word, count))
        }
    });
    env.add_function("plural", |positional: Rest<Value>, keywords: Kwargs| {
        let mut args = Arguments::new(&positional, &keywords);
        let word = args.next("word")?;
        if absent(&word) {
            return Ok(String::new());
        }
        let NumericArgument(count) = args.required("count")?;
        args.finish()?;
        Ok(str::plural(text(&word)?, count))
    });

    add_number_filter(env, "number_format_intl", |value, args| {
        Ok(match precision(args, None)? {
            Some(precision) => number::format_with(value, precision),
            None => number::format(value),
        })
    });
    for (name, transform) in [
        (
            "number_file_size",
            number::file_size_with as fn(PhpNumber, Precision) -> String,
        ),
        ("number_percentage", number::percentage_with),
        ("number_abbreviate", number::abbreviate_with),
    ] {
        add_number_filter(env, name, move |value, args| {
            Ok(transform(
                value,
                precision(args, Some(0))?.unwrap_or(Precision::Exact(0)),
            ))
        });
    }
    let currency = config.currency.clone();
    add_number_filter(env, "number_currency", move |value, args| {
        let code = args.optional("code")?.unwrap_or(currency.as_str());
        let precision = args.optional("precision")?;
        number::currency_with(value, code, number::IcuData::default(), precision)
            .ok_or_else(|| invalid(format!("number_currency can't format currency code {code:?}")))
    });
    add_number_filter(env, "number_for_humans", |value, args| {
        let precision = precision(args, Some(0))?.unwrap_or(Precision::Exact(0));
        let abbreviate = args.optional("abbreviate")?.unwrap_or(false);
        Ok(number::for_humans_with(value, precision, abbreviate))
    });
    add_number_filter(env, "number_ordinal", |value, _| Ok(number::ordinal(value)));

    register_date_filters(env, TimeZone::get(&config.timezone));
}

fn register_date_filters(env: &mut Environment<'static>, timezone: Result<TimeZone, jiff::Error>) {
    let parse = move |value: &Value| {
        let zone = timezone
            .as_ref()
            .map_err(|error| invalid(format!("FORMATTING_TIMEZONE: {error}")))?;
        parse_date(value, zone)
    };
    add_filter(env, "carbon_format", {
        let parse = parse.clone();
        move |value, args| Ok(carbon::format(parse(value)?, args.required("format")?))
    });
    add_filter(env, "carbon_iso8601", {
        let parse = parse.clone();
        move |value, _| Ok(carbon::to_iso8601_string(parse(value)?))
    });
    add_filter(env, "carbon_iso_string", {
        let parse = parse.clone();
        move |value, _| Ok(carbon::to_iso_string(parse(value)?).unwrap_or_default())
    });
    add_filter(env, "carbon_date_string", {
        let parse = parse.clone();
        move |value, _| Ok(carbon::to_date_string(parse(value)?))
    });
    add_filter(env, "diff_for_humans", move |value, args| {
        let value = parse(value)?;
        let other = args.next("other")?;
        let other = (!absent(&other)).then(|| parse(&other)).transpose()?;
        let relative = match &other {
            Some(other) => Relative::To(other),
            None if Context::current().is_some() => Relative::Now(laravel::now()),
            None => {
                return Err(invalid(
                    "give diff_for_humans an explicit other date outside a Laravel application",
                ));
            }
        };
        diff_for_humans(&value, relative, args)
    });
}

fn diff_for_humans(date: &ZonedDateTime, relative: Relative<'_>, args: &mut Arguments<'_>) -> Result<String, Error> {
    let short = args.optional("short")?.unwrap_or(false);
    let parts = args.optional("parts")?.unwrap_or(1);
    let join = args.next("join")?;
    let just_now = args.optional("just_now")?.unwrap_or(false);
    let minimum_unit = args.optional::<&str>("minimum_unit")?;
    let skip = args.optional::<Vec<Value>>("skip")?.unwrap_or_default();
    let skip = skip.iter().map(text).collect::<Result<Vec<_>, _>>()?;
    let mut diff = DiffForHumans::new()
        .parts(parts)
        .options(args.optional("options")?.unwrap_or(0))
        .skip(&skip);

    if let Some(unit) = minimum_unit {
        diff = diff.minimum_unit(unit);
    }
    diff = match join.kind() {
        ValueKind::None | ValueKind::Undefined => diff,
        ValueKind::Bool if join.is_true() => diff.join(),
        ValueKind::Bool => diff,
        ValueKind::String => diff.join_with(text(&join)?),
        _ => return Err(invalid("join must be a boolean or a string")),
    };
    if let Some(glue) = args.optional("last_glue")? {
        diff = diff.join_with_last(text(&join)?, glue);
    }
    diff = diff.syntax(match args.optional("syntax")?.unwrap_or("auto") {
        "auto" => DiffSyntax::Auto,
        "absolute" => DiffSyntax::Absolute,
        "relative_to_now" => DiffSyntax::RelativeToNow,
        "relative_to_other" => DiffSyntax::RelativeToOther,
        syntax => return Err(invalid(format!("unknown diff_for_humans syntax {syntax:?}"))),
    });

    let flags: [(bool, fn(_) -> _); 10] = [
        (short, DiffForHumans::short),
        (just_now, DiffForHumans::just_now),
        (args.optional("a_unit")?.unwrap_or(false), DiffForHumans::a_unit),
        (
            args.optional("no_zero_diff")?.unwrap_or(false),
            DiffForHumans::no_zero_diff,
        ),
        (
            args.optional("one_day_words")?.unwrap_or(false),
            DiffForHumans::one_day_words,
        ),
        (
            args.optional("two_day_words")?.unwrap_or(false),
            DiffForHumans::two_day_words,
        ),
        (
            args.optional("sequential_parts_only")?.unwrap_or(false),
            DiffForHumans::sequential_parts_only,
        ),
        (args.optional("round")?.unwrap_or(false), DiffForHumans::round),
        (args.optional("floor")?.unwrap_or(false), DiffForHumans::floor),
        (args.optional("ceil")?.unwrap_or(false), DiffForHumans::ceil),
    ];
    for (enabled, apply) in flags {
        if enabled {
            diff = apply(diff);
        }
    }
    Ok(diff.apply(date, relative))
}

fn parse_date(value: &Value, timezone: &TimeZone) -> Result<ZonedDateTime, Error> {
    static PARSER: DateTimeParser = DateTimeParser::new();
    let input = text(value)?;
    let pieces = PARSER.parse_pieces(input).map_err(|error| {
        invalid(format!(
            "can't read {input:?} as a date (use YYYY-MM-DD or an ISO 8601 date-time): {error}"
        ))
    })?;
    let date = if pieces.time_zone_annotation().is_some() {
        PARSER.parse_zoned_datetime(input)
    } else if matches!(pieces.offset(), Some(PiecesOffset::Zulu)) {
        PARSER
            .parse_timestamp(input)
            .map(|timestamp| timestamp.to_zoned_datetime(timezone.clone()))
    } else {
        let zone = pieces.to_numeric_offset().map_or(TimeZone::UTC, TimeZone::fixed);
        let time = pieces.time().unwrap_or_else(Time::midnight);
        pieces.date().to_datetime(time).to_zoned_datetime(zone)
    };
    date.map_err(|error| invalid(format!("can't read {input:?} as a date: {error}")))
}

fn precision(args: &mut Arguments<'_>, default: Option<i64>) -> Result<Option<Precision>, Error> {
    let exact = args.optional("precision")?;
    let max = args.optional("max_precision")?;
    Ok(max
        .map(Precision::Max)
        .or_else(|| exact.or(default).map(Precision::Exact)))
}

fn add_text_filter<T: Into<Value>>(
    env: &mut Environment<'static>,
    name: &'static str,
    filter: impl Fn(&str, &mut Arguments<'_>) -> Result<T, Error> + Send + Sync + 'static,
) {
    add_filter(env, name, move |value, args| filter(text(value)?, args));
}

fn add_number_filter<T: Into<Value>>(
    env: &mut Environment<'static>,
    name: &'static str,
    filter: impl Fn(PhpNumber, &mut Arguments<'_>) -> Result<T, Error> + Send + Sync + 'static,
) {
    add_filter(env, name, move |value, args| filter(read_number(value)?, args));
}

fn add_filter<T: Into<Value>>(
    env: &mut Environment<'static>,
    name: &'static str,
    filter: impl Fn(&Value, &mut Arguments<'_>) -> Result<T, Error> + Send + Sync + 'static,
) {
    env.add_filter(name, move |value: &Value, positional: Rest<Value>, keywords: Kwargs| {
        if absent(value) {
            return Ok(Value::from(""));
        }
        let mut args = Arguments::new(&positional, &keywords);
        let result = filter(value, &mut args).map_err(|error| match error.detail() {
            Some(detail) => Error::new(error.kind(), format!("{name}: {detail}")).with_source(error),
            None => error,
        })?;
        args.finish()?;
        Ok(result.into())
    });
}

fn absent(value: &Value) -> bool {
    value.is_none() || value.is_undefined()
}

fn text(value: &Value) -> Result<&str, Error> {
    value
        .as_str()
        .ok_or_else(|| invalid(format!("expected a string, got {}", value.kind())))
}

fn read_number(value: &Value) -> Result<PhpNumber, Error> {
    if value.kind() == ValueKind::Bool {
        return Ok(PhpNumber::Int(i64::from(value.is_true())));
    }
    if value.is_integer()
        && let Ok(integer) = i64::try_from(value.clone())
    {
        return Ok(PhpNumber::Int(integer));
    }
    if let Ok(float) = f64::try_from(value.clone()) {
        return Ok(PhpNumber::Float(float));
    }
    value
        .as_str()
        .and_then(PhpNumber::from_numeric_str)
        .ok_or_else(|| invalid(format!("expected a number or numeric string, got {value:?}")))
}

fn invalid(message: impl Into<String>) -> Error {
    Error::new(ErrorKind::InvalidOperation, message.into())
}

struct Arguments<'a> {
    positional: std::slice::Iter<'a, Value>,
    keywords: &'a Kwargs,
}

impl<'a> Arguments<'a> {
    fn new(positional: &'a [Value], keywords: &'a Kwargs) -> Self {
        Self {
            positional: positional.iter(),
            keywords,
        }
    }

    fn optional<T: ArgType<'a, Output = T>>(&mut self, name: &'a str) -> Result<Option<T>, Error> {
        if let Some(value) = self.positional.next() {
            if self.keywords.has(name) {
                return Err(invalid(format!("argument {name:?} was given twice")));
            }
            Option::<T>::from_value(Some(value))
        } else {
            self.keywords.get(name)
        }
    }

    fn required<T: ArgType<'a, Output = T>>(&mut self, name: &'a str) -> Result<T, Error> {
        self.optional(name)?
            .ok_or_else(|| Error::new(ErrorKind::MissingArgument, format!("missing argument {name:?}")))
    }

    fn next(&mut self, name: &'a str) -> Result<Value, Error> {
        if let Some(value) = self.positional.next() {
            if self.keywords.has(name) {
                return Err(invalid(format!("argument {name:?} was given twice")));
            }
            Ok(value.clone())
        } else if self.keywords.has(name) {
            self.keywords.get(name)
        } else {
            Ok(Value::UNDEFINED)
        }
    }

    fn finish(self) -> Result<(), Error> {
        if self.positional.len() != 0 {
            return Err(Error::from(ErrorKind::TooManyArguments));
        }
        self.keywords.assert_all_used()
    }
}

impl<'a> ArgType<'a> for NumericArgument {
    type Output = Self;

    fn from_value(value: Option<&Value>) -> Result<Self, Error> {
        read_number(value.ok_or_else(|| Error::from(ErrorKind::MissingArgument))?).map(Self)
    }
}

struct NumericArgument(PhpNumber);
