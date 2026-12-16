# Content on a highlighted row

In High Contrast, a row filled with the system Highlight colour uses
HighlightText for its text, glyphs and strokes. The supplied theme pairs
cyan with black. A selected row can have a different fill depending on
the collection and its appearance. Let the row resolve selection, hover,
press and disabled state.

`Tree`, `List` and `DataGrid` draw keyboard focus inside a highlighted row
or cell so the stroke sits on the fill it contrasts with. On an ordinary
row the usual outside focus outline remains. A button with its own solid
face, a filled switch track and an avatar keep their own foregrounds.
An open menu also has its own background.

## Drawing custom content

Leave the colour unset for ordinary text and for a GPUI `Svg` passed
directly to a row slot such as `TreeItemLayout::icon_element`,
`List::content` or `DataGrid::cell`. In High Contrast these slots supply
the current text colour to a bare SVG. An explicit colour still wins.

For a glyph nested in a container, use a Fluent `Icon` or read
`window.text_style().color` when GPUI renders the child. A raw GPUI
`Svg` needs a colour on the element itself. The following child works
inside an application-defined container in any of the three collections.

```rust
use gpui_fluent_ui::{App, IntoElement, RenderOnce, Styled as _, Window, svg};

#[derive(IntoElement)]
struct RowGlyph(&'static [u8]);

impl RenderOnce for RowGlyph {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        let ink = window.text_style().color;
        svg().data(self.0).size(window.line_height()).text_color(ink)
    }
}
```

Read the colour inside the child's `render` or a canvas paint callback.
The callback that builds the row runs before GPUI applies the row's style.
A colour saved there can be the surrounding view's foreground. If the
application paints its own opaque background, choose a foreground for
that background.

## Windows

[Windows contrast themes](https://learn.microsoft.com/en-us/windows/apps/design/accessibility/high-contrast-themes)
pair HighlightText with Highlight. The classic Windows
[DrawFocusRect](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-drawfocusrect)
uses XOR to draw the focus rectangle over the item, so it changes the
pixels of a selected item too. Fluent keeps its solid, rounded stroke and
uses the contrasting foreground inside the selection.
