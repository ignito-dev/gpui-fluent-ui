//! UI integration tests for [`fluent_components::Select`].
//!
//! A Select is Fluent's frame over the Dropdown's list: Base's `Select`
//! gives the frame its role, its expanded state, the keys that open and
//! dismiss it and focus returning to it, and the list is the Dropdown's.
//! These tests go through what is the Select's own: one value that is always
//! shown, a change reported only when the value would change, its width, and
//! the frame's role, name and value.

mod common;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use common::{
    SMALL_WINDOW, assert_list_at_end, assert_list_at_start, assert_option_ring_is_whole, bounds_of,
    mount, on,
};
use fluent_components::select::part;
use fluent_components::{
    DropdownState, Field, FieldValidationState, FluentSize, InputAppearance, ListboxGroup,
    ListboxOption, Select, Sizable as _,
};
use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Entity, Focusable as _, InteractiveElement as _,
    IntoElement as _, ParentElement as _, Role, ScrollDelta, SharedString,
    StatefulInteractiveElement as _, Styled as _, TestAppContext, Window, div, point, px,
};

/// The select's id: its bordered control, Base's `Select`, is observed
/// under it, and is the select's accessibility node.
const ID: &str = "colour";

struct Mounted {
    window: AnyWindowHandle,
    state: Entity<DropdownState>,
    /// What the select has chosen: written by its `on_change`.
    chosen: Rc<RefCell<Option<SharedString>>>,
    /// How many times `on_change` was called.
    changes: Rc<Cell<usize>>,
}

fn options() -> Vec<ListboxOption> {
    vec![
        ListboxOption::new("red", "Red"),
        ListboxOption::new("green", "Green"),
        ListboxOption::new("blue", "Blue"),
        ListboxOption::new("violet", "Violet").disabled(true),
    ]
}

/// Mounts a select of four colours, the last disabled, configured by
/// `configure`, with `chosen` chosen.
fn mount_select(
    cx: &mut TestAppContext,
    chosen: Option<&str>,
    configure: impl Fn(Select) -> Select + 'static,
) -> Mounted {
    let state: Rc<RefCell<Option<Entity<DropdownState>>>> = Rc::default();
    let chosen = Rc::new(RefCell::new(chosen.map(SharedString::from)));
    let changes = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let state = state.clone();
        let chosen = chosen.clone();
        let changes = changes.clone();
        move |window, cx| {
            let entity = state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| DropdownState::new(window, cx)))
                .clone();
            let write = chosen.clone();
            let changes = changes.clone();
            let select = Select::new(ID, &entity)
                .options(options())
                .accessibility_label("Colour")
                .on_change(move |value, _, _| {
                    *write.borrow_mut() = Some(value.clone());
                    changes.set(changes.get() + 1);
                });
            let select = match chosen.borrow().clone() {
                Some(value) => select.selected_value(value),
                None => select,
            };
            vec![
                configure(select).into_any_element(),
                // Somewhere else to press, clear of where the list hangs.
                div()
                    .id("elsewhere")
                    .test_support()
                    .ml(px(400.))
                    .size(px(40.))
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| window.render_frame(cx));
    let state = state.borrow().clone().expect("the select has rendered");
    Mounted {
        window,
        state,
        chosen,
        changes,
    }
}

fn is_open(mounted: &Mounted, cx: &App) -> bool {
    mounted.state.read(cx).is_open()
}

fn active(mounted: &Mounted, cx: &App) -> Option<String> {
    mounted
        .state
        .read(cx)
        .active()
        .map(|value| value.to_string())
}

fn chosen(mounted: &Mounted) -> Option<String> {
    mounted
        .chosen
        .borrow()
        .as_ref()
        .map(|value| value.to_string())
}

fn focused(mounted: &Mounted, window: &Window, cx: &App) -> bool {
    mounted.state.read(cx).focus_handle(cx).is_focused(window)
}

/// Presses a key and draws the frame after it.
fn press(window: &mut Window, key: &str, cx: &mut App) {
    window.press(key, cx);
    window.render_frame(cx);
}

// -- Pointer ------------------------------------------------------------------

#[gpui_kit::test]
fn clicking_opens_the_list_and_choosing_closes_it(cx: &mut TestAppContext) {
    let mounted = mount_select(cx, Some("red"), |select| select);

    on(cx, mounted.window, |window, cx| {
        assert!(window.try_find(part::LISTBOX).is_none());
        window.click(ID, cx);
        window.render_frame(cx);
        assert!(is_open(&mounted, cx));
        assert!(focused(&mounted, window, cx));
        window.click("blue", cx);
        window.render_frame(cx);
        assert_eq!(chosen(&mounted).as_deref(), Some("blue"));
        assert!(!is_open(&mounted, cx));
        assert!(focused(&mounted, window, cx));
    });
}

#[gpui_kit::test]
fn choosing_the_value_shown_reports_no_change(cx: &mut TestAppContext) {
    let mounted = mount_select(cx, Some("green"), |select| select);

    on(cx, mounted.window, |window, cx| {
        window.click(ID, cx);
        window.render_frame(cx);
        window.click("green", cx);
        window.render_frame(cx);
        assert!(!is_open(&mounted, cx));
    });
    assert_eq!(mounted.changes.get(), 0);
}

#[gpui_kit::test]
fn a_disabled_option_cannot_be_chosen(cx: &mut TestAppContext) {
    let mounted = mount_select(cx, Some("red"), |select| select);

    on(cx, mounted.window, |window, cx| {
        window.click(ID, cx);
        window.render_frame(cx);
        window.click("violet", cx);
        window.render_frame(cx);
        assert!(is_open(&mounted, cx));
    });
    assert_eq!(mounted.changes.get(), 0);
}

#[gpui_kit::test]
fn a_press_outside_closes_the_list(cx: &mut TestAppContext) {
    let mounted = mount_select(cx, None, |select| select);

    on(cx, mounted.window, |window, cx| {
        window.click(ID, cx);
        window.render_frame(cx);
        assert!(is_open(&mounted, cx));
        window.click("elsewhere", cx);
        window.render_frame(cx);
        assert!(!is_open(&mounted, cx));
    });
}

#[gpui_kit::test]
fn a_click_does_not_reach_a_clickable_parent(cx: &mut TestAppContext) {
    let state: Rc<RefCell<Option<Entity<DropdownState>>>> = Rc::default();
    let reached = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let (state, reached) = (state.clone(), reached.clone());
        move |window, cx| {
            let entity = state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| DropdownState::new(window, cx)))
                .clone();
            let reached = reached.clone();
            vec![
                div()
                    .id("row")
                    .on_click(move |_, _, _| reached.set(reached.get() + 1))
                    .child(Select::new(ID, &entity).options(options()))
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| window.render_frame(cx));
    let state = state.borrow().clone().expect("the select has rendered");

    on(cx, window, |window, cx| {
        window.click(ID, cx);
        window.render_frame(cx);
        assert!(state.read(cx).is_open());
    });
    assert_eq!(reached.get(), 0);
}

// -- Keyboard -----------------------------------------------------------------

#[gpui_kit::test]
fn down_opens_the_list_on_the_value_and_enter_chooses(cx: &mut TestAppContext) {
    let mounted = mount_select(cx, Some("green"), |select| select);

    on(cx, mounted.window, |window, cx| {
        press(window, "tab", cx);
        assert!(focused(&mounted, window, cx));
        press(window, "down", cx);
        assert!(is_open(&mounted, cx));
        assert_eq!(active(&mounted, cx).as_deref(), Some("green"));
        press(window, "down", cx);
        assert_eq!(active(&mounted, cx).as_deref(), Some("blue"));
        press(window, "enter", cx);
        assert_eq!(chosen(&mounted).as_deref(), Some("blue"));
        assert!(!is_open(&mounted, cx));
        assert!(focused(&mounted, window, cx));
    });
}

#[gpui_kit::test]
fn home_end_and_escape_work_in_the_open_list(cx: &mut TestAppContext) {
    let mounted = mount_select(cx, Some("green"), |select| select);

    on(cx, mounted.window, |window, cx| {
        press(window, "tab", cx);
        press(window, "down", cx);
        press(window, "end", cx);
        assert_eq!(active(&mounted, cx).as_deref(), Some("violet"));
        press(window, "home", cx);
        assert_eq!(active(&mounted, cx).as_deref(), Some("red"));
        press(window, "escape", cx);
        assert!(!is_open(&mounted, cx));
        assert!(focused(&mounted, window, cx));
    });
    assert_eq!(mounted.changes.get(), 0);
}

#[gpui_kit::test]
fn typing_opens_the_list_on_the_option_it_starts(cx: &mut TestAppContext) {
    let mounted = mount_select(cx, Some("red"), |select| select);

    on(cx, mounted.window, |window, cx| {
        press(window, "tab", cx);
        press(window, "b", cx);
        assert!(is_open(&mounted, cx));
        assert_eq!(active(&mounted, cx).as_deref(), Some("blue"));
    });
}

/// How many shades `mount_scrolling` puts between "Red" and "Zinc".
const SHADES: usize = 30;

/// A select with more options than the window has room for, "Zinc" the last.
fn mount_scrolling(cx: &mut TestAppContext, chosen: &str, size: FluentSize) -> Mounted {
    mount_select(cx, Some(chosen), move |select| {
        select
            .with_size(size)
            .options(
                (0..SHADES).map(|at| ListboxOption::new(format!("s{at}"), format!("Shade {at}"))),
            )
            .option(ListboxOption::new("zinc", "Zinc"))
    })
}

#[gpui_kit::test]
fn a_scrolled_list_keeps_its_padding_at_the_ends_and_the_ring_whole(cx: &mut TestAppContext) {
    for size in [FluentSize::Small, FluentSize::Medium] {
        for scale in [1., 2.] {
            let context = &format!("{size:?} at {scale}x text");
            // Opening on the last option.
            let mounted = mount_scrolling(cx, "zinc", size);
            cx.update(|cx| FluentTheme::update(|theme| theme.set_text_scale(scale), cx));
            on(cx, mounted.window, |window, cx| {
                window.render_frame(cx);
                press(window, "tab", cx);
                press(window, "down", cx);
                assert_eq!(active(&mounted, cx).as_deref(), Some("zinc"));
                let at_end = |window: &Window, cx: &App| {
                    assert_list_at_end(window, part::LISTBOX, "zinc", context, cx);
                    assert_option_ring_is_whole(window, part::LISTBOX, "zinc", context, cx);
                };
                let at_start = |window: &Window, cx: &App| {
                    assert_list_at_start(window, part::LISTBOX, "red", context, cx);
                    assert_option_ring_is_whole(window, part::LISTBOX, "red", context, cx);
                };
                // The first frame of the open list, and the ones after it.
                at_end(window, cx);
                window.render_frame(cx);
                at_end(window, cx);

                press(window, "home", cx);
                at_start(window, cx);
                press(window, "end", cx);
                at_end(window, cx);

                // Every option on the way, in both directions.
                for (key, last) in [("up", "red"), ("down", "zinc")] {
                    while active(&mounted, cx).as_deref() != Some(last) {
                        press(window, key, cx);
                        let on = active(&mounted, cx).expect("an option is active");
                        assert_option_ring_is_whole(window, part::LISTBOX, &on, context, cx);
                    }
                    if last == "red" {
                        at_start(window, cx);
                    } else {
                        at_end(window, cx);
                    }
                }
                // Down stops at the last option and stays there.
                press(window, "down", cx);
                at_end(window, cx);

                // Typing goes past the last option to the first, and back.
                press(window, "r", cx);
                assert_eq!(active(&mounted, cx).as_deref(), Some("red"));
                at_start(window, cx);
            });
            // Long enough for the letters typed so far to be forgotten.
            on(cx, mounted.window, |window, cx| press(window, "escape", cx));
            std::thread::sleep(std::time::Duration::from_millis(600));
            on(cx, mounted.window, |window, cx| {
                press(window, "z", cx);
                assert_eq!(active(&mounted, cx).as_deref(), Some("zinc"));
                assert_list_at_end(window, part::LISTBOX, "zinc", context, cx);
                assert_option_ring_is_whole(window, part::LISTBOX, "zinc", context, cx);
            });
            cx.update(|cx| FluentTheme::update(|theme| theme.set_text_scale(1.), cx));
        }
    }
}

#[gpui_kit::test]
fn a_list_opens_on_an_option_in_the_middle_with_its_ring_whole(cx: &mut TestAppContext) {
    let mounted = mount_scrolling(cx, "s20", FluentSize::Medium);

    on(cx, mounted.window, |window, cx| {
        press(window, "tab", cx);
        press(window, "down", cx);
        assert_option_ring_is_whole(window, part::LISTBOX, "s20", "opened", cx);
        common::assert_arrows(window, true, true);
        let placed = bounds_of(window, "s20");
        window.render_frame(cx);
        assert_eq!(
            bounds_of(window, "s20"),
            placed,
            "the list does not move again"
        );

        // The wheel moves the list away from the active option, and it stays.
        window.scroll(
            part::LISTBOX,
            ScrollDelta::Pixels(point(px(0.), px(60.))),
            cx,
        );
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(bounds_of(window, "s20").top(), placed.top() + px(60.));
    });
}

#[gpui_kit::test]
fn a_list_that_fits_does_not_scroll(cx: &mut TestAppContext) {
    let mounted = mount_select(cx, Some("blue"), |select| select);

    on(cx, mounted.window, |window, cx| {
        press(window, "tab", cx);
        for key in ["down", "home", "end", "up"] {
            press(window, key, cx);
            common::assert_arrows(window, false, false);
            assert_list_at_start(window, part::LISTBOX, "red", key, cx);
            assert_list_at_end(window, part::LISTBOX, "violet", key, cx);
        }
    });
}

#[gpui_kit::test]
fn a_last_option_taller_than_the_popup_aligns_its_top_and_ring(cx: &mut TestAppContext) {
    let state: Rc<RefCell<Option<Entity<DropdownState>>>> = Rc::default();
    let window = mount(cx, gpui_kit::size(px(320.), px(140.)), move |window, cx| {
        let entity = state
            .borrow_mut()
            .get_or_insert_with(|| cx.new(|cx| DropdownState::new(window, cx)))
            .clone();
        vec![
            Select::new(ID, &entity)
                .w(px(250.))
                .accessibility_label("Choice")
                .option(ListboxOption::new("first", "First option"))
                .option(ListboxOption::new(
                    "tall",
                    "A long last option whose wrapped lines are taller than the open popup at double text size",
                ))
                .into_any_element(),
        ]
    });
    cx.update(|cx| FluentTheme::update(|theme| theme.set_text_scale(2.), cx));
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        press(window, "tab", cx);
        press(window, "down", cx);
        press(window, "end", cx);
        let list = common::list_viewport(window, part::LISTBOX);
        let tall = bounds_of(window, "tall");
        let ring = cx.fluent().stroke.thick;
        assert!(
            tall.size.height > list.size.height,
            "the last option must exceed the popup height: {tall:?} vs {list:?}"
        );
        assert_eq!(
            tall.top() - ring,
            list.top(),
            "a tall last option keeps its top and ring inside the popup"
        );
    });
    cx.update(|cx| FluentTheme::update(|theme| theme.set_text_scale(1.), cx));
}

#[gpui_kit::test]
fn disabled_ends_and_rtl_keep_padding_and_ring_whole(cx: &mut TestAppContext) {
    cx.update(|cx| {
        fluent_components::init(cx);
        gpui_kit::base::LayoutDirection::Rtl.set_global(cx);
    });
    let state: Rc<RefCell<Option<Entity<DropdownState>>>> = Rc::default();
    let window = mount(cx, SMALL_WINDOW, move |window, cx| {
        let entity = state
            .borrow_mut()
            .get_or_insert_with(|| cx.new(|cx| DropdownState::new(window, cx)))
            .clone();
        vec![
            Select::new(ID, &entity)
                .accessibility_label("Option")
                .option(ListboxOption::new("first", "First").disabled(true))
                .options(
                    (0..30).map(|at| ListboxOption::new(format!("o{at}"), format!("Opt {at}"))),
                )
                .option(ListboxOption::new("last", "Last").disabled(true))
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        press(window, "tab", cx);
        press(window, "down", cx);
        // Select skips the disabled first option for its value, so Up reaches it.
        press(window, "up", cx);
        assert_list_at_start(window, part::LISTBOX, "first", "rtl disabled start", cx);
        assert_option_ring_is_whole(window, part::LISTBOX, "first", "rtl disabled start", cx);
        press(window, "end", cx);
        assert_list_at_end(window, part::LISTBOX, "last", "rtl disabled end", cx);
        assert_option_ring_is_whole(window, part::LISTBOX, "last", "rtl disabled end", cx);
        press(window, "home", cx);
        assert_list_at_start(window, part::LISTBOX, "first", "rtl disabled home", cx);
        assert_option_ring_is_whole(window, part::LISTBOX, "first", "rtl disabled home", cx);
    });
    cx.update(|cx| gpui_kit::base::LayoutDirection::Ltr.set_global(cx));
}

#[gpui_kit::test]
fn a_disabled_select_does_not_open_or_take_focus(cx: &mut TestAppContext) {
    let mounted = mount_select(cx, Some("red"), |select| select.disabled(true));

    on(cx, mounted.window, |window, cx| {
        window.click(ID, cx);
        window.render_frame(cx);
        assert!(!is_open(&mounted, cx));
        press(window, "tab", cx);
        assert!(!focused(&mounted, window, cx));
        press(window, "down", cx);
        assert!(!is_open(&mounted, cx));
        assert_eq!(window.find(ID).disabled(), Some(true));
    });
}

// Each select's node carries the select's own id, so two selects with the
// same name, one disabled, are told apart by what made them: the audit
// matches a node to the element it came from by that id.
#[gpui_kit::test]
fn each_select_s_node_carries_its_own_id(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |window, cx| {
        [("enabled", false), ("disabled", true)]
            .map(|(id, disabled)| {
                let state = cx.new(|cx| DropdownState::new(window, cx));
                Select::new(id, &state)
                    .options(options())
                    .accessibility_label("Colour")
                    .disabled(disabled)
                    .into_any_element()
            })
            .into()
    });

    on(cx, window, |window, _| {
        let nodes = window.find_all_by_role(Role::ComboBox);
        assert_eq!(nodes.len(), 2);
        for (id, disabled) in [("enabled", false), ("disabled", true)] {
            let node = window.find(id);
            assert_eq!(node.role(), Some(Role::ComboBox), "{id}");
            assert_eq!(node.label(), Some("Colour"), "{id}");
            assert_eq!(node.disabled() == Some(true), disabled, "{id}");
        }
    });
}

// -- What it shows --------------------------------------------------------------

#[gpui_kit::test]
fn without_a_value_it_shows_its_first_option(cx: &mut TestAppContext) {
    let mounted = mount_select(cx, None, |select| select);

    on(cx, mounted.window, |window, cx| {
        assert_eq!(window.find(ID).value(), Some("Red"));
        // The list opens on it too, as on a chosen value.
        press(window, "tab", cx);
        press(window, "down", cx);
        assert_eq!(active(&mounted, cx).as_deref(), Some("red"));
    });
}

#[gpui_kit::test]
fn the_value_shown_skips_disabled_options_and_unknown_values(cx: &mut TestAppContext) {
    let state: Rc<RefCell<Option<Entity<DropdownState>>>> = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let state = state.clone();
        move |window, cx| {
            let entity = state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| DropdownState::new(window, cx)))
                .clone();
            vec![
                Select::new(ID, &entity)
                    .option(ListboxOption::new("none", "None").disabled(true))
                    .options(options())
                    .selected_value("teal")
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find(ID).value(), Some("Red"));
    });
    let entity = state.borrow().clone().expect("the select has rendered");
    let select = Select::new(ID, &entity)
        .option(ListboxOption::new("none", "None").disabled(true))
        .options(options())
        .selected_value("teal");
    assert_eq!(select.value().map(|value| value.as_ref()), Some("red"));
}

#[gpui_kit::test]
fn without_a_width_it_is_as_wide_as_its_widest_option(cx: &mut TestAppContext) {
    let narrow = mount_select(cx, Some("red"), |select| select);
    let narrow_width = on(cx, narrow.window, |window, _| {
        window.find(ID).bounds().size.width
    });
    let wide = mount_select(cx, Some("red"), |select| {
        select.option(ListboxOption::new("long", "A much longer colour name"))
    });
    let wide_width = on(cx, wide.window, |window, _| {
        window.find(ID).bounds().size.width
    });
    // Red is shown in both; only the widest option differs.
    assert!(wide_width > narrow_width + px(60.));
    // And no wider than its padding and the text: the medium select's 12px
    // and 34px of padding inside a 1px stroke on each side.
    assert!(narrow_width < px(100.));
}

#[gpui_kit::test]
fn a_width_set_through_styled_is_the_frames(cx: &mut TestAppContext) {
    let mounted = mount_select(cx, Some("red"), |select| select.w(px(120.)));

    on(cx, mounted.window, |window, cx| {
        assert_eq!(window.find(ID).bounds().size.width, px(120.));
        assert_eq!(window.find(part::ROOT).bounds().size.width, px(120.));
        // The list hangs below the frame and is as wide as it would be for
        // a Dropdown: never narrower than its own 160px.
        window.click(ID, cx);
        window.render_frame(cx);
        let frame = window.find(ID).bounds();
        let list = window.find(part::LISTBOX).bounds();
        assert_eq!(list.size.width, px(160.));
        assert_eq!(list.origin.x, frame.origin.x);
        assert_eq!(list.origin.y, frame.bottom() + px(2.));
    });
}

#[gpui_kit::test]
fn the_sizes_are_fluents_control_heights(cx: &mut TestAppContext) {
    for (size, height) in [
        (FluentSize::Small, 24.),
        (FluentSize::Medium, 32.),
        (FluentSize::Large, 40.),
    ] {
        let mounted = mount_select(cx, None, move |select| select.with_size(size));
        on(cx, mounted.window, |window, _| {
            assert_eq!(window.find(ID).bounds().size.height, px(height));
        });
    }
}

// -- Accessibility --------------------------------------------------------------

#[gpui_kit::test]
fn the_frame_is_a_named_combobox_with_its_value_and_state(cx: &mut TestAppContext) {
    let mounted = mount_select(cx, Some("blue"), |select| select);

    on(cx, mounted.window, |window, cx| {
        let frame = window.find(ID);
        assert_eq!(frame.role(), Some(Role::ComboBox));
        assert_eq!(frame.label(), Some("Colour"));
        assert_eq!(frame.value(), Some("Blue"));
        assert_eq!(frame.expanded(), Some(false));

        press(window, "tab", cx);
        press(window, "down", cx);
        assert_eq!(window.find(ID).expanded(), Some(true));
        let options = window.find_all_by_role(Role::ListBoxOption);
        assert_eq!(options.len(), 4);
    });
}

#[gpui_kit::test]
fn groups_are_the_dropdowns(cx: &mut TestAppContext) {
    let mounted = mount_select(cx, Some("red"), |select| {
        select.group(ListboxGroup::new("Greys").option(ListboxOption::new("grey", "Grey")))
    });

    on(cx, mounted.window, |window, cx| {
        window.click(ID, cx);
        window.render_frame(cx);
        assert_eq!(window.find_all_by_role(Role::Group).len(), 1);
        window.click("grey", cx);
        window.render_frame(cx);
    });
    assert_eq!(chosen(&mounted).as_deref(), Some("grey"));
}

#[gpui_kit::test]
fn builders_set_what_the_readers_report(cx: &mut TestAppContext) {
    let mounted = mount_select(cx, None, |select| select);

    let select = Select::new(ID, &mounted.state);
    assert_eq!(select.appearance(), InputAppearance::Outline);
    assert!(!select.is_invalid());
    assert!(!select.is_disabled());
    assert_eq!(select.value(), None);
    let select = select
        .with_appearance(InputAppearance::Underline)
        .invalid(true)
        .disabled(true)
        .options(options())
        .selected_value("blue");
    assert_eq!(select.appearance(), InputAppearance::Underline);
    assert!(select.is_invalid());
    assert!(select.is_disabled());
    assert_eq!(select.value().map(|value| value.as_ref()), Some("blue"));
}

// -- In a field -------------------------------------------------------------------

#[gpui_kit::test]
fn a_field_sizes_names_and_marks_a_select(cx: &mut TestAppContext) {
    let state: Rc<RefCell<Option<Entity<DropdownState>>>> = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let state = state.clone();
        move |window, cx| {
            let entity = state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| DropdownState::new(window, cx)))
                .clone();
            vec![
                Field::new("field", "Colour")
                    .with_size(FluentSize::Large)
                    .with_validation(FieldValidationState::Error, "Choose a colour")
                    .control(Select::new(ID, &entity).options(options()))
                    .w(px(320.))
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        let frame = window.find(ID);
        assert_eq!(frame.role(), Some(Role::ComboBox));
        assert!(
            frame
                .label()
                .is_some_and(|label| label.starts_with("Colour")),
            "{:?}",
            frame.label()
        );
        assert_eq!(window.find(ID).bounds().size.width, px(320.));
        assert_eq!(window.find(ID).bounds().size.height, px(40.));
    });
}

#[gpui_kit::test]
fn rtl_mirrors_select_chevron_to_the_left_edge(cx: &mut TestAppContext) {
    let measure = |cx: &mut TestAppContext, dir: gpui_kit::base::LayoutDirection| {
        cx.update(|cx| gpui_kit::base::LayoutDirection::set_global(dir, cx));
        let mounted = mount_select(cx, Some("red"), |select| select.w(px(200.)));
        on(cx, mounted.window, |window, _| {
            (window.find(ID).bounds(), window.find(part::ICON).bounds())
        })
    };

    let (ltr_frame, ltr_icon) = measure(cx, gpui_kit::base::LayoutDirection::Ltr);
    let (rtl_frame, rtl_icon) = measure(cx, gpui_kit::base::LayoutDirection::Rtl);

    assert!(ltr_icon.center().x > ltr_frame.center().x);
    assert!(
        rtl_icon.center().x < rtl_frame.center().x,
        "Select chevron should sit on the left edge in RTL"
    );
    assert_eq!(
        ltr_frame.right() - ltr_icon.right(),
        rtl_icon.left() - rtl_frame.left()
    );
}

#[gpui_kit::test]
fn closed_select_consumes_up_and_down_after_opening(cx: &mut TestAppContext) {
    use gpui_kit::base::actions::{SelectDown, SelectUp};

    let state: Rc<RefCell<Option<Entity<DropdownState>>>> = Rc::default();
    let leaked_up = Rc::new(Cell::new(0));
    let leaked_down = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let (state, leaked_up, leaked_down) =
            (state.clone(), leaked_up.clone(), leaked_down.clone());
        move |window, cx| {
            let entity = state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| DropdownState::new(window, cx)))
                .clone();
            let (up, down) = (leaked_up.clone(), leaked_down.clone());
            vec![
                div()
                    .on_action(move |_: &SelectUp, _, _| up.set(up.get() + 1))
                    .on_action(move |_: &SelectDown, _, _| down.set(down.get() + 1))
                    .child(Select::new(ID, &entity).options(options()))
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| window.render_frame(cx));
    let entity = state.borrow().clone().expect("select rendered");

    for key in ["down", "up"] {
        on(cx, window, |window, cx| {
            entity.focus_handle(cx).focus(window, cx);
            window.render_frame(cx);
            window.press(key, cx);
            window.render_frame(cx);
            assert!(entity.read(cx).is_open(), "{key} opens closed select");
            window.press("escape", cx);
            window.render_frame(cx);
            assert!(!entity.read(cx).is_open(), "escape closes select");
        });
    }
    assert_eq!(
        (leaked_up.get(), leaked_down.get()),
        (0, 0),
        "opening a closed Select on Up/Down must consume the action"
    );
}

// -- Live-region popup announcements ------------------------------------------

#[gpui_kit::test]
fn live_status_announces_keyboard_navigation_typeahead_and_states(cx: &mut TestAppContext) {
    use common::{announced_statuses, assert_single_status};
    use gpui_kit::test::TestEventExt as _;
    use std::time::Duration;

    let mounted = mount_select(cx, Some("red"), |select| {
        select.group(ListboxGroup::new("Greys").option(ListboxOption::new("grey", "Grey")))
    });

    // Closed first frame: stable status node is present and silent.
    let status_id = assert_single_status(&announced_statuses(cx, mounted.window), None);

    // Inactive window stays silent even when opened by keyboard.
    on(cx, mounted.window, |window, cx| {
        press(window, "tab", cx);
        press(window, "down", cx);
        assert!(is_open(&mounted, cx));
    });
    assert_eq!(
        assert_single_status(&announced_statuses(cx, mounted.window), None),
        status_id
    );
    on(cx, mounted.window, |window, cx| press(window, "escape", cx));

    common::activate(cx, mounted.window);

    // Pointer-only opening and hovering options stay silent.
    on(cx, mounted.window, |window, cx| {
        window.click(ID, cx);
        window.render_frame(cx);
        assert!(is_open(&mounted, cx));
        let hover_target = window.find("green").bounds().center();
        window.pointer_move(hover_target, None, cx);
        window.render_frame(cx);
    });
    assert_eq!(
        assert_single_status(&announced_statuses(cx, mounted.window), None),
        status_id
    );

    // Close with Escape, then open via keyboard Down: announces chosen option with selected state.
    on(cx, mounted.window, |window, cx| {
        press(window, "escape", cx);
        press(window, "down", cx);
        assert!(is_open(&mounted, cx));
        assert!(focused(&mounted, window, cx));
    });
    assert_eq!(
        assert_single_status(
            &announced_statuses(cx, mounted.window),
            Some("Red, selected, 1 of 5")
        ),
        status_id
    );

    // Down/Up/Home/End walk enabled, disabled and grouped options (heading excluded from count).
    for (stroke, expected) in [
        ("down", "Green, 2 of 5"),
        ("down", "Blue, 3 of 5"),
        ("down", "Violet, disabled, 4 of 5"),
        ("enter", "Violet, disabled, 4 of 5"),
        ("end", "Grey, 5 of 5"),
        ("down", "Grey, 5 of 5"),
        ("home", "Red, selected, 1 of 5"),
        ("up", "Red, selected, 1 of 5"),
    ] {
        on(cx, mounted.window, |window, cx| press(window, stroke, cx));
        assert_eq!(
            assert_single_status(&announced_statuses(cx, mounted.window), Some(expected)),
            status_id
        );
    }

    // Type-ahead while open announces the matched option.
    on(cx, mounted.window, |window, cx| press(window, "g", cx));
    assert_eq!(
        assert_single_status(
            &announced_statuses(cx, mounted.window),
            Some("Green, 2 of 5")
        ),
        status_id
    );
    on(cx, mounted.window, |window, cx| press(window, "g", cx));
    assert_eq!(
        assert_single_status(
            &announced_statuses(cx, mounted.window),
            Some("Grey, 5 of 5")
        ),
        status_id
    );

    // Escape closes silently.
    on(cx, mounted.window, |window, cx| press(window, "escape", cx));
    assert_eq!(
        assert_single_status(&announced_statuses(cx, mounted.window), None),
        status_id
    );

    // Type-ahead from closed opens and announces the matched option.
    cx.executor().advance_clock(Duration::from_millis(600));
    on(cx, mounted.window, |window, cx| press(window, "b", cx));
    assert_eq!(
        assert_single_status(
            &announced_statuses(cx, mounted.window),
            Some("Blue, 3 of 5")
        ),
        status_id
    );

    // Choosing closes silently; the trigger value announces the chosen option once.
    on(cx, mounted.window, |window, cx| press(window, "enter", cx));
    assert_eq!(chosen(&mounted).as_deref(), Some("blue"));
    assert!(!on(cx, mounted.window, |_, cx| is_open(&mounted, cx)));
    assert_eq!(
        on(cx, mounted.window, |window, _| {
            window.find(ID).value().map(str::to_owned)
        }),
        Some("Blue".to_owned())
    );
    assert_eq!(
        assert_single_status(&announced_statuses(cx, mounted.window), None),
        status_id
    );

    // Reopening via Space announces the newly chosen option with selected state.
    on(cx, mounted.window, |window, cx| press(window, "space", cx));
    assert_eq!(
        assert_single_status(
            &announced_statuses(cx, mounted.window),
            Some("Blue, selected, 3 of 5")
        ),
        status_id
    );

    // Lost focus closes and clears silently.
    on(cx, mounted.window, |window, cx| {
        window.blur(cx);
        window.render_frame(cx);
    });
    cx.run_until_parked();
    on(cx, mounted.window, |window, cx| window.render_frame(cx));
    assert_eq!(
        assert_single_status(&announced_statuses(cx, mounted.window), None),
        status_id
    );

    // Disabled select stays silent.
    let disabled = mount_select(cx, Some("red"), |s| s.disabled(true));
    common::activate(cx, disabled.window);
    assert_single_status(&announced_statuses(cx, disabled.window), None);
}

#[gpui_kit::test]
fn live_status_isolates_two_selects_in_one_window(cx: &mut TestAppContext) {
    use common::announced_statuses;

    let first: Rc<RefCell<Option<Entity<DropdownState>>>> = Rc::default();
    let second: Rc<RefCell<Option<Entity<DropdownState>>>> = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let (first, second) = (first.clone(), second.clone());
        move |window, cx| {
            let a = first
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| DropdownState::new(window, cx)))
                .clone();
            let b = second
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| DropdownState::new(window, cx)))
                .clone();
            vec![
                Select::new("first", &a)
                    .options([
                        ListboxOption::new("a1", "Alpha"),
                        ListboxOption::new("a2", "Beta"),
                    ])
                    .selected_value("a1")
                    .accessibility_label("First")
                    .into_any_element(),
                Select::new("second", &b)
                    .options([
                        ListboxOption::new("b1", "Gamma"),
                        ListboxOption::new("b2", "Delta"),
                    ])
                    .selected_value("b1")
                    .accessibility_label("Second")
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| window.render_frame(cx));
    let first = first.borrow().clone().unwrap();
    let second = second.borrow().clone().unwrap();
    common::activate(cx, window);

    let statuses = announced_statuses(cx, window);
    assert_eq!(statuses.len(), 2);
    assert_ne!(statuses[0].0, statuses[1].0);
    assert!(
        statuses
            .iter()
            .all(|(_, _, aria)| aria.get("label").is_none())
    );

    on(cx, window, |window, cx| {
        first.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        press(window, "down", cx);
        press(window, "down", cx);
    });
    let active_texts: Vec<_> = announced_statuses(cx, window)
        .into_iter()
        .filter_map(|(_, _, aria)| aria["label"].as_str().map(str::to_owned))
        .collect();
    assert_eq!(active_texts, ["Beta, 2 of 2"]);

    on(cx, window, |window, cx| {
        second.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
    });
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        press(window, "down", cx);
    });
    let active_texts: Vec<_> = announced_statuses(cx, window)
        .into_iter()
        .filter_map(|(_, _, aria)| aria["label"].as_str().map(str::to_owned))
        .collect();
    assert_eq!(active_texts, ["Gamma, selected, 1 of 2"]);
}
