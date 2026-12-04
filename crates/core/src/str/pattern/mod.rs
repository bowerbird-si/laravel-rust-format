//! Pattern matching, Markdown and random identifiers from `Illuminate\Support\Str` 13.39.0 (MIT).
//!
//! | PHP | Rust |
//! | --- | --- |
//! | `Str::match` / `Str::matchAll` | [`match_first`] / [`match_all`] |
//! | `Str::isMatch` | [`is_match`] |
//! | `Str::replaceMatches` | [`replace_matches`] / [`replace_matches_with`] |
//! | `Str::markdown` / `Str::inlineMarkdown` | [`markdown`] / [`inline_markdown`] |
//! | `Str::random` / `Str::password` | [`random`] / [`password`] |
//! | `Str::uuid` / `Str::uuid7` / `Str::orderedUuid` / `Str::ulid` | [`uuid`] / [`uuid7`] / [`ordered_uuid`] / [`ulid`] |

mod identifiers;
mod markdown;
mod regex;

pub use identifiers::*;
pub use markdown::*;
pub use regex::*;
