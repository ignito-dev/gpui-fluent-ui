use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    error::Error,
    fmt,
};

use serde::{Deserialize, Serialize};
use unicode_segmentation::UnicodeSegmentation;

use crate::{Date, PROJECT_NAME_LIMIT, ProjectDraft, ProjectErrors, ProjectStep, folded};

macro_rules! ids {
    ($($(#[$doc:meta])* $name:ident),+ $(,)?) => {$(
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(u64);

        impl $name {
            /// Returns the document's numeric identifier for this record.
            pub const fn get(self) -> u64 {
                self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(formatter)
            }
        }
    )+};
}

ids! {
    /// Identifies a project within a document.
    ProjectId,
    /// Identifies a task within a document.
    TaskId,
    /// Identifies a person within a document.
    PersonId,
    /// Identifies a tag within a document.
    TagId,
    /// Identifies a checklist item within a document.
    ChecklistItemId,
}

/// The fixed palette available to projects.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectColour {
    /// Blue.
    #[default]
    Blue,
    /// Teal.
    Teal,
    /// Green.
    Green,
    /// Amber.
    Amber,
    /// Purple.
    Purple,
    /// Rose.
    Rose,
}

impl ProjectColour {
    /// Every project colour in palette order.
    pub const ALL: [Self; 6] = [
        Self::Blue,
        Self::Teal,
        Self::Green,
        Self::Amber,
        Self::Purple,
        Self::Rose,
    ];
}

/// A task's place in the workflow, ordered from not started to done.
#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Work has yet to begin.
    #[default]
    NotStarted,
    /// Work is underway.
    InProgress,
    /// An issue prevents further work.
    Blocked,
    /// Work is complete.
    Done,
}

impl Status {
    /// Every workflow status in sort order.
    pub const ALL: [Self; 4] = [
        Self::NotStarted,
        Self::InProgress,
        Self::Blocked,
        Self::Done,
    ];

    /// Whether the task still needs work.
    pub const fn is_open(self) -> bool {
        !matches!(self, Self::Done)
    }
}

/// A task's priority, ordered from low to urgent.
#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Priority {
    /// Low priority.
    Low,
    /// Normal priority.
    #[default]
    Medium,
    /// High priority.
    High,
    /// Urgent priority.
    Urgent,
}

impl Priority {
    /// Every priority in sort order.
    pub const ALL: [Self; 4] = [Self::Low, Self::Medium, Self::High, Self::Urgent];
}

/// An editable task form. The document validates its references when saving it.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct TaskDraft {
    /// The project this task belongs to.
    pub project: ProjectId,
    /// The task title. Leading and trailing whitespace is removed on save.
    pub title: String,
    /// The task's notes, including any line breaks.
    pub notes: String,
    /// The current workflow status.
    pub status: Status,
    /// The task's priority.
    pub priority: Priority,
    /// The day the task is due, if set.
    pub due_date: Option<Date>,
    /// The person responsible for the task, if assigned.
    pub assignee: Option<PersonId>,
    /// The tags applied to the task.
    pub tags: BTreeSet<TagId>,
}

impl TaskDraft {
    /// Starts a task form with a project and title, using normal priority.
    pub fn new(project: ProjectId, title: impl Into<String>) -> Self {
        Self {
            project,
            title: title.into(),
            notes: String::new(),
            status: Status::default(),
            priority: Priority::default(),
            due_date: None,
            assignee: None,
            tags: BTreeSet::new(),
        }
    }
}

/// A saved project.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Project {
    id: ProjectId,
    name: String,
    description: String,
    colour: ProjectColour,
    start_date: Option<Date>,
    due_date: Option<Date>,
    members: BTreeSet<PersonId>,
    archived: bool,
}

impl Project {
    /// The project's identifier.
    pub fn id(&self) -> ProjectId {
        self.id
    }
    /// The project's display name.
    pub fn name(&self) -> &str {
        &self.name
    }
    /// The project's description.
    pub fn description(&self) -> &str {
        &self.description
    }
    /// The project's palette colour.
    pub fn colour(&self) -> ProjectColour {
        self.colour
    }
    /// The optional start date.
    pub fn start_date(&self) -> Option<Date> {
        self.start_date
    }
    /// The optional due date.
    pub fn due_date(&self) -> Option<Date> {
        self.due_date
    }
    /// The identifiers of the project's members.
    pub fn members(&self) -> &BTreeSet<PersonId> {
        &self.members
    }
    /// Whether the project is archived.
    pub fn is_archived(&self) -> bool {
        self.archived
    }

    /// Copies editable values into a form for updating the project.
    pub fn to_draft(&self) -> ProjectDraft {
        ProjectDraft {
            name: self.name.clone(),
            description: self.description.clone(),
            colour: self.colour,
            start_date: self.start_date,
            due_date: self.due_date,
            members: self.members.clone(),
        }
    }

    fn from_draft(id: ProjectId, draft: ProjectDraft, archived: bool) -> Self {
        Self {
            id,
            name: draft.name.trim().to_owned(),
            description: draft.description,
            colour: draft.colour,
            start_date: draft.start_date,
            due_date: draft.due_date,
            members: draft.members,
            archived,
        }
    }
}

/// A saved task, including its checklist and lifecycle dates.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Task {
    id: TaskId,
    #[serde(flatten)]
    draft: TaskDraft,
    checklist: Vec<ChecklistItem>,
    created_date: Date,
    completed_date: Option<Date>,
}

impl Task {
    /// The task's identifier.
    pub fn id(&self) -> TaskId {
        self.id
    }
    /// The project this task belongs to.
    pub fn project(&self) -> ProjectId {
        self.draft.project
    }
    /// The task title.
    pub fn title(&self) -> &str {
        &self.draft.title
    }
    /// The task's notes.
    pub fn notes(&self) -> &str {
        &self.draft.notes
    }
    /// The task's workflow status.
    pub fn status(&self) -> Status {
        self.draft.status
    }
    /// The task's priority.
    pub fn priority(&self) -> Priority {
        self.draft.priority
    }
    /// The optional due date.
    pub fn due_date(&self) -> Option<Date> {
        self.draft.due_date
    }
    /// The person responsible, if assigned.
    pub fn assignee(&self) -> Option<PersonId> {
        self.draft.assignee
    }
    /// The identifiers of the applied tags.
    pub fn tags(&self) -> &BTreeSet<TagId> {
        &self.draft.tags
    }
    /// The checklist items in their display order.
    pub fn checklist(&self) -> &[ChecklistItem] {
        &self.checklist
    }
    /// The date the task was created.
    pub fn created_date(&self) -> Date {
        self.created_date
    }
    /// The date the task most recently changed to done, if it is still done.
    pub fn completed_date(&self) -> Option<Date> {
        self.completed_date
    }

    /// Copies editable fields into a form for updating the task.
    pub fn to_draft(&self) -> TaskDraft {
        self.draft.clone()
    }

    fn change_status(&mut self, status: Status, today: Date) {
        if status != self.status() {
            self.draft.status = status;
            self.completed_date = (status == Status::Done).then_some(today);
        }
    }
}

/// One step in a task's checklist.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ChecklistItem {
    id: ChecklistItemId,
    title: String,
    done: bool,
}

impl ChecklistItem {
    /// The item's identifier.
    pub fn id(&self) -> ChecklistItemId {
        self.id
    }
    /// The text shown beside the checkbox.
    pub fn title(&self) -> &str {
        &self.title
    }
    /// Whether the item has been checked off.
    pub fn is_done(&self) -> bool {
        self.done
    }
}

/// A person who can be assigned work or selected for the local account.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Person {
    id: PersonId,
    name: String,
}

impl Person {
    /// The person's identifier.
    pub fn id(&self) -> PersonId {
        self.id
    }
    /// The person's display name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Uppercase initials from the first and last words, or just one initial for a single word.
    ///
    /// The first grapheme of each selected word is kept together, including combining marks.
    pub fn initials(&self) -> String {
        let mut words = self.name.split_whitespace();
        let first = words.next().and_then(|word| word.graphemes(true).next());
        let last = words
            .next_back()
            .and_then(|word| word.graphemes(true).next());
        first
            .into_iter()
            .chain(last)
            .flat_map(str::chars)
            .flat_map(char::to_uppercase)
            .collect()
    }
}

/// A named label that can be applied to tasks.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Tag {
    id: TagId,
    name: String,
}

impl Tag {
    /// The tag's identifier.
    pub fn id(&self) -> TagId {
        self.id
    }
    /// The tag's display name.
    pub fn name(&self) -> &str {
        &self.name
    }
}

/// An operation that could not be applied to the document.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ModelError {
    /// One or more fields of the project form need attention.
    InvalidProject(ProjectErrors),
    /// The referenced project does not exist.
    MissingProject(ProjectId),
    /// The referenced task does not exist.
    MissingTask(TaskId),
    /// The referenced person does not exist.
    MissingPerson(PersonId),
    /// The referenced tag does not exist.
    MissingTag(TagId),
    /// The referenced checklist item does not belong to the task.
    MissingChecklistItem(ChecklistItemId),
    /// The project still contains tasks.
    ProjectContainsTasks(ProjectId),
    /// The task title is empty after trimming.
    EmptyTaskTitle,
    /// The checklist item title is empty after trimming.
    EmptyChecklistTitle,
    /// The person's name is empty after trimming.
    EmptyPersonName,
    /// The tag name is empty after trimming.
    EmptyTagName,
    /// A tag already has the proposed name, ignoring case.
    DuplicateTagName(String),
    /// The document has no more identifiers to allocate.
    IdsExhausted,
}

impl fmt::Display for ModelError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidProject(errors) => errors.fmt(formatter),
            Self::MissingProject(id) => write!(formatter, "Project {id} does not exist"),
            Self::MissingTask(id) => write!(formatter, "Task {id} does not exist"),
            Self::MissingPerson(id) => write!(formatter, "Person {id} does not exist"),
            Self::MissingTag(id) => write!(formatter, "Tag {id} does not exist"),
            Self::MissingChecklistItem(id) => write!(
                formatter,
                "Checklist item {id} does not belong to this task"
            ),
            Self::ProjectContainsTasks(id) => write!(
                formatter,
                "Move or delete the tasks in project {id} before deleting it"
            ),
            Self::EmptyTaskTitle => formatter.write_str("Enter a task title"),
            Self::EmptyChecklistTitle => formatter.write_str("Enter a checklist item title"),
            Self::EmptyPersonName => formatter.write_str("Enter a person's name"),
            Self::EmptyTagName => formatter.write_str("Enter a tag name"),
            Self::DuplicateTagName(name) => {
                write!(formatter, "A tag named \"{name}\" already exists")
            }
            Self::IdsExhausted => formatter.write_str("This workspace has run out of identifiers"),
        }
    }
}

impl Error for ModelError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::InvalidProject(errors) => Some(errors),
            _ => None,
        }
    }
}

/// Planner's projects, tasks, people, tags and selected local account.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Document {
    data: DocumentData,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub(crate) struct DocumentData {
    next_id: u64,
    active_person: Option<PersonId>,
    #[serde(with = "entities")]
    projects: BTreeMap<ProjectId, Project>,
    #[serde(with = "entities")]
    tasks: BTreeMap<TaskId, Task>,
    #[serde(with = "entities")]
    people: BTreeMap<PersonId, Person>,
    #[serde(with = "entities")]
    tags: BTreeMap<TagId, Tag>,
}

mod entities {
    use super::*;
    use serde::{Deserializer, Serializer, de::Error as _};

    pub(super) trait Entity {
        type Id: Copy + Ord + fmt::Display;
        fn id(&self) -> Self::Id;
    }

    macro_rules! entities {
        ($($entity:ident: $id:ty),+) => {$(
            impl Entity for $entity {
                type Id = $id;
                fn id(&self) -> Self::Id { self.id }
            }
        )+};
    }

    entities!(Project: ProjectId, Task: TaskId, Person: PersonId, Tag: TagId);

    pub(super) fn serialize<S, T>(
        records: &BTreeMap<T::Id, T>,
        serializer: S,
    ) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
        T: Entity + Serialize,
    {
        serializer.collect_seq(records.values())
    }

    pub(super) fn deserialize<'de, D, T>(deserializer: D) -> Result<BTreeMap<T::Id, T>, D::Error>
    where
        D: Deserializer<'de>,
        T: Entity + Deserialize<'de>,
    {
        let mut records = BTreeMap::new();
        for record in Vec::<T>::deserialize(deserializer)? {
            let id = record.id();
            if records.insert(id, record).is_some() {
                return Err(D::Error::custom(format!(
                    "Identifier {id} is used more than once"
                )));
            }
        }
        Ok(records)
    }
}

impl Default for Document {
    fn default() -> Self {
        Self::new()
    }
}

impl Document {
    /// Creates an empty local document with no person selected.
    pub fn new() -> Self {
        Self {
            data: DocumentData {
                next_id: 1,
                active_person: None,
                projects: BTreeMap::new(),
                tasks: BTreeMap::new(),
                people: BTreeMap::new(),
                tags: BTreeMap::new(),
            },
        }
    }

    /// All projects, including archived projects, in identifier order.
    pub fn projects(&self) -> impl ExactSizeIterator<Item = &Project> {
        self.data.projects.values()
    }

    /// All tasks in identifier order.
    pub fn tasks(&self) -> impl ExactSizeIterator<Item = &Task> {
        self.data.tasks.values()
    }

    /// All people in identifier order.
    pub fn people(&self) -> impl ExactSizeIterator<Item = &Person> {
        self.data.people.values()
    }

    /// All tags in identifier order.
    pub fn tags(&self) -> impl ExactSizeIterator<Item = &Tag> {
        self.data.tags.values()
    }

    /// Looks up a project by identifier.
    pub fn project(&self, id: ProjectId) -> Option<&Project> {
        self.data.projects.get(&id)
    }

    /// Looks up a task by identifier.
    pub fn task(&self, id: TaskId) -> Option<&Task> {
        self.data.tasks.get(&id)
    }

    /// Looks up a person by identifier.
    pub fn person(&self, id: PersonId) -> Option<&Person> {
        self.data.people.get(&id)
    }

    /// Looks up a tag by identifier.
    pub fn tag(&self, id: TagId) -> Option<&Tag> {
        self.data.tags.get(&id)
    }

    /// Returns the person chosen for the local account menu, if set.
    pub fn active_person(&self) -> Option<&Person> {
        self.data.active_person.and_then(|id| self.person(id))
    }

    /// Selects a person for the local account menu, or clears the selection.
    pub fn set_active_person(&mut self, person: Option<PersonId>) -> Result<(), ModelError> {
        if let Some(id) = person {
            self.require_person(id)?;
        }
        self.data.active_person = person;
        Ok(())
    }

    /// Validates the form and saves a new project.
    pub fn create_project(&mut self, draft: ProjectDraft) -> Result<ProjectId, ModelError> {
        self.validate_project(&draft)
            .map_err(ModelError::InvalidProject)?;
        let id = ProjectId(self.reserve_ids(1)?);
        self.data
            .projects
            .insert(id, Project::from_draft(id, draft, false));
        Ok(id)
    }

    /// Validates and replaces the editable fields of an existing project.
    pub fn update_project(&mut self, id: ProjectId, draft: ProjectDraft) -> Result<(), ModelError> {
        let archived = self.require_project(id)?.is_archived();
        self.validate_project_form(&draft, Some(id), &ProjectStep::ALL)
            .map_err(ModelError::InvalidProject)?;
        self.data
            .projects
            .insert(id, Project::from_draft(id, draft, archived));
        Ok(())
    }

    /// Archives or restores a project. Its tasks and members are kept.
    pub fn set_project_archived(
        &mut self,
        id: ProjectId,
        archived: bool,
    ) -> Result<(), ModelError> {
        self.data
            .projects
            .get_mut(&id)
            .ok_or(ModelError::MissingProject(id))?
            .archived = archived;
        Ok(())
    }

    /// Deletes a project once all of its tasks have been moved or deleted.
    pub fn delete_project(&mut self, id: ProjectId) -> Result<(), ModelError> {
        self.require_project(id)?;
        if self.tasks().any(|task| task.project() == id) {
            return Err(ModelError::ProjectContainsTasks(id));
        }
        self.data.projects.remove(&id);
        Ok(())
    }

    /// Creates a task with an empty checklist and stamps its lifecycle dates with today.
    pub fn create_task(&mut self, mut draft: TaskDraft, today: Date) -> Result<TaskId, ModelError> {
        self.check_task_draft(&draft)?;
        draft.title = draft.title.trim().to_owned();
        let id = TaskId(self.reserve_ids(1)?);
        let completed_date = (draft.status == Status::Done).then_some(today);
        self.data.tasks.insert(
            id,
            Task {
                id,
                draft,
                checklist: Vec::new(),
                created_date: today,
                completed_date,
            },
        );
        Ok(id)
    }

    /// Replaces the editable fields, preserving checklist and creation date.
    ///
    /// A new transition to done stamps today. Reopening clears the completion date.
    pub fn update_task(
        &mut self,
        id: TaskId,
        mut draft: TaskDraft,
        today: Date,
    ) -> Result<(), ModelError> {
        self.require_task(id)?;
        self.check_task_draft(&draft)?;
        draft.title = draft.title.trim().to_owned();
        let task = self.edit_task(id)?;
        task.change_status(draft.status, today);
        task.draft = draft;
        Ok(())
    }

    /// Sets the status and updates the completion date if the status changes.
    pub fn set_task_status(
        &mut self,
        id: TaskId,
        status: Status,
        today: Date,
    ) -> Result<(), ModelError> {
        self.edit_task(id)?.change_status(status, today);
        Ok(())
    }

    /// Sets the priority of a task.
    pub fn set_task_priority(&mut self, id: TaskId, priority: Priority) -> Result<(), ModelError> {
        self.edit_task(id)?.draft.priority = priority;
        Ok(())
    }

    /// Moves a task to an existing project, keeping its assignment and other details.
    pub fn move_task(&mut self, id: TaskId, project: ProjectId) -> Result<(), ModelError> {
        self.require_project(project)?;
        self.edit_task(id)?.draft.project = project;
        Ok(())
    }

    /// Copies a task into the same project with a new title suffix, status and checklist identifiers.
    ///
    /// The duplicate starts today with status not started and all checklist items unchecked.
    pub fn duplicate_task(&mut self, id: TaskId, today: Date) -> Result<TaskId, ModelError> {
        let mut copy = self.require_task(id)?.clone();
        let item_count =
            u64::try_from(copy.checklist.len()).map_err(|_| ModelError::IdsExhausted)?;
        let count = item_count.checked_add(1).ok_or(ModelError::IdsExhausted)?;
        let first_id = self.reserve_ids(count)?;
        copy.id = TaskId(first_id);
        copy.draft.title.push_str(" (copy)");
        copy.draft.status = Status::NotStarted;
        copy.created_date = today;
        copy.completed_date = None;
        for (item, next_id) in copy
            .checklist
            .iter_mut()
            .zip((first_id + 1)..self.data.next_id)
        {
            item.id = ChecklistItemId(next_id);
            item.done = false;
        }
        let id = copy.id;
        self.data.tasks.insert(id, copy);
        Ok(id)
    }

    /// Deletes a task and its checklist.
    pub fn delete_task(&mut self, id: TaskId) -> Result<(), ModelError> {
        self.data
            .tasks
            .remove(&id)
            .ok_or(ModelError::MissingTask(id))?;
        Ok(())
    }

    /// Appends a new unchecked item to a task's checklist.
    pub fn add_checklist_item(
        &mut self,
        task: TaskId,
        title: &str,
    ) -> Result<ChecklistItemId, ModelError> {
        self.require_task(task)?;
        let title = required(title, ModelError::EmptyChecklistTitle)?.to_owned();
        let id = ChecklistItemId(self.reserve_ids(1)?);
        self.edit_task(task)?.checklist.push(ChecklistItem {
            id,
            title,
            done: false,
        });
        Ok(id)
    }

    /// Replaces the title and checked state of a checklist item.
    pub fn update_checklist_item(
        &mut self,
        task: TaskId,
        id: ChecklistItemId,
        title: &str,
        done: bool,
    ) -> Result<(), ModelError> {
        let title = required(title, ModelError::EmptyChecklistTitle)?;
        let item = self.edit_checklist_item(task, id)?;
        item.title = title.to_owned();
        item.done = done;
        Ok(())
    }

    /// Changes the checked state of a checklist item.
    pub fn set_checklist_item_done(
        &mut self,
        task: TaskId,
        id: ChecklistItemId,
        done: bool,
    ) -> Result<(), ModelError> {
        self.edit_checklist_item(task, id)?.done = done;
        Ok(())
    }

    /// Removes an item from the task's checklist.
    pub fn delete_checklist_item(
        &mut self,
        task: TaskId,
        id: ChecklistItemId,
    ) -> Result<(), ModelError> {
        let checklist = &mut self.edit_task(task)?.checklist;
        let index = checklist
            .iter()
            .position(|item| item.id() == id)
            .ok_or(ModelError::MissingChecklistItem(id))?;
        checklist.remove(index);
        Ok(())
    }

    /// Creates a person using their trimmed display name.
    pub fn add_person(&mut self, name: &str) -> Result<PersonId, ModelError> {
        let name = required(name, ModelError::EmptyPersonName)?.to_owned();
        let id = PersonId(self.reserve_ids(1)?);
        self.data.people.insert(id, Person { id, name });
        Ok(id)
    }

    /// Replaces a person's display name.
    pub fn rename_person(&mut self, id: PersonId, name: &str) -> Result<(), ModelError> {
        let name = required(name, ModelError::EmptyPersonName)?;
        self.data
            .people
            .get_mut(&id)
            .ok_or(ModelError::MissingPerson(id))?
            .name = name.to_owned();
        Ok(())
    }

    /// Deletes a person, unassigns their tasks and removes them from project membership and the account menu.
    pub fn delete_person(&mut self, id: PersonId) -> Result<(), ModelError> {
        self.data
            .people
            .remove(&id)
            .ok_or(ModelError::MissingPerson(id))?;
        for task in self.data.tasks.values_mut() {
            if task.assignee() == Some(id) {
                task.draft.assignee = None;
            }
        }
        for project in self.data.projects.values_mut() {
            project.members.remove(&id);
        }
        if self.data.active_person == Some(id) {
            self.data.active_person = None;
        }
        Ok(())
    }

    /// Creates a tag with a trimmed name that is unique ignoring case.
    pub fn add_tag(&mut self, name: &str) -> Result<TagId, ModelError> {
        let name = self.check_tag_name(name, None)?.to_owned();
        let id = TagId(self.reserve_ids(1)?);
        self.data.tags.insert(id, Tag { id, name });
        Ok(id)
    }

    /// Renames a tag while keeping it applied to the same tasks.
    pub fn rename_tag(&mut self, id: TagId, name: &str) -> Result<(), ModelError> {
        let name = self.check_tag_name(name, Some(id))?;
        self.data
            .tags
            .get_mut(&id)
            .ok_or(ModelError::MissingTag(id))?
            .name = name.to_owned();
        Ok(())
    }

    /// Deletes a tag and removes it from every task.
    pub fn delete_tag(&mut self, id: TagId) -> Result<(), ModelError> {
        self.data
            .tags
            .remove(&id)
            .ok_or(ModelError::MissingTag(id))?;
        for task in self.data.tasks.values_mut() {
            task.draft.tags.remove(&id);
        }
        Ok(())
    }

    fn require_project(&self, id: ProjectId) -> Result<&Project, ModelError> {
        self.project(id).ok_or(ModelError::MissingProject(id))
    }

    fn require_task(&self, id: TaskId) -> Result<&Task, ModelError> {
        self.task(id).ok_or(ModelError::MissingTask(id))
    }

    fn require_person(&self, id: PersonId) -> Result<&Person, ModelError> {
        self.person(id).ok_or(ModelError::MissingPerson(id))
    }

    fn check_task_draft(&self, draft: &TaskDraft) -> Result<(), ModelError> {
        required(&draft.title, ModelError::EmptyTaskTitle)?;
        self.require_project(draft.project)?;
        if let Some(assignee) = draft.assignee {
            self.require_person(assignee)?;
        }
        for &id in &draft.tags {
            self.tag(id).ok_or(ModelError::MissingTag(id))?;
        }
        Ok(())
    }

    fn check_tag_name<'a>(
        &self,
        name: &'a str,
        editing: Option<TagId>,
    ) -> Result<&'a str, ModelError> {
        let name = required(name, ModelError::EmptyTagName)?;
        let key = folded(name);
        if let Some(tag) = self
            .tags()
            .find(|tag| Some(tag.id()) != editing && folded(tag.name()) == key)
        {
            return Err(ModelError::DuplicateTagName(tag.name().to_owned()));
        }
        Ok(name)
    }

    fn edit_task(&mut self, id: TaskId) -> Result<&mut Task, ModelError> {
        self.data
            .tasks
            .get_mut(&id)
            .ok_or(ModelError::MissingTask(id))
    }

    fn edit_checklist_item(
        &mut self,
        task: TaskId,
        id: ChecklistItemId,
    ) -> Result<&mut ChecklistItem, ModelError> {
        self.edit_task(task)?
            .checklist
            .iter_mut()
            .find(|item| item.id() == id)
            .ok_or(ModelError::MissingChecklistItem(id))
    }

    fn reserve_ids(&mut self, count: u64) -> Result<u64, ModelError> {
        let first = self.data.next_id;
        self.data.next_id = first.checked_add(count).ok_or(ModelError::IdsExhausted)?;
        Ok(first)
    }

    pub(crate) fn data(&self) -> &DocumentData {
        &self.data
    }

    pub(crate) fn from_data(data: DocumentData) -> Result<Self, String> {
        let document = Self { data };
        document.check_integrity()?;
        Ok(document)
    }

    fn check_integrity(&self) -> Result<(), String> {
        if self.data.next_id == 0 {
            return Err("The next identifier must be greater than zero".to_owned());
        }
        let mut all_ids = HashSet::new();
        let mut check_id = |id| {
            if id == 0 || id >= self.data.next_id {
                return Err(format!("Identifier {id} is outside the allocated range"));
            }
            if !all_ids.insert(id) {
                return Err(format!("Identifier {id} is used more than once"));
            }
            Ok(())
        };
        let mut project_names = HashSet::new();
        for project in self.projects() {
            let id = project.id();
            check_id(id.get())?;
            check_saved_name(project.name(), "Project", id)?;
            if project.name().chars().count() > PROJECT_NAME_LIMIT {
                return Err(format!(
                    "Project {id} has a name longer than {PROJECT_NAME_LIMIT} characters"
                ));
            }
            if !project_names.insert(folded(project.name())) {
                return Err(format!(
                    "A project named \"{}\" already exists",
                    project.name()
                ));
            }
            if matches!((project.start_date(), project.due_date()), (Some(start), Some(due)) if due < start)
            {
                return Err(format!("Project {id} is due before it starts"));
            }
            for &member in project.members() {
                self.require_person(member)
                    .map_err(|error| format!("Project {id} has an invalid member. {error}"))?;
            }
        }
        for person in self.people() {
            check_id(person.id().get())?;
            check_saved_name(person.name(), "Person", person.id())?;
        }
        if let Some(id) = self.data.active_person {
            self.require_person(id)
                .map_err(|error| format!("The local account is invalid. {error}"))?;
        }
        let mut tag_names = HashSet::new();
        for tag in self.tags() {
            check_id(tag.id().get())?;
            check_saved_name(tag.name(), "Tag", tag.id())?;
            if !tag_names.insert(folded(tag.name())) {
                return Err(format!("A tag named \"{}\" already exists", tag.name()));
            }
        }
        for task in self.tasks() {
            let id = task.id();
            check_id(id.get())?;
            check_saved_name(task.title(), "Task", id)?;
            self.check_task_draft(&task.draft)
                .map_err(|error| format!("Task {id} is invalid. {error}"))?;
            if (task.status() == Status::Done) != task.completed_date().is_some() {
                return Err(format!(
                    "Task {id} has a completion date that disagrees with its status"
                ));
            }
            for item in task.checklist() {
                check_id(item.id().get())?;
                check_saved_name(item.title(), "Checklist item", item.id())?;
            }
        }
        Ok(())
    }
}

fn required(text: &str, problem: ModelError) -> Result<&str, ModelError> {
    let text = text.trim();
    if text.is_empty() {
        Err(problem)
    } else {
        Ok(text)
    }
}

fn check_saved_name(name: &str, kind: &str, id: impl fmt::Display) -> Result<(), String> {
    if name.is_empty() || name.trim() != name {
        Err(format!("{kind} {id} needs a non-empty, trimmed name"))
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(day: i8) -> Date {
        Date::new(2026, 5, day).unwrap()
    }

    #[test]
    fn lifecycle_and_checklist_edits_keep_the_task_consistent() {
        let mut document = Document::new();
        let project = document
            .create_project(ProjectDraft::new("Repairs"))
            .unwrap();
        let task = document
            .create_task(TaskDraft::new(project, "  Mend the bench  "), day(1))
            .unwrap();
        let first = document
            .add_checklist_item(task, "  Check fixings  ")
            .unwrap();
        let second = document
            .add_checklist_item(task, "Make a cut list")
            .unwrap();
        assert_eq!(document.task(task).unwrap().title(), "Mend the bench");
        assert_eq!(
            document.task(task).unwrap().checklist()[0].title(),
            "Check fixings"
        );
        document
            .update_checklist_item(task, first, "Check old fixings", true)
            .unwrap();
        document
            .set_checklist_item_done(task, second, true)
            .unwrap();

        document
            .set_task_status(task, Status::Done, day(2))
            .unwrap();
        document
            .set_task_status(task, Status::Done, day(3))
            .unwrap();
        let mut edit = document.task(task).unwrap().to_draft();
        edit.notes = "Use the spare timber.\nAsk before cutting.".into();
        edit.due_date = Some(day(21));
        document.update_task(task, edit, day(4)).unwrap();
        let saved = document.task(task).unwrap();
        assert_eq!(saved.created_date(), day(1));
        assert_eq!(saved.completed_date(), Some(day(2)));
        assert_eq!(saved.due_date(), Some(day(21)));
        assert!(saved.checklist().iter().all(ChecklistItem::is_done));

        let mut edit = saved.to_draft();
        edit.status = Status::Blocked;
        document.update_task(task, edit, day(5)).unwrap();
        assert_eq!(document.task(task).unwrap().completed_date(), None);
        document
            .set_task_status(task, Status::Done, day(6))
            .unwrap();
        assert_eq!(document.task(task).unwrap().completed_date(), Some(day(6)));

        document.delete_checklist_item(task, first).unwrap();
        assert_eq!(document.task(task).unwrap().checklist()[0].id(), second);
        assert_eq!(
            document.delete_checklist_item(task, first),
            Err(ModelError::MissingChecklistItem(first))
        );
        assert_eq!(
            document.add_checklist_item(task, " \t "),
            Err(ModelError::EmptyChecklistTitle)
        );
        document.delete_task(task).unwrap();
        assert_eq!(
            document.delete_task(task),
            Err(ModelError::MissingTask(task))
        );

        let mut completed_draft = TaskDraft::new(project, "Inspect the bench");
        completed_draft.status = Status::Done;
        let completed = document.create_task(completed_draft, day(7)).unwrap();
        assert!(completed > task);
        assert_eq!(
            document.task(completed).unwrap().completed_date(),
            Some(day(7))
        );
    }

    #[test]
    fn move_copy_and_delete_preserve_references() {
        let mut document = Document::new();
        let original_project = document
            .create_project(ProjectDraft::new("Woodwork"))
            .unwrap();
        let target = document
            .create_project(ProjectDraft::new("Repairs"))
            .unwrap();
        let person = document.add_person("Mia Fernbank").unwrap();
        let tag = document.add_tag("Wood").unwrap();
        let mut draft = TaskDraft::new(original_project, "Repair a jig");
        draft.notes = "Use the spare fixings.".into();
        draft.status = Status::Done;
        draft.assignee = Some(person);
        draft.tags.insert(tag);
        draft.due_date = Some(day(6));
        let task = document.create_task(draft, day(2)).unwrap();
        let item = document
            .add_checklist_item(task, "Check the drill bit")
            .unwrap();
        document.set_checklist_item_done(task, item, true).unwrap();
        document.set_task_priority(task, Priority::Urgent).unwrap();
        assert_eq!(
            document.delete_project(original_project),
            Err(ModelError::ProjectContainsTasks(original_project))
        );
        document.move_task(task, target).unwrap();
        document.delete_project(original_project).unwrap();

        let copy_id = document.duplicate_task(task, day(3)).unwrap();
        let original = document.task(task).unwrap();
        let copy = document.task(copy_id).unwrap();
        assert_eq!(copy.title(), "Repair a jig (copy)");
        assert_eq!(copy.project(), target);
        assert_eq!(copy.notes(), original.notes());
        assert_eq!(copy.priority(), Priority::Urgent);
        assert_eq!(copy.assignee(), Some(person));
        assert_eq!(copy.tags(), original.tags());
        assert_eq!(copy.due_date(), original.due_date());
        assert_eq!(copy.created_date(), day(3));
        assert_eq!(copy.status(), Status::NotStarted);
        assert_eq!(copy.completed_date(), None);
        assert_eq!(copy.checklist()[0].title(), original.checklist()[0].title());
        assert_ne!(copy.checklist()[0].id(), item);
        assert!(!copy.checklist()[0].is_done());
        assert!(original.checklist()[0].is_done());
        assert_eq!(
            document.set_checklist_item_done(copy_id, item, true),
            Err(ModelError::MissingChecklistItem(item))
        );

        document.set_project_archived(target, true).unwrap();
        let mut draft = document.project(target).unwrap().to_draft();
        draft.colour = ProjectColour::Teal;
        draft.description = "Shared repairs".into();
        document.update_project(target, draft).unwrap();
        let archived = document.project(target).unwrap();
        assert!(archived.is_archived());
        assert_eq!(archived.colour(), ProjectColour::Teal);
        assert_eq!(archived.description(), "Shared repairs");
        assert_eq!(document.tasks().count(), 2);
        document.set_project_archived(target, false).unwrap();
        assert!(!document.project(target).unwrap().is_archived());
    }

    #[test]
    fn people_and_tags_can_be_renamed_and_are_cleaned_up_when_deleted() {
        let mut document = Document::new();
        let person = document.add_person("  élan  ").unwrap();
        assert_eq!(document.person(person).unwrap().initials(), "É");
        document
            .rename_person(person, "  e\u{301}lodie  山本  νεφέλη   ")
            .unwrap();
        assert_eq!(document.person(person).unwrap().initials(), "E\u{301}Ν");
        assert_eq!(
            document.person(person).unwrap().name(),
            "e\u{301}lodie  山本  νεφέλη"
        );
        assert_eq!(
            document.rename_person(person, " "),
            Err(ModelError::EmptyPersonName)
        );
        assert_eq!(document.add_person(""), Err(ModelError::EmptyPersonName));
        document.set_active_person(Some(person)).unwrap();
        let mut draft = ProjectDraft::new("Plans");
        draft.members.insert(person);
        let project = document.create_project(draft).unwrap();
        let tag = document.add_tag("  Straße  ").unwrap();
        assert_eq!(
            document.add_tag("STRASSE"),
            Err(ModelError::DuplicateTagName("Straße".into()))
        );
        assert_eq!(document.add_tag(" "), Err(ModelError::EmptyTagName));
        let other = document.add_tag("Facilities").unwrap();
        let mut task = TaskDraft::new(project, "Arrange access");
        task.assignee = Some(person);
        task.tags.extend([tag, other]);
        let first = document.create_task(task.clone(), day(1)).unwrap();
        let second = document.create_task(task, day(1)).unwrap();
        document.rename_tag(tag, "STRASSE").unwrap();
        assert_eq!(
            document.rename_tag(other, "strasse"),
            Err(ModelError::DuplicateTagName("STRASSE".into()))
        );
        document.rename_tag(tag, "  Access  ").unwrap();
        assert_eq!(document.tag(tag).unwrap().name(), "Access");

        document.delete_person(person).unwrap();
        document.delete_tag(tag).unwrap();
        assert!(document.person(person).is_none());
        assert!(document.tag(tag).is_none());
        assert!(document.active_person().is_none());
        assert_eq!(
            document.set_active_person(Some(person)),
            Err(ModelError::MissingPerson(person))
        );
        assert_eq!(
            document.delete_person(person),
            Err(ModelError::MissingPerson(person))
        );
        assert_eq!(document.delete_tag(tag), Err(ModelError::MissingTag(tag)));
        assert!(document.project(project).unwrap().members().is_empty());
        for id in [first, second] {
            let task = document.task(id).unwrap();
            assert_eq!(task.assignee(), None);
            assert_eq!(task.tags(), &BTreeSet::from([other]));
        }
    }

    #[test]
    fn invalid_mutations_and_exhausted_copy_leave_the_document_unchanged() {
        let mut document = Document::new();
        let project = document
            .create_project(ProjectDraft::new("Repairs"))
            .unwrap();
        let missing_project = document
            .create_project(ProjectDraft::new("Unused"))
            .unwrap();
        document.delete_project(missing_project).unwrap();
        let person = document.add_person("Perry").unwrap();
        document.delete_person(person).unwrap();
        let tag = document.add_tag("Supplies").unwrap();
        document.delete_tag(tag).unwrap();
        let task = document
            .create_task(TaskDraft::new(project, "Polish a door"), day(1))
            .unwrap();
        document.add_checklist_item(task, "Remove old wax").unwrap();

        let before = document.clone();
        assert_eq!(
            document.create_task(TaskDraft::new(project, " "), day(1)),
            Err(ModelError::EmptyTaskTitle)
        );
        assert_eq!(
            document.move_task(task, missing_project),
            Err(ModelError::MissingProject(missing_project))
        );
        let mut invalid = document.task(task).unwrap().to_draft();
        invalid.assignee = Some(person);
        assert_eq!(
            document.update_task(task, invalid, day(1)),
            Err(ModelError::MissingPerson(person))
        );
        let mut invalid = document.task(task).unwrap().to_draft();
        invalid.tags.insert(tag);
        assert_eq!(
            document.update_task(task, invalid, day(1)),
            Err(ModelError::MissingTag(tag))
        );
        let invalid = TaskDraft::new(missing_project, "Future work");
        assert_eq!(
            document.create_task(invalid, day(1)),
            Err(ModelError::MissingProject(missing_project))
        );
        assert_eq!(document, before);

        document.data.next_id = u64::MAX - 1;
        let before = document.clone();
        assert_eq!(
            document.duplicate_task(task, day(2)),
            Err(ModelError::IdsExhausted)
        );
        assert_eq!(document, before);
        let last = document.add_tag("Last identifier").unwrap();
        assert_eq!(last.get(), u64::MAX - 1);
        assert_eq!(
            document.add_person("Too late"),
            Err(ModelError::IdsExhausted)
        );
        document.check_integrity().unwrap();
    }
}
