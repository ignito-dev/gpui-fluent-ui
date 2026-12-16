//! The components restyled from upstream, in pictures: each page of
//! `pages::upstream`, drawn off screen in each theme.
//!
//! Fluent UI React has no chart, code editor, dock or virtual list. This
//! target opens each gallery page, drives the input for a representative
//! interaction, then changes themes and checks that the page still draws.
//! Dock's tab-strip states also have cases in the approved-image suite.
//!
//! This target is its own `main` (`harness = false`): the headless app has
//! to start on the main thread on macOS, so it runs under
//! `fluent_snapshot::runner`.
//!
//! ```text
//! cargo test -p fluent-gallery --test upstream_pictures
//! ```
//!
//! # Saving the images
//!
//! `<dir>/<theme>-<picture>.png` are written by these same tests when
//! `UPSTREAM_PICTURES` names an output directory. A normal `cargo test`
//! writes nothing:
//!
//! ```text
//! UPSTREAM_PICTURES=target/upstream-pictures \
//!     cargo test -p fluent-gallery --test upstream_pictures
//! ```

use std::path::PathBuf;

use anyhow::{Context as _, Result, ensure};
use fluent_gallery::pages::Page;
use fluent_gallery::pages::upstream::{charts, dock, editor, virtual_list};
use fluent_snapshot::{Harness, Session, Spec};
use gpui_fluent_ui::test::{TestEventExt as _, TestQueryExt as _, TestWindowExt as _};
use gpui_fluent_ui::theme::{ActiveFluentTheme as _, FluentAppearance, FluentTheme};
use gpui_fluent_ui::{
    Bounds, ElementId, MouseButton, Pixels, Point, Role, ScrollDelta, Window, point, px,
};

const THEMES: [(FluentAppearance, &str); 3] = [
    (FluentAppearance::Light, "light"),
    (FluentAppearance::Dark, "dark"),
    (FluentAppearance::HighContrast, "high-contrast"),
];

/// Where the pictures go, if they were asked for.
fn pictures_dir() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("UPSTREAM_PICTURES")?);
    Some(if dir.is_absolute() {
        dir
    } else {
        // Cargo runs a test in its package's directory; the name is given
        // from the workspace's.
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(dir)
    })
}

/// A page of the gallery, open in a window of its own.
struct Stage<'a, 'b> {
    session: &'a mut Session<'b>,
}

impl Stage<'_, '_> {
    /// Clicks the control `id`, then parks the pointer so nothing is left
    /// hovered.
    fn click(&mut self, id: impl Into<ElementId> + 'static) -> Result<()> {
        self.session.drive(move |window, cx, _| {
            window.click(id, cx);
            window.pointer_move(Point::default(), None, cx);
        })
    }

    /// Turns the wheel over `id` by `delta`, then parks the pointer.
    fn scroll(&mut self, id: impl Into<ElementId> + 'static, delta: ScrollDelta) -> Result<()> {
        self.session.drive(move |window, cx, _| {
            window.scroll(id, delta, cx);
            window.pointer_move(Point::default(), None, cx);
        })
    }

    /// Puts the pointer `fraction` of the way across and down the element
    /// `id`, and leaves it there.
    fn hover_at(&mut self, id: impl Into<ElementId> + 'static, fraction: (f32, f32)) -> Result<()> {
        self.session.drive(move |window, cx, _| {
            let bounds = window.find(id).bounds();
            let position = point(
                bounds.left() + bounds.size.width * fraction.0,
                bounds.top() + bounds.size.height * fraction.1,
            );
            window.pointer_move(position, None, cx);
        })
    }

    /// Makes the page's window the active one. Base paints a selection and
    /// a caret only in the active window, and a window opened headless is
    /// not active until it is asked to be.
    fn activate(&mut self) -> Result<()> {
        self.session
            .drive(|window, _, _| window.activate_window())?;
        let active = self.session.read(|window, _| window.is_window_active())?;
        ensure!(active, "the window did not become active");
        Ok(())
    }

    /// Whether the last frame drew an element under `id`.
    fn shows(&mut self, id: impl Into<ElementId> + 'static) -> Result<bool> {
        self.session.read(|window, _| window.try_find(id).is_some())
    }

    fn expect(&mut self, id: impl Into<ElementId> + 'static) -> Result<()> {
        let id: ElementId = id.into();
        let name = format!("{id:?}");
        ensure!(self.shows(id)?, "the frame did not draw `{name}`");
        Ok(())
    }

    /// Switches theme under the open page, as the gallery's toolbar does.
    fn theme(&mut self, appearance: FluentAppearance) -> Result<()> {
        self.session
            .drive(move |_, cx, _| FluentTheme::change(appearance, cx))?;
        let applied = self.session.read(|_, cx| cx.fluent().appearance)?;
        ensure!(
            applied == appearance,
            "the window did not change to {appearance:?}"
        );
        Ok(())
    }

    /// Draws the page in each theme, checks that it drew `drew` each time,
    /// and writes the picture when pictures were asked for.
    fn each_theme(&mut self, picture: &str, drew: &[ElementId]) -> Result<()> {
        for (appearance, slug) in THEMES {
            self.theme(appearance)?;
            for id in drew {
                self.expect(id.clone())
                    .with_context(|| format!("{picture} in {slug}"))?;
            }
            let capture = self.session.capture()?;
            if let Some(dir) = pictures_dir() {
                let path = dir.join(format!("{slug}-{picture}.png"));
                capture.save(&path)?;
                println!("pictures: wrote {}", path.display());
            }
        }
        self.theme(FluentAppearance::Light)
    }
}

/// Opens `page` in a window of `viewport` and hands it to `run`.
fn with_page(
    page: &'static Page,
    viewport: (f32, f32),
    run: impl FnOnce(&mut Stage<'_, '_>) -> Result<()>,
) {
    let mut harness = Harness::new().expect("the harness starts");
    let spec = Spec::new()
        .viewport(viewport.0, viewport.1)
        .fill_window(true);
    harness
        .session_view(
            spec,
            move |window, cx| (page.open)(window, cx),
            |session| run(&mut Stage { session }),
        )
        .expect("the page draws");
}

/// The three lists, each scrolled away from its start so the thumb of its
/// scrollbar is somewhere along its track.
fn the_virtual_list() {
    with_page(&virtual_list::PAGE, (1040., 760.), |stage| {
        use virtual_list::{ROW_COUNT, id, row_id};
        stage.click(id::TO_MIDDLE)?;
        stage.scroll(id::VARIED, ScrollDelta::Pixels(point(px(0.), px(-80_000.))))?;
        stage.scroll(
            id::COLUMNS,
            ScrollDelta::Pixels(point(px(-96_000.), px(0.))),
        )?;
        stage.each_theme(
            "virtual-list",
            &[
                id::ROWS.into(),
                row_id(id::ROWS, ROW_COUNT / 2 - 1),
                id::VARIED.into(),
                row_id(id::COLUMNS, 1_000),
            ],
        )
    });
}

/// Every chart on the Charts page, three times: with the pointer over a bar,
/// over a point of the line, and over a slice of the donut, each of which
/// shows the chart's tooltip.
fn the_charts() {
    // Include the Show code footer on each of the six rows.
    const HEIGHT: f32 = 2160.;
    with_page(&charts::PAGE, (1040., HEIGHT), |stage| {
        use charts::id;
        let drew: Vec<ElementId> = [
            id::BAR,
            id::BAR_SERIES,
            id::LINE,
            id::AREA,
            id::DONUT,
            id::PIE,
            id::DONUT_LEGEND,
            id::CANDLESTICK,
            id::RADAR,
            id::SANKEY,
            id::STACKED_BAR,
            id::SPARKLINE,
            id::GAUGE,
        ]
        .into_iter()
        .map(Into::into)
        .collect();
        let bottom = stage
            .session
            .read(|window, _| window.find(id::GAUGE).bounds().bottom())?;
        ensure!(
            bottom <= px(HEIGHT),
            "the last chart ends at {bottom:?}, below the {HEIGHT}px window"
        );
        stage.hover_at(id::BAR, (0.62, 0.45))?;
        stage.each_theme("charts-bar", &drew)?;
        stage.hover_at(id::LINE, (0.42, 0.4))?;
        stage.each_theme("charts-line", &drew)?;
        stage.hover_at(id::DONUT, (0.78, 0.35))?;
        stage.each_theme("charts-donut", &drew)
    });
}

/// The box of the dock tab labelled `label`.
fn dock_tab(window: &Window, label: &str) -> Bounds<Pixels> {
    window
        .find_all_by_role(Role::Tab)
        .into_iter()
        .find(|tab| tab.label() == Some(label))
        .unwrap_or_else(|| panic!("no tab labelled `{label}`"))
        .bounds()
}

/// The workspace three times: as it is laid out, with a tab held over the
/// edge of another group's panel, and after that tab is let go there.
fn the_dock() {
    with_page(&dock::PAGE, (1040., 760.), |stage| {
        use dock::{id, pane_id};
        let panes = |titles: &[&str]| -> Vec<ElementId> {
            std::iter::once(ElementId::from(id::AREA))
                .chain(titles.iter().map(|title| pane_id(title).into()))
                .collect()
        };
        stage.each_theme(
            "dock",
            &panes(&["Library", "Q3 budget", "Inspector", "Activity"]),
        )?;

        // Pick up the Holiday photos tab and hold it over the right of the Inspector
        // panel, where letting go would split that panel.
        stage.session.drive(|window, cx, _| {
            let from = dock_tab(window, "Holiday photos").center();
            let target = window.find(pane_id("Inspector")).bounds();
            let to = point(target.right() - target.size.width / 4., target.center().y);
            window.pointer_move(from, None, cx);
            window.pointer_down(from, MouseButton::Left, cx);
            for step in 1..=8 {
                let fraction = step as f32 / 8.;
                window.pointer_move(
                    point(
                        from.x + (to.x - from.x) * fraction,
                        from.y + (to.y - from.y) * fraction,
                    ),
                    Some(MouseButton::Left),
                    cx,
                );
                window.render_frame(cx);
            }
        })?;
        let mut held = panes(&["Library", "Q3 budget", "Inspector", "Activity"]);
        held.push(gpui_fluent_ui::component::dock::part::DROP_INDICATOR.into());
        stage.each_theme("dock-drag", &held)?;

        stage.session.drive(|window, cx, _| {
            let target = window.find(pane_id("Inspector")).bounds();
            let to = point(target.right() - target.size.width / 4., target.center().y);
            window.pointer_up(to, MouseButton::Left, cx);
            window.pointer_move(Point::default(), None, cx);
        })?;
        stage.each_theme(
            "dock-split",
            &panes(&[
                "Library",
                "Q3 budget",
                "Inspector",
                "Holiday photos",
                "Activity",
            ]),
        )
    });
}

/// The two editors three times: as the page opens, with a name selected in
/// the focused source editor, and with the pointer on a squiggle, which shows
/// the diagnostic's message.
fn the_editor() {
    const HEIGHT: f32 = 1060.;
    with_page(&editor::PAGE, (1040., HEIGHT), |stage| {
        let plain = fluent_gallery::specimen::section_id("Plain text, wrapped");
        let bottom = stage
            .session
            .read(|window, _| window.find(plain).bounds().bottom())?;
        ensure!(
            bottom <= px(HEIGHT),
            "the plain text section ends at {bottom:?}, below the {HEIGHT}px window"
        );
        use editor::id;
        let drew: Vec<ElementId> = vec![id::SOURCE.into(), id::PLAIN.into()];
        stage.each_theme("editor", &drew)?;

        stage.activate()?;
        stage.click(id::SELECT)?;
        stage.each_theme("editor-selection", &drew)?;

        // Hover the middle of line six, over `unused_total`. Text zoom and
        // editor spacing can change the row height independently of the frame.
        stage.session.drive(|window, cx, _| {
            let bounds = window.find(id::SOURCE).bounds();
            let theme = cx.fluent();
            let row_height = theme
                .editor_line_height
                .to_pixels(theme.typography.body_1.size.into(), window.rem_size())
                .round();
            let position = point(
                bounds.left() + bounds.size.width * 0.27,
                bounds.top() + theme.spacing.vertical.s + row_height * 5.5,
            );
            window.pointer_move(position, None, cx);
        })?;
        let mut hovered = drew.clone();
        hovered.push(gpui_fluent_ui::component::editor::part::DIAGNOSTIC.into());
        stage.each_theme("editor-diagnostic", &hovered)?;

        // Each button moves the caret to a diagnostic. An edit invalidates both.
        for index in 0..2usize {
            stage.click(("editor/issue", index))?;
            stage
                .session
                .drive(|window, cx, _| window.press("f8", cx))?;
            stage.expect(gpui_fluent_ui::component::editor::part::DIAGNOSTIC)?;
        }
        stage.session.drive(|window, cx, _| window.input("x", cx))?;
        stage
            .session
            .drive(|window, cx, _| window.press("f8", cx))?;
        ensure!(
            !stage.shows(gpui_fluent_ui::component::editor::part::DIAGNOSTIC)?,
            "F8 reopened a stale diagnostic after an edit"
        );
        for index in 0..2usize {
            ensure!(
                !stage.shows(("editor/issue", index))?,
                "stale diagnostic after edit"
            );
        }
        Ok(())
    });
}

/// The tests capture, so they run on the main thread: see
/// [`fluent_snapshot::runner`].
fn main() -> std::process::ExitCode {
    fluent_snapshot::runner::main(fluent_snapshot::capture_tests![
        the_virtual_list,
        the_charts,
        the_dock,
        the_editor,
    ])
}
