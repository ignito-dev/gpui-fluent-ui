//! `cargo test -p gpui-fluent-ui --features test-support --example app_shell`

// The test macro writes paths into a crate named `gpui`.
extern crate gpui_fluent_ui as gpui;

use gpui_fluent_ui::base::Root;
use gpui_fluent_ui::test::TestWindowExt as _;
use gpui_fluent_ui::{
    AnyWindowHandle, App, AppContext as _, Entity, Role, TestAppContext, Window, px, size,
};

use super::Workbench;

fn open(cx: &mut TestAppContext) -> (Entity<Workbench>, AnyWindowHandle) {
    open_at(cx, 1200., 720.)
}

fn open_at(
    cx: &mut TestAppContext,
    width: f32,
    height: f32,
) -> (Entity<Workbench>, AnyWindowHandle) {
    cx.update(|cx| gpui_fluent_ui::init(cx).expect("the bundled font must load"));
    let mut view = None;
    let window = cx.open_window(size(px(width), px(height)), |window, cx| {
        let workbench = cx.new(|cx| Workbench::new(window, cx));
        view = Some(workbench.clone());
        Root::new(workbench, window, cx)
    });
    (view.expect("the window was built"), window.into())
}

/// Runs `act` on a freshly drawn frame.
fn on(cx: &mut TestAppContext, window: AnyWindowHandle, act: impl FnOnce(&mut Window, &mut App)) {
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        act(window, cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

fn ids(cx: &mut TestAppContext, view: &Entity<Workbench>) -> Vec<usize> {
    view.read_with(cx, |view, _| view.jobs.iter().map(|job| job.id).collect())
}

#[gpui_fluent_ui::test]
fn undo_after_a_change_of_view_only_restores_the_job(cx: &mut TestAppContext) {
    let (view, window) = open(cx);

    on(cx, window, |window, cx| window.click("delete", cx));
    assert_eq!(ids(cx, &view), [2, 3, 4]);

    on(cx, window, |window, cx| window.click("ready", cx));
    // The toast slides in before its link can be pressed.
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(1));
    on(cx, window, |window, cx| window.click("dismiss", cx));

    assert_eq!(ids(cx, &view), [1, 2, 3, 4]);
    view.read_with(cx, |view, _| {
        assert_eq!(view.place, "ready");
        assert_eq!(view.open_job, Some(4));
    });
}

#[gpui_fluent_ui::test]
fn unsaved_edits_are_kept_when_the_user_navigates(cx: &mut TestAppContext) {
    let (view, window) = open(cx);
    on(cx, window, |window, cx| {
        view.update(cx, |view, cx| {
            view.customer
                .update(cx, |input, cx| input.set_value("Sam Lee", window, cx));
        });
    });

    on(cx, window, |window, cx| window.click("waiting", cx));
    on(cx, window, |window, cx| window.click("2", cx));
    on(cx, window, |window, cx| window.click("delete", cx));

    view.read_with(cx, |view, cx| {
        assert_eq!(view.place, "working");
        assert_eq!(view.open_job, Some(1));
        assert_eq!(view.tab, "edit");
        assert_eq!(view.customer.read(cx).value(), "Sam Lee");
    });
    assert_eq!(ids(cx, &view), [1, 2, 3, 4]);

    on(cx, window, |window, cx| window.click("save", cx));
    on(cx, window, |window, cx| window.click("waiting", cx));
    view.read_with(cx, |view, _| {
        assert_eq!(view.jobs[0].customer, "Sam Lee");
        assert_eq!(view.open_job, Some(3));
    });
}

#[gpui_fluent_ui::test]
fn the_keyboard_scrolls_long_details(cx: &mut TestAppContext) {
    let (view, window) = open_at(cx, 640., 480.);
    view.update(cx, |view, cx| {
        view.jobs[0].work = "Another line of work\n".repeat(60).into();
        cx.notify();
    });
    let focused = |cx: &mut TestAppContext| {
        let mut focused = false;
        on(cx, window, |window, _| {
            focused = window.find("scroll-area-viewport").focused() == Some(true);
        });
        focused
    };
    let position = |cx: &mut TestAppContext| {
        view.read_with(cx, |view, _| {
            (view.scroll.offset().y, view.scroll.max_offset().y)
        })
    };

    let mut presses = 0;
    while !focused(cx) {
        assert!(presses < 30, "Tab never reached the details");
        on(cx, window, |window, cx| window.press("tab", cx));
        presses += 1;
    }

    on(cx, window, |window, cx| window.press("end", cx));
    let (offset, furthest) = position(cx);
    assert!(furthest > px(0.), "the details should not fit");
    assert_eq!(offset, -furthest);
    on(cx, window, |window, _| {
        let region = window.find("scroll-area-viewport").bounds();
        let ticket = window.find("Ticket").bounds();
        assert!(ticket.top() >= region.top() && ticket.bottom() <= region.bottom());
    });

    on(cx, window, |window, cx| window.press("home", cx));
    assert_eq!(position(cx).0, px(0.));

    on(cx, window, |window, cx| window.press("tab", cx));
    assert!(!focused(cx), "Tab should leave the details");
}

#[gpui_fluent_ui::test]
fn focus_stays_somewhere_after_the_last_job_is_deleted(cx: &mut TestAppContext) {
    let (view, window) = open(cx);
    // Only one job is waiting, so deleting it leaves no list.
    on(cx, window, |window, cx| window.click("waiting", cx));
    on(cx, window, |window, cx| window.click("delete", cx));
    view.read_with(cx, |view, _| assert!(view.rows.is_empty()));

    on(cx, window, |window, _| {
        assert_eq!(window.find("delete").focused(), Some(true));
        let heading = window.within("no-jobs").find("heading");
        assert_eq!(heading.role(), Some(Role::Heading));
        assert_eq!(heading.label(), Some("Nothing here"));
    });
    on(cx, window, |window, cx| window.press("tab", cx));
    on(cx, window, |window, cx| {
        assert!(window.focused(cx).is_some());
        assert_ne!(window.find("delete").focused(), Some(true));
    });
}

#[gpui_fluent_ui::test]
fn the_keyboard_stays_on_the_job_that_is_still_open(cx: &mut TestAppContext) {
    let (view, window) = open(cx);
    on(cx, window, |window, cx| {
        view.update(cx, |view, cx| {
            view.customer
                .update(cx, |input, cx| input.set_value("Sam Lee", window, cx));
        });
    });
    // A click on the other job is refused while there are unsaved edits.
    on(cx, window, |window, cx| window.click("2", cx));
    on(cx, window, |window, cx| window.click("save", cx));

    let cursor = view.read_with(cx, |view, cx| {
        assert_eq!(view.open_job, Some(1));
        view.list.read(cx).cursor()
    });
    assert_eq!(cursor, 0);
}
