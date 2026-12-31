//! Field: a label, a control, a validation message and a hint, laid out
//! together.
//!
//! The parts are Fluent's: the label is a [`Label`], the control whatever
//! the field is given, and the message and the hint small text under it.
//! Field draws nothing of its own. It sizes its label, and a control it
//! knows, together; marks that control invalid when its message is an error;
//! and gives it the words a screen reader needs, since a control cannot point
//! at its label, its message or its hint (`docs/accessibility.md`).

use fluent_assets::IconName;
use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::base::{LayoutDirection, LogicalStyledExt as _, StyledExt as _, TestSupportExt as _};
use gpui_kit::{
    AnyElement, App, Axis, Div, ElementId, Font, FontStyle, Hsla, InteractiveElement as _,
    IntoElement, ParentElement, Pixels, RenderOnce, SharedString, Stateful,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div,
    prelude::FluentBuilder as _, px, relative,
};
use smallvec::SmallVec;

use crate::access_key::AccessKey;
use crate::{FluentSize, Icon, Label, Sizable, TextRole};

/// The element ids of a field's parts, below the field's own id.
///
/// With `test-support` each part is observed under its id, so a UI test or
/// the reference suite can find the box the part was laid out at. Named as
/// `reference/cases/field.md` names them.
pub mod part {
    /// The label's box, with the padding and margin that space it from the
    /// control.
    pub const LABEL: &str = "label";
    /// The required marker, inside the label.
    pub const REQUIRED: &str = crate::label::part::REQUIRED;
    /// The control's box, as wide as the field.
    pub const CONTROL: &str = "control";
    /// The box the control's text is laid out in, where the control is an
    /// `Input`.
    #[cfg(feature = "input")]
    pub const CONTROL_INPUT: &str = crate::input::part::FIELD;
    /// The validation message, with its icon in its left padding.
    pub const VALIDATION_MESSAGE: &str = "validation-message";
    /// The validation message's icon.
    pub const VALIDATION_MESSAGE_ICON: &str = "validation-message-icon";
    /// The hint.
    pub const HINT: &str = "hint";
}

/// The share of a horizontal field's width its label's column takes: Fluent
/// sets the grid's columns to `33% 1fr`. A proportion, in no token.
const HORIZONTAL_LABEL_SHARE: f32 = 0.33;

/// The padding above and below a large vertical field's label. Fluent's own
/// length, in no token: the reference measures `padding: 1px 0`.
const LARGE_LABEL_PADDING: f32 = 1.;

/// How far below the baseline the validation icon sits. Fluent's own length,
/// in no token: the reference measures `vertical-align: -1px`.
const ICON_DROP: f32 = 1.;

/// The edge of the validation icon: the 12px glyphs Fluent designed for it.
const ICON_EDGE: f32 = 12.;

/// What a field's validation message says of the value.
///
/// Fluent may add a verdict, so a `match` on this outside the library needs
/// a wildcard arm.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum FieldValidationState {
    /// A message with no verdict, and no icon. The default.
    #[default]
    None,
    /// The value is wrong: the message and its icon are red, and the control
    /// is marked invalid.
    Error,
    /// The value is allowed but worth a second look.
    Warning,
    /// The value is good.
    Success,
}

impl FieldValidationState {
    /// The word a screen reader is given for the verdict.
    pub(crate) fn word(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::Error => Some("Error"),
            Self::Warning => Some("Warning"),
            Self::Success => Some("Success"),
        }
    }

    fn icon(self) -> Option<IconName> {
        match self {
            Self::None => None,
            Self::Error => Some(IconName::DiamondDismiss12Filled),
            Self::Warning => Some(IconName::Warning12Filled),
            Self::Success => Some(IconName::CheckmarkCircle12Filled),
        }
    }
}

/// What a field, or a settings card, tells the control it sets up, and what
/// it learns from it. Only this crate names these.
mod sealed {
    use gpui_kit::{AnyElement, App, FocusHandle, SharedString};

    use crate::FluentSize;

    /// What a field tells the control it holds.
    pub struct ControlContext {
        /// `None` leaves the control at the size it was built with.
        pub size: Option<FluentSize>,
        /// Whether the control is made as wide as what holds it.
        pub fill: bool,
        /// Whether the field's message is an error.
        pub invalid: bool,
        /// What the control is named.
        pub name: ControlName,
    }

    /// The name of a control that is set up.
    pub enum ControlName {
        /// These words, in place of any the control was built with.
        Whole(SharedString),
        /// The control's own name, then these words, where it has both. What
        /// holds it has no name to give it.
        Added(Option<SharedString>),
    }

    impl ControlName {
        /// The name to give a control whose own is `own`; `None` leaves it.
        pub fn after(&self, own: Option<SharedString>) -> Option<SharedString> {
            match self {
                Self::Whole(name) => Some(name.clone()),
                Self::Added(words) => Some(format!("{}. {}", own?, words.as_ref()?).into()),
            }
        }
    }

    /// A control as the field lays it out, and what the field learnt from
    /// it.
    pub struct PlacedControl {
        pub element: AnyElement,
        /// Whether the control says it is disabled.
        pub disabled: bool,
        /// Whether the label is greyed with the disabled control.
        pub greys_label: bool,
        /// The handle a click on the label focuses.
        pub focus_handle: FocusHandle,
    }

    /// What [`FieldControl`](super::FieldControl) is made of. It is in a
    /// private module so that only this crate implements it or names what it
    /// passes.
    pub trait Sealed: Sized {
        fn place(self, context: &ControlContext, cx: &App) -> PlacedControl;
    }
}

pub(crate) use sealed::{ControlContext, ControlName, PlacedControl};

/// A control a [`Field`] sets up itself, given to it with
/// [`Field::control`].
///
/// The field gives such a control its own size, makes it as wide as the
/// field, marks it invalid when the field's message is an error, and names
/// it for assistive technology. Each control's feature enables its
/// implementation. Supported controls are `Input`, `Textarea`, `SpinButton`,
/// `SearchBox`, `Dropdown`, `Combobox`, `AutoSuggestBox`, `Select`, `TagPicker`,
/// `DatePicker`, `TimePicker` and `FontPicker`.
///
/// Only this crate can implement the trait. Add any other control as a
/// child of the field and set it up yourself.
pub trait FieldControl: sealed::Sealed {}

/// The four controls over an editor state, which says whether it is disabled
/// and holds the focus handle.
macro_rules! text_field_control {
    ($($feature:literal => $control:ident),+ $(,)?) => {$(
        #[cfg(feature = $feature)]
        impl sealed::Sealed for crate::$control {
            fn place(self, context: &ControlContext, cx: &App) -> PlacedControl {
                let (disabled, focus_handle) = {
                    let presentation = self.state().read(cx).presentation();
                    (
                        presentation.is_disabled(),
                        presentation.focus_handle().clone(),
                    )
                };
                let invalid = self.is_invalid() || context.invalid;
                let own = self.accessibility_label.clone().or_else(|| {
                    let state = self.state().read(cx).presentation();
                    Some(state.placeholder().clone()).filter(|text| !text.is_empty())
                });
                let control = self.invalid(invalid);
                let control = match context.name.after(own) {
                    Some(name) => control.accessibility_label(name),
                    None => control,
                };
                let control = match context.size {
                    Some(size) => control.with_size(size),
                    None => control,
                };
                PlacedControl {
                    element: control
                        .when(context.fill, |control| control.w_full())
                        .into_any_element(),
                    disabled,
                    greys_label: true,
                    focus_handle,
                }
            }
        }

        #[cfg(feature = $feature)]
        impl FieldControl for crate::$control {}
    )+};
}

text_field_control!(
    "input" => Input,
    "textarea" => Textarea,
    "spinbutton" => SpinButton,
    "searchbox" => SearchBox,
);

/// The controls over a state of their own, which holds what the field's label
/// focuses.
macro_rules! picker_control {
    (@own TimePicker, $picker:expr) => {
        $picker.label.clone()
    };
    (@own AutoSuggestBox, $picker:expr) => {
        $picker.label.clone()
    };
    (@own $control:ident, $picker:expr) => {
        $picker.accessibility_label.clone()
    };
    (@focus TagPicker, $picker:expr, $cx:expr) => { $picker.field_focus($cx) };
    (@focus $control:ident, $picker:expr, $cx:expr) => {{
        use gpui_kit::Focusable as _;
        $picker.state.read($cx).focus_handle($cx)
    }};
    ($($feature:literal => $control:ident => $disabled:expr),+ $(,)?) => {$(
        #[cfg(feature = $feature)]
        impl sealed::Sealed for crate::$control {
            fn place(self, context: &ControlContext, cx: &App) -> PlacedControl {
                let disabled: fn(&crate::$control, &App) -> bool = $disabled;
                let disabled = disabled(&self, cx);
                let focus_handle = picker_control!(@focus $control, self, cx);
                let control = match context.name.after(picker_control!(@own $control, self)) {
                    Some(name) => self.accessibility_label(name),
                    None => self,
                };
                let control = match context.size {
                    Some(size) => control.with_size(size),
                    None => control,
                };
                // Only ever set, so a control the caller marked invalid
                // stays so in a field with no error.
                let control = if context.invalid {
                    control.invalid(true)
                } else {
                    control
                };
                PlacedControl {
                    element: control
                        .when(context.fill, |control| control.w_full())
                        .into_any_element(),
                    disabled,
                    // A field around a disabled date picker is told so with
                    // `Field::disabled`.
                    greys_label: $feature != "datepicker",
                    focus_handle,
                }
            }
        }

        #[cfg(feature = $feature)]
        impl FieldControl for crate::$control {}
    )+};
}

picker_control!(
    "timepicker" => TimePicker => |picker, _| picker.disabled,
    "autosuggestbox" => AutoSuggestBox => |picker, cx| {
        picker
            .state
            .read(cx)
            .input()
            .read(cx)
            .presentation()
            .is_disabled()
    },
    "dropdown" => Dropdown => |dropdown, _| dropdown.is_disabled(),
    "combobox" => Combobox => |combobox, _| combobox.is_disabled(),
    "fontpicker" => FontPicker => |picker, _| picker.is_disabled(),
    "select" => Select => |select, _| select.is_disabled(),
    // Named for its text field; the list of chosen tags keeps the name
    // the caller gave it with `tags_label`.
    "tagpicker" => TagPicker => |picker, _| picker.is_disabled(),
    "datepicker" => DatePicker => |picker, _| picker.is_disabled(),
);

pub(crate) type PlaceControl = Box<dyn FnOnce(&ControlContext, &App) -> PlacedControl>;

/// `control`, to be set up when what holds it is rendered.
pub(crate) fn place_control(control: impl FieldControl + 'static) -> PlaceControl {
    Box::new(move |context, cx| sealed::Sealed::place(control, context, cx))
}

/// A Fluent 2 field: a label, one control, and a validation message and a
/// hint under it.
///
/// The control is whatever the field is given. One of the library's own text
/// fields and pickers goes in with [`control`](Self::control), and the field
/// sizes it, marks it invalid and names it:
///
/// ```ignore
/// let name = cx.new(|cx| InputState::new(window, cx));
/// Field::new("name", "Name")
///     .required(true)
///     .with_validation(FieldValidationState::Error, "Enter a name")
///     .control(Input::new(&name))
/// ```
///
/// Anything else is a child, which the caller sets up, naming it from the
/// field:
///
/// ```ignore
/// let field = Field::new("density", "Density").hint("Applies to every list");
/// let group = RadioGroup::new("density-choice")
///     .accessibility_label(field.accessible_name())
///     .radio(Radio::new("compact").label("Compact"))
///     .radio(Radio::new("comfortable").label("Comfortable"));
/// field.child(group)
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct Field {
    id: ElementId,
    label: SharedString,
    control: Option<PlaceControl>,
    children: SmallVec<[AnyElement; 1]>,
    axis: Axis,
    size: Option<FluentSize>,
    required: bool,
    disabled: bool,
    validation_state: FieldValidationState,
    validation_message: Option<SharedString>,
    hint: Option<SharedString>,
    info: Option<SharedString>,
    access_key: Option<AccessKey>,
    style: StyleRefinement,
}

impl Field {
    /// A vertical, medium field with `label` above its control.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            control: None,
            children: SmallVec::new(),
            axis: Axis::Vertical,
            size: None,
            required: false,
            disabled: false,
            validation_state: FieldValidationState::default(),
            validation_message: None,
            hint: None,
            info: None,
            access_key: None,
            style: StyleRefinement::default(),
        }
    }

    /// The label's text.
    pub fn label(&self) -> &SharedString {
        &self.label
    }

    /// Sets the field's control to one the field sets up itself: see
    /// [`FieldControl`] for which those are and what is done to them.
    ///
    /// The control is given the field's size and width, is marked invalid
    /// while the field's message is an error, and is named with
    /// [`accessible_name`](Self::accessible_name) followed by
    /// [`accessible_description`](Self::accessible_description), whatever
    /// name it was built with: none of these controls can carry a
    /// description apart from its name. A click on the label focuses the
    /// control, and the label is greyed with a disabled one, except a date picker:
    /// see [`disabled`](Self::disabled).
    ///
    /// The control is set up when the field is rendered, so it does not
    /// matter where in a chain of builders this comes. A second call
    /// replaces the first control.
    pub fn control(mut self, control: impl FieldControl + 'static) -> Self {
        self.control = Some(place_control(control));
        self
    }

    /// Sets which way the label and the control run. Vertical, the default,
    /// is the label above the control; horizontal is the label in a column
    /// beside it, a third of the field's width.
    pub fn axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }

    /// The label above the control. The default.
    pub fn vertical(self) -> Self {
        self.axis(Axis::Vertical)
    }

    /// The label beside the control.
    pub fn horizontal(self) -> Self {
        self.axis(Axis::Horizontal)
    }

    /// Whether the label is above the control.
    pub fn is_vertical(&self) -> bool {
        self.axis == Axis::Vertical
    }

    /// The size set on this component; `None` when it follows
    /// [`control_size`](crate::control_size).
    pub fn size(&self) -> Option<FluentSize> {
        self.size
    }

    /// Marks the field as one that must be filled in: its label carries the
    /// required marker, and its description says so.
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    /// Whether the field must be filled in.
    pub fn is_required(&self) -> bool {
        self.required
    }

    /// Greys the label, for a field whose control is disabled.
    ///
    /// A control given with [`control`](Self::control) says so itself, except
    /// a date picker; this is for that and for any control that is a child.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether the field was told its control is disabled.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// Sets the validation message and what it says of the value.
    pub fn with_validation(
        mut self,
        state: FieldValidationState,
        message: impl Into<SharedString>,
    ) -> Self {
        self.validation_state = state;
        self.validation_message = Some(message.into());
        self
    }

    /// What the validation message says of the value.
    pub fn validation_state(&self) -> FieldValidationState {
        self.validation_state
    }

    /// The validation message.
    pub fn validation_message(&self) -> Option<&SharedString> {
        self.validation_message.as_ref()
    }

    /// Sets the hint: small text under everything else, which says what the
    /// field wants.
    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// The hint.
    pub fn hint_text(&self) -> Option<&SharedString> {
        self.hint.as_ref()
    }

    /// Gives the label an info button, which opens a small surface that says
    /// `info`: the label becomes an [`InfoLabel`](crate::InfoLabel) of the
    /// field's size, with the field's required marker before the button.
    ///
    /// The info is the button's to open. It is not part of what the
    /// control is described by.
    pub fn info(mut self, info: impl Into<SharedString>) -> Self {
        self.info = Some(info.into());
        self
    }

    /// What the label's info button says.
    pub fn info_text(&self) -> Option<&SharedString> {
        self.info.as_ref()
    }

    /// The access key: Alt and the key focus the field's control from
    /// anywhere in the window. It is underlined in the label when a Button's
    /// is. A control that is a child of the field is focused at its
    /// first tab stop. The text of a field of one line is selected, so that
    /// typing replaces it; a `Textarea` keeps its caret. Which character to
    /// choose, and what comes first where several controls have it, is as for a
    /// Button's access key.
    pub fn access_key(mut self, key: impl Into<AccessKey>) -> Self {
        self.access_key = Some(key.into());
        self
    }

    /// The name of the field's control: the label.
    ///
    /// Give it to a control that is a child of the field as its
    /// `accessibility_label`.
    pub fn accessible_name(&self) -> SharedString {
        self.label.clone()
    }

    /// What there is to say of the control beyond its name: that it is
    /// required, the validation message with its verdict in words, and the
    /// hint, each a sentence. `None` for a field with none of the three.
    ///
    /// Give it to a control that is a child of the field as its
    /// accessibility description, or after its name where it has only a
    /// name.
    pub fn accessible_description(&self) -> Option<SharedString> {
        let mut sentences: Vec<String> = Vec::new();
        if self.required {
            sentences.push("Required".into());
        }
        sentences.extend(self.said_below());
        (!sentences.is_empty()).then(|| sentences.join(". ").into())
    }

    /// The validation message, with its verdict in words, and the hint.
    fn said_below(&self) -> impl Iterator<Item = String> {
        let message =
            self.validation_message
                .as_ref()
                .map(|message| match self.validation_state.word() {
                    Some(word) => format!("{word}: {message}"),
                    None => message.to_string(),
                });
        let hint = self.hint.as_ref().map(|hint| hint.to_string());
        message.into_iter().chain(hint)
    }

    /// The name and the description as one label, for a control that has
    /// nowhere else to put the description: "Name, required. Error: Enter a
    /// name. As on your passport".
    fn accessible_label(&self) -> SharedString {
        let mut label = self.label.to_string();
        if self.required {
            label.push_str(", required");
        }
        for sentence in self.said_below() {
            label.push_str(". ");
            label.push_str(&sentence);
        }
        label.into()
    }
}

/// The field's control, for one that is not a [`FieldControl`]: any element.
/// The field lays it out and does nothing else to it.
impl ParentElement for Field {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Sizable for Field {
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = Some(size);
        self
    }
}

impl Styled for Field {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// The colours of a validation message: its text, and its icon.
fn message_colors(state: FieldValidationState, theme: &FluentTheme) -> (Hsla, Hsla) {
    let c = &theme.colors;
    match state {
        FieldValidationState::Error => (c.palette_red_foreground_1, c.palette_red_foreground_1),
        FieldValidationState::Warning => {
            (c.neutral_foreground_3, c.palette_dark_orange_foreground_1)
        }
        FieldValidationState::Success => (c.neutral_foreground_3, c.palette_green_foreground_1),
        FieldValidationState::None => (c.neutral_foreground_3, c.neutral_foreground_3),
    }
}

/// A box of the small text under a control.
fn small_text(id: &'static str, color: Hsla, cx: &App) -> Stateful<Div> {
    let theme = cx.fluent();
    let caption = theme.typography.caption_1;
    div()
        .id(id)
        .relative()
        .w_full()
        .mt(theme.spacing.vertical.xxs)
        .text_size(caption.size)
        .line_height(caption.line_height)
        .font_weight(caption.weight)
        .text_color(color)
        .when(LayoutDirection::global(cx).is_rtl(), |this| {
            this.text_right()
        })
}

/// How far down its message's first line a validation icon sits: as an inline
/// box, its bottom on the baseline, dropped by Fluent's `vertical-align`. The
/// line layout centres the glyphs with the font's size (gpui-pre 0.3.16
/// `src/text_system/line.rs:547`) and sets the baseline on the nearest whole
/// row (`src/window.rs:5618`).
pub(crate) fn validation_icon_top(window: &Window, theme: &FluentTheme) -> Pixels {
    let caption = theme.typography.caption_1;
    let font = Font {
        family: theme.font_family.clone(),
        features: theme.font_features.clone(),
        fallbacks: None,
        weight: caption.weight,
        style: FontStyle::Normal,
    };
    let text_system = window.text_system();
    let font_id = text_system.resolve_font(&font);
    let ascent = text_system.ascent(font_id, caption.size);
    let descent = text_system.descent(font_id, caption.size).abs();
    let baseline = ((caption.line_height - ascent - descent) / 2. + ascent).round();
    baseline + px(ICON_DROP) - px(ICON_EDGE)
}

/// A validation message with its verdict's icon, as a field and a settings
/// card draw it. `ink` takes the place of the message's own colours, for a
/// message on a surface they do not show on.
pub(crate) fn validation_message(
    state: FieldValidationState,
    message: SharedString,
    icon_top: Pixels,
    ink: Option<Hsla>,
    cx: &App,
) -> Stateful<Div> {
    let theme = cx.fluent();
    let (color, icon_color) = message_colors(state, theme);
    let (color, icon_color) = (ink.unwrap_or(color), ink.unwrap_or(icon_color));
    let icon_gap = theme.spacing.horizontal.xs;
    small_text(part::VALIDATION_MESSAGE, color, cx)
        .when_some(state.icon(), |this, icon| {
            this.ps(px(ICON_EDGE) + icon_gap, cx).child(
                div()
                    .id(part::VALIDATION_MESSAGE_ICON)
                    .test_support()
                    .absolute()
                    .inset_s(px(0.), cx)
                    .top(icon_top)
                    .size(px(ICON_EDGE))
                    .child(
                        Icon::new(icon)
                            .with_edge(px(ICON_EDGE))
                            .with_color(icon_color),
                    ),
            )
        })
        .child(message)
}

impl RenderOnce for Field {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let size = crate::size::resolve_control_size(self.size, cx);
        let icon_top = validation_icon_top(window, cx.fluent());
        let context = ControlContext {
            size: Some(size),
            fill: true,
            invalid: self.validation_state == FieldValidationState::Error,
            name: ControlName::Whole(self.accessible_label()),
        };
        let placed = self.control.map(|place| place(&context, cx));
        let disabled = self.disabled || placed.as_ref().is_some_and(|placed| placed.disabled);
        let greyed = self.disabled || placed.as_ref().is_some_and(|p| p.disabled && p.greys_label);
        let focus_handle = placed
            .as_ref()
            .map(|placed| placed.focus_handle.clone())
            .filter(|_| !disabled);
        let access_key = self.access_key.filter(|_| !disabled);
        // The box of a control that is a child, whose own focus is not known.
        let mut control_box = None;
        let access_target = self.access_key.map(|key| {
            if disabled {
                return crate::access_key::claim(key).into_any_element();
            }
            if let Some(control) = &focus_handle {
                return crate::access_key::target(key, control, true, None).into_any_element();
            }
            let focus = window
                .use_keyed_state((self.id.clone(), "control-focus"), cx, |_, cx| {
                    cx.focus_handle()
                })
                .read(cx)
                .clone();
            let target = crate::access_key::box_target(key, &focus).into_any_element();
            control_box = Some(focus);
            target
        });

        let theme = cx.fluent();
        let horizontal = self.axis == Axis::Horizontal;
        // Only a horizontal label needs the control's height, to centre its
        // line on the control's.
        let control_height = size.control_height();
        let label_line = TextRole::for_control(size).token(theme).line_height;
        // The label's padding and its distance to the control. Beside the
        // control, the padding sets the label's text on the control's line.
        let (label_padding, label_gap) = match (horizontal, size) {
            (true, _) => (
                (control_height - label_line) / 2.,
                theme.spacing.horizontal.m,
            ),
            (false, FluentSize::Large) => (px(LARGE_LABEL_PADDING), theme.spacing.vertical.xs),
            (false, _) => (theme.spacing.vertical.xxs, theme.spacing.vertical.xxs),
        };
        let hint_color = theme.colors.neutral_foreground_3;

        let rtl = LayoutDirection::global(cx).is_rtl();

        // The label is the control's, as a browser's `<label for>` is: a
        // click on it puts the focus in the control.
        let label = div()
            .id(part::LABEL)
            .test_support()
            .flex_none()
            .py(label_padding)
            .map(|this| match horizontal {
                true => this.me(label_gap, cx),
                false => this
                    .mb(label_gap)
                    .when(rtl, |this| this.self_end())
                    .when(!rtl, |this| this.self_start()),
            })
            .when_some(focus_handle, |this, focus_handle| {
                this.on_click(move |_, window, cx| window.focus(&focus_handle, cx))
            })
            .map(|this| match self.info {
                // The button is beside the label, not in it: a click on it
                // opens its surface and does not reach the control.
                Some(info) => this.child(
                    crate::InfoLabel::new("field-label", self.label.clone())
                        .underline_key(access_key)
                        .info(info)
                        .with_size(size)
                        .required(self.required)
                        .disabled(greyed),
                ),
                None => this.child(
                    Label::new(self.label.clone())
                        .with_id("field-label")
                        .underline_key(access_key)
                        .with_size(size)
                        .required(self.required)
                        .disabled(greyed),
                ),
            });

        let control = div()
            .id(part::CONTROL)
            .test_support()
            .w_full()
            .when_some(control_box.as_ref(), |this, focus| this.track_focus(focus))
            .children(access_target)
            .children(placed.map(|placed| placed.element))
            .children(self.children);

        let message = self.validation_message.map(|message| {
            validation_message(self.validation_state, message, icon_top, None, cx).test_support()
        });
        let hint = self.hint.map(|hint| {
            small_text(part::HINT, hint_color, cx)
                .test_support()
                .child(hint)
        });

        let body = div()
            .flex()
            .flex_col()
            .child(control)
            .children(message)
            .children(hint);

        div()
            .id(self.id)
            .test_support()
            .flex()
            .map(|this| match horizontal {
                // The label's column is a third of the field, and the label
                // in it as wide as its text.
                true => this
                    .flex_row_dir(cx)
                    .items_start()
                    .child(
                        div()
                            .flex_row_dir(cx)
                            .flex_none()
                            .items_start()
                            .w(relative(HORIZONTAL_LABEL_SHARE))
                            .child(label),
                    )
                    .child(body.flex_1().min_w_0()),
                // A field with no label has no label's row: its control has
                // a label of its own, as a checkbox does.
                false => this
                    .flex_col()
                    .when(!self.label.is_empty(), |this| this.child(label))
                    .child(body),
            })
            .refine_style(&self.style)
    }
}
