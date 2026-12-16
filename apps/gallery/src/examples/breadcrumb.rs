//! The Breadcrumb page's examples.

use gpui_fluent_ui::component::layout::{Space, stack};
use gpui_fluent_ui::component::{Breadcrumb, BreadcrumbItem, Button, Sizable as _, Text};
use gpui_fluent_ui::{App, Entity, IntoElement, ParentElement, SharedString, Styled as _, Window};

pub const SOURCE: &str = include_str!("breadcrumb.rs");

/// Keep folders in order from the root to the current folder.
const PATH: [&str; 6] = [
    "Allotment",
    "2025",
    "Beds",
    "North bed",
    "Planting",
    "Spring",
];

/// Trim the path at the selected folder and mark it as current.
fn trail(id: &'static str, path: Entity<Vec<&'static str>>, cx: &App) -> Breadcrumb {
    let shown = path.read(cx).clone();
    let last = shown.len() - 1;
    Breadcrumb::new(id)
        .accessibility_label("Folders")
        .items(shown.into_iter().enumerate().map(|(index, folder)| {
            BreadcrumbItem::new(format!("folder-{index}"), folder).current(index == last)
        }))
        .on_select(move |chosen: &SharedString, _, cx| {
            let Some(at) = chosen
                .strip_prefix("folder-")
                .and_then(|index| index.parse::<usize>().ok())
            else {
                return;
            };
            path.update(cx, |path, cx| {
                path.truncate(at + 1);
                cx.notify();
            })
        })
}

/// Choose an earlier folder to go up, or use the button to go one level deeper.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let path = window.use_keyed_state("breadcrumb-example/path", cx, |_, _| PATH[..4].to_vec());
    let open = *path.read(cx).last().expect("a folder is open");
    let deeper = path.clone();
    stack(Space::S)
        .items_start()
        .child(trail("breadcrumb-example/trail", path, cx))
        .child(Text::new(format!("Showing the files in {open}")).secondary())
        .child(
            Button::new("breadcrumb-example/deeper")
                .small()
                .label("Open a folder inside")
                .disabled(*deeper.read(cx) == PATH)
                .on_click(move |_, _, cx| {
                    deeper.update(cx, |path, cx| {
                        if path.len() < PATH.len() {
                            path.push(PATH[path.len()]);
                            cx.notify();
                        }
                    })
                }),
        )
}

/// Limit the visible path to move intermediate folders into the overflow menu.
pub fn overflow(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let path = window.use_keyed_state("breadcrumb-example/long-path", cx, |_, _| PATH.to_vec());
    let open = *path.read(cx).last().expect("a folder is open");
    stack(Space::S)
        .items_start()
        .child(trail("breadcrumb-example/long", path, cx).max_displayed_items(4))
        .child(Text::new(format!("Showing the files in {open}")).secondary())
}

/// Compare the same path at small, medium and large sizes.
pub fn sizes() -> impl IntoElement {
    let crumbs = |id: &'static str| {
        Breadcrumb::new(id).accessibility_label("Profile").items([
            BreadcrumbItem::new("home", "Home"),
            BreadcrumbItem::new("people", "People"),
            BreadcrumbItem::new("nora", "Nora Wrenwick").current(true),
        ])
    };
    stack(Space::S)
        .items_start()
        .child(crumbs("breadcrumb-example/small").small())
        .child(crumbs("breadcrumb-example/medium"))
        .child(crumbs("breadcrumb-example/large").large())
}
