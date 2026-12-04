use jiff::civil::Time;
use jiff::fmt::temporal::{DateTimeParser, PiecesOffset};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ZonedDateTime};
use laravel::context::Context;
use laravel::view::minijinja::value::{ArgType, Kwargs, Rest, ValueKind};
use laravel::view::minijinja::{Environment, Error, ErrorKind, Value};

use crate::carbon::{self, DiffForHumans, DiffSyntax, Relative};
use crate::number::{self, Precision};
use crate::php::Limits;
use crate::{FormattingConfig, PhpNumber, php, str};

/// Adds PHP, Laravel Str and Number, and Carbon filters and globals
/// to an existing MiniJinja environment.
///
/// See the [crate-level filter reference](crate#filter-reference) for arguments and examples.
/// With no explicit comparison date, `diff_for_humans` requires a Laravel application context.
/// Outputs follow MiniJinja autoescaping, with HTML-safe values from `php_e` and `blade_json`.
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
    let limits = config.limits;
    add_number_filter(env, limits, "number_format", move |value, args| {
        let decimals = args.optional("decimals")?.unwrap_or(0);
        let point = args.optional("dec_point")?.unwrap_or(".");
        let separator = args.optional("thousands_sep")?.unwrap_or(",");
        args.finish()?;
        php::number_format_with_limits(value, decimals, point, separator, limits).map_err(core_error)
    });
    add_number_filter(env, limits, "php_round", |value, args| {
        let precision = args.optional("precision")?.unwrap_or(0);
        let mode = args
            .keyword::<Value>("mode")?
            .map(rounding_mode)
            .transpose()?
            .unwrap_or_default();
        args.finish()?;
        Ok(php::round_with(value, precision, mode))
    });
    add_number_filter(env, limits, "php_echo", |value, args| {
        args.finish()?;
        Ok(php::echo(value))
    });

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
        add_text_filter(env, limits, name, move |value, args| {
            args.finish()?;
            Ok(transform(value))
        });
    }
    add_text_filter(env, limits, "php_ucwords", |value, args| {
        let separators = args.optional("separators")?;
        args.finish()?;
        Ok(match separators {
            Some(separators) => php::ucwords_with(value, separators),
            None => php::ucwords(value),
        })
    });
    add_text_filter(env, limits, "str_limit", |value, args| {
        let limit = str::Limit::new(args.optional("limit")?.unwrap_or(100)).end(args.optional("end")?.unwrap_or("..."));
        let limit = if args.optional("preserve_words")?.unwrap_or(false) {
            limit.preserve_words()
        } else {
            limit
        };
        args.finish()?;
        Ok(limit.apply(value))
    });
    add_text_filter(env, limits, "str_words", |value, args| {
        let words = args.optional("words")?.unwrap_or(100);
        let end = args.optional("end")?.unwrap_or("...");
        args.finish()?;
        Ok(str::words_with(value, words, end))
    });
    add_text_filter(env, limits, "str_slug", |value, args| {
        let separator = args.optional("separator")?.unwrap_or("-");
        let language = args.next("language")?;
        let language = if language.is_undefined() {
            Some("en")
        } else if language.is_none() {
            None
        } else {
            Some(text(&language)?)
        };
        args.finish()?;
        Ok(str::Slug::new().separator(separator).language(language).apply(value))
    });
    add_text_filter(env, limits, "str_ascii", |value, args| {
        let language = args.optional("language")?.unwrap_or("en");
        args.finish()?;
        Ok(str::ascii_with(value, language))
    });
    add_text_filter(env, limits, "str_plural", |word, args| {
        let count = args
            .optional::<NumericArgument>("count")?
            .map_or(PhpNumber::Int(2), |number| number.0);
        let prepend_count = args.optional("prepend_count")?.unwrap_or(false);
        args.finish()?;
        if prepend_count {
            Ok(str::plural_with_count(word, count))
        } else {
            Ok(str::plural(word, count))
        }
    });
    env.add_function("plural", move |positional: Rest<Value>, keywords: Kwargs| {
        let apply = || {
            let mut args = Arguments::new(&positional, &keywords);
            let word = args.next("word")?;
            let count = args.optional::<NumericArgument>("count")?;
            args.finish()?;
            if absent(&word) {
                return Ok(Value::from(""));
            }
            let NumericArgument(count) = count.ok_or_else(|| missing("count"))?;
            check_output(Value::from(str::plural(text(&word)?, count)), limits)
        };
        apply().map_err(|error| named_error("plural", error))
    });

    crate::filters_php::register_php_filters(env, limits);
    register_string_filters(env, limits);

    add_number_filter(env, limits, "number_format_intl", |value, args| {
        let precision = precision(args, None)?;
        let locale = number_locale(args)?;
        args.finish()?;
        if let Some(locale) = locale {
            return Ok(locale.format(value, precision));
        }
        Ok(match precision {
            Some(precision) => number::format_with(value, precision),
            None => number::format(value),
        })
    });
    add_number_filter(env, limits, "number_file_size", |value, args| {
        let precision = precision(args, Some(0))?.unwrap_or(Precision::Exact(0));
        let locale = number_locale(args)?;
        args.finish()?;
        Ok(match locale {
            Some(locale) => locale.file_size(value, precision),
            None => number::file_size_with(value, precision),
        })
    });
    for name in ["number_abbreviate", "number_for_humans"] {
        add_number_filter(env, limits, name, move |value, args| {
            let precision = args.optional("precision")?.unwrap_or(0);
            let max_precision = args.optional("max_precision")?;
            let abbreviate = name == "number_abbreviate" || args.optional("abbreviate")?.unwrap_or(false);
            let locale = number_locale(args)?;
            args.finish()?;
            let locale = match (locale, max_precision) {
                (Some(locale), _) => Some(locale),
                // Both PHP precision arguments influence the zero branch.
                (None, Some(_)) => Some(number::Locale::new("en", number::IcuData::default()).map_err(core_error)?),
                (None, None) => None,
            };
            if let Some(locale) = locale {
                Ok(if abbreviate {
                    locale.abbreviate(value, precision, max_precision)
                } else {
                    locale.for_humans(value, precision, max_precision)
                })
            } else {
                Ok(number::for_humans_with(value, Precision::Exact(precision), abbreviate))
            }
        });
    }
    add_number_filter(env, limits, "number_percentage", |value, args| {
        let precision = precision(args, Some(0))?.unwrap_or(Precision::Exact(0));
        let locale = number_locale(args)?;
        args.finish()?;
        Ok(match locale {
            Some(locale) => locale.percentage(value, precision),
            None => number::percentage_with(value, precision),
        })
    });
    let currency = config.currency.clone();
    add_number_filter(env, limits, "number_currency", move |value, args| {
        let code = args.optional::<&str>("code")?.filter(|code| !matches!(*code, "" | "0"));
        let precision = args.optional("precision")?;
        let locale = number_locale(args)?;
        args.finish()?;
        let formatted = match locale {
            Some(locale) => locale.with_currency(&currency).currency(value, code, precision),
            None => number::currency_with(value, code.unwrap_or(&currency), number::IcuData::default(), precision),
        };
        formatted.ok_or_else(|| {
            invalid(format!(
                "can't format currency code {:?}",
                preview(code.unwrap_or(&currency))
            ))
        })
    });
    add_number_filter(env, limits, "number_ordinal", |value, args| {
        let locale = number_locale(args)?;
        args.finish()?;
        match locale {
            Some(locale) => locale.ordinal(value).map_err(core_error),
            None => Ok(number::ordinal(value)),
        }
    });
    add_number_filter(env, limits, "number_spell", |value, args| {
        let locale = number_locale(args)?;
        let after = args.optional("after")?;
        let until = args.optional("until")?;
        args.finish()?;
        match locale {
            Some(locale) => locale.spell(value, after, until).map_err(core_error),
            None => Ok(number::spell_with(value, after, until)),
        }
    });
    add_number_filter(env, limits, "number_spell_ordinal", |value, args| {
        let locale = number_locale(args)?;
        args.finish()?;
        match locale {
            Some(locale) => locale.spell_ordinal(value).map_err(core_error),
            None => Ok(number::spell_ordinal(value)),
        }
    });

    let timezone = TimeZone::get(&config.timezone);
    register_date_filters(env, limits, timezone.clone());
    register_clock(env, limits, timezone);
}

fn register_string_filters(env: &mut Environment<'static>, limits: Limits) {
    for (name, transform) in [
        ("str_after", str::after as for<'a> fn(&'a str, &str) -> &'a str),
        ("str_after_last", str::after_last),
        ("str_before", str::before),
        ("str_before_last", str::before_last),
    ] {
        add_text_filter(env, limits, name, move |value, args| {
            let search = args.required("search")?;
            args.finish()?;
            Ok(transform(value, search).to_owned())
        });
    }
    for (name, transform) in [
        (
            "str_between",
            str::between as for<'a> fn(&'a str, &str, &str) -> &'a str,
        ),
        ("str_between_first", str::between_first),
    ] {
        add_text_filter(env, limits, name, move |value, args| {
            let from = args.required("from")?;
            let to = args.required("to")?;
            args.finish()?;
            Ok(transform(value, from, to).to_owned())
        });
    }
    add_text_filter(env, limits, "str_snake", |value, args| {
        let delimiter = args.optional("delimiter")?.unwrap_or("_");
        args.finish()?;
        Ok(str::snake_with(value, delimiter))
    });
    add_text_filter(env, limits, "str_studly", |value, args| {
        let normalize = args.optional("normalize")?.unwrap_or(false);
        args.finish()?;
        Ok(str::studly_with(value, normalize))
    });
    add_text_filter(env, limits, "str_initials", |value, args| {
        let capitalize = args.optional("capitalize")?.unwrap_or(false);
        args.finish()?;
        Ok(str::initials_with(value, capitalize))
    });
    add_text_filter(env, limits, "str_mask", |value, args| {
        let character = args.required("character")?;
        let index = args.required("index")?;
        let length = args.optional("length")?;
        args.finish()?;
        str::mask_with(value, character, index, length).map_err(core_error)
    });
    for (name, transform) in [
        (
            "str_pad_left",
            str::pad_left_with_limits as fn(&str, i64, &str, Limits) -> crate::Result<String>,
        ),
        ("str_pad_right", str::pad_right_with_limits),
        ("str_pad_both", str::pad_both_with_limits),
    ] {
        add_text_filter(env, limits, name, move |value, args| {
            let length = args.required("length")?;
            let pad = args.optional("pad")?.unwrap_or(" ");
            args.finish()?;
            transform(value, length, pad, limits).map_err(core_error)
        });
    }
    add_text_filter(env, limits, "str_replace", |value, args| {
        let search = args.required::<Value>("search")?;
        let replacement = args.required::<Value>("replacement")?;
        let case_sensitive = args.optional("case_sensitive")?.unwrap_or(true);
        args.finish()?;
        if let (Some(search), Some(replacement)) = (search.as_str(), replacement.as_str()) {
            return Ok(str::replace_with(search, replacement, value, case_sensitive));
        }
        let search = text_terms(&search)?;
        let terms = search.iter().map(text).collect::<Result<Vec<_>, _>>()?;
        if let Some(replacement) = replacement.as_str() {
            return Ok(str::replace_many(
                &terms,
                str::Replacements::All(replacement),
                value,
                case_sensitive,
            ));
        }
        let replacement = text_terms(&replacement)?;
        let replacements = replacement.iter().map(text).collect::<Result<Vec<_>, _>>()?;
        Ok(str::replace_many(
            &terms,
            str::Replacements::Each(&replacements),
            value,
            case_sensitive,
        ))
    });
    add_text_filter(env, limits, "str_contains", |value, args| {
        let needles = args.required::<Value>("needles")?;
        let ignore_case = args.optional("ignore_case")?.unwrap_or(false);
        args.finish()?;
        let needles = text_terms(&needles)?;
        let needles = needles.iter().map(text).collect::<Result<Vec<_>, _>>()?;
        Ok(str::contains_any_with(value, &needles, ignore_case))
    });
    for (name, matches) in [
        ("str_starts_with", str::starts_with_any as fn(&str, &[&str]) -> bool),
        ("str_ends_with", str::ends_with_any),
    ] {
        add_text_filter(env, limits, name, move |value, args| {
            let needles = args.required::<Value>("needles")?;
            args.finish()?;
            let needles = text_terms(&needles)?;
            let needles = needles.iter().map(text).collect::<Result<Vec<_>, _>>()?;
            Ok(matches(value, &needles))
        });
    }
    add_text_filter(env, limits, "str_substr", |value, args| {
        let start = args.required("start")?;
        let length = args.optional("length")?;
        args.finish()?;
        Ok(str::substr_with(value, start, length).to_owned())
    });
    add_text_filter(env, limits, "str_length", |value, args| {
        args.finish()?;
        Ok(str::length(value))
    });
    add_text_filter(env, limits, "str_word_wrap", |value, args| {
        let width = args.optional("width")?.unwrap_or(75);
        let line_break = args.optional("line_break")?.unwrap_or("\n");
        let cut_long_words = args.optional("cut_long_words")?.unwrap_or(false);
        args.finish()?;
        str::word_wrap_with(value, width, line_break, cut_long_words).map_err(core_error)
    });
    let regex_limits = str::RegexLimits {
        output: limits,
        ..str::RegexLimits::default()
    };
    add_text_filter(env, limits, "str_split", move |value, args| {
        let pattern = args.required("pattern")?;
        let limit = args.optional("limit")?.unwrap_or(-1);
        let flags = args.optional("flags")?.unwrap_or(0);
        args.finish()?;
        let parts = str::Pattern::with_limits(pattern, regex_limits)
            .and_then(|pattern| pattern.split_with(value, str::SplitOptions::new(limit, flags)))
            .map_err(core_error)?;
        Ok(parts
            .into_iter()
            .map(|part| match part {
                str::SplitPart::Text(text) => Value::from(text),
                str::SplitPart::Offset(text, offset) => Value::from(vec![Value::from(text), Value::from(offset)]),
            })
            .collect::<Value>())
    });
    add_text_filter(env, limits, "str_scan", move |value, args| {
        let format = args.required("format")?;
        args.finish()?;
        let values = str::scan_with_limits(value, format, limits).map_err(core_error)?;
        Ok(values.iter().map(crate::filters_php::template_value).collect::<Value>())
    });
    add_text_filter(env, limits, "str_to_boolean", |value, args| {
        args.finish()?;
        Ok(str::to_boolean(value))
    });
    add_text_filter(env, limits, "str_match", move |value, args| {
        let pattern = args.required("pattern")?;
        args.finish()?;
        str::Pattern::with_limits(pattern, regex_limits)
            .and_then(|pattern| pattern.match_first(value))
            .map(str::to_owned)
            .map_err(core_error)
    });
    add_text_filter(env, limits, "str_match_all", move |value, args| {
        let pattern = args.required("pattern")?;
        args.finish()?;
        Ok(str::Pattern::with_limits(pattern, regex_limits)
            .and_then(|pattern| pattern.match_all(value))
            .map_err(core_error)?
            .into_iter()
            .collect::<Value>())
    });
    add_text_filter(env, limits, "str_is_match", move |value, args| {
        let pattern = args.required("pattern")?;
        args.finish()?;
        str::Pattern::with_limits(pattern, regex_limits)
            .and_then(|pattern| pattern.is_match(value))
            .map_err(core_error)
    });
    add_text_filter(env, limits, "str_replace_matches", move |value, args| {
        let pattern = args.required::<Value>("pattern")?;
        let replacement = args.required::<Value>("replacement")?;
        let limit = args.optional("limit")?.unwrap_or(-1);
        args.finish()?;
        let pattern = text_terms(&pattern)?;
        let patterns = pattern.iter().map(text).collect::<Result<Vec<_>, _>>()?;
        if let Some(replacement) = replacement.as_str() {
            return str::replace_matches_with_limits(patterns.as_slice(), replacement, value, limit, regex_limits)
                .map_err(core_error);
        }
        let replacement = text_terms(&replacement)?;
        let replacements = replacement.iter().map(text).collect::<Result<Vec<_>, _>>()?;
        str::replace_matches_many_with_limits(&patterns, &replacements, value, limit, regex_limits).map_err(core_error)
    });
    #[cfg(feature = "markdown")]
    for (name, render) in [
        (
            "str_markdown",
            str::markdown_with as fn(&str, &str::MarkdownOptions<'_>) -> String,
        ),
        ("str_inline_markdown", str::inline_markdown_with),
    ] {
        add_text_filter(env, limits, name, move |value, args| {
            let html_input = match args.optional("html_input")?.unwrap_or("allow") {
                "allow" => str::HtmlInput::Allow,
                "escape" => str::HtmlInput::Escape,
                "strip" => str::HtmlInput::Strip,
                mode => return Err(invalid(format!("unknown html_input mode {:?}", preview(mode)))),
            };
            let options = str::MarkdownOptions::default()
                .html_input(html_input)
                .allow_unsafe_links(args.optional("allow_unsafe_links")?.unwrap_or(true))
                .soft_break(args.optional("soft_break")?.unwrap_or("\n"));
            args.finish()?;
            Ok(render(value, &options))
        });
    }

    add_text_filter(env, limits, "php_nl2br", |value, args| {
        let is_xhtml = args.optional("is_xhtml")?.unwrap_or(true);
        args.finish()?;
        Ok(php::nl2br_with(value, is_xhtml))
    });
    add_text_filter(env, limits, "php_str_pad", move |value, args| {
        let length = args.required("length")?;
        let pad = args.optional("pad")?.unwrap_or(" ");
        let side = args.optional("side")?.unwrap_or(1);
        let side = php::Pad::from_php(side).ok_or_else(|| invalid("side must be 0 (left), 1 (right), or 2 (both)"))?;
        args.finish()?;
        template_utf8(php::str_pad_with_limits(value, length, pad, side, limits))
    });
    add_text_filter(env, limits, "php_wordwrap", |value, args| {
        let width = args.optional("width")?.unwrap_or(75);
        let line_break = args.optional("line_break")?.unwrap_or("\n");
        let cut_long_words = args.optional("cut_long_words")?.unwrap_or(false);
        args.finish()?;
        template_utf8(php::wordwrap_with(value, width, line_break, cut_long_words))
    });
    add_text_filter(env, limits, "php_strip_tags", |value, args| {
        let allowed = args.next("allowed_tags")?;
        args.finish()?;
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

fn text_terms(value: &Value) -> Result<Vec<Value>, Error> {
    match value.kind() {
        ValueKind::String => Ok(vec![value.clone()]),
        ValueKind::Seq => value.try_iter().map(Iterator::collect),
        _ => Err(invalid("expected a string or a sequence of strings")),
    }
}

fn template_utf8(bytes: crate::Result<Vec<u8>>) -> Result<String, Error> {
    String::from_utf8(bytes.map_err(core_error)?)
        .map_err(|error| invalid("the PHP byte result is not valid UTF-8").with_source(error))
}

pub(super) fn core_error(error: crate::Error) -> Error {
    invalid(preview(error.message()))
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

fn register_date_filters(env: &mut Environment<'static>, limits: Limits, timezone: Result<TimeZone, jiff::Error>) {
    add_text_filter(env, limits, "php_strtotime", {
        let timezone = timezone.clone();
        move |value, args| {
            let base = args.optional::<i64>("base_timestamp")?;
            let zone = display_zone(&timezone, args.optional("tz")?)?;
            args.finish()?;
            let base = match base {
                Some(base) => Timestamp::from_second(base)
                    .map_err(|_| invalid("base timestamp is outside the supported date range"))?,
                None => clock()?.timestamp(),
            };
            Ok(php::strtotime(value, base, &zone).map_or_else(|| Value::from(false), Value::from))
        }
    });
    add_text_filter(env, limits, "carbon_parse", {
        let timezone = timezone.clone();
        move |value, args| {
            let zone = display_zone(&timezone, args.optional("tz")?)?;
            args.finish()?;
            let date = carbon::parse(value, &zone, ParseClock).map_err(core_error)?;
            Ok(date.to_string())
        }
    });
    add_text_filter(env, limits, "carbon_create_from_format", {
        let timezone = timezone.clone();
        move |value, args| {
            let format = args.required("format")?;
            let zone = display_zone(&timezone, args.optional("tz")?)?;
            args.finish()?;
            let date = if Context::current().is_some() {
                carbon::create_from_format_with_now(format, value, &zone, clock()?)
            } else {
                carbon::create_from_format(format, value, &zone)
            }
            .map_err(core_error)?;
            Ok(date.to_string())
        }
    });
    let parse = move |value: &Value, tz: Option<&str>| {
        let zone = display_zone(&timezone, tz)?;
        parse_date(value, &zone, tz.is_some())
    };
    add_filter(env, limits, "carbon_modify", {
        let parse = parse.clone();
        move |value, args| {
            let modifier = args.required("modifier")?;
            let tz = args.optional("tz")?;
            args.finish()?;
            let date = carbon::modify(parse(value, tz)?, modifier).map_err(core_error)?;
            Ok(date.to_string())
        }
    });
    add_filter(env, limits, "carbon_format", {
        let parse = parse.clone();
        move |value, args| {
            let format = args.required("format")?;
            let tz = args.optional("tz")?;
            args.finish()?;
            carbon::format(parse(value, tz)?, format).map_err(core_error)
        }
    });
    for (name, format) in [
        (
            "carbon_iso8601",
            carbon::to_iso8601_string as fn(ZonedDateTime) -> crate::Result<String>,
        ),
        ("carbon_date_string", carbon::to_date_string),
    ] {
        let parse = parse.clone();
        add_filter(env, limits, name, move |value, args| {
            let tz = args.optional("tz")?;
            args.finish()?;
            format(parse(value, tz)?).map_err(core_error)
        });
    }
    add_filter(env, limits, "carbon_iso_string", {
        let parse = parse.clone();
        move |value, args| {
            let tz = args.optional("tz")?;
            let keep_offset = args.optional("keep_offset")?.unwrap_or(false);
            args.finish()?;
            let date = parse(value, tz)?;
            let formatted = if keep_offset {
                carbon::to_iso_string_keep_offset(date)
            } else {
                carbon::to_iso_string(date)
            };
            Ok(formatted.map_err(core_error)?.unwrap_or_default())
        }
    });
    add_filter(env, limits, "carbon_date_time_string", {
        let parse = parse.clone();
        move |value, args| {
            let precision = args.optional("precision")?.unwrap_or("second");
            let tz = args.optional("tz")?;
            args.finish()?;
            let precision = precision.parse().map_err(core_error)?;
            carbon::to_date_time_string_with(parse(value, tz)?, precision).map_err(core_error)
        }
    });
    for (name, format) in [
        (
            "carbon_iso_format",
            carbon::iso_format_in as fn(carbon::Locale, ZonedDateTime, &str) -> crate::Result<String>,
        ),
        ("carbon_translated_format", carbon::translated_format_in),
    ] {
        let parse = parse.clone();
        add_filter(env, limits, name, move |value, args| {
            let pattern = args.required("format")?;
            let locale = carbon_locale(args)?;
            let tz = args.optional("tz")?;
            args.finish()?;
            format(locale, parse(value, tz)?, pattern).map_err(core_error)
        });
    }
    add_filter(env, limits, "carbon_calendar", {
        let parse = parse.clone();
        move |value, args| {
            let reference = args.required::<Value>("reference")?;
            let locale = carbon_locale(args)?;
            let tz = args.optional("tz")?;
            args.finish()?;
            carbon::calendar_in(locale, parse(value, tz)?, parse(&reference, tz)?).map_err(core_error)
        }
    });
    add_filter(env, limits, "carbon_diff_for_humans_in", {
        let parse = parse.clone();
        move |value, args| {
            let other = args.required::<Value>("other")?;
            let locale = carbon_locale(args)?;
            let tz = args.optional("tz")?;
            args.finish()?;
            carbon::diff_for_humans_in(locale, parse(value, tz)?, Relative::To(&parse(&other, tz)?)).map_err(core_error)
        }
    });
    add_filter(env, limits, "interval_for_humans", |value, args| {
        let options = DiffForHumans::for_interval();
        let short = args.optional("short")?.unwrap_or(false);
        let parts = args.optional("parts")?.unwrap_or(-1);
        let join = args.optional("join")?.unwrap_or(false);
        let locale = carbon_locale(args)?;
        let cascade = args.optional("cascade")?.unwrap_or(false);
        args.finish()?;
        let mut options = options.parts(parts).locale(locale);
        if short {
            options = options.short();
        }
        if join {
            options = options.join();
        }
        let interval = if value.kind() == ValueKind::Number {
            let PhpNumber::Int(count) = read_number(value)? else {
                return Err(invalid("expected whole seconds"));
            };
            carbon::Interval::seconds(count)
        } else {
            carbon::Interval::from_spec(text(value)?).map_err(core_error)?
        };
        let interval = if cascade {
            interval.cascade().map_err(core_error)?
        } else {
            interval
        };
        interval.for_humans(&options).map_err(core_error)
    });
    add_filter(env, limits, "diff_for_humans", move |value, args| {
        let other = args.next("other")?;
        diff_for_humans(args, |diff, tz| {
            let value = parse(value, tz)?;
            let relative = if !absent(&other) {
                let other = parse(&other, tz)?;
                return diff.apply(&value, Relative::To(&other)).map_err(core_error);
            } else if Context::current().is_some() {
                let now = laravel::now();
                Relative::Now(if tz.is_some() {
                    now.with_time_zone(value.time_zone().clone())
                } else {
                    now
                })
            } else {
                return Err(invalid(
                    "give diff_for_humans an explicit other date outside a Laravel application",
                ));
            };
            diff.apply(&value, relative).map_err(core_error)
        })
    });
}

fn register_clock(env: &mut Environment<'static>, limits: Limits, timezone: Result<TimeZone, jiff::Error>) {
    env.add_function("now", move |positional: Rest<Value>, keywords: Kwargs| {
        Arguments::new(&positional, &keywords)
            .finish()
            .and_then(|()| check_output(Value::from_serialize(clock()?.timestamp()), limits))
            .map_err(|error| named_error("now", error))
    });
    env.add_function("time", |positional: Rest<Value>, keywords: Kwargs| {
        Arguments::new(&positional, &keywords)
            .finish()
            .and_then(|()| clock_seconds())
            .map_err(|error| named_error("time", error))
    });
    let date = move |format: &str, args: &mut Arguments<'_>| {
        let tz = args.optional("tz")?;
        args.finish()?;
        let zone = display_zone(&timezone, tz)?;
        let timestamp = Timestamp::from_second(clock_seconds()?)
            .map_err(|_| invalid("application clock is outside the supported date range"))?;
        carbon::format(timestamp.to_zoned_datetime(zone), format).map_err(core_error)
    };
    add_text_filter(env, limits, "php_date", date.clone());
    env.add_function("php_date", move |positional: Rest<Value>, keywords: Kwargs| {
        let apply = || {
            let mut args = Arguments::new(&positional, &keywords);
            let format = args.required("format")?;
            check_output(Value::from(date(format, &mut args)?), limits)
        };
        apply().map_err(|error| named_error("php_date", error))
    });
}

fn clock() -> Result<ZonedDateTime, Error> {
    if Context::current().is_some() {
        Ok(laravel::now())
    } else {
        Err(invalid("requires a Laravel application context"))
    }
}

struct ParseClock;

impl carbon::CarbonInput for ParseClock {
    fn to_zoned_datetime(&self) -> crate::Result<ZonedDateTime> {
        if Context::current().is_none() {
            return Err(crate::Error::invalid_argument("requires a Laravel application context"));
        }
        Ok(laravel::now())
    }
}

fn clock_seconds() -> Result<i64, Error> {
    let timestamp = clock()?.timestamp();
    Ok(timestamp.as_second() - i64::from(timestamp.subsec_nanosecond() < 0))
}

fn display_zone(default: &Result<TimeZone, jiff::Error>, tz: Option<&str>) -> Result<TimeZone, Error> {
    match tz {
        Some(tz) => TimeZone::get(tz).map_err(|_| invalid(format!("unknown time zone {:?}", preview(tz)))),
        None => default.clone().map_err(|_| invalid("invalid FORMATTING_TIMEZONE")),
    }
}

fn diff_for_humans(
    args: &mut Arguments<'_>,
    apply: impl FnOnce(DiffForHumans<'_>, Option<&str>) -> Result<String, Error>,
) -> Result<String, Error> {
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
        ValueKind::Bool => diff.join_with(" "),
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
        syntax => return Err(invalid(format!("unknown diff_for_humans syntax {:?}", preview(syntax)))),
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
    let tz = args.optional("tz")?;
    diff = diff.locale(carbon_locale(args)?);
    args.finish()?;
    apply(diff, tz)
}

fn parse_date(value: &Value, timezone: &TimeZone, override_zone: bool) -> Result<ZonedDateTime, Error> {
    static PARSER: DateTimeParser = DateTimeParser::new();
    if value.kind() == ValueKind::Number {
        return carbon::create_from_timestamp(read_number(value)?, timezone).map_err(core_error);
    }
    let input = text(value)?;
    let bad_date = || invalid(format!("can't read as a date (use ISO 8601): {:?}", preview(input)));
    let pieces = PARSER.parse_pieces(input).map_err(|_| bad_date())?;
    let date = if pieces.time_zone_annotation().is_some() {
        PARSER.parse_zoned_datetime(input)
    } else if matches!(pieces.offset(), Some(PiecesOffset::Zulu)) {
        PARSER
            .parse_timestamp(input)
            .map(|timestamp| timestamp.to_zoned_datetime(timezone.clone()))
    } else {
        let zone = match pieces.to_numeric_offset() {
            Some(offset) => TimeZone::fixed(offset),
            None if override_zone => timezone.clone(),
            None => TimeZone::UTC,
        };
        let time = pieces.time().unwrap_or_else(Time::midnight);
        pieces.date().to_datetime(time).to_zoned_datetime(zone)
    };
    let date = date.map_err(|_| bad_date())?;
    Ok(if override_zone {
        date.with_time_zone(timezone.clone())
    } else {
        date
    })
}

fn precision(args: &mut Arguments<'_>, default: Option<i64>) -> Result<Option<Precision>, Error> {
    let exact = args.optional("precision")?;
    let max = args.optional("max_precision")?;
    Ok(max
        .map(Precision::Max)
        .or_else(|| exact.or(default).map(Precision::Exact)))
}

pub(super) fn add_text_filter<T: Into<Value>>(
    env: &mut Environment<'static>,
    limits: Limits,
    name: &'static str,
    filter: impl Fn(&str, &mut Arguments<'_>) -> Result<T, Error> + Send + Sync + 'static,
) {
    add_filter(env, limits, name, move |value, args| filter(text(value)?, args));
}

fn add_number_filter<T: Into<Value>>(
    env: &mut Environment<'static>,
    limits: Limits,
    name: &'static str,
    filter: impl Fn(PhpNumber, &mut Arguments<'_>) -> Result<T, Error> + Send + Sync + 'static,
) {
    add_filter(env, limits, name, move |value, args| filter(read_number(value)?, args));
}

pub(super) fn add_filter<T: Into<Value>>(
    env: &mut Environment<'static>,
    limits: Limits,
    name: &'static str,
    filter: impl Fn(&Value, &mut Arguments<'_>) -> Result<T, Error> + Send + Sync + 'static,
) {
    env.add_filter(name, move |value: &Value, positional: Rest<Value>, keywords: Kwargs| {
        if absent(value) {
            return Ok(Value::from(""));
        }
        let mut args = Arguments::new(&positional, &keywords);
        filter(value, &mut args)
            .and_then(|output| check_output(output.into(), limits))
            .map_err(|error| named_error(name, error))
    });
}

pub(super) fn check_output(value: Value, mut limits: Limits) -> Result<Value, Error> {
    fn count(value: &Value, limits: &mut Limits) -> Result<(), Error> {
        if let Some(text) = value.as_str() {
            limits.max_output_bytes = limits
                .max_output_bytes
                .checked_sub(text.len())
                .ok_or_else(|| invalid("formatting output too large (byte limit exceeded)"))?;
        } else if matches!(value.kind(), ValueKind::Seq | ValueKind::Map) {
            for item in value.try_iter()? {
                limits.max_collection_items = limits
                    .max_collection_items
                    .checked_sub(1)
                    .ok_or_else(|| invalid("formatting output has too many collection items"))?;
                if value.kind() == ValueKind::Map {
                    count(&value.get_item(&item)?, limits)?;
                }
                count(&item, limits)?;
            }
        }
        Ok(())
    }
    count(&value, &mut limits)?;
    Ok(value)
}

pub(super) fn named_error(name: &str, error: Error) -> Error {
    let kind = error.kind();
    let message = match error.detail() {
        Some(detail) => format!("{name}: {}", preview(detail)),
        None => format!("{name}: {kind}"),
    };
    Error::new(kind, message)
}

pub(super) fn absent(value: &Value) -> bool {
    value.is_none() || value.is_undefined()
}

pub(super) fn text(value: &Value) -> Result<&str, Error> {
    value
        .as_str()
        .ok_or_else(|| invalid(format!("expected a string, got {}", value.kind())))
}

fn preview(input: &str) -> &str {
    &input[..input.floor_char_boundary(64)]
}

fn missing(name: &str) -> Error {
    Error::new(ErrorKind::MissingArgument, format!("missing argument {name:?}"))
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
        .ok_or_else(|| invalid(format!("expected a number or numeric string, got {}", value.kind())))
}

pub(super) fn invalid(message: impl Into<String>) -> Error {
    Error::new(ErrorKind::InvalidOperation, message.into())
}

pub(super) struct Arguments<'a> {
    positional: std::slice::Iter<'a, Value>,
    keywords: &'a Kwargs,
}

impl<'a> Arguments<'a> {
    pub(super) fn new(positional: &'a [Value], keywords: &'a Kwargs) -> Self {
        Self {
            positional: positional.iter(),
            keywords,
        }
    }

    pub(super) fn optional<T: ArgType<'a, Output = T>>(&mut self, name: &'a str) -> Result<Option<T>, Error> {
        if let Some(value) = self.positional.next() {
            if self.keywords.has(name) {
                return Err(invalid(format!("argument {name:?} was given twice")));
            }
            Option::<T>::from_value(Some(value))
        } else {
            self.keywords.get(name)
        }
    }

    pub(super) fn required<T: ArgType<'a, Output = T>>(&mut self, name: &'a str) -> Result<T, Error> {
        self.optional(name)?.ok_or_else(|| missing(name))
    }

    pub(super) fn keyword<T: ArgType<'a, Output = T>>(&self, name: &'a str) -> Result<Option<T>, Error> {
        self.keywords.get(name)
    }

    pub(super) fn next(&mut self, name: &'a str) -> Result<Value, Error> {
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

    pub(super) fn finish(&self) -> Result<(), Error> {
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

fn rounding_mode(value: Value) -> Result<php::RoundingMode, Error> {
    use php::RoundingMode::*;

    if value.is_integer()
        && let Some(number) = value.as_i64()
    {
        return php::RoundingMode::try_from(number).map_err(core_error);
    }
    match value.as_str() {
        Some("HalfAwayFromZero") => Ok(HalfAwayFromZero),
        Some("HalfTowardsZero") => Ok(HalfTowardsZero),
        Some("HalfEven") => Ok(HalfEven),
        Some("HalfOdd") => Ok(HalfOdd),
        Some("TowardsZero") => Ok(TowardsZero),
        Some("AwayFromZero") => Ok(AwayFromZero),
        Some("NegativeInfinity") => Ok(NegativeInfinity),
        Some("PositiveInfinity") => Ok(PositiveInfinity),
        _ => Err(invalid("expected a PHP RoundingMode case name or integer mode")),
    }
}

struct NumericArgument(PhpNumber);
