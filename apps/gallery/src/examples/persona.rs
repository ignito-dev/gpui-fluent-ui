//! The Persona page's examples.

use gpui_fluent_ui::component::layout::{Space, rhythm, row, stack};
use gpui_fluent_ui::component::{Persona, PersonaSize, PersonaTextPosition, PresenceStatus};
use gpui_fluent_ui::{IntoElement, ParentElement, Styled as _, prelude::FluentBuilder as _};

use super::pictures;

pub const SOURCE: &str = include_str!("persona.rs");

/// Combine a name, role and presence status with an optional portrait.
pub fn lead() -> impl IntoElement {
    let name = "Kit Ferncombe";
    Persona::new("persona-example/kit")
        .name(name)
        .secondary_text("Workshop lead")
        .presence(PresenceStatus::Available)
        .when_some(pictures::small_portrait(name), Persona::image)
}

/// Use a larger avatar when adding third and fourth lines of detail.
pub fn lines() -> impl IntoElement {
    let name = "Nora Wrenwick";
    row(Space::S).flex_wrap().child(
        Persona::new("persona-example/nora")
            .name(name)
            .secondary_text("Tool library")
            .tertiary_text("In a meeting until 3")
            .quaternary_text("Next free on Thursday")
            .with_persona_size(PersonaSize::Huge)
            .presence(PresenceStatus::Busy)
            .when_some(pictures::portrait(name), Persona::image),
    )
}

/// Position the text before, after or below the avatar to fit the layout.
pub fn positions() -> impl IntoElement {
    let person = |id: &'static str, name: &'static str, position| {
        Persona::new(id)
            .name(name)
            .secondary_text("Station garden")
            .with_text_position(position)
            .when_some(pictures::small_portrait(name), Persona::image)
    };
    row(Space::S)
        .flex_wrap()
        .gap(rhythm::SECTION)
        .child(person(
            "persona-example/after",
            "Tari Alderwick",
            PersonaTextPosition::After,
        ))
        .child(person(
            "persona-example/before",
            "Mina Dovewell",
            PersonaTextPosition::Before,
        ))
        .child(person(
            "persona-example/below",
            "Iona Mossvale",
            PersonaTextPosition::Below,
        ))
}

/// Let the avatar show initials or use `presence_only` to save space.
pub fn without_a_photograph() -> impl IntoElement {
    stack(Space::S)
        .items_start()
        .child(
            Persona::new("persona-example/bryn")
                .name("Bryn Ashmere")
                .secondary_text("Open studio weekend"),
        )
        .child(
            Persona::new("persona-example/eden")
                .name("Eden Flintmarsh")
                .secondary_text("Away until Monday")
                .presence(PresenceStatus::Away)
                .presence_only(true),
        )
}
