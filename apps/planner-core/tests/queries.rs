use std::time::{Duration, Instant};

use planner_core::{
    AssigneeFilter, Date, Document, DueWindow, NavigationCounts, PersonId, Priority, ProjectDraft,
    ProjectId, SearchHit, SortDirection, Status, TagId, TaskDraft, TaskFilter, TaskId, TaskSort,
    TaskSortKey,
};

fn day(day: i8) -> Date {
    Date::new(2026, 5, day).unwrap()
}

struct Fixture {
    document: Document,
    alpha: ProjectId,
    zebra: ProjectId,
    empty: ProjectId,
    ada: PersonId,
    zed: PersonId,
    idle: PersonId,
    cafe: TagId,
    tasks: [TaskId; 7],
}

fn fixture() -> Fixture {
    let mut document = Document::new();
    let zebra = document.create_project(ProjectDraft::new("Zebra")).unwrap();
    let alpha = document.create_project(ProjectDraft::new("alpha")).unwrap();
    let empty = document.create_project(ProjectDraft::new("Empty")).unwrap();
    let zed = document.add_person("Zed Elm").unwrap();
    let ada = document.add_person("ada Birch").unwrap();
    let idle = document.add_person("Wynn").unwrap();
    document.set_active_person(Some(ada)).unwrap();
    let cafe = document.add_tag("Café").unwrap();
    let tasks = [
        (
            zebra,
            "Zulu",
            Status::NotStarted,
            Priority::Low,
            None,
            None,
            11,
        ),
        (
            alpha,
            "apple",
            Status::InProgress,
            Priority::High,
            Some(zed),
            Some(19),
            12,
        ),
        (
            zebra,
            "APPLE",
            Status::Blocked,
            Priority::Medium,
            Some(ada),
            Some(20),
            10,
        ),
        (
            alpha,
            "beta",
            Status::Done,
            Priority::Urgent,
            Some(zed),
            Some(18),
            12,
        ),
        (
            alpha,
            "Delta",
            Status::NotStarted,
            Priority::Medium,
            Some(ada),
            Some(24),
            11,
        ),
        (
            zebra,
            "Foxtrot",
            Status::InProgress,
            Priority::High,
            None,
            Some(25),
            13,
        ),
        (
            alpha,
            "Golf",
            Status::Done,
            Priority::Low,
            None,
            Some(20),
            10,
        ),
    ]
    .map(
        |(project, title, status, priority, assignee, due, created)| {
            let mut draft = TaskDraft::new(project, title);
            draft.status = status;
            draft.priority = priority;
            draft.assignee = assignee;
            draft.due_date = due.map(day);
            if title.eq_ignore_ascii_case("apple") {
                draft.tags.insert(cafe);
            }
            if title == "apple" {
                draft.notes = "Check the Straße measurements".into();
            }
            document.create_task(draft, day(created)).unwrap()
        },
    );
    Fixture {
        document,
        alpha,
        zebra,
        empty,
        ada,
        zed,
        idle,
        cafe,
        tasks,
    }
}

#[test]
fn every_filter_and_a_combined_filter() {
    let Fixture {
        document,
        zebra,
        ada,
        cafe,
        tasks: [a, b, c, d, e, f, g],
        ..
    } = fixture();
    let check = |filter, expected: &[TaskId]| {
        let mut actual: Vec<_> = document
            .query_tasks(&filter, TaskSort::default(), day(20))
            .into_iter()
            .map(|task| task.id())
            .collect();
        actual.sort_unstable();
        assert_eq!(actual, expected);
    };
    check(TaskFilter::default(), &[a, b, c, d, e, f, g]);
    check(
        TaskFilter {
            project: Some(zebra),
            ..TaskFilter::default()
        },
        &[a, c, f],
    );
    check(
        TaskFilter {
            statuses: [Status::Blocked, Status::Done].into(),
            ..TaskFilter::default()
        },
        &[c, d, g],
    );
    check(
        TaskFilter {
            priorities: [Priority::Medium, Priority::Urgent].into(),
            ..TaskFilter::default()
        },
        &[c, d, e],
    );
    check(
        TaskFilter {
            assignee: AssigneeFilter::Person(ada),
            ..TaskFilter::default()
        },
        &[c, e],
    );
    check(
        TaskFilter {
            assignee: AssigneeFilter::Unassigned,
            ..TaskFilter::default()
        },
        &[a, f, g],
    );
    check(
        TaskFilter {
            tag: Some(cafe),
            ..TaskFilter::default()
        },
        &[b, c],
    );
    for (due, expected) in [
        (DueWindow::Overdue, &[b][..]),
        (DueWindow::Today, &[c, g]),
        (DueWindow::ThisWeek, &[c, e, g]),
        (DueWindow::NoDate, &[a]),
    ] {
        check(
            TaskFilter {
                due: Some(due),
                ..TaskFilter::default()
            },
            expected,
        );
    }
    for (text, expected) in [
        ("  APPle  ", &[b, c][..]),
        ("STRASSE", &[b]),
        ("CAFÉ", &[b, c]),
        ("cafe", &[]),
        ("Cafe\u{301}", &[]),
        ("  ", &[a, b, c, d, e, f, g]),
    ] {
        check(
            TaskFilter {
                text: text.into(),
                ..TaskFilter::default()
            },
            expected,
        );
    }
    check(
        TaskFilter {
            project: Some(zebra),
            statuses: [Status::Done, Status::Blocked].into(),
            priorities: [Priority::Medium, Priority::Urgent].into(),
            assignee: AssigneeFilter::Person(ada),
            tag: Some(cafe),
            due: Some(DueWindow::Today),
            text: "CAFÉ".into(),
        },
        &[c],
    );
}

#[test]
fn every_sort_key_orders_both_directions_with_stable_ties() {
    let Fixture {
        document,
        tasks: [a, b, c, d, e, f, g],
        ..
    } = fixture();
    for (key, ascending, descending) in [
        (
            TaskSortKey::Title,
            [b, c, d, e, f, g, a],
            [a, g, f, e, d, b, c],
        ),
        // Open tasks first, the undated one last among them, then the done ones, in
        // either direction.
        (
            TaskSortKey::DueDate,
            [b, c, e, f, a, d, g],
            [f, e, c, b, a, g, d],
        ),
        (
            TaskSortKey::Priority,
            [a, g, c, e, b, f, d],
            [d, b, f, c, e, a, g],
        ),
        (
            TaskSortKey::Status,
            [a, e, b, f, c, d, g],
            [d, g, c, b, f, a, e],
        ),
        (
            TaskSortKey::ProjectName,
            [b, d, e, g, a, c, f],
            [a, c, f, b, d, e, g],
        ),
        (
            TaskSortKey::Assignee,
            [c, e, b, d, a, f, g],
            [b, d, c, e, a, f, g],
        ),
        (
            TaskSortKey::CreatedDate,
            [c, g, a, e, b, d, f],
            [f, b, d, a, e, c, g],
        ),
    ] {
        for (direction, expected) in [
            (SortDirection::Ascending, ascending),
            (SortDirection::Descending, descending),
        ] {
            let actual: Vec<_> = document
                .query_tasks(&TaskFilter::default(), TaskSort { key, direction }, day(20))
                .into_iter()
                .map(|task| task.id())
                .collect();
            assert_eq!(actual, expected, "{key:?} {direction:?}");
        }
    }
}

#[test]
fn this_week_includes_sunday_and_handles_the_last_supported_date() {
    let Fixture {
        document,
        tasks: [_, _, _, _, sunday, _, _],
        ..
    } = fixture();
    let filter = TaskFilter {
        due: Some(DueWindow::ThisWeek),
        ..TaskFilter::default()
    };
    let actual = document.query_tasks(&filter, TaskSort::default(), day(24));
    assert_eq!(actual.len(), 1);
    assert_eq!(actual[0].id(), sunday);
    assert!(
        document
            .query_tasks(&filter, TaskSort::default(), Date::MAX)
            .is_empty()
    );
}

#[test]
fn search_ranks_names_ahead_of_details_and_has_deterministic_ties() {
    let mut document = Document::new();
    let exact_project = document
        .create_project(ProjectDraft::new("Repair"))
        .unwrap();
    let prefix_project = document
        .create_project(ProjectDraft::new("Repair café"))
        .unwrap();
    let mut draft = ProjectDraft::new("Volunteer training");
    draft.description = "Training on repair techniques".into();
    let details = document.create_project(draft).unwrap();
    let tag = document.add_tag("Repair").unwrap();
    let ids = [
        "repair",
        "REPAIR",
        "Repair the bench",
        "Saturday repair",
        "A notice",
        "B checklist",
        "Unrelated",
    ]
    .map(|title| {
        let mut draft = TaskDraft::new(exact_project, title);
        if title == "A notice" {
            draft.notes = "Includes the repair timetable.".into();
        } else if title == "B checklist" {
            draft.tags.insert(tag);
        }
        document.create_task(draft, day(20)).unwrap()
    });
    let [exact, exact_again, prefix, substring, notes, tagged, _] = ids;
    let hits = document.search("  RePAIR ");
    assert_eq!(
        hits,
        [
            SearchHit::Project(document.project(exact_project).unwrap()),
            SearchHit::Task(document.task(exact).unwrap()),
            SearchHit::Task(document.task(exact_again).unwrap()),
            SearchHit::Project(document.project(prefix_project).unwrap()),
            SearchHit::Task(document.task(prefix).unwrap()),
            SearchHit::Task(document.task(substring).unwrap()),
            SearchHit::Task(document.task(notes).unwrap()),
            SearchHit::Task(document.task(tagged).unwrap()),
            SearchHit::Project(document.project(details).unwrap()),
        ]
    );
    assert!(document.search(" \t ").is_empty());
    assert!(document.search("absent").is_empty());
}

#[test]
fn overview_and_navigation_counts_include_empty_and_archived_projects() {
    let Fixture {
        mut document,
        alpha,
        zebra,
        empty,
        ada,
        zed,
        idle,
        ..
    } = fixture();
    document.set_project_archived(zebra, true).unwrap();
    let overview = document.overview(day(20));
    let progress = overview.projects[&alpha];
    assert_eq!(
        (progress.done(), progress.total(), progress.overdue()),
        (2, 4, 1)
    );
    assert_eq!(progress.fraction(), 0.5);
    assert_eq!(overview.projects[&zebra].total(), 3);
    let empty = overview.projects[&empty];
    assert_eq!((empty.done(), empty.total(), empty.overdue()), (0, 0, 0));
    assert_eq!(empty.fraction(), 0.0);
    let workload = overview.people[&ada];
    assert_eq!(workload.count(Status::NotStarted), 1);
    assert_eq!(workload.count(Status::Blocked), 1);
    assert_eq!(workload.count(Status::InProgress), 0);
    assert_eq!(workload.open(), 2);
    let workload = overview.people[&zed];
    assert_eq!(workload.count(Status::InProgress), 1);
    assert_eq!(workload.count(Status::Done), 0);
    assert_eq!((workload.open(), workload.overdue()), (1, 1));
    assert_eq!(overview.people[&idle].open(), 0);
    assert_eq!(
        document.navigation_counts(day(20)),
        NavigationCounts {
            open_tasks: 5,
            my_tasks: 2,
            due_today: 1,
            overdue: 1,
            unassigned: 2,
            active_projects: 2,
        }
    );
    document.set_active_person(None).unwrap();
    assert_eq!(document.navigation_counts(day(20)).my_tasks, 0);
}

#[test]
fn filters_and_sorts_fifty_thousand_tasks_in_a_debug_build() {
    let mut document = Document::new();
    let project = document
        .create_project(ProjectDraft::new("Inventory"))
        .unwrap();
    let tag = document.add_tag("Equipment").unwrap();
    let today = day(20);
    for index in 0..50_000 {
        let mut task = TaskDraft::new(project, format!("Check tool {:05}", 49_999 - index));
        task.status = if index % 2 == 0 {
            Status::InProgress
        } else {
            Status::NotStarted
        };
        task.notes = "Verify condition and update the equipment register.".into();
        task.tags.insert(tag);
        document.create_task(task, today).unwrap();
    }
    let filter = TaskFilter {
        project: Some(project),
        statuses: [Status::InProgress].into(),
        tag: Some(tag),
        text: "EQUIPMENT".into(),
        ..TaskFilter::default()
    };
    let start = Instant::now();
    let result = document.query_tasks(&filter, TaskSort::default(), today);
    let elapsed = start.elapsed();
    eprintln!(
        "50,000-task filter and title sort: {elapsed:?} ({} matches)",
        result.len()
    );
    assert_eq!(result.len(), 25_000);
    assert_eq!(result.first().unwrap().title(), "Check tool 00001");
    assert_eq!(result.last().unwrap().title(), "Check tool 49999");
    assert!(
        elapsed < Duration::from_millis(750),
        "query took {elapsed:?}"
    );
}
