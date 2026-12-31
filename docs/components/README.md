# Components

One page per component: what it is for, a picture of it from the gallery, a
usage example, its variants, its keyboard and accessibility, and how it
differs from Fluent UI React. An application depends on the one crate
`gpui-fluent-ui`; every example is written as an application writes it, with
`use gpui_fluent_ui::...`.

To see them working together, start with
[Your first app window](../first-app-window.md).

For someone who knows GPUI Kit's own styled components,
[Coming from `gpui_kit::component`](../coming-from-gpui-component.md) gives
each name there with the name here beside it.

What is between components (the window's regions, a page's margins, the
grid its cards are on, the gap between two things) is laid out with the
layout module, which has [its own page](../layout.md).
A region of your own that scrolls, with Fluent's scrollbar, is its
[`ScrollArea`](../layout.md#scrolling-regions).

This index covers all 75 gallery components — 58 Fluent 2 components, 13 desktop
application controls (`SettingsCard` also documents `SettingsExpander`), and 4
components restyled from GPUI Kit — plus `Icon`, `PoliteStatus` and `TitleBar` (78 pages total).

See [localization](../localization.md) for built-in labels and announcements.

## Compact controls

Call `change_control_size(FluentSize::Small, cx)` to switch open windows to
compact controls. Import `Sizable` to pin an individual control with
`.small()` or `.medium()`. For a [Field](field.md), set the tier on the field
so the label and its `.control(...)` match. A custom `.child(...)` takes its
own size. [Radio groups](radio.md) and [settings expanders](settingscard.md)
pass their size to items without an explicit size.

Single-line inputs, buttons, checkboxes, radios, colour sliders and tag pickers fit a 24px
row at normal text scale. Labels can wrap and tag pickers can grow to fit more
tags. Lists with a caller-specified row height keep that height. The
[`control_size` API](../../crates/fluent-components/src/size.rs) lists the
components that follow application density and those with independent sizes.

Icons get smaller with the controls: 16px in place of 20px, and 12px for the
crosses that close or clear something. [Icon](icon.md#in-a-compact-application)
has the rule, which also holds for the icons you give a `Button`. A `.small()`
control in an application that is not compact keeps Fluent's 20px.

The rows of small [menus](menu.md#sizes) touch in a compact application, and so do
the 24px rows in the lists of [Dropdown](dropdown.md), [Combobox](combobox.md),
[Select](select.md), [AutoSuggestBox](autosuggestbox.md), [TagPicker](tagpicker.md)
and [FontPicker](fontpicker.md). Elsewhere they are 2px apart, as Fluent has them.

## Access keys

An access key is a letter that works a control with Alt from anywhere in the
window. `Button`, `CompoundButton`, `SplitButton`, `Checkbox`, `Radio`,
`Switch`, `Field` and the menus of a [MenuBar](menubar.md) take one with
`access_key`:

```rust
Button::new("replace-all").label("Replace All").access_key('A')
```

The letter is underlined in the label while Alt is held, and
[in a dialog that the keyboard opened](#when-the-letters-show). The first one in
either case is underlined, unless the key is a capital the label has: `'A'`
above is the second word's. A letter that is not in the label still works
and is not shown, so add it to a label in another script yourself: "查找(F)".
A key alone in brackets is underlined before any other.

Where a translator marked another letter, say which with `AccessKey`. It takes
the place of the letter in the label, in bytes, as `str::find` counts them:

```rust
use gpui_fluent_ui::component::{AccessKey, Checkbox};

// The c of "case", not of "Match". In a Windows caption: "Match &case".
Checkbox::new("match-case").label("Match case").access_key(AccessKey::new('c').at(6))
```

The place decides only what is underlined. One that does not hold the key's
letter is ignored, as after a change to the label's text.

A control that shows no text of its own, as a text field, has its letter in the
label beside it. A `Field` takes the key for the control in it. Outside a
`Field`, give the [Label](label.md) or [InfoLabel](infolabel.md) the key and the
control's focus handle. The key and a click on the label then focus the control:

```rust
Label::new("Name").access_key('n').for_control(&self.name.focus_handle(cx))
```

For a control whose visible content you build from child elements yourself —
such as a `Button` with a title over a description in place of `Button::label` —
give `access_key` to the control as usual and `Text::access_key` to the title
text so the letter is underlined whenever the surface it is drawn in shows its
access keys. `Text::access_key` only draws the underline and is not a target.

Any letter a key types without AltGr can be an access key: `'н'`, `'ö'`, `'ı'`.
On a keyboard layout with letters of another script, a key first stands for the
letter it types, everywhere in the window, and only if no control has that for
the Latin letter in its place. So Alt and н, which is also Y, works a control
with `'н'` before one with `'y'`, and a caption that stayed in English keeps
working on a Russian layout. A disabled control keeps its letter: the key does
nothing then, rather than work another control.

- A letter typed with AltGr or after a dead key, as Polish ą on many layouts,
  cannot be pressed with Alt. Choose another letter of the label.
- For Chinese, Japanese and Korean, add a Latin letter to the label in brackets.
- In Turkish, `'i'` and `'ı'` are different letters, and so are `'İ'` and `'ı'`.
  `'I'` answers to both keys: write the small letter, `'ı'`, for the key ı alone.

The items of a menu have access keys too, pressed without Alt while the menu
is open. A menu that the keyboard opened underlines them, and its submenus do
too. One that the pointer opened does not. On macOS only the menus of a
`MenuBar` underline them.

The key acts as a click does and takes focus with it (unless a `Button` sets
`focus_on_access_key(false)` or `focus_on_press(false)`). A `Field` focuses its
control. Where several controls on the same surface have the same letter, each
press moves focus to the next in `tab_index` then drawing order (using the
control a label stands for, and including controls that are not Tab stops),
beginning after the control that has focus and wrapping round, and activates
none. When focus is on none of them and one is in view, it prefers the next one
in view in that order. `tab_group` order is not consulted because GPUI exposes
no read-only Tab-stop tree.

A text field of one line that the key of a `Field` or a label focuses has its
whole text selected, as in a dialog of Windows, so typing replaces it. This goes
for the field of a `Combobox` and of the other pickers too, for a read-only
field, whose text can then be copied, and for a field that has the keyboard
already. A `Textarea` and an `Editor` keep their caret, and Tab, a click and
`Window::focus` select nothing.

The key acts once, however long it is held, and presses nothing in a modal
`Dialog` or `Drawer`, an `AccessKeySurface` with reach `Modal`, or a trapping
`Popover` (or `AccessKeySurface` with reach `Trapping`) if it was already held
before the surface opened, or if its first event arrives within 0.7 s of the
window opening or becoming active without this window having heard it released.
Such a key is swallowed — and not passed to bindings behind the surface — until
it is released or stays quiet for longer than 0.7 s. Who opens or switches to
the window and presses within 0.7 s must press again, and UI tests on a
simulated clock must advance past 0.7 s after opening or activating a window.
In a window that has been active longer, a fresh press answers at once, however
new the surface is. While nothing in the window has focus the library cannot
hear the release; a second press within about a second of the first may then not
count.

The key also works for a control that is scrolled out of view in a `Page`, a
`Dialog`, a `Drawer` or a region with
[`reveal_tab_focus`](../layout.md#keyboard). It first scrolls the control into
view and then acts on it, so nothing is activated unseen. A control that is
partly out of view is scrolled into view when the key is released. A control
that scrolling does not show, such as one in a collapsed box, does not answer.
Nor does a row that a virtual list has not drawn or cuts off.

What is nearest to the keyboard comes first:

1. An open menu, or a popover that traps focus, has its keys to itself.
2. A popover, dialog or drawer with focus comes before the page.
3. A modal dialog or drawer hides the page and the menu bar.
4. The page comes before the menu bar, unless focus is in the bar.
5. What is out of view comes last, after the menu bar. If it is on the same
   surface as a control in view with the same letter, the key moves between them
   all.

On the page and in the menu bar, the application's own binding of the
keystroke comes before all of these. In an open dialog, drawer or popover it
comes after them, so a shortcut of the main window does not take a letter from
the dialog over it:

- A modal surface answers for all its controls while it is open, and one that
  traps focus, as a popover can, while it has the focus. One that leaves the page
  in reach answers while it has the focus too, for its controls in view.
- The binding still comes first if it belongs to what has focus in the surface:
  if only that handles its action, or if its key context is found only there. So
  Alt+C remains Match case in a `FindBar` in a dialog.
- A binding of several keys that has begun is gone through with.
- An `on_key_down` listener in the surface does not hear a key that works one of
  its controls.
- The key does nothing more until it is released, also if it closed the
  dialog.

A floating window you draw yourself is part of the page until you say
otherwise: see [below](#access-keys-in-a-surface-of-your-own).

An application that takes Alt and a letter in its own `intercept_keystrokes`
must not also give a control that letter: every interceptor hears the key, so
both would act.

Ctrl+Alt, which is AltGr on many keyboards, and a keystroke that types a
character are left alone. On macOS, Option and a letter type a character.
Controls ignore `access_key` there. A menu still accepts a letter on its own
after you enter the menu bar with F10 or Option alone.

### When the letters show

On the page they are underlined while Alt is held. In a `Dialog`, a `Drawer`, a
`Popover`, a `TeachingPopover` and a [surface of your
own](#access-keys-in-a-surface-of-your-own) they are underlined as in a dialog of
Windows:

- If the last input before the surface opened came from the keyboard, its letters
  are underlined from the start until it closes. This is so for one that your
  program opens by itself too.
- If it came from the pointer or by touch, or there was none yet, they are not,
  until Alt is pressed while the surface is open. Then they stay after Alt is let
  go of, until it closes. AltGr and Ctrl+Alt do not count.
- Each opening starts anew, and a surface in or over another goes by how it was
  opened itself. Alt does nothing for one that a modal surface is over.
- The letters of the page behind stay as they are. An inline `Drawer` is part of
  the page.

Call `change_always_show_access_keys(true, cx)` to underline the keys all the
time, menus included. Windows has a setting for this, which GPUI does not
report. `always_show_access_keys(cx)` reads the choice. On macOS no control
underlines its letter.

Access keys need GPUI Kit's `Root` as the window's root. While nothing in the
window has focus the keys work but holding Alt does not underline them. GPUI
0.3.0 does not pass the keys to screen readers. See
[accessibility](../accessibility.md#what-gpui-cannot-express).

### Access keys in a surface of your own

A `Dialog`, a `Drawer`, a `Popover` and a `TeachingPopover` see to their keys
themselves. Put an `AccessKeySurface` around a floating window that you draw
yourself, with the focus handle the window tracks:

```rust
use gpui_fluent_ui::component::{AccessKeyReach, AccessKeySurface, Button};

deferred(
    AccessKeySurface::new(
        &self.focus,
        div()
            .track_focus(&self.focus)
            .absolute()
            .child(Button::new("count").label("Count").access_key('c')),
    )
    .with_reach(AccessKeyReach::WhileFocused),
)
```

Alt+C now presses Count while the keyboard is in the window, though the
application has a shortcut on Alt+C. `with_reach` says which letters answer:

| `AccessKeyReach` | With the keyboard in the surface | With the keyboard elsewhere | As |
| --- | --- | --- | --- |
| `WhileFocused` (default) | Its letters, before the page's and the application's shortcuts, and then the page's | The page's only | A non-modal `Dialog` or `Drawer`, a `Popover` |
| `Anywhere` | The same | The page's, then its own, then the menu bar's, all after the application's shortcuts | |
| `Trapping` | Its letters only | The page's only | A `Popover` that traps focus |
| `Modal` | Its letters only | Its letters only | A modal `Dialog` or `Drawer` |

The element draws nothing and is about the letters only: Tab, the pointer and the
order things are painted in stay yours. Draw it while the surface is open and
leave it out when it is closed, so that the next opening
[starts anew](#when-the-letters-show). In a `deferred` surface it goes inside, as
here.

Of two surfaces on the page, the one that opened later counts as over the other. A
`Dialog` and an overlay `Drawer` count as over both, whatever the priority of a
`deferred` surface: put one that belongs over them in their content. A `MenuBar`
in a surface answers its letters from the page too, as one in a non-modal
`Dialog` does; `window_keys(false)` turns that off.

A `Dialog` or an `AccessKeySurface` can opt into `access_keys_without_alt(true)`
(off by default) so a plain letter presses a control with that access key
without Alt, as in a Windows message box. Use it only on dialogs without a text
field. Only the topmost active surface answers — a surface without the switch
above it never lets plain letters fall through — and a key counts only when the
character typed is the letter itself (ignoring case), so Shift works and AltGr
(such as `€` on E) does not. It yields to Fluent text fields, editors, IME
composition, held keys and focused lists, trees, pickers or menus with
type-ahead (a custom application `EntityInputHandler` needs an `"Input"` key
context or its own `on_key_down` handler). Underlines follow the usual rules
and macOS does nothing.

## Actions

- [Button](button.md): an action taken with a click, Enter or Space
- [CompoundButton](compoundbutton.md): a button with a glyph, a label and a second line that says more
- [Link](link.md): text that navigates or acts
- [MenuButton](menubutton.md): a button that opens a menu, with a chevron after its label
- [Overflow](overflow.md): a row that hides what does not fit behind a menu
- [SplitButton](splitbutton.md): an action joined to a button that opens a menu of related actions
- [Toolbar](toolbar.md): a row of commands the arrow keys move through

## Inputs

- [Calendar](calendar.md): a month of days to choose a date from, and a picker of months and years
- [Checkbox](checkbox.md): a choice that is on, off or mixed
- [ColorPicker](colorpicker.md): a colour chosen on a square of saturation and brightness and on rails of hue and opacity
- [Combobox](combobox.md): a text field with a list of options, filtered by what is typed
- [DatePicker](datepicker.md): a text field that opens a calendar to choose a date
- [Dropdown](dropdown.md): a button that opens a list of options to choose from
- [Field](field.md): a label, a control, a validation message and a hint
- [InfoLabel](infolabel.md): a label with an info button that opens a note about what it names
- [Input](input.md): a single-line text field
- [Label](label.md): the visible name of a control
- [Radio](radio.md): one choice out of several
- [Rating](rating.md): a value of stars, to give or to show
- [SearchBox](searchbox.md): a text field for a query, with a button that clears it
- [Select](select.md): Fluent's frame showing one chosen option, which opens a list to choose another
- [Slider](slider.md): a value picked from a range by dragging a thumb
- [SpinButton](spinbutton.md): a number typed or stepped with two buttons
- [SwatchPicker](swatchpicker.md): a row or a grid of colours or pictures, one of which is chosen
- [Switch](switch.md): a setting that is on or off
- [TagPicker](tagpicker.md): the chosen options as tags, beside a field to choose more
- [Textarea](textarea.md): a text field of several lines

## Navigation

- [Breadcrumb](breadcrumb.md): the path from the top of a hierarchy to the current page
- [Carousel](carousel.md): a row of cards shown a page at a time, with dots and previous and next buttons
- [Nav](nav.md): the side navigation between an application's places
- [TabList](tablist.md): tabs that switch between views of one place

## Overlays

- [Dialog](dialog.md): a modal surface that asks for a decision or holds a short task
- [Drawer](drawer.md): a panel at one edge of the window or of a layout
- [Menu](menu.md): a list of commands that opens from a trigger
- [Popover](popover.md): a surface of content that opens next to its trigger
- [TeachingPopover](teachingpopover.md): a popover that teaches one thing about its trigger, or tours a few
- [Tooltip](tooltip.md): a line of text about a control, shown beside it

## Content

- [Accordion](accordion.md): headers that open and close the content below them
- [Avatar](avatar.md): a person as their picture, initials or a glyph
- [AvatarGroup](avatargroup.md): several people as a row of avatars or a pie, with the rest in an overflow list
- [Badge](badge.md): a small non-interactive label on something else
- [Card](card.md): a surface that groups a header, a preview, content and a footer
- [CounterBadge](counterbadge.md): a count on something else, as a number, "99+" or a dot
- [DataGrid](datagrid.md): rows of items in columns, sortable and selectable
- [Divider](divider.md): a line between groups of content
- [Image](image.md): a picture in a frame, fitted to it and shaped
- [List](list.md): a column of items, navigable and selectable
- [Persona](persona.md): a person's avatar beside lines about them
- [PresenceBadge](presencebadge.md): a person's availability as one small glyph
- [Table](table.md): a few dozen rows in columns, which grow with what they hold
- [Tag](tag.md): a short label for a thing, which may be removed or pressed, with an avatar and a second line, in a group that hides what does not fit
- [Text](text.md): text in a step of the type ramp
- [Tree](tree.md): a hierarchy of items that open and close

## Feedback

- [MessageBar](messagebar.md): a message about the state of the region it sits in, which stays until dismissed
- [PoliteStatus](politestatus.md): announces text to a screen reader while a control has focus
- [ProgressBar](progressbar.md): how far along a task is
- [Skeleton](skeleton.md): a placeholder for content still loading
- [Spinner](spinner.md): that something is under way
- [Toast](toast.md): a short message about something that happened, that goes away by itself

## Window and icons

- [Icon](icon.md): one glyph of the bundled Fluent System Icons
- [TitleBar](title_bar.md): the window's caption, drawn by the application and the same on every platform

## Restyled from upstream

- [Chart](chart.md): bar, line, area and pie charts (the `charts` feature)
- [Dock](dock.md): tab groups in splits, rearranged by dragging
- [Editor](editor.md): a code editor with line numbers and diagnostics
- [VirtualList](virtual_list.md): a list that builds only the rows in view

## Desktop application

What a desktop application has and Fluent UI React does not. These have no
Fluent reference to compare with: each page starts with a table of its parts
and the Fluent tokens they are drawn with.

- [AutoSuggestBox](autosuggestbox.md) accepts free text or a suggested result.
- [CommandPalette](commandpalette.md): a keyboard-driven command and file picker with app-supplied results
- [ContextMenu](contextmenu.md): a menu opened from the element it belongs to, at the pointer or, from the keyboard, under the element
- [DocumentTabs](documenttabs.md): a horizontal strip of open documents, in a tall title bar or above a pane, with close buttons, unsaved marks, pinned tabs, overflow and reordering
- [EmptyState](emptystate.md): what a region says when it has nothing to show, with the way forward
- [FindBar](findbar.md): a floating or docked find and replace bar for documents, messages and other searchable views
- [FontPicker](fontpicker.md): a combobox of the application's font families, each name drawn in its own face
- [Keycap](keycap.md): a keyboard shortcut drawn as key caps, in the names of the platform it runs on
- [MenuBar](menubar.md): the in-window menu bar, walked with Alt, F10, access keys and the arrow keys
- [SettingsCard](settingscard.md): one setting of a settings page as a card, and an expander that opens to more of them
- [Splitter](splitter.md): two panes and the line between them, dragged or moved with the arrow keys
- [StatusBar](statusbar.md): the strip along the bottom of a document window, its items text, buttons and menus
- [TimePicker](timepicker.md) edits an optional time on a 12-hour or 24-hour clock

## Writing a page

A page is `docs/components/<id>.md`, where `<id>` is the component's module
name in `crates/fluent-components/src/` (`progressbar`, `virtual_list`). It
has, in this order:

1. `# Name`, then one or two sentences: what the component is for, and when
   to use it rather than its nearest neighbour.
2. The picture: `![What it shows](images/<id>.png)`.
3. `## Usage`: one complete Rust block, the smallest useful use, written as a
   view an application would write, with state where the component needs it.
4. `## Variants`: every builder that selects an appearance, size, shape,
   state or layout, with its values, in a table when there are many; the
   controlled and uncontrolled builders; the callbacks with their exact
   signatures.
5. `## Keyboard and accessibility`: the role, how it is named, the keys it
   answers. Take them from the component's tests and from
   `docs/accessibility.md`.
6. `## Differences from Fluent UI React`, only when there are any worth
   knowing: props named differently or not built, and what
   `apps/gallery/tests/known-differences/<id>.txt` says is drawn differently,
   in a sentence or two.

Take every fact from the component's source, its tests and its gallery page.
A page restyled from upstream also says what is upstream's and what is this
library's, from `docs/upstream-components.md`.

### Register it

Three places, one line each:

- the page: a line in `pages![...]` in `crates/gpui-fluent-ui/src/component_docs.rs`;
- the picture: an entry in `PICTURES` in
  `apps/gallery/tests/component_pictures.rs` (the top of that file says how
  to choose its sections);
- the index: a link in this file, under the component's group.

### Make its picture

On Linux, where the committed pictures come from:

```text
COMPONENT_PICTURES=docs/components/images \
    cargo test -p fluent-gallery --test component_pictures
```

This writes every page's picture. Look at the new one before committing it,
and commit only the pictures that changed for a reason.

### Check it

```text
cargo test --doc -p gpui-fluent-ui --features charts
cargo test -p fluent-gallery --test component_pictures
```

The first compiles and runs every Rust block on every page, and fails when a
page in this directory is not registered, a registered page has no file, or
this index does not link a page. A block that only shows a signature is
marked `ignore` or written as `text`; a page's usage example always
compiles. The second draws every documented component's gallery page and
fails when a page has no picture entry or no committed picture. `title_bar` is
an exception: the gallery has no page for it, and its picture is cut from a
capture of Planner (`NOT_DRAWN` in that test says which). Non-visual components
such as `politestatus` have no picture at all (`NO_PICTURE`).
