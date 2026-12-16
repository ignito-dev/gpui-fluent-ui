//! Tooltip: one bubble held visible beside its trigger.
//!
//! The bubble, its arrow, its shadow and where it stands against the trigger
//! are checked as a popover's are, by the same code. What is the tooltip's
//! own is that its text decides its width, and the text itself.

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use fluent_gallery::pages::tooltip::TRIGGER;
use fluent_snapshot::PixelRect;
use gpui_fluent_ui::component::tooltip::part;
use gpui_fluent_ui::theme::FluentAppearance;

use crate::checks::{
    CaseResult, TEXT_COLOR_TOLERANCE, check_ink_box, check_ink_color, css_color, length, over,
};
use crate::popover::{Floating, capture, check_floating};
use crate::suite::{self, Worker};

/// One tooltip case.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let capture = capture(worker, page, case, theme);
    suite::checked_in(case, theme, capture, |rec, capture, expected, reference| {
        let floating = Floating {
            surface: part::SURFACE,
            arrow: part::ARROW,
            trigger: TRIGGER,
            text_sized: true,
        };
        let (subject, rect) = check_floating(rec, capture, expected, reference, &floating)?;
        let style = &expected.style;
        let fill = over(css_color(style, "backgroundColor"), capture.canvas);

        // The text: the box inside the padding and the stroke. The arrow is
        // outside it.
        let inset = |side: &str| {
            (length(style, &format!("padding{side}"))
                + length(style, &format!("border{side}Width")))
            .round() as i64
        };
        let region = PixelRect::new(
            inset("Left"),
            inset("Top"),
            subject.rect().width - inset("Left") - inset("Right"),
            subject.rect().height - inset("Top") - inset("Bottom"),
        );
        check_ink_color(
            rec,
            &subject.view,
            "color",
            region,
            fill,
            css_color(style, "color"),
            TEXT_COLOR_TOLERANCE,
        );
        check_ink_box(
            rec,
            &subject.view,
            reference,
            "ink",
            region,
            (region.right() - 1, region.bottom() - 1),
        );
        Some(rect)
    })
}
