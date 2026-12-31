//! Textarea: a text field of several lines.

use std::{cell::Cell, rc::Rc};

use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
pub use gpui_kit::base::input::TextareaState;
use gpui_kit::base::{
    Easing, InputBase, LayoutDirection, LogicalStyledExt as _, RoleOverride, Scrollbar,
    StyledExt as _, TestSupportExt as _, Transition,
    input::{IndentInline, InputAccessibility, InputEditorStyle, OutdentInline},
    transition,
};
use gpui_kit::{
    Action as _, App, AppContext as _, BoxShadow, CursorStyle, DefiniteLength, Edges, ElementId,
    Empty, Entity, EntityId, FocusHandle, FontFeatures, Hsla, InteractiveElement as _, IntoElement,
    KeyBinding, Length, MouseButton, ParentElement as _, PathBuilder, Pixels, Point, RenderOnce,
    Role, SharedString, Size, StatefulInteractiveElement as _, StyleRefinement, Styled, Unbind,
    Window, canvas, div, point, prelude::FluentBuilder as _, px, relative, size,
};

use crate::pointer::Hover;
use crate::{
    FluentSize, Sizable, TextRole,
    input::{ChangeHandler, relay_change},
};

/// The key context of a textarea's frame. Base's editor, inside it, is the
/// context `Input`.
const CONTEXT: &str = "FluentTextarea";

/// Gives Tab and Shift+Tab in a textarea back to focus traversal.
///
/// Base binds Tab to `IndentInline` and Shift+Tab to `OutdentInline` in every
/// input, and every multi-line one handles them: Tab types a tab character
/// and Shift+Tab outdents, so the keyboard cannot leave. A form's textarea
/// wants what a native one does, and Fluent UI React's: Tab moves on.
///
/// The two bindings are taken away where the editor is inside a Fluent
/// textarea, and only there. What is left for the keystroke is what a
/// single-line input has always fallen through to: the window root's own Tab,
/// which moves the focus and keeps it inside a focus trap. The editor never
/// hears of the key, so nothing is typed and nothing is indented.
///
/// A binding ranks above another of the same depth only if it was added
/// later, so this runs after `gpui_kit::base::init`.
pub(crate) fn init(cx: &mut App) {
    let editor = format!("{CONTEXT} > Input");
    cx.bind_keys([
        KeyBinding::new("tab", Unbind(IndentInline.name().into()), Some(&editor)),
        KeyBinding::new(
            "shift-tab",
            Unbind(OutdentInline.name().into()),
            Some(&editor),
        ),
    ]);
}

/// The element ids of a textarea's parts, below the textarea frame's own id.
///
/// With `test-support` each part is observed under its id, so a UI test or
/// the screenshot harness can find the box the part was laid out at.
pub mod part {
    /// The box the text is edited in, inside the frame's stroke: the border
    /// box of Fluent UI React's `textarea` slot, padding included.
    pub const TEXTAREA: &str = "textarea";
    /// The grip in the bottom corner of a textarea the user can resize.
    pub const RESIZE_GRIP: &str = "resize-grip";
}

/// How a textarea's surface is drawn.
///
/// All five share the focus underline; they differ in the fill, the stroke
/// and whether the field is lifted off the page.
///
/// Fluent may add an appearance, so a `match` on this outside the library
/// needs a wildcard arm.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TextareaAppearance {
    /// A stroke on all four sides, with the bottom stroke darker. The default.
    #[default]
    Outline,
    /// A filled field on the darker neutral, with no visible stroke outside
    /// high contrast.
    FilledDarker,
    /// A filled field on the lighter neutral, with no visible stroke outside
    /// high contrast.
    FilledLighter,
    /// [`FilledDarker`](Self::FilledDarker) with a shadow under it. Fluent has
    /// deprecated the shadowed appearances and still ships them.
    FilledDarkerShadow,
    /// [`FilledLighter`](Self::FilledLighter) with a shadow under it.
    FilledLighterShadow,
}

impl TextareaAppearance {
    fn has_shadow(self) -> bool {
        matches!(self, Self::FilledDarkerShadow | Self::FilledLighterShadow)
    }
}

/// Which way the user can resize a textarea with the corner grip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TextareaResize {
    /// The textarea keeps the size it is laid out at, and has no grip. The
    /// default.
    #[default]
    None,
    /// The grip changes the width and the height.
    Both,
    /// The grip changes the width.
    Horizontal,
    /// The grip changes the height.
    Vertical,
}

impl TextareaResize {
    fn horizontal(self) -> bool {
        matches!(self, Self::Both | Self::Horizontal)
    }

    fn vertical(self) -> bool {
        matches!(self, Self::Both | Self::Vertical)
    }
}

/// A Fluent 2 multi-line text field.
///
/// Editing, selection, wrapping, scrolling, the caret, history, keyboard and
/// accessibility belong to [`gpui_kit::base::input::TextareaState`]; this type
/// owns the frame Fluent draws around them, the focus underline, the resize
/// grip, and projects Fluent's colours and padding onto the editor.
///
/// One key is not Base's: Tab and Shift+Tab move the focus to the next stop
/// and the previous one, as they do in a native textarea. Neither is typed
/// and neither indents.
///
/// The state is retained by the caller:
///
/// ```ignore
/// let notes = cx.new(|cx| TextareaState::new(window, cx).placeholder("Notes"));
/// Textarea::new(&notes).w_full()
/// ```
///
/// A textarea nobody has sized is as wide as an [`Input`](crate::Input) of
/// its size, so the two line up in a form, and two lines high, or as many
/// rows as its state asks for. A size given through [`Styled`] replaces
/// either.
///
/// Fluent's least and most height for the size hold until a height in pixels
/// or rems asks for another: a `min_h`, `h` or `max_h` under the least, an
/// `h`, `min_h` or `max_h` over the most, or a `max_h` below it. A height
/// relative to the parent keeps both. A field of one line that lines up with
/// the controls beside it, and grows with its text, is a state with
/// `auto_grow(1, rows)` and the [height of a control](FluentSize::control_height)
/// as the least:
///
/// ```ignore
/// Textarea::new(&notes).min_h(control_size(cx).control_height())
/// ```
///
/// The text is read from the state, and a change is heard either through
/// [`on_change`](Self::on_change) or by subscribing to the state's
/// [`InputEvent`](gpui_kit::base::input::InputEvent).
#[derive(IntoElement)]
#[must_use]
pub struct Textarea {
    id: Option<ElementId>,
    state: Entity<TextareaState>,
    appearance: TextareaAppearance,
    size: Option<FluentSize>,
    resize: TextareaResize,
    invalid: bool,
    pub(crate) accessibility_label: Option<SharedString>,
    on_change: Option<ChangeHandler>,
    style: StyleRefinement,
}

impl Textarea {
    /// An outline, medium textarea over `state`, with no resize grip.
    pub fn new(state: &Entity<TextareaState>) -> Self {
        Self {
            id: None,
            state: state.clone(),
            appearance: TextareaAppearance::default(),
            size: None,
            resize: TextareaResize::default(),
            invalid: false,
            accessibility_label: None,
            on_change: None,
            style: StyleRefinement::default(),
        }
    }

    /// The state the textarea edits, for a wrapper that has to ask it
    /// something.
    pub(crate) fn state(&self) -> &Entity<TextareaState> {
        &self.state
    }

    /// Gives the textarea's frame an id of the caller's, which is how an
    /// application's UI test finds it. Without one the frame's id is made
    /// from the state entity.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// Sets the handler that is called with the text after each edit: typing,
    /// pasting, deleting, undoing.
    ///
    /// It is wired to the state's `InputEvent::Change` for as long as the
    /// textarea is rendered. `TextareaState::set_value` emits no such event,
    /// so text the application sets itself is not reported back to it.
    pub fn on_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Sets the surface treatment.
    pub fn with_appearance(mut self, appearance: TextareaAppearance) -> Self {
        self.appearance = appearance;
        self
    }

    /// Lets the user resize the textarea by dragging the corner grip or tabbing to it
    /// and pressing the arrow keys.
    ///
    /// The size the user gives it lasts as long as the textarea stays on screen,
    /// and takes the place of a size given through [`Styled`] on the axes the
    /// grip resizes. The height stays between Fluent's limits for the size, or
    /// the textarea's own `min_h` and `max_h` where those are in pixels or
    /// rems. A given `h` is where it starts, and widens a limit of Fluent's
    /// that it is outside of.
    pub fn with_resize(mut self, resize: TextareaResize) -> Self {
        self.resize = resize;
        self
    }

    /// Marks the value as failing validation.
    ///
    /// The strokes turn red until the field takes focus, when Fluent hands them
    /// back to the focus treatment: the user is now fixing the value, and the
    /// message beside the field still says what is wrong. That message belongs
    /// to the surrounding field, not to the textarea. In High Contrast that
    /// message is the only sign: see [`Input::invalid`](crate::Input::invalid).
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// Whether the value is marked invalid.
    pub fn is_invalid(&self) -> bool {
        self.invalid
    }

    /// Sets the label exposed to accessibility clients.
    ///
    /// Without one the placeholder is the name, as it is for a browser's
    /// unlabelled text field. A field with a visible label beside it should
    /// be given that label's text here.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }
}

impl Sizable for Textarea {
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = Some(size);
        self
    }
}

impl Styled for Textarea {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Which element carries a field's role, name and value.
enum Semantics {
    /// The editor, which owns the keyboard focus.
    Editor,
    /// The frame, for a disabled field, whose editor is not in the tree.
    Frame { value: SharedString },
}

/// The strokes a field draws in one state: its top and sides, and its bottom.
#[derive(Clone, Copy)]
struct Strokes {
    sides: Hsla,
    bottom: Hsla,
}

impl Strokes {
    fn uniform(color: Hsla) -> Self {
        Self {
            sides: color,
            bottom: color,
        }
    }
}

/// The size the grip has given a textarea, kept in GPUI's keyed
/// element state: it belongs to the textarea on screen, not to its text.
struct Resized {
    focus: FocusHandle,
    /// Frame width and editor height at the last layout.
    current: Cell<Size<Pixels>>,
    /// The frame's width, once the grip has moved it.
    width: Option<Pixels>,
    /// The height of the [`part::TEXTAREA`] box, once the grip has moved it.
    height: Option<Pixels>,
    /// Where the pointer took hold of the grip.
    press: Point<Pixels>,
    /// The frame's width and the [`part::TEXTAREA`] box's height when it did,
    /// once the drag's first move has measured them.
    from: Option<Size<Pixels>>,
}

/// What a drag of the grip carries: the textarea it resizes, since every
/// textarea on screen hears every drag.
struct ResizeDrag(EntityId);

/// The corner a pointer can take hold of to resize. It is the browser's, the
/// reference's grip being drawn by Chromium and not by Fluent: fifteen pixels
/// square, in the bottom corner of the textarea.
const GRIP_HIT: Pixels = px(15.);
/// The edge of the square the grip's two strokes are drawn in, and its
/// distance from the corner, as the reference's PNGs have them.
const GRIP_EDGE: Pixels = px(7.);
const GRIP_INSET: Pixels = px(2.);
/// Where the grip's shorter stroke starts along the square's edge.
const GRIP_SECOND: Pixels = px(4.);

/// The heights the caller has given a textarea's frame in pixels or rems. One
/// relative to the parent is not known before layout and is left out.
#[derive(Clone, Copy)]
struct GivenHeights {
    height: Option<Pixels>,
    min: Option<Pixels>,
    max: Option<Pixels>,
}

impl GivenHeights {
    fn new(style: &StyleRefinement, rem_size: Pixels) -> Self {
        let absolute = |length: Option<Length>| match length {
            Some(Length::Definite(DefiniteLength::Absolute(length))) => {
                Some(length.to_pixels(rem_size))
            }
            _ => None,
        };
        Self {
            height: absolute(style.size.height),
            min: absolute(style.min_size.height),
            max: absolute(style.max_size.height),
        }
    }
}

/// Everything a textarea needs from the theme, copied out so the frame can be
/// built while the editor state is updated.
struct Resolved {
    width: Pixels,
    min_height: Pixels,
    max_height: Pixels,
    padding: Edges<Pixels>,
    bottom_gap: Pixels,
    radius: Pixels,
    stroke_thin: Pixels,
    stroke_thick: Pixels,
    text_size: Pixels,
    line_height: gpui_kit::DefiniteLength,
    font_family: SharedString,
    font_features: FontFeatures,
    background: Hsla,
    foreground: Hsla,
    rest: Strokes,
    hover: Strokes,
    focus: Strokes,
    shadow: Option<Vec<BoxShadow>>,
    disabled_background: Hsla,
    disabled_stroke: Hsla,
    disabled_foreground: Hsla,
    focus_underline: Hsla,
    placeholder: Hsla,
    selection: Hsla,
    caret: Hsla,
    surface: Hsla,
    grip: Hsla,
}

impl Resolved {
    fn new(
        appearance: TextareaAppearance,
        size: FluentSize,
        invalid: bool,
        theme: &FluentTheme,
    ) -> Self {
        let c = &theme.colors;
        let horizontal = &theme.spacing.horizontal;
        let vertical = &theme.spacing.vertical;
        // The text's padding steps with the size, on the spacing ramp.
        //
        // The heights are not on any ramp. The least is what Fluent sets as
        // the textarea's `min-height` and the most its `max-height`: 40, 52
        // and 64px, and 200, 260 and 320px.
        //
        // The width is the one figure not taken from the textarea's own
        // reference. A browser gives an unsized `<textarea>` twenty columns
        // of its font, 193, 221 and 250px here, which lines up with nothing.
        // An unsized textarea is as wide as an unsized `Input` instead: its
        // field of 192, 218 or 248px inside its inset and stroke, so 210,
        // 244 and 286px overall.
        let (padding_x, padding_y, min_height, max_height, input_field, input_inset) = match size {
            FluentSize::Small => (
                horizontal.s,
                vertical.xs,
                px(40.),
                px(200.),
                px(192.),
                horizontal.s,
            ),
            FluentSize::Medium => (
                horizontal.m,
                vertical.s_nudge,
                px(52.),
                px(260.),
                px(218.),
                horizontal.m,
            ),
            FluentSize::Large => (
                horizontal.m + horizontal.xxs,
                vertical.s,
                px(64.),
                px(320.),
                px(248.),
                horizontal.m + horizontal.s_nudge,
            ),
        };
        let background = match appearance {
            TextareaAppearance::Outline
            | TextareaAppearance::FilledLighter
            | TextareaAppearance::FilledLighterShadow => c.neutral_background_1,
            TextareaAppearance::FilledDarker | TextareaAppearance::FilledDarkerShadow => {
                c.neutral_background_3
            }
        };
        let (rest, hover, focus) = match appearance {
            // The outline field's bottom stroke is darker than its other
            // three: it is the one that has to meet the contrast requirement
            // for a control boundary. Focused it takes the underline's colour.
            TextareaAppearance::Outline => (
                Strokes {
                    sides: c.neutral_stroke_1,
                    bottom: c.neutral_stroke_accessible,
                },
                Strokes {
                    sides: c.neutral_stroke_1_hover,
                    bottom: c.neutral_stroke_accessible_hover,
                },
                Strokes {
                    sides: c.neutral_stroke_1_pressed,
                    bottom: c.compound_brand_stroke,
                },
            ),
            // A filled field keeps a stroke in the transparent role: nothing
            // in the light and dark themes, a real boundary in high contrast.
            TextareaAppearance::FilledDarker | TextareaAppearance::FilledLighter => (
                Strokes::uniform(c.transparent_stroke),
                Strokes::uniform(c.transparent_stroke_interactive),
                Strokes::uniform(c.transparent_stroke_interactive),
            ),
            // A shadowed field has the interactive stroke from the start.
            TextareaAppearance::FilledDarkerShadow | TextareaAppearance::FilledLighterShadow => (
                Strokes::uniform(c.transparent_stroke_interactive),
                Strokes::uniform(c.transparent_stroke_interactive),
                Strokes::uniform(c.transparent_stroke_interactive),
            ),
        };
        // An invalid field states the problem in its strokes in every
        // appearance, until it has focus.
        let (rest, hover) = if invalid {
            let invalid = Strokes::uniform(c.palette_red_border_2);
            (invalid, invalid)
        } else {
            (rest, hover)
        };
        let mut selection = c.brand_background;
        selection.a = 0.4;
        Self {
            width: input_field + (theme.stroke.thin + input_inset) * 2.,
            min_height,
            max_height,
            padding: Edges {
                top: padding_y,
                right: padding_x,
                bottom: padding_y,
                left: padding_x,
            },
            // Room under the text for the focus underline, which is drawn
            // over the bottom of the frame.
            bottom_gap: vertical.xxs,
            radius: theme.radius.medium,
            stroke_thin: theme.stroke.thin,
            stroke_thick: theme.stroke.thick,
            text_size: TextRole::for_control(size).token(theme).size,
            line_height: theme.editor_line_height,
            font_family: theme.font_family.clone(),
            font_features: theme.font_features.clone(),
            background,
            foreground: c.neutral_foreground_1,
            rest,
            hover,
            focus,
            shadow: appearance
                .has_shadow()
                .then(|| theme.shadows.shadow_2.clone()),
            disabled_background: c.transparent_background,
            disabled_stroke: c.neutral_stroke_disabled,
            disabled_foreground: c.neutral_foreground_disabled,
            focus_underline: c.compound_brand_stroke,
            placeholder: c.neutral_foreground_4,
            selection,
            caret: c.neutral_foreground_1,
            surface: c.neutral_background_1,
            // Fluent has no grip of its own: the reference's is the
            // browser's. This is the foreground Fluent gives the other small
            // affordances inside a field.
            grip: c.neutral_foreground_3,
        }
    }
}

impl RenderOnce for Textarea {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let control_size = crate::size::resolve_control_size(self.size, cx);
        let (mut style, underline_in, underline_out) = {
            let theme = cx.fluent();
            (
                Resolved::new(self.appearance, control_size, self.invalid, theme),
                theme.duration.normal,
                theme.duration.ultra_fast,
            )
        };
        let entity_id = self.state.entity_id();
        // A disabled textarea keeps the size it was dragged to, and has no
        // grip to drag it further.
        let resized = (self.resize != TextareaResize::None).then(|| {
            window.use_keyed_state(
                ElementId::from(("fluent-textarea-resize", entity_id)),
                cx,
                |_, cx| Resized {
                    focus: cx.focus_handle().tab_stop(true),
                    current: Cell::default(),
                    width: None,
                    height: None,
                    press: Point::default(),
                    from: None,
                },
            )
        });
        let (resized_width, resized_height) = resized
            .as_ref()
            .map(|resized| {
                let resized = resized.read(cx);
                (
                    resized.width.filter(|_| self.resize.horizontal()),
                    resized.height.filter(|_| self.resize.vertical()),
                )
            })
            .unwrap_or_default();

        // What the frame is taller than the textarea box by.
        let around_y = style.stroke_thin * 2. + style.bottom_gap;
        // The limits are the textarea box's, inside a frame the caller or the
        // grip may have asked to be smaller or larger than they allow.
        let given = GivenHeights::new(&self.style, window.rem_size());
        let (fluent_min, fluent_max) = (style.min_height, style.max_height);
        let untrimmed_bottom = style.padding.bottom;
        // Resolve caller height constraints the way CSS does: `min_h` beats
        // `max_h` and `h`, and `max_h` clamps `h`.
        let effective_max = given
            .max
            .map(|max| given.min.map_or(max, |min| max.max(min)));
        let effective_height = resized_height
            .map(|height| height + around_y)
            .or(given.height)
            .map(|height| {
                let height = given.max.map_or(height, |max| height.min(max));
                given.min.map_or(height, |min| height.max(min))
            });
        // Any active frame limit under Fluent's floor lowers the inner floor so
        // the textarea box never overflows the frame.
        let lower_bound = effective_height
            .or(given.min)
            .into_iter()
            .chain(effective_max)
            .min();
        if let Some(least) = lower_bound
            && least - around_y < fluent_min
        {
            style.min_height = (least - around_y).max(px(0.));
            // The frame's room for the underline counts as part of the
            // padding here: one line of small text then takes no more than a
            // small control's height.
            style.padding.bottom -= style.bottom_gap.min(style.padding.bottom);
        }
        if let Some(max) = effective_max {
            style.max_height = (max - around_y).max(style.min_height);
        } else if let Some(most) = effective_height.max(given.min) {
            style.max_height = fluent_max.max(most - around_y);
        }
        let frame_id = self
            .id
            .unwrap_or_else(|| ElementId::from(("fluent-textarea", entity_id)));
        window.with_element_namespace(frame_id.clone(), |window| {
            relay_change(&self.state, self.on_change, window, cx)
        });

        let presentation = self.state.read(cx).presentation();
        let disabled = presentation.is_disabled();
        // Base's editor is a tab stop whether or not it is disabled, and
        // offers no way to take it out of the order. A disabled field cannot
        // be edited, selected or focused, so it is drawn as its text alone and
        // the editor is left out of the tree until it is enabled again.
        let disabled_text = disabled.then(|| {
            let value = self.state.read(cx).value();
            if value.is_empty() {
                presentation.placeholder().clone()
            } else {
                value
            }
        });
        let focused = !disabled && presentation.focus_handle().is_focused(window);

        // What assistive technology is told. An unnamed field is named by its
        // placeholder, as a browser names one.
        let role = Role::MultilineTextInput;
        let placeholder =
            Some(presentation.placeholder().clone()).filter(|placeholder| !placeholder.is_empty());
        let accessibility_label = self.accessibility_label.or_else(|| placeholder.clone());
        let semantics = if disabled {
            // The editor is out of the tree, so the frame is the field, and
            // says what the editor would have said.
            Semantics::Frame {
                value: self.state.read(cx).value(),
            }
        } else {
            // The editor holds the keyboard focus, so it is the element a
            // screen reader is on, and Base puts the field's role, name,
            // placeholder and live text on it, with the action that sets the
            // text. Projecting every frame keeps the name and placeholder
            // current; like `set_editor_style`, this does not notify.
            self.state.update(cx, |state, _| {
                state.set_accessibility(
                    InputAccessibility::new(Some(role))
                        .with_label(accessibility_label.clone())
                        .with_placeholder(placeholder.clone()),
                );
            });
            Semantics::Editor
        };

        let (background, foreground, strokes) = if disabled {
            (
                style.disabled_background,
                style.disabled_foreground,
                Strokes::uniform(style.disabled_stroke),
            )
        } else if focused {
            (style.background, style.foreground, style.focus)
        } else {
            (style.background, style.foreground, style.rest)
        };

        // Base paints the text, the placeholder, the selection and the caret
        // itself, from colours and padding the styled layer projects.
        // Projecting every frame keeps them in step with a theme or size
        // switch; no setter notifies, so this is safe during render.
        let editor_style = InputEditorStyle {
            foreground,
            muted_foreground: if disabled {
                style.disabled_foreground
            } else {
                style.placeholder
            },
            background: style.surface,
            border: strokes.sides,
            selection: style.selection,
            caret: style.caret,
            ..Default::default()
        };
        let padding = style.padding;
        self.state.update(cx, |state, _| {
            state.set_editor_style(editor_style);
            state.set_editor_paddings(padding);
            state.set_scrollbar_renderer(Some(Rc::new(|context, _, cx| {
                Scrollbar::new(&context)
                    .axis(context.axis())
                    .placement(context.placement())
                    .styles(crate::paint::scrollbar_styles(cx))
                    .into_any_element()
            })));
        });

        // The underline grows from the centre when the field takes focus and
        // shrinks back, much faster, when it loses it. The durations are
        // Fluent's `durationNormal` and `durationUltraFast`. The curve is the
        // browser's `ease`: Fluent names its own curve on the transition's
        // delay by mistake, so the one that runs is CSS's default, which no
        // token holds. Under reduced motion the underline is there or not:
        // a transition finishes at once.
        let shown = transition(
            (frame_id.clone(), "underline"),
            if focused { 1.0_f32 } else { 0.0 },
            Transition::new(if focused { underline_in } else { underline_out })
                .easing(Easing::Ease),
            window,
            cx,
        );

        // The strokes are children, and take the frame's hover look from the
        // frame's one answer.
        let pointer = Hover::of(frame_id.clone(), window);
        let hovered = !disabled && !focused && pointer.is_on();

        // Fluent's field has a bottom stroke of a different colour from its
        // other three, and a focus underline drawn over that. GPUI has one
        // border colour per element and paints a parent's border over its
        // children, so neither can be a border on the frame. Both are overlays
        // the size of the frame instead: one stroking every side, then one
        // stroking only the bottom, which follows the frame's corners the way
        // a CSS bottom border does.
        let overlay = || div().absolute().inset_0();
        let sides = overlay()
            .rounded(style.radius)
            .border(style.stroke_thin)
            .border_color(if hovered {
                style.hover.sides
            } else {
                strokes.sides
            });
        // Only the bottom corners of the bottom stroke are rounded. GPUI
        // tints the edge pixels of every rounded corner of a bordered box
        // with the border's colour, even where the border has no width, so a
        // bottom stroke rounded all round would leave a trace of itself in
        // the top corners.
        //
        // A whole underline covers the bottom stroke, so the stroke is left
        // out under it rather than painted twice along the corners.
        let bottom = (shown < 1.).then(|| {
            overlay()
                .rounded_b(style.radius)
                .border_b(style.stroke_thin)
                .border_color(if hovered {
                    style.hover.bottom
                } else {
                    strokes.bottom
                })
        });
        // Fluent marks focus on a text field with a thick brand underline
        // rather than the ring it uses elsewhere: the field already has a
        // stroke, and a ring around it would read as a second box.
        let underline = (shown > 0.).then(|| {
            let inset = relative((1. - shown) / 2.);
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left(inset)
                .right(inset)
                .rounded_b(style.radius)
                .border_b(style.stroke_thick)
                .border_color(style.focus_underline)
        });

        let rtl = LayoutDirection::global(cx).is_rtl();
        let stroke = style.stroke_thin;
        let resize = self.resize;
        // The grip keeps to the caller's own limits. It leaves room for a line
        // of text, and for itself, whatever the least is, without overflowing
        // an explicit `max_h`. A height the caller gives outside Fluent's
        // limits is a limit itself, so that a drag starts from it.
        let line = self.state.read(cx).line_height().unwrap_or_default();
        let given_least = given.min.or(given
            .height
            .filter(|height| *height - around_y < fluent_min));
        let given_most = given.height.map_or(px(0.), |height| height - around_y);
        let grip_min = given_least.map_or(fluent_min, |min| {
            let bottom = if min - around_y < fluent_min {
                untrimmed_bottom - style.bottom_gap.min(untrimmed_bottom)
            } else {
                untrimmed_bottom
            };
            (min - around_y).max(line + padding.top + bottom)
        });
        let (min_height, max_height) = match effective_max {
            Some(max) => {
                let max_height = (max - around_y).max(px(0.));
                (grip_min.min(max_height), max_height)
            }
            None => (grip_min, fluent_max.max(given_most).max(grip_min)),
        };
        // What the grip may not make the frame narrower than: its strokes, the
        // text's padding and the grip.
        let min_width = stroke * 2. + padding.left + padding.right + GRIP_HIT;

        // Both input methods move the trailing corner in screen coordinates.
        let apply_resize = move |state: &mut Resized,
                                 from: Size<Pixels>,
                                 delta: Point<Pixels>,
                                 resize: TextareaResize,
                                 cx: &App| {
            if resize.horizontal() {
                let dx = if LayoutDirection::global(cx).is_rtl() {
                    -delta.x
                } else {
                    delta.x
                };
                state.width = Some((from.width + dx).max(min_width));
            }
            if resize.vertical() {
                // The height it has may be outside the limits: text can grow,
                // and the caller can change them after a drag.
                let least = min_height.min(from.height);
                let most = max_height.max(from.height);
                state.height = Some((from.height + delta.y).clamp(least, most));
            }
        };

        let mut measure = None;
        let grip = resized.clone().filter(|_| !disabled).map(|resized| {
            // Key events carry no bounds. Measure the laid-out frame so even
            // the first arrow starts at the caller's styled or flex size.
            let measured = resized.clone();
            measure = Some(
                canvas(
                    move |bounds, _, cx| {
                        measured
                            .read(cx)
                            .current
                            .set(size(bounds.size.width, bounds.size.height - around_y))
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            );
            let keyboard = resized.clone();
            let color = style.grip;
            let focus = &resized.read(cx).focus;
            let ring = crate::focus::is_focus_visible(focus, window)
                .then(|| crate::focus::focus_outline_inset(cx.fluent(), window));
            let step = cx.fluent().spacing.horizontal.l;
            use crate::{BuiltinText as Msg, TextOverrides};
            let messages = TextOverrides::current(cx);
            let label = accessibility_label
                .as_deref()
                .filter(|name| !name.is_empty());
            div()
                .id(part::RESIZE_GRIP)
                .test_support()
                .map(crate::row::block_row_keys)
                .track_focus(focus)
                .role(Role::Splitter)
                .aria_label(messages.get(Msg::ResizeTextarea(label), || {
                    format!("Resize {}", label.unwrap_or("textarea")).into()
                }))
                .aria_description(match resize {
                    TextareaResize::Horizontal => {
                        messages.label(Msg::ResizeWidth, "Use Left and Right to change width.")
                    }
                    TextareaResize::Vertical => {
                        messages.label(Msg::ResizeHeight, "Use Up and Down to change height.")
                    }
                    _ => messages.label(
                        Msg::ResizeBoth,
                        "Use the arrow keys to change width and height.",
                    ),
                })
                .on_key_down(move |event, _, cx| {
                    if event.keystroke.modifiers.modified() {
                        return;
                    }
                    let delta = match event.keystroke.key.as_str() {
                        "left" if resize.horizontal() => point(-step, px(0.)),
                        "right" if resize.horizontal() => point(step, px(0.)),
                        "up" if resize.vertical() => point(px(0.), -step),
                        "down" if resize.vertical() => point(px(0.), step),
                        _ => return,
                    };
                    cx.stop_propagation();
                    keyboard.update(cx, |state, cx| {
                        let from = state.current.get();
                        let axis = if delta.x == px(0.) {
                            TextareaResize::Vertical
                        } else {
                            TextareaResize::Horizontal
                        };
                        apply_resize(state, from, delta, axis, cx);
                        // Repeated keys can arrive before layout measures the new frame.
                        state.current.set(size(
                            state.width.unwrap_or(from.width),
                            state.height.unwrap_or(from.height),
                        ));
                        cx.notify();
                    });
                })
                .absolute()
                .inset_e(px(0.), cx)
                .bottom_0()
                .size(GRIP_HIT)
                // The text under the grip is not what a press on it is for.
                .occlude()
                .cursor(match self.resize {
                    TextareaResize::Horizontal => CursorStyle::ResizeLeftRight,
                    TextareaResize::Vertical => CursorStyle::ResizeUpDown,
                    _ if rtl => CursorStyle::ResizeUpRightDownLeft,
                    _ => CursorStyle::ResizeUpLeftDownRight,
                })
                .on_any_mouse_down(move |event, window, cx| {
                    // Dragging must leave the editor's focus and selection alone.
                    window.prevent_default();
                    if event.button != MouseButton::Left {
                        return;
                    }
                    resized.update(cx, |resized, _| {
                        resized.press = event.position;
                        resized.from = None;
                    });
                })
                // The textarea itself is what the drag shows.
                .on_drag(ResizeDrag(entity_id), |_, _, _, cx| cx.new(|_| Empty))
                .child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, _| {
                            // Two strokes across the bottom trailing corner,
                            // the shorter one nearer to it.
                            let edge = bounds.size.width;
                            for start in [px(0.), GRIP_SECOND] {
                                let mut stroke = PathBuilder::stroke(px(1.));
                                if rtl {
                                    stroke.move_to(bounds.origin + point(edge - start, edge));
                                    stroke.line_to(bounds.origin + point(px(0.), start));
                                } else {
                                    stroke.move_to(bounds.origin + point(start, edge));
                                    stroke.line_to(bounds.origin + point(edge, start));
                                }
                                if let Ok(path) = stroke.build() {
                                    window.paint_path(path, color);
                                }
                            }
                        },
                    )
                    .absolute()
                    .inset_e(GRIP_INSET, cx)
                    .bottom(GRIP_INSET)
                    .size(GRIP_EDGE),
                )
                .children(ring)
        });

        let frame = InputBase::new(frame_id)
            // Where Tab is handed back to focus traversal: see `init`.
            .when(disabled, |frame| frame.key_context(CONTEXT))
            .when(!disabled, |frame| {
                crate::row::guard_composing(frame, &self.state, &[CONTEXT], window, cx)
            })
            .focused(focused)
            .disabled(disabled)
            .relative()
            .flex()
            .w(style.width)
            // The frame has no border of its own, so the strokes' width is
            // padding: the text stays inside them.
            .p(stroke)
            .pb(stroke + style.bottom_gap)
            .rounded(style.radius)
            .bg(background)
            .when_some(style.shadow.filter(|_| !disabled), |frame, shadow| {
                frame.shadow(shadow)
            })
            .text_color(foreground)
            .text_size(style.text_size)
            .line_height(style.line_height)
            .font_family(style.font_family.clone())
            .font_features(style.font_features.clone())
            .when(!disabled, |this| this.cursor_text())
            .when(disabled, |this| this.cursor_not_allowed())
            .map(|frame| match semantics {
                // One field, not two: the frame steps aside for the editor.
                Semantics::Editor => frame.role(RoleOverride::Presentational),
                Semantics::Frame { value } => frame
                    .role(RoleOverride::Role(role))
                    .when_some(accessibility_label, |frame, label| {
                        frame.accessibility_label(label)
                    })
                    .when_some(placeholder, |frame, placeholder| {
                        frame.aria_placeholder(placeholder)
                    })
                    .aria_value(value),
            })
            .when_some(resized.filter(|_| !disabled), |frame, resized| {
                // Every mouse move of a grip's drag comes here, wherever the
                // pointer has got to, with the frame's box.
                frame.on_drag_move::<ResizeDrag>(move |event, _, cx| {
                    if event.drag(cx).0 != entity_id {
                        return;
                    }
                    let pointer = event.event.position;
                    let frame = event.bounds.size;
                    resized.update(cx, |resized, cx| {
                        // The first move finds the frame as it was when the
                        // grip was taken hold of; the textarea box is the
                        // frame less its strokes and the underline's room.
                        let from = *resized
                            .from
                            .get_or_insert(size(frame.width, frame.height - around_y));
                        apply_resize(resized, from, pointer - resized.press, resize, cx);
                        cx.notify();
                    });
                })
            })
            .child(
                // The textarea box grows and shrinks with a frame that has
                // been sized. The editor fills it, and its own least height
                // is the rows its state asks for.
                div()
                    .id(part::TEXTAREA)
                    .test_support()
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_grow_1()
                    .flex_shrink(1.)
                    .min_w_0()
                    .min_h(style.min_height)
                    .max_h(style.max_height)
                    .when_some(resized_height, |part, height| part.h(height))
                    .map(|part| match disabled_text {
                        Some(text) => part.child(
                            div()
                                .size_full()
                                .overflow_hidden()
                                .pt(padding.top)
                                .pr(padding.right)
                                .pb(padding.bottom)
                                .pl(padding.left)
                                .when(rtl, |d| d.text_right())
                                .child(text),
                        ),
                        None => part.child(gpui_kit::base::input::Textarea::new(&self.state)),
                    })
                    .when_some(grip, |part, grip| part.child(grip)),
            )
            .when_some(measure, |frame, measure| frame.child(measure))
            .child(sides)
            .when_some(bottom, |this, bottom| this.child(bottom))
            .when_some(underline, |this, underline| this.child(underline))
            .refine_style(&self.style)
            .when_some(resized_height, |frame, height| frame.h(height + around_y))
            .when_some(resized_width, |frame, width| frame.w(width).flex_none());
        pointer.track(frame)
    }
}
