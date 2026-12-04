//! Text transformations from Laravel 13's `Illuminate\Support\Str`.
//!
//! Behavioral reference: illuminate/support v13.39.0, Str.php (MIT).
//!
//! | PHP | Rust |
//! | --- | --- |
//! | `camel`, `kebab`, `snake`, `studly`, `pascal` | [camel], [kebab], [snake], [studly], [pascal] |
//! | `convertCase`, `ucwords`, `initials`, `apa` | [convert_case], [ucwords], [initials], [apa] |
//! | `trim`, `ltrim`, `rtrim`, `squish`, `deduplicate` | [trim], [ltrim], [rtrim], [squish], [deduplicate] |
//! | `mask`, `numbers`, `padBoth`, `padLeft`, `padRight`, `repeat`, `reverse` | [mask], [numbers], [pad_both], [pad_left], [pad_right], [repeat], [reverse] |
//! | `replace`, `replaceArray`, `replaceFirst`, `replaceLast`, `replaceStart`, `replaceEnd`, `remove`, `swap` | [replace], [replace_array], [replace_first], [replace_last], [replace_start], [replace_end], [remove], [swap] |
//! | `wordCount`, `wordWrap` | [word_count], [word_wrap] |
//! | `transliterate`, `toBase64`, `fromBase64` | [transliterate], [to_base64], [from_base64] |

mod casing;
mod encoding;
mod replacement;
mod text;
mod unicode_data;
mod words;

pub use casing::*;
pub use encoding::*;
pub use replacement::*;
pub use text::*;
pub use words::*;

fn char_offset(value: &str, position: usize) -> usize {
    value
        .char_indices()
        .nth(position)
        .map_or(value.len(), |(offset, _)| offset)
}

fn signed_position(position: i64, size: usize) -> usize {
    if position < 0 {
        size.saturating_sub(position.unsigned_abs() as usize)
    } else {
        (position as usize).min(size)
    }
}

/// Mirrors Laravel's `Str::flushCache()`. The Rust case transforms have no memoized state.
///
/// ```
/// use laravel_rust_format_core::str::{camel, flush_cache};
/// flush_cache();
/// assert_eq!(camel("A Test"), "aTest");
/// ```
pub fn flush_cache() {}
