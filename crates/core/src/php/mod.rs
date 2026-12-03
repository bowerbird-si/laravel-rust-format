//! PHP core functions that Laravel apps print with: `number_format`, `round`, `ucfirst`,
//! `strtolower`, `strtoupper`, and how `echo` prints a number.
//!
//! These follow PHP itself, not Laravel. Note that PHP's `ucfirst`, `strtolower` and
//! `strtoupper` only change ASCII letters; for multibyte case, use [`crate::str`].
