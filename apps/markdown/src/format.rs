//! Each command produces one replacement, so one Undo reverses the whole edit.

use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Heading(usize),
    Bullet,
    Numbered,
    Bold,
    Italic,
    Strike,
    Link,
    Code,
}

pub struct Edit {
    /// UTF-8 byte range in the source.
    pub range: Range<usize>,
    pub replacement: String,
    /// UTF-8 byte range after applying the replacement.
    pub selection: Range<usize>,
}

pub fn format(text: &str, range: Range<usize>, command: Format) -> Edit {
    let marker = match command {
        Format::Heading(_) | Format::Bullet | Format::Numbered => {
            return lines(text, range, command);
        }
        Format::Bold => "**",
        Format::Italic => "_",
        Format::Strike => "~~",
        Format::Code => "`",
        Format::Link => "[",
    };
    let selected = &text[range.clone()];
    let label = if selected.is_empty() {
        "text"
    } else {
        selected
    };
    let start = range.start + marker.len();
    let mut selection = start..start + label.len();
    let replacement = if command == Format::Link {
        let url = "https://";
        if !selected.is_empty() {
            let url_start = selection.end + 2;
            selection = url_start..url_start + url.len();
        }
        format!("[{label}]({url})")
    } else if text[..range.start].ends_with(marker) && text[range.end..].starts_with(marker) {
        // A second click with the original selection intact removes the markers.
        let start = range.start - marker.len();
        return Edit {
            range: start..range.end + marker.len(),
            replacement: selected.to_owned(),
            selection: start..start + selected.len(),
        };
    } else if let Some(inner) = selected
        .strip_prefix(marker)
        .and_then(|s| s.strip_suffix(marker))
    {
        selection = range.start..range.start + inner.len();
        inner.to_owned()
    } else {
        format!("{marker}{label}{marker}")
    };
    Edit {
        range,
        replacement,
        selection,
    }
}

fn list_item(line: &str) -> Option<(Format, &str)> {
    let (marker, body) = line.split_once(' ')?;
    match marker {
        "-" | "+" | "*" => Some((Format::Bullet, body)),
        _ => {
            let digits = marker.strip_suffix(['.', ')'])?;
            (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
                .then_some((Format::Numbered, body))
        }
    }
}

fn lines(text: &str, mut selection: Range<usize>, command: Format) -> Edit {
    let start = text[..selection.start].rfind('\n').map_or(0, |i| i + 1);
    // Selecting through a newline does not include the following line.
    let end = if text[selection.clone()].ends_with('\n') {
        selection.end - 1
    } else {
        text[selection.end..]
            .find('\n')
            .map_or(text.len(), |i| selection.end + i)
    };
    let range = start..end;
    let lines = text[range.clone()].split('\n');
    let clear = lines
        .clone()
        .all(|line| list_item(line).is_some_and(|(kind, _)| kind == command));
    let mut replacement = String::new();
    for (i, line) in lines.enumerate() {
        if i > 0 {
            replacement.push('\n');
        }
        let offset = start + replacement.len();
        let body = match command {
            Format::Heading(level) => {
                if level > 0 {
                    replacement.push_str(&"#".repeat(level));
                    replacement.push(' ');
                }
                line.split_once(' ')
                    .filter(|(mark, _)| {
                        (1..=6).contains(&mark.len()) && mark.bytes().all(|b| b == b'#')
                    })
                    .map_or(line, |(_, body)| body)
            }
            _ => {
                if !clear {
                    if command == Format::Bullet {
                        replacement.push_str("- ");
                    } else {
                        replacement.push_str(&format!("{}. ", i + 1));
                    }
                }
                list_item(line).map_or(line, |(_, body)| body)
            }
        };
        // Shift both endpoints with each prefix change, keeping a caret inside
        // an old marker at the start of the new body.
        let old_body = offset + line.len() - body.len();
        for pos in [&mut selection.start, &mut selection.end] {
            if *pos >= offset {
                *pos = start + replacement.len() + pos.saturating_sub(old_body);
            }
        }
        replacement.push_str(body);
    }
    Edit {
        range,
        replacement,
        selection,
    }
}

#[cfg(test)]
mod tests {
    use super::{Format::*, *};

    fn apply(text: &str, selection: Range<usize>, command: Format) -> (String, Range<usize>) {
        let mut text = text.to_owned();
        let edit = format(&text, selection, command);
        text.replace_range(edit.range, &edit.replacement);
        (text, edit.selection)
    }

    #[test]
    fn inline_toggles_keep_the_selected_text() {
        for (command, marker) in [(Bold, "**"), (Italic, "_"), (Strike, "~~"), (Code, "`")] {
            let (text, selected) = apply("é猫!", 2..5, command);
            assert_eq!(text, format!("é{marker}猫{marker}!"));
            assert_eq!(&text[selected.clone()], "猫");
            assert_eq!(apply(&text, selected, command), ("é猫!".into(), 2..5));
        }
        assert_eq!(apply("**abc**", 0..7, Bold), ("abc".into(), 0..3));
    }

    #[test]
    fn selects_placeholder_or_destination() {
        assert_eq!(apply("", 0..0, Bold), ("**text**".into(), 2..6));
        assert_eq!(apply("", 0..0, Link), ("[text](https://)".into(), 1..5));
        let (text, selection) = apply("to 📖", 3..7, Link);
        assert_eq!(text, "to [📖](https://)");
        assert_eq!(&text[selection], "https://");
    }

    #[test]
    fn headings_keep_the_caret_and_replace_only_valid_prefixes() {
        assert_eq!(apply("# a", 3..3, Heading(2)), ("## a".into(), 4..4));
        assert_eq!(apply("### a", 1..1, Heading(0)), ("a".into(), 0..0));
        assert_eq!(apply("#tag", 0..0, Heading(1)), ("# #tag".into(), 2..2));
        assert_eq!(apply("a\n", 2..2, Heading(3)), ("a\n### ".into(), 6..6));
    }

    #[test]
    fn lists_switch_and_toggle_without_touching_the_next_line() {
        let (text, selection) = apply("x\n- é\n- b\nc", 2..11, Numbered);
        assert_eq!(text, "x\n1. é\n2. b\nc");
        assert_eq!(&text[selection.clone()], "é\n2. b\n");
        assert_eq!(
            apply(&text, selection, Numbered),
            ("x\né\nb\nc".into(), 2..7)
        );
        assert_eq!(apply("10. a", 5..5, Bullet), ("- a".into(), 3..3));
    }
}
