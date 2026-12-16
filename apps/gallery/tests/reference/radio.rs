//! Radio cases: a radio alone, with one line of label or two, and a group:
//! of three in each layout, of two with a second line each, and required in
//! a field.

use std::rc::Rc;

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use fluent_snapshot::reference::{Part, Reference, Style};
use fluent_snapshot::{Capture, PixelRect, Rect, Side, View, ink_peak};
use gpui_fluent_ui::component::field;
use gpui_fluent_ui::component::radio::part;
use gpui_fluent_ui::theme::FluentAppearance;

use crate::checks::{
    BoxModel, CaseResult, Expected, Placing, Recorder, Subject, TEXT_COLOR_TOLERANCE, check_fill,
    check_ink_box, check_ink_color, check_outside, check_part_paint, check_part_text_color,
    check_radii, check_ring, css_color, has_border, ink_in, length, over, pixels, pseudo_rect,
};
use crate::suite::{self, Worker};
use crate::text::lead;

/// The radios of a group specimen: the ids the page gives them, which are
/// the reference's names for them as parts of the case.
const ITEMS: [&str; 3] = ["item1", "item2", "item3"];

/// The id of the `Label` a `Field` draws its label with. A field's own
/// `label` part has the name every radio's label has, so in a group inside a
/// field the field's label is found by this one.
const FIELD_LABEL: &str = "field-label";

/// One radio case: the specimen in the state its case names, checked whole.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    if case.name().starts_with("radio/group/") {
        // A group's radios each observe the same part ids, so its checks
        // need the capture to tell one radio's parts from another's.
        let capture = worker
            .capture(suite::spec(theme, case), page, case)
            .map(Rc::new);
        return suite::checked_in(case, theme, capture, check_group);
    }
    suite::control(worker, page, case, theme, check)
}

/// Where a radio and its parts were laid out, in the subject's coordinates.
struct Found {
    root: Rect,
    indicator: Rect,
    dot: Option<Rect>,
    label: Option<Rect>,
    subtext: Option<Rect>,
}

/// The reference's record of a radio's parts.
struct Wanted {
    indicator: Part,
    dot: Option<Part>,
    label: Option<Part>,
    subtext: Option<Part>,
    input: Option<Part>,
}

impl Wanted {
    fn of(expected: &Expected) -> Option<Self> {
        Some(Self {
            indicator: expected.part_record("indicator")?,
            dot: expected.part_record("dot"),
            label: expected.part_record("label"),
            subtext: expected.part_record("subtext"),
            input: expected.part_record("input"),
        })
    }

    /// The same parts placed from `origin`, a point of the case: the
    /// reference places a group's parts from the case's corner, which in a
    /// field is not the first radio's.
    fn placed_from(mut self, origin: (f32, f32)) -> Self {
        let parts = [
            Some(&mut self.indicator),
            self.dot.as_mut(),
            self.label.as_mut(),
            self.subtext.as_mut(),
            self.input.as_mut(),
        ];
        for part in parts.into_iter().flatten() {
            if let Some((x, y)) = &mut part.position {
                *x -= origin.0;
                *y -= origin.1;
            }
        }
        self
    }
}

/// Checks a radio alone against the reference's record of it.
fn check(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
) {
    let Some(wanted) = Wanted::of(expected) else {
        rec.fail("parts", "an indicator", "not in the manifest");
        return;
    };
    let Some(indicator) = subject.part(part::INDICATOR) else {
        rec.fail("parts", "an indicator", "not in the capture");
        return;
    };
    let found = Found {
        root: Rect::new(0., 0., subject.width, subject.height),
        indicator,
        dot: subject.part(part::DOT),
        label: subject.part(part::LABEL),
        subtext: subject.part(part::SUBTEXT),
    };

    // With a label its text decides the width; the bare radio's is lengths.
    match wanted.label {
        Some(_) => rec.px_text("width", expected.size.0, subject.width),
        None => rec.px("width", expected.size.0, subject.width),
    }
    rec.px("height", expected.size.1, subject.height);

    check_radio(rec, subject, &wanted, &found, reference, "");

    // Fluent draws the focus ring as the root's `::after`: a bordered box a
    // little outside the control.
    let ring = expected.after.as_ref().filter(|after| has_border(after));
    let root = subject.rect();
    match ring {
        Some(after) => check_ring(
            rec,
            &subject.view,
            after,
            pseudo_rect(after, root),
            subject.ground,
            "focusRing.",
        ),
        None => {
            let model = BoxModel::from_style(&expected.style, root, subject.ground);
            check_outside(rec, &subject.view, &model, "");
        }
    }
}

/// Checks a group: where its radios are, the first radio's parts, which are
/// the ones the reference measured, and the others against the reference
/// PNG. A required group's case is the field it is in, whose label and mark
/// are checked with it.
fn check_group(
    rec: &mut Recorder,
    capture: &Capture,
    expected: &Expected,
    reference: Option<&Reference>,
) -> Option<PixelRect> {
    let subject = Subject::whole(capture);
    let image = {
        let device = |logical: f32| (logical * capture.scale).round() as i64;
        PixelRect::new(
            device(capture.origin.0),
            device(capture.origin.1),
            device(capture.width),
            device(capture.height),
        )
    };

    // A column is as wide as its widest radio, which one label decides. A
    // row is as wide as its three radios together, each of which GPUI lays
    // out a part of a pixel wider than the reference, so a row's width is
    // checked through its radios: each one's own width, that they touch,
    // and that the group ends where the last one does.
    let name = expected.name();
    let row = name.contains("/horizontal");
    // The group of radios with a second line has two.
    let items = match name.contains("/group/subtext/") {
        true => &ITEMS[..2],
        false => &ITEMS[..],
    };
    if name.contains("/group/required/") {
        check_field_label(rec, capture, &subject, expected, reference);
    }
    if !row {
        rec.px_text("width", expected.size.0, subject.width);
    }
    rec.px("height", expected.size.1, subject.height);

    let Some(wanted) = Wanted::of(expected) else {
        rec.fail(
            "parts",
            "the first radio's indicator",
            "not in the manifest",
        );
        return Some(image);
    };
    let first = expected
        .part_record(ITEMS[0])
        .and_then(|record| record.position)
        .unwrap_or_default();
    let wanted = wanted.placed_from(first);

    let mut ended = 0.;
    for (index, id) in items.iter().copied().enumerate() {
        let (Some(record), Some(root)) = (expected.part_record(id), capture.element(id)) else {
            rec.fail(
                id,
                "a radio of the group",
                "not in the manifest or the capture",
            );
            continue;
        };
        let (Some((x, y)), Some(indicator)) =
            (record.position, capture.element_within(id, part::INDICATOR))
        else {
            rec.fail(id, "a place and an indicator", "none");
            continue;
        };
        // A radio follows the labels before it in a row.
        rec.px_placed(&format!("{id}.x"), x, root.x, Placing::ByText);
        rec.px(&format!("{id}.y"), y, root.y);
        rec.px_text(&format!("{id}.width"), record.size.0, root.width);
        rec.px(&format!("{id}.height"), record.size.1, root.height);
        // The radios touch: nothing is between one and the next.
        if index > 0 && row {
            rec.px(&format!("{id}.gap"), 0., root.x - ended);
        }
        ended = root.right();

        let found = Found {
            root,
            indicator,
            dot: capture.element_within(id, part::DOT),
            label: capture.element_within(id, part::LABEL),
            subtext: capture.element_within(id, part::SUBTEXT),
        };
        if index == 0 {
            // The group's own parts are the first radio's.
            check_radio(rec, &subject, &wanted, &found, reference, "");
            continue;
        }
        // The other radios are measured only as boxes. What they paint is
        // compared with the reference PNG: the dot or its absence inside the
        // circle's stroke, and the label's ink. A radio that follows a label
        // is a part of a pixel later here than in the reference, which its
        // own `x` above allows for, so its ink is compared from its own
        // corner in each image.
        let shift = x.round() as i64 - pixels(root).x;
        let canvas = (pixels(root).x + 1, pixels(root).y + 1);
        check_ink_from(
            rec,
            &subject,
            reference,
            &format!("{id}.dot.ink"),
            inside_stroke(found.indicator, found.dot.is_some()),
            canvas,
            shift,
        );
        if let Some(label) = found.label {
            check_ink_from(
                rec,
                &subject,
                reference,
                &format!("{id}.label.ink"),
                label_region(label, found.indicator),
                canvas,
                shift,
            );
        }
    }

    if row {
        rec.px("width.pastLastRadio", 0., subject.width - ended);
    }

    let model = BoxModel::from_style(&expected.style, subject.rect(), subject.ground);
    check_outside(rec, &subject.view, &model, "");
    Some(image)
}

/// The label and the required mark of the field a required group is in.
///
/// The label's box in the reference includes its padding; what is observed
/// here is the line of text inside it. The mark is an inline box on that
/// line, compared as the line it is set on, as `field.rs` compares it.
fn check_field_label(
    rec: &mut Recorder,
    capture: &Capture,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
) {
    let (Some(record), Some(label)) = (
        expected.part_record("fieldLabel"),
        capture.element(FIELD_LABEL),
    ) else {
        rec.fail(
            "fieldLabel",
            "the field's label",
            "not in the manifest or the capture",
        );
        return;
    };
    let style = &record.style;
    let top = length(style, "paddingTop");
    let line_height = length(style, "lineHeight");
    if let Some((x, y)) = record.position {
        rec.px("fieldLabel.x", x, label.x);
        rec.px("fieldLabel.y", y + top, label.y);
    }
    rec.px_text("fieldLabel.width", record.size.0, label.width);
    rec.px("fieldLabel.lineHeight", line_height, label.height);
    // The first radio starts under the label's padding and margin.
    if let Some(radio) = capture.element(ITEMS[0]) {
        rec.px(
            "fieldLabel.gap",
            length(style, "paddingBottom") + length(style, "marginBottom"),
            radio.y - label.bottom(),
        );
    }

    let line = pixels(label);
    let (Some(record), Some(mark)) = (
        expected.part_record("fieldRequired"),
        capture.element(field::part::REQUIRED),
    ) else {
        rec.fail(
            "fieldRequired",
            "the label's required mark",
            "not in the manifest or the capture",
        );
        return;
    };
    let mark_style = &record.style;
    let mark_line = length(mark_style, "lineHeight");
    if let Some((x, y)) = record.position {
        // Straight after the label's text: its place is the text's width.
        rec.px_placed("fieldRequired.x", x, mark.x, Placing::ByText);
        rec.px(
            "fieldRequired.y",
            y,
            mark.y + lead(mark_line, record.size.1) as f32,
        );
    }
    rec.px_text("fieldRequired.width", record.size.0, mark.width);
    rec.px("fieldRequired.lineHeight", mark_line, mark.height);

    let x = mark.x.round() as i64;
    let text = PixelRect::new(line.x, line.y, x - line.x, line.height);
    let marker = PixelRect::new(x, line.y, line.right() - x, line.height);
    check_ink_color(
        rec,
        &subject.view,
        "fieldLabel.color",
        text,
        subject.ground,
        css_color(style, "color"),
        TEXT_COLOR_TOLERANCE,
    );
    let corner = (line.x, line.y - top.round() as i64);
    check_ink_box(
        rec,
        &subject.view,
        reference,
        "fieldLabel.ink",
        text,
        corner,
    );
    // The glyph is one small `*` whose strokes are thinner than a pixel, so
    // it is held to the colour the reference painted it, read the same way
    // from the PNG; `label.rs` says why.
    match reference {
        Some(reference) => {
            let view = reference.view();
            match view.pixel(marker.x, marker.y) {
                Some(ground) => rec.png_hairline(
                    "fieldRequired.color",
                    over(css_color(mark_style, "color"), ground),
                    ground,
                    ink_peak(&view, marker, ground),
                    ink_peak(&subject.view, marker, subject.ground),
                ),
                None => rec.fail(
                    "fieldRequired.color",
                    "a fill to read the glyph against",
                    "nothing",
                ),
            }
        }
        None => rec.png_skipped("fieldRequired.color"),
    }
    check_ink_box(
        rec,
        &subject.view,
        reference,
        "fieldRequired.ink",
        marker,
        (marker.x, marker.y),
    );
}

/// Checks one radio's parts: the circle, the dot, the label with its second
/// line where it has one, and the hidden input's box. `prefix` goes before
/// every property reported.
fn check_radio(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    wanted: &Wanted,
    found: &Found,
    reference: Option<&Reference>,
    prefix: &str,
) {
    let root = found.root;
    let name = |property: &str| format!("{prefix}{property}");
    // Below a label the circle is centred on a width the label's text
    // decides; after one it is placed by its margin.
    let below = wanted
        .label
        .as_ref()
        .and_then(|label| label.position)
        .is_some_and(|(_, y)| y >= wanted.indicator.size.1);
    let across = if below {
        Placing::ByText
    } else {
        Placing::Exact
    };

    // The circle.
    let indicator = found.indicator;
    let Some((x, y)) = wanted.indicator.position else {
        rec.fail(&name("indicator"), "a place in the case", "none recorded");
        return;
    };
    rec.px_placed(&name("indicator.x"), x, indicator.x - root.x, across);
    rec.px(&name("indicator.y"), y, indicator.y - root.y);
    rec.px(
        &name("indicator.width"),
        wanted.indicator.size.0,
        indicator.width,
    );
    rec.px(
        &name("indicator.height"),
        wanted.indicator.size.1,
        indicator.height,
    );
    let fill = check_part_paint(
        rec,
        subject,
        &name("indicator"),
        &wanted.indicator.style,
        indicator,
        subject.ground,
        &Side::ALL,
    );

    // The dot. The reference records the pseudo-element's box before its
    // transform; what is painted is that box scaled about its centre.
    match (&wanted.dot, found.dot) {
        (Some(record), Some(dot)) => match (record.position, scale_of(&record.style)) {
            (Some((x, y)), Some((scale_x, scale_y))) => {
                let (width, height) = (record.size.0 * scale_x, record.size.1 * scale_y);
                let x = x + (record.size.0 - width) / 2.;
                let y = y + (record.size.1 - height) / 2.;
                rec.px_placed(&name("dot.x"), x, dot.x - root.x, across);
                rec.px(&name("dot.y"), y, dot.y - root.y);
                rec.px(&name("dot.width"), width, dot.width);
                rec.px(&name("dot.height"), height, dot.height);
                // The dot has no stroke to read. It is a 10px circle, and
                // along the edge of one that small GPUI leaves the pixel on
                // the tangent a few levels short of the fill, so the dot is
                // checked as what it is: its fill, its corners, and where its
                // ink is in the reference PNG.
                let model = BoxModel::from_style(&record.style, pixels(dot), fill);
                check_fill(rec, &subject.view, &model, &name("dot.backgroundColor"));
                check_radii(rec, &subject.view, &model, &name("dot."));
                check_ink_box(
                    rec,
                    &subject.view,
                    reference,
                    &name("dot.ink"),
                    inside_stroke(indicator, true),
                    (pixels(root).x + 1, pixels(root).y + 1),
                );
            }
            _ => rec.fail(&name("dot"), "a place and a scale", "none recorded"),
        },
        (Some(_), None) => rec.fail(&name("dot"), "a dot", "not in the capture"),
        (None, dot) => {
            // An unchecked radio draws nothing inside its circle's stroke.
            let ink = ink_peak(&subject.view, inside_stroke(indicator, false), fill).is_some();
            let drawn = dot.is_some() || ink;
            rec.text(&name("dot"), "none", if drawn { "a dot" } else { "none" });
        }
    }

    // The label. The reference's label box includes its padding; the part
    // observed here is the text's own box inside it: one line, or two where
    // the label has a second.
    match (&wanted.label, found.label) {
        (Some(record), Some(label)) => {
            let padding = |side: &str| length(&record.style, &format!("padding{side}"));
            let Some((x, y)) = record.position else {
                rec.fail(&name("label"), "a place in the case", "none recorded");
                return;
            };
            rec.px(&name("label.x"), x + padding("Left"), label.x - root.x);
            rec.px(&name("label.y"), y + padding("Top"), label.y - root.y);
            rec.px_text(
                &name("label.width"),
                record.size.0 - padding("Left") - padding("Right"),
                label.width,
            );
            let line_height = length(&record.style, "lineHeight");
            let lines = match wanted.subtext {
                Some(_) => record.size.1 - padding("Top") - padding("Bottom"),
                None => line_height,
            };
            rec.px(&name("label.height"), lines, label.height);
            rec.px(
                &name("label.paddingRight"),
                padding("Right"),
                root.right() - label.right(),
            );
            check_part_text_color(
                rec,
                subject,
                &name("label"),
                &record.style,
                label,
                subject.ground,
            );
            let canvas = (pixels(root).x + 1, pixels(root).y + 1);
            check_ink_box(
                rec,
                &subject.view,
                reference,
                &name("label.ink"),
                label_region(label, indicator),
                canvas,
            );
            check_subtext(rec, subject, wanted, found, reference, prefix);
        }
        (Some(_), None) => rec.fail(&name("label"), "a label", "not in the capture"),
        (None, Some(_)) => rec.fail(&name("label"), "no label", "a label"),
        (None, None) => {}
    }

    // The hidden input is the reference's hit target: the column the circle
    // is in, the full width below a label. Here the radio's root takes the
    // pointer, so the input's box is checked as the part of the root it
    // names: from the root's corner to the far side of the circle's margin.
    if let Some(input) = &wanted.input {
        let margin = |side: &str| length(&wanted.indicator.style, &format!("margin{side}"));
        if let Some((x, y)) = input.position {
            rec.px(&name("input.x"), x, 0.);
            rec.px(&name("input.y"), y, 0.);
        }
        if below {
            rec.px_text(&name("input.width"), input.size.0, root.width);
        } else {
            rec.px(
                &name("input.width"),
                input.size.0,
                indicator.right() + margin("Right") - root.x,
            );
        }
        // Beside its label the input is as tall as the radio, which a
        // second line makes taller than the circle and its margins.
        let bottom = match below {
            true => indicator.bottom() + margin("Bottom"),
            false => root.bottom(),
        };
        rec.px(&name("input.height"), input.size.1, bottom - root.y);
    }
}

/// The second line of a label, where the case has one.
///
/// Fluent's is an inline `Text` in the label, 12px on 16px, whose recorded
/// box is the font's own ascent and descent. It is compared as the line it is
/// set on, as `text.rs` compares an inline text: the element is one line
/// high, and the recorded box sits [`lead`] below its top.
fn check_subtext(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    wanted: &Wanted,
    found: &Found,
    reference: Option<&Reference>,
    prefix: &str,
) {
    let name = |property: &str| format!("{prefix}{property}");
    let root = found.root;
    let (record, subtext) = match (&wanted.subtext, found.subtext) {
        (Some(record), Some(subtext)) => (record, subtext),
        (Some(_), None) => {
            rec.fail(&name("subtext"), "a second line", "not in the capture");
            return;
        }
        (None, Some(_)) => {
            rec.fail(&name("subtext"), "no second line", "one");
            return;
        }
        (None, None) => return,
    };
    let style = &record.style;
    let line_height = length(style, "lineHeight");
    if let Some((x, y)) = record.position {
        // It starts where the label's first line does, or is centred under
        // it below the circle; either way its text's width places it.
        rec.px_placed(&name("subtext.x"), x, subtext.x - root.x, Placing::ByText);
        rec.px(
            &name("subtext.y"),
            y,
            subtext.y - root.y + lead(line_height, record.size.1) as f32,
        );
    }
    rec.px_text(&name("subtext.width"), record.size.0, subtext.width);
    rec.px(&name("subtext.lineHeight"), line_height, subtext.height);
    check_part_text_color(
        rec,
        subject,
        &name("subtext"),
        style,
        subtext,
        subject.ground,
    );
    check_ink_box(
        rec,
        &subject.view,
        reference,
        &name("subtext.ink"),
        pixels(subtext),
        (pixels(root).x + 1, pixels(root).y + 1),
    );
}

/// The region inside a circle's stroke that a dot is looked for in.
///
/// With a dot it is the dot's own box, three pixels in from the circle's:
/// the stroke's arc comes no nearer than that box's corners. Without one it
/// is a pixel smaller, well clear of the stroke wherever a part of a pixel
/// puts the circle in the reference.
fn inside_stroke(indicator: Rect, dot: bool) -> PixelRect {
    pixels(indicator).inset(if dot { 3 } else { 4 })
}

/// [`check_ink_box`] for a part of a radio that is `shift` pixels further
/// along in the reference PNG than here: each image's ink is read in the
/// region the radio has in that image, and compared from the radio's corner.
fn check_ink_from(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    reference: Option<&Reference>,
    property: &str,
    region: PixelRect,
    ground_at: (i64, i64),
    shift: i64,
) {
    let Some(reference) = reference else {
        rec.png_skipped(property);
        return;
    };
    let read = |view: &View<'_>, shift: i64| {
        let ground = view.pixel(ground_at.0 + shift, ground_at.1)?;
        let moved = PixelRect::new(region.x + shift, region.y, region.width, region.height);
        let ink = ink_in(view, moved, ground)?;
        Some(PixelRect::new(ink.x - shift, ink.y, ink.width, ink.height))
    };
    rec.ink(
        property,
        read(&reference.view(), shift),
        read(&subject.view, 0),
    );
}

/// The region a label's ink is looked for in: wide enough to hold the label
/// wherever either renderer put it, and clear of the circle beside it.
fn label_region(label: Rect, indicator: Rect) -> PixelRect {
    let clear = 3;
    let (label, circle) = (pixels(label), pixels(indicator));
    let mut left = label.x - clear;
    let right = label.right() + clear;
    if label.y < circle.bottom() {
        left = left.max(circle.right() + 1);
    }
    PixelRect::new(left, label.y, right - left, label.height)
}

/// The horizontal and vertical scale of a computed `transform`, which the
/// browser writes as `matrix(a, b, c, d, e, f)`: `a` and `d` for a transform
/// that only scales.
fn scale_of(style: &Style) -> Option<(f32, f32)> {
    let transform = style.get("transform")?;
    if transform == "none" {
        return Some((1., 1.));
    }
    let terms: Vec<f32> = transform
        .strip_prefix("matrix(")?
        .strip_suffix(')')?
        .split(',')
        .map(|term| term.trim().parse().ok())
        .collect::<Option<_>>()?;
    match terms[..] {
        [a, b, c, d, _, _] if b == 0. && c == 0. => Some((a, d)),
        _ => None,
    }
}
