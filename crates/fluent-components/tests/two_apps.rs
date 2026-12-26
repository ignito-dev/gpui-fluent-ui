//! What one application keeps about its windows does not reach another one on
//! the same thread. The first window of every application has the same id, so
//! two tests in a row on one thread are such applications.

mod common;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use common::{SMALL_WINDOW, is_focused, mount, on};
use fluent_components::layout::{KeptInView, reveal_tab_focus};
use fluent_components::{
    Button, Checkbox, Dialog, Input, InputState, TITLE_BAR_HEIGHT, TITLE_BAR_TALL_HEIGHT, TitleBar,
};
use gpui_kit::base::{DialogHandle, Root, TestSupportExt as _};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Context, FocusHandle, InputEvent as _,
    InteractiveElement as _, IntoElement, KeyDownEvent, KeyUpEvent, Keystroke, OperatingSystem,
    ParentElement as _, PlatformInfo, Render, ScrollHandle, StatefulInteractiveElement as _,
    Styled as _, TestAppContext, Window, deferred, div, point, px, size,
};

/// Ends an application as `#[gpui_kit::test]` does: with its windows open.
fn end(cx: TestAppContext) {
    cx.run_until_parked();
    cx.update(|cx| cx.quit());
    cx.run_until_parked();
    drop(cx);
}

fn enter(is_held: bool, window: &mut Window, cx: &mut App) {
    let event = KeyDownEvent {
        keystroke: Keystroke::parse("enter").unwrap(),
        is_held,
        prefer_character_input: false,
    };
    window.dispatch_event(event.to_platform_input(), cx);
}

fn let_go_of_enter(window: &mut Window, cx: &mut App) {
    let keystroke = Keystroke::parse("enter").unwrap();
    window.dispatch_event(KeyUpEvent { keystroke }.to_platform_input(), cx);
}

/// Mounts an open dialog with a focused field and a default action, and counts
/// how often that ran.
fn mount_dialog(cx: &mut TestAppContext) -> (AnyWindowHandle, Rc<Cell<usize>>) {
    let dialog = DialogHandle::new(true);
    let ran: Rc<Cell<usize>> = Rc::default();
    let count = ran.clone();
    let window = mount(cx, SMALL_WINDOW, move |window, cx| {
        let name = window.use_keyed_state("name", cx, InputState::new);
        let count = count.clone();
        let ok = Button::new("ok")
            .label("OK")
            .on_click(move |_, _, _| count.set(count.get() + 1));
        vec![
            Dialog::new("dialog", &dialog)
                .title("Name")
                .child(Input::new(&name))
                .default_action(ok)
                .into_any_element(),
        ]
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    on(cx, window, |window, cx| {
        window.activate_window();
        for _ in 0..3 {
            window.render_frame(cx);
        }
    });
    (window, ran)
}

/// Mounts a focused box (`"page"`) that logs what it hears of Enter.
fn mount_listener(cx: &mut TestAppContext) -> (AnyWindowHandle, Rc<RefCell<Vec<&'static str>>>) {
    let log: Rc<RefCell<Vec<&'static str>>> = Rc::default();
    let focus = cx.update(|cx| cx.focus_handle());
    let window = mount(cx, SMALL_WINDOW, {
        let (log, focus) = (log.clone(), focus.clone());
        move |_, _| {
            let (down, up) = (log.clone(), log.clone());
            vec![
                div()
                    .id("page")
                    .test_support()
                    .track_focus(&focus)
                    .size(px(20.))
                    .on_key_down(move |_, _, _| down.borrow_mut().push("down"))
                    .on_key_up(move |_, _, _| up.borrow_mut().push("up"))
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| {
        window.activate_window();
        focus.focus(window, cx);
        window.render_frame(cx);
    });
    (window, log)
}

#[test]
fn enter_held_in_a_dialog_is_not_swallowed_in_the_next_application() {
    // Also while the first one still runs.
    for ends_first in [true, false] {
        let mut first = TestAppContext::single();
        let (window, ran) = mount_dialog(&mut first);
        on(&mut first, window, |window, cx| enter(false, window, cx));
        assert_eq!(ran.get(), 1);
        let first = if ends_first {
            end(first);
            None
        } else {
            Some(first)
        };

        let mut second = TestAppContext::single();
        let (window, log) = mount_listener(&mut second);
        on(&mut second, window, |window, cx| {
            enter(true, window, cx);
            let_go_of_enter(window, cx);
        });
        assert_eq!(*log.borrow(), ["down", "up"], "ends first: {ends_first}");
        end(second);

        // The first one still swallows its own.
        if let Some(mut first) = first {
            let heard = Rc::new(Cell::new(false));
            first.update(|cx| {
                let heard = heard.clone();
                cx.observe_keystrokes(move |_, _, _| heard.set(true))
                    .detach();
            });
            on(&mut first, window, |window, cx| enter(true, window, cx));
            assert!(!heard.get());
            end(first);
        }
    }
}

struct Page {
    focus: FocusHandle,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("page")
            .test_support()
            .track_focus(&self.focus)
            .size(px(20.))
    }
}

#[test]
fn a_dialog_left_open_does_not_take_focus_from_the_next_application() {
    let mut first = TestAppContext::single();
    mount_dialog(&mut first);
    end(first);

    let mut second = TestAppContext::single();
    second.update(fluent_components::init);
    // Given focus as the window opens, before anything is drawn.
    let window: AnyWindowHandle = second
        .open_window(SMALL_WINDOW, |window, cx| {
            let focus = cx.focus_handle();
            focus.focus(window, cx);
            let page = cx.new(|_| Page { focus });
            Root::new(page, window, cx)
        })
        .into();
    on(&mut second, window, |window, cx| {
        window.render_frame(cx);
        assert!(is_focused(window, "page"));
    });
    end(second);
}

#[test]
fn the_height_of_a_title_bar_is_not_the_next_applications() {
    let top = |cx: &mut TestAppContext, window| {
        on(cx, window, |window, _| {
            TitleBar::content_bounds(window).origin.y
        })
    };
    for ends_first in [true, false] {
        let mut first = TestAppContext::single();
        let tall = mount(&mut first, SMALL_WINDOW, |_, _| {
            vec![TitleBar::new().tall().into_any_element()]
        });
        assert_eq!(top(&mut first, tall), TITLE_BAR_TALL_HEIGHT);
        let first = if ends_first {
            end(first);
            None
        } else {
            Some(first)
        };

        let mut second = TestAppContext::single();
        // It has drawn no bar of its own.
        let bare = mount(&mut second, SMALL_WINDOW, |_, _| vec![]);
        assert_eq!(top(&mut second, bare), TITLE_BAR_HEIGHT, "{ends_first}");
        let standard = mount(&mut second, SMALL_WINDOW, |_, _| {
            vec![TitleBar::new().into_any_element()]
        });
        assert_eq!(top(&mut second, standard), TITLE_BAR_HEIGHT);
        if let Some(mut first) = first {
            assert_eq!(top(&mut first, tall), TITLE_BAR_TALL_HEIGHT);
            end(first);
        }
        end(second);
    }
}

fn press_key(keys: &'static str, window: &mut Window, cx: &mut App) {
    let event = KeyDownEvent {
        keystroke: Keystroke::parse(keys).unwrap(),
        is_held: false,
        prefer_character_input: false,
    };
    window.dispatch_event(event.to_platform_input(), cx);
}

fn release_key(keys: &'static str, window: &mut Window, cx: &mut App) {
    let keystroke = Keystroke::parse(keys).unwrap();
    window.dispatch_event(KeyUpEvent { keystroke }.to_platform_input(), cx);
}

fn mount_scroll_rows(cx: &mut TestAppContext, tall: bool) -> (AnyWindowHandle, ScrollHandle) {
    let scroll = ScrollHandle::new();
    let handle = scroll.clone();
    let window = mount(cx, size(px(640.), px(480.)), move |_, _| {
        let rows = (0..40usize).map(|i| {
            Checkbox::new(("option", i))
                .label(format!("Option {i}"))
                .access_key(if i == 20 { 'm' } else { 'z' })
                .tab_stop(matches!(i, 0 | 20 | 39))
                .into_any_element()
        });
        let options = div()
            .id("options")
            .test_support()
            .h(px(200.))
            .overflow_y_scroll()
            .track_scroll(&scroll);
        let options = if tall {
            options.child(KeptInView::new(div().flex().flex_col().children(rows)))
        } else {
            options.children(rows.map(KeptInView::new))
        };
        vec![reveal_tab_focus(options, &scroll).into_any_element()]
    });
    on(cx, window, |window, cx| window.render_frame(cx));
    (window, handle)
}

#[test]
fn tab_in_one_application_does_not_keep_the_next_from_revealing_focus() {
    // First application: Tab inside a deferred popup under a scroll region
    // leaves a sighting when Tab is not released before the application ends.
    let mut first = TestAppContext::single();
    let scroll = ScrollHandle::new();
    let first_window = mount(&mut first, size(px(640.), px(480.)), move |_, _| {
        let popup = deferred(
            div()
                .child(Checkbox::new("a").label("A"))
                .child(Checkbox::new("b").label("B")),
        );
        let region = div()
            .id("region")
            .test_support()
            .h(px(100.))
            .overflow_y_scroll()
            .track_scroll(&scroll)
            .child(popup);
        vec![reveal_tab_focus(region, &scroll).into_any_element()]
    });
    on(&mut first, first_window, |window, cx| {
        window.activate_window();
        window.render_frame(cx);
        window.click("a", cx);
        window.render_frame(cx);
        press_key("tab", window, cx);
    });
    first.run_until_parked();
    end(first);

    // Second application: an access key focusing a control flush with the
    // scroll edge must still scroll to leave room for its focus ring.
    let mut second = TestAppContext::single();
    let info = second.read(|cx| cx.platform_info());
    second.set_platform_info(PlatformInfo {
        os: OperatingSystem::Linux,
        ..info
    });
    let (second_window, scroll) = mount_scroll_rows(&mut second, false);
    let middle = ("option", 20usize);
    on(&mut second, second_window, |window, cx| {
        window.activate_window();
        window.click(("option", 0usize), cx);
        let outer = window.find("options").bounds();
        let inner = window.find(middle).bounds();
        let offset = scroll.offset();
        scroll.set_offset(point(
            offset.x,
            offset.y - (inner.bottom() - outer.bottom()),
        ));
        window.render_frame(cx);
        press_key("alt-m", window, cx);
    });
    second.run_until_parked();
    on(&mut second, second_window, |window, cx| {
        release_key("alt-m", window, cx);
        window.render_frame(cx);
        assert_eq!(window.find(middle).focused(), Some(true));
        let outer = window.find("options").bounds();
        let inner = window.find(middle).bounds();
        let below = outer.bottom() - inner.bottom();
        assert!(
            below >= px(2.),
            "expected room for focus ring, got {below:?}"
        );
    });
    end(second);
}

#[test]
fn tab_in_a_second_application_does_not_steal_the_first_applications_sightings() {
    let mut first = TestAppContext::single();
    let (first_window, _) = mount_scroll_rows(&mut first, true);
    let middle = ("option", 20usize);
    on(&mut first, first_window, |window, cx| {
        window.activate_window();
        window.click(("option", 0usize), cx);
        window.render_frame(cx);
        press_key("tab", window, cx);
    });
    first.run_until_parked();

    let mut second = TestAppContext::single();
    let (second_window, _) = mount_scroll_rows(&mut second, true);
    on(&mut second, second_window, |window, cx| {
        window.activate_window();
        window.click(("option", 0usize), cx);
        window.render_frame(cx);
        press_key("tab", window, cx);
    });
    second.run_until_parked();
    on(&mut second, second_window, |window, cx| {
        release_key("tab", window, cx);
        window.render_frame(cx);
    });
    second.run_until_parked();

    on(&mut first, first_window, |window, cx| {
        release_key("tab", window, cx);
        window.render_frame(cx);
        assert_eq!(window.find(middle).focused(), Some(true));
        let outer = window.find("options").bounds();
        let inner = window.find(middle).bounds();
        assert!(
            inner.top() >= outer.top() && inner.bottom() <= outer.bottom(),
            "expected middle option in view: outer={outer:?}, inner={inner:?}"
        );
    });
    end(second);
    end(first);
}
