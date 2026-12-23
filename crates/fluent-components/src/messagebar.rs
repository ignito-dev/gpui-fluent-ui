//! MessageBar: a message about the state of the region it sits in, in the
//! colours of its intent, with an optional title, link, actions and dismiss
//! button.
//!
//! Fluent's is `<MessageBar>` around `<MessageBarBody>` (a
//! `<MessageBarTitle>`, the message and a `<Link>`, set as one run of text)
//! and `<MessageBarActions>` (the actions, and a `containerAction`, the
//! dismiss button). Base has no message bar; this one is built here from
//! Fluent's Button, Link and Icon.
//!
//! The body is one paragraph: the title, the message and the link wrap
//! together, as inline boxes do in a browser. GPUI lays out a paragraph of
//! one text element only, so the body is a single styled text with the title
//! in its heavier weight and the link's words kept clear, and the real
//! [`Link`] is laid over those words once the paragraph is laid out (see
//! `Placed` in the source).
//!
//! Its layout is Fluent's three: one line, a body that wraps over a row of
//! actions, and `Auto`, one line until the line overflows its bar, then
//! wrapped until the bar is again as wide as that line needed.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use web_time::{Duration, Instant};

use fluent_assets::IconName;
use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::base::{
    ElementExt as _, LayoutDirection, LogicalStyledExt as _, StyledExt as _, TestSupportExt as _,
};
use gpui_kit::{
    AnyElement, App, Bounds, ClickEvent, Element, ElementId, GlobalElementId, Hsla,
    InspectorElementId, InteractiveElement as _, IntoElement, LayoutId, ParentElement as _, Pixels,
    Point, RenderOnce, Role, SharedString, StatefulInteractiveElement as _, StyleRefinement,
    Styled, StyledText, TextStyle, Window, accesskit, canvas, div, point,
    prelude::FluentBuilder as _, px, transparent_black,
};
use smallvec::SmallVec;

use crate::paint::border_on;
use crate::raster::{ColorKey, RasterKey, f32_bits, paint_svg_keyed, svg_fill};
use crate::{Button, Icon, Link, Sizable as _};

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// The element ids of a message bar's parts, below the bar's own id.
///
/// With `test-support` each part is observed under its id, so a UI test can
/// find the box the part was laid out at.
pub mod part {
    /// The intent's glyph.
    pub const ICON: &str = "icon";
    /// The paragraph: the title, the message and the link.
    pub const BODY: &str = "body";
    /// The title's words on the body's first line, with the space after
    /// them.
    pub const TITLE: &str = "title";
    /// The link, where it was laid over the body.
    pub const LINK: &str = "link";
    /// The row of actions.
    pub const ACTIONS: &str = "actions";
    /// The dismiss button.
    pub const DISMISS: &str = "dismiss";
    /// The space under a wrapped body, which the reference names Fluent's
    /// `bottomReflowSpacer`.
    pub const SPACER: &str = "spacer";
}

/// What kind of message a bar carries: its colours, its glyph and how
/// urgently it is announced.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MessageBarIntent {
    /// Something to know. Announced politely.
    #[default]
    Info,
    /// Something that worked.
    Success,
    /// Something that may need attention.
    Warning,
    /// Something that failed.
    Error,
}

/// A message bar's corners.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MessageBarShape {
    /// Fluent's medium radius.
    #[default]
    Rounded,
    /// Square corners, for a bar that spans its region edge to edge.
    Square,
}

/// How a message bar lays its body and actions out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MessageBarLayout {
    /// One line until the line does not fit, then [`Multiline`]; one line
    /// again once the bar is as wide as the line needed.
    ///
    /// [`Multiline`]: MessageBarLayout::Multiline
    #[default]
    Auto,
    /// Everything on one line, which does not wrap.
    Singleline,
    /// The body wraps, and the actions are a row of their own under it.
    Multiline,
}

/// A Fluent 2 message bar.
///
/// The body is the message; the title, the link, the actions and the
/// dismiss button are optional. Actions are any elements, set as Fluent
/// sets them: give the bar small buttons, `Button::new(..).small()`.
///
/// ```ignore
/// MessageBar::new("save-failed", "Your changes could not be saved.")
///     .with_intent(MessageBarIntent::Error)
///     .title("Not saved")
///     .link(Link::new("why", "Why?").on_click(show_why))
///     .action(Button::new("retry").label("Try again").small().on_click(retry))
///     .on_dismiss(|_, _, cx| hide(cx))
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct MessageBar {
    id: ElementId,
    body: SharedString,
    intent: MessageBarIntent,
    shape: MessageBarShape,
    layout: MessageBarLayout,
    title: Option<SharedString>,
    link: Option<Link>,
    actions: SmallVec<[AnyElement; 2]>,
    on_dismiss: Option<ClickHandler>,
    dismiss_disabled: bool,
    dismiss_label: Option<SharedString>,
    accessibility_label: Option<SharedString>,
    style: StyleRefinement,
}

impl MessageBar {
    /// An info bar saying `body`, with no title, actions or dismiss button.
    pub fn new(id: impl Into<ElementId>, body: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            body: body.into(),
            intent: MessageBarIntent::default(),
            shape: MessageBarShape::default(),
            layout: MessageBarLayout::default(),
            title: None,
            link: None,
            actions: SmallVec::new(),
            on_dismiss: None,
            dismiss_disabled: false,
            dismiss_label: None,
            accessibility_label: None,
            style: StyleRefinement::default(),
        }
    }

    /// The message.
    pub fn body(&self) -> &SharedString {
        &self.body
    }

    /// Sets what kind of message the bar carries: its colours, its glyph
    /// and how urgently it is announced.
    pub fn with_intent(mut self, intent: MessageBarIntent) -> Self {
        self.intent = intent;
        self
    }

    /// What kind of message the bar carries.
    pub fn intent(&self) -> MessageBarIntent {
        self.intent
    }

    /// Sets the bar's corners.
    pub fn with_shape(mut self, shape: MessageBarShape) -> Self {
        self.shape = shape;
        self
    }

    /// The bar's corners.
    pub fn shape(&self) -> MessageBarShape {
        self.shape
    }

    /// Sets how the body and the actions are laid out.
    pub fn with_layout(mut self, layout: MessageBarLayout) -> Self {
        self.layout = layout;
        self
    }

    /// How the body and the actions are laid out, as it was asked for:
    /// [`MessageBarLayout::Auto`] is not resolved here.
    pub fn layout(&self) -> MessageBarLayout {
        self.layout
    }

    /// A few words before the body, in a heavier weight, naming the
    /// condition.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// The title, if the bar has one.
    pub fn title_text(&self) -> Option<&SharedString> {
        self.title.as_ref()
    }

    /// A link after the body, part of its sentence: it is underlined at
    /// rest, as an inline link is. It does not break across lines.
    pub fn link(mut self, link: Link) -> Self {
        self.link = Some(link.inline(true));
        self
    }

    /// Adds an action. Fluent's are small buttons.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }

    /// Shows the dismiss button, which runs `handler`. The bar does not hide
    /// itself: the caller stops rendering it.
    pub fn on_dismiss(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_dismiss = Some(Rc::new(handler));
        self
    }

    /// Whether the bar has a dismiss button.
    pub fn is_dismissible(&self) -> bool {
        self.on_dismiss.is_some()
    }

    /// Disables the dismiss button.
    pub fn dismiss_disabled(mut self, disabled: bool) -> Self {
        self.dismiss_disabled = disabled;
        self
    }

    /// Overrides the application translation of "Dismiss" for assistive technology.
    pub fn dismiss_label(mut self, label: impl Into<SharedString>) -> Self {
        self.dismiss_label = Some(label.into());
        self
    }

    /// Names the bar for assistive technology. Without one, the title is
    /// its name, or the body when there is no title.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }
}

impl Styled for MessageBar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// A bar's colours in one intent.
struct Colors {
    fill: Hsla,
    stroke: Hsla,
    glyph: Hsla,
}

impl Colors {
    fn new(intent: MessageBarIntent, theme: &FluentTheme) -> Self {
        let c = &theme.colors;
        match intent {
            MessageBarIntent::Info => Self {
                fill: c.neutral_background_3,
                stroke: c.neutral_stroke_1,
                glyph: c.neutral_foreground_3,
            },
            MessageBarIntent::Success => Self {
                fill: c.status_success_background_1,
                stroke: c.status_success_border_1,
                glyph: c.status_success_foreground_1,
            },
            MessageBarIntent::Warning => Self {
                fill: c.status_warning_background_1,
                stroke: c.status_warning_border_1,
                glyph: c.status_warning_foreground_3,
            },
            MessageBarIntent::Error => Self {
                fill: c.status_danger_background_1,
                stroke: c.status_danger_border_1,
                glyph: c.status_danger_foreground_1,
            },
        }
    }
}

/// The filled glyph of a status: Fluent's `InfoFilled`,
/// `CheckmarkCircleFilled`, `WarningFilled` and `DiamondDismissFilled`.
///
/// These are not among the bundled icons, so they are painted from their
/// paths (`@fluentui/react-icons` 2.0, on a 20px grid), rasterised at the
/// window's scale; see `raster.rs`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StatusGlyph {
    Info,
    Success,
    Warning,
    Error,
}

impl StatusGlyph {
    fn path(self) -> &'static str {
        match self {
            Self::Info => {
                "M18 10a8 8 0 1 0-16 0 8 8 0 0 0 16 0M9.5 8.91a.5.5 0 0 1 1 0v4.69a.5.5 0 0 1-1 \
                 0V8.9m-.25-2.16a.75.75 0 1 1 1.5 0 .75.75 0 0 1-1.5 0"
            }
            Self::Success => {
                "M10 2a8 8 0 1 1 0 16 8 8 0 0 1 0-16m3.36 5.65a.5.5 0 0 0-.64-.06l-.07.06L9 11.3 \
                 7.35 9.65l-.07-.06a.5.5 0 0 0-.7.7l.07.07 2 2 .07.06c.17.11.4.11.56 0l.07-.06 \
                 4-4 .07-.08a.5.5 0 0 0-.06-.63"
            }
            Self::Warning => {
                "M7.37 3.56a3 3 0 0 1 5.26 0l5.5 10A3 3 0 0 1 15.5 18h-11a3 3 0 0 1-2.63-4.44zM10 \
                 12.75a.75.75 0 1 0 0 1.5.75.75 0 0 0 0-1.5m0-6.25a.5.5 0 0 0-.5.5v4a.5.5 0 0 0 1 \
                 0V7a.5.5 0 0 0-.5-.5"
            }
            Self::Error => {
                "M7.88 1.88a3 3 0 0 1 4.24 0l6 6a3 3 0 0 1 0 4.24l-6 6a3 3 0 0 1-4.24 0l-6-6a3 3 0 \
                 0 1 0-4.24zM13.1 6.9a.5.5 0 0 0-.7 0L10 9.3 7.6 6.9a.5.5 0 0 0-.7.7L9.3 10l-2.4 \
                 2.4a.5.5 0 0 0 .7.7l2.4-2.4 2.4 2.4a.5.5 0 0 0 .7-.7L10.7 10l2.4-2.4a.5.5 0 0 0 \
                 0-.7"
            }
        }
    }
}

impl From<MessageBarIntent> for StatusGlyph {
    fn from(intent: MessageBarIntent) -> Self {
        match intent {
            MessageBarIntent::Info => Self::Info,
            MessageBarIntent::Success => Self::Success,
            MessageBarIntent::Warning => Self::Warning,
            MessageBarIntent::Error => Self::Error,
        }
    }
}

/// `glyph`, `size` square, in `color`, with its corner at the corner of the
/// element's box.
pub(crate) fn status_glyph(glyph: StatusGlyph, size: Pixels, color: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, cx| {
            let scale = window.scale_factor();
            let origin = window.pixel_snap_point(bounds.origin);
            let side = (f32::from(size) * scale).round();
            let path = glyph.path();
            let key = RasterKey::StaticPath {
                path,
                flip: false,
                view_box: f32_bits(20.),
                edge: f32_bits(side),
                color: ColorKey::from_hsla(color),
            };
            paint_svg_keyed(
                key,
                (f32::from(origin.x) * scale).round(),
                (f32::from(origin.y) * scale).round(),
                side,
                side,
                scale,
                |_| {
                    Some(format!(
                        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{side}\" height=\"{side}\" \
                         viewBox=\"0 0 20 20\"><path d=\"{path}\" {}/></svg>",
                        svg_fill(color)
                    ))
                },
                window,
                cx,
            );
        },
    )
    .flex_none()
    .size(size)
}

/// Lays its child out at the corner of its parent's padding box, then moves
/// it, before it is painted, to the point in the window `place` gives.
///
/// That point is where a run of the body's text was set, which is known only
/// once the body has been laid out: in the same frame, after the layout and
/// before anything is painted. The child must be absolutely positioned and
/// come after the text in its parent.
struct Placed {
    child: AnyElement,
    place: Box<dyn Fn() -> Option<Point<Pixels>>>,
}

impl Element for Placed {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let offset = (self.place)().map_or_else(Point::default, |at| at - bounds.origin);
        window.with_element_offset(offset, |window| {
            self.child.prepaint(window, cx);
        });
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
        self.child.paint(window, cx);
    }
}

/// What an `Auto` bar remembers between frames: whether it is wrapped, and
/// how wide it has to be to go back to one line.
#[derive(Default)]
struct Reflow {
    wrapped: bool,
    /// The bar's width at which its one line fitted, found when it
    /// overflowed.
    one_line_width: Pixels,
    /// The farthest right any part reached in this frame, in the window.
    reach: Pixels,
    /// The farthest left any part reached in this frame, in the window (for RTL).
    reach_left: Option<Pixels>,
}

type SharedReflow = Rc<RefCell<Reflow>>;

/// How much less than a part's reach overflows the bar: what is left of
/// rounding the text's width to the pixel.
const OVERFLOW_SLACK: f32 = 0.5;

/// Records how far right a part of a one-line bar reaches.
fn reach_of<E: gpui_kit::ParentElement + IntoElement>(
    element: E,
    reflow: Option<SharedReflow>,
) -> E {
    match reflow {
        Some(reflow) => element.on_prepaint(move |bounds, _, _| {
            let mut reflow = reflow.borrow_mut();
            reflow.reach = reflow.reach.max(bounds.right());
            reflow.reach_left = Some(
                reflow
                    .reach_left
                    .map_or(bounds.left(), |prev| prev.min(bounds.left())),
            );
        }),
        None => element,
    }
}

impl RenderOnce for MessageBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let name = self
            .accessibility_label
            .clone()
            .or_else(|| self.title.clone())
            .unwrap_or_else(|| self.body.clone());
        // A status is announced when the screen reader is next idle, an
        // alert at once: Fluent's `polite` for info and its `assertive` for
        // the rest, which it gives success too.
        let (role, live) = match self.intent {
            MessageBarIntent::Info => (Role::Status, accesskit::Live::Polite),
            _ => (Role::Alert, accesskit::Live::Assertive),
        };
        let announcement = crate::live_status::announcement(
            ElementId::from((self.id.clone(), ANNOUNCEMENT)),
            live,
            announced_text(&name, Some(&self.body)),
            window,
            cx,
        );
        let rtl = LayoutDirection::global(cx).is_rtl();
        let reflow: Option<SharedReflow> = (self.layout == MessageBarLayout::Auto).then(|| {
            window
                .use_keyed_state(
                    ElementId::from((self.id.clone(), "fluent-messagebar-reflow")),
                    cx,
                    |_, _| SharedReflow::default(),
                )
                .read(cx)
                .clone()
        });
        let theme = cx.fluent();
        let colors = Colors::new(self.intent, theme);
        let body_type = theme.typography.body_1;
        let strong_type = theme.typography.body_1_strong;
        let foreground = theme.colors.neutral_foreground_1;
        let wrapped = match self.layout {
            MessageBarLayout::Singleline => false,
            MessageBarLayout::Multiline => true,
            MessageBarLayout::Auto => reflow.as_ref().is_some_and(|r| r.borrow().wrapped),
        };
        // Only a one-line `Auto` bar measures how far its parts reach.
        let measuring = reflow.clone().filter(|_| !wrapped);

        // The paragraph: the title and the space after it, the body, and
        // the link's words, kept clear for the link laid over them.
        let mut text_style = TextStyle {
            color: foreground,
            font_family: theme.font_family.clone(),
            font_features: theme.font_features.clone(),
            font_size: body_type.size.into(),
            line_height: body_type.line_height.into(),
            font_weight: body_type.weight,
            ..window.text_style()
        };
        if !wrapped {
            text_style.white_space = gpui_kit::WhiteSpace::Nowrap;
        }
        let strong = TextStyle {
            font_weight: strong_type.weight,
            ..text_style.clone()
        };
        let clear = TextStyle {
            color: transparent_black(),
            ..text_style.clone()
        };
        let mut paragraph = String::new();
        let mut runs = Vec::new();
        let title = self.title.as_ref().map(|title| {
            // Fluent's title is its words and a space after them, its
            // `::after`: two runs of text, shaped apart.
            let words = format!("{title} ");
            let shape = |text: &str| {
                window
                    .text_system()
                    .shape_line(
                        SharedString::from(text.to_string()),
                        body_type.size,
                        &[strong.to_run(text.len())],
                        None,
                    )
                    .width
            };
            // Rounded up to the pixel, as GPUI lays out a text element's
            // width; layout would otherwise round it to the nearest.
            let width = (shape(title) + shape(" ")).ceil();
            paragraph.push_str(&words);
            runs.push(strong.to_run(words.len()));
            width
        });
        paragraph.push_str(&self.body);
        runs.push(text_style.to_run(self.body.len()));
        let link_start = self.link.as_ref().map(|link| {
            paragraph.push(' ');
            runs.push(text_style.to_run(1));
            let start = paragraph.len();
            paragraph.push_str(link.text());
            runs.push(clear.to_run(link.text().len()));
            (start, link.text().chars().next().map_or(0, char::len_utf8))
        });
        let text = StyledText::new(paragraph).with_runs(runs);
        let text_layout = text.layout().clone();

        let link = self.link.map(|link| {
            let (start, first_char) = link_start.unwrap_or_default();
            let layout = text_layout.clone();
            Placed {
                child: div()
                    .absolute()
                    .top_0()
                    .left_0()
                    // The paragraph keeps one run of words clear for it.
                    .whitespace_nowrap()
                    .child(link)
                    .id(part::LINK)
                    .test_support()
                    .into_any_element(),
                // The link starts where its words do. A browser breaks a line
                // before them when they do not fit; the text system reports
                // the index the line broke at as the end of the line before,
                // so the line is read from the link's first character.
                place: Box::new(move || {
                    let at = layout.position_for_index(start)?;
                    let after = layout.position_for_index(start + first_char)?;
                    Some(if after.y > at.y {
                        point(layout.bounds().origin.x, after.y)
                    } else {
                        at
                    })
                }),
            }
        });

        let body = div()
            .id(part::BODY)
            .relative()
            .flex_1()
            .when(wrapped, |this| this.min_w_0())
            // Fluent's `paddingRight: spacingHorizontalM`.
            .pe(theme.spacing.horizontal.m, cx)
            .when(rtl, |this| this.text_right())
            .child(text)
            .when_some(title, |this, width| {
                this.child(
                    div()
                        .absolute()
                        .top_0()
                        .inset_s(px(0.), cx)
                        .w(width)
                        .h(body_type.line_height)
                        .id(part::TITLE)
                        .test_support(),
                )
            })
            .children(link);
        let body = reach_of(body, measuring.clone()).test_support();

        let icon = div()
            .flex_none()
            // Fluent's `marginRight: spacingHorizontalS`.
            .me(theme.spacing.horizontal.s, cx)
            .child(status_glyph(
                self.intent.into(),
                theme.font_size.base_500,
                colors.glyph,
            ))
            .id(part::ICON)
            .test_support();

        let dismiss = self.on_dismiss.map(|handler| {
            let button = Button::new(part::DISMISS)
                .icon(Icon::new(IconName::Dismiss))
                .transparent()
                .small()
                .disabled(self.dismiss_disabled)
                .accessibility_label(self.dismiss_label.clone().unwrap_or_else(|| {
                    crate::TextOverrides::current(cx).label(crate::BuiltinText::Dismiss, "Dismiss")
                }))
                .on_click(move |event, window, cx| handler(event, window, cx));
            // Fluent's `containerAction` has `paddingRight: spacingHorizontalM`.
            reach_of(
                div()
                    .flex_none()
                    .pe(theme.spacing.horizontal.m, cx)
                    .child(button),
                measuring.clone(),
            )
        });

        let has_actions = !self.actions.is_empty();
        let actions = has_actions.then(|| {
            let row = div()
                .flex_row_dir(cx)
                .flex_none()
                .items_center()
                // Fluent's `columnGap` and `paddingRight`, both
                // `spacingHorizontalM`.
                .gap(theme.spacing.horizontal.m)
                .pe(theme.spacing.horizontal.m, cx)
                .when(wrapped, |this| {
                    this.justify_flex_end()
                        .mt(theme.spacing.vertical.m_nudge)
                        .mb(theme.spacing.vertical.s)
                })
                .children(self.actions)
                .id(part::ACTIONS);
            reach_of(row, measuring.clone()).test_support()
        });

        let radius = match self.shape {
            MessageBarShape::Rounded => theme.radius.medium,
            MessageBarShape::Square => theme.radius.none,
        };

        let root = div()
            .id(self.id)
            .role(role)
            .aria_label(name)
            .when(self.title.is_some(), |this| {
                this.aria_description(self.body.clone())
            })
            .relative()
            // Fluent's `paddingLeft: spacingHorizontalM`.
            .ps(theme.spacing.horizontal.m, cx)
            .border(theme.stroke.thin)
            .border_color(border_on(colors.fill, colors.stroke))
            .rounded(radius)
            .bg(colors.fill)
            .text_color(foreground)
            .font_family(theme.font_family.clone())
            .font_features(theme.font_features.clone())
            .text_size(body_type.size)
            .line_height(body_type.line_height)
            .font_weight(body_type.weight);

        let root = if wrapped {
            // The icon, the body and the dismiss button along the top, from
            // Fluent's `paddingTop: spacingVerticalMNudge`; the actions under
            // them, at the end; and the space under the body when there are
            // none.
            let spacer = div().w_full().h_0().id(part::SPACER);
            root.flex()
                .flex_col()
                .child(
                    div()
                        .flex_row_dir(cx)
                        .items_start()
                        .pt(theme.spacing.vertical.m_nudge)
                        .child(icon)
                        .child(body)
                        .children(dismiss),
                )
                .child(div().relative().flex().flex_col().map(|this| {
                    match actions {
                        Some(actions) => this
                            .child(spacer.absolute().top_0().left_0().test_support())
                            .child(actions),
                        None => this.child(spacer.mb(theme.spacing.vertical.s).test_support()),
                    }
                }))
        } else {
            root.flex_row_dir(cx)
                .items_center()
                // Fluent's `minHeight: 36px`, which has no token.
                .min_h(px(SINGLE_LINE_HEIGHT))
                .whitespace_nowrap()
                .child(icon)
                .child(body)
                .children(actions)
                .children(dismiss)
        };

        // An `Auto` bar sees, once its parts are laid out, whether its one
        // line overflowed it, or whether it is wide enough again for one
        // line, and if so is laid out the other way in the next frame.
        root.when_some(reflow, |this, reflow| {
            this.on_prepaint(move |bounds, window, _| {
                let mut reflow = reflow.borrow_mut();
                let reach = std::mem::take(&mut reflow.reach);
                let reach_left = reflow.reach_left.take();
                let width = bounds.size.width;
                let flip = if reflow.wrapped {
                    width >= reflow.one_line_width
                } else {
                    let over = if rtl {
                        bounds.left() - reach_left.unwrap_or(bounds.left())
                    } else {
                        reach - bounds.right()
                    };
                    let overflows = over > px(OVERFLOW_SLACK);
                    if overflows {
                        reflow.one_line_width = width + over;
                    }
                    overflows
                };
                if flip {
                    reflow.wrapped = !reflow.wrapped;
                    window.request_animation_frame();
                }
            })
        })
        .child(announcement)
        .refine_style(&self.style)
        .test_support()
    }
}

/// The node a bar or a toast is announced from.
pub(crate) const ANNOUNCEMENT: &str = "fluent-announcement";

/// What is announced for a message: its name, then its body where the name
/// does not say it already.
pub(crate) fn announced_text(name: &SharedString, body: Option<&SharedString>) -> SharedString {
    match body.filter(|body| !name.contains(body.as_ref())) {
        Some(body) => format!("{name} {body}").into(),
        None => name.clone(),
    }
}

/// Fluent's `minHeight` of a one-line bar, which has no token.
const SINGLE_LINE_HEIGHT: f32 = 36.;

/// How the bars of a [`MessageBarGroup`] come and go: Fluent's `animate`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MessageBarGroupAnimation {
    /// A bar that leaves fades out; one that arrives is simply there.
    #[default]
    ExitOnly,
    /// A bar that arrives also fades in and slides down from its own
    /// height above.
    Both,
}

/// One bar of a group: how to build it, and when it arrived and started to
/// leave.
struct GroupedBar {
    key: SharedString,
    generation: u64,
    build: BarBuilder,
    entered_at: Option<Instant>,
    leaving_at: Option<Instant>,
    /// The bar's height when last laid out, for its slide in.
    height: Rc<Cell<Option<Pixels>>>,
}

type BarBuilder = Rc<dyn Fn(&mut Window, &mut App) -> MessageBar>;

/// What a message bar group shows: its bars in order, those leaving
/// included until they have faded.
///
/// Fluent's `MessageBarGroup` animates the bars its children come and go
/// as. Here the group's state is an entity, as a toaster's is: keep one,
/// [`push`](Self::push) a bar under a key and [`dismiss`](Self::dismiss) it
/// by that key, and render it with a [`MessageBarGroup`]. A bar is built
/// again each time the group is drawn, so what it says can follow the
/// application's state.
///
/// ```ignore
/// let bars = cx.new(|cx| MessageBarGroupState::new(cx));
/// bars.update(cx, |bars, cx| {
///     let group = cx.entity();
///     bars.push(
///         "offline",
///         move |_, _| {
///             let group = group.clone();
///             MessageBar::new("offline", "You are offline.")
///                 .with_intent(MessageBarIntent::Warning)
///                 .on_dismiss(move |_, _, cx| {
///                     group.update(cx, |bars, cx| bars.dismiss("offline", cx))
///                 })
///         },
///         cx,
///     )
/// });
/// ```
pub struct MessageBarGroupState {
    bars: Vec<GroupedBar>,
    animation: MessageBarGroupAnimation,
    next_generation: u64,
}

impl MessageBarGroupState {
    /// A group showing nothing, whose bars fade out as they leave.
    pub fn new(_: &mut gpui_kit::Context<Self>) -> Self {
        Self {
            bars: Vec::new(),
            animation: MessageBarGroupAnimation::default(),
            next_generation: 0,
        }
    }

    /// How bars come and go.
    pub fn with_animation(mut self, animation: MessageBarGroupAnimation) -> Self {
        self.animation = animation;
        self
    }

    /// How bars come and go.
    pub fn animation(&self) -> MessageBarGroupAnimation {
        self.animation
    }

    /// The group with a bar already in it, at the end, with no motion: the
    /// bars a group starts with, as Fluent's group shows its first children.
    pub fn with_bar(
        mut self,
        key: impl Into<SharedString>,
        build: impl Fn(&mut Window, &mut App) -> MessageBar + 'static,
    ) -> Self {
        self.place(self.bars.len(), key.into(), Rc::new(build), None);
        self
    }

    /// Adds a bar at the end of the group. Under
    /// [`MessageBarGroupAnimation::Both`] it fades and slides in. A bar
    /// already there under `key` is built from `build` from now on, where
    /// it is, with no motion.
    pub fn push(
        &mut self,
        key: impl Into<SharedString>,
        build: impl Fn(&mut Window, &mut App) -> MessageBar + 'static,
        cx: &mut gpui_kit::Context<Self>,
    ) {
        self.insert(self.bars.len(), key, build, cx);
    }

    /// Adds a bar at `index` among the bars shown, the leaving ones
    /// counted, or at the end past them. Otherwise as [`push`](Self::push).
    pub fn insert(
        &mut self,
        index: usize,
        key: impl Into<SharedString>,
        build: impl Fn(&mut Window, &mut App) -> MessageBar + 'static,
        cx: &mut gpui_kit::Context<Self>,
    ) {
        let entered_at = (self.animation == MessageBarGroupAnimation::Both && !cx.reduce_motion())
            .then(|| cx.background_executor().now());
        self.place(index, key.into(), Rc::new(build), entered_at);
        cx.notify();
    }

    fn place(
        &mut self,
        index: usize,
        key: SharedString,
        build: BarBuilder,
        entered_at: Option<Instant>,
    ) {
        if let Some(bar) = self
            .bars
            .iter_mut()
            .find(|bar| bar.key == key && bar.leaving_at.is_none())
        {
            bar.build = build;
            return;
        }
        // A bar still fading out under the same key gives its place up now.
        self.bars.retain(|bar| bar.key != key);
        let index = index.min(self.bars.len());
        let generation = self.next_generation;
        self.next_generation += 1;
        self.bars.insert(
            index,
            GroupedBar {
                key,
                generation,
                build,
                entered_at,
                leaving_at: None,
                height: Rc::default(),
            },
        );
    }

    /// Takes the bar under `key` out of the group: it fades out, and is gone
    /// once it has, or at once under reduced motion.
    pub fn dismiss(&mut self, key: &str, cx: &mut gpui_kit::Context<Self>) {
        let now = cx.background_executor().now();
        let mut leaving = false;
        for bar in &mut self.bars {
            if bar.key.as_ref() == key && bar.leaving_at.is_none() {
                bar.leaving_at = Some(now);
                leaving = true;
            }
        }
        if leaving {
            self.leave(cx);
        }
    }

    /// Takes every bar out of the group, as [`dismiss`](Self::dismiss)
    /// does.
    pub fn dismiss_all(&mut self, cx: &mut gpui_kit::Context<Self>) {
        let now = cx.background_executor().now();
        for bar in &mut self.bars {
            bar.leaving_at.get_or_insert(now);
        }
        self.leave(cx);
    }

    /// Removes the bars that have faded, and comes back for the others when
    /// they will have.
    fn leave(&mut self, cx: &mut gpui_kit::Context<Self>) {
        let exit = if cx.reduce_motion() {
            Duration::ZERO
        } else {
            cx.fluent().duration.gentle
        };
        let now = cx.background_executor().now();
        self.bars.retain(|bar| {
            bar.leaving_at
                .is_none_or(|at| now.saturating_duration_since(at) < exit)
        });
        let next = self
            .bars
            .iter()
            .filter_map(|bar| bar.leaving_at)
            .map(|at| (at + exit).saturating_duration_since(now))
            .min();
        if let Some(wait) = next {
            cx.spawn(async move |this: gpui_kit::WeakEntity<Self>, cx| {
                cx.background_executor().timer(wait).await;
                this.update(cx, |this, cx| this.leave(cx)).ok();
            })
            .detach();
        }
        cx.notify();
    }

    /// The keys of the bars in the group, in order, without those leaving.
    pub fn keys(&self) -> Vec<SharedString> {
        self.bars
            .iter()
            .filter(|bar| bar.leaving_at.is_none())
            .map(|bar| bar.key.clone())
            .collect()
    }

    /// Whether the group has no bar, leaving ones aside.
    pub fn is_empty(&self) -> bool {
        self.bars.iter().all(|bar| bar.leaving_at.is_some())
    }
}

/// Bars stacked in a column, which fade out as they leave and, if the
/// group's state says so, fade and slide in as they arrive: Fluent's
/// `MessageBarGroup`.
///
/// The group draws a [`MessageBarGroupState`], which holds the bars. It
/// adds no space or surface of its own: each bar keeps its own look, the
/// whole width of the group, one under the next.
#[derive(IntoElement)]
#[must_use]
pub struct MessageBarGroup {
    state: gpui_kit::Entity<MessageBarGroupState>,
    style: StyleRefinement,
}

impl MessageBarGroup {
    /// A group that draws `state`.
    pub fn new(state: &gpui_kit::Entity<MessageBarGroupState>) -> Self {
        Self {
            state: state.clone(),
            style: StyleRefinement::default(),
        }
    }
}

impl Styled for MessageBarGroup {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// How far a grouped bar is through its arrival or its leaving: its opacity,
/// and how far up its own height it is, from 0 in place to 1 a whole height
/// above. Fluent's motion is linear, over `durationGentle`.
fn grouped_presence(
    entered_at: Option<Instant>,
    leaving_at: Option<Instant>,
    now: Instant,
    duration: Duration,
) -> (f32, f32, bool) {
    let progress = |at: Instant| {
        let length = duration.as_secs_f32();
        if length == 0. {
            return 1.;
        }
        (now.saturating_duration_since(at).as_secs_f32() / length).clamp(0., 1.)
    };
    match (leaving_at, entered_at) {
        (Some(at), _) => {
            let done = progress(at);
            (1. - done, 0., done < 1.)
        }
        (None, Some(at)) => {
            let done = progress(at);
            (done, 1. - done, done < 1.)
        }
        (None, None) => (1., 0., false),
    }
}

impl RenderOnce for MessageBarGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = ElementId::View(self.state.entity_id());
        let reduce_motion = cx.reduce_motion();
        let duration = cx.fluent().duration.gentle;
        let now = cx.background_executor().now();
        let bars: Vec<_> = self
            .state
            .read(cx)
            .bars
            .iter()
            .map(|bar| {
                (
                    bar.key.clone(),
                    bar.generation,
                    bar.build.clone(),
                    bar.entered_at.filter(|_| !reduce_motion),
                    bar.leaving_at,
                    bar.height.clone(),
                )
            })
            .collect();
        let mut animating = false;
        let children: Vec<_> = bars
            .into_iter()
            .map(|(key, generation, build, entered_at, leaving_at, height)| {
                let (opacity, above, moving) =
                    grouped_presence(entered_at, leaving_at, now, duration);
                animating |= moving;
                // Until the bar has been laid out once its height is not
                // known; it is then still wholly transparent.
                let offset = height.get().map_or(px(0.), |height| height * -above);
                let bar = build(window, cx);
                div()
                    .id(ElementId::NamedInteger(key, generation))
                    .relative()
                    .flex()
                    .flex_col()
                    .when(moving, |this| this.opacity(opacity).top(offset))
                    .on_prepaint(move |bounds, _, _| height.set(Some(bounds.size.height)))
                    .child(bar)
            })
            .collect();
        if animating {
            window.request_animation_frame();
        }
        div()
            .id(id)
            .flex()
            .flex_col()
            .children(children)
            .refine_style(&self.style)
    }
}
