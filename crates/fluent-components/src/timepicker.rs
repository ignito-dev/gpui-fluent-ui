//! Segmented local time, to the minute.
//!
//! Base 1.0's TimeField always holds a time, steps by one minute and owns
//! an unlabelled focus node. Reuse its hour cycle and actions, but give each
//! segment a named spin button and keep the optional value here.

use std::rc::Rc;

use fluent_theme::ActiveFluentTheme as _;
pub use gpui_kit::base::HourCycle;
use gpui_kit::base::{
    A11yDisabledExt as _, Decrement, Increment, LayoutDirection, StyledExt as _,
    TestSupportExt as _,
    actions::{SelectLeft, SelectRight},
    input::Delete,
};
use gpui_kit::{
    AccessibleAction, App, Context, ElementId, Entity, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, KeyBinding, MouseButton, ParentElement as _, RenderOnce,
    Role, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, Subscription,
    Window, div, prelude::FluentBuilder as _,
};
pub use jiff::civil::Time;

use crate::{FluentSize, Sizable, pointer::Hover};

/// Observed parts below the picker's id.
pub mod part {
    /// Hour of the day or half-day.
    pub const HOUR: &str = "hour";
    /// Minute of the hour.
    pub const MINUTE: &str = "minute";
    /// AM or PM on a 12-hour clock.
    pub const PERIOD: &str = "period";
}

const CONTEXT: &str = "FluentTimePicker";

pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("up", Increment, Some(CONTEXT)),
        KeyBinding::new("down", Decrement, Some(CONTEXT)),
        KeyBinding::new("left", SelectLeft, Some(CONTEXT)),
        KeyBinding::new("right", SelectRight, Some(CONTEXT)),
        KeyBinding::new("backspace", Delete, Some(CONTEXT)),
        KeyBinding::new("delete", Delete, Some(CONTEXT)),
    ]);
}

#[derive(Clone, Copy, PartialEq)]
enum Segment {
    Hour,
    Minute,
    Period,
}
use Segment::*;

#[derive(Clone, Copy)]
enum Edit {
    Step(i8),
    Digit(i8),
    SetPeriod(bool),
    Clear,
}

/// Retain one state per picker. Its focus handle enters the hour segment.
pub struct TimePickerState {
    value: Option<Time>,
    step: i8,
    handles: [FocusHandle; 3],
    pending: Option<(Segment, i8)>,
    _blur: [Subscription; 3],
}

impl Focusable for TimePickerState {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.handles[0].clone()
    }
}

impl TimePickerState {
    /// An empty picker with one-minute increments.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let handles = std::array::from_fn(|_| cx.focus_handle().tab_stop(true));
        let blur = handles
            .each_ref()
            .map(|handle| cx.on_blur(handle, window, |state, _, _| state.pending = None));
        Self {
            _blur: blur,
            value: None,
            step: 1,
            handles,
            pending: None,
        }
    }

    /// Choose a minute interval from 1 through 59. Other values use 1.
    /// Each hour starts at :00. Values round down to an available minute.
    #[must_use]
    pub fn minute_increment(mut self, minutes: u8) -> Self {
        self.step = if (1..60).contains(&minutes) {
            minutes as i8
        } else {
            1
        };
        self.value = self.normalize(self.value);
        self
    }

    /// Start with a time, dropping seconds and rounding down to the interval.
    #[must_use]
    pub fn with_value(mut self, time: Time) -> Self {
        self.value = self.normalize(Some(time));
        self
    }

    /// The current civil time, or None when empty.
    pub fn value(&self) -> Option<Time> {
        self.value
    }

    /// Replace or clear the time without invoking the user change handler.
    pub fn set_value(&mut self, time: Option<Time>, cx: &mut Context<Self>) {
        self.pending = None;
        self.value = self.normalize(time);
        cx.notify();
    }

    fn normalize(&self, time: Option<Time>) -> Option<Time> {
        time.map(|t| Time::constant(t.hour(), t.minute() / self.step * self.step, 0, 0))
    }

    fn edit(&mut self, segment: Segment, cycle: HourCycle, edit: Edit) -> bool {
        let current = self.value.unwrap_or(Time::midnight());
        let (mut hour, mut minute) = (current.hour(), current.minute());
        let pending = self.pending.take();
        let mut advance = false;
        match edit {
            Edit::Clear => {
                self.value = None;
                return false;
            }
            Edit::Step(delta) => match segment {
                Hour => hour = (hour + delta).rem_euclid(24),
                Minute => {
                    let slots = 59 / self.step + 1;
                    minute = (minute / self.step + delta).rem_euclid(slots) * self.step;
                }
                Period => hour = (hour + 12) % 24,
            },
            Edit::SetPeriod(pm) => hour = hour % 12 + 12 * i8::from(pm),
            Edit::Digit(digit) => {
                let max = match segment {
                    Hour if cycle == HourCycle::H12 => 12,
                    Hour => 23,
                    Minute => 59,
                    Period => return false,
                };
                let pair = pending
                    .filter(|(part, _)| *part == segment)
                    .map(|(_, first)| first * 10 + digit)
                    .filter(|n| *n <= max);
                let n = pair.unwrap_or(digit);
                // A 12-hour clock accepts 01–09, but neither 0 nor 00 is an hour.
                if segment == Hour && cycle == HourCycle::H12 && n == 0 {
                    if pair.is_none() {
                        self.pending = Some((segment, digit));
                    }
                    return false;
                }
                advance = pair.is_some() || digit > max / 10;
                if !advance {
                    self.pending = Some((segment, digit));
                }
                match segment {
                    Hour if cycle == HourCycle::H12 => hour = hour / 12 * 12 + n % 12,
                    Hour => hour = n,
                    Minute => minute = n / self.step * self.step,
                    Period => unreachable!(),
                }
            }
        }
        self.value = Some(Time::constant(hour, minute, 0, 0));
        advance
    }
}

type Change = Rc<dyn Fn(&Option<Time>, &mut Window, &mut App)>;

/// An optional time edited by typing digits or stepping individual segments.
#[must_use]
#[derive(IntoElement)]
pub struct TimePicker {
    id: ElementId,
    pub(crate) state: Entity<TimePickerState>,
    cycle: HourCycle,
    size: Option<FluentSize>,
    pub(crate) label: Option<SharedString>,
    pub(crate) disabled: bool,
    pub(crate) invalid: bool,
    change: Option<Change>,
    style: StyleRefinement,
}

impl TimePicker {
    /// A 24-hour picker. Supply a label or place it in a Field.
    pub fn new(id: impl Into<ElementId>, state: &Entity<TimePickerState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            cycle: HourCycle::H23,
            size: None,
            label: None,
            disabled: false,
            invalid: false,
            change: None,
            style: Default::default(),
        }
    }

    /// Show 24 hours or 12 hours with AM and PM.
    pub fn hour_cycle(mut self, cycle: HourCycle) -> Self {
        self.cycle = cycle;
        self
    }

    /// Name each focused segment together with its unit.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Remove all segments from the tab order and prevent editing.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Draw the validation error stroke: see [`Input::invalid`](crate::Input::invalid).
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// Called once for each distinct time selected or cleared by the user.
    pub fn on_change(
        mut self,
        change: impl Fn(&Option<Time>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.change = Some(Rc::new(change));
        self
    }

    /// Whether all segments are disabled.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// Whether the validation error stroke is enabled.
    pub fn is_invalid(&self) -> bool {
        self.invalid
    }

    /// Explicit tier, or None for the application default.
    pub fn size(&self) -> Option<FluentSize> {
        self.size
    }
}

impl Sizable for TimePicker {
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = Some(size);
        self
    }
}

impl Styled for TimePicker {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for TimePicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        window.with_element_namespace(self.id.clone(), |window| {
            crate::row::redraw_with("time-state", &self.state, window, cx);
        });
        use crate::BuiltinText as Msg;
        let messages = crate::TextOverrides::current(cx);
        let field = self
            .label
            .unwrap_or_else(|| messages.label(Msg::Time, "Time"));
        let hover = Hover::of(self.id.clone(), window);
        let cycle = self.cycle;
        let count = if cycle == HourCycle::H12 { 3 } else { 2 };
        let disabled = self.disabled;
        // A digit belongs to one uninterrupted visit to a segment. Focus
        // can move twice before GPUI delivers the blur subscription.
        let state = self.state.read(cx);
        if state
            .pending
            .is_some_and(|(part, _)| disabled || !state.handles[part as usize].is_focused(window))
        {
            self.state.update(cx, |state, _| state.pending = None);
        }
        let state = self.state.read(cx);
        let handles = &state.handles;
        let focused = !disabled && handles[..count].iter().any(|h| h.is_focused(window));
        let size = crate::size::resolve_control_size(self.size, cx);
        let theme = cx.fluent();
        let text = size.text(theme);
        let c = &theme.colors;
        let look =
            crate::field_look::FieldLook::new(crate::InputAppearance::Outline, self.invalid, theme);
        let group = SharedString::from("fluent-time-picker");
        let (sides, bottom) = look.overlays(disabled, focused, hover.is_on(), &group);
        let mut frame = div()
            .id(self.id)
            .test_support()
            .group(group)
            .flex()
            .items_center()
            // Anchor the whole time at the start edge. Digits keep their order.
            .when(LayoutDirection::global(cx).is_rtl(), |el| el.justify_end())
            .min_h(size.control_height())
            .py(theme.spacing.vertical.xxs)
            .px(theme.spacing.horizontal.s_nudge)
            .rounded(look.radius)
            .relative()
            .children(sides)
            .child(bottom)
            .bg(if disabled {
                look.disabled_background
            } else {
                look.background
            })
            .font_family(theme.font_family.clone())
            .font_features(theme.font_features.clone())
            .text_size(text.size)
            .line_height(text.line_height)
            .text_color(if disabled {
                look.disabled_foreground
            } else if state.value.is_none() {
                look.placeholder
            } else {
                look.foreground
            })
            .when(!disabled, |el| {
                let first = handles[0].clone();
                let state = self.state.clone();
                el.cursor_text()
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        state.update(cx, |s, _| s.pending = None);
                        first.focus(window, cx)
                    })
            })
            .refine_style(&self.style);
        for segment in [Hour, Minute, Period].into_iter().take(count) {
            let index = segment as usize;
            let handle = &handles[index];
            let (id, name, min, max, step) = match segment {
                Hour if cycle == HourCycle::H12 => (part::HOUR, "hour", 1, 12, 1),
                Hour => (part::HOUR, "hour", 0, 23, 1),
                Minute => (
                    part::MINUTE,
                    "minute",
                    0,
                    59 / state.step * state.step,
                    state.step,
                ),
                Period => (part::PERIOD, "AM or PM", 0, 1, 1),
            };
            let message = match segment {
                Hour => Msg::TimeHour(&field),
                Minute => Msg::TimeMinute(&field),
                Period => Msg::TimePeriod(&field),
            };
            let number = state.value.map(|time| match segment {
                Hour if cycle == HourCycle::H12 => (time.hour() + 11) % 12 + 1,
                Hour => time.hour(),
                Minute => time.minute(),
                Period => time.hour() / 12,
            });
            let label = match (segment, number) {
                (_, None) => "--".to_string(),
                (Period, Some(0)) => messages.label(Msg::Am, "AM").to_string(),
                (Period, _) => messages.label(Msg::Pm, "PM").to_string(),
                (_, Some(n)) => format!("{n:02}"),
            };
            let mut item = div()
                .id(id)
                .test_support()
                .role(Role::SpinButton)
                .aria_label(messages.get(message, || format!("{field}, {name}").into()))
                .aria_min_numeric_value(min as f64)
                .aria_max_numeric_value(max as f64)
                .aria_numeric_value_step(step as f64)
                .aria_value(if number.is_some() {
                    label.clone()
                } else {
                    messages.label(Msg::EmptyTime, "Empty").to_string()
                })
                .when_some(number, |el, n| el.aria_numeric_value(n as f64))
                .flex()
                .items_center()
                .justify_center()
                .min_w(size.control_height())
                .px(theme.spacing.horizontal.xxs)
                .when(segment == Period && theme.text_scale() > 1., |el| {
                    el.ml(theme.spacing.horizontal.xs)
                })
                .rounded(theme.radius.small)
                .when(focused && handle.is_focused(window), |el| {
                    el.bg(c.brand_background)
                        .text_color(c.neutral_foreground_on_brand)
                })
                .child(label);
            if !disabled {
                let next = handles
                    .get(index + 1)
                    .filter(|_| index + 1 < count)
                    .cloned();
                let prev = index.checked_sub(1).map(|i| handles[i].clone());
                let edit = {
                    let state = self.state.clone();
                    let change = self.change.clone();
                    let next = next.clone();
                    move |edit, window: &mut Window, cx: &mut App| {
                        let (changed, value, advance) = state.update(cx, |state, cx| {
                            let before = state.value;
                            let advance = state.edit(segment, cycle, edit);
                            let changed = state.value != before;
                            if changed {
                                cx.notify();
                            }
                            (changed, state.value, advance)
                        });
                        if advance && let Some(next) = &next {
                            next.focus(window, cx);
                        }
                        if changed && let Some(change) = &change {
                            change(&value, window, cx);
                        }
                    }
                };
                let focus = handle.clone();
                let reset = {
                    let state = self.state.clone();
                    move |cx: &mut App| state.update(cx, |s, _| s.pending = None)
                };
                let reset_on_click = reset.clone();
                let reset_on_left = reset.clone();
                item = item
                    .track_focus(handle)
                    .key_context(CONTEXT)
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        cx.stop_propagation();
                        reset_on_click(cx);
                        focus.focus(window, cx);
                    })
                    .on_action(move |_: &SelectLeft, window, cx| {
                        reset_on_left(cx);
                        if let Some(h) = &prev {
                            h.focus(window, cx);
                        }
                    })
                    .on_action(move |_: &SelectRight, window, cx| {
                        reset(cx);
                        if let Some(h) = &next {
                            h.focus(window, cx);
                        }
                    })
                    .on_action({
                        let edit = edit.clone();
                        move |_: &Increment, w, cx| edit(Edit::Step(1), w, cx)
                    })
                    .on_action({
                        let edit = edit.clone();
                        move |_: &Decrement, w, cx| edit(Edit::Step(-1), w, cx)
                    })
                    .on_action({
                        let edit = edit.clone();
                        move |_: &Delete, w, cx| edit(Edit::Clear, w, cx)
                    })
                    .on_a11y_action(AccessibleAction::Increment, {
                        let edit = edit.clone();
                        move |_, w, cx| edit(Edit::Step(1), w, cx)
                    })
                    .on_a11y_action(AccessibleAction::Decrement, {
                        let edit = edit.clone();
                        move |_, w, cx| edit(Edit::Step(-1), w, cx)
                    })
                    .on_key_down(move |event, window, cx| {
                        let key = &event.keystroke;
                        let m = key.modifiers;
                        if m.control || m.alt || m.platform || m.function {
                            return;
                        }
                        let action = match key.key_char.as_deref().unwrap_or(&key.key) {
                            "a" | "A" if cycle == HourCycle::H12 => Edit::SetPeriod(false),
                            "p" | "P" if cycle == HourCycle::H12 => Edit::SetPeriod(true),
                            digit
                                if segment != Period
                                    && (!m.shift || key.key_char.is_some())
                                    && digit.len() == 1
                                    && digit.as_bytes()[0].is_ascii_digit() =>
                            {
                                Edit::Digit((digit.as_bytes()[0] - b'0') as i8)
                            }
                            _ => return,
                        };
                        window.prevent_default();
                        cx.stop_propagation();
                        edit(action, window, cx);
                    });
            }
            if segment == Minute {
                frame = frame.child(":");
            }
            frame = frame.child(item.a11y_disabled(disabled));
        }
        hover.track(frame)
    }
}
