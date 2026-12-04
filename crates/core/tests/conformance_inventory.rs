//! Checks that all PHP fixture groups have Rust test coverage.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

#[test]
fn every_case_group_has_all_required_fixtures() {
    for entry in std::fs::read_dir(common::cases_root()).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|extension| extension == "json") {
            common::load_group(path.file_stem().unwrap().to_str().unwrap());
        }
    }
}
