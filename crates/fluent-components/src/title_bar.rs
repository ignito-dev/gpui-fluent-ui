//! TitleBar: the application's own title bar and window controls.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use fluent_assets::IconName;
use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::base::{LayoutDirection, LogicalStyledExt as _, StyledExt as _, h_flex};
use gpui_kit::{
    AlignSelf, AnyElement, App, Bounds, ClickEvent, Corners, Decorations, Global, Hsla,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, Pixels, RenderOnce,
    SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, TitlebarOptions,
    Window, WindowButton, WindowButtonLayout, WindowControlArea, WindowDecorations, WindowId,
    WindowOptions, canvas, div, point, prelude::FluentBuilder as _, px, size,
};
use smallvec::SmallVec;

use crate::chrome::WindowTag;
use crate::pointer::{GroupPressStyle as _, Hover, HoverStyle as _};
use crate::{
    Icon, Text, TextRole,
    root::{window_content_insets, window_corner_radii},
};

/// The caption height, matching the Windows 11 title bar. A bar whose content
/// needs more, such as document tabs at a large text scale, is taller.
pub const TITLE_BAR_HEIGHT: Pixels = px(32.);

/// The height of a [tall](TitleBar::tall) bar: what Windows 11 gives a
/// title bar that holds a search box or a person's picture. It too grows with
/// its content.
pub const TITLE_BAR_TALL_HEIGHT: Pixels = px(48.);

/// The width of one window control button, matching Windows 11.
const CONTROL_WIDTH: Pixels = px(46.);

/// The edge of a window control's glyph, matching Windows 11.
const GLYPH_EDGE: Pixels = px(10.);

/// How much of the bar's resolved background colour a
/// [translucent](TitleBar::translucent) bar draws over a system backdrop.
const TITLE_BAR_TINT: f32 = 0.8;

/// Room reserved at the start of the bar.
///
/// macOS needs enough for its traffic lights, which stay native: they are the
/// one piece of chrome a macOS user reaches for without looking.
#[cfg(target_os = "macos")]
const START_PADDING: Pixels = px(76.);
#[cfg(not(target_os = "macos"))]
const START_PADDING: Pixels = px(12.);

/// The same in a tall bar. Windows 11 puts the first thing in a title bar
/// 16px from the window's edge. On macOS the traffic lights are as far from
/// the edge beside them as from the one over them, which a taller bar makes
/// more, and the bar's content starts as far after them as in a standard
/// one.
#[cfg(target_os = "macos")]
const TALL_START_PADDING: Pixels = px(84.);
#[cfg(not(target_os = "macos"))]
const TALL_START_PADDING: Pixels = px(16.);

/// Where the traffic lights go in a standard bar and in a tall one. A light
/// is 16px tall to AppKit, so 16px over it centres it in 48; the standard
/// bar's position is the one every window opened with
/// [`TitleBar::title_bar_options`] starts at.
const TRAFFIC_LIGHTS: Pixels = px(9.);
#[cfg(target_os = "macos")]
const TALL_TRAFFIC_LIGHTS: Pixels = px(16.);

thread_local! {
    /// How tall the bar each window last drew is. A window is drawn on one
    /// thread, and [`TitleBar::content_bounds`] is asked with no `App` to
    /// keep this in.
    static BAR_HEIGHTS: RefCell<Vec<(WindowTag, (Pixels, bool))>> =
        const { RefCell::new(Vec::new()) };
}

/// Notes how tall the bar `window` is drawing is.
fn note_height(window: &Window, height: Pixels, tall: bool) {
    let last = BAR_HEIGHTS
        .with_borrow_mut(|heights| {
            if let Some((_, last)) = heights.iter_mut().find(|(tag, _)| tag.is(window)) {
                return Some(std::mem::replace(last, (height, tall)));
            }
            heights.retain(|(tag, _)| tag.is_open());
            heights.push((WindowTag::of(window), (height, tall)));
            None
        })
        .unwrap_or((TITLE_BAR_HEIGHT, false));
    // The traffic lights are the system's, placed once when the window
    // opens: they are moved when the bar the window draws changes height,
    // which for a tall bar is its first frame. In a bar that grew they stay
    // in the middle of its height.
    #[cfg(target_os = "macos")]
    if last != (height, tall) {
        let (lights, least) = if tall {
            (TALL_TRAFFIC_LIGHTS, TITLE_BAR_TALL_HEIGHT)
        } else {
            (TRAFFIC_LIGHTS, TITLE_BAR_HEIGHT)
        };
        window.set_traffic_light_position(point(lights, lights + (height - least) / 2.));
    }
    #[cfg(not(target_os = "macos"))]
    let _ = last;
}

type CloseHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A custom-drawn window title bar.
///
/// The bar is the project's answer to the most visible platform difference
/// there is: every platform gets the same Fluent caption, drawn by the
/// application. It owns dragging, double-click to maximise, the window menu on
/// Linux, and the minimise, maximise and close buttons on Windows and Linux.
///
/// Open the window with [`TitleBar::window_options`] so the platform leaves the
/// caption to the application.
///
/// Fluent modal dialogs keep the window controls usable. If you build a
/// modal with `gpui_kit::base::Dialog`, wrap its full-window backdrop in
/// `modal_backdrop` (the `dialog` feature) to get the same behaviour.
#[derive(IntoElement)]
#[must_use]
pub struct TitleBar {
    title: Option<SharedString>,
    tall: bool,
    translucent: bool,
    window_controls: bool,
    on_close: Option<CloseHandler>,
    style: StyleRefinement,
    children: SmallVec<[AnyElement; 2]>,
}

impl TitleBar {
    /// A bar with no title, drawing the window controls.
    pub fn new() -> Self {
        Self {
            title: None,
            tall: false,
            translucent: false,
            window_controls: true,
            on_close: None,
            style: StyleRefinement::default(),
            children: SmallVec::new(),
        }
    }

    /// Sets the window title shown in the bar, and names the window by it.
    ///
    /// The system is given the same title, for the taskbar, the window
    /// switcher and assistive technology. On macOS the system draws none of
    /// it: the bar's is the only one seen. A bar whose name is among its
    /// children instead leaves the window unnamed, unless the application
    /// names it with GPUI's `Window::set_window_title`.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Makes the bar at least 48px tall ([`TITLE_BAR_TALL_HEIGHT`]) in place of 32,
    /// for one that holds a search box, a person's picture or any other
    /// control of the medium size: Windows 11's title bar grows by as much
    /// for the same reason.
    ///
    /// The window's buttons are as tall as the bar, with their glyphs in
    /// the middle. On macOS the traffic lights move to the middle of the
    /// bar's height, and the bar's content starts further in to clear them.
    /// [`content_bounds`](Self::content_bounds) follows.
    pub fn tall(mut self) -> Self {
        self.tall = true;
        self
    }

    /// Whether the bar is [tall](Self::tall).
    pub fn is_tall(&self) -> bool {
        self.tall
    }

    /// Draws the bar's background as an 80% tint over what the window shows
    /// behind it, in place of a solid fill: for a window that asked the system
    /// for its backdrop (Mica on Windows 11, blur on macOS, with GPUI's
    /// `Window::set_background_appearance`). The default is `false`.
    ///
    /// The tint is applied once to the bar's resolved background (the default
    /// `neutral_background_1`, or any `.bg(...)` applied through [`Styled`],
    /// including `AppFrame`'s `neutral_background_4`), leaving the bar's text,
    /// controls and window buttons opaque. In High Contrast, whose surfaces
    /// are solid by definition, the bar stays solid. Turn this on only when a
    /// backdrop is shown behind the bar.
    pub fn translucent(mut self, translucent: bool) -> Self {
        self.translucent = translucent;
        self
    }

    /// Whether the bar is set to draw [translucent](Self::translucent) over a
    /// backdrop.
    pub fn is_translucent(&self) -> bool {
        self.translucent
    }

    /// Whether the bar paints translucently in `theme`: `true` when
    /// [`translucent`](Self::translucent) is enabled and `theme` is not High
    /// Contrast.
    pub(crate) fn is_translucent_in(&self, theme: &FluentTheme) -> bool {
        self.translucent && !theme.appearance.is_high_contrast()
    }

    /// Whether the bar draws the minimise, maximise and close buttons on
    /// Windows and Linux. The default is `true`.
    ///
    /// Turn it off when the application puts its own among the children. It
    /// does not affect macOS, where the traffic lights are the system's.
    pub fn window_controls(mut self, visible: bool) -> Self {
        self.window_controls = visible;
        self
    }

    /// Handles a click on the Linux close button. Without this handler the
    /// button calls [`Window::remove_window`] directly. That skips
    /// [`Window::on_window_should_close`].
    ///
    /// To ask about unsaved changes on Linux, use both handlers. Register
    /// `on_window_should_close` once for system requests such as Alt+F4.
    /// Call the same check here and remove the window only if it agrees.
    /// On Windows and macOS the system handles the button and calls only
    /// `on_window_should_close`.
    ///
    /// ```
    /// use fluent_components::TitleBar;
    /// use gpui_kit::{App, Window};
    ///
    /// type CanClose = fn(&mut Window, &mut App) -> bool;
    ///
    /// // Call once when the window opens.
    /// fn setup(window: &mut Window, cx: &mut App, can_close: CanClose) {
    ///     window.on_window_should_close(cx, can_close);
    /// }
    ///
    /// // Call from render with the same check.
    /// fn bar(can_close: CanClose) -> TitleBar {
    ///     TitleBar::new().on_close_window(move |_, window, cx| {
    ///         if can_close(window, cx) {
    ///             window.remove_window();
    ///         }
    ///     })
    /// }
    /// ```
    pub fn on_close_window(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_close = Some(Rc::new(handler));
        self
    }

    /// The part of the window under its title bar: the window's surface
    /// less the height of the bar it last drew, standard or
    /// [tall](Self::tall), or more when the bar's content needed it. A window
    /// that has drawn no bar yet is taken to have a standard one.
    ///
    /// An overlay that should leave the bar in reach is laid out over it:
    /// `Drawer::within(TitleBar::content_bounds(window))`. An overlay drawer
    /// given nothing covers the whole window, the bar included, and on macOS
    /// the system's traffic lights are then painted over the drawer's own
    /// header.
    pub fn content_bounds(window: &Window) -> Bounds<Pixels> {
        let insets = window_content_insets(window);
        let viewport = window.viewport_size();
        let bar = BAR_HEIGHTS
            .with_borrow(|heights| {
                heights
                    .iter()
                    .find(|(tag, _)| tag.is(window))
                    .map(|(_, (height, _))| *height)
            })
            .unwrap_or(TITLE_BAR_HEIGHT);
        Bounds::new(
            point(insets.left, insets.top + bar),
            size(
                viewport.width - insets.left - insets.right,
                (viewport.height - insets.top - insets.bottom - bar).max(px(0.)),
            ),
        )
    }

    /// The titlebar options a window must open with for this bar to own its
    /// caption.
    pub fn title_bar_options() -> TitlebarOptions {
        TitlebarOptions {
            title: None,
            appears_transparent: true,
            traffic_light_position: Some(gpui_kit::point(TRAFFIC_LIGHTS, TRAFFIC_LIGHTS)),
        }
    }

    /// The window options a window showing this bar should open with.
    ///
    /// ```ignore
    /// let options = WindowOptions {
    ///     window_min_size: Some(size(px(480.), px(320.))),
    ///     ..TitleBar::window_options()
    /// };
    /// ```
    pub fn window_options() -> WindowOptions {
        WindowOptions {
            titlebar: Some(Self::title_bar_options()),
            // The bar starts the window move itself, so AppKit must not also
            // treat it as a system drag region: otherwise macOS handles title
            // bar double clicks twice and delays single clicks while it
            // disambiguates them.
            app_owns_titlebar_drag: true,
            // Linux only. Left unset, GPUI asks the compositor to decorate
            // the window, and one that can (KDE, sway, labwc) draws its own
            // title bar above this one. X11 without a compositing manager
            // cannot honour the request and keeps the window manager's frame.
            window_decorations: Some(WindowDecorations::Client),
            ..Default::default()
        }
    }
}

impl Default for TitleBar {
    fn default() -> Self {
        Self::new()
    }
}

impl Styled for TitleBar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl gpui_kit::ParentElement for TitleBar {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for TitleBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let is_linux = cfg!(target_os = "linux");
        let is_macos = cfg!(target_os = "macos");
        let rtl = LayoutDirection::global(cx).is_rtl();
        let client_decorated = matches!(window.window_decorations(), Decorations::Client { .. });
        let radii = window_corner_radii(window);

        let theme = cx.fluent();
        let translucent = self.is_translucent_in(theme);
        let background = theme.colors.neutral_background_1;
        let foreground = theme.colors.neutral_foreground_1;
        let caption = theme.typography.caption_1;
        let font_family = theme.font_family.clone();
        let font_features = theme.font_features.clone();
        let content_inset = if self.tall {
            theme.spacing.horizontal.l
        } else {
            theme.spacing.horizontal.m
        };
        let controls = ControlColors::new(cx);

        // The bar's title is the window's: without this the window is
        // unnamed to the system and to a screen reader.
        if let Some(title) = &self.title {
            name_window(title, window, cx);
        }

        let (least_height, start_padding) = if self.tall {
            (TITLE_BAR_TALL_HEIGHT, TALL_START_PADDING)
        } else {
            (TITLE_BAR_HEIGHT, START_PADDING)
        };
        // The bar is as tall as its content needs, which is known once it is
        // laid out. Until then it is taken to be as tall as it last was.
        let tall = self.tall;
        let drawn = window.use_keyed_state(
            ("fluent-title-bar-height", usize::from(tall)),
            cx,
            |_, _| least_height,
        );
        let height = *drawn.read(cx);
        note_height(window, height, tall);
        let content_bottom = Rc::new(Cell::new(None));
        let measure_content = canvas(
            {
                let content_bottom = content_bottom.clone();
                move |bounds, _, _| content_bottom.set(Some(bounds.bottom()))
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0();
        // Padding an application adds under the content is not counted: it is
        // there for content that hangs below the caption.
        let measure = canvas(
            move |bounds, window, cx| {
                let Some(bottom) = content_bottom.get() else {
                    return;
                };
                let now = (bottom - bounds.top()).max(Pixels::ZERO);
                if (now - height).abs() > px(0.5) {
                    drawn.update(cx, |drawn, _| *drawn = now);
                    note_height(window, now, tall);
                    // What asked for `content_bounds` in this frame was told
                    // the old height.
                    window.on_next_frame(|window, _| window.refresh());
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0();

        let layout = button_layout(cx);
        let start_corner = Corners {
            top_left: (radii.top_left - start_padding).max(px(0.)),
            ..Default::default()
        };
        let end_corner = Corners {
            top_right: radii.top_right,
            ..Default::default()
        };

        // The bar moves the window by any press in it that no control took.
        // Its free space and its title are the window's chrome as well, and
        // stay so under a menu or a modal dialog: `drag_layer` draws them
        // over the bar, less what is `taken`. That is each direct child and
        // each window control, over the box it is laid out at.
        let taken = crate::chrome::Taken::default();
        let drag = crate::chrome::Drag::new("fluent-title-bar-press", window, cx);
        let window_controls = |side, buttons, corners, on_close, window: &mut Window, cx: &App| {
            window_controls(side, buttons, corners, controls, on_close, window, cx)
                .into_iter()
                .map(|control| crate::chrome::taken(control, &taken))
                .collect::<Vec<_>>()
        };

        // On macOS the native traffic lights stay on the physical left edge
        // (GPUI places them with a left-relative offset and does not report a
        // system-mirrored caption), so their clearance stays on the left while
        // RTL content gets logical start padding on the right edge. On Linux
        // and Windows the caption buttons stay where the platform puts them,
        // and the start padding moves inside the content row so it never pushes
        // right-side caption buttons away from the window corner.
        // Native full screen hides the traffic lights. Read the window on
        // every render so system-initiated transitions follow the resize too.
        let outer_left_padding = if is_macos && window.is_fullscreen() {
            if rtl { Pixels::ZERO } else { content_inset }
        } else if is_macos || !rtl {
            start_padding
        } else {
            px(0.)
        };

        let mut bar = drag
            .attach(div().id("fluent-title-bar"), window)
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .w_full()
            // An application's own height stands, below the least one too.
            .when(self.style.size.height.is_none(), |this| {
                this.min_h(least_height)
            })
            .pl(outer_left_padding)
            .bg(background)
            .text_color(foreground)
            .text_size(caption.size)
            .line_height(caption.line_height)
            .font_family(font_family)
            .font_features(font_features)
            .rounded_tl(radii.top_left)
            .rounded_tr(radii.top_right)
            // Linux puts its window controls wherever the desktop's button
            // layout says, which can be the start edge.
            .when(
                is_linux && self.window_controls && client_decorated,
                |this| {
                    this.children(window_controls(
                        "start",
                        layout.left,
                        start_corner,
                        self.on_close.clone(),
                        window,
                        cx,
                    ))
                },
            )
            .child(
                h_flex()
                    .id("fluent-title-bar-content")
                    .flex_row_dir(cx)
                    // Stretched, not `h_full`: the bar has no height of its
                    // own for a percentage to be of.
                    .map(stretched)
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap(px(8.))
                    .when(rtl, |this| this.pr(content_inset))
                    .when_some(self.title, |this, title| {
                        this.child(
                            Text::new(title)
                                .presentational(true)
                                .with_role(TextRole::Caption1),
                        )
                    })
                    .children(
                        self.children
                            .into_iter()
                            .map(|child| crate::chrome::taken(child, &taken)),
                    )
                    .child(measure_content),
            )
            .child(measure)
            .when(self.window_controls && !is_macos, |this| {
                this.children(window_controls(
                    "end",
                    layout.right,
                    end_corner,
                    self.on_close,
                    window,
                    cx,
                ))
            })
            .child(crate::chrome::drag_layer(drag, taken.clone(), window, cx))
            .refine_style(&self.style);

        if translucent
            && let Some(fill) = bar.style().background.as_mut()
            && let Some(color) = fill.color()
        {
            *fill = color.opacity(TITLE_BAR_TINT).into();
        }

        bar
    }
}

/// Makes `element` as tall as the flex row it is in.
fn stretched<E: Styled>(mut element: E) -> E {
    element.style().align_self = Some(AlignSelf::Stretch);
    element
}

/// The title each window was last given by its bar: the platforms do not all
/// say what a window's title is, and it is set only when it changes.
#[derive(Default)]
struct WindowTitles(HashMap<WindowId, SharedString>);

impl Global for WindowTitles {}

/// Gives the window `title`, unless its bar already has.
fn name_window(title: &SharedString, window: &mut Window, cx: &mut App) {
    let id = window.window_handle().window_id();
    let titles = &mut cx.default_global::<WindowTitles>().0;
    if titles.get(&id) != Some(title) {
        titles.insert(id, title.clone());
        window.set_window_title(title);
    }
}

/// The colours a window control button paints in.
#[derive(Clone, Copy)]
struct ControlColors {
    foreground: Hsla,
    hover: Hsla,
    pressed: Hsla,
    on_highlight: Hsla,
    close_hover: Hsla,
    close_pressed: Hsla,
    on_close: Hsla,
}

impl ControlColors {
    fn new(cx: &App) -> Self {
        let c = &cx.fluent().colors;
        Self {
            foreground: c.neutral_foreground_1,
            on_highlight: if cx.fluent().appearance.is_high_contrast() {
                c.neutral_foreground_1_hover
            } else {
                c.neutral_foreground_1
            },
            hover: c.subtle_background_hover,
            pressed: c.subtle_background_pressed,
            // Closing a window is the one destructive thing the caption can
            // do, and every desktop marks it in red.
            close_hover: c.status_danger_background_3,
            close_pressed: c.status_danger_background_3_pressed,
            on_close: c.neutral_foreground_on_brand,
        }
    }
}

fn button_layout(_cx: &App) -> WindowButtonLayout {
    #[cfg(target_os = "linux")]
    {
        _cx.button_layout()
            .unwrap_or_else(WindowButtonLayout::linux_default)
    }
    #[cfg(not(target_os = "linux"))]
    {
        WindowButtonLayout {
            left: [None; gpui_kit::MAX_BUTTONS_PER_SIDE],
            right: [
                Some(WindowButton::Minimize),
                Some(WindowButton::Maximize),
                Some(WindowButton::Close),
            ],
        }
    }
}

fn window_controls(
    side: &'static str,
    buttons: [Option<WindowButton>; gpui_kit::MAX_BUTTONS_PER_SIDE],
    corners: Corners<Pixels>,
    colors: ControlColors,
    on_close: Option<CloseHandler>,
    window: &mut Window,
    cx: &App,
) -> Vec<AnyElement> {
    // The desktop declares which controls it can honour: a tiling compositor
    // may support neither minimise nor maximise.
    let supported = window.window_controls();
    let buttons: Vec<WindowButton> = buttons
        .into_iter()
        .flatten()
        .filter(|button| match button {
            WindowButton::Minimize => supported.minimize,
            WindowButton::Maximize => supported.maximize,
            WindowButton::Close => true,
        })
        .collect();
    let count = buttons.len();
    let maximized = window.is_maximized();

    buttons
        .into_iter()
        .enumerate()
        .map(|(ix, button)| {
            let is_close = matches!(button, WindowButton::Close);
            let glyph = match button {
                WindowButton::Minimize => IconName::WindowMinimize,
                WindowButton::Maximize if maximized => IconName::WindowRestore,
                WindowButton::Maximize => IconName::WindowMaximize,
                WindowButton::Close => IconName::WindowClose,
            };
            let area = match button {
                WindowButton::Minimize => WindowControlArea::Min,
                WindowButton::Maximize => WindowControlArea::Max,
                WindowButton::Close => WindowControlArea::Close,
            };
            // Only the outermost button meets the window's corner.
            let radii = Corners {
                top_left: if ix == 0 { corners.top_left } else { px(0.) },
                top_right: if ix + 1 == count {
                    corners.top_right
                } else {
                    px(0.)
                },
                ..Default::default()
            };
            let (hover_bg, pressed_bg, hover_fg) = if is_close {
                (colors.close_hover, colors.close_pressed, colors.on_close)
            } else {
                (colors.hover, colors.pressed, colors.on_highlight)
            };
            let on_close = on_close.clone();
            let id = SharedString::from(format!("window-control-{side}-{ix}"));
            let pointer = Hover::of(id.clone(), window);
            let hovered = pointer.is_on();
            // GPUI paints a glyph in the colour set on the glyph itself, not
            // one inherited from the control, so the glyph takes the
            // pointer's colour itself, and follows a press through the
            // control's group.
            let glyph = Icon::new(glyph)
                .into_svg(GLYPH_EDGE, colors.foreground)
                .when(hovered, |glyph| glyph.text_color(hover_fg))
                // Following a press needs element state, which needs an id.
                .id("glyph")
                .group_pressed(id.clone(), move |style| style.text_color(hover_fg));
            #[cfg(all(
                test,
                feature = "dialog",
                feature = "menu",
                feature = "popover",
                feature = "button"
            ))]
            let glyph = tests::SeenGlyph::new(id.clone(), glyph);

            let control = div()
                .id(id.clone())
                .group(id)
                .relative()
                .flex()
                .flex_none()
                .w(CONTROL_WIDTH)
                .map(stretched)
                .items_center()
                .justify_center()
                .rounded_tl(radii.top_left)
                .rounded_tr(radii.top_right)
                .hover_on(hovered, |style| style.bg(hover_bg))
                .active(|style| style.bg(pressed_bg))
                // A window control is window chrome: it is drawn over a modal
                // dialog's scrim, and a press on it is not one outside a menu.
                .occlude()
                .child(crate::chrome::mark())
                // Windows routes caption clicks through its own hit test, so
                // the button only has to declare which area it is.
                .when(cfg!(target_os = "windows"), |this| {
                    this.window_control_area(area)
                })
                .when(!cfg!(target_os = "windows"), |this| {
                    this.on_mouse_down(MouseButton::Left, |_, window, cx| {
                        window.prevent_default();
                        cx.stop_propagation();
                    })
                    .on_click(move |event, window, cx| {
                        cx.stop_propagation();
                        match button {
                            WindowButton::Minimize => window.minimize_window(),
                            WindowButton::Maximize => window.zoom_window(),
                            WindowButton::Close => match on_close.as_ref() {
                                Some(handler) => handler(event, window, cx),
                                None => window.remove_window(),
                            },
                        }
                    })
                })
                .child(glyph);
            crate::chrome::lift(pointer.track(control), window, cx)
        })
        .collect()
}

#[cfg(all(
    test,
    feature = "dialog",
    feature = "menu",
    feature = "popover",
    feature = "button"
))]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use super::*;
    use crate::{Menu, MenuItem};
    use gpui_kit::test::{TestEventExt as _, TestWindowExt as _};
    use gpui_kit::{
        AppContext as _, Context, Element, ElementId, GlobalElementId, InputEvent as _,
        InspectorElementId, LayoutId, Modifiers, MouseDownEvent, MouseUpEvent, Render, Stateful,
        Svg, TestAppContext, point, size,
    };

    thread_local! {
        /// The colour each window control's glyph was last painted in, by
        /// the control's id.
        static GLYPHS: std::cell::RefCell<std::collections::HashMap<SharedString, Hsla>> =
            std::cell::RefCell::default();
    }

    /// A window control's glyph, which notes the colour it is painted in:
    /// a glyph is a sprite, and the scene a test can read holds no sprites.
    pub(super) struct SeenGlyph {
        control: SharedString,
        svg: Stateful<Svg>,
    }

    impl SeenGlyph {
        pub(super) fn new(control: SharedString, svg: Stateful<Svg>) -> Self {
            Self { control, svg }
        }
    }

    impl Element for SeenGlyph {
        type RequestLayoutState = <Stateful<Svg> as Element>::RequestLayoutState;
        type PrepaintState = <Stateful<Svg> as Element>::PrepaintState;

        fn id(&self) -> Option<ElementId> {
            Element::id(&self.svg)
        }

        fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
            None
        }

        fn request_layout(
            &mut self,
            id: Option<&GlobalElementId>,
            inspector_id: Option<&InspectorElementId>,
            window: &mut Window,
            cx: &mut App,
        ) -> (LayoutId, Self::RequestLayoutState) {
            Element::request_layout(&mut self.svg, id, inspector_id, window, cx)
        }

        fn prepaint(
            &mut self,
            id: Option<&GlobalElementId>,
            inspector_id: Option<&InspectorElementId>,
            bounds: Bounds<Pixels>,
            request_layout: &mut Self::RequestLayoutState,
            window: &mut Window,
            cx: &mut App,
        ) -> Self::PrepaintState {
            Element::prepaint(
                &mut self.svg,
                id,
                inspector_id,
                bounds,
                request_layout,
                window,
                cx,
            )
        }

        fn paint(
            &mut self,
            id: Option<&GlobalElementId>,
            inspector_id: Option<&InspectorElementId>,
            bounds: Bounds<Pixels>,
            request_layout: &mut Self::RequestLayoutState,
            prepaint: &mut Self::PrepaintState,
            window: &mut Window,
            cx: &mut App,
        ) {
            // The colour GPUI's own paint is about to use.
            let style = self.svg.interactivity().compute_style(id, None, window, cx);
            if let Some(color) = style.text.color {
                GLYPHS.with_borrow_mut(|glyphs| glyphs.insert(self.control.clone(), color));
            }
            Element::paint(
                &mut self.svg,
                id,
                inspector_id,
                bounds,
                request_layout,
                prepaint,
                window,
                cx,
            );
        }
    }

    // The Close control fills with the danger colour under the pointer, and
    // its glyph has to change to the colour that fill is paired with. A glyph
    // is painted in its own colour, so the control's hover style alone leaves
    // it dark on red. Over a modal dialog's scrim the controls are drawn in
    // the chrome layer, and follow the pointer there as well.
    #[gpui_kit::test]
    fn a_window_controls_glyph_follows_the_pointer_with_and_without_a_modal(
        cx: &mut TestAppContext,
    ) {
        use fluent_theme::{FluentAppearance, FluentTheme};

        for appearance in [
            FluentAppearance::Light,
            FluentAppearance::Dark,
            FluentAppearance::HighContrast,
        ] {
            let cx = &mut cx.new_app();
            cx.update(crate::init);
            cx.update(|cx| FluentTheme::change(appearance, cx));
            check_caption_glyphs(cx);
        }
    }

    fn check_caption_glyphs(cx: &mut TestAppContext) {
        struct ControlsView(crate::DialogHandle);
        impl Render for ControlsView {
            fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                let controls = window_controls(
                    "seen",
                    [
                        Some(WindowButton::Minimize),
                        Some(WindowButton::Maximize),
                        Some(WindowButton::Close),
                    ],
                    Corners::default(),
                    ControlColors::new(cx),
                    Some(Rc::new(|_, _, _| {})),
                    window,
                    cx,
                );
                assert_eq!(controls.len(), 3);
                div()
                    .size_full()
                    .child(div().flex().h(TITLE_BAR_HEIGHT).children(controls))
                    .child(crate::Dialog::new("dlg", &self.0).title("Title"))
            }
        }
        let seen = |ix: usize| {
            let id = SharedString::from(format!("window-control-seen-{ix}"));
            GLYPHS.with_borrow(|glyphs| glyphs.get(&id).copied())
        };
        for modal in [false, true] {
            let dialog = crate::DialogHandle::new(modal);
            let handle = cx.open_window(size(px(960.), px(640.)), {
                let dialog = dialog.clone();
                move |window, cx| {
                    let view = cx.new(|_| ControlsView(dialog));
                    gpui_kit::base::Root::new(view, window, cx)
                }
            });
            cx.update_window(handle.into(), |_, window, cx| {
                GLYPHS.with_borrow_mut(|glyphs| glyphs.clear());
                let colors = ControlColors::new(cx);
                // The test pointer starts at the first button’s top-left corner.
                window.pointer_move(point(CONTROL_WIDTH, TITLE_BAR_HEIGHT * 2.), None, cx);
                let center =
                    |ix: usize| point(CONTROL_WIDTH * (ix as f32 + 0.5), TITLE_BAR_HEIGHT / 2.);
                window.render_frame(cx);
                window.render_frame(cx);
                for ix in 0..3 {
                    assert_eq!(
                        seen(ix),
                        Some(colors.foreground),
                        "modal {modal}, control {ix} at rest"
                    );
                }
                for hovered in 0..3 {
                    window.pointer_move(center(hovered), None, cx);
                    window.render_frame(cx);
                    for ix in 0..3 {
                        let expected = if ix == hovered && ix == 2 {
                            colors.on_close
                        } else if ix == hovered && cx.fluent().appearance.is_high_contrast() {
                            cx.fluent().colors.neutral_foreground_1_hover
                        } else {
                            colors.foreground
                        };
                        assert_eq!(
                            seen(ix),
                            Some(expected),
                            "modal {modal}, control {ix} with the pointer on control {hovered}"
                        );
                    }
                }
                // Held down, Close keeps the colour its pressed fill is
                // paired with.
                let _ = window.dispatch_event(
                    MouseDownEvent {
                        button: MouseButton::Left,
                        position: center(2),
                        modifiers: Modifiers::default(),
                        click_count: 1,
                        first_mouse: false,
                    }
                    .to_platform_input(),
                    cx,
                );
                window.render_frame(cx);
                assert_eq!(
                    seen(2),
                    Some(colors.on_close),
                    "modal {modal}, Close held down"
                );
                let _ = window.dispatch_event(
                    MouseUpEvent {
                        button: MouseButton::Left,
                        position: center(2),
                        modifiers: Modifiers::default(),
                        click_count: 1,
                    }
                    .to_platform_input(),
                    cx,
                );
                window.pointer_move(point(px(480.), px(600.)), None, cx);
                window.render_frame(cx);
                assert_eq!(
                    seen(2),
                    Some(colors.foreground),
                    "modal {modal}, Close with the pointer gone"
                );
                assert_eq!(dialog.is_open(), modal);
            })
            .unwrap();
        }
    }

    // Windows consumes both events in its native caption handler. The test
    // window can check propagation, but only client controls call on_close.
    fn click_caption(window: &mut Window, cx: &mut App, native: bool) {
        let pos = point(CONTROL_WIDTH / 2., TITLE_BAR_HEIGHT / 2.);
        window.pointer_move(pos, None, cx);
        let down = window.dispatch_event(
            MouseDownEvent {
                button: MouseButton::Left,
                position: pos,
                modifiers: Modifiers::default(),
                click_count: 1,
                first_mouse: false,
            }
            .to_platform_input(),
            cx,
        );
        window.render_frame(cx);
        let up = window.dispatch_event(
            MouseUpEvent {
                button: MouseButton::Left,
                position: pos,
                modifiers: Modifiers::default(),
                click_count: 1,
            }
            .to_platform_input(),
            cx,
        );
        if native {
            assert!(
                down.propagate,
                "Windows non-client caption down must propagate so handle_nc_mouse_down_msg arms the caption button"
            );
            assert!(
                up.propagate,
                "Windows non-client caption up must propagate so handle_nc_mouse_up_msg runs the caption action"
            );
        }
        window.render_frame(cx);
    }

    #[gpui_kit::test]
    fn caption_control_closes_menu_and_activates_in_one_click(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let closes = Rc::new(Cell::new(0usize));
        struct CaptionView(Rc<Cell<usize>>);
        impl Render for CaptionView {
            fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                let closes = self.0.clone();
                let colors = ControlColors::new(cx);
                let buttons = [Some(WindowButton::Close), None, None];
                let controls = window_controls(
                    "test",
                    buttons,
                    Corners::default(),
                    colors,
                    Some(Rc::new(move |_, _, _| closes.set(closes.get() + 1))),
                    window,
                    cx,
                );
                div()
                    .size_full()
                    .child(div().flex().h(TITLE_BAR_HEIGHT).children(controls))
                    .child(
                        Menu::new("menu")
                            .at(point(px(200.), px(80.)))
                            .default_open(true)
                            .item(MenuItem::new("cmd", "Action")),
                    )
            }
        }
        let h = cx.open_window(size(px(640.), px(480.)), {
            let closes = closes.clone();
            move |window, cx| {
                let content = cx.new(|_| CaptionView(closes));
                gpui_kit::base::Root::new(content, window, cx)
            }
        });
        cx.update_window(h.into(), |_, window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
            assert!(window.try_find("cmd").is_some());
            click_caption(window, cx, cfg!(target_os = "windows"));
            assert!(window.try_find("cmd").is_none());
        })
        .unwrap();
        assert_eq!(closes.get(), usize::from(!cfg!(target_os = "windows")));
    }

    // A popover defers its content, so the dialog inside it registers its
    // scrim in a later prepaint round than the lifted caption control.
    #[gpui_kit::test]
    fn a_dialog_in_a_popover_covers_the_page_and_not_the_close_control(cx: &mut TestAppContext) {
        use crate::{Button, Dialog, DialogHandle, Popover};

        struct Caption {
            dialog: DialogHandle,
            closes: Rc<Cell<usize>>,
            actions: Rc<Cell<usize>>,
            renders: usize,
        }

        impl Render for Caption {
            fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                self.renders += 1;
                assert!(self.renders < 100, "the nested dialog keeps redrawing");
                let closes = self.closes.clone();
                let actions = self.actions.clone();
                let controls = window_controls(
                    "nested",
                    [Some(WindowButton::Close), None, None],
                    Corners::default(),
                    ControlColors::new(cx),
                    Some(Rc::new(move |_, _, _| closes.set(closes.get() + 1))),
                    window,
                    cx,
                );
                div()
                    .size_full()
                    .child(div().flex().h(TITLE_BAR_HEIGHT).children(controls).child(
                        Button::new("save").label("Save").on_click(move |_, _, _| {
                            actions.set(actions.get() + 1);
                        }),
                    ))
                    .child(
                        Popover::new("host")
                            .trigger(Button::new("open").label("Details"))
                            .open(true)
                            .overlay_closable(false)
                            .child(Dialog::new("dialog", &self.dialog).title("Review")),
                    )
            }
        }

        cx.update(crate::init);
        cx.update(|cx| cx.set_reduce_motion(true));
        let dialog = DialogHandle::new(true);
        let closes = Rc::new(Cell::new(0));
        let actions = Rc::new(Cell::new(0));
        let handle = cx.open_window(size(px(960.), px(640.)), |window, cx| {
            let view = cx.new(|_| Caption {
                dialog: dialog.clone(),
                closes: closes.clone(),
                actions: actions.clone(),
                renders: 0,
            });
            gpui_kit::base::Root::new(view, window, cx)
        });
        let close = point(CONTROL_WIDTH / 2., TITLE_BAR_HEIGHT / 2.);
        for _ in 0..3 {
            cx.run_until_parked();
            cx.update_window(handle.into(), |_, window, cx| window.render_frame(cx))
                .unwrap();
        }
        cx.run_until_parked();
        // Windows handles the click through its native caption area.
        let click = usize::from(!cfg!(target_os = "windows"));
        cx.update_window(handle.into(), |_, window, cx| {
            assert!(window.try_find(crate::dialog::part::BACKDROP).is_some());
            window.pointer_move(close, None, cx);
            assert!(crate::chrome::is_window_chrome(close, window));
            window.pointer_down(close, MouseButton::Left, cx);
            window.pointer_up(close, MouseButton::Left, cx);
            assert!(dialog.is_open(), "the press is the button's");
            assert_eq!((closes.get(), actions.get()), (click, 0));

            let save = window.try_find("save").unwrap().bounds().center();
            window.pointer_move(save, None, cx);
            assert!(!crate::chrome::is_window_chrome(save, window));
            window.pointer_down(save, MouseButton::Left, cx);
            window.pointer_up(save, MouseButton::Left, cx);
            assert!(!dialog.is_open(), "the scrim must take the press");
            assert_eq!((closes.get(), actions.get()), (click, 0));
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle.into(), |_, window, cx| {
            window.pointer_move(close, None, cx);
            assert!(window.try_find(crate::dialog::part::BACKDROP).is_none());
            assert!(window.try_find(crate::popover::part::SURFACE).is_some());
            assert!(crate::chrome::is_window_chrome(close, window));
            window.pointer_down(close, MouseButton::Left, cx);
            window.pointer_up(close, MouseButton::Left, cx);
            assert_eq!((closes.get(), actions.get()), (2 * click, 0));
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn windows_caption_area_passes_both_down_and_up_through(cx: &mut TestAppContext) {
        cx.update(crate::init);
        struct WinCaptionView;
        impl Render for WinCaptionView {
            fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                div()
                    .size_full()
                    .child(crate::chrome::lift(
                        div()
                            .id("win-close")
                            .relative()
                            .w(CONTROL_WIDTH)
                            .h(TITLE_BAR_HEIGHT)
                            .window_control_area(WindowControlArea::Close)
                            .occlude()
                            .child(crate::chrome::mark()),
                        window,
                        cx,
                    ))
                    .child(
                        Menu::new("menu")
                            .at(point(px(200.), px(80.)))
                            .default_open(true)
                            .item(MenuItem::new("cmd", "Action")),
                    )
            }
        }
        let h = cx.open_window(size(px(640.), px(480.)), |window, cx| {
            let content = cx.new(|_| WinCaptionView);
            gpui_kit::base::Root::new(content, window, cx)
        });
        cx.update_window(h.into(), |_, window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
            assert!(window.try_find("cmd").is_some());
            click_caption(window, cx, true);
            assert!(window.try_find("cmd").is_none());
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn caption_controls_pass_through_while_modal_dialog_is_open(cx: &mut TestAppContext) {
        cx.update(crate::init);
        struct ModalCaptionView {
            dialog: crate::DialogHandle,
            closes: Rc<Cell<usize>>,
            area: Option<WindowControlArea>,
            menu: bool,
        }
        impl Render for ModalCaptionView {
            fn render(&mut self, w: &mut Window, c: &mut Context<Self>) -> impl IntoElement {
                let closes = self.closes.clone();
                let cap = if let Some(area) = self.area {
                    crate::chrome::lift(
                        div()
                            .relative()
                            .w(CONTROL_WIDTH)
                            .h(TITLE_BAR_HEIGHT)
                            .window_control_area(area)
                            .occlude()
                            .child(crate::chrome::mark()),
                        w,
                        c,
                    )
                } else {
                    div()
                        .flex()
                        .h(TITLE_BAR_HEIGHT)
                        .children(window_controls(
                            "modal-cap",
                            [Some(WindowButton::Close), None, None],
                            Corners::default(),
                            ControlColors::new(c),
                            Some(Rc::new(move |_, _, _| closes.set(closes.get() + 1))),
                            w,
                            c,
                        ))
                        .into_any_element()
                };
                div().size_full().child(cap).child(
                    crate::Dialog::new("dlg", &self.dialog)
                        .title("Title")
                        .child(
                            Menu::new("m")
                                .at(point(px(350.), px(140.)))
                                .default_open(self.menu)
                                .item(MenuItem::new("cmd", "Test")),
                        ),
                )
            }
        }
        for area in [
            None,
            Some(WindowControlArea::Min),
            Some(WindowControlArea::Max),
            Some(WindowControlArea::Close),
        ] {
            for menu in [false, true] {
                let dialog = crate::DialogHandle::new(true);
                let closes = Rc::new(Cell::new(0));
                let native = area.is_some() || cfg!(target_os = "windows");
                let h = cx.open_window(size(px(960.), px(640.)), {
                    let (dialog, closes) = (dialog.clone(), closes.clone());
                    move |w, c| {
                        let view = c.new(|_| ModalCaptionView {
                            dialog,
                            closes,
                            area,
                            menu,
                        });
                        gpui_kit::base::Root::new(view, w, c)
                    }
                });
                cx.update_window(h.into(), |_, w, c| {
                    w.render_frame(c);
                    w.render_frame(c);
                    assert_eq!(w.try_find("cmd").is_some(), menu);
                    click_caption(w, c, native);
                    assert!(w.try_find("cmd").is_none());
                    assert!(dialog.is_open());
                    assert_eq!(closes.get(), usize::from(!native));
                })
                .unwrap();
            }
        }
    }

    #[gpui_kit::test]
    fn an_app_backdrop_refreshes_the_bar_on_mount_and_release(cx: &mut TestAppContext) {
        use gpui_kit::{AnyWindowHandle, Entity, MouseMoveEvent, base, deferred};

        struct Bar(Rc<Cell<usize>>);
        impl Render for Bar {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let closes = self.0.clone();
                TitleBar::new().w_full().on_close_window(move |_, _, _| {
                    closes.set(closes.get() + 1);
                })
            }
        }

        struct Page {
            bar: Entity<Bar>,
            cached: bool,
            dialog: base::DialogHandle,
        }
        impl Render for Page {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                let bar = if self.cached {
                    self.bar
                        .clone()
                        .cached(StyleRefinement::default().w_full().h(TITLE_BAR_HEIGHT))
                        .into_any_element()
                } else {
                    self.bar.clone().into_any_element()
                };
                // A lower overlay owns the caption again as soon as the
                // modal goes away. A stale lift would leave it clickable.
                div()
                    .size_full()
                    .child(bar)
                    .child(deferred(div().absolute().inset_0().occlude()))
                    .child(deferred(
                        base::Dialog::new(cx)
                            .handle(self.dialog.clone())
                            .backdrop(crate::modal_backdrop(div().size_full().occlude())),
                    ))
            }
        }

        cx.update(crate::init);
        cx.update(|cx| cx.set_reduce_motion(true));
        let viewport = size(px(640.), px(480.));
        let position = point(viewport.width - CONTROL_WIDTH / 2., TITLE_BAR_HEIGHT / 2.);
        for (rooted, cached) in [(true, false), (true, true), (false, true)] {
            let dialog = base::DialogHandle::new(false);
            let closes = Rc::new(Cell::new(0));
            let page = Page {
                bar: cx.new(|_| Bar(closes.clone())),
                cached,
                dialog: dialog.clone(),
            };
            let win: AnyWindowHandle = if rooted {
                cx.open_window(viewport, |w, cx| base::Root::new(cx.new(|_| page), w, cx))
                    .into()
            } else {
                cx.open_window(viewport, |_, _| page).into()
            };
            cx.run_until_parked();
            cx.update_window(win, |_, w, cx| {
                assert_eq!(crate::menu::has_fluent_root(w, cx), rooted);
                assert!(!crate::chrome::is_window_chrome(position, w));
                dialog.open(w, cx);
            })
            .unwrap();
            cx.run_until_parked();
            cx.update_window(win, |_, w, cx| {
                assert!(crate::chrome::is_window_chrome(position, w), "on mount");
                // The nested backdrop was in round two. A cached replay
                // needs that round, with no prepaint mark from the last frame.
                assert!(crate::dialog::scrims_come_after(1, w, cx));
                assert!(!crate::dialog::scrims_come_after(2, w, cx));

                // The pointer helpers draw first, hiding a missing refresh.
                if cfg!(target_os = "linux") {
                    w.dispatch_event(
                        MouseMoveEvent {
                            position,
                            pressed_button: None,
                            modifiers: Modifiers::default(),
                        }
                        .to_platform_input(),
                        cx,
                    );
                    w.dispatch_event(
                        MouseDownEvent {
                            position,
                            button: MouseButton::Left,
                            click_count: 1,
                            first_mouse: false,
                            modifiers: Modifiers::default(),
                        }
                        .to_platform_input(),
                        cx,
                    );
                    w.dispatch_event(
                        MouseUpEvent {
                            position,
                            button: MouseButton::Left,
                            click_count: 1,
                            modifiers: Modifiers::default(),
                        }
                        .to_platform_input(),
                        cx,
                    );
                    assert_eq!(closes.get(), 1);
                    assert!(dialog.is_open());
                }
                dialog.close(w, cx);
            })
            .unwrap();
            // GPUI's test loop can draw the last frame after it drains
            // release observers. Let it collect the dropped paint guard.
            cx.update(|_| {});
            cx.run_until_parked();
            cx.update_window(win, |_, w, cx| {
                assert_eq!(crate::dialog::chrome_priority(w, cx), None);
                assert!(
                    !crate::chrome::is_window_chrome(position, w),
                    "on release, rooted {rooted}, cached {cached}"
                );
                w.remove_window();
            })
            .unwrap();
        }
    }

    /// What a modal dialog is open in, over a caption.
    #[cfg(feature = "drawer")]
    #[derive(Clone, Copy, Debug)]
    enum Host {
        Modal,
        TwoModals,
        Drawer,
        Popover,
    }

    #[cfg(feature = "drawer")]
    impl Host {
        const ALL: [Self; 4] = [Self::Modal, Self::TwoModals, Self::Drawer, Self::Popover];

        fn draw(self, dialogs: &[crate::DialogHandle; 3]) -> gpui_kit::AnyElement {
            let ids = ["dialog-0", "dialog-1", "dialog-2"];
            let dialog = |ix: usize| crate::Dialog::new(ids[ix], &dialogs[ix]).title("Title");
            match self {
                Self::Modal => dialog(0).child(dialog(1)).into_any_element(),
                Self::TwoModals => dialog(0)
                    .child(dialog(1).child(dialog(2)))
                    .into_any_element(),
                Self::Drawer => crate::Drawer::new("host")
                    .overlay()
                    .open(true)
                    .child(dialog(0))
                    .into_any_element(),
                Self::Popover => crate::Popover::new("host")
                    .open(true)
                    .trigger(crate::Button::new("open").label("Details"))
                    .child(dialog(0))
                    .into_any_element(),
            }
        }
    }

    // Windows asks which control area is under the pointer: the first one
    // whose hitbox nothing blocks. The scrim of a dialog inside another
    // overlay is made after the caption's hitboxes, and must not block them.
    #[cfg(feature = "drawer")]
    #[gpui_kit::test]
    fn caption_areas_are_over_the_scrim_of_a_dialog_in_another_overlay(cx: &mut TestAppContext) {
        struct Caption {
            host: Host,
            area: WindowControlArea,
            dialogs: [crate::DialogHandle; 3],
        }
        impl Render for Caption {
            fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                let caption = div()
                    .relative()
                    .w(CONTROL_WIDTH)
                    .h(TITLE_BAR_HEIGHT)
                    .window_control_area(self.area)
                    .occlude()
                    .child(crate::chrome::mark());
                div()
                    .size_full()
                    .child(crate::chrome::lift(caption, window, cx))
                    .child(self.host.draw(&self.dialogs))
            }
        }

        cx.update(crate::init);
        cx.update(|cx| cx.set_reduce_motion(true));
        for host in Host::ALL {
            for area in [
                WindowControlArea::Min,
                WindowControlArea::Max,
                WindowControlArea::Close,
                WindowControlArea::Drag,
            ] {
                let dialogs: [_; 3] = std::array::from_fn(|_| crate::DialogHandle::new(true));
                let handle = cx.open_window(size(px(960.), px(640.)), {
                    let dialogs = dialogs.clone();
                    move |window, cx| {
                        let view = cx.new(|_| Caption {
                            host,
                            area,
                            dialogs,
                        });
                        gpui_kit::base::Root::new(view, window, cx)
                    }
                });
                for _ in 0..4 {
                    cx.run_until_parked();
                    cx.update_window(handle.into(), |_, window, cx| window.render_frame(cx))
                        .unwrap();
                }
                cx.run_until_parked();
                cx.update_window(handle.into(), |_, window, cx| {
                    let position = point(CONTROL_WIDTH / 2., TITLE_BAR_HEIGHT / 2.);
                    window.pointer_move(position, None, cx);
                    assert!(
                        crate::chrome::is_window_chrome(position, window),
                        "{host:?}: the scrim covers {area:?}"
                    );
                    click_caption(window, cx, true);
                    assert!(
                        dialogs.iter().all(|dialog| dialog.is_open()),
                        "{host:?}: a click on {area:?} closed a dialog"
                    );
                })
                .unwrap();
            }
        }
    }

    // An application may cut its title bar, or hide it in a strip of no
    // height. What is cut away is not the window's any more: a press there is
    // on what is drawn there, and on Windows the system must find neither a
    // control nor a caption to move the window by.
    #[cfg(feature = "drawer")]
    #[gpui_kit::test]
    fn a_cut_title_bar_answers_only_where_it_is_visible(cx: &mut TestAppContext) {
        const WIDTH: Pixels = px(960.);
        struct Cut {
            strip: Pixels,
            host: Option<Host>,
            dialogs: [crate::DialogHandle; 3],
            closes: Rc<Cell<usize>>,
        }
        impl Render for Cut {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let closes = self.closes.clone();
                div()
                    .size_full()
                    .child(
                        div().h(self.strip).overflow_hidden().child(
                            crate::TitleBar::new()
                                .w_full()
                                .title("Title")
                                .on_close_window(move |_, _, _| closes.set(closes.get() + 1)),
                        ),
                    )
                    .children(self.host.map(|host| host.draw(&self.dialogs)))
            }
        }

        cx.update(crate::init);
        cx.update(|cx| cx.set_reduce_motion(true));
        let close = WIDTH - CONTROL_WIDTH / 2.;
        for host in [None].into_iter().chain(Host::ALL.map(Some)) {
            for strip in [px(0.), TITLE_BAR_HEIGHT / 2., TITLE_BAR_HEIGHT] {
                let dialogs: [_; 3] = std::array::from_fn(|_| crate::DialogHandle::new(true));
                let closes = Rc::new(Cell::new(0));
                let handle = cx.open_window(size(WIDTH, px(640.)), {
                    let (dialogs, closes) = (dialogs.clone(), closes.clone());
                    move |window, cx| {
                        let view = cx.new(|_| Cut {
                            strip,
                            host,
                            dialogs,
                            closes,
                        });
                        gpui_kit::base::Root::new(view, window, cx)
                    }
                });
                for _ in 0..4 {
                    cx.run_until_parked();
                    cx.update_window(handle.into(), |_, window, cx| window.render_frame(cx))
                        .unwrap();
                }
                cx.run_until_parked();
                cx.update_window(handle.into(), |_, window, cx| {
                    let case = format!("{host:?}, cut to {strip:?}");
                    // The Close button's place and the bar's free space, in
                    // the bar's upper and its lower half.
                    for x in [close, WIDTH / 2.] {
                        for y in [TITLE_BAR_HEIGHT / 4., TITLE_BAR_HEIGHT * 0.75] {
                            let position = point(x, y);
                            window.pointer_move(position, None, cx);
                            assert_eq!(
                                crate::chrome::is_window_chrome(position, window),
                                y < strip,
                                "{case}: chrome at {position:?}"
                            );
                        }
                    }
                    let hidden = point(close, TITLE_BAR_HEIGHT * 0.75);
                    window.pointer_move(hidden, None, cx);
                    window.pointer_down(hidden, MouseButton::Left, cx);
                    window.pointer_up(hidden, MouseButton::Left, cx);
                    // Windows and macOS have the click for themselves.
                    let own_controls = !cfg!(any(target_os = "windows", target_os = "macos"));
                    let whole = strip == TITLE_BAR_HEIGHT;
                    assert_eq!(
                        closes.get(),
                        usize::from(whole && own_controls),
                        "{case}: a press where Close would be"
                    );
                    if host.is_some() {
                        assert_eq!(
                            dialogs.iter().all(|dialog| dialog.is_open()),
                            whole,
                            "{case}: a press beside the bar is the scrim's"
                        );
                    }
                })
                .unwrap();
            }
        }
    }

    #[cfg(feature = "drawer")]
    #[gpui_kit::test]
    fn a_cut_or_scrolled_title_bar_keeps_its_clip_across_hover_cache_and_idle(
        cx: &mut TestAppContext,
    ) {
        use gpui_kit::ScrollHandle;

        const WIDTH: Pixels = px(960.);
        let close_x = WIDTH - CONTROL_WIDTH / 2.;
        let own_controls = !cfg!(any(target_os = "windows", target_os = "macos"));

        cx.update(crate::init);
        cx.update(|cx| cx.set_reduce_motion(true));

        // 1. Single top-level modal (round 1): half-cut bar answers on visible
        //    upper half (click + hover) and not on hidden lower half; idle does
        //    not schedule extra renders.
        struct SingleHalf {
            dialog: crate::DialogHandle,
            closes: Rc<Cell<usize>>,
            renders: Rc<Cell<usize>>,
        }
        impl Render for SingleHalf {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                self.renders.set(self.renders.get() + 1);
                let closes = self.closes.clone();
                div()
                    .size_full()
                    .child(
                        div().h(TITLE_BAR_HEIGHT / 2.).overflow_hidden().child(
                            crate::TitleBar::new()
                                .w_full()
                                .title("Title")
                                .on_close_window(move |_, _, _| closes.set(closes.get() + 1)),
                        ),
                    )
                    .child(crate::Dialog::new("single", &self.dialog).title("Modal"))
            }
        }
        let dialog = crate::DialogHandle::new(true);
        let closes = Rc::new(Cell::new(0));
        let renders = Rc::new(Cell::new(0));
        let h = cx.open_window(size(WIDTH, px(640.)), {
            let (dialog, closes, renders) = (dialog.clone(), closes.clone(), renders.clone());
            move |window, cx| {
                let view = cx.new(|_| SingleHalf {
                    dialog,
                    closes,
                    renders,
                });
                gpui_kit::base::Root::new(view, window, cx)
            }
        });
        for _ in 0..4 {
            cx.run_until_parked();
            cx.update_window(h.into(), |_, w, cx| w.render_frame(cx))
                .unwrap();
        }
        cx.run_until_parked();
        let settled_renders = renders.get();
        cx.run_until_parked();
        assert_eq!(
            renders.get(),
            settled_renders,
            "idle clipped bar must not keep scheduling renders"
        );

        let visible_close = point(close_x, TITLE_BAR_HEIGHT / 4.);
        let hidden_close = point(close_x, TITLE_BAR_HEIGHT * 0.75);
        cx.update_window(h.into(), |_, w, cx| {
            let colors = ControlColors::new(cx);
            // On macOS the system draws the buttons.
            let drawn = |color| (!cfg!(target_os = "macos")).then_some(color);
            // Move over hidden lower half: not chrome, Close stays unhovered.
            GLYPHS.with_borrow_mut(|g| g.clear());
            w.pointer_move(hidden_close, None, cx);
            w.render_frame(cx);
            w.render_frame(cx);
            assert!(!crate::chrome::is_window_chrome(hidden_close, w));
            assert_eq!(
                GLYPHS.with_borrow(|g| g.get("window-control-end-2").copied()),
                drawn(colors.foreground),
                "hidden half of Close must not hover"
            );
            // Move over visible upper half: is chrome, Close hovers and clicks.
            w.pointer_move(visible_close, None, cx);
            w.render_frame(cx);
            w.render_frame(cx);
            assert!(crate::chrome::is_window_chrome(visible_close, w));
            assert_eq!(
                GLYPHS.with_borrow(|g| g.get("window-control-end-2").copied()),
                drawn(colors.on_close),
                "visible half of Close must hover"
            );
            w.pointer_down(visible_close, MouseButton::Left, cx);
            w.pointer_up(visible_close, MouseButton::Left, cx);
            assert_eq!(closes.get(), usize::from(own_controls));
            assert!(dialog.is_open(), "visible Close keeps modal open");

            // Clicking hidden lower half dismisses the modal scrim instead.
            w.pointer_move(hidden_close, None, cx);
            w.pointer_down(hidden_close, MouseButton::Left, cx);
            w.pointer_up(hidden_close, MouseButton::Left, cx);
            assert_eq!(closes.get(), usize::from(own_controls));
            assert!(!dialog.is_open(), "hidden half must reach scrim");
        })
        .unwrap();

        // 2. Scrolled bar: scrolled up halfway in a scroll container at y=20..84.
        struct ScrolledBar {
            scroll: ScrollHandle,
            dialog: crate::DialogHandle,
            closes: Rc<Cell<usize>>,
        }
        impl Render for ScrolledBar {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let closes = self.closes.clone();
                div()
                    .size_full()
                    .pt(px(20.))
                    .child(
                        div()
                            .id("bar-scroll")
                            .h(px(64.))
                            .w_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        crate::TitleBar::new()
                                            .w_full()
                                            .title("Scrolled")
                                            .on_close_window(move |_, _, _| {
                                                closes.set(closes.get() + 1)
                                            }),
                                    )
                                    .child(div().h(px(300.))),
                            ),
                    )
                    .child(crate::Dialog::new("dlg", &self.dialog).title("Modal"))
            }
        }
        let scroll = ScrollHandle::new();
        let dialog = crate::DialogHandle::new(true);
        let closes = Rc::new(Cell::new(0));
        let h = cx.open_window(size(WIDTH, px(640.)), {
            let (scroll, dialog, closes) = (scroll.clone(), dialog.clone(), closes.clone());
            move |window, cx| {
                let view = cx.new(|_| ScrolledBar {
                    scroll,
                    dialog,
                    closes,
                });
                gpui_kit::base::Root::new(view, window, cx)
            }
        });
        cx.update_window(h.into(), |_, w, cx| {
            w.render_frame(cx);
            scroll.set_offset(point(px(0.), -(TITLE_BAR_HEIGHT / 2.)));
            w.refresh();
            w.render_frame(cx);
            w.render_frame(cx);
            // Bar originally at y=20..52, scrolled up 16px -> y=4..36, clipped to y=20..84.
            let hidden_top = point(close_x, px(12.));
            let visible_bot = point(close_x, px(28.));
            w.pointer_move(hidden_top, None, cx);
            assert!(
                !crate::chrome::is_window_chrome(hidden_top, w),
                "scrolled-off top half must not be chrome"
            );
            w.pointer_move(visible_bot, None, cx);
            assert!(
                crate::chrome::is_window_chrome(visible_bot, w),
                "visible bottom half of scrolled bar must be chrome"
            );
            w.pointer_down(visible_bot, MouseButton::Left, cx);
            w.pointer_up(visible_bot, MouseButton::Left, cx);
            assert_eq!(closes.get(), usize::from(own_controls));
            assert!(dialog.is_open());
        })
        .unwrap();

        // 3. Cached bar view inside a parent whose strip height changes without
        //    notifying the child view.
        struct CachedBar {
            renders: Rc<Cell<usize>>,
        }
        impl Render for CachedBar {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                self.renders.set(self.renders.get() + 1);
                crate::TitleBar::new().w_full().title("Cached")
            }
        }
        struct CachedHost {
            strip: Rc<Cell<Pixels>>,
            bar: gpui_kit::Entity<CachedBar>,
            dialog: crate::DialogHandle,
        }
        impl Render for CachedHost {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div()
                    .size_full()
                    .child(
                        div().h(self.strip.get()).overflow_hidden().child(
                            self.bar
                                .clone()
                                .cached(StyleRefinement::default().w_full().h(TITLE_BAR_HEIGHT)),
                        ),
                    )
                    .child(crate::Dialog::new("dlg", &self.dialog).title("Modal"))
            }
        }
        let strip = Rc::new(Cell::new(TITLE_BAR_HEIGHT / 2.));
        let bar_renders = Rc::new(Cell::new(0));
        let dialog = crate::DialogHandle::new(true);
        let host_entity: Rc<RefCell<Option<gpui_kit::Entity<CachedHost>>>> = Rc::default();
        let h = cx.open_window(size(WIDTH, px(640.)), {
            let (strip, bar_renders, dialog, host_entity) = (
                strip.clone(),
                bar_renders.clone(),
                dialog.clone(),
                host_entity.clone(),
            );
            move |window, cx| {
                let bar = cx.new(|_| CachedBar {
                    renders: bar_renders,
                });
                let host = cx.new(|_| CachedHost { strip, bar, dialog });
                *host_entity.borrow_mut() = Some(host.clone());
                gpui_kit::base::Root::new(host, window, cx)
            }
        });
        let host = host_entity.borrow().clone().unwrap();
        cx.run_until_parked();
        cx.update_window(h.into(), |_, w, cx| {
            w.render_frame(cx);
            w.render_frame(cx);
        })
        .unwrap();
        cx.run_until_parked();
        let before_reuse = bar_renders.get();
        // Same strip height, notify only host: cached bar view is reused
        // without calling `window.refresh()`, and its lifted chrome clip holds.
        cx.update(|cx| host.update(cx, |_, cx| cx.notify()));
        cx.run_until_parked();
        assert_eq!(
            bar_renders.get(),
            before_reuse,
            "bar view should be reused from cache when clip is unchanged"
        );
        cx.update_window(h.into(), |_, w, _| {
            assert!(crate::chrome::is_window_chrome(
                point(close_x, TITLE_BAR_HEIGHT / 4.),
                w
            ));
            assert!(!crate::chrome::is_window_chrome(
                point(close_x, TITLE_BAR_HEIGHT * 0.75),
                w
            ));
        })
        .unwrap();
        // Collapse strip to 0 without notifying bar: content mask change
        // invalidates the cached bar and drops all chrome.
        strip.set(px(0.));
        cx.update(|cx| host.update(cx, |_, cx| cx.notify()));
        cx.run_until_parked();
        assert!(
            bar_renders.get() > before_reuse,
            "mask change must invalidate cached bar"
        );
        cx.update_window(h.into(), |_, w, _| {
            assert!(!crate::chrome::is_window_chrome(
                point(close_x, TITLE_BAR_HEIGHT / 4.),
                w
            ));
            assert!(!crate::chrome::is_window_chrome(
                point(WIDTH / 2., TITLE_BAR_HEIGHT / 4.),
                w
            ));
        })
        .unwrap();
    }
}
