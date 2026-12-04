//! Carbon's formatting on Jiff types (`Zoned`, `Timestamp`, `civil::Date`): `format()` with PHP
//! `date()` letters, `toIso8601String()`, `toISOString()`, `toDateString()`, and
//! `diffForHumans()` in English.

mod diff;
mod format;
mod input;

pub use diff::*;
pub use format::*;
pub use input::CarbonInput;

#[cfg(feature = "carbon-calendar")]
mod calendar;
#[cfg(feature = "carbon-locale")]
mod locale;
#[cfg(feature = "carbon-calendar")]
#[allow(unused_imports)] // remove once the module has items
pub use calendar::*;
#[cfg(feature = "carbon-locale")]
#[allow(unused_imports)] // remove once the module has items
pub use locale::*;
