# SpinButton

A spin button is a number a person types into a field or steps with two
buttons: a quantity, a font size. Use it when the exact number matters and
small changes are common. For a value picked by its place in a range, use a
`Slider`; for text that is not a number, an `Input`.

![Small and medium outline spin buttons in each state, and at the maximum and the minimum](images/spinbutton.png)

## Usage

The value is the text of an `InputState` entity the view keeps, the same
state an `Input` edits. The spin button steps that text with its buttons
and its keys, between the bounds it is given.

```rust
use gpui_fluent_ui::{
    component::{InputState, SpinButton},
    *,
};

struct Order {
    quantity: Entity<InputState>,
    total: f64,
}

impl Order {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            quantity: cx.new(|cx| InputState::new(window, cx).default_value("1")),
            total: 4.5,
        }
    }
}

impl Render for Order {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        SpinButton::new(&self.quantity)
            .accessibility_label("Quantity")
            .min(0.)
            .max(99.)
            .on_change(cx.listener(|this, text: &SharedString, _, cx| {
                let quantity: f64 = text.parse().unwrap_or(0.);
                this.total = quantity * 4.5;
                cx.notify();
            }))
    }
}
```

The default field accepts digits, a sign and a decimal point. Typing can
temporarily leave the value outside the bounds. Use `on_change` to preview
the draft or `on_commit` to accept a validated number.

## Validating a local number format

Pair a parser with a formatter so typing and stepping use the same decimal
separator. Choose the convention explicitly. For example, a comma can stand
for a decimal or a thousands separator in different locales.

```rust
# use gpui_fluent_ui::{component::{InputState, SpinButton}, *};
# fn weight(input: &Entity<InputState>) -> SpinButton {
SpinButton::new(input)
    .accessibility_label("Weight (kg)")
    .min(0.)
    .max(20.)
    .step(0.25)
    .number_format(
        |text| {
            if !text.chars().all(|c| c.is_ascii_digit() || c == ',') {
                return None;
            }
            text.replace(',', ".").parse().ok()
        },
        |n| n.to_string().replace('.', ",").into(),
    )
    .on_commit(|result, _, _| {
        if let Ok(weight) = result {
            println!("Weight in kilograms: {weight}");
        }
    })
# }
```

Use a fresh `InputState` for custom formatting. If you reuse one with an
existing mask, ensure it accepts the desired punctuation. The parser receives
trimmed text. Empty, unparseable and non-finite values yield
`SpinButtonError::InvalidInput`. A finite number outside the
inclusive bounds yields `OutOfBounds`. Keep the last valid application value
and show an error on the surrounding `Field` until the next valid commit.

Enter validates immediately. Losing focus validates an edit or step made
since the last commit. Validation leaves the text intact, including incomplete
drafts. A custom parser must accept the formatter's output. When it cannot
parse a draft, the arrows leave it alone and Home or End can restore a bound.

## Variants

| What | Builder | Values |
| --- | --- | --- |
| Least value | `min(f64)` | The least value a step goes to. At it the decrement button is disabled, and Home goes to it. None by default |
| Greatest value | `max(f64)` | The greatest value a step goes to. At it the increment button is disabled, and End goes to it. None by default |
| Step | `step(f64)` | How far a button, Up or Down moves the value. 1 by default |
| Page step | `page_step(f64)` | How far Page Up and Page Down move the value. The step unless set |
| Appearance | `with_appearance(SpinButtonAppearance)` | `Outline` (default): a stroke on all four sides, the bottom one darker. `Underline`: only the bottom stroke, and square corners. `FilledDarker` and `FilledLighter`: a fill on the darker or the lighter neutral. `FilledLighter` has Background 1's fill (`neutral_background_1`) and is for a surface that is not: Fluent shows it on Background 3 (`neutral_background_3`), and `FilledDarker` on Background 1. On the page's own background its box cannot be seen |
| Size | `small()`, `medium()`, `large()` (`Sizable`) | Small and medium (default). Fluent has no large spin button: `large()` is drawn as medium |
| Invalid | `invalid(bool)` | The strokes turn red until the field takes focus, as an `Input`'s do |
| Change | `on_change(impl Fn(&SharedString, &mut Window, &mut App) + 'static)` | Called with the field's text after each change: typing, a step from a button or a key, a paste |
| Number format | `number_format(parse, format)` | Custom parser and formatter for validation and steps |
| Commit | `on_commit(handler)` | Receives `&Result<f64, SpinButtonError>`, the window and the app |
| Name | `accessibility_label(impl Into<SharedString>)` | A spin button with a visible label beside it is given that label's text |
| Id | `id(impl Into<ElementId>)` | Names the spin button's frame, which is how a UI test finds it. Without one the id is made from the state entity |

The state is Base's `InputState`, described on the [Input](input.md) page:
`default_value` starts the number, `value()` reads it, `set_value` replaces
it without calling `on_change`, `set_disabled(bool, cx)` disables the spin
button and `set_readonly(bool, cx)` lets its number be focused and selected
but not changed by a key or a button.

`SpinButton` is `Styled`. `is_invalid()` reports whether it was marked
invalid. Under a right-to-left layout direction, the step buttons move to the
left edge, start padding mirrors to the right, and text aligns to the right
edge by default (style the control with `.text_left()` to override) while
digit order stays left-to-right.

## Keyboard and accessibility

The field is `Role::SpinButton`. The node is the editor that holds the
keyboard focus, with the spin button's name and its text as the value. A
spin button with no `accessibility_label` is named by its placeholder. The
step buttons are `Role::Button`, named "Increment" and "Decrement"; they are
not tab stops, and the one at a bound is disabled.

While text is marked for composition, the step keys leave the value alone
and Tab and Shift+Tab keep focus in the field. Escape unmarks the text.

| Key | Does |
| --- | --- |
| Enter | Commit and validate the draft unless an input method is composing text |
| Tab | Focuses the field, and passes the step buttons by |
| Up, Down | Step the value up and down by the step, stopping at a bound |
| Page Up, Page Down | Step it by the page step |
| Home, End | Go to the minimum and the maximum. Where there is no such bound, they move the caret as in any text field |

A press on a step button steps the value and puts the keyboard focus in the
field. Focus is shown by a brand-coloured underline along the bottom of the
field.

An enabled spin button does not report its number, minimum, maximum or step
to assistive technology as numbers, because Base's editor node cannot carry
them: a screen reader hears the text. A disabled one, whose frame speaks
for it, reports all four and says it is disabled. A disabled spin button
does not step and takes no focus.

## High Contrast on rows

The disabled field has a transparent face. Its text, arrows and border use
the foreground of a highlighted row.

## Differences from Fluent UI React

Fluent's `value`, `displayValue` and `onChange` are the text of the
`InputState` and `on_change`. Use `on_commit` for a validated number.
`stepPage` is `page_step`. `precision` is not built. `disabled` and
`readOnly` are set on the state.
