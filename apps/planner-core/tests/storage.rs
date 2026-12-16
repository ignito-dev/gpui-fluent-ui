use std::{fs, thread};

use planner_core::{
    BrandColour, Command, Date, Density, FORMAT_VERSION, LoadOutcome, ProjectDraft, Storage,
    StorageError, TaskDraft, Theme, Workspace, WorkspaceMode,
};
use serde_json::{Value, json};
use tempfile::tempdir;

fn today() -> Date {
    Date::new(2026, 5, 20).unwrap()
}

#[test]
fn missing_file_and_round_trip_with_settings() {
    let directory = tempdir().unwrap();
    let path = directory.path().join("Planner/workspace.json");
    let storage = Storage::resolve(Some(&path)).unwrap();
    assert_eq!(storage.path(), path);
    let missing = storage.load().unwrap();
    assert!(missing.is_missing());
    assert_eq!(missing.into_workspace(), Workspace::new());
    assert!(!path.exists());

    let mut workspace = Workspace::sample(today()).unwrap();
    let settings = workspace.settings_mut();
    settings.set_theme(Theme::HighContrast);
    settings.set_brand_colour(BrandColour::Custom("#aa0bb8".parse().unwrap()));
    settings.set_density(Density::Compact);
    settings
        .set_shortcut(Command::Search, "Primary+Alt+K".parse().unwrap())
        .unwrap();
    storage.save(&workspace).unwrap();
    assert_eq!(
        storage.load().unwrap(),
        LoadOutcome::Loaded(workspace.clone())
    );

    let bytes = fs::read(&path).unwrap();
    let value: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(value["format_version"], FORMAT_VERSION);
    assert_eq!(value["settings"]["brand_colour"]["custom"], "#AA0BB8");
    assert_eq!(value["settings"]["shortcuts"]["search"], "Primary+Alt+K");
    assert!(
        value["document"]["tasks"][0]["created_date"]
            .as_str()
            .is_some()
    );
    storage.save(&workspace).unwrap();
    assert_eq!(fs::read(&path).unwrap(), bytes);

    let original_next_id = value["document"]["next_id"].as_u64().unwrap();
    let mut loaded = storage.load().unwrap().into_workspace();
    assert_eq!(
        loaded
            .document_mut()
            .add_person("Next person")
            .unwrap()
            .get(),
        original_next_id
    );
    storage.save(&loaded).unwrap();
    assert_eq!(storage.load().unwrap(), LoadOutcome::Loaded(loaded));
    assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
}

#[test]
fn legacy_edits_and_personal_tasks_survive_mode_changes_and_restarts() {
    let directory = tempdir().unwrap();
    let storage = Storage::at(directory.path().join("workspace.json"));
    let mut original = Workspace::sample(today()).unwrap();
    original.document_mut().add_person("Extra member").unwrap();
    original.settings_mut().set_theme(Theme::Dark);
    storage.save(&original).unwrap();

    let mut legacy: Value = serde_json::from_slice(&fs::read(storage.path()).unwrap()).unwrap();
    legacy["format_version"] = json!(1);
    legacy.as_object_mut().unwrap().remove("mode");
    legacy.as_object_mut().unwrap().remove("personal_document");
    let bytes = serde_json::to_vec(&legacy).unwrap();
    fs::write(storage.path(), &bytes).unwrap();
    let mut workspace = storage.load().unwrap().into_workspace();
    assert_eq!(workspace, original);
    assert_eq!(workspace.mode(), WorkspaceMode::Demo);
    assert_eq!(fs::read(storage.path()).unwrap(), bytes);

    workspace.set_mode(WorkspaceMode::Personal);
    assert_eq!(workspace.settings().theme(), Theme::Dark);
    let document = workspace.document_mut();
    assert_eq!(document.people().len(), 0);
    assert_eq!(document.tasks().len(), 0);
    assert_eq!(document.projects().len(), 1);
    let inbox = document.projects().next().unwrap();
    assert_eq!(inbox.name(), "Inbox");
    let draft = TaskDraft::new(inbox.id(), "Collect groceries");
    document.create_task(draft, today()).unwrap();
    storage.save(&workspace).unwrap();

    let mut loaded = storage.load().unwrap().into_workspace();
    assert_eq!(loaded.mode(), WorkspaceMode::Personal);
    assert_eq!(loaded.document(), workspace.document());
    loaded.set_mode(WorkspaceMode::Demo);
    assert_eq!(loaded.document(), original.document());
    storage.save(&loaded).unwrap();

    let mut loaded = storage.load().unwrap().into_workspace();
    assert_eq!(loaded.mode(), WorkspaceMode::Demo);
    loaded.set_mode(WorkspaceMode::Personal);
    assert_eq!(loaded, workspace);
}

#[test]
fn invalid_or_missing_inactive_document_cannot_be_silently_replaced() {
    let directory = tempdir().unwrap();
    let storage = Storage::at(directory.path().join("workspace.json"));
    storage.save(&Workspace::sample(today()).unwrap()).unwrap();
    let original: Value = serde_json::from_slice(&fs::read(storage.path()).unwrap()).unwrap();
    for (mode, inactive) in [("demo", "personal_document"), ("personal", "document")] {
        let mut file = original.clone();
        file["mode"] = json!(mode);
        file[inactive]["next_id"] = json!(1);
        fs::write(storage.path(), serde_json::to_vec(&file).unwrap()).unwrap();
        assert!(matches!(
            storage.load(),
            Err(StorageError::InvalidDocument { .. })
        ));
        file.as_object_mut().unwrap().remove(inactive);
        fs::write(storage.path(), serde_json::to_vec(&file).unwrap()).unwrap();
        assert!(matches!(storage.load(), Err(StorageError::Decode { .. })));
    }

    let mut file = original;
    file["mode"] = json!("unknown");
    fs::write(storage.path(), serde_json::to_vec(&file).unwrap()).unwrap();
    assert!(matches!(storage.load(), Err(StorageError::Decode { .. })));
    file.as_object_mut().unwrap().remove("mode");
    fs::write(storage.path(), serde_json::to_vec(&file).unwrap()).unwrap();
    assert!(matches!(storage.load(), Err(StorageError::Decode { .. })));
}

#[test]
fn deleting_the_inbox_is_permanent() {
    let directory = tempdir().unwrap();
    let storage = Storage::at(directory.path().join("workspace.json"));
    let mut workspace = Workspace::new();
    workspace.set_mode(WorkspaceMode::Personal);
    let inbox = workspace.document().projects().next().unwrap().id();
    workspace.document_mut().delete_project(inbox).unwrap();
    workspace.set_mode(WorkspaceMode::Demo);
    storage.save(&workspace).unwrap();
    let mut loaded = storage.load().unwrap().into_workspace();
    loaded.set_mode(WorkspaceMode::Personal);
    assert_eq!(loaded.document().projects().len(), 0);
}

#[test]
fn corrupt_json_and_newer_versions_are_explained_and_untouched() {
    let directory = tempdir().unwrap();
    let storage = Storage::at(directory.path().join("workspace.json"));
    let bytes = b"{\"format_version\": 1, \"document\":";
    fs::write(storage.path(), bytes).unwrap();
    let error = storage.load().unwrap_err();
    assert!(matches!(error, StorageError::Decode { .. }));
    assert!(error.to_string().contains("Could not read"));
    assert_eq!(fs::read(storage.path()).unwrap(), bytes);

    fs::write(storage.path(), br#"{"format_version":0}"#).unwrap();
    let error = storage.load().unwrap_err();
    assert!(matches!(
        error,
        StorageError::UnsupportedVersion { version: 0, .. }
    ));
    assert!(error.to_string().contains("supports formats 1 to 2"));

    let version = FORMAT_VERSION + 1;
    let bytes = serde_json::to_vec(&json!({
        "format_version": version, "entirely_different_document": ["new format"],
    }))
    .unwrap();
    fs::write(storage.path(), &bytes).unwrap();
    let error = storage.load().unwrap_err();
    assert!(
        matches!(error, StorageError::UnsupportedVersion { version: found, .. } if found == version)
    );
    assert!(error.to_string().contains("Update Planner to open it"));
    assert_eq!(fs::read(storage.path()).unwrap(), bytes);
}

#[test]
fn rejects_dangling_references_and_inconsistent_records() {
    let directory = tempdir().unwrap();
    let storage = Storage::at(directory.path().join("workspace.json"));
    storage.save(&Workspace::sample(today()).unwrap()).unwrap();
    let original: Value = serde_json::from_slice(&fs::read(storage.path()).unwrap()).unwrap();

    let mut cases = Vec::new();
    let mut dangling = original.clone();
    dangling["document"]["tasks"][0]["project"] = json!(9999);
    cases.push((dangling, "Project 9999 does not exist"));
    let mut dangling = original.clone();
    dangling["document"]["tasks"][0]["assignee"] = json!(9999);
    cases.push((dangling, "Person 9999 does not exist"));
    let mut dangling = original.clone();
    dangling["document"]["tasks"][0]["tags"] = json!([9999]);
    cases.push((dangling, "Tag 9999 does not exist"));
    let mut dangling = original.clone();
    dangling["document"]["projects"][0]["members"] = json!([9999]);
    cases.push((dangling, "invalid member"));
    let mut dangling = original.clone();
    dangling["document"]["active_person"] = json!(9999);
    cases.push((dangling, "local account is invalid"));
    let mut missing_completion = original.clone();
    missing_completion["document"]["tasks"][0]["completed_date"] = Value::Null;
    cases.push((missing_completion, "completion date that disagrees"));
    let mut duplicate_id = original.clone();
    duplicate_id["document"]["tasks"][0]["checklist"][0]["id"] =
        original["document"]["people"][0]["id"].clone();
    cases.push((duplicate_id, "is used more than once"));
    let mut invalid_counter = original;
    invalid_counter["document"]["next_id"] = json!(1);
    cases.push((invalid_counter, "outside the allocated range"));

    for (value, message) in cases {
        let bytes = serde_json::to_vec(&value).unwrap();
        fs::write(storage.path(), &bytes).unwrap();
        let error = storage.load().unwrap_err();
        assert!(matches!(error, StorageError::InvalidDocument { .. }));
        assert!(error.to_string().contains(message), "{error}");
        assert_eq!(fs::read(storage.path()).unwrap(), bytes);
    }
}

#[test]
fn newer_minor_fields_are_tolerated_and_unknown_values_are_reported() {
    let directory = tempdir().unwrap();
    let storage = Storage::at(directory.path().join("workspace.json"));
    let workspace = Workspace::sample(today()).unwrap();
    storage.save(&workspace).unwrap();
    let standard = fs::read(storage.path()).unwrap();
    let mut value: Value = serde_json::from_slice(&standard).unwrap();
    value["future_top_level"] = json!("a hint for another writer");
    value["document"]["future_document"] = json!([1, 2]);
    value["document"]["projects"][0]["future_project"] = json!("new property");
    value["document"]["tasks"][0]["future_task"] = json!({"nested": true});
    value["settings"]["future_setting"] = json!(true);
    fs::write(storage.path(), serde_json::to_vec(&value).unwrap()).unwrap();
    assert_eq!(
        storage.load().unwrap(),
        LoadOutcome::Loaded(workspace.clone())
    );
    storage.save(&workspace).unwrap();
    assert_eq!(fs::read(storage.path()).unwrap(), standard);
    value["document"]["tasks"][0]["status"] = json!("future_status");
    fs::write(storage.path(), serde_json::to_vec(&value).unwrap()).unwrap();
    let error = storage.load().unwrap_err();
    assert!(matches!(error, StorageError::Decode { .. }));
    assert!(error.to_string().contains("future_status"));
}

#[test]
fn simultaneous_saves_publish_one_whole_workspace() {
    let directory = tempdir().unwrap();
    let storage = Storage::at(directory.path().join("workspace.json"));
    let first = Workspace::sample(today()).unwrap();
    let mut second = Workspace::new();
    let document = second.document_mut();
    let project = document
        .create_project(ProjectDraft::new("Repairs"))
        .unwrap();
    document
        .create_task(TaskDraft::new(project, "Repair the bench"), today())
        .unwrap();
    storage.save(&first).unwrap();
    thread::scope(|scope| {
        let left = scope.spawn(|| storage.save(&first));
        let right = scope.spawn(|| storage.save(&second));
        for _ in 0..8 {
            let loaded = storage.load().unwrap();
            let LoadOutcome::Loaded(workspace) = loaded else {
                panic!("Workspace disappeared");
            };
            assert!(workspace == first || workspace == second);
        }
        left.join().unwrap().unwrap();
        right.join().unwrap().unwrap();
    });
    let final_workspace = storage.load().unwrap().into_workspace();
    assert!(final_workspace == first || final_workspace == second);
    assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);
}
