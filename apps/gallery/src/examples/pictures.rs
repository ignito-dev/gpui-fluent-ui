//! Share Planner's portrait assignments across live examples and the home page.
//! Sample names are fictional. Fall back to initials when a portrait is missing.
//! Keep reference cases and isolated specimens on their fixed comparison images.

use gpui_fluent_ui::{ImageSource, Img, ObjectFit, Styled as _, StyledImage as _, img};
use showcase_assets::{Portrait, Scene};

fn portrait_for(person: &str) -> Option<Portrait> {
    Some(match person {
        "Nora Wrenwick" => Portrait::P01,
        "Tari Alderwick" => Portrait::P02,
        "Iona Mossvale" => Portrait::P03,
        "Kit Ferncombe" => Portrait::P04,
        "Mina Dovewell" => Portrait::P05,
        "Rafi Larkden" => Portrait::P08,
        _ => return None,
    })
}

/// Use the full portrait above 32 pixels.
pub fn portrait(person: &str) -> Option<ImageSource> {
    portrait_for(person).map(Into::into)
}

/// Use the thumbnail for avatars up to 32 pixels.
pub fn small_portrait(person: &str) -> Option<ImageSource> {
    portrait_for(person).map(|portrait| portrait.small().into())
}

/// Crop the photo to fill its container without stretching it.
pub fn scene(scene: Scene) -> Img {
    img(scene).size_full().object_fit(ObjectFit::Cover)
}

#[cfg(test)]
mod tests {
    use super::{portrait, small_portrait};

    #[test]
    fn a_person_has_both_sizes_of_their_portrait_or_neither() {
        for person in ["Nora Wrenwick", "Kit Ferncombe", "Rafi Larkden"] {
            assert!(portrait(person).is_some() && small_portrait(person).is_some());
        }
        for person in ["Bryn Ashmere", "Eden Flintmarsh"] {
            assert!(portrait(person).is_none() && small_portrait(person).is_none());
        }
    }
}
