"""Generate deterministic inputs for Laravel Arr::join and Collection::join."""

import random

from php_values import case, floating, mapping, save


def main():
    cases = []
    null = None
    samples = [
        ("empty", []),
        ("one-int", [12]),
        ("one-false", [False]),
        ("one-null", [null]),
        ("one-array", [[1, 2]]),
        ("one-float", [floating(-0.0)]),
        ("two", ["a", "b"]),
        ("many", ["α", "b", "🧭", "d"]),
        ("coercion", [12, False, null, True, "", floating(-0.0), floating(float("inf")), []]),
        ("keyed", mapping(["first", "a"], [-7, null], ["third", "c"])),
    ]
    for fn in ("arr_join", "collection_join"):
        for name, items in samples:
            cases.append(case(fn, f"{name}-default", items, "/"))
            cases.append(case(fn, f"{name}-final", items, ", ", " and "))
            cases.append(case(fn, f"{name}-empty-glue", items, "", "/"))
            cases.append(case(fn, f"{name}-empty-final", items, "/", ""))
    records = [
        mapping(["name", "a"], ["nested", mapping(["0", "é"])], ["*", "star"], ["{first}", "literal"]),
        mapping(["name", "b"], ["nested", ["🧭"]]),
        mapping(["name", "c"], ["empty", []]),
    ]
    for i, path in enumerate(["name", "nested.0", "nested.*", r"\*", "*", "{first}", "{last}", r"\{first}", ""]):
        cases.append(case("collection_join", f"pluck-{i}", records, path))
        cases.append(case("collection_join", f"pluck-final-{i}", records, path, "!"))
    cases.append(case("collection_join", "pluck-wildcard-first", [[["a"], ["b"]]], "*.{first}"))
    cases.append(case("collection_join", "pluck-wildcard-scalar-first", [["a", ["b"]]], "*.{first}"))
    rng = random.Random(4512)
    values = [None, False, True, -7, 2**53 + 1, "é", "a\0b", "", "🚩", [], floating(1.0 / 3.0)]
    for i in range(75):
        items = rng.choices(values, k=rng.randrange(12))
        args = (items, rng.choice(["", ", ", " · ", "\0"]), rng.choice(["", " and ", "🧭"]))
        for fn in ("arr_join", "collection_join"):
            cases.append(case(fn, f"seeded-{i}", *args))
    save("arr", cases)


if __name__ == "__main__":
    main()
