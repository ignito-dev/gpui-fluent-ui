//! Formatting and retaining the exact names used for element and focus identity.

use std::fmt;

use gpui_kit::{ElementId, SharedString};

/// Most names fit on the stack. Write whole UTF-8 fragments or retry with
/// a String for long caller-provided values.
pub(crate) fn id_text(args: fmt::Arguments<'_>) -> SharedString {
    struct Text {
        bytes: [u8; 96],
        len: usize,
    }

    impl fmt::Write for Text {
        fn write_str(&mut self, value: &str) -> fmt::Result {
            let end = self.len + value.len();
            let dest = self.bytes.get_mut(self.len..end).ok_or(fmt::Error)?;
            dest.copy_from_slice(value.as_bytes());
            self.len = end;
            Ok(())
        }
    }

    let mut text = Text {
        bytes: [0; 96],
        len: 0,
    };
    match fmt::write(&mut text, args) {
        Ok(()) => SharedString::new(
            std::str::from_utf8(&text.bytes[..text.len]).expect("whole UTF-8 fragments"),
        ),
        Err(_) => args.to_string().into(),
    }
}

/// The nested NamedChild key used by Table and DataGrid. Keep the last
/// component a name even when it contains the decimal column index.
pub(crate) fn part_key(owner: &ElementId, part: &'static str, name: &SharedString) -> ElementId {
    ElementId::from((ElementId::from((owner.clone(), part)), name.clone()))
}

/// A slot is a place in the rendered collection, not an identity. Reuse
/// its ids only while all inputs to their construction still match.
pub(crate) struct KeptIds<K, T>(Vec<Option<(K, T)>>);

impl<K, T> Default for KeptIds<K, T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<K: PartialEq, T> KeptIds<K, T> {
    pub(crate) fn get(&mut self, slot: usize, key: K, build: impl FnOnce() -> T) -> &T {
        if self.0.len() <= slot {
            self.0.resize_with(slot + 1, || None);
        }
        let entry = &mut self.0[slot];
        if entry.as_ref().is_some_and(|(old, _)| *old != key) {
            *entry = None;
        }
        &entry.get_or_insert_with(|| (key, build())).1
    }

    pub(crate) fn truncate(&mut self, len: usize) {
        self.0.truncate(len);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_preserve_utf8_across_the_stack_limit() {
        for n in [0, 91, 92, 1000] {
            let name = "x".repeat(n);
            assert_eq!(id_text(format_args!("id-{name}é")), format!("id-{name}é"));
        }
    }

    #[test]
    fn a_numeric_part_remains_a_named_child() {
        let table = ElementId::from("table");
        let key = part_key(&table, "sort", &id_text(format_args!("{}", 12)));
        let expected = ElementId::from((ElementId::from((table, "sort")), "12".to_string()));
        assert_eq!(key, expected);
    }

    #[test]
    fn a_replaced_or_removed_row_drops_its_ids() {
        let mut ids = KeptIds::default();
        assert_eq!(*ids.get(2, "a", || 1), 1);
        assert_eq!(*ids.get(2, "a", || unreachable!()), 1);
        assert_eq!(*ids.get(2, "b", || 2), 2);
        ids.truncate(2);
        assert_eq!(*ids.get(2, "b", || 3), 3);
    }
}
