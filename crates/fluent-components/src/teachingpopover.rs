//! TeachingPopover: a popover that teaches one thing about the control it
//! points at, or walks through a few in turn.
//!
//! Fluent UI React builds it from parts (`TeachingPopoverHeader`, `…Body`,
//! `…Title`, `…Footer`, and for a tour `…Carousel`, `…CarouselCard`,
//! `…CarouselFooter`, `…CarouselNav`, `…CarouselPageCount`). Here the parts
//! are builders of one component: a header, a body of media, a title and the
//! caller's content, and a footer of one or two actions; or, given pages, a
//! carousel of bodies with Back and Next buttons around a row of dots or a
//! page count.
//!
//! The popup, its placement, dismissal and the focus trap are
//! [`gpui_kit::base::Popover`]'s, as they are for [`crate::Popover`], whose
//! surface, arrow, shadow and entrance this component shares.

use std::rc::Rc;

use fluent_assets::IconName;
use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::base::{
    FocusTrapElement as _, LayoutDirection, LogicalStyledExt as _, PopoverState, Selectable,
    StyledExt as _, Tab, Tabs, TestSupportExt as _,
};
use gpui_kit::{
    Anchor, AnyElement, App, Axis, ClickEvent, ElementId, Entity, FocusHandle, Hsla,
    InteractiveElement as _, IntoElement, ParentElement, Pixels, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div,
    prelude::FluentBuilder as _, px,
};
use smallvec::SmallVec;

use crate::access_key::{AccessKeyReach, AccessKeySurface};
use crate::button::{Facet, Metrics, Palette, label_weight};
use crate::focus::{inner_focus_ring, is_focus_visible, outline, snapped_stroke};
use crate::paint::border_on;
use crate::pointer::{Hover, HoverStyle as _};
use crate::popover::{
    ARROW_HEIGHT_MEDIUM, SurfaceShape, TriggerBuilder, TriggerLimits, elevated, entrance,
    physical_placement, selectable_trigger_limits, trigger_builder,
};
use crate::{BuiltinText as Msg, TextOverrides};
use crate::{ButtonAppearance, ButtonShape, FluentSize, Icon, SurfacePlacement, Text, TextRole};

/// The element ids of a teaching popover's parts.
///
/// With `test-support` each part is observed under its id, so a UI test or
/// the reference suite can find the box the part was laid out at. The names
/// are those of `reference/cases/teachingpopover.md`.
pub mod part {
    /// The surface: Fluent UI React's `TeachingPopoverSurface`.
    pub const SURFACE: &str = "fluent-teaching-popover-surface";
    /// The box the arrow is laid out in.
    pub const ARROW: &str = "fluent-teaching-popover-arrow";
    /// The header row: the glyph, the text and the dismiss button.
    pub const HEADER: &str = "header";
    /// The header's glyph.
    pub const ICON: &str = "header-icon";
    /// The dismiss button at the header's end.
    pub const DISMISS: &str = "dismiss";
    /// The dismiss button's glyph.
    pub const DISMISS_GLYPH: &str = "dismiss-glyph";
    /// A body: the media, the title and the content, of the popover or of
    /// the page shown.
    pub const BODY: &str = "body";
    /// The box the media is laid out in.
    pub const MEDIA: &str = "media";
    /// The title.
    pub const TITLE: &str = "title";
    /// The footer of a popover without pages.
    pub const FOOTER: &str = "footer";
    /// The footer's primary button.
    pub const PRIMARY: &str = "primary";
    /// The footer's secondary button.
    pub const SECONDARY: &str = "secondary";
    /// The footer of a popover with pages.
    pub const CAROUSEL_FOOTER: &str = "carousel-footer";
    /// The button that goes back a page, or closes the popover on the first.
    pub const PREVIOUS: &str = "previous";
    /// The button that goes on a page, or finishes on the last.
    pub const NEXT: &str = "next";
    /// The row of dots.
    pub const NAV: &str = "nav";
    /// One dot, inside a box of its own: several are observed under this id,
    /// in page order.
    pub const DOT: &str = "dot";
    /// The page count shown in place of the dots.
    pub const PAGE_COUNT: &str = "page-count";
}

/// The least width of a surface. Fluent UI React writes it as a number
/// (`minWidth: '320px'` in `useTeachingPopoverSurfaceStyles`), not a token.
const MIN_WIDTH: Pixels = px(320.);

/// The width of a body's media box: Fluent's `popoverBodyDimension`. The
/// box's aspect ratio gives it this width of its own, whatever the picture
/// is, and the surface wraps it.
const MEDIA_WIDTH: f32 = 288.;

/// How a teaching popover is coloured.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TeachingPopoverAppearance {
    /// The neutral surface colour.
    #[default]
    Default,
    /// The brand colour, with the footer's buttons inverted to stand on it.
    Brand,
}

/// How tall a body's media is, as a proportion of its width.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TeachingPopoverMedia {
    /// 288 by 117.
    #[default]
    Short,
    /// 288 by 176.
    Medium,
    /// Square.
    Tall,
}

impl TeachingPopoverMedia {
    /// The media's height for a width of [`MEDIA_WIDTH`]: Fluent's aspect
    /// ratios (`useTeachingPopoverBodyStyles`), each a whole number of
    /// pixels at that width.
    fn height(self) -> f32 {
        match self {
            Self::Short => 117.,
            Self::Medium => 176.,
            Self::Tall => MEDIA_WIDTH,
        }
    }
}

/// Where a tour's footer puts its buttons.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TeachingCarouselLayout {
    /// Back at the start, the dots or the count in the middle, Next at the
    /// end.
    #[default]
    Centered,
    /// The dots or the count at the start, and both buttons at the end.
    Offset,
}

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type PageHandler = Rc<dyn Fn(&usize, &mut Window, &mut App)>;
type OpenChangeHandler = Rc<dyn Fn(&bool, &mut Window, &mut App)>;
type CountText = Rc<dyn Fn(usize, usize) -> SharedString>;
type Close = Rc<dyn Fn(&mut Window, &mut App)>;

/// What a body holds: media, a title, and content below the title.
///
/// The popover has one of its own, set with its `media`, `title` and
/// children; a tour has one per page.
#[derive(Default)]
#[must_use]
pub struct TeachingPage {
    media: Option<(AnyElement, TeachingPopoverMedia)>,
    title: Option<SharedString>,
    children: SmallVec<[AnyElement; 2]>,
}

impl TeachingPage {
    /// An empty page.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the media above the title, usually an `Image` that
    /// covers its box, and how tall the box is.
    pub fn media(mut self, media: impl IntoElement, length: TeachingPopoverMedia) -> Self {
        self.media = Some((media.into_any_element(), length));
        self
    }

    /// Sets the title.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Whether the page has media.
    pub fn has_media(&self) -> bool {
        self.media.is_some()
    }
}

impl ParentElement for TeachingPage {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

/// One of the footer's actions: its label and what it does.
struct Action {
    label: SharedString,
    on_click: Option<ClickHandler>,
}

/// A Fluent 2 teaching popover: a brief explanation of the control it opens
/// from, with an arrow pointing at it.
///
/// It is a [`crate::Popover`] with different defaults (an arrow, and focus
/// kept inside while it is open) and a fixed layout: a header with a glyph,
/// a line of text and a dismiss button; a body of media, a title and the
/// caller's content; and a footer of a primary and a secondary action. Give
/// it [`pages`](Self::pages) and it is a tour instead: one body a page, with
/// Back and Next buttons around a row of dots.
///
/// The open state lives in Base, keyed by the popover's id, as a
/// `Popover`'s does: pass [`open`](Self::open) to control it and hear what it
/// would like next through [`on_open_change`](Self::on_open_change). The page
/// shown is controlled: [`with_active_page`](Self::with_active_page) sets it
/// and [`on_page_change`](Self::on_page_change) asks for another.
///
/// ```ignore
/// TeachingPopover::new("planner-tip")
///     .trigger(Button::new("whats-new").label("What's new"))
///     .header("Tips")
///     .title("Move tasks")
///     .child("Drag a task to another day to move it.")
///     .primary_action("Learn more", cx.listener(Self::learn_more))
///     .secondary_action("Got it", |_, _, _| {})
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct TeachingPopover {
    id: ElementId,
    trigger: Option<TriggerBuilder>,
    trigger_limits: TriggerLimits,
    appearance: TeachingPopoverAppearance,
    placement: SurfacePlacement,
    header: Option<SharedString>,
    header_icon: Icon,
    dismissible: bool,
    body: TeachingPage,
    primary: Option<Action>,
    secondary: Option<Action>,
    footer_axis: Axis,
    pages: Vec<TeachingPage>,
    active_page: usize,
    on_page_change: Option<PageHandler>,
    on_finish: Option<PageHandler>,
    carousel_layout: TeachingCarouselLayout,
    page_count: Option<CountText>,
    next_label: Option<SharedString>,
    previous_label: Option<SharedString>,
    close_label: Option<SharedString>,
    finish_label: Option<SharedString>,
    open: Option<bool>,
    default_open: bool,
    trap_focus: bool,
    overlay_closable: bool,
    label: Option<SharedString>,
    on_open_change: Option<OpenChangeHandler>,
    style: StyleRefinement,
}

impl TeachingPopover {
    /// A closed teaching popover with no trigger and nothing in it.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            trigger: None,
            trigger_limits: TriggerLimits::default(),
            appearance: TeachingPopoverAppearance::default(),
            placement: SurfacePlacement::default(),
            header: None,
            header_icon: Icon::new(IconName::Lightbulb16),
            dismissible: true,
            body: TeachingPage::new(),
            primary: None,
            secondary: None,
            footer_axis: Axis::Horizontal,
            pages: Vec::new(),
            active_page: 0,
            on_page_change: None,
            on_finish: None,
            carousel_layout: TeachingCarouselLayout::default(),
            page_count: None,
            next_label: None,
            previous_label: None,
            close_label: None,
            finish_label: None,
            open: None,
            default_open: false,
            trap_focus: true,
            overlay_closable: true,
            label: None,
            on_open_change: None,
            style: StyleRefinement::default(),
        }
    }

    /// Sets the element that opens the popover, usually a [`crate::Button`].
    ///
    /// A trigger with a pixel/rem `min_w` or `max_w`, `max_w_full()`, or
    /// `overflow_hidden()` shrinks in a row or column as it does without a
    /// teaching popover.
    pub fn trigger<T>(mut self, mut trigger: T) -> Self
    where
        T: Selectable + IntoElement + 'static,
    {
        self.trigger_limits = selectable_trigger_limits(&mut trigger);
        self.trigger = Some(trigger_builder(trigger));
        self
    }

    /// Sets how the popover is coloured.
    pub fn with_appearance(mut self, appearance: TeachingPopoverAppearance) -> Self {
        self.appearance = appearance;
        self
    }

    /// The brand-coloured popover.
    pub fn brand(self) -> Self {
        self.with_appearance(TeachingPopoverAppearance::Brand)
    }

    /// How the popover is coloured.
    pub fn appearance(&self) -> TeachingPopoverAppearance {
        self.appearance
    }

    /// Sets the side of the trigger the popover opens on. The default is
    /// [`SurfacePlacement::Above`].
    pub fn with_placement(mut self, placement: SurfacePlacement) -> Self {
        self.placement = placement;
        self
    }

    /// The side of the trigger the popover opens on.
    pub fn placement(&self) -> SurfacePlacement {
        self.placement
    }

    /// Sets the header's text, a few words that say what kind of help this
    /// is. Without it the header holds the glyph and the dismiss button.
    pub fn header(mut self, header: impl Into<SharedString>) -> Self {
        self.header = Some(header.into());
        self
    }

    /// Replaces the header's glyph, a lightbulb by default.
    pub fn header_icon(mut self, icon: impl Into<Icon>) -> Self {
        self.header_icon = icon.into();
        self
    }

    /// Whether the header has a dismiss button. The default is `true`.
    pub fn dismissible(mut self, dismissible: bool) -> Self {
        self.dismissible = dismissible;
        self
    }

    /// Whether the header has a dismiss button.
    pub fn is_dismissible(&self) -> bool {
        self.dismissible
    }

    /// Sets the media above the title, usually an `Image` that
    /// covers its box, and how tall the box is.
    pub fn media(mut self, media: impl IntoElement, length: TeachingPopoverMedia) -> Self {
        self.body = self.body.media(media, length);
        self
    }

    /// Sets the title.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.body = self.body.title(title);
        self
    }

    /// Sets the footer's primary action: the button that does what the
    /// popover suggests. Without a secondary action it also closes the
    /// popover.
    pub fn primary_action(
        mut self,
        label: impl Into<SharedString>,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.primary = Some(Action {
            label: label.into(),
            on_click: Some(Rc::new(handler)),
        });
        self
    }

    /// Sets the footer's secondary action, after the primary one. It closes
    /// the popover as well as calling `handler`.
    pub fn secondary_action(
        mut self,
        label: impl Into<SharedString>,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.secondary = Some(Action {
            label: label.into(),
            on_click: Some(Rc::new(handler)),
        });
        self
    }

    /// Sets which way the footer's buttons run: in a row at the end, the
    /// default, or stacked at full width.
    pub fn footer_axis(mut self, axis: Axis) -> Self {
        self.footer_axis = axis;
        self
    }

    /// Stacks the footer's buttons at full width.
    pub fn vertical_footer(self) -> Self {
        self.footer_axis(Axis::Vertical)
    }

    /// Whether the footer's buttons are stacked.
    pub fn is_footer_vertical(&self) -> bool {
        self.footer_axis == Axis::Vertical
    }

    /// Adds a page, which makes the popover a tour.
    pub fn page(mut self, page: TeachingPage) -> Self {
        self.pages.push(page);
        self
    }

    /// Adds pages, which makes the popover a tour.
    pub fn pages(mut self, pages: impl IntoIterator<Item = TeachingPage>) -> Self {
        self.pages.extend(pages);
        self
    }

    /// Whether the popover is a tour.
    pub fn is_carousel(&self) -> bool {
        !self.pages.is_empty()
    }

    /// Sets the page shown, from 0.
    pub fn with_active_page(mut self, page: usize) -> Self {
        self.active_page = page;
        self
    }

    /// The page shown, from 0.
    pub fn active_page(&self) -> usize {
        self.active_page
    }

    /// Called with the page the tour would like to show next: one either
    /// side of this one from Back and Next, or a dot's.
    pub fn on_page_change(
        mut self,
        handler: impl Fn(&usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_page_change = Some(Rc::new(handler));
        self
    }

    /// Called with the page shown when the tour ends: from Next on the last
    /// page, or from Back on the first. The popover then closes.
    pub fn on_finish(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_finish = Some(Rc::new(handler));
        self
    }

    /// Sets where the tour's footer puts its buttons.
    pub fn with_carousel_layout(mut self, layout: TeachingCarouselLayout) -> Self {
        self.carousel_layout = layout;
        self
    }

    /// Where the tour's footer puts its buttons.
    pub fn carousel_layout(&self) -> TeachingCarouselLayout {
        self.carousel_layout
    }

    /// Shows a page count in place of the dots: `text` is given the page
    /// shown, from 1, and the number of pages.
    pub fn with_page_count(
        mut self,
        text: impl Fn(usize, usize) -> SharedString + 'static,
    ) -> Self {
        self.page_count = Some(Rc::new(text));
        self
    }

    /// Whether the tour shows a page count in place of the dots.
    pub fn has_page_count(&self) -> bool {
        self.page_count.is_some()
    }

    /// Sets the label of the button that goes on a page. The default is
    /// "Next".
    pub fn next_label(mut self, label: impl Into<SharedString>) -> Self {
        self.next_label = Some(label.into());
        self
    }

    /// Sets the label of the button that goes back a page. The default is
    /// "Previous".
    pub fn previous_label(mut self, label: impl Into<SharedString>) -> Self {
        self.previous_label = Some(label.into());
        self
    }

    /// Sets the label the back button has on the first page, where it closes
    /// the popover. The default is "Close".
    pub fn close_label(mut self, label: impl Into<SharedString>) -> Self {
        self.close_label = Some(label.into());
        self
    }

    /// Sets the label the next button has on the last page, where it
    /// finishes the tour. The default is "Finish".
    pub fn finish_label(mut self, label: impl Into<SharedString>) -> Self {
        self.finish_label = Some(label.into());
        self
    }

    /// Controls whether the popover is open.
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// Whether an uncontrolled popover starts open.
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    /// Keeps Tab and Shift-Tab inside the popover while it is open. The
    /// default is `true`, as Fluent's is.
    pub fn trap_focus(mut self, trap: bool) -> Self {
        self.trap_focus = trap;
        self
    }

    /// Whether Tab is kept inside the popover.
    pub fn is_focus_trapped(&self) -> bool {
        self.trap_focus
    }

    /// Whether a press outside the popover closes it. The default is `true`.
    pub fn overlay_closable(mut self, closable: bool) -> Self {
        self.overlay_closable = closable;
        self
    }

    /// Names the popover for assistive technology. The default is its
    /// title, or the first page's.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Called with the open state the popover would like next: `true` when
    /// its trigger is activated, `false` on Escape, a press outside, the
    /// dismiss button, an action that closes it, and the end of a tour.
    pub fn on_open_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }
}

impl Styled for TeachingPopover {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// The popover's own body: its children are the content under the title.
impl ParentElement for TeachingPopover {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.body.children.extend(elements);
    }
}

/// The colours of a teaching popover's text and glyphs, by appearance.
#[derive(Clone, Copy)]
struct Inks {
    fill: Hsla,
    /// The surface's text, the title's and the content's.
    foreground: Hsla,
    /// The header's text.
    header: Hsla,
    /// The header's glyph and the dismiss button's.
    glyph: Hsla,
    /// A dot's colour: the unselected ones are 30% of it.
    dot: Hsla,
}

impl Inks {
    fn new(theme: &FluentTheme, appearance: TeachingPopoverAppearance) -> Self {
        let c = &theme.colors;
        match appearance {
            TeachingPopoverAppearance::Brand => Self {
                fill: c.brand_background,
                foreground: c.neutral_foreground_on_brand,
                header: c.neutral_foreground_on_brand,
                glyph: c.neutral_foreground_on_brand,
                dot: c.neutral_foreground_on_brand,
            },
            TeachingPopoverAppearance::Default => Self {
                fill: c.neutral_background_1,
                foreground: c.neutral_foreground_1,
                header: c.neutral_foreground_3,
                glyph: c.neutral_foreground_2,
                dot: c.brand_background,
            },
        }
    }
}

impl RenderOnce for TeachingPopover {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.fluent();
        let inks = Inks::new(theme, self.appearance);
        let physical = physical_placement(self.placement, cx);
        let shape = SurfaceShape {
            position: physical,
            arrow: Some(ARROW_HEIGHT_MEDIUM),
            fill: inks.fill,
            stroke: theme.colors.transparent_stroke,
            stroke_width: theme.stroke.thin,
            radius: theme.radius.xlarge,
            tip_radius: theme.radius.small,
            shadow: theme.shadows.shadow_16.clone(),
        };
        let text = theme.typography.body_1;
        let padding = theme.spacing.vertical.l;
        let font_family = theme.font_family.clone();
        let font_features = theme.font_features.clone();
        // Base's Popover flips horizontal anchors itself under RTL, so keep
        // `self.placement` here while `SurfaceShape` and `entrance` use the
        // resolved physical side.
        let anchor = match self.placement {
            SurfacePlacement::Above => Anchor::BottomCenter,
            SurfacePlacement::Below => Anchor::TopCenter,
            SurfacePlacement::Before => Anchor::RightCenter,
            SurfacePlacement::After => Anchor::LeftCenter,
        };

        // Focus goes to the dismiss button when the popover opens, as
        // Fluent's trap sends it to the first thing inside that takes it.
        let dismiss_focus = self.dismissible.then(|| {
            window
                .use_keyed_state(
                    ElementId::from((self.id.clone(), "dismiss-focus")),
                    cx,
                    |_, cx| cx.focus_handle(),
                )
                .read(cx)
                .clone()
        });

        let label = self.label.or_else(|| {
            self.body
                .title
                .clone()
                .or_else(|| self.pages.first().and_then(|page| page.title.clone()))
        });
        let catalogue = TextOverrides::current(cx);
        let content = Content {
            appearance: self.appearance,
            inks,
            header: self.header,
            header_icon: self.header_icon,
            dismiss_focus: dismiss_focus.clone(),
            body: self.body,
            primary: self.primary,
            secondary: self.secondary,
            footer_axis: self.footer_axis,
            pages: self.pages,
            active_page: self.active_page,
            on_page_change: self.on_page_change,
            on_finish: self.on_finish,
            carousel_layout: self.carousel_layout,
            page_count: self.page_count,
            labels: [
                self.previous_label
                    .unwrap_or_else(|| catalogue.label(Msg::Previous, "Previous")),
                self.next_label
                    .unwrap_or_else(|| catalogue.label(Msg::Next, "Next")),
                self.close_label
                    .unwrap_or_else(|| catalogue.label(Msg::Close, "Close")),
                self.finish_label
                    .unwrap_or_else(|| catalogue.label(Msg::Finish, "Finish")),
            ],
        };
        let position = physical;
        let trap_focus = self.trap_focus;
        let refinement = self.style;
        let entrance_id = self.id.clone();

        // Closed while a modal dialog it does not host is open over it.
        let blocked = crate::popover::is_popup_blocked_by_modal(&self.id, window, cx);
        let host_id = self.id.clone();
        // Where the trigger is in the tab order, for Tab out of the
        // surface in a row of a list or a cell of a grid.
        let (opener, marker) =
            crate::row::focus::Opener::after_trigger(self.id.clone(), window, cx);
        let popover = gpui_kit::base::Popover::new(self.id)
            .anchor(anchor)
            // Fluent turns the arrow on after Popover has placed the surface
            // (`useTeachingPopover` sets `withArrow` on the state
            // `usePopover` returns), so the surface is placed as one without
            // an arrow is: touching its trigger, with the arrow over it.
            .offset(px(0.))
            .default_open(self.default_open && !blocked)
            .overlay_closable(self.overlay_closable)
            .when_some(dismiss_focus.as_ref(), |this, handle| {
                this.track_focus(handle)
            })
            .when_some(
                if blocked { Some(false) } else { self.open },
                |this, open| this.open(open),
            )
            .when_some(self.on_open_change, |this, handler| {
                this.on_open_change(move |open, window, cx| handler(open, window, cx))
            })
            .content(move |state, window, cx| {
                let focus_handle = gpui_kit::Focusable::focus_handle(state, cx);
                let close = closer(cx.entity(), window);
                let body = div()
                    .id(part::SURFACE)
                    .when_some(label, |this, label| {
                        this.role(Role::Group).aria_label(label)
                    })
                    .test_support()
                    .flex()
                    .flex_col()
                    .min_w(MIN_WIDTH)
                    .p(padding)
                    .rounded(shape.radius)
                    .border(shape.stroke_width)
                    .border_color(border_on(shape.fill, shape.stroke))
                    .bg(shape.fill)
                    .text_color(inks.foreground)
                    .text_size(text.size)
                    .line_height(text.line_height)
                    .font_family(font_family)
                    .font_features(font_features)
                    .refine_style(&refinement);
                let surface = elevated(
                    shape.clone(),
                    part::ARROW,
                    body,
                    content.into_children(close),
                );
                let surface = opener.popup(surface, &focus_handle);
                let surface = entrance(surface, entrance_id, position, cx);
                let surface = if trap_focus {
                    div()
                        .focus_trap("fluent-teaching-popover-trap", &focus_handle)
                        .child(surface)
                        .into_any_element()
                } else {
                    surface
                };
                crate::layer::in_base_popup(
                    AccessKeySurface::new(&focus_handle, surface)
                        .with_reach(AccessKeyReach::trapping(trap_focus)),
                )
            });
        let popover = match self.trigger {
            Some(trigger) => popover.trigger_with(trigger),
            None => popover,
        };
        let popover = self.trigger_limits.apply(popover, window, cx);
        // As for `Popover`: in a row of its own the popover is as wide as its
        // trigger, so the surface is centred on the trigger.
        // The row carries the popover's id, so that a dialog drawn in the
        // surface is known to be inside this popover.
        self.trigger_limits
            .apply(div().id(host_id).flex().items_start(), window, cx)
            .child(popover)
            .child(marker)
    }
}

/// What closes the popover from inside it: Base's own dismissal, which
/// reports the change and gives focus back to where it was.
fn closer(state: Entity<PopoverState>, window: &Window) -> Close {
    let view = window.current_view();
    Rc::new(move |window, cx| {
        state.update(cx, |state, cx| state.dismiss(window, cx));
        cx.notify(view);
    })
}

/// Everything inside the surface, moved into Base's content builder.
struct Content {
    appearance: TeachingPopoverAppearance,
    inks: Inks,
    header: Option<SharedString>,
    header_icon: Icon,
    dismiss_focus: Option<FocusHandle>,
    body: TeachingPage,
    primary: Option<Action>,
    secondary: Option<Action>,
    footer_axis: Axis,
    pages: Vec<TeachingPage>,
    active_page: usize,
    on_page_change: Option<PageHandler>,
    on_finish: Option<PageHandler>,
    carousel_layout: TeachingCarouselLayout,
    page_count: Option<CountText>,
    /// Previous, next, close and finish.
    labels: [SharedString; 4],
}

impl Content {
    fn into_children(self, close: Close) -> Vec<AnyElement> {
        let mut children = vec![
            Header {
                text: self.header,
                icon: self.header_icon,
                inks: self.inks,
                dismiss_focus: self.dismiss_focus,
                close: close.clone(),
            }
            .into_any_element(),
        ];
        if self.pages.is_empty() {
            children.push(body(self.body, self.inks).into_any_element());
            if let Some(primary) = self.primary {
                children.push(
                    Footer {
                        appearance: self.appearance,
                        primary,
                        secondary: self.secondary,
                        axis: self.footer_axis,
                        close,
                    }
                    .into_any_element(),
                );
            }
            return children;
        }
        let count = self.pages.len();
        let active = self.active_page.min(count - 1);
        let mut pages = self.pages;
        let page = pages.swap_remove(active);
        children.push(body(page, self.inks).into_any_element());
        children.push(
            CarouselFooter {
                appearance: self.appearance,
                inks: self.inks,
                active,
                count,
                on_page_change: self.on_page_change,
                on_finish: self.on_finish,
                layout: self.carousel_layout,
                page_count: self.page_count,
                labels: self.labels,
                close,
            }
            .into_any_element(),
        );
        children
    }
}

/// The header: a glyph, a line of caption text, and the dismiss button at
/// the end.
#[derive(IntoElement)]
struct Header {
    text: Option<SharedString>,
    icon: Icon,
    inks: Inks,
    dismiss_focus: Option<FocusHandle>,
    close: Close,
}

impl RenderOnce for Header {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.fluent();
        let caption = theme.typography.caption_1_strong;
        // The glyph is as tall as the caption's font is: Fluent sizes its
        // box by `fontSizeBase200` and draws the 16px design in it.
        let glyph_edge = caption.size;
        let icon = div()
            .id(part::ICON)
            .test_support()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(glyph_edge)
            .me(theme.spacing.horizontal.xs, cx)
            .child(self.icon.into_svg(glyph_edge, self.inks.glyph));
        let dismiss = self
            .dismiss_focus
            .map(|handle| dismiss_button(theme, self.inks, &handle, self.close, window, cx));
        div()
            .id(part::HEADER)
            .test_support()
            .flex()
            .flex_row_dir(cx)
            .items_center()
            .pb(theme.spacing.vertical.xs)
            .child(icon)
            .when_some(self.text, |this, text| {
                this.child(
                    Text::new(text)
                        .with_role(TextRole::Caption1Strong)
                        .with_color(self.inks.header),
                )
            })
            .when_some(dismiss, |this, dismiss| this.child(dismiss))
    }
}

/// The dismiss button: a 12px cross in a box with padding and a stroke on
/// every side but the end, pushed to the end of the header.
fn dismiss_button(
    theme: &FluentTheme,
    inks: Inks,
    handle: &FocusHandle,
    close: Close,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let rtl = LayoutDirection::global(cx).is_rtl();
    let stroke = theme.stroke.thin;
    let ring = theme.stroke.thick;
    let focused = is_focus_visible(handle, window);
    // Fluent's indicator is an outline with medium corners, and the border
    // turns transparent under it. The outline stands off the border box,
    // which has no stroke at its end.
    let outset = snapped_stroke(window, stroke) + snapped_stroke(window, ring);
    let end = snapped_stroke(window, ring);
    let indicator = focused.then(|| {
        div()
            .absolute()
            .top(-outset)
            .bottom(-outset)
            .inset_s(-outset, cx)
            .inset_e(-end, cx)
            .border(ring)
            .border_color(theme.colors.stroke_focus_2)
            .rounded(theme.radius.medium + ring)
    });
    let border = if focused {
        gpui_kit::transparent_black()
    } else {
        theme.colors.transparent_stroke
    };
    gpui_kit::base::Button::new(part::DISMISS)
        .track_focus(handle)
        .accessibility_label(TextOverrides::current(cx).label(Msg::Dismiss, "Dismiss"))
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .when(rtl, |this| this.mr_auto().border_r(stroke))
        .when(!rtl, |this| this.ml_auto().border_l(stroke))
        .p(theme.spacing.vertical.xs)
        .border_t(stroke)
        .border_b(stroke)
        .border_color(border)
        .cursor_pointer()
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            close(window, cx);
        })
        .child(
            Icon::new(IconName::Dismiss12)
                .into_svg(px(12.), inks.glyph)
                .id(part::DISMISS_GLYPH)
                .test_support(),
        )
        .when_some(indicator, |this, indicator| this.child(indicator))
        .into_any_element()
}

/// A body: the media, the title, and the content under it.
fn body(page: TeachingPage, inks: Inks) -> impl IntoElement {
    BodyView { page, inks }
}

#[derive(IntoElement)]
struct BodyView {
    page: TeachingPage,
    inks: Inks,
}

impl RenderOnce for BodyView {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.fluent();
        let gap = theme.spacing.vertical.m;
        let media = self.page.media.map(|(media, length)| {
            div()
                .id(part::MEDIA)
                .test_support()
                .flex()
                .justify_center()
                .overflow_hidden()
                .w_full()
                .min_w(px(MEDIA_WIDTH))
                .aspect_ratio(MEDIA_WIDTH / length.height())
                .mb(gap)
                .child(media)
        });
        let rtl = LayoutDirection::global(cx).is_rtl();
        let title = self.page.title.map(|title| {
            div()
                .id(part::TITLE)
                .test_support()
                .flex()
                .flex_row_dir(cx)
                .pb(theme.spacing.vertical.s)
                .child(
                    Text::new(title)
                        .with_role(TextRole::Subtitle2)
                        .with_heading_level(2)
                        .with_color(self.inks.foreground),
                )
        });
        div()
            .id(part::BODY)
            .test_support()
            .flex()
            .flex_col()
            .when(rtl, |this| this.text_right())
            .pb(gap)
            .children(media)
            .children(title)
            .children(self.page.children)
    }
}

/// Which of Fluent's button treatments a footer button takes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Treatment {
    /// A primary button.
    Primary,
    /// A secondary button.
    Secondary,
    /// On brand, the footer's primary action and a tour's Next: a secondary
    /// button filled with the foreground on brand, its label in the brand
    /// colour. `edged` is whether its stroke is the secondary one at rest:
    /// the footer's keeps it, a tour's Next has none until hovered.
    OnBrand { edged: bool },
    /// On brand, the footer's secondary action: a primary button with a
    /// stroke in the foreground on brand while it is at rest.
    BrandEdged,
    /// On brand, a tour's Back: an outline button, its label and stroke the
    /// foreground on brand.
    BrandOutline,
}

impl Treatment {
    /// The appearance Fluent builds the button from: the focus indicator is
    /// that appearance's.
    fn appearance(self) -> ButtonAppearance {
        match self {
            Self::Primary | Self::BrandEdged => ButtonAppearance::Primary,
            Self::Secondary | Self::OnBrand { .. } => ButtonAppearance::Secondary,
            Self::BrandOutline => ButtonAppearance::Outline,
        }
    }

    /// Every state's colours: the appearance's, with what the teaching
    /// popover's styles put over them (`useTeachingPopoverFooterStyles`,
    /// `useTeachingPopoverCarouselFooterButtonStyles`).
    fn palette(self, theme: &FluentTheme) -> Palette {
        let c = &theme.colors;
        let mut palette = Palette::new(self.appearance(), false, theme);
        let on_brand = c.neutral_foreground_on_brand;
        let recolour = |facet: &mut Facet, background: Hsla, foreground: Hsla| {
            facet.background = background;
            facet.foreground = foreground;
            facet.glyph = foreground;
        };
        match self {
            Self::Primary | Self::Secondary => {}
            Self::OnBrand { edged } => {
                // Filled with the foreground on brand in every state, its
                // stroke the secondary button's for each.
                let states = [
                    (&mut palette.rest, c.brand_foreground_1, c.neutral_stroke_1),
                    (
                        &mut palette.hover,
                        c.compound_brand_foreground_1_hover,
                        c.neutral_stroke_1_hover,
                    ),
                    (
                        &mut palette.pressed,
                        c.compound_brand_foreground_1_pressed,
                        c.neutral_stroke_1_pressed,
                    ),
                ];
                for (facet, foreground, stroke) in states {
                    recolour(facet, on_brand, foreground);
                    facet.border = border_on(on_brand, stroke);
                }
                if !edged {
                    palette.rest.border = gpui_kit::transparent_black();
                }
            }
            Self::BrandEdged => {
                palette.rest.border = border_on(palette.rest.background, on_brand);
            }
            Self::BrandOutline => {
                // The outline button's own surfaces, which the brand shows
                // through, with the label and the stroke on brand.
                for facet in [&mut palette.rest, &mut palette.hover, &mut palette.pressed] {
                    facet.foreground = on_brand;
                    facet.glyph = on_brand;
                    facet.border = border_on(facet.background, on_brand);
                }
            }
        }
        palette
    }
}

/// A medium, rounded button with a label in one of [`Treatment`]'s colour
/// sets. [`crate::Button`] draws an appearance's own colours; Fluent paints
/// these buttons over them in every state, so they are drawn here, from
/// Base's button, with `Button`'s geometry, label and focus indicator.
#[derive(IntoElement)]
struct FooterButton {
    id: &'static str,
    label: SharedString,
    treatment: Treatment,
    /// Whether it is at least the footer's minimum width, in a row; in a
    /// stack it is as wide as the stack.
    in_row: bool,
    on_click: ClickHandler,
}

impl RenderOnce for FooterButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus_handle = window
            .use_keyed_state(self.id, cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let focus_visible = is_focus_visible(&focus_handle, window);
        let theme = cx.fluent();
        let palette = self.treatment.palette(theme);
        let metrics = Metrics::new(FluentSize::Medium, ButtonShape::Rounded, false, theme);
        let role = TextRole::for_control(FluentSize::Medium);
        let text = role.token(theme);
        let weight = label_weight(None, FluentSize::Medium);
        // `Button`'s indicator: an inset ring over the unpainted border, with
        // a contrasting second ring and a lift on a brand fill, and in high
        // contrast an outline in the transparent stroke role.
        let focus_shadow = match self.treatment.appearance() {
            ButtonAppearance::Primary => {
                let mut shadows = theme.shadows.shadow_2.clone();
                shadows.extend(inner_focus_ring(
                    theme,
                    metrics.border,
                    Some(theme.colors.neutral_foreground_on_brand),
                ));
                shadows
            }
            _ => inner_focus_ring(theme, metrics.border, None),
        };
        let focus_outline = (focus_visible && theme.colors.transparent_stroke.a > 0.).then(|| {
            let width = theme.stroke.thick;
            outline(
                window,
                metrics.border,
                width,
                theme.colors.transparent_stroke,
                metrics.focus_radius + width,
            )
        });
        let on_click = self.on_click;
        let rest = palette.rest;
        let pointer = Hover::of(self.id, window);
        let button = gpui_kit::base::Button::new(self.id)
            .track_focus(&focus_handle)
            // The label below is presentational: this is the button's name.
            .accessibility_label(self.label.clone())
            .relative()
            .h(metrics.height)
            .min_w(metrics.min_width)
            .when(!self.in_row, |this| this.w_full())
            .px(metrics.padding_x)
            .rounded(metrics.radius)
            .border(metrics.border)
            .border_color(rest.border)
            .bg(rest.background)
            .text_color(rest.foreground)
            .text_size(text.size)
            .line_height(text.line_height)
            .font_weight(weight.font_weight(theme))
            .font_family(theme.font_family.clone())
            .font_features(theme.font_features.clone())
            .cursor_pointer()
            .hover_on(pointer.is_on(), |style| {
                style
                    .bg(palette.hover.background)
                    .border_color(palette.hover.border)
                    .text_color(palette.hover.foreground)
            })
            .active(|style| {
                style
                    .bg(palette.pressed.background)
                    .border_color(palette.pressed.border)
                    .text_color(palette.pressed.foreground)
            })
            .focus_visible(|style| {
                style
                    .rounded(metrics.focus_radius)
                    .border_color(gpui_kit::transparent_black())
                    .shadow(focus_shadow)
            })
            .on_click(move |event, window, cx| {
                cx.stop_propagation();
                on_click(event, window, cx);
            })
            .child(
                Text::new(self.label)
                    .presentational(true)
                    .with_id("label")
                    .with_role(role)
                    .with_weight(weight)
                    .truncate(),
            )
            .when_some(focus_outline, |this, outline| this.child(outline));
        pointer.track(button)
    }
}

/// The footer of a popover without pages: the primary action, and the
/// secondary one after it.
#[derive(IntoElement)]
struct Footer {
    appearance: TeachingPopoverAppearance,
    primary: Action,
    secondary: Option<Action>,
    axis: Axis,
    close: Close,
}

impl RenderOnce for Footer {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.fluent();
        let brand = self.appearance == TeachingPopoverAppearance::Brand;
        let in_row = self.axis == Axis::Horizontal;
        // The secondary action closes the popover; without one, the primary
        // does (`useTeachingPopoverFooter`).
        let primary_closes = self.secondary.is_none();
        let button = |id, action: Action, treatment, closes: bool, close: Close| {
            let handler = action.on_click;
            FooterButton {
                id,
                label: action.label,
                treatment,
                in_row,
                on_click: Rc::new(move |event, window, cx| {
                    if let Some(handler) = handler.as_ref() {
                        handler(event, window, cx);
                    }
                    if closes {
                        close(window, cx);
                    }
                }),
            }
        };
        let primary = button(
            part::PRIMARY,
            self.primary,
            if brand {
                Treatment::OnBrand { edged: true }
            } else {
                Treatment::Primary
            },
            primary_closes,
            self.close.clone(),
        );
        let secondary = self.secondary.map(|secondary| {
            button(
                part::SECONDARY,
                secondary,
                if brand {
                    Treatment::BrandEdged
                } else {
                    Treatment::Secondary
                },
                true,
                self.close.clone(),
            )
        });
        div()
            .id(part::FOOTER)
            .test_support()
            .flex()
            .gap(theme.spacing.horizontal.s)
            .pt(theme.spacing.vertical.m)
            .map(|this| match self.axis {
                Axis::Horizontal => this.flex_row_dir(cx).justify_end(),
                Axis::Vertical => this.flex_col(),
            })
            .child(primary)
            .children(secondary)
    }
}

/// The footer of a tour: Back and Next, and the dots or the page count.
#[derive(IntoElement)]
struct CarouselFooter {
    appearance: TeachingPopoverAppearance,
    inks: Inks,
    active: usize,
    count: usize,
    on_page_change: Option<PageHandler>,
    on_finish: Option<PageHandler>,
    layout: TeachingCarouselLayout,
    page_count: Option<CountText>,
    labels: [SharedString; 4],
    close: Close,
}

impl RenderOnce for CarouselFooter {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let gap = cx.fluent().spacing.horizontal.s;
        let brand = self.appearance == TeachingPopoverAppearance::Brand;
        let [previous_label, next_label, close_label, finish_label] = self.labels;
        let (active, count) = (self.active, self.count);
        let first = active == 0;
        let last = active + 1 == count;

        // A step either way: another page, or the end of the tour.
        let step = |forward: bool| -> ClickHandler {
            let on_page_change = self.on_page_change.clone();
            let on_finish = self.on_finish.clone();
            let close = self.close.clone();
            let ends = if forward { last } else { first };
            Rc::new(move |_, window, cx| {
                if ends {
                    if let Some(on_finish) = on_finish.as_ref() {
                        on_finish(&active, window, cx);
                    }
                    close(window, cx);
                } else if let Some(on_page_change) = on_page_change.as_ref() {
                    let page = if forward { active + 1 } else { active - 1 };
                    on_page_change(&page, window, cx);
                }
            })
        };
        let previous = FooterButton {
            id: part::PREVIOUS,
            label: if first { close_label } else { previous_label },
            treatment: if brand {
                Treatment::BrandOutline
            } else {
                Treatment::Secondary
            },
            in_row: true,
            on_click: step(false),
        };
        let next = FooterButton {
            id: part::NEXT,
            label: if last { finish_label } else { next_label },
            treatment: if brand {
                Treatment::OnBrand { edged: false }
            } else {
                Treatment::Primary
            },
            in_row: true,
            on_click: step(true),
        };
        let indicator = match self.page_count {
            Some(text) => div()
                .id(part::PAGE_COUNT)
                .test_support()
                .flex()
                .items_center()
                .justify_center()
                .child(text(active + 1, count))
                .into_any_element(),
            None => dots(self.inks, active, count, self.on_page_change, cx),
        };
        let rtl = LayoutDirection::global(cx).is_rtl();
        let row = div()
            .id(part::CAROUSEL_FOOTER)
            .test_support()
            .flex()
            .flex_row_dir(cx)
            .gap(gap);
        match self.layout {
            TeachingCarouselLayout::Centered => row
                .justify_between()
                .child(previous)
                .child(indicator)
                .child(next),
            TeachingCarouselLayout::Offset => row
                .child(
                    div()
                        .flex()
                        .when(rtl, |this| this.ml_auto())
                        .when(!rtl, |this| this.mr_auto())
                        .child(indicator),
                )
                .child(previous)
                .child(next),
        }
    }
}

/// The row of dots: a tab list of one tab a page, the page shown selected.
fn dots(
    inks: Inks,
    active: usize,
    count: usize,
    on_page_change: Option<PageHandler>,
    cx: &App,
) -> AnyElement {
    let gap = cx.fluent().spacing.horizontal.xs;
    let tabs = (0..count).map(|page| Dot {
        page,
        count,
        selected: page == active,
        inks,
        on_page_change: on_page_change.clone(),
    });
    div()
        .id(part::NAV)
        .test_support()
        .flex()
        .items_center()
        .justify_center()
        .child(
            Tabs::new("fluent-teaching-pages")
                .flex()
                .flex_row_dir(cx)
                .items_center()
                .gap(gap)
                .children(tabs),
        )
        .into_any_element()
}

/// One dot: a tab of the row, the page shown selected.
///
/// It renders as the `Tab` it builds, so its render runs in the scope the
/// `Tab` keeps its focus handle in, and finds it there: the indicator is a
/// child of the tab, so it needs to know when the tab has keyboard focus.
/// `TabList`'s tabs are built the same way.
#[derive(IntoElement)]
struct Dot {
    page: usize,
    count: usize,
    selected: bool,
    inks: Inks,
    on_page_change: Option<PageHandler>,
}

impl RenderOnce for Dot {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            page,
            count,
            selected,
            inks,
            on_page_change,
        } = self;
        let id = ElementId::from(("fluent-teaching-page", page));
        let focused = is_focus_visible(&tab_focus_handle(&id, window, cx), window);
        let theme = cx.fluent();
        let edge = px(8.);
        let ring = theme.stroke.thick;
        let radius = theme.radius.medium;
        // Fluent's dot is 8px round, or 16 by 8 with 4px corners when it is
        // the page shown; the others are 30% of its colour.
        let dot = div()
            .id(part::DOT)
            .test_support()
            .h(edge)
            .w(if selected { edge * 2. } else { edge })
            .rounded(radius)
            .bg(if selected {
                inks.dot
            } else {
                inks.dot.opacity(0.3)
            });
        // The indicator is an outline with medium corners round the dot.
        let indicator = focused.then(|| {
            outline(
                window,
                px(0.),
                ring,
                theme.colors.stroke_focus_2,
                radius + ring,
            )
        });
        Tab::new(id)
            .selected(selected)
            .set_position(page + 1, count)
            .accessibility_label(
                TextOverrides::current(cx)
                    .get(Msg::Page(page + 1), || format!("Page {}", page + 1).into()),
            )
            .relative()
            .cursor_pointer()
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                if let Some(on_page_change) = on_page_change.as_ref() {
                    on_page_change(&page, window, cx);
                }
            })
            .child(dot)
            .children(indicator)
    }
}

/// The focus handle Base's `Tab` with element id `id` keeps, found where
/// Base keys it: below the `Tab` type's name, in the scope GPUI renders a
/// stateless component's subtree in. The dot's indicator is a child
/// element, so it needs to know when the tab has keyboard focus.
fn tab_focus_handle(id: &ElementId, window: &mut Window, cx: &mut App) -> FocusHandle {
    window.with_id(ElementId::from(std::any::type_name::<Tab>()), |window| {
        window
            .use_keyed_state(id.clone(), cx, |_, cx| cx.focus_handle().tab_stop(false))
            .read(cx)
            .clone()
    })
}
