//! The TabList page's examples.

use gpui_fluent_ui::Styled as _;
use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::component::layout::{Space, row, stack};
use gpui_fluent_ui::component::{Sizable as _, Tab, TabList, TabListAppearance, Text};
use gpui_fluent_ui::{App, Entity, IntoElement, ParentElement, SharedString, Window};

pub const SOURCE: &str = include_str!("tablist.rs");

/// Write each selected tab value back to the list's state.
fn tabs(
    id: &'static str,
    tabs: impl IntoIterator<Item = Tab>,
    selected: &Entity<SharedString>,
    cx: &App,
) -> TabList {
    let chosen = selected.clone();
    TabList::new(id)
        .tabs(tabs)
        .selected_value(selected.read(cx).clone())
        .on_select(move |value: &SharedString, _, cx| {
            let value = value.clone();
            chosen.update(cx, |chosen, cx| {
                *chosen = value;
                cx.notify();
            })
        })
}

/// Use the selected tab value to choose which panel to display.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let selected = window.use_keyed_state("tablist-example/selected", cx, |_, _| {
        SharedString::from("tasks")
    });
    let panel = match selected.read(cx).as_ref() {
        "tasks" => "12 tasks, 3 of them due this week.",
        "files" => "4 files, the newest added yesterday.",
        _ => "Ana, Ben and Chen can edit; everyone else can read.",
    };
    stack(Space::S)
        .items_start()
        .child(tabs(
            "tablist-example/tabs",
            [
                Tab::new("tasks").label("Tasks"),
                Tab::new("files").label("Files"),
                Tab::new("people").label("People"),
            ],
            &selected,
            cx,
        ))
        .child(Text::new(panel))
}

/// Add a leading icon to each tab while keeping its text label.
pub fn icons(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let selected = window.use_keyed_state("tablist-example/icon", cx, |_, _| {
        SharedString::from("tasks")
    });
    tabs(
        "tablist-example/icon-tabs",
        [
            Tab::new("tasks").label("Tasks").icon(IconName::TaskListLtr),
            Tab::new("calendar")
                .label("Calendar")
                .icon(IconName::CalendarLtr),
            Tab::new("people").label("People").icon(IconName::Person),
        ],
        &selected,
        cx,
    )
}

/// Use the subtle appearance for a quieter tab strip.
pub fn subtle(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let selected = window.use_keyed_state("tablist-example/subtle", cx, |_, _| {
        SharedString::from("day")
    });
    tabs(
        "tablist-example/subtle-tabs",
        [
            Tab::new("day").label("Day"),
            Tab::new("week").label("Week"),
            Tab::new("month").label("Month"),
        ],
        &selected,
        cx,
    )
    .with_appearance(TabListAppearance::Subtle)
}

/// Stack settings tabs vertically with `vertical`.
pub fn vertical(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let selected = window.use_keyed_state("tablist-example/vertical", cx, |_, _| {
        SharedString::from("general")
    });
    tabs(
        "tablist-example/vertical-tabs",
        [
            Tab::new("general").label("General"),
            Tab::new("privacy").label("Privacy"),
            Tab::new("billing").label("Billing"),
        ],
        &selected,
        cx,
    )
    .vertical()
}

/// Give each tab list its own selection when comparing sizes.
pub fn sizes(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let list = |key: &'static str, window: &mut Window, cx: &mut App| {
        let selected = window.use_keyed_state((key, 0usize), cx, |_, _| SharedString::from("one"));
        tabs(
            key,
            [
                Tab::new("one").label("First"),
                Tab::new("two").label("Second"),
            ],
            &selected,
            cx,
        )
    };
    row(Space::S)
        .flex_wrap()
        .child(list("tablist-example/small", window, cx).small())
        .child(list("tablist-example/medium", window, cx))
        .child(list("tablist-example/large", window, cx).large())
}

/// Show how many things a view holds with `count`.
pub fn counts(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let selected = window.use_keyed_state("tablist-example/count", cx, |_, _| {
        SharedString::from("message")
    });
    tabs(
        "tablist-example/count-tabs",
        [
            Tab::new("message").label("Message"),
            Tab::new("attachments").label("Attachments").count(2),
            Tab::new("problems").label("Problems").count(14),
        ],
        &selected,
        cx,
    )
}

/// Disable an unavailable tab to keep its position in the list.
pub fn disabled(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let selected = window.use_keyed_state("tablist-example/disabled", cx, |_, _| {
        SharedString::from("draft")
    });
    tabs(
        "tablist-example/disabled-tabs",
        [
            Tab::new("draft").label("Draft"),
            Tab::new("review").label("In review"),
            Tab::new("published").label("Published").disabled(true),
        ],
        &selected,
        cx,
    )
}
