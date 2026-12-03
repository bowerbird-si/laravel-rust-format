//! `Illuminate\Support\Str`: the functions whose output Laravel apps print.
//!
//! | Laravel | Rust |
//! | --- | --- |
//! | `Str::limit`, `Str::words` | [`limit`], [`words`] |
//! | `Str::title`, `Str::headline`, `Str::ucfirst`, `Str::lcfirst`, `Str::upper`, `Str::lower` | [`title`], [`headline`], [`ucfirst`], [`lcfirst`], [`upper`], [`lower`] |
//! | `Str::slug`, `Str::ascii` | [`slug`], [`ascii`] |
//! | `Str::plural`, `Str::singular` | [`plural`], [`singular`] |

#[cfg(feature = "str-ascii")]
mod ascii;
#[cfg(feature = "str-case")]
mod case;
#[cfg(feature = "str-case")]
mod limit;
#[cfg(feature = "str-plural")]
mod pluralizer;

#[cfg(feature = "str-ascii")]
#[allow(unused_imports)] // remove once the module has items
pub use ascii::*;
#[cfg(feature = "str-case")]
#[allow(unused_imports)] // remove once the module has items
pub use case::*;
#[cfg(feature = "str-case")]
#[allow(unused_imports)] // remove once the module has items
pub use limit::*;
#[cfg(feature = "str-plural")]
#[allow(unused_imports)] // remove once the module has items
pub use pluralizer::*;
