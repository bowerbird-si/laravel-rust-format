//! Adapter filters and functions rendered through MiniJinja.

#![allow(clippy::expect_used, clippy::unwrap_used)]
#![cfg(feature = "minijinja")]

#[cfg(feature = "markdown")]
use jiff::civil;
use jiff::{Timestamp, ZonedDateTime};
use laravel::view::minijinja::{Environment, ErrorKind, Value, context};
use laravel_rust_format::{FormattingConfig, PhpNumber, carbon, php, register_filters};

#[cfg(feature = "markdown")]
const TEMPLATE: &str = include_str!("../../../conformance/render/formatting.html");
#[cfg(feature = "markdown")]
const EXPECTED: &str = include_str!("../../../conformance/render/formatting.expected.html");

fn environment(config: &FormattingConfig) -> Environment<'static> {
    let mut env = Environment::new();
    register_filters(&mut env, config);
    env
}

#[cfg(feature = "markdown")]
#[test]
fn renders_every_filter_and_function_to_the_core_fixture_bytes() {
    use laravel_rust_format::{number, str};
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
    let script_payload = r#"</script><div data-a='"&">"#;
    let mut php_values = php::PhpArray::default();
    for value in [
        php::PhpValue::String("0".into()),
        php::PhpValue::String("00".into()),
        php::PhpValue::Bool(false),
        php::PhpValue::Int(4),
    ] {
        php_values.append(value).unwrap();
    }
    let mut implode_parts = php::PhpArray::default();
    for value in [
        php::PhpValue::Int(12),
        php::PhpValue::Bool(false),
        php::PhpValue::String("café".into()),
    ] {
        implode_parts.append(value).unwrap();
    }
    let mut php_map = php::PhpArray::default();
    for (key, value) in [
        ("z", php::PhpValue::String("0".into())),
        ("b", php::PhpValue::String("é".into())),
        ("a", php::PhpValue::Int(4)),
    ] {
        php_map.insert(php::PhpKey::String(key.into()), value);
    }

    let mut script_list = php::PhpArray::default();
    script_list
        .append(php::PhpValue::String(script_payload.into()))
        .unwrap();
    let mut nested = php::PhpArray::default();
    for number in [1, 2] {
        let mut inner = php::PhpArray::default();
        inner.append(php::PhpValue::Int(number)).unwrap();
        nested.append(php::PhpValue::Array(inner)).unwrap();
    }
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
            &str::MarkdownOptions::default().html_input(str::HtmlInput::Strip),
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
        String::from_utf8(php::trim_with("abc-chat-cab", "a..c").to_vec()).unwrap(),
        String::from_utf8(php::ltrim_with("___hello___", "_").to_vec()).unwrap(),
        String::from_utf8(php::rtrim_with("___hello___", "_").to_vec()).unwrap(),
        php::implode("/", &implode_parts).unwrap(),
        php::explode(",", "a,b,c", 2).unwrap().join("+"),
        php::json_encode(&php::array_filter(&php_values).unwrap(), php::JsonFlags::NONE).unwrap(),
        php::implode(":", &php::array_values(&php::array_filter(&php_map).unwrap()).unwrap()).unwrap(),
        php::json_encode(
            "👋/",
            php::JsonFlags::UNESCAPED_SLASHES | php::JsonFlags::UNESCAPED_UNICODE,
        )
        .unwrap(),
        php::sprintf(
            "%2$s %1$04d",
            &[php::PhpValue::Int(7), php::PhpValue::String("café".into())],
        )
        .unwrap(),
        php::sprintf("%s=%d", &[php::PhpValue::String("id".into()), php::PhpValue::Int(42)]).unwrap(),
        Value::from(str::contains_any_with("CAFÉ", &["", "Fé"], true)).to_string(),
        Value::from(str::starts_with_any("été", &["", "é"])).to_string(),
        Value::from(str::ends_with("été", "")).to_string(),
        Value::from("hello".starts_with("")).to_string(),
        str::substr_with("a猫b", -2, Some(-1)).into(),
        str::length("a猫b").to_string(),
        str::match_all("/([0-9]+)|x/", "3 x 12").unwrap().join(":"),
        str::replace_many(&["a", "b"], str::Replacements::Each(&["b", "c"]), "aba", true),
        str::replace_matches_many(&["/x/", "/y/"], &["z"], "x-y", -1).unwrap(),
        carbon::format(Timestamp::UNIX_EPOCH.in_tz("Europe/Brussels").unwrap(), "Y-m-d H:i e").unwrap(),
        str::append(
            "item ",
            &[php::PhpValue::Int(7), php::PhpValue::Bool(true), php::PhpValue::Null],
        ),
        str::prepend("end", &["first ", "second "]),
        french_number.file_size(2560, number::Precision::Exact(1)),
        french_number.abbreviate(1250, 0, Some(2)),
        french_number.for_humans(1250, 2, None),
        number::currency(1234.5, "USD").unwrap(),
        carbon::format(
            carbon::parse(
                "2024-02-29 12:45:07",
                &jiff::tz::TimeZone::get("Europe/Paris").unwrap(),
                Timestamp::UNIX_EPOCH,
            )
            .unwrap(),
            "Y-m-d H:i T",
        )
        .unwrap(),
        carbon::to_date_string(carbon::create_from_format("!Y-m", "2024-02", &jiff::tz::TimeZone::UTC).unwrap())
            .unwrap(),
        carbon::to_date_time_string_with(&zoned, carbon::DateTimePrecision::Minute).unwrap(),
        carbon::to_iso_string_keep_offset(&zoned).unwrap().unwrap(),
        carbon::DiffForHumans::new()
            .locale(french_date)
            .parts(2)
            .join()
            .apply(&zoned, carbon::Relative::To(&other))
            .unwrap(),
    ];

    let mut generated = String::from("<ul>\n");
    for line in core_output {
        // Escape the characters exercised by this fixture using MiniJinja's documented HTML entities.
        let escaped = line
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
            .replace('\'', "&#x27;")
            .replace('/', "&#x2f;");
        generated.push_str(&format!("  <li>{escaped}</li>\n"));
    }
    for raw in [
        laravel_rust_format::js::from(&script_list, php::JsonFlags::NONE, 512).unwrap(),
        "{}".into(),
        php::json_encode_with(&nested, php::JsonFlags::PRETTY_PRINT, 4).unwrap(),
        php::json_encode(script_payload, php::JsonFlags::BLADE).unwrap(),
        php::e(markup).unwrap(),
    ] {
        generated.push_str(&format!("  <li>{raw}</li>\n"));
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
            script_payload,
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
    let env = environment(&FormattingConfig::new("USD", "America/Los_Angeles"));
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
fn renders_localized_number_spellout_and_ordinals() {
    let env = environment(&FormattingConfig::default());
    let rendered = env
        .render_str(
            "{{ 42|number_spell(locale='fr') }}|{{ 22|number_ordinal(locale='es') }}|{{ 12|number_spell_ordinal(locale='de') }}",
            (),
        )
        .unwrap();
    assert_eq!(rendered, "quarante-deux|22.º|zwölfte");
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
        #[cfg(feature = "markdown")]
        ("{{ '**x**'|str_markdown(html_input='invalid') }}", "html_input"),
        ("{{ 42|number_spell(locale='unknown') }}", "unsupported"),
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
        assert!(
            error.to_string().contains("output byte limit") || error.to_string().contains("output too large"),
            "{error}"
        );
    }
}

#[test]
fn reports_argument_errors_before_running_expensive_formatters() {
    let env = environment(&FormattingConfig::default());
    for (name, template) in [
        (
            "str_replace_matches",
            "{{ 'text'|str_replace_matches('/[/', 'aa', -1, 0) }}",
        ),
        (
            "php_str_pad",
            "{{ 'text'|php_str_pad(9223372036854775807, 'a', 1, 0) }}",
        ),
        ("php_sprintf", "{{ '%!'|php_sprintf(unexpected=1) }}"),
        ("php_date", "{{ php_date('Y', unexpected=1) }}"),
        ("blade_json", "{{ none|blade_json(0, 512, 0) }}"),
        #[cfg(feature = "markdown")]
        ("str_markdown", "{{ '**text**'|str_markdown('allow', true, ' ', 0) }}"),
    ] {
        let error = env.render_str(template, ()).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::TooManyArguments, "{error}");
        assert!(error.detail().unwrap().starts_with(name), "{error}");
    }
    for (name, template) in [
        ("carbon_format", "{{ '2025-01-01'|carbon_format }}"),
        ("str_replace", "{{ 'a'|str_replace(['a', 2], 'b') }}"),
        ("php_json_encode", "{{ [1]|php_json_encode(depth=0) }}"),
        ("js_from", "{{ [1]|js_from(depth=0) }}"),
        ("now", "{{ now() }}"),
        ("time", "{{ time() }}"),
    ] {
        let error = env.render_str(template, ()).unwrap_err();
        assert!(error.detail().unwrap().starts_with(name), "{error}");
    }
    let input = "猫".repeat(60);
    let error = env
        .render_str("{{ input|carbon_iso8601 }}", context! { input })
        .unwrap_err();
    let detail = error.detail().unwrap().strip_prefix("carbon_iso8601: ").unwrap();
    assert!(detail.len() <= 64 && detail.contains('猫'), "{detail}");
}

#[test]
fn respects_template_output_limits() {
    let mut config = FormattingConfig::default();
    config.limits = php::Limits::new(8, 2);
    let env = environment(&config);
    for (template, expected) in [
        ("{{ '猫'|str_pad_right(3, '猫') }}", "byte limit"),
        ("{{ 1.0|number_format(1000000000) }}", "byte limit"),
        ("{{ '%1000000000s'|php_sprintf('x') }}", "byte limit"),
        ("{{ ['a', 'b', 'c']|php_array_values }}", "collection items"),
        ("{{ ['abcdefg']|blade_json }}", "byte limit"),
        ("{{ 'x'|str_replace('x', '123456789') }}", "byte limit"),
    ] {
        let error = env.render_str(template, ()).unwrap_err();
        assert!(error.detail().unwrap().contains(expected), "{error}");
    }
    assert_eq!(env.render_str("{{ '猫'|str_pad_right(3, '_') }}", ()).unwrap(), "猫__");
}

#[test]
fn uses_tz_on_every_carbon_filter() {
    let env = environment(&FormattingConfig::default());
    let tokyo: ZonedDateTime = "1970-01-01T09:00:00+09:00[Asia/Tokyo]".parse().unwrap();
    let other: ZonedDateTime = "1970-01-02T09:00:00+09:00[Asia/Tokyo]".parse().unwrap();
    let locale = carbon::Locale::default();
    for (template, expected) in [
        (
            "0|carbon_format('H:i e', tz=tz)",
            carbon::format(&tokyo, "H:i e").unwrap(),
        ),
        ("0|carbon_iso8601(tz=tz)", carbon::to_iso8601_string(&tokyo).unwrap()),
        (
            "0|carbon_iso_string(tz=tz)",
            carbon::to_iso_string(&tokyo).unwrap().unwrap(),
        ),
        ("0|carbon_date_string(tz=tz)", carbon::to_date_string(&tokyo).unwrap()),
        (
            "0|carbon_iso_format('H:mm', tz=tz)",
            carbon::iso_format_in(locale, &tokyo, "H:mm").unwrap(),
        ),
        (
            "0|carbon_translated_format('H:i', tz=tz)",
            carbon::translated_format_in(locale, &tokyo, "H:i").unwrap(),
        ),
        (
            "0|carbon_calendar(other, tz=tz)",
            carbon::calendar_in(locale, &tokyo, &other).unwrap(),
        ),
        (
            "0|carbon_diff_for_humans_in(other, tz=tz)",
            carbon::diff_for_humans_in(locale, &tokyo, carbon::Relative::To(&other)).unwrap(),
        ),
        (
            "0|diff_for_humans(other, tz=tz)",
            carbon::diff_for_humans(&tokyo, carbon::Relative::To(&other)).unwrap(),
        ),
        (
            "'1970-01-01T09:00:00'|carbon_format('U e', tz=tz)",
            carbon::format(&tokyo, "U e").unwrap(),
        ),
        (
            "'1970-01-01T00:00:00+00:00[UTC]'|carbon_format('H:i e', tz=tz)",
            carbon::format(&tokyo, "H:i e").unwrap(),
        ),
    ] {
        let actual = env
            .render_str(
                &format!("{{{{ {template} }}}}"),
                context! { tz => "Asia/Tokyo", other => 86400 },
            )
            .unwrap();
        assert_eq!(actual, expected, "{template}");
    }
}

#[test]
fn emits_raw_blade_json_javascript_and_php_html_escaping() {
    let mut env = environment(&FormattingConfig::default());
    env.add_template("escape.html", r#"<script>const data = {{ payload|blade_json }}; const js = {{ payload|js_from }};</script><div data-json='{{ payload|blade_json }}' data-standard="{{ payload|php_json_encode }}">{{ html|php_e(double_encode=false) }}</div>"#).unwrap();
    let payload = "</script>\u{2028}'\"&";
    let blade = php::json_encode(payload, php::JsonFlags::BLADE).unwrap();
    let js = laravel_rust_format::js::from(payload, php::JsonFlags::NONE, 512).unwrap();
    let escaped = php::e_with("&amp; < > \" '", false).unwrap();
    let rendered = env
        .get_template("escape.html")
        .unwrap()
        .render(context! { payload, html => "&amp; < > \" '" })
        .unwrap();
    assert!(rendered.starts_with(&format!(
        "<script>const data = {blade}; const js = {js};</script><div data-json='{blade}' "
    )));
    assert!(rendered.contains("data-standard=\"&quot;"), "{rendered}");
    assert!(rendered.ends_with(&format!(">{escaped}</div>")));
    assert_eq!(
        env.render_str(
            "{{ none|php_json_encode }}|{{ none|blade_json }}|{{ none|js_from }}",
            ()
        )
        .unwrap(),
        "null|null|null"
    );
}

#[test]
fn renders_rounding_modes_and_laravel_join() {
    let env = environment(&FormattingConfig::default());
    let template = r#"{{ 2.5|php_round(mode="HalfEven")|php_echo }}|{{ 2.5|php_round(mode=4)|php_echo }}|{{ [12, false, "x"]|arr_join("/", final_glue=" and ") }}|{{ ([12]|arr_join("/", " and ")) is integer }}"#;
    assert_eq!(env.render_str(template, context! {}).unwrap(), "2|3|12/ and x|True",);
    for mode in ["0", "33", "'unknown'", "1.5"] {
        let template = format!("{{{{ 2.5|php_round(mode={mode}) }}}}");
        let error = env.render_str(&template, context! {}).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidOperation);
    }

    let mut config = FormattingConfig::default();
    config.limits = php::Limits::new(4, 8);
    let env = environment(&config);
    let template = r#"{{ ["a", "b"]|arr_join(", ", final_glue=" and ") }}"#;
    assert_eq!(
        env.render_str(template, context! {}).unwrap_err().kind(),
        ErrorKind::InvalidOperation
    );
}

#[test]
fn renders_split_scan_and_boolean_filters() {
    let env = environment(&FormattingConfig::default());
    let template = r#"{% for word, byte in "é, a"|str_split("/, */u", flags=4) %}{{ word }}:{{ byte }} {% endfor %}
{%- set id, label, missing = "42 apples"|str_scan("%d %s %d") -%}
{{ id }} {{ label }} {{ missing is none }} {{ " YES "|str_to_boolean }} {{ "false"|str_to_boolean }}"#;
    assert_eq!(
        env.render_str(template, context! {}).unwrap(),
        "é:0 a:4 42 apples True True False"
    );
    let err = env.render_str(r#"{{ "é"|str_split("//") }}"#, context! {}).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::InvalidOperation);
    assert!(err.to_string().contains("str_split"));
}

#[test]
fn renders_intervals_from_specs_or_seconds() {
    let mut env = Environment::new();
    register_filters(&mut env, &FormattingConfig::default());
    let values = context! { seconds => 5400, duration => "PT1H30M" };
    assert_eq!(
        env.render_str(
            "{{ seconds|interval_for_humans(join=true, cascade=true) }} / {{ duration|interval_for_humans(locale='fr', join=true) }}",
            values.clone(),
        ).unwrap(),
        "1 hour and 30 minutes / 1 heure et 30 minutes"
    );
    for expression in [
        "{{ duration|interval_for_humans(unknown=true) }}",
        "{{ 1.5|interval_for_humans }}",
        "{{ 'invalid'|interval_for_humans }}",
    ] {
        assert!(env.render_str(expression, values.clone()).is_err());
    }
}

#[test]
fn renders_php_strtotime_and_carbon_modify() {
    let env = environment(&FormattingConfig::default());
    for (template, expected) in [
        (
            "{{ '+1 week'|php_strtotime(base_timestamp=0)|carbon_format('Y-m-d') }}",
            "1970-01-08",
        ),
        ("{{ 'invalid!'|php_strtotime(0)|php_json_encode }}", "false"),
        (
            "{{ '2024-01-31'|carbon_modify('+1 month')|carbon_date_string }}",
            "2024-03-02",
        ),
        (
            "{{ '2024-01-31'|carbon_modify('next friday')|carbon_date_string }}",
            "2024-02-02",
        ),
        ("{{ '2024-01-31'|carbon_parse|carbon_date_string }}", "2024-01-31"),
    ] {
        assert_eq!(env.render_str(template, ()).unwrap(), expected);
    }
    assert!(
        env.render_str("{{ 'next Friday'|carbon_parse }}", ())
            .unwrap_err()
            .to_string()
            .contains("application context")
    );
    assert!(
        env.render_str("{{ 'now'|php_strtotime }}", ())
            .unwrap_err()
            .to_string()
            .contains("application context")
    );
}
