//! The suite checking itself: what a Core component's module is written
//! with, exercised end to end on a fixture.
//!
//! The fixture is not a component and not a page. It is three `div`s laid
//! out from the reference's own record of one Switch case — the track where
//! `parts.indicator.box` says, in the colour its style says, and the thumb
//! where `parts.thumb.box` says — so the path a real component takes is
//! walked with real Core data before any Core component exists:
//!
//! - the case is found by name in `reference/manifests/switch.json`;
//! - a part's box is compared with `parts.<name>.box`, `x` and `y` included;
//! - a part's fill, strokes and corners are read from the capture;
//! - the pointer is put over one part, and only that part answers;
//! - a capture shared by several cases is made once.
//!
//! Each check is also shown to fail when it should: a helper that passes
//! everything would pass the faithful fixture too.

use std::cell::Cell;
use std::rc::Rc;

use fluent_snapshot::{Capture, Rect, Side, Spec, Target};
use gpui_fluent_ui::base::TestSupportExt as _;
use gpui_fluent_ui::theme::FluentAppearance;
use gpui_fluent_ui::{
    AnyElement, App, InteractiveElement as _, IntoElement as _, ParentElement as _, Rgba,
    Styled as _, Window, div, px,
};

use crate::checks::{
    CaseResult, Expected, Fit, Placing, Recorder, Subject, check_part_box, check_part_paint,
    css_color,
};
use crate::suite::{PADDING, Worker};
use fluent_snapshot::runner::Test;

/// The Core case the fixture is laid out from: a switch that is on, so its
/// track has a fill to read and its thumb is away from the track's corner.
const CASE: &str = "switch/checked/medium/no-label/hover";

/// The element ids the fixture observes its parts under, as a component's
/// `part` module would name them.
const INDICATOR: &str = "indicator";
const THUMB: &str = "thumb";

/// What the thumb turns when the pointer is over it: no colour of the theme.
const HOVERED: Rgba = Rgba {
    r: 1.,
    g: 0.,
    b: 1.,
    a: 1.,
};

/// How the fixture departs from the reference's record, to show a check
/// notices.
#[derive(Clone, Copy, PartialEq)]
enum Fault {
    None,
    /// The thumb is one pixel to the right of where the record has it.
    ThumbMoved,
    /// The track is painted in the thumb's colour.
    TrackMiscoloured,
}

pub fn tests() -> Vec<Test<Worker>> {
    vec![
        Test::offscreen("plumbing/a_core_case_is_checked_part_by_part", |worker| {
            parts(worker)
        }),
        Test::offscreen("plumbing/input_reaches_one_part", |worker| {
            part_input(worker)
        }),
        Test::offscreen("plumbing/a_shared_capture_is_made_once", |worker| {
            shared(worker)
        }),
        Test::plain(
            "plumbing/a_place_is_compared_as_exactly_as_it_can_be",
            |_| placing(),
        ),
    ]
}

fn expected() -> Result<Expected, String> {
    Expected::load(FluentAppearance::Light, CASE)
        .ok_or_else(|| format!("`{CASE}` is not in reference/manifests/switch.json"))
}

fn rgba(color: image::Rgba<u8>) -> Rgba {
    Rgba {
        r: color[0] as f32 / 255.,
        g: color[1] as f32 / 255.,
        b: color[2] as f32 / 255.,
        a: color[3] as f32 / 255.,
    }
}

/// The fixture: the case's box with its two parts where the record has them.
fn fixture(
    expected: &Expected,
    fault: Fault,
) -> Result<impl Fn(&mut Window, &mut App) -> AnyElement + 'static, String> {
    let part = |name: &str| {
        let part = expected
            .part_record(name)
            .ok_or_else(|| format!("`{CASE}` records no part `{name}`"))?;
        let rect = part
            .rect()
            .ok_or_else(|| format!("`{CASE}` records no position for `{name}`"))?;
        Ok::<_, String>((rect, part.style))
    };
    let (size, (track, track_style), (mut thumb, _)) =
        (expected.size, part(INDICATOR)?, part(THUMB)?);
    let thumb_fill = Rgba {
        r: 1.,
        g: 1.,
        b: 1.,
        a: 1.,
    };
    let track_fill = match fault {
        Fault::TrackMiscoloured => thumb_fill,
        _ => rgba(css_color(&track_style, "backgroundColor")),
    };
    if fault == Fault::ThumbMoved {
        thumb.x += 1.;
    }
    let place = |rect: Rect| {
        div()
            .absolute()
            .left(px(rect.x))
            .top(px(rect.y))
            .w(px(rect.width))
            .h(px(rect.height))
            .rounded_full()
    };
    Ok(move |_: &mut Window, _: &mut App| {
        div()
            .relative()
            .w(px(size.0))
            .h(px(size.1))
            .child(place(track).id(INDICATOR).test_support().bg(track_fill))
            .child(
                place(thumb)
                    .id(THUMB)
                    .test_support()
                    .bg(thumb_fill)
                    .hover(|style| style.bg(HOVERED)),
            )
            .into_any_element()
    })
}

/// The checks a component's module would make of the case.
fn check(capture: &Capture, expected: &Expected) -> CaseResult {
    let mut rec = Recorder::new(expected.name());
    let subject = Subject::whole(capture);
    rec.px("width", expected.size.0, subject.width);
    rec.px("height", expected.size.1, subject.height);
    if let Some((rect, part)) = check_part_box(
        &mut rec,
        &subject,
        expected,
        "indicator",
        INDICATOR,
        Fit::EXACT,
    ) {
        // The thumb is a pixel inside the track's right end, so that end's
        // strokes cannot be read apart from it.
        check_part_paint(
            &mut rec,
            &subject,
            "indicator",
            &part.style,
            rect,
            subject.ground,
            &[Side::Top, Side::Bottom, Side::Left],
        );
    }
    check_part_box(&mut rec, &subject, expected, "thumb", THUMB, Fit::EXACT);
    rec.finish()
}

fn capture(worker: &mut Worker, expected: &Expected, fault: Fault) -> Result<Capture, String> {
    let spec = Spec::new().theme(expected.theme()).padding(PADDING);
    worker
        .harness()?
        .capture(spec, fixture(expected, fault)?)
        .map_err(|error| format!("{error:#}"))
}

fn mismatching(result: &CaseResult) -> Vec<String> {
    result
        .mismatches()
        .map(|check| {
            format!(
                "{} (expected {}, found {})",
                check.property, check.expected, check.actual
            )
        })
        .collect()
}

fn parts(worker: &mut Worker) -> Result<(), String> {
    let expected = expected()?;
    // The record is the Core one: a part with a place, not only a size.
    let thumb = expected
        .part_record("thumb")
        .and_then(|part| part.rect())
        .ok_or("the thumb has no recorded box")?;
    if (thumb.x, thumb.y, thumb.width, thumb.height) != (29., 9., 18., 18.) {
        return Err(format!("the thumb is recorded at {thumb:?}"));
    }

    let faithful = check(&capture(worker, &expected, Fault::None)?, &expected);
    if !faithful.is_match() {
        return Err(format!(
            "a fixture laid out from the record does not match it: {:?}",
            mismatching(&faithful)
        ));
    }
    // Enough was checked to mean something: two parts' boxes, and the
    // track's fill, strokes and corners.
    if faithful.checks.len() < 14 {
        return Err(format!("only {} checks ran", faithful.checks.len()));
    }

    for (fault, property) in [
        (Fault::ThumbMoved, "thumb.x"),
        (Fault::TrackMiscoloured, "indicator.backgroundColor"),
    ] {
        let result = check(&capture(worker, &expected, fault)?, &expected);
        let found: Vec<&str> = result
            .mismatches()
            .map(|check| check.property.as_str())
            .collect();
        if found != [property] {
            return Err(format!(
                "a fixture wrong in `{property}` alone was found wrong in {:?}",
                mismatching(&result)
            ));
        }
    }
    Ok(())
}

fn part_input(worker: &mut Worker) -> Result<(), String> {
    let expected = expected()?;
    let spec = Spec::new().theme(expected.theme()).padding(PADDING);
    let hovered = image::Rgba([255, 0, 255, 255]);
    let (rest, over_track, over_thumb, pressed) = worker
        .harness()?
        .session(spec, fixture(&expected, Fault::None)?, |session| {
            let thumb = session
                .capture()?
                .element(THUMB)
                .ok_or_else(|| anyhow::anyhow!("the frame observed no thumb"))?;
            let at = (thumb.x + thumb.width / 2., thumb.y + thumb.height / 2.);
            let read = |session: &mut fluent_snapshot::Session<'_>| {
                anyhow::Ok(session.capture()?.pixel(at.0, at.1))
            };
            let rest = read(session)?;
            // The far end of the track from the thumb: over the specimen,
            // not over the part.
            session.hover(&Target::point(12., 18.))?;
            let over_track = read(session)?;
            session.hover(&Target::element(THUMB))?;
            let over_thumb = read(session)?;
            session.press(&Target::element(THUMB))?;
            let pressed = read(session)?;
            session.release()?;
            Ok((rest, over_track, over_thumb, pressed))
        })
        .map_err(|error| format!("{error:#}"))?;
    if rest == Some(hovered) || over_track == Some(hovered) {
        return Err(format!(
            "the thumb answered a pointer that was not over it: at rest {rest:?}, over the \
             track {over_track:?}"
        ));
    }
    if over_thumb != Some(hovered) || pressed != Some(hovered) {
        return Err(format!(
            "the thumb did not answer the pointer over it: hovered {over_thumb:?}, pressed \
             {pressed:?}"
        ));
    }
    Ok(())
}

/// Each way a part is placed passes what its cause explains and nothing
/// more, and says how far off a pass was.
fn placing() -> Result<(), String> {
    // (how it is placed, the reference, the capture, passes, has a note)
    let cases = [
        (Placing::Exact, 20., 20., true, false),
        (Placing::Exact, 20., 20.5, false, false),
        // A 20px icon in a 31px box is at 5.5 in CSS and on a pixel in GPUI.
        (Placing::Centred, 5.5, 5., true, true),
        (Placing::Centred, 5.5, 6., true, true),
        (Placing::Centred, 5.5, 4., false, false),
        // A 24.25px text centred in 280px is at 127.88; GPUI lays it out
        // 25px wide, at 127 or 128.
        (Placing::ByText, 127.88, 127., true, true),
        (Placing::ByText, 127.88, 128., true, true),
        (Placing::ByText, 127.88, 127.88, true, false),
        // The same text against the end of its box.
        (Placing::ByText, 235.75, 235., true, true),
        // A whole pixel is not the text's doing.
        (Placing::ByText, 235.75, 234.75, false, false),
        (Placing::ByText, 235.75, 236.75, false, false),
        (Placing::ByText, 20., 127., false, false),
    ];
    for (placing, expected, actual, passes, noted) in cases {
        let mut rec = Recorder::new("plumbing/placing");
        rec.px_placed("part.x", expected, actual, placing);
        let result = rec.finish();
        let check = &result.checks[0];
        if check.pass != passes || check.note.is_some() != noted {
            return Err(format!(
                "{placing:?}: {actual} against {expected} gave pass {} and note {:?}",
                check.pass, check.note
            ));
        }
    }
    Ok(())
}

fn shared(worker: &mut Worker) -> Result<(), String> {
    let expected = expected()?;
    let made = Rc::new(Cell::new(0));
    let ask = |worker: &mut Worker, theme: FluentAppearance| {
        let made = made.clone();
        let expected = &expected;
        worker.shared(theme, "plumbing/fixture", move |worker| {
            made.set(made.get() + 1);
            capture(worker, expected, Fault::None)
        })
    };
    let first = ask(worker, FluentAppearance::Light)?;
    let again = ask(worker, FluentAppearance::Light)?;
    if !Rc::ptr_eq(&first, &again) || made.get() != 1 {
        return Err(format!(
            "one theme's capture was made {} times for two cases",
            made.get()
        ));
    }
    ask(worker, FluentAppearance::Dark)?;
    if made.get() != 2 {
        return Err("another theme was given the first theme's capture".to_string());
    }
    Ok(())
}
