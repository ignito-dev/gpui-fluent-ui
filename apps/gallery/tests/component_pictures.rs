//! The pictures of the component pages in `docs/components/`: each
//! documented component's gallery page, drawn off screen in the light theme
//! and cropped to the sections of it that show the main variants.
//!
//! Every page in `docs/components/` must be listed. Gallery pages go in
//! [`PICTURES`]. Pages with pictures drawn elsewhere go in [`NOT_DRAWN`].
//! Both require a committed picture. Only non-visual components listed in
//! [`NO_PICTURE`] have no picture. The test also
//! fails when a page cannot be drawn, when a section it names is not on
//! the page, or when the crop is taller than [`MAX_SIZE`] (unless the entry
//! is in [`CUT_BELOW`]) or reaches below the window.
//!
//! This target is its own `main` (`harness = false`): the headless app has
//! to start on the main thread on macOS, so it runs under
//! `fluent_snapshot::runner`.
//!
//! ```text
//! cargo test -p fluent-gallery --test component_pictures
//! ```
//!
//! # How a picture is cropped
//!
//! A gallery page is a header and a flow of sections, each with a title
//! (`specimen::group` and `specimen::section`). An entry names the sections
//! its picture shows, by title; the picture is the smallest box holding all
//! of them, with [`MARGIN`] of canvas around it, cut on the right at
//! [`MAX_SIZE`]'s width or at the entry's own `cut`: a matrix of states is
//! often wider than a picture, and the cut keeps its row headings and first
//! columns. A component page is laid out in a window of [`PAGE`], so its sections wrap as they do in the
//! gallery's window, and a page restyled from upstream in the window it is
//! laid out for. The pointer rests on the window's corner, in the page's
//! padding, so nothing is hovered, and the app asks for reduced motion, so
//! a spinner or a shimmer is drawn settled.
//!
//! # Choosing the sections of a new entry
//!
//! Add the entry with `sections: &[]` and run the test. It fails, lists
//! every section of the page with its place (`title @ x,y width×height`, in
//! logical pixels), and writes the whole page to
//! `target/fluent-snapshot/component-pictures/<id>-page.png`. Name a run of
//! adjacent sections near the top of the page, at most 900 pixels tall
//! together; make `viewport` taller if they end below 3000; set `cut` if the
//! right edge goes through a column. Then write the picture and look at it.
//!
//! # The committed pictures
//!
//! `docs/components/images/<id>.png` are written by this same test, at
//! scale 2, and only when it is told where to put them. Generate them on
//! Linux, which is where the committed ones come from:
//!
//! ```text
//! COMPONENT_PICTURES=docs/components/images \
//!     cargo test -p fluent-gallery --test component_pictures
//! ```

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail, ensure};
use fluent_gallery::pages;
use fluent_gallery::specimen::{Disclosure, disclose, section_id};
use fluent_snapshot::{Capture, Harness, Rect, Spec};
use gpui_fluent_ui::ElementId;
use gpui_fluent_ui::theme::FluentAppearance;
use image::imageops;

/// The logical size of the window a component page is laid out in: the
/// width of the gallery's page region in a 1440px window, and tall enough
/// that the sections near the top are laid out unscrolled.
const PAGE: (f32, f32) = (1200., 3000.);

/// The logical size a page restyled from upstream is laid out for, as
/// `upstream_pictures.rs` draws it: such a page fills its window.
const UPSTREAM: (f32, f32) = (1040., 760.);

/// Logical pixels of canvas kept around the named sections.
const MARGIN: f32 = 16.;

/// The largest a picture may be, in logical pixels. A crop larger than this
/// names too many sections.
const MAX_SIZE: (f32, f32) = (1200., 900.);

/// Device pixels per logical pixel in a written picture.
const SCALE: f32 = 2.;

/// Pictures cut at the bottom, by id: logical pixels from the top of the
/// crop. For a page whose every section is taller than [`MAX_SIZE`], which
/// no choice of sections fits: a list of cases one under another, where a
/// cut between two of them loses only more of the same.
const CUT_BELOW: &[(&str, f32)] = &[
    ("field", 840.),
    ("icon", 888.),
    ("messagebar", 764.),
    // Above `table/cell-actions/visible`: Fluent's fixture is too narrow for
    // the actions, which it draws over the file names.
    ("table", 464.),
    ("tagpicker", 840.),
    ("toast", 812.),
];

/// Pages whose picture this test does not draw, with where the picture
/// comes from. The gallery has no page for such a component, so there is
/// nothing here to draw it from; the picture must still be committed.
const NOT_DRAWN: &[(&str, &str)] = &[(
    "title_bar",
    "the top 44 rows of Planner's light task-list capture (generated via \
     PLANNER_PICTURES=<dir> cargo test -p fluent-planner --test pictures): the bar is the \
     window's own, and Planner's is the one with content in it",
)];

/// Pages for non-visual components that have neither a gallery page nor a
/// committed picture, with why.
const NO_PICTURE: &[(&str, &str)] = &[(
    "politestatus",
    "an invisible live region with no painted output",
)];

/// The picture of one documented component.
struct Picture {
    /// The page's name in `docs/components/`, and the picture's.
    id: &'static str,
    /// The gallery page it is drawn from: its slug.
    page: &'static str,
    /// The titles of the sections the picture shows, as the page draws them.
    sections: &'static [&'static str],
    /// The logical size of the window: [`PAGE`] for a component page, or
    /// the size a page restyled from upstream is laid out for.
    viewport: (f32, f32),
    /// Where the picture is cut on the right when its sections are wider
    /// than [`MAX_SIZE`], in logical pixels from the left of the crop:
    /// chosen to fall between two columns of a matrix rather than through
    /// one. `None` cuts at the width of [`MAX_SIZE`].
    cut: Option<f32>,
}

/// Every documented component's picture, in the order of the file names.
const PICTURES: &[Picture] = &[
    Picture {
        id: "accordion",
        page: "accordion",
        sections: &["Medium, chevron at the start"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "autosuggestbox",
        page: "autosuggestbox",
        sections: &["Queries"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "avatar",
        page: "avatar",
        sections: &["Initials, circular", "Initials, square", "Icon, circular"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "avatargroup",
        page: "avatargroup",
        sections: &["Stack", "Pie, three people"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "badge",
        page: "badge",
        sections: &["Filled, brand", "Filled, danger", "Filled, important"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "breadcrumb",
        page: "breadcrumb",
        sections: &["Medium", "Long names"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "button",
        page: "button",
        sections: &["Secondary", "Primary"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "calendar",
        page: "calendar",
        sections: &["side-by-side", "day-only"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "card",
        page: "card",
        sections: &[
            "Filled, static",
            "Filled alternative, static",
            "Outline, static",
        ],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "carousel",
        page: "carousel",
        sections: &["Elevated"],
        viewport: (PAGE.0, 3400.),
        cut: None,
    },
    Picture {
        id: "chart",
        page: "charts",
        sections: &["Bar", "Bar, a colour a series"],
        viewport: (1040., 1180.),
        cut: None,
    },
    Picture {
        id: "checkbox",
        page: "checkbox",
        sections: &["Checked", "Mixed"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "colorpicker",
        page: "colorpicker",
        sections: &["Pickers"],
        viewport: (PAGE.0, 5200.),
        cut: None,
    },
    Picture {
        id: "combobox",
        page: "combobox",
        sections: &["Outline, with a value"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "commandpalette",
        page: "commandpalette",
        sections: &["Commands and files"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "compoundbutton",
        page: "compoundbutton",
        sections: &["Secondary", "Primary"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "contextmenu",
        page: "contextmenu",
        sections: &["Files in a folder"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "counterbadge",
        page: "counterbadge",
        sections: &["Appearance and colour", "Sizes", "Counts"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "datagrid",
        page: "datagrid",
        sections: &["Navigation, subtle selection and resizable columns"],
        viewport: (PAGE.0, 4200.),
        cut: None,
    },
    Picture {
        id: "datepicker",
        page: "datepicker",
        sections: &[
            "outline/small",
            "outline/medium",
            "outline/large",
            "underline/small",
            "underline/medium",
            "underline/large",
            "borderless/small",
            "borderless/medium",
            "borderless/large",
        ],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "dialog",
        page: "dialog",
        sections: &["Modal"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "divider",
        page: "divider",
        sections: &["Horizontal"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "dock",
        page: "dock",
        sections: &["A workspace"],
        viewport: UPSTREAM,
        cut: None,
    },
    Picture {
        id: "documenttabs",
        page: "documenttabs",
        sections: &["Connected", "Underline"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "drawer",
        page: "drawer",
        sections: &["Overlay"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "dropdown",
        page: "dropdown",
        sections: &["Outline, with a value", "Underline, with a value"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "editor",
        page: "editor",
        sections: &["Source"],
        viewport: UPSTREAM,
        cut: None,
    },
    Picture {
        id: "field",
        page: "field",
        sections: &["Horizontal"],
        viewport: (PAGE.0, 4600.),
        cut: None,
    },
    Picture {
        id: "fontpicker",
        page: "fontpicker",
        sections: &["Field"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "icon",
        page: "icons",
        // The icon browser: its filters, and the grid in the rest of a
        // window short enough for the picture to stay under the limit.
        sections: &["Filters", "Icons"],
        viewport: (1120., 760.),
        cut: None,
    },
    Picture {
        id: "findbar",
        page: "findbar",
        sections: &["Floating"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "image",
        page: "image",
        sections: &["Shape, 200 by 200"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "infolabel",
        page: "infolabel",
        sections: &["Small", "Medium"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "input",
        page: "input",
        sections: &["Outline, with a value", "Underline, with a value"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "keycap",
        page: "keycap",
        sections: &["Letters and modifiers", "Named keys", "Chords and states"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "label",
        page: "label",
        sections: &["Small", "Medium"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "link",
        page: "link",
        sections: &["Default", "Subtle"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "list",
        page: "list",
        sections: &["Single selection, the middle row selected"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "menu",
        page: "menu",
        sections: &["basic", "icons", "checkmarks", "submenu", "in place"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "menubar",
        page: "menubar",
        sections: &["Bar, with a disabled menu", "Collapsed", "In a title bar"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "menubutton",
        page: "menubutton",
        sections: &["Secondary", "Primary"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "messagebar",
        page: "messagebar",
        sections: &["MessageBar · info"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "nav",
        page: "nav",
        sections: &["Selected item"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "overflow",
        page: "overflow",
        sections: &[
            "Horizontal, overflowing from the start",
            "Horizontal, overflowing from the end",
        ],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "persona",
        page: "persona",
        sections: &["Medium, after", "Medium, before", "Medium, below"],
        viewport: (PAGE.0, 3400.),
        cut: None,
    },
    Picture {
        id: "popover",
        page: "popover",
        sections: &[
            "default · small",
            "default · medium",
            "brand · small",
            "brand · medium",
        ],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "presencebadge",
        page: "presencebadge",
        sections: &["Status"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "progressbar",
        page: "progressbar",
        sections: &["Medium, rounded", "Medium, square"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "radio",
        page: "radio",
        sections: &["Unchecked", "Checked"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "rating",
        page: "rating",
        sections: &["Brand"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "searchbox",
        page: "searchbox",
        sections: &["Outline, medium"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "select",
        page: "select",
        sections: &["Outline, with a value", "Underline, with a value"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "settingscard",
        page: "settingscard",
        sections: &["Cards"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "skeleton",
        page: "skeleton",
        sections: &["Profile"],
        viewport: (PAGE.0, 6600.),
        cut: None,
    },
    Picture {
        id: "slider",
        page: "slider",
        sections: &["Medium, horizontal"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "spinbutton",
        page: "spinbutton",
        sections: &["Outline"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "spinner",
        page: "spinner",
        sections: &["Primary"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "splitbutton",
        page: "splitbutton",
        sections: &["Secondary", "Primary"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "emptystate",
        page: "emptystate",
        sections: &["Every part", "Narrow pane"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "splitter",
        page: "splitter",
        sections: &["Side by side", "One above the other"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "statusbar",
        page: "statusbar",
        sections: &["Bars"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "swatchpicker",
        page: "swatchpicker",
        sections: &["Pickers", "A grid at each spacing"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "switch",
        page: "switch",
        sections: &["Unchecked, small", "Checked, medium"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "table",
        page: "table",
        sections: &["Primary cells and cell actions"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "tablist",
        page: "tablist",
        sections: &["Horizontal, transparent"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "tag",
        page: "tag",
        sections: &[
            "Filled, medium, rounded",
            "Filled, medium, circular",
            "Filled, in a group",
        ],
        // The page's examples put these sections below a window of `PAGE`.
        viewport: (PAGE.0, 3200.),
        cut: None,
    },
    Picture {
        id: "tagpicker",
        page: "tagpicker",
        sections: &["Outline, with tags"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "teachingpopover",
        page: "teachingpopover",
        sections: &["Contents"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "text",
        page: "text",
        sections: &["Sizes, regular"],
        viewport: (PAGE.0, 3800.),
        cut: None,
    },
    Picture {
        id: "textarea",
        page: "textarea",
        sections: &["Outline, with a value"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "timepicker",
        page: "timepicker",
        sections: &["Clocks and states"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "toast",
        page: "toast",
        sections: &["Toast · default"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "toolbar",
        page: "toolbar",
        sections: &["Horizontal, medium, primary target"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "tooltip",
        page: "tooltip",
        sections: &["normal", "inverted"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "tree",
        page: "tree",
        sections: &["Nested, Small: Single selection, the selected item"],
        viewport: PAGE,
        cut: None,
    },
    Picture {
        id: "virtual_list",
        page: "virtual-list",
        sections: &[
            "A hundred thousand rows",
            "Rows of different heights",
            "Columns",
        ],
        viewport: UPSTREAM,
        cut: None,
    },
];

/// Where the pictures go, if they were asked for.
fn pictures_dir() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("COMPONENT_PICTURES")?);
    Some(if dir.is_absolute() {
        dir
    } else {
        // Cargo runs a test in its package's directory; the name is given
        // from the workspace's.
        workspace().join(dir)
    })
}

fn workspace() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The ids of the pages in `docs/components/`.
fn documented() -> Result<BTreeSet<String>> {
    let dir = workspace().join("docs/components");
    let mut ids = BTreeSet::new();
    for entry in std::fs::read_dir(&dir).with_context(|| format!("reading {}", dir.display()))? {
        let name = entry?.file_name().into_string().expect("a UTF-8 name");
        if let Some(id) = name.strip_suffix(".md")
            && id != "README"
        {
            ids.insert(id.to_owned());
        }
    }
    Ok(ids)
}

/// Every section the frame observed: its title, and where it is in logical
/// pixels, as `title @ x,y width×height`.
fn section_titles(capture: &Capture) -> Vec<String> {
    capture
        .elements
        .iter()
        .filter_map(|element| match element.path.last() {
            Some(ElementId::Name(name)) => name.strip_prefix("section: ").map(|title| {
                let r = element.rect;
                format!("{title} @ {},{} {}×{}", r.x, r.y, r.width, r.height)
            }),
            _ => None,
        })
        .collect()
}

/// Draws `picture`'s page and returns it cropped to its sections.
///
/// When the crop cannot be made, the whole page is written to
/// `target/fluent-snapshot/component-pictures/<id>-page.png`, to choose the
/// sections from.
fn draw(harness: &mut Harness, picture: &Picture) -> Result<image::RgbaImage> {
    let page = pages::page(picture.page)
        .with_context(|| format!("the gallery has no page `{}`", picture.page))?;
    let spec = Spec::new()
        .theme(FluentAppearance::Light)
        .scale(SCALE)
        .viewport(picture.viewport.0, picture.viewport.1)
        .fill_window(true);
    let capture = harness.session_view(
        spec,
        move |window, cx| {
            // A picture shows a section whole: every card of the reference
            // open to all its states, as the docs describe them.
            disclose(
                Disclosure {
                    states: true,
                    code: false,
                },
                cx,
            );
            (page.open)(window, cx)
        },
        |session| session.capture(),
    )?;
    crop(picture, &capture).or_else(|error| {
        let whole = fluent_snapshot::output_dir()
            .join("component-pictures")
            .join(format!("{}-page.png", picture.id));
        capture.save(&whole)?;
        Err(error.context(format!("the whole page is at {}", whole.display())))
    })
}

/// `capture`, the whole page, cut to the sections `picture` names.
fn crop(picture: &Picture, capture: &Capture) -> Result<image::RgbaImage> {
    let mut crop: Option<Rect> = None;
    for title in picture.sections {
        let id = section_id(title);
        let rect = capture
            .elements
            .iter()
            .find(|element| element.path.last() == Some(&id))
            .map(|element| element.rect)
            .with_context(|| {
                format!(
                    "the page has no section `{title}`; its sections are {:?}",
                    section_titles(capture)
                )
            })?;
        crop = Some(crop.map_or(rect, |crop| crop.union(&rect)));
    }
    let Some(crop) = crop else {
        bail!(
            "the picture names no section; the page's sections are {:?}",
            section_titles(capture)
        );
    };
    let crop = Rect::new(
        (crop.x - MARGIN).max(0.),
        (crop.y - MARGIN).max(0.),
        crop.width + 2. * MARGIN,
        crop.height + 2. * MARGIN,
    );
    let crop = match CUT_BELOW.iter().find(|(id, _)| *id == picture.id) {
        Some((_, height)) => Rect::new(crop.x, crop.y, crop.width, crop.height.min(*height)),
        None => crop,
    };
    ensure!(
        crop.height <= MAX_SIZE.1,
        "the crop is {} tall, taller than {}: name fewer sections of {:?}, or give the \
         picture a place in CUT_BELOW",
        crop.height,
        MAX_SIZE.1,
        section_titles(capture)
    );
    // A matrix of states is often wider than a picture: keep its left part,
    // where the row headings and the first columns are.
    let width = picture.cut.unwrap_or(MAX_SIZE.0).min(MAX_SIZE.0);
    let crop = Rect::new(crop.x, crop.y, crop.width.min(width), crop.height);
    ensure!(
        crop.bottom() <= picture.viewport.1,
        "the sections end at {}, below the window: make the window taller, or name \
         sections of {:?}",
        crop.bottom(),
        section_titles(capture)
    );

    let to_device = |logical: f32| (logical * capture.scale).round() as u32;
    let (x, y) = (
        to_device(crop.x + capture.origin.0),
        to_device(crop.y + capture.origin.1),
    );
    let width = to_device(crop.width).min(capture.image.width() - x);
    let height = to_device(crop.height).min(capture.image.height() - y);
    Ok(imageops::crop_imm(&capture.image, x, y, width, height).to_image())
}

/// Every documented component has a picture entry, and every entry a page.
fn every_page_has_a_picture() {
    let documented = documented().expect("docs/components can be read");
    let pictured: BTreeSet<String> = PICTURES
        .iter()
        .map(|picture| picture.id)
        .chain(NOT_DRAWN.iter().map(|(id, _)| *id))
        .chain(NO_PICTURE.iter().map(|(id, _)| *id))
        .map(str::to_owned)
        .collect();
    assert_eq!(
        documented, pictured,
        "the pages in docs/components/ and the entries of PICTURES, NOT_DRAWN and NO_PICTURE differ"
    );
    for (id, source) in NOT_DRAWN {
        assert!(
            committed(id).exists(),
            "{} is missing: it is {source}",
            committed(id).display()
        );
    }
    for (id, reason) in NO_PICTURE {
        assert!(
            !committed(id).exists(),
            "{} should not exist: {id} is {reason}",
            committed(id).display()
        );
    }
}

/// Draws one documented component's page, and writes its picture when
/// `COMPONENT_PICTURES` is set; otherwise checks that the picture is committed.
fn draw_or_check(harness: &mut Option<Harness>, picture: &'static Picture) -> Result<()> {
    let harness = match harness {
        Some(harness) => harness,
        None => harness.insert(Harness::for_app().context("starting the snapshot harness")?),
    };
    let image = draw(harness, picture)?;
    match pictures_dir() {
        Some(dir) => {
            let path = dir.join(format!("{}.png", picture.id));
            std::fs::create_dir_all(&dir)?;
            image.save(&path)?;
            println!(
                "pictures: wrote {} ({} by {})",
                path.display(),
                image.width(),
                image.height()
            );
            Ok(())
        }
        None => {
            let committed = committed(picture.id);
            ensure!(
                committed.exists(),
                "{} is missing: write it with COMPONENT_PICTURES",
                committed.display()
            );
            Ok(())
        }
    }
}

fn committed(id: &str) -> PathBuf {
    workspace()
        .join(Path::new("docs/components/images"))
        .join(format!("{id}.png"))
}

/// The tests capture, so they run on the main thread: see
/// [`fluent_snapshot::runner`].
fn main() -> std::process::ExitCode {
    let mut tests = Vec::with_capacity(PICTURES.len() + 1);
    tests.push(fluent_snapshot::runner::Test::plain(
        "every_page_has_a_picture",
        |_: &mut Option<Harness>| {
            every_page_has_a_picture();
            Ok(())
        },
    ));
    for picture in PICTURES {
        tests.push(fluent_snapshot::runner::Test::offscreen(
            picture.id,
            move |harness: &mut Option<Harness>| {
                draw_or_check(harness, picture).map_err(|error| format!("{error:#}"))
            },
        ));
    }
    fluent_snapshot::runner::run(tests, || None).exit_code()
}
