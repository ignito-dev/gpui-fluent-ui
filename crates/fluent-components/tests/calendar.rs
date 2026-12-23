//! UI integration tests for [`fluent_components::Calendar`].
//!
//! The calendar is the styled layer's own: its day grid, its month and year
//! picker, the keys that move through them, the range a choice covers, the
//! days it may not choose, and what it tells assistive technology. These
//! tests go through the flows a user performs, with the value owned by the
//! test as an application owns it.

mod common;

use std::{cell::RefCell, rc::Rc};

use common::{SMALL_WINDOW, announced, announced_node, bounds_of, mount, on, painted_boxes};
use fluent_components::calendar::part::{self, day_button, day_cell, picker_item, week_number};
use fluent_components::calendar::{Date, Weekday, date};
use fluent_components::{Calendar, DateRangeType};
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::test::{TestEventExt as _, TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, App, Background, IntoElement as _, MouseButton, Role, TestAppContext, Window,
};

const TODAY: Date = date(2025, 5, 14);

struct Mounted {
    window: AnyWindowHandle,
    /// The value: written by the calendar's `on_select`, read back by it.
    value: Rc<RefCell<Option<Date>>>,
    /// Every range `on_select` was given, in order.
    ranges: Rc<RefCell<Vec<Vec<Date>>>>,
    dismissed: Rc<RefCell<usize>>,
}

/// Mounts a calendar on 14 May 2025 with `value` chosen, its weeks starting
/// on Monday, configured by `configure`.
fn mount_calendar(
    cx: &mut TestAppContext,
    value: Option<Date>,
    configure: impl Fn(Calendar) -> Calendar + 'static,
) -> Mounted {
    let value = Rc::new(RefCell::new(value));
    let ranges: Rc<RefCell<Vec<Vec<Date>>>> = Rc::default();
    let dismissed = Rc::new(RefCell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let value = value.clone();
        let ranges = ranges.clone();
        let dismissed = dismissed.clone();
        move |_, _| {
            let write = value.clone();
            let record = ranges.clone();
            let dismiss = dismissed.clone();
            vec![
                configure(
                    Calendar::new("calendar")
                        .today(TODAY)
                        .first_day_of_week(Weekday::Monday)
                        .value(*value.borrow())
                        .accessibility_label("Due date")
                        .on_select(move |chosen, _, _| {
                            *write.borrow_mut() = Some(chosen.date());
                            record.borrow_mut().push(chosen.range().to_vec());
                        })
                        .on_dismiss(move |_, _, _| *dismiss.borrow_mut() += 1),
                )
                .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| window.render_frame(cx));
    Mounted {
        window,
        value,
        ranges,
        dismissed,
    }
}

fn value(mounted: &Mounted) -> Option<Date> {
    *mounted.value.borrow()
}

fn last_range(mounted: &Mounted) -> Vec<Date> {
    mounted.ranges.borrow().last().cloned().unwrap_or_default()
}

/// Presses a key and draws the frame after it.
fn press(window: &mut Window, key: &str, cx: &mut App) {
    window.press(key, cx);
    window.render_frame(cx);
}

fn click(window: &mut Window, id: impl Into<gpui_kit::ElementId>, cx: &mut App) {
    window.click(id, cx);
    window.render_frame(cx);
}

/// Every day from `from` to `to`, both included.
fn days(from: Date, to: Date) -> Vec<Date> {
    let mut out = Vec::new();
    let mut day = from;
    while day <= to {
        out.push(day);
        day = day.tomorrow().unwrap();
    }
    out
}

// -- Pointer ------------------------------------------------------------------

#[gpui_kit::test]
fn clicking_a_day_chooses_it(cx: &mut TestAppContext) {
    let mounted = mount_calendar(cx, None, |calendar| calendar);

    on(cx, mounted.window, |window, cx| {
        click(window, day_button(date(2025, 5, 21)), cx);
        assert_eq!(value(&mounted), Some(date(2025, 5, 21)));
        assert_eq!(last_range(&mounted), [date(2025, 5, 21)]);
        assert_eq!(
            window.find(day_cell(date(2025, 5, 21))).selected(),
            Some(true)
        );
        assert_eq!(
            window.find(day_cell(date(2025, 5, 14))).selected(),
            Some(false)
        );
    });
}

/// The fill a frame painted on a day's button, which is its own box.
fn button_fill(window: &Window, day: Date) -> Option<Background> {
    let bounds = bounds_of(window, day_button(day));
    painted_boxes(window)
        .into_iter()
        .find(|painted| painted.bounds == bounds)
        .map(|painted| painted.background)
}

#[gpui_kit::test]
fn a_day_under_the_pointer_looks_hovered_and_then_pressed(cx: &mut TestAppContext) {
    let mounted = mount_calendar(cx, Some(date(2025, 5, 21)), |calendar| calendar);
    let colors = cx.update(|cx| cx.fluent().colors);
    let day = date(2025, 5, 16);
    on(cx, mounted.window, |window, cx| {
        window.hover(day_button(day), cx);
        window.render_frame(cx);
    });
    cx.run_until_parked();
    on(cx, mounted.window, |window, cx| {
        window.render_frame(cx);
        assert_eq!(
            button_fill(window, day),
            Some(Background::from(colors.brand_background_inverted_hover)),
            "hovered"
        );
        let centre = bounds_of(window, day_button(day)).center();
        window.pointer_down(centre, MouseButton::Left, cx);
        window.render_frame(cx);
        assert_eq!(
            button_fill(window, day),
            Some(Background::from(colors.brand_background_inverted_pressed)),
            "pressed"
        );
        window.pointer_up(centre, MouseButton::Left, cx);
        window.render_frame(cx);
    });
}

#[gpui_kit::test]
fn a_week_range_chooses_the_days_of_the_clicked_week(cx: &mut TestAppContext) {
    let mounted = mount_calendar(cx, None, |calendar| {
        calendar.date_range_type(DateRangeType::Week)
    });

    on(cx, mounted.window, |window, cx| {
        click(window, day_button(date(2025, 5, 21)), cx);
        assert_eq!(
            last_range(&mounted),
            days(date(2025, 5, 19), date(2025, 5, 25))
        );
        for day in days(date(2025, 5, 19), date(2025, 5, 25)) {
            assert_eq!(window.find(day_cell(day)).selected(), Some(true), "{day}");
        }
        assert_eq!(
            window.find(day_cell(date(2025, 5, 18))).selected(),
            Some(false)
        );
    });
}

#[gpui_kit::test]
fn a_work_week_range_chooses_monday_to_friday(cx: &mut TestAppContext) {
    let mounted = mount_calendar(cx, None, |calendar| {
        calendar.date_range_type(DateRangeType::WorkWeek)
    });

    on(cx, mounted.window, |window, cx| {
        click(window, day_button(date(2025, 5, 21)), cx);
        assert_eq!(
            last_range(&mounted),
            days(date(2025, 5, 19), date(2025, 5, 23))
        );
    });
}

#[gpui_kit::test]
fn a_month_range_chooses_the_whole_month(cx: &mut TestAppContext) {
    let mounted = mount_calendar(cx, None, |calendar| {
        calendar.date_range_type(DateRangeType::Month)
    });

    on(cx, mounted.window, |window, cx| {
        click(window, day_button(date(2025, 5, 21)), cx);
        assert_eq!(
            last_range(&mounted),
            days(date(2025, 5, 1), date(2025, 5, 31))
        );
    });
}

#[gpui_kit::test]
fn days_outside_the_bounds_and_restricted_days_cannot_be_chosen(cx: &mut TestAppContext) {
    let mounted = mount_calendar(cx, Some(date(2025, 5, 21)), |calendar| {
        calendar
            .min_date(Some(date(2025, 5, 4)))
            .max_date(Some(date(2025, 5, 27)))
            .restricted_dates([date(2025, 5, 17)])
    });

    on(cx, mounted.window, |window, cx| {
        for day in [date(2025, 5, 3), date(2025, 5, 17), date(2025, 5, 28)] {
            assert_eq!(window.find(day_cell(day)).disabled(), Some(true), "{day}");
            click(window, day_button(day), cx);
            assert_eq!(value(&mounted), Some(date(2025, 5, 21)), "{day}");
        }
        assert!(mounted.ranges.borrow().is_empty());
        assert_ne!(
            window.find(day_cell(date(2025, 5, 16))).disabled(),
            Some(true)
        );
    });
}

#[gpui_kit::test]
fn the_arrows_show_the_previous_and_next_months(cx: &mut TestAppContext) {
    let mounted = mount_calendar(cx, None, |calendar| calendar);

    on(cx, mounted.window, |window, cx| {
        // May 2025, in six weeks from Monday 28 April.
        assert!(window.try_find(day_cell(date(2025, 6, 15))).is_none());
        click(window, part::NEXT_MONTH, cx);
        assert!(window.try_find(day_cell(date(2025, 6, 15))).is_some());
        assert!(window.try_find(day_cell(date(2025, 5, 14))).is_none());
        click(window, part::PREVIOUS_MONTH, cx);
        click(window, part::PREVIOUS_MONTH, cx);
        assert!(window.try_find(day_cell(date(2025, 4, 15))).is_some());
        // Showing another month chooses nothing.
        assert_eq!(value(&mounted), None);
    });
}

#[gpui_kit::test]
fn go_to_today_returns_to_todays_month(cx: &mut TestAppContext) {
    let mounted = mount_calendar(cx, None, |calendar| calendar);

    on(cx, mounted.window, |window, cx| {
        assert_eq!(window.find(part::TODAY_LINK).disabled(), Some(true));
        click(window, part::NEXT_MONTH, cx);
        click(window, part::NEXT_MONTH, cx);
        assert_ne!(window.find(part::TODAY_LINK).disabled(), Some(true));
        click(window, part::TODAY_LINK, cx);
        assert!(window.try_find(day_cell(TODAY)).is_some());
        assert_eq!(window.find(part::TODAY_LINK).disabled(), Some(true));
    });
}

#[gpui_kit::test]
fn the_month_picker_shows_the_month_it_is_given(cx: &mut TestAppContext) {
    let mounted = mount_calendar(cx, None, |calendar| calendar);

    on(cx, mounted.window, |window, cx| {
        // The picker's items run January to December.
        click(window, picker_item(8), cx);
        assert!(window.try_find(day_cell(date(2025, 9, 15))).is_some());
        assert_eq!(value(&mounted), None);
    });
}

#[gpui_kit::test]
fn the_year_view_pages_by_twelve_years_and_picks_one(cx: &mut TestAppContext) {
    let mounted = mount_calendar(cx, None, |calendar| calendar);

    on(cx, mounted.window, |window, cx| {
        click(window, part::CURRENT_PICKER_BUTTON, cx);
        assert_eq!(window.find(picker_item(0)).label(), Some("2025"));
        click(window, part::PICKER_NEXT, cx);
        assert_eq!(window.find(picker_item(0)).label(), Some("2037"));
        click(window, part::PICKER_PREVIOUS, cx);
        click(window, picker_item(2), cx);
        // Back to the months, of 2027.
        assert_eq!(window.find(picker_item(4)).label(), Some("May 2027"));
        click(window, picker_item(4), cx);
        assert!(window.try_find(day_cell(date(2027, 5, 14))).is_some());
    });
}

#[gpui_kit::test]
fn the_overlay_picker_replaces_the_days_and_gives_them_back(cx: &mut TestAppContext) {
    let mounted = mount_calendar(cx, None, |calendar| calendar.month_picker_overlay(true));

    on(cx, mounted.window, |window, cx| {
        assert!(window.try_find(part::MONTH_PICKER).is_none());
        click(window, part::MONTH_AND_YEAR, cx);
        assert!(window.try_find(part::MONTH_PICKER).is_some());
        assert!(window.try_find(part::DAY_PICKER).is_none());
        click(window, picker_item(6), cx);
        assert!(window.try_find(part::MONTH_PICKER).is_none());
        assert!(window.try_find(day_cell(date(2025, 7, 15))).is_some());
    });
}

// Opening the overlay picker from the keyboard takes away the button that
// had the focus, and choosing a month takes away the picker. Each time the
// focus must go on to something that is still drawn, or Tab has nowhere to
// start from. A grid is not a control that reports its focus to the tests,
// so the test looks for what the next Tab lands on.
#[gpui_kit::test]
fn opening_the_overlay_picker_from_the_keyboard_keeps_the_focus_usable(cx: &mut TestAppContext) {
    let mounted = mount_calendar(cx, None, |calendar| calendar.month_picker_overlay(true));

    on(cx, mounted.window, |window, cx| {
        let focused_label = |window: &Window| {
            window
                .elements()
                .into_iter()
                .find(|element| element.focused() == Some(true))
                .and_then(|element| element.label().map(str::to_string))
        };
        let mut reached = false;
        for _ in 0..8 {
            window.press("tab", cx);
            if window.find(part::MONTH_AND_YEAR).focused() == Some(true) {
                reached = true;
                break;
            }
        }
        assert!(reached, "Tab reaches the month and year button");

        window.press("enter", cx);
        window.render_frame(cx);
        assert!(window.try_find(part::MONTH_PICKER).is_some());
        window.press("tab", cx);
        assert_eq!(
            focused_label(window).as_deref(),
            Some("2025, change year"),
            "Tab goes on from the picker's grid once the picker is open"
        );

        // Back to the grid, and choose the month the picker starts on.
        window.press("shift-tab", cx);
        window.press("enter", cx);
        window.render_frame(cx);
        assert!(window.try_find(part::MONTH_PICKER).is_none());
        window.press("tab", cx);
        assert!(
            focused_label(window).is_some(),
            "Tab goes on from the days once the picker has closed"
        );
    });
}

// -- Keyboard -----------------------------------------------------------------

#[gpui_kit::test]
fn arrows_move_through_the_days_and_enter_chooses_one(cx: &mut TestAppContext) {
    let mounted = mount_calendar(cx, Some(date(2025, 5, 21)), |calendar| calendar);

    on(cx, mounted.window, |window, cx| {
        // The two arrows, then the grid: the month and year is a title
        // unless it opens the overlay picker.
        for _ in 0..3 {
            press(window, "tab", cx);
        }
        assert_eq!(window.find(part::TABLE).focused(), Some(true));
        press(window, "right", cx);
        press(window, "down", cx);
        press(window, "enter", cx);
        assert_eq!(value(&mounted), Some(date(2025, 5, 29)));
        press(window, "up", cx);
        press(window, "left", cx);
        press(window, "space", cx);
        assert_eq!(value(&mounted), Some(date(2025, 5, 21)));
        assert_eq!(mounted.ranges.borrow().len(), 2, "one report for each");
    });
}

#[gpui_kit::test]
fn home_and_end_go_to_the_ends_of_the_week(cx: &mut TestAppContext) {
    let mounted = mount_calendar(cx, Some(date(2025, 5, 21)), |calendar| {
        calendar.autofocus(true)
    });

    on(cx, mounted.window, |window, cx| {
        window.render_frame(cx);
        press(window, "home", cx);
        press(window, "enter", cx);
        assert_eq!(value(&mounted), Some(date(2025, 5, 19)));
        press(window, "end", cx);
        press(window, "enter", cx);
        assert_eq!(value(&mounted), Some(date(2025, 5, 25)));
    });
}

#[gpui_kit::test]
fn page_keys_move_by_month_and_by_year(cx: &mut TestAppContext) {
    let mounted = mount_calendar(cx, Some(date(2025, 5, 21)), |calendar| {
        calendar.autofocus(true)
    });

    on(cx, mounted.window, |window, cx| {
        window.render_frame(cx);
        press(window, "pagedown", cx);
        press(window, "enter", cx);
        assert_eq!(value(&mounted), Some(date(2025, 6, 21)));
        press(window, "shift-pageup", cx);
        press(window, "enter", cx);
        assert_eq!(value(&mounted), Some(date(2024, 6, 21)));
        assert!(window.try_find(day_cell(date(2024, 6, 21))).is_some());
    });
}

#[gpui_kit::test]
fn the_keyboard_steps_over_days_it_cannot_choose(cx: &mut TestAppContext) {
    let mounted = mount_calendar(cx, Some(date(2025, 5, 16)), |calendar| {
        calendar
            .autofocus(true)
            .restricted_dates([date(2025, 5, 17)])
            .max_date(Some(date(2025, 5, 18)))
    });

    on(cx, mounted.window, |window, cx| {
        window.render_frame(cx);
        press(window, "right", cx);
        press(window, "enter", cx);
        assert_eq!(value(&mounted), Some(date(2025, 5, 18)));
        // Nothing past the maximum to go to.
        press(window, "right", cx);
        press(window, "enter", cx);
        assert_eq!(value(&mounted), Some(date(2025, 5, 18)));
    });
}

#[gpui_kit::test]
fn escape_dismisses(cx: &mut TestAppContext) {
    let mounted = mount_calendar(cx, None, |calendar| calendar.autofocus(true));

    on(cx, mounted.window, |window, cx| {
        window.render_frame(cx);
        press(window, "escape", cx);
        assert_eq!(*mounted.dismissed.borrow(), 1);
    });
}

#[gpui_kit::test]
fn the_close_button_dismisses(cx: &mut TestAppContext) {
    let mounted = mount_calendar(cx, None, |calendar| calendar.show_close_button(true));

    on(cx, mounted.window, |window, cx| {
        click(window, part::CLOSE, cx);
        assert_eq!(*mounted.dismissed.borrow(), 1);
    });
}

// -- Value --------------------------------------------------------------------

#[gpui_kit::test]
fn a_value_set_by_the_caller_is_shown(cx: &mut TestAppContext) {
    let mounted = mount_calendar(cx, None, |calendar| calendar);

    *mounted.value.borrow_mut() = Some(date(2026, 2, 3));
    on(cx, mounted.window, |window, cx| {
        window.refresh();
        window.render_frame(cx);
        assert_eq!(
            window.find(day_cell(date(2026, 2, 3))).selected(),
            Some(true)
        );
    });
}

// -- Accessibility -------------------------------------------------------------

#[gpui_kit::test]
fn the_grid_and_its_days_are_named(cx: &mut TestAppContext) {
    let mounted = mount_calendar(cx, Some(date(2025, 5, 21)), |calendar| calendar);

    on(cx, mounted.window, |window, _| {
        let table = window.find(part::TABLE);
        assert_eq!(table.role(), Some(Role::Grid));
        assert_eq!(
            table.label(),
            Some("Due date, May 2025, Selected date 21 May 2025, Today's date 14 May 2025")
        );
        let cell = window.find(day_cell(date(2025, 5, 21)));
        assert_eq!(cell.role(), Some(Role::GridCell));
        assert_eq!(cell.label(), Some("21, May, 2025"));
    });
}

// The grid's days are in rows, the weekday names first; a day out of bounds
// says it is not chosen; and Go to today is named, not only drawn.
#[gpui_kit::test]
fn the_grid_is_rows_of_days_and_every_control_is_named(cx: &mut TestAppContext) {
    let mounted = mount_calendar(cx, Some(date(2025, 5, 21)), |calendar| {
        calendar.min_date(Some(date(2025, 5, 4)))
    });

    on(cx, mounted.window, |window, _| {
        assert_eq!(window.find(part::TODAY_LINK).label(), Some("Go to today"));
        let out_of_bounds = window.find(day_cell(date(2025, 5, 3)));
        assert_eq!(out_of_bounds.disabled(), Some(true));
        assert_eq!(out_of_bounds.selected(), Some(false));
        assert_eq!(
            window.find(day_cell(date(2025, 5, 21))).selected(),
            Some(true)
        );
    });

    let nodes = announced(cx, mounted.window);
    assert_eq!(announced_node(&nodes, "weekday-row")["role"], "Row");
    assert_eq!(announced_node(&nodes, "week-row-0")["role"], "Row");
    let rows = nodes
        .iter()
        .filter(|(_, aria)| aria["role"] == "Row")
        .count();
    // The weekday names and May 2025's weeks.
    assert!(rows >= 6, "{rows} rows");
}

// A button the bounds disable is not a Tab stop: Tab would rest on a control
// that does nothing.
#[gpui_kit::test]
fn tab_passes_the_buttons_the_bounds_disable(cx: &mut TestAppContext) {
    let mounted = mount_calendar(cx, Some(date(2025, 5, 21)), |calendar| {
        calendar
            .min_date(Some(date(2025, 5, 4)))
            .max_date(Some(date(2025, 5, 28)))
    });

    on(cx, mounted.window, |window, cx| {
        let mut labels: Vec<Option<String>> = Vec::new();
        for press in 0..12 {
            window.press("tab", cx);
            let focused: Vec<_> = window
                .elements()
                .into_iter()
                .filter(|element| element.focused() == Some(true))
                .collect();
            for element in &focused {
                assert_ne!(
                    element.disabled(),
                    Some(true),
                    "Tab {press} rests on the disabled {:?}",
                    element.label()
                );
            }
            let label = focused
                .first()
                .and_then(|element| element.label().map(str::to_string));
            assert_ne!(labels.last(), Some(&label), "Tab {press} did not move");
            labels.push(label);
        }
    });
}

// Paging back to the bound disables the button under the focus; Tab must
// still leave it.
#[gpui_kit::test]
fn tab_leaves_a_button_that_was_disabled_under_the_focus(cx: &mut TestAppContext) {
    let mounted = mount_calendar(cx, Some(date(2025, 5, 21)), |calendar| {
        calendar.min_date(Some(date(2024, 5, 4)))
    });

    on(cx, mounted.window, |window, cx| {
        let focused_label = |window: &Window| {
            window
                .elements()
                .into_iter()
                .find(|element| element.focused() == Some(true))
                .and_then(|element| element.label().map(str::to_string))
        };
        let mut reached = false;
        for _ in 0..12 {
            window.press("tab", cx);
            if focused_label(window).as_deref() == Some("Go to previous year") {
                reached = true;
                break;
            }
        }
        assert!(reached, "Tab reaches the previous year button");
        window.press("enter", cx);
        assert_eq!(window.find(part::PICKER_PREVIOUS).disabled(), Some(true));
        window.press("tab", cx);
        assert_ne!(
            focused_label(window).as_deref(),
            Some("Go to previous year"),
            "Tab leaves the button that was disabled under the focus"
        );
    });
}

#[gpui_kit::test]
fn week_numbers_follow_the_first_week_rule(cx: &mut TestAppContext) {
    let mounted = mount_calendar(cx, None, |calendar| {
        calendar
            .show_week_numbers(true)
            .first_week_of_year(fluent_components::FirstWeekOfYear::FirstFourDayWeek)
    });

    on(cx, mounted.window, |window, _| {
        // ISO weeks: 28 April 2025 starts week 18.
        assert_eq!(window.find(week_number(0)).label(), Some("Week number 18"));
        assert_eq!(window.find(week_number(4)).label(), Some("Week number 22"));
    });
}

#[gpui_kit::test]
fn rtl_mirrors_calendar_grid_week_numbers_header_picker_and_keys(cx: &mut TestAppContext) {
    use common::bounds_of;
    use fluent_components::calendar::part::weekday_label;
    use gpui_kit::px;
    let mounted = mount_calendar(cx, Some(date(2025, 5, 21)), |calendar| {
        calendar
            .first_day_of_week(Weekday::Monday)
            .show_week_numbers(true)
            .show_close_button(true)
            .autofocus(true)
    });
    cx.update(|cx| {
        gpui_kit::base::LayoutDirection::set_global(gpui_kit::base::LayoutDirection::Rtl, cx)
    });
    on(cx, mounted.window, |window, cx| window.render_frame(cx));

    on(cx, mounted.window, |window, cx| {
        // Side-by-side: day picker sits on the right, month picker on the left.
        let day_picker = bounds_of(window, part::DAY_PICKER);
        let month_picker = bounds_of(window, part::MONTH_PICKER);
        assert!(
            day_picker.left() > month_picker.left(),
            "day picker ({day_picker:?}) should be right of month picker ({month_picker:?}) in RTL"
        );

        // Header: month/year title on the right, Previous right of Next, Close leftmost.
        let title = bounds_of(window, part::MONTH_AND_YEAR);
        let prev = bounds_of(window, part::PREVIOUS_MONTH);
        let next = bounds_of(window, part::NEXT_MONTH);
        let close = bounds_of(window, part::CLOSE);
        assert!(
            title.left() > prev.left() && prev.left() > next.left() && next.left() > close.left(),
            "header RTL order: title={title:?}, prev={prev:?}, next={next:?}, close={close:?}"
        );

        // First day of week (Monday) is unchanged, placed on the right; week numbers on the far right.
        let week0 = bounds_of(window, week_number(0));
        let mon_header = window.find(weekday_label(0));
        let sun_header = window.find(weekday_label(6));
        assert_eq!(mon_header.label(), Some("Monday"));
        assert_eq!(sun_header.label(), Some("Sunday"));
        assert!(week0.left() >= mon_header.bounds().right());
        assert!(mon_header.bounds().left() > sun_header.bounds().left());

        // Days in a week flow right-to-left: Mon 19 May is right of Tue 20 May, right of Wed 21 May.
        let d19 = bounds_of(window, day_cell(date(2025, 5, 19)));
        let d20 = bounds_of(window, day_cell(date(2025, 5, 20)));
        let d21 = bounds_of(window, day_cell(date(2025, 5, 21)));
        assert!(d19.left() > d20.left() && d20.left() > d21.left());

        // Left arrow moves visually left (to the next day: 21 -> 22); Right moves visually right (22 -> 21 -> 20).
        press(window, "left", cx);
        press(window, "enter", cx);
        assert_eq!(value(&mounted), Some(date(2025, 5, 22)));
        press(window, "right", cx);
        press(window, "right", cx);
        press(window, "enter", cx);
        assert_eq!(value(&mounted), Some(date(2025, 5, 20)));

        // Day focus ring aligns with the navigated day's RTL cell.
        let focus_ring = bounds_of(window, part::DAY_FOCUS);
        let d20 = bounds_of(window, day_cell(date(2025, 5, 20)));
        assert!(
            (focus_ring.left() - d20.left()).abs() <= px(1.),
            "focus ring ({focus_ring:?}) should align with RTL day cell ({d20:?})"
        );

        // Month picker grid flows right-to-left (Jan right of Feb) and Go to today sits on the left.
        let jan = bounds_of(window, picker_item(0));
        let feb = bounds_of(window, picker_item(1));
        assert!(jan.left() > feb.left());
        let today_link = bounds_of(window, part::TODAY_LINK);
        assert!(
            (today_link.left() - month_picker.left()).abs()
                < (month_picker.right() - today_link.right()).abs(),
            "Go to today ({today_link:?}) should align to the trailing (left) edge of {month_picker:?}"
        );
    });
}

#[gpui_kit::test]
fn calendar_translates_navigation_grid_and_dates_with_english_fallback(cx: &mut TestAppContext) {
    use fluent_components::{BuiltinText as Msg, TextOverrides};

    let mounted = mount_calendar(cx, Some(TODAY), |calendar| {
        calendar.text_overrides(TextOverrides::new(|key| {
            Some(match key {
                Msg::MonthYear(day) => format!("{:02}/{}", day.month(), day.year()).into(),
                Msg::Weekday(Weekday::Monday) => "lundi".into(),
                Msg::Day(day) => format!("le {day}").into(),
                Msg::GoToToday => "Aujourd’hui".into(),
                Msg::NextMonth(day) => format!("Mois suivant {}", day.month()).into(),
                Msg::CalendarGrid {
                    label,
                    selected: Some(day),
                    ..
                } => format!("{} • {day}", label.unwrap()).into(),
                _ => return None,
            })
        }))
    });
    on(cx, mounted.window, |window, cx| {
        assert_eq!(
            window.find(part::TABLE).label(),
            Some("Due date • 2025-05-14")
        );
        assert_eq!(window.find(part::weekday_label(0)).label(), Some("lundi"));
        assert_eq!(window.find(day_cell(TODAY)).label(), Some("le 2025-05-14"));
        assert_eq!(window.find(part::TODAY_LINK).label(), Some("Aujourd’hui"));
        assert_eq!(
            window.find(part::NEXT_MONTH).label(),
            Some("Mois suivant 6")
        );
        assert_eq!(
            window.find(part::PREVIOUS_MONTH).label(),
            Some("Go to previous month April")
        );
        click(window, part::NEXT_MONTH, cx);
        assert_eq!(
            window.find(part::NEXT_MONTH).label(),
            Some("Mois suivant 7")
        );
    });
}
