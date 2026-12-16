use std::collections::BTreeSet;

use planner_core::{
    AssigneeFilter, Date, DueWindow, Priority, Status, TaskFilter, TaskSort, TaskSortKey, Workspace,
};

#[test]
fn sample_is_deterministic_relationally_sound_and_relative_to_today() {
    let today = Date::new(2026, 5, 20).unwrap();
    let later = today.tomorrow().unwrap();
    let workspace = Workspace::sample(today).unwrap();
    assert_eq!(workspace, Workspace::sample(today).unwrap());
    let shifted = Workspace::sample(later).unwrap();
    assert_ne!(workspace, shifted);
    let document = workspace.document();
    assert_eq!(document.projects().len(), 5);
    assert_eq!(document.people().len(), 8);
    assert_eq!(document.tags().len(), 12);
    assert_eq!(document.tasks().len(), 70);
    assert!(document.active_person().is_some());
    assert!(
        document
            .projects()
            .all(|project| !project.members().is_empty())
    );
    assert_eq!(
        document
            .tasks()
            .map(|task| task.status())
            .collect::<BTreeSet<_>>(),
        BTreeSet::from(Status::ALL)
    );
    assert_eq!(
        document
            .tasks()
            .map(|task| task.priority())
            .collect::<BTreeSet<_>>(),
        BTreeSet::from(Priority::ALL)
    );
    assert!(
        document
            .tasks()
            .any(|task| task.checklist().iter().any(|item| item.is_done()))
    );
    assert!(
        document
            .tasks()
            .any(|task| task.checklist().iter().any(|item| !item.is_done()))
    );
    assert!(document.tasks().any(|task| {
        task.due_date()
            .is_some_and(|date| date > "2026-06-20".parse().unwrap())
    }));
    for window in [
        DueWindow::Overdue,
        DueWindow::Today,
        DueWindow::ThisWeek,
        DueWindow::NoDate,
    ] {
        let filter = TaskFilter {
            due: Some(window),
            ..TaskFilter::default()
        };
        assert!(
            !document
                .query_tasks(&filter, TaskSort::default(), today)
                .is_empty()
        );
    }

    let mut ids = BTreeSet::new();
    for project in document.projects() {
        assert!(ids.insert(project.id().get()));
        assert!(project.start_date() <= project.due_date());
        assert!(
            project
                .members()
                .iter()
                .all(|member| document.person(*member).is_some())
        );
    }
    for person in document.people() {
        assert!(ids.insert(person.id().get()));
    }
    for tag in document.tags() {
        assert!(ids.insert(tag.id().get()));
    }
    let advance = |date: Date| date.tomorrow().unwrap();
    for (task, following) in document.tasks().zip(shifted.document().tasks()) {
        assert!(ids.insert(task.id().get()));
        let project = document.project(task.project()).unwrap();
        assert!(task.assignee().is_none_or(|person| {
            document.person(person).is_some() && project.members().contains(&person)
        }));
        assert!(task.tags().iter().all(|tag| document.tag(*tag).is_some()));
        assert_eq!(
            task.completed_date().is_some(),
            task.status() == Status::Done
        );
        assert!(task.created_date() <= today);
        if let Some(completed) = task.completed_date() {
            assert!(task.created_date() <= completed && completed <= today);
        }
        assert_eq!(task.id(), following.id());
        assert_eq!(task.title(), following.title());
        assert_eq!(advance(task.created_date()), following.created_date());
        assert_eq!(
            task.completed_date().map(advance),
            following.completed_date()
        );
        assert_eq!(task.due_date().map(advance), following.due_date());
        assert!(!task.notes().is_empty());
        for item in task.checklist() {
            assert!(ids.insert(item.id().get()));
        }
    }
}

#[test]
fn sample_dates_remain_valid_at_calendar_boundaries() {
    for today in [Date::MIN, Date::MAX] {
        let workspace = Workspace::sample(today).unwrap();
        assert!(
            workspace
                .document()
                .projects()
                .all(|project| project.start_date() <= project.due_date())
        );
        assert!(workspace.document().tasks().all(|task| {
            task.created_date() <= today
                && task
                    .completed_date()
                    .is_none_or(|date| task.created_date() <= date && date <= today)
        }));
    }
}

/// The day the pictures and the interface tests are run on.
fn a_wednesday() -> Date {
    Date::new(2026, 5, 20).unwrap()
}

#[test]
fn the_sample_projects_are_at_five_different_stages() {
    let today = a_wednesday();
    let workspace = Workspace::sample(today).unwrap();
    let document = workspace.document();
    let overview = document.overview(today);
    let stages: Vec<_> = document
        .projects()
        .map(|project| {
            let progress = overview.projects[&project.id()];
            (
                project.name(),
                progress.done(),
                progress.total(),
                progress.overdue(),
                project.due_date().unwrap().to_string(),
            )
        })
        .collect();
    assert_eq!(
        stages,
        [
            // All but finished, and nothing late.
            ("Repair café pilot", 12, 14, 0, "2026-05-30".to_owned()),
            // About a third done.
            ("Station garden", 5, 14, 1, "2026-06-26".to_owned()),
            // Well under way.
            ("Tool library", 9, 14, 2, "2026-06-13".to_owned()),
            // Early, and behind.
            ("Open studio weekend", 3, 14, 4, "2026-06-08".to_owned()),
            // Only just begun.
            ("Workshop fit-out", 1, 14, 0, "2026-07-29".to_owned()),
        ]
    );
    // No two cards of the Overview say the same thing.
    let said: BTreeSet<_> = stages
        .iter()
        .map(|(_, done, _, overdue, _)| (done, overdue))
        .collect();
    assert_eq!(said.len(), stages.len());
    let members: Vec<_> = document
        .projects()
        .map(|project| project.members().len())
        .collect();
    assert_eq!(members, [4, 4, 5, 4, 3]);
}

#[test]
fn the_sample_work_is_spread_unevenly_over_the_people() {
    let today = a_wednesday();
    let workspace = Workspace::sample(today).unwrap();
    let document = workspace.document();
    let overview = document.overview(today);
    let loads: Vec<_> = document
        .people()
        .map(|person| {
            let load = overview.people[&person.id()];
            (
                person.name(),
                load.count(Status::InProgress),
                load.count(Status::Blocked),
                load.count(Status::NotStarted),
                load.overdue(),
            )
        })
        .collect();
    assert_eq!(
        loads,
        [
            ("Nora Wrenwick", 2, 0, 2, 0),
            ("Iona Mossvale", 0, 0, 2, 0),
            ("Bryn Ashmere", 2, 1, 3, 2),
            ("Mina Dovewell", 2, 0, 3, 2),
            ("Kit Ferncombe", 3, 2, 3, 2),
            ("Tari Alderwick", 1, 0, 2, 0),
            ("Eden Flintmarsh", 0, 0, 1, 0),
            ("Rafi Larkden", 1, 1, 3, 1),
        ]
    );
    // Some people are busy and some are not: the workload chart is not a pattern.
    let open: BTreeSet<_> = document
        .people()
        .map(|person| overview.people[&person.id()].open())
        .collect();
    assert_eq!(open, BTreeSet::from([1, 2, 3, 4, 5, 6, 8]));

    let counts = document.navigation_counts(today);
    assert_eq!(counts.open_tasks, 40);
    assert_eq!(counts.my_tasks, 4);
    assert_eq!(counts.due_today, 3);
    assert_eq!(counts.overdue, 7);
    assert_eq!(counts.unassigned, 6);
    assert_eq!(counts.active_projects, 5);
    // Every count is of open tasks, so the people and the unassigned add up to them.
    let assigned: usize = document
        .people()
        .map(|person| overview.people[&person.id()].open())
        .sum();
    assert_eq!(assigned + counts.unassigned, counts.open_tasks);
}

#[test]
fn the_active_person_has_a_short_list_with_work_under_way_and_work_due_soon() {
    let today = a_wednesday();
    let workspace = Workspace::sample(today).unwrap();
    let document = workspace.document();
    let nora = document.active_person().unwrap();
    assert_eq!(nora.name(), "Nora Wrenwick");
    let filter = TaskFilter {
        assignee: AssigneeFilter::Person(nora.id()),
        statuses: Status::ALL
            .into_iter()
            .filter(|status| status.is_open())
            .collect(),
        ..TaskFilter::default()
    };
    let sort = TaskSort {
        key: TaskSortKey::DueDate,
        ..TaskSort::default()
    };
    let mine: Vec<_> = document
        .query_tasks(&filter, sort, today)
        .into_iter()
        .map(|task| (task.title(), task.status(), task.due_date().unwrap()))
        .collect();
    let day = |day: i8| Date::new(2026, 5, day).unwrap();
    assert_eq!(
        mine,
        [
            ("Write the visitor listing", Status::InProgress, day(20)),
            ("Send the post-event survey", Status::InProgress, day(21)),
            ("Plan the printed timetable", Status::NotStarted, day(25)),
            (
                "Draft the visitor feedback prompts",
                Status::NotStarted,
                Date::new(2026, 6, 2).unwrap()
            ),
        ]
    );
}

#[test]
fn the_sample_dates_tell_one_story() {
    let today = a_wednesday();
    let workspace = Workspace::sample(today).unwrap();
    let document = workspace.document();
    let days = |from: Date, to: Date| (to - from).get_days();
    for task in document.tasks() {
        let title = task.title();
        let project = document.project(task.project()).unwrap();
        let (start, end) = (project.start_date().unwrap(), project.due_date().unwrap());
        // A task was written down once its project had started, and is due, if it is due
        // at all, after it was written down and before the project is.
        assert!(start <= task.created_date(), "{title}");
        if let Some(due) = task.due_date() {
            assert!(task.created_date() < due && due <= end, "{title}");
        }
        match task.completed_date() {
            // Finished work was due in the past, and was finished within a few days of
            // the day it was due.
            Some(completed) => {
                let due = task.due_date().expect("finished work had a due date");
                assert!(due < today, "{title}");
                assert!(days(due, completed).abs() <= 3, "{title}");
            }
            // Nothing has been late for longer than a fortnight.
            None => assert!(
                task.due_date().is_none_or(|due| days(due, today) <= 14),
                "{title}"
            ),
        }
        // Somebody did what is done, and somebody has what is under way or stuck.
        if task.status() != Status::NotStarted {
            assert!(task.assignee().is_some(), "{title}");
        }
    }
    // A project that started last week has nothing late in it.
    let overview = document.overview(today);
    for project in document.projects() {
        if days(project.start_date().unwrap(), today) <= 7 {
            assert_eq!(overview.projects[&project.id()].overdue(), 0);
        }
    }
}
