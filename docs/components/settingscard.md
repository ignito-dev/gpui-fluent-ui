# SettingsCard

One setting of an application's settings page: a flat bordered card with a
glyph, the setting's name over what it does, and the control that changes it.
A `SettingsCard` that can be clicked opens a page of its own; a
`SettingsExpander` opens to more settings under it on a recessed surface
inside the same box.

![Settings cards with a switch, a dropdown and a button, a disabled card, and a card with its switch below its text](images/settingscard.png)

## Parts and tokens

WinUI's models are the Windows Community Toolkit's
[`SettingsCard`](https://github.com/CommunityToolkit/Windows/blob/432b639f10efa455c11fcc58a093fc643ff226c2/components/SettingsControls/src/SettingsCard/SettingsCard.xaml#L99-L101)
and [`SettingsExpander`](https://github.com/CommunityToolkit/Windows/blob/432b639f10efa455c11fcc58a093fc643ff226c2/components/SettingsControls/src/SettingsExpander/SettingsExpander.xaml#L15-L41).
Surfaces use strokes
rather than drop shadows per Fluent 2's Windows elevation guidance. Every
number in the table describes the default size and is asserted by
`crates/fluent-components/tests/settingscard.rs`.

| part | state | token | px |
| --- | --- | --- | --- |
| surface | rest | `colorNeutralBackground1`, 1px `colorNeutralStroke2`, `borderRadiusMedium`, no shadow | 4 |
| surface | hover, pressed (clickable) | `colorNeutralBackground1Hover`, `colorNeutralBackground1Pressed`, 1px `colorNeutralStroke2` | |
| surface | focus (clickable) | `strokeWidthThick` in `colorStrokeFocus2` over the card's edge | 2 |
| surface | disabled (clickable) | `colorNeutralBackgroundDisabled`, 1px `colorNeutralStrokeDisabled` | |
| card and header padding | | `spacingHorizontalL` all round | 16 |
| row height, card and header | | at least the padding, body1's line and caption1's line: 16 + 20 + 16 + 16 | ≥ 68 |
| glyph | | `fontSizeBase500`, `colorNeutralForeground1` | 20 |
| glyph to text | | `spacingHorizontalXL` | 20 |
| title | | body1 (14/20), `colorNeutralForeground1` | |
| description | | caption1 (12/16), `colorNeutralForeground3` | |
| text to control | | `spacingHorizontalXXL` | 24 |
| text to control, control below | | `spacingVerticalM`, the control lined up with the text's start; the glyph stays beside the text | 12 |
| chevron | | `chevron-down-16`, `fontSizeBase400`, `colorNeutralForeground3` | 16 |
| control or text to chevron | | `spacingHorizontalM` | 12 |
| chevron, clickable card | | turned to point on (−90°, or +90° in right-to-left layout) | |
| chevron, expander | closed, open | pointing down, turned 180° over `durationNormal` on `curveEasyEase`; at once under reduced motion | 200 ms |
| title and glyph; description and chevron | hover, pressed (clickable card, expander header) | `colorNeutralForeground1Hover`; `colorNeutralForeground3Hover` | |
| text and glyph | disabled | `colorNeutralForegroundDisabled` | |
| expander header | hover, pressed | `colorNeutralBackground1Hover`, `colorNeutralBackground1Pressed`, the card's corners (the top two while open) | 4 |
| expander header | focus | `strokeWidthThick`, `colorStrokeFocus2` over the header | 2 |
| expander items surface | open | `colorNeutralBackground2`, recessed beneath the `colorNeutralBackground1` header | |
| expander item height | | `spacingVerticalS` above and below body1 and caption1, 8 + 20 + 16 + 8 | ≥ 52 |
| expander item text start with a glyph column | | lined up with the header, 16 + 20 + 20 | 56 |
| expander item end padding | | room for the header’s chevron and gap, or just `spacingHorizontalL` if the item draws its own chevron | 44 or 16 |
| line above each item | | `strokeWidthThin`, `colorNeutralStroke2` | 1 |
| clickable item | hover, pressed, focus | `colorNeutralBackground2Hover`, `colorNeutralBackground2Pressed`, `strokeWidthThick` `colorStrokeFocus2` on keyboard focus | 2 |

The part ids are in `settingscard::part`: `ROW`, `ICON`, `TEXT`, `TITLE`,
`DESCRIPTION`, `CONTROL` and `CHEVRON` below a card's own id (or an
expander's `HEADER`, or an item's id), and `HEADER`, `FOCUS_INDICATOR` and
`(SEPARATOR, n)` below an expander's. A validation message is
`VALIDATION_MESSAGE` below the card's id, with `VALIDATION_MESSAGE_ICON`.

## Usage

```rust
use gpui_fluent_ui::{
    component::{IconName, SettingsCard, SettingsExpander, Switch},
    *,
};

struct Settings {
    launch_on_signin: bool,
    alerts_open: bool,
}

impl Render for Settings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                SettingsCard::new("launch-on-signin")
                    .icon(IconName::Window)
                    .title("Launch on sign-in")
                    .description("Open automatically when you start your computer")
                    .control(
                        Switch::new("launch-switch")
                            .checked(self.launch_on_signin)
                            .accessibility_label("Launch on sign-in")
                            .on_change(cx.listener(|this, on: &bool, _, cx| {
                                this.launch_on_signin = *on;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                SettingsCard::new("storage")
                    .icon(IconName::Folder)
                    .title("Storage")
                    .description("Manage local cache and downloads")
                    .on_click(cx.listener(|_, _: &ClickEvent, _, _| { /* open storage page */ })),
            )
            .child(
                SettingsExpander::new("notifications")
                    .title("Notifications")
                    .description("Choose when alerts appear on the desktop")
                    .item(SettingsCard::new("sound-alerts").title("Play a sound for new alerts"))
                    .open(self.alerts_open)
                    .on_open_change(cx.listener(|this, open: &bool, _, cx| {
                        this.alerts_open = *open;
                        cx.notify();
                    })),
            )
    }
}
```

## Variants

| What | Builder | Values |
| --- | --- | --- |
| Size | `small()`, `medium()`, `large()` (`Sizable`) | Small sets a minimum height of 48px for cards and headers and 40px for items. Medium (default) and large use 68px and 52px |
| Focus | `track_focus(&FocusHandle)` | Targets a clickable card or expander header |
| Glyph, title, description | `icon(impl Into<Icon>)`, `title(…)`, `description(…)` | each optional; the text wraps |
| The control | `control(impl IntoElement)` | at the end; give it the title as its accessibility label |
| A control the card sets up | `field_control(impl FieldControl)` | Input, Textarea, SpinButton, Select, Combobox and the other controls `Field` takes. Marks an invalid one and names it after the card |
| A validation message | `with_validation(FieldValidationState, message)` | `None`, `Success`, `Warning`, `Error`; `Field`'s colours, glyphs and words |
| A card that opens a page | `SettingsCard::on_click(Fn(&ClickEvent, &mut Window, &mut App))` | the whole card is a button, with a chevron |
| Disabled | `disabled(bool)` | the text and glyph; a clickable card or an expander's header cannot be used. Disable the control too |
| The control under the text | `control_below(bool)` | unset: under the text where `SizeClass::of_region` is `Small` |
| A clickable card's name | `SettingsCard::accessibility_label(…)` | its text by default |
| An expander's settings | `SettingsExpander::item(SettingsCard)`, `items(…)` | drawn as its rows, a line between each two |
| Open, held by the application | `SettingsExpander::open(bool)`, `on_open_change(Fn(&bool, …))` | |
| Open, kept by the expander | `SettingsExpander::default_open(bool)` | closed by default |

Both follow `change_control_size` unless given an explicit size, which
`size()` returns. Small uses a semibold 12px title over a 12px description,
a 16px glyph and 12px side padding. An expander's items inherit its size.
An item can override that size and still line up with the header's glyph
and chevron columns. Controls passed to `control` keep their own sizing.

Both are `Styled`. Readers: `is_clickable()`, `is_disabled()`,
`validation_state()`, `validation_message()`, `accessible_name()`,
`accessible_description()`; on an
expander `len()`, `is_empty()`, `is_disabled()`. Under a right-to-left layout
direction, the glyph, text, control, stacked-control indent and chevron
mirror, and a clickable card's forward chevron points left.

## Validation

```rust,ignore
SettingsCard::new("port")
    .title("Port")
    .field_control(Input::new(&self.port))
    .with_validation(FieldValidationState::Error, "Enter a port number.")
```

The message stands under the description, or under the control where the
card puts the control below its text. It works the same on an item of a
`SettingsExpander`. A closed expander does not draw its items, so their
messages are hidden: open the expander when one of them is wrong.

The application decides when a value is wrong. The card only shows it.

## Keyboard and accessibility

Use `SettingsCard::track_focus(&handle)` for a clickable card, including
an item inside an open expander. Use `SettingsExpander::track_focus(&handle)`
for the header. Keep a separate handle for each target and call
`handle.focus(window, cx)` while it is visible and enabled. Passive cards
and disabled rows ignore the handle. Embedded controls keep their own focus.

- A card with a control is not a tab stop; its control is, and is named by
  the label the application gives it (GPUI has no "labelled by").
- A clickable card is a button: a tab stop, Enter and Space click it,
  named by its text or its `accessibility_label`.
- An expander's header is a button named by its title, with its
  description as its description, announced expanded or collapsed. Enter
  and Space open and close it. A control on the header is a tab stop of its
  own, after the header; a click on it does not open or close the expander.
- A message is read with its state: "Error: Enter a port number." With
  `field_control`, an error also marks the control invalid, and the control
  is named "Port. Error: Enter a port number. Where the server listens".
  Success and warning messages are part of the name too. A card with no title
  leaves the control its own name and adds the message and description, so
  give that control an `accessibility_label`. A control given to
  `control` is left as it is: name it yourself.
- A new message is not announced on its own, as in `Field`.
- An open expander's items are ordinary rows; their controls (and clickable
  items) follow the header in the tab order. A closed expander's items are
  not drawn.

## Design decisions

- **Flat stroke-bordered surface, no drop shadow.** Following WinUI 3's
  `SettingsCard` and Fluent 2's Windows elevation guidance ("Windows uses
  strokes instead of key shadows to outline an object"), each card uses
  `colorNeutralBackground1` with a 1px `colorNeutralStroke2` hairline
  instead of `Card`'s `shadow4` lift, avoiding shadow clutter in stacked
  settings lists.
- **Recessed child tier in an open expander.** An open `SettingsExpander`
  paints its nested items on `colorNeutralBackground2` below the
  `colorNeutralBackground1` header, separated by 1px `colorNeutralStroke2`
  hairlines, distinguishing the parent setting from its sub-options.
- **Item alignment.** The Toolkit uses a fixed 58px leading inset. Here
  the text follows the header’s glyph column (56px from the edge) or
  starts at 16px when neither the header nor any item has a glyph.
  Items grow past 52px for wrapped text, tall controls or stacked layouts.
- **One 16px chevron, turned.** The bundled set has a 16px chevron pointing
  down; a clickable card turns it to point on.
- **The text follows the pointer.** A clickable card or an expander's
  header gives its title, description and glyphs the hover foregrounds: in
  high contrast the hover fill is the highlight colour, and text in the
  resting colour would vanish on it.
- **Below, the glyph stays with the text.** Where the control goes under
  the text, the glyph is centred on the title and description, not on the
  whole card, and the control lines up with the text's start.
- **The items are not animated in.** The chevron turns; the items appear and
  disappear with it, so that a closed expander's controls are never in the
  tab order while they slide.

## High Contrast on rows

A clickable card on the highlight fill gives its foreground to the trailing
control and the inset keyboard focus stroke.
