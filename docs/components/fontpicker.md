# FontPicker

A font picker is a combobox of font family names, each drawn in its own
face: the user types part of a name to narrow the list, and picks one. Use
it where a document or settings page chooses its font. The families are the
application's: it lists the fonts it can use (its own, or the system's
through `TextSystem::all_font_names`) and hands them to the picker, which
neither finds nor loads fonts.

![Font pickers closed, open, filtered, empty and loading](images/fontpicker.png)

## Parts and tokens

Fluent UI React has no font picker, and WinUI has none either; Windows'
own font settings use combo boxes. The field is Fluent's Combobox, drawn
with Dropdown's and Combobox's own parts (their field look, their metrics,
their option row), and the rows are Dropdown's options in a virtualised
list. Every number below is asserted by
`crates/fluent-components/tests/fontpicker.rs`, the field's against a
Combobox laid out beside it, except two that are another component's and
asserted by its own tests: the room after a row's check mark (Dropdown's)
and the scrollbar (VirtualList's).

| part | state | token | px |
| --- | --- | --- | --- |
| field height | small, medium, large | Fluent's control heights, as Combobox's (no token) | 24, 32, 40 |
| field width | | at least Fluent's field minimum, as Combobox's (no token) | ≥ 250 |
| field corners | | `borderRadiusMedium` | 4 |
| field stroke | rest | `strokeWidthThin`: `colorNeutralStroke1`, the bottom `colorNeutralStrokeAccessible` | 1 |
| field fill | rest | `colorNeutralBackground1` | |
| field text start | medium | `spacingHorizontalM` inside the stroke | 12 |
| chevron | | 20px `ChevronDown` in `colorNeutralForeground3`, `spacingHorizontalXXS` gap and `spacingHorizontalXXS` margin before it | 20; 2 + 2 |
| chevron to stroke | medium | `spacingHorizontalMNudge` | 10 |
| value | | body1 (14/20) in `colorNeutralForeground1`, the theme's family; with `preview_in_field(true)` the family's own face | |
| placeholder | | `colorNeutralForeground4` | |
| focus underline | focus | `strokeWidthThick` in `colorCompoundBrandStroke` | 2 |
| field | disabled | `colorNeutralStrokeDisabled`, `colorNeutralForegroundDisabled`, no fill | |
| list offset | open | `spacingVerticalXXS` below the field | 2 |
| list width | open | the field's, at least Fluent's listbox minimum (no token) | ≥ 160 |
| list surface | open | `colorNeutralBackground1`, `shadow16`, `borderRadiusMedium` | 4 |
| list outline | open | `strokeWidthThin` in `colorTransparentStroke`, seen only in high contrast | 1 |
| list padding | open | `spacingHorizontalXS` | 4 |
| rows in view | open | up to 8 whole rows between the arrows | 214px at Small, 200px at Small in a compact application, 278px otherwise |
| scroll arrows | scrolling | two 16px strips in addition to the rows, reduced in short windows | 310px total at Medium |
| row height | small | caption1 line height + 2 × `spacingVerticalXS` | 16 + 2 × 4 = 24 |
| row height | medium, large | body1 line height + 2 × `spacingVerticalSNudge` | 20 + 2 × 6 = 32 |
| gap between rows | | `spacingVerticalXXS`; none at Small in a [compact application](README.md#compact-controls) | 2; 0 |
| row padding | small / other | `spacingHorizontalSNudge` / `spacingHorizontalS` | 6 / 8 |
| row corners | | `borderRadiusMedium` | 4 |
| check mark | selected | 16px `CheckmarkFilled`, pulled `spacingHorizontalXXS` into the padding, `spacingHorizontalXXS` after it, then the row's `spacingHorizontalXS` gap | 16; −2; 2 + 4 |
| family name | rest | body1 (14/20) in the family's own face, `colorNeutralForeground1`; one line with an ellipsis if needed | |
| row | hover | `colorNeutralBackground1Hover`, name `colorNeutralForeground1Hover` | |
| row | pressed | `colorNeutralBackground1Pressed`, name `colorNeutralForeground1Pressed` | |
| row | keyboard | a ring of `strokeWidthThick` in `colorStrokeFocus2`, `borderRadiusMedium` | 2; 4 |
| message (nothing matches, loading) | | caption1 (12/16) in `colorNeutralForeground3`, `spacingVerticalS` and `spacingHorizontalS` round it; loading adds an `ExtraTiny` (16px) `Spinner` `spacingHorizontalS` before the text | 16 + 2 × 8 = 32; 8 |
| scrollbar | scrolling | VirtualList's: `colorScrollbarOverlay`, 6 wide (8 under the pointer), 4 from the edge | |

The part ids are in `fontpicker::part`: `TRIGGER` (the whole control),
`INPUT` (the text field), `EXPAND_ICON`, `LISTBOX` (the open list's
surface), `ROWS` (its scrolling region), `MESSAGE`, and `CHECK_ICON` inside
each row. A row is observed under its family's name.

## Usage

```rust
use gpui_fluent_ui::{
    component::{FontPicker, FontPickerState},
    *,
};

struct DocumentStyle {
    font: Entity<FontPickerState>,
    family: SharedString,
}

impl DocumentStyle {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            font: cx.new(|cx| FontPickerState::new(window, cx)),
            family: "Inter".into(),
        }
    }
}

impl Render for DocumentStyle {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The families are the application's: the fonts it bundles, or the
        // system's from `cx.text_system().all_font_names()`, listed once.
        FontPicker::new("font", &self.font)
            .families(["Inter", "Selawik"])
            .selected_value(self.family.clone())
            .accessibility_label("Font")
            .on_change(cx.listener(|this, family: &SharedString, _, cx| {
                this.family = family.clone();
                cx.notify();
            }))
    }
}
```

The field shows the chosen family. What the user types filters the list,
ignoring case and matching inside a name; it chooses nothing until a family
is picked, and Escape puts the chosen family back. While the list is open,
the active family stays active if it is still visible. Otherwise the
picker moves to the selected family if visible, or the first visible row.

## Variants

| What | Builder | Values |
| --- | --- | --- |
| The families | `families(impl IntoIterator<Item = impl Into<SharedString>>)` | Shown in the order given; each name must be unique |
| The chosen family | `selected_value(impl Into<SharedString>)` | Shown in the field even when it is not in the list (a font that has been uninstalled) |
| Still loading | `loading(bool)` | The open popup says "Loading fonts…" while the supplied family list is empty |
| The value in its own face | `preview_in_field(bool)` | Off by default: the field is in the theme's family |
| The names in their own faces | `preview_in_list(bool)` | On by default; off draws every name in the theme's family |
| Placeholder | `placeholder(impl Into<SharedString>)` | What the empty field shows |
| Size | `with_size(FluentSize)` | `Small`, `Medium` (default), `Large`. Small also uses compact rows in the open list |
| Appearance | `with_appearance(InputAppearance)` | The text input's: `Outline` (default), `Underline`, `FilledDarker`, `FilledLighter` |
| Narrower | `with_min_width(Pixels)` | 250px unless set |
| Invalid | `invalid(bool)` | The red stroke, as Combobox's |
| Disabled | `disabled(bool)` | Shows the family without letting it be changed |

`FontPicker` is `Styled`. Readers: `selection()`, `family_count()`,
`is_loading()`, `is_disabled()`, `is_invalid()`, `appearance()`. It goes in
a `Field` with `Field::control`.

`FontPickerState` keeps the text field, whether the list is open, the row
the keyboard is on and what has been typed: `is_open()`, `set_open(bool)`
(which opens on the chosen family, scrolled into view), `active()`,
`query()`, `set_query(text)` (as if typed: filters and opens the list), and
`input()`. It is `Focusable`.

Style and size are not the picker's: compose a `Dropdown` of styles and a
`Combobox` or `SpinButton` of sizes beside it, as the gallery's example
does. GPUI knows family names only, so whether a family has a bold or an
italic face is the application's to find out.

An arrow appears at each edge where more rows are out of view. Hover
over an arrow to scroll by row. Click or tap to move a page with one
row of overlap. The popup stays the same height while scrolling. At
either end, the list uses the hidden arrow’s space to show part of
the next row at the opposite edge.

## Keyboard and accessibility

Focus stays in the text field throughout, as Combobox's does.

During composition the arrow keys, page keys, Enter and both Tab
directions stay in the field without opening the list or picking a family.
Alt+Down and Alt+Up leave the list alone. Escape unmarks the text once
without opening a closed list or changing an open list's active family.

| Key | Does |
| --- | --- |
| typing | Filters the list and opens it on the first family left |
| Down, Up | Open the list on the chosen family; then move one row, stopping at either end |
| Page Down, Page Up | Open the list; then move eight rows, stopping at either end |
| Alt+Down, Alt+Up | Open the list on the chosen family, close it |
| Enter | Picks the row the keyboard is on |
| Escape | Closes the list and puts the chosen family back in the field |
| Tab | Leaves; the list closes |
| Home, End | Move the caret in the field, as in Combobox |

A primary click on the chevron opens or closes the list and text editing and
caret movement stay inside the field; any other button on the trigger closes
the list and passes through without being consumed. A primary or middle press
outside closes the list and is consumed along with its paired release so
nothing underneath receives the click, pressed state, release action or focus
change, unless it lands inside another open menu or picker surface (running
ahead of application and control capture handlers requires Fluent's window
root). A right-click (on macOS a Control+click arrives as a right-click) or
another button such as Back or Forward closes it and passes through so a
context menu or navigation can act in the same press. Deactivating the window closes it without consuming input in another window,
and opening a modal dialog above its layer dismisses it.

The editor exposes `Role::EditableComboBox` with its name from
`accessibility_label` or the enclosing `Field`, its current text, placeholder
and expanded state. GPUI Kit's outer `Role::ComboBox` frame also carries the
name, committed family value, expanded state, and `Expand`/`Collapse` actions.
When disabled, only the frame exposes the role, name and chosen family.

The list is a `ListBox` that says how many families it holds,
built or not, and each row is a `ListBoxOption` named by the family, with
its place in the list, whether it is selected, and the active descendant on
the row the keyboard is on. Each row keeps its full accessible name. While
the list is open and navigated by keyboard or committed filtering, a polite
`Role::Status` live region announces the active family, selected state, and
position in the filtered list (staying silent on pointer-only opening, hover,
IME composition, and selection changes). When the open popup has no rows, the
empty/loading polite status announces its message exclusively. Keeping the
active-option live region continuously mounted across `.cached(...)` views
requires Fluent's window `Root`.

Under `LayoutDirection::Rtl`, the field mirrors its start/end paddings, moves
the chevron to the left edge, right-aligns text by default, mirrors the open
listbox rows and check marks via `Dropdown`, and lays out the loading/empty
status row right to left. The list's scrollbar appears on the left.

Set the editable field's [text alignment](input.md#keyboard-and-accessibility)
on the picker; an explicit alignment applies to both live and disabled text in
either direction, while an unstyled LTR disabled field keeps its intrinsic text
width.

## Design decisions

- **A combobox, not a dropdown.** A system has hundreds of families; typing
  part of a name is faster than reading through them.
- **Up to eight whole rows.** Fluent's listbox grows to the window,
  which for a few hundred families is a wall of names. Eight rows keep the
  list inside a small window and are what Page Up and Page Down move by.
- **Virtualised.** Only the rows in view are built, so a family is resolved
  and shaped only when it scrolls into view, whatever the length of the list.
- **The value in the theme's family by default.** A script or symbol face
  in the field makes the value hard to read while typing; the list is where
  a face is previewed. `preview_in_field(true)` shows the chosen face there
  too.
- **Symbol fonts draw their names in symbols.** That is what the face looks
  like; an application whose list has many may turn `preview_in_list` off.
- **The chosen family is shown whether or not it is listed.** A document
  may name a font this machine does not have, and the field should say so
  rather than go blank.
- **The list says why it is empty.** Fluent's Combobox shows no list when
  nothing matches; a font list says "No fonts match", or "Loading fonts…"
  when loading is enabled and the supplied family list is empty.
- **Home and End are the caret's**, as in Combobox: the field is a text
  field first.
