//! The DocumentTabs page: Connected and Underline document tab strips, pinned
//! and unsaved states, scrolling overflow, all-tabs menu, drag insertion line
//! and tall title-bar placement.

use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::component::layout::Space;
use gpui_fluent_ui::component::{
    DocumentTab, DocumentTabs, DocumentTabsAppearance, DocumentTabsState, FluentSize, MenuItem,
    MenuList, Sizable as _, TITLE_BAR_HEIGHT, TITLE_BAR_TALL_HEIGHT, TitleBar,
};
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    ScrollHandle, Styled as _, Window, div, prelude::FluentBuilder as _,
};

use crate::case::{Case, State, Support};
use crate::example;
use crate::layout::desktop::{
    DOCUMENT_TABS_DRAG_HEIGHT, DOCUMENT_TABS_MENU_ROOM, DOCUMENT_TABS_SPECIMEN_OVERFLOW_WIDTH,
    DOCUMENT_TABS_SPECIMEN_STRIP_WIDTH, DOCUMENT_TABS_TITLE_BAR_WIDTH, DOCUMENT_TABS_WIDTH,
};
use crate::pages::{Frame, Isolation, Page};
use crate::specimen;

pub static PAGE: Page = Page::desktop(
    "documenttabs",
    "Document tabs",
    cases,
    |_, cx| cx.new(|_| DocumentTabsPage::new(None)).into(),
    |case, _, cx| Some(isolated(find(case)?, cx)),
    isolate,
);

const DRIVEN_BY_SESSION: &str = "this state is driven by pointer or keyboard input in the \
     approved-image suite's session; the gallery page shows live strips instead";

/// Which specimen a case builds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    ConnectedStrip,
    ConnectedUnsaved,
    ConnectedPinnedCompact,
    ConnectedDrag,
    UnderlineStrip,
    UnderlineUnsaved,
    UnderlinePinnedCompact,
    Overflow,
    AllTabsOpen,
    InTitleBar,
    InTitleBarStandard,
    ConnectedMarks,
    UnderlineMarks,
}

/// One case: its name's segments after `documenttabs`, its interaction state
/// and the scene it renders.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spec {
    pub size: Option<FluentSize>,
    pub group: &'static str,
    pub variant: &'static str,
    pub state_seg: &'static str,
    pub state: State,
    pub scene: Scene,
    pub session_driven: bool,
}

const fn med(
    group: &'static str,
    variant: &'static str,
    state_seg: &'static str,
    state: State,
    scene: Scene,
    session_driven: bool,
) -> Spec {
    Spec {
        size: None,
        group,
        variant,
        state_seg,
        state,
        scene,
        session_driven,
    }
}

const fn small(
    group: &'static str,
    variant: &'static str,
    state_seg: &'static str,
    state: State,
    scene: Scene,
    session_driven: bool,
) -> Spec {
    Spec {
        size: Some(FluentSize::Small),
        group,
        variant,
        state_seg,
        state,
        scene,
        session_driven,
    }
}

const SPECS: &[Spec] = &[
    // Connected appearance
    med(
        "connected",
        "strip",
        "rest",
        State::Rest,
        Scene::ConnectedStrip,
        false,
    ),
    med(
        "connected",
        "tab",
        "hover",
        State::Hover,
        Scene::ConnectedStrip,
        true,
    ),
    med(
        "connected",
        "tab",
        "pressed",
        State::Pressed,
        Scene::ConnectedStrip,
        true,
    ),
    med(
        "connected",
        "tab",
        "focus",
        State::Focus,
        Scene::ConnectedStrip,
        true,
    ),
    med(
        "connected",
        "close",
        "hover",
        State::Hover,
        Scene::ConnectedStrip,
        true,
    ),
    med(
        "connected",
        "close",
        "pressed",
        State::Pressed,
        Scene::ConnectedStrip,
        true,
    ),
    med(
        "connected",
        "unsaved",
        "rest",
        State::Rest,
        Scene::ConnectedUnsaved,
        false,
    ),
    med(
        "connected",
        "unsaved",
        "hover",
        State::Hover,
        Scene::ConnectedUnsaved,
        true,
    ),
    med(
        "connected",
        "pinned",
        "compact",
        State::Rest,
        Scene::ConnectedPinnedCompact,
        false,
    ),
    med(
        "connected",
        "drag",
        "reordering",
        State::Rest,
        Scene::ConnectedDrag,
        true,
    ),
    // Underline appearance
    med(
        "underline",
        "strip",
        "rest",
        State::Rest,
        Scene::UnderlineStrip,
        false,
    ),
    med(
        "underline",
        "tab",
        "hover",
        State::Hover,
        Scene::UnderlineStrip,
        true,
    ),
    med(
        "underline",
        "tab",
        "pressed",
        State::Pressed,
        Scene::UnderlineStrip,
        true,
    ),
    med(
        "underline",
        "tab",
        "focus",
        State::Focus,
        Scene::UnderlineStrip,
        true,
    ),
    med(
        "underline",
        "close",
        "hover",
        State::Hover,
        Scene::UnderlineStrip,
        true,
    ),
    med(
        "underline",
        "unsaved",
        "rest",
        State::Rest,
        Scene::UnderlineUnsaved,
        false,
    ),
    med(
        "underline",
        "unsaved",
        "hover",
        State::Hover,
        Scene::UnderlineUnsaved,
        true,
    ),
    med(
        "underline",
        "pinned",
        "compact",
        State::Rest,
        Scene::UnderlinePinnedCompact,
        false,
    ),
    // Overflow & all-tabs menu
    med(
        "overflow",
        "scroll",
        "rest",
        State::Rest,
        Scene::Overflow,
        false,
    ),
    med(
        "overflow",
        "scroll",
        "scrolled",
        State::Rest,
        Scene::Overflow,
        true,
    ),
    med(
        "overflow",
        "all-tabs",
        "open",
        State::Rest,
        Scene::AllTabsOpen,
        true,
    ),
    // Title bar placement
    med(
        "title-bar",
        "connected",
        "rest",
        State::Rest,
        Scene::InTitleBar,
        false,
    ),
    // Small tier
    small(
        "connected",
        "strip",
        "rest",
        State::Rest,
        Scene::ConnectedStrip,
        false,
    ),
    small(
        "connected",
        "tab",
        "focus",
        State::Focus,
        Scene::ConnectedStrip,
        true,
    ),
    small(
        "connected",
        "pinned",
        "compact",
        State::Rest,
        Scene::ConnectedPinnedCompact,
        false,
    ),
    small(
        "underline",
        "strip",
        "rest",
        State::Rest,
        Scene::UnderlineStrip,
        false,
    ),
    small(
        "underline",
        "tab",
        "focus",
        State::Focus,
        Scene::UnderlineStrip,
        true,
    ),
    small(
        "overflow",
        "all-tabs",
        "open",
        State::Rest,
        Scene::AllTabsOpen,
        true,
    ),
    small(
        "title-bar",
        "connected",
        "rest",
        State::Rest,
        Scene::InTitleBarStandard,
        false,
    ),
    small(
        "title-bar-tall",
        "connected",
        "rest",
        State::Rest,
        Scene::InTitleBar,
        false,
    ),
    // Coloured lines, status icons and brand unsaved marks
    med(
        "connected",
        "marks",
        "rest",
        State::Rest,
        Scene::ConnectedMarks,
        false,
    ),
    med(
        "connected",
        "marks",
        "hover",
        State::Hover,
        Scene::ConnectedMarks,
        true,
    ),
    med(
        "connected",
        "marks",
        "pressed",
        State::Pressed,
        Scene::ConnectedMarks,
        true,
    ),
    med(
        "connected",
        "marks",
        "focus",
        State::Focus,
        Scene::ConnectedMarks,
        true,
    ),
    med(
        "underline",
        "marks",
        "rest",
        State::Rest,
        Scene::UnderlineMarks,
        false,
    ),
    med(
        "underline",
        "marks",
        "hover",
        State::Hover,
        Scene::UnderlineMarks,
        true,
    ),
    med(
        "underline",
        "marks",
        "pressed",
        State::Pressed,
        Scene::UnderlineMarks,
        true,
    ),
    med(
        "underline",
        "marks",
        "focus",
        State::Focus,
        Scene::UnderlineMarks,
        true,
    ),
    med(
        "connected",
        "marks",
        "reordering",
        State::Rest,
        Scene::ConnectedMarks,
        true,
    ),
    small(
        "connected",
        "marks",
        "rest",
        State::Rest,
        Scene::ConnectedMarks,
        false,
    ),
    small(
        "underline",
        "marks",
        "rest",
        State::Rest,
        Scene::UnderlineMarks,
        false,
    ),
];

impl Spec {
    fn support(self) -> Support {
        if self.session_driven {
            Support::Unsupported(DRIVEN_BY_SESSION)
        } else {
            self.state.support()
        }
    }

    fn case(self) -> Case {
        match self.size {
            Some(FluentSize::Small) => Case::new(
                &[PAGE.slug, "small", self.group, self.variant, self.state_seg],
                self.state,
                self.support(),
            ),
            _ => Case::new(
                &[PAGE.slug, self.group, self.variant, self.state_seg],
                self.state,
                self.support(),
            ),
        }
    }
}

fn cases() -> Vec<Case> {
    SPECS.iter().map(|spec| spec.case()).collect()
}

/// Finds the spec for `case`, for the gallery and the picture module.
pub fn find(case: &Case) -> Option<Spec> {
    SPECS.iter().copied().find(|spec| spec.case() == *case)
}

fn render_scene(
    scene: Scene,
    size: Option<FluentSize>,
    id: &'static str,
    isolated_window: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = window
        .use_keyed_state(format!("doc-tabs-state-{id}"), cx, |_, cx| {
            cx.new(DocumentTabsState::new)
        })
        .read(cx)
        .clone();
    let sized = |strip: DocumentTabs| match size {
        Some(size) => strip.with_size(size),
        None => strip,
    };

    let ctx_menu = |tab: &DocumentTab, _: &mut Window, _: &mut App| {
        MenuList::new()
            .entry(MenuItem::new("close", "Close"))
            .entry(MenuItem::new(
                "pin",
                if tab.is_pinned() { "Unpin" } else { "Pin" },
            ))
    };

    match scene {
        Scene::ConnectedStrip => div()
            .w(DOCUMENT_TABS_SPECIMEN_STRIP_WIDTH)
            .max_w_full()
            .child(
                sized(DocumentTabs::new(id, &state))
                    .with_appearance(DocumentTabsAppearance::Connected)
                    .tab(
                        DocumentTab::new("roadmap", "Team roadmap")
                            .icon(IconName::Board)
                            .pinned(true),
                    )
                    .tab(DocumentTab::new("budget", "Q3 budget").icon(IconName::DataBarVertical))
                    .tab(DocumentTab::new("invoice", "Invoice 1042").icon(IconName::Document))
                    .tab(DocumentTab::new("photos", "Holiday photos").icon(IconName::Image))
                    .selected_value("budget")
                    .on_select(|_, _, _| {})
                    .on_close(|_, _, _| {})
                    .on_new_tab(|_, _, _| {})
                    .context_menu(ctx_menu)
                    .all_tabs_menu(true),
            )
            .into_any_element(),

        Scene::ConnectedUnsaved => div()
            .w(DOCUMENT_TABS_WIDTH)
            .max_w_full()
            .child(
                DocumentTabs::new(id, &state)
                    .with_appearance(DocumentTabsAppearance::Connected)
                    .tab(DocumentTab::new("roadmap", "Team roadmap").icon(IconName::Board))
                    .tab(
                        DocumentTab::new("budget", "Q3 budget")
                            .icon(IconName::DataBarVertical)
                            .modified(true),
                    )
                    .tab(
                        DocumentTab::new("invoice", "Invoice 1042")
                            .icon(IconName::Document)
                            .modified(true),
                    )
                    .selected_value("budget")
                    .on_select(|_, _, _| {})
                    .on_close(|_, _, _| {})
                    .on_new_tab(|_, _, _| {}),
            )
            .into_any_element(),

        Scene::ConnectedPinnedCompact => div()
            .w(DOCUMENT_TABS_WIDTH)
            .max_w_full()
            .child(
                sized(DocumentTabs::new(id, &state))
                    .with_appearance(DocumentTabsAppearance::Connected)
                    .compact_pinned(true)
                    .tab(
                        DocumentTab::new("overview", "Overview")
                            .icon(IconName::Home)
                            .pinned(true),
                    )
                    .tab(
                        DocumentTab::new("schedule", "Schedule")
                            .icon(IconName::CalendarLtr)
                            .pinned(true),
                    )
                    .tab(DocumentTab::new("budget", "Q3 budget").icon(IconName::DataBarVertical))
                    .tab(DocumentTab::new("photos", "Holiday photos").icon(IconName::Image))
                    .selected_value("budget")
                    .on_select(|_, _, _| {})
                    .on_close(|_, _, _| {})
                    .on_new_tab(|_, _, _| {}),
            )
            .into_any_element(),

        Scene::ConnectedDrag => div()
            .w(DOCUMENT_TABS_WIDTH)
            .h(DOCUMENT_TABS_DRAG_HEIGHT)
            .max_w_full()
            .child(
                DocumentTabs::new(id, &state)
                    .with_appearance(DocumentTabsAppearance::Connected)
                    .tab(DocumentTab::new("budget", "Q3 budget").icon(IconName::DataBarVertical))
                    .tab(DocumentTab::new("invoice", "Invoice 1042").icon(IconName::Document))
                    .tab(DocumentTab::new("photos", "Holiday photos").icon(IconName::Image))
                    .selected_value("budget")
                    .on_select(|_, _, _| {})
                    .on_close(|_, _, _| {})
                    .on_reorder(|_, _, _| {}),
            )
            .into_any_element(),

        Scene::UnderlineStrip => div()
            .w(DOCUMENT_TABS_SPECIMEN_STRIP_WIDTH)
            .max_w_full()
            .child(
                sized(DocumentTabs::new(id, &state))
                    .with_appearance(DocumentTabsAppearance::Underline)
                    .tab(
                        DocumentTab::new("roadmap", "Team roadmap")
                            .icon(IconName::Board)
                            .pinned(true),
                    )
                    .tab(DocumentTab::new("budget", "Q3 budget").icon(IconName::DataBarVertical))
                    .tab(DocumentTab::new("invoice", "Invoice 1042").icon(IconName::Document))
                    .tab(DocumentTab::new("photos", "Holiday photos").icon(IconName::Image))
                    .selected_value("budget")
                    .on_select(|_, _, _| {})
                    .on_close(|_, _, _| {})
                    .on_new_tab(|_, _, _| {})
                    .all_tabs_menu(true),
            )
            .into_any_element(),

        Scene::UnderlineUnsaved => div()
            .w(DOCUMENT_TABS_WIDTH)
            .max_w_full()
            .child(
                DocumentTabs::new(id, &state)
                    .with_appearance(DocumentTabsAppearance::Underline)
                    .tab(DocumentTab::new("roadmap", "Team roadmap").icon(IconName::Board))
                    .tab(
                        DocumentTab::new("budget", "Q3 budget")
                            .icon(IconName::DataBarVertical)
                            .modified(true),
                    )
                    .tab(
                        DocumentTab::new("invoice", "Invoice 1042")
                            .icon(IconName::Document)
                            .modified(true),
                    )
                    .selected_value("budget")
                    .on_select(|_, _, _| {})
                    .on_close(|_, _, _| {}),
            )
            .into_any_element(),

        Scene::UnderlinePinnedCompact => div()
            .w(DOCUMENT_TABS_WIDTH)
            .max_w_full()
            .child(
                DocumentTabs::new(id, &state)
                    .with_appearance(DocumentTabsAppearance::Underline)
                    .compact_pinned(true)
                    .tab(
                        DocumentTab::new("overview", "Overview")
                            .icon(IconName::Home)
                            .pinned(true),
                    )
                    .tab(DocumentTab::new("budget", "Q3 budget").icon(IconName::DataBarVertical))
                    .tab(DocumentTab::new("photos", "Holiday photos").icon(IconName::Image))
                    .selected_value("budget")
                    .on_select(|_, _, _| {})
                    .on_close(|_, _, _| {}),
            )
            .into_any_element(),

        Scene::Overflow => div()
            .w(DOCUMENT_TABS_SPECIMEN_OVERFLOW_WIDTH)
            .max_w_full()
            .child(
                DocumentTabs::new(id, &state)
                    .with_appearance(DocumentTabsAppearance::Connected)
                    .tab(DocumentTab::new("doc1", "Team roadmap").icon(IconName::Board))
                    .tab(
                        DocumentTab::new("doc2", "Q3 budget")
                            .icon(IconName::DataBarVertical)
                            .modified(true),
                    )
                    .tab(DocumentTab::new("doc3", "Invoice 1042").icon(IconName::Document))
                    .tab(DocumentTab::new("doc4", "Holiday photos").icon(IconName::Image))
                    .tab(DocumentTab::new("doc5", "Design review").icon(IconName::SlideLayout))
                    .tab(DocumentTab::new("doc6", "Travel itinerary").icon(IconName::CalendarLtr))
                    .selected_value("doc1")
                    .on_select(|_, _, _| {})
                    .on_close(|_, _, _| {})
                    .on_new_tab(|_, _, _| {})
                    .all_tabs_menu(true),
            )
            .into_any_element(),

        Scene::AllTabsOpen => div()
            .w(DOCUMENT_TABS_MENU_ROOM.width)
            .h(DOCUMENT_TABS_MENU_ROOM.height)
            .max_w_full()
            .child(
                div().w(DOCUMENT_TABS_WIDTH).max_w_full().child(
                    sized(DocumentTabs::new(id, &state))
                        .with_appearance(DocumentTabsAppearance::Connected)
                        .tab(
                            DocumentTab::new("roadmap", "Team roadmap")
                                .icon(IconName::Board)
                                .pinned(true),
                        )
                        .tab(
                            DocumentTab::new("budget", "Q3 budget")
                                .icon(IconName::DataBarVertical)
                                .modified(true),
                        )
                        .tab(DocumentTab::new("invoice", "Invoice 1042").icon(IconName::Document))
                        .selected_value("budget")
                        .on_select(|_, _, _| {})
                        .on_close(|_, _, _| {})
                        .on_new_tab(|_, _, _| {})
                        .all_tabs_menu(true),
                ),
            )
            .into_any_element(),

        Scene::ConnectedMarks | Scene::UnderlineMarks => {
            let colors = &cx.fluent().colors;
            let (home, work) = (
                colors.palette_teal_border_active,
                colors.palette_berry_border_active,
            );
            // Room under the strip for the lifted preview of a dragged tab.
            div()
                .w(DOCUMENT_TABS_SPECIMEN_STRIP_WIDTH)
                .when(isolated_window, |this| this.h(DOCUMENT_TABS_DRAG_HEIGHT))
                .max_w_full()
                .child(
                    sized(DocumentTabs::new(id, &state))
                        .with_appearance(if scene == Scene::ConnectedMarks {
                            DocumentTabsAppearance::Connected
                        } else {
                            DocumentTabsAppearance::Underline
                        })
                        .brand_unsaved_marks(true)
                        .tab(
                            DocumentTab::new("overview", "Overview")
                                .icon(IconName::Home)
                                .pinned(true)
                                .compact(true)
                                .color_line(home, "Home"),
                        )
                        .tab(
                            DocumentTab::new("budget", "Q3 budget")
                                .icon(IconName::DataBarVertical)
                                .modified(true)
                                .color_line(work, "Work")
                                .status_icon(IconName::LockClosed, "Read-only"),
                        )
                        .tab(
                            DocumentTab::new("invoice", "Invoice 1042")
                                .icon(IconName::Document)
                                .modified(true)
                                .color_line(work, "Work"),
                        )
                        .tab(
                            DocumentTab::new("photos", "Holiday photos")
                                .icon(IconName::Image)
                                .color_line(home, "Home")
                                .status_icon(IconName::LockClosed, "Read-only"),
                        )
                        .selected_value("budget")
                        .on_select(|_, _, _| {})
                        .on_close(|_, _, _| {})
                        .on_reorder(|_, _, _| {}),
                )
                .into_any_element()
        }

        Scene::InTitleBar | Scene::InTitleBarStandard => {
            let tall = scene == Scene::InTitleBar;
            let theme = cx.fluent();
            let bg = theme.colors.neutral_background_3;
            let strip = sized(DocumentTabs::new(id, &state))
                .in_title_bar()
                .tab(
                    DocumentTab::new("roadmap", "Team roadmap")
                        .icon(IconName::Board)
                        .pinned(true),
                )
                .tab(
                    DocumentTab::new("budget", "Q3 budget")
                        .icon(IconName::DataBarVertical)
                        .modified(true),
                )
                .tab(DocumentTab::new("invoice", "Invoice 1042").icon(IconName::Document))
                .selected_value("budget")
                .on_select(|_, _, _| {})
                .on_close(|_, _, _| {})
                .on_new_tab(|_, _, _| {})
                .all_tabs_menu(true);

            if isolated_window {
                // Isolated case renders a real TitleBar (standard 32px or tall 48px).
                let bar = if tall {
                    TitleBar::new().tall()
                } else {
                    TitleBar::new()
                };
                div()
                    .w(DOCUMENT_TABS_TITLE_BAR_WIDTH)
                    .child(bar.bg(bg).child(strip))
                    .into_any_element()
            } else {
                // Inside the gallery shell, avoid mounting a second
                // `"fluent-title-bar"` element id.
                div()
                    .w(DOCUMENT_TABS_WIDTH)
                    .max_w_full()
                    .h(if tall {
                        TITLE_BAR_TALL_HEIGHT
                    } else {
                        TITLE_BAR_HEIGHT
                    })
                    .pl(Space::L)
                    .pr(Space::S)
                    .bg(bg)
                    .rounded_tl(theme.radius.xlarge)
                    .rounded_tr(theme.radius.xlarge)
                    .flex()
                    .items_end()
                    .child(strip)
                    .into_any_element()
            }
        }
    }
}

fn isolated(spec: Spec, cx: &mut App) -> AnyView {
    cx.new(|_| DocumentTabsPage::new(Some(spec))).into()
}

fn isolate(case: &Case, _: &mut Window, cx: &mut App) -> Option<Isolation> {
    let spec = find(case).filter(|_| case.is_supported())?;
    Some(Isolation {
        view: isolated(spec, cx),
        frame: Frame::Fit,
        keyboard_focus: spec.state == State::Focus,
    })
}

struct DocumentTabsPage {
    isolated: Option<Spec>,
    scroll: ScrollHandle,
}

impl DocumentTabsPage {
    fn new(isolated: Option<Spec>) -> Self {
        Self {
            isolated,
            scroll: ScrollHandle::new(),
        }
    }
}

impl Render for DocumentTabsPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(spec) = self.isolated {
            return render_scene(spec.scene, spec.size, "isolated-doc-tabs", true, window, cx);
        }

        let header = specimen::page_header(
            PAGE.label,
            "Use connected tabs in a title bar and underlined tabs in a pane to switch between \
             open documents.",
        )
        .examples([
            example!(lead, documenttabs::lead(window, cx)),
            example!("Underline (in a pane)", documenttabs::underline(window, cx)),
            example!(
                "Compact pinned and overflow",
                documenttabs::overflow(window, cx)
            ),
            example!(
                "Always-visible close buttons",
                documenttabs::always_show_close(window, cx)
            ),
            example!("Small", documenttabs::small(window, cx)),
            example!(
                "Coloured lines, status icons and brand unsaved marks",
                documenttabs::marks(window, cx)
            ),
        ]);

        let groups = [
            specimen::figure(
                "Connected",
                render_scene(
                    Scene::ConnectedStrip,
                    None,
                    "fig-connected",
                    false,
                    window,
                    cx,
                ),
            ),
            specimen::figure(
                "Connected (small)",
                render_scene(
                    Scene::ConnectedStrip,
                    Some(FluentSize::Small),
                    "fig-connected-small",
                    false,
                    window,
                    cx,
                ),
            ),
            specimen::figure(
                "Underline",
                render_scene(
                    Scene::UnderlineStrip,
                    None,
                    "fig-underline",
                    false,
                    window,
                    cx,
                ),
            ),
            specimen::figure(
                "Unsaved and compact pinned",
                gpui_fluent_ui::component::layout::stack(
                    gpui_fluent_ui::component::layout::Space::S,
                )
                .w_full()
                .child(render_scene(
                    Scene::ConnectedUnsaved,
                    None,
                    "fig-unsaved",
                    false,
                    window,
                    cx,
                ))
                .child(render_scene(
                    Scene::ConnectedPinnedCompact,
                    None,
                    "fig-compact-pinned",
                    false,
                    window,
                    cx,
                )),
            ),
            specimen::figure(
                "Overflow",
                render_scene(Scene::Overflow, None, "fig-overflow", false, window, cx),
            ),
            specimen::figure(
                "In a tall title bar",
                render_scene(Scene::InTitleBar, None, "fig-title-bar", false, window, cx),
            ),
            specimen::figure(
                "Small in a standard title bar",
                render_scene(
                    Scene::InTitleBarStandard,
                    Some(FluentSize::Small),
                    "fig-title-bar-small",
                    false,
                    window,
                    cx,
                ),
            ),
            specimen::figure(
                "Coloured lines, status icons and brand unsaved marks",
                gpui_fluent_ui::component::layout::stack(Space::S)
                    .w_full()
                    .child(render_scene(
                        Scene::ConnectedMarks,
                        None,
                        "fig-marks",
                        false,
                        window,
                        cx,
                    ))
                    .child(render_scene(
                        Scene::UnderlineMarks,
                        None,
                        "fig-marks-underline",
                        false,
                        window,
                        cx,
                    )),
            ),
        ];

        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
