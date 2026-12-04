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

mod pattern;
mod search;
mod transform;
pub use pattern::*;
pub use search::*;
pub use transform::*;
