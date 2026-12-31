//! SpinButton: a number typed into a field or stepped with two buttons.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use fluent_assets::IconName;
use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::base::{
    Button, Decrement, Easing, Increment, InputBase, LayoutDirection, LogicalStyledExt as _,
    RoleOverride, StepAction, StyledExt as _, TestSupportExt as _, Transition,
    input::{InputAccessibility, InputEditorStyle, InputEvent, InputState},
    step_value, transition,
};
use gpui_kit::{
    App, ElementId, Entity, FontFeatures, Hsla, InteractiveElement as _, IntoElement, KeyBinding,
    MouseButton, ParentElement as _, Pixels, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Subscription, Window, actions, div,
    prelude::FluentBuilder as _, px, relative,
};

use crate::pointer::{GroupPressStyle as _, Hover, HoverStyle as _};
use crate::{
    FluentSize, Icon, Sizable, TextRole,
    input::{ChangeHandler, relay_change},
};

/// The element ids of a spin button's parts, below the spin button frame's
/// own id.
///
/// With `test-support` each part is observed under its id, so a UI test or
/// the screenshot harness can find the box the part was laid out at.
pub mod part {
    /// The box the number is edited in: Fluent UI React's `input` slot.
    pub const INPUT: &str = "input";
    /// The button that steps the value up.
    pub const INCREMENT: &str = "increment";
    /// The glyph in the increment button.
    pub const INCREMENT_ICON: &str = "increment-icon";
    /// The button that steps the value down.
    pub const DECREMENT: &str = "decrement";
    /// The glyph in the decrement button.
    pub const DECREMENT_ICON: &str = "decrement-icon";
}

actions!(
    fluent_spin_button,
    [
        /// Steps the value up by the page step.
        IncrementPage,
        /// Steps the value down by the page step.
        DecrementPage,
        /// Sets the value to the minimum.
        ToMinimum,
        /// Sets the value to the maximum.
        ToMaximum,
    ]
);

const CONTEXT: &str = "FluentSpinButton";

/// The keys a spin button steps its value with.
///
/// They are bound on the editor inside the spin button, at the editor's own
/// depth, so they come before the editor's bindings for the same keys: a
/// binding on the spin button's frame would be shallower, and lose to them.
/// Home and End fall through to the editor's caret movement where the spin
/// button has no bound to go to. Up and Down are Base's own step actions.
pub(crate) fn init(cx: &mut App) {
    let context = Some("FluentSpinButton > Input");
    cx.bind_keys([
        KeyBinding::new("up", Increment, context),
        KeyBinding::new("down", Decrement, context),
        KeyBinding::new("pageup", IncrementPage, context),
        KeyBinding::new("pagedown", DecrementPage, context),
        KeyBinding::new("home", ToMinimum, context),
        KeyBinding::new("end", ToMaximum, context),
    ]);
}

/// How a spin button's surface is drawn.
///
/// Fluent may add an appearance, so a `match` on this outside the library
/// needs a wildcard arm.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SpinButtonAppearance {
    /// A stroke on all four sides, with the bottom stroke darker. The default.
    #[default]
    Outline,
    /// Only the bottom stroke, and square corners.
    Underline,
    /// A filled field on the darker neutral, with no visible stroke outside
    /// high contrast.
    FilledDarker,
    /// A filled field on the lighter neutral, with no visible stroke outside
    /// high contrast.
    FilledLighter,
}

/// Why a spin button could not commit its current text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SpinButtonError {
    /// The input is empty, unrecognised or non-finite.
    InvalidInput,
    /// The number lies outside the inclusive bounds.
    OutOfBounds,
}

type CommitHandler = Rc<dyn Fn(&Result<f64, SpinButtonError>, &mut Window, &mut App)>;
type Parse = Rc<dyn Fn(&str) -> Option<f64>>;
type Format = Rc<dyn Fn(f64) -> SharedString>;

#[derive(Clone, Default)]
struct Numbers {
    min: Option<f64>,
    max: Option<f64>,
    custom: Option<(Parse, Format)>,
}

impl Numbers {
    fn parse(&self, text: &str) -> Option<f64> {
        let text = text.trim();
        if text.is_empty() {
            return None;
        }
        match &self.custom {
            Some((parse, _)) => parse(text),
            None => text.parse().ok(),
        }
        .filter(|value| value.is_finite())
    }

    fn validate(&self, text: &str) -> Result<f64, SpinButtonError> {
        let n = self.parse(text).ok_or(SpinButtonError::InvalidInput)?;
        if self.min.is_some_and(|min| n < min) || self.max.is_some_and(|max| n > max) {
            return Err(SpinButtonError::OutOfBounds);
        }
        Ok(n)
    }
}

/// A Fluent 2 spin button: a number field with buttons that step it.
///
/// Editing, selection, the caret and the numeric mask belong to
/// [`gpui_kit::base::input::InputState`], the step arithmetic to Base's
/// [`step_value`], the step buttons' pointer behaviour to Base's [`Button`],
/// and Up and Down to Base's [`Increment`] and [`Decrement`]. This type owns
/// the frame and its parts, the bounds, the page step, and Page Up, Page
/// Down, Home and End.
///
/// The state is retained by the caller; the value is its text:
///
/// ```ignore
/// let quantity = cx.new(|cx| InputState::new(window, cx).default_value("1"));
/// SpinButton::new(&quantity).min(0.).max(99.)
/// ```
///
/// Fluent's spin button comes in two sizes. A large one is drawn as medium.
#[derive(IntoElement)]
#[must_use]
pub struct SpinButton {
    id: Option<ElementId>,
    state: Entity<InputState>,
    appearance: SpinButtonAppearance,
    size: Option<FluentSize>,
    invalid: bool,
    numbers: Numbers,
    on_commit: Option<CommitHandler>,
    step: f64,
    page_step: Option<f64>,
    pub(crate) accessibility_label: Option<SharedString>,
    on_change: Option<ChangeHandler>,
    style: StyleRefinement,
}

impl SpinButton {
    /// An outline, medium spin button over `state`, stepping by 1 with no
    /// bounds.
    pub fn new(state: &Entity<InputState>) -> Self {
        Self {
            id: None,
            state: state.clone(),
            appearance: SpinButtonAppearance::default(),
            size: None,
            invalid: false,
            numbers: Numbers::default(),
            on_commit: None,
            step: 1.,
            page_step: None,
            accessibility_label: None,
            on_change: None,
            style: StyleRefinement::default(),
        }
    }

    /// The state the field edits, for a wrapper that has to ask it something.
    pub(crate) fn state(&self) -> &Entity<InputState> {
        &self.state
    }

    /// Gives the spin button's frame an id of the caller's, which is how an
    /// application's UI test finds it. Without one the frame's id is made
    /// from the state entity.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// Sets the handler that is called with the field's text after each
    /// change: typing, a step from a button or a key, a paste.
    ///
    /// Typing is heard from the state's `InputEvent::Change` for as long as
    /// the spin button is rendered, and a step is reported by the spin
    /// button itself. `InputState::set_value` emits no such event, so text
    /// the application sets itself is not reported back to it.
    pub fn on_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Parse typed text and format stepped values using the same locale.
    ///
    /// The parser receives trimmed, nonempty text. Reject ambiguous separators
    /// and accept the formatter's output. Use a fresh input state or supply an
    /// explicit mask that accepts the locale's punctuation. Without this pair,
    /// the spin button installs Base's numeric mask and uses a decimal point.
    pub fn number_format(
        mut self,
        parse: impl Fn(&str) -> Option<f64> + 'static,
        format: impl Fn(f64) -> SharedString + 'static,
    ) -> Self {
        self.numbers.custom = Some((Rc::new(parse), Rc::new(format)));
        self
    }

    /// Validate the current value on Enter or when an edited field loses focus.
    ///
    /// A commit leaves the draft intact. Update the application value on
    /// success and show a validation message on error. Enter clears the pending
    /// blur commit until the next edit or step.
    pub fn on_commit(
        mut self,
        handler: impl Fn(&Result<f64, SpinButtonError>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_commit = Some(Rc::new(handler));
        self
    }

    /// Sets the surface treatment.
    pub fn with_appearance(mut self, appearance: SpinButtonAppearance) -> Self {
        self.appearance = appearance;
        self
    }

    /// The least value a step goes to. At it, the decrement button is
    /// disabled and Home goes to it.
    ///
    /// Typed text is not held to it while it is typed.
    pub fn min(mut self, min: f64) -> Self {
        self.numbers.min = Some(min);
        self
    }

    /// The greatest value a step goes to. At it, the increment button is
    /// disabled and End goes to it.
    pub fn max(mut self, max: f64) -> Self {
        self.numbers.max = Some(max);
        self
    }

    /// How far a button, Up or Down moves the value. 1 unless set.
    pub fn step(mut self, step: f64) -> Self {
        self.step = step;
        self
    }

    /// How far Page Up and Page Down move the value. The step unless set.
    pub fn page_step(mut self, page_step: f64) -> Self {
        self.page_step = Some(page_step);
        self
    }

    /// Marks the value as failing validation.
    ///
    /// The strokes turn red until the field takes focus, as an
    /// [`Input`](crate::Input)'s do. In High Contrast they do not change: see
    /// [`Input::invalid`](crate::Input::invalid).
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
    /// A spin button with a visible label beside it should be given that
    /// label's text here.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }
}

/// Fluent's spin button has two sizes, small and medium; large is drawn as
/// medium.
impl Sizable for SpinButton {
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = Some(size);
        self
    }
}

impl Styled for SpinButton {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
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

/// The colours of a step button: its fill when the pointer is over it and
/// when it is pressed, and its glyph at rest and under the pointer.
#[derive(Clone, Copy)]
struct StepColors {
    hover: Hsla,
    pressed: Hsla,
    glyph: Hsla,
    glyph_hover: Hsla,
    glyph_disabled: Hsla,
}

/// A step button's padding: top, right, bottom, left. It places the glyph,
/// which overflows the button's content box.
type Padding = [Pixels; 4];

/// Everything a spin button needs from the theme, copied out so the frame can
/// be built while the editor state is updated.
struct Resolved {
    height: Pixels,
    padding_left: Pixels,
    field_width: Pixels,
    gap: Pixels,
    button_width: Pixels,
    increment_padding: Padding,
    decrement_padding: Padding,
    glyph_box: (Pixels, Pixels),
    radius: Pixels,
    /// The outer corner of a step button. Fluent leaves it rounded under
    /// the underline appearance too, where the box itself is square, so a
    /// hovered button's fill stops short of the corner.
    button_radius: Pixels,
    stroke_thin: Pixels,
    stroke_thick: Pixels,
    text: fluent_tokens::TextStyleToken,
    font_family: SharedString,
    font_features: FontFeatures,
    background: Hsla,
    foreground: Hsla,
    rest: Strokes,
    hover: Strokes,
    focus: Strokes,
    step: StepColors,
    disabled_background: Hsla,
    disabled_stroke: Hsla,
    disabled_foreground: Hsla,
    focus_underline: Hsla,
    focus_underline_pressed: Hsla,
    placeholder: Hsla,
    selection: Hsla,
    caret: Hsla,
    surface: Hsla,
    underline_only: bool,
}

impl Resolved {
    fn new(
        appearance: SpinButtonAppearance,
        size: FluentSize,
        invalid: bool,
        theme: &FluentTheme,
    ) -> Self {
        let c = &theme.colors;
        let spacing = &theme.spacing.horizontal;
        let small = size == FluentSize::Small;
        // The field width is what a browser gives a text field nobody has
        // sized, twenty characters of its font, and so an unsized `Input`'s
        // field: 192 and 218px.
        //
        // The step buttons' padding is Fluent's, and places the glyph inside
        // them; it is not on the spacing ramp. The glyph's box is 14px wide
        // and 16px tall: Fluent draws a 16px chevron in a box 14px wide.
        let (height, padding_left, field_width, increment_padding, decrement_padding) = if small {
            (
                px(24.),
                spacing.s,
                px(192.),
                [px(3.), px(6.), px(0.), px(4.)],
                [px(0.), px(6.), px(3.), px(4.)],
            )
        } else {
            (
                px(32.),
                spacing.m_nudge,
                px(218.),
                [px(4.), px(5.), px(1.), px(5.)],
                [px(1.), px(5.), px(4.), px(5.)],
            )
        };
        let background = match appearance {
            SpinButtonAppearance::Outline
            | SpinButtonAppearance::Underline
            | SpinButtonAppearance::FilledLighter => c.neutral_background_1,
            SpinButtonAppearance::FilledDarker => c.neutral_background_3,
        };
        let (rest, hover, focus) = match appearance {
            // The bottom stroke is darker than the other three: it is the one
            // that has to meet the contrast requirement for a control
            // boundary. Unlike a text field's, it stays neutral in focus.
            SpinButtonAppearance::Outline | SpinButtonAppearance::Underline => (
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
                    bottom: c.neutral_stroke_accessible_pressed,
                },
            ),
            // A filled field keeps a stroke in the transparent role: nothing
            // in the light and dark themes, a real boundary in high contrast.
            SpinButtonAppearance::FilledDarker | SpinButtonAppearance::FilledLighter => (
                Strokes::uniform(c.transparent_stroke),
                Strokes::uniform(c.transparent_stroke_interactive),
                Strokes::uniform(c.transparent_stroke_interactive),
            ),
        };
        let (rest, hover) = if invalid {
            let invalid = Strokes::uniform(c.palette_red_border_2);
            (invalid, invalid)
        } else {
            (rest, hover)
        };
        // A step button takes the hover and pressed fill of the surface it
        // is on.
        let (step_hover, step_pressed) = match appearance {
            SpinButtonAppearance::Outline | SpinButtonAppearance::Underline => {
                (c.subtle_background_hover, c.subtle_background_pressed)
            }
            SpinButtonAppearance::FilledDarker => {
                (c.neutral_background_3_hover, c.neutral_background_3_pressed)
            }
            SpinButtonAppearance::FilledLighter => {
                (c.neutral_background_1_hover, c.neutral_background_1_pressed)
            }
        };
        let mut selection = c.brand_background;
        selection.a = 0.4;
        Self {
            height,
            padding_left,
            field_width,
            gap: spacing.xs,
            button_width: px(24.),
            increment_padding,
            decrement_padding,
            glyph_box: (px(14.), px(16.)),
            radius: match appearance {
                SpinButtonAppearance::Underline => theme.radius.none,
                _ => theme.radius.medium,
            },
            button_radius: theme.radius.medium,
            stroke_thin: theme.stroke.thin,
            stroke_thick: theme.stroke.thick,
            text: TextRole::for_control(size).token(theme),
            font_family: theme.font_family.clone(),
            font_features: theme.font_features.clone(),
            background,
            foreground: c.neutral_foreground_1,
            rest,
            hover,
            focus,
            step: StepColors {
                hover: step_hover,
                pressed: step_pressed,
                glyph: c.neutral_foreground_3,
                glyph_hover: c.neutral_foreground_3_hover,
                glyph_disabled: c.neutral_foreground_disabled,
            },
            disabled_background: c.transparent_background,
            disabled_stroke: c.neutral_stroke_disabled,
            disabled_foreground: c.neutral_foreground_disabled,
            focus_underline: c.compound_brand_stroke,
            focus_underline_pressed: c.compound_brand_stroke_pressed,
            placeholder: c.neutral_foreground_4,
            selection,
            caret: c.neutral_foreground_1,
            surface: c.neutral_background_1,
            underline_only: matches!(appearance, SpinButtonAppearance::Underline),
        }
    }
}

/// How a step moves the value.
#[derive(Clone, Copy)]
enum Move {
    /// By the step or the page step, up or down.
    By(StepAction, f64),
    /// To a bound.
    To(f64),
}

/// Keep one subscription per mounted field and read the latest bounds and handler.
struct CommitRelay {
    current: Rc<RefCell<(Numbers, CommitHandler)>>,
    dirty: Rc<Cell<bool>>,
    _subscription: Subscription,
}

fn relay_commit(
    state: &Entity<InputState>,
    numbers: Numbers,
    handler: CommitHandler,
    window: &mut Window,
    cx: &mut App,
) -> Rc<Cell<bool>> {
    window.with_global_id(
        ("fluent-spin-commit", state.entity_id()).into(),
        |id, window| {
            window.with_element_state(id, |relay: Option<CommitRelay>, window| {
                let relay = if let Some(relay) = relay {
                    *relay.current.borrow_mut() = (numbers, handler);
                    relay
                } else {
                    let current = Rc::new(RefCell::new((numbers, handler)));
                    let dirty = Rc::new(Cell::new(false));
                    let subscription = window.subscribe(state, cx, {
                        let current = current.clone();
                        let dirty = dirty.clone();
                        move |state, event: &InputEvent, window, cx| {
                            match event {
                                InputEvent::Change => return dirty.set(true),
                                InputEvent::PressEnter { .. } => {}
                                InputEvent::Blur if dirty.get() => {}
                                _ => return,
                            }
                            let state = state.read(cx);
                            let presentation = state.presentation();
                            if presentation.is_disabled()
                                || presentation.is_readonly()
                                || state.is_composing()
                            {
                                return;
                            }
                            dirty.set(false);
                            let (numbers, handler) = current.borrow().clone();
                            handler(&numbers.validate(&state.value()), window, cx);
                        }
                    });
                    CommitRelay {
                        current,
                        dirty,
                        _subscription: subscription,
                    }
                };
                (relay.dirty.clone(), relay)
            })
        },
    )
}

/// What a step needs: the state it changes, and the spin button's settings.
#[derive(Clone)]
struct Stepper {
    state: Entity<InputState>,
    numbers: Numbers,
    dirty: Option<Rc<Cell<bool>>>,
    /// Told the new text after a step: setting the state's value emits no
    /// change event.
    on_change: Option<ChangeHandler>,
}

impl Stepper {
    /// Moves the value, as Base's number input does, and focuses the field.
    /// A disabled or read-only field is left as it is.
    fn apply(&self, step: Move, window: &mut Window, cx: &mut App) {
        let (min, max) = (self.numbers.min, self.numbers.max);
        let stepped = self.state.update(cx, |state, cx| {
            let presentation = state.presentation();
            if presentation.is_disabled() || presentation.is_readonly() {
                return None;
            }
            state.focus(window, cx);
            let value = state.value();
            let next = match &self.numbers.custom {
                Some((_, format)) => {
                    // Base steps decimal-point text. Reject malformed drafts
                    // before stepping so they cannot be mistaken for zero.
                    let next = match step {
                        Move::To(bound) => bound,
                        Move::By(action, by) => {
                            let current = self.numbers.parse(&value)?.to_string();
                            step_value(&current, action, by, min, max)?.parse().ok()?
                        }
                    };
                    format(next)
                }
                None => match step {
                    Move::By(action, by) => step_value(&value, action, by, min, max)?.into(),
                    Move::To(bound) => format_number(bound).into(),
                },
            };
            if next == value {
                return None;
            }
            state.set_value(next, window, cx);
            Some(state.value())
        });
        if let Some(value) = stepped {
            if let Some(dirty) = &self.dirty {
                dirty.set(true);
            }
            if let Some(on_change) = &self.on_change {
                on_change(&value, window, cx);
            }
        }
    }
}

/// A bound as the field shows it: without a fraction when it has none.
fn format_number(value: f64) -> String {
    if value.fract() == 0. && value.abs() < 1e15 {
        format!("{value:.0}")
    } else {
        value.to_string()
    }
}

/// Whether the value is already at the bound a step in `action`'s direction
/// goes to, as Base's number input decides it: a value that is not a number
/// can still be stepped up from, and not down towards a minimum.
fn at_bound(value: Option<f64>, action: StepAction, min: Option<f64>, max: Option<f64>) -> bool {
    let bound = match action {
        StepAction::Increment => max,
        StepAction::Decrement => min,
    };
    let Some(bound) = bound else {
        return false;
    };
    match value {
        Some(value) => match action {
            StepAction::Increment => value >= bound,
            StepAction::Decrement => value <= bound,
        },
        None => action == StepAction::Decrement,
    }
}

impl RenderOnce for SpinButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let size = crate::size::resolve_control_size(self.size, cx);
        let (mut style, underline_in, underline_out) = {
            let theme = cx.fluent();
            (
                Resolved::new(self.appearance, size, self.invalid, theme),
                theme.duration.normal,
                theme.duration.ultra_fast,
            )
        };
        let entity_id = self.state.entity_id();
        let frame_id = self
            .id
            .unwrap_or_else(|| ElementId::from(("fluent-spinbutton", entity_id)));
        let dirty = window.with_element_namespace(frame_id.clone(), |window| {
            relay_change(&self.state, self.on_change.clone(), window, cx);
            self.on_commit
                .map(|handler| relay_commit(&self.state, self.numbers.clone(), handler, window, cx))
        });

        if self.numbers.custom.is_none() {
            self.state.update(cx, |state, _| state.ensure_number_mask());
        }
        let presentation = self.state.read(cx).presentation();
        let disabled = presentation.is_disabled();
        if let Some(ink) = crate::row::ink().filter(|_| disabled) {
            style.disabled_stroke = ink;
            style.disabled_foreground = ink;
            style.step.glyph_disabled = ink;
        }
        let readonly = presentation.is_readonly();
        let value = self.state.read(cx).value();
        let focused = !disabled && presentation.focus_handle().is_focused(window);
        let number = self.numbers.parse(&value);

        let placeholder =
            Some(presentation.placeholder().clone()).filter(|placeholder| !placeholder.is_empty());
        let accessibility_label = self.accessibility_label.or_else(|| placeholder.clone());
        if !disabled {
            // The editor holds the keyboard focus, so it is the element a
            // screen reader is on, and carries the spin button's role, name
            // and value. Base's editor node has no numeric value, minimum,
            // maximum or step (`InputAccessibility`), so its value is the
            // text it shows.
            self.state.update(cx, |state, _| {
                state.set_accessibility(
                    InputAccessibility::new(Some(Role::SpinButton))
                        .with_label(accessibility_label.clone())
                        .with_placeholder(placeholder.clone()),
                );
            });
        }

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
        self.state
            .update(cx, |state, _| state.set_editor_style(editor_style));
        let text_align =
            crate::input::sync_text_align(&frame_id, &self.style, &self.state, window, cx);

        // The underline grows from the centre when the field takes focus and
        // shrinks back, much faster, when it loses it, as a Textarea's does:
        // `durationNormal` in, `durationUltraFast` out, on the browser's
        // `ease`, which no token holds. Under reduced motion it is there or
        // not.
        let shown = transition(
            (frame_id.clone(), "underline"),
            if focused { 1.0_f32 } else { 0.0 },
            Transition::new(if focused { underline_in } else { underline_out })
                .easing(Easing::Ease),
            window,
            cx,
        );

        let stepper = Stepper {
            state: self.state.clone(),
            numbers: self.numbers.clone(),
            dirty,
            on_change: self.on_change,
        };
        let step = self.step;
        let page_step = self.page_step.unwrap_or(self.step);
        let inert = disabled || readonly;
        let (min, max) = (self.numbers.min, self.numbers.max);
        let cannot_step = disabled || (number.is_none() && self.numbers.custom.is_some());
        let increment_disabled = cannot_step || at_bound(number, StepAction::Increment, min, max);
        let decrement_disabled = cannot_step || at_bound(number, StepAction::Decrement, min, max);

        let rtl = LayoutDirection::global(cx).is_rtl();
        let group: SharedString = format!("fluent-spinbutton-{entity_id}").into();
        // The frame's strokes and each step button take their hover look
        // from one answer each.
        let pointer = Hover::of(frame_id.clone(), window);
        let hovered = !disabled && !focused && pointer.is_on();
        let increment_pointer = Hover::of_part(frame_id.clone(), part::INCREMENT, window);
        let decrement_pointer = Hover::of_part(frame_id.clone(), part::DECREMENT, window);

        // A step button: Base's, kept out of the tab order since the field
        // already takes the keys, named for assistive technology, and drawn
        // under the frame's strokes, which run over its outer edges.
        let step_button = |action: StepAction| {
            let (id, icon_id, name, glyph, padding, disabled, pointer) = match action {
                StepAction::Increment => (
                    part::INCREMENT,
                    part::INCREMENT_ICON,
                    "Increment",
                    IconName::ChevronUp16,
                    style.increment_padding,
                    increment_disabled,
                    &increment_pointer,
                ),
                StepAction::Decrement => (
                    part::DECREMENT,
                    part::DECREMENT_ICON,
                    "Decrement",
                    IconName::ChevronDown16,
                    style.decrement_padding,
                    decrement_disabled,
                    &decrement_pointer,
                ),
            };
            let hovered = !disabled && pointer.is_on();
            let colors = style.step;
            // GPUI paints a glyph in the colour set on the glyph itself, so
            // the pointer's colour goes on the glyph too. Its hover and
            // pressed colours are one value in every Fluent theme, so the
            // hover colour serves for both.
            let glyph = Icon::new(glyph)
                .into_svg(style.glyph_box.0, colors.glyph)
                .text_color(if disabled {
                    colors.glyph_disabled
                } else if hovered {
                    colors.glyph_hover
                } else {
                    colors.glyph
                });
            let stepper = stepper.clone();
            let button = Button::new(id)
                .focusable(false)
                .accessibility_label(name)
                .disabled(disabled)
                .flex_1()
                .min_h_0()
                .pt(padding[0])
                .pe(padding[1], cx)
                .pb(padding[2])
                .ps(padding[3], cx)
                .map(|button| match (action, rtl) {
                    (StepAction::Increment, false) => button.rounded_tr(style.button_radius),
                    (StepAction::Increment, true) => button.rounded_tl(style.button_radius),
                    (StepAction::Decrement, false) => button.rounded_br(style.button_radius),
                    (StepAction::Decrement, true) => button.rounded_bl(style.button_radius),
                })
                .hover_on(hovered, |style| style.bg(colors.hover))
                .when(!disabled, |button| {
                    button
                        .cursor_pointer()
                        .active(|pressed| pressed.bg(colors.pressed))
                })
                .when(disabled, |button| button.cursor_not_allowed())
                .on_click(move |_, window, cx| stepper.apply(Move::By(action, step), window, cx))
                .child(
                    div()
                        .id(icon_id)
                        .test_support()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .w(style.glyph_box.0)
                        .h(style.glyph_box.1)
                        .child(glyph),
                );
            pointer.track(button)
        };

        // Fluent draws the spin button's strokes on a pseudo-element over the
        // whole box, the step buttons included, and its focus underline on
        // another. GPUI has one border colour per element and paints a
        // parent's border under its children, so both are overlays the size
        // of the frame, laid after the buttons: one stroking every side, then
        // one stroking only the bottom, which follows the frame's corners the
        // way a CSS bottom border does.
        let overlay = || div().absolute().inset_0();
        let sides = (!style.underline_only).then(|| {
            overlay()
                .rounded(style.radius)
                .border(style.stroke_thin)
                .border_color(if hovered {
                    style.hover.sides
                } else {
                    strokes.sides
                })
        });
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
        // While the pointer is held down anywhere on a focused spin button,
        // a step button included, the underline takes the pressed brand
        // colour. It is in the tree, zero wide, while it is hidden too: the
        // press that focuses the field comes before the underline shows,
        // and only an element that was there for the press is active.
        let underline = {
            let inset = relative((1. - shown) / 2.);
            let pressed = style.focus_underline_pressed;
            div()
                .id("underline")
                .absolute()
                .top_0()
                .bottom_0()
                .left(inset)
                .right(inset)
                .rounded_b(style.radius)
                .border_b(style.stroke_thick)
                .border_color(style.focus_underline)
                .group_pressed(group.clone(), move |active| active.border_color(pressed))
        };

        let text = disabled.then(|| {
            if value.is_empty() {
                presentation.placeholder().clone()
            } else {
                value.clone()
            }
        });

        let frame = InputBase::new(frame_id)
            .group(group.clone())
            .focused(focused)
            .disabled(disabled)
            .when(disabled, |frame| frame.key_context(CONTEXT))
            .when(!disabled, |frame| {
                crate::row::guard_composing(frame, &self.state, &[CONTEXT], window, cx)
            })
            .relative()
            .flex_row_dir(cx)
            .h(style.height)
            .ps(style.padding_left, cx)
            .gap(style.gap)
            .rounded(style.radius)
            .bg(background)
            .text_color(foreground)
            .text_size(style.text.size)
            .line_height(style.text.line_height)
            .font_family(style.font_family.clone())
            .font_features(style.font_features.clone())
            .when(!disabled, |this| this.cursor_text())
            .when(disabled, |this| this.cursor_not_allowed())
            .map(|frame| {
                if disabled {
                    // The editor is out of the tree, so the frame is the
                    // spin button, and here it can say everything: the
                    // focus it does not have is not a concern.
                    frame
                        .role(RoleOverride::Role(Role::SpinButton))
                        .when_some(accessibility_label, |frame, label| {
                            frame.accessibility_label(label)
                        })
                        .when_some(placeholder, |frame, placeholder| {
                            frame.aria_placeholder(placeholder)
                        })
                        .aria_value(value.clone())
                        .when_some(number, |frame, number| frame.aria_numeric_value(number))
                        .when_some(min, |frame, min| frame.aria_min_numeric_value(min))
                        .when_some(max, |frame, max| frame.aria_max_numeric_value(max))
                        .aria_numeric_value_step(step)
                } else {
                    // One spin button, not two: the frame steps aside for
                    // the editor.
                    frame.role(RoleOverride::Presentational)
                }
            })
            .when(!disabled, |frame| {
                // A press anywhere on the spin button, a step button
                // included, puts the keyboard focus in the field, as Base's
                // number input does.
                let state = self.state.clone();
                frame.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    if !window.default_prevented() {
                        state.update(cx, |state, cx| state.focus(window, cx));
                        window.prevent_default();
                    }
                })
            })
            .when(!inert, |frame| {
                let (to_min, to_max) = (stepper.clone(), stepper.clone());
                let move_by = |action, by| {
                    let stepper = stepper.clone();
                    move |window: &mut Window, cx: &mut App| {
                        stepper.apply(Move::By(action, by), window, cx)
                    }
                };
                let (up, down) = (
                    move_by(StepAction::Increment, step),
                    move_by(StepAction::Decrement, step),
                );
                let (page_up, page_down) = (
                    move_by(StepAction::Increment, page_step),
                    move_by(StepAction::Decrement, page_step),
                );
                let state_inc = self.state.clone();
                let state_dec = self.state.clone();
                let state_inc_page = self.state.clone();
                let state_dec_page = self.state.clone();
                let state_min = self.state.clone();
                let state_max = self.state.clone();
                frame
                    .on_action(move |_: &Increment, window, cx| {
                        if !state_inc.read(cx).is_composing() {
                            up(window, cx);
                        }
                    })
                    .on_action(move |_: &Decrement, window, cx| {
                        if !state_dec.read(cx).is_composing() {
                            down(window, cx);
                        }
                    })
                    .on_action(move |_: &IncrementPage, window, cx| {
                        if !state_inc_page.read(cx).is_composing() {
                            page_up(window, cx);
                        }
                    })
                    .on_action(move |_: &DecrementPage, window, cx| {
                        if !state_dec_page.read(cx).is_composing() {
                            page_down(window, cx);
                        }
                    })
                    .on_action(move |_: &ToMinimum, window, cx| {
                        if state_min.read(cx).is_composing() {
                            return;
                        }
                        match min {
                            Some(min) => to_min.apply(Move::To(min), window, cx),
                            // No bound to go to: Home moves the caret.
                            None => cx.propagate(),
                        }
                    })
                    .on_action(move |_: &ToMaximum, window, cx| {
                        if state_max.read(cx).is_composing() {
                            return;
                        }
                        match max {
                            Some(max) => to_max.apply(Move::To(max), window, cx),
                            None => cx.propagate(),
                        }
                    })
            })
            .child(
                // The field grows and shrinks with a frame that has been
                // sized, and gives an unsized frame its width.
                div()
                    .id(part::INPUT)
                    .test_support()
                    .flex()
                    .items_center()
                    .flex_grow_1()
                    .flex_shrink(1.)
                    .w(style.field_width)
                    .min_w_0()
                    .map(|field| match text {
                        Some(text) => field.child(
                            div()
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .when_some(text_align, |this, align| {
                                    crate::input::apply_text_align(this.w_full(), align)
                                })
                                .child(text),
                        ),
                        None => field.child(gpui_kit::base::input::Input::new(&self.state)),
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .w(style.button_width)
                    .child(step_button(StepAction::Increment))
                    .child(step_button(StepAction::Decrement)),
            )
            .when_some(sides, |this, sides| this.child(sides))
            .when_some(bottom, |this, bottom| this.child(bottom))
            .child(underline)
            .refine_style(&self.style);
        pointer.track(frame)
    }
}
