//! Test theme and brand colour changes in the gallery at runtime
//! with no restart.
//!
//! Every test here mounts the real [`Gallery`] view in one headless window
//! and operates it only through its own controls: the toolbar's theme and
//! brand buttons, the navigation, and a page's own filters and
//! scrolling region. What it reads back is what the last completed frame laid
//! out and was told to paint. `tests/gate_pixels.rs` proves the same switch
//! against rendered pixels.
//!
//! ```text
//! cargo test -p fluent-gallery --test gate
//! ```

use std::cell::OnceCell;
use std::rc::Rc;

use fluent_gallery::brand::{APPEARANCES, Brand, appearance_slug, derived_slots};
use fluent_gallery::pages::foundations::colour;
use fluent_gallery::pages::{self, Page};
use fluent_gallery::shell::{
    BRAND_BUTTON, Gallery, NAVIGATION_REGION, NAVIGATION_TOGGLE, SEARCH, SEARCH_EMPTY, THEME_BUTTON,
};
use fluent_gallery::specimen::PAGE_REGION;
use gpui_fluent_ui::base::Root;
use gpui_fluent_ui::component::drawer;
use gpui_fluent_ui::component::layout::{is_navigation_folded, is_navigation_shown};
use gpui_fluent_ui::test::{
    ElementSnapshot, TestEventExt as _, TestQueryExt as _, TestWindowExt as _,
};
use gpui_fluent_ui::theme::{ActiveFluentTheme as _, FluentAppearance, FluentTheme};
use gpui_fluent_ui::{
    AnyWindowHandle, App, AppContext as _, Background, Bounds, ElementId, EntityId, Hsla,
    MouseButton, Pixels, Point, Role, ScrollDelta, Size, TestAppContext, VisualTestContext,
    WeakEntity, Window, point, px, size,
};

/// Large enough for the toolbar, the navigation, and a page's first groups.
const VIEWPORT: Size<Pixels> = size(px(1280.), px(800.));

/// The label the Colour page's filter is announced by.
const FILTER_LABEL: &str = "Filter roles by token name";

/// Whether the navigation marks the row `id` as the page in force. A `Nav`
/// draws that with a bar beside the row and a heavier label, and says it to
/// assistive technology, which is where a test can read it.
fn current(window: &Window, id: impl Into<ElementId>) -> bool {
    window.find(id).selected() == Some(true)
}

/// Every appearance, starting from the one the gallery opens in and coming
/// back to it, so each is both arrived at and left.
const ROUND: [FluentAppearance; 4] = [
    FluentAppearance::Dark,
    FluentAppearance::HighContrast,
    FluentAppearance::Dark,
    FluentAppearance::Light,
];

/// The gallery in a test window, and the one view that window was built with.
struct Mounted {
    window: AnyWindowHandle,
    /// Held weakly: if the window ever replaced its view, this one would be
    /// dropped and the handle would say so.
    gallery: WeakEntity<Gallery>,
    /// The window's root view, as it was when the window opened.
    root: EntityId,
}

/// Opens the gallery on `slug` the way the application does, in one headless
/// window, and draws its first frame.
fn mount(cx: &mut TestAppContext, slug: &str) -> Mounted {
    mount_in(cx, slug, VIEWPORT)
}

/// [`mount`] in a window of another size.
fn mount_in(cx: &mut TestAppContext, slug: &str, viewport: Size<Pixels>) -> Mounted {
    let page: &'static Page = pages::page(slug).expect("the gallery has the page");
    cx.update(|cx| {
        gpui_fluent_ui::init(cx).expect("the bundled font registers");
        // A page fades in when it is arrived at. These tests read frames, and
        // a frame part of the way through a fade is not the page.
        cx.set_reduce_motion(true);
    });
    let built: Rc<OnceCell<WeakEntity<Gallery>>> = Rc::default();
    let window: AnyWindowHandle = cx
        .open_window(viewport, {
            let built = built.clone();
            move |window, cx| {
                let gallery = cx.new(|cx| Gallery::new(page, Brand::default(), window, cx));
                built
                    .set(gallery.downgrade())
                    .expect("the window is built once");
                Root::new(gallery, window, cx)
            }
        })
        .into();
    let root = cx
        .update_window(window, |root, _, _| root.entity_id())
        .expect("the gallery's window is open");
    let mounted = Mounted {
        window,
        gallery: built.get().expect("the window was built").clone(),
        root,
    };
    settle(cx, &mounted);
    mounted
}

/// Runs `f` against the gallery's window.
fn on<R>(
    cx: &mut TestAppContext,
    mounted: &Mounted,
    f: impl FnOnce(&mut Window, &mut App) -> R,
) -> R {
    cx.update_window(mounted.window, |_, window, cx| f(window, cx))
        .expect("the gallery's window is open")
}

/// Lets what the last input started finish, and draws the frame that shows
/// it. A handler's effects run when its update ends, so the frame that
/// follows them is a separate one.
fn settle(cx: &mut TestAppContext, mounted: &Mounted) {
    cx.run_until_parked();
    on(cx, mounted, |window, cx| window.render_frame(cx));
}

/// Clicks the gallery control `id`, then takes the pointer off it so nothing
/// is left hovered.
fn click(cx: &mut TestAppContext, mounted: &Mounted, id: impl Into<ElementId>) {
    on(cx, mounted, |window, cx| {
        window.click(id, cx);
        window.pointer_move(Point::default(), None, cx);
    });
    settle(cx, mounted);
}

/// Closes a menu the test opened with a press outside it, in the title
/// bar's corner where nothing else is. Escape would close it too, and leave
/// a focus ring on its button.
fn close_menu(cx: &mut TestAppContext, mounted: &Mounted) {
    on(cx, mounted, |window, cx| {
        let corner = point(px(4.), px(4.));
        window.pointer_down(corner, MouseButton::Left, cx);
        window.pointer_up(corner, MouseButton::Left, cx);
        window.pointer_move(Point::default(), None, cx);
    });
    settle(cx, mounted);
}

/// Opens the theme's menu in the title bar, chooses `appearance` in it and
/// closes it again: a menu of choices stays open while one is chosen.
fn pick_theme(cx: &mut TestAppContext, mounted: &Mounted, appearance: FluentAppearance) {
    click(cx, mounted, THEME_BUTTON);
    click(
        cx,
        mounted,
        format!("theme/{}", appearance_slug(appearance)),
    );
    close_menu(cx, mounted);
}

/// Opens the brand colour's menu and chooses `brand` in it, as
/// [`pick_theme`] does. Where the button opens nothing, in high contrast,
/// there is nothing to choose and the click is all there is.
fn pick_brand(cx: &mut TestAppContext, mounted: &Mounted, brand: Brand) {
    click(cx, mounted, BRAND_BUTTON);
    let item = format!("brand/{}", brand.slug());
    if on(cx, mounted, |window, _| {
        window.try_find(item.clone()).is_some()
    }) {
        click(cx, mounted, item);
        close_menu(cx, mounted);
    }
}

/// What the theme's button in the title bar is named: the theme in force.
fn theme_button_name(appearance: FluentAppearance) -> String {
    let label = APPEARANCES
        .iter()
        .find(|(candidate, _, _)| *candidate == appearance)
        .map(|(_, _, label)| *label)
        .expect("every appearance has a label");
    format!("Theme: {label}")
}

/// Opens a page from the navigation as a reviewer does: turning the wheel
/// over the list until the page's button is in view, then clicking it.
fn show_page(cx: &mut TestAppContext, mounted: &Mounted, slug: &str) {
    let button = format!("page/{slug}");
    // How far the list's content has to move for the whole button to show:
    // up, which is negative, for a button below the fold.
    let distance = on(cx, mounted, |window, _| {
        let list = window.find(NAVIGATION_REGION).bounds();
        let button = window.find(button.clone()).bounds();
        if button.bottom() > list.bottom() {
            list.bottom() - button.bottom()
        } else if button.top() < list.top() {
            list.top() - button.top()
        } else {
            px(0.)
        }
    });
    if distance != px(0.) {
        on(cx, mounted, |window, cx| {
            window.scroll(
                NAVIGATION_REGION,
                ScrollDelta::Pixels(point(px(0.), distance)),
                cx,
            );
        });
        settle(cx, mounted);
    }
    click(cx, mounted, button);
}

/// Types `text` into whatever the last click focused.
fn type_text(cx: &mut TestAppContext, mounted: &Mounted, text: &str) {
    on(cx, mounted, |window, cx| window.input(text, cx));
    settle(cx, mounted);
}

/// Turns the wheel over the page's scrolling region, content moving up by
/// `distance`.
fn scroll_page(cx: &mut TestAppContext, mounted: &Mounted, distance: Pixels) {
    on(cx, mounted, |window, cx| {
        window.scroll(
            PAGE_REGION,
            ScrollDelta::Pixels(point(px(0.), -distance)),
            cx,
        );
        window.pointer_move(Point::default(), None, cx);
    });
    settle(cx, mounted);
}

/// Scrolls the page until the highest of `ids` is a little below the top of
/// the scrolling region, and checks that all of them are then in view. A
/// component page opens on its examples; the table of its states, which
/// these tests read, is below them.
fn bring_into_view(cx: &mut TestAppContext, mounted: &Mounted, ids: &[&str]) {
    let distance = on(cx, mounted, |window, _| {
        let region = window.find(PAGE_REGION).bounds();
        let top = ids
            .iter()
            .map(|id| window.find(id.to_string()).bounds().top())
            .reduce(Pixels::min)
            .expect("there is an element to bring into view");
        top - region.top() - px(64.)
    });
    if distance > px(0.) {
        scroll_page(cx, mounted, distance);
    }
    on(cx, mounted, |window, _| {
        let region = window.find(PAGE_REGION).bounds();
        for id in ids {
            assert!(
                contains(region, window.find(id.to_string()).bounds()),
                "`{id}` is not in view"
            );
        }
    });
}

/// The theme the gallery shows once its toolbar has picked `appearance` and
/// `brand`, built without the gallery: what a frame is checked against.
fn expected(appearance: FluentAppearance, brand: Brand) -> FluentTheme {
    FluentTheme::new(appearance).with_brand(brand.ramp())
}

/// Whether the last frame painted a box of exactly `bounds` filled with
/// `colour`. This is the scene handed to the renderer, read before it is
/// rasterized.
fn painted(window: &Window, bounds: Bounds<Pixels>, colour: Hsla) -> bool {
    let scale = window.scale_factor();
    let logical = |scaled: gpui_fluent_ui::ScaledPixels| px(scaled.as_f32() / scale);
    window.painted_quads().into_iter().any(|quad| {
        let quad_bounds = Bounds::new(
            point(logical(quad.bounds.origin.x), logical(quad.bounds.origin.y)),
            size(
                logical(quad.bounds.size.width),
                logical(quad.bounds.size.height),
            ),
        );
        quad_bounds == bounds && quad.background == Background::from(colour)
    })
}

/// The name an element was observed under, when its id is one.
fn name_of(element: &ElementSnapshot) -> Option<&str> {
    match element.path().last()? {
        ElementId::Name(name) => Some(name.as_ref()),
        _ => None,
    }
}

fn contains(outer: Bounds<Pixels>, inner: Bounds<Pixels>) -> bool {
    inner.left() >= outer.left()
        && inner.top() >= outer.top()
        && inner.right() <= outer.right()
        && inner.bottom() <= outer.bottom()
}

/// The colour-role swatches wholly inside the Colour page's scrolling region
/// in the last frame: each role's index in the palette, and its swatch's box.
fn swatches_in_view(window: &Window) -> Vec<(usize, Bounds<Pixels>)> {
    let names: Vec<_> = FluentTheme::light()
        .colors
        .roles()
        .map(|(name, _)| name)
        .collect();
    // With nothing to show the page has a sentence in place of its list.
    let Some(region) = window.try_find(PAGE_REGION) else {
        return Vec::new();
    };
    let region = region.bounds();
    window
        .elements()
        .iter()
        .filter_map(|element| {
            let name = name_of(element)?;
            let role = names.iter().position(|role| *role == name)?;
            contains(region, element.bounds()).then_some((role, element.bounds()))
        })
        .collect()
}

/// Every element the last frame observed, by path, with where it was laid
/// out.
fn layout(window: &Window) -> Vec<(String, Bounds<Pixels>)> {
    window
        .elements()
        .iter()
        .map(|element| (format!("{:?}", element.path()), element.bounds()))
        .collect()
}

/// Asserts that the app, the window and the view are the ones the test
/// started with, and that the theme is `appearance` with `brand`.
#[track_caller]
fn assert_showing(
    cx: &mut TestAppContext,
    mounted: &Mounted,
    appearance: FluentAppearance,
    brand: Brand,
) {
    assert_eq!(cx.windows().len(), 1, "a switch opened or closed a window");
    assert_eq!(cx.windows()[0], mounted.window, "the window was replaced");
    assert!(
        mounted.gallery.upgrade().is_some(),
        "the view the window was built with was dropped"
    );
    let theme = cx.update(|cx| cx.fluent().clone());
    assert_eq!(theme.appearance, appearance);
    assert_eq!(theme.brand, brand.ramp(), "{appearance:?} {brand:?}");
    assert_eq!(theme.colors, expected(appearance, brand).colors);
    let root = cx
        .update_window(mounted.window, |root, _, _| root.entity_id())
        .expect("the gallery's window is open");
    assert_eq!(root, mounted.root, "the window's root view was replaced");
    on(cx, mounted, |window, _| {
        assert_eq!(
            window.find(THEME_BUTTON).label(),
            Some(theme_button_name(appearance).as_str())
        );
        if !appearance.is_high_contrast() {
            assert_eq!(
                window.find(BRAND_BUTTON).label(),
                Some(format!("Brand colour: {}", brand.label()).as_str())
            );
        }
    });
}

#[gpui_kit::test]
fn the_toolbar_switches_theme_and_brand_in_one_window_and_one_view(cx: &mut TestAppContext) {
    let mounted = mount(cx, "colour");
    assert_showing(cx, &mounted, FluentAppearance::Light, Brand::Blue);

    // Every appearance under every brand, each reached by a click.
    for brand in [Brand::Purple, Brand::Teal, Brand::Blue] {
        pick_brand(cx, &mounted, brand);
        assert_showing(cx, &mounted, FluentAppearance::Light, brand);
        // The menu checks the choice in force, and only that one.
        click(cx, &mounted, BRAND_BUTTON);
        on(cx, &mounted, |window, _| {
            for other in Brand::ALL {
                assert_eq!(
                    window.find(format!("brand/{}", other.slug())).checked(),
                    Some(*other == brand),
                    "the {} item, with {brand:?} chosen",
                    other.slug()
                );
            }
        });
        close_menu(cx, &mounted);
        for appearance in ROUND {
            pick_theme(cx, &mounted, appearance);
            assert_showing(cx, &mounted, appearance, brand);
        }
    }
}

#[gpui_kit::test]
fn every_swatch_in_view_is_repainted_in_the_theme_switched_to(cx: &mut TestAppContext) {
    let mounted = mount(cx, "colour");

    // What is checked after each click: every swatch mounted before it is
    // where it was, and painted in the role's colour in the new theme.
    let mut before = on(cx, &mounted, |window, _| swatches_in_view(window));
    let mut theme = expected(FluentAppearance::Light, Brand::Blue);
    assert!(before.len() >= 20, "only {} swatches in view", before.len());

    let mut check = |cx: &mut TestAppContext, appearance: FluentAppearance, brand: Brand| {
        let next = expected(appearance, brand);
        let after = on(cx, &mounted, |window, _| swatches_in_view(window));
        assert_eq!(
            after, before,
            "{appearance:?} {brand:?}: the swatches moved"
        );

        let was: Vec<_> = theme.colors.roles().collect();
        let now: Vec<_> = next.colors.roles().collect();
        let mut repainted = 0;
        on(cx, &mounted, |window, _| {
            for (role, bounds) in &after {
                let (name, colour) = now[*role];
                // A role with no alpha paints nothing, and has nothing to
                // check.
                if colour.a > 0. {
                    assert!(
                        painted(window, *bounds, colour),
                        "{appearance:?} {brand:?}: {name} is not painted {colour:?}"
                    );
                }
                let old = was[*role].1;
                if old != colour && old.a > 0. {
                    assert!(
                        !painted(window, *bounds, old),
                        "{appearance:?} {brand:?}: {name} is still painted {old:?}"
                    );
                    repainted += 1;
                }
            }
        });
        before = after;
        theme = next;
        repainted
    };

    for appearance in ROUND {
        pick_theme(cx, &mounted, appearance);
        let repainted = check(cx, appearance, Brand::Blue);
        assert!(
            repainted >= 10,
            "{appearance:?}: {repainted} changed colour"
        );
    }
    for brand in [Brand::Purple, Brand::Teal] {
        pick_brand(cx, &mounted, brand);
        // The first screen of roles holds the neutral foregrounds, a few of
        // which read the ramp.
        let repainted = check(cx, FluentAppearance::Light, brand);
        assert!(repainted >= 3, "{brand:?}: {repainted} changed colour");
    }
    // And a theme switch under a brand that is not the default.
    pick_theme(cx, &mounted, FluentAppearance::Dark);
    let repainted = check(cx, FluentAppearance::Dark, Brand::Teal);
    assert!(repainted >= 10, "dark teal: {repainted} changed colour");
}

#[gpui_kit::test]
fn a_brand_switch_repaints_the_roles_the_ramp_reaches_and_no_others(cx: &mut TestAppContext) {
    let mounted = mount(cx, "colour");
    // The brand roles beside neutral ones that happen to be named for it.
    click(cx, &mounted, colour::FILTER);
    type_text(cx, &mounted, "brand");

    for appearance in [FluentAppearance::Light, FluentAppearance::Dark] {
        pick_theme(cx, &mounted, appearance);
        let mut theme = expected(appearance, Brand::Blue);
        let derived = derived_slots(&theme);
        for brand in [Brand::Purple, Brand::Teal, Brand::Blue] {
            pick_brand(cx, &mounted, brand);
            let next = expected(appearance, brand);
            let was: Vec<_> = theme.colors.roles().collect();
            let now: Vec<_> = next.colors.roles().collect();
            let (mut followed, mut stayed) = (0, 0);
            on(cx, &mounted, |window, _| {
                for (role, bounds) in swatches_in_view(window) {
                    let (name, colour) = now[role];
                    if colour.a == 0. {
                        continue;
                    }
                    assert!(
                        painted(window, bounds, colour),
                        "{appearance:?} {brand:?}: {name}"
                    );
                    if derived[role].is_some() {
                        assert!(
                            !painted(window, bounds, was[role].1),
                            "{name} did not change"
                        );
                        followed += 1;
                    } else {
                        assert_eq!(was[role].1, colour, "{name} changed");
                        stayed += 1;
                    }
                }
            });
            assert!(followed >= 5 && stayed >= 1, "{followed} and {stayed}");
            theme = next;
        }
    }
}

#[gpui_kit::test]
fn the_button_page_is_repainted_in_the_theme_switched_to(cx: &mut TestAppContext) {
    let mounted = mount(cx, "button");
    let primary = "button/primary/medium/rest";
    let secondary = "button/secondary/medium/rest";
    bring_into_view(cx, &mounted, &[primary, secondary]);

    let mut before = on(cx, &mounted, |window, _| {
        (
            window.find(primary).bounds(),
            window.find(secondary).bounds(),
        )
    });
    let mut theme = expected(FluentAppearance::Light, Brand::Blue);
    on(cx, &mounted, |window, _| {
        assert!(painted(window, before.0, theme.colors.brand_background));
        assert!(painted(window, before.1, theme.colors.neutral_background_1));
    });

    let steps = ROUND
        .map(|appearance| (appearance, Brand::Blue))
        .into_iter()
        .chain([
            (FluentAppearance::Light, Brand::Purple),
            (FluentAppearance::Dark, Brand::Purple),
            (FluentAppearance::Dark, Brand::Teal),
            (FluentAppearance::HighContrast, Brand::Teal),
        ]);
    for (appearance, brand) in steps {
        if theme.appearance != appearance {
            pick_theme(cx, &mounted, appearance);
        } else {
            pick_brand(cx, &mounted, brand);
        }
        let next = expected(appearance, brand);
        on(cx, &mounted, |window, _| {
            let at = format!("{appearance:?} {brand:?}");
            let after = (
                window.find(primary).bounds(),
                window.find(secondary).bounds(),
            );
            assert_eq!(after, before, "{at}: the buttons moved");
            assert!(
                painted(window, after.0, next.colors.brand_background),
                "{at}: the primary button"
            );
            assert!(
                painted(window, after.1, next.colors.neutral_background_1),
                "{at}: the secondary button"
            );
            // Every one of these steps changes the brand fill.
            assert_ne!(next.colors.brand_background, theme.colors.brand_background);
            assert!(
                !painted(window, after.0, theme.colors.brand_background),
                "{at}: the primary button is still the old theme's"
            );
            before = after;
        });
        theme = FluentTheme::new(appearance).with_brand(brand.ramp());
    }
}

#[gpui_kit::test]
fn the_selected_page_survives_a_switch(cx: &mut TestAppContext) {
    let mounted = mount(cx, "colour");
    show_page(cx, &mounted, "typography");

    // The navigation rows marked as the page in force.
    let selected = |window: &Window| -> Vec<&'static str> {
        pages::destinations()
            .filter(|page| current(window, format!("page/{}", page.slug)))
            .map(|page| page.slug)
            .collect()
    };
    let sample = pages::foundations::typography::sample_id("title1");
    let shown = on(cx, &mounted, |window, _| {
        assert_eq!(selected(window), ["typography"]);
        window.find(sample.clone()).bounds()
    });

    for appearance in ROUND {
        pick_theme(cx, &mounted, appearance);
        on(cx, &mounted, |window, _| {
            assert_eq!(selected(window), ["typography"], "{appearance:?}");
            assert_eq!(window.find(sample.clone()).bounds(), shown);
        });
    }
    pick_brand(cx, &mounted, Brand::Purple);
    on(cx, &mounted, |window, _| {
        assert_eq!(selected(window), ["typography"]);
        assert_eq!(window.find(sample.clone()).bounds(), shown);
        // The page that was left is not on screen.
        assert!(window.try_find(colour::BRAND_ONLY).is_none());
    });
}

/// Derive the expected matches directly from the theme with both filters active.
fn derived_roles_matching(filter: &str) -> Vec<usize> {
    let theme = expected(FluentAppearance::Light, Brand::Blue);
    let derived = derived_slots(&theme);
    (theme.colors.roles().enumerate())
        .filter(|(role, (name, _))| {
            derived[*role].is_some() && name.to_lowercase().contains(&filter.to_lowercase())
        })
        .map(|(role, _)| role)
        .collect()
}

#[gpui_kit::test]
fn colour_filters_survive_theme_brand_and_page_changes(cx: &mut TestAppContext) {
    let mounted = mount(cx, "colour");
    click(cx, &mounted, colour::FILTER);
    type_text(cx, &mounted, "stroke");
    click(cx, &mounted, colour::BRAND_ONLY);

    // The page's own controls, read back before anything is switched. An
    // input does not announce its text, so the text is read by what it does:
    // the roles the page shows are the ones it filters to.
    let read = |window: &Window| {
        let mut shown: Vec<usize> = (swatches_in_view(window).iter())
            .map(|(role, _)| *role)
            .collect();
        shown.sort_unstable();
        (
            // The frame's id carries its state's entity: a page that had been
            // built again would have another.
            format!("{:?}", window.find_by_label(FILTER_LABEL).path()),
            window.find(colour::BRAND_ONLY).checked(),
            shown,
        )
    };
    let before = on(cx, &mounted, |window, _| read(window));
    assert_eq!(before.1, Some(true));
    let matching = derived_roles_matching("stroke");
    assert!((2..40).contains(&matching.len()), "{}", matching.len());
    assert_eq!(before.2, matching, "both colour filters apply");

    // Light and dark derive the same roles, so the page shows the same ones.
    for (appearance, brand) in [
        (FluentAppearance::Dark, Brand::Blue),
        (FluentAppearance::Dark, Brand::Purple),
        (FluentAppearance::Light, Brand::Purple),
    ] {
        if on(cx, &mounted, |_, cx| cx.fluent().appearance) != appearance {
            pick_theme(cx, &mounted, appearance);
        } else {
            pick_brand(cx, &mounted, brand);
        }
        let after = on(cx, &mounted, |window, _| read(window));
        assert_eq!(after, before, "{appearance:?} {brand:?}");
    }

    // High contrast derives none, so the list empties; the controls keep
    // what was put in them, and leaving brings the list back.
    pick_theme(cx, &mounted, FluentAppearance::HighContrast);
    let emptied = on(cx, &mounted, |window, _| read(window));
    assert_eq!((&emptied.0, emptied.1), (&before.0, before.1));
    assert!(emptied.2.is_empty());
    pick_theme(cx, &mounted, FluentAppearance::Light);
    assert_eq!(on(cx, &mounted, |window, _| read(window)), before);

    // A visit to another page and back, with a switch on the way, does not
    // rebuild this one either.
    show_page(cx, &mounted, "button");
    pick_theme(cx, &mounted, FluentAppearance::Dark);
    show_page(cx, &mounted, "colour");
    assert_eq!(on(cx, &mounted, |window, _| read(window)), before);

    // The text is still in the input, and not only its result on the page:
    // one more character narrows what was typed before the switches. Had the
    // text been lost, this would show every derived role with an "a" in it.
    click(cx, &mounted, colour::FILTER);
    type_text(cx, &mounted, "a");
    let narrowed = on(cx, &mounted, |window, _| read(window));
    let matching = derived_roles_matching("strokea");
    assert!(!matching.is_empty() && matching.len() < before.2.len());
    assert_eq!(narrowed.2, matching);
    assert_ne!(matching, derived_roles_matching("a"));

    // The switch must still accept input after the page is restored.
    click(cx, &mounted, colour::BRAND_ONLY);
    on(cx, &mounted, |window, _| {
        let switch = window.find(colour::BRAND_ONLY);
        assert_eq!(switch.role(), Some(Role::Switch));
        assert_eq!(switch.checked(), Some(false));
        assert!(
            read(window).2.iter().any(|role| !matching.contains(role)),
            "turning off the brand filter should reveal non-brand matches"
        );
    });
}

#[gpui_kit::test]
fn a_scrolled_page_stays_where_it_was(cx: &mut TestAppContext) {
    // A component page, which scrolls a flow of groups.
    let mounted = mount(cx, "button");
    let specimen = "button/primary/medium/rest";
    let top = on(cx, &mounted, |window, _| window.find(specimen).bounds());
    scroll_page(cx, &mounted, px(120.));
    let scrolled = on(cx, &mounted, |window, _| window.find(specimen).bounds());
    assert_eq!(
        scrolled.origin.y,
        top.origin.y - px(120.),
        "the page scrolled"
    );

    for appearance in ROUND {
        pick_theme(cx, &mounted, appearance);
        let after = on(cx, &mounted, |window, _| window.find(specimen).bounds());
        assert_eq!(after, scrolled, "{appearance:?}");
    }
    pick_brand(cx, &mounted, Brand::Purple);
    let after = on(cx, &mounted, |window, _| window.find(specimen).bounds());
    assert_eq!(after, scrolled);

    // The Colour page, which scrolls a virtual list: what is in view is other
    // roles than at the top, and stays those roles.
    show_page(cx, &mounted, "colour");
    let first_screen = on(cx, &mounted, |window, _| swatches_in_view(window));
    scroll_page(cx, &mounted, px(2000.));
    let later_screen = on(cx, &mounted, |window, _| swatches_in_view(window));
    assert!(later_screen.len() >= 10);
    assert!(
        later_screen
            .iter()
            .all(|(role, _)| first_screen.iter().all(|(other, _)| other != role)),
        "the list scrolled a whole screen away"
    );
    for appearance in ROUND {
        pick_theme(cx, &mounted, appearance);
        let after = on(cx, &mounted, |window, _| swatches_in_view(window));
        assert_eq!(after, later_screen, "{appearance:?}");
    }
    pick_brand(cx, &mounted, Brand::Blue);
    let after = on(cx, &mounted, |window, _| swatches_in_view(window));
    assert_eq!(after, later_screen);

    // And the first page is still where it was left.
    show_page(cx, &mounted, "button");
    let after = on(cx, &mounted, |window, _| window.find(specimen).bounds());
    assert_eq!(after, scrolled);
}

#[gpui_kit::test]
fn nothing_moves_when_only_colour_changes(cx: &mut TestAppContext) {
    // Not the Brand ramp page: light and dark read different steps for the
    // same role, so its rows are other rows, and rightly.
    for slug in [
        "colour",
        "typography",
        "elevation",
        "layout",
        "button",
        "input",
        "checkbox",
    ] {
        let mounted = mount(cx, slug);
        let before = on(cx, &mounted, |window, _| layout(window));
        assert!(before.len() >= 20, "{slug}: {} elements", before.len());

        for appearance in ROUND {
            pick_theme(cx, &mounted, appearance);
            let after = on(cx, &mounted, |window, _| layout(window));
            assert_eq!(after, before, "{slug} in {appearance:?}");
        }
        for brand in [Brand::Purple, Brand::Teal, Brand::Blue] {
            pick_brand(cx, &mounted, brand);
            let after = on(cx, &mounted, |window, _| layout(window));
            assert_eq!(after, before, "{slug} in {brand:?}");
        }
        cx.update_window(mounted.window, |_, window, _| window.remove_window())
            .expect("the window closes");
        cx.run_until_parked();
    }
}

#[gpui_kit::test]
fn high_contrast_disables_the_brand_buttons_and_gives_the_brand_back(cx: &mut TestAppContext) {
    let mounted = mount(cx, "colour");
    pick_brand(cx, &mounted, Brand::Purple);
    // What the brand colour's button is named. Whether it refuses a press
    // is what a click on it shows, below.
    let brand_buttons = |window: &Window, _: &App| -> String {
        window
            .find(BRAND_BUTTON)
            .label()
            .unwrap_or_default()
            .to_owned()
    };
    let chosen = "Brand colour: Purple".to_owned();
    let nothing_to_choose = "Brand colour: none in high contrast".to_owned();
    assert_eq!(
        on(cx, &mounted, |window, cx| brand_buttons(window, cx)),
        chosen
    );

    pick_theme(cx, &mounted, FluentAppearance::HighContrast);
    on(cx, &mounted, |window, cx| {
        assert_eq!(brand_buttons(window, cx), nothing_to_choose);
        // The palette is the system's: no brand reaches it.
        assert_eq!(
            cx.fluent().colors,
            FluentTheme::new(FluentAppearance::HighContrast).colors
        );
    });

    // A click on a button that refuses it opens nothing, and is not a
    // choice.
    pick_brand(cx, &mounted, Brand::Teal);
    on(cx, &mounted, |window, cx| {
        assert!(window.try_find("brand/teal").is_none());
        assert_eq!(cx.fluent().brand, Brand::Purple.ramp());
        assert_eq!(cx.fluent().appearance, FluentAppearance::HighContrast);
        assert_eq!(brand_buttons(window, cx), nothing_to_choose);
    });

    // Leaving high contrast brings back the brand chosen before it, in the
    // toolbar and in what is painted.
    for appearance in [FluentAppearance::Dark, FluentAppearance::Light] {
        pick_theme(cx, &mounted, appearance);
        assert_showing(cx, &mounted, appearance, Brand::Purple);
        let theme = expected(appearance, Brand::Purple);
        let roles: Vec<_> = theme.colors.roles().collect();
        let derived = derived_slots(&theme);
        on(cx, &mounted, |window, cx| {
            assert_eq!(brand_buttons(window, cx), chosen, "{appearance:?}");
            let followers: Vec<_> = swatches_in_view(window)
                .into_iter()
                .filter(|(role, _)| derived[*role].is_some())
                .collect();
            assert!(followers.len() >= 3);
            for (role, bounds) in followers {
                let (name, colour) = roles[role];
                assert!(painted(window, bounds, colour), "{appearance:?}: {name}");
                let blue = expected(appearance, Brand::Blue)
                    .colors
                    .roles()
                    .nth(role)
                    .expect("valid role index")
                    .1;
                assert_ne!(colour, blue);
                assert!(
                    !painted(window, bounds, blue),
                    "{appearance:?}: {name} is blue"
                );
            }
        });
    }
}

#[gpui_kit::test]
fn tab_from_home_focuses_only_the_first_category_with_accessibility_active(
    cx: &mut TestAppContext,
) {
    use gpui_fluent_ui::component::nav::part;

    let mounted = mount(cx, "button");
    VisualTestContext::from_window(mounted.window, cx).simulate_accessibility_activation();
    settle(cx, &mounted);
    on(cx, &mounted, |window, cx| {
        assert!(window.is_a11y_active());
        // Reach Home by what it is, not by how many stops happen to sit
        // before it: a toolbar that gains or loses a tab stop must not make
        // this fail for the wrong reason.
        let mut presses = 0;
        while window.find("page/home").focused() != Some(true) {
            assert!(
                presses < 12,
                "Home was not reached after {presses} Tab presses"
            );
            window.press("tab", cx);
            presses += 1;
        }
        window.press("tab", cx);
        for (index, section) in pages::navigation().iter().enumerate() {
            let heading = window.within(section.label).find(part::CATEGORY_ITEM);
            assert_eq!(heading.focused(), Some(index == 0), "{}", section.label);
        }
    });
}

#[gpui_kit::test]
fn shift_tab_from_the_page_reveals_the_focused_navigation_row(cx: &mut TestAppContext) {
    let mounted = mount(cx, "menu");
    let last = pages::destinations().last().expect("the gallery has pages");
    let button = format!("page/{}", last.slug);
    click(cx, &mounted, "menu-example/trigger");
    on(cx, &mounted, |window, cx| window.press("escape", cx));
    settle(cx, &mounted);
    on(cx, &mounted, |window, cx| {
        assert_eq!(window.find("menu-example/trigger").focused(), Some(true));
        let region = window.find(NAVIGATION_REGION).bounds();
        assert!(window.find(button.clone()).bounds().top() >= region.bottom());
        window.press("shift-tab", cx);
    });
    settle(cx, &mounted);
    on(cx, &mounted, |window, _| {
        let row = window.find(button);
        assert_eq!(row.focused(), Some(true));
        let region = window.find(NAVIGATION_REGION).bounds();
        assert!(
            contains(region, row.bounds()),
            "{:?} must fit {region:?}",
            row.bounds()
        );
    });
}

// With every Core component the navigation is taller than the window. A
// window too short for the four pages there are now stands in for that: the
// list scrolls on its own, a page below its fold is reached with the wheel,
// and the page beside it stays where it was.
#[gpui_kit::test]
fn the_navigation_scrolls_to_a_page_below_its_fold(cx: &mut TestAppContext) {
    let mounted = mount_in(cx, "colour", size(px(1280.), px(360.)));
    let last = pages::destinations().last().expect("the gallery has pages");
    let button = format!("page/{}", last.slug);
    let (list, below) = on(cx, &mounted, |window, _| {
        (
            window.find(NAVIGATION_REGION).bounds(),
            window.find(button.clone()).bounds(),
        )
    });
    assert!(
        below.top() >= list.bottom(),
        "the window is short enough that {} starts below the fold",
        last.slug
    );

    show_page(cx, &mounted, last.slug);
    let page_region = on(cx, &mounted, |window, _| {
        let shown = window.find(button.clone()).bounds();
        assert!(contains(window.find(NAVIGATION_REGION).bounds(), shown));
        assert!(current(window, button.clone()));
        // The list's content moved; the list did not.
        assert_eq!(window.find(NAVIGATION_REGION).bounds(), list);
        window.find(PAGE_REGION).bounds()
    });

    // Turning the wheel back over the list moves the list's content and
    // nothing of the page beside it.
    let home = format!("page/{}", pages::home().slug);
    on(cx, &mounted, |window, cx| {
        let back = (below.bottom() - list.top() + list.size.height)
            .max(list.top() - window.find(home.clone()).bounds().top() + list.size.height);
        window.scroll(
            NAVIGATION_REGION,
            ScrollDelta::Pixels(point(px(0.), back)),
            cx,
        );
        window.pointer_move(Point::default(), None, cx);
    });
    settle(cx, &mounted);
    on(cx, &mounted, |window, _| {
        let first = window.find(home.clone()).bounds();
        assert!(contains(list, first), "{first:?}");
        assert!(window.find(button.clone()).bounds().top() >= list.bottom());
        assert_eq!(window.find(PAGE_REGION).bounds(), page_region);
    });
}

// A window opened on a page far down the list shows that page's button.
#[gpui_kit::test]
fn a_window_opened_on_a_page_shows_it_in_the_navigation(cx: &mut TestAppContext) {
    let last = pages::destinations().last().expect("the gallery has pages");
    let mounted = mount_in(cx, last.slug, size(px(1280.), px(360.)));
    on(cx, &mounted, |window, _| {
        let button = window.find(format!("page/{}", last.slug)).bounds();
        assert!(
            contains(window.find(NAVIGATION_REGION).bounds(), button),
            "{button:?}"
        );
        assert!(current(window, format!("page/{}", last.slug)));
    });
}

// A window opened on a middle page in a short window scrolls its nav row
// cleanly inside the viewport, accounting for Nav body padding and row gaps.
#[gpui_kit::test]
fn a_window_opened_on_a_middle_page_shows_it_in_the_navigation(cx: &mut TestAppContext) {
    let all: Vec<_> = pages::destinations().collect();
    let middle = all[all.len() / 2];
    let mounted = mount_in(cx, middle.slug, size(px(1280.), px(360.)));
    on(cx, &mounted, |window, _| {
        let region = window.find(NAVIGATION_REGION).bounds();
        let button = window.find(format!("page/{}", middle.slug)).bounds();
        assert!(
            contains(region, button),
            "{}: {button:?} is not inside {region:?}",
            middle.slug
        );
        assert!(current(window, format!("page/{}", middle.slug)));
    });
}

#[gpui_kit::test]
fn every_destination_opens_from_the_navigation_in_the_same_region(cx: &mut TestAppContext) {
    let mounted = mount(cx, "colour");
    let mut regions: Vec<(&'static str, Bounds<Pixels>)> = Vec::new();
    for round in 0..2 {
        for page in pages::destinations() {
            show_page(cx, &mounted, page.slug);
            on(cx, &mounted, |window, _| {
                assert!(
                    current(window, format!("page/{}", page.slug)),
                    "{} is not marked as the page in force",
                    page.slug
                );
                // Every page has one scrolling region, where the last one's
                // was.
                let region = window.find(PAGE_REGION).bounds();
                assert!(region.size.height > px(200.), "{}", page.slug);
                if round == 0 {
                    regions.push((page.slug, region));
                } else {
                    assert!(regions.contains(&(page.slug, region)), "{}", page.slug);
                }
            });
        }
        pick_theme(cx, &mounted, FluentAppearance::Dark);
    }
    assert_showing(cx, &mounted, FluentAppearance::Dark, Brand::Blue);
}

// The window shell: the navigation's button, the fold, the search and the
// title bar's menus, operated as a person does.

/// A window too narrow for the navigation beside the page: it folds.
const NARROW: Size<Pixels> = size(px(900.), px(700.));

/// Whether the navigation's drawer is open over the page.
fn drawer_open(window: &Window) -> bool {
    window.try_find(drawer::part::SURFACE).is_some()
        && window
            .try_find(format!("page/{}", pages::home().slug))
            .is_some()
}

// In a narrow window the navigation folds away, and its button in the title
// bar brings it back over the page; choosing a page puts it away again, and
// so does Escape.
#[gpui_kit::test]
fn the_navigation_button_shows_the_folded_navigation(cx: &mut TestAppContext) {
    let mounted = mount_in(cx, "colour", NARROW);
    on(cx, &mounted, |window, cx| {
        assert!(is_navigation_folded(window, cx));
        assert!(!drawer_open(window));
        assert_eq!(
            window.find(NAVIGATION_TOGGLE).label(),
            Some("Show navigation")
        );
    });

    click(cx, &mounted, NAVIGATION_TOGGLE);
    on(cx, &mounted, |window, _| {
        assert!(drawer_open(window));
        assert_eq!(
            window.find(NAVIGATION_TOGGLE).label(),
            Some("Hide navigation")
        );
    });

    click(cx, &mounted, "page/button");
    on(cx, &mounted, |window, _| {
        assert!(!drawer_open(window));
        assert!(window.try_find("button/primary/medium/rest").is_some());
    });

    click(cx, &mounted, NAVIGATION_TOGGLE);
    assert!(on(cx, &mounted, |window, _| drawer_open(window)));
    on(cx, &mounted, |window, cx| window.press("escape", cx));
    settle(cx, &mounted);
    assert!(!on(cx, &mounted, |window, _| drawer_open(window)));

    // And the button closes what it opened.
    click(cx, &mounted, NAVIGATION_TOGGLE);
    click(cx, &mounted, NAVIGATION_TOGGLE);
    assert!(!on(cx, &mounted, |window, _| drawer_open(window)));
}

// A window resized across the fold, both ways: the navigation goes into the
// drawer and comes back beside the page, and a drawer left open is not
// opened again by the window narrowing once more.
#[gpui_kit::test]
fn the_navigation_folds_and_unfolds_as_the_window_is_resized(cx: &mut TestAppContext) {
    let mounted = mount(cx, "colour");
    on(cx, &mounted, |window, cx| {
        assert!(!is_navigation_folded(window, cx));
        assert!(window.try_find(NAVIGATION_REGION).is_some());
    });

    cx.simulate_window_resize(mounted.window, NARROW);
    settle(cx, &mounted);
    on(cx, &mounted, |window, cx| {
        assert!(is_navigation_folded(window, cx));
        assert!(!drawer_open(window));
        assert!(window.try_find(NAVIGATION_REGION).is_none());
    });

    click(cx, &mounted, NAVIGATION_TOGGLE);
    assert!(on(cx, &mounted, |window, _| drawer_open(window)));

    cx.simulate_window_resize(mounted.window, VIEWPORT);
    settle(cx, &mounted);
    on(cx, &mounted, |window, cx| {
        assert!(!is_navigation_folded(window, cx));
        assert!(window.try_find(drawer::part::SURFACE).is_none());
        assert!(is_navigation_shown(window, cx));
        assert!(window.try_find(NAVIGATION_REGION).is_some());
    });

    cx.simulate_window_resize(mounted.window, NARROW);
    settle(cx, &mounted);
    on(cx, &mounted, |window, cx| {
        assert!(is_navigation_folded(window, cx));
        assert!(!drawer_open(window));
    });

    // Still the button's to open.
    click(cx, &mounted, NAVIGATION_TOGGLE);
    assert!(on(cx, &mounted, |window, _| drawer_open(window)));
}

// The search lists the pages that match what is typed, says so when none
// does, opens the first match on Enter, and lets go on Escape.
#[gpui_kit::test]
fn the_search_finds_pages_and_opens_one(cx: &mut TestAppContext) {
    let mounted = mount(cx, "colour");
    click(cx, &mounted, SEARCH);
    type_text(cx, &mounted, "zzz");
    on(cx, &mounted, |window, _| {
        assert!(window.try_find("page/button").is_none());
        // It says that nothing matches, in place of the list.
        assert!(window.try_find(SEARCH_EMPTY).is_some());
    });

    on(cx, &mounted, |window, cx| window.press("escape", cx));
    settle(cx, &mounted);
    on(cx, &mounted, |window, _| {
        // The whole navigation is back.
        assert!(
            window
                .try_find(format!("page/{}", pages::home().slug))
                .is_some()
        );
    });

    click(cx, &mounted, SEARCH);
    type_text(cx, &mounted, "split");
    on(cx, &mounted, |window, _| {
        assert!(window.try_find("page/splitbutton").is_some());
        assert!(window.try_find("page/colour").is_none());
    });
    on(cx, &mounted, |window, cx| window.press("enter", cx));
    settle(cx, &mounted);
    on(cx, &mounted, |window, _| {
        assert!(current(window, "page/splitbutton"));
        // The search ended: the whole navigation again.
        assert!(window.try_find("page/colour").is_some());
    });
}

// In a narrow window the matches are in the navigation, so typing shows it.
#[gpui_kit::test]
fn a_search_in_a_narrow_window_shows_its_matches(cx: &mut TestAppContext) {
    let mounted = mount_in(cx, "colour", NARROW);
    click(cx, &mounted, SEARCH);
    // A key at a time, as a person types: the first opens the drawer, and
    // the rest must still reach the field, not the drawer.
    for key in ["s", "p", "l", "i", "t"] {
        type_text(cx, &mounted, key);
    }
    on(cx, &mounted, |window, _| {
        assert!(window.try_find(drawer::part::SURFACE).is_some());
        assert!(window.try_find("page/splitbutton").is_some());
        // "s" alone would match the slider too.
        assert!(window.try_find("page/slider").is_none());
    });

    // Emptying the search puts away the drawer it opened.
    for _ in 0..5 {
        on(cx, &mounted, |window, cx| window.press("backspace", cx));
    }
    settle(cx, &mounted);
    assert!(on(cx, &mounted, |window, _| window
        .try_find(drawer::part::SURFACE)
        .is_none()));

    type_text(cx, &mounted, "split");
    on(cx, &mounted, |window, cx| window.press("enter", cx));
    settle(cx, &mounted);
    on(cx, &mounted, |window, _| {
        assert!(window.try_find(drawer::part::SURFACE).is_none());
        assert!(
            window.try_find("splitbutton/primary/medium/rest").is_some(),
            "Split button page did not open"
        );
    });
}

// The theme's menu works from the keyboard: Tab reaches its button, Enter
// opens it on the theme in force, Down and Enter choose another.
#[gpui_kit::test]
fn the_theme_is_chosen_from_the_keyboard(cx: &mut TestAppContext) {
    let mounted = mount(cx, "colour");
    // From the search field, Tab goes on to the theme's button.
    click(cx, &mounted, SEARCH);
    close_menu(cx, &mounted);
    on(cx, &mounted, |window, cx| {
        window.click(SEARCH, cx);
        window.press("tab", cx);
    });
    settle(cx, &mounted);
    assert_eq!(
        on(cx, &mounted, |window, _| window
            .find(THEME_BUTTON)
            .focused()),
        Some(true)
    );
    on(cx, &mounted, |window, cx| window.press("enter", cx));
    settle(cx, &mounted);
    on(cx, &mounted, |window, _| {
        assert_eq!(window.find("theme/light").checked(), Some(true));
        assert_eq!(window.find("theme/dark").checked(), Some(false));
    });
    on(cx, &mounted, |window, cx| {
        window.press("down", cx);
        window.press("enter", cx);
    });
    settle(cx, &mounted);
    assert_eq!(
        cx.update(|cx| cx.fluent().appearance),
        FluentAppearance::Dark
    );
    // Escape closes the menu and gives the focus back to its button, and the
    // button names the theme now in force.
    on(cx, &mounted, |window, cx| window.press("escape", cx));
    settle(cx, &mounted);
    on(cx, &mounted, |window, _| {
        assert!(window.try_find("theme/dark").is_none());
        assert_eq!(window.find(THEME_BUTTON).focused(), Some(true));
        assert_eq!(window.find(THEME_BUTTON).label(), Some("Theme: Dark"));
    });
    // Tab goes on to the brand colour's.
    on(cx, &mounted, |window, cx| window.press("tab", cx));
    settle(cx, &mounted);
    assert_eq!(
        on(cx, &mounted, |window, _| window
            .find(BRAND_BUTTON)
            .focused()),
        Some(true)
    );
}

// The window at its least width keeps every control of its title bar in
// reach, the theme and the brand showing the choice in force without their
// names, and the window's own buttons clear of them.
#[gpui_kit::test]
fn the_title_bar_holds_its_controls_at_the_least_width(cx: &mut TestAppContext) {
    let mounted = mount_in(cx, "colour", fluent_gallery::MIN_WINDOW_SIZE);
    on(cx, &mounted, |window, _| {
        let width = fluent_gallery::MIN_WINDOW_SIZE.width;
        let mut boxes = Vec::new();
        for id in [NAVIGATION_TOGGLE, SEARCH, THEME_BUTTON, BRAND_BUTTON] {
            let bounds = window.find(id).bounds();
            assert!(bounds.size.width > px(0.), "{id}");
            assert!(bounds.right() <= width, "{id} is past the window's edge");
            boxes.push((id, bounds));
        }
        for pair in boxes.windows(2) {
            assert!(
                pair[0].1.right() <= pair[1].1.left(),
                "{} and {} overlap",
                pair[0].0,
                pair[1].0
            );
        }
        // No room for the names, so the button is the glyph and the dot.
        assert!(window.find(THEME_BUTTON).bounds().size.width <= px(48.));
        assert_eq!(window.find(THEME_BUTTON).label(), Some("Theme: Light"));
    });
}

// Clicking a search result opens that page and clears the search filter so
// the full navigation hierarchy returns.
#[gpui_kit::test]
fn clicking_a_search_result_opens_it_and_clears_the_search(cx: &mut TestAppContext) {
    let mounted = mount(cx, "colour");
    click(cx, &mounted, SEARCH);
    type_text(cx, &mounted, "split");
    on(cx, &mounted, |window, _| {
        assert!(window.try_find("page/splitbutton").is_some());
        assert!(window.try_find("page/colour").is_none());
    });

    click(cx, &mounted, "page/splitbutton");
    on(cx, &mounted, |window, _| {
        assert!(current(window, "page/splitbutton"));
        assert!(window.try_find("splitbutton/primary/medium/rest").is_some());
        // Full navigation is back.
        assert!(window.try_find("page/colour").is_some());
    });
}

// From the search field, Down enters the filtered results so any match can be
// chosen from the keyboard, and search counts / empty states are announced via
// a polite Status live region.
#[gpui_kit::test]
fn the_search_chooses_a_non_first_match_from_the_keyboard(cx: &mut TestAppContext) {
    let mounted = mount(cx, "colour");
    VisualTestContext::from_window(mounted.window, cx).simulate_accessibility_activation();
    settle(cx, &mounted);

    click(cx, &mounted, SEARCH);
    type_text(cx, &mounted, "button");
    on(cx, &mounted, |window, _| {
        let tree = window
            .debug_a11y_tree_json()
            .expect("the window keeps its accessibility tree");
        assert!(tree.contains("\"Status\""), "missing Status role: {tree}");
        assert!(
            tree.contains("matching pages"),
            "missing result count: {tree}"
        );
    });

    // Down into first match (Button), Down to second match (Compound button),
    // Enter to open it.
    on(cx, &mounted, |window, cx| {
        window.press("down", cx);
        window.press("down", cx);
    });
    settle(cx, &mounted);
    on(cx, &mounted, |window, cx| window.press("enter", cx));
    settle(cx, &mounted);
    on(cx, &mounted, |window, _| {
        assert!(
            current(window, "page/compoundbutton"),
            "second search match (Compound button) should be open"
        );
        assert!(window.try_find("page/colour").is_some());
    });

    // Empty search announces the empty message via Status as well.
    click(cx, &mounted, SEARCH);
    type_text(cx, &mounted, "zzz");
    on(cx, &mounted, |window, _| {
        assert!(window.try_find(SEARCH_EMPTY).is_some());
        let tree = window
            .debug_a11y_tree_json()
            .expect("the window keeps its accessibility tree");
        assert!(tree.contains("\"Status\""), "missing Status role: {tree}");
        assert!(
            tree.contains("No page matches"),
            "missing empty status: {tree}"
        );
    });
}

// Clicking a Home card's open button dispatches PageRequest and opens that
// page, including cards in the Desktop application group.
#[gpui_kit::test]
fn clicking_a_home_card_opens_its_page(cx: &mut TestAppContext) {
    let mounted = mount(cx, "home");
    bring_into_view(cx, &mounted, &["open/keycap"]);
    click(cx, &mounted, "open/keycap");
    on(cx, &mounted, |window, _| {
        assert!(current(window, "page/keycap"));
        assert!(window.try_find("keycap/running/letter/rest").is_some());
    });
}

// Editing the Input lead example on the Input page does not mutate the Home
// Input sticker.
#[gpui_kit::test]
fn editing_input_page_lead_does_not_mutate_home_sticker(cx: &mut TestAppContext) {
    let mounted = mount(cx, "home");
    VisualTestContext::from_window(mounted.window, cx).simulate_accessibility_activation();
    settle(cx, &mounted);

    show_page(cx, &mounted, "input");
    click(cx, &mounted, "input-example/name-field");
    type_text(cx, &mounted, "Q4 launch");
    on(cx, &mounted, |window, _| {
        let tree = window
            .debug_a11y_tree_json()
            .expect("the window keeps its accessibility tree");
        assert!(tree.contains("Q4 launch"), "Input page edit did not apply");
    });

    show_page(cx, &mounted, "home");
    on(cx, &mounted, |window, _| {
        let tree = window
            .debug_a11y_tree_json()
            .expect("the window keeps its accessibility tree");
        assert!(
            !tree.contains("Q4 launch"),
            "editing Input page mutated Home sticker state"
        );
    });
}

// At the minimum window size (640x400), the navigation drawer and search/fold
// interaction work cleanly.
#[gpui_kit::test]
fn minimum_size_window_folds_navigation_and_handles_search(cx: &mut TestAppContext) {
    let mounted = mount_in(cx, "colour", fluent_gallery::MIN_WINDOW_SIZE);
    on(cx, &mounted, |window, cx| {
        assert!(is_navigation_folded(window, cx));
        assert!(!drawer_open(window));
    });

    click(cx, &mounted, NAVIGATION_TOGGLE);
    assert!(on(cx, &mounted, |window, _| drawer_open(window)));

    show_page(cx, &mounted, "button");
    on(cx, &mounted, |window, _| {
        assert!(!drawer_open(window));
        assert!(window.try_find("button/primary/medium/rest").is_some());
    });

    // Search opens the folded drawer; clearing closes it; choosing a match
    // closes the drawer, clears search, and opens the page.
    click(cx, &mounted, SEARCH);
    type_text(cx, &mounted, "split");
    on(cx, &mounted, |window, _| {
        assert!(window.try_find(drawer::part::SURFACE).is_some());
        assert!(window.try_find("page/splitbutton").is_some());
    });

    on(cx, &mounted, |window, cx| window.press("escape", cx));
    settle(cx, &mounted);
    on(cx, &mounted, |window, _| {
        assert!(window.try_find(drawer::part::SURFACE).is_none());
    });

    click(cx, &mounted, SEARCH);
    type_text(cx, &mounted, "split");
    click(cx, &mounted, "page/splitbutton");
    on(cx, &mounted, |window, _| {
        assert!(window.try_find(drawer::part::SURFACE).is_none());
        assert!(window.try_find("splitbutton/primary/medium/rest").is_some());
    });
}
