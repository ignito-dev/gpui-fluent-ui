//! Keycap: a keyboard shortcut drawn as key caps, and the same shortcut as text.
//!
//! A shortcut is one GPUI [`Keystroke`] (`ctrl-shift-k`) or a chord of
//! several pressed one after another (`ctrl-k ctrl-c`). [`Keycap`] draws each key
//! of it as a cap, in the names of the platform it is shown for: `Ctrl`,
//! `Shift`, `K` on Windows and Linux, `⌃`, `⇧`, `K` on macOS.
//! [`shortcut_label`] spells the same shortcut as one line of text, for a menu
//! item's shortcut or a tooltip ("New tab (Ctrl+T)"), and [`action_shortcut`]
//! finds the shortcut bound to an action.
//!
//! The names are this module's, not `Keystroke::display`'s: GPUI spells a
//! keystroke there as it parses one (`ctrl-shift-K`, `^⇧K`), and puts macOS's
//! Command before Shift, where Apple's order is ⌃⌥⇧⌘.

use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::{StyledExt as _, TestSupportExt as _};
use gpui_kit::{
    Action, App, ElementId, FocusHandle, InteractiveElement as _, IntoElement, KeyBinding,
    Keystroke, Modifiers, OperatingSystem, ParentElement as _, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div,
    prelude::FluentBuilder as _,
};

use std::panic::Location;

use crate::paint::border_on;
use crate::{Text, TextRole};

/// The element ids of a shortcut's parts, below the shortcut's own id.
///
/// With `test-support` each part is observed under its id, so a UI test can
/// find the box the part was laid out at. Both are numbered from 0, in the
/// order they are drawn: `(part::KEYSTROKE, 1)` is the second keystroke of a
/// chord, and `(part::KEY, 0)` the first cap inside a keystroke.
pub mod part {
    /// One keystroke's caps, side by side.
    pub const KEYSTROKE: &str = "keystroke";
    /// One key cap.
    pub const KEY: &str = "key";
}

/// A keyboard shortcut drawn as key caps: Ctrl+Shift+K as three caps, in the
/// names of the platform it is shown on.
///
/// It shows the shortcut and nothing else: it binds no key and takes no
/// input. By default it is a label in the accessibility tree whose value is
/// the shortcut in words; inside a control that already announces its
/// shortcut, make it [`presentational`](Self::presentational).
#[derive(IntoElement)]
#[must_use]
pub struct Keycap {
    /// The id given with `with_id`, or else where the caps were made, as a
    /// `Text` is identified: the label node needs an id.
    id: ElementId,
    keystrokes: Vec<Keystroke>,
    os: Option<OperatingSystem>,
    disabled: bool,
    presentational: bool,
    accessibility_label: Option<SharedString>,
    style: StyleRefinement,
}

impl Keycap {
    /// The caps of one keystroke: `Keystroke::parse("ctrl-shift-k")`.
    #[track_caller]
    pub fn new(keystroke: Keystroke) -> Self {
        Self::chord([keystroke])
    }

    /// The caps of a chord, its keystrokes pressed one after another and
    /// drawn apart: `ctrl-k`, then `ctrl-c`.
    #[track_caller]
    pub fn chord(keystrokes: impl IntoIterator<Item = Keystroke>) -> Self {
        Self {
            id: ElementId::CodeLocation(*Location::caller()),
            keystrokes: keystrokes.into_iter().collect(),
            os: None,
            disabled: false,
            presentational: false,
            accessibility_label: None,
            style: StyleRefinement::default(),
        }
    }

    /// The caps of the shortcut bound to `action`, or `None` if nothing binds
    /// it: see [`action_keystrokes`].
    #[track_caller]
    pub fn for_action(
        action: &dyn Action,
        focus: Option<&FocusHandle>,
        window: &Window,
    ) -> Option<Self> {
        let keystrokes = action_keystrokes(action, focus, window)?;
        Some(Self::chord(keystrokes))
    }

    /// Gives the shortcut an element id, under which its parts are observed.
    pub fn with_id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = id.into();
        self
    }

    /// Names the keys as `os` does, instead of as the platform the
    /// application runs on: to show a macOS shortcut on Windows, in a
    /// document about both.
    pub fn with_os(mut self, os: OperatingSystem) -> Self {
        self.os = Some(os);
        self
    }

    /// Draws the caps in the disabled colours, for a shortcut of a control
    /// that cannot be used now.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Leaves the shortcut out of the accessibility tree, for caps inside a
    /// control that announces its shortcut itself, as a menu item does.
    pub fn presentational(mut self, presentational: bool) -> Self {
        self.presentational = presentational;
        self
    }

    /// What a screen reader reads instead of the shortcut in words.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// The keystrokes shown, in the order they are pressed.
    pub fn keystrokes(&self) -> &[Keystroke] {
        &self.keystrokes
    }

    /// The platform whose names are used, if one was chosen with
    /// [`with_os`](Self::with_os); otherwise the running platform's.
    pub fn os(&self) -> Option<OperatingSystem> {
        self.os
    }

    /// Whether the caps are drawn disabled.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// Whether the shortcut is left out of the accessibility tree.
    pub fn is_presentational(&self) -> bool {
        self.presentational
    }
}

impl Styled for Keycap {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Keycap {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let os = self.os.unwrap_or_else(|| cx.platform_info().os);
        let theme = cx.fluent();
        let colors = &theme.colors;
        let (background, stroke, foreground) = match self.disabled {
            false => (
                colors.neutral_background_3,
                colors.neutral_stroke_1,
                colors.neutral_foreground_1,
            ),
            true => (
                colors.neutral_background_disabled,
                colors.neutral_stroke_disabled,
                colors.neutral_foreground_disabled,
            ),
        };
        let thin = theme.stroke.thin;
        // The cap is caption1's line box with spacingVerticalXXS above and
        // below it, 20px, and spacingHorizontalSNudge (6px) on either side of
        // the name so multi-character labels clear the 4px corner radius. Its
        // stroke is drawn inside those, as a border, so the padding gives up
        // the stroke's width.
        let line = TextRole::Caption1.token(theme).line_height;
        let edge = line + theme.spacing.vertical.xxs * 2.;
        let padding_y = theme.spacing.vertical.xxs - thin;
        let padding_x = theme.spacing.horizontal.s_nudge - thin;
        let radius = theme.radius.medium;
        let key_gap = theme.spacing.horizontal.xs;
        let chord_gap = theme.spacing.horizontal.m;

        let spoken = self
            .accessibility_label
            .clone()
            .unwrap_or_else(|| spoken_label(&self.keystrokes, os));
        let keystrokes = self
            .keystrokes
            .iter()
            .enumerate()
            .map(|(index, keystroke)| {
                let keys = key_names(keystroke, os)
                    .into_iter()
                    .enumerate()
                    .map(|(index, name)| {
                        div()
                            .id((part::KEY, index))
                            .test_support()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .h(edge)
                            // A one-character name sits in a square.
                            .min_w(edge)
                            .px(padding_x)
                            .py(padding_y)
                            .rounded(radius)
                            .border(thin)
                            .border_color(border_on(background, stroke))
                            .bg(background)
                            .child(
                                Text::new(name)
                                    .presentational(true)
                                    .with_role(TextRole::Caption1)
                                    .with_color(foreground)
                                    .font_family(theme.font_family.clone())
                                    .font_features(theme.font_features.clone()),
                            )
                    });
                div()
                    .id((part::KEYSTROKE, index))
                    .test_support()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(key_gap)
                    .children(keys)
            });

        div()
            .id(self.id)
            .test_support()
            .when(!self.presentational, |this| {
                this.role(Role::Label).aria_value(spoken)
            })
            .flex()
            .flex_none()
            .items_center()
            .gap(chord_gap)
            .children(keystrokes)
            // Last, so the caller's styles win.
            .refine_style(&self.style)
    }
}

/// The keystrokes of the shortcut bound to `action`, or `None` if nothing
/// binds it.
///
/// With `focus`, the binding that applies where that handle is focused;
/// without, the one that applies where focus is now. Where several bind the
/// action, the one of highest precedence wins, as it does when the keys are
/// pressed. GPUI finds the binding in the frame drawn last, so this finds
/// nothing for a handle drawn for the first time in the frame being drawn.
pub fn action_keystrokes(
    action: &dyn Action,
    focus: Option<&FocusHandle>,
    window: &Window,
) -> Option<Vec<Keystroke>> {
    let binding = match focus {
        Some(focus) => window.highest_precedence_binding_for_action_in(action, focus),
        None => window.highest_precedence_binding_for_action(action),
    }?;
    Some(binding_keystrokes(&binding))
}

/// The keystrokes of a binding, as it was bound. On Windows each is the key
/// the keyboard reports for it (`alt-+` for `alt-shift-=`), which is what
/// GPUI shows for it there.
fn binding_keystrokes(binding: &KeyBinding) -> Vec<Keystroke> {
    binding
        .keystrokes()
        .iter()
        .map(|keystroke| Keystroke {
            modifiers: *keystroke.modifiers(),
            key: keystroke.key().into(),
            key_char: None,
        })
        .collect()
}

/// The shortcut bound to `action` as text, in the running platform's names,
/// or `None` if nothing binds it: `Ctrl+S`, or `⌘S` on macOS. A chord's
/// keystrokes are separated by a space. See [`action_keystrokes`].
pub fn action_shortcut(
    action: &dyn Action,
    focus: Option<&FocusHandle>,
    window: &Window,
    cx: &App,
) -> Option<SharedString> {
    let keystrokes = action_keystrokes(action, focus, window)?;
    Some(chord_label(&keystrokes, cx.platform_info().os))
}

/// A keystroke as one line of text in `os`'s names, as a menu or a tooltip
/// shows it: `Ctrl+Shift+K` on Windows and Linux, `⌃⇧K` on macOS. Pass
/// `cx.platform_info().os` for the running platform.
pub fn shortcut_label(keystroke: &Keystroke, os: OperatingSystem) -> SharedString {
    let names = key_names(keystroke, os);
    match os {
        // Apple writes a shortcut's symbols with nothing between them, and a
        // named key after them as it is: `⌥⇧F5`, `⌘Space`.
        OperatingSystem::Mac | OperatingSystem::Ios => names.concat(),
        // `Ctrl++` reads as a typo, so the plus key is spelled out in text:
        // `Ctrl+Plus`. Its cap still shows `+`.
        _ => names
            .iter()
            .map(|name| {
                if name.as_ref() == "+" {
                    "Plus"
                } else {
                    name.as_ref()
                }
            })
            .collect::<Vec<_>>()
            .join("+"),
    }
    .into()
}

/// A chord as one line of text: each keystroke as [`shortcut_label`] spells
/// it, separated by a space (`Ctrl+K Ctrl+C`).
pub fn chord_label(keystrokes: &[Keystroke], os: OperatingSystem) -> SharedString {
    keystrokes
        .iter()
        .map(|keystroke| shortcut_label(keystroke, os))
        .collect::<Vec<_>>()
        .join(" ")
        .into()
}

/// The name on each cap of a keystroke in `os`'s names, modifiers first in
/// the platform's order: `["Ctrl", "Shift", "K"]`, or `["⌃", "⇧", "K"]` on
/// macOS.
///
/// Windows and Linux put the platform key first (`Win`, `Super`), then Ctrl,
/// Alt and Shift; macOS follows Apple's ⌃⌥⇧⌘. A modifier pressed alone, as
/// GPUI reports a tap of Alt, is its own name.
pub fn key_names(keystroke: &Keystroke, os: OperatingSystem) -> Vec<SharedString> {
    let mut names: Vec<SharedString> = modifier_names(&keystroke.modifiers, os)
        .into_iter()
        .map(SharedString::new_static)
        .collect();
    let key = key_name(&keystroke.key, os);
    // A modifier is reported with itself held: `alt` with `alt` set, or
    // `shift` with `control` and `shift` set when Shift goes down under Ctrl.
    // Its name is already among the modifiers, so it is not named twice.
    if !key.is_empty() && !(keystroke.is_modifier_key() && names.contains(&key)) {
        names.push(key);
    }
    names
}

/// The shortcut in words, for a screen reader: macOS's symbols spelled out
/// (`Control+Shift+K`), and the other platforms' names as they are shown.
pub(crate) fn spoken_label(keystrokes: &[Keystroke], os: OperatingSystem) -> SharedString {
    if !is_mac(os) {
        return chord_label(keystrokes, os);
    }
    keystrokes
        .iter()
        .map(|keystroke| {
            let mut words: Vec<&str> = Vec::new();
            let modifiers = keystroke.modifiers;
            for (held, word) in [
                (modifiers.function, "Fn"),
                (modifiers.control, "Control"),
                (modifiers.alt, "Option"),
                (modifiers.shift, "Shift"),
                (modifiers.platform, "Command"),
            ] {
                if held {
                    words.push(word);
                }
            }
            let key = mac_spoken_key(&keystroke.key);
            let named = keystroke.is_modifier_key() && words.contains(&key.as_ref());
            if !key.is_empty() && !named {
                words.push(key.as_ref());
            }
            words.join("+")
        })
        .collect::<Vec<_>>()
        .join(" ")
        .into()
}

/// What a screen reader is given for a key on macOS: the word for a key
/// shown as a symbol, and the shown name for the rest.
fn mac_spoken_key(key: &str) -> SharedString {
    match key {
        "enter" => "Return".into(),
        "escape" => "Escape".into(),
        // The key above Return is Delete on a Mac keyboard.
        "backspace" => "Delete".into(),
        "delete" => "Forward Delete".into(),
        "tab" => "Tab".into(),
        "up" => "Up Arrow".into(),
        "down" => "Down Arrow".into(),
        "left" => "Left Arrow".into(),
        "right" => "Right Arrow".into(),
        "pageup" => "Page Up".into(),
        "pagedown" => "Page Down".into(),
        "home" => "Home".into(),
        "end" => "End".into(),
        "control" => "Control".into(),
        "alt" => "Option".into(),
        "shift" => "Shift".into(),
        "platform" => "Command".into(),
        "function" => "Fn".into(),
        key => key_name(key, OperatingSystem::Mac),
    }
}

fn is_mac(os: OperatingSystem) -> bool {
    matches!(os, OperatingSystem::Mac | OperatingSystem::Ios)
}

/// The modifiers held, in the platform's order and names.
fn modifier_names(modifiers: &Modifiers, os: OperatingSystem) -> Vec<&'static str> {
    let mut names = Vec::new();
    if is_mac(os) {
        for (held, name) in [
            (modifiers.function, "fn"),
            (modifiers.control, "⌃"),
            (modifiers.alt, "⌥"),
            (modifiers.shift, "⇧"),
            (modifiers.platform, "⌘"),
        ] {
            if held {
                names.push(name);
            }
        }
    } else {
        for (held, name) in [
            (modifiers.function, "Fn"),
            (modifiers.platform, platform_key(os)),
            (modifiers.control, "Ctrl"),
            (modifiers.alt, "Alt"),
            (modifiers.shift, "Shift"),
        ] {
            if held {
                names.push(name);
            }
        }
    }
    names
}

/// The name of the platform modifier key on a platform other than macOS.
fn platform_key(os: OperatingSystem) -> &'static str {
    match os {
        OperatingSystem::Windows => "Win",
        _ => "Super",
    }
}

/// The name of one key, as GPUI names it (`pagedown`, `f5`, `k`), in `os`'s
/// names.
fn key_name(key: &str, os: OperatingSystem) -> SharedString {
    let mac = is_mac(os);
    let name: &'static str = match key {
        "enter" if mac => "↩",
        "enter" => "Enter",
        "escape" if mac => "⎋",
        "escape" => "Esc",
        "backspace" if mac => "⌫",
        "backspace" => "Backspace",
        "delete" if mac => "⌦",
        "delete" => "Delete",
        "tab" if mac => "⇥",
        "tab" => "Tab",
        "space" => "Space",
        "up" if mac => "↑",
        "up" => "Up",
        "down" if mac => "↓",
        "down" => "Down",
        "left" if mac => "←",
        "left" => "Left",
        "right" if mac => "→",
        "right" => "Right",
        "pageup" if mac => "⇞",
        "pageup" => "Page Up",
        "pagedown" if mac => "⇟",
        "pagedown" => "Page Down",
        "home" if mac => "↖",
        "home" => "Home",
        "end" if mac => "↘",
        "end" => "End",
        "insert" => "Insert",
        "menu" => "Menu",
        "control" if mac => "⌃",
        "control" => "Ctrl",
        "alt" if mac => "⌥",
        "alt" => "Alt",
        "shift" if mac => "⇧",
        "shift" => "Shift",
        "platform" if mac => "⌘",
        "platform" => platform_key(os),
        "function" if mac => "fn",
        "function" => "Fn",
        // A letter in capitals, as it is printed on the key; a function key
        // as `F5`; any other key as GPUI names it, its first letter raised
        // when its uppercase is a single character.
        key => {
            let mut chars = key.chars();
            return match chars.next() {
                None => SharedString::default(),
                Some(first) => {
                    let mut name = String::with_capacity(key.len());
                    name.push(crate::uppercase_key_char(first));
                    name.push_str(chars.as_str());
                    name.into()
                }
            };
        }
    };
    SharedString::new_static(name)
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Keystroke, OperatingSystem};

    use super::{chord_label, key_names, shortcut_label, spoken_label};

    fn parse(source: &'static str) -> Keystroke {
        Keystroke::parse(source).expect("a keystroke")
    }

    fn label(source: &'static str, os: OperatingSystem) -> String {
        shortcut_label(&parse(source), os).to_string()
    }

    #[test]
    fn windows_names_each_key_and_joins_them_with_plus() {
        let os = OperatingSystem::Windows;
        assert_eq!(label("k", os), "K");
        assert_eq!(label("ctrl-shift-k", os), "Ctrl+Shift+K");
        assert_eq!(label("ctrl-alt-shift-win-k", os), "Win+Ctrl+Alt+Shift+K");
        assert_eq!(label("shift-f5", os), "Shift+F5");
        assert_eq!(label("alt-left", os), "Alt+Left");
        assert_eq!(label("ctrl-enter", os), "Ctrl+Enter");
        assert_eq!(label("escape", os), "Esc");
        assert_eq!(label("ctrl-backspace", os), "Ctrl+Backspace");
        assert_eq!(label("shift-delete", os), "Shift+Delete");
        assert_eq!(label("ctrl-pagedown", os), "Ctrl+Page Down");
        assert_eq!(label("ctrl-space", os), "Ctrl+Space");
        assert_eq!(label("ctrl-tab", os), "Ctrl+Tab");
        assert_eq!(label("ctrl-home", os), "Ctrl+Home");
        assert_eq!(label("ctrl--", os), "Ctrl+-");
        assert_eq!(label("ctrl-/", os), "Ctrl+/");
        assert_eq!(label("ctrl-+", os), "Ctrl+Plus");
        assert_eq!(label("+", os), "Plus");
    }

    #[test]
    fn a_modifier_pressed_under_another_is_named_once() {
        // Shift going down while Ctrl is held: the key `shift`, with Ctrl
        // and Shift both set.
        let mut keystroke = parse("ctrl-shift-a");
        keystroke.key = "shift".into();
        assert!(keystroke.is_modifier_key());
        let names = |os| -> Vec<String> {
            key_names(&keystroke, os)
                .iter()
                .map(ToString::to_string)
                .collect()
        };
        assert_eq!(names(OperatingSystem::Windows), ["Ctrl", "Shift"]);
        assert_eq!(names(OperatingSystem::Mac), ["⌃", "⇧"]);
        assert_eq!(
            spoken_label(std::slice::from_ref(&keystroke), OperatingSystem::Mac).to_string(),
            "Control+Shift"
        );
    }

    #[test]
    fn linux_calls_the_platform_key_super() {
        assert_eq!(
            label("super-shift-s", OperatingSystem::Linux),
            "Super+Shift+S"
        );
        assert_eq!(
            label("ctrl-shift-k", OperatingSystem::Linux),
            "Ctrl+Shift+K"
        );
    }

    #[test]
    fn macos_writes_apples_symbols_in_apples_order_with_nothing_between() {
        let os = OperatingSystem::Mac;
        assert_eq!(label("cmd-k", os), "⌘K");
        assert_eq!(label("cmd-shift-k", os), "⇧⌘K");
        assert_eq!(label("ctrl-alt-shift-cmd-k", os), "⌃⌥⇧⌘K");
        assert_eq!(label("alt-shift-f5", os), "⌥⇧F5");
        assert_eq!(label("cmd-enter", os), "⌘↩");
        assert_eq!(label("escape", os), "⎋");
        assert_eq!(label("alt-backspace", os), "⌥⌫");
        assert_eq!(label("delete", os), "⌦");
        assert_eq!(label("cmd-up", os), "⌘↑");
        assert_eq!(label("pagedown", os), "⇟");
        assert_eq!(label("cmd-space", os), "⌘Space");
        assert_eq!(label("ctrl-tab", os), "⌃⇥");
    }

    #[test]
    fn each_name_is_a_cap_of_its_own() {
        let names = |source, os| -> Vec<String> {
            key_names(&parse(source), os)
                .iter()
                .map(ToString::to_string)
                .collect()
        };
        assert_eq!(
            names("ctrl-shift-k", OperatingSystem::Windows),
            ["Ctrl", "Shift", "K"]
        );
        assert_eq!(names("cmd-shift-k", OperatingSystem::Mac), ["⇧", "⌘", "K"]);
        assert_eq!(
            names("ctrl-pagedown", OperatingSystem::Linux),
            ["Ctrl", "Page Down"]
        );
    }

    #[test]
    fn a_modifier_pressed_alone_is_one_key() {
        // What GPUI reports for a tap of Alt: the key `alt`, with Alt held.
        let tap = Keystroke {
            modifiers: gpui_kit::Modifiers::alt(),
            key: "alt".into(),
            key_char: None,
        };
        assert_eq!(key_names(&tap, OperatingSystem::Windows), ["Alt"]);
        assert_eq!(key_names(&tap, OperatingSystem::Mac), ["⌥"]);
        assert_eq!(spoken_label(&[tap], OperatingSystem::Mac), "Option");
    }

    #[test]
    fn a_chord_is_its_keystrokes_apart() {
        let chord = [parse("ctrl-k"), parse("ctrl-c")];
        assert_eq!(
            chord_label(&chord, OperatingSystem::Windows),
            "Ctrl+K Ctrl+C"
        );
        assert_eq!(chord_label(&chord, OperatingSystem::Mac), "⌃K ⌃C");
    }

    #[test]
    fn a_screen_reader_hears_macos_symbols_as_words() {
        assert_eq!(
            spoken_label(&[parse("ctrl-alt-shift-cmd-k")], OperatingSystem::Mac),
            "Control+Option+Shift+Command+K"
        );
        assert_eq!(
            spoken_label(&[parse("cmd-backspace")], OperatingSystem::Mac),
            "Command+Delete"
        );
        assert_eq!(
            spoken_label(&[parse("ctrl-shift-k")], OperatingSystem::Windows),
            "Ctrl+Shift+K"
        );
    }

    #[test]
    fn keys_whose_uppercase_expands_stay_as_typed_while_single_char_letters_raise() {
        // Multi-character uppercase (`ß` -> `SS`, `ΰ` -> 3 chars) stays as typed.
        assert_eq!(label("alt-cmd-ß", OperatingSystem::Mac), "⌥⌘ß");
        assert_eq!(label("ctrl-ß", OperatingSystem::Windows), "Ctrl+ß");
        assert_eq!(label("ctrl-ß", OperatingSystem::Linux), "Ctrl+ß");
        assert_eq!(
            key_names(&parse("alt-cmd-ß"), OperatingSystem::Mac),
            ["⌥", "⌘", "ß"]
        );
        assert_eq!(
            spoken_label(&[parse("alt-cmd-ß")], OperatingSystem::Mac),
            "Option+Command+ß"
        );
        assert_eq!(
            spoken_label(&[parse("ctrl-ß")], OperatingSystem::Windows),
            "Ctrl+ß"
        );
        assert_eq!(label("ctrl-ΰ", OperatingSystem::Windows), "Ctrl+ΰ");

        // Plain Latin and single-character non-Latin letters still uppercase.
        assert_eq!(label("ctrl-a", OperatingSystem::Windows), "Ctrl+A");
        assert_eq!(label("cmd-a", OperatingSystem::Mac), "⌘A");
        assert_eq!(label("ctrl-д", OperatingSystem::Windows), "Ctrl+Д");
        assert_eq!(label("cmd-д", OperatingSystem::Mac), "⌘Д");
        assert_eq!(
            spoken_label(&[parse("cmd-д")], OperatingSystem::Mac),
            "Command+Д"
        );
        assert_eq!(label("ctrl-α", OperatingSystem::Linux), "Ctrl+Α");
        assert_eq!(label("ctrl-あ", OperatingSystem::Windows), "Ctrl+あ");
    }
}
