# Toolbar

A toolbar is a row or column of commands that belong together, which the
arrow keys move through: the formatting commands above a document, the
actions over a list. Its buttons can be commands, toggles or the choices of
a radio group. For buttons that are not one set of commands, use `Button`s
in a row. For a bar that hides what does not fit, put the items in an
`Overflow`.

![Medium horizontal toolbars with a command, a toggle, a divider and a radio group, in each state](images/toolbar.png)

## Usage

A toolbar holds no state. Whether a toggle or a radio button is checked is
the application's: the button shows the state it is given and reports the
state it would like next through `on_change`.

```rust
use gpui_fluent_ui::{
    assets::IconName,
    component::{Toolbar, ToolbarButton, ToolbarDivider, ToolbarGroup},
    *,
};

#[derive(Clone, Copy, PartialEq)]
enum Alignment {
    Left,
    Centre,
}

struct Editing {
    saves: usize,
    bold: bool,
    alignment: Alignment,
}

impl Render for Editing {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Toolbar::new("editing")
            .accessibility_label("Editing")
            .child(
                ToolbarButton::new("save")
                    .icon(IconName::Save)
                    .label("Save")
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.saves += 1;
                        cx.notify();
                    })),
            )
            .child(
                ToolbarButton::toggle("bold", self.bold)
                    .icon(IconName::TextBold)
                    .accessibility_label("Bold")
                    .on_change(cx.listener(|this, bold: &bool, _, cx| {
                        this.bold = *bold;
                        cx.notify();
                    })),
            )
            .child(ToolbarDivider::new("divider"))
            .child(
                ToolbarGroup::radio("alignment")
                    .accessibility_label("Alignment")
                    .child(
                        ToolbarButton::radio("left", self.alignment == Alignment::Left)
                            .icon(IconName::TextAlignLeft)
                            .accessibility_label("Align left")
                            .on_change(cx.listener(|this, _: &bool, _, cx| {
                                this.alignment = Alignment::Left;
                                cx.notify();
                            })),
                    )
                    .child(
                        ToolbarButton::radio("centre", self.alignment == Alignment::Centre)
                            .icon(IconName::TextAlignCenter)
                            .accessibility_label("Align centre")
                            .on_change(cx.listener(|this, _: &bool, _, cx| {
                                this.alignment = Alignment::Centre;
                                cx.notify();
                            })),
                    ),
            )
    }
}
```

## Variants

A toolbar's children are `ToolbarButton`s, `ToolbarGroup`s and
`ToolbarDivider`s, or any other focusable control. All four types are
`Styled`, and `Toolbar` and `ToolbarGroup` are `ParentElement`s.

On `Toolbar`:

| What | Builder | Values |
| --- | --- | --- |
| Direction | `axis(Axis)`, or `vertical()` for `axis(Axis::Vertical)` | `Axis::Horizontal` (default): a row, which Left and Right move along. `Axis::Vertical`: a column, which Up and Down move along |
| Size | `small()`, `medium()`, `large()` (`Sizable`) | The bar's padding. A row has none above and below when small, and a wider inset at its ends when large. A column is padded the same at every size |
| Disabled | `disabled(bool)` | Turns off the arrow keys. It does not disable the items, which their owner disables one by one |
| Name | `accessibility_label(impl Into<SharedString>)` | Such as "Editing" |

A group and a divider cannot read the axis of the toolbar they are in, nor
a button its size, so the application tells them: `ToolbarGroup` and
`ToolbarDivider` have the same `axis(Axis)` and `vertical()`, and a button
takes a size.

On `ToolbarButton`:

| What | Builder | Values |
| --- | --- | --- |
| Kind | `ToolbarButton::new(id)`, `ToolbarButton::toggle(id, checked)`, `ToolbarButton::radio(id, checked)` | A command; a button that turns a state on and off; one of a `ToolbarGroup::radio` |
| Appearance | `with_appearance(ToolbarButtonAppearance)` | `Subtle` (default): no fill until hovered. `Primary`: the brand fill, for the toolbar's main command. `Transparent`: no fill ever; the pointer turns the button brand-coloured |
| Size | `small()`, `medium()`, `large()` (`Sizable`) | 24px, 32px (default) and 40px high. Fluent draws a command medium whatever the toolbar's size, and a toggle or a radio button at the toolbar's size, so give those two the size the toolbar has |
| Glyph | `icon(impl Into<Icon>)` | A bundled glyph before the label, 20px, or 24px in a large button and 16px in a small one of a [compact application](icon.md#in-a-compact-application), in the colour the button gives its glyph in each state. Fluent's own Toolbar examples pass the 24px drawings, which the 20px slot scales down to a slightly heavier stroke: `IconName::Save24`, `TextBold24`, `TextAlignLeft24`, `TextAlignCenter24` |
| Other glyph | `icon_element(impl IntoElement)` | Any element in the glyph's box, whose text colour is the glyph's in each state. An `svg()` paints only in a colour set on itself, so one given here keeps the colour it was built with, also when the button is disabled. Your own SVG belongs in [`icon`](icon.md#custom-svg-icons) |
| Label | `label(impl Into<SharedString>)` | The text after the glyph, which is also the button's name. A button with no label is a square |
| Label under the glyph | `vertical()` | Fluent's `vertical`: a column with no space between the glyph and the label, 96x52 at medium. Text in an `icon_element` is set at 24px, as Fluent sets the slot's |
| Disabled | `disabled(bool)` | Shows the button without letting it be activated |
| Click | `on_click(impl Fn(&ClickEvent, &mut Window, &mut App) + 'static)` | Called for a click, Enter and Space, on every kind of button |
| Change | `on_change(impl Fn(&bool, &mut Window, &mut App) + 'static)` | Called when a toggle or a radio button is activated, with the state it would take: the opposite for a toggle, `true` for a radio button. Never called for a command. Called after `on_click` where both are set |
| Name | `accessibility_label(impl Into<SharedString>)` | Needed by a button with only a glyph |
| Focus | `track_focus(&FocusHandle)`, `tab_index(isize)` (0 by default), `tab_stop(bool)` (on by default) | A button that is not a tab stop still takes focus from the pointer and from the arrow keys |
| Focus on press | `focus_on_press(bool)` | Whether a pointer press moves focus to the button. `true` by default. With `false` it still shows its pressed look and still runs the click, but focus stays where it was, as WinUI's `AllowFocusOnInteraction` set to `false` does. Tab, the toolbar's arrow keys and keyboard activation still focus it |

A checked toggle or radio button rests on the subtle selected fill with a
brand-coloured glyph, whatever its appearance.

`ToolbarGroup::new(id)` is a run of related items announced as one group.
`ToolbarGroup::radio(id)` holds `ToolbarButton::radio` items and is
announced as a radio group; which of them is checked is the application's,
so each button's `on_change` sets the choice. Both take an
`accessibility_label`.

`ToolbarDivider::new(id)` is the line between two groups: upright in a
horizontal toolbar, level in a vertical one.

The readers are `is_vertical()` on `Toolbar`, `ToolbarGroup`,
`ToolbarDivider` and `ToolbarButton`, and `appearance()`, `is_checked()` (`None` for a command)
and `is_disabled()` on `ToolbarButton`.

## Vertical buttons and a far group

Fluent's VerticalButton story puts each label under its glyph, and its
FarGroup story spreads two groups to the toolbar's two ends. The first is
`vertical()` on each button. The second needs nothing of the toolbar's own:
a `Toolbar` is `Styled`, so `justify_between()` spreads its groups as the
story's `justify-content: space-between` does.

```rust
use gpui_fluent_ui::{
    assets::IconName,
    component::{Toolbar, ToolbarButton, ToolbarButtonAppearance, ToolbarDivider, ToolbarGroup},
    *,
};

struct FontSize;

impl Render for FontSize {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let column = |id: &'static str, icon: IconName, label: &'static str| {
            ToolbarButton::new(id).vertical().icon(icon).label(label)
        };
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                Toolbar::new("font-size")
                    .accessibility_label("Font size")
                    .child(
                        column("increase", IconName::FontIncrease, "Increase")
                            .with_appearance(ToolbarButtonAppearance::Primary),
                    )
                    .child(column("decrease", IconName::FontDecrease, "Decrease"))
                    .child(column("reset", IconName::TextFont, "Reset")),
            )
            .child(
                Toolbar::new("spread")
                    .accessibility_label("Font size")
                    .w_full()
                    .justify_between()
                    .child(
                        ToolbarGroup::new("start")
                            .child(
                                ToolbarButton::new("increase")
                                    .icon(IconName::FontIncrease)
                                    .accessibility_label("Increase font size"),
                            )
                            .child(ToolbarDivider::new("divider"))
                            .child(
                                ToolbarButton::new("decrease")
                                    .icon(IconName::FontDecrease)
                                    .accessibility_label("Decrease font size"),
                            ),
                    )
                    .child(
                        ToolbarGroup::new("far").child(
                            ToolbarButton::new("reset")
                                .icon(IconName::TextFont)
                                .accessibility_label("Reset font size"),
                        ),
                    ),
            )
    }
}
```

Fluent's story sets the toolbar's `width: 480px` on its content box, inside
the toolbar's padding; a GPUI width is the whole box, so a toolbar matching
it at medium is 496px wide.

## Keyboard and accessibility

The toolbar is `Role::Toolbar`, from Base's `Toolbar`, with its name and
orientation. A group is `Role::Group` and a radio group `Role::RadioGroup`,
each with its name. A command is `Role::Button`. A toggle is a button that
says whether it is on, and a radio button is `Role::RadioButton`, checked or
not. A button is named by its label, or by its `accessibility_label`.

| Key | Does |
| --- | --- |
| Tab | Stops at each button that is a tab stop. The toolbar itself is not one |
| Left, Right | In a horizontal toolbar, move focus visually left or right through items and groups, wrapping at the ends (mirroring under `LayoutDirection::Rtl`) |
| Up, Down | The same in a vertical toolbar |
| Enter, Space | Activate the focused button |

The arrow keys of the other axis do nothing. Under `LayoutDirection::Rtl`,
horizontal toolbars, horizontal groups and horizontal toolbar buttons mirror
their item and icon order to match the arrow keys. A disabled button says it is
disabled, does not run and is passed over. Keyboard focus draws a ring
inside the button's edge. A click on a toolbar button does not reach a
clickable element the toolbar is inside.

In High Contrast, a checked toggle or radio keeps the selection fill even
while disabled. Its label and icon use the foreground paired with that fill.

## Differences from Fluent UI React

`ToolbarToggleButton` and `ToolbarRadioButton` are
`ToolbarButton::toggle` and `ToolbarButton::radio`, and `ToolbarRadioGroup`
is `ToolbarGroup::radio`. Fluent's toolbar keeps the checked values itself
(`checkedValues`, `onCheckedValueChange`); here each button is given its
state. Fluent's items read the toolbar's size and direction from context;
here a group, a divider and a toggle or radio button are told.

Fluent has no far group of its own: its FarGroup story is
`justify-content: space-between` on the toolbar, which is
`justify_between()` here.

The label of a primary toolbar button at rest is drawn a pixel higher and
further left than in the browser, where GPUI places a glyph on whole pixels.
