//! SpinButton cases.

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use fluent_snapshot::reference::Reference;
use fluent_snapshot::{
    Corner, CornerModel, Interaction, Layer, PixelRect, Side, Target, View, fit_corner_radius,
};
use gpui_fluent_ui::component::spinbutton::part;
use gpui_fluent_ui::theme::FluentAppearance;
use image::Rgba;

use crate::checks::{
    BoxModel, CaseResult, Expected, Fit, Placing, Recorder, Subject, TEXT_COLOR_TOLERANCE,
    check_fill, check_hairline_color, check_ink_box, check_ink_color, check_outside,
    check_part_box, check_strokes_on, css_color, length, over, overlay_underline, pixels,
    tolerance_for,
};
use crate::input::on_its_surface;
use crate::suite::{self, Worker};

/// The step button a case puts the pointer on, and whether the button is
/// held down.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pointer {
    Increment { pressed: bool },
    Decrement { pressed: bool },
}

impl Pointer {
    /// The pointer a case's last segment names, if it names one.
    fn of(name: &str) -> Option<Self> {
        Some(match name.rsplit('/').next()? {
            "increment-hover" => Self::Increment { pressed: false },
            "increment-pressed" => Self::Increment { pressed: true },
            "decrement-hover" => Self::Decrement { pressed: false },
            "decrement-pressed" => Self::Decrement { pressed: true },
            _ => return None,
        })
    }

    fn id(self) -> &'static str {
        match self {
            Self::Increment { .. } => part::INCREMENT,
            Self::Decrement { .. } => part::DECREMENT,
        }
    }

    fn pressed(self) -> bool {
        match self {
            Self::Increment { pressed } | Self::Decrement { pressed } => pressed,
        }
    }
}

/// One spin button case: the specimen in the state its case names, checked
/// whole.
///
/// A step button's hover and press are the pointer on that button, not on
/// the specimen's middle, which is the field: the case opens a session and
/// aims the pointer at the button. A press is held while the capture is
/// made, as the reference's `:active` is, and it focuses the field, so the
/// field shows its focus underline under the pressed button.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let name = case.name().clone();
    match Pointer::of(&name) {
        Some(pointer) => {
            let spec = suite::spec(theme, case).interaction(Interaction::Rest);
            let capture = worker.session(spec, page, case, |session| {
                let target = Target::element(pointer.id());
                if pointer.pressed() {
                    session.press(&target)?;
                } else {
                    session.hover(&target)?;
                }
                session.capture()
            });
            suite::checked(case, theme, capture, |rec, subject, expected, reference| {
                on_its_surface(rec, subject, &name, |rec, subject| {
                    check(rec, subject, expected, reference)
                })
            })
        }
        // A filled-lighter spin button is on a surface of its own.
        None => suite::control(
            worker,
            page,
            case,
            theme,
            |rec, subject, expected, reference| {
                on_its_surface(rec, subject, &name, |rec, subject| {
                    check(rec, subject, expected, reference)
                })
            },
        ),
    }
}

/// The `transform` of a focus underline that is showing. At rest Fluent
/// scales it to nothing.
const SHOWN: &str = "matrix(1, 0, 0, 1, 0, 0)";

/// Checks one spin button against the reference's record of it.
fn check(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
) {
    let view = &subject.view;

    // Nothing sizes the specimen, so this is the spin button's own width.
    rec.px("width", expected.size.0, subject.width);
    rec.px("height", expected.size.1, subject.height);

    // The root paints the fill and nothing else; its strokes and corners
    // are its `::before`, a bordered box over the whole of it, and so over
    // the step buttons too.
    let mut style = expected.style.clone();
    if let Some(before) = &expected.before {
        for (property, value) in before {
            if property.starts_with("border") {
                style.insert(property.clone(), value.clone());
            }
        }
    } else {
        rec.fail(
            "before",
            "the border's pseudo-element",
            "not in the manifest",
        );
    }
    let mut model = BoxModel::from_style(&style, subject.rect(), subject.ground);
    // The focus underline is the root's `::after`: a bottom border laid over
    // the bottom of the box, across its whole width, following its corners.
    let underline = expected
        .after
        .as_ref()
        .filter(|after| after.get("transform").is_some_and(|value| value == SHOWN));
    if let Some(after) = underline {
        overlay_underline(&mut model, after);
    }
    let fill = check_fill(rec, view, &model, "backgroundColor");

    // The parts. The field is the `<input>`, from the root's left padding to
    // the button column; each button is half the column, and its chevron is
    // centred in what its asymmetric padding leaves.
    let icon_fit = Fit::EXACT.y(Placing::Centred);
    let input = check_part_box(rec, subject, expected, "input", part::INPUT, Fit::EXACT);
    let increment = check_part_box(
        rec,
        subject,
        expected,
        "incrementButton",
        part::INCREMENT,
        Fit::EXACT,
    );
    let decrement = check_part_box(
        rec,
        subject,
        expected,
        "decrementButton",
        part::DECREMENT,
        Fit::EXACT,
    );
    let increment_icon = check_part_box(
        rec,
        subject,
        expected,
        "incrementIcon",
        part::INCREMENT_ICON,
        icon_fit,
    );
    let decrement_icon = check_part_box(
        rec,
        subject,
        expected,
        "decrementIcon",
        part::DECREMENT_ICON,
        icon_fit,
    );

    // Each button's fill, read beside its chevron, a pixel in from its left
    // edge, halfway down: on no stroke and no glyph.
    let mut button_fills = [fill, fill];
    for (index, (button, name)) in [
        (&increment, "incrementButton"),
        (&decrement, "decrementButton"),
    ]
    .into_iter()
    .enumerate()
    {
        let Some((rect, record)) = button else {
            continue;
        };
        let rect = pixels(*rect);
        let background = css_color(&record.style, "backgroundColor");
        let found = view.pixel(rect.x + 1, rect.y + rect.height / 2);
        rec.color(
            &format!("{name}.backgroundColor"),
            over(background, fill),
            found,
            tolerance_for(background),
        );
        button_fills[index] = found.unwrap_or(over(background, fill));
    }
    let [increment_fill, decrement_fill] = button_fills;

    // The strokes. The middle of the right side is the top row of the
    // decrement button, so what is inside the right stroke there is that
    // button's fill.
    check_strokes_on(
        rec,
        view,
        &model,
        fill,
        "",
        &[Side::Top, Side::Bottom, Side::Left],
    );
    check_strokes_on(rec, view, &model, decrement_fill, "", &[Side::Right]);
    // The right corners are over the buttons. A button showing its own fill
    // has it on the root's, and the root's shows at the anti-aliased edge of
    // the button's: in high contrast a hovered button's corner pixel is the
    // root's black, in both renderers. A corner model has one colour per
    // ring and cannot hold that, so fitted to the reference PNG itself such a
    // corner can read a pixel under the manifest's radius. A corner over a
    // filled button must read as the reference's does: as the manifest's
    // radius where the box and the button share it, or as the PNG's own
    // corner reads. A button painted without its corner reads as neither.
    let button_radii = [
        increment
            .as_ref()
            .map(|(_, record)| length(&record.style, "borderTopRightRadius")),
        decrement
            .as_ref()
            .map(|(_, record)| length(&record.style, "borderBottomRightRadius")),
    ];
    for (index, corner) in Corner::ALL.into_iter().enumerate() {
        let (inside, button_radius) = match corner {
            Corner::TopRight => (increment_fill, button_radii[0]),
            Corner::BottomRight => (decrement_fill, button_radii[1]),
            Corner::TopLeft | Corner::BottomLeft => (fill, None),
        };
        let property = format!("border{}Radius", corner.css());
        let Some(found) = fit_corner(view, &model, index, corner, inside) else {
            continue;
        };
        if inside == fill {
            rec.px(&property, model.radii[index], found);
            continue;
        }
        let Some(reference) = reference else {
            rec.png_skipped(&property);
            continue;
        };
        let Some(read) = fit_corner(&reference.view(), &model, index, corner, inside) else {
            rec.fail(&property, "a corner", "none in the reference PNG");
            continue;
        };
        let manifest = button_radius.filter(|radius| *radius == model.radii[index]);
        let mut wanted = Vec::new();
        if let Some(radius) = manifest {
            wanted.push(format!("{radius}px"));
        }
        if manifest != Some(read) {
            wanted.push(format!("{read}px as the PNG reads"));
        }
        let wanted = wanted.join(", or ");
        let matches = manifest == Some(found) || read == found;
        rec.text(
            &property,
            wanted.clone(),
            if matches {
                wanted
            } else {
                format!("{found}px")
            },
        );
    }
    check_outside(rec, view, &model, "");

    // The chevrons: their colour, and where their ink is against the PNG.
    // Each is read in its icon's box, cut to its button less the root's
    // strokes and the underline: the icon's box runs past the button's, and
    // the button's outer corner is the root's arc.
    let inset = |side: Side| -> i64 {
        let index = Side::ALL
            .iter()
            .position(|candidate| *candidate == side)
            .unwrap_or(0);
        model.strokes[index].iter().map(|(width, _)| width).sum()
    };
    let inner = PixelRect::new(
        inset(Side::Left),
        inset(Side::Top),
        model.rect.width - inset(Side::Left) - inset(Side::Right),
        model.rect.height - inset(Side::Top) - inset(Side::Bottom),
    );
    for (button, icon, name) in [
        (&increment, &increment_icon, "incrementIcon"),
        (&decrement, &decrement_icon, "decrementIcon"),
    ] {
        let (Some((button, _)), Some((icon, record))) = (button, icon) else {
            continue;
        };
        let button = pixels(*button);
        let region = intersect(intersect(pixels(*icon), button), inner);
        // A chevron is a one-pixel diagonal, which no pixel of covers
        // whole: neither renderer's ink reaches the manifest's colour
        // (light rest: 97 wanted, 119 at the most covered pixel of both).
        // Its colour is the PNG's, read the same way in each image.
        let ground_at = (button.x + 1, button.y + button.height / 2);
        check_hairline_color(
            rec,
            view,
            reference,
            &format!("{name}.color"),
            region,
            ground_at,
            css_color(&record.style, "color"),
        );
        check_ink_box(
            rec,
            view,
            reference,
            &format!("{name}.ink"),
            region,
            ground_at,
        );
    }

    // The value's text, in the field less the root's strokes.
    if let Some((input, input_record)) = &input {
        let input = pixels(*input);
        let region = intersect(input, inner);
        check_ink_color(
            rec,
            view,
            "input.color",
            region,
            fill,
            css_color(&input_record.style, "color"),
            TEXT_COLOR_TOLERANCE,
        );
        let ground_at = (input.x + input.width / 2, inset(Side::Top) + 1);
        check_ink_box(rec, view, reference, "text.ink", region, ground_at);
    }
}

/// The radius one corner of the box fits best, read against `inside` as
/// the colour within its strokes: the root's fill, or the fill of the step
/// button under that corner. `None` where nothing can be read.
///
/// This is `check_radii`'s fit for one corner, with the inside colour given
/// rather than the model's fill, which is the one thing that differs at the
/// right-hand corners of a spin button.
fn fit_corner(
    view: &View<'_>,
    model: &BoxModel,
    index: usize,
    corner: Corner,
    inside: Rgba<u8>,
) -> Option<f32> {
    let expected = model.radii[index];
    let side_index = |side: Side| {
        Side::ALL
            .iter()
            .position(|candidate| *candidate == side)
            .unwrap_or(0)
    };
    let vertical = match corner {
        Corner::TopLeft | Corner::BottomLeft => Side::Left,
        Corner::TopRight | Corner::BottomRight => Side::Right,
    };
    let horizontal = if corner.is_bottom() {
        Side::Bottom
    } else {
        Side::Top
    };
    let vertical_strokes = &model.strokes[side_index(vertical)];
    let horizontal_strokes = &model.strokes[side_index(horizontal)];

    let mut layers = Vec::new();
    if let Some((width, color)) = model.outline {
        layers.push(Layer {
            inset: -(width as f32),
            color,
        });
    }
    let mut inset = 0.;
    for (width, color) in vertical_strokes {
        layers.push(Layer {
            inset,
            color: *color,
        });
        inset += *width as f32;
    }
    layers.push(Layer {
        inset,
        color: inside,
    });
    let side_color = vertical_strokes.first().map(|stroke| stroke.1);
    let horizontal_color = horizontal_strokes.first().map(|stroke| stroke.1);
    let horizontal_stroke = match (side_color, horizontal_color) {
        (Some(side), Some(horizontal)) if side != horizontal => Some(horizontal),
        _ => None,
    };
    let corner_model = CornerModel {
        ground: model.ground,
        layers,
        horizontal_stroke,
        band: model
            .band
            .filter(|_| corner.is_bottom())
            .map(|(width, color)| (width as f32, color)),
    };
    // The window `check_radii` gives a corner of this size.
    let window = (expected.ceil() as i64 + if expected > 8. { 1 } else { 2 }).max(4);
    fit_corner_radius(view, model.rect, corner, &corner_model, window).map(|fit| fit.radius)
}

/// The part of `a` that is also in `b`.
fn intersect(a: PixelRect, b: PixelRect) -> PixelRect {
    let x = a.x.max(b.x);
    let y = a.y.max(b.y);
    let right = a.right().min(b.right());
    let bottom = a.bottom().min(b.bottom());
    PixelRect::new(x, y, (right - x).max(0), (bottom - y).max(0))
}
