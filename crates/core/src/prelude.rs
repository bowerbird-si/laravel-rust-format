//! Everything a template or view model needs, in one import:
//!
//! ```
//! use laravel_rust_format_core::prelude::*;
//! ```
//!
//! Brings the [`php`], [`str`], [`number`] and [`carbon`] modules and [`PhpNumber`] into scope.

#[cfg(feature = "number")]
pub use crate::number;
#[cfg(feature = "php")]
pub use crate::php;
pub use crate::{PhpNumber, carbon, str};
