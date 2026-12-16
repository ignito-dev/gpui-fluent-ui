//! A photograph is in the first picture taken of whatever shows it.
//!
//! GPUI decodes an image off the main thread, so the frame a view is first
//! drawn in does not have it yet. The headless harness the picture tests use
//! runs what is pending and draws again before it captures, and these tests
//! hold that for the places a photograph goes: an avatar, a persona, a
//! card's preview and a plain image. Each capture is of a window opened for
//! it, so none depends on an earlier one having decoded the photograph.
//!
//! This target is its own `main` (`harness = false`): the headless app has
//! to start on the main thread on macOS, so it runs under
//! `fluent_snapshot::runner`.
//!
//! ```text
//! cargo test -p showcase-assets --test drawn
//! ```

use std::collections::HashSet;

use fluent_snapshot::{Capture, Harness, Spec};
use gpui_fluent_ui::component::{
    Avatar, AvatarSize, Card, CardHeader, CardPreview, Persona, Text, TextRole,
};
use gpui_fluent_ui::{
    IntoElement, ObjectFit, ParentElement as _, Styled as _, StyledImage as _, img, px,
};
use showcase_assets::{Portrait, Scene};

/// How many different colours the capture has. A flat placeholder, a disc
/// with initials on it or an empty box has a few dozen at most, counting the
/// shades along an edge; a photograph has thousands.
fn colours(capture: &Capture) -> usize {
    capture
        .image
        .pixels()
        .map(|pixel| pixel.0)
        .collect::<HashSet<_>>()
        .len()
}

fn capture<E: IntoElement>(harness: &mut Harness, element: impl Fn() -> E + 'static) -> Capture {
    harness
        .capture(Spec::default(), move |_, _| element())
        .expect("the specimen is captured")
}

fn an_avatar_shows_the_portrait() {
    let mut harness = Harness::new().expect("the harness starts");
    let avatar = || {
        Avatar::new("avatar")
            .name("Nora Wrenwick")
            .with_avatar_size(AvatarSize::Size64)
    };
    let initials = capture(&mut harness, avatar);
    let portrait = capture(&mut harness, move || avatar().image(Portrait::P01));

    assert!(
        colours(&initials) < 200,
        "the initials are not a photograph"
    );
    assert!(
        colours(&portrait) > 1000,
        "the avatar's first picture has {} colours: the portrait is not in it",
        colours(&portrait)
    );
}

fn a_persona_shows_the_portrait() {
    let mut harness = Harness::new().expect("the harness starts");
    let persona = capture(&mut harness, || {
        Persona::new("persona")
            .name("Kit Ferncombe")
            .secondary_text("Available")
            .image(Portrait::P04)
    });
    assert!(
        colours(&persona) > 300,
        "the persona's first picture has {} colours: the portrait is not in it",
        colours(&persona)
    );
}

fn a_card_shows_the_scene() {
    let mut harness = Harness::new().expect("the harness starts");
    let card = capture(&mut harness, || {
        Card::new("card")
            .w(px(320.))
            .preview(
                CardPreview::new().h(px(180.)).child(
                    img(Scene::ToolWall)
                        .size_full()
                        .object_fit(ObjectFit::Cover),
                ),
            )
            .header(
                CardHeader::new()
                    .image(
                        Avatar::new("author")
                            .name("Tari Alderwick")
                            .image(Portrait::P02),
                    )
                    .header(Text::new("Tool library").with_role(TextRole::Body1Strong))
                    .description(Text::new("Tari Alderwick").with_role(TextRole::Caption1)),
            )
    });
    assert!(
        colours(&card) > 5000,
        "the card's first picture has {} colours: the scene is not in it",
        colours(&card)
    );
}

fn every_photograph_is_in_its_first_picture() {
    let mut harness = Harness::new().expect("the harness starts");
    for portrait in Portrait::ALL {
        let picture = capture(&mut harness, move || img(portrait).size(px(128.)));
        assert!(
            colours(&picture) > 1000,
            "{} drew {} colours",
            portrait.file_name(),
            colours(&picture)
        );

        // The small copy at the size it is for: fewer pixels, so fewer
        // colours, and still a photograph.
        let picture = capture(&mut harness, move || img(portrait.small()).size(px(32.)));
        assert!(
            colours(&picture) > 200,
            "{} drew {} colours",
            portrait.small_file_name(),
            colours(&picture)
        );
    }
    for scene in Scene::ALL {
        let picture = capture(&mut harness, move || img(scene).w(px(320.)).h(px(180.)));
        assert!(
            colours(&picture) > 1000,
            "{} drew {} colours",
            scene.file_name(),
            colours(&picture)
        );
    }
}

fn main() -> std::process::ExitCode {
    fluent_snapshot::runner::main(fluent_snapshot::capture_tests![
        an_avatar_shows_the_portrait,
        a_persona_shows_the_portrait,
        a_card_shows_the_scene,
        every_photograph_is_in_its_first_picture,
    ])
}
