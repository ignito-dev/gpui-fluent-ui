//! The window surface and its client-side decorations.

use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::{Root, RootPlugin};
use gpui_kit::{
    AnyElement, App, Context, Corners, CursorStyle, Decorations, Div, Edges,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, Pixels, Render,
    ResizeEdge, Size, Stateful, Styled, Subscription, Tiling, Window, div,
    prelude::FluentBuilder as _, px, size,
};

/// How wide the drop shadow around a client-decorated window is.
///
/// Only Linux draws its own window frame: macOS and Windows have a server-side
/// frame even when the title bar is the application's.
#[cfg(target_os = "linux")]
const SHADOW_SIZE: Pixels = px(20.);
#[cfg(not(target_os = "linux"))]
const SHADOW_SIZE: Pixels = px(0.);

/// How many more times a new window's size is corrected before it is left
/// alone.
const CORRECTIONS: u8 = 3;

/// How far either side of the frame edge starts a resize.
const RESIZE_HIT_SIZE: Pixels = px(4.);

/// The corner radius of a client-decorated window.
const WINDOW_RADIUS: Pixels = px(8.);

/// Installs Fluent's window surface.
///
/// Registers a [`RootPlugin`] on the Base [`Root`], which gives every window
/// the Fluent canvas colour, type and base font size, and on Linux the
/// client-side frame, shadow and resize edges a custom title bar needs.
pub(crate) fn init(cx: &mut App) {
    Root::register_plugin::<FluentSurface>(cx, FluentSurface::new);
}

/// The Fluent window surface.
pub(crate) struct FluentSurface {
    shadow_room: ShadowRoom,
    _activation: Subscription,
    _focus_lost: Subscription,
    #[cfg(feature = "dialog")]
    _keys: Subscription,
    tab_focus: crate::layout::TabFocus,
    access_keys: crate::access_key::AccessKeyListeners,
}

/// Where a new window is in making room for its own shadow.
///
/// Opening a client-decorated window is a short negotiation, and compositors
/// run it differently. Weston and labwc grant the client-side frame at once.
/// sway grants it, reports a server-side frame for a few frames, then grants
/// it again, and at that last step GPUI sizes the surface from a size the
/// compositor remembered. Each state below is one step of that, taken at most
/// once, and each gives way as soon as the window is a size this did not set,
/// so a window the user or the compositor has resized is left alone.
#[derive(Clone, Copy, Default)]
enum ShadowRoom {
    /// Nothing has been decided: the window has not been drawn untiled yet.
    #[default]
    Unsettled,
    /// The surface was grown around content of this size.
    Grown(Size<Pixels>),
    /// The system took the frame over and the surface was given back the
    /// content's size.
    Returned(Size<Pixels>),
    /// The client-side frame came back around a surface of the wrong size,
    /// which is being put right; the count is the attempts left. sway drops
    /// a resize asked for in the frame the decorations change in.
    Correcting(Size<Pixels>, u8),
    /// The window's size is no longer this type's business.
    Settled,
}

/// GPUI 0.3.0 shows the window before it installs AccessKit, so a screen reader
/// already running can miss the window and its focus. Announce both again
/// if still applicable. Remove this with the next GPUI release (gpui#350).
#[cfg(windows)]
fn announce_visible_window(window: &Window) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::UI::{
        Accessibility::NotifyWinEvent,
        WindowsAndMessaging::{
            CHILDID_SELF, EVENT_OBJECT_FOCUS, EVENT_OBJECT_SHOW, GetForegroundWindow,
            IsWindowVisible, OBJID_CLIENT, OBJID_WINDOW,
        },
    };

    if !window.is_a11y_enabled() {
        return;
    }
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return;
    };
    let hwnd = handle.hwnd.get() as *mut _;
    // SAFETY: GPUI keeps the borrowed HWND alive for these calls on the window thread.
    unsafe {
        if IsWindowVisible(hwnd) != 0 {
            NotifyWinEvent(EVENT_OBJECT_SHOW, hwnd, OBJID_WINDOW, CHILDID_SELF as i32);
            if GetForegroundWindow() == hwnd {
                NotifyWinEvent(EVENT_OBJECT_FOCUS, hwnd, OBJID_CLIENT, CHILDID_SELF as i32);
            }
        }
    }
}

impl FluentSurface {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        #[cfg(windows)]
        announce_visible_window(window);
        #[cfg(feature = "dialog")]
        crate::focus_validation::mark_window_live(window.window_handle().window_id(), cx);
        #[cfg(feature = "menu")]
        crate::menu::register_fluent_root(window, cx);
        #[cfg(any(feature = "dropdown", feature = "messagebar", feature = "politestatus"))]
        crate::live_status::register_live_status_root(window, cx);
        let activation = cx.observe_window_activation(window, |this, window, cx| {
            if window.is_window_active() {
                this.access_keys.activated(cx);
            } else {
                this.tab_focus.clear(window, cx);
                this.access_keys.clear(window, cx);
                #[cfg(feature = "dialog")]
                crate::dialog::clear_swallowed_enter(window.window_handle().window_id(), cx);
                #[cfg(feature = "menu")]
                crate::menu::dismiss_all_on_window_deactivation(window, cx);
            }
        });
        let focus_lost = cx.on_focus_lost(window, |this, window, cx| {
            this.tab_focus.clear(window, cx);
            this.access_keys.clear(window, cx);
            #[cfg(feature = "dialog")]
            crate::focus_validation::on_window_focus_lost(window, cx);
        });
        let tab_focus = crate::layout::TabFocus::new(window, cx);
        Self {
            #[cfg(feature = "dialog")]
            _keys: crate::focus_validation::observe_navigation(window, cx),
            access_keys: crate::access_key::AccessKeyListeners::new(tab_focus.reach(), window, cx),
            tab_focus,
            shadow_room: ShadowRoom::default(),
            _activation: activation,
            _focus_lost: focus_lost,
        }
    }

    /// Makes the size an application asked for the size of its content.
    ///
    /// A client-decorated window draws its shadow inside its own surface, and
    /// GPUI opens the surface at the requested size, so the content would come
    /// out smaller than on a platform whose system draws the frame — by twice
    /// the shadow, in each direction. Growing the surface once by that much
    /// gives the same content size everywhere. Later sizes come from the
    /// compositor, which already speaks in content sizes.
    ///
    /// An application that saves and restores its window size should save
    /// [`Window::inner_window_bounds`], which is the content size, so that the
    /// round trip is stable.
    fn grow_for_shadow(&mut self, window: &mut Window, cx: &mut App) {
        if SHADOW_SIZE == px(0.) {
            return;
        }
        let bounds = window.bounds().size;
        let with_shadow = |content: Size<Pixels>| {
            size(
                content.width + SHADOW_SIZE * 2.,
                content.height + SHADOW_SIZE * 2.,
            )
        };
        let client = match window.window_decorations() {
            Decorations::Client { tiling } => {
                let tiled = tiling.top || tiling.bottom || tiling.left || tiling.right;
                Some(tiled || window.is_maximized() || window.is_fullscreen())
            }
            Decorations::Server => None,
        };
        // Resizes are deferred so they land after this frame has told the
        // platform about the shadow inset, which it needs to place the window.
        let mut redraw = false;
        let mut resize = |to: Size<Pixels>| window.defer(cx, move |window, _| window.resize(to));

        self.shadow_room = match (self.shadow_room, client) {
            // A window that opens with the system's frame, or filling its
            // space, has no shadow to make room for.
            (ShadowRoom::Unsettled, None) => ShadowRoom::Settled,
            (ShadowRoom::Unsettled, Some(true)) => ShadowRoom::Unsettled,
            (ShadowRoom::Unsettled, Some(false)) => {
                resize(with_shadow(bounds));
                ShadowRoom::Grown(bounds)
            }
            (ShadowRoom::Grown(content), None) if bounds == with_shadow(content) => {
                resize(content);
                ShadowRoom::Returned(content)
            }
            (ShadowRoom::Grown(_), None) => ShadowRoom::Settled,
            (ShadowRoom::Grown(content), Some(_)) => ShadowRoom::Grown(content),
            // Still the system's frame: wait while the size is one this set.
            (ShadowRoom::Returned(content), None)
                if bounds == content || bounds == with_shadow(content) =>
            {
                ShadowRoom::Returned(content)
            }
            (ShadowRoom::Returned(_), None) => ShadowRoom::Settled,
            (ShadowRoom::Returned(content), Some(filling)) => {
                if !filling && bounds != with_shadow(content) {
                    resize(with_shadow(content));
                    redraw = true;
                    ShadowRoom::Correcting(content, CORRECTIONS)
                } else {
                    ShadowRoom::Settled
                }
            }
            (ShadowRoom::Correcting(content, left), Some(false))
                if left > 0 && bounds != with_shadow(content) =>
            {
                resize(with_shadow(content));
                redraw = true;
                ShadowRoom::Correcting(content, left - 1)
            }
            (ShadowRoom::Correcting(..), _) => ShadowRoom::Settled,
            (ShadowRoom::Settled, _) => ShadowRoom::Settled,
        };
        if redraw {
            // Nothing else is waiting to draw, and the next step is taken
            // from the next frame.
            window.request_animation_frame();
        }
    }
}

impl Render for FluentSurface {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // The surface contributes no overlay of its own; Base owns the dialog,
        // popover and toast layers.
        div()
    }
}

impl RootPlugin for FluentSurface {
    fn prepare(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Fluent's type and spacing scales are absolute pixels, but
        // application layout uses GPUI's rem helpers. Anchoring rem at 16px —
        // the value a browser uses — makes `text_sm()` Fluent's 14px body and
        // `gap_2()` its 8px step, so an application that reaches for the
        // helpers lands on the scale rather than beside it.
        let rem = cx.fluent().font_size.base_400;
        window.set_rem_size(rem);
        self.access_keys.prepare(window, cx);
        self.grow_for_shadow(window, cx);
        #[cfg(feature = "dialog")]
        crate::focus_validation::on_focus_validation_prepare(window, cx);
        #[cfg(feature = "dialog")]
        crate::dialog::prepare_window(window, cx);
    }

    fn style(&self, surface: &mut Stateful<Div>, window: &mut Window, cx: &mut App) {
        let theme = cx.fluent();
        let background = theme.colors.neutral_background_1;
        let foreground = theme.colors.neutral_foreground_1;
        let family = theme.font_family.clone();
        let features = theme.font_features.clone();
        let body = theme.typography.body_1;

        // `Styled`'s builders consume `self`, and the hook lends the surface,
        // so the canvas is set on the refinement directly. Anything the
        // application sets on its `Root` refines over this afterwards.
        let style = surface.style();
        style.background = Some(background.into());
        style.text.color = Some(foreground);
        style.text.font_family = Some(family);
        style.text.font_features = Some(features);
        style.text.font_size = Some(body.size.into());
        style.text.line_height = Some(body.line_height.into());

        // GPUI clips to rectangles, so the frame's rounded corners do not
        // clip what is inside them. The canvas is the one thing that always
        // reaches every corner, so it is rounded itself. Anything else an
        // application paints into a corner of the window has to do the same,
        // with `window_corner_radii`.
        let radii = window_corner_radii(window);
        style.corner_radii.top_left = Some(radii.top_left.into());
        style.corner_radii.top_right = Some(radii.top_right.into());
        style.corner_radii.bottom_left = Some(radii.bottom_left.into());
        style.corner_radii.bottom_right = Some(radii.bottom_right.into());
    }

    fn decorate(
        &self,
        surface: AnyElement,
        _: &Root,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        self.tab_focus.wrap(
            window_frame(surface, window, cx),
            self.access_keys.keys().clone(),
        )
    }
}

/// The corner radii of the current window.
///
/// Zero unless the window draws its own frame, and zero on any corner next to
/// an edge the window is tiled against — a half-rounded tiled window reads as
/// a rendering fault.
pub fn window_corner_radii(window: &Window) -> Corners<Pixels> {
    let Decorations::Client { tiling } = window.window_decorations() else {
        return Corners::default();
    };
    let corner = |rounded: bool| if rounded { WINDOW_RADIUS } else { px(0.) };
    Corners {
        top_left: corner(!tiling.top && !tiling.left),
        top_right: corner(!tiling.top && !tiling.right),
        bottom_left: corner(!tiling.bottom && !tiling.left),
        bottom_right: corner(!tiling.bottom && !tiling.right),
    }
}

/// How far the window surface sits inside the window's viewport on each side.
///
/// A client-decorated window keeps a margin around its surface for the shadow,
/// except along an edge it is tiled against. Anything painted outside the
/// surface's own element tree — a deferred overlay such as a dialog's backdrop
/// — has to be placed with these, or it covers the shadow as well. Zero on
/// every side where the system draws the frame.
pub fn window_content_insets(window: &Window) -> Edges<Pixels> {
    let Decorations::Client { tiling } = window.window_decorations() else {
        return Edges::default();
    };
    let inset = |tiled: bool| if tiled { px(0.) } else { SHADOW_SIZE };
    Edges {
        top: inset(tiling.top),
        right: inset(tiling.right),
        bottom: inset(tiling.bottom),
        left: inset(tiling.left),
    }
}

/// Keep the root ID and the order of overlay hosts stable when decorations change.
fn window_base() -> Stateful<Div> {
    let frame = div().id("fluent-window").size_full();
    #[cfg(feature = "dialog")]
    let frame = frame
        .capture_key_down(crate::dialog::capture_window_key_down)
        .capture_key_up(crate::dialog::capture_window_key_up);
    #[cfg(feature = "menu")]
    let frame = frame.child(crate::menu::root_popup_guard());
    frame
}

/// Wraps the window surface in a client-side frame where the platform needs
/// one, and returns it unchanged where the system draws the frame.
fn window_frame(surface: AnyElement, window: &mut Window, cx: &mut App) -> AnyElement {
    let Decorations::Client { tiling } = window.window_decorations() else {
        let frame = window_base().child(surface);
        #[cfg(any(feature = "dropdown", feature = "messagebar", feature = "politestatus"))]
        let frame = frame.child(crate::live_status::root_live_status_host(window, cx));
        return frame.into_any_element();
    };

    // The platform inset must stay at the full shadow size even while tiled on
    // every side, or the first resize after restoring counts the shadow twice
    // and the window jumps.
    window.set_client_inset(SHADOW_SIZE);
    let radii = window_corner_radii(window);
    window.set_client_corner_radii(radii);

    let fully_tiled = tiling.top && tiling.bottom && tiling.left && tiling.right;
    let visible_shadow = if fully_tiled { px(0.) } else { SHADOW_SIZE };
    let insets = window_content_insets(window);
    let resizable = window.is_resizable() && !fully_tiled;
    let theme = cx.fluent();
    let border = theme.colors.neutral_stroke_2;
    let shadow = theme.shadows.shadow_28.clone();
    let surface_color = theme.colors.neutral_background_1;

    let frame = window_base()
        .relative()
        .pt(insets.top)
        .pb(insets.bottom)
        .pl(insets.left)
        .pr(insets.right)
        .child(
            div()
                .relative()
                .size_full()
                .overflow_hidden()
                .bg(surface_color)
                .rounded_tl(radii.top_left)
                .rounded_tr(radii.top_right)
                .rounded_bl(radii.bottom_left)
                .rounded_br(radii.bottom_right)
                .when(!fully_tiled, |this| this.shadow(shadow))
                .child(surface)
                // A hairline keeps the window readable against a background of
                // the same colour, which a shadow alone does not do on Linux.
                // It is drawn over the content's outermost pixel rather than
                // as a border of this element, so it takes no room from the
                // content: the content is then the size it is on a platform
                // whose system draws the frame.
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .rounded_tl(radii.top_left)
                        .rounded_tr(radii.top_right)
                        .rounded_bl(radii.bottom_left)
                        .rounded_br(radii.bottom_right)
                        .when(!tiling.top, |this| this.border_t_1())
                        .when(!tiling.bottom, |this| this.border_b_1())
                        .when(!tiling.left, |this| this.border_l_1())
                        .when(!tiling.right, |this| this.border_r_1())
                        .border_color(border),
                ),
        );
    #[cfg(any(feature = "dropdown", feature = "messagebar", feature = "politestatus"))]
    let frame = frame.child(crate::live_status::root_live_status_host(window, cx));
    frame
        .when(resizable, |this| {
            this.children(resize_handles(visible_shadow, &tiling, window, cx))
        })
        .into_any_element()
}

/// The invisible bands along the frame's edges and corners that start a resize.
///
/// GPUI binds a cursor to a hitbox, so each band is an element with its own
/// cursor rather than one hit test in a pointer-move handler. A band straddles
/// the visible edge so the pointer can grab it from the shadow outside as well
/// as from the content just inside.
fn resize_handles(shadow: Pixels, tiling: &Tiling, window: &Window, cx: &App) -> Vec<AnyElement> {
    // Corners are grabbed before edges, so they come last and paint on top.
    let edges: [(&'static str, ResizeEdge, bool); 4] = [
        ("top", ResizeEdge::Top, tiling.top),
        ("bottom", ResizeEdge::Bottom, tiling.bottom),
        ("left", ResizeEdge::Left, tiling.left),
        ("right", ResizeEdge::Right, tiling.right),
    ];
    let corners: [(&'static str, ResizeEdge, bool); 4] = [
        ("top-left", ResizeEdge::TopLeft, tiling.top || tiling.left),
        (
            "top-right",
            ResizeEdge::TopRight,
            tiling.top || tiling.right,
        ),
        (
            "bottom-left",
            ResizeEdge::BottomLeft,
            tiling.bottom || tiling.left,
        ),
        (
            "bottom-right",
            ResizeEdge::BottomRight,
            tiling.bottom || tiling.right,
        ),
    ];
    let band = shadow + RESIZE_HIT_SIZE;
    let corner = band + RESIZE_HIT_SIZE;
    let inset = shadow - RESIZE_HIT_SIZE;

    edges
        .into_iter()
        .chain(corners)
        .filter(|(_, _, tiled)| !tiled)
        .map(|(id, edge, _)| {
            let handle = div()
                .id(gpui_kit::SharedString::from(format!("window-resize-{id}")))
                .absolute()
                .map(|this| match edge {
                    ResizeEdge::Top => this.top(inset).left(band).right(band).h(band),
                    ResizeEdge::Bottom => this.bottom(inset).left(band).right(band).h(band),
                    ResizeEdge::Left => this.left(inset).top(band).bottom(band).w(band),
                    ResizeEdge::Right => this.right(inset).top(band).bottom(band).w(band),
                    ResizeEdge::TopLeft => this.top(inset).left(inset).size(corner),
                    ResizeEdge::TopRight => this.top(inset).right(inset).size(corner),
                    ResizeEdge::BottomLeft => this.bottom(inset).left(inset).size(corner),
                    ResizeEdge::BottomRight => this.bottom(inset).right(inset).size(corner),
                })
                .cursor(cursor_for(edge))
                // A resize edge is window chrome: it is drawn over a modal
                // dialog's scrim, and a press on it is not one outside a menu.
                .occlude()
                .child(crate::chrome::mark())
                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    gpui_kit::base::TextSelection::end(window, cx);
                    cx.stop_active_drag(window);
                    cx.stop_propagation();
                    window.start_window_resize(edge);
                });
            crate::chrome::lift(handle, window, cx)
        })
        .collect()
}

fn cursor_for(edge: ResizeEdge) -> CursorStyle {
    match edge {
        ResizeEdge::Top | ResizeEdge::Bottom => CursorStyle::ResizeUpDown,
        ResizeEdge::Left | ResizeEdge::Right => CursorStyle::ResizeLeftRight,
        ResizeEdge::TopLeft | ResizeEdge::BottomRight => CursorStyle::ResizeUpLeftDownRight,
        ResizeEdge::TopRight | ResizeEdge::BottomLeft => CursorStyle::ResizeUpRightDownLeft,
    }
}

#[cfg(all(test, feature = "dialog", feature = "menu"))]
mod tests {
    use super::*;
    use gpui_kit::{
        AppContext as _, InputEvent as _, Modifiers, MouseDownEvent, MouseUpEvent, TestAppContext,
        point, size,
        test::{TestEventExt as _, TestWindowExt as _},
    };

    struct ResizeEdgeDialogView {
        dialog: crate::DialogHandle,
        menu: bool,
    }

    impl Render for ResizeEdgeDialogView {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let menu = crate::Menu::new("m")
                .at(point(px(380.), px(144.)))
                .default_open(self.menu)
                .item(crate::MenuItem::new("cmd", "Action"));
            let mut root = div().relative().size_full().children(resize_handles(
                px(20.),
                &Tiling::default(),
                window,
                cx,
            ));
            if self.dialog.is_open() {
                root = root.child(
                    crate::Dialog::new("dlg", &self.dialog)
                        .title("Modal")
                        .child(menu),
                );
            } else {
                root = root.child(menu);
            }
            root
        }
    }

    #[gpui_kit::test]
    fn resize_edges_pass_through_while_modal_dialog_is_open(cx: &mut TestAppContext) {
        cx.update(crate::init);
        for (modal, menu) in [(false, true), (true, false), (true, true)] {
            let dialog = crate::DialogHandle::new(modal);
            let h = cx.open_window(size(px(960.), px(640.)), {
                let dialog = dialog.clone();
                move |w, c| {
                    let view = c.new(|_| ResizeEdgeDialogView { dialog, menu });
                    Root::new(view, w, c)
                }
            });
            cx.update_window(h.into(), |_, w, c| {
                w.render_frame(c);
                w.render_frame(c);
                assert_eq!(w.try_find("cmd").is_some(), menu);
                let p = point(px(21.), px(270.));
                w.pointer_move(p, None, c);
                assert!(crate::chrome::is_window_chrome(p, w));
                let down = w.dispatch_event(
                    MouseDownEvent {
                        button: MouseButton::Left,
                        position: p,
                        modifiers: Modifiers::default(),
                        click_count: 1,
                        first_mouse: false,
                    }
                    .to_platform_input(),
                    c,
                );
                w.render_frame(c);
                let up = w.dispatch_event(
                    MouseUpEvent {
                        button: MouseButton::Left,
                        position: p,
                        modifiers: Modifiers::default(),
                        click_count: 1,
                    }
                    .to_platform_input(),
                    c,
                );
                w.render_frame(c);
                // The resize handle itself handles down (calls start_window_resize
                // + stop_propagation) and lets up propagate; the modal stays open
                // and any open menu closes.
                assert!(!down.propagate && up.propagate);
                assert_eq!(dialog.is_open(), modal);
                assert!(w.try_find("cmd").is_none());
            })
            .unwrap();
        }
    }
}
