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

#[allow(unused_imports)] // remove once the module has items
pub use ascii::*;
#[allow(unused_imports)] // remove once the module has items
pub use case::*;
#[allow(unused_imports)] // remove once the module has items
pub use limit::*;
#[allow(unused_imports)] // remove once the module has items
pub use pluralizer::*;
