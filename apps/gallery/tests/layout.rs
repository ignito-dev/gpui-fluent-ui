//! The gallery's layout, measured with the library's own check.
//!
//! The rule is the layout module's: a page's content starts one margin in
//! and ends on the last column's line, what is on a `Grid` starts and ends
//! on column lines, what is in a card or a canvas starts and ends on the
//! keylines its padding draws, and the rows are on the four-pixel grid.
//! `LayoutCheck` holds a frame to it; these tests open the gallery on a
//! page, read back where the last frame put each part, and hand the parts
//! to the check under the names a failure is reported by. Nothing here
//! states a number of the gallery's own.
//!
//! The pages are the home page, one foundation (Layout, which draws the
//! grid it is on) and five components (Button, Avatar, Table, Select and
//! AvatarGroup), in a window whose page region is in each size class the
//! gallery reaches. Its window is never narrower than 640, so the page is
//! never small or medium: from large up, the navigation folded into a
//! drawer at large and beside the page from x-large.

use std::cell::OnceCell;
use std::rc::Rc;

use fluent_gallery::brand::Brand;
use fluent_gallery::pages::home::{CARD_HEADING, CARD_STAGE};
use fluent_gallery::pages::{self, Page};
use fluent_gallery::shell::Gallery;
use fluent_gallery::specimen::{CANVAS_CONTENT, EXAMPLE, PAGE_REGION};
use fluent_gallery::{DEFAULT_WINDOW_SIZE, MIN_WINDOW_SIZE};
use gpui_fluent_ui::base::Root;
use gpui_fluent_ui::component::layout::{LayoutCheck, NAVIGATION_WIDTH, SizeClass, Space, part};
use gpui_fluent_ui::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_fluent_ui::{
    AnyWindowHandle, App, AppContext as _, Bounds, ElementId, Pixels, Size, TestAppContext, Window,
    px, size,
};
use gpui_kit::{InputEvent as _, MouseMoveEvent, point};

/// The windows the pages are measured in, each with the size class its
/// page region is then in: the narrowest window, whose navigation is a
/// drawer; the window as it opens; and the two widest classes, with the
/// navigation beside the page.
fn windows() -> [(SizeClass, Size<Pixels>); 4] {
    let height = DEFAULT_WINDOW_SIZE.height;
    [
        (SizeClass::Large, size(MIN_WINDOW_SIZE.width, height)),
        (SizeClass::XLarge, DEFAULT_WINDOW_SIZE),
        (
            SizeClass::XxLarge,
            size(NAVIGATION_WIDTH + SizeClass::XxLarge.min_width(), height),
        ),
        (
            SizeClass::XxxLarge,
            size(NAVIGATION_WIDTH + SizeClass::XxxLarge.min_width(), height),
        ),
    ]
}

/// Opens the gallery on `slug` in a window of `viewport`, and draws it.
fn mount(cx: &mut TestAppContext, slug: &str, viewport: Size<Pixels>) -> AnyWindowHandle {
    let page: &'static Page = pages::page(slug).expect("the gallery has the page");
    cx.update(|cx| {
        gpui_fluent_ui::init(cx).expect("the bundled font registers");
        cx.set_reduce_motion(true);
    });
    let built: Rc<OnceCell<()>> = Rc::default();
    let window: AnyWindowHandle = cx
        .open_window(viewport, {
            let built = built.clone();
            move |window, cx| {
                let gallery = cx.new(|cx| Gallery::new(page, Brand::default(), window, cx));
                built.set(()).expect("the window is built once");
                Root::new(gallery, window, cx)
            }
        })
        .into();
    // A few frames: the first tells the page how wide its region is, and
    // the ones after are laid out for it.
    for _ in 0..3 {
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| window.render_frame(cx))
            .expect("the gallery's window is open");
    }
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

/// The name an element was observed under: its id, with its number when
/// it has one.
fn name_of(id: &ElementId) -> Option<String> {
    match id {
        ElementId::Name(name) => Some(name.to_string()),
        ElementId::NamedInteger(name, index) => Some(format!("{name}/{index}")),
        _ => None,
    }
}

/// Every element of the last frame observed under a name that starts with
/// `prefix`, with where it was laid out, top to bottom and left to right.
fn named(window: &Window, prefix: &str) -> Vec<(String, Bounds<Pixels>)> {
    let mut found: Vec<_> = window
        .elements()
        .iter()
        .filter_map(|element| {
            let name = name_of(element.path().last()?)?;
            name.starts_with(prefix).then(|| (name, element.bounds()))
        })
        .collect();
    found.sort_by(|(_, a), (_, b)| {
        f32::from(a.top())
            .total_cmp(&f32::from(b.top()))
            .then(f32::from(a.left()).total_cmp(&f32::from(b.left())))
    });
    found
}

/// The bounds of `part`, found inside the element `scope`.
fn inside(window: &mut Window, scope: ElementId, part: &'static str) -> Bounds<Pixels> {
    window.within(scope).find(part).bounds()
}

/// `boxes` grouped by the height they start at: the rows of a grid.
fn rows_of(boxes: &[(String, Bounds<Pixels>)]) -> Vec<Vec<Bounds<Pixels>>> {
    let mut rows: Vec<Vec<Bounds<Pixels>>> = Vec::new();
    for (_, bounds) in boxes {
        match rows.last_mut() {
            Some(row) if row[0].top() == bounds.top() => row.push(*bounds),
            _ => rows.push(vec![*bounds]),
        }
    }
    rows
}

/// What every page has: its heading one margin in from the region's
/// corner, its sections' headings on the first column and on the rows.
fn check_page(window: &Window, at: SizeClass) -> LayoutCheck {
    let region = window.find(PAGE_REGION).bounds();
    let check = LayoutCheck::new(region);
    assert_eq!(
        check.class(),
        at,
        "the page region is {:?} wide, not in the class the window was sized for",
        region.size.width
    );
    let mut check = check;
    let header = window.find(part::PAGE_HEADER).bounds();
    let title = window.find(part::PAGE_TITLE).bounds();
    check
        .leading_margin("page heading", header)
        .top_margin("page heading", header)
        .rows_on_grid("page heading", header)
        .starts_on_column("page title", title);
    for (name, heading) in named(window, part::SECTION_HEADING) {
        check
            .starts_on_column(&format!("section heading {name}"), heading)
            .rows_on_grid("section headings", heading);
    }
    check
}

/// A component's page: each example's canvas on the columns and the rows,
/// what the example draws on the canvas's keylines, and each group of the
/// reference starting on the first column.
fn check_component(window: &mut Window, at: SizeClass) -> LayoutCheck {
    let mut check = check_page(window, at);
    // A page may have no live examples, only its reference.
    let canvases = named(window, &format!("{EXAMPLE}/"));
    for (index, (_, canvas)) in canvases.iter().enumerate() {
        let id = ElementId::NamedInteger(EXAMPLE.into(), index as u64);
        let content = inside(window, id, CANVAS_CONTENT);
        check
            .columns("canvas", *canvas)
            .rows_on_grid("canvas", *canvas)
            // The stage centres what it holds from top to bottom, so only
            // its sides are on the keylines.
            .keyline("canvas content", *canvas, content, Space::M)
            .trailing_keyline("canvas content", *canvas, content, Space::M);
    }
    let groups = named(window, "section: ");
    assert!(
        !(canvases.is_empty() && groups.is_empty()),
        "the page has neither examples nor a reference"
    );
    for (name, group) in groups {
        check.starts_on_column(&format!("group {name}"), group);
    }
    check
}

#[gpui_kit::test]
fn the_home_pages_cards_are_on_the_columns(cx: &mut TestAppContext) {
    for (class, viewport) in windows() {
        let window = mount(cx, "home", viewport);
        on(cx, window, |window, _| {
            let mut check = check_page(window, class);
            let cards = named(window, "card/");
            assert!(cards.len() >= 50, "only {} cards were drawn", cards.len());
            for (name, card) in &cards {
                let id = ElementId::Name(name.clone().into());
                let heading = inside(window, id.clone(), CARD_HEADING);
                check
                    .columns("card", *card)
                    .rows_on_grid("card", *card)
                    .padding("card heading", *card, heading, Space::M)
                    .trailing_keyline("card heading", *card, heading, Space::M);
                if name.starts_with("card/sticker/") {
                    let stage = inside(window, id, CARD_STAGE);
                    check
                        .keyline("sticker", *card, stage, Space::M)
                        .trailing_keyline("sticker", *card, stage, Space::M);
                }
            }
            for row in rows_of(&cards) {
                check.row("cards in a row", &row);
            }
            check.assert();
        });
    }
}

#[gpui_kit::test]
fn the_layout_page_draws_its_own_columns(cx: &mut TestAppContext) {
    for (class, viewport) in windows() {
        let window = mount(cx, "layout", viewport);
        on(cx, window, |window, _| {
            let mut check = check_page(window, class);
            let columns = named(window, "grid-column/");
            assert_eq!(columns.len(), usize::from(class.columns()));
            for (name, column) in &columns {
                check.columns(&format!("drawn {name}"), *column);
            }
            let row: Vec<_> = columns.iter().map(|(_, column)| *column).collect();
            check.row("drawn columns", &row);
            // The table of size classes is on the columns, a cell at a time.
            for (name, cell) in named(window, "layout/classes/") {
                check.columns(&format!("size class table {name}"), cell);
            }
            // A length's bar starts on the column after its name.
            for (name, bar) in named(window, "length/") {
                check.starts_on_column(&format!("bar {name}"), bar);
            }
            for (name, group) in named(window, "section: ") {
                check.starts_on_column(&format!("group {name}"), group);
            }
            check.assert();
        });
    }
}

#[gpui_kit::test]
fn a_component_page_is_on_the_columns(cx: &mut TestAppContext) {
    for slug in ["button", "avatar", "table", "select", "avatargroup"] {
        for (class, viewport) in windows() {
            let window = mount(cx, slug, viewport);
            on(cx, window, |window, _| {
                let check = check_component(window, class);
                let failures = check.failures();
                assert!(
                    failures.is_empty(),
                    "{slug} at {class:?}:\n{}",
                    failures.join("\n")
                );
            });
        }
    }
}

/// Hover and indeterminate progress both redraw the page. At fractional
/// scale a snapped stage can be a fraction of a logical pixel taller or
/// shorter than its minimum. Its contents must stay put across redraws.
#[gpui_kit::test]
fn example_contents_stay_put_across_redraws(cx: &mut TestAppContext) {
    for slug in ["overflow", "link", "progressbar"] {
        let window = mount(cx, slug, DEFAULT_WINDOW_SIZE);
        on(cx, window, |window, cx| {
            cx.set_reduce_motion(false);
            for scale in [1.25, 1.5, 1.75] {
                window.set_scale_factor(scale);
                for _ in 0..3 {
                    window.render_frame(cx);
                }
                let settled = named(window, CANVAS_CONTENT);
                assert!(!settled.is_empty());
                if slug == "overflow" {
                    window.hover("overflow-example/new", cx);
                } else if slug == "link" {
                    // Hover the page scrollbar, outside every example.
                    let page = window.find(PAGE_REGION).bounds();
                    window.dispatch_event(
                        MouseMoveEvent {
                            position: point(page.right() - px(8.), page.top() + px(24.)),
                            pressed_button: None,
                            modifiers: window.modifiers(),
                        }
                        .to_platform_input(),
                        cx,
                    );
                }
                for frame in 0..12 {
                    window.render_frame(cx);
                    assert_eq!(
                        named(window, CANVAS_CONTENT),
                        settled,
                        "{slug} at scale {scale}, frame {frame}"
                    );
                }
            }
        });
    }
}

/// The window's own parts: the page region's corner, and the navigation
/// beside it, are on the grid. The region ends where the window does,
/// wherever that is.
#[gpui_kit::test]
fn the_page_region_is_on_the_grid(cx: &mut TestAppContext) {
    for (class, viewport) in windows() {
        let window = mount(cx, "home", viewport);
        on(cx, window, |window, _| {
            let region = window.find(PAGE_REGION).bounds();
            let mut check = LayoutCheck::new(region);
            let corner = Bounds::from_corners(region.origin, region.origin);
            check.on_grid("page region's corner", corner);
            if class != SizeClass::Large {
                let navigation = window.find(part::NAVIGATION).bounds();
                check.on_grid("navigation", navigation);
            }
            check.assert();
        });
    }
}

/// The observed element inside `PAGE_REGION` that reaches furthest past the
/// right edge of the page's region, and by how much; `None` when none does.
///
/// Off-screen slides inside a `Carousel`'s own `overflow_hidden` viewport
/// (`fluent-carousel-viewport`) and off-screen tabs inside a `DocumentTabs`'s
/// own `overflow_x_scroll` strip (`fluent-document-tabs-list`) are clipped by
/// the control itself, so their track coordinates are ignored while the
/// viewport/strip itself is still checked.
fn sideways_overflow(window: &Window) -> Option<(String, Pixels)> {
    let region_id = ElementId::from(PAGE_REGION);
    let carousel_viewport = ElementId::from("fluent-carousel-viewport");
    let document_tabs_list = ElementId::from(gpui_fluent_ui::component::documenttabs::part::LIST);
    let region = window.find(PAGE_REGION).bounds();
    window
        .elements()
        .iter()
        .filter(|observed| {
            observed.path().split_last().is_some_and(|(_, ancestors)| {
                ancestors.contains(&region_id)
                    && !ancestors.contains(&carousel_viewport)
                    && !ancestors.contains(&document_tabs_list)
            })
        })
        .filter_map(|observed| {
            let by = observed.bounds().right() - region.right();
            (by > px(0.5)).then(|| {
                let id = observed
                    .path()
                    .last()
                    .and_then(name_of)
                    .unwrap_or_else(|| format!("{:?}", observed.path().last()));
                (id, by)
            })
        })
        .max_by(|a, b| f32::from(a.1).total_cmp(&f32::from(b.1)))
}

#[gpui_kit::test]
fn no_page_scrolls_sideways_at_the_smallest_window(cx: &mut TestAppContext) {
    let mut overflowing = Vec::new();
    for page in pages::destinations() {
        let window = mount(cx, page.slug, MIN_WINDOW_SIZE);
        on(cx, window, |window, _| {
            if let Some((id, by)) = sideways_overflow(window) {
                overflowing.push(format!(
                    "{}: `{id}` extends {:?} past the page's right edge",
                    page.slug, by
                ));
            }
        });
        cx.update_window(window, |_, window, _| window.remove_window())
            .expect("the gallery's window closes");
        cx.run_until_parked();
    }
    assert!(
        overflowing.is_empty(),
        "page(s) overflow horizontally at {:?}:\n  {}",
        MIN_WINDOW_SIZE,
        overflowing.join("\n  ")
    );
}
