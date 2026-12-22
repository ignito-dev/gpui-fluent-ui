//! Fluent 2 styled components for GPUI.
//!
//! Behaviour comes from `gpui-base`: focus, keyboard models, dismissal,
//! editing, accessibility roles. This crate supplies only Fluent 2's
//! presentation, read from [`fluent_theme`]. Nothing here holds application
//! state; a control takes its value from its caller and reports the value it
//! would like next.
//!
//! Call [`init`] once during application startup, before opening windows.
//!
//! See [localization] for application-wide translations of built-in text.
//!
//! # Handlers
//!
//! A handler is `Fn(&V, &mut Window, &mut App)`: one borrowed value, the
//! window, the application. That is the shape `Context::listener` returns,
//! so a view passes a method of its own without a wrapper:
//!
//! ```ignore
//! Checkbox::new("done")
//!     .checked(self.done)
//!     .on_change(cx.listener(|this, state: &CheckboxState, _, cx| {
//!         this.done = *state == CheckboxState::Checked;
//!         cx.notify();
//!     }))
//! ```
//!
//! A control that handles a click keeps it: a `Button`, `Checkbox`,
//! `Switch`, `Radio` or `Link` with a handler stops the click there,
//! so a clickable row around it does not act on the same click.
//!
//! # Triggers
//!
//! Three overlays are attached to another element, and each asks something
//! different of it, so each has a trait of its own:
//!
//! - a `Popover`'s trigger is any element that is [`Selectable`]: Base
//!   marks it as open while the popover is;
//! - a `Menu`'s trigger is a `MenuTrigger`: the menu tells it whether it
//!   is open and hands it what a click does;
//! - a `Tooltip`'s trigger is a `TooltipTarget`: an element that can take
//!   the tooltip's text as its accessible name or description.
//!
//! `Button` is all three, and any element that takes a click and
//! accessibility attributes is the last.
//!
//! # What this crate treats as a breaking change
//!
//! Besides the names and signatures of its public items:
//!
//! - **Part ids.** Each component has a `part` module of the ids it gives its
//!   parts, such as `button::part::LABEL`. An application's UI tests find
//!   elements by them, so renaming or removing one is a breaking change.
//! - **What an enum may gain.** The enums a later version is expected to add
//!   to, such as the appearances, the colour sets, the sizes and the events,
//!   are `#[non_exhaustive]`: a `match` on one needs a `_` arm, and a new
//!   variant is then not a breaking change. An enum without the attribute is
//!   closed, and adding to it is one.

#![warn(missing_docs)]
// Internal helpers can have no callers when their consumers are disabled.
#![cfg_attr(not(feature = "all-components"), allow(dead_code))]

#[cfg(feature = "charts")]
pub mod chart;
mod chrome;
mod expand;
#[cfg(any(feature = "timepicker", feature = "dropdown"))]
mod field_look;
pub mod focus;
#[cfg(feature = "dialog")]
mod focus_validation;
pub mod icon;
mod ids;
pub mod layout;
#[cfg(any(feature = "dropdown", feature = "politestatus"))]
mod live_status;
pub mod localization;
mod paint;
mod pointer;
mod raster;
pub mod root;
pub mod row;
#[cfg(any(feature = "list", feature = "datagrid", feature = "tree"))]
mod rowmenu;
pub mod size;
pub mod text;
#[cfg(feature = "title_bar")]
pub mod title_bar;

pub use fluent_assets::IconName;
pub use focus::{focus_outline, focus_outline_inset};
pub use gpui_kit::base::Selectable;
pub use icon::{Icon, IconPosition, icon};
pub use localization::{BuiltinText, TextOverrides};
pub use row::{RowActivation, RowActivationSource, RowPress};
pub use size::{FluentSize, Sizable, change_control_size, control_size};
pub use text::{Text, TextAlignment, TextRole, TextSize, TextTone, TextWeight, text};
#[cfg(feature = "title_bar")]
pub use title_bar::{TITLE_BAR_HEIGHT, TITLE_BAR_TALL_HEIGHT, TitleBar};

/// Declares the module of every registered component, re-exports what its
/// line lists, and collects the `init` of each component that has one.
///
/// A line of `registry.rs` is `<module> "<feature>": <Export>, <Export>;`, or
/// `<module> "<feature>"(init): <Export>, <Export>;` for a module with a
/// `pub(crate) fn init(cx: &mut App)` to run at startup, which is where a
/// component binds its keys.
macro_rules! components {
    ($($id:ident $feature:literal $(($init:ident))?: $($export:ident),+ $(,)?;)*) => {
        $(
            #[cfg(feature = $feature)]
            pub mod $id;
            #[cfg(feature = $feature)]
            pub use $id::{$($export),+};
        )*

        /// Runs the `init` of every component that registered one.
        fn init_components(cx: &mut gpui_kit::App) {
            $(
                $(
                    #[cfg(feature = $feature)]
                    $id::$init(cx);
                )?
            )*
            let _ = cx;
        }
    };
}

include!("registry.rs");

/// Uppercases a key character when Unicode maps it to a single character;
/// keeps `c` as typed when uppercasing expands it (such as `ß` -> `SS`).
pub(crate) fn uppercase_key_char(c: char) -> char {
    let mut upper = c.to_uppercase();
    match (upper.next(), upper.next()) {
        (Some(single), None) => single,
        _ => c,
    }
}

/// Initializes the Fluent presentation layer.
///
/// Initializes `gpui-base`, installs the default [`fluent_theme::FluentTheme`]
/// if none is active, registers the Fluent window surface, and runs each
/// component's own startup. An application that wants another appearance or
/// brand ramp installs its theme after this.
pub fn init(cx: &mut gpui_kit::App) {
    gpui_kit::base::init(cx);
    fluent_theme::init(cx);
    root::init(cx);
    row::focus::init(cx);
    init_components(cx);
    row::init(cx);
    #[cfg(feature = "charts")]
    chart::init(cx);
}
