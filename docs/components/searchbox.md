# SearchBox

A search box is a text field for a query, with a search glyph before the
text and, while it has focus, a button after it that clears it. Use it for
searching and filtering. For any other text of one line, use an `Input`.

![Medium outline search boxes, empty, with text and invalid, in each state](images/searchbox.png)

## Usage

The query is the text of an `InputState` entity the view keeps, the same
state an `Input` edits. The view hears of each change, clearing included,
through `on_change`.

```rust
use gpui_fluent_ui::{
    component::{InputState, SearchBox},
    *,
};

struct Files {
    query: Entity<InputState>,
    names: Vec<SharedString>,
    shown: Vec<SharedString>,
}

impl Files {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let names: Vec<SharedString> = vec!["Budget".into(), "Notes".into(), "Report".into()];
        Self {
            query: cx.new(|cx| InputState::new(window, cx).placeholder("Search files")),
            shown: names.clone(),
            names,
        }
    }
}

impl Render for Files {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                SearchBox::new(&self.query)
                    .accessibility_label("Search files")
                    .on_change(cx.listener(|this, query: &SharedString, _, cx| {
                        let query = query.to_lowercase();
                        this.shown = this
                            .names
                            .iter()
                            .filter(|name| name.to_lowercase().contains(&query))
                            .cloned()
                            .collect();
                        cx.notify();
                    })),
            )
            .children(self.shown.clone())
    }
}
```

## Variants

| What | Builder | Values |
| --- | --- | --- |
| Appearance | `with_appearance(SearchBoxAppearance)` | `Outline` (default), `Underline`, `FilledDarker` and `FilledLighter`, as an `Input`'s; `FilledDarkerShadow` and `FilledLighterShadow`, the two filled ones raised on a shadow. `FilledLighter` and `FilledLighterShadow` have Background 1's fill (`neutral_background_1`) and are for a surface that is not: Fluent shows them on Background 3 (`neutral_background_3`), and the darker ones on Background 1 |
| Size | `small()`, `medium()`, `large()` (`Sizable`) | 24px, 32px (default) and 40px high, as an `Input` |
| Invalid | `invalid(bool)` | The strokes turn red until the field takes focus |
| Change | `on_change(impl Fn(&SharedString, &mut Window, &mut App) + 'static)` | Called with the text after each edit. Clearing the text is an edit |
| Enter | `on_enter(impl Fn(&InputEnter, &mut Window, &mut App) + 'static)` | Called once on each Enter press, with an `InputEnter`, as `Input::on_enter` does. A search box keeps Enter for itself, so even in a `Dialog` with a default action this runs and the default action does not. Several search boxes over one state are each told once if drawn in the frame (give siblings under the same parent distinct `id`s or keyed parents so they do not share the default id); one not drawn is not told |
| Cleared | `on_clear(impl Fn(&ClickEvent, &mut Window, &mut App) + 'static)` | Called when the clear button is clicked, after the text was cleared and the field focused. Not called when the field is read-only, which the button cannot clear |
| Escape | `clear_on_escape(bool)` | On by default: while the field has text, Escape clears it and keeps the key; when the field is already empty, Escape propagates to enclosing bindings (such as a `Dialog`). Off, the field leaves Escape to the key bindings around it even with text, for a window that ends the search its own way |
| Name | `accessibility_label(impl Into<SharedString>)` | The field's name. Without one the placeholder is the name |
| Clear button's name | `clear_label(impl Into<SharedString>)` | "Clear" unless set |
| Id | `id(impl Into<ElementId>)` | Names the field's frame, as `Input::id` does |

The clear button is there only while the field has focus. The field grows
by the button's slot when it takes focus rather than giving up room for the
text, so leave that room beside a search box nobody has sized.

The state is Base's `InputState`, described on the [Input](input.md) page:
its `placeholder`, `value()`, `set_value`, `set_disabled` and
`set_readonly` work as they do for an `Input`.

`SearchBox` is `Styled`. The readers are `appearance()`, `is_invalid()` and
`is_cleared_on_escape()`.

## Keyboard and accessibility

The field is `Role::SearchInput`, named by its `accessibility_label` or its
placeholder, with its text as the value. The clear button is a
`Role::Button` named by `clear_label`. It is in the tree only while the
field has focus.

| Key | Does |
| --- | --- |
| Tab | Focuses the field, and leaves it for the next control: the clear button is not a tab stop |
| Escape | During composition, unmarks the text and keeps it. Otherwise, while the field has text, clears it and keeps focus in the field, unless `clear_on_escape(false)`. When the field is already empty, propagates to enclosing bindings such as a `Dialog` |

The clear button answers the pointer only. A click on it clears the text
and leaves the keyboard focus in the field. A person using the keyboard
clears with Escape.

A disabled search box takes no focus and shows no clear button. In a
read-only one the button is shown disabled and clears nothing.

Under `LayoutDirection::Rtl`, the search glyph moves to the right edge, the
clear button moves to the left edge when focused, and all start/end insets
mirror. The query and placeholder align to the start edge by default.
Set the [text alignment](input.md#keyboard-and-accessibility) on the search box.

## High Contrast on rows

On a highlighted row, transparent fields use the row foreground for their
contents, visible strokes and focus underline. A field with its own opaque
surface retains its own colours.

## Differences from Fluent UI React

Fluent's `dismiss` slot is the clear button, and its `contentBefore` the
search glyph; neither can be replaced, and there is no `contentAfter`.
`value` and `onChange` are the `InputState` and `on_change`.

A disabled search box in a shadowed appearance is drawn without its shadow.
GPUI paints a shadow under the whole box, where it would show through the
disabled field's transparent fill.
