//! Validate each step before advancing. Keep previously visited fields
//! under live validation so corrections immediately clear their errors.
//! DatePicker restores invalid text on blur, so retain its error until the
//! next attempt to advance. Backward navigation always remains available.

use std::collections::BTreeSet;

use gpui_fluent_ui::base::input::{InputEvent, InputState, TextareaState};
use gpui_fluent_ui::base::{CheckboxState, DialogHandle, h_flex, v_flex};
use gpui_fluent_ui::component::layout::SizeClass;
use gpui_fluent_ui::component::{
    Avatar, AvatarColor, AvatarShape, AvatarSize, Button, Checkbox, DatePickerError,
    DatePickerInput, DatePickerState, Dialog, Field, FieldValidationState, Input, MessageBar,
    MessageBarIntent, Radio, RadioGroup, RadioGroupLayout, Sizable as _, Spinner, SpinnerSize,
    Swatch, SwatchPicker, SwatchShape, Tab, TabList, Text, TextRole, Textarea, Toast,
};
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{
    App, AppContext as _, Background, Context, Entity, EventEmitter, IntoElement,
    ParentElement as _, Render, SharedString, Styled as _, Subscription, Window, div,
    prelude::FluentBuilder as _,
};
use planner_core::{
    Date, PROJECT_NAME_LIMIT, PersonId, ProjectColour, ProjectDraft, ProjectErrors, ProjectField,
    ProjectId, ProjectStep, WorkspaceMode,
};

use crate::form;
use crate::layout::DIALOG_WIDTH;
use crate::metrics::Space;
use crate::route::{Request, Route, Scope};
use crate::store::{Store, StoreEvent};

/// Element ids a test finds the dialog's parts by.
pub mod id {
    pub const DIALOG: &str = "new-project-dialog";
    pub const STEPS: &str = "project-steps";
    pub const NAME: &str = "project-name";
    pub const DESCRIPTION: &str = "project-description";
    pub const COLOUR: &str = "project-colour";
    /// The start date's picker; its field is the picker's `trigger` part.
    pub const START: &str = "project-start";
    pub const DUE: &str = "project-due";
    pub const MEMBERS: &str = "project-members";
    pub const EVERYONE: &str = "project-everyone";
    pub const SUMMARY: &str = "project-problems";
    pub const SAVE_FAILED: &str = "project-save-failed";
    pub const SAVING: &str = "project-saving";
    pub const CANCEL: &str = "project-cancel";
    pub const BACK: &str = "project-back";
    pub const NEXT: &str = "project-next";
    pub const CREATE: &str = "project-create";
    /// A person's checkbox: `("project-member", id)`.
    pub const MEMBER: &str = "project-member";
}

fn step_value(step: ProjectStep) -> &'static str {
    match step {
        ProjectStep::Details => "details",
        ProjectStep::Schedule => "schedule",
        ProjectStep::Members => "members",
    }
}

fn step_label(step: ProjectStep) -> &'static str {
    match step {
        ProjectStep::Details => "Details",
        ProjectStep::Schedule => "Schedule",
        ProjectStep::Members => "Members",
    }
}

fn step_index(step: ProjectStep) -> usize {
    ProjectStep::ALL
        .iter()
        .position(|other| *other == step)
        .unwrap_or_default()
}

fn colour_label(colour: ProjectColour) -> &'static str {
    match colour {
        ProjectColour::Blue => "Blue",
        ProjectColour::Teal => "Teal",
        ProjectColour::Green => "Green",
        ProjectColour::Amber => "Amber",
        ProjectColour::Purple => "Purple",
        ProjectColour::Rose => "Rose",
    }
}

fn colour_swatch(colour: ProjectColour, cx: &App) -> Background {
    let colors = &cx.fluent().colors;
    match colour {
        ProjectColour::Blue => colors.palette_cornflower_border_active.into(),
        ProjectColour::Teal => colors.palette_teal_border_active.into(),
        ProjectColour::Green => colors.palette_forest_border_active.into(),
        ProjectColour::Amber => colors.palette_marigold_border_active.into(),
        ProjectColour::Purple => colors.palette_grape_border_active.into(),
        ProjectColour::Rose => colors.palette_cranberry_border_active.into(),
    }
}

fn colour_avatar(colour: ProjectColour) -> AvatarColor {
    match colour {
        ProjectColour::Blue => AvatarColor::Cornflower,
        ProjectColour::Teal => AvatarColor::Teal,
        ProjectColour::Green => AvatarColor::Forest,
        ProjectColour::Amber => AvatarColor::Marigold,
        ProjectColour::Purple => AvatarColor::Grape,
        ProjectColour::Rose => AvatarColor::Cranberry,
    }
}

/// One of the dialog's two dates: the date, its picker, and what there is to
/// say of text in it that is not a date, which the model never sees.
struct DateField {
    date: Option<Date>,
    picker: Entity<DatePickerState>,
    /// Why the last text typed in the field is not a date, until the person
    /// has been stopped by it once.
    unread: Option<DatePickerError>,
    /// The message about that text. It shows until the field is typed in
    /// again.
    not_taken: Option<SharedString>,
}

impl DateField {
    fn new(window: &mut Window, cx: &mut Context<NewProject>) -> Self {
        Self {
            date: None,
            picker: cx.new(|cx| DatePickerState::new(window, cx)),
            unread: None,
            not_taken: None,
        }
    }

    fn clear(&mut self) {
        self.date = None;
        self.unread = None;
        self.not_taken = None;
    }

    /// Whether the field has text that is not a date and the person has not
    /// been told. They are told now, once: the next time they move on, the
    /// date the field went back to is the one that counts.
    fn stops(&mut self) -> bool {
        match self.unread.take() {
            Some(error) => {
                self.not_taken = Some(form::date_error(error).into());
                true
            }
            None => false,
        }
    }
}

/// Which of the dialog's dates a picker's report is about.
#[derive(Clone, Copy)]
enum Which {
    Start,
    Due,
}

pub struct NewProject {
    store: Entity<Store>,
    handle: DialogHandle,
    step: ProjectStep,
    name: Entity<InputState>,
    description: Entity<TextareaState>,
    colour: ProjectColour,
    start: DateField,
    due: DateField,
    members: BTreeSet<PersonId>,
    /// Show validation errors only for steps the user has tried to submit.
    checked: Vec<ProjectStep>,
    errors: Option<ProjectErrors>,
    /// The project that was made and is being written to the file.
    saving: Option<(ProjectId, SharedString)>,
    save_error: Option<SharedString>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<Request> for NewProject {}

impl NewProject {
    pub fn new(store: &Entity<Store>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("Spring open day"));
        let description = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(2, 5)
                .placeholder("What the project is for")
        });
        let start = DateField::new(window, cx);
        let due = DateField::new(window, cx);
        let subscriptions = vec![
            cx.subscribe_in(&name, window, |dialog, _, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    dialog.revalidate(cx);
                }
            }),
            cx.subscribe_in(
                store,
                window,
                |dialog, _, event: &StoreEvent, window, cx| match event {
                    StoreEvent::Saved => dialog.finish(window, cx),
                    StoreEvent::SaveFailed if dialog.saving.is_some() => {
                        dialog.save_error = dialog.store.read(cx).save_error().cloned();
                        cx.notify();
                    }
                    _ => {}
                },
            ),
        ];
        Self {
            store: store.clone(),
            handle: DialogHandle::new(false),
            step: ProjectStep::Details,
            name,
            description,
            colour: ProjectColour::default(),
            start,
            due,
            members: BTreeSet::new(),
            checked: Vec::new(),
            errors: None,
            saving: None,
            save_error: None,
            _subscriptions: subscriptions,
        }
    }

    pub fn is_open(&self) -> bool {
        self.handle.is_open()
    }

    pub fn step(&self) -> ProjectStep {
        self.step
    }

    /// The message showing on `field`, if one is.
    pub fn error(&self, field: ProjectField) -> Option<SharedString> {
        // What the picker said of the text comes before what the model
        // says of the date: the date is not what was typed.
        if field == ProjectField::DueDate && self.due.not_taken.is_some() {
            return self.due.not_taken.clone();
        }
        if !self.checked.contains(&field.step()) {
            return None;
        }
        self.errors
            .as_ref()?
            .for_field(field)
            .next()
            .map(|issue| issue.message().to_owned().into())
    }

    /// Opens the dialog on an empty form.
    pub fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.handle.is_open() {
            return;
        }
        self.step = ProjectStep::Details;
        self.name
            .update(cx, |name, cx| name.set_value("", window, cx));
        self.description
            .update(cx, |description, cx| description.set_value("", window, cx));
        self.colour = ProjectColour::default();
        self.start.clear();
        self.due.clear();
        self.members.clear();
        self.checked.clear();
        self.errors = None;
        self.saving = None;
        self.save_error = None;
        self.handle.open(window, cx);
        cx.notify();
    }

    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.handle.close(window, cx);
        cx.notify();
    }

    fn draft(&self, cx: &Context<Self>) -> ProjectDraft {
        let mut draft = ProjectDraft::new(self.name.read(cx).value().to_string());
        draft.description = self.description.read(cx).value().trim().to_owned();
        draft.colour = self.colour;
        draft.start_date = self.start.date;
        draft.due_date = self.due.date;
        draft.members = self.members.clone();
        draft
    }

    fn date_field(&mut self, which: Which) -> &mut DateField {
        match which {
            Which::Start => &mut self.start,
            Which::Due => &mut self.due,
        }
    }

    /// A date was chosen, or typed, or the field was emptied.
    fn set_date(&mut self, which: Which, date: Option<Date>, cx: &mut Context<Self>) {
        let field = self.date_field(which);
        field.date = date;
        field.unread = None;
        field.not_taken = None;
        self.revalidate(cx);
    }

    /// The text in a picker's field changed. A date is the dialog's date at
    /// once, so the form is checked as it is typed; text that is not one is
    /// remembered, and said nothing of while it is being typed.
    fn date_typed(&mut self, which: Which, typed: &DatePickerInput, cx: &mut Context<Self>) {
        match typed.date() {
            Ok(date) => self.set_date(which, date, cx),
            Err(error) => {
                let field = self.date_field(which);
                field.unread = Some(error);
                field.not_taken = None;
                cx.notify();
            }
        }
    }

    /// A picker did not take what was typed, and has put its field back.
    fn date_not_taken(&mut self, which: Which, error: DatePickerError, cx: &mut Context<Self>) {
        let field = self.date_field(which);
        field.unread = Some(error);
        field.not_taken = Some(form::date_error(error).into());
        cx.notify();
    }

    fn revalidate(&mut self, cx: &mut Context<Self>) {
        let draft = self.draft(cx);
        self.errors = self
            .store
            .read(cx)
            .document()
            .validate_project(&draft)
            .err();
        cx.notify();
    }

    /// Checks one step, shows its problems, and says whether it has none.
    fn check(&mut self, step: ProjectStep, cx: &mut Context<Self>) -> bool {
        if !self.checked.contains(&step) {
            self.checked.push(step);
        }
        self.revalidate(cx);
        let clean = self
            .errors
            .as_ref()
            .is_none_or(|errors| errors.for_step(step).next().is_none());
        // Both fields are asked, so both say what is wrong with them.
        let stopped = step == ProjectStep::Schedule && (self.start.stops() | self.due.stops());
        clean && !stopped
    }

    /// Puts the focus in the first field of the step that has a problem.
    fn focus_problem(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.step {
            ProjectStep::Details => self.name.update(cx, |name, cx| name.focus(window, cx)),
            ProjectStep::Schedule => {
                let field = if self.start.not_taken.is_some() {
                    &self.start
                } else {
                    &self.due
                };
                let input = field.picker.read(cx).input().clone();
                input.update(cx, |input, cx| input.focus(window, cx));
            }
            ProjectStep::Members => {}
        }
    }

    fn steps(&self, cx: &App) -> &'static [ProjectStep] {
        match self.store.read(cx).mode() {
            WorkspaceMode::Demo => &ProjectStep::ALL,
            WorkspaceMode::Personal => &[ProjectStep::Details, ProjectStep::Schedule],
        }
    }

    /// Validate skipped steps when jumping forward with the tab list.
    pub fn go_to(&mut self, target: ProjectStep, window: &mut Window, cx: &mut Context<Self>) {
        let steps = self.steps(cx);
        if !steps.contains(&target) {
            return;
        }
        let (from, to) = (step_index(self.step), step_index(target));
        for step in steps
            .iter()
            .copied()
            .skip(from)
            .take(to.saturating_sub(from))
        {
            if !self.check(step, cx) {
                self.step = step;
                self.focus_problem(window, cx);
                cx.notify();
                return;
            }
        }
        self.step = target;
        cx.notify();
    }

    fn next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(next) = self.steps(cx).get(step_index(self.step) + 1) {
            self.go_to(*next, window, cx);
        }
    }

    fn back(&mut self, cx: &mut Context<Self>) {
        if let Some(index) = step_index(self.step).checked_sub(1) {
            self.step = self.steps(cx)[index];
            cx.notify();
        }
    }

    /// Checks every step and makes the project, or shows the first step
    /// that has a problem.
    pub fn create(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for &step in self.steps(cx) {
            if !self.check(step, cx) {
                self.step = step;
                self.focus_problem(window, cx);
                cx.notify();
                return;
            }
        }
        let draft = self.draft(cx);
        let name: SharedString = draft.name.trim().to_owned().into();
        let created = self.store.update(cx, |store, cx| {
            store.edit(cx, |document, _| document.create_project(draft))
        });
        match created {
            Ok(project) => {
                self.saving = Some((project, name));
                self.save_error = None;
            }
            // The model checked again and found what the form did not.
            Err(error) => self.save_error = Some(error.to_string().into()),
        }
        cx.notify();
    }

    /// The project is in the file: closes the dialog and shows the project.
    fn finish(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((project, name)) = self.saving.take() else {
            return;
        };
        self.close(window, cx);
        cx.emit(Request::Navigate(Route::Tasks(Scope::Project(project))));
        cx.emit(Request::notify(Toast::new(format!(
            "Created \u{201c}{name}\u{201d}"
        ))));
    }

    fn render_details(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let space = Space::of(cx);
        // Modal dialog controls stay at Fluent's medium tier so they match
        // Dialog's own fixed chrome and the dialog's unsized SwatchPicker.
        let mut name = Field::new(id::NAME, "Name")
            .medium()
            .control(Input::new(&self.name))
            .required(true)
            .hint(format!("Up to {PROJECT_NAME_LIMIT} characters"));
        if let Some(error) = self.error(ProjectField::Name) {
            name = name.with_validation(FieldValidationState::Error, error);
        }
        v_flex()
            .gap(space.region)
            .child(name)
            .child(
                Field::new("description-field", "Description")
                    .medium()
                    .control(Textarea::new(&self.description)),
            )
            .child(self.render_colour(cx))
    }

    fn render_colour(&self, cx: &Context<Self>) -> Field {
        let field = Field::new("colour-field", "Colour").medium();
        if cx.fluent().appearance.is_high_contrast() {
            return field.child(
                RadioGroup::new(id::COLOUR)
                    .medium()
                    .with_layout(RadioGroupLayout::Horizontal)
                    .flex_wrap()
                    .accessibility_label("Colour")
                    .radios(ProjectColour::ALL.into_iter().map(|colour| {
                        let label = colour_label(colour);
                        Radio::new(label).label(label)
                    }))
                    .selected_index(
                        ProjectColour::ALL
                            .iter()
                            .position(|&colour| colour == self.colour),
                    )
                    .on_change(cx.listener(|dialog, index: &usize, _, cx| {
                        if let Some(&colour) = ProjectColour::ALL.get(*index) {
                            dialog.colour = colour;
                            cx.notify();
                        }
                    })),
            );
        }

        let space = Space::of(cx);
        let preview_name = {
            let entered = self.name.read(cx).value();
            let trimmed = entered.trim();
            if trimmed.is_empty() {
                "New project".to_owned()
            } else {
                trimmed.to_owned()
            }
        };
        field.child(
            h_flex()
                .items_center()
                .flex_wrap()
                .gap(space.group)
                .child(
                    SwatchPicker::new(id::COLOUR)
                        .with_shape(SwatchShape::Rounded)
                        .selected_value(colour_label(self.colour))
                        .accessibility_label("Colour")
                        .swatches(ProjectColour::ALL.into_iter().map(|colour| {
                            let label = colour_label(colour);
                            Swatch::color(label, colour_swatch(colour, cx))
                                .accessibility_label(label)
                        }))
                        .on_change(cx.listener(|dialog, value: &SharedString, _, cx| {
                            if let Some(colour) = ProjectColour::ALL
                                .into_iter()
                                .find(|colour| colour_label(*colour) == value.as_ref())
                            {
                                dialog.colour = colour;
                                cx.notify();
                            }
                        })),
                )
                .child(
                    h_flex()
                        .items_center()
                        .gap(space.close)
                        .child(
                            Avatar::new("colour-preview")
                                .name(preview_name)
                                .with_shape(AvatarShape::Square)
                                .with_avatar_size(AvatarSize::Size28)
                                .with_color(colour_avatar(self.colour)),
                        )
                        .child(
                            Text::new(colour_label(self.colour))
                                .with_id("colour-name")
                                .with_role(TextRole::Body1)
                                .secondary(),
                        ),
                ),
        )
    }

    fn render_schedule(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let space = Space::of(cx);
        v_flex()
            .gap(space.region)
            .child(self.render_date(
                Which::Start,
                "start-field",
                id::START,
                "Start date",
                "Leave empty if the project has no fixed start",
                cx,
            ))
            .child(self.render_date(
                Which::Due,
                "due-field",
                id::DUE,
                "Due date",
                "Leave empty if the project has no deadline",
                cx,
            ))
    }

    fn render_date(
        &self,
        which: Which,
        field_id: &'static str,
        picker_id: &'static str,
        label: &'static str,
        hint: &'static str,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        // The model has nothing to say of a start date by itself.
        let (field, error) = match which {
            Which::Start => (&self.start, self.start.not_taken.clone()),
            Which::Due => (&self.due, self.error(ProjectField::DueDate)),
        };
        let today = self.store.read(cx).today();
        let mut labelled = Field::new(field_id, label).medium().hint(hint);
        if let Some(error) = error {
            labelled = labelled.with_validation(FieldValidationState::Error, error);
        }
        labelled.control(
            form::date_picker(picker_id, &field.picker, today)
                .value(field.date)
                .on_input(cx.listener(move |dialog, typed: &DatePickerInput, _, cx| {
                    dialog.date_typed(which, typed, cx);
                }))
                .on_change(cx.listener(move |dialog, date: &Option<Date>, _, cx| {
                    dialog.set_date(which, *date, cx);
                }))
                .on_error(cx.listener(move |dialog, error: &DatePickerError, _, cx| {
                    dialog.date_not_taken(which, *error, cx);
                })),
        )
    }

    fn render_members(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let space = Space::of(cx);
        let store = self.store.clone();
        let people: Vec<(PersonId, String)> = store
            .read(cx)
            .document()
            .people()
            .map(|person| (person.id(), person.name().to_owned()))
            .collect();
        let everyone = match self.members.len() {
            0 => CheckboxState::Unchecked,
            chosen if chosen == people.len() => CheckboxState::Checked,
            _ => CheckboxState::Indeterminate,
        };
        let all: BTreeSet<PersonId> = people.iter().map(|(id, _)| *id).collect();
        let mut members = Field::new(id::MEMBERS, "Members")
            .medium()
            .hint("The people who work on this project. A project can start with nobody.");
        if let Some(error) = self.error(ProjectField::Members) {
            members = members.with_validation(FieldValidationState::Error, error);
        }
        members.child(
            v_flex()
                .gap(space.tight)
                .child(
                    Checkbox::new(id::EVERYONE)
                        .medium()
                        .state(everyone)
                        .label("Everyone")
                        .on_change(cx.listener(move |dialog, _: &CheckboxState, _, cx| {
                            if dialog.members.len() == all.len() {
                                dialog.members.clear();
                            } else {
                                dialog.members = all.clone();
                            }
                            dialog.revalidate(cx);
                        })),
                )
                .child(v_flex().pl(space.region).gap(space.tight).children(
                    people.into_iter().map(|(person, name)| {
                        Checkbox::new((id::MEMBER, person.get()))
                            .medium()
                            .checked(self.members.contains(&person))
                            .label(name)
                            .on_change(cx.listener(move |dialog, _: &CheckboxState, _, cx| {
                                if !dialog.members.remove(&person) {
                                    dialog.members.insert(person);
                                }
                                dialog.revalidate(cx);
                            }))
                    }),
                )),
        )
    }
}

impl Render for NewProject {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let narrow = window.viewport_size().width < SizeClass::Medium.min_width();
        let cx = &*cx;
        let space = Space::of(cx);
        let step = self.step;
        let saving = self.saving.is_some() && self.save_error.is_none();
        let steps = self.steps(cx);
        let last = steps.last() == Some(&step);
        let store = self.store.clone();

        // Summarize validation errors hidden by the selected tab.
        let elsewhere: Vec<String> = self
            .errors
            .iter()
            .flat_map(|errors| errors.issues())
            .filter(|issue| {
                issue.field().step() != step && self.checked.contains(&issue.field().step())
            })
            .map(|issue| format!("{}: {}", step_label(issue.field().step()), issue.message()))
            .collect();

        let body = if let Some((_, name)) = self.saving.as_ref().filter(|_| saving) {
            div()
                .py(space.section)
                .flex()
                .justify_center()
                .child(
                    Spinner::new(id::SAVING)
                        .with_spinner_size(SpinnerSize::Small)
                        .label(format!("Creating \u{201c}{name}\u{201d}")),
                )
                .into_any_element()
        } else {
            v_flex()
                .pb(space.close)
                .gap(space.region)
                .child(
                    TabList::new(id::STEPS)
                        .medium()
                        .overflow(narrow)
                        .tabs(steps.iter().copied().enumerate().map(|(index, step)| {
                            let label = step_label(step);
                            Tab::new(step_value(step)).label(if narrow {
                                label.to_owned()
                            } else {
                                format!("{}. {label}", index + 1)
                            })
                        }))
                        .selected_value(step_value(step))
                        .on_select(
                            cx.listener(move |dialog, value: &SharedString, window, cx| {
                                let target = steps
                                    .iter()
                                    .copied()
                                    .find(|step| step_value(*step) == value.as_ref());
                                if let Some(target) = target {
                                    dialog.go_to(target, window, cx);
                                }
                            }),
                        ),
                )
                .children(self.save_error.clone().map(|error| {
                    MessageBar::new(id::SAVE_FAILED, error)
                        .with_intent(MessageBarIntent::Error)
                        .title("The project could not be saved")
                        .action(
                            Button::new("save-again")
                                .small()
                                .label("Save again")
                                .on_click(move |_, _, cx| {
                                    store.update(cx, |store, cx| store.retry_save(cx));
                                }),
                        )
                }))
                .when(!elsewhere.is_empty(), |body| {
                    body.child(
                        MessageBar::new(id::SUMMARY, elsewhere.join(". "))
                            .with_intent(MessageBarIntent::Warning)
                            .title("Another step needs attention"),
                    )
                })
                .child(match step {
                    ProjectStep::Details => self.render_details(cx).into_any_element(),
                    ProjectStep::Schedule => self.render_schedule(cx).into_any_element(),
                    ProjectStep::Members => self.render_members(cx).into_any_element(),
                })
                .into_any_element()
        };

        Dialog::new(id::DIALOG, &self.handle)
            .title("New project")
            .closable(!saving)
            .with_max_width(DIALOG_WIDTH)
            .child(body)
            .action(
                Button::new(id::CANCEL)
                    .medium()
                    .when(narrow, |button| button.min_w_0())
                    .label("Cancel")
                    .disabled(saving)
                    .on_click(cx.listener(|dialog, _, window, cx| dialog.close(window, cx))),
            )
            .when(step_index(step) > 0, |dialog| {
                dialog.action(
                    Button::new(id::BACK)
                        .medium()
                        .when(narrow, |button| button.min_w_0())
                        .label("Back")
                        .disabled(saving)
                        .on_click(cx.listener(|dialog, _, _, cx| dialog.back(cx))),
                )
            })
            .action(if last {
                Button::new(id::CREATE)
                    .medium()
                    .when(narrow, |button| button.min_w_0())
                    .primary()
                    .label(if narrow { "Create" } else { "Create project" })
                    .disabled(saving)
                    .on_click(cx.listener(|dialog, _, window, cx| dialog.create(window, cx)))
            } else {
                Button::new(id::NEXT)
                    .medium()
                    .primary()
                    .label("Next")
                    .on_click(cx.listener(|dialog, _, window, cx| dialog.next(window, cx)))
            })
    }
}
