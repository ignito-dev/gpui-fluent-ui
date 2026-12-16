use std::{error::Error, fmt};

use crate::{Date, Document, PersonId, ProjectColour, ProjectId, folded};

/// The maximum number of Unicode characters in a trimmed project name.
pub const PROJECT_NAME_LIMIT: usize = 80;

/// An editable project form. Validate it before presenting the final confirmation.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ProjectDraft {
    /// The proposed name. Leading and trailing whitespace is removed on save.
    pub name: String,
    /// The project description.
    pub description: String,
    /// The palette colour used to identify the project.
    pub colour: ProjectColour,
    /// The optional first day of the project.
    pub start_date: Option<Date>,
    /// The optional last day of the project.
    pub due_date: Option<Date>,
    /// The people selected for the project.
    pub members: std::collections::BTreeSet<PersonId>,
}

impl ProjectDraft {
    /// Starts a project form with a name and defaults for the remaining fields.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }
}

/// A page in the new-project form.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProjectStep {
    /// Name, description and colour.
    Details,
    /// Start and due dates.
    Schedule,
    /// People selected as project members.
    Members,
}

impl ProjectStep {
    /// The form steps in navigation order.
    pub const ALL: [Self; 3] = [Self::Details, Self::Schedule, Self::Members];
}

/// A form field that can receive a project validation message.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProjectField {
    /// The project name.
    Name,
    /// The project due date.
    DueDate,
    /// The project member selection.
    Members,
}

impl ProjectField {
    /// The form step containing this field.
    pub const fn step(self) -> ProjectStep {
        match self {
            Self::Name => ProjectStep::Details,
            Self::DueDate => ProjectStep::Schedule,
            Self::Members => ProjectStep::Members,
        }
    }
}

/// A user-facing validation message attached to a field.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectIssue {
    field: ProjectField,
    message: String,
}

impl ProjectIssue {
    /// The field to show the message beside.
    pub fn field(&self) -> ProjectField {
        self.field
    }

    /// The message ready to display beside the field.
    pub fn message(&self) -> &str {
        &self.message
    }
}

/// The field errors from validating all or part of a project form.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectErrors(Vec<ProjectIssue>);

impl ProjectErrors {
    /// All field errors in form order.
    pub fn issues(&self) -> &[ProjectIssue] {
        &self.0
    }

    /// The errors belonging to one form step.
    pub fn for_step(&self, step: ProjectStep) -> impl Iterator<Item = &ProjectIssue> {
        self.0
            .iter()
            .filter(move |issue| issue.field.step() == step)
    }

    /// The errors belonging to one field.
    pub fn for_field(&self, field: ProjectField) -> impl Iterator<Item = &ProjectIssue> {
        self.0.iter().filter(move |issue| issue.field == field)
    }
}

impl fmt::Display for ProjectErrors {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, issue) in self.0.iter().enumerate() {
            if index > 0 {
                formatter.write_str(". ")?;
            }
            formatter.write_str(issue.message())?;
        }
        Ok(())
    }
}

impl Error for ProjectErrors {}

impl Document {
    /// Validates every step of a new project form without modifying the document.
    pub fn validate_project(&self, draft: &ProjectDraft) -> Result<(), ProjectErrors> {
        self.validate_project_form(draft, None, &ProjectStep::ALL)
    }

    /// Validates one step of a new project form without modifying the document.
    pub fn validate_project_step(
        &self,
        draft: &ProjectDraft,
        step: ProjectStep,
    ) -> Result<(), ProjectErrors> {
        self.validate_project_form(draft, None, &[step])
    }

    pub(crate) fn validate_project_form(
        &self,
        draft: &ProjectDraft,
        editing: Option<ProjectId>,
        steps: &[ProjectStep],
    ) -> Result<(), ProjectErrors> {
        let mut issues = Vec::new();
        for step in steps {
            match step {
                ProjectStep::Details => {
                    let name = draft.name.trim();
                    let message = if name.is_empty() {
                        Some("Enter a project name".to_owned())
                    } else if name.chars().count() > PROJECT_NAME_LIMIT {
                        Some(format!(
                            "Use {PROJECT_NAME_LIMIT} characters or fewer for the project name"
                        ))
                    } else {
                        let key = folded(name);
                        self.projects()
                            .find(|project| {
                                Some(project.id()) != editing && folded(project.name()) == key
                            })
                            .map(|project| {
                                format!("A project named \"{}\" already exists", project.name())
                            })
                    };
                    if let Some(message) = message {
                        issues.push(ProjectIssue {
                            field: ProjectField::Name,
                            message,
                        });
                    }
                }
                ProjectStep::Schedule => {
                    if matches!((draft.start_date, draft.due_date), (Some(start), Some(due)) if due < start)
                    {
                        issues.push(ProjectIssue {
                            field: ProjectField::DueDate,
                            message: "The due date is before the start date. Choose a due date on or after the start date".to_owned(),
                        });
                    }
                }
                ProjectStep::Members => {
                    if draft.members.iter().any(|id| self.person(*id).is_none()) {
                        issues.push(ProjectIssue {
                            field: ProjectField::Members,
                            message: "A selected person no longer exists. Remove them from the member list".to_owned(),
                        });
                    }
                }
            }
        }
        if issues.is_empty() {
            Ok(())
        } else {
            Err(ProjectErrors(issues))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_step_and_field_errors_and_accepts_the_fixed_form() {
        let mut document = Document::new();
        document
            .create_project(ProjectDraft::new("  Roadmap  "))
            .unwrap();
        let stale = document.add_person("Rowan").unwrap();
        document.delete_person(stale).unwrap();
        let start = Date::new(2026, 7, 2).unwrap();
        let mut draft = ProjectDraft {
            start_date: Some(start),
            due_date: start.yesterday().ok(),
            ..ProjectDraft::new(" ROADMAP ")
        };
        draft.members.insert(stale);
        let errors = document.validate_project(&draft).unwrap_err();
        let messages: Vec<_> = errors.issues().iter().map(ProjectIssue::message).collect();
        assert_eq!(
            messages,
            [
                "A project named \"Roadmap\" already exists",
                "The due date is before the start date. Choose a due date on or after the start date",
                "A selected person no longer exists. Remove them from the member list",
            ]
        );
        assert_eq!(errors.for_field(ProjectField::Name).count(), 1);
        assert_eq!(errors.for_step(ProjectStep::Members).count(), 1);
        let schedule_only = document
            .validate_project_step(&draft, ProjectStep::Schedule)
            .unwrap_err();
        assert_eq!(schedule_only.issues(), &errors.issues()[1..2]);
        assert_eq!(
            document.create_project(draft.clone()),
            Err(crate::ModelError::InvalidProject(errors))
        );

        draft.name = "  \n ".into();
        let details = document
            .validate_project_step(&draft, ProjectStep::Details)
            .unwrap_err();
        assert_eq!(details.to_string(), "Enter a project name");
        draft.name = "é".repeat(PROJECT_NAME_LIMIT + 1);
        let details = document
            .validate_project_step(&draft, ProjectStep::Details)
            .unwrap_err();
        assert_eq!(
            details.to_string(),
            "Use 80 characters or fewer for the project name"
        );
        draft.name = format!("  {} ", "é".repeat(PROJECT_NAME_LIMIT));
        document
            .validate_project_step(&draft, ProjectStep::Details)
            .unwrap();
        draft.due_date = Some(start);
        draft.members.clear();
        let project = document.create_project(draft).unwrap();
        assert_eq!(
            document.project(project).unwrap().name().chars().count(),
            PROJECT_NAME_LIMIT
        );
    }
}
