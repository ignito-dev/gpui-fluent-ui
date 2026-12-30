//! Directional cues outside a popup's scroll viewport.

use std::{cell::RefCell, rc::Rc, time::Duration};

use fluent_assets::IconName;
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::{ElementExt as _, TestSupportExt as _};
use gpui_kit::{
    App, InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent, MouseExitEvent,
    MouseMoveEvent, ParentElement, Pixels, RenderOnce, ScrollEvent, ScrollHandle,
    StatefulInteractiveElement as _, Styled as _, Task, Window, canvas, div, point,
    prelude::FluentBuilder as _, px, svg,
};

use crate::pointer::Hover;

const HEIGHT: Pixels = px(16.);
const DELAY: Duration = Duration::from_millis(300);
const REPEAT: Duration = Duration::from_millis(100);

/// Only command and option tops belong here. A group, separator or second
/// half of a split item must not introduce an extra hover step.
#[derive(Clone, Default)]
pub(crate) struct RowTops(Rc<RefCell<Positions>>);

#[derive(Default)]
struct Positions {
    origin: Pixels,
    tops: Vec<Pixels>,
}

impl RowTops {
    fn clear(&self) {
        self.0.borrow_mut().tops.clear();
    }

    pub fn record(&self, top: Pixels, handle: &ScrollHandle) {
        let mut rows = self.0.borrow_mut();
        // A heading can precede the first command. Capture the content
        // origin once, before a keyboard reveal changes the offset.
        if rows.tops.is_empty() {
            rows.origin = handle.bounds().top() + handle.offset().y;
        }
        let relative = top - rows.origin;
        rows.tops.push(relative);
    }
}

#[derive(Clone)]
pub(crate) struct PopupScroll {
    handle: ScrollHandle,
    tops: Option<RowTops>,
    pitch: Pixels,
    room: Pixels,
    strip: Pixels,
    inset: Pixels,
}

impl PopupScroll {
    /// The full list can fit again even while the smaller viewport still
    /// scrolls. Always compare with the space before reserving either strip.
    pub fn measured(
        handle: &ScrollHandle,
        tops: &RowTops,
        room: Pixels,
        row: Pixels,
        padding: Pixels,
    ) -> Self {
        tops.clear();
        let mut scroll = Self::uniform(handle, room, row, padding, overflows(handle, room));
        scroll.tops = Some(tops.clone());
        scroll
    }

    /// A virtual list knows its length without building any offscreen rows.
    pub fn uniform(
        handle: &ScrollHandle,
        room: Pixels,
        pitch: Pixels,
        inset: Pixels,
        overflow: bool,
    ) -> Self {
        // Leave at least one row and its padding in a low window.
        let minimum = pitch + inset * 2.;
        let strip = if overflow {
            ((room - minimum) / 2.).floor().clamp(Pixels::ZERO, HEIGHT)
        } else {
            Pixels::ZERO
        };
        Self {
            handle: handle.clone(),
            tops: None,
            pitch,
            room,
            strip,
            inset,
        }
    }

    pub fn shown(&self) -> bool {
        self.strip > Pixels::ZERO
    }

    // Virtual lists size to whole rows. Keep their page size stable as the
    // popup grows or shrinks by one strip, so a pending scroll_to_item
    // remains valid and a change of direction never recentres the list.
    pub fn whole_rows_room(&self) -> Pixels {
        (self.room - self.strip * 2.).max(Pixels::ZERO)
    }

    // Measured lists fill the available space, including the space returned
    // by a disappearing strip. The handle clamps to the new end in prepaint.
    pub fn viewport(&self) -> Pixels {
        let mut height = self.room;
        for down in [false, true] {
            if self.can_scroll(down) {
                height -= self.strip;
            }
        }
        height.max(Pixels::ZERO)
    }

    pub fn surround<P: ParentElement>(self, parent: P, list: impl IntoElement) -> P {
        let shown = self.shown();
        let measured = overflows(&self.handle, self.room);
        let ends = [self.can_scroll(false), self.can_scroll(true)];
        let arrow = |down| {
            (shown && self.can_scroll(down)).then(|| Arrow {
                scroll: self.clone(),
                down,
            })
        };
        parent
            .children(arrow(false))
            .child(list)
            .children(arrow(true))
            .on_prepaint(move |_, window, _| {
                // GPUI clamps the offset during prepaint, including keyboard
                // reveals. Repaint only when that changes a visible cue.
                if (self.tops.is_some() && overflows(&self.handle, self.room) != measured)
                    || (shown && ends != [self.can_scroll(false), self.can_scroll(true)])
                {
                    window.request_animation_frame();
                }
            })
    }

    fn repeat(&self, down: bool, window: &Window, cx: &App) -> Task<()> {
        let scroll = self.clone();
        window.spawn(cx, async move |cx| {
            let mut wait = DELAY;
            loop {
                cx.background_executor().timer(wait).await;
                if !cx
                    .update(|window, _| {
                        if window.last_input_was_keyboard()
                            || window.last_input_was_touch()
                            || !scroll.can_scroll(down)
                        {
                            return false;
                        }
                        scroll.step(down, false, window);
                        scroll.can_scroll(down)
                    })
                    .unwrap_or(false)
                {
                    break;
                }
                wait = REPEAT;
            }
        })
    }

    fn can_scroll(&self, down: bool) -> bool {
        let at = -self.handle.offset().y;
        if down {
            at < self.handle.max_offset().y
        } else {
            at > Pixels::ZERO
        }
    }

    fn move_to(&self, at: Pixels, window: &mut Window) {
        let offset = self.handle.offset();
        let y = -at.clamp(Pixels::ZERO, self.handle.max_offset().y);
        if offset.y != y {
            self.handle.set_offset(point(offset.x, y));
            window.refresh();
        }
    }

    fn step(&self, down: bool, page: bool, window: &mut Window) {
        let at = -self.handle.offset().y;
        let height = self.handle.bounds().size.height;
        let direction = if down { 1. } else { -1. };
        // With only one row in view, move to the next command. A pixel
        // page can otherwise leave only a heading or two partial rows.
        let next = if page && height >= self.pitch * 2. {
            if self.tops.is_none() {
                let rows = (height / self.pitch).round();
                at + direction * self.pitch * (rows - 1.)
            } else if down {
                at + height - self.pitch
            } else if at <= self.room - self.strip - self.pitch {
                // The first page gets the top strip back.
                Pixels::ZERO
            } else {
                // Leaving the end brings back the bottom strip. Overlap
                // the previous page by a row in the smaller viewport.
                at - self.whole_rows_room() + self.pitch
            }
        } else if let Some(tops) = &self.tops {
            let rows = tops.0.borrow();
            let stop = |top: &Pixels| window.pixel_snap(*top - self.inset);
            // Keyboard reveal can leave the focus ring in the list padding.
            // Treat a row within that padding as already aligned.
            let current = window.pixel_snap(at);
            let i = rows.tops.partition_point(|top| {
                if down {
                    stop(top) <= current + self.inset
                } else {
                    stop(top) < current - self.inset
                }
            });
            if down {
                rows.tops.get(i).map_or(self.handle.max_offset().y, stop)
            } else {
                i.checked_sub(1)
                    .map_or(Pixels::ZERO, |i| stop(&rows.tops[i]))
            }
        } else {
            at + direction * self.pitch
        };
        self.move_to(next, window);
    }
}

pub(crate) fn overflows(handle: &ScrollHandle, room: Pixels) -> bool {
    handle.max_offset().y > Pixels::ZERO
        && handle.bounds().size.height + handle.max_offset().y > room
}

type Repeat = Rc<RefCell<Option<Task<()>>>>;

/// A strip that moved away from the pointer can no longer receive its
/// events. Stop the repeat on the next real input anywhere in the window.
fn stop_on_input(timer: Repeat) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let exited = timer.clone();
            window.on_mouse_event(move |_: &MouseExitEvent, _, _, _| {
                exited.take();
            });
            let pointer = window.mouse_position();
            if bounds.contains(&pointer) {
                return;
            }
            let moved = timer.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, _, _, _| {
                if event.position != pointer {
                    moved.take();
                }
            });
            let pressed = timer.clone();
            window.on_mouse_event(move |_: &MouseDownEvent, _, _, _| {
                pressed.take();
            });
            window.on_mouse_event(move |_: &ScrollEvent, _, _, _| {
                timer.take();
            });
        },
    )
    .absolute()
    .size_full()
}

#[derive(IntoElement)]
struct Arrow {
    scroll: PopupScroll,
    down: bool,
}

impl RenderOnce for Arrow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { scroll, down } = self;
        let (id, icon) = if down {
            ("popup-scroll-down", IconName::ChevronDown16)
        } else {
            ("popup-scroll-up", IconName::ChevronUp16)
        };
        // The element owns the task. Closing a popup or losing overflow
        // drops it even when the platform delivers no pointer exit.
        let timer = window.with_global_id(id.into(), |id, window| {
            window.with_element_state(id, |state: Option<Repeat>, _| {
                let state = state.unwrap_or_default();
                (state.clone(), state)
            })
        });
        if window.last_input_was_keyboard() || window.last_input_was_touch() {
            timer.take();
        }
        let hover = Hover::of(id, window);
        let theme = cx.fluent();
        let c = &theme.colors;
        let (ink, background) = if hover.is_on() {
            (c.neutral_foreground_2_hover, c.neutral_background_1_hover)
        } else {
            (c.neutral_foreground_2, c.neutral_background_1)
        };
        let stroke = theme
            .stroke
            .thin
            .min((scroll.strip - px(1.)).max(Pixels::ZERO));
        let pointer = window.mouse_position();
        // A virtual popup grows by a strip when scrolling away from an
        // edge. Keep repeating under a stationary pointer even if the
        // arrow moves. Once outside, there won't be another hover exit.
        let repeating_virtual = scroll.tops.is_none() && timer.borrow().is_some();
        let strip = div()
            .id(id)
            .test_support()
            .mx(scroll.inset)
            .h(scroll.strip)
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .bg(background)
            .map(|strip| {
                if down {
                    strip.border_t(stroke)
                } else {
                    strip.border_b(stroke)
                }
            })
            .border_color(c.neutral_stroke_2)
            .child(
                svg()
                    .path(icon.path())
                    .size(px(14.).min(scroll.strip - stroke))
                    .text_color(ink),
            )
            .on_scroll({
                let scroll = scroll.clone();
                let timer = timer.clone();
                move |event, window, cx| {
                    timer.take();
                    let dy = event.delta.pixel_delta(window.line_height()).y;
                    scroll.move_to(-scroll.handle.offset().y - dy, window);
                    cx.stop_propagation();
                }
            })
            .on_hover({
                let timer = timer.clone();
                move |on, window, _| {
                    if !on && (!repeating_virtual || window.mouse_position() != pointer) {
                        timer.take();
                    }
                }
            })
            .children(repeating_virtual.then(|| stop_on_input(timer.clone())))
            // A layout change or key press under a resting pointer
            // must never start scrolling.
            .on_mouse_move({
                let scroll = scroll.clone();
                let timer = timer.clone();
                move |event, window, cx| {
                    if event.position == pointer
                        || event.pressed_button.is_some()
                        || cx.has_active_drag()
                    {
                        return;
                    }

                    // Small movements within a strip must not restart the delay.
                    timer
                        .borrow_mut()
                        .get_or_insert_with(|| scroll.repeat(down, window, cx));
                }
            })
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                timer.take();
                window.prevent_default();
                cx.stop_propagation();
                scroll.step(down, true, window);
            });
        hover.track(strip)
    }
}
