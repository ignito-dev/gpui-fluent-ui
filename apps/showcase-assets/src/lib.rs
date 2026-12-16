//! Sample photographs for the gallery and Planner.
//!
//! Fluent's own examples put a portrait in an avatar and a photograph in a
//! card. This crate carries a small set for the two showcase apps to do the
//! same: twelve [`Portrait`]s, square, for avatars and personas, and eight
//! [`Scene`]s, 16:9, for cards and images. They are embedded in the binary,
//! so nothing is read from disk or fetched at runtime.
//!
//! A name is an image source, so it goes wherever GPUI or a component takes
//! one:
//!
//! ```no_run
//! use gpui_kit::{ObjectFit, Styled as _, StyledImage as _, img, px};
//! use showcase_assets::{Portrait, Scene};
//!
//! // `Avatar::image` and `Persona::image` take `impl Into<ImageSource>`:
//! //     Avatar::new("author").name("Nora Wrenwick").image(Portrait::P01)
//! // and for an avatar of 32 pixels or less, the portrait's small copy:
//! //     Avatar::new("author").name("Nora Wrenwick").image(Portrait::P01.small())
//! // and a card's picture is GPUI's own image element:
//! let picture = img(Scene::ToolWall)
//!     .w_full()
//!     .h(px(180.))
//!     .object_fit(ObjectFit::Cover);
//! ```
//!
//! # These are photographs of real people
//!
//! The portraits show real people, used as sample content under the licence
//! each was published with. Any name an app shows beside one is invented, and
//! nothing here says the person endorses anything. `PHOTOS.md`, beside this
//! crate's manifest, lists every photograph with its source, its photographer
//! and its licence: all of them are CC0 1.0. The crate is not published, and
//! a published crate must not depend on it.
//!
//! # In a picture test
//!
//! GPUI decodes an [`Image`] off the main thread the first time a window
//! draws it, so the first frame has the space and not the picture; an avatar
//! shows the initials beneath until then. The project's headless harness
//! (`fluent-snapshot`) runs pending work and draws again before it takes a
//! picture, so a capture always has the photograph: `tests/drawn.rs` holds
//! that. A test that draws a frame by hand has to do the same: run until
//! parked, then draw once more.

#![warn(missing_docs)]

use std::sync::{Arc, OnceLock};

use gpui_kit::{Image, ImageFormat, ImageSource};

/// Declares a set of photographs: the names, and for each the file under
/// `photos/` and what it shows.
macro_rules! photographs {
    (
        $(#[$set_doc:meta])*
        $set:ident, $count:literal, $folder:literal;
        $($variant:ident => $file:literal, $shows:literal;)+
    ) => {
        $(#[$set_doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum $set {
            $(
                #[doc = $shows]
                #[doc = ""]
                #[doc = concat!("`photos/", $folder, "/", $file, "`.")]
                $variant,
            )+
        }

        impl $set {
            /// Every photograph of the set, in the order of `PHOTOS.md`.
            pub const ALL: [Self; $count] = [$(Self::$variant),+];

            /// The file's path under this crate's `photos/` directory, which
            /// is the name `PHOTOS.md` lists it under.
            pub const fn file_name(self) -> &'static str {
                match self {
                    $(Self::$variant => concat!($folder, "/", $file),)+
                }
            }

            /// What the photograph shows, in a few words: the text for an
            /// image's accessibility label.
            pub const fn description(self) -> &'static str {
                match self {
                    $(Self::$variant => $shows,)+
                }
            }

            /// The photograph as it is embedded: a baseline JPEG with no
            /// metadata.
            pub const fn bytes(self) -> &'static [u8] {
                match self {
                    $(Self::$variant => {
                        include_bytes!(concat!("../photos/", $folder, "/", $file))
                    })+
                }
            }

            /// The photograph as a GPUI image. Every call returns the same
            /// one, so GPUI decodes each photograph once for the whole app.
            pub fn image(self) -> Arc<Image> {
                static IMAGES: [OnceLock<Arc<Image>>; $count] =
                    [const { OnceLock::new() }; $count];
                IMAGES[self as usize]
                    .get_or_init(|| {
                        Arc::new(Image::from_bytes(
                            ImageFormat::Jpeg,
                            self.bytes().to_vec(),
                        ))
                    })
                    .clone()
            }
        }

        impl From<$set> for ImageSource {
            fn from(photograph: $set) -> Self {
                photograph.image().into()
            }
        }
    };
}

photographs! {
    /// A portrait of a person, head and shoulders: 256 by 256 pixels, with
    /// the face in the middle so that an avatar's circle keeps it.
    ///
    /// The people are real and the names an app gives them are not: see the
    /// crate's documentation. The order alternates women and men, so the
    /// first few of [`Portrait::ALL`] are already a varied group.
    Portrait, 12, "portraits";
    P01 => "01.jpg", "A woman with long brown hair in a red top";
    P02 => "02.jpg", "A man with short dark hair in a navy polo shirt";
    P03 => "03.jpg", "An older woman with short white hair and glasses in a mustard roll-neck";
    P04 => "04.jpg", "A young man with dark hair in a white shirt";
    P05 => "05.jpg", "A woman with short dark hair in a peach top";
    P06 => "06.jpg", "An older man with white hair and a white beard in a dark green jumper";
    P07 => "07.jpg", "A woman with long dark hair in a grey dress";
    P08 => "08.jpg", "A man with glasses in a grey jacket, his hand at his chin";
    P09 => "09.jpg", "A woman with long fair hair and glasses in a white blouse";
    P10 => "10.jpg", "A man with a dark beard in a pale green shirt";
    P11 => "11.jpg", "A woman with her dark hair tied back in a black jacket";
    P12 => "12.jpg", "A man with a short beard in a red jumper";
}

impl Portrait {
    /// A portrait's width and its height, in pixels.
    pub const EDGE: u32 = 256;

    /// The width and the height of a portrait's small copy, in pixels.
    pub const SMALL_EDGE: u32 = 64;

    /// The file of the small copy, under this crate's `photos/` directory.
    pub fn small_file_name(self) -> String {
        self.file_name()
            .replacen("portraits/", "portraits-small/", 1)
    }

    /// The small copy as it is embedded: the same picture at
    /// [`Portrait::SMALL_EDGE`], a baseline JPEG with no metadata.
    pub const fn small_bytes(self) -> &'static [u8] {
        macro_rules! small {
            ($($variant:ident => $file:literal,)+) => {
                match self {
                    $(Self::$variant => {
                        include_bytes!(concat!("../photos/portraits-small/", $file))
                    })+
                }
            };
        }
        small! {
            P01 => "01.jpg", P02 => "02.jpg", P03 => "03.jpg", P04 => "04.jpg",
            P05 => "05.jpg", P06 => "06.jpg", P07 => "07.jpg", P08 => "08.jpg",
            P09 => "09.jpg", P10 => "10.jpg", P11 => "11.jpg", P12 => "12.jpg",
        }
    }

    /// The portrait for an avatar of 32 pixels or less: the same picture,
    /// 64 pixels square.
    ///
    /// GPUI draws an image from the pixels it was given and keeps no smaller
    /// copies of it, so the 256 pixel portrait in a 24 pixel avatar is drawn
    /// from one pixel in ten and looks rough. This one is close to the size
    /// it is shown at. Like [`Portrait::image`], every call returns the same
    /// image.
    ///
    /// ```no_run
    /// # use showcase_assets::Portrait;
    /// # use gpui_kit::ImageSource;
    /// let source: ImageSource = Portrait::P01.small().into();
    /// ```
    pub fn small(self) -> Arc<Image> {
        static IMAGES: [OnceLock<Arc<Image>>; 12] = [const { OnceLock::new() }; 12];
        IMAGES[self as usize]
            .get_or_init(|| {
                Arc::new(Image::from_bytes(
                    ImageFormat::Jpeg,
                    self.small_bytes().to_vec(),
                ))
            })
            .clone()
    }
}

photographs! {
    /// A scene for a card, an image or a slide: 1280 by 720 pixels, with no
    /// lettering, no brand and nobody's face in it.
    ///
    /// They suit Planner's sample projects: a tool library, an open studio
    /// weekend, a station garden, a workshop fit-out.
    Scene, 8, "scenes";
    ToolWall => "tool-wall.jpg", "Hand tools hung on a workshop wall";
    PotteryShelves => "pottery-shelves.jpg", "Shelves of pots in a pottery studio";
    RaisedBeds => "raised-beds.jpg", "Raised beds of vegetables in a community garden";
    Glasshouse => "glasshouse.jpg", "A glasshouse under a clear sky";
    SpiritLevel => "spirit-level.jpg", "Two hands holding a spirit level to a floor";
    PaintersTable => "painters-table.jpg", "A palette, brushes and a watercolour on a wooden table";
    Seedlings => "seedlings.jpg", "Seedlings in a tray of soil";
    WindowTable => "window-table.jpg", "A table and chairs in front of tall windows";
}

impl Scene {
    /// A scene's width, in pixels.
    pub const WIDTH: u32 = 1280;
    /// A scene's height, in pixels.
    pub const HEIGHT: u32 = 720;
}
