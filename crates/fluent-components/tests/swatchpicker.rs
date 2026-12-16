//! UI integration tests for [`fluent_components::SwatchPicker`].

mod advanced;
mod common;

use std::cell::RefCell;
use std::rc::Rc;

use advanced::measured;
use common::{SMALL_WINDOW, announced, bounds_of, mount, on};
use fluent_components::swatchpicker::part;
use fluent_components::{
    Button, Swatch, SwatchPicker, SwatchPickerFocusMode, SwatchPickerLayout, SwatchShape,
    SwatchSize, SwatchSpacing,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, InteractiveElement as _, IntoElement as _, ParentElement as _, Role,
    StatefulInteractiveElement as _, TestAppContext, div, rgb,
};

/// Every value the picker's `on_change` was called with.
type Changes = Rc<RefCell<Vec<String>>>;

/// The colours of the pickers here, as their values.
const COLORS: [u32; 6] = [0xb3dbf2, 0xa3b2e8, 0x00b053, 0xffc12e, 0xe3008c, 0x1a3157];

/// A swatch of `COLORS[index]`, valued by its colour.
fn swatch(index: usize) -> Swatch {
    let color = COLORS[index];
    Swatch::color(format!("{color:06X}"), rgb(color))
}

/// How a test's picker is set up.
#[derive(Clone, Copy)]
struct Setup {
    layout: SwatchPickerLayout,
    focus_mode: SwatchPickerFocusMode,
    /// The index of the swatch the application has chosen.
    selected: Option<usize>,
    /// The index of a disabled swatch.
    disabled: Option<usize>,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            layout: SwatchPickerLayout::Row,
            focus_mode: SwatchPickerFocusMode::Arrow,
            selected: None,
            disabled: None,
        }
    }
}

/// Mounts a button, `"before"`, a picker of the six colours, `"colors"`,
/// named "Text colour", and a button, `"after"`. The picker keeps the
/// choice it is given: the application decides.
fn mount_picker(cx: &mut TestAppContext, setup: Setup) -> (AnyWindowHandle, Changes) {
    let changes: Changes = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let changes = changes.clone();
        move |_, _| {
            let changes = changes.clone();
            let swatches = (0..COLORS.len()).map(|index| {
                let swatch = swatch(index);
                if setup.disabled == Some(index) {
                    swatch.disabled(true)
                } else {
                    swatch
                }
            });
            vec![
                Button::new("before").label("Before").into_any_element(),
                SwatchPicker::new("colors")
                    .accessibility_label("Text colour")
                    .with_layout(setup.layout)
                    .with_focus_mode(setup.focus_mode)
                    .when_some(
                        setup.selected.map(|index| format!("{:06X}", COLORS[index])),
                        |picker, value| picker.selected_value(value),
                    )
                    .swatches(swatches)
                    .on_change(move |value, _, _| changes.borrow_mut().push(value.to_string()))
                    .into_any_element(),
                Button::new("after").label("After").into_any_element(),
            ]
        }
    });
    (window, changes)
}

fn press(cx: &mut TestAppContext, window: AnyWindowHandle, key: &str) {
    on(cx, window, |window, cx| window.press(key, cx));
    cx.run_until_parked();
}

/// The 1-based number of the swatch that has focus, if one has.
fn focused(cx: &mut TestAppContext, window: AnyWindowHandle) -> Option<usize> {
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        (1..=COLORS.len()).find(|&index| window.find(part::swatch(index)).focused() == Some(true))
    })
}

/// Tabs from the button before the picker into it.
fn tab_in(cx: &mut TestAppContext, window: AnyWindowHandle) {
    press(cx, window, "tab");
    press(cx, window, "tab");
}

#[gpui_kit::test]
fn a_row_is_a_radio_group_of_its_swatches(cx: &mut TestAppContext) {
    let (window, _) = mount_picker(
        cx,
        Setup {
            selected: Some(2),
            disabled: Some(4),
            ..Setup::default()
        },
    );
    on(cx, window, |window, _| {
        let group = window.find("colors");
        assert_eq!(group.role(), Some(Role::RadioGroup));
        assert_eq!(group.label(), Some("Text colour"));
        for index in 1..=COLORS.len() {
            let radio = window.find(part::swatch(index));
            assert_eq!(radio.role(), Some(Role::RadioButton), "swatch {index}");
            assert_eq!(radio.checked(), Some(index == 3), "swatch {index}");
            assert_eq!(
                radio.label(),
                Some(format!("{:06X}", COLORS[index - 1]).as_str())
            );
            assert_eq!(
                radio.disabled().unwrap_or(false),
                index == 5,
                "swatch {index}"
            );
        }
    });
}

// AccessKit counts places from 0, and the platforms add one.
#[gpui_kit::test]
fn a_screen_reader_hears_each_swatchs_place_in_the_row(cx: &mut TestAppContext) {
    let (window, _) = mount_picker(cx, Setup::default());
    let nodes = announced(cx, window);
    // The platforms read the set's size from the group.
    let groups: Vec<_> = nodes
        .iter()
        .filter(|(_, aria)| aria["role"] == "RadioGroup")
        .collect();
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].1["label"], "Text colour");
    assert_eq!(
        groups[0].1["size_of_set"].as_u64(),
        Some(COLORS.len() as u64)
    );
    let mut places: Vec<u64> = nodes
        .iter()
        .filter(|(_, aria)| aria["role"] == "RadioButton")
        .map(|(_, aria)| {
            assert_eq!(aria["size_of_set"].as_u64(), Some(COLORS.len() as u64));
            aria["position_in_set"]
                .as_u64()
                .expect("a radio has a place")
        })
        .collect();
    places.sort_unstable();
    assert_eq!(places, (0..COLORS.len() as u64).collect::<Vec<_>>());
}

#[gpui_kit::test]
fn a_grid_is_rows_of_cells_and_says_which_is_chosen(cx: &mut TestAppContext) {
    let (window, _) = mount_picker(
        cx,
        Setup {
            layout: SwatchPickerLayout::Grid { columns: 3 },
            selected: Some(4),
            ..Setup::default()
        },
    );
    on(cx, window, |window, _| {
        assert_eq!(window.find("colors").role(), Some(Role::Grid));
        assert_eq!(window.find(part::row(1)).role(), Some(Role::Row));
        assert_eq!(window.find(part::row(2)).role(), Some(Role::Row));
        assert!(window.try_find(part::row(3)).is_none());
        for index in 1..=COLORS.len() {
            let cell = window.find(part::swatch(index));
            assert_eq!(cell.role(), Some(Role::GridCell), "swatch {index}");
            assert_eq!(cell.selected(), Some(index == 5), "swatch {index}");
        }
        // The fourth swatch begins the second row.
        let first = bounds_of(window, part::swatch(1));
        let fourth = bounds_of(window, part::swatch(4));
        assert_eq!(fourth.origin.x, first.origin.x);
        assert!(fourth.origin.y > first.origin.y);
    });
}

#[gpui_kit::test]
fn clicking_a_swatch_offers_its_value_and_keeps_the_choice_the_application_makes(
    cx: &mut TestAppContext,
) {
    let (window, changes) = mount_picker(
        cx,
        Setup {
            selected: Some(0),
            ..Setup::default()
        },
    );
    on(cx, window, |window, cx| window.click(part::swatch(4), cx));
    cx.run_until_parked();
    assert_eq!(*changes.borrow(), ["FFC12E"]);
    // The application did not take it: the first is still chosen.
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find(part::swatch(1)).checked(), Some(true));
        assert_eq!(window.find(part::swatch(4)).checked(), Some(false));
    });
}

#[gpui_kit::test]
fn a_disabled_swatch_cannot_be_chosen(cx: &mut TestAppContext) {
    let (window, changes) = mount_picker(
        cx,
        Setup {
            disabled: Some(1),
            ..Setup::default()
        },
    );
    on(cx, window, |window, cx| window.click(part::swatch(2), cx));
    cx.run_until_parked();
    assert!(changes.borrow().is_empty());
    on(cx, window, |window, _| {
        assert!(window.try_find(part::DISABLED_ICON).is_some());
    });
}

#[gpui_kit::test]
fn a_click_on_a_swatch_does_not_reach_what_the_picker_is_in(cx: &mut TestAppContext) {
    let changes: Changes = Rc::default();
    let outer: Rc<RefCell<usize>> = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let changes = changes.clone();
        let outer = outer.clone();
        move |_, _| {
            let changes = changes.clone();
            let outer = outer.clone();
            vec![
                div()
                    .id("card")
                    .on_click(move |_, _, _| *outer.borrow_mut() += 1)
                    .child(
                        SwatchPicker::new("colors")
                            .swatches((0..3).map(swatch))
                            .on_change(move |value, _, _| {
                                changes.borrow_mut().push(value.to_string())
                            }),
                    )
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| window.click(part::swatch(2), cx));
    cx.run_until_parked();
    assert_eq!(*changes.borrow(), ["A3B2E8"]);
    assert_eq!(*outer.borrow(), 0);
}

#[gpui_kit::test]
fn the_picker_is_one_tab_stop(cx: &mut TestAppContext) {
    let (window, _) = mount_picker(cx, Setup::default());
    tab_in(cx, window);
    // Nothing is chosen: the first swatch takes focus.
    assert_eq!(focused(cx, window), Some(1));
    press(cx, window, "tab");
    on(cx, window, |window, _| {
        assert_eq!(window.find("after").focused(), Some(true));
    });
}

#[gpui_kit::test]
fn the_arrows_move_focus_without_choosing_and_wrap_round(cx: &mut TestAppContext) {
    let (window, changes) = mount_picker(cx, Setup::default());
    tab_in(cx, window);
    press(cx, window, "right");
    assert_eq!(focused(cx, window), Some(2));
    press(cx, window, "down");
    assert_eq!(focused(cx, window), Some(3));
    press(cx, window, "left");
    press(cx, window, "up");
    assert_eq!(focused(cx, window), Some(1));
    // From the first, Left goes round to the last.
    press(cx, window, "left");
    assert_eq!(focused(cx, window), Some(COLORS.len()));
    press(cx, window, "right");
    assert_eq!(focused(cx, window), Some(1));
    press(cx, window, "end");
    assert_eq!(focused(cx, window), Some(COLORS.len()));
    press(cx, window, "home");
    assert_eq!(focused(cx, window), Some(1));
    assert!(changes.borrow().is_empty());
}

#[gpui_kit::test]
fn enter_and_space_offer_the_focused_swatch(cx: &mut TestAppContext) {
    let (window, changes) = mount_picker(cx, Setup::default());
    tab_in(cx, window);
    press(cx, window, "right");
    press(cx, window, "enter");
    press(cx, window, "right");
    press(cx, window, "space");
    assert_eq!(*changes.borrow(), ["A3B2E8", "00B053"]);
}

#[gpui_kit::test]
fn the_arrows_pass_over_a_disabled_swatch(cx: &mut TestAppContext) {
    let (window, _) = mount_picker(
        cx,
        Setup {
            disabled: Some(1),
            ..Setup::default()
        },
    );
    tab_in(cx, window);
    press(cx, window, "right");
    assert_eq!(focused(cx, window), Some(3));
    press(cx, window, "left");
    assert_eq!(focused(cx, window), Some(1));
}

#[gpui_kit::test]
fn the_tab_stop_comes_back_to_the_swatch_last_focused(cx: &mut TestAppContext) {
    let (window, _) = mount_picker(
        cx,
        Setup {
            selected: Some(1),
            ..Setup::default()
        },
    );
    tab_in(cx, window);
    // As Fluent's: the first swatch, until one has had focus, though the
    // second is chosen.
    assert_eq!(focused(cx, window), Some(1));
    press(cx, window, "right");
    press(cx, window, "right");
    press(cx, window, "tab");
    press(cx, window, "shift-tab");
    assert_eq!(focused(cx, window), Some(3));
}

#[gpui_kit::test]
fn in_a_grid_up_and_down_move_by_a_row(cx: &mut TestAppContext) {
    let (window, _) = mount_picker(
        cx,
        Setup {
            layout: SwatchPickerLayout::Grid { columns: 3 },
            ..Setup::default()
        },
    );
    tab_in(cx, window);
    press(cx, window, "right");
    press(cx, window, "down");
    assert_eq!(focused(cx, window), Some(5));
    press(cx, window, "up");
    assert_eq!(focused(cx, window), Some(2));
    // Left and Right run on in reading order, from one row into the next.
    press(cx, window, "right");
    press(cx, window, "right");
    assert_eq!(focused(cx, window), Some(4));
}

#[gpui_kit::test]
fn in_tab_mode_every_swatch_is_a_tab_stop_and_the_arrows_do_nothing(cx: &mut TestAppContext) {
    let (window, _) = mount_picker(
        cx,
        Setup {
            focus_mode: SwatchPickerFocusMode::Tab,
            ..Setup::default()
        },
    );
    tab_in(cx, window);
    assert_eq!(focused(cx, window), Some(1));
    press(cx, window, "right");
    assert_eq!(focused(cx, window), Some(1));
    press(cx, window, "tab");
    assert_eq!(focused(cx, window), Some(2));
}

/// The swatches are where the reference has them, at every size and
/// spacing.
#[gpui_kit::test]
fn every_size_and_spacing_is_laid_out_as_the_references(cx: &mut TestAppContext) {
    for (size, name) in [
        (SwatchSize::ExtraSmall, "extra-small"),
        (SwatchSize::Small, "small"),
        (SwatchSize::Medium, "medium"),
        (SwatchSize::Large, "large"),
    ] {
        let window = mount(cx, SMALL_WINDOW, move |_, _| {
            vec![
                SwatchPicker::new("colors")
                    .with_swatch_size(size)
                    .swatches((0..COLORS.len()).map(swatch))
                    .into_any_element(),
            ]
        });
        let case = measured(&format!("swatchpicker/color/{name}/rest"));
        on(cx, window, |window, _| {
            assert_eq!(
                bounds_of(window, part::swatch(1)).size,
                case.size(),
                "{name}"
            );
        });
    }
    for (spacing, name) in [
        (SwatchSpacing::Medium, "medium"),
        (SwatchSpacing::Small, "small"),
    ] {
        let window = mount(cx, SMALL_WINDOW, move |_, _| {
            vec![
                SwatchPicker::new("colors")
                    .with_layout(SwatchPickerLayout::Grid { columns: 3 })
                    .with_spacing(spacing)
                    .with_shape(SwatchShape::Square)
                    .swatches((0..COLORS.len()).chain(0..3).map(swatch))
                    .into_any_element(),
            ]
        });
        let case = measured(&format!("swatchpicker/grid/{name}"));
        on(cx, window, |window, _| {
            let picker = bounds_of(window, "colors");
            assert_eq!(picker.size, case.size(), "{name}");
            for index in 1..=9 {
                let mut cell = bounds_of(window, part::swatch(index));
                cell.origin -= picker.origin;
                assert_eq!(cell, case.part(&format!("swatch{index}")), "{name} {index}");
            }
        });
    }
}

#[gpui_kit::test]
fn rtl_mirrors_swatch_picker_row_grid_and_arrows(cx: &mut TestAppContext) {
    let measure = |cx: &mut TestAppContext, dir: gpui_kit::base::LayoutDirection| {
        cx.update(|cx| gpui_kit::base::LayoutDirection::set_global(dir, cx));
        let row_win = mount(cx, SMALL_WINDOW, |_, _| {
            vec![
                SwatchPicker::new("row")
                    .swatches((0..3).map(swatch))
                    .into_any_element(),
            ]
        });
        let row = on(cx, row_win, |window, _| {
            (
                bounds_of(window, part::swatch(1)),
                bounds_of(window, part::swatch(2)),
                bounds_of(window, part::swatch(3)),
            )
        });
        let grid_win = mount(cx, SMALL_WINDOW, |_, _| {
            vec![
                SwatchPicker::new("grid")
                    .with_layout(SwatchPickerLayout::Grid { columns: 3 })
                    .swatches((0..6).map(swatch))
                    .into_any_element(),
            ]
        });
        let grid = on(cx, grid_win, |window, _| {
            (
                bounds_of(window, part::swatch(1)),
                bounds_of(window, part::swatch(2)),
                bounds_of(window, part::swatch(3)),
            )
        });
        (row, grid, row_win)
    };

    let ((ltr_r1, ltr_r2, ltr_r3), (ltr_g1, ltr_g2, ltr_g3), _) =
        measure(cx, gpui_kit::base::LayoutDirection::Ltr);
    let ((rtl_r1, rtl_r2, rtl_r3), (rtl_g1, rtl_g2, rtl_g3), rtl_row_win) =
        measure(cx, gpui_kit::base::LayoutDirection::Rtl);

    assert!(ltr_r1.right() <= ltr_r2.left() && ltr_r2.right() <= ltr_r3.left());
    assert!(ltr_g1.right() <= ltr_g2.left() && ltr_g2.right() <= ltr_g3.left());

    assert!(
        rtl_r3.right() <= rtl_r2.left() && rtl_r2.right() <= rtl_r1.left(),
        "SwatchPicker horizontal row should run right-to-left in RTL"
    );
    assert!(
        rtl_g3.right() <= rtl_g2.left() && rtl_g2.right() <= rtl_g1.left(),
        "SwatchPicker grid rows should run right-to-left in RTL"
    );

    // Left arrow moves visually left (swatch 1 -> swatch 2 -> swatch 3).
    on(cx, rtl_row_win, |window, cx| {
        window.press("tab", cx);
        assert_eq!(window.find(part::swatch(1)).focused(), Some(true));
        window.press("left", cx);
        assert_eq!(window.find(part::swatch(2)).focused(), Some(true));
        window.press("right", cx);
        assert_eq!(window.find(part::swatch(1)).focused(), Some(true));
    });
}
