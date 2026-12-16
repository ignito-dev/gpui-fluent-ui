//! The layers of Planner's window, and the surfaces that sit on them.
//!
//! Fluent tells one region from the next by how far it is raised, and gives
//! the lightest neutral to what a person is working on. Planner's window is
//! three layers, each a neutral of the theme and each with the shadow Fluent
//! gives a surface of its kind. The first two are drawn by the library's
//! `AppFrame`, which the shell is laid out with; the cards are made here:
//!
//! 1. **The base.** The title bar and the navigation: the window itself,
//!    the darkest neutral, flat.
//! 2. **The page.** Whichever screen is showing, one step lighter, with a
//!    hairline and a rounded corner toward the navigation: it lies on the
//!    base as a sheet does on a desk.
//! 3. **Cards.** What the page holds (the task list, a project, a group of
//!    settings): the lightest neutral, with Fluent's card shadow. The task
//!    panel is the same neutral, an inline drawer at the page's end.
//!
//! Menus, dialogs and toasts float over all three; their surfaces and
//! shadows are their components' own.
//!
//! The layers are solid colours on every platform. Fluent puts a material
//! (Mica) behind the base layer on Windows 11 and falls back to these same
//! neutrals where there is none; `docs/planner-design.md` says what a GPUI
//! window can do on each platform and why Planner asks for none of it.
//!
//! In high contrast every neutral is the page's black and no shadow shows,
//! so the layers are told apart by their strokes: the roles used here are
//! the ones that are a visible line there and nothing, or nearly nothing,
//! in the other two themes.

use gpui_fluent_ui::component::layout::Space as Step;
use gpui_fluent_ui::component::{Card, FluentSize, Sizable as _, control_size};
use gpui_fluent_ui::{App, ElementId};

/// A card on the page: a count, a project, a list, a group of settings.
///
/// Every card in Planner is the same card: Fluent's, at the size of the
/// active density, with the padding, the gap and the corner that size has.
/// `Card` keeps its own default instead of following the application-wide
/// control size, so the card's tier is passed explicitly here.
/// One page then has one inset, and what is in two cards side by side
/// starts on the same line.
pub fn card(id: impl Into<ElementId>, cx: &App) -> Card {
    Card::new(id).with_size(control_size(cx))
}

/// What a [`card`] keeps between its edge and what is in it: Fluent's card
/// padding at the active density's size, `spacingHorizontalM` at medium and
/// `S` at small. Everything in a card starts on the keyline it draws.
pub fn padding(cx: &App) -> Step {
    match control_size(cx) {
        FluentSize::Small => Step::S,
        FluentSize::Large => Step::L,
        _ => Step::M,
    }
}
