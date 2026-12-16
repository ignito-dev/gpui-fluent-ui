//! Browse bundled [`IconName`] glyphs or the full [`FluentIcon`] catalogue.
//!
//! Keep the virtualised grid a single tab stop. Arrow and paging keys move
//! the active descendant, and Enter copies the selected icon's code.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use gpui_fluent_ui::assets::{FluentIcon, IconName, IconSize, IconStyle};
use gpui_fluent_ui::base::TestSupportExt as _;
use gpui_fluent_ui::base::input::{InputEvent, InputState};
use gpui_fluent_ui::component::layout::{Page as LayoutPage, Space, row, stack};
use gpui_fluent_ui::component::{
    Button, Dropdown, DropdownState, Field, Icon, ListboxOption, SearchBox, Tab, TabList, Text,
    TextRole, VirtualList, VirtualListScrollHandle,
};
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{
    AnyElement, App, AppContext as _, ClipboardItem, Context, Div, ElementId, Entity, FocusHandle,
    Hsla, ImageFormat, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement, Pixels,
    Point, Render, Role, ScrollStrategy, SharedString, Size, StatefulInteractiveElement as _,
    Styled, Subscription, Window, div, img, prelude::FluentBuilder as _, px, size,
};

use crate::layout::{FIELD_LEAST_WIDTH, FIELD_WIDTH, ICON_GLYPH_SLOT};
use crate::pages::Page;
use crate::specimen::{self, PAGE_REGION};

pub static PAGE: Page = Page::foundation("icons", "Iconography", |window, cx| {
    cx.new(|cx| IconsPage::new(window, cx)).into()
});

/// The id of the page around the grid. The grid's own region, the part that
/// scrolls, is [`PAGE_REGION`], as every other page's is.
pub const ICONS_PAGE: &str = "icons/page";

/// The element id of the tabs that choose the collection.
pub const COLLECTION: &str = "icons/collection";

/// The element id of the field that filters by name.
pub const SEARCH: &str = "icons/search";

/// The element ids of the size and style filters.
pub const SIZE: &str = "icons/size";
pub const STYLE: &str = "icons/style";

/// The element id of the line that says how many icons are shown.
pub const COUNT: &str = "icons/count";

/// The element id of the strip that shows the icon the keyboard is on.
pub const DETAIL: &str = "icons/detail";

/// The element id of the button that copies its code.
pub const COPY: &str = "icons/copy";

/// The titles the page's two parts are observed under, through
/// [`specimen::section_id`], so a test finds their boxes as it finds a
/// section's: the tabs and filters, and the grid.
pub const FILTERS: &str = "Filters";
pub const GRID: &str = "Icons";

/// An empty element over its parent, observed under `title` as a section
/// is. It is out of the flow and paints nothing.
fn observed(title: &str) -> impl IntoElement {
    div()
        .id(specimen::section_id(title))
        .test_support()
        .absolute()
        .inset_0()
}

/// The edge of the slot a glyph is centred in: Fluent's largest design
/// size, so a 48px glyph fits and smaller ones line up on one spine. A
/// size the icon files state, not a length of the layout.
const GLYPH_SLOT: Pixels = ICON_GLYPH_SLOT;

/// The edge a glyph in the grid is drawn at, at most: icons of every size
/// share a row, and the 20px design is what a control draws.
const GRID_SLOT: Pixels = Space::Xxl.pixels();

/// The two collections the page browses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Collection {
    /// Every Fluent System Icon: the opt-in `all-icons` feature.
    All,
    /// The glyphs the components draw: `IconName`.
    Bundled,
}

impl Collection {
    fn value(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Bundled => "bundled",
        }
    }
}

/// One icon the grid can show, from either collection.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Shown {
    Full(FluentIcon),
    /// A bundled icon, with the size its file states.
    Bundled(IconName, Option<u16>),
}

impl Shown {
    /// The name the grid shows and the code uses.
    fn name(self) -> SharedString {
        match self {
            Self::Full(icon) => icon.name().into(),
            Self::Bundled(name, _) => format!("{name:?}").into(),
        }
    }

    /// What tells the drawings of one name apart: the size and style, or
    /// for a bundled icon its file.
    fn detail(self) -> SharedString {
        match self {
            Self::Full(icon) => {
                let mut detail = format!("{} {}", icon.size().edge(), style_label(icon.style()));
                if let Some(variant) = icon.variant() {
                    detail.push_str(&format!(", {}", variant.as_str()));
                }
                detail.into()
            }
            Self::Bundled(name, _) => file_name(name).into(),
        }
    }

    /// The name a screen reader says for the icon.
    fn accessible_name(self) -> SharedString {
        match self {
            Self::Full(icon) => {
                format!("{}, {}", icon.name().replace('_', " "), self.detail()).into()
            }
            Self::Bundled(..) => self.name(),
        }
    }

    /// The edge the icon is designed at.
    fn edge(self) -> Option<u16> {
        match self {
            Self::Full(icon) => Some(icon.size().edge()),
            Self::Bundled(_, edge) => edge,
        }
    }

    /// The Rust that draws it.
    fn code(self) -> String {
        match self {
            Self::Full(icon) if icon.style() == IconStyle::Color => {
                format!("img(FluentIcon::{}.path())", icon.const_name())
            }
            Self::Full(icon) => format!("Icon::new(FluentIcon::{})", icon.const_name()),
            Self::Bundled(name, _) => format!("Icon::new(IconName::{name:?})"),
        }
    }

    fn element_id(self) -> ElementId {
        match self {
            Self::Full(icon) => ElementId::Name(icon.upstream_path().into()),
            Self::Bundled(name, _) => ElementId::Name(format!("bundled {name:?}").into()),
        }
    }
}

fn style_label(style: IconStyle) -> &'static str {
    match style {
        IconStyle::Regular => "Regular",
        IconStyle::Filled => "Filled",
        IconStyle::Light => "Light",
        IconStyle::Color => "Colour",
        _ => style.as_str(),
    }
}

/// The size an icon file is drawn at: the `width` of its root element.
fn stated_edge(svg: &str) -> Option<u16> {
    // The root element, past a comment or declaration before it.
    let root = svg.find("<svg").map(|start| &svg[start..])?;
    let root = &root[..root.find('>')?];
    let value = root.split("width=\"").nth(1)?;
    value[..value.find('"')?].parse().ok()
}

/// The file name of a bundled icon, which is the name its manifest lists it
/// under.
fn file_name(name: IconName) -> String {
    let path = name.path();
    path.rsplit('/')
        .next()
        .unwrap_or(&path)
        .trim_end_matches(".svg")
        .to_string()
}

/// What a name is searched by: lower case, with spaces and hyphens as the
/// underscores upstream's names have.
fn normalized(text: &str) -> String {
    text.trim()
        .to_lowercase()
        .chars()
        .map(|c| if c == ' ' || c == '-' { '_' } else { c })
        .collect()
}

/// An icon and the text a search looks in.
struct Entry {
    shown: Shown,
    haystack: String,
}

/// Every icon of both collections, read once: the full set's names and the
/// sizes the bundled files state.
struct Catalogue {
    full: Vec<Entry>,
    bundled: Vec<Entry>,
}

impl Catalogue {
    fn new(cx: &App) -> Self {
        let full = FluentIcon::ALL
            .iter()
            .map(|&icon| Entry {
                shown: Shown::Full(icon),
                haystack: normalized(&icon.upstream_path()),
            })
            .collect();
        let assets = cx.asset_source().clone();
        let bundled = IconName::ALL
            .iter()
            .map(|&name| {
                let file = assets.load(&name.path()).ok().flatten();
                let edge = file
                    .as_deref()
                    .and_then(|bytes| std::str::from_utf8(bytes).ok())
                    .and_then(stated_edge);
                Entry {
                    shown: Shown::Bundled(name, edge),
                    haystack: normalized(&format!("{name:?} {}", file_name(name))),
                }
            })
            .collect();
        Self { full, bundled }
    }
}

/// What the filters ask for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Filters {
    collection: Collection,
    /// `None` for every size.
    size: Option<IconSize>,
    /// `None` for every style.
    style: Option<IconStyle>,
}

/// The icons the filters and the query leave, in the catalogue's order.
fn filtered(catalogue: &Catalogue, filters: Filters, query: &str) -> Vec<Shown> {
    let query = normalized(query);
    let entries = match filters.collection {
        Collection::All => &catalogue.full,
        Collection::Bundled => &catalogue.bundled,
    };
    entries
        .iter()
        .filter(|entry| match entry.shown {
            Shown::Full(icon) => {
                filters.size.is_none_or(|size| icon.size() == size)
                    && filters.style.is_none_or(|style| icon.style() == style)
            }
            Shown::Bundled(..) => true,
        })
        .filter(|entry| query.is_empty() || entry.haystack.contains(&query))
        .map(|entry| entry.shown)
        .collect()
}

/// Where a key moves the keyboard's icon, in a grid of `columns` columns
/// whose viewport shows `page_rows` rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Move {
    Previous,
    Next,
    Up,
    Down,
    PageUp,
    PageDown,
    First,
    Last,
}

impl Move {
    fn for_key(key: &str) -> Option<Self> {
        Some(match key {
            "left" => Self::Previous,
            "right" => Self::Next,
            "up" => Self::Up,
            "down" => Self::Down,
            "pageup" => Self::PageUp,
            "pagedown" => Self::PageDown,
            "home" => Self::First,
            "end" => Self::Last,
            _ => return None,
        })
    }

    /// The icon this move lands on, from `cursor` among `count`.
    fn apply(self, cursor: usize, count: usize, columns: usize, page_rows: usize) -> usize {
        let last = count.saturating_sub(1);
        let page = columns * page_rows.max(1);
        match self {
            Self::Previous => cursor.saturating_sub(1),
            Self::Next => (cursor + 1).min(last),
            // Up and Down keep the column, and stop at the first or last row.
            Self::Up if cursor >= columns => cursor - columns,
            Self::Down if cursor + columns <= last => cursor + columns,
            Self::Up | Self::Down => cursor,
            Self::PageUp => cursor.saturating_sub(page),
            Self::PageDown => (cursor + page).min(last),
            Self::First => 0,
            Self::Last => last,
        }
    }
}

/// The row sizes the grid's virtual list was given: `rows` rows of
/// `height`, kept so a frame that changes neither reuses them.
struct RowSizes {
    rows: usize,
    height: Pixels,
    sizes: Rc<Vec<Size<Pixels>>>,
}

struct IconsPage {
    catalogue: Catalogue,
    filters: Filters,
    search: Entity<InputState>,
    size_menu: Entity<DropdownState>,
    style_menu: Entity<DropdownState>,
    /// What the grid shows.
    shown: Rc<Vec<Shown>>,
    /// The icon the keyboard is on, as an index into `shown`.
    cursor: usize,
    /// The icon whose code was copied last, while the keyboard is still on
    /// it.
    copied: Option<Shown>,
    /// How many icons a row holds, from the width the grid was last laid
    /// out at.
    columns: usize,
    /// The row heights the virtual list was last given.
    row_sizes: Option<RowSizes>,
    /// The grid's own Tab stop.
    focus: FocusHandle,
    scroll: VirtualListScrollHandle,
    /// A colour icon as an image, drawn at twice its size so that it is
    /// sharp on a high-density display: GPUI rasterizes an SVG image at 1x.
    colour_images: HashMap<FluentIcon, Arc<gpui_fluent_ui::Image>>,
    _subscriptions: [Subscription; 1],
}

impl IconsPage {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search by name"));
        let subscriptions = [cx.subscribe(&search, |page, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                page.refresh(cx);
            }
        })];
        let mut page = Self {
            catalogue: Catalogue::new(cx),
            filters: Filters {
                collection: Collection::All,
                size: Some(IconSize::Size20),
                style: Some(IconStyle::Regular),
            },
            search,
            size_menu: cx.new(|cx| DropdownState::new(window, cx)),
            style_menu: cx.new(|cx| DropdownState::new(window, cx)),
            shown: Rc::default(),
            cursor: 0,
            copied: None,
            columns: 1,
            row_sizes: None,
            focus: cx.focus_handle().tab_stop(true),
            scroll: VirtualListScrollHandle::new(),
            colour_images: HashMap::new(),
            _subscriptions: subscriptions,
        };
        page.refresh(cx);
        page
    }

    /// Works out what the grid shows. The keyboard stays on the icon it was
    /// on where that is still shown, and goes to the first otherwise.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let query = self.search.read(cx).value();
        let shown = filtered(&self.catalogue, self.filters, &query);
        if shown == *self.shown {
            return;
        }
        let current = self.shown.get(self.cursor).copied();
        let kept = current.and_then(|current| shown.iter().position(|shown| *shown == current));
        self.shown = Rc::new(shown);
        match kept {
            // The icon is still shown: keep it in view where it moved to.
            Some(cursor) => {
                self.cursor = cursor;
                self.scroll
                    .scroll_to_item(cursor / self.columns.max(1), ScrollStrategy::Nearest);
            }
            // A new set of icons starts at its first, scrolled to the top.
            // Not `scroll_to_item(0, Top)`: the list treats every strategy
            // but `Center` as "nearest", and before the grid has a height
            // that scrolls the first row's bottom into a view of none, one
            // row down.
            None => {
                self.cursor = 0;
                self.copied = None;
                self.scroll.base_handle().set_offset(Point::default());
            }
        }
        cx.notify();
    }

    fn set_filters(&mut self, filters: Filters, cx: &mut Context<Self>) {
        if self.filters != filters {
            self.filters = filters;
            self.refresh(cx);
        }
    }

    fn move_to(&mut self, cursor: usize, cx: &mut Context<Self>) {
        if cursor != self.cursor {
            self.cursor = cursor;
            self.copied = None;
            cx.notify();
        }
        self.scroll
            .scroll_to_item(cursor / self.columns.max(1), ScrollStrategy::Nearest);
    }

    fn copy(&mut self, cx: &mut Context<Self>) {
        if let Some(shown) = self.shown.get(self.cursor).copied() {
            cx.write_to_clipboard(ClipboardItem::new_string(shown.code()));
            self.copied = Some(shown);
            cx.notify();
        }
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        let modifiers = keystroke.modifiers;
        if keystroke.key == "c" && modifiers.secondary(cx) && !modifiers.shift && !modifiers.alt {
            self.copy(cx);
            cx.stop_propagation();
            return;
        }
        if modifiers.control || modifiers.alt || modifiers.platform || modifiers.shift {
            return;
        }
        if keystroke.key == "enter" {
            self.copy(cx);
            cx.stop_propagation();
            return;
        }
        let Some(step) = Move::for_key(&keystroke.key) else {
            return;
        };
        let row_height = self.row_height(window, cx);
        let viewport = self.scroll.base_handle().bounds().size.height;
        let page_rows = (viewport / row_height).floor().max(1.) as usize;
        let cursor = step.apply(self.cursor, self.shown.len(), self.columns, page_rows);
        self.move_to(cursor, cx);
        cx.stop_propagation();
    }

    /// The edge glyphs in the grid are drawn at: their own, up to
    /// [`GRID_SLOT`] when every size is shown, and the size asked for
    /// otherwise.
    fn grid_slot(&self) -> Pixels {
        match (self.filters.collection, self.filters.size) {
            (Collection::All, Some(size)) => px(f32::from(size.edge())).max(GRID_SLOT),
            (Collection::All, None) => GLYPH_SLOT,
            (Collection::Bundled, _) => Space::Xxxl.pixels(),
        }
    }

    /// How tall a row of the grid is: its slot, padded by one step of the
    /// ramp above and below, and a step's gap under it.
    fn row_height(&self, _: &Window, cx: &App) -> Pixels {
        let theme = cx.fluent();
        let text = theme.typography.caption_1.line_height + theme.typography.caption_2.line_height;
        self.grid_slot().max(text) + Space::S.pixels() * 2. + Space::Xs.pixels()
    }

    fn row_sizes(&mut self, rows: usize, height: Pixels) -> Rc<Vec<Size<Pixels>>> {
        match &self.row_sizes {
            Some(cached) if cached.rows == rows && cached.height == height => cached.sizes.clone(),
            _ => {
                let sizes = Rc::new(vec![size(Pixels::ZERO, height); rows]);
                self.row_sizes = Some(RowSizes {
                    rows,
                    height,
                    sizes: sizes.clone(),
                });
                sizes
            }
        }
    }

    /// The glyph of `shown`, drawn at its own size up to `edge`, or at
    /// `edge` whatever its size where `scaled`.
    fn glyph(&mut self, shown: Shown, edge: Pixels, scaled: bool, color: Hsla) -> AnyElement {
        let drawn = match shown.edge() {
            Some(own) if !scaled => px(f32::from(own)).min(edge),
            _ => edge,
        };
        match shown {
            Shown::Full(icon) if icon.style() == IconStyle::Color => {
                let image = self
                    .colour_images
                    .entry(icon)
                    .or_insert_with(|| Arc::new(colour_image(icon)))
                    .clone();
                img(image).size(drawn).flex_none().into_any_element()
            }
            Shown::Full(icon) => Icon::new(icon)
                .with_edge(drawn)
                .with_color(color)
                .into_any_element(),
            Shown::Bundled(name, _) => Icon::new(name)
                .with_edge(drawn)
                .with_color(color)
                .into_any_element(),
        }
    }

    /// One icon of the grid: its glyph, its name, and what tells it from
    /// its other drawings.
    fn tile(&mut self, ix: usize, focus_visible: bool, cx: &mut Context<Self>) -> AnyElement {
        let shown = self.shown[ix];
        let slot = self.grid_slot();
        let is_cursor = ix == self.cursor;
        let colors = &cx.fluent().colors;
        // The selected surface has a foreground of its own: in high
        // contrast it is the highlight, and the text on it is dark.
        let foreground = if is_cursor {
            colors.neutral_foreground_1_selected
        } else {
            colors.neutral_foreground_1
        };
        let glyph = self.glyph(shown, slot, false, foreground);
        let theme = cx.fluent();
        let high_contrast = theme.appearance.is_high_contrast();
        let hover = theme.colors.subtle_background_hover;
        let ring = (is_cursor && focus_visible).then(|| {
            div()
                .absolute()
                .inset_0()
                .rounded(theme.radius.medium)
                .border(theme.stroke.thick)
                .border_color(theme.colors.stroke_focus_2)
        });
        div()
            .id(shown.element_id())
            .test_support()
            .role(Role::ListBoxOption)
            .aria_label(shown.accessible_name())
            // AccessKit counts places from 0; the set's size is the grid's.
            .aria_position_in_set(ix)
            .aria_selected(is_cursor)
            .when(is_cursor, |tile| tile.aria_active_descendant())
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .items_center()
            .gap(Space::M)
            .px(Space::S)
            .rounded(theme.radius.medium)
            .when(is_cursor, |tile| {
                tile.bg(theme.colors.subtle_background_selected)
            })
            // High contrast's hover surface is the highlight, which takes a
            // dark foreground the glyph cannot follow on hover: there the
            // hovered tile is outlined in it instead.
            .when(!is_cursor && !high_contrast, |tile| {
                tile.hover(move |style| style.bg(hover))
            })
            .when(!is_cursor && high_contrast, |tile| {
                tile.border(theme.stroke.thin)
                    .border_color(gpui_fluent_ui::transparent_black())
                    .hover(move |style| style.border_color(hover))
            })
            .child(
                div()
                    .flex()
                    .flex_none()
                    .size(slot)
                    .items_center()
                    .justify_center()
                    .child(glyph),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .child(
                        specimen::token_name(shown.name(), cx)
                            .presentational(true)
                            .when(is_cursor, |text| text.with_color(foreground))
                            .truncate(),
                    )
                    .child(
                        specimen::token_value(shown.detail(), cx)
                            .presentational(true)
                            .when(is_cursor, |text| text.with_color(foreground))
                            .truncate(),
                    ),
            )
            .children(ring)
            .on_click(cx.listener(move |page, _, window, cx| {
                window.focus(&page.focus, cx);
                page.move_to(ix, cx);
            }))
            .into_any_element()
    }

    /// One row of the grid: `columns` tiles, the last row padded with empty
    /// ones so that every tile is as wide.
    fn grid_row(&mut self, row_ix: usize, focus_visible: bool, cx: &mut Context<Self>) -> Div {
        let columns = self.columns;
        let start = row_ix * columns;
        let end = (start + columns).min(self.shown.len());
        let tiles: Vec<AnyElement> = (start..end)
            .map(|ix| self.tile(ix, focus_visible, cx))
            .collect();
        let padding = columns - (end - start);
        row(Space::S)
            .w_full()
            .h_full()
            .pb(Space::Xs)
            .children(tiles)
            .children((0..padding).map(|_| div().flex_1().min_w_0()))
    }

    fn render_controls(&self, cx: &mut Context<Self>) -> Div {
        let page = cx.weak_entity();
        let filters = self.filters;
        let collection = TabList::new(COLLECTION)
            .tab(Tab::new(Collection::All.value()).label("All icons"))
            .tab(Tab::new(Collection::Bundled.value()).label("Bundled"))
            .selected_value(filters.collection.value())
            .on_select({
                let page = page.clone();
                move |value, _, cx| {
                    let collection = if value.as_ref() == Collection::Bundled.value() {
                        Collection::Bundled
                    } else {
                        Collection::All
                    };
                    page.update(cx, |page, cx| {
                        page.set_filters(
                            Filters {
                                collection,
                                ..page.filters
                            },
                            cx,
                        )
                    })
                    .ok();
                }
            });

        let search = Field::new(SEARCH, "Name").control(
            SearchBox::new(&self.search)
                .id("icons/search-box")
                .clear_label("Clear name"),
        );

        let full_set_filters = (filters.collection == Collection::All).then(|| {
            let size = Dropdown::new("icons/size-dropdown", &self.size_menu)
                .option(ListboxOption::new("all", "All sizes"))
                .options(IconSize::ALL.iter().map(|size| {
                    let edge = size.edge().to_string();
                    ListboxOption::new(edge.clone(), edge)
                }))
                .selected_values([filters
                    .size
                    .map_or("all".to_string(), |size| size.edge().to_string())])
                .with_min_width(FIELD_LEAST_WIDTH)
                .on_select({
                    let page = page.clone();
                    move |value: &SharedString, _, cx| {
                        let size = IconSize::ALL
                            .iter()
                            .copied()
                            .find(|size| size.edge().to_string() == value.as_ref());
                        page.update(cx, |page, cx| {
                            page.set_filters(
                                Filters {
                                    size,
                                    ..page.filters
                                },
                                cx,
                            )
                        })
                        .ok();
                    }
                });
            let style = Dropdown::new("icons/style-dropdown", &self.style_menu)
                .option(ListboxOption::new("all", "All styles"))
                .options(
                    IconStyle::ALL
                        .iter()
                        .map(|style| ListboxOption::new(style.as_str(), style_label(*style))),
                )
                .selected_values([filters.style.map_or("all", |style| style.as_str())])
                .with_min_width(FIELD_LEAST_WIDTH)
                .on_select({
                    let page = page.clone();
                    move |value: &SharedString, _, cx| {
                        let style = IconStyle::ALL
                            .iter()
                            .copied()
                            .find(|style| style.as_str() == value.as_ref());
                        page.update(cx, |page, cx| {
                            page.set_filters(
                                Filters {
                                    style,
                                    ..page.filters
                                },
                                cx,
                            )
                        })
                        .ok();
                    }
                });
            [
                Field::new(SIZE, "Size")
                    .control(size)
                    .w(FIELD_LEAST_WIDTH)
                    .into_any_element(),
                Field::new(STYLE, "Style")
                    .control(style)
                    .w(FIELD_LEAST_WIDTH)
                    .into_any_element(),
            ]
        });

        let total = match filters.collection {
            Collection::All => self.catalogue.full.len(),
            Collection::Bundled => self.catalogue.bundled.len(),
        };
        let count = Text::new(format!(
            "{} of {} icons",
            thousands(self.shown.len()),
            thousands(total)
        ))
        .with_id(COUNT)
        .with_role(TextRole::Caption1)
        .secondary();

        stack(Space::M).child(collection).child(
            row(Space::L)
                .flex_wrap()
                .items_end()
                .child(search.w(FIELD_WIDTH).max_w_full())
                .children(full_set_filters.into_iter().flatten())
                .child(div().pb(Space::S).child(count)),
        )
    }

    fn render_empty(&self, cx: &App) -> Div {
        let message = if self.filters.collection == Collection::Bundled {
            "No bundled icons match. Try a different name or select All icons."
        } else if self.search.read(cx).value().trim().is_empty() {
            "No icons match this size and style. Try a different size or style."
        } else {
            "No icons match. Try a different name, size or style."
        };
        div().child(Text::new(message).secondary())
    }

    /// The strip under the grid: the keyboard's icon, large, with its name
    /// and the code that draws it.
    fn render_detail(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let shown = self.shown.get(self.cursor).copied()?;
        // Large, to see its strokes: the design scaled up.
        let foreground = cx.fluent().colors.neutral_foreground_1;
        let glyph = self.glyph(shown, GLYPH_SLOT, true, foreground);
        let theme = cx.fluent();
        let copied = self.copied == Some(shown);
        let also = match shown {
            Shown::Full(icon) => {
                let others: Vec<String> = IconSize::ALL
                    .iter()
                    .filter(|size| **size != icon.size())
                    .filter(|size| icon.with_size(**size).is_some())
                    .map(|size| size.edge().to_string())
                    .collect();
                Some(if others.is_empty() {
                    r#"Requires features = ["all-icons"]"#.to_string()
                } else {
                    format!(
                        r#"Also drawn at {} · requires features = ["all-icons"]"#,
                        others.join(", ")
                    )
                })
            }
            Shown::Bundled(..) => Some("Bundled by default".to_string()),
        };
        let code = div()
            .min_w_0()
            .font_family(theme.mono_family.clone())
            .text_size(theme.typography.caption_1.size)
            .line_height(theme.typography.body_1.line_height)
            .text_color(theme.colors.neutral_foreground_2)
            .child(SharedString::from(shown.code()));
        Some(
            row(Space::L)
                .id(DETAIL)
                .test_support()
                .flex_none()
                .flex_wrap()
                .pt(Space::M)
                .border_t(theme.stroke.thin)
                .border_color(theme.colors.neutral_stroke_2)
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .size(GLYPH_SLOT)
                        .items_center()
                        .justify_center()
                        .child(glyph),
                )
                .child(
                    stack(Space::Xxs)
                        .min_w_0()
                        .child(
                            Text::new(shown.name())
                                .with_role(TextRole::Body1Strong)
                                .font_family(theme.mono_family.clone()),
                        )
                        .child(
                            Text::new(match also {
                                Some(also) => format!("{} · {also}", shown.detail()),
                                None => shown.detail().to_string(),
                            })
                            .with_role(TextRole::Caption1)
                            .secondary(),
                        ),
                )
                .child(
                    row(Space::S)
                        .flex_1()
                        .min_w_0()
                        .justify_end()
                        .child(code)
                        .child(
                            Button::new(COPY)
                                .icon(if copied {
                                    IconName::Checkmark
                                } else {
                                    IconName::Copy
                                })
                                .label(if copied { "Copied" } else { "Copy code" })
                                .on_click(cx.listener(|page, _, _, cx| page.copy(cx))),
                        ),
                )
                .into_any_element(),
        )
    }
}

/// `n` with a comma between thousands: `22,143`.
fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut grouped = String::new();
    for (ix, digit) in digits.chars().enumerate() {
        if ix > 0 && (digits.len() - ix).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}

/// A colour icon as an image, its root element's size doubled so that GPUI,
/// which rasterizes an SVG image at its own size, draws it at twice that.
fn colour_image(icon: FluentIcon) -> gpui_fluent_ui::Image {
    let svg = String::from_utf8_lossy(&icon.svg()).into_owned();
    let edge = icon.size().edge();
    let doubled = edge * 2;
    let svg = svg.replacen(
        &format!(" width=\"{edge}\""),
        &format!(" width=\"{doubled}\""),
        1,
    );
    let svg = svg.replacen(
        &format!(" height=\"{edge}\""),
        &format!(" height=\"{doubled}\""),
        1,
    );
    gpui_fluent_ui::Image::from_bytes(ImageFormat::Svg, svg.into_bytes())
}

impl Render for IconsPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // As many tiles a row as fit in the page's content width, each at
        // least the width a medium field is.
        let width = specimen::content_width(window, cx);
        let least = FIELD_WIDTH;
        let gap = Space::S.pixels();
        self.columns = (((width + gap) / (least + gap)).floor() as usize).max(1);

        let controls = self.render_controls(cx);
        let detail = self.render_detail(cx);

        let count = self.shown.len();
        let rows = count.div_ceil(self.columns);
        let row_height = self.row_height(window, cx);
        let sizes = self.row_sizes(rows, row_height);
        let focus_visible = self.focus.is_focused(window) && window.last_input_was_keyboard();
        let grid = VirtualList::vertical(
            "icons/grid",
            cx.entity(),
            sizes,
            &self.scroll,
            move |page, range, _, cx| {
                range
                    .map(|row_ix| page.grid_row(row_ix, focus_visible, cx))
                    .collect::<Vec<_>>()
            },
        )
        .size_full();

        let region = div()
            .id(PAGE_REGION)
            .test_support()
            .role(Role::ListBox)
            .aria_label("Icons")
            .aria_size_of_set(count)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key_down))
            .size_full()
            .child(grid);

        LayoutPage::new(ICONS_PAGE)
            .title(PAGE.label)
            .description(
                "Choose an icon to copy its code. Bundled icons are available by default. \
                 Enable the all-icons feature to use the full collection.",
            )
            .fill()
            .child(div().relative().child(observed(FILTERS)).child(controls))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(observed(GRID))
                    .map(|body| {
                        if self.shown.is_empty() {
                            body.child(self.render_empty(cx))
                        } else {
                            body.child(region)
                        }
                    })
                    .children(specimen::region_focus_ring(&self.focus, window, cx)),
            )
            .children(detail)
    }
}

#[cfg(test)]
mod tests {
    use gpui_fluent_ui::AssetSource as _;
    use gpui_fluent_ui::assets::{Assets, FluentIcon, IconName, IconSize, IconStyle};

    use super::{Move, Shown, file_name, normalized, stated_edge, thousands};

    #[test]
    fn an_icons_size_is_the_width_its_file_states() {
        let plain =
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20"><path/></svg>"#;
        let commented = r#"<!-- Hand-authored. -->
<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10" stroke-width="1"><path/></svg>"#;
        assert_eq!(stated_edge(plain), Some(20));
        assert_eq!(stated_edge(commented), Some(10));
        assert_eq!(stated_edge("<svg viewBox=\"0 0 20 20\"></svg>"), None);
        assert_eq!(stated_edge("not an icon"), None);
    }

    #[test]
    fn every_bundled_icon_states_one_of_the_sizes_the_set_ships() {
        for name in IconName::ALL {
            let file = Assets
                .load(&name.path())
                .expect("the asset source answers")
                .unwrap_or_else(|| panic!("{name:?} is not bundled"));
            let edge = stated_edge(std::str::from_utf8(&file).expect("an SVG is text"));
            assert!(
                matches!(edge, Some(10 | 12 | 16 | 20 | 24 | 28 | 32 | 48)),
                "{name:?} states {edge:?}"
            );
        }
    }

    #[test]
    fn an_icon_is_named_by_its_file() {
        assert_eq!(file_name(IconName::ArrowSort), "arrow-sort");
        assert_eq!(
            file_name(IconName::Checkmark12Filled),
            "checkmark-12-filled"
        );
    }

    #[test]
    fn a_search_reads_spaces_and_hyphens_as_underscores() {
        assert_eq!(normalized("  People Team "), "people_team");
        assert_eq!(normalized("arrow-sort"), "arrow_sort");
    }

    #[test]
    fn the_code_is_what_draws_the_icon() {
        assert_eq!(
            Shown::Full(FluentIcon::PEOPLE_TEAM_20_REGULAR).code(),
            "Icon::new(FluentIcon::PEOPLE_TEAM_20_REGULAR)"
        );
        assert_eq!(
            Shown::Full(FluentIcon::ADD_CIRCLE_16_COLOR).code(),
            "img(FluentIcon::ADD_CIRCLE_16_COLOR.path())"
        );
        assert_eq!(
            Shown::Bundled(IconName::Add, Some(20)).code(),
            "Icon::new(IconName::Add)"
        );
        let found = FluentIcon::find("people_team", IconSize::Size20, IconStyle::Regular);
        assert_eq!(found, Some(FluentIcon::PEOPLE_TEAM_20_REGULAR));
    }

    #[test]
    fn the_keys_move_through_the_grid_by_rows_and_columns() {
        // Ten icons in rows of four: 0-3, 4-7, 8-9.
        let at = |step: Move, cursor| step.apply(cursor, 10, 4, 2);
        assert_eq!(at(Move::Next, 3), 4);
        assert_eq!(at(Move::Previous, 0), 0);
        assert_eq!(at(Move::Down, 1), 5);
        assert_eq!(at(Move::Down, 6), 6, "no icon under it");
        assert_eq!(at(Move::Up, 9), 5);
        assert_eq!(at(Move::Up, 2), 2);
        assert_eq!(at(Move::PageDown, 1), 9);
        assert_eq!(at(Move::PageUp, 9), 1);
        assert_eq!(at(Move::First, 7), 0);
        assert_eq!(at(Move::Last, 0), 9);
    }

    #[test]
    fn a_count_has_commas_between_thousands() {
        assert_eq!(thousands(7), "7");
        assert_eq!(thousands(191), "191");
        assert_eq!(thousands(2_961), "2,961");
        assert_eq!(thousands(22_143), "22,143");
    }
}
