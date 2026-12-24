# Input

An input is a text field of one line. Use it for a short value a person
types: a name, an address, a password. For several lines use a `Textarea`,
for a number a `SpinButton`, for a query a `SearchBox`, and for a value
picked from a list a `Combobox` or a `Dropdown`. Put it in a `Field` to give
it a label, a hint and a validation message.

![Outline and underline inputs at each size, at rest and in each state](images/input.png)

## Usage

The text is in an `InputState` entity the view keeps. The state owns the
text, the selection, the caret and the editing history; the input draws
Fluent's frame around them. The view reads the text from the state, and
hears of an edit through `on_change` or by subscribing to the state.

```rust
use gpui_fluent_ui::{
    component::{Input, InputState},
    *,
};

struct Rename {
    name: Entity<InputState>,
    valid: bool,
}

impl Rename {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            name: cx.new(|cx| InputState::new(window, cx).placeholder("File name")),
            valid: true,
        }
    }

    fn name(&self, cx: &App) -> SharedString {
        self.name.read(cx).value()
    }
}

impl Render for Rename {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Input::new(&self.name)
            .accessibility_label("File name")
            .invalid(!self.valid)
            .on_change(cx.listener(|this, text: &SharedString, _, cx| {
                this.valid = !text.contains('/');
                cx.notify();
            }))
    }
}
```

## The state

`InputState` is Base's, re-exported with its `InputEvent`. Make one with
`cx.new(|cx| InputState::new(window, cx))` and its builders:

| Builder | Does |
| --- | --- |
| `placeholder(impl Into<SharedString>)` | The text shown while the field is empty |
| `default_value(impl Into<SharedString>)` | The text to start with |
| `masked(bool)` | Hides the text, for a password |

`value()` reads the text. `set_value(value, window, cx)` replaces it and
emits no event, so text the application sets is not reported back to it.
`set_disabled(bool, cx)` disables the field, and `set_readonly(bool, cx)`
lets it be focused, selected and copied from but not changed.
`focus(window, cx)` puts the keyboard in it.

The state emits `InputEvent::Change` after each edit,
`InputEvent::PressEnter { secondary, shift }` when Enter is pressed, and
`InputEvent::Focus` and `InputEvent::Blur`. A view that acts on Enter can use
`Input::on_enter`, or subscribe to the state with `cx.subscribe_in` for the
event itself. A multi-line state is a `Textarea`'s, where Enter inserts a
line.

## Variants

| What | Builder | Values |
| --- | --- | --- |
| Appearance | `with_appearance(InputAppearance)` | `Outline` (default): a stroke on all four sides, the bottom one darker. `Underline`: only the bottom stroke, and square corners. `FilledDarker` and `FilledLighter`: a fill on the darker or the lighter neutral, with no visible stroke outside high contrast. `FilledLighter` has Background 1's fill (`neutral_background_1`) and is for a surface that is not: Fluent shows it on Background 3 (`neutral_background_3`), and `FilledDarker` on Background 1. On the page's own background its box cannot be seen |
| Size | `small()`, `medium()`, `large()` (`Sizable`) | 24px, 32px (default) and 40px high, with 12px, 14px and 16px text |
| Invalid | `invalid(bool)` | The strokes turn red until the field takes focus. The message that says what is wrong belongs to the `Field` around it. In High Contrast [the strokes do not change](../accessibility.md#invalid-fields) |
| Content before | `before(impl IntoElement)` | Inside the field, before the text: an icon or a unit. It starts 6, 10 and 12px inside the stroke of a small, medium and large field, nearer the edge than text alone, and the text follows it after 4, 4 and 12px. Text in it is drawn in Foreground 3 (`neutral_foreground_3`), and in the disabled foreground of a disabled field. A glyph is painted in its own colour, so an `Icon` is given that colour by the caller, and the edge Fluent's slot gives its glyph: 16, 20 and 24px by the field's size |
| Content after | `after(impl IntoElement)` | Inside the field, after the text: a unit, or a small transparent `Button`. Placed and coloured as the content before is, on the other side |
| Change | `on_change(impl Fn(&SharedString, &mut Window, &mut App) + 'static)` | Called with the text after each edit: typing, pasting, deleting, undoing, clearing |
| Enter | `on_enter(impl Fn(&InputEnter, &mut Window, &mut App) + 'static)` | Called once on each Enter press, during the key event and before any enclosing `Dialog`'s default action, with `InputEnter`: `shift()`, and `secondary()` for Command on macOS or Control elsewhere (Base reports no Alt or function key). It sees the field's value at the press and follows a state the field is given later. Several `Input`s drawing one state are each told once, in registration order, if drawn in the current frame (give siblings under the same parent distinct `id`s or distinct keyed parents, otherwise they share the default id and the later one overwrites the earlier one's `on_enter` and `on_change`); an `Input` not drawn in the frame is never told. It is not called during an input-method composition, nor on a disabled or read-only field. In a `Dialog` with a default action, plain Enter then runs the default action too, unless `default_action_on_enter(false)` or the handler closed the dialog; Shift+Enter and Cmd/Ctrl+Enter run only this handler |
| Dialog default action | `default_action_on_enter(bool)` | Defaults to `true`. In a single-line input, plain Enter outside IME composition delivers `InputEvent::PressEnter` and can also run the [dialog's default action](dialog.md#default-action-on-enter). Set `false` to keep the event without triggering the action. A multi-line state always keeps Enter regardless of this setting |
| Name | `accessibility_label(impl Into<SharedString>)` | A field with a visible label beside it is given that label's text. Without a name the placeholder is the name |
| Role | `with_role(Role)` | For a control built on this field that is something more specific than a text field |
| Id | `id(impl Into<ElementId>)` | Names the field's frame, which is how a UI test finds it. Without one the id is made from the state entity |

`Input` is `Styled`. One nobody has sized is as wide as a browser's unsized
text field: 210px, 244px and 286px at the three sizes. `is_invalid()`
reports whether it was marked invalid, and `runs_default_action_on_enter()`
reports its `default_action_on_enter` setting. `InputEnter` is exported beside
`Input` (`component::InputEnter`) and its fields are read with `secondary()`
and `shift()`.

## Keyboard and accessibility

An input is `Role::TextInput`, or `Role::PasswordInput` when its state is
masked. The node is the editor that holds the keyboard focus. It carries
the field's name, its placeholder and its text as the value; a masked field
gives no value. A field with no `accessibility_label` is named by its
placeholder.

Tab focuses the input and a click does too. Editing, selection, the caret
and undo are Base's. Focus is shown by a thick brand-coloured underline
along the bottom of the field, not by a ring.

Ctrl+C, Ctrl+X and Ctrl+V copy, cut and paste, or the same letters with
Command on macOS. On Windows and Linux so do Ctrl+Insert, Shift+Delete and
Shift+Insert. Shift+Delete with nothing selected does nothing there; on macOS
it deletes the next character, as Delete does. A masked field gives none of
its text to the clipboard.

In a [list row](list.md#keyboard-and-accessibility), plain Up and Down
in a single-line field return to the list at any caret position, and
Shift+Up and Shift+Down stay in the field. Outside a row, Shift+Up and
Shift+Down propagate Base's `SelectUp` and `SelectDown` as usual. While
text is marked for composition, movement and both Tab directions stay in
the field. Escape removes the mark and keeps focus in the field.

A disabled input keeps its role, name and value and says it is disabled. It
takes no focus and no text, and Tab passes it over. A placeholder that does not
fit in it ends in an ellipsis.

An input cannot tell assistive technology that it is invalid, required or
read-only. A `Field` puts those facts into the name it gives its control.

Under `LayoutDirection::Rtl`, the `before` slot moves to the right edge and
the `after` slot to the left, start and end insets swap, and both live and
disabled text (and placeholders) default to right alignment on the start edge.
Style the control itself with `.text_left()`, `.text_center()`, or
`.text_right()` to set alignment for both live and disabled text in either
direction. In left-to-right layout an unstyled input leaves a caller's
`InputState::set_text_align` setting alone. When the layout direction switches
back to left-to-right (or an explicit alignment style is removed)—even while
the field is hidden in a closed palette, collapsed row, or inactive tab—an
unstyled field restores `Left` once on its next render unless a caller wrote a
different alignment to the state in the meantime.

One state has one alignment; the last change wins. A later call to
`set_text_align` takes effect for both live and styled disabled text until a
control's own alignment changes again. Give inputs that share a state distinct
ids or keyed parents.

## High Contrast on rows

On a highlighted row, transparent fields use the row foreground for their
contents, visible strokes and focus underline. A field with its own opaque
surface retains its own colours.

## Differences from Fluent UI React

Fluent's `value`, `defaultValue` and `onChange` are the `InputState` and
`on_change`. `disabled` and `readOnly` are set on the state, and
`type="password"` is the state's `masked`. `contentBefore` and
`contentAfter` are `before` and `after`. Fluent's slots colour and size an
icon nobody has coloured or sized; ours colour text only, and an `Icon` is
told both: `Icon::new(IconName::Person).with_color(cx.fluent().colors.neutral_foreground_3)`,
and `with_edge(px(16.))` in a small field.
