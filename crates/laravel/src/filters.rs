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
        ("str_camel", str::camel),
        ("str_kebab", str::kebab),
        ("str_squish", str::squish),
        ("str_apa", str::apa),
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

    register_string_filters(env);

    add_number_filter(env, "number_format_intl", |value, args| {
        let precision = precision(args, None)?;
        if let Some(locale) = number_locale(args)? {
            return Ok(locale.format(value, precision));
        }
        Ok(match precision {
            Some(precision) => number::format_with(value, precision),
            None => number::format(value),
        })
    });
    for (name, transform) in [
        (
            "number_file_size",
            number::file_size_with as fn(PhpNumber, Precision) -> String,
        ),
        ("number_abbreviate", number::abbreviate_with),
    ] {
        add_number_filter(env, name, move |value, args| {
            Ok(transform(
                value,
                precision(args, Some(0))?.unwrap_or(Precision::Exact(0)),
            ))
        });
    }
    add_number_filter(env, "number_percentage", |value, args| {
        let precision = precision(args, Some(0))?.unwrap_or(Precision::Exact(0));
        Ok(match number_locale(args)? {
            Some(locale) => locale.percentage(value, precision),
            None => number::percentage_with(value, precision),
        })
    });
    let currency = config.currency.clone();
    add_number_filter(env, "number_currency", move |value, args| {
        let code = args.optional("code")?;
        let precision = args.optional("precision")?;
        let formatted = match number_locale(args)? {
            Some(locale) => locale.with_currency(&currency).currency(value, code, precision),
            None => number::currency_with(value, code.unwrap_or(&currency), number::IcuData::default(), precision),
        };
        formatted.ok_or_else(|| invalid(format!("can't format currency code {:?}", code.unwrap_or(&currency))))
    });
    add_number_filter(env, "number_for_humans", |value, args| {
        let precision = precision(args, Some(0))?.unwrap_or(Precision::Exact(0));
        let abbreviate = args.optional("abbreviate")?.unwrap_or(false);
        Ok(number::for_humans_with(value, precision, abbreviate))
    });
    add_number_filter(env, "number_ordinal", |value, args| match number_locale(args)? {
        Some(locale) => locale.ordinal(value).map_err(core_error),
        None => Ok(number::ordinal(value)),
    });
    add_number_filter(env, "number_spell", |value, args| {
        let locale = number_locale(args)?;
        let after = args.optional("after")?;
        let until = args.optional("until")?;
        match locale {
            Some(locale) => locale.spell(value, after, until).map_err(core_error),
            None => Ok(number::spell_with(value, after, until)),
        }
    });
    add_number_filter(env, "number_spell_ordinal", |value, args| match number_locale(args)? {
        Some(locale) => locale.spell_ordinal(value).map_err(core_error),
        None => Ok(number::spell_ordinal(value)),
    });

    register_date_filters(env, TimeZone::get(&config.timezone));
}

fn register_string_filters(env: &mut Environment<'static>) {
    for (name, transform) in [
        ("str_after", str::after as for<'a> fn(&'a str, &str) -> &'a str),
        ("str_after_last", str::after_last),
        ("str_before", str::before),
        ("str_before_last", str::before_last),
    ] {
        add_text_filter(env, name, move |value, args| {
            Ok(transform(value, args.required("search")?).to_owned())
        });
    }
    for (name, transform) in [
        (
            "str_between",
            str::between as for<'a> fn(&'a str, &str, &str) -> &'a str,
        ),
        ("str_between_first", str::between_first),
    ] {
        add_text_filter(env, name, move |value, args| {
            Ok(transform(value, args.required("from")?, args.required("to")?).to_owned())
        });
    }
    add_text_filter(env, "str_snake", |value, args| {
        Ok(str::snake_with(value, args.optional("delimiter")?.unwrap_or("_")))
    });
    add_text_filter(env, "str_studly", |value, args| {
        Ok(str::studly_with(value, args.optional("normalize")?.unwrap_or(false)))
    });
    add_text_filter(env, "str_initials", |value, args| {
        Ok(str::initials_with(value, args.optional("capitalize")?.unwrap_or(false)))
    });
    add_text_filter(env, "str_mask", |value, args| {
        str::mask_with(
            value,
            args.required("character")?,
            args.required("index")?,
            args.optional("length")?,
        )
        .map_err(core_error)
    });
    for (name, transform) in [
        (
            "str_pad_left",
            str::pad_left_with as fn(&str, i64, &str) -> crate::Result<String>,
        ),
        ("str_pad_right", str::pad_right_with),
        ("str_pad_both", str::pad_both_with),
    ] {
        add_text_filter(env, name, move |value, args| {
            transform(value, args.required("length")?, args.optional("pad")?.unwrap_or(" ")).map_err(core_error)
        });
    }
    add_text_filter(env, "str_replace", |value, args| {
        Ok(str::replace_with(
            args.required("search")?,
            args.required("replacement")?,
            value,
            args.optional("case_sensitive")?.unwrap_or(true),
        ))
    });
    add_text_filter(env, "str_word_wrap", |value, args| {
        str::word_wrap_with(
            value,
            args.optional("width")?.unwrap_or(75),
            args.optional("line_break")?.unwrap_or("\n"),
            args.optional("cut_long_words")?.unwrap_or(false),
        )
        .map_err(core_error)
    });
    add_text_filter(env, "str_match", |value, args| {
        str::match_first(args.required("pattern")?, value)
            .map(str::to_owned)
            .map_err(core_error)
    });
    add_text_filter(env, "str_is_match", |value, args| {
        str::is_match(args.required::<&str>("pattern")?, value).map_err(core_error)
    });
    add_text_filter(env, "str_replace_matches", |value, args| {
        str::replace_matches_with_limit(
            args.required::<&str>("pattern")?,
            args.required("replacement")?,
            value,
            args.optional("limit")?.unwrap_or(-1),
        )
        .map_err(core_error)
    });
    for (name, render) in [
        (
            "str_markdown",
            str::markdown_with as fn(&str, &str::MarkdownOptions<'_>) -> String,
        ),
        ("str_inline_markdown", str::inline_markdown_with),
    ] {
        add_text_filter(env, name, move |value, args| {
            let html_input = match args.optional("html_input")?.unwrap_or("allow") {
                "allow" => str::HtmlInput::Allow,
                "escape" => str::HtmlInput::Escape,
                "strip" => str::HtmlInput::Strip,
                mode => return Err(invalid(format!("unknown html_input mode {mode:?}"))),
            };
            Ok(render(
                value,
                &str::MarkdownOptions {
                    html_input,
                    allow_unsafe_links: args.optional("allow_unsafe_links")?.unwrap_or(true),
                    soft_break: args.optional("soft_break")?.unwrap_or("\n"),
                },
            ))
        });
    }

    add_text_filter(env, "php_nl2br", |value, args| {
        Ok(php::nl2br_with(value, args.optional("is_xhtml")?.unwrap_or(true)))
    });
    add_text_filter(env, "php_str_pad", |value, args| {
        let length = args.required("length")?;
        let pad = args.optional("pad")?.unwrap_or(" ");
        let side = args.optional("side")?.unwrap_or(1);
        let side = php::Pad::from_php(side).ok_or_else(|| invalid("side must be 0 (left), 1 (right), or 2 (both)"))?;
        template_utf8(php::str_pad_with(value, length, pad, side))
    });
    add_text_filter(env, "php_wordwrap", |value, args| {
        template_utf8(php::wordwrap_with(
            value,
            args.optional("width")?.unwrap_or(75),
            args.optional("line_break")?.unwrap_or("\n"),
            args.optional("cut_long_words")?.unwrap_or(false),
        ))
    });
    add_text_filter(env, "php_strip_tags", |value, args| {
        let allowed = args.next("allowed_tags")?;
        if absent(&allowed) {
            return Ok(php::strip_tags(value, &php::PhpValue::Null));
        }
        if allowed.kind() == ValueKind::Seq {
            let mut tags = php::PhpArray::default();
            for tag in allowed.try_iter()? {
                tags.append(php::PhpValue::String(text(&tag)?.to_owned()))
                    .map_err(core_error)?;
            }
            return Ok(php::strip_tags(value, &tags));
        }
        Ok(php::strip_tags(value, text(&allowed)?))
    });
}

fn template_utf8(bytes: crate::Result<Vec<u8>>) -> Result<String, Error> {
    String::from_utf8(bytes.map_err(core_error)?)
        .map_err(|error| invalid("the PHP byte result is not valid UTF-8").with_source(error))
}

fn core_error(error: crate::Error) -> Error {
    invalid(error.to_string()).with_source(error)
}

fn number_locale(args: &mut Arguments<'_>) -> Result<Option<number::Locale<'static>>, Error> {
    args.optional::<&str>("locale")?
        .map(|code| number::Locale::new(code, number::IcuData::default()).map_err(core_error))
        .transpose()
}

fn carbon_locale(args: &mut Arguments<'_>) -> Result<carbon::Locale, Error> {
    Ok(args
        .optional::<&str>("locale")?
        .map_or_else(carbon::Locale::default, carbon::Locale::new))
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
    for (name, format) in [
        (
            "carbon_iso_format",
            carbon::iso_format_in as fn(carbon::Locale, ZonedDateTime, &str) -> String,
        ),
        ("carbon_translated_format", carbon::translated_format_in),
    ] {
        let parse = parse.clone();
        add_filter(env, name, move |value, args| {
            let pattern = args.required("format")?;
            Ok(format(carbon_locale(args)?, parse(value)?, pattern))
        });
    }
    add_filter(env, "carbon_calendar", {
        let parse = parse.clone();
        move |value, args| {
            let reference = args.required::<Value>("reference")?;
            Ok(carbon::calendar_in(
                carbon_locale(args)?,
                parse(value)?,
                parse(&reference)?,
            ))
        }
    });
    add_filter(env, "carbon_diff_for_humans_in", {
        let parse = parse.clone();
        move |value, args| {
            let other = args.required::<Value>("other")?;
            Ok(carbon::diff_for_humans_in(
                carbon_locale(args)?,
                parse(value)?,
                Relative::To(&parse(&other)?),
            ))
        }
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
