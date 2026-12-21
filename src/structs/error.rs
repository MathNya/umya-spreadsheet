use std::{
    borrow::Cow,
    error::Error as StdError,
    fmt,
    str::FromStr,
};

// https://msdn.microsoft.com/en-us/library/office/ff839168.aspx
/// An enum to represent all different errors that can appear as
/// a value in a worksheet cell
#[derive(Debug, Clone, PartialEq, PartialOrd)]
// TODO (c-git): Make enum non-exhaustive
pub enum CellErrorType {
    /// Division by 0 error
    Div0,
    /// Invalid name error
    Name,
    /// Unavailable value error
    NA,
    /// Number error
    Num,
    /// Value error
    Value,
    /// Invalid cell reference error
    Ref,
    /// Null value error
    Null,
    /// Getting data
    Data,
    /// Any other error a cell holds, as written: one this enum has no name for,
    /// such as `#SPILL!` or `#CALC!` from a newer Excel. Kept so reading
    /// and writing a workbook never turns an error into text.
    Other(Box<str>),
}

impl fmt::Display for CellErrorType {
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> Result<(), fmt::Error> {
        match self {
            CellErrorType::Div0 => write!(f, "#DIV/0!"),
            CellErrorType::NA => write!(f, "#N/A"),
            CellErrorType::Name => write!(f, "#NAME?"),
            CellErrorType::Null => write!(f, "#NULL!"),
            CellErrorType::Num => write!(f, "#NUM!"),
            CellErrorType::Ref => write!(f, "#REF!"),
            CellErrorType::Value => write!(f, "#VALUE!"),
            CellErrorType::Data => write!(f, "#DATA!"),
            CellErrorType::Other(token) => write!(f, "{token}"),
        }
    }
}
impl FromStr for CellErrorType {
    type Err = XlsxError;

    #[inline]
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "#DIV/0!" => Ok(CellErrorType::Div0),
            "#N/A" => Ok(CellErrorType::NA),
            "#NAME?" => Ok(CellErrorType::Name),
            "#NULL!" => Ok(CellErrorType::Null),
            "#NUM!" => Ok(CellErrorType::Num),
            "#REF!" => Ok(CellErrorType::Ref),
            "#VALUE!" => Ok(CellErrorType::Value),
            "#DATA!" => Ok(CellErrorType::Data),
            _ => Err(XlsxError::with_message(
                XlsxErrorKind::InvalidCellErrorValue,
                format!("unsupported cell error value '{s}'"),
            )),
        }
    }
}

/// The category of an [`XlsxError`].
///
/// This enum is `#[non_exhaustive]`: new kinds may be added in minor releases,
/// so a `match` on it must include a wildcard arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum XlsxErrorKind {
    /// An I/O operation failed.
    Io,
    /// The XML content could not be read or written.
    Xml,
    /// The ZIP container could not be read or written.
    Zip,
    /// A byte sequence was not valid UTF-8.
    Utf8,
    /// A cell error value (e.g. `#DIV/0!`) is not supported.
    InvalidCellErrorValue,
    /// The requested item (such as a worksheet) was not found.
    NotFound,
    /// The worksheet has not been deserialized yet.
    /// Call [`Workbook::read_sheet`](crate::Workbook::read_sheet) first.
    NotDeserialized,
    /// The name is already used.
    NameDuplicate,
    /// An argument is invalid.
    InvalidArgument,
    /// An encryption or decryption operation failed.
    Crypto,
    /// A wrapped error we added a context message to.
    Context,
}

impl XlsxErrorKind {
    fn description(self) -> &'static str {
        match self {
            Self::Io => "I/O error",
            Self::Xml => "XML error",
            Self::Zip => "ZIP error",
            Self::Utf8 => "UTF-8 error",
            Self::InvalidCellErrorValue => "invalid cell error value",
            Self::NotFound => "not found",
            Self::NotDeserialized => {
                "worksheet is not deserialized; call Workbook::read_sheet first"
            }
            Self::NameDuplicate => "name is duplicated",
            Self::InvalidArgument => "invalid argument",
            Self::Crypto => "cryptographic operation failed",
            Self::Context => "wrapped error with context message",
        }
    }
}

impl fmt::Display for XlsxErrorKind {
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.description())
    }
}

/// The error type of this crate.
///
/// The details are kept private so that more context can be added later
/// without breaking changes. Use [`XlsxError::kind`] to inspect the category
/// [`std::error::Error::source`] to get the underlying error and
/// [`std::panic::Location`] to find where in the code the error was triggered.
///
/// # Examples
/// ```rust
/// use umya_spreadsheet::XlsxErrorKind;
///
/// let book = umya_spreadsheet::new_file();
/// let err = book.sheet(10).unwrap_err();
/// assert_eq!(err.kind(), XlsxErrorKind::NotFound);
/// ```
pub struct XlsxError {
    inner: Box<Inner>,
}

/// Provides a way to keep all related types in sync
type ErrorMessage = Cow<'static, str>;

struct Inner {
    kind:     XlsxErrorKind,
    message:  Option<ErrorMessage>,
    source:   Option<Box<dyn StdError + Send + Sync + 'static>>,
    location: &'static std::panic::Location<'static>,
}

impl XlsxError {
    /// Creates an error of the given kind.
    #[inline]
    #[must_use]
    #[track_caller]
    pub fn new(kind: XlsxErrorKind) -> Self {
        Self {
            inner: Box::new(Inner {
                kind,
                message: None,
                source: None,
                location: std::panic::Location::caller(),
            }),
        }
    }

    /// Creates an error of the given kind with an additional message.
    #[inline]
    #[must_use]
    #[track_caller]
    pub fn with_message<M: Into<ErrorMessage>>(kind: XlsxErrorKind, message: M) -> Self {
        let mut err = Self::new(kind);
        err.inner.message = Some(message.into());
        err
    }

    /// Creates an error of the given kind caused by `source`.
    #[inline]
    #[must_use]
    #[track_caller]
    pub fn with_source<E>(kind: XlsxErrorKind, source: E) -> Self
    where
        E: Into<Box<dyn StdError + Send + Sync + 'static>>,
    {
        let mut err = Self::new(kind);
        err.inner.source = Some(source.into());
        err
    }

    /// Creates an error of the given kind caused by `source` with an additional
    /// message.
    #[inline]
    #[must_use]
    #[track_caller]
    pub fn with_source_and_message<E, M>(kind: XlsxErrorKind, source: E, message: M) -> Self
    where
        E: Into<Box<dyn StdError + Send + Sync + 'static>>,
        M: Into<Cow<'static, str>>,
    {
        let mut err = Self::new(kind);
        err.inner.source = Some(source.into());
        err.inner.message = Some(message.into());
        err
    }

    /// Returns the category of this error.
    #[inline]
    #[must_use]
    pub fn kind(&self) -> XlsxErrorKind {
        self.inner.kind
    }

    /// Returns the additional message, if any.
    #[inline]
    #[must_use]
    pub fn message(&self) -> Option<&str> {
        self.inner.message.as_deref()
    }

    /// Returns the call site where the error was created
    #[inline]
    #[must_use]
    pub fn location(&self) -> &'static std::panic::Location<'static> {
        self.inner.location
    }

    /// Returns the call site where the error was created formatted for display
    #[inline]
    #[must_use]
    pub fn location_display(&self) -> impl fmt::Display {
        let loc = self.location();
        format!("{}:{}:{}", loc.file(), loc.line(), loc.column())
    }

    /// Returns the lower-level source of this error, if any and the type of the
    /// error is [`XlsxError`]
    #[inline]
    fn source_as_xlsx_error(&self) -> Option<&XlsxError> {
        // This is a oneliner but this function exists because this is not a
        // line many ppl write often and this is here as a conveneice function
        // so they do not need to look it up
        self.source().as_ref()?.downcast_ref()
    }
}

impl From<XlsxErrorKind> for XlsxError {
    #[inline]
    #[track_caller]
    fn from(kind: XlsxErrorKind) -> Self {
        Self::new(kind)
    }
}

macro_rules! from_source {
    ($from:ty, $kind:ident) => {
        impl From<$from> for XlsxError {
            #[inline]
            #[track_caller]
            fn from(e: $from) -> Self {
                Self::with_source(XlsxErrorKind::$kind, e)
            }
        }
    };
}

from_source!(std::io::Error, Io);
from_source!(quick_xml::Error, Xml);
from_source!(zip::result::ZipError, Zip);
from_source!(std::string::FromUtf8Error, Utf8);
from_source!(std::str::Utf8Error, Utf8);
from_source!(quick_xml::escape::EscapeError, Xml);
from_source!(quick_xml::events::attributes::AttrError, Xml);
from_source!(quick_xml::encoding::EncodingError, Xml);

impl fmt::Debug for XlsxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut d = f.debug_struct("XlsxError");
        d.field("kind", &self.inner.kind);
        d.field("location", &self.inner.location);
        d.field("location_display", &self.location_display().to_string());
        if let Some(message) = &self.inner.message {
            d.field("message", message);
        }
        if let Some(source) = &self.inner.source {
            d.field("source", source);
        }
        d.finish()
    }
}

impl fmt::Display for XlsxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.inner.kind)?;
        if let Some(message) = &self.inner.message {
            write!(f, ": {message}")?;
        }
        if let Some(source) = &self.inner.source {
            write!(f, ": {source}")?;
        }
        Ok(())
    }
}

impl StdError for XlsxError {
    #[inline]
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        match &self.inner.source {
            Some(source) => Some(&**source),
            None => None,
        }
    }
}

pub(crate) trait XlsxErrorContext<T> {
    #[track_caller]
    fn context<C: Into<ErrorMessage>>(self, message: C) -> crate::Result<T>;
    #[track_caller]
    fn with_context<C: Into<ErrorMessage>, F: FnOnce() -> C>(self, f: F) -> crate::Result<T>;
}

impl<T, E> XlsxErrorContext<T> for Result<T, E>
where
    E: StdError + Send + Sync + 'static,
{
    #[track_caller]
    fn context<C: Into<ErrorMessage>>(self, message: C) -> crate::Result<T> {
        // Capture location before closure to avoid getting address of closure
        let loc = std::panic::Location::caller();

        self.map_err(|source| {
            let mut xlsx_error =
                XlsxError::with_source_and_message(XlsxErrorKind::Context, source, message.into());
            xlsx_error.inner.location = loc;
            if let Some(our_error) = xlsx_error.source_as_xlsx_error() {
                // When wrapping our error type keep the kind in the wrapped
                // error type
                xlsx_error.inner.kind = our_error.kind();
            }
            xlsx_error
        })
    }

    #[track_caller]
    fn with_context<C: Into<ErrorMessage>, F: FnOnce() -> C>(self, f: F) -> crate::Result<T> {
        match self {
            Ok(value) => Ok(value),
            Err(_) => self.context(f()),
        }
    }
}

impl<T> XlsxErrorContext<T> for Option<T> {
    #[track_caller]
    fn context<C: Into<ErrorMessage>>(self, message: C) -> crate::Result<T> {
        self.ok_or_else(|| XlsxError::with_message(XlsxErrorKind::NotFound, message))
    }

    #[track_caller]
    fn with_context<C: Into<ErrorMessage>, F: FnOnce() -> C>(self, f: F) -> crate::Result<T> {
        match self {
            Some(value) => Ok(value),
            None => None.context(f()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_is_send_sync() {
        fn assert_send_sync<T: Send + Sync + 'static>() {}
        assert_send_sync::<XlsxError>();
    }

    #[test]
    fn kind_and_source() {
        let err = XlsxError::from(std::io::Error::other("boom"));
        assert_eq!(err.kind(), XlsxErrorKind::Io);
        assert_eq!(err.to_string(), "I/O error: boom");
        assert!(err.source().is_some());

        let err = XlsxError::with_message(XlsxErrorKind::NotFound, "worksheet 'A'");
        assert_eq!(err.kind(), XlsxErrorKind::NotFound);
        assert_eq!(err.message(), Some("worksheet 'A'"));
        assert_eq!(err.to_string(), "not found: worksheet 'A'");
        assert!(err.source().is_none());
    }

    #[test]
    fn cell_error_type_from_str() {
        let err = "#FOO!".parse::<CellErrorType>().unwrap_err();
        assert_eq!(err.kind(), XlsxErrorKind::InvalidCellErrorValue);
    }

    #[test]
    fn context_wrap_err() {
        let invalid_value = "#FOO!";
        let msg = "failed when parsing [static description of input]";
        let err = invalid_value
            .parse::<CellErrorType>()
            .context(msg)
            .unwrap_err();

        // Test message is saved
        assert_eq!(err.message(), Some(msg));

        // Test access to source
        let source_err_msg = err.source().unwrap().to_string();
        assert!(
            source_err_msg.contains(invalid_value),
            "Expected source error message to contain {invalid_value:?} but found {source_err_msg}"
        );
    }

    #[test]
    fn context_wrap_option() {
        let empty: Option<()> = None;
        let msg = "we left it empty";
        let err = empty.context(msg).unwrap_err();

        // Test message is saved
        assert_eq!(err.message(), Some(msg));

        // Test kind
        assert_eq!(err.kind(), XlsxErrorKind::NotFound);

        // Test no source
        assert!(
            err.source().is_none(),
            "not expecting a source when wrapping an option"
        );
    }

    #[test]
    fn wrap_with_context_verify_kind_and_source() {
        // Arrange - Create error and check values set as expected
        let err = XlsxError::from(std::io::Error::other("boom"));
        assert_eq!(err.kind(), XlsxErrorKind::Io);
        assert_eq!(err.to_string(), "I/O error: boom");
        assert!(err.source().is_some());

        // Act - Wrap error
        let wrapped_err = Err::<(), _>(err)
            .context("original error now wrapped")
            .unwrap_err();

        // Assert - Kind preserved and source is accible and still has same
        // `Display` value
        assert_eq!(wrapped_err.kind(), XlsxErrorKind::Io);
        assert_eq!(
            wrapped_err.source_as_xlsx_error().unwrap().to_string(),
            "I/O error: boom"
        );
    }

    #[test]
    fn accepts_str_and_string() {
        let x = 5;
        let _only_type_checking_being_tested = Err::<(), _>(XlsxError::new(XlsxErrorKind::Xml))
            .context("static str")
            .with_context(|| format!("Dynamic error message {x}"));
    }

    #[test]
    #[ignore = "will always panic, manual test only"]
    fn test_err_display_no_outer_tracking() {
        let err = Err::<(), _>(XlsxError::new(XlsxErrorKind::Xml))
            .with_context(|| "Message Body")
            .unwrap_err();
        dbg!(&err);
        panic!("Error Display = {err}");
    }

    #[test]
    #[ignore = "will always panic, manual test only"]
    fn test_err_display_with_outer_tracking() {
        panic_and_show_caller_line();
    }

    #[track_caller]
    fn panic_and_show_caller_line() {
        let err = Err::<(), _>(XlsxError::new(XlsxErrorKind::Xml))
            .with_context(|| "Message Body")
            .unwrap_err();
        dbg!(&err);
        panic!("Error Display = {err}");
    }
}
