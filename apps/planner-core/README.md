# Planner Core

Planner Core is the local data layer for Planner. It has no GPUI or workspace dependencies. The caller supplies calendar dates for queries and edits that depend on today.

## Using the model

- `Workspace` owns separate demo and personal documents and shared `Settings`. Use `Workspace::set_mode` to select the document returned by `document` and `document_mut`. Clear selections on switch because both documents can allocate the same IDs. The personal document starts with an Inbox project and Home, Work and Errands tags. Use `Storage::resolve(explicit_path)` to select a file. `Storage::load` distinguishes an existing workspace from a missing file. A missing file provides a workspace in demo mode with an empty demo document. Call `Workspace::sample(today)` when the first-run experience should show the sample team.
- `Document` owns projects, tasks, people, tags and the current local account selection. Look up records by typed ID or iterate over them in ID order. The document allocates from one increasing integer counter for all record types, including checklist items. It keeps that counter across saves and deletions.
- Use `ProjectDraft` for the details, schedule and members steps. Call `validate_project_step` as the user advances and `validate_project` to check the whole form. Each issue has a field and a display message. Creation and editing recheck the form. The name is trimmed, required, limited to 80 Unicode characters and unique ignoring case, including among archived projects. Start and due dates and the member list are optional. A due date must be on or after the start date when both are set. Each selected member must exist.
- Use `TaskDraft` and `Task::to_draft` to create or edit a task. Use the document's targeted status, priority, move, duplicate and delete operations from the context menu. Titles and names are trimmed and non-empty. Notes and project descriptions retain their original whitespace. People can share names. Tag names are unique ignoring case. Person initials use the first grapheme of the first and last words, uppercased, or one grapheme for a single-word name.
- A task must belong to an existing project. Any existing person can be assigned, so moving a task preserves its assignee even when that person is outside the destination's member list. Deleting a person clears their assignments and account selection and removes them from project membership. Deleting a tag removes it from all tasks. Projects with tasks must be emptied before deletion. Archiving a project keeps its tasks and members.
- Changing a task to done records the supplied date. Further edits while done preserve that date, and reopening clears it. A duplicate stays in the same project and keeps its notes, priority, due date, assignee, tags and checklist text. It appends ` (copy)` to the title, starts today in the not-started status and gets new unchecked checklist entries.
- `Settings` exposes an optional personal name and profile thumbnail, appearance, brand colour, spacing and shortcut overrides. The thumbnail is a base64-encoded PNG. Empty profile fields are omitted when saving. Use `Command::ALL` to populate the shortcut editor. Parse chords with `str::parse` and call `Chord::resolve(platform)` to turn Primary into Command or Control. Overrides must be free on both platform variants. Planner checks every proposed change against overrides and defaults, including a single-command reset. Resetting all shortcuts restores all defaults together.

## Queries

`Document::query_tasks` combines filters with AND and accepts any value within each selected status or priority set. Text is matched as a single trimmed, case-folded Unicode phrase against the title, notes and tag names. Diacritics are retained and canonically equivalent spellings are not normalised. Sort ties keep ID order in both directions. Undated and unassigned tasks sort last in either direction when sorting by those fields. Sorting by due date puts open tasks before done ones in either direction, each group in due-date order, so a list in that order opens on the next thing due.

The overdue window covers open tasks due before today. The today and this-week windows include completed tasks with matching dates. This week runs from today through Sunday inclusive. The no-date window includes any task without a due date.

`Document::search` includes tasks and projects and ranks exact names first, followed by prefixes, other name matches and details. Details include task notes, tag names and project descriptions. Ties use case-folded name, then project before task, then ID. Blank searches return no hits.

`Document::overview` computes project progress and per-person workload in one pass through the tasks. Empty projects have a completion fraction of zero. Workload and overdue counts include open work only. Queries and aggregates include archived projects and their tasks. The active-project badge excludes archived projects. The remaining navigation badges count open tasks, and the personal badge uses the local account selection.

## Workspace file

Path precedence is an explicit path, a non-empty `PLANNER_DATA_FILE`, then `Planner/workspace.json` in the platform's per-user data directory. Saves create missing parent directories. The file stores a format version, the selected mode (`demo` or `personal`), both documents and shared settings. The `document` field always holds the demo data. Records are arrays ordered by ID. References are integers, dates are ISO calendar strings, and enum values use snake case.

```json
{
  "format_version": 2,
  "mode": "demo",
  "personal_document": {
    "next_id": 1,
    "active_person": null,
    "projects": [],
    "tasks": [],
    "people": [],
    "tags": []
  },
  "document": {
    "next_id": 6,
    "active_person": 1,
    "projects": [
      {
        "id": 3,
        "name": "Workshop launch",
        "description": "Prepare the shared workshop for its first visitors.",
        "colour": "teal",
        "start_date": "2026-05-18",
        "due_date": null,
        "members": [1],
        "archived": false
      }
    ],
    "tasks": [
      {
        "id": 4,
        "project": 3,
        "title": "Book the rehearsal room",
        "notes": "Check step-free access when confirming the booking.",
        "status": "in_progress",
        "priority": "medium",
        "due_date": "2026-05-22",
        "assignee": 1,
        "tags": [2],
        "checklist": [{"id": 5, "title": "Confirm the room capacity", "done": false}],
        "created_date": "2026-05-20",
        "completed_date": null
      }
    ],
    "people": [{"id": 1, "name": "Nora Wrenwick"}],
    "tags": [{"id": 2, "name": "Bookings"}]
  },
  "settings": {
    "theme": "dark",
    "brand_colour": {"custom": "#1A7080"},
    "density": "compact",
    "shortcuts": {"search": "Primary+Alt+K"}
  }
}
```

A named brand colour is stored as a string such as `"teal"`. The shortcut map contains overrides only. The version is a whole number. Compatible writers can add optional object fields without changing it. This reader ignores those fields and drops them on resave, so use extra fields only for data that can safely be discarded. Version 1 files open in demo mode with all existing edits and a fresh personal document. The next save writes version 2 so older builds cannot accidentally discard personal data. Unknown enum values and formats other than versions 1 and 2 are rejected. Invalid JSON, broken references, invalid lifecycle state and conflicting shortcuts produce readable errors. Loading leaves the file untouched.

Saving writes and flushes a temporary file in the same directory, synchronises its contents, then atomically replaces the target. Each concurrent save publishes a complete file. The last successful replacement wins. Windows refuses to replace a file while another handle has it open without sharing deletion (a second save, an indexer, a virus scanner), so there the replacement is retried for about 0.4 seconds before the save fails.
