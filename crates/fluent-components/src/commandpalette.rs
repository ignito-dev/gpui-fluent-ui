//! A window command palette with app-supplied results.

use std::{cell::Cell, ops::Range, rc::Rc};

use fluent_assets::IconName;
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::{
    LayoutDirection, LogicalStyledExt as _, Scrollbar, ScrollbarMode, ScrollbarPlacement,
    TestSupportExt as _,
};
use gpui_kit::{
    App, AppContext as _, Bounds, Context, ElementId, Entity, EventEmitter, FocusHandle,
    Focusable as _, HighlightStyle, InteractiveElement as _, IntoElement, Keystroke, Modifiers,
    ParentElement as _, Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, UniformListScrollHandle, Window, anchored, div, point,
    prelude::FluentBuilder as _, px, uniform_list,
};

use crate::access_key::{AccessKeyReach, AccessKeySurface};
use crate::dropdown::format_option_announcement;
use crate::icon::IconSlot;
use crate::input::{Input, InputAppearance, InputEvent, InputState};
use crate::keycap::chord_label;
use crate::live_status::{PoliteStatusSpec, in_foreground_at_layer, polite_status_anchor};
use crate::menu::{self, Columns, Look, MenuItem, RowOption};
use crate::popover::{SurfacePlacement, entrance};
use crate::{BuiltinText as Msg, TextOverrides};
use crate::{FluentSize, Icon, Sizable, Text, TextRole, TitleBar};

const MAX_WIDTH: Pixels = px(600.);

/// When the scrollbar of results that do not all fit is shown.
const SCROLLBAR_MODE: ScrollbarMode = ScrollbarMode::Always;

/// Element IDs for observing the palette and its parts.
pub mod part {
    /// The query field frame.
    pub const QUERY: &str = "command-palette-query";
    /// The rule between the query and the results.
    pub const DIVIDER: &str = "command-palette-divider";
    /// The results listbox.
    pub const RESULTS: &str = "command-palette-results";
    /// A group heading, paired with its zero-based row index.
    pub const HEADING: &str = "command-palette-heading";
    /// The empty message row.
    pub const EMPTY: &str = "command-palette-empty";
}

/// One result. Its ID is returned to the app on activation.
#[derive(Clone, Debug)]
#[must_use]
pub struct PaletteItem {
    id: SharedString,
    label: SharedString,
    icon: Option<Box<Icon>>,
    shortcut: Vec<Keystroke>,
    disabled: bool,
    highlights: Vec<Range<usize>>,
}

impl PaletteItem {
    /// Create a result with an app-defined ID and a display label.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            shortcut: Vec::new(),
            disabled: false,
            highlights: Vec::new(),
        }
    }

    /// Draw a glyph at the start of the row.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(Box::new(icon.into()));
        self
    }

    /// A shortcut hint formatted for the running platform.
    pub fn shortcut(mut self, keys: impl IntoIterator<Item = Keystroke>) -> Self {
        self.shortcut = keys.into_iter().collect();
        self
    }

    /// Keep the result in the list, where the keyboard reaches it and it is
    /// announced as disabled. Enter and a click on it do nothing and leave the
    /// palette open.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sorted, disjoint UTF-8 byte ranges in the label. Invalid ranges are ignored.
    pub fn highlights(mut self, ranges: impl IntoIterator<Item = Range<usize>>) -> Self {
        let mut end = 0;
        self.highlights = ranges
            .into_iter()
            .filter(|range| {
                if range.start >= end
                    && range.start < range.end
                    && self.label.get(range.clone()).is_some()
                {
                    end = range.end;
                    true
                } else {
                    false
                }
            })
            .collect();
        self
    }
}

/// A run of results, optionally preceded by a heading.
#[derive(Clone, Debug)]
#[must_use]
pub struct PaletteGroup {
    heading: Option<SharedString>,
    items: Vec<PaletteItem>,
}

impl PaletteGroup {
    /// Start a group with a visible heading.
    pub fn new(heading: impl Into<SharedString>) -> Self {
        Self {
            heading: Some(heading.into()),
            items: Vec::new(),
        }
    }

    /// Start a run of items with no heading.
    pub fn ungrouped() -> Self {
        Self {
            heading: None,
            items: Vec::new(),
        }
    }

    /// Append a result.
    pub fn item(mut self, item: PaletteItem) -> Self {
        self.items.push(item);
        self
    }
}

enum Row {
    Heading(SharedString),
    Item { position: usize, item: PaletteItem },
}

#[derive(Default)]
struct Results {
    rows: Vec<Row>,
    /// The row of each item, in order. Headings are left out.
    items: Vec<usize>,
    count: usize,
    icons: bool,
}

/// Events from the palette. Subscribe to its state with a window context.
///
/// More events may be added in later releases, so a `match` on this outside
/// the library needs a wildcard arm.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum CommandPaletteEvent {
    /// The user edited the query.
    QueryChange(SharedString),
    /// The palette closed and restored focus.
    Dismissed,
    /// The selected result's ID. Emitted after dismissal.
    Run(SharedString),
}

/// The query editor, result model and keyboard selection for one window.
pub struct CommandPaletteState {
    input: Entity<InputState>,
    custom_placeholder: bool,
    results: Rc<Results>,
    active: usize,
    scroll: UniformListScrollHandle,
    row_height: Pixels,
    rows_in_view: Cell<usize>,
    reveal_active: Cell<bool>,
    open: bool,
    window_deactivated: bool,
    /// Armed on keyboard opening, keyboard navigation, and query-driven result
    /// updates; disarmed on pointer-only opening, closing, dismissal, and run.
    announcement_armed: bool,
    /// Set on committed user query edits so the ensuing `set_results` (sync or
    /// async) arms status announcements even after a pointer open.
    awaiting_query_results: bool,
    owner_layer: usize,
    previous_focus: Option<FocusHandle>,
    _subscriptions: [Subscription; 3],
}

impl EventEmitter<CommandPaletteEvent> for CommandPaletteState {}

impl CommandPaletteState {
    /// Create the state for the window that hosts the palette.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx));
        let edits = cx.subscribe_in(&input, window, |this, input, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::Change) {
                let input_state = input.read(cx);
                if !input_state.is_composing() {
                    this.awaiting_query_results = true;
                }
                cx.emit(CommandPaletteEvent::QueryChange(input_state.value()));
            }
        });
        let weak = cx.entity().downgrade();
        let keys = cx.intercept_keystrokes(move |event, window, cx| {
            let Some(state) = weak.upgrade() else { return };
            let palette = state.read(cx);
            if !palette.open
                || crate::dialog::is_layer_blocked_by_modal(palette.owner_layer, window, cx)
                || !palette.input.read(cx).focus_handle(cx).is_focused(window)
                || palette.input.read(cx).is_composing()
            {
                return;
            }
            let stroke = &event.keystroke;
            if stroke.modifiers != Modifiers::default()
                && !(stroke.key == "tab"
                    && stroke.modifiers
                        == Modifiers {
                            shift: true,
                            ..Modifiers::default()
                        })
            {
                return;
            }
            match stroke.key.as_str() {
                "up" | "down" | "pageup" | "pagedown" | "enter" | "escape" | "tab" => {
                    cx.stop_propagation();
                    state.update(cx, |this, cx| match stroke.key.as_str() {
                        "enter" => {
                            if let Some(&row) = this.results.items.get(this.active) {
                                this.run(row, window, cx);
                            }
                        }
                        "escape" => this.close(window, cx),
                        "tab" => {}
                        key => this.navigate(key, cx),
                    });
                }
                _ => {}
            }
        });
        let activation = cx.observe_window_activation(window, |this, window, cx| {
            let deactivated = !window.is_window_active();
            if this.window_deactivated != deactivated {
                this.window_deactivated = deactivated;
                cx.notify();
            }
        });
        Self {
            input,
            custom_placeholder: false,
            results: Rc::default(),
            active: 0,
            scroll: UniformListScrollHandle::new(),
            row_height: FluentSize::Medium.control_height(),
            rows_in_view: Cell::new(1),
            reveal_active: Cell::new(false),
            open: false,
            window_deactivated: false,
            announcement_armed: false,
            awaiting_query_results: false,
            owner_layer: 0,
            previous_focus: None,
            _subscriptions: [edits, keys, activation],
        }
    }

    /// Whether the palette is showing.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Open the palette and focus the query. The query is preserved.
    pub fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.open {
            self.previous_focus = window.focused(cx);
            self.open = true;
            self.announcement_armed = window.last_input_was_keyboard();
            self.awaiting_query_results = false;
            cx.notify();
        }
        self.input.read(cx).focus_handle(cx).focus(window, cx);
    }

    /// Close the palette and restore the focus captured on open.
    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.open {
            self.open = false;
            self.announcement_armed = false;
            self.awaiting_query_results = false;
            if let Some(focus) = self.previous_focus.take() {
                focus.focus(window, cx);
            } else {
                window.blur(cx);
            }
            cx.emit(CommandPaletteEvent::Dismissed);
            cx.notify();
        }
    }

    /// Close the palette when a modal dialog opens above its owning layer:
    /// clears open state and emits [`CommandPaletteEvent::Dismissed`] without
    /// pulling focus away from the modal.
    pub(crate) fn dismiss_for_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.open {
            self.open = false;
            self.announcement_armed = false;
            self.awaiting_query_results = false;
            let previous = self.previous_focus.take();
            if let Some(focus) = previous
                && crate::dialog::is_focus_allowed_by_modal(&focus, window, cx)
            {
                focus.focus(window, cx);
            }
            cx.emit(CommandPaletteEvent::Dismissed);
            cx.notify();
        }
    }

    /// Read the current query.
    pub fn query(&self, cx: &App) -> SharedString {
        self.input.read(cx).value()
    }

    /// Replace the query without emitting a user-edit event.
    pub fn set_query(
        &mut self,
        query: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.input
            .update(cx, |input, cx| input.set_value(query.into(), window, cx));
    }

    /// Set the hint shown when the query is empty.
    pub fn set_placeholder(
        &mut self,
        text: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.custom_placeholder = true;
        self.input
            .update(cx, |input, cx| input.set_placeholder(text, window, cx));
    }

    /// Replace results in display order and select the first item,
    /// whether or not it is disabled. Item IDs must be unique within the list.
    pub fn set_results(
        &mut self,
        groups: impl IntoIterator<Item = PaletteGroup>,
        cx: &mut Context<Self>,
    ) {
        let mut results = Results::default();
        for group in groups {
            if group.items.is_empty() {
                continue;
            }
            if let Some(heading) = group.heading {
                results.rows.push(Row::Heading(heading));
            }
            for item in group.items {
                results.icons |= item.icon.is_some();
                results.items.push(results.rows.len());
                results.rows.push(Row::Item {
                    position: results.count,
                    item,
                });
                results.count += 1;
            }
        }
        self.results = Rc::new(results);
        self.active = 0;
        if self.open && self.awaiting_query_results {
            self.announcement_armed = true;
            self.awaiting_query_results = false;
        }
        self.scroll
            .0
            .borrow()
            .base_handle
            .set_offset(point(px(0.), px(0.)));
        self.reveal_active.set(true);
        cx.notify();
    }

    fn navigate(&mut self, key: &str, cx: &mut Context<Self>) {
        let items = &self.results.items;
        let Some(&row) = items.get(self.active) else {
            return;
        };
        let last = items.len() - 1;
        let page = self.rows_in_view.get();
        self.active = match key {
            "up" => self.active.checked_sub(1).unwrap_or(last),
            "down" => (self.active + 1) % items.len(),
            "pageup" => items
                .partition_point(|&ix| ix <= row.saturating_sub(page))
                .saturating_sub(1),
            _ => items
                .partition_point(|&ix| ix < row.saturating_add(page))
                .min(last),
        };
        self.announcement_armed = true;
        self.awaiting_query_results = false;
        self.reveal_active.set(true);
        cx.notify();
    }

    fn run(&mut self, row: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.open
            && let Some(Row::Item { item, .. }) = self.results.rows.get(row)
            && !item.disabled
        {
            let id = item.id.clone();
            self.close(window, cx);
            cx.emit(CommandPaletteEvent::Run(id));
        }
    }
}

/// A floating, top-centred command palette. Keep it mounted while open.
#[derive(IntoElement)]
#[must_use]
pub struct CommandPalette {
    id: ElementId,
    state: Entity<CommandPaletteState>,
    label: Option<SharedString>,
    empty: Option<SharedString>,
    within: Option<Bounds<Pixels>>,
    size: Option<FluentSize>,
}

impl CommandPalette {
    /// Draw the palette with the given retained state.
    pub fn new(id: impl Into<ElementId>, state: &Entity<CommandPaletteState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            label: None,
            empty: None,
            within: None,
            size: None,
        }
    }

    /// The explicit tier, or `None` to follow the application density.
    pub fn size(&self) -> Option<FluentSize> {
        self.size
    }

    /// Name the dialog for assistive technology.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Set the text shown when there are no results.
    pub fn empty_message(mut self, text: impl Into<SharedString>) -> Self {
        self.empty = Some(text.into());
        self
    }

    /// Set the content bounds in window coordinates. Defaults to the title bar's content bounds.
    pub fn within(mut self, bounds: Bounds<Pixels>) -> Self {
        self.within = Some(bounds);
        self
    }
}

impl Sizable for CommandPalette {
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = Some(size);
        self
    }
}

impl RenderOnce for CommandPalette {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let owner_layer = crate::layer::current();
        // The query, headings and results use the same two tiers as Menu.
        let size = match crate::size::resolve_control_size(self.size, cx) {
            FluentSize::Small => FluentSize::Small,
            FluentSize::Medium | FluentSize::Large => FluentSize::Medium,
        };
        let field_height = size.control_height();
        let look = Look::new(cx.fluent(), size).with_equal_rows(window);
        let row_height = look.item_height();
        let state = self.state.read(cx);
        if state.owner_layer != owner_layer || state.row_height != row_height {
            self.state.update(cx, |state, _| {
                state.owner_layer = owner_layer;
                // Keep the first visible row in place. Follow the selection
                // only if the user hasn't scrolled away from it.
                let scroll = state.scroll.0.borrow().base_handle.clone();
                let offset = scroll.offset();
                let old_height = std::mem::replace(&mut state.row_height, row_height);
                scroll.set_offset(point(offset.x, offset.y * (row_height / old_height)));
                if state.open
                    && let Some(&row) = state.results.items.get(state.active)
                    && offset.y + old_height * (row + 1) > px(0.)
                    && offset.y + old_height * row < scroll.bounds().size.height
                {
                    state.reveal_active.set(true);
                }
            });
        }
        let state = self.state.read(cx);
        if !state.open || crate::dialog::is_layer_blocked_by_modal(owner_layer, window, cx) {
            return crate::menu::fallback_release_guard(window, cx)
                .unwrap_or_else(|| div().into_any_element());
        }
        let text = TextOverrides::current(cx);
        if !state.custom_placeholder {
            let placeholder = text.label(Msg::CommandPlaceholder, "Type a command");
            let query = state.input.clone();
            if *query.read(cx).presentation().placeholder() != placeholder {
                query.update(cx, |input, cx| {
                    input.set_placeholder(placeholder, window, cx)
                });
            }
        }
        let state = self.state.read(cx);
        let theme = cx.fluent();
        let colors = &theme.colors;
        let bounds = self
            .within
            .unwrap_or_else(|| TitleBar::content_bounds(window));
        let inset = theme.spacing.horizontal.xs;
        let gutter = theme.spacing.horizontal.l;
        let gap = theme.spacing.vertical.s;
        let results_gap = theme.spacing.vertical.xs;
        let width = (bounds.size.width - gutter * 2.).clamp(px(0.), MAX_WIDTH);
        let max_height =
            (window.viewport_size().height * 0.6).min((bounds.size.height - gap).max(px(0.)));
        let list_height =
            (max_height - field_height - theme.stroke.thin - results_gap - inset * 2.).max(px(0.));
        let input = Input::new(&state.input)
            .default_action_on_enter(false)
            .vertical_arrow_passthrough(false)
            .id(part::QUERY)
            .with_size(size)
            .accessibility_label(text.label(Msg::SearchCommands, "Search commands"))
            .with_role(Role::EditableComboBox)
            .with_expanded(state.open)
            .with_appearance(InputAppearance::Underline)
            .before(
                Icon::new(IconName::Search)
                    .into_svg(
                        // The field's own glyph is 20px at every size.
                        IconSlot::at(FluentSize::Medium.icon_size(), size, cx),
                        colors.neutral_foreground_3,
                    )
                    .id("glyph")
                    .test_support(),
            );
        let results = state.results.clone();
        let count = results.count;
        let active = results.items.get(state.active).copied();
        let focus_handle = state.input.read(cx).focus_handle(cx);
        let focused = focus_handle.is_focused(window);
        let composing = state.input.read(cx).is_composing();
        let foreground =
            !state.window_deactivated && in_foreground_at_layer(owner_layer, window, cx);
        let status_message = if state.announcement_armed && focused && foreground && !composing {
            let active_item = active.and_then(|row_index| match results.rows.get(row_index) {
                Some(Row::Item { position, item }) => Some((*position, item)),
                _ => None,
            });
            Some(match active_item {
                Some((position, item)) => format_option_announcement(
                    &text,
                    &item.label,
                    position + 1,
                    count,
                    false,
                    item.disabled,
                ),
                None => text.get(Msg::ResultCount(count), || {
                    if count == 1 {
                        "1 result".into()
                    } else {
                        format!("{count} results").into()
                    }
                }),
            })
        } else {
            None
        };
        let status = polite_status_anchor(
            PoliteStatusSpec {
                key: self.state.entity_id(),
                element_id: ElementId::Name("command-palette-result-count".into()),
                owner_layer,
                focus: Some(focus_handle.clone()),
                is_open: Rc::new({
                    let weak = self.state.downgrade();
                    move |cx| weak.upgrade().is_some_and(|s| s.read(cx).open)
                }),
                keep_node: Rc::new({
                    let weak = self.state.downgrade();
                    move |cx| weak.upgrade().is_some_and(|s| s.read(cx).open)
                }),
                message: status_message,
            },
            window,
            cx,
        );
        let empty_height = field_height + theme.spacing.vertical.l;
        let list = if count == 0 {
            div()
                .id(part::EMPTY)
                .test_support()
                .flex()
                .items_center()
                .justify_center()
                .h(empty_height.min(list_height))
                .px(theme.spacing.horizontal.s)
                .child(
                    Text::new(self.empty.unwrap_or_else(|| {
                        text.label(Msg::NoMatchingCommands, "No matching commands")
                    }))
                    .with_role(TextRole::Caption1)
                    .with_color(colors.neutral_foreground_3),
                )
                .into_any_element()
        } else {
            // Fit whole rows between both arrows, even at the ends.
            let rows_height = row_height * results.rows.len();
            let overflows = rows_height > list_height;
            let arrows = crate::popup_scroll::PopupScroll::uniform(
                &state.scroll.0.borrow().base_handle,
                list_height,
                row_height,
                Pixels::ZERO,
                overflows,
            );
            let rows = ((arrows.whole_rows_room() / row_height).floor() as usize)
                .clamp(1, results.rows.len());
            let arrows = arrows.fit_rows(row_height * rows, results.rows.len(), rows);
            state.rows_in_view.set(rows);
            if state.reveal_active.take()
                && let Some(row) = active
            {
                crate::popup_scroll::reveal_row(
                    &state.scroll.0.borrow().base_handle,
                    row_height,
                    rows,
                    row,
                );
            }
            let weak = self.state.downgrade();
            let rows = uniform_list("rows", results.rows.len(), move |range, window, cx| {
                let theme = cx.fluent();
                let style = HighlightStyle {
                    font_weight: Some(if size == FluentSize::Small {
                        theme.typography.caption_1_strong.weight
                    } else {
                        theme.typography.body_1_strong.weight
                    }),
                    // Highlight text follows the row's system foreground in high contrast.
                    color: (!theme.appearance.is_high_contrast())
                        .then_some(theme.colors.neutral_foreground_1),
                    ..Default::default()
                };
                range
                    .map(|index| match &results.rows[index] {
                        Row::Heading(text) => menu::item_heading(text.clone(), &look, cx)
                            .id((part::HEADING, index))
                            .test_support()
                            .role(Role::Heading)
                            // Level 3: AccessKit counts from 0.
                            .aria_level(2)
                            .aria_label(text.clone())
                            .into_any_element(),
                        Row::Item { position, item } => {
                            let weak = weak.clone();
                            let painted_results = results.clone();
                            let mut menu_item =
                                MenuItem::new(ElementId::Name(item.id.clone()), item.label.clone())
                                    .disabled(item.disabled)
                                    .on_click(move |_, window, cx| {
                                        if let Some(state) = weak.upgrade() {
                                            state.update(cx, |state, cx| {
                                                if Rc::ptr_eq(&state.results, &painted_results) {
                                                    state.run(index, window, cx);
                                                }
                                            });
                                        }
                                    });
                            if let Some(icon) = item.icon.as_deref().cloned() {
                                menu_item = menu_item.icon(icon);
                            }
                            if !item.shortcut.is_empty() {
                                menu_item = menu_item
                                    .shortcut(chord_label(&item.shortcut, cx.platform_info().os));
                            }
                            let highlights = item
                                .highlights
                                .iter()
                                .filter(|_| !item.disabled)
                                .map(|range| (range.clone(), style))
                                .collect();
                            menu::option_row(
                                menu_item,
                                RowOption {
                                    active: active == Some(index),
                                    position: *position,
                                    count,
                                    highlights,
                                },
                                Columns {
                                    icons: results.icons,
                                    checkmarks: false,
                                },
                                &look,
                                window,
                                cx,
                            )
                        }
                    })
                    .collect()
            })
            .w_full()
            .h(arrows.viewport())
            // Keep the rows clear of the scrollbar's whole track.
            .when(overflows, |rows| rows.pe(Scrollbar::width(), cx))
            .track_scroll(&state.scroll);
            // The scrollbar comes after the rows, so it reads the size and
            // position they have in this frame.
            let scrollbar = overflows.then(|| {
                Scrollbar::vertical(&state.scroll)
                    .mode(SCROLLBAR_MODE)
                    .placement(if LayoutDirection::global(cx).is_rtl() {
                        ScrollbarPlacement::BottomLeft
                    } else {
                        ScrollbarPlacement::BottomRight
                    })
                    .styles(crate::paint::scrollbar_styles(cx))
            });
            arrows
                .surround(div().relative(), rows)
                .children(scrollbar)
                .into_any_element()
        };

        let weak_state = self.state.downgrade();
        let owner_key = self.state.entity_id().as_u64() as usize;
        let modal_dismiss = crate::menu::modal_dismissible_popup(
            owner_layer,
            owner_key,
            {
                let weak = weak_state.clone();
                move |cx| weak.upgrade().is_some_and(|state| state.read(cx).open)
            },
            move |window, cx| {
                if let Some(state) = weak_state.upgrade() {
                    state.update(cx, |state, cx| state.dismiss_for_modal(window, cx));
                }
            },
        );
        let surface = crate::row::block_popup_row_keys(div().id(self.id.clone()).test_support())
            .role(Role::Dialog)
            .aria_label(
                self.label
                    .unwrap_or_else(|| text.label(Msg::CommandPalette, "Command palette")),
            )
            .occlude()
            .on_key_down(crate::dialog::block_default_action_bubble)
            .w(width)
            .max_h(max_height)
            .p(inset)
            .rounded(theme.radius.xlarge)
            .bg(colors.neutral_background_1)
            .shadow(theme.shadows.shadow_16.clone())
            .font_family(theme.font_family.clone())
            .font_features(theme.font_features.clone())
            .text_size(size.text(theme).size)
            .line_height(size.text(theme).line_height)
            .on_mouse_down_out({
                let state = self.state.clone();
                move |_, window, cx| state.update(cx, |state, cx| state.close(window, cx))
            })
            .child(modal_dismiss)
            .child(input)
            .child(
                div()
                    .id(part::DIVIDER)
                    .test_support()
                    .h(theme.stroke.thin)
                    .bg(colors.neutral_stroke_2),
            )
            .child(
                div()
                    .id(part::RESULTS)
                    .test_support()
                    .pt(results_gap)
                    .role(Role::ListBox)
                    .aria_label(text.label(Msg::Results, "Results"))
                    .aria_size_of_set(count)
                    .child(list),
            )
            .child(crate::focus::outline(
                window,
                px(0.),
                theme.stroke.thin,
                colors.neutral_stroke_2,
                theme.radius.xlarge + theme.stroke.thin,
            ));
        let viewport = window.viewport_size();
        let dismiss = self.state;
        let backdrop = crate::layer::defer_popup(
            crate::layer::popup(),
            anchored().position(point(px(0.), px(0.))).child(
                div()
                    .id((self.id.clone(), "backdrop"))
                    .w(viewport.width)
                    .h(viewport.height)
                    .occlude()
                    .on_any_mouse_down(move |_, window, cx| {
                        cx.stop_propagation();
                        dismiss.update(cx, |state, cx| state.close(window, cx));
                    }),
            ),
            window,
            cx,
        );
        let origin = bounds.origin + point((bounds.size.width - width) / 2., gap);
        let dialog = crate::layer::defer_popup(
            crate::layer::popup(),
            AccessKeySurface::new(
                &focus_handle,
                anchored().position(origin).child(entrance(
                    div().child(surface),
                    (self.id, "entrance"),
                    SurfacePlacement::Below,
                    cx,
                )),
            )
            .with_reach(AccessKeyReach::Trapping),
            window,
            cx,
        );
        div()
            .child(status)
            .child(backdrop)
            .child(dialog)
            .into_any_element()
    }
}
