//! Label: the visible name of a control.
//!
//! A label is text and nothing else: no padding and no margin, and no behaviour
//! unless it is given its control ([`Label::for_control`]), which a click then
//! focuses. The space around it is its parent's (Field, Checkbox, Switch), and
//! so is the accessible name: a label is not in the accessibility tree, and its
//! text is passed to the control it names as that control's
//! `accessibility_label` (see `docs/accessibility.md`, "A relation to another
//! element").

use std::sync::Arc;

use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::{LogicalStyledExt as _, StyledExt as _, TestSupportExt as _};
use gpui_kit::{
    App, ElementId, FocusHandle, Font, FontStyle, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, TextRun, Window, div, prelude::FluentBuilder as _,
};

use crate::access_key::AccessKey;
use crate::{FluentSize, Sizable, Text, TextRole};

/// The element ids of a label's parts, below the label's own id when it has
/// one ([`Label::with_id`]).
///
/// With `test-support` each part is observed under its id, so a UI test or
/// the reference suite can find the box the part was laid out at.
pub mod part {
    /// The required marker, `*`, after the text.
    pub const REQUIRED: &str = "required";
}

/// What Fluent marks a required label with.
const REQUIRED_MARKER: &str = "*";

/// How heavy a label's text is.
///
/// A large label is semibold whichever is asked for: Fluent sets its large
/// label at 600 and has no lighter one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LabelWeight {
    /// Fluent's regular weight. The default.
    #[default]
    Regular,
    /// Semibold, for a label that has to stand out from the text around it.
    Semibold,
}

/// A Fluent 2 label.
///
/// A label is not in the accessibility tree and takes no id. Give it one with
/// [`with_id`](Self::with_id) where a test has to find it. Tell it which
/// control it names with [`for_control`](Self::for_control), and a click on the
/// label focuses that control.
#[derive(IntoElement)]
#[must_use]
pub struct Label {
    id: Option<ElementId>,
    text: SharedString,
    size: Option<FluentSize>,
    weight: LabelWeight,
    required: bool,
    disabled: bool,
    /// What to underline for a control that has the access key itself.
    underline_key: Option<AccessKey>,
    access_key: Option<AccessKey>,
    control: Option<FocusHandle>,
    style: StyleRefinement,
}

impl Label {
    /// A regular, medium label that shows `text`.
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            id: None,
            text: text.into(),
            size: None,
            weight: LabelWeight::default(),
            required: false,
            disabled: false,
            underline_key: None,
            access_key: None,
            control: None,
            style: StyleRefinement::default(),
        }
    }

    /// Gives the label an id, under which a test finds its box and its
    /// [`part::REQUIRED`] marker.
    pub fn with_id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// The label's text, which is also the name of the control it labels.
    pub fn text(&self) -> &SharedString {
        &self.text
    }

    /// The size set on this component; `None` when it follows
    /// [`control_size`](crate::control_size).
    pub fn size(&self) -> Option<FluentSize> {
        self.size
    }

    /// Sets the weight. A large label is semibold whatever this says.
    pub fn with_weight(mut self, weight: LabelWeight) -> Self {
        self.weight = weight;
        self
    }

    /// The weight asked for.
    pub fn weight(&self) -> LabelWeight {
        self.weight
    }

    /// Marks the label as naming a control that must be filled in, with a
    /// `*` after the text.
    ///
    /// The marker is drawn only: a screen reader is not told by it. The
    /// control has to say it is required itself, as Field does.
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    /// Whether the label carries the required marker.
    pub fn is_required(&self) -> bool {
        self.required
    }

    /// Underlines `key` in the text while the window shows its access keys.
    #[cfg(any(feature = "switch", feature = "infolabel"))]
    pub(crate) fn underline_key(mut self, key: Option<AccessKey>) -> Self {
        self.underline_key = key;
        self
    }

    /// The control the label names: the focus handle the control tracks, as
    /// `state.focus_handle(cx)` of an `InputState` or what `track_focus` was
    /// given. A click on the label focuses the control and does nothing else to
    /// it: it opens no list and turns no switch.
    ///
    /// The name is still given to the control as its `accessibility_label`. A
    /// [`Field`](crate::Field) does all this for the control in it.
    pub fn for_control(mut self, control: &FocusHandle) -> Self {
        self.control = Some(control.clone());
        self
    }

    /// The access key: Alt and the key focus the control that
    /// [`for_control`](Self::for_control) names, as a click on the label does.
    /// Unlike a click, they select the text of a field of one line.
    /// The key is underlined in the text when a Button's is. Without
    /// `for_control` it does nothing and nothing is underlined.
    ///
    /// Use this for a control that shows no text of its own to underline, as a
    /// text field. Where the control has the same access key, the control
    /// answers it. See `Button::access_key` for how to choose a letter.
    pub fn access_key(mut self, key: impl Into<AccessKey>) -> Self {
        self.access_key = Some(key.into());
        self
    }

    /// Greys the label, its marker included, to match a disabled control. A
    /// disabled label does not focus its control.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether the label is greyed.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }
}

impl Sizable for Label {
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = Some(size);
        self
    }
}

impl Styled for Label {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Label {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.fluent();
        let size = crate::size::resolve_control_size(self.size, cx);
        let c = &theme.colors;
        let role = TextRole::for_control(size);
        let token = role.token(theme);
        let semibold = self.weight == LabelWeight::Semibold || size == FluentSize::Large;
        let weight = if semibold {
            theme.font_weight.semibold
        } else {
            token.weight
        };
        let (color, marker_color) = match self.disabled {
            true => (c.neutral_foreground_disabled, c.neutral_foreground_disabled),
            false => (c.neutral_foreground_1, c.palette_red_foreground_3),
        };
        let (color, marker_color) =
            crate::row::ink().map_or((color, marker_color), |ink| (ink, ink));
        let text = |content: SharedString, color: Hsla| {
            Text::new(content)
                .presentational(true)
                .with_role(role)
                .font_weight(weight)
                .with_color(color)
        };

        // Only a label that knows its control has a key and takes a click.
        let access_key = self.access_key.filter(|_| self.control.is_some());
        let control = self.control.filter(|_| !self.disabled);
        let target = access_key.map(|key| match &control {
            Some(control) => crate::access_key::label_target(key, control).into_any_element(),
            None => crate::access_key::claim(key).into_any_element(),
        });
        let underline_key = match control {
            Some(_) => self.underline_key.or(access_key),
            None => self.underline_key,
        };

        // With an id the label and its marker are observed for tests; without
        // one they are plain boxes, laid out the same.
        let identified = self.id.is_some();
        let id = self.id.or_else(|| {
            let control = ElementId::from(control.as_ref()?);
            Some(ElementId::NamedChild(Arc::new(control), "label".into()))
        });
        let style = self.style;
        let finish = move |label: gpui_kit::Div| {
            let label = label.children(target).refine_style(&style);
            let Some(id) = id else {
                return label.into_any_element();
            };
            let label = label.id(id).when_some(control, |this, control| {
                this.on_click(move |_, window, cx| {
                    if control.is_rendered(window) {
                        window.focus(&control, cx);
                        // What the label is in is not clicked.
                        cx.stop_propagation();
                    }
                })
            });
            match identified {
                true => label.test_support().into_any_element(),
                false => label.into_any_element(),
            }
        };
        let label = div()
            .relative()
            .flex_none()
            .child(text(self.text.clone(), color).underline_key(underline_key));
        if !self.required {
            return finish(label);
        }

        // CSS sets the marker straight after the text, at the text's own
        // fractional width. GPUI rounds each text element's width up to a
        // whole pixel (gpui-pre 0.3.16 `src/elements/text.rs:772`), so two
        // texts side by side would gain up to a pixel each, and the label
        // would be up to two pixels wider than the reference's. The marker
        // is placed at the label's shaped width instead, and the label is as
        // wide as the two shaped widths and the gap, rounded up once.
        let font = Font {
            family: theme.font_family.clone(),
            features: theme.font_features.clone(),
            fallbacks: None,
            weight,
            style: FontStyle::Normal,
        };
        let shaped = |content: &SharedString| -> Pixels {
            let run = TextRun {
                len: content.len(),
                font: font.clone(),
                color,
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
        let gap = theme.spacing.horizontal.xs;
        let text_width = shaped(&self.text);
        let marker_width = shaped(&marker);
        let width = (text_width + gap + marker_width).ceil();

        let marker = div()
            .absolute()
            .top_0()
            .inset_s(text_width, cx)
            // As wide as its glyph's text box, which the label's own
            // width would otherwise squeeze.
            .w(gap + marker_width.ceil())
            .ps(gap, cx)
            .child(text(marker, marker_color));
        let label = label.w(width).map(|this| match identified {
            true => this.child(marker.id(part::REQUIRED).test_support()),
            false => this.child(marker),
        });
        finish(label)
    }
}
