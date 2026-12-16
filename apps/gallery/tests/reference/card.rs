//! Card cases: a card holding a header in every appearance, size,
//! orientation, kind and state, and cards holding a preview, a full header,
//! body text and a footer.

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use fluent_snapshot::reference::{Reference, Style};
use fluent_snapshot::{Corner, CornerModel, Layer, PixelRect, Rect, Side, View, fit_corner_radius};
use gpui_fluent_ui::component::card::part;
use gpui_fluent_ui::theme::FluentAppearance;
use image::Rgba;

use crate::checks::{
    ARC_TOLERANCE, BoxModel, CaseResult, Expected, Fit, Placing, Recorder, Subject,
    TEXT_COLOR_TOLERANCE, TEXT_WIDTH_CEILING, check_fill, check_ink_box, check_outside,
    check_part_box, check_part_paint, check_part_text_color, check_radii, check_strokes_on,
    css_color, distance, has_border, length, normalized, over, pixels,
};
use crate::suite::{self, Worker};

/// The ids the reference page gives the content it puts in a layout card's
/// slots, which the gallery's page gives its own the same way.
const PREVIEW_LOGO_CONTENT: &str = "previewLogoContent";
const HEADER_IMAGE_CONTENT: &str = "headerImageContent";
const BODY: &str = "body";

/// The manifest's name for Fluent's hidden selection checkbox.
const CHECKBOX: &str = "checkbox";

/// What a case's name says about it.
#[derive(Clone, Copy)]
struct Shape {
    /// A card holding a preview, a full header, body text and a footer.
    layout: bool,
    horizontal: bool,
}

impl Shape {
    fn of(name: &str) -> Self {
        Self {
            layout: name.starts_with("card/layout/"),
            horizontal: name.contains("/horizontal/"),
        }
    }

    /// Whether the widths and places along x of a part follow the header's
    /// text: in a horizontal layout card, the header is as wide as its
    /// title, and the preview takes what the header and footer leave.
    fn by_text(self) -> bool {
        self.layout && self.horizontal
    }

    /// The sides of the card along which nothing but its own stroke is
    /// painted: a layout card's preview runs out under the stroke on its
    /// edges.
    fn bare_sides(self) -> &'static [Side] {
        match (self.layout, self.horizontal) {
            (true, false) => &[Side::Right, Side::Bottom, Side::Left],
            (true, true) => &[Side::Top, Side::Right, Side::Bottom],
            (false, _) => &Side::ALL,
        }
    }

    /// The sides of a preview that are inside the card, clear of its edges.
    fn preview_inner_sides(self) -> &'static [Side] {
        if self.horizontal {
            &[Side::Right]
        } else {
            &[Side::Bottom]
        }
    }
}

/// One card case: the specimen in the state its case names, checked whole.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let name = case.name().clone();
    suite::control(
        worker,
        page,
        case,
        theme,
        |rec, subject, expected, reference| check(rec, subject, expected, reference, &name),
    )
}

/// Checks one card against the reference's record of it.
fn check(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    name: &str,
) {
    let shape = Shape::of(name);
    let view = &subject.view;
    rec.px("width", expected.size.0, subject.width);
    rec.px("height", expected.size.1, subject.height);

    // The card's surface. Its stroke, and its focus ring, are its `::after`:
    // a bordered box over the whole card, so they are read as the card's
    // own strokes.
    let root = subject.rect();
    let mut model = BoxModel::from_style(&expected.style, root, subject.ground);
    if let Some(after) = expected.after.as_ref().filter(|after| has_border(after)) {
        overlay_stroke(&mut model, after);
    }
    // React's focus stroke can be the same colour as the selected
    // surface. Compare it as recorded, but sample the fill inside the
    // painted stroke and use that edge colour for the corner fit.
    let reference_model = model.clone();
    if name.ends_with("/focus")
        && model.strokes.iter().all(Vec::is_empty)
        && let Some(after) = expected.after.as_ref().filter(|after| has_border(after))
        && let Some(edge) = view.pixel(root.width / 2, 0)
        && edge != model.fill
    {
        let width = length(after, "borderTopWidth").round() as i64;
        model.strokes = Side::ALL.map(|_| vec![(width, edge)]);
    }
    let fill = if shape.layout && !shape.horizontal {
        // The preview covers the top of a vertical layout card: its fill is
        // read along the bottom instead, inside the stroke.
        let depth = stroke_depth(&model, Side::Bottom) + 1;
        let found = view.pixel(root.width / 2, root.height - 1 - depth);
        rec.color("backgroundColor", model.fill, found, model.fill_tolerance);
        found.unwrap_or(model.fill)
    } else {
        check_fill(rec, view, &model, "backgroundColor")
    };
    check_strokes_on(rec, view, &reference_model, fill, "", shape.bare_sides());
    check_card_radii(rec, view, reference, &model);
    check_outside(rec, view, &model, "");

    // A point that is the card's fill in both images, which each image's ink
    // is read against.
    let ground_at = if shape.layout && !shape.horizontal {
        (
            root.width / 2,
            root.height - 1 - stroke_depth(&model, Side::Bottom) - 1,
        )
    } else {
        (root.width / 2, stroke_depth(&model, Side::Top) + 1)
    };

    // Every part the manifest records, so none is left unchecked.
    for part_name in expected.case().part_names() {
        check_part(
            rec, subject, expected, reference, shape, part_name, fill, ground_at,
        );
    }
}

/// Checks one recorded part: where it is and how large, and what it paints.
#[allow(clippy::too_many_arguments)]
fn check_part(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    shape: Shape,
    name: &'static str,
    fill: Rgba<u8>,
    ground_at: (i64, i64),
) {
    let view = &subject.view;
    // In a horizontal layout card every part after the preview is placed
    // after the header's title, and the header's own parts are as wide as
    // it.
    let follows_text = if shape.by_text() {
        Fit::EXACT.x(Placing::ByText)
    } else {
        Fit::EXACT
    };
    let text_wide = if shape.by_text() {
        Fit::TEXT.x(Placing::ByText)
    } else {
        Fit::EXACT
    };
    match name {
        "header" => {
            check_part_box(rec, subject, expected, name, part::HEADER, text_wide);
        }
        "headerText" | "headerDescription" | BODY => {
            let id = match name {
                "headerText" => part::HEADER_TEXT,
                "headerDescription" => part::HEADER_DESCRIPTION,
                _ => BODY,
            };
            let fit = if name == BODY { Fit::EXACT } else { text_wide };
            let Some((rect, record)) = check_part_box(rec, subject, expected, name, id, fit) else {
                return;
            };
            // A floating action lies over the end of the header's first
            // line; the text is read clear of it.
            let rect = clear_of_floating_action(subject, rect);
            check_part_text_color(rec, subject, name, &record.style, rect, fill);
            check_ink_box(
                rec,
                view,
                reference,
                &format!("{name}.ink"),
                text_region(rect),
                ground_at,
            );
        }
        "headerImage" | "headerAction" | "footerAction" | "previewLogo" | "floatingAction" => {
            let (id, fit) = match name {
                "headerImage" => (part::HEADER_IMAGE, follows_text),
                "headerAction" => (part::HEADER_ACTION, follows_text),
                "footerAction" => (part::FOOTER_ACTION, follows_text),
                "previewLogo" => (part::PREVIEW_LOGO, Fit::EXACT),
                _ => (part::FLOATING_ACTION, Fit::EXACT),
            };
            let Some((rect, _)) = check_part_box(rec, subject, expected, name, id, fit) else {
                return;
            };
            // What a slot holds is its own component's, checked on its own
            // page; here it must be drawn where the reference draws it.
            check_ink_box(
                rec,
                view,
                reference,
                &format!("{name}.ink"),
                pixels(rect),
                ground_at,
            );
        }
        "headerImageContent" | "previewLogoContent" => {
            let (id, fit) = if name == HEADER_IMAGE_CONTENT {
                (HEADER_IMAGE_CONTENT, follows_text)
            } else {
                (PREVIEW_LOGO_CONTENT, Fit::EXACT)
            };
            let Some((rect, record)) = check_part_box(rec, subject, expected, name, id, fit) else {
                return;
            };
            let ground = if name == PREVIEW_LOGO_CONTENT {
                preview_fill(expected).unwrap_or(fill)
            } else {
                fill
            };
            check_part_paint(rec, subject, name, &record.style, rect, ground, &Side::ALL);
        }
        "preview" => check_preview(rec, subject, expected, shape, fill),
        "footer" => {
            let Some((rect, _)) =
                check_part_box(rec, subject, expected, name, part::FOOTER, follows_text)
            else {
                return;
            };
            // Two buttons and an action, each checked on its own page; here
            // they must be drawn where the reference draws them.
            check_ink_box(rec, view, reference, "footer.ink", pixels(rect), ground_at);
        }
        CHECKBOX => check_hidden_checkbox(rec, subject, expected, reference),
        _ => rec.fail(
            name,
            "a part the card checks",
            "a part this check does not know",
        ),
    }
}

/// Checks the preview: its box, and its fill on the side that is inside the
/// card. Its other sides are the card's edges, under the card's stroke, and
/// its corners there are the card's, checked as the card's.
fn check_preview(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    shape: Shape,
    fill: Rgba<u8>,
) {
    let name = "preview";
    let Some(record) = expected.part_record(name) else {
        rec.fail(name, "a part of the case", "not in the manifest");
        return;
    };
    let Some(rect) = subject.part(part::PREVIEW) else {
        rec.fail(
            name,
            "a part of the control",
            format!("no one element observed as `{}`", part::PREVIEW),
        );
        return;
    };
    if let Some((x, y)) = record.position {
        rec.px("preview.x", x, rect.x);
        rec.px("preview.y", y, rect.y);
    }
    if shape.by_text() {
        // What the header and footer leave of the row: the header is as wide
        // as its title, which GPUI lays out up to a pixel wider or narrower
        // than the browser rounds it, so the preview is that much narrower
        // or wider.
        rec.px_within(
            "preview.width",
            record.size.0,
            rect.width,
            TEXT_WIDTH_CEILING,
        );
    } else {
        rec.px("preview.width", record.size.0, rect.width);
    }
    rec.px("preview.height", record.size.1, rect.height);

    let model = BoxModel::from_style(&record.style, pixels(rect), fill);
    let found = check_fill(rec, &subject.view, &model, "preview.backgroundColor");
    check_strokes_on(
        rec,
        &subject.view,
        &model,
        found,
        "preview.",
        shape.preview_inner_sides(),
    );
}

/// Checks Fluent's hidden selection checkbox: a 1×1 clipped input that
/// paints nothing, and only holds the keyboard focus. The card takes the
/// focus itself, so the place the input is at must show what the reference
/// shows there: the card, with nothing over it.
fn check_hidden_checkbox(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
) {
    let Some(record) = expected.part_record(CHECKBOX) else {
        rec.fail(CHECKBOX, "a part of the case", "not in the manifest");
        return;
    };
    let Some((x, y)) = record.position else {
        rec.fail(CHECKBOX, "a recorded position", "none");
        return;
    };
    let Some(reference) = reference else {
        rec.png_skipped("checkbox.paint");
        return;
    };
    let at = Rect::new(x, y, record.size.0, record.size.1);
    let at = pixels(at);
    let read = |view: &View<'_>| view.pixel(at.x, at.y);
    rec.png_color(
        "checkbox.paint",
        read(&reference.view()),
        read(&subject.view),
        TEXT_COLOR_TOLERANCE,
    );
}

/// `rect` cut short where the card's floating action begins, when the two
/// overlap.
fn clear_of_floating_action(subject: &Subject<'_>, rect: Rect) -> Rect {
    match subject.part(part::FLOATING_ACTION) {
        Some(action)
            if action.x < rect.x + rect.width
                && action.y < rect.y + rect.height
                && rect.y < action.y + action.height =>
        {
            // A pixel short of it, clear of its anti-aliased edge.
            Rect::new(
                rect.x,
                rect.y,
                (action.x - rect.x - 1.).max(0.),
                rect.height,
            )
        }
        _ => rect,
    }
}

/// The region a text's ink is compared in: its box, and a pixel either side
/// for a glyph that overhangs it.
fn text_region(rect: Rect) -> PixelRect {
    pixels(rect).inset(-1)
}

/// The preview's fill, from the reference page's inline style.
fn preview_fill(expected: &Expected) -> Option<Rgba<u8>> {
    let (_, style) = expected.part("preview")?;
    let color = css_color(&style, "backgroundColor");
    (color[3] > 0).then_some(color)
}

/// Checks the card's corners.
///
/// A raised card has a soft shadow under it, and close to a corner the
/// shadow darkens the pixels the corner model takes for the plain ground
/// around the box, so the model's fit reads the shadow as much as the arc:
/// on a card barely lighter or darker than the page, such as
/// `filled-alternative` in the light theme, it lands anywhere from 0 to 5px
/// in the reference PNG as much as in the capture. A corner is fitted and
/// checked against the manifest as usual; only when the capture's fit misses
/// the manifest's radius and the reference PNG's misses it too, so that the
/// measurement is shown not to hold for this corner, is the corner compared
/// with the PNG's instead: every pixel of the corner's window must be within
/// [`ARC_TOLERANCE`] of the reference's, reported under
/// `border<Corner>Radius.pixels`.
fn check_card_radii(
    rec: &mut Recorder,
    view: &View<'_>,
    reference: Option<&Reference>,
    model: &BoxModel,
) {
    if !model.shadow {
        check_radii(rec, view, model, "");
        return;
    }
    let Some(reference) = reference else {
        for corner in Corner::ALL {
            let property = format!("border{}Radius", corner.css());
            rec.png_skipped(&property);
            rec.png_skipped(&format!("{property}.pixels"));
        }
        return;
    };
    let theirs = reference.view();
    for (index, corner) in Corner::ALL.into_iter().enumerate() {
        let expected = model.radii[index];
        let side = match corner {
            Corner::TopLeft | Corner::BottomLeft => Side::Left,
            Corner::TopRight | Corner::BottomRight => Side::Right,
        };
        let mut layers = Vec::new();
        let mut inset = 0.;
        for (width, color) in stroke_list(model, side) {
            layers.push(Layer {
                inset,
                color: *color,
            });
            inset += *width as f32;
        }
        layers.push(Layer {
            inset,
            color: model.fill,
        });
        let corner_model = CornerModel {
            ground: model.ground,
            layers,
            horizontal_stroke: None,
            band: None,
        };
        let window = (expected.ceil() as i64 + 2).max(4);
        let property = format!("border{}Radius", corner.css());
        let fit = |view: &View<'_>| {
            fit_corner_radius(view, model.rect, corner, &corner_model, window).map(|fit| fit.radius)
        };
        let ours = fit(view);
        let holds = |fit: Option<f32>| fit.is_none_or(|radius| radius == expected);
        if holds(ours) || holds(fit(&theirs)) {
            if let Some(ours) = ours {
                rec.px(&property, expected, ours);
            }
            continue;
        }
        // The pixel of the window furthest from the reference's: how far,
        // the reference's colour and ours.
        type Miss = (u8, Option<Rgba<u8>>, Option<Rgba<u8>>);
        let mut worst: Option<Miss> = None;
        for v in 0..window {
            for u in 0..window {
                let x = match corner {
                    Corner::TopLeft | Corner::BottomLeft => model.rect.x + u,
                    Corner::TopRight | Corner::BottomRight => model.rect.right() - 1 - u,
                };
                let y = match corner {
                    Corner::TopLeft | Corner::TopRight => model.rect.y + v,
                    Corner::BottomLeft | Corner::BottomRight => model.rect.bottom() - 1 - v,
                };
                let (want, found) = (theirs.pixel(x, y), view.pixel(x, y));
                let off = match (want, found) {
                    (Some(want), Some(found)) => distance(want, found),
                    _ => u8::MAX,
                };
                if worst.is_none_or(|(most, _, _)| off > most) {
                    worst = Some((off, want, found));
                }
            }
        }
        if let Some((_, want, found)) = worst {
            rec.png_color(&format!("{property}.pixels"), want, found, ARC_TOLERANCE);
        }
    }
}

/// The strokes along `side` of a model, from the edge inward.
fn stroke_list(model: &BoxModel, side: Side) -> &[(i64, Rgba<u8>)] {
    let index = Side::ALL
        .iter()
        .position(|candidate| *candidate == side)
        .unwrap_or(0);
    &model.strokes[index]
}

/// Lays the card's `::after` stroke over its model's edges.
fn overlay_stroke(model: &mut BoxModel, after: &Style) {
    for (index, side) in Side::ALL.into_iter().enumerate() {
        let width = length(after, &format!("border{}Width", side.css())).round() as i64;
        let color = css_color(after, &format!("border{}Color", side.css()));
        model.strokes[index] = normalized(vec![(width, over(color, model.fill))], model.fill);
    }
}

/// How deep the strokes along `side` are.
fn stroke_depth(model: &BoxModel, side: Side) -> i64 {
    stroke_list(model, side)
        .iter()
        .map(|(width, _)| width)
        .sum()
}
