# InfoLabel

An info label is a label followed by a small info button. The button opens a
surface above itself that says more about what the label names: what a
setting does, or where a value is used. Use it for a sentence or two that
most people do not need and some do. A constraint that everybody must meet
belongs in the field's hint, where it is always read; a line that names a
control that has no label is a `Tooltip`.

![Small and medium info labels, plain and required, in rows for the button's states](images/infolabel.png)

## Usage

An info label is a `Label` and names a control the same way: give the
control the label's text as its `accessibility_label`, and the info label the
control's focus handle with `for_control`.

```rust
use gpui_fluent_ui::{
    component::{InfoLabel, Input, InputState},
    *,
};

struct PageSetup {
    paper: Entity<InputState>,
}

impl PageSetup {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            paper: cx.new(|cx| InputState::new(window, cx)),
        }
    }
}

impl Render for PageSetup {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let label = InfoLabel::new("paper-size", "Paper size")
            .info("Used for every page of the document.")
            .required(true)
            .access_key('p')
            .for_control(&self.paper.focus_handle(cx));
        let name = label.text().clone();
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(label)
            .child(Input::new(&self.paper).accessibility_label(name))
    }
}
```

In a `Field`, give the field the info and it draws its label as an info
label, with its own size and required marker:

```rust
use gpui_fluent_ui::{
    component::{Field, Input, InputState},
    *,
};

fn paper_size(state: &Entity<InputState>) -> Field {
    Field::new("paper-size", "Paper size")
        .info("Used for every page of the document.")
        .control(Input::new(state))
}
```

## Variants

`InfoLabel::new(id, text)` takes an id, which the open state is kept under,
and the label's text.

| What | Builder | Values |
| --- | --- | --- |
| Info, as words | `info(impl Into<SharedString>)` | What the surface says. It wraps at the surface's maximum width, 264px of text |
| Info, as an element | `info_content(impl IntoElement)` | Anything else for the surface: a text with a link after it, say |
| Size | `small()`, `medium()`, `large()` (`Sizable`) | The label's 12px, 14px (default) and 16px text, with a 12px, 16px and 20px glyph in the button. A small or medium label opens a small surface (12px text and padding), a large one a medium surface (14px text, 16px padding) |
| Weight | `with_weight(LabelWeight)` | `Regular` (default) or `Semibold`. A large label is semibold whichever is asked for |
| Required | `required(bool)` | A red `*` after the text and before the button |
| Disabled | `disabled(bool)` | Greys the label and its marker. The button still works |
| Control | `for_control(&FocusHandle)` | The control the label names, which a click on the label's text focuses, as [Label](label.md#keyboard-and-accessibility)'s does |
| Access key | `access_key(impl Into<AccessKey>)` | Alt and the key focus the control of `for_control`, not the button, and select the text of a field of one line. See [Access keys](README.md#access-keys) |
| The button's name | `info_button_label(impl Into<SharedString>)` | What the button is called after the label's text; `"information"` by default, so the button beside "Paper size" is "Paper size information" |
| Open, controlled | `open(bool)` | The surface shows this, and still reports every change it would like |
| Open, uncontrolled | `default_open(bool)` | Whether an info label never given `open` starts with its surface open |
| Open change | `on_open_change(impl Fn(&bool, &mut Window, &mut App) + 'static)` | Called with `true` when the button is activated, and `false` on Escape, on a press outside and when the button is activated again |
| Focus | `track_focus(&FocusHandle)`, `tab_index(isize)`, `tab_stop(bool)` | The info button's focus handle and its place in the tab order |

Without `info` or `info_content` there is no button, and an info label is a
`Label` in a box as tall as a line of body text. `InfoLabel` is `Styled`.
The readers `text()`, `has_info()`, `size()`, `weight()`, `is_required()`
and `is_disabled()` report what the builders set, and `Field::info_text()`
what `Field::info` was given.

The button shows the regular Info glyph at rest and the filled one, in the
brand colour, under the pointer and while its surface is open. Under
`LayoutDirection::Rtl`, the label sits on the right with its required marker
and info button to its left. The surface
opens above the button and starts beside it, with its arrow on the button's
centre; in a right-to-left layout it ends beside it instead. It slides
along to stay inside the window, and slides into place as it opens; under
reduced motion it is simply there.

A test finds the parts under the ids in `infolabel::part`: `LABEL`,
`REQUIRED`, `INFO_BUTTON`, `ICON`, and `SURFACE` and `ARROW` while the
surface is open.

## Keyboard and accessibility

The button is a Base `Button` and the surface a Base `Popover`, which own
the behaviour.

| Key | Does |
| --- | --- |
| Tab | Reaches the button, after the label's control or before it, as the two are laid out |
| Enter, Space | On the button, open the surface, and close it again |
| Escape | Closes the surface and gives focus back to the button |

A press on the button opens the surface, and a press outside it, or on the
button again, closes it. Opening moves focus to the surface, as Base's
popover does.

The button is `Role::Button`, named by the label's text and its own word,
and says whether it is expanded, open and closed. The surface is Base's
`Role::Dialog` holding a `Role::Note`; given `info`, the note's name is the
info, so the words are read once. The label itself is not in the
accessibility tree, as a `Label` is not: it is read as the name of the
control it labels. In a `Field` the info is not part of what the control is
described by: it is the button's to open.

A click on the button does not reach what the info label is in, so the
button of a field's label does not focus the field's control. A click on
the label's text still does, as it does outside a field with `for_control`.

## Differences from Fluent UI React

Fluent's `info` slot is `info`, for words, and `info_content`, for an
element. The `infoButton` slot's props are builders of the info label:
`info_button_label` for its `aria-label`, and `open`, `default_open` and
`on_open_change` for its `popover`. The `label` slot and the standalone
`InfoButton` are not built.

Fluent opens the surface when the button is released, keeps focus on the
button, and flips the surface below when there is no room above. Here Base
opens it on the press, moves focus into it and gives it back on Escape, and
slides the surface along to stay inside the window without changing side.
The surface is laid out in the window's overlay layer, where Fluent's is
inline, after the button.

Fluent's `role="note"` is on the surface itself. Here the note is inside
the dialog node Base gives every popover.
