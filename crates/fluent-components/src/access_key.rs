//! Access keys: the letter of a control's label that activates it with Alt.

use std::ops::Range;

use gpui_kit::{
    App, HighlightStyle, OperatingSystem, Pixels, SharedString, StyledText, UnderlineStyle,
};

/// Whether `typed` is the access key `key`, whatever the case of either.
pub(crate) fn is_key(key: char, typed: char) -> bool {
    key.to_lowercase().eq(typed.to_lowercase())
}

/// The first character of `label` that is `key` in any case.
pub(crate) fn first(label: &str, key: char) -> Option<Range<usize>> {
    find(label, |c| is_key(key, c))
}

/// Where a control's `label` shows its access key: at the first character
/// that is `key` exactly when `key` is a capital, so `A` is the second word
/// of "Replace All", and otherwise at the [`first`] in any case.
fn position(label: &str, key: char) -> Option<Range<usize>> {
    key.is_uppercase()
        .then(|| find(label, |c| c == key))
        .flatten()
        .or_else(|| first(label, key))
}

fn find(label: &str, matches: impl Fn(char) -> bool) -> Option<Range<usize>> {
    label
        .char_indices()
        .find(|(_, c)| matches(*c))
        .map(|(at, c)| at..at + c.len_utf8())
}

/// `label` with the character `at` underlined by `thickness` in the text's
/// own colour.
///
/// Only the decoration differs from the plain label, so the text is shaped
/// the same and is as wide.
pub(crate) fn underlined(label: SharedString, at: Range<usize>, thickness: Pixels) -> StyledText {
    StyledText::new(label).with_highlights([(
        at,
        HighlightStyle {
            underline: Some(UnderlineStyle {
                thickness,
                color: None,
                wavy: false,
            }),
            ..HighlightStyle::default()
        },
    )])
}

/// The key combination assistive technology is given for `key`, as `Alt+F`.
/// None on macOS, where Option and a letter types a character.
pub(crate) fn shortcut(key: char, cx: &App) -> Option<SharedString> {
    (cx.platform_info().os != OperatingSystem::Mac)
        .then(|| format!("Alt+{}", crate::keys::uppercase_key_char(key)).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(label: &str, key: char) -> Option<&str> {
        position(label, key).map(|range| &label[range])
    }

    #[test]
    fn a_letter_is_found_in_any_case_and_a_capital_prefers_itself() {
        assert_eq!(position("Replace All", 'a'), Some(4..5));
        assert_eq!(position("Replace All", 'A'), Some(8..9));
        // No such capital: the first in any case.
        assert_eq!(position("Replace all", 'A'), Some(4..5));
        assert_eq!(position("查找(F)", 'f'), Some(7..8));
        assert_eq!(shown("Öffnen", 'ö'), Some("Ö"));
        assert_eq!(shown("Größe", 'ß'), Some("ß"));
        assert_eq!(position("Open", 'x'), None);
        assert_eq!(position("", 'x'), None);
    }
}
