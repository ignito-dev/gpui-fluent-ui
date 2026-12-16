//! Where the window is, and what a screen asks the shell to do.

use gpui_fluent_ui::SharedString;
use gpui_fluent_ui::component::Toast;
use planner_core::{Document, ProjectId, TaskId};

use crate::labels;

/// Which tasks the task list is showing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// Open tasks assigned to whoever is using Planner.
    Mine,
    /// Every task in every project.
    All,
    /// Open tasks due today.
    Today,
    /// Open tasks whose due date has passed.
    Overdue,
    /// Open tasks nobody is assigned to.
    Unassigned,
    /// Finished tasks across projects.
    Completed,
    /// Every task in one project.
    Project(ProjectId),
}

/// A destination in the navigation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    Tasks(Scope),
    Overview,
    Settings,
}

impl Route {
    /// The route as the navigation names it: the value of its `NavItem`.
    pub fn value(self) -> SharedString {
        match self {
            Self::Tasks(Scope::Mine) => "my-tasks".into(),
            Self::Tasks(Scope::All) => "all-tasks".into(),
            Self::Tasks(Scope::Today) => "today".into(),
            Self::Tasks(Scope::Overdue) => "overdue".into(),
            Self::Tasks(Scope::Completed) => "completed".into(),
            Self::Tasks(Scope::Unassigned) => "unassigned".into(),
            Self::Tasks(Scope::Project(id)) => format!("project-{id}").into(),
            Self::Overview => "overview".into(),
            Self::Settings => "settings".into(),
        }
    }

    /// The route a navigation value names, if it still names one.
    pub fn from_value(document: &Document, value: &str) -> Option<Self> {
        Some(match value {
            "my-tasks" => Self::Tasks(Scope::Mine),
            "all-tasks" => Self::Tasks(Scope::All),
            "today" => Self::Tasks(Scope::Today),
            "overdue" => Self::Tasks(Scope::Overdue),
            "completed" => Self::Tasks(Scope::Completed),
            "unassigned" => Self::Tasks(Scope::Unassigned),
            "overview" => Self::Overview,
            "settings" => Self::Settings,
            project => {
                let id = project.strip_prefix("project-")?;
                Self::Tasks(Scope::Project(labels::project_from(document, id)?.id()))
            }
        })
    }
}

/// What a screen asks of the shell, which owns the navigation, the dialogs
/// and the toasts.
#[derive(Clone)]
pub enum Request {
    /// Show another destination.
    Navigate(Route),
    /// Show a task in the task panel.
    OpenTask(TaskId),
    /// Open the new-project dialog.
    NewProject,
    /// Ask before deleting a task, then delete it.
    DeleteTask(TaskId),
    /// Ask before deleting a project and its tasks, then delete them.
    DeleteProject(ProjectId),
    /// Tell the person something happened. The shell adds what every toast
    /// of Planner's has: the glyph of something done, unless the toast names
    /// another intent, and the button that dismisses it. Boxed, because a
    /// toast is many times the size of everything else asked here.
    Notify(Box<Toast>),
}

impl Request {
    /// The request that shows `toast`.
    pub fn notify(toast: Toast) -> Self {
        Self::Notify(Box::new(toast))
    }
}
