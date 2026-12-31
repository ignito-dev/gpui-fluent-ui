//! Build the home page sticker sheet in navigation order.
//!
//! Prefer existing reference cases in [`FORMS`]. For overlays and controls
//! that exceed the card bounds, build a compact example or a working trigger.

use std::rc::Rc;

use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::base::input::TextareaState;
use gpui_fluent_ui::base::{TestSupportExt as _, h_flex, v_flex};
use gpui_fluent_ui::component::chart::{
    Sparkline, StackedBarChart, StackedBarSegment, series_color, series_fill,
};
use gpui_fluent_ui::component::dock::{self, DockArea, DockLayout, DockPanel, Panel, PanelEvent};
use gpui_fluent_ui::component::editor::{Editor, EditorState};
use gpui_fluent_ui::component::layout::{Space, row, stack};
use gpui_fluent_ui::component::virtual_list::ScrollbarMode;
use gpui_fluent_ui::component::{
    AlphaSlider, Button, Card, CardHeader, CardPreview, ColorPickerState, ColorSlider,
    CommandPalette, CommandPaletteState, ContextMenu, Date, DatePicker, DatePickerState,
    DocumentTab, DocumentTabs, DocumentTabsAppearance, DocumentTabsState, EmptyState, Field,
    FieldValidationState, FindBar, FindEvent, FindOption, FindState, FontPicker, FontPickerState,
    HsvColor, Image, ImageFit, ImageShape, Input, InputState, Menu, MenuBar, MenuBarMenu, MenuItem,
    MenuList, MessageBar, MessageBarIntent, Nav, NavItem, Overflow, OverflowItem, PaletteGroup,
    PaletteItem, Popover, SearchBox, SettingsCard, Sizable as _, SpinButton, Splitter, StatusBar,
    StatusItem, Switch, Table, TableCell, TableCellLayout, TableColumn, TableRow, TagPicker,
    TagPickerOption, TagPickerState, TeachingPopover, Text, TextRole, Textarea, Tooltip,
    VirtualList, VirtualListScrollHandle,
};
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Axis, Context, Div, ElementId, Entity, EventEmitter,
    FocusHandle, Focusable, InteractiveElement as _, IntoElement, ParentElement as _, Pixels,
    Render, Role, SharedString, Size, StatefulInteractiveElement as _, Styled as _, Subscription,
    Window, div, size,
};

use showcase_assets::Scene;

use self::Arrangement::{Row, Stack};
use self::Form::{Built, Cases};
use super::{Group, Page};
use crate::{examples, layout};

/// How a card arranges what it shows.
#[derive(Clone, Copy)]
enum Arrangement {
    Row,
    Stack,
}

/// What a component's card shows.
enum Form {
    /// Reference cases of the page, by name.
    Cases(Arrangement, &'static [&'static str]),
    /// A composition built for the card.
    Built(fn(&mut Window, &mut App) -> AnyElement),
}

/// The components whose default form is taller than a card: their cards,
/// and the rest of their row, are the taller height.
const TALL: &[&str] = &["calendar"];

/// A field as wide as its card: an example's own, which is as wide as an
/// example's fields are and no wider than the card.
fn input(window: &mut Window, cx: &mut App) -> AnyElement {
    examples::input::lead(window, cx).into_any_element()
}

fn dropdown(window: &mut Window, cx: &mut App) -> AnyElement {
    examples::dropdown::lead(window, cx).into_any_element()
}

fn combobox(window: &mut Window, cx: &mut App) -> AnyElement {
    examples::combobox::lead(window, cx).into_any_element()
}

fn select(window: &mut Window, cx: &mut App) -> AnyElement {
    examples::select::lead(window, cx).into_any_element()
}

fn date_picker(window: &mut Window, cx: &mut App) -> AnyElement {
    let state = window.use_keyed_state("sticker/date-state", cx, DatePickerState::new);
    let date = window.use_keyed_state("sticker/date", cx, |_, _| None::<Date>);
    let chosen = date.clone();
    DatePicker::new("sticker/date-picker", &state)
        .accessibility_label("Due date")
        .placeholder("Choose a date")
        .value(*date.read(cx))
        .on_change(move |date: &Option<Date>, _, cx| {
            let date = *date;
            chosen.update(cx, |chosen, cx| {
                *chosen = date;
                cx.notify();
            })
        })
        .w_full()
        .into_any_element()
}

/// A required field whose text has not passed: the label, the control and
/// the message under it are the Field's.
fn field(window: &mut Window, cx: &mut App) -> AnyElement {
    let state = window.use_keyed_state("sticker/field-state", cx, |window, cx| {
        InputState::new(window, cx).default_value("ana@")
    });
    Field::new("sticker/field", "Email")
        .required(true)
        .control(Input::new(&state))
        .with_validation(FieldValidationState::Error, "Enter a whole address.")
        .w_full()
        .into_any_element()
}

/// A colour's hue and opacity rails, as wide as the card: the picker's
/// area is Fluent's 300px square, taller than a card.
fn colorpicker(window: &mut Window, cx: &mut App) -> AnyElement {
    let color = window.use_keyed_state("sticker/colorpicker-state", cx, |_, _| {
        ColorPickerState::new(HsvColor::new(204., 0.8, 0.85, 1.))
    });
    stack(Space::S)
        .w_full()
        .child(
            ColorSlider::new("sticker/colorpicker-hue", &color)
                .accessibility_label("Hue")
                .w_full()
                .min_w_0(),
        )
        .child(
            AlphaSlider::new("sticker/colorpicker-alpha", &color)
                .accessibility_label("Alpha")
                .w_full()
                .min_w_0(),
        )
        .into_any_element()
}

fn spin_button(window: &mut Window, cx: &mut App) -> AnyElement {
    let state = window.use_keyed_state("sticker/spin-state", cx, |window, cx| {
        InputState::new(window, cx).default_value("5")
    });
    SpinButton::new(&state)
        .min(0.)
        .max(99.)
        .accessibility_label("Copies")
        .w_full()
        .into_any_element()
}

/// People to choose among, two of them chosen: the picker keeps who is.
fn tag_picker(window: &mut Window, cx: &mut App) -> AnyElement {
    const PEOPLE: [(&str, &str); 4] = [
        ("ana", "Ana Ruiz"),
        ("ben", "Ben Okafor"),
        ("chen", "Chen Wei"),
        ("dana", "Dana Levi"),
    ];
    let state = window.use_keyed_state("sticker/tags-state", cx, TagPickerState::new);
    let chosen = window.use_keyed_state("sticker/tags", cx, |_, _| {
        vec![SharedString::from("ana"), SharedString::from("chen")]
    });
    let keep = chosen.clone();
    TagPicker::new("tagpicker/sticker", &state)
        .options(
            PEOPLE
                .into_iter()
                .map(|(value, name)| TagPickerOption::new(value, name)),
        )
        .selected_values(chosen.read(cx).clone())
        .accessibility_label("People")
        .tags_label("Chosen people")
        .on_change(move |values: &[SharedString], _, cx| {
            let values = values.to_vec();
            keep.update(cx, |keep, cx| {
                *keep = values;
                cx.notify();
            })
        })
        .with_min_width(layout::FIELD_LEAST_WIDTH)
        .w_full()
        .into_any_element()
}

/// Two files under two columns, at the default size: the reference
/// fixture is 640px wide, wider than a card, so the card has short rows of
/// its own. A name is cut short rather than wrapped.
fn table(_: &mut Window, _: &mut App) -> AnyElement {
    let rows = [
        ("launch", "Launch plan", IconName::Folder, "Yesterday"),
        ("budget", "Budget", IconName::Document, "2h ago"),
    ];
    Table::new("sticker/table")
        .accessibility_label("Files")
        .columns([
            TableColumn::new("sticker/table/file", "File"),
            TableColumn::new("sticker/table/updated", "Updated")
                .with_width(layout::STICKER_COLUMN_WIDTH),
        ])
        .rows(rows.map(|(key, file, icon, updated)| {
            TableRow::new(SharedString::from(format!("sticker/table/{key}"))).cells([
                TableCell::new(TableCellLayout::new(file).icon(icon).truncate(true)),
                TableCell::new(TableCellLayout::new(updated).truncate(true)),
            ])
        }))
        .w_full()
        .into_any_element()
}

/// A photograph that fills its card's width, cropped to a band.
fn image(_: &mut Window, _: &mut App) -> AnyElement {
    Image::new("sticker/image", Scene::PaintersTable)
        .with_fit(ImageFit::Cover)
        .with_shape(ImageShape::Rounded)
        .accessibility_label("A palette, brushes and a watercolour on a wooden table")
        .w_full()
        .h(layout::PREVIEW_HEIGHT / 2.)
        .into_any_element()
}

fn textarea(window: &mut Window, cx: &mut App) -> AnyElement {
    let state = window.use_keyed_state("sticker/textarea-state", cx, |window, cx| {
        TextareaState::new(window, cx).placeholder("Add a note")
    });
    Textarea::new(&state)
        .accessibility_label("Note")
        .w_full()
        .into_any_element()
}

fn search_box(window: &mut Window, cx: &mut App) -> AnyElement {
    let state = window.use_keyed_state("sticker/search-state", cx, |window, cx| {
        InputState::new(window, cx).placeholder("Search")
    });
    SearchBox::new(&state)
        .accessibility_label("Search")
        .clear_label("Clear search")
        .w_full()
        .into_any_element()
}

fn tab_list(window: &mut Window, cx: &mut App) -> AnyElement {
    examples::tablist::lead(window, cx).into_any_element()
}

fn message_bar(_: &mut Window, _: &mut App) -> AnyElement {
    MessageBar::new("sticker/message", "Everyone on the project can see it.")
        .with_intent(MessageBarIntent::Success)
        .title("Saved")
        .w_full()
        .into_any_element()
}

/// Five commands in a card too narrow for five: the ones that do not fit
/// are in the menu at the end.
fn overflow(_: &mut Window, _: &mut App) -> AnyElement {
    const ACTIONS: [&str; 5] = ["New", "Open", "Save", "Print", "Share"];
    let mut bar = Overflow::new("sticker/overflow")
        .item_gap(Space::S.pixels())
        .role(Role::Group)
        .accessibility_label("File actions")
        .w_full();
    for action in ACTIONS {
        let id = SharedString::from(format!("sticker/overflow/{action}"));
        bar = bar.item(OverflowItem::new(id.clone(), Button::new(id).label(action)));
    }
    bar.menu(move |hidden| {
        let items = ACTIONS
            .into_iter()
            .filter(|action| {
                let id = SharedString::from(format!("sticker/overflow/{action}"));
                hidden.contains(&ElementId::from(id))
            })
            .map(|action| MenuItem::new(format!("sticker/overflow/menu/{action}"), action));
        Menu::new("sticker/overflow/more")
            .trigger(
                Button::new("sticker/overflow/more-trigger")
                    .icon(IconName::MoreHorizontal)
                    .accessibility_label(format!("{} more actions", hidden.len())),
            )
            .entries(items)
            .into_any_element()
    })
    .into_any_element()
}

/// A navigation of three places, which keeps the one chosen.
fn nav(window: &mut Window, cx: &mut App) -> AnyElement {
    let place = window.use_keyed_state("sticker/place", cx, |_, _| SharedString::from("home"));
    let chosen = place.clone();
    Nav::new("sticker/nav")
        .small()
        .accessibility_label("Places")
        .selected_value(place.read(cx).clone())
        .on_select(move |value: &SharedString, _, cx| {
            let value = value.clone();
            chosen.update(cx, |chosen, cx| {
                *chosen = value;
                cx.notify();
            })
        })
        .entries([
            NavItem::new("home", "Home").icon(IconName::Home),
            NavItem::new("tasks", "Tasks").icon(IconName::TaskListLtr),
            NavItem::new("people", "People").icon(IconName::People),
        ])
        .w_full()
        .into_any_element()
}

// People and a picture: the pages' own examples, with the photographs the
// examples show.

fn avatar(_: &mut Window, _: &mut App) -> AnyElement {
    examples::avatar::lead().into_any_element()
}

fn avatargroup(_: &mut Window, cx: &mut App) -> AnyElement {
    examples::avatargroup::lead(cx).into_any_element()
}

fn persona(_: &mut Window, _: &mut App) -> AnyElement {
    examples::persona::lead().into_any_element()
}

fn card(_: &mut Window, _: &mut App) -> AnyElement {
    Card::new("sticker/card")
        .horizontal()
        .w_full()
        .preview(
            CardPreview::new().child(
                div()
                    .flex_none()
                    .size(layout::PREVIEW_HEIGHT / 2.)
                    .child(examples::pictures::scene(Scene::Glasshouse)),
            ),
        )
        .header(
            CardHeader::new()
                .header(Text::new("Glasshouse.jpg").with_role(TextRole::Body1Strong))
                .description(Text::new("Garden group")),
        )
        .into_any_element()
}

// The overlays: each card holds the button that opens the real thing.

fn dialog(window: &mut Window, cx: &mut App) -> AnyElement {
    examples::dialog::lead(window, cx).into_any_element()
}

fn drawer(window: &mut Window, cx: &mut App) -> AnyElement {
    examples::drawer::lead(window, cx).into_any_element()
}

fn menu(window: &mut Window, cx: &mut App) -> AnyElement {
    examples::menu::lead(window, cx).into_any_element()
}

fn toast(_: &mut Window, _: &mut App) -> AnyElement {
    examples::toast::lead().into_any_element()
}

fn popover(_: &mut Window, _: &mut App) -> AnyElement {
    Popover::new("sticker/popover")
        .trigger(Button::new("sticker/popover-trigger").label("Who can see this"))
        .child(Text::new("Shared with Ana, Ben and Chen."))
        .into_any_element()
}

fn teaching_popover(window: &mut Window, cx: &mut App) -> AnyElement {
    let open = window.use_keyed_state("sticker/teachingpopover-open", cx, |_, _| false);
    let on_open_change = open.clone();
    let dismiss_secondary = open.clone();
    let dismiss_primary = open.clone();
    TeachingPopover::new("sticker/teachingpopover")
        .open(*open.read(cx))
        .on_open_change(move |shown: &bool, _, cx| {
            let shown = *shown;
            on_open_change.update(cx, |open, cx| {
                *open = shown;
                cx.notify();
            });
        })
        .trigger(Button::new("sticker/teachingpopover-trigger").label("What's new"))
        .header("Tips")
        .title("Move tasks")
        .child("Drag a task to another day to move it.")
        .secondary_action("Got it", move |_, _, cx| {
            dismiss_secondary.update(cx, |open, cx| {
                *open = false;
                cx.notify();
            });
        })
        .primary_action("Learn more", move |_, _, cx| {
            dismiss_primary.update(cx, |open, cx| {
                *open = false;
                cx.notify();
            });
        })
        .into_any_element()
}

fn tooltip(_: &mut Window, _: &mut App) -> AnyElement {
    Tooltip::new("sticker/tooltip", "Saves the report to the project")
        .trigger(Button::new("sticker/tooltip-trigger").label("Point at me"))
        .into_any_element()
}

// Desktop application tier: compact, live everyday desktop specimens.

fn font_picker(window: &mut Window, cx: &mut App) -> AnyElement {
    let state = window.use_keyed_state("sticker/fontpicker-state", cx, FontPickerState::new);
    let family = window.use_keyed_state("sticker/fontpicker-family", cx, |_, _| {
        SharedString::new_static("Inter")
    });
    let chosen = family.clone();
    FontPicker::new("fontpicker/sticker", &state)
        .families(examples::fontpicker::FAMILIES)
        .selected_value(family.read(cx).clone())
        .accessibility_label("Document font")
        .with_min_width(Pixels::ZERO)
        .on_change(move |value: &SharedString, _, cx| {
            let value = value.clone();
            chosen.update(cx, |chosen, cx| {
                *chosen = value;
                cx.notify();
            });
        })
        .w_full()
        .into_any_element()
}

/// A FindBar popover host that closes cleanly when the bar's close button or
/// Escape fires `FindEvent::Close`.
struct StickerFindBar {
    find: Entity<FindState>,
    open: bool,
    _events: Subscription,
}

impl StickerFindBar {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let find = cx.new(|cx| {
            let mut state = FindState::new(window, cx);
            state
                .find_input()
                .update(cx, |input, cx| input.set_value("flight", window, cx));
            state.set_matches(Some(1), 17, cx);
            state
        });
        let _events = cx.subscribe(&find, |this: &mut Self, _, event: &FindEvent, cx| {
            if matches!(event, FindEvent::Close) {
                this.open = false;
                cx.notify();
            }
        });
        Self {
            find,
            open: false,
            _events,
        }
    }
}

impl Render for StickerFindBar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Popover::new("sticker/findbar-popover")
            .open(self.open)
            .on_open_change(cx.listener(|this, shown: &bool, _, cx| {
                this.open = *shown;
                cx.notify();
            }))
            .trigger(
                Button::new("sticker/findbar-trigger")
                    .icon(IconName::Search)
                    .label("Find in document"),
            )
            .child(
                FindBar::new("sticker/findbar", &self.find)
                    .options([FindOption::MatchCase, FindOption::WholeWord])
                    .replaceable(false),
            )
    }
}

fn find_bar(window: &mut Window, cx: &mut App) -> AnyElement {
    window
        .use_keyed_state("sticker/findbar-host", cx, StickerFindBar::new)
        .into_any_element()
}

fn status_bar(_: &mut Window, _: &mut App) -> AnyElement {
    StatusBar::new("sticker/statusbar")
        .start(StatusItem::new("sticker/status/items", "24 items"))
        .end(StatusItem::new("sticker/status/sync", "Synced").icon(IconName::CheckmarkCircle))
        .separators(true)
        .w_full()
        .into_any_element()
}

fn splitter(_: &mut Window, cx: &mut App) -> AnyElement {
    let theme = cx.fluent();
    let pane = |label: &'static str, bg| {
        div()
            .size_full()
            .bg(bg)
            .p(Space::S)
            .child(Text::new(label).with_role(TextRole::Caption1))
    };
    div()
        .w_full()
        .h(layout::STICKER_HEIGHT)
        .rounded(theme.radius.medium)
        .border(theme.stroke.thin)
        .border_color(theme.colors.neutral_stroke_2)
        .overflow_hidden()
        .child(
            Splitter::new("sticker/splitter")
                .axis(Axis::Horizontal)
                .start(pane("Folders", theme.colors.neutral_background_2))
                .end(pane("Messages", theme.colors.neutral_background_1))
                .start_size(layout::STICKER_SPLITTER_START)
                .min_size(layout::desktop::SPLITTER_MIN_PANE)
                .accessibility_label("Resize mail panes"),
        )
        .into_any_element()
}

fn empty_state(_: &mut Window, _: &mut App) -> AnyElement {
    EmptyState::new("sticker/emptystate", "No tasks yet")
        .icon(IconName::TaskListLtr)
        .with_heading_level(3)
        // A sticker is not a page: its own height, and no page padding.
        .h(layout::STICKER_HEIGHT)
        .p_0()
        .into_any_element()
}

fn settings_card(window: &mut Window, cx: &mut App) -> AnyElement {
    let enabled = window.use_keyed_state("sticker/settingscard-on", cx, |_, _| true);
    let keep = enabled.clone();
    SettingsCard::new("sticker/settingscard")
        .icon(IconName::Window)
        .title("Auto-save")
        .description("Keep changes")
        .control(
            Switch::new("sticker/settingscard-switch")
                .checked(*enabled.read(cx))
                .accessibility_label("Auto-save")
                .on_change(move |checked: &bool, _, cx| {
                    let checked = *checked;
                    keep.update(cx, |on, cx| {
                        *on = checked;
                        cx.notify();
                    });
                }),
        )
        .w_full()
        .into_any_element()
}

fn menu_bar(_: &mut Window, _: &mut App) -> AnyElement {
    MenuBar::new("sticker/menubar")
        .window_keys(false)
        .menu(
            MenuBarMenu::new("sticker/menubar/file", "File")
                .item(MenuItem::new("sticker/menubar/new", "New"))
                .item(MenuItem::new("sticker/menubar/open", "Open\u{2026}"))
                .item(MenuItem::new("sticker/menubar/save", "Save")),
        )
        .menu(
            MenuBarMenu::new("sticker/menubar/edit", "Edit")
                .item(MenuItem::new("sticker/menubar/copy", "Copy"))
                .item(MenuItem::new("sticker/menubar/paste", "Paste")),
        )
        .menu(
            MenuBarMenu::new("sticker/menubar/view", "View")
                .item(MenuItem::new("sticker/menubar/zoom-in", "Zoom in"))
                .item(MenuItem::new("sticker/menubar/zoom-out", "Zoom out")),
        )
        .into_any_element()
}

fn context_menu(_: &mut Window, _: &mut App) -> AnyElement {
    let commands = MenuList::new()
        .entry(MenuItem::new("sticker/context/open", "Open").icon(IconName::Open))
        .entry(MenuItem::new("sticker/context/rename", "Rename").icon(IconName::Edit))
        .divider()
        .entry(MenuItem::new("sticker/context/delete", "Delete").icon(IconName::Delete));
    stack(Space::Xs)
        .items_start()
        .w_full()
        .child(
            ContextMenu::new("sticker/contextmenu")
                .target(
                    Button::new("sticker/contextmenu-target")
                        .icon(IconName::Document)
                        .label("Q3 budget.xlsx"),
                )
                .list(commands),
        )
        .child(
            Text::new("Right-click or Shift+F10")
                .with_role(TextRole::Caption1)
                .secondary(),
        )
        .into_any_element()
}

fn command_palette(window: &mut Window, cx: &mut App) -> AnyElement {
    let state = window.use_keyed_state("sticker/commandpalette-state", cx, |window, cx| {
        let mut state = CommandPaletteState::new(window, cx);
        state.set_results(
            vec![
                PaletteGroup::new("Workspace")
                    .item(PaletteItem::new("theme", "Switch theme").icon(IconName::DarkTheme))
                    .item(PaletteItem::new("export", "Export project").icon(IconName::Share))
                    .item(PaletteItem::new("save", "Save project").icon(IconName::Save)),
            ],
            cx,
        );
        state
    });
    let open = state.clone();
    div()
        .child(
            Button::new("sticker/commandpalette-open")
                .label("Open palette")
                .on_click(move |_, window, cx| {
                    open.update(cx, |state, cx| {
                        state.set_query("", window, cx);
                        state.open(window, cx);
                    });
                }),
        )
        .child(
            CommandPalette::new("sticker/commandpalette", &state)
                .empty_message("No matching commands"),
        )
        .into_any_element()
}

fn document_tabs(window: &mut Window, cx: &mut App) -> AnyElement {
    let tabs_state = window
        .use_keyed_state("sticker/documenttabs-state", cx, |_, cx| {
            cx.new(DocumentTabsState::new)
        })
        .read(cx)
        .clone();
    let active = window.use_keyed_state("sticker/documenttabs-active", cx, |_, _| {
        SharedString::new_static("plan")
    });
    let current = active.read(cx).clone();
    DocumentTabs::new("sticker/documenttabs", &tabs_state)
        .with_appearance(DocumentTabsAppearance::Connected)
        .tabs([
            DocumentTab::new("plan", "Plan")
                .icon(IconName::DataBarVertical)
                .modified(true),
            DocumentTab::new("notes", "Notes").icon(IconName::Document),
        ])
        .selected_value(current)
        .on_select(move |value: &SharedString, _, cx| {
            let value = value.clone();
            active.update(cx, |active, cx| {
                *active = value;
                cx.notify();
            });
        })
        .w_full()
        .into_any_element()
}

// Upstream restyled tier: charts, code editor, dock, virtual list.

fn charts(_: &mut Window, cx: &mut App) -> AnyElement {
    stack(Space::M)
        .w_full()
        .child(
            div().w_full().h(layout::upstream::SPARKLINE_HEIGHT).child(
                Sparkline::new(
                    "sticker/charts/sparkline",
                    [42., 51., 64., 58., 73., 81., 69., 78., 92.],
                )
                .color(series_color(0, cx))
                .area(true)
                .accessibility_label("Monthly tasks rising from 42 to 92"),
            ),
        )
        .child(
            StackedBarChart::new("sticker/charts/stacked")
                .title("Open tasks")
                .summary("98 open")
                .accessibility_label("Open tasks across three teams")
                .segments([
                    StackedBarSegment::new("Design", 24., series_fill(0, cx)),
                    StackedBarSegment::new("Web", 41., series_fill(1, cx)),
                    StackedBarSegment::new("Mobile", 33., series_fill(2, cx)),
                ]),
        )
        .into_any_element()
}

fn editor(window: &mut Window, cx: &mut App) -> AnyElement {
    const SAMPLE: &str = "let total = 42;\nlet next = total + 1;\nassert_eq!(next, 43);";
    let state = window.use_keyed_state("sticker/editor-state", cx, |window, cx| {
        EditorState::new(window, cx)
            .folding(false)
            .soft_wrap(true)
            .default_value(SAMPLE)
    });
    div()
        .w_full()
        .h(layout::STICKER_HEIGHT)
        .child(
            Editor::new(&state)
                .id("sticker/editor")
                .accessibility_label("Code editor preview"),
        )
        .into_any_element()
}

struct StickerDockPane {
    title: &'static str,
    body: &'static str,
    focus: FocusHandle,
}

impl Panel for StickerDockPane {
    fn panel_name(&self) -> &'static str {
        self.title
    }

    fn closable(&self, _: &App) -> bool {
        false
    }
}

impl DockPanel for StickerDockPane {
    fn title(&self, _: &App) -> SharedString {
        self.title.into()
    }
}

impl EventEmitter<PanelEvent> for StickerDockPane {}

impl Focusable for StickerDockPane {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for StickerDockPane {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .track_focus(&self.focus)
            .size_full()
            .p(Space::S)
            .child(
                Text::new(self.body)
                    .with_role(TextRole::Caption1)
                    .secondary(),
            )
    }
}

struct StickerDock {
    area: Entity<DockArea>,
}

impl StickerDock {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let area = cx.new(|cx| dock::dock_area("sticker-dock", Some(1), window, cx));
        area.update(cx, |area, cx| {
            let pane = |title: &'static str, body: &'static str, cx: &mut Context<DockArea>| {
                dock::panel(cx.new(|cx| StickerDockPane {
                    title,
                    body,
                    focus: cx.focus_handle(),
                }))
            };
            area.set_center(
                DockLayout::tabs()
                    .panel_view(pane("Plan", "Household budget \u{00b7} Q3", cx), cx)
                    .panel_view(pane("Info", "48 photos from the coast.", cx), cx),
                window,
                cx,
            );
        });
        Self { area }
    }
}

impl Render for StickerDock {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.fluent();
        div()
            .w_full()
            .h(layout::STICKER_HEIGHT)
            .overflow_hidden()
            .rounded(theme.radius.medium)
            .border(theme.stroke.thin)
            .border_color(theme.colors.neutral_stroke_1)
            .child(self.area.clone())
    }
}

fn dock(window: &mut Window, cx: &mut App) -> AnyElement {
    window
        .use_keyed_state("sticker/dock-view", cx, StickerDock::new)
        .into_any_element()
}

struct StickerVirtualList {
    sizes: Rc<Vec<Size<Pixels>>>,
    scroll: VirtualListScrollHandle,
}

impl StickerVirtualList {
    fn new() -> Self {
        Self {
            sizes: Rc::new(vec![
                size(Pixels::ZERO, layout::upstream::LIST_ROW_HEIGHT);
                1_000
            ]),
            scroll: VirtualListScrollHandle::new(),
        }
    }
}

impl Render for StickerVirtualList {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.fluent();
        let list = VirtualList::vertical(
            "sticker/virtual-list",
            cx.entity(),
            self.sizes.clone(),
            &self.scroll,
            |_, range, _, cx| {
                let theme = cx.fluent();
                range
                    .map(|ix| {
                        h_flex()
                            .id(ElementId::NamedInteger(
                                "sticker/virtual-list/row".into(),
                                ix as u64,
                            ))
                            .test_support()
                            .role(Role::ListItem)
                            .aria_label(format!("Row {}", ix + 1))
                            .aria_position_in_set(ix)
                            .size_full()
                            .items_center()
                            .gap(Space::S)
                            .px(Space::S)
                            .border_b(theme.stroke.thin)
                            .border_color(theme.colors.neutral_stroke_3)
                            .child(
                                Text::new(format!("{}", ix + 1))
                                    .presentational(true)
                                    .with_role(TextRole::Caption1)
                                    .tertiary(),
                            )
                            .child(
                                Text::new(format!("Row {}", ix + 1))
                                    .presentational(true)
                                    .with_role(TextRole::Body1),
                            )
                            .into_any_element()
                    })
                    .collect::<Vec<_>>()
            },
        )
        .scrollbar_mode(ScrollbarMode::Always)
        .accessibility_label("One thousand rows");
        div()
            .w_full()
            .h(layout::STICKER_HEIGHT)
            .overflow_hidden()
            .rounded(theme.radius.medium)
            .border(theme.stroke.thin)
            .border_color(theme.colors.neutral_stroke_1)
            .bg(theme.colors.neutral_background_1)
            .child(list)
    }
}

fn virtual_list(window: &mut Window, cx: &mut App) -> AnyElement {
    window
        .use_keyed_state("sticker/virtual-list-view", cx, |_, _| {
            StickerVirtualList::new()
        })
        .into_any_element()
}

/// The form each component's card takes, by the page's slug.
const FORMS: &[(&str, Form)] = &[
    (
        "button",
        Cases(
            Row,
            &[
                "button/primary/medium/rest",
                "button/secondary/medium/rest",
                "button/outline/medium/rest",
                "button/subtle/medium/rest",
            ],
        ),
    ),
    (
        "link",
        Cases(
            Stack,
            &["link/default/standalone/rest", "link/default/inline/rest"],
        ),
    ),
    (
        "menubutton",
        Cases(
            Row,
            &[
                "menubutton/primary/medium/rest",
                "menubutton/secondary/medium/rest",
            ],
        ),
    ),
    (
        "splitbutton",
        Cases(
            Row,
            &[
                "splitbutton/primary/medium/rest",
                "splitbutton/secondary/medium/rest",
            ],
        ),
    ),
    (
        "compoundbutton",
        Cases(Stack, &["compoundbutton/secondary/medium/rest"]),
    ),
    (
        "toolbar",
        Cases(Row, &["toolbar/horizontal/medium/primary/button/rest"]),
    ),
    ("overflow", Built(overflow)),
    (
        "accordion",
        Cases(
            Stack,
            &[
                "accordion/medium/start/block/expanded/rest",
                "accordion/medium/start/block/collapsed/rest",
            ],
        ),
    ),
    ("avatar", Built(avatar)),
    ("avatargroup", Built(avatargroup)),
    (
        "counterbadge",
        Cases(
            Row,
            &[
                "counterbadge/filled/brand/circular",
                "counterbadge/filled/danger/circular",
                "counterbadge/filled/important/circular",
                "counterbadge/filled/informative/circular",
            ],
        ),
    ),
    (
        "presencebadge",
        Cases(
            Row,
            &[
                "presencebadge/status/available/medium",
                "presencebadge/status/busy/medium",
                "presencebadge/status/away/medium",
                "presencebadge/status/offline/medium",
            ],
        ),
    ),
    ("image", Built(image)),
    ("infolabel", Cases(Row, &["infolabel/medium/required/rest"])),
    (
        "badge",
        Cases(
            Row,
            &[
                "badge/filled/brand/medium/circular",
                "badge/ghost/brand/medium/circular",
                "badge/outline/brand/medium/circular",
                "badge/tint/brand/medium/circular",
            ],
        ),
    ),
    ("card", Built(card)),
    ("carousel", Cases(Row, &["carousel/nav/neutral"])),
    (
        "datagrid",
        Cases(Row, &["datagrid/small/none/none/none/rest"]),
    ),
    (
        "divider",
        Cases(
            Stack,
            &[
                "divider/horizontal/default/plain",
                "divider/horizontal/default/text-center",
            ],
        ),
    ),
    ("list", Cases(Stack, &["list/items/single/selected/rest"])),
    ("table", Built(table)),
    ("persona", Built(persona)),
    (
        "tag",
        Cases(
            Row,
            &[
                "tag/filled/medium/rounded/label/rest",
                "tag/filled/medium/rounded/dismissible/rest",
                "tag/outline/medium/rounded/label/rest",
            ],
        ),
    ),
    (
        "text",
        Cases(
            Stack,
            &[
                "text/preset/body-1",
                "text/preset/body-1-strong",
                "text/preset/caption-1",
            ],
        ),
    ),
    (
        "tree",
        Cases(
            Stack,
            &["tree/nested/medium/subtle/none/expanded/branch/rest"],
        ),
    ),
    ("messagebar", Built(message_bar)),
    (
        "progressbar",
        Cases(
            Stack,
            &[
                "progressbar/medium/rounded/brand/determinate-40",
                "progressbar/medium/rounded/brand/indeterminate",
            ],
        ),
    ),
    (
        "skeleton",
        Cases(
            Row,
            &[
                "skeleton/opaque/wave/circle/32",
                "skeleton/opaque/wave/rectangle/32",
            ],
        ),
    ),
    (
        "spinner",
        Cases(
            Row,
            &[
                "spinner/primary/tiny/no-label",
                "spinner/primary/small/no-label",
                "spinner/primary/medium/no-label",
            ],
        ),
    ),
    ("toast", Built(toast)),
    ("calendar", Cases(Row, &["calendar/view/day-only/rest"])),
    (
        "checkbox",
        Cases(
            Stack,
            &[
                "checkbox/unchecked/medium/label-after/rest",
                "checkbox/checked/medium/label-after/rest",
                "checkbox/mixed/medium/label-after/rest",
            ],
        ),
    ),
    ("colorpicker", Built(colorpicker)),
    ("combobox", Built(combobox)),
    ("datepicker", Built(date_picker)),
    ("dropdown", Built(dropdown)),
    ("field", Built(field)),
    ("input", Built(input)),
    (
        "label",
        Cases(
            Row,
            &[
                "label/medium/regular/plain/rest",
                "label/medium/semibold/required/rest",
            ],
        ),
    ),
    ("radio", Cases(Row, &["radio/group/vertical/rest"])),
    (
        "rating",
        Cases(Row, &["rating/input/neutral/medium/2.5/rest"]),
    ),
    ("searchbox", Built(search_box)),
    ("select", Built(select)),
    (
        "slider",
        Cases(Row, &["slider/medium/horizontal/value-50/rest"]),
    ),
    ("spinbutton", Built(spin_button)),
    (
        "switch",
        Cases(
            Stack,
            &[
                "switch/unchecked/medium/label-after/rest",
                "switch/checked/medium/label-after/rest",
            ],
        ),
    ),
    ("swatchpicker", Cases(Row, &["swatchpicker/default"])),
    ("tagpicker", Built(tag_picker)),
    ("textarea", Built(textarea)),
    (
        "breadcrumb",
        Cases(Row, &["breadcrumb/medium/tab/current/rest"]),
    ),
    ("nav", Built(nav)),
    ("tablist", Built(tab_list)),
    ("dialog", Built(dialog)),
    ("drawer", Built(drawer)),
    ("menu", Built(menu)),
    ("popover", Built(popover)),
    ("teachingpopover", Built(teaching_popover)),
    ("tooltip", Built(tooltip)),
    // Upstream restyled tier
    ("charts", Built(charts)),
    ("dock", Built(dock)),
    ("editor", Built(editor)),
    ("virtual-list", Built(virtual_list)),
    // Desktop application tier
    (
        "autosuggestbox",
        Built(|window, cx| examples::autosuggestbox::lead(window, cx).into_any_element()),
    ),
    ("commandpalette", Built(command_palette)),
    ("contextmenu", Built(context_menu)),
    ("documenttabs", Built(document_tabs)),
    ("findbar", Built(find_bar)),
    ("fontpicker", Built(font_picker)),
    (
        "keycap",
        Cases(
            Stack,
            &["keycap/running/modifiers/rest", "keycap/running/chord/rest"],
        ),
    ),
    ("menubar", Built(menu_bar)),
    ("settingscard", Built(settings_card)),
    ("splitter", Built(splitter)),
    ("emptystate", Built(empty_state)),
    ("statusbar", Built(status_bar)),
    ("timepicker", Cases(Stack, &["timepicker/12-hour/rest"])),
];

fn sticker_groups() -> impl Iterator<Item = Group> {
    Group::ALL
        .into_iter()
        .filter(|group| *group != Group::Foundations)
}

/// One component's card: its page, and what it shows.
pub struct Sticker {
    page: &'static Page,
    arrangement: Arrangement,
    /// Retain specimen views across renders to preserve interactive state.
    views: Vec<AnyView>,
    built: Option<fn(&mut Window, &mut App) -> AnyElement>,
}

impl Sticker {
    fn new(page: &'static Page, form: &Form, window: &mut Window, cx: &mut App) -> Self {
        match form {
            Form::Cases(arrangement, names) => Self {
                page,
                arrangement: *arrangement,
                views: names
                    .iter()
                    .filter_map(|name| {
                        let (_, case) = super::find_case(name)?;
                        (page.specimen)(&case, window, cx)
                    })
                    .collect(),
                built: None,
            },
            Form::Built(build) => Self {
                page,
                arrangement: Row,
                views: Vec::new(),
                built: Some(*build),
            },
        }
    }

    /// The page the card is for.
    pub fn page(&self) -> &'static Page {
        self.page
    }

    /// What the card shows, under its title: as tall on every card, so
    /// the sheet's rows are equal and on the grid.
    pub fn stage(&self, window: &mut Window, cx: &mut App) -> Div {
        let stage = match self.arrangement {
            Row => row(Space::S).flex_wrap(),
            Stack => stack(Space::S).items_start(),
        };
        let height = if TALL.contains(&self.page.slug) {
            layout::STICKER_TALL_HEIGHT
        } else {
            layout::STICKER_HEIGHT
        };
        let built = self.built.map(|build| {
            // Scope each sticker's keyed state under its own element-id prefix
            // so examples shared with component pages never collide.
            window.with_id(
                ElementId::Name(format!("sticker-state/{}", self.page.slug).into()),
                |window| build(window, cx),
            )
        });
        div().w_full().min_h(height).child(
            stage
                .w_full()
                .children(self.views.iter().cloned())
                .children(built),
        )
    }
}

/// Every component's card, by group.
pub fn sheet(window: &mut Window, cx: &mut App) -> Vec<(Group, Vec<Sticker>)> {
    sticker_groups()
        .map(|group| {
            let stickers = super::pages_of(group)
                .into_iter()
                .filter_map(|page| {
                    let (_, form) = FORMS.iter().find(|(slug, _)| *slug == page.slug)?;
                    Some(Sticker::new(page, form, window, cx))
                })
                .collect();
            (group, stickers)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{FORMS, Form, sticker_groups};
    use crate::pages::{find_case, pages_of};

    #[test]
    fn every_component_has_a_card_and_every_case_named_is_one_of_its_pages() {
        for group in sticker_groups() {
            for page in pages_of(group) {
                let form = FORMS.iter().find(|(slug, _)| *slug == page.slug);
                let Some((_, form)) = form else {
                    panic!("`{}` has no card on the sticker sheet", page.slug);
                };
                if let Form::Cases(_, names) = form {
                    assert!(!names.is_empty(), "{}", page.slug);
                    for name in *names {
                        let (owner, case) =
                            find_case(name).unwrap_or_else(|| panic!("`{name}` is not a case"));
                        assert!(
                            std::ptr::eq(owner, page),
                            "`{name}` is not on `{}`",
                            page.slug
                        );
                        assert!(case.is_supported(), "`{name}` cannot be drawn alone");
                    }
                }
            }
        }
        assert_eq!(
            FORMS.len(),
            sticker_groups()
                .map(|group| pages_of(group).len())
                .sum::<usize>(),
            "a card names a page that is not a component's"
        );
    }
}
