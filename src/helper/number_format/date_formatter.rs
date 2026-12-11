use std::borrow::Cow;

use fancy_regex::Captures;
#[cfg(feature = "jiff")]
use num_traits::cast;

#[cfg(feature = "jiff")]
use crate::helper::date::{
    excel_to_date_time_jiff,
    excel_to_date_time_parts,
};
use crate::helper::utils::compile_regex;

const DATE_FORMAT_REPLACEMENTS: &[(&str, &str)] = &[
    // first remove escapes related to non-format characters
    ("\\", ""),
    // Era - no rust equivalent
    ("ggge", "%Y"),
    // 4-digit year
    ("e", "%Y"),
    ("yyyy", "%Y"),
    // 2-digit year
    ("yy", "%y"),
    // first letter of month - no rust equivalent
    ("mmmmm", "%b"),
    // full month name
    ("mmmm", "%B"),
    // short month name
    ("mmm", "%b"),
    // mm is minutes if time, but can also be month w/leading zero
    // so we try to identify times be the inclusion of a : separator in the mask
    // It isn't perfect, but the best way I know how
    (":mm", ":%M"),
    ("mm:", "%M:"),
    // month leading zero (first)
    ("mm", "MM"),
    // month no leading zero
    ("m", "%-m"),
    // month leading zero (second)
    ("MM", "%m"),
    // full day of week name
    ("dddd", "%A"),
    // short day of week name
    ("ddd", "%a"),
    // days leading zero (first)
    ("dd", "D"),
    // days no leading zero
    ("d", "%-d"),
    // days leading zero (second)
    ("D", "%d"),
    // seconds
    ("ss", "%S"),
    // fractional seconds
    (".s", "%f"),
];

const DATE_FORMAT_REPLACEMENTS_24: &[(&str, &str)] = &[("hh", "%H"), ("h", "%-H")];

const DATE_FORMAT_REPLACEMENTS_12: &[(&str, &str)] = &[("hh", "%I"), ("h", "%-I")];

#[cfg(feature = "jiff")]
pub(crate) fn format_as_date(value: f64, format: &str) -> Cow<'_, str> {
    let format = Cow::Borrowed(format);

    // strip off first part containing e.g. [$-F800] or [$USD-409]
    // general syntax: [$<Currency string>-<language info>]
    // language info is in hexadecimal
    // strip off chinese part like [DBNum1][$-804]
    let re = compile_regex!(r"^(\[[0-9A-Za-z]*\])*(\[\$[A-Z]*-[0-9A-F]*\])");
    let format = re.replace_all(&format, r"");

    let date_obj = excel_to_date_time_jiff(value);

    // Excel writes the AM/PM marker with the letters of the format (AM/PM
    // gives PM, am/pm gives pm, A/P gives P), so put that text in as a quoted
    // literal before the format is lowercased.
    let (format, twelve_hour) = replace_am_pm(&format, date_obj.hour() >= 12);

    // OpenOffice.org uses upper-case number formats, e.g. 'YYYY', convert to
    // lower-case;    but we don't want to change any quoted strings
    let re = compile_regex!(r#"(?:^|")([^"]*)(?:$|")"#);
    let mut format = re.replace_all(&format, |caps: &Captures| {
        let caps_string = caps.get(0).unwrap().as_str();
        caps_string.to_lowercase()
    });

    // Only process the non-quoted blocks for date format characters
    let blocks = format.split('"');
    let mut converted_blocks: Vec<String> = Vec::new();
    for (i, block) in blocks.enumerate() {
        let mut block = block.to_string();
        if i % 2 == 0 {
            // `[h]`, `[mm]` and `[ss]` show the elapsed hours, minutes or
            // seconds of the value. Put the number in before the codes below
            // run, or `mm` in `[mm]` would be read as the month.
            block = replace_elapsed(&block, value);
            for (before, after) in DATE_FORMAT_REPLACEMENTS {
                block = block.replace(before, after);
            }
            if twelve_hour {
                for (before, after) in DATE_FORMAT_REPLACEMENTS_12 {
                    block = block.replace(before, after);
                }
            } else {
                // 24-hour time format
                for (before, after) in DATE_FORMAT_REPLACEMENTS_24 {
                    block = block.replace(before, after);
                }
            }
        }
        converted_blocks.push(block);
    }
    format = Cow::Owned(converted_blocks.join(r""));

    // escape any quoted characters so that DateTime format() will render them
    // correctly
    let re = compile_regex!(r#""(.*)""#);
    let format = re.replace_all(&format, |caps: &Captures| {
        let caps_string = caps.get(0).unwrap().as_str();
        caps_string.to_lowercase()
    });

    Cow::Owned(date_obj.strftime(format.as_bytes()).to_string())
}

/// Replace each elapsed-time code of `block` (`[h]`, `[hh]`, `[m]`, `[mm]`,
/// `[s]`, `[ss]`, lower case) with the whole hours, minutes or seconds in
/// `value` days, padded with zeros to the number of letters like Excel does.
#[cfg(feature = "jiff")]
fn replace_elapsed(block: &str, value: f64) -> String {
    use std::fmt::Write;

    let mut result = String::with_capacity(block.len());
    let mut rest = block;
    while let Some(start) = rest.find('[') {
        result.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let code = after.find(']').map(|end| &after[..end]).filter(|code| {
            matches!(code.as_bytes().first(), Some(b'h' | b'm' | b's'))
                && code.bytes().all(|b| b == code.as_bytes()[0])
        });
        if let Some(code) = code {
            let unit = match code.as_bytes()[0] {
                b'h' => 3600,
                b'm' => 60,
                _ => 1,
            };
            let width = code.len();
            // Writing to a `String` cannot fail.
            let _ = write!(result, "{:0width$}", elapsed_seconds(value) / unit);
            rest = &after[code.len() + 1..];
        } else {
            result.push('[');
            rest = after;
        }
    }
    result.push_str(rest);
    result
}

/// Whole seconds in `value` days. The time is rounded to the second first,
/// like [`excel_to_date_time_jiff`] does for the minutes and seconds, so
/// `1.9999999` gives 48 hours and not 47.
#[cfg(feature = "jiff")]
fn elapsed_seconds(value: f64) -> i64 {
    let (_, days, time) = excel_to_date_time_parts(value);
    let seconds: i64 = cast((time * (24.0 * 60.0 * 60.0)).round())
        .expect("this cast should never fail because `time` should be a value between 0 and 1");
    days * 24 * 60 * 60 + seconds
}

/// Replace each `AM/PM` or `A/P` outside quotes with the quoted half that
/// applies, keeping the letter case of the format. The second value is true
/// when the format had such a marker and so uses the 12-hour clock.
#[cfg(feature = "jiff")]
fn replace_am_pm(format: &str, is_pm: bool) -> (String, bool) {
    let mut result = String::with_capacity(format.len());
    let mut found = false;
    let mut in_quotes = false;
    let mut rest = format;
    while let Some(ch) = rest.chars().next() {
        if !in_quotes {
            let marker = [5, 3].into_iter().find_map(|len| {
                rest.get(..len).filter(|token| {
                    token.eq_ignore_ascii_case("am/pm") || token.eq_ignore_ascii_case("a/p")
                })
            });
            if let Some((am, pm)) = marker.and_then(|token| token.split_once('/')) {
                result.push('"');
                result.push_str(if is_pm { pm } else { am });
                result.push('"');
                rest = &rest[am.len() + 1 + pm.len()..];
                found = true;
                continue;
            }
        }
        if ch == '"' {
            in_quotes = !in_quotes;
        }
        result.push(ch);
        rest = &rest[ch.len_utf8()..];
    }
    (result, found)
}
