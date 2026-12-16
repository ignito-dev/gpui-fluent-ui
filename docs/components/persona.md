# Persona

A persona shows a person as their avatar beside up to four lines about them:
their name, then a role, a status or anything else. Use it in a list of
people, a byline or a contact card. Use an `Avatar` alone where there is no
room for the lines or the person is known from context.

![Personas at each size, with one to four lines, and with long lines wrapping in a narrow box](images/persona.png)

## Usage

```rust
use gpui_fluent_ui::{
    component::{Persona, PresenceStatus},
    *,
};

struct Reviewer;

impl Render for Reviewer {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Persona::new("reviewer")
            .name("Alex Morgan")
            .secondary_text("Design lead")
            .presence(PresenceStatus::Available)
    }
}
```

`name` names the avatar, gives it its initials and is the first line.

A persona is as wide as its avatar and its longest line. Where it is given
less room than that, the avatar keeps its size and the lines wrap in what is
left. In a column of people, give each persona the column's width:

```rust
use gpui_fluent_ui::{component::Persona, *};

fn owner(name: SharedString, role: SharedString) -> Persona {
    Persona::new("owner")
        .name(name)
        .secondary_text(role)
        .max_w(px(200.))
}
```

For lines that stay on one line and are cut off at the persona's edge, add
`whitespace_nowrap()` and `overflow_hidden()`.

## Variants

| What | Builder | Values |
| --- | --- | --- |
| Lines | `name`, `primary_text`, `secondary_text`, `tertiary_text`, `quaternary_text`, each `impl Into<SharedString>` | `primary_text` replaces the name as the first line only; the avatar keeps the name. Only the lines given are drawn |
| Size | `with_persona_size(PersonaSize)` | `ExtraSmall` (20px avatar), `Small` (28px), `Medium` (32px, default), `Large` (36px), `ExtraLarge` (40px avatar, larger first line), `Huge` (56px avatar, larger lines) |
| Size by tier | `small()`, `medium()`, `large()` (`Sizable`) | `PersonaSize::Small`, `Medium`, `Large` |
| Line position | `with_text_position(PersonaTextPosition)` | `After` (default), `Before`, `Below` the avatar, each line centred under it |
| Vertical alignment | `with_text_alignment(PersonaTextAlignment)` | `Start` (default): both from the top. `Center`: each centred on the other |
| Presence | `presence(PresenceStatus)` | A badge on the avatar |
| Presence alone | `presence_only(bool)` | The presence badge in place of the avatar. With no presence set, the lines are shown alone |
| Avatar | `image(impl Into<ImageSource>)`, `initials(impl Into<SharedString>)`, `with_avatar_color(AvatarColor)`, `with_avatar_shape(AvatarShape)` | As on `Avatar` |

The readers `persona_size()`, `text_position()`, `text_alignment()`,
`is_presence_only()`, `shown_primary()` (the first line shown) and
`avatar_size()` report what the builders set. `PersonaSize::avatar()`
returns the `AvatarSize` a persona size shows. `Persona` is `Styled`: a
width, or a `max_w`, is the room its lines wrap in.

## Keyboard and accessibility

A persona takes no input and has no role of its own. Its avatar is
`Role::Image`, named by `accessibility_label(impl Into<SharedString>)` if
set and otherwise by the name, and described by the presence. Its lines are
read as text. A presence shown alone is `Role::Image` named by the status
("do not disturb"). Under `LayoutDirection::Rtl`, `PersonaTextPosition::After`
places the lines to the left of the avatar (right-aligned) and `Before` places
them to the right (left-aligned).

## High Contrast on rows

On a highlighted row, the primary and supporting text use the row
foreground. An avatar keeps its own colours.

## Differences from Fluent UI React

Fluent's `avatar` and `presence` slots are the builders above; there is no
slot to pass a custom avatar. A wrapped line under the avatar
(`PersonaTextPosition::Below`) starts at the persona's left edge, as
Fluent's does: only lines shorter than the persona are centred. The smallest presence badge's ring glyphs
(offline, out of office, blocked) are drawn slightly heavier in the
high-contrast theme on Linux.
