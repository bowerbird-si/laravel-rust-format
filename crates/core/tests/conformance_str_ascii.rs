//! Laravel's ASCII conversion and slugs against PHP-generated fixtures.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use common::{V, run_group, unknown};
use laravel_rust_format_core::str::{Slug, ascii, ascii_with, slug, slug_with};

#[test]
fn ascii_and_slug_match_php() {
    run_group("str_ascii", |case, _runtime| {
        let text = case.arg(0).str();
        let output = match (case.func.as_str(), case.args.as_slice()) {
            ("ascii", [_]) => ascii(text),
            ("ascii", [_, language]) => ascii_with(text, language.str()),
            ("slug", [_]) => slug(text),
            ("slug", [_, separator]) => slug_with(text, separator.str()),
            ("slug", [_, separator, language, ..]) => {
                let mut options = Slug::new()
                    .separator(separator.str())
                    .language((!language.is_null()).then(|| language.str()));
                if let Some(dictionary) = case.opt(3) {
                    options = options.dictionary(dictionary.list().iter().map(|pair| {
                        let [from, to] = pair.list() else {
                            panic!("expected dictionary pair")
                        };
                        (from.str(), to.str())
                    }));
                }
                options.apply(text)
            }
            _ => return unknown(case),
        };
        Ok(V::Str(output))
    });
}
