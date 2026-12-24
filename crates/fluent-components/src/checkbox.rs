//! Checkbox: a choice that is on, off or mixed, with its label.

use std::rc::Rc;

use fluent_assets::IconName;
use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
pub use gpui_kit::base::CheckboxState;
use gpui_kit::base::{LogicalStyledExt as _, StyledExt as _, TestSupportExt as _};
use gpui_kit::{
    App, ElementId, FocusHandle, Font, FontStyle, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, TextRun, Window, div, prelude::FluentBuilder as _, px,
};

use crate::access_key::AccessKey;
use crate::pointer::{GroupPressStyle as _, Hover, HoverStyle as _};
use crate::{
    FluentSize, Icon, Sizable, Text, TextRole,
    focus::{focus_outline, is_focus_visible},
    row::selection::{self, Indicator, RowInk},
};

type ChangeHandler = Rc<dyn Fn(&CheckboxState, &mut Window, &mut App)>;

/// Group name linking a checkbox's indicator to its root's pointer state.
///
/// One constant is correct for every instance: a group resolves against the
/// nearest ancestor that declares it, which is always the indicator's own
/// checkbox.
const CHECKBOX_GROUP: &str = "fluent-checkbox";

/// The element ids of a checkbox's parts, below the checkbox's own id.
///
/// With `test-support` each part is observed under its id, so a UI test or
/// the screenshot harness can find the box the part was laid out at.
pub mod part {
    /// The box that draws the tick.
    pub const INDICATOR: &str = "indicator";
    /// The label's text box, inside the label's padding. On a
    /// [`required`](super::Checkbox::required) checkbox it holds the text and
    /// the marker after it.
    pub const LABEL: &str = "label";
    /// The required marker, `*`, inside [`LABEL`] after its text.
    pub const REQUIRED: &str = crate::label::part::REQUIRED;
}

/// What Fluent marks a required label with.
const REQUIRED_MARKER: &str = "*";

/// What a required checkbox says of itself after its name, as Field does
/// for its control: GPUI has no required flag to set (`docs/accessibility.md`,
/// "Flags and enumerated states with no setter").
const REQUIRED_DESCRIPTION: &str = "Required";

/// A checkbox's indicator shape.
///
/// Fluent may add a shape, so a `match` on this outside the library needs a
/// wildcard arm.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CheckboxShape {
    /// A square with Fluent's small corner radius. The default.
    #[default]
    Square,
    /// A circle, whose mixed state is a dot. Fluent keeps it for task lists,
    /// where a round box is not mistaken for a radio button.
    Circular,
}

/// Where a checkbox's label sits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CheckboxLabelPosition {
    /// After the indicator, which is Fluent's default reading order.
    #[default]
    After,
    /// Before the indicator, for a row of labelled controls in a form.
    Before,
}

/// A Fluent 2 checkbox.
///
/// Activation, the three-state cycle, focus, keyboard and the accessibility
/// role and toggle state belong to [`gpui_kit::base::Checkbox`]; this type owns
/// Fluent's indicator, glyph and label.
///
/// The value is controlled: pass the current state in and apply the requested
/// one in `on_change`.
///
/// ```ignore
/// Checkbox::new("show-hidden")
///     .label("Show hidden files")
///     .checked(self.show_hidden)
///     .on_change(cx.listener(|this, state: &CheckboxState, _, cx| {
///         this.show_hidden = matches!(state, CheckboxState::Checked);
///         cx.notify();
///     }))
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct Checkbox {
    id: ElementId,
    state: CheckboxState,
    size: Option<FluentSize>,
    label: Option<SharedString>,
    label_position: CheckboxLabelPosition,
    shape: CheckboxShape,
    disabled: bool,
    required: bool,
    on_change: Option<ChangeHandler>,
    accessibility_label: Option<SharedString>,
    focus_handle: Option<FocusHandle>,
    access_key: Option<AccessKey>,
    tab_index: isize,
    tab_stop: bool,
    style: StyleRefinement,
}

impl Checkbox {
    /// An unchecked checkbox with no label.
    ///
    /// A checkbox made in a cell of a `DataGrid`
    /// row that the high-contrast theme fills with the highlight takes that
    /// row's text colour for an unchecked or mixed box's stroke and glyph,
    /// and for its label, which would otherwise vanish into the highlight.
    /// A checked box is the highlight with its tick in that text colour, as
    /// anywhere else.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            state: CheckboxState::Unchecked,
            size: None,
            label: None,
            label_position: CheckboxLabelPosition::default(),
            shape: CheckboxShape::default(),
            disabled: false,
            required: false,
            on_change: None,
            accessibility_label: None,
            focus_handle: None,
            access_key: None,
            tab_index: 0,
            tab_stop: true,
            style: StyleRefinement::default(),
        }
    }

    /// The explicit size, or `None` to follow [`crate::control_size`].
    pub fn size(&self) -> Option<FluentSize> {
        self.size
    }

    /// Sets the three-state value.
    pub fn state(mut self, state: CheckboxState) -> Self {
        self.state = state;
        self
    }

    /// Sets the value from a boolean.
    pub fn checked(mut self, checked: bool) -> Self {
        self.state = if checked {
            CheckboxState::Checked
        } else {
            CheckboxState::Unchecked
        };
        self
    }

    /// Shows the mixed state, for a checkbox that summarises a partly selected
    /// group.
    pub fn indeterminate(mut self, indeterminate: bool) -> Self {
        if indeterminate {
            self.state = CheckboxState::Indeterminate;
        }
        self
    }

    /// Sets the label.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Puts the label before the indicator.
    pub fn with_label_position(mut self, position: CheckboxLabelPosition) -> Self {
        self.label_position = position;
        self
    }

    /// Prevents activation.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether the checkbox is disabled.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// Marks the checkbox as one that must be checked: its label carries
    /// Fluent's required marker, a `*` after the text, and its accessibility
    /// description says "Required".
    ///
    /// The marker is the label's, so a checkbox with no label draws none and
    /// only says it.
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    /// Whether the checkbox is marked as required.
    pub fn is_required(&self) -> bool {
        self.required
    }

    /// Sets the indicator's shape.
    pub fn with_shape(mut self, shape: CheckboxShape) -> Self {
        self.shape = shape;
        self
    }

    /// A round indicator: Fluent's `shape="circular"`.
    pub fn circular(self) -> Self {
        self.with_shape(CheckboxShape::Circular)
    }

    /// The indicator's shape.
    pub fn shape(&self) -> CheckboxShape {
        self.shape
    }

    /// Sets the label exposed to accessibility clients, for a checkbox whose
    /// visible label is not its name.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// The access key: Alt and the key focus the checkbox and change it from
    /// anywhere in the window, and it is underlined in the label while Alt
    /// is held. Which character to choose, and what comes first where several
    /// controls have it, is as for a Button's access key.
    pub fn access_key(mut self, key: impl Into<AccessKey>) -> Self {
        self.access_key = Some(key.into());
        self
    }

    /// Uses a caller-owned focus handle.
    pub fn track_focus(mut self, handle: &FocusHandle) -> Self {
        self.focus_handle = Some(handle.clone());
        self
    }

    /// Sets the focus traversal index.
    pub fn tab_index(mut self, tab_index: isize) -> Self {
        self.tab_index = tab_index;
        self
    }

    /// Sets whether Tab stops on the checkbox. A checkbox that is not a tab
    /// stop can still be focused by the pointer or through its handle.
    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.tab_stop = tab_stop;
        self
    }

    /// Sets the handler that receives the requested next state.
    ///
    /// The checkbox handles the click that changes it: a clickable row the
    /// checkbox sits in is not activated as well.
    pub fn on_change(
        mut self,
        handler: impl Fn(&CheckboxState, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl Sizable for Checkbox {
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = Some(size);
        self
    }
}

impl Styled for Checkbox {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// A checkbox's resolved presentation.
struct Resolved {
    edge: Pixels,
    glyph_edge: Pixels,
    radius: Pixels,
    stroke: Pixels,
    indicator_margin: Pixels,
    label_role: TextRole,
    label_padding_y: Pixels,
    label_padding_near: Pixels,
    label_padding_far: Pixels,
    rest: Indicator,
    hover: Indicator,
    pressed: Indicator,
}

impl Resolved {
    fn new(
        state: CheckboxState,
        size: FluentSize,
        disabled: bool,
        fill: Option<RowInk>,
        theme: &FluentTheme,
    ) -> Self {
        let (edge, glyph_edge) = match size {
            // Fluent's medium indicator is 16px with a 12px glyph; large is
            // 20px with a 16px glyph, for a form that needs a bigger target.
            FluentSize::Small | FluentSize::Medium => {
                (selection::INDICATOR_EDGE, selection::INDICATOR_GLYPH)
            }
            FluentSize::Large => (px(20.), px(16.)),
        };
        let [rest, hover, pressed] = selection::colors(state, disabled, fill, theme);
        // Small keeps the 16px box and its glyph. Tighter margins and a
        // caption label fit both inside a 24px row.
        let (indicator_margin, label_padding_far, label_role) = match size {
            FluentSize::Small => (
                theme.spacing.vertical.xs,
                theme.spacing.horizontal.xs,
                TextRole::Caption1,
            ),
            FluentSize::Medium | FluentSize::Large => (
                theme.spacing.vertical.s,
                theme.spacing.horizontal.s,
                TextRole::Body1,
            ),
        };
        let label_line_height = label_role.token(theme).line_height;
        Self {
            edge,
            glyph_edge,
            radius: theme.radius.small,
            stroke: theme.stroke.thin,
            // The indicator keeps a margin on every side, which makes the
            // control's height the indicator plus two margins and puts its
            // hit target and focus outline that far outside the visible box.
            indicator_margin,
            label_role,
            // The label's line is centred on the indicator's, whichever of
            // the two is taller.
            label_padding_y: indicator_margin + (edge - label_line_height) / 2.,
            label_padding_near: theme.spacing.horizontal.xs,
            label_padding_far,
            rest,
            hover,
            pressed,
        }
    }
}

impl RenderOnce for Checkbox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // Base would make this handle itself. It is resolved here, the same
        // way, because the focus outline below is a child element and has to
        // be told when the checkbox has keyboard focus.
        let focus_handle = self.focus_handle.clone().unwrap_or_else(|| {
            window
                .use_keyed_state(self.id.clone(), cx, |_, cx| cx.focus_handle())
                .read(cx)
                .clone()
        });
        let focus_visible = !self.disabled && is_focus_visible(&focus_handle, window);
        let row_key_focus =
            crate::row::register_row_key_focus(self.id.clone(), &focus_handle, window, cx);

        let theme = cx.fluent();
        let size = crate::size::resolve_control_size(self.size, cx);
        let mut style = Resolved::new(self.state, size, self.disabled, RowInk::current(), theme);
        let circular = self.shape == CheckboxShape::Circular;
        if circular {
            style.radius = theme.radius.circular;
        }
        let font_family = theme.font_family.clone();
        let font_features = theme.font_features.clone();
        let group = CHECKBOX_GROUP;
        let interactive = !self.disabled;
        let shortcut = self
            .access_key
            .and_then(|key| crate::access_key::shortcut(key, cx));
        let access_key = self.access_key.filter(|_| interactive);
        let access_target = self.access_key.map(|key| {
            if !interactive {
                return crate::access_key::claim(key).into_any_element();
            }
            // As a click does: a mixed checkbox becomes checked.
            let next = match self.state {
                CheckboxState::Checked => CheckboxState::Unchecked,
                CheckboxState::Unchecked | CheckboxState::Indeterminate => CheckboxState::Checked,
            };
            let change = crate::access_key::change(self.on_change.as_ref(), next);
            crate::access_key::target(key, &focus_handle, true, change).into_any_element()
        });
        // The indicator, its glyph and the label take the pointer's colours
        // from one answer.
        let hover = Hover::of(self.id.clone(), window);
        let hovered = interactive && hover.is_on();
        let look = if hovered { style.hover } else { style.rest };
        // Fluent rings the whole control, label included, because the label
        // is part of the hit target.
        let outline = focus_visible.then(|| focus_outline(theme, window));

        // Fluent draws the indicator's glyphs from the 12px and 16px designs,
        // which are heavier than a 20px glyph scaled down, and marks the mixed
        // state with a filled square.
        let large = matches!(size, FluentSize::Large);
        let glyph = match (self.state, large) {
            (CheckboxState::Unchecked, _) => None,
            // A circular checkbox's mixed state is a dot: the 20px design of
            // `CircleFilled`, drawn at the glyph's size.
            (CheckboxState::Indeterminate, _) if circular => Some(IconName::CircleFilled),
            (CheckboxState::Checked, false) => Some(IconName::Checkmark12Filled),
            (CheckboxState::Checked, true) => Some(IconName::Checkmark16Filled),
            (CheckboxState::Indeterminate, false) => Some(IconName::Square12Filled),
            (CheckboxState::Indeterminate, true) => Some(IconName::Square16Filled),
        };

        // Base's `CheckboxIndicator` layers its own state styles but is not an
        // `InteractiveElement`, so it cannot follow the control's pointer state
        // through a group — and in Fluent the indicator's fill, stroke and
        // glyph all change on hover and press. The indicator is therefore a
        // plain element whose colours this layer resolves per state. Worth
        // revisiting if Base grows group states on its parts.
        let indicator = div()
            .id(part::INDICATOR)
            .test_support()
            .m(style.indicator_margin)
            .size(style.edge)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .rounded(style.radius)
            .border(style.stroke)
            .border_color(look.border)
            .bg(look.background)
            .when(interactive, |this| {
                this.group_pressed(group, |pressed| {
                    pressed
                        .border_color(style.pressed.border)
                        .bg(style.pressed.background)
                })
            })
            .when_some(glyph, |this, glyph| {
                // A glyph is painted in its own colour rather than its
                // ancestor's, so it is given the pointer's, and follows a
                // press itself.
                this.child(
                    Icon::new(glyph)
                        .into_svg(style.glyph_edge, style.rest.glyph)
                        .when(hovered, |glyph| glyph.text_color(look.glyph))
                        .id("glyph")
                        .when(interactive, |glyph| {
                            glyph.group_pressed(group, |pressed| {
                                pressed.text_color(style.pressed.glyph)
                            })
                        }),
                )
            });

        // The label takes no colour of its own: Fluent moves the whole
        // control's text colour between states, and the root below carries it.
        let label_position = self.label_position;
        // The explicit name wins; without one the visible label is the name,
        // as it is for a native checkbox and its `<label>`.
        let accessibility_label = self.accessibility_label.or_else(|| self.label.clone());
        let required = self.required;
        let disabled = self.disabled;
        let label = self.label.map(|label| {
            let (start, end) = match label_position {
                CheckboxLabelPosition::After => (style.label_padding_near, style.label_padding_far),
                CheckboxLabelPosition::Before => {
                    (style.label_padding_far, style.label_padding_near)
                }
            };
            let text = Text::new(label.clone())
                .underline_key(access_key)
                .presentational(true)
                .with_role(style.label_role)
                .font_family(font_family.clone())
                .font_features(font_features.clone());
            // The label gives way when the checkbox is narrower than its
            // text, which then wraps under itself; the indicator does not.
            let padded = div()
                .min_w_0()
                .py(style.label_padding_y)
                .ps(start, cx)
                .pe(end, cx);
            if !required {
                return padded.child(text.with_id(part::LABEL));
            }
            padded.child(required_label(label, text, disabled, window, cx))
        });

        let (before, after) = match label_position {
            CheckboxLabelPosition::After => (None, label),
            CheckboxLabelPosition::Before => (label, None),
        };

        #[cfg(feature = "dialog")]
        let yields_enter = !self.disabled && self.on_change.is_none();
        let checkbox = gpui_kit::base::Checkbox::new(self.id)
            .state(self.state)
            .disabled(self.disabled)
            .tab_index(self.tab_index)
            .tab_stop(self.tab_stop)
            .track_focus(&focus_handle)
            .map(|el| crate::row::allow_row_keys(el, row_key_focus));
        #[cfg(feature = "dialog")]
        let checkbox = checkbox.when(yields_enter, |this| {
            this.on_key_down(crate::dialog::yield_default_action_for(
                focus_handle.clone(),
            ))
        });
        let checkbox = checkbox
            .group(CHECKBOX_GROUP)
            .relative()
            .flex_row_dir(cx)
            .items_start()
            .text_color(style.rest.label)
            .when(interactive, |this| this.cursor_pointer())
            .when(interactive, |this| {
                this.active(|pressed| pressed.text_color(style.pressed.label))
            })
            .when(self.disabled, |this| this.cursor_not_allowed())
            .when_some(accessibility_label, |this, label| {
                this.accessibility_label(label)
            })
            .when_some(shortcut, |this, shortcut| this.aria_keyshortcuts(shortcut))
            .when(self.required, |this| {
                this.aria_description(REQUIRED_DESCRIPTION)
            })
            .when_some(self.on_change, |this, handler| {
                this.on_change(move |state, _, window, cx| {
                    // The click is the checkbox's: a clickable ancestor does
                    // not also act on it.
                    cx.stop_propagation();
                    handler(&state, window, cx)
                })
            })
            .when_some(before, |this, label| this.child(label))
            .child(indicator)
            .when_some(after, |this, label| this.child(label))
            .when_some(outline, |this, outline| this.child(outline))
            .children(access_target)
            .refine_style(&self.style)
            // After the caller's style, which GPUI's hover style would win
            // over.
            .hover_on(hovered, |hovered| hovered.text_color(style.hover.label));
        hover.track(checkbox)
    }
}

/// A required checkbox's label: its text, which follows the checkbox's own
/// colour through every state, and the marker after it, which Fluent's Label
/// paints red, or grey while disabled.
///
/// [`Label`](crate::Label) draws the same marker, but in a colour of its own
/// for the text, where a checkbox's label takes the control's. The marker is
/// placed as Label places it: CSS sets it straight after the text, at the
/// text's own fractional width, while GPUI rounds each text element's width
/// up to a whole pixel (gpui-pre 0.3.16 `src/elements/text.rs:772`). So it
/// goes at the text's shaped width, and the label is as wide as the two
/// shaped widths and the gap, rounded up once.
fn required_label(
    label: SharedString,
    text: Text,
    disabled: bool,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let theme = cx.fluent();
    let role = text.role();
    let token = role.token(theme);
    let marker_color = crate::row::ink().unwrap_or(if disabled {
        theme.colors.neutral_foreground_disabled
    } else {
        theme.colors.palette_red_foreground_3
    });
    let font = Font {
        family: theme.font_family.clone(),
        features: theme.font_features.clone(),
        fallbacks: None,
        weight: token.weight,
        style: FontStyle::Normal,
    };
    let shaped = |content: &SharedString| -> Pixels {
        let run = TextRun {
            len: content.len(),
            font: font.clone(),
            color: marker_color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        window
            .text_system()
            .shape_line(content.clone(), token.size, &[run], None)
            .width
    };
    let marker = SharedString::new_static(REQUIRED_MARKER);
    // Fluent's Label: `paddingLeft: spacingHorizontalXS` on the marker.
    let gap = theme.spacing.horizontal.xs;
    let text_width = shaped(&label);
    let marker_width = shaped(&marker);
    div()
        .id(part::LABEL)
        .test_support()
        .relative()
        .flex_none()
        .w((text_width + gap + marker_width).ceil())
        .child(text)
        .child(
            div()
                .id(part::REQUIRED)
                .test_support()
                .absolute()
                .top_0()
                .inset_s(text_width, cx)
                // As wide as its glyph's text box, which the label's own
                // width would otherwise squeeze.
                .w(gap + marker_width.ceil())
                .ps(gap, cx)
                .child(
                    Text::new(marker)
                        .presentational(true)
                        .with_role(role)
                        .with_color(marker_color)
                        .font_family(theme.font_family.clone())
                        .font_features(theme.font_features.clone()),
                ),
        )
}
