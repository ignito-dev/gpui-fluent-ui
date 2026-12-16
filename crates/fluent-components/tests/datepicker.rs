//! UI integration tests for [`fluent_components::DatePicker`].
//!
//! The field is this crate's Input, the popup its Calendar. These tests go
//! through what a user does with the two together: typing a date, clearing
//! it, choosing one from the calendar, and the keys that open and close it,
//! with the value owned by the test as an application owns it.

mod common;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use common::{SMALL_WINDOW, announced, mount, on};
use fluent_components::calendar::part::{self as calendar_part, day_button, day_cell};
use fluent_components::calendar::{Date, Weekday, date};
use fluent_components::datepicker::part;
use fluent_components::menu::part as menu_part;
use fluent_components::{
    Button, ContextMenu, DatePicker, DatePickerError, DatePickerInput, DatePickerState, MenuItem,
    MenuList,
};
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::test::{TestEventExt as _, TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Entity, FocusHandle, Focusable as _,
    InteractiveElement as _, IntoElement as _, MouseButton, ParentElement as _, Role, SharedString,
    Styled as _, TestAppContext, Window, div, px,
};

const TODAY: Date = date(2025, 5, 14);

struct Mounted {
    window: AnyWindowHandle,
    state: Entity<DatePickerState>,
    /// The value: written by `on_change`, read back by the picker.
    value: Rc<RefCell<Option<Date>>>,
    /// Every value `on_change` was given, in order.
    changes: Rc<RefCell<Vec<Option<Date>>>>,
    errors: Rc<RefCell<Vec<DatePickerError>>>,
    /// Whether the caller draws the picker: a view that closes does not.
    drawn: Rc<Cell<bool>>,
}

/// Mounts a picker on 14 May 2025 holding `value`, choosable from the 4th
/// to the 27th, configured by `configure`.
fn mount_picker(
    cx: &mut TestAppContext,
    value: Option<Date>,
    configure: impl Fn(DatePicker) -> DatePicker + 'static,
) -> Mounted {
    let state: Rc<RefCell<Option<Entity<DatePickerState>>>> = Rc::default();
    let value = Rc::new(RefCell::new(value));
    let changes: Rc<RefCell<Vec<Option<Date>>>> = Rc::default();
    let errors: Rc<RefCell<Vec<DatePickerError>>> = Rc::default();
    let elsewhere: Rc<RefCell<Option<FocusHandle>>> = Rc::default();
    let drawn = Rc::new(Cell::new(true));
    let window = mount(cx, SMALL_WINDOW, {
        let state = state.clone();
        let value = value.clone();
        let changes = changes.clone();
        let errors = errors.clone();
        let drawn = drawn.clone();
        move |window, cx| {
            let elsewhere = elsewhere
                .borrow_mut()
                .get_or_insert_with(|| cx.focus_handle())
                .clone();
            let entity = state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| DatePickerState::new(window, cx)))
                .clone();
            let write = value.clone();
            let record = changes.clone();
            let error = errors.clone();
            let picker = drawn.get().then(|| {
                configure(
                    DatePicker::new("due", &entity)
                        .value(*value.borrow())
                        .today(TODAY)
                        .min_date(Some(date(2025, 5, 4)))
                        .max_date(Some(date(2025, 5, 27)))
                        .first_day_of_week(Weekday::Monday)
                        .accessibility_label("Due date")
                        .on_change(move |day, _, _| {
                            *write.borrow_mut() = *day;
                            record.borrow_mut().push(*day);
                        })
                        .on_error(move |kind, _, _| error.borrow_mut().push(*kind)),
                )
                .into_any_element()
            });
            picker
                .into_iter()
                .chain([
                    // Somewhere else to press and to tab to, clear of the
                    // popup.
                    div()
                        .id("elsewhere")
                        .test_support()
                        .track_focus(&elsewhere.tab_stop(true))
                        .ml(px(500.))
                        .size(px(40.))
                        .into_any_element(),
                ])
                .collect()
        }
    });
    on(cx, window, |window, cx| window.render_frame(cx));
    let state = state.borrow().clone().expect("the picker has rendered");
    Mounted {
        window,
        state,
        value,
        changes,
        errors,
        drawn,
    }
}

fn text(mounted: &Mounted, cx: &App) -> SharedString {
    mounted.state.read(cx).input().read(cx).value()
}

fn is_open(mounted: &Mounted, cx: &App) -> bool {
    mounted.state.read(cx).is_open()
}

fn field_focused(mounted: &Mounted, window: &Window, cx: &App) -> bool {
    mounted.state.read(cx).focus_handle(cx).is_focused(window)
}

/// Presses a key in an update of its own, so what the field reports of it
/// is delivered before the next step, as it is between two real key presses.
fn press(cx: &mut TestAppContext, mounted: &Mounted, key: &str) {
    on(cx, mounted.window, |window, cx| {
        window.press(key, cx);
        window.render_frame(cx);
    });
}

fn click(cx: &mut TestAppContext, mounted: &Mounted, id: impl Into<gpui_kit::ElementId>) {
    on(cx, mounted.window, |window, cx| {
        window.click(id, cx);
        window.render_frame(cx);
    });
}

/// Focuses the field from the keyboard and replaces its text with `typed`.
fn type_into(cx: &mut TestAppContext, mounted: &Mounted, typed: &str) {
    press(cx, mounted, "tab");
    press(cx, mounted, "secondary-a");
    press(cx, mounted, "backspace");
    if !typed.is_empty() {
        on(cx, mounted.window, |window, cx| {
            window.input(typed, cx);
            window.render_frame(cx);
        });
    }
}

/// Reads something of the picker after the last step.
fn read<R>(
    cx: &mut TestAppContext,
    mounted: &Mounted,
    f: impl FnOnce(&mut Window, &mut App) -> R,
) -> R {
    on(cx, mounted.window, f)
}

// -- The field ------------------------------------------------------------------

#[gpui_kit::test]
fn the_value_is_written_in_the_field(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, Some(date(2025, 5, 21)), |picker| picker);
    assert_eq!(
        read(cx, &mounted, |_, cx| text(&mounted, cx)),
        "21 May 2025"
    );
}

#[gpui_kit::test]
fn a_value_set_by_the_caller_rewrites_the_field(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, Some(date(2025, 5, 21)), |picker| picker);

    *mounted.value.borrow_mut() = Some(date(2025, 5, 9));
    on(cx, mounted.window, |window, cx| {
        window.refresh();
        window.render_frame(cx);
    });
    assert_eq!(read(cx, &mounted, |_, cx| text(&mounted, cx)), "9 May 2025");
}

#[gpui_kit::test]
fn a_typed_date_is_taken_on_enter(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, None, |picker| picker);

    type_into(cx, &mounted, "2025-05-09");
    press(cx, &mounted, "enter");
    assert_eq!(*mounted.changes.borrow(), [Some(date(2025, 5, 9))]);
    // In the picker's own format, and the calendar open on it.
    assert_eq!(read(cx, &mounted, |_, cx| text(&mounted, cx)), "9 May 2025");
    assert!(read(cx, &mounted, |_, cx| is_open(&mounted, cx)));
    press(cx, &mounted, "enter");
    assert!(!read(cx, &mounted, |_, cx| is_open(&mounted, cx)));
}

#[gpui_kit::test]
fn a_typed_date_is_taken_when_focus_leaves(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, None, |picker| picker);

    type_into(cx, &mounted, "12 may");
    press(cx, &mounted, "tab");
    read(cx, &mounted, |window, cx| window.render_frame(cx));
    assert_eq!(*mounted.changes.borrow(), [Some(date(2025, 5, 12))]);
}

#[gpui_kit::test]
fn enter_takes_a_typed_date_with_the_calendar_open_and_closes_it(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, None, |picker| picker);

    type_into(cx, &mounted, "12 may");
    // The glyph opens the calendar and leaves the keyboard in the field.
    click(cx, &mounted, part::ICON);
    read(cx, &mounted, |window, cx| {
        assert!(is_open(&mounted, cx));
        assert!(field_focused(&mounted, window, cx));
    });
    assert!(mounted.changes.borrow().is_empty());
    press(cx, &mounted, "enter");
    assert_eq!(*mounted.changes.borrow(), [Some(date(2025, 5, 12))]);
    read(cx, &mounted, |window, cx| {
        assert!(!is_open(&mounted, cx));
        assert!(field_focused(&mounted, window, cx));
        assert_eq!(text(&mounted, cx), "12 May 2025");
    });
}

#[gpui_kit::test]
fn typing_closes_an_open_calendar(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, Some(date(2025, 5, 21)), |picker| picker);

    click(cx, &mounted, part::TRIGGER);
    assert!(read(cx, &mounted, |_, cx| is_open(&mounted, cx)));
    on(cx, mounted.window, |window, cx| {
        window.input("1", cx);
        window.render_frame(cx);
    });
    read(cx, &mounted, |window, cx| {
        window.render_frame(cx);
        assert!(!is_open(&mounted, cx));
        assert!(window.try_find(part::POPUP).is_none());
        assert!(field_focused(&mounted, window, cx));
    });
    // Nothing was taken by it.
    assert!(mounted.changes.borrow().is_empty());
}

#[gpui_kit::test]
fn the_caller_hears_what_is_typed_and_what_it_reads_as(cx: &mut TestAppContext) {
    let heard: Rc<RefCell<Vec<DatePickerInput>>> = Rc::default();
    let mounted = mount_picker(cx, Some(date(2025, 5, 21)), {
        let heard = heard.clone();
        move |picker| {
            let heard = heard.clone();
            picker.on_input(move |input, _, _| heard.borrow_mut().push(input.clone()))
        }
    });
    // Text the picker wrote itself is not something typed.
    assert!(heard.borrow().is_empty());
    let last = |heard: &Rc<RefCell<Vec<DatePickerInput>>>| {
        heard.borrow().last().cloned().expect("something was typed")
    };

    // Emptied: no date.
    type_into(cx, &mounted, "");
    assert_eq!(last(&heard).text().as_ref(), "");
    assert_eq!(last(&heard).date(), Ok(None));

    // A date that may be chosen, a date that may not, and no date at all.
    let retype = |cx: &mut TestAppContext, typed: &str| {
        press(cx, &mounted, "secondary-a");
        on(cx, mounted.window, |window, cx| {
            window.input(typed, cx);
            window.render_frame(cx);
        });
    };
    retype(cx, " 12 may ");
    assert_eq!(last(&heard).text().as_ref(), "12 may");
    assert_eq!(last(&heard).date(), Ok(Some(date(2025, 5, 12))));
    retype(cx, "2 May 2025");
    assert_eq!(last(&heard).date(), Err(DatePickerError::OutOfBounds));
    retype(cx, "someday");
    assert_eq!(last(&heard).date(), Err(DatePickerError::InvalidInput));

    // Hearing takes nothing: the value is the caller's, unchanged, and no
    // error was reported for text that is still being typed.
    assert!(mounted.changes.borrow().is_empty());
    assert!(mounted.errors.borrow().is_empty());
    assert_eq!(*mounted.value.borrow(), Some(date(2025, 5, 21)));

    // Nor is a day chosen in the calendar something typed.
    let before = heard.borrow().len();
    retype(cx, "12 may");
    let typed = heard.borrow().len();
    assert!(typed > before);
    click(cx, &mounted, part::ICON);
    click(cx, &mounted, day_button(date(2025, 5, 9)));
    assert_eq!(heard.borrow().len(), typed);
    assert_eq!(
        mounted.changes.borrow().last(),
        Some(&Some(date(2025, 5, 9)))
    );
}

#[gpui_kit::test]
fn a_typed_date_goes_to_the_handlers_it_was_typed_under(cx: &mut TestAppContext) {
    // One picker shows the date of whichever of two records the caller has
    // open, as a panel beside a list does.
    let record = Rc::new(Cell::new(0_usize));
    type Taken = Vec<(usize, Option<Date>)>;
    let taken: Rc<RefCell<Taken>> = Rc::default();
    let mounted = mount_picker(cx, None, {
        let (record, taken) = (record.clone(), taken.clone());
        move |picker| {
            let (at, taken) = (record.get(), taken.clone());
            picker
                .value([None, Some(date(2025, 5, 21))][at])
                .on_change(move |day, _, _| taken.borrow_mut().push((at, *day)))
        }
    });

    type_into(cx, &mounted, "12 may");
    // A press elsewhere takes focus and opens the other record, before any
    // frame is drawn.
    on(cx, mounted.window, |window, cx| {
        window.click("elsewhere", cx);
        record.set(1);
        window.refresh();
        window.render_frame(cx);
    });
    read(cx, &mounted, |window, cx| window.render_frame(cx));
    // What was typed about the first record is the first record's.
    assert_eq!(*taken.borrow(), [(0, Some(date(2025, 5, 12)))]);
    // And the field shows the record that is open now.
    assert_eq!(
        read(cx, &mounted, |_, cx| text(&mounted, cx)),
        "21 May 2025"
    );
}

#[gpui_kit::test]
fn a_typed_date_is_taken_when_its_picker_stops_being_drawn(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, None, |picker| picker);
    // A field hears that its focus has gone in a window that is active.
    on(cx, mounted.window, |window, _| window.activate_window());
    cx.run_until_parked();

    type_into(cx, &mounted, "12 may");
    // The view the picker is in closes and gives focus to something else.
    on(cx, mounted.window, |window, cx| {
        mounted.drawn.set(false);
        window.click("elsewhere", cx);
        window.refresh();
        window.render_frame(cx);
    });
    read(cx, &mounted, |window, cx| window.render_frame(cx));
    assert_eq!(*mounted.changes.borrow(), [Some(date(2025, 5, 12))]);
}

#[gpui_kit::test]
fn the_caller_can_have_a_typed_date_taken(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, None, |picker| picker);
    let commit = |cx: &mut TestAppContext| {
        on(cx, mounted.window, |window, cx| {
            mounted
                .state
                .update(cx, |state, cx| state.commit(window, cx));
            window.render_frame(cx);
        });
    };

    // Typed, and the focus still in the field: nothing is taken yet.
    type_into(cx, &mounted, "12 may");
    assert!(mounted.changes.borrow().is_empty());
    commit(cx);
    assert_eq!(*mounted.changes.borrow(), [Some(date(2025, 5, 12))]);
    // As on leaving the field, and unlike Enter: the calendar stays shut
    // and the keyboard stays where it was.
    assert_eq!(
        read(cx, &mounted, |_, cx| text(&mounted, cx)),
        "12 May 2025"
    );
    assert!(!read(cx, &mounted, |_, cx| is_open(&mounted, cx)));
    assert!(read(cx, &mounted, |window, cx| field_focused(
        &mounted, window, cx
    )));

    // Taken once: there is nothing new to take the second time.
    commit(cx);
    assert_eq!(mounted.changes.borrow().len(), 1);

    // Text that is not a date is put back and reported, as it always is.
    // The focus is in the field already, so it is typed over where it is.
    press(cx, &mounted, "secondary-a");
    on(cx, mounted.window, |window, cx| {
        window.input("someday", cx);
        window.render_frame(cx);
    });
    commit(cx);
    assert_eq!(*mounted.errors.borrow(), [DatePickerError::InvalidInput]);
    assert_eq!(
        read(cx, &mounted, |_, cx| text(&mounted, cx)),
        "12 May 2025"
    );
}

#[gpui_kit::test]
fn emptying_the_field_clears_the_value(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, Some(date(2025, 5, 21)), |picker| picker);

    type_into(cx, &mounted, "");
    press(cx, &mounted, "enter");
    assert_eq!(*mounted.changes.borrow(), [None]);
    assert_eq!(read(cx, &mounted, |_, cx| text(&mounted, cx)), "");
}

#[gpui_kit::test]
fn text_that_is_not_a_date_is_put_back(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, Some(date(2025, 5, 21)), |picker| picker);

    type_into(cx, &mounted, "someday");
    press(cx, &mounted, "enter");
    assert!(mounted.changes.borrow().is_empty());
    assert_eq!(*mounted.errors.borrow(), [DatePickerError::InvalidInput]);
    assert_eq!(
        read(cx, &mounted, |_, cx| text(&mounted, cx)),
        "21 May 2025"
    );
}

#[gpui_kit::test]
fn a_date_outside_the_bounds_is_not_taken(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, Some(date(2025, 5, 21)), |picker| picker);

    type_into(cx, &mounted, "2 May 2025");
    press(cx, &mounted, "enter");
    assert!(mounted.changes.borrow().is_empty());
    assert_eq!(*mounted.errors.borrow(), [DatePickerError::OutOfBounds]);
    assert_eq!(
        read(cx, &mounted, |_, cx| text(&mounted, cx)),
        "21 May 2025"
    );
}

#[gpui_kit::test]
fn the_caller_decides_the_format(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, Some(date(2025, 5, 21)), |picker| {
        picker
            .format_date(|day| format!("{}-{:02}-{:02}", day.year(), day.month(), day.day()).into())
            .parse_date(|text, _| text.parse().ok())
    });

    assert_eq!(read(cx, &mounted, |_, cx| text(&mounted, cx)), "2025-05-21");
    type_into(cx, &mounted, "2025-05-08");
    press(cx, &mounted, "enter");
    assert_eq!(*mounted.changes.borrow(), [Some(date(2025, 5, 8))]);
    assert_eq!(read(cx, &mounted, |_, cx| text(&mounted, cx)), "2025-05-08");
}

// -- The calendar ---------------------------------------------------------------

#[gpui_kit::test]
fn clicking_the_field_opens_the_calendar_and_a_day_chooses(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, Some(date(2025, 5, 21)), |picker| picker);

    assert!(read(cx, &mounted, |window, _| window
        .try_find(part::POPUP)
        .is_none()));
    click(cx, &mounted, part::TRIGGER);
    read(cx, &mounted, |window, cx| {
        assert!(is_open(&mounted, cx));
        assert!(window.try_find(part::POPUP).is_some());
        // The keyboard stays in the field, for typing.
        assert!(field_focused(&mounted, window, cx));
    });
    click(cx, &mounted, day_button(date(2025, 5, 9)));
    assert_eq!(*mounted.changes.borrow(), [Some(date(2025, 5, 9))]);
    read(cx, &mounted, |window, cx| {
        window.render_frame(cx);
        assert!(!is_open(&mounted, cx));
        assert!(window.try_find(part::POPUP).is_none());
        assert!(field_focused(&mounted, window, cx));
        assert_eq!(text(&mounted, cx), "9 May 2025");
    });
}

#[gpui_kit::test]
fn the_glyph_opens_and_closes_the_calendar(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, None, |picker| picker);

    click(cx, &mounted, part::ICON);
    assert!(read(cx, &mounted, |_, cx| is_open(&mounted, cx)));
    click(cx, &mounted, part::ICON);
    assert!(!read(cx, &mounted, |_, cx| is_open(&mounted, cx)));
}

#[gpui_kit::test]
fn a_press_outside_closes_the_calendar(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, None, |picker| picker);

    click(cx, &mounted, part::TRIGGER);
    assert!(read(cx, &mounted, |_, cx| is_open(&mounted, cx)));
    click(cx, &mounted, "elsewhere");
    assert!(!read(cx, &mounted, |_, cx| is_open(&mounted, cx)));
    assert!(mounted.changes.borrow().is_empty());
}

#[gpui_kit::test]
fn alt_down_opens_and_escape_closes(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, None, |picker| picker);

    press(cx, &mounted, "tab");
    press(cx, &mounted, "alt-down");
    read(cx, &mounted, |window, cx| window.render_frame(cx));
    read(cx, &mounted, |window, cx| {
        assert!(is_open(&mounted, cx));
        // Opened from the keyboard, the calendar takes it.
        assert_eq!(window.find(calendar_part::TABLE).focused(), Some(true));
    });
    press(cx, &mounted, "escape");
    read(cx, &mounted, |window, cx| {
        assert!(!is_open(&mounted, cx));
        assert!(field_focused(&mounted, window, cx));
    });
    // And again: each opening is a calendar of its own.
    press(cx, &mounted, "alt-down");
    read(cx, &mounted, |window, cx| window.render_frame(cx));
    read(cx, &mounted, |window, _| {
        assert_eq!(window.find(calendar_part::TABLE).focused(), Some(true));
    });
}

#[gpui_kit::test]
fn the_calendar_opens_on_today_without_a_value(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, None, |picker| picker);

    click(cx, &mounted, part::TRIGGER);
    read(cx, &mounted, |window, _| {
        assert!(window.try_find(day_cell(TODAY)).is_some());
        assert!(window.try_find(day_cell(date(2025, 6, 15))).is_none());
    });
}

#[gpui_kit::test]
fn a_disabled_picker_does_not_open(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, Some(date(2025, 5, 21)), |picker| picker.disabled(true));

    click(cx, &mounted, part::TRIGGER);
    assert!(!read(cx, &mounted, |_, cx| is_open(&mounted, cx)));
    press(cx, &mounted, "tab");
    assert!(!read(cx, &mounted, |window, cx| field_focused(
        &mounted, window, cx
    )));
}

#[gpui_kit::test]
fn without_text_input_the_calendar_takes_the_keyboard(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, Some(date(2025, 5, 21)), |picker| {
        picker.allow_text_input(false)
    });

    click(cx, &mounted, part::TRIGGER);
    read(cx, &mounted, |window, cx| window.render_frame(cx));
    read(cx, &mounted, |window, cx| {
        assert!(is_open(&mounted, cx));
        assert_eq!(window.find(calendar_part::TABLE).focused(), Some(true));
    });
    press(cx, &mounted, "right");
    press(cx, &mounted, "enter");
    assert_eq!(*mounted.changes.borrow(), [Some(date(2025, 5, 22))]);
    assert!(read(cx, &mounted, |window, cx| field_focused(
        &mounted, window, cx
    )));
}

// -- Size ------------------------------------------------------------------------

/// A picker given a width is that wide, narrower or wider than its field's
/// own 266px: the field fills it, with the glyph inside it, and the popup
/// hangs from its corner.
#[gpui_kit::test]
fn a_sized_picker_is_as_wide_as_it_was_made(cx: &mut TestAppContext) {
    for width in [180., 400.] {
        let mounted = mount_picker(cx, None, move |picker| picker.w(px(width)));
        click(cx, &mounted, part::TRIGGER);
        read(cx, &mounted, |window, cx| {
            window.render_frame(cx);
            let picker = window.find("due").bounds();
            let trigger = window.within("due").find(part::TRIGGER).bounds();
            let text = window
                .within("due")
                .find(fluent_components::input::part::FIELD)
                .bounds();
            let icon = window.within("due").find(part::ICON).bounds();
            let popup = window.find(part::POPUP).bounds();

            assert_eq!(picker.size.width, px(width), "the picker at {width}px");
            assert_eq!(trigger, picker, "the field at {width}px");
            assert!(
                text.right() <= icon.left() && icon.right() < trigger.right(),
                "the text ({text:?}) and the glyph ({icon:?}) inside the field \
                 ({trigger:?}) at {width}px"
            );
            assert_eq!(popup.left(), trigger.left(), "the popup at {width}px");
            assert!(
                popup.top() >= trigger.bottom() && popup.top() <= trigger.bottom() + px(8.),
                "the popup ({popup:?}) under the field ({trigger:?}) at {width}px"
            );
        });
    }
}

// -- Accessibility ---------------------------------------------------------------

#[gpui_kit::test]
fn the_picker_is_found_by_its_id(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, None, |picker| picker);

    read(cx, &mounted, |window, _| {
        let picker = window.find("due").bounds();
        let trigger = window.within("due").find(part::TRIGGER).bounds();
        assert_eq!(picker, trigger);
    });
}

#[gpui_kit::test]
fn the_field_is_a_named_text_field(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, Some(date(2025, 5, 21)), |picker| picker);

    read(cx, &mounted, |window, _| {
        let field = window.find_by_label("Due date");
        assert_eq!(field.role(), Some(Role::TextInput));
        assert_eq!(field.placeholder(), Some("Select a date..."));
    });
}

#[gpui_kit::test]
fn outside_primary_and_middle_presses_are_consumed_while_secondary_passes_through_and_trigger_toggles(
    cx: &mut TestAppContext,
) {
    let state: Rc<RefCell<Option<Entity<DatePickerState>>>> = Rc::default();
    let clicks = Rc::new(Cell::new(0));
    let middle = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let (state, clicks, middle) = (state.clone(), clicks.clone(), middle.clone());
        move |window, cx| {
            let entity = state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| DatePickerState::new(window, cx)))
                .clone();
            let (clicks, middle) = (clicks.clone(), middle.clone());
            vec![
                DatePicker::new("due", &entity)
                    .today(TODAY)
                    .placeholder("Choose a date")
                    .into_any_element(),
                div()
                    .mt(px(340.))
                    .flex()
                    .gap(px(12.))
                    .child(
                        div()
                            .on_mouse_down(MouseButton::Middle, move |_, _, _| {
                                middle.set(middle.get() + 1)
                            })
                            .child(
                                Button::new("outside")
                                    .label("Outside")
                                    .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
                            ),
                    )
                    .child(
                        ContextMenu::new("outside-ctx")
                            .target(Button::new("ctx-target").label("Target"))
                            .list(MenuList::new().entry(MenuItem::new("ctx-open", "Open"))),
                    )
                    .into_any_element(),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, window, |window, cx| window.render_frame(cx));
    let state = state.borrow().clone().expect("the picker has rendered");

    on(cx, window, |window, cx| {
        // Trigger toggles open and closed.
        window.click(part::ICON, cx);
        window.render_frame(cx);
        assert!(state.read(cx).is_open());
        window.click(part::ICON, cx);
        window.render_frame(cx);
        assert!(!state.read(cx).is_open());

        // Primary press on an outside button closes the popup and does not
        // fire the button.
        window.click(part::ICON, cx);
        window.render_frame(cx);
        assert!(state.read(cx).is_open());
        window.click("outside", cx);
        window.render_frame(cx);
        assert!(!state.read(cx).is_open());
        assert_eq!(clicks.get(), 0);

        // Middle press outside closes the popup and is consumed.
        window.click(part::ICON, cx);
        window.render_frame(cx);
        assert!(state.read(cx).is_open());
        let outside = window.find("outside").bounds().center();
        window.pointer_down(outside, MouseButton::Middle, cx);
        window.pointer_up(outside, MouseButton::Middle, cx);
        window.render_frame(cx);
        assert!(!state.read(cx).is_open());
        assert_eq!(middle.get(), 0);

        // Secondary press on a ContextMenu target closes the popup and opens
        // that context menu in one press.
        window.click(part::ICON, cx);
        window.render_frame(cx);
        assert!(state.read(cx).is_open());
        window.right_click("ctx-target", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(!state.read(cx).is_open());
        assert!(window.try_find(menu_part::SURFACE).is_some());
        assert!(window.try_find("ctx-open").is_some());
    });
}

#[gpui_kit::test]
fn keyboard_calendar_outside_press_returns_to_field(cx: &mut TestAppContext) {
    let state = Rc::new(RefCell::new(None));
    let window = mount(cx, SMALL_WINDOW, {
        let state = state.clone();
        move |w, cx| {
            let entity = w.use_keyed_state("date-state", cx, DatePickerState::new);
            *state.borrow_mut() = Some(entity.clone());
            vec![
                DatePicker::new("date", &entity).into_any_element(),
                div()
                    .mt(px(350.))
                    .child(Button::new("other").label("Other"))
                    .into_any_element(),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    on(cx, window, |w, _| w.activate_window());
    cx.run_until_parked();
    on(cx, window, |w, cx| {
        w.render_frame(cx);
        w.render_frame(cx);
    });
    let state = state.borrow().clone().unwrap();
    for key in ["tab", "alt-down"] {
        on(cx, window, |w, cx| w.press(key, cx));
        cx.run_until_parked();
    }
    on(cx, window, |w, cx| {
        w.render_frame(cx);
        w.render_frame(cx);
        assert_eq!(
            w.find(fluent_components::calendar::part::TABLE).focused(),
            Some(true)
        );
        assert!(
            !w.find(part::POPUP)
                .bounds()
                .contains(&w.find("other").bounds().center())
        );
        w.click("other", cx);
    });
    cx.run_until_parked();
    on(cx, window, |w, cx| {
        w.render_frame(cx);
        assert!(!state.read(cx).is_open());
        assert_ne!(w.find("other").focused(), Some(true));
        assert!(
            state.read(cx).focus_handle(cx).is_focused(w),
            "field lost focus; any focus left: {}",
            w.focused(cx).is_some()
        );
    });
}

#[gpui_kit::test]
fn read_only_glyph_can_close_the_calendar(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |w, cx| {
        let state = w.use_keyed_state("state", cx, DatePickerState::new);
        vec![
            DatePicker::new("date", &state)
                .allow_text_input(false)
                .into_any_element(),
        ]
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    on(cx, window, |w, _| w.activate_window());
    cx.run_until_parked();
    on(cx, window, |w, cx| {
        w.render_frame(cx);
        w.click(part::ICON, cx);
        w.render_frame(cx);
        assert!(w.try_find(part::POPUP).is_some());
        w.click(part::ICON, cx);
        w.render_frame(cx);
        assert!(
            w.try_find(part::POPUP).is_none(),
            "read-only glyph failed to toggle shut"
        );
    });
}

#[gpui_kit::test]
fn tabbing_out_of_the_open_calendar_closes_it(cx: &mut TestAppContext) {
    let state: Rc<RefCell<Option<Entity<DatePickerState>>>> = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let state = state.clone();
        move |window, cx| {
            let picker = state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| DatePickerState::new(window, cx)))
                .clone();
            vec![
                DatePicker::new("due", &picker)
                    .today(TODAY)
                    .accessibility_label("Due date")
                    .into_any_element(),
                Button::new("after").label("After").into_any_element(),
            ]
        }
    });

    let picker = state.borrow().clone().unwrap();
    on(cx, window, |window, cx| {
        picker.read(cx).focus_handle(cx).focus(window, cx);
        window.press("alt-down", cx);
    });
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(picker.read(cx).is_open());
        assert!(window.try_find(part::POPUP).is_some());
    });

    for _ in 0..16 {
        on(cx, window, |window, cx| window.press("tab", cx));
        cx.run_until_parked();
        if on(cx, window, |window, _| {
            window.find("after").focused() == Some(true)
        }) {
            break;
        }
    }
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("after").focused(),
            Some(true),
            "Tab should reach the control after the DatePicker"
        );
        assert!(
            !picker.read(cx).is_open(),
            "Tabbing out of DatePicker must close the calendar popup"
        );
        assert!(
            window.try_find(part::POPUP).is_none(),
            "DatePicker calendar popup must unmount when focus leaves"
        );
    });
}

#[gpui_kit::test]
fn tabbing_out_of_open_datepicker_closes_calendar_and_first_click_on_save_fires(
    cx: &mut TestAppContext,
) {
    for keyboard in [false, true] {
        let save_clicks = Rc::new(Cell::new(0usize));
        let state: Rc<RefCell<Option<Entity<DatePickerState>>>> = Rc::default();
        let window = mount(cx, SMALL_WINDOW, {
            let (save_clicks, state) = (save_clicks.clone(), state.clone());
            move |window, cx| {
                let picker = state
                    .borrow_mut()
                    .get_or_insert_with(|| cx.new(|cx| DatePickerState::new(window, cx)))
                    .clone();
                let save_clicks = save_clicks.clone();
                vec![
                    DatePicker::new("due", &picker)
                        .today(TODAY)
                        .accessibility_label("Due date")
                        .into_any_element(),
                    Button::new("save")
                        .label("Save")
                        .on_click(move |_, _, _| save_clicks.set(save_clicks.get() + 1))
                        .into_any_element(),
                ]
            }
        });
        cx.update(|cx| cx.set_reduce_motion(true));
        on(cx, window, |window, _| window.activate_window());
        cx.run_until_parked();
        on(cx, window, |window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
        });

        let picker = state.borrow().clone().unwrap();
        on(cx, window, |window, cx| {
            if keyboard {
                picker.read(cx).focus_handle(cx).focus(window, cx);
                window.press("alt-down", cx);
            } else {
                window.click(part::TRIGGER, cx);
            }
            window.render_frame(cx);
            window.render_frame(cx);
            assert!(
                window.try_find(part::POPUP).is_some(),
                "calendar must open (keyboard={keyboard})"
            );

            for _ in 0..16 {
                if window.find("save").focused() == Some(true) {
                    break;
                }
                window.press("tab", cx);
                window.render_frame(cx);
                window.render_frame(cx);
            }
            assert_eq!(
                window.find("save").focused(),
                Some(true),
                "Tab must reach Save and stay there without DatePicker pulling focus back (keyboard={keyboard})"
            );
            assert!(
                window.try_find(part::POPUP).is_none(),
                "Tab left the picker with calendar open (keyboard={keyboard})"
            );

            let before = save_clicks.get();
            window.click("save", cx);
            window.render_frame(cx);
            window.render_frame(cx);
            assert_eq!(
                save_clicks.get(),
                before + 1,
                "first click on Save after Tab exit must fire (keyboard={keyboard})"
            );
            assert_eq!(
                window.find("save").focused(),
                Some(true),
                "focus must remain on Save after clicking it (keyboard={keyboard})"
            );
        });
        on(cx, window, |window, _| window.remove_window());
        cx.run_until_parked();
    }
}

#[gpui_kit::test]
fn rtl_mirrors_datepicker_calendar_icon_and_popup_alignment(cx: &mut TestAppContext) {
    use fluent_components::input::part as input_part;
    use gpui_kit::base::LayoutDirection;

    let measure = |cx: &mut TestAppContext, dir: LayoutDirection| {
        cx.update(|cx| dir.set_global(cx));
        let state: Rc<RefCell<Option<Entity<DatePickerState>>>> = Rc::default();
        let window = mount(cx, gpui_kit::size(px(800.), px(500.)), {
            let state = state.clone();
            move |window, cx| {
                let s = state
                    .borrow_mut()
                    .get_or_insert_with(|| cx.new(|cx| DatePickerState::new(window, cx)))
                    .clone();
                vec![
                    div()
                        .pl(px(320.))
                        .child(DatePicker::new("dp", &s).today(TODAY).w(px(220.)))
                        .into_any_element(),
                ]
            }
        });
        on(cx, window, |window, cx| {
            window.render_frame(cx);
            let trigger = window.find(part::TRIGGER).bounds();
            let field = window.find(input_part::FIELD).bounds();
            let icon = window.find(part::ICON).bounds();
            window.click(part::ICON, cx);
            window.render_frame(cx);
            window.render_frame(cx);
            let popup = window.find(part::POPUP).bounds();
            (trigger, field, icon, popup)
        })
    };

    let (ltr_trigger, ltr_field, ltr_icon, _ltr_popup) = measure(cx, LayoutDirection::Ltr);
    let (rtl_trigger, rtl_field, rtl_icon, rtl_popup) = measure(cx, LayoutDirection::Rtl);

    // LTR: field on left, calendar icon on right.
    assert!(ltr_field.right() <= ltr_icon.left());

    // RTL: calendar icon moves to the left of the field, with mirrored inset.
    assert!(
        rtl_icon.right() <= rtl_field.left(),
        "RTL: calendar icon ({rtl_icon:?}) should sit left of field ({rtl_field:?})"
    );
    assert_eq!(
        rtl_icon.left() - rtl_trigger.left(),
        ltr_trigger.right() - ltr_icon.right(),
        "RTL: calendar icon left inset should mirror LTR right inset"
    );

    // RTL popup aligns its right edge with the trigger's right edge.
    assert!(
        (rtl_popup.right() - rtl_trigger.right()).abs() <= px(2.),
        "RTL: calendar popup ({rtl_popup:?}) should align its right edge to trigger ({rtl_trigger:?})"
    );
}

// Open and close with focus on an accessible control. A debug build must
// not make two accessibility focus claims in one frame.
#[gpui_kit::test]
fn opening_and_closing_under_a11y_claims_focus_once(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, None, |picker| picker);
    let _ = announced(cx, mounted.window);
    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        common::assert_accessible_focus(window);
        window.click(part::ICON, cx);
        window.draw(cx).clear(cx);
        assert!(is_open(&mounted, cx));
    });
    on(cx, mounted.window, |window, cx| {
        window.click(part::ICON, cx);
        window.draw(cx).clear(cx);
        assert!(!is_open(&mounted, cx));
    });
    cx.run_until_parked();
}

#[gpui_kit::test]
fn catalogue_changes_reformat_dates_but_preserve_edits_and_explicit_formats(
    cx: &mut TestAppContext,
) {
    use fluent_components::{BuiltinText, TextOverrides};

    let mounted = mount_picker(cx, Some(date(2025, 5, 21)), |picker| picker);
    let iso = TextOverrides::new(|key| match key {
        BuiltinText::DateValue(day) => Some(day.to_string().into()),
        _ => None,
    });
    on(cx, mounted.window, |window, cx| {
        iso.clone().install(cx);
        window.render_frame(cx);
        assert_eq!(text(&mounted, cx), "2025-05-21");
    });
    type_into(cx, &mounted, "12 may");
    on(cx, mounted.window, |window, cx| {
        TextOverrides::default().install(cx);
        window.render_frame(cx);
        assert_eq!(text(&mounted, cx), "12 may");
    });
    cx.update(|cx| iso.install(cx));
    let explicit = mount_picker(cx, Some(date(2025, 5, 21)), |picker| {
        picker.format_date(|_| "custom".into())
    });
    assert_eq!(read(cx, &explicit, |_, cx| text(&explicit, cx)), "custom");
}

#[gpui_kit::test]
fn app_text_reaches_the_popup_and_keeps_the_field_placeholder(cx: &mut TestAppContext) {
    use fluent_components::{BuiltinText, TextOverrides};

    cx.update(|cx| {
        TextOverrides::new(|key| match key {
            BuiltinText::DatePlaceholder => Some("Choisir une date".into()),
            BuiltinText::Day(day) => Some(format!("le {day}").into()),
            _ => None,
        })
        .install(cx)
    });
    let mounted = mount_picker(cx, None, |picker| picker.placeholder("Choose a date"));
    click(cx, &mounted, part::TRIGGER);
    read(cx, &mounted, |window, cx| {
        let input = mounted.state.read(cx).input().read(cx);
        assert_eq!(input.presentation().placeholder().as_ref(), "Choose a date");
        assert_eq!(window.find(day_cell(TODAY)).label(), Some("le 2025-05-14"));
    });
}

#[gpui_kit::test]
fn default_placeholder_tracks_application_language(cx: &mut TestAppContext) {
    use fluent_components::{BuiltinText, TextOverrides};

    let mounted = mount_picker(cx, None, |picker| picker);
    on(cx, mounted.window, |window, cx| {
        TextOverrides::new(|key| match key {
            BuiltinText::DatePlaceholder => Some("Choisir une date".into()),
            _ => None,
        })
        .install(cx);
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Due date").placeholder(),
            Some("Choisir une date")
        );
        TextOverrides::default().install(cx);
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Due date").placeholder(),
            Some("Select a date...")
        );
    });
}

#[gpui_kit::test]
fn language_switch_preserves_ime_reconversion_of_the_displayed_date(cx: &mut TestAppContext) {
    use fluent_components::{BuiltinText, TextOverrides};
    use gpui_kit::{ElementInputHandler, test::TestInput};

    let mounted = mount_picker(cx, Some(date(2025, 5, 21)), |picker| picker);
    on(cx, mounted.window, |window, cx| {
        let input = mounted.state.read(cx).input().clone();
        input.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        let bounds = window.find_by_label("Due date").bounds();
        let mut ime = TestInput::new(ElementInputHandler::new(bounds, input.clone()), window);
        ime.compose_text(Some(0..11), "21 May 2025", None, cx);
        assert!(input.read(cx).is_composing());
        assert_eq!(text(&mounted, cx), "21 May 2025");
        TextOverrides::new(|key| match key {
            BuiltinText::DateValue(day) => Some(day.to_string().into()),
            _ => None,
        })
        .install(cx);
        window.render_frame(cx);
        assert!(input.read(cx).is_composing());
        assert_eq!(text(&mounted, cx), "21 May 2025");
    });
}
