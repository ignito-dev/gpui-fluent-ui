//! The approved-image comparison: each platform against its own pictures.
//!
//! The reference suite (`tests/reference/`) compares every case with the
//! measured Fluent UI React reference, by geometry and colour, and never by
//! whole images, because two text rasterizers never agree on a glyph's edge.
//! That leaves one thing unwatched: how each platform itself draws. A change
//! to a glyph's rasterization, a stroke's antialiasing or a shadow passes the
//! reference suite as long as the sizes and colours hold.
//!
//! This target watches it. Every case of every registered page is pictured
//! off screen, in each theme, and compared **to the pixel** with the picture
//! that was approved for this platform, kept in the companion golden-atlas
//! bundle (defaulting to `tests/approved-images/<platform>/`, or wherever
//! `FLUENT_APPROVED_IMAGES_DIR` points). One rasterizer does agree with
//! itself, so nothing is tolerated: any pixel that differs fails the case.
//!
//! When the resolved approved-images directory is absent (and neither
//! `FLUENT_APPROVE=1` nor `FLUENT_REQUIRE_APPROVED_IMAGES=1` is set),
//! `every_page_has_a_module_to_capture_it` still runs while the pixel and
//! atlas-integrity tests are skipped with a single diagnostic explaining how
//! to provide the companion bundle. When the directory is present or
//! `FLUENT_REQUIRE_APPROVED_IMAGES=1` is set, full strict verification runs.
//!
//! The picture of a case is the capture its reference module makes
//! (`suite::picture`): the same specimen, the same input, the same crop. A
//! component registered with the gallery and the reference suite is
//! therefore covered here with nothing more written.
//!
//! Desktop and upstream pages have no Fluent UI React reference module.
//! When they declare their own cases, their pictures come
//! from a module of its own, `tests/desktop/<id>.rs`, registered in
//! `tests/desktop/registry.rs`, whose `case` function captures as a
//! reference module does and finishes through `suite::pictured` instead of
//! checking anything.
//!
//! ```text
//! FLUENT_APPROVED_IMAGES_DIR=/path/to/gpui-fluent-approved-images \
//!     cargo test -p fluent-gallery --test approved                  # compare everything
//! cargo test -p fluent-gallery --test approved -- /button/          # a component, every set
//! cargo test -p fluent-gallery --test approved -- light/button/     # in one set
//! cargo test -p fluent-gallery --test approved -- light-2x/         # one set
//! cargo test -p fluent-gallery --test approved -- --list
//!
//! FLUENT_APPROVE=1 cargo test -p fluent-gallery --test approved               # approve everything
//! FLUENT_APPROVE=1 cargo test -p fluent-gallery --test approved -- /button/   # approve a component
//! ```
//!
//! Each case in each set is one test, named `<set>/<case>`; a set is a theme
//! at 1x (`light`, `dark`, `high-contrast`) or the light theme at 2x
//! (`light-2x`).
//!
//! # Approving is a separate act
//!
//! A run compares, and writes nothing under `tests/approved-images/`. A case
//! that differs fails and leaves, under `target/fluent-snapshot/approved/`,
//! the new picture and a sheet of the new picture, the approved one and a
//! map of where they differ. A case with no approved picture fails too.
//!
//! Only a run with `FLUENT_APPROVE=1` in the environment replaces approved
//! pictures, with the pictures of the cases it was asked to run, and it says
//! what it replaced. `docs/approved-images.md` is the whole account.

// The reference suite's own modules: the picture of a case is what they
// capture. Each is used here for its capture and not for its checks, so most
// of what they define is not called from this target. They name each other
// from the crate's root, so they are brought back to it.
#[allow(dead_code)]
#[path = "../reference"]
mod shared {
    pub mod checks;
    pub mod known;
    pub mod report;
    pub mod suite;
}
#[allow(unused_imports)]
use shared::{checks, known, report, suite};

mod rows;
mod store;

use std::process::ExitCode;

use fluent_gallery::case::Case;
use fluent_gallery::pages::{self, Group, Page};
use fluent_snapshot::environment;
use fluent_snapshot::runner::{self, Test};

use store::{Set, Unfinished};
use suite::{CheckCase, Worker};

/// Declares the module of every registered component, from the reference
/// suite's directory, and lists its `case` function under its id.
macro_rules! components {
    ($($id:ident),* $(,)?) => {
        #[allow(dead_code)]
        #[path = "../reference"]
        mod modules {
            $(pub mod $id;)*
        }

        // A module may use another's helpers as `crate::<id>`.
        #[allow(unused_imports)]
        use modules::{$($id),*};

        /// Every component the reference suite checks: its id, and the
        /// function that captures one of its cases.
        const COMPONENTS: &[(&str, CheckCase)] = &[$((stringify!($id), modules::$id::case)),*];
    };
}

include!("../reference/registry.rs");

/// Declares the module of every desktop page's pictures, from
/// `tests/desktop/`, and lists its `case` function under its id.
macro_rules! desktop {
    ($($id:ident),* $(,)?) => {
        #[path = "../desktop"]
        mod desktop {
            $(pub mod $id;)*
        }

        /// Every desktop page this target pictures: its id, and the function
        /// that captures one of its cases.
        const DESKTOP: &[(&str, CheckCase)] = &[$((stringify!($id), desktop::$id::case)),*];
    };
}

include!("../desktop/registry.rs");

/// The function that captures the cases of `page`: its reference module's,
/// or its module in `tests/desktop/` for desktop and upstream pages.
fn capture_of(page: &Page) -> Option<CheckCase> {
    let modules = match page.group {
        Group::Desktop | Group::Upstream => DESKTOP,
        _ => COMPONENTS,
    };
    modules
        .iter()
        .find(|(id, _)| *id == page.slug)
        .map(|(_, capture)| *capture)
}

fn main() -> ExitCode {
    let capturing = store::capturing();
    let approving = match store::approving() {
        Ok(true) if capturing => {
            eprintln!(
                "{} and {} are both set: a capture dump and an approval are different runs",
                store::APPROVE,
                store::CAPTURE_OUT
            );
            return ExitCode::FAILURE;
        }
        Ok(approving) => approving,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    let required = match store::required() {
        Ok(required) => required,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    let skip_reason = (!approving && !capturing && !required && !store::is_present())
        .then(store::missing_directory_reason);
    let maybe_skip = |test: Test<Worker>| match &skip_reason {
        Some(reason) => test.skip(reason.clone()),
        None => test,
    };
    let platform = environment::platform();

    let mut tests: Vec<Test<Worker>> = Vec::new();
    if !approving {
        // What the approved sets are, on every platform, whichever one
        // this is. An approving run changes them, so it does not judge them;
        // a capture dump leaves the store to `verify-store` elsewhere.
        if !capturing {
            if !store::skip_store_whole() {
                tests.push(maybe_skip(Test::plain(
                    "approved_images_agree_with_their_indexes",
                    |_| store::whole(),
                )));
            }
            tests.push(maybe_skip(Test::plain(
                "every_platform_has_an_approved_image_of_every_case",
                |_| store::complete(),
            )));
        }
    }
    tests.push(Test::plain("every_page_has_a_module_to_capture_it", |_| {
        registered()
    }));
    for set in store::SETS {
        for page in pages::pictured() {
            // A page with no module is reported once, by the test above.
            let Some(capture) = capture_of(page) else {
                continue;
            };
            for (case, extra) in rows::cases(page, set) {
                let capture = extra.unwrap_or(capture);
                let name = format!("{}/{}", set.slug(), case.name());
                // Counted now, before the run: the store holds what belongs
                // to the page in this set until the last of these is gone.
                let unfinished = Unfinished::new(set, page.slug);
                tests.push(maybe_skip(Test::offscreen(
                    name,
                    move |worker: &mut Worker| {
                        run_case(worker, capture, page, &case, set, approving, unfinished)
                    },
                )));
            }
        }
    }

    if approving {
        println!("{}=1: approving for {platform}", store::APPROVE);
    } else if capturing {
        println!("capturing for {platform} into the dump");
    }
    let summary = runner::run(tests, Worker::default);

    // `--list` runs nothing, so it has nothing to approve or capture.
    let listing = std::env::args().any(|argument| argument == "--list");
    if approving && !listing {
        // Every case was pictured: nothing was left out, and none failed.
        let whole = summary.filtered_out == 0 && summary.failed == 0 && summary.ignored == 0;
        match store::approve(whole) {
            Ok(approved) => println!("{approved}\n"),
            Err(error) => {
                eprintln!("{error}\n");
                return ExitCode::FAILURE;
            }
        }
    } else if capturing {
        if !listing {
            match store::finish_capture(summary.filtered_out, summary.failed, summary.ignored) {
                Ok(line) => println!("{line}\n"),
                Err(error) => {
                    eprintln!("{error}\n");
                    return ExitCode::FAILURE;
                }
            }
        }
    } else if summary.failed > 0 {
        if let Some(note) = store::another_machine() {
            println!("{note}\n");
        }
        println!(
            "to approve every image that differs, after looking at them under {}:\n  {}\n",
            store::shown(
                &fluent_snapshot::output_dir()
                    .join("approved")
                    .join(platform)
            ),
            store::approve_command("")
        );
    }
    summary.exit_code()
}

/// Pictures one case in one set, and compares the picture with the approved
/// one or, in a run that was asked to approve, keeps it to be approved.
///
/// `unfinished` is the case's place among those of its page in the set that
/// are still to come: the store lets go of what it holds for them when the
/// last has finished.
fn run_case(
    worker: &mut Worker,
    capture: CheckCase,
    page: &'static Page,
    case: &Case,
    set: Set,
    approving: bool,
    unfinished: Unfinished,
) -> Result<(), String> {
    let outcome = suite::picture(worker, capture, page, case, set.theme, set.scale as f32)
        .and_then(|picture| {
            if store::capturing() {
                store::keep(&unfinished, case.name(), picture);
                Ok(())
            } else if approving {
                store::offer(&unfinished, case.name(), picture);
                Ok(())
            } else {
                store::check(&unfinished, case.name(), &picture)
            }
        });
    if let Err(error) = &outcome
        && store::capturing()
    {
        store::capture_failed(&unfinished, case.name(), error);
    }
    unfinished.finished();
    outcome
}

/// Every page of the gallery with cases has a module that pictures them: a
/// component page its module of the reference suite, a desktop page its
/// or upstream page its module in `tests/desktop/`.
fn registered() -> Result<(), String> {
    let mut missing: Vec<String> = pages::pictured()
        .filter(|page| capture_of(page).is_none())
        .map(|page| {
            let directory = match page.group {
                Group::Desktop | Group::Upstream => "desktop",
                _ => "reference",
            };
            format!(
                "the page `{0}` has no module: add apps/gallery/tests/{1}/{0}.rs and the \
                 line `{0},` to apps/gallery/tests/{1}/registry.rs",
                page.slug, directory
            )
        })
        .collect();
    for (id, _) in DESKTOP {
        if !pages::pictured()
            .any(|page| page.slug == *id && matches!(page.group, Group::Desktop | Group::Upstream))
        {
            missing.push(format!(
                "apps/gallery/tests/desktop/{id}.rs pictures no desktop or upstream page with cases"
            ));
        }
    }
    if missing.is_empty() {
        Ok(())
    } else {
        Err(missing.join("\n"))
    }
}
