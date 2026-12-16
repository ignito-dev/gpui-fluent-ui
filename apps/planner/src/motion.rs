//! Planner's own motion.
//!
//! Nearly everything that moves in Planner is a component's own, and comes
//! from the theme's duration and curve tokens there: the task panel and a
//! dialog enter and leave, a menu, a date picker and a toast arrive, a
//! progress bar and the bars of the workload chart grow to their values, and
//! the skeleton of a workspace being read pulses until it is there. Each of
//! them stands still when the system asks for reduced motion.
//!
//! The one change no component sees is the page itself being replaced, when
//! a destination is chosen in the navigation or a search begins. Fluent
//! gives a change between top-level pages a fade and no travel: the pages
//! are siblings, and neither comes from anywhere. That is the motion here.
//!
//! The page is not wrapped in anything to fade it. A veil of the page's own
//! colour is drawn over it and lifts, which looks the same on a page of one
//! colour and leaves the page's elements what and where they were: a press
//! lands on what it was aimed at at any moment of the fade, a screen keeps
//! its state across it, and a test finds every part of a page at once.

use gpui_fluent_ui::base::animation::{EffectTransition, cubic_bezier};
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{AnyElement, App, ElementId, IntoElement as _, Styled as _, div};

/// The veil that lifts off a page once, when `key` is first drawn, so that
/// the page fades in: the page that replaces another is given another key.
/// It fills the positioned element it is a child of, and goes after the
/// page there.
///
/// The fade takes Fluent's `durationNormal` on `curveDecelerateMid`, the
/// curve of something arriving. Under reduced motion there is no veil, and
/// the page is simply there.
pub fn page_enter(key: impl Into<ElementId>, cx: &App) -> Option<AnyElement> {
    if cx.reduce_motion() {
        return None;
    }
    let theme = cx.fluent();
    let curve = theme.curve.decelerate_mid;
    // The neutral of the page layer, which the frame draws the page on.
    let veil = div()
        .absolute()
        .inset_0()
        .bg(theme.colors.neutral_background_2);
    Some(
        EffectTransition::new(theme.duration.normal)
            .ease(cubic_bezier(curve.x1, curve.y1, curve.x2, curve.y2))
            .fade(1., 0.)
            .apply(veil, key)
            .into_any_element(),
    )
}
