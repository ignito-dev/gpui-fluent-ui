//! Dropdown: a button that opens a list of options to choose from.
//!
//! Base's [`Select`] is the trigger's behaviour: the combobox role and its
//! expanded state, the keys that open and dismiss it, the accessible
//! activation, and focus returning to the trigger. Base has no option list,
//! so everything about the options is written here: the list, its groups,
//! the selected check, the active option and its ring, Up and Down, Home and
//! End, typeahead, selection, and the list's accessibility.
//!
//! The option list is shared with `Combobox`, which takes
//! the `pub(crate)` items below.

use std::{cell::Cell, panic::Location, rc::Rc};
use web_time::{Duration, Instant};

use fluent_assets::IconName;
use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::base::actions::{SelectDown, SelectUp};
use gpui_kit::base::{
    A11yDisabledExt as _, Align, LayoutDirection, LogicalStyledExt as _, Placement, Positioner,
    Select, StyledExt as _, TestSupportExt as _,
};
use gpui_kit::{
    AnyElement, App, Bounds, ClickEvent, Context, Element, ElementId, Entity, EntityId,
    FocusHandle, Focusable, GlobalElementId, HitboxBehavior, InspectorElementId,
    InteractiveElement as _, IntoElement, KeyBinding, KeyDownEvent, LayoutId, MouseButton,
    ParentElement as _, Pixels, Point, RenderOnce, Role, ScrollHandle, SharedString,
    StatefulInteractiveElement, StyleRefinement, Styled, Subscription, Window, canvas, div, point,
    prelude::FluentBuilder as _, px, svg,
};

pub(crate) use crate::field_look::FieldLook;
use crate::icon::{IconSlot, dismiss_icon};
use crate::input::InputAppearance;
use crate::live_status::{PoliteStatusSpec, in_foreground_at_layer, polite_status_anchor};
use crate::menu::HitboxSlot;
use crate::paint::border_on;
use crate::pointer::{GroupPressStyle as _, Hover, HoverStyle as _};
use crate::{BuiltinText as Msg, TextOverrides};
use crate::{FluentSize, Icon, Sizable, Text, TextRole, TextTone};

/// The element ids of a dropdown's parts.
///
/// With `test-support` each part is observed under its id, so a UI test or
/// the reference suite can find the box it was laid out at. The names are
/// the reference's (`reference/cases/dropdown.md`).
pub mod part {
    /// The whole control: the frame the list hangs from.
    pub const TRIGGER: &str = "trigger";
    /// The button inside the frame that holds the value and the chevron.
    pub const BUTTON: &str = "button";
    /// The chevron.
    pub const EXPAND_ICON: &str = "expandIcon";
    /// The button that clears the selection, in place of the chevron.
    pub const CLEAR_BUTTON: &str = "clearButton";
    /// The open list of options. Each option is observed under its value,
    /// and each group as `group-<n>`, counted from 0.
    pub const LISTBOX: &str = "listbox";
    /// An option's check mark, or its checkbox in a multiselect list; one
    /// per option, inside it.
    pub const CHECK_ICON: &str = "checkIcon";
    /// A group's label, inside the group.
    pub const GROUP_LABEL: &str = "groupLabel";
    /// The line after a group that is not the list's last entry, inside the
    /// group.
    pub const GROUP_DIVIDER: &str = "groupDivider";
}

/// The key context the option list's own keys are bound in.
pub(crate) const LIST_CONTEXT: &str = "FluentListbox";

gpui_kit::actions!(
    fluent_listbox,
    [
        /// Home: makes the open list's first option the active one.
        FirstOption,
        /// End: makes the open list's last option the active one.
        LastOption
    ]
);

pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("home", FirstOption, Some(LIST_CONTEXT)),
        KeyBinding::new("end", LastOption, Some(LIST_CONTEXT)),
    ]);
}

/// Fluent's Dropdown and Combobox are never narrower than this. It is a
/// length in Fluent UI React's styles (`minWidth: '250px'`), not a token.
pub(crate) const FIELD_MIN_WIDTH: Pixels = px(250.);

/// The narrowest an open list is, whatever its trigger: Fluent UI React's
/// `Listbox` has `minWidth: '160px'`, which is no token.
pub(crate) const LISTBOX_MIN_WIDTH: Pixels = px(160.);

/// How long a typeahead search waits for the next key before it starts over.
/// Fluent UI React's `useOptionCollection` resets after 500ms; no motion
/// token is a timeout.
const TYPEAHEAD_RESET: Duration = Duration::from_millis(500);

// -- The option list ---------------------------------------------------------

/// One option of a Dropdown or a Combobox.
///
/// The value identifies the option to the caller; the text is what is shown
/// and read out. The value is also the option's element id.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[must_use]
pub struct ListboxOption {
    value: SharedString,
    text: SharedString,
    disabled: bool,
}

impl ListboxOption {
    /// An option. `value` is its key: what the selection builders take, what
    /// the callbacks report, and the option's element id, so it must be
    /// unique in its list. `text` is its label: what is shown and read out.
    pub fn new(value: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            text: text.into(),
            disabled: false,
        }
    }

    /// Shows the option without letting it be chosen.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// The option's key.
    pub fn value(&self) -> &SharedString {
        &self.value
    }

    /// The option's label.
    pub fn text(&self) -> &SharedString {
        &self.text
    }

    /// Whether the option is shown but cannot be chosen.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }
}

/// Options under a label.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[must_use]
pub struct ListboxGroup {
    label: SharedString,
    options: Vec<ListboxOption>,
}

impl ListboxGroup {
    /// A group with no options yet, under `label`.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            options: Vec::new(),
        }
    }

    /// Adds an option to the group.
    pub fn option(mut self, option: ListboxOption) -> Self {
        self.options.push(option);
        self
    }

    /// Adds several options to the group.
    pub fn options(mut self, options: impl IntoIterator<Item = ListboxOption>) -> Self {
        self.options.extend(options);
        self
    }

    /// The group's label.
    pub fn label(&self) -> &SharedString {
        &self.label
    }
}

/// An entry of a list: an option, or a labelled group of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Item {
    Option(ListboxOption),
    Group(ListboxGroup),
}

/// Every option of `items` in the order the keyboard walks them.
pub(crate) fn flat(items: &[Item]) -> Vec<&ListboxOption> {
    items
        .iter()
        .flat_map(|item| match item {
            Item::Option(option) => std::slice::from_ref(option).iter(),
            Item::Group(group) => group.options.iter(),
        })
        .collect()
}

/// `items` with only the options `keep` keeps, and no group left empty.
pub(crate) fn filtered(items: &[Item], keep: impl Fn(&ListboxOption) -> bool) -> Vec<Item> {
    items
        .iter()
        .filter_map(|item| match item {
            Item::Option(option) => keep(option).then(|| item.clone()),
            Item::Group(group) => {
                let options: Vec<_> = group.options.iter().filter(|o| keep(o)).cloned().collect();
                (!options.is_empty()).then(|| {
                    Item::Group(ListboxGroup {
                        label: group.label.clone(),
                        options,
                    })
                })
            }
        })
        .collect()
}

/// Decide the requested change once, for the owner and the announcement.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum SelectionChange {
    Replace,
    Add,
    Remove,
}

impl SelectionChange {
    pub fn new(selected: &[SharedString], value: &SharedString, multiselect: bool) -> Self {
        if !multiselect {
            Self::Replace
        } else if selected.contains(value) {
            Self::Remove
        } else {
            Self::Add
        }
    }

    pub fn apply(self, selected: &[SharedString], value: &SharedString) -> Vec<SharedString> {
        match self {
            Self::Replace => vec![value.clone()],
            Self::Remove => selected.iter().filter(|v| *v != value).cloned().collect(),
            Self::Add => {
                let mut next = selected.to_vec();
                next.push(value.clone());
                next
            }
        }
    }
}

/// Reports the selection a control would like next.
pub(crate) type ChangeHandler = Rc<dyn Fn(&[SharedString], &mut Window, &mut App)>;

/// Chooses one option, by value.
pub(crate) type PickHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// Chooses an option, distinguishing keyboard confirmation from a click.
pub(crate) type ToggleHandler = Rc<dyn Fn(&SharedString, bool, &mut Window, &mut App)>;

/// Closes a list.
pub(crate) type DismissHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// Stable per-instance element ID for a picker's polite active-option status node.
pub(crate) fn option_status_id(entity_id: EntityId) -> ElementId {
    ElementId::NamedInteger("option-status".into(), entity_id.as_u64())
}

/// Whether the current render layer in `window` sits in the foreground.
pub(crate) fn in_foreground(window: &Window, cx: &App) -> bool {
    in_foreground_at_layer(crate::layer::current(), window, cx)
}

/// Builds the polite live-region anchor for a `Dropdown` or `Select` option
/// list, doing no work when no accessibility client is active.
pub(crate) fn option_status(
    state: &Entity<DropdownState>,
    options: &[ListboxOption],
    selected: &[SharedString],
    disabled: bool,
    window: &Window,
    cx: &mut App,
) -> Option<AnyElement> {
    picker_status(
        state,
        DropdownState::is_open,
        |state, cx, eligible| {
            state.navigation.list_announcement(
                TextOverrides::current(cx),
                eligible && !disabled,
                options,
                selected,
            )
        },
        window,
        cx,
    )
}

/// Publish the option under the keyboard. Build its description only when
/// an accessibility client is listening, and check focus again at prepaint.
pub(crate) fn picker_status<T: Focusable + 'static>(
    state: &Entity<T>,
    is_open: fn(&T) -> bool,
    resolve: impl FnOnce(&mut T, &App, bool) -> Option<SharedString>,
    window: &Window,
    cx: &mut App,
) -> Option<AnyElement> {
    if !window.is_a11y_active() {
        return None;
    }
    let focus = state.read(cx).focus_handle(cx);
    let eligible = focus.is_focused(window) && in_foreground(window, cx);
    let status_message = state.update(cx, |state, cx| resolve(state, cx, eligible));
    let weak_state = state.downgrade();
    Some(polite_status_anchor(
        PoliteStatusSpec {
            key: state.entity_id(),
            element_id: option_status_id(state.entity_id()),
            owner_layer: crate::layer::current(),
            focus: Some(focus),
            is_open: Rc::new({
                let weak = weak_state.clone();
                move |cx| weak.upgrade().is_some_and(|s| is_open(s.read(cx)))
            }),
            keep_node: Rc::new(move |_| weak_state.upgrade().is_some()),
            message: status_message,
        },
        window,
        cx,
    ))
}

/// The English name and state, also used when a chosen tag has no position.
fn option_name_and_state(name: &str, selected: bool, disabled: bool) -> String {
    let mut text = String::from(name);
    if selected {
        text.push_str(", selected");
    }
    if disabled {
        text.push_str(", disabled");
    }
    text
}

/// Formats one highlighted option for a polite live region:
/// `"{name}[, selected][, disabled], {position} of {count}"`.
pub(crate) fn format_option_announcement(
    catalogue: &TextOverrides,
    name: &str,
    position: usize,
    count: usize,
    selected: bool,
    disabled: bool,
) -> SharedString {
    use std::fmt::Write as _;

    catalogue.get(
        Msg::OptionAnnouncement {
            name,
            position,
            count,
            selected,
            disabled,
        },
        || {
            let mut text = option_name_and_state(name, selected, disabled);
            let _ = write!(text, ", {position} of {count}");
            text.into()
        },
    )
}

/// Facts about the currently active filtered option, excluding headings.
pub(crate) struct OptionDescriptor<'a> {
    pub key: &'a SharedString,
    pub name: &'a str,
    pub position: usize,
    pub count: usize,
    pub selected: bool,
    pub disabled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct AnnouncementCache {
    generation: u64,
    active: SharedString,
    name: SharedString,
    position: usize,
    count: usize,
    disabled: bool,
    message: SharedString,
}

/// A keyboard request belongs to the active option until the next navigation,
/// click or close. The owner may supply the new selection several frames later.
enum ToggleAnnouncement {
    Pending {
        selected: bool,
        tag_name: Option<SharedString>,
    },
    /// Keep the confirmed message stable across redraws, just like a listed option.
    UnlistedTag(SharedString),
}

/// Which option the keyboard is on, and whether the list is open: the state
/// an option list keeps between frames.
///
/// The active option is kept by value, so it survives the list being
/// filtered or reordered.
#[derive(Default)]
pub(crate) struct Navigation {
    pub open: bool,
    /// Monotonic counter incremented on every closed-to-open transition.
    pub opening: u64,
    pub active: Option<SharedString>,
    /// Whether the active option was reached by the keyboard, which is when
    /// it draws its ring. A pointer that opens the list leaves it off.
    pub keyboard: bool,
    pub scroll: ListScroll,
    /// The trigger's bounds in the window, from the last frame: where the
    /// list hangs from, and how wide it is.
    pub trigger: Option<Bounds<Pixels>>,
    /// Hitbox of the trigger written in the current frame's prepaint.
    pub trigger_hitbox: HitboxSlot,
    typed: String,
    typed_at: Option<Instant>,
    /// Monotonic counter advanced on keyboard open, active-option keyboard
    /// movement, multiselect toggles and committed filter edits.
    announcement_generation: u64,
    /// Armed while keyboard navigation or committed filtering owns the active
    /// option; disarmed on pointer opening or selection, IME
    /// composition, and closing.
    announcement_armed: bool,
    toggle: Option<ToggleAnnouncement>,
    /// Last formatted announcement, reused while generation and active option
    /// identity/position/count are unchanged so external selection updates or
    /// repaints do not echo.
    last_announcement: Option<AnnouncementCache>,
    catalogue: TextOverrides,
}

impl Navigation {
    /// Marks the list open, advancing `opening` when transitioning from closed.
    pub fn mark_open(&mut self) {
        if !self.open {
            self.open = true;
            self.opening = self.opening.wrapping_add(1);
        }
    }

    /// Arms and advances the active-option polite status announcement.
    pub fn bump_announcement(&mut self) {
        self.toggle = None;
        self.announcement_armed = true;
        self.announcement_generation = self.announcement_generation.wrapping_add(1);
    }

    /// Suppresses active-option polite status output until the next keyboard
    /// navigation or committed filter edit.
    pub fn mute_announcement(&mut self) {
        self.toggle = None;
        self.announcement_armed = false;
        self.last_announcement = None;
    }

    /// Announce a keyboard toggle even when the active option did not move.
    /// A click can follow keyboard navigation, so use the source of this pick.
    pub fn announce_toggle(
        &mut self,
        by_keyboard: bool,
        change: SelectionChange,
        tag_name: Option<SharedString>,
    ) {
        if !by_keyboard {
            self.mute_announcement();
            return;
        }
        self.keyboard = true;
        self.bump_announcement();
        self.toggle = Some(ToggleAnnouncement::Pending {
            selected: change == SelectionChange::Add,
            tag_name,
        });
    }

    /// The owner can omit a chosen tag from the options in the very frame
    /// that confirms it. Never invent a position or reuse its former one.
    pub fn confirm_unlisted_tag(&mut self, selected: &[SharedString]) {
        let Some(toggle) = &self.toggle else {
            return;
        };
        let chosen = self.active.as_ref().is_some_and(|key| selected.contains(key));
        match toggle {
            ToggleAnnouncement::Pending {
                selected: true,
                tag_name: Some(name),
            } if chosen => {
                self.toggle = Some(ToggleAnnouncement::UnlistedTag(
                    option_name_and_state(name, true, false).into(),
                ));
            }
            ToggleAnnouncement::UnlistedTag(_) if !chosen => self.toggle = None,
            _ => {}
        }
    }

    /// The position and state in the list shown after the last input.
    pub fn list_announcement(
        &mut self,
        catalogue: TextOverrides,
        eligible: bool,
        options: &[ListboxOption],
        selected: &[SharedString],
    ) -> Option<SharedString> {
        let active = self.active.as_ref().and_then(|key| {
            options
                .iter()
                .enumerate()
                .find(|(_, option)| option.value() == key)
                .map(|(index, option)| OptionDescriptor {
                    key: option.value(),
                    name: option.text(),
                    position: index + 1,
                    count: options.len(),
                    selected: selected.contains(option.value()),
                    disabled: option.is_disabled(),
                })
        });
        self.resolve_announcement(catalogue, eligible && self.trigger.is_some(), active)
    }

    /// Resolves the polite status text for this frame from the live filtered
    /// model, returning `None` when closed, muted, unfocused, disabled,
    /// backgrounded or composing. A confirmed tag can outlive its option.
    pub fn resolve_announcement(
        &mut self,
        catalogue: TextOverrides,
        eligible: bool,
        option: Option<OptionDescriptor<'_>>,
    ) -> Option<SharedString> {
        if !eligible || !self.open || !self.keyboard || !self.announcement_armed {
            self.toggle = None;
            self.last_announcement = None;
            return None;
        }
        let Some(option) = option else {
            self.last_announcement = None;
            return match &self.toggle {
                Some(ToggleAnnouncement::UnlistedTag(message)) => Some(message.clone()),
                _ => None,
            };
        };
        // Do not cache the previous selection under the new generation.
        // Once confirmed, unrelated selection changes stay silent as before.
        if let Some(ToggleAnnouncement::Pending { selected, .. }) = self.toggle
            && option.selected != selected
        {
            return None;
        }
        self.toggle = None;
        if let Some(cached) = self.last_announcement.as_ref()
            && self.catalogue.same_catalogue(&catalogue)
            && cached.generation == self.announcement_generation
            && cached.active == *option.key
            && cached.name.as_ref() == option.name
            && cached.position == option.position
            && cached.count == option.count
            && cached.disabled == option.disabled
        {
            return Some(cached.message.clone());
        }
        self.catalogue = catalogue;
        let message = format_option_announcement(
            &self.catalogue,
            option.name,
            option.position,
            option.count,
            option.selected,
            option.disabled,
        );
        self.last_announcement = Some(AnnouncementCache {
            generation: self.announcement_generation,
            active: option.key.clone(),
            name: SharedString::from(option.name.to_owned()),
            position: option.position,
            count: option.count,
            disabled: option.disabled,
            message: message.clone(),
        });
        Some(message)
    }

    /// Whether `painted_opening` is still open and current.
    pub fn is_opening_live(&self, painted_opening: u64) -> bool {
        self.open && self.opening == painted_opening
    }

    /// Opens the list on the first selected option, or on the first option.
    pub fn open_on(
        &mut self,
        options: &[&ListboxOption],
        selected: &[SharedString],
        keyboard: bool,
    ) {
        self.mark_open();
        self.keyboard = keyboard;
        self.active = options
            .iter()
            .find(|option| selected.contains(&option.value))
            .or_else(|| options.first())
            .map(|option| option.value.clone());
        if keyboard {
            self.bump_announcement();
        } else {
            self.mute_announcement();
        }
        self.scroll_to_active(options);
    }

    pub fn close(&mut self) {
        self.open = false;
        self.keyboard = false;
        self.typed.clear();
        self.mute_announcement();
    }

    fn position(&self, options: &[&ListboxOption]) -> Option<usize> {
        let active = self.active.as_ref()?;
        options.iter().position(|option| option.value == *active)
    }

    /// Moves the active option `delta` steps, stopping at either end. With
    /// no active option, Down starts at the first and Up at the last.
    ///
    /// A disabled option is reached like any other: it is still read out,
    /// and choosing it does nothing.
    pub fn step(&mut self, options: &[&ListboxOption], delta: isize) {
        if options.is_empty() {
            return;
        }
        let last = options.len() - 1;
        let next = match self.position(options) {
            Some(at) => at.saturating_add_signed(delta).min(last),
            None if delta < 0 => last,
            None => 0,
        };
        self.go_to(options, next);
    }

    pub fn go_to(&mut self, options: &[&ListboxOption], index: usize) {
        if let Some(option) = options.get(index) {
            let changed = self.active.as_ref() != Some(&option.value);
            let engaging_keyboard = !self.keyboard;
            self.active = Some(option.value.clone());
            self.keyboard = true;
            if changed || engaging_keyboard {
                self.bump_announcement();
            }
            self.scroll_to_active(options);
        }
    }

    /// Typeahead: the next option whose text starts with what has been typed
    /// in the last half second. Typing one letter again moves on to the
    /// next option that starts with it.
    pub fn type_ahead(&mut self, options: &[&ListboxOption], typed: &str, now: Instant) {
        let fresh = self
            .typed_at
            .is_none_or(|at| now.saturating_duration_since(at) > TYPEAHEAD_RESET);
        if fresh {
            self.typed.clear();
        }
        self.typed.push_str(&typed.to_lowercase());
        self.typed_at = Some(now);

        let mut chars = self.typed.chars();
        let first = chars.next();
        let repeated = first.is_some_and(|first| chars.all(|c| c == first));
        let (search, start) = match self.position(options) {
            // One letter again: look past the active option.
            Some(at) if repeated => (first.map(String::from).unwrap_or_default(), at + 1),
            Some(at) => (self.typed.clone(), at),
            None => (self.typed.clone(), 0),
        };
        let count = options.len();
        let found = (0..count)
            .map(|offset| (start + offset) % count)
            .find(|ix| options[*ix].text.to_lowercase().starts_with(&search));
        if let Some(found) = found {
            self.go_to(options, found);
        }
    }

    fn scroll_to_active(&self, options: &[&ListboxOption]) {
        if let Some(at) = self.position(options) {
            let reveal = Reveal::option(at, options.len());
            self.scroll.pending.set(Some(reveal));
        }
    }
}

/// Where an open list has to scroll to show the active option.
#[derive(Clone, Copy)]
enum Reveal {
    /// The first option: all the way, to the padding and any group label
    /// before it.
    Start,
    /// The last option: all the way, to the padding after it.
    End,
    /// An option between them: no further than shows it and its ring.
    Row,
}

impl Reveal {
    /// The move that shows option `at` of `count`.
    fn option(at: usize, count: usize) -> Self {
        if at == 0 {
            Self::Start
        } else if at + 1 == count {
            Self::End
        } else {
            Self::Row
        }
    }
}

/// How far an option list is scrolled, and the move to the active option its
/// next layout owes.
///
/// `ScrollHandle::scroll_to_item` is not enough here. It counts a group as one
/// item, and it stops at the item's own edge, which cuts the ring around an
/// option and leaves the list's padding out of view.
#[derive(Clone, Default)]
pub(crate) struct ListScroll {
    handle: ScrollHandle,
    pending: Rc<Cell<Option<Reveal>>>,
    /// The active option's box in the layout being drawn.
    active: LayoutSlot,
    /// The box of its group's label, when it is the group's first option.
    label: LayoutSlot,
    /// From the top of one row to the top of the next in the last layout.
    pitch: Rc<Cell<Option<Pixels>>>,
}

/// Where a part of the list notes its box as it is laid out.
type LayoutSlot = Rc<Cell<Option<LayoutId>>>;

impl ListScroll {
    /// Goes back to the start, dropping any move still owed.
    pub fn reset(&self) {
        self.pending.set(None);
        self.handle.set_offset(Point::default());
    }

    /// Takes the pitch of the rows about to be laid out, with the place of the
    /// active option among the `count` there are.
    ///
    /// The offset is in pixels, so a list whose rows change under it, because
    /// the application's density or text size does, would leave its active
    /// option out of view. It scrolls to it again.
    pub fn follow_pitch(&self, pitch: Pixels, active: Option<usize>, count: usize) {
        let has_changed = self
            .pitch
            .replace(Some(pitch))
            .is_some_and(|before| before != pitch);
        if has_changed
            && self.pending.get().is_none()
            && let Some(at) = active
        {
            self.pending.set(Some(Reveal::option(at, count)));
        }
    }

    /// `row` as the active option, which the list scrolls to.
    pub fn active_row(&self, row: AnyElement) -> AnyElement {
        ListScrollPart {
            child: row,
            scroll: self.clone(),
            noted_in: Some(self.active.clone()),
        }
        .into_any_element()
    }

    /// `label` as the label of the group the active option comes first in,
    /// which the list shows with the option where there is room for both.
    pub fn active_label(&self, label: AnyElement) -> AnyElement {
        ListScrollPart {
            child: label,
            scroll: self.clone(),
            noted_in: Some(self.label.clone()),
        }
        .into_any_element()
    }

    /// The scrolling element, from a `list` that does not track a handle yet.
    pub fn scroller<E>(&self, list: E) -> AnyElement
    where
        E: StatefulInteractiveElement + IntoElement,
    {
        ListScrollPart {
            child: list
                .overflow_y_scroll()
                .track_scroll(&self.handle)
                .into_any_element(),
            scroll: self.clone(),
            noted_in: None,
        }
        .into_any_element()
    }

    /// Makes the move owed. `viewport`, `row` and `label` are where this
    /// frame's layout put the scroller, the active option and the label it
    /// comes right after, before any scrolling. GPUI limits the offset to the
    /// list's length afterwards.
    fn reveal(
        &self,
        viewport: Bounds<Pixels>,
        row: Bounds<Pixels>,
        label: Option<Bounds<Pixels>>,
        ring: Pixels,
        padding: Pixels,
        to: Reveal,
    ) {
        let offset = self.handle.offset();
        // The offsets that put the option and its ring at either edge, with
        // its group's label at the top one if both fit.
        let bottom = row.bottom() + ring;
        let top = label
            .map(|label| label.top())
            .filter(|top| bottom - *top <= viewport.size.height)
            .unwrap_or(row.top() - ring);
        let at_top = viewport.top() - top;
        let at_bottom = viewport.bottom() - bottom;
        let from = match to {
            Reveal::Start => Pixels::ZERO,
            Reveal::End => {
                if row.size.height + ring + padding <= viewport.size.height {
                    return self.handle.scroll_to_bottom();
                }
                at_bottom
            }
            Reveal::Row => offset.y,
        };
        let y = from.min(at_bottom).max(at_top);
        self.handle.set_offset(point(offset.x, y));
    }
}

/// The active option of a list, its group's label, or the list's scroller
/// around them: the first two note their boxes as they are laid out, and the
/// scroller moves to those boxes before it places its content, so the frame
/// that opens a list is already right.
struct ListScrollPart {
    child: AnyElement,
    scroll: ListScroll,
    /// Where the part notes its box; the scroller has none.
    noted_in: Option<LayoutSlot>,
}

impl Element for ListScrollPart {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        if self.noted_in.is_none() {
            self.scroll.active.set(None);
            self.scroll.label.set(None);
        }
        let layout = self.child.request_layout(window, cx);
        if let Some(slot) = &self.noted_in {
            slot.set(Some(layout));
        }
        (layout, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        if self.noted_in.is_none()
            && let Some(to) = self.scroll.pending.take()
            && let Some(row) = self.scroll.active.get()
        {
            let row = window.layout_bounds(row);
            let label = self.scroll.label.get();
            let label = label.map(|label| window.layout_bounds(label));
            let theme = cx.fluent();
            let ring = crate::focus::snapped_stroke(window, theme.stroke.thick);
            let padding = window.pixel_snap(theme.spacing.horizontal.xs);
            self.scroll.reveal(bounds, row, label, ring, padding, to);
        }
        self.child.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        _: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}

/// The 16px choice mark sets the minimum height of a line in an option.
const OPTION_MARK: Pixels = px(16.);

/// Popup rows follow a compact field. Both larger field tiers use Fluent's
/// standard option layout. Keep virtual row measurement in sync with painting.
#[derive(Clone, Copy)]
pub(crate) struct OptionMetrics {
    pub role: TextRole,
    pub padding_x: Pixels,
    pub padding_y: Pixels,
    pub group_padding_y: Pixels,
    /// Between two rows, and between a group's label and its first option.
    pub gap: Pixels,
}

impl OptionMetrics {
    /// The rows of a compact application touch, as those of its menus do.
    pub fn new(size: FluentSize, cx: &App) -> Self {
        let theme = cx.fluent();
        let gap = if crate::size::is_compact(size, cx) {
            Pixels::ZERO
        } else {
            theme.spacing.vertical.xxs
        };
        if size == FluentSize::Small {
            Self {
                role: TextRole::Caption1,
                padding_x: theme.spacing.horizontal.s_nudge,
                padding_y: theme.spacing.vertical.xs,
                group_padding_y: theme.spacing.vertical.xs,
                gap,
            }
        } else {
            Self {
                role: TextRole::Body1,
                padding_x: theme.spacing.horizontal.s,
                padding_y: theme.spacing.vertical.s_nudge,
                group_padding_y: theme.spacing.vertical.s,
                gap,
            }
        }
    }

    /// The height of an option on one line.
    pub fn height(&self, theme: &FluentTheme) -> Pixels {
        self.role.token(theme).line_height.max(OPTION_MARK) + self.padding_y * 2.
    }

    /// The keyboard's ring for a row of these metrics.
    pub fn ring(&self, window: &Window, theme: &FluentTheme) -> AnyElement {
        let ring = option_ring(window, theme);
        if self.gap > Pixels::ZERO {
            ring
        } else {
            RingOverRows(Some(ring)).into_any_element()
        }
    }

    /// From the top of one such option to the top of the next.
    pub fn pitch(&self, theme: &FluentTheme) -> Pixels {
        self.height(theme) + self.gap
    }
}

/// The ring just outside the active option, as a child of its row.
pub(crate) fn option_ring(window: &Window, theme: &FluentTheme) -> AnyElement {
    crate::focus::outline(
        window,
        px(0.),
        theme.stroke.thick,
        theme.colors.stroke_focus_2,
        theme.radius.medium,
    )
    .into_any_element()
}

/// [`option_ring`] where rows touch and the fill of the next one would cover
/// its lower edge.
///
/// It is painted once the list is: deferred in the layer the list is in.
/// Unlike GPUI's `deferred` it keeps the list's mask, so that it scrolls out of
/// view with its row.
struct RingOverRows(Option<AnyElement>);

impl Element for RingOverRows {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let ring = self.0.as_mut().expect("the ring is laid out once");
        (ring.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        window: &mut Window,
        _: &mut App,
    ) -> Self::PrepaintState {
        if let Some(ring) = self.0.take() {
            let offset = window.element_offset();
            let mask = window.content_mask();
            window.defer_draw(ring, offset, crate::layer::current(), Some(mask));
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        _: &mut Self::PrepaintState,
        _: &mut Window,
        _: &mut App,
    ) {
    }
}

/// What a list needs to draw itself.
pub(crate) struct List {
    pub metrics: OptionMetrics,
    /// What the options' pointer states are kept under: unique to the
    /// control the list belongs to.
    pub owner: ElementId,
    pub truncate_labels: bool,
    pub items: Vec<Item>,
    pub selected: Vec<SharedString>,
    pub multiselect: bool,
    pub active: Option<SharedString>,
    pub keyboard: bool,
    pub label: Option<SharedString>,
    pub scroll: ListScroll,
    pub width: Pixels,
    /// Trigger hitbox for outside-press exemption.
    pub trigger_hitbox: HitboxSlot,
    /// Whether this picker is still open.
    pub is_open: Rc<dyn Fn(&App) -> bool>,
    /// Chooses an option, by value.
    pub on_pick: PickHandler,
    /// Closes the list, for a press outside it and its trigger.
    pub on_dismiss: DismissHandler,
}

/// Hangs an open list below `trigger`, in the window's popup layer.
///
/// The positioner is laid out as an absolutely placed child of whatever
/// holds it, where it has no place of its own: a control that centres its
/// content starts it half a pixel off whenever the list's height and the
/// control's differ by an odd number, which a group's line makes possible.
/// GPUI rounds every box in the list from that half pixel, and one of them
/// comes out a pixel short. Held at its parent's corner the list starts on a
/// whole pixel; where it is drawn is the positioner's business either way.
pub(crate) fn hang_below(
    trigger: Bounds<Pixels>,
    list: impl IntoElement,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let gap = cx.fluent().spacing.vertical.xxs;
    div()
        .absolute()
        .top_0()
        .left_0()
        .child(crate::layer::defer_popup(
            crate::layer::popup(),
            Positioner::side(trigger)
                .placement(Placement::Bottom)
                .align(Align::Start)
                // 2px below the trigger, as Fluent's positioning offsets it.
                .offset(gap)
                .occlude()
                .child(list),
            window,
            cx,
        ))
        .into_any_element()
}

/// The line that ends a group which is not the list's last entry: Fluent UI
/// React's `OptionGroup` draws it as its `:not(:last-child)::after`, and a
/// group that ends the list has none.
///
/// In Fluent it is the group's last flex child: the group's `gap` comes
/// before it, it is a thin stroke under 4px of padding, its side margins
/// carry it across the list's 4px padding to both edges, and it keeps 4px
/// below itself inside the group. Here that room is the group's bottom
/// padding and the line is placed in it, so the group's options are laid
/// out as they are without one.
pub(crate) fn end_with_divider<E>(group: E, gap: Pixels, theme: &FluentTheme) -> E
where
    E: Styled + gpui_kit::ParentElement,
{
    let across = theme.spacing.horizontal.xs;
    let below = theme.spacing.vertical.xs;
    let height = theme.spacing.horizontal.xs + theme.stroke.thin;
    group.relative().pb(gap + height + below).child(
        div()
            .id(part::GROUP_DIVIDER)
            .test_support()
            .absolute()
            .left(-across)
            .right(-across)
            .bottom(below)
            .h(height)
            .border_b(theme.stroke.thin)
            .border_color(theme.colors.neutral_stroke_2),
    )
}

/// The group name each option registers, so its check follows its own
/// press. The nearest ancestor of a name wins, so one name serves every
/// option. The pointer's place is the option's one [`Hover`] answer.
const OPTION_GROUP: &str = "fluent-listbox-option";

impl List {
    /// The open list, hung below `trigger` and as wide as it, in the
    /// window's popup layer.
    pub fn popup(self, trigger: Bounds<Pixels>, window: &mut Window, cx: &App) -> AnyElement {
        let list = self.render(window, cx);
        hang_below(trigger, list, window, cx)
    }

    fn render(self, window: &mut Window, cx: &App) -> impl IntoElement + use<> {
        let theme = cx.fluent();
        let c = &theme.colors;
        let options = flat(&self.items);
        let count = options.len();
        let active = self.active.as_ref();
        let active = active.and_then(|active| options.iter().position(|o| o.value == *active));
        self.scroll
            .follow_pitch(self.metrics.pitch(theme), active, count);
        let mut position = 0;
        let mut groups = 0;
        let mut entries = Vec::with_capacity(self.items.len());
        let last = self.items.len().saturating_sub(1);
        for (at, item) in self.items.iter().enumerate() {
            match item {
                Item::Option(option) => {
                    position += 1;
                    entries.push(self.option(option, position, count, theme, window, cx));
                }
                Item::Group(group) => {
                    let label = div()
                        .id(part::GROUP_LABEL)
                        .test_support()
                        .px(theme.spacing.horizontal.s_nudge)
                        .py(self.metrics.group_padding_y)
                        .child(
                            Text::new(group.label.clone())
                                .presentational(true)
                                .with_role(TextRole::Caption1Strong)
                                .with_color(c.neutral_foreground_3),
                        )
                        .into_any_element();
                    let first = group.options.first().map(|option| &option.value);
                    let label = if first.is_some() && first == self.active.as_ref() {
                        self.scroll.active_label(label)
                    } else {
                        label
                    };
                    let options = group.options.iter().map(|option| {
                        position += 1;
                        self.option(option, position, count, theme, window, cx)
                    });
                    let options: Vec<AnyElement> = options.collect();
                    entries.push(
                        div()
                            .id(ElementId::Name(crate::ids::id_text(format_args!(
                                "group-{groups}"
                            ))))
                            .test_support()
                            .role(Role::Group)
                            .aria_label(group.label.clone())
                            .flex()
                            .flex_col()
                            .gap(self.metrics.gap)
                            .child(label)
                            .children(options)
                            .when(at != last, |this| {
                                end_with_divider(this, self.metrics.gap, theme)
                            })
                            .into_any_element(),
                    );
                    groups += 1;
                }
            }
        }

        let radius = theme.radius.medium;
        // As tall as the window allows; Fluent sizes its list to the room
        // there is, and so does the positioner's clamp.
        let room = window.viewport_size().height - theme.spacing.vertical.s * 2.;
        div()
            .id(part::LISTBOX)
            .test_support()
            .relative()
            .w(self.width)
            .min_w(LISTBOX_MIN_WIDTH)
            .rounded(radius)
            .bg(c.neutral_background_1)
            .shadow(theme.shadows.shadow_16.clone())
            .font_family(theme.font_family.clone())
            .font_features(theme.font_features.clone())
            // A press anywhere outside the list closes it (a primary press on
            // the trigger toggles it; a middle or secondary press on the
            // trigger closes it and passes through). Primary and middle outside
            // presses are consumed once unless they land in another open popup;
            // a secondary press always passes through so a context menu can
            // open in one press.
            .child(crate::menu::light_dismiss_popup(
                px(0.),
                self.trigger_hitbox,
                {
                    let is_open = self.is_open.clone();
                    move |cx| is_open(cx)
                },
                {
                    let dismiss = self.on_dismiss.clone();
                    move |window, cx| dismiss(window, cx)
                },
            ))
            .child(
                self.scroll.scroller(
                    div()
                        .id("listbox-scroll")
                        .role(Role::ListBox)
                        .when_some(self.label, |this, label| this.aria_label(label))
                        .aria_size_of_set(count)
                        .max_h(room)
                        .flex()
                        .flex_col()
                        .gap(self.metrics.gap)
                        .p(theme.spacing.horizontal.xs)
                        .children(entries),
                ),
            )
            // Fluent outlines the list in the transparent stroke, which only
            // high contrast paints. A CSS outline follows the box's corners
            // from outside, so its own corners are wider by its width.
            .child(crate::focus::outline(
                window,
                px(0.),
                theme.stroke.thin,
                c.transparent_stroke,
                radius + theme.stroke.thin,
            ))
    }

    pub(crate) fn option(
        &self,
        option: &ListboxOption,
        position: usize,
        count: usize,
        theme: &FluentTheme,
        window: &mut Window,
        cx: &App,
    ) -> AnyElement {
        let c = &theme.colors;
        let selected = self.selected.contains(&option.value);
        let active = self.active.as_ref() == Some(&option.value);
        let disabled = option.disabled;
        let pointer = Hover::of_part(
            self.owner.clone(),
            ElementId::Name(option.value.clone()),
            window,
        );
        let hovered = !disabled && pointer.is_on();
        let (foreground, hover_foreground, pressed_foreground) = if disabled {
            let color = c.neutral_foreground_disabled;
            (color, color, color)
        } else {
            (
                c.neutral_foreground_1,
                c.neutral_foreground_1_hover,
                c.neutral_foreground_1_pressed,
            )
        };
        let edge = OPTION_MARK;
        let check = if self.multiselect {
            // A checkbox: Fluent UI React's `Option` draws its own, not a
            // `Checkbox`, at 16px with a 12px mark.
            let (fill, stroke, mark) = if selected {
                (
                    c.compound_brand_background,
                    if disabled {
                        c.neutral_foreground_disabled
                    } else {
                        c.compound_brand_background
                    },
                    if disabled {
                        c.neutral_foreground_disabled
                    } else {
                        c.neutral_foreground_inverted
                    },
                )
            } else {
                (
                    c.transparent_background,
                    if disabled {
                        c.neutral_foreground_disabled
                    } else {
                        c.neutral_stroke_accessible
                    },
                    c.transparent_background,
                )
            };
            let radius = theme.radius.small;
            let border = border_on(fill, stroke);
            // A fill under a border of another colour is drawn inside the
            // border, not under it: GPUI anti-aliases a quad's fill and its
            // border separately, and the fill would darken the corners.
            let (outer_fill, inner_fill) = if border == stroke {
                (c.transparent_background, Some(fill))
            } else {
                (fill, None)
            };
            div()
                .id(part::CHECK_ICON)
                .relative()
                .flex()
                .items_center()
                .justify_center()
                .border(theme.stroke.thin)
                .rounded(radius)
                .bg(outer_fill)
                .border_color(if hovered { hover_foreground } else { border })
                .children(inner_fill.map(|fill| {
                    div()
                        .absolute()
                        .inset_0()
                        .rounded(radius - theme.stroke.thin)
                        .bg(fill)
                }))
                .when(!disabled, |this| {
                    this.group_pressed(OPTION_GROUP, |s| s.border_color(pressed_foreground))
                })
                .when(selected, |this| {
                    this.child(
                        svg()
                            .path(IconName::Checkmark12Filled.path())
                            .size(px(12.))
                            .text_color(mark),
                    )
                })
        } else {
            // The mark is there whether or not the option is selected, so
            // the text never moves; it is drawn only when it is.
            div().id(part::CHECK_ICON).when(selected, |this| {
                this.child(
                    svg()
                        .path(IconName::CheckmarkFilled.path())
                        .id("check-mark")
                        .size(edge)
                        .text_color(if hovered {
                            hover_foreground
                        } else {
                            foreground
                        })
                        .when(!disabled, |svg| {
                            svg.group_pressed(OPTION_GROUP, |s| s.text_color(pressed_foreground))
                        }),
                )
            })
        }
        .test_support()
        .flex_none()
        .size(edge)
        // Fluent pulls the mark 2px into the option's padding and keeps 2px
        // after it, on top of the option's gap.
        .ms(-theme.spacing.horizontal.xxs, cx)
        .me(theme.spacing.horizontal.xxs, cx);

        let on_pick = self.on_pick.clone();
        let is_open = self.is_open.clone();
        let value = option.value.clone();
        let text = self.metrics.role.token(theme);
        let row = div()
            .id(ElementId::Name(option.value.clone()))
            .test_support()
            .group(OPTION_GROUP)
            .role(Role::ListBoxOption)
            .aria_label(option.text.clone())
            .aria_selected(selected)
            // AccessKit counts places from 0, unlike ARIA, and the platforms
            // add one; they read the set's size from the list.
            .aria_position_in_set(position - 1)
            .aria_size_of_set(count)
            // Focus stays on the trigger; this is the option it is on.
            .when(active, |this| this.aria_active_descendant())
            .relative()
            .flex_row_dir(cx)
            .items_center()
            .gap(theme.spacing.horizontal.xs)
            .px(self.metrics.padding_x)
            .py(self.metrics.padding_y)
            .rounded(theme.radius.medium)
            .text_size(text.size)
            .line_height(text.line_height)
            .text_color(foreground)
            .hover_on(hovered, |s| {
                s.bg(c.neutral_background_1_hover)
                    .text_color(hover_foreground)
            })
            .when(!disabled, |this| {
                this.cursor_pointer()
                    .active(|s| {
                        s.bg(c.neutral_background_1_pressed)
                            .text_color(pressed_foreground)
                    })
                    .on_click(move |_: &ClickEvent, window, cx| {
                        if !is_open(cx) {
                            return;
                        }
                        on_pick(&value, window, cx)
                    })
            })
            .child(check)
            .child(
                div().flex_1().min_w_0().child(
                    Text::new(option.text.clone())
                        .presentational(true)
                        .with_role(self.metrics.role)
                        .with_tone(TextTone::Inherit)
                        .when(self.truncate_labels, |text| {
                            text.with_id("option-label").truncate()
                        }),
                ),
            )
            // The ring is the option's own, not focus: the keyboard is on
            // this option while focus stays on the trigger.
            .when(active && self.keyboard, |this| {
                this.child(self.metrics.ring(window, theme))
            })
            .a11y_disabled(disabled);
        let row = pointer.track(row).into_any_element();
        if active {
            self.scroll.active_row(row)
        } else {
            row
        }
    }
}

// -- The field a list hangs from ---------------------------------------------

/// The lengths of a field of one size.
pub(crate) struct FieldMetrics {
    /// The control's height with its strokes on both sides.
    pub height: Pixels,
    /// From the stroke to the text.
    pub start: Pixels,
    /// From the chevron to the stroke.
    pub end: Pixels,
    /// Between the text and the chevron, before the chevron's own margin.
    pub gap: Pixels,
    /// The chevron's margin before it.
    pub icon_margin: Pixels,
    pub icon: Pixels,
}

impl FieldMetrics {
    pub fn new(size: FluentSize, theme: &FluentTheme) -> Self {
        let s = &theme.spacing.horizontal;
        // Heights as Input's: 24, 32 and 40 are Fluent's control heights,
        // which are no token. The chevron is the sizeless 20px glyph drawn
        // at the field's icon size, as Fluent UI React draws it.
        match size {
            FluentSize::Small => Self {
                height: px(24.),
                start: s.s,
                end: s.s_nudge,
                gap: s.xxs,
                icon_margin: s.xxs,
                icon: px(16.),
            },
            FluentSize::Medium => Self {
                height: px(32.),
                start: s.m,
                end: s.m_nudge,
                gap: s.xxs,
                icon_margin: s.xxs,
                icon: px(20.),
            },
            FluentSize::Large => Self {
                height: px(40.),
                start: s.m + s.s_nudge,
                end: s.m,
                gap: s.s_nudge,
                icon_margin: s.s_nudge,
                icon: px(24.),
            },
        }
    }
}

/// An element that records its own bounds into `state`'s navigation each
/// frame, and asks for another frame when an open list has to follow them.
pub(crate) fn measure<T: 'static>(
    state: &Entity<T>,
    navigation: fn(&mut T) -> &mut Navigation,
) -> impl IntoElement {
    let state = state.downgrade();
    canvas(
        move |bounds, window, cx| {
            let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
            let follow = state
                .update(cx, |state, _| {
                    let navigation = navigation(state);
                    *navigation.trigger_hitbox.borrow_mut() = Some(hitbox);
                    let changed = navigation.trigger != Some(bounds);
                    navigation.trigger = Some(bounds);
                    changed && navigation.open
                })
                .unwrap_or(false);
            if follow {
                window.request_animation_frame();
            }
        },
        |_, _, window, cx| {
            crate::menu::install_fallback_release_listeners_if_needed(window, cx);
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

// -- The dropdown --------------------------------------------------------------

/// What a dropdown keeps between frames: whether it is open, the option the
/// keyboard is on, and the trigger's focus. The selection is not here: it
/// is the caller's, given to [`Dropdown`] each frame.
pub struct DropdownState {
    group: SharedString,
    focus: FocusHandle,
    pub(crate) navigation: Navigation,
    _blur: Subscription,
}

impl DropdownState {
    /// The state of a closed dropdown.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        // Focus leaving the trigger closes the list, as it does in Fluent.
        let blur = cx.on_blur(&focus, window, |this, window, cx| {
            if this.navigation.open {
                this.navigation.close();
                cx.notify();
                // A blur delivered by the focus phase of a draw cannot
                // schedule one; this refresh runs after that draw and paints
                // the closed list. It is one-shot.
                window.defer(cx, |window, _| window.refresh());
            }
        });
        Self {
            focus,
            group: crate::ids::id_text(format_args!("fluent-dropdown-{}", cx.entity_id())),
            navigation: Navigation::default(),
            _blur: blur,
        }
    }

    /// Whether the list is open.
    pub fn is_open(&self) -> bool {
        self.navigation.open
    }

    /// Opens or closes the list. Opened this way no option is active until
    /// the keyboard moves to one.
    pub fn set_open(&mut self, open: bool, cx: &mut Context<Self>) {
        if open {
            self.navigation.mark_open();
        } else {
            self.navigation.close();
        }
        cx.notify();
    }

    /// The value of the option the keyboard is on.
    pub fn active(&self) -> Option<&SharedString> {
        self.navigation.active.as_ref()
    }

    fn navigation(&mut self) -> &mut Navigation {
        &mut self.navigation
    }
}

impl Focusable for DropdownState {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// A Fluent 2 dropdown: a button showing the chosen option, which opens a
/// list to choose from.
///
/// The selection is controlled: it comes in through
/// [`selected_values`](Self::selected_values) and the dropdown reports the
/// one it would like next through [`on_change`](Self::on_change), or, where
/// one option is chosen at a time, the option through
/// [`on_select`](Self::on_select). Whether it is open is kept in the
/// [`DropdownState`] the caller retains, which also owns the trigger's focus
/// (it is [`Focusable`]):
///
/// ```ignore
/// let state = cx.new(|cx| DropdownState::new(window, cx));
/// Dropdown::new("fruit", &state)
///     .option(ListboxOption::new("apple", "Apple"))
///     .option(ListboxOption::new("pear", "Pear"))
///     .selected_values([self.fruit.clone()])
///     .on_select(cx.listener(|this, value: &SharedString, _, cx| {
///         this.fruit = value.clone();
///         cx.notify();
///     }))
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct Dropdown {
    id: ElementId,
    pub(crate) state: Entity<DropdownState>,
    items: Vec<Item>,
    selected: Vec<SharedString>,
    display_text: Option<SharedString>,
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

impl Dropdown {
    /// A dropdown with no options, over the state the caller retains.
    pub fn new(id: impl Into<ElementId>, state: &Entity<DropdownState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            items: Vec::new(),
            selected: Vec::new(),
            display_text: None,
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
    /// dropdown.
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

    /// The text the button shows. Without it, the texts of the chosen
    /// options, joined by commas. (Fluent's prop for this is `value`; here
    /// an option's value is its key, so the text has its own name.)
    pub fn display_text(mut self, text: impl Into<SharedString>) -> Self {
        self.display_text = Some(text.into());
        self
    }

    /// What the button shows while nothing is chosen.
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    /// The narrowest the control may be laid out. It is 250px unless set,
    /// which is Fluent's own minimum for a field; a toolbar or a narrow panel
    /// that has less room than that passes a smaller one, and the value is
    /// then truncated to fit. The open list keeps its own minimum of 160px.
    ///
    /// A width set through [`Styled`] lands on the control's outer box and
    /// cannot go below this minimum, so this is the only way to a narrower
    /// dropdown.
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

    /// Lets several options be chosen, each with a checkbox. The list stays
    /// open while they are.
    pub fn multiselect(mut self, multiselect: bool) -> Self {
        self.multiselect = multiselect;
        self
    }

    /// Whether several options can be chosen.
    pub fn is_multiselect(&self) -> bool {
        self.multiselect
    }

    /// Puts a button that clears the selection in place of the chevron
    /// while something is chosen. Delete and Backspace on the trigger clear
    /// it too.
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

    /// Shows the dropdown without letting it be opened.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether the dropdown is disabled.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// The name assistive technology reads for the dropdown, and for its
    /// list.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Reports the selection the dropdown would like next: every chosen
    /// value, or none when the selection is cleared. It does not apply it:
    /// give it back through [`selected_values`](Self::selected_values).
    pub fn on_change(
        mut self,
        handler: impl Fn(&[SharedString], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Reports the value of the option that was chosen, for a dropdown
    /// where one option is chosen at a time: the caller need not unpack a
    /// set of one. It is not called in a multiselect dropdown, nor when the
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

impl Sizable for Dropdown {
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = Some(size);
        self
    }
}

impl Styled for Dropdown {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// The printable text a key typed, for typeahead.
pub(crate) fn typed_text(event: &KeyDownEvent) -> Option<&str> {
    let keystroke = &event.keystroke;
    let modifiers = &keystroke.modifiers;
    if modifiers.control || modifiers.alt || modifiers.platform || modifiers.function {
        return None;
    }
    keystroke
        .key_char
        .as_deref()
        .filter(|text| !text.is_empty() && text.chars().all(|c| !c.is_control() && c != ' '))
}

impl RenderOnce for Dropdown {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.fluent();
        let size = crate::size::resolve_control_size(self.size, cx);
        let look = FieldLook::new(self.appearance, self.invalid, theme);
        let metrics = FieldMetrics::new(size, theme);
        let text = TextRole::for_control(size).token(theme);
        let font_family = theme.font_family.clone();
        let font_features = theme.font_features.clone();

        let disabled = self.disabled;
        if disabled && self.state.read(cx).navigation.open {
            self.state.update(cx, |state, _| state.navigation.close());
        }
        let (focus, open, active, keyboard, scroll, trigger, group) = {
            let state = self.state.read(cx);
            let navigation = &state.navigation;
            (
                state.focus.clone(),
                navigation.open && !disabled,
                navigation.active.clone(),
                navigation.keyboard,
                navigation.scroll.clone(),
                navigation.trigger,
                state.group.clone(),
            )
        };
        let focused = !disabled && focus.is_focused(window);

        let options: Vec<ListboxOption> = flat(&self.items).into_iter().cloned().collect();
        let chosen_text: Option<SharedString> = self.display_text.clone().or_else(|| {
            let texts: Vec<&str> = options
                .iter()
                .filter(|option| self.selected.contains(&option.value))
                .map(|option| option.text.as_ref())
                .collect();
            (!texts.is_empty()).then(|| texts.join(", ").into())
        });
        let has_value = !self.selected.is_empty() || self.display_text.is_some();
        let show_clear = self.clearable && has_value && !disabled;

        let state = self.state.clone();
        let selected = Rc::new(self.selected.clone());
        let on_change = self.on_change.clone();
        let on_select = self.on_select.clone();
        let multiselect = self.multiselect;

        let weak_state = state.downgrade();
        // Chooses an option: replaces or toggles it in the selection, and
        // closes a single-select list on the trigger. Keyboard toggles in a
        // multiselect list announce the option's new state; pointer clicks
        // stay silent.
        let pick: ToggleHandler = {
            let state = weak_state.clone();
            let selected = selected.clone();
            let options = options.clone();
            let on_change = on_change.clone();
            let on_select = on_select.clone();
            let focus = focus.clone();
            Rc::new(
                move |value: &SharedString,
                      by_keyboard: bool,
                      window: &mut Window,
                      cx: &mut App| {
                    let Some(option) = options.iter().find(|option| option.value == *value) else {
                        return;
                    };
                    if option.disabled {
                        return;
                    }
                    let change = SelectionChange::new(&selected, value, multiselect);
                    let Ok(()) = state.update(cx, |state, cx| {
                        state.navigation.active = Some(value.clone());
                        if !multiselect {
                            state.navigation.close();
                        } else {
                            state.navigation.announce_toggle(by_keyboard, change, None);
                        }
                        cx.notify();
                    }) else {
                        return;
                    };
                    if let Some(on_change) = on_change.as_ref() {
                        on_change(&change.apply(&selected, value), window, cx);
                    }
                    if !multiselect {
                        if let Some(on_select) = on_select.as_ref() {
                            on_select(value, window, cx);
                        }
                        focus.focus(window, cx);
                    }
                },
            )
        };

        let pointer = Hover::of(self.id.clone(), window);
        let (sides, bottom) = look.overlays(disabled, focused, pointer.is_on(), &group);
        let foreground = if disabled {
            look.disabled_foreground
        } else if chosen_text.is_some() {
            look.foreground
        } else {
            look.placeholder
        };
        let icon_color = if disabled {
            look.disabled_foreground
        } else {
            look.icon
        };
        let shown_text = chosen_text
            .clone()
            .or_else(|| self.placeholder.clone())
            .unwrap_or_default();

        let rtl = LayoutDirection::global(cx).is_rtl();
        let button = div()
            .id(part::BUTTON)
            .test_support()
            .flex_1()
            .min_w_0()
            .h(metrics.height - look.stroke_thin * 2.)
            .flex_row_dir(cx)
            .items_center()
            .gap(metrics.gap)
            .ps(metrics.start, cx)
            .pe(metrics.end, cx)
            .when(!disabled, |this| {
                let state = weak_state.clone();
                let focus = focus.clone();
                let selected = selected.clone();
                let options = options.clone();
                this.cursor_pointer()
                    .on_mouse_down(MouseButton::Left, {
                        let focus = focus.clone();
                        move |_, window, cx| focus.focus(window, cx)
                    })
                    .on_click(move |_: &ClickEvent, window, cx| {
                        // The button handled the click: a clickable row
                        // the field sits in does not hear it too.
                        cx.stop_propagation();
                        let options: Vec<&ListboxOption> = options.iter().collect();
                        let _ = state.update(cx, |state, cx| {
                            if state.navigation.open {
                                state.navigation.close();
                            } else {
                                state.navigation.open_on(&options, &selected, false);
                            }
                            cx.notify();
                        });
                        focus.focus(window, cx);
                    })
            })
            .when(disabled, |this| this.cursor_not_allowed())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .when(rtl, |this| this.text_right())
                    .text_color(foreground)
                    .child(shown_text),
            )
            .when(!show_clear, |this| {
                this.child(
                    svg()
                        .path(IconName::ChevronDown.path())
                        .id(part::EXPAND_ICON)
                        .test_support()
                        .flex_none()
                        .size(metrics.icon)
                        .ms(metrics.icon_margin, cx)
                        .text_color(icon_color),
                )
            });

        let clear = show_clear.then(|| {
            let on_change = on_change.clone();
            let state = weak_state.clone();
            let focus = focus.clone();
            div()
                .id(part::CLEAR_BUTTON)
                .test_support()
                .role(Role::Button)
                .aria_label(
                    TextOverrides::current(cx).label(Msg::ClearSelection, "Clear selection"),
                )
                .flex()
                .flex_none()
                .size(metrics.icon)
                .ms(metrics.icon_margin, cx)
                .me(metrics.end, cx)
                .cursor_pointer()
                .child(
                    Icon::new(dismiss_icon(IconName::Dismiss, size, cx))
                        .into_svg(IconSlot::at(metrics.icon, size, cx), icon_color)
                        .id("glyph")
                        .test_support(),
                )
                .on_click(move |_: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    let _ = state.update(cx, |state, cx| {
                        state.navigation.mute_announcement();
                        cx.notify();
                    });
                    if let Some(on_change) = on_change.as_ref() {
                        on_change(&[], window, cx);
                    }
                    focus.focus(window, cx);
                })
        });

        let status = option_status(&state, &options, &self.selected, disabled, window, cx);

        let (trigger_hitbox, painted_opening) = {
            let nav = &state.read(cx).navigation;
            (nav.trigger_hitbox.clone(), nav.opening)
        };
        *trigger_hitbox.borrow_mut() = None;
        let list = (open && trigger.is_some()).then(|| List {
            metrics: OptionMetrics::new(self.listbox_size.unwrap_or(size), cx),
            owner: ElementId::View(state.entity_id()),
            truncate_labels: false,
            items: self.items.clone(),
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
            on_pick: Rc::new({
                let pick = pick.clone();
                move |value, window, cx| pick(value, false, window, cx)
            }),
            on_dismiss: Rc::new({
                let weak = weak_state.clone();
                move |_, cx| {
                    let _ = weak.update(cx, |state, cx| {
                        state.navigation.close();
                        cx.notify();
                    });
                }
            }),
        });
        let list = list
            .zip(trigger)
            .map(|(list, bounds)| list.popup(bounds, window, cx));

        let trigger = Select::new(self.id)
            .open(open)
            .disabled(disabled)
            .focus_handle(&focus)
            // Focus stays on the trigger while the keyboard is in the list.
            .content_focus_handle(&focus)
            .when_some(self.accessibility_label.clone(), |this, label| {
                this.accessibility_label(label)
            })
            .accessibility_value(chosen_text.unwrap_or_default())
            .on_open_change({
                let state = weak_state.clone();
                let selected = selected.clone();
                let options = options.clone();
                // Select asks to open only for a key or an accessible
                // activation; a pointer opens the list from the button.
                move |open, _, cx| {
                    let options: Vec<&ListboxOption> = options.iter().collect();
                    let _ = state.update(cx, |state, cx| {
                        if open {
                            state.navigation.open_on(&options, &selected, true);
                        } else {
                            state.navigation.close();
                        }
                        cx.notify();
                    });
                }
            })
            .on_confirm({
                let state = weak_state.clone();
                let pick = pick.clone();
                move |window, cx| {
                    let Some(state) = state.upgrade() else {
                        return;
                    };
                    let active = state.read(cx).navigation.active.clone();
                    match active {
                        Some(value) => pick(&value, true, window, cx),
                        None => state.update(cx, |state, cx| {
                            state.navigation.close();
                            cx.notify();
                        }),
                    }
                }
            })
            .relative()
            .flex_row_dir(cx)
            .items_center()
            .flex_1()
            .min_w(self.min_width)
            .pt(look.side_stroke())
            .px(look.side_stroke())
            .pb(look.stroke_thin)
            .rounded(look.radius)
            .bg(if disabled {
                look.disabled_background
            } else {
                look.background
            })
            .text_size(text.size)
            .line_height(text.line_height)
            .font_family(font_family)
            .font_features(font_features)
            .child(button)
            .children(clear)
            .children(sides)
            .child(bottom)
            .child(measure(&self.state, DropdownState::navigation))
            .children(status)
            .children(list);

        let keys_options = Rc::new(options);
        let root = div()
            .id(part::TRIGGER)
            .test_support()
            .group(group)
            .key_context(LIST_CONTEXT)
            .flex()
            .when(
                self.style.flex_shrink != Some(0.)
                    && (self.min_width < FIELD_MIN_WIDTH || self.style.max_size.width.is_some()),
                |this| this.min_w(self.min_width),
            )
            .when(!disabled, |this| {
                let step = |delta: isize| {
                    let state = weak_state.clone();
                    let options = keys_options.clone();
                    move |window: &mut Window, cx: &mut App| {
                        let Some(state) = state.upgrade() else {
                            return;
                        };
                        let options: Vec<&ListboxOption> = options.iter().collect();
                        let open = state.read(cx).navigation.open;
                        if open {
                            state.update(cx, |state, cx| {
                                state.navigation.step(&options, delta);
                                cx.notify();
                            });
                            cx.stop_propagation();
                        }
                        let _ = window;
                    }
                };
                let up = step(-1);
                let down = step(1);
                let edge = |last: bool| {
                    let state = weak_state.clone();
                    let options = keys_options.clone();
                    move |cx: &mut App| {
                        let options: Vec<&ListboxOption> = options.iter().collect();
                        let _ = state.update(cx, |state, cx| {
                            if state.navigation.open {
                                let index = if last {
                                    options.len().saturating_sub(1)
                                } else {
                                    0
                                };
                                state.navigation.go_to(&options, index);
                                cx.notify();
                            } else {
                                cx.propagate();
                            }
                        });
                    }
                };
                let first = edge(false);
                let last = edge(true);
                let type_state = weak_state.clone();
                let type_options = keys_options.clone();
                let selected = selected.clone();
                let clearable = self.clearable && has_value;
                let clear_change = on_change.clone();
                // While the list is open, Up and Down move the active option
                // and go no further; closed, they reach Select, which opens
                // it on the selected option and propagates, so the bubble
                // handlers below consume them after it opens.
                this.capture_action(move |_: &SelectUp, window, cx| up(window, cx))
                    .capture_action(move |_: &SelectDown, window, cx| down(window, cx))
                    .on_action(|_: &SelectUp, _, _| {})
                    .on_action(|_: &SelectDown, _, _| {})
                    .on_action(move |_: &FirstOption, _, cx| first(cx))
                    .on_action(move |_: &LastOption, _, cx| last(cx))
                    .on_key_down(move |event: &KeyDownEvent, window, cx| {
                        let key = event.keystroke.key.as_str();
                        if clearable && matches!(key, "backspace" | "delete") {
                            let _ = type_state.update(cx, |state, cx| {
                                state.navigation.mute_announcement();
                                cx.notify();
                            });
                            if let Some(on_change) = clear_change.as_ref() {
                                on_change(&[], window, cx);
                            }
                            cx.stop_propagation();
                            return;
                        }
                        let Some(typed) = typed_text(event) else {
                            return;
                        };
                        let options: Vec<&ListboxOption> = type_options.iter().collect();
                        let now = cx.background_executor().now();
                        let _ = type_state.update(cx, |state, cx| {
                            if !state.navigation.open {
                                state.navigation.open_on(&options, &selected, true);
                            }
                            state.navigation.type_ahead(&options, typed, now);
                            cx.notify();
                        });
                        cx.stop_propagation();
                    })
            })
            .child(trigger)
            .refine_style(&self.style);
        pointer.track(root)
    }
}

#[cfg(test)]
mod tests {
    use crate::live_status::write_live_status;
    use gpui_kit::{Role, SharedString, accesskit};

    use super::{ListboxOption, Navigation, OptionDescriptor, format_option_announcement};

    #[test]
    fn polite_status_sets_live_label_and_value_and_omits_them_when_empty() {
        let mut active = accesskit::Node::new(Role::Status);
        write_live_status(
            &mut active,
            accesskit::Live::Polite,
            Some("Ana Lopez, 1 of 6"),
        );
        assert_eq!(active.live(), Some(accesskit::Live::Polite));
        assert_eq!(active.label(), Some("Ana Lopez, 1 of 6"));
        assert_eq!(active.value(), Some("Ana Lopez, 1 of 6"));

        let mut silent = accesskit::Node::new(Role::Status);
        write_live_status(&mut silent, accesskit::Live::Polite, None);
        assert_eq!(silent.live(), None);
        assert_eq!(silent.label(), None);
        assert_eq!(silent.value(), None);

        let mut blank = accesskit::Node::new(Role::Status);
        write_live_status(&mut blank, accesskit::Live::Polite, Some(""));
        assert_eq!(blank.live(), None);
        assert_eq!(blank.label(), None);
        assert_eq!(blank.value(), None);
    }

    #[test]
    fn option_announcement_formats_state_and_suppresses_selection_echo() {
        assert_eq!(
            format_option_announcement(&Default::default(), "Apple", 1, 4, false, false),
            "Apple, 1 of 4"
        );
        assert_eq!(
            format_option_announcement(&Default::default(), "Banana", 2, 4, true, false),
            "Banana, selected, 2 of 4"
        );
        assert_eq!(
            format_option_announcement(&Default::default(), "Cherry", 4, 4, false, true),
            "Cherry, disabled, 4 of 4"
        );
        assert_eq!(
            format_option_announcement(&Default::default(), "Cherry", 4, 4, true, true),
            "Cherry, selected, disabled, 4 of 4"
        );

        let a = ListboxOption::new("a", "Apple");
        let b = ListboxOption::new("b", "Banana");
        let opts = [&a, &b];
        let mut nav = Navigation::default();

        // Pointer open stays silent.
        nav.open_on(&opts, &[], false);
        let key_a = SharedString::from("a");
        assert_eq!(
            nav.resolve_announcement(
                Default::default(),
                true,
                Some(OptionDescriptor {
                    key: &key_a,
                    name: "Apple",
                    position: 1,
                    count: 2,
                    selected: false,
                    disabled: false,
                }),
            ),
            None
        );

        // Keyboard open announces; external selection flip without navigation does not echo.
        nav.open_on(&opts, &[], true);
        assert_eq!(
            nav.resolve_announcement(
                Default::default(),
                true,
                Some(OptionDescriptor {
                    key: &key_a,
                    name: "Apple",
                    position: 1,
                    count: 2,
                    selected: false,
                    disabled: false,
                }),
            ),
            Some("Apple, 1 of 2".into())
        );
        assert_eq!(
            nav.resolve_announcement(
                Default::default(),
                true,
                Some(OptionDescriptor {
                    key: &key_a,
                    name: "Apple",
                    position: 1,
                    count: 2,
                    selected: true,
                    disabled: false,
                }),
            ),
            Some("Apple, 1 of 2".into())
        );

        // A language switch also invalidates a cached announcement.
        let catalogue = crate::TextOverrides::new(|key| match key {
            crate::BuiltinText::OptionAnnouncement {
                name,
                position,
                count,
                ..
            } => Some(format!("{position} sur {count} • {name}").into()),
            _ => None,
        });
        assert_eq!(
            nav.resolve_announcement(
                catalogue,
                true,
                Some(OptionDescriptor {
                    key: &key_a,
                    name: "Apple",
                    position: 1,
                    count: 2,
                    selected: true,
                    disabled: false,
                }),
            ),
            Some("1 sur 2 • Apple".into())
        );

        // Renaming or disabling the highlighted option invalidates the cache.
        assert_eq!(
            nav.resolve_announcement(
                Default::default(),
                true,
                Some(OptionDescriptor {
                    key: &key_a,
                    name: "Apricot",
                    position: 1,
                    count: 2,
                    selected: true,
                    disabled: true,
                }),
            ),
            Some("Apricot, selected, disabled, 1 of 2".into())
        );
    }
}
