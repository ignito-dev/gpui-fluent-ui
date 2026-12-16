//! Every hover case of every page the gallery registers looks the same
//! after a key press as before it, with the pointer still on it.
//!
//! GPUI lays an element's text out with the hover it remembered from the
//! pointer's last movement, and paints the element's own box with a fresh
//! hit test that a key press turns off. A control that styles its label or
//! glyph with GPUI's `.hover` and its fill with something else, or the other
//! way round, therefore draws half of its hover look once a key goes down,
//! and in High Contrast that can put the label in the fill's colour. The
//! components answer "is the pointer on it?" once, through the crate's
//! `pointer` module, and draw everything from that answer
//! (`docs/adding-a-component.md`, "Hover").
//!
//! This target holds every registered component to it, with no list of its
//! own: for each case in the hover state of each page that
//! `pages::pictured` gives, the case's specimen is hovered and captured, a
//! key with no binding is pressed, and it is captured again. The two
//! captures must be the same to the pixel. A specimen the size of one
//! control is hovered at its centre; a larger one, a menu or a table, at
//! three points along its longer side, so that more than its middle row is
//! hovered. Each part of the specimen a person operates (a button, a tab, a
//! row, a link: [`OPERATED`]) is hovered at its centre too, so a part a
//! case names, such as a spin button's step button or a tab's close
//! button, is hovered where its picture hovers it. A list the specimen has
//! open is drawn outside its box: its parts are hovered too, and each is
//! captured in its own box as well. A component added to the
//! gallery is covered as soon as it has a hover case.
//!
//! Nothing keeps the focus while the key goes down, so a key press changes
//! the window's input modality and nothing else: a specimen that focuses
//! something when it is built is blurred first, or the key would show that
//! element's focus ring, which is right.
//!
//! Each case runs in High Contrast, where a split is most visible, and in
//! the light theme. A case that differs leaves both captures under
//! `target/fluent-snapshot/hover-agreement/`.
//!
//! This target is its own `main` (`harness = false`): the headless app has
//! to start on the main thread on macOS, so it runs under
//! `fluent_snapshot::runner`.
//!
//! ```text
//! cargo test -p fluent-gallery --test hover_agreement
//! cargo test -p fluent-gallery --test hover_agreement -- /button/
//! ```

use std::cell::Cell;
use std::process::ExitCode;
use std::rc::Rc;

use fluent_gallery::case::{Case, State};
use fluent_gallery::pages::{self, Page};
use fluent_snapshot::runner::{self, Test};
use fluent_snapshot::{Capture, Harness, Interaction, Spec, Target};
use gpui_fluent_ui::theme::FluentAppearance;
use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{Bounds, ElementId, Pixels, Role, Window, px};

/// The themes each case is drawn in, with the name segment of its tests.
const THEMES: [(FluentAppearance, &str); 2] = [
    (FluentAppearance::HighContrast, "high-contrast"),
    (FluentAppearance::Light, "light"),
];

/// Canvas around a specimen, in logical pixels, as the reference suite
/// keeps: enough for a focus ring or a shadow.
const PADDING: f32 = 12.;

/// The logical size of the window a specimen is drawn in: room for the
/// largest, an open menu or a table, and their padding.
const VIEWPORT: (f32, f32) = (1280., 960.);

/// The largest a specimen is, in logical pixels on its longer side, for it
/// to be hovered only at its centre: one control.
const CONTROL: f32 = 120.;

/// The roles of the parts a person operates, each hovered at its centre.
const OPERATED: &[Role] = &[
    Role::Button,
    Role::CheckBox,
    Role::ComboBox,
    Role::EditableComboBox,
    Role::Link,
    Role::ListBoxOption,
    Role::ListItem,
    Role::MenuItem,
    Role::MenuItemCheckBox,
    Role::MenuItemRadio,
    Role::RadioButton,
    Role::Row,
    Role::SpinButton,
    Role::Switch,
    Role::Tab,
    Role::TreeItem,
];

/// The most parts of one specimen hovered besides its own points: a
/// toolbar's or a menu's first ones, and a few more spread over the rest.
const PARTS: usize = 8;

/// A key no component and no binding of the gallery handles, and that
/// types nothing: pressing it changes the window's input modality and
/// nothing else.
const UNBOUND_KEY: &str = "f19";

/// The thread's headless app, started when its first case needs it.
#[derive(Default)]
struct Worker {
    harness: Option<Harness>,
}

impl Worker {
    fn harness(&mut self) -> Result<&mut Harness, String> {
        if self.harness.is_none() {
            self.harness = Some(
                Harness::new()
                    .map_err(|error| format!("the headless harness did not start: {error:#}"))?,
            );
        }
        Ok(self.harness.as_mut().expect("the harness was just started"))
    }
}

fn main() -> ExitCode {
    let mut tests: Vec<Test<Worker>> =
        vec![Test::plain("the_gallery_has_hover_cases_to_check", |_| {
            let count = hover_cases().count();
            // Every control page publishes a hover state: far fewer than
            // this means the cases stopped being found, not that the
            // components stopped having them.
            if count >= 100 {
                Ok(())
            } else {
                Err(format!(
                    "found {count} hover cases across the gallery's pages: the sweep checks \
                     almost nothing"
                ))
            }
        })];
    for (theme, slug) in THEMES {
        for (page, case) in hover_cases() {
            let name = format!("{slug}/{}", case.name());
            tests.push(Test::offscreen(name, move |worker: &mut Worker| {
                agrees(worker, page, &case, theme, slug)
            }));
        }
    }
    runner::run(tests, Worker::default).exit_code()
}

/// Every case in the hover state of every pictured page, with its page.
fn hover_cases() -> impl Iterator<Item = (&'static Page, Case)> {
    pages::pictured().flat_map(|page| {
        (page.cases)()
            .into_iter()
            .filter(|case| case.state() == State::Hover)
            .map(move |case| (page, case))
    })
}

/// Hovers the case's specimen at each of its [`points`], and at each
/// captures it, presses [`UNBOUND_KEY`] and captures it again; fails unless
/// every pair of captures is the same.
fn agrees(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
    slug: &str,
) -> Result<(), String> {
    let spec = Spec::new()
        .theme(theme)
        .viewport(VIEWPORT.0, VIEWPORT.1)
        .padding(PADDING)
        .interaction(Interaction::Hover);
    let built = case.clone();
    let pairs = worker
        .harness()?
        .session_view(
            spec,
            move |window, cx| {
                (page.specimen)(&built, window, cx)
                    .unwrap_or_else(|| panic!("the page has no specimen for `{}`", built.name()))
            },
            |session| {
                let measured = Rc::new(Cell::new(None));
                let parts = Rc::new(Cell::new(Vec::new()));
                session.drive({
                    let measured = measured.clone();
                    let parts = parts.clone();
                    move |window, _, bounds| {
                        measured.set(Some(bounds.size));
                        parts.set(operated_parts(window, bounds));
                    }
                })?;
                let size = measured
                    .get()
                    .expect("the drive was given the specimen's bounds");
                let parts: Vec<Part> = parts.take();
                // A list the specimen has open closes when it is blurred, and
                // keeps its focus, which a key does not move.
                let list_open = parts.iter().any(|part| part.outside.is_some());
                let mut hovered: Vec<Part> = points(size.width.as_f32(), size.height.as_f32())
                    .into_iter()
                    .map(|at| Part { at, outside: None })
                    .collect();
                for part in parts {
                    if !hovered.iter().any(|seen| {
                        (seen.at.0 - part.at.0).abs() < 2. && (seen.at.1 - part.at.1).abs() < 2.
                    }) {
                        hovered.push(part);
                    }
                }
                let mut pairs = Vec::new();
                for Part {
                    at: (x, y),
                    outside,
                } in hovered
                {
                    session.hover(&Target::Point(x, y))?;
                    if !list_open {
                        session.drive(|window, cx, _| window.blur(cx))?;
                    }
                    // The specimen's box, and a part outside it, in a list it
                    // has open, in its own box.
                    let capture = |session: &mut fluent_snapshot::Session<'_>| {
                        let part = outside
                            .as_ref()
                            .map(|id| session.capture_of(&Target::element(id.clone())).ok());
                        Ok::<_, anyhow::Error>([Some(session.capture()?), part.flatten()])
                    };
                    let before = capture(session)?;
                    session.key(UNBOUND_KEY)?;
                    let after = capture(session)?;
                    for (before, after) in before.into_iter().zip(after) {
                        pairs.push(((x, y), before, after));
                    }
                }
                Ok(pairs)
            },
        )
        .map_err(|error| format!("{error:#}"))?;
    let failures: Vec<String> = pairs
        .iter()
        .filter_map(|((x, y), before, after)| {
            let (before, after) = match (before, after) {
                (None, None) => return None,
                (Some(before), Some(after)) => (before, after),
                (before, _) => {
                    let what = if before.is_some() { "closed" } else { "opened" };
                    return Some(format!(
                        "with the pointer at {x:.0},{y:.0}, a surface the specimen has open \
                         {what} when the key was pressed"
                    ));
                }
            };
            let count = differing_pixels(before, after);
            (count > 0).then(|| {
                let directory = fluent_snapshot::output_dir().join("hover-agreement");
                let stem = format!("{slug}-{}-{x:.0}-{y:.0}", case.name().replace('/', "-"));
                let saved = [("hovered", before), ("after-key", after)]
                    .into_iter()
                    .map(|(which, capture)| {
                        let path = directory.join(format!("{stem}-{which}.png"));
                        capture
                            .save(&path)
                            .map(|()| path.display().to_string())
                            .unwrap_or_else(|error| format!("(not saved: {error:#})"))
                    })
                    .collect::<Vec<_>>();
                format!(
                    "with the pointer at {x:.0},{y:.0}, {count} pixels changed: {}",
                    saved.join(", ")
                )
            })
        })
        .collect();
    if failures.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "a key pressed under the parked pointer changed the specimen: part of it answers \
             \"is the pointer on it?\" differently from the rest. Draw every part from one \
             `pointer::Hover` answer (docs/adding-a-component.md, \"Hover\").\n{}",
            failures.join("\n")
        ))
    }
}

/// Where the pointer is parked on a specimen `width` by `height` logical
/// pixels, from its top left: its centre, and for a specimen larger than a
/// control, a quarter and three quarters of the way along its longer side
/// too, so that a menu's or a table's rows other than the middle one, or a
/// toolbar's items other than the middle one, are hovered as well.
fn points(width: f32, height: f32) -> Vec<(f32, f32)> {
    let centre = (width / 2., height / 2.);
    if width.max(height) <= CONTROL {
        return vec![centre];
    }
    [0.25, 0.5, 0.75]
        .into_iter()
        .map(|along| {
            if height >= width {
                (centre.0, height * along)
            } else {
                (width * along, centre.1)
            }
        })
        .collect()
}

/// A point the pointer is parked on, from the specimen's top left, and for
/// a part outside the specimen's box, in a list it has open, the part's id,
/// which it is captured by.
struct Part {
    at: (f32, f32),
    outside: Option<ElementId>,
}

/// The centres of the parts of the specimen in `bounds` a person operates, in
/// its box or in a list it has open outside it: at most [`PARTS`], the first
/// ones and then evenly spread over the rest.
fn operated_parts(window: &Window, bounds: Bounds<Pixels>) -> Vec<Part> {
    let mut parts: Vec<Part> = window
        .elements()
        .into_iter()
        .filter(|element| element.role().is_some_and(|role| OPERATED.contains(&role)))
        .filter(|element| {
            let part = element.bounds();
            part.size.width > px(0.) && part.size.height > px(0.)
        })
        .map(|element| {
            let part = element.bounds();
            let centre = part.center() - bounds.origin;
            Part {
                at: (centre.x.as_f32(), centre.y.as_f32()),
                outside: (!bounds.contains(&part.center()))
                    .then(|| element.path().last().cloned())
                    .flatten(),
            }
        })
        .collect();
    if parts.len() <= PARTS {
        return parts;
    }
    let half = PARTS / 2;
    let step = (parts.len() - half) as f32 / (PARTS - half) as f32;
    let picked: Vec<usize> = (0..half)
        .chain((0..PARTS - half).map(|index| half + (index as f32 * step) as usize))
        .collect();
    let mut index = 0;
    parts.retain(|_| {
        index += 1;
        picked.contains(&(index - 1))
    });
    parts
}

/// How many pixels differ between two captures; every pixel when their
/// sizes differ.
fn differing_pixels(before: &Capture, after: &Capture) -> usize {
    if before.image.dimensions() != after.image.dimensions() {
        return (before.image.width() * before.image.height())
            .max(after.image.width() * after.image.height()) as usize;
    }
    before
        .image
        .pixels()
        .zip(after.image.pixels())
        .filter(|(a, b)| a != b)
        .count()
}
