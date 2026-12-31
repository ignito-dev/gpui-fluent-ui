# Changelog

## 0.3.6-alpha (unreleased)

- **Visible change.** Long menus, popup lists and command palette results now
  show arrows only in directions you can scroll. Hover to scroll one row
  at a time. Click or tap to page.

- **Visible change.** In a `Nav`, a selected sub-item now shows its selection
  bar. Footer rows line up with the rows above, and a selected one shows its
  bar too. A nav with a footer is 6px taller. In High Contrast the bar stays
  visible under the pointer and while pressed.

- Hiding a modal after its first frame no longer causes a panic when
  `TitleBar` is nested up to four layers deep in GPUI `deferred` elements.
- Wrap a full-window modal backdrop in `modal_backdrop` when using
  `gpui-base`'s `Dialog` to keep the window buttons, drag regions and
  resize edges usable.
- `FluentTheme::follow_system_appearance` follows the system's light or dark
  setting until you drop its subscription or choose a theme.
- `layout::ScrollArea` is a scrolling region with Fluent's scrollbar. Its
  `tab_stop` lets the keyboard scroll one that has no controls in it.
- `EmptyState` is what a page or a pane shows when it has nothing: an icon, a
  title, a description and buttons.
- `Splitter::start_fraction` sizes the start pane by its share of the space, and
  `on_resize_fraction` reports the share the user chose. The share stays when the
  window changes size.
- `Tab::count` shows a number on a tab. The tab's accessible name and the
  overflow menu include it.
- `SettingsCard::with_validation` shows an error, warning or success message.
  `SettingsCard::field_control` marks its control invalid and names it.
- `Icon::from_svg` draws your own SVG from its bytes, with no `AssetSource`.
  Controls size and colour it as they do bundled icons.
- An agent skill, `skills/gpui-fluent-ui`, helps a coding agent build an
  application: which component to use, a window from its parts, and mistakes
  to avoid. The `gpui-fluent-ui` package carries it in `agents/`.
- `examples/app_shell.rs` is a small application to start from, explained in
  [Your first app window](docs/first-app-window.md).
- A toast now stops the pointer. Hovering, clicking or scrolling on one no
  longer also acts on what is under it.
- `Breadcrumb`, `Rating` and `RatingDisplay` now draw a custom SVG that sets a
  fill or stroke on its root element, and give `currentColor` the control's
  colour. A collapsed breadcrumb item keeps its custom glyph in the overflow
  menu.
- A hidden tab's item in the overflow menu now uses the tab's
  `accessibility_label`.
- The keys that scroll a focused `Page` no longer also reach the
  application's own key handlers around it.

## 0.3.5-alpha (2026-12-28)

- On Linux, the edges that resize a window with its own frame now reach only 4px
  into it. They covered most of the window buttons and the outer part of a
  scrollbar.
- With its list open, a `Dropdown` or `Select` now tells a screen reader which
  option the keyboard is on; in a multiselect `Dropdown`, toggling an option
  says "selected" when added and drops "selected" when removed. An empty
  `Dropdown` or select-only `TagPicker` now also announces its first chosen
  value on Windows.
- In a multiselect `Combobox` or a `TagPicker` with a text field, a screen
  reader now says which option Enter added or removed. These controls and
  multiselect `Dropdown` also report a choice the application applies on a
  later frame.
- The focus ring and screen reader now follow focus when a menu closes, a drawer
  opens or a control in a dialog or row disappears during a redraw.
- On Windows, NVDA now usually announces text selections even when it
  starts before the application.
- A `List`, `Tree`, `AutoSuggestBox`, `Editor` or `TimePicker` drawn in a view
  with its state's entity id no longer freezes the window when that state changes.
- On Windows and Linux, a screen reader now says the `accessibility_label` of a
  text `StatusItem`. Such an item had no name there.
- On Windows, the headings of an `Accordion` and of the groups in a
  `CommandPalette` now have the right level. It was one too deep.
- A screen reader now gets every `Keycap` made in a loop, and every
  `NavigationToggle`, standalone `Toast` and inline `MenuList` drawn side by
  side without ids. A debug build could panic and a release build could
  leave all but the first out of the accessibility tree.

## 0.3.4-alpha (2026-12-26)

- A key that your application stops with `cx.stop_propagation()` stays stopped when
  it comes right after an access key that scrolled to its control. Its shortcut ran
  nevertheless. Such an access key now does its work at once, not in the next frame.
- What the library notes about a window ends with the application. Of two tests one
  after the other on the same thread, the second could lose its focus, a held Enter
  or the height of its title bar to a window that the first had left open. Tests no
  longer have to remove their windows for that.

## 0.3.3-alpha (2026-12-25)

- **Behaviour change:** a modal `Dialog` or `Drawer`, a trapping `Popover` and an
  `AccessKeySurface` with reach `Modal` or `Trapping` ignore a key that was held
  before they opened, until it is released. A key held in another program counts
  too: one that arrives within 0.7 s of the window opening or becoming active is
  ignored, and so are its repeats. Bindings behind the surface don't hear it
  either. In a window that has been active for longer, a new press answers at
  once. Tests on a simulated clock must advance it by 0.7 s after they open or
  activate a window.
- **Behaviour change:** when several controls have the same access key, it goes
  through them by `tab_index`, then in the order they are drawn, starting after
  the control with the focus. It went by the order they are drawn alone.
  `tab_group` isn't taken into account.
- `Dialog::access_keys_without_alt` and `AccessKeySurface::access_keys_without_alt`
  let a letter press its control without Alt, as in a message box of Windows. Off
  by default, for dialogs without a text field, and without effect on macOS. The
  letter goes to a text field, an editor or a list with type-ahead if one has the
  focus.
- `Button::focus_on_access_key(false)` leaves the focus where it is when the
  button's access key presses it. A click still focuses the button.
  `focus_on_press(false)` covers both, as before.
- `Text::access_key` underlines a letter in a text of your own when the surface it
  is drawn in shows its access keys, for example in a title inside a `Button`. It
  only draws the line: the control needs its own `access_key`.
- `Tooltip::shown_bounds` gives the bounds of every tooltip on the screen in a
  window, those of the library's own controls included, and
  `Tooltip::observe_shown` tells when that changes. An application can use them to
  refuse a decision while a tooltip covers the question.
- `TabDrag`, what a dragged tab of `DocumentTabs` carries, is public. An element
  outside the strip can take the tab with `on_drop::<TabDrag>` and read
  `strip_id()` and `tab_id()`.
- A long label in the button of a `Menu`, `Popover`, `TeachingPopover` or
  `Tooltip` is cut with "…" if the button has `max_w_full()`, a `max_w` in pixels
  or `overflow_hidden()`. The button left its row. The same goes for a
  `SplitButton` and a `Dropdown` beside other controls in a narrow row.
- A tab of `DocumentTabs` that closes while another is dragged no longer makes the
  drop move the wrong tab.

## 0.3.2-alpha (2026-12-24)

- `AccessKeySurface` says that a floating window you draw yourself is a surface
  over the page. Its access keys then come before the application's shortcuts
  while the keyboard is in it, as a `Dialog`'s do. `AccessKeyReach` says whether
  they answer from elsewhere, and whether the page's do while it is open.
- **Behaviour change:** the access key of a `Field`, a `Label` or an `InfoLabel`
  selects the whole text of the one-line field it focuses, as in a dialog of
  Windows, so typing replaces the text. It moved the keyboard there and left the
  caret. This goes for `Input`, `SearchBox`, `SpinButton`, `Combobox`,
  `FontPicker`, `TagPicker`, `AutoSuggestBox` and `DatePicker`. A `Textarea` and
  an `Editor` keep their caret, and Tab, a click and a program that sets the
  focus select nothing.
- **Behaviour change:** a `Dialog`, an overlay `Drawer`, a `Popover` or a
  `TeachingPopover` that the keyboard opened underlines its access keys from the
  start until it closes, as Windows does. Alt pressed while one is open does the
  same, and the underlines stay after Alt is let go of. They showed only while
  Alt was held. One opened with the pointer shows none until then, the page behind
  is as it was, and macOS underlines none.
- A press on a disabled item, on an item with a submenu or on the edge of a
  `Menu` inside a `Popover` leaves the popover open. It closed the popover. The
  same goes for a `SplitButton`'s menu and a `ContextMenu`, for the lists of a
  `Dropdown`, `Combobox`, `Select`, `AutoSuggestBox`, `TagPicker` and
  `FontPicker`, and for the calendar of a `DatePicker`. A press in a
  `CommandPalette` opened from a popover leaves the popover open too: it closed
  it, and a palette drawn in the popover went with it before its command ran.
- **Behaviour change:** a control that Tab or an access key scrolls into view in
  a `Page`, a `Dialog`, a `Drawer` or a region with `reveal_tab_focus` comes to
  rest 2px from the edge, so that its focus ring is whole. The edge cut the ring
  off. Where the region has less room than that, it gives what it has.
- The grip of a `Textarea` starts from the `h` the textarea was given, also where
  that is over Fluent's most or under its least, and can be dragged back to it.
  The first drag of one with `.h(px(400.))` made it jump to 264px. A drag also
  starts from the height the textarea has when the `h` or the text scale changed
  since.
- The library starts about 18 ms sooner on macOS. It asks the system for Segoe UI
  by name and no longer lists every installed font. The font it chooses is the
  same, but for an application that registers a Segoe font itself before
  `init`: there, select it with `FluentTheme::set_font_family`.

## 0.3.1-alpha (2026-12-24)

- `MenuItem::secondary_text` shows quiet text at an item's trailing edge, before
  any shortcut: the value of a variable, the size of a file. It ends in an
  ellipsis where there is no room, and a screen reader reads it after the item's
  text. `MenuItem::accessibility_label` names an item apart from what it shows.
- A screen reader reads a menu item's `sub_text`, as the item's description.
- `Menu::with_align(MenuAlign::End)` lines a menu's trailing edge up with its
  trigger's, for a trigger at the end of a field or a toolbar.
- **Behaviour change:** a menu with no room under its trigger opens upwards when
  there is room above it. It was pushed up over the trigger. The same goes for a
  `ContextMenu` and `Menu::at`, which open upwards from their place, and for the
  menus of a `MenuBar` and a `SplitButton`. A `StatusBar`'s menu, which opens
  above, turns downwards. A menu that has room is where it was.
- **Behaviour change:** in an application whose control size is
  `FluentSize::Small`, the header of an extra-small `DataGrid` or `Table` is 24px
  tall instead of 32px. It stays 32px with a grid's selection column, or with a
  checkbox in a table's header, and in every other application.
- `DataGrid::with_row_height` sets how tall each row is, the line under it
  included. The page keys and `DataGridState::scroll_to_row` go by it.
- **Behaviour change:** a row of a `DataGrid` is always tall enough for one line
  of its text. At a large text scale an extra-small or small grid cut it off.
- **Behaviour change:** when the edge of a scrolled `DocumentTabs` strip, or of
  a `Dock`'s tabs, hides the start of a tab's title, the tab's close button or
  pin is no longer drawn and cannot be pressed. Its room stays, so nothing
  moves. A press there selects the tab, and a middle-click scrolls it into view
  instead of closing it, so a press never closes a document whose name is out of
  view. The keyboard and screen readers close such a tab as before.
- A screen reader can press the close button of a tab that is scrolled out of
  view.
- **Behaviour change:** a `Dialog` follows `change_control_size`. In an
  application whose size is small it keeps 16px around its content in place of
  24px, puts 8px between the description and the children in place of 12px, and
  has a title of 16px (`Subtitle2`) in place of 20px. A dialog with a close
  button is about 24px shorter. Nothing changes in any other application.
  Add `Dialog::with_density`: `.with_density(FluentSize::Medium)` gives one
  dialog Fluent's sizes back. An application that sets `spacing.vertical.xxl` to
  zero to remove a dialog's padding needs it too, because a small dialog uses
  `spacing.vertical.l`.
- **Behaviour change:** the title of a `Drawer` at Small density is `Subtitle2`
  in an application whose size is small.
- A `Textarea` takes a height in pixels or rems that is under Fluent's least or
  over its most: `.min_h(control_size(cx).control_height())` on a state with
  `auto_grow(1, rows)` is one row as high as the controls beside it, and grows
  with its text. It never got lower than 44, 56 or 68px, and `.h(px(400.))` left
  the lower part of the box empty. The resize grip keeps to the textarea's own
  `min_h` and `max_h`.
- What an application cuts off a `TitleBar` with `overflow_hidden` is not drawn
  and takes no press while a modal dialog is open. The window buttons were drawn
  whole over the dialog's scrim, and a press on the hidden part moved the window,
  or maximized it when it was a double click.
- A placeholder that is wider than a disabled `Input`, `Combobox`, `FontPicker` or
  `TagPicker` ends in an ellipsis.

## 0.3.0-alpha (2026-12-24)

- **Breaking change:** the library is built on GPUI Kit 1.1.0 and pins `gpui-kit`
  and `gpui-base` to `=1.1.0`. An app that names either in its own `Cargo.toml`
  must move that to `=1.1.0` in the same step, or Cargo finds no version that
  suits both. An app that added `gpui-base = "=1.0.0"` to hold an earlier
  version of this library back can remove the line. GPUI is still 0.3.0.
- **Behaviour change:** on Windows and Linux, Shift+Delete in a text field cuts
  the selection instead of deleting it, and does nothing when nothing is
  selected; it used to delete the next character. Ctrl+Insert copies and
  Shift+Insert pastes. Nothing changes on macOS.
- **Behaviour change:** a modal `Dialog` is drawn at a higher priority than
  before: 1010, and 1000 more for each one opened from another. What an app
  draws over dialogs itself, with GPUI's `deferred` and a priority under that, is
  now under them.
- **Behaviour change:** a `Tooltip` that the pointer or the keyboard brings up is
  drawn over everything an app draws with GPUI's `deferred`. It was under what
  has a priority over 200.
- The window buttons, the free space of a `TitleBar` and the resize edges work
  while a modal dialog inside another dialog, a `Drawer` or a `Popover` is open.
  A press on them closed the inner dialog.
- The caret in Arabic and Hebrew text is where the next letter goes: at the
  right of the first letter and the left of the last. A click and the ends of a
  selection follow.
- Text that an input method is still composing stays in the field when the focus
  leaves it by Tab or a click, instead of remaining marked.
- **Known issue:** in a left-to-right field with an Arabic or Hebrew placeholder,
  the caret is at the right of the placeholder until something is typed. It is
  where it should be in a right-to-left layout.
- A modal dialog opened from inside a `Popover` is drawn over the popover, and an
  overlay `Drawer` opened from a dialog the application made of Base's `Dialog`
  over that dialog. They were drawn under.
- The focus ring of a table header, a `DataGrid` cell or an item of a `MenuList`,
  and the grip that resizes a column, show inside a `Popover`, an `InfoLabel`, a
  `TeachingPopover` and an application's own Base `Dialog`. They were hidden
  behind it.
- In the code editor, indenting several lines leaves the empty ones empty and
  skips a line the selection only reaches the start of, and outdenting takes out
  a partial indent or a leading tab.
- `EditorState::insert_completion`, for an app that draws its own completion
  list, also makes the item's additional edits, such as an import. Undo takes
  them back together with the completed word.
- A space typed after the number in a `SpinButton` no longer gives the next step
  a decimal place more.
- Choosing the selected tab of `DocumentTabs` again scrolls it back into view by
  key and by action too: Enter, Space, Home, End and `ActivateTab`. A click and
  the all-tabs menu did so already. A selected tab that is all in view no longer
  moves by a pixel when it is chosen again.
- Add `DocumentTabsState::reveal`, which scrolls a tab into view for an
  application that draws its own list of the open tabs. It selects nothing and
  moves no focus.
- **Behaviour change:** Enter and Space on a focused document tab call
  `on_select` once, when the key is let go. They called it when the key went
  down, again when it was let go, and for each repeat of a held key.
- **Behaviour change:** the unsaved dots of document tabs in the Connected
  appearance have the brand colour. They had the text colour of their tab, which
  `DocumentTabs::brand_unsaved_marks(false)` gives them again.
- **Behaviour change:** document tabs in the Underline appearance, and with them
  the tabs of a dock, no longer show a dot for unsaved changes. They look as they
  do without changes, and keep their close button. Screen readers and the all-tabs
  menu still say "Modified". `DocumentTab::status_icon`, and
  `DockPanel::status_icon` in a dock, can show the changes on a tab. See
  [Unsaved changes on Underline
  tabs](docs/components/documenttabs.md#unsaved-changes-on-underline-tabs).
- Add `DocumentTab::status_icon`, which shows an icon after the title of a
  document tab, with a label for screen readers and the all-tabs menu. See
  [Marking tabs](docs/components/documenttabs.md#marking-tabs).
- Add `DockPanel::status_icon`, which does the same for the tab of a docked
  panel. Panels that don't implement it look as they did. See [Status
  icons](docs/components/dock.md#status-icons).
- **Behaviour change:** small menus have no gap between their rows in a compact
  application, one that called `change_control_size(FluentSize::Small, cx)`. They
  have a row every 24px, where it was every 26px. Medium menus, and small ones in
  any other application, keep the 2px.
- Add `MenuList::with_row_gap`, which sets the gap between the rows of a menu and
  its submenus. `with_row_gap(px(2.))` gives a compact application the gap it
  had. See [Menu](docs/components/menu.md#sizes).
- **Behaviour change:** the small lists of `Dropdown`, `Combobox`, `Select`,
  `AutoSuggestBox`, `TagPicker` and `FontPicker` have no gap between their rows in
  a compact application either. Lists with 32px rows, and small ones in any other
  application, keep the 2px. `with_listbox_size(FluentSize::Medium)` keeps 32px
  rows, with their gap, in the list of a compact `Dropdown` or `Combobox`.
- Fix the open lists of `Dropdown`, `Combobox`, `Select`, `AutoSuggestBox` and
  `TagPicker` losing sight of the option the keyboard is on when the application
  changes its density or text size.
- Add `AccessKey`, for a control whose underlined letter is not the first one in
  its label: `access_key(AccessKey::new('c').at(6))` underlines the c of "case" in
  "Match case". Every `access_key` now takes `impl Into<AccessKey>`, so
  `access_key('c')` still compiles.
- Letters outside ASCII work as access keys, such as `access_key('н')` or
  `access_key('ö')`. Alt and a key first works the control that has the letter
  the key types. On a layout of another script, if no control has that, it works
  the one with the key's Latin letter, such as `access_key('y')`. Before, only
  the name the platform gives the key counted with Alt, and only what it types in
  an open menu. Both now ask for the two letters in the same order. İ and i, and I
  and ı, count as one letter in two cases.
- **Behaviour change:** a disabled control or menu keeps its access key. Where a
  key stands for two letters it then does nothing, rather than work the control
  with the other one.
- **Behaviour change:** while a dialog, drawer or popover is open, its access keys
  come before the application's key bindings and before `on_key_down` listeners.
  Before, a shortcut of the main window such as Alt+S took the letter from a
  button in the dialog. This holds in a modal surface while it is open, in one
  that traps focus while it has the focus, and in any other while it has the
  focus and the control is in view. A binding that belongs to what has focus
  inside the surface still comes first, as do marked text and keystrokes that
  type a character. On the page and in a `MenuBar`, bindings still come first. An
  application that takes Alt and a letter in its own `intercept_keystrokes` must
  not also give a control in a dialog that letter, or both act: remove one of the
  two.
- Add `for_control(&FocusHandle)` and `access_key` to `Label` and `InfoLabel`. A
  click on the label, or Alt and its letter, focuses the control the label
  names. A label without `for_control` is unchanged.
- Fix a held access key that closes a dialog and then works a control or a
  shortcut of the page behind it.
- Fix a held access key on X11, which worked its control again and again, and
  could press a button with the same letter in a dialog it had opened. It now
  acts once until it is released, as on Windows and Wayland.

## 0.2.3-alpha (2026-12-23)

- **Fixes dialogs in new apps.** The library now pins `gpui-base` to `=1.0.0`,
  as it pins `gpui-kit`. Without that pin, a new app or a `cargo update` since
  2026-12-21 got `gpui-base` 1.1.0, which earlier versions of this library
  don't work with. There, Enter in a modal dialog didn't run its default
  button, a `Dropdown`, `Combobox` or `DatePicker` list, a held-open tooltip or
  a drawer opened inside a dialog was drawn behind it, and the window buttons
  couldn't be pressed while a dialog was open. After moving to this version,
  `cargo tree -i gpui-base` shows 1.0.0. To stay on an earlier version, add
  `gpui-base = { version = "=1.0.0", default-features = false }` to the app.
- Nothing else has changed since 0.2.2-alpha.

## 0.2.2-alpha (2026-12-23)

- In an application made small with `change_control_size`, icons fit their small
  controls: 16px instead of 20px, and 12px crosses on tags, fields,
  message bars, find bars, drawers and dialogs. Buttons stay as large as they were.
- A `Button` icon follows the same rule. One drawn for a smaller size, such as
  `IconName::Dismiss12`, keeps that size there. `Icon::with_edge` still sets an
  exact size. See [Icon](docs/components/icon.md#in-a-compact-application).
- The close button of a `Dialog` or `Drawer` is 24px in such an application, and
  a small `Switch` is 24px tall instead of 32px.
- **Behaviour change:** `CommandPalette` can select a disabled result, as a
  `Menu`, `Dropdown` and `Combobox` can. The first result is selected even when
  it is disabled, and the arrows and page keys no longer skip disabled ones.
  Enter and a click on one do nothing and leave the palette open. It has a ring
  instead of the highlight and is announced as disabled.
- Screen readers announce a `MessageBar` and a `Toast` when they appear and when
  their text changes: the title and then the body, politely for a status and at
  once for an alert.
- **Behaviour change:** a `MessageBar` is a `Role::Group` to screen readers, and
  the toasts of a toaster are a `Role::List` of `Role::ListItem`s, as in Fluent.
  A `Toast` on its own is a group. They are no longer a `Role::Status` or
  `Role::Alert`: only the announcement is one, and it is gone after a second.
- An access key scrolls the control it focuses into view, as Tab does, and works
  for a control that is scrolled out of view: it scrolls there first and then
  acts. What is in view and the menu bar come before. Controls that share a
  letter also share it with one that is out of view, so the key then only moves
  between them. This works in a `Page`, a `Dialog`, a `Drawer` and a region with
  `reveal_tab_focus`.
- A menu that the keyboard opened underlines its access keys, submenus
  included, as `MenuBar` did already: a `ContextMenu`, the row menus of `List`,
  `Tree` and `DataGrid`, and a menu button. Not on macOS.
- Access keys are underlined where a label has them alone in brackets, as in
  "開く(O)...". The items of a menu prefer a capital as controls do, so `'A'` is
  the second word's in "Replace All".
- Tab no longer scrolls a control out of view when it is in a part taller than
  its page, dialog or drawer, such as a dialog with one long form. The control
  itself comes into view. Tab in a popup leaves the page under it where it is.
- The scrolled list of a `Select`, `Dropdown`, `Combobox`, `TagPicker` or
  `AutoSuggestBox` keeps its padding at the first and last option, no longer
  cuts the ring of the option the keyboard is on, and follows the keyboard
  through groups, showing a group's label with its first option.
- The first item of a scrolled menu brings the header before it into view when
  the keyboard reaches it.
- A long text with a `Tooltip` shrinks in a row as it does without one, when it
  has a `min_w` of its own or hides what does not fit. A lone document tab with
  a tooltip shrinks with its strip.
- An element given to `TreeItemLayout::icon_element` shrinks to the row when it
  is wider than the row. Icons and small elements keep their size.

## 0.2.1-alpha (2026-12-22)

- `access_key` gives `Button`, `CompoundButton`, `SplitButton`, `Checkbox`,
  `Radio`, `Switch` and `Field` a letter that works them with Alt, underlined
  while Alt is held. A dialog's keys come before the page's, and the page's
  before the menu bar's. See [access keys](docs/components/README.md#access-keys).
- `change_always_show_access_keys` underlines access keys all the time, menus
  included.
- A dock can have its own size tier. `DockSkin` is `Sizable`, and
  `DockSkin::size` and `DockSkin::set_size` read and change it on a dock that is
  on screen. Without one the tab strips and the drag preview follow
  `control_size`, as before.
- `MenuList::with_max_width` lets a menu grow past Fluent's 300px, so long
  commands can stay on one line. The menu stays inside the window, and its
  submenus have the same maximum unless they set their own.
- A click on a `Field`'s label focuses a `Dropdown`, `Combobox`, `Select`,
  `TagPicker`, `DatePicker` or `FontPicker` too.
- `Link` wraps where its text does not fit, with an underline under each line,
  instead of running off the edge. In a crowded row it now shrinks to its
  longest word, up to 8 ems. Use `whitespace_nowrap()` to keep one line.
- `Toast` puts footer links that do not fit side by side under one another.
- `CardHeader` wraps a long title or description clear of the action. A title
  with `truncate()` is cut short inside the card.
- `Spinner` wraps a long label in the space left in its row.
- `Radio` wraps a long label beside its circle. Planner's theme choices fit
  a narrow window at twice the text size.
- Alt and F10 no longer enter a `MenuBar` behind a modal `Drawer`, and Alt with
  a letter no longer opens its menus from an open context menu or a popover
  that traps focus.
- GPUI 0.3.0 does not pass access keys or menu shortcuts to screen readers.
  The menu documentation now says so.
- `Dialog`, `Drawer`, `DataGrid`, `Textarea` and `layout::Page` draw the Fluent
  scrollbar. Theirs was a dim grey in High Contrast.
- `Keycap`, the shortcut labels and the access keys of a `MenuBar` keep `ß`
  as typed instead of writing `SS`.
- The resize handle of a left or right dock is on its inner edge in
  right-to-left layouts. It was at the edge of the window.
- Document tabs, dock tabs and drag previews grow with the text scale to
  keep titles clear of the selection indicator.
- `TitleBar` grows beyond 32px or 48px when its content needs more room.
  The window buttons, macOS traffic lights and `TitleBar::content_bounds`
  follow the caption height. An explicit `.h(…)` still sets a fixed height.
- A visible selected tab stays in view when the strip or its tabs change.
  If you scroll away, the strip keeps your scroll position. Keyboard
  reordering in a right-to-left dock keeps the moved tab in view.
- Document tabs shrink to fit narrow strips down to the space needed for
  their icons, buttons and padding. The arrows disappear when the tabs fit
  without them.
- Planner's Settings page wraps a long workspace file path inside its card
  instead of growing wider than the window.
- `CommandPalette` ends its results on a whole row and shows a scrollbar when
  they do not all fit. Group headings and results scale together and the
  list keeps its scroll position when row heights change.
- `FindBar` makes room for translated **Replace** and **Replace all** captions.
  It reserves room for a short match count and shows truncated captions in
  tooltips.
- Dock dividers are as wide as other thin borders at display scales such as
  110%, 115%, 130% and 135%. There they could be a pixel too wide, or missing.

## 0.2.0-alpha (2026-12-20)

- Switched the opt-in `bundled-mono-font` typeface from JetBrains Mono to
  JetBrains Mono NL (`MonoFontFamily::JetBrainsMonoNl`, omitting the `GSUB`
  ligature table to avoid macOS CoreText shaping overhead).
- Added `FluentTheme::mono_font_features` (and `with_mono_font_features`),
  defaulting to `[("calt", 0), ("liga", 0)]` and applied by `Editor`,
  Markdown, and Planner.

## 0.1.1-alpha (2026-12-19)

- Compact sizing now reaches checkboxes, radio groups, tag and colour pickers, lists,
  settings rows and the command palette. Picker options and overflow menus
  follow the size of their controls. See [compact controls](docs/components/README.md#compact-controls).

- Planner fits phone viewports down to 320px wide. Task details stay on
  screen, search results stack, and filters and project actions collapse
  to leave room for tasks in portrait and landscape.

## 0.1.0-alpha.1 (2026-12-16)

The first release of Fluent UI for GPUI brings Fluent 2 controls to macOS,
Windows and Linux. Applications can use a single dependency, `gpui-fluent-ui`,
for GPUI, keyboard and focus handling, components, themes and assets.

- Browse the [component guides](docs/components/README.md) for examples of
  buttons, inputs, data grids, dialogs, navigation and desktop controls.
- Choose [individual controls](docs/feature-matrix.md) or use the default
  set with GPUI Kit 1.0.0.
- [Translate built-in labels](docs/localization.md), customise contrast
  colours and scale text. Keyboard users can resize text areas and inspect
  editor diagnostics.
- Switch between light, dark and high-contrast appearances, customise the
  brand palette and [adapt layouts](docs/layout.md) for right-to-left text.
- Use Segoe UI Variable Text or Segoe UI where available, with bundled
  Selawik as the fallback. Enable `bundled-mono-font` for JetBrains Mono,
  `all-icons` for the full Fluent System Icons collection and `charts`
  for themed charts.
- Build the [desktop demos](README.md#build-the-demo-apps) from source. Edit and preview files
  in [Markdown](apps/markdown/README.md) or switch between a sample team
  and a personal workspace in [Planner](docs/planner-design.md).

See the [getting started guide](README.md) for requirements and build commands.
