//! FontPicker: a combobox of font families, each name drawn in its own face.
//!
//! The families are the application's. GPUI can list the system's
//! (`TextSystem::all_font_names`), and an application lists those, its own,
//! or both, and hands them to the picker each frame: the picker neither finds
//! nor loads a font.
//!
//! The field is Combobox's: Base's [`Combobox`](BaseCombobox) for its role,
//! its expanded state, Enter and Escape, Base's editor for the text, and
//! Dropdown's field look and metrics for the frame, its strokes and its
//! chevron. The rows are Dropdown's options, drawn by the option list's own
//! code. What is written here is what a list of hundreds of fonts needs and
//! a Combobox does not have: the list is virtualised and at most eight rows
//! tall, each row is drawn in its family's face, the list says when nothing
//! matches or the families are still loading, and Page Up and Page Down move
//! through it.

use std::rc::Rc;

use fluent_assets::IconName;
use fluent_theme::ActiveFluentTheme as _;
use fluent_tokens::TextStyleToken;
use gpui_kit::base::input::{
    InputAccessibility, InputEditorStyle, InputEvent, InputState, MoveDown, MovePageDown,
    MovePageUp, MoveUp,
};
use gpui_kit::base::{
    Combobox as BaseCombobox, LogicalStyledExt as _, Select, StyledExt as _, TestSupportExt as _,
};
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, Context, Element, ElementId, Entity, FocusHandle,
    Focusable, FontFeatures, GlobalElementId, Hsla, InspectorElementId, InteractiveElement as _,
    IntoElement, KeyBinding, LayoutId, MouseButton, ParentElement as _, Pixels, RenderOnce, Role,
    ScrollStrategy, SharedString, Size, StatefulInteractiveElement as _, StyleRefinement, Styled,
    Subscription, Window, accesskit, div, point, prelude::FluentBuilder as _, px, size, svg,
};

use crate::dropdown::{
    FIELD_MIN_WIDTH, FieldLook, FieldMetrics, LISTBOX_MIN_WIDTH, List, ListScroll, ListboxOption,
    Navigation, OptionDescriptor, PickHandler, hang_below, in_foreground, measure,
    option_status_id,
};
use crate::input::InputAppearance;
use crate::list::RowHost;
use crate::live_status::{PoliteStatusSpec, polite_status_anchor};
use crate::pointer::Hover;
use crate::virtual_list::{VirtualList, VirtualListScrollHandle};
use crate::{BuiltinText as Msg, TextOverrides};
use crate::{FluentSize, Sizable, Spinner, SpinnerSize, Text, TextRole};

/// The element ids of a font picker's parts.
///
/// The field's parts are Combobox's and the list's are Dropdown's, under the
/// same ids. Each row is observed under its family's name.
pub mod part {
    pub use crate::combobox::part::{EXPAND_ICON, INPUT};
    pub use crate::dropdown::part::{CHECK_ICON, LISTBOX, TRIGGER};

    /// The open list's scrolling region, inside its surface: a virtual
    /// list, so only the rows in view are built.
    pub const ROWS: &str = "rows";
    /// What the open list says in place of rows: that nothing matches what
    /// was typed, or that the families are still loading.
    pub const MESSAGE: &str = "message";
}

/// The most rows the open list shows before it scrolls, and how far Page Up
/// and Page Down move. Fluent's listbox grows to the window, which for a
/// system's few hundred families is a wall of names; eight keep the list
/// inside a small window.
pub const ROWS_IN_VIEW: usize = 8;

/// What the list says while nothing matches what was typed.
const NO_MATCH: &str = "No fonts match";

/// What the list says while the application is still listing families.
const LOADING: &str = "Loading fonts…";

/// The accessibility node for the empty popup caption.
const MESSAGE_STATUS: &str = "message-status";

/// The key context a font picker's own keys are bound in.
const CONTEXT: &str = "FluentFontPicker";

gpui_kit::actions!(
    fluent_font_picker,
    [
        /// Alt+Down: opens the list on the chosen family.
        OpenFontList,
        /// Alt+Up: closes the list.
        CloseFontList
    ]
);

pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("alt-down", OpenFontList, Some(CONTEXT)),
        KeyBinding::new("alt-up", CloseFontList, Some(CONTEXT)),
    ]);
}

/// The options the list's keyboard walks: one per family, its name both its
/// value and its text.
fn options(families: &[SharedString]) -> Vec<ListboxOption> {
    families
        .iter()
        .map(|family| ListboxOption::new(family.clone(), family.clone()))
        .collect()
}

/// What a font picker keeps between frames: its text field, whether its
/// list is open, the row the keyboard is on, what has been typed, and where
/// the list is scrolled to. The families and the chosen one are not here:
/// they are the caller's, given to [`FontPicker`] each frame.
pub struct FontPickerState {
    input: Entity<InputState>,
    pub(crate) navigation: Navigation,
    /// What the user has typed since the field last showed the chosen
    /// family, which the list is filtered by. `None` shows every family.
    query: Option<SharedString>,
    /// The text the picker last put in the field: see Combobox's.
    written: Option<SharedString>,
    /// The families and the chosen one, as the last frame gave them, for the
    /// field's events and the keys to search.
    families: Rc<[SharedString]>,
    selected: Option<SharedString>,
    scroll: VirtualListScrollHandle,
    /// What [`set_open`](Self::set_open) or [`set_query`](Self::set_query)
    /// asked for, done again once the next frame has given the families:
    /// either may be called before the picker has drawn.
    pending: Option<Pending>,
    /// The rows' sizes for the virtual list, kept while the count and the
    /// row height stay the same.
    sizes: Rc<Vec<Size<Pixels>>>,
    /// From the top of one row to the top of the next in the last frame.
    pitch: Option<Pixels>,
    rows_in_view: usize,
    _subscriptions: Vec<Subscription>,
}

impl FontPickerState {
    /// The state of a closed font picker with an empty field.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx));
        let events = cx.subscribe(&input, |this, input, event: &InputEvent, cx| match event {
            // Typing filters the list and opens it on the first family left.
            InputEvent::Change => {
                if crate::row::is_unmarking_on_escape(input.entity_id(), cx) {
                    return;
                }
                let text = input.read(cx).value();
                let composing = input.read(cx).is_composing();
                this.filter(text);
                if composing {
                    this.navigation.mute_announcement();
                } else {
                    this.navigation.bump_announcement();
                }
                cx.notify();
            }
            // Leaving the field closes the list and puts the family back.
            InputEvent::Blur => {
                this.close();
                cx.notify();
            }
            InputEvent::PressEnter { .. } | InputEvent::Focus => {}
        });
        Self {
            input,
            navigation: Navigation::default(),
            query: None,
            written: None,
            families: Rc::from(Vec::new()),
            selected: None,
            scroll: VirtualListScrollHandle::new(),
            pending: None,
            sizes: Rc::new(Vec::new()),
            pitch: None,
            rows_in_view: ROWS_IN_VIEW,
            _subscriptions: vec![events],
        }
    }

    /// The text field.
    pub fn input(&self) -> &Entity<InputState> {
        &self.input
    }

    /// Whether the list is open.
    pub fn is_open(&self) -> bool {
        self.navigation.open
    }

    /// Opens or closes the list. It opens on the chosen family, scrolled
    /// into view; closing it puts the chosen family back in the field.
    pub fn set_open(&mut self, open: bool, cx: &mut Context<Self>) {
        if open {
            self.open_on_selected(false);
            self.pending = Some(Pending::OpenOnSelected);
        } else {
            self.close();
            self.pending = None;
        }
        cx.notify();
    }

    /// The family of the row the keyboard is on.
    pub fn active(&self) -> Option<&SharedString> {
        self.navigation.active.as_ref()
    }

    /// What has been typed since the field last showed the chosen family.
    pub fn query(&self) -> Option<&SharedString> {
        self.query.as_ref()
    }

    /// Puts `query` in the field as if it had been typed: the list opens,
    /// filtered by it, on the first family left.
    pub fn set_query(
        &mut self,
        query: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let query = query.into();
        self.input
            .update(cx, |input, cx| input.set_value(query.clone(), window, cx));
        self.filter(query);
        self.navigation.bump_announcement();
        self.pending = Some(Pending::FirstMatch);
        cx.notify();
    }

    /// The families the query leaves, in the order given.
    fn visible(&self) -> Vec<SharedString> {
        let Some(query) = self.query.as_ref() else {
            return self.families.to_vec();
        };
        let query = query.to_lowercase();
        self.families
            .iter()
            .filter(|family| family.to_lowercase().contains(&query))
            .cloned()
            .collect()
    }

    /// Filters the list by `query` and opens it on the first family left,
    /// at the top.
    fn filter(&mut self, query: SharedString) {
        self.query = Some(query);
        self.navigation.mark_open();
        self.navigation.keyboard = true;
        let visible = self.visible();
        self.navigation.active = visible.first().cloned();
        self.reveal(&visible, ScrollStrategy::Top);
    }

    /// Opens the list on the chosen family, or on the first, aligned to a
    /// whole row near the middle of the rows in view so neither edge clips a
    /// row in half.
    fn open_on_selected(&mut self, keyboard: bool) {
        let visible = self.visible();
        let options = options(&visible);
        let options: Vec<&ListboxOption> = options.iter().collect();
        let selected: Vec<SharedString> = self.selected.iter().cloned().collect();
        self.navigation.open_on(&options, &selected, keyboard);
        self.align_active(&visible);
    }

    /// Centre the active row using whole rows after opening or resizing.
    fn align_active(&self, visible: &[SharedString]) {
        if let Some(at) = self
            .navigation
            .active
            .as_ref()
            .and_then(|active| visible.iter().position(|f| f == active))
        {
            let top = at
                .saturating_sub((self.rows_in_view - 1) / 2)
                .min(visible.len().saturating_sub(self.rows_in_view));
            // VirtualList treats every non-Center strategy as Nearest, so
            // approaching `top` from past the end always aligns `top`'s upper
            // edge flush with the viewport top without the trailing-gap shift
            // of aligning from the bottom.
            self.scroll
                .set_offset(point(px(0.), px(-(visible.len() as f32 * 1000.))));
            self.scroll.scroll_to_item(top, ScrollStrategy::Top);
        }
    }

    /// Down, Up, Page Down and Page Up: open a closed list on the chosen
    /// family; move the keyboard `delta` rows through an open one.
    fn step(&mut self, delta: isize) {
        if !self.navigation.open {
            self.open_on_selected(true);
            return;
        }
        let visible = self.visible();
        let options = options(&visible);
        let options: Vec<&ListboxOption> = options.iter().collect();
        self.navigation.step(&options, delta);
        self.reveal(&visible, ScrollStrategy::Nearest);
    }

    /// Scrolls the virtual list to the active row.
    fn reveal(&self, visible: &[SharedString], strategy: ScrollStrategy) {
        let active = self.navigation.active.as_ref();
        if let Some(at) = active.and_then(|active| visible.iter().position(|f| f == active)) {
            self.scroll.scroll_to_item(at, strategy);
        }
    }

    fn reconcile_active(&mut self, visible: &[SharedString]) {
        if !self.navigation.open
            || self
                .navigation
                .active
                .as_ref()
                .is_some_and(|active| visible.contains(active))
        {
            return;
        }

        self.navigation.active = self
            .selected
            .as_ref()
            .filter(|family| visible.contains(family))
            .or_else(|| visible.first())
            .cloned();
        self.reveal(visible, ScrollStrategy::Nearest);
    }

    /// Does what was asked before this frame's families were known.
    fn catch_up(&mut self) {
        match self.pending.take() {
            Some(Pending::OpenOnSelected) if self.navigation.open => self.open_on_selected(false),
            Some(Pending::FirstMatch) if self.navigation.open => {
                let visible = self.visible();
                self.navigation.active = visible.first().cloned();
                self.reveal(&visible, ScrollStrategy::Top);
            }
            _ => {}
        }
    }

    fn close(&mut self) {
        self.navigation.close();
        self.navigation.active = None;
        self.query = None;
        self.written = None;
    }

    /// The virtual list's sizes for `count` rows of `height`.
    fn sizes(&mut self, count: usize, height: Pixels) -> Rc<Vec<Size<Pixels>>> {
        let stale =
            self.sizes.len() != count || self.sizes.first().is_some_and(|row| row.height != height);
        if stale {
            self.sizes = Rc::new(vec![size(px(0.), height); count]);
        }
        self.sizes.clone()
    }

    fn navigation(&mut self) -> &mut Navigation {
        &mut self.navigation
    }
}

/// What the state does again on the next frame: see
/// [`FontPickerState::pending`].
enum Pending {
    OpenOnSelected,
    FirstMatch,
}

impl Focusable for FontPickerState {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.read(cx).presentation().focus_handle().clone()
    }
}

/// A font picker: a text field with the application's font families to
/// choose from, filtered by what is typed, each name drawn in its own face.
///
/// The chosen family is controlled: it comes in through
/// [`selected_value`](Self::selected_value) and the picker reports the family picked
/// through [`on_change`](Self::on_change), without applying it. The text
/// field, whether the list is open and what has been typed are kept in the
/// [`FontPickerState`] the caller retains, which owns the field's focus (it
/// is [`Focusable`]):
///
/// ```ignore
/// let fonts = cx.new(|cx| FontPickerState::new(window, cx));
/// FontPicker::new("font", &fonts)
///     .families(["Inter", "Selawik"])
///     .selected_value(self.family.clone())
///     .on_change(cx.listener(|this, family: &SharedString, _, cx| {
///         this.family = family.clone();
///         cx.notify();
///     }))
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct FontPicker {
    id: ElementId,
    pub(crate) state: Entity<FontPickerState>,
    families: Rc<[SharedString]>,
    selected: Option<SharedString>,
    placeholder: Option<SharedString>,
    loading: bool,
    preview_in_field: bool,
    preview_in_list: bool,
    appearance: InputAppearance,
    size: Option<FluentSize>,
    invalid: bool,
    disabled: bool,
    accessibility_label: Option<SharedString>,
    on_change: Option<PickHandler>,
    min_width: Pixels,
    style: StyleRefinement,
}

impl FontPicker {
    /// A font picker with no families, over the state the caller retains.
    pub fn new(id: impl Into<ElementId>, state: &Entity<FontPickerState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            families: Rc::from(Vec::new()),
            selected: None,
            placeholder: None,
            loading: false,
            preview_in_field: false,
            preview_in_list: true,
            appearance: InputAppearance::default(),
            size: None,
            invalid: false,
            disabled: false,
            accessibility_label: None,
            on_change: None,
            min_width: FIELD_MIN_WIDTH,
            style: StyleRefinement::default(),
        }
    }

    /// The families to choose from, shown in the order given. Each name is
    /// also its row's element id, so it must be unique in the list.
    pub fn families(mut self, families: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.families = families.into_iter().map(Into::into).collect();
        self
    }

    /// How many families the picker was given.
    pub fn family_count(&self) -> usize {
        self.families.len()
    }

    /// The chosen family. The field shows it whether or not it is one of
    /// the families: a document may name a font this machine does not have.
    pub fn selected_value(mut self, family: impl Into<SharedString>) -> Self {
        self.selected = Some(family.into());
        self
    }

    /// The chosen family, as [`selected_value`](Self::selected_value) set it.
    pub fn selection(&self) -> Option<&SharedString> {
        self.selected.as_ref()
    }

    /// What the field shows while it is empty.
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    /// Says the application is still listing families: the open list says
    /// so while the supplied family list is empty.
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// Whether the picker says the families are still loading.
    pub fn is_loading(&self) -> bool {
        self.loading
    }

    /// Draws the field's text in the chosen family's face. Off by default:
    /// the field is in the theme's family, and the list is where a face is
    /// previewed.
    pub fn preview_in_field(mut self, preview: bool) -> Self {
        self.preview_in_field = preview;
        self
    }

    /// Draws each row's name in its own face. On by default; off draws every
    /// name in the theme's family, for a list of symbol fonts or of families
    /// the application has not loaded.
    pub fn preview_in_list(mut self, preview: bool) -> Self {
        self.preview_in_list = preview;
        self
    }

    /// The narrowest the control may be laid out: 250px unless set, as a
    /// Combobox is. A width set through [`Styled`] cannot go below it.
    pub fn with_min_width(mut self, width: Pixels) -> Self {
        self.min_width = width;
        self
    }

    /// The frame's surface treatment; the appearances are the text input's.
    pub fn with_appearance(mut self, appearance: InputAppearance) -> Self {
        self.appearance = appearance;
        self
    }

    /// The frame's surface treatment.
    pub fn appearance(&self) -> InputAppearance {
        self.appearance
    }

    /// Marks the choice as failing validation: see [`Input::invalid`](crate::Input::invalid).
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// Whether the choice is marked as failing validation.
    pub fn is_invalid(&self) -> bool {
        self.invalid
    }

    /// Shows the chosen family without letting it be typed in or changed.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether the font picker is disabled.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// The name assistive technology reads for the field and its list.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Reports the family that was picked. It does not apply it: give it
    /// back through [`selected_value`](Self::selected_value).
    pub fn on_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl Sizable for FontPicker {
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = Some(size);
        self
    }
}

impl Styled for FontPicker {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// The lengths of the open list, from the theme.
#[derive(Clone, Copy)]
struct ListMetrics {
    row: Pixels,
    gap: Pixels,
    padding: Pixels,
}

impl ListMetrics {
    /// The list's height for `rows` rows: at most [`ROWS_IN_VIEW`] of them,
    /// with the gaps between them and the padding round them.
    fn height(self, rows: usize) -> Pixels {
        let rows = rows.clamp(1, ROWS_IN_VIEW);
        self.padding * 2. + self.row * rows as f32 + self.gap * (rows - 1) as f32
    }
}

impl RenderOnce for FontPicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.fluent();
        let size = crate::size::resolve_control_size(self.size, cx);
        let look = FieldLook::new(self.appearance, self.invalid, theme);
        let metrics = FieldMetrics::new(size, theme);
        let text = TextRole::for_control(size).token(theme);
        let font_family = theme.font_family.clone();
        let font_features = theme.font_features.clone();
        let mut selection_color = theme.colors.brand_background;
        selection_color.a = 0.4;
        let surface = theme.colors.neutral_background_1;
        let option_metrics = crate::dropdown::OptionMetrics::new(size, cx);
        // VirtualList snaps each row and gap independently before adding
        // them up. The viewport and arrow steps must use the same pitch.
        let list_metrics = ListMetrics {
            row: window.pixel_snap(option_metrics.height(theme)),
            gap: window.pixel_snap(option_metrics.gap),
            padding: window.pixel_snap(theme.spacing.horizontal.xs),
        };

        let disabled = self.disabled;
        let field_text = self.selected.clone().unwrap_or_default();
        let placeholder = self.placeholder.clone().unwrap_or_default();

        // Bring the state up to this frame: its families, the chosen one,
        // and the field's text and placeholder while nothing is being typed.
        // Neither write notifies a field that already holds them.
        let state = self.state.clone();
        let input = state.read(cx).input.clone();
        let room = window.pixel_snap(window.viewport_size().height - theme.spacing.vertical.s * 2.);
        let (write, visible, sizes, arrows) = state.update(cx, |state, _| {
            state.families = self.families.clone();
            state.selected = self.selected.clone();
            if disabled {
                state.close();
                state.pending = None;
            }
            let write = state.query.is_none() && state.written.as_ref() != Some(&field_text);
            if write {
                state.written = Some(field_text.clone());
            }
            state.catch_up();
            let visible = state.visible();
            state.reconcile_active(&visible);
            // The scroll handle retains a pixel offset across frames. Once
            // the rows change height, or the gap between them does, that
            // offset can hide the active family.
            let pitch = list_metrics.row + list_metrics.gap;
            let has_changed = state
                .pitch
                .replace(pitch)
                .is_some_and(|before| before != pitch);
            let height = |rows| window.pixel_snap(list_metrics.height(rows));
            let arrows = crate::popup_scroll::PopupScroll::uniform(
                &state.scroll,
                room,
                pitch,
                list_metrics.padding,
                visible.len() > ROWS_IN_VIEW || height(visible.len()) > room,
            );
            let rows = (1..=ROWS_IN_VIEW)
                .rfind(|&rows| height(rows) <= arrows.whole_rows_room())
                .unwrap_or(1);
            let resized = std::mem::replace(&mut state.rows_in_view, rows) != rows;
            if state.navigation.open && (has_changed || resized) {
                state.align_active(&visible);
            }
            let sizes = state.sizes(visible.len(), list_metrics.row);
            (write, visible, sizes, arrows)
        });
        input.update(cx, |input, cx| {
            if write && input.value() != field_text {
                input.set_value(field_text.clone(), window, cx);
            }
            if input.presentation().placeholder() != &placeholder {
                input.set_placeholder(placeholder.clone(), window, cx);
            }
        });

        if disabled && state.read(cx).navigation.open {
            state.update(cx, |state, _| state.close());
        }
        let (focus, open, active, keyboard, scroll, trigger) = {
            let state = state.read(cx);
            let navigation = &state.navigation;
            (
                state.focus_handle(cx),
                navigation.open && !disabled,
                navigation.active.clone(),
                navigation.keyboard,
                state.scroll.clone(),
                navigation.trigger,
            )
        };
        let focused = !disabled && focus.is_focused(window);

        let weak_state = state.downgrade();

        // Picks a family: ends the query, closes the list and reports it.
        let pick: PickHandler = Rc::new({
            let state = weak_state.clone();
            let on_change = self.on_change.clone();
            let focus = focus.clone();
            move |family, window, cx| {
                let Some(strong) = state.upgrade() else {
                    return;
                };
                if !strong.read(cx).families.contains(family) {
                    return;
                }
                strong.update(cx, |state, cx| {
                    state.close();
                    cx.notify();
                });
                if let Some(on_change) = on_change.as_ref() {
                    on_change(family, window, cx);
                }
                focus.focus(window, cx);
            }
        });
        let toggle = {
            let state = weak_state.clone();
            let focus = focus.clone();
            move |window: &mut Window, cx: &mut App| {
                let _ = state.update(cx, |state, cx| {
                    if state.navigation.open {
                        state.close();
                    } else {
                        state.open_on_selected(false);
                    }
                    cx.notify();
                });
                focus.focus(window, cx);
            }
        };

        // The editor's colours and accessibility, from the frame's state, as
        // Combobox sets them: `set_editor_style` does not notify.
        let foreground = if disabled {
            look.disabled_foreground
        } else {
            look.foreground
        };
        let group: SharedString = format!("fluent-fontpicker-{}", state.entity_id()).into();
        let pointer = Hover::of(self.id.clone(), window);
        let (sides, bottom) = look.overlays(disabled, focused, pointer.is_on(), &group);
        input.update(cx, |input, _| {
            input.set_editor_style(InputEditorStyle {
                foreground,
                muted_foreground: if disabled {
                    look.disabled_foreground
                } else {
                    look.placeholder
                },
                background: surface,
                border: look.rest.sides,
                selection: selection_color,
                caret: look.foreground,
                ..Default::default()
            });
            input.set_accessibility(
                InputAccessibility::new(Some(Role::EditableComboBox))
                    .with_label(self.accessibility_label.clone())
                    .with_placeholder(Some(placeholder.clone()).filter(|p| !p.is_empty()))
                    .with_expanded(Some(open)),
            );
        });
        let text_align = crate::input::sync_text_align(&self.id, &self.style, &input, window, cx);

        let icon_color = if disabled {
            look.disabled_foreground
        } else {
            look.icon
        };
        let field_height = metrics.height - look.side_stroke() - look.stroke_thin;
        let preview_face = self
            .selected
            .clone()
            .filter(|family| self.preview_in_field && !family.is_empty());
        let field = div()
            .id(part::INPUT)
            .test_support()
            .flex_1()
            .min_w_0()
            .h(field_height)
            .flex_row_dir(cx)
            .items_start()
            // The line centred with any odd pixel above it, as Combobox's.
            .pt(((field_height - text.line_height) / 2.).ceil())
            .ps(metrics.start, cx)
            .when_some(preview_face, |field, family| {
                field
                    .font_family(family)
                    .font_features(FontFeatures::default())
            })
            .map(|field| {
                if disabled {
                    // Base's editor is a tab stop whether or not it is
                    // disabled: a disabled field is its text alone.
                    let shown = if field_text.is_empty() {
                        placeholder.clone()
                    } else {
                        field_text.clone()
                    };
                    field.cursor_not_allowed().child(
                        div()
                            .whitespace_nowrap()
                            .overflow_hidden()
                            // A hint ends in an ellipsis, a value is cut.
                            .when(field_text.is_empty(), |line| line.text_ellipsis())
                            .when_some(text_align, |this, align| {
                                crate::input::apply_text_align(this.w_full(), align)
                            })
                            .text_color(look.disabled_foreground)
                            .child(shown),
                    )
                } else {
                    let state = weak_state.clone();
                    field
                        .cursor_text()
                        // A press in the field opens the list; the editor
                        // still places the caret.
                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                            let _ = state.update(cx, |state, cx| {
                                if !state.navigation.open {
                                    state.open_on_selected(false);
                                    cx.notify();
                                }
                            });
                        })
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(gpui_kit::base::input::Input::new(&input)),
                        )
                }
            });

        let chevron = svg()
            .path(IconName::ChevronDown.path())
            .id(part::EXPAND_ICON)
            .test_support()
            .flex_none()
            .size(metrics.icon)
            .ms(metrics.icon_margin, cx)
            .text_color(icon_color)
            .when(!disabled, |icon| {
                icon.cursor_pointer()
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        // The press is the chevron's, not the field's.
                        cx.stop_propagation();
                        window.prevent_default();
                        toggle(window, cx);
                    })
            });

        let composing = !disabled && input.read(cx).is_composing();
        let eligible =
            !disabled && focused && trigger.is_some() && !composing && in_foreground(window, cx);
        let active_descriptor = active.as_ref().and_then(|active_key| {
            visible
                .iter()
                .enumerate()
                .find(|(_, family)| *family == active_key)
                .map(|(index, family)| OptionDescriptor {
                    key: family,
                    name: family.as_ref(),
                    position: index + 1,
                    count: visible.len(),
                    selected: self.selected.as_ref() == Some(family),
                    disabled: false,
                })
        });
        let status_message = state.update(cx, |state, cx| {
            state.navigation.resolve_announcement(
                TextOverrides::current(cx),
                eligible,
                active_descriptor,
            )
        });
        let status = polite_status_anchor(
            PoliteStatusSpec {
                key: state.entity_id(),
                element_id: option_status_id(state.entity_id()),
                owner_layer: crate::layer::current(),
                focus: Some(focus.clone()),
                is_open: Rc::new({
                    let weak = weak_state.clone();
                    move |cx| weak.upgrade().is_some_and(|s| s.read(cx).navigation.open)
                }),
                keep_node: Rc::new({
                    let weak = weak_state.clone();
                    move |_| weak.upgrade().is_some()
                }),
                message: status_message,
            },
            window,
            cx,
        );

        let (trigger_hitbox, painted_opening) = {
            let nav = &state.read(cx).navigation;
            (nav.trigger_hitbox.clone(), nav.opening)
        };
        *trigger_hitbox.borrow_mut() = None;
        let list = trigger.filter(|_| open).map(|trigger| {
            let rows = List {
                metrics: option_metrics,
                owner: ElementId::View(state.entity_id()),
                truncate_labels: true,
                items: Vec::new(),
                selected: self.selected.iter().cloned().collect(),
                multiselect: false,
                active: active.clone(),
                keyboard,
                label: None,
                scroll: ListScroll::default(),
                width: trigger.size.width,
                trigger_hitbox,
                is_open: Rc::new({
                    let weak = weak_state.clone();
                    move |cx| {
                        weak.upgrade().is_some_and(|state| {
                            state.read(cx).navigation.is_opening_live(painted_opening)
                        })
                    }
                }),
                on_pick: pick.clone(),
                on_dismiss: Rc::new({
                    let weak = weak_state.clone();
                    move |_, cx| {
                        let _ = weak.update(cx, |state, cx| {
                            state.close();
                            cx.notify();
                        });
                    }
                }),
            };
            let body = if visible.is_empty() {
                let loading = self.loading && self.families.is_empty();
                Body::Message {
                    message: if loading {
                        TextOverrides::current(cx).label(Msg::LoadingFonts, LOADING)
                    } else {
                        TextOverrides::current(cx).label(Msg::NoMatchingFonts, NO_MATCH)
                    },
                    loading,
                }
            } else {
                Body::Rows {
                    height: list_metrics.height(visible.len().min(state.read(cx).rows_in_view)),
                    families: Rc::new(visible),
                    sizes,
                    arrows,
                    scroll,
                    preview: self.preview_in_list,
                    host: window.use_keyed_state(self.id.clone(), cx, |_, _| RowHost),
                }
            };
            let surface = Surface {
                rows,
                body,
                metrics: list_metrics,
                label: self.accessibility_label.clone(),
            };
            hang_below(trigger, surface.render(trigger, window, cx), window, cx)
        });

        let frame_style = FrameStyle {
            min_width: self.min_width,
            start: look.side_stroke(),
            end: look.side_stroke() + metrics.end,
            top: look.side_stroke(),
            bottom: look.stroke_thin,
            gap: metrics.gap,
            radius: look.radius,
            background: if disabled {
                look.disabled_background
            } else {
                look.background
            },
            foreground,
            text,
            font_family,
            font_features,
        };

        let frame = if disabled {
            // The field is out of the tree, so the frame is a disabled
            // Select that says what the field would have said.
            frame_style
                .apply(Select::new(self.id), cx)
                .disabled(true)
                .when_some(self.accessibility_label.clone(), |this, label| {
                    this.accessibility_label(label)
                })
                .when(!field_text.is_empty(), |this| {
                    this.accessibility_value(field_text.clone())
                })
                .child(field)
                .child(chevron)
                .children(sides)
                .child(bottom)
                .child(status)
                .into_any_element()
        } else {
            frame_style
                .apply(BaseCombobox::new(self.id), cx)
                .open(open)
                .content_focus_handle(&focus)
                .when_some(self.accessibility_label.clone(), |this, label| {
                    this.accessibility_label(label)
                })
                .when(!field_text.is_empty(), |this| {
                    this.accessibility_value(field_text.clone())
                })
                .on_open_change({
                    let state = weak_state.clone();
                    move |open, _, cx| {
                        let _ = state.update(cx, |state, cx| {
                            if open {
                                state.open_on_selected(true);
                            } else {
                                state.close();
                            }
                            cx.notify();
                        });
                    }
                })
                .on_confirm({
                    let state = weak_state.clone();
                    let pick = pick.clone();
                    move |window, cx| {
                        let Some(strong) = state.upgrade() else {
                            return;
                        };
                        let active = strong.read(cx).navigation.active.clone();
                        match active {
                            Some(family) => pick(&family, window, cx),
                            None => strong.update(cx, |state, cx| {
                                state.close();
                                cx.notify();
                            }),
                        }
                    }
                })
                .child(field)
                .child(chevron)
                .children(sides)
                .child(bottom)
                .child(measure(&self.state, FontPickerState::navigation))
                .child(status)
                .children(list)
                .into_any_element()
        };

        let root = div()
            .id(part::TRIGGER)
            .test_support()
            .group(group)
            .when(disabled, |this| this.key_context(CONTEXT))
            .flex()
            .when(!disabled, |this| {
                let this = crate::row::guard_composing(this, &input, &[CONTEXT], window, cx);
                let this = crate::row::guard_composing_confirm(this, &input);
                // The editor keeps the arrows and the page keys for its caret
                // and goes no further, so they are taken before it.
                let step = |delta: isize| {
                    let state = weak_state.clone();
                    move |cx: &mut App| {
                        let _ = state.update(cx, |state, cx| {
                            state.step(delta);
                            cx.notify();
                        });
                        cx.stop_propagation();
                    }
                };
                let page = ROWS_IN_VIEW as isize;
                let (up, down) = (step(-1), step(1));
                let (page_up, page_down) = (step(-page), step(page));
                let open_list = weak_state.clone();
                let close_list = weak_state.clone();
                let open_input = input.clone();
                let close_input = input.clone();
                this.capture_action(move |_: &MoveUp, _, cx| up(cx))
                    .capture_action(move |_: &MoveDown, _, cx| down(cx))
                    .capture_action(move |_: &MovePageUp, _, cx| page_up(cx))
                    .capture_action(move |_: &MovePageDown, _, cx| page_down(cx))
                    .on_action(move |_: &OpenFontList, _, cx| {
                        if open_input.read(cx).is_composing() {
                            return;
                        }
                        let _ = open_list.update(cx, |state, cx| {
                            if !state.navigation.open {
                                state.open_on_selected(true);
                                cx.notify();
                            }
                        });
                    })
                    .on_action(move |_: &CloseFontList, _, cx| {
                        if close_input.read(cx).is_composing() {
                            return;
                        }
                        let _ = close_list.update(cx, |state, cx| {
                            state.close();
                            cx.notify();
                        });
                    })
            })
            .child(frame)
            .refine_style(&self.style);
        pointer.track(root)
    }
}

/// What the open list holds.
enum Body {
    /// The families the query leaves, in a virtual list.
    Rows {
        height: Pixels,
        families: Rc<Vec<SharedString>>,
        sizes: Rc<Vec<Size<Pixels>>>,
        arrows: crate::popup_scroll::PopupScroll,
        scroll: VirtualListScrollHandle,
        /// Whether each name is drawn in its own face.
        preview: bool,
        /// The view the virtual list renders its rows through.
        host: Entity<RowHost>,
    },
    /// A line in place of rows.
    Message {
        message: SharedString,
        loading: bool,
    },
}

/// The open list: Dropdown's surface, holding Dropdown's options in a
/// virtual list, or a message.
struct Surface {
    /// The option list's settings, which draw each row as Dropdown's.
    rows: List,
    body: Body,
    metrics: ListMetrics,
    label: Option<SharedString>,
}

/// Draws the caption and exposes one polite live node for its text.
struct MessageStatus {
    message: SharedString,
    text: AnyElement,
}

impl Element for MessageStatus {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(MESSAGE_STATUS.into())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.text.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.text.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.text.paint(window, cx);
    }

    fn a11y_role(&self) -> Option<Role> {
        Some(Role::Status)
    }

    fn write_a11y_info(&self, node: &mut accesskit::Node) {
        node.set_live(accesskit::Live::Polite);
        node.set_label(self.message.to_string());
        node.set_value(self.message.to_string());
    }
}

impl Surface {
    fn render(self, trigger: Bounds<Pixels>, window: &Window, cx: &App) -> AnyElement {
        let theme = cx.fluent();
        let c = &theme.colors;
        let radius = theme.radius.medium;
        let metrics = self.metrics;
        let trigger_hitbox = self.rows.trigger_hitbox.clone();
        let is_open = self.rows.is_open.clone();
        let dismiss = self.rows.on_dismiss.clone();
        let body = match self.body {
            Body::Rows {
                height,
                families,
                sizes,
                arrows,
                scroll,
                preview,
                host,
            } => {
                let count = families.len();
                // Where rows touch, the ring is drawn with the last one, over
                // the row after its own and under the scrollbar.
                let mut rows = self.rows;
                let has_ring_on_top = rows.keyboard && metrics.gap == Pixels::ZERO;
                let ring_on = rows.active.clone().filter(|_| has_ring_on_top);
                rows.keyboard &= !has_ring_on_top;
                // Split the 4px list padding equally: 2px inside the virtual
                // list gives the 2px keyboard focus ring room on all four sides
                // without clipping, while 2px on the wrapper keeps scrolled
                // rows clear of the popup border. Where the inter-row gap is
                // also 2px, adjacent off-screen rows sit cleanly outside the
                // clip when aligned to whole rows. The rows of a compact
                // application touch, and show the 2px of padding next to them.
                let ring_room = window.pixel_snap(theme.stroke.thick);
                let outer_pad = metrics.padding - ring_room;
                let list = VirtualList::vertical(part::ROWS, host, sizes, &scroll, {
                    move |_, range, window, cx| {
                        let theme = cx.fluent();
                        let last = range.end.min(count).saturating_sub(1);
                        let mut ring = ring_on.as_ref().and_then(|active| {
                            let at = range.clone().find(|at| families.get(*at) == Some(active))?;
                            let row = metrics.row;
                            let up = row * (last - at) as f32;
                            let ring = crate::dropdown::option_ring(window, theme);
                            Some(
                                div()
                                    .absolute()
                                    .left_0()
                                    .top(-up)
                                    .w_full()
                                    .h(row)
                                    .child(ring),
                            )
                        });
                        range
                            .filter_map(|at| {
                                let family = families.get(at)?;
                                let option = ListboxOption::new(family.clone(), family.clone());
                                let row = rows.option(&option, at + 1, count, theme, window, cx);
                                // The row is Dropdown's option; around it,
                                // the face its name is drawn in.
                                Some(
                                    div()
                                        .w_full()
                                        .flex()
                                        .flex_col()
                                        .when(preview, |this| {
                                            this.font_family(family.clone())
                                                .font_features(FontFeatures::default())
                                        })
                                        .child(row)
                                        .children(ring.take_if(|_| at == last)),
                                )
                            })
                            .collect::<Vec<_>>()
                    }
                })
                .gap(metrics.gap)
                .p(ring_room);
                let viewport = div()
                    .id("listbox-rows")
                    .test_support()
                    .role(Role::ListBox)
                    .when_some(self.label, |this, label| this.aria_label(label))
                    // The rows out of view are not built, so only the list
                    // knows how many there are.
                    .aria_size_of_set(count)
                    .h(height.min(arrows.whole_rows_room()))
                    .p(outer_pad)
                    .child(list);
                arrows.surround(div(), viewport).into_any_element()
            }
            // The empty popup contains a polite status instead of a listbox.
            Body::Message { message, loading } => {
                let status = MessageStatus {
                    message: message.clone(),
                    text: Text::new(message.clone())
                        .with_id("text")
                        .presentational(true)
                        .with_role(TextRole::Caption1)
                        .with_color(c.neutral_foreground_3)
                        .into_any_element(),
                };
                div()
                    .id("listbox-message")
                    .p(metrics.padding)
                    .child(
                        div()
                            .id(part::MESSAGE)
                            .test_support()
                            .flex_row_dir(cx)
                            .items_center()
                            .gap(theme.spacing.horizontal.s)
                            .px(theme.spacing.horizontal.s)
                            .py(theme.spacing.vertical.s)
                            .when(loading, |this| {
                                this.child(
                                    Spinner::new("fontpicker-loading-spinner")
                                        .with_spinner_size(SpinnerSize::ExtraTiny)
                                        .accessibility_label(message),
                                )
                            })
                            .child(status),
                    )
                    .into_any_element()
            }
        };

        div()
            .id(part::LISTBOX)
            .test_support()
            .relative()
            .w(trigger.size.width)
            .min_w(LISTBOX_MIN_WIDTH)
            .rounded(radius)
            .bg(c.neutral_background_1)
            .shadow(theme.shadows.shadow_16.clone())
            .font_family(theme.font_family.clone())
            .font_features(theme.font_features.clone())
            // A press anywhere outside the list closes it (a primary press on
            // the trigger toggles or focuses it; a middle or secondary press on
            // the trigger closes it and passes through). Primary and middle
            // outside presses are consumed once unless they land in another
            // open popup; a secondary press always passes through so a context
            // menu can open in one press.
            .child(crate::menu::light_dismiss_popup(
                px(0.),
                trigger_hitbox,
                move |cx| is_open(cx),
                move |window, cx| dismiss(window, cx),
            ))
            .child(body)
            // Dropdown's outline: the transparent stroke, which only high
            // contrast paints, outside the corners.
            .child(crate::focus::outline(
                window,
                px(0.),
                theme.stroke.thin,
                c.transparent_stroke,
                radius + theme.stroke.thin,
            ))
            .into_any_element()
    }
}

/// How the field's frame is laid out and painted, for either element it is
/// built on: Combobox's, with the same tokens.
struct FrameStyle {
    min_width: Pixels,
    start: Pixels,
    end: Pixels,
    top: Pixels,
    bottom: Pixels,
    gap: Pixels,
    radius: Pixels,
    background: Hsla,
    foreground: Hsla,
    text: TextStyleToken,
    font_family: SharedString,
    font_features: FontFeatures,
}

impl FrameStyle {
    fn apply<S: Styled>(self, frame: S, cx: &App) -> S {
        frame
            .relative()
            .flex_row_dir(cx)
            .items_center()
            .flex_1()
            .min_w(self.min_width)
            .pt(self.top)
            .ps(self.start, cx)
            .pe(self.end, cx)
            .pb(self.bottom)
            .gap(self.gap)
            .rounded(self.radius)
            .bg(self.background)
            .text_color(self.foreground)
            .text_size(self.text.size)
            .line_height(self.text.line_height)
            .font_family(self.font_family)
            .font_features(self.font_features)
    }
}
