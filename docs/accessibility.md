# Accessibility: what a component announces

Use this guide to set the accessible name, role and state of a control,
test keyboard navigation and check platform-specific limitations.
Under `~/.cargo/registry/src/index.crates.io-*/`, `gpui/` refers to
`gpui-0.3.0/src/` and `base/` to `gpui-base-1.1.0/src/`.

## What GPUI offers

GPUI builds an [AccessKit](https://accesskit.dev) tree. An element gets a node
when it has an id and a role. The setters are methods of
`StatefulInteractiveElement` (`gpui/elements/div.rs:1356-1549`), so they are
available on `div().id(..)` and on every Base control that implements that
trait, which includes `Button`, `InputBase` and `Link`.

| fact | setter |
| --- | --- |
| what it is | `role(Role)` |
| name, description | `aria_label`, `aria_description` |
| on or off, or mixed | `aria_toggled(Toggled)` |
| chosen among siblings | `aria_selected(bool)` |
| has something open | `aria_expanded(bool)` |
| text value, placeholder | `aria_value`, `aria_placeholder` |
| number | `aria_numeric_value`, `aria_min_numeric_value`, `aria_max_numeric_value`, `aria_numeric_value_step` |
| direction | `aria_orientation(Orientation)` |
| place in a set | `aria_position_in_set`, `aria_size_of_set`, `aria_level` |
| place in a grid | `aria_row_index`, `aria_column_index`, `aria_row_count`, `aria_column_count` |
| the highlighted child of a focused container | `aria_active_descendant()`, set on the child |
| shortcut | `aria_keyshortcuts` |
| an action a screen reader may ask for | `on_a11y_action(AccessibleAction, ..)` |

**AccessKit counts from 0.** A place in a set, a level, a row index and a
column index are zero-based, unlike their ARIA twins, and the platforms add one
(`accesskit-0.24.1/src/lib.rs:1992-2006`; Windows in
`accesskit_windows-0.34.0/src/node.rs:681-699`, AT-SPI in
`accesskit_atspi_common-0.19.1/src/node.rs:390-392`). So the first of three is
`aria_position_in_set(0)`, the top level of a tree is `aria_level(0)`, and a
grid's header row is `aria_row_index(0)`. **The size of a set belongs on the
container**, not on each item: the platforms read it from the nearest ancestor
that gives one and never from the item (`accesskit-0.24.1/src/lib.rs:2000-2006`,
`accesskit_consumer-0.38.0/src/node.rs:612`). An item may give it too, but that
copy is not read.

`Role`, `Toggled`, `Orientation` and `AccessibleAction` are re-exported by
`gpui_kit` (`gpui/gpui.rs:112`), and the whole crate as `gpui_kit::accesskit`.

Base adds one fact GPUI has no setter for: `A11yDisabledExt::a11y_disabled(bool)`
(`base/a11y_disabled.rs`). Every Base control already calls it.

## The rules

1. **Let Base say it.** Where Base has the control, it already sets the role
   and the state (see the table below). Do not set them again; add only what
   Base leaves to the caller.
2. **The element that holds the keyboard focus carries the facts.** A screen
   reader follows focus. A wrapper around the focused element stays out of the
   tree: give it no role, or `RoleOverride::Presentational` where Base would
   give it one.
3. **Announce a state both ways, or not at all.** A control that can be on
   announces off too. A control that has no such state announces nothing, so a
   plain button never says "not pressed". This is why `Button::selected` and
   `Button::expanded` are `Option`s inside.
4. **Every control has a name.** The visible label is the name; an
   `accessibility_label` builder overrides it, and is required where there is
   no visible text (an icon-only button, a slider, a spinner).
5. **A decoration is not in the tree.** An icon beside a label, a divider with
   no label and a badge that repeats visible text get no role.
6. **Words are read once.** A text is content and is in the tree, as a label
   or a heading (see "Static text" below), unless a node already says the
   same words as its name or its description: a button's label, a field's, a
   tab's, an option's, a dialog's title, a toast's body. That text is drawn
   with `Text::presentational(true)` and makes no node. What a named button,
   card or list row is given to draw goes through `text::named_content`, so
   no `Text` in it makes one either. The audit's `text.repeated` rule finds a
   text that says again the name of a control it is inside.
7. **Test what is announced.** Read it back with `ElementSnapshot`
   (`base/test_support.rs`): `role()`, `label()`, `description()`, `checked()`,
   `indeterminate()`, `selected()`, `expanded()`, `value()`, `placeholder()`,
   `disabled()`, `focused()`. `checked()` and `indeterminate()` both read the
   toggled state. Find the element by id (`window.find(id)`) or the way a
   screen reader would, with `find_all_by_role` or `find_by_label` from
   `gpui_kit::test::TestQueryExt`. A snapshot cannot read a place in a set, a
   level, a row or column index or a number; read those from the tree GPUI
   last sent, `Window::debug_a11y_tree_json()`, after
   `VisualTestContext::simulate_accessibility_activation()`. The component
   tests' `common::announced` does both. See [Test the Gallery](#test-the-gallery) for checks
   across pages and overlays.

## Button, Checkbox, Input and Dialog

**Button.** Base draws `selected` and announces nothing for it
(`base/button.rs:87-96`), because one flag has three meanings. The Fluent
button separates them:

- `Button::selected(bool)` is Fluent's ToggleButton: `aria_toggled`, both ways.
  Base's own `Toggle` announces the same (`base/toggle.rs:181`).
- `Button::expanded(bool)` is a button that opens a menu or a popover:
  `aria_expanded`, both ways, plus `AccessibleAction::Expand` and `Collapse`
  handlers on enabled buttons with a click or popover action so Windows UI
  Automation can open and close them. A plain button is drawn as at rest while
  open, as Fluent's Button is; a `menu_button()` takes its selected colours, as
  Fluent's MenuButton does.
- A button that calls neither announces no state.
- `Button::loading(true)` and `Button::disabled_focusable(true)` are Fluent's
  `disabledFocusable`: the button stays a tab stop, so Base does not mark it
  disabled, and the Fluent button writes the disabled flag on the node Base
  renders, from a wrapper around it (`button.rs`, `Announced`). A loading
  button's spinner is a `Role::ProgressIndicator` inside it, as Fluent's is,
  named by the button's name: a browser makes a button's children
  presentational, and GPUI cannot, so the node a screen reader may reach is
  named (rule 4). Nothing says busy, as nothing does in Fluent's Loading
  story.
- `Button::menu_button()` writes `has_popup(Menu)` on the same node, Fluent's
  `aria-haspopup="menu"`, which GPUI has no setter for.
- `Button::selected_accessible(true)` changes colours only.

`Button` implements `gpui_kit::base::Selectable` with `open` mapped to
`expanded`, so a Base `Popover` takes it as a trigger and marks it correctly.
Base's default `open` falls back to `selected` (`base/component_traits.rs`),
which would have announced an open trigger as a pressed toggle.

Tests: `crates/fluent-components/tests/button.rs`,
`plain_button_announces_no_state` and the three after it, and
`a_loading_or_disabled_focusable_button_is_announced_disabled` and
`a_menu_button_has_a_chevron_after_its_label_and_announces_its_menu`, which
read the node the button writes, the snapshot being unable to (see the
limits of `a11y_synthetic_children` below: the same holds for this wrapper).

**Input.** Base's editor owns the focus and can carry the field's facts:
`InputState::set_accessibility(InputAccessibility)`
(`base/input/base/state.rs:681-728`, `1329`) puts the role, name, placeholder
and live text on the editor, with the action that sets the text
(`state.rs:6338-6375`). `Input` now calls it on every render and makes its
frame presentational, so one text field is announced, and it is the focused
one. A masked field is `Role::PasswordInput` and gives no value;
`Input::with_role` gives the field another role, which is how `SearchBox` is a
`Role::SearchInput`. A field with no name is named by its placeholder. A disabled field has no editor in the
tree, so its frame carries the role, name, placeholder, value and the
disabled flag instead.

Tests: `crates/fluent-components/tests/input.rs`,
`accessibility_label_is_exposed` and the five after it.

**Checkbox.** Base sets `Role::CheckBox` and
`aria_toggled(True | False | Mixed)` (`base/checkbox.rs:28-33`, `383`), and the
existing tests in `crates/fluent-components/tests/checkbox.rs` already read
the role, the name, `checked()`, `indeterminate()` and `disabled()`. A
`required` checkbox says "Required" as its `aria_description`, as a required
Switch and RadioGroup do, and its label's `*` is drawn only.

**Dialog.** Base sets `Role::Dialog`, the name from the title, and the modal
flag (`base/dialog.rs:665`). The title is drawn with a presentational `Text`:
it is the dialog's name. The description is a `Text` under
`dialog::part::DESCRIPTION`, a label read after the name, and a `Text` among
the dialog's children is one too.

## What each Core component owes

"Base" in the last column means the listed Base control sets it and the
Fluent component only has to pass the state through. "You" means the
component sets it itself with the setters above.

| component | role | state and value | who |
| --- | --- | --- | --- |
| Text | `Role::Label`, or `Role::Heading` after `with_heading_level` | A label's value is its string, which is where the platforms read a label's text from; a heading is named by its string and gives its level from 0. No node for `Text::presentational(true)`, for a text inside a control that has a name, for `Text::empty()` or for a blank string. See "Static text" below. | You |
| Label | none, and no node | Its text is passed to the control it labels as that control's `accessibility_label`, so it is not read again as text. See the relations gap below. | You |
| Field | none on the wrapper | `accessible_name()` is the label alone; `accessible_description()` is "Required", the validation message with its verdict in words, and the hint, as sentences. A control given with `Field::control` (Input, Textarea, SpinButton, SearchBox, AutoSuggestBox, Dropdown, Combobox, FontPicker, Select, TagPicker, DatePicker, TimePicker) is named by the field with both in one label, "Name, required. Error: Enter a name. As on your passport", because none of them can carry a description: see the gaps. A control that is a child of the field is named by its caller, from those two readers. | You |
| Link | `Role::Link` | name, disabled | Base `Link` |
| AutoSuggestBox | `Role::EditableComboBox` | The named input keeps focus as arrows highlight suggestions. Enter accepts the highlighted result or submits free text. | Fluent and Base |
| TimePicker | Named `Role::SpinButton` segments | A field label or an explicit name identifies the time. Arrow keys edit the selected segment. | Fluent |
| Textarea | `Role::MultilineTextInput` | An enabled resize grip exposes a named `Role::Splitter` and accepts arrow keys on the configured axes. The frame is presentational. Tab and Shift+Tab move the focus and are not typed: see "Tab in a Textarea" below | You, through Base |
| Radio | `Role::RadioButton` in `Role::RadioGroup` | `aria_toggled`, `aria_selected`, 0-based `aria_position_in_set` on each radio, `aria_size_of_set` and orientation on `RadioGroup` (via Base's `Radio::set_position`). A radio's second line (`subtext`) is its `aria_description`. A group that is `required` says "Required" as its `aria_description`: GPUI has no required flag (see the gaps). | Base `Radio`, `RadioGroup`, plus you for descriptions |
| SwatchPicker | a row: `Role::RadioGroup` of `Role::RadioButton`s; a grid: `Role::Grid` of `Role::Row`s of `Role::GridCell`s | The picker has its `accessibility_label`; a row is horizontal and gives each radio its place from 0 and the set's size, a grid its row and column counts. A swatch is named by its `accessibility_label` or its value, says `aria_toggled` (row) or `aria_selected` (grid) when chosen, and is disabled with `a11y_disabled`; an empty place is disabled too. One tab stop, on the swatch focused last; the arrows move focus without choosing, as Fluent's do. The disabled sign, the icon and the picture are decoration. | You: Base's `RadioGroup` checks the radio its arrows reach, and `ColorSwatch` is a solid-colour swatch (no gradients, images or empty swatches) |
| ColorArea, ColorSlider, AlphaSlider, ColorPicker | the area: two `Role::Slider`s, horizontal and vertical; each slider: `Role::Slider`; the picker: no node of its own | The area's two sliders are named by `x_accessibility_label` and `y_accessibility_label`, as Fluent's two hidden range inputs are named by the application, and carry numeric value (the percentage of saturation or brightness), min 0, max 100, step 1, orientation, an optional `accessibility_value_text`, and the increment, decrement and set-value actions. The saturation is the tab stop until Up or Down is pressed, then the brightness, as Fluent moves `tabIndex`; arrows move both, Home, End and the page keys the focused one. A colour or alpha slider is Base's: named by `accessibility_label`, with a value from 0 to 360 (hue) or 100, and Base's keys and actions. Fluent's unnamed `role="group"` round a slider's input gives no node. The picker's own parts are named "Saturation", "Brightness", "Hue" and "Alpha". The thumbs and the gradients are decoration. | Base `Slider` for the two rails; you for the area, which no Base part moves on two axes |
| Switch | `Role::Switch` | `aria_toggled`. A switch that is `required` says "Required" as its `aria_description`: GPUI has no required flag (see the gaps), and the label's `*` is drawn only. | Base `Switch`, plus you for the description |
| Slider | `Role::Slider` | numeric value, min, max, step, orientation, and the increment, decrement and set-value actions | Base `Slider` |
| SpinButton | `Role::SpinButton` | The focused editor is the spin button's node, with its name and its value as text. Base's `InputAccessibility` cannot carry a numeric value, minimum, maximum or step (`base/input/base/state.rs:681-688`), so an **enabled** SpinButton does not report them: a gap until Base grows those fields. Disabled, the frame speaks for the control and carries all four with the disabled flag. The step buttons are named "Increment" and "Decrement", are not tab stops, and the one at a bound is disabled. | A local frame on Base `InputState` and `Button`; Base `NumberInput` puts numeric attributes on its outer wrapper rather than the focused editor, and its Up/Down bindings lose to the editor's |
| Dropdown | `Role::ComboBox` | `aria_expanded`, `aria_value` (the chosen text), name from Base `Select`. The list is yours: `Role::ListBox`, each option `Role::ListBoxOption` with `aria_selected`, position and size of set, and `aria_active_descendant()` on the highlighted option while focus stays on the trigger. While open, focused and foreground, a shared polite `Role::Status` live region hosted by Fluent's `Root` announces highlighted options on keyboard open, navigation, type-ahead, and multiselect toggling. | Base `Select`, plus you |
| Combobox | `Role::EditableComboBox` on the text field | The editor exposes the name, current text, placeholder and expanded state; Base's outer `Role::ComboBox` frame also carries the name, committed selection value, expanded state, and `Expand`/`Collapse` actions. When disabled, only the `Select` frame exposes the role, name and chosen value. The list is built as for Dropdown; while open, focused and foreground, a shared polite `Role::Status` live region hosted by Fluent's `Root` announces highlighted options on keyboard open, navigation and committed filtering (NVDA 2025.3.3 verified). In a multiselect list it also announces the new state after Enter. A single choice updates the field and closes the list. `ElementSnapshot` has no reader for the active option or its position in the set. | Base `Combobox` and `InputState`, plus a local list shared with Dropdown |
| TagPicker | `Role::EditableComboBox` on the editable field | As for Combobox, with the query as the field value, the chosen tags in a `Role::Toolbar`, and polite `Role::Status` live-region announcements of highlighted options on keyboard navigation and committed filtering. With a text field, Enter also announces the option's new state. The read-only field and select-only button keep `Role::ComboBox`. When disabled, the frame reports the chosen names. | Base `Combobox`, `InputState` and `Select`, plus TagGroup and a local list |
| Select | `Role::ComboBox` on the frame | As Dropdown's: `aria_expanded`, `aria_value` (the shown option's text, which is the first option that is not disabled when no value is chosen) and the name from Base `Select`, disabled with the select. The frame carries the select's own id; the root around it (`select::part::ROOT`) makes no node. The list is the Dropdown's, with its roles, selection, places, and polite `Role::Status` live-region announcements of highlighted options while open, focused and foreground. | Base `Select`, plus the Dropdown's list |
| Menu | `Role::Menu`; items `Role::MenuItem`, `Role::MenuItemCheckBox`, `Role::MenuItemRadio` | Base has no menu. A `MenuList` drawn in place is `Role::Menu` too, named by `accessibility_label`, one tab stop. Trigger: `Button::expanded` (or `MenuTrigger`), handling `AccessibleAction::Expand` and `Collapse`. Checkable items: `aria_toggled`. Submenu items: `aria_expanded`, plus `Expand`/`Collapse` handlers (UIA `Expand` opens the submenu without moving focus into it, matching WinUI). Highlight: real focus on the item, or `aria_active_descendant()` if focus stays on the menu. Disabled items: `a11y_disabled`. | You |
| Tooltip | `Role::Tooltip` | The tooltip's text is also the trigger's `aria_description`, or its `aria_label` when the trigger has no other name (an icon-only button). | Base `Tooltip`, plus you |
| Popover | `Role::Dialog` on the surface | Trigger: `Button::expanded` through `Selectable::open`, handling `AccessibleAction::Expand` and `Collapse` (scoped to the rendered trigger). Give the surface a name. | Base `Popover`, plus you |
| TabList | `Role::TabList`, `Role::Tab` | `aria_selected`, 0-based `aria_position_in_set` on each tab, container `aria_size_of_set` on `TabList` (via Base's `Tab::set_position`), orientation, disabled. An overflowing list's "more" tab is a `Role::Tab` too, last in the set, named by `overflow_label` ("5 more tabs"), says `aria_expanded`, and handles `AccessibleAction::Expand` and `Collapse`; its menu is a `Menu` whose `Role::MenuItem`s are the hidden tabs. A hidden tab has no node, and the set is the tabs shown and the "more" tab. | Base `Tabs`, `Tab`, plus you |
| TeachingPopover | `Role::Dialog` on the surface (Base's), holding a `Role::Group` named by the title; the dots a `Role::TabList` of `Role::Tab`s | Trigger: `Button::expanded` through `Selectable::open`, handling `AccessibleAction::Expand` and `Collapse` (scoped to the rendered trigger). The group is named by `accessibility_label`, or the title, or the first page's. The dismiss button is named "Dismiss"; a footer button by its label, which is drawn presentational. Each dot says `aria_selected` and its 0-based `aria_position_in_set`, with `aria_size_of_set` on the `TabList`, and is named "Page n". The glyph and the media are decoration. | Base `Popover` and `Tabs`, plus you |
| MessageBarGroup | none: the group adds no node | Each bar is what it is alone: a `Role::Group` named by its title and described by its body. A dismissed bar keeps its node while it fades out, then has none. The text, its name and then its body, is announced from a live node of its own, a `Role::Status` for info and a `Role::Alert` for the other intents, which leaves the tree after a second. | You |
| Toast | `Role::Group` on a toast alone; in a toaster `Role::ListItem` on its container, which is a tab stop, in a `Role::List` for each placement in use | Named by its title and described by its body's text, and announced with both from a live node of its own, a `Role::Status` when polite and a `Role::Alert` when assertive (by intent unless `with_politeness` says), which leaves the tree after a second; the subtitle is a label inside it. The dismiss link is a Base `Link` (`Role::Link`), named by its text or `dismiss_label`, and the toast's first stop. What `media` and `body_child` build announces itself as it would anywhere: a `Spinner` as a progress indicator, a `ProgressBar` with its value. | You |
| Divider | none | A divider's text is the caller's element: a `Text` is read, a plain string is not (give it an id with `gpui_kit::text!`). Not `Role::Splitter`: a divider resizes nothing. | |
| Card | none for a plain card; a clickable card is a Base `Button` at the root (`Role::Button`), a selectable one adds `Button::selected` | A plain card's `Text`s are read as text. A clickable card with an `accessibility_label` is that name, and the text in it is not read again; with no label it is named by the text it holds, which AccessKit reads from the labels left in it. | You |
| Avatar | `Role::Image` | name: the person's name, or the `accessibility_label`. Initials are not read separately. `aria_description` holds the presence in words and "active" or "inactive", as Fluent reads both after the name (`@fluentui/react-avatar` 9.11.11 `useAvatar.js:122-147`): "away, active". An avatar with no name is decoration and has no node. | You |
| AvatarGroup | `Role::Group`; each avatar `Role::Image`; the overflow button `Role::Button`; its list `Role::Dialog` holding a `Role::List` of `Role::ListItem`s | The group is named by `accessibility_label`. Each avatar, and each slice of a pie, is named by its person. The overflow button is the group's one tab stop, named by its tooltip, says whether the list is open, and handles `AccessibleAction::Expand` and `Collapse`; Enter or Space opens the list, named "Overflow". The focus stays in the list until Escape closes it and returns the focus to the button. | Base `Popover`, plus you |
| Badge | none when it repeats what is visible; otherwise `Role::Status` with its text as the name | | You |
| CounterBadge | none when it repeats what is visible; otherwise `Role::Status`, named by what it writes ("5", "99+") or by its label | As Badge: `announce(true)` or an `accessibility_label` puts it in the tree. A dot has no text, so it is announced only with a label. A badge with nothing to count is not there and is never announced. | You |
| PresenceBadge | `Role::Image` | Named by its status in Fluent's words (`@fluentui/react-badge` 9.75.3 `usePresenceBadge.js:26-35`, `DEFAULT_STRINGS`): "away", "do not disturb", and "busy out of office" for a person who is out of office as well. An `accessibility_label` replaces the name. It takes no focus and says no state: the status is the name. | You |
| Spinner | `Role::ProgressIndicator` | no numeric value; name from its label or an `accessibility_label` | You |
| ProgressBar | `Role::ProgressIndicator` | `aria_numeric_value` when determinate, min 0, max 100, name | Base `Progress` |

## The four Advanced components Planner uses

The components set the following roles and states automatically.

| component | role | state and value |
| --- | --- | --- |
| DataGrid | `Role::Grid`; the header and the body are `Role::RowGroup`, a row `Role::Row`, a header cell `Role::ColumnHeader`, a cell `Role::GridCell` | The grid has its name and its row and column counts; a row its index, and `aria_selected` when rows can be selected, whether or not the grid draws a selection column; a cell its column index. A cell is named by the text its renderer gave `DataGridCell::layout` or `DataGridCell::text`, and a row by its cells' names, "Budget.xlsx, Ada": the grid cannot read the words of an element, so a cell that returns a plain string or a `Text` has no name, and the `Text` is a label inside it. The grid is one focus stop, and the row, cell or header the keyboard is on is its `aria_active_descendant` while the grid itself has focus: with focus on a control in a cell, or on a list the grid is in a row of, nothing in the grid claims it. A header cell is named by its column's title, or by `DataGridColumn::accessibility_label` for a column with no title to show. A control in a cell of a `DataGridCellFocusMode::Group` column is its own node with its own role and name; it is out of the tab order and reached with Enter from its cell. |
| Drawer | Overlay: `Role::Dialog`, or `Role::AlertDialog` for an alert. Inline: `Role::Group` when it has a name | Named by its title, or by `accessibility_label`. A `DrawerState` changes where the focus goes and nothing a node says. The scrollbar on the body is Base's. |
| DatePicker | The field is the library's `Input`; the calendar is `Calendar` | `accessibility_label` names both. Nothing says the calendar is open. `on_input` and what Enter does changed no node. |
| Nav | `Role::Navigation`; every row is a Base `Button` (`Role::Button`) | The nav has its name. An item and a sub-item say `aria_selected`; a category says `aria_expanded` (handling `AccessibleAction::Expand` and `Collapse`) and nothing of selection; a `NavAction` says neither, being a command and not a place. A row is named by its label and its count, or by `accessibility_label`. A row's `with_id` changes its element id and nothing a node says. A `Hamburger` is a Base `Button` named "Navigation" or by its tooltip, with `aria_expanded` and `Expand`/`Collapse` handlers when told. A `NavAppItem` with a click handler is a Base `Button` named by its label; a static one is not a button. A row's buttons are Base `Button`s named by their labels, after the row's item in the tab order: a toggle says `aria_toggled`, a menu's button `aria_expanded` with `Expand`/`Collapse` handlers. A row with buttons adds no node around its item and buttons. |

## Tree, Accordion, Rating, Breadcrumb and Skeleton

| component | role | state and value | who |
| --- | --- | --- | --- |
| List | No selection: `Role::List` of `Role::ListItem`s; single, multiselect or extended selection: `Role::ListBox` of `Role::ListBoxOption`s; composite: `Role::Grid` of `Role::Row`s, each holding a `Role::GridCell` | Named by `accessibility_label`, with container `aria_size_of_set` and (in composite mode) `aria_row_count` and `aria_column_count(1)`. Each row is named by its label, gives its 0-based `aria_position_in_set` (and `aria_row_index` in composite mode), says `aria_selected` when selectable, and is the list's `aria_active_descendant` while the list has focus. A composite row's layout-neutral `GridCell` is named by the row's label and verified with NVDA 2025.3.3 on Windows; VoiceOver currently reports an empty table due to AccessKit macOS `AXRows` (AccessKit PR `#830`). See [`docs/components/list.md`](components/list.md). | You |
| Tree | `Role::Tree`; a row `Role::TreeItem`; the children of an open branch in a `Role::Group` | The tree has its name and is one focus stop; the row the keyboard is on is its `aria_active_descendant` while the tree itself has focus, and not while focus is on a control in a row or on something the tree is inside. A row is named by its label and gives its level and its place among its siblings, both from 0; a branch says `aria_expanded` and handles `AccessibleAction::Expand` and `Collapse`; with single selection a row says `aria_selected`, with multiselect `aria_toggled`, mixed for a branch some of whose rows are checked; a disabled row is `a11y_disabled`. The size of a set is on its container: the tree for the top level, the branch's group for its children. A flat (virtualized) tree holds every level as siblings, so it can give no size (AccessKit reads it only from a container). | You |
| Accordion | `Role::Group`; each header `Role::Heading` holding a `Role::Button`; an open item's content `Role::Region` | The button says `aria_expanded` both ways, handles `AccessibleAction::Expand` and `Collapse`, and is disabled with its item. Base sets the role, expanded state and disabled state, and gives the button no name, so the item's label is its `aria_label`: the label is drawn as text, which makes no node. The heading's level is `Accordion::heading_level`, 3 unless set. | Base `Accordion`, `AccordionHeader`, `AccordionTrigger`, `AccordionPanel`, plus you |
| Rating | `Role::RadioGroup`; each value a `Role::RadioButton` | The group has its `accessibility_label`, a horizontal orientation and the number of values as its set size; it is one tab stop and the arrows pick. A radio is named by its value ("2", "2.5"), says `aria_toggled` and `aria_selected`, and gives its 0-based place via Base's `Radio::set_position`. | Base `RadioGroup`, `Radio`, plus you |
| RatingDisplay | `Role::Image` | Named by its `accessibility_label`, or by the value and the count it shows: "4.5 1,160". It takes no focus. | You |
| Breadcrumb | `Role::Navigation` holding a `Role::List` of `Role::ListItem`s; an ancestor is a `Role::Link`, the current page a `Role::Button`, both Base `Button`s | The navigation has its `accessibility_label`; an item is named by its label, and the overflow button by its own. An item whose name `max_name_length` cuts is still named by the whole name, which its tooltip also holds, as Fluent's story's `relationship="label"` tooltip names it. Nothing says which item is the current page beyond its role: `aria-current` has no setter (see below). | Base `Button`, plus you |
| InfoLabel | The info button is a Base `Button` (`Role::Button`); its surface is Base's `Role::Dialog` holding a `Role::Note` | The button is named by the label's text and then `info_button_label`, "Paper size information", says `aria_expanded` both ways through `Selectable::open`, and handles `AccessibleAction::Expand` and `Collapse`. The note is named by the info when the info is words, which are drawn as a plain string and so read once; any other content is read as what it is. The label is a `Label` and makes no node. `Field::info` adds nothing to what the field's control is named or described by. | Base `Button` and `Popover`, plus you |
| Skeleton | `Role::ProgressIndicator` | Named by its `accessibility_label`, with no value: something is loading. Fluent's `aria-busy` has no setter. | You |
| MenuButton | `Role::Button`: a `Button` made with `menu_button()` | Named by its label or `accessibility_label`. `has_popup(Menu)`, written on the node Base renders (see Button above), and `aria_expanded` both ways with `AccessibleAction::Expand` and `Collapse` handlers, which a `Menu` sets on its trigger. The chevron is drawn only. | Base `Button`, plus you |
| SplitButton | Two Base `Button`s, each `Role::Button`: the action, then a `menu_button()` | The action is named by its label or `accessibility_label`. The menu half is named by `menu_accessibility_label`, or else by the action's name, which Fluent gives it with `aria-labelledby`; it carries `has_popup(Menu)`, `aria_expanded` both ways, and `AccessibleAction::Expand` and `Collapse` handlers, as a menu button does. Two tab stops. Disabled and disabled-focusable halves are `a11y_disabled`. The line between the halves and the chevron are drawn only. | Base `Button`, plus you |
| CompoundButton | `Role::Button`: a Base `Button` | Named by its label or `accessibility_label`, and described by its second line or `accessibility_description`, where a browser would read both lines as the name. Disabled-focusable is `a11y_disabled`, written on the node Base renders as Button's is. The glyph is drawn only. | Base `Button`, plus you |
| Image | `Role::Image` when it has an `accessibility_label`; none without | Named by its `accessibility_label`, which is Fluent's `alt`: what the picture shows. An image with no label is decoration and has no node. It takes no focus. A picture that fails to load keeps its node and its name; a `fallback` shown in its place is the caller's element. | You |
| Table | `Role::Table`; the header and the body are `Role::RowGroup`, a row `Role::Row`, a header cell `Role::ColumnHeader`, a cell `Role::Cell`; a sortable header holds a `Role::Button` | The table has its name and its row and column counts; a row its index, the header's row 0, and `aria_selected` when the table has a selection column; a cell its column index, the selection column 0. A cell is named by its `TableCellLayout`'s text and description, "Budget review, Finance team", or by its text, or by `TableCell::accessibility_label`; a cell of an element it cannot read has no name. A row is named by its cells' names. A header cell is named by its title or `TableColumn::accessibility_label`, and the sorted one says `aria_sort`. A sortable header's button is a tab stop and Enter and Space sort; the selection controls and a cell's actions are tab stops of their own. No arrow-key movement over the cells: that is DataGrid's. | Base `Table`, `TableHeader`, `TableBody`, `TableRow`, `TableHead`, `TableCell`, plus you |
| Carousel | `Role::Region`; the row of cards `Role::Group`, each card `Role::TabPanel`; the dots a Base `Tabs` (`Role::TabList` of `Role::Tab`s); the previous, next and autoplay buttons `Role::Button`s; the announcement `Role::Status` | The region has its `accessibility_label`, a card its own, a dot its `dot_label` ("2 of 5"), `aria_selected` when its page is shown, and 0-based `aria_position_in_set` with container `aria_size_of_set` on the `TabList` (via Base's `Tab::set_position`). The previous and next buttons are named by `button_labels` and disabled at the ends of a carousel that is not circular; the autoplay toggle is named by `autoplay_label` and says `aria_toggled`. `announcement` gives a `Role::Status` named by the page shown, which changes with it. Off-page cards leave keyboard navigation and the accessibility tree. Keyboard focus stops autoplay until the user restarts it. The dots are one tab stop; their arrows move focus without changing the page, as Fluent's do. | Base `Tabs`, `Tab`, `Button`, plus you |

## Restyled from upstream

Charts, the dock, the virtual list and the code editor are GPUI Kit's, drawn
from the Fluent theme. What each announces is upstream's except where this
table says the component sets it. `StackedBarChart`, `Sparkline` and
`GaugeChart` are this library's, drawn with GPUI Kit's plotting shapes, and
are listed here beside the charts.

| component | role | state and value | who |
| --- | --- | --- | --- |
| Chart | `Role::Image` when it has an `accessibility_label`; no node without one | The name is all a screen reader gets: a chart's marks, axes and tooltip make no node. Put the numbers in the name, in a `Legend` with values, or in a table beside it. | GPUI Kit's `chart` |
| Legend | `Role::List` of `Role::ListItem`s | The list is named "Legend" or by `accessibility_label`, and gives the number of entries as its set size; an entry is named by its label and its value, "Design, 24", and gives its place from 0. The swatch is decoration. | You |
| StackedBarChart | One `Role::List` of `Role::ListItem`s, one a part: carried by the `Legend` below when shown, or by the bar track when `show_legend(false)` | The list is named by `accessibility_label`, "Stacked bar chart" unless set, and gives the number of parts as its set size; a part is named by its label, its value (or `value_label`) and its share, "Builds, 44 GB (34%)", and gives its place from 0. When the legend is shown, the bar track and segments are visual only so each part is announced once. The title and summary are text. The benchmark tick and the empty track are drawn only. Nothing takes focus. | You |
| Sparkline | `Role::Image` when it has an `accessibility_label`; no node without one | The name is all a screen reader gets, so it should say the trend: "Throughput rising from 42 to 92". The line, the area and the end dot make no node. It takes no focus. | You |
| GaugeChart | `Role::ProgressIndicator`, with a sibling `Legend` below in segmented mode unless `show_legend(false)` | Named by `accessibility_label`, "Gauge" unless set; its value is the value label, the zone under the needle (in segmented mode) and the sublabel, "72%, Target, On track". It gives no numeric value, minimum or maximum, and the range captions make no node. It takes no focus. | You |
| Dock | A group's strip is a `Role::TabList` of `Role::Tab`s; the shown panel is in a `Role::TabPanel` | Tabs announce their titles, selected state, position and unsaved state when present. The list announces its size. The panel region is named for the shown tab. The strip has one roving tab stop. Left, Right, Home and End select as they move focus. Delete closes a closable tab, Ctrl+Shift+PageUp/PageDown reorders within a group, and Shift+F10 opens a supplied context menu. Close buttons are out of the tab order. Maximize and Restore share one focus handle. Split and dock-edge resizing use the pointer. | DocumentTabs and `DockSkin` on Base's `dock` |
| VirtualList | `Role::List` when it has an `accessibility_label`; no node without one | The list gives how many items it holds, in view or not, as its set size: only the rows in view are built, so only the list knows. The rows are the caller's: give each `Role::ListItem`, a name and its index as `aria_position_in_set`. The list takes no focus; what the keys do belongs to what is built from it. | You, around Base's `VirtualList` |
| Editor | `Role::MultilineTextInput` on the focused editor | Name from `accessibility_label`, the text as its value, and the action that sets it, through `InputAccessibility` as for Input. F8 at a diagnostic shows and politely announces its location, severity and message. Line numbers, folds and squiggles remain visual. Tab indents and Shift+Tab outdents; the keyboard leaves with Escape and then Tab, or Escape and then Shift+Tab: see "Tab in the code editor" below. | Base `EditorState`, through `set_accessibility` |

## Desktop application

What a desktop application has and Fluent UI React does not. Each row is
this library's own, from the component's tests.

| component | role | state and value | who |
| --- | --- | --- | --- |
| CommandPalette | Named `Role::Dialog` with a `Role::EditableComboBox` editor and a `Role::ListBox` of `Role::ListBoxOption` results | The editor keeps focus and reports the results list as expanded while the palette is open, including when the list is empty. A shared polite `Role::Status` live region hosted by Fluent's `Root` announces keyboard open, highlighted options during arrow/page navigation, and query-driven result updates (NVDA 2025.3.3 verified). Options carry their name, selection, position, availability and shortcut hint, where present. Escape and outside press restore focus. | You |
| ContextMenu | none of its own: the target keeps its role and name | The open menu is `Menu`'s: `Role::Menu`, its items `Role::MenuItem`, `Role::MenuItemCheckBox` or `Role::MenuItemRadio`, focus on the first item when it opens and back on what had it when it closes. Shift+F10 and the Menu key open it from the focused target. GPUI cannot say that an element has a context menu: `has_popup` is for a control that opens one when pressed, as `Button::menu_button()` does. | You, on `Menu` |
| DocumentTabs | `Role::TabList` on the scrollable strip, `Role::Tab` on each tab, `Role::Button` on each close button, scroll button, new-tab button and all-tabs button | `TabList` announces horizontal orientation and `aria_size_of_set` with one roving tab stop; each `Tab` announces `aria_selected`, zero-based `aria_position_in_set`, its title as its name, and `"Pinned"`, `"Modified"` or `"Pinned, Modified"` in its description, followed by the label of its status icon and by its tooltip. Close buttons are named `"Close <title>"` and are not tab stops; `Delete` closes the focused tab, arrows move and select automatically, `Ctrl+Shift+PageUp`/`PageDown` reorder, and `Shift+F10`/Menu open the tab's `ContextMenu`. The all-tabs trigger announces `aria_expanded` and handles `AccessibleAction::Expand` and `Collapse`. | You, on `Button`, `Menu` and `ContextMenu` |
| EmptyState | none of its own; the title `Role::Heading` | The heading is named by the title and gives the level asked for, 2 by default; a blank title makes no node. The description is a `Role::Label`. The icon is decoration. Actions are ordinary buttons and links, reached by Tab in the order given. Nothing is a live region: give the same words to a `PoliteStatus` where they follow what the user did. | You, on `Text` |
| FindBar | `Role::Search`, named by `accessibility_label` ("Find") | The fields are text fields named "Find" and "Replace". The toggles are toggle buttons (`aria_toggled`), named "Match case", "Match whole word" and "Use regular expression"; the chevron says expanded or collapsed and handles `AccessibleAction::Expand` and `Collapse`. The count, or an invalid pattern's message, is a `Role::Status` node named by its words, a polite live region. Previous, next, Replace and Replace all are disabled and stay focusable with no matches. Escape anywhere in the bar closes it and gives focus to `return_focus`. The toggles' Alt keys are not announced: see "Access keys" below. | You |
| FontPicker | `Role::EditableComboBox` on the text field, `Role::ListBox` and `Role::ListBoxOption` for the families | The editor carries the name (`accessibility_label` or the enclosing `Field`), current text, placeholder and expanded state; Base's outer `Role::ComboBox` frame also carries the name, committed family value, expanded state, and `Expand`/`Collapse` actions. The list is named as the field is and gives the number of families as its set size, built or not, since only the rows in view are built; each row is named by its family, says `aria_selected`, gives its place from 0, and requests active-descendant status while the keyboard is on it (GPUI drops active-descendant claims in deferred popups, as noted below). A shared polite `Role::Status` live region hosted by Fluent's `Root` provides the announcements for highlighted families on keyboard open, navigation and committed filtering (NVDA 2025.3.3 verified). With nothing to list, the surface holds "No fonts match" or "Loading fonts…" as a label, and no listbox. Focus stays in the field. Disabled, the editor leaves the tree and a `Select` frame carries the name and the chosen family. | Base `Combobox` and `InputState`, plus Dropdown's option rows in a local virtual list |
| Keycap | `Role::Label`; no node when `presentational(true)` | Its value is the shortcut in words: `Ctrl+Shift+K` as shown on Windows and Linux, and on macOS the symbols spelled out, `Control+Option+Shift+Command+K`; a chord's keystrokes are separated by a space. `accessibility_label` replaces the words. The caps themselves make no node. It takes no focus. | You |
| MenuBar | `Role::MenuBar` round the names; each name `Role::MenuItem`; the open menu as Menu | The bar is named by `accessibility_label`, "Menu bar" by default. A name is named by its text, says whether its menu is expanded, and handles `AccessibleAction::Expand` and `Collapse` (as does the collapsed trigger button); its access key is its key shortcut, `Alt+F`, in GPUI's tree, which does not reach a screen reader: see "Access keys" below. A disabled menu's name is announced as it is drawn, takes no focus and is passed over. The names are not tab stops (Alt or F10 reach them, as on Windows). A menu item's `access_key` is not announced. | You |
| PoliteStatus | `Role::Status` (invisible polite live region) | Zero-size status node hosted by Fluent's `Root` (with a local rootless fallback) for focus-gated announcements that survive cached views and nested deferred overlays while respecting modal layers. Takes no focus and adds no tab stop. See [`docs/components/politestatus.md`](components/politestatus.md). | You |
| SettingsCard | A card with a control makes no node of its own: its title and description are `Role::Label` texts and its control is the control's own node. A clickable card is Card's `Role::Button`, named by its text or its `accessibility_label`. An expander's header is a `Role::Button` named by its title, with its description as its accessibility description | An expander's header announces `expanded` true or false and handles `AccessibleAction::Expand` and `Collapse`. A clickable card or a header is a tab stop, Enter and Space press it; a disabled one is announced disabled and is not a tab stop. A control is a tab stop of its own; GPUI has no "labelled by", so the application gives it the title as its label. A closed expander's items are not in the tree. | You |
| Splitter | The line is `Role::Splitter`, named "Resize" or its `accessibility_label`, with an orientation across the panes (vertical between side-by-side panes) | Its value is the start pane's share of the room in percent, from 0 to 100 (`aria_numeric_value`, min 0, max 100). It is a tab stop; Left and Right (Up and Down when vertical) move it 16px, Home and End to the panes' least sizes. A press does not focus it. | You |
| StatusBar | `Role::Toolbar` named "Status bar" (or its `accessibility_label`) with a horizontal orientation when an item can be pressed, else `Role::Group` so named; a pressable item is Button's `Role::Button`, an item with a menu announces `expanded` and handles `AccessibleAction::Expand` and `Collapse`; a text item is its text, a `Role::Label` whose value is the text or its `accessibility_label` | Not a live region: nothing is announced when an item's text changes. One tab stop per pressable item, Left and Right between them (Base's toolbar), Enter and Space press, Down opens an item's menu. | You |

## What GPUI cannot express

**A relation to another element.** AccessKit has `labelled_by`,
`described_by`, `controls`, `details` and `error_message`, each naming another
node by its `NodeId`. GPUI derives an element's `NodeId` from its global
element id in `accesskit_node_id`, which is `pub(crate)`
(`gpui/element.rs:268`), and offers no other way to learn it. So a Label
cannot point at its control here (`for_control` is for the click and the access
key only), a Field cannot attach its hint, and a combobox
cannot name the list it controls. The convention is to copy the text: the
label becomes the control's `aria_label`, the hint and the error its
`aria_description`. The cost is that the text is fixed when the control is
built, which is every frame in GPUI, so it stays current.

**Access keys.** A control with an `access_key` gives it to GPUI as its key
shortcut, `Alt+S`, except on macOS. GPUI 0.3.0 keeps it in its accessibility
tree and does not pass it to the system, so no screen reader says it. A
`Field`, a `Label` and an `InfoLabel` do not give theirs at all: the node with
focus is the control's, and Base's text editor has no place for a shortcut. If a key matters to
people who do not see the underline, name it where they will hear it, in a
hint or a help page.

**Cached views.** GPUI 0.3.0 builds the accessibility tree during prepaint.
When it replays an `AnyView::cached` view, it skips the elements that add
the view's nodes to the tree (`element.rs:457` and `view.rs:553` in
`gpui-0.3.0/src/`). Focus inside the missing view is then reported as focus
on the window. `Dock` draws its panels uncached while
`window.is_a11y_active()` is true. If your application caches other views,
including parents or children of a dock, check the same flag when drawing
them and skip caching while it is true.

Tab can delay a focus announcement when all four conditions hold.

- Assistive technology is active.
- Focus is on a control in a row or cell.
- That control binds Tab itself and calls `Window::focus_next`.
- The application caches the view containing the composite `List` or
  `DataGrid` and builds the destination before that view.

A screen reader may announce the window for one frame and the destination
on the next frame.

A cached view is also replayed when state it merely draws has changed. A
`List` and a `Tree` tell the view that drew them when their state changes,
and a `DataGrid` tells the view that drew it for the keys, presses and
column drags it takes, so a view that holds one need not observe its state.
State of the application's own is the application's to observe from the
view that draws it.

**Flags and enumerated states with no setter.** Required, invalid, read-only,
busy, modal, has-popup, live-region politeness and `aria-current` have no
`aria_*` method. `AriaProperties` holds none of them (`gpui/elements/div.rs:2195`)
and `write_a11y_info` writes none (`gpui/elements/div.rs:3654-3720`).

There is a way through for an element this project builds:
`a11y_synthetic_children` (`gpui/elements/div.rs:1431`) hands a builder whose
`parent_node()` is the element's own `accesskit::Node`
(`gpui/window/a11y.rs:365`), and any AccessKit setter can be called on it.
Base marks its dialog modal this way (`base/dialog.rs:665`):

```rust
div().id("field").role(Role::Group)
    .a11y_synthetic_children(|builder| builder.parent_node().set_required())
```

Three limits, all real:

- The element must have an id and a role, or the closure never runs.
- An element holds one such closure. A second call replaces the first.
- It runs only while assistive technology is connected, and `ElementSnapshot`
  does not see what it wrote: the snapshot reads `write_a11y_info` alone
  (`base/test_support.rs:518-521`). A flag set this way cannot be checked by a
  headless test. Say so in the component's tests instead of asserting it.

**The same flags on a Base text field.** The editor's node belongs to Base,
and `InputAccessibility` carries a role, a name, a placeholder, an id,
an expanded state and whether the value is exposed, and nothing else
(`base/input/base/state.rs:681-688`). An invalid, required or read-only Input,
Textarea, SpinButton or Combobox therefore cannot say so on the focused
element, and none of them has a description to put it in. Until Base grows
those fields, put the fact in words: for a control it sets up, Field appends
", required", the validation message and the hint to the name it gives the
control. `Field::accessible_description()` is the same words without the
name, for a control that does have a description.

**A disabled Base text field** is handled, but by this project: Base keeps a
disabled editor in the tab order, so `Input`, `Textarea` and `SpinButton` leave
the disabled editor out of the tree and let the frame speak for it. `Combobox`,
`TagPicker` and `FontPicker` already do the same, omitting the disabled editor
and exposing a disabled `Select` frame (`combobox.rs:590,804-810`, matching the
table above). Follow `crates/fluent-components/src/input.rs`.

**The highlighted option of a list in a popup.** GPUI honours
`aria_active_descendant()` only while the focused node is an ancestor of the
claiming node in the tree (`gpui/window/a11y.rs:259-273`). A list drawn with
`deferred` is placed under the window's root, not under the trigger that keeps
the focus, so GPUI drops the active-descendant claim.
Fluent's `Root` hosts a shared polite `Role::Status` live region to work around
this. `Dropdown`, `Select`, `Combobox`, `TagPicker`, `FontPicker` and
`CommandPalette` use it to announce highlighted options on keyboard open,
navigation, type-ahead or committed filtering. In a multiselect `Dropdown`
or `Combobox`, or a `TagPicker` with a text field, a keyboard toggle also
announces the option's new state once the application supplies it, even on
a later frame. Adding Tuesday says "Tuesday, selected, 2 of 5" and removing
it says "Tuesday, 2 of 5". Moving to another option or closing the list
ends the wait for a change.
To add similar announcements to a custom control, use
[`PoliteStatus`](components/politestatus.md).

`MessageBar` and `Toast` use the same host. Their own nodes are not live: a live
node's children are live too in AccessKit, so the buttons in them would be
announced with the text.

**Static text.** This one GPUI can express, with an id: a node needs an id and
a role, and GPUI's own `Text` element is a `Label` only when it has an id
(`gpui/elements/text.rs:183`). Fluent `Text` supplies both. A text made from a
string is a `Role::Label` whose value is the string, as GPUI Kit's own `Label`
is (`gpui-component-1.1.0/src/label.rs:257-263`); AccessKit reads a label's
text from its value (`accesskit_consumer-0.38.0/src/node.rs:727-730`). On Linux
the node is an AT-SPI `label` named by the string, which was read from a
running gallery; in AccessKit's source it is a UI Automation `Text`
(`accesskit_windows-0.34.0/src/node.rs:65`) and an AX static text
(`accesskit_macos-0.26.3/src/node.rs:44`, its text given as the value,
`:323-339`, `:536-553`), neither of which was read. `Text::with_heading_level(1..=6)`
makes it a `Role::Heading` named by the string, at AccessKit's level, which
counts from 0.

The id is the caller's when there is one (`Text::with_id`), and otherwise
comes from where `Text::new` was called (`ElementId::CodeLocation`, as GPUI
Kit's `Label` does). One line in a loop makes many texts at one call site, and
GPUI panics in a debug build on two nodes with one id path and drops the
second in a release build (`gpui/window/a11y.rs:412-423`). So the call site is
the id of a wrapper that makes no node, and the text is its child `text#N`: N
is the text's place among the texts that call site has laid out under that
parent in the frame being drawn, 0 for the only one. The places are kept in
the wrapper's element state and are held by the elements of the frame, which
GPUI drops when the frame is done, so every frame counts from 0 in layout
order and the ids are the same from frame to frame while the texts are. They
are not an identity: when a row without an id of its own leaves a list, the
texts after it each take the place before, and a screen reader is told those
nodes changed their words. Give the rows ids, or the texts.

`Keycap` uses the same rule. Shortcuts made in a loop by `new`, `chord` or
`for_action` get separate labels (`keycap#0`, `keycap#1` and so on), even
when they show the same keys. With `with_id`, the label and its parts stay
under the given id.

What is not read, by rule 6: a text that names a control (every label this
library draws in a button, a check box, a radio, a switch, a tab, an option, a
menu item, a tree or list row, a tag, a breadcrumb item, a Nav row, a spinner,
a legend entry), a `Label`, a Field's label, hint and message (they are in the
control's name), a dialog's and a drawer's title (the surface's name), a
toast's title and body and a MessageBar's (its name and description),
a badge's text, a RatingDisplay's numbers (in the image's name), the window's
title in a title bar, and a Persona's first line when its avatar is named the
same. What is read: a dialog's description, a `Text` among the children of a
dialog, a drawer, a card, a popover or a page, a toast's subtitle, a Persona's
other lines, a tree row's description, and a Nav section header, which is a
heading of level 2 as Fluent's `h2` is.

A string that is not in a `Text` is still not read: `div().child("words")` has
no id. A MessageBar's and a toast's body are read when they are announced, and
after that are its description, which UI Automation gives as
`FullDescription` (`accesskit_windows-0.34.0/src/node.rs:1310`).

**Opening something through the platform's API.** GPUI answers Click, Focus
and Blur by default (`gpui/window.rs:8069-8131`) and nothing for Expand or
Collapse. AccessKit offers a node that has an expanded state UI Automation's
ExpandCollapse pattern instead of Invoke (`accesskit_consumer-0.38.0/src/node.rs:653-668`).
Fluent handles `AccessibleAction::Expand`
and `Collapse` (`crates/fluent-components/src/expand.rs`) across all
Fluent-owned expandable controls (`Menu` triggers and submenu rows, `Tree`
branches, `Button::expanded`, `SplitButton`, `FindBar` chevron, `MoreTab`,
`Accordion`, `Nav`, `Tag`, `SettingsExpander`, `Popover`/`TeachingPopover`
triggers, `InfoButton` and `AvatarGroup` overflow). Base's `Select` handles
`Expand` and `Collapse` on `Dropdown`, `Select`, and the outer `ComboBox`
frame of `Combobox`, `TagPicker` and `FontPicker`. On Linux the opposite half is
still missing upstream: AccessKit's AT-SPI adapter sets no Expandable or
Expanded state (`accesskit_atspi_common-0.19.1/src/node.rs:301-383`), so
`aria_expanded` reaches Windows but not Orca. Set `aria_expanded` anyway; this
remaining gap is upstream.

**Focus moved along the tab order while a frame is drawn.** A composite
`List` has two end stops after its rows. They draw nothing and have no
accessibility nodes. When Shift+Tab lands on the last end stop, the list
takes focus as it is drawn and reports its keyboard row. A navigable
`DataGrid` uses the same end stops and hands focus to the last ordinary
cell control, or to itself if there is none.

If code calls `Window::focus_prev` or `Window::focus_next` during a draw
and reaches an end stop after the collection was built, GPUI sends the
tree before the focus listeners run. It reports focus on the window for
that frame because the end stop has no node (`window.rs`, `draw_roots`
and `window/a11y.rs`, `finalize`). The listener moves focus and the next
frame names the destination. See also **Cached views** above for the
case where a control handles Tab itself.

**Tab in a Textarea.** Base binds Tab to IndentInline and Shift+Tab to
OutdentInline, and every multi-line input answers both by indenting
(`base/input/base/state.rs:240-241`, `:6436-6437`;
`base/input/editor/indent.rs:253-288`), with no option to change that. A
Fluent `Textarea` does not leave it so: inside its frame the two bindings are
unbound (`textarea.rs`, `init`), so Tab and Shift+Tab fall through to the
window root's focus traversal, as they do from a single-line `Input`. Tab
moves on, Shift+Tab moves back, neither changes the text, and both stay
inside a focus trap. Base's own `Textarea`, used without Fluent's frame, still
indents.

**Tab in the code editor.** Tab indents and Shift+Tab outdents. Base handles
Escape first to close its menus, dismiss a hover or collapse multiple carets.
When Base passes Escape on, Fluent arms the exit (`editor.rs`,
`Mode::Leaving`). The next Tab or Shift+Tab uses the window root's normal
focus traversal. Any other non-modifier key, edit, pointer press in the
editor or loss of focus ends the exit.

F8 at a diagnostic shows and politely announces its severity, line, column
and message. When a diagnostic is visible, Escape passed on by Base dismisses
it and arms the exit without reaching a surrounding dialog. Otherwise the
editor arms the exit and passes Escape to its parent. Explain these shortcuts
near the editor because its text input has no description for them.

## Focus indicators

Fluent draws keyboard focus three ways, and `fluent_components::focus` has
two public helpers for the two ring shapes:

- `focus_outline(theme, window)` is the ring just outside a control with no
  stroke of its own, such as a checkbox.
- `focus_outline_inset(theme, window)` is the same ring at the control's
  inside edge, `stroke.thick` of `stroke_focus_2` with the same corners, for
  a row or a cell in a clipped container where an outside ring would be cut
  off. It is at inset 0, so it is symmetric and needs no mirroring in a
  right-to-left layout.

Both are children of a `relative()` control, added only while it has
keyboard focus, and take no part in layout or pointer input:

```rust,ignore
use gpui_fluent_ui::component::focus::{focus_outline, focus_outline_inset};

// A checkbox: the ring goes around the relative() control.
let mut checkbox = div().relative();
if keyboard_focus {
    checkbox = checkbox.child(focus_outline(cx.fluent(), window));
}

// A row in a scrolling list: the ring goes inside the relative() row.
let mut row = div().relative();
if keyboard_focus {
    row = row.child(focus_outline_inset(cx.fluent(), window));
}
```

Both helpers use `stroke_focus_2` by default. In High Contrast they pick up
a highlighted row's contrasting foreground when the row lays out its children.
For custom `List::content`, call the helper in the returned child's
[`RenderOnce::render`](high-contrast-rows.md#drawing-custom-content). The
callback that builds the row runs too early to see its foreground.

**Opening a dialog.** The dialog root takes keyboard focus during prepaint,
after the host has checked whether to report itself as focused. On that draw
the accessibility tree and the frame's focus path can still point to the
opener. If the opener has disappeared and no node claims focus, assistive
technology receives the window as the focus target. Once the dialog's
controls are registered, the next draw normally reports the chosen control,
or the dialog itself if it has no focusable controls.

## App contrast colours and text size

The default theme uses the published palettes and 100% text. The app can
supply five opaque colours from its preferences or a platform integration.
Fluent does not discover OS colours. The gallery's **Foundations → Brand
ramp** page previews light and dark examples without changing the app.

```rust
use gpui_fluent_ui::{App, rgb, theme::{ContrastPalette, FluentAppearance, FluentTheme}};

fn use_light_contrast(cx: &mut App) {
    let palette = ContrastPalette {
        canvas: rgb(0xfffce8).into(),
        text: rgb(0x171717).into(),
        highlight: rgb(0x422080).into(),
        link: rgb(0x002991).into(),
        disabled: rgb(0x545454).into(),
    };
    FluentTheme::update(|theme| theme.set_contrast_palette(Some(palette)), cx);
    FluentTheme::change(FluentAppearance::HighContrast, cx);
}
```

The palette applies only in high contrast and survives appearance and brand
changes. Pass `None` to restore Teams. The canvas doubles as ink on highlighted
and solid primary fills. Check each other colour against the canvas, including
the highlight used for keyboard focus. Use `theme.is_dark()` to account for a
light canvas. The appearance enum describes the original published palette.

### Following the system's light or dark setting

`FluentTheme::follow_system_appearance(cx)` shows the system's light or dark
appearance and changes with it. Keep the subscription. It never replaces a
high-contrast theme, and `FluentTheme::change` ends it, so a user's own choice
stands. An appearance your application forces on macOS hides the system's. GPUI does not report the system's high contrast setting: offer high
contrast as a choice of its own.

### Text-only scaling

After initialisation, choose a fixed application preference with
`FluentTheme::update(|t| t.set_text_scale(1.5), cx)`. To follow GPUI instead,
store the subscription returned by `FluentTheme::follow_text_scale(1.5, cx)`
on a long-lived owner. This example uses 150% as the minimum, including when
the backend only reports 100%. Use `1.0` for the platform setting alone.
Dropping the subscription stops updates and leaves the current size in place.
On Windows, GPUI 0.3.0 does not read the system's Text size setting, so `1.0`
stays at 100% there until the first GPUI release that contains
[zed-industries/gpui#774](https://github.com/zed-industries/gpui/pull/774).
Wayland forwards changes. The pinned Windows and macOS backends lack
equivalent live notifications. X11 can already include the desktop text
scale in `Xft.dpi`. An explicit application minimum can compound that scale.

Each update scales the published font sizes, line heights and named styles
together from 100% through 225%. It preserves weights, Fluent spacing tokens, strokes and
display scale. The window root sets one `rem` to `font_size.base_400`, so
GPUI spacing in rems also grows. Use `theme.spacing` for fixed gaps. Apply custom size overrides after scaling. Let text wrap,
use content-driven heights and leave room for focus strokes. Fixed-height
controls, truncated labels and virtual lists with cached row heights need
individual checks. **Foundations → Typography** previews reflow locally.
The [focused layout test](../crates/fluent-theme/tests/reflow.rs) checks a
narrow paragraph and a focused action at six sizes.

## High Contrast colour pairs

In the default `FluentAppearance::HighContrast` (`ColorTokens::teams_high_contrast()` in
`crates/fluent-tokens/src/generated.rs`), resting surfaces (`neutral_background_1`–`8`,
`neutral_card_background`, `brand_background_2`, `status_*_background_{1,2}`,
`palette_*_background_{1,2}`) are black (`#000000`) with white (`#ffffff`)
foregrounds. Highlight fills flip to either **white (`#ffffff`)** or **cyan
(`#1aebff`)**, so any text or glyph over them must switch to a foreground token
that resolves to **black (`#000000`)** in High Contrast. For content an
application draws inside a highlighted row, see
[content on a highlighted row](high-contrast-rows.md).

Every pair below is checked against `web_light`, `web_dark` and
`teams_high_contrast` in `crates/fluent-tokens/src/generated.rs`:

### Filled badge, primary and title-bar fills

| Surface token | High Contrast fill | Matching foreground | High Contrast foreground |
| --- | --- | --- | --- |
| `brand_background`, `brand_background_{hover,pressed,selected}` | `#ffffff` / `#1aebff` | `neutral_foreground_on_brand` | `#000000` |
| `status_danger_background_3`, `status_danger_background_3_{hover,pressed}` (e.g. title-bar close hover/press) | `#ffffff` / `#1aebff` | `neutral_foreground_on_brand` | `#000000` |
| `status_success_background_3`, `status_warning_background_3` | `#ffffff` | `neutral_foreground_on_brand` | `#000000` |
| `palette_red_background_3`, `palette_green_background_3`, `palette_dark_orange_background_3` (filled badges) | `#ffffff` | `neutral_foreground_on_brand` | `#000000` |
| `palette_yellow_background_3` (filled warning badge; light in all themes) | `#ffffff` | `neutral_foreground_1_static` | `#000000` |
| `neutral_foreground_1` (filled important badge) | `#ffffff` | `neutral_background_1` | `#000000` |

### Neutral, card, subtle and transparent hover / pressed / selected surfaces

All `_hover`, `_pressed` and `_selected` variants of `neutral_background_{1..5,7}`,
`neutral_card_background`, `subtle_background` and `transparent_background`
resolve to cyan (`#1aebff`) in High Contrast. Switch the foreground to the
matching interactive state token on hover, press and selection:

| Resting foreground | Surface state (`_hover`, `_pressed`, `_selected`) | Matching foreground | High Contrast foreground |
| --- | --- | --- | --- |
| `neutral_foreground_1` (`#ffffff`) | `#1aebff` | `neutral_foreground_1_{hover,pressed,selected}` | `#000000` |
| `neutral_foreground_2` (`#ffffff`) | `#1aebff` | `neutral_foreground_2_{hover,pressed,selected}` or `neutral_foreground_2_brand_{hover,pressed,selected}` | `#000000` |
| `neutral_foreground_3` (`#ffffff`) | `#1aebff` | `neutral_foreground_3_{hover,pressed,selected}` or `neutral_foreground_3_brand_{hover,pressed,selected}` | `#000000` |
| `neutral_foreground_5` (`#ffffff`) | `#1aebff` | `neutral_foreground_5_{hover,pressed,selected}` | `#000000` |

### Invalid fields

A field marked `invalid(true)` has red strokes until it takes focus, as in
Fluent. In High Contrast that red, `palette_red_border_2`, is the colour of the
ordinary strokes, so an invalid field at rest looks like a valid one. Put the
control in a `Field` with
`with_validation(FieldValidationState::Error, message)`. Its icon and message
show in every theme, also while the control has focus.

### Common traps

- **A shared suffix does not make a pair.** `status_danger_foreground_inverted`,
  `status_success_foreground_inverted`, `status_warning_foreground_inverted`,
  and `palette_{red,green,yellow}_foreground_inverted` all resolve to white
  (`#ffffff`) in High Contrast. Pairing `status_danger_background_3` with
  `status_danger_foreground_inverted` paints white on white.
- **Static and secondary inverted foregrounds stay white.**
  `neutral_foreground_static_inverted` and `neutral_foreground_inverted_2` are
  both `#ffffff` in High Contrast (unlike `neutral_foreground_inverted`, which
  is `#000000`).
- **Resting foregrounds fail on cyan highlight surfaces.** Leaving text or an
  icon on `neutral_foreground_{1,2,3,4,5}` or `brand_foreground_1` (`#ffffff`)
  when its container switches to a `_hover`, `_pressed` or `_selected` neutral
  or subtle fill paints white on `#1aebff` cyan.
- **`brand_foreground_2_{hover,pressed}` stay white (`#ffffff`)** in High
  Contrast because they pair with `brand_background_2_{hover,pressed}`, which
  stay black (`#000000`), not with `#1aebff` surfaces.
- **Invisible strokes in Light and Dark become outlines in High Contrast.**
  `transparent_stroke` is `#ffffff` and `transparent_stroke_interactive` is
  `#1aebff` in High Contrast (both transparent in Light and Dark), which is how
  filled badges, cards and controls keep a visible boundary.

## Test the Gallery

Run the headless tests with debug assertions enabled. The default run
checks the accessibility tree on every page and samples up to 48 Tab
presses per page. Set `A11Y_PAGES` to focus on selected pages, or use
`A11Y_WALK=full` to visit every stop, check focus return and exercise
overlays at each stop.

```sh
cargo test --profile audit -p fluent-gallery --test accessibility
A11Y_PAGES=menu,dialog cargo test --profile audit -p fluent-gallery --test accessibility
A11Y_WALK=full cargo test --profile audit -p fluent-gallery --test accessibility -- walk_pages
```

Inspect the page trees, keyboard reports and overlay reports in
`target/tmp/a11y-audit/`. The full walk also checks that each entry in
[the exceptions list](../apps/gallery/tests/accessibility/exceptions.txt)
still matches a finding. See the [platform tools](../tools/a11y-audit/)
to inspect the native accessibility tree.

## Check with a screen reader

Headless tests inspect the tree that GPUI sends to the platform. They
cannot tell you what a screen reader will say. Test your application's
actual views with the readers and operating systems you support.

- On Windows, start the screen reader before your application and try
  selecting text on several fresh starts. If NVDA stays silent, moving
  focus away and back can help, but does not always work. GPUI 0.3.0 shows
  the window before installing AccessKit, so Fluent's `Root` announces the
  window and its focus again. Without `Root`, use
  `NotifyWinEvent` in the `open_window` root-view builder if accessibility
  is enabled and the window is visible. Send `EVENT_OBJECT_SHOW`
  (`OBJID_WINDOW`, `CHILDID_SELF`), then `EVENT_OBJECT_FOCUS`
  (`OBJID_CLIENT`, `CHILDID_SELF`) only if the window is in the foreground.
  Use NVDA to check highlighted options in editable pickers: `TagPicker` can
  send UI Automation events without consistent NVDA speech; use
  [the UI Automation script](../tools/a11y-audit/expand-collapse.ps1)
  to check expansion and collapse separately.
- On macOS, VoiceOver can report an empty table for a composite `List`
  because of the way AccessKit exposes `AXRows`.
- On Linux, inspect the AT-SPI tree alongside Orca's announcements. Check
  the expanded state of controls explicitly, as described above.

Full application coverage with screen readers, Windows Narrator, static
text through UI Automation and headless macOS AX inspection remain
unverified.

**Composite List.** Tabbing into the list announces
the row the keyboard is on; the next Tab speaks the first control in that
row; Tab from the row's last control speaks the stop after the list.
Shift+Tab from that stop speaks the row again, and not a control in a row.
The window's title is not spoken between any two of these.

For a `DataGrid` with a button in an ordinary cell of each row and a
`Group` cell: Tab into the grid speaks the cell the keyboard is on; the
next Tab speaks the first row's button, and each Tab after it the next
row's; Tab from the last speaks the stop after the grid. Shift+Tab from
that stop speaks the last row's button. With the keyboard on a `Group`
cell, Enter speaks the cell's first control, Tab its next and then its
first again, and Escape the cell. The window's title is not spoken between
any two of these.
