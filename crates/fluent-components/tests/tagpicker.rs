//! UI integration tests for [`fluent_components::TagPicker`].
//!
//! Base's `Combobox` gives the frame its role and expanded state, and Enter
//! and Escape; Base's editor is the text field; Base's `Select` is the
//! select-only button; and the tags are a `TagGroup`, which is Base's
//! `Toolbar` of Base buttons. The styled layer adds the list, filtering it by
//! what is typed, Up and Down while focus stays in the field, turning a
//! chosen option into a tag, and moving focus when a tag goes. These tests go
//! through the flows a user performs.

mod common;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use common::{
    SMALL_WINDOW, announced, assert_list_at_end, assert_list_at_start, assert_option_ring_is_whole,
    bounds_of, mount, on,
};
use fluent_assets::IconName;
use fluent_components::menu::part as menu_part;
use fluent_components::tagpicker::part;
use fluent_components::{
    Avatar, AvatarShape, Button, ContextMenu, FluentSize, InputAppearance, MenuItem, MenuList,
    Sizable as _, TagPicker, TagPickerOption, TagPickerOptionGroup, TagPickerSize, TagPickerState,
    change_control_size,
};
use gpui_kit::test::{TestEventExt as _, TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Entity, Focusable as _, InteractiveElement as _,
    IntoElement as _, MouseButton, ParentElement as _, Role, SharedString, Styled as _,
    TestAppContext, Window, div, px,
};

/// The picker's id, which its control is observed under.
const ID: &str = "people";

struct Mounted {
    window: AnyWindowHandle,
    state: Entity<TagPickerState>,
    /// What the picker has chosen: written by its `on_change`, and given
    /// back to it in the next frame.
    selected: Rc<RefCell<Vec<SharedString>>>,
}

/// Mounts a picker of four people under one label, the last disabled,
/// configured by `configure`, with `selected` chosen.
fn mount_picker(
    cx: &mut TestAppContext,
    selected: &[&str],
    configure: impl Fn(TagPicker) -> TagPicker + 'static,
) -> Mounted {
    let state: Rc<RefCell<Option<Entity<TagPickerState>>>> = Rc::default();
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
                .get_or_insert_with(|| cx.new(|cx| TagPickerState::new(window, cx)))
                .clone();
            let write = chosen.clone();
            vec![
                configure(
                    TagPicker::new(ID, &entity)
                        .group(TagPickerOptionGroup::new("Team").options([
                            TagPickerOption::new("alex", "Alex Morgan").icon(IconName::Person),
                            TagPickerOption::new("sam", "Sam Patel"),
                            TagPickerOption::new("robin", "Robin Green"),
                            TagPickerOption::new("casey", "Casey Lee").disabled(true),
                        ]))
                        .selected_values(chosen.borrow().clone())
                        .placeholder("Add people")
                        .accessibility_label("People")
                        .tags_label("Selected people")
                        .on_change(move |values, _, _| *write.borrow_mut() = values.to_vec()),
                )
                .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| window.render_frame(cx));
    let state = state.borrow().clone().expect("the picker has rendered");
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

/// Whether focus is in the text field, or on the select-only button.
fn field_focused(mounted: &Mounted, window: &Window, cx: &App) -> bool {
    mounted.state.read(cx).focus_handle(cx).is_focused(window)
}

/// Puts focus in the text field, or on the select-only button, and draws
/// the frame after it.
fn focus_field(mounted: &Mounted, window: &mut Window, cx: &mut App) {
    let focus = mounted.state.read(cx).focus_handle(cx);
    focus.focus(window, cx);
    window.render_frame(cx);
}

fn tag_focused(window: &Window, value: &str) -> bool {
    window.find(part::tag(value)).focused() == Some(true)
}

/// The values of the tags shown, in order.
fn shown_tags(window: &Window) -> Vec<&'static str> {
    ["alex", "sam", "robin", "casey"]
        .into_iter()
        .filter(|value| window.try_find(part::tag(value)).is_some())
        .collect()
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
/// has reported the change: the report reaches the picker once the update
/// that typed is done.
fn type_text(cx: &mut TestAppContext, mounted: &Mounted, text: &str) {
    on(cx, mounted.window, |window, cx| window.input(text, cx));
    cx.run_until_parked();
    on(cx, mounted.window, |window, cx| window.render_frame(cx));
}

// -- Tags -------------------------------------------------------------------------

#[gpui_kit::test]
fn the_chosen_options_are_tags_in_the_order_given(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, &["sam", "alex"], |picker| picker);

    on(cx, mounted.window, |window, _| {
        assert_eq!(shown_tags(window), ["alex", "sam"]);
        let sam = window.find(part::tag("sam")).bounds();
        let alex = window.find(part::tag("alex")).bounds();
        assert!(sam.origin.x < alex.origin.x, "the tags stand as chosen");
        // The tags come first, and the field takes what they leave.
        let field = window.find(part::INPUT).bounds();
        assert!(field.origin.x > alex.origin.x + alex.size.width);
        let _ = &mounted;
    });
}

#[gpui_kit::test]
fn a_picker_with_nothing_chosen_has_no_group_of_tags(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, &[], |picker| picker);

    on(cx, mounted.window, |window, _| {
        assert!(window.try_find(part::GROUP).is_none());
        assert!(window.find_all_by_role(Role::Toolbar).is_empty());
        let _ = &mounted;
    });
}

#[gpui_kit::test]
fn clicking_a_tag_removes_it(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, &["alex", "sam", "robin"], |picker| picker);

    on(cx, mounted.window, |window, cx| {
        window.click(part::tag("sam"), cx);
        window.render_frame(cx);
        assert_eq!(selected(&mounted), ["alex", "robin"]);
        assert_eq!(shown_tags(window), ["alex", "robin"]);
        // A press on a tag is not a press on the field: the list stays shut.
        assert!(!is_open(&mounted, cx));
    });
}

#[gpui_kit::test]
fn delete_removes_the_focused_tag_and_focus_moves_to_its_neighbour(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, &["alex", "sam", "robin"], |picker| picker);

    on(cx, mounted.window, |window, cx| {
        // Tab reaches the first tag before the field.
        press(window, "tab", cx);
        assert!(tag_focused(window, "alex"));
        press(window, "delete", cx);
        assert_eq!(selected(&mounted), ["sam", "robin"]);
        // The tag after the one removed takes its place and its focus.
        assert!(tag_focused(window, "sam"));

        // From the last tag focus goes to the one before.
        press(window, "right", cx);
        assert!(tag_focused(window, "robin"));
        press(window, "backspace", cx);
        assert_eq!(selected(&mounted), ["sam"]);
        assert!(tag_focused(window, "sam"));

        // With no tag left it goes to the field.
        press(window, "delete", cx);
        assert!(selected(&mounted).is_empty());
        assert!(field_focused(&mounted, window, cx));
    });
}

#[gpui_kit::test]
fn backspace_in_an_empty_field_goes_to_the_last_tag_and_then_removes_it(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, &["alex", "sam"], |picker| picker);

    on(cx, mounted.window, |window, cx| {
        focus_field(&mounted, window, cx);
        press(window, "backspace", cx);
        assert!(tag_focused(window, "sam"));
        assert_eq!(selected(&mounted), ["alex", "sam"]);
        press(window, "backspace", cx);
        assert_eq!(selected(&mounted), ["alex"]);
        assert!(tag_focused(window, "alex"));
    });
}

#[gpui_kit::test]
fn backspace_in_a_field_with_text_deletes_text(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, &["alex"], |picker| picker);

    on(cx, mounted.window, |window, cx| {
        focus_field(&mounted, window, cx)
    });
    type_text(cx, &mounted, "sa");
    on(cx, mounted.window, |window, cx| {
        press(window, "backspace", cx);
        assert_eq!(field_text(&mounted, cx), "s");
        assert!(field_focused(&mounted, window, cx));
        assert_eq!(selected(&mounted), ["alex"]);
    });
}

// -- Typing -----------------------------------------------------------------------

#[gpui_kit::test]
fn typing_opens_the_list_filtered_to_what_was_typed(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, &[], |picker| picker);

    on(cx, mounted.window, |window, cx| {
        press(window, "tab", cx);
        assert!(field_focused(&mounted, window, cx));
        // Focus alone opens nothing.
        assert!(!is_open(&mounted, cx));
    });
    type_text(cx, &mounted, "R");
    on(cx, mounted.window, |window, cx| {
        assert!(is_open(&mounted, cx));
        // Any part of the text, whatever its case.
        assert_eq!(shown_options(window), ["Alex Morgan", "Robin Green"]);
        assert_eq!(active(&mounted, cx).as_deref(), Some("alex"));
        assert_eq!(
            mounted.state.read(cx).query().map(|q| q.as_ref()),
            Some("R")
        );
    });
    type_text(cx, &mounted, "o");
    on(cx, mounted.window, |window, cx| {
        assert_eq!(shown_options(window), ["Robin Green"]);
        assert!(field_focused(&mounted, window, cx));
    });
}

#[gpui_kit::test]
fn a_query_nothing_matches_shows_no_list(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, &[], |picker| picker);

    on(cx, mounted.window, |window, cx| press(window, "tab", cx));
    type_text(cx, &mounted, "zz");
    on(cx, mounted.window, |window, cx| {
        assert!(is_open(&mounted, cx));
        assert!(window.try_find(part::LISTBOX).is_none());
    });
}

#[gpui_kit::test]
fn enter_adds_the_active_option_and_leaves_the_list_open_for_the_next(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, &["alex"], |picker| picker);

    on(cx, mounted.window, |window, cx| {
        focus_field(&mounted, window, cx)
    });
    type_text(cx, &mounted, "rob");
    on(cx, mounted.window, |window, cx| {
        press(window, "enter", cx);
        assert_eq!(selected(&mounted), ["alex", "robin"]);
        assert!(is_open(&mounted, cx));
        window.render_frame(cx);
        assert_eq!(shown_tags(window), ["alex", "robin"]);
        // The query is done with: the field is empty and every option back.
        assert_eq!(field_text(&mounted, cx), "");
        assert_eq!(shown_options(window).len(), 4);
        assert!(field_focused(&mounted, window, cx));
    });
}

#[gpui_kit::test]
fn choosing_a_chosen_option_takes_its_tag_away(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, &["alex", "sam"], |picker| picker);

    on(cx, mounted.window, |window, cx| {
        window.click(part::INPUT, cx);
        window.render_frame(cx);
        assert!(is_open(&mounted, cx));
        assert!(field_focused(&mounted, window, cx));
        window.click("alex", cx);
        window.render_frame(cx);
        assert_eq!(selected(&mounted), ["sam"]);
        assert_eq!(shown_tags(window), ["sam"]);
        window.click("robin", cx);
        window.render_frame(cx);
        assert_eq!(selected(&mounted), ["sam", "robin"]);
    });
}

#[gpui_kit::test]
fn a_disabled_option_is_not_chosen(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, &[], |picker| picker);

    on(cx, mounted.window, |window, cx| press(window, "tab", cx));
    type_text(cx, &mounted, "case");
    on(cx, mounted.window, |window, cx| {
        assert_eq!(active(&mounted, cx).as_deref(), Some("casey"));
        press(window, "enter", cx);
        assert!(selected(&mounted).is_empty());
        window.click("casey", cx);
        window.render_frame(cx);
        assert!(selected(&mounted).is_empty());
    });
}

#[gpui_kit::test]
fn escape_closes_the_list_and_drops_what_was_typed(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, &["alex"], |picker| picker);

    on(cx, mounted.window, |window, cx| {
        focus_field(&mounted, window, cx)
    });
    type_text(cx, &mounted, "sa");
    on(cx, mounted.window, |window, cx| {
        assert!(is_open(&mounted, cx));
        press(window, "escape", cx);
        assert!(!is_open(&mounted, cx));
        window.render_frame(cx);
        assert_eq!(field_text(&mounted, cx), "");
        assert_eq!(selected(&mounted), ["alex"]);
        assert!(field_focused(&mounted, window, cx));
    });
}

// -- Arrows -----------------------------------------------------------------------

#[gpui_kit::test]
fn down_opens_the_list_and_arrows_walk_it_to_either_end(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, &[], |picker| picker);

    on(cx, mounted.window, |window, cx| {
        press(window, "tab", cx);
        press(window, "down", cx);
        assert!(is_open(&mounted, cx));
        assert_eq!(active(&mounted, cx).as_deref(), Some("alex"));
        assert_eq!(shown_options(window).len(), 4);
        press(window, "up", cx);
        assert_eq!(active(&mounted, cx).as_deref(), Some("alex"));
        for _ in 0..5 {
            press(window, "down", cx);
        }
        assert_eq!(active(&mounted, cx).as_deref(), Some("casey"));
        press(window, "up", cx);
        press(window, "enter", cx);
        assert_eq!(selected(&mounted), ["robin"]);
        // Focus never left the field.
        assert!(field_focused(&mounted, window, cx));
    });
}

// -- Pointer ----------------------------------------------------------------------

#[gpui_kit::test]
fn the_chevron_toggles_the_list_and_focuses_the_field(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, &[], |picker| picker);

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
fn the_list_hangs_below_the_control_and_is_as_wide(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, &["alex"], |picker| picker.w(px(300.)));

    on(cx, mounted.window, |window, cx| {
        window.click(part::EXPAND_ICON, cx);
        window.render_frame(cx);
        let trigger = window.find(part::TRIGGER).bounds();
        let list = window.find(part::LISTBOX).bounds();
        assert_eq!(trigger.size.width, px(300.));
        assert_eq!(list.size.width, trigger.size.width);
        assert_eq!(list.origin.x, trigger.origin.x);
        assert_eq!(list.origin.y, trigger.bottom() + px(2.));
        let _ = &mounted;
    });
}

// -- The select-only button -------------------------------------------------------

#[gpui_kit::test]
fn a_scrolled_list_keeps_its_padding_at_the_ends_and_the_ring_whole(cx: &mut TestAppContext) {
    for select_only in [false, true] {
        let context = &format!("select only: {select_only}");
        // After the group of four, "Team", with its label.
        let mounted = mount_picker(cx, &[], move |picker| {
            picker.select_only(select_only).options(
                (0..30).map(|at| TagPickerOption::new(format!("p{at}"), format!("Person {at}"))),
            )
        });

        on(cx, mounted.window, |window, cx| {
            press(window, "tab", cx);
            press(window, "down", cx);
            assert_list_at_start(window, part::LISTBOX, part::OPTION_GROUP, context, cx);
            for (key, last) in [("down", "p29"), ("up", "alex")] {
                while active(&mounted, cx).as_deref() != Some(last) {
                    press(window, key, cx);
                    let on = active(&mounted, cx).expect("an option is active");
                    assert_option_ring_is_whole(window, part::LISTBOX, &on, context, cx);
                }
                if last == "p29" {
                    assert_list_at_end(window, part::LISTBOX, last, context, cx);
                } else {
                    assert_list_at_start(window, part::LISTBOX, part::OPTION_GROUP, context, cx);
                }
            }
            if select_only {
                press(window, "end", cx);
                assert_list_at_end(window, part::LISTBOX, "p29", context, cx);
                press(window, "home", cx);
                assert_list_at_start(window, part::LISTBOX, part::OPTION_GROUP, context, cx);
            }
        });
    }
}

#[gpui_kit::test]
fn moving_up_to_a_groups_first_option_shows_the_groups_label(cx: &mut TestAppContext) {
    // After the group of four, "Team".
    let mounted = mount_picker(cx, &[], |picker| {
        picker.group(TagPickerOptionGroup::new("Guests").options(
            (0..30).map(|at| TagPickerOption::new(format!("g{at}"), format!("Guest {at}"))),
        ))
    });

    on(cx, mounted.window, |window, cx| {
        press(window, "tab", cx);
        press(window, "down", cx);
        while active(&mounted, cx).as_deref() != Some("g29") {
            press(window, "down", cx);
        }
        while active(&mounted, cx).as_deref() != Some("g0") {
            press(window, "up", cx);
        }
        let group = bounds_of(window, format!("{}-1", part::OPTION_GROUP));
        let list = bounds_of(window, part::LISTBOX);
        assert!(group.top() >= list.top(), "{group:?} in {list:?}");
        assert_option_ring_is_whole(window, part::LISTBOX, "g0", "", cx);
    });
}

#[gpui_kit::test]
fn typing_after_scrolling_to_the_end_returns_to_the_first_match(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, &[], |picker| {
        picker.options(
            (0..30).map(|at| TagPickerOption::new(format!("p{at}"), format!("Person {at}"))),
        )
    });

    on(cx, mounted.window, |window, cx| {
        press(window, "tab", cx);
        press(window, "down", cx);
        while active(&mounted, cx).as_deref() != Some("p29") {
            press(window, "down", cx);
        }
        assert_list_at_end(window, part::LISTBOX, "p29", "at the end", cx);
    });
    type_text(cx, &mounted, "person");
    on(cx, mounted.window, |window, cx| {
        assert_eq!(active(&mounted, cx).as_deref(), Some("p0"));
        assert_list_at_start(window, part::LISTBOX, "p0", "filtered", cx);
        assert_option_ring_is_whole(window, part::LISTBOX, "p0", "filtered", cx);
    });
}

#[gpui_kit::test]
fn a_select_only_picker_is_a_button_that_opens_and_walks_the_list(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, &[], |picker| picker.select_only(true));

    on(cx, mounted.window, |window, cx| {
        // No text field: the button is where focus goes.
        assert!(window.find_all_by_role(Role::EditableComboBox).is_empty());
        assert_eq!(window.find(ID).role(), Some(Role::ComboBox));
        assert!(window.try_find(part::INPUT).is_none());
        assert!(window.try_find(part::BUTTON).is_some());
        press(window, "tab", cx);
        assert!(field_focused(&mounted, window, cx));

        press(window, "down", cx);
        assert!(is_open(&mounted, cx));
        assert_eq!(active(&mounted, cx).as_deref(), Some("alex"));
        press(window, "down", cx);
        assert_eq!(active(&mounted, cx).as_deref(), Some("sam"));
        // A letter goes to the next option that starts with it.
        press(window, "r", cx);
        assert_eq!(active(&mounted, cx).as_deref(), Some("robin"));
        press(window, "enter", cx);
        assert_eq!(selected(&mounted), ["robin"]);
        assert_eq!(shown_tags(window), ["robin"]);
        assert!(field_focused(&mounted, window, cx));
    });
}

#[gpui_kit::test]
fn a_press_on_the_button_toggles_the_list(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, &[], |picker| picker.select_only(true));

    on(cx, mounted.window, |window, cx| {
        window.click(part::BUTTON, cx);
        window.render_frame(cx);
        assert!(is_open(&mounted, cx));
        assert!(field_focused(&mounted, window, cx));
        window.click("sam", cx);
        window.render_frame(cx);
        assert_eq!(selected(&mounted), ["sam"]);
        press(window, "escape", cx);
        assert!(!is_open(&mounted, cx));
    });
}

// -- Disabled and read-only -------------------------------------------------------

#[gpui_kit::test]
fn a_disabled_picker_takes_no_focus_and_says_what_it_holds(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, &["alex", "sam"], |picker| picker.disabled(true));

    on(cx, mounted.window, |window, cx| {
        press(window, "tab", cx);
        assert!(!field_focused(&mounted, window, cx));
        assert!(!tag_focused(window, "alex"));
        press(window, "down", cx);
        assert!(!is_open(&mounted, cx));
        window.click(part::tag("alex"), cx);
        window.click(part::EXPAND_ICON, cx);
        window.render_frame(cx);
        assert_eq!(selected(&mounted), ["alex", "sam"]);
        assert!(!is_open(&mounted, cx));

        // The field is out of the tree, so the control is the combobox.
        assert!(window.find_all_by_role(Role::EditableComboBox).is_empty());
        let boxes = window.find_all_by_role(Role::ComboBox);
        assert_eq!(boxes.len(), 1);
        let control = window.find(ID);
        assert_eq!(control.role(), Some(Role::ComboBox));
        assert_eq!(control.disabled(), Some(true));
        assert_eq!(control.label(), Some("People"));
        assert_eq!(control.value(), Some("Alex Morgan, Sam Patel"));
    });
}

#[gpui_kit::test]
fn a_read_only_picker_takes_no_typing_and_keeps_its_tags_removable(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, &["alex", "sam"], |picker| picker.read_only(true));

    on(cx, mounted.window, |window, cx| {
        assert!(window.find_all_by_role(Role::EditableComboBox).is_empty());
        let named: Vec<_> = window
            .find_all_by_role(Role::ComboBox)
            .into_iter()
            .filter(|element| element.label() == Some("People"))
            .collect();
        assert_eq!(named.len(), 2);
        assert!(named.iter().all(|node| node.expanded() == Some(false)));
        focus_field(&mounted, window, cx);
        assert!(field_focused(&mounted, window, cx));
    });
    type_text(cx, &mounted, "ro");
    on(cx, mounted.window, |window, cx| {
        assert_eq!(field_text(&mounted, cx), "");
        assert!(!is_open(&mounted, cx));
        // Read-only is the field's alone, as Fluent's `readOnly` is.
        window.click(part::tag("alex"), cx);
        window.render_frame(cx);
        assert_eq!(selected(&mounted), ["sam"]);
    });

    let nodes = announced(cx, mounted.window);
    let frame = common::announced_node(&nodes, ID);
    assert_eq!(frame["role"], "ComboBox");
    assert_eq!(frame["label"], "People");
    assert_eq!(frame["value"], "Sam Patel");
    let actions = frame["on_action"]
        .as_array()
        .expect("read-only TagPicker frame exposes accessibility actions");
    assert!(actions.iter().any(|a| a == "Expand"), "{frame}");
    assert!(actions.iter().any(|a| a == "Collapse"), "{frame}");
}

// -- Accessibility ----------------------------------------------------------------

#[gpui_kit::test]
fn the_editable_combobox_reports_its_value_and_popup_state(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, &[], common::unchanged);
    let check = |cx: &mut TestAppContext, value, expanded| {
        let nodes = announced(cx, mounted.window);
        common::assert_combobox_editor(&nodes, "People", "Add people", value, expanded);
    };
    check(cx, "", false);
    on(cx, mounted.window, |window, cx| press(window, "tab", cx));
    type_text(cx, &mounted, "sa");
    check(cx, "sa", true);
    on(cx, mounted.window, |window, cx| {
        assert!(field_focused(&mounted, window, cx));
        assert_eq!(window.find("sam").selected(), Some(false));
        press(window, "escape", cx);
    });
    check(cx, "", false);
}

#[gpui_kit::test]
fn the_focused_editor_announces_whether_the_list_is_expanded(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, &[], |picker| picker);

    on(cx, mounted.window, |window, cx| {
        press(window, "tab", cx);
        assert!(field_focused(&mounted, window, cx));

        let expanded = |window: &Window| {
            let editors = window.find_all_by_role(Role::EditableComboBox);
            assert_eq!(editors.len(), 1);
            assert_eq!(editors[0].label(), Some("People"));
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
fn the_tags_are_a_named_toolbar_of_buttons(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, &["alex", "sam"], |picker| picker);

    on(cx, mounted.window, |window, _| {
        let toolbars = window.find_all_by_role(Role::Toolbar);
        assert_eq!(toolbars.len(), 1);
        assert_eq!(toolbars[0].label(), Some("Selected people"));
        let alex = window.find(part::tag("alex"));
        assert_eq!(alex.role(), Some(Role::Button));
        // Named by the option's text, and described by what pressing it does.
        assert_eq!(alex.label(), Some("Alex Morgan"));
        assert_eq!(alex.description(), Some("Remove Alex Morgan"));
        let _ = &mounted;
    });
}

#[gpui_kit::test]
fn the_list_is_named_and_its_options_say_which_are_chosen(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, &["sam"], |picker| picker);

    on(cx, mounted.window, |window, cx| {
        window.click(part::EXPAND_ICON, cx);
        window.render_frame(cx);
        let lists = window.find_all_by_role(Role::ListBox);
        assert_eq!(lists.len(), 1);
        assert_eq!(lists[0].label(), Some("People"));
        let groups = window.find_all_by_role(Role::Group);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].label(), Some("Team"));

        let options = window.find_all_by_role(Role::ListBoxOption);
        assert_eq!(options.len(), 4);
        assert_eq!(window.find("sam").selected(), Some(true));
        assert_eq!(window.find("alex").selected(), Some(false));
        assert_eq!(window.find("casey").disabled(), Some(true));
        // Only an option given a glyph has one.
        assert_eq!(window.find_all(part::MEDIA).len(), 1);
        let _ = &mounted;
    });
}

// -- Size -------------------------------------------------------------------------

#[gpui_kit::test]
fn a_picker_is_as_tall_as_the_reference_measured(cx: &mut TestAppContext) {
    // `tagpicker/outline/<size>/empty/valid/rest` in
    // `reference/manifests/tagpicker.json`: 34, 42 and 46px with the frame's
    // strokes, and the underlined one a pixel less for having no top stroke.
    for (size, appearance, height) in [
        (TagPickerSize::Medium, InputAppearance::Outline, 34.),
        (TagPickerSize::Large, InputAppearance::Outline, 42.),
        (TagPickerSize::ExtraLarge, InputAppearance::Outline, 46.),
        (TagPickerSize::Medium, InputAppearance::Underline, 33.),
    ] {
        let mounted = mount_picker(cx, &[], move |picker| {
            picker
                .with_tag_picker_size(size)
                .with_appearance(appearance)
        });
        on(cx, mounted.window, |window, _| {
            let control = window.find(part::TRIGGER).bounds();
            assert_eq!(control.size.height, px(height), "{size:?} {appearance:?}");
            // Unsized, it is as wide as Fluent's least field.
            assert_eq!(control.size.width, px(250.));
        });
    }
}

#[gpui_kit::test]
fn small_pickers_fit_the_control_row_with_tags_and_an_action(cx: &mut TestAppContext) {
    for select_only in [false, true] {
        let clicks = Rc::new(Cell::new(0));
        let mounted = mount_picker(cx, &["alex"], {
            let clicks = clicks.clone();
            move |picker| with_action(picker.select_only(select_only), clicks.clone())
        });
        cx.update(|cx| change_control_size(FluentSize::Small, cx));
        on(cx, mounted.window, |window, cx| {
            // The secondary action reports its new width on the first frame.
            window.render_frame(cx);
            window.render_frame(cx);
            let trigger = window.find(part::TRIGGER).bounds();
            let tag = window.find(part::tag("alex")).bounds();
            let field = window
                .find(if select_only {
                    part::BUTTON
                } else {
                    part::INPUT
                })
                .bounds();
            let clear = window.find("clear").bounds();
            assert_eq!(trigger.size.height, px(24.));
            assert_eq!(tag.size.height, px(20.));
            assert_eq!(tag.center().y, trigger.center().y);
            assert_eq!(clear.size.height, trigger.size.height);
            assert!(tag.right() <= field.left() && field.right() <= clear.left());
            window.click("clear", cx);
            window.render_frame(cx);
            assert_eq!(clicks.get(), 1);
            assert!(!is_open(&mounted, cx));
            window.click(part::EXPAND_ICON, cx);
            window.render_frame(cx);
            assert_eq!(window.find(part::GROUP_LABEL).bounds().size.height, px(24.));
            assert_eq!(window.find("alex").bounds().size.height, px(24.));
            assert_eq!(window.find("sam").bounds().size.height, px(24.));
            window.click("sam", cx);
            window.render_frame(cx);
            assert_eq!(selected(&mounted), ["alex", "sam"]);
        });
        cx.update(|cx| change_control_size(FluentSize::Medium, cx));
    }
}

#[gpui_kit::test]
fn small_picker_includes_strokes_in_its_height(cx: &mut TestAppContext) {
    for appearance in [
        InputAppearance::Outline,
        InputAppearance::Underline,
        InputAppearance::FilledDarker,
        InputAppearance::FilledLighter,
    ] {
        let mounted = mount_picker(cx, &[], move |picker| {
            picker.small().with_appearance(appearance)
        });
        on(cx, mounted.window, |window, _| {
            assert_eq!(window.find(part::TRIGGER).bounds().size.height, px(24.));
        });
    }
}

#[gpui_kit::test]
fn tags_that_do_not_fit_one_line_take_another_and_the_control_grows(cx: &mut TestAppContext) {
    for (size, one_line) in [
        (TagPickerSize::Small, px(24.)),
        (TagPickerSize::Medium, px(34.)),
    ] {
        let mounted = mount_picker(cx, &["alex", "sam", "robin"], move |picker| {
            picker
                .with_tag_picker_size(size)
                .with_min_width(px(200.))
                .w(px(200.))
        });

        on(cx, mounted.window, |window, _| {
            let control = window.find(part::TRIGGER).bounds();
            assert_eq!(control.size.width, px(200.));
            let first = window.find(part::tag("alex")).bounds();
            let last = window.find(part::tag("robin")).bounds();
            assert!(last.origin.y > first.origin.y, "the last tag wrapped");
            assert!(control.size.height > one_line);
            // Every tag stays inside the control.
            assert!(last.origin.x + last.size.width <= control.origin.x + control.size.width);
            assert!(last.bottom() <= control.bottom());
            let _ = &mounted;
        });
    }
}

// -- Media and a second line -----------------------------------------------------

/// An option of a person with an avatar and a second line, observed as
/// `mira`, its avatar as `mira-avatar`.
fn mira() -> TagPickerOption {
    TagPickerOption::new("mira", "Mira Castell")
        .media(|| {
            Avatar::new("mira-avatar")
                .name("Mira Castell")
                .with_shape(AvatarShape::Square)
        })
        .secondary_text("Full time")
}

#[gpui_kit::test]
fn an_option_with_media_shows_its_avatar_in_the_list_and_on_its_tag(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, &["mira"], |picker| picker.option(mira()));

    on(cx, mounted.window, |window, cx| {
        // The tag sizes its avatar to itself: 16px on a medium picker's
        // extra small tag, square in its rounded shape.
        let tagged = window
            .within(part::tag("mira"))
            .find("mira-avatar")
            .bounds();
        assert_eq!(tagged.size.width, px(16.));
        assert_eq!(tagged.size.height, px(16.));

        window.click(part::EXPAND_ICON, cx);
        window.render_frame(cx);
        // In the list it is as it was made: 32px, the avatar's default.
        let listed = window.within("mira").find("mira-avatar").bounds();
        assert_eq!(listed.size.width, px(32.));
        // Only the options given media have it, and Alex keeps his glyph.
        assert_eq!(window.within("alex").find_all(part::MEDIA).len(), 1);
        assert_eq!(window.within("mira").find_all(part::MEDIA).len(), 1);
        // In the list, two; the tag's slot has the same id.
        assert_eq!(window.within(part::LISTBOX).find_all(part::MEDIA).len(), 2);
        let _ = &mounted;
    });
}

#[gpui_kit::test]
fn an_option_with_a_second_line_is_read_by_both_and_its_tag_by_its_text(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, &["mira"], |picker| picker.option(mira()));

    on(cx, mounted.window, |window, cx| {
        assert_eq!(window.find(part::tag("mira")).label(), Some("Mira Castell"));
        window.click(part::EXPAND_ICON, cx);
        window.render_frame(cx);
        let option = window.find("mira");
        assert_eq!(option.role(), Some(Role::ListBoxOption));
        assert_eq!(option.label(), Some("Mira Castell, Full time"));
        assert_eq!(option.selected(), Some(true));
        // The second line is under the text, and the avatar centred across
        // both: the option is taller than one with a line alone.
        let line = window.within("mira").find(part::SECONDARY_TEXT).bounds();
        let avatar = window.within("mira").find("mira-avatar").bounds();
        let row = window.find("mira").bounds();
        let plain = window.find("sam").bounds();
        assert!(line.origin.x > avatar.origin.x + avatar.size.width);
        assert!(row.size.height > plain.size.height);
        assert_eq!(
            avatar.origin.y - row.origin.y,
            row.bottom() - avatar.bottom(),
            "the avatar is centred in the option"
        );
        // Only the option given one has a second line.
        assert_eq!(window.find_all(part::SECONDARY_TEXT).len(), 1);
        let _ = &mounted;
    });
}

#[gpui_kit::test]
fn a_second_line_without_media_stands_under_the_text(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, &[], |picker| {
        picker.option(TagPickerOption::new("ola", "Ola Berg").secondary_text("Part time"))
    });

    on(cx, mounted.window, |window, cx| {
        window.click(part::EXPAND_ICON, cx);
        window.render_frame(cx);
        let row = window.find("ola").bounds();
        let line = window.within("ola").find(part::SECONDARY_TEXT).bounds();
        // At the start of the option's content, as its text is.
        let sam = window.find("sam").bounds();
        assert_eq!(line.origin.x - row.origin.x, px(8.));
        assert!(line.origin.y > row.origin.y + px(20.));
        assert!(row.size.height > sam.size.height);
        let _ = &mounted;
    });
}

// -- The secondary action -----------------------------------------------------------

/// A picker with a secondary action that counts its clicks.
fn with_action(picker: TagPicker, clicks: Rc<Cell<usize>>) -> TagPicker {
    picker.w(px(400.)).secondary_action(
        Button::new("clear")
            .label("Clear all")
            .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
    )
}

#[gpui_kit::test]
fn the_secondary_action_stands_beside_the_chevron_and_the_field_keeps_clear(
    cx: &mut TestAppContext,
) {
    let clicks = Rc::new(Cell::new(0));
    let plain = mount_picker(cx, &["alex"], |picker| picker.w(px(400.)));
    let plain_field = on(cx, plain.window, |window, _| {
        window.find(part::INPUT).bounds()
    });
    let mounted = mount_picker(cx, &["alex"], {
        let clicks = clicks.clone();
        move |picker| with_action(picker, clicks.clone())
    });

    on(cx, mounted.window, |window, cx| {
        // The width it was measured at in the first frame is kept clear in
        // the next.
        window.render_frame(cx);
        let action = window.find(part::SECONDARY_ACTION).bounds();
        let chevron = window.find(part::EXPAND_ICON).bounds();
        let field = window.find(part::INPUT).bounds();
        let control = window.find(part::TRIGGER).bounds();
        assert!(action.right() <= chevron.origin.x);
        assert_eq!(field.right(), action.origin.x);
        assert!(field.size.width < plain_field.size.width);
        // As tall as the frame's content: the control less its two strokes.
        assert_eq!(action.size.height, control.size.height - px(2.));
    });
}

#[gpui_kit::test]
fn the_secondary_action_is_a_tab_stop_after_the_field(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let mounted = mount_picker(cx, &[], {
        let clicks = clicks.clone();
        move |picker| with_action(picker, clicks.clone())
    });

    on(cx, mounted.window, |window, cx| {
        focus_field(&mounted, window, cx);
        press(window, "tab", cx);
        assert!(!field_focused(&mounted, window, cx));
        assert_eq!(window.find("clear").focused(), Some(true));
        press(window, "enter", cx);
        assert_eq!(clicks.get(), 1);
        press(window, "shift-tab", cx);
        assert!(field_focused(&mounted, window, cx));
    });
}

#[gpui_kit::test]
fn a_press_on_the_secondary_action_is_its_own(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let mounted = mount_picker(cx, &["alex"], {
        let clicks = clicks.clone();
        move |picker| with_action(picker, clicks.clone())
    });

    on(cx, mounted.window, |window, cx| {
        window.click("clear", cx);
        window.render_frame(cx);
        assert_eq!(clicks.get(), 1);
        // Not a press on the field: the list stays shut.
        assert!(!is_open(&mounted, cx));
    });
}

// -- Builders ---------------------------------------------------------------------

#[gpui_kit::test]
fn builders_set_what_the_readers_report(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, &[], |picker| picker);

    let picker = TagPicker::new("picker", &mounted.state);
    assert_eq!(picker.tag_picker_size(), None);
    assert_eq!(picker.appearance(), InputAppearance::Outline);
    assert!(!picker.is_select_only());
    assert!(!picker.is_invalid());
    assert!(!picker.is_disabled());
    assert!(!picker.is_read_only());
    assert!(picker.selection().is_empty());

    let picker = picker
        .with_tag_picker_size(TagPickerSize::ExtraLarge)
        .with_appearance(InputAppearance::FilledDarker)
        .select_only(true)
        .invalid(true)
        .disabled(true)
        .read_only(true)
        .selected_values(["alex", "sam"]);
    assert_eq!(picker.tag_picker_size(), Some(TagPickerSize::ExtraLarge));
    assert_eq!(picker.appearance(), InputAppearance::FilledDarker);
    assert!(picker.is_select_only());
    assert!(picker.is_invalid());
    assert!(picker.is_disabled());
    assert!(picker.is_read_only());
    assert_eq!(picker.selection(), ["alex", "sam"]);

    assert!(!picker.has_secondary_action());
    let picker = picker.secondary_action(Button::new("clear").label("Clear all"));
    assert!(picker.has_secondary_action());

    let option = TagPickerOption::new("alex", "Alex Morgan")
        .icon(IconName::Person)
        .disabled(true);
    assert_eq!(option.value().as_ref(), "alex");
    assert_eq!(option.text().as_ref(), "Alex Morgan");
    assert!(option.is_disabled());
    assert!(!option.has_media());
    assert_eq!(option.secondary(), None);
    let option = option
        .media(|| Avatar::new("alex-avatar").name("Alex Morgan"))
        .secondary_text("Full time");
    assert!(option.has_media());
    assert_eq!(option.secondary().map(|s| s.as_ref()), Some("Full time"));
    // A copy is the same option; another made the same way is not, since
    // its avatar is made by another function.
    assert_eq!(option.clone(), option);
    let group = TagPickerOptionGroup::new("Team").option(option);
    assert_eq!(group.label().as_ref(), "Team");
}

#[gpui_kit::test]
fn outside_primary_and_middle_presses_are_consumed_while_secondary_passes_through_and_trigger_toggles(
    cx: &mut TestAppContext,
) {
    let state: Rc<RefCell<Option<Entity<TagPickerState>>>> = Rc::default();
    let clicks = Rc::new(Cell::new(0));
    let middle = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let (state, clicks, middle) = (state.clone(), clicks.clone(), middle.clone());
        move |window, cx| {
            let entity = state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| TagPickerState::new(window, cx)))
                .clone();
            let (clicks, middle) = (clicks.clone(), middle.clone());
            vec![
                TagPicker::new(ID, &entity)
                    .group(TagPickerOptionGroup::new("Team").options([
                        TagPickerOption::new("alex", "Alex Morgan"),
                        TagPickerOption::new("sam", "Sam Patel"),
                    ]))
                    .placeholder("Add people")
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
    let state = state.borrow().clone().expect("the picker has rendered");

    on(cx, window, |window, cx| {
        // Trigger toggles open and closed.
        window.click(part::EXPAND_ICON, cx);
        window.render_frame(cx);
        assert!(state.read(cx).is_open());
        window.click(part::EXPAND_ICON, cx);
        window.render_frame(cx);
        assert!(!state.read(cx).is_open());

        // Primary press on an outside button closes the list and does not fire
        // the button.
        window.click(part::EXPAND_ICON, cx);
        window.render_frame(cx);
        assert!(state.read(cx).is_open());
        window.click("outside", cx);
        window.render_frame(cx);
        assert!(!state.read(cx).is_open());
        assert_eq!(clicks.get(), 0);

        // Middle press outside closes the list and is consumed.
        window.click(part::EXPAND_ICON, cx);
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
        window.click(part::EXPAND_ICON, cx);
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
fn first_press_on_tag_remove_or_secondary_action_runs_action_while_open(cx: &mut TestAppContext) {
    let actions = Rc::new(Cell::new(0usize));
    let removes = Rc::new(Cell::new(0usize));
    let window = mount(cx, SMALL_WINDOW, {
        let (actions, removes) = (actions.clone(), removes.clone());
        move |w, cx| {
            let (actions, removes) = (actions.clone(), removes.clone());
            let state = w.use_keyed_state("state", cx, TagPickerState::new);
            vec![
                TagPicker::new("picker", &state)
                    .w(px(410.))
                    .options([
                        TagPickerOption::new("one", "One"),
                        TagPickerOption::new("two", "Two"),
                    ])
                    .selected_values(["one"])
                    .on_change(move |_, _, _| removes.set(removes.get() + 1))
                    .secondary_action(
                        Button::new("clear")
                            .label("Clear all")
                            .on_click(move |_, _, _| actions.set(actions.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    on(cx, window, |w, _| w.activate_window());
    cx.run_until_parked();
    on(cx, window, |w, cx| w.render_frame(cx));
    for id in [part::tag("one"), gpui_kit::ElementId::from("clear")] {
        on(cx, window, |w, cx| {
            if w.try_find("two").is_none() {
                w.click(part::EXPAND_ICON, cx);
                w.render_frame(cx);
            }
            assert!(w.try_find("two").is_some());
            w.click(id, cx);
        });
        cx.run_until_parked();
    }
    assert_eq!(
        (removes.get(), actions.get()),
        (1, 1),
        "first press on tag remove and secondary action inside field runs that action"
    );
}

#[gpui_kit::test]
fn closed_select_only_tagpicker_consumes_up_and_down_after_opening(cx: &mut TestAppContext) {
    use gpui_kit::base::actions::{SelectDown, SelectUp};

    let state: Rc<RefCell<Option<Entity<TagPickerState>>>> = Rc::default();
    let leaked_up = Rc::new(Cell::new(0));
    let leaked_down = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let (state, leaked_up, leaked_down) =
            (state.clone(), leaked_up.clone(), leaked_down.clone());
        move |window, cx| {
            let entity = state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| TagPickerState::new(window, cx)))
                .clone();
            let (up, down) = (leaked_up.clone(), leaked_down.clone());
            vec![
                div()
                    .on_action(move |_: &SelectUp, _, _| up.set(up.get() + 1))
                    .on_action(move |_: &SelectDown, _, _| down.set(down.get() + 1))
                    .child(
                        TagPicker::new(ID, &entity)
                            .select_only(true)
                            .option(TagPickerOption::new("alex", "Alex Morgan"))
                            .option(TagPickerOption::new("sam", "Sam Patel")),
                    )
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| window.render_frame(cx));
    let entity = state.borrow().clone().expect("tagpicker rendered");

    for key in ["down", "up"] {
        on(cx, window, |window, cx| {
            entity.focus_handle(cx).focus(window, cx);
            window.render_frame(cx);
            window.press(key, cx);
            window.render_frame(cx);
            assert!(
                entity.read(cx).is_open(),
                "{key} opens closed select-only tagpicker"
            );
            window.press("escape", cx);
            window.render_frame(cx);
            assert!(!entity.read(cx).is_open(), "escape closes tagpicker");
        });
    }
    assert_eq!(
        (leaked_up.get(), leaked_down.get()),
        (0, 0),
        "opening a closed select-only TagPicker on Up/Down must consume the action"
    );
}

#[gpui_kit::test]
fn rtl_mirrors_tagpicker_tags_aside_and_option_rows(cx: &mut TestAppContext) {
    use gpui_kit::base::LayoutDirection;

    cx.update(|cx| LayoutDirection::Rtl.set_global(cx));
    let state: Rc<RefCell<Option<Entity<TagPickerState>>>> = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let state = state.clone();
        move |window, cx| {
            let s = state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| TagPickerState::new(window, cx)))
                .clone();
            vec![
                TagPicker::new(ID, &s)
                    .placeholder("Pick people")
                    .selected_values(["sam", "alex"])
                    .option(TagPickerOption::new("sam", "Sam").icon(IconName::Person))
                    .option(TagPickerOption::new("alex", "Alex").icon(IconName::Person))
                    .option(TagPickerOption::new("mira", "Mira").icon(IconName::Person))
                    .secondary_action(Button::new("clear-all").label("Clear"))
                    .w(px(360.))
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        let trigger = window.find(part::TRIGGER).bounds();
        let sam = window.find(part::tag("sam")).bounds();
        let alex = window.find(part::tag("alex")).bounds();
        let expand = window.find(part::EXPAND_ICON).bounds();
        let secondary = window.find(part::SECONDARY_ACTION).bounds();

        // Tags flow right-to-left: "alex" sits left of "sam".
        assert!(
            alex.right() <= sam.left(),
            "RTL tags should flow right-to-left: sam={sam:?}, alex={alex:?}"
        );

        // Aside sits on the left edge, with chevron on the far left of secondary_action.
        assert!(
            expand.center().x < trigger.center().x,
            "RTL chevron ({expand:?}) should sit on the left half of trigger ({trigger:?})"
        );
        assert!(
            expand.right() <= secondary.left(),
            "RTL chevron ({expand:?}) should sit left of secondary_action ({secondary:?})"
        );

        // Open option list: option media sits on the right side of the row.
        window.click(part::EXPAND_ICON, cx);
        window.render_frame(cx);
        let row = window.find("mira").bounds();
        let media = window.within("mira").find(part::MEDIA).bounds();
        assert!(
            media.center().x > row.center().x,
            "RTL TagPicker option media ({media:?}) should sit on the right half of row ({row:?})"
        );
    });
}

#[gpui_kit::test]
fn disabled_placeholder_preserves_ltr_alignment_and_mirrors_in_rtl(cx: &mut TestAppContext) {
    use gpui_kit::TextAlign;
    use gpui_kit::base::LayoutDirection;

    let measure = |cx: &mut TestAppContext,
                   dir: LayoutDirection,
                   sz: FluentSize,
                   explicit: Option<TextAlign>,
                   wrap_center: bool,
                   disabled: bool| {
        cx.update(|cx| dir.set_global(cx));
        let state: Rc<RefCell<Option<Entity<TagPickerState>>>> = Rc::default();
        let window = mount(cx, gpui_kit::size(px(640.), px(480.)), {
            let state = state.clone();
            move |window, cx| {
                let s = state
                    .borrow_mut()
                    .get_or_insert_with(|| cx.new(|cx| TagPickerState::new(window, cx)))
                    .clone();
                let picker = TagPicker::new(ID, &s)
                    .with_size(sz)
                    .disabled(disabled)
                    .placeholder("Test")
                    .w(px(320.))
                    .underline();
                let picker = match explicit {
                    Some(TextAlign::Left) => picker.text_left(),
                    Some(TextAlign::Center) => picker.text_center(),
                    Some(TextAlign::Right) => picker.text_right(),
                    None => picker,
                };
                if wrap_center {
                    vec![div().text_center().child(picker).into_any_element()]
                } else {
                    vec![picker.into_any_element()]
                }
            }
        });
        let input_state = state
            .borrow()
            .as_ref()
            .unwrap()
            .read_with(cx, |s, _| s.input().clone());
        on(cx, window, |window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
            if disabled {
                let scale = window.scale_factor();
                let marks = window.painted_underlines();
                assert_eq!(marks.len(), 1, "expected one placeholder underline");
                px(marks[0].bounds.origin.x.as_f32() / scale)
            } else {
                input_state
                    .read(cx)
                    .range_to_bounds(&(0..0))
                    .expect("live placeholder bounds")
                    .left()
            }
        })
    };

    for sz in [FluentSize::Small, FluentSize::Medium, FluentSize::Large] {
        // LTR unstyled: even inside a centred ancestor, the disabled
        // placeholder starts at the frame's stroke plus its leading inset.
        let start = common::MARGIN
            + px(1.)
            + if sz == FluentSize::Small {
                px(8.)
            } else {
                px(12.)
            };
        let ltr_plain = measure(cx, LayoutDirection::Ltr, sz, None, false, true);
        let ltr_parent_center = measure(cx, LayoutDirection::Ltr, sz, None, true, true);
        assert_eq!(ltr_plain, start, "LTR unstyled disabled TagPicker ({sz:?})");
        assert_eq!(
            ltr_parent_center, start,
            "LTR unstyled disabled TagPicker ({sz:?}) under .text_center() parent"
        );

        // LTR explicit alignment on the picker: disabled matches live.
        for align in [TextAlign::Center, TextAlign::Right] {
            let live_x = measure(cx, LayoutDirection::Ltr, sz, Some(align), false, false);
            let dis_x = measure(cx, LayoutDirection::Ltr, sz, Some(align), false, true);
            assert!(
                (live_x - dis_x).abs() <= px(1.5),
                "LTR TagPicker ({sz:?}, {align:?}): disabled ({dis_x:?}) must match live ({live_x:?})"
            );
        }

        // RTL default and explicit .text_left(): disabled matches live.
        for explicit in [None, Some(TextAlign::Left)] {
            let live_x = measure(cx, LayoutDirection::Rtl, sz, explicit, false, false);
            let dis_x = measure(cx, LayoutDirection::Rtl, sz, explicit, false, true);
            assert!(
                (live_x - dis_x).abs() <= px(1.5),
                "RTL TagPicker ({sz:?}, {explicit:?}): disabled ({dis_x:?}) must match live ({live_x:?})"
            );
        }
    }

    cx.update(|cx| LayoutDirection::Ltr.set_global(cx));
}

// Open and close with focus on an accessible control. A debug build must
// not make two accessibility focus claims in one frame.
#[gpui_kit::test]
fn opening_and_closing_under_a11y_claims_focus_once(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, &[], |picker| picker);
    let _ = announced(cx, mounted.window);
    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        common::assert_accessible_focus(window);
        window.click(part::EXPAND_ICON, cx);
        window.draw(cx).clear(cx);
        assert!(is_open(&mounted, cx));
    });
    on(cx, mounted.window, |window, cx| {
        window.click(part::EXPAND_ICON, cx);
        window.draw(cx).clear(cx);
        assert!(!is_open(&mounted, cx));
    });
    cx.run_until_parked();
}

// -- Live-region popup announcements ----------------------------------------------

#[gpui_kit::test]
fn live_status_waits_for_the_owner_to_apply_a_toggle(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, &[], |p| p.on_change(|_, _, _| {}));
    common::check_controlled_toggle(
        cx,
        mounted.window,
        &mounted.selected,
        "alex",
        "Alex Morgan, 1 of 4",
        "Alex Morgan, selected, 1 of 4",
        "enter",
    );
}

#[gpui_kit::test]
fn live_status_announces_navigation_secondary_text_filtering_and_toggles(cx: &mut TestAppContext) {
    use common::{announced_statuses, assert_single_status};
    use gpui_kit::ElementInputHandler;
    use gpui_kit::test::TestInput;

    let state: Rc<RefCell<Option<Entity<TagPickerState>>>> = Rc::default();
    let chosen: Rc<RefCell<Vec<SharedString>>> = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let state = state.clone();
        let chosen = chosen.clone();
        move |window, cx| {
            let entity = state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| TagPickerState::new(window, cx)))
                .clone();
            let write = chosen.clone();
            vec![
                TagPicker::new(ID, &entity)
                    .group(TagPickerOptionGroup::new("Team").options([
                        TagPickerOption::new("alex", "Alex Morgan").secondary_text("Full time"),
                        TagPickerOption::new("dup-1", "Sam Patel"),
                        TagPickerOption::new("dup-2", "Sam Patel"),
                    ]))
                    .group(
                        TagPickerOptionGroup::new("Unavailable")
                            .option(TagPickerOption::new("casey", "Casey Lee").disabled(true)),
                    )
                    .selected_values(chosen.borrow().clone())
                    .placeholder("Add people")
                    .accessibility_label("People")
                    .on_change(move |values, _, _| *write.borrow_mut() = values.to_vec())
                    .into_any_element(),
            ]
        }
    });
    let entity = state.borrow().clone().unwrap();
    common::activate(cx, window);

    // Closed first frame: silent.
    let status_id = assert_single_status(&announced_statuses(cx, window), None);

    // Pointer-only opening and option hover stay silent.
    on(cx, window, |window, cx| {
        window.click(part::EXPAND_ICON, cx);
        window.render_frame(cx);
        let target = window.find("dup-1").bounds().center();
        window.pointer_move(target, None, cx);
        window.render_frame(cx);
    });
    assert_eq!(
        assert_single_status(&announced_statuses(cx, window), None),
        status_id
    );

    // Close and open with keyboard Down: includes secondary_text, excludes headings.
    on(cx, window, |window, cx| {
        press(window, "escape", cx);
        press(window, "down", cx);
    });
    assert_eq!(
        assert_single_status(
            &announced_statuses(cx, window),
            Some("Alex Morgan, Full time, 1 of 4")
        ),
        status_id
    );

    // Duplicate display names update position by active key; disabled option announces disabled.
    for (stroke, expected) in [
        ("down", "Sam Patel, 2 of 4"),
        ("down", "Sam Patel, 3 of 4"),
        ("down", "Casey Lee, disabled, 4 of 4"),
        ("down", "Casey Lee, disabled, 4 of 4"),
        ("up", "Sam Patel, 3 of 4"),
    ] {
        on(cx, window, |window, cx| press(window, stroke, cx));
        assert_eq!(
            assert_single_status(&announced_statuses(cx, window), Some(expected)),
            status_id
        );
    }

    // Enter leaves the option in the list and announces its new state.
    on(cx, window, |window, cx| press(window, "enter", cx));
    assert_eq!(*chosen.borrow(), [SharedString::from("dup-2")]);
    assert!(on(cx, window, |_, cx| entity.read(cx).is_open()));
    assert_eq!(
        assert_single_status(
            &announced_statuses(cx, window),
            Some("Sam Patel, selected, 3 of 4")
        ),
        status_id
    );

    // Moving away and back announces the selected state.
    on(cx, window, |window, cx| press(window, "up", cx));
    assert_eq!(
        assert_single_status(&announced_statuses(cx, window), Some("Sam Patel, 2 of 4")),
        status_id
    );
    on(cx, window, |window, cx| press(window, "down", cx));
    assert_eq!(
        assert_single_status(
            &announced_statuses(cx, window),
            Some("Sam Patel, selected, 3 of 4")
        ),
        status_id
    );

    // Clicking an option suppresses status echo.
    on(cx, window, |window, cx| {
        window.click("alex", cx);
        window.render_frame(cx);
    });
    assert_eq!(
        assert_single_status(&announced_statuses(cx, window), None),
        status_id
    );

    // Committed filtering announces live filtered counts; no matches clears silently.
    on(cx, window, |window, cx| window.input("sam", cx));
    cx.run_until_parked();
    on(cx, window, |window, cx| window.render_frame(cx));
    assert_eq!(
        assert_single_status(&announced_statuses(cx, window), Some("Sam Patel, 1 of 2")),
        status_id
    );
    on(cx, window, |window, cx| window.input("z", cx));
    cx.run_until_parked();
    on(cx, window, |window, cx| window.render_frame(cx));
    assert_eq!(
        assert_single_status(&announced_statuses(cx, window), None),
        status_id
    );

    // Escape closes silently; IME composition stays silent until commit.
    on(cx, window, |window, cx| press(window, "escape", cx));
    assert_eq!(
        assert_single_status(&announced_statuses(cx, window), None),
        status_id
    );
    let input = on(cx, window, |_, cx| entity.read(cx).input().clone());
    on(cx, window, |window, cx| {
        let bounds = window.find(part::INPUT).bounds();
        TestInput::new(ElementInputHandler::new(bounds, input.clone()), window)
            .compose_text(None, "al", None, cx);
        assert!(input.read(cx).is_composing());
    });
    cx.run_until_parked();
    on(cx, window, |window, cx| window.render_frame(cx));
    assert_eq!(
        assert_single_status(&announced_statuses(cx, window), None),
        status_id
    );
    on(cx, window, |window, cx| {
        let bounds = window.find(part::INPUT).bounds();
        TestInput::new(ElementInputHandler::new(bounds, input.clone()), window)
            .commit_text("al", cx);
    });
    cx.run_until_parked();
    on(cx, window, |window, cx| window.render_frame(cx));
    assert_eq!(
        assert_single_status(
            &announced_statuses(cx, window),
            Some("Alex Morgan, Full time, selected, 1 of 1")
        ),
        status_id
    );

    // Blur closes silently.
    on(cx, window, |window, cx| {
        window.blur(cx);
        window.render_frame(cx);
    });
    cx.run_until_parked();
    on(cx, window, |window, cx| window.render_frame(cx));
    assert_eq!(
        assert_single_status(&announced_statuses(cx, window), None),
        status_id
    );

    // Disabled tag picker stays silent.
    let disabled = mount_picker(cx, &["alex"], |p| p.disabled(true));
    assert_single_status(&announced_statuses(cx, disabled.window), None);
}

#[gpui_kit::test]
fn live_status_announces_toggling_a_filtered_tag_in_the_restored_list(cx: &mut TestAppContext) {
    use common::{announced_statuses, assert_single_status};

    let mounted = mount_picker(cx, &[], |p| p);
    let window = mounted.window;
    common::activate(cx, window);
    on(cx, window, |window, cx| focus_field(&mounted, window, cx));
    type_text(cx, &mounted, "rob");
    assert_single_status(&announced_statuses(cx, window), Some("Robin Green, 1 of 1"));
    for (chosen, expected) in [
        (true, "Robin Green, selected, 3 of 4"),
        (false, "Robin Green, 3 of 4"),
        (true, "Robin Green, selected, 3 of 4"),
    ] {
        on(cx, window, |window, cx| {
            press(window, "enter", cx);
            assert!(field_focused(&mounted, window, cx));
            assert_eq!(field_text(&mounted, cx), "");
            assert_eq!(shown_options(window).len(), 4);
            assert_eq!(shown_tags(window).contains(&"robin"), chosen);
        });
        assert_single_status(&announced_statuses(cx, window), Some(expected));
    }
}

#[gpui_kit::test]
fn live_status_announces_a_chosen_tag_left_out_of_the_list(cx: &mut TestAppContext) {
    use common::{announced_statuses, assert_single_status};

    let chosen = Rc::new(RefCell::new(Vec::<SharedString>::new()));
    let window = mount(cx, SMALL_WINDOW, {
        let chosen = chosen.clone();
        move |window, cx| {
            let state = window.use_keyed_state(ID, cx, TagPickerState::new);
            let options = [
                TagPickerOption::new("alex", "Alex Morgan").secondary_text("Full time"),
                TagPickerOption::new("sam", "Sam Patel"),
            ];
            let write = chosen.clone();
            vec![
                TagPicker::new(ID, &state)
                    .options(
                        options
                            .into_iter()
                            .filter(|option| !chosen.borrow().contains(option.value())),
                    )
                    .selected_values(chosen.borrow().clone())
                    .on_change(move |values, _, _| *write.borrow_mut() = values.to_vec())
                    .into_any_element(),
            ]
        }
    });
    common::activate(cx, window);
    let id = assert_single_status(&announced_statuses(cx, window), None);
    on(cx, window, |window, cx| {
        press(window, "tab", cx);
        press(window, "down", cx);
        press(window, "enter", cx);
        assert_eq!(shown_options(window), ["Sam Patel"]);
    });
    // Keep the same node and text through redraws. The old position is gone.
    for _ in 0..2 {
        assert_eq!(
            assert_single_status(
                &announced_statuses(cx, window),
                Some("Alex Morgan, Full time, selected")
            ),
            id
        );
    }
    on(cx, window, |window, cx| press(window, "down", cx));
    assert_single_status(&announced_statuses(cx, window), Some("Sam Patel, 1 of 1"));
    on(cx, window, |window, cx| press(window, "enter", cx));
    assert_single_status(&announced_statuses(cx, window), Some("Sam Patel, selected"));
    on(cx, window, |window, cx| press(window, "escape", cx));
    assert_single_status(&announced_statuses(cx, window), None);

    // A click that removes an option from the list must stay silent too.
    chosen.borrow_mut().clear();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        press(window, "down", cx);
        window.click("sam", cx);
        window.render_frame(cx);
    });
    assert_eq!(*chosen.borrow(), [SharedString::from("sam")]);
    assert_single_status(&announced_statuses(cx, window), None);
}

#[gpui_kit::test]
fn live_status_read_only_field_still_announces_enter_after_a_late_change(cx: &mut TestAppContext) {
    use common::{announced_statuses, assert_single_status};

    let mounted = mount_picker(cx, &[], |p| p.read_only(true).on_change(|_, _, _| {}));
    let window = mounted.window;
    common::activate(cx, window);
    on(cx, window, |window, cx| {
        focus_field(&mounted, window, cx);
        press(window, "down", cx);
    });
    // The screen reader starts after Enter but before the owner responds.
    on(cx, window, |window, cx| {
        press(window, "enter", cx);
        assert!(!window.is_a11y_active());
    });
    assert_single_status(&announced_statuses(cx, window), None);
    mounted.selected.borrow_mut().push("alex".into());
    assert_single_status(
        &announced_statuses(cx, window),
        Some("Alex Morgan, selected, 1 of 4"),
    );
}

#[gpui_kit::test]
fn live_status_works_for_select_only_home_end_and_read_only_paths(cx: &mut TestAppContext) {
    use common::{announced_statuses, assert_single_status};

    // Select-only regression: keeps Role::ComboBox, silent on pointer open, announces Down/End/Home/typeahead.
    let select_only = mount_picker(cx, &[], |p| p.select_only(true));
    common::activate(cx, select_only.window);
    on(cx, select_only.window, |window, cx| {
        assert!(window.find_all_by_role(Role::EditableComboBox).is_empty());
        assert_eq!(window.find(ID).role(), Some(Role::ComboBox));
        window.click(part::BUTTON, cx);
        window.render_frame(cx);
    });
    let status_id = assert_single_status(&announced_statuses(cx, select_only.window), None);

    on(cx, select_only.window, |window, cx| {
        press(window, "escape", cx);
        press(window, "down", cx);
    });
    assert_eq!(
        assert_single_status(
            &announced_statuses(cx, select_only.window),
            Some("Alex Morgan, 1 of 4")
        ),
        status_id
    );
    for (stroke, expected) in [
        ("end", "Casey Lee, disabled, 4 of 4"),
        ("home", "Alex Morgan, 1 of 4"),
        ("r", "Robin Green, 3 of 4"),
    ] {
        on(cx, select_only.window, |window, cx| {
            press(window, stroke, cx)
        });
        assert_eq!(
            assert_single_status(&announced_statuses(cx, select_only.window), Some(expected)),
            status_id
        );
    }
    on(cx, select_only.window, |window, cx| {
        press(window, "escape", cx)
    });
    assert_eq!(
        assert_single_status(&announced_statuses(cx, select_only.window), None),
        status_id
    );

    // Read-only regression: keeps Role::ComboBox, ignores typing, announces Down/Up navigation.
    let read_only = mount_picker(cx, &["alex"], |p| p.read_only(true));
    common::activate(cx, read_only.window);
    on(cx, read_only.window, |window, cx| {
        assert!(window.find_all_by_role(Role::EditableComboBox).is_empty());
        focus_field(&read_only, window, cx);
        press(window, "down", cx);
    });
    assert_single_status(
        &announced_statuses(cx, read_only.window),
        Some("Alex Morgan, selected, 1 of 4"),
    );
    on(cx, read_only.window, |window, cx| press(window, "down", cx));
    assert_single_status(
        &announced_statuses(cx, read_only.window),
        Some("Sam Patel, 2 of 4"),
    );
}

#[gpui_kit::test]
fn live_status_isolates_two_tag_pickers_in_one_window(cx: &mut TestAppContext) {
    use common::announced_statuses;

    let first: Rc<RefCell<Option<Entity<TagPickerState>>>> = Rc::default();
    let second: Rc<RefCell<Option<Entity<TagPickerState>>>> = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let (first, second) = (first.clone(), second.clone());
        move |window, cx| {
            let a = first
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| TagPickerState::new(window, cx)))
                .clone();
            let b = second
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| TagPickerState::new(window, cx)))
                .clone();
            vec![
                TagPicker::new("tags-a", &a)
                    .options([
                        TagPickerOption::new("a1", "Alice"),
                        TagPickerOption::new("a2", "Alan"),
                    ])
                    .accessibility_label("Owners")
                    .into_any_element(),
                TagPicker::new("tags-b", &b)
                    .options([
                        TagPickerOption::new("b1", "Bob"),
                        TagPickerOption::new("b2", "Beth"),
                    ])
                    .accessibility_label("Reviewers")
                    .into_any_element(),
            ]
        }
    });
    let first = first.borrow().clone().unwrap();
    let second = second.borrow().clone().unwrap();
    common::activate(cx, window);
    on(cx, window, |window, cx| window.render_frame(cx));

    // Two sibling TagPickers must have distinct status AccessKit node IDs.
    let statuses = announced_statuses(cx, window);
    assert_eq!(statuses.len(), 2);
    assert_ne!(statuses[0].0, statuses[1].0);

    on(cx, window, |window, cx| {
        first.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        press(window, "down", cx);
        press(window, "down", cx);
    });
    let active_texts: Vec<_> = announced_statuses(cx, window)
        .into_iter()
        .filter_map(|(_, _, aria)| aria["label"].as_str().map(str::to_string))
        .collect();
    assert_eq!(active_texts, ["Alan, 2 of 2"]);

    on(cx, window, |window, cx| {
        second.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
    });
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(
            !first.read(cx).is_open(),
            "first TagPicker should have closed when second took focus (first_focused={}, second_focused={})",
            first.read(cx).focus_handle(cx).is_focused(window),
            second.read(cx).focus_handle(cx).is_focused(window),
        );
        press(window, "down", cx);
    });
    let active_texts: Vec<_> = announced_statuses(cx, window)
        .into_iter()
        .filter_map(|(_, _, aria)| aria["label"].as_str().map(str::to_string))
        .collect();
    assert_eq!(active_texts, ["Bob, 1 of 2"]);
}

// A disabled field is drawn as its text alone. A hint that does not fit ends
// in an ellipsis instead of being cut in the middle of a letter.
#[gpui_kit::test]
fn a_disabled_fields_long_hint_ends_in_an_ellipsis(cx: &mut TestAppContext) {
    use gpui_kit::base::LayoutDirection;
    const LONG: &str = "Everything that can be chosen here, with a hint much longer than the field";
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        cx.update(|cx| direction.set_global(cx));
        let mounted = mount_picker(cx, &[], |field| {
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

#[gpui_kit::test]
fn select_only_tagpicker_exposes_empty_value_before_first_choice_and_after_clearing(
    cx: &mut TestAppContext,
) {
    use common::announced_node;

    let mounted = mount_picker(cx, &[], |picker| picker.select_only(true));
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

    // The focused button already reports the new value. No live echo.
    on(cx, mounted.window, |window, cx| {
        press(window, "tab", cx);
        press(window, "down", cx);
        press(window, "enter", cx);
    });
    common::assert_single_status(&common::announced_statuses(cx, mounted.window), None);
    assert_eq!(
        read_value(cx),
        (
            Some("Alex Morgan".to_owned()),
            Some("Alex Morgan".to_owned())
        )
    );

    // Toggling the only chosen option off returns the value to present-and-empty.
    on(cx, mounted.window, |window, cx| {
        press(window, "enter", cx);
    });
    assert_eq!(read_value(cx), (Some(String::new()), Some(String::new())));
}
