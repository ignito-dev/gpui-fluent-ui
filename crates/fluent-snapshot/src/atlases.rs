//! The glyph atlases of the off-screen renderers, so they can be emptied.
//!
//! A renderer keeps every glyph, icon and picture it has drawn in an atlas,
//! and where one landed there can show in its pixels by a level of 255: see
//! "A picture must not depend on the pictures before it" in `direct3d.rs`,
//! where this was first seen, and "macOS" and "Linux" in
//! `docs/approved-images.md`. It happens on all three platforms, so each
//! renderer made for a capture window is remembered here, and the harness
//! empties its atlas before each session. Every picture then packs what it
//! draws into an empty atlas in the order it draws it, whatever was drawn
//! before it.

use std::cell::RefCell;
use std::sync::{Arc, Weak};

use gpui_kit::PlatformAtlas;

thread_local! {
    /// The atlases of the renderers made on this thread that are still alive.
    static ATLASES: RefCell<Vec<Weak<dyn PlatformAtlas>>> = const { RefCell::new(Vec::new()) };
}

/// Remembers the atlas of a renderer made on this thread.
pub(crate) fn remember(atlas: &Arc<dyn PlatformAtlas>) {
    ATLASES.with(|atlases| atlases.borrow_mut().push(Arc::downgrade(atlas)));
}

/// Empties the atlas of every off-screen renderer on this thread, so that
/// what is drawn next is packed into it as into a new one.
///
/// Only when no frame that may be drawn again refers to a tile: the harness
/// calls it between sessions, after the window has been drawn empty.
pub(crate) fn empty() {
    ATLASES.with(|atlases| {
        atlases.borrow_mut().retain(|atlas| match atlas.upgrade() {
            Some(atlas) => {
                // A texture goes with its last tile, and the next tile starts
                // a new one.
                atlas.remove_where(&mut |_| true);
                true
            }
            None => false,
        });
    });
}
