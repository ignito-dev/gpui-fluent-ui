//! Painting details the components share.

use web_time::{Duration, Instant};

use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::ScrollbarStyles;
use gpui_kit::{App, Bounds, Hsla, Pixels, Window};

/// The Fluent scrollbar: a round-ended thumb in `colorScrollbarOverlay` over
/// no track, 6px wide at rest and 8px under the pointer, 4px from the edge.
pub(crate) fn scrollbar_styles(
    cx: &App,
) -> impl FnOnce(ScrollbarStyles) -> ScrollbarStyles + use<> {
    let theme = cx.fluent();
    let color = theme.colors.scrollbar_overlay;
    let radius = theme.radius.circular;
    let spacing = theme.spacing.horizontal;
    let (rest, active, inset) = (spacing.s_nudge, spacing.s, spacing.xs);
    move |styles| {
        styles
            .thumb(|thumb| thumb.bg(color).width(rest).inset(inset).radius(radius))
            .thumb_hover(|thumb| thumb.bg(color).width(active).inset(inset).radius(radius))
            .thumb_active(|thumb| thumb.bg(color).width(active).inset(inset).radius(radius))
    }
}

/// The colour to paint a border in, given the fill it is on.
///
/// A border in the fill's own opaque colour is left unpainted. The fill
/// already reaches the box's edge under it, so it adds nothing — and GPUI
/// anti-aliases a quad's fill and its border separately, so at a rounded
/// corner the edge pixels would be covered twice and the corner would come
/// out heavier than its radius. A browser paints the two as one shape.
pub(crate) fn border_on(fill: Hsla, border: Hsla) -> Hsla {
    if fill == border && fill.a >= 1. {
        gpui_kit::transparent_black()
    } else {
        border
    }
}

/// Whether any pixel of `bounds` passes through the window's active clip.
pub(crate) fn is_visible(bounds: Bounds<Pixels>, window: &Window) -> bool {
    !bounds.intersect(&window.content_mask().bounds).is_empty()
}

/// Normalized `[0, 1)` progress through a repeating `period` since `start`.
pub(crate) fn cycle_progress(now: Instant, start: Instant, period: Duration) -> f32 {
    let period_nanos = period.as_nanos();
    if period_nanos == 0 {
        return 0.;
    }
    let elapsed_nanos = now.saturating_duration_since(start).as_nanos();
    ((elapsed_nanos % period_nanos) as f64 / period_nanos as f64) as f32
}

/// What to show while motion is reduced and how to resume afterwards.
pub(crate) enum ReducedMotionFrame {
    /// Show a fixed pose and start a fresh cycle when motion returns.
    Still(f32),
    /// Like Base's keyframes, show the end but keep the playback clock.
    LastKeyframe,
}

/// Advances a repeating paint-time animation only while `bounds` is visible.
///
/// Returns `None` when `bounds` is fully clipped by the window's content mask,
/// requesting no frame and leaving no start state behind so re-entering view
/// starts a fresh cycle. Reduced motion shows a static frame without
/// requesting another one.
pub(crate) fn paint_loop_progress(
    key: &'static str,
    bounds: Bounds<Pixels>,
    period: Duration,
    reduced: ReducedMotionFrame,
    window: &mut Window,
    cx: &App,
) -> Option<f32> {
    if !is_visible(bounds, window) {
        return None;
    }
    if cx.reduce_motion()
        && let ReducedMotionFrame::Still(progress) = reduced
    {
        return Some(progress);
    }
    let now = cx.background_executor().now();
    let start = window.with_global_id(key.into(), |id, window| {
        window.with_element_state(id, |start, _| {
            let start = start.unwrap_or(now);
            (start, start)
        })
    });
    if cx.reduce_motion() {
        return Some(1.);
    }
    window.request_animation_frame();
    Some(cycle_progress(now, start, period))
}

#[cfg(test)]
mod tests {
    use web_time::{Duration, Instant};

    use gpui_kit::{hsla, transparent_black};

    use super::{border_on, cycle_progress};

    #[test]
    fn a_border_in_the_fills_colour_is_not_painted() {
        let brand = hsla(0.58, 0.85, 0.4, 1.);
        assert_eq!(border_on(brand, brand), transparent_black());
    }

    #[test]
    fn any_other_border_is_kept() {
        let brand = hsla(0.58, 0.85, 0.4, 1.);
        let stroke = hsla(0., 0., 0.8, 1.);
        assert_eq!(border_on(brand, stroke), stroke);
        // A translucent fill does not cover what is under the border.
        let wash = hsla(0.58, 0.85, 0.4, 0.5);
        assert_eq!(border_on(wash, wash), wash);
        assert_eq!(border_on(transparent_black(), stroke), stroke);
    }

    #[test]
    fn cycle_progress_wraps_cleanly_at_period_boundaries() {
        let start = Instant::now();
        let period = Duration::from_millis(1000);
        assert_eq!(cycle_progress(start, start, period), 0.);
        assert_eq!(
            cycle_progress(start + Duration::from_millis(250), start, period),
            0.25
        );
        assert_eq!(
            cycle_progress(start + Duration::from_millis(1000), start, period),
            0.
        );
        assert_eq!(
            cycle_progress(start + Duration::from_millis(1500), start, period),
            0.5
        );
        assert_eq!(cycle_progress(start, start, Duration::ZERO), 0.);
    }
}
