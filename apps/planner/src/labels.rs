//! How Planner names and shows the values of its records: a status, a
//! priority, a date, a person.
//!
//! Every screen shows these the same way, so they are decided once here.
//! A status or a priority is always its name in a badge whose colour
//! repeats what the name says; nothing is told by colour alone.

use std::sync::Arc;

use gpui_fluent_ui::component::{
    Avatar, AvatarColor, AvatarShape, AvatarSize, Badge, BadgeAppearance, BadgeColor, BadgeShape,
    BadgeSize, ListboxOption, TagPickerOption,
};
use gpui_fluent_ui::{ElementId, Image, SharedString};
use planner_core::{
    Date, Document, DueWindow, Person, PersonId, Priority, Project, ProjectColour, ProjectId,
    Status, Tag, TagId, Task,
};

use gpui_fluent_ui::component::datepicker::default_format_date as format_date;
use showcase_assets::Portrait;

/// Fluent falls back to initials, then the person glyph, when no photo is set.
pub fn profile_avatar(id: &'static str, store: &crate::store::Store, size: AvatarSize) -> Avatar {
    let name = store.settings().profile_name();
    let mut avatar = Avatar::new(id).with_avatar_size(size);
    if !name.is_empty() {
        avatar = avatar.name(name.to_owned());
    }
    if let Some(image) = store.profile_image() {
        avatar = avatar.image(image);
    }
    avatar
}

pub fn status_label(status: Status) -> &'static str {
    match status {
        Status::NotStarted => "Not started",
        Status::InProgress => "In progress",
        Status::Blocked => "Blocked",
        Status::Done => "Done",
    }
}

pub fn priority_label(priority: Priority) -> &'static str {
    match priority {
        Priority::Low => "Low",
        Priority::Medium => "Medium",
        Priority::High => "High",
        Priority::Urgent => "Urgent",
    }
}

pub fn due_window_label(window: DueWindow) -> &'static str {
    match window {
        DueWindow::Overdue => "Overdue",
        DueWindow::Today => "Due today",
        DueWindow::ThisWeek => "Due this week",
        DueWindow::NoDate => "No due date",
    }
}

/// A status as a badge.
///
/// A colour here means what Fluent's status colours mean and nothing else:
/// green is done, red is stuck. The brand colour is not a status, and a
/// person can change it in Settings to one that would read as one.
///
/// A box is for work that is live: under way, or stuck. What has not begun
/// and what is finished are the word alone, so a long list is not a column
/// of boxes and the ones it has are the ones to look at.
pub fn status_badge(id: impl Into<ElementId>, status: Status) -> Badge {
    let (appearance, color) = match status {
        Status::NotStarted => (BadgeAppearance::Ghost, BadgeColor::Informative),
        Status::InProgress => (BadgeAppearance::Tint, BadgeColor::Informative),
        Status::Blocked => (BadgeAppearance::Tint, BadgeColor::Danger),
        Status::Done => (BadgeAppearance::Ghost, BadgeColor::Success),
    };
    Badge::new(id)
        .label(status_label(status))
        .with_badge_size(BadgeSize::Large)
        .with_shape(BadgeShape::Rounded)
        .with_appearance(appearance)
        .with_color(color)
}

/// A priority as a badge: the word alone for the usual ones, and a box,
/// heavier the more it asks, for the ones above them.
pub fn priority_badge(id: impl Into<ElementId>, priority: Priority) -> Badge {
    let (appearance, color) = match priority {
        Priority::Low | Priority::Medium => (BadgeAppearance::Ghost, BadgeColor::Informative),
        Priority::High => (BadgeAppearance::Tint, BadgeColor::Warning),
        Priority::Urgent => (BadgeAppearance::Filled, BadgeColor::Danger),
    };
    Badge::new(id)
        .label(priority_label(priority))
        .with_badge_size(BadgeSize::Large)
        .with_shape(BadgeShape::Rounded)
        .with_appearance(appearance)
        .with_color(color)
}

/// Whether an open task's due date has passed.
pub fn is_overdue(task: &Task, today: Date) -> bool {
    task.status().is_open() && task.due_date().is_some_and(|due| due < today)
}

/// A task's due date as the list shows it: the date, or what it means
/// today.
pub fn due_label(task: &Task, today: Date) -> Option<SharedString> {
    let due = task.due_date()?;
    Some(if due == today {
        "Today".into()
    } else if Some(due) == today.tomorrow().ok() {
        "Tomorrow".into()
    } else if Some(due) == today.yesterday().ok() {
        "Yesterday".into()
    } else {
        format_date(due)
    })
}

/// The colour a person's avatar always has, so that a face in the list is
/// the same face in the panel. Fluent's `colorful` picks one from the name
/// the same way.
pub fn avatar_color(person: PersonId) -> AvatarColor {
    const COLORS: [AvatarColor; 12] = [
        AvatarColor::Cornflower,
        AvatarColor::Seafoam,
        AvatarColor::Marigold,
        AvatarColor::Grape,
        AvatarColor::Pumpkin,
        AvatarColor::Teal,
        AvatarColor::Cranberry,
        AvatarColor::Forest,
        AvatarColor::Lavender,
        AvatarColor::Brass,
        AvatarColor::RoyalBlue,
        AvatarColor::Pink,
    ];
    COLORS[(person.get() % COLORS.len() as u64) as usize]
}

/// The portrait of the person called `name`, for the people of the sample
/// workspace who have one. Everybody else, the two sample people left
/// without and anyone a person adds, is shown by their initials.
///
/// The portraits are photographs of real people used as sample content;
/// the names are the sample workspace's and are invented. See
/// `apps/showcase-assets/PHOTOS.md`.
///
/// It is the portrait's small copy: every avatar Planner draws is 32 pixels
/// or less.
pub fn portrait(name: &str) -> Option<Arc<Image>> {
    let portrait = match name {
        "Nora Wrenwick" => Portrait::P01,
        "Iona Mossvale" => Portrait::P03,
        "Mina Dovewell" => Portrait::P05,
        "Kit Ferncombe" => Portrait::P04,
        "Tari Alderwick" => Portrait::P02,
        "Rafi Larkden" => Portrait::P08,
        _ => return None,
    };
    Some(portrait.small())
}

/// A project's tile: its initials on a square of the colour it was given,
/// which is how a project is told from a person (a disc) and from the next
/// project wherever it is named. Fluent's square avatar is its shape for a
/// group or a thing, and its named colours are the shared palette that is
/// the same in every Microsoft 365 app.
///
/// The tile is drawn beside the project's name every time, so it is named
/// by the name and nothing is told by its colour alone.
pub fn project_tile(id: impl Into<ElementId>, project: &Project, size: AvatarSize) -> Avatar {
    Avatar::new(id)
        .name(project.name().to_owned())
        .with_shape(AvatarShape::Square)
        .with_avatar_size(size)
        .with_color(match project.colour() {
            ProjectColour::Blue => AvatarColor::Cornflower,
            ProjectColour::Teal => AvatarColor::Teal,
            ProjectColour::Green => AvatarColor::Forest,
            ProjectColour::Amber => AvatarColor::Marigold,
            ProjectColour::Purple => AvatarColor::Grape,
            ProjectColour::Rose => AvatarColor::Cranberry,
        })
}

// A Dropdown's or a Combobox's options are named by strings, so every record
// offered in one is named by its id written out, and found again by it. The
// ids have no public constructor, which is right for the model: a value that
// names no record finds nothing here rather than making a dangling id.

pub fn status_value(status: Status) -> SharedString {
    status_label(status).into()
}

pub fn status_from(value: &str) -> Option<Status> {
    Status::ALL
        .into_iter()
        .find(|status| status_label(*status) == value)
}

pub fn priority_value(priority: Priority) -> SharedString {
    priority_label(priority).into()
}

pub fn priority_from(value: &str) -> Option<Priority> {
    Priority::ALL
        .into_iter()
        .find(|priority| priority_label(*priority) == value)
}

pub fn due_window_from(value: &str) -> Option<DueWindow> {
    [
        DueWindow::Overdue,
        DueWindow::Today,
        DueWindow::ThisWeek,
        DueWindow::NoDate,
    ]
    .into_iter()
    .find(|window| due_window_label(*window) == value)
}

pub fn project_value(id: ProjectId) -> SharedString {
    id.to_string().into()
}

pub fn project_from<'a>(document: &'a Document, value: &str) -> Option<&'a Project> {
    document
        .projects()
        .find(|project| project.id().to_string() == value)
}

pub fn person_value(id: PersonId) -> SharedString {
    id.to_string().into()
}

pub fn person_from<'a>(document: &'a Document, value: &str) -> Option<&'a Person> {
    document
        .people()
        .find(|person| person.id().to_string() == value)
}

pub fn tag_value(id: TagId) -> SharedString {
    id.to_string().into()
}

pub fn tag_from<'a>(document: &'a Document, value: &str) -> Option<&'a Tag> {
    document.tags().find(|tag| tag.id().to_string() == value)
}

/// The value of the option that stands for no person.
pub const NOBODY: &str = "nobody";

pub fn status_options() -> Vec<ListboxOption> {
    Status::ALL
        .into_iter()
        .map(|status| ListboxOption::new(status_value(status), status_label(status)))
        .collect()
}

pub fn priority_options() -> Vec<ListboxOption> {
    Priority::ALL
        .into_iter()
        .map(|priority| ListboxOption::new(priority_value(priority), priority_label(priority)))
        .collect()
}

pub fn people_options(document: &Document) -> Vec<ListboxOption> {
    document
        .people()
        .map(|person| ListboxOption::new(person_value(person.id()), person.name().to_owned()))
        .collect()
}

pub fn tag_options(document: &Document) -> Vec<ListboxOption> {
    document
        .tags()
        .map(|tag| ListboxOption::new(tag_value(tag.id()), tag.name().to_owned()))
        .collect()
}

/// The tags as a `TagPicker` lists them: the same values as [`tag_options`].
pub fn tag_picker_options(document: &Document) -> Vec<TagPickerOption> {
    document
        .tags()
        .map(|tag| TagPickerOption::new(tag_value(tag.id()), tag.name().to_owned()))
        .collect()
}

/// The projects a task can be in: those that are not archived, and the one
/// it is in already.
pub fn project_options(document: &Document, current: Option<ProjectId>) -> Vec<ListboxOption> {
    document
        .projects()
        .filter(|project| !project.is_archived() || Some(project.id()) == current)
        .map(|project| ListboxOption::new(project_value(project.id()), project.name().to_owned()))
        .collect()
}
