use std::borrow::Cow;

use super::fraction_formatter::format_as_fraction;
use crate::helper::utils::compile_regex;

/// Stands for a `?` in quoted or escaped text while a number is formatted, so
/// that only the `?` digit placeholders are left in the format.
const LITERAL_QUESTION_MARK: char = '\u{E000}';

pub(crate) fn format_as_number(value: f64, format: &str) -> Cow<'_, str> {
    if let Some(scientific) = format_as_scientific(value, format) {
        return Cow::Owned(scientific);
    }

    let thousands_sep_regex = compile_regex!(r"(?<=[#0?]),(?=[#0?])");
    let scale_regex = compile_regex!(r"([#0?])(,+)");
    let trailing_comma_regex = compile_regex!("([#0?]),+");
    let fraction_regex = compile_regex!(r"#?.*\?{1,2}\/\?{1,2}");
    let square_bracket_regex = compile_regex!(r"\[[^\]]+\]");
    let number_regex = compile_regex!(r"(0+)(\.?)(0*)");

    let mut value = value.to_string();

    let (format, has_slash) = prepare_placeholders(format);
    let mut format = format.replace(['"', '*'], "");

    let use_thousands = thousands_sep_regex.is_match(&format).unwrap_or(false);
    if use_thousands {
        format = thousands_sep_regex.replace_all(&format, "").into_owned();
    }

    let mut scale: f64 = 1f64;

    if scale_regex.is_match(&format).unwrap_or(false) {
        let mut matches: Vec<&str> = Vec::new();
        for ite in scale_regex.captures(&format).ok().flatten().unwrap().iter() {
            matches.push(ite.unwrap().as_str());
        }
        scale = f64::from(1000i32.pow(num_traits::cast(matches[2].len()).unwrap()));

        format = trailing_comma_regex.replace_all(&format, "$1").into();
    }
    let mut attached_affixes = false;
    if fraction_regex.is_match(&format).unwrap_or(false) {
        if value.parse::<usize>().is_err() {
            value = format_as_fraction(value.parse::<f64>().unwrap_or(0.0), &format);
        }
    } else {
        // The placeholders as written (`#` and `?` kept), for literal text
        // between them and the spaces of `?`.
        let placeholders = square_bracket_regex
            .replace_all(&format.replace('\\', ""), "")
            .into_owned();
        // A `?` shows the same digits as a `#`. Leave fraction formats with a
        // fixed denominator (`# ?/8`) as they are.
        if !has_slash {
            format = format.replace('?', "#");
        }
        value = (value.parse::<f64>().unwrap_or(0.0) / scale).to_string();
        let unbracketed = square_bracket_regex.replace_all(&format, "");
        let min_integer_digits = min_integer_digits(&unbracketed);
        let min_fraction_digits = min_fraction_digits(&unbracketed);
        format = format.replace('#', "0");
        format = format.replace('\\', "");
        format = format.replace("[$-.*]", "");
        format = format.trim().to_string();

        let m = square_bracket_regex.replace_all(&format, "");

        if number_regex.is_match(&m).unwrap_or(false) {
            let mut item: Vec<String> = Vec::new();
            // Read the decimal places past any text between the integer
            // placeholders (`0-000.00`).
            let placeholder_run = without_integer_literals(&m);
            for ite in number_regex
                .captures(&placeholder_run)
                .ok()
                .flatten()
                .unwrap()
                .iter()
            {
                item.push(ite.unwrap().as_str().to_string());
            }
            value = format_straight_numeric_value(
                &value,
                &format,
                &item,
                use_thousands,
                min_integer_digits,
                min_fraction_digits,
                r"(0+)(\.?)(0*)",
            );

            // Re-attach literal text around the digit placeholders ('#'
            // became '0' above; quotes and escapes are already stripped).
            // Excel renders `#,##0.00" €"` with the euro sign after the
            // digits and wraps parenthesized sections; dropping the affixes
            // loses currency symbols (office2pdf#365).
            if let (Some(first), Some(last)) = (m.find('0'), m.rfind('0')) {
                let prefix = replace_skip_width_placeholders(&m[..first]);
                let suffix = replace_skip_width_placeholders(&m[last + 1..]);
                // Excel shows the minus sign of a single-section format in
                // front of the whole result, before the text in front of the
                // digits (`$#,##0.00` shows -1 as -$1.00), and drops it when
                // the shown number is zero (-0.001 in `0.00` is 0.00).
                let (sign, digits) = split_shown_sign(&value);
                let digits = pad_fraction(&placeholders, digits);
                let digits = if use_thousands {
                    None
                } else {
                    place_integer_literals(placeholders.trim(), &digits)
                }
                .unwrap_or_else(|| pad_integer(&placeholders, &digits, use_thousands));
                value = format!("{sign}{prefix}{digits}{suffix}");
                attached_affixes = true;
            }
        }
    }

    if !attached_affixes {
        let re = compile_regex!(r"\$[^0-9]*");
        if re.find(&format).ok().flatten().is_some() {
            value = format!(
                "{}{}",
                re.captures(&format)
                    .ok()
                    .flatten()
                    .unwrap()
                    .iter()
                    .map(|ite| ite.unwrap().as_str())
                    .next()
                    .unwrap(),
                value
            );
        }
    }

    Cow::Owned(value.replace(LITERAL_QUESTION_MARK, "?"))
}

/// Replace each `?` in the quoted and escaped text of `format` with
/// [`LITERAL_QUESTION_MARK`], put a `#` in front of a decimal point that has no
/// placeholder before it (`.??` shows 1.5 as `1.5`, like `#.??`), and tell
/// whether there is a `/` outside that text.
fn prepare_placeholders(format: &str) -> (String, bool) {
    let mut result = String::with_capacity(format.len());
    let mut has_slash = false;
    let mut has_integer = false;
    let mut in_quotes = false;
    let mut escaped = false;
    for ch in format.chars() {
        let literal = in_quotes || escaped;
        escaped = !literal && ch == '\\';
        if ch == '"' && (in_quotes || !literal) {
            in_quotes = !in_quotes;
        }
        has_slash |= !literal && ch == '/';
        match ch {
            '.' if !literal && !has_integer => {
                result.push('#');
                has_integer = true;
            }
            '0' | '#' | '?' if !literal => has_integer = true,
            // The digits of a condition such as `[<10]` are no placeholders.
            ']' if !literal => has_integer = false,
            _ => {}
        }
        result.push(if literal && ch == '?' {
            LITERAL_QUESTION_MARK
        } else {
            ch
        });
    }
    (result, has_slash)
}

/// Add a space to the fraction of `digits` for each `?` of `pattern` that has
/// no digit: `0.0?` shows 1.5 as `1.5` and a space.
fn pad_fraction(pattern: &str, digits: &str) -> String {
    let mut result = digits.to_string();
    if let (Some((_, codes)), Some((_, fraction))) =
        (pattern.split_once('.'), digits.split_once('.'))
    {
        let missing = codes
            .chars()
            .take_while(|c| matches!(c, '0' | '#' | '?'))
            .skip(fraction.len());
        result.extend(missing.filter(|&c| c == '?').map(|_| ' '));
    }
    result
}

/// Add a space in front of `digits` for each `?` in the integer part of
/// `pattern` that has no digit, and for the thousands separators between them:
/// `??0` shows 5 as two spaces and `5`.
fn pad_integer(pattern: &str, digits: &str, use_thousands: bool) -> String {
    let is_placeholder = |c: &char| matches!(c, '0' | '#' | '?');
    let codes: Vec<char> = pattern
        .chars()
        .skip_while(|c| !is_placeholder(c) && *c != '.')
        .take_while(is_placeholder)
        .collect();
    let shown = digits
        .chars()
        .take_while(|&c| c != '.')
        .filter(char::is_ascii_digit)
        .count();
    let width: usize = codes
        .iter()
        .rev()
        .enumerate()
        .skip(shown)
        .filter(|&(_, &c)| c == '?')
        .map(|(i, _)| 1 + usize::from(use_thousands && i > 0 && i % 3 == 0))
        .sum();
    format!("{}{digits}", " ".repeat(width))
}

/// `format` with the text between its integer `0` placeholders removed, so
/// `0-000.00` reads as `0000.00`.
fn without_integer_literals(format: &str) -> String {
    let Some(first) = format.find('0') else {
        return format.to_string();
    };
    let end = format[first..]
        .find('.')
        .map_or(format.len(), |i| first + i);
    let Some(last) = format[first..end].rfind('0') else {
        return format.to_string();
    };
    let integer: String = format[first..=first + last]
        .chars()
        .filter(|&c| c == '0')
        .collect();
    format!(
        "{}{integer}{}",
        &format[..first],
        &format[first + last + 1..]
    )
}

/// Show the literal text that stands between the integer digit placeholders
/// of `pattern` in `digits` (the unsigned integer and fraction digits), or
/// return `None` when the integer placeholders have no text between them.
///
/// Excel keeps such text where it stands: `000-0000-0000` shows 1012345678 as
/// `010-1234-5678` and `#\ #` shows 12 as `1 2`. The digits fill the
/// placeholders from the right; a `0` with no digit left shows `0`, a `?` a
/// space and a `#` nothing, and the first placeholder takes every digit that
/// is left.
fn place_integer_literals(pattern: &str, digits: &str) -> Option<String> {
    let is_placeholder = |c: char| matches!(c, '0' | '#' | '?');
    let start = pattern.find(is_placeholder)?;
    let end = pattern[start..]
        .find('.')
        .map_or(pattern.len(), |i| start + i);
    let last = pattern[start..end].rfind(is_placeholder)?;
    let integer_pattern = &pattern[start..=start + last];
    // Leave fraction formats with a fixed denominator (`# ?/8`) as they are.
    if integer_pattern.chars().all(is_placeholder) || pattern.contains('/') {
        return None;
    }
    let (integer, fraction) = match digits.split_once('.') {
        Some((integer, fraction)) => (integer, Some(fraction)),
        None => (digits, None),
    };
    if !integer.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }

    let mut left: Vec<char> = integer.trim_start_matches('0').chars().collect();
    let mut placeholders_left = integer_pattern
        .chars()
        .filter(|c| is_placeholder(*c))
        .count();
    let mut parts: Vec<String> = Vec::new();
    for c in integer_pattern.chars().rev() {
        if !is_placeholder(c) {
            parts.push(c.to_string());
            continue;
        }
        placeholders_left -= 1;
        let shown: String = if placeholders_left == 0 {
            left.drain(..).collect()
        } else {
            left.pop().map(String::from).unwrap_or_default()
        };
        parts.push(if shown.is_empty() {
            match c {
                '0' => "0".to_string(),
                '?' => " ".to_string(),
                _ => String::new(),
            }
        } else {
            shown
        });
    }
    parts.reverse();
    let mut result = parts.concat();
    if let Some(fraction) = fraction {
        result.push('.');
        result.push_str(fraction);
    }
    Some(result)
}

/// Format `value` with a scientific format such as `0.00E+00`, `##0.0E+0`
/// or `0.0E-00`, or return `None` when `format` has no `E+`/`E-` code
/// outside quoted text.
///
/// Like Excel, the mantissa gets as many integer digits as the format has
/// placeholders before the decimal point, except that a `#` among several
/// integer placeholders makes the exponent a multiple of their count
/// (engineering notation: `##0.0E+0` shows 12345 as `12.3E+3`). `E+` always
/// shows the sign of the exponent and `E-` only a minus; the `0`s after it
/// set the minimum number of exponent digits.
fn format_as_scientific(value: f64, format: &str) -> Option<String> {
    let chars: Vec<char> = format.chars().collect();
    let mut in_quotes = false;
    let mut position = None;
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        if ch == '"' {
            in_quotes = !in_quotes;
        } else if !in_quotes {
            if ch == '\\' {
                i += 2;
                continue;
            }
            if matches!(ch, 'E' | 'e')
                && matches!(chars.get(i + 1), Some('+' | '-'))
                && matches!(chars.get(i + 2), Some('0' | '#'))
            {
                position = Some(i);
                break;
            }
        }
        i += 1;
    }
    let position = position?;

    let mantissa_format: String = chars[..position].iter().collect();
    let start = mantissa_format.find(['0', '#', '?', '.'])?;
    let prefix = scientific_literal(&mantissa_format[..start]);
    let codes: String = mantissa_format[start..]
        .chars()
        .filter(|c| matches!(c, '0' | '#' | '?' | '.'))
        .collect();
    let (integer_codes, fraction_codes) = codes.split_once('.').unwrap_or((&codes, ""));
    let integer_len = integer_codes.len();
    let integer_zeros = integer_codes.chars().filter(|&c| c == '0').count();
    let fraction_len = fraction_codes.len();
    let fraction_zeros = fraction_codes.chars().filter(|&c| c == '0').count();

    let exponent_format: String = chars[position + 2..].iter().collect();
    let exponent_len = exponent_format
        .chars()
        .take_while(|c| matches!(c, '0' | '#'))
        .count();
    let exponent_zeros = exponent_format
        .chars()
        .take(exponent_len)
        .filter(|&c| c == '0')
        .count();
    let suffix = scientific_literal(&exponent_format[exponent_len..]);

    let integer_len: i32 = num_traits::cast(integer_len).unwrap_or(1);
    let step = if integer_len > 1 && integer_codes.contains('#') {
        integer_len
    } else {
        1
    };
    let to_exponent = |magnitude: i32| {
        if step > 1 {
            magnitude.div_euclid(step) * step
        } else {
            magnitude - (integer_len - 1)
        }
    };
    let limit = 10f64.powi(if step > 1 { step } else { integer_len });

    let abs = value.abs();
    let mut magnitude: i32 = if abs == 0.0 {
        0
    } else {
        num_traits::cast(abs.log10().floor()).unwrap_or(0)
    };
    let mut exponent = if abs == 0.0 {
        0
    } else {
        to_exponent(magnitude)
    };
    let mut mantissa =
        round_decimal_string(&(abs / 10f64.powi(exponent)).to_string(), fraction_len);
    // Rounding can carry the mantissa to the next power of ten (9.996 with
    // two decimals), which then needs the next exponent.
    if abs != 0.0 && mantissa.parse::<f64>().unwrap_or(0.0) >= limit {
        magnitude += 1;
        exponent = to_exponent(magnitude);
        mantissa = round_decimal_string(&(abs / 10f64.powi(exponent)).to_string(), fraction_len);
    }

    let (integer, fraction) = mantissa.split_once('.').unwrap_or((&mantissa, ""));
    let integer = if integer == "0" && integer_zeros == 0 {
        ""
    } else {
        integer
    };
    let mut fraction = fraction.to_string();
    while fraction.len() > fraction_zeros && fraction.ends_with('0') {
        fraction.pop();
    }

    let mut result = String::new();
    if value < 0.0 && mantissa.bytes().any(|b| matches!(b, b'1'..=b'9')) {
        result.push('-');
    }
    result.push_str(&prefix);
    result.push_str(integer);
    if codes.contains('.') {
        result.push('.');
        result.push_str(&fraction);
    }
    result.push(chars[position]);
    if exponent < 0 {
        result.push('-');
    } else if chars[position + 1] == '+' {
        result.push('+');
    }
    let digits = exponent.unsigned_abs().to_string();
    if digits.len() < exponent_zeros {
        result.push_str(&"0".repeat(exponent_zeros - digits.len()));
    }
    result.push_str(&digits);
    result.push_str(&suffix);
    Some(result)
}

/// The text a piece of a scientific format shows: quoted text without its
/// quotes, escaped characters, and a space for each skip-width placeholder.
fn scientific_literal(literal: &str) -> String {
    let mut text = String::with_capacity(literal.len());
    let mut chars = literal.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => {}
            '\\' => text.extend(chars.next()),
            '*' => {
                chars.next();
            }
            _ => text.push(ch),
        }
    }
    replace_skip_width_placeholders(&text)
}

/// Split a formatted number into the minus sign Excel shows and the rest.
/// The sign is dropped when every digit is zero: the value was rounded to
/// zero and Excel shows it without a sign.
fn split_shown_sign(value: &str) -> (&str, &str) {
    match value.strip_prefix('-') {
        Some(rest) if rest.bytes().any(|b| matches!(b, b'1'..=b'9')) => ("-", rest),
        Some(rest) => ("", rest),
        None => ("", value),
    }
}

/// Replace Excel skip-width placeholders (`_` followed by a mimicked
/// character) with a plain space, which is how they render in practice.
fn replace_skip_width_placeholders(literal: &str) -> String {
    let mut result = String::with_capacity(literal.len());
    let mut chars = literal.chars();
    while let Some(ch) = chars.next() {
        if ch == '_' {
            if chars.next().is_some() {
                result.push(' ');
            }
        } else {
            result.push(ch);
        }
    }
    result
}

/// Count the `0` placeholders in the integer part of the first number in
/// `format`: Excel pads the integer part to that many digits (`00000` shows
/// 501 as 00501), while `#` only shows significant digits.
fn min_integer_digits(format: &str) -> usize {
    format
        .chars()
        .skip_while(|c| !matches!(c, '0' | '#'))
        .take_while(|c| matches!(c, '0' | '#' | ','))
        .filter(|&c| c == '0')
        .count()
}

/// Count the `0` placeholders after the decimal point of the first number in
/// `format`, or `None` when it has no decimal point. The `#` placeholders after
/// them only show significant digits: `0.0#` shows 1.5 as 1.5 and 1.25 as 1.25.
fn min_fraction_digits(format: &str) -> Option<usize> {
    let mut chars = format
        .chars()
        .skip_while(|c| !matches!(c, '0' | '#' | '.'))
        .skip_while(|c| matches!(c, '0' | '#' | ','));
    if chars.next() != Some('.') {
        return None;
    }
    Some(
        chars
            .take_while(|c| matches!(c, '0' | '#'))
            .filter(|&c| c == '0')
            .count(),
    )
}

/// Drop the digits that only `#` placeholders stand for when they carry no
/// value: trailing fractional zeros beyond `min_fraction_digits`, and a lone
/// integer zero when the integer part has no `0` placeholder. Excel shows 0.5
/// as `.5` in `#.##` and 0 as nothing in `#,###`; the decimal point stays.
fn drop_insignificant_digits(
    value: &str,
    min_integer_digits: usize,
    min_fraction_digits: Option<usize>,
) -> String {
    let (sign, digits) = value.split_at(usize::from(value.starts_with('-')));
    let (int_part, frac_part) = match digits.split_once('.') {
        Some((int_part, frac_part)) => (int_part, Some(frac_part)),
        None => (digits, None),
    };
    let int_part = if min_integer_digits == 0 && int_part == "0" {
        ""
    } else {
        int_part
    };
    match (frac_part, min_fraction_digits) {
        (Some(frac), Some(min)) => {
            let kept = frac.trim_end_matches('0');
            let kept = if kept.len() < min { &frac[..min] } else { kept };
            format!("{sign}{int_part}.{kept}")
        }
        (Some(frac), None) => format!("{sign}{int_part}.{frac}"),
        (None, _) => format!("{sign}{int_part}"),
    }
}

fn format_straight_numeric_value(
    value: &str,
    _format: &str,
    matches: &[String],
    use_thousands: bool,
    min_integer_digits: usize,
    min_fraction_digits: Option<usize>,
    _number_regex: &str,
) -> String {
    let empty = String::new();
    let right = matches.get(3).unwrap_or(&empty);

    // Excel rounds the decimal display value half away from zero to the
    // format's fractional width. Work on the decimal string directly:
    // routing ties back through binary floats corrupts them
    // (39.105 * 100 = 3910.4999… would round down).
    let value = round_decimal_string(value, right.len());
    let (sign, digits) = value.split_at(usize::from(value.starts_with('-')));
    let integer_len = digits.find('.').unwrap_or(digits.len());
    let value = if integer_len < min_integer_digits {
        format!(
            "{sign}{}{digits}",
            "0".repeat(min_integer_digits - integer_len)
        )
    } else {
        value
    };
    let value = drop_insignificant_digits(&value, min_integer_digits, min_fraction_digits);

    if use_thousands {
        return group_thousands(&value);
    }
    value
}

/// Format a value as the `General` format shows it: up to 11 characters, not
/// counting the minus sign. Decimals are rounded to fit, and a number that
/// does not fit is shown in scientific notation with up to six digits.
pub(crate) fn format_as_general(value: f64) -> String {
    const MAX_LEN: usize = 11;

    let text = value.to_string();
    if !value.is_finite() {
        return text;
    }
    let digits = text.trim_start_matches('-');
    if digits.len() <= MAX_LEN {
        return text;
    }

    let abs = value.abs();
    if abs >= 1e-10 {
        let decimals = if abs < 1e-4 {
            // Only drops binary noise: a small number with more digits than
            // fit is not rounded but shown in scientific notation.
            12
        } else {
            let integer_len = digits.find('.').unwrap_or(digits.len());
            (MAX_LEN - 1).saturating_sub(integer_len)
        };
        let rounded = round_decimal_string(&text, decimals);
        let rounded = trim_fraction_zeros(&rounded);
        if rounded.trim_start_matches('-').len() <= MAX_LEN {
            return rounded.to_string();
        }
    }

    let scientific = format!("{value:e}");
    let Some((mantissa, exponent)) = scientific.split_once('e') else {
        return text;
    };
    let mut exponent = exponent.parse::<i32>().unwrap_or(0);
    let rounded = round_decimal_string(mantissa, 5);
    let mut mantissa = trim_fraction_zeros(&rounded);
    // 9.999999 rounds to 10, which is 1 with the next exponent
    if let Some(carried) = mantissa.strip_suffix("10") {
        mantissa = if carried.is_empty() { "1" } else { "-1" };
        exponent += 1;
    }
    format!("{mantissa}E{exponent:+03}")
}

/// Drop the trailing zeros of a fraction, and the decimal point if nothing is
/// left after it.
fn trim_fraction_zeros(value: &str) -> &str {
    if value.contains('.') {
        value.trim_end_matches('0').trim_end_matches('.')
    } else {
        value
    }
}

/// Round a plain decimal string (as produced by `f64::to_string`) to
/// `decimals` fractional digits, half away from zero, in pure decimal
/// arithmetic. Zero-pads when the value has fewer fractional digits than the
/// format asks for. Falls back to float formatting for exponent notation.
pub(crate) fn round_decimal_string(value: &str, decimals: usize) -> String {
    if value.contains(['e', 'E']) {
        let parsed = value.parse::<f64>().unwrap_or(0.0);
        return format!("{parsed:.decimals$}");
    }

    let (sign, digits) = match value.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", value),
    };
    let (int_part, frac_part) = digits.split_once('.').unwrap_or((digits, ""));

    if frac_part.len() <= decimals {
        let mut result = format!("{sign}{int_part}");
        if decimals > 0 {
            result.push('.');
            result.push_str(frac_part);
            result.push_str(&"0".repeat(decimals - frac_part.len()));
        }
        return result;
    }

    let mut kept: Vec<u8> = int_part
        .bytes()
        .chain(frac_part.bytes().take(decimals))
        .map(|b| b - b'0')
        .collect();
    if frac_part.as_bytes()[decimals] >= b'5' {
        let mut carry = 1u8;
        for digit in kept.iter_mut().rev() {
            *digit += carry;
            carry = *digit / 10;
            *digit %= 10;
            if carry == 0 {
                break;
            }
        }
        if carry > 0 {
            kept.insert(0, carry);
        }
    }

    let all: String = kept.iter().map(|d| char::from(b'0' + d)).collect();
    let split_at = all.len() - decimals;
    let int_digits = all[..split_at].trim_start_matches('0');
    let int_digits = if int_digits.is_empty() {
        "0"
    } else {
        int_digits
    };
    let mut result = format!("{sign}{int_digits}");
    if decimals > 0 {
        result.push('.');
        result.push_str(&all[split_at..]);
    }
    result
}

/// Insert comma group separators into the integer part of a plain decimal
/// string, preserving sign and fraction. String-based so values beyond the
/// integer range keep their digits.
pub(crate) fn group_thousands(value: &str) -> String {
    let (sign, digits) = match value.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", value),
    };
    let (int_part, frac_part) = match digits.split_once('.') {
        Some((int_part, frac_part)) => (int_part, Some(frac_part)),
        None => (digits, None),
    };

    let mut grouped = String::with_capacity(int_part.len() + int_part.len() / 3);
    for (index, ch) in int_part.chars().enumerate() {
        if index > 0 && (int_part.len() - index) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(ch);
    }

    match frac_part {
        Some(frac) => format!("{sign}{grouped}.{frac}"),
        None => format!("{sign}{grouped}"),
    }
}

#[allow(dead_code)]
fn merge_complex_number_format_masks(numbers: &[&str], masks: &[String]) -> Vec<String> {
    let mut decimal_count = numbers[1].len();
    let mut post_decimal_masks: Vec<&str> = Vec::new();

    for mask in masks.iter().rev() {
        post_decimal_masks.push(mask);
        decimal_count -= mask.clone().len();
        if decimal_count == 0 {
            break;
        }
    }

    post_decimal_masks.reverse();
    vec![masks.join("."), post_decimal_masks.join(".")]
}

#[allow(dead_code)]
fn process_complex_number_format_mask(number: f64, mask: &str) -> String {
    let mut result = number.to_string();
    let re = compile_regex!(r"0+");
    let mut masking_blocks: Vec<(&str, usize)> = Vec::new();
    let mut masking_str: Vec<&str> = Vec::new();
    let mut masking_beg: Vec<usize> = Vec::new();
    for ite in re.captures(mask).ok().flatten().unwrap().iter() {
        masking_str.push(ite.unwrap().as_str());
    }
    for pos in re.captures(mask).ok().flatten().unwrap().iter() {
        let beg = pos.unwrap().start();
        masking_beg.push(beg);
    }
    for i in 0..masking_str.len() {
        masking_blocks.push((masking_str.get(i).unwrap(), *masking_beg.get(i).unwrap()));
    }
    let mut mask = mask.to_string();

    if masking_blocks.len() > 1 {
        let mut number = number;
        let mut offset: usize = 0;
        for (block, pos) in masking_blocks.iter().rev() {
            let divisor = format!("{}{}", 1, block).parse::<f64>().unwrap_or(1.0);
            let size = block.len();
            offset = *pos;

            let block_value = format!("{:0width$}", (number % divisor), width = size);

            number /= divisor;
            let from: String = mask.chars().skip(offset).take(size).collect();
            mask = mask.replace(&from, &block_value);
        }
        if number > 0f64 {
            let from: String = mask.chars().skip(offset).collect();
            mask = mask.replace(&from, &number.to_string());
        }
        result = mask;
    }
    result
}

#[allow(dead_code)]
fn complex_number_format_mask(number: f64, mask: &str, split_on_point: bool) -> String {
    let sign = number < 0.0;
    let number = number.abs();

    if split_on_point && mask.contains('.') && number.to_string().contains('.') {
        let number_str = number.to_string();
        let numbers: Vec<&str> = number_str.split('.').collect();
        let mut masks: Vec<String> = mask.split('.').map(String::from).collect();
        if masks.len() > 2 {
            masks = merge_complex_number_format_masks(&numbers, &masks);
        }
        let result1 =
            complex_number_format_mask(numbers[0].parse::<f64>().unwrap_or(0.0), &masks[0], false);
        let result2 = complex_number_format_mask(
            numbers[1]
                .chars()
                .rev()
                .collect::<String>()
                .parse::<f64>()
                .unwrap_or(0.0),
            &masks[1].chars().rev().collect::<String>(),
            false,
        )
        .chars()
        .rev()
        .collect::<String>();

        return format!("{}{}.{}", if sign { "-" } else { "" }, result1, result2);
    }

    let result = process_complex_number_format_mask(number, mask);
    format!("{}{}", if sign { "-" } else { "" }, result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_as_number_keeps_quoted_literal_suffix() {
        // #,##0.00" €" printed only the bare number, dropping the currency
        // suffix Excel renders after the digits.
        assert_eq!(format_as_number(1240.0, "#,##0.00\" €\""), "1,240.00 €");
        assert_eq!(format_as_number(187.55, "#,##0.00\" €\""), "187.55 €");
    }

    #[test]
    fn format_as_number_keeps_literal_prefix() {
        assert_eq!(format_as_number(39.15, "€ 0.00"), "€ 39.15");
        assert_eq!(format_as_number(39.15, "$0.00"), "$39.15");
    }

    #[test]
    fn format_as_number_wraps_parenthesized_sections() {
        assert_eq!(format_as_number(1234.0, "(#,##0)"), "(1,234)");
    }

    #[test]
    fn format_as_number_rounds_half_away_from_zero() {
        // Excel rounds display values; truncating turned 107310.6 into 107,310.
        assert_eq!(format_as_number(107_310.6, "#,##0"), "107,311");
        assert_eq!(format_as_number(12.5, "0"), "13");
        assert_eq!(format_as_number(-12.5, "0"), "-13");
        assert_eq!(format_as_number(99999.5, "0"), "100000");
    }

    #[test]
    fn format_as_number_pads_decimals_to_format_width() {
        // 39.1 with a two-decimal format printed "39.100" (the fractional
        // digits were multiplied instead of zero-padded).
        assert_eq!(format_as_number(39.1, "0.00"), "39.10");
        assert_eq!(format_as_number(2229.7, "#,##0.00"), "2,229.70");
        assert_eq!(format_as_number(84.2, "0.00"), "84.20");
        assert_eq!(format_as_number(39.0, "0.00"), "39.00");
    }

    #[test]
    fn format_as_number_rounds_excess_decimals() {
        assert_eq!(format_as_number(39.105, "0.00"), "39.11");
        assert_eq!(format_as_number(0.125, "0.00"), "0.13");
        assert_eq!(format_as_number(1.005, "0.00"), "1.01");
        assert_eq!(format_as_number(57.67, "0.00"), "57.67");
    }

    #[test]
    fn format_as_number_keeps_currency_prefix() {
        assert_eq!(format_as_number(39.1, "$0.00"), "$39.10");
        assert_eq!(format_as_number(107_310.6, "$#,##0"), "$107,311");
    }

    #[test]
    fn format_as_number_pads_integer_to_zero_placeholders() {
        // A ZIP code format: 501 printed as "501", losing the leading zeros.
        assert_eq!(format_as_number(501.0, "00000"), "00501");
        assert_eq!(format_as_number(1.0, "0000"), "0001");
        assert_eq!(format_as_number(5.5, "000.00"), "005.50");
        assert_eq!(format_as_number(-7.0, "000"), "-007");
        assert_eq!(format_as_number(5.0, "#,##0"), "5");
    }

    #[test]
    fn format_as_number_thousands_grouping_survives_rounding() {
        assert_eq!(format_as_number(999_999.5, "#,##0"), "1,000,000");
        assert_eq!(format_as_number(1_234_567.891, "#,##0.00"), "1,234,567.89");
        assert_eq!(format_as_number(-1234.5, "#,##0"), "-1,235");
    }
}
