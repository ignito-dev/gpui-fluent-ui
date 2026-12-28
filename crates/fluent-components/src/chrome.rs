//! Window chrome: what in a window is the window's own and not the
//! application's content. That is the free space and the title of a
//! `TitleBar`, a drag strip a component puts in the bar,
//! the caption buttons, and the resize edges of a window the application
//! decorates.
//!
//! While a modal dialog's scrim is drawn, chrome is one layer, above every
//! dialog and its scrim and below every popup: see [`crate::layer`].
//! Each piece is drawn there by the element that owns it, as a hitbox that
//! blocks what is under it. A modal dialog's scrim therefore covers the whole
//! window and knows nothing of the chrome, and a piece of chrome that is no
//! longer drawn is no longer there to be pressed. A piece drawn before the
//! scrim was, on the frame the dialog opens or in a cached view after it, is
//! under the scrim until it is drawn again.
//!
//! A press outside an open menu asks [`is_window_chrome`] where it landed.
//! Each piece answers for itself: its hitbox is listed for as long as a frame
//! that painted it is alive, and is tested against the frame on screen when
//! the press arrives.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use gpui_kit::base::InteractiveElementExt as _;
use gpui_kit::{
    AnyElement, App, Bounds, Decorations, DispatchPhase, Div, Element, ElementId, Entity,
    GlobalElementId, Hitbox, HitboxBehavior, InspectorElementId, InteractiveElement as _,
    IntoElement, LayoutId, MouseButton, MouseDownEvent, MouseUpEvent, ParentElement as _, Pixels,
    Point, Stateful, Styled as _, Window, WindowControlArea, WindowTextSystem, canvas, div, point,
    prelude::FluentBuilder as _, px,
};

/// A window as what has no `App` at hand knows it again. The ids of windows are
/// only an application's own: two on one thread, as two tests, have the same.
/// The text system is the window's own and ends with it.
pub(crate) struct WindowTag(Weak<WindowTextSystem>);

impl WindowTag {
    pub(crate) fn of(window: &Window) -> Self {
        Self(Rc::downgrade(window.text_system()))
    }

    pub(crate) fn is(&self, window: &Window) -> bool {
        self.0.as_ptr() == Rc::as_ptr(window.text_system())
    }

    #[cfg(feature = "title_bar")]
    pub(crate) fn is_open(&self) -> bool {
        self.0.strong_count() > 0
    }
}

thread_local! {
    /// The hitbox of each piece of chrome in a frame that is still alive.
    /// The frame owns the hitbox, through a listener [`mark`] paints, so a
    /// view drawn again from its cache keeps its entries and a piece that is
    /// no longer drawn loses its own.
    static AREAS: RefCell<Vec<(WindowTag, Weak<Hitbox>)>> = const { RefCell::new(Vec::new()) };
}

/// Whether `position` is on the window's chrome in the frame on screen:
/// on a piece of it that nothing drawn over it covers, or outside the
/// window's content altogether, where the system's own resize border is.
pub(crate) fn is_window_chrome(position: Point<Pixels>, window: &Window) -> bool {
    if !Bounds::new(Point::default(), window.viewport_size()).contains(&position) {
        return true;
    }
    AREAS.with_borrow(|areas| {
        areas
            .iter()
            .filter(|(tag, _)| tag.is(window))
            .filter_map(|(_, area)| area.upgrade())
            .any(|area| area.is_hovered_at(position, window))
    })
}

/// Draws `element` in the chrome layer while a modal dialog's scrim is in
/// the window's frame, and where it is otherwise: a dialog that is open but
/// not drawn covers nothing. It keeps its place in the layout, and what
/// clips it there: a part of it that is cut away is not drawn or pressed.
pub(crate) fn lift(element: impl IntoElement, window: &Window, cx: &App) -> AnyElement {
    #[cfg(feature = "dialog")]
    if let Some(priority) = crate::dialog::chrome_priority(window, cx) {
        return (0..after_scrims::MOST_ROUNDS).rev().fold(
            element.into_any_element(),
            |element, round| {
                after_scrims::AfterScrims::new(element, round, priority).into_any_element()
            },
        );
    }
    #[cfg(not(feature = "dialog"))]
    let _ = (window, cx);
    element.into_any_element()
}

/// Defers lifted chrome within its clip so that its hitboxes follow the
/// scrims of nested modal dialogs.
///
/// GPUI's `deferred` leaves the clip behind: what is cut away of a bar would
/// be drawn over the dialog, and a press there would move the window. Each
/// round passes the clip on.
///
/// GPUI 0.3.0 paints deferred elements in the order of their priority, but
/// prepaints them a round at a time: first those the window's content
/// deferred, then those the first round deferred, and so on. The hitbox that
/// is made last is the one on top. The scrim of a dialog inside another
/// dialog, a drawer or a popover is made in a later round than chrome that is
/// deferred once, and took the presses on window buttons drawn over it.
///
/// GPUI orders hit testing by priority itself from the release after 0.3.0
/// (zed-industries/gpui#411). Only the rounds after the first can go then:
/// [`lift`] still has to defer the element once with its clip. Until they go
/// they change nothing there: the priority is the same in every round.
#[cfg(feature = "dialog")]
mod after_scrims {
    use super::*;

    /// GPUI 0.3.0 allows ten rounds in all and hides the current depth.
    /// If a scrim disappears before we learn its round, the bar uses all
    /// six rounds here. That leaves room for four deferred ancestors.
    /// A scrim more than six rounds deeper can take the bar's presses.
    pub(super) const MOST_ROUNDS: usize = 6;

    /// Round zero is where this piece of chrome starts. Defer it once for
    /// paint order, then only while a scrim still needs to prepaint.
    pub(super) struct AfterScrims {
        /// Taken when it is deferred.
        child: Option<AnyElement>,
        round: usize,
        priority: usize,
    }

    impl AfterScrims {
        pub(super) fn new(child: AnyElement, round: usize, priority: usize) -> Self {
            Self {
                child: Some(child),
                round,
                priority,
            }
        }
    }

    impl Element for AfterScrims {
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
            let child = self.child.as_mut().expect("laid out before it is deferred");
            (child.request_layout(window, cx), ())
        }

        fn prepaint(
            &mut self,
            _: Option<&GlobalElementId>,
            _: Option<&InspectorElementId>,
            _: Bounds<Pixels>,
            _: &mut (),
            window: &mut Window,
            cx: &mut App,
        ) {
            // Asked only of a later round: the answer is noted as the round
            // the scrims were found in.
            let defer = self.round == 0 || crate::dialog::scrims_come_after(self.round, window, cx);
            if !defer {
                if let Some(child) = &mut self.child {
                    child.prepaint(window, cx);
                }
            } else if let Some(child) = self.child.take() {
                let mask = window.content_mask();
                window.defer_draw(child, window.element_offset(), self.priority, Some(mask));
            }
        }

        fn paint(
            &mut self,
            _: Option<&GlobalElementId>,
            _: Option<&InspectorElementId>,
            _: Bounds<Pixels>,
            _: &mut (),
            _: &mut (),
            window: &mut Window,
            cx: &mut App,
        ) {
            if let Some(child) = &mut self.child {
                child.paint(window, cx);
            }
        }
    }
}

/// Declares the positioned element this is a child of a piece of chrome, over
/// its whole box. The element occludes and is drawn with [`lift`].
pub(crate) fn mark() -> impl IntoElement {
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        |_, hitbox, window, _| {
            let area = Rc::new(hitbox);
            AREAS.with_borrow_mut(|areas| {
                areas.retain(|(_, area)| area.strong_count() > 0);
                areas.push((WindowTag::of(window), Rc::downgrade(&area)));
            });
            window.on_mouse_event(move |_: &MouseUpEvent, _, _, _| {
                let _keep = &area;
            });
        },
    )
    .absolute()
    .inset_0()
}

/// The boxes in a bar that are not the bar's to drag by: each is noted by
/// [`taken`] as it is laid out, and left out by [`drag_layer`].
pub(crate) type Taken = Rc<RefCell<Vec<Bounds<Pixels>>>>;

/// Notes the box `child` is laid out at, clipped as the child is, in `by`.
pub(crate) fn taken(child: impl IntoElement, by: &Taken) -> AnyElement {
    TakenElement {
        child: child.into_any_element(),
        by: by.clone(),
    }
    .into_any_element()
}

struct TakenElement {
    child: AnyElement,
    by: Taken,
}

impl Element for TakenElement {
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
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.by
            .borrow_mut()
            .push(bounds.intersect(&window.content_mask().bounds));
        self.child.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}

/// What a press on a drag region does: moves the window, maximises it on a
/// double click, and on Linux opens the window menu.
#[derive(Clone)]
pub(crate) struct Drag {
    /// Whether the left button went down on a region, not on a control in
    /// it, and is still held: only such a press moves the window when the
    /// pointer moves. Every press and every release in the window clears it,
    /// wherever it lands; a press on a region that no control took sets it.
    pressed: Entity<bool>,
}

impl Drag {
    /// The drag behaviour of the element `key` names where this is called.
    pub(crate) fn new(key: impl Into<ElementId>, window: &mut Window, cx: &mut App) -> Self {
        Self {
            pressed: window.use_keyed_state(key, cx, |_, _| false),
        }
    }

    /// Makes `element` a drag region. A press a control inside it took is
    /// the control's: a button, a menu's trigger, the search field. Such a
    /// press has moved the focus, which marks it handled before it gets
    /// here, or was stopped on its way. It must not move the window, and on
    /// Windows it must stop here: Windows takes a press on a drag region
    /// that the application lets go on as the start of a window move, and
    /// eats the release, so the control would never be clicked.
    pub(crate) fn attach(&self, element: Stateful<Div>, window: &Window) -> Stateful<Div> {
        let is_linux = cfg!(target_os = "linux");
        let client_decorated = matches!(window.window_decorations(), Decorations::Client { .. });
        let (clear, down, moved) = (
            self.pressed.clone(),
            self.pressed.clone(),
            self.pressed.clone(),
        );
        element
            // Windows reports a drag region to the system so the caption
            // behaves like a native one, snap layouts included.
            .window_control_area(WindowControlArea::Drag)
            .when(is_linux, |this| {
                this.on_double_click(|_, window, _| window.zoom_window())
            })
            .when(cfg!(target_os = "macos"), |this| {
                this.on_double_click(|_, window, _| window.titlebar_double_click())
            })
            .when(is_linux && client_decorated, |this| {
                this.on_mouse_down(MouseButton::Right, |event, window, _| {
                    window.show_window_menu(event.position)
                })
            })
            // A listener of the region's own hears only what is over the
            // region, and a click that ended on it would leave it armed for
            // a press that began somewhere else and was dragged across it.
            .child(
                canvas(
                    |_, _, _| (),
                    move |_, _, window, _| {
                        let released = clear.clone();
                        window.on_mouse_event(move |_: &MouseDownEvent, phase, _, cx| {
                            if phase == DispatchPhase::Capture {
                                clear.update(cx, |pressed, _| *pressed = false);
                            }
                        });
                        window.on_mouse_event(move |_: &MouseUpEvent, _, _, cx| {
                            released.update(cx, |pressed, _| *pressed = false);
                        });
                    },
                )
                .absolute(),
            )
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                if window.default_prevented() {
                    cx.stop_propagation();
                    return;
                }
                down.update(cx, |pressed, _| *pressed = true);
                gpui_kit::base::GlobalState::suppress_text_selection(cx);
            })
            // On Linux and macOS the window moves once the pointer does with
            // the button down.
            .on_mouse_move(move |event, window, cx| {
                if event.pressed_button != Some(MouseButton::Left) {
                    moved.update(cx, |pressed, _| *pressed = false);
                    return;
                }
                if !*moved.read(cx) || window.default_prevented() {
                    return;
                }
                moved.update(cx, |pressed, _| *pressed = false);
                gpui_kit::base::TextSelection::end(window, cx);
                cx.stop_active_drag(window);
                window.start_window_move();
            })
    }

    /// A drag region of its own, to be sized or positioned and drawn with
    /// [`lift`]: one that is the window's whatever is open under it.
    pub(crate) fn region(&self, ix: usize, window: &Window) -> Stateful<Div> {
        let region = div().id(("fluent-chrome-drag", ix)).occlude().child(mark());
        self.attach(region, window)
    }
}

/// The drag regions of the bar this is a child of that are the window's
/// whatever is open: the bar's box less every box in `taken`, each part a
/// region of `drag`.
pub(crate) fn drag_layer(drag: Drag, taken: Taken, window: &Window, cx: &App) -> AnyElement {
    lift(
        canvas(
            move |bounds, window, cx| {
                let free = taken
                    .borrow()
                    .iter()
                    .fold(vec![bounds], |free, taken| subtract(free, *taken));
                free.into_iter()
                    .enumerate()
                    .map(|(ix, rect)| {
                        let mut region = drag
                            .region(ix, window)
                            .w(rect.size.width)
                            .h(rect.size.height)
                            .into_any_element();
                        region.prepaint_as_root(rect.origin, rect.size.into(), window, cx);
                        region
                    })
                    .collect::<Vec<_>>()
            },
            |_, mut regions, window, cx| {
                for region in &mut regions {
                    region.paint(window, cx);
                }
            },
        )
        .absolute()
        .inset_0(),
        window,
        cx,
    )
}

/// `rects` less `hole`, as rectangles that do not overlap.
fn subtract(rects: Vec<Bounds<Pixels>>, hole: Bounds<Pixels>) -> Vec<Bounds<Pixels>> {
    let empty = |b: &Bounds<Pixels>| b.size.width <= px(0.) || b.size.height <= px(0.);
    if empty(&hole) {
        return rects;
    }
    let mut out = Vec::with_capacity(rects.len());
    for rect in rects {
        let clip = rect.intersect(&hole);
        if empty(&clip) {
            out.push(rect);
            continue;
        }
        let parts = [
            (rect.origin, point(rect.right(), clip.top())),
            (point(rect.left(), clip.bottom()), rect.bottom_right()),
            (point(rect.left(), clip.top()), clip.bottom_left()),
            (clip.top_right(), point(rect.right(), clip.bottom())),
        ];
        out.extend(
            parts
                .into_iter()
                .map(|(from, to)| Bounds::from_corners(from, to))
                .filter(|part| !empty(part)),
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use gpui_kit::{AppContext as _, Context, Render, TestAppContext};

    use super::*;

    /// A window with one hitbox, which is chrome or is not.
    struct OneBox {
        is_chrome: bool,
    }

    impl Render for OneBox {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size_full().child(if self.is_chrome {
                mark().into_any_element()
            } else {
                canvas(
                    |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0()
                .into_any_element()
            })
        }
    }

    #[test]
    fn chrome_is_not_that_of_another_application_on_the_thread() {
        let is_chrome = |is_chrome: bool| {
            let mut cx = TestAppContext::single();
            let window = cx.add_window(|_, _| OneBox { is_chrome });
            let found = cx
                .update_window(window.into(), |_, window, cx| {
                    window.draw(cx).clear(cx);
                    is_window_chrome(point(px(9.), px(9.)), window)
                })
                .unwrap();
            (found, cx)
        };
        // Both windows have the same id, and so have their hitboxes.
        let (first, _still_runs) = is_chrome(true);
        let (second, _) = is_chrome(false);
        assert!(first && !second);
    }
}
