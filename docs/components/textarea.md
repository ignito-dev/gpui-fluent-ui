# Textarea

A textarea is a text field of several lines: notes, a comment, a message.
Enter starts a new line. For a value of one line, use an `Input`. Put it in
a `Field` to give it a label, a hint and a validation message.

![Outline textareas at each size, at rest and in each state](images/textarea.png)

## Usage

The text is in a `TextareaState` entity the view keeps, as an `Input`'s is
in an `InputState`. The view reads the text from the state, and hears of
an edit through `on_change` or by subscribing to the state.

```rust
use gpui_fluent_ui::{
    component::{Textarea, TextareaResize, TextareaState},
    *,
};

struct Feedback {
    notes: Entity<TextareaState>,
    characters: usize,
}

impl Feedback {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            notes: cx.new(|cx| TextareaState::new(window, cx).placeholder("Notes")),
            characters: 0,
        }
    }
}

impl Render for Feedback {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Textarea::new(&self.notes)
            .accessibility_label("Notes")
            .with_resize(TextareaResize::Vertical)
            .w_full()
            .on_change(cx.listener(|this, text: &SharedString, _, cx| {
                this.characters = text.chars().count();
                cx.notify();
            }))
    }
}
```

## The state

`TextareaState` is Base's. Make one with
`cx.new(|cx| TextareaState::new(window, cx))`. It has the builders
`placeholder` and `default_value`, and `auto_grow(min_rows, max_rows)`,
which lets the textarea grow with its content between those numbers of
rows. `value()` reads the text. `set_value(value, window, cx)` replaces it
and emits no event. `set_disabled(bool, cx)` disables the field, and
`set_readonly(bool, cx)` lets it be focused and selected but not changed.

The state emits Base's `InputEvent`: `Change` after each edit, `Focus` and
`Blur`.

## Variants

| What | Builder | Values |
| --- | --- | --- |
| Appearance | `with_appearance(TextareaAppearance)` | `Outline` (default): a stroke on all four sides, the bottom one darker. `FilledDarker` and `FilledLighter`: a fill on the darker or the lighter neutral, with no visible stroke outside high contrast. `FilledDarkerShadow` and `FilledLighterShadow`: the same with a shadow under the field. `FilledLighter` has Background 1's fill (`neutral_background_1`) and is for a surface that is not: Fluent shows it on Background 3 (`neutral_background_3`), and `FilledDarker` on Background 1. On the page's own background its box cannot be seen |
| Size | `small()`, `medium()`, `large()` (`Sizable`) | 12px, 14px (default) and 16px text. The height of the box inside the frame stays between 40px and 200px, 52px and 260px, and 64px and 320px, unless [you give another](#height) |
| Resize | `with_resize(TextareaResize)` | `None` (default): no grip. `Both`, `Horizontal`, `Vertical`: a bottom corner grip that moves along the enabled axes by drag or arrow key |
| Invalid | `invalid(bool)` | The strokes turn red until the field takes focus |
| Change | `on_change(impl Fn(&SharedString, &mut Window, &mut App) + 'static)` | Called with the text after each edit: typing, pasting, deleting, undoing |
| Name | `accessibility_label(impl Into<SharedString>)` | A field with a visible label beside it is given that label's text. Without a name the placeholder is the name |
| Id | `id(impl Into<ElementId>)` | Names the textarea's frame, which is how a UI test finds it. Without one the id is made from the state entity |

`Textarea` is `Styled`. One nobody has sized is as wide as an `Input` of
its size, so the two line up in a form, and two lines high, or as many rows
as its state asks for. A size given through `Styled` replaces either.

Line spacing follows `theme.editor_line_height`, shared with `Editor`.
The default scales with the font, giving 16 px rows at 14 px and 19 px rows
at 16 px. Use `.line_height(...)` to override one text area.

The size chosen with the grip lasts as long as the
textarea stays on screen, and takes the place of a size given through
`Styled` on the axes the grip resizes. It stays between Fluent's limits, or
the textarea's own `min_h` and `max_h`. An `h` is where it starts. One outside
Fluent's limits widens them, so `.h(px(400.))` can be dragged down and back up
to 400px.
`is_invalid()` reports whether the
textarea was marked invalid.

### Height

A `min_h`, `h` or `max_h` under Fluent's least makes the textarea that low, a
`max_h` caps it there, and an `h`, `min_h` or `max_h` over its most lets it be
that high. The height has to be in pixels or rems: one relative to the parent,
such as `h_full()`, keeps Fluent's limits.

For a field that is mostly one line, let the state grow from one row and give
the textarea the height of a control. It is as high as the `Input` beside it,
24, 32 or 40px, and grows with new lines, wrapped text and enlarged text:

```rust,ignore
let note = cx.new(|cx| TextareaState::new(window, cx).auto_grow(1, 6));

Textarea::new(&note).min_h(control_size(cx).control_height())
```

An `h` in place of `min_h` does not grow, and cuts enlarged text.

Give `auto_grow` no more rows than the `max_h` holds. GPUI Kit 1.1.0 does not
scroll a field that is lower than the rows it may grow to, and the text below
the edge cannot be reached with the wheel.

## Keyboard and accessibility

A textarea is `Role::MultilineTextInput`. The node is the editor that holds
the keyboard focus, with the field's name, its placeholder and its text as
the value. A field with no `accessibility_label` is named by its
placeholder.

Tab focuses the textarea, and a click does too. Enter starts a new line.
Focus is shown by a brand-coloured underline that grows from the centre of
the bottom edge; under reduced motion it appears at once. The keys that copy,
cut and paste are [Input's](input.md#keyboard-and-accessibility).

While text is marked for composition, movement, Tab and Shift+Tab stay
in the textarea. Escape unmarks the text and keeps focus there.

Otherwise Tab moves the focus on to the next stop and Shift+Tab back to the previous
one, as in a native textarea. Neither is typed and neither indents: Base
binds both to indenting in every multi-line field, and the Fluent textarea
takes those two bindings away, so the keys reach the window's own focus
traversal and stay inside a dialog's focus trap. There is no option for Tab
to type a tab character.

A read-only textarea takes focus and no text. A disabled one keeps its
role, name and value, says it is disabled, takes no focus and is passed
over by Tab.

With resizing enabled, Tab moves from the editor to a grip named
“Resize” followed by the field name, or “Resize textarea” for an unnamed
field. Left and Right adjust width, Up and Down adjust height. Each press
moves the corner 16px along an enabled axis, with the same size limits as
dragging. Shift+Tab returns to editing. Tab moves on to the next control.
The default and disabled textareas have no grip or extra tab stop.

Dragging the grip leaves keyboard focus in place. In a right-to-left layout
the grip moves to the bottom left. Dragging left or pressing Left widens
the field. Disabled text aligns to the right edge.

The live editor aligns each paragraph by its first strong character. Arabic
and Hebrew paragraphs align right, Latin paragraphs align left, and a paragraph
with no strong character aligns left. The same rule applies to the placeholder.

## Differences from Fluent UI React

Fluent's `value`, `defaultValue` and `onChange` are the `TextareaState` and
`on_change`, and `disabled` and `readOnly` are set on the state. `resize`
is `with_resize`. The grip is drawn as Chromium draws a `<textarea>`'s.
