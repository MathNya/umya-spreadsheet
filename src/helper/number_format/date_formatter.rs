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
    // `mmmmm` (first letter of the month) and longer runs were already
    // handled by `replace_month_names`.
    // full month name
    ("mmmm", "%B"),
    // short month name
    ("mmm", "%b"),
    // `m` and `mm` that are minutes were already written as `%-M` and `%M`
    // by `replace_minutes`, so the ones left here are the month.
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
    // `s` and `ss` were already written as `%-S` and `%S` by
    // `replace_seconds`.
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

    // `ss.00` shows the fraction of the second, so the time is rounded to the
    // last digit shown and split before the other codes are read.
    let (value, milliseconds) = split_second_fraction(value, fraction_digits(&format));

    let date_obj = excel_to_date_time_jiff(value);
    let month_letter: String = date_obj
        .strftime("%B")
        .to_string()
        .chars()
        .take(1)
        .collect();

    // Excel writes the AM/PM marker with the letters of the format (AM/PM
    // gives PM, am/pm gives pm, A/P gives P), so put that text in as a quoted
    // literal before the format is lowercased.
    let (format, twelve_hour) = replace_am_pm(&format, date_obj.hour() >= 12);

    // OpenOffice.org uses upper-case number formats, e.g. 'YYYY', convert to
    // lower-case;    but we don't want to change any quoted strings
    let re = compile_regex!(r#"(?:^|")([^"]*)(?:$|")"#);
    let format = re.replace_all(&format, |caps: &Captures| {
        let caps_string = caps.get(0).unwrap().as_str();
        caps_string.to_lowercase()
    });

    // Tell the minutes from the month before the codes are replaced below.
    let mut format: Cow<'_, str> = Cow::Owned(replace_minutes(&format));

    // Only process the non-quoted blocks for date format characters
    let blocks = format.split('"');
    let mut converted_blocks: Vec<String> = Vec::new();
    for (i, block) in blocks.enumerate() {
        let mut block = block.to_string();
        if i % 2 == 0 {
            // `[h]`, `[mm]` and `[ss]` show the elapsed hours, minutes or
            // seconds of the value. Put the number in before the codes below
            // run, or `mm` in `[mm]` would be read as the month.
            block = replace_elapsed(&block, value, milliseconds);
            block = replace_month_names(&block);
            block = replace_seconds(&block, milliseconds);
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
            // Put the letter in last, or the codes above would read the `D`
            // of December as the day.
            block = block.replace(MONTH_LETTER, &month_letter);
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
/// `[ss].00` also shows the fraction of the second.
#[cfg(feature = "jiff")]
fn replace_elapsed(block: &str, value: f64, milliseconds: i64) -> String {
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
            if unit == 1 {
                let zeros = leading_fraction(rest);
                push_fraction(&mut result, milliseconds, zeros);
                rest = &rest[zeros + usize::from(zeros > 0)..];
            }
        } else {
            result.push('[');
            rest = after;
        }
    }
    result.push_str(rest);
    result
}

/// Stands for the first letter of the month until the other codes are replaced.
#[cfg(feature = "jiff")]
const MONTH_LETTER: &str = "\u{1}";

/// Replace each run of five `m` in `block` with [`MONTH_LETTER`], and each
/// longer run with `mmmm`: Excel shows `mmmmm` as the first letter of the
/// month (`M` for March) and six or more as the full name.
#[cfg(feature = "jiff")]
fn replace_month_names(block: &str) -> String {
    let mut result = String::with_capacity(block.len());
    let mut rest = block;
    while let Some(start) = rest.find('m') {
        result.push_str(&rest[..start]);
        let run = rest[start..].bytes().take_while(|&b| b == b'm').count();
        result.push_str(match run {
            5 => MONTH_LETTER,
            6.. => "mmmm",
            _ => &rest[start..start + run],
        });
        rest = &rest[start + run..];
    }
    result.push_str(rest);
    result
}

/// Replace each run of `s` in `block` with the seconds: Excel shows `s` without
/// a leading zero (`5`) and `ss` or a longer run with one (`05`). An `s` after
/// `\`, `_` or `*` is literal text and is left as it is. A point and zeros
/// right after the code (`ss.00`) show the fraction of the second.
#[cfg(feature = "jiff")]
fn replace_seconds(block: &str, milliseconds: i64) -> String {
    let mut result = String::with_capacity(block.len());
    let mut chars = block.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\\' | '_' | '*' => {
                result.push(ch);
                if let Some(next) = chars.next() {
                    result.push(next);
                }
            }
            's' => {
                let mut run = 1;
                while chars.next_if_eq(&'s').is_some() {
                    run += 1;
                }
                result.push_str(if run == 1 { "%-S" } else { "%S" });
                let zeros = leading_fraction(&chars.clone().collect::<String>());
                push_fraction(&mut result, milliseconds, zeros);
                if zeros > 0 {
                    chars.nth(zeros);
                }
            }
            _ => result.push(ch),
        }
    }
    result
}

/// The number of zeros after the point if `rest` starts with a fraction such as
/// `.00`, or 0.
#[cfg(feature = "jiff")]
fn leading_fraction(rest: &str) -> usize {
    rest.strip_prefix('.')
        .map_or(0, |zeros| zeros.bytes().take_while(|&b| b == b'0').count())
}

/// The largest number of fraction digits that a second code of `format` shows.
#[cfg(feature = "jiff")]
fn fraction_digits(format: &str) -> usize {
    let mut digits = 0;
    let mut in_quotes = false;
    let mut chars = format.char_indices();
    while let Some((i, ch)) = chars.next() {
        match ch {
            '"' => in_quotes = !in_quotes,
            '\\' | '_' | '*' if !in_quotes => {
                chars.next();
            }
            's' | 'S' if !in_quotes => {
                let rest = &format[i + 1..];
                let rest = rest.strip_prefix(']').unwrap_or(rest);
                digits = digits.max(leading_fraction(rest));
            }
            _ => {}
        }
    }
    digits
}

/// Split `value` into the days up to the whole second, and the milliseconds
/// after it. The time is rounded to `digits` digits, three at most as in Excel.
/// Without digits the value is returned as it is.
#[cfg(feature = "jiff")]
fn split_second_fraction(value: f64, digits: usize) -> (f64, i64) {
    if digits == 0 {
        return (value, 0);
    }
    let step = [100, 10, 1][digits.min(3) - 1];
    let steps: i64 = cast((value * 86_400_000.0 / f64::from(step)).round()).unwrap_or_default();
    let milliseconds = steps * i64::from(step);
    let seconds: f64 = cast(milliseconds.div_euclid(1000)).unwrap_or_default();
    (seconds / 86_400.0, milliseconds.rem_euclid(1000))
}

/// Write a point and the first `digits` digits of `milliseconds`.
#[cfg(feature = "jiff")]
fn push_fraction(result: &mut String, milliseconds: i64, digits: usize) {
    if digits > 0 {
        let fraction = format!("{milliseconds:03}");
        result.push('.');
        result.push_str(&format!("{fraction:0<digits$}")[..digits]);
    }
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

/// Write each `m` or `mm` of `format` (lower case) that Excel reads as
/// minutes as `%-M` or `%M`, and leave the ones that are the month.
///
/// Excel reads `m` and `mm` as minutes when they come after an hour code
/// (`h`, `[h]`), or after a second code that is not already the seconds of
/// earlier minutes, with only date codes or literal text in between
/// (`h "h" mm`, `hhmm`, `h yyyy mm`, `ss mm`), or when the next code is a
/// second code (`mm ss`, `m "x" s`). That hour or second is then used up, so
/// in `h:mm mm` the second `mm` is the month again. `mmm` and longer are
/// always the month name.
#[cfg(feature = "jiff")]
fn replace_minutes(format: &str) -> String {
    #[derive(Clone, Copy, PartialEq)]
    enum Code {
        Hour,
        Minute,
        Second,
        // `m` or `mm`: the month unless it turns out to be minutes.
        MonthOrMinute,
        // Any other date code: year, day, era, month name.
        Date,
    }

    let mut codes: Vec<(Code, usize, usize)> = Vec::new();
    let mut chars = format.char_indices().peekable();
    while let Some((start, ch)) = chars.next() {
        match ch {
            '"' => {
                for (_, c) in chars.by_ref() {
                    if c == '"' {
                        break;
                    }
                }
            }
            '\\' | '_' | '*' => {
                chars.next();
            }
            '[' => {
                let mut inner = String::new();
                for (_, c) in chars.by_ref() {
                    if c == ']' {
                        break;
                    }
                    inner.push(c);
                }
                let first = inner.chars().next();
                if inner.chars().all(|c| Some(c) == first) {
                    match first {
                        Some('h') => codes.push((Code::Hour, start, start)),
                        Some('m') => codes.push((Code::Minute, start, start)),
                        Some('s') => codes.push((Code::Second, start, start)),
                        _ => {}
                    }
                }
            }
            'h' | 'm' | 's' | 'y' | 'd' | 'e' | 'g' | 'b' => {
                let mut end = start + 1;
                while let Some(&(i, c)) = chars.peek() {
                    if c != ch {
                        break;
                    }
                    end = i + 1;
                    chars.next();
                }
                let code = match ch {
                    'h' => Code::Hour,
                    's' => Code::Second,
                    'm' if end - start <= 2 => Code::MonthOrMinute,
                    _ => Code::Date,
                };
                codes.push((code, start, end));
            }
            _ => {}
        }
    }

    let mut minutes: Vec<(usize, usize)> = Vec::new();
    // An hour or second code that has no minutes next to it yet.
    let mut waiting = false;
    let mut last_time: Option<Code> = None;
    for (i, &(code, start, end)) in codes.iter().enumerate() {
        match code {
            Code::Hour => {
                waiting = true;
                last_time = Some(Code::Hour);
            }
            Code::Second => {
                waiting = last_time != Some(Code::Minute);
                last_time = Some(Code::Second);
            }
            Code::Minute => {
                waiting = false;
                last_time = Some(Code::Minute);
            }
            Code::MonthOrMinute => {
                let second_next = matches!(codes.get(i + 1), Some((Code::Second, _, _)));
                if waiting || second_next {
                    minutes.push((start, end));
                    waiting = false;
                    last_time = Some(Code::Minute);
                }
            }
            Code::Date => {}
        }
    }

    let mut result = String::with_capacity(format.len() + minutes.len());
    let mut done = 0;
    for (start, end) in minutes {
        result.push_str(&format[done..start]);
        result.push_str(if end - start == 1 { "%-M" } else { "%M" });
        done = end;
    }
    result.push_str(&format[done..]);
    result
}
