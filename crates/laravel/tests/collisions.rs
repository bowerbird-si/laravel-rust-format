//! MiniJinja registration and adapter name collisions.

#![allow(clippy::expect_used, clippy::unwrap_used)]
#![cfg(feature = "minijinja")]

use laravel::view::minijinja::{Environment, context, tests};
use laravel_rust_format::{FormattingConfig, register_filters};

// laravel-rust-http 0.3.0, src/view/jinja.rs: filters, functions, and globals.
const FRAMEWORK_NAMES: &str = "
    date for_humans compact_for_humans escape e js
    vite vite_react_refresh csp_nonce head url route attributes vendor_asset csrf_token csrf_field
    session error old app_name app_url mail_logo mail_text feature
";

// MiniJinja 2.24, src/defaults.rs, including optional filters.
const MINIJINJA_FILTERS: &str = "
    safe escape e lower upper title capitalize replace length count dictsort items reverse trim join
    split lines default d round abs int float attr first last min max sort list string bool batch
    slice sum indent select reject selectattr rejectattr map groupby unique chain zip pprint format
    tojson urlencode
";

// minijinja-contrib 2.24, src/lib.rs::add_to_environment, including optional features.
// The adapter deliberately owns now() so it uses the Laravel application clock.
const CONTRIB_NAMES: &str = "
    pluralize filesizeformat truncate striptags wordcount wordwrap datetimeformat timeformat
    dateformat random lipsum randrange cycler joiner
";

#[test]
fn adapter_names_do_not_collide_with_minijinja_laravel_or_contrib() {
    let mut adapter = Environment::empty();
    adapter.add_test("filter", tests::is_filter);
    register_filters(&mut adapter, &FormattingConfig::default());

    let builtins = Environment::new();
    let builtin_globals = builtins.globals().map(|(name, _)| name);
    for name in [MINIJINJA_FILTERS, FRAMEWORK_NAMES, CONTRIB_NAMES]
        .into_iter()
        .flat_map(str::split_ascii_whitespace)
        .chain(builtin_globals)
    {
        assert_eq!(
            adapter.render_str("{{ name is filter }}", context! { name }).unwrap(),
            "False",
            "adapter filter shadows {name:?}"
        );
        assert!(
            !adapter.globals().any(|(global, _)| global == name),
            "adapter global shadows {name:?}"
        );
    }

    for name in [
        "js_from",
        "carbon_parse",
        "carbon_modify",
        "php_strtotime",
        "carbon_create_from_format",
        "carbon_date_time_string",
        "interval_for_humans",
        "str_append",
        "str_prepend",
        "arr_join",
        "str_split",
        "str_scan",
        "str_to_boolean",
    ] {
        assert_eq!(
            adapter.render_str("{{ name is filter }}", context! { name }).unwrap(),
            "True",
            "missing formatter filter {name:?}"
        );
        assert!(
            !FRAMEWORK_NAMES
                .split_ascii_whitespace()
                .any(|existing| existing == name)
        );
    }

    // Probe the live built-in environment with every name exercised by the render fixture.
    let template = include_str!("../../../conformance/render/formatting.html");
    for name in template.lines().filter_map(|line| {
        if !cfg!(feature = "markdown") && line.contains("|str_") && line.contains("markdown") {
            return None;
        }
        let (_, expression) = line.split_once('|')?;
        expression
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .next()
    }) {
        assert_eq!(
            adapter.render_str("{{ name is filter }}", context! { name }).unwrap(),
            "True",
            "fixture uses an unregistered adapter filter {name:?}"
        );
        assert_eq!(
            builtins.render_str("{{ name is filter }}", context! { name }).unwrap(),
            "False",
            "{name:?} is a built-in filter"
        );
        assert!(
            !builtins.globals().any(|(global, _)| global == name),
            "{name:?} is a built-in global"
        );
    }
}

#[test]
fn registers_clock_globals_without_shadows_in_the_framework_or_default_minijinja() {
    let mut adapter = Environment::empty();
    register_filters(&mut adapter, &FormattingConfig::default());
    let builtin = Environment::new();
    for name in ["plural", "now", "time", "php_date"] {
        assert!(adapter.globals().any(|(global, _)| global == name), "{name}");
        assert!(!builtin.globals().any(|(global, _)| global == name), "{name}");
        assert!(
            !FRAMEWORK_NAMES
                .split_ascii_whitespace()
                .any(|existing| existing == name)
        );
    }
}
