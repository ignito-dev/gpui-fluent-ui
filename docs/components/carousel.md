# Carousel

`Carousel` is a row of cards shown a page at a time, with dots for the
pages and previous and next buttons, under the cards or over them. Use it
for a few things of equal weight that take turns in one place: featured
items, the pictures of a slideshow, the steps of an introduction. Content a
person must see should not be on a later page; for a list to read through,
use a `List` or a grid of `Card`s; to switch between views, use a
`TabList`.

![An elevated carousel with its navigation under the cards, and a slideshow with a picture for each page in place of its dots and the buttons at its sides](images/carousel.png)

## Usage

The page shown is the application's: the carousel shows `active_index`
and calls `on_active_index_change` with the page a person asks for, by a
dot, by the previous and next buttons, by dragging, or when autoplay moves
on. It does not change its page itself.

```rust
use gpui_fluent_ui::{
    component::{Carousel, CarouselCard},
    *,
};

struct Featured {
    shown: usize,
}

impl Render for Featured {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Carousel::new("featured")
            .w(px(480.))
            .accessibility_label("Featured")
            .active_index(self.shown)
            .cards(["Spring", "Summer", "Autumn"].map(|season| {
                CarouselCard::new()
                    .accessibility_label(season)
                    .h(px(240.))
                    .child(season)
            }))
            .on_active_index_change(cx.listener(|this, index: &usize, _, cx| {
                this.shown = *index;
                cx.notify();
            }))
    }
}
```

## Variants

On `Carousel`:

| What | Builder | Values |
| --- | --- | --- |
| Cards | `card(CarouselCard)`, `cards(impl IntoIterator<Item = CarouselCard>)` | In order |
| Page | `active_index(usize)` | The page shown, from 0 |
| Change | `on_active_index_change(impl Fn(&usize, &mut Window, &mut App) + 'static)` | Called with the page a person asks for |
| Appearance | `with_appearance(CarouselAppearance)` | `Flat` (default); `Elevated`, rounded cards with a shadow, 24px apart, with 16px of room round them |
| Navigation | `with_nav_layout(CarouselNavLayout)` | `Inline` (default), a centred row under the cards; `InlineWide`, the buttons at the ends; `Overlay` and `OverlayWide`, the same over the bottom of the cards; `OverlayExpanded`, the buttons over the middle of each side |
| Dots | `with_nav_appearance(CarouselNavAppearance)` | `Neutral` (default); `Brand`, the selected dot in the brand colour |
| Pictures for dots | `thumbnails(impl IntoIterator<Item = impl Into<ImageSource>>)` | A picture for each page, in page order |
| Room under the cards | `viewport_margin_bottom(Pixels)` | For pictures laid over the bottom |
| Cards a page | `group_size(usize)` | As many as fit by default |
| Where a page sits | `with_align(CarouselAlign)` | `Start`, `Center` (default), `End` |
| Room at the ends | `whitespace(bool)` | The first and last pages sit where `with_align` says, leaving room before or after them |
| Going round | `circular(bool)` | The last page comes before the first |
| Dragging | `draggable(bool)` | The pointer drags the cards from page to page |
| Motion | `with_motion(CarouselMotion)` | `Slide` (default); `Fade`, one page fades into the next |
| Autoplay | `autoplay(bool)`, `on_autoplay_change(..)` | Store each requested state, including the stop on keyboard entry |
| Autoplay's pace | `autoplay_interval(Duration)` | 4 seconds by default |
| Names | `accessibility_label(..)`, `dot_label(..)`, `button_labels(prev, next)`, `autoplay_label(..)` | "Previous page", "Next page", "Autoplay" and "2 of 5" by default |
| Announcement | `announcement(impl Fn(usize, usize) -> SharedString + 'static)` | Such as "Slide 2 of 6", each time the page changes |

On `CarouselCard`:

| What | Builder | Values |
| --- | --- | --- |
| Width | `auto_size(bool)` | As wide as the carousel by default; as wide as what is in it |
| Name | `accessibility_label(impl Into<SharedString>)` | What is on the card |

A card is `Styled`, so it can be given a height or padding as Fluent's
stories give theirs. `CarouselNav` is the dots alone, for a navigation of
the application's own. The readers `selected_index()`, `appearance()`,
`nav_layout()`, `is_circular()`, `autoplay_state()` and `card_list()`
report what the builders set. `carousel::part::card(usize)`, `dot(usize)`
and `thumbnail(usize)` are the element ids of a card, a dot and a picture,
from 1, beside the ids of the other parts in `carousel::part`.

## Keyboard and accessibility

The carousel is a `Role::Region` named by `accessibility_label`. Its
`Role::Group` contains one named `Role::TabPanel` per visible card.
Offscreen cards keep their layout space while their controls leave the
Tab order and accessibility tree. The dots form a `Role::TabList` of
`Role::Tab`s named by `dot_label`. The current page's dot is selected.

The dots are one tab stop, on the selected dot. Left and Right move focus
between them without changing the page, and stop at the first and the
last; Enter or Space shows the focused dot's page. The previous and next
buttons are tab stops of their own, disabled at the ends of a carousel
that is not circular; when one is pressed to the end, focus moves to the
other. Clicks on the carousel stay inside it.

Hovering over the cards pauses autoplay until the pointer leaves.
Entering the carousel with the keyboard stops autoplay and calls
`on_autoplay_change` with `false`. Store that value so rotation stays off
when focus leaves. To restart, activate the autoplay toggle. Its pressed
state indicates that autoplay is on.

## Differences from Fluent UI React

Fluent's uncontrolled `defaultActiveIndex` is not built: the page is
always the application's. The buttons have no tooltips. Under a right-to-left layout direction, the
card strip starts from the right and slides rightward as pages advance (so
dragging right pulls the next page in from the left), the navigation row and
dots flow right-to-left, overlay edge controls swap sides, and chevrons and
dot arrow keys mirror. In an elevated carousel a picture
that fills a card keeps square corners inside its rounded ones, as GPUI clips
to rectangles only. Fluent's `CarouselSlider`, `CarouselViewport` and
`CarouselNavContainer` are drawn by the carousel, and its `CarouselNavImageButton`
is `thumbnails`.
