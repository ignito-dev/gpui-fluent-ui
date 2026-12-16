//! Theme choices and brand ramps for the gallery.
//!
//! Blue uses Fluent's web ramp. Purple and teal rotate its hue to help
//! identify controls that still use hard-coded blue. Hue rotation preserves
//! HSL lightness but does not guarantee the same contrast ratio.

use gpui_fluent_ui::Hsla;
use gpui_fluent_ui::theme::{FluentAppearance, FluentTheme};
use gpui_fluent_ui::tokens::{Appearance, BrandRamp};

/// Each appearance pairs its CLI slug with its title bar label.
pub const APPEARANCES: &[(FluentAppearance, &str, &str)] = &[
    (FluentAppearance::Light, "light", "Light"),
    (FluentAppearance::Dark, "dark", "Dark"),
    (
        FluentAppearance::HighContrast,
        "high-contrast",
        "High contrast",
    ),
];

/// The command-line name of `appearance`.
pub fn appearance_slug(appearance: FluentAppearance) -> &'static str {
    APPEARANCES
        .iter()
        .find(|(candidate, _, _)| *candidate == appearance)
        .map_or("light", |(_, slug, _)| slug)
}

/// The appearance named `slug` on the command line.
pub fn appearance_from_slug(slug: &str) -> Option<FluentAppearance> {
    APPEARANCES
        .iter()
        .find(|(_, candidate, _)| *candidate == slug)
        .map(|(appearance, _, _)| *appearance)
}

/// Brand ramps available in the title bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Brand {
    /// Default communication blue from Fluent UI web.
    #[default]
    Blue,
    Purple,
    Teal,
}

impl Brand {
    pub const ALL: &'static [Brand] = &[Brand::Blue, Brand::Purple, Brand::Teal];

    /// A stable identity for this ramp: its element id and command-line name.
    pub fn slug(self) -> &'static str {
        match self {
            Self::Blue => "blue",
            Self::Purple => "purple",
            Self::Teal => "teal",
        }
    }

    /// The ramp named `slug` on the command line.
    pub fn from_slug(slug: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|brand| brand.slug() == slug)
    }

    /// The button label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Blue => "Blue",
            Self::Purple => "Purple",
            Self::Teal => "Teal",
        }
    }

    /// Build the selected 16-step ramp.
    pub fn ramp(self) -> BrandRamp {
        let turns = match self {
            Self::Blue => return BrandRamp::web(),
            Self::Purple => 0.19,
            Self::Teal => -0.075,
        };
        BrandRamp::from_slots(BrandRamp::web().slots().map(|mut slot| {
            slot.h = (slot.h + turns).rem_euclid(1.);
            slot
        }))
    }
}

/// Fluent brand step numbers in order from darkest to lightest.
pub const SLOT_STEPS: [u16; BrandRamp::LEN] = [
    10, 20, 30, 40, 50, 60, 70, 80, 90, 100, 110, 120, 130, 140, 150, 160,
];

/// The colours of `ramp`, in [`SLOT_STEPS`] order.
pub fn slots(ramp: &BrandRamp) -> [Hsla; BrandRamp::LEN] {
    ramp.slots()
}

/// Map each colour role to its index in [`SLOT_STEPS`], or `None` for
/// roles independent of the brand ramp. High contrast uses no brand slots.
///
/// Probe one step at a time so the mapping follows [`gpui_fluent_ui::tokens::ColorTokens::apply_brand`]
/// without duplicating the theme's derivation rules.
pub fn derived_slots(theme: &FluentTheme) -> Vec<Option<usize>> {
    let appearance = Appearance::from(theme.appearance);
    let mut derived = vec![None; theme.colors.roles().len()];
    let slots = theme.brand.slots();
    for (index, slot) in slots.iter().enumerate() {
        // Pick a probe colour that differs from this slot.
        let stand_ins = [
            theme.colors.status_danger_background_3,
            theme.colors.status_success_background_3,
        ];
        let Some(stand_in) = stand_ins.into_iter().find(|colour| colour != slot) else {
            continue;
        };
        let mut changed = slots;
        changed[index] = stand_in;
        let mut probe = theme.colors;
        probe.apply_brand(&BrandRamp::from_slots(changed), appearance);
        for (role, (before, after)) in theme.colors.roles().zip(probe.roles()).enumerate() {
            if before.1 != after.1 {
                derived[role] = Some(index);
            }
        }
    }
    derived
}

#[cfg(test)]
mod tests {
    use gpui_fluent_ui::theme::FluentTheme;
    use gpui_fluent_ui::tokens::ColorTokens;

    use super::{Brand, SLOT_STEPS, derived_slots, slots};

    fn slot_of(theme: &FluentTheme, name: &str) -> Option<u16> {
        let role = ColorTokens::web_light()
            .roles()
            .position(|(role, _)| role == name)
            .unwrap_or_else(|| panic!("no role named {name}"));
        derived_slots(theme)[role].map(|index| SLOT_STEPS[index])
    }

    #[test]
    fn the_slots_of_a_ramp_run_from_its_darkest_step_to_its_lightest() {
        let ramp = Brand::Blue.ramp();
        let colours = slots(&ramp);
        assert_eq!(colours[0], ramp.slot_10);
        assert_eq!(colours[7], ramp.slot_80);
        assert_eq!(colours[15], ramp.slot_160);
        assert!(colours.windows(2).all(|pair| pair[0].l < pair[1].l));
    }

    #[test]
    fn light_and_dark_derive_the_same_49_roles_from_different_slots() {
        let light = derived_slots(&FluentTheme::light());
        let dark = derived_slots(&FluentTheme::dark());
        assert_eq!(light.iter().flatten().count(), 49);
        assert_eq!(dark.iter().flatten().count(), 49);
        let same_roles = light
            .iter()
            .zip(&dark)
            .all(|(light, dark)| light.is_some() == dark.is_some());
        assert!(same_roles);
        // The published pairings the generator documents on each field.
        assert_eq!(
            slot_of(&FluentTheme::light(), "colorBrandBackground"),
            Some(80)
        );
        assert_eq!(
            slot_of(&FluentTheme::dark(), "colorBrandBackground"),
            Some(70)
        );
        assert_eq!(
            slot_of(&FluentTheme::light(), "colorBrandBackground2"),
            Some(160)
        );
        assert_eq!(
            slot_of(&FluentTheme::dark(), "colorBrandBackground2"),
            Some(20)
        );
        assert_eq!(
            slot_of(&FluentTheme::light(), "colorNeutralBackground1"),
            None
        );
    }

    #[test]
    fn the_derivation_is_the_same_whichever_ramp_is_active() {
        let web = derived_slots(&FluentTheme::light());
        for brand in Brand::ALL {
            let theme = FluentTheme::light().with_brand(brand.ramp());
            assert_eq!(derived_slots(&theme), web, "{brand:?}");
        }
    }

    #[test]
    fn high_contrast_derives_nothing_from_the_ramp() {
        let derived = derived_slots(&FluentTheme::high_contrast());
        assert_eq!(derived.len(), ColorTokens::web_light().roles().len());
        assert!(derived.iter().all(Option::is_none));
    }
}
