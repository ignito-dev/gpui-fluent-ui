//! Access keys: the letter of a control's label that activates it with Alt.
//!
//! A control that is drawn with an access key registers a [`Target`] as it
//! paints. The window's [`AccessKeys`], which the Fluent window surface owns,
//! answers Alt and a letter once, from one keystroke observer, and decides
//! when the underlines show. A window without that surface has no
//! access keys but the menu bar's own.

use std::cell::{Cell, RefCell};
use std::cmp::Reverse;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::{Rc, Weak};

use gpui_kit::{
    App, ClickEvent, DispatchPhase, FocusHandle, Global, HighlightStyle, InputPreference,
    IntoElement, KeyDownEvent, KeyUpEvent, KeyboardButton, KeyboardClickEvent, Keystroke,
    Modifiers, ModifiersChangedEvent, MouseUpEvent, OperatingSystem, Pixels, SharedString,
    Styled as _, StyledText, Subscription, UnderlineStyle, Window, WindowId, canvas,
};
use web_time::{Duration, Instant};

use crate::focus::layer_priority;

/// Whether `typed` is the access key `key`, whatever the case of either.
pub(crate) fn is_key(key: char, typed: char) -> bool {
    key.to_lowercase().eq(typed.to_lowercase())
}

/// The first character of `label` that is `key` in any case.
fn first(label: &str, key: char) -> Option<Range<usize>> {
    find(label, |c| is_key(key, c))
}

/// Where a control's or menu item's `label` shows its access key: at a key
/// [`in_brackets`], or at the first character that is `key`
/// exactly when `key` is a capital, so `A` is the second word of
/// "Replace All", and otherwise at the [`first`] in any case.
pub(crate) fn position(label: &str, key: char) -> Option<Range<usize>> {
    in_brackets(label, key)
        .or_else(|| {
            key.is_uppercase()
                .then(|| find(label, |c| c == key))
                .flatten()
        })
        .or_else(|| first(label, key))
}

/// The last `key` that stands alone in brackets in `label`, as a label in a
/// script without the letter shows it: "開く(O)...". The brackets and the
/// letter may be full-width.
fn in_brackets(label: &str, key: char) -> Option<Range<usize>> {
    label
        .rmatch_indices(['(', '（'])
        .find_map(|(open, bracket)| {
            let at = open + bracket.len();
            let mut inside = label[at..].chars();
            let c = inside.next()?;
            let narrow = match c {
                // Full-width forms are ASCII's, moved by a constant.
                '！'..='～' => char::from_u32(c as u32 - 0xFEE0)?,
                _ => c,
            };
            (is_key(key, narrow) && matches!(inside.next(), Some(')' | '）')))
                .then(|| at..at + c.len_utf8())
        })
}

fn find(label: &str, matches: impl Fn(char) -> bool) -> Option<Range<usize>> {
    label
        .char_indices()
        .find(|(_, c)| matches(*c))
        .map(|(at, c)| at..at + c.len_utf8())
}

/// `label` with the character `at` underlined by `thickness` in the text's
/// own colour.
///
/// Only the decoration differs from the plain label, so the text is shaped
/// the same and is as wide.
pub(crate) fn underlined(label: SharedString, at: Range<usize>, thickness: Pixels) -> StyledText {
    StyledText::new(label).with_highlights([(
        at,
        HighlightStyle {
            underline: Some(UnderlineStyle {
                thickness,
                color: None,
                wavy: false,
            }),
            ..HighlightStyle::default()
        },
    )])
}

/// The shortcut stored in GPUI's accessibility tree for `key`, as `Alt+F`.
/// None on macOS, where Option and a letter type a character.
pub(crate) fn shortcut(key: char, cx: &App) -> Option<SharedString> {
    (cx.platform_info().os != OperatingSystem::Mac)
        .then(|| format!("Alt+{}", crate::keys::uppercase_key_char(key)).into())
}

fn single_char(text: &str) -> Option<char> {
    let mut chars = text.chars();
    chars.next().filter(|_| chars.next().is_none())
}

/// The character of a keystroke that asks for an access key: Alt and one
/// character. Not Ctrl+Alt, which is AltGr on European layouts, nor a
/// keystroke a text field takes as a character, and nothing on macOS, where
/// Option is a typing key.
pub(crate) fn typed(keystroke: &Keystroke, preference: InputPreference, cx: &App) -> Option<char> {
    if !is_alt(keystroke.modifiers, cx) || preference == InputPreference::CharacterInput {
        return None;
    }
    single_char(&keystroke.key)
}

fn is_alt(modifiers: Modifiers, cx: &App) -> bool {
    modifiers.alt
        && !(modifiers.control || modifiers.platform || modifiers.function)
        && cx.platform_info().os != OperatingSystem::Mac
}

type Activate = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

type Change<T> = Rc<dyn Fn(&T, &mut Window, &mut App)>;

/// What the key does to a control that asks its caller for the value `next`.
#[cfg(any(feature = "checkbox", feature = "radio", feature = "switch"))]
pub(crate) fn change<T: 'static>(on_change: Option<&Change<T>>, next: T) -> Option<Activate> {
    let on_change = on_change?.clone();
    Some(Rc::new(move |_, window, cx| on_change(&next, window, cx)))
}

/// A control drawn with an access key.
struct Target {
    key: char,
    focus: FocusHandle,
    /// Whether activating the control focuses it first.
    takes_focus: bool,
    /// Whether `focus` is a box, whose first tab stop takes focus.
    is_box: bool,
    /// What the key does beyond focusing the control.
    activate: Option<Activate>,
    click: ClickEvent,
}

/// What a surface over the page does to the search for an access key.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum SurfaceKind {
    /// Its keys come first while it has focus.
    Open,
    /// While it has focus, no key behind it is reached.
    Trapping,
    /// No key behind it is reached, wherever focus is.
    Modal,
}

impl SurfaceKind {
    /// The kind of a popover, which may trap focus.
    pub(crate) fn trapping(traps: bool) -> Self {
        if traps { Self::Trapping } else { Self::Open }
    }
}

impl Target {
    fn take_focus(&self, window: &mut Window, cx: &mut App) {
        let before = window.focused(cx).filter(|_| self.is_box);
        self.focus.focus(window, cx);
        if self.is_box {
            window.focus_next(cx);
            // The box has no tab stop: the search went on after it.
            if !self.focus.contains_focused(window, cx) {
                match before {
                    Some(before) => before.focus(window, cx),
                    None => window.blur(cx),
                }
            }
        }
    }
}

struct Surface {
    root: FocusHandle,
    kind: SurfaceKind,
    layer: usize,
}

/// A menu bar's names, which are asked after everything on the page.
pub(crate) trait Bar {
    /// None when focus is not in the bar, and otherwise whether one of its
    /// menus is open.
    fn menu_with_focus(&self, window: &Window, cx: &App) -> Option<bool>;
    /// Opens the menu with the access key `typed`, if there is one.
    fn open(&self, typed: char, window: &mut Window, cx: &mut App) -> bool;
}

/// How long after one press of a key with nothing focused the next press of
/// it is the same one, still held. GPUI tells a held key only to a focused
/// element's ancestors. With no such event, two quick presses and a slow
/// repeat cannot be distinguished. Never override a real key-down event.
const HELD: Duration = Duration::from_millis(1100);

/// The access keys of one window. Everything drawn is held by the painted
/// frame, a cached view's included, so a control answers while it is drawn.
#[derive(Default)]
pub(crate) struct AccessKeys {
    targets: RefCell<Vec<Weak<Target>>>,
    surfaces: RefCell<Vec<Weak<Surface>>>,
    bars: RefCell<Vec<Weak<dyn Bar>>>,
    /// Whether Alt is held, so the underlines show.
    shown: Cell<bool>,
    /// The highest painted modal layer used for underline visibility this frame.
    modal_layer: Cell<usize>,
    /// Whether the key press on its way through the window is a repeat.
    repeat: Cell<Option<bool>>,
    /// An editor has marked text and needs this keystroke.
    composing: Cell<bool>,
    /// The last key answered, until it is seen to be released.
    answered: Cell<Option<(char, Instant)>>,
}

#[derive(Default)]
struct Windows {
    keys: HashMap<WindowId, Weak<AccessKeys>>,
}

impl Global for Windows {}

fn of(window: &Window, cx: &App) -> Option<Rc<AccessKeys>> {
    cx.try_global::<Windows>()?
        .keys
        .get(&window.window_handle().window_id())?
        .upgrade()
}

/// Leave this keystroke to an editor with marked text. Do not consume it:
/// the platform may still need to insert a character.
pub(crate) fn composing(window: &Window, cx: &App) {
    if let Some(keys) = of(window, cx) {
        keys.composing.set(true);
    }
}

/// Whether the window has a Fluent surface, which answers access keys.
pub(crate) fn is_answered(window: &Window, cx: &App) -> bool {
    of(window, cx).is_some()
}

/// Whether the application always shows its access keys.
struct AlwaysShown(bool);

impl Global for AlwaysShown {}

/// Whether access keys are underlined all the time, rather than while Alt is
/// held, the keyboard is in a menu bar or a menu was opened by the keyboard. They are not until
/// [`change_always_show_access_keys`] says so.
pub fn always_show_access_keys(cx: &App) -> bool {
    cx.try_global::<AlwaysShown>()
        .is_some_and(|always| always.0)
}

/// Sets whether access keys are underlined all the time, as Windows does
/// with its setting "Underline access keys when available", and redraws
/// every window. GPUI does not tell an application that setting.
///
/// It covers every control with an access key, the names of a `MenuBar` and
/// the items of an open menu. It does nothing on macOS, which has no access
/// keys on controls. Menu navigation there is unchanged.
pub fn change_always_show_access_keys(show: bool, cx: &mut App) {
    if cx.platform_info().os == OperatingSystem::Mac {
        return;
    }
    cx.set_global(AlwaysShown(show));
    cx.refresh_windows();
}

/// Whether the underlines of access keys show in `window`.
pub(crate) fn is_shown(window: &Window, cx: &App) -> bool {
    let keys = of(window, cx);
    if !(always_show_access_keys(cx) || keys.as_ref().is_some_and(|keys| keys.shown.get())) {
        return false;
    }
    // Labels are laid out before their focus handles are in this frame's
    // tree. Use the layer of the painted modal, as for popup hit testing.
    let layer = crate::focus::owner_layer_priority();
    keys.is_none_or(|keys| keys.modal_layer.get() <= layer)
}

/// Where to underline the access key `key` in `label`, while they show.
pub(crate) fn shown(
    label: &str,
    key: Option<char>,
    window: &Window,
    cx: &App,
) -> Option<Range<usize>> {
    let key = key.filter(|_| is_shown(window, cx))?;
    position(label, key)
}

fn live<T: ?Sized>(all: &RefCell<Vec<Weak<T>>>) -> Vec<Rc<T>> {
    all.borrow().iter().filter_map(Weak::upgrade).collect()
}

fn add<T: ?Sized>(all: &RefCell<Vec<Weak<T>>>, new: &Rc<T>) {
    let mut all = all.borrow_mut();
    // Clear out what is no longer drawn when the list would have to grow.
    if all.len() == all.capacity() {
        all.retain(|entry| entry.strong_count() > 0);
    }
    all.push(Rc::downgrade(new));
}

/// Registers a menu bar for as long as `bar` lives.
pub(crate) fn add_bar(bar: &Rc<dyn Bar>, window: &Window, cx: &App) {
    if let Some(keys) = of(window, cx) {
        add(&keys.bars, bar);
    }
}

/// Keeps `value` until the frame being painted is replaced. A cached view's
/// listeners are carried over to the frames that reuse it.
fn hold<T: 'static>(value: Rc<T>, window: &mut Window) {
    window.on_mouse_event(move |_: &MouseUpEvent, _, _, _| {
        let _held = &value;
    });
}

/// Makes the element this is a child of the target of `key`. The key focuses
/// `focus`, unless `takes_focus` is false, and does `activate`.
pub(crate) fn target(
    key: char,
    focus: &FocusHandle,
    takes_focus: bool,
    activate: Option<Activate>,
) -> impl IntoElement + use<> {
    paint_target(key, focus.clone(), takes_focus, false, activate)
}

/// Makes the box that tracks `focus` the target of `key`, which focuses the
/// first tab stop in it.
#[cfg(feature = "field")]
pub(crate) fn box_target(key: char, focus: &FocusHandle) -> impl IntoElement + use<> {
    paint_target(key, focus.clone(), true, true, None)
}

fn paint_target(
    key: char,
    focus: FocusHandle,
    takes_focus: bool,
    is_box: bool,
    activate: Option<Activate>,
) -> impl IntoElement + use<> {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, cx| {
            let Some(keys) = of(window, cx) else {
                return;
            };
            // A scroll container still paints its fully clipped children.
            if bounds.intersect(&window.content_mask().bounds).is_empty() {
                return;
            }
            let target = Rc::new(Target {
                key,
                focus,
                takes_focus,
                is_box,
                activate,
                click: ClickEvent::Keyboard(KeyboardClickEvent {
                    button: KeyboardButton::Enter,
                    bounds,
                }),
            });
            add(&keys.targets, &target);
            hold(target, window);
        },
    )
    .absolute()
    .inset_0()
}

/// An element that notes the surface it is in: see [`paint_surface`].
pub(crate) fn surface(root: &FocusHandle, kind: SurfaceKind) -> impl IntoElement + use<> {
    let root = root.clone();
    canvas(
        |_, _, _| {},
        move |_, _, window, cx| paint_surface(&root, kind, layer_priority(), window, cx),
    )
    .absolute()
    .size_0()
}

/// Notes a surface over the page, whose controls and focus are inside
/// `root`, as it paints at `layer`.
pub(crate) fn paint_surface(
    root: &FocusHandle,
    kind: SurfaceKind,
    layer: usize,
    window: &mut Window,
    cx: &App,
) {
    if let Some(keys) = of(window, cx) {
        let surface = Rc::new(Surface {
            root: root.clone(),
            kind,
            layer,
        });
        add(&keys.surfaces, &surface);
        hold(surface, window);
    }
}

/// Subscriptions the window's Fluent surface keeps for its access keys.
pub(crate) struct AccessKeyListeners {
    keys: Rc<AccessKeys>,
    _before: Subscription,
    _after: Subscription,
}

impl AccessKeyListeners {
    pub(crate) fn new(window: &Window, cx: &mut App) -> Self {
        let id = window.window_handle();
        let keys = Rc::new(AccessKeys::default());
        let windows = &mut cx.default_global::<Windows>().keys;
        windows.retain(|_, keys| keys.strong_count() > 0);
        windows.insert(id.window_id(), Rc::downgrade(&keys));
        Self {
            // A binding of Alt alone can take its release before the window's
            // listeners hear it. Interceptors come before bindings.
            _before: cx.intercept_keystrokes({
                let keys = keys.clone();
                move |event, window, _| {
                    if window.window_handle() == id {
                        keys.repeat.set(None);
                        keys.composing.set(false);
                        let key = &event.keystroke.key;
                        if let Some((last, _)) = keys.answered.get()
                            && !single_char(key).is_some_and(|c| is_key(c, last))
                        {
                            keys.answered.set(None);
                        }
                        if !event.keystroke.modifiers.alt {
                            keys.hide(window);
                        }
                    }
                }
            }),
            _after: cx.observe_keystrokes({
                let keys = keys.clone();
                move |event, window, cx| {
                    if window.window_handle() == id
                        && event.action.is_none()
                        && !keys.composing.get()
                        && let Some(typed) = typed(&event.keystroke, event.input_preference, cx)
                    {
                        keys.answer(typed, window, cx);
                    }
                }
            }),
            keys,
        }
    }

    pub(crate) fn keys(&self) -> &Rc<AccessKeys> {
        &self.keys
    }

    /// Takes the underlines away when focus or activation is lost: the release
    /// of Alt is then not heard. This can run at the end of a draw, which
    /// ignores a refresh.
    pub(crate) fn clear(&self, window: &mut Window, cx: &mut App) {
        self.keys.answered.set(None);
        if self.keys.shown.replace(false) {
            window.defer(cx, |window, _| window.refresh());
        }
    }

    /// Before a frame: keeps underline visibility in step with whether Alt is
    /// still held in an active, focused window (recovering if a closing
    /// surface briefly cleared focus while Alt stayed down, and clearing if
    /// Alt was released where the window could not hear it).
    pub(crate) fn prepare(&self, window: &mut Window, cx: &mut App) {
        let held = window.is_window_active()
            && window.focused(cx).is_some()
            && is_alt(window.modifiers(), cx);
        if self.keys.shown.get() && !held {
            self.clear(window, cx);
        } else if !self.keys.shown.get() && held && self.keys.has_targets() {
            self.keys.shown.set(true);
            window.defer(cx, |window, _| window.refresh());
        }
        let modal_layer = self.keys.max_modal_layer();
        self.keys.modal_layer.set(modal_layer);
        if self.keys.shown.get() || always_show_access_keys(cx) {
            let keys = self.keys.clone();
            window.defer(cx, move |window, _| {
                if keys.max_modal_layer() != modal_layer {
                    window.refresh();
                }
            });
        }
    }
}

impl AccessKeys {
    /// Listens on the window's outermost element, before anything in it.
    pub(crate) fn listen(self: &Rc<Self>, window: &mut Window) {
        let keys = self.clone();
        window.on_key_event(move |event: &ModifiersChangedEvent, phase, window, cx| {
            if phase == DispatchPhase::Capture {
                if is_alt(event.modifiers, cx) && window.is_window_active() {
                    keys.show(window);
                } else {
                    keys.hide(window);
                }
            }
        });
        let keys = self.clone();
        window.on_key_event(move |event: &KeyDownEvent, phase, _, _| {
            if phase == DispatchPhase::Capture {
                keys.repeat.set(Some(event.is_held));
            }
        });
        let keys = self.clone();
        window.on_key_event(move |_: &KeyUpEvent, phase, _, _| {
            if phase == DispatchPhase::Capture {
                keys.answered.set(None);
            }
        });
    }

    fn has_targets(&self) -> bool {
        self.targets.borrow().iter().any(|t| t.strong_count() > 0)
    }

    fn show(&self, window: &mut Window) {
        // A window of controls with no access keys is left alone.
        if !self.shown.get() && self.has_targets() {
            self.shown.set(true);
            window.refresh();
        }
    }

    fn hide(&self, window: &mut Window) {
        if self.shown.replace(false) {
            window.refresh();
        }
    }

    fn max_modal_layer(&self) -> usize {
        self.surfaces
            .borrow()
            .iter()
            .filter_map(Weak::upgrade)
            .filter(|s| s.kind == SurfaceKind::Modal)
            .map(|s| s.layer)
            .max()
            .unwrap_or(0)
    }

    /// Answers Alt and `typed` once, however long it is held.
    fn answer(&self, typed: char, window: &mut Window, cx: &mut App) {
        let now = cx.background_executor().now();
        let last = self.answered.get().filter(|(key, _)| is_key(*key, typed));
        let held = self
            .repeat
            .take()
            .unwrap_or_else(|| last.is_some_and(|(_, at)| now - at < HELD));
        let answered = if held {
            last.is_some()
        } else {
            self.search(typed, window, cx)
        };
        if answered {
            self.answered.set(Some((typed, now)));
            // Handled: Windows beeps for an Alt keystroke nothing wants.
            cx.stop_propagation();
        }
    }

    /// Finds the controls `typed` is for, nearest to focus first, and acts on
    /// the first layer that has any. Returns whether one had.
    fn search(&self, typed: char, window: &mut Window, cx: &mut App) -> bool {
        if self.targets.borrow().is_empty() && self.bars.borrow().is_empty() {
            return false;
        }
        let bars = live(&self.bars);
        let bar_focus = bars
            .iter()
            .find_map(|bar| Some((bar, bar.menu_with_focus(window, cx)?)));
        if let Some((bar, menu_open)) = bar_focus {
            if bar.open(typed, window, cx) {
                return true;
            }
            if menu_open {
                return false;
            }
        } else if is_focus_in_popup(window, cx) {
            // An open menu, whose letters are its items'.
            return false;
        }

        let surfaces = live(&self.surfaces);
        // How many surfaces a handle is inside, itself included.
        let depth = |handle: &FocusHandle| {
            let around = surfaces.iter().filter(|s| s.root.contains(handle, window));
            around.count()
        };
        let mut focused: Vec<_> = surfaces
            .iter()
            .filter(|s| s.root.contains_focused(window, cx))
            .collect();
        focused.sort_by_key(|s| Reverse(depth(&s.root)));
        let end = focused.iter().position(|s| s.kind != SurfaceKind::Open);
        focused.truncate(end.map_or(focused.len(), |end| end + 1));
        let trapped = focused.last().map(|s| s.kind) == Some(SurfaceKind::Trapping);
        let mut layers: Vec<_> = focused.into_iter().map(Some).collect();
        if end.is_none() {
            // The page, or in its place the topmost modal surface.
            let modals = surfaces.iter().filter(|s| s.kind == SurfaceKind::Modal);
            layers.push(modals.max_by_key(|s| s.layer));
        }

        let trap = gpui_kit::base::active_focus_trap(window, cx);
        let targets: Vec<_> = self
            .targets
            .borrow()
            .iter()
            .filter_map(Weak::upgrade)
            .filter(|target| {
                is_key(target.key, typed)
                    && trap
                        .as_ref()
                        .is_none_or(|root| root.contains(&target.focus, window))
            })
            .map(|target| {
                let around = surfaces
                    .iter()
                    .filter(|s| s.root.contains(&target.focus, window));
                (around.max_by_key(|s| depth(&s.root)), target)
            })
            .collect();
        let matching = layers.into_iter().find_map(|layer| {
            let layer = layer.map(Rc::as_ptr);
            let matching: Vec<_> = targets
                .iter()
                .filter(|(home, _)| home.map(Rc::as_ptr) == layer)
                .map(|(_, target)| target.clone())
                .collect();
            (!matching.is_empty()).then_some(matching)
        });
        if let Some(matching) = matching {
            activate(&matching, window, cx);
            return true;
        }
        // A bar behind a modal surface answers nothing itself.
        !trapped && bars.iter().any(|bar| bar.open(typed, window, cx))
    }
}

#[cfg(feature = "menu")]
use crate::menu::is_focus_in_popup;

#[cfg(not(feature = "menu"))]
fn is_focus_in_popup(_: &Window, _: &App) -> bool {
    false
}

/// Activates the one control that has the key, or focuses the next of
/// several.
fn activate(matching: &[Rc<Target>], window: &mut Window, cx: &mut App) {
    if let [only] = matching {
        if only.takes_focus {
            only.take_focus(window, cx);
        }
        if let Some(activate) = &only.activate {
            activate(&only.click, window, cx);
        }
        return;
    }
    let at = matching
        .iter()
        .position(|t| t.focus.contains_focused(window, cx));
    let next = at.map_or(0, |at| (at + 1) % matching.len());
    matching[next].take_focus(window, cx);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(label: &str, key: char) -> Option<&str> {
        position(label, key).map(|range| &label[range])
    }

    #[test]
    fn a_letter_is_found_in_any_case_and_a_capital_prefers_itself() {
        assert_eq!(position("Replace All", 'a'), Some(4..5));
        assert_eq!(position("Replace All", 'A'), Some(8..9));
        // No such capital: the first in any case.
        assert_eq!(position("Replace all", 'A'), Some(4..5));
        assert_eq!(position("查找(F)", 'f'), Some(7..8));
        assert_eq!(shown("Öffnen", 'ö'), Some("Ö"));
        assert_eq!(shown("Größe", 'ß'), Some("ß"));
        assert_eq!(position("Open", 'x'), None);
        assert_eq!(position("", 'x'), None);
    }

    #[test]
    fn a_key_alone_in_brackets_comes_first() {
        // What comes before the underlined letter, and the letter.
        let split = |label: &'static str, key| {
            let at = position(label, key).expect("the key is in the label");
            (&label[..at.start], &label[at])
        };
        assert_eq!(split("PDF(F)", 'F'), ("PDF(", "F"));
        assert_eq!(split("PDF(F)", 'f'), ("PDF(", "F"));
        assert_eq!(split("PDFファイル（F）", 'f'), ("PDFファイル（", "F"));
        assert_eq!(split("PDFファイル（Ｆ）", 'F'), ("PDFファイル（", "Ｆ"));
        // Wherever it stands, and the last of several.
        assert_eq!(split("OCRで開く(O)...", 'O'), ("OCRで開く(", "O"));
        assert_eq!(split("F (F) or (F), (A)", 'F'), ("F (F) or (", "F"));
        // Not the key, not alone or not closed.
        assert_eq!(split("Far (A)", 'f'), ("", "F"));
        assert_eq!(split("Fit (PDF)", 'f'), ("", "F"));
        assert_eq!(split("Fit (F", 'F'), ("", "F"));
        assert_eq!(split("Fit F)", 'F'), ("", "F"));
        assert_eq!(position("()", 'f'), None);
        assert_eq!(position("(", 'f'), None);
    }
}
