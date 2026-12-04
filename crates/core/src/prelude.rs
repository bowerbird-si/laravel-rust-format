//! Everything a template or view model needs, in one import:
//!
//! ```
//! use laravel_rust_format_core::prelude::*;
//! ```
//!
//! Brings the [`php`], [`str`](mod@str), [`number`], [`carbon`] and [`js`] modules and [`PhpNumber`] into scope.

pub use crate::number;
pub use crate::php;
pub use crate::{PhpNumber, carbon, js, str};
