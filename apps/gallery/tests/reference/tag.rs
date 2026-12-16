//! Tag cases.

use fluent_gallery::case::{Case, State};
use fluent_gallery::pages::Page;
use fluent_gallery::pages::tag::{AVATAR, Form, GROUP_TAGS, Kind, PartsForm};
use fluent_snapshot::reference::{Reference, Style};
use fluent_snapshot::{
    Corner, CornerModel, Interaction, Layer, PixelRect, Rect, Side, Target, View, edge_run,
    fit_corner_radius_over, ink_peak,
};
use gpui_fluent_ui::component::avatar::part as avatar_part;
use gpui_fluent_ui::component::tag::part;
use gpui_fluent_ui::theme::FluentAppearance;
use image::Rgba;

use crate::badge::check_glyph_color;
use crate::checks::{
    ARC_TOLERANCE, BoxModel, CaseResult, Expected, Fit, Placing, Recorder, Subject,
    TEXT_COLOR_TOLERANCE, check_fill, check_hairline_color, check_ink_box, check_ink_color,
    check_ink_weight, check_outside, check_part_box, check_radii, check_radii_on, check_strokes,
    check_strokes_at, check_strokes_on, css_color, distance, length, over, pixels, rgb,
};
use crate::suite::{self, Worker};

/// One tag case: the specimen in the state its case names, checked whole.
///
/// A tag of one button takes its state as any control does. In a tag of two
/// the state belongs to one of them: the case aims the pointer at that
/// button, or tabs to it, the secondary button being the second tab stop.
///
/// A tag with media or a second line, and a selected tag, is checked as the
/// form of tag it is, with its media and its second line besides. A group
/// with overflow is checked by [`overflow_case`].
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let (form, media) = match Kind::of(case.name()) {
        Some(Kind::Form(form)) => (form, false),
        Some(Kind::Media(parts)) => (form_of(parts), true),
        Some(Kind::SecondaryText(parts, media)) => (form_of(parts), media),
        Some(Kind::Selected) => (Form::Dismissible, false),
        Some(Kind::Overflow) => return overflow_case(worker, page, case, theme),
        Some(Kind::Group) | None => {
            return suite::control(worker, page, case, theme, check_group);
        }
    };
    let state = case.state();
    let target = match form {
        Form::Secondary => Some(part::SECONDARY),
        Form::Selected => Some(part::PRIMARY),
        _ => None,
    };
    let check = |rec: &mut Recorder,
                 subject: &Subject<'_>,
                 expected: &Expected,
                 reference: Option<&Reference>| {
        check(rec, subject, expected, reference, form, state, media)
    };
    match target.filter(|_| state.is_interaction()) {
        Some(id) => {
            let spec = suite::spec(theme, case).interaction(Interaction::Rest);
            let capture = worker.session(spec, page, case, |session| {
                let target = Target::element(id);
                match state {
                    State::Hover => session.hover(&target)?,
                    State::Pressed => session.press(&target)?,
                    _ => {
                        session.tab()?;
                        if id == part::SECONDARY {
                            session.tab()?;
                        }
                    }
                }
                session.capture()
            });
            suite::checked(case, theme, capture, check)
        }
        None => suite::control(worker, page, case, theme, check),
    }
}

/// The form of the `tag/<appearance>/…` grammar a tag with media or a second
/// line is checked as. A tag of two buttons takes its state on the primary
/// one, as a selected tag of two does.
fn form_of(parts: PartsForm) -> Form {
    match parts {
        PartsForm::Tag => Form::Label,
        PartsForm::Dismissible => Form::Dismissible,
        PartsForm::Interaction => Form::Primary,
        PartsForm::Split => Form::Selected,
    }
}

/// The corners of a box with media at its start whose radii are read: the
/// avatar sits a pixel inside the stroke, in the window a corner at the
/// start is fitted over, so only the corners at the end are.
const END_CORNERS: [Corner; 2] = [Corner::TopRight, Corner::BottomRight];

/// The sides of a box with media at its start whose strokes are read: the
/// avatar is in the two pixels past the start's stroke that a stroke is read
/// through.
const CLEAR_OF_MEDIA: [Side; 3] = [Side::Top, Side::Right, Side::Bottom];

/// A point that is the fill of a tag's box, or of one button of it, in the
/// reference and here: beside the left stroke, half way down, where no
/// glyph or text of any form reaches.
fn fill_at(rect: PixelRect) -> (i64, i64) {
    (rect.x + 2, rect.y + rect.height / 2)
}

/// [`fill_at`] for a tag that may have media, whose avatar is where that
/// point is: then the point is in the gap after the avatar, half way down.
fn ground_at(subject: &Subject<'_>, host: PixelRect) -> (i64, i64) {
    match subject.part(part::MEDIA) {
        Some(media) => (media.right().round() as i64 - 2, host.y + host.height / 2),
        None => fill_at(host),
    }
}

/// Checks one tag against the reference's record of it.
fn check(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    form: Form,
    state: State,
    media: bool,
) {
    let view = &subject.view;

    // A tag is as wide as its label and what is beside it.
    rec.px_text("width", expected.size.0, subject.width);
    rec.px("height", expected.size.1, subject.height);

    let focused = state == State::Focus;
    match form {
        Form::Label | Form::Icon | Form::Dismissible => {
            let model = BoxModel::from_style(&expected.style, subject.rect(), subject.ground);
            let fill = check_fill(rec, view, &model, "backgroundColor");
            if media {
                check_strokes_on(rec, view, &model, fill, "", &CLEAR_OF_MEDIA);
                check_radii_on(rec, view, &model, "", &END_CORNERS);
            } else {
                check_strokes(rec, view, &model, fill, "");
                check_radii(rec, view, &model, "");
            }
            check_outside(rec, view, &model, "");
            check_content(rec, subject, expected, reference, &model, fill, false);
            check_glyph(
                rec,
                subject,
                expected,
                reference,
                "dismissIcon",
                part::DISMISS_ICON,
                subject.rect(),
            );
        }
        Form::Primary | Form::Secondary | Form::Selected => {
            // The tag itself paints nothing: its two buttons do. Each has
            // the other beside it, and the focus outline of one is drawn
            // over the two pixels of the other that it covers, so what is
            // read of a button is what the other leaves of it.
            let has_secondary = form != Form::Primary;
            let secondary_focused = focused && form == Form::Secondary;
            let primary_focused = focused && !secondary_focused;

            if let Some((rect, record)) =
                check_part_box(rec, subject, expected, "primary", part::PRIMARY, Fit::TEXT)
            {
                let rect = pixels(rect);
                let model = BoxModel::from_style(&record.style, rect, subject.ground);
                let fill = check_fill(rec, view, &model, "primary.backgroundColor");
                let sides: &[Side] = match (secondary_focused, media) {
                    (true, false) => &[Side::Top, Side::Bottom, Side::Left],
                    (true, true) => &[Side::Top, Side::Bottom],
                    (false, false) => &Side::ALL,
                    (false, true) => &CLEAR_OF_MEDIA,
                };
                check_strokes_on(rec, view, &model, fill, "primary.", sides);
                // A corner is fitted with the ground around it, and beside
                // a focused button of two that is the other button or its
                // own outline over it. The corners are read in the three
                // other states of the same tag.
                let corners: &[Corner] = if media { &END_CORNERS } else { &Corner::ALL };
                if !has_secondary {
                    check_radii_on(rec, view, &model, "primary.", corners);
                } else if !focused {
                    check_joined_corners(rec, view, &model, "primary.", corners);
                }
                let free: &[Side] = if has_secondary {
                    &[Side::Top, Side::Bottom, Side::Left]
                } else {
                    &Side::ALL
                };
                if !secondary_focused {
                    check_outline(rec, view, &model, "primary.", free, rect.width / 2);
                }
                // An outline tag's primary button shows the filled half
                // of its bundled glyph while it is hovered or pressed.
                let filled = expected.name().starts_with("tag/outline/")
                    && form != Form::Secondary
                    && matches!(state, State::Hover | State::Pressed);
                check_content(rec, subject, expected, reference, &model, fill, filled);
            }

            if has_secondary {
                if let Some((rect, record)) = check_part_box(
                    rec,
                    subject,
                    expected,
                    "secondary",
                    part::SECONDARY,
                    Fit::EXACT.x(Placing::ByText),
                ) {
                    let rect = pixels(rect);
                    let model = BoxModel::from_style(&record.style, rect, subject.ground);
                    let fill = check_fill(rec, view, &model, "secondary.backgroundColor");
                    // The top and bottom are read a quarter of the way
                    // along: a pill's rounded end starts at the middle of
                    // a button this narrow.
                    for side in [Side::Top, Side::Bottom] {
                        check_strokes_at(
                            rec,
                            view,
                            &model,
                            fill,
                            "secondary.",
                            side,
                            rect.width / 4,
                        );
                    }
                    let sides: &[Side] = if primary_focused {
                        &[Side::Right]
                    } else {
                        &[Side::Right, Side::Left]
                    };
                    check_strokes_on(rec, view, &model, fill, "secondary.", sides);
                    if !focused {
                        check_secondary_corners(rec, view, &model, &record.style, "secondary.");
                    }
                    if !primary_focused {
                        // Read a quarter of the way along, as the strokes
                        // are.
                        check_outline(
                            rec,
                            view,
                            &model,
                            "secondary.",
                            &[Side::Top, Side::Right, Side::Bottom],
                            rect.width / 4,
                        );
                    }
                    // The dismiss glyph, which the manifest has no part
                    // for: it is in the button's colour, in the middle of
                    // the button, as large as the button's font size.
                    let edge = length(&record.style, "fontSize").round() as i64;
                    let region = clear_of_ends(
                        PixelRect::new(
                            rect.x + (rect.width - edge) / 2,
                            rect.y + (rect.height - edge) / 2,
                            edge,
                            edge,
                        ),
                        &model,
                    );
                    check_hairline_color(
                        rec,
                        view,
                        reference,
                        "secondary.color",
                        region,
                        fill_at(rect),
                        css_color(&record.style, "color"),
                    );
                    check_ink_box(rec, view, reference, "secondary.ink", region, fill_at(rect));
                }
            } else if subject.part(part::SECONDARY).is_some() {
                rec.fail("secondary", "no secondary button", "one");
            }
        }
    }
}

/// Checks what is in a tag's box, or in the primary button of a tag of two:
/// the glyph before the label, where the case has one, and the label.
/// `host` is that box and `fill` the colour found in it. `filled` is whether
/// the glyph showing is the filled half of a bundled one.
fn check_content(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    host: &BoxModel,
    fill: Rgba<u8>,
    filled: bool,
) {
    let view = &subject.view;
    if expected.part_record("icon").is_some() {
        if let Some((rect, record)) =
            check_part_box(rec, subject, expected, "icon", part::ICON, Fit::EXACT)
        {
            let region = glyph_region(&record.style, pixels(rect));
            if filled {
                // Fluent colours the filled glyph itself, which the
                // manifest has no record of: `parts.icon` is the slot the
                // glyph is in, and keeps the button's colour. The colour
                // is the reference PNG's, read at the most covered pixel
                // of each image, and so is how much of the box is ink,
                // which is what tells the filled glyph from the regular
                // one. The corner of the glyph's box is fill in both.
                let ground_at = (region.x, region.bottom() - 1);
                let peak = |view: &View<'_>| {
                    let ground = view.pixel(ground_at.0, ground_at.1)?;
                    ink_peak(view, region, ground)
                };
                match reference {
                    Some(reference) => rec.png_color(
                        "icon.color",
                        peak(&reference.view()),
                        peak(view),
                        TEXT_COLOR_TOLERANCE,
                    ),
                    None => rec.png_skipped("icon.color"),
                }
                check_ink_weight(rec, view, reference, "icon.weight", region, ground_at);
            } else {
                // The glyph's colour, as a glyph thinner than a pixel shows
                // it. Where its ink is cannot be compared: the reference
                // page's glyph is not among the bundled ones, and the one
                // standing in for it is another shape.
                check_glyph_color(
                    rec,
                    "icon.color",
                    view,
                    region,
                    fill,
                    css_color(&record.style, "color"),
                );
            }
        }
    } else if subject.part(part::ICON).is_some() {
        rec.fail("icon", "no glyph", "one");
    }

    check_media(rec, subject, expected, reference, fill);

    // Over a second line the label is centred with it in a grid row the two
    // share the tag's height between, which puts each half a pixel from a
    // whole one; GPUI lays out on whole pixels.
    let two_lines = expected.part_record("secondaryText").is_some();
    let text_fit = if two_lines {
        Fit::TEXT.y(Placing::Centred)
    } else {
        Fit::TEXT
    };
    if two_lines {
        if let Some((rect, record)) = check_part_box(
            rec,
            subject,
            expected,
            "secondaryText",
            part::SECONDARY_TEXT,
            text_fit,
        ) {
            check_ink_color(
                rec,
                view,
                "secondaryText.color",
                pixels(rect),
                fill,
                css_color(&record.style, "color"),
                TEXT_COLOR_TOLERANCE,
            );
            check_ink_box(
                rec,
                view,
                reference,
                "secondaryText.ink",
                clear_of_ends(text_region(&record.style, pixels(rect)), host),
                ground_at(subject, host.rect),
            );
        }
    } else if subject.part(part::SECONDARY_TEXT).is_some() {
        rec.fail("secondaryText", "no second line", "one");
    }

    if let Some((rect, record)) = check_part_box(
        rec,
        subject,
        expected,
        "primaryText",
        part::PRIMARY_TEXT,
        text_fit,
    ) {
        check_ink_color(
            rec,
            view,
            "primaryText.color",
            pixels(rect),
            fill,
            css_color(&record.style, "color"),
            TEXT_COLOR_TOLERANCE,
        );
        check_ink_box(
            rec,
            view,
            reference,
            "primaryText.ink",
            clear_of_ends(text_region(&record.style, pixels(rect)), host),
            ground_at(subject, host.rect),
        );
    }
}

/// `region` without the rows at its top and bottom that the rounded ends of
/// the `host` box reach into: a pill's ends, mostly, which come further in
/// than the padding beside a label. What is read in a region is ink against
/// the fill, and a stroke in it would be read as ink.
///
/// A row is kept where the stroke's inner edge, and a pixel more for its
/// anti-aliasing, is outside the region at both ends.
fn clear_of_ends(region: PixelRect, host: &BoxModel) -> PixelRect {
    const STROKE: f32 = 1.;
    let [top_left, top_right, bottom_right, bottom_left] = host.radii;
    let rect = host.rect;
    // How far in from the box's side the arc of a corner of `radius` is,
    // `depth` pixels from the box's top or bottom edge.
    let reach = |radius: f32, depth: f32| {
        let rise = (radius - depth).max(0.);
        radius - (radius * radius - rise * rise).max(0.).sqrt()
    };
    let left_room = (region.x - rect.x) as f32;
    let right_room = (rect.right() - region.right()) as f32;
    let reached = |left: f32, right: f32, depth: f32| {
        reach(left, depth) + STROKE + 1. > left_room
            || reach(right, depth) + STROKE + 1. > right_room
    };
    let (mut top, mut bottom) = (region.y, region.bottom());
    while top < bottom && reached(top_left, top_right, (top - rect.y) as f32) {
        top += 1;
    }
    while top < bottom && reached(bottom_left, bottom_right, (rect.bottom() - bottom) as f32) {
        bottom -= 1;
    }
    PixelRect::new(region.x, top, region.width, bottom - top)
}

/// Fits the corners of the primary button of a tag of two: what
/// `check_radii` does, for the one thing at this button's right corners that
/// a box model has no word for.
///
/// The button has no right stroke, so its top and bottom strokes run to its
/// right edge and end there square. A corner model's strokes are those of
/// the corner's vertical side, which at the right is none, and its fill
/// would reach the top and bottom edges. The horizontal stroke is fitted as
/// a band along that edge, over the fill, which is what CSS paints.
fn check_joined_corners(
    rec: &mut Recorder,
    view: &View<'_>,
    model: &BoxModel,
    prefix: &str,
    corners: &[Corner],
) {
    let strokes_of = |side: Side| {
        let index = Side::ALL
            .iter()
            .position(|candidate| *candidate == side)
            .unwrap_or(0);
        model.strokes[index].as_slice()
    };
    for (index, corner) in Corner::ALL.into_iter().enumerate() {
        if !corners.contains(&corner) {
            continue;
        }
        let vertical = match corner {
            Corner::TopLeft | Corner::BottomLeft => Side::Left,
            Corner::TopRight | Corner::BottomRight => Side::Right,
        };
        let horizontal = if corner.is_bottom() {
            Side::Bottom
        } else {
            Side::Top
        };

        let mut layers = Vec::new();
        if let Some((width, color)) = model.outline {
            layers.push(Layer {
                inset: -(width as f32),
                color,
            });
        }
        let mut inset = 0.;
        for (width, color) in strokes_of(vertical) {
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

        let side_color = strokes_of(vertical).first().map(|stroke| stroke.1);
        let (horizontal_stroke, band) = match (side_color, strokes_of(horizontal).first()) {
            // Two strokes of two colours meet along the corner's diagonal.
            (Some(side), Some((_, horizontal))) if side != *horizontal => (Some(*horizontal), None),
            (None, Some((width, color))) => (None, Some((*width as f32, *color))),
            _ => (None, None),
        };
        let corner_model = CornerModel {
            ground: model.ground,
            layers,
            horizontal_stroke,
            band,
        };
        let expected = model.radii[index];
        // The window `check_radii` reads.
        let window = (expected.ceil() as i64 + if expected > 8. { 1 } else { 2 }).max(4);
        let Some(fit) = fit_corner_radius_over(
            view,
            model.rect,
            corner,
            &corner_model,
            &model.shadows,
            window,
        ) else {
            continue;
        };
        rec.px(
            &format!("{prefix}border{}Radius", corner.css()),
            expected,
            fit.radius,
        );
    }
}

/// Fits the corners of a tag's secondary button: what `check_radii` does,
/// for the two things at this button's corners that a box model has no
/// word for.
///
/// A filled or brand tag strokes the button at its sides only. Round a
/// right corner CSS narrows that stroke to nothing, where a box model has
/// one stroke all the way round. The corner is fitted with the stroke
/// ending at the corner's diagonal instead, which is the same stroke in
/// amount, and what a corner model has for two strokes that meet.
///
/// Disabled, the same tag strokes the button's top and bottom in a
/// transparent colour, which the fill shows through, and CSS joins those to
/// the left stroke along the diagonal of each left corner: the corner's one
/// pixel is half the left stroke and half the fill. A fit cannot tell that
/// pixel from a rounded corner's where the ground is the colour between
/// the two, as it is in the dark theme, so the pixel is read instead. It is
/// the mean of two colours, which is a whole level or half of one: a level
/// either way is the rounding.
fn check_secondary_corners(
    rec: &mut Recorder,
    view: &View<'_>,
    model: &BoxModel,
    style: &Style,
    prefix: &str,
) {
    let strokes_of = |side: Side| {
        let index = Side::ALL
            .iter()
            .position(|candidate| *candidate == side)
            .unwrap_or(0);
        model.strokes[index].as_slice()
    };
    let rect = model.rect;
    for (index, corner) in Corner::ALL.into_iter().enumerate() {
        let (vertical, x) = match corner {
            Corner::TopLeft | Corner::BottomLeft => (Side::Left, rect.x),
            Corner::TopRight | Corner::BottomRight => (Side::Right, rect.right() - 1),
        };
        let (horizontal, width, y) = if corner.is_bottom() {
            (Side::Bottom, "borderBottomWidth", rect.bottom() - 1)
        } else {
            (Side::Top, "borderTopWidth", rect.y)
        };
        let stroked = length(style, width) > 0.;
        let side_color = strokes_of(vertical).first().map(|stroke| stroke.1);
        let horizontal_color = strokes_of(horizontal).first().map(|stroke| stroke.1);

        let horizontal_stroke = match (side_color, horizontal_color) {
            (Some(side), Some(horizontal)) if side != horizontal => Some(horizontal),
            (Some(side), None) if stroked && vertical == Side::Left => {
                let mean = |channel: usize| {
                    ((u16::from(side[channel]) + u16::from(model.fill[channel])) / 2) as u8
                };
                let wanted = Rgba([mean(0), mean(1), mean(2), 255]);
                let found = view.pixel(x, y);
                let actual = match found {
                    Some(found) if distance(found, wanted) <= 1 => rgb(wanted),
                    Some(found) => rgb(found),
                    None => "outside the picture".to_string(),
                };
                rec.text(
                    &format!("{prefix}corner{}", corner.css()),
                    rgb(wanted),
                    actual,
                );
                continue;
            }
            (Some(_), None) if !stroked && vertical == Side::Right => Some(model.fill),
            _ => None,
        };

        let mut layers = Vec::new();
        if let Some((width, color)) = model.outline {
            layers.push(Layer {
                inset: -(width as f32),
                color,
            });
        }
        let mut inset = 0.;
        for (width, color) in strokes_of(vertical) {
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
            horizontal_stroke,
            band: None,
        };
        let expected = model.radii[index];
        // The window `check_radii` reads.
        let window = (expected.ceil() as i64 + if expected > 8. { 1 } else { 2 }).max(4);
        let Some(fit) =
            fit_corner_radius_over(view, rect, corner, &corner_model, &model.shadows, window)
        else {
            continue;
        };
        rec.px(
            &format!("{prefix}border{}Radius", corner.css()),
            expected,
            fit.radius,
        );
    }
}

/// Where a label's ink is read: its box without its padding, and a pixel
/// wider at its end, for a text a fraction wider than the reference's. That
/// is clear of a stroke the box ends at, and of a pill's rounded end.
fn text_region(style: &Style, rect: PixelRect) -> PixelRect {
    let side = |name: &str| length(style, name).round() as i64;
    let (left, right) = (side("paddingLeft"), side("paddingRight"));
    PixelRect::new(
        rect.x + left,
        rect.y,
        rect.width - left - right + 1,
        rect.height - side("paddingBottom"),
    )
}

/// Where a padded glyph's ink is read: its box without its padding, and a
/// pixel wider at each side, for a glyph a fraction of a pixel from the
/// reference's where the label before it decides its place. That is still
/// clear of the label and of the tag's stroke.
fn glyph_region(style: &Style, rect: PixelRect) -> PixelRect {
    let left = length(style, "paddingLeft").round() as i64;
    let right = length(style, "paddingRight").round() as i64;
    PixelRect::new(
        rect.x + left - 1,
        rect.y,
        rect.width - left - right + 2,
        rect.height,
    )
}

/// Checks a padded glyph of a tag against `parts.<name>`: its box, its
/// colour and where its ink is. A dismiss glyph is two hairlines, so its
/// colour is read as one is.
fn check_glyph(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    name: &str,
    id: &'static str,
    host: PixelRect,
) {
    if expected.part_record(name).is_none() {
        if subject.part(id).is_some() {
            rec.fail(name, "no glyph", "one");
        }
        return;
    }
    let Some((rect, record)) = check_part_box(
        rec,
        subject,
        expected,
        name,
        id,
        Fit::EXACT.x(Placing::ByText),
    ) else {
        return;
    };
    let region = glyph_region(&record.style, pixels(rect));
    check_hairline_color(
        rec,
        &subject.view,
        reference,
        &format!("{name}.color"),
        region,
        ground_at(subject, host),
        css_color(&record.style, "color"),
    );
    check_ink_box(
        rec,
        &subject.view,
        reference,
        &format!("{name}.ink"),
        region,
        ground_at(subject, host),
    );
}

/// Checks the focus outline of one button of a tag of two, or that it has
/// none, on the `sides` the other button is not at: its width and colour,
/// then the ground past it. The top and bottom are read `across` pixels
/// along from the left.
fn check_outline(
    rec: &mut Recorder,
    view: &View<'_>,
    model: &BoxModel,
    prefix: &str,
    sides: &[Side],
    across: i64,
) {
    let (width, color) = model.outline.unwrap_or((0, model.ground));
    let describe = |found: &[Option<Rgba<u8>>]| {
        found
            .iter()
            .map(|pixel| pixel.map_or("none".to_string(), rgb))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let wanted: Vec<Option<Rgba<u8>>> = std::iter::repeat_n(Some(color), width as usize)
        .chain(std::iter::repeat_n(Some(model.ground), 2))
        .collect();
    let mut actual = describe(&wanted);
    for side in sides.iter().copied() {
        let along = match side {
            Side::Left | Side::Right => model.rect.height / 2,
            Side::Top | Side::Bottom => across,
        };
        let mut found = edge_run(view, model.rect, side, along, -(width + 2), 0);
        found.reverse();
        // A side with no straight run, a pill's end, is read through an
        // arc, as `check_outside` reads one.
        let [top_left, top_right, bottom_right, bottom_left] = model.radii;
        let (corners, run) = match side {
            Side::Top => (top_left + top_right, model.rect.width),
            Side::Bottom => (bottom_left + bottom_right, model.rect.width),
            Side::Left => (top_left + bottom_left, model.rect.height),
            Side::Right => (top_right + bottom_right, model.rect.height),
        };
        let tolerance = if corners >= run as f32 - 0.5 {
            ARC_TOLERANCE
        } else {
            0
        };
        let pass = found.iter().zip(&wanted).all(|(found, wanted)| {
            found
                .zip(*wanted)
                .is_some_and(|(a, b)| distance(a, b) <= tolerance)
        });
        if !pass {
            actual = format!(
                "{} on the {} side",
                describe(&found),
                side.css().to_lowercase()
            );
            break;
        }
    }
    rec.text(&format!("{prefix}outline"), describe(&wanted), actual);
}

/// Checks a group of tags: where each tag is and what it paints, and the
/// space between them.
///
/// The manifest measures the group's three tags under their own names, and
/// under `primaryText`, `dismissIcon` and `icon` the first of each in the
/// group: the first tag's label and dismiss glyph, and the second tag's
/// glyph. Every tag of a group has those parts, so none can be found by its
/// id alone; the label and the dismiss glyph are read where the manifest
/// has them, against the reference PNG.
fn check_group(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
) {
    let view = &subject.view;
    rec.px("height", expected.size.1, subject.height);

    // Each tag is as wide as its label, which may be a fraction of a pixel
    // wider than the reference's. Those fractions add up along the row, so
    // a tag is held to where the tag before it ends here, plus the space
    // the reference has between the two; and the group's width to where
    // the last tag ends, plus what the reference has past it. The manifest
    // states a length to a hundredth of a pixel and these are differences
    // of several, so each is taken to the nearest tenth: both are whole
    // pixels.
    let tenth = |length: f32| (length * 10.).round() / 10.;
    let mut tags: Vec<Rect> = Vec::new();
    // Where the tag before ends, here and in the reference.
    let mut before: Option<(f32, f32)> = None;
    for name in GROUP_TAGS {
        let Some(record) = expected.part_record(name) else {
            rec.fail(name, "a part of the case", "not in the manifest");
            continue;
        };
        let Some(rect) = subject.part(name) else {
            rec.fail(name, "a tag of the group", "no one element observed");
            continue;
        };
        if let Some((x, y)) = record.position {
            let wanted = match before {
                Some((ours, theirs)) => ours + tenth(x - theirs),
                None => x,
            };
            rec.px(&format!("{name}.x"), wanted, rect.x);
            rec.px(&format!("{name}.y"), y, rect.y);
            before = Some((rect.right(), x + record.size.0));
        }
        rec.px_text(&format!("{name}.width"), record.size.0, rect.width);
        rec.px(&format!("{name}.height"), record.size.1, rect.height);
        let model = BoxModel::from_style(&record.style, pixels(rect), subject.ground);
        let fill = check_fill(rec, view, &model, &format!("{name}.backgroundColor"));
        let prefix = format!("{name}.");
        check_strokes(rec, view, &model, fill, &prefix);
        check_radii(rec, view, &model, &prefix);
        check_ink_color(
            rec,
            view,
            &format!("{name}.color"),
            // The label and the glyphs, inside the strokes.
            pixels(rect).inset(2),
            fill,
            css_color(&record.style, "color"),
            TEXT_COLOR_TOLERANCE,
        );
        tags.push(rect);
    }
    if let Some((ours, theirs)) = before {
        rec.px(
            "width",
            ours + tenth(expected.size.0 - theirs),
            subject.width,
        );
    }
    let gap = length(&expected.style, "columnGap");
    for pair in tags.windows(2) {
        rec.px("columnGap", gap, pair[1].x - pair[0].right());
    }

    let Some(first) = tags.first().copied().map(pixels) else {
        return;
    };
    if let Some(record) = expected.part_record("primaryText")
        && let Some(rect) = record.rect()
    {
        check_ink_box(
            rec,
            view,
            reference,
            "primaryText.ink",
            text_region(&record.style, pixels(rect)),
            fill_at(first),
        );
    }
    if let Some(record) = expected.part_record("dismissIcon")
        && let Some(rect) = record.rect()
    {
        let region = glyph_region(&record.style, pixels(rect));
        check_hairline_color(
            rec,
            view,
            reference,
            "dismissIcon.color",
            region,
            fill_at(first),
            css_color(&record.style, "color"),
        );
        check_ink_box(
            rec,
            view,
            reference,
            "dismissIcon.ink",
            region,
            fill_at(first),
        );
    }
}

/// Checks a tag's media, or that it has none: the slot, the avatar in it,
/// the avatar's disc, initials and presence badge. `fill` is the colour
/// found in the tag, which the avatar is drawn on.
///
/// The avatar is Avatar's own, which its own cases check through; here it
/// is held to the size, shape and place the tag gives it. Its bottom-right
/// corner is under the badge's cut-out, so the disc's radii are read at the
/// other three.
fn check_media(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    fill: Rgba<u8>,
) {
    if expected.part_record("media").is_none() {
        if subject.part(part::MEDIA).is_some() {
            rec.fail("media", "no media", "some");
        }
        return;
    }
    let view = &subject.view;
    check_part_box(rec, subject, expected, "media", part::MEDIA, Fit::EXACT);
    check_part_box(rec, subject, expected, "avatar", AVATAR, Fit::EXACT);
    let badge = check_part_box(
        rec,
        subject,
        expected,
        "badge",
        avatar_part::BADGE,
        Fit::EXACT,
    );
    let Some((rect, record)) = check_part_box(
        rec,
        subject,
        expected,
        "initials",
        avatar_part::INITIALS,
        Fit::EXACT,
    ) else {
        return;
    };
    let disc = pixels(rect);
    let model = BoxModel::from_style(&record.style, disc, fill);
    let disc_fill = check_fill(rec, view, &model, "initials.backgroundColor");
    check_radii_on(
        rec,
        view,
        &model,
        "initials.",
        &[Corner::TopLeft, Corner::TopRight, Corner::BottomLeft],
    );
    // The initials: the disc's middle band, short of the badge.
    let half = (length(&record.style, "fontSize") / 2.).ceil() as i64 + 1;
    let middle = disc.y + disc.height / 2;
    let right = badge
        .as_ref()
        .map_or(disc.right() - 1, |(badge, _)| badge.x.floor() as i64 - 1);
    let region = PixelRect::new(
        disc.x + 1,
        (middle - half).max(disc.y),
        (right - disc.x - 1).max(1),
        (half * 2).min(disc.height),
    );
    check_ink_color(
        rec,
        view,
        "initials.color",
        region,
        disc_fill,
        css_color(&record.style, "color"),
        TEXT_COLOR_TOLERANCE,
    );
    check_ink_box(
        rec,
        view,
        reference,
        "initials.ink",
        region,
        // The disc's fill beside the initials: in high contrast its edge is
        // a white border, and a corner of it is grey.
        (disc.x + 1, middle),
    );
    // The badge: its colour where it is most covered, against the disc it
    // is drawn on, which is the page's colour in every theme.
    if let Some((rect, record)) = badge {
        let rect = pixels(rect);
        let ground = over(css_color(&record.style, "backgroundColor"), fill);
        rec.color(
            "badge.color",
            over(css_color(&record.style, "color"), ground),
            ink_peak(view, rect, ground),
            TEXT_COLOR_TOLERANCE,
        );
    }
}

/// One case of a group with overflow: the "+N" tag in the case's state,
/// which the pointer or the keyboard puts it in. Tab reaches the group's
/// first tag, and Left from there wraps round to its last tab stop, the
/// "+N" tag.
fn overflow_case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let state = case.state();
    let spec = suite::spec(theme, case).interaction(Interaction::Rest);
    let capture = worker.session(spec, page, case, |session| {
        let trigger = Target::element(part::OVERFLOW_TRIGGER);
        match state {
            State::Hover => session.hover(&trigger)?,
            State::Pressed => session.press(&trigger)?,
            State::Focus => {
                session.tab()?;
                session.key("left")?;
            }
            _ => {}
        }
        session.capture()
    });
    suite::checked(case, theme, capture, |rec, subject, expected, reference| {
        check_overflow(rec, subject, expected, reference, state)
    })
}

/// The ids the overflow specimen's tags are observed under, in order: the
/// names the reference measures each under.
const PEOPLE: [&str; 11] = [
    "person-0",
    "person-1",
    "person-2",
    "person-3",
    "person-4",
    "person-5",
    "person-6",
    "person-7",
    "person-8",
    "person-9",
    "person-10",
];

/// Checks a group with overflow: which tags it shows and where, the "+N"
/// tag after them, and the parts of its first tag.
///
/// Each tag is as wide as its label and second line, a fraction of a pixel
/// wider here than in the reference, and the fractions add up along the
/// row: so each tag, and the "+N" tag, is held to where the tag before it
/// ends here, plus the space the reference has between the two, as
/// [`check_group`] does. A tag the reference hides has no box in it, and is
/// neither drawn nor observed here.
fn check_overflow(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    state: State,
) {
    let view = &subject.view;
    rec.px("width", expected.size.0, subject.width);
    rec.px("height", expected.size.1, subject.height);

    let tenth = |length: f32| (length * 10.).round() / 10.;
    let mut before: Option<(f32, f32)> = None;
    let mut place =
        |rec: &mut Recorder, name: &str, rect: Rect, record: &fluent_snapshot::reference::Part| {
            if let Some((x, y)) = record.position {
                let wanted = match before {
                    Some((ours, theirs)) => ours + tenth(x - theirs),
                    None => x,
                };
                rec.px(&format!("{name}.x"), wanted, rect.x);
                rec.px(&format!("{name}.y"), y, rect.y);
                before = Some((rect.right(), x + record.size.0));
            }
            rec.px_text(&format!("{name}.width"), record.size.0, rect.width);
            rec.px(&format!("{name}.height"), record.size.1, rect.height);
        };
    for name in PEOPLE {
        let record = expected
            .part_record(name)
            .filter(|record| record.size.0 > 0.);
        match (record, subject.part(name)) {
            (None, None) => {}
            (None, Some(_)) => rec.fail(name, "hidden", "shown"),
            (Some(_), None) => rec.fail(name, "shown", "hidden"),
            (Some(record), Some(rect)) => place(rec, name, rect, &record),
        }
    }

    // The "+N" tag: one button, in the group's appearance, reading its count.
    let Some(record) = expected.part_record("trigger") else {
        rec.fail("trigger", "a part of the case", "not in the manifest");
        return;
    };
    let Some(rect) = subject.part(part::OVERFLOW_TRIGGER) else {
        rec.fail("trigger", "the +N tag", "none observed");
        return;
    };
    place(rec, "trigger", rect, &record);
    let rect = pixels(rect);
    let model = BoxModel::from_style(&record.style, rect, subject.ground);
    let fill = check_fill(rec, view, &model, "trigger.backgroundColor");
    check_strokes(rec, view, &model, fill, "trigger.");
    check_radii(rec, view, &model, "trigger.");
    check_outline(rec, view, &model, "trigger.", &Side::ALL, rect.width / 2);
    // The count is read inside the stroke and a little more: the reference
    // tag starts at a fraction of a pixel, so its stroke is drawn over two
    // columns, which in high contrast are the colour of the text.
    let label = PixelRect::new(rect.x + 4, rect.y + 4, rect.width - 8, rect.height - 8);
    check_ink_color(
        rec,
        view,
        "trigger.color",
        label,
        fill,
        css_color(&record.style, "color"),
        TEXT_COLOR_TOLERANCE,
    );
    check_ink_box(rec, view, reference, "trigger.ink", label, fill_at(rect));
    if state == State::Focus && model.outline.is_none() {
        rec.fail("trigger.outline", "a focus outline", "none in the manifest");
    }

    // The first tag's parts: the manifest measures the first of each in the
    // group, which here is the leftmost of each observed.
    let first = |id: &'static str| {
        subject
            .parts_named(id)
            .into_iter()
            .min_by(|a, b| a.x.total_cmp(&b.x))
    };
    // Each part: its name and id, how its place along y is decided, and
    // whether its text decides its width.
    let parts: [(&str, &'static str, Placing, bool); 5] = [
        ("primary", part::PRIMARY, Placing::Exact, true),
        ("media", part::MEDIA, Placing::Exact, false),
        ("avatar", AVATAR, Placing::Exact, false),
        ("primaryText", part::PRIMARY_TEXT, Placing::Centred, true),
        (
            "secondaryText",
            part::SECONDARY_TEXT,
            Placing::Centred,
            true,
        ),
    ];
    for (name, id, placing, by_text) in parts {
        let Some(record) = expected.part_record(name) else {
            rec.fail(name, "a part of the case", "not in the manifest");
            continue;
        };
        let Some(found) = first(id) else {
            rec.fail(name, "a part of the first tag", "none observed");
            continue;
        };
        if let Some((x, y)) = record.position {
            rec.px(&format!("{name}.x"), x, found.x);
            rec.px_placed(&format!("{name}.y"), y, found.y, placing);
        }
        if by_text {
            rec.px_text(&format!("{name}.width"), record.size.0, found.width);
        } else {
            rec.px(&format!("{name}.width"), record.size.0, found.width);
        }
        rec.px(&format!("{name}.height"), record.size.1, found.height);
        if name == "primary" {
            let model = BoxModel::from_style(&record.style, pixels(found), subject.ground);
            check_fill(rec, view, &model, "primary.backgroundColor");
        }
    }
}
