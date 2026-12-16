//! The dialog's cases: one modal dialog, captured at the reference's
//! viewport, with each case a part of it.
//!
//! The parts are found by the element ids `Dialog` gives them, so each is
//! checked in the box the frame actually laid it out in.

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use fluent_gallery::pages::dialog::{ACTIONS, BODY_TEXT, CLOSE};
use fluent_snapshot::reference::{self, Reference};
use fluent_snapshot::{Capture, PixelRect, Rect, Spec};
use gpui_fluent_ui::ElementId;
use gpui_fluent_ui::component::dialog::part;
use gpui_fluent_ui::theme::FluentAppearance;

use crate::button;
use crate::checks::{
    BoxModel, CaseResult, Expected, LENGTH_EPSILON, Recorder, Subject, TEXT_COLOR_TOLERANCE,
    check_fill, check_ink_box, check_ink_color, check_outside, check_radii, check_strokes,
    css_color, length, over, pixels, tolerance_for,
};
use crate::suite::{self, Worker};

/// One dialog case: its part of the open dialog, which is captured once for
/// all of its modal's cases at the reference's viewport.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    // One frame for each of the page's modals: `dialog/<modal>/<part>`.
    let modal = case
        .name()
        .rsplit_once('/')
        .map_or_else(String::new, |(modal, _)| modal.to_owned());
    let capture = worker.shared(theme, &modal, |worker| {
        let viewport =
            reference::case_box(theme, &format!("{modal}/backdrop")).unwrap_or((1200., 900.));
        let spec = Spec::new()
            .theme(theme)
            .viewport(viewport.0, viewport.1)
            .fill_window(true);
        worker.capture(spec, page, case)
    });
    let name = case.name().clone();
    suite::checked_in(case, theme, capture, |rec, capture, expected, reference| {
        check(rec, capture, expected, reference, &name)
    })
}

/// A point of the backdrop well clear of the surface.
const BACKDROP_AT: (i64, i64) = (20, 20);

fn part_rect(capture: &Capture, id: &'static str) -> Option<Rect> {
    capture.element(ElementId::from(id))
}

/// The boxes of the actions of `modal` (`dialog/<modal>`) that are cases and
/// are in one group: the start group's when `start`, the end group's
/// otherwise. In the order they are laid out in.
fn group_actions(capture: &Capture, modal: &str, start: bool) -> Vec<Rect> {
    let mut found: Vec<Rect> = ACTIONS
        .iter()
        .filter(|id| {
            id.rsplit_once('/')
                .is_some_and(|(owner, part)| owner == modal && (part == "action-start") == start)
        })
        .filter_map(|id| part_rect(capture, id))
        .collect();
    found.sort_by(|a, b| a.x.total_cmp(&b.x));
    found
}

/// Records the gap between each two neighbouring buttons of a group.
fn check_column_gaps(rec: &mut Recorder, gap: f32, buttons: &[Rect]) {
    for (index, pair) in buttons.windows(2).enumerate() {
        rec.px(
            &format!("columnGap.{}", index + 1),
            gap,
            pair[1].x - pair[0].right(),
        );
    }
}

/// Checks one case; returns the part's box in the capture, for the image.
fn check(
    rec: &mut Recorder,
    capture: &Capture,
    expected: &Expected,
    reference: Option<&Reference>,
    name: &str,
) -> Option<PixelRect> {
    let style = &expected.style;
    let view = capture.view();
    let backdrop = view
        .pixel(BACKDROP_AT.0, BACKDROP_AT.1)
        .unwrap_or(capture.canvas);
    let missing = |rec: &mut Recorder, what: &str| {
        rec.fail("part", what, "not in the capture");
        None
    };
    let (modal, segment) = name.rsplit_once('/').unwrap_or_default();

    // The surface, which most parts are measured from or painted on.
    let surface = part_rect(capture, part::SURFACE);
    let body = part_rect(capture, part::BODY);
    // The surface's fill, read where its padding is.
    let surface_fill = surface
        .and_then(|surface| view.pixel(surface.x as i64 + 6, surface.y as i64 + 6))
        .unwrap_or(capture.canvas);

    match segment {
        "backdrop" => {
            let Some(rect) = part_rect(capture, part::BACKDROP) else {
                return missing(rec, "a backdrop");
            };
            rec.px("width", expected.size.0, rect.width);
            rec.px("height", expected.size.1, rect.height);
            // The scrim over the page behind it.
            let scrim = css_color(style, "backgroundColor");
            rec.color(
                "backgroundColor",
                over(scrim, capture.canvas),
                view.pixel(BACKDROP_AT.0, BACKDROP_AT.1),
                tolerance_for(scrim),
            );
            // The whole window: too large to be worth an image.
            None
        }
        "surface" => {
            let Some(subject) = Subject::element(capture, part::SURFACE, backdrop) else {
                return missing(rec, "a surface");
            };
            let rect = surface?;
            rec.px("width", expected.size.0, rect.width);
            rec.px("height", expected.size.1, rect.height);
            // Centred in the viewport, which the reference records as the
            // margins the browser resolved.
            rec.px("marginLeft", length(style, "marginLeft"), rect.x);
            rec.px("marginTop", length(style, "marginTop"), rect.y);

            let model = BoxModel::from_style(style, subject.rect(), backdrop);
            let fill = check_fill(rec, &subject.view, &model, "backgroundColor");
            check_strokes(rec, &subject.view, &model, fill, "");
            check_radii(rec, &subject.view, &model, "");
            check_outside(rec, &subject.view, &model, "");

            if let Some(body) = body {
                let border = |side: &str| length(style, &format!("border{side}Width"));
                rec.px(
                    "paddingLeft",
                    length(style, "paddingLeft"),
                    body.x - rect.x - border("Left"),
                );
                rec.px(
                    "paddingTop",
                    length(style, "paddingTop"),
                    body.y - rect.y - border("Top"),
                );
                rec.px(
                    "paddingRight",
                    length(style, "paddingRight"),
                    rect.right() - body.right() - border("Right"),
                );
                rec.px(
                    "paddingBottom",
                    length(style, "paddingBottom"),
                    rect.bottom() - body.bottom() - border("Bottom"),
                );
            }
            Some(pixels(rect))
        }
        "body" => {
            let Some(rect) = body else {
                return missing(rec, "a body");
            };
            rec.px("width", expected.size.0, rect.width);
            rec.px("height", expected.size.1, rect.height);
            // The gap between the rows, which the content's negative margin
            // is inside of.
            let title = part_rect(capture, part::TITLE);
            let content = part_rect(capture, part::CONTENT);
            let actions = part_rect(capture, part::ACTIONS);
            let content_margin = |side: &str| {
                reference_style(expected, "dialog/modal/content")
                    .map_or(0., |style| length(&style, &format!("margin{side}")))
            };
            let gap = length(style, "rowGap");
            if let (Some(title), Some(content)) = (title, content) {
                rec.px(
                    "rowGap.title-content",
                    gap,
                    content.y - title.bottom() - content_margin("Top"),
                );
            }
            if let (Some(content), Some(actions)) = (content, actions) {
                rec.px(
                    "rowGap.content-actions",
                    gap,
                    actions.y - content.bottom() - content_margin("Bottom"),
                );
            }
            // The title and its close button are two columns of the body.
            if let (Some(title), Some(close)) = (title, part_rect(capture, CLOSE)) {
                rec.px(
                    "columnGap.title-close",
                    length(style, "columnGap"),
                    close.x - title.right(),
                );
            }
            Some(pixels(rect))
        }
        "title" => {
            let Some(subject) = Subject::element(capture, part::TITLE, surface_fill) else {
                return missing(rec, "a title");
            };
            let rect = part_rect(capture, part::TITLE)?;
            rec.px("width", expected.size.0, rect.width);
            rec.px("height", expected.size.1, rect.height);
            if let Some(body) = body {
                rec.px("left", 0., rect.x - body.x);
                rec.px("top", 0., rect.y - body.y);
            }
            text(rec, &subject, style, reference);
            Some(pixels(rect))
        }
        "content" => {
            let Some(subject) = Subject::element(capture, part::CONTENT, surface_fill) else {
                return missing(rec, "a content area");
            };
            let rect = part_rect(capture, part::CONTENT)?;
            rec.px("width", expected.size.0, rect.width);
            rec.px("height", expected.size.1, rect.height);
            if let Some(body) = body {
                rec.px("marginLeft", length(style, "marginLeft"), rect.x - body.x);
                rec.px(
                    "marginRight",
                    length(style, "marginRight"),
                    body.right() - rect.right(),
                );
            }
            if let Some(text) = subject.part(BODY_TEXT) {
                rec.px("paddingLeft", length(style, "paddingLeft"), text.x);
                rec.px("paddingTop", length(style, "paddingTop"), text.y);
                rec.px(
                    "paddingRight",
                    length(style, "paddingRight"),
                    rect.width - text.right(),
                );
                rec.px(
                    "paddingBottom",
                    length(style, "paddingBottom"),
                    rect.height - text.bottom(),
                );
            } else {
                rec.fail("text", "the body text", "not in the capture");
            }
            self::text(rec, &subject, style, reference);
            Some(pixels(rect))
        }
        "actions" | "actions-start" => {
            let start = segment == "actions-start";
            let id = if start {
                part::ACTIONS_START
            } else {
                part::ACTIONS
            };
            let Some(rect) = part_rect(capture, id) else {
                return missing(rec, "an actions group");
            };
            // Each button rounds its label's width up to a whole pixel
            // (`TEXT_WIDTH_CEILING`), so the group is as wide as the
            // reference's buttons, each rounded up, and its gaps.
            let gap = length(style, "columnGap");
            let buttons: Vec<f32> = ACTIONS
                .iter()
                .filter(|id| {
                    id.rsplit_once('/').is_some_and(|(owner, part)| {
                        owner == modal && (part == "action-start") == start
                    })
                })
                .filter_map(|id| reference::case_box(expected.theme(), id))
                .map(|(width, _)| (width - LENGTH_EPSILON).ceil())
                .collect();
            let gaps = gap * buttons.len().saturating_sub(1) as f32;
            rec.px("width", buttons.iter().sum::<f32>() + gaps, rect.width);
            rec.px("height", expected.size.1, rect.height);
            if let Some(body) = body {
                // A group is as wide as its buttons and sits at the body's
                // bottom, the end group at its right and the start group at
                // its left.
                if start {
                    rec.px("offsetLeft", 0., rect.x - body.x);
                } else {
                    rec.px("offsetRight", 0., body.right() - rect.right());
                }
                rec.px("offsetBottom", 0., body.bottom() - rect.bottom());
            }
            check_column_gaps(rec, gap, &group_actions(capture, modal, start));
            Some(pixels(rect))
        }
        action if action.starts_with("action-") => {
            let Some(&id) = ACTIONS.iter().find(|id| **id == name) else {
                return missing(rec, "the button");
            };
            let Some(subject) = Subject::element(capture, id, surface_fill) else {
                return missing(rec, "the button");
            };
            button::check(rec, &subject, expected, reference, true);
            part_rect(capture, id).map(pixels)
        }
        "close" => {
            let Some(subject) = Subject::element(capture, CLOSE, surface_fill) else {
                return missing(rec, "a close button");
            };
            let rect = part_rect(capture, CLOSE)?;
            if let Some(body) = body {
                rec.px("offsetTop", 0., rect.y - body.y);
                rec.px("offsetRight", 0., body.right() - rect.right());
            }
            // A subtle button with a glyph and no label.
            button::check(rec, &subject, expected, reference, false);
            Some(pixels(rect))
        }
        other => {
            rec.fail("part", "a known dialog part", other);
            None
        }
    }
}

/// The colour and the ink of a part that is a block of text, which fills the
/// subject.
fn text(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    style: &reference::Style,
    reference: Option<&Reference>,
) {
    let region = subject.rect();
    check_ink_color(
        rec,
        &subject.view,
        "color",
        region,
        subject.ground,
        css_color(style, "color"),
        TEXT_COLOR_TOLERANCE,
    );
    // The first pixel of the part is fill in both renderers: text does not
    // start in its line box's corner.
    check_ink_box(rec, &subject.view, reference, "text.ink", region, (0, 0));
}

/// The style of another case of the same theme.
fn reference_style(expected: &Expected, case: &str) -> Option<reference::Style> {
    reference::case_style(expected.theme(), case)
}
