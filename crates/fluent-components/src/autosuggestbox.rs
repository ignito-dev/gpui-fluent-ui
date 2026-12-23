//! Free text with caller-supplied suggestions. Moving through results leaves the editor untouched.

use std::{cell::RefCell, rc::Rc};

use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::actions::Cancel;
use gpui_kit::base::input::{Escape, MoveDown, MoveUp};
use gpui_kit::base::{StyledExt as _, TestSupportExt as _};
use gpui_kit::{
    App, AppContext as _, Context, ElementId, Entity, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, Role, SharedString,
    StyleRefinement, Styled, Subscription, Window, div, prelude::FluentBuilder as _,
};

use crate::dropdown::{
    Item, List, Navigation, PickHandler, format_option_announcement, in_foreground, measure,
    option_status_id,
};
use crate::live_status::{PoliteStatusSpec, polite_status_anchor};
use crate::{FluentSize, Input, InputAppearance, InputEvent, InputState, ListboxOption, Sizable};

/// A submission, with the result explicitly accepted on this submission.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct QuerySubmitted {
    /// Complete text, including leading and trailing spaces.
    pub text: SharedString,
    /// Absent for free text even if it matches a label.
    pub suggestion: Option<ListboxOption>,
}

/// Retained editor and popup state for one AutoSuggestBox.
pub struct AutoSuggestBoxState {
    input: Entity<InputState>,
    navigation: Navigation,
    // Keep listening for results while empty, without exposing an empty popup.
    requesting: bool,
    _events: Subscription,
}

fn committed(input: &Entity<InputState>, cx: &App) -> bool {
    let editor = input.read(cx);
    editor.is_editable()
        && !editor.is_composing()
        && !crate::row::is_unmarking_on_escape(input.entity_id(), cx)
}

impl AutoSuggestBoxState {
    /// Creates an empty field.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx));
        let events = cx.subscribe(&input, |this, input, event: &InputEvent, cx| {
            match event {
                InputEvent::Change => {
                    this.close();
                    this.requesting = committed(&input, cx);
                    this.navigation.scroll.set_offset(Default::default());
                }
                InputEvent::Blur => this.close(),
                _ => return,
            }
            cx.notify();
        });
        Self {
            input,
            navigation: Navigation::default(),
            requesting: false,
            _events: events,
        }
    }

    /// Use the editor to set initial text, disable or make the field read-only.
    pub fn input(&self) -> &Entity<InputState> {
        &self.input
    }

    /// Whether a nonempty list is open.
    pub fn is_open(&self) -> bool {
        self.navigation.open
    }

    /// Highlighted suggestion's key, if any.
    pub fn active(&self) -> Option<&SharedString> {
        self.navigation.active.as_ref()
    }

    fn close(&mut self) {
        self.requesting = false;
        self.navigation.close();
        self.navigation.active = None;
    }

    fn dismiss(&mut self, cx: &mut Context<Self>) {
        self.close();
        cx.notify();
    }

    fn reconcile(&mut self, options: &[ListboxOption], cx: &App) -> Option<SharedString> {
        if !committed(&self.input, cx) {
            self.close();
        }
        if !self.requesting {
            return None;
        }
        let nav = &mut self.navigation;
        if options.is_empty() {
            nav.close();
        } else {
            nav.mark_open();
        }
        let catalogue = crate::TextOverrides::current(cx);
        if let Some((index, option)) = options
            .iter()
            .enumerate()
            .find(|(_, item)| Some(item.value()) == nav.active.as_ref())
        {
            return Some(format_option_announcement(
                &catalogue,
                option.text(),
                index + 1,
                options.len(),
                false,
                option.is_disabled(),
            ));
        }
        nav.active = None;
        Some(
            catalogue.get(
                crate::BuiltinText::SuggestionCount(options.len()),
                || match options.len() {
                    0 => "No suggestions".into(),
                    1 => "1 suggestion".into(),
                    count => format!("{count} suggestions").into(),
                },
            ),
        )
    }
}

impl Focusable for AutoSuggestBoxState {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.read(cx).presentation().focus_handle().clone()
    }
}

type Handler<T> = Rc<dyn Fn(&T, &mut Window, &mut App)>;

/// Editable query with optional results. Supply results in display order each
/// render. The caller owns matching, ranking and any remote work.
#[derive(IntoElement)]
#[must_use]
pub struct AutoSuggestBox {
    id: ElementId,
    pub(crate) state: Entity<AutoSuggestBoxState>,
    suggestions: Vec<ListboxOption>,
    label: Option<SharedString>,
    appearance: InputAppearance,
    size: Option<FluentSize>,
    pub(crate) invalid: bool,
    edit: Option<Handler<SharedString>>,
    choose: Option<Handler<ListboxOption>>,
    submit: Option<Handler<QuerySubmitted>>,
    style: StyleRefinement,
}

impl AutoSuggestBox {
    /// Creates a field over a retained state.
    pub fn new(id: impl Into<ElementId>, state: &Entity<AutoSuggestBoxState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            suggestions: Vec::new(),
            label: None,
            appearance: InputAppearance::default(),
            size: None,
            invalid: false,
            edit: None,
            choose: None,
            submit: None,
            style: StyleRefinement::default(),
        }
    }

    /// Explicit density, or the application setting when absent.
    pub fn size(&self) -> Option<FluentSize> {
        self.size
    }

    /// Surface treatment of the query editor.
    pub fn appearance(&self) -> InputAppearance {
        self.appearance
    }

    /// Whether the caller marked this query invalid.
    pub fn is_invalid(&self) -> bool {
        self.invalid
    }

    /// Adds results with unique keys. Labels may repeat.
    pub fn suggestions(mut self, results: impl IntoIterator<Item = ListboxOption>) -> Self {
        self.suggestions.extend(results);
        self
    }

    /// Names the editor and its list.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Sets the editor's surface treatment.
    pub fn with_appearance(mut self, appearance: InputAppearance) -> Self {
        self.appearance = appearance;
        self
    }

    /// Marks the query as failing validation: see [`Input::invalid`](crate::Input::invalid).
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// Called for committed edits, excluding acceptance and IME previews.
    pub fn on_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.edit = Some(Rc::new(handler));
        self
    }

    /// Called after accepting a result and before submission.
    pub fn on_suggestion_chosen(
        mut self,
        handler: impl Fn(&ListboxOption, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.choose = Some(Rc::new(handler));
        self
    }

    /// Called on Enter or a suggestion click, once per submission.
    pub fn on_query_submitted(
        mut self,
        handler: impl Fn(&QuerySubmitted, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.submit = Some(Rc::new(handler));
        self
    }
}

impl Styled for AutoSuggestBox {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl Sizable for AutoSuggestBox {
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = Some(size);
        self
    }
}

impl RenderOnce for AutoSuggestBox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = self.state;
        window.with_element_namespace(self.id.clone(), |window| {
            crate::row::redraw_with("suggestions", &state, window, cx);
        });
        let input = state.read(cx).input.clone();
        let focus = state.read(cx).focus_handle(cx);
        let options = Rc::new(self.suggestions);
        let weak_state = state.downgrade();
        let status_message = state.update(cx, |state, cx| {
            if !focus.is_focused(window) {
                state.close();
            }
            state
                .reconcile(&options, cx)
                .filter(|_| in_foreground(window, cx))
        });
        let nav = &state.read(cx).navigation;
        let open = nav.open;
        let opening = nav.opening;
        let trigger = nav.trigger;
        let trigger_hitbox = nav.trigger_hitbox.clone();
        let pick: PickHandler = Rc::new({
            let options = options.clone();
            let state = state.clone();
            let submit = self.submit.clone();
            let input = input.clone();
            move |key, window, cx| {
                if !state.read(cx).is_open() || !committed(&input, cx) {
                    return;
                }
                let Some(option) = options
                    .iter()
                    .find(|o| o.value() == key && !o.is_disabled())
                else {
                    return;
                };
                let text = option.text().clone();
                state.update(cx, AutoSuggestBoxState::dismiss);
                input.update(cx, |input, cx| input.set_value(text.clone(), window, cx));
                if let Some(choose) = &self.choose {
                    choose(option, window, cx);
                }
                if let Some(submit) = &submit {
                    submit(
                        &QuerySubmitted {
                            text,
                            suggestion: Some(option.clone()),
                        },
                        window,
                        cx,
                    );
                }
            }
        });
        let active = nav.active.clone();
        let keyboard = nav.keyboard;
        let scroll = nav.scroll.clone();
        let status = polite_status_anchor(
            PoliteStatusSpec {
                key: state.entity_id(),
                element_id: option_status_id(state.entity_id()),
                owner_layer: crate::focus::layer_priority(),
                focus: Some(focus),
                is_open: Rc::new({
                    let weak = weak_state.clone();
                    move |cx| weak.upgrade().is_some_and(|s| s.read(cx).requesting)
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

        *trigger_hitbox.borrow_mut() = None;
        let size = crate::size::resolve_control_size(self.size, cx);
        let list = trigger.filter(|_| open).map(|bounds| {
            List {
                metrics: crate::dropdown::OptionMetrics::new(size, cx.fluent()),
                owner: ElementId::View(state.entity_id()),
                truncate_labels: true,
                items: options.iter().cloned().map(Item::Option).collect(),
                selected: Vec::new(),
                multiselect: false,
                active,
                keyboard,
                label: self.label.clone(),
                scroll,
                width: bounds.size.width,
                trigger_hitbox,
                is_open: Rc::new({
                    let weak = weak_state.clone();
                    move |cx| {
                        weak.upgrade()
                            .is_some_and(|state| state.read(cx).navigation.is_opening_live(opening))
                    }
                }),
                on_pick: pick.clone(),
                on_dismiss: Rc::new({
                    let weak = weak_state.clone();
                    move |_, cx| {
                        let _ = weak.update(cx, AutoSuggestBoxState::dismiss);
                    }
                }),
            }
            .popup(bounds, window, cx)
        });

        let field = Input::new(&input)
            .default_action_on_enter(false)
            .vertical_arrow_passthrough(false)
            .with_role(Role::EditableComboBox)
            .with_expanded(open)
            .with_appearance(self.appearance)
            .invalid(self.invalid)
            .with_size(size)
            .when_some(self.label, |field, label| field.accessibility_label(label))
            .when_some(self.edit, |field, edit| {
                let input = input.clone();
                // Several Change events can flush together. Each sees the
                // same final value, so request those results only once.
                let delivered = Rc::new(RefCell::new(None));
                field.on_change(move |text, window, cx| {
                    if !committed(&input, cx) || delivered.borrow().as_ref() == Some(text) {
                        return;
                    }
                    *delivered.borrow_mut() = Some(text.clone());
                    let delivered = delivered.clone();
                    cx.defer(move |_| *delivered.borrow_mut() = None);
                    edit(text, window, cx);
                })
            })
            .on_enter({
                let state = state.clone();
                move |_, window, cx| {
                    if let Some(key) = state.read(cx).active().cloned() {
                        pick(&key, window, cx);
                    } else {
                        let text = state.read(cx).input.read(cx).value();
                        state.update(cx, AutoSuggestBoxState::dismiss);
                        if let Some(submit) = &self.submit {
                            submit(
                                &QuerySubmitted {
                                    text,
                                    suggestion: None,
                                },
                                window,
                                cx,
                            );
                        }
                    }
                }
            })
            .w_full();
        let step = |delta| {
            let state = state.clone();
            let options = options.clone();
            let input = input.clone();
            move |cx: &mut App| {
                if options.is_empty() || !committed(&input, cx) {
                    return;
                }
                state.update(cx, |state, cx| {
                    state.requesting = true;
                    state.navigation.mark_open();
                    state
                        .navigation
                        .step(&options.iter().collect::<Vec<_>>(), delta);
                    cx.notify();
                });
                cx.stop_propagation();
            }
        };
        let up = step(-1);
        let down = step(1);
        let dismiss = || {
            let state = state.clone();
            move |cx: &mut App| {
                if state.read(cx).requesting && !state.read(cx).input.read(cx).is_composing() {
                    state.update(cx, AutoSuggestBoxState::dismiss);
                    cx.stop_propagation();
                }
            }
        };
        let escape = dismiss();
        let cancel = dismiss();
        div()
            .id(self.id)
            .test_support()
            .relative()
            .capture_action(move |_: &Escape, _, cx| escape(cx))
            .capture_action(move |_: &Cancel, _, cx| cancel(cx))
            .capture_action(move |_: &MoveUp, _, cx| up(cx))
            .capture_action(move |_: &MoveDown, _, cx| down(cx))
            .child(field)
            .child(measure(&state, |state| &mut state.navigation))
            .child(status)
            .children(list)
            .refine_style(&self.style)
    }
}
