//! Carbon's formatting on Jiff types (`Zoned`, `Timestamp`, `civil::Date`): `format()` with PHP
//! `date()` letters, `toIso8601String()`, `toISOString()`, `toDateString()`, and
//! `diffForHumans()` in English.

mod diff;
mod format;
mod input;

#[allow(unused_imports)] // remove once the module has items
pub use diff::*;
#[allow(unused_imports)] // remove once the module has items
pub use format::*;
pub use input::CarbonInput;
