# Tag

A tag is a short label for a thing, such as a category, a filter or a person
added to a list, which may be removed, pressed, or both. The tag module has
three components: `Tag`, a label or one button that removes it;
`InteractionTag`, a primary button that does something with the tag and an
optional second button that removes it; and `TagGroup`, tags in a row with
one size and appearance, which can hide the tags it has no room for behind a
"+N" tag. Either tag can lead with a person's avatar and have a second line
under its label. To pick tags from a list as the user types, use a
`TagPicker`; for a count or a status on something else, a `Badge`.

![Filled tags, rounded and circular: plain, with an icon, dismissible, interaction tags and a group](images/tag.png)

## Usage

A tag never removes itself: the application owns the list it is in. A group
with `on_dismiss` makes every tag in it dismissible and says which one was
dismissed by its value.

```rust
use gpui_fluent_ui::{
    component::{Tag, TagGroup},
    *,
};

struct Filters {
    labels: Vec<SharedString>,
}

impl Render for Filters {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        TagGroup::new("filters")
            .accessibility_label("Filters")
            .on_dismiss(cx.listener(|this, value: &SharedString, _, cx| {
                this.labels.retain(|label| label != value);
                cx.notify();
            }))
            .tags(
                self.labels
                    .iter()
                    .map(|label| Tag::new(label.clone(), label.clone())),
            )
    }
}
```

A tag on its own is dismissed through its own `on_dismiss`, which is called
with `&()`:
`Tag::new("q3", "Q3").on_dismiss(cx.listener(|this, _: &(), _, cx| ..))`.

A tag for a person leads with their avatar, and may say more about them on
a second line. The tag sizes and shapes the avatar to itself, so give it the
person's name, picture and presence only:

```rust
use gpui_fluent_ui::component::{Avatar, PresenceStatus, Tag};

let tag = Tag::new("mira", "Mira Castell")
    .media(
        Avatar::new("mira-avatar")
            .name("Mira Castell")
            .presence(PresenceStatus::Available),
    )
    .secondary_text("Designer")
    .dismissible(true);
```

A group that may hold more tags than it has room for takes `overflow(true)`
and a width. Those that do not fit are hidden, the last first, behind an
interaction tag reading "+N", which opens a menu of them:

```rust
use gpui_fluent_ui::component::{Avatar, InteractionTag, TagGroup};
use gpui_fluent_ui::{Styled as _, px};

let people = ["Mira Castell", "Jonas Petrov", "Aiko Tanabe", "Lucia Ferrand"];
let group = TagGroup::new("people")
    .accessibility_label("People")
    .overflow(true)
    .w(px(360.))
    .tags(people.map(|name| {
        InteractionTag::new(name, name)
            .media(Avatar::new(format!("{name} avatar")).name(name))
            .secondary_text("Available")
    }));
```

## Variants

On all three:

| What | Builder | Values |
| --- | --- | --- |
| Size | `with_tag_size(TagSize)`, or `small()`, `medium()`, `large()` (`Sizable`) | `ExtraSmall`: 20px, set by name only. `Small`: 24px. `Medium` (default): 32px. Tags have no large: `large()` is medium. A small tag's cross is 16px, or 12px in a [compact application](icon.md#in-a-compact-application) |
| Appearance | `with_appearance(TagAppearance)` | `Filled` (default): a neutral fill. `Outline`: a stroke and no fill. `Brand`: a fill tinted with the brand colour |
| Disabled | `disabled(bool)` | Painted as unavailable; a tag cannot be dismissed or pressed |
| Name | `accessibility_label(impl Into<SharedString>)` | |

On `Tag::new(id, label)` and `InteractionTag::new(id, label)`:

| What | Builder | Values |
| --- | --- | --- |
| Shape | `with_shape(TagShape)` | `Rounded` (default): Fluent's medium radius. `Circular`: a pill |
| Icon | `icon(impl Into<Icon>)` | Before the label |
| Media | `media(Avatar)` | An avatar before the label, in place of an icon. The tag sizes it, 16, 20 or 28px for extra small, small and medium, and shapes it, square in a rounded tag and round in a circular one, whatever it was given; it keeps its name, picture, colour and presence. The tag's padding before it goes |
| Second line | `secondary_text(impl Into<SharedString>)` | Under the label, in caption 2, with the label a step smaller (caption 1) and the two centred in the tag. On an `InteractionTag` it is on the primary button |
| Value | `value(impl Into<SharedString>)` | What a `TagGroup` names the tag by when it is dismissed: the label unless set |
| Dismissible | `dismissible(bool)`, or `on_dismiss(impl Fn(&(), &mut Window, &mut App) + 'static)` | A `Tag` becomes a button that removes it, with the dismiss glyph. An `InteractionTag` gains its secondary button |
| Dismiss name | `dismiss_label(impl Into<SharedString>)` | On a `Tag`, what activating it is said to do: "Remove" unless set. On an `InteractionTag`, the secondary button's name: "Remove" and the label unless set |
| Tab order | `tab_index(isize)`, `tab_stop(bool)`, `track_focus(&FocusHandle)` | For a dismissible `Tag`, and for both buttons of an `InteractionTag`; `track_dismiss_focus` gives its secondary button a handle of its own |

On `Tag` only:

| What | Builder | Values |
| --- | --- | --- |
| Selected | `selected(bool)` | Painted in the brand colour, as one chosen among others. A dismissible tag says it is a toggle that is pressed or not; pass the state both ways. A disabled tag is painted disabled either way |

On `InteractionTag` only:

| What | Builder | Values |
| --- | --- | --- |
| Press | `on_click(impl Fn(&ClickEvent, &mut Window, &mut App) + 'static)` | The primary button's activation |
| Icon under the pointer | `hover_icon(impl Into<Icon>)` | The glyph an outline tag shows instead of its icon while its primary button is hovered or pressed, usually the filled variant (`IconName::CalendarMonthFilled` for `IconName::CalendarMonth`): in the brand colour, or in the tag's own foreground when it is selected. Fluent's own examples pass the icon as such a pair. Filled and brand tags keep their icon, as Fluent's do |
| Toggle | `selected(bool)` | Makes the primary button a toggle, painted in the brand colour while on. Calling it at all makes the tag a toggle, so pass the state both ways and do not call it on a tag that is never selected. It is also `Selectable::selected` |

On `TagGroup::new(id)`, `tag(impl Into<TagGroupItem>)` and `tags(..)` add a
`Tag` or an `InteractionTag`, and `on_dismiss(impl Fn(&SharedString, &mut
Window, &mut App) + 'static)` makes every tag dismissible and is called with
the value of the one dismissed.

In the React Dismiss story, each `Tag` sets `dismissible` and names its
dismiss icon. The `TagGroup` handles the dismissal event.

| What | Builder | Values |
| --- | --- | --- |
| Overflow | `overflow(bool)` | The group is as wide as it is made (`w`, `w_full`, a flex parent) and hides the tags that do not fit, the last first, behind an interaction tag reading "+N" in the group's size and appearance. It opens a menu of the hidden tags, each named by its label with its second line under it; a hidden interaction tag's item runs its `on_click`. The decision is made again every frame |
| Tags always shown | `minimum_visible(usize)` | How many tags stay whatever the room: none unless set |
| Room for the gaps | `overflow_padding(Pixels)` | Room kept free at the end, which the gaps between the tags must fit in, as Fluent's `Overflow` `padding`: the gap between two tags for each tag in the group unless set |
| Focus | `track_overflow_focus(&FocusHandle)` | The "+N" tag's focus handle |

The readers `label()`, `shown_value()`, `appearance()`, `tag_size()`,
`shape()`, `is_disabled()`, `is_dismissible()`, `has_media()`,
`secondary()` and `is_selected()` give back what the builders set; a group
has `len()`, `is_empty()`, `tag_size()`, `appearance()`, `is_disabled()` and
`is_overflowing()`. All three are `Styled`. An `InteractionTag` is a
`MenuTrigger`: given to `Menu::trigger`, its primary button opens the menu
and says whether it is expanded. While the menu is open, a primary press
on the remove button dismisses the menu. Pressing the remove button again
removes the tag.

## Keyboard and accessibility

A tag that is not dismissible is text: it has no role and is not a tab stop.
A dismissible tag is `Role::Button`, named by its label or its
`accessibility_label` and described by what activating it does ("Remove").
An interaction tag is two buttons, each its own tab stop: the primary named
by its label, the secondary "Remove" and the label. A tag with a second line
is named by its label and that line, "Mira Castell, Designer", as Fluent's
button is named by its text. A selected interaction tag, or a selected
dismissible tag, is a toggle button that says whether it is pressed, both
ways. A disabled tag is not a tab stop and does nothing. A tag's avatar is
an image named by the person, as Avatar always is.

A dismissible tag, or an interaction tag's secondary button, is dismissed by
a click, Enter, Space, Delete or Backspace. A click on a tag does not reach
a clickable element it is inside.

A group is `Role::Toolbar`, named by its `accessibility_label`. Tab enters it
on its first tag; Left and Right move between its tags, round the ends.
When a tag in a group is dismissed, focus moves to the tag after it, or to
the one before when it was the last. In a group with overflow a hidden tag
is not drawn and is no tab stop, so the arrow keys pass over it; the "+N"
tag is the group's last stop, a button named "N more tags" that says
whether its menu is expanded, and the menu is Menu's, with its own keys.

Under `LayoutDirection::Rtl`, `Tag` and `InteractionTag` lay out media/icon,
label, and dismiss button right to left with mirrored corners, dividers, and
focus rings, and `TagGroup` flows tags right to left with Left/Right arrow
navigation matching visual direction.

## High Contrast on rows

On a highlighted row, an outline tag takes its text, stroke and dismiss button divider from the row
wherever its face is transparent.

## Differences from Fluent UI React

Fluent's `size` is `with_tag_size`, `appearance` is `with_appearance` and
`shape` is `with_shape`. An `InteractionTag` is one component here, where
Fluent builds it from `InteractionTagPrimary` and `InteractionTagSecondary`.
It knows whether it has a secondary button, so there is no
`hasSecondaryAction` to pass: a dismissible one is drawn as one shape, the
primary button square at the side the secondary button is on, with a
hairline between the two.
A group's `onDismiss` is told the tag's value alone. Fluent's `media` slot
takes any element and gives an avatar in it its size and shape through a
context; here it takes an `Avatar`, which the tag sizes and shapes itself.
Fluent's overflow is composed by the caller from `Overflow`, `OverflowItem`,
`useOverflowMenu` and a `Menu`; here it is `TagGroup::overflow`, composed
as Fluent's TagGroup example composes it. That example's menu items hold the
hidden tags themselves, avatar and all; here each is a menu item of the
tag's label and second line, because a `MenuItem` takes a label, an icon and
a line under it, not an element.
