//! Planner's commands and the keys bound to them.
//!
//! Each [`planner_core::Command`] is one GPUI action, handled once by the
//! shell, and bound to the chord the settings give it. The bindings are made
//! when the workspace opens and again whenever a shortcut is changed in
//! Settings, with no restart.
//!
//! A chord's `Primary` modifier is Command on macOS and Control elsewhere:
//! that is behaviour, the one thing here that depends on the platform, and
//! [`platform`] is the one place it is asked.

use std::rc::Rc;

use gpui_fluent_ui::{
    Action, App, Global, KeyBinding, KeyBindingContextPredicate, Keystroke, NoAction,
    OperatingSystem,
};
use planner_core::{Chord, Command, Key, Modifiers, Platform, Settings};

gpui_fluent_ui::actions!(
    planner,
    [
        /// Puts the keyboard focus in the global search.
        Search,
        /// Adds a task and opens it.
        NewTask,
        /// Opens the new-project dialog.
        NewProject,
        /// Marks the open task done.
        CompleteTask,
        /// Shows Settings.
        OpenSettings,
        /// Shows or hides the navigation.
        ToggleSidebar,
        /// Closes the task panel.
        ClosePanel,
    ]
);

/// The key context the shell handles its commands in: the window's content.
pub const CONTEXT: &str = "Planner";

/// Which physical modifier `Primary` is on the machine Planner is running on.
pub fn platform() -> Platform {
    if std::env::consts::OS == "macos" {
        Platform::MacOs
    } else {
        Platform::Other
    }
}

/// The action a command dispatches.
pub fn action(command: Command) -> Box<dyn Action> {
    match command {
        Command::Search => Box::new(Search),
        Command::NewTask => Box::new(NewTask),
        Command::NewProject => Box::new(NewProject),
        Command::CompleteTask => Box::new(CompleteTask),
        Command::OpenSettings => Box::new(OpenSettings),
        Command::ToggleSidebar => Box::new(ToggleSidebar),
        Command::ClosePanel => Box::new(ClosePanel),
    }
}

/// The punctuation glyph for a named key that is shown and bound as its
/// character rather than its enum name. `Plus` stays spelled out in labels
/// because `+` joins a chord's parts.
fn punctuation_symbol(key: &str) -> Option<&'static str> {
    match key {
        "Comma" => Some(","),
        "Period" => Some("."),
        "Slash" => Some("/"),
        "Backslash" => Some("\\"),
        "Minus" => Some("-"),
        "Equals" => Some("="),
        "Semicolon" => Some(";"),
        "Quote" => Some("'"),
        "LeftBracket" => Some("["),
        "RightBracket" => Some("]"),
        "Backtick" => Some("`"),
        _ => None,
    }
}

/// A chord as it is shown to the person: resolved for this platform, with
/// `+` between its parts and punctuation keys as their symbols, as
/// `Ctrl+Shift+N` or `Ctrl+,`.
pub fn label(chord: Chord) -> String {
    let chord = chord.resolve(platform());
    let modifiers = chord.modifiers();
    let mut text = String::new();
    for (held, name) in [
        (modifiers.ctrl, "Ctrl+"),
        (modifiers.cmd, "Cmd+"),
        (modifiers.alt, "Alt+"),
        (modifiers.shift, "Shift+"),
    ] {
        if held {
            text.push_str(name);
        }
    }
    let key = chord.key().to_string();
    text.push_str(punctuation_symbol(key.as_str()).unwrap_or(key.as_str()));
    text
}

/// A chord as GPUI names a keystroke: `ctrl-shift-n`.
pub fn keystroke(chord: Chord) -> String {
    let chord = chord.resolve(platform());
    let modifiers = chord.modifiers();
    let mut keystroke = String::new();
    for (held, name) in [
        (modifiers.ctrl, "ctrl-"),
        (modifiers.alt, "alt-"),
        (modifiers.shift, "shift-"),
        (modifiers.cmd, "cmd-"),
    ] {
        if held {
            keystroke.push_str(name);
        }
    }
    // A letter, a digit, a function key or a named key is GPUI's name in
    // lower case. A punctuation key is the character itself.
    let key = chord.key().to_string();
    let lower = key.to_ascii_lowercase();
    let name = match key.as_str() {
        "Plus" => "+",
        other => punctuation_symbol(other).unwrap_or(lower.as_str()),
    };
    keystroke.push_str(name);
    keystroke
}

/// Converts a Planner [`Chord`] into the GPUI [`Keystroke`] it binds on `os`,
/// validating that GPUI's keymap parser accepts the resulting keystroke.
pub fn to_keystroke(chord: Chord, os: OperatingSystem) -> Result<Keystroke, String> {
    let spec = keystroke(chord);
    Keystroke::parse_with_os(&spec, os)
        .map_err(|_| format!("{} cannot be bound on this platform", label(chord)))
}

/// Converts a recorded GPUI [`Keystroke`] into a Planner [`Chord`], validating
/// both the `planner-core` key/modifier model and that GPUI can bind it back
/// on `os`.
pub fn from_keystroke(recorded: &Keystroke, os: OperatingSystem) -> Result<Chord, String> {
    if recorded.modifiers.function {
        return Err("The Fn modifier cannot be used in Planner shortcuts".to_owned());
    }
    let key: Key = recorded
        .key
        .parse()
        .map_err(|error: planner_core::ChordParseError| error.to_string())?;
    let modifiers = Modifiers {
        primary: false,
        ctrl: recorded.modifiers.control,
        cmd: recorded.modifiers.platform,
        alt: recorded.modifiers.alt,
        shift: recorded.modifiers.shift,
    };
    let chord = Chord::new(modifiers, key);
    to_keystroke(chord, os)?;
    Ok(chord)
}

/// The keystrokes bound so far, so that a changed shortcut can take the old
/// key away again.
#[derive(Default)]
struct Bound(Vec<(Command, String)>);

impl Global for Bound {}

/// Binds every command to the chord `settings` gives it.
///
/// GPUI's keymap only grows: a binding cannot be removed, but a later binding
/// outranks an earlier one in the same context, and a `NoAction` binding
/// silences the ones it outranks. So a changed shortcut adds two bindings:
/// `NoAction` on the key it had, then the command on the key it has now. The
/// silencing bindings all go in first, so that two commands swapping keys
/// each end up on the other's.
pub fn bind(settings: &Settings, cx: &mut App) {
    let wanted: Vec<(Command, String)> = Command::ALL
        .into_iter()
        .map(|command| (command, keystroke(settings.shortcut(command))))
        .collect();
    let bound = cx
        .try_global::<Bound>()
        .map(|bound| bound.0.clone())
        .unwrap_or_default();
    if bound == wanted {
        return;
    }

    let context =
        Rc::new(KeyBindingContextPredicate::parse(CONTEXT).expect("the context is one identifier"));
    let mut bindings = Vec::new();
    let mut bind = |keystroke: &str, action: Box<dyn Action>, cx: &App| {
        match KeyBinding::load(keystroke, action, Some(context.clone()), false, None, cx) {
            Ok(binding) => bindings.push(binding),
            // `planner-core` accepts only keys GPUI names, so this is a
            // mismatch between the two tables above, not a person's mistake.
            Err(error) => eprintln!("planner: cannot bind {keystroke:?}: {error}"),
        }
    };
    for (command, keystroke) in &bound {
        if !wanted.contains(&(*command, keystroke.clone())) {
            bind(keystroke, Box::new(NoAction), cx);
        }
    }
    for (command, keystroke) in &wanted {
        if !bound.contains(&(*command, keystroke.clone())) {
            bind(keystroke, action(*command), cx);
        }
    }
    cx.bind_keys(bindings);
    cx.set_global(Bound(wanted));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chord_is_named_as_gpui_names_a_keystroke() {
        let other = |text: &str| {
            let chord: Chord = text.parse().expect("the chord parses");
            keystroke(chord)
        };
        // `Primary` is resolved for the machine the test runs on.
        let primary = match platform() {
            Platform::MacOs => "cmd-",
            Platform::Other => "ctrl-",
        };
        assert_eq!(other("Primary+K"), format!("{primary}k"));
        assert_eq!(other("Ctrl+Shift+N"), "ctrl-shift-n");
        assert_eq!(other("Alt+F5"), "alt-f5");
        assert_eq!(other("Ctrl+Comma"), "ctrl-,");
        assert_eq!(other("Ctrl+Minus"), "ctrl--");
        assert_eq!(other("Escape"), "escape");
        assert_eq!(other("Shift+PageDown"), "shift-pagedown");
        assert_eq!(other("Ctrl+Alt+Enter"), "ctrl-alt-enter");
    }

    #[test]
    fn every_default_chord_is_a_keystroke_gpui_parses() {
        for command in Command::ALL {
            let keystroke = keystroke(command.default_chord());
            assert!(
                gpui_fluent_ui::Keystroke::parse_with_os(
                    &keystroke,
                    gpui_fluent_ui::OperatingSystem::Linux
                )
                .is_ok(),
                "{command:?}: {keystroke}"
            );
        }
    }

    #[test]
    fn a_chord_label_uses_punctuation_symbols() {
        let shown = |text: &str| {
            let chord: Chord = text.parse().expect("the chord parses");
            label(chord)
        };
        let primary = match platform() {
            Platform::MacOs => "Cmd+",
            Platform::Other => "Ctrl+",
        };
        assert_eq!(shown("Primary+Comma"), format!("{primary},"));
        assert_eq!(shown("Ctrl+Period"), "Ctrl+.");
        assert_eq!(shown("Ctrl+Slash"), "Ctrl+/");
        assert_eq!(shown("Ctrl+Backslash"), "Ctrl+\\");
        assert_eq!(shown("Ctrl+Minus"), "Ctrl+-");
        assert_eq!(shown("Ctrl+Equals"), "Ctrl+=");
        assert_eq!(shown("Ctrl+Semicolon"), "Ctrl+;");
        assert_eq!(shown("Ctrl+Quote"), "Ctrl+'");
        assert_eq!(shown("Ctrl+LeftBracket"), "Ctrl+[");
        assert_eq!(shown("Ctrl+RightBracket"), "Ctrl+]");
        assert_eq!(shown("Ctrl+Backtick"), "Ctrl+`");
        assert_eq!(shown("Ctrl+Plus"), "Ctrl+Plus");
        assert_eq!(shown("Primary+Shift+N"), format!("{primary}Shift+N"));
        assert_eq!(shown("Escape"), "Escape");
    }

    #[test]
    fn chords_round_trip_through_gpui_keystrokes_and_reject_invalid_bindings() {
        let os = match platform() {
            Platform::MacOs => OperatingSystem::Mac,
            Platform::Other => OperatingSystem::Linux,
        };
        for command in Command::ALL {
            let chord = command.default_chord();
            let parsed = to_keystroke(chord, os).expect("every default chord is bindable");
            let back = from_keystroke(&parsed, os).expect("every default keystroke converts back");
            assert_eq!(back, chord.resolve(platform()));
        }

        // Physical modifier round-trip.
        let ctrl_j: Chord = "Ctrl+J".parse().unwrap();
        let ks = to_keystroke(ctrl_j, os).unwrap();
        assert_eq!(from_keystroke(&ks, os).unwrap(), ctrl_j);

        // Function modifier is rejected cleanly.
        let mut with_fn = ks.clone();
        with_fn.modifiers.function = true;
        assert!(from_keystroke(&with_fn, os).is_err());

        // Unsupported key name is rejected cleanly.
        let unsupported = Keystroke {
            modifiers: ks.modifiers,
            key: "capslock".to_owned(),
            key_char: None,
        };
        assert!(from_keystroke(&unsupported, os).is_err());
    }
}
