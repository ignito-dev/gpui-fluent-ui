# Nav

A nav is the side navigation of an application: its destinations as rows,
categories that open onto sub-items, section headers, dividers and commands
among them, with the application's name, a header holding the button that
closes the pane, and a footer. Use it to move between the places of an application. For views
of one place, use a `TabList`; for the path down a hierarchy, a
`Breadcrumb`.

![A nav at each density, its selected item marked, in each state](images/nav.png)

## Usage

The selected destination and the set of open categories are the
application's. The nav shows what it is given and asks for changes through
`on_select` and `on_open_categories_change`; it changes nothing itself.

```rust
use gpui_fluent_ui::{
    component::{
        IconName, Nav, NavAction, NavCategory, NavDivider, NavItem, NavSectionHeader,
        NavSubItem,
    },
    *,
};

struct Sidebar {
    page: SharedString,
    open: Vec<SharedString>,
    projects: usize,
}

impl Render for Sidebar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Nav::new("sidebar")
            .accessibility_label("Workspace")
            .w_64()
            .selected_value(self.page.clone())
            .open_categories(self.open.iter().cloned())
            .on_select(cx.listener(|this, value: &SharedString, _, cx| {
                this.page = value.clone();
                cx.notify();
            }))
            .on_open_categories_change(cx.listener(|this, open: &[SharedString], _, cx| {
                this.open = open.to_vec();
                cx.notify();
            }))
            .entry(NavSectionHeader::new("Workspace"))
            .entry(
                NavItem::new("home", "Home")
                    .icon(IconName::Home)
                    .selected_icon(IconName::HomeFilled),
            )
            .entry(NavItem::new("inbox", "Inbox").icon(IconName::Document).count(3))
            .entry(
                NavAction::new("new-project", "New project")
                    .icon(IconName::Add)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.projects += 1;
                        cx.notify();
                    })),
            )
            .entry(NavDivider::new())
            .entry(
                NavCategory::new("files", "Files")
                    .icon(IconName::Folder)
                    .item(NavSubItem::new("reports", "Reports"))
                    .item(NavSubItem::new("archive", "Archive")),
            )
    }
}
```

A nav is its own panel. It paints the surface its rows are drawn on
(`neutral_background_4`) and lays them out as the body of Fluent's
`NavDrawer` does: 10px before the rows and 4px after them, 25px above and
below, 2px between one row and the next, and a 1px edge after the panel that
only the high contrast theme shows. A selected row's bar is in the padding
before it, a selected sub-item's too. Under a right-to-left layout direction, the header, rows,
selection indicator, sub-item indent, counts, category chevrons, split-row
buttons and trailing border all mirror. Give the nav its width; Fluent's drawer is 260px. `Nav` is
`Styled`, so each part of the panel can be replaced: padding and gap are the
rows' (`pt_0()` under a header of the application's own), `bg(..)` gives
another surface, `border_0()` suits a nav that is not at the start edge,
and `.p_0().gap_0().border_0()` takes away the space around the body's rows
and the panel's edge. That also hides the selection bars, which need 6px
before the rows, and a footer keeps its own small spaces: see below.

### Scrolling a long nav

The enclosing region owns vertical scrolling. Keep its `ScrollHandle` in the
view and pass it to both `track_scroll` and `reveal_focused`. Tab and Shift+Tab
then scroll just enough to show the newly focused row, including when focus
moves to a button on that row. Clicking a partly visible row leaves it in
place. You can scroll away from the focus until the next focus change.

```rust
use gpui_fluent_ui::{component::{Nav, NavItem}, *};

fn destinations(scroll: &ScrollHandle) -> impl IntoElement {
    div()
        .id("destinations")
        .h_full()
        .overflow_y_scroll()
        .track_scroll(scroll)
        .child(
            Nav::new("pages")
                .reveal_focused(scroll)
                .entry(NavItem::new("home", "Home"))
                .entry(NavItem::new("inbox", "Inbox")),
        )
}
```

### A drawer

Fluent's stories give a drawer a header with a `Hamburger`, the
application's name as its first row, rows with buttons of their own, and a
footer. A `Nav` takes each:

```rust
use gpui_fluent_ui::{
    component::{
        Hamburger, IconName, MenuItem, MenuList, Nav, NavAppItem, NavItem, NavRowAction,
    },
    *,
};

struct Pane {
    page: SharedString,
    pinned: bool,
    shown: bool,
}

impl Render for Pane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pin = if self.pinned { "Unpin" } else { "Pin" };
        Nav::new("pane")
            .accessibility_label("Workspace")
            .w(px(260.))
            .h_full()
            .selected_value(self.page.clone())
            .on_select(cx.listener(|this, value: &SharedString, _, cx| {
                this.page = value.clone();
                cx.notify();
            }))
            .header(
                Hamburger::new("hamburger")
                    .tooltip("Close navigation")
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.shown = false;
                        cx.notify();
                    })),
            )
            .entry(NavAppItem::new("app", "Larkspur").icon(IconName::PersonCircle32Regular))
            .entry(
                NavItem::new("home", "Home")
                    .icon(IconName::Home)
                    .toggle(
                        NavRowAction::new("pin-home", pin)
                            .selected(self.pinned)
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.pinned = !this.pinned;
                                cx.notify();
                            })),
                    )
                    .menu(
                        NavRowAction::new("more-home", "More options"),
                        MenuList::new().entry(MenuItem::new("rename", "Rename")),
                    ),
            )
            .footer_entry(NavItem::new("settings", "Settings").icon(IconName::Settings))
    }
}
```

The header is above the rows, 14px from the start and 5px from the top and
bottom, and the body under it is not padded above; the footer is below them,
at the bottom of a nav taller than its rows, and the body over it is not
padded below by default. The footer's rows have the body's sides, so their
icons, labels, counts and selection bars line up with the rows above, with
2px over the first, 4px under the last and 2px between. The left and right
padding you set on the nav are the footer's too; a bottom padding or a gap
changes the body alone. A selection bar is drawn 6px before its row, so keep
at least that much padding at the start: with less, part of the bar is cut
off, and with 2px or less all of it. The body clips what its rows draw past
it, as Fluent's scrolling body does.

A nav with a footer needs 6px more height than Fluent's drawer, for the space
over and under the footer. In a panel of a fixed height that the rows filled
exactly, the body now loses its last 6px. Make the panel 6px taller, and more
if a long footer label now wraps, since the footer's rows are 14px narrower.
Or leave the nav its natural height and scroll the region around it, as in
[Scrolling a long nav](#scrolling-a-long-nav).

A row is selected and reported by its value, and its element is found under
the same value as its id. Where the value is a name something else in the
window has as its id, such as a route and its screen, `with_id` gives the
row another id and the value stays what the application calls the
destination.

## Variants

On `Nav`:

| What | Builder | Values |
| --- | --- | --- |
| Density | `small()`, `medium()`, `large()` (`Sizable`) | Small is Fluent's small density; medium (default) and large are its medium one |
| Rail | `collapsed(bool)` | Narrows the nav to a rail: items, categories and actions show their icon alone, and section headers and sub-items are not shown |
| Selection | `selected_value(impl Into<SharedString>)` | The value of the selected item or sub-item |
| Open categories | `open_categories(impl IntoIterator<Item = impl Into<SharedString>>)` | The values of the open categories |
| Select | `on_select(impl Fn(&SharedString, &mut Window, &mut App) + 'static)` | Called with the value of an activated item or sub-item |
| Open change | `on_open_categories_change(impl Fn(&[SharedString], &mut Window, &mut App) + 'static)` | Called when a category's row is activated, with the open set the nav would like next: the given set with that category taken out if it was open and put in if not. A rail shows every category closed, so activating one there asks for it to be open |
| Rows | `entry(impl Into<NavEntry>)`, `entries(..)` | Any of `NavItem`, `NavAction`, `NavCategory`, `NavSectionHeader`, `NavDivider` and `NavAppItem` |
| Header | `header(impl IntoElement)` | Above the rows, as Fluent's `NavDrawerHeader`: usually a `Hamburger` |
| Footer | `footer_entry(impl Into<NavEntry>)`, `footer_entries(..)` | Rows below the others, as Fluent's `NavDrawerFooter`, selected and reported as the others are |
| Name | `accessibility_label(impl Into<SharedString>)` | The navigation landmark's name |
| Reveal selected row | `reveal_selected(&ScrollHandle)` | Scroll the selected row into view once on selection or appearance, including a sub-item revealed by expansion. Switching between children of the same closed category reveals that category again. Focus stays put and the user can then scroll freely. |
| Reveal focused row | `reveal_focused(&ScrollHandle)` | Reveals the row in the enclosing scroll region when keyboard focus moves to it or one of its buttons |

The rows:

| Row | What it is |
| --- | --- |
| `NavItem::new(value, label)` | A destination at the top level |
| `NavCategory::new(value, label)` | A row that opens onto sub-items, added with `item(NavSubItem)` or `items(..)`. It is not a destination: its row opens and closes it. While closed it stands for the sub-item selected inside it, and is drawn selected |
| `NavSubItem::new(value, label)` | A destination inside a category |
| `NavAction::new(id, label)` | A command among the destinations, such as "New project", drawn as an item is. `on_click(impl Fn(&ClickEvent, &mut Window, &mut App) + 'static)` says what it does. It is never selected and `on_select` does not hear of it |
| `NavSectionHeader::new(label)` | A heading over a group of rows |
| `NavDivider::new()` | A line between groups of rows |
| `NavAppItem::new(id, label)` | The application's name and glyph, first among the rows: Fluent's `AppItem`. With `on_click(..)` it is a button that lights under the pointer as a row does; without, it is Fluent's `AppItemStatic` and takes no input. `icon(impl Into<Icon>)` or `icon_element(impl IntoElement)` give its glyph, drawn 32px across in the medium density and 24px in the small one, as the stories size theirs; `is_static()` and `id()` read it back |

A `NavItem` and a `NavSubItem` take buttons at the end of the row, each a
`NavRowAction::new(id, label)`: an icon-only button named by its label, which
is also its tooltip. `action(..)` puts Fluent's `SplitNavItem` action button
first, a pin unless `icon(..)` says otherwise; `menu(button, MenuList)` a
button that opens the menu, three dots unless told otherwise, whose
`on_click` is not called; and `toggle(..)` a button last, a pin that is
filled while `selected(true)`, announced as pressed or not. The buttons show
while the row is under the pointer or holds the focus, and keep their place
while hidden; a selected toggle is always shown, as a pinned row's pin is.
A rail shows none of them. A row with buttons is found under its value, and
the button that selects it inside it as `nav::part::ITEM`; each button is
found under its own id, and `is_selected()` and `id()` read a `NavRowAction`
back.

`Hamburger::new(id)` is Fluent's `Hamburger`: a transparent button showing
the filled navigation glyph, named "Navigation" unless `accessibility_label`
or `tooltip(label)` names it otherwise (the second also shows the name as a
tooltip, as the stories do). `expanded(bool)` says whether the pane it opens
is open, for a hamburger outside the pane, and `on_click` says what it does.
It is `Styled` and `Sizable`. Use `.small()` for a 24px square button with
the same 20px glyph, 16px in a compact application. An unsized hamburger follows the application density,
including when passed as a custom header.

An item, a category and an action take `icon(impl Into<Icon>)`,
a glyph painted in the row's colour, 20px as Fluent's nav icons are, or
16px in the same column in a small nav of a
[compact application](icon.md#in-a-compact-application); `icon_element(impl
IntoElement)`, any element painted as it was built, such as an avatar (it
keeps its own colours, also when the row is disabled, so your own SVG belongs
in [`icon`](icon.md#custom-svg-icons)); `disabled(bool)`; and
`accessibility_label`, which a sub-item takes too, with `disabled`. An item, a
sub-item and a category also take
`selected_icon`, the glyph shown while the row is selected, which Fluent
draws filled; `count(usize)`, a count at the end of the row; and `with_id`.
A sub-item has no place for an icon, as in Fluent: `icon` on it draws nothing.

Their readers `is_disabled()`, `id()` and `value()`, and `selection()`,
`is_open(value)` and `is_collapsed()` on the nav, give back what the builders
set. `Nav` is `Styled`.

## Keyboard and accessibility

The nav is `Role::Navigation`, named by its `accessibility_label`. Every row
is a Base `Button`, `Role::Button`, named by its label and its count ("Inbox,
3"), or by its `accessibility_label`. An item and a sub-item say whether they
are selected; a category says whether it is open and nothing of selection;
an action says neither. A disabled row says so.

A `Hamburger` is a Base `Button` named "Navigation" or by its tooltip,
saying `aria_expanded` when it is told. An app item with a click handler is
a Base `Button` named by its label and says nothing of selection; a static
one is not a button and not a tab stop. A row's buttons are Base `Button`s
named by their labels; a toggle says whether it is pressed, and a menu's
button whether its menu is open. A row focused by the keyboard is kept in
view when the nav is given the scroller's handle with `reveal_focused`.

Every row is a tab stop: Tab visits them in order, passing over the
sub-items of a closed category and a disabled row. A row's buttons are tab
stops after the row's own, in the order they are drawn, hidden or not:
focus on one shows them all. Enter and Space select
the focused destination, open or close the focused category, or run the
focused action. Keyboard focus draws a ring inside the row; a click focuses
it without the ring. A click on a row does not reach a clickable element the
nav is inside, and a nav with no handlers does nothing when clicked.

## High Contrast on rows

On a highlighted item, the label, glyphs, chevron, action buttons and inset
focus stroke follow the highlight foreground. The selection bar is outside the
item and keeps its own colour.

## Differences from Fluent UI React

Fluent's `selectedValue`, `openCategories`, `onNavItemSelect` and
`onNavCategoryItemToggle` are `selected_value`, `open_categories`,
`on_select` and `on_open_categories_change`; the uncontrolled
`defaultSelectedValue` and `defaultOpenCategories` are not built.
`NavAction` has no Fluent part: Fluent's nav takes any children, and an
application puts a button there.

A `Nav` is what Fluent's stories build from an inline `NavDrawer` and its
`NavDrawerBody`, `NavDrawerHeader` and `NavDrawerFooter`; they are not
separate parts here, and the header and footer are `header` and
`footer_entry`. `AppItem` and `AppItemStatic` are one `NavAppItem`, static
when it has no click handler. `SplitNavItem` is not a row of its own: its
buttons are `action`, `menu` and `toggle` on an item or a sub-item, and the
menu is given as a `MenuList` rather than built around the button. Fluent's
split row puts its buttons in the row's tab order and lets a press on the
row's background light it; both are kept. For a nav that slides over the
content, put it in a `Drawer`. An icon made with
`bundleIcon(Filled, Regular)` is `icon` and `selected_icon`.

A selected sub-item shows its bar, in line with the bars of the other rows.
Fluent's group of sub-items clips it, which leaves only the heavier label. In
High Contrast a selected row's bar keeps its own colour under the pointer and
while pressed, since it is outside the highlighted row.

The footer is padded at the sides as the body is. Fluent's stylesheet means
to pad it but writes five lengths, which a browser drops, so its rows run from
edge to edge and a selected one's bar is hidden.

At rest in High Contrast the selected glyph uses the ordinary row foreground.
The filled shape and selection bar identify it even in an icon-only rail.
The React reference uses a black selected glyph on a black surface.
