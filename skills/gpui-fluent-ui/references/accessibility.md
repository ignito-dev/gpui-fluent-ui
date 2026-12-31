# Keyboard and screen readers

The components bring roles, names, focus rings and keys. An application keeps
them by using the component and naming what has no text. Details:
`docs/accessibility.md` and each guide's "Keyboard and accessibility", at your
version's tag.

- **Names.** Every control has one. An icon-only button gets it from
  `accessibility_label` or from a `Tooltip` with the label relationship; give a
  `List`, `DataGrid`, `Nav`, `Toolbar` and `Splitter` an `accessibility_label`.
- **Text.** A `Text` made from a string is read as it stands: static text needs
  no wrapper. It isn't a Tab stop, and a change to it isn't announced by itself
  (`PoliteStatus` does that). A `TextRole` makes no heading:
  `with_heading_level(1)` on the page title, `(2)` on a pane's. Use
  `presentational(true)` for text that repeats a control's name. Text inside a named
  control is not read by itself: put what matters in the name.
- **Forms.** `Field::control` names the control, adds the message and marks it
  invalid for an `Error`. A control given as a child needs `field.accessible_name()` and
  `field.accessible_description()` from you, the latter appended to the name
  where there is no description, as on `Input`. `invalid(true)` alone only
  draws.
- **Keys.** Tab reaches a list, grid, tree, toolbar or tab set; the arrows move
  inside it; Enter or Space acts. Don't bind those keys over them.
- **Access keys.** `access_key('s')` on a button or `Field` gives Alt+letter.
- **Words.** What an icon or colour means must also be text or a name. A
  `Badge` is silent unless given an `accessibility_label` or `announce(true)`.
- **Announcements.** A `Toast` is announced. For other changes, such as a
  result count, keep a `PoliteStatus` mounted with a stable id and give it
  `.focus(&handle)` of the control that has focus. Without that it says
  nothing.
- **Busy.** `loading(true)` with a label such as "Saving".
- **Hover-only content** is out of reach of the keyboard. A `Tooltip` shows on
  focus too; `base::HoverCard` does not.

## Actions of your own

Offer them in a button or menu item too; `Keycap` shows the shortcut.
`KeyBinding::new` panics on `secondary-`: write `ctrl-` and `cmd-`, or use
`KeyBinding::load`.

```rust
extern crate gpui_fluent_ui as gpui;

use gpui_fluent_ui::{App, KeyBinding, actions};

actions!(editor, [SaveFile]);

fn bind_keys(cx: &mut App) {
    let save = if cfg!(target_os = "macos") {
        "cmd-s"
    } else {
        "ctrl-s"
    };
    cx.bind_keys([KeyBinding::new(save, SaveFile, None)]);
}
```

Before calling a view done: go through it with Tab, Shift+Tab, arrows, Enter,
Space and Escape, without the mouse, and in
`FluentTheme::change(FluentAppearance::HighContrast, cx)`.
