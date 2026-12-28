//! The app frame: a window's title bar, navigation, page and side panel on
//! the layers Fluent gives them.

use std::collections::HashMap;

use fluent_assets::IconName;
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::{LayoutDirection, LogicalStyledExt as _, TestSupportExt as _, v_flex};
use gpui_kit::{
    AnyElement, App, Global, InteractiveElement as _, IntoElement, ParentElement, Pixels,
    RenderOnce, SharedString, Styled as _, Window, WindowId, div, prelude::FluentBuilder as _, px,
};
use smallvec::SmallVec;

use super::SizeClass;
use super::overlay::{self, GridOverlay};
use super::size_class::{set_region, window_width};
use crate::root::window_corner_radii;
use crate::{
    Button, Drawer, DrawerPlacement, FluentSize, Sizable, SurfacePlacement, TitleBar, Tooltip,
    TooltipRelationship,
};

/// The element ids of a frame's parts.
pub mod part {
    /// The region the navigation is in.
    pub const NAVIGATION: &str = "app-frame-navigation";
    /// The page layer: the page, with the banner over it and the side panel
    /// at its end.
    pub const PAGE: &str = "app-frame-page";
    /// The region the page itself is in: what the navigation, the banner
    /// and the side panel leave.
    pub const CONTENT: &str = "app-frame-content";
    /// The button that shows and hides the navigation:
    /// [`NavigationToggle`](super::NavigationToggle).
    pub const NAVIGATION_TOGGLE: &str = "app-frame-navigation-toggle";
}

/// The id of the drawer the navigation is in while it is folded. A test
/// finds the drawer by the drawer's own parts: `drawer::part::SURFACE`.
const NAVIGATION_DRAWER: &str = "app-frame-navigation-drawer";

/// Where each window's navigation is: whether it folds, and whether it is
/// shown where it is.
#[derive(Default)]
struct Navigations(HashMap<WindowId, Navigation>);

impl Global for Navigations {}

#[derive(Clone, Copy, Default)]
struct Navigation {
    /// Whether the navigation is a drawer over the page at this width.
    folded: bool,
    /// Whether the pane beside the page is hidden, where it is not folded.
    pane_hidden: bool,
    /// Whether the drawer is open, where it is folded.
    drawer_open: bool,
    /// Whether the drawer was opened without moving focus into it:
    /// [`reveal_navigation`].
    drawer_keeps_focus_out: bool,
}

fn navigation(window: &Window, cx: &App) -> Navigation {
    cx.try_global::<Navigations>()
        .and_then(|navigations| navigations.0.get(&window.window_handle().window_id()))
        .copied()
        .unwrap_or_default()
}

fn update_navigation(window: &Window, cx: &mut App, update: impl FnOnce(&mut Navigation)) {
    update(
        cx.default_global::<Navigations>()
            .0
            .entry(window.window_handle().window_id())
            .or_default(),
    );
}

/// Whether the window's navigation is folded into a drawer over the page:
/// the frame [folds it](AppFrame::fold_navigation_below) and the window is
/// narrower than that. As of the frame the window last drew.
pub fn is_navigation_folded(window: &Window, cx: &App) -> bool {
    navigation(window, cx).folded
}

/// Whether the window's navigation is shown: its drawer is open, where it
/// is folded, or its pane is beside the page, where it is not.
pub fn is_navigation_shown(window: &Window, cx: &App) -> bool {
    let navigation = navigation(window, cx);
    if navigation.folded {
        navigation.drawer_open
    } else {
        !navigation.pane_hidden
    }
}

/// Shows or hides the window's navigation where it is: opens or closes its
/// drawer, where it is folded, or shows or hides its pane beside the page,
/// where it is not. What the [`NavigationToggle`] does.
///
/// An application that has the navigation open a drawer to show something
/// in it, such as the results of a search, opens it only where it is
/// folded; one that closes the drawer once a page is chosen closes it only
/// there too, so the pane of a wide window stays:
///
/// ```
/// use fluent_components::layout::{is_navigation_folded, show_navigation};
/// use gpui_kit::*;
///
/// fn page_chosen(window: &mut Window, cx: &mut App) {
///     if is_navigation_folded(window, cx) {
///         show_navigation(false, window, cx);
///     }
/// }
/// ```
pub fn show_navigation(shown: bool, window: &mut Window, cx: &mut App) {
    set_navigation_shown(shown, false, window, cx);
}

/// Shows the window's navigation where it is, as
/// [`show_navigation`]`(true, ..)` does, but leaves the focus where it is:
/// a drawer it opens does not move the focus into itself.
///
/// This is for an application that shows something in the navigation
/// while the person goes on working elsewhere, such as the matches of a
/// search they are typing into a field in the title bar: the keys they
/// type next are still the field's, and so is Escape. The drawer still
/// closes on a press outside it, on Escape once focus is in it, and on
/// [`show_navigation`]`(false, ..)`, which the application calls when it is
/// done showing.
pub fn reveal_navigation(window: &mut Window, cx: &mut App) {
    set_navigation_shown(true, true, window, cx);
}

fn set_navigation_shown(shown: bool, keep_focus: bool, window: &mut Window, cx: &mut App) {
    update_navigation(window, cx, |navigation| {
        if navigation.folded {
            if shown && !navigation.drawer_open {
                navigation.drawer_keeps_focus_out = keep_focus;
            }
            navigation.drawer_open = shown;
        } else {
            navigation.pane_hidden = !shown;
        }
    });
    window.refresh();
}

/// The button that shows and hides the window's navigation, for the start
/// of its title bar: a subtle button with Fluent's navigation glyph, named
/// "Show navigation" or "Hide navigation" by what a press does, with that
/// name as its tooltip.
///
/// It opens the drawer of a navigation the frame has
/// [folded](AppFrame::fold_navigation_below), and shows or hides the pane
/// of one it has not: [`show_navigation`].
///
/// ```
/// # #[cfg(feature = "nav")]
/// # mod example {
/// use fluent_components::layout::{AppFrame, NavigationToggle, SizeClass};
/// use fluent_components::{Nav, NavItem, TitleBar};
/// use gpui_kit::*;
///
/// fn window() -> impl IntoElement {
///     AppFrame::new()
///         .title_bar(TitleBar::new().tall().child(NavigationToggle::new()))
///         .navigation(Nav::new("nav").entry(NavItem::new("tasks", "Tasks")))
///         .fold_navigation_below(SizeClass::XLarge)
/// }
/// # }
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct NavigationToggle {
    size: Option<FluentSize>,
    show_label: SharedString,
    hide_label: SharedString,
}

impl NavigationToggle {
    /// The toggle, at the medium size a [tall](TitleBar::tall) bar holds.
    pub fn new() -> Self {
        Self {
            size: None,
            show_label: "Show navigation".into(),
            hide_label: "Hide navigation".into(),
        }
    }

    /// Names the button, in place of "Show navigation" and "Hide
    /// navigation": what a press does in each state.
    pub fn labels(mut self, show: impl Into<SharedString>, hide: impl Into<SharedString>) -> Self {
        self.show_label = show.into();
        self.hide_label = hide.into();
        self
    }
}

impl Default for NavigationToggle {
    fn default() -> Self {
        Self::new()
    }
}

impl Sizable for NavigationToggle {
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = Some(size);
        self
    }
}

impl RenderOnce for NavigationToggle {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = is_navigation_shown(window, cx);
        let label = if shown {
            self.hide_label
        } else {
            self.show_label
        };
        // The tooltip is the button's name: a glyph alone has none.
        let toggle = Tooltip::new("app-frame-navigation-toggle-tip", label)
            .with_relationship(TooltipRelationship::Label)
            .with_placement(SurfacePlacement::Below)
            .trigger(
                Button::new(part::NAVIGATION_TOGGLE)
                    .subtle()
                    .with_size(crate::size::resolve_control_size(self.size, cx))
                    .icon(IconName::Navigation)
                    .on_click(move |_, window, cx| show_navigation(!shown, window, cx)),
            );
        crate::places::with_numbered_parent(window, part::NAVIGATION_TOGGLE, |_| {
            toggle.into_any_element()
        })
    }
}

/// The width of the navigation: Fluent's `NavDrawer` is 260px wide.
pub const NAVIGATION_WIDTH: Pixels = px(260.);

/// The frame of an application's window: the title bar and the navigation
/// on the window's base layer, and the page on a layer of its own beside
/// them.
///
/// Fluent tells the regions of a window apart by layer. The base is the
/// window itself, the darkest neutral, and holds what belongs to the whole
/// application: the title bar and the navigation. The page lies on it one
/// step lighter, with a hairline along the edges it shares with the base
/// and a rounded corner where the two meet. Cards on the page are lighter
/// again. A side panel (a task, an inspector) is an inline `Drawer` at the
/// page's end.
///
/// ```
/// # #[cfg(feature = "nav")]
/// # mod example {
/// use fluent_components::layout::{AppFrame, Page};
/// use fluent_components::{Nav, NavItem, TitleBar};
/// use gpui_kit::*;
///
/// fn window() -> impl IntoElement {
///     AppFrame::new()
///         .title_bar(TitleBar::new().title("Planner"))
///         .navigation(Nav::new("nav").entry(NavItem::new("tasks", "Tasks")))
///         .page(Page::new("tasks").title("Tasks"))
/// }
/// # }
/// ```
///
/// The frame fills its parent, so it is the window's root, or the one child
/// of a root that carries the window's key bindings. Dialogs and toasts are
/// its children.
///
/// It also says how wide the region it leaves the page is, which is what
/// the [`Page`](super::Page) and every [`Grid`](super::Grid) in it read
/// their size class from: [`region_width`](super::region_width).
///
/// Every edge the frame draws is on the four-pixel grid: the hairline
/// around the page is drawn over the page's edge and takes no room, so the
/// page starts exactly under the title bar and beside the navigation.
#[derive(IntoElement)]
#[must_use]
pub struct AppFrame {
    title_bar: Option<TitleBar>,
    translucent_title_bar: Option<bool>,
    navigation: Option<AnyElement>,
    fold_navigation_below: Option<SizeClass>,
    navigation_label: SharedString,
    banner: Option<AnyElement>,
    page: Option<AnyElement>,
    side_panel: Option<AnyElement>,
    side_panel_width: Pixels,
    children: SmallVec<[AnyElement; 2]>,
}

impl AppFrame {
    /// A frame with nothing in it.
    pub fn new() -> Self {
        Self {
            title_bar: None,
            translucent_title_bar: None,
            navigation: None,
            fold_navigation_below: None,
            navigation_label: "Navigation".into(),
            banner: None,
            page: None,
            side_panel: None,
            side_panel_width: px(0.),
            children: SmallVec::new(),
        }
    }

    /// The window's title bar. The frame paints it in the base layer's
    /// colour, so the bar and the navigation under it are one surface.
    pub fn title_bar(mut self, bar: TitleBar) -> Self {
        self.title_bar = Some(bar);
        self
    }

    /// The navigation: a `Nav`, in a region [`NAVIGATION_WIDTH`] wide and as
    /// tall as the window under the title bar. Left out, the page takes the
    /// whole width and its corner is the window's own.
    pub fn navigation(mut self, navigation: impl IntoElement) -> Self {
        self.navigation = Some(navigation.into_any_element());
        self
    }

    /// Draws the title bar as a tint of the base layer over what the window
    /// shows behind it, in place of solid: for a window that asked the
    /// system for its backdrop (Mica on Windows 11, the blur of what is
    /// behind it on macOS, with GPUI's `Window::set_background_appearance`),
    /// so the backdrop shows through the bar as Fluent shows it.
    ///
    /// The tint is 80% of the base layer's colour: the system colours its
    /// material for its own light or dark mode, not for the theme, and the
    /// tint keeps the bar's text readable when the two differ. The
    /// navigation and the page stay solid, as Fluent draws content over
    /// Mica. In high contrast, whose surfaces are solid by definition, the
    /// bar is solid too. A window that shows no backdrop shows whatever is
    /// under the frame instead, so turn this on only with one.
    /// Forwards [`TitleBar::translucent`] to the frame's title bar and omits
    /// the frame's solid backing behind the bar when it is translucent.
    pub fn translucent_title_bar(mut self, translucent: bool) -> Self {
        self.translucent_title_bar = Some(translucent);
        self
    }

    /// Folds the navigation into a drawer over the page in a window
    /// narrower than `class` starts at, and gives the page the whole width.
    /// A [`NavigationToggle`] in the title bar opens the drawer, under the
    /// bar so the toggle stays in reach; choosing in it, Escape or a click
    /// outside closes it.
    ///
    /// A navigation beside a page leaves the page [`NAVIGATION_WIDTH`]
    /// less: at 1024 wide a page of 764, which is a large region, and at
    /// the least width a window allows perhaps a medium one. Fold it below
    /// the width where what is left is too little for the pages.
    pub fn fold_navigation_below(mut self, class: SizeClass) -> Self {
        self.fold_navigation_below = Some(class);
        self
    }

    /// What a screen reader calls the drawer the navigation folds into, in
    /// place of "Navigation".
    pub fn navigation_label(mut self, label: impl Into<SharedString>) -> Self {
        self.navigation_label = label.into();
        self
    }

    /// The page: a [`Page`](super::Page), or a view that draws one.
    pub fn page(mut self, page: impl IntoElement) -> Self {
        self.page = Some(page.into_any_element());
        self
    }

    /// Something said about the whole page, over it and inside its margins:
    /// a `MessageBar`.
    pub fn banner(mut self, banner: impl IntoElement) -> Self {
        self.banner = Some(banner.into_any_element());
        self
    }

    /// A panel at the page's end: an inline `Drawer`. Tell the frame how
    /// much of the page it takes with
    /// [`side_panel_width`](Self::side_panel_width).
    pub fn side_panel(mut self, panel: impl IntoElement) -> Self {
        self.side_panel = Some(panel.into_any_element());
        self
    }

    /// How wide the side panel is while it is open, which the page's region
    /// is narrower by. Zero, the default, for a panel that is shut or that
    /// lies over the page.
    pub fn side_panel_width(mut self, width: Pixels) -> Self {
        self.side_panel_width = width;
        self
    }
}

impl Default for AppFrame {
    fn default() -> Self {
        Self::new()
    }
}

impl ParentElement for AppFrame {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for AppFrame {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let window_width = window_width(window);
        let folded = self.navigation.is_some()
            && self
                .fold_navigation_below
                .is_some_and(|class| window_width < class.min_width());
        update_navigation(window, cx, |navigation| {
            // A drawer left open in a narrow window is not opened again by
            // the window growing and narrowing.
            if !folded {
                navigation.drawer_open = false;
            }
            navigation.folded = folded;
        });
        let state = navigation(window, cx);
        let (pane, drawer) = if folded {
            (None, self.navigation)
        } else if state.pane_hidden {
            (None, None)
        } else {
            (self.navigation, None)
        };
        let beside_navigation = pane.is_some();
        let navigation_width = if beside_navigation {
            NAVIGATION_WIDTH
        } else {
            px(0.)
        };
        let region = (window_width - navigation_width - self.side_panel_width).max(px(0.));
        set_region(region, true, window, cx);
        let margin = SizeClass::of_width(region).margin();

        let theme = cx.fluent();
        let colors = &theme.colors;
        // The neutral a `Nav`'s rows are painted in, so the rows and the
        // region around them are one surface.
        let base = colors.neutral_background_4;
        let page = colors.neutral_background_2;
        // A role that is a visible line in high contrast, where every
        // neutral is the same black, and next to nothing in the other two.
        let edge = colors.neutral_stroke_alpha;
        let stroke = theme.stroke.thin;
        let corner = theme.radius.xlarge;
        let radii = window_corner_radii(window);
        let rows = overlay::is_shown(cx).then(GridOverlay::rows_only);
        let title_bar = self.title_bar.map(|bar| {
            let bar = match self.translucent_title_bar {
                Some(translucent) => bar.translucent(translucent),
                None => bar,
            };
            bar.bg(base)
        });
        // Over a backdrop the bar is a tint of the base and the rest of the
        // window is solid; in high contrast every surface is solid.
        let translucent = title_bar
            .as_ref()
            .is_some_and(|bar| bar.is_translucent_in(theme));
        let drawer = drawer.map(|navigation| {
            let open = state.drawer_open;
            Drawer::new(NAVIGATION_DRAWER)
                .overlay()
                .with_placement(DrawerPlacement::Start)
                .with_density(FluentSize::Medium)
                .open(open)
                .takes_focus(!state.drawer_keeps_focus_out)
                // Under the title bar, which keeps the toggle that closes it.
                .within(TitleBar::content_bounds(window))
                .accessibility_label(self.navigation_label.clone())
                .on_open_change(|open: &bool, window, cx| show_navigation(*open, window, cx))
                // The navigation keeps its own padding, so it lays out as
                // it does docked: as wide as the docked region, beside the
                // drawer's edge.
                .flush(true)
                .w(NAVIGATION_WIDTH + theme.stroke.thin)
                .bg(base)
                // Drawn closed as well as open: closing is when the drawer
                // gives focus back.
                .when(open, |drawer| drawer.child(navigation))
        });

        let rtl = LayoutDirection::global(cx).is_rtl();
        div()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .when(!translucent, |frame| frame.bg(base))
            .rounded_tl(radii.top_left)
            .rounded_tr(radii.top_right)
            .rounded_bl(radii.bottom_left)
            .rounded_br(radii.bottom_right)
            .children(title_bar)
            .child(
                div()
                    .flex_row_dir(cx)
                    .flex_1()
                    .min_h_0()
                    .items_stretch()
                    .when(translucent, |below| {
                        below
                            .bg(base)
                            .rounded_bl(radii.bottom_left)
                            .rounded_br(radii.bottom_right)
                    })
                    .children(pane.map(|navigation| {
                        div()
                            .id(part::NAVIGATION)
                            .test_support()
                            .flex_none()
                            .w(NAVIGATION_WIDTH)
                            .h_full()
                            .child(navigation)
                    }))
                    .child(
                        div()
                            .flex_row_dir(cx)
                            .id(part::PAGE)
                            .test_support()
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .items_stretch()
                            .bg(page)
                            .map(|layer| {
                                if rtl {
                                    layer
                                        .rounded_bl(radii.bottom_left)
                                        .when(beside_navigation, |layer| layer.rounded_tr(corner))
                                        .when(!beside_navigation, |layer| {
                                            layer.rounded_br(radii.bottom_right)
                                        })
                                } else {
                                    layer
                                        .rounded_br(radii.bottom_right)
                                        .when(beside_navigation, |layer| layer.rounded_tl(corner))
                                        .when(!beside_navigation, |layer| {
                                            layer.rounded_bl(radii.bottom_left)
                                        })
                                }
                            })
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .children(
                                        self.banner.map(|banner| {
                                            div().px(margin).pt(margin).child(banner)
                                        }),
                                    )
                                    .child(
                                        div()
                                            .id(part::CONTENT)
                                            .test_support()
                                            .relative()
                                            .flex_1()
                                            .min_h_0()
                                            .children(self.page),
                                    ),
                            )
                            .children(self.side_panel)
                            // The hairline along the edges the page shares
                            // with the base, drawn over the page so that it
                            // takes no room from it.
                            .child(
                                div()
                                    .absolute()
                                    .inset_0()
                                    .border_color(edge)
                                    .border_t(stroke)
                                    .when(beside_navigation, |line| {
                                        if rtl {
                                            line.border_r(stroke).rounded_tr(corner)
                                        } else {
                                            line.border_l(stroke).rounded_tl(corner)
                                        }
                                    }),
                            ),
                    ),
            )
            .children(rows)
            .children(drawer)
            .children(self.children)
    }
}
