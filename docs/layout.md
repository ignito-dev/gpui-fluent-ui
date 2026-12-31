# Layout

The layout module is the spacing, the grid and the frame an application's
windows are laid out with: `gpui_fluent_ui::component::layout`. Fluent's layout
is a four-pixel base unit, a ramp of spacing steps, and a column grid whose
columns, gutters and margins change with the width of the region being laid
out. The module is that rule as types, so a view written with it is on the
rule without arithmetic and without a pixel value of its own.

Use it for everything that is between components: the window's regions, a
page's margins and heading, the cards on a page, the gap between two things.
What is inside a component is the component's: a `Card` pads itself, a
`Field` puts its label where Fluent does.

![Planner's Overview with the grid overlay on: twelve columns between the page's margins, and a row every four pixels](images/layout-overlay.png)

## Usage

A window is an `AppFrame`. Its page is a `Page`, which keeps the margins of
its size class and draws the heading; what is on the page is stacked in
`Section`s, and cards go on a `Grid` with a `Span` that says how many
columns each takes at each size class.

```rust
use gpui_fluent_ui::component::layout::{AppFrame, Grid, Page, Section, SizeClass, Span};
use gpui_fluent_ui::component::{Button, Card, Nav, NavItem, Text, TextRole, TitleBar};
use gpui_fluent_ui::*;

struct Projects {
    names: Vec<SharedString>,
}

impl Render for Projects {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // Two cards across a small page, and four across any wider one: a
        // small page has four columns, a medium one eight, the rest twelve.
        let card = Span::new(2)
            .at_least(SizeClass::Medium, 2)
            .at_least(SizeClass::Large, 3);
        let cards = self.names.iter().map(|name| {
            Card::new(name.clone()).child(Text::new(name.clone()).with_role(TextRole::Body1Strong))
        });

        AppFrame::new()
            .title_bar(TitleBar::new().tall().title("Projects"))
            .navigation(Nav::new("nav").entry(NavItem::new("projects", "Projects")))
            .page(
                Page::new("projects")
                    .title("Projects")
                    .description("Everything the team is working on")
                    .action(Button::new("new").primary().label("New project"))
                    .child(Section::new("Active").child(Grid::new("active").items(card, cards))),
            )
    }
}

fn open(cx: &mut App) {
    gpui_fluent_ui::open_window(TitleBar::window_options(), cx, |_, cx| {
        cx.new(|_| Projects {
            names: vec!["Repair café".into(), "Station garden".into()],
        })
    })
    .detach();
}
```

Nothing in that view is a number of pixels, and it is on the rule at every
window size: the frame tells the page how wide its region is, the page takes
the margin of that width's size class, and the grid takes its columns and
gutter.

## The pieces

| Piece | What it is for |
| --- | --- |
| `Space`, `stack`, `row` | A step of the spacing ramp, and a column and a row whose gap is one |
| `SizeClass` | Fluent's breakpoints, and the columns, margin and gutter of each |
| `AppFrame` | The window: the title bar and the navigation on the base layer, the page beside them |
| `Page`, `Section` | The page's margins, its heading, and the sections stacked on it |
| `Grid`, `Span` | The column grid, and how many columns a child takes at each size class |
| `GridLines` | Where the columns of a region start and end, in whole pixels |
| `KeptInView` | A row or group to bring into view when Tab or an access key moves focus into it |
| `reveal_tab_focus` | Brings the focused part of an application scroll region into view on release of Tab or an access key |
| `NavigationToggle` | The title bar's button that shows and hides the navigation |
| `show_grid_overlay`, `GridOverlay` | The grid drawn over the window, to look at a layout against |
| `LayoutCheck` | The same rule asserted in a UI test |

### Space, stack and row

`Space` is one step of the ramp. It is what the module's own layout takes
wherever it takes a length, and it converts to every length GPUI's style
methods take, so `.gap(Space::M)` and `.p(Space::L)` work on any element.
`stack(gap)` is a column and `row(gap)` a row, each a `Div` with that gap.
Because `row(gap)` takes no `App`, chain `.flex_row_dir(cx)` on it when a row
should reverse under `LayoutDirection::Rtl`.

```rust
use gpui_fluent_ui::base::LogicalStyledExt as _;
use gpui_fluent_ui::component::layout::{Space, row, stack};
use gpui_fluent_ui::component::{Button, Text};
use gpui_fluent_ui::*;

fn rename_form(cx: &App) -> impl IntoElement {
    stack(Space::L)
        .child(Text::new("Rename the project"))
        .child(
            row(Space::S)
                .flex_row_dir(cx)
                .child(Button::new("cancel").label("Cancel"))
                .child(Button::new("rename").primary().label("Rename")),
        )
}

// A density that draws everything a step closer asks the ramp for it.
assert_eq!(Space::L.tighter(), Space::M);
assert_eq!(Space::of(px(16.)), Some(Space::L));
```

### SizeClass

A size class is read from the width of the region being laid out, which is
not always the window: a page beside a navigation is narrower than the
window it is in. `SizeClass::of_region(window, cx)` is the class of the
page's region, and `region_width(window, cx)` its width, for a decision of
the application's own that follows the page's width, such as which columns
of a table to show.

```rust
use gpui_fluent_ui::component::layout::{SizeClass, Space};
use gpui_fluent_ui::*;

let class = SizeClass::of_width(px(1020.));
assert_eq!(class, SizeClass::Large);
assert_eq!((class.columns(), class.margin(), class.gutter()), (12, Space::Xxl, Space::L));
assert!(class >= SizeClass::Medium);
```

### AppFrame

The frame is the window's regions and the two layers Fluent tells them apart
by. The title bar and the navigation are on the base layer; the page is one
step lighter, with a hairline and a rounded corner toward the navigation.

| Method | What it places |
| --- | --- |
| `title_bar(TitleBar)` | The bar, across the top |
| `navigation(element)` | A region `NAVIGATION_WIDTH` (260px) wide at the start. Leave it out and the page takes the width |
| `page(element)` | The page, in what is left |
| `banner(element)` | Something about the whole page, over it and inside its margins: a `MessageBar` |
| `side_panel(element)`, `side_panel_width(px)` | A region at the page's end, such as an inline `Drawer`. The page is laid out in the size class of the width the panel leaves it |
| `child(element)` | What floats over the window: a dialog, a toaster |
| `fold_navigation_below(SizeClass)` | Puts the navigation in a drawer over the page in a narrower window, and gives the page the whole width |
| `navigation_label(text)` | What a screen reader calls that drawer, in place of "Navigation" |
| `translucent_title_bar(bool)` | Draws the bar as a tint over the system's backdrop, solid in high contrast |

#### A navigation that folds

A navigation beside a page leaves the page 260 pixels less, which a narrow
window cannot spare. `fold_navigation_below(class)` puts it in an overlay
drawer in a window narrower than `class` starts at, and the page takes the
whole width. A `NavigationToggle` at the start of the title bar opens the
drawer, under the bar so the toggle stays in reach; choosing in it,
Escape or a click outside closes it. In a window wide enough for the
navigation beside the page, the same toggle hides it and gives the page
the room.

```rust
use gpui_fluent_ui::component::layout::{AppFrame, NavigationToggle, Page, SizeClass};
use gpui_fluent_ui::component::{Nav, NavItem, TitleBar};
use gpui_fluent_ui::*;

fn window() -> impl IntoElement {
    AppFrame::new()
        .title_bar(TitleBar::new().tall().title("Planner").child(NavigationToggle::new()))
        .navigation(Nav::new("nav").entry(NavItem::new("tasks", "Tasks")))
        // Beside the page from 1024 wide, in a drawer below.
        .fold_navigation_below(SizeClass::XLarge)
        .page(Page::new("tasks").title("Tasks"))
}
```

The frame keeps where each window's navigation is. An application that
opens or closes it for a reason of its own, such as showing the results
of a search in it or closing the drawer once a page is chosen, does so
with `show_navigation(shown, window, cx)`, and asks `is_navigation_folded`
first so that a wide window's navigation stays beside the page:

```rust
use gpui_fluent_ui::component::layout::{is_navigation_folded, show_navigation};
use gpui_fluent_ui::*;

fn page_chosen(window: &mut Window, cx: &mut App) {
    if is_navigation_folded(window, cx) {
        show_navigation(false, window, cx);
    }
}
```

#### A title bar over the backdrop

A window that asks the system for its backdrop (Mica on Windows 11, the
blur of what is behind the window on macOS) shows it through its title bar,
as Fluent does. `translucent_title_bar(true)` forwards to
`TitleBar::translucent(true)`, drawing the bar as 80% of the base layer's
colour over the backdrop (while keeping its text and controls opaque) and
leaving the navigation and the page solid, as Fluent draws content over Mica.
You can also set `TitleBar::translucent(true)` directly, inside or outside
a frame. An explicit `AppFrame::translucent_title_bar(true)` or
`AppFrame::translucent_title_bar(false)` overrides the bar's setting.
In High Contrast the bar stays solid.

```rust
use gpui_fluent_ui::component::layout::{AppFrame, Page};
use gpui_fluent_ui::component::TitleBar;
use gpui_fluent_ui::*;

fn show_backdrop(window: &mut Window) {
    if cfg!(target_os = "windows") {
        window.set_background_appearance(WindowBackgroundAppearance::MicaBackdrop);
    }
}

fn frame() -> impl IntoElement {
    AppFrame::new()
        .title_bar(TitleBar::new().title("Planner"))
        .translucent_title_bar(cfg!(target_os = "windows"))
        .page(Page::new("tasks").title("Tasks"))
}
```

A window that shows no backdrop shows whatever is under the frame through
the bar, so turn it on only with one.

### Page and Section

A page keeps its size class's margin on every side, draws its heading, and
stacks its children one `rhythm::SECTION` apart. It scrolls when it is
taller than its region; `fill()` makes it exactly as tall as the region, for
a page whose content scrolls itself, such as a list. `reading()` stops the
content at `READING_WIDTH` (720px), for a page that is read or filled in.

The heading is the title (Title 3, a level 1 heading), a line under it,
`media` before the title, a `lead` such as a breadcrumb over it, and the
page's commands at its end with `action`. The commands go under the title
where one line would leave the title less than half of it. A page that
stands alone, such as a document, may draw its title larger with
`title_role(TextRole::Title2)`; it stays the level 1 heading.

#### Scrolling regions

`ScrollArea` is a region of your own that scrolls, with the scrollbar
Fluent's lists have: a pane beside a list, a preview, a log.

```rust
use gpui_fluent_ui::component::layout::{ScrollArea, Space};
use gpui_fluent_ui::component::Text;
use gpui_fluent_ui::*;

fn headers(lines: &[SharedString]) -> impl IntoElement {
    ScrollArea::new("headers")
        .p(Space::M)
        .children(lines.iter().cloned().map(Text::new))
}
```

It fills its parent, so the parent, or the area itself, needs a height or a
largest height. A gap and padding go around the children; other styles go to
the area's frame. Tab and access keys scroll the focused control into view, up
and down only, not sideways. A sideways area runs from left to right, as `row`
does, also in a right-to-left layout; only the upright scrollbar moves to the
left. The wheel scrolls the innermost area that can still move that way.
For a scrolling region inside an area, use another `ScrollArea`: with a plain
`overflow_y_scroll` element one turn of the wheel moves both.

| What | Builder | Values |
| --- | --- | --- |
| Direction | `horizontal()`, `both()` | Up and down unless set. Both ways is for content with a width of its own: text does not wrap |
| Scrollbar | `scrollbar_mode(ScrollbarMode)` | `Scrolling` (GPUI Kit's default): the thumb shows while the area scrolls, then hides. `Hover`. `Always` |
| Position | `track_scroll(&ScrollHandle)` | Keep the handle to move the area from code |
| Keyboard | `tab_stop(name)` | A Tab stop with this name, for an area with nothing focusable in it |

Leave the mode at its default unless a reader must see at a glance that there
is more, as in a table of data. An area takes no focus. Where nothing in it
does, as in a log, give it `tab_stop(name)`: while it has focus it scrolls
with a page's keys (Left and Right too where it goes sideways) and shows a
focus ring. A `List`, a `Tree`, a `DataGrid` and a `VirtualList` bring their
own scrollbar.

A handle on a `ScrollArea` sees one box that holds all its children, so
`scroll_to_item` cannot pick one of them. To move from code, call
`scroll.set_offset(point(px(0.), -distance))` and `window.refresh()`.

#### Keyboard

A scrolling `Page`, a `Dialog` body and a `Drawer` body scroll vertically
when you release Tab or Shift+Tab. They show the direct child that contains
focus, moving only as far as needed. Each `Grid` cell also counts as a part
to show. In a part taller than the viewport, the control itself comes into
view. For a tall group, wrap each row in `KeptInView` so that the whole row is
shown, its label and hint too. Do so for a `List`, a `Tree`, a grid or an
element of your own that takes focus in a tall part: Tab shows the part's top
for those.

```rust
use gpui_fluent_ui::component::layout::{KeptInView, Page, Section, Space, stack};
use gpui_fluent_ui::component::Checkbox;
use gpui_fluent_ui::*;

fn notifications() -> impl IntoElement {
    Page::new("notifications").title("Notifications").child(
        Section::new("Projects").child(stack(Space::S).children((0..40usize).map(|index| {
            KeptInView::new(Checkbox::new(("project", index)).label(format!("Project {index}")))
        }))),
    )
}
```

For a region of your own, use `ScrollArea` (see [Scrolling
regions](#scrolling-regions)): it does the following itself. To build one by
hand, including one inside a dialog,
give the region a bounded height and pass the same `ScrollHandle` to
`track_scroll` and `reveal_tab_focus`. Keep the handle in the view across
renders. Mark the rows to reveal with `KeptInView`.

```rust
use gpui_fluent_ui::component::layout::{KeptInView, reveal_tab_focus};
use gpui_fluent_ui::component::Checkbox;
use gpui_fluent_ui::*;

fn options(scroll: &ScrollHandle) -> impl IntoElement {
    let region = div()
        .id("options")
        .h(px(160.))
        .overflow_y_scroll()
        .track_scroll(scroll)
        .children((0..40usize).map(|i| {
            KeptInView::new(Checkbox::new(("option", i)).label(format!("Option {i}")))
        }));
    reveal_tab_focus(region, scroll)
}
```

The focused part comes into view with room for its focus ring, where the region
has any to give. At the start and the end of the region that room is its own
padding, so give it at least `theme.stroke.thick`.

This handles vertical scrolling on release of Tab or a control's [access
key](components/README.md#access-keys) only. An access key also scrolls, when
it is pressed, to a control that is out of view altogether. Pointer focus and
programmatic focus leave the offset alone. To reveal a row when you move focus
from code in a region you built, call `scroll.scroll_to_item(row_index)` for a
direct child of the region and `window.refresh()`.

A page that holds nothing that takes focus, such as a page of text or of
reference tables, cannot be read by keyboard at all unless it is a Tab
stop itself: `tab_stop()`. It is then a region named by its title (or by
`accessibility_label`), and while it has focus it scrolls with the keys a
document does: the arrow keys by about two lines, Page Up and Page Down,
Space and Shift with Space by most of what it shows, Home and End to its
ends. A ring just inside its edge shows the focus when it arrived by
keyboard.

```rust
use gpui_fluent_ui::component::layout::Page;
use gpui_fluent_ui::component::Text;
use gpui_fluent_ui::*;

fn licence(text: &'static str) -> impl IntoElement {
    Page::new("licence").title("Licence").tab_stop().reading().child(Text::new(text))
}
```

A `Section` is a heading (Subtitle 2, a level 2 heading) one
`rhythm::HEADING` over what it heads.

### Right-to-left

Under `LayoutDirection::Rtl`, `AppFrame` moves its navigation pane and folded
navigation drawer to the right edge, moves its trailing side panel to the left
edge, and mirrors the page's rounded corner and hairline border. `Page` mirrors
its header row (media, title, and actions), swaps its leading and trailing
column-grid margins, anchors `.reading()` columns to the right edge, and moves
its vertical scrollbar to the left edge. `Section` mirrors its heading row,
`Grid` places its cells from right to left on every row (including partial
rows), and `GridOverlay` measures columns from the right edge.

The rest is GPUI's `div`, whose helpers keep their physical side. Base's
`LogicalStyledExt` has the ones that follow the direction.

- `row(gap)` runs from left to right. `row(gap).flex_row_dir(cx)` mirrors it.
- On a mirrored row, `justify_start` is still the left edge. Use
  `justify_flex_start` for the edge the row starts at, and `justify_flex_end`
  for the other.
- `stack(gap)` runs downwards in both directions. Across it, `items_start` is
  the left edge and `items_end` the right.
- A `Space` is only a length. For one side of an element, use `ps`, `pe`, `ms`
  and `me` with it, not `pl`, `pr`, `ml` and `mr`.

### Grid and Span

A grid has the columns and the gutter of its region's size class. Each child
is placed with a `Span`: a number of columns, and a different number from a
size class upward. `Span::FULL` is every column. A span wider than the grid
is the whole row, and children wrap to the next row when a row is full.
Children in one row are equally tall.

```rust
use gpui_fluent_ui::component::layout::{SizeClass, Span};

// The whole row on a narrow page, half of it from x-large up.
let half = Span::FULL.at_least(SizeClass::XLarge, 6);
assert_eq!(half.columns(SizeClass::Small), 4);
assert_eq!(half.columns(SizeClass::Large), 12);
assert_eq!(half.columns(SizeClass::XxLarge), 6);
```

## The rule

Every value is a multiple of the base unit, four pixels (`BASE_UNIT`), except
the two smallest steps and the two "nudge" steps of Fluent's ramp, which are
for the inside of a control.

The spacing ramp is Fluent's, and each step is the theme's token of the same
name:

| `Space` | Pixels | Fluent token |
| --- | --- | --- |
| `None` | 0 | `spacingHorizontalNone` |
| `Xxs` | 2 | `spacingHorizontalXXS` |
| `Xs` | 4 | `spacingHorizontalXS` |
| `SNudge` | 6 | `spacingHorizontalSNudge` |
| `S` | 8 | `spacingHorizontalS` |
| `MNudge` | 10 | `spacingHorizontalMNudge` |
| `M` | 12 | `spacingHorizontalM` |
| `L` | 16 | `spacingHorizontalL` |
| `Xl` | 20 | `spacingHorizontalXL` |
| `Xxl` | 24 | `spacingHorizontalXXL` |
| `Xxxl` | 32 | `spacingHorizontalXXXL` |

The column grid, for each size class. The class is the region's, the margin
is on every side of the page, and the gutter is between columns and between
rows:

| Size class | Region width | Columns | Margin | Gutter |
| --- | --- | --- | --- | --- |
| `Small` | 320 to 479 | 4 | 16 (`L`) | 16 (`L`) |
| `Medium` | 480 to 639 | 8 | 24 (`Xxl`) | 16 (`L`) |
| `Large` | 640 to 1023 | 12 | 24 (`Xxl`) | 16 (`L`) |
| `XLarge` | 1024 to 1365 | 12 | 24 (`Xxl`) | 16 (`L`) |
| `XxLarge` | 1366 to 1919 | 12 | 32 (`Xxxl`) | 24 (`Xxl`) |
| `XxxLarge` | 1920 and up | 12 | 32 (`Xxxl`) | 24 (`Xxl`) |

A column is a whole number of pixels wide. The columns of a class rarely
divide a region evenly (twelve in Planner's default page, 1024 wide, would
be 66.67 each), and the layout engine puts every edge on a whole pixel, so
fractional columns come out a pixel apart and an overlay drawn at their
exact widths disagrees with what was laid out by as much. So a column is the
most whole pixels the region holds, the gutters are the rule's, and what is
left over goes to the margin at the end, as a design tool's grid of fixed
columns does. The margin at the start stays the rule's, as the one over the
page does: the page's title and first column keep the inset the rule names,
on the four-pixel grid, and the margin at the end is wider by less than a
pixel per column. `GridLines` is that arithmetic; a `Page` pads its content
by its margins, so a `Grid` in it lands every child on its lines; the
overlay draws them; and `LayoutCheck` holds a layout to them.

```rust
use gpui_fluent_ui::component::layout::{GridLines, SizeClass};
use gpui_fluent_ui::*;

let lines = GridLines::new(SizeClass::XLarge, px(1024.));
assert_eq!(lines.column_width(), px(66.));
assert_eq!((lines.leading_margin(), lines.trailing_margin()), (px(24.), px(32.)));
assert_eq!((lines.start(1), lines.end(1)), (px(106.), px(172.)));
```

The vertical rhythm is one value for each kind of gap, the same at every
size class, so nothing moves up or down when a region changes width:

| Gap | `rhythm` | Pixels |
| --- | --- | --- |
| A page's title and the line under it | `TITLE` | 4 |
| A section's heading and what it heads | `HEADING` | 12 |
| Two things in one section that are not on the grid, such as a message over a list | `GROUP` | 16 |
| The page's heading and its first section, and two sections | `SECTION` | 24 |

The window's regions:

| Region | Size |
| --- | --- |
| Title bar | 32, or 48 for `TitleBar::tall()`, a bar that holds medium controls |
| Navigation | 260 wide (`NAVIGATION_WIDTH`) |
| Reading width | 720 (`READING_WIDTH`) |

A card's padding is the `Card`'s own, by its size: 8 small, 12 medium, 16
large, with a gap of the same step between its children. Use one size of
card on a page and what is in two cards side by side starts on the same
line.

## The grid overlay

`show_grid_overlay(true, cx)` draws the rule over every window: each page's
columns, with the margins outside them and the gutters between them left
clear, and a row every four pixels with every fourth one darker. Nothing
under it stops answering the pointer. It is for looking at a layout while it
is being made, so turn it on from something only a developer reaches:

```rust
use gpui_fluent_ui::component::layout;
use gpui_fluent_ui::*;

fn start(cx: &mut App) {
    if cfg!(debug_assertions) && std::env::var_os("SHOW_GRID").is_some() {
        layout::show_grid_overlay(true, cx);
    }
}
```

A region laid out by hand is seen against the same grid with a `GridOverlay`
as its last child: `div().relative().child(content).child(GridOverlay::new(class))`.

## Asserting layout in a test

`LayoutCheck` holds the bounds a view was laid out with to the rule. A UI
test renders the application, reads the bounds of its parts from the test
harness and hands them to the check under a name. The check collects
everything that breaks the rule, and `assert()` fails with all of it at
once, each with its measurements.

```rust
use gpui_fluent_ui::component::layout::{LayoutCheck, rhythm};
use gpui_fluent_ui::*;

// In a test these are read from the window: `window.find("counts").bounds()`.
// A large page: twelve columns of 66, 16 apart.
let page = Bounds::new(point(px(260.), px(48.)), size(px(1016.), px(752.)));
let heading = Bounds::new(point(px(284.), px(72.)), size(px(968.), px(56.)));
let cards = [0., 1., 2., 3.]
    .map(|n| Bounds::new(point(px(284. + n * 246.), px(152.)), size(px(230.), px(84.))));

let mut check = LayoutCheck::new(page);
check
    .top_margin("heading", heading)
    .margins("heading", heading)
    .below("counts", heading, cards[0], rhythm::SECTION)
    .row("counts", &cards)
    .margins("counts", cards[0].union(&cards[3]))
    .columns("first count", cards[0]);
check.assert();

// A card moved off the grid is found, with what it measures.
let mut check = LayoutCheck::new(page);
check.below("counts", heading, cards[0] + point(px(0.), px(3.)), rhythm::SECTION);
assert_eq!(check.failures().len(), 1);
```

| Check | What it holds |
| --- | --- |
| `on_grid`, `rows_on_grid` | Every edge, or the top and bottom, on the four-pixel grid |
| `margins`, `leading_margin`, `top_margin`, `bottom_margin` | The bounds start, or end, on the page's margin |
| `columns`, `starts_on_column`, `ends_on_column` | An edge on a column line: where a column of the region starts, or ends |
| `row` | Children side by side: one top and bottom, equal widths, the gutter between |
| `stack`, `below`, `beside` | A named step between things, one under or beside another |
| `padding` | An inner box inset from an outer one by a step, at its left and its top |
| `keyline`, `trailing_keyline` | An inner box on the keyline a card's padding draws at its start, or its end |
| `same_top`, `same_left`, `same_height` | Edges that line up |

In an application's UI test the check comes with the harness, in
`gpui_fluent_ui::test` (the `test-support` feature), and the parts the module
draws are found by the ids in `layout::part`:

```rust,ignore
use gpui_fluent_ui::component::layout::{part, rhythm};
use gpui_fluent_ui::test::{LayoutCheck, TestWindowExt as _};

let mut check = LayoutCheck::new(window.find(part::CONTENT).bounds());
check
    .top_margin("heading", window.find(part::PAGE_HEADER).bounds())
    .below(
        "list",
        window.find(part::PAGE_HEADER).bounds(),
        window.find("task-list").bounds(),
        rhythm::SECTION,
    )
    // Something that breaks the rule for a reason is named, with the reason.
    // An exception nothing needed fails the test.
    .allow("settings", "a Field with no hint is two pixels off the grid")
    .rows_on_grid("settings", window.find("settings").bounds());
check.assert();
```

A page that is read holds its content to the columns of its reading width:
`LayoutCheck::new(region).content_width(READING_WIDTH + margin * 2.)`, as the
overlay's `content_width` draws them.

Inside a card, what follows its first child starts on the keyline the card's
padding draws, and a split inside a card that spans several columns (a
column of names beside a chart, say) starts on a column of the page:

```rust
use gpui_fluent_ui::component::layout::{LayoutCheck, Space};
use gpui_fluent_ui::*;

let page = Bounds::new(point(px(260.), px(48.)), size(px(1016.), px(752.)));
// A card over the first six columns, its padding 12.
let card = Bounds::new(point(px(284.), px(260.)), size(px(476.), px(200.)));
let names = Bounds::new(point(px(296.), px(300.)), size(px(120.), px(20.)));
let chart = Bounds::new(point(px(530.), px(300.)), size(px(218.), px(20.)));

let mut check = LayoutCheck::new(page);
check
    .columns("card", card)
    .keyline("names", card, names, Space::M)
    .starts_on_column("chart", chart)
    .trailing_keyline("chart", card, chart, Space::M);
check.assert();
```

Measure every view at a window size in each size class the application can
be in: `apps/planner/tests/layout.rs` does this for Planner, down to what is
inside its cards, and `apps/gallery/tests/layout.rs` for the gallery's home
page, a foundation and three component pages, in a window for each class
from large to xxx-large.

## Keyboard and accessibility

The module adds nothing to the tab order and no role of its own, except
where asked: a page that is a `tab_stop()` is one stop, a region named by its
title, and the `NavigationToggle` is a button named by what a press does ("Show
navigation", "Hide navigation"). A page's title is a level 1 heading and a
section's a level 2 heading, so a screen reader's heading navigation walks the
page. The frame's regions are in reading order: title bar, navigation, banner,
page, side panel. A folded navigation's drawer takes focus when it opens and
gives it back to the toggle when it closes. A page brings what Tab or an access
key focuses into view. The overlay is paint only.

## Differences from Fluent UI React

- Fluent UI React has no layout components: its design guidance describes
  the base unit, the spacing ramp, the size classes and a column grid, and
  leaves them to the application. These pieces are that guidance as an API.
- The breakpoints are Fluent's. The columns, margin and gutter of each class
  are this library's: Fluent says what a grid is made of and that it changes
  at the breakpoints, and publishes no numbers.
- The navigation's width is `NavDrawer`'s, 260px.
- Fluent's `spacingHorizontal*` and `spacingVertical*` tokens have the same
  values, so one `Space` serves both axes.
