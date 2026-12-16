//! The Iconography page as a reader uses it: search the full set by name,
//! choose an icon with the pointer or the keyboard, copy its code, and find
//! the bundled icons on their own tab.
//!
//! Every test mounts the real gallery window on the page and drives it only
//! through its controls.
//!
//! ```text
//! cargo test -p fluent-gallery --test icon_browser
//! ```

use fluent_gallery::brand::Brand;
use fluent_gallery::pages::foundations::icons::{COPY, COUNT};
use fluent_gallery::pages::{self, Page};
use fluent_gallery::shell::Gallery;
use fluent_gallery::specimen::PAGE_REGION;
use gpui_fluent_ui::assets::{FluentIcon, IconName, IconSize, IconStyle};
use gpui_fluent_ui::base::Root;
use gpui_fluent_ui::test::{TestEventExt as _, TestQueryExt as _, TestWindowExt as _};
use gpui_fluent_ui::{
    AnyWindowHandle, App, AppContext as _, ElementId, Pixels, Point, Role, Size, TestAppContext,
    Window, px, size,
};

/// Large enough for the navigation, the page's controls and some rows.
const VIEWPORT: Size<Pixels> = size(px(1280.), px(800.));

/// The element id of the search box in the page's Name field.
const SEARCH_BOX: &str = "icons/search-box";

fn mount(cx: &mut TestAppContext) -> AnyWindowHandle {
    let page: &'static Page = pages::page("icons").expect("the gallery has the page");
    cx.update(|cx| {
        gpui_fluent_ui::init(cx).expect("the bundled font registers");
        cx.set_reduce_motion(true);
    });
    let window: AnyWindowHandle = cx
        .open_window(VIEWPORT, move |window, cx| {
            let gallery = cx.new(|cx| Gallery::new(page, Brand::default(), window, cx));
            Root::new(gallery, window, cx)
        })
        .into();
    settle(cx, window);
    window
}

fn on<R>(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    f: impl FnOnce(&mut Window, &mut App) -> R,
) -> R {
    cx.update_window(window, |_, window, cx| f(window, cx))
        .expect("the gallery's window is open")
}

fn settle(cx: &mut TestAppContext, window: AnyWindowHandle) {
    cx.run_until_parked();
    on(cx, window, |window, cx| window.render_frame(cx));
}

fn click(cx: &mut TestAppContext, window: AnyWindowHandle, id: impl Into<ElementId>) {
    on(cx, window, |window, cx| {
        window.click(id, cx);
        window.pointer_move(Point::default(), None, cx);
    });
    settle(cx, window);
}

fn press(cx: &mut TestAppContext, window: AnyWindowHandle, key: &str) {
    on(cx, window, |window, cx| window.press(key, cx));
    settle(cx, window);
}

fn count(cx: &mut TestAppContext, window: AnyWindowHandle) -> String {
    on(cx, window, |window, _| {
        window.find(COUNT).value().unwrap_or_default().to_string()
    })
}

/// The icons the page shows for `query` at 20px in the regular style, which
/// is what it opens on.
fn regular_20(query: &str) -> Vec<FluentIcon> {
    FluentIcon::ALL
        .iter()
        .copied()
        .filter(|icon| icon.size() == IconSize::Size20 && icon.style() == IconStyle::Regular)
        .filter(|icon| icon.upstream_path().contains(query))
        .collect()
}

#[gpui_fluent_ui::test]
fn a_search_narrows_the_whole_set_and_enter_copies_the_code(cx: &mut TestAppContext) {
    let window = mount(cx);
    assert_eq!(
        count(cx, window),
        "3,020 of 22,143 icons",
        "the page opens on every 20px regular icon"
    );

    click(cx, window, SEARCH_BOX);
    on(cx, window, |window, cx| window.input("people team", cx));
    settle(cx, window);
    let matching = regular_20("people_team");
    assert!(matching.len() > 2);
    assert_eq!(
        count(cx, window),
        format!("{} of 22,143 icons", matching.len())
    );

    // The grid is one Tab stop; a click chooses an icon and focuses it.
    let first = matching[0].upstream_path();
    click(cx, window, first.clone());
    let (grid_focused, first_selected) = on(cx, window, |window, _| {
        (
            window.find(PAGE_REGION).focused(),
            window.find(first.clone()).selected(),
        )
    });
    assert_eq!(grid_focused, Some(true));
    assert_eq!(first_selected, Some(true));

    press(cx, window, "right");
    let second = matching[1].upstream_path();
    let (first_selected, second_selected) = on(cx, window, |window, _| {
        (
            window.find(first.clone()).selected(),
            window.find(second.clone()).selected(),
        )
    });
    assert_eq!(first_selected, Some(false));
    assert_eq!(second_selected, Some(true));

    press(cx, window, "enter");
    let copied = cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(
        copied,
        Some(format!(
            "Icon::new(FluentIcon::{})",
            matching[1].const_name()
        ))
    );
    let button = on(cx, window, |window, _| {
        window.find(COPY).label().map(str::to_owned)
    });
    assert_eq!(button.as_deref(), Some("Copied"));
}

#[gpui_fluent_ui::test]
fn every_icon_in_view_is_named_for_a_screen_reader(cx: &mut TestAppContext) {
    let window = mount(cx);
    let options = on(cx, window, |window, _| {
        window
            .find_all_by_role(Role::ListBoxOption)
            .into_iter()
            .map(|option| option.label().map(str::to_owned))
            .collect::<Vec<_>>()
    });
    assert!(!options.is_empty(), "the grid's icons are options");
    assert_eq!(options[0].as_deref(), Some("access time, 20 Regular"));
    assert!(options.iter().all(Option::is_some));
}

#[gpui_fluent_ui::test]
fn the_bundled_icons_have_a_tab_of_their_own(cx: &mut TestAppContext) {
    let window = mount(cx);
    let tab = on(cx, window, |window, _| {
        window.find_by_label("Bundled").path().to_vec()
    });
    click(cx, window, tab.last().cloned().expect("the tab has an id"));
    let bundled = IconName::ALL.len();
    assert_eq!(count(cx, window), format!("{bundled} of {bundled} icons"));

    click(cx, window, SEARCH_BOX);
    on(cx, window, |window, cx| window.input("chevron", cx));
    settle(cx, window);
    let shown = count(cx, window);
    assert!(
        shown.ends_with(&format!(" of {bundled} icons"))
            && !shown.starts_with(&bundled.to_string()),
        "{shown}"
    );
}
