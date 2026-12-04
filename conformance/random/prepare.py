"""Extract the first fixture dispatch closure of each group without changing the source checkout."""
import re
import shutil
from pathlib import Path

here = Path(__file__).resolve().parent
tests = here.parents[1] / "crates/core/tests"
generated = here / "src/generated"
shutil.copytree(tests / "common", generated / "common", dirs_exist_ok=True)
groups = """php value php_values php_sprintf php_json php_strings str_ascii str_case
str_search str_transform str_plural number number_ext carbon_format carbon_diff
carbon_locale carbon_calendar""".split()
for group in groups:
    script = (tests / f"conformance_{group}.rs").read_text()
    script = script.replace("mod common;", "use crate::common;")
    start = re.search(r'#\[test\]\nfn \w+\(\) \{\n    run_group\("\w+", \|case, (\w+)\| ', script)
    if start is None:
        raise ValueError(f"{group} has no fixture dispatch closure")
    end = script.index("\n    });\n}", start.end())
    body = script[start.end():end]
    if body.startswith("{"):
        body = body[1:]
    else:
        body = body.rstrip() + "\n    }"
    (generated / f"{group}.rs").write_text(
        script[:start.start()] +
        f"pub fn run(case: &common::Case, {start[1]}: common::Runtime) -> common::Outcome {{\n" +
        body + "\n}\n" + script[end + len("\n    });\n}"):].split("#[test]")[0].removesuffix('#[cfg(feature = "serde_json")]\n')
    )
    # Closure blocks have their own closing brace in the removed '});' line.
(generated / "mod.rs").write_text(
    "pub(crate) mod common;\n" + "\n".join(f"mod {g};" for g in groups) +
    "\npub(crate) fn dispatch(group: &str, case: &common::Case, runtime: common::Runtime) -> common::Outcome {\n match group {\n" +
    "".join(f' "{g}" => {g}::run(case, runtime),\n' for g in groups) +
    ' "str_pattern" => crate::pattern(case),\n _ => Err(format!("unknown group {group}")),\n }\n}\n'
)
path = generated / "common/mod.rs"
common = path.read_text()
common = common.replace(
    '    if let Ok(zoned) = text.parse',
    '''    if let Some((instant, zone)) = text.strip_suffix(']').and_then(|v| v.rsplit_once("Z[")) {
        let instant: jiff::Timestamp = format!("{instant}Z").parse().expect("instant");
        return instant.to_zoned_datetime(jiff::tz::TimeZone::get(zone).expect("zone"));
    }
    if let Ok(zoned) = text.parse''')
path.write_text(common)
