pub(crate) fn format_as_fraction(value: f64, format: &str) -> String {
    let sign = if value < 0f64 { "-" } else { "" };

    let (integer_part, mut adjusted_decimal_part, adjusted_decimal_divisor) =
        closest_fraction(value.abs(), max_denominator(format));
    let shows_whole_part =
        format.contains('0') || format.contains('#') || format.starts_with("? ?");
    if adjusted_decimal_part == 0f64 && shows_whole_part {
        // The fraction rounds away (1.99 in `# ?/?` shows 2).
        let sign = if integer_part == 0f64 { "" } else { sign };
        return format!("{sign}{integer_part}");
    }

    let result: String;
    if format.contains('0') {
        return format!("{sign}{integer_part} {adjusted_decimal_part}/{adjusted_decimal_divisor}");
    }

    if format.contains('#') {
        if integer_part == 0f64 {
            result = format!("{sign}{adjusted_decimal_part}/{adjusted_decimal_divisor}");
        } else {
            result =
                format!("{sign}{integer_part} {adjusted_decimal_part}/{adjusted_decimal_divisor}");
        }
        return result;
    }

    let check_format: String = format.chars().take(3).collect();
    if check_format == "? ?" {
        let mut integer_part_str = integer_part.to_string();
        if integer_part == 0f64 {
            integer_part_str.clear();
        }
        result =
            format!("{sign}{integer_part_str} {adjusted_decimal_part}/{adjusted_decimal_divisor}");
    } else {
        adjusted_decimal_part += integer_part * adjusted_decimal_divisor;
        result = format!("{sign}{adjusted_decimal_part}/{adjusted_decimal_divisor}");
    }

    result
}

/// The largest denominator the format's `?` placeholders after the `/` can
/// show: 9 for `# ?/?`, 99 for `# ??/??`.
fn max_denominator(format: &str) -> u32 {
    let digits = format
        .split_once('/')
        .map_or(1, |(_, denominator)| {
            denominator.chars().take_while(|&c| c == '?').count()
        })
        .clamp(1, 4);
    10u32.pow(u32::try_from(digits).unwrap_or(1)) - 1
}

/// Split `value` into its whole part and the fraction closest to the rest
/// whose denominator is at most `max_denominator`, in lowest terms. Excel shows
/// pi as `3 1/7` in `# ?/?` and `3 14/99` in `# ??/??`.
fn closest_fraction(value: f64, max_denominator: u32) -> (f64, f64, f64) {
    let mut integer_part = value.floor();
    let rest = value - integer_part;
    let (mut numerator, mut denominator) = (0f64, 1f64);
    let mut best_error = rest;
    for candidate in 1..=max_denominator {
        let candidate = f64::from(candidate);
        let candidate_numerator = (rest * candidate).round();
        let error = (rest - candidate_numerator / candidate).abs();
        if error < best_error - 1e-12 {
            (numerator, denominator, best_error) = (candidate_numerator, candidate, error);
        }
    }
    if numerator >= denominator {
        integer_part += 1f64;
        numerator = 0f64;
    }
    (integer_part, numerator, denominator)
}
