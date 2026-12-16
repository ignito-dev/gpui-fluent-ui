//! What a component's module is written with: the thread's worker, the
//! capture of a case's specimen, and the bookkeeping around its checks.
//!
//! A module is one function, registered in `registry.rs`:
//!
//! ```ignore
//! pub fn case(
//!     worker: &mut Worker,
//!     page: &'static Page,
//!     case: &Case,
//!     theme: FluentAppearance,
//! ) -> CaseResult
//! ```
//!
//! It captures the case however the case needs and returns what it found.
//! Most cases are one control in one state, and [`control`] is the whole
//! function. A case that needs more takes over the capture:
//!
//! - **Input on a part** (`spinbutton/…/increment-hover`), keyboard
//!   navigation (`…/active`), or a time (`spinner/…`): [`Worker::session`]
//!   opens the specimen and hands over a [`Session`], which aims the pointer
//!   and keys at a [`Target`](fluent_snapshot::Target) and moves the clock.
//!   [`checked`] then runs the checks on the capture.
//! - **Something the specimen opens** (`menu/…/surface/open`): the same, with
//!   [`Session::capture_of`] to crop to the surface instead of the trigger.
//! - **Several cases from one frame** (the parts of a dialog, the items of an
//!   open menu): [`Worker::shared`] keeps the capture, and each case checks
//!   its own part of it with [`Subject::element`] and [`checked_in`].
//!
//! # The same captures, for the approved images
//!
//! The approved-image target (`tests/approved/`) compares each platform with
//! its own approved pictures, and the picture of a case is the capture its
//! module makes here: the same specimen, the same input, the same crop.
//! [`picture`] runs a module's `case` function for that capture alone. A
//! module has nothing to do for it beyond what it does already, which is to
//! capture through its [`Worker`] and finish through [`checked`] or
//! [`checked_in`].

// A toolkit: each component's module uses the part of it its cases need, and
// a helper no registered component uses yet is not dead.
#![allow(dead_code)]

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::OnceLock;

use fluent_gallery::case::{Case, State};
use fluent_gallery::pages::Page;
use fluent_snapshot::reference::{self, Reference};
use fluent_snapshot::{Capture, Harness, Interaction, PixelRect, Session, Spec};
use gpui_fluent_ui::theme::FluentAppearance;
use image::RgbaImage;

use crate::checks::{CaseResult, Expected, Recorder, Subject};
use crate::report;

/// Captures and checks one case of one component in one theme.
pub type CheckCase = fn(&mut Worker, &'static Page, &Case, FluentAppearance) -> CaseResult;

/// The canvas kept around a specimen in its capture: enough for a focus ring
/// outside the box, the ground past it, and the pixel a shadow is looked for
/// in.
pub const PADDING: f32 = 8.;

/// How many shared captures a worker keeps. The cases of one capture run one
/// after another, so a few are enough; each is a window's worth of pixels.
const SHARED_CAPTURES: usize = 4;

/// What a thread running cases keeps between them.
#[derive(Default)]
pub struct Worker {
    /// The headless app, started when the first case needs it.
    harness: Option<Harness>,
    /// The latest captures several cases are parts of, newest last, each
    /// with the theme and scale it was made in.
    shared: Vec<(FluentAppearance, u32, String, Rc<Capture>)>,
}

impl Worker {
    /// The thread's headless app.
    pub fn harness(&mut self) -> Result<&mut Harness, String> {
        if self.harness.is_none() {
            self.harness = Some(
                Harness::new()
                    .map_err(|error| format!("the headless harness did not start: {error:#}"))?,
            );
        }
        Ok(self.harness.as_mut().expect("the harness was just started"))
    }

    /// Captures the case's specimen as `spec` says: one control, in the state
    /// the spec's interaction puts it in.
    pub fn capture(
        &mut self,
        spec: Spec,
        page: &'static Page,
        case: &Case,
    ) -> Result<Capture, String> {
        self.session(spec, page, case, |session| session.capture())
    }

    /// Opens the case's specimen as `spec` says and hands it to `run`, for a
    /// case that needs more input than one interaction, or more than one
    /// capture. See [`Harness::session`].
    pub fn session<R>(
        &mut self,
        spec: Spec,
        page: &'static Page,
        case: &Case,
        run: impl FnOnce(&mut Session<'_>) -> anyhow::Result<R>,
    ) -> Result<R, String> {
        let case = case.clone();
        // A picture is taken at the scale it was asked for at, whatever the
        // module's spec says: see `picture`.
        let spec = spec.scale(picture_scale().unwrap_or(spec.scale));
        self.harness()?
            .session_view(
                spec,
                move |window, cx| {
                    (page.specimen)(&case, window, cx)
                        .expect("the page builds a specimen for its case")
                },
                run,
            )
            .map_err(|error| format!("{error:#}"))
    }

    /// The capture several cases are parts of, made by `capture` the first
    /// time one of them asks for it.
    ///
    /// `key` names the capture among the component's: `dialog/modal`,
    /// `menu/basic`. The cases of one capture are next to each other in the
    /// case list, so each thread makes it once, or once more if another
    /// thread's cases came in between.
    pub fn shared(
        &mut self,
        theme: FluentAppearance,
        key: &str,
        capture: impl FnOnce(&mut Worker) -> Result<Capture, String>,
    ) -> Result<Rc<Capture>, String> {
        // The same key at another scale is another capture.
        let scale = picture_scale().unwrap_or(1.).to_bits();
        let found = self
            .shared
            .iter()
            .find(|(kept_theme, kept_scale, kept_key, _)| {
                *kept_theme == theme && *kept_scale == scale && kept_key == key
            });
        if let Some((_, _, _, kept)) = found {
            return Ok(kept.clone());
        }
        let made = Rc::new(capture(self)?);
        if self.shared.len() >= SHARED_CAPTURES {
            self.shared.remove(0);
        }
        self.shared
            .push((theme, scale, key.to_string(), made.clone()));
        Ok(made)
    }
}

/// Whether an image is wanted of every case, not only of a mismatching one:
/// `REFERENCE_IMAGES=all` in the environment. The images go where the
/// mismatch images do, `target/fluent-snapshot/mismatches/<theme>/`, and are
/// how to look at a case the checks have nothing against.
fn every_image() -> bool {
    static ALL: OnceLock<bool> = OnceLock::new();
    *ALL.get_or_init(|| std::env::var("REFERENCE_IMAGES").is_ok_and(|value| value == "all"))
}

/// The input that puts a whole specimen in a state. A disabled or read-only
/// control is built that way, and captured at rest.
pub fn interaction(state: State) -> Interaction {
    match state {
        State::Rest | State::Disabled | State::Readonly => Interaction::Rest,
        State::Hover => Interaction::Hover,
        State::Pressed => Interaction::Pressed,
        State::Focus => Interaction::FocusVisible,
    }
}

/// The spec every case starts from: its theme, the suite's padding, and the
/// interaction its [`Case::state`] calls for.
pub fn spec(theme: FluentAppearance, case: &Case) -> Spec {
    Spec::new()
        .theme(theme)
        .padding(PADDING)
        .interaction(interaction(case.state()))
}

/// The whole of a case that is one control in the state its [`Case::state`]
/// names: captures the specimen and runs `check` on it.
///
/// `check` gets the recorder, the captured control, the reference's record of
/// the case, and the reference PNG where `reference/captures/` has it.
pub fn control(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
    check: impl FnOnce(&mut Recorder, &Subject<'_>, &Expected, Option<&Reference>),
) -> CaseResult {
    let capture = worker.capture(spec(theme, case), page, case);
    checked(case, theme, capture, check)
}

/// Runs `check` on a capture whose specimen is the case, and finishes the
/// case: a failed capture or a case the manifest does not have is its one
/// mismatch, and a mismatching case gets its image for the report.
pub fn checked(
    case: &Case,
    theme: FluentAppearance,
    capture: Result<Capture, String>,
    check: impl FnOnce(&mut Recorder, &Subject<'_>, &Expected, Option<&Reference>),
) -> CaseResult {
    let name = case.name().as_ref();
    let capture = match capture {
        Ok(capture) => capture,
        Err(error) => return not_captured(name, error),
    };
    if taking_picture() {
        // The picture is the capture, and nothing is checked.
        take(match at_picture_scale(&capture) {
            Ok(()) => Taken::Picture(capture.image),
            Err(error) => Taken::Failed(error),
        });
        return Recorder::new(name).finish();
    }
    let mut rec = Recorder::new(name);
    let Some(expected) = Expected::load(theme, name) else {
        rec.fail("manifest", "a record of the case", "none");
        return rec.finish();
    };
    let reference = reference::load(theme, 1, name);
    check(
        &mut rec,
        &Subject::whole(&capture),
        &expected,
        reference.as_ref(),
    );
    if rec.has_mismatch() || every_image() {
        // Both crops keep the same canvas around the control, so the two
        // images line up. The capture has at least the suite's padding; a
        // reference crop with more is cut down to it.
        let pad = expected.case().pad().min(capture.origin.0.floor());
        let wanted = reference.as_ref().map(|reference| reference.specimen(pad));
        attach_image(&mut rec, theme, &capture.specimen(pad), wanted.as_ref());
    }
    rec.finish()
}

/// The whole of a desktop page's case that is one control in the state its
/// [`Case::state`] names: captures the specimen for its picture.
///
/// A desktop page has no reference to check a capture against, so nothing is
/// checked: the component's own UI tests assert its numbers, and the
/// approved-image suite, which is the only target that runs a desktop
/// module, compares the picture with the approved one.
pub fn desktop_control(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let capture = worker.capture(spec(theme, case), page, case);
    pictured(case, theme, capture)
}

/// Finishes a desktop page's case with a capture its module made itself,
/// through [`Worker::capture`] or [`Worker::session`]: the capture is the
/// case's picture. See [`desktop_control`].
pub fn pictured(
    case: &Case,
    theme: FluentAppearance,
    capture: Result<Capture, String>,
) -> CaseResult {
    if !taking_picture() {
        let name = case.name().as_ref();
        let mut rec = Recorder::new(name);
        rec.fail(
            "picture",
            "a run of the approved-image suite",
            "a desktop case has no reference to check; it is only pictured",
        );
        return rec.finish();
    }
    checked(case, theme, capture, |_, _, _, _| {})
}

/// Runs `check` on a case that is a part of a shared capture, and finishes
/// the case as [`checked`] does.
///
/// `check` returns the part's box in the capture's image, in device pixels,
/// which is what the mismatch image is cut from; `None` gives no image.
pub fn checked_in(
    case: &Case,
    theme: FluentAppearance,
    capture: Result<Rc<Capture>, String>,
    check: impl FnOnce(&mut Recorder, &Capture, &Expected, Option<&Reference>) -> Option<PixelRect>,
) -> CaseResult {
    let name = case.name().as_ref();
    let capture = match capture {
        Ok(capture) => capture,
        Err(error) => return not_captured(name, error),
    };
    if let Some(part) = picture_part() {
        if let Err(error) = at_picture_scale(&capture) {
            take(Taken::Failed(error));
            return Recorder::new(name).finish();
        }
        return part_picture(name, theme, &capture, part, check);
    }
    let mut rec = Recorder::new(name);
    let Some(expected) = Expected::load(theme, name) else {
        rec.fail("manifest", "a record of the case", "none");
        return rec.finish();
    };
    let reference = reference::load(theme, 1, name);
    let rect = check(&mut rec, &capture, &expected, reference.as_ref());
    if (rec.has_mismatch() || every_image())
        && let Some(rect) = rect
    {
        let actual = image::imageops::crop_imm(
            &capture.image,
            rect.x.max(0) as u32,
            rect.y.max(0) as u32,
            rect.width.max(1) as u32,
            rect.height.max(1) as u32,
        )
        .to_image();
        let wanted = reference.as_ref().map(|reference| reference.specimen(0.));
        attach_image(&mut rec, theme, &actual, wanted.as_ref());
    }
    rec.finish()
}

/// Writes a mismatching case's image — the capture beside the reference PNG,
/// where there is one — and attaches it to the case for the report.
pub fn attach_image(
    rec: &mut Recorder,
    theme: FluentAppearance,
    actual: &RgbaImage,
    expected: Option<&RgbaImage>,
) {
    if let Some(path) = report::write_image(theme, rec.case(), actual, expected) {
        rec.set_image(path);
    }
}

/// The result of a case there is no capture of: one mismatch saying why.
pub fn not_captured(name: &str, error: String) -> CaseResult {
    if taking_picture() {
        take(Taken::Failed(error.clone()));
    }
    let mut rec = Recorder::new(name);
    rec.fail("capture", "a capture", error);
    rec.finish()
}

/// The part of a shared capture a case is, as far as a picture of it knows.
#[derive(Clone, Copy)]
enum Part {
    /// Not known yet.
    Unknown,
    /// The box [`checked_in`]'s `check` returned for the case at 1x, in the
    /// capture's pixels; `None` where it returned none, and the picture is
    /// the whole capture.
    At1x(Option<PixelRect>),
}

/// What a `case` function left for [`picture`].
enum Taken {
    /// The picture.
    Picture(RgbaImage),
    /// The case is a part of a shared capture, at a scale other than 1, and
    /// which part is only known at 1x.
    PartUnknown,
    /// The case's part of the shared capture at 1x.
    Part(Option<PixelRect>),
    /// There is no capture, and why.
    Failed(String),
}

/// A picture being taken on this thread: see [`picture`].
struct Taking {
    scale: f32,
    part: Part,
    /// Whether only the case's part of a shared capture is wanted, not its
    /// picture.
    part_only: bool,
    taken: Option<Taken>,
}

thread_local! {
    /// The picture this thread is taking, while a `case` function runs for
    /// one. `None` in the reference suite, always.
    static TAKING: RefCell<Option<Taking>> = const { RefCell::new(None) };
}

fn taking_picture() -> bool {
    TAKING.with(|taking| taking.borrow().is_some())
}

/// The scale of the picture being taken, if one is.
fn picture_scale() -> Option<f32> {
    TAKING.with(|taking| taking.borrow().as_ref().map(|taking| taking.scale))
}

/// A capture that was made at the scale of the picture being taken, or why
/// it cannot be the picture.
fn at_picture_scale(capture: &Capture) -> Result<(), String> {
    match picture_scale() {
        Some(scale) if scale != capture.scale => Err(format!(
            "the capture was made at {}x and the picture was asked for at {scale}x: a module              captures through `Worker::capture`, `Worker::session` or `Worker::shared`, which              take the scale, and not through the harness itself",
            capture.scale
        )),
        _ => Ok(()),
    }
}

/// What is known of the part being pictured, if a picture is being taken.
fn picture_part() -> Option<(Part, bool, f32)> {
    TAKING.with(|taking| {
        taking
            .borrow()
            .as_ref()
            .map(|taking| (taking.part, taking.part_only, taking.scale))
    })
}

/// Leaves `taken` for [`picture`]. The first thing a `case` function leaves
/// is what counts.
fn take(taken: Taken) {
    TAKING.with(|taking| {
        if let Some(taking) = taking.borrow_mut().as_mut()
            && taking.taken.is_none()
        {
            taking.taken = Some(taken);
        }
    });
}

/// [`checked_in`] while a picture is being taken: the case's part of the
/// shared capture, and nothing checked beyond what finds the part.
fn part_picture(
    name: &str,
    theme: FluentAppearance,
    capture: &Capture,
    (part, part_only, scale): (Part, bool, f32),
    check: impl FnOnce(&mut Recorder, &Capture, &Expected, Option<&Reference>) -> Option<PixelRect>,
) -> CaseResult {
    let rect = match part {
        Part::At1x(rect) => rect,
        // The checks address the capture in logical pixels, which are its
        // own pixels at 1x and no other scale, so the part is found there.
        Part::Unknown if scale != 1. => {
            take(Taken::PartUnknown);
            return Recorder::new(name).finish();
        }
        Part::Unknown => {
            let Some(expected) = Expected::load(theme, name) else {
                take(Taken::Failed(format!(
                    "the reference has no record of `{name}`, so its part of the capture is not \
                     known"
                )));
                return Recorder::new(name).finish();
            };
            let reference = reference::load(theme, 1, name);
            check(
                &mut Recorder::new(name),
                capture,
                &expected,
                reference.as_ref(),
            )
        }
    };
    if part_only {
        take(Taken::Part(rect));
        return Recorder::new(name).finish();
    }
    let picture = match rect {
        // A case that is the whole frame, such as a dialog's backdrop.
        None => capture.image.clone(),
        Some(rect) => {
            let device = |logical: i64| (logical as f32 * scale).round().max(0.) as u32;
            let (x, y) = (
                device(rect.x).min(capture.image.width().saturating_sub(1)),
                device(rect.y).min(capture.image.height().saturating_sub(1)),
            );
            let width = device(rect.width).clamp(1, capture.image.width() - x);
            let height = device(rect.height).clamp(1, capture.image.height() - y);
            image::imageops::crop_imm(&capture.image, x, y, width, height).to_image()
        }
    };
    take(Taken::Picture(picture));
    Recorder::new(name).finish()
}

/// Runs a component's `case` function once, for what it leaves.
fn taken_by(
    worker: &mut Worker,
    check: CheckCase,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
    taking: Taking,
) -> Option<Taken> {
    /// Ends the picture when the `case` function returns or panics.
    struct Done;
    impl Drop for Done {
        fn drop(&mut self) {
            TAKING.with(|taking| taking.borrow_mut().take());
        }
    }

    TAKING.with(|slot| *slot.borrow_mut() = Some(taking));
    let done = Done;
    check(worker, page, case, theme);
    let taken = TAKING.with(|slot| {
        slot.borrow_mut()
            .as_mut()
            .and_then(|taking| taking.taken.take())
    });
    drop(done);
    taken
}

/// The picture of one case in one theme at one scale: the capture the
/// component's module makes for the reference comparison, with nothing
/// compared.
///
/// The module's `case` function runs as it always does. What it captures
/// through its [`Worker`] is captured at `scale`, and where it would check
/// the capture, with [`checked`] or [`checked_in`], the capture is kept
/// instead: the whole of it, or the case's part of a shared one. So a case
/// whose module takes over the capture (a part hovered, a menu opened, a
/// frame of an animation) has the same picture here as there, and a new
/// component needs nothing written for it.
///
/// A case that is a part of a shared capture is cut from it by the box its
/// module's `check` returns, which is found at 1x, where the checks are
/// written, and scaled.
pub fn picture(
    worker: &mut Worker,
    check: CheckCase,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
    scale: f32,
) -> Result<RgbaImage, String> {
    let mut run = |scale: f32, part: Part, part_only: bool| {
        let taking = Taking {
            scale,
            part,
            part_only,
            taken: None,
        };
        taken_by(worker, check, page, case, theme, taking)
    };
    let mut taken = run(scale, Part::Unknown, false);
    if matches!(taken, Some(Taken::PartUnknown)) {
        taken = match run(1., Part::Unknown, true) {
            Some(Taken::Part(rect)) => run(scale, Part::At1x(rect), false),
            other => other,
        };
    }
    match taken {
        Some(Taken::Picture(picture)) => Ok(picture),
        Some(Taken::Failed(error)) => Err(error),
        Some(Taken::PartUnknown | Taken::Part(_)) => Err(format!(
            "the `{}` module did not give the same capture twice for `{}`",
            page.slug,
            case.name()
        )),
        None => Err(format!(
            "the `{}` module captured nothing for `{}` that this can take a picture from: a \
             module finishes a case with `suite::checked` or `suite::checked_in`",
            page.slug,
            case.name()
        )),
    }
}
