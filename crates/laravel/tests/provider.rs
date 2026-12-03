#![cfg(feature = "minijinja")]

use laravel::Application;
use laravel::foundation::ApplicationBuilder;
use laravel::time::{Timestamp, ToSpan};
use laravel::view::{data, view};
use laravel_rust_format::{FormattingConfig, FormattingServiceProvider};

fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(FormattingServiceProvider);
        })
        .with_views(|views, _| {
            views.namespace("formatting-test", laravel::embed!("tests/views"));
        })
}

#[laravel::test]
async fn provider_registers_filters_and_uses_config_and_the_test_clock() {
    let app = configure()
        .with_envs([("FORMATTING_CURRENCY", "JPY"), ("FORMATTING_TIMEZONE", "Asia/Tokyo")])
        .create();
    let config = app.config().section::<FormattingConfig>();
    assert_eq!(config.currency, "JPY");
    assert_eq!(config.timezone, "Asia/Tokyo");
    let published: Timestamp = "2026-12-03T08:00:00Z".parse().unwrap();
    let render = async || {
        view("formatting-test::clock", data! { published })
            .render()
            .unwrap()
            .into_string()
    };

    app.travel_to(published);
    assert_eq!(
        app.scope(render).await.trim_end(),
        "¥12|2026-12-03 17:00 Asia/Tokyo|just now"
    );
    app.travel(2.hours());
    assert_eq!(
        app.scope(render).await.trim_end(),
        "¥12|2026-12-03 17:00 Asia/Tokyo|2 hours ago"
    );
}

#[laravel::test]
async fn provider_rejects_bad_currency_and_timezone_at_boot() {
    for (variable, value) in [("FORMATTING_CURRENCY", "ZZZ"), ("FORMATTING_TIMEZONE", "No/Such_Zone")] {
        let app = configure()
            .with_envs([("FORMATTING_CURRENCY", "USD"), ("FORMATTING_TIMEZONE", "UTC")])
            .with_env(variable, value)
            .create();
        let error = app.boot().await.unwrap_err().to_string();
        assert!(error.contains(variable) && error.contains(value), "{error}");
    }
}
