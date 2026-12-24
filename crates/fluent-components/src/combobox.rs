//! Combobox: a text field that opens a list of options, filtered by what is
//! typed.
//!
//! Base's [`Combobox`](BaseCombobox) is the frame's behaviour: its combobox
//! role and expanded state, Enter choosing the active option and Escape
//! closing the list, with focus left in the text field throughout. Base's
//! editor is the field. The list is Dropdown's (`crate::dropdown`): the same
//! options, groups, check marks, active option and ring. What is written
//! here is what a typed query adds: filtering the list, opening it as the
//! user types, putting the chosen option's text in the field, and Up and
//! Down, which the editor would otherwise keep for its caret.

use std::rc::Rc;

use fluent_assets::IconName;
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::input::{
    InputAccessibility, InputEditorStyle, InputEvent, InputState, MoveDown, MoveUp,
};
use gpui_kit::base::{
    Combobox as BaseCombobox, LogicalStyledExt as _, Select, StyledExt as _, TestSupportExt as _,
};
use gpui_kit::{
    App, AppContext as _, ClickEvent, Context, ElementId, Entity, FocusHandle, Focusable,
    FontFeatures, Hsla, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _,
    Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _, StyleRefinement,
    Styled, Subscription, Window, div, prelude::FluentBuilder as _, px, svg,
};

use crate::dropdown::{
    ChangeHandler, FIELD_MIN_WIDTH, FieldLook, FieldMetrics, Item, LIST_CONTEXT, List,
    ListboxGroup, ListboxOption, Navigation, OptionDescriptor, PickHandler, filtered, flat,
    in_foreground, measure, next_selection, option_status_id,
};
use crate::icon::{IconSlot, dismiss_icon};
use crate::input::InputAppearance;
use crate::live_status::{PoliteStatusSpec, polite_status_anchor};
use crate::pointer::Hover;
use crate::{BuiltinText as Msg, TextOverrides};
use crate::{FluentSize, Icon, Sizable, TextRole};
use fluent_tokens::TextStyleToken;

/// The element ids of a combobox's parts.
///
/// The list's parts are Dropdown's, under the same ids.
pub mod part {
    pub use crate::dropdown::part::{CHECK_ICON, GROUP_LABEL, LISTBOX, TRIGGER};

    /// The text field, from the frame's stroke to the chevron: its padding
    /// box, as the reference's `input` is.
    pub const INPUT: &str = "input";
    /// The chevron. In a clearable combobox with a value it is kept, a pixel
    /// square and out of sight, as Fluent keeps it.
    pub const EXPAND_ICON: &str = "expandIcon";
    /// The button that clears the selection.
    pub const CLEAR_ICON: &str = "clearIcon";
}

/// What a combobox keeps between frames: its text field, whether its list
/// is open, the option the keyboard is on, and what has been typed. The
/// selection is not here: it is the caller's, given to [`Combobox`] each
/// frame.
pub struct ComboboxState {
    input: Entity<InputState>,
    pub(crate) navigation: Navigation,
    /// What the user has typed since the field last showed the selection,
    /// which the list is filtered by. `None` shows every option.
    query: Option<SharedString>,
    /// The text the combobox last put in the field. The field is written
    /// again only when the selection's text is something else, or the list
    /// has closed: a frame drawn between a keystroke and the field's report
    /// of it must not take the keystroke back.
    written: Option<SharedString>,
    /// The options of the last frame, for the field's events to search.
    options: Vec<ListboxOption>,
    _subscriptions: Vec<Subscription>,
}

impl ComboboxState {
    /// The state of a closed combobox with an empty field.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx));
        let events = cx.subscribe(&input, |this, input, event: &InputEvent, cx| match event {
            // Typing filters the list and opens it on the first option left.
            InputEvent::Change => {
                if crate::row::is_unmarking_on_escape(input.entity_id(), cx) {
                    return;
                }
                let text = input.read(cx).value();
                let composing = input.read(cx).is_composing();
                this.query = Some(text);
                this.navigation.mark_open();
                this.navigation.keyboard = true;
                this.navigation.scroll.reset();
                this.navigation.active = this
                    .visible_options()
                    .first()
                    .map(|option| option.value().clone());
                if composing {
                    this.navigation.mute_announcement();
                } else {
                    this.navigation.bump_announcement();
                }
                cx.notify();
            }
            // Leaving the field closes the list and puts the selection back.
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
            options: Vec::new(),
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

    /// Opens or closes the list. Closing it puts the selection's text back
    /// in the field.
    pub fn set_open(&mut self, open: bool, cx: &mut Context<Self>) {
        if open {
            self.navigation.mark_open();
        } else {
            self.close();
        }
        cx.notify();
    }

    /// The value of the option the keyboard is on.
    pub fn active(&self) -> Option<&SharedString> {
        self.navigation.active.as_ref()
    }

    /// What has been typed since the field last showed the selection.
    pub fn query(&self) -> Option<&SharedString> {
        self.query.as_ref()
    }

    fn close(&mut self) {
        self.navigation.close();
        self.end_query();
    }

    /// Ends the query: the field shows the selection again.
    fn end_query(&mut self) {
        self.query = None;
        self.written = None;
    }

    /// The options the query leaves, in the keyboard's order.
    fn visible_options(&self) -> Vec<ListboxOption> {
        self.options
            .iter()
            .filter(|option| matches_query(option, self.query.as_ref()))
            .cloned()
            .collect()
    }

    fn navigation(&mut self) -> &mut Navigation {
        &mut self.navigation
    }
}

impl Focusable for ComboboxState {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.read(cx).presentation().focus_handle().clone()
    }
}

/// Whether an option survives a query: its text contains it, ignoring case.
fn matches_query(option: &ListboxOption, query: Option<&SharedString>) -> bool {
    query.is_none_or(|query| option.text().to_lowercase().contains(&query.to_lowercase()))
}

/// A Fluent 2 combobox: a text field with a list of options to choose from,
/// filtered by what is typed.
///
/// The selection is controlled, as [`Dropdown`](crate::Dropdown)'s is: it
/// comes in through [`selected_values`](Self::selected_values) and is
/// reported through [`on_change`](Self::on_change) or
/// [`on_select`](Self::on_select). The text field and whether the list is
/// open are kept in the [`ComboboxState`] the caller retains, which owns the
/// field's focus (it is [`Focusable`]).
///
/// Unsized, it is as wide as Fluent's minimum, 250px; give it a width for
/// more room.
#[derive(IntoElement)]
#[must_use]
pub struct Combobox {
    id: ElementId,
    pub(crate) state: Entity<ComboboxState>,
    items: Vec<Item>,
    selected: Vec<SharedString>,
    placeholder: Option<SharedString>,
    multiselect: bool,
    clearable: bool,
    appearance: InputAppearance,
    size: Option<FluentSize>,
    listbox_size: Option<FluentSize>,
    invalid: bool,
    disabled: bool,
    accessibility_label: Option<SharedString>,
    on_change: Option<ChangeHandler>,
    on_select: Option<PickHandler>,
    min_width: Pixels,
    style: StyleRefinement,
}

impl Combobox {
    /// A combobox with no options, over the state the caller retains.
    pub fn new(id: impl Into<ElementId>, state: &Entity<ComboboxState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            items: Vec::new(),
            selected: Vec::new(),
            placeholder: None,
            multiselect: false,
            clearable: false,
            appearance: InputAppearance::default(),
            size: None,
            listbox_size: None,
            invalid: false,
            disabled: false,
            accessibility_label: None,
            on_change: None,
            on_select: None,
            min_width: FIELD_MIN_WIDTH,
            style: StyleRefinement::default(),
        }
    }

    /// Adds an option to the list.
    pub fn option(mut self, option: ListboxOption) -> Self {
        self.items.push(Item::Option(option));
        self
    }

    /// Adds several options to the list.
    pub fn options(mut self, options: impl IntoIterator<Item = ListboxOption>) -> Self {
        self.items.extend(options.into_iter().map(Item::Option));
        self
    }

    /// Adds a labelled group of options to the list.
    pub fn group(mut self, group: ListboxGroup) -> Self {
        self.items.push(Item::Group(group));
        self
    }

    /// The values of the chosen options: one, or several in a multiselect
    /// combobox.
    pub fn selected_values(
        mut self,
        values: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        self.selected = values.into_iter().map(Into::into).collect();
        self
    }

    /// The values of the chosen options, as
    /// [`selected_values`](Self::selected_values) set them.
    pub fn selection(&self) -> &[SharedString] {
        &self.selected
    }

    /// What the field shows while it is empty.
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    /// The narrowest the control may be laid out. It is 250px unless set,
    /// which is Fluent's own minimum for a field; a toolbar or a narrow panel
    /// that has less room than that passes a smaller one.
    ///
    /// A width set through [`Styled`] lands on the control's outer box and
    /// cannot go below this minimum, so this is the only way to a narrower
    /// combobox.
    pub fn with_min_width(mut self, width: Pixels) -> Self {
        self.min_width = width;
        self
    }

    /// Override the option and group row size independently of the field.
    /// Small uses 24px rows. Medium and large use the standard 32px rows.
    /// The gap between them goes with it: 2px, but none between the small rows
    /// of a compact application.
    pub fn with_listbox_size(mut self, size: FluentSize) -> Self {
        self.listbox_size = Some(size);
        self
    }

    /// Lets several options be chosen, each with a checkbox. The field is
    /// then only for typing a query, and the list stays open as options are
    /// chosen.
    pub fn multiselect(mut self, multiselect: bool) -> Self {
        self.multiselect = multiselect;
        self
    }

    /// Whether several options can be chosen.
    pub fn is_multiselect(&self) -> bool {
        self.multiselect
    }

    /// Puts a button that clears the selection after the field while
    /// something is chosen.
    pub fn clearable(mut self, clearable: bool) -> Self {
        self.clearable = clearable;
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

    /// Marks the selection as failing validation: see [`Input::invalid`](crate::Input::invalid).
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// Whether the selection is marked as failing validation.
    pub fn is_invalid(&self) -> bool {
        self.invalid
    }

    /// Shows the combobox without letting it be typed in or opened.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether the combobox is disabled.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// The name assistive technology reads for the field and its list.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Reports the selection the combobox would like next: every chosen
    /// value, or none when the selection is cleared. It does not apply it:
    /// give it back through [`selected_values`](Self::selected_values).
    pub fn on_change(
        mut self,
        handler: impl Fn(&[SharedString], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Reports the value of the option that was chosen, for a combobox
    /// where one option is chosen at a time: the caller need not unpack a
    /// set of one. It is not called in a multiselect combobox, nor when the
    /// selection is cleared; [`on_change`](Self::on_change) reports those.
    /// Both may be set, and `on_change` is called first.
    pub fn on_select(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }
}

impl Sizable for Combobox {
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = Some(size);
        self
    }
}

impl Styled for Combobox {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Combobox {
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

        let disabled = self.disabled;
        let multiselect = self.multiselect;
        let options: Vec<ListboxOption> = flat(&self.items).into_iter().cloned().collect();
        let chosen_text: SharedString = options
            .iter()
            .filter(|option| self.selected.contains(option.value()))
            .map(|option| option.text().as_ref())
            .collect::<Vec<_>>()
            .join(", ")
            .into();
        // A single-select field shows the chosen option; a multiselect one
        // is only for the query.
        let field_text: SharedString = if multiselect {
            SharedString::default()
        } else {
            chosen_text.clone()
        };
        let placeholder = self.placeholder.clone().unwrap_or_default();

        // Bring the state up to this frame: its options, and the field's
        // text and placeholder while nothing is being typed. Neither write
        // notifies a field that already holds them.
        let state = self.state.clone();
        let input = state.read(cx).input.clone();
        let (querying, write) = state.update(cx, |state, _| {
            state.options = options.clone();
            let write = state.query.is_none() && state.written.as_ref() != Some(&field_text);
            if write {
                state.written = Some(field_text.clone());
            }
            (state.query.clone(), write)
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
                navigation.scroll.clone(),
                navigation.trigger,
            )
        };
        let focused = !disabled && focus.is_focused(window);
        let shown_items = filtered(&self.items, |option| {
            matches_query(option, querying.as_ref())
        });
        let shown_options: Rc<Vec<ListboxOption>> =
            Rc::new(flat(&shown_items).into_iter().cloned().collect());

        let has_value = !self.selected.is_empty();
        let show_clear = self.clearable && has_value && !disabled;
        let selected = Rc::new(self.selected.clone());
        let on_change = self.on_change.clone();
        let on_select = self.on_select.clone();

        let weak_state = state.downgrade();

        // Chooses an option: replaces or toggles it in the selection, ends
        // the query, and closes a single-select list.
        let pick: PickHandler = Rc::new({
            let state = weak_state.clone();
            let selected = selected.clone();
            let options = options.clone();
            let on_change = on_change.clone();
            let on_select = on_select.clone();
            let focus = focus.clone();
            move |value, window, cx| {
                let Some(option) = options.iter().find(|option| option.value() == value) else {
                    return;
                };
                if option.is_disabled() {
                    return;
                }
                if state
                    .update(cx, |state, cx| {
                        state.navigation.active = Some(value.clone());
                        state.navigation.mute_announcement();
                        state.end_query();
                        if !multiselect {
                            state.navigation.close();
                        }
                        cx.notify();
                    })
                    .is_err()
                {
                    return;
                }
                if let Some(on_change) = on_change.as_ref() {
                    on_change(&next_selection(&selected, value, multiselect), window, cx);
                }
                if !multiselect && let Some(on_select) = on_select.as_ref() {
                    on_select(value, window, cx);
                }
                focus.focus(window, cx);
            }
        });

        let toggle = {
            let state = weak_state.clone();
            let selected = selected.clone();
            let options = shown_options.clone();
            let focus = focus.clone();
            move |window: &mut Window, cx: &mut App| {
                let options: Vec<&ListboxOption> = options.iter().collect();
                let _ = state.update(cx, |state, cx| {
                    if state.navigation.open {
                        state.close();
                    } else {
                        state.navigation.open_on(&options, &selected, false);
                    }
                    cx.notify();
                });
                focus.focus(window, cx);
            }
        };

        // The editor's colours, from the frame's state. Base paints the
        // placeholder, the selection and the caret; `set_editor_style` does
        // not notify, so this is safe during render.
        let foreground = if disabled {
            look.disabled_foreground
        } else {
            look.foreground
        };
        let group: SharedString = format!("fluent-combobox-{}", self.state.entity_id()).into();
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
            // The field is the element focus is in, so it is the combobox a
            // screen reader is on: it carries the name, the text and whether
            // the list is expanded.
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
        let field = div()
            .id(part::INPUT)
            .test_support()
            .flex_1()
            .min_w_0()
            .h(field_height)
            .flex_row_dir(cx)
            .items_start()
            // The line, centred in the field with any odd pixel above it:
            // where a browser puts a text field's line, and not where GPUI's
            // centring would, which gives the odd pixel to the bottom.
            .pt(((field_height - text.line_height) / 2.).ceil())
            .ps(metrics.start, cx)
            .map(|field| {
                if disabled {
                    // Base's editor is a tab stop whether or not it is
                    // disabled: a disabled field is its text alone, as
                    // Input's is.
                    let shown = if field_text.is_empty() {
                        placeholder.clone()
                    } else {
                        field_text.clone()
                    };
                    field.cursor_not_allowed().child(
                        div()
                            .w_full()
                            .whitespace_nowrap()
                            .overflow_hidden()
                            // A hint ends in an ellipsis, a value is cut.
                            .when(field_text.is_empty(), |line| line.text_ellipsis())
                            .when_some(text_align, crate::input::apply_text_align)
                            .text_color(look.disabled_foreground)
                            .child(shown),
                    )
                } else {
                    let state = weak_state.clone();
                    let selected = selected.clone();
                    let options = shown_options.clone();
                    field
                        .cursor_text()
                        // A press in the field opens the list, as Fluent's
                        // does; the editor still places the caret.
                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                            let options: Vec<&ListboxOption> = options.iter().collect();
                            let _ = state.update(cx, |state, cx| {
                                if !state.navigation.open {
                                    state.navigation.open_on(&options, &selected, false);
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

        // The chevron toggles the list. A clearable combobox with a value
        // keeps it as a pixel out of sight, where Fluent keeps it, and puts
        // the clear button in its place.
        let chevron = if show_clear {
            div()
                .id(part::EXPAND_ICON)
                .test_support()
                .absolute()
                .left_0()
                .top((metrics.height - px(1.)) / 2.)
                .size(px(1.))
                .overflow_hidden()
                .into_any_element()
        } else {
            let toggle = toggle.clone();
            svg()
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
                })
                .into_any_element()
        };
        let clear = show_clear.then(|| {
            let on_change = on_change.clone();
            let state = weak_state.clone();
            let focus = focus.clone();
            div()
                .id(part::CLEAR_ICON)
                .test_support()
                .role(Role::Button)
                .aria_label(
                    TextOverrides::current(cx).label(Msg::ClearSelection, "Clear selection"),
                )
                .flex()
                .flex_none()
                .size(metrics.icon)
                .ms(metrics.icon_margin, cx)
                .cursor_pointer()
                .child(
                    Icon::new(dismiss_icon(IconName::Dismiss, size, cx))
                        .into_svg(IconSlot::at(metrics.icon, size, cx), icon_color)
                        .id("glyph")
                        .test_support(),
                )
                .on_click(move |_: &ClickEvent, window, cx| {
                    // The button handled the click: a clickable row the
                    // field sits in does not hear it too.
                    cx.stop_propagation();
                    let _ = state.update(cx, |state, cx| {
                        state.navigation.mute_announcement();
                        state.end_query();
                        cx.notify();
                    });
                    if let Some(on_change) = on_change.as_ref() {
                        on_change(&[], window, cx);
                    }
                    focus.focus(window, cx);
                })
        });

        let composing = !disabled && input.read(cx).is_composing();
        let eligible =
            !disabled && focused && trigger.is_some() && !composing && in_foreground(window, cx);
        let active_descriptor = active.as_ref().and_then(|active_key| {
            shown_options
                .iter()
                .enumerate()
                .find(|(_, option)| option.value() == active_key)
                .map(|(index, option)| OptionDescriptor {
                    key: option.value(),
                    name: option.text().as_ref(),
                    position: index + 1,
                    count: shown_options.len(),
                    selected: self.selected.contains(option.value()),
                    disabled: option.is_disabled(),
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
        let list = (open && trigger.is_some() && !shown_options.is_empty()).then(|| List {
            metrics: crate::dropdown::OptionMetrics::new(self.listbox_size.unwrap_or(size), cx),
            owner: ElementId::View(state.entity_id()),
            truncate_labels: false,
            items: shown_items,
            selected: self.selected.clone(),
            multiselect,
            active: active.clone(),
            keyboard,
            label: self.accessibility_label.clone(),
            scroll: scroll.clone(),
            width: trigger.map_or(px(0.), |bounds| bounds.size.width),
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
        });
        let list = list
            .zip(trigger)
            .map(|(list, bounds)| list.popup(bounds, window, cx));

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
            // The field is out of the tree, so the frame is a disabled Select
            // that says what the field would have said.
            frame_style
                .apply(Select::new(self.id), cx)
                .disabled(true)
                .when_some(self.accessibility_label.clone(), |this, label| {
                    this.accessibility_label(label)
                })
                .when(!chosen_text.is_empty(), |this| {
                    this.accessibility_value(chosen_text.clone())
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
                .when(!chosen_text.is_empty(), |this| {
                    this.accessibility_value(chosen_text.clone())
                })
                .on_open_change({
                    let state = weak_state.clone();
                    let selected = selected.clone();
                    let options = shown_options.clone();
                    move |open, _, cx| {
                        let options: Vec<&ListboxOption> = options.iter().collect();
                        let _ = state.update(cx, |state, cx| {
                            if open {
                                state.navigation.open_on(&options, &selected, true);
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
                            Some(value) => pick(&value, window, cx),
                            None => strong.update(cx, |state, cx| {
                                state.close();
                                cx.notify();
                            }),
                        }
                    }
                })
                .child(field)
                .child(chevron)
                .children(clear)
                .children(sides)
                .child(bottom)
                .child(measure(&self.state, ComboboxState::navigation))
                .child(status)
                .children(list)
                .into_any_element()
        };

        let root = div()
            .id(part::TRIGGER)
            .test_support()
            .group(group)
            .when(disabled, |this| this.key_context(LIST_CONTEXT))
            .flex()
            .when(!disabled, |this| {
                let this = crate::row::guard_composing(this, &input, &[LIST_CONTEXT], window, cx);
                let this = crate::row::guard_composing_confirm(this, &input);
                // The editor keeps Up and Down for its caret and goes no
                // further, so they are taken before it: they open the list
                // on the selected option, then move the active option.
                let step = |delta: isize| {
                    let state = weak_state.clone();
                    let options = shown_options.clone();
                    let selected = selected.clone();
                    move |cx: &mut App| {
                        let options: Vec<&ListboxOption> = options.iter().collect();
                        let _ = state.update(cx, |state, cx| {
                            if state.navigation.open {
                                state.navigation.step(&options, delta);
                            } else {
                                state.navigation.open_on(&options, &selected, true);
                            }
                            cx.notify();
                        });
                        cx.stop_propagation();
                    }
                };
                let up = step(-1);
                let down = step(1);
                this.capture_action(move |_: &MoveUp, _, cx| up(cx))
                    .capture_action(move |_: &MoveDown, _, cx| down(cx))
            })
            .child(frame)
            .refine_style(&self.style);
        pointer.track(root)
    }
}

/// How a combobox's frame is laid out and painted, for either element it is
/// built on.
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
