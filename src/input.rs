//! Local UTF-8 input and borrowed text parsing.
//!
//! Use [`str::lines`] for lines with LF or CRLF endings. It removes the terminator
//! and preserves empty interior lines and other whitespace.

use std::borrow::Cow;
use std::error::Error;
use std::fmt;
use std::fs;
use std::io;
use std::path::Path;
use std::str::FromStr;

/// Reads a local UTF-8 file, preserving all bytes that form valid text.
///
/// Returns the underlying I/O error for an unreadable or non-UTF-8 file.
pub fn read_text(path: impl AsRef<Path>) -> io::Result<String> {
    fs::read_to_string(path)
}

/// Replaces CRLF with LF and preserves lone carriage returns.
///
/// Borrows the original text when no CRLF occurs.
pub fn normalize_crlf(text: &str) -> Cow<'_, str> {
    if text.contains("\r\n") {
        Cow::Owned(text.replace("\r\n", "\n"))
    } else {
        Cow::Borrowed(text)
    }
}

/// Splits text into borrowed groups of consecutive nonblank lines.
///
/// Whitespace-only lines delimit groups. LF and CRLF are recognized. Each group
/// omits the last line's terminator while preserving interior line endings and
/// all content whitespace. Empty input yields zero groups. Scans in O(bytes)
/// time with constant additional space.
///
/// ```
/// use aoc_rust::input::sections;
/// assert_eq!(sections("ridge\nvalley\n\nmeadow\n").collect::<Vec<_>>(),
///            ["ridge\nvalley", "meadow"]);
/// ```
pub fn sections(text: &str) -> impl Iterator<Item = &str> {
    let mut lines = text.split_inclusive('\n');
    let mut offset = 0;
    std::iter::from_fn(move || {
        let mut start = None;
        let mut end = 0;
        for raw in lines.by_ref() {
            let line = raw
                .strip_suffix("\r\n")
                .or_else(|| raw.strip_suffix('\n'))
                .unwrap_or(raw);
            let line_start = offset;
            offset += raw.len();

            if line.trim().is_empty() {
                if start.is_some() {
                    break;
                }
            } else {
                start.get_or_insert(line_start);
                end = line_start + line.len();
            }
        }
        start.map(|start| &text[start..end])
    })
}

/// Splits on a literal delimiter and trims each borrowed field.
///
/// Empty fields are preserved, including trailing fields. Quoting and escaping
/// have no special meaning. An empty record yields one empty field.
pub fn fields(record: &str, delimiter: char) -> impl Iterator<Item = &str> {
    record.split(delimiter).map(str::trim)
}

/// A conversion error for a one-based position within one delimited record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldError<E> {
    field: usize,
    source: E,
}

impl<E> FieldError<E> {
    /// Returns the one-based field position, counting empty fields.
    pub fn field(&self) -> usize {
        self.field
    }
}

impl<E: fmt::Display> fmt::Display for FieldError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "field {}: {}", self.field, self.source)
    }
}

impl<E: Error + 'static> Error for FieldError<E> {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(&self.source)
    }
}

/// Parses the trimmed [`fields`] of a record independently using [`FromStr`].
///
/// Continues after errors when the caller continues iterating. Collect into a
/// `Result<Vec<T>, _>` to stop at the first failed field.
pub fn parse_fields<T: FromStr>(
    record: &str,
    delimiter: char,
) -> impl Iterator<Item = Result<T, FieldError<T::Err>>> {
    fields(record, delimiter).enumerate().map(|(index, value)| {
        value.parse().map_err(|source| FieldError {
            field: index + 1,
            source,
        })
    })
}
