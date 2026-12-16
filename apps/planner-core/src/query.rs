use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet},
};

use jiff::ToSpan;

use crate::{Date, Document, PersonId, Priority, Project, ProjectId, Status, TagId, Task, folded};

/// How to filter tasks by assignment.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum AssigneeFilter {
    /// Include tasks regardless of assignment.
    #[default]
    Any,
    /// Include tasks assigned to this person.
    Person(PersonId),
    /// Include tasks with no assignee.
    Unassigned,
}

impl AssigneeFilter {
    fn matches(self, assignee: Option<PersonId>) -> bool {
        match self {
            Self::Any => true,
            Self::Person(id) => assignee == Some(id),
            Self::Unassigned => assignee.is_none(),
        }
    }
}

/// A filter based on due dates, evaluated relative to the supplied today.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DueWindow {
    /// Open tasks whose due date is before today.
    Overdue,
    /// Tasks due on today's date, including completed tasks.
    Today,
    /// Tasks due from today through Sunday inclusive, including completed tasks.
    ThisWeek,
    /// Tasks without a due date.
    NoDate,
}

/// Filters combined with AND. Values within a status or priority set are combined with OR.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct TaskFilter {
    /// Restricts results to a project when supplied.
    pub project: Option<ProjectId>,
    /// Allowed statuses. An empty set allows all statuses.
    pub statuses: BTreeSet<Status>,
    /// Allowed priorities. An empty set allows all priorities.
    pub priorities: BTreeSet<Priority>,
    /// Restricts results by assignment.
    pub assignee: AssigneeFilter,
    /// Requires this tag when supplied.
    pub tag: Option<TagId>,
    /// Restricts results to the specified date window when supplied.
    pub due: Option<DueWindow>,
    /// A case-insensitive phrase matched within titles, notes or tag names.
    pub text: String,
}

/// The field that determines task order.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum TaskSortKey {
    /// Task title, compared case-insensitively.
    #[default]
    Title,
    /// Due date, with open tasks before done ones and undated tasks last in each.
    DueDate,
    /// Priority from low to urgent.
    Priority,
    /// Workflow status from not started to done.
    Status,
    /// The project's name, compared case-insensitively.
    ProjectName,
    /// The assignee's name, compared case-insensitively, with unassigned tasks last.
    Assignee,
    /// The date the task was created.
    CreatedDate,
}

/// Direction of the task sort.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum SortDirection {
    /// Lowest to highest.
    #[default]
    Ascending,
    /// Highest to lowest.
    Descending,
}

/// The field and direction for a task sort. The default is ascending title.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct TaskSort {
    /// The field to order by.
    pub key: TaskSortKey,
    /// The direction of the order.
    pub direction: SortDirection,
}

/// A record found by global search.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SearchHit<'a> {
    /// A matching task.
    Task(&'a Task),
    /// A matching project.
    Project(&'a Project),
}

#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
enum Relevance {
    Exact,
    Prefix,
    Name,
    Details,
}

/// Completion counts for one project.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ProjectProgress {
    done: usize,
    total: usize,
    overdue: usize,
}

impl ProjectProgress {
    /// The number of completed tasks.
    pub fn done(self) -> usize {
        self.done
    }
    /// The number of tasks in the project.
    pub fn total(self) -> usize {
        self.total
    }
    /// The fraction of tasks that are done, or zero for an empty project.
    pub fn fraction(self) -> f64 {
        if self.total == 0 {
            0.0
        } else {
            self.done as f64 / self.total as f64
        }
    }
    /// The number of open tasks with a due date before today.
    pub fn overdue(self) -> usize {
        self.overdue
    }
}

/// Open assignments for one person.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct PersonWorkload {
    not_started: usize,
    in_progress: usize,
    blocked: usize,
    overdue: usize,
}

impl PersonWorkload {
    /// The number of open assignments in this status. Done always returns zero.
    pub fn count(self, status: Status) -> usize {
        match status {
            Status::NotStarted => self.not_started,
            Status::InProgress => self.in_progress,
            Status::Blocked => self.blocked,
            Status::Done => 0,
        }
    }

    /// The total number of open assignments.
    pub fn open(self) -> usize {
        self.not_started + self.in_progress + self.blocked
    }

    /// The number of open assignments with a due date before today.
    pub fn overdue(self) -> usize {
        self.overdue
    }

    fn add(&mut self, status: Status, overdue: bool) {
        match status {
            Status::NotStarted => self.not_started += 1,
            Status::InProgress => self.in_progress += 1,
            Status::Blocked => self.blocked += 1,
            Status::Done => return,
        }
        self.overdue += usize::from(overdue);
    }
}

/// Progress and workload for every project and person, including empty ones.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Overview {
    /// Project progress keyed by project identifier, including archived projects.
    pub projects: BTreeMap<ProjectId, ProjectProgress>,
    /// Workload keyed by person identifier.
    pub people: BTreeMap<PersonId, PersonWorkload>,
}

/// Counts for the app shell's navigation badges.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct NavigationCounts {
    /// All open tasks.
    pub open_tasks: usize,
    /// Open tasks assigned to the selected local account.
    pub my_tasks: usize,
    /// Open tasks due today.
    pub due_today: usize,
    /// Open tasks due before today.
    pub overdue: usize,
    /// Open tasks without an assignee.
    pub unassigned: usize,
    /// Projects that are not archived.
    pub active_projects: usize,
}

impl Document {
    /// Returns tasks matching the filters in stable sort order.
    ///
    /// Missing due dates and assignees sort last in either direction. Sorted by due date,
    /// open tasks come before done ones in either direction, each group in due-date order.
    /// Ties keep identifier order. Text uses Unicode case folding and retains diacritics. Blank text is ignored.
    /// Tasks in archived projects are included.
    pub fn query_tasks(&self, filter: &TaskFilter, sort: TaskSort, today: Date) -> Vec<&Task> {
        let text = folded(filter.text.trim());
        let tag_names = (!text.is_empty()).then(|| self.folded_tag_names());
        let sunday = today.saturating_add((6 - today.weekday().to_monday_zero_offset()).days());
        let mut tasks: Vec<_> = self
            .tasks()
            .filter(|task| {
                filter.project.is_none_or(|id| task.project() == id)
                    && (filter.statuses.is_empty() || filter.statuses.contains(&task.status()))
                    && (filter.priorities.is_empty()
                        || filter.priorities.contains(&task.priority()))
                    && filter.assignee.matches(task.assignee())
                    && filter.tag.is_none_or(|id| task.tags().contains(&id))
                    && match filter.due {
                        None => true,
                        Some(DueWindow::Overdue) => overdue(task, today),
                        Some(DueWindow::Today) => task.due_date() == Some(today),
                        Some(DueWindow::ThisWeek) => task
                            .due_date()
                            .is_some_and(|date| (today..=sunday).contains(&date)),
                        Some(DueWindow::NoDate) => task.due_date().is_none(),
                    }
                    && (text.is_empty()
                        || folded(task.title()).contains(text.as_ref())
                        || matches_task_details(task, &text, tag_names.as_ref()))
            })
            .collect();

        match sort.key {
            TaskSortKey::Title => sort_by(&mut tasks, sort.direction, |task| {
                Some(folded(task.title()))
            }),
            // What is still to do comes first, and what is finished after it, so that a
            // list in due-date order opens on the next thing due and not on the oldest
            // finished work. Each group is in the order the column says.
            TaskSortKey::DueDate => {
                let done = |task: &Task| task.status() == Status::Done;
                match sort.direction {
                    SortDirection::Ascending => tasks.sort_by_cached_key(|task| {
                        (done(task), task.due_date().is_none(), task.due_date())
                    }),
                    SortDirection::Descending => tasks.sort_by_cached_key(|task| {
                        (
                            done(task),
                            task.due_date().is_none(),
                            Reverse(task.due_date()),
                        )
                    }),
                }
            }
            TaskSortKey::Priority => {
                sort_by(&mut tasks, sort.direction, |task| Some(task.priority()))
            }
            TaskSortKey::Status => sort_by(&mut tasks, sort.direction, |task| Some(task.status())),
            TaskSortKey::ProjectName => {
                let names: BTreeMap<_, _> = self
                    .projects()
                    .map(|project| (project.id(), folded(project.name())))
                    .collect();
                sort_by(&mut tasks, sort.direction, |task| {
                    names.get(&task.project())
                });
            }
            TaskSortKey::Assignee => {
                let names: BTreeMap<_, _> = self
                    .people()
                    .map(|person| (person.id(), folded(person.name())))
                    .collect();
                sort_by(&mut tasks, sort.direction, |task| {
                    task.assignee().and_then(|id| names.get(&id))
                });
            }
            TaskSortKey::CreatedDate => {
                sort_by(&mut tasks, sort.direction, |task| Some(task.created_date()))
            }
        }
        tasks
    }

    /// Finds tasks and projects by a case-insensitive phrase. Blank queries return no hits.
    ///
    /// Exact name matches rank ahead of prefixes, other name matches and matches in details.
    /// Details include task notes, task tag names and project descriptions. Within a rank,
    /// hits are ordered by folded name, then project before task, then identifier.
    pub fn search(&self, text: &str) -> Vec<SearchHit<'_>> {
        let text = folded(text.trim());
        if text.is_empty() {
            return Vec::new();
        }
        let tag_names = self.folded_tag_names();
        let mut hits = Vec::new();
        for project in self.projects() {
            let name = folded(project.name());
            if let Some(rank) = name_relevance(&name, &text).or_else(|| {
                folded(project.description())
                    .contains(text.as_ref())
                    .then_some(Relevance::Details)
            }) {
                hits.push((
                    rank,
                    name,
                    false,
                    project.id().get(),
                    SearchHit::Project(project),
                ));
            }
        }
        for task in self.tasks() {
            let title = folded(task.title());
            if let Some(rank) = name_relevance(&title, &text).or_else(|| {
                matches_task_details(task, &text, Some(&tag_names)).then_some(Relevance::Details)
            }) {
                hits.push((rank, title, true, task.id().get(), SearchHit::Task(task)));
            }
        }
        hits.sort_unstable_by(|left, right| {
            (&left.0, &left.1, left.2, left.3).cmp(&(&right.0, &right.1, right.2, right.3))
        });
        hits.into_iter().map(|(_, _, _, _, hit)| hit).collect()
    }

    /// Computes per-project progress and per-person workload in a single pass through tasks.
    pub fn overview(&self, today: Date) -> Overview {
        let mut overview = Overview {
            projects: self
                .projects()
                .map(|project| (project.id(), ProjectProgress::default()))
                .collect(),
            people: self
                .people()
                .map(|person| (person.id(), PersonWorkload::default()))
                .collect(),
        };
        for task in self.tasks() {
            let overdue = overdue(task, today);
            if let Some(project) = overview.projects.get_mut(&task.project()) {
                project.total += 1;
                project.done += usize::from(task.status() == Status::Done);
                project.overdue += usize::from(overdue);
            }
            if let Some(person) = task.assignee().and_then(|id| overview.people.get_mut(&id)) {
                person.add(task.status(), overdue);
            }
        }
        overview
    }

    /// Counts open tasks for the shell's badges, including tasks in archived projects.
    pub fn navigation_counts(&self, today: Date) -> NavigationCounts {
        let mut counts = NavigationCounts {
            active_projects: self
                .projects()
                .filter(|project| !project.is_archived())
                .count(),
            ..NavigationCounts::default()
        };
        let active = self.active_person().map(|person| person.id());
        for task in self.tasks().filter(|task| task.status().is_open()) {
            counts.open_tasks += 1;
            counts.my_tasks += usize::from(active.is_some() && task.assignee() == active);
            counts.unassigned += usize::from(task.assignee().is_none());
            counts.due_today += usize::from(task.due_date() == Some(today));
            counts.overdue += usize::from(overdue(task, today));
        }
        counts
    }

    fn folded_tag_names(&self) -> BTreeMap<TagId, std::borrow::Cow<'_, str>> {
        self.tags()
            .map(|tag| (tag.id(), folded(tag.name())))
            .collect()
    }
}

fn overdue(task: &Task, today: Date) -> bool {
    task.status().is_open() && task.due_date().is_some_and(|date| date < today)
}

fn matches_task_details(
    task: &Task,
    text: &str,
    tag_names: Option<&BTreeMap<TagId, std::borrow::Cow<'_, str>>>,
) -> bool {
    folded(task.notes()).contains(text)
        || tag_names.is_some_and(|names| {
            task.tags()
                .iter()
                .filter_map(|id| names.get(id))
                .any(|name| name.contains(text))
        })
}

fn name_relevance(name: &str, text: &str) -> Option<Relevance> {
    if name == text {
        Some(Relevance::Exact)
    } else if name.starts_with(text) {
        Some(Relevance::Prefix)
    } else if name.contains(text) {
        Some(Relevance::Name)
    } else {
        None
    }
}

fn sort_by<'a, K: Ord>(
    tasks: &mut [&'a Task],
    direction: SortDirection,
    key: impl Fn(&'a Task) -> Option<K>,
) {
    match direction {
        SortDirection::Ascending => tasks.sort_by_cached_key(|task| {
            let key = key(task);
            (key.is_none(), key)
        }),
        SortDirection::Descending => tasks.sort_by_cached_key(|task| {
            let key = key(task);
            (key.is_none(), Reverse(key))
        }),
    }
}
