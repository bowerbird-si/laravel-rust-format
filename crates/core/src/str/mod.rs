//! `Illuminate\Support\Str`: the functions whose output Laravel apps print.
//!
//! | Laravel | Rust |
//! | --- | --- |
//! | `Str::of`, `str($value)` | [`of`], [`Stringable`] |
//! | `Stringable::scan` | [`scan`](fn@scan) |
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
mod scan;
pub use scan::{scan, scan_with_limits};
mod search;
mod stringable;
pub use stringable::{Stringable, of, to_boolean};
mod transform;
pub use pattern::*;
pub use search::*;
pub use transform::*;
