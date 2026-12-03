//! Carbon's formatting on Jiff types (`Zoned`, `Timestamp`, `civil::Date`): `format()` with PHP
//! `date()` letters, `toIso8601String()`, `toISOString()`, `toDateString()`, and
//! `diffForHumans()` in English.

#[cfg(feature = "carbon-diff")]
mod diff;
#[cfg(feature = "carbon-format")]
mod format;
mod input;

#[cfg(feature = "carbon-diff")]
#[allow(unused_imports)] // remove once the module has items
pub use diff::*;
#[cfg(feature = "carbon-format")]
#[allow(unused_imports)] // remove once the module has items
pub use format::*;
pub use input::CarbonInput;
