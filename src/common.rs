//! What the native and browser lanes compute the same way, compiled for
//! both so the two cannot drift, and mutation-tested through the native lane.

use std::fmt;

/// `text` with HTML whitespace trimmed and collapsed to single spaces.
pub(crate) fn collapse_whitespace(text: &str) -> String {
    text.split_ascii_whitespace().collect::<Vec<_>>().join(" ")
}

/// The selector that matches the top-level elements, a component's root
/// among them.
pub(crate) const TOP_LEVEL: &str = ":scope > *";

/// The one element in `found`, the matches of `selector`, or a panic naming
/// the selector, how many matched, and the `markup` searched.
#[track_caller]
pub(crate) fn the_match<T>(found: Vec<T>, selector: &str, markup: impl FnOnce() -> String) -> T {
    exactly_one(found, format_args!("element matching `{selector}`"), markup)
}

/// The one element in `found`, the top-level elements, or a panic saying
/// how many there were and printing the `markup`.
#[track_caller]
pub(crate) fn the_root<T>(found: Vec<T>, markup: impl FnOnce() -> String) -> T {
    exactly_one(found, format_args!("root element"), markup)
}

#[track_caller]
fn exactly_one<T>(found: Vec<T>, what: fmt::Arguments<'_>, markup: impl FnOnce() -> String) -> T {
    match <[T; 1]>::try_from(found) {
        Ok([only]) => only,
        Err(found) => panic!(
            "leptotes: expected exactly one {what}, found {}, in:\n{}",
            found.len(),
            markup()
        ),
    }
}
