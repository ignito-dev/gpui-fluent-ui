//! UI integration tests for [`fluent_components::Combobox`].
//!
//! Base's `Combobox` gives the frame its role and expanded state, and Enter
//! and Escape. Base's editor is the field. The styled layer adds the list
//! (Dropdown's), filtering it by what is typed, Up and Down while focus stays
//! in the field, and putting the chosen option's text in the field. These
//! tests go through the flows a user performs.

mod common;

use std::{cell::RefCell, rc::Rc};

use common::{
    SMALL_WINDOW, announced, assert_list_at_end, assert_list_at_start, assert_option_ring_is_whole,
    mount, on,
};
use fluent_components::combobox::part;
use fluent_components::{Combobox, ComboboxState, ListboxOption};
use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Entity, Focusable as _, InteractiveElement as _,
    IntoElement as _, ParentElement as _, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, TestAppContext, Window, div, px,
};

/// The combobox's id, which its frame is observed under.
const ID: &str = "fruit";

struct Mounted {
    window: AnyWindowHandle,
    state: Entity<ComboboxState>,
    /// What the combobox has chosen: written by its `on_change`.
    selected: Rc<RefCell<Vec<SharedString>>>,
}

/// Mounts a combobox of four fruits, the last disabled, configured by
/// `configure`, with `selected` chosen.
fn mount_combobox(
    cx: &mut TestAppContext,
    selected: &[&str],
    configure: impl Fn(Combobox) -> Combobox + 'static,
) -> Mounted {
    let state: Rc<RefCell<Option<Entity<ComboboxState>>>> = Rc::default();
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
                .get_or_insert_with(|| cx.new(|cx| ComboboxState::new(window, cx)))
                .clone();
            let write = chosen.clone();
            vec![
                configure(
                    Combobox::new(ID, &entity)
                        .options([
                            ListboxOption::new("apple", "Apple"),
                            ListboxOption::new("banana", "Banana"),
                            ListboxOption::new("blueberry", "Blueberry"),
                            ListboxOption::new("cherry", "Cherry").disabled(true),
                        ])
                        .selected_values(chosen.borrow().clone())
                        .placeholder("Pick a fruit")
                        .accessibility_label("Fruit")
                        .on_change(move |values, _, _| *write.borrow_mut() = values.to_vec()),
                )
                .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| window.render_frame(cx));
    let state = state.borrow().clone().expect("the combobox has rendered");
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

fn field_text(mounted: &Mounted, cx: &App) -> String {
    mounted.state.read(cx).input().read(cx).value().to_string()
}

fn field_focused(mounted: &Mounted, window: &Window, cx: &App) -> bool {
    mounted.state.read(cx).focus_handle(cx).is_focused(window)
}

/// The names of the options the open list shows.
fn shown_options(window: &Window) -> Vec<String> {
    window
        .find_all_by_role(Role::ListBoxOption)
        .iter()
        .filter_map(|option| option.label().map(str::to_string))
        .collect()
}

/// Presses a key and draws the frame after it.
fn press(window: &mut Window, key: &str, cx: &mut App) {
    window.press(key, cx);
    window.render_frame(cx);
}

/// Types text into the focused field, and draws the frame after the field
/// has reported the change: the report reaches the combobox once the update
/// that typed is done.
fn type_text(cx: &mut TestAppContext, mounted: &Mounted, text: &str) {
    on(cx, mounted.window, |window, cx| window.input(text, cx));
    cx.run_until_parked();
    on(cx, mounted.window, |window, cx| window.render_frame(cx));
}

/// Focuses the field, as Tab does.
fn tab_in(cx: &mut TestAppContext, mounted: &Mounted) {
    on(cx, mounted.window, |window, cx| press(window, "tab", cx));
}

// -- Typing ---------------------------------------------------------------------

#[gpui_kit::test]
fn the_field_shows_the_chosen_option(cx: &mut TestAppContext) {
    let mounted = mount_combobox(cx, &["banana"], |combobox| combobox);

    on(cx, mounted.window, |_, cx| {
        assert_eq!(field_text(&mounted, cx), "Banana");
    });
}

#[gpui_kit::test]
fn typing_opens_the_list_filtered_to_what_was_typed(cx: &mut TestAppContext) {
    let mounted = mount_combobox(cx, &[], |combobox| combobox);

    tab_in(cx, &mounted);
    type_text(cx, &mounted, "b");
    on(cx, mounted.window, |window, cx| {
        assert!(is_open(&mounted, cx));
        assert_eq!(shown_options(window), ["Banana", "Blueberry"]);
        // The first option left is the one Enter would choose.
        assert_eq!(active(&mounted, cx).as_deref(), Some("banana"));
    });
    type_text(cx, &mounted, "lu");
    on(cx, mounted.window, |window, cx| {
        assert_eq!(shown_options(window), ["Blueberry"]);
        // Focus stays in the field while the list is open.
        assert!(field_focused(&mounted, window, cx));
    });
}

#[gpui_kit::test]
fn the_filter_ignores_case_and_matches_inside_a_word(cx: &mut TestAppContext) {
    let mounted = mount_combobox(cx, &[], |combobox| combobox);

    tab_in(cx, &mounted);
    type_text(cx, &mounted, "ERR");
    on(cx, mounted.window, |window, _| {
        assert_eq!(shown_options(window), ["Blueberry", "Cherry"]);
    });
}

#[gpui_kit::test]
fn a_query_nothing_matches_shows_no_list(cx: &mut TestAppContext) {
    let mounted = mount_combobox(cx, &[], |combobox| combobox);

    tab_in(cx, &mounted);
    type_text(cx, &mounted, "kiwi");
    on(cx, mounted.window, |window, cx| {
        assert!(is_open(&mounted, cx));
        assert!(window.try_find(part::LISTBOX).is_none());
    });
}

#[gpui_kit::test]
fn enter_chooses_the_active_option_and_puts_its_text_in_the_field(cx: &mut TestAppContext) {
    let mounted = mount_combobox(cx, &[], |combobox| combobox);

    tab_in(cx, &mounted);
    type_text(cx, &mounted, "blu");
    on(cx, mounted.window, |window, cx| {
        press(window, "enter", cx);
        assert_eq!(selected(&mounted), ["blueberry"]);
        assert!(!is_open(&mounted, cx));
    });
    // The caller gives the selection back, and the field shows it.
    on(cx, mounted.window, |window, cx| {
        window.render_frame(cx);
        assert_eq!(field_text(&mounted, cx), "Blueberry");
        assert!(field_focused(&mounted, window, cx));
    });
}

#[gpui_kit::test]
fn escape_closes_the_list_and_puts_the_selection_back(cx: &mut TestAppContext) {
    let mounted = mount_combobox(cx, &["apple"], |combobox| combobox);

    tab_in(cx, &mounted);
    // Tab selects the field's text, so typing replaces it.
    type_text(cx, &mounted, "b");
    on(cx, mounted.window, |window, cx| {
        assert!(is_open(&mounted, cx));
        assert_ne!(field_text(&mounted, cx), "Apple");
        press(window, "escape", cx);
        assert!(!is_open(&mounted, cx));
        window.render_frame(cx);
        assert_eq!(selected(&mounted), ["apple"]);
        assert_eq!(field_text(&mounted, cx), "Apple");
        assert!(field_focused(&mounted, window, cx));
    });
}

// -- Arrows -----------------------------------------------------------------------

#[gpui_kit::test]
fn down_opens_the_list_on_the_selected_option(cx: &mut TestAppContext) {
    let mounted = mount_combobox(cx, &["blueberry"], |combobox| combobox);

    on(cx, mounted.window, |window, cx| {
        press(window, "tab", cx);
        press(window, "down", cx);
        assert!(is_open(&mounted, cx));
        assert_eq!(active(&mounted, cx).as_deref(), Some("blueberry"));
        // Every option is shown: nothing has been typed.
        assert_eq!(
            shown_options(window),
            ["Apple", "Banana", "Blueberry", "Cherry"]
        );
    });
}

#[gpui_kit::test]
fn a_scrolled_list_keeps_its_padding_at_the_ends_and_the_ring_whole(cx: &mut TestAppContext) {
    let mounted = mount_combobox(cx, &["f29"], |combobox| {
        combobox
            .options((0..30).map(|at| ListboxOption::new(format!("f{at}"), format!("Fruit {at}"))))
    });

    on(cx, mounted.window, |window, cx| {
        press(window, "tab", cx);
        press(window, "down", cx);
        assert_eq!(active(&mounted, cx).as_deref(), Some("f29"));
        assert_list_at_end(window, part::LISTBOX, "f29", "opened", cx);
        for (key, last) in [("up", "apple"), ("down", "f29")] {
            while active(&mounted, cx).as_deref() != Some(last) {
                press(window, key, cx);
                let on = active(&mounted, cx).expect("an option is active");
                assert_option_ring_is_whole(window, part::LISTBOX, &on, key, cx);
            }
            if last == "apple" {
                assert_list_at_start(window, part::LISTBOX, last, key, cx);
            } else {
                assert_list_at_end(window, part::LISTBOX, last, key, cx);
            }
        }
    });
}

#[gpui_kit::test]
fn typing_after_scrolling_to_the_end_returns_to_the_first_match(cx: &mut TestAppContext) {
    let mounted = mount_combobox(cx, &[], |combobox| {
        combobox
            .options((0..30).map(|at| ListboxOption::new(format!("f{at}"), format!("Fruit {at}"))))
    });

    on(cx, mounted.window, |window, cx| {
        press(window, "tab", cx);
        press(window, "down", cx);
        while active(&mounted, cx).as_deref() != Some("f29") {
            press(window, "down", cx);
        }
        assert_list_at_end(window, part::LISTBOX, "f29", "at the end", cx);
    });
    type_text(cx, &mounted, "fruit");
    on(cx, mounted.window, |window, cx| {
        assert_eq!(active(&mounted, cx).as_deref(), Some("f0"));
        assert_list_at_start(window, part::LISTBOX, "f0", "filtered", cx);
        assert_option_ring_is_whole(window, part::LISTBOX, "f0", "filtered", cx);
    });
}

#[gpui_kit::test]
fn arrows_move_the_active_option_and_stop_at_either_end(cx: &mut TestAppContext) {
    let mounted = mount_combobox(cx, &[], |combobox| combobox);

    on(cx, mounted.window, |window, cx| {
        press(window, "tab", cx);
        press(window, "down", cx);
        assert_eq!(active(&mounted, cx).as_deref(), Some("apple"));
        press(window, "up", cx);
        assert_eq!(active(&mounted, cx).as_deref(), Some("apple"));
        for _ in 0..5 {
            press(window, "down", cx);
        }
        assert_eq!(active(&mounted, cx).as_deref(), Some("cherry"));
        press(window, "up", cx);
        press(window, "enter", cx);
        assert_eq!(selected(&mounted), ["blueberry"]);
    });
}

#[gpui_kit::test]
fn enter_on_a_disabled_option_chooses_nothing(cx: &mut TestAppContext) {
    let mounted = mount_combobox(cx, &[], |combobox| combobox);

    tab_in(cx, &mounted);
    type_text(cx, &mounted, "ch");
    on(cx, mounted.window, |window, cx| {
        assert_eq!(active(&mounted, cx).as_deref(), Some("cherry"));
        press(window, "enter", cx);
        assert!(selected(&mounted).is_empty());
    });
}

// -- Pointer ----------------------------------------------------------------------

#[gpui_kit::test]
fn the_chevron_toggles_the_list_and_focuses_the_field(cx: &mut TestAppContext) {
    let mounted = mount_combobox(cx, &[], |combobox| combobox);

    on(cx, mounted.window, |window, cx| {
        window.click(part::EXPAND_ICON, cx);
        window.render_frame(cx);
        assert!(is_open(&mounted, cx));
        assert!(field_focused(&mounted, window, cx));
        window.click(part::EXPAND_ICON, cx);
        window.render_frame(cx);
        assert!(!is_open(&mounted, cx));
    });
}

#[gpui_kit::test]
fn clicking_an_option_chooses_it(cx: &mut TestAppContext) {
    let mounted = mount_combobox(cx, &[], |combobox| combobox);

    on(cx, mounted.window, |window, cx| {
        window.click(part::INPUT, cx);
        window.render_frame(cx);
        assert!(is_open(&mounted, cx));
        window.click("banana", cx);
        window.render_frame(cx);
        assert_eq!(selected(&mounted), ["banana"]);
        assert!(!is_open(&mounted, cx));
    });
}

#[gpui_kit::test]
fn the_list_hangs_below_the_frame_and_is_as_wide(cx: &mut TestAppContext) {
    let mounted = mount_combobox(cx, &[], |combobox| combobox);

    on(cx, mounted.window, |window, cx| {
        window.click(part::EXPAND_ICON, cx);
        window.render_frame(cx);
        let trigger = window.find(part::TRIGGER).bounds();
        let list = window.find(part::LISTBOX).bounds();
        assert_eq!(trigger.size.width, px(250.));
        assert_eq!(list.size.width, trigger.size.width);
        assert_eq!(list.origin.y, trigger.bottom() + px(2.));
        let _ = &mounted;
    });
}

// -- Multiselect and clearing -----------------------------------------------------

#[gpui_kit::test]
fn a_multiselect_combobox_toggles_options_and_keeps_its_field_for_typing(cx: &mut TestAppContext) {
    let mounted = mount_combobox(cx, &["apple"], |combobox| combobox.multiselect(true));

    on(cx, mounted.window, |_, cx| {
        assert_eq!(field_text(&mounted, cx), "")
    });
    tab_in(cx, &mounted);
    type_text(cx, &mounted, "ban");
    on(cx, mounted.window, |window, cx| {
        press(window, "enter", cx);
        assert_eq!(selected(&mounted), ["apple", "banana"]);
        assert!(is_open(&mounted, cx));
        window.render_frame(cx);
        // The query is done with: the field is empty and every option back.
        assert_eq!(field_text(&mounted, cx), "");
        assert_eq!(shown_options(window).len(), 4);
    });
}

#[gpui_kit::test]
fn the_clear_button_takes_the_chevrons_place_and_clears(cx: &mut TestAppContext) {
    let mounted = mount_combobox(cx, &["apple"], |combobox| combobox.clearable(true));

    on(cx, mounted.window, |window, cx| {
        let clear = window.find(part::CLEAR_ICON);
        assert_eq!(clear.role(), Some(Role::Button));
        assert_eq!(clear.label(), Some("Clear selection"));
        // The chevron is kept, a pixel square, out of sight.
        assert_eq!(window.find(part::EXPAND_ICON).bounds().size.width, px(1.));
        window.click(part::CLEAR_ICON, cx);
        window.render_frame(cx);
        assert!(selected(&mounted).is_empty());
        window.render_frame(cx);
        assert_eq!(field_text(&mounted, cx), "");
        assert!(window.try_find(part::CLEAR_ICON).is_none());
    });
}

// -- Disabled ---------------------------------------------------------------------

#[gpui_kit::test]
fn a_disabled_combobox_takes_no_focus_and_says_what_it_holds(cx: &mut TestAppContext) {
    let mounted = mount_combobox(cx, &["banana"], |combobox| combobox.disabled(true));

    on(cx, mounted.window, |window, cx| {
        press(window, "tab", cx);
        assert!(!field_focused(&mounted, window, cx));
        press(window, "down", cx);
        assert!(!is_open(&mounted, cx));
        // The field is out of the tree, so the frame is the combobox.
        assert!(window.find_all_by_role(Role::EditableComboBox).is_empty());
        let boxes = window.find_all_by_role(Role::ComboBox);
        assert_eq!(boxes.len(), 1);
        let frame = window.find(ID);
        assert_eq!(frame.role(), Some(Role::ComboBox));
        assert_eq!(frame.disabled(), Some(true));
        assert_eq!(frame.label(), Some("Fruit"));
        assert_eq!(frame.value(), Some("Banana"));
    });
}

// -- Accessibility ----------------------------------------------------------------

#[gpui_kit::test]
fn the_editable_combobox_reports_its_value_and_popup_state(cx: &mut TestAppContext) {
    let mounted = mount_combobox(cx, &[], common::unchanged);
    let check = |cx: &mut TestAppContext, value, expanded| {
        let nodes = announced(cx, mounted.window);
        common::assert_combobox_editor(&nodes, "Fruit", "Pick a fruit", value, expanded);
    };
    check(cx, "", false);
    on(cx, mounted.window, |window, cx| press(window, "tab", cx));
    type_text(cx, &mounted, "b");
    check(cx, "b", true);
    on(cx, mounted.window, |window, cx| {
        assert!(field_focused(&mounted, window, cx));
        assert_eq!(window.find("banana").selected(), Some(false));
        press(window, "enter", cx);
    });
    check(cx, "Banana", false);
}

#[gpui_kit::test]
fn the_focused_editor_announces_whether_the_list_is_expanded(cx: &mut TestAppContext) {
    let mounted = mount_combobox(cx, &[], |combobox| combobox);

    on(cx, mounted.window, |window, cx| {
        press(window, "tab", cx);
        assert!(field_focused(&mounted, window, cx));

        let expanded = |window: &Window| {
            let editors = window.find_all_by_role(Role::EditableComboBox);
            assert_eq!(editors.len(), 1);
            assert_eq!(editors[0].label(), Some("Fruit"));
            editors[0].expanded()
        };
        assert_eq!(expanded(window), Some(false));

        press(window, "down", cx);
        assert!(is_open(&mounted, cx));
        assert_eq!(expanded(window), Some(true));

        press(window, "escape", cx);
        assert!(!is_open(&mounted, cx));
        assert_eq!(expanded(window), Some(false));
    });
}

#[gpui_kit::test]
fn the_outer_combobox_exposes_label_value_and_expand_collapse_actions(cx: &mut TestAppContext) {
    let mounted = mount_combobox(cx, &["banana"], common::unchanged);
    let nodes = announced(cx, mounted.window);
    let frame = common::announced_node(&nodes, ID);
    assert_eq!(frame["role"], "ComboBox");
    assert_eq!(frame["label"], "Fruit");
    assert_eq!(frame["value"], "Banana");
    assert_eq!(frame["expanded"], false);
    let actions = frame["on_action"]
        .as_array()
        .expect("ComboBox frame exposes accessibility actions");
    assert!(actions.iter().any(|a| a == "Expand"), "{frame}");
    assert!(actions.iter().any(|a| a == "Collapse"), "{frame}");
}

/// Each host has all three editable pickers. Neither an extra layout pass
/// nor a second instance in the window should cost an editor its identity.
#[gpui_kit::test]
fn editable_comboboxes_in_cached_views_list_rows_and_overlays(cx: &mut TestAppContext) {
    use fluent_components::{FontPicker, FontPickerState, TagPicker, TagPickerState};
    use gpui_kit::{Context, IntoElement, Render, StyleRefinement, deferred, uniform_list};

    struct Fields(&'static str);

    impl Render for Fields {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let fruit = window.use_keyed_state("fruit-state", cx, ComboboxState::new);
            let people = window.use_keyed_state("people-state", cx, TagPickerState::new);
            let font = window.use_keyed_state("font-state", cx, FontPickerState::new);
            div()
                .flex()
                .flex_col()
                .child(
                    FontPicker::new("font", &font).accessibility_label(format!("{} font", self.0)),
                )
                .child(
                    Combobox::new("fruit", &fruit).accessibility_label(format!("{} fruit", self.0)),
                )
                .child(
                    TagPicker::new("people", &people)
                        .accessibility_label(format!("{} people", self.0)),
                )
        }
    }

    let cached = cx.new(|_| Fields("Cached"));
    let row = cx.new(|_| Fields("Row"));
    let overlay = cx.new(|_| Fields("Overlay"));
    let window = mount(cx, SMALL_WINDOW, move |_, _| {
        let row = row.clone();
        vec![
            cached
                .clone()
                .cached(StyleRefinement::default().w(px(320.)).h(px(100.)))
                .into_any_element(),
            uniform_list("rows", 1, move |range, _, _| {
                range.map(|_| row.clone()).collect()
            })
            .w(px(320.))
            .h(px(100.))
            .into_any_element(),
            deferred(overlay.clone()).into_any_element(),
        ]
    });

    on(cx, window, |window, _| {
        assert_eq!(window.find_all_by_role(Role::EditableComboBox).len(), 9);
    });
    let nodes = announced(cx, window);
    let mut labels: Vec<_> = nodes
        .iter()
        .filter(|(_, aria)| aria["role"] == "EditableComboBox")
        .map(|(_, aria)| aria["label"].as_str().expect("named editor"))
        .collect();
    labels.sort_unstable();
    assert_eq!(
        labels,
        [
            "Cached font",
            "Cached fruit",
            "Cached people",
            "Overlay font",
            "Overlay fruit",
            "Overlay people",
            "Row font",
            "Row fruit",
            "Row people"
        ]
    );
}

// -- Width ------------------------------------------------------------------------

#[gpui_kit::test]
fn a_combobox_is_at_least_as_wide_as_a_fluent_field(cx: &mut TestAppContext) {
    let mounted = mount_combobox(cx, &[], |combobox| combobox.w(px(120.)));

    on(cx, mounted.window, |window, _| {
        // A width through `Styled` lands on the outer box; the frame inside
        // keeps Fluent's minimum and overflows it.
        assert_eq!(window.find(part::TRIGGER).bounds().size.width, px(120.));
        assert_eq!(window.find(ID).bounds().size.width, px(250.));
        let _ = &mounted;
    });
}

#[gpui_kit::test]
fn a_smaller_minimum_width_lets_a_combobox_be_narrower(cx: &mut TestAppContext) {
    let mounted = mount_combobox(cx, &[], |combobox| {
        combobox.with_min_width(px(120.)).w(px(120.))
    });

    on(cx, mounted.window, |window, _| {
        assert_eq!(window.find(part::TRIGGER).bounds().size.width, px(120.));
        assert_eq!(window.find(ID).bounds().size.width, px(120.));
        let _ = &mounted;
    });
}

// -- Choosing one -------------------------------------------------------------

#[gpui_kit::test]
fn on_select_names_the_option_a_single_select_list_chose(cx: &mut TestAppContext) {
    let picked: Rc<RefCell<Vec<SharedString>>> = Rc::default();
    let mounted = mount_combobox(cx, &[], {
        let picked = picked.clone();
        move |combobox| {
            let picked = picked.clone();
            combobox.on_select(move |value, _, _| picked.borrow_mut().push(value.clone()))
        }
    });

    on(cx, mounted.window, |window, cx| {
        window.click(part::EXPAND_ICON, cx);
        window.render_frame(cx);
        window.click("banana", cx);
        window.render_frame(cx);
    });
    assert_eq!(*picked.borrow(), ["banana"]);
    assert_eq!(selected(&mounted), ["banana"]);
}

// -- Inside something clickable -----------------------------------------------

#[gpui_kit::test]
fn a_click_on_the_clear_button_does_not_reach_a_clickable_parent(cx: &mut TestAppContext) {
    let state: Rc<RefCell<Option<Entity<ComboboxState>>>> = Rc::default();
    let cleared = Rc::new(std::cell::Cell::new(0));
    let reached = Rc::new(std::cell::Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let (state, cleared, reached) = (state.clone(), cleared.clone(), reached.clone());
        move |window, cx| {
            let entity = state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| ComboboxState::new(window, cx)))
                .clone();
            let (cleared, reached) = (cleared.clone(), reached.clone());
            vec![
                div()
                    .id("row")
                    .on_click(move |_, _, _| reached.set(reached.get() + 1))
                    .child(
                        Combobox::new(ID, &entity)
                            .options([ListboxOption::new("apple", "Apple")])
                            .selected_values(["apple"])
                            .clearable(true)
                            .on_change(move |_, _, _| cleared.set(cleared.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| window.render_frame(cx));

    on(cx, window, |window, cx| {
        window.click(part::CLEAR_ICON, cx);
        window.render_frame(cx);
    });
    assert_eq!(cleared.get(), 1);
    assert_eq!(reached.get(), 0);
}

#[gpui_kit::test]
fn builders_set_what_the_readers_report(cx: &mut TestAppContext) {
    let mounted = mount_combobox(cx, &[], |combobox| combobox);

    let combobox = Combobox::new(ID, &mounted.state);
    assert!(combobox.selection().is_empty());
    let combobox = combobox.selected_values(["apple"]);
    assert_eq!(combobox.selection(), ["apple"]);
}

#[gpui_kit::test]
fn rtl_mirrors_combobox_input_chevron_and_clear_button(cx: &mut TestAppContext) {
    let measure = |cx: &mut TestAppContext, dir: gpui_kit::base::LayoutDirection| {
        cx.update(|cx| gpui_kit::base::LayoutDirection::set_global(dir, cx));
        let mounted = mount_combobox(cx, &[], |c| c.w(px(240.)));
        let plain = on(cx, mounted.window, |window, _| {
            (
                window.find(part::INPUT).bounds(),
                window.find(part::EXPAND_ICON).bounds(),
            )
        });
        let clearable = mount_combobox(cx, &["apple"], |c| c.clearable(true).w(px(240.)));
        let clear = on(cx, clearable.window, |window, _| {
            (
                window.find(part::INPUT).bounds(),
                window.find(part::CLEAR_ICON).bounds(),
            )
        });
        (plain, clear)
    };

    let ((ltr_in, ltr_chev), (ltr_cin, ltr_clear)) =
        measure(cx, gpui_kit::base::LayoutDirection::Ltr);
    let ((rtl_in, rtl_chev), (rtl_cin, rtl_clear)) =
        measure(cx, gpui_kit::base::LayoutDirection::Rtl);

    assert!(ltr_in.right() <= ltr_chev.left());
    assert!(
        rtl_chev.right() <= rtl_in.left(),
        "Combobox chevron should sit to the left of the input in RTL"
    );

    assert!(ltr_cin.right() <= ltr_clear.left());
    assert!(
        rtl_clear.right() <= rtl_cin.left(),
        "Combobox clear button should sit to the left of the input in RTL"
    );
}

// Open and close with focus on an accessible control. A debug build must
// not make two accessibility focus claims in one frame.
#[gpui_kit::test]
fn opening_and_closing_under_a11y_claims_focus_once(cx: &mut TestAppContext) {
    let mounted = mount_combobox(cx, &[], |combobox| combobox);
    let _ = announced(cx, mounted.window);
    tab_in(cx, &mounted);
    on(cx, mounted.window, |window, _| {
        common::assert_accessible_focus(window);
    });
    type_text(cx, &mounted, "b");
    on(cx, mounted.window, |window, cx| {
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

/// While the pointer is held down on a focused combobox its underline takes
/// the pressed brand colour, for the press that focuses it and for every
/// press after, and goes back when the pointer is let go.
#[gpui_kit::test]
fn every_press_on_the_focused_field_darkens_its_underline(cx: &mut TestAppContext) {
    use fluent_theme::ActiveFluentTheme as _;
    use gpui_kit::MouseButton;
    use gpui_kit::test::TestEventExt as _;

    let mounted = mount_combobox(cx, &[], |combobox| combobox);
    on(cx, mounted.window, |window, cx| {
        let theme = cx.fluent().clone();
        let frame = window.find(ID).bounds();
        let underline = |window: &Window| {
            common::painted_boxes(window)
                .into_iter()
                .find(|b| {
                    b.border_widths[2] == theme.stroke.thick
                        && b.border_widths[0] == px(0.)
                        && b.bounds.bottom() == frame.bottom()
                })
                .map(|b| b.border_color)
        };
        let field = window.find(part::INPUT).bounds().center();
        window.pointer_move(field, None, cx);
        for press in ["the press that focuses", "a press on the focused field"] {
            window.pointer_down(field, MouseButton::Left, cx);
            assert_eq!(
                underline(window),
                Some(theme.colors.compound_brand_stroke_pressed),
                "{press}"
            );
            window.pointer_up(field, MouseButton::Left, cx);
            assert_eq!(
                underline(window),
                Some(theme.colors.compound_brand_stroke),
                "{press}, let go"
            );
            assert!(field_focused(&mounted, window, cx));
        }
    });
}

// -- Live-region popup announcements ----------------------------------------------

#[gpui_kit::test]
fn live_status_waits_for_the_owner_to_apply_a_toggle(cx: &mut TestAppContext) {
    let mounted = mount_combobox(cx, &[], |c| c.multiselect(true).on_change(|_, _, _| {}));
    common::check_controlled_toggle(
        cx,
        mounted.window,
        &mounted.selected,
        "apple",
        "Apple, 1 of 4",
        "Apple, selected, 1 of 4",
        "enter",
    );
}

#[gpui_kit::test]
fn live_status_announces_keyboard_navigation_filtering_and_states(cx: &mut TestAppContext) {
    use common::{announced_statuses, assert_single_status};
    use gpui_kit::test::TestEventExt as _;

    let mounted = mount_combobox(cx, &[], |combobox| combobox);
    common::activate(cx, mounted.window);
    let initial_bounds = on(cx, mounted.window, |window, _| {
        window.find(part::TRIGGER).bounds()
    });

    // First frame (closed): stable status node is present and silent.
    let status_id = assert_single_status(&announced_statuses(cx, mounted.window), None);

    // Pointer-only opening and hovering options stay silent.
    on(cx, mounted.window, |window, cx| {
        window.click(part::EXPAND_ICON, cx);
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
        assert!(field_focused(&mounted, window, cx));
        assert_eq!(window.find(part::TRIGGER).bounds(), initial_bounds);
    });
    assert_eq!(
        assert_single_status(
            &announced_statuses(cx, mounted.window),
            Some("Apple, 1 of 4")
        ),
        status_id
    );

    // Down walks enabled and disabled options; clamping and repaints leave payload unchanged.
    for (stroke, expected) in [
        ("down", "Banana, 2 of 4"),
        ("down", "Blueberry, 3 of 4"),
        ("down", "Cherry, disabled, 4 of 4"),
        ("down", "Cherry, disabled, 4 of 4"),
        ("up", "Blueberry, 3 of 4"),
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
            Some("Blueberry, 3 of 4")
        ),
        status_id
    );

    // Escape closes silently.
    on(cx, mounted.window, |window, cx| press(window, "escape", cx));
    assert_eq!(
        assert_single_status(&announced_statuses(cx, mounted.window), None),
        status_id
    );

    // Committed filtering announces live filtered position and count; no results clears silently.
    type_text(cx, &mounted, "b");
    assert_eq!(
        assert_single_status(
            &announced_statuses(cx, mounted.window),
            Some("Banana, 1 of 2")
        ),
        status_id
    );
    type_text(cx, &mounted, "lu");
    assert_eq!(
        assert_single_status(
            &announced_statuses(cx, mounted.window),
            Some("Blueberry, 1 of 1")
        ),
        status_id
    );
    // Home/End still move the caret inside the editable input without hijacking.
    on(cx, mounted.window, |window, cx| {
        press(window, "home", cx);
        press(window, "end", cx);
        assert_eq!(field_text(&mounted, cx), "blu");
    });
    type_text(cx, &mounted, "z");
    assert_eq!(
        assert_single_status(&announced_statuses(cx, mounted.window), None),
        status_id
    );

    // Backspace restores matches and announces again; Enter selects and closes silently.
    on(cx, mounted.window, |window, cx| {
        press(window, "backspace", cx)
    });
    cx.run_until_parked();
    on(cx, mounted.window, |window, cx| window.render_frame(cx));
    assert_eq!(
        assert_single_status(
            &announced_statuses(cx, mounted.window),
            Some("Blueberry, 1 of 1")
        ),
        status_id
    );
    on(cx, mounted.window, |window, cx| press(window, "enter", cx));
    assert_eq!(selected(&mounted), ["blueberry"]);
    on(cx, mounted.window, |_, cx| {
        assert_eq!(field_text(&mounted, cx), "Blueberry");
        assert!(!is_open(&mounted, cx));
    });
    assert_eq!(
        assert_single_status(&announced_statuses(cx, mounted.window), None),
        status_id
    );

    // Reopening via keyboard on a selected option includes selected state, and blur clears silently.
    on(cx, mounted.window, |window, cx| press(window, "down", cx));
    assert_eq!(
        assert_single_status(
            &announced_statuses(cx, mounted.window),
            Some("Blueberry, selected, 3 of 4")
        ),
        status_id
    );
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
}

#[gpui_kit::test]
fn live_status_announces_multiselect_toggles_and_repeats_after_clear(cx: &mut TestAppContext) {
    use common::{announced_statuses, assert_single_status};

    let mounted = mount_combobox(cx, &["apple"], |c| c.multiselect(true).clearable(true));
    let window = mounted.window;
    common::activate(cx, window);
    tab_in(cx, &mounted);
    let status_id = assert_single_status(&announced_statuses(cx, window), None);
    let check = |cx: &mut TestAppContext, expected| {
        assert_eq!(
            assert_single_status(&announced_statuses(cx, window), expected),
            status_id
        );
    };

    // A choice ends the query. Its position is in the list now on screen.
    type_text(cx, &mounted, "ban");
    check(cx, Some("Banana, 1 of 1"));
    on(cx, window, |window, cx| press(window, "enter", cx));
    assert_eq!(selected(&mounted), ["apple", "banana"]);
    check(cx, Some("Banana, selected, 2 of 4"));
    on(cx, window, |window, cx| press(window, "enter", cx));
    assert_eq!(selected(&mounted), ["apple"]);
    check(cx, Some("Banana, 2 of 4"));

    on(cx, window, |window, cx| press(window, "enter", cx));
    check(cx, Some("Banana, selected, 2 of 4"));
    on(cx, window, |window, cx| {
        window.click(part::CLEAR_ICON, cx);
        window.render_frame(cx);
        assert!(selected(&mounted).is_empty());
        assert!(is_open(&mounted, cx));
    });
    check(cx, None);
    on(cx, window, |window, cx| press(window, "enter", cx));
    assert_eq!(selected(&mounted), ["banana"]);
    check(cx, Some("Banana, selected, 2 of 4"));

    // A click stays silent even after keyboard navigation.
    on(cx, window, |window, cx| {
        window.click("blueberry", cx);
        window.render_frame(cx);
    });
    assert_eq!(selected(&mounted), ["banana", "blueberry"]);
    check(cx, None);
    on(cx, window, |window, cx| press(window, "escape", cx));
    check(cx, None);
}

#[gpui_kit::test]
fn live_status_uses_the_source_of_the_pick_even_after_a_pointer_open(cx: &mut TestAppContext) {
    use common::{announced_statuses, assert_single_status};

    let mounted = mount_combobox(cx, &[], |c| c.multiselect(true));
    let window = mounted.window;
    common::activate(cx, window);
    assert_single_status(&announced_statuses(cx, window), None);
    on(cx, window, |window, cx| {
        window.click(part::EXPAND_ICON, cx);
        window.render_frame(cx);
        window.click("banana", cx);
        window.render_frame(cx);
    });
    assert_eq!(selected(&mounted), ["banana"]);
    assert_single_status(&announced_statuses(cx, window), None);

    on(cx, window, |window, cx| press(window, "enter", cx));
    assert!(selected(&mounted).is_empty());
    assert_single_status(&announced_statuses(cx, window), Some("Banana, 2 of 4"));
}

#[gpui_kit::test]
fn live_status_skips_formatting_without_an_accessibility_client(cx: &mut TestAppContext) {
    use fluent_components::{BuiltinText, TextOverrides};

    let mounted = mount_combobox(cx, &[], |c| c.multiselect(true));
    common::activate(cx, mounted.window);
    tab_in(cx, &mounted);
    on(cx, mounted.window, |window, cx| {
        assert!(!window.is_a11y_active());
        TextOverrides::new(|key| {
            assert!(!matches!(key, BuiltinText::OptionAnnouncement { .. }));
            None
        })
        .install(cx);
        press(window, "down", cx);
        press(window, "enter", cx);
        assert_eq!(selected(&mounted), ["apple"]);
    });
}

#[gpui_kit::test]
fn live_status_handles_groups_duplicate_names_multiselect_and_composition(cx: &mut TestAppContext) {
    use common::{announced_statuses, assert_single_status};
    use fluent_components::ListboxGroup;
    use gpui_kit::ElementInputHandler;
    use gpui_kit::test::TestInput;

    // Groups (excluding headings), duplicate names (matched by key), and multiselect toggles.
    let state: Rc<RefCell<Option<Entity<ComboboxState>>>> = Rc::default();
    let chosen: Rc<RefCell<Vec<SharedString>>> = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let state = state.clone();
        let chosen = chosen.clone();
        move |window, cx| {
            let entity = state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| ComboboxState::new(window, cx)))
                .clone();
            let write = chosen.clone();
            vec![
                Combobox::new(ID, &entity)
                    .group(ListboxGroup::new("Group A").options([
                        ListboxOption::new("dup-1", "Same"),
                        ListboxOption::new("dup-2", "Same"),
                    ]))
                    .group(
                        ListboxGroup::new("Group B").option(ListboxOption::new("other", "Other")),
                    )
                    .multiselect(true)
                    .selected_values(chosen.borrow().clone())
                    .accessibility_label("Items")
                    .on_change(move |values, _, _| *write.borrow_mut() = values.to_vec())
                    .into_any_element(),
            ]
        }
    });
    let entity = state.borrow().clone().expect("combobox state");
    common::activate(cx, window);
    on(cx, window, |window, cx| {
        press(window, "tab", cx);
        press(window, "down", cx);
    });
    assert_single_status(&announced_statuses(cx, window), Some("Same, 1 of 3"));

    // Duplicate display name with distinct key updates position.
    on(cx, window, |window, cx| press(window, "down", cx));
    assert_single_status(&announced_statuses(cx, window), Some("Same, 2 of 3"));

    // Heading in Group B is excluded from position and count.
    on(cx, window, |window, cx| press(window, "down", cx));
    assert_single_status(&announced_statuses(cx, window), Some("Other, 3 of 3"));

    // Enter announces the new state while leaving the list open.
    on(cx, window, |window, cx| press(window, "enter", cx));
    assert_eq!(*chosen.borrow(), [SharedString::from("other")]);
    assert!(on(cx, window, |_, cx| entity.read(cx).is_open()));
    assert_single_status(
        &announced_statuses(cx, window),
        Some("Other, selected, 3 of 3"),
    );

    // Moving away and back announces the updated selected state.
    on(cx, window, |window, cx| press(window, "up", cx));
    assert_single_status(&announced_statuses(cx, window), Some("Same, 2 of 3"));
    on(cx, window, |window, cx| press(window, "down", cx));
    assert_single_status(
        &announced_statuses(cx, window),
        Some("Other, selected, 3 of 3"),
    );

    // IME composition suppresses announcements until text is committed.
    let input = on(cx, window, |_, cx| entity.read(cx).input().clone());
    on(cx, window, |window, cx| {
        let bounds = window.find(part::INPUT).bounds();
        TestInput::new(ElementInputHandler::new(bounds, input.clone()), window)
            .compose_text(None, "o", None, cx);
        assert!(input.read(cx).is_composing());
    });
    cx.run_until_parked();
    on(cx, window, |window, cx| window.render_frame(cx));
    assert_single_status(&announced_statuses(cx, window), None);

    on(cx, window, |window, cx| {
        let bounds = window.find(part::INPUT).bounds();
        TestInput::new(ElementInputHandler::new(bounds, input.clone()), window)
            .commit_text("oth", cx);
        assert!(!input.read(cx).is_composing());
    });
    cx.run_until_parked();
    on(cx, window, |window, cx| window.render_frame(cx));
    assert_single_status(
        &announced_statuses(cx, window),
        Some("Other, selected, 1 of 1"),
    );

    // Disabled combobox stays silent.
    let disabled = mount_combobox(cx, &["apple"], |c| c.disabled(true));
    assert_single_status(&announced_statuses(cx, disabled.window), None);
}

#[gpui_kit::test]
fn live_status_isolates_two_comboboxes_and_works_in_cached_list_and_overlay(
    cx: &mut TestAppContext,
) {
    use common::announced_statuses;
    use gpui_kit::{Context, Render, StyleRefinement, deferred, uniform_list};

    // Two sibling comboboxes in one window have distinct status nodes; only the open focused one speaks.
    let first: Rc<RefCell<Option<Entity<ComboboxState>>>> = Rc::default();
    let second: Rc<RefCell<Option<Entity<ComboboxState>>>> = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let (first, second) = (first.clone(), second.clone());
        move |window, cx| {
            let a = first
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| ComboboxState::new(window, cx)))
                .clone();
            let b = second
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| ComboboxState::new(window, cx)))
                .clone();
            vec![
                Combobox::new("first", &a)
                    .options([
                        ListboxOption::new("a1", "Alpha"),
                        ListboxOption::new("a2", "Beta"),
                    ])
                    .accessibility_label("First")
                    .into_any_element(),
                Combobox::new("second", &b)
                    .options([
                        ListboxOption::new("b1", "Gamma"),
                        ListboxOption::new("b2", "Delta"),
                    ])
                    .accessibility_label("Second")
                    .into_any_element(),
            ]
        }
    });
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
    let statuses = announced_statuses(cx, window);
    let active_texts: Vec<_> = statuses
        .iter()
        .filter_map(|(_, _, aria)| aria["label"].as_str())
        .collect();
    assert_eq!(active_texts, ["Beta, 2 of 2"]);

    // Focus moves to the second combobox: first clears, second announces only its own highlight.
    on(cx, window, |window, cx| {
        second.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
    });
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        press(window, "down", cx);
    });
    let statuses = announced_statuses(cx, window);
    let active_texts: Vec<_> = statuses
        .iter()
        .filter_map(|(_, _, aria)| aria["label"].as_str())
        .collect();
    assert_eq!(active_texts, ["Gamma, 1 of 2"]);

    // Cached view, uniform_list row, and deferred overlay each announce on keyboard navigation.
    struct Hosted {
        label: &'static str,
        state: Entity<ComboboxState>,
        _sub: gpui_kit::Subscription,
    }
    impl Hosted {
        fn new(label: &'static str, window: &mut Window, cx: &mut Context<Self>) -> Self {
            let state = cx.new(|cx| ComboboxState::new(window, cx));
            let _sub = cx.observe(&state, |_, _, cx| cx.notify());
            Self { label, state, _sub }
        }
    }
    impl Render for Hosted {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl gpui_kit::IntoElement {
            Combobox::new(self.label, &self.state)
                .options([
                    ListboxOption::new("one", format!("{} One", self.label)),
                    ListboxOption::new("two", format!("{} Two", self.label)),
                ])
                .accessibility_label(self.label)
        }
    }

    let hosted: Rc<RefCell<Vec<Entity<Hosted>>>> = Rc::default();
    let layout_window = mount(cx, SMALL_WINDOW, {
        let hosted = hosted.clone();
        move |window, cx| {
            let mut list = hosted.borrow_mut();
            if list.is_empty() {
                list.push(cx.new(|cx| Hosted::new("Cached", window, cx)));
                list.push(cx.new(|cx| Hosted::new("Row", window, cx)));
                list.push(cx.new(|cx| Hosted::new("Overlay", window, cx)));
            }
            let (c, r, o) = (list[0].clone(), list[1].clone(), list[2].clone());
            vec![
                c.cached(StyleRefinement::default().w(px(300.)).h(px(40.)))
                    .into_any_element(),
                uniform_list("combo-rows", 1, move |range, _, _| {
                    range.map(|_| r.clone()).collect()
                })
                .w(px(300.))
                .h(px(44.))
                .into_any_element(),
                deferred(o).into_any_element(),
            ]
        }
    });
    let hosted = hosted.borrow().clone();
    common::activate(cx, layout_window);
    for (entity, label) in hosted.iter().zip(["Cached", "Row", "Overlay"]) {
        on(cx, layout_window, |window, cx| {
            entity
                .read(cx)
                .state
                .read(cx)
                .focus_handle(cx)
                .focus(window, cx);
            window.render_frame(cx);
            press(window, "down", cx);
            press(window, "down", cx);
        });
        cx.run_until_parked();
        let statuses = announced_statuses(cx, layout_window);
        let active_texts: Vec<_> = statuses
            .iter()
            .filter_map(|(_, _, aria)| aria["label"].as_str())
            .collect();
        assert_eq!(active_texts, [format!("{label} Two, 2 of 2")]);
        on(cx, layout_window, |window, cx| press(window, "escape", cx));
    }
}

#[gpui_kit::test]
fn live_status_probe_updates_when_highlighted_option_is_renamed_or_disabled(
    cx: &mut TestAppContext,
) {
    use common::{announced_statuses, assert_single_status};
    use std::cell::Cell;

    let state: Rc<RefCell<Option<Entity<ComboboxState>>>> = Rc::default();
    let label = Rc::new(RefCell::new(SharedString::from("Old")));
    let disabled = Rc::new(Cell::new(false));
    let selected = Rc::new(RefCell::new(vec![SharedString::from("k")]));

    let window = mount(cx, SMALL_WINDOW, {
        let (state, label, disabled, selected) = (
            state.clone(),
            label.clone(),
            disabled.clone(),
            selected.clone(),
        );
        move |window, cx| {
            let s = state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| ComboboxState::new(window, cx)))
                .clone();
            vec![
                Combobox::new("rename-probe", &s)
                    .options([
                        ListboxOption::new("a", "One"),
                        ListboxOption::new("b", "Two"),
                        ListboxOption::new("c", "Three"),
                        ListboxOption::new("d", "Four"),
                        ListboxOption::new("k", label.borrow().clone()).disabled(disabled.get()),
                    ])
                    .selected_values(selected.borrow().iter().cloned())
                    .accessibility_label("Items")
                    .into_any_element(),
            ]
        }
    });
    let state = state.borrow().clone().unwrap();
    common::activate(cx, window);

    on(cx, window, |window, cx| {
        state.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        press(window, "down", cx);
    });
    let status_id = assert_single_status(
        &announced_statuses(cx, window),
        Some("Old, selected, 5 of 5"),
    );

    // Rename and disable the highlighted option in place: status must reflect the new text and state.
    *label.borrow_mut() = SharedString::from("New");
    disabled.set(true);
    on(cx, window, |window, cx| window.render_frame(cx));
    assert_eq!(
        assert_single_status(
            &announced_statuses(cx, window),
            Some("New, selected, disabled, 5 of 5")
        ),
        status_id
    );

    // External selection-only toggle without renaming/disabling still does not echo.
    selected.borrow_mut().clear();
    on(cx, window, |window, cx| window.render_frame(cx));
    assert_eq!(
        assert_single_status(
            &announced_statuses(cx, window),
            Some("New, selected, disabled, 5 of 5")
        ),
        status_id
    );
}

#[gpui_kit::test]
fn live_status_probe_clears_on_first_frame_when_modal_opens_with_navigation(
    cx: &mut TestAppContext,
) {
    use common::{announced_statuses, assert_single_status, statuses_in_last_frame};
    use fluent_components::{Dialog, DialogHandle};

    let state: Rc<RefCell<Option<Entity<ComboboxState>>>> = Rc::default();
    let dialog = DialogHandle::new(false);

    let window = mount(cx, SMALL_WINDOW, {
        let (state, dialog) = (state.clone(), dialog.clone());
        move |window, cx| {
            let s = state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| ComboboxState::new(window, cx)))
                .clone();
            vec![
                Combobox::new("modal-probe", &s)
                    .options([
                        ListboxOption::new("a", "Alpha"),
                        ListboxOption::new("b", "Beta"),
                    ])
                    .accessibility_label("Choices")
                    .into_any_element(),
                Dialog::new("dialog-0", &dialog)
                    .title("Check")
                    .into_any_element(),
            ]
        }
    });
    let state = state.borrow().clone().unwrap();
    common::activate(cx, window);

    on(cx, window, |window, cx| {
        state.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        press(window, "down", cx);
    });
    assert_single_status(&announced_statuses(cx, window), Some("Alpha, 1 of 2"));

    // Navigate AND open the modal before the next draw: the very first accessibility frame
    // that includes the dialog must already silence the background picker's status.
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
fn live_status_probe_survives_cached_unchanged_draws_without_readding(cx: &mut TestAppContext) {
    check_status_host(cx, StatusHost::Cached);
}

#[gpui_kit::test]
fn live_status_in_nested_deferred_overlay(cx: &mut TestAppContext) {
    check_status_host(cx, StatusHost::Nested);
}

#[gpui_kit::test]
fn live_status_in_nested_cached_overlay(cx: &mut TestAppContext) {
    check_status_host(cx, StatusHost::NestedCached);
}

#[gpui_kit::test]
fn live_status_in_high_priority_overlay(cx: &mut TestAppContext) {
    check_status_host(cx, StatusHost::HighPriority);
}

#[gpui_kit::test]
fn live_status_in_uniform_list_row(cx: &mut TestAppContext) {
    check_status_host(cx, StatusHost::Uniform);
}

#[gpui_kit::test]
fn live_status_in_virtual_list_row(cx: &mut TestAppContext) {
    check_status_host(cx, StatusHost::Virtual);
}

enum StatusHost {
    Cached,
    Nested,
    NestedCached,
    HighPriority,
    Uniform,
    Virtual,
}

fn check_status_host(cx: &mut TestAppContext, host: StatusHost) {
    use common::{announced_statuses, assert_single_status, statuses_in_last_frame};
    use fluent_components::{VirtualList, VirtualListScrollHandle};
    use gpui_kit::{Context, Render, StyleRefinement, deferred, uniform_list};
    use std::cell::Cell;

    struct HostedCombo {
        state: Entity<ComboboxState>,
        _sub: gpui_kit::Subscription,
    }
    impl HostedCombo {
        fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
            let state = cx.new(|cx| ComboboxState::new(window, cx));
            let _sub = cx.observe(&state, |_, _, cx| cx.notify());
            Self { state, _sub }
        }
    }
    impl Render for HostedCombo {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl gpui_kit::IntoElement {
            Combobox::new("cached-probe", &self.state)
                .options([
                    ListboxOption::new("a", "Alpha"),
                    ListboxOption::new("b", "Beta"),
                ])
                .accessibility_label("Cached")
        }
    }

    let scroll = VirtualListScrollHandle::new();
    let pane: Rc<RefCell<Option<Entity<HostedCombo>>>> = Rc::default();
    let mounted = Rc::new(Cell::new(true));
    let window = mount(cx, SMALL_WINDOW, {
        let (pane, mounted) = (pane.clone(), mounted.clone());
        move |window, cx| {
            let view = pane
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| HostedCombo::new(window, cx)))
                .clone();
            if !mounted.get() {
                return Vec::new();
            }
            vec![match host {
                StatusHost::Cached => view
                    .cached(StyleRefinement::default().w(px(300.)).h(px(40.)))
                    .into_any_element(),
                StatusHost::Nested => deferred(deferred(view)).into_any_element(),
                StatusHost::NestedCached => deferred(deferred(deferred(
                    view.cached(StyleRefinement::default().w(px(300.)).h(px(40.))),
                )))
                .into_any_element(),
                StatusHost::HighPriority => deferred(view).with_priority(111).into_any_element(),
                StatusHost::Uniform => uniform_list("rows", 1, move |range, _, _| {
                    range.map(|_| view.clone()).collect()
                })
                .w(px(300.))
                .h(px(44.))
                .into_any_element(),
                StatusHost::Virtual => div()
                    .w(px(300.))
                    .h(px(44.))
                    .child(VirtualList::vertical(
                        "rows",
                        cx.entity(),
                        Rc::new(vec![gpui_kit::size(px(300.), px(40.))]),
                        &scroll,
                        move |_, range, _, _| {
                            range
                                .map(|_| view.clone().into_any_element())
                                .collect::<Vec<_>>()
                        },
                    ))
                    .into_any_element(),
            }]
        }
    });
    let pane = pane.borrow().clone().unwrap();
    common::activate(cx, window);

    gpui_kit::VisualTestContext::from_window(window, cx).simulate_accessibility_activation();
    let baseline_id = on(cx, window, |window, cx| {
        pane.read(cx)
            .state
            .read(cx)
            .focus_handle(cx)
            .focus(window, cx);
        window.render_frame(cx);
        press(window, "down", cx);
        assert_single_status(&statuses_in_last_frame(window), Some("Alpha, 1 of 2"))
    });

    // Ordinary draws, including cache hits, must keep the same ID and text.
    for frame in 0..5 {
        let statuses = on(cx, window, |window, cx| {
            window.draw(cx).clear(cx);
            statuses_in_last_frame(window)
        });
        assert_eq!(
            assert_single_status(&statuses, Some("Alpha, 1 of 2")),
            baseline_id,
            "draw {frame} dropped or changed the Status node: {statuses:?}"
        );
    }

    // A subsequent refresh keeps the exact same Status node id without re-adding.
    let refreshed = on(cx, window, |window, cx| {
        window.render_frame(cx);
        statuses_in_last_frame(window)
    });
    assert_eq!(
        assert_single_status(&refreshed, Some("Alpha, 1 of 2")),
        baseline_id
    );

    on(cx, window, |window, cx| {
        press(window, "down", cx);
        assert_eq!(
            assert_single_status(&statuses_in_last_frame(window), Some("Beta, 2 of 2")),
            baseline_id
        );
        window.draw(cx).clear(cx);
        assert_eq!(
            assert_single_status(&statuses_in_last_frame(window), Some("Beta, 2 of 2")),
            baseline_id
        );
    });

    // Keep the entity alive and remove the view without forcing a refresh.
    mounted.set(false);
    let first_after_unmount = on(cx, window, |window, cx| {
        window.draw(cx).clear(cx);
        statuses_in_last_frame(window)
    });
    assert!(
        first_after_unmount.is_empty(),
        "first frame after unmounting view should drop Status: {first_after_unmount:?}"
    );
    assert!(announced_statuses(cx, window).is_empty());
}

#[gpui_kit::test]
fn live_status_probe_unmounted_picker_clears_on_first_frame(cx: &mut TestAppContext) {
    use std::cell::Cell;

    use common::{activate, announced_statuses, assert_single_status, statuses_in_last_frame};

    let state: Rc<RefCell<Option<Entity<ComboboxState>>>> = Rc::default();
    let mounted = Rc::new(Cell::new(true));
    let window = mount(cx, SMALL_WINDOW, {
        let (state, mounted) = (state.clone(), mounted.clone());
        move |window, cx| {
            let s = state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| ComboboxState::new(window, cx)))
                .clone();
            if mounted.get() {
                vec![
                    Combobox::new("unmount-probe", &s)
                        .options([ListboxOption::new("a", "Alpha")])
                        .accessibility_label("Unmount")
                        .into_any_element(),
                ]
            } else {
                Vec::new()
            }
        }
    });
    let state = state.borrow().clone().unwrap();
    activate(cx, window);

    on(cx, window, |window, cx| {
        state.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        press(window, "down", cx);
    });
    let baseline_id = assert_single_status(&announced_statuses(cx, window), Some("Alpha, 1 of 1"));

    // Unmount with ComboboxState still retained: the very first ordinary draw
    // must clear the status node without waiting for a second frame.
    mounted.set(false);
    let (first, second) = on(cx, window, |window, cx| {
        window.draw(cx).clear(cx);
        let first = statuses_in_last_frame(window);
        window.draw(cx).clear(cx);
        let second = statuses_in_last_frame(window);
        (first, second)
    });
    assert!(
        first.is_empty(),
        "first frame after unmount must not keep stale announcement: {first:?}"
    );
    assert!(second.is_empty(), "second frame after unmount: {second:?}");

    // Remounting with the retained state produces a silent status with the same node id.
    mounted.set(true);
    let remounted = announced_statuses(cx, window);
    assert_eq!(assert_single_status(&remounted, None), baseline_id);
}

#[gpui_kit::test]
fn live_status_probe_rootless_uncached_and_cached_no_stale_reannounce(cx: &mut TestAppContext) {
    use common::{activate, announced_statuses, assert_single_status, statuses_in_last_frame};
    use gpui_kit::{Context, Render, StyleRefinement};

    struct BareChild {
        state: Entity<ComboboxState>,
        _sub: gpui_kit::Subscription,
    }
    impl BareChild {
        fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
            let state = cx.new(|cx| ComboboxState::new(window, cx));
            let _sub = cx.observe(&state, |_, _, cx| cx.notify());
            Self { state, _sub }
        }
    }
    impl Render for BareChild {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl gpui_kit::IntoElement {
            Combobox::new("bare-combo", &self.state)
                .options([
                    ListboxOption::new("a", "Alpha"),
                    ListboxOption::new("b", "Beta"),
                ])
                .accessibility_label("Bare")
        }
    }

    struct BareHost {
        child: Entity<BareChild>,
        cached: bool,
    }
    impl Render for BareHost {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl gpui_kit::IntoElement {
            let item = if self.cached {
                self.child
                    .clone()
                    .cached(StyleRefinement::default().w(px(300.)).h(px(40.)))
                    .into_any_element()
            } else {
                self.child.clone().into_any_element()
            };
            div().size_full().p(px(20.)).child(item)
        }
    }

    // 1. Rootless uncached view: ordinary draws preserve the active status and navigation updates it.
    cx.update(fluent_components::init);
    let uncached_state: Rc<RefCell<Option<Entity<ComboboxState>>>> = Rc::default();
    let uncached_window: gpui_kit::AnyWindowHandle = cx
        .open_window(SMALL_WINDOW, {
            let slot = uncached_state.clone();
            move |window, cx| {
                let child = cx.new(|cx| BareChild::new(window, cx));
                *slot.borrow_mut() = Some(child.read(cx).state.clone());
                BareHost {
                    child,
                    cached: false,
                }
            }
        })
        .into();
    let uncached_state = uncached_state.borrow().clone().unwrap();
    on(cx, uncached_window, |window, cx| window.render_frame(cx));
    activate(cx, uncached_window);
    on(cx, uncached_window, |window, cx| {
        uncached_state.read(cx).focus_handle(cx).focus(window, cx);
        window.press("down", cx);
    });
    let uncached_id = assert_single_status(
        &announced_statuses(cx, uncached_window),
        Some("Alpha, 1 of 2"),
    );
    for _ in 0..4 {
        let statuses = on(cx, uncached_window, |window, cx| {
            window.draw(cx).clear(cx);
            statuses_in_last_frame(window)
        });
        assert_eq!(
            assert_single_status(&statuses, Some("Alpha, 1 of 2")),
            uncached_id
        );
    }
    on(cx, uncached_window, |window, cx| window.press("down", cx));
    assert_eq!(
        assert_single_status(
            &announced_statuses(cx, uncached_window),
            Some("Beta, 2 of 2")
        ),
        uncached_id
    );

    // 2. Rootless cached view: without Root, GPUI's reuse_prepaint skips a11y nodes on cache hits;
    // when the cached view rebuilds on a refresh without new navigation, the returning Status node
    // must stay silent instead of re-announcing stale text, while subsequent navigation announces.
    let cached_state: Rc<RefCell<Option<Entity<ComboboxState>>>> = Rc::default();
    let cached_window: gpui_kit::AnyWindowHandle = cx
        .open_window(SMALL_WINDOW, {
            let slot = cached_state.clone();
            move |window, cx| {
                let child = cx.new(|cx| BareChild::new(window, cx));
                *slot.borrow_mut() = Some(child.read(cx).state.clone());
                BareHost {
                    child,
                    cached: true,
                }
            }
        })
        .into();
    let cached_state = cached_state.borrow().clone().unwrap();
    gpui_kit::VisualTestContext::from_window(cached_window, cx).simulate_accessibility_activation();
    on(cx, cached_window, |window, cx| window.render_frame(cx));
    activate(cx, cached_window);
    let cached_id = assert_single_status(
        &on(cx, cached_window, |window, _| {
            statuses_in_last_frame(window)
        }),
        None,
    );
    on(cx, cached_window, |window, cx| {
        cached_state.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        let _ = window.dispatch_keystroke(gpui_kit::Keystroke::parse("down").unwrap(), cx);
        window.draw(cx).clear(cx);
    });
    assert_eq!(
        assert_single_status(
            &on(cx, cached_window, |window, _| statuses_in_last_frame(
                window
            )),
            Some("Alpha, 1 of 2")
        ),
        cached_id
    );
    for _ in 0..4 {
        on(cx, cached_window, |window, cx| window.draw(cx).clear(cx));
    }
    // Refresh brings the cached view back without a navigation change: must NOT re-announce stale "Alpha, 1 of 2".
    let after_refresh = on(cx, cached_window, |window, cx| {
        window.render_frame(cx);
        statuses_in_last_frame(window)
    });
    assert_eq!(assert_single_status(&after_refresh, None), cached_id);

    // Subsequent keyboard navigation announces the new option cleanly.
    on(cx, cached_window, |window, cx| {
        let _ = window.dispatch_keystroke(gpui_kit::Keystroke::parse("down").unwrap(), cx);
        window.draw(cx).clear(cx);
    });
    assert_eq!(
        assert_single_status(
            &on(cx, cached_window, |window, _| statuses_in_last_frame(
                window
            )),
            Some("Beta, 2 of 2")
        ),
        cached_id
    );
}

// A disabled field is drawn as its text alone. A hint that does not fit ends
// in an ellipsis instead of being cut in the middle of a letter.
#[gpui_kit::test]
fn a_disabled_fields_long_hint_ends_in_an_ellipsis(cx: &mut TestAppContext) {
    use gpui_kit::base::LayoutDirection;
    const LONG: &str = "Everything that can be chosen here, with a hint much longer than the field";
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        cx.update(|cx| direction.set_global(cx));
        let mounted = mount_combobox(cx, &[], |field| {
            field
                .placeholder(LONG)
                .disabled(true)
                .w(px(240.))
                .underline()
        });
        on(cx, mounted.window, |window, cx| {
            window.render_frame(cx);
            // The line under the text is as wide as the text that is painted.
            let lines = window.painted_underlines();
            assert_eq!(lines.len(), 1, "one line of text");
            let cut = px(lines[0].bounds.size.width.as_f32() / window.scale_factor());
            assert!(
                cut > px(120.) && cut < px(240.),
                "{direction:?}: {cut:?} of the hint is drawn"
            );
        });
    }
    cx.update(|cx| LayoutDirection::Ltr.set_global(cx));
}
