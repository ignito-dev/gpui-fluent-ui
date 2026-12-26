//! UI integration tests for access keys: Alt and a letter of a control's
//! label. Every key goes through the window as the platform sends it, and
//! each test reads what a person gets: what was activated, where focus is,
//! what is underlined and what GPUI records in the accessibility tree.

mod common;

use std::{cell::RefCell, rc::Rc, time::Duration};

use common::{SMALL_WINDOW, activate, announced, announced_node, bounds_of, is_focused, mount, on};
use fluent_components::layout::{KeptInView, Page, reveal_tab_focus};
use fluent_components::menu::part as menu_part;
use fluent_components::{
    AccessKey, AccessKeyReach, AccessKeySurface, AutoSuggestBox, AutoSuggestBoxState, Button,
    Checkbox, Combobox, ComboboxState, CompoundButton, ContextMenu, DatePicker, DatePickerState,
    Dialog, DialogModalType, Drawer, DrawerModalType, Dropdown, DropdownState, Editor, EditorState,
    Field, FontPicker, FontPickerState, InfoLabel, Input, InputState, Label, List, ListRow,
    ListState, ListboxOption, Menu, MenuBar, MenuBarMenu, MenuItem, MenuList, Popover, Radio,
    RadioGroup, SearchBox, Select, SpinButton, SplitButton, Switch, TagPicker, TagPickerState,
    TeachingPopover, Text, Textarea, TextareaState, Tree, TreeItem, TreeState, VirtualList,
    VirtualListScrollHandle, always_show_access_keys, change_always_show_access_keys,
};
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::{DialogHandle, TestSupportExt as _};
use gpui_kit::test::{TestEventExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyElement, AnyWindowHandle, App, AppContext as _, Context, Entity, FocusHandle,
    Focusable as _, InputEvent as _, InteractiveElement as _, IntoElement, KeyBinding,
    KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, ModifiersChangedEvent, OperatingSystem,
    ParentElement as _, Pixels, PlatformInfo, PlatformInput, Render, Role, ScrollDelta,
    ScrollHandle, StatefulInteractiveElement as _, StyleRefinement, Styled as _, TestAppContext,
    Window, actions, deferred, div, point, px,
};
use serde_json::Value;

actions!(access_key_test, [Shortcut, LoneAlt]);

/// What the controls told the application, in order.
type Log = Rc<RefCell<Vec<String>>>;

fn taken(log: &Log) -> Vec<String> {
    std::mem::take(&mut *log.borrow_mut())
}

/// A button that logs its id when it is activated.
fn button(log: &Log, id: &'static str, label: &'static str, key: char) -> Button {
    let log = log.clone();
    Button::new(id)
        .label(label)
        .access_key(key)
        .on_click(move |_, _, _| log.borrow_mut().push(id.into()))
}

/// A bar with a File menu, on Alt+F.
fn bar() -> MenuBar {
    MenuBar::new("bar").menus([MenuBarMenu::new("file", "File")
        .access_key('f')
        .item(MenuItem::new("new", "New").access_key('n'))
        .item(MenuItem::new("open", "Open").access_key('o'))])
}

fn set_os(cx: &mut TestAppContext, os: OperatingSystem) {
    let info = cx.read(|cx| cx.platform_info());
    cx.set_platform_info(PlatformInfo { os, ..info });
}

/// Mounts what `page` draws under a focused box (`"document"`), in an active
/// window. The platform is Linux, so that the tests pass on macOS too.
fn mount_page(
    cx: &mut TestAppContext,
    page: impl Fn(&Log, &mut Window, &mut App) -> Vec<AnyElement> + 'static,
) -> (AnyWindowHandle, Log) {
    set_os(cx, OperatingSystem::Linux);
    let log: Log = Rc::default();
    let document = cx.update(|cx| cx.focus_handle());
    let window = mount(cx, SMALL_WINDOW, {
        let (log, document) = (log.clone(), document.clone());
        move |window, cx| {
            let mut all = vec![
                div()
                    .id("document")
                    .role(Role::Document)
                    .test_support()
                    .track_focus(&document)
                    .size(px(20.))
                    .into_any_element(),
            ];
            all.extend(page(&log, window, cx));
            all
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    activate(cx, window);
    wait(cx, 750);
    on(cx, window, |window, cx| {
        document.focus(window, cx);
        settle(window, cx);
    });
    (window, log)
}

/// Draws the frames that follow a key, as an opening surface takes focus in
/// the frame after.
fn settle(window: &mut Window, cx: &mut App) {
    for _ in 0..3 {
        window.render_frame(cx);
    }
}

fn key(window: &mut Window, key: &str, cx: &mut App) {
    window.press(key, cx);
    settle(window, cx);
}

/// Holds Alt, or lets go of it.
fn hold_alt(window: &mut Window, alt: bool, cx: &mut App) {
    let modifiers = Modifiers {
        alt,
        ..Modifiers::default()
    };
    window.change_modifiers(modifiers, cx);
    settle(window, cx);
}

/// Alt pressed and released alone.
fn tap_alt(window: &mut Window, cx: &mut App) {
    hold_alt(window, true, cx);
    hold_alt(window, false, cx);
}

/// The shortcut in GPUI's accessibility tree for the element `id`.
fn shortcut_of(nodes: &[(String, Value)], id: &str) -> Value {
    announced_node(nodes, id)["keyboard_shortcut"].clone()
}

fn underlines(window: &Window) -> usize {
    window.painted_underlines().len()
}

/// Whether the File menu is open.
fn is_file_open(window: &Window) -> bool {
    window.try_find(menu_part::SURFACE).is_some() && window.try_find("new").is_some()
}

// --- the buttons -------------------------------------------------------------

#[gpui_kit::test]
fn the_key_focuses_and_presses_each_kind_of_button_once(cx: &mut TestAppContext) {
    let (window, log) = mount_page(cx, |log, _, _| {
        let (compound, split) = (log.clone(), log.clone());
        vec![
            button(log, "save", "Save", 's').into_any_element(),
            CompoundButton::new("send")
                .label("Send")
                .secondary_content("To everyone")
                .access_key('e')
                .on_click(move |_, _, _| compound.borrow_mut().push("send".into()))
                .into_any_element(),
            SplitButton::new("run")
                .label("Run")
                .access_key('r')
                .on_click(move |_, _, _| split.borrow_mut().push("run".into()))
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        key(window, "alt-s", cx);
        assert_eq!(taken(&log), ["save"]);
        assert!(is_focused(window, "save"));
        key(window, "alt-e", cx);
        assert_eq!(taken(&log), ["send"]);
        assert!(is_focused(window, "send"));
        key(window, "alt-r", cx);
        assert_eq!(taken(&log), ["run"]);
        // With a capital typed too, as with caps lock on.
        key(window, "alt-shift-s", cx);
        assert_eq!(taken(&log), ["save"]);
        // The letter alone is not the key.
        key(window, "s", cx);
        assert_eq!(taken(&log), [""; 0]);
    });
}

#[gpui_kit::test]
fn a_button_that_cannot_be_pressed_does_not_answer_or_underline(cx: &mut TestAppContext) {
    let (window, log) = mount_page(cx, |log, _, _| {
        vec![
            button(log, "off", "Off", 'o')
                .disabled(true)
                .into_any_element(),
            button(log, "kept", "Kept", 'k')
                .disabled_focusable(true)
                .into_any_element(),
            button(log, "busy", "Busy", 'b')
                .loading(true)
                .into_any_element(),
            button(log, "on", "On", 'n').into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        for typed in ["alt-o", "alt-k", "alt-b"] {
            key(window, typed, cx);
            assert!(is_focused(window, "document"), "{typed}");
        }
        assert_eq!(taken(&log), [""; 0]);
        hold_alt(window, true, cx);
        assert_eq!(underlines(window), 1);
    });
}

#[gpui_kit::test]
fn a_button_that_leaves_focus_alone_is_pressed_where_focus_is(cx: &mut TestAppContext) {
    let (window, log) = mount_page(cx, |log, _, _| {
        vec![
            button(log, "bold", "Bold", 'b')
                .focus_on_press(false)
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        key(window, "alt-b", cx);
        assert_eq!(taken(&log), ["bold"]);
        assert!(is_focused(window, "document"));
    });
}

#[gpui_kit::test]
fn the_key_opens_what_a_trigger_opens(cx: &mut TestAppContext) {
    let (window, log) = mount_page(cx, |log, _, _| {
        vec![
            Popover::new("popover")
                .trigger(Button::new("details").label("Details").access_key('d'))
                .child(button(log, "inside", "Inside", 'i'))
                .into_any_element(),
            Menu::new("menu")
                .trigger(Button::new("more").label("More").access_key('m'))
                .item(MenuItem::new("first", "First"))
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        key(window, "alt-d", cx);
        assert!(window.try_find("inside").is_some());
        key(window, "alt-i", cx);
        assert_eq!(taken(&log), ["inside"]);
        // The page's keys are still reached from a popover that does not
        // trap focus.
        key(window, "alt-d", cx);
        assert!(window.try_find("inside").is_none());
        key(window, "alt-m", cx);
        assert!(window.try_find("first").is_some());
    });
}

#[gpui_kit::test]
fn gpui_records_the_shortcut_in_its_tree(cx: &mut TestAppContext) {
    let (window, _) = mount_page(cx, |log, _, _| {
        vec![
            button(log, "save", "Save", 's').into_any_element(),
            CompoundButton::new("send")
                .label("Send")
                .access_key('E')
                .into_any_element(),
            SplitButton::new("run")
                .label("Run")
                .access_key('r')
                .into_any_element(),
            button(log, "size", "Größe", 'ß').into_any_element(),
            Button::new("plain").label("Plain").into_any_element(),
        ]
    });
    let nodes = announced(cx, window);
    let told = |name| shortcut_of(&nodes, name);
    for (name, keys) in [("save", "Alt+S"), ("send", "Alt+E"), ("size", "Alt+ß")] {
        assert_eq!(told(name), keys, "{name}");
    }
    assert!(told("plain").is_null());
}

// --- the underline -----------------------------------------------------------

#[gpui_kit::test]
fn the_key_is_underlined_while_alt_is_held_and_moves_nothing(cx: &mut TestAppContext) {
    let (window, _) = mount_page(cx, |log, _, _| {
        vec![
            button(log, "save", "Save as", 'a').into_any_element(),
            // Wraps after "Export".
            button(log, "wrapped", "Export everything", 'v')
                .wrap_label(true)
                .w(px(100.))
                .into_any_element(),
            CompoundButton::new("send")
                .label("Send")
                .secondary_content("To everyone")
                .access_key('n')
                .into_any_element(),
            SplitButton::new("run")
                .label("Run")
                .access_key('u')
                .into_any_element(),
        ]
    });
    let thin = cx.update(|cx| cx.fluent().stroke.thin);
    on(cx, window, |window, cx| {
        let ids = ["save", "wrapped", "send", "run"];
        let before = ids.map(|id| bounds_of(window, id));
        assert_eq!(underlines(window), 0);
        hold_alt(window, true, cx);
        assert_eq!(underlines(window), 4);
        assert_eq!(ids.map(|id| bounds_of(window, id)), before);
        let scale = window.scale_factor();
        let marks = window.painted_underlines();
        for (id, bounds) in ids.into_iter().zip(before) {
            let inside = marks.iter().find(|mark| {
                let left = px(mark.bounds.origin.x.as_f32() / scale);
                let top = px(mark.bounds.origin.y.as_f32() / scale);
                assert_eq!(px(mark.thickness.as_f32() / scale), thin);
                (bounds.left()..bounds.right()).contains(&left)
                    && (bounds.top()..bounds.bottom()).contains(&top)
            });
            let mark = inside.unwrap_or_else(|| panic!("{id} underlines its key"));
            if id == "wrapped" {
                // `v` is on the second line.
                let top = px(mark.bounds.origin.y.as_f32() / scale);
                assert!(top > bounds.center().y);
            }
        }
        hold_alt(window, false, cx);
        assert_eq!(underlines(window), 0);
    });
}

#[gpui_kit::test]
fn a_capital_underlines_its_capital_and_a_key_not_in_the_label_nothing(cx: &mut TestAppContext) {
    let (window, log) = mount_page(cx, |log, _, _| {
        vec![
            button(log, "small", "Replace All", 'a').into_any_element(),
            button(log, "capital", "Replace All", 'L').into_any_element(),
            button(log, "suffix", "查找(F)", 'f').into_any_element(),
            button(log, "brackets", "Fax (F)", 'F').into_any_element(),
            button(log, "absent", "Zoom", 'x').into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        hold_alt(window, true, cx);
        assert_eq!(underlines(window), 4);
        let scale = window.scale_factor();
        let marks = window.painted_underlines();
        let from_left = |id: &'static str| {
            let bounds = bounds_of(window, id);
            let mark = marks
                .iter()
                .find(|mark| bounds.contains(&mark.bounds.origin.map(|v| px(v.as_f32() / scale))));
            mark.map(|mark| px(mark.bounds.origin.x.as_f32() / scale) - bounds.left())
        };
        // There is no capital L, so the first small one.
        assert!(from_left("capital") < from_left("small").map(|x| x * 2.));
        assert!(from_left("suffix") > Some(bounds_of(window, "suffix").size.width * 0.5));
        assert!(from_left("brackets") > Some(bounds_of(window, "brackets").size.width * 0.5));
        assert_eq!(from_left("absent"), None);
        // What is not shown still answers.
        key(window, "alt-x", cx);
        assert_eq!(taken(&log), ["absent"]);
    });
}

/// Where the text of every underlined letter starts, from the left of the
/// window, in the order they are painted.
fn marks(window: &Window) -> Vec<Pixels> {
    let scale = window.scale_factor();
    let marks = window.painted_underlines();
    let left = |x: f32| px(x / scale);
    marks
        .iter()
        .map(|mark| left(mark.bounds.origin.x.as_f32()))
        .collect()
}

/// Every control that takes an access key, one under another, each named
/// "Match case" and with `access_key`.
fn every_control(access_key: AccessKey) -> Vec<AnyElement> {
    const NAME: &str = "Match case";
    let menu = || MenuItem::new("item", NAME).access_key(access_key);
    vec![
        MenuBar::new("bar")
            .menus([MenuBarMenu::new("name", NAME)
                .access_key(access_key)
                .item(menu())])
            .into_any_element(),
        Button::new("button")
            .label(NAME)
            .access_key(access_key)
            .into_any_element(),
        Button::new("wrapped")
            .label(NAME)
            .wrap_label(true)
            .access_key(access_key)
            .into_any_element(),
        CompoundButton::new("compound")
            .label(NAME)
            .secondary_content("Second line")
            .access_key(access_key)
            .into_any_element(),
        SplitButton::new("split")
            .label(NAME)
            .access_key(access_key)
            .into_any_element(),
        Checkbox::new("checkbox")
            .label(NAME)
            .access_key(access_key)
            .into_any_element(),
        Radio::new("radio")
            .label(NAME)
            .access_key(access_key)
            .into_any_element(),
        Switch::new("switch")
            .label(NAME)
            .access_key(access_key)
            .into_any_element(),
        Switch::new("required")
            .label(NAME)
            .required(true)
            .access_key(access_key)
            .into_any_element(),
        Field::new("field", NAME)
            .access_key(access_key)
            .child(Button::new("in-field").label("Browse"))
            .into_any_element(),
        Field::new("with-info", NAME)
            .info("More about it")
            .access_key(access_key)
            .child(Button::new("in-info").label("Browse"))
            .into_any_element(),
    ]
}

#[gpui_kit::test]
fn every_control_underlines_the_letter_its_key_says(cx: &mut TestAppContext) {
    let shown = |cx: &mut TestAppContext, key: AccessKey| {
        let (window, _) = mount_page(cx, move |_, _, _| {
            vec![
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .children(every_control(key))
                    .into_any_element(),
            ]
        });
        on(cx, window, |window, cx| {
            hold_alt(window, true, cx);
            let controls = marks(window);
            hold_alt(window, false, cx);
            // Alt alone went to the bar. Its name and the item of its menu.
            self::key(window, "down", cx);
            (controls, marks(window))
        })
    };
    let first = shown(cx, 'c'.into());
    assert_eq!((first.0.len(), first.1.len()), (11, 2));
    let placed = shown(cx, AccessKey::new('c').at(6));
    assert_eq!((placed.0.len(), placed.1.len()), (11, 2));
    let pairs =
        |a: &[Pixels], b: &[Pixels]| -> Vec<_> { a.iter().zip(b).map(|(a, b)| *b - *a).collect() };
    for moved in pairs(&first.0, &placed.0)
        .into_iter()
        .chain(pairs(&first.1, &placed.1))
    {
        // As far as "ch " is wide, at the least.
        assert!(moved > px(8.), "{moved:?}");
    }
    // What is no place of the key is as if it were not said.
    for wrong in [0, 4, 10, 99] {
        assert_eq!(shown(cx, AccessKey::new('c').at(wrong)), first, "{wrong}");
    }
}

#[gpui_kit::test]
fn a_placed_key_works_its_control(cx: &mut TestAppContext) {
    let (window, log) = mount_page(cx, |log, _, _| {
        let log = log.clone();
        vec![
            Checkbox::new("case")
                .label("Match case")
                .access_key(AccessKey::new('c').at(6))
                .on_change(move |_, _, _| log.borrow_mut().push("case".into()))
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        key(window, "alt-c", cx);
        assert_eq!(taken(&log), ["case"]);
    });
    let nodes = announced(cx, window);
    assert_eq!(shortcut_of(&nodes, "case"), "Alt+C");
}

#[gpui_kit::test]
fn the_underlines_go_whichever_way_alt_ends(cx: &mut TestAppContext) {
    let (window, _) = mount_page(cx, |log, _, _| {
        vec![button(log, "save", "Save", 's').into_any_element()]
    });
    // Another modifier with Alt is another gesture.
    on(cx, window, |window, cx| {
        hold_alt(window, true, cx);
        let both = Modifiers {
            alt: true,
            control: true,
            ..Modifiers::default()
        };
        window.change_modifiers(both, cx);
        settle(window, cx);
        assert_eq!(underlines(window), 0);
        hold_alt(window, false, cx);
    });
    // Focus goes away while Alt is held.
    on(cx, window, |window, cx| {
        hold_alt(window, true, cx);
        assert_eq!(underlines(window), 1);
        window.blur(cx);
        settle(window, cx);
    });
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        settle(window, cx);
        assert_eq!(underlines(window), 0);
        hold_alt(window, false, cx);
        key(window, "tab", cx);
    });
    // Alt+Tab: the release goes to another window.
    on(cx, window, |window, cx| {
        hold_alt(window, true, cx);
        assert_eq!(underlines(window), 1);
    });
    let other = mount(cx, SMALL_WINDOW, |_, _| Vec::new());
    activate(cx, other);
    on(cx, window, |window, cx| {
        settle(window, cx);
        assert_eq!(underlines(window), 0);
    });
}

#[gpui_kit::test]
fn an_action_on_alt_alone_does_not_leave_the_underlines(cx: &mut TestAppContext) {
    let (window, log) = mount_page(cx, |log, _, _| {
        let lone = log.clone();
        vec![
            button(log, "save", "Save", 's').into_any_element(),
            div()
                .id("listener")
                .on_action(move |_: &LoneAlt, _, _| lone.borrow_mut().push("alt".into()))
                .into_any_element(),
        ]
    });
    cx.update(|cx| {
        cx.bind_keys([KeyBinding::new("alt", LoneAlt, None)]);
        let log = log.clone();
        cx.on_action(move |_: &LoneAlt, _| log.borrow_mut().push("alt".into()));
    });
    on(cx, window, |window, cx| {
        hold_alt(window, true, cx);
        assert_eq!(underlines(window), 1);
        // Released with no frame asked for: the release has to do it.
        let released = ModifiersChangedEvent {
            modifiers: Modifiers::default(),
            capslock: Default::default(),
        };
        window.dispatch_event(PlatformInput::ModifiersChanged(released), cx);
    });
    cx.run_until_parked();
    on(cx, window, |window, _| {
        assert_eq!(taken(&log), ["alt"]);
        assert_eq!(underlines(window), 0);
    });
}

// --- which control -------------------------------------------------------------

#[gpui_kit::test]
fn a_letter_several_have_moves_between_them_and_wraps(cx: &mut TestAppContext) {
    let (window, log) = mount_page(cx, |log, _, _| {
        vec![
            button(log, "copy", "Copy", 'c').into_any_element(),
            button(log, "off", "Clear", 'c')
                .disabled(true)
                .into_any_element(),
            // It takes focus here: that is all the key does.
            button(log, "cut", "Cut", 'C')
                .focus_on_press(false)
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        for id in ["copy", "cut", "copy"] {
            key(window, "alt-c", cx);
            assert!(is_focused(window, id), "{id}");
        }
        assert_eq!(taken(&log), [""; 0]);
    });
}

/// A view drawn from its cache unless it is told to change.
struct Cached {
    log: Log,
    has_button: bool,
    draws: usize,
}

impl Render for Cached {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.draws += 1;
        div().children(
            self.has_button
                .then(|| button(&self.log, "cached", "Cached", 'c')),
        )
    }
}

#[gpui_kit::test]
fn a_control_answers_while_it_is_drawn_from_a_cache_and_not_once_removed(cx: &mut TestAppContext) {
    let view = cx.new(|_| Cached {
        log: Rc::default(),
        has_button: true,
        draws: 0,
    });
    let (window, _) = mount_page(cx, {
        let view = view.clone();
        move |_, _, _| {
            let style = StyleRefinement::default().w(px(200.)).h(px(40.));
            vec![
                gpui_kit::AnyView::from(view.clone())
                    .cached(style)
                    .into_any_element(),
            ]
        }
    });
    let log = cx.read(|cx| view.read(cx).log.clone());
    on(cx, window, |window, cx| {
        let draws = view.read(cx).draws;
        for _ in 0..3 {
            // Not `render_frame`, which draws every view afresh.
            window.draw(cx).clear(cx);
        }
        assert_eq!(view.read(cx).draws, draws, "the view came from its cache");
        window.dispatch_keystroke(Keystroke::parse("alt-c").unwrap(), cx);
        assert_eq!(taken(&log), ["cached"]);
        view.update(cx, |view, cx| {
            view.has_button = false;
            cx.notify();
        });
        settle(window, cx);
        key(window, "alt-c", cx);
        assert_eq!(taken(&log), [""; 0]);
    });
}

#[gpui_kit::test]
fn each_window_answers_its_own_keys(cx: &mut TestAppContext) {
    let page = |id: &'static str| {
        move |log: &Log, _: &mut Window, _: &mut App| {
            vec![button(log, id, "Save", 's').into_any_element()]
        }
    };
    let (first, first_log) = mount_page(cx, page("first"));
    let (second, second_log) = mount_page(cx, page("second"));
    on(cx, second, |window, cx| {
        hold_alt(window, true, cx);
        assert_eq!(underlines(window), 1);
        key(window, "alt-s", cx);
    });
    assert_eq!(taken(&first_log), [""; 0]);
    assert_eq!(taken(&second_log), ["second"]);
    on(cx, first, |window, cx| {
        settle(window, cx);
        assert_eq!(underlines(window), 0);
        key(window, "alt-s", cx);
    });
    assert_eq!(taken(&first_log), ["first"]);
    assert_eq!(taken(&second_log), [""; 0]);
}

// --- keys left alone -----------------------------------------------------------

#[gpui_kit::test]
fn an_application_binding_wins_and_other_modifiers_are_not_alt(cx: &mut TestAppContext) {
    let (window, log) = mount_page(cx, |log, _, _| {
        vec![
            button(log, "save", "Save", 's').into_any_element(),
            button(log, "open", "Open", 'o').into_any_element(),
        ]
    });
    cx.update(|cx| {
        cx.bind_keys([KeyBinding::new("alt-s", Shortcut, None)]);
        let log = log.clone();
        cx.on_action(move |_: &Shortcut, _| log.borrow_mut().push("binding".into()));
    });
    on(cx, window, |window, cx| {
        key(window, "alt-s", cx);
        for typed in ["ctrl-alt-o", "cmd-alt-o", "fn-alt-o", "ctrl-o", "o"] {
            key(window, typed, cx);
        }
        assert!(is_focused(window, "document"));
    });
    cx.run_until_parked();
    assert_eq!(taken(&log), ["binding"]);
}

#[gpui_kit::test]
fn a_keystroke_that_types_a_character_is_left_to_the_text_field(cx: &mut TestAppContext) {
    let (window, log) = mount_page(cx, |log, window, cx| {
        let text = window.use_keyed_state("text", cx, InputState::new);
        vec![
            Input::new(&text).into_any_element(),
            button(log, "open", "Open", 'o').into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        window.click(fluent_components::input::part::FIELD, cx);
        for (prefer_character_input, opened) in [(true, 0), (false, 1)] {
            let mut keystroke = Keystroke::parse("alt-o").unwrap();
            keystroke.key_char = Some("ø".into());
            let typed = KeyDownEvent {
                keystroke,
                is_held: false,
                prefer_character_input,
            };
            window.dispatch_event(PlatformInput::KeyDown(typed), cx);
            settle(window, cx);
            assert_eq!(taken(&log).len(), opened);
            release(window, "alt-o", cx);
        }
    });
}

#[gpui_kit::test]
fn a_held_key_presses_once_with_or_without_focus(cx: &mut TestAppContext) {
    let (window, log) = mount_page(cx, |log, _, _| {
        vec![
            button(log, "play", "Play", 'p')
                .focus_on_press(false)
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        window.key_down("alt-p", false, cx);
        window.key_down("alt-p", true, cx);
        window.key_down("alt-p", true, cx);
        assert_eq!(taken(&log), ["play"]);
        window.key_up("alt-p", cx);
        window.key_down("alt-p", false, cx);
        assert_eq!(taken(&log), ["play"]);
        window.key_up("alt-p", cx);
        // Alt pressed while the letter was already held is not the key.
        window.key_down("p", false, cx);
        window.key_down("alt-p", true, cx);
        assert_eq!(taken(&log), [""; 0]);
        window.key_up("alt-p", cx);
        window.blur(cx);
        settle(window, cx);
        assert_eq!(underlines(window), 0);
        // Nothing has focus, so no element hears whether a key is held.
        window.key_down("alt-p", false, cx);
        assert_eq!(taken(&log), ["play"]);
    });
    cx.executor().advance_clock(Duration::from_millis(500));
    for _ in 0..50 {
        on(cx, window, |window, cx| window.key_down("alt-p", true, cx));
        cx.executor().advance_clock(Duration::from_millis(40));
    }
    assert_eq!(taken(&log), [""; 0]);
    cx.executor().advance_clock(Duration::from_millis(1500));
    on(cx, window, |window, cx| window.key_down("alt-p", false, cx));
    assert_eq!(taken(&log), ["play"]);
}

#[gpui_kit::test]
fn nothing_answers_shows_or_is_announced_on_macos(cx: &mut TestAppContext) {
    let (window, log) = mount_page(cx, |log, _, _| {
        vec![button(log, "save", "Save", 's').into_any_element()]
    });
    set_os(cx, OperatingSystem::Mac);
    on(cx, window, |window, cx| {
        window.refresh();
        hold_alt(window, true, cx);
        assert_eq!(underlines(window), 0);
        key(window, "alt-s", cx);
    });
    assert_eq!(taken(&log), [""; 0]);
    let nodes = announced(cx, window);
    assert!(shortcut_of(&nodes, "save").is_null());
}

// --- layers --------------------------------------------------------------------

/// A page with a bar and a Find button, both on Alt+F, and a dialog with a
/// Forward button on Alt+F and a Go button on Alt+G that closes it.
fn mount_dialog(
    cx: &mut TestAppContext,
    modal: DialogModalType,
) -> (AnyWindowHandle, Log, DialogHandle) {
    let dialog = DialogHandle::new(false);
    let (window, log) = mount_page(cx, {
        let dialog = dialog.clone();
        move |log, _, _| {
            let close = dialog.clone();
            vec![
                bar().into_any_element(),
                button(log, "page", "Find", 'f').into_any_element(),
                button(log, "only-page", "Zoom", 'z').into_any_element(),
                Dialog::new("dialog", &dialog)
                    .with_modal_type(modal)
                    .title("Send")
                    .action(button(log, "forward", "Forward", 'f'))
                    .action(
                        Button::new("go")
                            .label("Go")
                            .access_key('g')
                            .on_click(move |_, window, cx| close.close(window, cx)),
                    )
                    .into_any_element(),
            ]
        }
    });
    (window, log, dialog)
}

#[gpui_kit::test]
fn a_modal_dialog_has_the_keys_to_itself(cx: &mut TestAppContext) {
    let (window, log, dialog) = mount_dialog(cx, DialogModalType::Modal);
    on(cx, window, |window, cx| {
        dialog.open(window, cx);
        settle(window, cx);
        key(window, "alt-f", cx);
        assert_eq!(taken(&log), ["forward"]);
        // Nothing behind it is reached.
        key(window, "alt-z", cx);
        key(window, "alt", cx);
        key(window, "f10", cx);
        assert_eq!(taken(&log), [""; 0]);
        assert!(!is_focused(window, "file"));
        // The button that closes it opens nothing on the page as well.
        key(window, "alt-g", cx);
        assert!(window.try_find("go").is_none());
        assert!(!is_file_open(window));
        key(window, "alt-f", cx);
        assert_eq!(taken(&log), ["page"]);
        assert!(!is_file_open(window));
    });
}

#[gpui_kit::test]
fn a_dialog_that_is_not_modal_has_the_keys_first_only_with_focus(cx: &mut TestAppContext) {
    let (window, log, dialog) = mount_dialog(cx, DialogModalType::NonModal);
    on(cx, window, |window, cx| {
        dialog.open(window, cx);
        settle(window, cx);
        key(window, "alt-f", cx);
        assert_eq!(taken(&log), ["forward"]);
        // A key it does not have is the page's, which takes focus with it.
        key(window, "alt-z", cx);
        assert_eq!(taken(&log), ["only-page"]);
        assert!(window.try_find("forward").is_some());
        key(window, "alt-f", cx);
        assert_eq!(taken(&log), ["page"]);
    });
}

#[gpui_kit::test]
fn a_modal_drawer_hides_the_page_and_the_bar(cx: &mut TestAppContext) {
    for modal in [
        DrawerModalType::Modal,
        DrawerModalType::Alert,
        DrawerModalType::NonModal,
    ] {
        let hides = modal != DrawerModalType::NonModal;
        let (window, log) = mount_page(cx, move |log, _, _| {
            vec![
                bar().into_any_element(),
                button(log, "page", "Zoom", 'z').into_any_element(),
                Drawer::new("drawer")
                    .with_modal_type(modal)
                    .open(true)
                    .title("Settings")
                    .child(button(log, "apply", "Apply", 'a'))
                    .into_any_element(),
            ]
        });
        on(cx, window, |window, cx| {
            settle(window, cx);
            if !hides {
                // It opened without taking focus, and without that its keys
                // are not reached.
                key(window, "alt-a", cx);
                assert_eq!(taken(&log), [""; 0]);
                window.click("apply", cx);
                assert_eq!(taken(&log), ["apply"]);
            }
            key(window, "alt-a", cx);
            assert_eq!(taken(&log), ["apply"], "{modal:?}");
            key(window, "alt-f", cx);
            assert_eq!(is_file_open(window), !hides, "{modal:?}");
            if hides {
                for typed in ["alt-z", "f10", "alt"] {
                    key(window, typed, cx);
                    assert!(is_focused(window, "apply"), "{typed} {modal:?}");
                }
                assert_eq!(taken(&log), [""; 0], "{modal:?}");
            }
        });
    }
}

#[gpui_kit::test]
fn a_popover_that_traps_focus_and_an_open_menu_end_the_search(cx: &mut TestAppContext) {
    let (window, log) = mount_page(cx, |log, _, _| {
        vec![
            bar().into_any_element(),
            button(log, "page", "Zoom", 'z').into_any_element(),
            Popover::new("popover")
                .trigger(Button::new("details").label("Details").access_key('d'))
                .trap_focus(true)
                .child(button(log, "inside", "Inside", 'i'))
                .into_any_element(),
            Menu::new("menu")
                .trigger(Button::new("more").label("More").access_key('m'))
                .item(MenuItem::new("first", "First").access_key('t'))
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        key(window, "alt-d", cx);
        key(window, "alt-i", cx);
        assert_eq!(taken(&log), ["inside"]);
        key(window, "alt-z", cx);
        key(window, "alt-f", cx);
        assert_eq!(taken(&log), [""; 0]);
        assert!(!is_file_open(window));
        assert!(is_focused(window, "inside"));
        key(window, "escape", cx);

        key(window, "alt-m", cx);
        assert!(window.try_find("first").is_some());
        key(window, "alt-z", cx);
        key(window, "alt-f", cx);
        assert_eq!(taken(&log), [""; 0]);
        assert!(!is_file_open(window));
        assert!(window.try_find("first").is_some());
    });
}

// --- with a menu bar -----------------------------------------------------------

#[gpui_kit::test]
fn the_bar_comes_after_the_page_and_first_while_it_has_focus(cx: &mut TestAppContext) {
    let (window, log) = mount_page(cx, |log, _, _| {
        vec![
            bar().into_any_element(),
            button(log, "find", "Find", 'f').into_any_element(),
            button(log, "save", "Save", 's').into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        key(window, "alt-f", cx);
        assert_eq!(taken(&log), ["find"]);
        assert!(!is_file_open(window));
        key(window, "f10", cx);
        assert!(is_focused(window, "file"));
        key(window, "alt-f", cx);
        assert!(is_file_open(window));
        assert_eq!(taken(&log), [""; 0]);
        // An open menu ends the search.
        key(window, "alt-s", cx);
        assert_eq!(taken(&log), [""; 0]);
        key(window, "escape", cx);
        // On a name, a letter alone is the bar's, and what the bar does not
        // have is the page's.
        key(window, "f", cx);
        assert!(is_file_open(window));
        key(window, "escape", cx);
        key(window, "alt-s", cx);
        assert_eq!(taken(&log), ["save"]);
        assert!(is_focused(window, "save"));
    });
}

#[gpui_kit::test]
fn alt_let_go_after_a_letter_does_not_enter_the_bar_but_alt_alone_does(cx: &mut TestAppContext) {
    let (window, log) = mount_page(cx, |log, _, _| {
        vec![
            bar().into_any_element(),
            button(log, "save", "Save", 's').into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        hold_alt(window, true, cx);
        // The bar's name shows its key with the page's.
        assert_eq!(underlines(window), 2);
        key(window, "alt-s", cx);
        hold_alt(window, false, cx);
        assert_eq!(taken(&log), ["save"]);
        assert!(is_focused(window, "save"));
        assert_eq!(underlines(window), 0);
        tap_alt(window, cx);
        assert!(is_focused(window, "file"));
        tap_alt(window, cx);
        assert!(is_focused(window, "save"));
        key(window, "alt-f", cx);
        assert!(is_file_open(window));
    });
}

#[gpui_kit::test]
fn a_collapsed_bar_and_one_without_the_windows_keys(cx: &mut TestAppContext) {
    for (collapsed, window_keys) in [(true, true), (false, false)] {
        let (window, log) = mount_page(cx, move |log, _, _| {
            vec![
                bar()
                    .collapsed(collapsed)
                    .window_keys(window_keys)
                    .into_any_element(),
                button(log, "save", "Save", 's').into_any_element(),
            ]
        });
        on(cx, window, |window, cx| {
            key(window, "alt-s", cx);
            assert_eq!(taken(&log), ["save"]);
            key(window, "alt-f", cx);
            assert_eq!(is_file_open(window), window_keys);
        });
    }
}

#[gpui_kit::test]
fn an_answered_keystroke_is_handled_and_another_is_not(cx: &mut TestAppContext) {
    let (window, _) = mount_page(cx, |log, _, _| {
        vec![
            bar().into_any_element(),
            button(log, "save", "Save", 's').into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        let mut is_handled = |typed: &'static str, is_held| {
            let down = KeyDownEvent {
                keystroke: Keystroke::parse(typed).unwrap(),
                is_held,
                prefer_character_input: false,
            };
            let result = window.dispatch_event(PlatformInput::KeyDown(down), cx);
            settle(window, cx);
            !result.propagate
        };
        // Windows beeps for an Alt keystroke that nothing handled.
        assert!(is_handled("alt-s", false));
        assert!(is_handled("alt-s", true));
        assert!(!is_handled("alt-q", false));
        assert!(is_handled("alt-f", false));
    });
}

#[gpui_kit::test]
fn a_bar_alone_shows_its_keys_only_when_entered(cx: &mut TestAppContext) {
    let (window, _) = mount_page(cx, |_, _, _| vec![bar().into_any_element()]);
    on(cx, window, |window, cx| {
        hold_alt(window, true, cx);
        assert_eq!(underlines(window), 0);
        hold_alt(window, false, cx);
        assert!(is_focused(window, "file"));
        assert_eq!(underlines(window), 1);
    });
}

// --- checkboxes, radios and switches ---------------------------------------------

/// One of each choice control, logging what it asks for.
fn choices(log: &Log, checked: bool) -> Vec<AnyElement> {
    let logs = [(); 4].map(|_| log.clone());
    let [checkbox, mixed, radio, switch] = logs;
    vec![
        Checkbox::new("checkbox")
            .label("Match case")
            .access_key('c')
            .checked(checked)
            .on_change(move |state, _, _| checkbox.borrow_mut().push(format!("{state:?}")))
            .into_any_element(),
        Checkbox::new("mixed")
            .label("Mixed")
            .access_key('x')
            .indeterminate(true)
            .on_change(move |state, _, _| mixed.borrow_mut().push(format!("mixed {state:?}")))
            .into_any_element(),
        Radio::new("radio")
            .label("Upwards")
            .access_key('u')
            .checked(checked)
            .on_change(move |on, _, _| radio.borrow_mut().push(format!("radio {on}")))
            .into_any_element(),
        Switch::new("switch")
            .label("Wrap")
            .access_key('w')
            .checked(checked)
            .on_change(move |on, _, _| switch.borrow_mut().push(format!("switch {on}")))
            .into_any_element(),
    ]
}

#[gpui_kit::test]
fn the_key_changes_a_choice_as_a_click_does(cx: &mut TestAppContext) {
    for (checked, asked) in [
        (
            false,
            vec!["Checked", "mixed Checked", "radio true", "switch true"],
        ),
        // A chosen radio has nothing to ask for.
        (true, vec!["Unchecked", "mixed Checked", "switch false"]),
    ] {
        let (window, log) = mount_page(cx, move |log, _, _| choices(log, checked));
        on(cx, window, |window, cx| {
            for (typed, id) in [
                ("alt-c", "checkbox"),
                ("alt-x", "mixed"),
                ("alt-u", "radio"),
                ("alt-w", "switch"),
            ] {
                key(window, typed, cx);
                assert!(is_focused(window, id), "{id}");
            }
        });
        assert_eq!(taken(&log), asked);
        let nodes = announced(cx, window);
        for (id, keys) in [
            ("checkbox", "Alt+C"),
            ("radio", "Alt+U"),
            ("switch", "Alt+W"),
        ] {
            assert_eq!(shortcut_of(&nodes, id), keys);
        }
    }
}

#[gpui_kit::test]
fn a_radio_in_a_group_tells_the_group(cx: &mut TestAppContext) {
    let (window, log) = mount_page(cx, |log, _, _| {
        let log = log.clone();
        vec![
            RadioGroup::new("direction")
                .selected_index(0)
                .radio(Radio::new("up").label("Up").access_key('u'))
                .radio(Radio::new("down").label("Down").access_key('d'))
                .on_change(move |index, _, _| log.borrow_mut().push(index.to_string()))
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        key(window, "alt-d", cx);
        assert_eq!(taken(&log), ["1"]);
        key(window, "alt-u", cx);
        assert_eq!(taken(&log), [""; 0]);
        assert!(is_focused(window, "up"));
    });
}

#[gpui_kit::test]
fn choices_underline_their_key_when_required_and_not_when_disabled(cx: &mut TestAppContext) {
    let (window, log) = mount_page(cx, |log, _, _| {
        let page = |id: &'static str, disabled: bool| {
            let log = log.clone();
            Checkbox::new(id)
                .label("Agree")
                .access_key('g')
                .required(true)
                .disabled(disabled)
                .on_change(move |_, _, _| log.borrow_mut().push("agree".into()))
                .into_any_element()
        };
        vec![
            page("agree", false),
            page("agree-off", true),
            Switch::new("switch")
                .label("Wrap")
                .access_key('w')
                .required(true)
                .into_any_element(),
            Radio::new("off")
                .label("Off")
                .access_key('o')
                .disabled(true)
                .into_any_element(),
            Switch::new("switch-off")
                .label("Zoom")
                .access_key('z')
                .disabled(true)
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        let ids = ["agree", "switch"];
        let before = ids.map(|id| bounds_of(window, id));
        hold_alt(window, true, cx);
        assert_eq!(underlines(window), 2);
        assert_eq!(ids.map(|id| bounds_of(window, id)), before);
        hold_alt(window, false, cx);
        for typed in ["alt-o", "alt-z"] {
            key(window, typed, cx);
            assert!(is_focused(window, "document"), "{typed}");
        }
        // The disabled one of the two does not count.
        key(window, "alt-g", cx);
        assert_eq!(taken(&log), ["agree"]);
    });
}

// --- fields ----------------------------------------------------------------------

#[gpui_kit::test]
fn a_field_focuses_its_control_whichever_it_is(cx: &mut TestAppContext) {
    type Controls = Rc<RefCell<Option<Vec<(&'static str, FocusHandle)>>>>;
    let handles: Controls = Rc::default();
    let states: Rc<RefCell<Option<States>>> = Rc::default();
    let (window, _) = mount_page(cx, {
        let handles = handles.clone();
        move |_, window, cx| {
            let mut states = states.borrow_mut();
            let s = states.get_or_insert_with(|| States::new(window, cx));
            handles.borrow_mut().get_or_insert_with(|| s.handles(cx));
            let field = |label: &'static str| {
                Field::new(label, label).access_key(label.chars().next().unwrap())
            };
            vec![
                div()
                    .flex()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .w(px(280.))
                            .child(field("Input").control(Input::new(&s.input)))
                            .child(field("Combo").control(Combobox::new("c", &s.combobox)))
                            .child(field("Dropdown").control(Dropdown::new("d", &s.dropdown)))
                            .child(field("Select").control(Select::new("s", &s.select))),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .w(px(280.))
                            .child(field("Tags").control(TagPicker::new("t", &s.tags)))
                            .child(field("Pick").control(DatePicker::new("p", &s.date)))
                            .child(field("Font").control(FontPicker::new("f", &s.font))),
                    )
                    .into_any_element(),
            ]
        }
    });
    let handles = handles.borrow_mut().take().unwrap();
    on(cx, window, |window, cx| {
        for (typed, focus) in &handles {
            key(window, &format!("alt-{typed}"), cx);
            assert!(focus.is_focused(window), "alt-{typed}");
        }
        hold_alt(window, true, cx);
        assert_eq!(underlines(window), handles.len());
    });
}

struct States {
    input: Entity<InputState>,
    combobox: Entity<ComboboxState>,
    dropdown: Entity<DropdownState>,
    select: Entity<DropdownState>,
    tags: Entity<TagPickerState>,
    date: Entity<DatePickerState>,
    font: Entity<FontPickerState>,
}

impl States {
    fn new(window: &mut Window, cx: &mut App) -> Self {
        Self {
            input: cx.new(|cx| InputState::new(window, cx)),
            combobox: cx.new(|cx| ComboboxState::new(window, cx)),
            dropdown: cx.new(|cx| DropdownState::new(window, cx)),
            select: cx.new(|cx| DropdownState::new(window, cx)),
            tags: cx.new(|cx| TagPickerState::new(window, cx)),
            date: cx.new(|cx| DatePickerState::new(window, cx)),
            font: cx.new(|cx| FontPickerState::new(window, cx)),
        }
    }

    fn handles(&self, cx: &App) -> Vec<(&'static str, FocusHandle)> {
        vec![
            ("i", self.input.read(cx).focus_handle(cx)),
            ("c", self.combobox.read(cx).focus_handle(cx)),
            ("d", self.dropdown.read(cx).focus_handle(cx)),
            ("s", self.select.read(cx).focus_handle(cx)),
            ("t", self.tags.read(cx).focus_handle(cx)),
            ("p", self.date.read(cx).focus_handle(cx)),
            ("f", self.font.read(cx).focus_handle(cx)),
        ]
    }
}

#[gpui_kit::test]
fn a_field_focuses_the_first_stop_of_a_child_and_nothing_of_an_empty_one(cx: &mut TestAppContext) {
    let (window, log) = mount_page(cx, |log, _, _| {
        vec![
            Field::new("density", "Density")
                .access_key('d')
                .required(true)
                .child(
                    RadioGroup::new("group")
                        .radio(Radio::new("compact").label("Compact"))
                        .radio(Radio::new("roomy").label("Roomy")),
                )
                .into_any_element(),
            Field::new("empty", "Nothing")
                .access_key('n')
                .child("Text")
                .into_any_element(),
            Field::new("info", "Paper")
                .access_key('p')
                .info("For every page")
                .child(button(log, "paper", "Letter", 'l'))
                .into_any_element(),
            Field::new("off", "Off")
                .access_key('o')
                .disabled(true)
                .child(Button::new("inside-off").label("Off"))
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        hold_alt(window, true, cx);
        // Three labels and the button in the last of them.
        assert_eq!(underlines(window), 4);
        hold_alt(window, false, cx);
        key(window, "alt-d", cx);
        assert!(is_focused(window, "compact"));
        key(window, "alt-n", cx);
        key(window, "alt-o", cx);
        assert!(is_focused(window, "compact"));
        key(window, "alt-p", cx);
        assert!(is_focused(window, "paper"));
        assert_eq!(taken(&log), [""; 0], "the control is not activated");
    });
}

// --- menus ---------------------------------------------------------------------

/// Three items with an access key, the last with a submenu whose one item has
/// one too, and an item without.
fn commands() -> MenuList {
    MenuList::new()
        .entry(MenuItem::new("cut", "Cut").access_key('t'))
        .entry(
            MenuItem::new("paste", "Paste")
                .access_key('p')
                .disabled(true),
        )
        .entry(
            MenuItem::new("more", "More")
                .access_key('m')
                .submenu(MenuList::new().entry(MenuItem::new("all", "Select all").access_key('a'))),
        )
        .entry(MenuItem::new("plain", "Rename"))
}

/// A button (`"target"`) with a context menu, and a button (`"trigger"`) that
/// opens a menu, both of [`commands`].
fn mount_menus(cx: &mut TestAppContext) -> AnyWindowHandle {
    let (window, _) = mount_page(cx, |_, _, _| {
        vec![
            ContextMenu::new("context")
                .target(Button::new("target").label("Target"))
                .list(commands())
                .into_any_element(),
            Menu::new("menu")
                .trigger(Button::new("trigger").label("Trigger"))
                .list(commands())
                .into_any_element(),
        ]
    });
    window
}

fn is_menu_open(window: &Window) -> bool {
    window.try_find(menu_part::SURFACE).is_some()
}

/// Tabs from the page's start to `id`.
fn tab_to(window: &mut Window, id: &'static str, cx: &mut App) {
    for _ in 0..4 {
        if is_focused(window, id) {
            return;
        }
        key(window, "tab", cx);
    }
    panic!("Tab reaches {id}");
}

#[gpui_kit::test]
fn a_context_menu_the_keyboard_opened_underlines_its_keys(cx: &mut TestAppContext) {
    let window = mount_menus(cx);
    on(cx, window, |window, cx| {
        for opener in ["shift-f10", "menu"] {
            tab_to(window, "target", cx);
            assert_eq!(underlines(window), 0);
            key(window, opener, cx);
            assert!(is_menu_open(window), "{opener}");
            assert_eq!(underlines(window), 3, "{opener}");
            // Its submenu does too, and the pointer over the menu hides none.
            key(window, "m", cx);
            assert!(window.try_find("all").is_some());
            assert_eq!(underlines(window), 4, "{opener}");
            window.hover("all", cx);
            settle(window, cx);
            assert_eq!(underlines(window), 4, "{opener}");
            key(window, "escape", cx);
            key(window, "escape", cx);
            assert!(!is_menu_open(window));
            assert_eq!(underlines(window), 0);
        }
        // A right press while it is open opens it again, by the pointer.
        key(window, "shift-f10", cx);
        assert_eq!(underlines(window), 3);
        let target = bounds_of(window, "target");
        window.pointer_down(target.center(), gpui_kit::MouseButton::Right, cx);
        window.pointer_up(target.center(), gpui_kit::MouseButton::Right, cx);
        settle(window, cx);
        assert!(is_menu_open(window));
        assert_eq!(underlines(window), 0);
        // The keyboard in a menu the pointer opened shows none.
        key(window, "m", cx);
        assert!(window.try_find("all").is_some());
        assert_eq!(underlines(window), 0);
    });
}

#[gpui_kit::test]
fn a_menu_button_underlines_the_keys_of_a_menu_a_key_opened(cx: &mut TestAppContext) {
    let window = mount_menus(cx);
    on(cx, window, |window, cx| {
        for opener in ["enter", "space", "down"] {
            tab_to(window, "trigger", cx);
            key(window, opener, cx);
            assert!(is_menu_open(window), "{opener}");
            assert_eq!(underlines(window), 3, "{opener}");
            key(window, "escape", cx);
            window.click("trigger", cx);
            settle(window, cx);
            assert!(is_menu_open(window));
            assert_eq!(underlines(window), 0, "a click after {opener}");
            key(window, "escape", cx);
            assert!(!is_menu_open(window));
        }
    });
    // The setting shows them whatever opened the menu.
    cx.update(|cx| change_always_show_access_keys(true, cx));
    on(cx, window, |window, cx| {
        window.click("trigger", cx);
        settle(window, cx);
        assert_eq!(underlines(window), 3);
    });
}

#[gpui_kit::test]
fn a_menu_underlines_no_keys_on_macos_but_a_menu_bars(cx: &mut TestAppContext) {
    let window = mount_menus(cx);
    set_os(cx, OperatingSystem::Mac);
    on(cx, window, |window, cx| {
        tab_to(window, "target", cx);
        key(window, "shift-f10", cx);
        assert!(is_menu_open(window));
        assert_eq!(underlines(window), 0);
        key(window, "escape", cx);
        tab_to(window, "trigger", cx);
        key(window, "enter", cx);
        assert!(is_menu_open(window));
        assert_eq!(underlines(window), 0);
        // The letters work all the same.
        key(window, "m", cx);
        assert!(window.try_find("all").is_some());
    });
    let (window, _) = mount_page(cx, |_, _, _| vec![bar().into_any_element()]);
    set_os(cx, OperatingSystem::Mac);
    on(cx, window, |window, cx| {
        key(window, "f10", cx);
        key(window, "down", cx);
        assert!(is_file_open(window));
        assert_eq!(underlines(window), 3);
    });
}

#[gpui_kit::test]
fn an_item_prefers_its_capital_and_a_key_in_brackets_to_its_first_letter(cx: &mut TestAppContext) {
    // Each label starts with the letter in the other place it could be.
    const LABELS: [(&str, &str, char); 3] = [
        ("capital", "all All", 'A'),
        ("brackets", "Fax (F)", 'F'),
        ("wide", "Fax（F）…", 'f'),
    ];
    let (window, _) = mount_page(cx, |_, _, _| {
        let items = LABELS.map(|(id, label, key)| MenuItem::new(id, label).access_key(key));
        vec![
            Menu::new("menu")
                .trigger(Button::new("trigger").label("Trigger"))
                .entries(items)
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        tab_to(window, "trigger", cx);
        key(window, "enter", cx);
        let scale = window.scale_factor();
        let marks = window.painted_underlines();
        assert_eq!(marks.len(), LABELS.len());
        for (id, _, _) in LABELS {
            let content = window.within(id).find(menu_part::CONTENT).bounds();
            let mark = marks
                .iter()
                .map(|mark| mark.bounds.origin.map(|v| px(v.as_f32() / scale)))
                .find(|at| content.contains(at))
                .unwrap_or_else(|| panic!("{id} underlines its key"));
            assert!(mark.x - content.left() > px(16.), "{id}: {mark:?}");
        }
    });
}

// --- always shown ------------------------------------------------------------------

#[gpui_kit::test]
fn the_keys_can_show_all_the_time_in_every_window(cx: &mut TestAppContext) {
    let page = |log: &Log, _: &mut Window, _: &mut App| {
        vec![
            bar().into_any_element(),
            button(log, "save", "Save", 's').into_any_element(),
        ]
    };
    let (first, _) = mount_page(cx, page);
    let (second, _) = mount_page(cx, page);
    cx.update(|cx| {
        assert!(!always_show_access_keys(cx));
        change_always_show_access_keys(true, cx);
        assert!(always_show_access_keys(cx));
    });
    for window in [first, second] {
        on(cx, window, |window, cx| {
            // Alt held and let go changes nothing; nor does focus.
            for _ in 0..2 {
                window.render_frame(cx);
                assert_eq!(underlines(window), 2);
                tap_alt(window, cx);
                tap_alt(window, cx);
                window.blur(cx);
            }
            // An open menu's items show theirs, opened by the pointer too.
            window.click("file", cx);
            settle(window, cx);
            assert!(is_file_open(window));
            assert_eq!(underlines(window), 4);
            key(window, "escape", cx);
            key(window, "escape", cx);
        });
    }
    cx.update(|cx| change_always_show_access_keys(false, cx));
    on(cx, first, |window, cx| {
        settle(window, cx);
        assert_eq!(underlines(window), 0);
    });
    set_os(cx, OperatingSystem::Mac);
    cx.update(|cx| {
        change_always_show_access_keys(true, cx);
        assert!(!always_show_access_keys(cx));
    });
}

#[gpui_kit::test]
fn only_the_visible_button_answers(cx: &mut TestAppContext) {
    let (window, log) = mount_page(cx, |log, _, _| {
        vec![
            div()
                .hidden()
                .child(button(log, "hidden", "Save", 's'))
                .into_any_element(),
            div()
                .size(px(20.))
                .overflow_hidden()
                .child(button(log, "clipped", "Save", 's').absolute().left(px(40.)))
                .into_any_element(),
            button(log, "save", "Save", 's').into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        key(window, "alt-s", cx);
        assert_eq!(taken(&log), ["save"]);
    });
}

// --- scrolling to the control ------------------------------------------------

/// Where the rows of a scroll region are.
#[derive(Clone, Copy, Debug)]
enum Region {
    Page,
    Dialog,
    Drawer,
    /// A region of the application's own, inside a dialog.
    Nested,
    /// A dialog that has all the rows in one child, taller than its body.
    Tall,
}

impl Region {
    /// The element that scrolls.
    fn id(self) -> &'static str {
        match self {
            Self::Page => "page",
            Self::Dialog | Self::Tall => fluent_components::dialog::part::CONTENT,
            Self::Drawer => fluent_components::drawer::part::BODY,
            Self::Nested => "options",
        }
    }
}

/// Mounts thirty rows in `region`. The one in the middle is what `row` makes.
fn mount_rows(
    cx: &mut TestAppContext,
    region: Region,
    row: impl Fn(&Log, &mut Window, &mut App) -> Vec<AnyElement> + 'static,
) -> (AnyWindowHandle, Log) {
    let (dialog, scroll) = (DialogHandle::new(true), ScrollHandle::new());
    let (window, log) = mount_page(cx, move |log, window, cx| {
        let filler = |from: usize| {
            (from..from + 15).map(|i| {
                Checkbox::new(("filler", i))
                    .label(format!("Row {i}"))
                    .into_any_element()
            })
        };
        let rows = filler(0).chain(row(log, window, cx)).chain(filler(15));
        vec![match region {
            Region::Page => div()
                .w(px(600.))
                .h(px(300.))
                .flex()
                .flex_col()
                .child(Page::new("page").title("Settings").children(rows))
                .into_any_element(),
            Region::Dialog => Dialog::new("settings", &dialog)
                .title("Settings")
                .children(rows)
                .into_any_element(),
            Region::Tall => Dialog::new("settings", &dialog)
                .title("Settings")
                .child(div().flex().flex_col().children(rows))
                .into_any_element(),
            Region::Drawer => Drawer::new("settings")
                .open(true)
                .title("Settings")
                .children(rows)
                .into_any_element(),
            Region::Nested => {
                let options = div()
                    .id("options")
                    .test_support()
                    .h(px(120.))
                    .overflow_y_scroll()
                    .track_scroll(&scroll)
                    .children(rows.map(KeptInView::new));
                Dialog::new("settings", &dialog)
                    .title("Settings")
                    .child(reveal_tab_focus(options, &scroll))
                    .into_any_element()
            }
        }]
    });
    on(cx, window, settle);
    (window, log)
}

/// Scrolls `region` so that its bottom edge is `shown` below the top of `id`.
fn scroll_to_edge(
    window: &mut Window,
    cx: &mut App,
    region: Region,
    id: &'static str,
    shown: Pixels,
) {
    let bottom = bounds_of(window, region.id()).bottom();
    let shift = bottom - shown - bounds_of(window, id).top();
    window.scroll(region.id(), ScrollDelta::Pixels(point(px(0.), shift)), cx);
    settle(window, cx);
    let top = bounds_of(window, id).top();
    assert!(
        (bottom - shown - top).abs() <= px(1.),
        "{region:?}: {id} at {top:?}, not {shown:?} above {bottom:?}"
    );
}

/// Scrolls `region` so that the top of `id` is cut off.
fn cut_off_the_top(window: &mut Window, cx: &mut App, region: Region, id: &'static str) {
    let top = bounds_of(window, region.id()).top();
    let shift = top - px(8.) - bounds_of(window, id).top();
    window.scroll(region.id(), ScrollDelta::Pixels(point(px(0.), shift)), cx);
    settle(window, cx);
    assert!(!is_in_view(window, region, id), "{region:?}");
}

fn is_in_view(window: &Window, region: Region, id: &'static str) -> bool {
    let (outer, inner) = (bounds_of(window, region.id()), bounds_of(window, id));
    inner.top() >= outer.top() && inner.bottom() <= outer.bottom()
}

fn send_key(window: &mut Window, keystroke: &'static str, is_held: bool, cx: &mut App) {
    let event = KeyDownEvent {
        keystroke: Keystroke::parse(keystroke).unwrap(),
        is_held,
        prefer_character_input: false,
    };
    window.dispatch_event(event.to_platform_input(), cx);
    settle(window, cx);
}

fn release(window: &mut Window, keystroke: &'static str, cx: &mut App) {
    let event = KeyUpEvent {
        keystroke: Keystroke::parse(keystroke).unwrap(),
    };
    window.dispatch_event(event.to_platform_input(), cx);
    settle(window, cx);
}

fn save_row(log: &Log, _: &mut Window, _: &mut App) -> Vec<AnyElement> {
    vec![button(log, "save", "Save", 's').into_any_element()]
}

#[gpui_kit::test]
fn the_key_scrolls_to_the_control_it_focuses(cx: &mut TestAppContext) {
    for region in [Region::Page, Region::Dialog, Region::Drawer, Region::Nested] {
        for scale in [1., 2.] {
            let (window, log) = mount_rows(cx, region, save_row);
            cx.update(|cx| {
                fluent_theme::FluentTheme::update(|theme| theme.set_text_scale(scale), cx)
            });
            on(cx, window, |window, cx| {
                settle(window, cx);
                scroll_to_edge(window, cx, region, "save", px(8.));
                key(window, "alt-s", cx);
                assert!(is_focused(window, "save"), "{region:?}");
                assert!(is_in_view(window, region, "save"), "{region:?} {scale}x");

                cut_off_the_top(window, cx, region, "save");
                key(window, "alt-s", cx);
                assert!(is_in_view(window, region, "save"), "{region:?} {scale}x");
                assert_eq!(taken(&log), ["save", "save"], "{region:?}");

                // In view already, it stays where it is.
                let before = bounds_of(window, "save");
                key(window, "alt-s", cx);
                assert_eq!(bounds_of(window, "save"), before, "{region:?}");
            });
        }
    }
}

#[gpui_kit::test]
fn the_key_keeps_a_control_of_a_tall_part_in_view(cx: &mut TestAppContext) {
    let (window, log) = mount_rows(cx, Region::Tall, save_row);
    on(cx, window, |window, cx| {
        // Well inside the body, it stays where it is.
        scroll_to_edge(window, cx, Region::Tall, "save", px(100.));
        assert!(is_in_view(window, Region::Tall, "save"));
        let before = bounds_of(window, "save");
        key(window, "alt-s", cx);
        assert!(is_focused(window, "save"));
        assert_eq!(bounds_of(window, "save"), before);

        // Cut off at either edge, it comes into view itself.
        scroll_to_edge(window, cx, Region::Tall, "save", px(8.));
        key(window, "alt-s", cx);
        assert!(is_in_view(window, Region::Tall, "save"), "at the bottom");
        cut_off_the_top(window, cx, Region::Tall, "save");
        key(window, "alt-s", cx);
        assert!(is_in_view(window, Region::Tall, "save"), "at the top");
        assert_eq!(taken(&log), ["save"; 3]);
    });
}

#[gpui_kit::test]
fn the_key_scrolls_to_a_fields_control(cx: &mut TestAppContext) {
    for region in [Region::Page, Region::Dialog, Region::Nested] {
        let state: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
        let (window, _) = mount_rows(cx, region, {
            let state = state.clone();
            move |_, window, cx| {
                let input = window.use_keyed_state("text", cx, InputState::new);
                *state.borrow_mut() = Some(input.clone());
                vec![
                    Field::new("field", "Name")
                        .access_key('n')
                        .child(div().id("holder").test_support().child(Input::new(&input)))
                        .into_any_element(),
                ]
            }
        });
        let input = state.borrow().clone().unwrap();
        on(cx, window, |window, cx| {
            scroll_to_edge(window, cx, region, "holder", px(8.));
            key(window, "alt-n", cx);
            assert!(
                input.read(cx).focus_handle(cx).is_focused(window),
                "{region:?}"
            );
            assert!(is_in_view(window, region, "holder"), "{region:?}");
        });
    }
}

#[gpui_kit::test]
fn a_shared_key_scrolls_to_each_control_and_presses_none(cx: &mut TestAppContext) {
    for region in [Region::Dialog, Region::Nested] {
        let (window, log) = mount_rows(cx, region, |log, _, _| {
            vec![
                button(log, "first", "Save", 's').into_any_element(),
                button(log, "second", "Send", 's').into_any_element(),
            ]
        });
        on(cx, window, |window, cx| {
            scroll_to_edge(window, cx, region, "second", px(8.));
            let first = bounds_of(window, "first");
            key(window, "alt-s", cx);
            assert!(is_focused(window, "first"));
            assert_eq!(bounds_of(window, "first"), first);
            key(window, "alt-s", cx);
            assert!(is_focused(window, "second"));
            assert!(is_in_view(window, region, "second"), "{region:?}");
            cut_off_the_top(window, cx, region, "first");
            key(window, "alt-s", cx);
            assert!(is_focused(window, "first"));
            assert!(is_in_view(window, region, "first"), "{region:?}");
            assert_eq!(taken(&log), [""; 0]);
        });
    }
}

#[gpui_kit::test]
fn the_key_scrolls_however_it_is_held_and_released(cx: &mut TestAppContext) {
    let (window, log) = mount_rows(cx, Region::Dialog, save_row);
    on(cx, window, |window, cx| {
        // Alt first, then the letter.
        scroll_to_edge(window, cx, Region::Dialog, "save", px(8.));
        hold_alt(window, true, cx);
        send_key(window, "alt-s", false, cx);
        hold_alt(window, false, cx);
        release(window, "s", cx);
        assert!(is_in_view(window, Region::Dialog, "save"));

        // Held until it repeats.
        scroll_to_edge(window, cx, Region::Dialog, "save", px(8.));
        send_key(window, "alt-s", false, cx);
        send_key(window, "alt-s", true, cx);
        send_key(window, "alt-s", true, cx);
        release(window, "alt-s", cx);
        assert!(is_in_view(window, Region::Dialog, "save"));
        assert_eq!(taken(&log), ["save", "save"]);
    });
}

#[gpui_kit::test]
fn the_key_does_not_scroll_once_something_else_is_done(cx: &mut TestAppContext) {
    let (window, _) = mount_rows(cx, Region::Dialog, save_row);
    let doings: [fn(&mut Window, &mut App); 3] = [
        |window, cx| window.click("save", cx),
        |window, cx| send_key(window, "alt-x", false, cx),
        |window, cx| {
            window.focus_next(cx);
            settle(window, cx);
        },
    ];
    for (which, doing) in doings.into_iter().enumerate() {
        on(cx, window, |window, cx| {
            scroll_to_edge(window, cx, Region::Dialog, "save", px(8.));
            send_key(window, "alt-s", false, cx);
            let before = bounds_of(window, "save");
            doing(window, cx);
            release(window, "alt-s", cx);
            assert_eq!(bounds_of(window, "save"), before, "{which}");
        });
    }
    // Nor after the release went to another window.
    on(cx, window, |window, cx| {
        scroll_to_edge(window, cx, Region::Dialog, "save", px(8.));
        send_key(window, "alt-s", false, cx);
    });
    let before = on(cx, window, |window, _| bounds_of(window, "save"));
    gpui_kit::VisualTestContext::from_window(window, cx).deactivate_window();
    activate(cx, window);
    on(cx, window, |window, cx| {
        settle(window, cx);
        release(window, "alt-s", cx);
        assert_eq!(bounds_of(window, "save"), before);
    });
}

// --- a control out of view ---------------------------------------------------

/// Scrolls `region` so that `id` is out of view altogether, over its top or
/// under its bottom.
fn scroll_out(
    window: &mut Window,
    cx: &mut App,
    region: Region,
    id: &'static str,
    over_the_top: bool,
) {
    let (outer, inner) = (bounds_of(window, region.id()), bounds_of(window, id));
    let shift = match over_the_top {
        true => outer.top() - px(20.) - inner.bottom(),
        false => outer.bottom() + px(20.) - inner.top(),
    };
    window.scroll(region.id(), ScrollDelta::Pixels(point(px(0.), shift)), cx);
    settle(window, cx);
    assert!(is_out_of_view(window, region, id), "{region:?}: {id}");
}

fn is_out_of_view(window: &Window, region: Region, id: &'static str) -> bool {
    let (outer, inner) = (bounds_of(window, region.id()), bounds_of(window, id));
    inner.bottom() <= outer.top() || inner.top() >= outer.bottom()
}

/// Presses `keystroke` and draws the frames it takes, as a held key does.
fn press(cx: &mut TestAppContext, window: AnyWindowHandle, keystroke: &'static str) {
    on(cx, window, |window, cx| {
        send_key(window, keystroke, false, cx)
    });
    cx.run_until_parked();
    on(cx, window, settle);
}

fn fillers(from: usize, count: usize) -> impl Iterator<Item = AnyElement> {
    (from..from + count).map(|i| {
        Checkbox::new(("more", i))
            .label(format!("More {i}"))
            .into_any_element()
    })
}

#[gpui_kit::test]
fn the_key_brings_a_control_into_view_and_presses_it_once(cx: &mut TestAppContext) {
    for region in [
        Region::Page,
        Region::Dialog,
        Region::Drawer,
        Region::Nested,
        Region::Tall,
    ] {
        for scale in [1., 2.] {
            let (window, log) = mount_rows(cx, region, save_row);
            cx.update(|cx| {
                fluent_theme::FluentTheme::update(|theme| theme.set_text_scale(scale), cx)
            });
            on(cx, window, settle);
            for over_the_top in [false, true] {
                let case = format!("{region:?} at {scale}x, over the top: {over_the_top}");
                on(cx, window, |window, cx| {
                    window.blur(cx);
                    scroll_out(window, cx, region, "save", over_the_top);
                });
                press(cx, window, "alt-s");
                let shown = on(cx, window, |window, _| {
                    assert!(is_focused(window, "save"), "{case}");
                    assert!(is_in_view(window, region, "save"), "{case}");
                    bounds_of(window, "save")
                });
                assert_eq!(taken(&log), ["save"], "{case}");
                // The release has nothing left to do.
                on(cx, window, |window, cx| release(window, "alt-s", cx));
                on(cx, window, |window, _| {
                    assert_eq!(bounds_of(window, "save"), shown, "{case}");
                });
                assert_eq!(taken(&log), [""; 0], "{case}");
            }
        }
    }
}

#[gpui_kit::test]
fn the_key_brings_a_region_inside_a_region_into_view(cx: &mut TestAppContext) {
    for is_tall in [false, true] {
        let (dialog, scroll) = (DialogHandle::new(true), ScrollHandle::new());
        let (window, log) = mount_page(cx, move |log, _, _| {
            let rows = fillers(0, 6)
                .chain([button(log, "save", "Save", 's').into_any_element()])
                .chain(fillers(6, 6));
            let options = div()
                .id("options")
                .test_support()
                .h(px(100.))
                .overflow_y_scroll()
                .track_scroll(&scroll)
                .children(rows.map(KeptInView::new));
            let options = reveal_tab_focus(options, &scroll).into_any_element();
            let all = fillers(20, 15).chain([options]).chain(fillers(40, 15));
            let dialog = Dialog::new("settings", &dialog).title("Settings");
            vec![
                match is_tall {
                    true => dialog.child(div().flex().flex_col().children(all)),
                    false => dialog.children(all),
                }
                .into_any_element(),
            ]
        });
        on(cx, window, |window, cx| {
            settle(window, cx);
            assert!(is_out_of_view(window, Region::Dialog, "options"));
            assert!(is_out_of_view(window, Region::Nested, "save"));
        });
        press(cx, window, "alt-s");
        on(cx, window, |window, _| {
            assert!(is_focused(window, "save"));
            assert!(is_in_view(window, Region::Nested, "save"));
            assert!(
                is_in_view(window, Region::Dialog, "save"),
                "tall: {is_tall}"
            );
        });
        assert_eq!(taken(&log), ["save"]);
    }
}

#[gpui_kit::test]
fn a_control_out_of_view_is_pressed_once_however_the_keys_go(cx: &mut TestAppContext) {
    // Each without letting the key finish in between: it does so with the next
    // event, or after the last.
    type Keys = fn(&mut Window, &mut App);
    let ways: [(&str, Keys); 4] = [
        ("held", |window, cx| {
            for is_held in [false, true, true] {
                send_key(window, "alt-s", is_held, cx);
            }
            release(window, "alt-s", cx);
        }),
        ("Alt released first", |window, cx| {
            hold_alt(window, true, cx);
            send_key(window, "alt-s", false, cx);
            hold_alt(window, false, cx);
            release(window, "s", cx);
        }),
        ("up before the draw", |window, cx| {
            let keystroke = Keystroke::parse("alt-s").unwrap();
            let down = KeyDownEvent {
                keystroke: keystroke.clone(),
                is_held: false,
                prefer_character_input: false,
            };
            window.dispatch_event(down.to_platform_input(), cx);
            window.dispatch_event(KeyUpEvent { keystroke }.to_platform_input(), cx);
        }),
        ("another key", |window, cx| {
            send_key(window, "alt-s", false, cx);
            send_key(window, "alt-x", false, cx);
        }),
    ];
    for (which, way) in ways {
        let (window, log) = mount_rows(cx, Region::Dialog, save_row);
        on(cx, window, |window, cx| {
            scroll_out(window, cx, Region::Dialog, "save", false);
            way(window, cx);
        });
        cx.run_until_parked();
        on(cx, window, |window, cx| {
            settle(window, cx);
            assert!(is_focused(window, "save"), "{which}");
            assert!(is_in_view(window, Region::Dialog, "save"), "{which}");
        });
        assert_eq!(taken(&log), ["save"], "{which}");
    }
}

#[gpui_kit::test]
fn the_next_key_comes_after_the_one_that_scrolls(cx: &mut TestAppContext) {
    let (window, log) = mount_page(cx, |log, _, _| {
        let rows = fillers(0, 15).chain([button(log, "save", "Save", 's').into_any_element()]);
        vec![
            button(log, "other", "Other", 'o').into_any_element(),
            div()
                .h(px(300.))
                .flex()
                .flex_col()
                .child(Page::new("page").title("Settings").children(rows))
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        send_key(window, "alt-s", false, cx);
        send_key(window, "alt-o", false, cx);
        assert_eq!(taken(&log), ["save", "other"]);
        assert!(is_focused(window, "other"));
    });
    cx.run_until_parked();
    assert_eq!(taken(&log), [""; 0]);
}

#[gpui_kit::test]
fn a_control_that_scrolling_does_not_show_is_left_alone(cx: &mut TestAppContext) {
    type Hide = fn(Button) -> gpui_kit::Div;
    let ways: [(&str, Hide); 2] = [
        ("no height", |button| {
            div().h_0().overflow_hidden().child(button)
        }),
        ("cut off sideways", |button| {
            div()
                .relative()
                .size(px(20.))
                .overflow_hidden()
                .child(button.absolute().left(px(40.)))
        }),
    ];
    for (which, hide) in ways {
        for has_other in [false, true] {
            let case = format!("{which}, with another: {has_other}");
            let (window, log) = mount_rows(cx, Region::Page, move |log, _, _| {
                let hidden = hide(button(log, "hidden", "Save", 's')).into_any_element();
                let other = has_other.then(|| button(log, "other", "Send", 's').into_any_element());
                [hidden].into_iter().chain(other).collect()
            });
            let before = on(cx, window, |window, _| {
                assert!(is_out_of_view(window, Region::Page, "hidden"), "{case}");
                bounds_of(window, "hidden")
            });
            press(cx, window, "alt-s");
            on(cx, window, |window, _| {
                assert!(!is_focused(window, "hidden"), "{case}");
                if has_other {
                    assert!(is_focused(window, "other"), "{case}");
                    assert!(is_in_view(window, Region::Page, "other"), "{case}");
                } else {
                    assert!(is_focused(window, "document"), "{case}");
                    assert_eq!(bounds_of(window, "hidden"), before, "{case}");
                }
            });
            let pressed = taken(&log);
            assert!(!pressed.contains(&"hidden".to_string()), "{case}");
        }
    }
}

#[gpui_kit::test]
fn the_menu_bar_comes_before_a_control_out_of_view(cx: &mut TestAppContext) {
    let (window, log) = mount_page(cx, |log, _, _| {
        let rows = fillers(0, 15).chain([button(log, "find", "Find", 'f').into_any_element()]);
        vec![
            bar().into_any_element(),
            div()
                .h(px(300.))
                .flex()
                .flex_col()
                .child(Page::new("page").title("Settings").children(rows))
                .into_any_element(),
        ]
    });
    let before = on(cx, window, |window, _| {
        assert!(is_out_of_view(window, Region::Page, "find"));
        bounds_of(window, "find")
    });
    press(cx, window, "alt-f");
    on(cx, window, |window, _| {
        assert!(is_file_open(window));
        assert_eq!(bounds_of(window, "find"), before);
    });
    assert_eq!(taken(&log), [""; 0]);
}

#[gpui_kit::test]
fn controls_that_share_a_key_take_turns_out_of_view_too(cx: &mut TestAppContext) {
    for (first_in_view, up_at_once) in [(false, false), (true, false), (true, true)] {
        let (window, log) = mount_rows(cx, Region::Page, |log, _, _| {
            let first = button(log, "first", "Save", 's').into_any_element();
            let second = button(log, "second", "Send", 's').into_any_element();
            let apart = fillers(0, 12);
            [first].into_iter().chain(apart).chain([second]).collect()
        });
        on(cx, window, |window, cx| {
            if first_in_view {
                scroll_to_edge(window, cx, Region::Page, "first", px(60.));
            } else {
                assert!(is_out_of_view(window, Region::Page, "first"));
            }
            assert!(is_out_of_view(window, Region::Page, "second"));
        });
        for id in ["first", "second", "first", "second"] {
            on(cx, window, |window, cx| {
                send_key(window, "alt-s", false, cx);
                // Before the key is done, it does not bring back the control
                // that the last press focused.
                if up_at_once {
                    release(window, "alt-s", cx);
                }
            });
            on(cx, window, |window, cx| {
                settle(window, cx);
                let case = format!("{id}, first in view: {first_in_view}, {up_at_once}");
                assert!(is_focused(window, id), "{case}");
                assert!(is_in_view(window, Region::Page, id), "{case}");
                release(window, "alt-s", cx);
            });
        }
        assert_eq!(taken(&log), [""; 0]);
    }
}

#[gpui_kit::test]
fn a_modal_dialog_hides_what_is_out_of_view_on_the_page(cx: &mut TestAppContext) {
    for opens_late in [false, true] {
        let dialog = DialogHandle::new(false);
        let (window, log) = mount_page(cx, {
            let dialog = dialog.clone();
            move |log, _, _| {
                let rows =
                    fillers(0, 15).chain([button(log, "save", "Save", 's').into_any_element()]);
                vec![
                    div()
                        .h(px(300.))
                        .flex()
                        .flex_col()
                        .child(Page::new("page").title("Settings").children(rows))
                        .into_any_element(),
                    Dialog::new("dialog", &dialog)
                        .title("Send")
                        .action(button(log, "forward", "Forward", 'f'))
                        .into_any_element(),
                ]
            }
        });
        let before = on(cx, window, |window, _| bounds_of(window, "save"));
        if opens_late {
            on(cx, window, |window, cx| {
                // Not drawn yet: only the scroll offset has changed.
                let keystroke = Keystroke::parse("alt-s").unwrap();
                window.dispatch_keystroke(keystroke, cx);
                dialog.open(window, cx);
            });
        } else {
            on(cx, window, |window, cx| dialog.open(window, cx));
            on(cx, window, settle);
            press(cx, window, "alt-s");
        }
        cx.run_until_parked();
        on(cx, window, |window, cx| {
            settle(window, cx);
            assert!(!is_focused(window, "save"), "opens late: {opens_late}");
            assert_eq!(
                bounds_of(window, "save"),
                before,
                "opens late: {opens_late}"
            );
            assert!(window.try_find("forward").is_some());
        });
        assert_eq!(taken(&log), [""; 0], "opens late: {opens_late}");
    }
}

/// A view with a page of its own, or with a row of one.
struct CachedRows {
    log: Log,
    has_page: bool,
}

impl Render for CachedRows {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let save = button(&self.log, "save", "Save", 's').into_any_element();
        if self.has_page {
            let rows = fillers(0, 15).chain([save]).chain(fillers(20, 5));
            div()
                .size_full()
                .child(Page::new("page").title("Settings").children(rows))
        } else {
            div().child(save)
        }
    }
}

#[gpui_kit::test]
fn the_key_reaches_out_of_view_through_a_cached_view(cx: &mut TestAppContext) {
    for has_page in [false, true] {
        let view = cx.new(|_| CachedRows {
            log: Rc::default(),
            has_page,
        });
        let (window, _) = mount_page(cx, {
            let view = view.clone();
            move |_, _, _| {
                let cached = |height| {
                    let style = StyleRefinement::default().w(px(400.)).h(px(height));
                    gpui_kit::AnyView::from(view.clone())
                        .cached(style)
                        .into_any_element()
                };
                let page = div().h(px(300.)).flex().flex_col();
                vec![
                    if has_page {
                        page.child(cached(300.))
                    } else {
                        let rows = fillers(0, 15).chain([cached(40.)]).chain(fillers(20, 5));
                        page.child(Page::new("page").title("Settings").children(rows))
                    }
                    .into_any_element(),
                ]
            }
        });
        let log = cx.read(|cx| view.read(cx).log.clone());
        on(cx, window, |window, cx| {
            // Not `render_frame`, which draws every view afresh.
            window.draw(cx).clear(cx);
            window.draw(cx).clear(cx);
            assert!(is_out_of_view(window, Region::Page, "save"));
            window.dispatch_keystroke(Keystroke::parse("alt-s").unwrap(), cx);
        });
        cx.run_until_parked();
        on(cx, window, |window, _| {
            assert!(is_focused(window, "save"), "page in the view: {has_page}");
            assert!(is_in_view(window, Region::Page, "save"));
        });
        assert_eq!(taken(&log), ["save"], "page in the view: {has_page}");
    }
}

#[gpui_kit::test]
fn a_field_answers_with_only_its_label_or_only_its_control_in_view(cx: &mut TestAppContext) {
    for only_label in [true, false] {
        let state: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
        let (window, _) = mount_rows(cx, Region::Dialog, {
            let state = state.clone();
            move |_, window, cx| {
                let input = window.use_keyed_state("text", cx, InputState::new);
                *state.borrow_mut() = Some(input.clone());
                vec![
                    Field::new("named", "Name")
                        .access_key('n')
                        .child(div().id("holder").test_support().child(Input::new(&input)))
                        .into_any_element(),
                ]
            }
        });
        let input = state.borrow().clone().unwrap();
        on(cx, window, |window, cx| {
            let region = Region::Dialog;
            if only_label {
                scroll_to_edge(window, cx, region, "holder", px(-2.));
                assert!(is_out_of_view(window, region, "holder"));
                let body = bounds_of(window, region.id());
                assert!(bounds_of(window, "named").top() < body.bottom());
            } else {
                let top = bounds_of(window, region.id()).top();
                let shift = top + px(1.) - bounds_of(window, "holder").top();
                window.scroll(region.id(), ScrollDelta::Pixels(point(px(0.), shift)), cx);
                settle(window, cx);
                assert!(is_in_view(window, region, "holder"));
            }
        });
        press(cx, window, "alt-n");
        on(cx, window, |window, cx| {
            assert!(
                input.read(cx).focus_handle(cx).is_focused(window),
                "only the label: {only_label}"
            );
            assert!(is_in_view(window, Region::Dialog, "holder"));
        });
    }
}

/// A list that makes its rows as they are scrolled to. The one after the four
/// that fit has the key S.
struct Virtual {
    log: Log,
    scroll: VirtualListScrollHandle,
}

impl Render for Virtual {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let sizes = Rc::new(vec![gpui_kit::size(px(200.), px(40.)); 50]);
        let list = VirtualList::vertical(
            "list",
            cx.entity(),
            sizes,
            &self.scroll,
            |this: &mut Self, range, _: &mut Window, _: &mut Context<Self>| {
                range
                    .map(|row| match row {
                        4 => div().child(button(&this.log, "save", "Save", 's')),
                        _ => div().child(Button::new(("row", row)).label("Row")),
                    })
                    .collect::<Vec<_>>()
            },
        );
        div().w(px(200.)).h(px(160.)).child(list)
    }
}

#[gpui_kit::test]
fn a_row_that_a_virtual_list_cuts_off_is_not_pressed(cx: &mut TestAppContext) {
    let log: Log = Rc::default();
    let list = cx.new(|_| Virtual {
        log: log.clone(),
        scroll: VirtualListScrollHandle::new(),
    });
    let (window, _) = mount_rows(cx, Region::Page, move |_, _, _| {
        vec![list.clone().into_any_element()]
    });
    let before = on(cx, window, |window, cx| {
        settle(window, cx);
        let list = bounds_of(window, "list");
        assert!(list.top() > bounds_of(window, "page").bottom());
        // The row is drawn, past the end of the list.
        assert!(bounds_of(window, "save").top() >= list.bottom());
        list
    });
    press(cx, window, "alt-s");
    on(cx, window, |window, _| {
        assert_eq!(bounds_of(window, "list"), before);
        assert!(is_focused(window, "document"));
    });
    assert_eq!(taken(&log), [""; 0]);
}

#[gpui_kit::test]
fn a_button_out_of_view_that_leaves_focus_alone_is_pressed(cx: &mut TestAppContext) {
    let (window, log) = mount_rows(cx, Region::Page, |log, _, _| {
        vec![
            button(log, "save", "Save", 's')
                .focus_on_press(false)
                .into_any_element(),
        ]
    });
    press(cx, window, "alt-s");
    on(cx, window, |window, _| {
        assert!(is_focused(window, "document"));
        assert!(is_in_view(window, Region::Page, "save"));
    });
    assert_eq!(taken(&log), ["save"]);
}

#[gpui_kit::test]
fn a_press_or_a_change_of_focus_drops_the_key_that_scrolls(cx: &mut TestAppContext) {
    let doings: [fn(&mut Window, &mut App); 2] = [
        |window, cx| window.click("document", cx),
        |window, cx| window.blur(cx),
    ];
    for (which, doing) in doings.into_iter().enumerate() {
        let (window, log) = mount_rows(cx, Region::Page, save_row);
        let before = on(cx, window, |window, _| bounds_of(window, "save"));
        on(cx, window, |window, cx| {
            window.dispatch_keystroke(Keystroke::parse("alt-s").unwrap(), cx);
            doing(window, cx);
        });
        cx.run_until_parked();
        on(cx, window, |window, cx| {
            settle(window, cx);
            assert!(!is_focused(window, "save"), "{which}");
            assert_eq!(bounds_of(window, "save"), before, "{which}");
        });
        assert_eq!(taken(&log), [""; 0], "{which}");
    }
}

#[gpui_kit::test]
fn a_next_key_after_a_failed_scroll_does_not_press_an_unseen_control(cx: &mut TestAppContext) {
    let (window, log) = mount_rows(cx, Region::Page, |log, _, _| {
        vec![
            div()
                .h_0()
                .overflow_hidden()
                .child(button(log, "hidden", "Save", 's'))
                .into_any_element(),
            button(log, "delete", "Delete", 'd')
                .focus_on_press(false)
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        assert!(is_out_of_view(window, Region::Page, "delete"));
        send_key(window, "alt-s", false, cx);
        send_key(window, "alt-d", false, cx);
    });
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        settle(window, cx);
        assert!(is_in_view(window, Region::Page, "delete"));
    });
    assert_eq!(taken(&log), ["delete"]);
}

#[gpui_kit::test]
fn a_next_key_after_a_scrolled_press_respects_the_new_view(cx: &mut TestAppContext) {
    for (opens_modal, in_dialog) in [(true, false), (false, false), (true, true), (false, true)] {
        let dialog = DialogHandle::new(false);
        let other_disabled = Rc::new(std::cell::Cell::new(false));
        let (window, log) = mount_page(cx, {
            let dialog = dialog.clone();
            let other_disabled = other_disabled.clone();
            move |log, _, _| {
                let save = {
                    let log = log.clone();
                    let dialog = dialog.clone();
                    let other_disabled = other_disabled.clone();
                    Button::new("save").label("Save").access_key('s').on_click(
                        move |_, window, cx| {
                            log.borrow_mut().push("save".into());
                            if opens_modal {
                                dialog.open(window, cx);
                            } else {
                                other_disabled.set(true);
                                window.refresh();
                            }
                        },
                    )
                };
                let rows = fillers(0, 15).chain([save.into_any_element()]);
                let mut all = vec![
                    button(log, "other", "Other", 'o')
                        .disabled(other_disabled.get())
                        .into_any_element(),
                    div()
                        .h(px(300.))
                        .flex()
                        .flex_col()
                        .child(Page::new("page").title("Settings").children(rows))
                        .into_any_element(),
                ];
                if in_dialog {
                    all = vec![Over::Modal.with(&DialogHandle::new(true), all)];
                }
                all.push(
                    Dialog::new("dialog", &dialog)
                        .title("Confirm")
                        .action(button(log, "forward", "Forward", 'f'))
                        .into_any_element(),
                );
                all
            }
        });
        on(cx, window, |window, cx| {
            settle(window, cx);
            send_key(window, "alt-s", false, cx);
            send_key(window, "alt-o", false, cx);
        });
        cx.run_until_parked();
        on(cx, window, settle);
        assert_eq!(
            taken(&log),
            ["save"],
            "opens a dialog: {opens_modal}, in a dialog: {in_dialog}"
        );
    }
}

#[gpui_kit::test]
fn a_control_removed_or_disabled_before_the_draw_leaves_the_page_put(cx: &mut TestAppContext) {
    #[derive(Clone, Copy)]
    enum Change {
        RemoveButton,
        DisableButton,
        DisableFieldChild,
    }
    for change in [
        Change::RemoveButton,
        Change::DisableButton,
        Change::DisableFieldChild,
    ] {
        let changed = Rc::new(std::cell::Cell::new(false));
        let (window, log) = mount_rows(cx, Region::Page, {
            let changed = changed.clone();
            move |log, _, _| {
                let mut rows = vec![
                    div()
                        .id("anchor")
                        .test_support()
                        .child("Anchor")
                        .into_any_element(),
                ];
                match change {
                    Change::RemoveButton => {
                        if !changed.get() {
                            rows.push(button(log, "save", "Save", 's').into_any_element());
                        }
                    }
                    Change::DisableButton => {
                        rows.push(
                            button(log, "save", "Save", 's')
                                .disabled(changed.get())
                                .into_any_element(),
                        );
                    }
                    Change::DisableFieldChild => {
                        rows.push(
                            Field::new("named", "Save")
                                .access_key('s')
                                .child(Button::new("inner").label("Inner").disabled(changed.get()))
                                .into_any_element(),
                        );
                    }
                }
                rows
            }
        });
        let before = on(cx, window, |window, _| bounds_of(window, "anchor"));
        on(cx, window, |window, cx| {
            window.dispatch_keystroke(Keystroke::parse("alt-s").unwrap(), cx);
            changed.set(true);
            window.refresh();
        });
        cx.run_until_parked();
        on(cx, window, |window, cx| {
            settle(window, cx);
            assert!(is_focused(window, "document"));
            assert_eq!(bounds_of(window, "anchor"), before);
        });
        assert_eq!(taken(&log), [""; 0]);
    }
}

#[gpui_kit::test]
fn a_popup_leaves_the_region_around_its_trigger_where_it_is(cx: &mut TestAppContext) {
    let (window, log) = mount_rows(cx, Region::Tall, |log, _, _| {
        vec![
            Popover::new("popover")
                .trigger(Button::new("details").label("Details").access_key('d'))
                .child(button(log, "inside", "Inside", 'i'))
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        scroll_to_edge(window, cx, Region::Tall, "details", px(100.))
    });
    press(cx, window, "alt-d");
    let before = on(cx, window, |window, cx| {
        release(window, "alt-d", cx);
        assert!(window.try_find("inside").is_some());
        bounds_of(window, "details")
    });
    press(cx, window, "alt-i");
    on(cx, window, |window, cx| {
        release(window, "alt-i", cx);
        assert_eq!(bounds_of(window, "details"), before);
    });
    assert_eq!(taken(&log), ["inside"]);
}

#[gpui_kit::test]
fn only_the_modal_dialog_shows_its_keys(cx: &mut TestAppContext) {
    let (window, _, dialog) = mount_dialog(cx, DialogModalType::Modal);
    on(cx, window, |window, cx| {
        dialog.open(window, cx);
        settle(window, cx);
        hold_alt(window, true, cx);
        assert_eq!(underlines(window), 2);
        dialog.close(window, cx);
        settle(window, cx);
        assert_eq!(underlines(window), 3);
        hold_alt(window, false, cx);
    });
    // With underlines always on, opening or closing a modal refreshes them
    // without a second manual redraw.
    cx.update(|cx| change_always_show_access_keys(true, cx));
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert_eq!(underlines(window), 3);
        dialog.open(window, cx);
        window.render_frame(cx);
    });
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        assert_eq!(underlines(window), 2);
        dialog.close(window, cx);
        window.render_frame(cx);
    });
    cx.run_until_parked();
    on(cx, window, |window, _| {
        assert_eq!(underlines(window), 3);
    });
    cx.update(|cx| change_always_show_access_keys(false, cx));
}

#[gpui_kit::test]
fn only_the_topmost_modal_dialog_answers_and_shows_its_keys(cx: &mut TestAppContext) {
    let outer = DialogHandle::new(false);
    let inner = DialogHandle::new(false);
    let (window, log) = mount_page(cx, {
        let (outer, inner) = (outer.clone(), inner.clone());
        move |log, _, _| {
            vec![
                button(log, "page", "Page", 'a').into_any_element(),
                Dialog::new("outer", &outer)
                    .title("Outer")
                    .action(button(log, "outer-btn", "Accept", 'a'))
                    .action(button(log, "outer-only", "Keep", 'k'))
                    .into_any_element(),
                Dialog::new("inner", &inner)
                    .title("Inner")
                    .action(button(log, "inner-btn", "Apply", 'a'))
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| {
        outer.open(window, cx);
        settle(window, cx);
        inner.open(window, cx);
        settle(window, cx);
        hold_alt(window, true, cx);
        assert_eq!(underlines(window), 1);
        key(window, "alt-a", cx);
        key(window, "alt-k", cx);
        assert_eq!(taken(&log), ["inner-btn"]);
        inner.close(window, cx);
        settle(window, cx);
        assert_eq!(underlines(window), 2);
        key(window, "alt-k", cx);
        assert_eq!(taken(&log), ["outer-only"]);
    });
}

#[gpui_kit::test]
fn composing_text_keeps_the_keyboard(cx: &mut TestAppContext) {
    use gpui_kit::{Bounds, ElementInputHandler, test::TestInput};
    let field = Rc::new(RefCell::new(None));
    let state = field.clone();
    let (window, log) = mount_page(cx, move |log, window, cx| {
        let text = window.use_keyed_state("text", cx, InputState::new);
        *state.borrow_mut() = Some(text.clone());
        vec![
            Input::new(&text).into_any_element(),
            button(log, "open", "Open", 'o').into_any_element(),
            bar().into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        window.click(fluent_components::input::part::FIELD, cx);
        window.render_frame(cx);
        let focus = window.focused(cx).unwrap();
        let text = field.borrow().clone().unwrap();
        TestInput::new(
            ElementInputHandler::new(Bounds::default(), text.clone()),
            window,
        )
        .compose_text(None, "にほん", None, cx);
        assert!(text.read(cx).is_composing());
        key(window, "alt-o", cx);
        key(window, "alt-f", cx);
        assert!(focus.is_focused(window));
        assert!(!is_file_open(window));
        assert!(taken(&log).is_empty());
    });
}

#[gpui_kit::test]
fn a_fresh_press_with_focus_after_a_missed_release_works(cx: &mut TestAppContext) {
    let (window, log) = mount_page(cx, |log, _, _| {
        vec![
            button(log, "play", "Play", 'p')
                .focus_on_press(false)
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        let focus = window.focused(cx).unwrap();
        window.blur(cx);
        settle(window, cx);
        key(window, "alt-p", cx);
        focus.focus(window, cx);
        settle(window, cx);
        key(window, "alt-p", cx);
        assert_eq!(taken(&log), ["play", "play"]);
    });
}

#[gpui_kit::test]
fn a_focus_trap_keeps_its_keys_to_itself(cx: &mut TestAppContext) {
    use gpui_kit::base::FocusTrapElement as _;
    let trap = cx.update(|cx| cx.focus_handle());
    let (window, log) = mount_page(cx, move |log, _, _| {
        vec![
            bar().into_any_element(),
            button(log, "page", "Zoom", 'z').into_any_element(),
            div()
                .child(button(log, "inside", "Inside", 'i'))
                .focus_trap("trap", &trap)
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        window.click("inside", cx);
        key(window, "alt-i", cx);
        key(window, "alt-z", cx);
        key(window, "alt-f", cx);
        assert_eq!(taken(&log), ["inside", "inside"]);
        assert!(is_focused(window, "inside"));
        assert!(!is_file_open(window));
    });
}

#[gpui_kit::test]
fn a_field_follows_a_tag_picker_changing_between_button_and_editor(cx: &mut TestAppContext) {
    use std::cell::Cell;
    let select_only = Rc::new(Cell::new(false));
    let picker = Rc::new(RefCell::new(None));
    let (window, _) = mount_page(cx, {
        let select_only = select_only.clone();
        let picker = picker.clone();
        move |_, window, cx| {
            let tags = window.use_keyed_state("tags", cx, TagPickerState::new);
            *picker.borrow_mut() = Some(tags.clone());
            vec![
                Field::new("field", "Tags")
                    .access_key('t')
                    .control(TagPicker::new("picker", &tags).select_only(select_only.get()))
                    .into_any_element(),
            ]
        }
    });
    let tags = picker.borrow().clone().unwrap();
    on(cx, window, |window, cx| {
        for mode in [true, false] {
            select_only.set(mode);
            window.render_frame(cx);
            window.dispatch_keystroke(Keystroke::parse("alt-t").unwrap(), cx);
            assert!(
                tags.read(cx).focus_handle(cx).is_focused(window),
                "select_only={mode}"
            );
            assert!(!tags.read(cx).is_open());
            window.key_up("alt-t", cx);
        }
    });
}

#[gpui_kit::test]
fn a_clipped_menu_bar_cannot_claim_the_keyboard(cx: &mut TestAppContext) {
    let (window, _) = mount_page(cx, |_, _, _| {
        vec![
            div()
                .size(px(20.))
                .overflow_hidden()
                .child(bar().absolute().left(px(40.)))
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        key(window, "alt-f", cx);
        assert!(is_focused(window, "document"));
        key(window, "f10", cx);
        assert!(is_focused(window, "document"));
    });
}

#[gpui_kit::test]
fn a_picker_label_focuses_without_opening_and_skips_disabled_pickers(cx: &mut TestAppContext) {
    for disabled in [false, true] {
        for name in ["Combo", "Dropdown", "Select", "Tags", "Date", "Font"] {
            let states = Rc::new(RefCell::new(None));
            let (window, _) = mount_page(cx, {
                let states = states.clone();
                move |_, window, cx| {
                    let mut states = states.borrow_mut();
                    let s = states.get_or_insert_with(|| States::new(window, cx));
                    let field = Field::new("field", name).access_key('a');
                    let field = match name {
                        "Combo" => {
                            field.control(Combobox::new("c", &s.combobox).disabled(disabled))
                        }
                        "Dropdown" => {
                            field.control(Dropdown::new("d", &s.dropdown).disabled(disabled))
                        }
                        "Select" => field.control(Select::new("s", &s.select).disabled(disabled)),
                        "Tags" => field.control(TagPicker::new("t", &s.tags).disabled(disabled)),
                        "Date" => field.control(DatePicker::new("p", &s.date).disabled(disabled)),
                        _ => field.control(FontPicker::new("f", &s.font).disabled(disabled)),
                    };
                    vec![field.into_any_element()]
                }
            });
            on(cx, window, |window, cx| {
                for click in [true, false] {
                    window.blur(cx);
                    if click {
                        window.click(fluent_components::field::part::LABEL, cx);
                    } else {
                        key(window, "alt-a", cx);
                    }
                    settle(window, cx);
                    let states = states.borrow();
                    let s = states.as_ref().unwrap();
                    macro_rules! check {
                        ($state:expr) => {{
                            let picker = $state.read(cx);
                            assert_eq!(
                                picker.focus_handle(cx).is_focused(window),
                                !disabled,
                                "{name} click={click}"
                            );
                            assert!(!picker.is_open(), "{name} click={click}");
                        }};
                    }
                    match name {
                        "Combo" => check!(s.combobox),
                        "Dropdown" => check!(s.dropdown),
                        "Select" => check!(s.select),
                        "Tags" => check!(s.tags),
                        "Date" => check!(s.date),
                        _ => check!(s.font),
                    }
                }
            });
        }
    }
}

#[gpui_kit::test]
fn alt_does_not_redraw_a_page_without_keys(cx: &mut TestAppContext) {
    use std::cell::Cell;
    let frames = Rc::new(Cell::new(0));
    let (window, _) = mount_page(cx, {
        let frames = frames.clone();
        move |_, _, _| {
            frames.set(frames.get() + 1);
            vec![Button::new("plain").label("Plain").into_any_element()]
        }
    });
    on(cx, window, |window, cx| {
        let before = frames.get();
        // GPUI draws a dirty window before dispatching the next event.
        for alt in [true, true, false, false] {
            window.dispatch_event(
                PlatformInput::ModifiersChanged(ModifiersChangedEvent {
                    modifiers: Modifiers {
                        alt,
                        ..Modifiers::default()
                    },
                    capslock: Default::default(),
                }),
                cx,
            );
        }
        assert_eq!(frames.get(), before);
    });
}

#[gpui_kit::test]
fn repeated_frames_keep_just_the_visible_keys_of_a_large_page(cx: &mut TestAppContext) {
    let (window, log) = mount_page(cx, |log, _, _| {
        vec![
            div()
                .flex()
                .flex_col()
                .children((0..10).map(|row| {
                    div().flex().children((0..20).map(move |column| {
                        let id = row * 20 + column;
                        let log = log.clone();
                        Button::new(id as usize)
                            .label("x")
                            .access_key(if id == 199 { 'y' } else { 'x' })
                            .min_w(px(0.))
                            .w(px(28.))
                            .on_click(move |_, _, _| log.borrow_mut().push(id.to_string()))
                    }))
                }))
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        for _ in 0..4 {
            key(window, "alt-y", cx);
            assert_eq!(taken(&log), ["199"]);
        }
        key(window, "alt-x", cx);
        assert!(taken(&log).is_empty());
    });
}

#[gpui_kit::test]
fn translated_and_truncated_labels_keep_their_size(cx: &mut TestAppContext) {
    use fluent_components::Sizable as _;
    use fluent_theme::{FluentAppearance, FluentTheme};
    use gpui_kit::base::LayoutDirection;
    let (window, _) = mount_page(cx, |log, _, _| {
        vec![
            button(log, "accent", "Cafe\u{301}", 'e')
                .small()
                .into_any_element(),
            button(log, "rtl", "פתח", 'פ').medium().into_any_element(),
            button(
                log,
                "long",
                "Save another copy of this document as text",
                'x',
            )
            .w(px(100.))
            .into_any_element(),
        ]
    });
    cx.update(|cx| {
        FluentTheme::change(FluentAppearance::HighContrast, cx);
        LayoutDirection::Rtl.set_global(cx);
    });
    for scale in [1., 2.] {
        cx.update(|cx| FluentTheme::update(|theme| theme.set_text_scale(scale), cx));
        on(cx, window, |window, cx| {
            window.resize(gpui_kit::size(px(320.), px(480.)));
            settle(window, cx);
            let ids = ["accent", "rtl", "long"];
            let before = ids.map(|id| bounds_of(window, id));
            hold_alt(window, true, cx);
            assert_eq!(ids.map(|id| bounds_of(window, id)), before);
            assert_eq!(underlines(window), 2);
            hold_alt(window, false, cx);
        });
    }
}

// --- layouts of other letters ---------------------------------------------------

/// Presses the key the platform names `name` where the layout types `types`.
fn type_key(window: &mut Window, name: &str, types: &str, modifiers: Modifiers, cx: &mut App) {
    type_held(window, name, types, modifiers, false, cx);
}

fn type_held(
    window: &mut Window,
    name: &str,
    types: &str,
    modifiers: Modifiers,
    is_held: bool,
    cx: &mut App,
) {
    let event = KeyDownEvent {
        keystroke: Keystroke {
            modifiers,
            key: name.to_owned(),
            key_char: Some(types.to_owned()),
        },
        is_held,
        prefer_character_input: false,
    };
    window.dispatch_event(event.to_platform_input(), cx);
    settle(window, cx);
}

fn let_go(window: &mut Window, name: &str, cx: &mut App) {
    let event = KeyUpEvent {
        keystroke: Keystroke {
            key: name.to_owned(),
            ..Keystroke::default()
        },
    };
    window.dispatch_event(event.to_platform_input(), cx);
    settle(window, cx);
}

const ALT: Modifiers = Modifiers {
    control: false,
    alt: true,
    shift: false,
    platform: false,
    function: false,
};

/// The platforms whose Alt works access keys.
const PLATFORMS: [OperatingSystem; 2] = [OperatingSystem::Linux, OperatingSystem::Windows];

#[gpui_kit::test]
fn the_letter_a_key_types_comes_before_the_letter_it_is_named_by(cx: &mut TestAppContext) {
    // The controls, the key's name, what it types, and the control it works.
    type Case = (
        &'static [&'static str],
        &'static str,
        &'static str,
        &'static str,
    );
    let cases: &[Case] = &[
        // Russian.
        (&["y", "н"], "y", "н", "н"),
        (&["Н"], "y", "н", "Н"),
        (&["y"], "y", "н", "y"),
        (&["f", "а"], "f", "а", "а"),
        (&["F"], "f", "а", "F"),
        (&["н"], "f", "а", ""),
        // German, as Linux and Windows name the key.
        (&[";", "ö"], ";", "ö", "ö"),
        (&["Ö"], "ö", "ö", "Ö"),
        (&[";"], ";", "ö", ""),
        // Turkish, which has two letters i.
        (&["ı", "i"], "i", "i", "i"),
        (&["i", "ı"], "i", "ı", "ı"),
        (&["i"], "i", "ı", "i"),
        (&["ı"], "i", "i", ""),
        (&["İ"], "i", "i", "İ"),
        (&["I"], "i", "ı", "I"),
        // Greek, whose Q types a semicolon, as Windows names it.
        (&["Q"], "q", ";", "Q"),
        (&["Ω"], "v", "ω", "Ω"),
        // A key that types another Latin letter is that letter only.
        (&["q", "a"], "q", "a", "a"),
        (&["q"], "q", "a", ""),
    ];
    for os in PLATFORMS {
        for &(letters, name, types, expected) in cases {
            let case = format!("{os:?}: {name} types {types}, among {letters:?}");
            let (window, log) = mount_page(cx, move |log, _, _| {
                let control = |id: &'static str| {
                    let key = id.chars().next().unwrap();
                    button(log, id, id, key).into_any_element()
                };
                letters.iter().copied().map(control).collect()
            });
            set_os(cx, os);
            on(cx, window, |window, cx| {
                type_key(window, name, types, ALT, cx);
                match expected {
                    "" => {
                        assert_eq!(taken(&log), [""; 0], "{case}");
                        assert!(is_focused(window, "document"), "{case}");
                    }
                    _ => assert_eq!(taken(&log), [expected], "{case}"),
                }
            });
        }
    }
}

#[gpui_kit::test]
fn the_typed_letter_out_of_view_comes_before_the_other_in_view(cx: &mut TestAppContext) {
    let (window, log) = mount_rows(cx, Region::Page, |log, _, _| {
        let mut rows = vec![button(log, "typed", "Найти", 'н').into_any_element()];
        rows.extend(fillers(0, 15));
        rows.push(button(log, "named", "Yes", 'y').into_any_element());
        rows
    });
    on(cx, window, |window, cx| {
        scroll_to_edge(window, cx, Region::Page, "named", px(80.));
        assert!(is_out_of_view(window, Region::Page, "typed"));
        type_key(window, "y", "н", ALT, cx);
    });
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        settle(window, cx);
        assert!(is_focused(window, "typed"));
        assert!(is_in_view(window, Region::Page, "typed"));
    });
    assert_eq!(taken(&log), ["typed"]);
}

#[gpui_kit::test]
fn a_disabled_control_keeps_its_letter_from_the_other_control_of_the_key(cx: &mut TestAppContext) {
    const NAME: &str = "Найти";
    for os in PLATFORMS {
        for kind in 0..8 {
            let (window, log) = mount_page(cx, move |log, window, cx| {
                let choice = window.use_keyed_state("choice", cx, DropdownState::new);
                let off = match kind {
                    0 => Button::new("off")
                        .label(NAME)
                        .access_key('н')
                        .disabled(true)
                        .into_any_element(),
                    1 => CompoundButton::new("off")
                        .label(NAME)
                        .access_key('н')
                        .disabled(true)
                        .into_any_element(),
                    2 => SplitButton::new("off")
                        .label(NAME)
                        .access_key('н')
                        .disabled(true)
                        .into_any_element(),
                    3 => Checkbox::new("off")
                        .label(NAME)
                        .access_key('н')
                        .disabled(true)
                        .into_any_element(),
                    4 => Radio::new("off")
                        .label(NAME)
                        .access_key('н')
                        .disabled(true)
                        .into_any_element(),
                    5 => Switch::new("off")
                        .label(NAME)
                        .access_key('н')
                        .disabled(true)
                        .into_any_element(),
                    6 => Field::new("off", NAME)
                        .access_key('н')
                        .control(Dropdown::new("in-field", &choice).disabled(true))
                        .into_any_element(),
                    _ => MenuBar::new("bar")
                        .menus([
                            MenuBarMenu::new("off", NAME)
                                .access_key('н')
                                .disabled(true)
                                .item(MenuItem::new("item", "Item")),
                            MenuBarMenu::new("on", "Файл").item(MenuItem::new("other", "Item")),
                        ])
                        .into_any_element(),
                };
                vec![off, button(log, "yes", "Yes", 'y').into_any_element()]
            });
            set_os(cx, os);
            on(cx, window, |window, cx| {
                hold_alt(window, true, cx);
                assert_eq!(underlines(window), 1, "{kind}: only Yes is underlined");
                hold_alt(window, false, cx);
                key(window, "escape", cx);
                type_key(window, "y", "н", ALT, cx);
                assert_eq!(taken(&log), [""; 0], "{kind}");
                let_go(window, "y", cx);
                // Its own letter still works it.
                type_key(window, "y", "y", ALT, cx);
                assert_eq!(taken(&log), ["yes"], "{kind}");
            });
        }
    }
}

#[gpui_kit::test]
fn a_disabled_control_behind_a_modal_dialog_keeps_nothing(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(false);
    let (window, log) = mount_page(cx, {
        let dialog = dialog.clone();
        move |log, _, _| {
            vec![
                button(log, "find", "Найти", 'н')
                    .disabled(true)
                    .into_any_element(),
                button(log, "zoom", "Масштаб", 'м').into_any_element(),
                Dialog::new("dialog", &dialog)
                    .title("Send")
                    .action(button(log, "yes", "Yes", 'y'))
                    .action(button(log, "off", "Масштаб", 'м').disabled(true))
                    .action(button(log, "view", "View", 'v'))
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| {
        type_key(window, "v", "м", ALT, cx);
        assert_eq!(taken(&log), ["zoom"]);
        let_go(window, "v", cx);
        dialog.open(window, cx);
        settle(window, cx);
        type_key(window, "y", "н", ALT, cx);
        assert_eq!(taken(&log), ["yes"]);
        let_go(window, "y", cx);
        type_key(window, "v", "м", ALT, cx);
        assert_eq!(taken(&log), [""; 0]);
    });
}

#[gpui_kit::test]
fn the_menu_bar_answers_the_typed_letter_and_then_the_other(cx: &mut TestAppContext) {
    let bar = || {
        MenuBar::new("bar").menus([
            MenuBarMenu::new("file", "Файл")
                .access_key('ф')
                .item(MenuItem::new("new", "New")),
            MenuBarMenu::new("edit", "Edit")
                .access_key('e')
                .item(MenuItem::new("cut", "Cut")),
        ])
    };
    let is_open = |window: &Window, item: &'static str| window.try_find(item).is_some();
    for os in PLATFORMS {
        let (window, log) = mount_page(cx, move |log, _, _| {
            vec![
                bar().into_any_element(),
                button(log, "all", "All", 'a').into_any_element(),
            ]
        });
        set_os(cx, os);
        on(cx, window, |window, cx| {
            // The bar has what is typed, and the page only the other letter.
            type_key(window, "a", "ф", ALT, cx);
            assert!(is_open(window, "new"));
            key(window, "escape", cx);
            key(window, "escape", cx);
            type_key(window, "e", "у", ALT, cx);
            assert!(is_open(window, "cut"));
            key(window, "escape", cx);
            // Focus is on a name, where a letter alone will do.
            type_key(window, "a", "ф", Modifiers::default(), cx);
            assert!(is_open(window, "new"));
            key(window, "escape", cx);
            type_key(window, "e", "у", Modifiers::default(), cx);
            assert!(is_open(window, "cut"));
        });
        assert_eq!(taken(&log), [""; 0]);
    }
}

#[gpui_kit::test]
fn an_open_menu_takes_what_is_typed_before_the_keys_other_letter(cx: &mut TestAppContext) {
    let logged = |log: &Log, id: &'static str, text: &'static str| {
        let log = log.clone();
        MenuItem::new(id, text).on_click(move |_, _, _| log.borrow_mut().push(id.into()))
    };
    for os in PLATFORMS {
        let (window, log) = mount_page(cx, move |log, _, _| {
            vec![
                Menu::new("menu")
                    .trigger(Button::new("more").label("More").access_key('m'))
                    .item(logged(log, "yes", "Yes").access_key('y'))
                    .item(logged(log, "find", "Искать (Н)").access_key('н'))
                    .item(logged(log, "file", "File").access_key('f'))
                    .item(logged(log, "auto", "Авто"))
                    .item(logged(log, "view", "View").access_key('v'))
                    .into_any_element(),
            ]
        });
        set_os(cx, os);
        on(cx, window, |window, cx| {
            let none = Modifiers::default();
            key(window, "alt-m", cx);
            type_key(window, "y", "н", none, cx);
            assert_eq!(taken(&log), ["find"]);
            key(window, "alt-m", cx);
            // An item starts with а, so F is not asked for.
            type_key(window, "f", "а", none, cx);
            assert_eq!(taken(&log), [""; 0]);
            key(window, "enter", cx);
            assert_eq!(taken(&log), ["auto"]);
            key(window, "alt-m", cx);
            type_key(window, "v", "м", none, cx);
            assert_eq!(taken(&log), ["view"]);
        });
    }
}

#[gpui_kit::test]
fn a_held_key_of_another_script_presses_once_and_its_release_reveals(cx: &mut TestAppContext) {
    let (window, log) = mount_rows(cx, Region::Page, |log, _, _| {
        vec![button(log, "auto", "Авто", 'а').into_any_element()]
    });
    on(cx, window, |window, cx| {
        scroll_to_edge(window, cx, Region::Page, "auto", px(8.));
        type_key(window, "f", "а", ALT, cx);
        for _ in 0..3 {
            type_held(window, "f", "а", ALT, true, cx);
        }
        assert_eq!(taken(&log), ["auto"]);
        assert!(!is_in_view(window, Region::Page, "auto"));
        let_go(window, "f", cx);
        assert!(is_in_view(window, Region::Page, "auto"));
    });
}

// --- surfaces and the application's bindings ---------------------------------------

/// A surface over the page.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Over {
    Modal,
    ModalDrawer,
    AlertDrawer,
    TrappingPopover,
    TrappingTeaching,
    NonModal,
    Drawer,
    Popover,
    Teaching,
}

impl Over {
    const ALL: [Self; 9] = [
        Self::Modal,
        Self::AlertDrawer,
        Self::ModalDrawer,
        Self::TrappingPopover,
        Self::TrappingTeaching,
        Self::NonModal,
        Self::Drawer,
        Self::Popover,
        Self::Teaching,
    ];

    /// Whether the page is out of reach while it is open.
    fn is_closed(self) -> bool {
        !matches!(
            self,
            Self::NonModal | Self::Drawer | Self::Popover | Self::Teaching
        )
    }

    /// Whether its keys come first wherever focus is.
    fn is_modal(self) -> bool {
        matches!(self, Self::Modal | Self::AlertDrawer | Self::ModalDrawer)
    }

    /// The surface, open, with `children` in it.
    fn with(self, dialog: &DialogHandle, children: Vec<AnyElement>) -> AnyElement {
        let dialog = |modal| {
            Dialog::new("surface", dialog)
                .with_modal_type(modal)
                .title("Surface")
        };
        let drawer = |modal| Drawer::new("surface").with_modal_type(modal).open(true);
        let popover = |trap| Popover::new("surface").trap_focus(trap).open(true);
        let teaching = |trap| TeachingPopover::new("surface").trap_focus(trap).open(true);
        let trigger = Button::new("surface-trigger").label("Trigger");
        match self {
            Self::Modal => dialog(DialogModalType::Modal)
                .children(children)
                .into_any_element(),
            Self::AlertDrawer => drawer(DrawerModalType::Alert)
                .children(children)
                .into_any_element(),
            Self::NonModal => dialog(DialogModalType::NonModal)
                .children(children)
                .into_any_element(),
            Self::ModalDrawer => drawer(DrawerModalType::Modal)
                .children(children)
                .into_any_element(),
            Self::Drawer => drawer(DrawerModalType::NonModal)
                .children(children)
                .into_any_element(),
            Self::TrappingPopover => popover(true)
                .trigger(trigger)
                .children(children)
                .into_any_element(),
            Self::Popover => popover(false)
                .trigger(trigger)
                .children(children)
                .into_any_element(),
            Self::TrappingTeaching => teaching(true)
                .trigger(trigger)
                .children(children)
                .into_any_element(),
            Self::Teaching => teaching(false)
                .trigger(trigger)
                .children(children)
                .into_any_element(),
        }
    }
}

/// Mounts what `page` draws in the application's own element, which has the
/// context `App` and logs `window` for a [`Shortcut`] it hears.
fn mount_app(
    cx: &mut TestAppContext,
    page: impl Fn(&Log, &mut Window, &mut App) -> Vec<AnyElement> + 'static,
) -> (AnyWindowHandle, Log) {
    let (window, log) = mount_page(cx, move |log, window, cx| {
        let heard = log.clone();
        vec![
            div()
                .key_context("App")
                .on_action(move |_: &Shortcut, _, _| heard.borrow_mut().push("window".into()))
                .children(page(log, window, cx))
                .into_any_element(),
        ]
    });
    on(cx, window, settle);
    (window, log)
}

/// Binds `keys` to [`Shortcut`] in `context`.
fn bind(cx: &mut TestAppContext, keys: &'static str, context: Option<&'static str>) {
    cx.update(|cx| cx.bind_keys([KeyBinding::new(keys, Shortcut, context)]));
}

/// Logs `global` for a [`Shortcut`] that nothing in the window takes.
fn hear_everywhere(cx: &mut TestAppContext, log: &Log) {
    let log = log.clone();
    cx.update(|cx| {
        cx.on_action(move |_: &Shortcut, _| log.borrow_mut().push("global".into()));
    });
}

#[gpui_kit::test]
fn a_surface_has_its_keys_before_the_windows_bindings(cx: &mut TestAppContext) {
    for os in PLATFORMS {
        for over in Over::ALL {
            let (window, log) = mount_app(cx, move |log, _, _| {
                let children = vec![
                    button(log, "inside", "Send", 's').into_any_element(),
                    button(log, "next", "Next", 'n').into_any_element(),
                ];
                vec![
                    button(log, "page", "Zoom", 'z').into_any_element(),
                    over.with(&DialogHandle::new(true), children),
                ]
            });
            set_os(cx, os);
            bind(cx, "alt-s", None);
            bind(cx, "alt-n", Some("App"));
            bind(cx, "alt-z", Some("App"));
            hear_everywhere(cx, &log);
            on(cx, window, |window, cx| {
                window.click("next", cx);
                assert_eq!(taken(&log), ["next"], "{over:?}");
                key(window, "alt-s", cx);
                assert_eq!(taken(&log), ["inside"], "{over:?}");
                assert!(is_focused(window, "inside"), "{over:?}");
                key(window, "alt-n", cx);
                assert_eq!(taken(&log), ["next"], "{over:?}");
                // What it does not have is the window's, as before.
                key(window, "alt-z", cx);
                assert_eq!(taken(&log), ["window"], "{over:?}");
                // With the focus lost, only a modal surface comes first.
                window.blur(cx);
                settle(window, cx);
                window.blur(cx);
                key(window, "alt-s", cx);
            });
            cx.run_until_parked();
            let first = if over.is_modal() { "inside" } else { "global" };
            assert_eq!(taken(&log), [first], "{over:?} on {os:?}");
            assert!(over.is_closed() || !over.is_modal());
            cx.update(|cx| cx.clear_key_bindings());
        }
    }
}

#[gpui_kit::test]
fn a_control_out_of_view_comes_before_a_binding_only_where_the_page_is_closed(
    cx: &mut TestAppContext,
) {
    for over in [None].into_iter().chain(Over::ALL.map(Some)) {
        let (window, log) = mount_app(cx, move |log, _, _| {
            let first = button(log, "first", "First", 'f').into_any_element();
            let save = button(log, "save", "Save", 's').into_any_element();
            let rows = [first].into_iter().chain(fillers(0, 15)).chain([save]);
            let page = div()
                .w(px(300.))
                .h(px(200.))
                .flex()
                .flex_col()
                .child(Page::new("page").title("Settings").children(rows))
                .into_any_element();
            vec![match over {
                Some(over) => over.with(&DialogHandle::new(true), vec![page]),
                None => page,
            }]
        });
        bind(cx, "alt-s", Some("App"));
        on(cx, window, |window, cx| {
            window.click("first", cx);
            assert_eq!(taken(&log), ["first"]);
            assert!(is_out_of_view(window, Region::Page, "save"), "{over:?}");
        });
        press(cx, window, "alt-s");
        let is_first = over.is_some_and(Over::is_closed);
        let pressed = if is_first { "save" } else { "window" };
        assert_eq!(taken(&log), [pressed], "{over:?}");
        on(cx, window, |window, _| {
            assert_eq!(is_focused(window, "save"), is_first, "{over:?}");
        });
        cx.update(|cx| cx.clear_key_bindings());
    }
}

#[gpui_kit::test]
fn surfaces_over_surfaces_come_before_the_bindings_from_the_nearest(cx: &mut TestAppContext) {
    // A popover in a dialog.
    let (window, log) = mount_app(cx, |log, _, _| {
        let popover = Popover::new("popover")
            .open(true)
            .trigger(Button::new("details").label("Details"))
            .child(button(log, "in-popover", "Save", 's'));
        vec![
            Dialog::new("dialog", &DialogHandle::new(true))
                .title("Dialog")
                .child(button(log, "in-dialog", "Save", 's'))
                .child(button(log, "only-dialog", "Keep", 'k'))
                .child(popover)
                .into_any_element(),
        ]
    });
    for keys in ["alt-s", "alt-k", "alt-o"] {
        bind(cx, keys, Some("App"));
    }
    on(cx, window, |window, cx| {
        window.click("in-popover", cx);
        taken(&log);
        key(window, "alt-s", cx);
        assert_eq!(taken(&log), ["in-popover"]);
        key(window, "alt-k", cx);
        assert_eq!(taken(&log), ["only-dialog"]);
        // Focus is in the dialog now.
        key(window, "alt-s", cx);
        assert_eq!(taken(&log), ["in-dialog"]);
    });

    // A dialog over a dialog: what is only in the one behind is not reached.
    let (window, log) = mount_app(cx, |log, _, _| {
        vec![
            Dialog::new("outer", &DialogHandle::new(true))
                .title("Outer")
                .child(button(log, "in-outer", "Save", 's'))
                .child(button(log, "only-outer", "Keep", 'k'))
                .into_any_element(),
            Dialog::new("inner", &DialogHandle::new(true))
                .title("Inner")
                .child(button(log, "in-inner", "Save", 's'))
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        key(window, "alt-s", cx);
        assert_eq!(taken(&log), ["in-inner"]);
        key(window, "alt-k", cx);
        assert_eq!(taken(&log), ["window"]);
    });
}

/// Mounts `over` with a Save button on Alt+S and an element (`"grid"`) of the
/// application's own with the context `Grid`, which has focus. A [`Shortcut`]
/// is logged as `grid` if `inside`, where the element hears it, and as `window`
/// if `outside`, where the page does.
fn mount_grid(
    cx: &mut TestAppContext,
    over: Over,
    inside: bool,
    outside: bool,
) -> (AnyWindowHandle, Log) {
    let grid = cx.update(|cx| cx.focus_handle());
    let focus = grid.clone();
    let (window, log) = mount_page(cx, move |log, _, _| {
        let hear = |by: &'static str| {
            let log = log.clone();
            move |_: &Shortcut, _: &mut Window, _: &mut App| log.borrow_mut().push(by.into())
        };
        let mut grid = div()
            .id("grid")
            .test_support()
            .key_context("Grid")
            .track_focus(&grid)
            .size(px(20.));
        if inside {
            grid = grid.on_action(hear("grid"));
        }
        let children = vec![
            grid.into_any_element(),
            button(log, "save", "Save", 's').into_any_element(),
        ];
        let mut app = div().key_context("App");
        if outside {
            app = app.on_action(hear("window"));
        }
        let over = over.with(&DialogHandle::new(true), children);
        vec![app.child(over).into_any_element()]
    });
    on(cx, window, |window, cx| {
        settle(window, cx);
        focus.focus(window, cx);
        settle(window, cx);
    });
    (window, log)
}

/// What a binding is made with, where it is heard, and what answers it.
struct Bound {
    context: Option<&'static str>,
    inside: bool,
    outside: bool,
    answers: &'static str,
}

const BOUND: [Bound; 9] = {
    const fn bound(
        context: Option<&'static str>,
        (inside, outside): (bool, bool),
        answers: &'static str,
    ) -> Bound {
        Bound {
            context,
            inside,
            outside,
            answers,
        }
    }
    [
        // The contents' own: in their context, or heard by nothing else.
        bound(Some("Grid"), (true, false), "grid"),
        bound(Some("Grid"), (true, true), "grid"),
        bound(None, (true, false), "grid"),
        // In their context and heard outside, as an application may do for the
        // keys of a find bar.
        bound(Some("Grid"), (false, true), "window"),
        bound(Some("App > Grid"), (false, true), "window"),
        // The window's.
        bound(Some("App"), (false, true), "save"),
        bound(None, (false, true), "save"),
        bound(None, (true, true), "save"),
        // Nobody's.
        bound(Some("Grid"), (false, false), "save"),
    ]
};

#[gpui_kit::test]
fn the_focused_contents_of_a_surface_keep_their_own_bindings(cx: &mut TestAppContext) {
    for over in Over::ALL {
        for bound in BOUND {
            let Bound {
                context,
                inside,
                outside,
                answers,
            } = bound;
            let case = format!("{over:?}: {context:?}, heard {inside} and {outside}");
            let (window, log) = mount_grid(cx, over, inside, outside);
            bind(cx, "alt-s", context);
            on(cx, window, |window, cx| {
                assert!(is_focused(window, "grid"), "{case}");
                key(window, "alt-s", cx);
                assert_eq!(taken(&log), [answers], "{case}");
                // From elsewhere in the surface, the key is the button's.
                window.click("save", cx);
                taken(&log);
                key(window, "alt-s", cx);
                assert_eq!(taken(&log), ["save"], "{case}");
            });
            cx.update(|cx| cx.clear_key_bindings());
        }
    }
}

#[gpui_kit::test]
fn a_find_bar_in_a_dialog_keeps_its_own_keys(cx: &mut TestAppContext) {
    use fluent_components::findbar::ToggleMatchCase;
    use fluent_components::{FindBar, FindOption, FindState};
    let find = Rc::new(RefCell::new(None));
    let state = find.clone();
    let (window, log) = mount_page(cx, move |log, window, cx| {
        let find = window.use_keyed_state("find", cx, FindState::new);
        *state.borrow_mut() = Some(find.clone());
        let children = vec![
            FindBar::new("bar", &find).into_any_element(),
            button(log, "copy", "Copy", 'c').into_any_element(),
        ];
        vec![Over::Modal.with(&DialogHandle::new(true), children)]
    });
    // The application takes the bar's action from its menu too.
    cx.update(|cx| {
        cx.on_action(|_: &ToggleMatchCase, _| {});
    });
    let find = find.borrow().clone().unwrap();
    on(cx, window, |window, cx| {
        window.click("copy", cx);
        taken(&log);
        find.read(cx)
            .find_input()
            .focus_handle(cx)
            .focus(window, cx);
        settle(window, cx);
        key(window, "alt-c", cx);
        assert!(find.read(cx).option(FindOption::MatchCase));
        assert_eq!(taken(&log), [""; 0]);
        window.click("copy", cx);
        taken(&log);
        key(window, "alt-c", cx);
        assert_eq!(taken(&log), ["copy"]);
    });
}

#[gpui_kit::test]
fn a_binding_that_nothing_takes_does_not_hide_whose_another_is(cx: &mut TestAppContext) {
    let (window, log) = mount_grid(cx, Over::Modal, false, true);
    bind(cx, "alt-s", Some("App"));
    // It applies first, everywhere, and does nothing.
    cx.update(|cx| cx.bind_keys([KeyBinding::new("alt-s", LoneAlt, None)]));
    on(cx, window, |window, cx| key(window, "alt-s", cx));
    assert_eq!(taken(&log), ["save"]);
}

#[gpui_kit::test]
fn longer_bindings_come_after_a_surface_unless_its_contents_have_them(cx: &mut TestAppContext) {
    // The window's.
    let (window, log) = mount_grid(cx, Over::Modal, false, true);
    bind(cx, "alt-s x", Some("App"));
    bind(cx, "ctrl-k alt-s", Some("App"));
    on(cx, window, |window, cx| {
        key(window, "alt-s", cx);
        assert_eq!(taken(&log), ["save"]);
        key(window, "x", cx);
        assert_eq!(taken(&log), [""; 0]);
        // One that has begun is gone through with.
        key(window, "ctrl-k", cx);
        key(window, "alt-s", cx);
        assert_eq!(taken(&log), ["window"]);
    });
    cx.update(|cx| cx.clear_key_bindings());

    // The contents'.
    let (window, log) = mount_grid(cx, Over::Modal, true, false);
    bind(cx, "alt-s x", Some("Grid"));
    on(cx, window, |window, cx| {
        key(window, "alt-s", cx);
        assert_eq!(taken(&log), [""; 0]);
        key(window, "x", cx);
        assert_eq!(taken(&log), ["grid"]);
    });
}

#[gpui_kit::test]
fn a_menu_in_a_dialog_has_its_keys_as_on_the_page(cx: &mut TestAppContext) {
    let (window, log) = mount_app(cx, |log, _, _| {
        let find = button(log, "find", "Find", 'f').into_any_element();
        let rows = fillers(0, 15).chain([find]);
        let children = vec![
            bar().into_any_element(),
            Menu::new("menu")
                .trigger(Button::new("more").label("More").access_key('m'))
                .item(MenuItem::new("first", "First").access_key('t'))
                .into_any_element(),
            button(log, "keep", "Keep", 'k').into_any_element(),
            div()
                .w(px(300.))
                .h(px(150.))
                .flex()
                .flex_col()
                .child(Page::new("page").title("Rows").children(rows))
                .into_any_element(),
        ];
        vec![Over::Modal.with(&DialogHandle::new(true), children)]
    });
    bind(cx, "alt-k", Some("App"));
    on(cx, window, |window, cx| {
        window.click("keep", cx);
        taken(&log);
        // The bar comes before what is out of view.
        assert!(is_out_of_view(window, Region::Page, "find"));
        key(window, "alt-f", cx);
        assert!(is_file_open(window));
        key(window, "escape", cx);
        // Focus is on the bar, and then in a menu: the binding comes first.
        assert!(is_focused(window, "file"));
        key(window, "alt-k", cx);
        assert_eq!(taken(&log), ["window"]);
        key(window, "alt-m", cx);
        assert!(window.try_find("first").is_some());
        key(window, "alt-k", cx);
        assert_eq!(taken(&log), ["window"]);
        key(window, "escape", cx);
        key(window, "alt-k", cx);
        assert_eq!(taken(&log), ["keep"]);
    });
}

/// A dialog whose Go button, on Alt+G, closes it, over a page that has the
/// letter G and a binding of Alt+G too.
fn mount_closing(cx: &mut TestAppContext) -> (AnyWindowHandle, Log, DialogHandle) {
    let dialog = DialogHandle::new(false);
    let (window, log) = mount_app(cx, {
        let dialog = dialog.clone();
        move |log, _, _| {
            let (close, went) = (dialog.clone(), log.clone());
            vec![
                button(log, "page", "Group", 'g').into_any_element(),
                Dialog::new("dialog", &dialog)
                    .title("Dialog")
                    .action(Button::new("go").label("Go").access_key('g').on_click(
                        move |_, window, cx| {
                            went.borrow_mut().push("go".into());
                            close.close(window, cx);
                        },
                    ))
                    .into_any_element(),
            ]
        }
    });
    bind(cx, "alt-g", None);
    on(cx, window, |window, cx| {
        dialog.open(window, cx);
        settle(window, cx);
    });
    hear_everywhere(cx, &log);
    (window, log, dialog)
}

#[gpui_kit::test]
fn a_held_key_that_closed_a_dialog_does_nothing_more(cx: &mut TestAppContext) {
    // X11 does not say that a key repeats.
    for says_held in [true, false] {
        for loses_focus in [false, true] {
            let case = format!("says it is held: {says_held}, loses focus: {loses_focus}");
            let (window, log, dialog) = mount_closing(cx);
            on(cx, window, |window, cx| {
                assert!(dialog.is_open());
                window.key_down("alt-g", false, cx);
                settle(window, cx);
                assert!(!dialog.is_open(), "{case}");
                if loses_focus {
                    window.blur(cx);
                    settle(window, cx);
                }
            });
            cx.executor().advance_clock(Duration::from_millis(660));
            for _ in 0..50 {
                on(cx, window, |window, cx| {
                    window.key_down("alt-g", says_held, cx);
                    settle(window, cx);
                });
                cx.executor().advance_clock(Duration::from_millis(40));
            }
            // Alt is let go of before the letter.
            on(cx, window, |window, cx| {
                window.key_down("g", says_held, cx);
                settle(window, cx);
            });
            cx.run_until_parked();
            assert_eq!(taken(&log), ["go"], "{case}");
            if !loses_focus {
                // Pressed again, it is the binding's, with focus back on the page.
                on(cx, window, |window, cx| {
                    window.key_up("g", cx);
                    key(window, "alt-g", cx);
                });
                cx.run_until_parked();
                assert_eq!(taken(&log), ["global"], "{case}");
            }
            cx.update(|cx| cx.clear_key_bindings());
        }
    }
}

#[gpui_kit::test]
fn a_letter_held_before_alt_does_not_press(cx: &mut TestAppContext) {
    for says_held in [true, false] {
        let (window, log) = mount_grid(cx, Over::Modal, false, false);
        on(cx, window, |window, cx| {
            window.key_down("s", false, cx);
            window.key_down("s", says_held, cx);
            window.key_down("alt-s", says_held, cx);
            window.key_down("alt-s", says_held, cx);
            assert_eq!(taken(&log), [""; 0], "{says_held}");
            window.key_up("alt-s", cx);
            window.key_down("alt-s", false, cx);
            assert_eq!(taken(&log), ["save"], "{says_held}");
        });
    }
}

// --- keys held where the platform does not say so -----------------------------------

/// Presses `keys` as X11 has it, where the presses of a held key all look new.
fn press_down(cx: &mut TestAppContext, window: AnyWindowHandle, keys: &str) {
    on(cx, window, |window, cx| {
        window.key_down(keys, false, cx);
        settle(window, cx);
    });
    cx.run_until_parked();
    on(cx, window, settle);
}

fn let_up(cx: &mut TestAppContext, window: AnyWindowHandle, keys: &str) {
    on(cx, window, |window, cx| {
        window.key_up(keys, cx);
        settle(window, cx);
    });
    cx.run_until_parked();
}

fn wait(cx: &mut TestAppContext, millis: u64) {
    cx.executor().advance_clock(Duration::from_millis(millis));
}

/// Lets a key that is down repeat, first after `delay` milliseconds.
fn repeat(cx: &mut TestAppContext, window: AnyWindowHandle, keys: &str, delay: u64) {
    wait(cx, delay);
    for _ in 0..5 {
        press_down(cx, window, keys);
        wait(cx, 30);
    }
}

#[gpui_kit::test]
fn a_held_key_that_looks_new_each_time_presses_once(cx: &mut TestAppContext) {
    for takes_focus in [true, false] {
        for starts_focused in [true, false] {
            let case = format!("takes focus: {takes_focus}, starts focused: {starts_focused}");
            let (window, log) = mount_page(cx, move |log, _, _| {
                let play = button(log, "play", "Play", 'p').focus_on_press(takes_focus);
                vec![play.into_any_element()]
            });
            if !starts_focused {
                on(cx, window, |window, cx| {
                    window.blur(cx);
                    settle(window, cx);
                });
            }
            press_down(cx, window, "alt-p");
            repeat(cx, window, "alt-p", 660);
            assert_eq!(taken(&log), ["play"], "{case}");
            if !starts_focused && !takes_focus {
                continue;
            }
            // Someone who holds keys long has a slow repeat, or none.
            repeat(cx, window, "alt-p", 2000);
            assert_eq!(taken(&log), [""; 0], "{case}");
            // Let go of, it counts again at once, and so does the press after.
            for _ in 0..2 {
                let_up(cx, window, "alt-p");
                press_down(cx, window, "alt-p");
                assert_eq!(taken(&log), ["play"], "{case}");
            }
        }
    }
}

#[gpui_kit::test]
fn a_held_key_that_opened_a_dialog_presses_nothing_in_it(cx: &mut TestAppContext) {
    for starts_focused in [true, false] {
        for by_binding in [true, false] {
            let case = format!("starts focused: {starts_focused}, by a binding: {by_binding}");
            let dialog = DialogHandle::new(false);
            let (window, log) = mount_page(cx, {
                let dialog = dialog.clone();
                move |log, _, _| {
                    let (open, heard) = (dialog.clone(), log.clone());
                    let opens =
                        Button::new("opens")
                            .label("Go to")
                            .on_click(move |_, window, cx| {
                                heard.borrow_mut().push("opens".into());
                                open.open(window, cx);
                            });
                    let opens = if by_binding {
                        opens
                    } else {
                        opens.access_key('g')
                    };
                    vec![
                        opens.into_any_element(),
                        Dialog::new("dialog", &dialog)
                            .title("Dialog")
                            .action(button(log, "go", "Go", 'g'))
                            .into_any_element(),
                    ]
                }
            });
            if by_binding {
                let dialog = dialog.clone();
                cx.update(|cx| {
                    cx.bind_keys([KeyBinding::new("alt-g", Shortcut, None)]);
                    cx.on_action(move |_: &Shortcut, cx| {
                        let dialog = dialog.clone();
                        cx.defer(move |cx| {
                            window
                                .update(cx, |_, window, cx| dialog.open(window, cx))
                                .unwrap();
                        });
                    });
                });
            }
            if !starts_focused {
                on(cx, window, |window, cx| {
                    window.blur(cx);
                    settle(window, cx);
                });
            }
            press_down(cx, window, "alt-g");
            assert!(dialog.is_open(), "{case}");
            cx.update(|cx| cx.clear_key_bindings());
            repeat(cx, window, "alt-g", 660);
            let opened: &[&str] = if by_binding { &[] } else { &["opens"] };
            assert_eq!(taken(&log), opened, "{case}");
            let_up(cx, window, "alt-g");
            press_down(cx, window, "alt-g");
            assert_eq!(taken(&log), ["go"], "{case}");
        }
    }
}

/// A page whose button is another one after each press, as in a wizard, and which
/// takes the focus back when the button that had it is gone.
struct Steps {
    step: usize,
    home: FocusHandle,
    _lost: gpui_kit::Subscription,
}

#[gpui_kit::test]
fn a_held_key_goes_one_step_when_its_control_is_replaced(cx: &mut TestAppContext) {
    let (window, log) = mount_page(cx, |log, window, cx| {
        let heard = log.clone();
        let steps = window.use_keyed_state("steps", cx, |window, cx| Steps {
            step: 0,
            home: cx.focus_handle(),
            _lost: cx.on_focus_lost(window, move |steps: &mut Steps, window, cx| {
                heard.borrow_mut().push("lost".into());
                steps.home.focus(window, cx);
            }),
        });
        let (step, home) = (steps.read(cx).step, steps.read(cx).home.clone());
        let log = log.clone();
        let next = Button::new(("next", step))
            .label("Next")
            .access_key('n')
            .on_click(move |_, _, cx| {
                log.borrow_mut().push(format!("next {step}"));
                steps.update(cx, |steps, cx| {
                    steps.step += 1;
                    cx.notify();
                });
            });
        vec![div().track_focus(&home).child(next).into_any_element()]
    });
    // The next frame, which has another button, comes after the key is done with.
    on(cx, window, |window, cx| {
        let down = KeyDownEvent {
            keystroke: Keystroke::parse("alt-n").unwrap(),
            is_held: false,
            prefer_character_input: false,
        };
        window.dispatch_event(down.to_platform_input(), cx);
    });
    on(cx, window, settle);
    repeat(cx, window, "alt-n", 660);
    assert_eq!(taken(&log), ["next 0", "lost"]);
    let_up(cx, window, "alt-n");
    press_down(cx, window, "alt-n");
    assert_eq!(taken(&log), ["next 1", "lost"]);
}

#[gpui_kit::test]
fn the_release_of_another_key_does_not_end_a_held_one(cx: &mut TestAppContext) {
    let (window, log) = mount_page(cx, |log, _, _| {
        vec![
            button(log, "open", "Open", 'o').into_any_element(),
            button(log, "play", "Play", 'p').into_any_element(),
        ]
    });
    press_down(cx, window, "alt-o");
    press_down(cx, window, "alt-p");
    let_up(cx, window, "alt-o");
    repeat(cx, window, "alt-p", 660);
    assert_eq!(taken(&log), ["open", "play"]);
    let_up(cx, window, "alt-p");
    // The platform can name a key otherwise when it is released: here Shift was
    // let go of first.
    on(cx, window, |window, cx| {
        let shift = Modifiers { shift: true, ..ALT };
        for _ in 0..2 {
            type_key(window, ":", "o", shift, cx);
            assert_eq!(taken(&log), ["open"]);
            let_go(window, ";", cx);
        }
    });
}

#[gpui_kit::test]
fn a_release_that_nothing_heard_does_not_stop_the_next_press(cx: &mut TestAppContext) {
    let (window, log) = mount_page(cx, |log, _, _| {
        let play = button(log, "play", "Play", 'p').focus_on_press(false);
        vec![play.into_any_element()]
    });
    for blurs_first in [true, false] {
        for millis in [100, 5000] {
            let case = format!("blurs first: {blurs_first}, after {millis} ms");
            let blur = |window: &mut Window, cx: &mut App| {
                window.blur(cx);
                settle(window, cx);
            };
            if blurs_first {
                on(cx, window, blur);
            }
            press_down(cx, window, "alt-p");
            assert_eq!(taken(&log), ["play"], "{case}");
            on(cx, window, blur);
            let_up(cx, window, "alt-p");
            // Something gets focus, and Alt is pressed for itself.
            on(cx, window, |window, cx| {
                window.click("document", cx);
                settle(window, cx);
                assert!(is_focused(window, "document"));
            });
            on(cx, window, tap_alt);
            wait(cx, millis);
            press_down(cx, window, "alt-p");
            assert_eq!(taken(&log), ["play"], "{case}");
            let_up(cx, window, "alt-p");
        }
    }
}

/// Presses and releases `keys` every `gap` milliseconds, `count` times.
fn tap(cx: &mut TestAppContext, window: AnyWindowHandle, keys: &str, gap: u64, count: usize) {
    for _ in 0..count {
        press_down(cx, window, keys);
        let_up(cx, window, keys);
        wait(cx, gap);
    }
}

#[gpui_kit::test]
fn pressing_again_and_again_with_nothing_focused_comes_through(cx: &mut TestAppContext) {
    // On the page, whose button leaves nothing focused.
    let (window, log) = mount_page(cx, |log, _, _| {
        let play = button(log, "play", "Play", 'p').focus_on_press(false);
        vec![play.into_any_element()]
    });
    on(cx, window, |window, cx| {
        window.blur(cx);
        settle(window, cx);
    });
    tap(cx, window, "alt-p", 200, 13);
    // At 0, 1200 and 2400 ms.
    assert_eq!(taken(&log), ["play"; 3]);

    // After a dialog that the key closed.
    let (window, log, dialog) = mount_closing(cx);
    press_down(cx, window, "alt-g");
    assert!(!dialog.is_open());
    on(cx, window, |window, cx| {
        window.blur(cx);
        settle(window, cx);
    });
    let_up(cx, window, "alt-g");
    wait(cx, 200);
    tap(cx, window, "alt-g", 200, 5);
    assert_eq!(taken(&log), ["go"]);
    tap(cx, window, "alt-g", 200, 1);
    assert_eq!(taken(&log), ["global"]);
    cx.update(|cx| cx.clear_key_bindings());
}

#[gpui_kit::test]
fn focus_that_comes_back_ends_the_wait_for_a_missed_release(cx: &mut TestAppContext) {
    // Milliseconds from the release to the next press, and whether that counts.
    for (millis, counts) in [(Some(300), false), (Some(1200), true), (None, false)] {
        let (window, log, _) = mount_closing(cx);
        press_down(cx, window, "alt-g");
        assert_eq!(taken(&log), ["go"]);
        let back = on(cx, window, |window, cx| {
            let focus = window.focused(cx).unwrap();
            window.blur(cx);
            settle(window, cx);
            focus
        });
        let focus_again = |cx: &mut TestAppContext| {
            on(cx, window, |window, cx| {
                back.focus(window, cx);
                settle(window, cx);
            });
        };
        if let Some(millis) = millis {
            let_up(cx, window, "alt-g");
            focus_again(cx);
            wait(cx, millis);
            tap(cx, window, "alt-g", 100, 1);
            assert_eq!(taken(&log).len(), usize::from(counts), "{millis}");
        } else {
            // Not released: it is held for as long as it takes.
            focus_again(cx);
            repeat(cx, window, "alt-g", 660);
            repeat(cx, window, "alt-g", 2000);
            assert_eq!(taken(&log), [""; 0]);
            let_up(cx, window, "alt-g");
        }
        // That release was heard, so every press counts from here on.
        tap(cx, window, "alt-g", 100, 3);
        assert_eq!(taken(&log), ["global"; 3], "{millis:?}");
        cx.update(|cx| cx.clear_key_bindings());
    }
}

#[gpui_kit::test]
fn a_click_does_not_end_a_key_that_is_held(cx: &mut TestAppContext) {
    let (window, log, _) = mount_closing(cx);
    press_down(cx, window, "alt-g");
    repeat(cx, window, "alt-g", 660);
    on(cx, window, |window, cx| {
        window.click("document", cx);
        settle(window, cx);
    });
    repeat(cx, window, "alt-g", 30);
    assert_eq!(taken(&log), ["go"]);
    let_up(cx, window, "alt-g");
    tap(cx, window, "alt-g", 100, 1);
    assert_eq!(taken(&log), ["global"]);
    cx.update(|cx| cx.clear_key_bindings());
}

#[gpui_kit::test]
fn a_platform_that_says_what_is_held_is_believed(cx: &mut TestAppContext) {
    let (window, log) = mount_page(cx, save_row);
    set_os(cx, OperatingSystem::Windows);
    // A release can get lost. This is a new press.
    press_down(cx, window, "alt-s");
    press_down(cx, window, "alt-s");
    assert_eq!(taken(&log), ["save", "save"]);
}

#[gpui_kit::test]
fn unmounting_a_focused_control_with_a_live_handle_does_not_stick_its_key(cx: &mut TestAppContext) {
    let show = Rc::new(std::cell::Cell::new(true));
    let go_focus = cx.update(|cx| cx.focus_handle());
    let field: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let (window, log) = mount_page(cx, {
        let show = show.clone();
        let go_focus = go_focus.clone();
        let field = field.clone();
        move |log, window, cx| {
            let input = window.use_keyed_state("text", cx, InputState::new);
            *field.borrow_mut() = Some(input.clone());
            let mut all = vec![
                Input::new(&input).into_any_element(),
                button(log, "page-go", "Group", 'g').into_any_element(),
            ];
            if show.get() {
                let show = show.clone();
                let went = log.clone();
                let go = Button::new("go")
                    .label("Go")
                    .track_focus(&go_focus)
                    .access_key('g')
                    .on_click(move |_, window, _| {
                        went.borrow_mut().push("go".into());
                        show.set(false);
                        window.refresh();
                    });
                all.push(
                    Popover::new("panel")
                        .open(true)
                        .trap_focus(true)
                        .trigger(Button::new("trigger").label("Open"))
                        .child(go)
                        .into_any_element(),
                );
            }
            all
        }
    });
    let input = field.borrow().clone().unwrap();
    on(cx, window, |window, cx| {
        go_focus.focus(window, cx);
        settle(window, cx);
    });
    press_down(cx, window, "alt-g");
    assert_eq!(taken(&log), ["go"]);
    // The focused button unmounted while its FocusHandle stayed alive, so
    // key-up is not heard.
    let_up(cx, window, "alt-g");
    // Even long after, clicking an input and typing the letter must work.
    wait(cx, 10_000);
    on(cx, window, |window, cx| {
        window.click(fluent_components::input::part::FIELD, cx);
        settle(window, cx);
        window.dispatch_keystroke(Keystroke::parse("g").unwrap(), cx);
        settle(window, cx);
        assert_eq!(input.read(cx).value(), "g");
    });
}

#[gpui_kit::test]
fn releasing_an_earlier_key_keeps_the_held_key_handled(cx: &mut TestAppContext) {
    let (window, log) = mount_page(cx, |log, _, _| {
        vec![
            button(log, "open", "Open", 'o').into_any_element(),
            button(log, "play", "Play", 'p').into_any_element(),
        ]
    });
    press_down(cx, window, "alt-o");
    press_down(cx, window, "alt-p");
    let_up(cx, window, "alt-o");
    assert_eq!(taken(&log), ["open", "play"]);
    on(cx, window, |window, cx| {
        let repeat = KeyDownEvent {
            keystroke: Keystroke::parse("alt-p").unwrap(),
            is_held: false,
            prefer_character_input: false,
        };
        let result = window.dispatch_event(PlatformInput::KeyDown(repeat), cx);
        assert!(!result.propagate, "held key repeat must remain handled");
    });
    assert_eq!(taken(&log), [""; 0]);
}

#[gpui_kit::test]
fn the_answer_before_the_bindings_leaves_what_is_typed(cx: &mut TestAppContext) {
    use gpui_kit::{Bounds, ElementInputHandler, test::TestInput};
    let field = Rc::new(RefCell::new(None));
    let state = field.clone();
    let (window, log) = mount_app(cx, move |log, window, cx| {
        let text = window.use_keyed_state("text", cx, InputState::new);
        *state.borrow_mut() = Some(text.clone());
        let children = vec![
            Input::new(&text).into_any_element(),
            button(log, "save", "Save", 's').into_any_element(),
        ];
        vec![Over::Modal.with(&DialogHandle::new(true), children)]
    });
    bind(cx, "alt-s", Some("App"));
    bind(cx, "ctrl-alt-s", Some("App"));
    on(cx, window, |window, cx| {
        window.click(fluent_components::input::part::FIELD, cx);
        // AltGr, as Windows sends it and as other platforms do.
        key(window, "ctrl-alt-s", cx);
        assert_eq!(taken(&log), ["window"]);
        let mut keystroke = Keystroke::parse("alt-s").unwrap();
        keystroke.key_char = Some("ś".into());
        let typed = KeyDownEvent {
            keystroke,
            is_held: false,
            prefer_character_input: true,
        };
        window.dispatch_event(PlatformInput::KeyDown(typed), cx);
        settle(window, cx);
        window.key_up("alt-s", cx);
        assert_eq!(taken(&log), [""; 0]);

        let text = field.borrow().clone().unwrap();
        TestInput::new(
            ElementInputHandler::new(Bounds::default(), text.clone()),
            window,
        )
        .compose_text(None, "にほん", None, cx);
        assert!(text.read(cx).is_composing());
        // Marked text leaves it to the binding, as before.
        key(window, "alt-s", cx);
        assert_eq!(taken(&log), ["window"]);
        key(window, "escape", cx);
        assert!(!text.read(cx).is_composing());
        key(window, "alt-s", cx);
        assert_eq!(taken(&log), ["save"]);
    });
}

#[gpui_kit::test]
fn a_dialog_in_one_window_leaves_the_bindings_of_another(cx: &mut TestAppContext) {
    let (first, first_log) = mount_grid(cx, Over::Modal, false, true);
    let (second, second_log) = mount_app(cx, save_row);
    bind(cx, "alt-s", Some("App"));
    on(cx, second, |window, cx| {
        window.click("save", cx);
        taken(&second_log);
        key(window, "alt-s", cx);
    });
    assert_eq!(taken(&second_log), ["window"]);
    assert_eq!(taken(&first_log), [""; 0]);
    activate(cx, first);
    wait(cx, 750);
    on(cx, first, |window, cx| key(window, "alt-s", cx));
    assert_eq!(taken(&first_log), ["save"]);
    assert_eq!(taken(&second_log), [""; 0]);
}

#[gpui_kit::test]
fn a_dialog_leaves_the_systems_keys_and_its_own(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(true);
    let (window, log) = mount_app(cx, {
        let dialog = dialog.clone();
        move |log, _, _| {
            let children = vec![
                button(log, "find", "Find", 'f').into_any_element(),
                button(log, "four", "4 columns", '4').into_any_element(),
            ];
            vec![Over::Modal.with(&dialog, children)]
        }
    });
    bind(cx, "alt-f4", None);
    bind(cx, "alt-space", None);
    on(cx, window, |window, cx| {
        for keys in ["alt-f4", "alt-space"] {
            key(window, keys, cx);
            assert_eq!(taken(&log), ["window"], "{keys}");
        }
        key(window, "escape", cx);
        assert!(!dialog.is_open());
    });
}

#[gpui_kit::test]
fn a_surface_answers_a_keys_other_letter_only_if_nothing_has_the_first(cx: &mut TestAppContext) {
    // Where the letter н is, besides the surface's button on Y.
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Typed {
        Nowhere,
        Page,
        Disabled,
        Bar,
        Surface,
    }
    for over in Over::ALL {
        for typed in [
            Typed::Nowhere,
            Typed::Page,
            Typed::Disabled,
            Typed::Bar,
            Typed::Surface,
        ] {
            let case = format!("{over:?}: {typed:?}");
            let (window, log) = mount_app(cx, move |log, _, _| {
                let find = |id: &'static str| button(log, id, "Найти", 'н');
                let mut children = vec![button(log, "yes", "Yes", 'y').into_any_element()];
                let mut page = vec![];
                match typed {
                    Typed::Nowhere => {}
                    Typed::Page => page.push(find("page").into_any_element()),
                    Typed::Disabled => page.push(find("page").disabled(true).into_any_element()),
                    Typed::Bar => page.push(
                        MenuBar::new("bar")
                            .menus([MenuBarMenu::new("name", "Найти")
                                .access_key('н')
                                .item(MenuItem::new("item", "Item"))])
                            .into_any_element(),
                    ),
                    Typed::Surface => children.push(find("find").into_any_element()),
                }
                page.push(over.with(&DialogHandle::new(true), children));
                page
            });
            bind(cx, "alt-y", Some("App"));
            on(cx, window, |window, cx| {
                window.click("yes", cx);
                taken(&log);
                type_key(window, "y", "н", ALT, cx);
            });
            // The page counts only where it is in reach. Its keys then come
            // after the binding, which names the key.
            let expected = match typed {
                Typed::Surface => "find",
                Typed::Nowhere => "yes",
                _ if over.is_closed() => "yes",
                _ => "window",
            };
            assert_eq!(taken(&log), [expected], "{case}");
            cx.update(|cx| cx.clear_key_bindings());
        }
    }
}

#[gpui_kit::test]
fn a_surface_leaves_the_bindings_alone_on_macos(cx: &mut TestAppContext) {
    let (window, log) = mount_grid(cx, Over::Modal, false, true);
    set_os(cx, OperatingSystem::Mac);
    bind(cx, "alt-s", Some("App"));
    on(cx, window, |window, cx| key(window, "alt-s", cx));
    assert_eq!(taken(&log), ["window"]);
}

// --- labels ----------------------------------------------------------------------

/// The controls a label is put beside, by the handles they are focused by.
#[derive(Clone)]
struct Labelled {
    input: Entity<InputState>,
    dropdown: Entity<DropdownState>,
    switch: FocusHandle,
}

impl Labelled {
    const NAMES: [&str; 3] = ["Input", "Dropdown", "Switch"];

    fn new(window: &mut Window, cx: &mut App) -> Self {
        Self {
            input: cx.new(|cx| InputState::new(window, cx)),
            dropdown: cx.new(|cx| DropdownState::new(window, cx)),
            switch: cx.focus_handle(),
        }
    }

    fn handle(&self, name: &str, cx: &App) -> FocusHandle {
        match name {
            "Input" => self.input.focus_handle(cx),
            "Dropdown" => self.dropdown.focus_handle(cx),
            _ => self.switch.clone(),
        }
    }

    /// The control, which logs what is done to it. The switch may have an
    /// access key of its own.
    fn control(&self, name: &str, key: Option<char>, log: &Log) -> AnyElement {
        let log = log.clone();
        match name {
            "Input" => Input::new(&self.input).into_any_element(),
            "Dropdown" => Dropdown::new("dropdown", &self.dropdown).into_any_element(),
            _ => {
                let switch = Switch::new("switch")
                    .track_focus(&self.switch)
                    .on_change(move |_, _, _| log.borrow_mut().push("switch".into()));
                match key {
                    Some(key) => switch.access_key(key).into_any_element(),
                    None => switch.into_any_element(),
                }
            }
        }
    }
}

/// Mounts what `page` draws with the controls of a [`Labelled`].
fn mount_labelled(
    cx: &mut TestAppContext,
    page: impl Fn(&Labelled, &Log, &mut App) -> Vec<AnyElement> + 'static,
) -> (AnyWindowHandle, Log, Labelled) {
    let made = Rc::new(RefCell::new(None));
    let (window, log) = mount_page(cx, {
        let made = made.clone();
        move |log, window, cx| {
            let mut made = made.borrow_mut();
            let labelled = made.get_or_insert_with(|| Labelled::new(window, cx));
            page(labelled, log, cx)
        }
    });
    let labelled = made.borrow().clone().unwrap();
    (window, log, labelled)
}

/// A row (`"row"`) that logs a click on it.
fn clickable_row(log: &Log, child: impl IntoElement) -> AnyElement {
    let log = log.clone();
    div()
        .id("row")
        .test_support()
        .flex()
        .items_start()
        .on_click(move |_, _, _| log.borrow_mut().push("row".into()))
        .child(child)
        .into_any_element()
}

/// The two kinds of label for `control`, with the access key N.
fn label_for(info: bool, control: &FocusHandle) -> AnyElement {
    match info {
        true => InfoLabel::new("name-label", "Name")
            .info("More about it")
            .access_key('n')
            .for_control(control)
            .into_any_element(),
        false => Label::new("Name")
            .with_id("name-label")
            .access_key('n')
            .for_control(control)
            .into_any_element(),
    }
}

/// The text of an info label, or the label.
fn label_text(info: bool) -> &'static str {
    if info {
        fluent_components::infolabel::part::LABEL
    } else {
        "name-label"
    }
}

#[gpui_kit::test]
fn a_labels_key_and_a_click_on_it_focus_its_control_and_do_no_more(cx: &mut TestAppContext) {
    for info in [false, true] {
        for name in Labelled::NAMES {
            let case = format!("{name}, info label: {info}");
            let (window, log, labelled) = mount_labelled(cx, move |labelled, log, cx| {
                let handle = labelled.handle(name, cx);
                vec![
                    clickable_row(log, label_for(info, &handle)),
                    labelled.control(name, None, log),
                    Button::new("other").label("Other").into_any_element(),
                ]
            });
            on(cx, window, |window, cx| {
                let handle = labelled.handle(name, cx);
                let check = |window: &Window, log: &Log, cx: &App, by: &str| {
                    assert!(handle.is_focused(window), "{case}, by {by}");
                    assert_eq!(taken(log), [""; 0], "{case}, by {by}");
                    assert!(!labelled.dropdown.read(cx).is_open(), "{case}, by {by}");
                };
                key(window, "alt-n", cx);
                check(window, &log, cx, "key");
                window.click("other", cx);
                assert!(!handle.is_focused(window), "{case}");
                window.click(label_text(info), cx);
                settle(window, cx);
                check(window, &log, cx, "click");
                hold_alt(window, true, cx);
                assert_eq!(underlines(window), 1, "{case}");
            });
        }
    }
}

#[gpui_kit::test]
fn a_label_without_an_id_focuses_its_control_too(cx: &mut TestAppContext) {
    let (window, log, labelled) = mount_labelled(cx, |labelled, log, cx| {
        let handle = labelled.handle("Input", cx);
        let label = Label::new("Name").required(true).for_control(&handle);
        vec![
            clickable_row(log, label),
            labelled.control("Input", None, log),
        ]
    });
    on(cx, window, |window, cx| {
        window.click("row", cx);
        assert!(labelled.handle("Input", cx).is_focused(window));
        assert_eq!(taken(&log), [""; 0]);
        // It has no access key.
        hold_alt(window, true, cx);
        assert_eq!(underlines(window), 0);
    });
}

#[gpui_kit::test]
fn the_info_button_is_not_part_of_the_label(cx: &mut TestAppContext) {
    use fluent_components::infolabel::part;
    let (window, _, labelled) = mount_labelled(cx, |labelled, log, cx| {
        vec![
            label_for(true, &labelled.handle("Input", cx)),
            labelled.control("Input", None, log),
        ]
    });
    on(cx, window, |window, cx| {
        window.click(part::INFO_BUTTON, cx);
        settle(window, cx);
        assert!(window.try_find(part::SURFACE).is_some());
        assert!(!labelled.handle("Input", cx).is_focused(window));
        key(window, "escape", cx);
        assert!(is_focused(window, part::INFO_BUTTON));
        key(window, "alt-n", cx);
        assert!(labelled.handle("Input", cx).is_focused(window));
        assert!(window.try_find(part::SURFACE).is_none());
    });
}

#[gpui_kit::test]
fn a_label_that_cannot_focus_a_control_does_nothing(cx: &mut TestAppContext) {
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Why {
        Disabled,
        NoControl,
        NotDrawn,
    }
    for info in [false, true] {
        for why in [Why::Disabled, Why::NoControl, Why::NotDrawn] {
            let case = format!("{why:?}, info label: {info}");
            let (window, log, labelled) = mount_labelled(cx, move |labelled, log, cx| {
                let handle = labelled.handle("Input", cx);
                let handle = (why != Why::NoControl).then_some(&handle);
                let off = why == Why::Disabled;
                let label = match info {
                    true => {
                        let label = InfoLabel::new("name-label", "Name").access_key('n');
                        match handle {
                            Some(handle) => label.for_control(handle),
                            None => label,
                        }
                        .disabled(off)
                        .into_any_element()
                    }
                    false => {
                        let label = Label::new("Name").with_id("name-label").access_key('n');
                        match handle {
                            Some(handle) => label.for_control(handle),
                            None => label,
                        }
                        .disabled(off)
                        .into_any_element()
                    }
                };
                let mut all = vec![clickable_row(log, label)];
                if why != Why::NotDrawn {
                    all.push(labelled.control("Input", None, log));
                }
                all
            });
            on(cx, window, |window, cx| {
                key(window, "alt-n", cx);
                assert!(is_focused(window, "document"), "{case}");
                window.click(label_text(info), cx);
                let handle = labelled.handle("Input", cx);
                assert!(!handle.is_focused(window), "{case}");
                // The row it is in is clicked, as through any text.
                assert_eq!(taken(&log), ["row"], "{case}");
                if why != Why::NotDrawn {
                    hold_alt(window, true, cx);
                    assert_eq!(underlines(window), 0, "{case}");
                }
            });
        }
    }
}

#[gpui_kit::test]
fn only_a_disabled_label_keeps_its_letter(cx: &mut TestAppContext) {
    for (off, drawn, pressed) in [
        (true, true, None),
        (false, false, Some("yes")),
        (true, false, None),
    ] {
        let (window, log, _) = mount_labelled(cx, move |labelled, log, cx| {
            let label = Label::new("Найти")
                .access_key('н')
                .for_control(&labelled.handle("Input", cx))
                .disabled(off);
            let mut all = vec![
                label.into_any_element(),
                button(log, "yes", "Yes", 'y').into_any_element(),
            ];
            if drawn {
                all.push(labelled.control("Input", None, log));
            }
            all
        });
        on(cx, window, |window, cx| {
            type_key(window, "y", "н", ALT, cx);
        });
        assert_eq!(taken(&log), Vec::from_iter(pressed), "{off} {drawn}");
    }
}

#[gpui_kit::test]
fn a_letter_a_label_shares(cx: &mut TestAppContext) {
    // With its own control, which then does what its key does.
    let (window, log, labelled) = mount_labelled(cx, |labelled, log, cx| {
        vec![
            label_for(false, &labelled.handle("Switch", cx)),
            labelled.control("Switch", Some('N'), log),
        ]
    });
    on(cx, window, |window, cx| {
        key(window, "alt-n", cx);
        assert_eq!(taken(&log), ["switch"]);
        assert!(labelled.switch.is_focused(window));
    });

    // With another control, which is not pressed.
    let (window, log, labelled) = mount_labelled(cx, |labelled, log, cx| {
        vec![
            label_for(false, &labelled.handle("Input", cx)),
            labelled.control("Input", None, log),
            button(log, "next", "Next", 'n').into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        for _ in 0..2 {
            key(window, "alt-n", cx);
            assert!(labelled.handle("Input", cx).is_focused(window));
            key(window, "alt-n", cx);
            assert!(is_focused(window, "next"));
        }
        assert_eq!(taken(&log), [""; 0]);
    });
}

#[gpui_kit::test]
fn the_release_of_a_labels_key_shows_its_control(cx: &mut TestAppContext) {
    let (window, _, labelled) = mount_labelled(cx, |labelled, log, cx| {
        let input = div()
            .id("input")
            .test_support()
            .child(labelled.control("Input", None, log))
            .into_any_element();
        let rows = fillers(0, 15)
            .chain([label_for(false, &labelled.handle("Input", cx)), input])
            .chain(fillers(20, 15));
        vec![
            div()
                .w(px(600.))
                .h(px(300.))
                .flex()
                .flex_col()
                .child(Page::new("page").title("Settings").children(rows))
                .into_any_element(),
        ]
    });
    #[derive(Debug)]
    enum Label {
        InView,
        Above,
        Below,
    }
    for label in [Label::InView, Label::Above, Label::Below] {
        on(cx, window, |window, cx| {
            window.blur(cx);
            match label {
                Label::InView => {
                    scroll_to_edge(window, cx, Region::Page, "input", px(-2.));
                    assert!(is_in_view(window, Region::Page, "name-label"));
                }
                Label::Above => {
                    scroll_out(window, cx, Region::Page, "input", true);
                }
                Label::Below => {
                    scroll_out(window, cx, Region::Page, "name-label", false);
                }
            }
            assert!(is_out_of_view(window, Region::Page, "input"));
        });
        press(cx, window, "alt-n");
        on(cx, window, |window, cx| {
            let input = labelled.handle("Input", cx);
            assert!(input.is_focused(window), "{label:?}");
            assert!(
                is_in_view(window, Region::Page, "name-label"),
                "{label:?}: nothing gets focus unseen"
            );
            release(window, "alt-n", cx);
            assert!(is_in_view(window, Region::Page, "input"), "{label:?}");
        });
    }
}

#[gpui_kit::test]
fn a_labels_key_leaves_a_tall_part_that_shows_its_control(cx: &mut TestAppContext) {
    // All of it is one part for the dialog, with nothing nearer to the control
    // to go by than the label.
    let handle = cx.update(|cx| cx.focus_handle());
    let control = handle.clone();
    let (window, _) = mount_rows(cx, Region::Tall, move |_, _, _| {
        vec![
            label_for(false, &control),
            div()
                .id("control")
                .test_support()
                .track_focus(&control)
                .size(px(20.))
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        scroll_to_edge(window, cx, Region::Tall, "name-label", px(80.));
        let before = bounds_of(window, "control");
        key(window, "alt-n", cx);
        release(window, "alt-n", cx);
        assert!(handle.is_focused(window));
        assert_eq!(bounds_of(window, "control"), before);
    });
}

#[gpui_kit::test]
fn a_labels_key_in_a_dialog_comes_before_a_binding(cx: &mut TestAppContext) {
    let (window, log, labelled) = mount_labelled(cx, |labelled, log, cx| {
        let children = vec![
            label_for(true, &labelled.handle("Dropdown", cx)),
            labelled.control("Dropdown", None, log),
        ];
        vec![Over::Modal.with(&DialogHandle::new(true), children)]
    });
    bind(cx, "alt-n", None);
    hear_everywhere(cx, &log);
    on(cx, window, |window, cx| {
        settle(window, cx);
        key(window, "alt-n", cx);
        assert!(labelled.handle("Dropdown", cx).is_focused(window));
    });
    cx.run_until_parked();
    assert_eq!(taken(&log), [""; 0]);
}

#[gpui_kit::test]
fn only_the_click_on_a_label_works_on_macos(cx: &mut TestAppContext) {
    let (window, _, labelled) = mount_labelled(cx, |labelled, log, cx| {
        vec![
            label_for(false, &labelled.handle("Input", cx)),
            labelled.control("Input", None, log),
        ]
    });
    set_os(cx, OperatingSystem::Mac);
    on(cx, window, |window, cx| {
        window.refresh();
        hold_alt(window, true, cx);
        assert_eq!(underlines(window), 0);
        hold_alt(window, false, cx);
        key(window, "alt-n", cx);
        assert!(is_focused(window, "document"));
        window.click("name-label", cx);
        assert!(labelled.handle("Input", cx).is_focused(window));
    });
}

#[gpui_kit::test]
fn a_click_clears_a_missed_release_so_typing_and_keys_work(cx: &mut TestAppContext) {
    // A dialog closes with nothing focused so key-up is not heard; clicking a
    // text field and typing the same letter within HELD must not swallow it.
    let dialog = DialogHandle::new(false);
    let field: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let (window, log) = mount_page(cx, {
        let dialog = dialog.clone();
        let field = field.clone();
        move |log, window, cx| {
            let input = window.use_keyed_state("text", cx, InputState::new);
            *field.borrow_mut() = Some(input.clone());
            let close = dialog.clone();
            let went = log.clone();
            vec![
                Input::new(&input).into_any_element(),
                button(log, "save", "Save", 's').into_any_element(),
                Dialog::new("dialog", &dialog)
                    .title("Dialog")
                    .action(Button::new("go").label("Go").access_key('g').on_click(
                        move |_, window, cx| {
                            went.borrow_mut().push("go".into());
                            close.close(window, cx);
                        },
                    ))
                    .into_any_element(),
            ]
        }
    });
    let input = field.borrow().clone().unwrap();
    on(cx, window, |window, cx| {
        window.blur(cx);
        settle(window, cx);
        dialog.open(window, cx);
        settle(window, cx);
        window.blur(cx);
        settle(window, cx);
        key(window, "alt-g", cx);
        assert!(!dialog.is_open());
        assert_eq!(taken(&log), ["go"]);
        assert!(window.focused(cx).is_none());
        window.click(fluent_components::input::part::FIELD, cx);
        settle(window, cx);
        window.dispatch_keystroke(Keystroke::parse("g").unwrap(), cx);
        settle(window, cx);
        assert_eq!(input.read(cx).value(), "g");

        // A plain letter pressed with nothing focused must not block a fresh
        // Alt+letter after clicking back into the window.
        window.blur(cx);
        settle(window, cx);
        key(window, "s", cx);
        window.click("document", cx);
        settle(window, cx);
        key(window, "alt-s", cx);
        assert_eq!(taken(&log), ["save"]);
    });
}

#[gpui_kit::test]
fn an_unreachable_control_behind_an_open_surface_does_not_block_its_key(cx: &mut TestAppContext) {
    let (window, log) = mount_app(cx, |log, _, _| {
        let hidden = div()
            .h_0()
            .overflow_hidden()
            .child(button(log, "hidden", "Найти", 'н'))
            .into_any_element();
        let children = vec![button(log, "yes", "Yes", 'y').into_any_element()];
        vec![
            hidden,
            Over::NonModal.with(&DialogHandle::new(true), children),
        ]
    });
    bind(cx, "alt-y", Some("App"));
    on(cx, window, |window, cx| {
        window.click("yes", cx);
        taken(&log);
        type_key(window, "y", "н", ALT, cx);
    });
    assert_eq!(taken(&log), ["yes"]);
}

#[gpui_kit::test]
fn an_open_menu_jumps_to_turkish_capitals_too(cx: &mut TestAppContext) {
    let logged = |log: &Log, id: &'static str, text: &'static str| {
        let log = log.clone();
        MenuItem::new(id, text).on_click(move |_, _, _| log.borrow_mut().push(id.into()))
    };
    let (window, log) = mount_page(cx, move |log, _, _| {
        vec![
            Menu::new("menu")
                .trigger(Button::new("more").label("More").access_key('m'))
                .item(logged(log, "other", "Aç"))
                .item(logged(log, "cancel", "İptal"))
                .item(logged(log, "light", "Işık"))
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        let none = Modifiers::default();
        key(window, "alt-m", cx);
        type_key(window, "i", "i", none, cx);
        key(window, "enter", cx);
        assert_eq!(taken(&log), ["cancel"]);

        key(window, "alt-m", cx);
        type_key(window, "i", "ı", none, cx);
        key(window, "enter", cx);
        assert_eq!(taken(&log), ["light"]);
    });
}

// --- a surface of the application's own ------------------------------------------

const REACHES: [AccessKeyReach; 4] = [
    AccessKeyReach::WhileFocused,
    AccessKeyReach::Anywhere,
    AccessKeyReach::Trapping,
    AccessKeyReach::Modal,
];

/// A floating window the application draws itself, `top` from the top, with its
/// focus on `focus`.
fn floating(
    focus: &FocusHandle,
    reach: AccessKeyReach,
    top: f32,
    children: impl IntoIterator<Item = AnyElement>,
) -> AnyElement {
    let content = div()
        .track_focus(focus)
        .absolute()
        .top(px(top))
        .left(px(200.))
        .children(children);
    deferred(AccessKeySurface::new(focus, content).with_reach(reach)).into_any_element()
}

#[gpui_kit::test]
fn an_applications_own_surface_has_its_keys_before_the_windows_bindings(cx: &mut TestAppContext) {
    use gpui_kit::base::FocusTrapElement as _;
    for os in PLATFORMS {
        for reach in [None].into_iter().chain(REACHES.map(Some)) {
            let focus = cx.update(|cx| cx.focus_handle());
            let (window, log) = mount_app(cx, move |log, _, _| {
                let content =
                    div()
                        .focus_trap("trap", &focus)
                        .child(button(log, "case", "Match case", 'c'));
                vec![match reach {
                    Some(reach) => AccessKeySurface::new(&focus, content)
                        .with_reach(reach)
                        .into_any_element(),
                    None => content.into_any_element(),
                }]
            });
            set_os(cx, os);
            for context in [None, Some("App")] {
                bind(cx, "alt-c", context);
                on(cx, window, |window, cx| {
                    window.click("case", cx);
                    assert_eq!(taken(&log), ["case"]);
                    key(window, "alt-c", cx);
                });
                let first = if reach.is_some() { "case" } else { "window" };
                assert_eq!(taken(&log), [first], "{reach:?} in {context:?} on {os:?}");
                cx.update(|cx| cx.clear_key_bindings());
            }
        }
    }
}

/// The page has Zoom on Alt+Z, a bound Bold on Alt+B and Find on Alt+F, which a
/// menu of the bar has too. The surface has Apply on Alt+A, Build on Alt+B and
/// Forward on Alt+F.
fn mount_floating(
    cx: &mut TestAppContext,
    reach: AccessKeyReach,
) -> (AnyWindowHandle, Log, Rc<std::cell::Cell<bool>>) {
    let is_open = Rc::new(std::cell::Cell::new(true));
    let open = is_open.clone();
    let focus = cx.update(|cx| cx.focus_handle());
    let (window, log) = mount_app(cx, move |log, _, _| {
        let mut all = vec![
            bar().into_any_element(),
            button(log, "zoom", "Zoom", 'z').into_any_element(),
            button(log, "find", "Find", 'f').into_any_element(),
        ];
        if open.get() {
            all.push(floating(
                &focus,
                reach,
                200.,
                [
                    button(log, "apply", "Apply", 'a').into_any_element(),
                    button(log, "build", "Build", 'b').into_any_element(),
                    button(log, "forward", "Forward", 'f').into_any_element(),
                ],
            ));
        }
        all
    });
    bind(cx, "alt-b", Some("App"));
    (window, log, is_open)
}

#[gpui_kit::test]
fn the_reach_of_a_surface_says_which_letters_answer(cx: &mut TestAppContext) {
    for reach in REACHES {
        let is_closed = matches!(reach, AccessKeyReach::Trapping | AccessKeyReach::Modal);
        let (window, log, _) = mount_floating(cx, reach);
        let pressed = |from: &'static str, typed: &str, cx: &mut TestAppContext| {
            on(cx, window, |window, cx| {
                window.click(from, cx);
                settle(window, cx);
                taken(&log);
                key(window, typed, cx);
                assert!(!is_file_open(window), "{typed} from {from}, {reach:?}");
            });
            taken(&log)
        };
        // With the keyboard in it, its own come first.
        assert_eq!(pressed("apply", "alt-a", cx), ["apply"], "{reach:?}");
        assert_eq!(pressed("apply", "alt-b", cx), ["build"], "{reach:?}");
        assert_eq!(pressed("apply", "alt-f", cx), ["forward"], "{reach:?}");
        let page: &[&str] = if is_closed { &[] } else { &["zoom"] };
        assert_eq!(pressed("apply", "alt-z", cx), page, "{reach:?}");

        // With the keyboard on the page.
        let (alone, shared, bound, page): (&[&str], _, _, &[&str]) = match reach {
            AccessKeyReach::Anywhere => (&["apply"], "find", "window", &["zoom"]),
            AccessKeyReach::Modal => (&["apply"], "forward", "build", &[]),
            _ => (&[], "find", "window", &["zoom"]),
        };
        assert_eq!(pressed("zoom", "alt-a", cx), alone, "{reach:?}");
        assert_eq!(pressed("zoom", "alt-f", cx), [shared], "{reach:?}");
        assert_eq!(pressed("zoom", "alt-b", cx), [bound], "{reach:?}");
        assert_eq!(pressed("zoom", "alt-z", cx), page, "{reach:?}");
        cx.update(|cx| cx.clear_key_bindings());
    }
}

#[gpui_kit::test]
fn a_modal_surface_of_the_applications_own_hides_the_page_and_the_bar(cx: &mut TestAppContext) {
    let (window, _, is_open) = mount_floating(cx, AccessKeyReach::Modal);
    on(cx, window, |window, cx| {
        hold_alt(window, true, cx);
        assert_eq!(underlines(window), 3);
        hold_alt(window, false, cx);
        for typed in ["alt", "f10"] {
            key(window, typed, cx);
            assert!(!is_focused(window, "file"), "{typed}");
        }
        // Closed, it leaves nothing behind.
        is_open.set(false);
        settle(window, cx);
        hold_alt(window, true, cx);
        assert_eq!(underlines(window), 3);
        // Alt pressed and let go of alone is the bar's again.
        hold_alt(window, false, cx);
        assert!(is_focused(window, "file"));
    });
}

#[gpui_kit::test]
fn a_closed_surface_of_the_applications_own_leaves_nothing_behind(cx: &mut TestAppContext) {
    for reach in REACHES {
        let (window, log, is_open) = mount_floating(cx, reach);
        on(cx, window, |window, cx| {
            window.click("apply", cx);
            taken(&log);
            is_open.set(false);
            settle(window, cx);
            window.click("document", cx);
            for typed in ["alt-a", "alt-z", "alt-f", "alt-b"] {
                key(window, typed, cx);
            }
            assert_eq!(taken(&log), ["zoom", "find", "window"], "{reach:?}");
        });
        cx.update(|cx| cx.clear_key_bindings());
    }
}

#[gpui_kit::test]
fn of_two_surfaces_the_one_with_focus_or_the_modal_one_comes_first(cx: &mut TestAppContext) {
    use AccessKeyReach::{Anywhere, Modal, WhileFocused};
    // Both have Save. Of the letters S, G, K and Z, each works the one here with
    // focus on the page, in the first and in the second.
    let cases = [
        (
            [WhileFocused, Anywhere],
            [
                ["second", "", "second-only", "page"],
                ["first", "first-only", "second-only", "page"],
                ["second", "", "second-only", "page"],
            ],
        ),
        // The one drawn over the other comes first.
        (
            [Anywhere, Anywhere],
            [
                ["second", "first-only", "second-only", "page"],
                ["first", "first-only", "second-only", "page"],
                ["second", "first-only", "second-only", "page"],
            ],
        ),
        // It is over the first, which is behind it even with focus.
        (
            [Anywhere, Modal],
            [
                ["second", "", "second-only", ""],
                ["second", "", "second-only", ""],
                ["second", "", "second-only", ""],
            ],
        ),
        // A tool opened over a modal surface has its own.
        (
            [Modal, WhileFocused],
            [
                ["first", "first-only", "", ""],
                ["first", "first-only", "", ""],
                ["second", "first-only", "second-only", ""],
            ],
        ),
    ];
    for (reaches, expected) in cases {
        let handles = cx.update(|cx| [cx.focus_handle(), cx.focus_handle()]);
        let (window, log) = mount_app(cx, move |log, _, _| {
            let surface = |index: usize, ids: [&'static str; 2], label, key| {
                let children = [
                    button(log, ids[0], "Save", 's').into_any_element(),
                    button(log, ids[1], label, key).into_any_element(),
                ];
                floating(
                    &handles[index],
                    reaches[index],
                    100. + 150. * index as f32,
                    children,
                )
            };
            vec![
                button(log, "page", "Zoom", 'z').into_any_element(),
                surface(0, ["first", "first-only"], "Go", 'g'),
                surface(1, ["second", "second-only"], "Keep", 'k'),
            ]
        });
        for (from, expected) in ["document", "first", "second"].into_iter().zip(expected) {
            on(cx, window, |window, cx| {
                let pressed = ["alt-s", "alt-g", "alt-k", "alt-z"].map(|typed| {
                    window.click(from, cx);
                    settle(window, cx);
                    taken(&log);
                    key(window, typed, cx);
                    taken(&log).join("+")
                });
                assert_eq!(pressed, expected, "{reaches:?} from {from}");
            });
        }
    }
}

#[gpui_kit::test]
fn a_surface_of_the_applications_own_works_in_a_dialog(cx: &mut TestAppContext) {
    // One that is deferred is painted once the dialog's layer is done.
    let cases = REACHES.map(|reach| [(reach, false), (reach, true)]);
    for (reach, is_deferred) in cases.into_iter().flatten() {
        let focus = cx.update(|cx| cx.focus_handle());
        let dialog = DialogHandle::new(true);
        let (window, log) = mount_app(cx, move |log, _, _| {
            let inner = div()
                .track_focus(&focus)
                .child(button(log, "inner", "Save", 's'))
                .child(button(log, "inner-only", "Keep", 'k'));
            let inner = AccessKeySurface::new(&focus, inner).with_reach(reach);
            let inner = if is_deferred {
                deferred(inner).with_priority(5000).into_any_element()
            } else {
                inner.into_any_element()
            };
            vec![
                button(log, "page", "Zoom", 'z').into_any_element(),
                Dialog::new("dialog", &dialog)
                    .title("Dialog")
                    .child(button(log, "outer", "Save", 's'))
                    .child(button(log, "outer-only", "Go", 'g'))
                    .child(inner)
                    .into_any_element(),
            ]
        });
        for keys in ["alt-s", "alt-g", "alt-k"] {
            bind(cx, keys, Some("App"));
        }
        // The window's binding of a letter runs where no surface has it.
        let expected = match reach {
            AccessKeyReach::Trapping => [
                ["outer", "outer-only", "window", ""],
                ["inner", "window", "inner-only", ""],
            ],
            AccessKeyReach::Modal => [["inner", "window", "inner-only", ""]; 2],
            AccessKeyReach::Anywhere => [
                ["outer", "outer-only", "inner-only", ""],
                ["inner", "outer-only", "inner-only", ""],
            ],
            _ => [
                ["outer", "outer-only", "window", ""],
                ["inner", "outer-only", "inner-only", ""],
            ],
        };
        for (from, expected) in ["outer", "inner"].into_iter().zip(expected) {
            on(cx, window, |window, cx| {
                let pressed = ["alt-s", "alt-g", "alt-k", "alt-z"].map(|typed| {
                    window.click(from, cx);
                    settle(window, cx);
                    taken(&log);
                    key(window, typed, cx);
                    taken(&log).join("+")
                });
                assert_eq!(
                    pressed, expected,
                    "{reach:?}, deferred: {is_deferred}, from {from}"
                );
            });
        }
        on(cx, window, |window, cx| {
            hold_alt(window, true, cx);
            let count = if reach == AccessKeyReach::Modal { 2 } else { 4 };
            assert_eq!(
                underlines(window),
                count,
                "{reach:?}, deferred: {is_deferred}"
            );
            hold_alt(window, false, cx);
        });
        cx.update(|cx| cx.clear_key_bindings());
    }
}

#[gpui_kit::test]
fn a_disabled_control_in_a_deferred_surface_in_a_dialog_keeps_its_letter(cx: &mut TestAppContext) {
    let focus = cx.update(|cx| cx.focus_handle());
    let dialog = DialogHandle::new(true);
    let (window, log) = mount_app(cx, move |log, _, _| {
        let inner = floating(
            &focus,
            AccessKeyReach::WhileFocused,
            0.,
            [button(log, "off", "Найти", 'н')
                .disabled(true)
                .into_any_element()],
        );
        let children = vec![button(log, "yes", "Yes", 'y').into_any_element(), inner];
        vec![Over::Modal.with(&dialog, children)]
    });
    on(cx, window, |window, cx| {
        window.click("yes", cx);
        taken(&log);
        type_key(window, "y", "н", ALT, cx);
        assert_eq!(taken(&log), [""; 0]);
        let_go(window, "y", cx);
        key(window, "alt-y", cx);
        assert_eq!(taken(&log), ["yes"]);
    });
}

#[gpui_kit::test]
fn a_surface_changes_nothing_but_the_letters_of_what_it_is_around(cx: &mut TestAppContext) {
    let mut found = Vec::new();
    for is_wrapped in [false, true] {
        let focus = cx.update(|cx| cx.focus_handle());
        let (window, _) = mount_page(cx, move |log, _, _| {
            // A flex item, whose place is up to the row around it.
            let surface = div()
                .id("surface")
                .test_support()
                .role(Role::Group)
                .track_focus(&focus)
                .flex_1()
                .mt(px(7.))
                .child(button(log, "one", "One", 'o'))
                .child(Button::new("two").label("Two"));
            let surface = if is_wrapped {
                AccessKeySurface::new(&focus, surface).into_any_element()
            } else {
                surface.into_any_element()
            };
            let row = div().flex().w(px(300.)).h(px(100.)).child(surface);
            vec![row.child(div().w(px(40.))).into_any_element()]
        });
        common::enable_a11y(cx, window);
        on(cx, window, |window, cx| {
            settle(window, cx);
            let bounds = ["surface", "one", "two"].map(|id| bounds_of(window, id));
            let mut stops = Vec::new();
            for _ in 0..3 {
                key(window, "tab", cx);
                stops.push(["one", "two"].map(|id| is_focused(window, id)));
            }
            let tree = window.debug_a11y_tree_json().unwrap();
            let mut tree: Value = serde_json::from_str(&tree).unwrap();
            // The window's own number is in the ids, and the time in the frame.
            tree["frame"].take();
            for node in tree["nodes"].as_object_mut().unwrap().values_mut() {
                node["accesskit_id"].take();
            }
            found.push((bounds, stops, tree));
        });
    }
    assert_eq!(found[0], found[1]);
}

/// A menu bar in a surface has the window's keys, as one in a non-modal dialog
/// does.
#[gpui_kit::test]
fn a_menu_bar_in_a_surface_answers_unless_something_hides_it(cx: &mut TestAppContext) {
    let kinds = Kind::all().filter(|kind| {
        // The drawer covers the page, and with it the click below.
        !matches!(kind, Kind::Fluent(Over::ModalDrawer | Over::AlertDrawer))
    });
    for kind in kinds {
        let focus = cx.update(|cx| cx.focus_handle());
        let dialog = DialogHandle::new(true);
        let (window, _) = mount_app(cx, move |log, _, _| {
            let children = vec![
                bar().into_any_element(),
                button(log, "in", "In", 'i').into_any_element(),
            ];
            vec![match kind {
                Kind::Fluent(over) => over.with(&dialog, children),
                Kind::Own(reach) => floating(&focus, reach, 200., children),
            }]
        });
        // One that traps focus has only its controls' letters.
        let is_open = !matches!(
            kind,
            Kind::Fluent(Over::TrappingPopover | Over::TrappingTeaching)
                | Kind::Own(AccessKeyReach::Trapping)
        );
        on(cx, window, |window, cx| {
            window.click("in", cx);
            settle(window, cx);
            key(window, "alt-f", cx);
            assert_eq!(is_file_open(window), is_open, "{kind:?}");
        });
        if matches!(kind, Kind::Own(_)) {
            on(cx, window, |window, cx| {
                key(window, "escape", cx);
                key(window, "escape", cx);
                window.click("document", cx);
                settle(window, cx);
                key(window, "alt-f", cx);
                assert!(is_file_open(window), "{kind:?} from the page");
            });
        }
    }
}

#[gpui_kit::test]
fn a_surface_that_answers_from_anywhere_comes_before_the_menu_bar(cx: &mut TestAppContext) {
    for reach in REACHES {
        let focus = cx.update(|cx| cx.focus_handle());
        let (window, log) = mount_page(cx, move |log, _, _| {
            let children = [button(log, "forward", "Forward", 'f').into_any_element()];
            vec![
                bar().into_any_element(),
                floating(&focus, reach, 200., children),
            ]
        });
        on(cx, window, |window, cx| {
            key(window, "alt-f", cx);
            let answers = matches!(reach, AccessKeyReach::Anywhere | AccessKeyReach::Modal);
            let pressed: &[&str] = if answers { &["forward"] } else { &[] };
            assert_eq!(taken(&log), pressed, "{reach:?}");
            assert_eq!(is_file_open(window), !answers, "{reach:?}");
        });
    }
}

#[gpui_kit::test]
fn a_popover_beside_a_modal_drawer_has_its_keys_while_it_has_focus(cx: &mut TestAppContext) {
    let (window, log) = mount_app(cx, |log, _, _| {
        let half =
            gpui_kit::Bounds::new(point(px(320.), px(0.)), gpui_kit::size(px(320.), px(480.)));
        vec![
            Popover::new("popover")
                .trigger(Button::new("details").label("Details"))
                .child(button(log, "in-popover", "Save", 's'))
                .into_any_element(),
            Drawer::new("drawer")
                .open(true)
                .within(half)
                .child(button(log, "in-drawer", "Send", 's'))
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        settle(window, cx);
        key(window, "alt-s", cx);
        assert_eq!(taken(&log), ["in-drawer"]);
        window.click("details", cx);
        settle(window, cx);
        key(window, "alt-s", cx);
        assert_eq!(taken(&log), ["in-popover"]);
    });
}

#[gpui_kit::test]
fn a_popover_and_a_bar_in_a_modal_surface_are_not_behind_it(cx: &mut TestAppContext) {
    let focus = cx.update(|cx| cx.focus_handle());
    let (window, log) = mount_app(cx, move |log, _, _| {
        let popover = Popover::new("popover")
            .open(true)
            .trigger(Button::new("details").label("Details"))
            .child(button(log, "in-popover", "Save", 's'))
            .into_any_element();
        vec![
            button(log, "page", "Zoom", 'z').into_any_element(),
            floating(
                &focus,
                AccessKeyReach::Modal,
                200.,
                [bar().into_any_element(), popover],
            ),
        ]
    });
    bind(cx, "alt-s", Some("App"));
    on(cx, window, |window, cx| {
        hold_alt(window, true, cx);
        // File and Save.
        assert_eq!(underlines(window), 2);
        hold_alt(window, false, cx);
        window.click("in-popover", cx);
        taken(&log);
        key(window, "alt-s", cx);
        assert_eq!(taken(&log), ["in-popover"]);
        key(window, "alt-z", cx);
        assert_eq!(taken(&log), [""; 0]);
        key(window, "alt-f", cx);
        assert!(is_file_open(window));
    });
}

#[gpui_kit::test]
fn a_disabled_control_behind_a_surface_of_the_applications_own_keeps_nothing(
    cx: &mut TestAppContext,
) {
    for reach in REACHES {
        let focus = cx.update(|cx| cx.focus_handle());
        let (window, log) = mount_page(cx, move |log, _, _| {
            vec![
                button(log, "off", "Найти", 'н')
                    .disabled(true)
                    .into_any_element(),
                floating(
                    &focus,
                    reach,
                    200.,
                    [button(log, "yes", "Yes", 'y').into_any_element()],
                ),
            ]
        });
        on(cx, window, |window, cx| {
            window.click("yes", cx);
            taken(&log);
            type_key(window, "y", "н", ALT, cx);
        });
        // Where the page is in reach the disabled control has the typed letter.
        let is_closed = matches!(reach, AccessKeyReach::Trapping | AccessKeyReach::Modal);
        let pressed: &[&str] = if is_closed { &["yes"] } else { &[] };
        assert_eq!(taken(&log), pressed, "{reach:?}");
    }
}

#[gpui_kit::test]
fn a_surface_of_the_applications_own_does_nothing_on_macos(cx: &mut TestAppContext) {
    for reach in REACHES {
        let (window, log, _) = mount_floating(cx, reach);
        set_os(cx, OperatingSystem::Mac);
        on(cx, window, |window, cx| {
            window.click("apply", cx);
            taken(&log);
            hold_alt(window, true, cx);
            assert_eq!(underlines(window), 0, "{reach:?}");
            hold_alt(window, false, cx);
            for typed in ["alt-a", "alt-z", "alt-b"] {
                key(window, typed, cx);
            }
            assert_eq!(taken(&log), ["window"], "{reach:?}");
        });
        cx.update(|cx| cx.clear_key_bindings());
    }
}

// --- the underlines of a surface ----------------------------------------------------

/// A surface over the page: one of the library's or the application's own.
#[derive(Clone, Copy, Debug)]
enum Kind {
    Fluent(Over),
    Own(AccessKeyReach),
}

impl Kind {
    fn all() -> impl Iterator<Item = Self> {
        let fluent = Over::ALL.map(Self::Fluent).into_iter();
        fluent.chain(REACHES.map(Self::Own))
    }

    fn hides_the_page(self) -> bool {
        match self {
            Self::Fluent(over) => over.is_modal(),
            Self::Own(reach) => reach == AccessKeyReach::Modal,
        }
    }
}

/// How many letters the page of [`mount_opening`] has, and its surface.
const ON_PAGE: usize = 2;
const IN_SURFACE: usize = 3;

/// A page with Zoom on Alt+Z and Open on Alt+O, which opens the surface. That
/// has a label on Alt+N, Send on Alt+S and Leave on Alt+L, which closes it. It is
/// open while the cell says so.
fn mount_opening(
    cx: &mut TestAppContext,
    kind: Kind,
    is_open: bool,
) -> (AnyWindowHandle, Rc<std::cell::Cell<bool>>) {
    let is_open = Rc::new(std::cell::Cell::new(is_open));
    let dialog = DialogHandle::new(true);
    let (focus, name) = cx.update(|cx| (cx.focus_handle(), cx.focus_handle()));
    let (window, _) = mount_page(cx, {
        let is_open = is_open.clone();
        move |log, _, _| {
            let turn = |id: &'static str, label: &'static str, key: char, to: bool| {
                let is_open = is_open.clone();
                Button::new(id)
                    .label(label)
                    .access_key(key)
                    .on_click(move |_, window, _| {
                        is_open.set(to);
                        window.refresh();
                    })
                    .into_any_element()
            };
            let mut all = vec![
                button(log, "zoom", "Zoom", 'z').into_any_element(),
                turn("open", "Open", 'o', true),
            ];
            if is_open.get() {
                let children = vec![
                    Label::new("Name")
                        .access_key('n')
                        .for_control(&name)
                        .into_any_element(),
                    div().size(px(10.)).track_focus(&name).into_any_element(),
                    button(log, "send", "Send", 's').into_any_element(),
                    turn("leave", "Leave", 'l', false),
                ];
                all.push(match kind {
                    Kind::Fluent(over) => over.with(&dialog, children),
                    Kind::Own(reach) => floating(&focus, reach, 200., children),
                });
            }
            all
        }
    });
    (window, is_open)
}

/// A button that opens `dialog`.
fn open_button(id: &'static str, label: &'static str, dialog: &DialogHandle) -> Button {
    let dialog = dialog.clone();
    Button::new(id)
        .label(label)
        .on_click(move |_, window, cx| dialog.open(window, cx))
}

/// Draws the frames of a surface that opens. Each that has it has `count`
/// underlines.
fn draw_opening(window: &mut Window, count: usize, what: &str, cx: &mut App) {
    let mut frames = 0;
    for _ in 0..4 {
        window.render_frame(cx);
        if window.try_find("send").is_some() {
            frames += 1;
            assert_eq!(underlines(window), count, "{what}, frame {frames}");
        }
    }
    assert!(frames > 0, "{what} is open");
}

#[gpui_kit::test]
fn a_surface_the_keyboard_opened_underlines_its_letters_until_it_closes(cx: &mut TestAppContext) {
    for os in PLATFORMS {
        for kind in Kind::all() {
            for typed in ["enter", "alt-o"] {
                let what = format!("{kind:?} with {typed} on {os:?}");
                let (window, _) = mount_opening(cx, kind, false);
                set_os(cx, os);
                on(cx, window, |window, cx| {
                    tab_to(window, "open", cx);
                    assert_eq!(underlines(window), 0, "{what}");
                    window.press(typed, cx);
                    draw_opening(window, IN_SURFACE, &what, cx);
                    // Whatever is done in it, and with Alt pressed and let go.
                    window.click("send", cx);
                    settle(window, cx);
                    assert_eq!(underlines(window), IN_SURFACE, "{what}, clicked in");
                    let page = if kind.hides_the_page() { 0 } else { ON_PAGE };
                    hold_alt(window, true, cx);
                    assert_eq!(underlines(window), IN_SURFACE + page, "{what}, Alt held");
                    hold_alt(window, false, cx);
                    assert_eq!(underlines(window), IN_SURFACE, "{what}, Alt let go");
                    // The next opening is one of its own.
                    window.click("leave", cx);
                    settle(window, cx);
                    assert_eq!(underlines(window), 0, "{what}, closed");
                    window.click("open", cx);
                    draw_opening(window, 0, &format!("{what}, then clicked"), cx);
                });
            }
        }
    }
}

#[gpui_kit::test]
fn a_surface_the_pointer_opened_underlines_its_letters_once_alt_is_pressed(
    cx: &mut TestAppContext,
) {
    for kind in Kind::all() {
        let what = format!("{kind:?}");
        let (window, _) = mount_opening(cx, kind, false);
        on(cx, window, |window, cx| {
            window.click("open", cx);
            draw_opening(window, 0, &what, cx);
            // Other keys do not count, once it is open.
            window.click("send", cx);
            key(window, "tab", cx);
            assert_eq!(underlines(window), 0, "{what}, Tab");
            let page = if kind.hides_the_page() { 0 } else { ON_PAGE };
            hold_alt(window, true, cx);
            assert_eq!(underlines(window), IN_SURFACE + page, "{what}, Alt held");
            hold_alt(window, false, cx);
            assert_eq!(underlines(window), IN_SURFACE, "{what}, Alt let go");
            window.click("send", cx);
            settle(window, cx);
            assert_eq!(underlines(window), IN_SURFACE, "{what}, clicked in");
            window.click("leave", cx);
            settle(window, cx);
            assert_eq!(underlines(window), 0, "{what}, closed");
            window.click("open", cx);
            draw_opening(window, 0, &format!("{what}, again"), cx);
        });
    }
}

#[gpui_kit::test]
fn alt_pressed_and_let_go_between_two_frames_counts(cx: &mut TestAppContext) {
    for kind in Kind::all() {
        let (window, _) = mount_opening(cx, kind, false);
        on(cx, window, |window, cx| {
            window.click("open", cx);
            draw_opening(window, 0, &format!("{kind:?}"), cx);
            window.click("send", cx);
            for modifiers in [ALT, Modifiers::default()] {
                let event = ModifiersChangedEvent {
                    modifiers,
                    capslock: Default::default(),
                };
                window.dispatch_event(PlatformInput::ModifiersChanged(event), cx);
            }
            settle(window, cx);
            assert_eq!(underlines(window), IN_SURFACE, "{kind:?}");
        });
    }
}

#[gpui_kit::test]
fn alt_that_was_not_pressed_alone_does_not_stay_underlined(cx: &mut TestAppContext) {
    let control = Modifiers {
        control: true,
        ..Modifiers::default()
    };
    let both = Modifiers {
        alt: true,
        ..control
    };
    for kind in Kind::all() {
        let what = format!("{kind:?}");
        let (window, _) = mount_opening(cx, kind, false);
        on(cx, window, |window, cx| {
            window.click("open", cx);
            draw_opening(window, 0, &what, cx);
            window.click("send", cx);
            // AltGr on Windows, which lets go of its Ctrl first, with and
            // without a frame in between.
            for is_drawn in [false, true] {
                for modifiers in [control, both, ALT, Modifiers::default()] {
                    window.change_modifiers(modifiers, cx);
                    if is_drawn {
                        settle(window, cx);
                    }
                }
                settle(window, cx);
                assert_eq!(underlines(window), 0, "{what}, AltGr, drawn: {is_drawn}");
            }
        });
        // Alt was pressed in another window and is held on the way here.
        let other = mount(cx, SMALL_WINDOW, |_, _| Vec::new());
        activate(cx, other);
        on(cx, window, |window, cx| {
            window.change_modifiers(ALT, cx);
        });
        activate(cx, window);
        on(cx, window, |window, cx| {
            let moved = gpui_kit::MouseMoveEvent {
                position: point(px(1.), px(1.)),
                modifiers: ALT,
                ..Default::default()
            };
            window.dispatch_event(PlatformInput::MouseMove(moved), cx);
            settle(window, cx);
            hold_alt(window, false, cx);
            assert_eq!(underlines(window), 0, "{what}, from another window");
            // Pressed here it counts.
            tap_alt(window, cx);
            assert_eq!(underlines(window), IN_SURFACE, "{what}");
        });
    }
}

#[gpui_kit::test]
fn alt_with_nothing_focused_underlines_nothing(cx: &mut TestAppContext) {
    let (window, _) = mount_opening(cx, Kind::Own(AccessKeyReach::WhileFocused), false);
    on(cx, window, |window, cx| {
        window.click("open", cx);
        settle(window, cx);
        window.click("send", cx);
        window.blur(cx);
        settle(window, cx);
    });
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        settle(window, cx);
        assert!(window.focused(cx).is_none());
        hold_alt(window, true, cx);
        assert_eq!(underlines(window), 0);
        // Given focus while it is held, as the letters of the page they show.
        window.click("send", cx);
        settle(window, cx);
        hold_alt(window, false, cx);
        tap_alt(window, cx);
        assert_eq!(underlines(window), IN_SURFACE);
    });
}

#[gpui_kit::test]
fn a_surface_in_one_window_leaves_the_underlines_of_another(cx: &mut TestAppContext) {
    let kind = Kind::Own(AccessKeyReach::Modal);
    let (first, _) = mount_opening(cx, kind, false);
    let (second, _) = mount_opening(cx, kind, false);
    on(cx, first, |window, cx| {
        tab_to(window, "open", cx);
        key(window, "enter", cx);
        assert_eq!(underlines(window), IN_SURFACE);
    });
    on(cx, second, |window, cx| {
        settle(window, cx);
        assert_eq!(underlines(window), 0);
        window.click("open", cx);
        settle(window, cx);
        assert_eq!(underlines(window), 0);
        tap_alt(window, cx);
        assert_eq!(underlines(window), IN_SURFACE);
        window.click("leave", cx);
        settle(window, cx);
        assert_eq!(underlines(window), 0);
    });
    on(cx, first, |window, cx| {
        settle(window, cx);
        assert_eq!(underlines(window), IN_SURFACE);
    });
}

#[gpui_kit::test]
fn a_surface_the_program_opened_goes_by_the_last_input(cx: &mut TestAppContext) {
    for kind in Kind::all() {
        let what = format!("{kind:?}");
        // In the window's first frame there was no input yet.
        let (window, is_open) = mount_opening(cx, kind, true);
        on(cx, window, |window, cx| {
            assert_eq!(underlines(window), 0, "{what} from the start");
            for typed in [true, false] {
                is_open.set(false);
                settle(window, cx);
                if typed {
                    key(window, "a", cx);
                } else {
                    window.click("zoom", cx);
                }
                // Its first frame is one of those looked at.
                is_open.set(true);
                let count = if typed { IN_SURFACE } else { 0 };
                draw_opening(window, count, &format!("{what}, typed: {typed}"), cx);
            }
        });
    }
}

#[gpui_kit::test]
fn a_surface_that_opens_while_alt_is_held_keeps_its_underlines(cx: &mut TestAppContext) {
    for kind in Kind::all() {
        let what = format!("{kind:?}");
        let (window, _) = mount_opening(cx, kind, false);
        on(cx, window, |window, cx| {
            hold_alt(window, true, cx);
            assert_eq!(underlines(window), ON_PAGE, "{what}");
            window.click("open", cx);
            settle(window, cx);
            window.click("send", cx);
            hold_alt(window, false, cx);
            assert_eq!(underlines(window), IN_SURFACE, "{what}");
        });
    }
}

/// A dialog `outer` with Keep on Alt+K, a popover that Details on Alt+D opens,
/// with Inside on Alt+I, and More on Alt+M, which opens the dialog `inner` with
/// Accept on Alt+A.
fn mount_nested(cx: &mut TestAppContext) -> (AnyWindowHandle, DialogHandle, DialogHandle) {
    let outer = DialogHandle::new(false);
    let inner = DialogHandle::new(false);
    let (window, _) = mount_page(cx, {
        let (outer, inner) = (outer.clone(), inner.clone());
        move |log, _, _| {
            vec![
                open_button("first", "First", &outer)
                    .access_key('f')
                    .into_any_element(),
                Dialog::new("outer", &outer)
                    .title("Outer")
                    .child(button(log, "keep", "Keep", 'k'))
                    .child(
                        Popover::new("popover")
                            .trigger(Button::new("details").label("Details").access_key('d'))
                            .child(button(log, "inside", "Inside", 'i')),
                    )
                    .child(open_button("more", "More", &inner).access_key('m'))
                    .into_any_element(),
                Dialog::new("inner", &inner)
                    .title("Inner")
                    .child(button(log, "accept", "Accept", 'a'))
                    .into_any_element(),
            ]
        }
    });
    (window, outer, inner)
}

#[gpui_kit::test]
fn each_of_two_surfaces_goes_by_how_it_was_opened_itself(cx: &mut TestAppContext) {
    // The letters of the outer dialog. The popover and the inner one have one.
    const OUTER: usize = 3;
    let press = |window: &mut Window, id: &'static str, by_key: bool, cx: &mut App| {
        if by_key {
            tab_to(window, id, cx);
            key(window, "enter", cx);
        } else {
            window.click(id, cx);
            settle(window, cx);
        }
    };
    for (outer_by_key, inner_by_key) in [(true, true), (true, false), (false, true), (false, false)]
    {
        let what = format!("outer by key: {outer_by_key}, inner by key: {inner_by_key}");
        let outer_shown = if outer_by_key { OUTER } else { 0 };
        for (opener, inside) in [("details", "inside"), ("more", "accept")] {
            let (window, _, inner) = mount_nested(cx);
            on(cx, window, |window, cx| {
                press(window, "first", outer_by_key, cx);
                assert_eq!(underlines(window), outer_shown, "{what}");
                press(window, opener, inner_by_key, cx);
                assert!(window.try_find(inside).is_some(), "{what}, {opener}");
                let shown = outer_shown + usize::from(inner_by_key);
                assert_eq!(underlines(window), shown, "{what}, {opener}");
                if opener == "more" {
                    // Alt shows nothing behind a modal dialog.
                    tap_alt(window, cx);
                    assert_eq!(underlines(window), outer_shown + 1, "{what}, Alt");
                    inner.close(window, cx);
                } else {
                    tap_alt(window, cx);
                    assert_eq!(underlines(window), OUTER + 1, "{what}, Alt");
                    key(window, "escape", cx);
                }
                settle(window, cx);
                assert!(window.try_find(inside).is_none(), "{what}, {opener}");
                let outer_shown = if opener == "more" { outer_shown } else { OUTER };
                assert_eq!(underlines(window), outer_shown, "{what}, {opener} closed");
            });
        }
    }
}

#[gpui_kit::test]
fn alt_held_while_a_dialog_closes_counts_for_the_one_behind_it(cx: &mut TestAppContext) {
    let (window, outer, inner) = mount_nested(cx);
    on(cx, window, |window, cx| {
        window.click("first", cx);
        settle(window, cx);
        window.click("more", cx);
        settle(window, cx);
        hold_alt(window, true, cx);
        assert_eq!(underlines(window), 1);
        inner.close(window, cx);
        settle(window, cx);
        assert_eq!(underlines(window), 3);
        hold_alt(window, false, cx);
        assert_eq!(underlines(window), 3);
        outer.close(window, cx);
        settle(window, cx);
        assert_eq!(underlines(window), 0);
    });
}

#[gpui_kit::test]
fn every_control_in_a_surface_the_keyboard_opened_is_underlined(cx: &mut TestAppContext) {
    for by_key in [true, false] {
        let focus = cx.update(|cx| cx.focus_handle());
        let is_open = Rc::new(std::cell::Cell::new(false));
        let (window, _) = mount_page(cx, {
            let is_open = is_open.clone();
            move |_, _, _| {
                let surface = is_open.get().then(|| {
                    let controls = every_control('c'.into());
                    floating(&focus, AccessKeyReach::WhileFocused, 0., controls)
                });
                surface.into_iter().collect()
            }
        });
        on(cx, window, |window, cx| {
            if by_key {
                key(window, "a", cx);
            } else {
                window.click("document", cx);
            }
            is_open.set(true);
            settle(window, cx);
            assert!(window.try_find("compound").is_some());
            let count = if by_key { 11 } else { 0 };
            assert_eq!(underlines(window), count, "by key: {by_key}");
        });
    }
}

#[gpui_kit::test]
fn letters_shown_all_the_time_do_not_stay_in_an_open_surface(cx: &mut TestAppContext) {
    for kind in Kind::all() {
        let (window, _) = mount_opening(cx, kind, false);
        cx.update(|cx| change_always_show_access_keys(true, cx));
        on(cx, window, |window, cx| {
            window.click("open", cx);
            settle(window, cx);
        });
        cx.run_until_parked();
        let page = if kind.hides_the_page() { 0 } else { ON_PAGE };
        on(cx, window, |window, cx| {
            window.render_frame(cx);
            assert_eq!(underlines(window), IN_SURFACE + page, "{kind:?}");
        });
        cx.update(|cx| change_always_show_access_keys(false, cx));
        on(cx, window, |window, cx| {
            settle(window, cx);
            assert_eq!(underlines(window), 0, "{kind:?}");
        });
    }
}

#[gpui_kit::test]
fn a_surface_the_keyboard_opened_underlines_nothing_on_macos(cx: &mut TestAppContext) {
    for kind in Kind::all() {
        let what = format!("{kind:?} on macOS");
        let (window, _) = mount_opening(cx, kind, false);
        set_os(cx, OperatingSystem::Mac);
        on(cx, window, |window, cx| {
            tab_to(window, "open", cx);
            window.press("enter", cx);
            draw_opening(window, 0, &what, cx);
            tap_alt(window, cx);
            assert_eq!(underlines(window), 0, "{what}");
        });
    }
}

/// A view drawn from its cache, with a dialog in it.
struct CachedDialog {
    dialog: DialogHandle,
    draws: usize,
}

impl Render for CachedDialog {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.draws += 1;
        div()
            .child(open_button("open", "Open", &self.dialog))
            .child(
                Dialog::new("dialog", &self.dialog)
                    .title("Send")
                    .child(Button::new("send").label("Send").access_key('s')),
            )
    }
}

#[gpui_kit::test]
fn a_surface_in_a_cached_view_keeps_its_underlines(cx: &mut TestAppContext) {
    for by_key in [true, false] {
        let view = cx.new(|_| CachedDialog {
            dialog: DialogHandle::new(false),
            draws: 0,
        });
        let (window, _) = mount_page(cx, {
            let view = view.clone();
            move |_, _, _| {
                let style = StyleRefinement::default().w(px(200.)).h(px(40.));
                let view = gpui_kit::AnyView::from(view.clone()).cached(style);
                vec![view.into_any_element()]
            }
        });
        on(cx, window, |window, cx| {
            if by_key {
                tab_to(window, "open", cx);
                key(window, "enter", cx);
            } else {
                window.click("open", cx);
                settle(window, cx);
                assert_eq!(underlines(window), 0);
                tap_alt(window, cx);
            }
            assert_eq!(underlines(window), 1, "by key: {by_key}");
            let draws = view.read(cx).draws;
            for _ in 0..3 {
                // Not `render_frame`, which draws every view afresh.
                window.draw(cx).clear(cx);
            }
            assert_eq!(view.read(cx).draws, draws, "the view came from its cache");
            settle(window, cx);
            assert_eq!(underlines(window), 1, "by key: {by_key}, drawn afresh");
        });
    }
}

// --- the text of a field ---------------------------------------------------------

/// The text fields of one line, and the editor in each.
const TEXT_FIELDS: [&str; 8] = [
    "Input",
    "SearchBox",
    "SpinButton",
    "Combobox",
    "FontPicker",
    "TagPicker",
    "AutoSuggestBox",
    "DatePicker",
];

/// The control `name` and the state of its editor.
fn text_field(name: &str, window: &mut Window, cx: &mut App) -> (AnyElement, Entity<InputState>) {
    let text = window.use_keyed_state("text", cx, InputState::new);
    match name {
        "Input" => (Input::new(&text).into_any_element(), text),
        "SearchBox" => (SearchBox::new(&text).into_any_element(), text),
        "SpinButton" => (SpinButton::new(&text).into_any_element(), text),
        "Combobox" => {
            let state = window.use_keyed_state("combobox", cx, ComboboxState::new);
            let editor = state.read(cx).input().clone();
            (Combobox::new("control", &state).into_any_element(), editor)
        }
        "FontPicker" => {
            let state = window.use_keyed_state("font", cx, FontPickerState::new);
            let editor = state.read(cx).input().clone();
            (
                FontPicker::new("control", &state).into_any_element(),
                editor,
            )
        }
        "TagPicker" => {
            let state = window.use_keyed_state("tags", cx, TagPickerState::new);
            let editor = state.read(cx).input().clone();
            (TagPicker::new("control", &state).into_any_element(), editor)
        }
        "AutoSuggestBox" => {
            let state = window.use_keyed_state("suggest", cx, AutoSuggestBoxState::new);
            let editor = state.read(cx).input().clone();
            (
                AutoSuggestBox::new("control", &state).into_any_element(),
                editor,
            )
        }
        "DatePicker" => {
            let state = window.use_keyed_state("date", cx, DatePickerState::new);
            let editor = state.read(cx).input().clone();
            let picker = DatePicker::new("control", &state).allow_text_input(true);
            (picker.into_any_element(), editor)
        }
        _ => unreachable!("no text field is called {name}"),
    }
}

/// Mounts the one text field `field` draws, and gives its editor.
fn mount_text(
    cx: &mut TestAppContext,
    field: impl Fn(&Log, &mut Window, &mut App) -> (Vec<AnyElement>, Entity<InputState>) + 'static,
) -> (AnyWindowHandle, Log, Entity<InputState>) {
    let editor = Rc::new(RefCell::new(None));
    let (window, log) = mount_page(cx, {
        let editor = editor.clone();
        move |log, window, cx| {
            let (elements, state) = field(log, window, cx);
            *editor.borrow_mut() = Some(state);
            elements
        }
    });
    let editor = editor.borrow().clone().unwrap();
    (window, log, editor)
}

/// Writes `text` in the editor, with the caret after it.
fn write(editor: &Entity<InputState>, text: &str, window: &mut Window, cx: &mut App) {
    editor.update(cx, |state, cx| {
        state.set_value(text.to_owned(), window, cx);
        let end = state.value().len();
        state.set_selected_range(end..end, cx);
    });
    window.render_frame(cx);
}

fn selected(editor: &Entity<InputState>, cx: &App) -> String {
    editor.read(cx).selected_value().to_string()
}

#[gpui_kit::test]
fn the_key_of_a_field_selects_its_text(cx: &mut TestAppContext) {
    for name in TEXT_FIELDS {
        // The field's own control, a child of a field, a label's and an info
        // label's.
        for how in 0..4 {
            if how == 0 && name != "Input" {
                continue;
            }
            let (window, _, editor) = mount_text(cx, move |_, window, cx| {
                let (control, editor) = text_field(name, window, cx);
                let focus = editor.read(cx).focus_handle(cx);
                let field = Field::new("field", "Name").access_key('n');
                let elements = match how {
                    0 => vec![field.control(Input::new(&editor)).into_any_element()],
                    1 => vec![field.child(control).into_any_element()],
                    _ => vec![label_for(how == 3, &focus), control],
                };
                (elements, editor)
            });
            on(cx, window, |window, cx| {
                write(&editor, "12", window, cx);
                key(window, "alt-n", cx);
                let focus = editor.read(cx).focus_handle(cx);
                assert!(focus.is_focused(window), "{name} {how}");
                assert_eq!(selected(&editor, cx), "12", "{name} {how}");
                window.input("7", cx);
                assert_eq!(editor.read(cx).value(), "7", "{name} {how}");
                // And with the keyboard in it already.
                key(window, "alt-n", cx);
                assert_eq!(selected(&editor, cx), "7", "{name} {how}");
            });
        }
    }
}

#[gpui_kit::test]
fn the_key_selects_in_every_control_a_field_sets_up(cx: &mut TestAppContext) {
    for name in TEXT_FIELDS {
        let (window, _, editor) = mount_text(cx, move |_, window, cx| {
            let (_, editor) = text_field(name, window, cx);
            let field = Field::new("field", "Name").access_key('n');
            let field = match name {
                "Input" => field.control(Input::new(&editor)),
                "SearchBox" => field.control(SearchBox::new(&editor)),
                "SpinButton" => field.control(SpinButton::new(&editor)),
                "Combobox" => {
                    let state = window.use_keyed_state("combobox", cx, ComboboxState::new);
                    field.control(Combobox::new("control", &state))
                }
                "FontPicker" => {
                    let state = window.use_keyed_state("font", cx, FontPickerState::new);
                    field.control(FontPicker::new("control", &state))
                }
                "TagPicker" => {
                    let state = window.use_keyed_state("tags", cx, TagPickerState::new);
                    field.control(TagPicker::new("control", &state))
                }
                "AutoSuggestBox" => {
                    let state = window.use_keyed_state("suggest", cx, AutoSuggestBoxState::new);
                    field.control(AutoSuggestBox::new("control", &state))
                }
                _ => {
                    let state = window.use_keyed_state("date", cx, DatePickerState::new);
                    field.control(DatePicker::new("control", &state).allow_text_input(true))
                }
            };
            (vec![field.into_any_element()], editor)
        });
        on(cx, window, |window, cx| {
            write(&editor, "12", window, cx);
            key(window, "alt-n", cx);
            assert_eq!(selected(&editor, cx), "12", "{name}");
        });
    }
}

#[gpui_kit::test]
fn the_key_of_a_field_out_of_view_or_shared_selects_its_text_too(cx: &mut TestAppContext) {
    // Out of view: it is scrolled to first.
    let editor: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let (window, _) = mount_rows(cx, Region::Dialog, {
        let editor = editor.clone();
        move |_, window, cx| {
            let input = window.use_keyed_state("text", cx, InputState::new);
            *editor.borrow_mut() = Some(input.clone());
            let field = Field::new("named", "Name").access_key('n');
            vec![field.control(Input::new(&input)).into_any_element()]
        }
    });
    let editor = editor.borrow().clone().unwrap();
    on(cx, window, |window, cx| {
        assert!(is_out_of_view(window, Region::Dialog, "named"));
        write(&editor, "12", window, cx);
    });
    press(cx, window, "alt-n");
    on(cx, window, |window, cx| {
        assert!(is_in_view(window, Region::Dialog, "named"));
        assert_eq!(selected(&editor, cx), "12");
    });

    // Shared with a button: the key moves between them and presses none.
    let (window, log, editor) = mount_text(cx, |log, window, cx| {
        let text = window.use_keyed_state("text", cx, InputState::new);
        let field = Field::new("named", "Name").access_key('n');
        let elements = vec![
            field.control(Input::new(&text)).into_any_element(),
            button(log, "next", "Next", 'n').into_any_element(),
        ];
        (elements, text)
    });
    on(cx, window, |window, cx| {
        write(&editor, "12", window, cx);
        key(window, "alt-n", cx);
        assert_eq!(selected(&editor, cx), "12");
        write(&editor, "34", window, cx);
        key(window, "alt-n", cx);
        assert!(is_focused(window, "next"));
        assert_eq!(selected(&editor, cx), "");
        key(window, "alt-n", cx);
        assert_eq!(selected(&editor, cx), "34");
        assert_eq!(taken(&log), [""; 0]);
    });
}

#[gpui_kit::test]
fn the_key_treats_an_empty_disabled_masked_or_read_only_field_as_windows_does(
    cx: &mut TestAppContext,
) {
    let (window, _, editor) = mount_text(cx, |_, window, cx| {
        let text = window.use_keyed_state("text", cx, InputState::new);
        let field = Field::new("named", "Name").access_key('n');
        (
            vec![field.control(Input::new(&text)).into_any_element()],
            text,
        )
    });
    let range = |cx: &App| editor.read(cx).selected_range();
    on(cx, window, |window, cx| {
        let focus = editor.read(cx).focus_handle(cx);
        // An empty one takes the keyboard and has nothing to select.
        key(window, "alt-n", cx);
        assert!(focus.is_focused(window));
        assert_eq!(range(cx), 0..0);
        // What is read only can be copied.
        write(&editor, "abc", window, cx);
        editor.update(cx, |state, cx| state.set_readonly(true, cx));
        window.click("document", cx);
        key(window, "alt-n", cx);
        assert!(focus.is_focused(window));
        assert_eq!(range(cx), 0..3);
        window.input("x", cx);
        assert_eq!(editor.read(cx).value(), "abc");
        editor.update(cx, |state, cx| state.set_readonly(false, cx));
        // A password is replaced as a whole.
        write(&editor, "abc", window, cx);
        editor.update(cx, |state, cx| state.set_masked(true, window, cx));
        window.click("document", cx);
        key(window, "alt-n", cx);
        assert_eq!(range(cx), 0..3);
        editor.update(cx, |state, cx| state.set_masked(false, window, cx));
        // A disabled one does not answer.
        write(&editor, "abc", window, cx);
        window.click("document", cx);
        editor.update(cx, |state, cx| state.set_disabled(true, cx));
        settle(window, cx);
        key(window, "alt-n", cx);
        assert!(!focus.is_focused(window));
        assert_eq!(range(cx), 3..3);
    });
}

#[gpui_kit::test]
fn a_text_of_several_lines_keeps_its_caret(cx: &mut TestAppContext) {
    let states = Rc::new(RefCell::new(None));
    let (window, _) = mount_page(cx, {
        let states = states.clone();
        move |_, window, cx| {
            let area = window.use_keyed_state("area", cx, |window, cx| {
                TextareaState::new(window, cx).default_value("one\ntwo")
            });
            let code = window.use_keyed_state("code", cx, |window, cx| {
                EditorState::new(window, cx).default_value("one\ntwo")
            });
            *states.borrow_mut() = Some((area.clone(), code.clone()));
            vec![
                Field::new("notes", "Notes")
                    .access_key('n')
                    .control(Textarea::new(&area))
                    .into_any_element(),
                Field::new("code", "Code")
                    .access_key('c')
                    .child(Editor::new(&code).h(px(80.)))
                    .into_any_element(),
            ]
        }
    });
    let (area, code) = states.borrow().clone().unwrap();
    on(cx, window, |window, cx| {
        area.update(cx, |state, cx| state.set_selected_range(2..2, cx));
        code.update(cx, |state, cx| state.set_selected_range(5..5, cx));
        key(window, "alt-n", cx);
        assert!(area.read(cx).focus_handle(cx).is_focused(window));
        assert_eq!(area.read(cx).selected_range(), 2..2);
        key(window, "alt-c", cx);
        assert!(code.read(cx).focus_handle(cx).is_focused(window));
        assert_eq!(code.read(cx).selected_range(), 5..5);
    });
}

#[gpui_kit::test]
fn only_the_key_of_the_field_itself_selects_its_text(cx: &mut TestAppContext) {
    let (window, _, editor) = mount_text(cx, |_, window, cx| {
        let text = window.use_keyed_state("text", cx, InputState::new);
        let focus = text.read(cx).focus_handle(cx);
        let elements = vec![
            // A button with a key, which gives the field the keyboard itself.
            Button::new("rename")
                .label("Rename")
                .access_key('r')
                .on_click(move |_, window, cx| window.focus(&focus, cx))
                .into_any_element(),
            label_for(false, &text.read(cx).focus_handle(cx)),
            Input::new(&text).into_any_element(),
        ];
        (elements, text)
    });
    on(cx, window, |window, cx| {
        let focus = editor.read(cx).focus_handle(cx);
        let away = |window: &mut Window, cx: &mut App| {
            window.blur(cx);
            write(&editor, "abc", window, cx);
            settle(window, cx);
        };
        away(window, cx);
        key(window, "alt-r", cx);
        assert!(focus.is_focused(window));
        assert_eq!(selected(&editor, cx), "");
        away(window, cx);
        window.click("name-label", cx);
        assert!(focus.is_focused(window));
        assert_eq!(selected(&editor, cx), "");
        away(window, cx);
        window.click(fluent_components::input::part::FIELD, cx);
        assert_eq!(selected(&editor, cx), "");
        away(window, cx);
        tab_to(window, "rename", cx);
        key(window, "tab", cx);
        assert!(focus.is_focused(window));
        assert_eq!(selected(&editor, cx), "");
    });
}

#[gpui_kit::test]
fn the_key_of_a_field_leaves_a_text_that_is_composed(cx: &mut TestAppContext) {
    use gpui_kit::{Bounds, ElementInputHandler, test::TestInput};
    let (window, _, editor) = mount_text(cx, |_, window, cx| {
        let text = window.use_keyed_state("text", cx, InputState::new);
        let field = Field::new("named", "Name").access_key('n');
        (
            vec![field.control(Input::new(&text)).into_any_element()],
            text,
        )
    });
    on(cx, window, |window, cx| {
        window.click(fluent_components::input::part::FIELD, cx);
        window.render_frame(cx);
        TestInput::new(
            ElementInputHandler::new(Bounds::default(), editor.clone()),
            window,
        )
        .compose_text(None, "にほん", None, cx);
        let before = editor.read(cx).selected_range();
        assert!(before.is_empty());
        key(window, "alt-n", cx);
        assert!(editor.read(cx).is_composing());
        assert_eq!(editor.read(cx).selected_range(), before);
        assert_eq!(editor.read(cx).value(), "にほん");
    });
}

// --- keys held before a surface opens ----------------------------------------

#[gpui_kit::test]
fn a_held_key_from_another_window_does_not_answer_a_new_modal_surface(cx: &mut TestAppContext) {
    use std::cell::Cell;

    #[derive(Clone, Copy, Debug)]
    enum Kind {
        ModalDialog,
        ModalDrawer,
        ModalSurface,
        TrappingPopover,
    }
    let kinds = [
        Kind::ModalDialog,
        Kind::ModalDrawer,
        Kind::ModalSurface,
        Kind::TrappingPopover,
    ];

    // 1. Key held in another program arrives within 700 ms of window
    // activation, with `is_held: false` (X11) and `is_held: true` (Windows),
    // both with something focused and (for modal surfaces) with nothing
    // focused. Swallowed without leaking to a binding on the page behind.
    for is_held in [false, true] {
        for kind in kinds {
            let focus_modes: &[bool] = match kind {
                Kind::TrappingPopover => &[true],
                _ => &[true, false],
            };
            for &has_focus in focus_modes {
                let case = format!("{kind:?} is_held={is_held} focus={has_focus}");
                let open = DialogHandle::new(false);
                let shown = Rc::new(Cell::new(false));
                let surface_focus = cx.update(|cx| cx.focus_handle());
                let (window, log) = mount_app(cx, {
                    let open = open.clone();
                    let shown = shown.clone();
                    let surface_focus = surface_focus.clone();
                    move |log, _, _| {
                        let no = button(log, "no", "Don't save", 'n');
                        let surface = match kind {
                            Kind::ModalDialog => Dialog::new("confirm", &open)
                                .title("Save changes?")
                                .action(no)
                                .into_any_element(),
                            Kind::ModalDrawer => Drawer::new("confirm")
                                .with_modal_type(DrawerModalType::Modal)
                                .open(shown.get())
                                .title("Save changes?")
                                .action(no)
                                .into_any_element(),
                            Kind::ModalSurface => {
                                if shown.get() {
                                    deferred(
                                        AccessKeySurface::new(
                                            &surface_focus,
                                            div().track_focus(&surface_focus).absolute().child(no),
                                        )
                                        .with_reach(AccessKeyReach::Modal),
                                    )
                                    .into_any_element()
                                } else {
                                    div().into_any_element()
                                }
                            }
                            Kind::TrappingPopover => Popover::new("confirm")
                                .open(shown.get())
                                .trap_focus(true)
                                .trigger(Button::new("trigger").label("Trigger"))
                                .child(div().track_focus(&surface_focus).child(no))
                                .into_any_element(),
                        };
                        vec![surface]
                    }
                });
                bind(cx, "alt-n", None);
                hear_everywhere(cx, &log);
                on(cx, window, |window, cx| {
                    match kind {
                        Kind::ModalDialog => open.open(window, cx),
                        Kind::ModalDrawer | Kind::ModalSurface | Kind::TrappingPopover => {
                            shown.set(true);
                            window.refresh();
                        }
                    }
                    settle(window, cx);
                    if matches!(kind, Kind::ModalSurface | Kind::TrappingPopover) {
                        surface_focus.focus(window, cx);
                        settle(window, cx);
                    }
                    if !has_focus {
                        window.blur(cx);
                        settle(window, cx);
                    }
                });
                // Simulate switching from another program into this window.
                gpui_kit::VisualTestContext::from_window(window, cx).deactivate_window();
                activate(cx, window);
                if !has_focus {
                    on(cx, window, |window, cx| {
                        window.blur(cx);
                        settle(window, cx);
                        window.blur(cx);
                        assert!(window.focused(cx).is_none(), "{case}: really unfocused");
                    });
                }
                // Releasing another key (such as Tab from Alt+Tab) must not
                // unblock N.
                wait(cx, 20);
                on(cx, window, |window, cx| window.key_up("tab", cx));
                // First repeat arrives within 700 ms, then keeps repeating past
                // 700 ms at 40 ms intervals (and Alt released while N stays down).
                wait(cx, 640);
                for _ in 0..10 {
                    on(cx, window, |window, cx| {
                        if !has_focus {
                            window.blur(cx);
                        }
                        window.key_down("alt-n", is_held, cx);
                    });
                    wait(cx, 40);
                }
                on(cx, window, |window, cx| {
                    if !has_focus {
                        window.blur(cx);
                    }
                    window.key_down("n", is_held, cx);
                });
                assert_eq!(taken(&log), [""; 0], "{case}: swallowed");

                if has_focus {
                    // Release heard: fresh press answers at once.
                    on(cx, window, |window, cx| {
                        window.key_up("alt-n", cx);
                        window.key_down("alt-n", false, cx);
                        settle(window, cx);
                        window.key_up("alt-n", cx);
                    });
                    assert_eq!(taken(&log), ["no"], "{case}: after release");
                } else {
                    // Release missed (nothing focused): quiet > 700 ms ends the
                    // swallow so the next real press answers.
                    wait(cx, 750);
                    on(cx, window, |window, cx| {
                        window.blur(cx);
                        window.key_down("alt-n", false, cx);
                        settle(window, cx);
                    });
                    assert_eq!(taken(&log), ["no"], "{case}: after quiet");
                }
                cx.update(|cx| cx.clear_key_bindings());
            }
        }
    }

    // 2. Pressing within 700 ms, releasing, and pressing again still within
    // 700 ms answers on the second press.
    {
        let open = DialogHandle::new(true);
        let (window, log) = mount_app(cx, {
            let open = open.clone();
            move |log, _, _| {
                vec![
                    Dialog::new("confirm", &open)
                        .title("Save changes?")
                        .action(button(log, "no", "Don't save", 'n'))
                        .into_any_element(),
                ]
            }
        });
        gpui_kit::VisualTestContext::from_window(window, cx).deactivate_window();
        activate(cx, window);
        wait(cx, 100);
        on(cx, window, |window, cx| {
            window.key_down("alt-n", false, cx);
            assert_eq!(taken(&log), [""; 0], "first press within 0.7 s swallowed");
            window.key_up("alt-n", cx);
        });
        wait(cx, 100);
        on(cx, window, |window, cx| {
            window.key_down("alt-n", false, cx);
            assert_eq!(taken(&log), ["no"], "second press after release answers");
            window.key_up("alt-n", cx);
        });
    }

    // 3. Missed release with focus: after a swallowed key stays quiet > 700 ms
    // without a KeyUp, the next real press answers (and if the dialog closed,
    // reaches the page's binding).
    {
        let open = DialogHandle::new(false);
        let (window, log) = mount_app(cx, {
            let open = open.clone();
            move |log, _, _| {
                vec![
                    Button::new("page").label("Page").into_any_element(),
                    Dialog::new("confirm", &open)
                        .title("Save changes?")
                        .action(button(log, "no", "Don't save", 'n'))
                        .into_any_element(),
                ]
            }
        });
        bind(cx, "alt-n", Some("App"));
        on(cx, window, |window, cx| {
            window.click("page", cx);
            open.open(window, cx);
            settle(window, cx);
        });
        gpui_kit::VisualTestContext::from_window(window, cx).deactivate_window();
        activate(cx, window);
        wait(cx, 100);
        on(cx, window, |window, cx| {
            window.key_down("alt-n", false, cx);
            assert_eq!(taken(&log), [""; 0]);
        });
        // No key_up (release missed), quiet > 700 ms -> next real press works.
        wait(cx, 750);
        on(cx, window, |window, cx| {
            window.key_down("alt-n", false, cx);
            assert_eq!(taken(&log), ["no"], "missed release ends after quiet");
            window.key_up("alt-n", cx);
        });
        // Same if the dialog closed while the key was swallowed: after quiet
        // > 700 ms, the page binding behind works again.
        gpui_kit::VisualTestContext::from_window(window, cx).deactivate_window();
        activate(cx, window);
        wait(cx, 100);
        on(cx, window, |window, cx| {
            window.key_down("alt-n", false, cx);
            assert_eq!(taken(&log), [""; 0]);
            open.close(window, cx);
            settle(window, cx);
        });
        wait(cx, 750);
        on(cx, window, |window, cx| {
            window.key_down("alt-n", false, cx);
            assert_eq!(taken(&log), ["window"], "page binding works after quiet");
            window.key_up("alt-n", cx);
        });
        cx.update(|cx| cx.clear_key_bindings());
    }

    // 4. Key held while closing another window of the same application:
    // repeats arriving in the newly active window with `is_held: false` are
    // swallowed without leaking to page bindings.
    {
        let confirm = DialogHandle::new(false);
        let (second, second_log) = mount_app(cx, {
            let confirm = confirm.clone();
            move |log, _, _| {
                vec![
                    Dialog::new("confirm", &confirm)
                        .title("Save changes?")
                        .action(button(log, "no", "Don't save", 'n'))
                        .into_any_element(),
                ]
            }
        });
        let (first, first_log) = mount_page(cx, {
            let confirm = confirm.clone();
            move |log, _, _| {
                let log = log.clone();
                let confirm = confirm.clone();
                vec![
                    Button::new("close")
                        .label("Next")
                        .access_key('n')
                        .on_click(move |_, window, cx| {
                            log.borrow_mut().push("close".into());
                            window.remove_window();
                            let confirm = confirm.clone();
                            cx.defer(move |cx| {
                                let _ = second.update(cx, |_, window, cx| {
                                    window.activate_window();
                                    confirm.open(window, cx);
                                });
                            });
                        })
                        .into_any_element(),
                ]
            }
        });
        bind(cx, "alt-n", Some("App"));
        on(cx, first, |window, cx| {
            window.key_down("alt-n", false, cx);
        });
        cx.run_until_parked();
        assert_eq!(taken(&first_log), ["close"]);
        wait(cx, 200);
        on(cx, second, |window, cx| {
            settle(window, cx);
            assert!(confirm.is_open());
            window.key_down("alt-n", false, cx);
            window.key_down("alt-n", false, cx);
            assert_eq!(taken(&second_log), [""; 0]);
            window.key_up("alt-n", cx);
            window.key_down("alt-n", false, cx);
            assert_eq!(taken(&second_log), ["no"]);
            window.key_up("alt-n", cx);
        });
        cx.update(|cx| cx.clear_key_bindings());
    }
}

#[gpui_kit::test]
fn a_modal_surface_opened_by_key_timer_or_click_ignores_a_held_key(cx: &mut TestAppContext) {
    // 1. In a window already active > 700 ms, a first real press right after
    // a new modal dialog opens answers at once.
    {
        let dialog = DialogHandle::new(false);
        let (window, log) = mount_app(cx, {
            let dialog = dialog.clone();
            move |log, _, _| {
                vec![
                    Dialog::new("confirm", &dialog)
                        .title("Save changes?")
                        .action(button(log, "no", "Don't save", 'n'))
                        .into_any_element(),
                ]
            }
        });
        on(cx, window, |window, cx| {
            dialog.open(window, cx);
            settle(window, cx);
            window.dispatch_keystroke(Keystroke::parse("alt-n").unwrap(), cx);
            settle(window, cx);
            assert_eq!(taken(&log), ["no"], "first press in long-active window");
        });
    }

    for is_held in [false, true] {
        // 2. Opened by this key: repeats are swallowed without leaking to
        // page bindings; release + quick real second press answers.
        {
            let dialog = DialogHandle::new(false);
            let (window, log) = mount_app(cx, {
                let dialog = dialog.clone();
                move |log, _, _| {
                    let open = dialog.clone();
                    let went = log.clone();
                    vec![
                        Button::new("open")
                            .label("Next")
                            .access_key('n')
                            .on_click(move |_, window, cx| {
                                went.borrow_mut().push("open".into());
                                open.open(window, cx);
                            })
                            .into_any_element(),
                        Dialog::new("confirm", &dialog)
                            .title("Save changes?")
                            .action(button(log, "no", "Don't save", 'n'))
                            .into_any_element(),
                    ]
                }
            });
            bind(cx, "alt-n", Some("App"));
            on(cx, window, |window, cx| {
                window.key_down("alt-n", false, cx);
                settle(window, cx);
                assert!(dialog.is_open());
                assert_eq!(taken(&log), ["open"]);
                window.key_down("alt-n", is_held, cx);
                window.key_down("alt-n", is_held, cx);
                assert_eq!(taken(&log), [""; 0], "opened by key, is_held={is_held}");
                window.key_up("alt-n", cx);
                window.key_down("alt-n", false, cx);
                assert_eq!(taken(&log), ["no"], "second real press");
                window.key_up("alt-n", cx);
            });
            cx.update(|cx| cx.clear_key_bindings());
        }

        // 3. Opened by a timer while a key is held.
        {
            let dialog = DialogHandle::new(false);
            let (window, log) = mount_app(cx, {
                let dialog = dialog.clone();
                move |log, _, _| {
                    vec![
                        Dialog::new("confirm", &dialog)
                            .title("Save changes?")
                            .action(button(log, "no", "Don't save", 'n'))
                            .into_any_element(),
                    ]
                }
            });
            bind(cx, "alt-n", Some("App"));
            on(cx, window, |window, cx| {
                window.key_down("alt-n", false, cx);
                let _ = taken(&log);
            });
            let timer_dialog = dialog.clone();
            cx.spawn({
                let executor = cx.executor();
                async move |mut cx| {
                    executor.timer(Duration::from_millis(100)).await;
                    let _ = cx.update_window(window, |_, window, cx| {
                        timer_dialog.open(window, cx);
                    });
                }
            })
            .detach();
            wait(cx, 150);
            cx.run_until_parked();
            on(cx, window, |window, cx| {
                settle(window, cx);
                assert!(dialog.is_open());
                window.key_down("alt-n", is_held, cx);
                window.key_down("alt-n", is_held, cx);
                assert_eq!(taken(&log), [""; 0], "held across timer, is_held={is_held}");
                window.key_up("alt-n", cx);
                window.key_down("alt-n", false, cx);
                assert_eq!(taken(&log), ["no"]);
                window.key_up("alt-n", cx);
            });
            cx.update(|cx| cx.clear_key_bindings());
        }

        // 4. Opened by a click while a key is held.
        {
            let dialog = DialogHandle::new(false);
            let (window, log) = mount_app(cx, {
                let dialog = dialog.clone();
                move |log, _, _| {
                    let open = dialog.clone();
                    vec![
                        Button::new("trigger")
                            .label("Ask")
                            .on_click(move |_, window, cx| open.open(window, cx))
                            .into_any_element(),
                        Dialog::new("confirm", &dialog)
                            .title("Save changes?")
                            .action(button(log, "no", "Don't save", 'n'))
                            .into_any_element(),
                    ]
                }
            });
            bind(cx, "alt-n", Some("App"));
            on(cx, window, |window, cx| {
                window.key_down("n", false, cx);
                window.click("trigger", cx);
                settle(window, cx);
                assert!(dialog.is_open());
                window.key_down("alt-n", is_held, cx);
                window.key_down("alt-n", is_held, cx);
                assert_eq!(taken(&log), [""; 0], "held across click, is_held={is_held}");
                window.key_up("alt-n", cx);
                window.key_down("alt-n", false, cx);
                assert_eq!(taken(&log), ["no"]);
                window.key_up("alt-n", cx);
            });
            cx.update(|cx| cx.clear_key_bindings());
        }
    }
}

// --- letters without Alt -----------------------------------------------------

#[gpui_kit::test]
fn a_dialog_with_plain_access_keys_answers_letters_without_alt(cx: &mut TestAppContext) {
    // Default (off): plain letters do nothing; Alt+letter still works.
    let dialog = DialogHandle::new(true);
    let (window, log) = mount_app(cx, {
        let dialog = dialog.clone();
        move |log, _, _| {
            vec![
                Dialog::new("confirm", &dialog)
                    .title("Save changes?")
                    .action(button(log, "save", "Save", 's'))
                    .action(button(log, "no", "Don't save", 'n'))
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| {
        key(window, "n", cx);
        assert_eq!(taken(&log), [""; 0]);
        key(window, "alt-n", cx);
        assert_eq!(taken(&log), ["no"]);
    });

    // Opt-in on modal Dialog: plain letter, Shift+letter, modifiers, AltGr
    // ("€" on E, "ń" on N with Modifiers::default as on Linux), disabled,
    // outside bindings, held key within 0.7 s of activation (focused and
    // unfocused, with and without outside binding), and underline rules.
    for os in PLATFORMS {
        let dialog = DialogHandle::new(false);
        let (window, log) = mount_app(cx, {
            let dialog = dialog.clone();
            move |log, _, _| {
                vec![
                    button(log, "page", "Page", 'p').into_any_element(),
                    Dialog::new("confirm", &dialog)
                        .access_keys_without_alt(true)
                        .title("Save changes?")
                        .action(button(log, "save", "Save", 's'))
                        .action(button(log, "no", "Don't save", 'n'))
                        .action(button(log, "export", "Export", 'e'))
                        .action(button(log, "off", "Skip", 'k').disabled(true))
                        .into_any_element(),
                ]
            }
        });
        set_os(cx, os);
        bind(cx, "n", None);
        hear_everywhere(cx, &log);
        on(cx, window, |window, cx| {
            // Opened with pointer: underlines follow the present rules.
            window.click("document", cx);
            dialog.open(window, cx);
            settle(window, cx);
            assert_eq!(underlines(window), 0, "{os:?} pointer-opened");

            // Plain letter and Shift+letter answer.
            key(window, "n", cx);
            assert_eq!(taken(&log), ["no"], "{os:?} plain letter");
            key(window, "shift-s", cx);
            assert_eq!(taken(&log), ["save"], "{os:?} shift+letter");
            // Modifiers other than Shift do not answer.
            for rejected in ["ctrl-n", "ctrl-alt-n", "cmd-n", "fn-n"] {
                key(window, rejected, cx);
            }
            // AltGr on Linux drops the modifier and emits a different typed
            // character on the physical key (e.g. "€" on "e", "ś" on "s"):
            // must not match 'e' or 's'.
            type_key(window, "e", "€", Modifiers::default(), cx);
            type_key(window, "s", "ś", Modifiers::default(), cx);
            assert_eq!(taken(&log), [""; 0], "{os:?} modifiers and AltGr");
            type_key(window, "n", "ń", Modifiers::default(), cx);
            assert!(
                !taken(&log).iter().any(|entry| entry == "no"),
                "{os:?} AltGr on n must not activate Don't save"
            );
            // Disabled control does not answer; page control is not reached.
            key(window, "k", cx);
            key(window, "p", cx);
            assert_eq!(taken(&log), [""; 0], "{os:?} disabled and page");

            // Held plain key from before opening does not answer or leak.
            dialog.close(window, cx);
            settle(window, cx);
            window.key_down("n", false, cx);
            let _ = taken(&log);
            dialog.open(window, cx);
            settle(window, cx);
            window.key_down("n", false, cx);
            assert_eq!(taken(&log), [""; 0], "{os:?} held plain key");
            window.key_up("n", cx);
            window.key_down("n", false, cx);
            assert_eq!(taken(&log), ["no"], "{os:?} fresh plain key after release");
            window.key_up("n", cx);
        });
        // Held plain key arriving within 0.7 s of activation (focused and
        // unfocused, `is_held: false`) is swallowed without leaking to page.
        for has_focus in [true, false] {
            gpui_kit::VisualTestContext::from_window(window, cx).deactivate_window();
            activate(cx, window);
            if !has_focus {
                on(cx, window, |window, cx| {
                    window.blur(cx);
                    settle(window, cx);
                    window.blur(cx);
                });
            }
            wait(cx, 200);
            on(cx, window, |window, cx| {
                if !has_focus {
                    window.blur(cx);
                }
                window.key_down("n", false, cx);
                window.key_down("e", false, cx);
            });
            assert_eq!(
                taken(&log),
                [""; 0],
                "{os:?} plain within 0.7s focus={has_focus}"
            );
            wait(cx, 750);
            on(cx, window, |window, cx| {
                if !has_focus {
                    window.blur(cx);
                }
                window.key_down("e", false, cx);
                settle(window, cx);
                window.key_up("e", cx);
            });
            assert_eq!(
                taken(&log),
                ["export"],
                "{os:?} plain after quiet focus={has_focus}"
            );
        }
        cx.update(|cx| cx.clear_key_bindings());
    }

    // A surface WITHOUT the switch over one WITH it never lets plain letters
    // fall through to the dialog behind.
    {
        let behind = DialogHandle::new(true);
        let front = DialogHandle::new(true);
        let front_focus = cx.update(|cx| cx.focus_handle());
        let (window, log) = mount_page(cx, {
            let behind = behind.clone();
            let front = front.clone();
            let front_focus = front_focus.clone();
            move |log, _, _| {
                vec![
                    Dialog::new("behind", &behind)
                        .access_keys_without_alt(true)
                        .title("Save changes?")
                        .action(button(log, "no", "Don't save", 'n'))
                        .into_any_element(),
                    Dialog::new("front", &front)
                        .non_modal()
                        .title("Details")
                        .child(div().track_focus(&front_focus).size(px(10.)))
                        .action(button(log, "close-front", "Close", 'c'))
                        .into_any_element(),
                ]
            }
        });
        on(cx, window, |window, cx| {
            front_focus.focus(window, cx);
            settle(window, cx);
            key(window, "n", cx);
            assert_eq!(
                taken(&log),
                [""; 0],
                "front dialog without switch blocks behind"
            );
            front.close(window, cx);
            settle(window, cx);
            key(window, "n", cx);
            assert_eq!(
                taken(&log),
                ["no"],
                "behind dialog answers once front closes"
            );
        });
    }

    // Non-modal Dialog and AccessKeySurface: only while focused in the surface.
    {
        let non_modal = DialogHandle::new(true);
        let nm_focus = cx.update(|cx| cx.focus_handle());
        let custom_focus = cx.update(|cx| cx.focus_handle());
        let (window, log) = mount_page(cx, {
            let non_modal = non_modal.clone();
            let nm_focus = nm_focus.clone();
            let custom_focus = custom_focus.clone();
            move |log, _, _| {
                vec![
                    Dialog::new("nm", &non_modal)
                        .non_modal()
                        .access_keys_without_alt(true)
                        .title("Choice")
                        .child(div().track_focus(&nm_focus).size(px(10.)))
                        .action(button(log, "nm-no", "No", 'n'))
                        .into_any_element(),
                    deferred(
                        AccessKeySurface::new(
                            &custom_focus,
                            div()
                                .track_focus(&custom_focus)
                                .absolute()
                                .top(px(200.))
                                .left(px(200.))
                                .child(button(log, "surf-go", "Go", 'g')),
                        )
                        .with_reach(AccessKeyReach::Anywhere)
                        .access_keys_without_alt(true),
                    )
                    .into_any_element(),
                ]
            }
        });
        on(cx, window, |window, cx| {
            key(window, "n", cx);
            key(window, "g", cx);
            assert_eq!(taken(&log), [""; 0]);
            nm_focus.focus(window, cx);
            settle(window, cx);
            key(window, "n", cx);
            key(window, "g", cx);
            assert_eq!(taken(&log), ["nm-no"]);
            window.click("document", cx);
            key(window, "n", cx);
            key(window, "g", cx);
            assert_eq!(taken(&log), [""; 0]);
            custom_focus.focus(window, cx);
            settle(window, cx);
            key(window, "g", cx);
            assert_eq!(taken(&log), ["surf-go"]);
        });
    }

    // Nothing on macOS.
    {
        let dialog = DialogHandle::new(true);
        let (window, log) = mount_page(cx, {
            let dialog = dialog.clone();
            move |log, _, _| {
                vec![
                    Dialog::new("confirm", &dialog)
                        .access_keys_without_alt(true)
                        .title("Save changes?")
                        .action(button(log, "no", "Don't save", 'n'))
                        .into_any_element(),
                ]
            }
        });
        set_os(cx, OperatingSystem::Mac);
        on(cx, window, |window, cx| {
            window.refresh();
            settle(window, cx);
            key(window, "n", cx);
            assert_eq!(taken(&log), [""; 0]);
        });
    }
}

#[gpui_kit::test]
fn plain_access_keys_yield_to_typing_composition_and_type_ahead(cx: &mut TestAppContext) {
    use gpui_kit::{Bounds, ElementInputHandler, test::TestInput};

    // 1. Text field, Textarea, Editor, and IME composition.
    {
        let dialog = DialogHandle::new(true);
        let input_slot: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
        let area_slot: Rc<RefCell<Option<Entity<TextareaState>>>> = Rc::default();
        let editor_slot: Rc<RefCell<Option<Entity<EditorState>>>> = Rc::default();
        let (window, log) = mount_page(cx, {
            let dialog = dialog.clone();
            let input_slot = input_slot.clone();
            let area_slot = area_slot.clone();
            let editor_slot = editor_slot.clone();
            move |log, window, cx| {
                let input = window.use_keyed_state("in", cx, InputState::new);
                let area = window.use_keyed_state("area", cx, TextareaState::new);
                let ed = window.use_keyed_state("ed", cx, EditorState::new);
                *input_slot.borrow_mut() = Some(input.clone());
                *area_slot.borrow_mut() = Some(area.clone());
                *editor_slot.borrow_mut() = Some(ed.clone());
                vec![
                    Dialog::new("form", &dialog)
                        .access_keys_without_alt(true)
                        .title("Edit")
                        .child(Input::new(&input).id("field"))
                        .child(Textarea::new(&area).id("area"))
                        .child(Editor::new(&ed).id("editor"))
                        .action(button(log, "no", "Don't save", 'n'))
                        .into_any_element(),
                ]
            }
        });
        let input = input_slot.borrow().clone().unwrap();
        let area = area_slot.borrow().clone().unwrap();
        let ed = editor_slot.borrow().clone().unwrap();
        on(cx, window, |window, cx| {
            input.read(cx).focus_handle(cx).focus(window, cx);
            settle(window, cx);
            key(window, "n", cx);
            assert_eq!(taken(&log), [""; 0]);
            assert_eq!(input.read(cx).value(), "n");

            TestInput::new(
                ElementInputHandler::new(Bounds::default(), input.clone()),
                window,
            )
            .compose_text(None, "に", None, cx);
            window.key_down("n", false, cx);
            window.key_up("n", cx);
            assert_eq!(taken(&log), [""; 0]);
            assert!(input.read(cx).is_composing());
            key(window, "escape", cx);
            assert!(!input.read(cx).is_composing());
            assert!(dialog.is_open());

            area.read(cx).focus_handle(cx).focus(window, cx);
            settle(window, cx);
            key(window, "n", cx);
            assert_eq!(taken(&log), [""; 0]);
            assert_eq!(area.read(cx).value(), "n");

            ed.read(cx).focus_handle(cx).focus(window, cx);
            settle(window, cx);
            key(window, "n", cx);
            assert_eq!(taken(&log), [""; 0]);
            assert_eq!(ed.read(cx).value(), "n");

            key(window, "alt-n", cx);
            assert_eq!(taken(&log), ["no"]);
        });
    }

    // 2. List and Tree with type-ahead, Dropdown, Menu, and custom on_key_down
    // win over plain letters.
    {
        let dialog = DialogHandle::new(true);
        let list_slot: Rc<RefCell<Option<Entity<ListState>>>> = Rc::default();
        let no_ta_slot: Rc<RefCell<Option<Entity<ListState>>>> = Rc::default();
        let tree_slot: Rc<RefCell<Option<Entity<TreeState>>>> = Rc::default();
        let dropdown_slot: Rc<RefCell<Option<Entity<DropdownState>>>> = Rc::default();
        let custom_focus = cx.update(|cx| cx.focus_handle());
        let (window, log) = mount_page(cx, {
            let dialog = dialog.clone();
            let list_slot = list_slot.clone();
            let no_ta_slot = no_ta_slot.clone();
            let tree_slot = tree_slot.clone();
            let dropdown_slot = dropdown_slot.clone();
            let custom_focus = custom_focus.clone();
            move |log, window, cx| {
                let list = window.use_keyed_state("list", cx, |_, cx| {
                    ListState::new(cx)
                        .with_rows([ListRow::new("a", "Alpha"), ListRow::new("b", "Beta")])
                });
                let list_no_ta = window.use_keyed_state("list-no-ta", cx, |_, cx| {
                    ListState::new(cx)
                        .type_ahead(false)
                        .with_rows([ListRow::new("a", "Alpha")])
                });
                let tree = window.use_keyed_state("tree", cx, |_, cx| {
                    TreeState::new(cx).with_items(
                        [TreeItem::new("a", "Alpha"), TreeItem::new("b", "Beta")],
                        cx,
                    )
                });
                let dropdown = window.use_keyed_state("dd", cx, DropdownState::new);
                let custom_log = log.clone();
                *list_slot.borrow_mut() = Some(list.clone());
                *no_ta_slot.borrow_mut() = Some(list_no_ta.clone());
                *tree_slot.borrow_mut() = Some(tree.clone());
                *dropdown_slot.borrow_mut() = Some(dropdown.clone());
                vec![
                    Dialog::new("pick", &dialog)
                        .access_keys_without_alt(true)
                        .title("Choose")
                        .child(List::new("ta-list", &list).w(px(200.)))
                        .child(List::new("plain-list", &list_no_ta).w(px(200.)))
                        .child(Tree::new("ta-tree", &tree).w(px(200.)))
                        .child(Dropdown::new("dd", &dropdown).options([
                            ListboxOption::new("a", "Alpha"),
                            ListboxOption::new("b", "Beta"),
                        ]))
                        .child(
                            Menu::new("menu")
                                .trigger(Button::new("menu-btn").label("Menu"))
                                .item(MenuItem::new("alpha", "Alpha").access_key('a'))
                                .item(MenuItem::new("beta", "Beta")),
                        )
                        .child(
                            div()
                                .id("custom")
                                .track_focus(&custom_focus)
                                .size(px(20.))
                                .on_key_down(move |event, _, cx| {
                                    if event.keystroke.key == "n" {
                                        custom_log.borrow_mut().push("custom".into());
                                        cx.stop_propagation();
                                    }
                                }),
                        )
                        .action(button(log, "btn-b", "Back", 'b'))
                        .action(button(log, "no", "Don't save", 'n'))
                        .into_any_element(),
                ]
            }
        });
        let list = list_slot.borrow().clone().unwrap();
        let list_no_ta = no_ta_slot.borrow().clone().unwrap();
        let tree = tree_slot.borrow().clone().unwrap();
        let dropdown = dropdown_slot.borrow().clone().unwrap();
        on(cx, window, |window, cx| {
            list.read(cx).focus_handle(cx).focus(window, cx);
            settle(window, cx);
            key(window, "b", cx);
            key(window, "n", cx);
            assert_eq!(taken(&log), [""; 0]);
            assert_eq!(list.read(cx).cursor(), 1);

            tree.read(cx).focus_handle(cx).focus(window, cx);
            settle(window, cx);
            key(window, "b", cx);
            key(window, "n", cx);
            assert_eq!(taken(&log), [""; 0]);
            assert_eq!(tree.read(cx).cursor(cx), 1);

            dropdown.read(cx).focus_handle(cx).focus(window, cx);
            settle(window, cx);
            key(window, "b", cx);
            key(window, "n", cx);
            assert_eq!(taken(&log), [""; 0]);
            key(window, "escape", cx);

            window.click("menu-btn", cx);
            settle(window, cx);
            key(window, "n", cx);
            assert_eq!(taken(&log), [""; 0]);
            key(window, "escape", cx);

            custom_focus.focus(window, cx);
            settle(window, cx);
            key(window, "n", cx);
            assert_eq!(taken(&log), ["custom"]);

            list_no_ta.read(cx).focus_handle(cx).focus(window, cx);
            settle(window, cx);
            key(window, "n", cx);
            assert_eq!(taken(&log), ["no"]);
        });
    }
}

// --- focus after an access key -----------------------------------------------

#[gpui_kit::test]
fn a_button_can_keep_focus_on_its_access_key_while_a_click_still_focuses_it(
    cx: &mut TestAppContext,
) {
    let input_slot: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let (window, log) = mount_page(cx, {
        let input_slot = input_slot.clone();
        move |log, window, cx| {
            let input = window.use_keyed_state("query", cx, InputState::new);
            *input_slot.borrow_mut() = Some(input.clone());
            vec![
                Input::new(&input).id("query").into_any_element(),
                button(log, "next", "Find Next", 'f')
                    .focus_on_access_key(false)
                    .into_any_element(),
                button(log, "both-off", "Count", 'c')
                    .focus_on_press(false)
                    .into_any_element(),
                button(log, "key-only", "Replace", 'r')
                    .focus_on_press(false)
                    .focus_on_access_key(true)
                    .into_any_element(),
                // Shared letter still focuses even with focus_on_access_key(false).
                button(log, "share-1", "Match", 'm')
                    .focus_on_access_key(false)
                    .into_any_element(),
                button(log, "share-2", "Mode", 'm')
                    .focus_on_access_key(false)
                    .into_any_element(),
            ]
        }
    });
    let input = input_slot.borrow().clone().unwrap();
    on(cx, window, |window, cx| {
        // Focus in the text field: Alt+F runs Find Next and keeps focus in field.
        input.read(cx).focus_handle(cx).focus(window, cx);
        settle(window, cx);
        key(window, "alt-f", cx);
        assert_eq!(taken(&log), ["next"]);
        assert!(input.read(cx).focus_handle(cx).is_focused(window));
        // User can keep typing straight into the field.
        key(window, "a", cx);
        assert_eq!(input.read(cx).value(), "a");

        // Clicking Find Next DOES focus it, so Space runs it again.
        window.click("next", cx);
        settle(window, cx);
        assert_eq!(taken(&log), ["next"]);
        assert!(is_focused(window, "next"));
        key(window, "space", cx);
        assert_eq!(taken(&log), ["next"]);

        // focus_on_press(false) alone still keeps focus for both click and Alt+C.
        input.read(cx).focus_handle(cx).focus(window, cx);
        settle(window, cx);
        key(window, "alt-c", cx);
        assert_eq!(taken(&log), ["both-off"]);
        assert!(input.read(cx).focus_handle(cx).is_focused(window));
        window.click("both-off", cx);
        settle(window, cx);
        assert_eq!(taken(&log), ["both-off"]);
        assert!(input.read(cx).focus_handle(cx).is_focused(window));

        // focus_on_press(false) + focus_on_access_key(true): click leaves focus,
        // Alt+R moves focus to the button.
        window.click("key-only", cx);
        settle(window, cx);
        assert_eq!(taken(&log), ["key-only"]);
        assert!(input.read(cx).focus_handle(cx).is_focused(window));
        key(window, "alt-r", cx);
        assert_eq!(taken(&log), ["key-only"]);
        assert!(is_focused(window, "key-only"));

        // Shared letter still focuses each control.
        key(window, "alt-m", cx);
        assert!(is_focused(window, "share-1"));
        key(window, "alt-m", cx);
        assert!(is_focused(window, "share-2"));
        assert_eq!(taken(&log), [""; 0]);
    });

    // Scrolled out of view with focus_on_access_key(false): scrolls into view,
    // runs the click handler, and leaves focus where it was.
    let (scrolled, scrolled_log) = mount_rows(cx, Region::Page, |log, _, _| {
        let mut rows: Vec<AnyElement> = fillers(0, 15).collect();
        rows.push(
            button(log, "far-next", "Find Next", 'f')
                .focus_on_access_key(false)
                .into_any_element(),
        );
        rows
    });
    on(cx, scrolled, |window, _| {
        assert!(is_out_of_view(window, Region::Page, "far-next"));
    });
    press(cx, scrolled, "alt-f");
    on(cx, scrolled, |window, _| {
        assert!(is_in_view(window, Region::Page, "far-next"));
        assert!(is_focused(window, "document"));
    });
    assert_eq!(taken(&scrolled_log), ["far-next"]);
}

// --- underline a letter in a text of one's own -------------------------------

#[gpui_kit::test]
fn text_access_key_underlines_by_surface_without_becoming_a_target_or_repeating_to_screen_readers(
    cx: &mut TestAppContext,
) {
    use gpui_kit::base::v_flex;

    // 1. Button with a title over a description as children: named and unnamed,
    // plus a standalone Text::access_key (not a target), and a modal Dialog.
    let dialog = DialogHandle::new(false);
    let (window, log) = mount_page(cx, {
        let dialog = dialog.clone();
        move |log, _, _| {
            let log_named = log.clone();
            let log_unnamed = log.clone();
            vec![
                Button::new("named-header")
                    .access_key('g')
                    .accessibility_label("General")
                    .on_click(move |_, _, _| log_named.borrow_mut().push("named".into()))
                    .child(
                        v_flex()
                            .child(Text::new("General").access_key('g'))
                            .child(Text::new("Language and appearance").secondary()),
                    )
                    .into_any_element(),
                Button::new("unnamed-header")
                    .access_key('u')
                    .on_click(move |_, _, _| log_unnamed.borrow_mut().push("unnamed".into()))
                    .child(
                        v_flex()
                            .child(Text::new("Updates").access_key('u'))
                            .child(Text::new("Automatic checks").secondary()),
                    )
                    .into_any_element(),
                Text::new("Extra").access_key('x').into_any_element(),
                Text::empty().access_key('e').into_any_element(),
                Dialog::new("modal", &dialog)
                    .title("Confirm")
                    .action(
                        Button::new("dlg-btn")
                            .access_key('d')
                            .accessibility_label("Discard")
                            .child(
                                v_flex()
                                    .child(Text::new("Discard").access_key('d'))
                                    .child(Text::new("Lose unsaved edits").secondary()),
                            ),
                    )
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        let before = bounds_of(window, "named-header");
        assert_eq!(underlines(window), 0);

        // Alt on page underlines all three texts (named, unnamed, standalone).
        hold_alt(window, true, cx);
        assert_eq!(underlines(window), 3);
        assert_eq!(bounds_of(window, "named-header"), before);
        hold_alt(window, false, cx);
        assert_eq!(underlines(window), 0);

        // Standalone Text::access_key is NOT a target: Alt+X does nothing.
        key(window, "alt-x", cx);
        assert!(is_focused(window, "document"));
        assert_eq!(taken(&log), [""; 0]);
        // The buttons with children still work via their own access_key.
        key(window, "alt-g", cx);
        assert_eq!(taken(&log), ["named"]);

        // Keyboard-opened modal Dialog underlines its Text::access_key from
        // the start, and hides the page's behind it even while Alt is held.
        dialog.open(window, cx);
        settle(window, cx);
        assert_eq!(underlines(window), 1);
        hold_alt(window, true, cx);
        assert_eq!(underlines(window), 1);
        hold_alt(window, false, cx);
        dialog.close(window, cx);
        settle(window, cx);

        // Pointer-opened modal Dialog hides its Text::access_key until Alt.
        window.click("document", cx);
        dialog.open(window, cx);
        settle(window, cx);
        assert_eq!(underlines(window), 0);
        tap_alt(window, cx);
        assert_eq!(underlines(window), 1);
        dialog.close(window, cx);
        settle(window, cx);

        // Always-shown global setting underlines Text::access_key too.
        change_always_show_access_keys(true, cx);
        settle(window, cx);
        assert_eq!(underlines(window), 3);
    });

    // Screen reader check while underlines are shown: nothing announced twice
    // and standalone Text carries no shortcut.
    let nodes = announced(cx, window);
    let count_text = |text: &str| {
        nodes
            .iter()
            .filter(|(_, aria)| {
                aria["label"].as_str() == Some(text) || aria["value"].as_str() == Some(text)
            })
            .count()
    };
    assert_eq!(count_text("General"), 1, "named button announces once");
    assert_eq!(
        count_text("Language and appearance"),
        0,
        "named button suppresses child text nodes"
    );
    assert_eq!(count_text("Updates"), 1, "unnamed button title once");
    assert_eq!(
        count_text("Automatic checks"),
        1,
        "unnamed button description once"
    );
    assert_eq!(count_text("Extra"), 1, "standalone text once");
    assert!(
        nodes
            .iter()
            .filter(|(_, aria)| aria["value"].as_str() == Some("Extra"))
            .all(|(_, aria)| aria["keyboard_shortcut"].is_null()),
        "Text::access_key announces no keyboard shortcut"
    );

    // Reset global setting and check macOS underlines nothing.
    on(cx, window, |window, cx| {
        change_always_show_access_keys(false, cx);
        settle(window, cx);
    });
    set_os(cx, OperatingSystem::Mac);
    on(cx, window, |window, cx| {
        window.refresh();
        hold_alt(window, true, cx);
        assert_eq!(underlines(window), 0);
        hold_alt(window, false, cx);
    });

    // 2. Page whose ONLY access key is a standalone Text::access_key still
    // underlines when Alt is held (and supports AccessKey::at).
    let (solo, _) = mount_page(cx, |_, _, _| {
        vec![
            Text::new("Match case")
                .access_key(AccessKey::new('c').at(6))
                .into_any_element(),
        ]
    });
    on(cx, solo, |window, cx| {
        assert_eq!(underlines(window), 0);
        hold_alt(window, true, cx);
        assert_eq!(underlines(window), 1);
        hold_alt(window, false, cx);
        assert_eq!(underlines(window), 0);
    });
}

#[gpui_kit::test]
fn several_controls_with_one_letter_answer_in_tab_order_after_focus(cx: &mut TestAppContext) {
    // 1. Find dialog case: "Find all" (tab_index 3) drawn before the field
    // (tab_index 1) and "In selection" (tab_index 2), plus wrap from after,
    // non-Tab-stop controls, labels standing for a control, equal-tab_index
    // focus among targets, surface scopes and single-control unchanged.
    let field_slot: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let after_slot: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let label_slot: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let surface_focus = cx.update(|cx| cx.focus_handle());
    let (window, log) = mount_page(cx, {
        let (field_slot, after_slot, label_slot, surface_focus) = (
            field_slot.clone(),
            after_slot.clone(),
            label_slot.clone(),
            surface_focus.clone(),
        );
        move |log, window, cx| {
            let field = window.use_keyed_state("field-tab", cx, InputState::new);
            let after = window.use_keyed_state("after-tab", cx, InputState::new);
            let label_target_input =
                window.use_keyed_state("label-target-tab", cx, InputState::new);
            *field_slot.borrow_mut() = Some(field.clone());
            *after_slot.borrow_mut() = Some(after.clone());
            *label_slot.borrow_mut() = Some(label_target_input.clone());
            let _ = field.read(cx).focus_handle(cx).tab_index(1);
            let _ = after.read(cx).focus_handle(cx).tab_index(4);
            let _ = label_target_input.read(cx).focus_handle(cx).tab_index(30);
            vec![
                div()
                    .flex()
                    .gap(px(8.))
                    .child(button(log, "find-all", "Find all", 'i').tab_index(3))
                    .child(Input::new(&field).w(px(100.)))
                    .child(
                        Checkbox::new("in-selection")
                            .label("In selection")
                            .access_key('i')
                            .tab_index(2),
                    )
                    .child(Input::new(&after).w(px(100.)))
                    .into_any_element(),
                div()
                    .flex()
                    .gap(px(8.))
                    .child(button(log, "stop-1", "Save", 's').tab_index(11))
                    .child(button(log, "stop-3", "Sort", 's').tab_index(13))
                    .child(
                        button(log, "non-stop", "Send", 's')
                            .tab_index(12)
                            .tab_stop(false),
                    )
                    .into_any_element(),
                div()
                    .flex()
                    .gap(px(8.))
                    .child(
                        Label::new("Later")
                            .access_key('l')
                            .for_control(&label_target_input.read(cx).focus_handle(cx)),
                    )
                    .child(button(log, "mid-l", "Link", 'l').tab_index(25))
                    .child(Input::new(&label_target_input).w(px(100.)))
                    .into_any_element(),
                div()
                    .flex()
                    .gap(px(8.))
                    .child(button(log, "eq-a", "Alpha", 'a'))
                    .child(button(log, "eq-mid", "Middle", 'm'))
                    .child(button(log, "eq-b", "Amber", 'a'))
                    .child(button(log, "solo", "Unique", 'u').tab_index(50))
                    .into_any_element(),
                AccessKeySurface::new(
                    &surface_focus,
                    div()
                        .flex()
                        .gap(px(8.))
                        .track_focus(&surface_focus)
                        .child(button(log, "surf-2", "Query two", 'q').tab_index(20))
                        .child(button(log, "surf-1", "Query one", 'q').tab_index(1)),
                )
                .with_reach(AccessKeyReach::Anywhere)
                .into_any_element(),
            ]
        }
    });

    let field = field_slot.borrow().clone().unwrap();
    let after = after_slot.borrow().clone().unwrap();
    let label_target_input = label_slot.borrow().clone().unwrap();
    on(cx, window, |window, cx| {
        // Focus in field (tab_index 1): Alt+I -> in-selection (2) -> find-all (3) -> in-selection.
        field.read(cx).focus_handle(cx).focus(window, cx);
        settle(window, cx);
        for id in ["in-selection", "find-all", "in-selection"] {
            key(window, "alt-i", cx);
            assert!(is_focused(window, id), "from field: expected {id}");
        }
        // Focus after all of them (tab_index 4): wraps round to in-selection (2).
        after.read(cx).focus_handle(cx).focus(window, cx);
        settle(window, cx);
        key(window, "alt-i", cx);
        assert!(is_focused(window, "in-selection"), "wrap from after");

        // Non-Tab-stop control sits between stop-1 (11) and stop-3 (13).
        window.click("stop-1", cx);
        settle(window, cx);
        let _ = taken(&log);
        for id in ["non-stop", "stop-3", "stop-1"] {
            key(window, "alt-s", cx);
            assert!(is_focused(window, id), "non-tab-stop: expected {id}");
        }

        // Label standing for a control uses the control's tab_index (30 > 25).
        field.read(cx).focus_handle(cx).focus(window, cx);
        settle(window, cx);
        key(window, "alt-l", cx);
        assert!(is_focused(window, "mid-l"));
        key(window, "alt-l", cx);
        assert!(
            label_target_input
                .read(cx)
                .focus_handle(cx)
                .is_focused(window)
        );
        key(window, "alt-l", cx);
        assert!(is_focused(window, "mid-l"));

        // Equal tab_index (0): focus on target `eq-mid` between `eq-a` and
        // `eq-b` starts at `eq-b`, then wraps to `eq-a`.
        window.click("eq-mid", cx);
        settle(window, cx);
        let _ = taken(&log);
        for id in ["eq-b", "eq-a", "eq-b"] {
            key(window, "alt-a", cx);
            assert!(is_focused(window, id), "equal tab_index: expected {id}");
        }

        // Surface scope: page focus at tab_index 4 does not offset surface 'q'.
        after.read(cx).focus_handle(cx).focus(window, cx);
        settle(window, cx);
        for id in ["surf-1", "surf-2", "surf-1"] {
            key(window, "alt-q", cx);
            assert!(is_focused(window, id), "surface scope: expected {id}");
        }

        // Shared keys activated nothing; single control 'u' activates directly.
        assert_eq!(taken(&log), [""; 0]);
        key(window, "alt-u", cx);
        assert_eq!(taken(&log), ["solo"]);
    });

    // 2. Out-of-view rule kept: prefer the next in-view control in tab_index
    // order before scrolling to an out-of-view one; once cycling on them,
    // include the out-of-view one.
    let mid_slot: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let (scroll_win, scroll_log) = mount_page(cx, {
        let mid_slot = mid_slot.clone();
        move |log, window, cx| {
            let mid_field = window.use_keyed_state("mid-field", cx, InputState::new);
            *mid_slot.borrow_mut() = Some(mid_field.clone());
            let _ = mid_field.read(cx).focus_handle(cx).tab_index(2);
            let filler = (0usize..18).map(|i| {
                Checkbox::new(("pad", i))
                    .label(format!("Pad {i}"))
                    .tab_index(100 + i as isize)
                    .into_any_element()
            });
            let mut rows = vec![
                button(log, "first", "Save first", 's')
                    .tab_index(1)
                    .into_any_element(),
                Input::new(&mid_field).into_any_element(),
                button(log, "near", "Save near", 's')
                    .tab_index(4)
                    .into_any_element(),
            ];
            rows.extend(filler);
            rows.push(
                button(log, "far", "Save far", 's')
                    .tab_index(3)
                    .into_any_element(),
            );
            vec![
                div()
                    .w(px(600.))
                    .h(px(300.))
                    .flex()
                    .flex_col()
                    .child(Page::new("page").title("Settings").children(rows))
                    .into_any_element(),
            ]
        }
    });
    let mid_field = mid_slot.borrow().clone().unwrap();
    on(cx, scroll_win, |window, cx| {
        settle(window, cx);
        assert!(is_in_view(window, Region::Page, "first"));
        assert!(is_in_view(window, Region::Page, "near"));
        assert!(is_out_of_view(window, Region::Page, "far"));
        mid_field.read(cx).focus_handle(cx).focus(window, cx);
        settle(window, cx);
        key(window, "alt-s", cx);
        assert!(is_focused(window, "near"), "prefers in-view after focus");
        key(window, "alt-s", cx);
        assert!(is_focused(window, "first"), "wraps to first in tab order");
    });
    press(cx, scroll_win, "alt-s");
    on(cx, scroll_win, |window, _| {
        assert!(is_focused(window, "far"), "cycles to out-of-view far");
        assert!(is_in_view(window, Region::Page, "far"));
    });
    assert_eq!(taken(&scroll_log), [""; 0]);
}

#[gpui_kit::test]
fn swallowed_keys_do_not_block_shortcuts_missed_releases_or_prior_key_ups(cx: &mut TestAppContext) {
    // 1. After Alt+N is swallowed within 0.7 s of activation (without KeyUp),
    // an ordinary shortcut (Ctrl+N) is still delivered instead of swallowed.
    {
        let open = DialogHandle::new(true);
        let (window, log) = mount_app(cx, {
            let open = open.clone();
            move |log, _, _| {
                vec![
                    Dialog::new("confirm", &open)
                        .title("Save changes?")
                        .action(button(log, "no", "Don't save", 'n'))
                        .into_any_element(),
                ]
            }
        });
        bind(cx, "ctrl-n", None);
        hear_everywhere(cx, &log);
        gpui_kit::VisualTestContext::from_window(window, cx).deactivate_window();
        activate(cx, window);
        wait(cx, 100);
        on(cx, window, |window, cx| {
            window.key_down("alt-n", false, cx);
            assert_eq!(taken(&log), [""; 0], "alt-n within 0.7 s is swallowed");
        });
        wait(cx, 100);
        on(cx, window, |window, cx| {
            window.key_down("ctrl-n", false, cx);
            window.key_up("ctrl-n", cx);
        });
        assert_eq!(
            taken(&log),
            ["window"],
            "ctrl-n shortcut must not be swallowed after alt-n"
        );
        cx.update(|cx| cx.clear_key_bindings());
    }

    // 2. A key swallowed because it was already held in this window before a
    // modal dialog opened must stop being swallowed once quiet > 0.7 s even if
    // its release was missed.
    {
        let open = DialogHandle::new(false);
        let (window, log) = mount_app(cx, {
            let open = open.clone();
            move |log, _, _| {
                let trigger = open.clone();
                vec![
                    Button::new("trigger")
                        .label("Ask")
                        .on_click(move |_, window, cx| trigger.open(window, cx))
                        .into_any_element(),
                    Dialog::new("confirm", &open)
                        .title("Save changes?")
                        .action(button(log, "no", "Don't save", 'n'))
                        .into_any_element(),
                ]
            }
        });
        on(cx, window, |window, cx| {
            window.key_down("n", false, cx);
            window.click("trigger", cx);
            settle(window, cx);
            assert!(open.is_open());
            window.key_down("alt-n", false, cx);
            assert_eq!(taken(&log), [""; 0], "held key from before open swallowed");
        });
        // Release missed: quiet > 0.7 s ends the swallow.
        wait(cx, 750);
        on(cx, window, |window, cx| {
            window.key_down("alt-n", false, cx);
            settle(window, cx);
            window.key_up("alt-n", cx);
        });
        assert_eq!(
            taken(&log),
            ["no"],
            "same-window swallowed key must recover after > 0.7 s quiet"
        );
    }

    // 3. Releasing a key that became `over` (another key went down before the
    // release) within 0.7 s of activation still unblocks a fresh press of it.
    {
        let open = DialogHandle::new(true);
        let (window, log) = mount_app(cx, {
            let open = open.clone();
            move |log, _, _| {
                vec![
                    Dialog::new("confirm", &open)
                        .title("Save changes?")
                        .action(button(log, "no", "Don't save", 'n'))
                        .into_any_element(),
                ]
            }
        });
        gpui_kit::VisualTestContext::from_window(window, cx).deactivate_window();
        activate(cx, window);
        wait(cx, 100);
        on(cx, window, |window, cx| {
            window.key_down("alt-n", false, cx);
            assert_eq!(taken(&log), [""; 0]);
            window.key_down("tab", false, cx);
            window.key_up("alt-n", cx);
            window.key_up("tab", cx);
        });
        wait(cx, 50);
        on(cx, window, |window, cx| {
            window.key_down("alt-n", false, cx);
            settle(window, cx);
            window.key_up("alt-n", cx);
        });
        assert_eq!(
            taken(&log),
            ["no"],
            "prior key-up within 0.7 s must unblock a fresh press"
        );
    }

    // 4. Within 0.7 s of activation, Alt underlines, page access keys,
    // non-modal dialogs, non-letter keys (Enter/Escape) and typing in a text
    // field inside a modal dialog still answer immediately.
    {
        let modal = DialogHandle::new(false);
        let non_modal = DialogHandle::new(false);
        let input_slot: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
        let nm_focus = cx.update(|cx| cx.focus_handle());
        let (window, log) = mount_page(cx, {
            let modal = modal.clone();
            let non_modal = non_modal.clone();
            let input_slot = input_slot.clone();
            let nm_focus = nm_focus.clone();
            move |log, window, cx| {
                let input = window.use_keyed_state("fast-input", cx, InputState::new);
                *input_slot.borrow_mut() = Some(input.clone());
                vec![
                    button(log, "page", "Page", 'p').into_any_element(),
                    Dialog::new("nm", &non_modal)
                        .non_modal()
                        .title("Non-modal")
                        .child(div().track_focus(&nm_focus).size(px(10.)))
                        .action(button(log, "nm-ok", "Okay", 'o'))
                        .into_any_element(),
                    Dialog::new("m", &modal)
                        .title("Modal")
                        .child(Input::new(&input).id("modal-field"))
                        .default_action(button(log, "ok", "OK", 'k'))
                        .action(button(log, "no", "Don't save", 'n'))
                        .into_any_element(),
                ]
            }
        });
        let input = input_slot.borrow().clone().unwrap();
        gpui_kit::VisualTestContext::from_window(window, cx).deactivate_window();
        activate(cx, window);
        wait(cx, 50);
        on(cx, window, |window, cx| {
            // Alt underlines and page access key work at once.
            hold_alt(window, true, cx);
            assert!(underlines(window) > 0, "Alt underlines show at once");
            hold_alt(window, false, cx);
            key(window, "alt-p", cx);
            assert_eq!(taken(&log), ["page"], "page key answers within 0.7 s");

            // Non-modal dialog answers at once.
            non_modal.open(window, cx);
            settle(window, cx);
            nm_focus.focus(window, cx);
            settle(window, cx);
            key(window, "alt-o", cx);
            assert_eq!(taken(&log), ["nm-ok"], "non-modal answers within 0.7 s");
            non_modal.close(window, cx);
            settle(window, cx);

            // Modal dialog: typing in field, Enter default action and Escape
            // all work within 0.7 s.
            modal.open(window, cx);
            settle(window, cx);
            input.read(cx).focus_handle(cx).focus(window, cx);
            settle(window, cx);
            key(window, "n", cx);
            assert_eq!(input.read(cx).value(), "n", "typing in modal field works");
            key(window, "enter", cx);
            assert_eq!(taken(&log), ["ok"], "Enter works within 0.7 s");
            key(window, "escape", cx);
            assert!(!modal.is_open(), "Escape works within 0.7 s");
        });
    }
}

#[gpui_kit::test]
fn equal_tab_index_cycles_past_focused_field_and_label_targets(cx: &mut TestAppContext) {
    let mid_slot: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let after_slot: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let (window, log) = mount_page(cx, {
        let mid_slot = mid_slot.clone();
        let after_slot = after_slot.clone();
        move |log, window, cx| {
            let mid = window.use_keyed_state("eq-mid-field", cx, InputState::new);
            let after = window.use_keyed_state("eq-after-label", cx, InputState::new);
            *mid_slot.borrow_mut() = Some(mid.clone());
            *after_slot.borrow_mut() = Some(after.clone());
            vec![
                div()
                    .flex()
                    .gap(px(8.))
                    .child(button(log, "eq-first", "Alpha", 'a'))
                    .child(button(log, "eq-mid-btn", "Jump", 'j'))
                    .child(
                        Field::new("eq-field", "Middle")
                            .access_key('m')
                            .child(Input::new(&mid).w(px(80.))),
                    )
                    .child(
                        Label::new("Amber")
                            .access_key('a')
                            .for_control(&after.read(cx).focus_handle(cx)),
                    )
                    .child(Input::new(&after).w(px(80.)))
                    .child(button(log, "eq-last", "Again", 'a'))
                    .into_any_element(),
            ]
        }
    });
    let mid = mid_slot.borrow().clone().unwrap();
    let after = after_slot.borrow().clone().unwrap();
    on(cx, window, |window, cx| {
        // Focus on a plain button before the label target (all tab_index 0):
        // Alt+A must go forward to the label's control, not back to eq-first.
        window.click("eq-mid-btn", cx);
        settle(window, cx);
        let _ = taken(&log);
        key(window, "alt-a", cx);
        assert!(
            after.read(cx).focus_handle(cx).is_focused(window),
            "from plain button: expected label's control next"
        );

        // Focus inside a Field (box target) before the label target:
        // Alt+A must go forward to the label's control, then eq-last, then eq-first.
        mid.read(cx).focus_handle(cx).focus(window, cx);
        settle(window, cx);
        key(window, "alt-a", cx);
        assert!(
            after.read(cx).focus_handle(cx).is_focused(window),
            "from focused Field: expected label's control next"
        );
        key(window, "alt-a", cx);
        assert!(is_focused(window, "eq-last"), "expected eq-last next");
        key(window, "alt-a", cx);
        assert!(is_focused(window, "eq-first"), "expected wrap to eq-first");
        assert_eq!(taken(&log), [""; 0]);
    });
}

// --- the key after one that scrolls ------------------------------------------

/// Sends `first`, and `second` as the next event: once the application is done
/// with the first, but before the platform asks for a frame.
fn press_both(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    first: &'static str,
    second: &'static str,
) {
    let send = |keys: &'static str, window: &mut Window, cx: &mut App| {
        let event = KeyDownEvent {
            keystroke: Keystroke::parse(keys).unwrap(),
            is_held: false,
            prefer_character_input: false,
        };
        window.dispatch_event(event.to_platform_input(), cx);
    };
    on(cx, window, |window, cx| {
        send(first, window, cx);
        window.defer(cx, move |window, cx| send(second, window, cx));
    });
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_key_the_application_stopped_stays_stopped_after_one_that_scrolls(cx: &mut TestAppContext) {
    // Before the window has its access keys, so this hears a key first.
    let stops = Rc::new(std::cell::Cell::new(false));
    cx.update(|cx| {
        let stops = stops.clone();
        cx.intercept_keystrokes(move |event, _, cx| {
            if stops.get() && event.keystroke.key == "x" {
                cx.stop_propagation();
            }
        })
        .detach();
    });
    bind(cx, "alt-x", None);
    // The keys of a dialog are answered before bindings, those of a page after.
    for region in [Region::Page, Region::Dialog] {
        for control_stops in [false, true] {
            let (window, log) =
                mount_rows(cx, region, move |log, _, _| {
                    let log = log.clone();
                    let save = Button::new("save").label("Save").access_key('s').on_click(
                        move |_, _, cx| {
                            log.borrow_mut().push("save".into());
                            if control_stops {
                                cx.stop_propagation();
                            }
                        },
                    );
                    vec![save.into_any_element()]
                });
            hear_everywhere(cx, &log);
            for is_stopped in [true, false] {
                let case = format!("{region:?}, {is_stopped}, by the control: {control_stops}");
                on(cx, window, |window, cx| {
                    scroll_out(window, cx, region, "save", false);
                });
                stops.set(is_stopped);
                press_both(cx, window, "alt-s", "alt-x");
                let expected: &[&str] = match is_stopped {
                    true => &["save"],
                    false => &["save", "global"],
                };
                assert_eq!(taken(&log), expected, "{case}");
                on(cx, window, |window, cx| {
                    release(window, "alt-x", cx);
                    release(window, "alt-s", cx);
                });
            }
        }
    }
}

#[gpui_kit::test]
fn the_key_after_one_that_scrolls_finds_what_that_one_made(cx: &mut TestAppContext) {
    for region in [Region::Page, Region::Dialog] {
        let (window, log) =
            mount_rows(cx, region, |log, window, cx| {
                let made = window.use_keyed_state("made", cx, |_, _| false);
                let next = made
                    .read(cx)
                    .then(|| button(log, "next", "Next", 'n').into_any_element());
                let log = log.clone();
                let save = Button::new("save").label("Save").access_key('s').on_click(
                    move |_, window, cx| {
                        log.borrow_mut().push("save".into());
                        made.update(cx, |made, _| *made = true);
                        window.refresh();
                    },
                );
                [save.into_any_element()].into_iter().chain(next).collect()
            });
        on(cx, window, |window, cx| {
            scroll_out(window, cx, region, "save", false);
        });
        press_both(cx, window, "alt-s", "alt-n");
        assert_eq!(taken(&log), ["save", "next"], "{region:?}");
    }
}
