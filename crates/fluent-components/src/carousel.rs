//! Fluent 2's Carousel: a row of cards that shows one page of them at a
//! time, with a navigation of dots and previous and next buttons under it or
//! over it.
//!
//! The page shown is the application's: the carousel draws the page
//! [`Carousel::active_index`] names and calls
//! [`Carousel::on_active_index_change`] with the page a person asks for, by
//! a dot, by the previous and next buttons, by dragging, or when autoplay
//! moves on. The autoplay toggle is the application's too
//! ([`Carousel::autoplay`] and [`Carousel::on_autoplay_change`]).
//!
//! The keyboard is Fluent's: the dots are one tab stop, the selected one;
//! Left and Right move focus between them without changing the page, and
//! stop at the first and the last; Enter or Space shows the focused dot's
//! page. The previous and next buttons are tab stops of their own, and are
//! disabled at the ends of a carousel that is not circular.
//!
//! The slide is drawn by moving the row of cards, which GPUI lays out as a
//! flex row: there is no transform for a laid-out element, so the row is
//! offset by its `left` inset, and in a circular carousel each card is moved
//! by the length of the row to whichever side of the page it comes from.
//! The dots are Base's [`Tabs`](gpui_kit::base::Tabs) and
//! [`Tab`](gpui_kit::base::Tab), which give the tablist its roles and its
//! roving focus.

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use fluent_assets::IconName;
use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::base::motion::{Easing, Transition, transition};
use gpui_kit::base::{LayoutDirection, LogicalStyledExt as _, StyledExt as _, TestSupportExt as _};
use gpui_kit::{
    AnyElement, App, Axis, Bounds, Element, ElementId, Entity, EntityId, FocusHandle,
    GlobalElementId, ImageSource, InspectorElementId, InteractiveElement as _, IntoElement,
    KeyDownEvent, LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ObjectFit,
    ParentElement, Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, StyledImage as _, Subscription, Task, Window, canvas, div, img,
    prelude::FluentBuilder as _, px,
};
use smallvec::SmallVec;

use crate::focus::is_focus_visible;
use crate::pointer::{GroupPressStyle as _, Hover};
use crate::{Button, Icon, Sizable as _};

/// The element ids of a carousel's parts, below the carousel's own id.
///
/// With `test-support` each part is observed under its id, so a UI test or
/// the reference suite can find the box it was laid out at. The names the
/// reference measures each part under are given with it.
pub mod part {
    use gpui_kit::ElementId;

    /// The box the page is shown in: `viewport`.
    pub const VIEWPORT: &str = "fluent-carousel-viewport";
    /// The row of cards, which moves: `slider`.
    pub const SLIDER: &str = "fluent-carousel-slider";
    /// A card, as [`card`] names it: `card<n>`.
    pub const CARD: &str = "fluent-carousel-card";
    /// The row of the autoplay toggle, the buttons and the dots:
    /// `navContainer`.
    pub const NAV_CONTAINER: &str = "fluent-carousel-nav-container";
    /// The dots, on their pill: `nav`.
    pub const NAV: &str = "fluent-carousel-nav";
    /// The tablist of the dots, inside the pill.
    pub const TABLIST: &str = "fluent-carousel-tablist";
    /// A dot or an image dot, as [`dot`] names it: `dot<n>`.
    pub const DOT: &str = "fluent-carousel-dot";
    /// The dot an unselected or selected dot draws, its button's `::after`.
    pub const DOT_MARK: &str = "fluent-carousel-dot-mark";
    /// The picture of an image dot, as [`thumbnail`] names it: `thumb<n>`.
    pub const THUMBNAIL: &str = "fluent-carousel-thumbnail";
    /// The autoplay toggle: `autoplay`. Its glyph is the button's
    /// [`crate::button::part::ICON`].
    pub const AUTOPLAY: &str = "fluent-carousel-autoplay";
    /// The previous button: `prev`.
    pub const PREV: &str = "fluent-carousel-prev";
    /// The next button: `next`.
    pub const NEXT: &str = "fluent-carousel-next";
    /// The status that announces the page shown.
    pub const ANNOUNCEMENT: &str = "fluent-carousel-announcement";

    /// The element id of the card at `index`, counted from 1.
    pub fn card(index: usize) -> ElementId {
        ElementId::named_usize(CARD, index)
    }

    /// The element id of the dot at `index`, counted from 1.
    pub fn dot(index: usize) -> ElementId {
        ElementId::named_usize(DOT, index)
    }

    /// The element id of the picture of the image dot at `index`, counted
    /// from 1.
    pub fn thumbnail(index: usize) -> ElementId {
        ElementId::named_usize(THUMBNAIL, index)
    }
}

/// How the cards are drawn: Fluent's `appearance`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CarouselAppearance {
    /// Cards flat on the page, the default.
    #[default]
    Flat,
    /// Rounded cards with a shadow, apart from each other, the carousel
    /// keeping room round them for the shadow.
    Elevated,
}

/// Where the autoplay toggle, the buttons and the dots go: Fluent's
/// `CarouselNavContainer` `layout`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CarouselNavLayout {
    /// A centred row under the cards, the default.
    #[default]
    Inline,
    /// Under the cards, the previous button at the start and next at the
    /// end.
    InlineWide,
    /// A centred row over the bottom of the cards.
    Overlay,
    /// Over the bottom of the cards, the previous button at the start and
    /// next at the end.
    OverlayWide,
    /// The buttons over the middle of each side, the dots over the bottom.
    OverlayExpanded,
}

impl CarouselNavLayout {
    fn is_overlay(self) -> bool {
        matches!(
            self,
            Self::Overlay | Self::OverlayWide | Self::OverlayExpanded
        )
    }

    fn is_wide(self) -> bool {
        matches!(self, Self::InlineWide | Self::OverlayWide)
    }
}

/// Where a page's cards sit in the carousel: Fluent's `align`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CarouselAlign {
    /// At the start.
    Start,
    /// In the middle, the default.
    #[default]
    Center,
    /// At the end.
    End,
}

/// How the carousel moves from page to page: Fluent's `motion`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CarouselMotion {
    /// The cards slide, the default.
    #[default]
    Slide,
    /// One page fades into the next where it is.
    Fade,
}

/// How the dots are coloured: Fluent's `CarouselNav` `appearance`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CarouselNavAppearance {
    /// Dots in the foreground colour, the default.
    #[default]
    Neutral,
    /// The selected dot, and a dot under the pointer, in the brand colour.
    Brand,
}

/// One card of a [`Carousel`]: Fluent's `CarouselCard`.
///
/// A card is as wide as the carousel, or, [`auto_size`](Self::auto_size),
/// as wide as what is in it. Its own styles, applied last, can give it a
/// height or padding as Fluent's stories give theirs.
#[must_use]
pub struct CarouselCard {
    children: SmallVec<[AnyElement; 2]>,
    auto_size: bool,
    accessibility_label: Option<SharedString>,
    style: StyleRefinement,
}

impl CarouselCard {
    /// An empty card as wide as the carousel.
    pub fn new() -> Self {
        Self {
            children: SmallVec::new(),
            auto_size: false,
            accessibility_label: None,
            style: StyleRefinement::default(),
        }
    }

    /// Makes the card as wide as what is in it, never wider than the
    /// carousel.
    pub fn auto_size(mut self, auto_size: bool) -> Self {
        self.auto_size = auto_size;
        self
    }

    /// What assistive technology calls the card, such as "2 of 6".
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Whether the card is as wide as what is in it.
    pub fn is_auto_size(&self) -> bool {
        self.auto_size
    }
}

impl Default for CarouselCard {
    fn default() -> Self {
        Self::new()
    }
}

impl ParentElement for CarouselCard {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for CarouselCard {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

type IndexHandler = Rc<dyn Fn(&usize, &mut Window, &mut App)>;
type ToggleHandler = Rc<dyn Fn(&bool, &mut Window, &mut App)>;
type Labeller = Rc<dyn Fn(usize, usize) -> SharedString>;

/// The name of the dot of page `index` (from 0) of `count`, unless the
/// application gives another.
fn default_dot_label(index: usize, count: usize) -> SharedString {
    format!("{} of {count}", index + 1).into()
}

/// The dots of a carousel, one a page, on their pill: Fluent's
/// `CarouselNav` with a `CarouselNavButton` or a `CarouselNavImageButton`
/// for each page.
///
/// A [`Carousel`] draws its own. This one is for a navigation shown apart
/// from the cards, whose page is the application's as a carousel's is.
#[derive(IntoElement)]
#[must_use]
pub struct CarouselNav {
    id: ElementId,
    count: usize,
    active: usize,
    appearance: CarouselNavAppearance,
    thumbnails: Vec<ImageSource>,
    labels: Option<Labeller>,
    on_select: Option<IndexHandler>,
    style: StyleRefinement,
}

impl CarouselNav {
    /// A navigation of `count` dots, the first selected.
    pub fn new(id: impl Into<ElementId>, count: usize) -> Self {
        Self {
            id: id.into(),
            count,
            active: 0,
            appearance: CarouselNavAppearance::default(),
            thumbnails: Vec::new(),
            labels: None,
            on_select: None,
            style: StyleRefinement::default(),
        }
    }

    /// The selected dot, from 0.
    pub fn active_index(mut self, index: usize) -> Self {
        self.active = index;
        self
    }

    /// Sets how the dots are coloured.
    pub fn with_appearance(mut self, appearance: CarouselNavAppearance) -> Self {
        self.appearance = appearance;
        self
    }

    /// Shows a picture for each page in place of its dot, in page order:
    /// Fluent's `CarouselNavImageButton`.
    pub fn thumbnails(
        mut self,
        pictures: impl IntoIterator<Item = impl Into<ImageSource>>,
    ) -> Self {
        self.thumbnails = pictures.into_iter().map(Into::into).collect();
        self
    }

    /// What assistive technology calls each dot, given its page from 0 and
    /// the number of pages. The default is "2 of 5".
    pub fn dot_label(mut self, label: impl Fn(usize, usize) -> SharedString + 'static) -> Self {
        self.labels = Some(Rc::new(label));
        self
    }

    /// Called with the page of the dot a person picks, the selected one
    /// included. The navigation does not change its selection itself.
    pub fn on_select(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    /// The number of dots.
    pub fn count(&self) -> usize {
        self.count
    }

    /// The selected dot, from 0.
    pub fn selected_index(&self) -> usize {
        self.active
    }

    /// How the dots are coloured.
    pub fn appearance(&self) -> CarouselNavAppearance {
        self.appearance
    }
}

impl Styled for CarouselNav {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for CarouselNav {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.fluent();
        let labels = self.labels.unwrap_or_else(|| Rc::new(default_dot_label));
        let count = self.count;
        let dots = (0..count).map(|index| Dot {
            index,
            count,
            selected: index == self.active,
            appearance: self.appearance,
            thumbnail: self.thumbnails.get(index).cloned(),
            label: labels(index, count),
            on_select: self.on_select.clone(),
        });
        // Base's tablist is not an element of its own that can be observed,
        // so the pill round it is.
        div()
            .id(self.id)
            .test_support()
            .map(crate::row::block_row_keys)
            .flex()
            .flex_none()
            .rounded(theme.radius.xlarge)
            .bg(theme.colors.neutral_background_alpha)
            .child(
                gpui_kit::base::Tabs::new(part::TABLIST)
                    .when(count == 0, |this| this.aria_size_of_set(0))
                    .axis(Axis::Horizontal)
                    .flex()
                    .flex_row_dir(cx)
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .children(dots),
            )
            .refine_style(&self.style)
    }
}

/// The group the parts of a dot follow a press by. The pointer's place is
/// the dot's one [`Hover`] answer.
const DOT_GROUP: &str = "fluent-carousel-dot";

/// One dot: Base's `Tab`, drawn as Fluent's `CarouselNavButton` or
/// `CarouselNavImageButton`.
///
/// A component of its own, whose root is Base's `Tab`, so that it can find
/// the tab's focus handle: see [`tab_focus_handle`].
#[derive(IntoElement)]
struct Dot {
    index: usize,
    count: usize,
    selected: bool,
    appearance: CarouselNavAppearance,
    thumbnail: Option<ImageSource>,
    label: SharedString,
    on_select: Option<IndexHandler>,
}

/// The focus handle Base's `Tab` with element id `id` keeps.
///
/// Base's `Tab` keys its focus handle by the tab's id, in the scope GPUI
/// renders a stateless component's subtree in: below its type name. Called
/// from a component whose root is that `Tab`, the scope is this one with
/// `Tab`'s type name pushed, and reading the same keyed state there finds
/// Base's handle (as `tablist.rs` does for its tabs).
fn tab_focus_handle(id: &ElementId, window: &mut Window, cx: &mut App) -> FocusHandle {
    window.with_id(
        ElementId::from(std::any::type_name::<gpui_kit::base::Tab>()),
        |window| {
            window
                .use_keyed_state(id.clone(), cx, |_, cx| cx.focus_handle().tab_stop(false))
                .read(cx)
                .clone()
        },
    )
}

/// What a dot draws in one pointer state: its colour and its opacity.
#[derive(Clone, Copy)]
struct Mark {
    color: gpui_kit::Hsla,
    opacity: f32,
}

/// The dot's mark at rest, hovered and pressed (react-carousel
/// `useCarouselNavButtonStyles`): one colour at three opacities, or, in the
/// brand appearance, the brand's three colours.
fn marks(theme: &FluentTheme, appearance: CarouselNavAppearance, selected: bool) -> [Mark; 3] {
    let c = &theme.colors;
    let neutral = c.neutral_foreground_1;
    let mark = |color, opacity| Mark { color, opacity };
    match (appearance, selected) {
        (CarouselNavAppearance::Neutral, false) => {
            [mark(neutral, 0.6), mark(neutral, 0.75), mark(neutral, 1.)]
        }
        // A press makes a selected dot lighter.
        (CarouselNavAppearance::Neutral, true) => {
            [mark(neutral, 1.), mark(neutral, 0.75), mark(neutral, 0.65)]
        }
        (CarouselNavAppearance::Brand, true) => [
            mark(c.compound_brand_background, 1.),
            mark(c.compound_brand_background_hover, 1.),
            mark(c.compound_brand_background_pressed, 1.),
        ],
        // Neutral at rest, the brand's under the pointer, at the neutral
        // opacities.
        (CarouselNavAppearance::Brand, false) => [
            mark(neutral, 0.6),
            mark(c.compound_brand_background_hover, 0.75),
            mark(c.compound_brand_background_pressed, 1.),
        ],
        #[allow(unreachable_patterns)]
        _ => [mark(neutral, 0.6), mark(neutral, 0.75), mark(neutral, 1.)],
    }
}

/// An image dot's picture: 40px, 48px when selected (react-carousel
/// `useCarouselNavImageButtonStyles`, `imageButtonSize` and
/// `selectedImageButtonSize`).
const THUMBNAIL_EDGE: f32 = 40.;
const SELECTED_THUMBNAIL_EDGE: f32 = 48.;

/// The border Chromium gives a `<button>`, which Fluent's image dot keeps,
/// since it sets the border's colour and not its width. It is transparent
/// but in high contrast, and makes the dot 4px larger than its picture.
const THUMBNAIL_BORDER: f32 = 2.;

impl RenderOnce for Dot {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = part::dot(self.index + 1);
        let focus_visible = is_focus_visible(&tab_focus_handle(&id, window, cx), window);
        let theme = cx.fluent();
        let pointer = Hover::of(id.clone(), window);
        let hovered = pointer.is_on();
        let index = self.index;
        let count = self.count;

        // Fluent's dots are an arrow group that does not wrap
        // (`useArrowNavigationGroup({ circular: false })`), where Base's
        // tablist wraps: a key that would leave either end stops at the dot.
        let at_end = move |event: &KeyDownEvent, _: &mut Window, cx: &mut App| {
            if event.keystroke.modifiers.modified() {
                return;
            }
            let rtl = LayoutDirection::global(cx).is_rtl();
            let (back, forward) = if rtl {
                ("right", "left")
            } else {
                ("left", "right")
            };
            let key = event.keystroke.key.as_str();
            if (key == back && index == 0) || (key == forward && index + 1 == count) {
                cx.stop_propagation();
            }
        };

        let tab = gpui_kit::base::Tab::new(id)
            .selected(self.selected)
            .set_position(index + 1, count)
            .accessibility_label(self.label)
            .group(DOT_GROUP)
            .relative()
            .flex_none()
            .cursor_pointer()
            .on_key_down(at_end)
            .when_some(self.on_select, |tab, handler| {
                // Base's tab stops the press that begins a click, so a
                // clickable parent of the carousel does not hear it too.
                tab.on_click(move |_, window, cx| handler(&index, window, cx))
            });

        let dot = match self.thumbnail {
            Some(picture) => {
                let edge = px(if self.selected {
                    SELECTED_THUMBNAIL_EDGE
                } else {
                    THUMBNAIL_EDGE
                });
                let border = px(THUMBNAIL_BORDER);
                tab.size(edge + border * 2.)
                    .mx(theme.spacing.horizontal.xs)
                    .border(border)
                    .border_color(if focus_visible {
                        theme.colors.stroke_focus_2
                    } else {
                        theme.colors.transparent_stroke
                    })
                    .rounded(theme.radius.small)
                    .overflow_hidden()
                    .child(
                        div()
                            .id(part::thumbnail(index + 1))
                            .test_support()
                            .flex_none()
                            .size(edge)
                            .child(
                                img(picture)
                                    .size_full()
                                    .object_fit(ObjectFit::Fill)
                                    .rounded(theme.radius.small),
                            ),
                    )
            }
            None => {
                let [rest, hover, pressed] = marks(theme, self.appearance, self.selected);
                let spacing = &theme.spacing;
                // A selected dot is a pill twice as wide, and its button's
                // side padding halves, so the button keeps its width.
                let (width, padding_x, radius) = if self.selected {
                    // `borderRadius: '4px'` is a literal in Fluent.
                    (spacing.horizontal.l, spacing.horizontal.xs, px(4.))
                } else {
                    (
                        spacing.horizontal.s,
                        spacing.horizontal.s,
                        theme.radius.circular,
                    )
                };
                let thick = theme.stroke.thick;
                tab.px(padding_x)
                    .py(spacing.vertical.s)
                    // Focus is a border inside a box that grows by it, and
                    // a margin of as much again outside takes it back out of
                    // the layout: the dot does not move.
                    .when(focus_visible, |tab| {
                        tab.border(thick)
                            .border_color(theme.colors.stroke_focus_2)
                            .rounded(theme.radius.medium)
                            .m(-thick)
                    })
                    .child(
                        div()
                            .id(part::DOT_MARK)
                            .test_support()
                            .flex_none()
                            .w(width)
                            .h(spacing.vertical.s)
                            .rounded(radius)
                            .map(|mark| {
                                let look = if hovered { hover } else { rest };
                                mark.bg(look.color).opacity(look.opacity)
                            })
                            .group_pressed(DOT_GROUP, move |style| {
                                style.bg(pressed.color).opacity(pressed.opacity)
                            }),
                    )
            }
        };
        pointer.track(dot)
    }
}

/// Offscreen children still determine the width and height of the strip.
/// Skip prepaint and paint to exclude their accessibility nodes, hitboxes
/// and Tab stops.
struct MeasureOnly(AnyElement);

impl Element for MeasureOnly {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.0.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Rotation {
    page: usize,
    pages: usize,
    interval: Duration,
}

/// What a carousel keeps across frames.
#[derive(Default)]
struct TrackState {
    /// The carousel's width and each card's, from the last frame.
    measured: Measured,
    /// The measurement the last frame was laid out by. When it changes, the
    /// row moves to its new place at once rather than sliding there.
    laid_out: Option<Measured>,
    /// Where the row was last sent: the start of the page shown, along the
    /// row unrolled, so that a circular carousel keeps going the way it
    /// went.
    location: Option<f32>,
    /// The pointer dragging the row, if it is.
    drag: Option<Drag>,
    /// Whether the pointer is over the cards, which holds autoplay.
    hovered: bool,
    /// The page autoplay is waiting on, and its timer.
    autoplay: Option<(Rotation, Task<()>)>,
    /// Keep the stop latched even if the caller leaves autoplay enabled.
    stopped: bool,
    rotating: bool,
    /// A keyboard restart applies only to this visit to the carousel.
    restarted: bool,
    on_autoplay_change: Option<ToggleHandler>,
    _focus: Option<(Subscription, Subscription)>,
    card_focus: Vec<FocusHandle>,
}

impl TrackState {
    fn stop_for_keyboard(&mut self, view: EntityId, window: &mut Window, cx: &mut App) {
        if !self.rotating || self.stopped || self.restarted || !window.last_input_was_keyboard() {
            return;
        }
        self.autoplay = None;
        self.stopped = true;
        let changed = self.on_autoplay_change.clone();
        window.defer(cx, move |window, cx| {
            if let Some(changed) = changed {
                changed(&false, window, cx);
            }
            cx.notify(view);
        });
    }
}

/// The widths a carousel is laid out by.
#[derive(Clone, Debug, Default, PartialEq)]
struct Measured {
    viewport: f32,
    cards: Vec<f32>,
}

/// A drag of the row: where the pointer went down, and how far it has gone.
#[derive(Clone, Copy, Debug)]
struct Drag {
    start: f32,
    delta: f32,
}

/// The pages of a carousel and where each is, worked out from the widths of
/// its cards as embla works them out (`slidesToScroll`, `align`,
/// `containScroll`).
struct Track {
    /// The cards of each page.
    pages: Vec<std::ops::Range<usize>>,
    /// Where each card starts along the row.
    starts: Vec<f32>,
    /// Where the row is moved to for each page: the distance from the
    /// row's start to the carousel's.
    snaps: Vec<f32>,
    /// The length of the row and one gap: how far a card moves to come
    /// round again in a circular carousel.
    period: f32,
    /// Whether the carousel goes round: it is circular and the row is long
    /// enough to fill the carousel from either side.
    loops: bool,
}

impl Track {
    fn new(
        measured: &Measured,
        count: usize,
        gap: f32,
        group_size: Option<usize>,
        align: CarouselAlign,
        whitespace: bool,
        circular: bool,
    ) -> Self {
        let known = measured.viewport > 0. && measured.cards.len() == count;
        let widths: Vec<f32> = if known {
            measured.cards.clone()
        } else {
            vec![measured.viewport; count]
        };
        let viewport = measured.viewport;
        let mut starts = Vec::with_capacity(count);
        let mut at = 0.;
        for width in &widths {
            starts.push(at);
            at += width + gap;
        }
        let content = (at - gap).max(0.);
        let period = at;

        let mut pages = Vec::new();
        match group_size {
            Some(size) => {
                let size = size.max(1);
                let mut first = 0;
                while first < count {
                    let last = (first + size).min(count);
                    pages.push(first..last);
                    first = last;
                }
            }
            None => {
                // As many cards as fit, each page starting a new one.
                let mut first = 0;
                while first < count {
                    let mut last = first + 1;
                    while known
                        && last < count
                        && starts[last] + widths[last] - starts[first] <= viewport + 0.5
                    {
                        last += 1;
                    }
                    pages.push(first..last);
                    first = last;
                }
            }
        }

        let widest = widths.iter().copied().fold(0., f32::max);
        let loops = circular && pages.len() > 1 && period >= viewport + widest;
        let snaps = pages
            .iter()
            .map(|page| {
                let start = starts[page.start];
                let end = starts[page.end - 1] + widths[page.end - 1];
                let snap = match align {
                    CarouselAlign::Start => start,
                    CarouselAlign::Center => (start + end - viewport) / 2.,
                    CarouselAlign::End => end - viewport,
                };
                if loops || whitespace || !known {
                    if known { snap } else { 0. }
                } else {
                    // Kept within the row, every page kept
                    // (`containScroll: 'keepSnaps'`).
                    snap.clamp(0., (content - viewport).max(0.))
                }
            })
            .collect();
        Self {
            pages,
            starts,
            snaps,
            period,
            loops,
        }
    }

    fn page_of(&self, card: usize) -> usize {
        self.pages
            .iter()
            .position(|page| page.contains(&card))
            .unwrap_or(0)
    }

    /// The page whose place is nearest `location`, along the row unrolled.
    fn nearest(&self, location: f32) -> usize {
        let distance = |snap: f32| {
            if self.loops && self.period > 0. {
                let off = (location - snap).rem_euclid(self.period);
                off.min(self.period - off)
            } else {
                (location - snap).abs()
            }
        };
        (0..self.snaps.len())
            .min_by(|&a, &b| distance(self.snaps[a]).total_cmp(&distance(self.snaps[b])))
            .unwrap_or(0)
    }
}

/// A carousel of cards: Fluent's `Carousel` with its `CarouselViewport`,
/// `CarouselSlider` and `CarouselNavContainer`.
///
/// The page shown is the application's, as [`active_index`] names it, and
/// so is autoplay's toggle.
///
/// [`active_index`]: Carousel::active_index
#[derive(IntoElement)]
#[must_use]
pub struct Carousel {
    id: ElementId,
    cards: Vec<CarouselCard>,
    active: usize,
    appearance: CarouselAppearance,
    nav_layout: CarouselNavLayout,
    nav_appearance: CarouselNavAppearance,
    thumbnails: Vec<ImageSource>,
    align: CarouselAlign,
    whitespace: bool,
    circular: bool,
    group_size: Option<usize>,
    draggable: bool,
    motion: CarouselMotion,
    autoplay: Option<bool>,
    autoplay_interval: Duration,
    accessibility_label: Option<SharedString>,
    dot_labels: Option<Labeller>,
    prev_label: SharedString,
    next_label: SharedString,
    autoplay_label: SharedString,
    announcement: Option<Labeller>,
    viewport_margin_bottom: Option<Pixels>,
    on_active_index_change: Option<IndexHandler>,
    on_autoplay_change: Option<ToggleHandler>,
    style: StyleRefinement,
}

impl Carousel {
    /// An empty carousel showing its first page, its dots and buttons under
    /// it.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            cards: Vec::new(),
            active: 0,
            appearance: CarouselAppearance::default(),
            nav_layout: CarouselNavLayout::default(),
            nav_appearance: CarouselNavAppearance::default(),
            thumbnails: Vec::new(),
            align: CarouselAlign::default(),
            whitespace: false,
            circular: false,
            group_size: None,
            draggable: false,
            motion: CarouselMotion::default(),
            autoplay: None,
            autoplay_interval: Duration::from_millis(4000),
            accessibility_label: None,
            dot_labels: None,
            prev_label: "Previous page".into(),
            next_label: "Next page".into(),
            autoplay_label: "Autoplay".into(),
            announcement: None,
            viewport_margin_bottom: None,
            on_active_index_change: None,
            on_autoplay_change: None,
            style: StyleRefinement::default(),
        }
    }

    /// Adds a card after the others.
    pub fn card(mut self, card: CarouselCard) -> Self {
        self.cards.push(card);
        self
    }

    /// Adds cards after the others.
    pub fn cards(mut self, cards: impl IntoIterator<Item = CarouselCard>) -> Self {
        self.cards.extend(cards);
        self
    }

    /// The page shown, from 0.
    pub fn active_index(mut self, index: usize) -> Self {
        self.active = index;
        self
    }

    /// Called with the page a person asks for, by a dot, a button or a drag,
    /// or that autoplay moves on to. The carousel does not change its page
    /// itself.
    pub fn on_active_index_change(
        mut self,
        handler: impl Fn(&usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_active_index_change = Some(Rc::new(handler));
        self
    }

    /// Sets how the cards are drawn.
    pub fn with_appearance(mut self, appearance: CarouselAppearance) -> Self {
        self.appearance = appearance;
        self
    }

    /// Sets where the autoplay toggle, the buttons and the dots go.
    pub fn with_nav_layout(mut self, layout: CarouselNavLayout) -> Self {
        self.nav_layout = layout;
        self
    }

    /// Sets how the dots are coloured.
    pub fn with_nav_appearance(mut self, appearance: CarouselNavAppearance) -> Self {
        self.nav_appearance = appearance;
        self
    }

    /// Shows a picture for each page in place of its dot, in page order.
    pub fn thumbnails(
        mut self,
        pictures: impl IntoIterator<Item = impl Into<ImageSource>>,
    ) -> Self {
        self.thumbnails = pictures.into_iter().map(Into::into).collect();
        self
    }

    /// Sets where a page's cards sit in the carousel.
    pub fn with_align(mut self, align: CarouselAlign) -> Self {
        self.align = align;
        self
    }

    /// Lets the first and last pages leave room before or after them, so
    /// that every page sits where [`with_align`](Self::with_align) says.
    /// Without it a page is kept within the row of cards.
    pub fn whitespace(mut self, whitespace: bool) -> Self {
        self.whitespace = whitespace;
        self
    }

    /// Makes the carousel go round: the last page comes before the first.
    pub fn circular(mut self, circular: bool) -> Self {
        self.circular = circular;
        self
    }

    /// Makes each page `size` cards. Without it a page is as many cards as
    /// fit in the carousel, as Fluent's `groupSize="auto"` makes it.
    pub fn group_size(mut self, size: usize) -> Self {
        self.group_size = Some(size);
        self
    }

    /// Lets the pointer drag the cards from page to page.
    pub fn draggable(mut self, draggable: bool) -> Self {
        self.draggable = draggable;
        self
    }

    /// Sets how the carousel moves from page to page.
    pub fn with_motion(mut self, motion: CarouselMotion) -> Self {
        self.motion = motion;
        self
    }

    /// Show the toggle and request the next page every
    /// [`autoplay_interval`](Self::autoplay_interval) while playing.
    /// Hover pauses rotation. Keyboard entry stops it until restarted.
    pub fn autoplay(mut self, playing: bool) -> Self {
        self.autoplay = Some(playing);
        self
    }

    /// How long autoplay shows each page: 4 seconds by default.
    pub fn autoplay_interval(mut self, interval: Duration) -> Self {
        self.autoplay_interval = interval;
        self
    }

    /// Called when the toggle changes or keyboard focus enters a playing
    /// carousel. Store the supplied value so leaving focus keeps it stopped.
    pub fn on_autoplay_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_autoplay_change = Some(Rc::new(handler));
        self
    }

    /// What assistive technology calls the carousel, such as "Featured".
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// What assistive technology calls each dot, given its page from 0 and
    /// the number of pages. The default is "2 of 5".
    pub fn dot_label(mut self, label: impl Fn(usize, usize) -> SharedString + 'static) -> Self {
        self.dot_labels = Some(Rc::new(label));
        self
    }

    /// What assistive technology calls the previous and next buttons:
    /// "Previous page" and "Next page" by default.
    pub fn button_labels(
        mut self,
        previous: impl Into<SharedString>,
        next: impl Into<SharedString>,
    ) -> Self {
        self.prev_label = previous.into();
        self.next_label = next.into();
        self
    }

    /// What assistive technology calls the autoplay toggle: "Autoplay" by
    /// default.
    pub fn autoplay_label(mut self, label: impl Into<SharedString>) -> Self {
        self.autoplay_label = label.into();
        self
    }

    /// Announces the page shown each time it changes, as the text this
    /// gives for the page from 0 and the number of pages, such as "Slide 2
    /// of 6": Fluent's `announcement`.
    pub fn announcement(mut self, text: impl Fn(usize, usize) -> SharedString + 'static) -> Self {
        self.announcement = Some(Rc::new(text));
        self
    }

    /// Leaves room under the cards, inside the carousel: for a navigation
    /// laid over the bottom, such as thumbnails under a picture
    /// ([`CarouselNavLayout::OverlayExpanded`]), as Fluent's ImageSlideshow
    /// story gives its viewport a bottom margin.
    pub fn viewport_margin_bottom(mut self, margin: Pixels) -> Self {
        self.viewport_margin_bottom = Some(margin);
        self
    }

    /// The page shown, from 0.
    pub fn selected_index(&self) -> usize {
        self.active
    }

    /// How the cards are drawn.
    pub fn appearance(&self) -> CarouselAppearance {
        self.appearance
    }

    /// Where the navigation goes.
    pub fn nav_layout(&self) -> CarouselNavLayout {
        self.nav_layout
    }

    /// Whether the carousel goes round.
    pub fn is_circular(&self) -> bool {
        self.circular
    }

    /// Whether autoplay's toggle is shown, and on.
    pub fn autoplay_state(&self) -> Option<bool> {
        self.autoplay
    }

    /// The cards, in order.
    pub fn card_list(&self) -> &[CarouselCard] {
        &self.cards
    }
}

impl Styled for Carousel {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// A Fluent curve token as a Base easing.
fn easing(curve: fluent_tokens::CubicBezier) -> Easing {
    Easing::CubicBezier {
        x1: curve.x1,
        y1: curve.y1,
        x2: curve.x2,
        y2: curve.y2,
    }
}

impl RenderOnce for Carousel {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let view = window.current_view();
        let (xxl_gap, slower, decelerate_mid) = {
            let theme = cx.fluent();
            (
                f32::from(theme.spacing.horizontal.xxl),
                theme.duration.slower,
                theme.curve.decelerate_mid,
            )
        };
        let scope = Arc::new(self.id.clone());
        let child_id = |name: &'static str| ElementId::NamedChild(scope.clone(), name.into());
        let focus = window
            .use_keyed_state(child_id("fluent-carousel-focus"), cx, |_, cx| {
                cx.focus_handle()
            })
            .read(cx)
            .clone();
        let state: Entity<TrackState> =
            window.use_keyed_state(child_id("fluent-carousel-track"), cx, |window, cx| {
                let enter =
                    cx.on_focus_in(&focus, window, move |state: &mut TrackState, window, cx| {
                        state.stop_for_keyboard(view, window, cx);
                    });
                let leave = cx.on_focus_out(&focus, window, |state, _, _, _| {
                    state.restarted = false;
                });
                TrackState {
                    _focus: Some((enter, leave)),
                    ..TrackState::default()
                }
            });
        let prev_focus = window
            .use_keyed_state(child_id("fluent-carousel-prev-focus"), cx, |_, cx| {
                cx.focus_handle()
            })
            .read(cx)
            .clone();
        let next_focus = window
            .use_keyed_state(child_id("fluent-carousel-next-focus"), cx, |_, cx| {
                cx.focus_handle()
            })
            .read(cx)
            .clone();

        let elevated = self.appearance == CarouselAppearance::Elevated;
        let gap = if elevated { xxl_gap } else { 0. };
        let count = self.cards.len();
        let measured = state.read(cx).measured.clone();
        let track = Track::new(
            &measured,
            count,
            gap,
            self.group_size,
            self.align,
            self.whitespace,
            self.circular,
        );
        let pages = track.pages.len();
        let active = self.active.min(pages.saturating_sub(1));

        // Where the row goes: the active page's place, or, going round, the
        // one of its places along the unrolled row nearest where it was.
        let base = track.snaps.get(active).copied().unwrap_or(0.);
        let (previous, drag, laid_out) = {
            let state = state.read(cx);
            (state.location, state.drag, state.laid_out.clone())
        };
        let location = match previous {
            Some(previous) if track.loops && track.period > 0. => {
                base + ((previous - base) / track.period).round() * track.period
            }
            _ => base,
        };
        let jump = laid_out.as_ref() != Some(&measured) || drag.is_some();
        state.update(cx, |state, _| {
            state.location = Some(location);
            state.laid_out = Some(measured.clone());
        });
        let dragged = location - drag.map_or(0., |drag| drag.delta);
        let policy = if jump {
            Transition::new(Duration::ZERO)
        } else {
            Transition::new(slower).easing(easing(decelerate_mid))
        };
        let fade = self.motion == CarouselMotion::Fade;
        let shown = if fade {
            0.
        } else {
            transition(
                child_id("fluent-carousel-slide"),
                dragged,
                policy.clone(),
                window,
                cx,
            )
        };

        // Transfer focus before truncating the handles of removed cards.
        let fallback = if pages <= 1 {
            &focus
        } else if active == 0 {
            &next_focus
        } else {
            &prev_focus
        };
        if state
            .read(cx)
            .card_focus
            .iter()
            .skip(count)
            .any(|handle| handle.contains_focused(window, cx))
        {
            window.focus(fallback, cx);
        }

        // Autoplay: a timer for the page shown, started again whenever the
        // page changes, held while the pointer is over the cards.
        let playing = state.update(cx, |state, cx| {
            state.card_focus.resize_with(count, || cx.focus_handle());
            if self.autoplay != Some(true) {
                state.stopped = false;
                state.restarted = false;
            }
            state.on_autoplay_change = self.on_autoplay_change.clone();
            state.rotating = self.autoplay == Some(true)
                && !state.stopped
                && pages > 1
                && self.on_active_index_change.is_some();
            state.rotating && !state.hovered
        });
        let rotation = Rotation {
            page: active,
            pages,
            interval: self.autoplay_interval,
        };
        let waiting = state.read(cx).autoplay.as_ref().map(|(key, _)| *key);
        if !playing {
            if waiting.is_some() {
                state.update(cx, |state, _| state.autoplay = None);
            }
        } else if waiting != Some(rotation)
            && let Some(handler) = self.on_active_index_change.clone()
        {
            let next = (active + 1) % pages;
            let interval = self.autoplay_interval;
            let root = focus.clone();
            let pending = state.downgrade();
            let timer = window.spawn(cx, async move |cx| {
                cx.background_executor().timer(interval).await;
                let _ = cx.update(|window, cx| {
                    let Some(state) = pending.upgrade() else {
                        return;
                    };
                    // Focus can move before the frame-end notification.
                    if root.contains_focused(window, cx) {
                        state.update(cx, |state, cx| state.stop_for_keyboard(view, window, cx));
                    }
                    if !state.read(cx).hovered && !state.read(cx).stopped {
                        handler(&next, window, cx);
                    }
                });
            });
            state.update(cx, |state, _| state.autoplay = Some((rotation, timer)));
        }

        let rtl = LayoutDirection::global(cx).is_rtl();
        // The cards, each moved to where it is seen from.
        let viewport_width = measured.viewport;
        let mut cards = Vec::with_capacity(count);
        for (index, card) in self.cards.into_iter().enumerate() {
            let start = track.starts.get(index).copied().unwrap_or(0.);
            let width = measured.cards.get(index).copied().unwrap_or(viewport_width);
            let page = track.page_of(index);
            let (shift, opacity) = if fade {
                let opacity = transition(
                    ElementId::NamedChild(
                        scope.clone(),
                        format!("fluent-carousel-fade-{index}").into(),
                    ),
                    if page == active { 1. } else { 0. },
                    Transition::new(if jump { Duration::ZERO } else { slower })
                        .easing(Easing::Linear),
                    window,
                    cx,
                );
                (-track.snaps.get(page).copied().unwrap_or(0.), Some(opacity))
            } else if track.loops && track.period > 0. {
                // Round to the side of the page it is nearest.
                let middle = shown + viewport_width / 2.;
                let centre = start + width / 2.;
                (
                    ((middle - centre) / track.period).round() * track.period,
                    None,
                )
            } else {
                (0., None)
            };
            let left = start + shift - shown;
            let visible = if measured.cards.len() != count || viewport_width == 0. {
                page == active
            } else {
                // Ignore fractional layout noise at a shared edge without
                // excluding an entire subpixel card or viewport.
                let edge = 0.5_f32.min(width / 2.).min(viewport_width / 2.);
                opacity != Some(0.)
                    && width > 0.
                    && left < viewport_width - edge
                    && left + width > edge
            };
            let card_focus = state.read(cx).card_focus[index].clone();
            if !visible && card_focus.contains_focused(window, cx) {
                window.focus(fallback, cx);
            }
            let label = card.accessibility_label;
            cards.push(
                div()
                    // Register the scope in GPUI's dispatch tree without making
                    // a static panel a focusable accessibility node.
                    .when(visible, |card| {
                        card.on_children_prepainted(move |_, window, cx| {
                            window.set_focus_handle(&card_focus, cx);
                        })
                    })
                    .id(part::card(index + 1))
                    .test_support()
                    .when(visible, |card| {
                        card.role(Role::TabPanel)
                            .when_some(label, |card, label| card.aria_label(label))
                    })
                    .relative()
                    .left(px(if rtl { -shift } else { shift }))
                    .flex_none()
                    .max_w_full()
                    .when(!card.auto_size, |card| card.w_full())
                    .when(elevated, |card| {
                        let theme = cx.fluent();
                        card.rounded(theme.radius.xlarge)
                            .shadow(theme.shadows.shadow_16.clone())
                            .overflow_hidden()
                    })
                    .when_some(opacity, |card, opacity| {
                        card.opacity(opacity)
                            .when(opacity == 0., |card| card.invisible())
                    })
                    .children(card.children.into_iter().map(|child| {
                        if visible {
                            child
                        } else {
                            MeasureOnly(child).into_any_element()
                        }
                    }))
                    .refine_style(&card.style),
            );
        }

        let record_cards = state.clone();
        let theme = cx.fluent();
        let slider = div()
            .on_children_prepainted(move |bounds, window, cx| {
                let widths: Vec<f32> = bounds.iter().map(|b| f32::from(b.size.width)).collect();
                let changed = record_cards.update(cx, |state, _| {
                    let changed = state.measured.cards != widths;
                    state.measured.cards = widths;
                    changed
                });
                if changed {
                    window.defer(cx, move |_, cx| cx.notify(view));
                }
            })
            .id(part::SLIDER)
            .test_support()
            .role(Role::Group)
            .relative()
            .left(px(if rtl { shown } else { -shown }))
            .flex()
            .flex_row_dir(cx)
            .w_full()
            .when(elevated, |slider| slider.gap(px(gap)))
            .children(cards);

        let record_viewport = state.clone();
        let hover_state = state.clone();
        let viewport = div()
            .id(part::VIEWPORT)
            .test_support()
            .relative()
            .w_full()
            .when_some(self.viewport_margin_bottom, |viewport, margin| {
                viewport.mb(margin)
            })
            .on_hover(move |hovered, _, cx| {
                hover_state.update(cx, |state, _| {
                    state.hovered = *hovered;
                    if *hovered {
                        state.autoplay = None;
                    }
                });
                cx.notify(view);
            })
            .child(
                canvas(
                    move |bounds, window, cx| {
                        let width = f32::from(bounds.size.width);
                        let changed = record_viewport.update(cx, |state, _| {
                            let changed = state.measured.viewport != width;
                            state.measured.viewport = width;
                            changed
                        });
                        if changed {
                            window.defer(cx, move |_, cx| cx.notify(view));
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            .child(slider);

        // The navigation.
        let handler = self.on_active_index_change.clone();
        let loops = track.loops;
        let step = move |forward: bool| {
            if pages == 0 {
                return active;
            }
            match (forward, loops) {
                (true, true) => (active + 1) % pages,
                (false, true) => (active + pages - 1) % pages,
                (true, false) => (active + 1).min(pages - 1),
                (false, false) => active.saturating_sub(1),
            }
        };
        let at_first = !loops && active == 0;
        let at_last = !loops && active + 1 >= pages;
        let button = |id: &'static str, forward: bool, disabled: bool| {
            let target = step(forward);
            let handler = handler.clone();
            let (focus, other) = if forward {
                (next_focus.clone(), prev_focus.clone())
            } else {
                (prev_focus.clone(), next_focus.clone())
            };
            let glyph = match (forward, rtl) {
                (true, false) | (false, true) => IconName::ChevronRight,
                _ => IconName::ChevronLeft,
            };
            Button::new(id)
                .subtle()
                .medium()
                .icon(Icon::new(glyph))
                .accessibility_label(if forward {
                    self.next_label.clone()
                } else {
                    self.prev_label.clone()
                })
                .disabled(disabled)
                .track_focus(&focus)
                .on_click(move |_, window, cx| {
                    if let Some(handler) = &handler {
                        handler(&target, window, cx);
                    }
                    // A button that has just been disabled cannot keep
                    // focus: it goes to the other one, as Fluent sends it.
                    let trailing = if forward {
                        target + 1 >= pages
                    } else {
                        target == 0
                    };
                    if !loops && trailing {
                        window.focus(&other, cx);
                    }
                })
        };
        let prev = button(part::PREV, false, at_first);
        let next = button(part::NEXT, true, at_last);

        let autoplay = self.autoplay.map(|on| {
            let on = on && !state.read(cx).stopped;
            let playback = state.clone();
            let toggled = self.on_autoplay_change.clone();
            Button::new(part::AUTOPLAY)
                .medium()
                .icon(if on {
                    Icon::new(IconName::PauseCircle)
                } else {
                    // Off, the glyph rests in the toggle's own colour,
                    // `colorNeutralForeground2`.
                    Icon::new(IconName::PlayCircle).with_color(theme.colors.neutral_foreground_2)
                })
                .selected(on)
                .accessibility_label(self.autoplay_label.clone())
                // Off, the toggle rests on the navigation's translucent
                // surface with no stroke (react-carousel
                // `useCarouselAutoplayButtonStyles`); on, it is a selected
                // toggle button.
                .when(!on, |button| {
                    button
                        .bg(theme.colors.neutral_background_alpha)
                        .border_color(theme.colors.transparent_stroke)
                })
                .on_click(move |_, window, cx| {
                    if on && playback.read(cx).stopped {
                        return;
                    }
                    if !on {
                        playback.update(cx, |state, cx| {
                            state.stopped = false;
                            state.restarted = window.last_input_was_keyboard();
                            cx.notify();
                        });
                    }
                    if let Some(toggled) = &toggled {
                        toggled(&!on, window, cx);
                    }
                })
        });

        let mut nav = CarouselNav::new(part::NAV, pages)
            .active_index(active)
            .with_appearance(self.nav_appearance)
            .thumbnails(self.thumbnails);
        if let Some(labels) = self.dot_labels.clone() {
            nav = nav.dot_label(move |index, count| labels(index, count));
        }
        if let Some(handler) = self.on_active_index_change.clone() {
            nav = nav.on_select(move |index, window, cx| handler(index, window, cx));
        }

        let container = nav_container(
            self.nav_layout,
            theme,
            autoplay.map(IntoElement::into_any_element),
            prev,
            nav,
            next,
            cx,
        );

        let announcement = self.announcement.map(|text| {
            div()
                .id(part::ANNOUNCEMENT)
                .test_support()
                .role(Role::Status)
                .aria_label(text(active, pages))
                .absolute()
                .top_0()
                .left_0()
                .size_0()
        });

        // The pointer drags the row from anywhere in the carousel.
        let draggable = self.draggable;
        let (down, moved, up, up_out) =
            (state.clone(), state.clone(), state.clone(), state.clone());
        let release_handler = self.on_active_index_change.clone();
        let release = move |state: &Entity<TrackState>, window: &mut Window, cx: &mut App| {
            let Some(drag) = state.update(cx, |state, _| state.drag.take()) else {
                return;
            };
            let location = state.read(cx).location.unwrap_or(0.) - drag.delta;
            let mut page = track.nearest(location);
            // A drag of a quarter of the carousel goes at least one page.
            let quarter = viewport_width / 4.;
            if page == active && drag.delta.abs() >= quarter && pages > 1 {
                page = step(drag.delta < 0.);
            }
            if page != active
                && let Some(handler) = &release_handler
            {
                handler(&page, window, cx);
            }
            cx.notify(view);
        };
        let release = Rc::new(release);
        let release_out = release.clone();

        div()
            .id(self.id)
            .test_support()
            .role(Role::Region)
            .track_focus(&focus)
            // A click can place focus inside before the first keystroke.
            .capture_key_down(move |_, window, cx| {
                state.update(cx, |state, cx| state.stop_for_keyboard(view, window, cx));
            })
            .when_some(self.accessibility_label, |root, label| {
                root.aria_label(label)
            })
            .relative()
            .flex()
            .flex_col()
            // Fluent hides what is outside the carousel across
            // (`overflow-x: hidden`), which makes it clip down too.
            .overflow_hidden()
            .when(elevated, |root| {
                root.m(theme.spacing.vertical.l).p(theme.spacing.vertical.l)
            })
            .when(draggable, |root| {
                root.on_mouse_down(MouseButton::Left, move |event: &MouseDownEvent, _, cx| {
                    let start = f32::from(event.position.x);
                    down.update(cx, |state, _| state.drag = Some(Drag { start, delta: 0. }));
                    cx.notify(view);
                })
                .on_mouse_move(move |event: &MouseMoveEvent, _, cx| {
                    if event.pressed_button != Some(MouseButton::Left) {
                        return;
                    }
                    let x = f32::from(event.position.x);
                    let rtl = LayoutDirection::global(cx).is_rtl();
                    let moving = moved.update(cx, |state, _| match &mut state.drag {
                        Some(drag) => {
                            drag.delta = if rtl { drag.start - x } else { x - drag.start };
                            true
                        }
                        None => false,
                    });
                    if moving {
                        cx.notify(view);
                    }
                })
                .on_mouse_up(MouseButton::Left, move |_: &MouseUpEvent, window, cx| {
                    release(&up, window, cx)
                })
                .on_mouse_up_out(MouseButton::Left, move |_: &MouseUpEvent, window, cx| {
                    release_out(&up_out, window, cx)
                })
            })
            .child(viewport)
            .child(container)
            .children(announcement)
            .refine_style(&self.style)
    }
}

/// The row of the autoplay toggle, the buttons and the dots, placed as
/// react-carousel's `useCarouselNavContainerStyles` places it.
fn nav_container(
    layout: CarouselNavLayout,
    theme: &FluentTheme,
    autoplay: Option<AnyElement>,
    prev: Button,
    nav: CarouselNav,
    next: Button,
    cx: &App,
) -> impl IntoElement {
    let rtl = LayoutDirection::global(cx).is_rtl();
    let spacing = &theme.spacing;
    let wide = layout.is_wide();
    let overlay = layout.is_overlay();
    let has_autoplay = autoplay.is_some();
    // The dots sit on a pill with room each side of it.
    let nav = nav.mx(spacing.horizontal.s);
    let container = div()
        .id(part::NAV_CONTAINER)
        .test_support()
        .flex()
        .flex_row_dir(cx)
        .justify_center()
        .items_center()
        .w_full();
    if layout == CarouselNavLayout::OverlayExpanded {
        // The container fills the carousel: the buttons are centred down
        // each side, the dots 16px above the bottom. Fluent centres the
        // buttons with `top: 50%` and a transform, which GPUI has not got,
        // so each is in a column of the container's height.
        let side = |button: Button, start: bool| {
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .when(start, |column| column.inset_s(spacing.horizontal.m, cx))
                .when(!start, |column| column.inset_e(spacing.horizontal.m, cx))
                .flex()
                .items_center()
                .child(button)
        };
        // The autoplay toggle's `bottom: -spacingHorizontalXS` is not
        // valid CSS (a negative custom property without `calc`), so the
        // browser puts it at the bottom of the container, where its
        // `margin-bottom` leaves it 12px up.
        let autoplay = autoplay.map(|autoplay| {
            div()
                .absolute()
                .inset_s(spacing.horizontal.m, cx)
                .bottom(spacing.vertical.m)
                .child(autoplay)
        });
        return container
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .items_end()
            .children(autoplay)
            .child(side(prev, true))
            .child(nav.mb(spacing.vertical.l))
            .child(side(next, false));
    }
    let autoplay = autoplay.map(|autoplay| {
        div()
            .flex_none()
            .when(wide && overlay, |slot| slot.ms(spacing.horizontal.m, cx))
            .child(autoplay)
    });
    let prev = prev
        .when(
            wide,
            |prev| if rtl { prev.ml_auto() } else { prev.mr_auto() },
        )
        .when(wide && overlay && !has_autoplay, |prev| {
            prev.ms(spacing.horizontal.m, cx)
        });
    let next = next
        .when(
            wide,
            |next| if rtl { next.mr_auto() } else { next.ml_auto() },
        )
        .when(wide && overlay, |next| next.me(spacing.horizontal.m, cx));
    container
        .map(|container| {
            if overlay {
                container.absolute().left_0().bottom(spacing.vertical.m)
            } else {
                container.mt(spacing.vertical.m)
            }
        })
        .children(autoplay)
        .child(prev)
        .child(nav)
        .child(next)
}
