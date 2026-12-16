//! The case-name contract.
//!
//! A *case* is one specimen in one state, named `button/primary/medium/rest`:
//! the same string the Fluent UI React reference page puts in its `data-case`
//! attribute and lists in `reference/CASES.md`. The screenshot pipeline pairs a
//! Rust specimen with its React counterpart by that name, so a name is part of
//! the project's contract and not a label.
//!
//! Every name is generated, from the same typed axes a page renders its
//! specimens from, so a specimen and its name cannot drift apart. The shared
//! vocabulary — the spellings of states and sizes — lives here; a page adds
//! only the segments that belong to its own control. `pages::all_cases` is the
//! whole table, and the tests at the bottom of `pages/mod.rs` hold it equal to
//! `reference/CASES.md`.

use gpui_fluent_ui::{ElementId, SharedString, component::FluentSize};

/// Why a hover or pressed case has no isolated render in a real window.
///
/// The reference comparison suite does capture these cases: it draws the
/// specimen in a headless window and dispatches the pointer events itself.
pub const POINTER_ONLY: &str = "GPUI resolves hover and pressed from the real pointer over the \
     element's hitbox, and nothing outside the element can set either. The gallery page shows a \
     live specimen instead";

/// Whether `--case` can render a case alone in a real window, the same way
/// every time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Support {
    /// `--case <name>` renders it, deterministically.
    Supported,
    /// It has no isolated render, for the reason given.
    Unsupported(&'static str),
}

/// One specimen's stable name, the state it is shown in, and whether it can
/// be rendered alone in a real window.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Case {
    name: SharedString,
    state: State,
    support: Support,
    picture_only: bool,
}

impl Case {
    /// A case named by joining `segments` with `/`, shown in `state`.
    pub fn new(segments: &[&str], state: State, support: Support) -> Self {
        Self {
            name: segments.join("/").into(),
            state,
            support,
            picture_only: false,
        }
    }

    /// A variant of a reference component that only the native control
    /// offers. It has approved pictures but no React measurement.
    pub(crate) fn picture_only(mut self) -> Self {
        self.picture_only = true;
        self
    }

    pub(crate) fn is_picture_only(&self) -> bool {
        self.picture_only
    }

    /// The state the specimen is shown in. A case with no state segment, such
    /// as a region of the open dialog, is at rest.
    pub fn state(&self) -> State {
        self.state
    }

    /// The contract name, such as `button/primary/medium/rest`.
    pub fn name(&self) -> &SharedString {
        &self.name
    }

    /// Whether the gallery can render this case alone.
    pub fn support(&self) -> Support {
        self.support
    }

    /// Whether `--case` accepts this case.
    pub fn is_supported(&self) -> bool {
        self.support == Support::Supported
    }

    /// The element identity for this specimen.
    ///
    /// Derived from the case name, which stays the same when a matrix is
    /// reordered or a specimen is added in the middle of it — unlike the row
    /// and column a specimen happens to be laid out in.
    pub fn element_id(&self) -> ElementId {
        ElementId::from(self.name.clone())
    }
}

/// An interaction state, as the reference page spells it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum State {
    Rest,
    Hover,
    Pressed,
    Focus,
    Disabled,
    Readonly,
}

impl State {
    /// Every state a button and a checkbox are published in.
    pub const CONTROL: &'static [State] = &[
        State::Rest,
        State::Hover,
        State::Pressed,
        State::Focus,
        State::Disabled,
    ];

    /// Every state a text field is published in. A field has no pressed state
    /// and does have a readonly one.
    pub const FIELD: &'static [State] = &[
        State::Rest,
        State::Hover,
        State::Focus,
        State::Disabled,
        State::Readonly,
    ];

    /// The states an invalid field is published in.
    pub const FIELD_INVALID: &'static [State] =
        &[State::Rest, State::Hover, State::Focus, State::Disabled];

    /// The name segment, which is the reference page's spelling.
    pub fn segment(self) -> &'static str {
        match self {
            Self::Rest => "rest",
            Self::Hover => "hover",
            Self::Pressed => "pressed",
            Self::Focus => "focus",
            Self::Disabled => "disabled",
            Self::Readonly => "readonly",
        }
    }

    /// Whether the state comes from input rather than from a value: hover
    /// and pressed from the pointer, focus from the keyboard. A specimen is
    /// built without any of these, and whoever shows it supplies the input.
    pub fn is_interaction(self) -> bool {
        matches!(self, Self::Hover | Self::Pressed | Self::Focus)
    }

    /// Whether a case in this state can be rendered alone in a real window.
    ///
    /// Rest, disabled and readonly are values the gallery sets. Focus is set
    /// too: the specimen is focused when it is built, and the window is told
    /// its last input was a key. Hover and pressed belong to the pointer.
    pub fn support(self) -> Support {
        match self {
            Self::Hover | Self::Pressed => Support::Unsupported(POINTER_ONLY),
            Self::Rest | Self::Focus | Self::Disabled | Self::Readonly => Support::Supported,
        }
    }

    /// Whether a control in this state refuses interaction.
    pub fn is_disabled(self) -> bool {
        matches!(self, Self::Disabled)
    }
}

/// A control size tier, with the name segment the reference page uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Size {
    pub tier: FluentSize,
    pub segment: &'static str,
    /// The heading for this tier, in sentence case.
    pub label: &'static str,
}

impl Size {
    pub const SMALL: Size = Size {
        tier: FluentSize::Small,
        segment: "small",
        label: "Small",
    };
    pub const MEDIUM: Size = Size {
        tier: FluentSize::Medium,
        segment: "medium",
        label: "Medium",
    };
    pub const LARGE: Size = Size {
        tier: FluentSize::Large,
        segment: "large",
        label: "Large",
    };

    /// The three tiers Fluent publishes for buttons and fields.
    pub const ALL: &'static [Size] = &[Size::SMALL, Size::MEDIUM, Size::LARGE];

    /// The two tiers Fluent publishes for a checkbox.
    pub const CHECKBOX: &'static [Size] = &[Size::MEDIUM, Size::LARGE];
}
