//! Run `fluent-gallery` to browse components, switch themes and try live examples.
//! Use `--case <name>` to capture an isolated specimen. See [`cli::USAGE`].
//!
//! Keep specimen builders in [`pages`] so the gallery, isolated window and
//! reference tests render the same controls.

pub mod brand;
pub mod case;
pub mod cli;
pub mod examples;
pub mod isolated;
pub mod layout;
pub mod material;
pub mod pages;
pub mod shell;
pub mod specimen;

use std::process::ExitCode;

use gpui_fluent_ui::base::input::CursorBlink;
use gpui_fluent_ui::component::TitleBar;
use gpui_fluent_ui::theme::{FluentAppearance, FluentTheme};
use gpui_fluent_ui::{App, AppContext as _, Bounds, WindowBounds, WindowOptions};

use crate::brand::Brand;
use crate::case::{Case, Support};
use crate::cli::Command;
use crate::isolated::Isolated;
use crate::pages::Page;
use crate::shell::Gallery;

pub use crate::layout::{DEFAULT_WINDOW_SIZE, MIN_WINDOW_SIZE};

/// What the window shows.
enum Surface {
    Gallery(&'static Page),
    Case(&'static Page, Case),
}

/// Runs the gallery with the process's command line: the whole of the
/// `fluent-gallery` binary.
pub fn run() -> ExitCode {
    let args = match cli::parse(std::env::args().skip(1)) {
        Ok(args) => args,
        Err(message) => return refuse(&message),
    };

    let surface = match args.command {
        Command::Help => {
            println!("{}", cli::USAGE);
            return ExitCode::SUCCESS;
        }
        Command::ListCases { all } => {
            list_cases(all);
            return ExitCode::SUCCESS;
        }
        Command::Gallery { page: None } => Surface::Gallery(pages::home()),
        Command::Gallery { page: Some(slug) } => match pages::page(&slug) {
            Some(page) => Surface::Gallery(page),
            None => {
                let known: Vec<&str> = pages::destinations().map(|page| page.slug).collect();
                return refuse(&format!(
                    "unknown page `{slug}`: expected one of {}",
                    known.join(", ")
                ));
            }
        },
        Command::Case(name) => match pages::find_case(&name) {
            Some((page, case)) => match case.support() {
                Support::Supported => Surface::Case(page, case),
                Support::Unsupported(reason) => {
                    return refuse(&format!("`{name}` cannot be rendered alone. {reason}."));
                }
            },
            None => {
                return refuse(&format!(
                    "unknown case `{name}`: --list-cases prints the cases --case accepts"
                ));
            }
        },
    };

    let (appearance, brand, backdrop) = (args.appearance, args.brand, args.backdrop);
    gpui_fluent_ui::application()
        .with_assets(gpui_fluent_ui::assets::Assets)
        .run(move |cx| {
            gpui_fluent_ui::init(cx).expect("the bundled font must load");
            apply_theme(appearance, brand, cx);
            // Linux keeps a process alive with no windows; the gallery is its
            // window.
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            open(surface, brand, backdrop, cx);
        });
    ExitCode::SUCCESS
}

/// Reports a command line that cannot be honoured.
fn refuse(message: &str) -> ExitCode {
    eprintln!("fluent-gallery: {message}");
    eprintln!("Try `fluent-gallery --help`.");
    ExitCode::from(2)
}

/// Prints the case table. By default only what `--case` accepts, one name per
/// line, so the output can be fed straight back in; with `all`, every
/// case, the reference's and the desktop pages', with its status and, when
/// unsupported, the reason.
fn list_cases(all: bool) {
    for case in pages::pictured().flat_map(|page| (page.cases)()) {
        match (all, case.support()) {
            (false, Support::Supported) => println!("{}", case.name()),
            (false, Support::Unsupported(_)) => {}
            (true, Support::Supported) => println!("{}\tsupported", case.name()),
            (true, Support::Unsupported(reason)) => {
                println!("{}\tunsupported\t{reason}", case.name());
            }
        }
    }
}

fn apply_theme(appearance: FluentAppearance, brand: Brand, cx: &mut App) {
    if appearance != FluentAppearance::default() {
        FluentTheme::change(appearance, cx);
    }
    if brand != Brand::default() {
        FluentTheme::change_brand(brand.ramp(), cx);
    }
}

fn open(surface: Surface, brand: Brand, backdrop: bool, cx: &mut App) {
    let opening = match surface {
        Surface::Gallery(page) => {
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    DEFAULT_WINDOW_SIZE,
                    cx,
                ))),
                // The least width at which the title bar still holds its
                // controls and a page still reads; every page fits it.
                window_min_size: Some(MIN_WINDOW_SIZE),
                ..TitleBar::window_options()
            };
            let opening = gpui_fluent_ui::open_window(options, cx, move |window, cx| {
                cx.new(|cx| Gallery::new(page, brand, window, cx))
            });
            cx.spawn(async move |cx| {
                let (window, _) = opening.await?;
                if backdrop {
                    window.update(cx, |_, window, cx| {
                        material::show_backdrop(true, window, cx);
                    })?;
                }
                Ok(())
            })
        }
        Surface::Case(page, case) => {
            // A screenshot must not catch the caret mid-blink.
            gpui_fluent_ui::base::Theme::global_mut(cx).cursor_blink = CursorBlink::steady();
            let options = WindowOptions {
                // At the screen's origin, where a harness can find it, and
                // away from the pointer, which a headless X server parks at
                // the centre of the screen and which really does hover what is
                // under it. The view resizes the window to fit its specimen.
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    layout::screen_origin(),
                    layout::CASE_WINDOW_INITIAL_SIZE,
                ))),
                ..TitleBar::window_options()
            };
            let opening = gpui_fluent_ui::open_window(options, cx, move |window, cx| {
                let isolation = (page.isolate)(&case, window, cx)
                    .expect("a supported case has an isolated specimen");
                cx.new(|_| Isolated::new(case, brand, isolation))
            });
            cx.spawn(async move |_| opening.await.map(|_| ()))
        }
    };
    cx.spawn(async move |_| {
        if let Err(error) = opening.await {
            eprintln!("fluent-gallery: could not open the window: {error:#}");
            std::process::exit(1);
        }
    })
    .detach();
}
