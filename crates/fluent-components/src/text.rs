//! Text: a run of text set in a step of Fluent 2's type ramp.

use std::{
    cell::Cell,
    panic::Location,
    rc::{Rc, Weak},
};

use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use fluent_tokens::TextStyleToken;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::{
    AnyElement, App, Bounds, Div, Element, ElementId, FontWeight, GlobalElementId, Hsla,
    InspectorElementId, InteractiveElement as _, IntoElement, LayoutId, ParentElement, Pixels,
    RenderOnce, Role, SharedString, Stateful, StatefulInteractiveElement as _, StyleRefinement,
    Styled, TextAlign, Window, div, prelude::FluentBuilder as _,
};
use smallvec::SmallVec;

use crate::FluentSize;
use crate::access_key::AccessKey;

/// A step on Fluent 2's named type ramp.
///
/// The ramp is not a size scale: each step is a role with its own size, line
/// height and weight, and the three "strong" and "stronger" variants are the
/// same size at a heavier weight. Choose the role, never the number.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TextRole {
    /// 10/14 regular. The smallest step; legally-required small print.
    Caption2,
    /// 10/14 semibold.
    Caption2Strong,
    /// 12/16 regular. Secondary metadata, and the label of a small control.
    Caption1,
    /// 12/16 semibold.
    Caption1Strong,
    /// 12/16 bold.
    Caption1Stronger,
    /// 14/20 regular. Fluent's body text and the default.
    #[default]
    Body1,
    /// 14/20 semibold.
    Body1Strong,
    /// 14/20 bold.
    Body1Stronger,
    /// 16/22 regular. Body text in a large control.
    Body2,
    /// 16/22 semibold.
    Subtitle2,
    /// 16/22 bold.
    Subtitle2Stronger,
    /// 20/28 semibold. A dialog title.
    Subtitle1,
    /// 24/32 semibold.
    Title3,
    /// 28/36 semibold.
    Title2,
    /// 32/40 semibold.
    Title1,
    /// 40/52 semibold.
    LargeTitle,
    /// 68/92 semibold.
    Display,
}

impl TextRole {
    /// The size, line height and weight this role resolves to.
    pub fn token(self, theme: &FluentTheme) -> TextStyleToken {
        let ramp = &theme.typography;
        match self {
            Self::Caption2 => ramp.caption_2,
            Self::Caption2Strong => ramp.caption_2_strong,
            Self::Caption1 => ramp.caption_1,
            Self::Caption1Strong => ramp.caption_1_strong,
            Self::Caption1Stronger => ramp.caption_1_stronger,
            Self::Body1 => ramp.body_1,
            Self::Body1Strong => ramp.body_1_strong,
            Self::Body1Stronger => ramp.body_1_stronger,
            Self::Body2 => ramp.body_2,
            Self::Subtitle2 => ramp.subtitle_2,
            Self::Subtitle2Stronger => ramp.subtitle_2_stronger,
            Self::Subtitle1 => ramp.subtitle_1,
            Self::Title3 => ramp.title_3,
            Self::Title2 => ramp.title_2,
            Self::Title1 => ramp.title_1,
            Self::LargeTitle => ramp.large_title,
            Self::Display => ramp.display,
        }
    }

    /// The body role a control of `size` labels itself with.
    pub fn for_control(size: FluentSize) -> Self {
        match size {
            FluentSize::Small => Self::Caption1,
            FluentSize::Medium => Self::Body1,
            FluentSize::Large => Self::Body2,
        }
    }
}

/// Which foreground role text is painted in.
///
/// Fluent's neutral foregrounds are a hierarchy, not a palette: the tone says
/// how prominent the text is, and the active appearance decides what that
/// means in colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TextTone {
    /// The colour the surrounding element already set. The default, so text
    /// composed inside a control follows that control's states without being
    /// told about them.
    #[default]
    Inherit,
    /// Primary text.
    Primary,
    /// Supporting text next to primary text.
    Secondary,
    /// The least prominent readable text, such as a hint.
    Tertiary,
    /// Text in a disabled control.
    Disabled,
    /// Text on a brand-coloured surface.
    OnBrand,
    /// An error message.
    Danger,
}

impl TextTone {
    /// The colour this tone resolves to.
    ///
    /// [`TextTone::Inherit`] has no colour of its own; it resolves to the
    /// primary foreground for a caller that needs a value anyway.
    pub fn color(self, theme: &FluentTheme) -> Hsla {
        let c = &theme.colors;
        match self {
            // Resolved only when something asks for an explicit colour.
            Self::Inherit | Self::Primary => c.neutral_foreground_1,
            Self::Secondary => c.neutral_foreground_2,
            Self::Tertiary => c.neutral_foreground_3,
            Self::Disabled => c.neutral_foreground_disabled,
            Self::OnBrand => c.neutral_foreground_on_brand,
            Self::Danger => c.status_danger_foreground_1,
        }
    }
}

/// A step of Fluent 2's font size scale, with the line height that goes with
/// it.
///
/// A [`TextRole`] is the usual way to size text, and brings a weight with it.
/// This is for text at a size of the scale in a weight the ramp has no role
/// for: 20px regular, which no role is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TextSize {
    /// 10/14.
    Size100,
    /// 12/16.
    Size200,
    /// 14/20. The size of body text.
    Size300,
    /// 16/22.
    Size400,
    /// 20/28.
    Size500,
    /// 24/32.
    Size600,
    /// 28/36.
    Size700,
    /// 32/40.
    Size800,
    /// 40/52.
    Size900,
    /// 68/92.
    Size1000,
}

impl TextSize {
    /// Every step, smallest first.
    pub const ALL: &'static [Self] = &[
        Self::Size100,
        Self::Size200,
        Self::Size300,
        Self::Size400,
        Self::Size500,
        Self::Size600,
        Self::Size700,
        Self::Size800,
        Self::Size900,
        Self::Size1000,
    ];

    /// The font size this step resolves to.
    pub fn font_size(self, theme: &FluentTheme) -> Pixels {
        let sizes = &theme.font_size;
        match self {
            Self::Size100 => sizes.base_100,
            Self::Size200 => sizes.base_200,
            Self::Size300 => sizes.base_300,
            Self::Size400 => sizes.base_400,
            Self::Size500 => sizes.base_500,
            Self::Size600 => sizes.base_600,
            Self::Size700 => sizes.hero_700,
            Self::Size800 => sizes.hero_800,
            Self::Size900 => sizes.hero_900,
            Self::Size1000 => sizes.hero_1000,
        }
    }

    /// The line height Fluent pairs with this step.
    pub fn line_height(self, theme: &FluentTheme) -> Pixels {
        let heights = &theme.line_height;
        match self {
            Self::Size100 => heights.base_100,
            Self::Size200 => heights.base_200,
            Self::Size300 => heights.base_300,
            Self::Size400 => heights.base_400,
            Self::Size500 => heights.base_500,
            Self::Size600 => heights.base_600,
            Self::Size700 => heights.hero_700,
            Self::Size800 => heights.hero_800,
            Self::Size900 => heights.hero_900,
            Self::Size1000 => heights.hero_1000,
        }
    }
}

/// One of the four weights Fluent 2 sets text in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TextWeight {
    /// 400.
    #[default]
    Regular,
    /// 500. A font family without this weight draws it as Regular.
    Medium,
    /// 600.
    Semibold,
    /// 700.
    Bold,
}

impl TextWeight {
    /// Every weight, lightest first.
    pub const ALL: &'static [Self] = &[Self::Regular, Self::Medium, Self::Semibold, Self::Bold];

    /// The font weight this resolves to.
    ///
    /// The theme has already narrowed each of its weights to a face its font
    /// family has, so with a family that has no Medium this is Regular.
    pub fn font_weight(self, theme: &FluentTheme) -> FontWeight {
        let weights = &theme.font_weight;
        match self {
            Self::Regular => weights.regular,
            Self::Medium => weights.medium,
            Self::Semibold => weights.semibold,
            Self::Bold => weights.bold,
        }
    }
}

/// How the lines of a text are set in a box wider than they are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TextAlignment {
    /// Against the edge reading starts from. The default.
    #[default]
    Start,
    /// Each line in the middle of the box.
    Center,
    /// Against the edge reading ends at.
    End,
    /// Every line but the last spread to the full width of the box.
    ///
    /// GPUI's text layout does not justify: its `TextAlign` is left, centre
    /// or right. Until it does, justified text is set as
    /// [`TextAlignment::Start`].
    Justify,
}

/// Text in one of Fluent 2's type roles.
///
/// Applies the role's size, line height and weight together, which is the
/// point of the ramp: a heavier weight at the wrong line height is not a
/// Fluent type style.
///
/// The box is as tall as its lines: a line of body text is 20px, whatever
/// the glyphs in it reach. Text wraps in a box narrower than it.
///
/// Fluent UI React's other `Text` properties are GPUI's own text styles,
/// which `Text` takes like any element: `italic()`, `underline()`,
/// `line_through()`, and `truncate()`, which keeps the text on one line and
/// ends it with an ellipsis where its box does.
///
/// # Accessibility
///
/// A text made from a string is content, and a screen reader can read it: it
/// is a `Role::Label` node whose value is the string, or a `Role::Heading`
/// named by the string after [`Text::with_heading_level`]. Nothing has to be done for
/// that. A node needs an id, and a text given none takes one from where
/// [`Text::new`] was called and, where that line makes several texts under
/// one parent (a loop over rows that have no id of their own), from its
/// place among them. Give such texts an id each with [`Text::with_id`], or
/// their parents one, when rows can come and go: a place is not an identity,
/// and the texts after a row that left would each become another node.
///
/// Three texts make no node:
///
/// - one that says what a control beside it already says as its name. Call
///   [`Text::presentational`], as every label this library draws inside a
///   control does: a button's, a checkbox's, a tab's, an option's;
/// - one drawn inside such a control, whatever it was built with;
/// - one with no string of its own ([`Text::empty`]), or a blank one. Texts
///   inside it speak for themselves.
#[derive(IntoElement)]
#[must_use]
pub struct Text {
    id: Option<ElementId>,
    call_site: &'static Location<'static>,
    content: Option<SharedString>,
    presentational: bool,
    heading: Option<usize>,
    role: TextRole,
    size: Option<TextSize>,
    weight: Option<TextWeight>,
    alignment: Option<TextAlignment>,
    wrap: bool,
    tone: TextTone,
    color: Option<Hsla>,
    underline_key: Option<AccessKey>,
    standalone_underline: bool,
    style: StyleRefinement,
    children: SmallVec<[AnyElement; 1]>,
}

impl Text {
    /// Body text.
    ///
    /// The text is read by a screen reader, and is known to it by where this
    /// was called unless it is given an id: see the type's notes on
    /// accessibility.
    #[track_caller]
    pub fn new(text: impl Into<SharedString>) -> Self {
        let text: SharedString = text.into();
        Self {
            id: None,
            call_site: Location::caller(),
            content: Some(text.clone()),
            presentational: false,
            heading: None,
            role: TextRole::default(),
            size: None,
            weight: None,
            alignment: None,
            wrap: true,
            tone: TextTone::default(),
            color: None,
            underline_key: None,
            standalone_underline: false,
            style: StyleRefinement::default(),
            children: SmallVec::from_iter([text.into_any_element()]),
        }
    }

    /// An empty container in a type role, for composed inline content.
    ///
    /// It has no string, so it makes no node in the accessibility tree; a
    /// text put inside it makes its own.
    #[track_caller]
    pub fn empty() -> Self {
        Self {
            id: None,
            call_site: Location::caller(),
            content: None,
            presentational: false,
            heading: None,
            role: TextRole::default(),
            size: None,
            weight: None,
            alignment: None,
            wrap: true,
            tone: TextTone::default(),
            color: None,
            underline_key: None,
            standalone_underline: false,
            style: StyleRefinement::default(),
            children: SmallVec::new(),
        }
    }

    /// Gives the text's box an element identity.
    ///
    /// An identified text box is one a UI test can find and measure: with
    /// `test-support` it is observed under this id, and without it the id
    /// costs nothing. It is also the identity of the text's node in the
    /// accessibility tree, in place of the one taken from where the text was
    /// made, so it must be the only element with this id under its parent.
    pub fn with_id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// Underlines `key` in the text while the window shows its access keys.
    pub(crate) fn underline_key(mut self, key: Option<AccessKey>) -> Self {
        self.underline_key = key;
        self
    }

    /// Underlines `key` in the text while the surface it is drawn in shows its
    /// access keys: while Alt is held on the page, in a `Dialog`, `Drawer`,
    /// `Popover` or [`AccessKeySurface`](crate::AccessKeySurface) that the
    /// keyboard opened or Alt was pressed in, and whenever
    /// [`change_always_show_access_keys`](crate::change_always_show_access_keys)
    /// is on.
    ///
    /// This only draws the underline: the text is not a target, takes no
    /// focus, answers no key and announces no shortcut. Give `access_key` to
    /// the control whose content the text is part of, such as a `Button` with
    /// child elements in place of `Button::label`. Does nothing on macOS or on
    /// [`Text::empty`].
    pub fn access_key(mut self, key: impl Into<AccessKey>) -> Self {
        self.underline_key = Some(key.into());
        self.standalone_underline = true;
        self
    }

    /// Sets whether the text is kept out of the accessibility tree. It is
    /// not, unless this is turned on.
    ///
    /// Turn it on for a text that repeats what assistive technology is
    /// already told: the visible label of a control that carries the same
    /// words as its name, or a caption beside a picture named the same. Read
    /// as content too, the words would be announced twice.
    pub fn presentational(mut self, presentational: bool) -> Self {
        self.presentational = presentational;
        self
    }

    /// Whether the text is kept out of the accessibility tree.
    pub fn is_presentational(&self) -> bool {
        self.presentational
    }

    /// Makes the text a heading of `level`, 1 for the heading of the page and
    /// up to 6 below it, as Fluent UI React's `as="h1"` does. A level outside
    /// that range is taken as the nearest inside it.
    ///
    /// A heading is a `Role::Heading` node named by its text. The level is
    /// what a screen reader's heading navigation goes by, and says nothing
    /// of how the text is drawn: that is its type role.
    pub fn with_heading_level(mut self, level: usize) -> Self {
        self.heading = Some(level.clamp(1, 6));
        self
    }

    /// The heading level, if the text is a heading.
    pub fn heading_level(&self) -> Option<usize> {
        self.heading
    }

    /// Sets the type role.
    pub fn with_role(mut self, role: TextRole) -> Self {
        self.role = role;
        self
    }

    /// The type role.
    pub fn role(&self) -> TextRole {
        self.role
    }

    /// Sets the font size and its line height from the size scale, keeping
    /// the role's weight.
    ///
    /// Prefer a role. This is for a size and weight the ramp does not pair:
    /// with the default role, body text's regular weight at any size.
    pub fn with_font_size(mut self, size: TextSize) -> Self {
        self.size = Some(size);
        self
    }

    /// The step of the size scale that overrides the role's size, if one was
    /// set.
    pub fn font_size(&self) -> Option<TextSize> {
        self.size
    }

    /// Sets the weight, overriding the role's.
    pub fn with_weight(mut self, weight: TextWeight) -> Self {
        self.weight = Some(weight);
        self
    }

    /// The weight that overrides the role's, if one was set.
    pub fn weight(&self) -> Option<TextWeight> {
        self.weight
    }

    /// Sets how the lines are aligned in the text's box.
    ///
    /// When unset, the text inherits centred alignment from an enclosing
    /// container in both layout directions and otherwise aligns to the
    /// reading start. Setting `Start` explicitly overrides an inherited
    /// alignment in both LTR and RTL.
    pub fn with_alignment(mut self, alignment: TextAlignment) -> Self {
        self.alignment = Some(alignment);
        self
    }

    /// How the lines are aligned in the text's box.
    pub fn alignment(&self) -> TextAlignment {
        self.alignment.unwrap_or_default()
    }

    /// Sets whether a text too long for its box continues on another line.
    /// It does unless this is turned off.
    ///
    /// Turned off, the text stays on one line and is cut at the edge of its
    /// box, as Fluent UI React's `wrap={false}` is. `truncate()` does the
    /// same and ends the line with an ellipsis. Prefer it under a
    /// right-to-left layout direction: left-to-right text aligned to the right
    /// is cut at its beginning without it.
    pub fn wrap(mut self, wrap: bool) -> Self {
        self.wrap = wrap;
        self
    }

    /// Whether a text too long for its box continues on another line.
    pub fn is_wrapped(&self) -> bool {
        self.wrap
    }

    /// Sets how prominent the text is.
    pub fn with_tone(mut self, tone: TextTone) -> Self {
        self.tone = tone;
        self
    }

    /// Supporting text next to primary text.
    pub fn secondary(self) -> Self {
        self.with_tone(TextTone::Secondary)
    }

    /// The least prominent readable text, such as a hint.
    pub fn tertiary(self) -> Self {
        self.with_tone(TextTone::Tertiary)
    }

    /// An error message.
    pub fn danger(self) -> Self {
        self.with_tone(TextTone::Danger)
    }

    /// Paints the text in an exact colour, overriding the tone.
    ///
    /// Prefer a tone: a colour set here does not follow the appearance.
    pub fn with_color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
}

impl Styled for Text {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for Text {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Text {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        use gpui_kit::base::{LayoutDirection, LogicalStyledExt as _, StyledExt as _};

        if let Some(content) = &self.content
            && let Some(key) = self.underline_key
            && let Some(plain) = self.children.first_mut()
        {
            if let Some(at) = crate::access_key::shown(content, Some(key), window, cx) {
                let thickness = cx.fluent().stroke.thin;
                *plain = crate::access_key::underlined(content.clone(), at, thickness)
                    .into_any_element();
            }
            if self.standalone_underline && crate::access_key::position(content, key).is_some() {
                let inner = std::mem::replace(plain, gpui_kit::Empty.into_any_element());
                *plain = UnderlineHint(inner).into_any_element();
            }
        }

        let rtl = LayoutDirection::global(cx).is_rtl();
        let theme = cx.fluent();
        let token = self.role.token(theme);
        let (size, line_height) = match self.size {
            Some(size) => (size.font_size(theme), size.line_height(theme)),
            None => (token.size, token.line_height),
        };
        let weight = self
            .weight
            .map_or(token.weight, |weight| weight.font_weight(theme));
        let color = self.color.or_else(|| {
            if self.tone != TextTone::Inherit
                && let Some(ink) = crate::row::ink()
            {
                return Some(ink);
            }
            // In high contrast a hovered or selected row writes on the
            // highlight, where the quieter neutral foregrounds vanish: the
            // tones follow the row's colour instead.
            let inherits = theme.appearance.is_high_contrast()
                && matches!(self.tone, TextTone::Secondary | TextTone::Tertiary);
            (self.tone != TextTone::Inherit && !inherits).then(|| self.tone.color(theme))
        });
        let text = div()
            .text_size(size)
            .line_height(line_height)
            .font_weight(weight)
            // An unset alignment inherits centred alignment from an enclosing
            // container in both directions, and defaults to the reading start
            // otherwise. An explicit `with_alignment` always overrides it.
            .map(|this| match self.alignment {
                None => this.when(
                    rtl && window.text_style().text_align == TextAlign::Left,
                    |this| this.text_right(),
                ),
                Some(TextAlignment::Start | TextAlignment::Justify) => this.text_start(cx),
                Some(TextAlignment::Center) => this.text_center(),
                Some(TextAlignment::End) => this.text_end(cx),
            })
            .when(!self.wrap, |this| {
                this.whitespace_nowrap().overflow_hidden()
            })
            .when_some(color, |this, color| this.text_color(color))
            .children(self.children)
            .refine_style(&self.style);
        // What the text tells assistive technology, if anything.
        let spoken = self
            .content
            .filter(|content| {
                !self.presentational && !is_named_content() && !content.trim().is_empty()
            })
            .map(|content| (content, self.heading));
        match (self.id, spoken) {
            (Some(id), Some((content, heading))) => announce(text.id(id), content, heading)
                .test_support()
                .into_any_element(),
            (Some(id), None) => text.id(id).test_support().into_any_element(),
            (None, Some((content, heading))) => CallSiteText {
                call_site: self.call_site,
                text: Some((text, content, heading)),
            }
            .into_any_element(),
            (None, None) => text.into_any_element(),
        }
    }
}

/// The node a text is: a heading named by its words, or a label whose value
/// they are, which is where AccessKit reads a label's text from
/// (`accesskit_consumer` 0.39.3 `src/node.rs:756`).
fn announce(text: Stateful<Div>, content: SharedString, heading: Option<usize>) -> Stateful<Div> {
    match heading {
        // AccessKit's level counts from 0 (`accesskit` 0.25.2
        // `src/lib.rs:2292-2298`).
        Some(level) => text
            .role(Role::Heading)
            .aria_label(content)
            .aria_level(level - 1),
        None => text.role(Role::Label).aria_value(content),
    }
}

/// Marks a painted text element as able to show an access-key underline so
/// pressing Alt redraws the window even when no control registered a target.
struct UnderlineHint(AnyElement);

impl Element for UnderlineHint {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        (self.0.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.0.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        _: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        crate::access_key::mark_underline(window, cx);
        self.0.paint(window, cx);
    }
}

/// Body text, for composing inline.
#[track_caller]
pub fn text(content: impl Into<SharedString>) -> Text {
    Text::new(content)
}

thread_local! {
    /// How many controls that are named already the element being drawn is
    /// inside.
    static NAMED_CONTENT: Cell<usize> = const { Cell::new(0) };
}

/// Whether what is being drawn is inside a control that is named already.
fn is_named_content() -> bool {
    NAMED_CONTENT.get() > 0
}

/// Counts one more named control around what is drawn while it lives.
struct NamedContentScope;

impl NamedContentScope {
    fn enter() -> Self {
        NAMED_CONTENT.set(NAMED_CONTENT.get() + 1);
        Self
    }
}

impl Drop for NamedContentScope {
    fn drop(&mut self) {
        NAMED_CONTENT.set(NAMED_CONTENT.get().saturating_sub(1));
    }
}

/// Draws `content` as the inside of a control that is named already: no
/// [`Text`] in it makes a node of its own.
///
/// A control's children are part of it, not things beside it. ARIA says so
/// for a button, a checkbox, a radio, a switch, a tab, an option and a
/// checkable menu item ("children presentational"); AccessKit keeps a
/// labelled control's text children in the tree all the same, where a screen
/// reader meets the same words a second time. So a control this library
/// names puts what it is given to draw through here.
pub(crate) fn named_content(content: impl IntoElement) -> NamedContent {
    NamedContent(content.into_any_element())
}

/// See [`named_content`].
pub(crate) struct NamedContent(AnyElement);

// A `Text` is turned into elements when it is laid out, by the element that
// holds it, so the scope is open while the content is laid out. It is open
// for the other two phases as well, for content that lays out more of itself
// then: a list that builds its rows in prepaint.
impl Element for NamedContent {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let _scope = NamedContentScope::enter();
        (self.0.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let _scope = NamedContentScope::enter();
        self.0.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        _: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let _scope = NamedContentScope::enter();
        self.0.paint(window, cx);
    }
}

/// A text that was given no id, under the one it takes from where it was
/// made.
///
/// GPUI knows a node by its element's id path, and two nodes with one path
/// are a panic in a debug build and a node lost in a release build
/// (`gpui-pre` 0.3.16 `src/window/a11y.rs:412-423`). Where `Text::new` was
/// called is an id that needs nothing of the caller and is the same every
/// frame, but one line makes many texts when it is in a loop. So the call
/// site is only this element's id, and the text itself is a child with its
/// place among the texts this call site has made under this parent in the
/// frame being drawn: `text#0` for the only one, which is the usual case.
struct CallSiteText {
    call_site: &'static Location<'static>,
    /// The text's box, its words and its heading level, until it is laid
    /// out.
    text: Option<(Div, SharedString, Option<usize>)>,
}

/// The places taken, in the frame being drawn, among the texts of one call
/// site under one parent. Kept as that parent path's element state.
///
/// A place is held by the element that took it and is free again when that
/// element is dropped, which GPUI does to every element of a frame when the
/// frame is done. So each frame hands the places out again from 0 in the
/// order the texts are laid out, and nothing counts on from one frame to
/// the next.
#[derive(Default)]
struct Places(Vec<Weak<()>>);

impl Places {
    /// The first free place, and what holds it.
    fn take(&mut self) -> (usize, Rc<()>) {
        let hold = Rc::new(());
        let taken = Rc::downgrade(&hold);
        let place = match self.0.iter().position(|place| place.strong_count() == 0) {
            Some(free) => {
                self.0[free] = taken;
                free
            }
            None => {
                self.0.push(taken);
                self.0.len() - 1
            }
        };
        (place, hold)
    }
}

impl Element for CallSiteText {
    /// The text, and its hold on its place.
    type RequestLayoutState = (AnyElement, Rc<()>);
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(ElementId::CodeLocation(*self.call_site))
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let id = id.expect("an element with an id is laid out with its path");
        let (place, hold) = window.with_element_state(id, |places: Option<Places>, _| {
            let mut places = places.unwrap_or_default();
            (places.take(), places)
        });
        let (text, content, heading) = self.text.take().expect("an element is laid out once");
        let mut text = announce(
            text.id(ElementId::NamedInteger(
                SharedString::new_static("text"),
                place as u64,
            )),
            content,
            heading,
        )
        .into_any_element();
        // The text's box is this element's: it adds none of its own.
        (text.request_layout(window, cx), (text, hold))
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (text, _): &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        text.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (text, _): &mut Self::RequestLayoutState,
        _: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        text.paint(window, cx);
    }
}
