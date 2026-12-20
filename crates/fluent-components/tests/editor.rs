//! UI integration tests for [`fluent_components::editor`].
//!
//! The editor is upstream's. These prove it still works through this crate's
//! frame: typing edits the text, the keyboard selects and indents, the lines
//! are numbered in a gutter, a diagnostic is marked and its message shows
//! under the pointer, and what the frame draws is the Fluent theme's.
//!
//! F8 inspects the diagnostic at the caret. Escape followed by Tab or
//! Shift+Tab moves focus out of the editor.

mod common;

use common::{Fixture, bounds_of, mount, on, painted_boxes, painted_boxes_within};
use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

use fluent_components::Button;
use fluent_components::editor::{
    Diagnostic, DiagnosticSeverity, Editor, EditorState, HighlightStyleResolver, InputHighlighter,
    Position, SyntaxColors, part,
};
use fluent_theme::{ActiveFluentTheme as _, FluentAppearance, FluentTheme};
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::base::input::{Escape, FoldRange, InputEdit, Paste, Rope};
use gpui_kit::test::{TestEventExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, AppContext as _, ClipboardItem, Context, Entity, HighlightStyle, Hsla,
    InteractiveElement as _, IntoElement as _, Modifiers, ParentElement as _, Pixels, SharedString,
    Size, Styled as _, TestAppContext, VisualTestContext, Window, div, point, px, size,
};

/// The box the editor is given.
const BOX: Size<Pixels> = size(px(560.), px(300.));
/// The window it is mounted in.
const WINDOW: Size<Pixels> = size(px(640.), px(480.));

const SOURCE: &str = "fn main() {\n    let total = 1 + 2;\n    println!(\"{total}\");\n}\n";

/// An editor over `text`, in the box `"stage"`.
fn mount_editor(
    cx: &mut TestAppContext,
    text: &'static str,
) -> (AnyWindowHandle, Entity<EditorState>) {
    let slot: std::rc::Rc<std::cell::RefCell<Option<Entity<EditorState>>>> = Default::default();
    let window =
        mount(cx, WINDOW, {
            let slot = slot.clone();
            move |_, _: &mut Context<Fixture>| {
                vec![
                    div()
                        .id("stage")
                        .test_support()
                        .w(BOX.width)
                        .h(BOX.height)
                        .children(slot.borrow().as_ref().map(|state| {
                            Editor::new(state).accessibility_label("Source of main.rs")
                        }))
                        .into_any_element(),
                ]
            }
        });
    let state = on(cx, window, |window, cx| {
        cx.new(|cx| EditorState::new(window, cx).default_value(text))
    });
    *slot.borrow_mut() = Some(state.clone());
    settle(cx, window);
    (window, state)
}

fn settle(cx: &mut TestAppContext, window: AnyWindowHandle) {
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    });
}

fn value(cx: &mut TestAppContext, state: &Entity<EditorState>) -> String {
    cx.update(|cx| state.read(cx).value().to_string())
}

#[gpui_kit::test]
fn editor_uses_compact_spacing_and_keeps_a_theme_override(cx: &mut TestAppContext) {
    let (window, state) = mount_editor(cx, SOURCE);
    cx.update(|cx| {
        assert_eq!(state.read(cx).line_height(), Some(px(16.)));
        FluentTheme::update(|theme| theme.editor_line_height = px(24.).into(), cx);
        FluentTheme::change(FluentAppearance::Dark, cx);
    });
    settle(cx, window);
    cx.update(|cx| assert_eq!(state.read(cx).line_height(), Some(px(24.))));
}

/// Puts the caret at byte `offset` and gives the editor the keyboard.
fn caret_at(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    state: &Entity<EditorState>,
    offset: usize,
) {
    on(cx, window, |window, cx| {
        state.update(cx, |state, cx| {
            state.focus(window, cx);
            state.set_selected_range(offset..offset, cx);
        })
    });
    settle(cx, window);
}

fn press(cx: &mut TestAppContext, window: AnyWindowHandle, key: &str) {
    on(cx, window, |window, cx| window.press(key, cx));
    settle(cx, window);
}

#[gpui_kit::test]
fn clicking_focuses_the_editor_and_typing_edits_the_text(cx: &mut TestAppContext) {
    let (window, state) = mount_editor(cx, SOURCE);
    on(cx, window, |window, cx| window.click(part::FRAME, cx));
    settle(cx, window);
    let focused = on(cx, window, |window, cx| {
        state
            .read(cx)
            .presentation()
            .focus_handle()
            .is_focused(window)
    });
    assert!(
        focused,
        "a click in the frame gives the editor the keyboard"
    );

    caret_at(cx, window, &state, 0);
    on(cx, window, |window, cx| window.input("// start\n", cx));
    settle(cx, window);
    assert_eq!(value(cx, &state), format!("// start\n{SOURCE}"));

    press(cx, window, "backspace");
    assert_eq!(value(cx, &state), format!("// start{SOURCE}"));
}

#[gpui_kit::test]
fn the_keyboard_selects_text_and_typing_replaces_it(cx: &mut TestAppContext) {
    let (window, state) = mount_editor(cx, SOURCE);
    // Before `main`.
    caret_at(cx, window, &state, 3);
    for _ in 0..4 {
        press(cx, window, "shift-right");
    }
    let selected = cx.update(|cx| {
        let state = state.read(cx);
        (state.selected_range(), state.selected_value().to_string())
    });
    assert_eq!(selected, (3..7, "main".to_owned()));

    on(cx, window, |window, cx| window.input("start", cx));
    settle(cx, window);
    assert!(value(cx, &state).starts_with("fn start() {\n"));

    // Down a line, then Home: the start of that line.
    press(cx, window, "down");
    press(cx, window, "home");
    let caret = cx.update(|cx| state.read(cx).cursor_position());
    assert_eq!((caret.line, caret.character), (1, 0));
}

#[gpui_kit::test]
fn enter_keeps_the_lines_indent(cx: &mut TestAppContext) {
    let (window, state) = mount_editor(cx, SOURCE);
    let end_of_let = SOURCE.find(";\n").expect("the let line") + 1;
    caret_at(cx, window, &state, end_of_let);
    press(cx, window, "enter");
    on(cx, window, |window, cx| window.input("let more = 3;", cx));
    settle(cx, window);
    assert!(
        value(cx, &state).contains("    let total = 1 + 2;\n    let more = 3;\n    println!"),
        "the new line starts at the indent of the one above: {:?}",
        value(cx, &state)
    );
}

#[gpui_kit::test]
fn the_lines_are_numbered_in_a_gutter(cx: &mut TestAppContext) {
    let (window, state) = mount_editor(cx, SOURCE);
    let (gutter, text, frame) = on(cx, window, |window, cx| {
        let state = state.read(cx);
        (
            state.line_number_width(),
            state
                .range_to_bounds(&(0..2))
                .expect("the first line is laid out"),
            bounds_of(window, part::FRAME),
        )
    });
    assert!(gutter > px(0.), "the gutter has a width");
    assert!(
        text.left() >= frame.left() + gutter,
        "the text starts after the gutter: {text:?} in {frame:?}, gutter {gutter:?}"
    );
    // Turning the numbers off, which is upstream's switch, gives the room back.
    on(cx, window, |window, cx| {
        state.update(cx, |state, cx| state.set_line_number(false, window, cx))
    });
    settle(cx, window);
    let without = on(cx, window, |_, cx| {
        state
            .read(cx)
            .range_to_bounds(&(0..2))
            .expect("laid out")
            .left()
    });
    assert!(without < text.left());
}

#[gpui_kit::test]
fn inspect_the_caret_diagnostic_by_keyboard_then_leave(cx: &mut TestAppContext) {
    use common::{activate, announced_statuses, assert_single_status, enable_a11y};

    let (window, state) = mount_between_buttons(cx, SOURCE);
    activate(cx, window);
    enable_a11y(cx, window);
    state.update(cx, |state, cx| {
        state.diagnostics_mut().unwrap().push(
            Diagnostic::new(Position::new(0, 3)..Position::new(0, 7), "Unused function")
                .with_severity(DiagnosticSeverity::Warning),
        );
        cx.notify();
    });
    caret_at(cx, window, &state, 3);
    let visible = |cx: &mut TestAppContext| {
        on(cx, window, |window, _| {
            window.try_find(part::DIAGNOSTIC).is_some()
        })
    };
    assert!(!visible(cx));
    press(cx, window, "f8");
    assert!(visible(cx));
    assert_eq!(stop(cx, window, &state), "editor");
    let status = assert_single_status(
        &announced_statuses(cx, window),
        Some("Warning at line 1, column 4: Unused function"),
    );

    press(cx, window, "left");
    assert!(!visible(cx));
    assert_eq!(
        assert_single_status(&announced_statuses(cx, window), None),
        status
    );
    press(cx, window, "f8");
    assert!(!visible(cx), "no diagnostic before the marked text");

    press(cx, window, "right");
    press(cx, window, "f8");
    assert!(visible(cx));
    press(cx, window, "escape");
    assert!(!visible(cx));
    press(cx, window, "tab");
    assert_eq!(stop(cx, window, &state), "after");
    assert_eq!(value(cx, &state), SOURCE);

    caret_at(cx, window, &state, 4);
    press(cx, window, "f8");
    assert!(visible(cx));
    on(cx, window, |window, cx| window.input("x", cx));
    settle(cx, window);
    assert!(!visible(cx));
    assert_single_status(&announced_statuses(cx, window), None);
}

#[gpui_kit::test]
fn cached_editor_tracks_replaced_and_cleared_diagnostics(cx: &mut TestAppContext) {
    use common::{activate, announced_statuses, assert_single_status, enable_a11y};
    use gpui_kit::{Render, StyleRefinement};

    struct Cached(Entity<EditorState>);
    impl Render for Cached {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl gpui_kit::IntoElement {
            Editor::new(&self.0).accessibility_label("Source")
        }
    }

    let slot: Rc<RefCell<Option<Entity<Cached>>>> = Default::default();
    let window = mount(cx, WINDOW, {
        let slot = slot.clone();
        move |_, _| {
            slot.borrow()
                .iter()
                .map(|view| {
                    view.clone()
                        .cached(StyleRefinement::default().size_full())
                        .into_any_element()
                })
                .collect()
        }
    });
    let state = on(cx, window, |window, cx| {
        cx.new(|cx| EditorState::new(window, cx).default_value(SOURCE))
    });
    *slot.borrow_mut() = Some(cx.new(|_| Cached(state.clone())));
    activate(cx, window);
    enable_a11y(cx, window);

    let replace = |cx: &mut TestAppContext, message: Option<&'static str>| {
        state.update(cx, |state, cx| {
            let diagnostics = state.diagnostics_mut().unwrap();
            diagnostics.clear();
            if let Some(message) = message {
                diagnostics.push(Diagnostic::new(
                    Position::new(0, 3)..Position::new(0, 7),
                    message,
                ));
            }
            cx.notify();
        });
    };
    replace(cx, Some("First"));
    caret_at(cx, window, &state, 3);
    press(cx, window, "f8");
    assert_single_status(
        &announced_statuses(cx, window),
        Some("Hint at line 1, column 4: First"),
    );
    replace(cx, Some("Second"));
    assert_single_status(
        &announced_statuses(cx, window),
        Some("Hint at line 1, column 4: Second"),
    );
    replace(cx, None);
    assert_single_status(&announced_statuses(cx, window), None);
}

#[gpui_kit::test]
fn replacing_a_hovered_diagnostic_drops_its_message(cx: &mut TestAppContext) {
    let (window, state) = mount_editor(cx, SOURCE);
    let replace = |cx: &mut TestAppContext, message: &'static str| {
        state.update(cx, |state, cx| {
            let diagnostics = state.diagnostics_mut().unwrap();
            diagnostics.clear();
            diagnostics.push(Diagnostic::new(
                Position::new(0, 3)..Position::new(0, 7),
                message,
            ));
            cx.notify();
        });
        settle(cx, window);
    };
    replace(cx, "First");
    on(cx, window, |window, cx| {
        let over = state.read(cx).range_to_bounds(&(3..7)).unwrap().center();
        window.pointer_move(over, None, cx);
    });
    settle(cx, window);
    on(cx, window, |window, _| {
        assert!(window.try_find(part::DIAGNOSTIC).is_some())
    });
    replace(cx, "Second");
    on(cx, window, |window, _| {
        assert!(window.try_find(part::DIAGNOSTIC).is_none())
    });
}

#[gpui_kit::test]
fn a_diagnostics_message_shows_under_the_pointer(cx: &mut TestAppContext) {
    let (window, state) = mount_editor(cx, SOURCE);
    let total = SOURCE.find("total").expect("the variable");
    cx.update(|cx| {
        state.update(cx, |state, cx| {
            state
                .diagnostics_mut()
                .expect("an editor keeps diagnostics")
                .push(
                    Diagnostic::new(
                        Position::new(1, 8)..Position::new(1, 13),
                        "unused variable: `total`",
                    )
                    .with_severity(DiagnosticSeverity::Warning),
                );
            cx.notify();
        })
    });
    settle(cx, window);
    assert_eq!(
        cx.update(|cx| state.read(cx).diagnostics().map(|set| set.len())),
        Some(1)
    );
    assert!(on(cx, window, |window, _| window
        .try_find(part::DIAGNOSTIC)
        .is_none()));

    let over = on(cx, window, |_, cx| {
        state
            .read(cx)
            .range_to_bounds(&(total..total + 5))
            .expect("the marked range is laid out")
    });
    on(cx, window, |window, cx| {
        window.pointer_move(over.center(), None, cx);
    });
    settle(cx, window);
    let (warning, surface, width, radius) = cx.update(|cx| {
        let theme = cx.fluent();
        (
            theme.colors.status_warning_foreground_1,
            theme.colors.neutral_background_1,
            theme.stroke.thin,
            theme.radius.medium,
        )
    });
    // The squiggle: upstream draws it, in the colour this crate gave it, and
    // only because the editor installed a highlighter for it to ride on.
    on(cx, window, |window, _| {
        let scale = window.scale_factor();
        let squiggles: Vec<_> = window
            .painted_underlines()
            .into_iter()
            .filter(|underline| underline.wavy.as_bool() && underline.color == warning)
            .collect();
        assert!(!squiggles.is_empty(), "the range is underlined");
        for squiggle in squiggles {
            let left = px(squiggle.bounds.origin.x.as_f32() / scale);
            let right = left + px(squiggle.bounds.size.width.as_f32() / scale);
            assert!(
                left >= over.left() - px(1.) && right <= over.right() + px(1.),
                "the squiggle is under `total`: {left:?}..{right:?} in {over:?}"
            );
        }
    });
    on(cx, window, |window, _| {
        let message = bounds_of(window, part::DIAGNOSTIC);
        assert!(
            message.top() >= over.bottom(),
            "the message is under the range"
        );
        // GPUI paints a filled, stroked box as its fill and then its stroke.
        let boxes: Vec<_> = painted_boxes(window)
            .into_iter()
            .filter(|painted| painted.bounds == message)
            .collect();
        assert!(
            boxes.iter().any(
                |painted| painted.has_background(surface) && painted.has_uniform_radius(radius)
            ),
            "the message is on colorNeutralBackground1 at the medium radius"
        );
        assert!(
            boxes.iter().any(|painted| painted.border_color == warning
                && painted.has_uniform_border(width)
                && painted.has_uniform_radius(radius)),
            "the message is edged in the warning colour"
        );
    });

    for focused in [false, true] {
        on(cx, window, |window, cx| {
            window.pointer_move(point(px(2.), px(2.)), None, cx);
        });
        settle(cx, window);
        assert!(on(cx, window, |window, _| window
            .try_find(part::DIAGNOSTIC)
            .is_none()));
        if focused {
            caret_at(cx, window, &state, 0);
        }
        on(cx, window, |window, cx| {
            window.pointer_move(over.center(), None, cx)
        });
        settle(cx, window);
        assert!(on(cx, window, |window, _| window
            .try_find(part::DIAGNOSTIC)
            .is_some()));
        press(cx, window, "escape");
        assert!(on(cx, window, |window, _| window
            .try_find(part::DIAGNOSTIC)
            .is_none()));
    }
}

#[gpui_kit::test]
fn the_frame_and_the_gutter_are_the_themes_and_follow_it(cx: &mut TestAppContext) {
    let (window, state) = mount_editor(cx, SOURCE);
    for appearance in [
        FluentAppearance::Light,
        FluentAppearance::Dark,
        FluentAppearance::HighContrast,
    ] {
        cx.update(|cx| FluentTheme::change(appearance, cx));
        on(cx, window, |window, cx| window.blur(cx));
        settle(cx, window);
        let theme = cx.update(|cx| cx.fluent().clone());
        let colors = &theme.colors;
        let frame = on(cx, window, |window, _| bounds_of(window, part::FRAME));
        assert_eq!(frame.size, BOX, "{appearance:?}: the editor fills its box");
        let has_frame = |cx: &mut TestAppContext, stroke| {
            on(cx, window, |window, _| {
                let boxes: Vec<_> = painted_boxes(window)
                    .into_iter()
                    .filter(|painted| painted.bounds == frame)
                    .collect();
                boxes.iter().any(|painted| {
                    painted.has_background(colors.neutral_background_1)
                        && painted.has_uniform_radius(theme.radius.medium)
                }) && boxes.iter().any(|painted| {
                    painted.border_color == stroke
                        && painted.has_uniform_border(theme.stroke.thin)
                        && painted.has_uniform_radius(theme.radius.medium)
                })
            })
        };
        assert!(
            has_frame(cx, colors.neutral_stroke_1),
            "{appearance:?}: the frame is colorNeutralBackground1 in a colorNeutralStroke1 stroke"
        );
        let gutter = on(cx, window, |window, _| {
            painted_boxes_within(window, frame).iter().any(|painted| {
                painted.has_background(colors.neutral_background_2)
                    && painted.bounds.size.height >= frame.size.height - px(4.)
                    && painted.bounds.size.width < frame.size.width / 2.
            })
        });
        assert!(
            gutter,
            "{appearance:?}: the gutter is colorNeutralBackground2"
        );

        caret_at(cx, window, &state, 0);
        assert!(
            has_frame(cx, colors.compound_brand_stroke),
            "{appearance:?}: a focused editor's stroke is colorCompoundBrandStroke"
        );
    }
}

#[gpui_kit::test]
fn the_editor_is_a_named_multiline_text_input(cx: &mut TestAppContext) {
    let (window, _) = mount_editor(cx, SOURCE);
    VisualTestContext::from_window(window, cx).simulate_accessibility_activation();
    let tree = on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        window
            .debug_a11y_tree_json()
            .expect("an accessibility tree once assistive technology is connected")
    });
    let tree: serde_json::Value = serde_json::from_str(&tree).expect("the tree is JSON");
    let mut found = Vec::new();
    let mut pending = vec![&tree];
    while let Some(value) = pending.pop() {
        match value {
            serde_json::Value::Object(node) => {
                if let Some(aria) = node.get("aria")
                    && aria.get("role").and_then(|role| role.as_str()) == Some("MultilineTextInput")
                {
                    found.push(aria.clone());
                }
                pending.extend(node.values());
            }
            serde_json::Value::Array(items) => pending.extend(items),
            _ => {}
        }
    }
    assert_eq!(found.len(), 1, "one text input: {found:?}");
    assert_eq!(
        found[0].get("label").and_then(|label| label.as_str()),
        Some("Source of main.rs"),
        "{:?}",
        found[0]
    );
}

/// A stand-in for an application's highlighter: it styles nothing, and
/// writes down what the resolver it is handed makes of `keyword`.
struct Recording(Rc<RefCell<Vec<Option<Hsla>>>>);

impl InputHighlighter for Recording {
    fn language(&self) -> SharedString {
        "recorded".into()
    }

    fn update(
        &mut self,
        _: Option<InputEdit>,
        _: &Rope,
        _: bool,
        _: &mut Window,
        _: &mut Context<EditorState>,
    ) {
    }

    fn styles(
        &self,
        range: &Range<usize>,
        resolver: &dyn HighlightStyleResolver,
    ) -> Vec<(Range<usize>, HighlightStyle)> {
        self.0
            .borrow_mut()
            .push(resolver.style("keyword").and_then(|style| style.color));
        vec![(range.clone(), HighlightStyle::default())]
    }

    fn fold_ranges(&self, _: &Rope) -> Vec<FoldRange> {
        Vec::new()
    }
}

#[gpui_kit::test]
fn an_applications_highlighter_is_kept_and_resolves_names_from_the_palette(
    cx: &mut TestAppContext,
) {
    let (window, state) = mount_editor(cx, SOURCE);
    let seen: Rc<RefCell<Vec<Option<Hsla>>>> = Default::default();
    cx.update(|cx| {
        state.update(cx, |state, cx| {
            let seen = seen.clone();
            state.set_highlighter_factory(
                Rc::new(move |_| Some(Box::new(Recording(seen.clone())))),
                cx,
            );
        })
    });
    settle(cx, window);
    let keyword = cx.update(|cx| cx.fluent().colors.brand_foreground_1);
    assert_eq!(
        seen.borrow().last().copied(),
        Some(Some(keyword)),
        "the application's highlighter is asked, with the Fluent resolver"
    );

    // The editor's own stand-in does not take its place on a later frame.
    seen.borrow_mut().clear();
    on(cx, window, |window, cx| window.click(part::FRAME, cx));
    on(cx, window, |window, cx| window.input("x", cx));
    settle(cx, window);
    assert!(
        !seen.borrow().is_empty(),
        "the application's highlighter is still the one asked"
    );
}

#[gpui_kit::test]
fn a_grammars_names_are_coloured_from_the_palette(cx: &mut TestAppContext) {
    cx.update(fluent_components::init);
    for appearance in [FluentAppearance::Light, FluentAppearance::Dark] {
        cx.update(|cx| FluentTheme::change(appearance, cx));
        let theme = cx.update(|cx| cx.fluent().clone());
        let syntax = SyntaxColors::new(&theme);
        assert_eq!(
            syntax.color("keyword"),
            Some(theme.colors.brand_foreground_1)
        );
        assert_eq!(
            syntax.color("string.special"),
            Some(theme.colors.palette_dark_orange_foreground_2),
            "a dotted name takes its first segment's colour"
        );
        assert_eq!(
            syntax.color("comment"),
            Some(theme.colors.neutral_foreground_3)
        );
        assert_eq!(
            syntax.color("variable"),
            None,
            "plain names keep the text colour"
        );
        let distinct: std::collections::BTreeSet<String> = [
            "comment",
            "keyword",
            "string",
            "number",
            "function",
            "type",
            "attribute",
        ]
        .into_iter()
        .map(|name| format!("{:?}", syntax.color(name)))
        .collect();
        assert_eq!(
            distinct.len(),
            7,
            "{appearance:?}: seven kinds, seven colours"
        );
    }
}

// Leaving the editor from the keyboard (audit finding 30).

/// One line, so an indent or an outdent of it is the only change there can
/// be.
const LINE: &str = "let total = 1 + 2;";

/// A form of three stops: a button, an editor over `text` in the box
/// `"stage"`, a button. The buttons are found by their ids, `before` and
/// `after`.
fn mount_between_buttons(
    cx: &mut TestAppContext,
    text: &'static str,
) -> (AnyWindowHandle, Entity<EditorState>) {
    let slot: Rc<RefCell<Option<Entity<EditorState>>>> = Default::default();
    let window = mount(cx, WINDOW, {
        let slot = slot.clone();
        move |_, _: &mut Context<Fixture>| {
            vec![
                Button::new("before").label("Before").into_any_element(),
                div()
                    .id("stage")
                    .test_support()
                    .w(BOX.width)
                    .h(BOX.height)
                    .children(
                        slot.borrow()
                            .as_ref()
                            .map(|state| Editor::new(state).accessibility_label("Source")),
                    )
                    .into_any_element(),
                Button::new("after").label("After").into_any_element(),
            ]
        }
    });
    let state = on(cx, window, |window, cx| {
        cx.new(|cx| EditorState::new(window, cx).default_value(text))
    });
    *slot.borrow_mut() = Some(state.clone());
    settle(cx, window);
    (window, state)
}

/// Which of the form's three stops holds the keyboard focus.
fn stop(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    state: &Entity<EditorState>,
) -> &'static str {
    on(cx, window, |window, cx| {
        let mut focused = Vec::new();
        if state
            .read(cx)
            .presentation()
            .focus_handle()
            .is_focused(window)
        {
            focused.push("editor");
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
    })
}

/// Whether `text` is [`LINE`] with an indent before it and nothing else.
fn is_indented(text: &str) -> bool {
    text.len() > LINE.len() && text.trim_start() == LINE && text.ends_with(LINE)
}

/// Presses Tab and says that it indented the line and kept the focus: what
/// Tab does in an editor whose exit is not armed. Shift+Tab then takes the
/// indent back out, so the text is [`LINE`] again.
#[track_caller]
fn assert_tab_indents(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    state: &Entity<EditorState>,
) {
    assert_eq!(value(cx, state), LINE);
    press(cx, window, "tab");
    assert!(
        is_indented(&value(cx, state)),
        "Tab indents: {:?}",
        value(cx, state)
    );
    assert_eq!(stop(cx, window, state), "editor");
    press(cx, window, "shift-tab");
    assert_eq!(value(cx, state), LINE, "Shift+Tab outdents");
    assert_eq!(stop(cx, window, state), "editor");
}

#[gpui_kit::test]
fn tab_alone_indents_and_shift_tab_outdents(cx: &mut TestAppContext) {
    let (window, state) = mount_between_buttons(cx, LINE);
    caret_at(cx, window, &state, 0);
    assert_tab_indents(cx, window, &state);
    // And again: no key of the first round armed anything.
    assert_tab_indents(cx, window, &state);
}

#[gpui_kit::test]
fn escape_then_tab_moves_on_and_escape_then_shift_tab_moves_back(cx: &mut TestAppContext) {
    let (window, state) = mount_between_buttons(cx, LINE);
    caret_at(cx, window, &state, 0);

    press(cx, window, "escape");
    assert_eq!(stop(cx, window, &state), "editor", "Escape moves nothing");
    press(cx, window, "tab");
    assert_eq!(stop(cx, window, &state), "after");
    assert_eq!(value(cx, &state), LINE);

    // Back in, by the ordinary Shift+Tab of the button after it. The exit
    // was used up, and leaving ended it besides: Tab indents again.
    press(cx, window, "shift-tab");
    assert_eq!(stop(cx, window, &state), "editor");
    assert_tab_indents(cx, window, &state);

    press(cx, window, "escape");
    press(cx, window, "shift-tab");
    assert_eq!(stop(cx, window, &state), "before");
    assert_eq!(value(cx, &state), LINE);

    press(cx, window, "tab");
    assert_eq!(stop(cx, window, &state), "editor");
    assert_tab_indents(cx, window, &state);
}

// Escape has a use of its own with a hover open: it closes it, and that is
// all it does. The Escape after it, which Base passes on, arms the exit.
#[gpui_kit::test]
fn escape_with_a_hover_open_only_closes_it(cx: &mut TestAppContext) {
    let (window, state) = mount_between_buttons(cx, LINE);
    caret_at(cx, window, &state, 0);
    on(cx, window, |_, cx| {
        state.update(cx, |state, cx| {
            // A language server's answer about `let`, as Base is handed one.
            let hover = serde_json::from_value(serde_json::json!({ "contents": "A binding." }))
                .expect("a hover");
            state.present_hover(0..3, hover, cx);
        })
    });
    settle(cx, window);
    assert!(cx.update(|cx| state.read(cx).hover_popover().is_some()));

    press(cx, window, "escape");
    assert!(
        cx.update(|cx| state.read(cx).hover_popover().is_none()),
        "Escape closed the hover"
    );
    assert_tab_indents(cx, window, &state);

    press(cx, window, "escape");
    press(cx, window, "tab");
    assert_eq!(stop(cx, window, &state), "after");
    assert_eq!(value(cx, &state), LINE);
}

// The same with a second caret: Escape goes back to one, and does not arm.
#[gpui_kit::test]
fn escape_with_several_carets_only_collapses_them(cx: &mut TestAppContext) {
    let (window, state) = mount_between_buttons(cx, "a\nb");
    caret_at(cx, window, &state, 0);
    // Base's binding for a caret on the line below.
    press(
        cx,
        window,
        if cfg!(target_os = "macos") {
            "cmd-alt-down"
        } else if cfg!(target_os = "windows") {
            "ctrl-alt-down"
        } else {
            "shift-alt-down"
        },
    );
    on(cx, window, |window, cx| window.input("x", cx));
    settle(cx, window);
    assert_eq!(value(cx, &state), "xa\nxb", "there are two carets");

    press(cx, window, "escape");
    press(cx, window, "tab");
    assert_eq!(stop(cx, window, &state), "editor", "the exit is not armed");
    let indented = value(cx, &state);
    assert_ne!(indented, "xa\nxb", "Tab indented");
    on(cx, window, |window, cx| window.input("y", cx));
    settle(cx, window);
    assert_eq!(
        value(cx, &state).matches('y').count(),
        1,
        "Escape left one caret"
    );

    press(cx, window, "escape");
    let before = value(cx, &state);
    press(cx, window, "tab");
    assert_eq!(stop(cx, window, &state), "after");
    assert_eq!(value(cx, &state), before);
}

// The armed exit ends at the next key, whatever it is. An arrow is bound,
// as nearly every key in an editor is, so no key listener ever sees it.
#[gpui_kit::test]
fn a_key_that_is_not_tab_ends_the_armed_exit(cx: &mut TestAppContext) {
    let (window, state) = mount_between_buttons(cx, LINE);
    caret_at(cx, window, &state, 0);

    press(cx, window, "escape");
    press(cx, window, "right");
    press(cx, window, "left");
    assert_tab_indents(cx, window, &state);

    // A key nothing is bound to.
    press(cx, window, "escape");
    press(cx, window, "f9");
    assert_tab_indents(cx, window, &state);
}

// Text that arrives without a key: here Paste chosen from a menu, which
// dispatches the action with no keystroke for anything to see.
#[gpui_kit::test]
fn an_edit_ends_the_armed_exit(cx: &mut TestAppContext) {
    let (window, state) = mount_between_buttons(cx, LINE);
    caret_at(cx, window, &state, LINE.len());

    press(cx, window, "escape");
    on(cx, window, |window, cx| {
        cx.write_to_clipboard(ClipboardItem::new_string("!".into()));
        window.dispatch_action(Box::new(Paste), cx);
    });
    settle(cx, window);
    assert_eq!(value(cx, &state), format!("{LINE}!"));
    press(cx, window, "tab");
    assert_eq!(stop(cx, window, &state), "editor");
    assert_ne!(value(cx, &state), format!("{LINE}!"), "Tab indented");
}

#[gpui_kit::test]
fn a_click_in_the_editor_ends_the_armed_exit(cx: &mut TestAppContext) {
    let (window, state) = mount_between_buttons(cx, LINE);
    caret_at(cx, window, &state, 0);

    press(cx, window, "escape");
    on(cx, window, |window, cx| window.click(part::FRAME, cx));
    settle(cx, window);
    caret_at(cx, window, &state, 0);
    assert_tab_indents(cx, window, &state);
}

// The focus goes elsewhere and comes back, with no key and no click in the
// editor between. GPUI tells of a focus change only in the active window,
// which a test's window is not until it is made so.
#[gpui_kit::test]
fn losing_the_focus_ends_the_armed_exit(cx: &mut TestAppContext) {
    let (window, state) = mount_between_buttons(cx, LINE);
    on(cx, window, |window, _| window.activate_window());
    caret_at(cx, window, &state, 0);

    press(cx, window, "escape");
    on(cx, window, |window, cx| window.blur(cx));
    settle(cx, window);
    assert_eq!(stop(cx, window, &state), "<nothing>");
    caret_at(cx, window, &state, 0);
    assert_tab_indents(cx, window, &state);
}

// So does the window ceasing to be the active one: the focus the editor had
// is not the keyboard's any more.
#[gpui_kit::test]
fn deactivating_the_window_ends_the_armed_exit(cx: &mut TestAppContext) {
    let (window, state) = mount_between_buttons(cx, LINE);
    on(cx, window, |window, _| window.activate_window());
    caret_at(cx, window, &state, 0);

    press(cx, window, "escape");
    VisualTestContext::from_window(window, cx).deactivate_window();
    settle(cx, window);
    on(cx, window, |window, _| window.activate_window());
    settle(cx, window);
    assert_eq!(stop(cx, window, &state), "editor");
    assert_tab_indents(cx, window, &state);
}

// A second Escape is a key like any other, and ends the exit; but Base
// passes it on as it did the first, which arms it again.
#[gpui_kit::test]
fn a_second_escape_leaves_the_exit_armed(cx: &mut TestAppContext) {
    let (window, state) = mount_between_buttons(cx, LINE);
    caret_at(cx, window, &state, 0);

    press(cx, window, "escape");
    press(cx, window, "escape");
    press(cx, window, "shift-tab");
    assert_eq!(stop(cx, window, &state), "before");
    assert_eq!(value(cx, &state), LINE);
}

// A modifier pressed and let go alone is a keystroke of its own to GPUI,
// which reports it when the modifier is released. It is not a key for this:
// Shift held for Shift+Tab must not end the exit, and neither does a tap.
#[gpui_kit::test]
fn a_modifier_alone_leaves_the_exit_armed(cx: &mut TestAppContext) {
    let (window, state) = mount_between_buttons(cx, LINE);
    caret_at(cx, window, &state, 0);

    press(cx, window, "escape");
    {
        let mut window = VisualTestContext::from_window(window, cx);
        window.simulate_modifiers_change(Modifiers::shift());
        window.simulate_modifiers_change(Modifiers::none());
    }
    settle(cx, window);
    press(cx, window, "shift-tab");
    assert_eq!(stop(cx, window, &state), "before");
    assert_eq!(value(cx, &state), LINE);
}

// Arming is one editor's. Tab from the armed one lands in the next, where
// Tab indents.
#[gpui_kit::test]
fn the_armed_exit_belongs_to_one_editor(cx: &mut TestAppContext) {
    let slot: Rc<RefCell<Vec<Entity<EditorState>>>> = Default::default();
    let window = mount(cx, WINDOW, {
        let slot = slot.clone();
        move |_, _: &mut Context<Fixture>| {
            slot.borrow()
                .iter()
                .enumerate()
                .map(|(index, state)| {
                    div()
                        .w(BOX.width)
                        .h(px(120.))
                        .child(Editor::new(state).id(("editor", index)))
                        .into_any_element()
                })
                .collect()
        }
    });
    let states: Vec<Entity<EditorState>> = on(cx, window, |window, cx| {
        (0..2)
            .map(|_| cx.new(|cx| EditorState::new(window, cx).default_value(LINE)))
            .collect()
    });
    *slot.borrow_mut() = states.clone();
    settle(cx, window);
    let focused = |cx: &mut TestAppContext, state: &Entity<EditorState>| {
        on(cx, window, |window, cx| {
            state
                .read(cx)
                .presentation()
                .focus_handle()
                .is_focused(window)
        })
    };

    caret_at(cx, window, &states[0], 0);
    press(cx, window, "escape");
    press(cx, window, "tab");
    assert!(focused(cx, &states[1]), "Tab left the first editor");
    assert_eq!(value(cx, &states[0]), LINE);

    press(cx, window, "tab");
    assert!(focused(cx, &states[1]), "and indents in the second");
    assert!(is_indented(&value(cx, &states[1])));
}

// A surrounding dialog must only lose Escape while F8 details are present.
#[gpui_kit::test]
fn escape_still_reaches_a_handler_above_the_editor(cx: &mut TestAppContext) {
    let slot: Rc<RefCell<Option<Entity<EditorState>>>> = Default::default();
    let heard = Rc::new(RefCell::new(0));
    let window = mount(cx, WINDOW, {
        let (slot, heard) = (slot.clone(), heard.clone());
        move |_, _: &mut Context<Fixture>| {
            let heard = heard.clone();
            vec![
                div()
                    .w(BOX.width)
                    .h(BOX.height)
                    .on_action(move |_: &Escape, _, _| *heard.borrow_mut() += 1)
                    .children(slot.borrow().as_ref().map(Editor::new))
                    .into_any_element(),
                Button::new("after").label("After").into_any_element(),
            ]
        }
    });
    let state = on(cx, window, |window, cx| {
        cx.new(|cx| EditorState::new(window, cx).default_value(LINE))
    });
    *slot.borrow_mut() = Some(state.clone());
    settle(cx, window);

    caret_at(cx, window, &state, 0);
    state.update(cx, |state, cx| {
        state.diagnostics_mut().unwrap().push(Diagnostic::new(
            Position::new(0, 0)..Position::new(0, 3),
            "Check this binding",
        ));
        cx.notify();
    });
    press(cx, window, "f8");
    press(cx, window, "escape");
    assert_eq!(*heard.borrow(), 0, "Escape dismissed the inspection");

    press(cx, window, "f8");
    state.update(cx, |state, cx| {
        state.diagnostics_mut().unwrap().clear();
        cx.notify();
    });
    settle(cx, window);
    press(cx, window, "escape");
    assert_eq!(*heard.borrow(), 1);
    press(cx, window, "tab");
    let after = on(cx, window, |window, _| {
        window.find("after").focused() == Some(true)
    });
    assert!(after, "and the exit was armed all the same");
}

#[gpui_kit::test]
fn composing_escape_unmarks_once_without_arming_exit_and_composing_tab_stays(
    cx: &mut TestAppContext,
) {
    use gpui_kit::ElementInputHandler;
    use gpui_kit::test::TestInput;
    use std::cell::Cell;

    let slot: Rc<RefCell<Option<Entity<EditorState>>>> = Default::default();
    let heard = Rc::new(Cell::new(0));
    let window = mount(cx, WINDOW, {
        let (slot, heard) = (slot.clone(), heard.clone());
        move |_, _: &mut Context<Fixture>| {
            let heard = heard.clone();
            vec![
                div()
                    .id("stage")
                    .test_support()
                    .w(BOX.width)
                    .h(BOX.height)
                    .on_action(move |_: &Escape, _, _| heard.set(heard.get() + 1))
                    .children(slot.borrow().as_ref().map(Editor::new))
                    .into_any_element(),
                Button::new("after").label("After").into_any_element(),
            ]
        }
    });
    let state = on(cx, window, |window, cx| {
        cx.new(|cx| EditorState::new(window, cx).default_value("one\ntwo"))
    });
    *slot.borrow_mut() = Some(state.clone());
    settle(cx, window);

    // Shift+Up still extends selection across lines in Editor.
    caret_at(cx, window, &state, 4);
    press(cx, window, "shift-up");
    assert!(
        cx.update(|cx| !state.read(cx).selected_range().is_empty()),
        "Shift+Up must still extend selection in Editor"
    );

    caret_at(cx, window, &state, 0);
    on(cx, window, |window, cx| {
        let bounds = bounds_of(window, "stage");
        TestInput::new(ElementInputHandler::new(bounds, state.clone()), window)
            .compose_text(None, "に", None, cx);
        assert!(state.read(cx).is_composing());
    });
    let before_tab = value(cx, &state);
    press(cx, window, "tab");
    press(cx, window, "shift-tab");
    assert!(cx.update(|cx| state.read(cx).is_composing()));
    assert_eq!(
        value(cx, &state),
        before_tab,
        "composing Tab must not indent Editor"
    );

    // First Escape unmarks once and does NOT arm Editor's Escape-then-Tab exit.
    press(cx, window, "escape");
    assert!(cx.update(|cx| !state.read(cx).is_composing()));
    assert_eq!(heard.get(), 0, "composing Escape must not propagate");

    // Next Tab indents (proving exit was NOT armed by the composing Escape).
    press(cx, window, "tab");
    let focused_after = on(cx, window, |window, _| {
        window.find("after").focused() == Some(true)
    });
    assert!(
        !focused_after,
        "Tab after composing Escape must indent rather than leave Editor"
    );

    // Second Escape (not composing) arms exit and propagates, so Tab leaves.
    press(cx, window, "escape");
    assert_eq!(heard.get(), 1);
    press(cx, window, "tab");
    let focused_after = on(cx, window, |window, _| {
        window.find("after").focused() == Some(true)
    });
    assert!(focused_after, "second Escape + Tab leaves Editor");
}

#[gpui_kit::test]
fn editor_mounts_and_renders_with_custom_mono_font_features(cx: &mut TestAppContext) {
    use std::sync::Arc;

    use gpui_kit::FontFeatures;

    #[cfg(feature = "bundled-mono-font")]
    cx.update(|cx| fluent_assets::load_fonts(cx).expect("load bundled fonts"));

    let (window, state) = mount_editor(cx, "fn check(a: i32, b: i32) -> bool {\n    a != b\n}\n");

    #[cfg(feature = "bundled-mono-font")]
    cx.update(|cx| {
        assert_eq!(cx.fluent().mono_family.as_ref(), "JetBrains Mono NL");
    });

    let custom = FontFeatures(Arc::new(vec![
        ("calt".to_owned(), 1),
        ("liga".to_owned(), 1),
    ]));
    cx.update(|cx| {
        FluentTheme::update(|theme| theme.mono_font_features = custom.clone(), cx);
    });
    settle(cx, window);

    cx.update(|cx| {
        assert_eq!(cx.fluent().mono_font_features, custom);
        FluentTheme::change(FluentAppearance::Dark, cx);
        assert_eq!(cx.fluent().mono_font_features, custom);
    });
    settle(cx, window);

    let frame = on(cx, window, |window, _| bounds_of(window, part::FRAME));
    assert_eq!(frame.size, BOX);
    caret_at(cx, window, &state, 0);
    on(cx, window, |window, cx| window.input("// ok\n", cx));
    settle(cx, window);
    assert!(value(cx, &state).starts_with("// ok\n"));
}
