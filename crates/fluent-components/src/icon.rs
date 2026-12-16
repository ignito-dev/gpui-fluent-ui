//! Icon: one glyph of the bundled Fluent System Icons, and where an icon
//! goes beside a label.

use fluent_assets::IconAsset;
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::{
    App, Hsla, IntoElement, Pixels, RenderOnce, SharedString, StyleRefinement, Styled, Svg, Window,
    svg,
};

use crate::pointer::HoverStyle as _;
use crate::{FluentSize, Sizable};

/// Which side of a label a glyph is on.
///
/// The sides are logical: `Before` is where reading starts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum IconPosition {
    /// Before the label. The default.
    #[default]
    Before,
    /// After the label.
    After,
}

/// An icon glyph: a bundled [`IconName`](fluent_assets::IconName), with the
/// opt-in `all-icons` feature any `FluentIcon` of the full set (see
/// [`IconAsset`]), or an application-supplied SVG path via
/// [`Icon::from_path`].
///
/// The glyph is a square whose edge comes from its size tier, painted in the
/// theme's primary foreground unless a colour is set. Inside a control, set the
/// colour from the control's own resolved state so the glyph follows it.
#[derive(Clone, Debug, IntoElement)]
#[must_use]
pub struct Icon {
    /// The asset path, resolved once from the icon it was made from.
    path: SharedString,
    edge: Option<Pixels>,
    tier: FluentSize,
    color: Option<Hsla>,
    style: StyleRefinement,
}

impl Icon {
    /// The glyph `name`, at the medium tier's size.
    pub fn new(name: impl IconAsset) -> Self {
        Self::from_path(name.path())
    }

    /// An icon loaded from an application-supplied SVG asset `path`, at the
    /// medium tier's size.
    ///
    /// Use this for custom application icons not bundled in
    /// [`IconName`](fluent_assets::IconName) or `FluentIcon` (with the opt-in
    /// `all-icons` feature). The application's [`gpui_kit::AssetSource`] must
    /// serve `path` — for example, by implementing a composite `AssetSource`
    /// that serves your own SVGs and delegates fallback lookups to
    /// `gpui_fluent_ui::assets::Assets`.
    pub fn from_path(path: impl Into<SharedString>) -> Self {
        Self {
            path: path.into(),
            edge: None,
            tier: FluentSize::Medium,
            color: None,
            style: StyleRefinement::default(),
        }
    }

    /// Draws the glyph at an exact edge length, overriding the size tier.
    pub fn with_edge(mut self, edge: Pixels) -> Self {
        self.edge = Some(edge);
        self
    }

    /// Paints the glyph in `color`.
    pub fn with_color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    /// The asset path this icon loads.
    pub fn path(&self) -> SharedString {
        self.path.clone()
    }

    /// The edge the glyph is drawn at where `fallback` is the control's own.
    pub(crate) fn edge_or(&self, fallback: Pixels) -> Pixels {
        self.edge.unwrap_or(fallback)
    }

    /// The glyph as a bare element, for a control that has to restyle it
    /// with its own pointer state.
    ///
    /// GPUI paints a glyph in the colour set on the glyph itself, not one
    /// inherited from an ancestor, so a control whose foreground changes on
    /// hover has to put that change on the glyph too. `fallback` is the edge
    /// and colour used where the icon sets none.
    pub(crate) fn into_svg(self, fallback_edge: Pixels, fallback_color: Hsla) -> Svg {
        use gpui_kit::base::StyledExt as _;

        svg()
            .path(self.path)
            .size(self.edge.unwrap_or(fallback_edge))
            .flex_none()
            .text_color(self.color.unwrap_or(fallback_color))
            .refine_style(&self.style)
    }
}

impl Sizable for Icon {
    fn with_size(mut self, size: FluentSize) -> Self {
        self.tier = size;
        self
    }
}

impl Styled for Icon {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl<T: IconAsset> From<T> for Icon {
    fn from(name: T) -> Self {
        Self::new(name)
    }
}

impl RenderOnce for Icon {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let edge = self.tier.icon_size();
        let color = crate::row::ink().unwrap_or(cx.fluent().colors.neutral_foreground_1);
        self.into_svg(edge, color)
    }
}

/// A glyph and the one that takes its place while the pointer is on the
/// control, to be stacked in one box of the glyphs' size that is
/// `relative`.
///
/// Fluent UI React bundles an icon as a regular and a filled drawing in one
/// box (`bundleIcon`) and the control it is in shows one of them: the filled
/// one under the pointer, restyled by `hover_style`. `hovered` is the
/// control's [`Hover`](crate::pointer::Hover) answer. `swapped` is for a
/// control that holds that look without the pointer, as a menu item does
/// while its submenu is open.
///
/// One of the two is hidden, not painted clear, so each keeps a colour of
/// its own.
pub(crate) fn glyph_pair<R, F>(
    regular: R,
    filled: F,
    hovered: bool,
    swapped: bool,
    hover_style: impl FnOnce(StyleRefinement) -> StyleRefinement,
) -> (R, F)
where
    R: Styled,
    F: Styled,
{
    let (regular, filled) = if swapped || hovered {
        (regular.invisible(), filled)
    } else {
        (regular, filled.invisible())
    };
    (
        regular,
        filled
            .absolute()
            .top_0()
            .left_0()
            .hover_on(hovered, hover_style),
    )
}

/// An [`Icon`], for composing inline.
pub fn icon(name: impl IconAsset) -> Icon {
    Icon::new(name)
}
