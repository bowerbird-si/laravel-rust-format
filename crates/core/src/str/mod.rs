//! `Illuminate\Support\Str`: the functions whose output Laravel apps print.
//!
//! | Laravel | Rust |
//! | --- | --- |
//! | `Str::limit`, `Str::words` | [`limit`], [`words`] |
//! | `Str::title`, `Str::headline`, `Str::ucfirst`, `Str::lcfirst`, `Str::upper`, `Str::lower` | [`title`], [`headline`], [`ucfirst`], [`lcfirst`], [`upper`], [`lower`] |
//! | `Str::slug`, `Str::ascii` | [`slug`], [`ascii`] |
//! | `Str::plural`, `Str::singular` | [`plural`], [`singular`] |

mod ascii;
mod case;
mod limit;
mod pluralizer;

pub use ascii::*;
pub use case::*;
pub use limit::*;
pub use pluralizer::*;

#[cfg(feature = "str-pattern")]
mod pattern;
#[cfg(feature = "str-search")]
mod search;
#[cfg(feature = "str-transform")]
mod transform;
#[cfg(feature = "str-pattern")]
#[allow(unused_imports)] // remove once the module has items
pub use pattern::*;
#[cfg(feature = "str-search")]
#[allow(unused_imports)] // remove once the module has items
pub use search::*;
#[cfg(feature = "str-transform")]
#[allow(unused_imports)] // remove once the module has items
pub use transform::*;
