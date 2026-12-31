//! Toast and Toaster: a short message about something that has happened,
//! shown over a corner of the window, that goes away by itself.
//!
//! A [`Toast`] is the message: a title, and optionally the intent's glyph or
//! other media before it, a body with a subtitle and elements of its own,
//! footer links and a dismiss link at the end of the title, in one of
//! Fluent's two appearances. It renders on its own, and it is what an
//! application dispatches.
//!
//! A [`ToasterState`] holds what is showing. Its lifecycle is Base's
//! `ToastManager`: the order, the enter and exit phases and the timeout,
//! which counts only once a toast has entered and stops while the toaster
//! is paused. On top of it this module keeps Fluent's behaviour: toasts past
//! the limit wait in a queue by priority, a toast dispatched with the id of
//! one already there is ignored, a pointer over a toast or the keyboard focus
//! inside one pauses every timer, and Delete, Escape and the arrows act on
//! the focused toast.
//!
//! A [`Toaster`] draws the state in whatever positioned box it is put in,
//! at each of Fluent's six placements, with Fluent's offsets: newest nearest
//! the edge. Once one is rendered in a window, [`dispatch_toast`] reaches it
//! from anywhere that has the window.
//!
//! Base's `ToastStack` lays toasts over each other and spreads them only
//! while hovered, as Sonner does, and Base's `Toast` element is always an
//! alert; Fluent's toasts are a plain column, announced politely unless
//! urgent. Neither is used.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use web_time::{Duration, Instant};

use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::base::animation::cubic_bezier;
use gpui_kit::base::{
    ElementExt as _, LayoutDirection, LogicalStyledExt as _, StyledExt as _, TestSupportExt as _,
    ToastManager, ToastMotion, ToastOptions, ToastTransitionStatus,
};
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, ElementId, Entity, FocusHandle, Global, Hsla,
    InteractiveElement as _, IntoElement, KeyBinding, ParentElement as _, Pixels, RenderOnce, Role,
    SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, Task, WeakEntity,
    Window, WindowId, accesskit, actions, div, prelude::FluentBuilder as _, px,
};

use crate::focus::{focus_outline, is_focus_visible};
use crate::link::LinkBackgroundAppearance;
use crate::messagebar::{ANNOUNCEMENT, StatusGlyph, announced_text, status_glyph};
use crate::{Link, Text, TextRole};

actions!(
    fluent_toast,
    [
        /// Dismisses the focused toast.
        DismissToast,
        /// Dismisses every toast of the toaster.
        DismissAllToasts,
        /// Moves the focus to the toast below.
        FocusNextToast,
        /// Moves the focus to the toast above.
        FocusPreviousToast,
    ]
);

/// The key context of a toast in a toaster.
const KEY_CONTEXT: &str = "FluentToast";

/// The toasts at one placement, a list to a screen reader as in Fluent.
const STACK: &str = "toasts";

pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("delete", DismissToast, Some(KEY_CONTEXT)),
        KeyBinding::new("escape", DismissAllToasts, Some(KEY_CONTEXT)),
        KeyBinding::new("down", FocusNextToast, Some(KEY_CONTEXT)),
        KeyBinding::new("up", FocusPreviousToast, Some(KEY_CONTEXT)),
    ]);
}

/// The element ids of a toast's parts, below the toast's own id.
///
/// With `test-support` each part is observed under its id, so a UI test can
/// find the box the part was laid out at.
pub mod part {
    /// The title's `media` and the space after it: the intent's glyph, or
    /// what [`Toast::media`](super::Toast::media) builds.
    pub const ICON: &str = "icon";
    /// The title.
    pub const TITLE: &str = "title";
    /// The column at the end of the title that holds the dismiss link.
    pub const TITLE_ACTION: &str = "title-action";
    /// The box of the dismiss link, which is Fluent's title `action`.
    pub const DISMISS: &str = "dismiss";
    /// The body.
    pub const BODY: &str = "body";
    /// The line under the body.
    pub const SUBTITLE: &str = "subtitle";
    /// The row of links.
    pub const FOOTER: &str = "footer";
    /// The toast itself, when it has no id of its own, and a toast inside
    /// its container in a toaster.
    pub const SURFACE: &str = "toast";

    /// The element id of the container a [`Toaster`](super::Toaster) draws
    /// the toast `id` in: what takes the focus and the pointer.
    pub fn container(id: &super::ToastId) -> gpui_kit::ElementId {
        gpui_kit::ElementId::from(id.0.clone())
    }
}

use part::SURFACE;

/// How wide a toast is: Fluent's toaster sets every toast in a 292px
/// column, which has no token.
pub const TOAST_WIDTH: Pixels = px(292.);

/// How far a toaster keeps its toasts from the sides of its box, and from
/// the top or bottom: Fluent's default `offset`, which has no token.
const HORIZONTAL_OFFSET: Pixels = px(20.);
const VERTICAL_OFFSET: Pixels = px(16.);

/// How long a toast stays when neither it nor its toaster says otherwise:
/// Fluent's default `timeout`.
const DEFAULT_TIMEOUT: Duration = Duration::from_millis(3000);

/// Fluent's space between the links of a toast's footer, which has no
/// token.
const FOOTER_GAP: Pixels = px(14.);

/// The reach of a toast's middle column: wider than any toast, so the column
/// takes all the room the media and the action leave.
const STRETCH: Pixels = px(10_000.);

/// How often a toaster with something timed looks at the clock.
const TICK: Duration = Duration::from_millis(50);

/// What a toast is about: the glyph before its title, and how urgently it
/// is announced.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ToastIntent {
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

/// A toast's colours.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ToastAppearance {
    /// The page's own surface.
    #[default]
    Default,
    /// The opposite of the page: dark on a light theme.
    Inverted,
}

/// Where in its toaster a toast appears: a corner or the middle of an edge.
/// Fluent UI React calls these a toast's `position`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ToastPlacement {
    /// The top, at the start of the line.
    TopStart,
    /// The top, centred.
    Top,
    /// The top, at the end of the line.
    TopEnd,
    /// The bottom, at the start of the line.
    BottomStart,
    /// The bottom, centred.
    Bottom,
    /// The bottom, at the end of the line. Fluent's default.
    #[default]
    BottomEnd,
}

impl ToastPlacement {
    /// Every placement, in the order Fluent lists them.
    pub const ALL: [ToastPlacement; 6] = [
        ToastPlacement::TopStart,
        ToastPlacement::Top,
        ToastPlacement::TopEnd,
        ToastPlacement::BottomStart,
        ToastPlacement::Bottom,
        ToastPlacement::BottomEnd,
    ];

    fn is_top(self) -> bool {
        matches!(self, Self::TopStart | Self::Top | Self::TopEnd)
    }
}

/// How urgently a toast is announced.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ToastPoliteness {
    /// When the screen reader is next idle.
    Polite,
    /// At once.
    Assertive,
}

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type DismissHandler = Rc<dyn Fn(&mut Window, &mut App)>;
/// Builds an element of a toast each time the toast is drawn: a toast is
/// cloned into its toaster and drawn there again every frame, so it holds
/// how to make its elements rather than the elements.
type ElementBuilder = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

/// A link in a toast's footer.
#[derive(Clone)]
struct FooterLink {
    label: SharedString,
    on_click: ClickHandler,
}

/// A Fluent 2 toast.
///
/// Render it where it is wanted, or dispatch it to a toaster with
/// [`ToasterState::dispatch`] or [`dispatch_toast`].
///
/// ```ignore
/// dispatch_toast(
///     Toast::new("Report saved")
///         .with_intent(ToastIntent::Success)
///         .body("Everyone on the project can see it.")
///         .link("Open", |_, window, cx| open_report(window, cx))
///         .dismissible(true),
///     window,
///     cx,
/// );
/// ```
#[derive(Clone, IntoElement)]
#[must_use]
pub struct Toast {
    id: Option<ToastId>,
    title: SharedString,
    body: Option<SharedString>,
    body_children: Vec<ElementBuilder>,
    subtitle: Option<SharedString>,
    intent: Option<ToastIntent>,
    media: Option<ElementBuilder>,
    appearance: ToastAppearance,
    links: Vec<FooterLink>,
    dismissible: bool,
    dismiss_disabled: bool,
    dismiss_text: Option<SharedString>,
    dismiss_label: Option<SharedString>,
    on_dismiss: Option<ClickHandler>,
    timeout: Option<Option<Duration>>,
    placement: Option<ToastPlacement>,
    politeness: Option<ToastPoliteness>,
    priority: i32,
    style: StyleRefinement,
    /// Set by a toaster: dismisses the toast there.
    dismiss_in_toaster: Option<DismissHandler>,
}

impl Toast {
    /// A toast with a title and nothing else: no glyph, no dismiss link.
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            id: None,
            title: title.into(),
            body: None,
            body_children: Vec::new(),
            subtitle: None,
            intent: None,
            media: None,
            appearance: ToastAppearance::default(),
            links: Vec::new(),
            dismissible: false,
            dismiss_disabled: false,
            dismiss_text: None,
            dismiss_label: None,
            on_dismiss: None,
            timeout: None,
            placement: None,
            politeness: None,
            priority: 0,
            style: StyleRefinement::default(),
            dismiss_in_toaster: None,
        }
    }

    /// Names the toast. A toaster ignores a toast dispatched with the id of
    /// one it is already showing or holding, and the id is what dismisses
    /// or updates it. Without one, the toaster gives it one. Rendered on its
    /// own, the toast's element is found under it.
    pub fn with_id(mut self, id: impl Into<ToastId>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// The id the toast was given, if it was given one.
    pub fn id(&self) -> Option<&ToastId> {
        self.id.as_ref()
    }

    /// The title.
    pub fn title(&self) -> &SharedString {
        &self.title
    }

    /// The message under the title, in the regular weight.
    pub fn body(mut self, body: impl Into<SharedString>) -> Self {
        self.body = Some(body.into());
        self
    }

    /// The message under the title, if there is one.
    pub fn body_text(&self) -> Option<&SharedString> {
        self.body.as_ref()
    }

    /// Adds an element to the body, under its text: what Fluent's stories
    /// put in a `ToastBody` besides words, such as a progress bar. `build`
    /// runs each time the toast is drawn, so what it makes can follow the
    /// application's state.
    ///
    /// ```ignore
    /// Toast::new("Uploading report")
    ///     .body("This may take a while.")
    ///     .body_child(|_, _| ProgressBar::new("upload").value(0.4))
    /// ```
    pub fn body_child<E: IntoElement>(
        mut self,
        build: impl Fn(&mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.body_children.push(Rc::new(move |window, cx| {
            build(window, cx).into_any_element()
        }));
        self
    }

    /// A smaller line under the body.
    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// Shows the intent's glyph before the title. A toast rendered on its
    /// own with no intent has no glyph; one dispatched to a toaster with no
    /// intent is an info toast, as Fluent's toaster makes it.
    pub fn with_intent(mut self, intent: ToastIntent) -> Self {
        self.intent = Some(intent);
        self
    }

    /// What the toast is about, if it says.
    pub fn intent(&self) -> Option<ToastIntent> {
        self.intent
    }

    /// Shows what `build` makes before the title instead of the intent's
    /// glyph: Fluent's title `media`, such as a tiny [`Spinner`](crate::Spinner)
    /// while something is under way, or a 16px `Avatar`.
    /// The title, body and footer start after it, however wide it is. The
    /// intent still decides how urgently the toast is announced. `build` runs
    /// each time the toast is drawn.
    ///
    /// ```ignore
    /// Toast::new("Uploading report")
    ///     .media(|_, _| Spinner::new("upload").with_spinner_size(SpinnerSize::Tiny))
    /// ```
    pub fn media<E: IntoElement>(
        mut self,
        build: impl Fn(&mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.media = Some(Rc::new(move |window, cx| {
            build(window, cx).into_any_element()
        }));
        self
    }

    /// Whether the toast shows something before its title: media of its own,
    /// or its intent's glyph.
    pub fn has_media(&self) -> bool {
        self.media.is_some() || self.intent.is_some()
    }

    /// Sets the toast's colours.
    pub fn with_appearance(mut self, appearance: ToastAppearance) -> Self {
        self.appearance = appearance;
        self
    }

    /// The opposite of the page's colours.
    pub fn inverted(self) -> Self {
        self.with_appearance(ToastAppearance::Inverted)
    }

    /// The toast's colours.
    pub fn appearance(&self) -> ToastAppearance {
        self.appearance
    }

    /// Adds a link to the footer.
    pub fn link(
        mut self,
        label: impl Into<SharedString>,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.links.push(FooterLink {
            label: label.into(),
            on_click: Rc::new(on_click),
        });
        self
    }

    /// Shows a dismiss link at the end of the title: Fluent's title
    /// `action`, a link that says "Dismiss". In a toaster it dismisses the
    /// toast.
    pub fn dismissible(mut self, dismissible: bool) -> Self {
        self.dismissible = dismissible;
        self
    }

    /// Whether the toast has a dismiss link.
    pub fn is_dismissible(&self) -> bool {
        self.dismissible
    }

    /// Shows the dismiss link without letting it be activated.
    pub fn dismiss_disabled(mut self, disabled: bool) -> Self {
        self.dismiss_disabled = disabled;
        self
    }

    /// Overrides the application translation of "Dismiss" on the link.
    ///
    /// A toast about something that can be taken back says so, as Fluent's
    /// own do: `dismiss_text("Undo")`, with [`on_dismiss`](Self::on_dismiss)
    /// taking it back.
    pub fn dismiss_text(mut self, text: impl Into<SharedString>) -> Self {
        self.dismiss_text = Some(text.into());
        self
    }

    /// Names the dismiss link for assistive technology, where its text alone
    /// does not say enough: "Dismiss message". Without one, its text is its
    /// name.
    pub fn dismiss_label(mut self, label: impl Into<SharedString>) -> Self {
        self.dismiss_label = Some(label.into());
        self
    }

    /// Runs `handler` when the dismiss link is activated, and shows the
    /// link.
    pub fn on_dismiss(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_dismiss = Some(Rc::new(handler));
        self.dismissible = true;
        self
    }

    /// How long the toast stays once it has entered, while the toaster is
    /// not paused. Without one, the toaster's own, three seconds unless it
    /// says otherwise.
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(Some(timeout));
        self
    }

    /// Keeps the toast until it is dismissed.
    pub fn persistent(mut self) -> Self {
        self.timeout = Some(None);
        self
    }

    /// Where in the toaster the toast appears. Without one, the toaster's
    /// own.
    pub fn with_placement(mut self, placement: ToastPlacement) -> Self {
        self.placement = Some(placement);
        self
    }

    /// Where in the toaster the toast asks to appear, if it says.
    pub fn placement(&self) -> Option<ToastPlacement> {
        self.placement
    }

    /// How urgently the toast is announced. Without one, an info toast or
    /// one with no intent is polite and the rest are assertive, as Fluent
    /// announces them.
    pub fn with_politeness(mut self, politeness: ToastPoliteness) -> Self {
        self.politeness = Some(politeness);
        self
    }

    /// How urgently the toast is announced: what
    /// [`with_politeness`](Self::with_politeness) set, or else what its
    /// intent implies.
    pub fn politeness(&self) -> ToastPoliteness {
        self.politeness.unwrap_or(match self.intent {
            None | Some(ToastIntent::Info) => ToastPoliteness::Polite,
            Some(_) => ToastPoliteness::Assertive,
        })
    }

    /// Which waiting toast a full toaster shows first: the highest priority,
    /// then the earliest dispatched.
    pub fn priority(mut self, priority: i32) -> Self {
        self.priority = priority;
        self
    }
}

impl Styled for Toast {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// A toast's colours in one appearance.
struct Colors {
    fill: Hsla,
    title: Hsla,
    subtitle: Hsla,
    /// The media's colour: the intent's, or the title's media colour where
    /// there is no intent.
    glyph: Hsla,
    /// The ground the links are on, where it is not the page's: Fluent's
    /// `Link` takes its colours, in every state, from the toast's
    /// appearance.
    link_ground: Option<LinkBackgroundAppearance>,
}

impl Colors {
    fn new(appearance: ToastAppearance, intent: Option<ToastIntent>, theme: &FluentTheme) -> Self {
        let c = &theme.colors;
        match appearance {
            ToastAppearance::Default => Self {
                fill: c.neutral_background_1,
                title: c.neutral_foreground_1,
                subtitle: c.neutral_foreground_2,
                glyph: match intent {
                    None => c.neutral_foreground_1,
                    Some(ToastIntent::Info) => c.neutral_foreground_2,
                    Some(ToastIntent::Success) => c.status_success_foreground_1,
                    Some(ToastIntent::Warning) => c.status_warning_foreground_1,
                    Some(ToastIntent::Error) => c.status_danger_foreground_1,
                },
                link_ground: None,
            },
            ToastAppearance::Inverted => Self {
                fill: c.neutral_background_inverted,
                title: c.neutral_foreground_inverted_2,
                subtitle: c.neutral_foreground_inverted_2,
                glyph: match intent {
                    None => c.neutral_foreground_inverted,
                    Some(ToastIntent::Info) => c.neutral_foreground_inverted_2,
                    Some(ToastIntent::Success) => c.status_success_foreground_inverted,
                    Some(ToastIntent::Warning) => c.status_warning_foreground_inverted,
                    Some(ToastIntent::Error) => c.status_danger_foreground_inverted,
                },
                link_ground: Some(LinkBackgroundAppearance::Inverted),
            },
        }
    }
}

impl From<ToastIntent> for StatusGlyph {
    fn from(intent: ToastIntent) -> Self {
        match intent {
            ToastIntent::Info => Self::Info,
            ToastIntent::Success => Self::Success,
            ToastIntent::Warning => Self::Warning,
            ToastIntent::Error => Self::Error,
        }
    }
}

impl RenderOnce for Toast {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // A toaster already gives every toast a container with its own id.
        if self.dismiss_in_toaster.is_some() {
            return self.surface(SURFACE.into(), window, cx);
        }
        if let Some(id) = self.id.as_ref().map(part::container) {
            return self.surface(id, window, cx);
        }
        crate::places::with_numbered_parent(window, SURFACE, |window| {
            self.surface(SURFACE.into(), window, cx)
        })
    }
}

impl Toast {
    fn surface(self, id: ElementId, window: &mut Window, cx: &mut App) -> AnyElement {
        let in_toaster = self.dismiss_in_toaster.is_some();
        let announcement = crate::live_status::announcement(
            ElementId::from((id.clone(), ANNOUNCEMENT)),
            match self.politeness() {
                ToastPoliteness::Polite => accesskit::Live::Polite,
                ToastPoliteness::Assertive => accesskit::Live::Assertive,
            },
            announced_text(&self.title, self.body.as_ref()),
            window,
            cx,
        );
        let rtl = LayoutDirection::global(cx).is_rtl();
        let colors = Colors::new(self.appearance, self.intent, cx.fluent());
        let has_action = self.dismissible;

        // Fluent's toast is a grid of three columns, `auto 1fr auto`: the
        // title's media, the title with the body, subtitle and footer under
        // it, and the title's action. Each part names its cell, so the body
        // starts under the title however wide the media is, and the first
        // row is as high as the tallest of the media, the title and the
        // action. GPUI's grid has no `auto` or `fr` track, so every column
        // is `minmax(0, max-content)` and the middle one is given a reach no
        // toast is as wide as (see `stretch`), which makes it take what the
        // other two leave, as `1fr` does.
        let (media_column, text_column, action_column) = if rtl { (3, 2, 1) } else { (1, 2, 3) };
        let mut row = 1;
        let mut next_row = || {
            row += 1;
            row
        };

        let media = match (&self.media, self.intent) {
            (Some(build), _) => Some(build(window, cx)),
            (None, Some(intent)) => Some(
                status_glyph(intent.into(), cx.fluent().font_size.base_400, colors.glyph)
                    .into_any_element(),
            ),
            (None, None) => None,
        }
        .map(|media| {
            let theme = cx.fluent();
            div()
                .row_start(1)
                .col_start(media_column)
                .flex()
                // Fluent's `media`: `paddingTop: 2px`,
                // `paddingRight: spacingHorizontalS`, in the colour of the
                // intent, or of the title's media where there is none.
                .pt(theme.spacing.vertical.xxs)
                .pe(theme.spacing.horizontal.s, cx)
                .text_color(colors.glyph)
                .child(media)
                .id(part::ICON)
                .test_support()
        });

        let dismiss = has_action.then(|| {
            let theme = cx.fluent();
            let on_dismiss = self.on_dismiss.clone();
            let in_toaster = self.dismiss_in_toaster.clone();
            // Fluent's `Link` is set in its own type, `fontSizeBase300` at
            // the regular weight, whatever it is in: not the title's
            // semibold. Here it is a `<button>`, whose line is as high as its
            // glyphs and no higher (`line-height: normal`), at the top of the
            // title's row, so its text sits a little above the title's.
            let link_type = &theme.typography.body_1;
            let glyph_line = {
                let mut text_style = window.text_style();
                text_style.font_family = theme.font_family.clone();
                text_style.font_features = theme.font_features.clone();
                text_style.font_weight = link_type.weight;
                let text_system = window.text_system();
                let font_id = text_system.resolve_font(&text_style.font());
                let ascent = text_system.ascent(font_id, link_type.size);
                let descent = text_system.descent(font_id, link_type.size).abs();
                // The browser rounds each before it adds them.
                ascent.round() + descent.round()
            };
            div()
                .row_start(1)
                .col_start(action_column)
                .flex()
                .items_start()
                // Fluent's title `action`: `paddingLeft: spacingHorizontalM`,
                // in the first row, as high as it is.
                .ps(theme.spacing.horizontal.m, cx)
                .child(
                    // Base's link is not observed, so its box is.
                    div()
                        .id(part::DISMISS)
                        .test_support()
                        .flex_none()
                        .text_size(link_type.size)
                        .font_weight(link_type.weight)
                        .line_height(glyph_line)
                        // It is beside the title, which wraps in what room
                        // the action leaves.
                        .whitespace_nowrap()
                        .child(
                            Link::new(
                                "link",
                                self.dismiss_text.clone().unwrap_or_else(|| {
                                    crate::TextOverrides::current(cx)
                                        .label(crate::BuiltinText::Dismiss, "Dismiss")
                                }),
                            )
                            .disabled(self.dismiss_disabled)
                            .when_some(self.dismiss_label.clone(), |this, label| {
                                this.accessibility_label(label)
                            })
                            .when_some(colors.link_ground, |this, ground| {
                                this.with_background_appearance(ground)
                            })
                            .on_click(move |event, window, cx| {
                                if let Some(handler) = &on_dismiss {
                                    handler(event, window, cx);
                                }
                                if let Some(dismiss) = &in_toaster {
                                    dismiss(window, cx);
                                }
                            }),
                        ),
                )
                .id(part::TITLE_ACTION)
                .test_support()
        });

        let title = div()
            .row_start(1)
            .col_start(text_column)
            .flex()
            .child(
                Text::new(self.title.clone())
                    .presentational(true)
                    .with_role(TextRole::Body1Strong)
                    .wrap(true)
                    .flex_1()
                    .min_w_0(),
            )
            .id(part::TITLE)
            .test_support();

        // The middle column's reach: a cell with no height that asks for
        // more than any toast is wide, so the column takes all the room the
        // media and the action leave, as Fluent's `1fr` does.
        let stretch = div().row_start(1).col_start(text_column).h_0().w(STRETCH);

        let body_children: Vec<AnyElement> = self
            .body_children
            .iter()
            .map(|build| build(window, cx))
            .collect();
        let theme = cx.fluent();
        let title_type = &theme.typography.body_1_strong;
        let body_type = &theme.typography.body_1;
        let body = (self.body.is_some() || !body_children.is_empty()).then(|| {
            div()
                .row_start(next_row())
                .col_start(text_column)
                .flex()
                .flex_col()
                // Fluent's body: `paddingTop: 6px`, in the body's type, which
                // what it holds inherits.
                .pt(theme.spacing.vertical.s_nudge)
                .text_size(body_type.size)
                .line_height(body_type.line_height)
                .font_weight(body_type.weight)
                // The body is the toast's description, which a screen reader
                // is given with its title.
                .when_some(self.body.clone(), |this, text| {
                    this.child(
                        Text::new(text)
                            .presentational(true)
                            .with_role(TextRole::Body1)
                            .wrap(true),
                    )
                })
                .children(body_children)
                .id(part::BODY)
                .test_support()
        });

        // Fluent sets the subtitle `fontSizeBase200` high.
        let subtitle = self.subtitle.clone().map(|text| {
            div()
                .row_start(next_row())
                .col_start(text_column)
                .pt(theme.spacing.vertical.xs)
                .child(
                    Text::new(text)
                        .with_role(TextRole::Caption1)
                        .with_color(colors.subtitle)
                        .wrap(true)
                        .line_height(theme.font_size.base_200),
                )
                .id(part::SUBTITLE)
                .test_support()
        });

        let footer = (!self.links.is_empty()).then(|| {
            let links = self.links.iter().enumerate().map(|(index, link)| {
                let on_click = link.on_click.clone();
                Link::new(
                    ElementId::NamedInteger("footer-link".into(), index as u64),
                    link.label.clone(),
                )
                .on_click(move |event, window, cx| on_click(event, window, cx))
                .when_some(colors.link_ground, |this, ground| {
                    this.with_background_appearance(ground)
                })
            });
            div()
                .row_start(next_row())
                .col_start(text_column)
                .flex_row_dir(cx)
                // A link that does not fit beside the others goes under them,
                // and wraps only where it is wider than the toast.
                .flex_wrap()
                .items_center()
                .pt(theme.spacing.vertical.l)
                .gap(FOOTER_GAP)
                .text_size(body_type.size)
                .line_height(body_type.line_height)
                .font_weight(body_type.weight)
                .children(links)
                .id(part::FOOTER)
                .test_support()
        });

        div()
            .id(id)
            .when(!in_toaster, |this| {
                this.role(Role::Group)
                    .aria_label(self.title.clone())
                    .when_some(self.body.clone(), |this, body| this.aria_description(body))
            })
            .grid()
            .grid_cols_max_content(3)
            .w(TOAST_WIDTH)
            // Fluent's `padding: 12px`, `spacingHorizontalM` on every side,
            // inside a transparent stroke that high contrast paints.
            .p(theme.spacing.horizontal.m)
            .border(theme.stroke.thin)
            .border_color(theme.colors.transparent_stroke)
            .rounded(theme.radius.medium)
            .bg(colors.fill)
            .shadow(theme.shadows.shadow_8.clone())
            .text_color(colors.title)
            .font_family(theme.font_family.clone())
            .font_features(theme.font_features.clone())
            .text_size(title_type.size)
            .line_height(title_type.line_height)
            .font_weight(title_type.weight)
            // The dismiss link is the toast's first tab stop, as it is in
            // Fluent, where the title and its action come before the body:
            // it is first in the tree, and its cell puts it at the end.
            .children(dismiss)
            .children(media)
            .child(title)
            .child(stretch)
            .children(body)
            .children(subtitle)
            .children(footer)
            .child(announcement)
            .refine_style(&self.style)
            .test_support()
            .into_any_element()
    }
}

/// What a toaster shows a toast as: the toast, and when it entered and
/// started to leave.
struct Shown {
    toast: Toast,
    /// The order it was dispatched in, which breaks ties in the queue.
    order: u64,
    entered_at: Option<Instant>,
    leaving_at: Option<Instant>,
    focus: Option<FocusHandle>,
    /// The toast's height when last laid out, for its enter and exit.
    height: Rc<Cell<Option<Pixels>>>,
}

/// The id a toaster knows a toast by.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ToastId(SharedString);

impl ToastId {
    /// The id as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&'static str> for ToastId {
    fn from(id: &'static str) -> Self {
        Self(id.into())
    }
}

impl From<SharedString> for ToastId {
    fn from(id: SharedString) -> Self {
        Self(id)
    }
}

impl From<String> for ToastId {
    fn from(id: String) -> Self {
        Self(id.into())
    }
}

/// What a toaster shows: the toasts in their order, and those waiting for
/// room.
///
/// Keep one per window, render it with a [`Toaster`], and dispatch to it:
///
/// ```ignore
/// let toasts = cx.new(|cx| ToasterState::new(cx).with_placement(ToastPlacement::TopEnd));
/// ```
pub struct ToasterState {
    /// Base's lifecycle, made the first time something is dispatched, when
    /// the app's motion preference is known.
    manager: Option<ToastManager<ToastId, ()>>,
    toasts: HashMap<ToastId, Shown>,
    /// The toasts dispatched while the toaster was full.
    queue: Vec<ToastId>,
    dispatched: u64,
    placement: ToastPlacement,
    timeout: Option<Duration>,
    limit: Option<usize>,
    hovered: HashSet<ToastId>,
    focused: Option<ToastId>,
    /// What had the focus when the toasts were last drawn without it, to
    /// give it back to when the last focused toast goes.
    restore_focus: Option<FocusHandle>,
    ticking: bool,
    _ticker: Option<Task<()>>,
}

impl ToasterState {
    /// A toaster showing nothing, at the bottom end, with Fluent's three
    /// second timeout and no limit.
    pub fn new(_: &mut Context<Self>) -> Self {
        Self {
            manager: None,
            toasts: HashMap::new(),
            queue: Vec::new(),
            dispatched: 0,
            placement: ToastPlacement::default(),
            timeout: Some(DEFAULT_TIMEOUT),
            limit: None,
            hovered: HashSet::new(),
            focused: None,
            restore_focus: None,
            ticking: false,
            _ticker: None,
        }
    }

    /// Where toasts that name no placement appear: the bottom end unless
    /// set.
    pub fn with_placement(mut self, placement: ToastPlacement) -> Self {
        self.placement = placement;
        self
    }

    /// Where toasts that name no placement appear.
    pub fn placement(&self) -> ToastPlacement {
        self.placement
    }

    /// How long toasts that name no timeout stay; `None` keeps them until
    /// dismissed. Three seconds unless set.
    pub fn with_timeout(mut self, timeout: Option<Duration>) -> Self {
        self.timeout = timeout;
        self
    }

    /// How many toasts show at once. Those past the limit wait, and show as
    /// others leave. No limit unless set.
    pub fn with_limit(mut self, limit: usize) -> Self {
        self.limit = Some(limit);
        self
    }

    /// Shows `toast`, or queues it if the toaster is full, and returns its
    /// id. A toast with the id of one already showing or waiting is ignored.
    ///
    /// A toast with no intent is shown as an info toast, with the info
    /// glyph, as Fluent's toaster shows one.
    pub fn dispatch(&mut self, mut toast: Toast, cx: &mut Context<Self>) -> ToastId {
        toast.intent.get_or_insert(ToastIntent::Info);
        self.dispatched += 1;
        let id = match toast.id.clone() {
            Some(id) => id,
            None => ToastId(format!("toast-{}", self.dispatched).into()),
        };
        if self.toasts.contains_key(&id) {
            return id;
        }
        self.toasts.insert(
            id.clone(),
            Shown {
                toast,
                order: self.dispatched,
                entered_at: None,
                leaving_at: None,
                focus: None,
                height: Rc::default(),
            },
        );
        if self.limit.is_some_and(|limit| self.active() >= limit) {
            self.queue.push(id.clone());
        } else {
            self.show(&id, cx);
        }
        cx.notify();
        id
    }

    /// Replaces what the toast `id` says, keeping its place and its time.
    /// As with [`dispatch`](Self::dispatch), a toast with no intent is shown
    /// as an info toast.
    pub fn update(&mut self, id: &ToastId, toast: Toast, cx: &mut Context<Self>) {
        if let Some(shown) = self.toasts.get_mut(id)
            && shown.leaving_at.is_none()
        {
            let toast = Toast {
                id: Some(id.clone()),
                intent: Some(toast.intent.unwrap_or(ToastIntent::Info)),
                ..toast
            };
            shown.toast = toast;
            cx.notify();
        }
    }

    /// Starts the toast `id` leaving, or drops it from the queue.
    pub fn dismiss(&mut self, id: &ToastId, cx: &mut Context<Self>) {
        if let Some(index) = self.queue.iter().position(|queued| queued == id) {
            self.queue.remove(index);
            self.toasts.remove(id);
            cx.notify();
            return;
        }
        let now = cx.background_executor().now();
        let left = self.manager(cx).dismiss(id, now);
        if left {
            if let Some(shown) = self.toasts.get_mut(id) {
                shown.leaving_at = Some(now);
            }
            self.hovered.remove(id);
            self.promote(cx);
            self.ensure_ticking(cx);
            cx.notify();
        }
    }

    /// Starts every toast leaving, and empties the queue.
    pub fn dismiss_all(&mut self, cx: &mut Context<Self>) {
        for id in std::mem::take(&mut self.queue) {
            self.toasts.remove(&id);
        }
        let now = cx.background_executor().now();
        for id in self.manager(cx).dismiss_all(now) {
            if let Some(shown) = self.toasts.get_mut(&id) {
                shown.leaving_at = Some(now);
            }
        }
        self.hovered.clear();
        self.ensure_ticking(cx);
        cx.notify();
    }

    /// The titles of the toasts showing and not leaving, oldest first.
    pub fn titles(&self) -> Vec<SharedString> {
        self.showing()
            .map(|(_, shown)| shown.toast.title.clone())
            .collect()
    }

    /// The ids of the toasts showing and not leaving, oldest first.
    pub fn ids(&self) -> Vec<ToastId> {
        self.showing().map(|(id, _)| id.clone()).collect()
    }

    /// The ids of the toasts waiting for room, in the order they will show.
    pub fn queued(&self) -> Vec<ToastId> {
        let mut queued = self.queue.clone();
        queued.sort_by_key(|id| self.queue_rank(id));
        queued
    }

    /// Whether the timers are stopped: a pointer is over a toast, or the
    /// focus is in one.
    pub fn is_paused(&self) -> bool {
        !self.hovered.is_empty() || self.focused.is_some()
    }

    fn showing(&self) -> impl Iterator<Item = (&ToastId, &Shown)> {
        self.manager
            .iter()
            .flat_map(|manager| manager.iter())
            .filter(|(_, _, status)| *status != ToastTransitionStatus::Ending)
            .filter_map(|(id, _, _)| Some((id, self.toasts.get(id)?)))
    }

    fn manager(&mut self, cx: &App) -> &mut ToastManager<ToastId, ()> {
        self.manager.get_or_insert_with(|| {
            // Fluent's enter: the toast opens over `durationNormal`, then
            // fades in over `durationSlower`; the exit is the same, the
            // other way. Under reduced motion a toast is simply there, and
            // its timer starts at once.
            let theme = cx.fluent();
            let duration = if cx.reduce_motion() {
                Duration::ZERO
            } else {
                theme.duration.normal + theme.duration.slower
            };
            ToastManager::new(ToastMotion {
                duration,
                exit_duration: duration,
                ..ToastMotion::default()
            })
        })
    }

    fn active(&self) -> usize {
        self.manager.as_ref().map_or(0, |manager| {
            manager
                .iter()
                .filter(|(_, _, status)| *status != ToastTransitionStatus::Ending)
                .count()
        })
    }

    fn timeout_of(&self, toast: &Toast) -> Option<Duration> {
        toast.timeout.unwrap_or(self.timeout)
    }

    fn show(&mut self, id: &ToastId, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let Some(timeout) = self
            .toasts
            .get(id)
            .map(|shown| self.timeout_of(&shown.toast))
        else {
            return;
        };
        self.manager(cx)
            .push(id.clone(), (), ToastOptions { timeout }, now);
        if let Some(shown) = self.toasts.get_mut(id) {
            shown.entered_at = Some(now);
        }
        self.ensure_ticking(cx);
    }

    fn queue_rank(&self, id: &ToastId) -> (i32, u64) {
        self.toasts
            .get(id)
            .map_or((0, u64::MAX), |shown| (-shown.toast.priority, shown.order))
    }

    /// Shows waiting toasts while there is room.
    fn promote(&mut self, cx: &mut Context<Self>) {
        while !self.queue.is_empty() && self.limit.is_none_or(|limit| self.active() < limit) {
            let next = self
                .queue
                .iter()
                .enumerate()
                .min_by_key(|(_, id)| self.queue_rank(id))
                .map(|(index, _)| index)
                .expect("the queue is not empty");
            let id = self.queue.remove(next);
            self.show(&id, cx);
        }
    }

    /// Brings the lifecycle up to now.
    fn advance(&mut self, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let paused = self.is_paused();
        let advance = self.manager(cx).advance(now, paused);
        for id in &advance.ending {
            if let Some(shown) = self.toasts.get_mut(id) {
                shown.leaving_at = Some(now);
            }
            self.hovered.remove(id);
        }
        for (id, ()) in &advance.removed {
            self.toasts.remove(id);
            self.hovered.remove(id);
            if self.focused.as_ref() == Some(id) {
                self.focused = None;
            }
        }
        if !advance.ending.is_empty() || !advance.removed.is_empty() {
            self.promote(cx);
        }
        if advance.changed {
            cx.notify();
        }
    }

    /// Whether anything is waiting on the clock.
    fn needs_clock(&self) -> bool {
        let paused = self.is_paused();
        self.manager
            .iter()
            .flat_map(|manager| manager.iter())
            .any(|(id, _, status)| match status {
                ToastTransitionStatus::Starting | ToastTransitionStatus::Ending => true,
                ToastTransitionStatus::Present => {
                    !paused
                        && self
                            .toasts
                            .get(id)
                            .is_some_and(|shown| self.timeout_of(&shown.toast).is_some())
                }
            })
    }

    fn ensure_ticking(&mut self, cx: &mut Context<Self>) {
        if self.ticking || !self.needs_clock() {
            return;
        }
        self.ticking = true;
        self._ticker = Some(cx.spawn(async move |this: WeakEntity<Self>, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                let more = this
                    .update(cx, |this, cx| {
                        this.advance(cx);
                        let more = this.needs_clock();
                        if !more {
                            this.ticking = false;
                        }
                        more
                    })
                    .unwrap_or(false);
                if !more {
                    break;
                }
            }
        }));
    }

    fn set_hovered(&mut self, id: &ToastId, hovered: bool, cx: &mut Context<Self>) {
        // The time until now is counted under the old pause.
        self.advance(cx);
        let changed = if hovered {
            self.hovered.insert(id.clone())
        } else {
            self.hovered.remove(id)
        };
        if changed {
            self.ensure_ticking(cx);
        }
    }

    fn set_focused(&mut self, focused: Option<ToastId>, cx: &mut Context<Self>) {
        self.advance(cx);
        self.focused = focused;
        self.ensure_ticking(cx);
    }

    /// Readies what drawing needs: a focus handle for each toast, and what
    /// to give the focus back to.
    fn prepare(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for shown in self.toasts.values_mut() {
            if shown.focus.is_none() {
                shown.focus = Some(cx.focus_handle().tab_stop(true));
            }
        }
        // Where the focus is, read as the toasts are drawn: GPUI draws the
        // window again whenever the focus moves.
        let focused = self
            .toasts
            .iter()
            .find(|(_, shown)| {
                shown
                    .focus
                    .as_ref()
                    .is_some_and(|handle| handle.contains_focused(window, cx))
            })
            .map(|(id, _)| id.clone());
        if focused.is_none()
            && let Some(handle) = window.focused(cx)
        {
            self.restore_focus = Some(handle);
        }
        if focused != self.focused {
            self.set_focused(focused, cx);
        }
    }
}

/// The toaster rendered in each window, for [`dispatch_toast`].
#[derive(Default)]
struct Toasters(Vec<(WindowId, WeakEntity<ToasterState>)>);

impl Global for Toasters {}

/// The toaster last rendered in `window`.
pub fn window_toaster(window: &Window, cx: &App) -> Option<Entity<ToasterState>> {
    let id = window.window_handle().window_id();
    cx.try_global::<Toasters>()?
        .0
        .iter()
        .find(|(window, _)| *window == id)
        .and_then(|(_, state)| state.upgrade())
}

/// Dispatches `toast` to the toaster rendered in `window`, from anywhere
/// that has the window: a listener, an action, a view's update. Returns the
/// toast's id, or `None` when no toaster has been rendered there.
pub fn dispatch_toast(toast: Toast, window: &Window, cx: &mut App) -> Option<ToastId> {
    let toaster = window_toaster(window, cx)?;
    Some(toaster.update(cx, |toaster, cx| toaster.dispatch(toast, cx)))
}

/// Dismisses the toast `id` from the toaster rendered in `window`.
pub fn dismiss_toast(id: &ToastId, window: &Window, cx: &mut App) {
    if let Some(toaster) = window_toaster(window, cx) {
        toaster.update(cx, |toaster, cx| toaster.dismiss(id, cx));
    }
}

/// Draws a [`ToasterState`] over the element it is put in.
///
/// Make it the last child of the window's root view, so it is drawn over the
/// page. It fills its parent without taking room, and needs no box of its own.
/// Only the toasts that can be seen take the pointer: what one covers is not
/// hovered, clicked or scrolled, and the rest of the parent is left alone.
#[derive(IntoElement)]
#[must_use]
pub struct Toaster {
    state: Entity<ToasterState>,
}

impl Toaster {
    /// A toaster that draws `state`.
    pub fn new(state: &Entity<ToasterState>) -> Self {
        Self {
            state: state.clone(),
        }
    }
}

/// One toast as a toaster draws it.
struct Placed {
    id: ToastId,
    toast: Toast,
    position: ToastPlacement,
    focus: FocusHandle,
    entered_at: Option<Instant>,
    leaving_at: Option<Instant>,
    height: Rc<Cell<Option<Pixels>>>,
}

/// How far a toast is through its enter or exit: how open it is, and how
/// opaque.
fn presence(
    placed: &Placed,
    now: Instant,
    reduce_motion: bool,
    theme: &FluentTheme,
) -> (f32, f32, bool) {
    if reduce_motion {
        return match placed.leaving_at {
            Some(_) => (0., 0., false),
            None => (1., 1., false),
        };
    }
    let curve = theme.curve.easy_ease;
    let ease = cubic_bezier(curve.x1, curve.y1, curve.x2, curve.y2);
    let open_for = theme.duration.normal.as_secs_f32();
    let fade_for = theme.duration.slower.as_secs_f32();
    let since = |at: Option<Instant>| {
        at.map_or(f32::MAX, |at| {
            now.saturating_duration_since(at).as_secs_f32()
        })
    };
    let progress = |elapsed: f32, length: f32| ease((elapsed / length).clamp(0., 1.));
    match placed.leaving_at {
        // Leaving: it fades, then closes.
        Some(at) => {
            let elapsed = since(Some(at));
            let opacity = 1. - progress(elapsed, fade_for);
            let open = 1. - progress(elapsed - fade_for, open_for);
            (open, opacity, elapsed < fade_for + open_for)
        }
        // Entering: it opens, then fades in.
        None => {
            let elapsed = since(placed.entered_at);
            let open = progress(elapsed, open_for);
            let opacity = progress(elapsed - open_for, fade_for);
            (open, opacity, elapsed < open_for + fade_for)
        }
    }
}

impl RenderOnce for Toaster {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let window_id = window.window_handle().window_id();
        {
            let toasters = cx.default_global::<Toasters>();
            toasters
                .0
                .retain(|(window, state)| *window != window_id && state.upgrade().is_some());
            toasters.0.push((window_id, self.state.downgrade()));
        }
        self.state.update(cx, |state, cx| state.prepare(window, cx));

        let rtl = LayoutDirection::global(cx).is_rtl();
        let theme = cx.fluent();
        let reduce_motion = cx.reduce_motion();
        let now = cx.background_executor().now();
        let placed: Vec<Placed> = {
            let state = self.state.read(cx);
            state
                .manager
                .iter()
                .flat_map(|manager| manager.iter())
                .filter_map(|(id, _, _)| {
                    let shown = state.toasts.get(id)?;
                    Some(Placed {
                        id: id.clone(),
                        toast: shown.toast.clone(),
                        position: shown.toast.placement.unwrap_or(state.placement),
                        focus: shown.focus.clone()?,
                        entered_at: shown.entered_at,
                        leaving_at: shown.leaving_at,
                        height: shown.height.clone(),
                    })
                })
                .collect()
        };

        let mut animating = false;
        let stacks = ToastPlacement::ALL.into_iter().filter_map(|position| {
            // Newest nearest the edge: first at the top, last at the bottom.
            let mut toasts: Vec<&Placed> =
                placed.iter().filter(|p| p.position == position).collect();
            if toasts.is_empty() {
                return None;
            }
            if position.is_top() {
                toasts.reverse();
            }
            let order: Rc<Vec<FocusHandle>> =
                Rc::new(toasts.iter().map(|p| p.focus.clone()).collect());
            let containers: Vec<_> = toasts
                .iter()
                .enumerate()
                .map(|(index, placed)| {
                    let (open, opacity, moving) = presence(placed, now, reduce_motion, theme);
                    animating |= moving;
                    self.container(placed, index, order.clone(), open, opacity, theme, window)
                })
                .collect();
            Some(
                div()
                    .id((STACK, position as usize))
                    .role(Role::List)
                    .absolute()
                    .left_0()
                    .right_0()
                    .flex()
                    .flex_col()
                    .px(HORIZONTAL_OFFSET)
                    .map(|this| match position {
                        ToastPlacement::TopStart | ToastPlacement::BottomStart => {
                            if rtl {
                                this.items_end()
                            } else {
                                this.items_start()
                            }
                        }
                        ToastPlacement::Top | ToastPlacement::Bottom => this.items_center(),
                        ToastPlacement::TopEnd | ToastPlacement::BottomEnd => {
                            if rtl {
                                this.items_start()
                            } else {
                                this.items_end()
                            }
                        }
                    })
                    .map(|this| match position.is_top() {
                        true => this.top(VERTICAL_OFFSET),
                        false => this.bottom(VERTICAL_OFFSET),
                    })
                    .children(containers),
            )
        });
        let stacks: Vec<_> = stacks.collect();
        if animating {
            window.request_animation_frame();
        }
        div().absolute().inset_0().children(stacks)
    }
}

impl Toaster {
    /// One toast's container: what takes the focus and the pointer, and
    /// what opens and fades.
    #[allow(clippy::too_many_arguments)]
    fn container(
        &self,
        placed: &Placed,
        index: usize,
        order: Rc<Vec<FocusHandle>>,
        open: f32,
        opacity: f32,
        theme: &FluentTheme,
        window: &Window,
    ) -> impl IntoElement + use<> {
        let state = self.state.clone();
        let id = placed.id.clone();
        let dismiss: DismissHandler = {
            let state = state.clone();
            let id = id.clone();
            Rc::new(move |_, cx| state.update(cx, |state, cx| state.dismiss(&id, cx)))
        };
        let toast = Toast {
            dismiss_in_toaster: Some(dismiss),
            ..placed.toast.clone()
        };
        let label = toast.title.clone();
        let description = toast.body.clone();
        let focus_visible = is_focus_visible(&placed.focus, window);
        let height = placed.height.clone();
        let measured = height.get();
        let opening = open < 1.;
        let seen = opacity > 0.;

        // Moves the focus to the toast `step` away, or back to what had it
        // before when none is left.
        let move_focus = {
            let order = order.clone();
            let state = state.clone();
            move |step: isize, window: &mut Window, cx: &mut App| {
                let next = index as isize + step;
                if let Some(handle) = usize::try_from(next).ok().and_then(|next| order.get(next)) {
                    handle.focus(window, cx);
                } else if let Some(handle) = state.read(cx).restore_focus.clone() {
                    handle.focus(window, cx);
                }
            }
        };

        let container = div()
            .id(part::container(&id))
            .test_support()
            .track_focus(&placed.focus)
            .key_context(KEY_CONTEXT)
            .role(Role::ListItem)
            .aria_label(label)
            .when_some(description, |this, body| this.aria_description(body))
            .relative()
            .flex_none()
            // Only a toast that can be seen takes the pointer: what is under it
            // is not hovered, pressed or scrolled.
            .when(seen, |this| this.occlude())
            .rounded(theme.radius.medium)
            .on_hover({
                let state = state.clone();
                let id = id.clone();
                move |hovered, _, cx| {
                    state.update(cx, |state, cx| state.set_hovered(&id, *hovered, cx));
                }
            })
            .on_action({
                let state = state.clone();
                let id = id.clone();
                let move_focus = move_focus.clone();
                let count = order.len();
                move |_: &DismissToast, window, cx| {
                    state.update(cx, |state, cx| state.dismiss(&id, cx));
                    let step = if index + 1 < count { 1 } else { -1 };
                    move_focus(step, window, cx);
                }
            })
            .on_action({
                let state = state.clone();
                move |_: &DismissAllToasts, window, cx| {
                    state.update(cx, |state, cx| state.dismiss_all(cx));
                    if let Some(handle) = state.read(cx).restore_focus.clone() {
                        handle.focus(window, cx);
                    }
                }
            })
            .on_action({
                let move_focus = move_focus.clone();
                let count = order.len();
                move |_: &FocusNextToast, window, cx| {
                    if index + 1 < count {
                        move_focus(1, window, cx);
                    }
                }
            })
            .on_action(move |_: &FocusPreviousToast, window, cx| {
                if index > 0 {
                    move_focus(-1, window, cx);
                }
            })
            .child(
                div()
                    .flex_none()
                    .child(toast)
                    .on_prepaint(move |bounds, _, _| height.set(Some(bounds.size.height))),
            )
            .when(focus_visible, |this| {
                this.child(focus_outline(theme, window))
            });

        // The room the toast takes in its stack, which opens and closes.
        div()
            .flex_none()
            // Fluent's `marginTop: 16px` between toasts, which closes with
            // the toast.
            .mt(theme.spacing.vertical.l * open)
            .opacity(opacity)
            .when(opening || !seen, |this| {
                this.overflow_hidden()
                    .h(measured.unwrap_or_default() * open)
            })
            .child(
                // A toast opens before it fades in, and closes after it has
                // faded out. Clipping it to nothing keeps the pointer off it
                // then, and leaves it to the keyboard and a screen reader.
                div()
                    .when(!seen, |this| this.h_0().overflow_hidden())
                    .child(container),
            )
    }
}
