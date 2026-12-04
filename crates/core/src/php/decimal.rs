use std::fmt::Write as _;

// Formats PHP's general decimal notation, shared by echo, sprintf and JSON.
// Callers handle nonfinite values first. LowerExp of a finite float emits a bounded integer exponent.
#[expect(clippy::expect_used)]
pub(super) fn general(value: f64, precision: Option<usize>, exponent_marker: char) -> String {
    let magnitude = value.abs();
    let scientific = match precision {
        Some(digits) => format!("{magnitude:.places$e}", places = digits - 1),
        None => shortest_scientific(magnitude),
    };
    let (mantissa, exponent) = scientific.split_once('e').expect("scientific format");
    let exponent: i32 = exponent.parse().expect("scientific exponent");
    let (leading, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let scientific_notation = exponent < -4 || exponent >= precision.unwrap_or(17) as i32;
    let fraction = if scientific_notation
        && fraction.ends_with('0')
        && is_downward_midpoint(magnitude, exponent - fraction.len() as i32, fraction.len())
    {
        fraction
    } else {
        fraction.trim_end_matches('0')
    };

    let mut output = String::new();
    if value.is_sign_negative() {
        output.push('-');
    }
    if scientific_notation {
        output.push_str(leading);
        output.push('.');
        output.push_str(if fraction.is_empty() { "0" } else { fraction });
        let _ = write!(output, "{exponent_marker}{exponent:+}");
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

// A midpoint is an odd multiple of half the decimal rounding unit. Check
// the exact binary significand first so a neighboring float cannot pass
// just because the next decimal digit rounds to 5.
fn is_downward_midpoint(value: f64, decimal_power: i32, places: usize) -> bool {
    let bits = value.to_bits();
    let biased_exponent = (bits >> 52) as i32;
    let significand = bits & ((1 << 52) - 1) | (u64::from(biased_exponent != 0) << 52);
    let trailing = significand.trailing_zeros();
    if significand == 0 || biased_exponent.max(1) - 1075 + trailing as i32 != decimal_power - 1 {
        return false;
    }
    if decimal_power > 0
        && !5_u64
            .checked_pow(decimal_power as u32)
            .is_some_and(|factor| (significand >> trailing).is_multiple_of(factor))
    {
        return false;
    }
    let extended = format!("{value:.digits$e}", digits = places + 1);
    let mantissa = extended.split('e').next().unwrap_or(&extended);
    mantissa.ends_with("05")
}

fn shortest_scientific(value: f64) -> String {
    let shortest = format!("{value:e}");
    let mantissa = shortest.split('e').next().unwrap_or(&shortest);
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
