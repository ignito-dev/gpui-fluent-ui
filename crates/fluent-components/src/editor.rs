//! The code editor: source text with line numbers, a gutter and diagnostics.
//!
//! Restyled from upstream, not rebuilt. The editing engine is
//! [`gpui_kit::base::input::EditorState`] and its element: the rope, the
//! selections, undo, indentation, bracket pairing, wrapping, scrolling, the
//! line numbers, folding, the diagnostics' squiggles and every key binding.
//! Base paints all of that from colours the styled layer hands it, so what
//! this module adds is those colours, read from the theme each frame, the
//! frame around the editor, the Fluent scrollbar, and the message of the
//! diagnostic under the pointer or at the caret (F8).
//!
//! ```ignore
//! use gpui_fluent_ui::component::editor::{
//!     Diagnostic, DiagnosticSeverity, Editor, EditorState, Position,
//! };
//!
//! // Retained by the view, with `window` and `cx: &mut Context<Self>`:
//! let source = cx.new(|cx| EditorState::new(window, cx).default_value("fn main() {}\n"));
//! source.update(cx, |state, cx| {
//!     if let Some(diagnostics) = state.diagnostics_mut() {
//!         diagnostics.push(
//!             Diagnostic::new(Position::new(0, 3)..Position::new(0, 7), "`main` is never called")
//!                 .with_severity(DiagnosticSeverity::Warning),
//!         );
//!     }
//!     cx.notify();
//! });
//!
//! // In `render`: the editor fills its parent, so the box sizes it.
//! div().w_full().h_96().child(Editor::new(&source))
//! ```
//!
//! # Syntax highlighting
//!
//! There is none here. Base's editor takes a highlighter through a seam,
//! [`InputHighlighter`], and imports no parser. Upstream's tree-sitter
//! highlighter is in the styled layer, and the one function that installs it
//! on an editor is private to that layer, so it cannot be put on Base's editor
//! from outside. An application that has a highlighter gives it to the state
//! with [`EditorState::set_highlighter_factory`], and its styles are resolved
//! by [`SyntaxColors`], which this editor installs: the names a grammar uses
//! (`keyword`, `string`, `comment`, …) in colours of the Fluent palette.
//!
//! Folding comes from the same seam: the lines that fold are the ones a
//! highlighter reports, so without one nothing folds.
//!
//! Base composes the diagnostics' squiggles into a highlighter's styles and
//! draws none when no highlighter is installed. So that a diagnostic shows
//! without one, this editor installs a highlighter that styles nothing and
//! folds nothing, unless the application has installed its own.
//!
//! # Leaving the editor from the keyboard
//!
//! Tab indents and Shift+Tab outdents, so neither moves the focus. Escape,
//! then Tab, moves the focus on to the next stop; Escape, then Shift+Tab,
//! moves it back to the previous one. This is CodeMirror's convention.
//!
//! Base first handles Escape for menus, suggestions or multiple carets.
//! When Base passes Escape on, it arms the exit. If a diagnostic is
//! open, the editor dismisses it and consumes Escape. Otherwise the key
//! continues to the surrounding view.
//!
//! The exit stays armed until the next key, whatever it is: Tab or Shift+Tab
//! uses it, any other key does what it always does and Tab indents again
//! after it. A modifier pressed alone is not a key for this. It also ends
//! with any edit of the text, with a press of a mouse button inside the
//! frame, and when the focus leaves the editor or its window stops being the
//! active one.

use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

use fluent_assets::IconName;
use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::base::input::{
    DiagnosticColors, DiagnosticEntry, Escape, IndentInline, InputAccessibility, InputEditorStyle,
    OutdentInline,
};
use gpui_kit::base::{Scrollbar, StyledExt as _, TestSupportExt as _};
use gpui_kit::{
    Action as _, App, Context, Edges, ElementId, Entity, FocusHandle, HighlightStyle, Hsla,
    InteractiveElement as _, IntoElement, KeyBinding, Modifiers, ParentElement as _, RenderOnce,
    Role, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, Subscription,
    Unbind, Window, anchored, deferred, div, point, prelude::FluentBuilder as _,
};

pub use gpui_kit::base::input::{
    Diagnostic, DiagnosticSeverity, EditorState, FoldRange, HighlightStyleResolver, InputEdit,
    InputEvent, InputHighlighter, InputHighlighterFactory, Position, Rope, TabSize,
};

use crate::virtual_list::scrollbar_styles;
use crate::{Icon, PoliteStatus};

/// The key context of an editor's frame while its exit is armed: see
/// [`Keyboard`]. Base's editor, inside the frame, is the context `Input`.
const LEAVING_CONTEXT: &str = "FluentEditorLeaving";

/// Hands Tab and Shift+Tab back to focus traversal in an editor whose exit
/// is armed.
///
/// Base binds Tab to `IndentInline` and Shift+Tab to `OutdentInline` in every
/// input, and its editor handles both. Inside a frame that is leaving, and
/// only there, the two bindings are taken away, which leaves the keystroke to
/// the window root's own Tab: the one that moves the focus from any other
/// control, and keeps it inside a focus trap. The editor never hears of the
/// key, so nothing is indented.
///
/// A binding ranks above another of the same depth only if it was added
/// later, so this runs after `gpui_kit::base::init`.
pub(crate) fn init(cx: &mut App) {
    let editor = format!("{LEAVING_CONTEXT} > Input");
    cx.bind_keys([
        KeyBinding::new("tab", Unbind(IndentInline.name().into()), Some(&editor)),
        KeyBinding::new(
            "shift-tab",
            Unbind(OutdentInline.name().into()),
            Some(&editor),
        ),
    ]);
}

/// Each mode lasts until the next key, edit, pointer press or focus loss.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Editing,
    Leaving,
    Inspect(usize),
}

struct Keyboard {
    mode: Mode,
    _keys: Subscription,
    _edits: Subscription,
    _blur: Subscription,
}

impl Keyboard {
    fn new(
        state: &Entity<EditorState>,
        focus: &FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let this = cx.weak_entity();
        let source = state.downgrade();
        let handle = window.window_handle();
        Self {
            mode: Mode::Editing,
            // Every key ends it, the one that uses it included. A key that a
            // binding takes never reaches an element's key listeners (GPUI
            // dispatches bindings first, and stops there when one is
            // handled), and nearly every key in an editor is bound; an
            // interceptor is told of each keystroke before any of that. The
            // key itself is still dispatched against the frame as it was
            // last drawn, so the Tab that ends the exit is the one that uses
            // it.
            _keys: cx.intercept_keystrokes(move |event, window, cx| {
                if window.window_handle() != handle || event.keystroke.is_modifier_key() {
                    return;
                }
                // A pointer can show a diagnostic while another control owns Escape.
                if event.keystroke.key == "escape"
                    && let Some(source) = source.upgrade()
                    && source.read(cx).diagnostic_popover().is_some()
                {
                    source.update(cx, |state, cx| state.clear_diagnostic_popover(cx));
                }
                this.update(cx, |keyboard, cx| keyboard.set(Mode::Editing, cx))
                    .ok();
            }),
            // Text that arrives without a key: an input method's, a paste
            // from a menu.
            _edits: cx.subscribe(state, |keyboard, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    keyboard.set(Mode::Editing, cx);
                }
            }),
            _blur: cx.on_focus_out(focus, window, |keyboard, _, _, cx| {
                keyboard.set(Mode::Editing, cx)
            }),
        }
    }

    fn set(&mut self, mode: Mode, cx: &mut Context<Self>) {
        if self.mode != mode {
            self.mode = mode;
            cx.notify();
        }
    }
}

/// The highlighter the editor installs when the application has none: every
/// run of text is unstyled and no line folds.
///
/// Base composes a diagnostic's squiggle into the highlighter's styles
/// (`gpui-base` `src/input/base/element.rs:3507-3517` returns before the
/// diagnostics when there is no highlighter), so an editor with none would
/// draw no squiggle.
struct Unhighlighted(SharedString);

impl InputHighlighter for Unhighlighted {
    fn language(&self) -> SharedString {
        self.0.clone()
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
        _: &dyn HighlightStyleResolver,
    ) -> Vec<(Range<usize>, HighlightStyle)> {
        vec![(range.clone(), HighlightStyle::default())]
    }

    fn fold_ranges(&self, _: &Rope) -> Vec<FoldRange> {
        Vec::new()
    }
}

/// The element ids of the editor's parts, below the editor frame's own id.
///
/// With `test-support` each part is observed under its id, so a UI test can
/// find the box the part was laid out at.
pub mod part {
    /// The frame: the stroke and surface around the editor. It is the
    /// frame's id unless [`Editor::id`](super::Editor::id) gives another.
    pub const FRAME: &str = "editor";
    /// The diagnostic shown by hover or F8.
    pub const DIAGNOSTIC: &str = "editor-diagnostic";
}

/// A Fluent 2 code editor: upstream's editor in a frame, drawn from the
/// theme.
///
/// The state is retained by the caller, as a text field's is. The editor
/// fills its parent unless it is sized through [`Styled`].
///
/// Tab indents, so the keyboard leaves the editor with Escape and then Tab,
/// or Escape and then Shift+Tab to go back: see "Leaving the editor from the
/// keyboard" in the module's documentation.
#[derive(IntoElement)]
#[must_use]
pub struct Editor {
    id: ElementId,
    state: Entity<EditorState>,
    accessibility_label: Option<SharedString>,
    style: StyleRefinement,
}

impl Editor {
    /// An editor of `state`'s text, whose frame is observed under
    /// [`part::FRAME`] until given an [`id`](Self::id).
    pub fn new(state: &Entity<EditorState>) -> Self {
        Self {
            id: part::FRAME.into(),
            state: state.clone(),
            accessibility_label: None,
            style: StyleRefinement::default(),
        }
    }

    /// Gives the frame an id of its own, for a window with more than one
    /// editor: the frame is observed under it in place of [`part::FRAME`].
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = id.into();
        self
    }

    /// Names the editor for assistive technology: what the text is.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }
}

impl Styled for Editor {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Fluent's colours for the names a grammar gives its tokens.
///
/// A highlighter marks a range with a name such as `keyword` or
/// `string.special`; the first segment of the name chooses the colour, from
/// the second foreground of the shared palette, which is made for text on a
/// neutral surface. In high contrast every one of those is the text colour,
/// so highlighting tells nothing apart there, by the theme's design.
#[derive(Clone, Debug, PartialEq)]
pub struct SyntaxColors {
    comment: Hsla,
    keyword: Hsla,
    string: Hsla,
    number: Hsla,
    function: Hsla,
    type_: Hsla,
    attribute: Hsla,
    punctuation: Hsla,
}

impl SyntaxColors {
    /// The palette `theme` gives each kind of token.
    pub fn new(theme: &FluentTheme) -> Self {
        let colors = &theme.colors;
        Self {
            comment: colors.neutral_foreground_3,
            keyword: colors.brand_foreground_1,
            string: colors.palette_dark_orange_foreground_2,
            number: colors.palette_green_foreground_2,
            function: colors.palette_purple_foreground_2,
            type_: colors.palette_teal_foreground_2,
            attribute: colors.palette_berry_foreground_2,
            punctuation: colors.neutral_foreground_2,
        }
    }

    /// The colour of the token named `name`, if the name is one of the kinds
    /// this palette knows.
    pub fn color(&self, name: &str) -> Option<Hsla> {
        let kind = name.split('.').next().unwrap_or(name);
        Some(match kind {
            "comment" => self.comment,
            "keyword" | "boolean" | "include" | "conditional" | "repeat" => self.keyword,
            "string" | "character" | "escape" => self.string,
            "number" | "float" | "constant" => self.number,
            "function" | "method" | "constructor" => self.function,
            "type" | "namespace" | "module" => self.type_,
            "attribute" | "tag" | "label" | "property" => self.attribute,
            "punctuation" | "operator" => self.punctuation,
            _ => return None,
        })
    }
}

impl HighlightStyleResolver for SyntaxColors {
    fn style(&self, name: &str) -> Option<HighlightStyle> {
        self.color(name).map(|color| HighlightStyle {
            color: Some(color),
            ..HighlightStyle::default()
        })
    }
}

/// Include zero-width markers, but leave the end of a nonempty range to the
/// next diagnostic when two ranges meet.
fn at_caret(state: &EditorState) -> Option<&DiagnosticEntry> {
    let cursor = state.cursor();
    state
        .diagnostics()?
        .range(cursor..cursor + 1)
        .find(|entry| {
            entry.range.contains(&cursor) || (entry.range.is_empty() && entry.range.start == cursor)
        })
}

/// The colour a diagnostic of `severity` is marked in.
fn severity_color(severity: DiagnosticSeverity, colors: &DiagnosticColors) -> Hsla {
    match severity {
        DiagnosticSeverity::Error => colors.error,
        DiagnosticSeverity::Warning => colors.warning,
        DiagnosticSeverity::Info => colors.info,
        DiagnosticSeverity::Hint => colors.hint,
    }
}

impl Editor {
    fn build_frame(self, window: &mut Window, cx: &mut App) -> impl Styled + IntoElement {
        // Keep the frame and its live region current inside a cached view.
        crate::row::redraw_with(self.id.clone(), &self.state, window, cx);
        let presentation = self.state.read(cx).presentation();
        let focused = presentation.focus_handle().is_focused(window);
        let keyboard = window.use_keyed_state(
            ElementId::from(("fluent-editor-exit", self.state.entity_id())),
            cx,
            {
                let state = self.state.clone();
                let focus = presentation.focus_handle().clone();
                move |window, cx| Keyboard::new(&state, &focus, window, cx)
            },
        );
        let mode = keyboard.read(cx).mode;

        let (diagnostics, editor_style, paddings) = {
            let theme = cx.fluent();
            let colors = &theme.colors;
            // As the text field's: the brand colour, let through enough for the
            // glyphs it covers to show.
            let mut selection = colors.brand_background;
            selection.a = 0.4;
            let diagnostics = DiagnosticColors {
                error: colors.status_danger_foreground_1,
                warning: colors.status_warning_foreground_1,
                info: colors.compound_brand_foreground_1,
                hint: colors.neutral_foreground_3,
            };
            let fold_color = colors.neutral_foreground_3;
            let fold_edge = theme.spacing.horizontal.m;
            // Base paints the text, the gutter, the selection, the caret and the
            // squiggles itself, from what is projected here. Projecting every
            // frame keeps them in step with the theme; none of these setters
            // notifies, so it is safe while rendering.
            let editor_style = InputEditorStyle {
                foreground: colors.neutral_foreground_1,
                muted_foreground: colors.neutral_foreground_3,
                background: colors.neutral_background_1,
                border: colors.neutral_stroke_2,
                selection,
                caret: colors.neutral_foreground_1,
                diagnostics,
                highlight_styles: Arc::new(SyntaxColors::new(theme)),
                editor_invisible: Some(colors.neutral_foreground_disabled),
                // Not a hover or a selected background: in high contrast those
                // are the highlight colour, which wants the highlight's text
                // colour on it, and Base paints a line's text in one colour
                // whether or not the caret is on it.
                editor_active_line: Some(colors.neutral_background_3),
                editor_gutter_background: Some(colors.neutral_background_2),
                fold_icon_renderer: Some(Rc::new(move |_, folded| {
                    let name = if folded {
                        IconName::ChevronRight
                    } else {
                        IconName::ChevronDown
                    };
                    Icon::new(name)
                        .with_edge(fold_edge)
                        .with_color(fold_color)
                        .into_any_element()
                })),
            };
            let paddings = Edges {
                top: theme.spacing.vertical.s,
                right: theme.spacing.horizontal.m,
                bottom: theme.spacing.vertical.s,
                left: theme.spacing.horizontal.m,
            };
            (diagnostics, editor_style, paddings)
        };
        let label = self.accessibility_label;
        self.state.update(cx, |state, _| {
            // Only if the application has not installed a highlighter of its
            // own. Base makes the highlighter from this the next time it
            // updates one, which a state given its text is waiting to do.
            state.ensure_highlighter_factory(Rc::new(|language| {
                Some(Box::new(Unhighlighted(SharedString::new(language))))
            }));
            state.set_editor_style(editor_style);
            state.set_editor_paddings(paddings);
            state.set_scrollbar_renderer(Some(Rc::new(|context, _, cx| {
                Scrollbar::new(&context)
                    .placement(context.placement())
                    .styles(scrollbar_styles(cx))
                    .into_any_element()
            })));
            // The editor holds the keyboard focus, so Base puts the role, the
            // name and the live text on it.
            state.set_accessibility(
                InputAccessibility::new(Some(Role::MultilineTextInput)).with_label(label),
            );
        });
        let theme = cx.fluent();
        let colors = &theme.colors;

        // Re-read the live set so replacing diagnostics cannot leave stale details.
        let state = self.state.read(cx);
        let inspected = (focused && mode == Mode::Inspect(state.cursor()))
            .then(|| at_caret(state))
            .flatten();
        let announcement = inspected.map(|entry| {
            let start = entry.diagnostic.range.start;
            SharedString::from(format!(
                "{:?} at line {}, column {}: {}",
                entry.severity,
                start.line + 1,
                start.character + 1,
                entry.message
            ))
        });
        let inspecting = inspected.is_some();
        // Base remembers a clone until the next pointer move. Discard it if
        // the application replaced or cleared the diagnostics in the meantime.
        let hovered = state.diagnostic_popover().filter(|hover| {
            let start = hover.range.start;
            state.diagnostics().is_some_and(|set| {
                set.range(start..start + 1)
                    .any(|entry| entry == hover.as_ref())
            })
        });
        let message = inspected.or(hovered.as_deref()).and_then(|entry| {
            // Only the caret is guaranteed to fit for a multi-line diagnostic.
            let range = if inspecting {
                state.range_to_bounds(&(state.cursor()..state.cursor()))?
            } else {
                state.range_to_bounds(&entry.range)?
            };
            let color = severity_color(entry.severity, &diagnostics);
            let surface = div()
                .id(part::DIAGNOSTIC)
                .test_support()
                .occlude()
                .max_w(theme.spacing.horizontal.xxxl * 12.)
                .px(theme.spacing.horizontal.m_nudge)
                .py(theme.spacing.vertical.s_nudge)
                .bg(colors.neutral_background_1)
                .border(theme.stroke.thin)
                .border_color(color)
                .rounded(theme.radius.medium)
                .shadow(theme.shadows.shadow_8.clone())
                .text_color(colors.neutral_foreground_1)
                .font_family(theme.font_family.clone())
                .font_features(theme.font_features.clone())
                .text_size(theme.typography.caption_1.size)
                .line_height(theme.typography.caption_1.line_height)
                .child(
                    announcement
                        .clone()
                        .unwrap_or_else(|| entry.message.clone()),
                );
            let below = point(range.left(), range.bottom() + theme.spacing.vertical.xs);
            Some(
                deferred(
                    anchored()
                        .position(below)
                        .snap_to_window_with_margin(theme.spacing.horizontal.s)
                        .child(surface),
                )
                .with_priority(crate::layer::current()),
            )
        });

        div()
            .id(self.id)
            .test_support()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .overflow_hidden()
            .bg(colors.neutral_background_1)
            .border(theme.stroke.thin)
            .border_color(if focused {
                colors.compound_brand_stroke
            } else {
                colors.neutral_stroke_1
            })
            .rounded(theme.radius.medium)
            .text_color(colors.neutral_foreground_1)
            .font_family(theme.mono_family.clone())
            .font_features(theme.mono_font_features.clone())
            .text_size(theme.typography.body_1.size)
            .line_height(theme.editor_line_height)
            // Where Tab is handed back to focus traversal: see `init`.
            .map(|frame| {
                let extra: &[&str] = if mode == Mode::Leaving {
                    &[LEAVING_CONTEXT]
                } else {
                    &[]
                };
                crate::row::guard_composing(frame, &self.state, extra, window, cx)
            })
            .on_key_down({
                let keyboard = keyboard.clone();
                let source = self.state.clone();
                move |event, window, cx| {
                    if event.keystroke.key != "f8"
                        || event.keystroke.modifiers != Modifiers::default()
                    {
                        return;
                    }
                    let editor = source.read(cx);
                    let input = editor.presentation();
                    if input.is_disabled()
                        || !input.focus_handle().is_focused(window)
                        || editor.is_composing()
                        || at_caret(editor).is_none()
                    {
                        return;
                    }
                    let offset = editor.cursor();
                    source.update(cx, |state, cx| state.clear_diagnostic_popover(cx));
                    keyboard.update(cx, |keyboard, cx| keyboard.set(Mode::Inspect(offset), cx));
                    cx.stop_propagation();
                }
            })
            // Base's editor is asked first, being the focused element, and
            // an Escape it has a use for stops there. One that reaches the
            // frame is one it passed on: that arms the exit, and closes
            // the inspection before a surrounding dialog can take Escape.
            .on_action({
                let keyboard = keyboard.clone();
                let showing_diagnostic = message.is_some();
                move |_: &Escape, _, cx| {
                    keyboard.update(cx, |keyboard, cx| keyboard.set(Mode::Leaving, cx));
                    if !showing_diagnostic {
                        cx.propagate();
                    }
                }
            })
            .capture_any_mouse_down({
                let keyboard = keyboard.clone();
                move |_, _, cx| keyboard.update(cx, |keyboard, cx| keyboard.set(Mode::Editing, cx))
            })
            // Base drops the message when the pointer moves to other text;
            // one that leaves the editor altogether takes it away too.
            .on_hover({
                let state = self.state.clone();
                move |hovered, _, cx| {
                    if !*hovered {
                        state.update(cx, |state, cx| state.clear_diagnostic_popover(cx));
                    }
                }
            })
            .child(gpui_kit::base::input::Editor::new(&self.state))
            .child(
                PoliteStatus::new("editor-diagnostic-status")
                    .focus(presentation.focus_handle())
                    .message(announcement),
            )
            .children(message)
            .refine_style(&self.style)
    }
}

impl RenderOnce for Editor {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.build_frame(window, cx)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui_kit::base::Root;
    use gpui_kit::test::TestWindowExt as _;
    use gpui_kit::{AppContext as _, FontFeatures, Render, TestAppContext, px, size};

    use super::*;

    struct FrameHarness {
        state: Entity<EditorState>,
        instance_override: Option<FontFeatures>,
        captured: Rc<RefCell<Option<Option<FontFeatures>>>>,
    }

    impl Render for FrameHarness {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let mut editor = Editor::new(&self.state);
            if let Some(features) = &self.instance_override {
                editor = editor.font_features(features.clone());
            }
            let mut frame = editor.build_frame(window, cx);
            *self.captured.borrow_mut() =
                Some(Styled::style(&mut frame).text.font_features.clone());
            frame
        }
    }

    #[gpui_kit::test]
    fn editor_frame_applies_mono_font_features_and_respects_overrides(cx: &mut TestAppContext) {
        cx.update(crate::init);

        let captured: Rc<RefCell<Option<Option<FontFeatures>>>> = Rc::default();
        let harness_slot: Rc<RefCell<Option<Entity<FrameHarness>>>> = Rc::default();
        let window = cx.open_window(size(px(560.), px(300.)), {
            let captured = captured.clone();
            let harness_slot = harness_slot.clone();
            move |window, cx| {
                let state = cx.new(|cx| EditorState::new(window, cx).default_value("a != b -> c"));
                let view = cx.new(|_| FrameHarness {
                    state,
                    instance_override: None,
                    captured: captured.clone(),
                });
                *harness_slot.borrow_mut() = Some(view.clone());
                Root::new(view, window, cx)
            }
        });
        let harness = harness_slot.borrow().clone().expect("harness view");

        cx.run_until_parked();
        cx.update_window(window.into(), |_, window, cx| window.render_frame(cx))
            .expect("render default frame");

        let (default_mono, ui_features) = cx.update(|cx| {
            let theme = cx.fluent();
            (
                theme.mono_font_features.clone(),
                theme.font_features.clone(),
            )
        });
        assert_eq!(
            default_mono.tag_value_list(),
            [("calt".to_owned(), 0), ("liga".to_owned(), 0)]
        );
        assert_eq!(ui_features.tag_value_list(), [("kern".to_owned(), 1)]);
        assert_eq!(
            captured.borrow().as_ref().expect("captured default frame"),
            &Some(default_mono)
        );
        assert_ne!(
            captured.borrow().as_ref().expect("captured default frame"),
            &Some(ui_features)
        );

        let theme_override = FontFeatures(Arc::new(vec![
            ("calt".to_owned(), 1),
            ("ss01".to_owned(), 1),
        ]));
        cx.update(|cx| {
            FluentTheme::update(
                |theme| theme.mono_font_features = theme_override.clone(),
                cx,
            );
        });
        cx.update_window(window.into(), |_, window, cx| window.render_frame(cx))
            .expect("render theme-updated frame");
        assert_eq!(
            captured
                .borrow()
                .as_ref()
                .expect("captured theme-updated frame"),
            &Some(theme_override)
        );

        let instance_override = FontFeatures(Arc::new(vec![
            ("liga".to_owned(), 1),
            ("zero".to_owned(), 1),
        ]));
        cx.update(|cx| {
            harness.update(cx, |harness, cx| {
                harness.instance_override = Some(instance_override.clone());
                cx.notify();
            });
        });
        cx.update_window(window.into(), |_, window, cx| window.render_frame(cx))
            .expect("render instance-overridden frame");
        assert_eq!(
            captured
                .borrow()
                .as_ref()
                .expect("captured instance-overridden frame"),
            &Some(instance_override)
        );
    }
}
