//! What is written by hand about a [`BrandRamp`]; the type and the web ramp
//! are generated.

use gpui_kit::Hsla;

use crate::BrandRamp;

impl BrandRamp {
    /// How many steps a ramp has.
    pub const LEN: usize = 16;

    /// The sixteen steps in order, darkest first: slot 10 to slot 160.
    ///
    /// For code that treats the ramp as a sequence: shifting every step's
    /// hue, drawing the ramp, saving it.
    pub fn slots(&self) -> [Hsla; Self::LEN] {
        [
            self.slot_10,
            self.slot_20,
            self.slot_30,
            self.slot_40,
            self.slot_50,
            self.slot_60,
            self.slot_70,
            self.slot_80,
            self.slot_90,
            self.slot_100,
            self.slot_110,
            self.slot_120,
            self.slot_130,
            self.slot_140,
            self.slot_150,
            self.slot_160,
        ]
    }

    /// A ramp of the sixteen `slots`, darkest first: the inverse of
    /// [`BrandRamp::slots`].
    ///
    /// The steps are taken as given. Fluent's brand roles assume they run
    /// from near black at slot 10 to near white at slot 160, with slot 80 the
    /// brand colour itself; a ramp that does not will give roles that lack
    /// contrast.
    pub fn from_slots(slots: [Hsla; Self::LEN]) -> Self {
        let [
            slot_10,
            slot_20,
            slot_30,
            slot_40,
            slot_50,
            slot_60,
            slot_70,
            slot_80,
            slot_90,
            slot_100,
            slot_110,
            slot_120,
            slot_130,
            slot_140,
            slot_150,
            slot_160,
        ] = slots;
        Self {
            slot_10,
            slot_20,
            slot_30,
            slot_40,
            slot_50,
            slot_60,
            slot_70,
            slot_80,
            slot_90,
            slot_100,
            slot_110,
            slot_120,
            slot_130,
            slot_140,
            slot_150,
            slot_160,
        }
    }
}
