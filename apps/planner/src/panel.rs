//! Autosave task edits while preserving the caret in focused fields.
//! The inline drawer restores focus to the list when the panel closes.

use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::base::input::{InputEvent, InputState, TextareaState};
use gpui_fluent_ui::base::{CheckboxState, TestSupportExt as _, h_flex, v_flex};
use gpui_fluent_ui::component::datepicker::default_format_date as format_date;
use gpui_fluent_ui::component::layout::KeptInView;
use gpui_fluent_ui::component::{
    Button, Checkbox, Combobox, ComboboxState, DatePickerError, DatePickerInput, DatePickerState,
    Drawer, DrawerPlacement, DrawerState, Dropdown, DropdownState, Field, FieldValidationState,
    Input, ProgressBar, Sizable as _, TagPicker, TagPickerState, Text, TextRole, Textarea,
    TitleBar, Toast, ToastIntent, Tooltip, TooltipRelationship,
};
use gpui_fluent_ui::{
    App, AppContext as _, Context, ElementId, Entity, EventEmitter, Focusable as _,
    InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Render, SharedString,
    Styled as _, Subscription, Window, div, prelude::FluentBuilder as _,
};
use planner_core::{
    ChecklistItemId, Date, ModelError, Status, Task, TaskDraft, TaskId, WorkspaceMode,
};

use crate::form;
use crate::labels;
use crate::layout::PANEL_WIDTH;
use crate::metrics::Space;
use crate::route::Request;
use crate::store::Store;

/// Element ids a test finds the panel's parts by.
pub mod id {
    pub const PANEL: &str = "task-panel";
    pub const TITLE: &str = "task-title";
    pub const NOTES: &str = "task-notes";
    pub const STATUS: &str = "task-status";
    pub const PRIORITY: &str = "task-priority";
    pub const PROJECT: &str = "task-project";
    pub const ASSIGNEE: &str = "task-assignee";
    /// The due date's picker; its field is the picker's `trigger` part.
    pub const DUE: &str = "task-due";
    /// The drawer the panel is drawn as. Its parts are found inside it.
    pub const DRAWER: &str = "task-drawer";
    pub const TAGS: &str = "task-tags";
    pub const CHECKLIST: &str = "task-checklist";
    pub const NEW_ITEM: &str = "checklist-new";
    pub const ADD_ITEM: &str = "checklist-add";
    pub const COMPLETE: &str = "task-complete";
    pub const DUPLICATE: &str = "task-duplicate";
    pub const DELETE: &str = "task-delete";
    /// A checklist item's checkbox: `("checklist-item", id)`.
    pub const ITEM: &str = "checklist-item";
    /// The button that removes a checklist item: `("checklist-remove", id)`.
    pub const REMOVE_ITEM: &str = "checklist-remove";
}

/// The element id of a part of the checklist item `item`.
pub fn item_part(part: &'static str, item: ChecklistItemId) -> ElementId {
    ElementId::NamedInteger(part.into(), item.get())
}

pub enum PanelEvent {
    /// The panel was asked to close.
    Close,
    /// Something the shell does.
    Request(Request),
    /// The panel made a task and wants it shown.
    Opened(TaskId),
}

pub struct TaskPanel {
    store: Entity<Store>,
    task: Option<TaskId>,
    title: Entity<InputState>,
    notes: Entity<TextareaState>,
    due: Entity<DatePickerState>,
    status: Entity<DropdownState>,
    priority: Entity<DropdownState>,
    project: Entity<DropdownState>,
    assignee: Entity<ComboboxState>,
    tags: Entity<TagPickerState>,
    new_item: Entity<InputState>,
    title_error: Option<SharedString>,
    due_error: Option<SharedString>,
    item_error: Option<SharedString>,
    /// The drawer's focus: where it was before the panel opened, and the
    /// root of what is in the panel.
    drawer: Entity<DrawerState>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<PanelEvent> for TaskPanel {}

impl TaskPanel {
    pub fn new(store: &Entity<Store>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let title = cx.new(|cx| InputState::new(window, cx).placeholder("What needs doing?"));
        let notes = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(3, 10)
                .placeholder("Add notes or links for this task")
        });
        let due = cx.new(|cx| DatePickerState::new(window, cx));
        let new_item = cx.new(|cx| InputState::new(window, cx).placeholder("Add an item"));
        let subscriptions = vec![
            cx.subscribe_in(&title, window, |panel, title, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    let text = title.read(cx).value().to_string();
                    panel.title_error = panel
                        .edit(cx, |draft| draft.title = text)
                        .err()
                        .map(|error| error.to_string().into());
                    cx.notify();
                }
            }),
            cx.subscribe_in(&notes, window, |panel, notes, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    let text = notes.read(cx).value().to_string();
                    if let Err(error) = panel.edit(cx, |draft| draft.notes = text) {
                        panel.report_error("Could not update notes", error, cx);
                    }
                }
            }),
            cx.subscribe_in(
                &new_item,
                window,
                |panel, _, event: &InputEvent, window, cx| match event {
                    InputEvent::PressEnter { .. } => panel.add_item(window, cx),
                    InputEvent::Change if panel.item_error.take().is_some() => cx.notify(),
                    _ => {}
                },
            ),
            cx.observe_in(store, window, |panel, _, window, cx| {
                panel.sync(false, window, cx)
            }),
        ];
        Self {
            store: store.clone(),
            task: None,
            title,
            notes,
            due,
            status: cx.new(|cx| DropdownState::new(window, cx)),
            priority: cx.new(|cx| DropdownState::new(window, cx)),
            project: cx.new(|cx| DropdownState::new(window, cx)),
            assignee: cx.new(|cx| ComboboxState::new(window, cx)),
            tags: cx.new(|cx| TagPickerState::new(window, cx)),
            new_item,
            title_error: None,
            due_error: None,
            item_error: None,
            drawer: cx.new(DrawerState::new),
            _subscriptions: subscriptions,
        }
    }

    /// The task the panel is showing.
    pub fn task(&self) -> Option<TaskId> {
        self.task
    }

    /// Shows `task`. A panel that was shut opens, and its drawer moves the
    /// focus to the close button, the first thing in it; one that was
    /// showing another task is asked to do the same.
    pub fn show(&mut self, task: TaskId, window: &mut Window, cx: &mut Context<Self>) {
        if self.task.is_some() {
            self.focus(window, cx);
        }
        self.task = Some(task);
        self.title_error = None;
        self.due_error = None;
        self.item_error = None;
        self.new_item
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.sync(true, window, cx);
        cx.notify();
    }

    /// Whether the focus is on something in the panel.
    pub fn contains_focus(&self, window: &Window, cx: &App) -> bool {
        self.drawer
            .read(cx)
            .focus_handle(cx)
            .contains_focused(window, cx)
    }

    /// Moves the focus to the panel's first control, once the panel is
    /// drawn.
    pub fn focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.drawer
            .update(cx, |drawer, cx| drawer.focus(window, cx));
    }

    /// Stops showing a task.
    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.task = None;
        cx.notify();
    }

    /// Select the placeholder title so typing immediately replaces it.
    pub fn focus_title(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.title.update(cx, |title, cx| {
            title.focus(window, cx);
            title.select_all(window, cx);
        });
    }

    /// Writes the task's values into the fields. A field that has the focus
    /// is skipped unless the task itself changed.
    fn sync(&mut self, task_changed: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.task else { return };
        let (title, notes) = {
            let store = self.store.read(cx);
            let Some(task) = store.document().task(id) else {
                // Deleted from under the panel.
                cx.emit(PanelEvent::Close);
                return;
            };
            (task.title().to_owned(), task.notes().to_owned())
        };
        self.title.update(cx, |input, cx| {
            let editing = input.focus_handle(cx).is_focused(window);
            if (task_changed || !editing) && input.value() != title {
                input.set_value(title, window, cx);
            }
        });
        self.notes.update(cx, |input, cx| {
            let editing = input.focus_handle(cx).is_focused(window);
            if (task_changed || !editing) && input.value() != notes {
                input.set_value(notes, window, cx);
            }
        });
        cx.notify();
    }

    /// Changes the task through its draft and saves it.
    fn edit(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut TaskDraft),
    ) -> Result<(), ModelError> {
        let Some(id) = self.task else { return Ok(()) };
        self.edit_task(id, cx, change)
    }

    /// Changes `id` through its draft and saves it: the task the panel is
    /// showing, or the one it was showing when a date was typed for it.
    fn edit_task(
        &mut self,
        id: TaskId,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut TaskDraft),
    ) -> Result<(), ModelError> {
        self.store.update(cx, |store, cx| {
            let Some(mut draft) = store.document().task(id).map(Task::to_draft) else {
                return Err(ModelError::MissingTask(id));
            };
            let before = draft.clone();
            change(&mut draft);
            if draft == before {
                return Ok(());
            }
            store.edit(cx, |document, today| document.update_task(id, draft, today))
        })
    }

    fn add_item(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(task) = self.task else { return };
        let title = self.new_item.read(cx).value().to_string();
        let added = self.store.update(cx, |store, cx| {
            store.edit(cx, |document, _| document.add_checklist_item(task, &title))
        });
        match added {
            Ok(_) => {
                self.item_error = None;
                self.new_item
                    .update(cx, |input, cx| input.set_value("", window, cx));
            }
            Err(error) => self.item_error = Some(error.to_string().into()),
        }
        cx.notify();
    }

    fn report_error(&self, title: &str, error: ModelError, cx: &mut Context<Self>) {
        cx.emit(PanelEvent::Request(Request::notify(
            Toast::new(title.to_owned())
                .body(error.to_string())
                .with_intent(ToastIntent::Error),
        )));
    }

    fn set_status(&mut self, status: Status, cx: &mut Context<Self>) {
        let Some(task) = self.task else { return };
        let result = self.store.update(cx, |store, cx| {
            store.edit(cx, |document, today| {
                document.set_task_status(task, status, today)
            })
        });
        if let Err(error) = result {
            self.report_error("Could not update status", error, cx);
        }
    }

    fn toggle_done(&mut self, cx: &mut Context<Self>) {
        let Some(task) = self.task else { return };
        let result = self
            .store
            .update(cx, |store, cx| store.toggle_task_done(task, cx));
        if let Err(error) = result {
            self.report_error("Could not update status", error, cx);
        }
    }

    fn duplicate(&mut self, cx: &mut Context<Self>) {
        let Some(task) = self.task else { return };
        let copy = self.store.update(cx, |store, cx| {
            store.edit(cx, |document, today| {
                let copy = document.duplicate_task(task, today)?;
                Ok((
                    copy,
                    document.task(copy).map(|task| task.title().to_owned()),
                ))
            })
        });
        match copy {
            Ok((copy, Some(title))) => {
                cx.emit(PanelEvent::Request(Request::notify(Toast::new(format!(
                    "Created \u{201c}{title}\u{201d}"
                )))));
                cx.emit(PanelEvent::Opened(copy));
            }
            Ok((copy, None)) => cx.emit(PanelEvent::Opened(copy)),
            Err(error) => self.report_error("Could not duplicate task", error, cx),
        }
    }
}

impl Render for TaskPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let cx = &*cx;
        let space = Space::of(cx);
        let store = self.store.clone();
        let store = store.read(cx);
        let document = store.document();
        let Some(task) = self.task.and_then(|id| document.task(id)) else {
            // Keep the drawer mounted so it can restore keyboard focus.
            return Drawer::new(id::DRAWER)
                .inline()
                .with_state(&self.drawer)
                .open(false)
                .into_any_element();
        };
        let id = task.id();
        let done = task.status() == Status::Done;
        let archived = document
            .project(task.project())
            .is_some_and(|project| project.is_archived());

        let checklist = task.checklist();
        let ticked = checklist.iter().filter(|item| item.is_done()).count();

        let mut title = Field::new(id::TITLE, "Title")
            .control(Input::new(&self.title))
            .required(true);
        if let Some(error) = self.title_error.clone() {
            title = title.with_validation(FieldValidationState::Error, error);
        }

        let mut due = Field::new("due-field", "Due date").hint("Leave empty for no due date");
        if let Some(error) = self.due_error.clone() {
            due = due.with_validation(FieldValidationState::Error, error);
        }

        let dates = {
            let mut text = format!("Created {}", format_date(task.created_date()));
            if let Some(completed) = task.completed_date() {
                text.push_str(&format!(". Completed {}", format_date(completed)));
            }
            text
        };

        // Mark each focusable row so the drawer can reveal it on Tab,
        // including when the checklist is taller than the viewport.
        let fields = v_flex()
            .gap(space.region)
            .child(KeptInView::new(title))
            .child(KeptInView::new(
                h_flex()
                    .items_start()
                    .gap(space.group)
                    .child(
                        Field::new("status-field", "Status")
                            .flex_1()
                            .min_w_0()
                            .control(
                                Dropdown::new(id::STATUS, &self.status)
                                    .options(labels::status_options())
                                    .selected_values([labels::status_value(task.status())])
                                    .with_min_width(Pixels::ZERO)
                                    .on_change(cx.listener(
                                        |panel, values: &[SharedString], _, cx| {
                                            if let Some(status) = values
                                                .first()
                                                .and_then(|value| labels::status_from(value))
                                            {
                                                panel.set_status(status, cx);
                                            }
                                        },
                                    )),
                            ),
                    )
                    .child(
                        Field::new("priority-field", "Priority")
                            .flex_1()
                            .min_w_0()
                            .control(
                                Dropdown::new(id::PRIORITY, &self.priority)
                                    .options(labels::priority_options())
                                    .selected_values([labels::priority_value(task.priority())])
                                    .with_min_width(Pixels::ZERO)
                                    .on_change(cx.listener(
                                        |panel, values: &[SharedString], _, cx| {
                                            let Some(priority) = values
                                                .first()
                                                .and_then(|value| labels::priority_from(value))
                                            else {
                                                return;
                                            };
                                            if let Err(error) =
                                                panel.edit(cx, |draft| draft.priority = priority)
                                            {
                                                panel.report_error(
                                                    "Could not update priority",
                                                    error,
                                                    cx,
                                                );
                                            }
                                        },
                                    )),
                            ),
                    ),
            ))
            .child(KeptInView::new(
                due.control(
                    form::date_picker(id::DUE, &self.due, store.today())
                        .value(task.due_date())
                        // Save complete dates as the user types. Let the picker
                        // validate incomplete input on blur.
                        .on_input(cx.listener(move |panel, typed: &DatePickerInput, _, cx| {
                            panel.due_error = None;
                            if let Ok(date) = typed.date()
                                && let Err(error) =
                                    panel.edit_task(id, cx, |draft| draft.due_date = date)
                            {
                                panel.report_error("Could not update due date", error, cx);
                            }
                            cx.notify();
                        }))
                        // Bind delayed picker events to the original task.
                        .on_change(cx.listener(move |panel, date: &Option<Date>, _, cx| {
                            let date = *date;
                            panel.due_error = None;
                            if let Err(error) =
                                panel.edit_task(id, cx, |draft| draft.due_date = date)
                            {
                                panel.report_error("Could not update due date", error, cx);
                            }
                            cx.notify();
                        }))
                        .on_error(cx.listener(move |panel, error: &DatePickerError, _, cx| {
                            if panel.task == Some(id) {
                                panel.due_error = Some(form::date_error(*error).into());
                                cx.notify();
                            }
                        })),
                ),
            ))
            .when(store.mode() == WorkspaceMode::Demo, |fields| {
                fields.child(KeptInView::new(
                    Field::new("assignee-field", "Assignee").control(
                        Combobox::new(id::ASSIGNEE, &self.assignee)
                            .options(labels::people_options(document))
                            .selected_values(task.assignee().map(labels::person_value))
                            .clearable(true)
                            .placeholder("Unassigned")
                            .on_change(cx.listener(|panel, values: &[SharedString], _, cx| {
                                let person = values.first().and_then(|value| {
                                    labels::person_from(panel.store.read(cx).document(), value)
                                        .map(|person| person.id())
                                });
                                if let Err(error) = panel.edit(cx, |draft| draft.assignee = person)
                                {
                                    panel.report_error("Could not update assignee", error, cx);
                                }
                            })),
                    ),
                ))
            })
            .child(KeptInView::new(
                Field::new("project-field", "Project")
                    .when(archived, |field| field.hint("This project is archived"))
                    .control(
                        Dropdown::new(id::PROJECT, &self.project)
                            .options(labels::project_options(document, Some(task.project())))
                            .selected_values([labels::project_value(task.project())])
                            .on_change(cx.listener(|panel, values: &[SharedString], _, cx| {
                                let Some(task) = panel.task else { return };
                                let project = values.first().and_then(|value| {
                                    labels::project_from(panel.store.read(cx).document(), value)
                                        .map(|project| project.id())
                                });
                                if let Some(project) = project {
                                    let result = panel.store.update(cx, |store, cx| {
                                        store.edit(cx, |document, _| {
                                            document.move_task(task, project)
                                        })
                                    });
                                    if let Err(error) = result {
                                        panel.report_error("Could not move task", error, cx);
                                    }
                                }
                            })),
                    ),
            ))
            .child(KeptInView::new(
                Field::new("tags-field", "Tags").control(
                    TagPicker::new(id::TAGS, &self.tags)
                        .options(labels::tag_picker_options(document))
                        .selected_values(task.tags().iter().map(|tag| labels::tag_value(*tag)))
                        .placeholder("Add a tag")
                        .tags_label("Tags on this task")
                        .on_change(cx.listener(|panel, values: &[SharedString], _, cx| {
                            let tags = {
                                let store = panel.store.read(cx);
                                values
                                    .iter()
                                    .filter_map(|value| labels::tag_from(store.document(), value))
                                    .map(|tag| tag.id())
                                    .collect()
                            };
                            if let Err(error) = panel.edit(cx, |draft| draft.tags = tags) {
                                panel.report_error("Could not update tags", error, cx);
                            }
                        })),
                ),
            ))
            .child(KeptInView::new(
                Field::new("notes-field", "Notes").control(Textarea::new(&self.notes)),
            ))
            .child(
                v_flex()
                    .id(id::CHECKLIST)
                    .test_support()
                    .gap(space.close)
                    .child(
                        h_flex()
                            .justify_between()
                            .child(Text::new("Checklist").with_role(TextRole::Body1Strong))
                            .when(!checklist.is_empty(), |header| {
                                header.child(
                                    Text::new(format!("{ticked} of {} done", checklist.len()))
                                        .with_id("checklist-count")
                                        .with_role(TextRole::Caption1)
                                        .secondary(),
                                )
                            }),
                    )
                    .when(!checklist.is_empty(), |list| {
                        list.child(
                            ProgressBar::new("checklist-progress")
                                .value(ticked as f32)
                                .max(checklist.len() as f32)
                                .accessibility_label("Checklist progress"),
                        )
                    })
                    .when(checklist.is_empty(), |list| {
                        list.child(
                            Text::new("Break the task into steps to tick off as you go.")
                                .with_role(TextRole::Body1)
                                .tertiary(),
                        )
                    })
                    .children(checklist.iter().map(|item| {
                        let item_id = item.id();
                        let item_done = item.is_done();
                        KeptInView::new(
                            h_flex()
                                .gap(space.tight)
                                .child(
                                    div().flex_1().min_w_0().child(
                                        Checkbox::new(item_part(id::ITEM, item_id))
                                            .checked(item_done)
                                            .label(item.title().to_owned())
                                            .on_change(cx.listener(
                                                move |panel, _: &CheckboxState, _, cx| {
                                                    let result =
                                                        panel.store.update(cx, |store, cx| {
                                                            store.edit(cx, |document, _| {
                                                                document.set_checklist_item_done(
                                                                    id, item_id, !item_done,
                                                                )
                                                            })
                                                        });
                                                    if let Err(error) = result {
                                                        panel.report_error(
                                                            "Could not update checklist item",
                                                            error,
                                                            cx,
                                                        );
                                                    }
                                                },
                                            )),
                                    ),
                                )
                                .child(
                                    Button::new(item_part(id::REMOVE_ITEM, item_id))
                                        .transparent()
                                        .small()
                                        .icon(IconName::Dismiss)
                                        .accessibility_label(format!("Remove {}", item.title()))
                                        .on_click(cx.listener(move |panel, _, _, cx| {
                                            let result = panel.store.update(cx, |store, cx| {
                                                store.edit(cx, |document, _| {
                                                    document.delete_checklist_item(id, item_id)
                                                })
                                            });
                                            if let Err(error) = result {
                                                panel.report_error(
                                                    "Could not remove checklist item",
                                                    error,
                                                    cx,
                                                );
                                            }
                                        })),
                                ),
                        )
                    }))
                    .child(KeptInView::new(
                        h_flex()
                            .items_start()
                            .gap(space.close)
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        Input::new(&self.new_item)
                                            .invalid(self.item_error.is_some())
                                            .accessibility_label("New checklist item")
                                            .w_full(),
                                    )
                                    .children(self.item_error.clone().map(|error| {
                                        div().pt(space.hairline).child(
                                            Text::new(error)
                                                .with_id("checklist-error")
                                                .with_role(TextRole::Caption1)
                                                .danger(),
                                        )
                                    })),
                            )
                            .child(
                                Button::new(id::ADD_ITEM)
                                    .label("Add")
                                    .accessibility_label("Add checklist item")
                                    .on_click(cx.listener(|panel, _, window, cx| {
                                        panel.add_item(window, cx);
                                    })),
                            ),
                    )),
            )
            .child(
                Text::new(dates)
                    .with_id("task-dates")
                    .with_role(TextRole::Caption1)
                    .tertiary(),
            );

        let width = PANEL_WIDTH.min(TitleBar::content_bounds(window).size.width);
        let drawer = Drawer::new(id::DRAWER)
            .inline()
            .with_state(&self.drawer)
            .open(true)
            .with_placement(DrawerPlacement::End)
            // A line that shows in every theme, as the navigation's edge
            // does: Fluent's own separator is a background colour, which is
            // the page's black in high contrast.
            .separator(true)
            .separator_stroke(true)
            .title("Task details")
            .closable(true)
            .on_open_change(cx.listener(|_, open: &bool, _, cx| {
                if !*open {
                    cx.emit(PanelEvent::Close);
                }
            }))
            .w(width)
            .child(fields)
            .action(
                Button::new(id::COMPLETE)
                    .map(|button| if done { button } else { button.primary() })
                    .icon(if done {
                        IconName::Circle
                    } else {
                        IconName::Checkmark
                    })
                    .label(if done {
                        "Reopen"
                    } else if width < PANEL_WIDTH {
                        "Done"
                    } else {
                        "Mark as done"
                    })
                    .on_click(cx.listener(|panel, _, _, cx| {
                        panel.toggle_done(cx);
                    })),
            )
            .action(
                Button::new(id::DUPLICATE)
                    .label("Duplicate")
                    .on_click(cx.listener(|panel, _, _, cx| panel.duplicate(cx))),
            )
            .action(
                div().ml_auto().child(
                    Tooltip::new("task-delete-tip", "Delete task\u{2026}")
                        .with_relationship(TooltipRelationship::Label)
                        .trigger(
                            Button::new(id::DELETE)
                                .subtle()
                                .icon(IconName::Delete)
                                .on_click(cx.listener(move |_, _, _, cx| {
                                    cx.emit(PanelEvent::Request(Request::DeleteTask(id)));
                                })),
                        ),
                ),
            );

        // The panel's own box carries its id; the drawer in it is as tall
        // as the row the panel is in.
        div()
            .id(id::PANEL)
            .test_support()
            .flex()
            .flex_none()
            .child(drawer)
            .into_any_element()
    }
}
