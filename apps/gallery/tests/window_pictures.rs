//! Pictures of the whole gallery window, for whoever is designing it: any
//! page, in any theme, at any window size, drawn off screen.
//!
//! It is a tool and not a check. A plain `cargo test` writes nothing and
//! passes; told where to put them, it writes one PNG a page, theme and size:
//!
//! ```text
//! GALLERY_WINDOW_PICTURES=/some/dir \
//! GALLERY_WINDOW_PAGES=home,button \
//! GALLERY_WINDOW_THEMES=light,dark,high-contrast \
//! GALLERY_WINDOW_SIZES=1440x960,960x640 \
//!     cargo test -p fluent-gallery --test window_pictures
//! ```
//!
//! `GALLERY_WINDOW_PAGES` is a list of page slugs, or `all`; it defaults to
//! the page the gallery opens on. The themes default to light, the sizes to
//! the size the window opens at, and `GALLERY_WINDOW_BRAND` to blue. A
//! picture is `<page>-<theme>-<width>x<height>.png`, at
//! `GALLERY_WINDOW_SCALE` device pixels a logical one (1 unless told).
//!
//! `GALLERY_WINDOW_OVERFLOW=1` also fails if anything a page observes (a
//! specimen, a section, a swatch) is laid out past the right edge of the
//! page's region: nothing is, on any page, at any size from the window's
//! minimum up, which is what "no page scrolls sideways" means.
//!
//! `GALLERY_WINDOW_OPEN` opens what a component page keeps closed:
//! `states` shows every group of the reference with all of its states,
//! `code` every example with its code (`states,code` for both).
//!
//! `GALLERY_WINDOW_GRID=1` draws the layout's grid over each page: its
//! columns, with the margins and gutters left clear, and a line every four
//! base units down.
//!
//! This target is its own `main` (`harness = false`): the headless app has
//! to start on the main thread on macOS, so it runs under
//! `fluent_snapshot::runner`.

use std::cell::OnceCell;
use std::path::PathBuf;

use anyhow::{Context as _, Result};
use fluent_gallery::DEFAULT_WINDOW_SIZE;
use fluent_gallery::brand::{Brand, appearance_from_slug, appearance_slug};
use fluent_gallery::pages::{self, Page};
use fluent_gallery::shell::Gallery;
use fluent_gallery::specimen::{Disclosure, PAGE_REGION, disclose};
use fluent_snapshot::{Capture, Harness, Spec};
use gpui_fluent_ui::component::layout::show_grid_overlay;
use gpui_fluent_ui::theme::{FluentAppearance, FluentTheme};
use gpui_fluent_ui::{AnyView, App, AppContext as _, ElementId, Window};

fn list(name: &str) -> Option<Vec<String>> {
    let value = std::env::var(name).ok()?;
    Some(
        value
            .split(',')
            .map(str::trim)
            .filter(|item| !item.is_empty())
            .map(str::to_owned)
            .collect(),
    )
}

fn pages_asked_for() -> Result<Vec<&'static Page>> {
    let Some(slugs) = list("GALLERY_WINDOW_PAGES") else {
        return Ok(vec![pages::home()]);
    };
    if slugs.iter().any(|slug| slug == "all") {
        return Ok(pages::destinations().collect());
    }
    slugs
        .iter()
        .map(|slug| pages::page(slug).with_context(|| format!("the gallery has no page `{slug}`")))
        .collect()
}

fn themes_asked_for() -> Result<Vec<FluentAppearance>> {
    let Some(names) = list("GALLERY_WINDOW_THEMES") else {
        return Ok(vec![FluentAppearance::Light]);
    };
    names
        .iter()
        .map(|name| appearance_from_slug(name).with_context(|| format!("no theme `{name}`")))
        .collect()
}

fn sizes_asked_for() -> Result<Vec<(f32, f32)>> {
    let Some(sizes) = list("GALLERY_WINDOW_SIZES") else {
        return Ok(vec![(
            f32::from(DEFAULT_WINDOW_SIZE.width),
            f32::from(DEFAULT_WINDOW_SIZE.height),
        )]);
    };
    sizes
        .iter()
        .map(|size| {
            let (width, height) = size
                .split_once('x')
                .with_context(|| format!("`{size}` is not WIDTHxHEIGHT"))?;
            Ok((width.parse()?, height.parse()?))
        })
        .collect()
}

/// The observed element of the page that reaches furthest past the right
/// edge of the page's region, and by how much; `None` when none does.
///
/// Off-screen slides inside a `Carousel`'s own `overflow_hidden` viewport
/// (`fluent-carousel-viewport`) and off-screen tabs inside a `DocumentTabs`'s
/// own `overflow_x_scroll` strip (`fluent-document-tabs-list`) are clipped by
/// the control itself, so their track coordinates are ignored while the
/// viewport/strip itself is still checked.
fn sideways_overflow(capture: &Capture) -> Option<(String, f32)> {
    let region_id = ElementId::from(PAGE_REGION);
    let carousel_viewport = ElementId::from("fluent-carousel-viewport");
    let document_tabs_list = ElementId::from(gpui_fluent_ui::component::documenttabs::part::LIST);
    let region = capture.element(PAGE_REGION)?;
    capture
        .elements
        .iter()
        .filter(|observed| {
            observed.path.split_last().is_some_and(|(_, ancestors)| {
                ancestors.contains(&region_id)
                    && !ancestors.contains(&carousel_viewport)
                    && !ancestors.contains(&document_tabs_list)
            })
        })
        .map(|observed| {
            (
                format!("{:?}", observed.path.last().expect("a path has an id")),
                observed.rect.right() - region.right(),
            )
        })
        .filter(|(_, by)| *by > 0.5)
        .max_by(|a, b| a.1.total_cmp(&b.1))
}

fn window_pictures() {
    let Some(dir) = std::env::var_os("GALLERY_WINDOW_PICTURES").map(PathBuf::from) else {
        println!(
            "window pictures: nothing written. Set GALLERY_WINDOW_PICTURES to a directory \
             to write them."
        );
        return;
    };
    std::fs::create_dir_all(&dir).expect("the directory can be made");
    let pages = pages_asked_for().expect("the pages are the gallery's");
    let themes = themes_asked_for().expect("the themes are the gallery's");
    let sizes = sizes_asked_for().expect("the sizes are WIDTHxHEIGHT");
    let brand = match std::env::var("GALLERY_WINDOW_BRAND") {
        Ok(name) => Brand::from_slug(&name).expect("the brand is the gallery's"),
        Err(_) => Brand::default(),
    };
    let scale: f32 = std::env::var("GALLERY_WINDOW_SCALE")
        .ok()
        .map(|scale| scale.parse().expect("the scale is a number"))
        .unwrap_or(1.);
    let report_overflow = std::env::var_os("GALLERY_WINDOW_OVERFLOW").is_some();
    let grid = std::env::var_os("GALLERY_WINDOW_GRID").is_some();
    let opened = list("GALLERY_WINDOW_OPEN").unwrap_or_default();
    let disclosure = Disclosure {
        states: opened.iter().any(|it| it == "states"),
        code: opened.iter().any(|it| it == "code"),
    };

    let mut harness = Harness::for_app().expect("the harness starts");
    let mut overflowing = Vec::new();
    for page in pages {
        for appearance in &themes {
            for (width, height) in &sizes {
                let spec = Spec::new()
                    .theme(*appearance)
                    .scale(scale)
                    .viewport(*width, *height)
                    .fill_window(true);
                let view: OnceCell<AnyView> = OnceCell::new();
                let name = format!(
                    "{}-{}-{width}x{height}",
                    page.slug,
                    appearance_slug(*appearance)
                );
                let path = dir.join(format!("{name}.png"));
                let overflow = harness
                    .session(
                        spec,
                        move |window: &mut Window, cx: &mut App| {
                            view.get_or_init(|| {
                                if brand != Brand::default() {
                                    FluentTheme::change_brand(brand.ramp(), cx);
                                }
                                show_grid_overlay(grid, cx);
                                disclose(disclosure, cx);
                                cx.new(|cx| Gallery::new(page, brand, window, cx)).into()
                            })
                            .clone()
                        },
                        |session| {
                            // A second frame: the first lays the page out, and
                            // what it measured places what the next draws.
                            session.drive(|window, _, _| window.refresh())?;
                            let capture = session.capture()?;
                            capture.save(&path)?;
                            let overflow = sideways_overflow(&capture);
                            session.drive(|_, cx, _| {
                                show_grid_overlay(false, cx);
                                disclose(Disclosure::default(), cx);
                                if brand != Brand::default() {
                                    FluentTheme::change_brand(Brand::default().ramp(), cx);
                                }
                            })?;
                            Ok(overflow)
                        },
                    )
                    .unwrap_or_else(|error| panic!("{name}: {error:#}"));
                println!("window pictures: wrote {}", path.display());
                if report_overflow && let Some((id, by)) = overflow {
                    overflowing.push(format!("{name}: `{id}` is {by} past the page's edge"));
                }
            }
        }
    }
    if report_overflow {
        assert!(overflowing.is_empty(), "{}", overflowing.join("\n"));
        println!("window pictures: no page scrolls sideways");
    }
}

fn main() -> std::process::ExitCode {
    fluent_snapshot::runner::main(fluent_snapshot::capture_tests![window_pictures])
}
