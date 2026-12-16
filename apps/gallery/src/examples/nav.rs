//! The Nav page's examples.

use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::component::layout::{Space, row, stack};
use gpui_fluent_ui::component::{
    Button, Hamburger, Menu, MenuItem, Nav, NavCategory, NavDivider, NavItem, NavSectionHeader,
    NavSubItem, Overflow, OverflowItem, Text, TextRole,
};
use gpui_fluent_ui::{
    App, ElementId, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Role,
    ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _,
};

use crate::layout::{OVERFLOW_WIDTH, PANEL_WIDTH, STAGE_LEAST_HEIGHT, TALL_STAGE_HEIGHT};

pub const SOURCE: &str = include_str!("nav.rs");

/// Store expansion and selection independently of the collapsed state.
struct Place {
    page: SharedString,
    open: Vec<SharedString>,
    collapsed: bool,
}

/// Map stable navigation values to display titles.
fn title(page: &str) -> &'static str {
    match page {
        "calendar" => "Calendar",
        "beds" => "Raised beds",
        "glasshouse" => "Glasshouse",
        "settings" => "Settings",
        _ => "Home",
    }
}

/// Keep the selection and expanded categories when navigation collapses.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let place: Entity<Place> = window.use_keyed_state("nav-example/place", cx, |_, _| Place {
        page: "home".into(),
        open: vec!["boards".into()],
        collapsed: false,
    });
    let (page, open, collapsed) = {
        let place = place.read(cx);
        (place.page.clone(), place.open.clone(), place.collapsed)
    };
    let (select, categories, fold) = (place.clone(), place.clone(), place.clone());
    let nav = Nav::new("nav-example/nav")
        .accessibility_label("Garden club")
        .collapsed(collapsed)
        .header(
            Hamburger::new("nav-example/hamburger")
                .tooltip(if collapsed {
                    "Open navigation"
                } else {
                    "Close navigation"
                })
                .expanded(!collapsed)
                .on_click(move |_, _, cx| {
                    fold.update(cx, |place, cx| {
                        place.collapsed = !place.collapsed;
                        cx.notify();
                    })
                }),
        )
        .selected_value(page.clone())
        .open_categories(open)
        .on_select(move |value, _, cx| {
            let value = value.clone();
            select.update(cx, |place, cx| {
                place.page = value;
                cx.notify();
            })
        })
        .on_open_categories_change(move |open, _, cx| {
            let open = open.to_vec();
            categories.update(cx, |place, cx| {
                place.open = open;
                cx.notify();
            })
        })
        .entry(
            NavItem::new("home", "Home")
                .icon(IconName::Home)
                .selected_icon(IconName::HomeFilled),
        )
        .entry(
            NavItem::new("calendar", "Calendar")
                .icon(IconName::CalendarLtr)
                .selected_icon(IconName::CalendarLtrFilled)
                .count(3),
        )
        .entry(NavDivider::new())
        .entry(NavSectionHeader::new("Work"))
        .entry(
            NavCategory::new("boards", "Boards")
                .icon(IconName::Board)
                .item(NavSubItem::new("beds", "Raised beds"))
                .item(NavSubItem::new("glasshouse", "Glasshouse")),
        )
        .entry(
            NavItem::new("settings", "Settings")
                .icon(IconName::Settings)
                .selected_icon(IconName::SettingsFilled),
        );
    row(Space::L)
        .items_start()
        .h(TALL_STAGE_HEIGHT)
        .child(nav.when(!collapsed, |nav| nav.w(PANEL_WIDTH)))
        .child(
            stack(Space::Xs)
                .child(Text::new("Showing").secondary())
                .child(Text::new(title(&page)).with_role(TextRole::Subtitle2)),
        )
}

/// Reveal a programmatic selection without taking focus from the button.
pub fn reveal(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let scroll = window.use_keyed_state("chapter-scroll", cx, |_, _| ScrollHandle::new());
    let chapter = window.use_keyed_state("chapter", cx, |_, _| 1usize);
    let scroll = scroll.read(cx);
    let current = *chapter.read(cx);
    let jump = chapter.clone();
    stack(Space::S)
        .items_start()
        .child(
            Button::new("jump")
                .label(if current == 10 {
                    "First chapter"
                } else {
                    "Last chapter"
                })
                .on_click(move |_, _, cx| {
                    jump.update(cx, |value, cx| {
                        *value = if current == 10 { 1 } else { 10 };
                        cx.notify();
                    });
                }),
        )
        .child(
            div()
                .id("chapters")
                .w(PANEL_WIDTH)
                .max_w_full()
                .h(STAGE_LEAST_HEIGHT)
                .overflow_y_scroll()
                .track_scroll(scroll)
                .child(
                    Nav::new("contents")
                        .accessibility_label("Chapters")
                        .reveal_focused(scroll)
                        .reveal_selected(scroll)
                        .selected_value(current.to_string())
                        .entries(
                            (1..=10).map(|i| NavItem::new(i.to_string(), format!("Chapter {i}"))),
                        )
                        .on_select(move |value, _, cx| {
                            if let Ok(number) = value.parse() {
                                chapter.update(cx, |value, cx| {
                                    *value = number;
                                    cx.notify();
                                });
                            }
                        }),
                ),
        )
}

const SECTIONS: [&str; 7] = [
    "Overview", "Calendar", "Projects", "People", "Messages", "Reports", "Settings",
];

/// Share history between visible destinations and the overflow menu.
fn visit(history: &Entity<Vec<&'static str>>, page: &'static str, cx: &mut App) {
    history.update(cx, |pages, cx| {
        if pages.last() != Some(&page) {
            pages.push(page);
            cx.notify();
        }
    });
}

/// Keep Back and the active destination visible as the window narrows.
pub fn top(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let history = window.use_keyed_state("top-history", cx, |_, _| vec![SECTIONS[0]]);
    let pages = history.read(cx);
    let current = *pages.last().unwrap();
    let back = history.clone();
    let mut bar = Overflow::new("top-navigation")
        .role(Role::Navigation)
        .accessibility_label("Workspace history")
        .item(
            OverflowItem::new(
                "back",
                Button::new("go-back")
                    .subtle()
                    .icon(IconName::ArrowLeft)
                    .accessibility_label("Back")
                    .disabled_focusable(pages.len() == 1)
                    .on_click(move |_, _, cx| {
                        back.update(cx, |pages, cx| {
                            if pages.len() > 1 {
                                pages.pop();
                                cx.notify();
                            }
                        })
                    }),
            )
            .pinned(true),
        );
    for page in SECTIONS {
        let history = history.clone();
        let button = Button::new(SharedString::from(format!("destination/{page}")))
            .subtle()
            .label(page)
            .selected(current == page)
            .on_click(move |_, _, cx| visit(&history, page, cx));
        bar = bar.item(OverflowItem::new(page, button).pinned(current == page));
    }
    let bar = bar.menu(move |hidden| {
        let items = SECTIONS
            .into_iter()
            .filter(|page| hidden.contains(&ElementId::from(*page)))
            .map(|page| {
                let history = history.clone();
                MenuItem::new(page, page).on_click(move |_, _, cx| visit(&history, page, cx))
            });
        Menu::new("more-pages")
            .trigger(
                Button::new("more-destinations")
                    .subtle()
                    .icon(IconName::MoreHorizontal)
                    .accessibility_label("More pages"),
            )
            .entries(items)
            .into_any_element()
    });
    stack(Space::S)
        .w_full()
        .child(bar.w_full().max_w(OVERFLOW_WIDTH))
        .child(Text::new(current).with_role(TextRole::Subtitle2))
}
