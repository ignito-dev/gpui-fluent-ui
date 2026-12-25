# TeachingPopover

A teaching popover explains one thing about the control it points at, the
first time someone meets it: a new feature, or a better way to do something.
It opens over its trigger with an arrow, holds a short title and text, often
a picture, and one or two actions. Given pages, it is a tour that steps
through a few such tips. For content that belongs to a button use a
`Popover`; for a line of text about a control use a `Tooltip`.

![The teaching popover page's triggers, one for each content in each appearance; each opens its popover on a press](images/teachingpopover.png)

## Usage

A tip, with a picture, a primary action that does what the tip suggests and
a secondary one that dismisses it. The secondary action and the dismiss
button in the header close the popover; the primary one leaves it open
unless it is the only action:

```rust
use gpui_fluent_ui::{
    component::{Button, TeachingPopover, TeachingPopoverMedia},
    *,
};

struct Planner;

impl Render for Planner {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        TeachingPopover::new("board-tip")
            .trigger(Button::new("board").label("Board view"))
            .header("New")
            .media(div().size_full(), TeachingPopoverMedia::Short)
            .title("Plan by the week")
            .child("Board view lays out a week of tasks side by side.")
            .primary_action("Show me", |_, _, _| {})
            .secondary_action("Not now", |_, _, _| {})
    }
}
```

A tour: the page shown is the view's, and Back and Next ask for the page
either side. On the first page Back reads "Close" and on the last Next reads
"Finish"; either ends the tour, which calls `on_finish` and closes:

```rust
use gpui_fluent_ui::{
    component::{Button, TeachingPage, TeachingPopover},
    *,
};

struct Tour {
    page: usize,
}

impl Render for Tour {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tip = |title: &'static str, text: &'static str| {
            TeachingPage::new().title(title).child(text)
        };
        TeachingPopover::new("tour")
            .trigger(Button::new("start").label("Take the tour"))
            .header("Getting started")
            .pages([
                tip("Add a task", "Type in the box at the top and press Enter."),
                tip("Set a date", "Choose a day for a task from its menu."),
                tip("Share a plan", "Invite the team from the Share button."),
            ])
            .with_active_page(self.page)
            .on_page_change(cx.listener(|this, page: &usize, _, cx| {
                this.page = *page;
                cx.notify();
            }))
            .on_finish(cx.listener(|this, _: &usize, _, cx| {
                this.page = 0;
                cx.notify();
            }))
    }
}
```

## Variants

| What | Builder | Values |
| --- | --- | --- |
| Colouring | `with_appearance(TeachingPopoverAppearance)`, or `brand()` | `Default`: the neutral surface. `Brand`: the brand colour, with the footer's buttons inverted to stand on it |
| Header | `header(text)`, `header_icon(Icon)`, `dismissible(bool)` | A line of caption text after a lightbulb glyph (or the icon given), and a dismiss button at the end, on by default |
| Media | `media(element, TeachingPopoverMedia)` | Above the title, usually an `Image` that covers its box. The box is 288px wide, and `Short` (117px), `Medium` (176px) or `Tall` (square) |
| Title and text | `title(text)`, and children (`TeachingPopover` is a `ParentElement`) | The title in Subtitle 2, the children below it |
| Actions | `primary_action(label, handler)`, `secondary_action(label, handler)` | The footer's buttons: primary first, then secondary. The secondary closes the popover; without one, the primary does |
| Footer layout | `footer_axis(Axis)`, or `vertical_footer()` | `Horizontal` (default): in a row at the end. `Vertical`: stacked at full width |
| Pages | `page(TeachingPage)`, `pages(…)` | A tour, one body a page; `TeachingPage` has `media`, `title` and children |
| Page shown | `with_active_page(usize)`, `on_page_change(Fn(&usize, …))`, `on_finish(Fn(&usize, …))` | Controlled: the popover shows the page given and asks for another |
| Tour footer | `with_carousel_layout(TeachingCarouselLayout)` | `Centered` (default): Back, the dots, Next. `Offset`: the dots first, both buttons at the end |
| Page count | `with_page_count(Fn(usize, usize) -> SharedString)` | Text in place of the dots, given the page from 1 and the number of pages |
| Tour labels | `next_label`, `previous_label`, `close_label`, `finish_label` | "Next", "Previous", "Close" and "Finish" by default |
| Placement | `with_placement(SurfacePlacement)` | `Above` (default), `Below`, `Before`, `After`, centred on the trigger |
| Open | `open(bool)`, `default_open(bool)`, `on_open_change(…)` | As `Popover`'s |
| Focus trap | `trap_focus(bool)` | On by default, as Fluent's: Tab stays inside the surface while it is open |
| Press outside | `overlay_closable(bool)` | On by default |
| Name | `accessibility_label(text)` | Names the surface; by default its title, or the first page's |

`trigger` takes any element that is `Selectable`, usually a `Button`, and
`TeachingPopover` is `Styled`. A trigger with a pixel/rem `min_w` or `max_w`,
`max_w_full()`, or `overflow_hidden()` shrinks in a row or column as it does
without a teaching popover. The readers `appearance()`, `placement()`,
`is_dismissible()`, `is_footer_vertical()`, `is_carousel()`,
`active_page()`, `carousel_layout()`, `has_page_count()` and
`is_focus_trapped()` give back what the builders set. Element ids for tests
are in `teachingpopover::part`.

## Keyboard and accessibility

Base's `Popover` owns opening, Escape and the focus trap. The surface is a
`Role::Group` named by its title; the dismiss button is a `Role::Button`
named "Dismiss"; the dots are Base `Tabs`: a `Role::TabList` of `Role::Tab`s,
the page shown selected, each named "Page 1" and so on.

| Key | Does |
| --- | --- |
| Enter, Space | On the trigger, open the popover; on a button inside, press it |
| Tab, Shift+Tab | Opening moves focus to the dismiss button. Tab moves through the dismiss button, the actions or Back, the dots and Next, and round, inside the surface |
| Left, Right | On the dots, move between them (in visual direction under RTL) |
| Escape | Closes the popover and gives focus back to the trigger |

The [access keys](README.md#when-the-letters-show) in it are underlined from the
start when the keyboard opened it, and otherwise once Alt is pressed.

With `trap_focus(false)` in a composite list row or a navigable grid cell,
Shift+Tab from the first stop returns to the trigger. Tab from the last
stop continues to the next control after the trigger. The popover stays
open in both cases.

Under a right-to-left layout direction, `SurfacePlacement::Before` and `After`
swap physical sides, the header icon and title move to the right with the
dismiss button on the left, body text aligns right, horizontal footer and
carousel-footer rows flip (`Previous` on the right, `Next` on the left), and
the page dots flow right-to-left.

## Differences from Fluent UI React

Fluent builds the popover from parts (`TeachingPopoverHeader`, `…Body`,
`…Title`, `…Footer`, `…Carousel`, `…CarouselCard`, `…CarouselFooter`,
`…CarouselNav`, `…CarouselPageCount`); here they are the builders of one
component. The tour's page is controlled, where Fluent's carousel keeps its
own by default. The surface touches its trigger with the arrow drawn over
the trigger's top, as Fluent's does: Fluent turns the arrow on after
Popover has placed the surface. Fluent's dots do not wrap from the last to
the first; Base's tab list, which the dots are, does. The carousel's
animation between pages is not built.
