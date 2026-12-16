//! TabList cases: one tab in each state, three-tab lists, and lists too
//! short for their tabs.
//!
//! An overflowing list is checked whole, as a three-tab list is: which tabs
//! are shown and where, and the "more" tab after them in the case's state,
//! the pointer and the keyboard put on it where it is. An open case is the
//! menu the "more" tab opens, checked as a surface with the tab outside it,
//! as Overflow's open cases are.

use std::rc::Rc;

use fluent_gallery::case::{Case, State};
use fluent_gallery::pages::Page;
use fluent_gallery::pages::tablist::{OVERFLOW_TABS, overflow_stage};
use fluent_snapshot::reference::{self, BoxShadow, Reference, Style};
use fluent_snapshot::{Capture, Interaction, PixelRect, Rect, Side, Target, View, ink_peak};
use gpui_fluent_ui::component::menu::part as menu_part;
use gpui_fluent_ui::component::tablist::{self, part};
use gpui_fluent_ui::theme::FluentAppearance;
use image::Rgba;

use crate::checks::{
    BoxModel, CaseResult, Expected, Fit, Recorder, Subject, TEXT_COLOR_TOLERANCE, check_fill,
    check_hairline_color, check_ink_box, check_ink_color, check_outside, check_part_box,
    check_part_paint, check_part_text_color, check_radii, check_strokes, check_strokes_on,
    css_color, ink_in, length, pixels,
};
use crate::suite::{self, Worker};
use crate::toolbar::check_outline;

/// The tabs of a list case, by the manifest's part name, which is also the
/// tab's value and so its element id.
const LIST_TABS: [&str; 3] = ["tab1", "tab2", "tab3"];

/// How far a length worked out from several of the manifest's boxes can be
/// from the true one: the manifest writes each box in hundredths of a pixel,
/// so the end of three tabs can be off by up to 0.015px.
const MANIFEST_ROUNDING: f32 = 0.015;

/// How far a pixel under the menu's shadow may be from the reference's: the
/// same Gaussians drawn two ways, as `overflow.rs` and `menu.rs` allow.
const SHADE_TOLERANCE: u8 = 6;

/// How far the reference's menu may be from the "more" tab's edge: Floating
/// UI rounds the surface's transform to a whole device pixel while the
/// button sits at a fraction of one (-0.03px and 0.08px in the reference's
/// open cases), and GPUI anchors the surface on the button's edge exactly.
const FLOATING_SLACK: f32 = 0.5;

/// The window past an open case's stage on each axis.
const WINDOW_ROOM: f32 = 80.;

/// How far the pointer is put from the "more" tab once its menu is open, so
/// the tab is captured at rest, as the reference's is: the stage's corner,
/// where nothing is.
const AWAY: (f32, f32) = (2., 2.);

/// What a single-tab case's name says about it.
#[derive(Clone, Copy)]
struct Shape {
    vertical: bool,
    label: bool,
    icon: bool,
}

impl Shape {
    fn of(name: &str) -> Self {
        Self {
            vertical: name.starts_with("tablist/vertical/"),
            label: name.contains("/label/") || name.contains("/icon-label/"),
            icon: name.contains("/icon-label/") || name.contains("/icon-only/"),
        }
    }

    /// The side of the tab its indicators lie along.
    fn bar_side(self) -> Side {
        if self.vertical {
            Side::Left
        } else {
            Side::Bottom
        }
    }
}

/// One tab list case.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let name = case.name().clone();
    let shape = Shape::of(&name);
    if name.contains("/overflow/") {
        return overflow_case(worker, page, case, theme, shape.vertical);
    }
    if name.ends_with("/list") {
        let capture = worker
            .capture(suite::spec(theme, case), page, case)
            .map(Rc::new);
        return suite::checked_in(case, theme, capture, |rec, capture, expected, reference| {
            check_list(rec, capture, expected, reference, shape.vertical)
        });
    }
    suite::control(
        worker,
        page,
        case,
        theme,
        |rec, subject, expected, reference| check_tab(rec, subject, expected, reference, shape),
    )
}

/// One overflowing list case: the list with its "more" tab in a state, or
/// the menu that tab opens.
fn overflow_case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
    vertical: bool,
) -> CaseResult {
    let more = Target::element(part::MORE);
    if case.name().ends_with("/open") {
        let pad = reference::case_pad(theme, case.name()).max(suite::PADDING);
        let (width, height) = overflow_stage(vertical);
        let capture = worker
            .session(
                suite::spec(theme, case)
                    .interaction(Interaction::Rest)
                    .padding(pad)
                    .viewport(width.as_f32() + WINDOW_ROOM, height.as_f32() + WINDOW_ROOM),
                page,
                case,
                |session| {
                    session.click(&more)?;
                    session.hover(&Target::point(AWAY.0, AWAY.1))?;
                    session.capture()
                },
            )
            .map(Rc::new);
        return suite::checked_in(case, theme, capture, check_open);
    }
    let state = case.state();
    let selected_end = case.name().ends_with("/selected-end");
    let capture = worker
        .session(
            suite::spec(theme, case).interaction(Interaction::Rest),
            page,
            case,
            |session| {
                match state {
                    State::Hover => session.hover(&more)?,
                    State::Pressed => session.press(&more)?,
                    State::Focus => {
                        // Tab enters the list on its selected tab, the first,
                        // and End goes to the last stop, the "more" tab.
                        session.tab()?;
                        session.key("end")?;
                    }
                    _ => {}
                }
                session.capture()
            },
        )
        .map(Rc::new);
    suite::checked_in(case, theme, capture, |rec, capture, expected, reference| {
        check_overflowing(rec, capture, expected, reference, vertical, selected_end)
    })
}

/// Checks an overflowing list against the reference's record of it: the
/// tabs it shows, the ones it hides, and the "more" tab after them. Returns
/// the list's box in the capture's image.
fn check_overflowing(
    rec: &mut Recorder,
    capture: &Capture,
    expected: &Expected,
    reference: Option<&Reference>,
    vertical: bool,
    selected_end: bool,
) -> Option<PixelRect> {
    let subject = Subject::whole(capture);
    let selected_value = if selected_end { "messages" } else { "today" };

    // The tabs the reference shows are where it shows them; the others it
    // records with no box, and they are drawn nowhere here.
    let mut shown = Vec::new();
    for (value, _) in OVERFLOW_TABS {
        let name = format!("tab-{value}");
        let hidden = expected
            .part_record(&name)
            .is_none_or(|record| record.size.0 == 0. || record.size.1 == 0.);
        if hidden {
            if subject.part(value).is_some() {
                rec.fail(&name, "hidden", "shown");
            }
        } else {
            shown.push((name, value));
        }
    }
    let selected = shown
        .iter()
        .position(|(_, value)| *value == selected_value)
        .unwrap_or(0);
    let tabs: Vec<(&str, &'static str)> = shown
        .iter()
        .map(|(name, value)| (name.as_str(), *value))
        .collect();
    // A focused "more" tab's outline lies outside it, over the end of the
    // tab before it, in Fluent's capture as in this one.
    let outlined = expected.part_record("more").is_some_and(|record| {
        record
            .style
            .get("outlineStyle")
            .is_some_and(|style| style != "none")
            && length(&record.style, "outlineWidth") > 0.
    });
    let (end, expected_end) = check_run(
        rec,
        capture,
        expected,
        reference,
        vertical,
        Run {
            tabs: &tabs,
            selected,
            covered_end: outlined,
        },
    );

    // The list is as long as it was made, and as deep as its tabs.
    if vertical {
        rec.px_text("width", expected.size.0, subject.width);
        rec.px("height", expected.size.1, subject.height);
    } else {
        rec.px("width", expected.size.0, subject.width);
        rec.px("height", expected.size.1, subject.height);
    }

    // The "more" tab, just after the last tab shown and centred across the
    // list.
    let Some(record) = expected.part_record("more") else {
        rec.fail("more", "a part of the case", "not in the manifest");
        return None;
    };
    let Some(found) = subject.part(part::MORE) else {
        rec.fail("more", "a \"more\" tab", "not in the capture");
        return None;
    };
    let (x, y) = record.position.unwrap_or_default();
    rec.px("more.width", record.size.0, found.width);
    rec.px("more.height", record.size.1, found.height);
    if vertical {
        rec.px_within(
            "more.gap",
            y - expected_end,
            found.y - end,
            MANIFEST_ROUNDING,
        );
        rec.px_within(
            "more.centring",
            x - (expected.size.0 - record.size.0) / 2.,
            found.x - (subject.width - found.width) / 2.,
            MANIFEST_ROUNDING,
        );
    } else {
        rec.px_within(
            "more.gap",
            x - expected_end,
            found.x - end,
            MANIFEST_ROUNDING,
        );
        rec.px("more.y", y, found.y);
    }

    let view = &subject.view;
    let model = BoxModel::from_style(&record.style, pixels(found), subject.ground);
    let fill = check_fill(rec, view, &model, "more.backgroundColor");
    check_strokes(rec, view, &model, fill, "more.");
    check_radii(rec, view, &model, "more.");
    match model.outline {
        Some(outline) => check_outline(rec, view, &model, outline, "more."),
        None if model.shadow => check_outside(rec, view, &model, "more."),
        None => {}
    }
    // The glyph, a hairline drawing in the label's colour, inside the focus
    // rings. It is read from the tab's corner in each image, as the labels
    // are, so it is compared with the reference's glyph and not with where
    // the labels before it left the tab.
    let Some(ours) = Subject::element(capture, part::MORE, subject.ground) else {
        rec.fail("more", "an observed \"more\" tab", "none");
        return None;
    };
    let theirs = reference.map(|reference| Reference {
        origin: (reference.origin.0 + x, reference.origin.1 + y),
        ..reference.clone()
    });
    let more = pixels(found);
    let region = PixelRect::new(4, 4, more.width - 8, more.height - 8);
    let ground_at = (region.x, region.y);
    check_hairline_color(
        rec,
        &ours.view,
        theirs.as_ref(),
        "more.color",
        region,
        ground_at,
        css_color(&record.style, "color"),
    );
    check_ink_box(
        rec,
        &ours.view,
        theirs.as_ref(),
        "more.glyph.ink",
        region,
        ground_at,
    );

    let scale = capture.scale;
    Some(PixelRect::new(
        (capture.origin.0 * scale).round() as i64,
        (capture.origin.1 * scale).round() as i64,
        (capture.width * scale).round() as i64,
        (capture.height * scale).round() as i64,
    ))
}

/// The element id of the menu item that stands for a hidden tab, for the
/// checks, which name parts by `&'static str`.
fn menu_item(value: &str) -> &'static str {
    Box::leak(tablist::part::menu_item(value).to_string().into_boxed_str())
}

/// Checks an open case: the menu's surface, an item for each hidden tab, and
/// the "more" tab above it. Returns the surface's box in the capture's
/// image, with the canvas the reference kept around it.
fn check_open(
    rec: &mut Recorder,
    capture: &Capture,
    expected: &Expected,
    reference: Option<&Reference>,
) -> Option<PixelRect> {
    let Some(subject) = Subject::element(capture, menu_part::SURFACE, capture.canvas) else {
        rec.fail("surface", "an open menu", "not in the capture");
        return None;
    };
    let surface = capture.element(menu_part::SURFACE)?;
    let view = &subject.view;
    rec.px("width", expected.size.0, subject.width);
    rec.px("height", expected.size.1, subject.height);

    let model = BoxModel::from_style(&expected.style, subject.rect(), subject.ground);
    let fill = check_fill(rec, view, &model, "backgroundColor");
    check_strokes(rec, view, &model, fill, "");
    check_radii(rec, view, &model, "");
    check_shade(rec, view, reference, subject.rect());

    // The list, and an item for each hidden tab and no other.
    check_part_box(rec, &subject, expected, "menu", menu_part::LIST, Fit::EXACT);
    for (value, _) in OVERFLOW_TABS {
        let name = format!("menu-{value}");
        let id = menu_item(value);
        if expected.part_record(&name).is_none() {
            if subject.part(id).is_some() {
                rec.fail(&name, "no item", "one in the menu");
            }
            continue;
        }
        let Some((item, _)) = check_part_box(rec, &subject, expected, &name, id, Fit::EXACT) else {
            continue;
        };
        // The item's glyph and label, read past its padding.
        let region = pixels(item).inset(4);
        let ground_at = (region.x, region.y);
        match reference {
            Some(reference) => {
                let peak = |view: &View<'_>| {
                    let ground = view.pixel(ground_at.0, ground_at.1)?;
                    ink_peak(view, region, ground)
                };
                rec.png_color(
                    &format!("{name}.color"),
                    peak(&reference.view()),
                    peak(view),
                    TEXT_COLOR_TOLERANCE,
                );
            }
            None => rec.png_skipped(&format!("{name}.color")),
        }
        check_ink_box(
            rec,
            view,
            reference,
            &format!("{name}.ink"),
            region,
            ground_at,
        );
    }

    // The "more" tab, which the record places from the surface's corner. It
    // is in reach of the surface's shadow, so its colours are read from the
    // PNG.
    match (expected.part_record("more"), capture.element(part::MORE)) {
        (Some(record), Some(more)) => {
            let more = Rect::new(
                more.x - surface.x,
                more.y - surface.y,
                more.width,
                more.height,
            );
            if let Some((x, y)) = record.position {
                rec.px_within("more.x", x, more.x, FLOATING_SLACK);
                rec.px("more.y", y, more.y);
            }
            rec.px("more.width", record.size.0, more.width);
            rec.px("more.height", record.size.1, more.height);
            check_shaded_more(rec, view, reference, more, &record.style);
        }
        (Some(_), None) => rec.fail("more", "a \"more\" tab", "not in the capture"),
        (None, _) => rec.fail("more", "a part of the case", "not in the manifest"),
    }

    let pad = expected.case().pad();
    let device = |logical: f32| (logical * capture.scale).round() as i64;
    Some(PixelRect::new(
        device(capture.origin.0 + surface.x - pad),
        device(capture.origin.1 + surface.y - pad),
        device(surface.width + 2. * pad),
        device(surface.height + 2. * pad),
    ))
}

/// Checks the "more" tab, which lies above the surface and in its shadow,
/// against the reference PNG: its fill beside the glyph and its strokes on
/// the three sides away from the surface, then its glyph, a hairline drawing
/// that no pixel of is covered whole.
fn check_shaded_more(
    rec: &mut Recorder,
    view: &View<'_>,
    reference: Option<&Reference>,
    more: Rect,
    style: &Style,
) {
    let rect = pixels(more);
    let middle = (rect.x + rect.width / 2, rect.y + rect.height / 2);
    let fill_at = (rect.x + 4, rect.y + 4);
    let points = [
        ("more.backgroundColor", fill_at),
        ("more.strokeLeft", (rect.x, middle.1)),
        ("more.strokeRight", (rect.right() - 1, middle.1)),
        ("more.strokeTop", (middle.0, rect.y)),
    ];
    match reference {
        Some(reference) => {
            let wanted = reference.view();
            for (property, (x, y)) in points {
                rec.png_color(
                    property,
                    wanted.pixel(x, y),
                    view.pixel(x, y),
                    SHADE_TOLERANCE,
                );
            }
        }
        None => {
            for (property, _) in points {
                rec.png_skipped(property);
            }
        }
    }
    check_hairline_color(
        rec,
        view,
        reference,
        "more.color",
        rect.inset(4),
        fill_at,
        css_color(style, "color"),
    );
}

/// The surface's shadow, against the reference PNG: below its bottom edge,
/// where the deeper of its two shadows falls, and beside its sides.
fn check_shade(
    rec: &mut Recorder,
    view: &View<'_>,
    reference: Option<&Reference>,
    rect: PixelRect,
) {
    let middle = (rect.x + rect.width / 2, rect.y + rect.height / 2);
    let points = [
        ("boxShadow.below", (middle.0, rect.bottom() + 4)),
        ("boxShadow.below-far", (middle.0, rect.bottom() + 12)),
        ("boxShadow.left", (rect.x - 2, middle.1)),
        ("boxShadow.right", (rect.right() + 1, middle.1)),
    ];
    let Some(reference) = reference else {
        for (property, _) in points {
            rec.png_skipped(property);
        }
        return;
    };
    let wanted = reference.view();
    for (property, (x, y)) in points {
        rec.png_color(
            property,
            wanted.pixel(x, y),
            view.pixel(x, y),
            SHADE_TOLERANCE,
        );
    }
}

/// Checks a tab alone against the reference's record of it.
fn check_tab(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    shape: Shape,
) {
    let style = &expected.style;
    let view = &subject.view;

    // A labelled tab is as wide as its label and padding.
    if shape.label {
        rec.px_text("width", expected.size.0, subject.width);
    } else {
        rec.px("width", expected.size.0, subject.width);
    }
    rec.px("height", expected.size.1, subject.height);

    // The indicators are painted just inside one side, which cannot then be
    // read for a stroke.
    let indicator = expected.part_record("indicator");
    let hover_indicator = expected.part_record("hoverIndicator");
    let bar_side = shape.bar_side();
    let sides: Vec<Side> = Side::ALL
        .into_iter()
        .filter(|side| (indicator.is_none() && hover_indicator.is_none()) || *side != bar_side)
        .collect();

    let fill = match focus_ring(style) {
        // Focused: the ring outside the tab, the shadow under it, and the
        // tab's own edge inside the ring.
        Some((ring, spread)) => {
            let rect = subject.rect();
            let rect = PixelRect::new(
                rect.x - spread,
                rect.y - spread,
                rect.width + 2 * spread,
                rect.height + 2 * spread,
            );
            let model = BoxModel::from_style(&ring, rect, subject.ground);
            let fill = check_fill(rec, view, &model, "backgroundColor");
            check_strokes_on(rec, view, &model, fill, "focusRing.", &sides);
            check_radii(rec, view, &model, "focusRing.");
            check_outside(rec, view, &model, "focusRing.");
            fill
        }
        None => {
            let model = BoxModel::from_style(style, subject.rect(), subject.ground);
            let fill = check_fill(rec, view, &model, "backgroundColor");
            check_strokes_on(rec, view, &model, fill, "", &sides);
            check_radii(rec, view, &model, "");
            check_outside(rec, view, &model, "");
            fill
        }
    };

    // A point that is the tab's fill in both images: just inside its
    // strokes, in the middle of its top side.
    let model = BoxModel::from_style(style, subject.rect(), subject.ground);
    let strokes_top: i64 = model.strokes[0].iter().map(|(width, _)| width).sum();
    let ground_at = (model.rect.width / 2, strokes_top);

    if shape.label
        && let Some((content, record)) =
            check_part_box(rec, subject, expected, "content", part::CONTENT, Fit::TEXT)
    {
        check_part_text_color(rec, subject, "content", &record.style, content, fill);
        check_ink_box(
            rec,
            view,
            reference,
            "content.ink",
            pixels(content),
            ground_at,
        );
    }

    if shape.icon
        && let Some((icon, record)) =
            check_part_box(rec, subject, expected, "icon", part::ICON, Fit::EXACT)
    {
        check_ink_color(
            rec,
            view,
            "icon.color",
            pixels(icon),
            fill,
            css_color(&record.style, "color"),
            TEXT_COLOR_TOLERANCE,
        );
        check_ink_box(rec, view, reference, "icon.ink", pixels(icon), ground_at);
    }

    // A horizontal indicator spans the label, so its width is the text's.
    let bar_fit = if shape.label && !shape.vertical {
        Fit::TEXT
    } else {
        Fit::EXACT
    };
    match &indicator {
        Some(_) => {
            if let Some((rect, record)) = check_part_box(
                rec,
                subject,
                expected,
                "indicator",
                part::INDICATOR,
                bar_fit,
            ) {
                check_part_paint(
                    rec,
                    subject,
                    "indicator",
                    &record.style,
                    rect,
                    fill,
                    bar_sides(rect, shape.vertical),
                );
            }
        }
        None => {
            let found = subject.part(part::INDICATOR).is_some();
            rec.text(
                "indicator",
                "absent",
                if found { "present" } else { "absent" },
            );
        }
    }
    if hover_indicator.is_some()
        && let Some((rect, record)) = check_part_box(
            rec,
            subject,
            expected,
            "hoverIndicator",
            part::HOVER_INDICATOR,
            bar_fit,
        )
        // Under a selected tab's indicator the hover indicator is hidden.
        && indicator.is_none()
    {
        check_part_paint(
            rec,
            subject,
            "hoverIndicator",
            &record.style,
            rect,
            fill,
            bar_sides(rect, shape.vertical),
        );
    }
}

/// Checks a list of three tabs, the second selected, against the
/// reference's record of it. Returns the list's box in the capture's image.
fn check_list(
    rec: &mut Recorder,
    capture: &Capture,
    expected: &Expected,
    reference: Option<&Reference>,
    vertical: bool,
) -> Option<PixelRect> {
    let subject = Subject::whole(capture);
    let tabs: Vec<(&str, &'static str)> = LIST_TABS.iter().map(|tab| (*tab, *tab)).collect();
    let (end, expected_end) = check_run(
        rec,
        capture,
        expected,
        reference,
        vertical,
        Run {
            tabs: &tabs,
            selected: 1,
            covered_end: false,
        },
    );

    // The list ends where its last tab does, and is as deep as its tabs.
    if vertical {
        rec.px_text("width", expected.size.0, subject.width);
        rec.px_within(
            "trailingSpace",
            expected.size.1 - expected_end,
            subject.height - end,
            MANIFEST_ROUNDING,
        );
    } else {
        rec.px_within(
            "trailingSpace",
            expected.size.0 - expected_end,
            subject.width - end,
            MANIFEST_ROUNDING,
        );
        rec.px("height", expected.size.1, subject.height);
    }

    // The other parts are the first tab's, which is at the list's corner.
    match Subject::element(capture, "tab1", subject.ground) {
        Some(first) => {
            check_part_box(rec, &first, expected, "content", part::CONTENT, Fit::TEXT);
        }
        None => rec.fail("tab1", "an observed tab", "none"),
    }

    let scale = capture.scale;
    Some(PixelRect::new(
        (capture.origin.0 * scale).round() as i64,
        (capture.origin.1 * scale).round() as i64,
        (capture.width * scale).round() as i64,
        (capture.height * scale).round() as i64,
    ))
}

/// A run of tabs along a list.
struct Run<'a> {
    /// Each tab's name in the manifest and element id, in order.
    tabs: &'a [(&'a str, &'static str)],
    /// The index of the selected tab.
    selected: usize,
    /// Whether something drawn just past the last tab covers its far side,
    /// which is then not read.
    covered_end: bool,
}

/// Checks a run of tabs along a list against the reference's records of
/// them, and returns where the last one ends in the capture and in the
/// reference.
///
/// Each tab is as wide as its label, or in a column as the widest label.
/// Along the list each one starts where the one before it ends, after the
/// gap between them: a run of labels is checked one label at a time, so the
/// text tolerance is not spent on the labels before it.
fn check_run(
    rec: &mut Recorder,
    capture: &Capture,
    expected: &Expected,
    reference: Option<&Reference>,
    vertical: bool,
    run: Run<'_>,
) -> (f32, f32) {
    let Run {
        tabs,
        selected,
        covered_end,
    } = run;
    let subject = Subject::whole(capture);
    let bar_side = if vertical { Side::Left } else { Side::Bottom };
    let end_side = if vertical { Side::Bottom } else { Side::Right };
    let last = tabs.len().saturating_sub(1);
    let (mut end, mut expected_end) = (0., 0.);
    for (index, (name, id)) in tabs.iter().copied().enumerate() {
        let Some(record) = expected.part_record(name) else {
            rec.fail(name, "a part of the case", "not in the manifest");
            continue;
        };
        let Some(found) = subject.part(id) else {
            rec.fail(name, "a tab of the list", "not in the capture");
            continue;
        };
        let (x, y) = record.position.unwrap_or_default();
        rec.px_text(&format!("{name}.width"), record.size.0, found.width);
        rec.px(&format!("{name}.height"), record.size.1, found.height);
        if vertical {
            rec.px(&format!("{name}.x"), x, found.x);
            rec.px_within(
                &format!("{name}.gap"),
                y - expected_end,
                found.y - end,
                MANIFEST_ROUNDING,
            );
            (end, expected_end) = (found.bottom(), y + record.size.1);
        } else {
            rec.px(&format!("{name}.y"), y, found.y);
            rec.px_within(
                &format!("{name}.gap"),
                x - expected_end,
                found.x - end,
                MANIFEST_ROUNDING,
            );
            (end, expected_end) = (found.right(), x + record.size.0);
        }

        // The selected tab has its indicator inside one side.
        let sides: Vec<Side> = Side::ALL
            .into_iter()
            .filter(|side| index != selected || *side != bar_side)
            .filter(|side| !(covered_end && index == last && *side == end_side))
            .collect();
        let fill = check_part_paint(
            rec,
            &subject,
            name,
            &record.style,
            found,
            subject.ground,
            &sides,
        );

        // Each label is read inside its own tab, from the tab's corner in
        // each image, so it is compared with the same label and not with
        // where the labels before it left it. The region is clear of the
        // tab's stroke, its indicator and a pill's rounded ends.
        let inset = (length(&record.style, "paddingLeft")
            + length(&record.style, "borderLeftWidth"))
        .round() as i64;
        let tab = pixels(found);
        let region = PixelRect::new(inset, 3, tab.width - 2 * inset, tab.height - 6);
        let ground_at = (tab.width / 2, 1);
        let Some(ours) = Subject::element(capture, id, subject.ground) else {
            rec.fail(name, "an observed tab", "none");
            continue;
        };
        let theirs = reference.map(|reference| {
            let device = |css: f32| (css * reference.scale).round() as i64;
            View::new(
                &reference.image,
                device(reference.origin.0 + x),
                device(reference.origin.1 + y),
            )
        });
        let ink = |view: &View<'_>| {
            let ground = view.pixel(ground_at.0, ground_at.1)?;
            Some((
                ink_peak(view, region, ground)?,
                ink_in(view, region, ground)?,
            ))
        };
        let found_ink = ink(&ours.view);
        match theirs {
            Some(theirs) => {
                let wanted_ink = ink(&theirs);
                // The manifest records the text colour of the first tab's
                // content only, so each tab's is read from the PNG.
                rec.png_color(
                    &format!("{name}.color"),
                    wanted_ink.map(|(peak, _)| peak),
                    found_ink.map(|(peak, _)| peak),
                    TEXT_COLOR_TOLERANCE,
                );
                rec.ink(
                    &format!("{name}.ink"),
                    wanted_ink.map(|(_, ink)| ink),
                    found_ink.map(|(_, ink)| ink),
                );
            }
            None => {
                rec.png_skipped(&format!("{name}.color"));
                rec.png_skipped(&format!("{name}.ink"));
            }
        }
        if index == 0
            && let Some((_, content)) = expected.part("content")
        {
            check_ink_color(
                rec,
                &ours.view,
                "content.color",
                region,
                fill,
                css_color(&content, "color"),
                TEXT_COLOR_TOLERANCE,
            );
        }
    }
    (end, expected_end)
}

/// The sides of an indicator bar whose strokes can be read.
///
/// A bar's ends are semicircles. Through an odd thickness the line read
/// crosses an end at its widest, where the arc tolerance holds; through an
/// even one there is no middle line, and the one read cuts the curve, which
/// leaves its end pixel partly covered in both renderers: the reference PNG
/// of `tablist/horizontal/transparent/small/label/selected/rest` has
/// rgb(75, 145, 205) at each end of its 2px indicator, between the brand
/// colour and the white canvas. So for an even thickness only the long sides
/// are read.
fn bar_sides(rect: Rect, vertical: bool) -> &'static [Side] {
    let thickness = if vertical { rect.width } else { rect.height };
    let even = (thickness.round() as i64) % 2 == 0;
    match (even, vertical) {
        (false, _) => &Side::ALL,
        (true, false) => &[Side::Top, Side::Bottom],
        (true, true) => &[Side::Left, Side::Right],
    }
}

/// A focused tab's ring as a box of its own: `None` unless the style has one.
///
/// Fluent draws the ring as an outer shadow with a spread and no blur, which
/// CSS paints as a band of that width just outside the border box, its
/// corners the border box's radii plus the spread. That is the border of a
/// box larger by the spread on every side, so the ring is checked as one,
/// with the tab's own edge as its inner strokes: the tab's border, and any
/// inset rings the tab draws inside it. The rest of the shadows are the
/// elevation under the ring.
///
/// Returns the ring box's style and the spread, in whole pixels.
fn focus_ring(style: &Style) -> Option<(Style, i64)> {
    let shadows = reference::parse_box_shadows(style.get("boxShadow")?)?;
    let ring = shadows.iter().find(|shadow| {
        !shadow.inset
            && shadow.blur == 0.
            && shadow.x == 0.
            && shadow.y == 0.
            && shadow.spread > 0.
            && shadow.color[3] > 0
    })?;
    let spread = ring.spread;
    let border = length(style, "borderTopWidth");
    let mut box_style = style.clone();
    for side in Side::ALL {
        let side = side.css();
        box_style.insert(format!("border{side}Width"), format!("{spread}px"));
        box_style.insert(format!("border{side}Style"), "solid".to_string());
        box_style.insert(format!("border{side}Color"), css(ring.color));
    }
    for corner in ["TopLeft", "TopRight", "BottomRight", "BottomLeft"] {
        let property = format!("border{corner}Radius");
        let radius = length(style, &property) + spread;
        box_style.insert(property, format!("{radius}px"));
    }
    let mut layers: Vec<String> = shadows
        .iter()
        .filter(|shadow| !shadow.inset && !std::ptr::eq(*shadow, ring))
        .map(shadow_css)
        .collect();
    if border > 0. {
        layers.push(format!(
            "{} 0px 0px 0px {border}px inset",
            style
                .get("borderTopColor")
                .cloned()
                .unwrap_or_else(|| "rgba(0, 0, 0, 0)".to_string())
        ));
    }
    layers.extend(shadows.iter().filter(|shadow| shadow.inset).map(|shadow| {
        shadow_css(&BoxShadow {
            spread: shadow.spread + border,
            ..*shadow
        })
    }));
    box_style.insert("boxShadow".to_string(), layers.join(", "));
    box_style.insert("outlineStyle".to_string(), "none".to_string());
    Some((box_style, spread.round() as i64))
}

/// A colour as `getComputedStyle` writes it.
fn css(color: Rgba<u8>) -> String {
    let [r, g, b, a] = color.0;
    format!("rgba({r}, {g}, {b}, {})", f32::from(a) / 255.)
}

/// A shadow layer as `getComputedStyle` writes it.
fn shadow_css(shadow: &BoxShadow) -> String {
    format!(
        "{} {}px {}px {}px {}px{}",
        css(shadow.color),
        shadow.x,
        shadow.y,
        shadow.blur,
        shadow.spread,
        if shadow.inset { " inset" } else { "" }
    )
}
