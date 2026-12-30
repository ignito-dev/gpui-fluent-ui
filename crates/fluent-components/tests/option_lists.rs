//! The open lists of the controls to choose from, side by side: Dropdown,
//! Combobox, Select, AutoSuggestBox, TagPicker and FontPicker.
//!
//! Each control has tests of its own. These are of what the lists share: the
//! gap between their rows, which a small list of a compact application does
//! not have, and what depends on it.

mod common;

use std::{cell::RefCell, rc::Rc};

use common::{
    SMALL_WINDOW, assert_list_at_end, assert_list_at_start, assert_option_ring_is_whole, bounds_of,
    mount, on, painted_boxes, scrollbar_thumb,
};
use fluent_components::dropdown::part;
use fluent_components::{
    AutoSuggestBoxState, ComboboxState, DropdownState, FluentSize, FontPickerState, ListboxGroup,
    ListboxOption, Sizable, TagPickerOption, TagPickerOptionGroup, TagPickerState,
    change_control_size,
};
use fluent_theme::{ActiveFluentTheme as _, FluentAppearance, FluentTheme};
use gpui_kit::test::{TestEventExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyElement, AnyWindowHandle, App, Bounds, IntoElement as _, MouseButton, Pixels, ScrollDelta,
    TestAppContext, Window, point, px,
};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Control {
    Dropdown,
    MultiselectDropdown,
    Combobox,
    Select,
    AutoSuggestBox,
    TagPicker,
    FontPicker,
}

use Control::*;

const ALL: [Control; 7] = [
    Dropdown,
    MultiselectDropdown,
    Combobox,
    Select,
    AutoSuggestBox,
    TagPicker,
    FontPicker,
];

/// Those whose list can have groups.
const GROUPED: [Control; 5] = [Dropdown, MultiselectDropdown, Combobox, Select, TagPicker];

type Log = Rc<RefCell<Vec<String>>>;

/// The id of option `at`, which in a font picker is also its text.
fn id(at: usize) -> String {
    format!("o{at}")
}

fn sized<C: Sizable>(control: C, size: Option<FluentSize>) -> C {
    match size {
        Some(size) => control.with_size(size),
        None => control,
    }
}

/// What the lists hold: `count` options, the first `grouped` of them in a
/// group.
#[derive(Clone, Copy)]
struct Content {
    count: usize,
    grouped: usize,
}

impl Content {
    fn plain(count: usize) -> Self {
        Self { count, grouped: 0 }
    }

    fn options(self) -> Vec<ListboxOption> {
        let option = |at| ListboxOption::new(id(at), format!("{at}. option"));
        (self.grouped..self.count).map(option).collect()
    }

    fn group(self) -> Option<ListboxGroup> {
        let option = |at| ListboxOption::new(id(at), format!("{at}. option"));
        (self.grouped > 0)
            .then(|| ListboxGroup::new("Group").options((0..self.grouped).map(option)))
    }
}

impl Control {
    /// The control, writing to `log` what is chosen.
    fn build(
        self,
        content: Content,
        size: Option<FluentSize>,
        log: &Log,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let log = log.clone();
        let options = content.options();
        match self {
            Dropdown | MultiselectDropdown => {
                let state = window.use_keyed_state("state", cx, DropdownState::new);
                let control = fluent_components::Dropdown::new("control", &state)
                    .multiselect(self == MultiselectDropdown)
                    .on_change(move |values, _, _| log.borrow_mut().push(values.join(" ")));
                let control = match content.group() {
                    Some(group) => control.group(group),
                    None => control,
                };
                sized(control.options(options), size).into_any_element()
            }
            Combobox => {
                let state = window.use_keyed_state("state", cx, ComboboxState::new);
                let control = fluent_components::Combobox::new("control", &state)
                    .on_change(move |values, _, _| log.borrow_mut().push(values.join(" ")));
                let control = match content.group() {
                    Some(group) => control.group(group),
                    None => control,
                };
                sized(control.options(options), size).into_any_element()
            }
            Select => {
                let state = window.use_keyed_state("state", cx, DropdownState::new);
                let control = fluent_components::Select::new("control", &state)
                    .on_change(move |value, _, _| log.borrow_mut().push(value.to_string()));
                let control = match content.group() {
                    Some(group) => control.group(group),
                    None => control,
                };
                sized(control.options(options), size).into_any_element()
            }
            AutoSuggestBox => {
                let state = window.use_keyed_state("state", cx, AutoSuggestBoxState::new);
                let control = fluent_components::AutoSuggestBox::new("control", &state)
                    .suggestions(options)
                    .on_suggestion_chosen(move |option, _, _| {
                        log.borrow_mut().push(option.value().to_string());
                    });
                sized(control, size).into_any_element()
            }
            TagPicker => {
                let state = window.use_keyed_state("state", cx, TagPickerState::new);
                let option = |at| TagPickerOption::new(id(at), format!("{at}. option"));
                let control = fluent_components::TagPicker::new("control", &state)
                    .on_change(move |values, _, _| log.borrow_mut().push(values.join(" ")));
                let control = if content.grouped > 0 {
                    let group = TagPickerOptionGroup::new("Group");
                    control.group(group.options((0..content.grouped).map(option)))
                } else {
                    control
                };
                let options = (content.grouped..content.count).map(option);
                sized(control.options(options), size).into_any_element()
            }
            FontPicker => {
                let state = window.use_keyed_state("state", cx, FontPickerState::new);
                let control = fluent_components::FontPicker::new("control", &state)
                    .families((0..content.count).map(id))
                    .on_change(move |family, _, _| log.borrow_mut().push(family.to_string()));
                sized(control, size).into_any_element()
            }
        }
    }

    /// Mounts the control and opens its list with the keyboard, on the first
    /// option.
    fn open(
        self,
        cx: &mut TestAppContext,
        content: Content,
        size: Option<FluentSize>,
    ) -> (AnyWindowHandle, Log) {
        let log = Log::default();
        let window = mount(cx, SMALL_WINDOW, {
            let log = log.clone();
            move |window, cx| vec![self.build(content, size, &log, window, cx)]
        });
        cx.update(|cx| cx.set_reduce_motion(true));
        on(cx, window, |window, cx| {
            window.render_frame(cx);
            press(window, "tab", cx);
            press(window, "down", cx);
            assert_ring(window, 0, &format!("{self:?} opened"), cx);
        });
        (window, log)
    }
}

/// Presses a key and draws the frames after it: a virtual list scrolls in the
/// second.
fn press(window: &mut Window, key: &str, cx: &mut App) {
    window.press(key, cx);
    window.render_frame(cx);
    window.render_frame(cx);
}

fn between(window: &Window, above: usize, below: usize) -> Pixels {
    bounds_of(window, id(below)).top() - bounds_of(window, id(above)).bottom()
}

fn assert_ring(window: &Window, at: usize, context: &str, cx: &App) {
    assert_option_ring_is_whole(window, part::LISTBOX, &id(at), context, cx);
}

/// Where the last piece of the ring of option `at` is in the order of painting.
fn last_ring(window: &Window, at: usize, cx: &App) -> usize {
    let color = cx.fluent().colors.stroke_focus_2;
    let ring = bounds_of(window, id(at)).dilate(cx.fluent().stroke.thick);
    painted_boxes(window)
        .iter()
        .rposition(|b| b.border_color == color && b.bounds == ring)
        .expect("the option has a ring")
}

fn set_density(cx: &mut TestAppContext, density: Option<FluentSize>) {
    if let Some(density) = density {
        cx.update(|cx| change_control_size(density, cx));
    }
}

/// Only the small lists of an application that is small itself have no gap.
#[gpui_kit::test]
fn only_a_small_list_of_a_compact_application_has_no_gap(cx: &mut TestAppContext) {
    use FluentSize::{Large, Medium, Small};

    for density in [None, Some(Medium), Some(Large), Some(Small)] {
        set_density(cx, density);
        for control in ALL {
            for size in [None, Some(Small), Some(Medium), Some(Large)] {
                let (window, _) = control.open(cx, Content::plain(4), size);
                on(cx, window, |window, _| {
                    let case = format!("{control:?} {size:?} in {density:?}");
                    let is_small = size.or(density) == Some(Small);
                    let gap = if is_small && density == Some(Small) {
                        0.
                    } else {
                        2.
                    };
                    let row = if is_small { 24. } else { 32. };
                    for at in 0..3 {
                        let height = bounds_of(window, id(at)).size.height;
                        assert_eq!(height, px(row), "{case}");
                        assert_eq!(between(window, at, at + 1), px(gap), "{case}");
                    }
                    // Nothing but the rows, their gaps and the 4px round them.
                    assert_eq!(
                        bounds_of(window, part::LISTBOX).size.height,
                        px(8. + row * 4. + gap * 3.),
                        "{case}"
                    );
                });
            }
        }
    }
}

/// A field that keeps Fluent's rows in a compact application keeps their gap,
/// and one that asks for small rows has them touch.
#[gpui_kit::test]
fn the_gap_follows_the_size_of_the_rows(cx: &mut TestAppContext) {
    use FluentSize::{Medium, Small};

    set_density(cx, Some(Small));
    for (field, rows, gap) in [(Small, Medium, 2.), (Medium, Small, 0.)] {
        for is_combobox in [false, true] {
            let window = mount(cx, SMALL_WINDOW, move |window, cx| {
                let options = Content::plain(3).options();
                vec![if is_combobox {
                    let state = window.use_keyed_state("state", cx, ComboboxState::new);
                    fluent_components::Combobox::new("control", &state)
                        .options(options)
                        .with_size(field)
                        .with_listbox_size(rows)
                        .into_any_element()
                } else {
                    let state = window.use_keyed_state("state", cx, DropdownState::new);
                    fluent_components::Dropdown::new("control", &state)
                        .options(options)
                        .with_size(field)
                        .with_listbox_size(rows)
                        .into_any_element()
                }]
            });
            on(cx, window, |window, cx| {
                window.render_frame(cx);
                press(window, "tab", cx);
                press(window, "down", cx);
                let case = format!("{field:?} with {rows:?} rows, combobox {is_combobox}");
                assert_eq!(between(window, 0, 1), px(gap), "{case}");
            });
        }
    }
}

/// A list that is open when the density changes follows it, and still shows
/// the option the keyboard is on; so does one opened afterwards.
#[gpui_kit::test]
fn a_new_density_changes_open_and_later_lists(cx: &mut TestAppContext) {
    use FluentSize::{Large, Medium, Small};

    const DENSITIES: [(FluentSize, f32); 5] = [
        (Small, 0.),
        (Medium, 2.),
        (Small, 0.),
        (Large, 2.),
        (Small, 0.),
    ];
    for control in ALL {
        // A font picker shows 8 rows, and there are many fonts. It takes that
        // many before the gaps alone move a row out of view.
        let (at, count) = if control == FontPicker {
            (150, 200)
        } else {
            (45, 60)
        };
        // Under a small control the rows keep their height, and only the gap
        // between them changes.
        for size in [None, Some(Small)] {
            set_density(cx, Some(Medium));
            let (window, _) = control.open(cx, Content::plain(count), size);
            on(cx, window, |window, cx| {
                for _ in 0..at {
                    press(window, "down", cx);
                }
            });
            for (density, gap) in DENSITIES {
                set_density(cx, Some(density));
                on(cx, window, |window, cx| {
                    window.render_frame(cx);
                    window.render_frame(cx);
                    let case = format!("{control:?} {size:?}, open at {density:?}");
                    assert_eq!(between(window, at - 1, at), px(gap), "{case}");
                    assert_ring(window, at, &case, cx);
                });
            }
            // It goes on from there.
            on(cx, window, |window, cx| {
                press(window, "down", cx);
                assert_ring(
                    window,
                    at + 1,
                    &format!("{control:?} {size:?} after it"),
                    cx,
                );
            });
        }
        for (density, gap) in DENSITIES {
            set_density(cx, Some(density));
            let (window, _) = control.open(cx, Content::plain(3), None);
            on(cx, window, |window, _| {
                assert_eq!(between(window, 0, 1), px(gap), "{control:?} at {density:?}");
            });
        }
    }
}

/// In a compact application the rows either side touch the option the keyboard
/// is on. Its ring lies over both, also over the highlight of the one the
/// pointer is on.
#[gpui_kit::test]
fn the_ring_lies_over_the_rows_it_touches(cx: &mut TestAppContext) {
    set_density(cx, Some(FluentSize::Small));
    for appearance in [
        FluentAppearance::Light,
        FluentAppearance::Dark,
        FluentAppearance::HighContrast,
    ] {
        cx.update(|cx| FluentTheme::change(appearance, cx));
        for control in ALL {
            let (window, _) = control.open(cx, Content::plain(5), None);
            on(cx, window, |window, cx| {
                press(window, "down", cx);
                press(window, "down", cx);
                let colors = cx.fluent().colors;
                for neighbour in [1, 3] {
                    let case = format!("{appearance:?} {control:?}: pointer on {neighbour}");
                    let row = bounds_of(window, id(neighbour));
                    window.pointer_move(row.center(), None, cx);
                    window.render_frame(cx);
                    window.render_frame(cx);
                    assert_ring(window, 2, &case, cx);
                    let painted = painted_boxes(window);
                    let fill = painted
                        .iter()
                        .rposition(|b| {
                            b.bounds == row && b.has_background(colors.neutral_background_1_hover)
                        })
                        .unwrap_or_else(|| panic!("{case}: it has no highlight"));
                    let ring = painted
                        .iter()
                        .position(|b| {
                            b.border_color == colors.stroke_focus_2
                                && b.bounds.contains(&bounds_of(window, id(2)).center())
                        })
                        .unwrap_or_else(|| panic!("{case}: no ring"));
                    assert!(
                        painted[ring].bounds.intersects(&row),
                        "{case}: they do not touch"
                    );
                    assert!(fill < ring, "{case}: the highlight is over the ring");
                }
            });
        }
    }
    cx.update(|cx| FluentTheme::change(FluentAppearance::Light, cx));
}

/// Where a gap keeps the rows apart, the ring is drawn with its row, before what
/// the list draws after it.
#[gpui_kit::test]
fn a_ring_that_touches_no_row_is_drawn_with_its_own(cx: &mut TestAppContext) {
    for (density, size) in [
        (FluentSize::Medium, None),
        (FluentSize::Medium, Some(FluentSize::Small)),
        (FluentSize::Small, Some(FluentSize::Medium)),
    ] {
        set_density(cx, Some(density));
        for control in ALL {
            let (window, _) = control.open(cx, Content::plain(5), size);
            on(cx, window, |window, cx| {
                let case = format!("{control:?} {size:?} at {density:?}");
                press(window, "down", cx);
                let row = bounds_of(window, id(2));
                window.pointer_move(row.center(), None, cx);
                window.render_frame(cx);
                window.render_frame(cx);
                assert_ring(window, 1, &case, cx);
                let hover = cx.fluent().colors.neutral_background_1_hover;
                let next = painted_boxes(window)
                    .iter()
                    .position(|b| b.bounds == row && b.has_background(hover))
                    .unwrap_or_else(|| panic!("{case}: the next row has no highlight"));
                assert!(
                    last_ring(window, 1, cx) < next,
                    "{case}: it is drawn after the next row"
                );
            });
        }
    }
}

/// The scrollbar of a font picker is drawn over the ring, whose right edge it
/// covers a part of.
#[gpui_kit::test]
fn the_scrollbar_lies_over_the_ring(cx: &mut TestAppContext) {
    for density in [FluentSize::Small, FluentSize::Medium] {
        set_density(cx, Some(density));
        let (window, _) = FontPicker.open(cx, Content::plain(20), None);
        on(cx, window, |window, cx| {
            // The list scrolls, which shows its scrollbar.
            for _ in 0..10 {
                press(window, "down", cx);
            }
            assert_ring(window, 10, &format!("{density:?}"), cx);
            let list = bounds_of(window, part::LISTBOX);
            let thumb = scrollbar_thumb(window, list, cx).expect("a scrollbar thumb");
            let color = cx.fluent().colors.scrollbar_overlay;
            let thumb = painted_boxes(window)
                .iter()
                .position(|b| b.bounds == thumb && b.has_background(color))
                .expect("the thumb was painted");
            assert!(
                last_ring(window, 10, cx) < thumb,
                "{density:?}: the ring crosses the scrollbar"
            );
        });
    }
}

/// The ring goes out of view with its row, not over what is around the list.
#[gpui_kit::test]
fn the_ring_scrolls_out_of_view_with_its_row(cx: &mut TestAppContext) {
    for density in [FluentSize::Small, FluentSize::Medium] {
        set_density(cx, Some(density));
        for control in ALL {
            let (window, _) = control.open(cx, Content::plain(60), None);
            on(cx, window, |window, cx| {
                let color = cx.fluent().colors.stroke_focus_2;
                let list = bounds_of(window, part::LISTBOX);
                let shown = |window: &Window| {
                    let scale = window.scale_factor();
                    window
                        .painted_quads()
                        .into_iter()
                        .filter(|quad| quad.border_color == color)
                        .map(|quad| quad.bounds.intersect(&quad.content_mask.bounds))
                        .filter(|shown| shown.size.width.as_f32() * shown.size.height.as_f32() > 0.)
                        .map(|shown| shown.map(|length| px(length.as_f32() / scale)))
                        .collect::<Vec<Bounds<Pixels>>>()
                };
                let case = format!("{control:?} at {density:?}");
                assert!(!shown(window).is_empty(), "{case}");
                for by in [10., 10., 200.] {
                    let delta = ScrollDelta::Pixels(point(px(0.), px(-by)));
                    window.scroll(part::LISTBOX, delta, cx);
                    window.render_frame(cx);
                    window.render_frame(cx);
                    for ring in shown(window) {
                        assert!(
                            list.top() <= ring.top() && ring.bottom() <= list.bottom(),
                            "{case}: {ring:?} leaves {list:?}"
                        );
                    }
                }
                assert_eq!(shown(window), [], "{case}: its row is out of view");
            });
        }
    }
}

/// The keyboard brings each row of a scrolled compact list into view with all
/// of its ring, and the ends with the padding beyond them.
#[gpui_kit::test]
fn the_keyboard_shows_every_row_of_a_compact_list(cx: &mut TestAppContext) {
    const LAST: usize = 39;
    set_density(cx, Some(FluentSize::Small));
    for control in ALL {
        let (window, _) = control.open(cx, Content::plain(LAST + 1), None);
        on(cx, window, |window, cx| {
            let at_start = |window: &Window, cx: &App| {
                common::assert_arrows(window, false, true);
                let case = format!("{control:?} at the start");
                assert_list_at_start(window, part::LISTBOX, id(0), &case, cx);
            };
            let at_end = |window: &Window, cx: &App| {
                common::assert_arrows(window, true, false);
                let case = format!("{control:?} at the end");
                assert_list_at_end(window, part::LISTBOX, id(LAST), &case, cx);
            };
            at_start(window, cx);
            for at in 1..=LAST {
                press(window, "down", cx);
                assert_ring(window, at, &format!("{control:?} down"), cx);
            }
            at_end(window, cx);
            for at in (0..LAST).rev() {
                press(window, "up", cx);
                assert_ring(window, at, &format!("{control:?} up"), cx);
            }
            at_start(window, cx);
            assert_eq!(between(window, 0, 1), px(0.), "{control:?}");
        });
    }
}

/// Typing goes to an option far down a compact list, which shows it whole.
#[gpui_kit::test]
fn typing_shows_an_option_of_a_compact_list(cx: &mut TestAppContext) {
    set_density(cx, Some(FluentSize::Small));
    for control in [Dropdown, MultiselectDropdown, Select] {
        let (window, _) = control.open(cx, Content::plain(40), None);
        on(cx, window, |window, cx| {
            for key in ["3", "1"] {
                window.press(key, cx);
            }
            window.render_frame(cx);
            assert_ring(window, 31, &format!("{control:?}"), cx);
        });
    }
}

/// With no gap, a click anywhere between the first row and the last chooses
/// the row it is on.
#[gpui_kit::test]
fn rows_that_touch_leave_no_dead_strip(cx: &mut TestAppContext) {
    set_density(cx, Some(FluentSize::Small));
    for control in ALL {
        for (offset, chosen) in [(-0.5, 1), (0.5, 2)] {
            let (window, log) = control.open(cx, Content::plain(4), None);
            on(cx, window, |window, cx| {
                let row = bounds_of(window, id(2));
                let at = point(row.center().x, row.top() + px(offset));
                window.pointer_move(at, None, cx);
                window.pointer_down(at, MouseButton::Left, cx);
                window.pointer_up(at, MouseButton::Left, cx);
                window.render_frame(cx);
                assert_eq!(*log.borrow(), [id(chosen)], "{control:?}");
            });
        }
    }
}

/// A group's label and options touch as well, and what ends a group keeps its
/// own room.
#[gpui_kit::test]
fn groups_lose_only_the_gap(cx: &mut TestAppContext) {
    use FluentSize::{Medium, Small};

    for (density, gap) in [(Medium, 2.), (Small, 0.)] {
        set_density(cx, Some(density));
        for control in GROUPED {
            let content = Content {
                count: 5,
                grouped: 3,
            };
            let (window, _) = control.open(cx, content, Some(Small));
            on(cx, window, |window, cx| {
                let case = format!("{control:?} at {density:?}");
                let gap = px(gap);
                let label = bounds_of(window, part::GROUP_LABEL);
                assert_eq!(label.size.height, px(24.), "{case}");
                assert_eq!(
                    bounds_of(window, id(0)).top() - label.bottom(),
                    gap,
                    "{case}"
                );
                assert_eq!(between(window, 0, 1), gap, "{case}");
                assert_eq!(between(window, 1, 2), gap, "{case}");
                // The line that ends the group, and the 4px under it.
                let line = bounds_of(window, part::GROUP_DIVIDER);
                assert_eq!(
                    line.top() - bounds_of(window, id(2)).bottom(),
                    gap,
                    "{case}"
                );
                assert_eq!(line.size.height, px(5.), "{case}");
                let next = bounds_of(window, id(3));
                assert_eq!(next.top() - line.bottom(), px(4.) + gap, "{case}");
                assert_eq!(between(window, 3, 4), gap, "{case}");
                // The keyboard goes from the group to what follows it.
                for at in 1..5 {
                    press(window, "down", cx);
                    assert_ring(window, at, &case, cx);
                }
            });
        }
    }
}

/// The boxes of a compact multiselect list stay apart, one in each row, and
/// choosing leaves the list open.
#[gpui_kit::test]
fn check_boxes_stay_apart_in_rows_that_touch(cx: &mut TestAppContext) {
    set_density(cx, Some(FluentSize::Small));
    let (window, log) = MultiselectDropdown.open(cx, Content::plain(4), None);
    on(cx, window, |window, cx| {
        let boxes = [0, 1, 2, 3].map(|at| {
            let row = bounds_of(window, id(at));
            let check = window.within(id(at)).find(part::CHECK_ICON).bounds();
            assert_eq!(check.size.height, px(16.));
            assert_eq!(check.center().y, row.center().y);
            check
        });
        for pair in boxes.windows(2) {
            assert_eq!(pair[1].top() - pair[0].bottom(), px(8.));
        }
        press(window, "down", cx);
        press(window, "enter", cx);
        assert_eq!(*log.borrow(), [id(1)]);
        assert_ring(window, 1, "after choosing", cx);
    });
}

/// More whole rows fit in the height a list may have. A font picker always
/// shows eight whole rows, plus part of a ninth at the ends.
#[gpui_kit::test]
fn a_long_compact_list_shows_more_rows(cx: &mut TestAppContext) {
    set_density(cx, Some(FluentSize::Small));
    for control in ALL {
        let (window, _) = control.open(cx, Content::plain(60), None);
        on(cx, window, |window, _| {
            let list = common::list_viewport(window, part::LISTBOX);
            let height = if control == FontPicker {
                px(8. + 24. * 8. + 16.)
            } else {
                SMALL_WINDOW.height - px(16.) - px(16.)
            };
            assert_eq!(list.size.height, height, "{control:?}");
            let whole = (0..60)
                .filter_map(|at| window.try_find(id(at)))
                .filter(|row| {
                    let row = row.bounds();
                    list.top() <= row.top() && row.bottom() <= list.bottom()
                })
                .count();
            let expected = if control == FontPicker { 8 } else { 18 };
            assert_eq!(whole, expected, "{control:?}");
        });
    }
}

/// In a compact font picker at a fractional text scale, VirtualList snaps each
/// row height to device pixels before placing the rows, so the ring placed on
/// the last visible row must use the same snapped row height to stay aligned
/// with the active row.
#[gpui_kit::test]
fn compact_fontpicker_ring_aligns_with_snapped_rows_at_fractional_text_scale(
    cx: &mut TestAppContext,
) {
    set_density(cx, Some(FluentSize::Small));
    cx.update(|cx| FluentTheme::update(|theme| theme.set_text_scale(1.1), cx));
    let (window, _) = FontPicker.open(cx, Content::plain(20), None);
    on(cx, window, |window, cx| {
        assert_ring(window, 0, "compact FontPicker at 1.1x text scale", cx);
    });
    cx.update(|cx| FluentTheme::update(|theme| theme.set_text_scale(1.), cx));
}

#[gpui_kit::test]
fn snapped_font_rows_stay_aligned_through_repeated_steps(cx: &mut TestAppContext) {
    set_density(cx, Some(FluentSize::Small));
    cx.update(|cx| FluentTheme::update(|theme| theme.set_text_scale(1.1), cx));
    for scale in [1., 1.25, 1.5] {
        let (handle, _) = FontPicker.open(cx, Content::plain(60), None);
        let top = on(cx, handle, |w, cx| {
            w.set_scale_factor(scale);
            w.render_frame(cx);
            w.render_frame(cx);
            common::assert_arrows(w, false, true);
            let top = bounds_of(w, id(0)).top() - common::list_viewport(w, part::LISTBOX).top();
            w.hover("popup-scroll-down", cx);
            top
        });
        for at in 1..=20 {
            cx.executor()
                .advance_clock(std::time::Duration::from_millis(if at == 1 {
                    300
                } else {
                    100
                }));
            cx.run_until_parked();
            on(cx, handle, |w, cx| {
                w.render_frame(cx);
                common::assert_arrows(w, true, true);
                let y = bounds_of(w, id(at)).top() - common::list_viewport(w, part::LISTBOX).top();
                assert!(
                    (y - top).abs() < px(0.01),
                    "step {at} at {scale}x, {y:?} vs {top:?}"
                );
            });
        }
        on(cx, handle, |w, cx| {
            press(w, "down", cx);
            let row = bounds_of(w, id(1));
            let view = common::list_viewport(w, part::LISTBOX);
            assert!(row.top() >= view.top() && row.bottom() <= view.bottom());
            press(w, "escape", cx);
        });
    }
}

#[gpui_kit::test]
fn snapped_font_rows_fit_exactly_eight_families(cx: &mut TestAppContext) {
    set_density(cx, Some(FluentSize::Small));
    cx.update(|cx| FluentTheme::update(|theme| theme.set_text_scale(1.1), cx));
    let (handle, _) = FontPicker.open(cx, Content::plain(8), None);
    on(cx, handle, |w, cx| {
        for scale in [1., 1.25, 1.5] {
            w.set_scale_factor(scale);
            w.render_frame(cx);
            w.render_frame(cx);
            assert!(w.try_find("popup-scroll-up").is_none());
            assert!(w.try_find("popup-scroll-down").is_none());
            let view = bounds_of(w, part::LISTBOX);
            let pitch = bounds_of(w, id(1)).top() - bounds_of(w, id(0)).top();
            let expected = pitch * 8. + w.pixel_snap(px(4.)) * 2.;
            assert!(
                (view.size.height - expected).abs() < px(0.01),
                "{scale}x, {view:?} vs {expected:?}"
            );
            let first = bounds_of(w, id(0));
            for _ in 0..7 {
                press(w, "down", cx);
            }
            assert_eq!(bounds_of(w, id(0)), first, "eight rows fit at {scale}x");
            for _ in 0..7 {
                press(w, "up", cx);
            }
        }
    });
    cx.simulate_window_scale_factor_change(handle, 1.);
    // Eight snapped 26px rows plus 8px of padding need a 216px viewport.
    for (height, overflow) in [(231., true), (232., false)] {
        cx.simulate_window_resize(handle, gpui_kit::size(SMALL_WINDOW.width, px(height)));
        cx.run_until_parked();
        on(cx, handle, |w, cx| {
            w.render_frame(cx);
            w.render_frame(cx);
            assert_eq!(w.scale_factor(), 1.);
            assert_eq!(w.try_find("popup-scroll-down").is_some(), overflow);
        });
    }
}

#[gpui_kit::test]
fn slight_overflow_keeps_the_list_full_and_each_edge_stable(cx: &mut TestAppContext) {
    let (handle, _) = Dropdown.open(cx, Content::plain(8), None);
    let content = on(cx, handle, |w, _| bounds_of(w, part::LISTBOX).size.height);
    for excess in [1., 8., 16., 24., 32.] {
        let room = content - px(excess);
        cx.simulate_window_resize(handle, gpui_kit::size(SMALL_WINDOW.width, room + px(16.)));
        cx.run_until_parked();
        for (dy, up, down) in [
            (0., false, true),
            (-1., true, true),
            (-100., true, false),
            (1., true, true),
            (100., false, true),
        ] {
            on(cx, handle, |w, cx| {
                if dy != 0. {
                    w.scroll(
                        part::LISTBOX,
                        ScrollDelta::Pixels(point(px(0.), px(dy))),
                        cx,
                    );
                }
                for _ in 0..3 {
                    w.render_frame(cx);
                }
                common::assert_arrows(w, up, down);
                let view = common::list_viewport(w, part::LISTBOX);
                let strips = if up && down { px(32.) } else { px(16.) };
                assert_eq!(view.size.height + strips, room, "{excess} px, wheel {dy}");
                if !up {
                    assert_list_at_start(w, part::LISTBOX, id(0), "at start", cx);
                }
                if !down {
                    assert_list_at_end(w, part::LISTBOX, id(7), "at end", cx);
                }
            });
            common::settle_frames(cx, handle);
        }
        on(cx, handle, |w, cx| {
            for (key, at) in [("end", 7), ("up", 6), ("home", 0), ("down", 1)] {
                press(w, key, cx);
                assert_ring(w, at, key, cx);
                common::assert_arrows(w, at >= 6, at < 6);
            }
        });
        common::settle_frames(cx, handle);
    }
}
