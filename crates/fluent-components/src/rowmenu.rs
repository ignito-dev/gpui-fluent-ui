//! What a collection keeps for the context menu it hosts for its rows.
//!
//! The collection owns one `ContextMenu`, and this
//! state says which row the last press or key asked it for. A row handler
//! sets the target synchronously, before the menu's own handler builds its
//! rows, and a capture handler clears it on every secondary press so a
//! disabled row or blank space cannot reuse the previous one.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::{Bounds, Pixels};

/// The row a collection's context menu was last asked for, and where that
/// row was laid out for the keyboard's anchor.
pub(crate) struct RowMenuState<K> {
    /// The row's key: its value in a list or tree, its index in a grid.
    pub target: Option<K>,
    /// Whether the menu the target opened is open. A key that arrives while
    /// it is leaves the target alone.
    pub open: bool,
    /// The row's box, set by the row as it is laid out. `None` when the
    /// keyboard's row is not laid out this frame.
    pub anchor: Rc<Cell<Option<Bounds<Pixels>>>>,
}

impl<K> Default for RowMenuState<K> {
    fn default() -> Self {
        Self {
            target: None,
            open: false,
            anchor: Rc::default(),
        }
    }
}
