//! A first application window: a job board for a bicycle workshop.
//!
//! Needs `gpui-fluent-ui` 0.3.6-alpha or later. `docs/first-app-window.md` explains
//! the parts. The open job's pane is in
//! `app_shell/detail.rs`, the sample data in `app_shell/jobs.rs`.
//!
//! ```text
//! cargo run -p gpui-fluent-ui --example app_shell
//! ```

use std::cell::RefCell;
use std::rc::Rc;

use gpui_fluent_ui::assets::{Assets, IconName};
use gpui_fluent_ui::base::{h_flex, v_flex};
use gpui_fluent_ui::component::layout::{
    AppFrame, NavigationToggle, SizeClass, Space, is_navigation_folded, show_navigation,
};
use gpui_fluent_ui::component::{
    Icon, InputState, List, ListEvent, ListRow, ListSelectionMode, ListState, Nav, NavCategory,
    NavItem, NavSectionHeader, NavSubItem, Sizable as _, Splitter, Text, TextRole, TextareaState,
    TitleBar, Toast, ToastIntent, Toaster, ToasterState, Toolbar, ToolbarButton,
};
use gpui_fluent_ui::theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_fluent_ui::*;

// The open job's pane, then the sample jobs and the application's own icon.
#[path = "app_shell/detail.rs"]
mod detail;
#[path = "app_shell/jobs.rs"]
mod jobs;
use jobs::{Job, PLACES, WRENCH, sample_jobs};

// Leave these lines out of a copy, or copy the tests too and give your package
// a `test-support` feature that turns on the library's.
#[cfg(all(test, feature = "test-support"))]
#[path = "app_shell/tests.rs"]
mod tests;

/// What a row of the list draws, made once when the jobs change.
struct Row {
    bike: SharedString,
    detail: SharedString,
}

struct Workbench {
    jobs: Vec<Job>,
    /// The navigation destination shown.
    place: SharedString,
    open_categories: Vec<SharedString>,
    open_job: Option<usize>,
    tab: SharedString,
    list: Entity<ListState>,
    rows: Rc<Vec<Row>>,
    list_width: Pixels,
    // The draft: the open job as it is being edited.
    bike: Entity<InputState>,
    customer: Entity<InputState>,
    work: Entity<TextareaState>,
    /// Kept by the view, so it is the same scroll position in every frame.
    scroll: ScrollHandle,
    toasts: Entity<ToasterState>,
    /// Light or dark as the system is, for as long as this is kept.
    _follows_system: Subscription,
}

impl Workbench {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let list = cx.new(|cx| ListState::new(cx).with_selection_mode(ListSelectionMode::Single));
        cx.subscribe_in(&list, window, |this, _, event: &ListEvent, window, cx| {
            if let ListEvent::SelectionChange(values) = event {
                let id = values.first().and_then(|value| value.parse().ok());
                this.select(id, window, cx);
            }
        })
        .detach();

        let mut this = Self {
            jobs: sample_jobs(),
            place: "working".into(),
            open_categories: vec!["bikes".into()],
            open_job: None,
            tab: "details".into(),
            list,
            rows: Rc::default(),
            list_width: px(300.),
            bike: cx.new(|cx| InputState::new(window, cx)),
            customer: cx.new(|cx| InputState::new(window, cx)),
            work: cx.new(|cx| TextareaState::new(window, cx)),
            scroll: ScrollHandle::new(),
            toasts: cx.new(ToasterState::new),
            _follows_system: FluentTheme::follow_system_appearance(cx),
        };
        this.show_rows(cx);
        this.open_first(window, cx);
        this
    }

    fn job(&self) -> Option<&Job> {
        self.jobs.iter().find(|job| Some(job.id) == self.open_job)
    }

    /// Gives the list the jobs of the destination shown.
    fn show_rows(&mut self, cx: &mut Context<Self>) {
        let (mut values, mut rows) = (Vec::new(), Vec::new());
        for job in self.jobs.iter().filter(|job| job.is_in(&self.place)) {
            // The label is all a screen reader says for the row, so it has
            // what the row shows.
            let label = format!("{}, {}, due {}", job.bike, job.customer, job.due);
            values.push(ListRow::new(job.id.to_string(), label));
            rows.push(Row {
                bike: job.bike.clone(),
                detail: format!("{} · due {}", job.customer, job.due).into(),
            });
        }
        self.rows = Rc::new(rows);
        self.list.update(cx, |list, cx| list.set_rows(values, cx));
        cx.notify();
    }

    /// Shows a job beside the list and loads it into the form.
    fn open(&mut self, id: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        self.open_job = id;
        self.mark_selected(cx);
        if let Some(job) = self.job() {
            let (bike, customer, work) = (job.bike.clone(), job.customer.clone(), job.work.clone());
            self.bike
                .update(cx, |input, cx| input.set_value(bike, window, cx));
            self.customer
                .update(cx, |input, cx| input.set_value(customer, window, cx));
            self.work
                .update(cx, |input, cx| input.set_value(work, window, cx));
        }
        self.scroll.set_offset(Point::default());
        cx.notify();
    }

    fn mark_selected(&mut self, cx: &mut Context<Self>) {
        let selected = self.open_job.map(|id| SharedString::from(id.to_string()));
        self.list.update(cx, |list, cx| {
            // The keyboard's row follows: a click moves it even to a job that
            // is not opened.
            let rows = list.rows();
            let index = rows
                .iter()
                .position(|row| Some(row.value()) == selected.as_ref());
            if let Some(index) = index.filter(|index| *index != list.cursor()) {
                list.set_cursor(index, cx);
            }
            list.set_selected(selected, cx);
        });
    }

    fn open_first(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let first = self.jobs.iter().find(|job| job.is_in(&self.place));
        self.open(first.map(|job| job.id), window, cx);
    }

    fn is_edited(&self, cx: &App) -> bool {
        self.job().is_some_and(|job| {
            self.bike.read(cx).value() != job.bike
                || self.customer.read(cx).value() != job.customer
                || self.work.read(cx).value() != job.work
        })
    }

    /// Whether unsaved edits stop the form from being replaced. If so, shows
    /// the form and says why.
    fn hold_back(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.is_edited(cx) {
            return false;
        }
        self.tab = "edit".into();
        self.mark_selected(cx);
        let toast =
            Toast::new("Save or discard your changes first").with_intent(ToastIntent::Warning);
        self.notify_user(toast, cx);
        true
    }

    fn select(&mut self, id: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        if id.is_none() || id == self.open_job {
            self.mark_selected(cx);
        } else if !self.hold_back(cx) {
            self.open(id, window, cx);
        }
    }

    fn go_to(&mut self, place: &SharedString, window: &mut Window, cx: &mut Context<Self>) {
        if is_navigation_folded(window, cx) {
            show_navigation(false, window, cx);
        }
        if *place != self.place && !self.hold_back(cx) {
            self.place = place.clone();
            self.show_rows(cx);
            self.open_first(window, cx);
        }
    }

    fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.hold_back(cx) {
            return;
        }
        let open = self.open_job;
        let Some(job) = self.jobs.iter_mut().find(|job| Some(job.id) == open) else {
            return;
        };
        job.stage = "working";
        let stays = job.is_in(&self.place);
        let toast = Toast::new("Job started")
            .with_intent(ToastIntent::Success)
            .body(job.bike.clone());
        self.show_rows(cx);
        if !stays {
            self.open_first(window, cx);
        }
        self.notify_user(toast, cx);
    }

    fn delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.hold_back(cx) {
            return;
        }
        let open = self.open_job;
        let Some(index) = self.jobs.iter().position(|job| Some(job.id) == open) else {
            return;
        };
        let job = self.jobs.remove(index);
        let body = job.bike.clone();
        self.show_rows(cx);
        self.open_first(window, cx);

        // Undo puts the record back. It does not move the user or touch what
        // they are editing by then.
        // The toast may call more than once; the job goes back once.
        let deleted = RefCell::new(Some(job));
        let view = cx.weak_entity();
        let toast = Toast::new("Job deleted")
            .body(body)
            .dismiss_text("Undo")
            .on_dismiss(move |_, _, cx| {
                let Some(job) = deleted.take() else {
                    return;
                };
                view.update(cx, |this, cx| {
                    this.jobs.insert(index.min(this.jobs.len()), job);
                    this.show_rows(cx);
                    this.mark_selected(cx);
                })
                .ok();
            });
        self.notify_user(toast, cx);
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let bike = self.bike.read(cx).value();
        let customer = self.customer.read(cx).value();
        let work = self.work.read(cx).value();
        let open = self.open_job;
        if let Some(job) = self.jobs.iter_mut().find(|job| Some(job.id) == open) {
            (job.bike, job.customer, job.work) = (bike, customer, work);
        }
        // The inputs already hold what was saved. Loading them again would
        // lose the caret and the undo history.
        self.show_rows(cx);
        self.notify_user(
            Toast::new("Job saved").with_intent(ToastIntent::Success),
            cx,
        );
    }

    fn notify_user(&mut self, toast: Toast, cx: &mut Context<Self>) {
        // Dispatching on the state needs no window.
        self.toasts.update(cx, |toasts, cx| {
            toasts.dispatch(toast, cx);
        });
    }

    fn navigation(&self, cx: &mut Context<Self>) -> Nav {
        let count = |place: &str| self.jobs.iter().filter(|job| job.is_in(place)).count();
        let item = |place: &'static str, label| NavItem::new(place, label).count(count(place));
        Nav::new("nav")
            .accessibility_label("Workshop")
            .size_full()
            .selected_value(self.place.clone())
            .open_categories(self.open_categories.iter().cloned())
            .on_select(
                cx.listener(|this, place: &SharedString, window, cx| this.go_to(place, window, cx)),
            )
            .on_open_categories_change(cx.listener(|this, open: &[SharedString], _, cx| {
                this.open_categories = open.to_vec();
                cx.notify();
            }))
            .entry(NavSectionHeader::new("Queue"))
            .entry(item("waiting", "Waiting").icon(IconName::Clock))
            .entry(item("working", "In progress").icon(Icon::from_svg(WRENCH)))
            .entry(item("ready", "Ready").icon(IconName::CheckmarkCircle))
            .entry(NavSectionHeader::new("Browse"))
            .entry(
                NavCategory::new("bikes", "Bikes")
                    .icon(IconName::Tag)
                    .item(NavSubItem::new("road", "Road").count(count("road")))
                    .item(NavSubItem::new("city", "City").count(count("city"))),
            )
    }

    fn toolbar(&self, cx: &mut Context<Self>) -> Toolbar {
        let job = self.job();
        // A command that cannot be run is disabled, not hidden. Its icon,
        // the application's own included, is dimmed with it.
        Toolbar::new("commands")
            .accessibility_label("Job commands")
            .child(
                ToolbarButton::new("start")
                    .icon(Icon::from_svg(WRENCH))
                    .label("Start")
                    .disabled(job.is_none_or(|job| job.stage != "waiting"))
                    .on_click(cx.listener(|this, _, window, cx| this.start(window, cx))),
            )
            .child(
                ToolbarButton::new("delete")
                    .icon(IconName::Delete)
                    // A button with only an icon needs a name.
                    .accessibility_label("Delete job")
                    .disabled(job.is_none())
                    .on_click(cx.listener(|this, _, window, cx| this.delete(window, cx))),
            )
    }

    fn job_list(&self) -> List {
        // `content` draws the rows on screen, so it shares the prepared data.
        let rows = self.rows.clone();
        List::new("jobs", &self.list)
            .accessibility_label("Jobs")
            // The open job is marked by its fill, with no check box.
            .selection_indicator(false)
            // A virtualized list needs a bounded height, and a row height
            // that fits two lines at the text sizes you support.
            .virtualized(px(60.))
            .content(move |index, _, _, _| div().size_full().children(rows.get(index).map(job_row)))
            .size_full()
    }
}

/// The two lines of a job.
fn job_row(job: &Row) -> impl IntoElement {
    h_flex().size_full().px(Space::L).gap(Space::S).child(
        v_flex()
            .flex_1()
            .min_w_0()
            .child(
                Text::new(job.bike.clone())
                    .with_role(TextRole::Body1Strong)
                    .truncate(),
            )
            .child(
                Text::new(job.detail.clone())
                    .with_role(TextRole::Caption1)
                    .secondary()
                    .truncate(),
            ),
    )
}

/// The library has no empty state component: an icon and two lines do it.
fn empty_state(title: &'static str, text: &'static str) -> Div {
    v_flex()
        .size_full()
        .items_center()
        .justify_center()
        .gap(Space::S)
        .p(Space::Xl)
        .child(Icon::new(IconName::TaskListLtr).with_edge(px(40.)))
        .child(Text::new(title).with_role(TextRole::Subtitle2))
        .child(Text::new(text).secondary())
}

impl Render for Workbench {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title_bar = TitleBar::new()
            .child(NavigationToggle::new().small())
            .child(Text::new("Workbench").with_role(TextRole::Caption1));

        let title = PLACES.iter().find(|(place, _)| self.place == *place);
        let body = if self.rows.is_empty() {
            empty_state("Nothing here", "Jobs show up as they arrive.").into_any_element()
        } else {
            Splitter::new("panes")
                .start(self.job_list())
                .end(self.details(cx))
                .start_size(self.list_width)
                .min_size(px(240.))
                .accessibility_label("Resize the job list")
                .on_resize(cx.listener(|this, width: &Pixels, _, cx| {
                    this.list_width = *width;
                    cx.notify();
                }))
                .into_any_element()
        };
        let page = v_flex()
            .size_full()
            .child(
                h_flex()
                    .flex_wrap()
                    .justify_between()
                    .gap(Space::S)
                    .px(Space::L)
                    .py(Space::M)
                    .child(
                        Text::new(title.map_or("", |(_, title)| *title))
                            .with_role(TextRole::Subtitle1)
                            .with_heading_level(1)
                            .with_id("page-title"),
                    )
                    .child(self.toolbar(cx)),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .border_t_1()
                    .border_color(cx.fluent().colors.neutral_stroke_2)
                    .child(body),
            );

        AppFrame::new()
            .title_bar(title_bar)
            .navigation(self.navigation(cx))
            .fold_navigation_below(SizeClass::XLarge)
            .page(page)
            // One toaster for the window, over the page.
            .child(Toaster::new(&self.toasts))
    }
}

fn main() {
    gpui_fluent_ui::application().with_assets(Assets).run(|cx| {
        gpui_fluent_ui::init(cx).expect("the bundled font must load");
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(1120.), px(720.)),
                cx,
            ))),
            window_min_size: Some(size(px(640.), px(480.))),
            // The bar draws the name itself; this is for the task bar
            // and screen readers.
            titlebar: Some(TitlebarOptions {
                title: Some("Workbench".into()),
                ..TitleBar::title_bar_options()
            }),
            ..TitleBar::window_options()
        };
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        gpui_fluent_ui::open_window(options, cx, |window, cx| {
            cx.new(|cx| Workbench::new(window, cx))
        })
        .detach();
    });
}
