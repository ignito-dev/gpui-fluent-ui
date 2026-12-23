//! The colours a document tab's unsaved dot and status icon are drawn in, read
//! from pixels in each theme and each state of the pointer.
//!
//! GPUI's test window records boxes but not the colour of a glyph, so the
//! component's own tests cannot read these. The status icon here is a filled
//! circle, so the pixel at the centre of either mark is its colour alone.
//!
//! This target is its own `main` (`harness = false`): the headless app has to
//! start on the main thread on macOS, so it runs under
//! `fluent_snapshot::runner`.

use std::cell::RefCell;
use std::rc::Rc;

use anyhow::{Context as _, Result, ensure};
use fluent_gallery::brand::APPEARANCES;
use fluent_snapshot::{Capture, Harness, Rect, Session, Spec, Target, rgba8};
use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::component::dock::{self, DockLayout, DockPanel, Panel, PanelEvent};
use gpui_fluent_ui::component::documenttabs::part;
use gpui_fluent_ui::component::{DocumentTab, DocumentTabs, DocumentTabsAppearance, Icon};
use gpui_fluent_ui::theme::{FluentAppearance, FluentTheme};
use gpui_fluent_ui::{
    App, AppContext as _, Context, Div, EventEmitter, FocusHandle, Focusable, Hsla,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString, Styled as _,
    Window, div, px, rgb,
};
use image::Rgba;

const TABS: [&str; 2] = ["on", "off"];

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Rest,
    Hover,
    Pressed,
}

/// A colour no theme has.
fn own() -> Hsla {
    rgb(0x12_9A_57).into()
}

/// What the tabs of a [`strip`] are given.
#[derive(Clone, Copy, Debug)]
struct Marks {
    is_modified: bool,
    is_closable: bool,
    /// What the strip is told of its dots, if anything.
    brand: Option<bool>,
    /// The status icon's own colour.
    color: Option<Hsla>,
}

/// Unsaved tabs that keep their dot under the pointer, having no close button.
const UNSAVED: Marks = Marks {
    is_modified: true,
    is_closable: false,
    brand: None,
    color: None,
};

const BOTH: [DocumentTabsAppearance; 2] = [
    DocumentTabsAppearance::Connected,
    DocumentTabsAppearance::Underline,
];

/// Two tabs, the first selected.
fn strip(
    appearance: DocumentTabsAppearance,
    marks: Marks,
    window: &mut Window,
    cx: &mut App,
) -> Div {
    let state = window
        .use_keyed_state("state", cx, |_, cx| {
            cx.new(gpui_fluent_ui::component::DocumentTabsState::new)
        })
        .read(cx)
        .clone();
    let tabs = TABS.map(|id| {
        let icon = Icon::new(IconName::Circle12Filled);
        DocumentTab::new(id, "Q3 budget")
            .modified(marks.is_modified)
            .closable(marks.is_closable)
            .status_icon(
                match marks.color {
                    Some(color) => icon.with_color(color),
                    None => icon,
                },
                "Read-only",
            )
    });
    let strip = DocumentTabs::new("strip", &state)
        .with_appearance(appearance)
        .tabs(tabs)
        .selected_value("on")
        .on_select(|_, _, _| {});
    div().w(px(400.)).child(match marks.brand {
        Some(brand) => strip.brand_unsaved_marks(brand),
        None => strip,
    })
}

/// The strip with the pointer in `state` on `tab`.
fn draw(harness: &mut Harness, marks: Marks, case: Case) -> Result<Capture> {
    harness.session(
        Spec::new().theme(case.theme).viewport(480., 120.),
        move |window, cx| strip(case.appearance, marks, window, cx),
        |session: &mut Session<'_>| {
            let target = Target::element(part::tab(case.tab));
            match case.state {
                State::Rest => {}
                State::Hover => session.hover(&target)?,
                State::Pressed => session.press(&target)?,
            }
            session.capture()
        },
    )
}

/// Draws the strip and calls `check` with each tab in each state. Panics at the
/// first that fails: the runner does not look at what a test returns.
fn in_every_state(
    harness: &mut Harness,
    appearances: &[DocumentTabsAppearance],
    marks: Marks,
    mut check: impl FnMut(&mut Harness, &Capture, &FluentTheme, Case) -> Result<()>,
) {
    for &(theme, ..) in APPEARANCES.iter() {
        let tokens = harness.with_theme(theme, |theme, _| theme.clone());
        for &appearance in appearances {
            for tab in TABS {
                for state in [State::Rest, State::Hover, State::Pressed] {
                    let case = Case {
                        theme,
                        appearance,
                        tab,
                        state,
                    };
                    let checked = draw(harness, marks, case)
                        .and_then(|capture| check(harness, &capture, &tokens, case));
                    if let Err(error) = checked {
                        panic!("{case:?}, {marks:?}: {error:#}");
                    }
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Case {
    theme: FluentAppearance,
    appearance: DocumentTabsAppearance,
    tab: &'static str,
    state: State,
}

impl Case {
    fn is_selected(self) -> bool {
        self.tab == "on"
    }

    /// The tab's text colour.
    fn text(self, theme: &FluentTheme) -> Hsla {
        let c = &theme.colors;
        if self.is_selected() {
            match self.state {
                // A selected Connected tab does not answer the pointer.
                _ if self.appearance == DocumentTabsAppearance::Connected => c.neutral_foreground_1,
                State::Rest => c.neutral_foreground_1,
                State::Hover => c.neutral_foreground_1_hover,
                State::Pressed => c.neutral_foreground_1_pressed,
            }
        } else {
            match self.state {
                State::Rest => c.neutral_foreground_2,
                State::Hover => c.neutral_foreground_2_hover,
                State::Pressed => c.neutral_foreground_2_pressed,
            }
        }
    }

    /// The colour of the tab's icon: the brand's on a selected Underline tab.
    fn icon(self, theme: &FluentTheme) -> Hsla {
        if self.is_selected() && self.appearance == DocumentTabsAppearance::Underline {
            self.brand(theme)
        } else {
            self.text(theme)
        }
    }

    /// The brand colour, or the text's where the tab is filled with the
    /// highlight colour in high contrast.
    fn brand(self, theme: &FluentTheme) -> Hsla {
        let c = &theme.colors;
        let is_filled = self.state != State::Rest
            && !(self.is_selected() && self.appearance == DocumentTabsAppearance::Connected);
        if self.theme == FluentAppearance::HighContrast && is_filled {
            return self.text(theme);
        }
        match self.state {
            State::Rest => c.compound_brand_foreground_1,
            State::Hover => c.compound_brand_foreground_1_hover,
            State::Pressed => c.compound_brand_foreground_1_pressed,
        }
    }
}

fn center(capture: &Capture, rect: Option<Rect>) -> Result<Rgba<u8>> {
    let rect = rect.context("the mark is not in the picture")?;
    capture
        .pixel(rect.x + rect.width / 2., rect.y + rect.height / 2.)
        .context("the mark is outside the picture")
}

fn ensure_near(name: &str, painted: Rgba<u8>, expected: Hsla) -> Result<()> {
    let expected = rgba8(expected);
    let is_near = (painted.0.iter().zip(expected.0)).all(|(a, b)| a.abs_diff(b) <= 1);
    ensure!(is_near, "the {name} is {painted:?}, not {expected:?}");
    Ok(())
}

fn unsaved_dots_have_the_brand_color_unless_told_to_have_the_texts() {
    let harness = &mut Harness::new().expect("the harness starts");
    for brand in [None, Some(true), Some(false)] {
        let marks = Marks { brand, ..UNSAVED };
        let connected = &[DocumentTabsAppearance::Connected];
        in_every_state(harness, connected, marks, |_, capture, theme, case| {
            let dot = center(capture, capture.element(part::unsaved(case.tab)))?;
            let expected = if brand == Some(false) {
                case.text(theme)
            } else {
                case.brand(theme)
            };
            ensure_near("dot", dot, expected)?;
            // Whatever its colour, it shows on the tab.
            let tab = capture
                .element(part::tab(case.tab))
                .context("the tab is not in the picture")?;
            let fill = capture
                .pixel(tab.x + tab.width / 2., tab.bottom() - 4.5)
                .context("the tab is outside the picture")?;
            ensure!(dot != fill, "the dot has the tab's fill, {fill:?}");
            Ok(())
        });
    }
}

/// With and without a close button, to the pixel.
fn an_underline_tab_looks_the_same_with_unsaved_changes() {
    let harness = &mut Harness::new().expect("the harness starts");
    let underline = &[DocumentTabsAppearance::Underline];
    for is_closable in [false, true] {
        for brand in [None, Some(false)] {
            let modified = Marks {
                is_closable,
                brand,
                ..UNSAVED
            };
            let saved = Marks {
                is_modified: false,
                ..modified
            };
            in_every_state(harness, underline, modified, |harness, capture, _, case| {
                let saved = draw(harness, saved, case)?;
                ensure!(
                    capture.image == saved.image,
                    "unsaved changes show in the picture"
                );
                Ok(())
            });
        }
    }
}

fn a_status_icon_has_the_color_of_the_tabs_icon() {
    let harness = &mut Harness::new().expect("the harness starts");
    in_every_state(harness, &BOTH, UNSAVED, |_, capture, theme, case| {
        let icon = center(
            capture,
            capture.element_within(part::tab(case.tab), part::STATUS_ICON),
        )?;
        ensure_near("status icon", icon, case.icon(theme))
    });
}

fn a_status_icon_keeps_a_color_of_its_own_except_in_high_contrast() {
    let harness = &mut Harness::new().expect("the harness starts");
    let marks = Marks {
        color: Some(own()),
        ..UNSAVED
    };
    in_every_state(harness, &BOTH, marks, |_, capture, theme, case| {
        let icon = center(
            capture,
            capture.element_within(part::tab(case.tab), part::STATUS_ICON),
        )?;
        let expected = if case.theme == FluentAppearance::HighContrast {
            case.icon(theme)
        } else {
            own()
        };
        ensure_near("status icon", icon, expected)
    });
}

/// A panel whose status icon is a filled circle, in a colour of its own if it
/// has one.
struct Marked {
    color: Option<Hsla>,
    focus: FocusHandle,
}

impl Panel for Marked {
    fn panel_name(&self) -> &'static str {
        "marked"
    }
}

impl DockPanel for Marked {
    fn title(&self, _: &App) -> SharedString {
        "Q3 budget".into()
    }

    fn status_icon(&self, _: &App) -> Option<(Icon, SharedString)> {
        let icon = Icon::new(IconName::Circle12Filled);
        let icon = match self.color {
            Some(color) => icon.with_color(color),
            None => icon,
        };
        Some((icon, "Read-only".into()))
    }
}

impl EventEmitter<PanelEvent> for Marked {}

impl Focusable for Marked {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Marked {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().track_focus(&self.focus).size_full()
    }
}

/// Two docked panels, the first shown, with the pointer in the case's state on
/// one. Returns the colour at the centre of that tab's status icon.
fn docked_icon(harness: &mut Harness, color: Option<Hsla>, case: Case) -> Result<Rgba<u8>> {
    let ids = Rc::new(RefCell::new(Vec::new()));
    harness.session(
        Spec::new().theme(case.theme).viewport(480., 200.),
        {
            let ids = ids.clone();
            move |window, cx| {
                let area = window.use_keyed_state("area", cx, |window, cx| {
                    let mut area = dock::dock_area("area", None, window, cx);
                    let mut tabs = DockLayout::tabs();
                    for _ in TABS {
                        let panel = cx.new(|cx| Marked {
                            color,
                            focus: cx.focus_handle(),
                        });
                        ids.borrow_mut().push(panel.entity_id().as_u64());
                        tabs = tabs.panel_view(dock::panel(panel), cx);
                    }
                    area.set_center(tabs, window, cx);
                    area
                });
                div().w(px(440.)).h(px(160.)).child(area)
            }
        },
        |session| {
            let at = usize::from(!case.is_selected());
            let tab = (dock::part::TAB, ids.borrow()[at]);
            match case.state {
                State::Rest => {}
                State::Hover => session.hover(&Target::element(tab))?,
                State::Pressed => session.press(&Target::element(tab))?,
            }
            let capture = session.capture()?;
            center(&capture, capture.element_within(tab, part::STATUS_ICON))
        },
    )
}

fn a_docked_tabs_status_icon_has_the_colors_of_a_document_tabs() {
    let harness = &mut Harness::new().expect("the harness starts");
    for &(theme, ..) in APPEARANCES.iter() {
        let tokens = harness.with_theme(theme, |theme, _| theme.clone());
        for (color, tab) in [None, Some(own())]
            .into_iter()
            .flat_map(|color| TABS.map(|tab| (color, tab)))
        {
            for state in [State::Rest, State::Hover, State::Pressed] {
                let case = Case {
                    theme,
                    appearance: DocumentTabsAppearance::Underline,
                    tab,
                    state,
                };
                let expected = color
                    .filter(|_| theme != FluentAppearance::HighContrast)
                    .unwrap_or_else(|| case.icon(&tokens));
                let checked = docked_icon(harness, color, case)
                    .and_then(|icon| ensure_near("status icon", icon, expected));
                if let Err(error) = checked {
                    panic!("{case:?}, {color:?}: {error:#}");
                }
            }
        }
    }
}

fn main() -> std::process::ExitCode {
    fluent_snapshot::runner::main(fluent_snapshot::capture_tests![
        unsaved_dots_have_the_brand_color_unless_told_to_have_the_texts,
        an_underline_tab_looks_the_same_with_unsaved_changes,
        a_status_icon_has_the_color_of_the_tabs_icon,
        a_status_icon_keeps_a_color_of_its_own_except_in_high_contrast,
        a_docked_tabs_status_icon_has_the_colors_of_a_document_tabs,
    ])
}
