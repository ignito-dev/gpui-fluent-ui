# CompoundButton

A compound button is a button with more to say than a label: a 40px glyph,
the label, and under it a second line that tells what the action does or
leads to. It suits a choice among a few large actions, such as how to start
a new plan, where each needs a sentence. It has a button's appearances,
sizes and shapes; for an everyday command, a [Button](button.md) is enough.

![Secondary and primary compound buttons, in each state](images/compoundbutton.png)

## Usage

```rust
use gpui_fluent_ui::{
    assets::IconName,
    component::CompoundButton,
    *,
};

struct NewPlan {
    chosen: &'static str,
}

impl Render for NewPlan {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .gap_2()
            .child(
                CompoundButton::new("blank")
                    .primary()
                    .icon(IconName::Document)
                    .label("Blank plan")
                    .secondary_content("Start with an empty board")
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.chosen = "blank";
                        cx.notify();
                    })),
            )
            .child(
                CompoundButton::new("template")
                    .icon(IconName::Board)
                    .label("From a template")
                    .secondary_content("Columns and labels ready to use")
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.chosen = "template";
                        cx.notify();
                    })),
            )
    }
}
```

## Variants

| What | Builder | Values |
| --- | --- | --- |
| Appearance | `with_appearance(...)`, `primary()`, `outline()`, `subtle()`, `transparent()` | As a `Button`'s. The second line is a softer colour than the label, and takes the brand colour under the pointer on a transparent button |
| Size | `small()`, `large()`, `with_size(...)` | The button is as tall as its content and padding: 60, 72 or 80px with a glyph and both lines. The label is 14px at small and medium (regular at small, semibold at medium) and 16px semibold at large; the second line is 12px, or 14px at large |
| Shape | `with_shape(...)`, `circular()` | Rounded by default, pill-shaped or square |
| Glyph | `icon(...)`, `with_icon_position(...)` | 40px, 12px from the text, before it by default or after it. `selected_icon(...)` gives a subtle or transparent button the glyph's filled form under the pointer |
| Glyph only | `icon(...)` with no text | A fixed-width button, 48, 52 or 56px wide, with the glyph centred. Give it an `accessibility_label` |
| Width | `.w(...)` and the other `Styled` setters | Given a width too narrow for its label, the label wraps |
| Disabled | `disabled(true)` | Refuses activation and leaves the tab order |
| Disabled, still focusable | `disabled_focusable(true)` | Looks and is announced disabled, and refuses activation, but stays a tab stop |
| Access key | `access_key(impl Into<AccessKey>)` | Alt and the key press the button; it is underlined in the label, not in the second line. See [Access keys](README.md#access-keys) |

## Keyboard and accessibility

A compound button is a tab stop; Enter and Space activate it, as a click
does. It is `Role::Button`, named by its label, or by its
`accessibility_label`, and described by its second line, or by its
`accessibility_description`. A disabled one is announced disabled, and so
is one that is disabled but still focusable.

Under `LayoutDirection::Rtl`, the glyph side, start/end paddings, glyph margin
and two-line text alignment mirror.

## High Contrast on rows

On a highlighted row both lines, the glyph and exposed strokes follow the
row foreground wherever the button has no fill of its own.

## Differences from Fluent UI React

A browser names a button by all of its text, so Fluent's compound button is
read as its label and its second line run together. Here the label is the
name and the second line the description, which a screen reader reads
after it, as a separate fact.

Fluent's `secondaryContent` slot takes any content; here it is text.
