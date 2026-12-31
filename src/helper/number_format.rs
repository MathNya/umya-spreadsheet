mod date_formatter;
mod fraction_formatter;
mod number_formatter;
mod percentage_formatter;

use std::borrow::Cow;

use fancy_regex::{
    Matches,
    Regex,
};

use crate::{
    helper::utils::compile_regex,
    structs::NumberingFormat,
};

pub struct Split<'r, 't> {
    finder: Matches<'r, 't>,
    last:   usize,
}

#[inline]
#[must_use]
pub fn split<'r, 't>(regex: &'r Regex, text: &'t str) -> Split<'r, 't> {
    Split {
        finder: regex.find_iter(text),
        last:   0,
    }
}

impl<'t> Iterator for Split<'_, 't> {
    type Item = &'t str;

    fn next(&mut self) -> Option<Self::Item> {
        let text = self.finder.text();
        match self.finder.next() {
            Some(Ok(m)) => {
                let matched = &text[self.last..m.start()];
                self.last = m.end();
                Some(matched)
            }
            _ => {
                if self.last > text.len() {
                    None
                } else {
                    let s = &text[self.last..];
                    self.last = text.len() + 1;
                    Some(s)
                }
            }
        }
    }
}

pub fn get_escape_regex() -> &'static Regex {
    compile_regex!(r#"(\\\(((.)(?!((AM\/PM)|(A\/P)))|([^ ])))(?=(?:[^"]|"[^"]*")*$)"#)
}

pub fn get_section_regex() -> &'static Regex {
    compile_regex!(r#"(;)(?=(?:[^"]|"[^"]*")*$)"#)
}

pub fn get_date_time_regex() -> &'static Regex {
    compile_regex!(r#"(\[\$[A-Z]*-[0-9A-F]*\])*[hmsdyHMSDY](?=(?:[^"]|"[^"]*")*$)"#)
}

/// A locale bracket without a currency string, with a hexadecimal locale ID
/// (`[$-412]`) or a locale name (`[$-ko-KR]`, `[$-x-sysdate]`).
pub fn get_locale_bracket_regex() -> &'static Regex {
    compile_regex!(r#"\[\$-[0-9A-Za-z\-]*\](?=(?:[^"]|"[^"]*")*$)"#)
}

/// A currency bracket with a currency string, such as `[$₩-412]`,
/// `[$USD-409]` or `[$€]`. A bracket without one (`[$-412]`) only sets the
/// locale and does not match.
pub fn get_currency_bracket_regex() -> &'static Regex {
    compile_regex!(r#"\[\$([^\]\-]+)(?:-[0-9A-Za-z\-]*)?\](?=(?:[^"]|"[^"]*")*$)"#)
}

pub fn get_percent_dollar_regex() -> &'static Regex {
    compile_regex!(r#"(?<!\\)%(?=(?:[^"]|"[^"]*")*$)"#)
}

pub fn to_formatted_string<S: AsRef<str>, P: AsRef<str>>(value: S, format: P) -> String {
    let mut value: Cow<str> = Cow::Borrowed(value.as_ref());
    let format = Cow::Borrowed(format.as_ref());

    // is empty
    if value.is_empty() {
        return value.to_string();
    }
    // is numeric
    match &value.parse::<f64>() {
        // convert value
        Ok(val) if format == NumberingFormat::FORMAT_GENERAL => {
            return number_formatter::format_as_general(*val);
        }
        Ok(_) if format == NumberingFormat::FORMAT_TEXT => return value.to_string(),
        Err(_) => return format_as_text(&value, &format).unwrap_or_else(|| value.to_string()),
        _ => {}
    }

    let Ok(parsed_val) = value.parse::<f64>() else {
        return value.to_string();
    };

    // Inspect the selected raw section before escaped characters are rewritten.
    // This allows placeholder-free sections to retain their literal meaning.
    let raw_sections: Vec<&str> = split(get_section_regex(), &format).collect();
    let (_, raw_split_format, raw_split_value) = split_format(raw_sections, parsed_val);
    let general = raw_split_value
        .parse::<f64>()
        .map(number_formatter::format_as_general)
        .ok();
    if let Some(literal) = literal_only_section(&raw_split_format, general.as_deref()) {
        return literal;
    }

    // Convert any other escaped characters to quoted strings, e.g. (\T to "T")
    let mut format = get_escape_regex().replace_all(&format, r#""$0""#);

    // Get the sections, there can be up to four sections, separated with a
    // semi-colon (but only if not a quoted literal)
    let sections: Vec<&str> = split(get_section_regex(), &format).collect();
    let (_, split_format, split_value) = split_format(sections, parsed_val);
    format = Cow::Owned(split_format);
    value = Cow::Owned(split_value);

    // In Excel formats, "_" is used to add spacing,
    //    The following character indicates the size of the spacing, which we
    // can't do in HTML, so we just use a standard space
    let re = compile_regex!("_.");
    let format = re.replace_all(&format, " ");

    // A locale bracket such as `[$-412]`, `[$-ko-KR]` or `[$-x-sysdate]` only
    // selects the locale and shows nothing. Drop it here: the letters of a
    // locale name would otherwise be read as date codes (`d`, `s`, `y` ...)
    // or left in the output.
    let format = get_locale_bracket_regex().replace_all(&format, "");

    // Excel shows the currency string of a bracket like `[$₩-412]` where the
    // bracket stands (`₩1,234`). Turn it into a quoted literal so the date
    // and number paths keep it like other literal text, instead of dropping
    // it with the other square-bracketed codes.
    let format = get_currency_bracket_regex().replace_all(&format, r#""$1""#);

    // Let's begin inspecting the format and converting the value to a formatted
    // string

    //  Check for date/time characters in either letter case, as Excel reads
    //  `YYYY-MM-DD` like `yyyy-mm-dd`. Letters in quotes or in square brackets
    //  such as `[RED]` are not date codes.

    let reparsed = value.parse::<f64>().unwrap_or(0.0);

    if get_date_time_regex()
        .is_match(&format_codes(&format))
        .unwrap_or(false)
    {
        // datetime format
        value = date_formatter::format_as_date(reparsed, &format);
    } else if let Some(conv_format) = (format.starts_with('"') && format.ends_with('"'))
        .then(|| format.trim_matches('"').parse::<f64>().ok())
        .flatten()
    {
        value = Cow::Owned(conv_format.to_string());
    } else if get_percent_dollar_regex()
        .is_match(&format)
        .unwrap_or(false)
    {
        // % number format
        value = percentage_formatter::format_as_percentage(reparsed, &format);
    } else {
        value = number_formatter::format_as_number(reparsed, &format);
    }
    value.trim().to_string()
}

/// Format text with the text section of `format`, if it has one: the fourth
/// section, or the last section when it contains `@`. `@` shows the text, and
/// literals around it are kept, so `@" 님"` shows 홍길동 as `홍길동 님`.
/// Without a text section Excel shows text as it is, and `None` is returned.
fn format_as_text(value: &str, format: &str) -> Option<String> {
    let sections: Vec<&str> = split(get_section_regex(), format).collect();
    let section = match sections.as_slice() {
        [_, _, _, text] => *text,
        [.., last] if format_codes(last).contains('@') => *last,
        _ => return None,
    };

    let mut result = String::with_capacity(section.len() + value.len());
    let mut chars = section.chars();
    let mut in_quotes = false;
    while let Some(ch) = chars.next() {
        if in_quotes {
            if ch == '"' {
                in_quotes = false;
            } else {
                result.push(ch);
            }
            continue;
        }
        match ch {
            '"' => in_quotes = true,
            // An escaped character shows as it is. A fill character shows once:
            // this string formatter has no cell width.
            '\\' | '*' => result.extend(chars.next()),
            '_' => {
                chars.next();
                result.push(' ');
            }
            // Colours and other bracketed codes show nothing.
            '[' => {
                for control in chars.by_ref() {
                    if control == ']' {
                        break;
                    }
                }
            }
            '@' => result.push_str(value),
            _ => result.push(ch),
        }
    }
    Some(result)
}

/// Decode a section that contains literals but no value placeholder.
///
/// Excel uses these sections for displays such as a dash in place of zero:
/// `#,##0;[Red](#,##0);\-\ \ `. Quoted text and backslash escapes are
/// literal. `_x` becomes one space, while `*x` contributes one fill character
/// because this string formatter has no cell width. Value-dependent formats
/// stay on the existing date/number paths.
///
/// `General` outside quotes is replaced by `general`, the value as the
/// General format shows it, so a section such as `General" pcs"` keeps its
/// text around the value. Without `general` such a section is not decoded.
fn literal_only_section(format: &str, general: Option<&str>) -> Option<String> {
    if get_date_time_regex()
        .is_match(&format_codes(format))
        .unwrap_or(false)
    {
        return None;
    }

    let mut result = String::with_capacity(format.len());
    let mut chars = format.chars();
    let mut in_quotes = false;

    while let Some(ch) = chars.next() {
        if in_quotes {
            if ch == '"' {
                in_quotes = false;
            } else {
                result.push(ch);
            }
            continue;
        }

        match ch {
            '"' => in_quotes = true,
            '\\' | '*' => result.push(chars.next()?),
            '_' => {
                chars.next()?;
                result.push(' ');
            }
            '[' => {
                for control in chars.by_ref() {
                    if control == ']' {
                        break;
                    }
                }
            }
            '0' | '#' | '?' | '@' | '%' => return None,
            'G' | 'g' if is_general_rest(chars.as_str()) => {
                result.push_str(general?);
                chars.nth(5);
            }
            _ => result.push(ch),
        }
    }

    (!in_quotes).then_some(result)
}

/// The codes of a format section without its literal text: quoted text,
/// backslash-escaped characters, the character after `_` or `*`, and
/// square-bracketed codes (colours, conditions, `[DBNum1]`, `[$-412]`) are
/// removed, except the elapsed-time codes `[h]`, `[mm]` and `[ss]`. Letters of
/// those literals are not date codes.
fn format_codes(format: &str) -> String {
    let mut codes = String::with_capacity(format.len());
    let mut chars = format.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => {
                for quoted in chars.by_ref() {
                    if quoted == '"' {
                        break;
                    }
                }
            }
            '\\' | '_' | '*' => {
                chars.next();
            }
            '[' => {
                let inner: String = chars.by_ref().take_while(|&c| c != ']').collect();
                let elapsed = !inner.is_empty()
                    && inner
                        .chars()
                        .all(|c| c.eq_ignore_ascii_case(&inner.chars().next().unwrap_or(' ')))
                    && matches!(
                        inner.chars().next(),
                        Some('h' | 'H' | 'm' | 'M' | 's' | 'S')
                    );
                if elapsed {
                    codes.push_str(&inner);
                }
            }
            _ => codes.push(ch),
        }
    }
    codes
}

/// Whether `rest` starts with the remaining letters of `General` (in any
/// letter case), the character before it being `G` or `g`.
fn is_general_rest(rest: &str) -> bool {
    rest.get(..6)
        .is_some_and(|letters| letters.eq_ignore_ascii_case("eneral"))
}

fn split_format(sections: Vec<&str>, value: f64) -> (String, String, String) {
    let mut converted_sections: Vec<String> = Vec::new();

    // Extract the relevant section depending on whether number is positive,
    // negative, or zero? Text not supported yet.
    // Here is how the sections apply to various values in Excel:
    //   1 section:   [POSITIVE/NEGATIVE/ZERO/TEXT]
    //   2 sections:  [POSITIVE/ZERO/TEXT] [NEGATIVE]
    //   3 sections:  [POSITIVE/TEXT] [NEGATIVE] [ZERO]
    //   4 sections:  [POSITIVE] [NEGATIVE] [ZERO] [TEXT]
    let cnt: usize = sections.len();

    // format!("{}{}{}", "\\[(", Color::NAMED_COLORS.join("|"), ")\\]");
    let color_re = compile_regex!(r"\[(Black|White|Red|Green|Blue|Yellow|Magenta|Cyan)\]");
    let cond_re = compile_regex!(r"\[(>|>=|<|<=|=|<>)([+-]?\d+([.]\d+)?)\]");

    let mut colors = [""; 5];
    let mut condops = [""; 5];

    let mut condvals = ["0"; 5];
    sections.into_iter().enumerate().for_each(|(idx, section)| {
        let mut converted_section = section.to_string();

        // Process color matching
        if let Some(captures) = color_re.captures(section).ok().flatten() {
            let mut items = captures.iter().filter_map(|cap| cap.map(|c| c.as_str()));

            if let Some(first_item) = items.next() {
                colors[idx].clone_from(&first_item);
            }

            converted_section = color_re.replace_all(section, "").to_string();
        }

        // Process conditional matching
        if let Some(captures) = cond_re.captures(section).ok().flatten() {
            let mut items = captures
                .iter()
                .filter_map(|cap| cap.map(|c| c.as_str()))
                .skip(1);

            if let Some(v) = items.next() {
                condops[idx].clone_from(&v);
            }
            if let Some(v) = items.next() {
                condvals[idx].clone_from(&v);
            }

            converted_section = cond_re.replace_all(section, "").to_string();
        }

        converted_sections.insert(idx, converted_section);
    });

    let condval_one = condvals[0].parse::<f64>().unwrap_or(0.0);
    let condval_two = condvals[1].parse::<f64>().unwrap_or(0.0);
    let general = NumberingFormat::FORMAT_GENERAL.to_string();

    // The section for the value, and whether it shows a negative value without
    // the minus sign
    let (idx, hide_sign) = match cnt {
        1 if condops[0].is_empty() => (0, false),
        1 | 2 => {
            if split_format_compare(value, condops[0], condval_one, ">=", 0f64) {
                (0, condition_hides_sign(condops[0], condval_one))
            } else {
                (1, else_hides_sign(condops[0], condval_one))
            }
        }
        3 | 4 => {
            if split_format_compare(value, condops[0], condval_one, ">", 0f64) {
                (0, condition_hides_sign(condops[0], condval_one))
            } else if split_format_compare(value, condops[1], condval_two, "<", 0f64) {
                let hide_sign =
                    condops[1].is_empty() || condition_hides_sign(condops[1], condval_two);
                (1, hide_sign)
            } else {
                (2, false)
            }
        }
        _ => (0, false),
    };
    // Excel adds a `General` section to a single section with a condition
    let format = converted_sections.get(idx).unwrap_or(&general);
    let value = if hide_sign { value.abs() } else { value };
    (colors[idx].to_string(), format.clone(), value.to_string())
}

/// Whether a section shows a negative value that meets its condition without
/// the minus sign. Excel does so if only negative values can meet it.
fn condition_hides_sign(cond: &str, val: f64) -> bool {
    match cond {
        "<" => val <= 0.0,
        "<=" | "=" => val < 0.0,
        _ => false,
    }
}

/// The same as [`condition_hides_sign`] for the second of two sections, used
/// for the values that don't meet the condition of the first one.
fn else_hides_sign(cond: &str, val: f64) -> bool {
    match cond {
        "=" => false,
        "<>" => val < 0.0,
        _ => val <= 0.0,
    }
}

#[allow(clippy::float_cmp)]
fn split_format_compare(value: f64, cond: &str, val: f64, dfcond: &str, dfval: f64) -> bool {
    let mut check_cond = cond;
    let mut check_val = val;
    if cond.is_empty() {
        check_cond = dfcond;
        check_val = dfval;
    }
    match check_cond {
        ">" => return value > check_val,
        "<" => return value < check_val,
        "<=" => return value <= check_val,
        "<>" => return value != check_val,
        "=" => return value == check_val,
        _ => {}
    }
    value >= check_val
}

#[test]
fn test_to_formatted_string_date() {
    let value = String::from("45435"); // 2024/5/23
    assert_eq!(
        r"2024-05-23",
        to_formatted_string(&value, NumberingFormat::FORMAT_DATE_YYYYMMDD2)
    );
    assert_eq!(
        r"2024-05-23",
        to_formatted_string(&value, NumberingFormat::FORMAT_DATE_YYYYMMDD)
    );
    assert_eq!(
        r"23-05-2024",
        to_formatted_string(&value, NumberingFormat::FORMAT_DATE_DDMMYYYY)
    );
    assert_eq!(
        r"23/05/2024",
        to_formatted_string(&value, NumberingFormat::FORMAT_DATE_DDMMYYYYSLASH)
    );
    assert_eq!(
        r"23/5/24",
        to_formatted_string(&value, NumberingFormat::FORMAT_DATE_DMYSLASH)
    );
    assert_eq!(
        r"23-5-24",
        to_formatted_string(&value, NumberingFormat::FORMAT_DATE_DMYMINUS)
    );
    assert_eq!(
        r"23-5",
        to_formatted_string(&value, NumberingFormat::FORMAT_DATE_DMMINUS)
    );
    assert_eq!(
        r"5-24",
        to_formatted_string(&value, NumberingFormat::FORMAT_DATE_MYMINUS)
    );
    assert_eq!(
        r"05-23-24",
        to_formatted_string(&value, NumberingFormat::FORMAT_DATE_XLSX14)
    );
    assert_eq!(
        r"23-May-24",
        to_formatted_string(&value, NumberingFormat::FORMAT_DATE_XLSX15)
    );
    assert_eq!(
        r"23-May",
        to_formatted_string(&value, NumberingFormat::FORMAT_DATE_XLSX16)
    );
    assert_eq!(
        r"May-24",
        to_formatted_string(&value, NumberingFormat::FORMAT_DATE_XLSX17)
    );
    assert_eq!(
        r"5/23/24 0:00",
        to_formatted_string(&value, NumberingFormat::FORMAT_DATE_XLSX22)
    );
    assert_eq!(
        r"23/5/24 0:00",
        to_formatted_string(&value, NumberingFormat::FORMAT_DATE_DATETIME)
    );
    assert_eq!(
        r"12:00 AM",
        to_formatted_string(&value, NumberingFormat::FORMAT_DATE_TIME1)
    );
    assert_eq!(
        r"12:00:00 AM",
        to_formatted_string(&value, NumberingFormat::FORMAT_DATE_TIME2)
    );
    assert_eq!(
        r"0:00",
        to_formatted_string(&value, NumberingFormat::FORMAT_DATE_TIME3)
    );
    assert_eq!(
        r"0:00:00",
        to_formatted_string(&value, NumberingFormat::FORMAT_DATE_TIME4)
    );
    assert_eq!(
        r"00:00",
        to_formatted_string(&value, NumberingFormat::FORMAT_DATE_TIME5)
    );
    assert_eq!(
        r"0:00:00",
        to_formatted_string(&value, NumberingFormat::FORMAT_DATE_TIME6)
    );
    assert_eq!(
        r"0:00:00",
        to_formatted_string(&value, NumberingFormat::FORMAT_DATE_TIME8)
    );
    assert_eq!(
        r"2024/05/23",
        to_formatted_string(&value, NumberingFormat::FORMAT_DATE_YYYYMMDDSLASH)
    );

    let value = String::from("44349.211134259262"); // 2021/06/02 05:04:02
    assert_eq!(
        r"2021-06-02",
        to_formatted_string(&value, NumberingFormat::FORMAT_DATE_YYYYMMDD2)
    );
    assert_eq!(
        r"2021-06-02",
        to_formatted_string(&value, NumberingFormat::FORMAT_DATE_YYYYMMDD)
    );
    assert_eq!(
        r"02-06-2021",
        to_formatted_string(&value, NumberingFormat::FORMAT_DATE_DDMMYYYY)
    );
    assert_eq!(
        r"02/06/2021",
        to_formatted_string(&value, NumberingFormat::FORMAT_DATE_DDMMYYYYSLASH)
    );
    assert_eq!(
        r"2/6/21",
        to_formatted_string(&value, NumberingFormat::FORMAT_DATE_DMYSLASH)
    );
    assert_eq!(
        r"2-6-21",
        to_formatted_string(&value, NumberingFormat::FORMAT_DATE_DMYMINUS)
    );
    assert_eq!(
        r"2-6",
        to_formatted_string(&value, NumberingFormat::FORMAT_DATE_DMMINUS)
    );
    assert_eq!(
        r"6-21",
        to_formatted_string(&value, NumberingFormat::FORMAT_DATE_MYMINUS)
    );
    assert_eq!(
        r"06-02-21",
        to_formatted_string(&value, NumberingFormat::FORMAT_DATE_XLSX14)
    );
    assert_eq!(
        r"2-Jun-21",
        to_formatted_string(&value, NumberingFormat::FORMAT_DATE_XLSX15)
    );
    assert_eq!(
        r"2-Jun",
        to_formatted_string(&value, NumberingFormat::FORMAT_DATE_XLSX16)
    );
    assert_eq!(
        r"Jun-21",
        to_formatted_string(&value, NumberingFormat::FORMAT_DATE_XLSX17)
    );
    assert_eq!(
        r"6/2/21 5:04",
        to_formatted_string(&value, NumberingFormat::FORMAT_DATE_XLSX22)
    );
    assert_eq!(
        r"2/6/21 5:04",
        to_formatted_string(&value, NumberingFormat::FORMAT_DATE_DATETIME)
    );
    assert_eq!(
        r"5:04 AM",
        to_formatted_string(&value, NumberingFormat::FORMAT_DATE_TIME1)
    );
    assert_eq!(
        r"5:04:02 AM",
        to_formatted_string(&value, NumberingFormat::FORMAT_DATE_TIME2)
    );
    assert_eq!(
        r"5:04",
        to_formatted_string(&value, NumberingFormat::FORMAT_DATE_TIME3)
    );
    assert_eq!(
        r"5:04:02",
        to_formatted_string(&value, NumberingFormat::FORMAT_DATE_TIME4)
    );
    assert_eq!(
        r"04:02",
        to_formatted_string(&value, NumberingFormat::FORMAT_DATE_TIME5)
    );
    assert_eq!(
        r"5:04:02",
        to_formatted_string(&value, NumberingFormat::FORMAT_DATE_TIME6)
    );
    assert_eq!(
        r"5:04:02",
        to_formatted_string(&value, NumberingFormat::FORMAT_DATE_TIME8)
    );
    assert_eq!(
        r"2021/06/02",
        to_formatted_string(&value, NumberingFormat::FORMAT_DATE_YYYYMMDDSLASH)
    );
    assert_eq!(r"2", to_formatted_string(&value, "d"));
}

#[test]
fn test_to_formatted_string_am_pm_keeps_the_letter_case_of_the_format() {
    // Excel shows the marker with the letters written in the format.
    assert_eq!("6:00 PM", to_formatted_string("0.75", "h:mm AM/PM"));
    assert_eq!("6:00 am", to_formatted_string("0.25", "h:mm am/pm"));
    assert_eq!("12:00 Pm", to_formatted_string("0.5", "h:mm Am/Pm"));
    assert_eq!("12:00 AM", to_formatted_string("0", "hh:mm AM/PM"));
    assert_eq!(
        "11:59:59 PM",
        to_formatted_string("0.999988", "h:mm:ss AM/PM")
    );
    assert_eq!(
        "1/1/21 2:24 PM",
        to_formatted_string("44197.6", "m/d/yy h:mm AM/PM")
    );
    assert_eq!(
        "6:00 AM",
        to_formatted_string("0.25", r"[$-409]h:mm\ AM/PM;@")
    );
    assert_eq!(
        "6:00 PM x",
        to_formatted_string("0.75", r#"h:mm AM/PM "x""#)
    );
    // A/P is the one-letter form and uses the 12-hour clock as well.
    assert_eq!("6:00:00 P", to_formatted_string("0.75", "h:mm:ss A/P"));
    assert_eq!("6:00 a", to_formatted_string("0.25", "h:mm a/p"));
    // Quoted text is not a marker.
    assert_eq!("18:00 a/p", to_formatted_string("0.75", r#"h:mm "a/p""#));
    assert_eq!(
        "12 AM/PM PM",
        to_formatted_string("0.5", r#"h "AM/PM" AM/PM"#)
    );
}

// [h] shows the whole hours, counted after rounding to the second like the
// minutes and seconds next to it. Quoted text after [h] stays text. Expected
// values are from Excel.
#[cfg(test)]
#[rstest::rstest]
#[case("1234.5678", "[h]:mm:ss", "29629:37:38")]
#[case("1234.5678", "[h]", "29629")]
#[case("0.001", "[h]:mm:ss", "0:01:26")]
#[case("1.005", "[h]:mm:ss", "24:07:12")]
#[case("0.9999999", "[h]:mm:ss", "24:00:00")]
#[case("1.9999999", "[h]", "48")]
#[case("45000.75", "[h]:mm", "1080018:00")]
#[case("1.5", r#"[h]" hours""#, "36 hours")]
#[case("0.04", r#"[h]" hrs "ss" s""#, "0 hrs 36 s")]
#[case("2.75", r#""Total "[h]:mm"#, "Total 66:00")]
fn test_to_formatted_string_elapsed_hours(
    #[case] value: &str,
    #[case] format: &str,
    #[case] expected: &str,
) {
    assert_eq!(expected, to_formatted_string(value, format));
}

// Scientific formats: the mantissa has as many integer digits as the format
// has placeholders before the point, `#` among several of them makes the
// exponent a multiple of their count, `E+` always shows the exponent's sign
// and `E-` only a minus.
#[cfg(test)]
#[rstest::rstest]
#[case("12345.678", "0.00E+00", "1.23E+04")]
#[case("0.00012", "0.0E+0", "1.2E-4")]
#[case("0.00012", "0.00E-00", "1.20E-04")]
#[case("12345", "0.00E-00", "1.23E04")]
#[case("0", "0.00E+00", "0.00E+00")]
#[case("-12345.678", "0.00E+00", "-1.23E+04")]
#[case("-0.000001", "0.00E+00;(0.00E+00)", "(1.00E-06)")]
#[case("12345", "0E+00", "1E+04")]
#[case("9.996", "0.00E+00", "1.00E+01")]
#[case("1E+100", "0.00E+00", "1.00E+100")]
#[case("12345", "00.0E+0", "12.3E+3")]
#[case("12345", "##0.0E+0", "12.3E+3")]
#[case("0.00012", "##0.0E+0", "120.0E-6")]
#[case("12345", "0.0#E+0", "1.23E+4")]
#[case("10000", "0.#E+0", "1.E+4")]
#[case("12345", r#""x "0.00E+00" m""#, "x 1.23E+04 m")]
fn test_to_formatted_string_scientific(
    #[case] value: &str,
    #[case] format: &str,
    #[case] expected: &str,
) {
    assert_eq!(expected, to_formatted_string(value, format));
}

// [mm] and [ss] show the whole minutes or seconds, and [hh], [mm], [ss] pad
// to two digits. The seconds are rounded first, as for [h].
#[cfg(test)]
#[rstest::rstest]
#[case("1.5", "[mm]:ss", "2160:00")]
#[case("0.0123", "[mm]:ss", "17:43")]
#[case("0.0123", "[m]:ss", "17:43")]
#[case("0.001", "[mm]:ss", "01:26")]
#[case("0.001", "[m]:ss", "1:26")]
#[case("0.0123", "[ss]", "1063")]
#[case("0.00001", "[ss]", "01")]
#[case("0.00001", "[s]", "1")]
#[case("0.04", "[hh]:mm", "00:57")]
#[case("1.5", r#"[mm]" min""#, "2160 min")]
#[case("1.9999999", "[mm]", "2880")]
fn test_to_formatted_string_elapsed_minutes_and_seconds(
    #[case] value: &str,
    #[case] format: &str,
    #[case] expected: &str,
) {
    assert_eq!(expected, to_formatted_string(value, format));
}

// `m` and `mm` are minutes after an hour code, or after a second code that
// has no minutes yet, even with text or date codes in between, and before a
// second code. Otherwise they are the month, also next to a `:`. Expected
// values are from Excel.
#[cfg(test)]
#[rstest::rstest]
#[case("45000.51", r#"h "h" mm "m""#, "12 h 14 m")]
#[case("45000.0423", r#"h"h"mm"m""#, "1h00m")]
#[case("45000.51", "hhmm", "1214")]
#[case("45000.51", "hh mm", "12 14")]
#[case("45000.51", "h.mm", "12.14")]
#[case("45000.51", "h:m", "12:14")]
#[case("45000.0423", "h:m", "1:0")]
#[case("45000.51", "m:ss", "14:24")]
#[case("45000.51", "mm.ss", "14.24")]
#[case("45000.51", r#"mm"x"ss"#, "14x24")]
#[case("45000.51", "ss mm", "24 14")]
#[case("45000.51", "h yyyy mm", "12 2023 14")]
#[case("45000.51", "h mmm mm", "12 Mar 14")]
#[case("45000.51", r#"h "mm" mm"#, "12 mm 14")]
#[case("45000.51", "hh mm A/P", "12 14 P")]
#[case("45000.51", "[h] mm", "1080012 14")]
#[case(
    "45000.51",
    r#"yyyy"年"m"月"d"日" h"時"m"分""#,
    "2023年3月15日 12時14分"
)]
#[case("45000.51", "h mm mm", "12 14 03")]
#[case("45000.51", "hh:mm mm", "12:14 03")]
#[case("45000.51", "mm:ss mm", "14:24 03")]
#[case("45000.51", "[mm]:ss mm", "64800734:24 03")]
#[case("45000.51", "dd mm h:mm", "15 03 12:14")]
#[case("45000.51", "mm dd ss", "03 15 24")]
#[case("45000.51", "yyyy:mm:dd", "2023:03:15")]
#[case("45000.51", "dd:mm", "15:03")]
fn test_to_formatted_string_minutes_or_month(
    #[case] value: &str,
    #[case] format: &str,
    #[case] expected: &str,
) {
    assert_eq!(expected, to_formatted_string(value, format));
}

// `mmmmm` is the first letter of the month and six or more `m` the full name.
// Expected values are from Excel.
#[cfg(test)]
#[rstest::rstest]
#[case("44941.6", "mmmmm", "J")]
#[case("45000.6", "mmmmm", "M")]
#[case("45184.6", "mmmmm", "S")]
#[case("45275.6", "mmmmm", "D")]
#[case("45275.6", "d-mmmmm", "15-D")]
#[case("45275.6", "dd mmmmm yy", "15 D 23")]
#[case("45000.6", "mmmmm-yy", "M-23")]
#[case("45000.6", "mmmmm/mmmmm", "M/M")]
#[case("45000.6", r#""mmmmm" mmmmm"#, "mmmmm M")]
#[case("45000.6", "h:mm mmmmm", "14:24 M")]
#[case("45000.6", "[$-409]mmmmm", "M")]
#[case("45000.6", "mmmmmm", "March")]
#[case("45275.6", "mmmmmmm", "December")]
#[case("45000.6", "mmmmmmmmmm", "March")]
fn test_to_formatted_string_month_first_letter(
    #[case] value: &str,
    #[case] format: &str,
    #[case] expected: &str,
) {
    assert_eq!(expected, to_formatted_string(value, format));
}

// Excel reads date and time codes in either letter case. Letters in quotes,
// after a backslash or in square brackets other than `[h]`, `[mm]` and `[ss]`
// are not date codes. Expected values are from Excel, except `[RED]` and
// `[DBNum1]` which keep the number path.
#[cfg(test)]
#[rstest::rstest]
#[case("45000.6", "YYYY-MM-DD", "2023-03-15")]
#[case("45000.6", "DD/MM/YYYY", "15/03/2023")]
#[case("45000.6", "MM/DD/YY HH:MM", "03/15/23 14:24")]
#[case("45000.6", "HH:MM:SS", "14:24:00")]
#[case("45000.25", "HH:MM:SS.000", "06:00:00.000")]
#[case("45000.6", "H:MM AM/PM", "2:24 PM")]
#[case("45000.6", "D-MMM-YY", "15-Mar-23")]
#[case("45000.6", "MMMM D, YYYY", "March 15, 2023")]
#[case("45000.6", "DDD, MMM D", "Wed, Mar 15")]
#[case("45000.6", "DDDD", "Wednesday")]
#[case("45000.6", "MMMMM", "M")]
#[case("45000.6", "YY", "23")]
#[case("45000.6", "mmm-YY", "Mar-23")]
#[case("45000.6", "[H]:MM:SS", "1080014:24:00")]
#[case("1234.5", r#"#,##0 "HMSDY""#, "1,235 HMSDY")]
#[case("1234.5", r"0.0 \H", "1234.5 H")]
#[case("-5", "[RED]0.00", "-5.00")]
#[case("1234.5", "[MAGENTA]0", "1235")]
#[case("1234.5", "[DBNum1]0", "1235")]
fn test_to_formatted_string_upper_case_date_codes(
    #[case] value: &str,
    #[case] format: &str,
    #[case] expected: &str,
) {
    assert_eq!(expected, to_formatted_string(value, format));
}

// Excel shows `s` as the seconds without a leading zero, and `ss` or a longer
// run with one. Expected values are from Excel.
#[cfg(test)]
#[rstest::rstest]
#[case("45000.6", "s", "0")]
#[case("45000.12783564815", "s", "5")]
#[case("45000.9999", "s", "51")]
#[case("45000.12783564815", "S", "5")]
#[case("45000.12783564815", "h:m:s", "3:4:5")]
#[case("45000.12783564815", "h:mm:s", "3:04:5")]
#[case("45000.12783564815", "mm:s", "04:5")]
#[case("45000.12783564815", "s:m", "5:4")]
#[case("45000.12783564815", "h:m:s AM/PM", "3:4:5 AM")]
#[case("45000.12783564815", "[h]:m:s", "1080003:4:5")]
#[case("45000.12783564815", "[mm]:s", "64800184:5")]
#[case("45000.12783564815", "yyyy-mm-dd h:m:s", "2023-03-15 3:4:5")]
#[case("45000.12783564815", r#"h "h" m "m" s "s""#, "3 h 4 m 5 s")]
#[case("45000.12783564815", "sss", "05")]
#[case("45000.60005787037", "h:mm:ss.s", "14:24:05.5")]
#[case("45000.60005787037", r"h\s", "14s")]
fn test_to_formatted_string_single_s_seconds(
    #[case] value: &str,
    #[case] format: &str,
    #[case] expected: &str,
) {
    assert_eq!(expected, to_formatted_string(value, format));
}

#[test]
fn test_to_formatted_string_zero_section_with_only_escaped_literals() {
    let format = r"#,##0_);[Red]\(#,##0\);\-\ \ ";

    assert_eq!("-  ", to_formatted_string("0", format));
    assert_eq!(
        "FALSE",
        to_formatted_string("0", r#""TRUE";"TRUE";"FALSE""#)
    );
    assert_eq!("", to_formatted_string("0", "0;-0;"));
}

#[test]
fn test_to_formatted_string_quoted_text_around_a_placeholder() {
    // Starts and ends with a quote but is not a quoted number: this used to
    // panic on `parse::<f64>().unwrap()`.
    assert_eq!("Qty 5 pcs", to_formatted_string("5", r#""Qty "0" pcs""#));
    assert_eq!(
        "Total: 1,234.50 EUR",
        to_formatted_string("1234.5", r##""Total: "#,##0.00" EUR""##)
    );
}

#[test]
fn test_to_formatted_string_general_with_literal_text() {
    assert_eq!("12명", to_formatted_string("12", r#"General"명""#));
    assert_eq!("-12명", to_formatted_string("-12", r#"General"명""#));
    assert_eq!("제3호", to_formatted_string("3", r#""제"General"호""#));
    assert_eq!("1.5 kg", to_formatted_string("1.5", r#"General" kg""#));
    assert_eq!("-5", to_formatted_string("-5", "General;[Red]-General"));
    assert_eq!("5 pcs", to_formatted_string("5", r"General\ \p\c\s"));
    // `[DBNum1]` and the locale bracket are dropped; the digits stay Arabic.
    assert_eq!(
        "1234",
        to_formatted_string("1234", "[DBNum1][$-412]General")
    );
    // Quoted "General" is literal text.
    assert_eq!("General", to_formatted_string("5", r#""General""#));
}

// General shows up to 11 characters, not counting the minus sign, and uses
// scientific notation for numbers that do not fit.
#[cfg(test)]
#[rstest::rstest]
// noise of binary floating point
#[case("27.999999999999996", "General", "28")]
#[case("11.700000000000001", "General", "11.7")]
#[case("-11.700000000000001", "General", "-11.7")]
// decimals are rounded to fit
#[case("0.83333333333333337", "General", "0.833333333")]
#[case("-0.83333333333333337", "General", "-0.833333333")]
#[case("12345.6789123", "General", "12345.67891")]
#[case("1234567891.2", "General", "1234567891")]
#[case("0.00012345678", "General", "0.000123457")]
// 11 digits fit, 12 do not
#[case("12345678912", "General", "12345678912")]
#[case("-12345670000", "General", "-12345670000")]
#[case("100000000000", "General", "1E+11")]
#[case("400626533260800", "General", "4.00627E+14")]
#[case("-123456700000", "General", "-1.23457E+11")]
// rounding carries to the next power of ten
#[case("999999900000", "General", "1E+12")]
#[case("-999999900000", "General", "-1E+12")]
// small numbers
#[case("0.00001234", "General", "0.00001234")]
#[case("0.000000001", "General", "0.000000001")]
#[case("0.00001234567", "General", "1.23457E-05")]
#[case("0.0000000012", "General", "1.2E-09")]
#[case("0.0000000001", "General", "1E-10")]
// General in a longer format
#[case("27.999999999999996", r#"General" kg""#, "28 kg")]
#[case("-0.83333333333333337", "General;(General)", "(0.833333333)")]
fn test_to_formatted_string_general_width(
    #[case] value: &str,
    #[case] format: &str,
    #[case] expected: &str,
) {
    assert_eq!(expected, to_formatted_string(value, format));
}

#[test]
fn test_to_formatted_string_locale_name_brackets_show_nothing() {
    // Recent Excel versions write locale names instead of hexadecimal IDs.
    assert_eq!(
        "2026-12-07",
        to_formatted_string("46363", "[$-ko-KR]yyyy-mm-dd")
    );
    assert_eq!(
        "December 7, 2026",
        to_formatted_string("46363", "[$-en-US]mmmm d, yyyy;@")
    );
    assert_eq!(
        "6:00 PM",
        to_formatted_string("0.75", "[$-en-US]h:mm AM/PM")
    );
    assert_eq!(
        "Monday, December 7, 2026",
        to_formatted_string("46363", "[$-x-sysdate]dddd, mmmm d, yyyy")
    );
    // Letters of the locale name are not date codes.
    assert_eq!("1,234", to_formatted_string("1234", "[$-de-DE]#,##0"));
    assert_eq!("1,234.00", to_formatted_string("1234", "[$-es-ES]#,##0.00"));
    assert_eq!("25.6%", to_formatted_string("0.256", "[$-de-DE]0.0%"));
    // Hexadecimal locale IDs keep working.
    assert_eq!(
        "2026-12-07",
        to_formatted_string("46363", "[$-412]yyyy-mm-dd")
    );
}

#[test]
fn test_to_formatted_string_currency_bracket_shows_its_currency_string() {
    assert_eq!("₩1,234", to_formatted_string("1234", "[$₩-412]#,##0"));
    assert_eq!(
        "$1,234.50",
        to_formatted_string("1234.5", "[$$-409]#,##0.00")
    );
    assert_eq!(
        "1,234.50 €",
        to_formatted_string("1234.5", "#,##0.00 [$€-1]")
    );
    assert_eq!("USD 1,234", to_formatted_string("1234", "[$USD-409] #,##0"));
    assert_eq!("€1,234", to_formatted_string("1234", "[$€]#,##0"));
    assert_eq!(
        "-₩1,234",
        to_formatted_string("-1234", "[$₩-412]#,##0;-[$₩-412]#,##0")
    );
    // A bracket without a currency string only sets the locale.
    assert_eq!("1,234", to_formatted_string("1234", "[$-412]#,##0"));
}

#[test]
fn test_to_formatted_string_percent_negative_section() {
    assert_eq!("-25.0%", to_formatted_string("-0.25", "0.0%;[Red]-0.0%"));
    assert_eq!("(25.0%)", to_formatted_string("-0.25", "0.0%;(0.0%)"));
    assert_eq!("-25.0%", to_formatted_string("-0.25", r"0.0%;\-0.0%"));
}

// A fraction format shows the closest fraction whose denominator fits its `?`
// placeholders, as in the built-in formats `# ?/?` and `# ??/??`. Expected
// values are from Excel.
#[cfg(test)]
#[rstest::rstest]
#[case("3.14159", "# ?/?", "3 1/7")]
#[case("-3.14159", "# ?/?", "-3 1/7")]
#[case("2.3333", "# ?/?", "2 1/3")]
#[case("1.25", "# ?/?", "1 1/4")]
#[case("3.14159", "# ??/??", "3 14/99")]
#[case("2.71828", "# ??/??", "2 51/71")]
#[case("12.34", "# ??/??", "12 17/50")]
#[case("1.75", "?/?", "7/4")]
fn test_to_formatted_string_fraction_denominator_digits(
    #[case] value: &str,
    #[case] format: &str,
    #[case] expected: &str,
) {
    assert_eq!(expected, to_formatted_string(value, format));
}

// The percent sign stays where it is in the format, after the text between it
// and the digits; thousands separators work like in other number formats; an
// escaped or quoted percent sign is plain text and does not multiply by 100.
// Expected values are from Excel.
#[cfg(test)]
#[rstest::rstest]
#[case("0.25", "0.00 %", "25.00 %")]
#[case("-0.25", "0 %", "-25 %")]
#[case("12.345", "#,##0.0%", "1,234.5%")]
#[case("-12.345", "#,##0%", "-1,235%")]
#[case("12.345", "#,##0.00 %", "1,234.50 %")]
#[case("0.25", r"0.00\%", "0.25%")]
#[case("12.345", r"0.0 \%", "12.3 %")]
#[case("0.25", r"\%0.0", "%0.3")]
#[case("0.25", r"0.0\%%", "25.0%%")]
#[case("0.25", r#"0%"%""#, "25%%")]
#[case("0.25", r#"0.0"%""#, "0.3%")]
#[case("0.25", r#"0.0% "up""#, "25.0% up")]
#[case("1.065", "0%", "107%")]
fn test_to_formatted_string_percent_literals(
    #[case] value: &str,
    #[case] format: &str,
    #[case] expected: &str,
) {
    assert_eq!(expected, to_formatted_string(value, format));
}

// Text between digit placeholders stays where it stands, and the digits fill
// the placeholders from the right, as in phone and ID number formats (#230).
// Expected values are from Excel.
#[cfg(test)]
#[rstest::rstest]
#[case("5", "000-000", "000-005")]
#[case("123456", "000-000", "123-456")]
#[case("1012345678", "000-0000-0000", "010-1234-5678")]
#[case("1234567890", "000-00-00000", "123-45-67890")]
#[case("1234567", "(000) 000-0000", "(000) 123-4567")]
#[case("1234", "0 0 0 0", "1 2 3 4")]
#[case("12", r"#\ #", "1 2")]
#[case("1234", r"0\-000", "1-234")]
#[case("1234", r#"0"-"000"#, "1-234")]
#[case("1234", "#-#", "123-4")]
#[case("1234.5", "0-000.00", "1-234.50")]
#[case("-1234", "0-000", "-1-234")]
fn test_to_formatted_string_literals_between_digits(
    #[case] value: &str,
    #[case] format: &str,
    #[case] expected: &str,
) {
    assert_eq!(expected, to_formatted_string(value, format));
}

// A single-section format shows the minus sign in front of the whole result,
// before the text in front of the digits, and no sign when the shown number
// is zero. Expected values are from Excel.
#[cfg(test)]
#[rstest::rstest]
#[case("-1", "$#,##0.00", "-$1.00")]
#[case("-1234.5", "€#,##0.00", "-€1,234.50")]
#[case("-1234.5", "[$€-407]#,##0.00", "-€1,234.50")]
#[case("-1", r#"$0.00 "USD""#, "-$1.00 USD")]
#[case("-1", r#""Total: "0.00"#, "-Total: 1.00")]
#[case("-0.25", r#""Rate: "0.0%"#, "-Rate: 25.0%")]
#[case("-1", "(0.00)", "-(1.00)")]
#[case("-0.5", "$#,##0", "-$1")]
#[case("-1", r#"#,##0.00" €""#, "-1.00 €")]
#[case("-0.001", "0.00", "0.00")]
#[case("-0.001", "$#,##0.00", "$0.00")]
#[case("-0.25", "$#,##0", "$0")]
#[case("-1", "$0.00;-$0.00", "-$1.00")]
fn test_to_formatted_string_minus_sign_before_literal_text(
    #[case] value: &str,
    #[case] format: &str,
    #[case] expected: &str,
) {
    assert_eq!(expected, to_formatted_string(value, format));
}

// `#` shows only significant digits: no trailing zeros after the `0`
// placeholders of the fraction, and no lone integer zero when the integer part
// has no `0` placeholder. The first four cases are the examples in Microsoft's
// "Number format codes" article.
#[cfg(test)]
#[rstest::rstest]
#[case("8.9", "#.000", "8.900")]
#[case("0.631", "0.#", "0.6")]
#[case("12", "#.0#", "12.0")]
#[case("1234.568", "#.0#", "1234.57")]
#[case("1234.5", "#,##0.0#", "1,234.5")]
#[case("1234.5678", "#,##0.0#", "1,234.57")]
#[case("0.5", "#.##", ".5")]
#[case("-0.5", "#.##", "-.5")]
#[case("1", "#.##", "1.")]
#[case("0", "#,###", "")]
#[case("1000", "#,###", "1,000")]
#[case("0.5", "0.0#", "0.5")]
#[case("2.5", r#"#.## "kg""#, "2.5 kg")]
fn test_to_formatted_string_optional_digits(
    #[case] value: &str,
    #[case] format: &str,
    #[case] expected: &str,
) {
    assert_eq!(expected, to_formatted_string(value, format));
}

// `?` is a digit placeholder like `#`, but shows a space where a digit without
// value is left out. `???.???` and `0.0?` are the examples in Microsoft's
// "Number format codes" article; the accounting formats are the built-in ones,
// which show zero as a dash.
#[cfg(test)]
#[rstest::rstest]
#[case("0", NumberingFormat::FORMAT_ACCOUNTING_USD, "$ -")]
#[case("1234.5", NumberingFormat::FORMAT_ACCOUNTING_USD, "$ 1,234.50")]
#[case("0", NumberingFormat::FORMAT_ACCOUNTING_EUR, "€ -")]
#[case("0", r#"_(* #,##0.00_);_(* \(#,##0.00\);_(* "-"??_);_(@_)"#, "-")]
#[case("-5", r#"_(* #,##0.00_);_(* \(#,##0.00\);_(* "-"??_);_(@_)"#, "(5.00)")]
#[case("4.398", r"\|???.???\|", "|  4.398|")]
#[case("102.65", r"\|???.???\|", "|102.65 |")]
#[case("2.8", r"\|???.???\|", "|  2.8  |")]
#[case("8.9", r"0.0?\|", "8.9 |")]
#[case("88.99", r"0.0?\|", "88.99|")]
#[case("5", "$??0.00", "$  5.00")]
#[case("1234", "$??0.00", "$1234.00")]
#[case("5", r"\|?,??0\|", "|    5|")]
#[case("1234", "?,??0", "1,234")]
#[case("1234", "?,000", "1,234")]
#[case("1234", "#,000", "1,234")]
#[case("1234567", "???,", "1235")]
#[case("0.25", "$??0%", "$ 25%")]
#[case("12", r"\|???-???\|", "|   - 12|")]
#[case("0", r"\|??\|", "|  |")]
#[case("5", r#"0" ok?""#, "5 ok?")]
#[case("5", r"0\?", "5?")]
#[case("5", r#"??" km/h""#, "5 km/h")]
// Without a placeholder in front of the decimal point, the integer part is
// still shown, but not a zero.
#[case("1.5", ".??", "1.5")]
#[case("8.9", r"\|.???\|", "|8.9  |")]
#[case("0.5", ".??", ".5")]
#[case("1.5", ".00", "1.50")]
#[case("-12.25", ".##", "-12.25")]
#[case("0.125", ".0%", "12.5%")]
#[case("1.5", "[<10].00;0", "1.50")]
#[case("5", r#""No."0"#, "No.5")]
fn test_to_formatted_string_question_mark(
    #[case] value: &str,
    #[case] format: &str,
    #[case] expected: &str,
) {
    assert_eq!(expected, to_formatted_string(value, format));
}

// Text is shown with the text section of the format: the fourth section, or a
// last section that contains `@`. Without one, text is shown as it is.
#[cfg(test)]
#[rstest::rstest]
#[case("홍길동", r#"@" 님""#, "홍길동 님")]
#[case("abc", r#""<"@">""#, "<abc>")]
#[case("abc", r#"0;-0;0;"Text: "@"#, "Text: abc")]
#[case("abc", r#"#,##0;[Red]-#,##0;"-";[Blue]@"#, "abc")]
#[case("abc", r"0;-0;0;\(@\)", "(abc)")]
#[case("abc", r"0;-0;0;@_)", "abc ")]
#[case("abc", r#"0;"@""#, "abc")]
#[case("abc", "0;-0;0", "abc")]
#[case("abc", "0.00", "abc")]
#[case("abc", "@", "abc")]
fn test_to_formatted_string_text_section(
    #[case] value: &str,
    #[case] format: &str,
    #[case] expected: &str,
) {
    assert_eq!(expected, to_formatted_string(value, format));
}

#[test]
fn test_to_formatted_string_negative_with_condition() {
    // expected values from Excel
    let cases = [
        // the condition can be met by zero or a positive value
        ("-5", "[<100]0.0;0", "-5.0"),
        ("-5", "[<=0]0.0;0", "-5.0"),
        ("-5", "[<>0]0.0;0", "-5.0"),
        ("-5", "[>-10]0.0;0", "-5.0"),
        // only negative values can meet the condition
        ("-5", "[<0]0.0;0", "5.0"),
        ("-5", "[<=-5]0.0;0", "5.0"),
        ("-5", "[=-5]0.0;0", "5.0"),
        ("-5", "[>100]0;[<0]0.0;0.00", "5.0"),
        ("-5", "[>100]0;[<50]0.0;0.00", "-5.0"),
        // the second of two sections
        ("-5", "[>=0]0.0;0", "5"),
        ("-5", "[>-1]0.0;0", "5"),
        ("-5", "[<>-5]0.0;0", "5"),
        ("-5", "[>100]0.0;0", "-5"),
        ("-5", "[=0]\"zero\";0", "-5"),
        // the third section
        (
            "-2500000",
            "[>=1000000]0.0,,\"M\";[>=1000]0.0,\"K\";#,##0",
            "-2,500,000",
        ),
        // no condition
        ("-5", "0.0;0", "5"),
        ("-5", "0.0;(0);0.00", "(5)"),
        // a single section is followed by `General`
        ("150", "[>100]0.0", "150.0"),
        ("5.25", "[>100]0.0", "5.25"),
        ("-5.25", "[>100]0.0", "-5.25"),
        ("-5.25", "[>0]0.0", "5.25"),
    ];
    for (value, format, expected) in cases {
        assert_eq!(to_formatted_string(value, format), expected, "{format}");
    }
}
