//! A caller's row commands, shared by the List, Tree and DataGrid tests.

use std::{cell::RefCell, rc::Rc};

use fluent_components::{ListRow, MenuItem, MenuList, TreeRow, menu::part};
use gpui_kit::test::{ClickOptions, TestWindowExt as _};
use gpui_kit::{App, MouseButton, Pixels, SharedString, Window, point, px};

/// The row menus a test's collections built, in order, and the row each was
/// for. A collection with no row to show records nothing: its menu is empty
/// and opens nothing.
#[derive(Clone, Default)]
pub struct RowMenu {
    built: Rc<RefCell<Vec<Option<SharedString>>>>,
}

// Each test binary uses the row type it tests; the others are shared here.
#[allow(dead_code)]
impl RowMenu {
    fn menu(&self, value: Option<SharedString>) -> MenuList {
        self.built.borrow_mut().push(value.clone());
        let Some(value) = value else {
            return MenuList::new();
        };
        let key = value.chars().next().expect("a row has a value");
        MenuList::new().entry(
            MenuItem::new(SharedString::from(format!("item-{value}")), value).access_key(key),
        )
    }

    /// The menu of a list row.
    pub fn list(&self, row: &ListRow) -> MenuList {
        self.menu(Some(row.value().clone()))
    }

    /// The menu of a tree row.
    pub fn tree(&self, row: &TreeRow) -> MenuList {
        self.menu(Some(row.value().clone()))
    }

    /// The menu of a grid row, named by its index.
    pub fn grid(&self, row: usize) -> MenuList {
        self.menu(Some(SharedString::from(format!("row-{row}"))))
    }

    // Check the very first build as well as the deferred surface and later frames.
    fn press(&self, window: &mut Window, cx: &mut App, row: &'static str, expected: Option<&str>) {
        self.press_at(window, cx, row, expected, None);
    }

    /// A press `x` from the row's start edge, or at its centre. A menu that
    /// is already open sits at the last press's point, so a press meant for
    /// the row under it starts at an edge the surface does not cover.
    fn press_at(
        &self,
        window: &mut Window,
        cx: &mut App,
        row: &'static str,
        expected: Option<&str>,
        x: Option<Pixels>,
    ) {
        self.built.borrow_mut().clear();
        let bounds = window.find(row).bounds();
        let offset = point(x.unwrap_or(bounds.size.width / 2.), bounds.size.height / 2.);
        window.click_with_options(
            row,
            ClickOptions::new()
                .with_button(MouseButton::Right)
                .with_offset(offset),
            cx,
        );
        window.render_frame(cx);
        window.render_frame(cx);
        let built = self.built.borrow();
        assert_eq!(
            window.try_find(part::SURFACE).is_some(),
            expected.is_some(),
            "{row}"
        );
        if let Some(value) = expected {
            assert!(!built.is_empty(), "no build for {row}");
            // Frames of a menu that was open before the press may build the
            // old row first; the press's own build is the last.
            assert_eq!(
                built.last().and_then(|value| value.as_deref()),
                Some(value),
                "{row}: {built:?}"
            );
            window.find(SharedString::from(format!("item-{value}")));
            // The pointer opened it, so its access key is not underlined.
            assert!(window.painted_underlines().is_empty());
        }
    }

    pub fn check_targets(
        &self,
        window: &mut Window,
        cx: &mut App,
        first: &'static str,
        unchanged: impl Fn(&App),
    ) {
        self.press(window, cx, first, Some(first));
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find(part::SURFACE).is_none());
        self.press(window, cx, "locked", None);
        unchanged(cx);
        // Retargeting while the menu is open, to another row and to a
        // disabled one.
        self.press(window, cx, first, Some(first));
        self.press(window, cx, "notes", Some("notes"));
        // The open menu is at the centre of the row above; the start edge
        // of the disabled row is clear of it.
        self.press_at(window, cx, "locked", None, Some(px(4.)));
        window.press("escape", cx);
        window.render_frame(cx);
        self.press(window, cx, "blank", None);
        // The keyboard on a disabled row opens no row menu.
        window.press("home", cx);
        window.render_frame(cx);
        window.press("end", cx);
        window.render_frame(cx);
        window.press("shift-f10", cx);
        window.render_frame(cx);
        assert!(window.try_find(part::SURFACE).is_none());
        // On an enabled row it opens at that row, not the end of the
        // collection.
        window.press("home", cx);
        window.render_frame(cx);
        window.press("shift-f10", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        let row = window.find("first").bounds();
        let surface = window.find(part::SURFACE).bounds();
        assert_eq!(surface.origin, row.bottom_left());
        window.find("item-first");
        // The keyboard opened it, so its access key is, but for macOS.
        let shown = usize::from(!cx.platform_info().is_mac());
        assert_eq!(window.painted_underlines().len(), shown);
    }
}
