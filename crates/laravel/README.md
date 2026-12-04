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

The adapter includes string transforms, regex and Markdown, number spellout and localized Carbon filters. Outputs follow MiniJinja autoescaping. The `minijinja` feature controls filter registration. The adapter re-exports the core with its default `markdown` and `random` features enabled. For a minimal dependency, use the core directly.

Set `FORMATTING_CURRENCY` for template currency defaults and `FORMATTING_TIMEZONE` to display UTC timestamps in a specific zone. You can also call `register_filters` with a `FormattingConfig` in a standalone MiniJinja environment.

Requires Rust 1.99 or later, edition 2024, and Laravel for Rust `>=0.1.6, <0.2`. For just the Rust functions, use [laravel-rust-format-core](https://crates.io/crates/laravel-rust-format-core).

See the [filter reference](https://github.com/bowerbird-si/laravel-rust-format/blob/main/docs/templates.md), [integration guide](https://github.com/bowerbird-si/laravel-rust-format/blob/main/docs/laravel-integration.md) and [upstream credits](https://github.com/bowerbird-si/laravel-rust-format#credits-and-licence).

MIT. See [NOTICE](https://github.com/bowerbird-si/laravel-rust-format/blob/main/NOTICE) for upstream notices. This community package is not affiliated with or endorsed by Laravel or Carbon.
