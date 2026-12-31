# Button

A button is an action a person takes with a click, Enter or Space: save,
cancel, open a dialog. It can also be a toggle that stays on, or the trigger
of a menu or a popover. For navigation, or an action that reads as part of a
sentence, use a `Link`. For a command in a bar of commands use a
`ToolbarButton`, and for a setting that is on or off a `Switch`.

![Secondary and primary buttons at each size, at rest and in each state](images/button.png)

## Usage

A button holds no state. The application gives it its label, whether it is
disabled or selected, and a handler for its click.

```rust
use gpui_fluent_ui::{assets::IconName, component::Button, *};

struct Document {
    saved: bool,
    bold: bool,
}

impl Render for Document {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .gap_2()
            .child(
                Button::new("save")
                    .primary()
                    .icon(IconName::Save)
                    .label("Save")
                    .disabled(self.saved)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.saved = true;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("bold")
                    .subtle()
                    .icon(IconName::TextBold)
                    .accessibility_label("Bold")
                    .selected(self.bold)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.bold = !this.bold;
                        this.saved = false;
                        cx.notify();
                    })),
            )
    }
}
```

## Variants

| What | Builder | Values |
| --- | --- | --- |
| Appearance | `with_appearance(ButtonAppearance)`, or `primary()`, `outline()`, `subtle()`, `transparent()` | `Secondary` (default): a neutral fill with a stroke. `Primary`: the brand colour, for the one commit action of a decision area. `Outline`: a stroke with no fill. `Subtle`: no fill or stroke until hovered. `Transparent`: no fill or stroke at all; the pointer turns the label brand-coloured |
| Shape | `with_shape(ButtonShape)`, or `circular()` | `Rounded` (default): the medium corner radius. `Circular`: a pill, or a circle when the button is icon-only. `Square`: square corners |
| Size | `small()`, `medium()`, `large()`, or `with_size(FluentSize)` (`Sizable`) | 24px, 32px (default) and 40px high, with 12px, 14px and 16px labels. The glyph is 20px, or 24px in a large button. In a [compact application](icon.md#in-a-compact-application) a small button's is 16px, or 12px for a drawing such as `Dismiss12` |
| Label | `label(impl Into<SharedString>)` | The text, which is also the button's name |
| Glyph | `icon(impl Into<Icon>)` | An `IconName` or an `Icon`, also [an SVG of your own](icon.md#custom-svg-icons). With no label the button is icon-only: a square of the size's height |
| Any element as the glyph | `icon_element(impl IntoElement)` | An element in the glyph's place, centred in a square of the glyph's size, such as a `Spinner` or an `Avatar`. It takes the place of `icon`. A colour set on it stays in every state, also while the button is disabled, so your own SVG belongs in `icon` |
| Selected glyph | `selected_icon(impl Into<Icon>)` | The glyph that takes the icon's place while the button is selected, usually its filled variant. A subtle or transparent button also shows it under the pointer and while pressed |
| Glyph side | `with_icon_position(IconPosition)` | `Before` (default) or `After` the label. `After` is for a glyph that says what activation does to something else, such as a chevron on a menu trigger |
| Label weight | `label_weight(TextWeight)` | Replaces the size's own weight: semibold, or regular on a small button |
| Least width | `with_min_width(Pixels)` | Replaces the size's own: 96px, or 64px on a small button. An icon-only button ignores it |
| Wrapping | `wrap_label(true)` | Wraps the label within a constrained width and grows the button vertically. Also applies to toggle and menu buttons |
| Disabled | `disabled(bool)` | Prevents pointer and keyboard activation |
| Disabled, still focusable | `disabled_focusable(bool)` | Drawn and announced as disabled and refuses activation, but stays a tab stop, so a keyboard user can reach it and hear its description, such as why it is unavailable. Fluent's `disabledFocusable` |
| Loading | `loading(bool)` | A tiny `Spinner` takes the glyph's place. The button refuses activation, stays a tab stop and is announced as disabled; give it a label that says what is happening, such as "Saving" |
| Toggle | `selected(bool)` | Makes the button a toggle and says whether it is on |
| Accessible toggle style | `selected_accessible(bool)` | A toggle that is on is filled with the brand colour whatever its appearance, with a light inner stroke on a primary one, so on and off differ by more than a shade. Fluent's `ToggleButton` with `isAccessible` |
| Menu button | `menu_button()` | A chevron after the content: 12px, or 16px on a large button, and none on an icon-only one. While `expanded(true)` it is drawn in its appearance's selected colours. Fluent's `MenuButton`: see [MenuButton](menubutton.md) |
| Opens something | `expanded(bool)` | Says the button opens a menu or a popover, and whether that is open now |
| Click | `on_click(impl Fn(&ClickEvent, &mut Window, &mut App) + 'static)` | Called for a click, Enter and Space |
| Access key | `access_key(impl Into<AccessKey>)` | Alt and the key press the button from anywhere in the window. See [Access keys](README.md#access-keys) |
| Name | `accessibility_label(impl Into<SharedString>)` | Replaces the label as the name. Required for an icon-only button |
| Description | `accessibility_description(impl Into<SharedString>)` | More about the button than its name says, read after the name |
| Focus | `track_focus(&FocusHandle)`, `tab_index(isize)` (0 by default), `tab_stop(bool)` (on by default) | A button that is not a tab stop can still be focused by the pointer or through its handle |
| Focus on press | `focus_on_press(bool)` | Whether a pointer press (and, unless `focus_on_access_key` says otherwise, its access key) moves focus to the button. `true` by default. With `false` the button still shows its pressed look and runs its click, but focus stays where it was, as WinUI's `AllowFocusOnInteraction` set to `false` does. Tab and Enter/Space still focus it |
| Focus on access key | `focus_on_access_key(bool)` | Whether the button's `access_key` moves focus to it. Follows `focus_on_press` when unset. With `false`, the access key presses the button and leaves focus where it was while a click still focuses it (for example, a Find Next button beside a search field). Where several controls share the letter, the key still focuses each in turn |

Call `selected` only on a button that is a toggle, and then with both
values, `selected(self.bold)`: a button it was called on announces "not
pressed" while it is off, which a plain button must not. A selected button
keeps its appearance's selected colours. A selected outline button has a 3px
stroke in place of the 1px one and grows by the difference: 36px high at the
medium size, and 4px wider where its content decides the width. An expanded
button looks as it does at rest; the surface it opened is what shows that it
is open.

Give a button both halves of an icon,
`icon(IconName::CalendarMonth).selected_icon(IconName::CalendarMonthFilled)`,
and it shows the second while it is selected. A subtle or transparent button
shows it under the pointer and while pressed as well, and a subtle button's
glyph is brand-coloured there while its label stays neutral. With no
`selected_icon` the one glyph stays in every state.

`Button` is a `ParentElement`: children are laid out after the label and the
glyph. It is `Styled`. The readers `icon_position()`, `is_disabled()`,
`is_disabled_focusable()`, `is_loading()`, `is_selected()`,
`is_selected_accessible()`, `is_expanded()` and `is_menu_button()` report
what the builders set.

A button can be the trigger of each overlay: it is `Selectable` for a
`Popover`, a `MenuTrigger` for a `Menu` and a `TooltipTarget` for a
`Tooltip`. A popover or a menu sets `expanded` on its trigger itself, and a
tooltip that describes a button sets its description.

A button with no explicit size follows the application-wide density set with
`change_control_size` and redraws when it changes. Until the application
sets a density, the button uses Medium. Calling `small()`, `medium()`,
`large()` or `with_size(...)` pins that button to the given tier.

## Keyboard and accessibility

A button is `Role::Button`, from Base's `Button`. Its name is its label, or
its `accessibility_label` when it has one. A plain button announces no
state. A toggle says whether it is pressed, and a button given `expanded`
says expanded or collapsed.

A button is a tab stop unless `tab_stop(false)`. Enter and Space activate
it. A click moves focus to it, unless the button was given
`focus_on_press(false)`: then the click and the access key still run it (and a
click still shows it pressed), but leave focus where it was, so a command that
acts on a field does not take focus from it. Give `focus_on_access_key(false)`
when only the access key should leave focus where it is while a click still
focuses the button. Tab and Enter/Space still focus it. The
focus indicator, a ring inside the button's edge, is drawn for keyboard
focus and not for a click.

A disabled button says it is disabled, ignores clicks, Enter and Space, takes
no focus from a click and is passed over by Tab. A loading button and one
that is `disabled_focusable` say they are disabled and ignore clicks, Enter
and Space too, but stay tab stops. GPUI has no busy state, so a loading
button's label is what says it is busy.

A click on a button does not reach a clickable element the button is inside,
such as a list row.

Under `LayoutDirection::Rtl`, the content row mirrors: `IconPosition::Before`
places the glyph on the right of the label, `IconPosition::After` places it on
the left, and a menu button's chevron sits on the left.

## High Contrast on rows

On a highlighted row, subtle, transparent and outline buttons use the row
foreground for exposed labels, icons and visible strokes. Primary and
secondary faces keep their own colour pairs. This also applies to toggle and
menu buttons.

## Differences from Fluent UI React

Fluent's `ToggleButton` is `selected(bool)` on a `Button`, its
`isAccessible` is `selected_accessible(true)`, and `MenuButton` is
`menu_button()`, whose `aria-expanded` is `expanded(bool)`. `iconPosition`
is `with_icon_position`. An icon made with `bundleIcon(Filled, Regular)` is
`icon` and `selected_icon`. Fluent's Loading story passes a `Spinner` as the
icon and makes the button `disabledFocusable`; `loading(true)` is both.
[`CompoundButton`](compoundbutton.md) and [`SplitButton`](splitbutton.md) have their own component pages.
