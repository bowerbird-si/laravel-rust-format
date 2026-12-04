use std::fmt::Write as _;

// Formats PHP's general decimal notation, shared by echo, sprintf and JSON.
pub(super) fn general(value: f64, precision: Option<usize>, exponent_marker: char) -> String {
    let magnitude = value.abs();
    let scientific = match precision {
        Some(digits) => format!("{magnitude:.places$e}", places = digits - 1),
        None => shortest_scientific(magnitude),
    };
    let (mantissa, exponent) = scientific.split_once('e').expect("scientific format");
    let exponent: i32 = exponent.parse().expect("scientific exponent");
    let (leading, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let fraction = fraction.trim_end_matches('0');

    let mut output = String::new();
    if value.is_sign_negative() {
        output.push('-');
    }
    if exponent < -4 || exponent >= precision.unwrap_or(17) as i32 {
        output.push_str(leading);
        output.push('.');
        output.push_str(if fraction.is_empty() { "0" } else { fraction });
        write!(output, "{exponent_marker}{exponent:+}").expect("write to string");
    } else if exponent < 0 {
        output.push_str("0.");
        output.extend(std::iter::repeat_n('0', (-exponent - 1) as usize));
        output.push_str(leading);
        output.push_str(fraction);
    } else {
        output.push_str(leading);
        let whole_digits = (exponent as usize).min(fraction.len());
        output.push_str(&fraction[..whole_digits]);
        output.extend(std::iter::repeat_n('0', exponent as usize - whole_digits));
        if whole_digits < fraction.len() {
            output.push('.');
            output.push_str(&fraction[whole_digits..]);
        }
    }
    output
}

fn shortest_scientific(value: f64) -> String {
    let shortest = format!("{value:e}");
    let mantissa = shortest.split_once('e').expect("scientific format").0;
    let places = mantissa.split_once('.').map_or(0, |(_, fraction)| fraction.len());

    // Rust's shortest formatter can choose the higher decimal on a tie where PHP
    // chooses the even one. Explicit precision in Rust also uses ties-to-even.
    let nearest = format!("{value:.places$e}");
    if nearest.parse::<f64>() == Ok(value) {
        nearest
    } else {
        shortest
    }
}
