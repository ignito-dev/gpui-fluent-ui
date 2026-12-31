//! A page: the content of a window, inside the margins of its size class,
//! and the sections stacked on it.

use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::{
    LayoutDirection, LogicalStyledExt as _, Scrollbar, ScrollbarMode, ScrollbarPlacement,
    StyledExt as _, TestSupportExt as _,
};
use gpui_kit::{
    AnyElement, App, Axis, ElementId, FocusHandle, InteractiveElement as _, IntoElement,
    KeyDownEvent, ParentElement, Pixels, RenderOnce, Role, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div, point,
    prelude::FluentBuilder as _, px,
};
use smallvec::SmallVec;

use super::overlay::{self, GridOverlay};
use super::size_class::{is_framed, region_width, rhythm, set_region, window_width};
use super::{BASE_UNIT, GridLines, KeptInView, SizeClass, Space, reveal_tab_focus, row, stack};
use crate::{Text, TextRole};

/// The element ids of a page's parts, below the page's own id.
pub mod part {
    /// The heading: the title, the line under it and the commands.
    pub const HEADER: &str = "page-header";
    /// The title.
    pub const TITLE: &str = "page-title";
    /// The line under the title.
    pub const DESCRIPTION: &str = "page-description";
    /// The commands at the end of the heading.
    pub const ACTIONS: &str = "page-actions";
    /// A section's heading, below the section's id.
    pub const SECTION_HEADING: &str = "section-heading";
}

/// The most a page that is read or filled in spreads to: a line of about
/// ninety characters at the body size, which is the most that still reads
/// comfortably.
pub const READING_WIDTH: Pixels = px(720.);

/// A page: what a window shows in the region its frame leaves it.
///
/// A page keeps the margin of its size class on every side, wider at its
/// end by what whole columns leave of the region ([`GridLines`]), puts its
/// heading first (a title, a line under it, the page's own commands at the
/// end) and stacks its children under it one section gap apart. It scrolls
/// when they are taller than it, with its scrollbar against its own edge.
///
/// ```
/// # #[cfg(all(feature = "button", feature = "card"))]
/// # mod example {
/// use fluent_components::layout::{Grid, Page, Section, Span};
/// use fluent_components::{Button, Card, Text};
/// use gpui_kit::*;
///
/// fn overview() -> impl IntoElement {
///     Page::new("overview")
///         .title("Overview")
///         .description("5 projects and 55 open tasks")
///         .action(Button::new("new").primary().label("New project"))
///         .child(
///             Section::new("Projects").child(
///                 Grid::new("projects").items(
///                     // Two across in a small region, four in a large one.
///                     Span::new(2).at_least(fluent_components::layout::SizeClass::Large, 3),
///                     ["Repair café", "Station garden", "Tool library"]
///                         .map(|name| Card::new(name).child(Text::new(name))),
///                 ),
///             ),
///         )
/// }
/// # }
/// ```
///
/// The size class is that of the region the page is laid out in: what an
/// `AppFrame` leaves it, or the window where there is no
/// frame. A page laid out somewhere else is told with
/// [`region_width`](Self::region_width).
#[derive(IntoElement)]
#[must_use]
pub struct Page {
    id: ElementId,
    title: Option<SharedString>,
    title_role: TextRole,
    tab_stop: bool,
    accessibility_label: Option<SharedString>,
    description: Option<SharedString>,
    media: Option<AnyElement>,
    lead: Option<AnyElement>,
    actions: SmallVec<[AnyElement; 2]>,
    reading: bool,
    fill: bool,
    region: Option<Pixels>,
    scroll: Option<ScrollHandle>,
    children: SmallVec<[AnyElement; 4]>,
}

impl Page {
    /// A page. `id` is its scrolling region's, and what a UI test finds it
    /// by.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            title: None,
            title_role: TextRole::Title3,
            tab_stop: false,
            accessibility_label: None,
            description: None,
            media: None,
            lead: None,
            actions: SmallVec::new(),
            reading: false,
            fill: false,
            region: None,
            scroll: None,
            children: SmallVec::new(),
        }
    }

    /// The page's title: the one title in the window, in Fluent's Title 3,
    /// and a level 1 heading to a screen reader.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Draws the title in another of Fluent's type roles than Title 3: a
    /// larger one for a page that stands alone, such as a document or a
    /// gallery's page. It stays the window's level 1 heading.
    pub fn title_role(mut self, role: TextRole) -> Self {
        self.title_role = role;
        self
    }

    /// Makes the page a Tab stop of its own, for a page that holds nothing
    /// that takes focus: a page of text or of reference tables. Without
    /// one, a keyboard reaches the window and cannot read the page.
    ///
    /// The page is then a region named by its title, or by
    /// [`accessibility_label`](Self::accessibility_label), so a screen
    /// reader that arrives on it says which page it is. While it has focus
    /// it scrolls with the keys a document does: the arrow keys by about two
    /// lines, Page Up and Page Down (and Space, and Shift with Space) by
    /// most of what it shows, Home and End to its ends. A ring just inside
    /// its edge shows that it has focus, when focus arrived by keyboard.
    ///
    /// A page that scrolls and holds controls needs none of this: Tab
    /// reaches the controls, and the page brings each into view.
    pub fn tab_stop(mut self) -> Self {
        self.tab_stop = true;
        self
    }

    /// What a screen reader calls the page when it is a
    /// [Tab stop](Self::tab_stop), in place of its title.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// A line about the page, under its title.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// What the page is about, drawn before its title: an avatar, a glyph.
    pub fn media(mut self, media: impl IntoElement) -> Self {
        self.media = Some(media.into_any_element());
        self
    }

    /// What leads to the page, drawn over its title: a breadcrumb.
    pub fn lead(mut self, lead: impl IntoElement) -> Self {
        self.lead = Some(lead.into_any_element());
        self
    }

    /// One of the page's own commands, at the end of its heading. They go
    /// on a line of their own under the title where one line would leave
    /// the title less than half of it, or on a wide page less than half a
    /// [`READING_WIDTH`].
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }

    /// Makes the page one that is read or filled in: its content stops at
    /// [`READING_WIDTH`], so no line is longer than reads comfortably.
    pub fn reading(mut self) -> Self {
        self.reading = true;
        self
    }

    /// Makes the page as tall as its region and no taller: it does not
    /// scroll, and a child with `flex_1()` takes the height the others
    /// leave. For a page that is one list or one editor, which scrolls
    /// itself.
    pub fn fill(mut self) -> Self {
        self.fill = true;
        self
    }

    /// Says how wide the region the page is laid out in is, where it is
    /// neither the window nor what an `AppFrame` leaves:
    /// a page in one pane of a split.
    pub fn region_width(mut self, width: Pixels) -> Self {
        self.region = Some(width);
        self
    }

    /// Scrolls the page with the caller's handle, for an application that
    /// moves the page itself. Without one the page keeps its own.
    pub fn track_scroll(mut self, handle: &ScrollHandle) -> Self {
        self.scroll = Some(handle.clone());
        self
    }

    /// The heading, or nothing for a page with no title, line, lead or
    /// command. `keep` is the width the title keeps on a line it shares
    /// with the commands.
    fn header(&mut self, keep: Pixels, cx: &App) -> Option<AnyElement> {
        let role = self.title_role;
        let title = self.title.take().map(|title| {
            Text::new(title)
                .with_heading_level(1)
                .with_id(part::TITLE)
                .with_role(role)
                .truncate()
        });
        let description = self.description.take().map(|description| {
            Text::new(description)
                .with_id(part::DESCRIPTION)
                .with_role(TextRole::Body1)
                .wrap(true)
                .secondary()
        });
        let actions = std::mem::take(&mut self.actions);
        let lead = self.lead.take();
        let media = self.media.take();
        if title.is_none() && description.is_none() && actions.is_empty() && lead.is_none() {
            return None;
        }
        let commands = (!actions.is_empty()).then(|| {
            row(Space::S)
                .flex_row_dir(cx)
                .id(part::ACTIONS)
                .test_support()
                .flex_none()
                .max_w_full()
                .flex_wrap()
                .children(actions)
        });
        // The title takes what the commands leave of the line. Commands
        // that would leave it less than it keeps wrap under it.
        let heading = stack(rhythm::TITLE)
            .min_w_0()
            .flex_grow(1.)
            .flex_shrink(1.)
            .flex_basis(keep)
            .child(
                row(Space::M)
                    .flex_row_dir(cx)
                    .min_w_0()
                    .children(media)
                    .children(title),
            )
            .children(description);
        let body = div()
            .flex_row_dir(cx)
            .flex_wrap()
            .items_start()
            .gap_x(Space::L)
            .gap_y(Space::M)
            .child(heading)
            .children(commands);
        Some(
            stack(Space::S)
                .id(part::HEADER)
                .test_support()
                .flex_none()
                .children(lead)
                .child(body)
                .into_any_element(),
        )
    }
}

impl ParentElement for Page {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Page {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // What a frame said is the region; with no frame it is the window,
        // read again every time so that it follows the window.
        let framed = is_framed(window, cx);
        let region = self.region.unwrap_or_else(|| {
            if framed {
                region_width(window, cx)
            } else {
                window_width(window)
            }
        });
        set_region(region, framed, window, cx);
        let class = SizeClass::of_width(region);
        let margin = class.margin();
        let width = self.reading.then(|| READING_WIDTH + margin.pixels() * 2.);
        // The title keeps half the line, and never needs more than half a
        // reading width of it.
        let lines = GridLines::new(class, width.map_or(region, |width| width.min(region)));
        let line = lines.content_width();
        let guides = overlay::is_shown(cx).then(|| {
            let mut guides = GridOverlay::new(class);
            if let Some(width) = width {
                guides = guides.content_width(width);
            }
            // A frame draws the rows across the whole window.
            guides.rows(!framed)
        });

        let name = self
            .accessibility_label
            .take()
            .or_else(|| self.title.clone());
        let rtl = LayoutDirection::global(cx).is_rtl();
        let header = self.header((line / 2.).min(READING_WIDTH / 2.), cx);
        let fill = self.fill;
        let children = std::mem::take(&mut self.children);
        let content = stack(rhythm::SECTION)
            .w_full()
            .when_some(width, |content, width| {
                content.max_w(width).when(rtl, |content| content.ml_auto())
            })
            // The margin at the end takes what whole columns leave, so the
            // content ends on the last column's line.
            .p(margin)
            .pe(lines.trailing_margin(), cx)
            .children(header)
            // A page that scrolls brings what Tab focuses into view; one
            // that fills its region lays its children out as they are, so a
            // child's `flex_1()` still reaches it.
            .map(|content| {
                if fill {
                    content.children(children)
                } else {
                    content.children(children.into_iter().map(KeptInView::new))
                }
            });

        if self.fill {
            return div()
                .id(self.id)
                .test_support()
                .relative()
                .size_full()
                .child(content.size_full())
                .children(guides)
                .into_any_element();
        }

        let scroll = self.scroll.unwrap_or_else(|| {
            window
                .use_keyed_state((self.id.clone(), "scroll"), cx, |_, _| ScrollHandle::new())
                .read(cx)
                .clone()
        });
        let focus = self.tab_stop.then(|| {
            window
                .use_keyed_state((self.id.clone(), "focus"), cx, |_, cx| {
                    cx.focus_handle().tab_stop(true)
                })
                .read(cx)
                .clone()
        });
        let ring = focus
            .as_ref()
            .and_then(|focus| focus_ring(focus, window, cx));
        let region = div()
            .id(self.id)
            .test_support()
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&scroll)
            .map(|region| reveal_tab_focus(region, &scroll))
            .when_some(focus, |region, focus| {
                let keys = scroll.clone();
                let focused = focus.clone();
                region
                    .role(Role::Region)
                    .when_some(name, |region, name| region.aria_label(name))
                    .track_focus(&focus)
                    .on_key_down(move |event: &KeyDownEvent, window, cx| {
                        // The keys are the page's while the page itself has
                        // focus, not while a control in it does.
                        if focused.is_focused(window)
                            && let Some(step) = ScrollStep::for_key(event)
                        {
                            step.scroll(&keys, window);
                            cx.stop_propagation();
                        }
                    })
            })
            .child(content);
        div()
            .relative()
            .size_full()
            .child(region)
            .child(
                Scrollbar::new(&scroll)
                    .mode(ScrollbarMode::Always)
                    .placement(if rtl {
                        ScrollbarPlacement::BottomLeft
                    } else {
                        ScrollbarPlacement::BottomRight
                    })
                    .styles(crate::paint::scrollbar_styles(cx)),
            )
            .children(guides)
            .children(ring)
            .into_any_element()
    }
}

/// The ring that shows a page that is a Tab stop has focus: just inside its
/// edge, where nothing on the page can clip it, while focus is on the page
/// itself and arrived by keyboard.
pub(super) fn focus_ring(focus: &FocusHandle, window: &Window, cx: &App) -> Option<AnyElement> {
    let theme = cx.fluent();
    (focus.is_focused(window) && window.last_input_was_keyboard()).then(|| {
        div()
            .absolute()
            .inset_0()
            .border(theme.stroke.thick)
            .border_color(theme.colors.stroke_focus_2)
            .into_any_element()
    })
}

/// How far one key moves a page that has focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ScrollStep {
    LineUp,
    LineDown,
    PageUp,
    PageDown,
    Start,
    End,
}

impl ScrollStep {
    /// The step a key asks for, or `None` for a key that does not scroll.
    pub(super) fn for_key(event: &KeyDownEvent) -> Option<Self> {
        let keystroke = &event.keystroke;
        let modifiers = keystroke.modifiers;
        if modifiers.control || modifiers.alt || modifiers.platform {
            return None;
        }
        match keystroke.key.as_str() {
            "up" => Some(Self::LineUp),
            "down" => Some(Self::LineDown),
            "pageup" => Some(Self::PageUp),
            "pagedown" => Some(Self::PageDown),
            "space" if modifiers.shift => Some(Self::PageUp),
            "space" => Some(Self::PageDown),
            "home" => Some(Self::Start),
            "end" => Some(Self::End),
            _ => None,
        }
    }

    /// Moves `scroll` by the step. A line is three rems, about two lines of
    /// body text; a page leaves a tenth of what was in view still in view,
    /// so the reader keeps their place.
    pub(super) fn scroll(self, scroll: &ScrollHandle, window: &mut Window) {
        self.scroll_along(Axis::Vertical, scroll, window);
    }

    /// The same along `axis`, where up and the start are the left end of a
    /// horizontal one.
    pub(super) fn scroll_along(self, axis: Axis, scroll: &ScrollHandle, window: &mut Window) {
        let offset = scroll.offset();
        let max = scroll.max_offset();
        let size = scroll.bounds().size;
        let (viewport, end, top) = match axis {
            Axis::Vertical => (size.height, -max.y, offset.y),
            Axis::Horizontal => (size.width, -max.x, offset.x),
        };
        let line = window.rem_size() * 3.;
        let page = viewport * 0.9;
        let top = match self {
            Self::LineUp => top + line,
            Self::LineDown => top - line,
            Self::PageUp => top + page,
            Self::PageDown => top - page,
            Self::Start => px(0.),
            Self::End => end,
        };
        let top = top.clamp(end, px(0.));
        scroll.set_offset(match axis {
            Axis::Vertical => point(offset.x, top),
            Axis::Horizontal => point(top, offset.y),
        });
        window.refresh();
    }
}

/// A section of a page: a heading and what it heads.
///
/// The heading is Fluent's Subtitle 2 and a level 2 heading to a screen
/// reader. What follows it starts one heading gap under it, and the
/// section's children are a group gap apart.
///
/// ```
/// use fluent_components::layout::Section;
/// use fluent_components::Text;
/// use gpui_kit::*;
///
/// let section = Section::new("Workload").child(Text::new("Open tasks by person"));
/// ```
///
/// A section is `Styled`: on a [`Grid`](super::Grid) it takes its span as
/// any other child does, and in a page that [fills](Page::fill) its region
/// `flex_1()` gives it the height the others leave.
#[derive(IntoElement)]
#[must_use]
pub struct Section {
    id: Option<ElementId>,
    title: SharedString,
    style: StyleRefinement,
    children: SmallVec<[AnyElement; 2]>,
}

impl Section {
    /// A section headed `title`.
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            id: None,
            title: title.into(),
            style: StyleRefinement::default(),
            children: SmallVec::new(),
        }
    }

    /// Gives the section an id a UI test finds it by. Its heading is then
    /// [`part::SECTION_HEADING`] inside it.
    pub fn with_id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = Some(id.into());
        self
    }
}

impl ParentElement for Section {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for Section {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Section {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        // Subtitle 2's line is 22px, which is not a multiple of the base
        // unit: the heading's box is the next one that is, with the line in
        // its middle, so that what follows starts on the grid.
        let line = TextRole::Subtitle2.token(cx.fluent()).line_height;
        let height = px((f32::from(line) / f32::from(BASE_UNIT)).ceil() * f32::from(BASE_UNIT));
        let heading = row(Space::S)
            .flex_row_dir(cx)
            .id(part::SECTION_HEADING)
            .test_support()
            .flex_none()
            .h(height)
            .child(
                Text::new(self.title)
                    .with_heading_level(2)
                    .with_role(TextRole::Subtitle2)
                    .truncate(),
            );
        let section = stack(rhythm::HEADING)
            .min_w_0()
            .child(heading)
            .child(
                stack(rhythm::GROUP)
                    .flex_1()
                    .min_h_0()
                    .children(self.children),
            )
            .refine_style(&self.style);
        match self.id {
            Some(id) => section.id(id).test_support().into_any_element(),
            None => section.into_any_element(),
        }
    }
}
