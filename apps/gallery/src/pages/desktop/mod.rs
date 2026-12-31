//! Register each desktop control in `<id>.rs` with [`Page::desktop`] and
//! add its id below. Keep one id per line for the union merge driver.
//!
//! Define cases locally and cover them in `tests/desktop/<id>.rs`. See
//! `docs/approved-images.md` for the approved-image workflow.

use super::Page;

/// Declares the module of every desktop page and lists the pages.
macro_rules! desktop_pages {
    ($($id:ident),* $(,)?) => {
        $(pub mod $id;)*

        /// Every desktop page, in the order of the list below.
        pub const PAGES: &[&Page] = &[$(&$id::PAGE),*];
    };
}

desktop_pages! {
    keycap,
    timepicker,
    autosuggestbox,
    fontpicker,
    findbar,
    statusbar,
    splitter,
    settingscard,
    menubar,
    contextmenu,
    commandpalette,
    documenttabs,
    emptystate,
}
