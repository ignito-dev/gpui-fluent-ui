//! Label: the visible name of a control.
//!
//! A label is text and nothing else: no padding, no margin, no behaviour. The
//! space around it is its parent's (Field, Checkbox, Switch), and so is the
//! accessible name: a label is not in the accessibility tree, and its text is
//! passed to the control it names as that control's `accessibility_label`
//! (see `docs/accessibility.md`, "A relation to another element").

use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::{LogicalStyledExt as _, StyledExt as _, TestSupportExt as _};
use gpui_kit::{
    App, ElementId, Font, FontStyle, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, SharedString, StyleRefinement, Styled, TextRun, Window,
    div, prelude::FluentBuilder as _,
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
/// A label has no behaviour and is not in the accessibility tree, so it takes
/// no id. Give it one with [`with_id`](Self::with_id) where a test has to
/// find it.
#[derive(IntoElement)]
#[must_use]
pub struct Label {
    id: Option<ElementId>,
    text: SharedString,
    size: Option<FluentSize>,
    weight: LabelWeight,
    required: bool,
    disabled: bool,
    underline_key: Option<AccessKey>,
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

    /// Greys the label, its marker included, to match a disabled control.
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

        // With an id the label and its marker are observed for tests; without
        // one they are plain boxes, laid out the same.
        let identified = self.id.is_some();
        let style = self.style;
        let finish = move |label: gpui_kit::Div, id: Option<ElementId>| match id {
            Some(id) => label
                .refine_style(&style)
                .id(id)
                .test_support()
                .into_any_element(),
            None => label.refine_style(&style).into_any_element(),
        };
        let label = div()
            .relative()
            .flex_none()
            .child(text(self.text.clone(), color).underline_key(self.underline_key));
        if !self.required {
            return finish(label, self.id);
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
        finish(label, self.id)
    }
}
