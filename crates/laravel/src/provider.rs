use jiff::tz::TimeZone;

use crate::php::Limits;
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
/// let config = FormattingConfig::new("EUR", "UTC");
/// assert_eq!(config.timezone, "UTC");
/// ```
#[derive(Debug, Clone, Section)]
#[non_exhaustive]
pub struct FormattingConfig {
    /// Default currency for Laravel's `Number::currency()` filter. Use an ISO 4217 code.
    #[env("FORMATTING_CURRENCY", default = "USD")]
    pub currency: String,

    /// Timezone in which clock helpers and Carbon filters display timestamps, such as
    /// `"America/Chicago"`.
    #[env("FORMATTING_TIMEZONE", default = "UTC")]
    pub timezone: String,

    /// Per-call byte and collection limits for template formatting.
    #[env(with = limits_from_env)]
    pub limits: Limits,
}

impl FormattingConfig {
    /// Sets the default currency and display timezone. Laravel validates both at boot.
    ///
    /// ```
    /// use laravel_rust_format::FormattingConfig;
    /// let config = FormattingConfig::new("EUR", "Europe/Brussels");
    /// assert_eq!(config.currency, "EUR");
    /// ```
    pub fn new(currency: impl Into<String>, timezone: impl Into<String>) -> Self {
        Self {
            currency: currency.into(),
            timezone: timezone.into(),
            ..Self::default()
        }
    }
}

fn limits_from_env(env: &Env) -> Option<Limits> {
    let output_bytes = env.get("FORMATTING_MAX_OUTPUT_BYTES");
    let collection_items = env.get("FORMATTING_MAX_COLLECTION_ITEMS");
    if output_bytes.is_none() && collection_items.is_none() {
        return None;
    }
    let defaults = Limits::default();
    Some(Limits::new(
        output_bytes.unwrap_or(defaults.max_output_bytes),
        collection_items.unwrap_or(defaults.max_collection_items),
    ))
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
