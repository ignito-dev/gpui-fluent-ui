# AvatarGroup

An avatar group shows several people at once: a row of avatars, spread out
or stacked, or one circle cut into slices. The people who do not fit are
behind an overflow button, which shows how many they are and opens a list
of them. Use it where the group matters more than any one person in it, as
the members of a team or the people on a document.

![Stacked avatar groups in every size, and pies of three people](images/avatargroup.png)

## Usage

```rust
use gpui_fluent_ui::{
    component::{AvatarGroup, AvatarGroupItem, AvatarGroupLayout},
    *,
};

struct Team {
    members: Vec<SharedString>,
}

impl Render for Team {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        AvatarGroup::new("team")
            .with_layout(AvatarGroupLayout::Stack)
            .accessibility_label("Team")
            .items(
                self.members
                    .iter()
                    .map(|name| AvatarGroupItem::new().name(name.clone())),
            )
    }
}
```

The group is given every person and splits them itself, as Fluent's
`partitionAvatarGroupItems` does. A row shows at most `max_inline_items`
avatars, five unless set, the overflow button counted: with more people than
that it shows the last of them and puts the first in the list. A pie shows
the first three people and lists everyone. A group whose people all fit has
no button.

An `AvatarGroupItem` is one person: `name` names their avatar, gives its
initials and labels them in the list; `initials` replaces the initials;
`image` shows a picture; `with_color` sets the colour, which is otherwise
the one Fluent's `colorful` picks from the name.

## Variants

| What | Builder | Values |
| --- | --- | --- |
| Layout | `with_layout(AvatarGroupLayout)` | `Spread` (default), with a gap that grows with the size; `Stack`, each avatar over the one before it in a ring of the page's colour; `Pie`, the first person on the left half and the next one or two on the right |
| Size | `with_avatar_size(AvatarSize)` | Avatar's fourteen sizes, `Size16` to `Size128`; `Size32` (default) |
| Size by tier | `small()`, `medium()`, `large()` (`Sizable`) | 24px, 32px, 40px |
| People | `item(AvatarGroupItem)`, `items(impl IntoIterator<Item = AvatarGroupItem>)` | |
| Inline people | `max_inline_items(usize)` | 5 (default), the overflow button counted; at least 1 |
| Overflow button | `with_indicator(AvatarGroupIndicator)` | `Count`, as `+3`, or `99+` over 99; `Icon`, three dots. Unset, the count from 24px and the dots below |
| Count shown | `count(usize)` | The number of people in the list unless set |
| Button's tooltip and name | `overflow_label(impl Into<SharedString>)` | "View more people." (default) |
| Tooltip held | `tooltip_visible(bool)` | Shown or hidden whatever the pointer and the focus do |
| List held | `open(bool)`, `on_open_change(Fn(&bool, &mut Window, &mut App))` | The list open or closed, and the state it would like next |

The overflow button is a circle the avatars' size, in the neutral colours,
which change on hover and press and stay selected while the list is open. On
a pie it is the whole circle, transparent, and opens the list with a click
anywhere on the pie. The list is a small popover above the button, 220px
wide, its rows a 24px avatar beside the name, and from seven people on it
scrolls.

`inline_items()` and `overflow_items()` return the people the group will
show and list. `AvatarGroupItem::color()` returns the colour a person's
avatar is drawn in. `AvatarGroup` is `Styled`.

## Keyboard and accessibility

The group is `Role::Group`, named by `accessibility_label`. Each avatar in
a row is Avatar's `Role::Image`, named by the person, and each slice of a
pie is a `Role::Image` named by its person. The overflow button is the
group's one tab stop: a `Role::Button` named by its tooltip, which says
whether its list is open. Enter or Space opens the list, `Role::Dialog`
named "Overflow", whose people are a `Role::List` of `Role::ListItem`s.
The focus stays in the list until Escape closes it and gives the focus back
to the button. Under `LayoutDirection::Rtl`, spread and stack rows run right to
left with the overflow button on the left, pie slices mirror horizontally, and
each overflow popover row places the avatar on the right of its label.

## Differences from Fluent UI React

The group splits its people itself: there is no `AvatarGroupPopover` or
`partitionAvatarGroupItems` to compose, and no `AvatarGroupItem` element.
GPUI clips to rectangles and has no transform for laid-out elements, so a
pie's slices are drawn here rather than clipped and scaled: the half-size
initials of a pie of three are laid out at half size, and sit up to a pixel
from where the scaled ones are. A pie's half-size pictures are cut to the
circle a row of pixels at a time, with the circle's edge drawn in the
picture's colours.
