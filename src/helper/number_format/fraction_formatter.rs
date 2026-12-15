/// Format `value` with a fraction format such as `# ?/?`, `# ??/??` or `?/?`.
///
/// Like Excel, the fraction is the closest one whose denominator fits in the
/// number of `?` after the slash: `?/?` allows denominators up to 9 and `??/??`
/// up to 99, so 12.345 is `37/3` under `?/?` and `12 7/20` under `# ??/??`.
/// Writing the decimal digits out as an exact fraction instead gave results
/// such as `19289062500000000/1562500000000000`.
pub(crate) fn format_as_fraction(value: f64, format: &str) -> String {
    let sign = if value < 0f64 { "-" } else { "" };
    let abs = value.abs();

    let max_denominator = max_denominator(format);
    let has_integer_part = has_integer_part(format);

    let mut integer_part = if has_integer_part { abs.trunc() } else { 0f64 };
    let (mut numerator, denominator) = closest_fraction(abs - integer_part, max_denominator);
    if has_integer_part && numerator == denominator {
        // 0.99 under `# ?/?` rounds to a whole number.
        integer_part += 1f64;
        numerator = 0;
    }
    if !has_integer_part {
        // `?/?` has no whole-number part: 12.345 is 37/3, an improper fraction.
        return format!("{sign}{numerator}/{denominator}");
    }

    if numerator == 0 {
        return format!("{sign}{integer_part}");
    }

    if format.contains('0') {
        return format!("{sign}{integer_part} {numerator}/{denominator}");
    }

    if format.contains('#') {
        if integer_part == 0f64 {
            return format!("{sign}{numerator}/{denominator}");
        }
        return format!("{sign}{integer_part} {numerator}/{denominator}");
    }

    // `? ?/?`
    let integer_part_str = if integer_part == 0f64 {
        String::new()
    } else {
        integer_part.to_string()
    };
    format!("{sign}{integer_part_str} {numerator}/{denominator}")
}

/// Whether the format has a whole-number part before the fraction, as in
/// `# ?/?` or `0 ??/??` (but not `?/?`).
fn has_integer_part(format: &str) -> bool {
    let Some(slash) = format.find('/') else {
        return false;
    };
    let before = format[..slash].trim_end_matches(['?', '#', '0']);
    before.contains(['?', '#', '0'])
}

/// The largest denominator the digit placeholders after the slash allow:
/// 9 for one, 99 for two, and so on.
fn max_denominator(format: &str) -> u64 {
    let digits = format
        .rsplit('/')
        .next()
        .map_or(0, |d| d.chars().take_while(|c| matches!(c, '?' | '#' | '0')).count());
    let digits: u32 = num_traits::cast(digits.clamp(1, 6)).unwrap_or(1);
    10u64.pow(digits) - 1
}

/// The fraction `n/d` with `1 <= d <= max_denominator` closest to `x` (for
/// `0 <= x < 1`), preferring the smallest denominator on a tie.
fn closest_fraction(x: f64, max_denominator: u64) -> (u64, u64) {
    let mut best = (num_traits::cast(x.round()).unwrap_or(0), 1u64);
    let mut best_error = (x - x.round()).abs();
    for denominator in 2..=max_denominator {
        let d: f64 = num_traits::cast(denominator).unwrap_or(1.0);
        let numerator = (x * d).round();
        let error = (x - numerator / d).abs();
        if error < best_error {
            best = (num_traits::cast(numerator).unwrap_or(0), denominator);
            best_error = error;
        }
    }
    let (numerator, denominator) = best;
    let divisor = gcd(numerator, denominator);
    (numerator / divisor, denominator / divisor)
}

#[inline]
fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 { a.max(1) } else { gcd(b, a % b) }
}
