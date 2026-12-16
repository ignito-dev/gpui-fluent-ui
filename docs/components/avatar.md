# Avatar

An avatar shows a person: their picture, else their initials, else a generic
person glyph. It can also show their presence and whether they are active.
Use an avatar alone where the person is known from context; use a `Persona`
to show the avatar with the person's name and details beside it.

![Avatars at each size, shape and colour](images/avatar.png)

## Usage

```rust
use gpui_fluent_ui::{
    component::{Avatar, AvatarColor, PresenceStatus},
    *,
};

struct Author {
    name: SharedString,
    status: PresenceStatus,
}

impl Render for Author {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Avatar::new("author")
            .name(self.name.clone())
            .with_color(AvatarColor::Teal)
            .presence(self.status)
    }
}
```

`name` names the avatar and gives its initials: the first letters of the
first and the last word ("Ada King Lovelace" is "AL"), and only the first at
16px. `initials` replaces them. `image` shows a picture over the initials.
With none of the three the avatar shows the person glyph.

## Variants

| What | Builder | Values |
| --- | --- | --- |
| Name | `name(impl Into<SharedString>)` | |
| Initials | `initials(impl Into<SharedString>)` | |
| Picture | `image(impl Into<ImageSource>)` | Cropped to cover the avatar |
| Size | `with_avatar_size(AvatarSize)` | `Size16`, `Size20`, `Size24`, `Size28`, `Size32` (default), `Size36`, `Size40`, `Size48`, `Size56`, `Size64`, `Size72`, `Size96`, `Size120`, `Size128` |
| Size by tier | `small()`, `medium()`, `large()` (`Sizable`) | 24px, 32px, 40px |
| Outline | `with_shape(AvatarShape)` | `Circular` (default); `Square`, a square whose corner radius grows with the size |
| Colour | `with_color(AvatarColor)` | `Neutral` (default), `Brand`, or one of Fluent's thirty named pairs, from `DarkRed` to `Anchor` |
| Presence | `presence(PresenceStatus)` | `Available`, `Away`, `Busy`, `DoNotDisturb`, `Offline`, `OutOfOffice`, `Unknown`, `Blocked`: a badge in the corner |
| Activity | `with_activity(AvatarActivity)` | `Unset` (default); `Active`; `Inactive`, drawn at seven eighths of its size and faded |
| How active shows | `with_active_appearance(AvatarActiveAppearance)` | `Ring` (default), a brand-coloured ring; `Shadow`; `RingShadow` |

A named colour is a pale tint under a dark shade of one hue, the other way
round in the dark theme. An inactive avatar keeps its whole size in layout
and shrinks in its place. A change of activity is animated, and happens at
once when the app asks for reduced motion.

`AvatarSize::edge()` returns a size's edge in pixels, and `shown_initials()`
the initials the avatar will draw, or `None` for the glyph.
`PresenceStatus::label()` is the status in words. `Avatar` is `Styled`. Under
`LayoutDirection::Rtl`, the presence badge (and its cutout in the disc and
active ring) moves to the bottom-left corner.

## Keyboard and accessibility

An avatar is `Role::Image` and is not a tab stop. It is named by
`accessibility_label(impl Into<SharedString>)` if set, and otherwise by the
person's name; the initials are not read separately. A presence status
describes it, in Fluent's words ("do not disturb"). `accessible_name()`
returns the name it will have.

## Differences from Fluent UI React

Fluent's `colorful` colour and `idForColor` are not built: choose one of the
named colours. The `badge` slot is `presence`, and there is no `icon` slot
for a custom glyph. The initials of a 16px or 20px inactive avatar sit a
pixel higher than in the browser.
