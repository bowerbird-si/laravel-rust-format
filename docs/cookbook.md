# Cookbook

Tested recipes for PHP-compatible invoice rounding, French number formatting, CJK excerpts, PCRE2 import parsing, DST-safe schedules and MiniJinja views.

Each recipe is compiled and run in `crates/laravel/tests/cookbook.rs`. The snippets use `?`, so they run inside a function that returns `Result<(), Box<dyn std::error::Error>>`.

## PHP-compatible invoice totals and rounding

Keep invoice totals byte-identical to PHP 8.4 instead of hitting Rust's half-even `format!("{:.2}")` difference on `.005` boundaries:

```rust
use laravel_rust_format::{
    Error,
    php::{self, RoundingMode},
};

fn format_invoice_total(subtotal: f64, vat_rate: f64) -> Result<(String, String), Error> {
    let gross = php::round_with(subtotal * (1.0 + vat_rate), 2, RoundingMode::HalfAwayFromZero);
    let english = php::number_format(gross, 2)?;
    let belgian = php::number_format_with(gross, 2, ",", ".")?;
    Ok((english, belgian))
}

let (en, be) = format_invoice_total(1.005, 0.0)?;
assert_eq!(en, "1.01"); // Rust format!("{:.2}", 1.005) would print "1.00"
assert_eq!(be, "1,01");
```

Keep integer amounts as `i64` when passing to `php::number_format` so large integers never lose precision through `f64`.

## Localized French currency, percentages and prefix parsing

Construct one `number::Locale` per request locale and reuse it for formatting currencies, file sizes and parsing user-entered amounts:

```rust
use laravel_rust_format::number::{IcuData, Locale, Precision};

let fr = Locale::new("fr", IcuData::Icu76)?.with_currency("EUR");

assert_eq!(
    fr.currency(1234.5, None, None).as_deref(),
    Some("1\u{202f}234,50\u{a0}€")
);
assert_eq!(fr.percentage(12.5, Precision::Exact(1)), "12,5\u{a0}%");
assert_eq!(fr.file_size(2560, Precision::Exact(1)), "2,5 KB");
assert_eq!(fr.parse_float("1 234,50 kg"), Some(1234.5));
assert_eq!(fr.spell(30, None, Some(50)).as_deref(), Ok("trente"));
```

`Locale::parse_float` parses a valid numeric prefix (ignoring trailing units such as `" kg"`), so treat it as PHP `NumberFormatter::parse()` compatibility rather than strict whole-field validation. Note the narrow no-break space (`\u{202f}`) and no-break space (`\u{a0}`) emitted by ICU for French grouping and symbols.

## Fluent string pipeline with CJK excerpts and accented slugs

Chain `str::of` for readable text normalization, use `str::Limit` for PHP display-width truncation (where wide CJK characters count as width 2), and use `str::Slug` for Laravel-compatible URL slugs:

```rust
use laravel_rust_format::str::{self, Limit, Slug};

let headline = str::of("  café_mañana_guide  ")
    .trim()
    .headline()
    .into_string();
assert_eq!(headline, "Café Mañana Guide");

let slug = Slug::new().separator("-").apply("Café Mañana & Co.");
assert_eq!(slug, "cafe-manana-co");

// PHP display width: wide CJK characters count as 2 columns.
assert_eq!(Limit::new(2).apply("東京"), "東...");
assert_eq!(
    Limit::new(10).end("…").preserve_words().apply("Visit Brussels today"),
    "Visit…"
);
```

## Bounded PCRE2 import parser with `Pattern` and `str::scan`

Parse untrusted log or CSV lines with PHP-delimited regexes under explicit `RegexLimits`, so malformed input cannot exhaust memory or CPU. `split_with` returns `SplitPart` values; with offsets off, each one is `SplitPart::Text`:

```rust
use laravel_rust_format::str::{self, Pattern, RegexLimits, SplitOptions, SplitPart};

let limits = RegexLimits::default();
let pattern = Pattern::with_limits("/\\s*,\\s*/", limits)?;
let fields = pattern.split_with("sku-10,  25 ,  EUR", SplitOptions::default().no_empty(true))?;
assert_eq!(
    fields,
    [SplitPart::Text("sku-10"), SplitPart::Text("25"), SplitPart::Text("EUR")]
);

let parsed = str::scan("ORDER-4042:EUR", "ORDER-%d:%s")?;
assert_eq!(parsed.len(), 2);
```

Always enclose regexes in PHP delimiters (such as `/.../` or `#...#`) when calling `Pattern::new` or `Pattern::with_limits`.

## Recurring schedule across a DST boundary

Combine `carbon::parse`, `carbon::Interval` and `carbon::Period::iter_capped` to generate billing dates across a daylight-saving transition using an explicit timezone and reference clock:

```rust
use jiff::{ZonedDateTime, tz::TimeZone};
use laravel_rust_format::carbon::{self, DiffForHumans, Interval, Period, Relative};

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
```

`Period::iter()` returns an error unless the period has an end or a recurrence count, so an unbounded schedule can't loop forever. Set `.end(...)` or `.recurrences(...)`, or call `.iter_capped(max)` instead of `.iter()`.

## MiniJinja view with `FormattingConfig`, dates and safe script data

Register formatting filters on a MiniJinja environment (or automatically via `FormattingServiceProvider`) to migrate Blade templates while keeping safe HTML/JS escaping:

```rust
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
)?;

let html = env.get_template("summary.html")?.render(context!(
    amount => 1.005,
    tags => vec!["rust", "laravel", "format"],
    created => "2026-12-01T10:00:00+01:00[Europe/Brussels]",
    now_ref => "2026-12-03T10:00:00+01:00[Europe/Brussels]",
    payload => vec!["</script>"],
))?;

assert!(html.contains("<p>1.01 (rust, laravel and format)</p>"));
assert!(html.contains("<p>2026-12-01 — 2 days before</p>"));
assert!(html.contains("JSON.parse("));
```

`number_format` rounds `1.005` half away from zero like PHP, so it prints `1.01`. With `other=now_ref`, `diff_for_humans` compares two explicit dates and uses Carbon's `before`/`after` wording instead of `ago`.

Pass `other=...` for standalone relative dates without a booted Laravel app clock, and use `js_from` (which outputs a safe `JSON.parse(...)` JavaScript expression) only inside `<script>` or quoted JS event/Alpine attributes.

## Next steps

- Look up every MiniJinja filter signature in [MiniJinja templates](templates.md).
- Diagnose rounding, locale, PCRE2 and escaping issues in [Troubleshooting](troubleshooting.md).

Community package, not affiliated with Laravel.
