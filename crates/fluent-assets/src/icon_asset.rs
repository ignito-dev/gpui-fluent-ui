//! What an icon element can draw: a bundled [`IconName`], and with the
//! `all-icons` feature any `FluentIcon`.

use gpui_kit::SharedString;

use crate::IconName;

/// Where every icon of the full set is served, under its upstream path:
/// `fluent-icons/people_team_20_regular.svg`.
#[cfg(feature = "all-icons")]
pub(crate) const FULL_SET_DIR: &str = "fluent-icons/";

/// An icon [`crate::Assets`] serves, by the path it serves it at.
///
/// An icon element takes any of them, so that it draws the bundled subset
/// and the full set alike. It is implemented by [`IconName`], and with the
/// `all-icons` feature by `FluentIcon`; it is sealed,
/// so that every path one names is one the asset source carries.
pub trait IconAsset: Copy + sealed::Sealed {
    /// The asset path [`crate::Assets`] serves this icon at.
    fn path(&self) -> SharedString;
}

mod sealed {
    pub trait Sealed {}
}

impl sealed::Sealed for IconName {}

impl IconAsset for IconName {
    fn path(&self) -> SharedString {
        IconName::path(self)
    }
}

#[cfg(feature = "all-icons")]
impl sealed::Sealed for fluent_icons::FluentIcon {}

/// `fluent-icons/` and the icon's upstream path:
/// `fluent-icons/people_team_20_regular.svg`.
#[cfg(feature = "all-icons")]
impl IconAsset for fluent_icons::FluentIcon {
    fn path(&self) -> SharedString {
        format!("{FULL_SET_DIR}{}", self.upstream_path()).into()
    }
}
