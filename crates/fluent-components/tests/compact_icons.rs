//! What icons do in a compact application: one whose
//! [`fluent_components::change_control_size`] is `Small`.

mod common;

use common::{SMALL_WINDOW, bounds_of, mount, on};
use fluent_components::{
    Accordion, AccordionItem, Breadcrumb, BreadcrumbItem, Button, Combobox, ComboboxState,
    DataGrid, DataGridColumn, DataGridState, Dialog, DialogHandle, Drawer, Dropdown, DropdownState,
    FindBar, FindState, FluentSize, Hamburger, Icon, IconName, InputState, InteractionTag,
    ListboxOption, MenuItem, MenuList, MessageBar, Nav, NavCategory, NavItem, NavRowAction,
    NavSubItem, SearchBox, SettingsCard, Sizable as _, StatusBar, StatusItem, Switch,
    SwitchLabelPosition, Tab, TabList, Table, TableCellLayout, TableColumn, TableRow, Tag, Toolbar,
    ToolbarButton, Tree, TreeItem, TreeItemLayout, TreeState, breadcrumb, change_control_size,
    combobox, dialog, drawer, dropdown, findbar, messagebar, nav, searchbox, switch, tablist, tag,
};
use fluent_theme::FluentTheme;
use gpui_kit::base::{LayoutDirection, TestSupportExt as _};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyElement, AnyWindowHandle, App, AppContext as _, Bounds, ElementId, InteractiveElement as _,
    IntoElement, ParentElement as _, Pixels, Size, Styled as _, TestAppContext, Window, div, px,
    size,
};

const TALL_WINDOW: Size<Pixels> = size(px(900.), px(1400.));
const NARROW_WINDOW: Size<Pixels> = size(px(320.), px(480.));

/// The id every control draws its icon under.
const GLYPH: &str = "glyph";

fn boxed(id: &'static str, child: impl IntoElement) -> AnyElement {
    div()
        .id(id)
        .test_support()
        .flex()
        .items_start()
        .child(child)
        .into_any_element()
}

fn set_density(cx: &mut TestAppContext, window: AnyWindowHandle, size: FluentSize) {
    cx.update(|cx| change_control_size(size, cx));
    settle(cx, window);
}

/// Draws until what is laid out from the frame before is where it ends up.
fn settle(cx: &mut TestAppContext, window: AnyWindowHandle) {
    cx.update(|cx| cx.set_reduce_motion(true));
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        for _ in 0..3 {
            window.render_frame(cx);
        }
    });
}

fn within(window: &mut Window, scope: &'static str, id: impl Into<ElementId>) -> Bounds<Pixels> {
    window.within(scope).find(id).bounds()
}

fn square(edge: f32) -> Size<Pixels> {
    size(px(edge), px(edge))
}

#[track_caller]
fn assert_centred(inner: Bounds<Pixels>, outer: Bounds<Pixels>, what: &str) {
    let (inner, outer) = (inner.center(), outer.center());
    assert!(
        (inner.x - outer.x).abs() < px(0.01) && (inner.y - outer.y).abs() < px(0.01),
        "{what}: {inner:?} is not in the middle of {outer:?}"
    );
}

/// Buttons as an application writes them, each with no size of its own.
fn buttons() -> Vec<AnyElement> {
    let button = |id: &'static str, icon: Icon| {
        Button::new(id)
            .subtle()
            .icon(icon)
            .accessibility_label(id)
            .into_any_element()
    };
    vec![
        button("save", Icon::new(IconName::Save)),
        button("cross-12", Icon::new(IconName::Dismiss12)),
        button("cross-16", Icon::new(IconName::Dismiss16)),
        button("cross-20", Icon::new(IconName::Dismiss)),
        button("cross-24", Icon::new(IconName::Dismiss24)),
        button("own", Icon::from_path("app/dismiss-12.svg")),
        button("edge", Icon::new(IconName::Dismiss12).with_edge(px(18.))),
        Button::new("medium")
            .medium()
            .icon(IconName::Dismiss12)
            .into_any_element(),
        Button::new("large")
            .large()
            .icon(IconName::Dismiss12)
            .into_any_element(),
        Button::new("loading").loading(true).into_any_element(),
    ]
}

#[gpui_kit::test]
fn a_buttons_icon_follows_a_compact_application(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| buttons());
    set_density(cx, window, FluentSize::Small);

    on(cx, window, |window, _| {
        for (id, edge) in [
            ("save", 16.),
            // A drawing made for a smaller size keeps it.
            ("cross-12", 12.),
            ("cross-16", 16.),
            // One made for a larger size does not.
            ("cross-20", 16.),
            ("cross-24", 16.),
            // A path of the application's own says nothing about its size.
            ("own", 16.),
            // An edge the application set always wins.
            ("edge", 18.),
        ] {
            let button = bounds_of(window, id);
            let glyph = within(window, id, GLYPH);
            assert_eq!(glyph.size, square(edge), "{id}");
            assert_eq!(button.size, square(24.), "{id}: the hit area is the same");
            assert_centred(glyph, button, id);
        }
        // Another size in the same application is drawn as ever.
        assert_eq!(within(window, "medium", GLYPH).size, square(20.));
        assert_eq!(within(window, "large", GLYPH).size, square(24.));
    });
}

#[gpui_kit::test]
fn a_small_control_of_a_normal_application_is_unchanged(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Button::new("small")
                .small()
                .icon(IconName::Save)
                .into_any_element(),
            Button::new("cross")
                .small()
                .icon(IconName::Dismiss12)
                .into_any_element(),
            Switch::new("switch").small().into_any_element(),
        ]
    });
    // The setting never made, and made at the size it has anyway.
    for tier in [None, Some(FluentSize::Medium), Some(FluentSize::Large)] {
        if let Some(tier) = tier {
            set_density(cx, window, tier);
        }
        on(cx, window, |window, _| {
            assert_eq!(within(window, "small", GLYPH).size, square(20.), "{tier:?}");
            assert_eq!(within(window, "cross", GLYPH).size, square(20.), "{tier:?}");
            assert_eq!(bounds_of(window, "switch").size.height, px(32.), "{tier:?}");
        });
    }
}

#[gpui_kit::test]
fn changing_the_size_redraws_every_open_window(cx: &mut TestAppContext) {
    let first = mount(cx, SMALL_WINDOW, |_, _| buttons());
    let second = mount(cx, SMALL_WINDOW, |_, _| buttons());
    for (tier, save, cross) in [
        (FluentSize::Medium, 20., 20.),
        (FluentSize::Small, 16., 12.),
        (FluentSize::Medium, 20., 20.),
        (FluentSize::Large, 24., 24.),
        (FluentSize::Small, 16., 12.),
    ] {
        cx.update(|cx| change_control_size(tier, cx));
        // The change alone draws the windows: nothing else asks for it.
        cx.run_until_parked();
        for window in [first, second] {
            on(cx, window, |window, _| {
                assert_eq!(within(window, "save", GLYPH).size, square(save));
                assert_eq!(within(window, "cross-12", GLYPH).size, square(cross));
            });
        }
    }
}

#[gpui_kit::test]
fn a_buttons_two_icons_share_one_square(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        let pair = |id: &'static str| {
            Button::new(id)
                .subtle()
                .icon(IconName::Dismiss12)
                .selected_icon(IconName::Dismiss)
                .label("Close")
        };
        vec![
            pair("rest").into_any_element(),
            pair("selected").selected(true).into_any_element(),
            Button::new("plain")
                .subtle()
                .icon(IconName::Save)
                .label("Close")
                .into_any_element(),
        ]
    });
    set_density(cx, window, FluentSize::Small);

    on(cx, window, |window, _| {
        let slot = within(window, "rest", GLYPH);
        assert_eq!(slot.size, square(16.));
        let at_rest = within(window, "rest", "glyph-rest");
        let under_pointer = within(window, "rest", "glyph-pointer");
        assert_eq!(at_rest.size, square(12.));
        assert_eq!(under_pointer.size, square(16.));
        assert_centred(at_rest, slot, "at rest");
        assert_centred(under_pointer, slot, "under the pointer");
        // Whichever is drawn, and however large it is, the button and its
        // label are where they are with any other icon.
        let label = |window: &mut Window, id: &'static str| {
            within(window, id, "label").left() - bounds_of(window, id).left()
        };
        for id in ["rest", "selected"] {
            assert_eq!(
                bounds_of(window, id).size,
                bounds_of(window, "plain").size,
                "{id}"
            );
            assert_eq!(label(window, id), label(window, "plain"), "{id}");
        }
    });
}

#[gpui_kit::test]
fn an_icon_alone_follows_only_a_size_it_is_given(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            boxed("unsized", Icon::new(IconName::Save)),
            boxed("small", Icon::new(IconName::Save).small()),
            boxed("small-cross", Icon::new(IconName::Dismiss12).small()),
            boxed(
                "edge",
                Icon::new(IconName::Dismiss12).small().with_edge(px(20.)),
            ),
        ]
    });
    let sizes = |window: &Window| {
        ["unsized", "small", "small-cross", "edge"].map(|id| bounds_of(window, id).size)
    };
    on(cx, window, |window, _| {
        assert_eq!(sizes(window), [20.; 4].map(square));
    });
    set_density(cx, window, FluentSize::Small);
    on(cx, window, |window, _| {
        assert_eq!(sizes(window), [20., 16., 12., 20.].map(square));
    });
}

/// Every control of the library that closes or clears with a cross and is laid
/// out in the page, each in a box of its own.
fn crosses(window: &mut Window, cx: &mut App) -> Vec<AnyElement> {
    let search = window
        .use_keyed_state("search-state", cx, |window, cx| {
            // A search box shows its cross only while it is focused.
            let state = cx.new(|cx| InputState::new(window, cx).default_value("budget"));
            state.update(cx, |state, cx| state.focus(window, cx));
            state
        })
        .read(cx)
        .clone();
    let find = window
        .use_keyed_state("find-state", cx, |window, cx| {
            cx.new(|cx| FindState::new(window, cx))
        })
        .read(cx)
        .clone();
    let dropdown = window
        .use_keyed_state("dropdown-state", cx, |window, cx| {
            cx.new(|cx| DropdownState::new(window, cx))
        })
        .read(cx)
        .clone();
    let combobox = window
        .use_keyed_state("combobox-state", cx, |window, cx| {
            cx.new(|cx| ComboboxState::new(window, cx))
        })
        .read(cx)
        .clone();
    vec![
        boxed("search", SearchBox::new(&search).w(px(200.))),
        boxed(
            "dropdown",
            Dropdown::new("dropdown-control", &dropdown)
                .option(ListboxOption::new("apple", "Apple"))
                .selected_values(["apple"])
                .clearable(true)
                .w(px(200.)),
        ),
        boxed(
            "combobox",
            Combobox::new("combobox-control", &combobox)
                .option(ListboxOption::new("apple", "Apple"))
                .selected_values(["apple"])
                .clearable(true)
                .w(px(200.)),
        ),
        boxed("tag", Tag::new("tag-control", "Shared").dismissible(true)),
        boxed(
            "tag-disabled",
            Tag::new("tag-off", "Shared")
                .dismissible(true)
                .disabled(true),
        ),
        boxed(
            "interaction-tag",
            InteractionTag::new("interaction-tag-control", "Shared").dismissible(true),
        ),
        div()
            .id("message-bar")
            .test_support()
            .w_full()
            .child(
                MessageBar::new("message-bar-control", "Your changes were not saved.")
                    .on_dismiss(|_, _, _| {}),
            )
            .into_any_element(),
        boxed("find-bar", FindBar::new("find-bar-control", &find)),
    ]
}

/// The box that holds each cross, and the edge of the one a press lands in: the
/// whole of a `Tag` is one button, and an `InteractionTag`'s is not square.
const CROSSES: [(&str, &str, Option<f32>); 8] = [
    ("search", searchbox::part::CLEAR_BUTTON, Some(16.)),
    ("dropdown", dropdown::part::CLEAR_BUTTON, Some(16.)),
    ("combobox", combobox::part::CLEAR_ICON, Some(16.)),
    ("tag", tag::part::DISMISS_ICON, None),
    ("tag-disabled", tag::part::DISMISS_ICON, None),
    ("interaction-tag", tag::part::SECONDARY, None),
    ("message-bar", messagebar::part::DISMISS, Some(24.)),
    ("find-bar", findbar::part::CLOSE, Some(24.)),
];

#[gpui_kit::test]
fn every_cross_is_twelve_pixels_in_a_compact_application(cx: &mut TestAppContext) {
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        for text_scale in [1., 2.] {
            let window = mount(cx, TALL_WINDOW, |window, cx| crosses(window, cx));
            cx.update(|cx| {
                LayoutDirection::set_global(direction, cx);
                FluentTheme::update(|theme| theme.set_text_scale(text_scale), cx);
            });
            set_density(cx, window, FluentSize::Small);

            on(cx, window, |window, _| {
                for (scope, part, edge) in CROSSES {
                    let case = format!("{scope}, {direction:?}, text at {text_scale}");
                    let holder = window.within(scope).find(part).bounds();
                    let glyph = window.within(scope).within(part).find(GLYPH).bounds();
                    assert_eq!(glyph.size, square(12.), "{case}");
                    if let Some(edge) = edge {
                        assert_eq!(holder.size, square(edge), "{case}");
                    }
                    if part == tag::part::DISMISS_ICON {
                        // The padding on each side is not the same.
                        assert_eq!(glyph.center().y, holder.center().y, "{case}");
                    } else {
                        assert_centred(glyph, holder, &case);
                    }
                }
            });
            cx.update(|cx| {
                LayoutDirection::set_global(LayoutDirection::Ltr, cx);
                FluentTheme::update(|theme| theme.set_text_scale(1.), cx);
                change_control_size(FluentSize::Medium, cx);
            });
        }
    }
}

#[gpui_kit::test]
fn a_dialogs_close_button_follows_the_application(cx: &mut TestAppContext) {
    for viewport in [SMALL_WINDOW, NARROW_WINDOW] {
        for modal in [true, false] {
            let window = mount(cx, viewport, move |window, cx| {
                let handle = window
                    .use_keyed_state("handle", cx, |_, _| DialogHandle::new(true))
                    .read(cx)
                    .clone();
                let dialog = Dialog::new("dialog", &handle)
                    .title("Rename")
                    .closable(true);
                let dialog = if modal { dialog } else { dialog.non_modal() };
                vec![dialog.into_any_element()]
            });
            for (tier, edge, glyph) in [
                (FluentSize::Medium, 32., 20.),
                (FluentSize::Small, 24., 12.),
                (FluentSize::Large, 32., 20.),
            ] {
                set_density(cx, window, tier);
                on(cx, window, |window, _| {
                    let case = format!("{tier:?} in {viewport:?}, modal: {modal}");
                    let close = bounds_of(window, dialog::part::CLOSE);
                    let cross = window.within(dialog::part::CLOSE).find(GLYPH).bounds();
                    let title = bounds_of(window, dialog::part::TITLE);
                    let body = bounds_of(window, dialog::part::BODY);
                    assert_eq!(close.size, square(edge), "{case}");
                    assert_eq!(cross.size, square(glyph), "{case}");
                    assert_centred(cross, close, &case);
                    assert_eq!(close.right(), body.right(), "{case}");
                    if tier == FluentSize::Small {
                        // One line of title, and the button beside its middle.
                        assert_eq!(close.center().y, title.center().y, "{case}");
                    } else {
                        assert_eq!(close.top(), body.top(), "{case}");
                    }
                });
            }
            cx.update(|cx| change_control_size(FluentSize::Medium, cx));
        }
    }
}

#[gpui_kit::test]
fn a_drawers_close_button_follows_its_density(cx: &mut TestAppContext) {
    for (density, tiers) in [
        (
            None,
            [
                (FluentSize::Medium, 32., 20.),
                (FluentSize::Small, 24., 12.),
            ],
        ),
        // One set on the drawer: a normal drawer in a compact application, and
        // a compact one in a normal application, are drawn as ever.
        (
            Some(FluentSize::Medium),
            [
                (FluentSize::Medium, 32., 20.),
                (FluentSize::Small, 32., 20.),
            ],
        ),
        (
            Some(FluentSize::Small),
            [
                (FluentSize::Medium, 32., 20.),
                (FluentSize::Small, 24., 12.),
            ],
        ),
    ] {
        let window = mount(cx, SMALL_WINDOW, move |_, _| {
            let drawer = Drawer::new("drawer")
                .open(true)
                .title("Details")
                .closable(true);
            vec![
                match density {
                    Some(density) => drawer.with_density(density),
                    None => drawer,
                }
                .into_any_element(),
            ]
        });
        for (tier, edge, glyph) in tiers {
            set_density(cx, window, tier);
            on(cx, window, |window, _| {
                let case = format!("{density:?} in {tier:?}");
                let close = bounds_of(window, drawer::part::CLOSE);
                let cross = window.within(drawer::part::CLOSE).find(GLYPH).bounds();
                let heading = bounds_of(window, drawer::part::HEADING);
                assert_eq!(close.size, square(edge), "{case}");
                assert_eq!(cross.size, square(glyph), "{case}");
                assert_centred(cross, close, &case);
                assert_eq!(close.center().y, heading.center().y, "{case}");
            });
        }
        cx.update(|cx| change_control_size(FluentSize::Medium, cx));
    }
}

/// Small controls that hold an icon beside their text, each in its own box.
fn labelled(window: &mut Window, cx: &mut App) -> Vec<AnyElement> {
    let tree = window
        .use_keyed_state("tree-state", cx, |_, cx| {
            cx.new(|cx| {
                TreeState::new(cx).with_items(
                    vec![
                        TreeItem::new("save", "Same"),
                        TreeItem::new("cross", "Same"),
                    ],
                    cx,
                )
            })
        })
        .read(cx)
        .clone();
    let grid = window
        .use_keyed_state("grid-state", cx, |_, cx| cx.new(DataGridState::new))
        .read(cx)
        .clone();
    let row = |id: &'static str, icon: IconName| {
        TableRow::new(id).cell(TableCellLayout::new("Same").icon(icon))
    };
    vec![
        boxed(
            "toolbar",
            Toolbar::new("toolbar-control")
                .small()
                .child(
                    ToolbarButton::new("t-save")
                        .small()
                        .icon(IconName::Save)
                        .label("Same"),
                )
                .child(
                    ToolbarButton::new("t-cross")
                        .small()
                        .icon(IconName::Dismiss12)
                        .label("Same"),
                )
                .child(
                    ToolbarButton::new("t-tall")
                        .small()
                        .vertical()
                        .icon(IconName::Dismiss12)
                        .label("Same"),
                )
                .child(
                    ToolbarButton::new("t-alone")
                        .small()
                        .icon(IconName::Dismiss12)
                        .accessibility_label("Alone"),
                ),
        ),
        boxed(
            "tabs",
            TabList::new("tabs-control")
                .small()
                .selected_value("b-save")
                .tab(Tab::new("b-save").icon(IconName::Save).label("Same"))
                .tab(Tab::new("b-cross").icon(IconName::Dismiss12).label("Same")),
        ),
        boxed(
            "icon-tabs",
            TabList::new("icon-tabs-control")
                .small()
                .selected_value("i-save")
                .tab(
                    Tab::new("i-save")
                        .icon(IconName::Save)
                        .accessibility_label("Save"),
                ),
        ),
        boxed(
            "nav",
            Nav::new("nav-control")
                .small()
                .selected_value("n-save")
                .entry(NavItem::new("n-save", "Same").icon(IconName::Save))
                .entry(
                    NavItem::new("n-cross", "Same")
                        .icon(IconName::Dismiss12)
                        .action(NavRowAction::new("n-new", "New").icon(IconName::Add)),
                )
                .entry(
                    NavCategory::new("n-files", "Same")
                        .icon(IconName::Folder)
                        .item(NavSubItem::new("n-sub", "Reports")),
                )
                .w(px(240.)),
        ),
        boxed("hamburger", Hamburger::new("hamburger-control").small()),
        boxed(
            "tree",
            Tree::new("tree-control", &tree)
                .small()
                .item(|row, _, _| {
                    TreeItemLayout::new().icon(if row.value().as_ref() == "save" {
                        IconName::Save
                    } else {
                        IconName::Dismiss12
                    })
                })
                .w(px(200.)),
        ),
        boxed(
            "accordion",
            Accordion::new("accordion-control")
                .small()
                .item(AccordionItem::new("a-save", "Same").icon(IconName::Save))
                .item(AccordionItem::new("a-cross", "Same").icon(IconName::Dismiss12))
                .w(px(200.)),
        ),
        boxed(
            "table",
            Table::new("table-control")
                .small()
                .column(TableColumn::new("name", "Name"))
                .row(row("r-save", IconName::Save))
                .row(row("r-cross", IconName::Dismiss12))
                .w(px(240.)),
        ),
        boxed(
            "grid",
            DataGrid::new("grid-control", &grid)
                .small()
                .column(DataGridColumn::new("name", "Name"))
                .row_count(1)
                .cell(|cell, _, _| cell.layout("Same").icon(IconName::Save).into_any_element())
                .w(px(240.)),
        ),
        boxed(
            "status",
            StatusBar::new("status-control")
                .small()
                .start(StatusItem::new("s-info", "Ready").icon(IconName::Save))
                .start(
                    StatusItem::new("s-sync", "Sync")
                        .icon(IconName::Save)
                        .on_click(|_, _, _| {}),
                )
                .w(px(300.)),
        ),
        boxed(
            "crumbs",
            Breadcrumb::new("crumbs-control")
                .small()
                .max_displayed_items(1)
                .item(BreadcrumbItem::new("one", "One"))
                .item(BreadcrumbItem::new("two", "Two"))
                .item(BreadcrumbItem::new("three", "Three")),
        ),
        boxed(
            "card",
            SettingsCard::new("card-control")
                .small()
                .icon(IconName::Dismiss12)
                .title("Same")
                .w(px(240.)),
        ),
    ]
}

/// The parts of [`labelled`] whose place must not depend on the density: what
/// is beside, round or under an icon.
fn landmarks(window: &mut Window) -> Vec<(String, Bounds<Pixels>)> {
    let mut found = Vec::new();
    for id in [
        "t-save",
        "t-tall",
        "t-alone",
        "b-save",
        "b-cross",
        "i-save",
        "n-save",
        "n-cross",
        "n-files",
        "n-new",
        "a-save",
        "a-cross",
        "r-save",
        "r-cross",
        "card-control",
    ] {
        found.push((id.to_owned(), bounds_of(window, id)));
    }
    for id in ["n-save", "n-cross", "n-files"] {
        found.push((
            format!("{id}'s label"),
            within(window, id, nav::part::LABEL),
        ));
    }
    for id in ["hamburger-control", breadcrumb::part::OVERFLOW] {
        found.push((id.to_owned(), bounds_of(window, id)));
    }
    found
}

#[gpui_kit::test]
fn smaller_icons_move_nothing_around_them(cx: &mut TestAppContext) {
    let window = mount(cx, TALL_WINDOW, |window, cx| labelled(window, cx));
    settle(cx, window);
    let normal = on(cx, window, |window, _| landmarks(window));
    set_density(cx, window, FluentSize::Small);

    on(cx, window, |window, _| {
        for ((id, normal), (_, compact)) in normal.into_iter().zip(landmarks(window)) {
            // A labelled control gives up the 4px its icon does.
            if !["t-save", "b-save", "b-cross"].contains(&id.as_str()) {
                assert_eq!(compact.size.width, normal.size.width, "{id}");
            }
            assert_eq!(compact.size.height, normal.size.height, "{id}");
            assert_eq!(compact.top(), normal.top(), "{id}");
            if id.starts_with('n') {
                assert_eq!(compact.left(), normal.left(), "{id}");
            }
        }
    });
}

#[gpui_kit::test]
fn icons_beside_text_follow_a_compact_application(cx: &mut TestAppContext) {
    let window = mount(cx, TALL_WINDOW, |window, cx| labelled(window, cx));
    set_density(cx, window, FluentSize::Small);

    on(cx, window, |window, _| {
        for (scope, edge) in [
            ("t-save", 16.),
            ("t-cross", 12.),
            ("t-tall", 12.),
            ("t-alone", 12.),
            ("b-save", 16.),
            ("b-cross", 12.),
            ("i-save", 16.),
            ("n-new", 16.),
            ("hamburger-control", 16.),
            ("r-save", 16.),
            ("r-cross", 12.),
            ("grid-control", 16.),
            ("s-sync", 16.),
            ("card-control", 16.),
        ] {
            let glyph = within(window, scope, GLYPH);
            assert_eq!(glyph.size, square(edge), "{scope}");
        }
        // In a nav an icon keeps the middle of the square its label is after.
        for (id, edge) in [("n-save", 16.), ("n-cross", 12.), ("n-files", 16.)] {
            let slot = within(window, id, nav::part::ICON);
            let glyph = window
                .within(id)
                .within(nav::part::ICON)
                .find(GLYPH)
                .bounds();
            assert_eq!(slot.size, square(20.), "{id}");
            assert_eq!(glyph.size, square(edge), "{id}");
            assert_centred(glyph, slot, id);
        }
        // An icon of either drawing, and the text beside it.
        for (save, cross, label) in [
            ("t-save", "t-cross", "label"),
            ("b-save", "b-cross", tablist::part::CONTENT),
        ] {
            let from_start = |window: &mut Window, id: &'static str| {
                within(window, id, label).left() - bounds_of(window, id).left()
            };
            assert_eq!(from_start(window, save), from_start(window, cross));
        }
        for id in ["t-alone", "hamburger-control"] {
            assert_centred(within(window, id, GLYPH), bounds_of(window, id), id);
        }
        let more = window.within(breadcrumb::part::OVERFLOW).find(GLYPH);
        assert_eq!(more.bounds().size, square(16.));
        assert_eq!(
            bounds_of(window, breadcrumb::part::OVERFLOW).size,
            square(32.)
        );
    });
}

#[gpui_kit::test]
fn an_icon_in_a_tree_grows_with_the_text(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |window, cx| {
        let tree = window
            .use_keyed_state("tree-state", cx, |_, cx| {
                cx.new(|cx| TreeState::new(cx).with_items(vec![TreeItem::new("only", "One")], cx))
            })
            .read(cx)
            .clone();
        vec![
            Tree::new("tree", &tree)
                .item(|_, _, _| TreeItemLayout::new().icon(IconName::Dismiss12))
                .w(px(200.))
                .into_any_element(),
        ]
    });
    for (tier, text_scale, edge) in [
        (FluentSize::Medium, 1., 20.),
        (FluentSize::Medium, 2., 40.),
        (FluentSize::Small, 1., 12.),
        (FluentSize::Small, 2., 24.),
    ] {
        cx.update(|cx| FluentTheme::update(|theme| theme.set_text_scale(text_scale), cx));
        set_density(cx, window, tier);
        on(cx, window, |window, _| {
            assert_eq!(
                within(window, "tree", GLYPH).size,
                square(edge),
                "{tier:?} with text at {text_scale}"
            );
        });
    }
}

#[gpui_kit::test]
fn a_menus_labels_are_one_column_whatever_the_icon(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            MenuList::new()
                .has_icons(true)
                .entry(MenuItem::new("save", "Same").icon(IconName::Save))
                .entry(MenuItem::new("cross", "Same").icon(IconName::Dismiss12))
                .entry(MenuItem::new("none", "Same"))
                .into_any_element(),
        ]
    });
    set_density(cx, window, FluentSize::Small);
    on(cx, window, |window, _| {
        let label = |window: &mut Window, id: &'static str| {
            within(window, id, fluent_components::menu::part::CONTENT).left()
        };
        assert_eq!(label(window, "save"), label(window, "cross"));
        assert_eq!(label(window, "save"), label(window, "none"));
        for id in ["save", "cross"] {
            assert_eq!(
                within(window, id, fluent_components::menu::part::ICON).size,
                square(16.)
            );
        }
    });
}

#[gpui_kit::test]
fn a_small_switch_is_one_control_high_in_a_compact_application(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        let switch = |id: &'static str, position| {
            Switch::new(id)
                .label("Sync")
                .with_label_position(position)
                .into_any_element()
        };
        vec![
            Switch::new("alone").into_any_element(),
            Switch::new("off").disabled(true).into_any_element(),
            switch("after", SwitchLabelPosition::After),
            switch("before", SwitchLabelPosition::Before),
            switch("above", SwitchLabelPosition::Above),
            Switch::new("medium").medium().into_any_element(),
        ]
    });
    let height = |window: &Window, id: &'static str| bounds_of(window, id).size.height;
    let medium = on(cx, window, |window, _| height(window, "medium"));

    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        for text_scale in [1., 2.] {
            cx.update(|cx| {
                LayoutDirection::set_global(direction, cx);
                FluentTheme::update(|theme| theme.set_text_scale(text_scale), cx);
            });
            set_density(cx, window, FluentSize::Small);
            on(cx, window, |window, _| {
                for id in ["alone", "off"] {
                    assert_eq!(height(window, id), px(24.), "{id}");
                }
                for id in ["after", "before"] {
                    let track = within(window, id, switch::part::INDICATOR);
                    let label = within(window, id, switch::part::LABEL);
                    // A line of caption text: 16px, and 32px at twice the size.
                    assert_eq!(
                        height(window, id),
                        px(24.).max(px(16. * text_scale)),
                        "{id}"
                    );
                    assert_eq!(track.center().y, bounds_of(window, id).center().y, "{id}");
                    assert_eq!(track.center().y, label.center().y, "{id}");
                }
                if text_scale == 1. {
                    assert_eq!(height(window, "medium"), medium);
                }
            });
        }
    }
}

#[gpui_kit::test]
fn a_menu_of_its_own_size_keeps_its_icons(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![boxed(
            "medium",
            MenuList::new()
                .medium()
                .entry(MenuItem::new("item", "Item").icon(IconName::Dismiss12)),
        )]
    });
    set_density(cx, window, FluentSize::Small);
    on(cx, window, |window, _| {
        assert_eq!(
            within(window, "item", fluent_components::menu::part::ICON).size,
            square(20.)
        );
    });
}
