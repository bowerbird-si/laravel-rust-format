"""Compare a seeded corpus against the pinned PHP oracle and reduce unexpected results."""

import argparse
from collections import Counter
from datetime import datetime, timezone
from itertools import zip_longest
import json
import os
from pathlib import Path
import subprocess
import tempfile

from generate import FAMILIES, dump, generate
from reduce import reduce_case

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
PHP = os.environ.get("PHP84", "php8.4")
RUST = Path(os.environ.get("PARITY_WORKER", ROOT / "target/release/parity-worker"))
PHP_WORKER = [PHP, "-d", "memory_limit=384M", str(HERE / "worker.php")]


def norm(value):
    if isinstance(value, dict):
        tag = value.get("t")
        if tag == "float":
            return (tag, value["bits"] if value["v"] != "NAN" else "NAN")
        if tag == "error":
            return (tag, value["class"])
        return tuple(sorted((key, norm(item)) for key, item in value.items()))
    if isinstance(value, list):
        return ("list", tuple(map(norm, value)))
    return (type(value).__name__, value)


def raw_bytes(value):
    if isinstance(value, dict):
        return value.get("harness") == "raw bytes" or any(map(raw_bytes, value.values()))
    return isinstance(value, list) and any(map(raw_bytes, value))


def bounded(command):
    return ["timeout", "240s", "prlimit", "--as=536870912", "--", *command]


class Oracle:
    def __init__(self):
        runtime = json.loads(subprocess.check_output([*PHP_WORKER, "--runtime"]))
        if not runtime["php"].startswith("8.4."):
            raise ValueError(f"Expected PHP 8.4 oracle, got {runtime['php']}")
        self.pcre_minor = int(runtime["pcre"].split()[0].split(".")[1])
        self.env = {**os.environ, "ORACLE_ICU_MAJOR": runtime["icu"].split(".")[0], "INTERACTIVE": "1"}
        print(f"PHP {runtime['php']}, ICU {runtime['icu']}, PCRE {runtime['pcre']}", flush=True)

    def __enter__(self):
        self.workers = [
            subprocess.Popen(bounded(command), stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                             text=True, env=self.env)
            for command in (PHP_WORKER, [str(RUST)])
        ]
        return self

    def __exit__(self, *_):
        for worker in self.workers:
            worker.stdin.close()
            worker.stdout.close()
            worker.wait()

    def compare(self, case):
        return tuple(self.request(worker, case) for worker in self.workers)

    def request(self, worker, case):
        worker.stdin.write(dump(case) + "\n")
        worker.stdin.flush()
        reply = worker.stdout.readline()
        if not reply:
            raise RuntimeError(f"Worker exited before replying to {dump(case)}")
        return json.loads(reply)

    def recognize(self, case, php, rust):
        group, fn, args = case["group"], case["fn"], case["args"]
        if group == "str_ascii" and fn == "slug" and isinstance(php, dict) and php.get("harness") == "raw bytes":
            if bytes.fromhex(php["hex"]).decode("utf-8", errors="replace") == rust:
                return "slug UTF-8 output boundary"
        if group == "str_pattern":
            if raw_bytes(php) and isinstance(rust, dict) and "not valid UTF-8" in rust.get("message", ""):
                return "regex UTF-8 output boundary"
            pattern = args[0]
            if self.pcre_minor >= 45 and pattern in (r"/\p{Greek}/", r"/\p{Latin}/"):
                # Rust's byte-mode Unicode 15 compatibility excludes byte B7.
                compatible = {**case, "args": [r"/(?!\xB7)" + pattern[1:], *args[1:]]}
                adjusted = self.request(self.workers[0], compatible)
                if norm(adjusted) == norm(rust) or (
                    raw_bytes(adjusted) and isinstance(rust, dict) and "not valid UTF-8" in rust.get("message", "")
                ):
                    return "PCRE2 byte Script_Extensions version"
            if self.pcre_minor == 44:
                compatible = {
                    r"/Ᲊ/iu": r"/(?-i:Ᲊ)/u",
                    r"/\p{Greek}/u": r"/(?!·)\p{Greek}/u",
                    r"/\p{Latin}/u": r"/(?!·)\p{Latin}/u",
                    r"/\p{L}/u": r"/(?![ᲉᲊꟋꟌꟚꟜ𐵀-𐵥𐵰-𐶅])\p{L}/u",
                    r"/(?<word>\p{L}+)(\d*)/u": r"/(?<word>(?:(?![ᲉᲊꟋꟌꟚꟜ𐵀-𐵥𐵰-𐶅])\p{L})+)(\d*)/u",
                }.get(pattern)
                if compatible and norm(self.request(self.workers[1], {**case, "args": [compatible, *args[1:]]})) == norm(php):
                    return "PCRE2 UTF Unicode version"
        if group == "carbon_diff" and "now" in case and fn == "diff_for_humans":
            diagnostic = self.request(self.workers[0], {**case, "diagnostic": "clock"})
            effective = diagnostic["effective"]
            if datetime.fromisoformat(effective) != datetime.fromisoformat(case["now"]):
                # Allow only when the explicit effective instant accounts for the whole difference.
                replay = {**case, "now": effective}
                if norm(self.request(self.workers[1], replay)) == norm(php):
                    return "Carbon mock-clock fold"
        return None

    def zone_data(self, directory):
        php, rust = [set(subprocess.check_output([*command, "--zones"], text=True).splitlines())
                     for command in (PHP_WORKER, [str(RUST)])]
        zones = sorted(php & rust)
        path = directory / "zones.txt"
        path.write_text("\n".join(zones) + "\n")
        transitions = subprocess.check_output([PHP, str(HERE / "transitions.php"), str(path)], text=True)
        return zones, [line.rsplit(" ", 1) for line in transitions.splitlines()]

    def compare_family(self, directory, family, seed, count, zones, transitions):
        cases = directory / "cases.jsonl"
        with cases.open("w") as stream:
            for case in generate(family, seed, count, zones, transitions):
                print(dump(case), file=stream)
        outputs = [directory / name for name in ("php.jsonl", "rust.jsonl")]
        for command, output in zip((PHP_WORKER, [str(RUST)]), outputs):
            with cases.open("rb") as source, output.open("wb") as target:
                subprocess.run(bounded(command), stdin=source, stdout=target,
                               env={key: value for key, value in self.env.items() if key != "INTERACTIVE"},
                               check=True)
        with cases.open() as requests, outputs[0].open() as php, outputs[1].open() as rust:
            for batch in zip_longest(requests, php, rust):
                if None in batch:
                    raise RuntimeError(f"{family} workers lost alignment")
                yield tuple(map(json.loads, batch))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--seed", type=int, default=int(datetime.now(timezone.utc).strftime("%Y%m%d")))
    parser.add_argument("--count", type=int, default=200_000, help="total comparisons across the selected families")
    parser.add_argument("--family", choices=FAMILIES, action="append")
    parser.add_argument("--replay", type=argparse.FileType("r"), help="JSONL cases with group, fn, args and optional now")
    args = parser.parse_args()
    if args.count < 1:
        parser.error("--count must be positive")
    families = args.family or list(FAMILIES)
    counts = Counter()
    unexpected = set()
    print(f"Seed {args.seed}", flush=True)
    with tempfile.TemporaryDirectory() as work, Oracle() as oracle:
        work = Path(work)
        if args.replay:
            comparisons = ((case, *oracle.compare(case)) for case in map(json.loads, args.replay))
        else:
            zones, transitions = oracle.zone_data(work) if "dates" in families else ([], [])
            count, remainder = divmod(args.count, len(families))
            comparisons = (
                row for index, family in enumerate(families)
                for row in oracle.compare_family(work, family, args.seed, count + (index < remainder), zones, transitions)
            )
        for case, php, rust in comparisons:
            counts["compared"] += 1
            if norm(php) == norm(rust):
                continue
            reason = oracle.recognize(case, php, rust)
            if reason:
                counts[reason] += 1
                continue
            counts["unexpected"] += 1
            key = (case["group"], case["fn"])
            if key not in unexpected and len(unexpected) < 20:
                unexpected.add(key)
                case, php, rust = reduce_case(case, php, rust, oracle.compare, oracle.recognize, norm)
                group = case.pop("group")
                case["id"] = f"random-{args.seed}-{counts['compared']}"
                print(f"{group} PHP {dump(php)} Rust {dump(rust)}\n{dump(case)}", flush=True)
    print(dump(dict(counts)))
    return int(counts["unexpected"] != 0)


if __name__ == "__main__":
    raise SystemExit(main())
