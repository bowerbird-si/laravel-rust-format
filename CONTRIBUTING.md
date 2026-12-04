# Contributing to laravel-rust-format

Thank you for helping. Every kind of contribution is welcome: bug reports, reproductions, failing tests,
parity cases, docs and typo fixes, and new features. Small pull requests are fine.

The general guide is the kit's
[CONTRIBUTING.md](https://github.com/bowerbird-si/package-kit/blob/38eaecb09aa87f0e5e4f616ef1d477c17272f4a5/CONTRIBUTING.md), and the rules
are the [package standards](https://github.com/bowerbird-si/package-kit/blob/38eaecb09aa87f0e5e4f616ef1d477c17272f4a5/STANDARDS.md). This
page adds what is specific to this package.

## AI-assisted contributions

Pull requests written with AI coding agents are welcome, on the same bar as any other: a behaviour change
includes a test, `scripts/kit ci` passes before merge, and the pull request says what you checked and what
happened. A failing test on its own is welcome too.

## Run the checks

```sh
scripts/kit ci          # everything CI runs
scripts/kit ci --list   # the steps; run one with scripts/kit ci <step>
```

You need git, Python 3.11 or newer and a Rust toolchain (1.99 or newer). The conformance groups also need PHP 8.4 and 8.5 with mbstring and intl.

## Change behaviour

This package follows Laravel's `illuminate/support` and Carbon, and PHP is the oracle. Start with a PHP case that shows the behavior you want to preserve. Keep the case, generated fixture, Rust change and documentation together in the pull request.

## Add a conformance case

1. Find the group under [`conformance/cases/`](conformance/cases/). Add a case with a unique `id`, a registered `fn` and an `args` list. Set `now` for clock-dependent cases. Use the existing case generator if it owns the part of the file you are changing.
2. Use tagged values for behavior JSON cannot encode directly, such as a specific float bit pattern, signed zero, or a date with its zone. See [Conformance](conformance/README.md#the-value-format).
3. Regenerate the group with PHP. Review changes in [`conformance/expected/`](conformance/expected/) and keep the generated version headers.

For example, run the following from the repository root for the PHP core group. The generator uses `php8.4` and `php8.5` from `PATH` when available. Composer installs the locked PHP packages if needed. The PHP builds need the extensions used by the group, including mbstring and intl for the full suite.

```sh
conformance/generate.sh php
nice -n 10 cargo test -p laravel-rust-format-core --test conformance_php
```

Omit the group name to regenerate all groups on the installed local runtimes. `RUNTIMES=icu72 conformance/generate.sh` selects the pinned PHP 8.4 / ICU 72 image and requires Docker. CI also regenerates that fixture set. Never edit expected output by hand. Refresh the count tables in the [README](README.md#php-is-the-oracle) and [parity guide](docs/parity.md#reference-versions-and-counts) with `python3 docs/tools/stats.py` if coverage changes.

## Add a helper

- Add the PHP dispatch in `conformance/php/functions/<group>.php` and the Rust dispatch in `crates/core/tests/conformance_<group>.rs`. Include default arguments, boundaries and any meaningful distinction between integers and floats.
- Put the helper in the Rust module that mirrors PHP. Use snake case, keep PHP’s defaults in the short API, and use an explicit option or builder for additional arguments. The core takes its comparison time from the caller.
- Add rustdoc with the PHP equivalent and an executable example. Update the matching guide and [migration lookup](docs/migrating-from-php.md). For a template feature, cover a real MiniJinja render, including byte-sensitive whitespace or escaping where relevant.

## Regenerate tables

From the repository root, use the generator for the data you changed.

| Data | Generator command | Inputs |
| --- | --- | --- |
| Unicode case and uppercase category | `python3 conformance/tools/unicode_tables.py` | Pinned, checksum-verified Unicode data. Use `--data-dir` to read versioned data from disk. |
| PHP HTML entities and display widths | `python3 conformance/tools/php_strings_tables.py` | PHP 8.4 public API measurements. |
| English inflection | `python3 conformance/tools/inflector.py` | Installed Composer sources, PHP 8.4 and the pinned word list. |
| Portable ASCII | `python3 conformance/tools/portable_ascii.py` | Installed Portable ASCII sources read through PHP 8.4. |
| English currency | `php8.4 conformance/tools/number_currency_data.php` | PHP intl in the target ICU runtime. The optional output directory should already contain the other ICU tables when adding a version. |

The inflection and Portable ASCII generators also regenerate case inputs. After changing any generated inputs, regenerate their expected fixtures. Keep the table provenance header and upstream notices.

## Licence

Implement from observable behavior. Do not translate php-src or ICU C++ into Rust. MIT-licensed Laravel, Carbon, Doctrine Inflector and Portable ASCII sources may be ported with attribution. Keep source, version and licence in generated headers and preserve notices in [NOTICE](NOTICE).

## Commits and pull requests

Conventional Commits (`fix: …`, `feat(config): …`, `feat!: …` for a breaking change). Describe the PHP behavior, the runtime used to measure it and any differences that remain, and how you tested it. A breaking change also adds a **Breaking:** line to `CHANGELOG.md`.

If your first CI run is waiting for approval, a maintainer will review it; you don't need to resubmit. A
maintainer reviews every pull request. If you aren't sure where to start, open an issue first.
