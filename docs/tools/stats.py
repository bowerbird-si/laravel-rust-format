"""Print the checked-in PHP fixture counts as a Markdown table."""

import json
from collections import defaultdict
from datetime import datetime, timezone
from pathlib import Path


def main():
    expected = Path(__file__).resolve().parents[2] / "conformance" / "expected"
    counts = defaultdict(dict)
    for path in sorted(expected.glob("*/*.json")):
        fixture = json.loads(path.read_text(encoding="utf-8"))
        runtime = path.parent.name
        group = path.stem
        if fixture["generated_by"]["runtime"] != runtime or fixture["group"] != group:
            raise SystemExit(f"Fixture header does not match path: {path}")
        counts[runtime][group] = len(fixture["cases"])

    if not counts:
        raise SystemExit(f"No PHP fixtures in {expected}")

    runtimes = sorted(counts)
    groups = sorted({group for runtime in runtimes for group in counts[runtime]})
    date = datetime.now(timezone.utc).date().isoformat()
    print(f"Counted from the checked-in fixtures on {date} (UTC).\n")
    print("| Group | " + " | ".join(f"`{runtime}`" for runtime in runtimes) + " |")
    print("| --- |" + " ---: |" * len(runtimes))
    for group in groups:
        cells = " | ".join(str(counts[runtime].get(group, "—")) for runtime in runtimes)
        print(f"| `{group}` | {cells} |")
    totals = " | ".join(str(sum(counts[runtime].values())) for runtime in runtimes)
    print(f"| **Total** | {totals} |")


if __name__ == "__main__":
    main()
