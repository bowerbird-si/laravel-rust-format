# laravel-rust-format

Bring PHP Laravel and Carbon formatting to Laravel for Rust. The adapter adds a service provider and MiniJinja filters, and re-exports the framework-independent core.

After the first crates.io release, install with `cargo add laravel-rust-format`. Until then, add this Git dependency to `Cargo.toml`.

```toml
[dependencies]
laravel-rust-format = { git = "https://github.com/bowerbird-si/laravel-rust-format" }
```

Add the provider to your Laravel application builder.

```rust
use laravel::Application;
use laravel_rust_format::FormattingServiceProvider;

let _builder = Application::configure().with_providers(|providers| {
    providers.add(FormattingServiceProvider);
});
```

With the default `minijinja` feature, write these expressions in a view.

```jinja
{{ 1.005|number_format(2) }} {# 1.01 #}
{{ "Café Mañana & Co."|str_slug }} {# cafe-manana-co #}
{{ "2026-12-03"|carbon_format("l jS F") }} {# Thursday 3rd December #}
```

The adapter includes PHP arrays, JSON and printf formatting, string transforms, regular expressions, Markdown, number spellout and localized Carbon filters. It enables `minijinja`, `markdown` and `random` by default. It also forwards the core's optional `serde_json` and `carbon-locale-all` features. Set `default-features = false, features = ["minijinja"]` for the template bindings without Markdown or random helpers.

Most outputs follow MiniJinja autoescaping. `php_e` returns the exact HTML-escaped Laravel bytes as a safe value. `blade_json` returns safe JSON for script expressions and single-quoted data attributes. Use `php_json_encode` with HTML autoescaping for double-quoted data attributes.

Set `FORMATTING_CURRENCY` for template currency defaults and `FORMATTING_TIMEZONE` for timestamp display. Pass `tz="Europe/Brussels"` to override the zone for a Carbon filter or for `php_date`. The `now()`, `time()` and `php_date("Y")` helpers read the Laravel application clock.

`FORMATTING_MAX_OUTPUT_BYTES` and `FORMATTING_MAX_COLLECTION_ITEMS` set per-call template budgets. In a standalone MiniJinja environment, pass `FormattingConfig::default()` or `FormattingConfig::new("EUR", "Europe/Brussels")` to `register_filters`.

Requires Rust 1.99 or later, edition 2024, and Laravel for Rust `0.2` (`>=0.2.0, <0.3`). For just the Rust functions, use [laravel-rust-format-core](https://crates.io/crates/laravel-rust-format-core).

See the [filter reference](https://github.com/bowerbird-si/laravel-rust-format/blob/main/docs/templates.md), [integration guide](https://github.com/bowerbird-si/laravel-rust-format/blob/main/docs/laravel-integration.md) and [upstream credits](https://github.com/bowerbird-si/laravel-rust-format#credits-and-licence).

MIT. See [NOTICE](https://github.com/bowerbird-si/laravel-rust-format/blob/main/NOTICE) for upstream notices. This community package is not affiliated with or endorsed by Laravel or Carbon. Used in production across multiple projects.
