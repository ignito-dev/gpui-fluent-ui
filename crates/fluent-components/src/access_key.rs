//! Access keys: the letter of a control's label that activates it with Alt.
//!
//! A control that is drawn with an access key registers a [`Target`] as it
//! paints. The window's [`AccessKeys`], which the Fluent window surface owns,
//! answers Alt and a letter once and decides when the underlines show. A window
//! without that surface has no access keys but the menu bar's own.
//!
//! A key can stand for two letters: the one it types and, on a layout that types
//! others, the Latin one the platform names it by. Everything is asked for the
//! typed letter first, and only if nothing has it for the other: see
//! [`Letters`]. A disabled control keeps its letter, as a [`Claim`].
//!
//! The keys of a surface over the page, as a dialog, are answered before the
//! application's own bindings of the same keystroke, from an interceptor: see
//! [`AccessKeys::answer_early`]. Everything else is answered after them.
//!
//! What is in view answers first, the menu bar included. Only then does a
//! control answer that is scrolled out of view: its regions scroll, and once
//! that is drawn and the control is seen to be there, the key acts on it. Until
//! then it is [`Pending`], which it is no longer when the next key comes: see
//! [`AccessKeys::finish_all`]. A control that scrolling does not show, as one in a
//! collapsed box, never acts, and the regions go back.

use std::cell::{Cell, RefCell};
use std::cmp::Reverse;
use std::collections::HashMap;
use std::ops::Range;
use std::panic::Location;
use std::rc::{Rc, Weak};

use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::{
    AnyElement, App, Bounds, ClickEvent, DispatchPhase, Element, ElementId, FocusHandle, Global,
    GlobalElementId, HighlightStyle, InputPreference, InspectorElementId, IntoElement, KeyBinding,
    KeyContext, KeyDownEvent, KeyUpEvent, KeyboardButton, KeyboardClickEvent, Keystroke,
    KeystrokeEvent, LayoutId, Modifiers, ModifiersChangedEvent, MouseDownEvent, MouseUpEvent,
    OperatingSystem, Pixels, SharedString, Styled as _, StyledText, Subscription, UnderlineStyle,
    Window, WindowId, canvas,
};
use web_time::{Duration, Instant};

use crate::layout::{Reach, Way, way_to};

/// The letter that works a control with Alt, or an item of an open menu alone.
///
/// Made from the letter: `access_key('s')`. The control underlines the letter
/// in its text where it stands alone in brackets, as in "開く(O)...", or else
/// the first one. A capital looks for that capital first, so `'A'` is the
/// second word's in "Replace All".
///
/// Where a translator marked another one, [`at`](Self::at) says which:
///
/// ```ignore
/// // The c of "case", not of "Match".
/// Checkbox::new("case").label("Match case").access_key(AccessKey::new('c').at(6))
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AccessKey {
    key: char,
    at: Option<usize>,
}

impl AccessKey {
    /// The access key `key`, in either case.
    pub const fn new(key: char) -> Self {
        Self { key, at: None }
    }

    /// Underlines the letter that starts at the byte `at` of the control's
    /// text: where the character after the `&` of a Windows caption is once
    /// the `&` is taken out.
    ///
    /// It changes nothing about which key works the control. A place that is
    /// not one of the key's own letters, as past the end of the text or in the
    /// middle of a character, is ignored.
    #[must_use]
    pub const fn at(mut self, at: usize) -> Self {
        self.at = Some(at);
        self
    }

    /// The letter.
    pub const fn key(&self) -> char {
        self.key
    }
}

impl From<char> for AccessKey {
    fn from(key: char) -> Self {
        Self::new(key)
    }
}

/// Whether `typed` is the access key `key`, whatever the case of either.
///
/// Turkish has the pairs İ and i, and I and ı, of which Unicode's own case
/// mapping knows neither: it pairs I with i.
pub(crate) fn is_key(key: char, typed: char) -> bool {
    key.to_lowercase().eq(typed.to_lowercase())
        || matches!(
            (key, typed),
            ('İ', 'i') | ('i', 'İ') | ('I', 'ı') | ('ı', 'I')
        )
}

/// The first character of `label` that is `key` in any case.
fn first(label: &str, key: char) -> Option<Range<usize>> {
    find(label, |c| is_key(key, c))
}

/// Where a control's or menu item's `label` shows its access key: at the place
/// the key says if it is there, at a key [`in_brackets`], or at the first
/// character that is `key` exactly when `key` is a capital, so `A` is the
/// second word of "Replace All", and otherwise at the [`first`] in any case.
pub(crate) fn position(label: &str, key: AccessKey) -> Option<Range<usize>> {
    let AccessKey { key, at } = key;
    at.and_then(|at| placed(label, key, at))
        .or_else(|| in_brackets(label, key))
        .or_else(|| {
            key.is_uppercase()
                .then(|| find(label, |c| c == key))
                .flatten()
        })
        .or_else(|| first(label, key))
}

/// The character of `label` that starts at the byte `at`, if it is `key`.
fn placed(label: &str, key: char, at: usize) -> Option<Range<usize>> {
    let c = label.get(at..)?.chars().next()?;
    is_key(key, narrow(c)).then(|| at..at + c.len_utf8())
}

/// The ASCII character that `c` is the full-width form of, or `c`.
fn narrow(c: char) -> char {
    match c {
        // Full-width forms are ASCII's, moved by a constant.
        '！'..='～' => char::from_u32(c as u32 - 0xFEE0).unwrap_or(c),
        _ => c,
    }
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
            (is_key(key, narrow(c)) && matches!(inside.next(), Some(')' | '）')))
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
pub(crate) fn shortcut(key: AccessKey, cx: &App) -> Option<SharedString> {
    (cx.platform_info().os != OperatingSystem::Mac)
        .then(|| format!("Alt+{}", crate::keys::uppercase_key_char(key.key)).into())
}

pub(crate) fn single_char(text: &str) -> Option<char> {
    let mut chars = text.chars();
    chars.next().filter(|_| chars.next().is_none())
}

/// The letters a keystroke stands for. Neither is a control character or a
/// space.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Letters {
    /// The character the key types.
    pub(crate) typed: Option<char>,
    /// The name of the key, where it says more than what it types: on a
    /// layout of another script, the Latin letter in its place.
    pub(crate) key: Option<char>,
}

impl Letters {
    /// Both, in the order to try them.
    pub(crate) fn each(self) -> impl Iterator<Item = char> {
        self.typed.into_iter().chain(self.key)
    }
}

/// The letters `keystroke` stands for, whatever its modifiers.
///
/// The key's name counts where nothing single is typed, and where it is a
/// Latin letter and the typed character is not: н on a Russian layout is also
/// Y, and `;` on a Greek one is also Q on Windows. It does not count otherwise,
/// as for ö on a German layout, which Linux names `;`.
pub(crate) fn letters(keystroke: &Keystroke) -> Letters {
    let single = |text: &str| single_char(text).filter(|c| !(c.is_control() || c.is_whitespace()));
    let typed = keystroke.key_char.as_deref().and_then(single);
    let key = single(&keystroke.key).filter(|key| {
        typed.is_none_or(|typed| key.is_ascii_alphabetic() && !typed.is_ascii_alphabetic())
    });
    Letters { typed, key }
}

/// The letters of a keystroke that asks for an access key: Alt and one
/// character. Not Ctrl+Alt, which is AltGr on European layouts, nor a
/// keystroke a text field takes as a character, and nothing on macOS, where
/// Option is a typing key.
pub(crate) fn asked(
    keystroke: &Keystroke,
    preference: InputPreference,
    cx: &App,
) -> Option<Letters> {
    if !is_alt(keystroke.modifiers, cx) || preference == InputPreference::CharacterInput {
        return None;
    }
    let letters = letters(keystroke);
    letters.each().next().map(|_| letters)
}

fn is_alt(modifiers: Modifiers, cx: &App) -> bool {
    modifiers.alt
        && !(modifiers.control || modifiers.platform || modifiers.function)
        && cx.platform_info().os != OperatingSystem::Mac
}

/// The character of a plain letter keystroke (with optional Shift) for a
/// surface with [`AccessKeySurface::access_keys_without_alt`]. Counts only the
/// character actually typed — never falling back to the physical key — so AltGr
/// (`€` on E, `ń` on N) cannot match the underlying letter on any platform.
fn asked_plain(keystroke: &Keystroke, preference: InputPreference, cx: &App) -> Option<char> {
    let m = keystroke.modifiers;
    if m.alt
        || m.control
        || m.platform
        || m.function
        || preference == InputPreference::CharacterInput
        || cx.platform_info().os == OperatingSystem::Mac
    {
        return None;
    }
    let single = |text: &str| single_char(text).filter(|c| !(c.is_control() || c.is_whitespace()));
    match keystroke.key_char.as_deref() {
        Some(typed) => single(typed),
        None => single(&keystroke.key),
    }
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
    /// Whether this is not the control but a label of it, elsewhere.
    is_label: bool,
    /// What the key does beyond focusing the control.
    activate: Option<Activate>,
    click: ClickEvent,
    /// The control with its border and the focus ring around it.
    bounds: Bounds<Pixels>,
    /// What cuts it off.
    clip: Bounds<Pixels>,
    /// Whether any of it shows.
    in_view: bool,
}

/// The letter of a control that is drawn and cannot be used. The key's other
/// letter does not go to another control in its place.
struct Claim {
    key: char,
    /// The layer it is drawn in.
    at: Place,
    /// The layer that opened the popup it is in, or `at` outside one.
    owner: Place,
}

/// A key that waits for its control to be scrolled into view.
struct Pending {
    /// The letter that matched, of those the keystroke stands for.
    key: char,
    /// The controls that have the key, from the one to go to first.
    matching: Vec<FocusHandle>,
    /// Whether there is only the one, which the key presses.
    press: bool,
    /// The regions scrolled for the first control, and where they were. Empty
    /// while they are on their way back from one that did not show.
    before: Way,
    /// What had focus when the key was pressed.
    focused: Option<FocusHandle>,
    /// Whether the scrolled frame is drawn, or being drawn.
    drawn: bool,
}

/// Puts back each scroll region in `before`. Returns whether any was put back.
fn restore(before: &mut Way) -> bool {
    if before.is_empty() {
        return false;
    }
    for (scroll, offset) in before.drain(..) {
        scroll.set_offset(offset);
    }
    true
}

/// Which access keys answer while a surface over the page is open, as
/// [`AccessKeySurface`] tells the window.
///
/// A match on it outside the library needs a wildcard arm.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum AccessKeyReach {
    /// The surface's letters answer while the keyboard is in it. They come
    /// before the page's and before the application's shortcuts, and the letters
    /// it does not have are the page's as ever. While the keyboard is elsewhere
    /// its letters do nothing. This is how a non-modal `Dialog` or `Drawer` and a
    /// `Popover` behave. The default.
    #[default]
    WhileFocused,
    /// As [`WhileFocused`](Self::WhileFocused) while the keyboard is in the
    /// surface. While it is elsewhere, its letters answer too, after those of
    /// the page and after the application's shortcuts, but before those of a
    /// `MenuBar`. For a tool window that is used along with the page.
    Anywhere,
    /// While the keyboard is in the surface, only its letters answer. While it is
    /// elsewhere, they do nothing. A key already held before the surface opened,
    /// or arriving within 0.7 s of the window opening or becoming active, is
    /// swallowed until released or quiet for longer than 0.7 s. This is how a
    /// `Popover` that traps focus behaves.
    Trapping,
    /// Only the surface's letters answer, wherever the keyboard is, and Alt
    /// underlines none behind it. A key already held before the surface opened,
    /// or arriving within 0.7 s of the window opening or becoming active, is
    /// swallowed until released or quiet for longer than 0.7 s. This is how a
    /// modal `Dialog` or `Drawer` behaves.
    Modal,
}

impl AccessKeyReach {
    /// The reach of a popover, which may trap focus.
    pub(crate) fn trapping(traps: bool) -> Self {
        if traps {
            Self::Trapping
        } else {
            Self::WhileFocused
        }
    }

    /// Whether the letters behind the surface are out of reach while it has
    /// focus.
    fn is_closed(self) -> bool {
        matches!(self, Self::Trapping | Self::Modal)
    }
}

/// Where something is drawn. What is over it is greater: in a higher layer or,
/// in the same one, inside it or in a surface that opened later.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Place {
    layer: usize,
    /// The openings of the surfaces it is in, from the outermost.
    path: Rc<[u64]>,
}

impl Place {
    /// The place of what is being drawn, with a popup counted to the layer that
    /// opened it.
    pub(crate) fn owner() -> Self {
        Self {
            layer: crate::layer::owner(),
            path: path(),
        }
    }
}

/// One opening of a surface over the page: from the first frame it is in until
/// a frame without it.
struct Opening {
    /// Higher than that of every surface that opened before.
    number: u64,
    /// Whether the letters in it are underlined until it closes.
    underlined: Cell<bool>,
}

/// The surface that what is being drawn is in.
#[derive(Clone)]
pub(crate) struct Scope {
    opening: Rc<Opening>,
    /// The numbers of the openings around it and its own.
    path: Rc<[u64]>,
}

thread_local! {
    static SCOPE: RefCell<Option<Scope>> = const { RefCell::new(None) };
}

/// The surface over the page that what is being drawn is in.
pub(crate) fn scope() -> Option<Scope> {
    SCOPE.with_borrow(Clone::clone)
}

fn path() -> Rc<[u64]> {
    scope().map_or_else(|| Rc::new([]) as Rc<[u64]>, |scope| scope.path)
}

/// Sets the surface things are drawn in while it lives, and the one around it
/// back afterwards.
pub(crate) struct InScope(Option<Scope>);

impl InScope {
    pub(crate) fn enter(scope: Option<Scope>) -> Self {
        Self(SCOPE.replace(scope))
    }
}

impl Drop for InScope {
    fn drop(&mut self) {
        SCOPE.set(self.0.take());
    }
}

impl Target {
    /// How the regions around it have to scroll for it, if that would show it.
    fn way(&self, window: &mut Window, cx: &mut App) -> Way {
        way_to(
            &self.focus,
            self.bounds,
            self.clip,
            self.is_label,
            window,
            cx,
        )
    }

    /// Does what its key does. One of several is only focused. Returns whether
    /// anything took focus or ran.
    fn act(&self, press: bool, window: &mut Window, cx: &mut App) -> bool {
        let focused = if self.takes_focus || !press {
            self.take_focus(window, cx)
        } else {
            false
        };
        if press && let Some(activate) = &self.activate {
            activate(&self.click, window, cx);
            return true;
        }
        focused
    }

    fn take_focus(&self, window: &mut Window, cx: &mut App) -> bool {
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
                return false;
            }
        }
        // As in a dialog of Windows, what is typed next replaces the text.
        if let Some(keys) = of(window, cx) {
            for editor in live(&keys.editors) {
                editor.select_line(window, cx);
            }
        }
        true
    }
}

struct Surface {
    root: FocusHandle,
    reach: AccessKeyReach,
    without_alt: bool,
    scope: Scope,
    /// The layer it is drawn in.
    at: Place,
    /// The layer that opened it if it is a popup, or `at`.
    owner: Place,
}

/// The modal surface over all others.
fn top_modal(surfaces: &[Rc<Surface>]) -> Option<&Rc<Surface>> {
    let modals = surfaces.iter().filter(|s| s.reach == AccessKeyReach::Modal);
    modals.max_by(|a, b| a.owner.cmp(&b.owner))
}

/// The controls that have a letter in one layer of the window.
struct Layer {
    /// The surface over the page that they are in, or none for the page.
    surface: Option<Rc<Surface>>,
    /// Whether focus is in that surface.
    has_focus: bool,
    targets: Vec<Rc<Target>>,
}

impl Layer {
    fn is_in_view(&self) -> bool {
        self.targets.iter().any(|target| target.in_view)
    }
}

/// A key that is held down, as far as the window knows.
struct Pressed {
    /// The key as the platform names it.
    key: String,
    /// When it was last known to be down: when it was pressed, or repeated for
    /// certain.
    at: Instant,
    /// When it was last pressed, or repeated.
    seen: Instant,
    /// Whether it was pressed again with no release heard in between.
    repeated: bool,
    /// Whether something has had focus since it was pressed, so that the window
    /// would have heard its release.
    heard: bool,
    /// The key pressed before it, if that is still held.
    over: Option<String>,
    /// Whether it was answered or swallowed before the application's bindings.
    /// The window hears nothing more of it until it is released.
    early: bool,
    /// Whether this key was swallowed as held from elsewhere (arrived within
    /// [`AFTER_ACTIVE`] of window open or activation). Ends once quiet for
    /// longer than [`AFTER_ACTIVE`], even if its release was missed.
    swallowed: bool,
}

/// Outcome of checking surfaces over the page before bindings.
enum Early {
    None,
    Answered,
    Swallowed,
}

/// A text field or a text area that is drawn and can be typed in.
pub(crate) trait Editor {
    /// Whether it currently holds keyboard focus.
    fn is_focused(&self, window: &Window, cx: &App) -> bool;
    /// Whether it has focus and marked text.
    fn is_composing(&self, window: &Window, cx: &App) -> bool;
    /// Selects the whole text if it is of one line and has focus.
    fn select_line(&self, window: &mut Window, cx: &mut App);
}

/// A menu bar's names, which are asked after everything on the page.
pub(crate) trait Bar {
    /// None when focus is not in the bar, and otherwise whether one of its
    /// menus is open.
    fn menu_with_focus(&self, window: &Window, cx: &App) -> Option<bool>;
    /// Opens the menu with the access key `typed`, if there is one.
    fn open(&self, typed: char, window: &mut Window, cx: &mut App) -> bool;
    /// Whether a name that can be reached has the access key `typed`, on a
    /// disabled menu too.
    fn has(&self, typed: char, window: &Window, cx: &App) -> bool;
}

/// How long after one press of a key with nothing focused the next press of
/// it is the same one, still held. GPUI tells a held key, and the release of
/// one, only to a focused element's ancestors. With no such event, two quick
/// presses and a slow repeat cannot be distinguished. Never override a real
/// key-down event for this alone.
/// The time runs from when the key was last known to be down, so that it ends
/// for someone who presses it again and again.
const HELD: Duration = Duration::from_millis(1100);

/// Presses of one key that are closer than this are a held key's: a finger is
/// not so fast. Platforms repeat a key every 25 to 40 ms unless told otherwise.
const RAPID: Duration = Duration::from_millis(75);

/// How long after a window opened or became active a first key event that this
/// window did not hear go down counts as held from elsewhere in a modal or
/// trapping surface, and how long such a swallowed key must stay quiet to end
/// when its release was missed. Covers the longest system repeat delay (660 ms
/// on X11) plus margin.
const AFTER_ACTIVE: Duration = Duration::from_millis(700);

/// The access keys of one window. Everything drawn is held by the painted
/// frame, a cached view's included, so a control answers while it is drawn.
#[derive(Default)]
pub(crate) struct AccessKeys {
    targets: RefCell<Vec<Weak<Target>>>,
    claims: RefCell<Vec<Weak<Claim>>>,
    underlines: RefCell<Vec<Weak<()>>>,
    surfaces: RefCell<Vec<Weak<Surface>>>,
    bars: RefCell<Vec<Weak<dyn Bar>>>,
    /// Whether Alt is held, so the underlines show.
    shown: Cell<bool>,
    /// Whether Alt was held when the window last heard of the modifiers.
    alt: Cell<bool>,
    /// Whether the window heard Alt being pressed by itself, and it still is.
    /// It is not what AltGr leaves on Windows, which lets go of its Ctrl first,
    /// nor an Alt that was held on the way here from another window.
    lone_alt: Cell<bool>,
    /// The topmost painted modal surface, for underline visibility this frame.
    modal: RefCell<Option<Place>>,
    /// How many surfaces over the page have opened.
    openings: Cell<u64>,
    /// Whether the key press on its way through the window is a repeat.
    repeat: Cell<Option<bool>>,
    /// The window's editors, which are asked before a keystroke.
    editors: RefCell<Vec<Weak<dyn Editor>>>,
    /// Focus handles of controls with active type-ahead (`List`, `Tree`), so
    /// plain-letter access keys yield to them even when no item matches.
    type_ahead: RefCell<Vec<Weak<FocusHandle>>>,
    /// An editor has marked text and needs this keystroke.
    composing: Cell<bool>,
    /// The last key pressed, until it is seen to be released.
    pressed: RefCell<Option<Pressed>>,
    /// The last key answered, as the platform names it, until it is seen to be
    /// released.
    answered: RefCell<Option<String>>,
    /// Where a control that got focus is left to be scrolled into view.
    reach: Reach,
    /// A control out of view that a key is on its way to.
    pending: RefCell<Option<Pending>>,
    /// Whether [`finish`](Self::finish) ran in this keystroke's interceptor,
    /// leaving targets and surfaces behind what it did.
    stale: Cell<bool>,
    /// Whether the window is currently active, so repeated activation
    /// notifications (such as X11 focus flicker) do not restart the window.
    active: Cell<bool>,
    /// When the window opened or last became active.
    active_since: Cell<Option<Instant>>,
    /// Keys whose release this window heard within [`AFTER_ACTIVE`] of
    /// [`active_since`](Self::active_since), so a fresh second press answers.
    released_since_active: RefCell<Vec<String>>,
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

/// Leaves every keystroke to `editor` while it has marked text, for as long as
/// it lives. The keystroke is not consumed: the platform may still need to
/// insert a character. An access key that focuses the editor selects its text.
pub(crate) fn add_editor(editor: &Rc<dyn Editor>, window: &Window, cx: &App) {
    if let Some(keys) = of(window, cx) {
        add(&keys.editors, editor);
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
/// held, the keyboard is in a menu bar, or in a menu or a surface over the page
/// that the keyboard opened. They are not until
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

/// Whether the underlines of access keys show in `window`, in what is being
/// drawn.
pub(crate) fn is_shown(window: &Window, cx: &App) -> bool {
    // Until the surface closes, also while a modal one is over it.
    if scope().is_some_and(|scope| scope.opening.underlined.get()) {
        return true;
    }
    let keys = of(window, cx);
    if !(always_show_access_keys(cx) || keys.as_ref().is_some_and(|keys| keys.shown.get())) {
        return false;
    }
    // Labels are laid out before their focus handles are in this frame's
    // tree. Use the place of the painted modal, as for popup hit testing.
    keys.is_none_or(|keys| {
        let modal = keys.modal.borrow();
        modal.as_ref().is_none_or(|modal| Place::owner() >= *modal)
    })
}

/// Whether what is drawn at `owner` is behind a modal surface.
pub(crate) fn is_behind_modal(owner: &Place, window: &Window, cx: &App) -> bool {
    of(window, cx).is_some_and(|keys| keys.modal_place().is_some_and(|modal| *owner < modal))
}

/// Where to underline the access key `key` in `label`, while they show.
pub(crate) fn shown(
    label: &str,
    key: Option<AccessKey>,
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

/// Notes that an element drawn in this frame can show an access-key underline,
/// even when it is not itself a target (such as `Text::access_key`).
pub(crate) fn mark_underline(window: &mut Window, cx: &App) {
    if let Some(keys) = of(window, cx) {
        let marker = Rc::new(());
        add(&keys.underlines, &marker);
        hold(marker, window);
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
    key: AccessKey,
    focus: &FocusHandle,
    takes_focus: bool,
    activate: Option<Activate>,
) -> impl IntoElement + use<> {
    paint_target(
        key,
        focus.clone(),
        activate,
        Targeted {
            takes_focus,
            ..Targeted::default()
        },
    )
}

/// Makes the box that tracks `focus` the target of `key`, which focuses the
/// first tab stop in it.
#[cfg(feature = "field")]
pub(crate) fn box_target(key: AccessKey, focus: &FocusHandle) -> impl IntoElement + use<> {
    let how = Targeted {
        takes_focus: true,
        is_box: true,
        ..Targeted::default()
    };
    paint_target(key, focus.clone(), None, how)
}

/// Makes the label this is a child of the target of `key`, which focuses the
/// `control` it names.
pub(crate) fn label_target(key: AccessKey, control: &FocusHandle) -> impl IntoElement + use<> {
    let how = Targeted {
        takes_focus: true,
        is_label: true,
        ..Targeted::default()
    };
    paint_target(key, control.clone(), None, how)
}

/// How a [`Target`] stands to what it focuses.
#[derive(Clone, Copy, Default)]
struct Targeted {
    takes_focus: bool,
    is_box: bool,
    is_label: bool,
}

fn paint_target(
    key: AccessKey,
    focus: FocusHandle,
    activate: Option<Activate>,
    how: Targeted,
) -> impl IntoElement + use<> {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, cx| {
            let Some(keys) = of(window, cx) else {
                return;
            };
            // A scroll container still paints its fully clipped children.
            let clip = window.content_mask().bounds;
            let target = Rc::new(Target {
                key: key.key,
                focus,
                takes_focus: how.takes_focus,
                is_box: how.is_box,
                is_label: how.is_label,
                activate,
                click: ClickEvent::Keyboard(KeyboardClickEvent {
                    button: KeyboardButton::Enter,
                    bounds,
                }),
                bounds: bounds.dilate(cx.fluent().stroke.thick),
                clip,
                in_view: !bounds.intersect(&clip).is_empty(),
            });
            add(&keys.targets, &target);
            hold(target, window);
        },
    )
    .absolute()
    .inset_0()
}

/// Marks `focus` as a control that handles plain-letter type-ahead while
/// directly focused, for as long as it is painted in the frame.
#[cfg(any(feature = "list", feature = "tree"))]
pub(crate) fn type_ahead_guard(focus: &FocusHandle) -> impl IntoElement + use<> {
    let focus = focus.clone();
    canvas(
        |_, _, _| {},
        move |_, _, window, cx| {
            if let Some(keys) = of(window, cx) {
                let handle = Rc::new(focus.clone());
                add(&keys.type_ahead, &handle);
                hold(handle, window);
            }
        },
    )
    .absolute()
    .size_0()
}

/// Keeps the letter `key` for the control this is a child of, which cannot be
/// used as it is.
pub(crate) fn claim(key: AccessKey) -> impl IntoElement + use<> {
    // As the control is laid out, for the reason a surface's layers are.
    let owner = Place::owner();
    let at = Place {
        layer: crate::layer::current(),
        path: owner.path.clone(),
    };
    canvas(
        |_, _, _| {},
        move |_, _, window, cx| {
            if let Some(keys) = of(window, cx) {
                let claim = Rc::new(Claim {
                    key: key.key,
                    at,
                    owner,
                });
                add(&keys.claims, &claim);
                hold(claim, window);
            }
        },
    )
    .absolute()
    .size_0()
}

/// Tells the window that an element of the application's own is a surface over
/// the page, whose access keys come first as a `Dialog`'s do.
///
/// Without it, the controls in a floating window you draw yourself are the
/// page's, and an application shortcut such as Alt+C takes the letter from them
/// even while the keyboard is in the floating window. `Dialog`, `Drawer`,
/// `Popover` and `TeachingPopover` need no such element.
///
/// Give it the focus handle the surface tracks, and the surface:
///
/// ```
/// # #[cfg(feature = "button")]
/// # mod example {
/// use fluent_components::{AccessKeyReach, AccessKeySurface, Button};
/// use gpui_kit::*;
///
/// /// A find window that floats over the text and can be used along with it.
/// fn find_window(focus: &FocusHandle) -> impl IntoElement {
///     deferred(
///         AccessKeySurface::new(
///             focus,
///             div()
///                 .track_focus(focus)
///                 .absolute()
///                 .child(Button::new("count").label("Count").access_key('c')),
///         )
///         .with_reach(AccessKeyReach::WhileFocused),
///     )
/// }
/// # }
/// ```
///
/// The letters in the surface are underlined from the start if the keyboard
/// opened it, and otherwise once Alt is pressed, until it closes.
///
/// It draws nothing, takes no room and moves no focus. Draw it only while the
/// surface is open: one that was not drawn for a frame opens anew. If the surface
/// is `deferred`, put this inside, as above, so that it is around the surface when
/// that is drawn. It does nothing in a window that has no access keys, and on
/// macOS.
///
/// A `Dialog` and an overlay `Drawer` count as over every surface that is drawn on
/// the page, whatever its priority: one that belongs over them goes in their
/// content.
#[must_use]
pub struct AccessKeySurface {
    root: FocusHandle,
    reach: AccessKeyReach,
    without_alt: bool,
    surface: AnyElement,
    /// Made when it is laid out.
    scope: Option<Scope>,
    /// The layer it is drawn in and the one that opened it, as it is laid out.
    /// What is `deferred` in a dialog is painted after the dialog's layer.
    layers: (usize, usize),
}

impl AccessKeySurface {
    /// Makes `surface` a surface over the page. `focus` is the handle it, or an
    /// element in it that is around all its controls, tracks with `track_focus`
    /// or `focus_trap`.
    pub fn new(focus: &FocusHandle, surface: impl IntoElement) -> Self {
        Self {
            root: focus.clone(),
            reach: AccessKeyReach::default(),
            without_alt: false,
            surface: surface.into_any_element(),
            scope: None,
            layers: (0, 0),
        }
    }

    /// Sets which letters answer while the surface is open. The default is
    /// [`AccessKeyReach::WhileFocused`].
    ///
    /// It is about access keys only: a surface that keeps Tab inside, or the
    /// pointer off the page, does that itself.
    pub fn with_reach(mut self, reach: AccessKeyReach) -> Self {
        self.reach = reach;
        self
    }

    /// Which letters answer while the surface is open.
    pub fn reach(&self) -> AccessKeyReach {
        self.reach
    }

    /// Lets a plain letter press a control in this surface without holding Alt,
    /// as in a Windows message box. Off by default.
    ///
    /// Intended for surfaces without a text field. Counts only when the
    /// character typed is the letter itself (ignoring case), so Shift works and
    /// AltGr (`€` on E) does not. Only the topmost active surface answers: a
    /// surface over this one without the switch never lets plain letters
    /// through. Yields to Fluent text fields, editors, IME composition, held
    /// keys and focused lists, trees, pickers or menus with type-ahead (custom
    /// application `EntityInputHandler`s outside Fluent's fields need an
    /// `"Input"` key context or their own `on_key_down` handler). Underlines
    /// follow the usual rules. Does nothing on macOS.
    pub fn access_keys_without_alt(mut self, enabled: bool) -> Self {
        self.without_alt = enabled;
        self
    }

    /// The scope of what is in the surface in this frame, which goes on with its
    /// opening if the last frame had it.
    fn scope(&self, window: &Window, cx: &App) -> Scope {
        let keys = of(window, cx);
        let drawn = keys.as_ref().and_then(|keys| {
            let surfaces = keys.surfaces.borrow();
            let mut drawn = surfaces.iter().rev().filter_map(Weak::upgrade);
            drawn.find(|surface| surface.root == self.root)
        });
        let opening = drawn.map_or_else(
            || {
                let number = keys.as_ref().map_or(0, |keys| {
                    keys.openings.set(keys.openings.get() + 1);
                    keys.openings.get()
                });
                // As Windows does: what the keyboard opened shows its letters.
                let underlined = cx.platform_info().os != OperatingSystem::Mac
                    && keys.is_some_and(|keys| {
                        keys.lone_alt.get() || window.last_input_was_keyboard()
                    });
                Rc::new(Opening {
                    number,
                    underlined: Cell::new(underlined),
                })
            },
            |surface| surface.scope.opening.clone(),
        );
        let path = path().iter().copied().chain([opening.number]).collect();
        Scope { opening, path }
    }
}

// A control is turned into elements when it is laid out, and a list makes its
// rows in prepaint, so the scope is open in all three phases.
impl Element for AccessKeySurface {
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
    ) -> (LayoutId, ()) {
        self.scope = Some(self.scope(window, cx));
        self.layers = (crate::layer::current(), crate::layer::owner());
        let _scope = InScope::enter(self.scope.clone());
        (self.surface.request_layout(window, cx), ())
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
        let _scope = InScope::enter(self.scope.clone());
        self.surface.prepaint(window, cx);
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
        if let Some((keys, scope)) = of(window, cx).zip(self.scope.as_ref()) {
            let at = |layer| Place {
                layer,
                path: scope.path.clone(),
            };
            let surface = Rc::new(Surface {
                root: self.root.clone(),
                reach: self.reach,
                without_alt: self.without_alt,
                scope: scope.clone(),
                at: at(self.layers.0),
                owner: at(self.layers.1),
            });
            add(&keys.surfaces, &surface);
            hold(surface, window);
        }
        let _scope = InScope::enter(self.scope.clone());
        self.surface.paint(window, cx);
    }
}

/// Subscriptions the window's Fluent surface keeps for its access keys.
pub(crate) struct AccessKeyListeners {
    keys: Rc<AccessKeys>,
    _before: Subscription,
    _after: Subscription,
}

impl AccessKeyListeners {
    pub(crate) fn new(reach: Reach, window: &Window, cx: &mut App) -> Self {
        let id = window.window_handle();
        let keys = Rc::new(AccessKeys {
            reach,
            active: Cell::new(window.is_window_active()),
            active_since: Cell::new(Some(cx.background_executor().now())),
            ..AccessKeys::default()
        });
        let windows = &mut cx.default_global::<Windows>().keys;
        windows.retain(|_, keys| keys.strong_count() > 0);
        windows.insert(id.window_id(), Rc::downgrade(&keys));
        Self {
            // A binding of Alt alone can take its release before the window's
            // listeners hear it. Interceptors come before bindings.
            _before: cx.intercept_keystrokes({
                let keys = keys.clone();
                move |event, window, cx| {
                    if window.window_handle() == id {
                        // Nothing to do for a key that comes as an event of
                        // its own. Only code that sends two keys in one update
                        // has the last one still waiting here. What it presses
                        // can stop this key, and GPUI does not tell whether an
                        // interceptor before this one did: the key goes on.
                        let finished = keys.finish(window, cx);
                        keys.stale.set(finished);
                        if finished {
                            cx.propagate();
                        }
                        keys.repeat.set(None);
                        let alt = event.keystroke.modifiers.alt;
                        let editors = if !event.keystroke.is_modifier_key() {
                            live(&keys.editors)
                        } else {
                            vec![]
                        };
                        let composing =
                            editors.iter().any(|editor| editor.is_composing(window, cx));
                        keys.composing.set(composing);
                        let key = &event.keystroke.key;
                        keys.answered.borrow_mut().take_if(|last| last != key);
                        if !alt {
                            keys.hide(window);
                        }
                        let answered = keys.answer_early(event, window, cx);
                        // Alt alone comes here too, long after another key.
                        if !event.keystroke.is_modifier_key() {
                            keys.hear_release(window, cx);
                        }
                        if answered {
                            // Last: what the control did may have let it on.
                            cx.stop_propagation();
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
                    {
                        if let Some(asked) = asked(&event.keystroke, event.input_preference, cx) {
                            keys.answer(&event.keystroke.key, asked, window, cx);
                        } else if let Some(plain) =
                            asked_plain(&event.keystroke, event.input_preference, cx)
                        {
                            keys.answer_plain(event, plain, window, cx);
                        }
                    }
                }
            }),
            keys,
        }
    }

    pub(crate) fn keys(&self) -> &Rc<AccessKeys> {
        &self.keys
    }

    /// Notes that the window became active, starting the short window during
    /// which an unseen key arriving in a modal or trapping surface counts as
    /// held from elsewhere.
    pub(crate) fn activated(&self, cx: &App) {
        self.keys.note_activated(cx.background_executor().now());
    }

    /// Drops a key that waits, and takes the underlines away, when focus or
    /// activation is lost.
    pub(crate) fn clear(&self, window: &mut Window, cx: &mut App) {
        if self.keys.abort() {
            window.defer(cx, |window, _| window.refresh());
        }
        // A dialog that closes can leave nothing focused while its key is still
        // held. In another window the release is not heard.
        if !window.is_window_active() {
            self.keys.active.set(false);
            self.keys.pressed.take();
            self.keys.released_since_active.borrow_mut().clear();
            self.keys.alt.set(false);
            self.keys.lone_alt.set(false);
        }
        let pressed = self.keys.pressed.borrow_mut().as_mut().map(|pressed| {
            // Whoever hears of the loss may give something focus at once.
            std::mem::take(&mut pressed.heard)
        });
        if pressed == Some(true) {
            self.keys.hear_release(window, cx);
        }
        self.let_go(window, cx);
    }

    /// Takes the underlines away when the release of Alt is not heard. This can
    /// run at the end of a draw, which ignores a refresh.
    fn let_go(&self, window: &mut Window, cx: &mut App) {
        self.keys.answered.take();
        if self.keys.shown.replace(false) {
            window.defer(cx, |window, _| window.refresh());
        }
    }

    /// Before a frame: keeps underline visibility in step with whether Alt is
    /// still held in an active, focused window (recovering if a closing
    /// surface briefly cleared focus while Alt stayed down, and clearing if
    /// Alt was released where the window could not hear it). A key that waited
    /// for this frame can go on after it.
    pub(crate) fn prepare(&self, window: &mut Window, cx: &mut App) {
        if let Some(pending) = self.keys.pending.borrow_mut().as_mut() {
            pending.drawn = true;
        }
        if !window.modifiers().alt {
            // Its release is not heard while nothing has focus.
            self.keys.alt.set(false);
            self.keys.lone_alt.set(false);
        }
        let held = window.is_window_active()
            && window.focused(cx).is_some()
            && is_alt(window.modifiers(), cx);
        if self.keys.shown.get() && !held {
            self.let_go(window, cx);
        } else if !self.keys.shown.get() && held && self.keys.has_underlines() {
            self.keys.shown.set(true);
            window.defer(cx, |window, _| window.refresh());
        }
        let modal = self.keys.modal_place();
        self.keys.modal.replace(modal.clone());
        if self.keys.shown.get() && self.keys.lone_alt.get() {
            // One that a modal surface was over when Alt was pressed.
            self.keys.keep_underlined();
        }
        if self.keys.shown.get() || always_show_access_keys(cx) {
            let keys = self.keys.clone();
            window.defer(cx, move |window, _| {
                if keys.modal_place() != modal {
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
                let is_alone = is_alt(event.modifiers, cx) && window.is_window_active();
                let was_held = keys.alt.replace(event.modifiers.alt);
                let was_alone = keys.lone_alt.get();
                keys.lone_alt.set(is_alone && (was_alone || !was_held));
                if is_alone {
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
        window.on_key_event(move |event: &KeyUpEvent, phase, _, cx| {
            if phase == DispatchPhase::Capture {
                // Any key but the one held before it: with Shift let go of or
                // the layout changed, the platform has another name for a key.
                let key = &event.keystroke.key;
                if keys.is_recently_active(cx.background_executor().now()) {
                    let mut released = keys.released_since_active.borrow_mut();
                    if !released.iter().any(|k| k == key) {
                        released.push(key.clone());
                    }
                }
                let mut pressed = keys.pressed.borrow_mut();
                let prior = pressed
                    .as_mut()
                    .is_some_and(|last| last.over.take_if(|over| over == key).is_some());
                if !prior {
                    pressed.take();
                    keys.answered.take();
                }
            }
        });
        let keys = self.clone();
        window.on_mouse_event(move |_: &MouseDownEvent, phase, window, _| {
            if phase == DispatchPhase::Capture {
                // Unless its release would have been heard, a key can be up.
                let is_held = keys.pressed.borrow().as_ref().is_some_and(|p| p.heard);
                if !is_held {
                    keys.answered.take();
                    keys.pressed.take();
                }
                if keys.abort() {
                    window.refresh();
                }
            }
        });
    }

    /// Where the control that `focus` belongs to is, and what cuts it off: its
    /// label if it has no access key itself.
    pub(crate) fn place_of(&self, focus: &FocusHandle) -> Option<(Bounds<Pixels>, Bounds<Pixels>)> {
        let mut targets = live(&self.targets);
        targets.retain(|target| target.focus == *focus);
        let target = targets.iter().min_by_key(|target| target.is_label)?;
        Some((target.bounds, target.clip))
    }

    fn has_targets(&self) -> bool {
        self.targets.borrow().iter().any(|t| t.strong_count() > 0)
    }

    fn has_underlines(&self) -> bool {
        self.has_targets()
            || self
                .underlines
                .borrow()
                .iter()
                .any(|u| u.strong_count() > 0)
    }

    /// Underlines the letters of the open surfaces until they close, but for
    /// those behind a modal one.
    fn keep_underlined(&self) {
        let surfaces = live(&self.surfaces);
        let modal = top_modal(&surfaces).map(|modal| &modal.owner);
        for surface in &surfaces {
            if modal.is_none_or(|modal| surface.owner >= *modal) {
                surface.scope.opening.underlined.set(true);
            }
        }
    }

    fn show(&self, window: &mut Window) {
        if self.lone_alt.get() {
            // Now: Alt can be let go of before the next frame.
            self.keep_underlined();
        }
        // A window of controls with no access keys is left alone.
        if !self.shown.get() && self.has_underlines() {
            self.shown.set(true);
            window.refresh();
        }
    }

    fn hide(&self, window: &mut Window) {
        if self.shown.replace(false) {
            window.refresh();
        }
    }

    /// Where the topmost modal surface is. All that is less is behind it.
    fn modal_place(&self) -> Option<Place> {
        top_modal(&live(&self.surfaces)).map(|modal| modal.owner.clone())
    }

    /// Notes, once what goes on now is done, whether something has focus: from
    /// then on the window hears the release of the key that is held.
    fn hear_release(self: &Rc<Self>, window: &mut Window, cx: &mut App) {
        let keys = self.clone();
        window.defer(cx, move |window, cx| {
            if let Some(pressed) = keys.pressed.borrow_mut().as_mut() {
                pressed.heard = window
                    .focused(cx)
                    .is_some_and(|focus| focus.is_rendered(window));
            }
        });
    }

    fn note_activated(&self, now: Instant) {
        if self.active.replace(true) {
            return;
        }
        self.active_since.set(Some(now));
        self.released_since_active.borrow_mut().clear();
    }

    fn is_recently_active(&self, now: Instant) -> bool {
        self.active_since
            .get()
            .is_some_and(|since| now - since < AFTER_ACTIVE)
    }

    /// Whether a first event of `key` arriving at `now` may be a repeat of a
    /// key held in another window or program before this window became active.
    fn is_from_elsewhere(&self, key: &str, now: Instant) -> bool {
        self.is_recently_active(now)
            && !self
                .released_since_active
                .borrow()
                .iter()
                .any(|released| released == key)
    }

    /// Notes that `keystroke` was pressed or repeats. Returns whether it is a key
    /// answered or swallowed early that is still held.
    fn press(&self, keystroke: &Keystroke, window: &Window, cx: &App) -> bool {
        if keystroke.is_modifier_key() {
            return false;
        }
        let now = cx.background_executor().now();
        let has_focus = window
            .focused(cx)
            .is_some_and(|focus| focus.is_rendered(window));
        let is_shortcut = keystroke.modifiers.control
            || keystroke.modifiers.platform
            || keystroke.modifiers.function;
        let mut pressed = self.pressed.borrow_mut();
        let last = pressed.take_if(|last| {
            !(last.early && is_shortcut)
                && last.key == keystroke.key
                && if last.swallowed {
                    now - last.seen < AFTER_ACTIVE
                } else {
                    last.heard || now - last.at < HELD
                }
        });
        let over = pressed.take().map(|last| last.key);
        let last = pressed.insert(match last {
            Some(last) => Pressed {
                at: if last.heard || last.swallowed || now - last.seen < RAPID {
                    now
                } else {
                    last.at
                },
                seen: now,
                repeated: true,
                ..last
            },
            None => Pressed {
                key: keystroke.key.clone(),
                at: now,
                seen: now,
                repeated: false,
                heard: has_focus,
                over: over.filter(|over| *over != keystroke.key),
                early: false,
                swallowed: false,
            },
        });
        last.early
    }

    /// Answers a key for a surface over the page before the application's
    /// bindings of it hear it. Returns whether it did, or whether the key is
    /// still held from when it did or from before a modal or trapping surface
    /// opened (also from another window or program within [`AFTER_ACTIVE`] of
    /// window activation). A held or swallowed key must not go on to the page.
    ///
    /// This runs before the window's own dispatch, for which the frame it began
    /// with has to stay as it is: nothing may be drawn here.
    fn answer_early(&self, event: &KeystrokeEvent, window: &mut Window, cx: &mut App) -> bool {
        let keystroke = &event.keystroke;
        if self.press(keystroke, window, cx) {
            return true;
        }
        if self.stale.get() || self.composing.get() || window.has_pending_keystrokes() {
            return false;
        }
        let repeated = self.pressed.borrow().as_ref().is_some_and(|p| p.repeated);
        let now = cx.background_executor().now();
        let held_from_elsewhere = !repeated && self.is_from_elsewhere(&keystroke.key, now);
        let outcome = if let Some(letters) = asked(keystroke, event.input_preference, cx) {
            self.search_surfaces(event, letters, repeated, held_from_elsewhere, window, cx)
        } else if let Some(letter) = asked_plain(keystroke, event.input_preference, cx)
            && !self.is_typing_focus(&event.context_stack, window, cx)
            && has_available_binding(event, window, cx)
        {
            // Intercept a plain letter early only when an outside binding would
            // otherwise steal it before the surface sees it.
            self.search_plain(event, letter, repeated, held_from_elsewhere, window, cx)
        } else {
            Early::None
        };
        self.record_early(&keystroke.key, outcome)
    }

    fn record_early(&self, key: &str, outcome: Early) -> bool {
        match outcome {
            Early::Answered => {
                if let Some(pressed) = self.pressed.borrow_mut().as_mut() {
                    pressed.early = true;
                }
                self.answered.replace(Some(key.to_owned()));
                true
            }
            Early::Swallowed => {
                if let Some(pressed) = self.pressed.borrow_mut().as_mut() {
                    pressed.early = true;
                    pressed.swallowed = true;
                }
                true
            }
            Early::None => false,
        }
    }

    /// Whether focus is currently in a text field, editor, menu, picker or
    /// type-ahead list/tree that owns plain letters.
    fn is_typing_focus(&self, context_stack: &[KeyContext], window: &Window, cx: &App) -> bool {
        if self.composing.get()
            || is_focus_in_popup(window, cx)
            || live(&self.bars)
                .iter()
                .any(|bar| bar.menu_with_focus(window, cx).is_some())
            || live(&self.editors)
                .iter()
                .any(|editor| editor.is_focused(window, cx))
            || live(&self.type_ahead)
                .iter()
                .any(|handle| handle.is_focused(window))
        {
            return true;
        }
        context_stack.iter().any(|ctx| {
            ctx.contains("Input")
                || ctx.contains("FluentTextHost")
                || ctx.contains("FluentTimePicker")
                || ctx.contains("TimeField")
                || ctx.contains("FluentMenu")
                || ctx.contains("FluentMenuList")
                || ctx.contains("FluentListbox")
        })
    }

    /// Checks only the topmost surface layer for a plain letter `letter`. A
    /// surface without `access_keys_without_alt` over one that has it blocks
    /// plain letters from falling through to the surface behind.
    fn search_plain(
        &self,
        event: &KeystrokeEvent,
        letter: char,
        repeated: bool,
        held_from_elsewhere: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> Early {
        if !live(&self.surfaces).iter().any(|s| s.without_alt)
            || is_focus_in_popup(window, cx)
            || live(&self.bars)
                .iter()
                .any(|bar| bar.menu_with_focus(window, cx).is_some())
        {
            return Early::None;
        }
        let (layers, _) = self.layers(letter, window, cx);
        let Some(top) = layers.first() else {
            return Early::None;
        };
        let Some(surface) = top
            .surface
            .as_ref()
            .filter(|s| s.without_alt && (top.has_focus || s.reach == AccessKeyReach::Modal))
        else {
            return Early::None;
        };
        let matching = self.matching(top, window, cx);
        if matching.is_empty() || is_bound_inside(event, &surface.root, window, cx) {
            return Early::None;
        }
        if repeated || (held_from_elsewhere && surface.reach.is_closed()) {
            return if surface.reach.is_closed() {
                Early::Swallowed
            } else {
                Early::None
            };
        }
        self.go_to(&event.keystroke.key, letter, &matching, window, cx);
        Early::Answered
    }

    /// Finds what the letters are for in the surfaces over the page that come
    /// before it, and acts on it unless what has focus in the surface has a
    /// binding of its own for the keystroke, or the key is held (from earlier in
    /// this window or from elsewhere within [`AFTER_ACTIVE`] of activation) in a
    /// modal or trapping surface, in which case it is swallowed.
    ///
    /// A surface that leaves the page in reach answers for what is in view in
    /// it, while it has focus. All else is left for [`search`](Self::search).
    fn search_surfaces(
        &self,
        event: &KeystrokeEvent,
        letters: Letters,
        repeated: bool,
        held_from_elsewhere: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> Early {
        let bars = live(&self.bars);
        if live(&self.surfaces).is_empty()
            || is_focus_in_popup(window, cx)
            || bars
                .iter()
                .any(|bar| bar.menu_with_focus(window, cx).is_some())
        {
            return Early::None;
        }
        for letter in letters.each() {
            let (layers, trapped) = self.layers(letter, window, cx);
            // Whether the page is out of reach.
            let is_closed = layers.iter().all(|layer| layer.surface.is_some());
            let found = layers.iter().find_map(|layer| {
                let is_early = (is_closed || layer.has_focus) && layer.is_in_view();
                let surface = layer.surface.as_ref().filter(|_| is_early)?;
                Some((surface, self.matching(layer, window, cx)))
            });
            let found = match found {
                None if is_closed => {
                    if !trapped && bars.iter().any(|bar| bar.has(letter, window, cx)) {
                        return Early::None;
                    }
                    layers.iter().find_map(|layer| {
                        let matching = self.matching(layer, window, cx);
                        let surface = layer.surface.as_ref()?;
                        (!matching.is_empty()).then_some((surface, matching))
                    })
                }
                found => found,
            };
            if let Some((surface, matching)) = found {
                if is_bound_inside(event, &surface.root, window, cx) {
                    return Early::None;
                }
                if repeated || (held_from_elsewhere && surface.reach.is_closed()) {
                    return if surface.reach.is_closed() {
                        Early::Swallowed
                    } else {
                        Early::None
                    };
                }
                self.go_to(&event.keystroke.key, letter, &matching, window, cx);
                return Early::Answered;
            }
            let has_it = !is_closed
                && layers.iter().any(|layer| {
                    layer
                        .targets
                        .iter()
                        .any(|target| target.in_view || !target.way(window, cx).is_empty())
                });
            if has_it || self.is_claimed(letter, window, cx) {
                return Early::None;
            }
        }
        Early::None
    }

    fn flush_stale(&self, window: &mut Window, cx: &mut App) {
        if self.stale.replace(false) {
            // `finish` ran in the interceptor, after GPUI's pre-key draw: a
            // press may have changed the view or a rollback moved a region.
            window.draw(cx).clear(cx);
            while self.finish(window, cx) {
                window.draw(cx).clear(cx);
            }
            cx.propagate();
        }
    }

    fn take_held(&self, was_answered: bool, window: &Window, cx: &App) -> bool {
        match self.repeat.take() {
            Some(true) => true,
            Some(false) => self.is_repeat(window, cx),
            None => was_answered && self.pressed.borrow().as_ref().is_some_and(|p| p.repeated),
        }
    }

    /// Answers a plain letter without Alt for the topmost opted-in surface,
    /// after bindings and `on_key_down` handlers have had first turn.
    fn answer_plain(
        &self,
        event: &KeystrokeEvent,
        letter: char,
        window: &mut Window,
        cx: &mut App,
    ) {
        if !live(&self.surfaces).iter().any(|s| s.without_alt)
            || self.is_typing_focus(&event.context_stack, window, cx)
        {
            return;
        }
        self.flush_stale(window, cx);
        let was_answered = self.answered.borrow().is_some();
        let repeated = self.pressed.borrow().as_ref().is_some_and(|p| p.repeated);
        let held = self.take_held(was_answered, window, cx) || repeated;
        let now = cx.background_executor().now();
        let held_from_elsewhere = !held && self.is_from_elsewhere(&event.keystroke.key, now);
        let outcome = self.search_plain(event, letter, held, held_from_elsewhere, window, cx);
        if self.record_early(&event.keystroke.key, outcome) || (held && was_answered) {
            cx.stop_propagation();
        }
    }

    /// Answers Alt and the key the platform names `key` once, however long it
    /// is held.
    fn answer(&self, key: &str, letters: Letters, window: &mut Window, cx: &mut App) {
        // The interceptor dropped another key's.
        let was_answered = self.answered.borrow().is_some();
        let held = self.take_held(was_answered, window, cx);
        let answered = if held {
            was_answered
        } else {
            self.search(key, letters, window, cx)
        };
        if answered {
            self.answered.replace(Some(key.to_owned()));
            // Handled: Windows beeps for an Alt keystroke nothing wants.
            cx.stop_propagation();
        }
    }

    /// Whether the key-down event on its way, which does not say that it is a
    /// repeat, is one.
    ///
    /// For a held key an X server sends a release and a press at the same time,
    /// again and again. GPUI drops the releases and passes the presses on as new
    /// ones. So a press is a repeat if no release came before it and the window
    /// would have heard one.
    fn is_repeat(&self, window: &Window, cx: &App) -> bool {
        if matches!(
            cx.platform_info().os,
            OperatingSystem::Windows | OperatingSystem::Mac
        ) {
            return false;
        }
        let pressed = self.pressed.borrow();
        let Some(pressed) = pressed.as_ref().filter(|pressed| pressed.repeated) else {
            return false;
        };
        pressed.heard
            // Pressed while nothing had focus, it opened what has it now, or it
            // was pressed twice. Do not work a control of a new surface unasked.
            || live(&self.surfaces)
                .iter()
                .any(|surface| surface.root.contains_focused(window, cx))
    }

    /// Finds what the letters of the key `key` are for, everywhere for the
    /// first before the second. Returns whether anything was.
    fn search(&self, key: &str, letters: Letters, window: &mut Window, cx: &mut App) -> bool {
        self.flush_stale(window, cx);
        if self.targets.borrow().is_empty() && self.bars.borrow().is_empty() {
            return false;
        }
        for letter in letters.each() {
            if self.search_for(key, letter, window, cx) {
                return true;
            }
            if self.is_claimed(letter, window, cx) {
                return false;
            }
        }
        false
    }

    /// Whether the letter `typed` belongs to something disabled that the
    /// keyboard would reach.
    fn is_claimed(&self, typed: char, window: &Window, cx: &App) -> bool {
        let modal = self.modal_place();
        let trap = self.trap_place(window, cx);
        self.claims
            .borrow()
            .iter()
            .filter_map(Weak::upgrade)
            .any(|claim| {
                is_key(claim.key, typed)
                    && modal.as_ref().is_none_or(|modal| claim.owner >= *modal)
                    && trap.as_ref().is_none_or(|trap| claim.at >= *trap)
            })
            || live(&self.bars)
                .iter()
                .any(|bar| bar.has(typed, window, cx))
    }

    /// Where the surface is that focus cannot leave, if it is in one.
    fn trap_place(&self, window: &Window, cx: &App) -> Option<Place> {
        live(&self.surfaces)
            .iter()
            .filter(|s| s.reach == AccessKeyReach::Trapping && s.root.contains_focused(window, cx))
            .map(|s| s.at.clone())
            .max()
    }

    /// Finds the controls `typed` is for, nearest to focus first, and acts on
    /// the first layer that has any in view, or else on the menu bar, or else
    /// on the first layer that has any to scroll to. Returns whether one had.
    fn search_for(&self, key: &str, typed: char, window: &mut Window, cx: &mut App) -> bool {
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

        let (layers, trapped) = self.layers(typed, window, cx);
        if let Some(layer) = layers.iter().find(|layer| layer.is_in_view()) {
            let matching = self.matching(layer, window, cx);
            return self.go_to(key, typed, &matching, window, cx);
        }
        // A bar behind a modal surface answers nothing itself.
        if !trapped && bars.iter().any(|bar| bar.open(typed, window, cx)) {
            return true;
        }
        layers.iter().any(|layer| {
            let matching = self.matching(layer, window, cx);
            self.go_to(key, typed, &matching, window, cx)
        })
    }

    /// The controls that have the key `typed`, in view or not, in each layer the
    /// keyboard reaches, nearest to focus first; and whether focus is held in a
    /// surface that hides the menu bar.
    fn layers(&self, typed: char, window: &Window, cx: &App) -> (Vec<Layer>, bool) {
        let surfaces = live(&self.surfaces);
        // How many surfaces a handle is inside, itself included.
        let depth = |handle: &FocusHandle| {
            let around = surfaces.iter().filter(|s| s.root.contains(handle, window));
            around.count()
        };
        let modal = top_modal(&surfaces);
        let is_behind = |s: &Rc<Surface>| modal.is_some_and(|modal| s.owner < modal.owner);
        // A popover that the page beside a modal drawer opened is over the
        // drawer, and has its keys while it has focus.
        let mut focused: Vec<_> = surfaces
            .iter()
            .filter(|s| s.root.contains_focused(window, cx))
            .filter(|s| modal.is_none_or(|modal| s.at >= modal.at))
            .collect();
        focused.sort_by_key(|s| Reverse(depth(&s.root)));
        let end = focused.iter().position(|s| s.reach.is_closed());
        focused.truncate(end.map_or(focused.len(), |end| end + 1));
        let trapped = focused.last().map(|s| s.reach) == Some(AccessKeyReach::Trapping);
        let focused_count = focused.len();
        let mut layers: Vec<_> = focused.into_iter().map(Some).collect();
        if end.is_none() {
            // The page, or in its place the topmost modal surface.
            layers.push(modal);
        }
        // Those that answer without focus do so where what they are drawn over
        // does: the page, or the surface around them.
        let mut others: Vec<_> = surfaces
            .iter()
            .filter(|s| s.reach == AccessKeyReach::Anywhere && !is_behind(s))
            .filter(|s| !s.root.contains_focused(window, cx))
            .collect();
        others.sort_by_key(|s| (s.owner.path.len(), Reverse(s.owner.clone())));
        for other in others {
            let around = other
                .owner
                .path
                .split_last()
                .map_or(&[][..], |(_, all)| all);
            let is_reached = layers.iter().any(|layer| {
                let path = layer.map_or(&[][..], |surface| &surface.owner.path);
                path == around
            });
            if is_reached {
                layers.push(Some(other));
            }
        }

        let trap = gpui_kit::base::active_focus_trap(window, cx);
        let mut targets = live(&self.targets);
        targets.retain(|target| {
            is_key(target.key, typed)
                && trap
                    .as_ref()
                    .is_none_or(|root| root.contains(&target.focus, window))
        });
        // A label is nothing without its control, which answers for both where
        // it has the letter too.
        let is_own = |focus: &FocusHandle| {
            targets.iter().any(|t| {
                !t.is_label && (t.focus == *focus || t.is_box && t.focus.contains(focus, window))
            })
        };
        let targets: Vec<_> = targets
            .iter()
            .filter(|t| !t.is_label || t.focus.is_rendered(window) && !is_own(&t.focus))
            .cloned()
            .map(|target| (Self::home_surface(&surfaces, &target.focus, window), target))
            .collect();
        let layers = layers.into_iter().enumerate().map(|(index, surface)| {
            let at = surface.map(Rc::as_ptr);
            let inside = targets
                .iter()
                .filter(|(home, _)| home.map(Rc::as_ptr) == at);
            Layer {
                surface: surface.cloned(),
                has_focus: index < focused_count,
                targets: inside.map(|(_, target)| target.clone()).collect(),
            }
        });
        (layers.collect(), trapped)
    }

    /// The innermost surface containing `handle`, or `None` for the page.
    fn home_surface<'a>(
        surfaces: &'a [Rc<Surface>],
        handle: &FocusHandle,
        window: &Window,
    ) -> Option<&'a Rc<Surface>> {
        surfaces
            .iter()
            .filter(|s| s.root.contains(handle, window))
            .max_by_key(|s| {
                surfaces
                    .iter()
                    .filter(|outer| outer.root.contains(&s.root, window))
                    .count()
            })
    }

    /// The controls of `layer` that can be got to, in `tab_index` then drawing
    /// order, starting after the control with focus (when focus is in this
    /// surface), and wrapping round. With a single control nothing changes.
    fn matching(&self, layer: &Layer, window: &mut Window, cx: &mut App) -> Vec<Rc<Target>> {
        let mut matching: Vec<_> = layer
            .targets
            .iter()
            .filter(|target| target.in_view || !target.way(window, cx).is_empty())
            .cloned()
            .collect();
        if matching.len() <= 1 {
            return matching;
        }
        // `FocusHandle::clone` reads the live `tab_index` from `FocusMap`;
        // stable sort preserves drawing order on equal indices.
        matching.sort_by_key(|target| target.focus.clone().tab_index);

        let focused = window.focused(cx);
        if let Some(at) = focused
            .as_ref()
            .and_then(|f| matching.iter().position(|t| t.focus.contains(f, window)))
        {
            let next = (at + 1) % matching.len();
            matching.rotate_left(next);
            return matching;
        }
        let surfaces = live(&self.surfaces);
        if let Some(focused) = focused.filter(|f| f.is_rendered(window))
            && !matching.iter().any(|t| focused.contains(&t.focus, window))
            && Self::home_surface(&surfaces, &focused, window).map(Rc::as_ptr)
                == layer.surface.as_ref().map(Rc::as_ptr)
        {
            let focus_idx = focused.tab_index;
            let all = live(&self.targets);
            let focus_pos = all
                .iter()
                .position(|t| !t.is_label && t.focus.contains(&focused, window));
            let target_pos = |target: &Rc<Target>| {
                all.iter()
                    .position(|t| !t.is_label && !t.is_box && t.focus == target.focus)
                    .or_else(|| all.iter().position(|t| Rc::ptr_eq(t, target)))
            };
            let start = match focus_pos {
                Some(f_pos) => matching.iter().position(|t| {
                    let idx = t.focus.clone().tab_index;
                    idx > focus_idx
                        || (idx == focus_idx && target_pos(t).is_some_and(|p| p > f_pos))
                }),
                None => matching
                    .iter()
                    .position(|t| t.focus.clone().tab_index > focus_idx),
            }
            .unwrap_or(0);
            matching.rotate_left(start);
        }
        // Keep the existing rule for controls out of view: prefer the first
        // in-view control from here in order.
        let first = matching.iter().position(|t| t.in_view).unwrap_or(0);
        matching.rotate_left(first);
        matching
    }

    /// Activates the one control that is `matching`, or focuses the first of
    /// several. Returns whether there is one.
    fn go_to(
        &self,
        key: &str,
        typed: char,
        matching: &[Rc<Target>],
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        let Some(target) = matching.first() else {
            return false;
        };
        let press = matching.len() == 1;
        if !target.in_view {
            self.scroll_to(typed, matching, press, window, cx);
            return true;
        }
        if target.takes_focus || !press {
            self.reach.reached(&target.focus, key);
        }
        target.act(press, window, cx);
        true
    }

    /// Scrolls to the first of `matching`, which has a way to it, and leaves
    /// the rest to [`finish_all`](Self::finish_all).
    fn scroll_to(
        &self,
        key: char,
        matching: &[Rc<Target>],
        press: bool,
        window: &mut Window,
        cx: &mut App,
    ) {
        let way = matching[0].way(window, cx);
        let before = way
            .iter()
            .map(|(scroll, _)| (scroll.clone(), scroll.offset()))
            .collect();
        for (scroll, to) in way {
            scroll.set_offset(to);
        }
        self.reach.forget();
        self.pending.replace(Some(Pending {
            key,
            matching: matching.iter().map(|t| t.focus.clone()).collect(),
            press,
            before,
            focused: window.focused(cx),
            drawn: false,
        }));
        window.refresh();
        window.defer(cx, |window, cx| {
            if let Some(keys) = of(window, cx) {
                keys.finish_all(window, cx);
            }
        });
    }

    /// Draws the frames the waiting key needs, and does what is left of it.
    ///
    /// This runs once the key's own event is over and before the next one. In
    /// that one, a control that stops the event would stop the wrong key.
    fn finish_all(&self, window: &mut Window, cx: &mut App) {
        while self.pending.borrow().is_some() {
            window.draw(cx).clear(cx);
            if !self.finish(window, cx) {
                return;
            }
        }
    }

    /// Drops a waiting scroll and puts back any region it moved. Returns
    /// whether a region moved back.
    fn abort(&self) -> bool {
        self.pending
            .take()
            .is_some_and(|mut pending| restore(&mut pending.before))
    }

    /// Acts on the control a key scrolled to, now that the frame is drawn, if
    /// the control is in view in it. If it is not, puts the regions back and
    /// goes on to the next one in the frame after. Returns whether a key waited
    /// for this.
    fn finish(&self, window: &mut Window, cx: &mut App) -> bool {
        let pending = self.pending.borrow_mut().take_if(|pending| pending.drawn);
        let Some(mut pending) = pending else {
            return false;
        };
        if window.focused(cx) != pending.focused {
            if restore(&mut pending.before) {
                window.refresh();
            }
            return true;
        }
        // Drawn again, and a dialog may have opened over them.
        let (layers, _) = self.layers(pending.key, window, cx);
        let find = |focus: &FocusHandle| {
            let mut targets = layers.iter().flat_map(|layer| &layer.targets);
            targets.find(|target| target.focus == *focus).cloned()
        };
        if pending.before.is_empty() {
            // Back from one that did not show.
            let matching: Vec<_> = pending
                .matching
                .iter()
                .filter_map(find)
                .filter(|target| target.in_view || !target.way(window, cx).is_empty())
                .collect();
            match matching.first() {
                Some(target) if target.in_view => {
                    target.act(false, window, cx);
                }
                Some(_) => self.scroll_to(pending.key, &matching, false, window, cx),
                None => {}
            }
            return true;
        }
        let target = find(&pending.matching[0]);
        if let Some(target) = target.as_ref().filter(|target| target.in_view)
            && target.act(pending.press, window, cx)
        {
            // Only the label is known to be in view. The release of the key
            // shows the part of the region that the control is in.
            if target.is_label
                && let Some(pressed) = self.pressed.borrow().as_ref()
            {
                self.reach.reached(&target.focus, &pressed.key);
            }
            return true;
        }
        if restore(&mut pending.before) {
            window.refresh();
        }
        pending.matching.remove(0);
        if target.is_some() && !pending.matching.is_empty() {
            pending.drawn = false;
            self.pending.replace(Some(pending));
        }
        true
    }
}

/// Whether any available binding (single- or multi-stroke) matches `event`.
fn has_available_binding(event: &KeystrokeEvent, window: &Window, cx: &App) -> bool {
    let input = std::slice::from_ref(&event.keystroke);
    let keymap = cx.key_bindings();
    let (bindings, _) = keymap
        .borrow()
        .bindings_for_input(input, &event.context_stack);
    let is_available = |binding: &KeyBinding| window.is_action_available(binding.action(), cx);
    bindings.iter().any(is_available)
        || window
            .possible_bindings_for_input(input)
            .iter()
            .any(is_available)
}

/// Whether the keystroke of `event` is bound, alone or as the start of a
/// longer binding, to something that has focus inside `root` and that the
/// window outside of `root` does not have.
fn is_bound_inside(event: &KeystrokeEvent, root: &FocusHandle, window: &Window, cx: &App) -> bool {
    let input = std::slice::from_ref(&event.keystroke);
    let keymap = cx.key_bindings();
    let (bindings, _) = keymap
        .borrow()
        .bindings_for_input(input, &event.context_stack);
    let is_available = |binding: &KeyBinding| window.is_action_available(binding.action(), cx);
    let is_inside = |binding: &KeyBinding| {
        if !window.is_action_available_in(binding.action(), root, cx) {
            return true;
        }
        // The window may handle the same action for another binding of it.
        let applies = |focus: &FocusHandle| {
            window
                .bindings_for_action_in(binding.action(), focus)
                .iter()
                .any(|other| {
                    other.keystrokes() == binding.keystrokes()
                        && other.predicate() == binding.predicate()
                })
        };
        // One that does not even apply where focus is has another in its way
        // there, whose action nothing takes.
        binding.predicate().is_some()
            && !applies(root)
            && window.focused(cx).is_some_and(|focus| applies(&focus))
    };
    let first = bindings.iter().find(|binding| is_available(binding));
    first.is_some_and(is_inside)
        || window
            .possible_bindings_for_input(input)
            .iter()
            .any(|binding| is_available(binding) && is_inside(binding))
}

#[cfg(feature = "menu")]
use crate::menu::is_focus_in_popup;

#[cfg(not(feature = "menu"))]
fn is_focus_in_popup(_: &Window, _: &App) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn position(label: &str, key: impl Into<AccessKey>) -> Option<Range<usize>> {
        super::position(label, key.into())
    }

    fn shown(label: &str, key: char) -> Option<&str> {
        position(label, key).map(|range| &label[range])
    }

    #[test]
    fn a_place_is_used_only_where_the_key_is() {
        let at = |label, key, at| position(label, AccessKey::new(key).at(at));
        assert_eq!(at("Match case", 'c', 6), Some(6..7));
        assert_eq!(at("Match Case", 'c', 6), Some(6..7));
        // Before a key in brackets and a capital's own search.
        assert_eq!(at("Fit (F)", 'f', 0), Some(0..1));
        assert_eq!(at("all All", 'A', 0), Some(0..1));
        assert_eq!(at("größer öffnen", 'ö', 9), Some(9..11));
        assert_eq!(at("ＦとＦ", 'f', 6), Some(6..9));
        // Past the end, at it, inside a character and on another letter: as
        // without a place.
        let label = "größer öffnen";
        for wrong in [usize::MAX, 100, label.len(), 3, 10, 0] {
            assert_eq!(at(label, 'ö', wrong), Some(2..4), "{wrong}");
        }
        assert_eq!(at("", 'c', 0), None);
        assert_eq!(at("Zoom", 'x', 0), None);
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
    fn a_letter_is_its_other_case_in_turkish_too() {
        for (upper, lower) in [('İ', 'i'), ('I', 'ı'), ('I', 'i'), ('Н', 'н'), ('Ö', 'ö')] {
            assert!(is_key(upper, lower) && is_key(lower, upper), "{upper}");
        }
        assert!(!is_key('ı', 'i') && !is_key('İ', 'ı') && !is_key('İ', 'I'));
        assert_eq!(shown("Yeni İptal", 'İ'), Some("İ"));
        assert_eq!(shown("Yeni", 'İ'), Some("i"));
        assert_eq!(shown("Kapı", 'I'), Some("ı"));
        assert_eq!(shown("Kapı", 'i'), None);
    }

    #[test]
    fn a_keystroke_stands_for_what_it_types_and_then_for_its_key() {
        let of = |key: &str, char: Option<&str>| {
            let keystroke = Keystroke {
                key: key.into(),
                key_char: char.map(Into::into),
                ..Keystroke::default()
            };
            letters(&keystroke).each().collect::<String>()
        };
        // Russian, on every platform.
        assert_eq!(of("y", Some("н")), "нy");
        assert_eq!(of("f", Some("а")), "аf");
        // German, on Linux and on Windows.
        assert_eq!(of(";", Some("ö")), "ö");
        assert_eq!(of("ö", Some("ö")), "ö");
        // Turkish, on Linux and with a key Windows names itself.
        assert_eq!(of("i", Some("i")), "i");
        assert_eq!(of("i", Some("ı")), "ıi");
        // Greek Q on Windows, and a digit.
        assert_eq!(of("q", Some(";")), ";q");
        assert_eq!(of("1", Some("1")), "1");
        // Shift is in what is typed. A layout may move Latin letters.
        assert_eq!(of("s", Some("S")), "S");
        assert_eq!(of("q", Some("a")), "a");
        // Nothing single, a control character or a space typed.
        for char in [None, Some(""), Some("ab"), Some("\u{13}"), Some(" ")] {
            assert_eq!(of("s", char), "s", "{char:?}");
        }
        assert_eq!(of("space", Some(" ")), "");
        assert_eq!(of("f4", None), "");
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

    #[test]
    fn duplicate_activation_does_not_reset_window() {
        let keys = AccessKeys::default();
        let t0 = Instant::now();
        keys.note_activated(t0);
        assert!(keys.is_recently_active(t0 + Duration::from_millis(100)));
        keys.released_since_active.borrow_mut().push("n".into());

        // A second activation notification while already active must neither
        // clear released keys nor restart the 0.7 s window.
        keys.note_activated(t0 + Duration::from_millis(200));
        assert!(!keys.is_from_elsewhere("n", t0 + Duration::from_millis(250)));

        let later = t0 + Duration::from_millis(800);
        keys.note_activated(later);
        assert!(!keys.is_recently_active(later));

        // After a real deactivation, activating again starts a fresh window.
        keys.active.set(false);
        keys.note_activated(later + Duration::from_millis(100));
        assert!(keys.is_from_elsewhere("n", later + Duration::from_millis(150)));
    }
}
