pub(super) fn category(rules: &str, number: u64) -> &str {
    rules
        .split(';')
        .filter_map(|rule| rule.split_once(':'))
        .find_map(|(category, rule)| {
            rule.split(" or ")
                .any(|alternatives| alternatives.split(" and ").all(|test| relation(test, number)))
                .then_some(category)
        })
        .unwrap_or("other")
}

fn relation(test: &str, number: u64) -> bool {
    let Some((operand, ranges)) = test.split_once(" = ").or_else(|| test.split_once(" != ")) else {
        return false;
    };
    let (operand, modulus) = operand.split_once(" % ").map_or((operand, None), |(operand, modulus)| {
        (operand, modulus.parse::<u64>().ok())
    });
    // RBNF passes a whole-number plural operand, without decimal or compact-exponent digits.
    let mut value = match operand {
        "n" | "i" => number,
        "v" | "w" | "f" | "t" | "c" | "e" => 0,
        _ => return false,
    };
    if let Some(modulus) = modulus.filter(|modulus| *modulus != 0) {
        value %= modulus;
    }
    let contains = ranges.split(',').any(|range| {
        let (first, last) = range.split_once("..").unwrap_or((range, range));
        first.parse::<u64>().is_ok_and(|first| first <= value) && last.parse::<u64>().is_ok_and(|last| value <= last)
    });
    contains != test.contains(" != ")
}
