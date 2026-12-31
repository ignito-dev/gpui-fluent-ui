# TabList

A tab list is a row or column of tabs, one of them selected, that switches
between views of the same place, such as the sections of a settings page.
For moving between the places of an application, use a `Nav`; for a
hierarchy, a `Breadcrumb`.

![Horizontal transparent tabs at each size, selected and not, with icons](images/tablist.png)

## Usage

The selection is the application's: the list shows `selected_value` and
calls `on_select` with the value of the tab the user chose. It does not
change its selection itself.

```rust
use gpui_fluent_ui::{
    component::{Tab, TabList},
    *,
};

struct Settings {
    view: SharedString,
}

impl Render for Settings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        TabList::new("settings-tabs")
            .selected_value(self.view.clone())
            .on_select(cx.listener(|this, value: &SharedString, _, cx| {
                this.view = value.clone();
                cx.notify();
            }))
            .tab(Tab::new("general").label("General"))
            .tab(Tab::new("notifications").label("Notifications"))
            .tab(Tab::new("privacy").label("Privacy"))
    }
}
```

The view under the list is the application's too: render the one the
selected value names.

## Variants

On `TabList`:

| What | Builder | Values |
| --- | --- | --- |
| Appearance | `with_appearance(TabListAppearance)` | `Transparent` (default): no surface, an underline under the selected tab. `Subtle`: as transparent, with a neutral surface under a hovered tab. `SubtleCircular`: pills with a stroke, the selected one tinted with the brand. `FilledCircular`: filled pills, the selected one in the brand colour. The circular ones draw no underline |
| Size | `small()`, `medium()`, `large()` (`Sizable`) | Horizontal tabs 32px, 44px (default) and 54px tall |
| Direction | `axis(Axis)`, or `vertical()` | Horizontal by default. Vertical runs the tabs top to bottom, each as wide as the widest, with the indicator at their start edge |
| Disabled | `disabled(bool)` | Disables every tab, and the list cannot be tabbed into |
| Selection | `selected_value(impl Into<SharedString>)` | The value of the selected tab |
| Select | `on_select(impl Fn(&SharedString, &mut Window, &mut App) + 'static)` | Called with the value of the tab the user chose. Choosing the selected tab again reports it again |
| Tabs | `tab(Tab)`, `tabs(impl IntoIterator<Item = Tab>)` | Added at the end |

On `Tab::new(value)`, where `value` is what the list reports and is
selected by, and the tab's element id:

| What | Builder | Values |
| --- | --- | --- |
| Label | `label(impl Into<SharedString>)` | |
| Icon | `icon(impl Into<Icon>)`, `selected_icon(impl Into<Icon>)` | The glyph before the label, and the one a selected tab shows in its place, usually the filled form. Without a label the tab is icon-only |
| Count | `count(usize)` | A number in a badge after the label, such as the warnings in a view. Zero shows as "0"; leave it unset to show none. It is the badge `NavItem::count` draws |
| Disabled | `disabled(bool)` | |
| Name | `accessibility_label(impl Into<SharedString>)` | Required for an icon-only tab |

The readers `appearance()`, `is_vertical()`, `is_disabled()` and
`selection()` on the list, and `is_disabled()` and `value()` on a tab, give
back what the builders set. `TabList` is `Styled`. Selecting a tab does not
move its neighbours. The indicator slides to a newly selected tab, and under
reduced motion moves at once. Under a right-to-left layout direction,
horizontal tabs run right to left, a tab's icon moves to the right of its
label, and a vertical list's indicator moves to the right edge.

## Overflow

A list given less room than its tabs need can hide the ones that do not
fit behind a "more" tab at its end, whose menu holds them: Fluent's
WithOverflow story, built in.

```rust
use gpui_fluent_ui::{
    component::{Tab, TabList},
    *,
};

struct Calendar {
    view: SharedString,
}

const VIEWS: [(&str, &str); 6] = [
    ("day", "Day"),
    ("work-week", "Work week"),
    ("week", "Week"),
    ("month", "Month"),
    ("agenda", "Agenda"),
    ("search", "Search"),
];

impl Render for Calendar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        TabList::new("calendar-views")
            .overflow(true)
            .selected_value(self.view.clone())
            .on_select(cx.listener(|this, value: &SharedString, _, cx| {
                this.view = value.clone();
                cx.notify();
            }))
            .tabs(VIEWS.map(|(value, label)| Tab::new(value).label(label)))
            .w(px(320.))
    }
}
```

| What | Builder | Values |
| --- | --- | --- |
| Overflow | `overflow(bool)`, reader `has_overflow()` | Off by default: the tabs run on past the list's end |
| The "more" tab's name | `overflow_label(impl Fn(usize) -> SharedString + 'static)` | Called with the number of hidden tabs; "3 more tabs" unless set |
| The "more" tab's menu, held | `overflow_menu_open(bool)`, reader `is_overflow_menu_open()`, and `on_overflow_menu_open_change(impl Fn(&bool, &mut Window, &mut App) + 'static)` | Unless held, the menu opens on a click or a key on the "more" tab and keeps its own state. Held, the application owns it and changes it when asked; choosing a hidden tab asks to close it. It shows only while a tab is hidden |

The list is as long as its parent lets it be: give it a width, or a height
when vertical, or let a flex parent size it. Which tabs go is Fluent's
overflow manager's rule: tabs leave from the end, the selected tab is the
last to go so that it stays in view, two tabs always stay, and the "more"
tab takes the room of the tabs it holds. It decides again whenever the
list's length changes. The "more" tab is a 32px transparent button with
Fluent's ⋯ glyph, centred across the list, and its menu lists the hidden
tabs, each with its glyph and label; choosing one calls `on_select` with
its value, and with the selection moved the list decides again, so the
chosen tab comes into view.

`tablist::part::MORE` is the "more" tab's element id, and
`tablist::part::menu_item(value)` that of the menu item for the hidden tab
`value`.

## Keyboard and accessibility

Base's `Tabs` and `Tab` own the keyboard and the roles. The list is
`Role::TabList` and each tab `Role::Tab`, named by its label or its
`accessibility_label`; the selected tab says it is selected, and a disabled
tab says so.

A count is part of the name: "Problems, 3". An `accessibility_label` is used
as it is, so write the count into it, with its unit: "Problems, 3 warnings".
In the overflow menu a hidden tab's count stands at the end of its item and
is part of the item's name too. A given `accessibility_label` names the item
as well. An icon-only tab's item shows that name as its text, and no count
where the name already holds the number.

```rust,ignore
TabList::new("views")
    .tab(Tab::new("message").label("Message"))
    .tab(Tab::new("problems").label("Problems").count(3))
```

The list is one tab stop, entered on the selected tab. Moving focus does not
choose a tab.

| Key | Does |
| --- | --- |
| Left, Right | Move focus between the enabled tabs, round the ends; in a right-to-left layout, Left moves toward the next tab (to the visual left) and Right toward the previous. Up and Down in a vertical list |
| Home, End | Go to the first and the last tab |
| Enter, Space | Choose the focused tab |
| Enter, Space, Down on the "more" tab | Open its menu, in either direction, as Fluent's menu trigger does. Up and Down then move through the hidden tabs, Enter chooses one, and Escape closes the menu and gives the focus back to the "more" tab |

In an overflowing list the arrow keys move through the tabs shown and then
the "more" tab; a hidden tab is not rendered as a tab, so they never reach
it. The "more" tab is a `Role::Tab`, last in the set, named by
`overflow_label`, and says whether its menu is open; the tabs shown give
their places among themselves and it. A hidden tab has no node.

Keyboard focus draws a focus ring; a click focuses a tab without it. A click
on a tab does not reach a clickable element the list is inside.

## High Contrast on rows

A tab on the highlight fill uses its foreground for the glyph and the hover
or selection underline.

## Differences from Fluent UI React

Fluent's `selectedValue` and `onTabSelect` are `selected_value` and
`on_select`, and its uncontrolled `defaultSelectedValue` is not built: the
selection is always the application's. `vertical` is `vertical()` or
`axis`.

Fluent's overflow is composed by the application: an `Overflow` around the
list, an `OverflowItem` around each tab, and a menu built from
`useOverflowMenu`. Here it is `overflow(true)`, with the story's rules
built in: the selected tab outranks the rest and two always stay. A tab
cannot be given a priority of its own. The menu's `open` and `onOpenChange`,
which the application has on the `Menu` it builds, are
`overflow_menu_open` and `on_overflow_menu_open_change` on the list.
