//! Planner's local document, queries, settings and JSON storage.
//!
//! Supply a calendar date to operations that depend on today:
//!
//! ```
//! use planner_core::{Date, Document, ProjectDraft, Status, TaskDraft, TaskFilter, TaskSort};
//!
//! let today = Date::new(2026, 5, 20)?;
//! let mut document = Document::new();
//! let project = document.create_project(ProjectDraft::new("Workshop launch"))?;
//! let mut draft = TaskDraft::new(project, "Book the rehearsal room");
//! draft.due_date = Some(today);
//! let task = document.create_task(draft, today)?;
//! document.set_task_status(task, Status::Done, today)?;
//!
//! let tasks = document.query_tasks(&TaskFilter::default(), TaskSort::default(), today);
//! assert_eq!(tasks[0].completed_date(), Some(today));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::borrow::Cow;

use unicase::UniCase;

/// A calendar date without a time or time zone.
pub use jiff::civil::Date;

mod model;
mod query;
mod sample;
mod settings;
mod storage;
mod validation;

pub use model::*;
pub use query::*;
pub use settings::*;
pub use storage::*;
pub use validation::*;

/// Today's calendar date in the system's time zone.
///
/// Every query and edit that depends on today takes the date as an argument, so
/// that a test can fix it. This is the date an application supplies: read it
/// once at launch, or again whenever the day may have changed.
pub fn today() -> Date {
    jiff::ZonedDateTime::now().date()
}

fn folded(text: &str) -> Cow<'_, str> {
    if text.is_ascii() && !text.bytes().any(|byte| byte.is_ascii_uppercase()) {
        Cow::Borrowed(text)
    } else {
        Cow::Owned(UniCase::new(text).to_folded_case())
    }
}
