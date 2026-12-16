#![allow(unused_imports)]

use std::fmt::Write as _;

use md5::Digest as _;

use crate::XlsxErrorContext as _;

pub(crate) fn md5_hash(input: impl AsRef<[u8]>) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";

    let digest = md5::Md5::digest(input);
    let mut output = String::with_capacity(digest.len() * 2);
    for byte in digest.iter().copied() {
        output.push(HEX[(byte >> 4) as usize] as char);
        output.push(HEX[(byte & 0x0f) as usize] as char);
    }
    output
}

pub(crate) fn unescape_xml_text(e: &quick_xml::events::BytesText<'_>) -> crate::Result<String> {
    let decoded = e.decode().context("failed to decode xml text")?;
    let mut remaining = decoded.as_ref();
    let mut output = String::with_capacity(remaining.len());
    // read_text_into retains XML markup. CDATA contains literal characters,
    // including ampersands that must neither be decoded nor rejected.
    while let Some(start) = remaining.find("<![CDATA[") {
        output.push_str(&quick_xml::escape::unescape(&remaining[..start])?);
        // TODO (c-git): Investigate magic number and document reason provide a
        // more descriptive context message
        let content = &remaining
            .get(start + 9..)
            .context("failed to index to start of CDATA")?;
        let end = content.find("]]>").context("unterminated CDATA section")?;
        output.push_str(&content[..end]);
        // TODO (c-git): Investigate magic number and document reason provide a
        // more descriptive context message
        remaining = content
            .get(end + 3..)
            .context("failed to index past end of CDATA")?;
    }
    output.push_str(
        &quick_xml::escape::unescape(remaining)
            .with_context(|| format!("failed to unescape: \"{remaining}]\""))?,
    );
    Ok(output)
}

/// Whether XML 1.0 forbids `c`: the control characters other than tab, line
/// feed and carriage return, and U+FFFE and U+FFFF.
fn is_forbidden_in_xml(c: char) -> bool {
    matches!(c, '\u{0}'..='\u{8}' | '\u{b}' | '\u{c}' | '\u{e}'..='\u{1f}' | '\u{fffe}' | '\u{ffff}')
}

/// The length of the `_xHHHH_` escape at the start of `s`, if there is one.
fn escape_len(s: &str) -> Option<usize> {
    let bytes = s.as_bytes();
    (bytes.len() >= 7
        && bytes[0] == b'_'
        && bytes[1] == b'x'
        && bytes[2..6].iter().all(u8::is_ascii_hexdigit)
        && bytes[6] == b'_')
        .then_some(7)
}

/// Writes `value` as an `ST_Xstring`, the text of a string in `SpreadsheetML`:
/// a character that XML 1.0 forbids becomes `_xHHHH_`, and the underscore of
/// text that already reads as such an escape becomes `_x005F_`, so that the
/// text reads back as it was written.
pub(crate) fn escape_xstring(value: &str) -> std::borrow::Cow<'_, str> {
    if !value.contains(|c: char| c == '_' || is_forbidden_in_xml(c)) {
        return std::borrow::Cow::Borrowed(value);
    }
    let mut output = String::with_capacity(value.len());
    for (i, c) in value.char_indices() {
        if is_forbidden_in_xml(c) {
            let _ = write!(output, "_x{:04X}_", u32::from(c));
        } else if c == '_' && escape_len(&value[i..]).is_some() {
            output.push_str("_x005F_");
        } else {
            output.push(c);
        }
    }
    std::borrow::Cow::Owned(output)
}

/// Reads an `ST_Xstring`, replacing each `_xHHHH_` escape with its character.
pub(crate) fn unescape_xstring(value: &str) -> std::borrow::Cow<'_, str> {
    if !value.contains("_x") {
        return std::borrow::Cow::Borrowed(value);
    }
    let mut output = String::with_capacity(value.len());
    let mut i = 0;
    while i < value.len() {
        let rest = &value[i..];
        if let Some(len) = escape_len(rest)
            && let Some(c) = u32::from_str_radix(&rest[2..6], 16)
                .ok()
                .and_then(char::from_u32)
        {
            output.push(c);
            i += len;
            continue;
        }
        let c = rest.chars().next().unwrap();
        output.push(c);
        i += c.len_utf8();
    }
    std::borrow::Cow::Owned(output)
}

/// A macro that implements the `From` trait for converting from one error type
/// to another.
///
/// # Usage
/// ```
/// # use std::{io,fmt};
///
/// use umya_spreadsheet::from_err;
///
/// #[derive(Debug)]
/// enum MyError {
///     Io(std::io::Error),
/// };
/// # impl fmt::Display for MyError {
/// #   fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
/// #       unimplemented!()
/// #   }
/// # }
/// # impl std::error::Error for MyError {}
///
/// from_err!(std::io::Error, MyError, Io);
///
/// let io_err = io::Error::new(io::ErrorKind::Other, "An I/O error occurred");
/// let my_err: MyError = io_err.into();
/// ```
#[macro_export]
macro_rules! from_err {
    ($from:ty, $to:tt, $var:tt) => {
        impl From<$from> for $to {
            #[inline]
            fn from(e: $from) -> $to {
                $to::$var(e)
            }
        }
    };
}

/// Asserts that the SHA-256 hash of a given input matches the expected
/// hexadecimal string.
///
/// # Arguments
///
/// * `$input` - The input data to hash.
/// * `$expected_hex` - The expected SHA-256 hash as a hexadecimal string.
///
/// # Panics
///
/// This macro will panic if the actual SHA-256 hash does not match the
/// expected hash.
///
/// # Examples
///
/// ```ignore
/// let data = b"Hello, world!";
/// assert_sha256!(
///     data,
///     "a591a6d40bf420404a011733cfb7b190d62c65bf0bcda32b57b277d9ad9f146e"
/// );
/// // This will not panic
///
/// assert_sha256!(data, "invalid_hash");
/// // This will panic with a message indicating the mismatch
/// ```
macro_rules! assert_sha256 {
    ($input:expr, $expected_hex:expr) => {{
        let hash = Sha256::digest($input).to_vec();
        let expected_bytes = hex_literal::hex!($expected_hex);
        assert_eq!(
            &hash,
            &expected_bytes,
            "SHA256({}) mismatch! Expected: {:?}, Actual: {:?}",
            stringify!($input),
            &expected_bytes
                .iter()
                .map(|b| format!("{:02x}", b))
                .collect::<String>(),
            &hash
                .iter()
                .map(|b| format!("{:02x}", b))
                .collect::<String>()
        );
    }};
}

/// A macro that compiles a regular expression and caches it.
///
/// # Usage
/// ```rust,ignore
/// // Unable to run because function is private
/// let re = compile_regex!(r"^\d+$");
///
/// assert!(re.is_match("123").unwrap());
/// assert!(!re.is_match("abc").unwrap());
/// ```
macro_rules! compile_regex {
    ($re:literal $(,)?) => {{
        static RE: std::sync::OnceLock<fancy_regex::Regex> = std::sync::OnceLock::new();
        RE.get_or_init(|| fancy_regex::Regex::new($re).unwrap())
    }};
}

/// Prints a byte slice as a hex string, prefixed with the variable name.
///
/// This macro takes a reference to a byte slice (`&[u8]`) and prints both
/// the variable name and its hexadecimal representation to stdout.
macro_rules! print_hex {
    ($var:expr) => {
        println!(
            "{} = {}",
            stringify!($var),
            $var.iter()
                .map(|b| format!("{:02x}", b))
                .collect::<String>()
        );
    };
}

/// Prints the SHA-256 hash of a given input as a hexadecimal string.
///
/// # Examples
///
/// ```ignore
/// let data = b"Hello, world!";
/// print_sha256_hex!(data);
/// // Output: SHA256(data) = 5eb63bbbe01eeed093cb22bb8f5acdc3
/// ```
macro_rules! print_sha256_hex {
    ($var:expr) => {
        let hash = Sha256::digest($var);
        println!(
            "SHA256({}) = {}",
            stringify!($var),
            hash.iter()
                .map(|b| format!("{:02x}", b))
                .collect::<String>()
        );
    };
}

pub(crate) use assert_sha256;
pub(crate) use compile_regex;
pub(crate) use print_hex;
pub(crate) use print_sha256_hex;
