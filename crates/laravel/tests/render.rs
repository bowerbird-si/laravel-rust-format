#![cfg(feature = "minijinja")]

use jiff::{Timestamp, ZonedDateTime, civil};
use laravel::view::minijinja::{Environment, ErrorKind, Value, context};
use laravel_rust_format::{FormattingConfig, PhpNumber, carbon, number, php, register_filters, str};

const TEMPLATE: &str = include_str!("../../../conformance/render/formatting.html");
const EXPECTED: &str = include_str!("../../../conformance/render/formatting.expected.html");

fn environment(config: &FormattingConfig) -> Environment<'static> {
    let mut env = Environment::new();
    register_filters(&mut env, config);
    env
}

#[test]
fn renders_every_filter_and_function_to_the_core_fixture_bytes() {
    let mut env = environment(&FormattingConfig::default());
    env.set_keep_trailing_newline(true);
    env.add_template("formatting.html", TEMPLATE).unwrap();

    let zoned: ZonedDateTime = "2026-07-14T09:00:00+02:00[Europe/Brussels]".parse().unwrap();
    let other: ZonedDateTime = "2026-07-14T11:30:00+02:00[Europe/Brussels]".parse().unwrap();
    let offset: ZonedDateTime = "2026-07-14T09:00:00+05:30[+05:30]".parse().unwrap();
    let timestamp = zoned.timestamp();
    let civil_date = civil::date(2026, 12, 3);
    let narrow_space = "\u{202f}";
    let markup = "<b>&</b>";

    let french_date = carbon::Locale::new("fr");
    let french_number = number::Locale::new("fr", number::IcuData::default()).unwrap();
    let core_output = [
        php::number_format_with(1234.5, 2, ",", narrow_space).unwrap(),
        "4.0".to_owned(),
        "-0".to_owned(),
        "1.0E+15".to_owned(),
        php::echo(PhpNumber::from_numeric_str(" 1e20 ").unwrap()),
        php::ucfirst("apple"),
        php::lcfirst("Apple"),
        php::ucwords_with("red-apple", "-"),
        php::strtolower("ÉTÉ"),
        php::strtoupper("été"),
        str::Limit::new(7).end(" <…>").preserve_words().apply("hello world"),
        str::words_with("one two three", 2, "!"),
        str::Slug::new()
            .separator("_")
            .language(Some("de"))
            .apply("Für Café @ Home"),
        str::ascii_with("Für Café", "de"),
        str::title("éTé à PARIS"),
        str::headline("first_name"),
        str::ucfirst("été"),
        str::lcfirst("Été"),
        str::upper("été"),
        str::lower("ÉTÉ"),
        str::plural_with_count("city", 1234),
        str::singular("children"),
        str::plural("octopus", 2),
        number::format_with(1200.5, number::Precision::Max(2)),
        number::file_size_with(1536, number::Precision::Exact(1)),
        number::percentage(2.5, 1),
        number::currency_with(-1234.5, "CHF", number::IcuData::default(), Some(1)).unwrap(),
        number::abbreviate(999.5, 0),
        number::for_humans(1500, 1),
        number::ordinal(21),
        carbon::format(&zoned, "Y-m-d H:i T e").unwrap(),
        carbon::to_iso8601_string(&offset).unwrap(),
        carbon::to_iso_string(timestamp).unwrap().unwrap(),
        carbon::to_date_string(civil_date).unwrap(),
        carbon::DiffForHumans::new()
            .parts(2)
            .join()
            .apply(&zoned, carbon::Relative::To(&other))
            .unwrap(),
        str::upper(markup),
        String::new(),
        String::new(),
        str::after("id:42", ":").into(),
        str::after_last("a:b:c", ":").into(),
        str::before("id:42", ":").into(),
        str::before_last("a:b:c", ":").into(),
        str::between("[a][b]", "[", "]").into(),
        str::between_first("[a][b]", "[", "]").into(),
        str::camel("user name"),
        str::snake_with("UserName", "."),
        str::studly("user name"),
        str::kebab("UserName"),
        str::mask_with("abcdef", "*", 1, Some(3)).unwrap(),
        str::pad_left_with("猫", 3, "-").unwrap(),
        str::pad_right_with("猫", 3, "-").unwrap(),
        str::pad_both_with("猫", 4, "-").unwrap(),
        str::replace_with("é", "x", "Été", false),
        str::squish(" one\t  two "),
        str::word_wrap_with("one two", 4, " / ", false).unwrap(),
        str::apa("notes from the road"),
        str::initials_with("ada lovelace", true),
        str::match_first("/ID-([0-9]+)/", "ID-42").unwrap().into(),
        Value::from(str::is_match("/^ID-/", "ID-42").unwrap()).to_string(),
        str::replace_matches_with_limit("/blue/", "red", "blue blue", 1).unwrap(),
        str::markdown("**hello**"),
        str::inline_markdown_with(
            "**hello**<br>",
            &str::MarkdownOptions {
                html_input: str::HtmlInput::Strip,
                ..Default::default()
            },
        ),
        number::Locale::new("en_IN", number::IcuData::default())
            .unwrap()
            .spell(100000, None, None)
            .unwrap(),
        number::spell_ordinal(123),
        french_number.format(1234.5, None),
        french_number.percentage(12.5, number::Precision::Exact(1)),
        french_number.currency(1234.5, Some("EUR"), None).unwrap(),
        number::Locale::new("en_GB", number::IcuData::default())
            .unwrap()
            .ordinal(21)
            .unwrap(),
        carbon::iso_format_in(french_date, &zoned, "LLLL").unwrap(),
        carbon::translated_format_in(french_date, &zoned, "l j F").unwrap(),
        carbon::calendar_in(french_date, &zoned, &other).unwrap(),
        carbon::diff_for_humans_in(french_date, &zoned, carbon::Relative::To(&other)).unwrap(),
        php::nl2br_with("<b>line</b>\nnext", false),
        String::from_utf8(php::str_pad_with("x", 4, "-", php::Pad::Both).unwrap()).unwrap(),
        String::from_utf8(php::wordwrap_with("one two", 4, " / ", false).unwrap()).unwrap(),
        php::strip_tags("<b>bold</b><i>italic</i>", "<b>"),
        String::new(),
        String::new(),
    ];

    let mut generated = String::from("<ul>\n");
    for line in core_output {
        // Escape the characters exercised by this fixture using MiniJinja's documented HTML entities.
        let escaped = line
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('/', "&#x2f;");
        generated.push_str(&format!("  <li>{escaped}</li>\n"));
    }
    generated.push_str("</ul>\n");

    if std::env::var_os("UPDATE_RENDER_FIXTURES").is_some() {
        std::fs::write(
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../conformance/render/formatting.expected.html"
            ),
            &generated,
        )
        .unwrap();
        return;
    }
    assert_eq!(generated, EXPECTED, "regenerate with UPDATE_RENDER_FIXTURES=1");
    assert!(EXPECTED.contains('\u{a0}'));
    assert!(EXPECTED.contains('\u{202f}'));

    let rendered = env
        .get_template("formatting.html")
        .unwrap()
        .render(context! {
            narrow_space,
            markup,
            zoned,
            offset => "2026-07-14T09:00:00+05:30",
            timestamp,
            civil_date,
            other
        })
        .unwrap();
    assert_eq!(rendered, EXPECTED);
}

#[test]
fn keeps_integer_and_float_inputs_distinct_and_coerces_php_numeric_strings() {
    let env = environment(&FormattingConfig::default());
    for (input, expected) in [
        (Value::from(i64::MAX), PhpNumber::from(i64::MAX)),
        (Value::from(u64::MAX), PhpNumber::from(u64::MAX)),
        (Value::from(i128::MIN), PhpNumber::from(i128::MIN)),
        (Value::from(u128::MAX), PhpNumber::from(u128::MAX)),
        (Value::from(-0.0), PhpNumber::Float(-0.0)),
        (Value::from(f64::INFINITY), PhpNumber::Float(f64::INFINITY)),
        (Value::from("  +9007199254740993\t"), PhpNumber::Int(9007199254740993)),
        (Value::from("1.2345e4"), PhpNumber::Float(12345.0)),
        (Value::from(true), PhpNumber::Int(1)),
        (Value::from(false), PhpNumber::Int(0)),
    ] {
        assert_eq!(
            env.render_str("{{ input|php_echo }}", context! { input => input.clone() })
                .unwrap(),
            php::echo(expected),
            "{input:?}"
        );
        assert_eq!(
            env.render_str("{{ input|number_format(2) }}", context! { input })
                .unwrap(),
            php::number_format(expected, 2).unwrap()
        );
    }

    assert_eq!(
        env.render_str(
            "{{ (min|php_round) is integer }}|{{ (upper|php_round) is integer }}|{{ 1.25|php_round(1) }}",
            context! { min => i64::MIN, upper => -(i64::MIN as f64) }
        )
        .unwrap(),
        "False|False|1.3"
    );
}

#[test]
fn preserves_the_zones_and_matches_timestamp_serialization() {
    let env = environment(&FormattingConfig {
        timezone: "America/Los_Angeles".into(),
        ..FormattingConfig::default()
    });
    let template = "{{ input|carbon_format('Y-m-d H:i P e') }}";
    let timestamp: Timestamp = "2026-07-14T01:00:00Z".parse().unwrap();
    let display = timestamp.in_tz("America/Los_Angeles").unwrap();
    assert_eq!(
        env.render_str(template, context! { input => timestamp }).unwrap(),
        carbon::format(display, "Y-m-d H:i P e").unwrap()
    );
    for (input, zoned) in [
        (
            "2026-07-14T01:00:00Z[Europe/Brussels]",
            "2026-07-14T03:00:00+02:00[Europe/Brussels]",
        ),
        ("2026-07-14T01:00:00+00:00", "2026-07-14T01:00:00+00:00[+00:00]"),
        ("2026-07-14T01:00:00-03:30", "2026-07-14T01:00:00-03:30[-03:30]"),
        ("2026-07-14", "2026-07-14T00:00:00+00:00[UTC]"),
        ("2026-07-14T01:00:00", "2026-07-14T01:00:00+00:00[UTC]"),
    ] {
        let zoned: ZonedDateTime = zoned.parse().unwrap();
        assert_eq!(
            env.render_str(template, context! { input }).unwrap(),
            carbon::format(zoned, "Y-m-d H:i P e").unwrap(),
            "{input}"
        );
    }
    assert_eq!(env.render_str("{{ '0000-01-01'|carbon_iso_string }}", ()).unwrap(), "");
}

#[test]
fn accepts_carbon_keyword_options() {
    let env = environment(&FormattingConfig::default());
    let then: ZonedDateTime = "2026-12-01T10:00:00Z[UTC]".parse().unwrap();
    let now: ZonedDateTime = "2026-12-02T12:15:00Z[UTC]".parse().unwrap();
    let relative = || carbon::Relative::To(&now);
    let cases = [
        (
            "{{ then|diff_for_humans(now, short=true, parts=3, join=' / ', last_glue=' & ', syntax='absolute') }}",
            carbon::DiffForHumans::new()
                .short()
                .parts(3)
                .join_with_last(" / ", " & ")
                .absolute()
                .apply(&then, relative())
                .unwrap(),
        ),
        (
            "{{ then|diff_for_humans(now, parts=2, skip=['hour'], minimum_unit='minute', a_unit=true, round=true) }}",
            carbon::DiffForHumans::new()
                .parts(2)
                .skip(&["hour"])
                .minimum_unit("minute")
                .a_unit()
                .round()
                .apply(&then, relative())
                .unwrap(),
        ),
        (
            "{{ then|diff_for_humans(now, options=16, ceil=true, floor=true, syntax='relative_to_now') }}",
            carbon::DiffForHumans::new()
                .options(16)
                .ceil()
                .floor()
                .syntax(carbon::DiffSyntax::RelativeToNow)
                .apply(&then, relative())
                .unwrap(),
        ),
    ];
    for (template, expected) in cases {
        assert_eq!(
            env.render_str(template, context! { then => then.clone(), now => now.clone() })
                .unwrap(),
            expected
        );
    }
}

#[test]
fn handles_absent_values_and_reports_invalid_operations() {
    let env = environment(&FormattingConfig::default());
    assert_eq!(
        env.render_str(
            "A{{ missing|str_limit }}{{ none|php_round }}{{ plural(none, 2) }}{{ none|diff_for_humans }}B",
            ()
        )
        .unwrap(),
        "AB"
    );
    for (template, detail) in [
        ("{{ '123oops'|number_format }}", "expected a number"),
        ("{{ []|str_title }}", "expected a string"),
        ("{{ '2026-02-31'|carbon_iso8601 }}", "as a date"),
        (
            "{{ '2026-01-01T12:00:00+01:00[No/Such_Zone]'|carbon_iso8601 }}",
            "as a date",
        ),
        ("{{ '2026-01-01'|diff_for_humans(other='nonsense') }}", "as a date"),
        ("{{ '2026-01-01'|diff_for_humans }}", "explicit other date"),
        ("{{ 1|number_currency('€') }}", "currency code"),
        ("{{ 1|number_format(1, decimals=2) }}", "given twice"),
        ("{{ 'x'|php_str_pad(2, 'é') }}", "valid UTF-8"),
        ("{{ 'text'|str_match('/[/') }}", "str_match"),
        ("{{ '**x**'|str_markdown(html_input='invalid') }}", "html_input"),
        ("{{ 42|number_spell(locale='fr') }}", "unsupported"),
        ("{{ '2026-01-01'|carbon_calendar('nonsense') }}", "as a date"),
        ("{{ 'text'|php_strip_tags([42]) }}", "expected a string"),
    ] {
        let error = env.render_str(template, ()).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidOperation);
        assert!(error.to_string().contains(detail), "{error}");
    }
    let unknown = env.render_str("{{ 1|number_format(unknown=3) }}", ()).unwrap_err();
    assert_eq!(unknown.kind(), ErrorKind::TooManyArguments);
}

#[test]
fn rejects_extreme_template_padding_without_panicking() {
    let env = environment(&FormattingConfig::default());
    for name in ["str_pad_left", "str_pad_right", "str_pad_both", "php_str_pad"] {
        let template = format!("{{{{ '猫'|{name}(length) }}}}");
        let error = env.render_str(&template, context! { length => i64::MAX }).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidOperation);
        assert!(error.to_string().contains("output too large"), "{error}");
    }
}
