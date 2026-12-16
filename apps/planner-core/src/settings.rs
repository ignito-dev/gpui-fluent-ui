use std::{collections::BTreeMap, error::Error, fmt, str::FromStr};

use serde::{Deserialize, Deserializer, Serialize, de::Error as _};

/// The app's appearance mode.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    /// Light appearance.
    #[default]
    Light,
    /// Dark appearance.
    Dark,
    /// High-contrast appearance.
    HighContrast,
}

impl Theme {
    /// Every supported appearance mode.
    pub const ALL: [Self; 3] = [Self::Light, Self::Dark, Self::HighContrast];
}

/// The amount of space around controls and list rows.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Density {
    /// Standard spacing.
    #[default]
    Comfortable,
    /// Reduced spacing.
    Compact,
}

impl Density {
    /// Both supported spacing options.
    pub const ALL: [Self; 2] = [Self::Comfortable, Self::Compact];
}

/// A named brand colour or a custom RGB colour.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BrandColour {
    /// Blue preset.
    #[default]
    Blue,
    /// Teal preset.
    Teal,
    /// Purple preset.
    Purple,
    /// Coral preset.
    Coral,
    /// A custom RGB value.
    Custom(RgbHex),
}

impl BrandColour {
    /// Every named brand colour.
    pub const PRESETS: [Self; 4] = [Self::Blue, Self::Teal, Self::Purple, Self::Coral];
}

/// Three eight-bit colour components, displayed as uppercase `#RRGGBB`.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct RgbHex([u8; 3]);

impl RgbHex {
    /// Creates a colour from red, green and blue values.
    pub const fn new(red: u8, green: u8, blue: u8) -> Self {
        Self([red, green, blue])
    }

    /// Returns the red, green and blue values in order.
    pub const fn components(self) -> [u8; 3] {
        self.0
    }
}

/// A custom colour that could not be parsed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RgbParseError;

impl fmt::Display for RgbParseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Enter a colour as # followed by six hexadecimal digits")
    }
}

impl Error for RgbParseError {}

impl FromStr for RgbHex {
    type Err = RgbParseError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        let hex = input.trim().strip_prefix('#').ok_or(RgbParseError)?;
        if hex.len() != 6 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(RgbParseError);
        }
        let component =
            |start| u8::from_str_radix(&hex[start..start + 2], 16).map_err(|_| RgbParseError);
        Ok(Self::new(component(0)?, component(2)?, component(4)?))
    }
}

impl fmt::Display for RgbHex {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [red, green, blue] = self.0;
        write!(formatter, "#{red:02X}{green:02X}{blue:02X}")
    }
}

impl TryFrom<String> for RgbHex {
    type Error = RgbParseError;

    fn try_from(input: String) -> Result<Self, Self::Error> {
        input.parse()
    }
}

impl From<RgbHex> for String {
    fn from(value: RgbHex) -> Self {
        value.to_string()
    }
}

/// Modifier keys in a chord. Primary is resolved for the platform when the chord is used.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub struct Modifiers {
    /// Command on macOS and Control on other platforms.
    pub primary: bool,
    /// The physical Control modifier.
    pub ctrl: bool,
    /// The physical Command or Meta modifier.
    pub cmd: bool,
    /// The Alt or Option modifier.
    pub alt: bool,
    /// The Shift modifier.
    pub shift: bool,
}

impl Modifiers {
    const NONE: Self = Self {
        primary: false,
        ctrl: false,
        cmd: false,
        alt: false,
        shift: false,
    };
}

/// A platform's interpretation of the Primary shortcut modifier.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Platform {
    /// Primary resolves to Command.
    MacOs,
    /// Primary resolves to Control.
    Other,
}

impl fmt::Display for Platform {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::MacOs => "macOS",
            Self::Other => "other platforms",
        })
    }
}

/// A supported shortcut key. Parse a key name with `str::parse` or display it with `Display`.
///
/// Supports ASCII letters and digits, F1 through F24, Space, Enter, Escape, Tab,
/// Backspace, Delete, Home, End, PageUp, PageDown, the four arrow keys, Comma,
/// Period, Slash, Backslash, Minus, Equals, Plus, Semicolon, Quote, LeftBracket,
/// RightBracket and Backtick.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Key(KeyKind);

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum KeyKind {
    Character(char),
    Function(u8),
    Named(&'static str),
}

const NAMED_KEYS: &[&str] = &[
    "Space",
    "Enter",
    "Escape",
    "Tab",
    "Backspace",
    "Delete",
    "Home",
    "End",
    "PageUp",
    "PageDown",
    "Up",
    "Down",
    "Left",
    "Right",
    "Comma",
    "Period",
    "Slash",
    "Backslash",
    "Minus",
    "Equals",
    "Plus",
    "Semicolon",
    "Quote",
    "LeftBracket",
    "RightBracket",
    "Backtick",
];

const fn named_key(name: &'static str) -> Key {
    Key(KeyKind::Named(name))
}
const fn letter(key: char) -> Key {
    Key(KeyKind::Character(key))
}

impl FromStr for Key {
    type Err = ChordParseError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        let input = input.trim();
        if let [byte] = input.as_bytes()
            && byte.is_ascii_alphanumeric()
        {
            return Ok(Self(KeyKind::Character(char::from(
                byte.to_ascii_uppercase(),
            ))));
        }
        if let Some(number) = input.strip_prefix(['F', 'f'])
            && number.bytes().all(|byte| byte.is_ascii_digit())
            && let Ok(number) = number.parse::<u8>()
            && (1..=24).contains(&number)
        {
            return Ok(Self(KeyKind::Function(number)));
        }
        let name = match input.to_ascii_lowercase().as_str() {
            "esc" => "Escape",
            "return" => "Enter",
            "arrowup" => "Up",
            "arrowdown" => "Down",
            "arrowleft" => "Left",
            "arrowright" => "Right",
            "," => "Comma",
            "." => "Period",
            "/" => "Slash",
            "\\" => "Backslash",
            "-" => "Minus",
            "=" => "Equals",
            "+" => "Plus",
            ";" => "Semicolon",
            "'" => "Quote",
            "[" => "LeftBracket",
            "]" => "RightBracket",
            "`" => "Backtick",
            _ => input,
        };
        NAMED_KEYS
            .iter()
            .find(|key| key.eq_ignore_ascii_case(name))
            .map(|key| named_key(key))
            .ok_or_else(|| ChordParseError::UnknownKey(input.to_owned()))
    }
}

impl fmt::Display for Key {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            KeyKind::Character(key) => key.fmt(formatter),
            KeyKind::Function(number) => write!(formatter, "F{number}"),
            KeyKind::Named(key) => formatter.write_str(key),
        }
    }
}

/// One key and zero or more modifiers.
///
/// The portable text form is `Primary+Shift+K`. Spell the plus key as `Plus`.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Chord {
    modifiers: Modifiers,
    key: Key,
}

impl Chord {
    /// Creates a chord from a supported key and its modifiers.
    pub const fn new(modifiers: Modifiers, key: Key) -> Self {
        Self { modifiers, key }
    }

    /// Returns the chord's modifiers.
    pub const fn modifiers(self) -> Modifiers {
        self.modifiers
    }

    /// Returns the chord's key.
    pub const fn key(self) -> Key {
        self.key
    }

    /// Replaces Primary with the physical modifier for the supplied platform.
    pub const fn resolve(self, platform: Platform) -> Self {
        let mut modifiers = self.modifiers;
        if modifiers.primary {
            match platform {
                Platform::MacOs => modifiers.cmd = true,
                Platform::Other => modifiers.ctrl = true,
            }
            modifiers.primary = false;
        }
        Self::new(modifiers, self.key)
    }
}

/// A shortcut key or chord that could not be parsed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ChordParseError {
    /// The final key is missing.
    MissingKey,
    /// The chord contains a modifier name that is not recognised.
    UnknownModifier(String),
    /// A modifier is listed more than once, possibly under different names.
    DuplicateModifier(String),
    /// The final key is not supported.
    UnknownKey(String),
}

impl fmt::Display for ChordParseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingKey => formatter.write_str("Enter a shortcut key after the modifiers"),
            Self::UnknownModifier(name) => write!(formatter, "“{name}” is not a shortcut modifier"),
            Self::DuplicateModifier(name) => {
                write!(formatter, "Use the shortcut modifier “{name}” only once")
            }
            Self::UnknownKey(name) => write!(formatter, "“{name}” is not a supported shortcut key"),
        }
    }
}

impl Error for ChordParseError {}

impl FromStr for Chord {
    type Err = ChordParseError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        let mut pieces = input.split('+').map(str::trim);
        let key = pieces
            .next_back()
            .filter(|key| !key.is_empty())
            .ok_or(ChordParseError::MissingKey)?;
        let mut modifiers = Modifiers::default();
        for piece in pieces {
            let modifier = match piece.to_ascii_lowercase().as_str() {
                "primary" => &mut modifiers.primary,
                "ctrl" | "control" => &mut modifiers.ctrl,
                "cmd" | "command" | "meta" => &mut modifiers.cmd,
                "alt" | "option" => &mut modifiers.alt,
                "shift" => &mut modifiers.shift,
                _ => return Err(ChordParseError::UnknownModifier(piece.to_owned())),
            };
            if *modifier {
                return Err(ChordParseError::DuplicateModifier(piece.to_owned()));
            }
            *modifier = true;
        }
        Ok(Self::new(modifiers, key.parse()?))
    }
}

impl fmt::Display for Chord {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let modifiers = self.modifiers;
        for (enabled, label) in [
            (modifiers.primary, "Primary+"),
            (modifiers.ctrl, "Ctrl+"),
            (modifiers.cmd, "Cmd+"),
            (modifiers.alt, "Alt+"),
            (modifiers.shift, "Shift+"),
        ] {
            if enabled {
                formatter.write_str(label)?;
            }
        }
        self.key.fmt(formatter)
    }
}

impl TryFrom<String> for Chord {
    type Error = ChordParseError;

    fn try_from(input: String) -> Result<Self, Self::Error> {
        input.parse()
    }
}

impl From<Chord> for String {
    fn from(value: Chord) -> Self {
        value.to_string()
    }
}

/// An app action with a configurable keyboard shortcut.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Command {
    /// Focus global search.
    Search,
    /// Create a task.
    NewTask,
    /// Open the new-project form.
    NewProject,
    /// Mark the selected task done.
    CompleteTask,
    /// Open Planner settings.
    OpenSettings,
    /// Show or hide the navigation sidebar.
    ToggleSidebar,
    /// Close the current panel.
    ClosePanel,
}

impl Command {
    /// Every shortcut command in display order.
    pub const ALL: [Self; 7] = [
        Self::Search,
        Self::NewTask,
        Self::NewProject,
        Self::CompleteTask,
        Self::OpenSettings,
        Self::ToggleSidebar,
        Self::ClosePanel,
    ];

    /// The command name to display in the shortcuts editor.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Search => "Search",
            Self::NewTask => "New task",
            Self::NewProject => "New project",
            Self::CompleteTask => "Complete task",
            Self::OpenSettings => "Open settings",
            Self::ToggleSidebar => "Toggle sidebar",
            Self::ClosePanel => "Close panel",
        }
    }

    /// The built-in shortcut for this command.
    pub const fn default_chord(self) -> Chord {
        const PRIMARY: Modifiers = Modifiers {
            primary: true,
            ..Modifiers::NONE
        };
        const PRIMARY_SHIFT: Modifiers = Modifiers {
            shift: true,
            ..PRIMARY
        };
        match self {
            Self::Search => Chord::new(PRIMARY, letter('K')),
            Self::NewTask => Chord::new(PRIMARY, letter('N')),
            Self::NewProject => Chord::new(PRIMARY_SHIFT, letter('N')),
            Self::CompleteTask => Chord::new(PRIMARY, named_key("Enter")),
            Self::OpenSettings => Chord::new(PRIMARY, named_key("Comma")),
            Self::ToggleSidebar => Chord::new(PRIMARY, letter('B')),
            Self::ClosePanel => Chord::new(Modifiers::NONE, named_key("Escape")),
        }
    }
}

/// Two commands share a shortcut on at least one platform.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ShortcutConflict {
    /// The two commands that would share the shortcut.
    pub commands: [Command; 2],
    /// The shortcut resolved for the reported platform.
    pub chord: Chord,
    /// A platform on which this conflict occurs.
    pub platform: Platform,
}

impl fmt::Display for ShortcutConflict {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [first, second] = self.commands.map(Command::label);
        write!(
            formatter,
            "{} is shared by {first} and {second} on {}. Choose a different shortcut",
            self.chord, self.platform
        )
    }
}

impl Error for ShortcutConflict {}

/// Local profile, appearance and keyboard preferences.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize)]
#[serde(transparent)]
pub struct Settings(SettingsData);

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
struct SettingsData {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    profile_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    profile_photo: Option<String>,
    theme: Theme,
    brand_colour: BrandColour,
    density: Density,
    #[serde(default)]
    shortcuts: BTreeMap<Command, Chord>,
}

impl<'de> Deserialize<'de> for Settings {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut data = SettingsData::deserialize(deserializer)?;
        check_shortcuts(&data.shortcuts).map_err(D::Error::custom)?;
        data.shortcuts
            .retain(|command, chord| *chord != command.default_chord());
        Ok(Self(data))
    }
}

impl Settings {
    /// The name shown in single-user mode. Blank names use the app title.
    pub fn profile_name(&self) -> &str {
        self.0.profile_name.trim()
    }

    /// Updates the name without changing the selected demo person.
    pub fn set_profile_name(&mut self, name: &str) {
        self.0.profile_name = name.trim().to_owned();
    }

    /// A base64-encoded PNG thumbnail stored with the local workspace.
    pub fn profile_photo(&self) -> Option<&str> {
        self.0.profile_photo.as_deref()
    }

    /// Replaces or removes the personal thumbnail.
    pub fn set_profile_photo(&mut self, photo: Option<String>) {
        self.0.profile_photo = photo;
    }

    /// The current appearance mode.
    pub fn theme(&self) -> Theme {
        self.0.theme
    }

    /// Changes the appearance mode.
    pub fn set_theme(&mut self, theme: Theme) {
        self.0.theme = theme;
    }

    /// The current brand colour.
    pub fn brand_colour(&self) -> BrandColour {
        self.0.brand_colour
    }

    /// Changes the brand colour.
    pub fn set_brand_colour(&mut self, colour: BrandColour) {
        self.0.brand_colour = colour;
    }

    /// The current spacing preference.
    pub fn density(&self) -> Density {
        self.0.density
    }

    /// Changes the spacing preference.
    pub fn set_density(&mut self, density: Density) {
        self.0.density = density;
    }

    /// Returns a command's effective chord, using its default when there is no override.
    pub fn shortcut(&self, command: Command) -> Chord {
        shortcut(&self.0.shortcuts, command)
    }

    /// Returns a command's user override, if set.
    pub fn shortcut_override(&self, command: Command) -> Option<Chord> {
        self.0.shortcuts.get(&command).copied()
    }

    /// Sets a shortcut if it is free on both macOS and other platforms.
    pub fn set_shortcut(&mut self, command: Command, chord: Chord) -> Result<(), ShortcutConflict> {
        let mut proposed = self.0.shortcuts.clone();
        if chord == command.default_chord() {
            proposed.remove(&command);
        } else {
            proposed.insert(command, chord);
        }
        check_shortcuts(&proposed)?;
        self.0.shortcuts = proposed;
        Ok(())
    }

    /// Restores a command's default shortcut if another override does not use it.
    pub fn reset_shortcut(&mut self, command: Command) -> Result<(), ShortcutConflict> {
        self.set_shortcut(command, command.default_chord())
    }

    /// Restores all shortcut defaults together.
    pub fn reset_shortcuts(&mut self) {
        self.0.shortcuts.clear();
    }
}

fn shortcut(overrides: &BTreeMap<Command, Chord>, command: Command) -> Chord {
    overrides
        .get(&command)
        .copied()
        .unwrap_or_else(|| command.default_chord())
}

fn check_shortcuts(overrides: &BTreeMap<Command, Chord>) -> Result<(), ShortcutConflict> {
    for platform in [Platform::MacOs, Platform::Other] {
        for (index, first) in Command::ALL.iter().copied().enumerate() {
            let chord = shortcut(overrides, first).resolve(platform);
            for &second in &Command::ALL[index + 1..] {
                if chord == shortcut(overrides, second).resolve(platform) {
                    return Err(ShortcutConflict {
                        commands: [first, second],
                        chord,
                        platform,
                    });
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgb_hex_is_checked_and_formatted() {
        let colour: RgbHex = " #a10b3c ".parse().unwrap();
        assert_eq!(colour.components(), [161, 11, 60]);
        assert_eq!(colour, RgbHex::new(161, 11, 60));
        assert_eq!(colour.to_string(), "#A10B3C");
        for invalid in ["", "a10b3c", "#123", "#12345678", "#12g456", "#€éx"] {
            assert_eq!(invalid.parse::<RgbHex>(), Err(RgbParseError));
        }
    }

    #[test]
    fn parses_round_trips_and_resolves_portable_shortcuts() {
        for command in Command::ALL {
            let chord = command.default_chord();
            assert_eq!(chord.to_string().parse(), Ok(chord));
        }
        let chord = " option + shift + PRIMARY + f12 ".parse::<Chord>().unwrap();
        assert_eq!(chord.to_string(), "Primary+Alt+Shift+F12");
        assert_eq!(
            chord.resolve(Platform::MacOs).to_string(),
            "Cmd+Alt+Shift+F12"
        );
        assert_eq!(
            chord.resolve(Platform::Other).to_string(),
            "Ctrl+Alt+Shift+F12"
        );
        assert_eq!(
            "ctrl+plus".parse::<Chord>().unwrap().to_string(),
            "Ctrl+Plus"
        );
        assert_eq!("return".parse::<Key>().unwrap().to_string(), "Enter");
        assert_eq!("arrowleft".parse::<Key>().unwrap().to_string(), "Left");
        assert_eq!("+".parse::<Key>().unwrap().to_string(), "Plus");
        assert_eq!("9".parse::<Key>().unwrap().to_string(), "9");
        assert_eq!("ctrl+".parse::<Chord>(), Err(ChordParseError::MissingKey));
        assert!(matches!(
            "ctrl+Control+x".parse::<Chord>(),
            Err(ChordParseError::DuplicateModifier(_))
        ));
        assert!(matches!(
            "mystery+x".parse::<Chord>(),
            Err(ChordParseError::UnknownModifier(_))
        ));
        for unsupported in ["F0", "F25", "F+3", "ctrl", "K", "unknown"] {
            assert!(matches!(
                unsupported.parse::<Key>(),
                Err(ChordParseError::UnknownKey(_))
            ));
        }
    }

    #[test]
    fn rejects_resolved_conflicts_and_resets_overrides_atomically() {
        let mut settings = Settings::default();
        assert_eq!(settings.theme(), Theme::Light);
        assert_eq!(settings.brand_colour(), BrandColour::Blue);
        assert_eq!(settings.density(), Density::Comfortable);
        assert_eq!(settings.shortcut_override(Command::Search), None);
        for (value, platform) in [("Cmd+K", Platform::MacOs), ("Ctrl+K", Platform::Other)] {
            let error = settings
                .set_shortcut(Command::NewTask, value.parse().unwrap())
                .unwrap_err();
            assert_eq!(error.commands, [Command::Search, Command::NewTask]);
            assert_eq!(error.platform, platform);
            assert!(error.to_string().contains("Search and New task"));
            assert_eq!(
                settings.shortcut(Command::NewTask),
                Command::NewTask.default_chord()
            );
        }
        settings
            .set_shortcut(Command::Search, "Primary+J".parse().unwrap())
            .unwrap();
        settings
            .set_shortcut(Command::NewTask, "Primary+K".parse().unwrap())
            .unwrap();
        let before = settings.clone();
        assert!(settings.reset_shortcut(Command::Search).is_err());
        assert_eq!(settings, before);
        settings.reset_shortcut(Command::NewTask).unwrap();
        assert_eq!(settings.shortcut_override(Command::NewTask), None);
        settings.reset_shortcuts();
        assert_eq!(settings, Settings::default());
    }

    #[test]
    fn persisted_shortcuts_cannot_introduce_conflicts() {
        let data = r#"{"theme":"dark","brand_colour":"coral","density":"compact","shortcuts":{"new_task":"Cmd+K"}}"#;
        let error = serde_json::from_str::<Settings>(data).unwrap_err();
        assert!(error.to_string().contains("shared by Search and New task"));
    }
}
