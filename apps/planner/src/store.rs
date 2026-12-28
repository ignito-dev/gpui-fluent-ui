//! Read the active document and shared settings from [`Store`]. Route edits
//! through [`Store::edit`] and [`Store::edit_settings`], and handle
//! [`StoreEvent::ModeChanged`] before reusing any document-specific state.
//!
//! Background saves write both documents and the selected mode in one
//! snapshot. Only one write runs at a time. Edits during a write are
//! coalesced into the next snapshot. Show [`Store::save_error`] until
//! [`Store::retry_save`] or a subsequent edit saves successfully.

use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

use gpui_fluent_ui::{
    AppContext as _, Context, EventEmitter, Image, SharedString, Subscription, Task,
};
use planner_core::{
    Date, Document, ModelError, Settings, Status, Storage, StorageError, TaskId, Workspace,
    WorkspaceMode,
};

use crate::{photo, theme};

/// What a [`Store`] tells its subscribers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoreEvent {
    /// The document changed.
    DocumentChanged,
    /// The active document changed. Discard selections and filters tied to the old one.
    ModeChanged,
    /// A setting changed.
    SettingsChanged,
    /// Every change so far is committed to the workspace or its file.
    Saved,
    /// The file could not be written: see [`Store::save_error`].
    SaveFailed,
}

struct WorkspaceFile {
    storage: Storage,
    written: Mutex<u64>,
}

impl WorkspaceFile {
    fn save(&self, revision: u64, workspace: &Workspace) -> Result<(), StorageError> {
        // The quit write can start before an older queued save. Hold the
        // lock through the file replacement so the newest revision wins.
        let mut written = self.written.lock().unwrap();
        if revision > *written {
            self.storage.save(workspace)?;
            *written = revision;
        }
        Ok(())
    }
}

pub struct Store {
    workspace: Workspace,
    profile_image: Option<Arc<Image>>,
    file: Option<Arc<WorkspaceFile>>,
    today: Date,
    /// Counts changes. A write records the count it wrote, so the store
    /// knows whether the file is behind.
    revision: u64,
    saved_revision: u64,
    saving: Option<Task<()>>,
    quitting: bool,
    save_error: Option<SharedString>,
    /// The open status each task held before being toggled to Done in this
    /// session, so reopening restores where it was.
    prior_status: BTreeMap<(WorkspaceMode, TaskId), Status>,
    _quit: Subscription,
}

impl EventEmitter<StoreEvent> for Store {}

impl Store {
    /// A store over `workspace`, kept in memory when `storage` is absent.
    /// Set `unsaved` to write a newly seeded workspace on first run.
    pub fn new(
        workspace: Workspace,
        storage: Option<Storage>,
        today: Date,
        unsaved: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        theme::apply(workspace.settings(), cx);
        // GPUI blocks the main thread during shutdown. The final write
        // must finish without a foreground task or another store update.
        let quit = cx.on_app_quit(|store, cx| {
            store.quitting = true;
            let Some(file) = store.file.clone().filter(|_| store.has_unsaved_changes()) else {
                return Task::ready(());
            };
            let revision = store.revision;
            let workspace = store.workspace.clone();
            cx.background_spawn(async move {
                if let Err(error) = file.save(revision, &workspace) {
                    eprintln!("planner: could not save workspace on quit: {error}");
                }
            })
        });
        let mut store = Self {
            profile_image: workspace.settings().profile_photo().and_then(photo::image),
            workspace,
            file: storage.map(|storage| {
                Arc::new(WorkspaceFile {
                    storage,
                    written: Mutex::new(0),
                })
            }),
            today,
            revision: 0,
            saved_revision: 0,
            saving: None,
            quitting: false,
            save_error: None,
            prior_status: BTreeMap::new(),
            _quit: quit,
        };
        if unsaved {
            store.changed(cx);
        }
        store
    }

    pub fn mode(&self) -> WorkspaceMode {
        self.workspace.mode()
    }

    /// Switch documents and persist the selection alongside both documents.
    pub fn set_mode(&mut self, mode: WorkspaceMode, cx: &mut Context<Self>) {
        if self.mode() != mode {
            self.workspace.set_mode(mode);
            cx.emit(StoreEvent::ModeChanged);
            self.changed(cx);
        }
    }

    pub fn document(&self) -> &Document {
        self.workspace.document()
    }

    /// Reuse the same GPUI image across the title bar and Settings.
    pub fn profile_image(&self) -> Option<Arc<Image>> {
        self.profile_image.clone()
    }

    pub fn window_title(&self) -> SharedString {
        let name = self.settings().profile_name();
        if self.mode() == WorkspaceMode::Personal && !name.is_empty() {
            format!("{name}’s Planner").into()
        } else {
            "Planner".into()
        }
    }

    pub fn settings(&self) -> &Settings {
        self.workspace.settings()
    }

    /// The date the window was opened on, which "today" and "overdue" are
    /// measured from.
    pub fn today(&self) -> Date {
        self.today
    }

    pub fn storage(&self) -> Option<&Storage> {
        self.file.as_ref().map(|file| &file.storage)
    }

    /// What went wrong the last time the file was written, until a write
    /// succeeds.
    pub fn save_error(&self) -> Option<&SharedString> {
        self.save_error.as_ref()
    }

    /// Whether the file is behind the workspace.
    pub fn has_unsaved_changes(&self) -> bool {
        self.saved_revision != self.revision
    }

    /// Changes the document through one of its checked operations, and saves
    /// when the operation succeeded.
    pub fn edit<R>(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Document, Date) -> Result<R, ModelError>,
    ) -> Result<R, ModelError> {
        let result = change(self.workspace.document_mut(), self.today)?;
        cx.emit(StoreEvent::DocumentChanged);
        self.changed(cx);
        Ok(result)
    }

    /// Changes the settings, applies them to the window, and saves.
    pub fn edit_settings<R>(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Settings) -> R,
    ) -> R {
        let before = self.workspace.settings().clone();
        let result = change(self.workspace.settings_mut());
        if *self.workspace.settings() != before {
            let settings = self.workspace.settings();
            if before.profile_photo() != settings.profile_photo() {
                self.profile_image = settings.profile_photo().and_then(photo::image);
            }
            if before.theme() != settings.theme()
                || before.density() != settings.density()
                || before.brand_colour() != settings.brand_colour()
            {
                theme::apply(settings, cx);
            }
            cx.emit(StoreEvent::SettingsChanged);
            self.changed(cx);
        }
        result
    }

    /// Marks `task` done, or reopens it to the open status it held before
    /// being completed (defaulting to [`Status::InProgress`] for a task that
    /// was already done when loaded).
    pub fn toggle_task_done(
        &mut self,
        task: TaskId,
        cx: &mut Context<Self>,
    ) -> Result<Status, ModelError> {
        let current = self
            .workspace
            .document()
            .task(task)
            .ok_or(ModelError::MissingTask(task))?
            .status();
        // A task ID can refer to different tasks in the two documents.
        let key = (self.mode(), task);
        let next = if current == Status::Done {
            self.prior_status
                .get(&key)
                .copied()
                .filter(|status| status.is_open())
                .unwrap_or(Status::InProgress)
        } else {
            Status::Done
        };
        self.edit(cx, |document, today| {
            document.set_task_status(task, next, today)
        })?;
        if current == Status::Done {
            self.prior_status.remove(&key);
        } else {
            self.prior_status.insert(key, current);
        }
        Ok(next)
    }

    /// Writes the workspace again after a write that failed.
    pub fn retry_save(&mut self, cx: &mut Context<Self>) {
        if self.saving.is_none() && self.has_unsaved_changes() {
            self.start_save(cx);
        }
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        if self.file.is_none() {
            // Dialogs wait for this event before navigating to the new item.
            cx.emit(StoreEvent::Saved);
            cx.notify();
            return;
        }
        self.revision += 1;
        if self.saving.is_none() && !self.quitting {
            self.start_save(cx);
        }
        cx.notify();
    }

    fn start_save(&mut self, cx: &mut Context<Self>) {
        let Some(file) = self.file.clone() else {
            return;
        };
        let revision = self.revision;
        let workspace = self.workspace.clone();
        let write = cx.background_spawn(async move {
            file.save(revision, &workspace)
                .map_err(|error| SharedString::from(error.to_string()))
        });
        self.saving = Some(cx.spawn(async move |store, cx| {
            let result = write.await;
            store
                .update(cx, |store, cx| {
                    store.saving = None;
                    match result {
                        Ok(()) => {
                            store.saved_revision = revision;
                            store.save_error = None;
                            if store.has_unsaved_changes() && !store.quitting {
                                store.start_save(cx);
                            } else if !store.has_unsaved_changes() {
                                cx.emit(StoreEvent::Saved);
                            }
                        }
                        Err(error) => {
                            store.save_error = Some(error);
                            cx.emit(StoreEvent::SaveFailed);
                        }
                    }
                    cx.notify();
                })
                .ok();
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_late_autosave_cannot_replace_the_quit_snapshot() {
        let home = tempfile::tempdir().unwrap();
        let file = WorkspaceFile {
            storage: Storage::at(home.path().join("workspace.json")),
            written: Mutex::new(0),
        };
        let mut workspace = Workspace::new();
        workspace.settings_mut().set_profile_name("Final");
        file.save(2, &workspace).unwrap();
        workspace.settings_mut().set_profile_name("First");
        file.save(1, &workspace).unwrap();

        let planner_core::LoadOutcome::Loaded(saved) = file.storage.load().unwrap() else {
            panic!("no workspace on exit");
        };
        assert_eq!(saved.settings().profile_name(), "Final");
    }
}
