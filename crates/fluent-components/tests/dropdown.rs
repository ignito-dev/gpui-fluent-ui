//! UI integration tests for [`fluent_components::Dropdown`].
//!
//! Base's `Select` gives the trigger its role, its expanded state, the keys
//! that open and dismiss it, and focus returning to it. The option list is
//! the styled layer's own: the active option, Up and Down, Home and End,
//! typeahead, choosing, and the list's accessibility. These tests go through
//! the flows a user performs.

mod common;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use common::{
    SMALL_WINDOW, announced, announced_node, assert_list_at_end, assert_list_at_start,
    assert_option_ring_is_whole, bounds_of, mount, on,
};
use fluent_components::dropdown::part;
use fluent_components::menu::part as menu_part;
use fluent_components::{
    Button, ContextMenu, Dropdown, DropdownState, ListboxGroup, ListboxOption, MenuItem, MenuList,
};
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::test::{TestEventExt as _, TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Entity, Focusable as _, InteractiveElement as _,
    IntoElement as _, MouseButton, ParentElement as _, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, TestAppContext, Window, div, px,
};

/// The dropdown's id, which its trigger is observed under.
const ID: &str = "fruit";

struct Mounted {
    window: AnyWindowHandle,
    state: Entity<DropdownState>,
    /// What the dropdown has chosen: written by its `on_change`.
    selected: Rc<RefCell<Vec<SharedString>>>,
}

fn options() -> Vec<ListboxOption> {
    vec![
        ListboxOption::new("apple", "Apple"),
        ListboxOption::new("banana", "Banana"),
        ListboxOption::new("blueberry", "Blueberry"),
        ListboxOption::new("cherry", "Cherry").disabled(true),
    ]
}

/// Mounts a dropdown of four fruits, the last disabled, and a group of two,
/// configured by `configure`, with `selected` chosen.
fn mount_dropdown(
    cx: &mut TestAppContext,
    selected: &[&str],
    configure: impl Fn(Dropdown) -> Dropdown + 'static,
) -> Mounted {
    let state: Rc<RefCell<Option<Entity<DropdownState>>>> = Rc::default();
    let chosen = Rc::new(RefCell::new(
        selected
            .iter()
            .map(|value| SharedString::from(*value))
            .collect::<Vec<_>>(),
    ));
    let window = mount(cx, SMALL_WINDOW, {
        let state = state.clone();
        let chosen = chosen.clone();
        move |window, cx| {
            let entity = state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| DropdownState::new(window, cx)))
                .clone();
            let write = chosen.clone();
            vec![
                configure(
                    Dropdown::new(ID, &entity)
                        .options(options())
                        .group(
                            ListboxGroup::new("Vegetables")
                                .option(ListboxOption::new("carrot", "Carrot"))
                                .option(ListboxOption::new("leek", "Leek")),
                        )
                        .selected_values(chosen.borrow().clone())
                        .placeholder("Pick a fruit")
                        .accessibility_label("Fruit")
                        .on_change(move |values, _, _| *write.borrow_mut() = values.to_vec()),
                )
                .into_any_element(),
                // Somewhere else to press, below the closed dropdown and
                // clear of where the list hangs.
                div()
                    .id("elsewhere")
                    .test_support()
                    .ml(px(400.))
                    .size(px(40.))
                    .into_any_element(),
            ]
        }
    });
    // A second frame, for the state entity the first one made.
    on(cx, window, |window, cx| window.render_frame(cx));
    let state = state.borrow().clone().expect("the dropdown has rendered");
    Mounted {
        window,
        state,
        selected: chosen,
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

fn selected(mounted: &Mounted) -> Vec<String> {
    mounted
        .selected
        .borrow()
        .iter()
        .map(|value| value.to_string())
        .collect()
}

fn trigger_focused(mounted: &Mounted, window: &Window, cx: &App) -> bool {
    mounted.state.read(cx).focus_handle(cx).is_focused(window)
}

/// Presses a key and draws the frame after it.
fn press(window: &mut Window, key: &str, cx: &mut App) {
    window.press(key, cx);
    window.render_frame(cx);
}

// -- Pointer ------------------------------------------------------------------

#[gpui_kit::test]
fn clicking_the_trigger_opens_the_list_and_focuses_it(cx: &mut TestAppContext) {
    let mounted = mount_dropdown(cx, &[], |dropdown| dropdown);

    on(cx, mounted.window, |window, cx| {
        assert!(window.try_find(part::LISTBOX).is_none());
        window.click(part::BUTTON, cx);
        window.render_frame(cx);
        assert!(is_open(&mounted, cx));
        assert!(trigger_focused(&mounted, window, cx));
        assert!(window.try_find(part::LISTBOX).is_some());
    });
}

#[gpui_kit::test]
fn clicking_an_option_chooses_it_and_closes_the_list(cx: &mut TestAppContext) {
    let mounted = mount_dropdown(cx, &[], |dropdown| dropdown);

    on(cx, mounted.window, |window, cx| {
        window.click(part::BUTTON, cx);
        window.render_frame(cx);
        window.click("banana", cx);
        window.render_frame(cx);
        assert_eq!(selected(&mounted), ["banana"]);
        assert!(!is_open(&mounted, cx));
        assert!(trigger_focused(&mounted, window, cx));
    });
}

#[gpui_kit::test]
fn a_disabled_option_cannot_be_chosen(cx: &mut TestAppContext) {
    let mounted = mount_dropdown(cx, &["apple"], |dropdown| dropdown);

    on(cx, mounted.window, |window, cx| {
        window.click(part::BUTTON, cx);
        window.render_frame(cx);
        window.click("cherry", cx);
        window.render_frame(cx);
        assert_eq!(selected(&mounted), ["apple"]);
        assert!(is_open(&mounted, cx));
    });
}

#[gpui_kit::test]
fn a_press_outside_closes_the_list(cx: &mut TestAppContext) {
    let mounted = mount_dropdown(cx, &[], |dropdown| dropdown);

    on(cx, mounted.window, |window, cx| {
        window.click(part::BUTTON, cx);
        window.render_frame(cx);
        assert!(is_open(&mounted, cx));
        window.click("elsewhere", cx);
        window.render_frame(cx);
        assert!(!is_open(&mounted, cx));
    });
}

#[gpui_kit::test]
fn clicking_the_trigger_again_closes_the_list(cx: &mut TestAppContext) {
    let mounted = mount_dropdown(cx, &[], |dropdown| dropdown);

    on(cx, mounted.window, |window, cx| {
        window.click(part::BUTTON, cx);
        window.render_frame(cx);
        window.click(part::BUTTON, cx);
        window.render_frame(cx);
        assert!(!is_open(&mounted, cx));
    });
}

// -- Keyboard -----------------------------------------------------------------

#[gpui_kit::test]
fn down_opens_the_list_on_the_selected_option(cx: &mut TestAppContext) {
    let mounted = mount_dropdown(cx, &["blueberry"], |dropdown| dropdown);

    on(cx, mounted.window, |window, cx| {
        press(window, "tab", cx);
        assert!(trigger_focused(&mounted, window, cx));
        press(window, "down", cx);
        assert!(is_open(&mounted, cx));
        assert_eq!(active(&mounted, cx).as_deref(), Some("blueberry"));
        // Focus stays on the trigger while the keyboard is in the list.
        assert!(trigger_focused(&mounted, window, cx));
    });
}

#[gpui_kit::test]
fn arrows_move_the_active_option_and_enter_chooses_it(cx: &mut TestAppContext) {
    let mounted = mount_dropdown(cx, &[], |dropdown| dropdown);

    on(cx, mounted.window, |window, cx| {
        press(window, "tab", cx);
        press(window, "down", cx);
        assert_eq!(active(&mounted, cx).as_deref(), Some("apple"));
        press(window, "down", cx);
        press(window, "down", cx);
        assert_eq!(active(&mounted, cx).as_deref(), Some("blueberry"));
        press(window, "up", cx);
        assert_eq!(active(&mounted, cx).as_deref(), Some("banana"));
        press(window, "enter", cx);
        assert_eq!(selected(&mounted), ["banana"]);
        assert!(!is_open(&mounted, cx));
        assert!(trigger_focused(&mounted, window, cx));
    });
}

#[gpui_kit::test]
fn the_active_option_stops_at_either_end(cx: &mut TestAppContext) {
    let mounted = mount_dropdown(cx, &[], |dropdown| dropdown);

    on(cx, mounted.window, |window, cx| {
        press(window, "tab", cx);
        press(window, "down", cx);
        press(window, "up", cx);
        assert_eq!(active(&mounted, cx).as_deref(), Some("apple"));
        press(window, "end", cx);
        assert_eq!(active(&mounted, cx).as_deref(), Some("leek"));
        press(window, "down", cx);
        assert_eq!(active(&mounted, cx).as_deref(), Some("leek"));
        press(window, "home", cx);
        assert_eq!(active(&mounted, cx).as_deref(), Some("apple"));
    });
}

#[gpui_kit::test]
fn a_scrolled_list_of_groups_shows_each_option_and_the_first_label(cx: &mut TestAppContext) {
    let mounted = mount(cx, SMALL_WINDOW, {
        let state: Rc<RefCell<Option<Entity<DropdownState>>>> = Rc::default();
        move |window, cx| {
            let state = state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| DropdownState::new(window, cx)))
                .clone();
            let dropdown = (0..3).fold(Dropdown::new(ID, &state), |dropdown, group| {
                dropdown.group(
                    ListboxGroup::new(format!("Group {group}")).options((0..12).map(|at| {
                        let at = group * 12 + at;
                        ListboxOption::new(format!("o{at}"), format!("Option {at}"))
                    })),
                )
            });
            vec![dropdown.accessibility_label("Option").into_any_element()]
        }
    });
    on(cx, mounted, |window, cx| {
        window.render_frame(cx);
        press(window, "tab", cx);
        press(window, "down", cx);
        assert_list_at_start(window, part::LISTBOX, "group-0", "opened", cx);
        let ring = |window: &Window, at: usize, cx: &App| {
            assert_option_ring_is_whole(window, part::LISTBOX, &format!("o{at}"), "", cx)
        };
        for at in 1..36 {
            press(window, "down", cx);
            ring(window, at, cx);
        }
        assert_list_at_end(window, part::LISTBOX, "group-2", "at the last", cx);
        for at in (0..35).rev() {
            press(window, "up", cx);
            ring(window, at, cx);
            // The first option of a group comes with the group's label.
            if at % 12 == 0 {
                let group = bounds_of(window, format!("group-{}", at / 12));
                let list = bounds_of(window, part::LISTBOX);
                assert!(group.top() >= list.top(), "o{at}: {group:?} in {list:?}");
            }
        }
        assert_list_at_start(window, part::LISTBOX, "group-0", "back at the first", cx);
        press(window, "end", cx);
        assert_list_at_end(window, part::LISTBOX, "group-2", "End", cx);
        ring(window, 35, cx);
        press(window, "home", cx);
        assert_list_at_start(window, part::LISTBOX, "group-0", "Home", cx);
        ring(window, 0, cx);
    });
}

#[gpui_kit::test]
fn a_group_label_does_not_push_its_first_option_out_of_a_low_list(cx: &mut TestAppContext) {
    // Room for an option with its ring, and not for a label as well.
    let mounted = mount(cx, gpui_kit::size(px(320.), px(70.)), {
        let state: Rc<RefCell<Option<Entity<DropdownState>>>> = Rc::default();
        move |window, cx| {
            let state = state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| DropdownState::new(window, cx)))
                .clone();
            let dropdown = (0..3).fold(Dropdown::new(ID, &state), |dropdown, group| {
                dropdown.group(
                    ListboxGroup::new(format!("Group {group}")).options((0..2).map(|at| {
                        let at = group * 2 + at;
                        ListboxOption::new(format!("o{at}"), format!("Option {at}"))
                    })),
                )
            });
            vec![dropdown.accessibility_label("Option").into_any_element()]
        }
    });
    on(cx, mounted, |window, cx| {
        window.render_frame(cx);
        press(window, "tab", cx);
        press(window, "down", cx);
        let first = bounds_of(window, "group-0").top();
        let option = bounds_of(window, "o0").bottom();
        let room = bounds_of(window, part::LISTBOX).size.height;
        assert!(
            option - first > room,
            "the label and the option must not fit"
        );
        press(window, "end", cx);
        for at in (0..5).rev() {
            press(window, "up", cx);
            assert_option_ring_is_whole(window, part::LISTBOX, &format!("o{at}"), "", cx);
        }
    });
}

#[gpui_kit::test]
fn space_opens_the_list_and_chooses_the_active_option(cx: &mut TestAppContext) {
    let mounted = mount_dropdown(cx, &[], |dropdown| dropdown);

    on(cx, mounted.window, |window, cx| {
        press(window, "tab", cx);
        press(window, "space", cx);
        assert!(is_open(&mounted, cx));
        press(window, "down", cx);
        press(window, "space", cx);
        assert_eq!(selected(&mounted), ["banana"]);
        assert!(!is_open(&mounted, cx));
    });
}

#[gpui_kit::test]
fn escape_closes_the_list_and_keeps_focus_on_the_trigger(cx: &mut TestAppContext) {
    let mounted = mount_dropdown(cx, &["apple"], |dropdown| dropdown);

    on(cx, mounted.window, |window, cx| {
        press(window, "tab", cx);
        press(window, "down", cx);
        press(window, "down", cx);
        press(window, "escape", cx);
        assert!(!is_open(&mounted, cx));
        assert_eq!(selected(&mounted), ["apple"]);
        assert!(trigger_focused(&mounted, window, cx));
    });
}

#[gpui_kit::test]
fn enter_on_a_disabled_option_chooses_nothing(cx: &mut TestAppContext) {
    let mounted = mount_dropdown(cx, &[], |dropdown| dropdown);

    on(cx, mounted.window, |window, cx| {
        press(window, "tab", cx);
        press(window, "down", cx);
        for _ in 0..3 {
            press(window, "down", cx);
        }
        // The disabled option is reached, so it is read out.
        assert_eq!(active(&mounted, cx).as_deref(), Some("cherry"));
        press(window, "enter", cx);
        assert!(selected(&mounted).is_empty());
    });
}

#[gpui_kit::test]
fn typing_jumps_to_the_option_it_starts(cx: &mut TestAppContext) {
    let mounted = mount_dropdown(cx, &[], |dropdown| dropdown);

    on(cx, mounted.window, |window, cx| {
        press(window, "tab", cx);
        // Typing on a closed dropdown opens it.
        press(window, "b", cx);
        assert!(is_open(&mounted, cx));
        assert_eq!(active(&mounted, cx).as_deref(), Some("banana"));
        // The same letter again moves on to the next that starts with it.
        press(window, "b", cx);
        assert_eq!(active(&mounted, cx).as_deref(), Some("blueberry"));
    });
    // Half a second without a key starts the search over.
    cx.executor().advance_clock(Duration::from_millis(600));
    on(cx, mounted.window, |window, cx| {
        press(window, "l", cx);
        assert_eq!(active(&mounted, cx).as_deref(), Some("leek"));
    });
}

#[gpui_kit::test]
fn typing_more_letters_narrows_the_search(cx: &mut TestAppContext) {
    let mounted = mount_dropdown(cx, &[], |dropdown| dropdown);

    on(cx, mounted.window, |window, cx| {
        press(window, "tab", cx);
        press(window, "b", cx);
        press(window, "l", cx);
        assert_eq!(active(&mounted, cx).as_deref(), Some("blueberry"));
    });
}

#[gpui_kit::test]
fn focus_leaving_closes_the_list(cx: &mut TestAppContext) {
    let mounted = mount_dropdown(cx, &[], |dropdown| dropdown);
    // GPUI reports focus moving only in the active window.
    on(cx, mounted.window, |window, _| window.activate_window());
    cx.run_until_parked();

    on(cx, mounted.window, |window, cx| {
        press(window, "tab", cx);
        press(window, "down", cx);
        assert!(is_open(&mounted, cx));
        window.blur(cx);
        window.render_frame(cx);
    });
    // The blur is reported once the update that caused it is done.
    cx.run_until_parked();
    on(cx, mounted.window, |window, cx| {
        window.render_frame(cx);
        assert!(!is_open(&mounted, cx));
    });
}

// -- Multiselect and clearing -------------------------------------------------

#[gpui_kit::test]
fn a_multiselect_list_toggles_options_and_stays_open(cx: &mut TestAppContext) {
    let mounted = mount_dropdown(cx, &["apple"], |dropdown| dropdown.multiselect(true));

    on(cx, mounted.window, |window, cx| {
        press(window, "tab", cx);
        press(window, "down", cx);
        press(window, "down", cx);
        press(window, "enter", cx);
        assert_eq!(selected(&mounted), ["apple", "banana"]);
        assert!(is_open(&mounted, cx));
        press(window, "up", cx);
        press(window, "enter", cx);
        assert_eq!(selected(&mounted), ["banana"]);
        window.click("blueberry", cx);
        window.render_frame(cx);
        assert_eq!(selected(&mounted), ["banana", "blueberry"]);
        assert!(is_open(&mounted, cx));
    });
}

#[gpui_kit::test]
fn the_clear_button_takes_the_chevrons_place_and_clears(cx: &mut TestAppContext) {
    let mounted = mount_dropdown(cx, &["apple"], |dropdown| dropdown.clearable(true));

    on(cx, mounted.window, |window, cx| {
        assert!(window.try_find(part::EXPAND_ICON).is_none());
        let clear = window.find(part::CLEAR_BUTTON);
        assert_eq!(clear.role(), Some(Role::Button));
        assert_eq!(clear.label(), Some("Clear selection"));
        window.click(part::CLEAR_BUTTON, cx);
        window.render_frame(cx);
        assert!(selected(&mounted).is_empty());
        // Nothing chosen: the chevron is back.
        assert!(window.try_find(part::CLEAR_BUTTON).is_none());
        assert!(window.try_find(part::EXPAND_ICON).is_some());
    });
}

#[gpui_kit::test]
fn backspace_clears_a_clearable_dropdown(cx: &mut TestAppContext) {
    let mounted = mount_dropdown(cx, &["apple"], |dropdown| dropdown.clearable(true));

    on(cx, mounted.window, |window, cx| {
        press(window, "tab", cx);
        press(window, "backspace", cx);
        assert!(selected(&mounted).is_empty());
    });
}

// -- Disabled -------------------------------------------------------------------

#[gpui_kit::test]
fn a_disabled_dropdown_does_not_open_or_take_focus(cx: &mut TestAppContext) {
    let mounted = mount_dropdown(cx, &["apple"], |dropdown| dropdown.disabled(true));

    on(cx, mounted.window, |window, cx| {
        window.click(part::BUTTON, cx);
        window.render_frame(cx);
        assert!(!is_open(&mounted, cx));
        press(window, "tab", cx);
        assert!(!trigger_focused(&mounted, window, cx));
        press(window, "down", cx);
        assert!(!is_open(&mounted, cx));
        assert_eq!(window.find(ID).disabled(), Some(true));
    });
}

// -- Accessibility --------------------------------------------------------------

#[gpui_kit::test]
fn the_trigger_is_a_named_combobox_with_its_value_and_state(cx: &mut TestAppContext) {
    let mounted = mount_dropdown(cx, &["banana"], |dropdown| dropdown);

    on(cx, mounted.window, |window, cx| {
        let trigger = window.find(ID);
        assert_eq!(trigger.role(), Some(Role::ComboBox));
        assert_eq!(trigger.label(), Some("Fruit"));
        assert_eq!(trigger.value(), Some("Banana"));
        assert_eq!(trigger.expanded(), Some(false));

        press(window, "tab", cx);
        press(window, "down", cx);
        assert_eq!(window.find(ID).expanded(), Some(true));
    });
}

#[gpui_kit::test]
fn the_open_list_is_a_listbox_of_options_with_their_selection(cx: &mut TestAppContext) {
    let mounted = mount_dropdown(cx, &["banana"], |dropdown| dropdown);

    on(cx, mounted.window, |window, cx| {
        press(window, "tab", cx);
        press(window, "down", cx);
        let options = window.find_all_by_role(Role::ListBoxOption);
        let names: Vec<_> = options.iter().filter_map(|option| option.label()).collect();
        assert_eq!(
            names,
            ["Apple", "Banana", "Blueberry", "Cherry", "Carrot", "Leek"]
        );
        let banana = window.find("banana");
        assert_eq!(banana.selected(), Some(true));
        assert_eq!(window.find("apple").selected(), Some(false));
        assert_eq!(window.find("cherry").disabled(), Some(true));
        let groups = window.find_all_by_role(Role::Group);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].label(), Some("Vegetables"));
        let _ = &mounted;
    });
}

// Fluent draws a line after an option group that is not its list's last
// child (`OptionGroup`'s `:not(:last-child)::after`), and none after the last.
#[gpui_kit::test]
fn a_group_ends_in_a_line_unless_it_ends_the_list(cx: &mut TestAppContext) {
    let last = mount_dropdown(cx, &[], |dropdown| dropdown);
    on(cx, last.window, |window, cx| {
        press(window, "tab", cx);
        press(window, "down", cx);
        assert!(window.try_find(part::LISTBOX).is_some());
        assert!(window.try_find(part::GROUP_DIVIDER).is_none());
    });

    let followed = mount_dropdown(cx, &[], |dropdown| {
        dropdown.option(ListboxOption::new("zucchini", "Zucchini"))
    });
    on(cx, followed.window, |window, cx| {
        press(window, "tab", cx);
        press(window, "down", cx);
        let list = window.find(part::LISTBOX).bounds();
        let group = window.find("group-0").bounds();
        let line = window.find(part::GROUP_DIVIDER).bounds();
        // Across the list from edge to edge, a gap under the group's last
        // option, with 4px kept below it inside the group.
        assert_eq!(line.left(), list.left());
        assert_eq!(line.right(), list.right());
        assert_eq!(line.top(), window.find("leek").bounds().bottom() + px(2.));
        assert_eq!(line.size.height, px(5.));
        assert_eq!(group.bottom(), line.bottom() + px(4.));
        // The next entry follows the group as any entry does.
        assert_eq!(
            window.find("zucchini").bounds().top(),
            group.bottom() + px(2.)
        );
    });
}

// AccessKit counts places from 0, and the platforms add one; they read the
// set's size from the option's container, never from the option.
#[gpui_kit::test]
fn a_screen_reader_hears_each_options_place_in_the_list(cx: &mut TestAppContext) {
    let mounted = mount_dropdown(cx, &[], |dropdown| dropdown);
    on(cx, mounted.window, |window, cx| {
        press(window, "tab", cx);
        press(window, "down", cx);
    });
    let nodes = announced(cx, mounted.window);
    let fact = |name: &str, key: &str| announced_node(&nodes, name)[key].as_u64();

    // The scrolling list inside the popup is the list box.
    assert_eq!(fact("listbox-scroll", "size_of_set"), Some(6));
    for (position, option) in ["apple", "banana", "blueberry", "cherry", "carrot", "leek"]
        .into_iter()
        .enumerate()
    {
        assert_eq!(
            fact(option, "position_in_set"),
            Some(position as u64),
            "{option}'s place"
        );
    }
}

#[gpui_kit::test]
fn the_list_hangs_below_the_trigger_and_is_as_wide(cx: &mut TestAppContext) {
    let mounted = mount_dropdown(cx, &[], |dropdown| dropdown);

    on(cx, mounted.window, |window, cx| {
        window.click(part::BUTTON, cx);
        window.render_frame(cx);
        let trigger = window.find(part::TRIGGER).bounds();
        let list = window.find(part::LISTBOX).bounds();
        assert_eq!(list.size.width, trigger.size.width);
        assert_eq!(list.origin.x, trigger.origin.x);
        assert_eq!(list.origin.y, trigger.bottom() + px(2.));
        let _ = &mounted;
    });
}

// -- Width ------------------------------------------------------------------------

#[gpui_kit::test]
fn a_dropdown_is_at_least_as_wide_as_a_fluent_field(cx: &mut TestAppContext) {
    let mounted = mount_dropdown(cx, &[], |dropdown| dropdown.w(px(120.)));

    on(cx, mounted.window, |window, _| {
        // A width through `Styled` lands on the outer box; the frame inside
        // keeps Fluent's minimum and overflows it.
        assert_eq!(window.find(part::TRIGGER).bounds().size.width, px(120.));
        assert_eq!(window.find(ID).bounds().size.width, px(250.));
        let _ = &mounted;
    });
}

#[gpui_kit::test]
fn a_smaller_minimum_width_lets_a_dropdown_be_narrower(cx: &mut TestAppContext) {
    let mounted = mount_dropdown(cx, &["banana"], |dropdown| {
        dropdown.with_min_width(px(120.)).w(px(120.))
    });

    on(cx, mounted.window, |window, cx| {
        assert_eq!(window.find(part::TRIGGER).bounds().size.width, px(120.));
        assert_eq!(window.find(ID).bounds().size.width, px(120.));
        // The list keeps its own minimum, so it is wider than the frame it
        // hangs from and starts at the same edge.
        window.click(part::BUTTON, cx);
        window.render_frame(cx);
        let list = window.find(part::LISTBOX).bounds();
        assert_eq!(list.size.width, px(160.));
        assert_eq!(list.origin.x, window.find(ID).bounds().origin.x);
        let _ = &mounted;
    });
}

#[gpui_kit::test]
fn a_long_value_stays_within_a_fixed_width_button(cx: &mut TestAppContext) {
    let mounted = mount_dropdown(cx, &[], |dropdown| {
        dropdown
            .display_text("Screaming hairy armadillo (Chaetophractus vellerosus)")
            .w(px(250.))
    });

    on(cx, mounted.window, |window, _| {
        let trigger = window.find(part::TRIGGER).bounds();
        let button = window.find(part::BUTTON).bounds();
        let icon = window.find(part::EXPAND_ICON).bounds();
        assert_eq!(trigger.size.width, px(250.));
        assert_eq!(button.size.width, px(248.));
        assert!(icon.right() <= button.right());
        let _ = &mounted;
    });
}

// -- Choosing one -------------------------------------------------------------

#[gpui_kit::test]
fn on_select_names_the_option_a_single_select_list_chose(cx: &mut TestAppContext) {
    let picked: Rc<RefCell<Vec<SharedString>>> = Rc::default();
    let mounted = mount_dropdown(cx, &[], {
        let picked = picked.clone();
        move |dropdown| {
            let picked = picked.clone();
            dropdown.on_select(move |value, _, _| picked.borrow_mut().push(value.clone()))
        }
    });

    on(cx, mounted.window, |window, cx| {
        window.click(ID, cx);
        window.render_frame(cx);
        window.click("banana", cx);
        window.render_frame(cx);
    });
    assert_eq!(*picked.borrow(), ["banana"]);
    // The selection it would leave is still reported as a set.
    assert_eq!(selected(&mounted), ["banana"]);
}

#[gpui_kit::test]
fn on_select_is_not_called_by_a_multiselect_list(cx: &mut TestAppContext) {
    let picked: Rc<RefCell<Vec<SharedString>>> = Rc::default();
    let mounted = mount_dropdown(cx, &[], {
        let picked = picked.clone();
        move |dropdown| {
            let picked = picked.clone();
            dropdown
                .multiselect(true)
                .on_select(move |value, _, _| picked.borrow_mut().push(value.clone()))
        }
    });

    on(cx, mounted.window, |window, cx| {
        window.click(ID, cx);
        window.render_frame(cx);
        window.click("banana", cx);
        window.render_frame(cx);
    });
    assert!(picked.borrow().is_empty());
    assert_eq!(selected(&mounted), ["banana"]);
}

// -- Inside something clickable -----------------------------------------------

#[gpui_kit::test]
fn a_click_on_the_field_or_its_clear_button_does_not_reach_a_clickable_parent(
    cx: &mut TestAppContext,
) {
    let state: Rc<RefCell<Option<Entity<DropdownState>>>> = Rc::default();
    let cleared = Rc::new(Cell::new(0));
    let reached = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let (state, cleared, reached) = (state.clone(), cleared.clone(), reached.clone());
        move |window, cx| {
            let entity = state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| DropdownState::new(window, cx)))
                .clone();
            let (cleared, reached) = (cleared.clone(), reached.clone());
            vec![
                div()
                    .id("row")
                    .on_click(move |_, _, _| reached.set(reached.get() + 1))
                    .child(
                        Dropdown::new(ID, &entity)
                            .options(options())
                            .selected_values(["apple"])
                            .clearable(true)
                            .on_change(move |_, _, _| cleared.set(cleared.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| window.render_frame(cx));
    let state = state.borrow().clone().expect("the dropdown has rendered");

    on(cx, window, |window, cx| {
        window.click(ID, cx);
        window.render_frame(cx);
        assert!(state.read(cx).is_open());
        window.click(part::CLEAR_BUTTON, cx);
        window.render_frame(cx);
    });
    assert_eq!(cleared.get(), 1);
    assert_eq!(reached.get(), 0);
}

#[gpui_kit::test]
fn builders_set_what_the_readers_report(cx: &mut TestAppContext) {
    let mounted = mount_dropdown(cx, &[], |dropdown| dropdown);

    let dropdown = Dropdown::new(ID, &mounted.state);
    assert!(dropdown.selection().is_empty());
    let dropdown = dropdown.selected_values(["apple", "banana"]);
    assert_eq!(dropdown.selection(), ["apple", "banana"]);
}

#[gpui_kit::test]
fn outside_primary_and_middle_presses_are_consumed_while_secondary_passes_through_and_trigger_toggles(
    cx: &mut TestAppContext,
) {
    let state: Rc<RefCell<Option<Entity<DropdownState>>>> = Rc::default();
    let clicks = Rc::new(Cell::new(0));
    let middle = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let (state, clicks, middle) = (state.clone(), clicks.clone(), middle.clone());
        move |window, cx| {
            let entity = state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| DropdownState::new(window, cx)))
                .clone();
            let (clicks, middle) = (clicks.clone(), middle.clone());
            vec![
                Dropdown::new(ID, &entity)
                    .options(options())
                    .into_any_element(),
                div()
                    .mt(px(260.))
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
    let state = state.borrow().clone().expect("the dropdown has rendered");

    on(cx, window, |window, cx| {
        // Trigger toggles open and closed.
        window.click(part::BUTTON, cx);
        window.render_frame(cx);
        assert!(state.read(cx).is_open());
        window.click(part::BUTTON, cx);
        window.render_frame(cx);
        assert!(!state.read(cx).is_open());

        // Primary press on an outside button closes the list and does not fire
        // the button.
        window.click(part::BUTTON, cx);
        window.render_frame(cx);
        assert!(state.read(cx).is_open());
        window.click("outside", cx);
        window.render_frame(cx);
        assert!(!state.read(cx).is_open());
        assert_eq!(clicks.get(), 0);

        // Middle press outside closes the list and is consumed.
        window.click(part::BUTTON, cx);
        window.render_frame(cx);
        assert!(state.read(cx).is_open());
        let outside = window.find("outside").bounds().center();
        window.pointer_down(outside, MouseButton::Middle, cx);
        window.pointer_up(outside, MouseButton::Middle, cx);
        window.render_frame(cx);
        assert!(!state.read(cx).is_open());
        assert_eq!(middle.get(), 0);

        // Secondary press on a ContextMenu target closes the list and opens
        // that context menu in one press.
        window.click(part::BUTTON, cx);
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
fn reenabling_does_not_reopen_after_outside_press(cx: &mut TestAppContext) {
    let disabled = Rc::new(Cell::new(false));
    let window = mount(cx, SMALL_WINDOW, {
        let disabled = disabled.clone();
        move |w, cx| {
            let state = w.use_keyed_state("state", cx, DropdownState::new);
            vec![
                Dropdown::new("dd", &state)
                    .options([ListboxOption::new("apple", "Apple")])
                    .disabled(disabled.get())
                    .into_any_element(),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    on(cx, window, |w, _| w.activate_window());
    cx.run_until_parked();
    on(cx, window, |w, cx| {
        w.render_frame(cx);
        w.click(part::BUTTON, cx);
        w.render_frame(cx);
        assert!(w.try_find("apple").is_some());
        disabled.set(true);
        w.render_frame(cx);
        w.render_frame(cx);
        assert!(w.try_find("apple").is_none());
        let p = gpui_kit::point(px(575.), px(420.));
        w.pointer_down(p, MouseButton::Left, cx);
        w.pointer_up(p, MouseButton::Left, cx);
    });
    cx.run_until_parked();
    on(cx, window, |w, cx| {
        disabled.set(false);
        w.render_frame(cx);
        w.render_frame(cx);
        assert!(
            w.try_find("apple").is_none(),
            "the disabled dropdown came back open"
        );
    });
}

#[gpui_kit::test]
fn dismissed_picker_cannot_select_before_repaint(cx: &mut TestAppContext) {
    use gpui_kit::{InputEvent as _, Modifiers, MouseDownEvent, MouseUpEvent};
    let changes = Rc::new(Cell::new(0usize));
    let window = mount(cx, SMALL_WINDOW, {
        let changes = changes.clone();
        move |w, cx| {
            let changes = changes.clone();
            let state = w.use_keyed_state("state", cx, DropdownState::new);
            vec![
                Dropdown::new("picker", &state)
                    .options([ListboxOption::new("apple", "Apple")])
                    .on_change(move |_, _, _| changes.set(changes.get() + 1))
                    .into_any_element(),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    on(cx, window, |w, _| w.activate_window());
    cx.run_until_parked();
    on(cx, window, |w, cx| {
        w.render_frame(cx);
        w.click("picker", cx);
        w.render_frame(cx);
        let p = w.find("apple").bounds().center();
        let raw_click = |w: &mut gpui_kit::Window, cx: &mut gpui_kit::App, pt| {
            w.dispatch_event(
                MouseDownEvent {
                    button: MouseButton::Left,
                    position: pt,
                    modifiers: Modifiers::default(),
                    click_count: 1,
                    first_mouse: false,
                }
                .to_platform_input(),
                cx,
            );
            w.dispatch_event(
                MouseUpEvent {
                    button: MouseButton::Left,
                    position: pt,
                    modifiers: Modifiers::default(),
                    click_count: 1,
                }
                .to_platform_input(),
                cx,
            );
        };
        raw_click(w, cx, gpui_kit::point(px(600.), px(420.)));
        raw_click(w, cx, p);
        w.render_frame(cx);
        assert!(w.try_find("apple").is_none());
        assert_eq!(changes.get(), 0, "a closed option fired its on_change");
    });
}

#[gpui_kit::test]
fn right_click_on_dropdown_clear_closes_without_clearing(cx: &mut TestAppContext) {
    let changes = Rc::new(Cell::new(0usize));
    let window = mount(cx, SMALL_WINDOW, {
        let changes = changes.clone();
        move |w, cx| {
            let changes = changes.clone();
            let state = w.use_keyed_state("state", cx, DropdownState::new);
            vec![
                Dropdown::new("picker", &state)
                    .options([ListboxOption::new("apple", "Apple")])
                    .selected_values(["apple"])
                    .clearable(true)
                    .on_change(move |_, _, _| changes.set(changes.get() + 1))
                    .into_any_element(),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    on(cx, window, |w, _| w.activate_window());
    cx.run_until_parked();
    on(cx, window, |w, cx| {
        w.render_frame(cx);
        w.click("picker", cx);
        w.render_frame(cx);
        assert!(w.try_find("apple").is_some());
        w.right_click(part::CLEAR_BUTTON, cx);
        w.render_frame(cx);
        assert!(w.try_find("apple").is_none());
        assert_eq!(changes.get(), 0, "right-click cleared the selection");
    });
}

#[gpui_kit::test]
fn dropped_external_state_owner_does_not_swallow_press(cx: &mut TestAppContext) {
    use fluent_components::Button;
    use gpui_kit::{
        AppContext as _, Context, Entity, InputEvent as _, IntoElement, Modifiers, MouseDownEvent,
        MouseUpEvent, ParentElement as _, Render, Styled as _, Window, div,
    };

    struct Host {
        dd: Option<Entity<DropdownState>>,
        clicks: Rc<Cell<usize>>,
    }
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let clicks = self.clicks.clone();
            div()
                .size_full()
                .flex()
                .flex_col()
                .gap(px(120.))
                .children(self.dd.as_ref().map(|state| {
                    Dropdown::new("dd", state).options([ListboxOption::new("apple", "Apple")])
                }))
                .child(
                    Button::new("host-btn")
                        .label("Host")
                        .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
                )
        }
    }

    cx.update(fluent_components::init);
    cx.update(|cx| cx.set_reduce_motion(true));
    let clicks = Rc::new(Cell::new(0));
    let host_slot: Rc<RefCell<Option<Entity<Host>>>> = Rc::default();
    let window: gpui_kit::AnyWindowHandle = cx
        .open_window(SMALL_WINDOW, {
            let (clicks, host_slot) = (clicks.clone(), host_slot.clone());
            move |window, cx| {
                let dd = cx.new(|cx| DropdownState::new(window, cx));
                let host = cx.new(|_| Host {
                    dd: Some(dd),
                    clicks,
                });
                *host_slot.borrow_mut() = Some(host.clone());
                gpui_kit::base::Root::new(host, window, cx)
            }
        })
        .into();
    on(cx, window, |w, _| w.activate_window());
    cx.run_until_parked();
    let host = host_slot.borrow().clone().unwrap();

    on(cx, window, |w, cx| {
        w.render_frame(cx);
        w.click(part::BUTTON, cx);
        w.render_frame(cx);
        assert!(w.try_find("apple").is_some());
        let weak_dd = host.read(cx).dd.as_ref().unwrap().downgrade();
        // Drop the external DropdownState before any repaint.
        host.update(cx, |this, cx| {
            this.dd = None;
            cx.notify();
        });
        assert!(
            weak_dd.upgrade().is_none(),
            "DropdownState must have dropped"
        );
        // The very first raw press (before repaint) must pass straight through.
        let p = w.find("host-btn").bounds().center();
        w.dispatch_event(
            MouseDownEvent {
                button: MouseButton::Left,
                position: p,
                modifiers: Modifiers::default(),
                click_count: 1,
                first_mouse: false,
            }
            .to_platform_input(),
            cx,
        );
        w.dispatch_event(
            MouseUpEvent {
                button: MouseButton::Left,
                position: p,
                modifiers: Modifiers::default(),
                click_count: 1,
            }
            .to_platform_input(),
            cx,
        );
        w.render_frame(cx);
        assert!(w.try_find("apple").is_none());
        w.click("host-btn", cx);
        w.render_frame(cx);
    });
    assert_eq!(
        clicks.get(),
        2,
        "dropped DropdownState must not swallow the first press before repaint"
    );
}

#[gpui_kit::test]
fn closed_dropdown_consumes_up_and_down_after_opening(cx: &mut TestAppContext) {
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
                    .child(Dropdown::new(ID, &entity).options(options()))
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| window.render_frame(cx));
    let entity = state.borrow().clone().expect("dropdown rendered");

    for key in ["down", "up"] {
        on(cx, window, |window, cx| {
            entity.focus_handle(cx).focus(window, cx);
            window.render_frame(cx);
            window.press(key, cx);
            window.render_frame(cx);
            assert!(entity.read(cx).is_open(), "{key} opens closed dropdown");
            window.press("escape", cx);
            window.render_frame(cx);
            assert!(!entity.read(cx).is_open(), "escape closes dropdown");
        });
    }
    assert_eq!(
        (leaked_up.get(), leaked_down.get()),
        (0, 0),
        "opening a closed Dropdown on Up/Down must consume the action"
    );
}

#[gpui_kit::test]
fn rtl_mirrors_dropdown_trigger_clear_button_and_listbox_options(cx: &mut TestAppContext) {
    use gpui_kit::base::LayoutDirection;

    cx.update(|cx| LayoutDirection::Rtl.set_global(cx));

    // Unselected trigger: expand chevron moves to the left half of the button.
    let state_plain: Rc<RefCell<Option<Entity<DropdownState>>>> = Rc::default();
    let win_plain = mount(cx, SMALL_WINDOW, {
        let state = state_plain.clone();
        move |window, cx| {
            let s = state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| DropdownState::new(window, cx)))
                .clone();
            vec![
                Dropdown::new(ID, &s)
                    .placeholder("Select a fruit")
                    .options(options())
                    .w(px(240.))
                    .into_any_element(),
            ]
        }
    });
    on(cx, win_plain, |window, cx| {
        window.render_frame(cx);
        let button = window.find(part::BUTTON).bounds();
        let expand = window.find(part::EXPAND_ICON).bounds();
        assert!(
            expand.center().x < button.center().x,
            "RTL dropdown chevron ({expand:?}) should sit on the left side of button ({button:?})"
        );
    });

    // Clearable dropdown with a selection: clear button sits left of button,
    // and open listbox puts each option's checkmark on the right edge.
    let state_clear: Rc<RefCell<Option<Entity<DropdownState>>>> = Rc::default();
    let win_clear = mount(cx, SMALL_WINDOW, {
        let state = state_clear.clone();
        move |window, cx| {
            let s = state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| DropdownState::new(window, cx)))
                .clone();
            vec![
                Dropdown::new("clearable", &s)
                    .clearable(true)
                    .selected_values(["apple"])
                    .options(options())
                    .w(px(240.))
                    .into_any_element(),
            ]
        }
    });
    on(cx, win_clear, |window, cx| {
        window.render_frame(cx);
        let button = window.find(part::BUTTON).bounds();
        let clear = window.find(part::CLEAR_BUTTON).bounds();
        assert!(
            clear.right() <= button.left(),
            "RTL clear button ({clear:?}) should sit left of dropdown button ({button:?})"
        );

        // Open the listbox and check the option row checkmark side.
        window.click(part::BUTTON, cx);
        window.render_frame(cx);
        let row = window.find("apple").bounds();
        let check = window.within("apple").find(part::CHECK_ICON).bounds();
        assert!(
            check.center().x > row.center().x,
            "RTL listbox option checkmark ({check:?}) should sit on the right side of row ({row:?})"
        );
    });
}

// Open and close with focus on an accessible control. A debug build must
// not make two accessibility focus claims in one frame.
#[gpui_kit::test]
fn opening_and_closing_under_a11y_claims_focus_once(cx: &mut TestAppContext) {
    let mounted = mount_dropdown(cx, &[], |dropdown| dropdown);
    let _ = announced(cx, mounted.window);
    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        common::assert_accessible_focus(window);
        window.click(part::BUTTON, cx);
        window.draw(cx).clear(cx);
        assert!(is_open(&mounted, cx));
    });
    on(cx, mounted.window, |window, cx| {
        window.press("escape", cx);
        window.draw(cx).clear(cx);
        assert!(!is_open(&mounted, cx));
    });
    cx.run_until_parked();
}

#[gpui_kit::test]
fn open_options_and_group_headings_follow_the_field_tier(cx: &mut TestAppContext) {
    use fluent_components::{FluentSize, Sizable as _, change_control_size};

    for pinned in [false, true] {
        let mounted = mount_dropdown(
            cx,
            &[],
            move |dropdown| {
                if pinned { dropdown.medium() } else { dropdown }
            },
        );
        on(cx, mounted.window, |window, cx| {
            window.click(part::BUTTON, cx);
            for tier in [FluentSize::Small, FluentSize::Medium] {
                change_control_size(tier, cx);
                window.render_frame(cx);
                let expected = if pinned {
                    px(32.)
                } else {
                    tier.control_height()
                };
                for id in [part::TRIGGER, "apple", part::GROUP_LABEL, "leek"] {
                    assert_eq!(window.find(id).bounds().size.height, expected, "{id}");
                }
            }
        });
    }
}

#[gpui_kit::test]
fn a_compact_field_can_keep_standard_option_rows(cx: &mut TestAppContext) {
    use fluent_components::{FluentSize, Sizable as _};

    let mounted = mount_dropdown(cx, &[], |dropdown| {
        dropdown.small().with_listbox_size(FluentSize::Medium)
    });
    on(cx, mounted.window, |window, cx| {
        window.click(part::BUTTON, cx);
        window.render_frame(cx);
        assert_eq!(window.find(part::TRIGGER).bounds().size.height, px(24.));
        assert_eq!(window.find("apple").bounds().size.height, px(32.));
        assert_eq!(window.find(part::GROUP_LABEL).bounds().size.height, px(32.));
    });
}

#[gpui_kit::test]
fn a_dropdown_with_min_width_shrinks_with_long_label_in_a_narrow_row(cx: &mut TestAppContext) {
    use gpui_kit::size;

    const EMAIL: &str = "a.very.long.name@example.com";
    let window = mount(cx, size(px(320.), px(240.)), |window, cx| {
        let s1 = window
            .use_keyed_state("dd-1", cx, |window, cx| {
                cx.new(|cx| DropdownState::new(window, cx))
            })
            .read(cx)
            .clone();
        let s2 = window
            .use_keyed_state("dd-2", cx, |window, cx| {
                cx.new(|cx| DropdownState::new(window, cx))
            })
            .read(cx)
            .clone();
        vec![
            div()
                .id("row-alone")
                .test_support()
                .w(px(200.))
                .flex()
                .child(
                    Dropdown::new("dd-alone", &s1)
                        .with_min_width(px(80.))
                        .max_w_full()
                        .option(ListboxOption::new("long", EMAIL))
                        .selected_values(["long"]),
                )
                .into_any_element(),
            div()
                .id("row-sib")
                .test_support()
                .w(px(200.))
                .flex()
                .child(
                    Dropdown::new("dd-sib", &s2)
                        .with_min_width(px(80.))
                        .max_w_full()
                        .option(ListboxOption::new("long", EMAIL))
                        .selected_values(["long"]),
                )
                .child(
                    div()
                        .id("side")
                        .test_support()
                        .flex_none()
                        .w(px(60.))
                        .h(px(32.)),
                )
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        let alone = bounds_of(window, "dd-alone");
        let sib = bounds_of(window, "dd-sib");
        let side = bounds_of(window, "side");
        let row_sib = bounds_of(window, "row-sib");
        assert_eq!(alone.size.width, px(200.));
        assert_eq!(sib.size.width, px(140.));
        assert_eq!(side.left(), sib.right());
        assert!(side.right() <= row_sib.right() + px(0.5));
    });
}

// -- Live-region popup announcements ------------------------------------------

#[gpui_kit::test]
fn live_status_waits_for_the_owner_to_apply_a_toggle(cx: &mut TestAppContext) {
    let mounted = mount_dropdown(cx, &[], |c| c.multiselect(true).on_change(|_, _, _| {}));
    common::check_controlled_toggle(
        cx,
        mounted.window,
        &mounted.selected,
        "apple",
        "Apple, 1 of 6",
        "Apple, selected, 1 of 6",
        "space",
    );
}

#[gpui_kit::test]
fn live_status_announces_keyboard_navigation_typeahead_and_states(cx: &mut TestAppContext) {
    use common::{announced_statuses, assert_single_status};

    let mounted = mount_dropdown(cx, &[], |dropdown| dropdown);
    let initial_bounds = on(cx, mounted.window, |window, _| {
        window.find(part::TRIGGER).bounds()
    });

    // Closed first frame: stable status node is present and silent.
    let status_id = assert_single_status(&announced_statuses(cx, mounted.window), None);

    // While the window is not active, keyboard opening stays silent.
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

    // Activate the window for foreground checks.
    common::activate(cx, mounted.window);

    // Pointer-only opening and hovering options stay silent.
    on(cx, mounted.window, |window, cx| {
        window.click(part::BUTTON, cx);
        window.render_frame(cx);
        assert!(is_open(&mounted, cx));
        let hover_target = window.find("banana").bounds().center();
        window.pointer_move(hover_target, None, cx);
        window.render_frame(cx);
    });
    assert_eq!(
        assert_single_status(&announced_statuses(cx, mounted.window), None),
        status_id
    );

    // Close with Escape, then open via keyboard Down: announces initial option.
    on(cx, mounted.window, |window, cx| {
        press(window, "escape", cx);
        press(window, "down", cx);
        assert!(is_open(&mounted, cx));
        assert!(trigger_focused(&mounted, window, cx));
        assert_eq!(window.find(part::TRIGGER).bounds(), initial_bounds);
    });
    assert_eq!(
        assert_single_status(
            &announced_statuses(cx, mounted.window),
            Some("Apple, 1 of 6")
        ),
        status_id
    );

    // Down/Up/Home/End walk enabled, disabled and grouped options (group heading excluded).
    for (stroke, expected) in [
        ("down", "Banana, 2 of 6"),
        ("down", "Blueberry, 3 of 6"),
        ("down", "Cherry, disabled, 4 of 6"),
        ("enter", "Cherry, disabled, 4 of 6"),
        ("down", "Carrot, 5 of 6"),
        ("end", "Leek, 6 of 6"),
        ("down", "Leek, 6 of 6"),
        ("home", "Apple, 1 of 6"),
        ("up", "Apple, 1 of 6"),
    ] {
        on(cx, mounted.window, |window, cx| press(window, stroke, cx));
        assert_eq!(
            assert_single_status(&announced_statuses(cx, mounted.window), Some(expected)),
            status_id
        );
    }

    // Unchanged repaint keeps the exact same status payload and id.
    on(cx, mounted.window, |window, cx| window.render_frame(cx));
    assert_eq!(
        assert_single_status(
            &announced_statuses(cx, mounted.window),
            Some("Apple, 1 of 6")
        ),
        status_id
    );

    // Type-ahead while open announces each matched option.
    on(cx, mounted.window, |window, cx| press(window, "b", cx));
    assert_eq!(
        assert_single_status(
            &announced_statuses(cx, mounted.window),
            Some("Banana, 2 of 6")
        ),
        status_id
    );
    on(cx, mounted.window, |window, cx| press(window, "b", cx));
    assert_eq!(
        assert_single_status(
            &announced_statuses(cx, mounted.window),
            Some("Blueberry, 3 of 6")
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
    on(cx, mounted.window, |window, cx| {
        press(window, "c", cx);
        press(window, "a", cx);
    });
    assert_eq!(
        assert_single_status(
            &announced_statuses(cx, mounted.window),
            Some("Carrot, 5 of 6")
        ),
        status_id
    );

    // Choosing in single-select closes silently; trigger value carries the choice once.
    on(cx, mounted.window, |window, cx| press(window, "enter", cx));
    assert_eq!(selected(&mounted), ["carrot"]);
    assert!(!on(cx, mounted.window, |_, cx| is_open(&mounted, cx)));
    assert_eq!(
        on(cx, mounted.window, |window, _| {
            window.find(ID).value().map(str::to_owned)
        }),
        Some("Carrot".to_owned())
    );
    assert_eq!(
        assert_single_status(&announced_statuses(cx, mounted.window), None),
        status_id
    );

    // Reopening via keyboard Space on a selected option includes selected state.
    on(cx, mounted.window, |window, cx| press(window, "space", cx));
    assert_eq!(
        assert_single_status(
            &announced_statuses(cx, mounted.window),
            Some("Carrot, selected, 5 of 6")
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

    // Disabled dropdown stays silent.
    let disabled = mount_dropdown(cx, &["apple"], |d| d.disabled(true));
    common::activate(cx, disabled.window);
    assert_single_status(&announced_statuses(cx, disabled.window), None);
}

#[gpui_kit::test]
fn live_status_announces_multiselect_toggle_and_respects_pointer_and_modal(
    cx: &mut TestAppContext,
) {
    use common::{announced_statuses, assert_single_status, statuses_in_last_frame};
    use fluent_components::{Dialog, DialogHandle};

    let state: Rc<RefCell<Option<Entity<DropdownState>>>> = Rc::default();
    let chosen = Rc::new(RefCell::new(vec![SharedString::from("apple")]));
    let dialog = DialogHandle::new(false);
    let window = mount(cx, SMALL_WINDOW, {
        let (state, chosen, dialog) = (state.clone(), chosen.clone(), dialog.clone());
        move |window, cx| {
            let entity = state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| DropdownState::new(window, cx)))
                .clone();
            let write = chosen.clone();
            vec![
                Dropdown::new(ID, &entity)
                    .options(options())
                    .group(
                        ListboxGroup::new("Vegetables")
                            .option(ListboxOption::new("carrot", "Carrot"))
                            .option(ListboxOption::new("leek", "Leek")),
                    )
                    .multiselect(true)
                    .selected_values(chosen.borrow().clone())
                    .accessibility_label("Fruit")
                    .on_change(move |values, _, _| *write.borrow_mut() = values.to_vec())
                    .into_any_element(),
                Dialog::new("dialog-0", &dialog)
                    .title("Check")
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| window.render_frame(cx));
    let entity = state.borrow().clone().expect("dropdown state");
    common::activate(cx, window);

    let status_id = assert_single_status(&announced_statuses(cx, window), None);

    // Keyboard open lands on the first selected option.
    on(cx, window, |window, cx| {
        press(window, "tab", cx);
        press(window, "down", cx);
    });
    assert_eq!(
        assert_single_status(
            &announced_statuses(cx, window),
            Some("Apple, selected, 1 of 6")
        ),
        status_id
    );

    // Space toggles off and announces the new unselected state while staying open.
    on(cx, window, |window, cx| press(window, "space", cx));
    assert!(chosen.borrow().is_empty());
    assert!(on(cx, window, |_, cx| entity.read(cx).is_open()));
    assert_eq!(
        assert_single_status(&announced_statuses(cx, window), Some("Apple, 1 of 6")),
        status_id
    );

    // Enter toggles back on and announces the new selected state.
    on(cx, window, |window, cx| press(window, "enter", cx));
    assert_eq!(*chosen.borrow(), [SharedString::from("apple")]);
    assert_eq!(
        assert_single_status(
            &announced_statuses(cx, window),
            Some("Apple, selected, 1 of 6")
        ),
        status_id
    );

    // Moving to Banana and toggling with Space announces its new state.
    on(cx, window, |window, cx| press(window, "down", cx));
    assert_eq!(
        assert_single_status(&announced_statuses(cx, window), Some("Banana, 2 of 6")),
        status_id
    );
    on(cx, window, |window, cx| press(window, "space", cx));
    assert_eq!(
        assert_single_status(
            &announced_statuses(cx, window),
            Some("Banana, selected, 2 of 6")
        ),
        status_id
    );

    // External selection change without keyboard toggle does not echo.
    chosen.borrow_mut().retain(|v| v != "banana");
    on(cx, window, |window, cx| window.render_frame(cx));
    assert_eq!(
        assert_single_status(
            &announced_statuses(cx, window),
            Some("Banana, selected, 2 of 6")
        ),
        status_id
    );

    // Pointer click on an option row toggles selection silently.
    on(cx, window, |window, cx| {
        window.click("banana", cx);
        window.render_frame(cx);
    });
    assert!(chosen.borrow().iter().any(|v| v == "banana"));
    assert_eq!(
        assert_single_status(&announced_statuses(cx, window), None),
        status_id
    );

    // Subsequent keyboard navigation resumes announcements.
    on(cx, window, |window, cx| press(window, "down", cx));
    assert_eq!(
        assert_single_status(&announced_statuses(cx, window), Some("Blueberry, 3 of 6")),
        status_id
    );

    // Opening a modal dialog in the same frame as navigation silences on the first frame.
    on(cx, window, |window, cx| {
        let stroke = gpui_kit::Keystroke::parse("down").unwrap();
        let _ = window.dispatch_keystroke(stroke, cx);
        dialog.open(window, cx);
        window.draw(cx).clear(cx);
        let first_active: Vec<_> = statuses_in_last_frame(window)
            .into_iter()
            .filter_map(|(id, _, aria)| aria["label"].as_str().map(|t| (id, t.to_string())))
            .collect();
        window.draw(cx).clear(cx);
        let second_active: Vec<_> = statuses_in_last_frame(window)
            .into_iter()
            .filter_map(|(id, _, aria)| aria["label"].as_str().map(|t| (id, t.to_string())))
            .collect();
        assert!(
            first_active.is_empty() && second_active.is_empty(),
            "first={first_active:?}, second={second_active:?}"
        );
    });
}

#[gpui_kit::test]
fn live_status_isolates_two_dropdowns_and_survives_cached_draws(cx: &mut TestAppContext) {
    use common::{announced_statuses, assert_single_status, statuses_in_last_frame};
    use gpui_kit::{Context, Render, StyleRefinement};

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
                Dropdown::new("first", &a)
                    .options([
                        ListboxOption::new("a1", "Alpha"),
                        ListboxOption::new("a2", "Beta"),
                    ])
                    .accessibility_label("First")
                    .into_any_element(),
                Dropdown::new("second", &b)
                    .options([
                        ListboxOption::new("b1", "Gamma"),
                        ListboxOption::new("b2", "Delta"),
                    ])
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

    // Focusing the second dropdown clears the first; opening the second announces only its option.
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
    assert_eq!(active_texts, ["Gamma, 1 of 2"]);

    // Cached host keeps the status node across unchanged draws.
    struct Hosted {
        state: Entity<DropdownState>,
        _sub: gpui_kit::Subscription,
    }
    impl Hosted {
        fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
            let state = cx.new(|cx| DropdownState::new(window, cx));
            let _sub = cx.observe(&state, |_, _, cx| cx.notify());
            Self { state, _sub }
        }
    }
    impl Render for Hosted {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl gpui_kit::IntoElement {
            Dropdown::new("cached-dd", &self.state)
                .options([
                    ListboxOption::new("one", "One"),
                    ListboxOption::new("two", "Two"),
                ])
                .accessibility_label("Cached")
        }
    }
    let hosted: Rc<RefCell<Option<Entity<Hosted>>>> = Rc::default();
    let cached_window = mount(cx, SMALL_WINDOW, {
        let hosted = hosted.clone();
        move |window, cx| {
            let entity = hosted
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| Hosted::new(window, cx)))
                .clone();
            vec![
                entity
                    .cached(StyleRefinement::default().w(px(300.)).h(px(40.)))
                    .into_any_element(),
            ]
        }
    });
    let hosted = hosted.borrow().clone().unwrap();
    common::activate(cx, cached_window);
    let _ = announced_statuses(cx, cached_window);
    on(cx, cached_window, |window, cx| {
        hosted
            .read(cx)
            .state
            .read(cx)
            .focus_handle(cx)
            .focus(window, cx);
        window.render_frame(cx);
        press(window, "down", cx);
    });
    let cached_id =
        assert_single_status(&announced_statuses(cx, cached_window), Some("One, 1 of 2"));
    for _ in 0..3 {
        let statuses = on(cx, cached_window, |window, cx| {
            window.draw(cx).clear(cx);
            statuses_in_last_frame(window)
        });
        assert_eq!(
            assert_single_status(&statuses, Some("One, 1 of 2")),
            cached_id
        );
    }
}

#[gpui_kit::test]
fn live_status_clearable_multiselect_keyboard_clear_mutes_and_reannounces(cx: &mut TestAppContext) {
    use common::{announced_statuses, assert_single_status};

    for clear_key in ["backspace", "delete"] {
        let mounted = mount_dropdown(cx, &["apple"], |dropdown| {
            dropdown.multiselect(true).clearable(true)
        });
        common::activate(cx, mounted.window);
        let status_id = assert_single_status(&announced_statuses(cx, mounted.window), None);

        // Open on the selected Apple.
        on(cx, mounted.window, |window, cx| {
            press(window, "tab", cx);
            press(window, "down", cx);
        });
        assert_eq!(
            assert_single_status(
                &announced_statuses(cx, mounted.window),
                Some("Apple, selected, 1 of 6")
            ),
            status_id,
            "{clear_key}: open on selected Apple"
        );

        // Backspace / Delete clears selection and mutes the live region so
        // choosing Apple again changes the status text instead of staying silent.
        on(cx, mounted.window, |window, cx| {
            press(window, clear_key, cx);
        });
        assert!(selected(&mounted).is_empty(), "{clear_key}: cleared");
        assert!(
            on(cx, mounted.window, |_, cx| is_open(&mounted, cx)),
            "{clear_key}: list stays open"
        );
        assert_eq!(
            assert_single_status(&announced_statuses(cx, mounted.window), None),
            status_id,
            "{clear_key}: keyboard clear must mute announcement"
        );

        // Selecting Apple again with Space announces its selected state cleanly.
        on(cx, mounted.window, |window, cx| press(window, "space", cx));
        assert_eq!(selected(&mounted), ["apple"], "{clear_key}: reselected");
        assert_eq!(
            assert_single_status(
                &announced_statuses(cx, mounted.window),
                Some("Apple, selected, 1 of 6")
            ),
            status_id,
            "{clear_key}: Space after clear must announce Apple, selected"
        );
    }
}

#[gpui_kit::test]
fn empty_dropdown_exposes_empty_value_before_first_choice_and_after_clearing(
    cx: &mut TestAppContext,
) {
    let mounted = mount_dropdown(cx, &[], |dropdown| dropdown.clearable(true));
    common::activate(cx, mounted.window);

    let read_value = |cx: &mut TestAppContext| {
        let snapshot = on(cx, mounted.window, |window, _| {
            window.find(ID).value().map(str::to_owned)
        });
        let nodes = announced(cx, mounted.window);
        let tree = announced_node(&nodes, ID)["value"]
            .as_str()
            .map(str::to_owned);
        (snapshot, tree)
    };

    // Present and empty before any selection so Windows UIA exposes ValuePattern.
    assert_eq!(read_value(cx), (Some(String::new()), Some(String::new())));

    // First choice fills the value.
    on(cx, mounted.window, |window, cx| {
        press(window, "tab", cx);
        press(window, "down", cx);
        press(window, "down", cx);
        press(window, "enter", cx);
    });
    assert_eq!(
        read_value(cx),
        (Some("Banana".to_owned()), Some("Banana".to_owned()))
    );

    // Clearing returns the value to present-and-empty.
    on(cx, mounted.window, |window, cx| {
        press(window, "backspace", cx);
    });
    assert_eq!(read_value(cx), (Some(String::new()), Some(String::new())));
}

#[gpui_kit::test]
fn popup_arrows_leave_focus_selection_and_the_accessible_list_alone(cx: &mut TestAppContext) {
    let mounted = mount_dropdown(cx, &["banana"], |list| list);
    let handle = mounted.window;
    on(cx, handle, |w, cx| {
        press(w, "tab", cx);
        press(w, "down", cx);
        assert!(w.try_find("popup-scroll-up").is_none());
        assert!(w.try_find("popup-scroll-down").is_none());
    });
    let options = |cx: &mut TestAppContext| {
        let nodes = announced(cx, handle);
        assert_eq!(announced_node(&nodes, "listbox-scroll")["size_of_set"], 6);
        assert!(!nodes.iter().any(|(id, _)| id.contains("popup-scroll")));
        nodes
            .into_iter()
            .filter(|(_, node)| node["role"] == "ListBoxOption")
            .map(|(_, node)| node["label"].clone())
            .collect::<Vec<_>>()
    };
    let before = options(cx);
    assert_eq!(before.len(), 6);
    cx.simulate_window_resize(handle, gpui_kit::size(px(640.), px(160.)));
    cx.run_until_parked();
    on(cx, handle, |w, cx| {
        w.render_frame(cx);
        w.render_frame(cx);
        let view = common::list_viewport(w, part::LISTBOX);
        common::assert_arrows(w, false, true);
        let first = bounds_of(w, "apple");
        w.click("popup-scroll-down", cx);
        w.render_frame(cx);
        assert_eq!(
            first.top() - view.top() + common::list_viewport(w, part::LISTBOX).top()
                - bounds_of(w, "apple").top(),
            view.size.height - first.size.height
        );
        assert!(trigger_focused(&mounted, w, cx));
        assert_eq!(selected(&mounted), ["banana"]);
        assert_eq!(active(&mounted, cx).as_deref(), Some("banana"));
        press(w, "end", cx);
        assert_option_ring_is_whole(w, part::LISTBOX, "leek", "End", cx);
        assert_list_at_end(w, part::LISTBOX, "leek", "End", cx);
        w.click("popup-scroll-up", cx);
        press(w, "home", cx);
        assert_option_ring_is_whole(w, part::LISTBOX, "apple", "Home", cx);
    });
    assert_eq!(options(cx), before);
    common::settle_frames(cx, handle);
    cx.simulate_window_resize(handle, SMALL_WINDOW);
    cx.run_until_parked();
    on(cx, handle, |w, cx| {
        w.render_frame(cx);
        w.render_frame(cx);
        assert!(w.try_find("popup-scroll-down").is_none());
        assert!(w.try_find("popup-scroll-up").is_none());
        assert_list_at_start(w, part::LISTBOX, "apple", "fits", cx);
    });
}

#[gpui_kit::test]
fn hover_timer_stops_on_leave_or_at_the_end(cx: &mut TestAppContext) {
    // Dropdown uses the same arrows without Menu's separate thumb timer.
    let mounted = mount_dropdown(cx, &[], |list| {
        list.options((0..20).map(|i| ListboxOption::new(format!("item-{i}"), format!("Fruit {i}"))))
    });
    let handle = mounted.window;
    cx.update(|cx| cx.set_reduce_motion(true));
    on(cx, handle, |w, cx| {
        press(w, "tab", cx);
        press(w, "down", cx);
    });
    for stop in ["leave", "end", "start"] {
        let first = on(cx, handle, |w, cx| {
            w.hover(
                if stop == "start" {
                    "popup-scroll-up"
                } else {
                    "popup-scroll-down"
                },
                cx,
            );
            bounds_of(w, "apple")
        });
        cx.executor().advance_clock(Duration::from_millis(310));
        cx.run_until_parked();
        on(cx, handle, |w, cx| {
            w.render_frame(cx);
            assert_ne!(bounds_of(w, "apple"), first, "{stop}");
            if stop == "leave" {
                w.pointer_move(gpui_kit::point(px(0.), px(0.)), None, cx);
            }
        });
        cx.executor().advance_clock(Duration::from_secs(4));
        cx.run_until_parked();
        assert!(
            !cx.executor()
                .dispatcher()
                .as_test()
                .unwrap()
                .advance_clock_to_next_timer(),
            "{stop}"
        );
        on(cx, handle, |w, cx| {
            w.render_frame(cx);
            match stop {
                "leave" => assert_list_at_start(w, part::LISTBOX, "banana", "one step", cx),
                "end" => {
                    common::assert_arrows(w, true, false);
                    assert_list_at_end(w, part::LISTBOX, "item-19", "end", cx);
                }
                _ => {
                    common::assert_arrows(w, false, true);
                    assert_list_at_start(w, part::LISTBOX, "apple", "start", cx);
                }
            }
        });
    }
}

#[gpui_kit::test]
fn grouped_arrows_visit_every_option_in_a_one_row_dropdown(cx: &mut TestAppContext) {
    for hover in [true, false] {
        let handle = mount(cx, gpui_kit::size(SMALL_WINDOW.width, px(88.)), |w, cx| {
            let state = w.use_keyed_state("grouped", cx, DropdownState::new);
            vec![
                Dropdown::new(ID, &state)
                    .group(
                        ListboxGroup::new("First")
                            .options([ListboxOption::new("a", "A"), ListboxOption::new("b", "B")]),
                    )
                    .group(
                        ListboxGroup::new("Second")
                            .options([ListboxOption::new("c", "C"), ListboxOption::new("d", "D")]),
                    )
                    .into_any_element(),
            ]
        });
        cx.update(|cx| cx.set_reduce_motion(true));
        on(cx, handle, |w, cx| {
            press(w, "tab", cx);
            press(w, "down", cx);
        });
        common::check_grouped_arrows(cx, handle, part::LISTBOX, hover);
        on(cx, handle, |w, cx| press(w, "escape", cx));
    }
}

#[gpui_kit::test]
fn programmatic_close_cancels_hover_before_the_next_step(cx: &mut TestAppContext) {
    let mounted = mount_dropdown(cx, &[], |list| {
        list.options((0..60).map(|i| ListboxOption::new(format!("item-{i}"), format!("Fruit {i}"))))
    });
    let handle = mounted.window;
    cx.update(|cx| cx.set_reduce_motion(true));
    on(cx, handle, |w, cx| {
        press(w, "tab", cx);
        press(w, "down", cx);
        w.hover("popup-scroll-down", cx);
    });
    cx.executor().advance_clock(Duration::from_millis(310));
    cx.run_until_parked();
    let (before, pointer) = on(cx, handle, |w, cx| {
        w.render_frame(cx);
        assert_list_at_start(w, part::LISTBOX, "banana", "first step", cx);
        let before = bounds_of(w, "apple");
        let pointer = w.mouse_position();
        mounted
            .state
            .update(cx, |state, cx| state.set_open(false, cx));
        w.render_frame(cx);
        assert!(w.try_find(part::LISTBOX).is_none());
        (before, pointer)
    });
    // Enough time for exactly one more tick, far short of the end.
    cx.executor().advance_clock(Duration::from_millis(110));
    cx.run_until_parked();
    assert!(
        !cx.executor()
            .dispatcher()
            .as_test()
            .unwrap()
            .advance_clock_to_next_timer()
    );
    on(cx, handle, |w, cx| {
        assert_eq!(w.mouse_position(), pointer);
        assert!(!w.last_input_was_keyboard());
        // Programmatic reopening preserves the previous scroll offset.
        mounted
            .state
            .update(cx, |state, cx| state.set_open(true, cx));
        w.render_frame(cx);
        assert_eq!(bounds_of(w, "apple"), before);
    });
}
