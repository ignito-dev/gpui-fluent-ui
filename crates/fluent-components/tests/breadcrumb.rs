//! UI integration tests for [`fluent_components::Breadcrumb`].

mod advanced;
mod common;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use advanced::measured;
use common::{SMALL_WINDOW, bounds_of, mount, on, painted_boxes};
use fluent_assets::IconName;
use fluent_components::{
    Breadcrumb, BreadcrumbFocusMode, BreadcrumbItem, Button, FluentSize, Sizable as _,
    breadcrumb::{MAX_NAME_LENGTH, is_truncatable, part, truncate_long_name},
    menu, tooltip,
};
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::test::{TestEventExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, FocusHandle, InteractiveElement as _, IntoElement as _, ParentElement as _,
    Role, SharedString, StatefulInteractiveElement as _, Styled as _, TestAppContext, Window,
    canvas, div, px,
};

/// Every value the breadcrumb's `on_select` was called with.
type Selected = Rc<RefCell<Vec<String>>>;

/// Mounts a button, `"before"`, and a breadcrumb, `"path"`, named "File
/// path", of the items `items` makes, calling `configure` on it.
fn mount_breadcrumb(
    cx: &mut TestAppContext,
    items: impl Fn() -> Vec<BreadcrumbItem> + 'static,
    configure: impl Fn(Breadcrumb) -> Breadcrumb + 'static,
) -> (AnyWindowHandle, Selected) {
    let selected: Selected = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let selected = selected.clone();
        move |_, _| {
            let selected = selected.clone();
            let breadcrumb = Breadcrumb::new("path")
                .accessibility_label("File path")
                .items(items())
                .on_select(move |value: &SharedString, _: &mut Window, _| {
                    selected.borrow_mut().push(value.to_string());
                });
            vec![
                Button::new("before").label("Before").into_any_element(),
                configure(breadcrumb).into_any_element(),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    (window, selected)
}

/// The reference's path, with a bundled glyph in place of its Folder: Files,
/// then Reports.
fn two() -> Vec<BreadcrumbItem> {
    vec![
        BreadcrumbItem::new("files", "Files").icon(IconName::Settings),
        BreadcrumbItem::new("reports", "Reports").current(true),
    ]
}

/// Home, Files, Reports and 2026, the last the current page.
fn four() -> Vec<BreadcrumbItem> {
    vec![
        BreadcrumbItem::new("home", "Home"),
        BreadcrumbItem::new("files", "Files"),
        BreadcrumbItem::new("reports", "Reports"),
        BreadcrumbItem::new("year", "2026").current(true),
    ]
}

fn press(cx: &mut TestAppContext, window: AnyWindowHandle, key: &str) {
    on(cx, window, |window, cx| window.press(key, cx));
    cx.run_until_parked();
}

/// The value of the item with focus, of `candidates`.
fn focused(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    candidates: &[&'static str],
) -> Option<&'static str> {
    on(cx, window, |window, _| {
        candidates.iter().copied().find(|id| {
            window
                .try_find(*id)
                .is_some_and(|element| element.focused() == Some(true))
        })
    })
}

#[gpui_kit::test]
fn the_parts_have_the_roles_of_fluents(cx: &mut TestAppContext) {
    let (window, _) = mount_breadcrumb(cx, two, |breadcrumb| breadcrumb);
    on(cx, window, |window, _| {
        let path = window.find("path");
        assert_eq!(path.role(), Some(Role::Navigation));
        assert_eq!(path.label(), Some("File path"));
        assert_eq!(window.find(part::LIST).role(), Some(Role::List));
        let files = window.find("files");
        assert_eq!(files.role(), Some(Role::Link));
        assert_eq!(files.label(), Some("Files"));
        let reports = window.find("reports");
        assert_eq!(reports.role(), Some(Role::Button));
        assert_eq!(reports.label(), Some("Reports"));
    });
}

#[gpui_kit::test]
fn activating_an_ancestor_selects_it_and_the_current_page_does_nothing(cx: &mut TestAppContext) {
    let (window, selected) = mount_breadcrumb(cx, two, |breadcrumb| breadcrumb);
    on(cx, window, |window, cx| window.click("files", cx));
    cx.run_until_parked();
    on(cx, window, |window, cx| window.click("reports", cx));
    cx.run_until_parked();
    assert_eq!(*selected.borrow(), ["files"]);

    // Enter and Space on a focused ancestor, as on Fluent's link-styled
    // button.
    press(cx, window, "tab");
    press(cx, window, "tab");
    assert_eq!(focused(cx, window, &["files"]), Some("files"));
    press(cx, window, "enter");
    press(cx, window, "space");
    assert_eq!(*selected.borrow(), ["files", "files", "files"]);
}

#[gpui_kit::test]
fn a_disabled_item_is_not_activated_or_a_tab_stop(cx: &mut TestAppContext) {
    let (window, selected) = mount_breadcrumb(
        cx,
        || {
            vec![
                BreadcrumbItem::new("home", "Home"),
                BreadcrumbItem::new("files", "Files").disabled(true),
                BreadcrumbItem::new("reports", "Reports").current(true),
            ]
        },
        |breadcrumb| breadcrumb,
    );
    on(cx, window, |window, cx| {
        assert_eq!(window.find("files").disabled(), Some(true));
        window.click("files", cx);
    });
    cx.run_until_parked();
    assert!(selected.borrow().is_empty());

    let items = ["before", "home", "files", "reports"];
    press(cx, window, "tab");
    assert_eq!(focused(cx, window, &items), Some("before"));
    press(cx, window, "tab");
    assert_eq!(focused(cx, window, &items), Some("home"));
    press(cx, window, "tab");
    assert_eq!(focused(cx, window, &items), Some("reports"));
}

/// In tab mode every item is a tab stop and the arrow keys do nothing.
#[gpui_kit::test]
fn in_tab_mode_tab_visits_every_item(cx: &mut TestAppContext) {
    let (window, _) = mount_breadcrumb(cx, four, |breadcrumb| breadcrumb);
    let items = ["before", "home", "files", "reports", "year"];
    press(cx, window, "tab");
    for expected in ["home", "files", "reports", "year", "before"] {
        press(cx, window, "tab");
        assert_eq!(focused(cx, window, &items), Some(expected));
    }
    press(cx, window, "tab");
    press(cx, window, "right");
    assert_eq!(focused(cx, window, &items), Some("home"));
}

/// In arrow mode the breadcrumb is one tab stop. Left and Right move
/// through it, wrapping at either end, Home and End go to the ends, and Tab
/// comes back to the item the keyboard left.
#[gpui_kit::test]
fn in_arrow_mode_the_arrow_keys_move_and_tab_remembers(cx: &mut TestAppContext) {
    let (window, _) = mount_breadcrumb(cx, four, |breadcrumb| {
        breadcrumb.with_focus_mode(BreadcrumbFocusMode::Arrow)
    });
    let items = ["before", "home", "files", "reports", "year"];
    press(cx, window, "tab");
    press(cx, window, "tab");
    assert_eq!(focused(cx, window, &items), Some("home"));
    // One stop: the next Tab leaves the breadcrumb.
    press(cx, window, "tab");
    assert_eq!(focused(cx, window, &items), Some("before"));
    press(cx, window, "tab");
    assert_eq!(focused(cx, window, &items), Some("home"));

    press(cx, window, "right");
    assert_eq!(focused(cx, window, &items), Some("files"));
    press(cx, window, "left");
    press(cx, window, "left");
    assert_eq!(focused(cx, window, &items), Some("year"));
    press(cx, window, "right");
    assert_eq!(focused(cx, window, &items), Some("home"));
    press(cx, window, "end");
    assert_eq!(focused(cx, window, &items), Some("year"));
    press(cx, window, "home");
    press(cx, window, "right");
    press(cx, window, "right");
    assert_eq!(focused(cx, window, &items), Some("reports"));

    // Out and back in: the breadcrumb's stop is where the keyboard left it.
    press(cx, window, "tab");
    assert_eq!(focused(cx, window, &items), Some("before"));
    press(cx, window, "tab");
    assert_eq!(focused(cx, window, &items), Some("reports"));
}

/// Past the most items it shows, the breadcrumb collapses the ones after
/// the first into a menu, as Fluent's `partitionBreadcrumbItems` does, and
/// a collapsed item selected there is selected as one in the row is.
#[gpui_kit::test]
fn a_long_path_collapses_into_a_menu(cx: &mut TestAppContext) {
    let (window, selected) =
        mount_breadcrumb(cx, four, |breadcrumb| breadcrumb.max_displayed_items(3));
    on(cx, window, |window, cx| {
        assert!(window.try_find("home").is_some());
        assert!(window.try_find("files").is_none());
        assert!(window.try_find("year").is_some());
        let more = window.find(part::OVERFLOW);
        assert_eq!(more.role(), Some(Role::Button));
        assert_eq!(more.label(), Some("More items"));
        assert_eq!(more.expanded(), Some(false));
        window.click(part::OVERFLOW, cx);
    });
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        assert!(window.try_find(menu::part::SURFACE).is_some());
        assert_eq!(window.find(part::OVERFLOW).expanded(), Some(true));
        // Files is the one item collapsed: four items, three shown, the
        // menu standing in for one of them after the first.
        assert!(window.try_find("reports").is_some());
        window.click("files", cx);
    });
    cx.run_until_parked();
    assert_eq!(*selected.borrow(), ["files"]);
    on(cx, window, |window, _| {
        assert!(window.try_find(menu::part::SURFACE).is_none());
    });
}

/// A collapsed item keeps its glyph in the menu, however it was given.
#[gpui_kit::test]
fn a_collapsed_item_keeps_a_glyph_given_as_a_document(cx: &mut TestAppContext) {
    const DOCUMENT: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20"/>"#;
    let (window, _) = mount_breadcrumb(
        cx,
        || {
            let mut items = four();
            items[1] = BreadcrumbItem::new("files", "Files")
                .icon_svg(DOCUMENT)
                .hover_icon_svg(DOCUMENT);
            items
        },
        |breadcrumb| breadcrumb.max_displayed_items(3),
    );
    on(cx, window, |window, cx| window.click(part::OVERFLOW, cx));
    cx.run_until_parked();
    on(cx, window, |window, _| {
        assert!(window.try_find(menu::part::ICON).is_some(), "no glyph");
    });
}

/// The items, the chevron and the glyph are where the reference has them,
/// at every size.
#[gpui_kit::test]
fn every_size_is_laid_out_as_the_references(cx: &mut TestAppContext) {
    for (size, size_name) in [
        (FluentSize::Small, "small"),
        (FluentSize::Medium, "medium"),
        (FluentSize::Large, "large"),
    ] {
        let window = mount(cx, SMALL_WINDOW, move |_, _| {
            vec![
                Breadcrumb::new("path")
                    .with_size(size)
                    .items(two())
                    .into_any_element(),
            ]
        });
        let case = format!("breadcrumb/{size_name}/tab/ancestor/rest");
        let reference = measured(&case);
        on(cx, window, |window, _| {
            let path = bounds_of(window, "path");
            assert_eq!(path.size.height, reference.size().height, "{case}");
            for (id, name) in [
                ("files", "ancestor"),
                (part::ICON, "icon"),
                (part::DIVIDER, "divider"),
                ("reports", "current"),
            ] {
                let found = bounds_of(window, id);
                let expected = reference.part(name);
                assert_eq!(found.size.height, expected.size.height, "{case} {name}");
                assert_eq!(
                    found.origin.y - path.origin.y,
                    expected.origin.y,
                    "{case} {name}"
                );
            }
            // The ancestor and its glyph are placed by lengths alone. What
            // follows the ancestor's label starts where it ends: the test
            // platform's text is not Inter, so its width is not the
            // reference's, and the reference suite checks it.
            let x_of = |id: &'static str| bounds_of(window, id).origin.x - path.origin.x;
            assert_eq!(x_of("files"), reference.part("ancestor").origin.x, "{case}");
            assert_eq!(x_of(part::ICON), reference.part("icon").origin.x, "{case}");
            let files = bounds_of(window, "files");
            let divider = bounds_of(window, part::DIVIDER);
            assert_eq!(divider.origin.x, files.right(), "{case}");
            assert_eq!(
                bounds_of(window, "reports").origin.x,
                divider.right(),
                "{case}"
            );
            // The glyph and the chevron are exactly the size tier's.
            for (id, name) in [(part::ICON, "icon"), (part::DIVIDER, "divider")] {
                assert_eq!(
                    bounds_of(window, id).size,
                    reference.part(name).size,
                    "{case} {name}"
                );
            }
        });
    }
}

// An item handles its click: the click does not also reach a clickable box
// the breadcrumb is in.
#[gpui_kit::test]
fn a_click_on_an_item_does_not_reach_what_the_breadcrumb_is_in(cx: &mut TestAppContext) {
    let selected: Selected = Rc::default();
    let parent_clicks = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let (selected, parent_clicks) = (selected.clone(), parent_clicks.clone());
        move |_, _| {
            let (selected, parent_clicks) = (selected.clone(), parent_clicks.clone());
            vec![
                div()
                    .id("card")
                    .on_click(move |_, _, _| parent_clicks.set(parent_clicks.get() + 1))
                    .child(
                        Breadcrumb::new("path")
                            .accessibility_label("File path")
                            .items(two())
                            .on_select(move |value, _, _| {
                                selected.borrow_mut().push(value.to_string())
                            }),
                    )
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| window.click("files", cx));

    assert_eq!(*selected.borrow(), ["files"]);
    assert_eq!(parent_clicks.get(), 0);
}

#[test]
fn the_focus_mode_is_a_builder_with_a_reader() {
    let breadcrumb = Breadcrumb::new("path");
    assert_eq!(breadcrumb.focus_mode(), BreadcrumbFocusMode::Tab);
    let breadcrumb = breadcrumb.with_focus_mode(BreadcrumbFocusMode::Arrow);
    assert_eq!(breadcrumb.focus_mode(), BreadcrumbFocusMode::Arrow);
}

// -- Long names ---------------------------------------------------------------

/// Files, then two names past Fluent's 30 characters, the reference's.
fn long() -> Vec<BreadcrumbItem> {
    vec![
        BreadcrumbItem::new("files", "Files"),
        BreadcrumbItem::new("plans", "Quarterly plans for every region"),
        BreadcrumbItem::new("reviews", "Reviews of the annual report draft").current(true),
    ]
}

#[test]
fn a_long_name_is_cut_as_fluents_helper_cuts_it() {
    assert_eq!(MAX_NAME_LENGTH, 30);
    // 32 characters: the first 30 and three full stops.
    assert_eq!(
        truncate_long_name("Quarterly plans for every region", MAX_NAME_LENGTH),
        "Quarterly plans for every regi..."
    );
    // A name of exactly the length, or shorter, is left whole, spaces and
    // all.
    let thirty = "a".repeat(30);
    assert!(!is_truncatable(&thirty, 30));
    assert_eq!(truncate_long_name(&thirty, 30), thirty.as_str());
    assert_eq!(truncate_long_name(" Files ", 30), " Files ");
    // A long one is trimmed before it is cut.
    assert_eq!(truncate_long_name("  abcdef  ", 4), "abcd...");
    // Lengths are UTF-16 code units, as in JavaScript: "é" is one, and an
    // emoji two, which a cut never splits.
    assert!(!is_truncatable("ééé", 3));
    assert!(is_truncatable("a😀", 2));
    assert_eq!(truncate_long_name("ab😀cd", 3), "ab...");
    assert_eq!(truncate_long_name("ab😀cd", 4), "ab😀...");
}

/// A cut item keeps its whole name as its accessible name, and its tooltip
/// holds the whole name: shown when the keyboard focus arrives, never for
/// a name shown whole.
#[gpui_kit::test]
fn a_cut_item_keeps_its_name_and_shows_it_in_a_tooltip(cx: &mut TestAppContext) {
    let (window, _) = mount_breadcrumb(cx, long, |breadcrumb| {
        breadcrumb.max_name_length(MAX_NAME_LENGTH)
    });
    // Only the active window hears where its focus goes.
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, window, |window, _| {
        assert_eq!(
            window.find("plans").label(),
            Some("Quarterly plans for every region")
        );
        assert_eq!(
            window.find("reviews").label(),
            Some("Reviews of the annual report draft")
        );
        assert!(window.try_find(tooltip::part::SURFACE).is_none());
    });
    // Files has no tooltip.
    press(cx, window, "tab");
    press(cx, window, "tab");
    assert_eq!(focused(cx, window, &["files"]), Some("files"));
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(window.try_find(tooltip::part::SURFACE).is_none());
    });
    press(cx, window, "tab");
    assert_eq!(focused(cx, window, &["plans"]), Some("plans"));
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(window.try_find(tooltip::part::SURFACE).is_some());
    });
}

#[gpui_kit::test]
fn a_cut_item_is_narrower_and_its_tooltip_can_be_held_shown(cx: &mut TestAppContext) {
    // Far past the length, so the cut is narrower in any face: the three
    // full stops are wider than the two characters the reference's name
    // loses in the test platform's.
    const LONGER: &str = "Quarterly plans for every region we work in";
    let whole = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Breadcrumb::new("path")
                .item(BreadcrumbItem::new("plans", LONGER))
                .into_any_element(),
        ]
    });
    let whole_width = on(cx, whole, |window, _| bounds_of(window, "plans").size.width);
    let cut = mount(cx, SMALL_WINDOW, |_, _| {
        let mut items = long();
        items[1] = BreadcrumbItem::new("plans", LONGER).tooltip_visible(true);
        // Room above for the tooltip, which flips below where there is
        // none.
        vec![
            div()
                .pt(px(80.))
                .child(
                    Breadcrumb::new("path")
                        .max_name_length(MAX_NAME_LENGTH)
                        .items(items),
                )
                .into_any_element(),
        ]
    });
    on(cx, cut, |window, _| {
        assert!(bounds_of(window, "plans").size.width < whole_width);
        // Held shown, above its item.
        let surface = bounds_of(window, tooltip::part::SURFACE);
        assert!(surface.bottom() <= bounds_of(window, "plans").top());
    });
}

#[gpui_kit::test]
fn rtl_mirrors_breadcrumb_order_item_icon_and_arrows(cx: &mut TestAppContext) {
    let items_with_icon = || {
        vec![
            BreadcrumbItem::new("home", "Home").icon(IconName::Home),
            BreadcrumbItem::new("docs", "Documents"),
            BreadcrumbItem::new("notes", "Notes").current(true),
        ]
    };
    let measure = |cx: &mut TestAppContext, dir: gpui_kit::base::LayoutDirection| {
        cx.update(|cx| gpui_kit::base::LayoutDirection::set_global(dir, cx));
        let (window, _) = mount_breadcrumb(cx, items_with_icon, |b| b);
        on(cx, window, |window, _| {
            (
                bounds_of(window, "home"),
                bounds_of(window, "docs"),
                bounds_of(window, "notes"),
                window.within("home").find(part::ICON).bounds(),
                window.within("home").find(part::LABEL).bounds(),
            )
        })
    };

    let (ltr_home, ltr_docs, ltr_notes, ltr_icon, ltr_label) =
        measure(cx, gpui_kit::base::LayoutDirection::Ltr);
    let (rtl_home, rtl_docs, rtl_notes, rtl_icon, rtl_label) =
        measure(cx, gpui_kit::base::LayoutDirection::Rtl);

    assert!(ltr_home.right() <= ltr_docs.left());
    assert!(ltr_docs.right() <= ltr_notes.left());
    assert!(ltr_icon.right() <= ltr_label.left());

    assert!(
        rtl_notes.right() <= rtl_docs.left() && rtl_docs.right() <= rtl_home.left(),
        "breadcrumb items should run right-to-left in RTL"
    );
    assert!(
        rtl_label.right() <= rtl_icon.left(),
        "breadcrumb item icon should sit to the right of its label in RTL"
    );

    // Arrow focus mode follows visual direction in RTL: Left moves visually left.
    let (window, _) = mount_breadcrumb(cx, items_with_icon, |b| {
        b.with_focus_mode(BreadcrumbFocusMode::Arrow)
    });
    press(cx, window, "tab");
    press(cx, window, "tab");
    assert_eq!(
        focused(cx, window, &["home", "docs", "notes"]),
        Some("home")
    );
    press(cx, window, "left");
    assert_eq!(
        focused(cx, window, &["home", "docs", "notes"]),
        Some("docs")
    );
    press(cx, window, "right");
    assert_eq!(
        focused(cx, window, &["home", "docs", "notes"]),
        Some("home")
    );
}

#[gpui_kit::test]
fn prepaint_focus_transfer_under_keyboard_modality_paints_focus_visible_style(
    cx: &mut TestAppContext,
) {
    let target_focus: Rc<RefCell<Option<FocusHandle>>> = Rc::default();
    let transfer = Rc::new(Cell::new(false));
    let window = mount(cx, SMALL_WINDOW, {
        let target_focus = target_focus.clone();
        let transfer = transfer.clone();
        move |_, _| {
            let prepaint_focus = target_focus.clone();
            let prepaint_transfer = transfer.clone();
            vec![
                Button::new("before").label("Before").into_any_element(),
                canvas(
                    move |_, window, cx| {
                        if prepaint_transfer.replace(false)
                            && let Some(handle) = prepaint_focus.borrow().as_ref()
                        {
                            handle.focus(window, cx);
                        }
                    },
                    |_, _, _, _| {},
                )
                .size_0()
                .into_any_element(),
                // Large breadcrumb items use radius.medium (4px) at rest and
                // radius.large (6px) in `.focus_visible(...)`.
                Breadcrumb::new("path")
                    .large()
                    .accessibility_label("File path")
                    .items(two())
                    .into_any_element(),
            ]
        }
    });

    // Discover the "files" item's focus handle via keyboard Tab, then move focus
    // back to "before" while hovering "files" so its hover background quad exposes
    // the active corner radius before and after the prepaint focus transfer.
    press(cx, window, "tab");
    press(cx, window, "tab");
    assert_eq!(focused(cx, window, &["before", "files"]), Some("files"));
    on(cx, window, |window, cx| {
        *target_focus.borrow_mut() = window.focused(cx);
        let center = bounds_of(window, "files").center();
        window.pointer_move(center, None, cx);
        window.render_frame(cx);
    });
    press(cx, window, "shift-tab");
    assert_eq!(focused(cx, window, &["before", "files"]), Some("before"));

    on(cx, window, |window, cx| {
        assert!(window.last_input_was_keyboard());
        let rest_radius = cx.fluent().radius.medium;
        let focus_radius = cx.fluent().radius.large;
        let files_bounds = bounds_of(window, "files");
        let rest_boxes: Vec<_> = painted_boxes(window)
            .into_iter()
            .filter(|b| b.bounds == files_bounds)
            .collect();
        assert!(
            rest_boxes.iter().any(|b| b.has_uniform_radius(rest_radius))
                && !rest_boxes
                    .iter()
                    .any(|b| b.has_uniform_radius(focus_radius)),
            "unfocused large breadcrumb item should keep its rest radius {rest_radius:?}, got {rest_boxes:?}"
        );
    });

    transfer.set(true);
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(window.last_input_was_keyboard());
        assert!(
            target_focus
                .borrow()
                .as_ref()
                .is_some_and(|handle| handle.is_focused(window))
        );

        let rest_radius = cx.fluent().radius.medium;
        let focus_radius = cx.fluent().radius.large;
        let files_bounds = bounds_of(window, "files");
        let focused_boxes: Vec<_> = painted_boxes(window)
            .into_iter()
            .filter(|b| b.bounds == files_bounds)
            .collect();
        assert!(
            focused_boxes
                .iter()
                .any(|b| b.has_uniform_radius(focus_radius))
                && !focused_boxes
                    .iter()
                    .any(|b| b.has_uniform_radius(rest_radius)),
            "focus_visible must apply focus_radius {focus_radius:?} even when focus transfers in prepaint, got {focused_boxes:?}"
        );
    });
}
