//! UI integration tests for [`fluent_components::Textarea`].

mod common;

use std::time::Duration;
use std::{
    cell::{Cell, OnceCell},
    rc::Rc,
};

use common::{PaintedBox, SMALL_WINDOW, bounds_of, mount, on, painted_boxes_within, reference};
use fluent_components::textarea::part;
use fluent_components::{
    Button, FluentSize, Input, Sizable as _, Textarea, TextareaAppearance, TextareaResize,
};
use fluent_theme::{FluentAppearance, FluentTheme};
use gpui_kit::base::FocusTrapElement as _;
use gpui_kit::base::input::{InputState, TextareaState};
use gpui_kit::base::test_support::ElementSnapshot;
use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Bounds, ElementId, Entity, IntoElement as _,
    ParentElement as _, Pixels, Role, ScrollDelta, Styled as _, TestAppContext, Window, div, point,
    px,
};

const SIZES: [(FluentSize, &str); 3] = [
    (FluentSize::Small, "small"),
    (FluentSize::Medium, "medium"),
    (FluentSize::Large, "large"),
];

const APPEARANCES: [(TextareaAppearance, &str); 5] = [
    (TextareaAppearance::Outline, "outline"),
    (TextareaAppearance::FilledDarker, "filled-darker"),
    (TextareaAppearance::FilledLighter, "filled-lighter"),
    (
        TextareaAppearance::FilledDarkerShadow,
        "filled-darker-shadow",
    ),
    (
        TextareaAppearance::FilledLighterShadow,
        "filled-lighter-shadow",
    ),
];

/// Editor states the view under test retains, created on its first render.
#[derive(Clone, Default)]
struct States(Rc<OnceCell<Vec<Entity<TextareaState>>>>);

impl States {
    fn retained(
        &self,
        count: usize,
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<Entity<TextareaState>> {
        self.0
            .get_or_init(|| {
                (0..count)
                    .map(|_| cx.new(|cx| TextareaState::new(window, cx)))
                    .collect()
            })
            .clone()
    }

    fn get(&self, ix: usize) -> Entity<TextareaState> {
        self.0.get().expect("the view has rendered")[ix].clone()
    }
}

/// The id the styled textarea gives its frame, which is how a test reaches it.
fn frame_id(state: &Entity<TextareaState>) -> ElementId {
    ("fluent-textarea", state.entity_id()).into()
}

fn is_focused(state: &Entity<TextareaState>, window: &Window, cx: &App) -> bool {
    state
        .read(cx)
        .presentation()
        .focus_handle()
        .is_focused(window)
}

/// Mounts one 240px-wide textarea built by `configure`.
fn mount_textarea(
    cx: &mut TestAppContext,
    configure: impl Fn(Textarea) -> Textarea + 'static,
) -> (AnyWindowHandle, Entity<TextareaState>) {
    let states = States::default();
    let window = mount(cx, SMALL_WINDOW, {
        let states = states.clone();
        move |window, cx| {
            let state = &states.retained(1, window, cx)[0];
            vec![
                configure(Textarea::new(state))
                    .w(px(240.))
                    .into_any_element(),
            ]
        }
    });
    (window, states.get(0))
}

#[gpui_kit::test]
fn textarea_spacing_scales_with_the_font_and_respects_explicit_height(cx: &mut TestAppContext) {
    for (size, height) in [
        (FluentSize::Small, 14.),
        (FluentSize::Medium, 16.),
        (FluentSize::Large, 19.),
    ] {
        let (_, state) = mount_textarea(cx, move |area| area.with_size(size));
        cx.update(|cx| assert_eq!(state.read(cx).line_height(), Some(px(height))));
    }
    let (_, state) = mount_textarea(cx, |area| area.line_height(px(26.)));
    cx.update(|cx| assert_eq!(state.read(cx).line_height(), Some(px(26.))));
}

#[gpui_kit::test]
fn clicking_focuses_the_textarea(cx: &mut TestAppContext) {
    let (window, state) = mount_textarea(cx, |textarea| textarea);

    on(cx, window, |window, cx| {
        assert!(!is_focused(&state, window, cx));
        window.click(frame_id(&state), cx);
        assert!(is_focused(&state, window, cx));
    });
}

#[gpui_kit::test]
fn typing_changes_the_value(cx: &mut TestAppContext) {
    let (window, state) = mount_textarea(cx, |textarea| textarea);

    on(cx, window, |window, cx| {
        assert_eq!(state.read(cx).value(), "");
        window.click(frame_id(&state), cx);
        window.input("Ada 中文", cx);
        assert_eq!(state.read(cx).value(), "Ada 中文");
        window.press("backspace", cx);
        assert_eq!(state.read(cx).value(), "Ada 中");
    });
}

// What makes it a textarea: Enter starts a line instead of leaving the field.
#[gpui_kit::test]
fn enter_starts_a_new_line(cx: &mut TestAppContext) {
    let (window, state) = mount_textarea(cx, |textarea| textarea);

    on(cx, window, |window, cx| {
        window.click(frame_id(&state), cx);
        window.input("one", cx);
        window.press("enter", cx);
        window.input("two", cx);
        assert_eq!(state.read(cx).value(), "one\ntwo");
        assert!(is_focused(&state, window, cx));
    });
}

#[gpui_kit::test]
fn tab_focuses_the_textarea_for_typing(cx: &mut TestAppContext) {
    let (window, state) = mount_textarea(cx, |textarea| textarea);

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert!(is_focused(&state, window, cx));
        window.input("Ada", cx);
        assert_eq!(state.read(cx).value(), "Ada");
    });
}

#[gpui_kit::test]
fn unfocused_textarea_takes_no_text(cx: &mut TestAppContext) {
    let (window, state) = mount_textarea(cx, |textarea| textarea);

    on(cx, window, |window, cx| {
        window.input("Ada", cx);
        assert_eq!(state.read(cx).value(), "");
    });
}

#[gpui_kit::test]
fn disabled_textarea_takes_no_text_after_a_click(cx: &mut TestAppContext) {
    let (window, state) = mount_textarea(cx, |textarea| textarea);

    on(cx, window, |window, cx| {
        state.update(cx, |state, cx| state.set_disabled(true, cx));
        window.render_frame(cx);
        window.click(frame_id(&state), cx);
        window.input("Ada", cx);
        assert_eq!(state.read(cx).value(), "");
    });
}

#[gpui_kit::test]
fn disabled_textarea_takes_no_text_when_handed_focus(cx: &mut TestAppContext) {
    let (window, state) = mount_textarea(cx, |textarea| textarea);

    on(cx, window, |window, cx| {
        state.update(cx, |state, cx| state.set_disabled(true, cx));
        window.render_frame(cx);
        // The strongest attempt available: hand the editor focus directly.
        let focus = state.read(cx).presentation().focus_handle().clone();
        focus.focus(window, cx);
        window.input("Ada", cx);
        window.press("backspace", cx);
        assert_eq!(state.read(cx).value(), "");
    });
}

// A disabled textarea is not a tab stop: its editor is out of the tree.
#[gpui_kit::test]
fn tab_passes_a_disabled_textarea_by(cx: &mut TestAppContext) {
    let states = States::default();
    let window = mount(cx, SMALL_WINDOW, {
        let states = states.clone();
        move |window, cx| {
            states
                .retained(2, window, cx)
                .iter()
                .map(|state| Textarea::new(state).into_any_element())
                .collect()
        }
    });
    let (first, second) = (states.get(0), states.get(1));

    on(cx, window, |window, cx| {
        first.update(cx, |state, cx| state.set_disabled(true, cx));
        window.render_frame(cx);
        window.press("tab", cx);
        assert!(!is_focused(&first, window, cx));
        assert!(is_focused(&second, window, cx));
    });
}

/// A form of three stops: a button, a textarea, a button. The buttons are
/// found by their ids, `before` and `after`.
fn mount_between_buttons(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<TextareaState>) {
    mount_form(cx, TextareaResize::None)
}

fn mount_form(
    cx: &mut TestAppContext,
    resize: TextareaResize,
) -> (AnyWindowHandle, Entity<TextareaState>) {
    let states = States::default();
    let window = mount(cx, SMALL_WINDOW, {
        let states = states.clone();
        move |window, cx| {
            let state = &states.retained(1, window, cx)[0];
            vec![
                Button::new("before").label("Before").into_any_element(),
                Textarea::new(state)
                    .with_resize(resize)
                    .w(px(240.))
                    .into_any_element(),
                Button::new("after").label("After").into_any_element(),
            ]
        }
    });
    (window, states.get(0))
}

/// Which of the form's three stops holds the keyboard focus.
fn stop(state: &Entity<TextareaState>, window: &Window, cx: &App) -> &'static str {
    let mut focused = Vec::new();
    if is_focused(state, window, cx) {
        focused.push("textarea");
    }
    for button in ["before", "after"] {
        if window.find(button).focused() == Some(true) {
            focused.push(button);
        }
    }
    assert!(
        focused.len() <= 1,
        "several stops report focus: {focused:?}"
    );
    focused.pop().unwrap_or("<nothing>")
}

// Audit finding 19. Tab and Shift+Tab move the focus, as they do in a native
// textarea and in Fluent UI React's; neither is typed, and neither indents.
#[gpui_kit::test]
fn tab_and_shift_tab_leave_a_textarea_without_changing_its_text(cx: &mut TestAppContext) {
    let (window, state) = mount_between_buttons(cx);
    // Indented lines, which an outdent would change.
    let text = "\tAda\n\tLovelace";

    on(cx, window, |window, cx| {
        state.update(cx, |state, cx| state.set_value(text, window, cx));
        window.render_frame(cx);
        window.click(frame_id(&state), cx);
        assert_eq!(stop(&state, window, cx), "textarea");

        window.press("tab", cx);
        assert_eq!(stop(&state, window, cx), "after");
        assert_eq!(state.read(cx).value(), text);

        window.press("shift-tab", cx);
        assert_eq!(stop(&state, window, cx), "textarea");
        window.press("shift-tab", cx);
        assert_eq!(stop(&state, window, cx), "before");
        assert_eq!(state.read(cx).value(), text);

        window.press("tab", cx);
        assert_eq!(stop(&state, window, cx), "textarea");
        assert_eq!(state.read(cx).value(), text);
    });
}

// With every line selected Base's Tab indents the block and its Shift+Tab
// outdents it. Here they still only move the focus.
#[gpui_kit::test]
fn tab_does_not_indent_a_selection(cx: &mut TestAppContext) {
    let (window, state) = mount_between_buttons(cx);
    let text = "\tAda\n\tLovelace";
    let select_all = if cfg!(target_os = "macos") {
        "cmd-a"
    } else {
        "ctrl-a"
    };

    on(cx, window, |window, cx| {
        state.update(cx, |state, cx| state.set_value(text, window, cx));
        window.render_frame(cx);
        window.click(frame_id(&state), cx);
        window.press(select_all, cx);
        window.press("shift-tab", cx);
        assert_eq!(stop(&state, window, cx), "before");
        assert_eq!(state.read(cx).value(), text);

        window.press("tab", cx);
        window.press(select_all, cx);
        window.press("tab", cx);
        assert_eq!(stop(&state, window, cx), "after");
        assert_eq!(state.read(cx).value(), text);
    });
}

// The keys a textarea keeps are untouched by giving Tab away.
#[gpui_kit::test]
fn a_textarea_tabbed_into_still_types_and_breaks_lines(cx: &mut TestAppContext) {
    let (window, state) = mount_between_buttons(cx);

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        window.press("tab", cx);
        assert_eq!(stop(&state, window, cx), "textarea");
        window.input("Ada", cx);
        window.press("enter", cx);
        window.input("Lovelace", cx);
        assert_eq!(state.read(cx).value(), "Ada\nLovelace");
        window.press("shift-left", cx);
        window.press("backspace", cx);
        assert_eq!(state.read(cx).value(), "Ada\nLovelac");
    });
}

#[gpui_kit::test]
fn tab_passes_a_disabled_textarea_between_two_stops(cx: &mut TestAppContext) {
    let (window, state) = mount_between_buttons(cx);

    on(cx, window, |window, cx| {
        state.update(cx, |state, cx| {
            state.set_value("Ada", window, cx);
            state.set_disabled(true, cx);
        });
        window.render_frame(cx);
        window.press("tab", cx);
        assert_eq!(stop(&state, window, cx), "before");
        window.press("tab", cx);
        assert_eq!(stop(&state, window, cx), "after");
        window.press("shift-tab", cx);
        assert_eq!(stop(&state, window, cx), "before");
        assert_eq!(state.read(cx).value(), "Ada");
    });
}

#[gpui_kit::test]
fn tab_and_shift_tab_leave_a_readonly_textarea(cx: &mut TestAppContext) {
    let (window, state) = mount_between_buttons(cx);

    on(cx, window, |window, cx| {
        state.update(cx, |state, cx| {
            state.set_value("\tAda", window, cx);
            state.set_readonly(true, cx);
        });
        window.render_frame(cx);
        window.click(frame_id(&state), cx);
        window.press("tab", cx);
        assert_eq!(stop(&state, window, cx), "after");
        window.press("shift-tab", cx);
        window.press("shift-tab", cx);
        assert_eq!(stop(&state, window, cx), "before");
        assert_eq!(state.read(cx).value(), "\tAda");
    });
}

// Tab leaves a textarea the way it leaves any other control: through the
// window root's traversal, which keeps the focus inside a focus trap. A
// textarea that is the last stop of a dialog must not let Tab out of it.
#[gpui_kit::test]
fn tab_from_a_textarea_stays_inside_a_focus_trap(cx: &mut TestAppContext) {
    let states = States::default();
    let trap = Rc::new(OnceCell::new());
    let window = mount(cx, SMALL_WINDOW, {
        let states = states.clone();
        move |window, cx| {
            let state = &states.retained(1, window, cx)[0];
            let trap = trap.get_or_init(|| cx.focus_handle()).clone();
            vec![
                Button::new("before").label("Before").into_any_element(),
                div()
                    .flex()
                    .flex_col()
                    .child(Button::new("inside").label("Inside"))
                    .child(Textarea::new(state).w(px(240.)))
                    .focus_trap("trap", &trap)
                    .into_any_element(),
                Button::new("after").label("After").into_any_element(),
            ]
        }
    });
    let state = states.get(0);
    let inside = |window: &Window| window.find("inside").focused() == Some(true);

    on(cx, window, |window, cx| {
        window.click(frame_id(&state), cx);
        window.input("Ada", cx);
        window.press("tab", cx);
        assert!(inside(window), "Tab went round to the trap's first stop");
        window.press("tab", cx);
        assert!(is_focused(&state, window, cx));
        window.press("shift-tab", cx);
        assert!(inside(window));
        window.press("shift-tab", cx);
        assert!(is_focused(&state, window, cx), "Shift+Tab went round too");
        assert_eq!(state.read(cx).value(), "Ada");
    });
}

#[gpui_kit::test]
fn disabling_keeps_the_value_and_enabling_restores_editing(cx: &mut TestAppContext) {
    let (window, state) = mount_textarea(cx, |textarea| textarea);

    on(cx, window, |window, cx| {
        window.click(frame_id(&state), cx);
        window.input("Ada", cx);

        state.update(cx, |state, cx| state.set_disabled(true, cx));
        window.render_frame(cx);
        window.input("!", cx);
        assert_eq!(state.read(cx).value(), "Ada");

        state.update(cx, |state, cx| state.set_disabled(false, cx));
        window.render_frame(cx);
        window.click(frame_id(&state), cx);
        window.input("!", cx);
        assert_eq!(state.read(cx).value(), "Ada!");
    });
}

// A read-only textarea can be focused, so its text can be selected and read,
// and cannot be changed.
#[gpui_kit::test]
fn readonly_textarea_takes_focus_and_no_text(cx: &mut TestAppContext) {
    let (window, state) = mount_textarea(cx, |textarea| textarea);

    on(cx, window, |window, cx| {
        state.update(cx, |state, cx| {
            state.set_value("Ada", window, cx);
            state.set_readonly(true, cx);
        });
        window.render_frame(cx);
        window.click(frame_id(&state), cx);
        assert!(is_focused(&state, window, cx));
        window.input("!", cx);
        window.press("backspace", cx);
        assert_eq!(state.read(cx).value(), "Ada");
    });
}

#[gpui_kit::test]
fn every_appearance_and_an_invalid_textarea_accept_typing(cx: &mut TestAppContext) {
    for (appearance, name) in APPEARANCES {
        let (window, state) = mount_textarea(cx, move |textarea| {
            textarea.with_appearance(appearance).invalid(true)
        });
        on(cx, window, |window, cx| {
            window.click(frame_id(&state), cx);
            window.input("Ada", cx);
            assert_eq!(state.read(cx).value(), "Ada", "{name}");
        });
    }
}

// ---------------------------------------------------------------------------
// Accessibility.
// ---------------------------------------------------------------------------

const ROLE: Role = Role::MultilineTextInput;

/// An enabled field's semantics are on the editor, which holds the keyboard
/// focus, and a disabled field's are on the frame. Either way there must be
/// exactly one, so this is also the check that the frame and the editor are
/// not both announced.
fn field(window: &Window) -> ElementSnapshot {
    let mut fields = window.find_all_by_role(ROLE);
    assert_eq!(fields.len(), 1, "expected one {ROLE:?}: {fields:?}");
    fields.remove(0)
}

#[gpui_kit::test]
fn textarea_is_a_multiline_text_field_with_its_label(cx: &mut TestAppContext) {
    let (window, _) = mount_textarea(cx, |textarea| textarea.accessibility_label("Notes"));

    on(cx, window, |window, _| {
        assert_eq!(field(window).label(), Some("Notes"));
        assert_eq!(window.find_by_label("Notes").role(), Some(ROLE));
        assert!(window.find_all_by_role(Role::TextInput).is_empty());
    });
}

// The field assistive technology is given is the element that holds the
// keyboard focus, so a screen reader following focus lands on it.
#[gpui_kit::test]
fn exposed_field_is_the_one_that_takes_focus(cx: &mut TestAppContext) {
    let (window, state) = mount_textarea(cx, |textarea| textarea.accessibility_label("Notes"));

    on(cx, window, |window, cx| {
        assert_eq!(field(window).focused(), Some(false));
        window.click(frame_id(&state), cx);
        assert_eq!(field(window).focused(), Some(true));
        // The frame is layout only.
        assert_eq!(window.find(frame_id(&state)).role(), None);
    });
}

#[gpui_kit::test]
fn typed_text_is_exposed_as_the_value(cx: &mut TestAppContext) {
    let (window, state) = mount_textarea(cx, |textarea| textarea.accessibility_label("Notes"));

    on(cx, window, |window, cx| {
        assert_eq!(field(window).value(), Some(""));
        window.click(frame_id(&state), cx);
        window.input("one", cx);
        window.press("enter", cx);
        window.input("two", cx);
        assert_eq!(field(window).value(), Some("one\ntwo"));

        // A value the owner sets is exposed the same way.
        state.update(cx, |state, cx| state.set_value("Grace", window, cx));
        window.render_frame(cx);
        assert_eq!(field(window).value(), Some("Grace"));
    });
}

// A field nobody named is named by its placeholder, as a browser names one,
// and a name the application gives wins.
#[gpui_kit::test]
fn placeholder_is_exposed_and_names_an_unnamed_field(cx: &mut TestAppContext) {
    let (window, state) = mount_textarea(cx, |textarea| textarea);

    on(cx, window, |window, cx| {
        assert_eq!(field(window).label(), None);
        assert_eq!(field(window).placeholder(), None);

        state.update(cx, |state, cx| {
            state.set_placeholder("Anything else?", window, cx)
        });
        window.render_frame(cx);
        let field = field(window);
        assert_eq!(field.placeholder(), Some("Anything else?"));
        assert_eq!(field.label(), Some("Anything else?"));
    });

    let (window, state) = mount_textarea(cx, |textarea| textarea.accessibility_label("Notes"));
    on(cx, window, |window, cx| {
        state.update(cx, |state, cx| {
            state.set_placeholder("Anything else?", window, cx)
        });
        window.render_frame(cx);
        let field = field(window);
        assert_eq!(field.placeholder(), Some("Anything else?"));
        assert_eq!(field.label(), Some("Notes"));
    });
}

// A disabled field leaves the editor out of the tree, so the frame has to say
// everything the editor did.
#[gpui_kit::test]
fn disabled_textarea_keeps_its_role_name_and_value(cx: &mut TestAppContext) {
    let (window, state) = mount_textarea(cx, |textarea| textarea.accessibility_label("Notes"));

    on(cx, window, |window, cx| {
        window.click(frame_id(&state), cx);
        window.input("Ada", cx);
        state.update(cx, |state, cx| {
            state.set_placeholder("Anything else?", window, cx);
            state.set_disabled(true, cx);
        });
        window.render_frame(cx);

        let disabled = field(window);
        assert_eq!(disabled.label(), Some("Notes"));
        assert_eq!(disabled.placeholder(), Some("Anything else?"));
        assert_eq!(disabled.value(), Some("Ada"));
        assert_eq!(disabled.disabled(), Some(true));
        assert_eq!(disabled.bounds(), window.find(frame_id(&state)).bounds());

        state.update(cx, |state, cx| state.set_disabled(false, cx));
        window.render_frame(cx);
        let enabled = field(window);
        assert_eq!(enabled.value(), Some("Ada"));
        assert_ne!(enabled.disabled(), Some(true));
    });
}

// ---------------------------------------------------------------------------
// The focus underline.
// ---------------------------------------------------------------------------

/// The focus underline the last frame painted in a textarea: the one box
/// there with Fluent's thick stroke along its bottom.
fn underline(window: &Window, state: &Entity<TextareaState>) -> Option<PaintedBox> {
    let frame = bounds_of(window, frame_id(state));
    painted_boxes_within(window, frame)
        .into_iter()
        .find(|painted| painted.border_widths[2] == px(2.))
}

/// The duration of the underline's growth and of its withdrawal, as the
/// reference's motion record has them.
const UNDERLINE_IN: Duration = Duration::from_millis(200);
const UNDERLINE_OUT: Duration = Duration::from_millis(50);

/// Moves the app's clock on and draws the frame that follows.
fn advance(cx: &mut TestAppContext, window: AnyWindowHandle, duration: Duration) {
    cx.executor().advance_clock(duration);
    on(cx, window, |window, cx| window.render_frame(cx));
}

#[gpui_kit::test]
fn underline_grows_from_the_centre_when_the_textarea_takes_focus(cx: &mut TestAppContext) {
    let (window, state) = mount_textarea(cx, |textarea| textarea);
    let frame = on(cx, window, |window, cx| {
        assert!(underline(window, &state).is_none(), "at rest");
        window.click(frame_id(&state), cx);
        window.render_frame(cx);
        bounds_of(window, frame_id(&state))
    });

    // Part of the way through, it is narrower than the frame and centred.
    advance(cx, window, UNDERLINE_IN / 2);
    on(cx, window, |window, _| {
        let part_way = underline(window, &state).expect("an underline, growing");
        assert!(part_way.bounds.size.width > px(0.));
        assert!(part_way.bounds.size.width < frame.size.width);
        let (left, right) = (
            part_way.bounds.left() - frame.left(),
            frame.right() - part_way.bounds.right(),
        );
        assert!(
            (left - right).abs() < px(0.01),
            "{left:?} against {right:?}"
        );
        assert_eq!(part_way.bounds.bottom(), frame.bottom());
    });

    advance(cx, window, UNDERLINE_IN / 2);
    on(cx, window, |window, _| {
        let whole = underline(window, &state).expect("an underline");
        assert_eq!(whole.bounds, frame);
    });
}

#[gpui_kit::test]
fn underline_withdraws_quickly_when_the_textarea_loses_focus(cx: &mut TestAppContext) {
    let (window, state) = mount_textarea(cx, |textarea| textarea);
    on(cx, window, |window, cx| {
        window.click(frame_id(&state), cx);
        window.render_frame(cx);
    });
    advance(cx, window, UNDERLINE_IN);
    let frame = on(cx, window, |window, cx| {
        let frame = bounds_of(window, frame_id(&state));
        assert_eq!(
            underline(window, &state).map(|whole| whole.bounds),
            Some(frame)
        );
        window.blur(cx);
        window.render_frame(cx);
        frame
    });

    advance(cx, window, UNDERLINE_OUT / 2);
    on(cx, window, |window, _| {
        let part_way = underline(window, &state).expect("an underline, withdrawing");
        assert!(part_way.bounds.size.width < frame.size.width);
    });

    advance(cx, window, UNDERLINE_OUT / 2);
    on(cx, window, |window, _| {
        assert!(underline(window, &state).is_none(), "withdrawn");
    });
}

#[gpui_kit::test]
fn underline_does_not_animate_under_reduced_motion(cx: &mut TestAppContext) {
    let (window, state) = mount_textarea(cx, |textarea| textarea);
    cx.update(|cx| cx.set_reduce_motion(true));

    on(cx, window, |window, cx| {
        let frame = bounds_of(window, frame_id(&state));
        window.click(frame_id(&state), cx);
        window.render_frame(cx);
        // Whole in the first frame, with the clock where it was.
        assert_eq!(
            underline(window, &state).map(|whole| whole.bounds),
            Some(frame)
        );

        window.blur(cx);
        window.render_frame(cx);
        assert!(underline(window, &state).is_none());
    });
}

// ---------------------------------------------------------------------------
// Resizing.
// ---------------------------------------------------------------------------

fn part_bounds(window: &Window, state: &Entity<TextareaState>, id: &'static str) -> Bounds<Pixels> {
    let frame = bounds_of(window, frame_id(state));
    window
        .find_all(id)
        .into_iter()
        .map(|found| found.bounds())
        .find(|bounds| frame.contains(&bounds.center()))
        .unwrap_or_else(|| panic!("the textarea has no `{id}`"))
}

/// Drags a textarea's grip by `by`, and returns how much wider the frame and
/// how much taller the textarea box became.
fn drag_grip(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    state: &Entity<TextareaState>,
    by: (f32, f32),
) -> (Pixels, Pixels) {
    on(cx, window, |window, cx| {
        let before = (
            bounds_of(window, frame_id(state)).size.width,
            part_bounds(window, state, part::TEXTAREA).size.height,
        );
        let grip = part_bounds(window, state, part::RESIZE_GRIP).center();
        window.drag(grip, grip + point(px(by.0), px(by.1)), cx);
        window.render_frame(cx);
        (
            bounds_of(window, frame_id(state)).size.width - before.0,
            part_bounds(window, state, part::TEXTAREA).size.height - before.1,
        )
    })
}

#[gpui_kit::test]
fn textarea_has_a_grip_only_when_it_can_be_resized(cx: &mut TestAppContext) {
    let (window, _) = mount_textarea(cx, |textarea| textarea);
    on(cx, window, |window, _| {
        assert!(window.try_find(part::RESIZE_GRIP).is_none());
    });

    for resize in [
        TextareaResize::Both,
        TextareaResize::Horizontal,
        TextareaResize::Vertical,
    ] {
        let (window, state) = mount_textarea(cx, move |textarea| textarea.with_resize(resize));
        on(cx, window, |window, cx| {
            // In the bottom corner of the textarea box.
            let area = part_bounds(window, &state, part::TEXTAREA);
            let grip = part_bounds(window, &state, part::RESIZE_GRIP);
            assert_eq!(grip.bottom_right(), area.bottom_right(), "{resize:?}");

            // A disabled textarea cannot be resized either.
            state.update(cx, |state, cx| state.set_disabled(true, cx));
            window.render_frame(cx);
            assert!(window.try_find(part::RESIZE_GRIP).is_none(), "{resize:?}");
        });
    }
}

#[gpui_kit::test]
fn only_enabled_grips_add_a_stop_after_the_editor(cx: &mut TestAppContext) {
    let (window, state) = mount_form(cx, TextareaResize::Both);
    on(cx, window, |window, cx| {
        window.click(frame_id(&state), cx);
        window.press("tab", cx);
        let grip = window.find_by_label("Resize textarea");
        assert_eq!(grip.role(), Some(Role::Splitter));
        assert_eq!(grip.focused(), Some(true));
        window.press("tab", cx);
        assert_eq!(stop(&state, window, cx), "after");
        window.press("shift-tab", cx);
        assert_eq!(window.find(part::RESIZE_GRIP).focused(), Some(true));
        window.press("shift-tab", cx);
        assert!(is_focused(&state, window, cx));
        window.press("shift-tab", cx);
        state.update(cx, |state, cx| state.set_disabled(true, cx));
        window.render_frame(cx);
        window.press("tab", cx);
        assert_eq!(stop(&state, window, cx), "after");
    });
}

#[gpui_kit::test]
fn arrows_edit_text_or_resize_only_the_enabled_axes(cx: &mut TestAppContext) {
    for (resize, width, height) in [
        (TextareaResize::Horizontal, 256., 52.),
        (TextareaResize::Vertical, 240., 68.),
        (TextareaResize::Both, 256., 68.),
    ] {
        let (window, state) = mount_textarea(cx, move |t| {
            t.accessibility_label("Notes").with_resize(resize)
        });
        on(cx, window, |window, cx| {
            window.press("tab", cx);
            window.input("ac", cx);
            window.press("left", cx);
            window.input("b", cx);
            window.press("tab", cx);
            assert_eq!(window.find_by_label("Resize Notes").focused(), Some(true));
            for key in ["shift-right", "right", "down"] {
                window.press(key, cx);
                window.render_frame(cx);
            }
            assert_eq!(
                bounds_of(window, frame_id(&state)).size.width,
                px(width),
                "{resize:?}"
            );
            assert_eq!(
                part_bounds(window, &state, part::TEXTAREA).size.height,
                px(height),
                "{resize:?}"
            );
            assert_eq!(state.read(cx).value(), "abc");
        });
    }
}

#[gpui_kit::test]
fn rtl_arrows_and_drag_share_size_and_limits(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::base::LayoutDirection::set_global(gpui_kit::base::LayoutDirection::Rtl, cx)
    });
    let (window, state) = mount_textarea(cx, |t| t.with_resize(TextareaResize::Both));
    drag_grip(cx, window, &state, (195., 200.));
    on(cx, window, |window, cx| {
        window.click(frame_id(&state), cx);
        window.press("tab", cx);
        for (key, width, height) in [
            ("right", 41., 252.),
            ("down", 41., 260.),
            ("left", 57., 260.),
            ("up", 57., 244.),
        ] {
            window.press(key, cx);
            window.render_frame(cx);
            assert_eq!(
                bounds_of(window, frame_id(&state)).size.width,
                px(width),
                "{key}"
            );
            assert_eq!(
                part_bounds(window, &state, part::TEXTAREA).size.height,
                px(height),
                "{key}"
            );
        }
    });
    drag_grip(cx, window, &state, (0., -190.));
    on(cx, window, |window, cx| {
        window.press("up", cx);
        window.render_frame(cx);
        assert_eq!(
            part_bounds(window, &state, part::TEXTAREA).size.height,
            px(52.)
        );
    });
}

#[gpui_kit::test]
fn dragging_the_grip_resizes_along_the_axes_it_is_set_to(cx: &mut TestAppContext) {
    for (resize, expected) in [
        (TextareaResize::Both, (px(40.), px(30.))),
        (TextareaResize::Horizontal, (px(40.), px(0.))),
        (TextareaResize::Vertical, (px(0.), px(30.))),
    ] {
        let (window, state) = mount_textarea(cx, move |textarea| textarea.with_resize(resize));
        assert_eq!(
            drag_grip(cx, window, &state, (40., 30.)),
            expected,
            "{resize:?}"
        );
        // A second drag starts from where the first left it.
        assert_eq!(
            drag_grip(cx, window, &state, (-10., -10.)),
            (
                if expected.0 > px(0.) {
                    px(-10.)
                } else {
                    px(0.)
                },
                if expected.1 > px(0.) {
                    px(-10.)
                } else {
                    px(0.)
                },
            ),
            "{resize:?}, dragged back"
        );
    }
}

// The grip is not the text: taking hold of it neither focuses the field nor
// moves the caret.
#[gpui_kit::test]
fn dragging_the_grip_does_not_focus_the_textarea(cx: &mut TestAppContext) {
    let (window, state) = mount_textarea(cx, |textarea| textarea.with_resize(TextareaResize::Both));
    drag_grip(cx, window, &state, (20., 20.));
    on(cx, window, |window, cx| {
        assert!(!is_focused(&state, window, cx));
        assert_ne!(window.find(part::RESIZE_GRIP).focused(), Some(true));
        window.click(frame_id(&state), cx);
        assert!(is_focused(&state, window, cx));
    });
    drag_grip(cx, window, &state, (10., 10.));
    on(cx, window, |window, cx| {
        assert!(is_focused(&state, window, cx));
    });
}

#[gpui_kit::test]
fn repeated_arrows_replace_the_styled_height(cx: &mut TestAppContext) {
    let (window, state) =
        mount_textarea(cx, |t| t.h(px(120.)).with_resize(TextareaResize::Vertical));
    on(cx, window, |window, cx| {
        window.press("tab", cx);
        window.press("tab", cx);
        for expected in [152., 184.] {
            window.press("down", cx);
            window.press("down", cx);
            window.render_frame(cx);
            assert_eq!(
                bounds_of(window, frame_id(&state)).size.height,
                px(expected)
            );
        }
    });
}

// Fluent bounds the textarea's height by its size: the reference's
// `min-height` and `max-height`.
#[gpui_kit::test]
fn a_drag_keeps_the_height_inside_the_reference_limits(cx: &mut TestAppContext) {
    for (size, name) in SIZES {
        let limits = reference()
            .case(&format!("textarea/outline/{name}/value/rest"))
            .part("textarea");
        let (window, state) = mount_textarea(cx, move |textarea| {
            textarea
                .with_size(size)
                .with_resize(TextareaResize::Vertical)
        });

        drag_grip(cx, window, &state, (0., 400.));
        on(cx, window, |window, _| {
            assert_eq!(
                part_bounds(window, &state, part::TEXTAREA).size.height,
                limits.length("maxHeight"),
                "{name}, dragged far down"
            );
        });

        drag_grip(cx, window, &state, (0., -400.));
        on(cx, window, |window, _| {
            assert_eq!(
                part_bounds(window, &state, part::TEXTAREA).size.height,
                limits.length("minHeight"),
                "{name}, dragged far up"
            );
        });
    }
}

// ---------------------------------------------------------------------------
// Layout contract, against `reference/manifests/textarea.json`.
// ---------------------------------------------------------------------------

/// Mounts one textarea of each size in `appearance`, at the width the
/// reference's has.
fn mount_reference_sizes(
    cx: &mut TestAppContext,
    appearance: TextareaAppearance,
    appearance_name: &'static str,
) -> (AnyWindowHandle, States) {
    let states = States::default();
    let window = mount(cx, SMALL_WINDOW, {
        let states = states.clone();
        move |window, cx| {
            states
                .retained(SIZES.len(), window, cx)
                .iter()
                .zip(SIZES)
                .map(|(state, (size, size_name))| {
                    let expected = reference().case(&format!(
                        "textarea/{appearance_name}/{size_name}/value/rest"
                    ));
                    Textarea::new(state)
                        .with_appearance(appearance)
                        .with_size(size)
                        .w(expected.rendered().width)
                        .into_any_element()
                })
                .collect()
        }
    });
    (window, states)
}

#[gpui_kit::test]
fn textarea_boxes_match_reference_in_every_appearance_and_size(cx: &mut TestAppContext) {
    for (appearance, appearance_name) in APPEARANCES {
        let (window, states) = mount_reference_sizes(cx, appearance, appearance_name);

        on(cx, window, |window, _| {
            for (ix, (_, size_name)) in SIZES.iter().enumerate() {
                let state = states.get(ix);
                let name = format!("textarea/{appearance_name}/{size_name}/value/rest");
                let expected = reference().case(&name);
                let frame = bounds_of(window, frame_id(&state));
                assert_eq!(frame.size, expected.rendered(), "{name}");

                let area = expected.part("textarea");
                let found = part_bounds(window, &state, part::TEXTAREA);
                assert_eq!(found.size, area.rendered(), "{name}, the textarea box");
                assert_eq!(
                    Some(found.origin - frame.origin),
                    area.offset(),
                    "{name}, where the textarea box is"
                );
            }
        });
    }
}

// The reference's padding is the `<textarea>`'s own, inside the root's border.
#[gpui_kit::test]
fn text_insets_match_reference_at_every_size(cx: &mut TestAppContext) {
    let (window, states) = mount_reference_sizes(cx, TextareaAppearance::Outline, "outline");

    on(cx, window, |window, cx| {
        for (ix, (_, size_name)) in SIZES.iter().enumerate() {
            let state = states.get(ix);
            let root = reference().case(&format!("textarea/outline/{size_name}/value/rest"));
            let area = root.part("textarea");
            let frame = bounds_of(window, frame_id(&state));
            let text = state.read(cx).input_bounds();
            assert_eq!(
                (
                    text.left() - frame.left(),
                    text.top() - frame.top(),
                    frame.right() - text.right(),
                ),
                (
                    root.length("borderLeftWidth") + area.length("paddingLeft"),
                    root.length("borderTopWidth") + area.length("paddingTop"),
                    root.length("borderRightWidth") + area.length("paddingRight"),
                ),
                "{size_name} textarea text inset (left, top, right)"
            );
        }
    });
}

// A textarea nobody has sized is as wide as an input nobody has sized, so the
// two line up in a form. The reference's own width is a browser's twenty
// columns, which is not that.
#[gpui_kit::test]
fn unsized_textarea_is_as_wide_as_an_unsized_input(cx: &mut TestAppContext) {
    let areas = States::default();
    let inputs: Rc<OnceCell<Vec<Entity<InputState>>>> = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let (areas, inputs) = (areas.clone(), inputs.clone());
        move |window, cx| {
            let areas = areas.retained(SIZES.len(), window, cx);
            let inputs = inputs
                .get_or_init(|| {
                    SIZES
                        .iter()
                        .map(|_| cx.new(|cx| InputState::new(window, cx)))
                        .collect()
                })
                .clone();
            SIZES
                .iter()
                .enumerate()
                .flat_map(|(ix, (size, _))| {
                    [
                        Textarea::new(&areas[ix])
                            .with_size(*size)
                            .into_any_element(),
                        Input::new(&inputs[ix]).with_size(*size).into_any_element(),
                    ]
                })
                .collect()
        }
    });

    on(cx, window, |window, cx| {
        for (ix, (_, size_name)) in SIZES.iter().enumerate() {
            let input: ElementId = (
                "fluent-input",
                inputs.get().expect("rendered")[ix].entity_id(),
            )
                .into();
            let area = areas.get(ix);
            assert_eq!(
                bounds_of(window, frame_id(&area)).size.width,
                bounds_of(window, input).size.width,
                "{size_name}"
            );
            // And it still has a text area to click into.
            window.click(frame_id(&area), cx);
            assert!(is_focused(&area, window, cx), "{size_name}");
        }
    });
}

// `on_change` is told the whole new text on every edit; an id names the
// frame.
#[gpui_kit::test]
fn on_change_is_told_each_new_value_and_an_id_names_the_frame(cx: &mut TestAppContext) {
    let heard: Rc<std::cell::RefCell<Vec<String>>> = Rc::default();
    let (window, state) = mount_textarea(cx, {
        let heard = heard.clone();
        move |textarea| {
            let heard = heard.clone();
            textarea
                .id("notes")
                .on_change(move |value, _, _| heard.borrow_mut().push(value.to_string()))
        }
    });

    on(cx, window, |window, cx| {
        assert!(window.try_find(frame_id(&state)).is_none());
        window.click("notes", cx);
        assert!(is_focused(&state, window, cx));
    });
    // The state's events are delivered when the update that caused them
    // ends, so each edit is an update of its own.
    on(cx, window, |window, cx| window.input("a", cx));
    on(cx, window, |window, cx| window.press("enter", cx));
    on(cx, window, |window, cx| window.input("b", cx));
    assert_eq!(*heard.borrow(), ["a", "a\n", "a\nb"]);
}

#[gpui_kit::test]
fn rtl_moves_textarea_resize_grip_to_bottom_left_and_drag_left_widens(cx: &mut TestAppContext) {
    let (window, state) = mount_textarea(cx, |textarea| textarea.with_resize(TextareaResize::Both));
    cx.update(|cx| {
        gpui_kit::base::LayoutDirection::set_global(gpui_kit::base::LayoutDirection::Rtl, cx)
    });
    on(cx, window, |window, cx| window.render_frame(cx));

    on(cx, window, |window, _| {
        let area = part_bounds(window, &state, part::TEXTAREA);
        let grip = part_bounds(window, &state, part::RESIZE_GRIP);
        assert_eq!(
            grip.bottom_left(),
            area.bottom_left(),
            "RTL grip should sit at bottom-left corner"
        );
    });

    // Dragging the bottom-left grip leftward (-40px) widens the textarea by 40px,
    // and dragging downward (+30px) increases height by 30px.
    assert_eq!(
        drag_grip(cx, window, &state, (-40., 30.)),
        (px(40.), px(30.))
    );
    // Dragging rightward (+10px) narrows it by 10px.
    assert_eq!(
        drag_grip(cx, window, &state, (10., -10.)),
        (px(-10.), px(-10.))
    );
}

// Two Textareas sharing one state in one parent keep their own on_change.
#[gpui_kit::test]
fn two_textareas_sharing_a_state_both_hear_on_change(cx: &mut TestAppContext) {
    let h1 = Rc::new(Cell::new(0));
    let h2 = Rc::new(Cell::new(0));
    let state_slot: Rc<OnceCell<Entity<TextareaState>>> = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let h1 = h1.clone();
        let h2 = h2.clone();
        let state_slot = state_slot.clone();
        move |window, cx| {
            let state = state_slot
                .get_or_init(|| cx.new(|cx| TextareaState::new(window, cx)))
                .clone();
            let h1 = h1.clone();
            let h2 = h2.clone();
            vec![
                Textarea::new(&state)
                    .id("ta-1")
                    .on_change(move |_, _, _| h1.set(h1.get() + 1))
                    .into_any_element(),
                Textarea::new(&state)
                    .id("ta-2")
                    .on_change(move |_, _, _| h2.set(h2.get() + 1))
                    .into_any_element(),
            ]
        }
    });
    let state = state_slot.get().unwrap().clone();
    on(cx, window, |window, cx| {
        state.update(cx, |state, cx| state.insert("x", window, cx));
    });
    assert_eq!((h1.get(), h2.get()), (1, 1));
}

#[gpui_kit::test]
fn composing_blocks_tab_and_escape_without_leaving_and_shift_arrows_still_select(
    cx: &mut TestAppContext,
) {
    use gpui_kit::base::actions::Cancel;
    use gpui_kit::test::TestInput;
    use gpui_kit::{ElementInputHandler, InteractiveElement as _};
    use std::cell::Cell;

    let states = States::default();
    let cancels = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let (states, cancels) = (states.clone(), cancels.clone());
        move |window, cx| {
            let state = &states.retained(1, window, cx)[0];
            let cancels = cancels.clone();
            vec![
                Button::new("before").label("Before").into_any_element(),
                div()
                    .on_action(move |_: &Cancel, _, _| cancels.set(cancels.get() + 1))
                    .child(Textarea::new(state).w(px(240.)))
                    .into_any_element(),
                Button::new("after").label("After").into_any_element(),
            ]
        }
    });
    let state = states.get(0);
    on(cx, window, |window, cx| {
        state.update(cx, |s, cx| {
            s.set_value("line one\nline two", window, cx);
            s.focus(window, cx);
            s.set_selected_range(9..9, cx);
        });
        window.render_frame(cx);
        // Shift+Up still selects across lines in a multi-line Textarea.
        window.press("shift-up", cx);
        window.render_frame(cx);
        assert!(
            !state.read(cx).selected_range().is_empty(),
            "Shift+Up must still extend selection in Textarea"
        );
        // Compose marked text: Tab, Shift+Tab, and Escape stay in the textarea.
        let bounds = bounds_of(window, frame_id(&state));
        TestInput::new(ElementInputHandler::new(bounds, state.clone()), window)
            .compose_text(None, "に", None, cx);
        assert!(state.read(cx).is_composing());

        for key in ["tab", "shift-tab", "up", "down"] {
            window.press(key, cx);
            window.render_frame(cx);
            assert!(
                is_focused(&state, window, cx),
                "{key} while composing keeps focus in Textarea"
            );
            assert!(
                state.read(cx).is_composing(),
                "{key} while composing keeps marked text"
            );
        }
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(!state.read(cx).is_composing(), "Escape unmarks text once");
        assert!(is_focused(&state, window, cx));
        assert_eq!(cancels.get(), 0, "composing Escape must not propagate");

        // Once unmarked, Tab moves focus to the next button as usual.
        window.press("tab", cx);
        window.render_frame(cx);
        assert_eq!(window.find("after").focused(), Some(true));
    });
}

#[gpui_kit::test]
fn keyboard_resize_leaves_the_other_axis_under_layout_control(cx: &mut TestAppContext) {
    let height = Rc::new(Cell::new(120.));
    let (window, state) = mount_textarea(cx, {
        let height = height.clone();
        move |t| t.h(px(height.get())).with_resize(TextareaResize::Both)
    });
    on(cx, window, |window, cx| {
        window.press("tab", cx);
        window.press("tab", cx);
        window.press("right", cx);
        window.render_frame(cx);
        height.set(144.);
        window.refresh();
        window.render_frame(cx);
        let frame = bounds_of(window, frame_id(&state));
        assert_eq!(frame.size.width, px(256.));
        assert_eq!(frame.size.height, px(144.));
    });
}

#[gpui_kit::test]
fn resize_grip_announces_translated_instructions(cx: &mut TestAppContext) {
    use fluent_components::{BuiltinText, TextOverrides};
    let (window, _) = mount_textarea(cx, |t| {
        t.accessibility_label("Notes")
            .with_resize(TextareaResize::Both)
    });
    common::enable_a11y(cx, window);
    cx.update(|cx| {
        TextOverrides::new(|key| match key {
            BuiltinText::ResizeTextarea(Some(label)) => {
                Some(format!("Redimensionner {label}").into())
            }
            BuiltinText::ResizeBoth => Some("Utilisez les flèches.".into()),
            _ => None,
        })
        .install(cx)
    });
    on(cx, window, |window, cx| window.render_frame(cx));
    let grip = common::announced_node(&common::announced(cx, window), part::RESIZE_GRIP);
    assert_eq!(grip["label"], "Redimensionner Notes");
    assert_eq!(grip["description"], "Utilisez les flèches.");
}

#[gpui_kit::test]
fn a_textarea_that_scrolls_draws_the_fluent_scrollbar(cx: &mut TestAppContext) {
    let (window, state) = mount_textarea(cx, |textarea| textarea.h(px(80.)));
    cx.update(|cx| FluentTheme::change(FluentAppearance::HighContrast, cx));
    on(cx, window, |window, cx| {
        state.update(cx, |state, cx| {
            state.set_value("line\n".repeat(40), window, cx)
        });
        window.render_frame(cx);
        window.scroll(
            part::TEXTAREA,
            ScrollDelta::Pixels(point(px(0.), px(-40.))),
            cx,
        );
        window.render_frame(cx);
        let frame = bounds_of(window, frame_id(&state));
        assert!(common::scrollbar_thumb(window, frame, cx).is_some());
    });
}

// ---------------------------------------------------------------------------
// A height the caller gives, against Fluent's least and most.
// ---------------------------------------------------------------------------

/// Mounts one 240px-wide textarea, built by `configure`, that starts with one
/// row and grows to `rows`.
fn mount_growing(
    cx: &mut TestAppContext,
    rows: usize,
    configure: impl Fn(Textarea) -> Textarea + 'static,
) -> (AnyWindowHandle, Entity<TextareaState>) {
    let states = States::default();
    let window = mount(cx, gpui_kit::size(px(640.), px(900.)), {
        let states = states.clone();
        move |window, cx| {
            let state = states.0.get_or_init(|| {
                vec![cx.new(|cx| TextareaState::new(window, cx).auto_grow(1, rows))]
            })[0]
                .clone();
            vec![
                configure(Textarea::new(&state))
                    .w(px(240.))
                    .into_any_element(),
            ]
        }
    });
    (window, states.get(0))
}

fn frame_height(window: &Window, state: &Entity<TextareaState>) -> Pixels {
    bounds_of(window, frame_id(state)).size.height
}

#[gpui_kit::test]
fn a_one_row_textarea_is_as_high_as_the_controls_beside_it(cx: &mut TestAppContext) {
    for (size, name) in SIZES {
        for disabled in [false, true] {
            let height = size.control_height();
            let (window, state) =
                mount_growing(cx, 8, move |area| area.with_size(size).min_h(height));
            for scale in [1., 1.25, 1.5, 1.75, 2.] {
                on(cx, window, |window, cx| {
                    window.set_scale_factor(scale);
                    state.update(cx, |state, cx| {
                        state.set_value("Ada", window, cx);
                        state.set_disabled(disabled, cx);
                    });
                    window.render_frame(cx);
                    window.render_frame(cx);
                    let case = format!("{name}, disabled {disabled}, at {scale}x");
                    assert_eq!(frame_height(window, &state), height, "{case}");
                    // The whole box is inside the frame, so nothing is cut.
                    let frame = bounds_of(window, frame_id(&state));
                    let text = part_bounds(window, &state, part::TEXTAREA);
                    assert!(
                        text.top() >= frame.top() && text.bottom() <= frame.bottom(),
                        "{case}: {text:?} in {frame:?}"
                    );
                });
            }
        }
    }
}

#[gpui_kit::test]
fn a_one_row_textarea_grows_with_new_lines_and_wrapped_text(cx: &mut TestAppContext) {
    for (size, name) in SIZES {
        let height = size.control_height();
        let (window, state) = mount_growing(cx, 8, move |area| area.with_size(size).min_h(height));
        let mut heights = Vec::new();
        for text in ["Ada", "Ada\nGrace", "Ada\nGrace\nJoan"] {
            on(cx, window, |window, cx| {
                state.update(cx, |state, cx| state.set_value(text, window, cx));
                window.render_frame(cx);
                window.render_frame(cx);
                heights.push(frame_height(window, &state));
            });
        }
        let line = cx
            .update(|cx| state.read(cx).line_height())
            .expect("laid out");
        assert_eq!(heights[0], height, "{name}");
        assert!(heights[1] > heights[0], "{name}: {heights:?}");
        assert_eq!(heights[2] - heights[1], line, "{name}: {heights:?}");

        on(cx, window, |window, cx| {
            state.update(cx, |state, cx| {
                state.set_value("many words that need a second line ".repeat(3), window, cx)
            });
            window.render_frame(cx);
            window.render_frame(cx);
            assert!(frame_height(window, &state) > height, "{name}, wrapped");
        });
    }
}

#[gpui_kit::test]
fn a_one_row_textarea_makes_room_for_enlarged_text(cx: &mut TestAppContext) {
    let height = FluentSize::Small.control_height();
    let (window, state) = mount_growing(cx, 8, move |area| area.small().min_h(height));
    cx.update(|cx| FluentTheme::update(|theme| theme.set_text_scale(2.), cx));
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        let line = state.read(cx).line_height().expect("laid out");
        assert!(line > height, "a line is {line:?}");
        assert!(frame_height(window, &state) > line);
    });
}

// Without a height of the caller's, and with one that depends on the parent,
// the box keeps Fluent's least.
#[gpui_kit::test]
fn fluents_least_height_holds_without_a_height_in_pixels(cx: &mut TestAppContext) {
    for (size, name) in SIZES {
        let least = reference()
            .case(&format!("textarea/outline/{name}/value/rest"))
            .part("textarea")
            .length("minHeight");
        let given: [fn(Textarea) -> Textarea; 4] = [
            |area| area,
            |area| area.h(gpui_kit::relative(0.04)),
            |area| area.min_h(gpui_kit::relative(0.04)),
            |area| area.h_auto(),
        ];
        for (ix, given) in given.into_iter().enumerate() {
            let (window, state) = mount_growing(cx, 8, move |area| given(area.with_size(size)));
            on(cx, window, |window, _| {
                let text = part_bounds(window, &state, part::TEXTAREA);
                assert_eq!(text.size.height, least, "{name}, case {ix}");
            });
        }
    }
}

#[gpui_kit::test]
fn a_height_over_fluents_most_is_filled(cx: &mut TestAppContext) {
    let given: [fn(Textarea) -> Textarea; 3] = [
        |area| area.h(px(400.)),
        |area| area.min_h(px(400.)),
        // Twenty-five rem: the root size is 16px.
        |area| area.h(gpui_kit::rems(25.)),
    ];
    for (ix, given) in given.into_iter().enumerate() {
        let (window, state) = mount_textarea(cx, given);
        on(cx, window, |window, _| {
            let frame = bounds_of(window, frame_id(&state));
            let text = part_bounds(window, &state, part::TEXTAREA);
            assert_eq!(frame.size.height, px(400.), "case {ix}");
            // The strokes and the room for the underline are around it.
            assert_eq!(text.size.height, px(396.), "case {ix}");
        });
    }
    // A most over Fluent's lets the text grow that far, and no further.
    let (window, state) = mount_growing(cx, 60, |area| area.max_h(px(400.)));
    on(cx, window, |window, cx| {
        state.update(cx, |state, cx| {
            state.set_value("line\n".repeat(50), window, cx);
        });
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(frame_height(window, &state), px(400.));
        let text = part_bounds(window, &state, part::TEXTAREA);
        assert_eq!(text.size.height, px(396.));
    });
}

// The first move of the grip starts from the height the textarea has, whatever
// Fluent's limits are, and goes both ways from there.
#[gpui_kit::test]
fn the_grip_starts_from_a_height_outside_fluents_limits(cx: &mut TestAppContext) {
    type Given = fn(Textarea) -> Textarea;
    // Medium: the box is 52 to 260px high, in a frame 4px taller.
    let cases: [(Given, f32, f32, f32); 7] = [
        (|area| area.h(px(400.)), 400., 56., 400.),
        (|area| area.h(gpui_kit::rems(25.)), 400., 56., 400.),
        (|area| area.h(px(400.)).min_h(px(300.)), 400., 300., 400.),
        (|area| area.h(px(300.)).min_h(px(400.)), 400., 400., 400.),
        (|area| area.h(px(400.)).max_h(px(440.)), 400., 56., 440.),
        (|area| area.h(px(40.)), 40., 40., 264.),
        (|area| area.h(px(40.)).max_h(px(440.)), 40., 40., 440.),
    ];
    for (ix, (given, start, least, most)) in cases.into_iter().enumerate() {
        for scale in [1., 2.] {
            let (window, state) = mount_textarea(cx, move |area| {
                given(area).with_resize(TextareaResize::Vertical)
            });
            let case = format!("case {ix} at {scale}x");
            on(cx, window, |window, cx| {
                window.set_scale_factor(scale);
                window.render_frame(cx);
                assert_eq!(frame_height(window, &state), px(start), "{case}");
            });
            let height = |cx: &mut TestAppContext| {
                on(cx, window, |window, _| {
                    f32::from(frame_height(window, &state))
                })
            };
            let by = |from: f32, by: f32| (from + by).clamp(least, most);
            // A little up, back past where it started, and to both ends.
            let mut at = start;
            for step in [-10., 5., 20., 1000., -10., -1000., 10.] {
                drag_grip(cx, window, &state, (0., step));
                at = by(at, step);
                assert_eq!(height(cx), at, "{case}, dragged by {step}");
            }

            // The arrow keys go by the same limits.
            let (window, state) = mount_textarea(cx, move |area| {
                given(area).with_resize(TextareaResize::Vertical)
            });
            on(cx, window, |window, cx| {
                window.press("tab", cx);
                window.press("tab", cx);
                let mut at = start;
                for (key, step) in [("up", -16.), ("down", 16.), ("down", 16.)] {
                    window.press(key, cx);
                    window.render_frame(cx);
                    at = by(at, step);
                    assert_eq!(f32::from(frame_height(window, &state)), at, "{case}, {key}");
                }
            });
        }
    }
}

// The grip goes as far as the caller's own limits, and never takes the last
// line of text away.
#[gpui_kit::test]
fn the_grip_keeps_to_the_callers_limits(cx: &mut TestAppContext) {
    type Given = fn(Textarea) -> Textarea;
    let cases: [(Given, f32, f32); 7] = [
        // Fluent's own, and the height it starts at where that is outside them.
        (|area| area.h(px(100.)), 44., 204.),
        (|area| area.h(px(24.)), 24., 204.),
        (|area| area.h(px(300.)), 44., 300.),
        (|area| area.min_h(px(24.)), 24., 204.),
        (|area| area.min_h(px(80.)).max_h(px(320.)), 80., 320.),
        // A line of small text and the padding around it.
        (|area| area.min_h_0(), 24., 204.),
        // A most under the least gives way to it.
        (|area| area.min_h(px(100.)).max_h(px(60.)), 100., 100.),
    ];
    for (ix, (given, least, most)) in cases.into_iter().enumerate() {
        let (window, state) = mount_textarea(cx, move |area| {
            given(area.small()).with_resize(TextareaResize::Vertical)
        });
        for (by, expected) in [(500., most), (-500., least)] {
            drag_grip(cx, window, &state, (0., by));
            on(cx, window, |window, _| {
                assert_eq!(
                    frame_height(window, &state),
                    px(expected),
                    "case {ix}, dragged by {by}"
                );
            });
        }
    }
}

#[gpui_kit::test]
fn caller_height_combinations_and_contradictory_limits_stay_inside_the_frame(
    cx: &mut TestAppContext,
) {
    let assert_inside = |label: &str,
                         window: &Window,
                         state: &Entity<TextareaState>,
                         expected_frame: Option<Pixels>| {
        let frame = bounds_of(window, frame_id(state));
        let text = part_bounds(window, state, part::TEXTAREA);
        if let Some(exp) = expected_frame {
            assert!(
                (frame.size.height - exp).abs() <= px(0.5),
                "{label}: frame height {:?} != {exp:?}",
                frame.size.height
            );
        }
        assert!(
            text.top() >= frame.top() && text.bottom() <= frame.bottom(),
            "{label}: text {text:?} overflows frame {frame:?}"
        );
    };

    // 1. h(100) + min_h(24) with resize grip dragged up to min_h.
    let (window, state) = mount_textarea(cx, |a| {
        a.small()
            .h(px(100.))
            .min_h(px(24.))
            .with_resize(TextareaResize::Vertical)
    });
    drag_grip(cx, window, &state, (0., -500.));
    on(cx, window, |w, _| {
        assert_inside("h100_min24_drag_up", w, &state, Some(px(24.)));
    });

    // 2. max_h(30) alone (below Fluent's 44px floor).
    let (window, state) = mount_textarea(cx, |a| a.small().max_h(px(30.)));
    on(cx, window, |w, _| {
        assert_inside("max30_alone", w, &state, Some(px(30.)));
    });

    // 3. h(100) + max_h(30) (contradictory h > max_h, max_h below floor).
    let (window, state) = mount_textarea(cx, |a| a.small().h(px(100.)).max_h(px(30.)));
    on(cx, window, |w, _| {
        assert_inside("h100_max30", w, &state, Some(px(30.)));
    });

    // 4. max_h(100) with auto_grow(1, 30) stays inside the 100px frame, and
    //    max_h(100) with a non-growing state stays 100px and scrolls.
    let (window, state) = mount_growing(cx, 30, |a| a.small().max_h(px(100.)));
    on(cx, window, |w, cx| {
        state.update(cx, |s, cx| s.set_value("line\n".repeat(20), w, cx));
        w.render_frame(cx);
        w.render_frame(cx);
        assert_inside("max100_autogrow_20lines", w, &state, Some(px(100.)));
    });
    let (window, state) = mount_textarea(cx, |a| a.small().max_h(px(100.)));
    cx.update(|cx| FluentTheme::change(FluentAppearance::HighContrast, cx));
    on(cx, window, |w, cx| {
        state.update(cx, |s, cx| s.set_value("line\n".repeat(20), w, cx));
        w.render_frame(cx);
        assert_inside("max100_scroll_20lines", w, &state, None);
        w.scroll(
            part::TEXTAREA,
            ScrollDelta::Pixels(point(px(0.), px(-40.))),
            cx,
        );
        w.render_frame(cx);
        let frame = bounds_of(w, frame_id(&state));
        assert!(
            common::scrollbar_thumb(w, frame, cx).is_some(),
            "max100_scroll_20lines: missing scrollbar thumb"
        );
    });

    // 5. min_h(10) + max_h(20) with resize grip dragged both ways.
    let (window, state) = mount_textarea(cx, |a| {
        a.small()
            .min_h(px(10.))
            .max_h(px(20.))
            .with_resize(TextareaResize::Vertical)
    });
    for by in [500., -500.] {
        drag_grip(cx, window, &state, (0., by));
        on(cx, window, |w, _| {
            assert_inside(&format!("min10_max20_drag_{by}"), w, &state, Some(px(20.)));
        });
    }

    // 6. max_h(30) with resize grip dragged both ways.
    let (window, state) = mount_textarea(cx, |a| {
        a.small()
            .max_h(px(30.))
            .with_resize(TextareaResize::Vertical)
    });
    for by in [500., -500.] {
        drag_grip(cx, window, &state, (0., by));
        on(cx, window, |w, _| {
            assert_inside(&format!("max30_drag_{by}"), w, &state, Some(px(30.)));
        });
    }

    // 7. h(400) with 50 lines shows scrollbar thumb inside frame.
    let (window, state) = mount_textarea(cx, |a| a.h(px(400.)));
    on(cx, window, |w, cx| {
        state.update(cx, |s, cx| s.set_value("line\n".repeat(50), w, cx));
        w.render_frame(cx);
        w.scroll(
            part::TEXTAREA,
            ScrollDelta::Pixels(point(px(0.), px(-40.))),
            cx,
        );
        w.render_frame(cx);
        let frame = bounds_of(w, frame_id(&state));
        assert!(
            common::scrollbar_thumb(w, frame, cx).is_some(),
            "h400_50lines: missing scrollbar thumb"
        );
    });

    // 8. min_h(24) + auto_grow(1, 3) with 15 lines shows scrollbar thumb inside frame.
    let (window, state) = mount_growing(cx, 3, |a| a.small().min_h(px(24.)));
    on(cx, window, |w, cx| {
        state.update(cx, |s, cx| s.set_value("line\n".repeat(15), w, cx));
        w.render_frame(cx);
        w.render_frame(cx);
        w.scroll(
            part::TEXTAREA,
            ScrollDelta::Pixels(point(px(0.), px(-40.))),
            cx,
        );
        w.render_frame(cx);
        let frame = bounds_of(w, frame_id(&state));
        assert!(
            common::scrollbar_thumb(w, frame, cx).is_some(),
            "min24_autogrow3_15lines: missing scrollbar thumb"
        );
    });

    // 9. Contradictory h(24) + min_h(100) and min_h(24) + max_h(16).
    let (window, state) = mount_textarea(cx, |a| a.small().h(px(24.)).min_h(px(100.)));
    on(cx, window, |w, _| {
        assert_inside("h24_min100", w, &state, Some(px(100.)));
    });
    let (window, state) = mount_textarea(cx, |a| a.small().min_h(px(24.)).max_h(px(16.)));
    on(cx, window, |w, _| {
        assert_inside("min24_max16", w, &state, Some(px(24.)));
    });

    // 10. 2x text with min_h(24) + resize grip dragged up leaves >= 1 line.
    cx.update(|cx| FluentTheme::update(|t| t.set_text_scale(2.), cx));
    let (window, state) = mount_textarea(cx, |a| {
        a.small()
            .min_h(px(24.))
            .with_resize(TextareaResize::Vertical)
    });
    drag_grip(cx, window, &state, (0., -500.));
    on(cx, window, |w, cx| {
        let line = state.read(cx).line_height().expect("laid out");
        let fh = frame_height(w, &state);
        assert!(fh > line, "2x_min24_drag_up: frame {fh:?} <= line {line:?}");
        assert_inside("2x_min24_drag_up", w, &state, None);
    });
}

// The limits can move away from the height the textarea has: the caller gives
// another height after a drag, or the text grows.
#[gpui_kit::test]
fn the_grip_starts_from_the_height_it_has_when_the_limits_move(cx: &mut TestAppContext) {
    for (first, then) in [(400., 300.), (400., 100.), (40., 200.)] {
        let given = Rc::new(Cell::new(first));
        let (window, state) = mount_textarea(cx, {
            let given = given.clone();
            move |area| {
                area.h(px(given.get()))
                    .with_resize(TextareaResize::Vertical)
            }
        });
        drag_grip(cx, window, &state, (0., 5.));
        drag_grip(cx, window, &state, (0., -10.));
        given.set(then);
        let before = on(cx, window, |window, cx| {
            window.render_frame(cx);
            frame_height(window, &state)
        });
        for by in [-6., 5.] {
            drag_grip(cx, window, &state, (0., by));
        }
        on(cx, window, |window, _| {
            // Towards the limits, and not away from them again.
            let expected = if first < then { px(5.) } else { px(-6.) };
            assert_eq!(
                frame_height(window, &state) - before,
                expected,
                "{first} to {then}"
            );
        });
    }

    let (window, state) = mount_textarea(cx, |area| {
        area.h(px(40.)).with_resize(TextareaResize::Vertical)
    });
    cx.update(|cx| FluentTheme::update(|theme| theme.set_text_scale(2.), cx));
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert_eq!(frame_height(window, &state), px(40.));
    });
    drag_grip(cx, window, &state, (0., 5.));
    on(cx, window, |window, _| {
        assert_eq!(frame_height(window, &state), px(45.));
    });
}
