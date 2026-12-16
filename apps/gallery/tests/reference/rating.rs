//! Rating and RatingDisplay cases.

use fluent_gallery::case::{Case, State};
use fluent_gallery::pages::Page;
use fluent_snapshot::reference::{Reference, Style};
use fluent_snapshot::{Capture, Interaction, PixelRect, Rect, Side, Target};
use gpui_fluent_ui::ElementId;
use gpui_fluent_ui::component::rating::part;
use gpui_fluent_ui::theme::FluentAppearance;

use crate::breadcrumb::check_outside_on;
use crate::checks::{
    BoxModel, CaseResult, Expected, Fit, Placing, Recorder, Subject, TEXT_COLOR_TOLERANCE,
    check_hairline_color, check_ink_box, check_ink_color, check_part_box, check_part_text_color,
    check_radii, check_strokes_at, css_color, over, pixels,
};
use crate::suite::{self, Worker};

/// How many stars a rating's row has, and a display's but the Max story's.
const STARS: usize = 5;

/// The most stars a display of any case has: the Max story's ten.
const MOST_STARS: usize = 10;

/// The star the reference's pointer is on: hovering it previews a rating
/// of four.
const POINTED: usize = 4;

/// One rating case. The pointer goes to the fourth star's whole-value
/// radio, which in half steps is its second half, as the reference sends
/// its pointer events to that radio; the keyboard reaches the rating by Tab.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let spec = suite::spec(theme, case).interaction(Interaction::Rest);
    let capture = worker.session(spec, page, case, |session| {
        let radio = Target::within(part::item(POINTED), part::FULL);
        match case.state() {
            State::Hover => session.hover(&radio)?,
            State::Pressed => session.press(&radio)?,
            State::Focus => session.tab()?,
            _ => {}
        }
        session.capture()
    });
    let kept = capture.as_ref().ok().cloned();
    let display = ["rating/display/", "rating/max/", "rating/shape/"]
        .iter()
        .any(|kind| case.name().starts_with(kind));
    // A compact display shows one star; the Max story's shows ten.
    let wanted_stars = if case.name().ends_with("/compact") {
        1
    } else if case.name().starts_with("rating/max/") {
        MOST_STARS
    } else {
        STARS
    };
    suite::checked(case, theme, capture, |rec, subject, expected, reference| {
        if let Some(capture) = &kept {
            if display {
                check_display(rec, subject, capture, expected, reference, wanted_stars);
            } else {
                check_input(rec, subject, capture, expected, reference);
            }
        }
    })
}

/// The box of the one element `id` inside the star for `item`.
fn within(capture: &Capture, item: usize, id: &'static str) -> Option<Rect> {
    capture.element_within(part::item(item), ElementId::from(id))
}

/// Checks a part found inside a star against `parts.<name>.box`, placed by
/// lengths alone; or that there is no such part when the reference has
/// none. Returns the part's box and style when both have it.
fn check_star_part(
    rec: &mut Recorder,
    expected: &Expected,
    name: &str,
    found: Option<Rect>,
) -> Option<(Rect, Style)> {
    match (expected.part_record(name), found) {
        (Some(record), Some(found)) => {
            if let Some((x, y)) = record.position {
                rec.px(&format!("{name}.x"), x, found.x);
                rec.px(&format!("{name}.y"), y, found.y);
            }
            rec.px(&format!("{name}.width"), record.size.0, found.width);
            rec.px(&format!("{name}.height"), record.size.1, found.height);
            Some((found, record.style))
        }
        (Some(_), None) => {
            rec.fail(name, "a part of the star", "none");
            None
        }
        (None, Some(found)) => {
            rec.fail(
                name,
                "no such part",
                format!("one at {}, {}", found.x, found.y),
            );
            None
        }
        (None, None) => None,
    }
}

/// What a star paints, read from the capture: its filled part's colour, the
/// colour of the icon under any part not filled, and where its ink is.
struct StarPaint<'a> {
    name: String,
    star: Rect,
    filled: Option<(Rect, Style)>,
    unfilled: Option<(Rect, Style)>,
    reference: Option<&'a Reference>,
}

impl StarPaint<'_> {
    fn check(&self, rec: &mut Recorder, subject: &Subject<'_>) {
        let whole = pixels(self.star);
        // The corner of a star's square is clear of the icon in both
        // images: Fluent's star and heart stay inside their 20px grid's
        // middle.
        let corner = (whole.x, whole.bottom() - 1);
        check_ink_box(
            rec,
            &subject.view,
            self.reference,
            &format!("{}.ink", self.name),
            whole,
            corner,
        );
        // A filled icon's colour is read from the middle of the star, the
        // whole pixels from 7 to 13 of its 20px grid across and from 8 to 12
        // down, which is solid in every icon here: inside the star's arms,
        // clear of the stroke high contrast puts around a display's unfilled
        // star and which shows past the fill's edge, and of the focus ring's
        // corners, which reach a pixel into the star they surround and two
        // into its neighbours.
        let grid = |length: i64, twentieths: i64| (length * twentieths + 19) / 20;
        let left = grid(whole.width, 7);
        let top = grid(whole.height, 8);
        let middle = PixelRect::new(
            whole.x + left,
            whole.y + top,
            whole.width * 13 / 20 - left,
            whole.height * 12 / 20 - top,
        );
        let mut filled_right = whole.x;
        if let Some((rect, style)) = &self.filled {
            filled_right = pixels(*rect).right();
            let region = PixelRect::new(
                middle.x,
                middle.y,
                filled_right.min(middle.right()) - middle.x,
                middle.height,
            );
            check_ink_color(
                rec,
                &subject.view,
                &format!("{}.filled.color", self.name),
                region,
                subject.ground,
                css_color(style, "color"),
                TEXT_COLOR_TOLERANCE,
            );
        }
        if let Some((_, style)) = &self.unfilled {
            // What is not covered by the fill: the second half of a half
            // star, or all of it. An outline's strokes are read two pixels
            // in from the star's box, clear of any focus ring; the star is
            // drawn more than two pixels in at every size but the smallest,
            // whose tips are a pixel and a half in.
            let inner = PixelRect::new(whole.x + 2, whole.y + 2, whole.width - 4, whole.height - 4);
            let from = filled_right.max(inner.x);
            let region = PixelRect::new(from, inner.y, inner.right() - from, inner.height);
            let ground_at = (region.x, region.bottom() - 1);
            let fill = css_color(style, "color");
            let stroke = css_color(style, "stroke");
            if over(fill, subject.ground) == subject.ground {
                // High contrast draws a display's unfilled star in the
                // canvas colour, so what shows is its stroke.
                if stroke[3] > 0 {
                    check_hairline_color(
                        rec,
                        &subject.view,
                        self.reference,
                        &format!("{}.unfilled.stroke", self.name),
                        region,
                        ground_at,
                        stroke,
                    );
                }
            } else if self.is_outline() {
                // The outline icon's strokes are thinner than a pixel at
                // the smaller sizes.
                check_hairline_color(
                    rec,
                    &subject.view,
                    self.reference,
                    &format!("{}.unfilled.color", self.name),
                    region,
                    ground_at,
                    fill,
                );
            } else {
                let from = filled_right.max(middle.x);
                check_ink_color(
                    rec,
                    &subject.view,
                    &format!("{}.unfilled.color", self.name),
                    PixelRect::new(from, middle.y, middle.right() - from, middle.height),
                    subject.ground,
                    fill,
                    TEXT_COLOR_TOLERANCE,
                );
            }
        }
    }

    /// Whether the unfilled icon is the outline, as an interactive rating's
    /// is: it is painted in the colour of the fill.
    fn is_outline(&self) -> bool {
        self.unfilled
            .as_ref()
            .is_some_and(|(_, style)| css_color(style, "stroke")[3] == 0 && !self.is_display())
    }

    fn is_display(&self) -> bool {
        self.name.starts_with("display")
    }
}

/// Checks an interactive rating: every star and the parts in it, the first
/// star's radios, the focus ring, and what each star paints.
fn check_input(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    capture: &Capture,
    expected: &Expected,
    reference: Option<&Reference>,
) {
    rec.px("width", expected.size.0, subject.width);
    rec.px("height", expected.size.1, subject.height);

    // The reference measures its first star and its radios as `item`,
    // `halfInput` and `fullInput`.
    check_star_part(rec, expected, "item", capture.element(part::item(1)));
    check_star_part(rec, expected, "halfInput", within(capture, 1, part::HALF));
    check_star_part(rec, expected, "fullInput", within(capture, 1, part::FULL));

    for star in 1..=STARS {
        let Some((rect, _)) = check_star_part(
            rec,
            expected,
            &format!("star{star}"),
            capture.element(part::item(star)),
        ) else {
            continue;
        };
        let filled = check_star_part(
            rec,
            expected,
            &format!("filled{star}"),
            within(capture, star, part::SELECTED),
        );
        let unfilled = check_star_part(
            rec,
            expected,
            &format!("unfilled{star}"),
            within(capture, star, part::UNSELECTED),
        );
        StarPaint {
            name: format!("star{star}"),
            star: rect,
            filled,
            unfilled,
            reference,
        }
        .check(rec, subject);
    }

    match (
        expected.part_record("focusRing"),
        capture.element(part::FOCUS_RING),
    ) {
        (Some(record), Some(found)) => {
            if let Some((x, y)) = record.position {
                rec.px("focusRing.x", x, found.x);
                rec.px("focusRing.y", y, found.y);
            }
            rec.px("focusRing.width", record.size.0, found.width);
            rec.px("focusRing.height", record.size.1, found.height);
            check_focus_ring(rec, subject, &record.style, pixels(found));
        }
        (Some(_), None) => rec.fail("focusRing", "a focus ring", "none"),
        (None, Some(_)) => rec.fail("focusRing", "no focus ring", "one"),
        (None, None) => {}
    }
}

/// Checks a display: how many stars it has (`wanted_stars`), its first and
/// third stars, the score and the count beside them, and what every star
/// paints.
fn check_display(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    capture: &Capture,
    expected: &Expected,
    reference: Option<&Reference>,
    wanted_stars: usize,
) {
    // As wide as its stars and two labels make it.
    rec.px_text("width", expected.size.0, subject.width);
    rec.px("height", expected.size.1, subject.height);

    check_star_part(rec, expected, "item", capture.element(part::item(1)));
    let third_fill = check_star_part(
        rec,
        expected,
        "thirdFill",
        within(capture, 3, part::SELECTED),
    );
    let third_outline = check_star_part(
        rec,
        expected,
        "thirdOutline",
        within(capture, 3, part::UNSELECTED),
    );

    // The labels follow the stars, which are placed by lengths; the count
    // follows the score's text.
    if let Some((rect, record)) =
        check_part_box(rec, subject, expected, "valueText", part::VALUE, Fit::TEXT)
    {
        check_part_text_color(
            rec,
            subject,
            "valueText",
            &record.style,
            rect,
            subject.ground,
        );
    }
    // The Max and Shape stories give no count, and the display shows none.
    if expected.part_record("countText").is_none() {
        if let Some(found) = capture.element(part::COUNT) {
            rec.fail(
                "countText",
                "no count",
                format!("one at {}, {}", found.x, found.y),
            );
        }
    } else if let Some((rect, record)) = check_part_box(
        rec,
        subject,
        expected,
        "countText",
        part::COUNT,
        Fit::TEXT.x(Placing::ByText),
    ) {
        check_part_text_color(
            rec,
            subject,
            "countText",
            &record.style,
            rect,
            subject.ground,
        );
    }

    // The reference records the third star's icons; every star of the row
    // is drawn the same way, so the others are read in the third's colours.
    // A row is as long as its display's maximum: five stars, ten in the Max
    // story's, one when compact.
    let colors = |id: &'static str, style: &Option<(Rect, Style)>| {
        style.as_ref().map(|(_, style)| (id, style.clone()))
    };
    let fill_style = colors(part::SELECTED, &third_fill);
    let outline_style = colors(part::UNSELECTED, &third_outline);
    let stars = (1..=MOST_STARS)
        .take_while(|&star| capture.element(part::item(star)).is_some())
        .count();
    rec.text("stars", wanted_stars.to_string(), stars.to_string());
    for star in 1..=stars {
        let Some(rect) = capture.element(part::item(star)) else {
            continue;
        };
        let part_of = |wanted: &Option<(&'static str, Style)>| {
            let (id, style) = wanted.as_ref()?;
            Some((within(capture, star, id)?, style.clone()))
        };
        StarPaint {
            name: format!("display{star}"),
            star: rect,
            filled: part_of(&fill_style),
            unfilled: part_of(&outline_style),
            reference,
        }
        .check(rec, subject);
    }
}

/// Checks a star's focus ring as the shared ring check does — its strokes,
/// its corners, and that nothing is painted past it — where the star inside
/// and the stars either side leave room to read it.
///
/// The ring is two pixels outside a star that reaches within two pixels of
/// its own box, so each side is read where the star is furthest in: a
/// quarter of the way along the top and the two sides, which is clear of the
/// star's upper arms, and the middle of the bottom, between its feet. Past
/// the ring, the stars either side begin at once, so only above and below it
/// is read for anything painted outside.
fn check_focus_ring(rec: &mut Recorder, subject: &Subject<'_>, pseudo: &Style, rect: PixelRect) {
    let mut style = pseudo.clone();
    for (recorded, mirrored) in [("TopLeft", "TopRight"), ("BottomLeft", "BottomRight")] {
        if !style.contains_key(&format!("border{mirrored}Radius"))
            && let Some(radius) = pseudo.get(&format!("border{recorded}Radius")).cloned()
        {
            style.insert(format!("border{mirrored}Radius"), radius);
        }
    }
    let model = BoxModel::from_style(&style, rect, subject.ground);
    let prefix = "focusRing.";
    for (side, along) in [
        (Side::Top, rect.width / 4),
        (Side::Right, rect.height / 4),
        (Side::Bottom, rect.width / 2),
        (Side::Left, rect.height / 4),
    ] {
        check_strokes_at(
            rec,
            &subject.view,
            &model,
            subject.ground,
            prefix,
            side,
            along,
        );
    }
    check_radii(rec, &subject.view, &model, prefix);
    check_outside_on(
        rec,
        &subject.view,
        &model,
        prefix,
        &[Side::Top, Side::Bottom],
    );
}
