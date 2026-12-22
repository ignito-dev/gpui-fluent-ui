//! UI integration tests for [`fluent_components::Field`].
//!
//! The control is a real [`fluent_components::Input`] on retained editor
//! state, so focus and typing are the Input's own; what is tested here is
//! what the field adds: the label that focuses it, the size it passes down,
//! the error that marks it invalid, the layout of a horizontal field, and the
//! words a screen reader is given. The last tests give it each other control
//! it sets up itself, and a control it only lays out.

mod common;

use std::{cell::OnceCell, rc::Rc};

use common::{SMALL_WINDOW, bounds_of, mount, on, painted_boxes_within, reference};
use fluent_components::field::part;
use fluent_components::{
    Checkbox, Combobox, ComboboxState, DatePicker, DatePickerState, Dropdown, DropdownState, Field,
    FieldValidationState, FluentSize, Input, InputAppearance, InputState, ListboxOption, SearchBox,
    Sizable as _, SpinButton, TagPicker, TagPickerOption, TagPickerState, Textarea, TextareaState,
};
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyElement, AnyWindowHandle, App, AppContext as _, Axis, Entity, IntoElement as _,
    ParentElement as _, Role, Styled as _, TestAppContext, Window, px,
};

const SIZES: [(FluentSize, &str); 3] = [
    (FluentSize::Small, "small"),
    (FluentSize::Medium, "medium"),
    (FluentSize::Large, "large"),
];

/// The state the view under test retains, created on its first render.
struct Retained<T>(Rc<OnceCell<Entity<T>>>);

impl<T> Clone for Retained<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T> Default for Retained<T> {
    fn default() -> Self {
        Self(Rc::default())
    }
}

impl<T: 'static> Retained<T> {
    fn state(&self, create: impl FnOnce() -> Entity<T>) -> Entity<T> {
        self.0.get_or_init(create).clone()
    }

    fn get(&self) -> Entity<T> {
        self.0.get().expect("the view has rendered").clone()
    }
}

/// The field under test, before it is given a control: `"profile"`, which is
/// not `"field"`, the input's own part, labelled "Field label".
fn profile() -> Field {
    Field::new("profile", "Field label")
}

/// As wide as the reference's box for the field's orientation.
fn sized(field: Field) -> AnyElement {
    let width = if field.is_vertical() { 320. } else { 480. };
    field.w(px(width)).into_any_element()
}

/// Mounts one field over an input holding "Value text", the field built
/// further by `configure` and the input by `configure_input`.
fn mount_field_over(
    cx: &mut TestAppContext,
    configure: impl Fn(Field) -> Field + 'static,
    configure_input: impl Fn(Input) -> Input + 'static,
) -> (AnyWindowHandle, Entity<InputState>) {
    let retained = Retained::default();
    let window = mount(cx, SMALL_WINDOW, {
        let retained = retained.clone();
        move |window, cx| {
            let state = retained
                .state(|| cx.new(|cx| InputState::new(window, cx).default_value("Value text")));
            let input = configure_input(Input::new(&state));
            vec![sized(configure(profile()).control(input))]
        }
    });
    (window, retained.get())
}

fn mount_field(
    cx: &mut TestAppContext,
    configure: impl Fn(Field) -> Field + 'static,
) -> (AnyWindowHandle, Entity<InputState>) {
    mount_field_over(cx, configure, |input| input)
}

fn is_focused(state: &Entity<InputState>, window: &Window, cx: &App) -> bool {
    state
        .read(cx)
        .presentation()
        .focus_handle()
        .is_focused(window)
}

// The label is the control's: a click on it puts the focus in the input,
// and typing then edits the value.
#[gpui_kit::test]
fn clicking_the_label_focuses_the_input(cx: &mut TestAppContext) {
    let (window, state) = mount_field(cx, |field| field);
    on(cx, window, |window, cx| {
        assert!(!is_focused(&state, window, cx));
        window.click(part::LABEL, cx);
        assert!(is_focused(&state, window, cx));
        window.input("!", cx);
        let value = state.read(cx).value();
        assert!(
            value.contains('!') && value.contains("Value text"),
            "{value}"
        );
    });
}

// The field adds no tab stop of its own: Tab goes straight to the input.
#[gpui_kit::test]
fn tab_goes_to_the_input(cx: &mut TestAppContext) {
    let (window, state) = mount_field(cx, |field| field.hint("Hint text"));
    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert!(is_focused(&state, window, cx));
    });
}

// A disabled input takes no focus from its label, and its label is drawn
// disabled with it.
#[gpui_kit::test]
fn a_disabled_input_takes_no_focus_from_its_label(cx: &mut TestAppContext) {
    let (window, state) = mount_field(cx, |field| field);
    on(cx, window, |window, cx| {
        state.update(cx, |state, cx| state.set_disabled(true, cx));
        window.render_frame(cx);
        window.click(part::LABEL, cx);
        assert!(!is_focused(&state, window, cx));
    });
}

// The field's size is its label's and its input's: the input is as tall as
// the reference's at each size.
#[gpui_kit::test]
fn the_size_reaches_the_input(cx: &mut TestAppContext) {
    for (size, name) in SIZES {
        let control = reference()
            .case(&format!("field/vertical/{name}/plain"))
            .part("control");
        let (window, _) = mount_field(cx, move |field| field.with_size(size));
        on(cx, window, |window, _| {
            let field = bounds_of(window, "profile");
            let found = bounds_of(window, part::CONTROL);
            assert_eq!(found.size.height, control.rendered().height, "{name}");
            assert_eq!(found.size.width, field.size.width, "{name}");
            let offset = control.offset().expect("a part's place");
            assert_eq!(found.origin.y - field.origin.y, offset.y, "{name}");
        });
    }
}

// Only an error marks the input invalid: its strokes turn red.
#[gpui_kit::test]
fn an_error_marks_the_input_invalid(cx: &mut TestAppContext) {
    for (state, red) in [
        (FieldValidationState::Error, true),
        (FieldValidationState::Warning, false),
        (FieldValidationState::Success, false),
        (FieldValidationState::None, false),
    ] {
        let (window, _) = mount_field(cx, move |field| field.with_validation(state, "A message"));
        on(cx, window, |window, cx| {
            let invalid = cx.fluent().colors.palette_red_border_2;
            let control = bounds_of(window, part::CONTROL);
            let strokes_red = painted_boxes_within(window, control)
                .iter()
                .any(|painted| painted.border_color == invalid);
            assert_eq!(strokes_red, red, "{state:?}");
            assert!(window.try_find(part::VALIDATION_MESSAGE).is_some());
        });
    }
}

// A message with a verdict hangs its icon in its padding; a neutral one has
// no icon.
#[gpui_kit::test]
fn only_a_verdict_has_an_icon(cx: &mut TestAppContext) {
    let (window, _) = mount_field(cx, |field| {
        field.with_validation(FieldValidationState::Warning, "Warning message")
    });
    on(cx, window, |window, _| {
        let message = bounds_of(window, part::VALIDATION_MESSAGE);
        let icon = bounds_of(window, part::VALIDATION_MESSAGE_ICON);
        assert_eq!(icon.origin.x, message.origin.x);
        assert_eq!(icon.size.width, px(12.));
    });

    let (window, _) = mount_field(cx, |field| {
        field.with_validation(FieldValidationState::None, "Neutral message")
    });
    on(cx, window, |window, _| {
        assert!(window.try_find(part::VALIDATION_MESSAGE).is_some());
        assert!(window.try_find(part::VALIDATION_MESSAGE_ICON).is_none());
    });
}

// The message comes before the hint, both under the input.
#[gpui_kit::test]
fn the_message_comes_before_the_hint(cx: &mut TestAppContext) {
    let case = reference().case("field/vertical/medium/error-hint");
    let (window, _) = mount_field(cx, |field| {
        field
            .with_validation(FieldValidationState::Error, "Error message")
            .hint("Hint text")
    });
    on(cx, window, |window, _| {
        let field = bounds_of(window, "profile");
        let message = bounds_of(window, part::VALIDATION_MESSAGE);
        let hint = bounds_of(window, part::HINT);
        let at = |part: &str| case.part(part).offset().expect("a part's place").y;
        assert_eq!(message.origin.y - field.origin.y, at("validationMessage"));
        assert_eq!(hint.origin.y - field.origin.y, at("hint"));
        assert_eq!(field.size.height, case.rendered().height);
    });
}

// A horizontal field puts its label in a column a third of its width, and
// everything else in the rest.
#[gpui_kit::test]
fn a_horizontal_field_has_its_label_beside_the_input(cx: &mut TestAppContext) {
    let (window, _) = mount_field(cx, |field| field.horizontal().hint("Hint text"));
    on(cx, window, |window, _| {
        let field = bounds_of(window, "profile");
        let label = bounds_of(window, part::LABEL);
        let control = bounds_of(window, part::CONTROL);
        let hint = bounds_of(window, part::HINT);
        assert_eq!(label.origin, field.origin);
        assert_eq!(label.size.height, control.size.height);
        // A third of 480px, snapped to the nearest device pixel.
        let column = control.origin.x - field.origin.x;
        assert!((column - px(480. * 0.33)).abs() <= px(0.5), "{column:?}");
        assert_eq!(control.origin.y, field.origin.y);
        assert_eq!(hint.origin.x, control.origin.x);
        assert_eq!(
            control.origin.x + control.size.width,
            field.origin.x + field.size.width
        );
    });
}

// The field gives the input its name, and after it what an input cannot yet
// carry as a description: whether it is required, and the message and the
// hint in words. The field itself and its parts are not in the tree.
#[gpui_kit::test]
fn the_input_is_named_by_the_field(cx: &mut TestAppContext) {
    let (window, _) = mount_field(cx, |field| {
        field
            .required(true)
            .with_validation(FieldValidationState::Error, "Error message")
            .hint("Hint text")
    });
    on(cx, window, |window, _| {
        let fields = window.find_all_by_role(Role::TextInput);
        assert_eq!(fields.len(), 1, "{fields:?}");
        assert_eq!(
            fields[0].label(),
            Some("Field label, required. Error: Error message. Hint text")
        );
        assert_eq!(window.find("profile").role(), None);
        assert_eq!(window.find(part::LABEL).role(), None);
        assert_eq!(window.find(part::VALIDATION_MESSAGE).role(), None);
        assert_eq!(window.find(part::HINT).role(), None);
    });

    let (window, _) = mount_field(cx, |field| field);
    on(cx, window, |window, _| {
        assert_eq!(
            window.find_all_by_role(Role::TextInput)[0].label(),
            Some("Field label")
        );
    });
}

// The field's input can be styled further, and keeps what the field sets.
#[gpui_kit::test]
fn the_input_can_be_styled_further(cx: &mut TestAppContext) {
    let (window, _) = mount_field_over(
        cx,
        |field| field.large(),
        |input| input.with_appearance(InputAppearance::FilledDarker),
    );
    on(cx, window, |window, cx| {
        let fill = cx.fluent().colors.neutral_background_3;
        let control = bounds_of(window, part::CONTROL);
        assert_eq!(control.size.height, px(40.));
        assert!(
            painted_boxes_within(window, control)
                .iter()
                .any(|painted| painted.has_background(fill))
        );
        assert_eq!(
            window.find_all_by_role(Role::TextInput)[0].label(),
            Some("Field label")
        );
    });
}

#[gpui_kit::test]
fn builders_change_what_the_readers_say(_: &mut TestAppContext) {
    let plain = Field::new("field", "Name");
    assert_eq!(plain.label().as_ref(), "Name");
    assert!(plain.is_vertical());
    assert_eq!(Field::size(&plain), None);
    assert!(!plain.is_required());
    assert!(!plain.is_disabled());
    assert_eq!(plain.validation_state(), FieldValidationState::None);
    assert_eq!(plain.validation_message(), None);
    assert_eq!(plain.hint_text(), None);
    assert_eq!(plain.accessible_name().as_ref(), "Name");
    assert_eq!(plain.accessible_description(), None);

    let built = Field::new("field", "Name")
        .small()
        .axis(Axis::Horizontal)
        .required(true)
        .disabled(true)
        .with_validation(FieldValidationState::Success, "Looks good")
        .hint("Your full name");
    assert!(!built.is_vertical());
    assert!(built.horizontal().vertical().is_vertical());
    let built = Field::new("field", "Name")
        .small()
        .horizontal()
        .required(true)
        .disabled(true)
        .with_validation(FieldValidationState::Success, "Looks good")
        .hint("Your full name");
    assert_eq!(Field::size(&built), Some(FluentSize::Small));
    assert!(built.is_required());
    assert!(built.is_disabled());
    assert_eq!(built.validation_state(), FieldValidationState::Success);
    assert_eq!(
        built.validation_message().map(|message| message.as_ref()),
        Some("Looks good")
    );
    assert_eq!(
        built.hint_text().map(|hint| hint.as_ref()),
        Some("Your full name")
    );
    // The name is the label alone; the rest is the description.
    assert_eq!(built.accessible_name().as_ref(), "Name");
    assert_eq!(
        built.accessible_description().as_deref(),
        Some("Required. Success: Looks good. Your full name")
    );
    assert_eq!(
        Field::new("field", "Name")
            .with_validation(FieldValidationState::None, "Saved")
            .accessible_description()
            .as_deref(),
        Some("Saved")
    );
}

// The other three text controls are set up as an Input is: the field's
// height, the field's name, and the focus from a click on the label.
#[gpui_kit::test]
fn the_other_text_controls_are_set_up_as_an_input_is(cx: &mut TestAppContext) {
    #[derive(Clone, Copy, Debug)]
    enum Control {
        Textarea,
        SpinButton,
        SearchBox,
    }

    for (control, role) in [
        (Control::Textarea, Role::MultilineTextInput),
        (Control::SpinButton, Role::SpinButton),
        (Control::SearchBox, Role::SearchInput),
    ] {
        let line: Retained<InputState> = Retained::default();
        let lines: Retained<TextareaState> = Retained::default();
        let window = mount(cx, SMALL_WINDOW, {
            let (line, lines) = (line.clone(), lines.clone());
            move |window, cx| {
                let field = profile().large().hint("Hint text");
                vec![sized(match control {
                    Control::Textarea => field.control(Textarea::new(
                        &lines.state(|| cx.new(|cx| TextareaState::new(window, cx))),
                    )),
                    Control::SpinButton => field.control(SpinButton::new(
                        &line.state(|| cx.new(|cx| InputState::new(window, cx))),
                    )),
                    Control::SearchBox => field.control(SearchBox::new(
                        &line.state(|| cx.new(|cx| InputState::new(window, cx))),
                    )),
                })]
            }
        });
        on(cx, window, |window, cx| {
            let named = window.find_all_by_role(role);
            assert_eq!(named.len(), 1, "{control:?}: {named:?}");
            assert_eq!(
                named[0].label(),
                Some("Field label. Hint text"),
                "{control:?}"
            );
            let field = bounds_of(window, "profile");
            let box_ = bounds_of(window, part::CONTROL);
            assert_eq!(box_.size.width, field.size.width, "{control:?}");
            // The field's size is passed down: a large search box is 40px
            // tall. A spin button has no large size and a textarea is as
            // tall as its lines.
            if matches!(control, Control::SearchBox) {
                assert_eq!(box_.size.height, px(40.), "{control:?}");
            }

            let focused = |window: &Window, cx: &App| match control {
                Control::Textarea => lines
                    .get()
                    .read(cx)
                    .presentation()
                    .focus_handle()
                    .is_focused(window),
                _ => is_focused(&line.get(), window, cx),
            };
            assert!(!focused(window, cx), "{control:?}");
            window.click(part::LABEL, cx);
            assert!(focused(window, cx), "{control:?}");
        });
    }
}

// A dropdown, a combobox, a tag picker and a date picker are named by the
// field, and are as wide as it.
#[gpui_kit::test]
fn the_pickers_are_named_by_the_field(cx: &mut TestAppContext) {
    #[derive(Clone, Copy, Debug)]
    enum Control {
        Dropdown,
        Combobox,
        TagPicker,
        DatePicker,
    }

    for control in [
        Control::Dropdown,
        Control::Combobox,
        Control::TagPicker,
        Control::DatePicker,
    ] {
        let dropdown: Retained<DropdownState> = Retained::default();
        let combobox: Retained<ComboboxState> = Retained::default();
        let tags: Retained<TagPickerState> = Retained::default();
        let date: Retained<DatePickerState> = Retained::default();
        let window = mount(cx, SMALL_WINDOW, move |window, cx| {
            let field = profile().required(true);
            let options = || [ListboxOption::new("apple", "Apple")];
            vec![sized(match control {
                Control::Dropdown => field.control(
                    Dropdown::new(
                        "picker",
                        &dropdown.state(|| cx.new(|cx| DropdownState::new(window, cx))),
                    )
                    .options(options()),
                ),
                Control::Combobox => field.control(
                    Combobox::new(
                        "picker",
                        &combobox.state(|| cx.new(|cx| ComboboxState::new(window, cx))),
                    )
                    .options(options()),
                ),
                Control::TagPicker => field.control(
                    TagPicker::new(
                        "picker",
                        &tags.state(|| cx.new(|cx| TagPickerState::new(window, cx))),
                    )
                    .options([TagPickerOption::new("apple", "Apple")]),
                ),
                Control::DatePicker => field.control(DatePicker::new(
                    "picker",
                    &date.state(|| cx.new(|cx| DatePickerState::new(window, cx))),
                )),
            })]
        });
        on(cx, window, |window, _| {
            let named = window.find_all_by_label("Field label, required");
            let roles: Vec<_> = named.iter().map(|node| node.role()).collect();
            let expected: &[Option<Role>] = match control {
                Control::Dropdown => &[Some(Role::ComboBox)],
                Control::Combobox | Control::TagPicker => {
                    &[Some(Role::ComboBox), Some(Role::EditableComboBox)]
                }
                Control::DatePicker => &[Some(Role::TextInput)],
            };
            assert_eq!(roles.as_slice(), expected, "{control:?}: {named:?}");
            let field = bounds_of(window, "profile");
            let box_ = bounds_of(window, part::CONTROL);
            // A tag picker's id is its text field's: its frame is the
            // trigger part.
            let picker = bounds_of(
                window,
                match control {
                    Control::TagPicker => fluent_components::tagpicker::part::TRIGGER,
                    _ => "picker",
                },
            );
            assert_eq!(box_.size.width, field.size.width, "{control:?}");
            assert_eq!(picker.size.width, field.size.width, "{control:?}");
        });
    }
}

// A click on the label focuses a picker as it does a text field, unless the
// picker is disabled.
#[gpui_kit::test]
fn clicking_the_label_focuses_a_picker(cx: &mut TestAppContext) {
    for (disabled, picker) in [(false, 0), (false, 1), (false, 2), (true, 0), (true, 2)] {
        let dropdown: Retained<DropdownState> = Retained::default();
        let combobox: Retained<ComboboxState> = Retained::default();
        let date: Retained<DatePickerState> = Retained::default();
        let window = mount(cx, SMALL_WINDOW, move |window, cx| {
            let field = profile();
            vec![sized(match picker {
                0 => {
                    let state = dropdown.state(|| cx.new(|cx| DropdownState::new(window, cx)));
                    field.control(Dropdown::new("picker", &state).disabled(disabled))
                }
                1 => {
                    let state = combobox.state(|| cx.new(|cx| ComboboxState::new(window, cx)));
                    field.control(Combobox::new("picker", &state).disabled(disabled))
                }
                _ => {
                    let state = date.state(|| cx.new(|cx| DatePickerState::new(window, cx)));
                    field.control(DatePicker::new("picker", &state).disabled(disabled))
                }
            })]
        });
        on(cx, window, |window, cx| {
            window.click(part::LABEL, cx);
            window.render_frame(cx);
            let focused = window.focused(cx).is_some();
            assert_eq!(focused, !disabled, "picker {picker}");
        });
    }
}

// Any other control is a child. The field lays it out under the label and
// does nothing else to it: the caller names it, and says when it is
// disabled.
#[gpui_kit::test]
fn any_other_control_is_a_child_the_caller_sets_up(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        let field = profile().hint("Hint text");
        let name = field.accessible_name();
        vec![sized(
            field.child(Checkbox::new("agree").accessibility_label(name)),
        )]
    });
    on(cx, window, |window, cx| {
        let boxes = window.find_all_by_role(Role::CheckBox);
        assert_eq!(boxes.len(), 1, "{boxes:?}");
        assert_eq!(boxes[0].label(), Some("Field label"));
        let control = bounds_of(window, part::CONTROL);
        let child = bounds_of(window, "agree");
        assert_eq!(child.origin, control.origin);
        assert_eq!(child.size.height, control.size.height);
        // The label has nothing to focus.
        window.click(part::LABEL, cx);
        assert_ne!(window.find("agree").focused(), Some(true));
    });
}

// Fluent's ComponentExamples story puts a checkbox in a field with a hint and
// no label: the checkbox has its own. Such a field has no label's row, and
// its control starts at its top.
#[gpui_kit::test]
fn a_field_with_no_label_starts_with_its_control(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Field::new("unlabelled", "")
                .hint("Checkboxes use their own label instead of the Field label.")
                .child(Checkbox::new("own").label("Checkbox"))
                .w(px(320.))
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        let field = bounds_of(window, "unlabelled");
        let control = bounds_of(window, part::CONTROL);
        assert!(window.try_find(part::LABEL).is_none_or(|label| {
            // The checkbox's own label is under the control's box.
            label.bounds().top() >= control.top()
        }));
        assert_eq!(control.top(), field.top());
    });
}

#[gpui_kit::test]
fn rtl_mirrors_field_vertical_and_horizontal_layout_and_validation_icon(cx: &mut TestAppContext) {
    let measure = |cx: &mut TestAppContext, dir: gpui_kit::base::LayoutDirection| {
        cx.update(|cx| gpui_kit::base::LayoutDirection::set_global(dir, cx));
        let (v_win, _) = mount_field(cx, |field| {
            field
                .with_validation(FieldValidationState::Error, "Error message")
                .hint("Hint text")
        });
        let vertical = on(cx, v_win, |window, _| {
            (
                bounds_of(window, "profile"),
                bounds_of(window, part::LABEL),
                bounds_of(window, part::VALIDATION_MESSAGE),
                bounds_of(window, part::VALIDATION_MESSAGE_ICON),
            )
        });
        let (h_win, _) = mount_field(cx, |field| {
            field
                .horizontal()
                .with_validation(FieldValidationState::Warning, "Warn")
        });
        let horizontal = on(cx, h_win, |window, _| {
            (
                bounds_of(window, "profile"),
                bounds_of(window, part::LABEL),
                bounds_of(window, part::CONTROL),
                bounds_of(window, part::VALIDATION_MESSAGE),
                bounds_of(window, part::VALIDATION_MESSAGE_ICON),
            )
        });
        (vertical, horizontal)
    };

    let ((ltr_vf, ltr_vl, ltr_vm, ltr_vi), (ltr_hf, ltr_hl, ltr_hc, _, _)) =
        measure(cx, gpui_kit::base::LayoutDirection::Ltr);
    let ((rtl_vf, rtl_vl, rtl_vm, rtl_vi), (rtl_hf, rtl_hl, rtl_hc, rtl_hm, rtl_hi)) =
        measure(cx, gpui_kit::base::LayoutDirection::Rtl);

    // Vertical: label aligns to the right edge and validation icon sits on the right.
    assert_eq!(ltr_vl.left(), ltr_vf.left());
    assert_eq!(
        rtl_vl.right(),
        rtl_vf.right(),
        "vertical field label should align to the right edge in RTL"
    );
    assert_eq!(ltr_vi.left(), ltr_vm.left());
    assert_eq!(
        rtl_vi.right(),
        rtl_vm.right(),
        "validation icon should anchor to the right edge in RTL"
    );

    // Horizontal: label sits in the right-hand third, control in the left two thirds.
    assert_eq!(ltr_hl.left(), ltr_hf.left());
    assert!(ltr_hl.right() <= ltr_hc.left());
    assert!(
        rtl_hc.right() <= rtl_hl.left(),
        "horizontal field should place the label to the right of the control in RTL"
    );
    assert_eq!(rtl_hl.right(), rtl_hf.right());
    assert_eq!(rtl_hc.left(), rtl_hf.left());
    assert_eq!(rtl_hi.right(), rtl_hm.right());
}
