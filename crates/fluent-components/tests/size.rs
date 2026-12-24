//! UI integration tests for application-wide control sizing
//! ([`fluent_components::control_size`] and [`fluent_components::change_control_size`]).

mod common;

use common::{SMALL_WINDOW, bounds_of, mount, on};
use fluent_assets::IconName;
use fluent_components::layout::NavigationToggle;
use fluent_components::{
    Accordion, AccordionItem, Avatar, AvatarGroup, AvatarGroupItem, Badge, Breadcrumb,
    BreadcrumbItem, Button, Calendar, Card, CardHeader, Carousel, CarouselCard, Checkbox, Combobox,
    ComboboxState, CommandPalette, CommandPaletteState, CompoundButton, ContextMenu, CounterBadge,
    DataGrid, DataGridColumn, DataGridSelectionMode, DataGridSize, DataGridState, DatePicker,
    DatePickerState, Dialog, DialogHandle, DocumentTab, DocumentTabs, DocumentTabsState, Drawer,
    DrawerSize, Dropdown, DropdownState, Field, FindBar, FindState, FluentSize, FontPicker,
    FontPickerState, Hamburger, Icon, InfoLabel, Input, InputState, InteractionTag, Label, List,
    ListRow, ListState, ListboxOption, Menu, MenuBar, MenuBarMenu, MenuItem, MenuList, Nav,
    NavItem, Persona, Popover, PresenceBadge, PresenceStatus, ProgressBar, Radio, RadioGroup,
    Rating, RatingDisplay, SearchBox, Select, SettingsCard, SettingsExpander, Sizable, Slider,
    SliderState, SpinButton, Spinner, SplitButton, StatusBar, StatusItem, Swatch, SwatchPicker,
    Switch, Tab, TabList, Table, TableCell, TableCellLayout, TableColumn, TableRow,
    TableSelectionType, TableSize, Tag, TagGroup, TagPicker, TagPickerOption, TagPickerSize,
    TagPickerState, TagSize, Text, Textarea, TextareaState, Toolbar, ToolbarButton, Tree, TreeItem,
    TreeItemLayout, TreeState, breadcrumb, calendar, carousel, change_control_size, commandpalette,
    control_size, datagrid, dialog, drawer, findbar, menubar, popover, table,
};
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, InteractiveElement as _, IntoElement, ParentElement as _,
    Pixels, Size, Styled as _, TestAppContext, Window, div, px, size,
};

const TALL_WINDOW: Size<Pixels> = size(px(900.), px(900.));

/// Wraps an element in an observed shrink-wrapped container so its laid-out
/// outer dimensions can be read back regardless of the element's internal id.
fn boxed(id: &'static str, child: impl IntoElement) -> AnyElement {
    div()
        .id(id)
        .test_support()
        .flex()
        .items_start()
        .child(child)
        .into_any_element()
}

/// Applies an optional explicit size tier to a `Sizable` control.
fn sized<C: Sizable>(control: C, tier: Option<FluentSize>) -> C {
    match tier {
        Some(tier) => control.with_size(tier),
        None => control,
    }
}

/// Switches the global control size and redraws the window in place.
fn set_global_size(cx: &mut TestAppContext, window: gpui_kit::AnyWindowHandle, tier: FluentSize) {
    cx.update(|cx| change_control_size(tier, cx));
    on(cx, window, |window, cx| window.render_frame(cx));
}

#[gpui_kit::test]
fn public_size_getters_return_option(cx: &mut TestAppContext) {
    assert_eq!(Field::size(&Field::new("f", "Name")), None);
    assert_eq!(
        Field::size(&Field::new("f", "Name").small()),
        Some(FluentSize::Small)
    );
    assert_eq!(Label::size(&Label::new("Name")), None);
    assert_eq!(
        Label::size(&Label::new("Name").large()),
        Some(FluentSize::Large)
    );
    assert_eq!(InfoLabel::size(&InfoLabel::new("i", "Name")), None);
    assert_eq!(
        InfoLabel::size(&InfoLabel::new("i", "Name").small()),
        Some(FluentSize::Small)
    );

    let plain_drawer = Drawer::new("d");
    assert_eq!(plain_drawer.density(), None);
    assert_eq!(plain_drawer.drawer_size(), DrawerSize::Small);
    assert_eq!(
        plain_drawer.with_density(FluentSize::Small).density(),
        Some(FluentSize::Small)
    );

    assert_eq!(Tag::new("t", "Rust").tag_size(), None);
    assert_eq!(
        Tag::new("t", "Rust").small().tag_size(),
        Some(TagSize::Small)
    );
    assert_eq!(InteractionTag::new("t", "Rust").tag_size(), None);
    assert_eq!(
        InteractionTag::new("t", "Rust").medium().tag_size(),
        Some(TagSize::Medium)
    );
    assert_eq!(TagGroup::new("g").tag_size(), None);
    assert_eq!(TagGroup::new("g").small().tag_size(), Some(TagSize::Small));

    assert_eq!(Table::new("t").table_size(), None);
    assert_eq!(Table::new("t").small().table_size(), Some(TableSize::Small));
    assert_eq!(
        Table::new("t").large().table_size(),
        Some(TableSize::Medium)
    );

    let grid_state = cx.update(|cx| cx.new(DataGridState::new));
    assert_eq!(DataGrid::new("g", &grid_state).grid_size(), None);
    assert_eq!(
        DataGrid::new("g", &grid_state).small().grid_size(),
        Some(DataGridSize::Small)
    );

    let picker_win = mount(cx, SMALL_WINDOW, |window, cx| {
        let state = window.use_keyed_state("tp-state", cx, TagPickerState::new);
        assert_eq!(TagPicker::new("tp", &state).tag_picker_size(), None);
        assert_eq!(
            TagPicker::new("tp", &state).large().tag_picker_size(),
            Some(TagPickerSize::Large)
        );
        let find_state = window.use_keyed_state("fb-state", cx, FindState::new);
        assert_eq!(FindBar::size(&FindBar::new("fb", &find_state)), None);
        assert_eq!(
            FindBar::size(&FindBar::new("fb", &find_state).small()),
            Some(FluentSize::Small)
        );
        let tabs_state = window.use_keyed_state("dt-state", cx, |_, cx| DocumentTabsState::new(cx));
        assert_eq!(
            DocumentTabs::size(&DocumentTabs::new("dt", &tabs_state)),
            None
        );
        assert_eq!(
            DocumentTabs::size(&DocumentTabs::new("dt", &tabs_state).small()),
            Some(FluentSize::Small)
        );
        vec![]
    });
    let _ = picker_win;

    assert_eq!(Menu::size(&Menu::new("m")), None);
    assert_eq!(Menu::size(&Menu::new("m").small()), Some(FluentSize::Small));
    assert_eq!(MenuList::size(&MenuList::new()), None);
    assert_eq!(
        MenuList::size(&MenuList::new().small()),
        Some(FluentSize::Small)
    );
    assert_eq!(ContextMenu::size(&ContextMenu::new("cm")), None);
    assert_eq!(
        ContextMenu::size(&ContextMenu::new("cm").small()),
        Some(FluentSize::Small)
    );
    assert_eq!(MenuBar::size(&MenuBar::new("mb")), None);
    assert_eq!(
        MenuBar::size(&MenuBar::new("mb").small()),
        Some(FluentSize::Small)
    );
    assert_eq!(StatusBar::size(&StatusBar::new("sb")), None);
    assert_eq!(
        StatusBar::size(&StatusBar::new("sb").small()),
        Some(FluentSize::Small)
    );
}

#[gpui_kit::test]
fn button_follows_global_control_size_and_respects_explicit_override(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Button::new("unset").label("Save").into_any_element(),
            Button::new("explicit-medium")
                .medium()
                .label("Save")
                .into_any_element(),
            Button::new("explicit-large")
                .large()
                .label("Save")
                .into_any_element(),
        ]
    });

    // Global never set: unset matches its own default (Medium, 32px).
    on(cx, window, |window, cx| {
        assert_eq!(control_size(cx), FluentSize::Medium);
        assert_eq!(
            bounds_of(window, "unset").size.height,
            FluentSize::Medium.control_height()
        );
        assert_eq!(
            bounds_of(window, "explicit-medium").size.height,
            FluentSize::Medium.control_height()
        );
        assert_eq!(
            bounds_of(window, "explicit-large").size.height,
            FluentSize::Large.control_height()
        );
    });

    // Switch global to Small: unset redraws at 24px without restart; explicit stays fixed.
    set_global_size(cx, window, FluentSize::Small);
    on(cx, window, |window, cx| {
        assert_eq!(control_size(cx), FluentSize::Small);
        assert_eq!(
            bounds_of(window, "unset").size.height,
            FluentSize::Small.control_height()
        );
        assert_eq!(
            bounds_of(window, "explicit-medium").size.height,
            FluentSize::Medium.control_height()
        );
        assert_eq!(
            bounds_of(window, "explicit-large").size.height,
            FluentSize::Large.control_height()
        );
    });

    // Switch global to Large: unset redraws at 40px; explicit stays fixed.
    set_global_size(cx, window, FluentSize::Large);
    on(cx, window, |window, cx| {
        assert_eq!(control_size(cx), FluentSize::Large);
        assert_eq!(
            bounds_of(window, "unset").size.height,
            FluentSize::Large.control_height()
        );
        assert_eq!(
            bounds_of(window, "explicit-medium").size.height,
            FluentSize::Medium.control_height()
        );
    });
}

#[gpui_kit::test]
fn input_follows_global_control_size_and_respects_explicit_override(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |window, cx| {
        let a = window.use_keyed_state("input-a", cx, InputState::new);
        let b = window.use_keyed_state("input-b", cx, InputState::new);
        vec![
            Input::new(&a).id("unset-input").into_any_element(),
            Input::new(&b)
                .id("explicit-input")
                .medium()
                .into_any_element(),
        ]
    });

    on(cx, window, |window, _| {
        assert_eq!(bounds_of(window, "unset-input").size.height, px(32.));
        assert_eq!(bounds_of(window, "explicit-input").size.height, px(32.));
    });

    set_global_size(cx, window, FluentSize::Small);
    on(cx, window, |window, _| {
        assert_eq!(bounds_of(window, "unset-input").size.height, px(24.));
        assert_eq!(bounds_of(window, "explicit-input").size.height, px(32.));
    });

    set_global_size(cx, window, FluentSize::Large);
    on(cx, window, |window, _| {
        assert_eq!(bounds_of(window, "unset-input").size.height, px(40.));
        assert_eq!(bounds_of(window, "explicit-input").size.height, px(32.));
    });
}

#[gpui_kit::test]
fn nav_tree_and_table_follow_global_control_size_and_map_tiers(cx: &mut TestAppContext) {
    let window = mount(cx, TALL_WINDOW, |window, cx| {
        let tree_unset = window.use_keyed_state("tree-unset", cx, |_, cx| {
            TreeState::new(cx).with_items(vec![TreeItem::new("item", "Reports")], cx)
        });
        let tree_explicit = window.use_keyed_state("tree-explicit", cx, |_, cx| {
            TreeState::new(cx).with_items(vec![TreeItem::new("item", "Reports")], cx)
        });
        vec![
            boxed(
                "nav-unset",
                Nav::new("nav-u")
                    .entry(NavItem::new("home", "Home"))
                    .w(px(220.)),
            ),
            boxed(
                "nav-small",
                Nav::new("nav-s")
                    .small()
                    .entry(NavItem::new("home", "Home"))
                    .w(px(220.)),
            ),
            boxed(
                "nav-medium",
                Nav::new("nav-m")
                    .medium()
                    .entry(NavItem::new("home", "Home"))
                    .w(px(220.)),
            ),
            boxed(
                "tree-unset-box",
                Tree::new("tree-u", &tree_unset)
                    .item(|_, _, _| TreeItemLayout::new())
                    .w(px(220.)),
            ),
            boxed(
                "tree-explicit-box",
                Tree::new("tree-e", &tree_explicit)
                    .medium()
                    .item(|_, _, _| TreeItemLayout::new())
                    .w(px(220.)),
            ),
            boxed(
                "table-unset-box",
                Table::new("table-u")
                    .column(TableColumn::new("name", "Name"))
                    .row(TableRow::new("r0").cell(TableCell::new(TableCellLayout::new("Alpha"))))
                    .w(px(240.)),
            ),
            boxed(
                "table-small-box",
                Table::new("table-s")
                    .small()
                    .column(TableColumn::new("name", "Name"))
                    .row(TableRow::new("r0").cell(TableCell::new(TableCellLayout::new("Alpha"))))
                    .w(px(240.)),
            ),
            boxed(
                "table-medium-box",
                Table::new("table-m")
                    .medium()
                    .column(TableColumn::new("name", "Name"))
                    .row(TableRow::new("r0").cell(TableCell::new(TableCellLayout::new("Alpha"))))
                    .w(px(240.)),
            ),
        ]
    });

    // Global unset: all three match Medium.
    let (nav_m, nav_s, tree_m, table_m, table_s) = on(cx, window, |window, _| {
        let nav_u = bounds_of(window, "nav-unset").size.height;
        let nav_s = bounds_of(window, "nav-small").size.height;
        let nav_m = bounds_of(window, "nav-medium").size.height;
        assert_eq!(nav_u, nav_m);
        assert!(nav_s < nav_m);

        let tree_u = bounds_of(window, "tree-unset-box").size.height;
        let tree_m = bounds_of(window, "tree-explicit-box").size.height;
        assert_eq!(tree_u, tree_m);

        let table_u = bounds_of(window, "table-unset-box").size.height;
        let table_s = bounds_of(window, "table-small-box").size.height;
        let table_m = bounds_of(window, "table-medium-box").size.height;
        assert_eq!(table_u, table_m);
        assert!(table_s < table_m);

        (nav_m, nav_s, tree_m, table_m, table_s)
    });

    // Global Small: all three shrink; explicit overrides ignore global.
    set_global_size(cx, window, FluentSize::Small);
    on(cx, window, |window, _| {
        assert_eq!(bounds_of(window, "nav-unset").size.height, nav_s);
        assert_eq!(bounds_of(window, "nav-medium").size.height, nav_m);

        let tree_u = bounds_of(window, "tree-unset-box").size.height;
        assert!(tree_u < tree_m);
        assert_eq!(bounds_of(window, "tree-explicit-box").size.height, tree_m);

        assert_eq!(bounds_of(window, "table-unset-box").size.height, table_s);
        assert_eq!(bounds_of(window, "table-medium-box").size.height, table_m);
    });

    // Global Large: Nav, Tree, and Table map Large -> Medium; explicit Small stays Small.
    set_global_size(cx, window, FluentSize::Large);
    on(cx, window, |window, _| {
        assert_eq!(bounds_of(window, "nav-unset").size.height, nav_m);
        assert_eq!(bounds_of(window, "nav-small").size.height, nav_s);
        assert_eq!(bounds_of(window, "tree-unset-box").size.height, tree_m);
        assert_eq!(bounds_of(window, "table-unset-box").size.height, table_m);
        assert_eq!(bounds_of(window, "table-small-box").size.height, table_s);
    });
}

#[gpui_kit::test]
fn composites_pass_global_size_to_children_and_explicit_parent_wins(cx: &mut TestAppContext) {
    let window = mount(cx, TALL_WINDOW, |window, cx| {
        let field_u = window.use_keyed_state("field-u", cx, InputState::new);
        let field_e = window.use_keyed_state("field-e", cx, InputState::new);
        let search_u = window.use_keyed_state("search-u", cx, InputState::new);
        let search_e = window.use_keyed_state("search-e", cx, InputState::new);
        let date_u = window.use_keyed_state("date-u", cx, DatePickerState::new);
        let date_e = window.use_keyed_state("date-e", cx, DatePickerState::new);
        vec![
            Field::new("field-unset", "Name")
                .control(Input::new(&field_u).id("field-unset-input"))
                .w(px(240.))
                .into_any_element(),
            Field::new("field-explicit", "Name")
                .large()
                .control(Input::new(&field_e).id("field-explicit-input"))
                .w(px(240.))
                .into_any_element(),
            SplitButton::new("split-unset")
                .label("Send")
                .into_any_element(),
            SplitButton::new("split-explicit")
                .medium()
                .label("Send")
                .into_any_element(),
            TagGroup::new("tags-unset")
                .tag(Tag::new("tag-in-unset", "Rust"))
                .into_any_element(),
            TagGroup::new("tags-explicit")
                .small()
                .tag(Tag::new("tag-in-explicit", "Rust"))
                .into_any_element(),
            SearchBox::new(&search_u)
                .id("search-unset")
                .into_any_element(),
            SearchBox::new(&search_e)
                .id("search-explicit")
                .medium()
                .into_any_element(),
            boxed("date-unset", DatePicker::new("dp-u", &date_u)),
            boxed("date-explicit", DatePicker::new("dp-e", &date_e).medium()),
            boxed("nav-toggle-unset", NavigationToggle::new()),
            boxed("nav-toggle-explicit", NavigationToggle::new().medium()),
        ]
    });

    // Global unset: unset composites match Medium; explicit overrides keep their tier.
    on(cx, window, |window, _| {
        assert_eq!(bounds_of(window, "field-unset-input").size.height, px(32.));
        assert_eq!(
            bounds_of(window, "field-explicit-input").size.height,
            px(40.)
        );
        assert_eq!(bounds_of(window, "split-unset").size.height, px(32.));
        assert_eq!(bounds_of(window, "split-explicit").size.height, px(32.));
        assert_eq!(bounds_of(window, "tag-in-unset").size.height, px(32.));
        assert_eq!(bounds_of(window, "tag-in-explicit").size.height, px(24.));
        assert_eq!(bounds_of(window, "search-unset").size.height, px(32.));
        assert_eq!(bounds_of(window, "search-explicit").size.height, px(32.));
        assert_eq!(bounds_of(window, "date-unset").size.height, px(32.));
        assert_eq!(bounds_of(window, "date-explicit").size.height, px(32.));
        assert_eq!(bounds_of(window, "nav-toggle-unset").size.height, px(32.));
        assert_eq!(
            bounds_of(window, "nav-toggle-explicit").size.height,
            px(32.)
        );
    });

    // Global Small: unset parents forward Small to children; explicit parents win.
    set_global_size(cx, window, FluentSize::Small);
    on(cx, window, |window, _| {
        assert_eq!(bounds_of(window, "field-unset-input").size.height, px(24.));
        assert_eq!(
            bounds_of(window, "field-explicit-input").size.height,
            px(40.)
        );
        assert_eq!(bounds_of(window, "split-unset").size.height, px(24.));
        assert_eq!(bounds_of(window, "split-explicit").size.height, px(32.));
        assert_eq!(bounds_of(window, "tag-in-unset").size.height, px(24.));
        assert_eq!(bounds_of(window, "tag-in-explicit").size.height, px(24.));
        assert_eq!(bounds_of(window, "search-unset").size.height, px(24.));
        assert_eq!(bounds_of(window, "search-explicit").size.height, px(32.));
        assert_eq!(bounds_of(window, "date-unset").size.height, px(24.));
        assert_eq!(bounds_of(window, "date-explicit").size.height, px(32.));
        assert_eq!(bounds_of(window, "nav-toggle-unset").size.height, px(24.));
        assert_eq!(
            bounds_of(window, "nav-toggle-explicit").size.height,
            px(32.)
        );
    });

    // Global Large: unset parents forward Large (TagGroup maps Large -> Medium).
    set_global_size(cx, window, FluentSize::Large);
    on(cx, window, |window, _| {
        assert_eq!(bounds_of(window, "field-unset-input").size.height, px(40.));
        assert_eq!(bounds_of(window, "split-unset").size.height, px(40.));
        assert_eq!(bounds_of(window, "split-explicit").size.height, px(32.));
        assert_eq!(bounds_of(window, "tag-in-unset").size.height, px(32.));
        assert_eq!(bounds_of(window, "tag-in-explicit").size.height, px(24.));
        assert_eq!(bounds_of(window, "search-unset").size.height, px(40.));
        assert_eq!(bounds_of(window, "date-unset").size.height, px(40.));
        assert_eq!(bounds_of(window, "nav-toggle-unset").size.height, px(40.));
        assert_eq!(
            bounds_of(window, "nav-toggle-explicit").size.height,
            px(32.)
        );
    });
}

#[gpui_kit::test]
fn drawer_density_follows_global_while_extent_stays_independent(cx: &mut TestAppContext) {
    let mount_case = |cx: &mut TestAppContext, explicit_density: Option<FluentSize>| {
        mount(cx, TALL_WINDOW, move |_, _| {
            let mut d = Drawer::new("details")
                .inline()
                .open(true)
                .title("Details")
                .closable(true)
                .child(
                    div()
                        .id("body-text")
                        .test_support()
                        .child(Text::new("Body")),
                )
                .action(Button::new("save").primary().label("Save"))
                .h(px(400.));
            if let Some(density) = explicit_density {
                d = d.with_density(density);
            }
            vec![d.into_any_element()]
        })
    };

    let unset_window = mount_case(cx, None);
    let explicit_window = mount_case(cx, Some(FluentSize::Medium));

    let expected_extent = DrawerSize::Small.extent().unwrap();

    // Global unset: extent is Small (320px), density is Medium (24px inset), close button 32x32.
    on(cx, unset_window, |window, cx| {
        let theme = cx.fluent();
        assert_eq!(
            bounds_of(window, drawer::part::SURFACE).size.width,
            expected_extent
        );
        let header = bounds_of(window, drawer::part::HEADER);
        let title = bounds_of(window, drawer::part::TITLE);
        assert_eq!(title.left(), header.left() + theme.spacing.horizontal.xxl);
        assert_eq!(
            bounds_of(window, drawer::part::CLOSE).size,
            size(px(32.), px(32.))
        );
    });

    // Switch global to Small: extent stays 320px, unset density tightens to 16px,
    // explicit density stays 24px. The close button follows the drawer's density.
    cx.update(|cx| change_control_size(FluentSize::Small, cx));
    on(cx, unset_window, |window, cx| {
        window.render_frame(cx);
        let theme = cx.fluent();
        assert_eq!(
            bounds_of(window, drawer::part::SURFACE).size.width,
            expected_extent
        );
        let header = bounds_of(window, drawer::part::HEADER);
        let title = bounds_of(window, drawer::part::TITLE);
        assert_eq!(title.left(), header.left() + theme.spacing.horizontal.l);
        assert_eq!(
            bounds_of(window, drawer::part::CLOSE).size,
            size(px(24.), px(24.))
        );
    });
    on(cx, explicit_window, |window, cx| {
        window.render_frame(cx);
        let theme = cx.fluent();
        assert_eq!(
            bounds_of(window, drawer::part::SURFACE).size.width,
            expected_extent
        );
        let header = bounds_of(window, drawer::part::HEADER);
        let title = bounds_of(window, drawer::part::TITLE);
        assert_eq!(title.left(), header.left() + theme.spacing.horizontal.xxl);
    });

    // Switch global to Large: extent STILL stays 320px (not Large = 940px!),
    // density maps Large -> Medium (24px inset), close button stays 32x32.
    cx.update(|cx| change_control_size(FluentSize::Large, cx));
    on(cx, unset_window, |window, cx| {
        window.render_frame(cx);
        let theme = cx.fluent();
        assert_eq!(
            bounds_of(window, drawer::part::SURFACE).size.width,
            expected_extent
        );
        let header = bounds_of(window, drawer::part::HEADER);
        let title = bounds_of(window, drawer::part::TITLE);
        assert_eq!(title.left(), header.left() + theme.spacing.horizontal.xxl);
        assert_eq!(
            bounds_of(window, drawer::part::CLOSE).size,
            size(px(32.), px(32.))
        );
    });
}

/// Every non-following `Sizable` component (except `Drawer`'s extent, covered
/// above) keeps its own default at both `Small` and `Large`.
#[gpui_kit::test]
fn non_following_sizable_controls_ignore_global_control_size(cx: &mut TestAppContext) {
    let window = mount(cx, TALL_WINDOW, |_, _| {
        vec![
            boxed("ind-avatar", Avatar::new("av").name("Kat Larsson")),
            boxed(
                "ind-avatargroup",
                AvatarGroup::new("ag")
                    .item(AvatarGroupItem::new().name("Kat Larsson"))
                    .item(AvatarGroupItem::new().name("Robin Wood")),
            ),
            boxed("ind-persona", Persona::new("pe").name("Kat Larsson")),
            boxed("ind-badge", Badge::new("bg").label("New")),
            boxed("ind-counterbadge", CounterBadge::new("cb").count(5)),
            boxed(
                "ind-presencebadge",
                PresenceBadge::new("pb", PresenceStatus::Available),
            ),
            boxed("ind-spinner", Spinner::new("sp")),
            boxed(
                "ind-progressbar",
                ProgressBar::new("pr").value(0.5).w(px(120.)),
            ),
            boxed("ind-rating", Rating::new("rt").with_value(3.)),
            boxed("ind-ratingdisplay", RatingDisplay::new("rd").with_value(4.)),
            boxed(
                "ind-swatchpicker",
                SwatchPicker::new("sw").swatch(Swatch::color("blue", gpui_kit::rgb(0x0078d4))),
            ),
            boxed("ind-icon", Icon::new(IconName::CalendarMonth)),
            boxed(
                "ind-card",
                Card::new("cd").header(CardHeader::new().header(Text::new("Title"))),
            ),
        ]
    });

    let popover_win = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Popover::new("pop")
                .default_open(true)
                .trigger(Button::new("trigger").medium().label("Open"))
                .child(Text::new("Details"))
                .into_any_element(),
        ]
    });

    let ids = [
        "ind-avatar",
        "ind-avatargroup",
        "ind-persona",
        "ind-badge",
        "ind-counterbadge",
        "ind-presencebadge",
        "ind-spinner",
        "ind-progressbar",
        "ind-rating",
        "ind-ratingdisplay",
        "ind-swatchpicker",
        "ind-icon",
        "ind-card",
    ];
    let baseline: Vec<Size<Pixels>> = on(cx, window, |window, _| {
        ids.iter().map(|id| bounds_of(window, *id).size).collect()
    });
    let popover_baseline = on(cx, popover_win, |w, _| {
        bounds_of(w, popover::part::SURFACE).size
    });

    for tier in [FluentSize::Small, FluentSize::Large] {
        cx.update(|cx| change_control_size(tier, cx));
        on(cx, window, |window, cx| {
            window.render_frame(cx);
            for (id, expected) in ids.iter().zip(&baseline) {
                assert_eq!(
                    bounds_of(window, *id).size,
                    *expected,
                    "{id} should ignore global control size {tier:?}"
                );
            }
        });
        on(cx, popover_win, |window, cx| {
            window.render_frame(cx);
            assert_eq!(
                bounds_of(window, popover::part::SURFACE).size,
                popover_baseline,
                "Popover should ignore global control size {tier:?}"
            );
        });
    }
}

type BuildControl = fn(&'static str, Option<FluentSize>, &mut Window, &mut App) -> AnyElement;

/// Compare the layout of each participating control at all three tiers.
/// - with the global never set, the unset control lays out identically to an
///   explicitly medium control (its own default);
/// - after `change_control_size(Small)`, it lays out identically to `.small()`;
/// - after `change_control_size(Large)`, it lays out identically to `.large()`.
#[gpui_kit::test]
fn table_driven_sizable_controls_follow_global_size(cx: &mut TestAppContext) {
    let cases: &[(&'static str, BuildControl)] = &[
        ("Accordion", |id, tier, _, _| {
            sized(
                Accordion::new(id)
                    .item(AccordionItem::new("a", "Section").child(Text::new("Body"))),
                tier,
            )
            .w(px(220.))
            .into_any_element()
        }),
        ("Breadcrumb", |id, tier, _, _| {
            sized(
                Breadcrumb::new(id).item(BreadcrumbItem::new("a", "Home").current(true)),
                tier,
            )
            .into_any_element()
        }),
        ("Button", |id, tier, _, _| {
            sized(Button::new(id).label("Save"), tier).into_any_element()
        }),
        ("Checkbox", |id, tier, _, _| {
            sized(Checkbox::new(id).label("Accept"), tier).into_any_element()
        }),
        ("Combobox", |id, tier, window, cx| {
            let state = window.use_keyed_state(id, cx, ComboboxState::new);
            sized(
                Combobox::new(id, &state).option(ListboxOption::new("a", "Alpha")),
                tier,
            )
            .into_any_element()
        }),
        ("CompoundButton", |id, tier, _, _| {
            sized(
                CompoundButton::new(id)
                    .label("Save")
                    .secondary_content("Store draft"),
                tier,
            )
            .into_any_element()
        }),
        ("DataGrid", |id, tier, window, cx| {
            let state = window.use_keyed_state(id, cx, |_, cx| DataGridState::new(cx));
            sized(
                DataGrid::new(id, &state)
                    .column(DataGridColumn::new("c", "Col"))
                    .row_count(1)
                    .cell(|_, _, _| Text::new("Cell")),
                tier,
            )
            .w(px(220.))
            .into_any_element()
        }),
        ("DatePicker", |id, tier, window, cx| {
            let state = window.use_keyed_state(id, cx, DatePickerState::new);
            sized(DatePicker::new(id, &state), tier).into_any_element()
        }),
        ("DocumentTabs", |id, tier, window, cx| {
            let state = window.use_keyed_state(id, cx, |_, cx| DocumentTabsState::new(cx));
            sized(
                DocumentTabs::new(id, &state)
                    .tab(DocumentTab::new("a", "Overview"))
                    .selected_value("a"),
                tier,
            )
            .w(px(220.))
            .into_any_element()
        }),
        ("Dropdown", |id, tier, window, cx| {
            let state = window.use_keyed_state(id, cx, DropdownState::new);
            sized(
                Dropdown::new(id, &state).option(ListboxOption::new("a", "Alpha")),
                tier,
            )
            .into_any_element()
        }),
        ("Field", |id, tier, window, cx| {
            let state = window.use_keyed_state(id, cx, InputState::new);
            sized(Field::new(id, "Name").control(Input::new(&state)), tier)
                .w(px(220.))
                .into_any_element()
        }),
        ("FindBar", |id, tier, window, cx| {
            let state = window.use_keyed_state(id, cx, FindState::new);
            sized(FindBar::new(id, &state), tier).into_any_element()
        }),
        ("FontPicker", |id, tier, window, cx| {
            let state = window.use_keyed_state(id, cx, FontPickerState::new);
            sized(FontPicker::new(id, &state), tier).into_any_element()
        }),
        ("Hamburger", |id, tier, _, _| {
            sized(Hamburger::new(id), tier).into_any_element()
        }),
        ("InfoLabel", |id, tier, _, _| {
            sized(InfoLabel::new(id, "Name").info("Help text"), tier).into_any_element()
        }),
        ("Input", |id, tier, window, cx| {
            let state = window.use_keyed_state(id, cx, InputState::new);
            sized(Input::new(&state).id(id), tier).into_any_element()
        }),
        ("InteractionTag", |id, tier, _, _| {
            sized(InteractionTag::new(id, "Rust"), tier).into_any_element()
        }),
        ("Label", |id, tier, _, _| {
            sized(Label::new("Name").with_id(id), tier).into_any_element()
        }),
        ("List", |id, tier, window, cx| {
            let state = window.use_keyed_state(id, cx, |_, cx| {
                ListState::new(cx).with_rows([ListRow::new("row", "Item")])
            });
            sized(List::new(id, &state), tier)
                .w(px(220.))
                .into_any_element()
        }),
        ("MenuBar", |id, tier, _, _| {
            sized(
                MenuBar::new(id).window_keys(false).menu(
                    MenuBarMenu::new("file", "File")
                        .list(MenuList::new().entry(MenuItem::new("open", "Open"))),
                ),
                tier,
            )
            .into_any_element()
        }),
        ("MenuList", |id, tier, _, _| {
            sized(
                MenuList::new()
                    .with_id(id)
                    .entry(MenuItem::new("cut", "Cut")),
                tier,
            )
            .into_any_element()
        }),
        ("Nav", |id, tier, _, _| {
            sized(Nav::new(id).entry(NavItem::new("home", "Home")), tier)
                .w(px(220.))
                .into_any_element()
        }),
        ("NavigationToggle", |_, tier, _, _| {
            sized(NavigationToggle::new(), tier).into_any_element()
        }),
        ("Radio", |id, tier, _, _| {
            sized(Radio::new(id).label("Option"), tier).into_any_element()
        }),
        ("RadioGroup", |id, tier, _, _| {
            sized(
                RadioGroup::new(id).radio(Radio::new("a").label("Option")),
                tier,
            )
            .into_any_element()
        }),
        ("SearchBox", |id, tier, window, cx| {
            let state = window.use_keyed_state(id, cx, InputState::new);
            sized(SearchBox::new(&state).id(id), tier).into_any_element()
        }),
        ("Select", |id, tier, window, cx| {
            let state = window.use_keyed_state(id, cx, DropdownState::new);
            sized(
                Select::new(id, &state).option(ListboxOption::new("a", "Alpha")),
                tier,
            )
            .into_any_element()
        }),
        ("SettingsCard", |id, tier, _, _| {
            sized(SettingsCard::new(id).title("Theme"), tier)
                .w(px(220.))
                .into_any_element()
        }),
        ("SettingsExpander", |id, tier, _, _| {
            sized(
                SettingsExpander::new(id)
                    .title("Preferences")
                    .item(SettingsCard::new("pref").title("Theme")),
                tier,
            )
            .w(px(220.))
            .into_any_element()
        }),
        ("Slider", |id, tier, window, cx| {
            let state = window.use_keyed_state(id, cx, |_, _| SliderState::new());
            sized(Slider::new(&state).w(px(160.)), tier).into_any_element()
        }),
        ("SpinButton", |id, tier, window, cx| {
            let state = window.use_keyed_state(id, cx, InputState::new);
            sized(SpinButton::new(&state).id(id), tier).into_any_element()
        }),
        ("SplitButton", |id, tier, _, _| {
            sized(SplitButton::new(id).label("Send"), tier).into_any_element()
        }),
        ("StatusBar", |id, tier, _, _| {
            sized(
                StatusBar::new(id)
                    .start(StatusItem::new("items", "24 items").on_click(|_, _, _| {})),
                tier,
            )
            .w(px(220.))
            .into_any_element()
        }),
        ("Switch", |id, tier, _, _| {
            sized(Switch::new(id).label("Auto-save"), tier).into_any_element()
        }),
        ("TabList", |id, tier, _, _| {
            sized(TabList::new(id).tab(Tab::new("a").label("Overview")), tier).into_any_element()
        }),
        ("Table", |id, tier, _, _| {
            sized(
                Table::new(id)
                    .column(TableColumn::new("c", "Col"))
                    .row(TableRow::new("r0").cell(TableCell::new(TableCellLayout::new("Alpha")))),
                tier,
            )
            .w(px(220.))
            .into_any_element()
        }),
        ("Tag", |id, tier, _, _| {
            sized(Tag::new(id, "Rust"), tier).into_any_element()
        }),
        ("TagGroup", |id, tier, _, _| {
            sized(TagGroup::new(id).tag(Tag::new("t", "Rust")), tier).into_any_element()
        }),
        ("TagPicker", |id, tier, window, cx| {
            let state = window.use_keyed_state(id, cx, TagPickerState::new);
            sized(
                TagPicker::new(id, &state).option(TagPickerOption::new("a", "Alpha")),
                tier,
            )
            .w(px(220.))
            .into_any_element()
        }),
        ("Textarea", |id, tier, window, cx| {
            let state = window.use_keyed_state(id, cx, TextareaState::new);
            sized(Textarea::new(&state).id(id), tier).into_any_element()
        }),
        ("Toolbar", |id, tier, _, _| {
            sized(
                Toolbar::new(id).child(ToolbarButton::new("tb").medium().label("Cut")),
                tier,
            )
            .into_any_element()
        }),
        ("ToolbarButton", |id, tier, _, _| {
            sized(ToolbarButton::new(id).label("Cut"), tier).into_any_element()
        }),
        ("Tree", |id, tier, window, cx| {
            let state = window.use_keyed_state(id, cx, |_, cx| {
                TreeState::new(cx).with_items(vec![TreeItem::new("item", "Reports")], cx)
            });
            sized(
                Tree::new(id, &state).item(|_, _, _| TreeItemLayout::new()),
                tier,
            )
            .w(px(220.))
            .into_any_element()
        }),
    ];
    assert_eq!(cases.len(), 43);

    let mut mounted = Vec::with_capacity(cases.len());
    for &(name, build) in cases {
        let window = mount(cx, TALL_WINDOW, move |window, cx| {
            vec![
                boxed("unset", build("unset-ctrl", None, window, cx)),
                boxed(
                    "small",
                    build("small-ctrl", Some(FluentSize::Small), window, cx),
                ),
                boxed(
                    "medium",
                    build("medium-ctrl", Some(FluentSize::Medium), window, cx),
                ),
                boxed(
                    "large",
                    build("large-ctrl", Some(FluentSize::Large), window, cx),
                ),
            ]
        });

        let (small_sz, medium_sz, large_sz) = on(cx, window, |window, _| {
            let unset = bounds_of(window, "unset").size;
            let small = bounds_of(window, "small").size;
            let medium = bounds_of(window, "medium").size;
            let large = bounds_of(window, "large").size;
            assert_eq!(unset, medium, "{name}: unset default should match medium");
            assert!(
                small != medium,
                "{name}: small ({small:?}) and medium ({medium:?}) should differ"
            );
            (small, medium, large)
        });
        mounted.push((name, window, small_sz, medium_sz, large_sz));
    }

    cx.update(|cx| change_control_size(FluentSize::Small, cx));
    for &(name, window, small_sz, medium_sz, _) in &mounted {
        // A small switch is one small control tall in a compact application.
        let small_sz = if name == "Switch" {
            size(small_sz.width, FluentSize::Small.control_height())
        } else {
            small_sz
        };
        on(cx, window, |window, cx| {
            window.render_frame(cx);
            assert_eq!(
                bounds_of(window, "unset").size,
                small_sz,
                "{name}: unset should follow global Small"
            );
            assert_eq!(
                bounds_of(window, "medium").size,
                medium_sz,
                "{name}: explicit Medium should ignore global Small"
            );
        });
    }

    cx.update(|cx| change_control_size(FluentSize::Large, cx));
    for &(name, window, small_sz, _, large_sz) in &mounted {
        on(cx, window, |window, cx| {
            window.render_frame(cx);
            assert_eq!(
                bounds_of(window, "unset").size,
                large_sz,
                "{name}: unset should follow global Large"
            );
            assert_eq!(
                bounds_of(window, "small").size,
                small_sz,
                "{name}: explicit Small should ignore global Large"
            );
        });
    }
}

/// Non-`Sizable` composites (Dialog, Carousel, Calendar) and
/// fixed-size internal controls (Table/DataGrid selection checkboxes,
/// Breadcrumb overflow trigger) stay pinned at their own design sizes when the
/// global control size changes. A Dialog's close button alone follows it.
#[gpui_kit::test]
fn non_sizable_composites_and_pinned_children_ignore_global_control_size(cx: &mut TestAppContext) {
    let dialog_win = mount(cx, TALL_WINDOW, |window, cx| {
        let handle = window
            .use_keyed_state("dialog-handle", cx, |_, _| DialogHandle::new(true))
            .read(cx)
            .clone();
        vec![
            Dialog::new("dlg", &handle)
                .title("Confirm")
                .closable(true)
                .child(Text::new("Body"))
                .into_any_element(),
        ]
    });

    let nonmodal_dialog_win = mount(cx, TALL_WINDOW, |window, cx| {
        let handle = window
            .use_keyed_state("nonmodal-dialog-handle", cx, |_, _| DialogHandle::new(true))
            .read(cx)
            .clone();
        vec![
            Dialog::new("nonmodal-dlg", &handle)
                .non_modal()
                .accessibility_label("Inspector")
                .child(Text::new("Body"))
                .into_any_element(),
        ]
    });

    let carousel_win = mount(cx, TALL_WINDOW, |_, _| {
        vec![
            Carousel::new("car")
                .card(CarouselCard::new().child(Text::new("Slide 1")))
                .card(CarouselCard::new().child(Text::new("Slide 2")))
                .autoplay(false)
                .w(px(360.))
                .into_any_element(),
        ]
    });

    let calendar_win = mount(cx, TALL_WINDOW, |_, _| {
        let day = calendar::date(2026, 6, 15);
        vec![boxed(
            "cal-box",
            Calendar::new("cal").value(Some(day)).today(day),
        )]
    });

    let pinned_children_win = mount(cx, TALL_WINDOW, |window, cx| {
        let grid_state = window.use_keyed_state("dg-state", cx, |_, cx| DataGridState::new(cx));
        vec![
            Table::new("sel-table")
                .selection_cell(TableSelectionType::Checkbox)
                .column(TableColumn::new("c", "Col"))
                .row(TableRow::new("r0").cell(TableCell::new(TableCellLayout::new("Alpha"))))
                .w(px(260.))
                .into_any_element(),
            DataGrid::new("sel-grid", &grid_state)
                .with_selection_mode(DataGridSelectionMode::Multiselect)
                .column(DataGridColumn::new("c", "Col"))
                .row_count(1)
                .cell(|_, _, _| Text::new("Cell"))
                .w(px(260.))
                .into_any_element(),
            Breadcrumb::new("bc-overflow")
                .max_displayed_items(3)
                .items((0..6).map(|i| BreadcrumbItem::new(format!("i{i}"), format!("Item {i}"))))
                .into_any_element(),
        ]
    });

    let dialog_sz = on(cx, dialog_win, |w, _| {
        (
            bounds_of(w, dialog::part::SURFACE).size,
            bounds_of(w, dialog::part::TITLE).size.height,
        )
    });
    let nonmodal_dialog_sz = on(cx, nonmodal_dialog_win, |w, _| {
        (
            bounds_of(w, dialog::part::SURFACE).size,
            bounds_of(w, dialog::part::CLOSE).size,
        )
    });
    assert_eq!(
        nonmodal_dialog_sz.1.height,
        FluentSize::Medium.control_height()
    );
    let carousel_sz = on(cx, carousel_win, |w, _| {
        (
            bounds_of(w, carousel::part::PREV).size,
            bounds_of(w, carousel::part::NEXT).size,
            bounds_of(w, carousel::part::AUTOPLAY).size,
        )
    });
    let calendar_sz = on(cx, calendar_win, |w, _| bounds_of(w, "cal-box").size);
    let (
        table_select_all_sz,
        table_select_row_sz,
        grid_select_all_sz,
        grid_select_row_sz,
        bc_overflow_sz,
    ) = on(cx, pinned_children_win, |w, _| {
        (
            bounds_of(w, table::part::SELECT_ALL).size,
            bounds_of(w, table::part::SELECT).size,
            bounds_of(w, datagrid::part::SELECT_ALL).size,
            bounds_of(w, datagrid::part::SELECT).size,
            bounds_of(w, breadcrumb::part::OVERFLOW).size,
        )
    });

    for tier in [FluentSize::Small, FluentSize::Large] {
        cx.update(|cx| change_control_size(tier, cx));
        // The close button and the title are small in a compact application,
        // as is the room around them, and Fluent's in any other. A dialog is
        // as tall as its rows, and the row of the title is no shorter than
        // the close button.
        let compact = tier == FluentSize::Small;
        let close = if compact {
            FluentSize::Small.control_height()
        } else {
            FluentSize::Medium.control_height()
        };
        let less_room = cx.update(|cx| {
            let vertical = cx.fluent().spacing.vertical;
            if compact {
                (vertical.xxl - vertical.l) * 2.
            } else {
                px(0.)
            }
        });
        on(cx, dialog_win, |w, cx| {
            w.render_frame(cx);
            let theme = cx.fluent();
            let line = if compact {
                theme.typography.subtitle_2.line_height
            } else {
                theme.typography.subtitle_1.line_height
            };
            let row = line.max(close);
            assert_eq!(
                bounds_of(w, dialog::part::SURFACE).size,
                size(
                    dialog_sz.0.width,
                    dialog_sz.0.height - dialog_sz.1 + row - less_room
                ),
                "Dialog surface should fit its rows at global {tier:?}"
            );
            assert_eq!(
                bounds_of(w, dialog::part::TITLE).size.height,
                row,
                "Dialog title row at global {tier:?}"
            );
            assert_eq!(
                bounds_of(w, dialog::part::CLOSE).size,
                size(close, close),
                "Dialog close button at global {tier:?}"
            );
        });
        on(cx, nonmodal_dialog_win, |w, cx| {
            w.render_frame(cx);
            assert_eq!(
                bounds_of(w, dialog::part::SURFACE).size,
                size(
                    nonmodal_dialog_sz.0.width,
                    nonmodal_dialog_sz.0.height - nonmodal_dialog_sz.1.height + close - less_room
                ),
                "Titleless non-modal Dialog surface should fit its rows at global {tier:?}"
            );
            assert_eq!(
                bounds_of(w, dialog::part::CLOSE).size,
                size(close, close),
                "Titleless non-modal Dialog close button at global {tier:?}"
            );
        });
        on(cx, carousel_win, |w, cx| {
            w.render_frame(cx);
            assert_eq!(
                bounds_of(w, carousel::part::PREV).size,
                carousel_sz.0,
                "Carousel prev button should stay medium at global {tier:?}"
            );
            assert_eq!(
                bounds_of(w, carousel::part::NEXT).size,
                carousel_sz.1,
                "Carousel next button should stay medium at global {tier:?}"
            );
            assert_eq!(
                bounds_of(w, carousel::part::AUTOPLAY).size,
                carousel_sz.2,
                "Carousel autoplay button should stay medium at global {tier:?}"
            );
        });
        on(cx, calendar_win, |w, cx| {
            w.render_frame(cx);
            assert_eq!(
                bounds_of(w, "cal-box").size,
                calendar_sz,
                "Calendar should ignore global {tier:?}"
            );
        });
        on(cx, pinned_children_win, |w, cx| {
            w.render_frame(cx);
            assert_eq!(
                bounds_of(w, table::part::SELECT_ALL).size,
                table_select_all_sz,
                "Table select-all checkbox should stay medium at global {tier:?}"
            );
            assert_eq!(
                bounds_of(w, table::part::SELECT).size,
                table_select_row_sz,
                "Table row checkbox should stay medium at global {tier:?}"
            );
            assert_eq!(
                bounds_of(w, datagrid::part::SELECT_ALL).size,
                grid_select_all_sz,
                "DataGrid select-all checkbox should stay medium at global {tier:?}"
            );
            assert_eq!(
                bounds_of(w, datagrid::part::SELECT).size,
                grid_select_row_sz,
                "DataGrid row checkbox should stay medium at global {tier:?}"
            );
            assert_eq!(
                bounds_of(w, breadcrumb::part::OVERFLOW).size,
                bc_overflow_sz,
                "Breadcrumb overflow button should stay medium at global {tier:?}"
            );
        });
    }
}

/// Desktop chrome composites (`FindBar`, `MenuBar`, `Menu`, `ContextMenu`,
/// `DocumentTabs`, `StatusBar`, `CommandPalette`) follow `control_size` at `Small`, map `Large`
/// to `Medium`, propagate their resolved size to their child controls/menus,
/// and respect explicit overrides.
#[gpui_kit::test]
fn desktop_chrome_composites_propagate_global_control_size(cx: &mut TestAppContext) {
    let palette = |cx: &mut TestAppContext, tier| {
        mount(cx, TALL_WINDOW, move |window, cx| {
            let state = window.use_keyed_state("palette-state", cx, |window, cx| {
                let mut s = CommandPaletteState::new(window, cx);
                s.open(window, cx);
                s
            });
            vec![sized(CommandPalette::new("palette", &state), tier).into_any_element()]
        })
    };

    let palette_win = palette(cx, None);
    let medium_palette = palette(cx, Some(FluentSize::Medium));
    let find_win = mount(cx, TALL_WINDOW, |window, cx| {
        let state = window.use_keyed_state("find-state", cx, |window, cx| {
            let mut s = FindState::new(window, cx);
            s.set_replace_open(true, cx);
            s
        });
        vec![
            FindBar::new("find", &state)
                .replaceable(true)
                .into_any_element(),
        ]
    });

    let menubar_win = mount(cx, TALL_WINDOW, |_, _| {
        vec![
            MenuBar::new("mb")
                .collapsed(true)
                .window_keys(false)
                .menu(
                    MenuBarMenu::new("file", "File")
                        .list(MenuList::new().entry(MenuItem::new("open", "Open"))),
                )
                .into_any_element(),
        ]
    });

    let menu_win = mount(cx, TALL_WINDOW, |_, _| {
        vec![
            Menu::new("m")
                .open(true)
                .trigger(Button::new("m-trig").label("Open"))
                .list(MenuList::new().entry(MenuItem::new("m-cut", "Cut")))
                .into_any_element(),
        ]
    });

    for (tier, expected_h) in [
        (FluentSize::Small, px(24.)),
        (FluentSize::Large, px(32.)),
        (FluentSize::Medium, px(32.)),
    ] {
        cx.update(|cx| change_control_size(tier, cx));
        for (win, expected) in [(palette_win, expected_h), (medium_palette, px(32.))] {
            on(cx, win, |w, cx| {
                w.render_frame(cx);
                assert_eq!(
                    bounds_of(w, commandpalette::part::QUERY).size.height,
                    expected
                );
                assert_eq!(
                    bounds_of(w, commandpalette::part::EMPTY).size.height,
                    expected + cx.fluent().spacing.vertical.l
                );
            });
        }
        on(cx, find_win, |w, cx| {
            w.render_frame(cx);
            assert_eq!(
                bounds_of(w, findbar::part::FIND_FIELD).size.height,
                expected_h,
                "FindBar find input should resolve to {expected_h:?} at global {tier:?}"
            );
            assert_eq!(
                bounds_of(w, findbar::part::REPLACE_FIELD).size.height,
                expected_h,
                "FindBar replace input should resolve to {expected_h:?} at global {tier:?}"
            );
        });
        on(cx, menubar_win, |w, cx| {
            w.render_frame(cx);
            assert_eq!(
                bounds_of(w, menubar::part::COLLAPSED).size.height,
                expected_h,
                "MenuBar collapsed trigger should resolve to {expected_h:?} at global {tier:?}"
            );
        });
        on(cx, menu_win, |w, cx| {
            w.render_frame(cx);
            assert_eq!(
                bounds_of(w, "m-cut").size.height,
                expected_h,
                "Open Menu item should resolve to {expected_h:?} at global {tier:?}"
            );
        });
    }
}

#[gpui_kit::test]
fn time_and_suggestion_fields_follow_control_density(cx: &mut TestAppContext) {
    use fluent_components::{AutoSuggestBox, AutoSuggestBoxState, TimePicker, TimePickerState};
    let window = mount(cx, SMALL_WINDOW, |window, cx| {
        let time = window.use_keyed_state("time-state", cx, TimePickerState::new);
        let query = window.use_keyed_state("query-state", cx, AutoSuggestBoxState::new);
        vec![
            TimePicker::new("time", &time).into_any_element(),
            AutoSuggestBox::new("query", &query).into_any_element(),
        ]
    });
    for tier in [FluentSize::Small, FluentSize::Medium, FluentSize::Large] {
        set_global_size(cx, window, tier);
        on(cx, window, |window, _| {
            for id in ["time", "query"] {
                assert_eq!(
                    bounds_of(window, id).size.height,
                    tier.control_height(),
                    "{id}"
                );
            }
        });
    }
}

// A drawer's title steps down with its close button: at Small density in an
// application whose own size is small, and nowhere else.
#[gpui_kit::test]
fn a_compact_drawer_has_a_smaller_title(cx: &mut TestAppContext) {
    for app in [FluentSize::Medium, FluentSize::Small] {
        for density in [None, Some(FluentSize::Small), Some(FluentSize::Medium)] {
            let window = mount(cx, TALL_WINDOW, move |_, _| {
                let drawer = Drawer::new("details")
                    .open(true)
                    .title("Details")
                    .closable(true)
                    .h(px(400.));
                vec![
                    match density {
                        Some(density) => drawer.with_density(density),
                        None => drawer,
                    }
                    .into_any_element(),
                ]
            });
            cx.update(|cx| change_control_size(app, cx));
            on(cx, window, |window, cx| {
                window.render_frame(cx);
                let compact = app == FluentSize::Small && density != Some(FluentSize::Medium);
                let typography = cx.fluent().typography;
                let line = if compact {
                    typography.subtitle_2.line_height
                } else {
                    typography.subtitle_1.line_height
                };
                let title = bounds_of(window, drawer::part::HEADING);
                let close = bounds_of(window, drawer::part::CLOSE);
                let case = format!("{density:?} in an application at {app:?}");
                assert_eq!(title.size.height, line, "{case}");
                assert_eq!(title.center().y, close.center().y, "{case}");
            });
        }
    }
}
