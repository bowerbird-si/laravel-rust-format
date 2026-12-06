//! Verified recipes from `docs/cookbook.md`.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use jiff::{ZonedDateTime, tz::TimeZone};
use laravel_rust_format::{
    Error,
    carbon::{self, DiffForHumans, Interval, Period, Relative},
    number::{IcuData, Locale, Precision},
    php::{self, RoundingMode},
    str::{self, Limit, Pattern, RegexLimits, Slug, SplitOptions, SplitPart},
};

type BoxResult = Result<(), Box<dyn std::error::Error>>;

fn format_invoice_total(subtotal: f64, vat_rate: f64) -> Result<(String, String), Error> {
    let gross = php::round_with(subtotal * (1.0 + vat_rate), 2, RoundingMode::HalfAwayFromZero);
    let english = php::number_format(gross, 2)?;
    let belgian = php::number_format_with(gross, 2, ",", ".")?;
    Ok((english, belgian))
}

#[test]
fn recipe_invoice_rounding_and_french_locale() -> Result<(), Error> {
    let (en, be) = format_invoice_total(1.005, 0.0)?;
    assert_eq!(en, "1.01");
    assert_eq!(be, "1,01");

    let fr = Locale::new("fr", IcuData::Icu76)?.with_currency("EUR");
    assert_eq!(
        fr.currency(1234.5, None, None).as_deref(),
        Some("1\u{202f}234,50\u{a0}€")
    );
    assert_eq!(fr.percentage(12.5, Precision::Exact(1)), "12,5\u{a0}%");
    assert_eq!(fr.file_size(2560, Precision::Exact(1)), "2,5 KB");
    assert_eq!(fr.parse_float("1 234,50 kg"), Some(1234.5));
    assert_eq!(fr.spell(30, None, Some(50)).as_deref(), Ok("trente"));
    Ok(())
}

#[test]
fn recipe_fluent_strings_slugs_and_pcre_import() -> Result<(), Error> {
    let headline = str::of("  café_mañana_guide  ").trim().headline().into_string();
    assert_eq!(headline, "Café Mañana Guide");

    let slug = Slug::new().separator("-").apply("Café Mañana & Co.");
    assert_eq!(slug, "cafe-manana-co");

    assert_eq!(Limit::new(2).apply("東京"), "東...");
    assert_eq!(
        Limit::new(10).end("…").preserve_words().apply("Visit Brussels today"),
        "Visit…"
    );

    let limits = RegexLimits::default();
    let pattern = Pattern::with_limits("/\\s*,\\s*/", limits)?;
    let fields = pattern.split_with("sku-10,  25 ,  EUR", SplitOptions::default().no_empty(true))?;
    assert_eq!(
        fields,
        [SplitPart::Text("sku-10"), SplitPart::Text("25"), SplitPart::Text("EUR")]
    );

    let parsed = str::scan("ORDER-4042:EUR", "ORDER-%d:%s")?;
    assert_eq!(parsed.len(), 2);
    Ok(())
}

#[test]
fn recipe_dst_schedule_and_relative_time() -> BoxResult {
    let tz = TimeZone::get("Europe/Brussels")?;
    let anchor: ZonedDateTime = "2026-03-28T09:00:00+01:00[Europe/Brussels]".parse()?;
    let start = carbon::parse("2026-03-28 09:00:00", &tz, &anchor)?;

    let period = Period::new(&start)?.interval(Interval::days(1))?.recurrences(3);

    let dates: Vec<String> = period
        .iter_capped(10)?
        .map(|dt| carbon::format(&dt, "Y-m-d H:i P"))
        .collect::<Result<_, _>>()?;

    assert_eq!(
        dates,
        [
            "2026-03-28 09:00 +01:00",
            "2026-03-29 09:00 +02:00",
            "2026-03-30 09:00 +02:00",
        ]
    );

    let now: ZonedDateTime = "2026-03-30T09:00:00+02:00[Europe/Brussels]".parse()?;
    let label = DiffForHumans::new()
        .locale(carbon::Locale::new("en"))
        .apply(&start, Relative::Now(now))?;
    assert_eq!(label, "2 days ago");
    Ok(())
}

#[cfg(feature = "minijinja")]
#[test]
fn recipe_minijinja_template_migration() {
    use laravel::view::minijinja::{Environment, context};
    use laravel_rust_format::{FormattingConfig, register_filters};

    let config = FormattingConfig::new("EUR", "Europe/Brussels");
    let mut env = Environment::new();
    register_filters(&mut env, &config);

    env.add_template(
        "summary.html",
        concat!(
            "<p>{{ amount|number_format(2) }} ({{ tags|arr_join(', ', ' and ') }})</p>",
            "<p>{{ created|carbon_format('Y-m-d') }} — {{ created|diff_for_humans(other=now_ref) }}</p>",
            "<script>const data = {{ payload|js_from }};</script>",
        ),
    )
    .unwrap();

    let html = env
        .get_template("summary.html")
        .unwrap()
        .render(context!(
            amount => 1.005,
            tags => vec!["rust", "laravel", "format"],
            created => "2026-12-01T10:00:00+01:00[Europe/Brussels]",
            now_ref => "2026-12-03T10:00:00+01:00[Europe/Brussels]",
            payload => vec!["</script>"],
        ))
        .unwrap();

    assert!(html.contains("<p>1.01 (rust, laravel and format)</p>"));
    assert!(html.contains("<p>2026-12-01 — 2 days before</p>"));
    assert!(html.contains("JSON.parse("));
    assert!(!html.contains("</script>\"]"));
}
