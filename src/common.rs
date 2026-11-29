//! What the native and browser lanes compute the same way, compiled for
//! both so the two cannot drift, and mutation-tested through the native lane.

use std::fmt;

/// `text` with HTML whitespace trimmed and collapsed to single spaces.
pub(crate) fn collapse_whitespace(text: &str) -> String {
    text.split_ascii_whitespace().collect::<Vec<_>>().join(" ")
}

/// The panic of a query that wanted one element and found `found`.
#[track_caller]
pub(crate) fn not_exactly_one(what: fmt::Arguments<'_>, found: usize, markup: &str) -> ! {
    panic!("leptotes: expected exactly one {what}, found {found}, in:\n{markup}")
}
