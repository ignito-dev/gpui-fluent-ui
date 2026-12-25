//! UI integration tests for [`fluent_components::SplitButton`].

mod common;

use std::{cell::RefCell, rc::Rc};

use common::{SMALL_WINDOW, announced, announced_node, bounds_of, mount, on};
use fluent_assets::IconName;
use fluent_components::button::part as button;
use fluent_components::menu::part as menu;
use fluent_components::splitbutton::part;
use fluent_components::{Menu, MenuItem, MenuList, Sizable as _, SplitButton};
use gpui_kit::test::{TestEventExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, App, InteractiveElement as _, IntoElement as _, MouseButton,
    ParentElement as _, Role, Styled as _, TestAppContext, Window, div, px,
};

/// What the halves did, in order.
type Log = Rc<RefCell<Vec<&'static str>>>;

/// Mounts one split button built by `configure`, with a button before it,
/// logging each half's activations.
fn mount_split(
    cx: &mut TestAppContext,
    configure: impl Fn(SplitButton) -> SplitButton + 'static,
) -> (AnyWindowHandle, Log) {
    let log: Log = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let log = log.clone();
        move |_, _| {
            let (action, menu) = (log.clone(), log.clone());
            vec![
                configure(
                    SplitButton::new("split")
                        .label("Save")
                        .on_click(move |_, _, _| action.borrow_mut().push("action"))
                        .on_menu_click(move |_, _, _| menu.borrow_mut().push("menu")),
                )
                .into_any_element(),
            ]
        }
    });
    (window, log)
}

fn taken(log: &Log) -> Vec<&'static str> {
    std::mem::take(&mut *log.borrow_mut())
}

fn is_focused(window: &Window, id: &'static str) -> bool {
    window
        .try_find(id)
        .is_some_and(|element| element.focused() == Some(true))
}

// Fluent's two halves are two buttons side by side: the action first, then
// the menu button, joined with no gap.
#[gpui_kit::test]
fn the_halves_are_two_buttons_side_by_side(cx: &mut TestAppContext) {
    let (window, _) = mount_split(cx, |split| split);
    on(cx, window, |window, _| {
        let whole = bounds_of(window, "split");
        let action = bounds_of(window, part::PRIMARY_ACTION);
        let menu = bounds_of(window, part::MENU_BUTTON);
        assert_eq!(action.left(), whole.left());
        assert_eq!(action.right(), menu.left(), "{action:?} {menu:?}");
        assert_eq!(menu.right(), whole.right());
        assert_eq!(action.size.height, px(32.));
        assert_eq!(menu.size.height, px(32.));
        // The menu half is the narrowest a target beside another may be.
        assert_eq!(menu.size.width, px(24.));
        assert_eq!(window.find(part::PRIMARY_ACTION).role(), Some(Role::Button));
        assert_eq!(window.find(part::MENU_BUTTON).role(), Some(Role::Button));
        // The menu half carries MenuButton's chevron, and the action half
        // none.
        let chevron = bounds_of(window, button::MENU_ICON);
        assert!(menu.contains(&chevron.center()), "{menu:?} {chevron:?}");
    });
}

#[gpui_kit::test]
fn each_half_answers_its_own_click(cx: &mut TestAppContext) {
    let (window, log) = mount_split(cx, |split| split);
    on(cx, window, |window, cx| {
        window.click(part::PRIMARY_ACTION, cx);
        window.click(part::MENU_BUTTON, cx);
        window.click(part::PRIMARY_ACTION, cx);
    });
    assert_eq!(taken(&log), ["action", "menu", "action"]);
}

// Each half is a tab stop, in order, and Enter and Space activate the one
// with focus.
#[gpui_kit::test]
fn each_half_is_a_tab_stop_activated_by_enter_and_space(cx: &mut TestAppContext) {
    for key in ["enter", "space"] {
        let (window, log) = mount_split(cx, |split| split);
        on(cx, window, |window, cx| {
            window.press("tab", cx);
            assert!(is_focused(window, part::PRIMARY_ACTION), "{key}");
            window.press(key, cx);
            window.press("tab", cx);
            assert!(is_focused(window, part::MENU_BUTTON), "{key}");
            window.press(key, cx);
            window.press("shift-tab", cx);
            assert!(is_focused(window, part::PRIMARY_ACTION), "{key}");
        });
        assert_eq!(taken(&log), ["action", "menu"], "{key}");
    }
}

// A disabled split button does nothing and is no tab stop; Fluent's
// `disabledFocusable` keeps both halves in the tab order, still inert.
#[gpui_kit::test]
fn a_disabled_split_button_refuses_both_halves(cx: &mut TestAppContext) {
    let (window, log) = mount_split(cx, |split| split.disabled(true));
    on(cx, window, |window, cx| {
        window.click(part::PRIMARY_ACTION, cx);
        window.click(part::MENU_BUTTON, cx);
        window.press("tab", cx);
        assert!(!is_focused(window, part::PRIMARY_ACTION));
        assert!(!is_focused(window, part::MENU_BUTTON));
        assert_eq!(window.find(part::PRIMARY_ACTION).disabled(), Some(true));
        assert_eq!(window.find(part::MENU_BUTTON).disabled(), Some(true));
    });
    assert!(taken(&log).is_empty());

    let (window, log) = mount_split(cx, |split| split.disabled_focusable(true));
    on(cx, window, |window, cx| {
        window.click(part::PRIMARY_ACTION, cx);
        window.click(part::MENU_BUTTON, cx);
        window.press("tab", cx);
        assert!(is_focused(window, part::PRIMARY_ACTION));
        window.press("enter", cx);
        window.press("tab", cx);
        assert!(is_focused(window, part::MENU_BUTTON));
        window.press("space", cx);
    });
    assert!(taken(&log).is_empty());
    assert!(
        SplitButton::new("a")
            .disabled_focusable(true)
            .is_disabled_focusable()
    );
    assert!(SplitButton::new("a").disabled(true).is_disabled());
}

// Fluent labels the menu half by the action half (`aria-labelledby`), and it
// says whether its menu is open.
#[gpui_kit::test]
fn the_menu_half_is_named_by_the_action_and_announces_its_menu(cx: &mut TestAppContext) {
    for expanded in [false, true] {
        let (window, _) = mount_split(cx, move |split| split.expanded(expanded));
        on(cx, window, |window, _| {
            let action = window.find(part::PRIMARY_ACTION);
            assert_eq!(action.label(), Some("Save"));
            assert_eq!(action.expanded(), None, "the action opens nothing");
            let menu = window.find(part::MENU_BUTTON);
            assert_eq!(menu.label(), Some("Save"));
            assert_eq!(menu.expanded(), Some(expanded));
        });
        // The tree a screen reader is sent has both halves as buttons. Its
        // test record does not carry `has_popup`; the menu half is a
        // MenuButton, whose `aria-haspopup` Button's own tests read.
        let nodes = announced(cx, window);
        assert_eq!(announced_node(&nodes, part::MENU_BUTTON)["role"], "Button");
        assert_eq!(
            announced_node(&nodes, part::PRIMARY_ACTION)["role"],
            "Button"
        );
    }

    // A name of its own wins, and an icon-only action is named by its own.
    let (window, _) = mount_split(cx, |split| {
        split.menu_accessibility_label("More ways to save")
    });
    on(cx, window, |window, _| {
        assert_eq!(
            window.find(part::MENU_BUTTON).label(),
            Some("More ways to save")
        );
    });
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            SplitButton::new("split")
                .icon(IconName::CalendarMonth)
                .accessibility_label("Calendar")
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        assert_eq!(window.find(part::PRIMARY_ACTION).label(), Some("Calendar"));
        assert_eq!(window.find(part::MENU_BUTTON).label(), Some("Calendar"));
    });
}

// The menu half takes a glyph of its own in the chevron's place.
#[gpui_kit::test]
fn the_menu_half_takes_a_glyph_of_its_own(cx: &mut TestAppContext) {
    let (window, _) = mount_split(cx, |split| split.menu_icon(IconName::Filter).large());
    on(cx, window, |window, _| {
        let menu = bounds_of(window, part::MENU_BUTTON);
        let glyph = bounds_of(window, button::MENU_ICON);
        assert!(menu.contains(&glyph.center()));
        assert_eq!(glyph.size.width, px(16.), "a large split button's glyph");
        assert_eq!(menu.size.height, px(40.));
    });
}

/// Mounts a split button as a menu's trigger.
fn mount_menu(cx: &mut TestAppContext) -> (AnyWindowHandle, Log) {
    let log: Log = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let log = log.clone();
        move |_, _| {
            let (action, item) = (log.clone(), log.clone());
            vec![
                div()
                    .child(
                        Menu::new("menu")
                            .trigger(
                                SplitButton::new("split")
                                    .label("Save")
                                    .on_click(move |_, _, _| action.borrow_mut().push("action")),
                            )
                            .list(
                                MenuList::new().entry(
                                    MenuItem::new("copy", "Save a copy")
                                        .on_click(move |_, _, _| item.borrow_mut().push("copy")),
                                ),
                            ),
                    )
                    .into_any_element(),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    common::enable_a11y(cx, window);
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, window, |window, cx| window.render_frame(cx));
    (window, log)
}

fn menu_is_open(window: &Window) -> bool {
    window.try_find(menu::SURFACE).is_some()
}

fn settle(window: &mut Window, cx: &mut App) {
    window.render_frame(cx);
    window.render_frame(cx);
}

// As a menu's trigger the menu half opens and closes the menu and says so;
// the action half does its action and leaves the menu alone.
#[gpui_kit::test]
fn as_a_menu_trigger_the_menu_half_opens_the_menu(cx: &mut TestAppContext) {
    let (window, log) = mount_menu(cx);
    on(cx, window, |window, cx| {
        assert_eq!(window.find(part::MENU_BUTTON).expanded(), Some(false));
        window.click(part::PRIMARY_ACTION, cx);
        settle(window, cx);
        assert!(!menu_is_open(window));

        window.click(part::MENU_BUTTON, cx);
        settle(window, cx);
        assert!(menu_is_open(window));
        assert_eq!(window.find(part::MENU_BUTTON).expanded(), Some(true));
        common::assert_menu_active(window, "copy");

        window.press("enter", cx);
        settle(window, cx);
        assert!(!menu_is_open(window));
        assert_eq!(window.find(part::MENU_BUTTON).expanded(), Some(false));
    });
    assert_eq!(taken(&log), ["action", "copy"]);

    // From the keyboard: Tab twice, then Enter on the menu half.
    let (window, _) = mount_menu(cx);
    on(cx, window, |window, cx| {
        window.press("tab", cx);
        window.press("tab", cx);
        assert!(is_focused(window, part::MENU_BUTTON));
        window.press("enter", cx);
        settle(window, cx);
        assert!(menu_is_open(window));
        window.press("escape", cx);
        settle(window, cx);
        assert!(!menu_is_open(window));
        assert!(is_focused(window, part::MENU_BUTTON), "focus comes back");
    });
}

#[gpui_kit::test]
fn pressing_the_action_half_while_the_menu_is_open_dismisses_and_is_consumed(
    cx: &mut TestAppContext,
) {
    let (window, log) = mount_menu(cx);
    on(cx, window, |window, cx| {
        // Open the menu from the chevron half.
        window.click(part::MENU_BUTTON, cx);
        settle(window, cx);
        assert!(menu_is_open(window));
        assert_eq!(window.find(part::MENU_BUTTON).expanded(), Some(true));

        // Pressing the action half while the menu is open is an outside press:
        // it closes the menu and is consumed, so the action does not fire and
        // focus stays on the menu half.
        window.click(part::PRIMARY_ACTION, cx);
        settle(window, cx);
        assert!(!menu_is_open(window));
        assert_eq!(window.find(part::MENU_BUTTON).expanded(), Some(false));
        assert!(!is_focused(window, part::PRIMARY_ACTION));
        assert!(is_focused(window, part::MENU_BUTTON));
    });
    assert!(
        taken(&log).is_empty(),
        "dismissing press on the action half must not fire the action"
    );

    on(cx, window, |window, cx| {
        // The next press on the action half fires it normally.
        window.click(part::PRIMARY_ACTION, cx);
        settle(window, cx);
        assert!(!menu_is_open(window));

        // Pressing the chevron half while open still toggles it closed once.
        window.click(part::MENU_BUTTON, cx);
        settle(window, cx);
        assert!(menu_is_open(window));
        window.click(part::MENU_BUTTON, cx);
        settle(window, cx);
        assert!(!menu_is_open(window));
        assert_eq!(window.find(part::MENU_BUTTON).expanded(), Some(false));
    });
    assert_eq!(taken(&log), ["action"]);
}

#[gpui_kit::test]
fn a_middle_press_on_the_chevron_closes_the_menu_and_passes_through(cx: &mut TestAppContext) {
    let log: Log = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let log = log.clone();
        move |_, _| {
            let (action, item, parent_middle) = (log.clone(), log.clone(), log.clone());
            vec![
                div()
                    .p(px(24.))
                    .on_mouse_down(MouseButton::Middle, move |_, _, _| {
                        parent_middle.borrow_mut().push("middle parent");
                    })
                    .child(
                        Menu::new("menu")
                            .trigger(
                                SplitButton::new("split")
                                    .label("Save")
                                    .on_click(move |_, _, _| action.borrow_mut().push("action")),
                            )
                            .list(
                                MenuList::new().entry(
                                    MenuItem::new("copy", "Save a copy")
                                        .on_click(move |_, _, _| item.borrow_mut().push("copy")),
                                ),
                            ),
                    )
                    .into_any_element(),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    common::enable_a11y(cx, window);
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);

        // Middle press on the chevron half closes the menu and passes through.
        window.click(part::MENU_BUTTON, cx);
        settle(window, cx);
        assert!(menu_is_open(window));

        let chevron = bounds_of(window, part::MENU_BUTTON).center();
        window.pointer_down(chevron, MouseButton::Middle, cx);
        window.pointer_up(chevron, MouseButton::Middle, cx);
        settle(window, cx);
        assert!(
            !menu_is_open(window),
            "middle press on SplitButton chevron must close the menu"
        );

        // Middle press on the action half closes the menu and is consumed.
        window.click(part::MENU_BUTTON, cx);
        settle(window, cx);
        assert!(menu_is_open(window));

        let primary = bounds_of(window, part::PRIMARY_ACTION).center();
        window.pointer_down(primary, MouseButton::Middle, cx);
        window.pointer_up(primary, MouseButton::Middle, cx);
        settle(window, cx);
        assert!(!menu_is_open(window));
    });
    assert_eq!(taken(&log), ["middle parent"]);
}

#[gpui_kit::test]
fn clipped_split_button_chevron_is_not_exempt(cx: &mut TestAppContext) {
    use std::cell::Cell;

    use fluent_components::Button;

    let clipped = Rc::new(Cell::new(false));
    let log: Log = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let (clipped, log) = (clipped.clone(), log.clone());
        move |_, _| {
            let under_clicks = log.clone();
            vec![
                div()
                    .relative()
                    .w(px(260.))
                    .h(px(80.))
                    .child(
                        Button::new("under")
                            .label("Under target button")
                            .w(px(260.))
                            .on_click(move |_, _, _| under_clicks.borrow_mut().push("under")),
                    )
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .overflow_hidden()
                            .w(px(260.))
                            .h(if clipped.get() { px(0.) } else { px(48.) })
                            .child(
                                Menu::new("menu")
                                    .at(gpui_kit::point(px(300.), px(20.)))
                                    .trigger(SplitButton::new("split").label("Save"))
                                    .item(MenuItem::new("copy", "Save a copy")),
                            ),
                    )
                    .into_any_element(),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    common::enable_a11y(cx, window);
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.click(part::MENU_BUTTON, cx);
        settle(window, cx);
        assert!(menu_is_open(window));
        let old_chevron = bounds_of(window, part::MENU_BUTTON).center();
        assert!(bounds_of(window, "under").contains(&old_chevron));

        clipped.set(true);
        settle(window, cx);
        assert!(menu_is_open(window));

        window.pointer_down(old_chevron, MouseButton::Left, cx);
        window.pointer_up(old_chevron, MouseButton::Left, cx);
        settle(window, cx);
        assert!(!menu_is_open(window));
    });
    assert!(
        taken(&log).is_empty(),
        "press where clipped SplitButton chevron was must close menu and be consumed"
    );
}

#[gpui_kit::test]
fn rtl_mirrors_split_button_halves_divider_and_menu_trigger(cx: &mut TestAppContext) {
    use fluent_components::{Icon, button::part as button_part};
    use gpui_kit::base::LayoutDirection;

    fn build(cx: &mut TestAppContext) -> (AnyWindowHandle, Log) {
        let log: Log = Rc::default();
        let action = log.clone();
        let item = log.clone();
        let window = mount(cx, SMALL_WINDOW, move |_, _| {
            let (action, item) = (action.clone(), item.clone());
            vec![
                Menu::new("menu")
                    .trigger(
                        SplitButton::new("split")
                            .primary()
                            .icon(Icon::new(IconName::Save))
                            .label("Save")
                            .on_click(move |_, _, _| action.borrow_mut().push("action")),
                    )
                    .item(
                        MenuItem::new("copy", "Save a copy")
                            .on_click(move |_, _, _| item.borrow_mut().push("copy")),
                    )
                    .into_any_element(),
            ]
        });
        (window, log)
    }

    cx.update(|cx| cx.set_reduce_motion(true));

    // LTR baseline: primary on left, divider on primary's right edge, menu on right.
    let (ltr_window, _) = build(cx);
    on(cx, ltr_window, |window, cx| {
        window.render_frame(cx);
        let primary = bounds_of(window, part::PRIMARY_ACTION);
        let menu = bounds_of(window, part::MENU_BUTTON);
        let divider = bounds_of(window, part::DIVIDER);
        assert!(
            primary.right() <= menu.left() + px(1.),
            "LTR: primary ({primary:?}) should sit left of menu ({menu:?})"
        );
        assert!(
            (divider.center().x - primary.right()).abs() <= px(2.),
            "LTR: divider ({divider:?}) should sit on primary's right edge ({primary:?})"
        );
    });

    // RTL: menu half moves to the left, primary half to the right, divider sits on primary's left edge.
    cx.update(|cx| LayoutDirection::Rtl.set_global(cx));
    let (rtl_window, log) = build(cx);
    on(cx, rtl_window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, rtl_window, |window, cx| {
        window.render_frame(cx);
        let primary = bounds_of(window, part::PRIMARY_ACTION);
        let menu = bounds_of(window, part::MENU_BUTTON);
        let divider = bounds_of(window, part::DIVIDER);
        let icon = bounds_of(window, button_part::ICON);
        let label = bounds_of(window, button_part::LABEL);
        assert!(
            menu.right() <= primary.left() + px(1.),
            "RTL: menu half ({menu:?}) should sit left of primary half ({primary:?})"
        );
        assert!(
            (divider.center().x - primary.left()).abs() <= px(2.),
            "RTL: divider ({divider:?}) should sit on primary's left edge ({primary:?})"
        );
        assert!(
            icon.left() >= label.right(),
            "RTL: primary icon ({icon:?}) should sit right of label ({label:?})"
        );

        // Menu trigger hitbox follows the mirrored menu half on the left.
        window.click(part::MENU_BUTTON, cx);
        settle(window, cx);
        assert!(menu_is_open(window));
        window.click(part::PRIMARY_ACTION, cx);
        settle(window, cx);
        assert!(!menu_is_open(window));
    });
    assert!(
        taken(&log).is_empty(),
        "dismissing press on RTL primary half must not fire action"
    );
}

#[gpui_kit::test]
fn a_long_label_in_a_split_button_shrinks_in_a_narrow_row_and_inside_a_menu(
    cx: &mut TestAppContext,
) {
    use gpui_kit::base::TestSupportExt as _;
    use gpui_kit::size;

    const EMAIL: &str = "a.very.long.name@example.com";

    // Alone in a 200px row (both bare and as Menu::trigger), and beside a 40px sibling.
    let window = mount(cx, size(px(320.), px(280.)), |_, _| {
        vec![
            div()
                .id("row-bare")
                .test_support()
                .w(px(200.))
                .flex()
                .child(SplitButton::new("sb-bare").max_w_full().label(EMAIL))
                .into_any_element(),
            div()
                .id("row-menu")
                .test_support()
                .w(px(200.))
                .flex()
                .child(
                    Menu::new("sb-m")
                        .trigger(SplitButton::new("sb-menu").max_w_full().label(EMAIL))
                        .item(MenuItem::new("a", "Action")),
                )
                .into_any_element(),
            div()
                .id("row-sib")
                .test_support()
                .w(px(200.))
                .flex()
                .child(
                    Menu::new("sb-sib-m")
                        .trigger(SplitButton::new("sb-sib").max_w_full().label(EMAIL))
                        .item(MenuItem::new("a", "Action")),
                )
                .child(
                    div()
                        .id("side")
                        .test_support()
                        .flex_none()
                        .w(px(40.))
                        .h(px(32.)),
                )
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        let bare = bounds_of(window, "sb-bare");
        let in_menu = bounds_of(window, "sb-menu");
        let with_sib = bounds_of(window, "sb-sib");
        let side = bounds_of(window, "side");
        let row_sib = bounds_of(window, "row-sib");
        assert_eq!(bare.size.width, px(200.));
        assert_eq!(in_menu.size.width, px(200.));
        assert_eq!(with_sib.size.width, px(160.));
        assert_eq!(side.left(), with_sib.right());
        assert!(side.right() <= row_sib.right() + px(0.5));
    });
}

#[gpui_kit::test]
fn a_split_button_keeps_disjoint_below_min_width_and_fills_explicit_min_w(cx: &mut TestAppContext) {
    use gpui_kit::base::TestSupportExt as _;
    use gpui_kit::size;

    const EMAIL: &str = "a.very.long.name@example.com";
    let window = mount(cx, size(px(400.), px(260.)), |_, _| {
        vec![
            div()
                .w(px(120.))
                .flex()
                .child(SplitButton::new("sb-tight").max_w_full().label(EMAIL))
                .child(
                    div()
                        .id("side-bare")
                        .test_support()
                        .flex_none()
                        .w(px(40.))
                        .h(px(32.)),
                )
                .into_any_element(),
            div()
                .w(px(120.))
                .flex()
                .child(
                    Menu::new("sb-tight-m")
                        .trigger(SplitButton::new("sb-tight-menu").max_w_full().label(EMAIL))
                        .item(MenuItem::new("a", "Action")),
                )
                .child(
                    div()
                        .id("side-menu")
                        .test_support()
                        .flex_none()
                        .w(px(40.))
                        .h(px(32.)),
                )
                .into_any_element(),
            div()
                .w(px(360.))
                .flex()
                .child(SplitButton::new("sb-min").min_w(px(160.)).label("OK"))
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        let bare_menu = window.within("sb-tight").find(part::MENU_BUTTON).bounds();
        let side_bare = bounds_of(window, "side-bare");
        assert!(
            !bare_menu.intersects(&side_bare),
            "bare SplitButton menu half {bare_menu:?} must not overlap sibling {side_bare:?}"
        );
        let in_menu_half = window
            .within("sb-tight-menu")
            .find(part::MENU_BUTTON)
            .bounds();
        let side_menu = bounds_of(window, "side-menu");
        assert!(
            !in_menu_half.intersects(&side_menu),
            "Menu SplitButton menu half {in_menu_half:?} must not overlap sibling {side_menu:?}"
        );
        let sb_min = bounds_of(window, "sb-min");
        let primary = window.within("sb-min").find(part::PRIMARY_ACTION).bounds();
        let menu = window.within("sb-min").find(part::MENU_BUTTON).bounds();
        assert_eq!(sb_min.size.width, px(160.));
        assert!(
            (primary.size.width + menu.size.width - sb_min.size.width).abs() <= px(0.5),
            "primary {primary:?} + menu {menu:?} must fill SplitButton {sb_min:?} with no gap"
        );
    });
}
