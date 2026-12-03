use jiff::tz::TimeZone;
use laravel::config::{Config, Env, Section};
use laravel::container::Container;
#[cfg(feature = "minijinja")]
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;

/// Defaults used by the Laravel `Number::currency()` and Carbon template filters.
///
/// Laravel reads this section from the environment when [`FormattingServiceProvider`]
/// is installed. Standalone MiniJinja environments can pass it directly to the filter
/// registration function.
///
/// ```
/// use laravel_rust_format::FormattingConfig;
///
/// let config = FormattingConfig {
///     currency: "EUR".into(),
///     ..FormattingConfig::default()
/// };
/// assert_eq!(config.timezone, "UTC");
/// ```
#[derive(Debug, Clone, Section)]
pub struct FormattingConfig {
    /// Default currency for Laravel's `Number::currency()` filter. Use an ISO 4217 code.
    #[env("FORMATTING_CURRENCY", default = "USD")]
    pub currency: String,

    /// Timezone in which Carbon filters display serialized Jiff timestamps, such as
    /// `"America/Chicago"`.
    #[env("FORMATTING_TIMEZONE", default = "UTC")]
    pub timezone: String,
}

/// Registers the formatting configuration and, with the default `minijinja` feature, the
/// template equivalents of PHP's formatting functions and Laravel's Str, Number and Carbon helpers.
///
/// ```
/// use laravel::Application;
/// use laravel_rust_format::FormattingServiceProvider;
///
/// let _builder = Application::configure().with_providers(|providers| {
///     providers.add(FormattingServiceProvider);
/// });
/// ```
pub struct FormattingServiceProvider;

impl ServiceProvider for FormattingServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    #[cfg(feature = "minijinja")]
    fn register(&self, app: &mut Registrar) {
        let config = app.config().section::<FormattingConfig>().clone();
        app.views().minijinja(move |env| crate::register_filters(env, &config));
    }

    async fn boot(&self, app: &Container) -> laravel::Result<()> {
        let config = app.config().section::<FormattingConfig>();
        if !valid_currency(&config.currency) {
            return Err(laravel::abort_with(
                500,
                format!("FORMATTING_CURRENCY: unknown ISO 4217 code {:?}", config.currency),
            ));
        }
        TimeZone::get(&config.timezone).map_err(|error| {
            laravel::abort_with(
                500,
                format!("FORMATTING_TIMEZONE: invalid timezone {:?}: {error}", config.timezone),
            )
        })?;
        Ok(())
    }
}

fn valid_currency(code: &str) -> bool {
    code.len() == 3
        && include_str!("currency_codes.txt")
            .lines()
            .filter(|line| !line.starts_with('#'))
            .flat_map(str::split_ascii_whitespace)
            .any(|known| known.eq_ignore_ascii_case(code))
}
