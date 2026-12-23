//! UI integration tests for [`fluent_components::MessageBar`].

mod common;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use common::{
    SMALL_WINDOW, activate, announced_during, announcements, assert_announcement, bounds_of, mount,
    nodes_with, on, painted_boxes,
};
use fluent_components::messagebar::part;
use fluent_components::{
    Button, Dialog, DialogHandle, Link, MessageBar, MessageBarGroup, MessageBarGroupAnimation,
    MessageBarGroupState, MessageBarIntent, MessageBarLayout, Sizable as _, link,
};
use gpui_kit::base::LayoutDirection;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Context, Entity, IntoElement, ParentElement as _,
    Pixels, Render, Role, StyleRefinement, Styled as _, TestAppContext, VisualTestContext, Window,
    div, px,
};

const BAR: &str = "bar";
const ACTION: &str = "review";
const LINK: &str = "details";

/// A bar the width of `width`, with a title, a link, an action and a
/// dismiss button, each of which logs its activation.
fn mount_bar(
    cx: &mut TestAppContext,
    width: Rc<Cell<Pixels>>,
    layout: MessageBarLayout,
    configure: impl Fn(MessageBar) -> MessageBar + 'static,
) -> (AnyWindowHandle, Rc<RefCell<Vec<&'static str>>>) {
    let log = Rc::new(RefCell::new(Vec::new()));
    let window = mount(cx, SMALL_WINDOW, {
        let log = log.clone();
        move |_, _| {
            let (dismissed, reviewed, linked) = (log.clone(), log.clone(), log.clone());
            vec![
                configure(
                    MessageBar::new(BAR, "Review the latest changes.")
                        .title("Sync update")
                        .with_layout(layout)
                        .link(
                            Link::new(LINK, "Details")
                                .on_click(move |_, _, _| linked.borrow_mut().push("link")),
                        )
                        .action(
                            Button::new(ACTION)
                                .label("Review")
                                .small()
                                .on_click(move |_, _, _| reviewed.borrow_mut().push("action")),
                        )
                        .on_dismiss(move |_, _, _| dismissed.borrow_mut().push("dismiss")),
                )
                .w(width.get())
                .into_any_element(),
            ]
        }
    });
    settle(cx, window);
    (window, log)
}

/// Draws until a bar that changed its layout has drawn the change.
fn settle(cx: &mut TestAppContext, window: AnyWindowHandle) {
    for _ in 0..2 {
        on(cx, window, |window, cx| window.render_frame(cx));
        cx.run_until_parked();
    }
    on(cx, window, |window, cx| window.render_frame(cx));
}

fn wide() -> Rc<Cell<Pixels>> {
    Rc::new(Cell::new(px(620.)))
}

/// Whether the actions are a row of their own under the body.
fn actions_under_body(cx: &mut TestAppContext, window: AnyWindowHandle) -> bool {
    on(cx, window, |window, _| {
        let body = bounds_of(window, part::BODY);
        let actions = bounds_of(window, part::ACTIONS);
        actions.top() >= body.bottom()
    })
}

#[gpui_kit::test]
fn the_dismiss_button_runs_its_handler(cx: &mut TestAppContext) {
    let (window, log) = mount_bar(cx, wide(), MessageBarLayout::Singleline, |bar| bar);

    on(cx, window, |window, cx| window.click(part::DISMISS, cx));

    assert_eq!(*log.borrow(), ["dismiss"]);
}

#[gpui_kit::test]
fn a_disabled_dismiss_button_does_nothing(cx: &mut TestAppContext) {
    let (window, log) = mount_bar(cx, wide(), MessageBarLayout::Singleline, |bar| {
        bar.dismiss_disabled(true)
    });

    on(cx, window, |window, cx| window.click(part::DISMISS, cx));

    assert!(log.borrow().is_empty());
    let disabled = on(cx, window, |window, _| {
        window.find(part::DISMISS).disabled()
    });
    assert_eq!(disabled, Some(true));
}

#[gpui_kit::test]
fn the_link_and_the_action_are_activated_by_the_pointer(cx: &mut TestAppContext) {
    let (window, log) = mount_bar(cx, wide(), MessageBarLayout::Singleline, |bar| bar);

    on(cx, window, |window, cx| window.click(part::LINK, cx));
    on(cx, window, |window, cx| window.click(ACTION, cx));

    assert_eq!(*log.borrow(), ["link", "action"]);
}

#[gpui_kit::test]
fn tab_reaches_the_link_then_the_action_then_the_dismiss_button(cx: &mut TestAppContext) {
    let (window, log) = mount_bar(cx, wide(), MessageBarLayout::Singleline, |bar| bar);

    for _ in 0..3 {
        on(cx, window, |window, cx| window.press("tab", cx));
        on(cx, window, |window, cx| window.press("enter", cx));
    }

    assert_eq!(*log.borrow(), ["link", "action", "dismiss"]);
}

#[gpui_kit::test]
fn the_dismiss_button_is_named(cx: &mut TestAppContext) {
    cx.update(|cx| fluent_components::TextOverrides::new(|_| Some("Cerrar".into())).install(cx));
    let (window, _) = mount_bar(cx, wide(), MessageBarLayout::Singleline, |bar| {
        bar.dismiss_label("Close the message")
    });

    let label = on(cx, window, |window, _| {
        window.find(part::DISMISS).label().map(str::to_owned)
    });
    assert_eq!(label.as_deref(), Some("Close the message"));
}

#[gpui_kit::test]
fn the_bar_is_named_by_its_title_and_described_by_its_body(cx: &mut TestAppContext) {
    let (window, _) = mount_bar(cx, wide(), MessageBarLayout::Singleline, |bar| bar);

    let (label, description) = on(cx, window, |window, _| {
        let bar = window.find(BAR);
        (
            bar.label().map(str::to_owned),
            bar.description().map(str::to_owned),
        )
    });
    assert_eq!(label.as_deref(), Some("Sync update"));
    assert_eq!(description.as_deref(), Some("Review the latest changes."));
}

#[gpui_kit::test]
fn a_bar_is_a_group_whatever_its_intent(cx: &mut TestAppContext) {
    for intent in [
        MessageBarIntent::Info,
        MessageBarIntent::Success,
        MessageBarIntent::Warning,
        MessageBarIntent::Error,
    ] {
        let (window, _) = mount_bar(cx, wide(), MessageBarLayout::Singleline, move |bar| {
            bar.with_intent(intent)
        });
        let found = on(cx, window, |window, _| window.find(BAR).role());
        assert_eq!(found, Some(Role::Group), "{intent:?}");
    }
}

/// A view of its own that shows one bar, or none.
struct Report {
    body: Option<&'static str>,
    renders: usize,
}

impl Report {
    fn new() -> Self {
        Self {
            body: Some("The disk is full."),
            renders: 0,
        }
    }
}

impl Render for Report {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.renders += 1;
        div().children(self.body.map(|body| {
            MessageBar::new(BAR, body)
                .title("Not saved")
                .with_intent(MessageBarIntent::Error)
                .link(Link::new(LINK, "Details"))
                .action(Button::new(ACTION).label("Try again"))
                .on_dismiss(|_, _, _| {})
        }))
    }
}

fn change(cx: &mut TestAppContext, report: &Entity<Report>, f: impl FnOnce(&mut Report)) {
    report.update(cx, |report, cx| {
        f(report);
        cx.notify();
    });
}

#[gpui_kit::test]
fn a_bar_is_announced_with_its_title_and_its_body(cx: &mut TestAppContext) {
    for (intent, role) in [
        (MessageBarIntent::Info, "Status"),
        (MessageBarIntent::Success, "Alert"),
        (MessageBarIntent::Warning, "Alert"),
        (MessageBarIntent::Error, "Alert"),
    ] {
        for layout in [
            MessageBarLayout::Singleline,
            MessageBarLayout::Multiline,
            MessageBarLayout::Auto,
        ] {
            let (window, _) = mount_bar(cx, wide(), layout, move |bar| bar.with_intent(intent));
            let before = on(cx, window, |window, _| bounds_of(window, BAR));
            let found = announcements(cx, window);
            // Not its link or its buttons, which a live bar would announce.
            assert_eq!(found.len(), 1, "{intent:?}: {found:?}");
            assert_announcement(&found[0], role, "Sync update Review the latest changes.");
            // It takes no room, and the bar is what it was.
            assert_eq!(
                on(cx, window, |window, _| bounds_of(window, BAR)),
                before,
                "{intent:?}"
            );
        }
    }
}

#[gpui_kit::test]
fn a_bar_says_its_body_once(cx: &mut TestAppContext) {
    type Build = fn() -> MessageBar;
    let bars: [(Build, &str); 4] = [
        (|| MessageBar::new(BAR, "Offline."), "Offline."),
        (
            || MessageBar::new(BAR, "Offline.").accessibility_label("Network"),
            "Network Offline.",
        ),
        (
            || {
                MessageBar::new(BAR, "Offline.")
                    .title("Sync")
                    .accessibility_label("Network")
            },
            "Network Offline.",
        ),
        (
            || MessageBar::new(BAR, "Offline.").accessibility_label("Network: Offline."),
            "Network: Offline.",
        ),
    ];
    for (bar, text) in bars {
        let window = mount(cx, SMALL_WINDOW, move |_, _| vec![bar().into_any_element()]);
        let found = announcements(cx, window);
        assert_eq!(found.len(), 1);
        assert_announcement(&found[0], "Status", text);
    }
}

#[gpui_kit::test]
fn a_bar_is_announced_when_it_appears_and_when_its_text_changes(cx: &mut TestAppContext) {
    let report = cx.new(|_| Report::new());
    change(cx, &report, |report| report.body = None);
    let window = mount(cx, SMALL_WINDOW, {
        let report = report.clone();
        move |_, _| vec![report.clone().into_any_element()]
    });
    assert!(announcements(cx, window).is_empty());

    change(cx, &report, |report| {
        report.body = Some("The disk is full.")
    });
    let first = announcements(cx, window);
    assert_eq!(first.len(), 1);
    assert_announcement(&first[0], "Alert", "Not saved The disk is full.");

    // Drawn again without a change, the node is the same one and says the
    // same, which no platform announces.
    change(cx, &report, |_| {});
    assert_eq!(announcements(cx, window), first);

    change(cx, &report, |report| {
        report.body = Some("The disk is gone.")
    });
    let changed = announcements(cx, window);
    assert_eq!(changed.len(), 1);
    assert_eq!(changed[0].0, first[0].0);
    assert_announcement(&changed[0], "Alert", "Not saved The disk is gone.");

    change(cx, &report, |report| report.body = None);
    assert!(announcements(cx, window).is_empty());
}

/// How long an announcement is in the tree.
const ANNOUNCED_FOR: Duration = Duration::from_secs(1);

const TEXT: &str = "Not saved The disk is full.";

/// A window with `report` in it, in a cached view if `is_cached`, and how
/// often the window was drawn.
fn mount_report(
    cx: &mut TestAppContext,
    report: &Entity<Report>,
    is_cached: bool,
) -> (AnyWindowHandle, Rc<Cell<usize>>) {
    let frames = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let (report, frames) = (report.clone(), frames.clone());
        move |_, _| {
            frames.set(frames.get() + 1);
            let report = report.clone();
            vec![if is_cached {
                report
                    .cached(StyleRefinement::default().size_full())
                    .into_any_element()
            } else {
                report.into_any_element()
            }]
        }
    });
    (window, frames)
}

#[gpui_kit::test]
fn a_bar_is_announced_once_and_then_read_once(cx: &mut TestAppContext) {
    for (is_cached, reduce_motion) in [(false, false), (true, false), (false, true)] {
        let case = format!("cached: {is_cached}, reduced motion: {reduce_motion}");
        cx.update(|cx| cx.set_reduce_motion(reduce_motion));
        let report = cx.new(|_| Report::new());
        let (window, frames) = mount_report(cx, &report, is_cached);

        let mut nodes = Vec::new();
        let most = ANNOUNCED_FOR - Duration::from_millis(10);
        assert_eq!(announced_during(cx, window, &mut nodes, most), [TEXT]);
        assert_eq!(nodes.len(), 1, "{case}");

        // Its going says nothing, and leaves the bar with its title and body.
        let rest = Duration::from_millis(20);
        assert_eq!(
            announced_during(cx, window, &mut nodes, rest),
            [""; 0],
            "{case}"
        );
        assert!(nodes.is_empty(), "{case}");
        assert_eq!(nodes_with(cx, window, "The disk is full."), 1, "{case}");
        on(cx, window, |window, _| {
            let bar = window.find(BAR);
            assert_eq!(bar.role(), Some(Role::Group));
            assert_eq!(bar.label(), Some("Not saved"));
            assert_eq!(bar.description(), Some("The disk is full."));
        });

        // The window is idle from then on.
        let before = (
            frames.get(),
            report.read_with(cx, |report, _| report.renders),
        );
        cx.executor().advance_clock(Duration::from_secs(60));
        cx.run_until_parked();
        let after = (
            frames.get(),
            report.read_with(cx, |report, _| report.renders),
        );
        assert_eq!(after, before, "{case}");

        // Drawing it again says nothing either.
        change(cx, &report, |_| {});
        assert_eq!(
            announced_during(cx, window, &mut nodes, ANNOUNCED_FOR),
            [""; 0],
            "{case}"
        );
    }
}

#[gpui_kit::test]
fn a_bar_without_fluents_root_is_announced_once_and_then_read_once(cx: &mut TestAppContext) {
    cx.update(fluent_components::init);
    let window = cx.open_window(SMALL_WINDOW, |_, _| Report::new());
    let report = window.root(cx).unwrap();
    let window = window.into();
    let mut nodes = Vec::new();
    let long = ANNOUNCED_FOR * 2;
    assert_eq!(announced_during(cx, window, &mut nodes, long), [TEXT]);
    assert!(nodes.is_empty());
    assert_eq!(nodes_with(cx, window, "The disk is full."), 1);
    change(cx, &report, |report| {
        report.body = Some("The disk is gone.")
    });
    assert_eq!(
        announced_during(cx, window, &mut nodes, long),
        ["Not saved The disk is gone."]
    );
    assert!(nodes.is_empty());
}

#[gpui_kit::test]
fn a_text_that_changes_as_its_announcement_goes_is_announced_once(cx: &mut TestAppContext) {
    let moment = Duration::from_millis(10);
    for is_cached in [false, true] {
        for passed in [
            ANNOUNCED_FOR - moment,
            ANNOUNCED_FOR,
            ANNOUNCED_FOR + moment,
        ] {
            let case = format!("cached: {is_cached}, after {passed:?}");
            let report = cx.new(|_| Report::new());
            let (window, _) = mount_report(cx, &report, is_cached);
            let mut nodes = Vec::new();
            assert_eq!(announced_during(cx, window, &mut nodes, passed), [TEXT]);

            change(cx, &report, |report| {
                report.body = Some("The disk is gone.")
            });
            // In the tree as long as the first one was.
            assert_eq!(
                announced_during(cx, window, &mut nodes, ANNOUNCED_FOR - moment),
                ["Not saved The disk is gone."],
                "{case}"
            );
            assert_eq!(nodes.len(), 1, "{case}");
            assert_eq!(
                announced_during(cx, window, &mut nodes, ANNOUNCED_FOR),
                [""; 0],
                "{case}"
            );
            assert!(nodes.is_empty(), "{case}");
            assert_eq!(nodes_with(cx, window, "The disk is gone."), 1, "{case}");
        }
    }
}

#[gpui_kit::test]
fn a_window_closes_while_its_bar_is_announced(cx: &mut TestAppContext) {
    let report = cx.new(|_| Report::new());
    let (window, _) = mount_report(cx, &report, false);
    assert_eq!(announcements(cx, window).len(), 1);
    on(cx, window, |window, _| window.remove_window());
    cx.run_until_parked();
    cx.executor().advance_clock(ANNOUNCED_FOR);
    cx.run_until_parked();
    assert_eq!(cx.windows().len(), 0);
}

#[gpui_kit::test]
fn a_bar_in_a_cached_view_is_not_announced_again(cx: &mut TestAppContext) {
    let report = cx.new(|_| Report::new());
    let window = mount(cx, SMALL_WINDOW, {
        let report = report.clone();
        move |_, _| {
            vec![
                report
                    .clone()
                    .cached(StyleRefinement::default().size_full())
                    .into_any_element(),
            ]
        }
    });
    let first = announcements(cx, window);
    assert_eq!(first.len(), 1);
    let renders = report.read_with(cx, |report, _| report.renders);
    // A frame that reuses the view keeps the node, so that the next one that
    // draws the view does not bring it back as new.
    assert_eq!(announcements(cx, window), first);
    assert_eq!(report.read_with(cx, |report, _| report.renders), renders);
    change(cx, &report, |_| {});
    assert_eq!(announcements(cx, window), first);
    assert!(report.read_with(cx, |report, _| report.renders) > renders);
}

#[gpui_kit::test]
fn a_bar_is_not_announced_again_after_a_dialog_or_another_window(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(false);
    let report = cx.new(|_| Report::new());
    let window = mount(cx, SMALL_WINDOW, {
        let (report, dialog) = (report.clone(), dialog.clone());
        move |_, _| {
            vec![
                report.clone().into_any_element(),
                Dialog::new("confirm", &dialog)
                    .title("Save?")
                    .into_any_element(),
            ]
        }
    });
    activate(cx, window);
    let first = announcements(cx, window);
    assert_eq!(first.len(), 1);

    on(cx, window, |window, cx| dialog.open(window, cx));
    assert_eq!(announcements(cx, window), first);
    on(cx, window, |window, cx| dialog.close(window, cx));
    cx.run_until_parked();
    assert_eq!(announcements(cx, window), first);

    VisualTestContext::from_window(window, cx).deactivate_window();
    assert_eq!(announcements(cx, window), first);
    activate(cx, window);
    assert_eq!(announcements(cx, window), first);
}

#[gpui_kit::test]
fn two_bars_are_announced_apart(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            MessageBar::new("first", "Offline.").into_any_element(),
            MessageBar::new("second", "Paused.")
                .with_intent(MessageBarIntent::Warning)
                .into_any_element(),
        ]
    });
    let found = announcements(cx, window);
    assert_eq!(found.len(), 2);
    assert_announcement(&found[0], "Status", "Offline.");
    assert_announcement(&found[1], "Alert", "Paused.");
    assert_ne!(found[0].0, found[1].0);
}

#[gpui_kit::test]
fn a_bar_is_announced_without_fluents_root(cx: &mut TestAppContext) {
    cx.update(fluent_components::init);
    let window = cx.open_window(SMALL_WINDOW, |_, _| Report::new());
    let report = window.root(cx).unwrap();
    let window = window.into();
    let first = announcements(cx, window);
    assert_eq!(first.len(), 1);
    assert_announcement(&first[0], "Alert", "Not saved The disk is full.");
    change(cx, &report, |_| {});
    assert_eq!(announcements(cx, window), first);
}

#[gpui_kit::test]
fn a_multiline_bar_puts_its_actions_under_its_body(cx: &mut TestAppContext) {
    let (window, _) = mount_bar(cx, wide(), MessageBarLayout::Multiline, |bar| bar);
    assert!(actions_under_body(cx, window));

    let (window, _) = mount_bar(cx, wide(), MessageBarLayout::Singleline, |bar| bar);
    assert!(!actions_under_body(cx, window));
}

#[gpui_kit::test]
fn an_auto_bar_wraps_when_its_line_overflows_and_unwraps_when_it_fits_again(
    cx: &mut TestAppContext,
) {
    let width = wide();
    let (window, _) = mount_bar(cx, width.clone(), MessageBarLayout::Auto, |bar| bar);
    assert!(!actions_under_body(cx, window), "620px holds the line");

    width.set(px(290.));
    settle(cx, window);
    assert!(actions_under_body(cx, window), "290px does not");
    let two_lines = on(cx, window, |window, _| {
        bounds_of(window, part::BODY).size.height
    });
    assert_eq!(two_lines, px(40.), "the body wraps onto a second line");

    // Wider, but narrower than the line needed: still wrapped.
    width.set(px(500.));
    settle(cx, window);
    assert!(
        actions_under_body(cx, window),
        "500px is narrower than the line"
    );

    width.set(px(620.));
    settle(cx, window);
    assert!(
        !actions_under_body(cx, window),
        "620px holds the line again"
    );
}

#[gpui_kit::test]
fn the_link_is_laid_over_its_words_where_they_wrap(cx: &mut TestAppContext) {
    let width = Rc::new(Cell::new(px(290.)));
    let (window, _) = mount_bar(cx, width, MessageBarLayout::Multiline, |bar| bar);

    let (body, link) = on(cx, window, |window, _| {
        (bounds_of(window, part::BODY), bounds_of(window, part::LINK))
    });
    // The words wrap after "latest": the link is on the second line, after
    // "changes. ".
    assert_eq!(link.top(), body.top() + px(20.));
    assert!(link.left() > body.left());
}

// The paragraph keeps one run of words clear for the link, so the link is on
// one line where it is wider than the bar's text, too.
#[gpui_kit::test]
fn the_link_is_on_one_line_where_it_is_wider_than_the_text(cx: &mut TestAppContext) {
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        cx.update(|cx| direction.set_global(cx));
        let window = mount(cx, SMALL_WINDOW, |_, _| {
            vec![
                MessageBar::new("bar", "Saved.")
                    .with_layout(MessageBarLayout::Multiline)
                    .link(Link::new(LINK, "Read what changed in this version"))
                    .w(px(160.))
                    .into_any_element(),
            ]
        });
        on(cx, window, |window, _| {
            let link = window.within(LINK);
            assert!(link.try_find(link::part::UNDERLINE).is_some());
            assert!(link.try_find((link::part::UNDERLINE, 1usize)).is_none());
            assert_eq!(bounds_of(window, part::LINK).size.height, px(20.));
        });
    }
}

// The group.

/// More than a grouped bar's arrival or leaving: Fluent's `durationGentle`
/// is 250ms.
const GENTLE: Duration = Duration::from_millis(250);

/// A bar of the group, built under `key` and observed as `key`, with a
/// dismiss button that takes it out of `group`.
fn grouped(
    group: &Entity<MessageBarGroupState>,
    key: &'static str,
) -> impl Fn(&mut Window, &mut App) -> MessageBar + 'static {
    let group = group.downgrade();
    move |_, _| {
        let group = group.clone();
        MessageBar::new(key, "Review the latest changes.")
            .title("Sync update")
            .on_dismiss(move |_, _, cx| {
                group.update(cx, |group, cx| group.dismiss(key, cx)).ok();
            })
    }
}

/// A window holding a 400px group, motion on unless `reduce_motion`.
fn mount_group(
    cx: &mut TestAppContext,
    reduce_motion: bool,
    state: impl FnOnce(&mut Context<MessageBarGroupState>) -> MessageBarGroupState,
) -> (AnyWindowHandle, Entity<MessageBarGroupState>) {
    let state = cx.new(state);
    cx.update(|cx| cx.set_reduce_motion(reduce_motion));
    let window = mount(cx, SMALL_WINDOW, {
        let state = state.clone();
        move |_, _| vec![MessageBarGroup::new(&state).w(px(400.)).into_any_element()]
    });
    draw(cx, window);
    (window, state)
}

fn draw(cx: &mut TestAppContext, window: AnyWindowHandle) {
    cx.run_until_parked();
    on(cx, window, |window, cx| window.render_frame(cx));
}

/// Moves the clock on by `duration`, a step at a time, and draws.
fn pass(cx: &mut TestAppContext, window: AnyWindowHandle, duration: Duration) {
    let step = Duration::from_millis(10);
    let mut left = duration;
    while !left.is_zero() {
        let now = step.min(left);
        cx.executor().advance_clock(now);
        cx.run_until_parked();
        on(cx, window, |window, cx| window.render_frame(cx));
        left -= now;
    }
}

/// The keys the group holds, leaving bars aside.
fn keys(cx: &mut TestAppContext, group: &Entity<MessageBarGroupState>) -> Vec<String> {
    group.read_with(cx, |group, _| {
        group.keys().iter().map(ToString::to_string).collect()
    })
}

/// Whether the last frame drew the bar observed as `key`.
fn drawn(window: &Window, key: &'static str) -> bool {
    window.try_find(key).is_some()
}

/// The opacity the bar observed as `key` was painted at: its fill's alpha
/// against the opaque fill a bar at rest has.
fn painted_opacity(window: &Window, key: &'static str) -> f32 {
    let bar = bounds_of(window, key);
    painted_boxes(window)
        .into_iter()
        .find(|painted| painted.bounds == bar)
        .and_then(|painted| painted.background.as_solid())
        .map_or(0., |fill| fill.a)
}

#[gpui_kit::test]
fn a_group_stacks_its_bars_the_width_of_the_group(cx: &mut TestAppContext) {
    let (window, _) = mount_group(cx, false, |cx| {
        let group = cx.entity();
        MessageBarGroupState::new(cx)
            .with_bar("first", grouped(&group, "first"))
            .with_bar("second", grouped(&group, "second"))
    });

    on(cx, window, |window, _| {
        let first = bounds_of(window, "first");
        let second = bounds_of(window, "second");
        assert_eq!(first.size.width, px(400.));
        assert_eq!(second.size.width, px(400.));
        // One under the next, with nothing between them.
        assert_eq!(second.origin.y, first.bottom());
        assert_eq!(second.origin.x, first.origin.x);
        // Each is a bar of its own to a screen reader.
        assert_eq!(window.find("first").role(), Some(Role::Group));
        assert_eq!(window.find("second").role(), Some(Role::Group));
    });
}

#[gpui_kit::test]
fn a_dismissed_bar_fades_out_then_leaves_its_place(cx: &mut TestAppContext) {
    let (window, group) = mount_group(cx, false, |cx| {
        let group = cx.entity();
        MessageBarGroupState::new(cx)
            .with_bar("first", grouped(&group, "first"))
            .with_bar("second", grouped(&group, "second"))
    });
    let (first, second_at) = on(cx, window, |window, _| {
        (
            bounds_of(window, "first"),
            bounds_of(window, "second").origin,
        )
    });
    on(cx, window, |window, _| {
        assert_eq!(painted_opacity(window, "first"), 1.);
    });

    on(cx, window, |window, cx| {
        window.within("first").click(part::DISMISS, cx);
    });
    draw(cx, window);
    // It is out of the group at once, and still drawn while it fades.
    assert_eq!(keys(cx, &group), ["second"]);
    pass(cx, window, Duration::from_millis(125));
    on(cx, window, |window, _| {
        assert!(drawn(window, "first"));
        assert_eq!(painted_opacity(window, "first"), 0.5);
        // The bar under it keeps its place until it has gone.
        assert_eq!(bounds_of(window, "second").origin, second_at);
    });

    pass(cx, window, Duration::from_millis(125));
    on(cx, window, |window, _| {
        assert!(!drawn(window, "first"));
        assert_eq!(bounds_of(window, "second").origin, first.origin);
    });
}

#[gpui_kit::test]
fn a_new_bar_is_simply_there_unless_the_group_animates_both_ways(cx: &mut TestAppContext) {
    let (window, group) = mount_group(cx, false, MessageBarGroupState::new);
    group.update(cx, |state, cx| {
        state.push("first", grouped(&group, "first"), cx)
    });
    draw(cx, window);
    draw(cx, window);
    on(cx, window, |window, _| {
        assert_eq!(painted_opacity(window, "first"), 1.);
    });
}

#[gpui_kit::test]
fn a_new_bar_fades_and_slides_in_when_the_group_animates_both_ways(cx: &mut TestAppContext) {
    let (window, group) = mount_group(cx, false, |cx| {
        let group = cx.entity();
        MessageBarGroupState::new(cx)
            .with_animation(MessageBarGroupAnimation::Both)
            .with_bar("first", grouped(&group, "first"))
    });
    let first = on(cx, window, |window, _| bounds_of(window, "first"));
    let place = first.bottom();

    group.update(cx, |state, cx| {
        state.push("second", grouped(&group, "second"), cx)
    });
    draw(cx, window);
    pass(cx, window, Duration::from_millis(125));
    on(cx, window, |window, _| {
        // Halfway: half as opaque, and half its height above its place,
        // over the bar before it.
        assert_eq!(painted_opacity(window, "second"), 0.5);
        let second = bounds_of(window, "second");
        assert_eq!(second.origin.y, place - second.size.height / 2.);
    });

    pass(cx, window, GENTLE);
    on(cx, window, |window, _| {
        assert_eq!(painted_opacity(window, "second"), 1.);
        assert_eq!(bounds_of(window, "second").origin.y, place);
    });
}

#[gpui_kit::test]
fn under_reduced_motion_bars_come_and_go_at_once(cx: &mut TestAppContext) {
    let (window, group) = mount_group(cx, true, |cx| {
        MessageBarGroupState::new(cx).with_animation(MessageBarGroupAnimation::Both)
    });
    group.update(cx, |state, cx| {
        state.push("first", grouped(&group, "first"), cx)
    });
    draw(cx, window);
    on(cx, window, |window, _| {
        assert_eq!(painted_opacity(window, "first"), 1.);
    });
    group.update(cx, |state, cx| state.dismiss("first", cx));
    draw(cx, window);
    on(cx, window, |window, _| assert!(!drawn(window, "first")));
    assert!(group.read_with(cx, |group, _| group.is_empty()));
}

#[gpui_kit::test]
fn a_bar_pushed_again_under_its_key_stays_where_it_is(cx: &mut TestAppContext) {
    let (window, group) = mount_group(cx, false, |cx| {
        let group = cx.entity();
        MessageBarGroupState::new(cx)
            .with_bar("first", grouped(&group, "first"))
            .with_bar("second", grouped(&group, "second"))
    });
    group.update(cx, |state, cx| {
        state.push("first", grouped(&group, "first"), cx)
    });
    draw(cx, window);
    assert_eq!(keys(cx, &group), ["first", "second"]);

    // Pushed while it fades out, it comes back at the end.
    group.update(cx, |state, cx| state.dismiss("first", cx));
    group.update(cx, |state, cx| {
        state.push("first", grouped(&group, "first"), cx)
    });
    draw(cx, window);
    assert_eq!(keys(cx, &group), ["second", "first"]);
    on(cx, window, |window, _| {
        assert_eq!(painted_opacity(window, "first"), 1.);
    });
}

#[gpui_kit::test]
fn dismissing_every_bar_empties_the_group(cx: &mut TestAppContext) {
    let (window, group) = mount_group(cx, false, |cx| {
        let group = cx.entity();
        MessageBarGroupState::new(cx)
            .with_bar("first", grouped(&group, "first"))
            .with_bar("second", grouped(&group, "second"))
    });
    group.update(cx, |state, cx| state.dismiss_all(cx));
    draw(cx, window);
    assert!(group.read_with(cx, |group, _| group.is_empty()));
    pass(cx, window, GENTLE + Duration::from_millis(20));
    on(cx, window, |window, _| {
        assert!(!drawn(window, "first"));
        assert!(!drawn(window, "second"));
    });
}

#[gpui_kit::test]
fn rtl_mirrors_message_bar_singleline_and_multiline_layout(cx: &mut TestAppContext) {
    let measure = |cx: &mut TestAppContext, dir: gpui_kit::base::LayoutDirection| {
        cx.update(|cx| gpui_kit::base::LayoutDirection::set_global(dir, cx));
        let single_win = mount(cx, SMALL_WINDOW, |_, _| {
            vec![
                MessageBar::new("single", "Saved changes.")
                    .with_layout(MessageBarLayout::Singleline)
                    .title("Notice")
                    .action(Button::new("undo").label("Undo"))
                    .on_dismiss(|_, _, _| {})
                    .w(px(520.))
                    .into_any_element(),
            ]
        });
        let single = on(cx, single_win, |window, _| {
            (
                bounds_of(window, part::ICON),
                bounds_of(window, part::BODY),
                bounds_of(window, part::ACTIONS),
                bounds_of(window, part::DISMISS),
            )
        });
        let multi_win = mount(cx, SMALL_WINDOW, |_, _| {
            vec![
                MessageBar::new("multi", "Saved changes across multiple files.")
                    .with_layout(MessageBarLayout::Multiline)
                    .title("Notice")
                    .action(Button::new("undo").label("Undo"))
                    .action(Button::new("retry").label("Retry"))
                    .on_dismiss(|_, _, _| {})
                    .w(px(360.))
                    .into_any_element(),
            ]
        });
        let multi = on(cx, multi_win, |window, _| {
            (
                bounds_of(window, "multi"),
                bounds_of(window, part::ICON),
                bounds_of(window, part::DISMISS),
                bounds_of(window, "undo"),
                bounds_of(window, "retry"),
            )
        });
        (single, multi)
    };

    let ((ltr_si, ltr_sb, ltr_sa, ltr_sd), (_ltr_m, ltr_mi, ltr_md, ltr_undo, ltr_retry)) =
        measure(cx, gpui_kit::base::LayoutDirection::Ltr);
    let ((rtl_si, rtl_sb, rtl_sa, rtl_sd), (rtl_m, rtl_mi, rtl_md, rtl_undo, rtl_retry)) =
        measure(cx, gpui_kit::base::LayoutDirection::Rtl);

    // Singleline: LTR is [icon, body, actions, dismiss]; RTL is [dismiss, actions, body, icon].
    assert!(ltr_si.right() <= ltr_sb.left());
    assert!(ltr_sb.right() <= ltr_sa.left());
    assert!(ltr_sa.right() <= ltr_sd.left());
    assert!(
        rtl_sd.right() <= rtl_sa.left()
            && rtl_sa.right() <= rtl_sb.left()
            && rtl_sb.right() <= rtl_si.left(),
        "singleline MessageBar should mirror to [dismiss, actions, body, icon] in RTL"
    );

    // Multiline: icon on right, dismiss on left, wrapped actions at the left (logical end)
    // with Undo to the right of Retry.
    assert!(ltr_mi.right() <= ltr_md.left());
    assert!(ltr_undo.right() <= ltr_retry.left());
    assert!(
        rtl_md.right() <= rtl_mi.left(),
        "multiline MessageBar should put icon on the right and dismiss on the left in RTL"
    );
    assert!(
        rtl_retry.right() <= rtl_undo.left(),
        "MessageBar actions should run right-to-left in RTL"
    );
    assert!(
        rtl_retry.left() - rtl_m.left() < rtl_m.right() - rtl_undo.right(),
        "multiline wrapped actions should align toward the left (logical end) in RTL"
    );
    cx.update(|cx| {
        gpui_kit::base::LayoutDirection::set_global(gpui_kit::base::LayoutDirection::Ltr, cx)
    });
}

#[gpui_kit::test]
fn rtl_auto_message_bar_wraps_when_overflowing_left_edge_and_unwraps_when_wide(
    cx: &mut TestAppContext,
) {
    cx.update(|cx| {
        gpui_kit::base::LayoutDirection::set_global(gpui_kit::base::LayoutDirection::Rtl, cx)
    });
    let width = wide();
    let (window, _) = mount_bar(cx, width.clone(), MessageBarLayout::Auto, |bar| bar);
    assert!(
        !actions_under_body(cx, window),
        "620px holds the RTL line on one row"
    );

    width.set(px(290.));
    settle(cx, window);
    assert!(
        actions_under_body(cx, window),
        "290px overflows the left edge in RTL and should wrap"
    );
    let two_lines = on(cx, window, |window, _| {
        bounds_of(window, part::BODY).size.height
    });
    assert_eq!(
        two_lines,
        px(40.),
        "the RTL Auto body should wrap onto a second line"
    );

    // Wider, but still narrower than the single-line width: stays wrapped.
    width.set(px(500.));
    settle(cx, window);
    assert!(
        actions_under_body(cx, window),
        "500px is still narrower than the RTL single line"
    );

    width.set(px(620.));
    settle(cx, window);
    assert!(
        !actions_under_body(cx, window),
        "620px holds the RTL line again and should unwrap"
    );
    cx.update(|cx| {
        gpui_kit::base::LayoutDirection::set_global(gpui_kit::base::LayoutDirection::Ltr, cx)
    });
}

#[gpui_kit::test]
fn default_dismiss_label_tracks_application_language(cx: &mut TestAppContext) {
    use fluent_components::{BuiltinText, TextOverrides};

    let (window, _) = mount_bar(cx, wide(), MessageBarLayout::Singleline, |bar| bar);
    on(cx, window, |window, cx| {
        TextOverrides::new(|key| match key {
            BuiltinText::Dismiss => Some("Cerrar".into()),
            _ => None,
        })
        .install(cx);
        window.render_frame(cx);
        assert_eq!(window.find(part::DISMISS).label(), Some("Cerrar"));
        TextOverrides::default().install(cx);
        window.render_frame(cx);
        assert_eq!(window.find(part::DISMISS).label(), Some("Dismiss"));
    });
}

#[gpui_kit::test]
fn a_bar_pushed_into_a_group_is_announced_and_the_others_are_not(cx: &mut TestAppContext) {
    let (window, group) = mount_group(cx, false, |cx| {
        MessageBarGroupState::new(cx).with_bar("first", |_, _| MessageBar::new("first", "Offline."))
    });
    let first = announcements(cx, window);
    assert_eq!(first.len(), 1);
    group.update(cx, |group, cx| {
        group.push(
            "second",
            |_, _| MessageBar::new("second", "Paused.").title("Sync"),
            cx,
        )
    });
    let both = announcements(cx, window);
    assert_eq!(both.len(), 2);
    assert_eq!(both[0], first[0]);
    assert_announcement(&both[1], "Status", "Sync Paused.");
    // Nor is either of them while the new one comes in.
    pass(cx, window, Duration::from_millis(500));
    assert_eq!(announcements(cx, window), both);
}

#[gpui_kit::test]
fn a_bar_pushed_while_the_same_key_fades_out_is_announced_again(cx: &mut TestAppContext) {
    let (window, group) = mount_group(cx, false, |cx| {
        MessageBarGroupState::new(cx)
            .with_bar("err", |_, _| MessageBar::new("err", "The disk is full."))
    });
    let first = announcements(cx, window);
    assert_eq!(first.len(), 1);
    assert_announcement(&first[0], "Status", "The disk is full.");

    // Updating the active bar in place with the same text keeps its node.
    group.update(cx, |group, cx| {
        group.push(
            "err",
            |_, _| MessageBar::new("err", "The disk is full."),
            cx,
        )
    });
    assert_eq!(announcements(cx, window), first);

    // Dismissing starts the fade-out; pushing the same key before the fade
    // ends creates a fresh node so screen readers announce the new bar.
    group.update(cx, |group, cx| group.dismiss("err", cx));
    let _fading = announcements(cx, window);
    group.update(cx, |group, cx| {
        group.push(
            "err",
            |_, _| MessageBar::new("err", "The disk is full."),
            cx,
        )
    });
    let again = announcements(cx, window);
    assert_eq!(again.len(), 1);
    assert_ne!(again[0].0, first[0].0);
    assert_announcement(&again[0], "Status", "The disk is full.");
}
