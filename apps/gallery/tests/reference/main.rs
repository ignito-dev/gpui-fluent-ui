//! The reference comparison suite.
//!
//! Every case of every page the gallery registers, in the light, dark and
//! high-contrast themes, is built by the same specimen builder the gallery
//! shows it with, captured headlessly in the state its case names, and
//! compared with the measured Fluent UI React v9 reference: the case's
//! record in `reference/manifest.json` or `reference/manifests/<id>.json`,
//! found by the case's name.
//!
//! # Adding a component
//!
//! A component is one file here, `<id>.rs`, and its id on one line of
//! `registry.rs`. The file has one function, `pub fn case`, which captures
//! and checks one case; `suite.rs` is what it is written with and `checks.rs`
//! what it checks with. `docs/adding-a-component.md` is the whole recipe.
//!
//! # What is compared, and how exactly
//!
//! - **Exactly, from the manifest**: the box's size; its fill; the colour and
//!   width of every stroke (borders, focus rings, an input's underline); its
//!   corner radii; its outline; its padding, margins and gaps, read from where
//!   the frame laid the parts out; the size and place of a part.
//! - **Within a stated tolerance, from the manifest**: the width of a box its
//!   text decides, a part centred on a half pixel, and the colour of text,
//!   read from its most covered pixel.
//! - **Within a stated tolerance, from the reference PNG**: where a text's or
//!   glyph's ink is, and a placeholder's colour. `reference/captures/` is not
//!   checked in, so these are skipped where it is absent.
//!
//! The tolerances are constants in `checks.rs`, each with its reason. Nothing
//! compares whole images: two text rasterizers never agree on a glyph's edge.
//!
//! # Reading a run
//!
//! A run writes `target/fluent-snapshot/report.md`, the summary and every
//! mismatch; `target/fluent-snapshot/reports/<id>.md`, one component's cases
//! in full; `report.json` beside each; and an image of each mismatching case
//! under `target/fluent-snapshot/mismatches/`. It passes when the mismatches
//! are exactly the ones listed in `tests/known-differences/`; see `known.rs`.
//!
//! This target is its own `main` (`harness = false`): the headless app has to
//! start on the process's main thread on macOS, and the standard test harness
//! runs every test on a thread it spawns. `fluent_snapshot::runner` runs the
//! cases instead, with the standard harness's filters and output. Each case
//! in each theme is one test, named `<theme>/<case>`:
//!
//! ```text
//! cargo test -p fluent-gallery --test reference                      # everything
//! cargo test -p fluent-gallery --test reference -- /button/          # a component
//! cargo test -p fluent-gallery --test reference -- light/button/     # in one theme
//! cargo test -p fluent-gallery --test reference -- --exact dark/input/outline/medium/value/focus
//! cargo test -p fluent-gallery --test reference -- --list
//! ```
//!
//! Off macOS the cases are spread over one thread per core, each with its own
//! headless app; `-- --test-threads=1` runs them all on the main thread, as
//! macOS always does. On Windows the cases are drawn off screen with GPUI's
//! Direct3D renderer, which needs a signed-in session: started over SSH they
//! are skipped with a message, and `docs/approved-images.md` says how to
//! start a run on the desktop.

mod checks;
mod fixture;
mod known;
mod report;
mod suite;

use std::collections::{BTreeMap, BTreeSet};
use std::process::ExitCode;

use fluent_gallery::case::Case;
use fluent_gallery::pages::{self, Page};
use fluent_snapshot::reference::{self, THEMES, theme_slug};
use fluent_snapshot::runner::{self, Test};
use gpui_fluent_ui::theme::FluentAppearance;

use known::Known;
use suite::{CheckCase, Worker};

/// Declares the module of every registered component and lists its `case`
/// function under its id.
macro_rules! components {
    ($($id:ident),* $(,)?) => {
        $(mod $id;)*

        /// Every component the suite checks: its id, and the function that
        /// captures and checks one of its cases.
        const COMPONENTS: &[(&str, CheckCase)] = &[$((stringify!($id), $id::case)),*];
    };
}

include!("registry.rs");

/// The function that checks the cases of the page `slug`.
fn check_of(slug: &str) -> Option<CheckCase> {
    COMPONENTS
        .iter()
        .find(|(id, _)| *id == slug)
        .map(|(_, check)| *check)
}

fn main() -> ExitCode {
    let known: &'static [Known] = match known::load() {
        Ok(known) => Box::leak(known.into_boxed_slice()),
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };

    let mut tests: Vec<Test<Worker>> = vec![
        Test::plain("known_differences_are_well_formed", move |_| {
            well_formed(known)
        }),
        Test::plain("known_differences_are_judged_exactly", |_| {
            known::self_check()
        }),
        Test::plain("every_page_is_a_registered_component", |_| registered()),
    ];
    tests.extend(fixture::tests());
    for theme in THEMES {
        for page in pages::ALL.iter().copied() {
            // A page with no module is reported once, by `registered`.
            let Some(check) = check_of(page.slug) else {
                continue;
            };
            for (index, case) in page.reference_cases().enumerate() {
                let name = format!("{}/{}", theme_slug(theme), case.name());
                tests.push(Test::offscreen(name, move |worker: &mut Worker| {
                    run_case(worker, check, page, index, &case, theme, known)
                }));
            }
        }
    }

    let summary = runner::run(tests, Worker::default);
    if let Some(path) = report::write(known) {
        println!("report: {}", path.display());
    }
    summary.exit_code()
}

/// Captures and checks one case in one theme, records it for the report, and
/// fails if what differs from the reference is not exactly what is listed.
fn run_case(
    worker: &mut Worker,
    check: CheckCase,
    page: &'static Page,
    index: usize,
    case: &Case,
    theme: FluentAppearance,
    known: &[Known],
) -> Result<(), String> {
    report::clear_image(theme, case.name());
    let result = check(worker, page, case, theme);
    if result.case != case.name().as_ref() {
        return Err(format!(
            "the `{}` module returned the result of `{}` for `{}`",
            page.slug,
            result.case,
            case.name()
        ));
    }
    let verdict = known::judge(theme_slug(theme), &result, known);
    report::record(theme, page.slug, index, result);
    verdict
}

/// Every page of the gallery is a component of the reference with a module
/// here, and every module has its page.
fn registered() -> Result<(), String> {
    let mut problems = Vec::new();
    for page in pages::ALL {
        if reference::component(page.slug).is_none() {
            problems.push(format!(
                "the page `{}` is not a component of reference/manifests/index.json",
                page.slug
            ));
        }
        if check_of(page.slug).is_none() {
            problems.push(format!(
                "the page `{0}` has no module: add apps/gallery/tests/reference/{0}.rs and the \
                 line `{0},` to apps/gallery/tests/reference/registry.rs",
                page.slug
            ));
        }
    }
    let mut seen = BTreeSet::new();
    for (id, _) in COMPONENTS {
        if !seen.insert(id) {
            problems.push(format!("`{id}` is registered twice in registry.rs"));
        }
        if pages::ALL.iter().all(|page| page.slug != *id) {
            problems.push(format!(
                "the module `{id}` has no page: add apps/gallery/src/pages/{id}.rs and register \
                 it in apps/gallery/src/pages/registry.rs"
            ));
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join("\n"))
    }
}

/// Every line of the lists names a theme, a case the gallery has, and a
/// property, in the file of the case's own component, and names them once
/// for an operating system: a difference seen on two of the three is two
/// lines, each with its `os=`, and a line with no `os=` stands for all of
/// them and so stands alone.
fn well_formed(known: &[Known]) -> Result<(), String> {
    let cases: BTreeSet<String> = pages::all_cases()
        .iter()
        .map(|case| case.name().to_string())
        .collect();
    let themes = THEMES.map(theme_slug);
    let mut seen: BTreeMap<_, Vec<Option<&str>>> = BTreeMap::new();
    for entry in known {
        let at = entry.place();
        if !themes.contains(&entry.theme.as_str()) {
            return Err(format!(
                "{at}: `{}` is not a theme ({})",
                entry.theme,
                themes.join(", ")
            ));
        }
        if !cases.contains(&entry.case) {
            return Err(format!(
                "{at}: `{}` is not a case of a registered page",
                entry.case
            ));
        }
        let component = entry.case.split('/').next().unwrap_or_default();
        if entry.file != format!("{component}.txt") {
            return Err(format!(
                "{at}: `{}` is a case of `{component}` and belongs in {}/{component}.txt",
                entry.case,
                known::DIRECTORY
            ));
        }
        let os = entry.os.as_deref();
        let listed = seen
            .entry((&entry.theme, &entry.case, &entry.property))
            .or_default();
        if listed.iter().any(|other| known::overlap(*other, os)) {
            return Err(format!(
                "{at}: `{} {} {}` is listed twice{}",
                entry.theme,
                entry.case,
                entry.property,
                os.map_or(String::new(), |os| format!(" for {os}"))
            ));
        }
        listed.push(os);
    }
    Ok(())
}
