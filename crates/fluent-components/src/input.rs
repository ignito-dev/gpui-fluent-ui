//! Input: a single-line text field, and what the other text fields share
//! with it.

use std::{
    cell::RefCell,
    collections::HashMap,
    rc::{Rc, Weak},
};

use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
pub use gpui_kit::base::input::{InputEvent, InputState};
use gpui_kit::base::{
    InputBase, LayoutDirection, LogicalStyledExt as _, RoleOverride, StyledExt as _,
    TestSupportExt as _,
    input::{Enter, InputAccessibility, InputBaseState, InputEditorStyle, InputModeKind},
};
use gpui_kit::{
    AnyElement, App, ElementId, Entity, EntityId, FontFeatures, Global, GlobalElementId, Hsla,
    InteractiveElement as _, IntoElement, ParentElement as _, Pixels, RenderOnce, Role,
    SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, Subscription,
    TextAlign, Window, WindowId, div, prelude::FluentBuilder as _, px,
};

use crate::pointer::Hover;
use crate::{FluentSize, Sizable, TextRole};

/// Remembers which text alignment a control last applied to a given
/// [`InputState`], stored in GPUI element state under the control's own id.
#[derive(Clone, Copy)]
struct AppliedTextAlign {
    state: EntityId,
    align: Option<TextAlign>,
}

/// Tracks the alignment gpui-fluent last wrote to each live [`InputState`], so
/// a retained state that is hidden and later remounted in unstyled LTR can
/// still distinguish a library-applied alignment from a caller-applied one.
/// Entries are removed automatically when the entity is released.
#[derive(Default)]
struct StateAlignRegistry {
    entries: HashMap<EntityId, (TextAlign, Subscription)>,
}

impl Global for StateAlignRegistry {}

impl StateAlignRegistry {
    fn get(state_id: EntityId, cx: &App) -> Option<TextAlign> {
        cx.try_global::<Self>()
            .and_then(|reg| reg.entries.get(&state_id).map(|(align, _)| *align))
    }

    fn set(state: &Entity<InputState>, align: TextAlign, cx: &mut App) {
        let state_id = state.entity_id();
        let has_entry = cx
            .try_global::<Self>()
            .is_some_and(|reg| reg.entries.contains_key(&state_id));
        if has_entry {
            if let Some((stored, _)) = cx.global_mut::<Self>().entries.get_mut(&state_id) {
                *stored = align;
            }
            return;
        }
        let sub = cx.observe_release(state, move |_, cx| {
            if cx.has_global::<Self>() {
                cx.global_mut::<Self>().entries.remove(&state_id);
            }
        });
        cx.default_global::<Self>()
            .entries
            .insert(state_id, (align, sub));
    }

    fn clear(state_id: EntityId, cx: &mut App) {
        if cx.has_global::<Self>() {
            cx.global_mut::<Self>().entries.remove(&state_id);
        }
    }
}

/// Computes a single-line control's desired text alignment and updates
/// [`InputState::set_text_align`] only when this control's own answer changes
/// (or when a fresh unstyled LTR mount inherits a state that gpui-fluent
/// previously aligned and no caller has since overwritten).
///
/// Returns `Some(current_state_align)` when the control has an alignment
/// answer (an explicit `Styled` alignment or RTL), so live and disabled text
/// always share the same edge even after a direct caller write to `InputState`.
/// Returns `None` in unstyled LTR so disabled text keeps `main`'s inherited
/// alignment and intrinsic picker bounds.
pub(crate) fn sync_text_align(
    control_id: &ElementId,
    style: &StyleRefinement,
    state: &Entity<InputState>,
    window: &mut Window,
    cx: &mut App,
) -> Option<TextAlign> {
    let desired = style.text.text_align.or_else(|| {
        LayoutDirection::global(cx)
            .is_rtl()
            .then_some(TextAlign::Right)
    });
    let state_id = state.entity_id();
    let key: ElementId = (control_id.clone(), "fluent-text-align").into();
    let prev_for_state = window.with_global_id(key, |global_id, window| {
        window.with_element_state(global_id, |prev: Option<AppliedTextAlign>, _| {
            let prev_for_state = prev.filter(|p| p.state == state_id).map(|p| p.align);
            (
                prev_for_state,
                AppliedTextAlign {
                    state: state_id,
                    align: desired,
                },
            )
        })
    });

    match (desired, prev_for_state) {
        (Some(align), prev) if prev != Some(Some(align)) => {
            state.update(cx, |state, cx| state.set_text_align(align, cx));
            StateAlignRegistry::set(state, align, cx);
        }
        (None, Some(Some(_))) => {
            state.update(cx, |state, cx| state.set_text_align(TextAlign::Left, cx));
            StateAlignRegistry::clear(state_id, cx);
        }
        (None, None) => {
            if let Some(recorded) = StateAlignRegistry::get(state_id, cx) {
                let current = state.read(cx).presentation().text_align();
                if current == recorded {
                    state.update(cx, |state, cx| state.set_text_align(TextAlign::Left, cx));
                }
                StateAlignRegistry::clear(state_id, cx);
            }
        }
        _ => {}
    }

    desired.map(|_| state.read(cx).presentation().text_align())
}

/// Applies a resolved [`TextAlign`] to a styled element.
pub(crate) fn apply_text_align<S: Styled>(style: S, align: TextAlign) -> S {
    match align {
        TextAlign::Left => style.text_left(),
        TextAlign::Center => style.text_center(),
        TextAlign::Right => style.text_right(),
    }
}

/// The element ids of an input's parts, below the input frame's own id.
///
/// With `test-support` each part is observed under its id, so a UI test or
/// the screenshot harness can find the box the part was laid out at.
pub mod part {
    /// The box the text is laid out in, inside the frame's stroke and the
    /// field's padding: the content box of Fluent UI React's `input` slot.
    pub const FIELD: &str = "field";
    /// What [`Input::before`](super::Input::before) was given, in the slot
    /// that sizes to it: Fluent UI React's `contentBefore`.
    pub const CONTENT_BEFORE: &str = "contentBefore";
    /// What [`Input::after`](super::Input::after) was given: Fluent UI
    /// React's `contentAfter`.
    pub const CONTENT_AFTER: &str = "contentAfter";
}

/// How an input's surface is drawn.
///
/// Fluent 2 gives a text field four appearances. All four share the focus
/// underline; they differ in the fill and which strokes they keep.
///
/// Fluent may add an appearance, so a `match` on this outside the library
/// needs a wildcard arm.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum InputAppearance {
    /// A stroke on all four sides, with the bottom stroke darker. The default.
    #[default]
    Outline,
    /// Only the bottom stroke, and square corners.
    Underline,
    /// A filled field on the darker neutral, with no visible stroke outside
    /// high contrast.
    FilledDarker,
    /// A filled field on the lighter neutral, with no visible stroke outside
    /// high contrast.
    FilledLighter,
}

/// The modifiers of an Enter press in an [`Input`], as Base reports them.
///
/// Base's [`InputEvent::PressEnter`] carries only whether Shift was held and
/// whether the platform's secondary modifier was: Command on macOS, Control
/// on Windows and Linux. It does not report Alt or the function key, so this
/// type does not either.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct InputEnter {
    secondary: bool,
    shift: bool,
}

impl InputEnter {
    /// Whether the platform's secondary modifier was held: Command on macOS,
    /// Control on Windows and Linux.
    pub fn secondary(&self) -> bool {
        self.secondary
    }

    /// Whether Shift was held.
    pub fn shift(&self) -> bool {
        self.shift
    }
}

/// What an `on_change` of a text field is called with: the text after the
/// edit.
pub(crate) type ChangeHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// What an `on_enter` of a text field is called with: the modifiers of the
/// Enter press.
pub(crate) type EnterHandler = Rc<dyn Fn(&InputEnter, &mut Window, &mut App)>;

/// The handler of one `Input`, read by the press that delivers it.
type EnterSlot = RefCell<Option<EnterHandler>>;

/// The `on_enter` handlers of every `Input` drawn over one `InputState` in a
/// frame, so a press reaches all of them once, whichever of their frames the
/// key dispatch passes through.
#[derive(Default)]
struct EnterHandlers {
    /// Each Input's slot, by the Input's global element id, which tells even
    /// Inputs with the same local id in different containers apart.
    slots: RefCell<Vec<(GlobalElementId, Weak<EnterSlot>)>>,
}

/// The `EnterHandlers` of each state being drawn, by window and state, so
/// Inputs in different wrappers still share one.
#[derive(Default)]
struct EnterRegistry {
    states: RefCell<HashMap<(WindowId, EntityId), Rc<EnterHandlers>>>,
}

impl Global for EnterRegistry {}

impl EnterHandlers {
    fn has_live_slots(&self) -> bool {
        self.slots
            .borrow()
            .iter()
            .any(|(_, weak)| weak.strong_count() > 0)
    }

    fn register(&self, id: GlobalElementId, slot: &Rc<EnterSlot>) {
        let mut slots = self.slots.borrow_mut();
        // An Input that left the frame drops its slot when the frame is
        // cleared, before the next press in the same update.
        slots.retain(|(_, weak)| weak.strong_count() > 0);
        match slots.iter_mut().find(|(existing, _)| *existing == id) {
            Some((_, weak)) => *weak = Rc::downgrade(slot),
            None => slots.push((id, Rc::downgrade(slot))),
        }
    }

    fn deliver(&self, action: &Enter, window: &mut Window, cx: &mut App) {
        // Cloned out before any runs: a handler that renders must not find the
        // registry borrowed.
        let handlers: Vec<EnterHandler> = {
            let mut slots = self.slots.borrow_mut();
            slots.retain(|(_, weak)| weak.strong_count() > 0);
            slots
                .iter()
                .filter_map(|(_, weak)| weak.upgrade())
                .filter_map(|slot| slot.borrow().clone())
                .collect()
        };
        let enter = InputEnter {
            secondary: action.secondary,
            shift: action.shift,
        };
        for handler in handlers {
            handler(&enter, window, cx);
        }
    }
}

/// The subscription behind a text field's `on_change`, kept in element state
/// for as long as the field is rendered.
struct ChangeRelay {
    /// The handler of the latest render. The subscription is made once and
    /// the handler is new every frame, so the one reads the other from here.
    handler: Rc<RefCell<Option<ChangeHandler>>>,
    _subscription: Subscription,
}

/// Calls `handler` with the state's text after each [`InputEvent::Change`],
/// for as long as the field that asked keeps being rendered. `None` stops
/// the calls.
pub(crate) fn relay_change<M: InputModeKind>(
    state: &Entity<InputBaseState<M>>,
    handler: Option<ChangeHandler>,
    window: &mut Window,
    cx: &mut App,
) {
    window.with_global_id(
        ("fluent-input-change", state.entity_id()).into(),
        |global_id, window| {
            window.with_element_state(global_id, |relay: Option<ChangeRelay>, window| {
                let relay = relay.unwrap_or_else(|| {
                    let slot: Rc<RefCell<Option<ChangeHandler>>> = Rc::default();
                    let subscription = window.subscribe(state, cx, {
                        let slot = slot.clone();
                        move |state, event: &InputEvent, window, cx| {
                            if !matches!(event, InputEvent::Change) {
                                return;
                            }
                            // Cloned out, so a handler that causes a render does not find
                            // the slot borrowed.
                            let handler = slot.borrow().clone();
                            if let Some(handler) = handler {
                                let value = state.read(cx).value();
                                handler(&value, window, cx);
                            }
                        }
                    });
                    ChangeRelay {
                        handler: slot,
                        _subscription: subscription,
                    }
                });
                *relay.handler.borrow_mut() = handler;
                ((), relay)
            })
        },
    );
}

/// A Fluent 2 single-line text field.
///
/// Editing, selection, the caret, history, keyboard and accessibility belong to
/// [`gpui_kit::base::input::InputState`]; this type owns the frame Fluent draws
/// around them, and projects Fluent's colours onto the parts of the editor a
/// frame cannot reach — the placeholder, the selection wash and the caret.
///
/// The state is retained by the caller:
///
/// ```ignore
/// let query = cx.new(|cx| InputState::new(window, cx).placeholder("Search"));
/// Input::new(&query).large()
/// ```
///
/// The text is read from the state, `query.read(cx).value()`, and a change
/// is heard either through [`on_change`](Self::on_change) or by subscribing
/// to the state's [`InputEvent`].
#[derive(IntoElement)]
#[must_use]
pub struct Input {
    id: Option<ElementId>,
    state: Entity<InputState>,
    appearance: InputAppearance,
    size: Option<FluentSize>,
    invalid: bool,
    before: Option<AnyElement>,
    after: Option<AnyElement>,
    pub(crate) accessibility_label: Option<SharedString>,
    role: Option<Role>,
    expanded: Option<bool>,
    on_change: Option<ChangeHandler>,
    on_enter: Option<EnterHandler>,
    default_action_on_enter: bool,
    /// Optional minimum width reserved for the editable `FIELD` slot when an
    /// owner (such as `FindBar`) allows `after` content to shrink and truncate.
    field_min_width: Option<Pixels>,
    /// Allows `CONTENT_AFTER` to shrink (`flex-initial min-w-0 overflow-hidden`)
    /// so long inline status messages truncate inside the field rather than
    /// overflowing it.
    after_shrink: bool,
    /// Whether plain Up / Down may pass out of a single-line field to an
    /// enclosing row collection. Disabled by composite pickers/bars that embed
    /// `Input` (`DatePicker`, `CommandPalette`, `FindBar`).
    vertical_arrow_passthrough: bool,
    style: StyleRefinement,
}

impl Input {
    /// An outline, medium field over `state`.
    pub fn new(state: &Entity<InputState>) -> Self {
        Self {
            id: None,
            state: state.clone(),
            appearance: InputAppearance::default(),
            size: None,
            invalid: false,
            before: None,
            after: None,
            accessibility_label: None,
            role: None,
            expanded: None,
            on_change: None,
            on_enter: None,
            default_action_on_enter: true,
            field_min_width: None,
            after_shrink: false,
            vertical_arrow_passthrough: true,
            style: StyleRefinement::default(),
        }
    }

    /// Reserves a minimum width for the editable [`part::FIELD`] slot instead
    /// of fixing its base width to `style.field_width`.
    pub(crate) fn field_min_width(mut self, min_width: Pixels) -> Self {
        self.field_min_width = Some(min_width);
        self
    }

    /// The width of an outline field's frame at `size` whose editable
    /// [`part::FIELD`] slot is `field` wide, with room for the gap before an
    /// `after` slot.
    pub(crate) fn frame_width_for(field: Pixels, size: FluentSize, theme: &FluentTheme) -> Pixels {
        let style = Resolved::new(InputAppearance::Outline, size, false, theme);
        style.text_inset + field + style.text_inset.max(style.gap + style.slot_inset)
    }

    /// Allows the trailing [`part::CONTENT_AFTER`] slot to shrink and clip
    /// instead of staying `flex_none`.
    pub(crate) fn after_shrink(mut self, enabled: bool) -> Self {
        self.after_shrink = enabled;
        self
    }

    /// The state the field edits, for a wrapper that has to ask it something.
    pub(crate) fn state(&self) -> &Entity<InputState> {
        &self.state
    }

    /// Opts a composite host wrapping `Input` out of passing plain Up / Down
    /// to an enclosing row collection.
    pub(crate) fn vertical_arrow_passthrough(mut self, allow: bool) -> Self {
        self.vertical_arrow_passthrough = allow;
        self
    }

    /// Whether plain Enter in this field may trigger an enclosing
    /// `Dialog`'s default action.
    ///
    /// Defaults to `true` for a single-line input; a multi-line [`InputState`]
    /// always keeps Enter regardless of this setting.
    /// With the default (`true`), `InputEvent::PressEnter` subscribers and the
    /// dialog's default action both run on Enter. Set this to `false` when the
    /// input's own Enter handling should win without running the dialog's
    /// default action.
    pub fn default_action_on_enter(mut self, enabled: bool) -> Self {
        self.default_action_on_enter = enabled;
        self
    }

    /// Whether [`default_action_on_enter`](Self::default_action_on_enter) is
    /// enabled on this input.
    ///
    /// Returns `true` by default; note that a multi-line [`InputState`] never
    /// triggers a dialog's default action on Enter even when this returns
    /// `true`.
    pub fn runs_default_action_on_enter(&self) -> bool {
        self.default_action_on_enter
    }

    /// Gives the field's frame an id of the caller's, which is how an
    /// application's UI test finds it. Without one the frame's id is made
    /// from the state entity.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// Sets the surface treatment.
    pub fn with_appearance(mut self, appearance: InputAppearance) -> Self {
        self.appearance = appearance;
        self
    }

    /// Marks the value as failing validation.
    ///
    /// The strokes turn red until the field takes focus, when Fluent hands them
    /// back to the focus treatment: the user is now fixing the value, and the
    /// message beside the field still says what is wrong. That message belongs
    /// to the surrounding field, not to the input.
    ///
    /// In High Contrast the red is the colour of the ordinary strokes, so the
    /// field alone does not look invalid there. Show the message with
    /// [`Field::with_validation`](crate::Field::with_validation) and
    /// [`FieldValidationState::Error`](crate::FieldValidationState::Error),
    /// whose icon shows in every theme.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// Whether the value is marked invalid.
    pub fn is_invalid(&self) -> bool {
        self.invalid
    }

    /// Content inside the field, before the text: an icon or a unit.
    ///
    /// It sits where Fluent's `contentBefore` does: nearer the field's edge
    /// than text alone would start, and a small step from the text. Text in
    /// it is drawn in Foreground 3, or in the disabled foreground of a
    /// disabled field. A glyph is painted in its own colour, so an
    /// [`Icon`](crate::Icon) is given that colour by the caller
    /// (`neutral_foreground_3`), and the edge Fluent's slot gives its glyph:
    /// 16px in a small field, 20px in a medium one, 24px in a large one.
    pub fn before(mut self, element: impl IntoElement) -> Self {
        self.before = Some(element.into_any_element());
        self
    }

    /// Content inside the field, after the text: a unit, or a small
    /// transparent button. It is placed and coloured as
    /// [`before`](Self::before) is, on the other side.
    pub fn after(mut self, element: impl IntoElement) -> Self {
        self.after = Some(element.into_any_element());
        self
    }

    /// Sets the label exposed to accessibility clients.
    ///
    /// Without one the placeholder is the name, as it is for a browser's
    /// unlabelled text field. A field with a visible label beside it should
    /// be given that label's text here.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Sets the role exposed to accessibility clients, for a control built
    /// on this field that is something more specific than a text field: a
    /// search field is [`Role::SearchInput`].
    ///
    /// Without one the field is a [`Role::TextInput`], or a
    /// [`Role::PasswordInput`] when its state is masked.
    pub fn with_role(mut self, role: Role) -> Self {
        self.role = Some(role);
        self
    }

    /// Reports whether the list controlled by this editor is open.
    pub(crate) fn with_expanded(mut self, expanded: bool) -> Self {
        self.expanded = Some(expanded);
        self
    }

    /// Sets the handler that is called with the text after each edit: typing,
    /// pasting, deleting, undoing, clearing.
    ///
    /// It is wired to the state's [`InputEvent::Change`] for as long as the
    /// field is rendered. [`InputState::set_value`] emits no such event, so
    /// text the application sets itself is not reported back to it.
    pub fn on_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Sets the handler that is called when Enter is pressed in the field.
    ///
    /// The handler is given an [`InputEnter`]: whether Shift was held and
    /// whether the platform's secondary modifier was (Command on macOS,
    /// Control on Windows and Linux), so it can tell a plain Enter from
    /// Shift+Enter or Cmd/Ctrl+Enter.
    ///
    /// It runs once per press, during the key event, before any enclosing
    /// `Dialog`'s default action, and sees the field's value
    /// as it was at the press. In a dialog with a default action, plain Enter
    /// then runs that action too, unless
    /// [`default_action_on_enter(false)`](Self::default_action_on_enter) is
    /// set or the handler closed the dialog. Shift+Enter and Cmd/Ctrl+Enter
    /// run this handler but not the dialog's default action, which answers
    /// only a plain Enter. Outside a dialog, the handler runs alone.
    ///
    /// Several `Input`s may draw one `InputState`. Give siblings under the
    /// same parent distinct [`id`](Self::id)s (or distinct keyed parents),
    /// otherwise they share the default id and the later one overwrites the
    /// earlier one's `on_enter` and `on_change`. Each one drawn in the current
    /// frame with a handler is told once, in the order the Inputs were first
    /// registered with the state; an `Input` not drawn in the current frame is
    /// never told, even when another `Input` over the same state takes the
    /// press in the same update.
    ///
    /// The handler is not called while an input method is composing text, nor
    /// on a disabled or read-only field, which take no Enter action. A
    /// multi-line field is not an `Input`: in a `Textarea`, Enter inserts a
    /// line.
    pub fn on_enter(
        mut self,
        handler: impl Fn(&InputEnter, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_enter = Some(Rc::new(handler));
        self
    }
}

/// Which element carries a field's role, name and value.
enum Semantics {
    /// The editor, which owns the keyboard focus.
    Editor,
    /// The frame, for a disabled field, whose editor is not in the tree.
    Frame { value: Option<SharedString> },
}

impl Sizable for Input {
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = Some(size);
        self
    }
}

impl Styled for Input {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// The strokes a field draws in one state: its top and sides, and its bottom.
#[derive(Clone, Copy)]
struct Strokes {
    sides: Hsla,
    bottom: Hsla,
}

impl Strokes {
    fn uniform(color: Hsla) -> Self {
        Self {
            sides: color,
            bottom: color,
        }
    }
}

/// Everything an input needs from the theme, copied out so the frame can be
/// built while the editor state is updated.
struct Resolved {
    height: Pixels,
    /// From the frame's edge to the text, on a side that has no slot.
    text_inset: Pixels,
    /// From the frame's edge to a slot.
    slot_inset: Pixels,
    field_width: Pixels,
    radius: Pixels,
    /// Between a slot and the text.
    gap: Pixels,
    /// The colour of text in a slot of a field that is not disabled.
    slot_foreground: Hsla,
    stroke_thin: Pixels,
    stroke_thick: Pixels,
    text: fluent_tokens::TextStyleToken,
    font_family: SharedString,
    font_features: FontFeatures,
    background: Hsla,
    foreground: Hsla,
    rest: Strokes,
    hover: Strokes,
    focus: Strokes,
    disabled_background: Hsla,
    disabled_stroke: Hsla,
    disabled_foreground: Hsla,
    focus_underline: Hsla,
    placeholder: Hsla,
    selection: Hsla,
    caret: Hsla,
    surface: Hsla,
    underline_only: bool,
}

impl Resolved {
    fn new(
        appearance: InputAppearance,
        size: FluentSize,
        invalid: bool,
        theme: &FluentTheme,
    ) -> Self {
        let c = &theme.colors;
        let spacing = &theme.spacing.horizontal;
        // The distance from the field's stroke to its text. It is not a step
        // of one spacing ramp: Fluent builds it from a root and a field
        // padding that grow separately, which is why large is 18 and not 16.
        //
        // The field width is what a browser gives a text field nobody has
        // sized — twenty characters of the field's own type — and so what a
        // Fluent web application's unsized input is: 210, 244 and 286px
        // overall. It is not a token.
        //
        // On a side that has a slot the two paddings part: the root's is what
        // lies before the slot, and the field's joins the root's gap between
        // the slot and the text.
        let height = size.control_height();
        let (root_padding, field_padding, root_gap, field_width) = match size {
            FluentSize::Small => (spacing.s_nudge, spacing.xxs, spacing.xxs, px(192.)),
            FluentSize::Medium => (spacing.m_nudge, spacing.xxs, spacing.xxs, px(218.)),
            FluentSize::Large => (spacing.m, spacing.s_nudge, spacing.s_nudge, px(248.)),
        };
        // The underline field has no side strokes to keep its text clear of.
        let side_stroke = match appearance {
            InputAppearance::Underline => px(0.),
            _ => theme.stroke.thin,
        };
        let background = match appearance {
            InputAppearance::Outline | InputAppearance::FilledLighter => c.neutral_background_1,
            InputAppearance::Underline => c.transparent_background,
            InputAppearance::FilledDarker => c.neutral_background_3,
        };
        let (rest, hover, focus) = match appearance {
            // The outline field's bottom stroke is darker than its other
            // three: it is the one that has to meet the contrast requirement
            // for a control boundary.
            InputAppearance::Outline | InputAppearance::Underline => (
                Strokes {
                    sides: c.neutral_stroke_1,
                    bottom: c.neutral_stroke_accessible,
                },
                Strokes {
                    sides: c.neutral_stroke_1_hover,
                    bottom: c.neutral_stroke_accessible_hover,
                },
                Strokes {
                    sides: c.neutral_stroke_1_pressed,
                    bottom: c.neutral_stroke_accessible_pressed,
                },
            ),
            // A filled field keeps a stroke in the transparent role: nothing
            // in the light and dark themes, a real boundary in high contrast.
            InputAppearance::FilledDarker | InputAppearance::FilledLighter => (
                Strokes::uniform(c.transparent_stroke),
                Strokes::uniform(c.transparent_stroke_interactive),
                Strokes::uniform(c.transparent_stroke_interactive),
            ),
        };
        // An invalid field states the problem in its strokes in every
        // appearance, until it has focus.
        let (rest, hover) = if invalid {
            let invalid = Strokes::uniform(c.palette_red_border_2);
            (invalid, invalid)
        } else {
            (rest, hover)
        };
        let mut selection = c.brand_background;
        selection.a = 0.4;
        Self {
            height,
            // The frame has no border of its own (see `render`), so the
            // stroke's width is part of both insets.
            text_inset: side_stroke + root_padding + field_padding,
            slot_inset: side_stroke + root_padding,
            field_width,
            radius: match appearance {
                InputAppearance::Underline => theme.radius.none,
                _ => theme.radius.medium,
            },
            gap: root_gap + field_padding,
            slot_foreground: c.neutral_foreground_3,
            stroke_thin: theme.stroke.thin,
            stroke_thick: theme.stroke.thick,
            text: TextRole::for_control(size).token(theme),
            font_family: theme.font_family.clone(),
            font_features: theme.font_features.clone(),
            background,
            foreground: c.neutral_foreground_1,
            rest,
            hover,
            focus,
            disabled_background: c.transparent_background,
            disabled_stroke: c.neutral_stroke_disabled,
            disabled_foreground: c.neutral_foreground_disabled,
            focus_underline: c.compound_brand_stroke,
            placeholder: c.neutral_foreground_4,
            selection,
            caret: c.neutral_foreground_1,
            surface: c.neutral_background_1,
            underline_only: matches!(appearance, InputAppearance::Underline),
        }
    }
}

impl RenderOnce for Input {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let size = crate::size::resolve_control_size(self.size, cx);
        let mut style = {
            let theme = cx.fluent();
            Resolved::new(self.appearance, size, self.invalid, theme)
        };

        let id = self
            .id
            .clone()
            .unwrap_or_else(|| ("fluent-input", self.state.entity_id()).into());
        let state = self.state.clone();
        let on_change = self.on_change;
        let on_enter = self.on_enter;
        // One registry per state in the window, outside any Input's element
        // path, so every Input over the state shares it, wrapped or not.
        let enter_handlers = {
            let registry = cx.default_global::<EnterRegistry>();
            let mut states = registry.states.borrow_mut();
            states.retain(|_, handlers| handlers.has_live_slots());
            states
                .entry((window.window_handle().window_id(), state.entity_id()))
                .or_default()
                .clone()
        };
        // Each Input keeps its own handler even when two of them edit one
        // state, so this namespace is the Input's own id.
        window.with_element_namespace(id.clone(), |window| {
            relay_change(&state, on_change, window, cx);
            // The slot is element state, not an entity: an Input that stops
            // being drawn drops it with the frame, at once, rather than
            // waiting for the app's effects to flush.
            let (global_id, slot) =
                window.with_id(("fluent-input-enter", state.entity_id()), |window| {
                    window.with_global_id(id.clone(), |global_id, window| {
                        let slot = window.with_element_state(
                            global_id,
                            |slot: Option<Rc<EnterSlot>>, _| {
                                let slot = slot.unwrap_or_default();
                                *slot.borrow_mut() = on_enter;
                                (slot.clone(), slot)
                            },
                        );
                        (global_id.clone(), slot)
                    })
                });
            enter_handlers.register(global_id, &slot);
        });

        let presentation = self.state.read(cx).presentation();
        let disabled = presentation.is_disabled();
        if let Some(ink) = crate::row::ink() {
            style.disabled_stroke = ink;
            style.disabled_foreground = ink;
            if style.background.a == 0. {
                style.foreground = ink;
                style.slot_foreground = ink;
                style.placeholder = ink;
                style.caret = ink;
                style.focus_underline = ink;
                style.rest = Strokes::uniform(ink);
                style.hover = style.rest;
                style.focus = style.rest;
            }
        }
        // Base's editor is a tab stop whether or not it is disabled, and
        // offers no way to take it out of the order. A disabled field cannot
        // be edited, selected or focused, so it is drawn as its text alone and
        // the editor is left out of the tree until it is enabled again.
        let disabled_text = disabled.then(|| {
            let state = self.state.read(cx);
            let value = state.value();
            if value.is_empty() {
                presentation.placeholder().clone()
            } else if presentation.is_masked() {
                "•".repeat(value.chars().count()).into()
            } else {
                value
            }
        });
        // A hint that does not fit ends in an ellipsis; a value is cut, as it
        // is while it can be edited.
        let shows_placeholder = disabled && self.state.read(cx).value().is_empty();
        let focused = !disabled && presentation.focus_handle().is_focused(window);

        // What assistive technology is told. A masked field is a password
        // field and gives no value; an unnamed field is named by its
        // placeholder, as a browser names one.
        let masked = presentation.is_masked();
        let role = self.role.unwrap_or(if masked {
            Role::PasswordInput
        } else {
            Role::TextInput
        });
        let placeholder =
            Some(presentation.placeholder().clone()).filter(|placeholder| !placeholder.is_empty());
        let accessibility_label = self.accessibility_label.or_else(|| placeholder.clone());
        let semantics = if disabled {
            // The editor is out of the tree, so the frame is the field, and
            // says what the editor would have said.
            let value = (!masked).then(|| self.state.read(cx).value());
            Semantics::Frame { value }
        } else {
            // The editor holds the keyboard focus, so it is the element a
            // screen reader is on, and Base puts the field's role, name,
            // placeholder and live text on it, with the action that sets the
            // text. Projecting every frame keeps the name and placeholder
            // current; like `set_editor_style`, this does not notify.
            self.state.update(cx, |state, _| {
                state.set_accessibility(
                    InputAccessibility::new(Some(role))
                        .with_label(accessibility_label.clone())
                        .with_placeholder(placeholder.clone())
                        .with_expanded(self.expanded),
                );
            });
            Semantics::Editor
        };

        let (background, foreground, strokes) = if disabled {
            (
                style.disabled_background,
                style.disabled_foreground,
                Strokes::uniform(style.disabled_stroke),
            )
        } else if focused {
            (style.background, style.foreground, style.focus)
        } else {
            (style.background, style.foreground, style.rest)
        };

        // Base paints the placeholder, the selection and the caret itself, from
        // colours the styled layer projects. Projecting every frame keeps them
        // in step with a theme switch; `set_editor_style` deliberately does not
        // notify, so this is safe during render.
        let editor_style = InputEditorStyle {
            foreground,
            muted_foreground: if disabled {
                style.disabled_foreground
            } else {
                style.placeholder
            },
            background: style.surface,
            border: strokes.sides,
            selection: style.selection,
            caret: style.caret,
            ..Default::default()
        };
        self.state
            .update(cx, |state, _| state.set_editor_style(editor_style));
        let text_align = sync_text_align(&id, &self.style, &self.state, window, cx);

        let id = self
            .id
            .unwrap_or_else(|| ("fluent-input", self.state.entity_id()).into());
        // The strokes are children, and take the frame's hover look from the
        // frame's one answer.
        let pointer = Hover::of(id.clone(), window);
        let hovered = !disabled && !focused && pointer.is_on();

        // Fluent's field has a bottom stroke of a different colour from its
        // other three, and a focus underline drawn over that. GPUI has one
        // border colour per element and paints a parent's border over its
        // children, so neither can be a border on the frame. Both are overlays
        // the size of the frame instead: one stroking every side, then one
        // stroking only the bottom, which follows the frame's corners the way
        // a CSS bottom border does.
        let overlay = || div().absolute().inset_0();
        let sides = (!style.underline_only).then(|| {
            overlay()
                .rounded(style.radius)
                .border(style.stroke_thin)
                .border_color(if hovered {
                    style.hover.sides
                } else {
                    strokes.sides
                })
        });
        // Fluent marks focus on a text field with a thick brand underline
        // rather than the ring it uses elsewhere: the field already has a
        // stroke, and a ring around it would read as a second box.
        //
        // Only the bottom corners of the bottom stroke are rounded. GPUI
        // tints the edge pixels of every rounded corner of a bordered box
        // with the border's colour, even where the border has no width, so a
        // bottom stroke rounded all round would leave a trace of itself in
        // the top corners.
        let bottom = if focused {
            overlay()
                .rounded_b(style.radius)
                .border_b(style.stroke_thick)
                .border_color(style.focus_underline)
        } else {
            overlay()
                .rounded_b(style.radius)
                .border_b(style.stroke_thin)
                .border_color(if hovered {
                    style.hover.bottom
                } else {
                    strokes.bottom
                })
        };

        // A slot is as large as what it holds and colours the text in it;
        // the frame centres it.
        let slot_foreground = if disabled {
            style.disabled_foreground
        } else {
            style.slot_foreground
        };
        let slot = |id: &'static str, content: AnyElement, shrink: bool| {
            div()
                .id(id)
                .test_support()
                .flex()
                .map(|slot| {
                    if shrink {
                        slot.flex_initial().min_w_0().overflow_hidden()
                    } else {
                        slot.flex_none()
                    }
                })
                .text_color(slot_foreground)
                .child(content)
        };
        let inset = |has_slot: bool| {
            if has_slot {
                style.slot_inset
            } else {
                style.text_inset
            }
        };

        let multi_line = self.state.read(cx).is_multi_line();
        #[cfg(feature = "dialog")]
        let allows_dialog_submit = self.default_action_on_enter && !disabled && !multi_line;
        let pass_vertical = !disabled && !multi_line && self.vertical_arrow_passthrough;
        let frame = InputBase::new(id)
            .focused(focused)
            .disabled(disabled)
            .when(!disabled, |frame| {
                let extra: &[&str] = if multi_line {
                    &[]
                } else {
                    &[crate::row::SINGLE_LINE_INPUT_CONTEXT]
                };
                crate::row::guard_composing(frame, &self.state, extra, window, cx)
            })
            .when(!disabled && !multi_line, |frame| {
                crate::row::handle_single_line_shift_arrows(frame, &self.state)
            });
        #[cfg(feature = "dialog")]
        let frame = frame.when(allows_dialog_submit, |frame| {
            frame.on_key_down(crate::dialog::yield_default_action_for_input(
                self.state.downgrade(),
            ))
        });
        let frame = frame
            .on_action({
                let state = self.state.clone();
                move |action: &Enter, window, cx| {
                    let input = state.read(cx);
                    if !input.is_composing() && input.is_editable() {
                        enter_handlers.deliver(action, window, cx);
                    }
                    // The Dialog's default action reads the press after this,
                    // and a handler that closed the dialog leaves it nothing
                    // to run on.
                    cx.propagate();
                }
            })
            .relative()
            .flex_row_dir(cx)
            .items_center()
            .gap(style.gap)
            .h(style.height)
            .ps(inset(self.before.is_some()), cx)
            .pe(inset(self.after.is_some()), cx)
            .rounded(style.radius)
            .bg(background)
            .text_color(foreground)
            .text_size(style.text.size)
            .line_height(style.text.line_height)
            .font_family(style.font_family.clone())
            .font_features(style.font_features.clone())
            .when(!disabled, |this| this.cursor_text())
            .when(disabled, |this| this.cursor_not_allowed())
            .map(|frame| match semantics {
                // One field, not two: the frame steps aside for the editor.
                // Base can also answer a test's query for the frame with the
                // editor's facts (`InputBase::semantic_owner`), but only when
                // no element id lies between the two, and the field part does.
                // A test finds the field by its role or its name instead.
                Semantics::Editor => frame.role(RoleOverride::Presentational),
                Semantics::Frame { value } => frame
                    .role(RoleOverride::Role(role))
                    .when(self.expanded.is_some(), |frame| frame.aria_expanded(false))
                    .when_some(accessibility_label, |frame, label| {
                        frame.accessibility_label(label)
                    })
                    .when_some(placeholder, |frame, placeholder| {
                        frame.aria_placeholder(placeholder)
                    })
                    .when_some(value, |frame, value| frame.aria_value(value)),
            })
            .when_some(self.before, |this, content| {
                this.child(slot(part::CONTENT_BEFORE, content, false))
            })
            .child(
                // The field grows and shrinks with a frame that has been
                // sized, and gives an unsized frame its width. That has to be
                // a width and not a flex basis: a basis is not part of an
                // item's content size, so in a row an unsized frame with only
                // a basis collapses to its padding. When a composite explicitly
                // reserves a minimum editable width (`field_min_width`), the
                // field starts from `flex_1` so shrinking trailing content
                // never steals width below that floor.
                div()
                    .id(part::FIELD)
                    .test_support()
                    .when(pass_vertical, |el| {
                        let focus = gpui_kit::Focusable::focus_handle(&self.state, cx);
                        crate::row::allow_row_vertical_arrows(
                            el,
                            self.state.entity_id(),
                            &focus,
                            cx,
                        )
                    })
                    .map(|field| match self.field_min_width {
                        Some(min_width) => field.flex_1().min_w(min_width),
                        None => field
                            .flex_grow_1()
                            .flex_shrink(1.)
                            .w(style.field_width)
                            .min_w_0(),
                    })
                    .map(|field| match disabled_text {
                        Some(text) => field.child(
                            div()
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .when(shows_placeholder, |line| line.text_ellipsis())
                                .when_some(text_align, apply_text_align)
                                .child(text),
                        ),
                        None => field.child(gpui_kit::base::input::Input::new(&self.state)),
                    }),
            )
            .when_some(self.after, |this, content| {
                this.child(slot(part::CONTENT_AFTER, content, self.after_shrink))
            })
            .when_some(sides, |this, sides| this.child(sides))
            .child(bottom)
            .refine_style(&self.style);
        pointer.track(frame)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{AppContext as _, Context, Render, TestAppContext, size};

    struct Holder {
        state: Option<Entity<InputState>>,
    }

    impl Render for Holder {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().children(self.state.as_ref().map(|s| Input::new(s).w(px(240.))))
        }
    }

    #[gpui_kit::test]
    fn state_align_registry_removes_entry_when_input_state_is_dropped(cx: &mut TestAppContext) {
        cx.update(crate::init);
        cx.update(|cx| LayoutDirection::Rtl.set_global(cx));
        let state_id_slot: Rc<RefCell<Option<EntityId>>> = Rc::default();
        let window = cx.open_window(size(px(320.), px(120.)), {
            let state_id_slot = state_id_slot.clone();
            move |window, cx| {
                let state = cx.new(|cx| InputState::new(window, cx));
                *state_id_slot.borrow_mut() = Some(state.entity_id());
                Holder { state: Some(state) }
            }
        });

        cx.run_until_parked();
        let any_window: gpui_kit::AnyWindowHandle = window.into();
        cx.update_window(any_window, |_, window, cx| window.draw(cx).clear(cx))
            .expect("draw");
        let state_id = state_id_slot.borrow().expect("state id");
        assert_eq!(
            cx.update(|cx| StateAlignRegistry::get(state_id, cx)),
            Some(TextAlign::Right),
            "RTL render should record the library-written alignment for the state"
        );

        // Drop the only strong reference to InputState and drain release callbacks.
        window
            .update(cx, |holder, _, cx| {
                holder.state = None;
                cx.notify();
            })
            .expect("drop state");
        cx.update_window(any_window, |_, window, cx| window.draw(cx).clear(cx))
            .expect("redraw after drop");
        cx.run_until_parked();

        assert_eq!(
            cx.update(|cx| StateAlignRegistry::get(state_id, cx)),
            None,
            "dropping InputState must remove its StateAlignRegistry entry"
        );
        cx.update(|cx| LayoutDirection::Ltr.set_global(cx));
    }
}
