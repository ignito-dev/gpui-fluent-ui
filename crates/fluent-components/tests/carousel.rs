//! UI integration tests for [`fluent_components::Carousel`].

mod common;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use common::{SMALL_WINDOW, announced, announced_node, mount, on};
use fluent_components::carousel::part;
use fluent_components::{Carousel, CarouselCard, CarouselNavLayout};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, InteractiveElement as _, IntoElement as _, ParentElement as _, Role,
    StatefulInteractiveElement as _, Styled as _, TestAppContext, div, point, px,
};

/// How the test's carousel is set up.
#[derive(Clone, Copy, Default)]
struct Setup {
    circular: bool,
    autoplay: Option<bool>,
    draggable: bool,
    interactive: bool,
}

/// What the application keeps: the page shown, every page the carousel
/// asked for, and every state the autoplay toggle was set to.
#[derive(Clone, Default)]
struct App {
    page: Rc<Cell<usize>>,
    asked: Rc<RefCell<Vec<usize>>>,
    toggled: Rc<RefCell<Vec<bool>>>,
    autoplay: Rc<Cell<bool>>,
}

const CARDS: usize = 4;

/// Mounts a 200px carousel `"carousel"` of four cards, named "Photos", which
/// shows the page the application keeps and moves to the page it asks for.
fn mount_carousel(cx: &mut TestAppContext, setup: Setup) -> (AnyWindowHandle, App) {
    let app = App::default();
    app.autoplay.set(setup.autoplay == Some(true));
    let window = mount(cx, SMALL_WINDOW, {
        let app = app.clone();
        move |_, _| {
            let (page, asked) = (app.page.clone(), app.asked.clone());
            let (autoplay, toggled) = (app.autoplay.clone(), app.toggled.clone());
            let carousel = Carousel::new("carousel")
                .w(px(200.))
                .accessibility_label("Photos")
                .circular(setup.circular)
                .draggable(setup.draggable)
                .active_index(app.page.get())
                .announcement(|index, total| format!("Photo {} of {total}", index + 1).into())
                .cards((0..CARDS).map(|index| {
                    let card = CarouselCard::new()
                        .accessibility_label(format!("Photo {}", index + 1))
                        .h(px(100.));
                    if setup.interactive {
                        card.child(fluent_components::Button::new("save").label("Save photo"))
                    } else {
                        card.child(div().size_full())
                    }
                }))
                .on_active_index_change(move |index, window, _| {
                    asked.borrow_mut().push(*index);
                    page.set(*index);
                    window.refresh();
                })
                .on_autoplay_change(move |on, window, _| {
                    toggled.borrow_mut().push(*on);
                    autoplay.set(*on);
                    window.refresh();
                });
            let carousel = match setup.autoplay {
                Some(_) => carousel.autoplay(app.autoplay.get()),
                None => carousel,
            };
            vec![carousel.into_any_element()]
        }
    });
    settle(cx, window);
    (window, app)
}

/// Draws frames until the carousel has measured itself and finished moving.
fn settle(cx: &mut TestAppContext, window: AnyWindowHandle) {
    for _ in 0..4 {
        cx.run_until_parked();
        on(cx, window, |window, cx| window.render_frame(cx));
        cx.executor().advance_clock(Duration::from_millis(500));
    }
    cx.run_until_parked();
    on(cx, window, |window, cx| window.render_frame(cx));
}

fn press(cx: &mut TestAppContext, window: AnyWindowHandle, key: &str) {
    on(cx, window, |window, cx| window.press(key, cx));
    settle(cx, window);
}

fn click(cx: &mut TestAppContext, window: AnyWindowHandle, id: impl Into<gpui_kit::ElementId>) {
    let id = id.into();
    on(cx, window, |window, cx| window.click(id, cx));
    settle(cx, window);
}

/// The 1-based number of the dot that has focus, if one has.
fn focused_dot(cx: &mut TestAppContext, window: AnyWindowHandle) -> Option<usize> {
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        (1..=CARDS).find(|&index| window.find(part::dot(index)).focused() == Some(true))
    })
}

/// Where card `index` (from 1) is across, from the carousel's left edge.
fn card_x(cx: &mut TestAppContext, window: AnyWindowHandle, index: usize) -> f32 {
    on(cx, window, |window, _| {
        let carousel = window.find("carousel").bounds();
        let card = window.find(part::card(index)).bounds();
        f32::from(card.origin.x - carousel.origin.x)
    })
}

#[gpui_kit::test]
fn a_carousel_is_a_region_of_tab_panels_with_a_tablist_of_its_pages(cx: &mut TestAppContext) {
    let (window, _) = mount_carousel(cx, Setup::default());
    on(cx, window, |window, _| {
        let region = window.find("carousel");
        assert_eq!(region.role(), Some(Role::Region));
        assert_eq!(region.label(), Some("Photos"));
        for index in 1..=CARDS {
            let card = window.find(part::card(index));
            if index == 1 {
                assert_eq!(card.role(), Some(Role::TabPanel));
                assert_eq!(card.label(), Some("Photo 1"));
            } else {
                assert_eq!(card.role(), None);
            }
            let dot = window.find(part::dot(index));
            assert_eq!(dot.role(), Some(Role::Tab));
            assert_eq!(dot.label(), Some(format!("{index} of {CARDS}").as_str()));
            assert_eq!(dot.selected(), Some(index == 1), "dot {index}");
        }
        let status = window.find(part::ANNOUNCEMENT);
        assert_eq!(status.role(), Some(Role::Status));
        assert_eq!(status.label(), Some("Photo 1 of 4"));
        assert_eq!(window.find(part::PREV).label(), Some("Previous page"));
        assert_eq!(window.find(part::NEXT).label(), Some("Next page"));
    });
    let nodes = announced(cx, window);
    let list = announced_node(&nodes, part::TABLIST);
    assert_eq!(list["role"], "TabList");
    // AccessKit counts places from 0 and reads the size from the list.
    assert_eq!(
        list["size_of_set"].as_u64(),
        Some(CARDS as u64),
        "the list says how many pages there are"
    );
    for place in 0..CARDS {
        let label = format!("{} of {CARDS}", place + 1);
        let aria = nodes
            .iter()
            .find(|(_, aria)| {
                aria["role"] == "Tab" && aria["label"].as_str() == Some(label.as_str())
            })
            .map(|(_, aria)| aria)
            .unwrap_or_else(|| panic!("no dot labelled {label:?}"));
        assert_eq!(
            aria["position_in_set"].as_u64(),
            Some(place as u64),
            "{label}"
        );
    }
}

#[gpui_kit::test]
fn an_empty_carousel_nav_still_reports_size_of_set_zero(cx: &mut TestAppContext) {
    use fluent_components::CarouselNav;

    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![CarouselNav::new("empty-nav", 0).into_any_element()]
    });
    let nodes = announced(cx, window);
    let list = announced_node(&nodes, part::TABLIST);
    assert_eq!(list["role"], "TabList");
    assert_eq!(list["size_of_set"].as_u64(), Some(0));
}

#[gpui_kit::test]
fn a_dot_asks_for_its_page_and_the_cards_move_to_it(cx: &mut TestAppContext) {
    let (window, app) = mount_carousel(cx, Setup::default());
    assert_eq!(card_x(cx, window, 1), 0.);
    click(cx, window, part::dot(3));
    assert_eq!(*app.asked.borrow(), vec![2]);
    assert_eq!(card_x(cx, window, 3), 0.);
    assert_eq!(card_x(cx, window, 1), -400.);
    on(cx, window, |window, _| {
        assert_eq!(window.find(part::dot(3)).selected(), Some(true));
        assert_eq!(
            window.find(part::ANNOUNCEMENT).label(),
            Some("Photo 3 of 4")
        );
    });
}

#[gpui_kit::test]
fn the_arrows_move_focus_between_the_dots_without_changing_the_page(cx: &mut TestAppContext) {
    let (window, app) = mount_carousel(cx, Setup::default());
    // The previous button is disabled on the first page, so Tab comes to the
    // selected dot first.
    press(cx, window, "tab");
    assert_eq!(focused_dot(cx, window), Some(1));
    press(cx, window, "right");
    press(cx, window, "right");
    assert_eq!(focused_dot(cx, window), Some(3));
    assert!(app.asked.borrow().is_empty());
    press(cx, window, "enter");
    assert_eq!(*app.asked.borrow(), vec![2]);
    press(cx, window, "right");
    press(cx, window, "space");
    assert_eq!(*app.asked.borrow(), vec![2, 3]);
}

#[gpui_kit::test]
fn the_arrows_stop_at_the_first_and_the_last_dot(cx: &mut TestAppContext) {
    let (window, _) = mount_carousel(cx, Setup::default());
    press(cx, window, "tab");
    press(cx, window, "left");
    assert_eq!(focused_dot(cx, window), Some(1));
    press(cx, window, "end");
    assert_eq!(focused_dot(cx, window), Some(CARDS));
    press(cx, window, "right");
    assert_eq!(focused_dot(cx, window), Some(CARDS));
}

#[gpui_kit::test]
fn previous_and_next_step_a_page_and_are_disabled_at_the_ends(cx: &mut TestAppContext) {
    let (window, app) = mount_carousel(cx, Setup::default());
    on(cx, window, |window, _| {
        assert_eq!(window.find(part::PREV).disabled(), Some(true));
        assert_ne!(window.find(part::NEXT).disabled(), Some(true));
    });
    for _ in 0..CARDS {
        click(cx, window, part::NEXT);
    }
    // The fourth click is on a disabled button.
    assert_eq!(*app.asked.borrow(), vec![1, 2, 3]);
    on(cx, window, |window, _| {
        assert_eq!(window.find(part::NEXT).disabled(), Some(true));
        assert_ne!(window.find(part::PREV).disabled(), Some(true));
    });
    click(cx, window, part::PREV);
    assert_eq!(*app.asked.borrow(), vec![1, 2, 3, 2]);
}

#[gpui_kit::test]
fn a_circular_carousel_goes_round(cx: &mut TestAppContext) {
    let (window, app) = mount_carousel(
        cx,
        Setup {
            circular: true,
            ..Setup::default()
        },
    );
    on(cx, window, |window, _| {
        assert_ne!(window.find(part::PREV).disabled(), Some(true));
    });
    click(cx, window, part::PREV);
    assert_eq!(*app.asked.borrow(), vec![CARDS - 1]);
    // The last card comes in from the left, and the first is after it.
    assert_eq!(card_x(cx, window, CARDS), 0.);
    assert_eq!(card_x(cx, window, 1), 200.);
    click(cx, window, part::NEXT);
    assert_eq!(*app.asked.borrow(), vec![CARDS - 1, 0]);
    assert_eq!(card_x(cx, window, 1), 0.);
}

#[gpui_kit::test]
fn autoplay_asks_for_the_next_page_until_the_pointer_is_over_the_cards(cx: &mut TestAppContext) {
    let (window, app) = mount_carousel(
        cx,
        Setup {
            circular: true,
            autoplay: Some(true),
            ..Setup::default()
        },
    );
    let asked_before = app.asked.borrow().len();
    cx.executor().advance_clock(Duration::from_millis(4000));
    settle(cx, window);
    assert_eq!(app.asked.borrow()[asked_before..].first(), Some(&1));
    on(cx, window, |window, cx| window.hover(part::VIEWPORT, cx));
    settle(cx, window);
    let held = app.asked.borrow().len();
    cx.executor().advance_clock(Duration::from_millis(10_000));
    settle(cx, window);
    assert_eq!(app.asked.borrow().len(), held, "held while hovered");
}

#[gpui_kit::test]
fn the_autoplay_toggle_offers_the_other_state(cx: &mut TestAppContext) {
    let (window, app) = mount_carousel(
        cx,
        Setup {
            autoplay: Some(false),
            ..Setup::default()
        },
    );
    on(cx, window, |window, _| {
        assert_eq!(window.find(part::AUTOPLAY).label(), Some("Autoplay"));
    });
    click(cx, window, part::AUTOPLAY);
    assert_eq!(*app.toggled.borrow(), vec![true]);
    click(cx, window, part::AUTOPLAY);
    assert_eq!(*app.toggled.borrow(), vec![true, false]);
    // Off, nothing moves on its own.
    cx.executor().advance_clock(Duration::from_millis(10_000));
    settle(cx, window);
    assert!(app.asked.borrow().is_empty());
}

#[gpui_kit::test]
fn dragging_the_cards_asks_for_the_page_they_are_dragged_to(cx: &mut TestAppContext) {
    let (window, app) = mount_carousel(
        cx,
        Setup {
            draggable: true,
            ..Setup::default()
        },
    );
    on(cx, window, |window, cx| {
        let viewport = window.find(part::VIEWPORT).bounds();
        let middle = viewport.center();
        window.drag(middle, point(middle.x - px(120.), middle.y), cx);
    });
    settle(cx, window);
    assert_eq!(*app.asked.borrow(), vec![1]);
    assert_eq!(card_x(cx, window, 2), 0.);
}

#[gpui_kit::test]
fn a_carousel_that_is_not_draggable_ignores_a_drag(cx: &mut TestAppContext) {
    let (window, app) = mount_carousel(cx, Setup::default());
    on(cx, window, |window, cx| {
        let viewport = window.find(part::VIEWPORT).bounds();
        let middle = viewport.center();
        window.drag(middle, point(middle.x - px(120.), middle.y), cx);
    });
    settle(cx, window);
    assert!(app.asked.borrow().is_empty());
}

#[gpui_kit::test]
fn a_click_on_a_control_does_not_reach_what_the_carousel_is_in(cx: &mut TestAppContext) {
    let outer = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let outer = outer.clone();
        move |_, _| {
            let outer = outer.clone();
            vec![
                div()
                    .id("row")
                    .on_click(move |_, _, _| outer.set(outer.get() + 1))
                    .child(
                        Carousel::new("carousel")
                            .w(px(200.))
                            .with_nav_layout(CarouselNavLayout::Inline)
                            .on_active_index_change(|_, _, _| {})
                            .cards((0..3).map(|_| CarouselCard::new().h(px(50.)))),
                    )
                    .into_any_element(),
            ]
        }
    });
    settle(cx, window);
    click(cx, window, part::dot(2));
    click(cx, window, part::NEXT);
    assert_eq!(outer.get(), 0);
}

#[gpui_kit::test]
fn rtl_mirrors_carousel_nav_dots_card_strip_and_drag(cx: &mut TestAppContext) {
    let (window, app) = mount_carousel(
        cx,
        Setup {
            draggable: true,
            autoplay: Some(false),
            ..Setup::default()
        },
    );
    cx.update(|cx| {
        gpui_kit::base::LayoutDirection::set_global(gpui_kit::base::LayoutDirection::Rtl, cx)
    });
    settle(cx, window);

    on(cx, window, |window, _| {
        // Nav row: autoplay and prev on the right, dots right-to-left, next on the left.
        let prev = window.find(part::PREV).bounds();
        let next = window.find(part::NEXT).bounds();
        let autoplay = window.find(part::AUTOPLAY).bounds();
        assert!(
            autoplay.left() >= prev.right() && prev.left() > next.right(),
            "RTL nav order: autoplay={autoplay:?}, prev={prev:?}, next={next:?}"
        );

        let dot1 = window.find(part::dot(1)).bounds();
        let dot2 = window.find(part::dot(2)).bounds();
        let dot4 = window.find(part::dot(4)).bounds();
        assert!(
            dot1.left() > dot2.left() && dot2.left() > dot4.left(),
            "RTL dots: dot1={dot1:?}, dot2={dot2:?}, dot4={dot4:?}"
        );

        // Card strip starts from the right and overflows to the left:
        // card 1 sits in the viewport, card 2 sits to the LEFT of card 1.
        let viewport = window.find(part::VIEWPORT).bounds();
        let c1 = window.find(part::card(1)).bounds();
        let c2 = window.find(part::card(2)).bounds();
        assert_eq!(c1.origin.x, viewport.origin.x);
        assert!(
            c2.right() <= c1.left(),
            "card 2 ({c2:?}) should sit to the left of card 1 ({c1:?}) in RTL"
        );
    });

    // Dragging rightward (+120px) pulls card 2 from the left into view (advancing to page 1).
    on(cx, window, |window, cx| {
        let viewport = window.find(part::VIEWPORT).bounds();
        let middle = viewport.center();
        window.drag(middle, point(middle.x + px(120.), middle.y), cx);
    });
    settle(cx, window);
    assert_eq!(*app.asked.borrow(), vec![1]);
    assert_eq!(card_x(cx, window, 2), 0.);
}

#[gpui_kit::test]
fn keyboard_entry_stops_the_pending_timer_until_explicit_restart(cx: &mut TestAppContext) {
    let (window, app) = mount_carousel(
        cx,
        Setup {
            autoplay: Some(true),
            interactive: true,
            ..Setup::default()
        },
    );
    common::activate(cx, window);
    // settle has already advanced two seconds of the four-second interval.
    cx.executor().advance_clock(Duration::from_millis(1999));
    on(cx, window, |window, cx| window.press("tab", cx));
    cx.executor().advance_clock(Duration::from_millis(1));
    settle(cx, window);
    assert_eq!(*app.toggled.borrow(), [false]);
    assert!(app.asked.borrow().is_empty());
    on(cx, window, |window, _| {
        assert_eq!(window.find("save").focused(), Some(true));
    });
    on(cx, window, |window, cx| window.blur(cx));
    settle(cx, window);
    cx.executor().advance_clock(Duration::from_secs(8));
    assert!(app.asked.borrow().is_empty());

    press(cx, window, "tab");
    press(cx, window, "tab");
    press(cx, window, "space");
    assert_eq!(*app.toggled.borrow(), [false, true]);
    cx.executor().advance_clock(Duration::from_secs(3));
    cx.run_until_parked();
    assert_eq!(*app.asked.borrow(), [1]);
}

#[gpui_kit::test]
fn only_visible_cards_are_tab_stops_and_announced(cx: &mut TestAppContext) {
    use fluent_components::{Button, CarouselMotion};

    for motion in [CarouselMotion::Slide, CarouselMotion::Fade] {
        let page = Rc::new(Cell::new(0));
        let window = mount(cx, SMALL_WINDOW, {
            let page = page.clone();
            move |_, _| {
                let carousel = Carousel::new("interactive")
                    .w(px(200.))
                    .with_motion(motion)
                    .active_index(page.get())
                    .cards(["One", "Two", "Three", "Four"].map(|name| {
                        CarouselCard::new()
                            .accessibility_label(name)
                            .auto_size(true)
                            .w(px(100.))
                            .child(Button::new(name).label(name))
                    }));
                vec![carousel.into_any_element()]
            }
        });
        settle(cx, window);
        for (index, shown) in [["One", "Two"], ["Three", "Four"]].into_iter().enumerate() {
            page.set(index);
            on(cx, window, |window, _| window.refresh());
            settle(cx, window);
            if index != 0 {
                on(cx, window, |window, _| {
                    assert_eq!(window.find(part::PREV).focused(), Some(true));
                });
            }
            let tree = announced(cx, window);
            for role in ["TabPanel", "Button"] {
                let mut labels: Vec<_> = tree
                    .iter()
                    .filter(|(_, node)| node["role"] == role)
                    .filter_map(|(_, node)| node["label"].as_str())
                    .filter(|label| ["One", "Two", "Three", "Four"].contains(label))
                    .collect();
                labels.sort_unstable();
                let mut expected = shown;
                expected.sort_unstable();
                assert_eq!(labels, expected, "{motion:?} {role}");
            }
            on(cx, window, |window, cx| window.blur(cx));
            settle(cx, window);
            for label in shown {
                press(cx, window, "tab");
                on(cx, window, |window, _| {
                    assert_eq!(window.find(label).focused(), Some(true))
                });
            }
            press(cx, window, "tab");
            on(cx, window, |window, _| {
                let next = if index == 0 {
                    part::dot(1)
                } else {
                    part::PREV.into()
                };
                assert_eq!(window.find(next).focused(), Some(true));
            });
            press(cx, window, "shift-tab");
            on(cx, window, |window, _| {
                assert_eq!(window.find(shown[1]).focused(), Some(true))
            });
        }
        on(cx, window, |window, _| window.remove_window());
    }
}

#[gpui_kit::test]
fn nested_carousels_keep_hidden_actions_out_of_each_host(cx: &mut TestAppContext) {
    use fluent_components::Button;
    use gpui_kit::{
        AppContext as _, Context, IntoElement, Render, StyleRefinement, Window, deferred,
        uniform_list,
    };

    struct Slides(&'static str);

    impl Render for Slides {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Carousel::new("hosted")
                .accessibility_label(self.0)
                .w(px(200.))
                .cards([
                    CarouselCard::new()
                        .accessibility_label(self.0)
                        .child(Button::new(self.0).label(self.0).disabled(true)),
                    CarouselCard::new()
                        .accessibility_label("Offscreen")
                        .child(Button::new("hidden-action").label("Hidden")),
                ])
        }
    }

    let cached = cx.new(|_| Slides("Cached"));
    let row = cx.new(|_| Slides("Row"));
    let overlay = cx.new(|_| Slides("Overlay"));
    let window = mount(cx, SMALL_WINDOW, move |_, _| {
        let row = row.clone();
        vec![
            cached
                .clone()
                .cached(StyleRefinement::default().w(px(240.)).h(px(100.)))
                .into_any_element(),
            uniform_list("rows", 1, move |range, _, _| {
                range.map(|_| row.clone()).collect()
            })
            .w(px(240.))
            .h(px(100.))
            .into_any_element(),
            deferred(overlay.clone()).into_any_element(),
        ]
    });
    for _ in 0..2 {
        on(cx, window, |window, _| {
            assert!(window.find_all("hidden-action").is_empty());
            for id in ["Cached", "Row", "Overlay"] {
                assert_eq!(window.find(id).disabled(), Some(true));
            }
        });
        let tree = announced(cx, window);
        let mut panels: Vec<_> = tree
            .iter()
            .filter(|(_, node)| node["role"] == "TabPanel")
            .filter_map(|(_, node)| node["label"].as_str())
            .collect();
        panels.sort_unstable();
        assert_eq!(panels, ["Cached", "Overlay", "Row"]);
        settle(cx, window);
    }
}

#[gpui_kit::test]
fn leaving_ends_a_keyboard_restart_even_before_the_reentry_frame(cx: &mut TestAppContext) {
    let (window, app) = mount_carousel(
        cx,
        Setup {
            autoplay: Some(false),
            ..Setup::default()
        },
    );
    common::activate(cx, window);
    press(cx, window, "tab");
    press(cx, window, "space");
    assert_eq!(*app.toggled.borrow(), [true]);
    on(cx, window, |window, cx| {
        window.blur(cx);
        window.render_frame(cx);
    });
    // Re-enter just before expiry, without rendering another focus event.
    cx.executor().advance_clock(Duration::from_millis(1999));
    on(cx, window, |window, cx| window.focus_next(cx));
    cx.executor().advance_clock(Duration::from_millis(1));
    cx.run_until_parked();
    assert!(app.asked.borrow().is_empty());
    settle(cx, window);
    assert_eq!(*app.toggled.borrow(), [true, false]);
}

#[gpui_kit::test]
fn keyboard_navigation_after_pointer_start_stops_rotation(cx: &mut TestAppContext) {
    let (window, app) = mount_carousel(
        cx,
        Setup {
            autoplay: Some(false),
            ..Setup::default()
        },
    );
    common::activate(cx, window);
    click(cx, window, part::AUTOPLAY);
    on(cx, window, |window, cx| {
        if window.find(part::AUTOPLAY).focused() != Some(true) {
            window.focus_next(cx);
            window.render_frame(cx);
        }
        assert_eq!(window.find(part::AUTOPLAY).focused(), Some(true));
    });
    press(cx, window, "tab");
    assert_eq!(*app.toggled.borrow(), [true, false]);
    assert!(app.asked.borrow().is_empty());
}

#[gpui_kit::test]
fn single_page_overflow_returns_focus_to_the_region(cx: &mut TestAppContext) {
    use fluent_components::{Button, CarouselAlign};
    let width = Rc::new(Cell::new(200.));
    let window = mount(cx, SMALL_WINDOW, {
        let width = width.clone();
        move |_, _| {
            let carousel = Carousel::new("grouped")
                .w(px(width.get()))
                .group_size(2)
                .with_align(CarouselAlign::Start)
                .cards(["One", "Two"].map(|label| {
                    CarouselCard::new()
                        .auto_size(true)
                        .w(px(100.))
                        .child(Button::new(label).label(label))
                }));
            vec![carousel.into_any_element()]
        }
    });
    settle(cx, window);
    press(cx, window, "tab");
    press(cx, window, "tab");
    on(cx, window, |window, _| {
        assert_eq!(window.find("Two").focused(), Some(true));
        width.set(100.);
        window.refresh();
    });
    settle(cx, window);
    on(cx, window, |window, _| {
        assert!(window.find_all("Two").is_empty());
        assert_eq!(window.find("grouped").focused(), Some(true));
    });
}

#[gpui_kit::test]
fn removing_the_focused_card_transfers_focus_to_navigation(cx: &mut TestAppContext) {
    use fluent_components::Button;

    let count = Rc::new(Cell::new(3));
    let window = mount(cx, SMALL_WINDOW, {
        let count = count.clone();
        move |_, _| {
            let carousel = Carousel::new("photos")
                .w(px(200.))
                .active_index(count.get() - 1)
                .cards(
                    (0..count.get())
                        .map(|i| CarouselCard::new().child(Button::new(("save", i)).label("Save"))),
                );
            vec![carousel.into_any_element()]
        }
    });
    settle(cx, window);
    press(cx, window, "tab");
    on(cx, window, |window, _| {
        assert_eq!(window.find(("save", 2usize)).focused(), Some(true));
        count.set(2);
        window.refresh();
    });
    settle(cx, window);
    on(cx, window, |window, _| {
        assert_eq!(window.find(part::PREV).focused(), Some(true));
    });
}
