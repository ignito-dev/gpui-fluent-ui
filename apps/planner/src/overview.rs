//! Show project progress alongside task counts. In demo mode, share the
//! available width with the team workload chart on large screens.
//! Pair every chart with text so the data is legible in high contrast.

use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::base::{TestSupportExt as _, h_flex, v_flex};
use gpui_fluent_ui::component::chart::plot::shape::BarAlignment;
use gpui_fluent_ui::component::chart::{BarChart, Legend, LegendItem, series_fill};
use gpui_fluent_ui::component::layout::{
    Grid, GridLines, Page, Section, SizeClass, Span, region_width,
};
use gpui_fluent_ui::component::{
    AvatarGroup, AvatarGroupItem, AvatarGroupLayout, AvatarSize, Badge, BadgeAppearance,
    BadgeColor, BadgeSize, Button, CardHeader, ContextMenu, Icon, MenuItem, MenuList, Persona,
    PersonaSize, PersonaTextAlignment, ProgressBar, ProgressBarColor, Text, TextRole, TextTone,
    Toast, ToastIntent,
};
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{
    AnyElement, App, Background, Context, Corners, ElementId, Entity, EventEmitter,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, ScrollHandle, SharedString,
    Styled as _, Window, div, prelude::FluentBuilder as _,
};
use planner_core::{
    Document, ModelError, Project, ProjectId, ProjectProgress, Status, WorkspaceMode,
};

use crate::form::EmptyState;
use crate::labels;
use crate::layout::{self, PERSON_WIDTH};
use crate::metrics::Space;
use crate::route::{Request, Route, Scope};
use crate::store::Store;
use crate::surface;
use gpui_fluent_ui::component::datepicker::default_format_date as format_date;
use gpui_fluent_ui::component::layout::Space as Step;

/// Element ids a test finds the screen's parts by.
pub mod id {
    pub const SCREEN: &str = "overview";
    pub const NO_PROJECTS: &str = "no-projects";
    pub const NEW_PROJECT: &str = "overview-new-project";
    pub const WORKLOAD: &str = "workload";
    /// The four counts at the top of the page.
    pub const SUMMARY: &str = "summary";
    /// The grid the projects and the workload are on.
    pub const SECTIONS: &str = "overview-sections";
    /// The grid the projects' cards are on.
    pub const PROJECTS: &str = "projects";
    /// One of them: `summary/<the value of the route it opens>`.
    pub const COUNT: &str = "summary";
    /// A project's card: `("project-card", id)`.
    pub const CARD: &str = "project-card";
    /// A project card's context menu: `("project-card-menu", id)`.
    pub const CARD_MENU: &str = "project-card-menu";
    /// Items of a project card's context menu.
    pub mod menu {
        pub const OPEN: &str = "project-menu-open";
        pub const ARCHIVE: &str = "project-menu-archive";
        pub const DELETE: &str = "project-menu-delete";
    }
    /// A person's workload: `("person-workload", id)`.
    pub const PERSON: &str = "person-workload";
    /// Inside a count: its label and its glyph.
    pub const LABEL: &str = "label";
    pub const ICON: &str = "icon";
    /// Inside a project's card: the line of its progress, the bar under it,
    /// and the line of its members.
    pub const PROGRESS: &str = "progress-line";
    pub const TRACK: &str = "progress-track";
    pub const MEMBERS: &str = "members";
    /// Inside the workload: the line over the chart, its legend, a person's
    /// name, and the chart.
    pub const WORKLOAD_LINE: &str = "workload-line";
    pub const LEGEND: &str = "workload-legend";
    pub const NAME: &str = "person-name";
    pub const CHART: &str = "workload-chart-region";
}

/// The element id of the count at the top of the page that opens `scope`.
pub fn count_id(scope: Scope) -> ElementId {
    ElementId::Name(format!("{}/{}", id::COUNT, Route::Tasks(scope).value()).into())
}

/// Places a person's non-zero status counts into the three vertical slots
/// beside their persona: one bar centres on the persona, two sit together
/// beside its two lines, and all three fill the three slots.
fn workload_slots(counts: [usize; 3]) -> [Option<(usize, usize)>; 3] {
    let active: Vec<(usize, usize)> = counts
        .into_iter()
        .enumerate()
        .filter(|(_, count)| *count > 0)
        .collect();
    match active.as_slice() {
        [] => [None, None, None],
        [only] => [None, Some(*only), None],
        [first, second] => [Some(*first), Some(*second), None],
        [first, second, third, ..] => [Some(*first), Some(*second), Some(*third)],
    }
}

/// The statuses of open work, in the order the workload chart draws a
/// person's bars and its legend names them.
const LOAD_SERIES: [Status; 3] = [Status::InProgress, Status::Blocked, Status::NotStarted];

/// The bands of the workload chart one person's row is tall: a bar for each
/// status, and the band of nothing that parts two people.
const LOAD_BANDS: f32 = LOAD_SERIES.len() as f32 + 1.;

/// What a count takes of the grid: two across in a small or a medium
/// region, four across from large up.
fn count_span() -> Span {
    Span::new(2)
        .at_least(SizeClass::Medium, 4)
        .at_least(SizeClass::Large, 3)
}

/// What the projects and the workload each take: the whole page, and half
/// of it each from x-large up, where a half holds two cards.
fn section_span() -> Span {
    Span::FULL.at_least(SizeClass::XLarge, 6)
}

/// What a project's card takes of the projects' grid: one across in a small
/// region, and two across from medium up (four of eight columns in medium,
/// six of twelve in large and in the x-large half-page grid), so project
/// names and member rows never clip at 640px.
fn card_span() -> Span {
    Span::FULL
        .at_least(SizeClass::Medium, 4)
        .at_least(SizeClass::Large, 6)
}

/// One band of the workload chart: how many of one person's open tasks have
/// one status, or the nothing between two people.
struct LoadBar {
    /// What tells the band from every other.
    band: SharedString,
    /// Which of [`LOAD_SERIES`] the bar counts; `None` in the band between
    /// two people.
    series: Option<usize>,
    count: usize,
}

pub struct Overview {
    store: Entity<Store>,
    scroll: ScrollHandle,
}

impl EventEmitter<Request> for Overview {}

/// One of the counts at the top of the page: how many tasks a destination
/// of the navigation holds, and the way there.
struct Count {
    scope: Scope,
    label: &'static str,
    /// What the card is called beside its number: what a press shows.
    shows: &'static str,
    value: usize,
    icon: IconName,
    /// Whether any at all is something to act on: the number is then in the
    /// colour of a problem.
    alarming: bool,
}

/// The fill of each of [`LOAD_SERIES`] in the workload chart and its legend.
///
/// Work under way takes Fluent's shared blue, blocked work takes the danger
/// status colour, and work not started stays a quiet neutral: every bar stays
/// at least three to one against the card and reads apart at a glance without
/// depending on the user's chosen brand colour (which could collide with
/// blocked red). High contrast has no palette hues to tell apart, so there
/// the fills are the library's three chart inks.
fn load_fills(cx: &App) -> [Background; 3] {
    let theme = cx.fluent();
    if theme.appearance.is_high_contrast() {
        return [0, 1, 2].map(|series| series_fill(series, cx));
    }
    let colors = &theme.colors;
    [
        colors.palette_blue_border_active.into(),
        colors.status_danger_background_3.into(),
        colors.neutral_foreground_4.into(),
    ]
}

impl Overview {
    pub fn new(store: &Entity<Store>, cx: &mut Context<Self>) -> Self {
        cx.observe(store, |_, _, cx| cx.notify()).detach();
        Self {
            store: store.clone(),
            scroll: ScrollHandle::new(),
        }
    }

    fn toggle_archived(&mut self, project: ProjectId, cx: &mut Context<Self>) {
        let result = self.store.update(cx, |store, cx| {
            store.edit(cx, |document, _| {
                let archived = !document
                    .project(project)
                    .ok_or(ModelError::MissingProject(project))?
                    .is_archived();
                document.set_project_archived(project, archived)?;
                let name = document
                    .project(project)
                    .map(|project| project.name().to_owned());
                Ok((archived, name))
            })
        });
        match result {
            Ok((archived, Some(name))) => {
                let verb = if archived { "Archived" } else { "Restored" };
                cx.emit(Request::notify(Toast::new(format!(
                    "{verb} \u{201c}{name}\u{201d}"
                ))));
            }
            Ok((_, None)) => {}
            Err(error) => {
                cx.emit(Request::notify(
                    Toast::new("Could not update project")
                        .body(error.to_string())
                        .with_intent(ToastIntent::Error),
                ));
            }
        }
    }

    fn render_count(&self, count: Count, cx: &Context<Self>) -> impl IntoElement + use<> {
        let space = Space::of(cx);
        let theme = cx.fluent();
        let scope = count.scope;
        let alarming = count.alarming && count.value > 0;
        let glyph = if alarming {
            theme.colors.status_danger_foreground_1
        } else {
            theme.colors.neutral_foreground_3
        };
        surface::card(count_id(scope), cx)
            .accessibility_label(format!(
                "{}: {}. Show {}",
                count.label, count.value, count.shows
            ))
            .on_click(cx.listener(move |_, _, _, cx| {
                cx.emit(Request::Navigate(Route::Tasks(scope)));
            }))
            .child(
                h_flex()
                    .items_start()
                    .justify_between()
                    .gap(space.close)
                    .child(
                        v_flex()
                            .min_w_0()
                            .child(
                                Text::new(count.label)
                                    .with_id(id::LABEL)
                                    .with_role(TextRole::Body1)
                                    .secondary()
                                    .truncate(),
                            )
                            // The number is the card: the largest type on the
                            // page after its title, and the only part of the
                            // card that is not a caption.
                            .child(
                                Text::new(count.value.to_string())
                                    .with_id("value")
                                    .with_role(TextRole::Title1)
                                    .when(alarming, |value| value.with_tone(TextTone::Danger)),
                            ),
                    )
                    .child(
                        div()
                            .id(id::ICON)
                            .test_support()
                            .flex_none()
                            .child(Icon::new(count.icon).with_color(glyph)),
                    ),
            )
    }

    fn render_project(
        &self,
        document: &Document,
        project: &Project,
        progress: ProjectProgress,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let space = Space::of(cx);
        let id = project.id();
        let (done, total) = (progress.done(), progress.total());
        let summary = match total {
            0 => "No tasks yet".to_owned(),
            total => format!("{done} of {total} tasks done"),
        };
        let due = match project.due_date() {
            Some(due) => format!("Due {}", format_date(due)),
            None => "No due date".to_owned(),
        };
        let demo = self.store.read(cx).mode() == WorkspaceMode::Demo;
        let members: Vec<_> = project
            .members()
            .iter()
            .filter_map(|member| document.person(*member))
            .collect();
        let finished = total > 0 && done == total;
        let percent = if total == 0 {
            None
        } else {
            Some((progress.fraction() * 100.).round() as usize)
        };

        let archived = project.is_archived();
        let card = surface::card(ElementId::NamedInteger(id::CARD.into(), id.get()), cx)
            .flex_1()
            .min_w_0()
            .accessibility_label(format!("Open {}. {summary}. {due}", project.name()))
            .on_click(cx.listener(move |_, _, _, cx| {
                cx.emit(Request::Navigate(Route::Tasks(Scope::Project(id))));
            }))
            .header(
                CardHeader::new()
                    // As tall as the name and the date beside it: Fluent
                    // centres the two, and a shorter tile would sit off the
                    // four-pixel rows they are on.
                    .image(labels::project_tile("tile", project, AvatarSize::Size36))
                    .header(
                        Text::new(project.name().to_owned())
                            .with_role(TextRole::Body1Strong)
                            .truncate(),
                    )
                    .description(Text::new(due).with_role(TextRole::Caption1).secondary())
                    .when(archived, |header| {
                        header.action(
                            Badge::new("archived")
                                .label("Archived")
                                .with_badge_size(BadgeSize::Medium)
                                .with_appearance(BadgeAppearance::Outline)
                                .with_color(BadgeColor::Informative),
                        )
                    }),
            )
            .child(
                v_flex()
                    // The count at the start and the share at the end, over
                    // the bar that draws both.
                    .child(
                        h_flex()
                            .id(id::PROGRESS)
                            .test_support()
                            .justify_between()
                            .gap(space.close)
                            .child(
                                Text::new(summary)
                                    .with_role(TextRole::Caption1)
                                    .secondary()
                                    .truncate(),
                            )
                            .children(percent.map(|percent| {
                                Text::new(format!("{percent}%"))
                                    .with_id("percent")
                                    .with_role(TextRole::Caption1Strong)
                            })),
                    )
                    .child(
                        // Fluent's bar is two pixels tall: it lies along the
                        // bottom of a track two base units tall, which puts
                        // the caption and the bar together on the rows.
                        v_flex()
                            .id(id::TRACK)
                            .test_support()
                            .h(Step::S)
                            .justify_end()
                            .child(
                                ProgressBar::new("progress")
                                    .value(done as f32)
                                    .max(total.max(1) as f32)
                                    .with_color(if finished {
                                        ProgressBarColor::Success
                                    } else {
                                        ProgressBarColor::Brand
                                    })
                                    .accessibility_label(format!("{} progress", project.name())),
                            ),
                    ),
            )
            .when(demo || progress.overdue() > 0, |card| {
                card.child(
                    h_flex()
                        .id(id::MEMBERS)
                        .test_support()
                        .justify_between()
                        .gap(space.close)
                        .when(demo, |row| {
                            row.child(if members.is_empty() {
                                Text::new("No members")
                                    .with_role(TextRole::Caption1)
                                    .tertiary()
                                    .into_any_element()
                            } else {
                                AvatarGroup::new(ElementId::NamedInteger(
                                    "members-group".into(),
                                    id.get(),
                                ))
                                .with_layout(AvatarGroupLayout::Stack)
                                .with_avatar_size(AvatarSize::Size24)
                                .max_inline_items(4)
                                .accessibility_label(format!("{} members", project.name()))
                                .items(members.iter().map(|person| {
                                    let item = AvatarGroupItem::new()
                                        .name(person.name().to_owned())
                                        .initials(person.initials())
                                        .with_color(labels::avatar_color(person.id()));
                                    match labels::portrait(person.name()) {
                                        Some(portrait) => item.image(portrait),
                                        None => item,
                                    }
                                }))
                                .into_any_element()
                            })
                        })
                        .when(progress.overdue() > 0, |row| {
                            row.child(
                                Badge::new("overdue")
                                    .label(format!("{} overdue", progress.overdue()))
                                    .with_badge_size(BadgeSize::Large)
                                    .with_appearance(BadgeAppearance::Ghost)
                                    .with_color(BadgeColor::Danger)
                                    .px(Step::None),
                            )
                        }),
                )
            });
        let menu = MenuList::new()
            .has_icons(true)
            .entry(
                MenuItem::new(id::menu::OPEN, "Open")
                    .icon(IconName::Open)
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(Request::Navigate(Route::Tasks(Scope::Project(id))));
                    })),
            )
            .entry(
                MenuItem::new(
                    id::menu::ARCHIVE,
                    if archived {
                        "Restore project"
                    } else {
                        "Archive project"
                    },
                )
                .icon(IconName::Archive)
                .on_click(cx.listener(move |overview, _, _, cx| {
                    overview.toggle_archived(id, cx);
                })),
            )
            .divider()
            .entry(
                MenuItem::new(id::menu::DELETE, "Delete project\u{2026}")
                    .icon(IconName::Delete)
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(Request::DeleteProject(id));
                    })),
            );
        ContextMenu::new(ElementId::NamedInteger(id::CARD_MENU.into(), id.get()))
            .w_full()
            .h_full()
            .items_stretch()
            .list(menu)
            .target(card)
    }

    /// The projects: an empty state, or their cards on the grid.
    fn render_projects(
        &self,
        document: &Document,
        overview: &planner_core::Overview,
        cx: &Context<Self>,
    ) -> AnyElement {
        if document.projects().len() == 0 {
            return surface::card(id::NO_PROJECTS, cx)
                .child(
                    EmptyState::new("no-projects-message", "There are no projects yet")
                        .icon(IconName::Folder)
                        .body("A project holds the tasks that belong together.")
                        .action(
                            Button::new(id::NEW_PROJECT)
                                .primary()
                                .icon(IconName::Add)
                                .label("New project")
                                .on_click(cx.listener(|_, _, _, cx| cx.emit(Request::NewProject))),
                        ),
                )
                .into_any_element();
        }
        // Active projects first; archived ones are history.
        let mut ordered: Vec<_> = document.projects().collect();
        ordered.sort_by_key(|project| project.is_archived());
        Grid::new(id::PROJECTS)
            .items(
                card_span(),
                ordered.into_iter().map(|project| {
                    let progress = overview
                        .projects
                        .get(&project.id())
                        .copied()
                        .unwrap_or_default();
                    self.render_project(document, project, progress, cx)
                }),
            )
            .into_any_element()
    }

    /// Everybody's open tasks by status: a legend, and a row for each person
    /// with their bars beside their name.
    fn render_workload(
        &self,
        document: &Document,
        overview: &planner_core::Overview,
        lines: GridLines,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let space = Space::of(cx);
        // The names take whole columns of the page from the card's start,
        // as few as hold a name, and the chart starts on the next column:
        // the split inside the card is a line of the page's grid.
        let padding = surface::padding(cx).pixels();
        let columns = (1..=lines.columns())
            .find(|columns| lines.span_width(*columns) >= padding + PERSON_WIDTH)
            .unwrap_or(1);
        let names = lines.span_width(columns) - padding;
        let chart_start = names + lines.gutter();
        // One chart for everybody, so that every bar is on one scale: the
        // library's bar chart is one series, so a person's three counts are
        // three bars of their own, and a band of nothing parts one person
        // from the next. A row is four bands tall, and the chart lies over
        // the rows' second column, its bars centred in their person's row.
        let people: Vec<_> = document
            .people()
            .map(|person| {
                let load = overview
                    .people
                    .get(&person.id())
                    .copied()
                    .unwrap_or_default();
                (person, load)
            })
            .collect();
        let bars: Vec<LoadBar> = people
            .iter()
            .enumerate()
            .flat_map(|(index, (person, load))| {
                let (id, load) = (person.id(), *load);
                let slots = workload_slots(LOAD_SERIES.map(|status| load.count(status)));
                let counted = slots.into_iter().enumerate().map(move |(slot, entry)| {
                    let (series, count) = match entry {
                        Some((series, count)) => (Some(series), count),
                        None => (None, 0),
                    };
                    LoadBar {
                        band: format!("{id} slot {slot}").into(),
                        series,
                        count,
                    }
                });
                let parting = (index + 1 < people.len()).then(|| LoadBar {
                    band: format!("{id}").into(),
                    series: None,
                    count: 0,
                });
                counted.chain(parting)
            })
            .collect();
        let busiest = bars.iter().map(|bar| bar.count).max().unwrap_or(0);
        let fills = load_fills(cx);
        let described = people
            .iter()
            .map(|(person, load)| {
                let counts: Vec<_> = LOAD_SERIES
                    .into_iter()
                    .map(|status| {
                        format!(
                            "{} {}",
                            load.count(status),
                            labels::status_label(status).to_lowercase()
                        )
                    })
                    .collect();
                format!("{}: {}", person.name(), counts.join(", "))
            })
            .collect::<Vec<_>>()
            .join(". ");
        let band = layout::WORKLOAD_BAND;
        let gap = (band - layout::WORKLOAD_BAR) / band;
        // The chart's box is the rows' less a base unit at the top and the
        // bottom, so that it is on the four-pixel rows itself; its outer
        // padding puts the first bar where a bar centred in its person's row
        // starts, two base units down.
        let inset = Step::Xs.pixels();
        let outer = (band / 2. + (band - layout::WORKLOAD_BAR) / 2. - inset) / band;
        let chart = (busiest > 0).then(|| {
            div()
                .id(id::CHART)
                .test_support()
                .absolute()
                .top(inset)
                .bottom(inset)
                .left(chart_start)
                .right_0()
                .child(
                    BarChart::new(bars)
                        .id("workload-chart")
                        .band(|bar: &LoadBar| bar.band.clone())
                        .value(|bar: &LoadBar| bar.count as f64)
                        .fill(move |bar: &LoadBar, _, _, _| fills[bar.series.unwrap_or(0)])
                        // The count rides the end of its bar; no bar, no
                        // count.
                        .label(|bar: &LoadBar| match bar.count {
                            0 => SharedString::default(),
                            count => count.to_string().into(),
                        })
                        .alignment(BarAlignment::Left)
                        .label_axis(false)
                        .grid(false)
                        .padding_inner(gap)
                        .padding_outer(outer)
                        .corner_radii(Corners::all(cx.fluent().radius.small))
                        // A band of nothing would answer the pointer as a bar
                        // does, and every count is written out already.
                        .interactive(false)
                        .accessibility_label(format!(
                            "Open tasks by person and status. {described}"
                        )),
                )
        });
        surface::card(id::WORKLOAD, cx)
            // Beside the projects, the card ends where their last card does
            // when it is the shorter of the two: one row of the grid, one
            // bottom edge. The projects' cards keep their one height, the
            // height of a card's content, so a taller workload ends lower.
            .flex_1()
            .child(
                v_flex()
                    .gap(space.close)
                    .child(
                        Text::new("Open tasks assigned to each person")
                            .with_id(id::WORKLOAD_LINE)
                            .with_role(TextRole::Body1)
                            .secondary(),
                    )
                    .child(
                        Legend::new(id::LEGEND)
                            .accessibility_label("Statuses")
                            .items(LOAD_SERIES.into_iter().zip(fills).map(|(status, fill)| {
                                LegendItem::new(labels::status_label(status), fill)
                            })),
                    ),
            )
            .child(
                v_flex()
                    .relative()
                    .children(people.iter().map(|(person, load)| {
                        // The total is under the name it belongs to, not in
                        // a column of its own across the card from it. How
                        // many are blocked is a bar of the chart.
                        let summary = match (load.open(), load.overdue()) {
                            (0, _) => "No open tasks".to_owned(),
                            (open, 0) => format!("{open} open"),
                            (open, overdue) => format!("{open} open, {overdue} overdue"),
                        };
                        h_flex()
                            .id(ElementId::NamedInteger(
                                id::PERSON.into(),
                                person.id().get(),
                            ))
                            .test_support()
                            .flex_none()
                            .h(band * LOAD_BANDS)
                            // The name and the line under it are 36 tall,
                            // which centred in the row's 48 is off the
                            // four-pixel rows by two: they start one base
                            // unit down instead, with the avatar centred on
                            // them, and the bars, centred in the row, are
                            // beside both lines.
                            .items_start()
                            .pt(Step::Xs)
                            .child(
                                // Fluent pulls a persona's second line up two
                                // pixels, which takes it off the rows: the box
                                // the persona is in is on them, as tall as the
                                // three bars beside it.
                                div().id(id::NAME).test_support().h(band * 3.).child(
                                    // The name and its count stay on one line
                                    // each, cut off at the column's end: a
                                    // wrapped line would take the row off its
                                    // four bands.
                                    Persona::new("person")
                                        .name(person.name().to_owned())
                                        .initials(person.initials())
                                        .secondary_text(summary)
                                        .with_persona_size(PersonaSize::Small)
                                        .with_text_alignment(PersonaTextAlignment::Center)
                                        .with_avatar_color(labels::avatar_color(person.id()))
                                        .when_some(labels::portrait(person.name()), Persona::image)
                                        .w(names)
                                        .whitespace_nowrap()
                                        .overflow_hidden(),
                                ),
                            )
                    }))
                    .children(chart),
            )
    }
}

impl Render for Overview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let cx = &*cx;
        let lines = GridLines::of_width(region_width(window, cx));
        let store = self.store.clone();
        let store = store.read(cx);
        let (document, today) = (store.document(), store.today());
        let overview = document.overview(today);
        let counts = document.navigation_counts(today);

        let description = match (document.projects().len(), counts.open_tasks) {
            (0, _) => "No projects yet".to_owned(),
            (projects, open) => format!(
                "{} and {}",
                if projects == 1 {
                    "1 project".to_owned()
                } else {
                    format!("{projects} projects")
                },
                if open == 1 {
                    "1 open task".to_owned()
                } else {
                    format!("{open} open tasks")
                },
            ),
        };

        let demo = store.mode() == WorkspaceMode::Demo;
        let summary = Grid::new(id::SUMMARY).items(
            count_span(),
            [
                Count {
                    scope: Scope::All,
                    label: "Open tasks",
                    shows: "all tasks",
                    value: counts.open_tasks,
                    icon: IconName::TaskListLtr,
                    alarming: false,
                },
                Count {
                    scope: Scope::Today,
                    label: "Due today",
                    shows: "the tasks due today",
                    value: counts.due_today,
                    icon: IconName::CalendarLtr,
                    alarming: false,
                },
                Count {
                    scope: Scope::Overdue,
                    label: "Overdue",
                    shows: "the overdue tasks",
                    value: counts.overdue,
                    icon: IconName::Clock,
                    alarming: true,
                },
                if demo {
                    Count {
                        scope: Scope::Unassigned,
                        label: "Unassigned",
                        shows: "the unassigned tasks",
                        value: counts.unassigned,
                        icon: IconName::PersonQuestionMark,
                        alarming: false,
                    }
                } else {
                    Count {
                        scope: Scope::Completed,
                        label: "Completed",
                        shows: "completed tasks",
                        value: document.tasks().len() - counts.open_tasks,
                        icon: IconName::CheckmarkCircle,
                        alarming: false,
                    }
                },
            ]
            .map(|count| self.render_count(count, cx)),
        );

        let workload = demo && document.people().len() > 0;
        let mut sections = Grid::new(id::SECTIONS).item(
            if workload { section_span() } else { Span::FULL },
            Section::new("Projects").child(self.render_projects(document, &overview, cx)),
        );
        if workload {
            sections = sections.item(
                section_span(),
                Section::new("Workload")
                    .child(self.render_workload(document, &overview, lines, cx)),
            );
        }

        let has_projects = document.projects().len() > 0;

        Page::new(id::SCREEN)
            .track_scroll(&self.scroll)
            .title("Overview")
            .description(description)
            .when(has_projects, |page| {
                page.action(
                    Button::new(id::NEW_PROJECT)
                        .icon(IconName::Add)
                        .label("New project")
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(Request::NewProject))),
                )
            })
            .child(summary)
            .child(sections)
    }
}

#[cfg(test)]
mod tests {
    use super::workload_slots;

    #[test]
    fn workload_slots_centre_single_bars_and_pack_pairs() {
        assert_eq!(workload_slots([0, 0, 0]), [None, None, None]);
        assert_eq!(workload_slots([0, 0, 2]), [None, Some((2, 2)), None]);
        assert_eq!(
            workload_slots([2, 0, 3]),
            [Some((0, 2)), Some((2, 3)), None]
        );
        assert_eq!(
            workload_slots([2, 1, 3]),
            [Some((0, 2)), Some((1, 1)), Some((2, 3))]
        );
    }
}
