//! Unit and rendering tests for [`fluent_components::Icon`], including the
//! [`Icon::from_path`] and [`Icon::from_svg`] custom SVG escape hatches and
//! controls that accept `impl Into<Icon>`. What colour they are painted in is
//! `fluent-snapshot`'s `icon_svg` test.

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{SMALL_WINDOW, bounds_of, mount, on};
use fluent_components::dock::{self, DockArea, DockLayout, DockPanel, Panel, PanelEvent};
use fluent_components::{
    Button, CommandPalette, CommandPaletteState, DocumentTab, DocumentTabs, DocumentTabsState,
    Icon, IconName, PaletteGroup, PaletteItem, Sizable as _, StatusBar, StatusItem, TagPicker,
    TagPickerOption, TagPickerState, documenttabs, statusbar,
};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement,
    ParentElement as _, Render, SharedString, Styled as _, TestAppContext, Window, div, px,
};

const CUSTOM_PATH: &str = "app-icons/custom.svg";
const CUSTOM_SELECTED_PATH: &str = "app-icons/custom-selected.svg";
const DOT: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20"><circle cx="10" cy="10" r="8"/></svg>"#;
const SQUARE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20"><path d="M2 2h16v16H2z"/></svg>"#;

#[test]
fn from_svg_has_no_asset_path_and_compares_by_document() {
    let icon = Icon::from_svg(DOT).large().with_edge(px(28.));
    assert_eq!(icon.path(), "");
    let debug = format!("{icon:?}");
    assert!(debug.contains("Svg("), "{debug}");

    let option = |icon| TagPickerOption::new("custom", "Custom").icon(icon);
    assert_eq!(option(Icon::from_svg(DOT)), option(Icon::from_svg(DOT)));
    assert_ne!(option(Icon::from_svg(DOT)), option(Icon::from_svg(SQUARE)));
    assert_ne!(
        option(Icon::from_svg(DOT)),
        option(Icon::from_path(CUSTOM_PATH))
    );
}

#[test]
fn from_path_preserves_asset_path_and_builders() {
    let icon = Icon::from_path(CUSTOM_PATH);
    assert_eq!(icon.path(), CUSTOM_PATH);

    let owned = Icon::from_path(String::from(CUSTOM_PATH))
        .large()
        .with_edge(px(28.));
    assert_eq!(owned.clone().path(), CUSTOM_PATH);

    let bundled: Icon = IconName::Save.into();
    assert_eq!(bundled.path(), IconName::Save.path());
}

#[test]
fn tag_picker_option_accepts_custom_path_and_preserves_equality() {
    let custom_a = TagPickerOption::new("custom", "Custom").icon(Icon::from_path(CUSTOM_PATH));
    let custom_b = TagPickerOption::new("custom", "Custom").icon(Icon::from_path(CUSTOM_PATH));
    let other =
        TagPickerOption::new("custom", "Custom").icon(Icon::from_path(CUSTOM_SELECTED_PATH));
    let bundled = TagPickerOption::new("bundled", "Bundled").icon(IconName::Person);

    assert_eq!(custom_a, custom_b);
    assert_ne!(custom_a, other);
    assert_ne!(custom_a, bundled);
}

#[gpui_kit::test]
fn custom_path_renders_directly_and_in_button_and_status_bar(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Icon::from_path(CUSTOM_PATH).into_any_element(),
            Button::new("custom-btn")
                .icon(Icon::from_path(CUSTOM_PATH))
                .label("Custom")
                .into_any_element(),
            Button::new("bundled-btn")
                .icon(IconName::Save)
                .label("Save")
                .into_any_element(),
            StatusBar::new("status")
                .start(StatusItem::new("info", "Ready").icon(Icon::from_path(CUSTOM_PATH)))
                .start(
                    StatusItem::new("action", "Sync")
                        .icon(Icon::from_path(CUSTOM_PATH))
                        .on_click(|_, _, _| {}),
                )
                .end(StatusItem::new("bundled", "OK").icon(IconName::CheckmarkCircle))
                .w(px(500.))
                .into_any_element(),
        ]
    });

    on(cx, window, |window, _| {
        assert!(bounds_of(window, "custom-btn").size.width > px(0.));
        assert!(
            window
                .within("custom-btn")
                .find("glyph")
                .bounds()
                .size
                .width
                > px(0.)
        );
        assert!(bounds_of(window, "bundled-btn").size.width > px(0.));
        assert!(
            window
                .within("info")
                .find(statusbar::part::ICON)
                .bounds()
                .size
                .width
                > px(0.)
        );
        assert!(window.within("action").find("glyph").bounds().size.width > px(0.));
    });
}

#[gpui_kit::test]
fn custom_path_renders_in_document_tabs_command_palette_and_tag_picker(cx: &mut TestAppContext) {
    let tabs_state: Rc<RefCell<Option<Entity<DocumentTabsState>>>> = Rc::default();
    let palette_state: Rc<RefCell<Option<Entity<CommandPaletteState>>>> = Rc::default();
    let picker_state: Rc<RefCell<Option<Entity<TagPickerState>>>> = Rc::default();

    let window = mount(cx, SMALL_WINDOW, {
        let tabs_state = tabs_state.clone();
        let palette_state = palette_state.clone();
        let picker_state = picker_state.clone();
        move |window, cx| {
            let tabs = tabs_state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(DocumentTabsState::new))
                .clone();
            let palette = palette_state
                .borrow_mut()
                .get_or_insert_with(|| {
                    let state = cx.new(|cx| CommandPaletteState::new(window, cx));
                    state.update(cx, |s, cx| {
                        s.set_results(
                            [PaletteGroup::ungrouped()
                                .item(
                                    PaletteItem::new("custom", "Custom command")
                                        .icon(Icon::from_path(CUSTOM_PATH)),
                                )
                                .item(
                                    PaletteItem::new("bundled", "Bundled command")
                                        .icon(IconName::Document),
                                )],
                            cx,
                        );
                        s.open(window, cx);
                    });
                    state
                })
                .clone();
            let picker = picker_state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| TagPickerState::new(window, cx)))
                .clone();

            vec![
                DocumentTabs::new("doc-tabs", &tabs)
                    .tab(
                        DocumentTab::new("custom", "Custom")
                            .icon(Icon::from_path(CUSTOM_PATH))
                            .selected_icon(Icon::from_path(CUSTOM_SELECTED_PATH)),
                    )
                    .tab(
                        DocumentTab::new("bundled", "Bundled")
                            .icon(IconName::Pin)
                            .selected_icon(IconName::PinFilled),
                    )
                    .selected_value("custom")
                    .all_tabs_menu(true)
                    .into_any_element(),
                TagPicker::new("picker", &picker)
                    .option(
                        TagPickerOption::new("custom", "Custom").icon(Icon::from_path(CUSTOM_PATH)),
                    )
                    .option(TagPickerOption::new("bundled", "Bundled").icon(IconName::Person))
                    .into_any_element(),
                CommandPalette::new("palette", &palette).into_any_element(),
            ]
        }
    });

    on(cx, window, |window, _| {
        assert!(
            bounds_of(window, documenttabs::part::tab("custom"))
                .size
                .width
                > px(0.)
        );
        assert!(
            bounds_of(window, documenttabs::part::tab("bundled"))
                .size
                .width
                > px(0.)
        );
        assert!(bounds_of(window, "palette").size.width > px(0.));
        assert!(bounds_of(window, "picker").size.width > px(0.));
    });
}

struct CustomIconPanel {
    focus: FocusHandle,
}

impl Panel for CustomIconPanel {
    fn panel_name(&self) -> &'static str {
        "custom-panel"
    }
}

impl DockPanel for CustomIconPanel {
    fn title(&self, _: &App) -> SharedString {
        "Custom Panel".into()
    }

    fn icon(&self, _: &App) -> Option<Icon> {
        Some(Icon::from_path(CUSTOM_PATH))
    }

    fn selected_icon(&self, _: &App) -> Option<Icon> {
        Some(Icon::from_path(CUSTOM_SELECTED_PATH))
    }
}

impl EventEmitter<PanelEvent> for CustomIconPanel {}

impl Focusable for CustomIconPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for CustomIconPanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child("Body")
    }
}

#[gpui_kit::test]
fn dock_panel_accepts_custom_path_icon(cx: &mut TestAppContext) {
    let area_slot: Rc<RefCell<Option<Entity<DockArea>>>> = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let area_slot = area_slot.clone();
        move |window, cx| {
            let area = area_slot
                .borrow_mut()
                .get_or_insert_with(|| {
                    let area = cx.new(|cx| dock::dock_area("custom-dock", Some(1), window, cx));
                    area.update(cx, |area, cx| {
                        let panel = dock::panel(cx.new(|cx| CustomIconPanel {
                            focus: cx.focus_handle(),
                        }));
                        area.set_center(DockLayout::tabs().panel_view(panel, cx), window, cx);
                    });
                    area
                })
                .clone();
            vec![div().size(px(400.)).child(area).into_any_element()]
        }
    });

    on(cx, window, |window, _| {
        assert!(bounds_of(window, dock::part::AREA).size.width > px(0.));
    });
}
