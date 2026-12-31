//! Icon: one glyph of the bundled Fluent System Icons or of the
//! application's own, and where an icon goes beside a label.

use std::fmt;
use std::sync::Arc;

use fluent_assets::{IconAsset, IconName};
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, Hsla, IntoElement, Pixels, RenderOnce, SharedString, StyleRefinement, Styled, Svg, Window,
    px, svg,
};

use crate::pointer::HoverStyle as _;
use crate::size::is_compact;
use crate::{FluentSize, Sizable};

/// The edge an icon has in a compact application: Fluent draws its icons
/// again at 16px, and pairs them with the 12px text of a small control.
const COMPACT_EDGE: Pixels = px(16.);

/// The sizes Fluent draws its icons at, which end an icon's file name.
const DRAWN_SIZES: [u16; 8] = [10, 12, 16, 20, 24, 28, 32, 48];

/// The square a control keeps for an icon, and how the icon fills it.
///
/// This is the one place that knows how the application's density changes
/// icons. In a compact application, one whose
/// [`control_size`](crate::control_size) is [`FluentSize::Small`], a small
/// control's icons are 16px in place of 20px, and a drawing Fluent made for a
/// smaller size keeps that size, centred in the square. Everywhere else an
/// icon fills the edge its control gives it, which is what a slot made from
/// [`Pixels`] does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct IconSlot {
    edge: Pixels,
    /// The most of the square an icon fills, which is all of it but in a
    /// [`room`](Self::room).
    icon: Pixels,
    /// Set where a smaller drawing keeps its size: what that size is
    /// multiplied by, which is 1 but beside text that has been enlarged.
    drawn: Option<f32>,
}

impl IconSlot {
    /// The slot of a control of `size`, at the size's own
    /// [`icon_size`](FluentSize::icon_size) unless the application is compact.
    pub(crate) fn of(size: FluentSize, cx: &App) -> Self {
        Self::at(size.icon_size(), size, cx)
    }

    /// The slot of a control of `size` that draws its icons at an `edge` of
    /// its own.
    pub(crate) fn at(edge: Pixels, size: FluentSize, cx: &App) -> Self {
        Self::scaled(edge, 1., size, cx)
    }

    /// The slot of a control of `size` whose icons grow with its text: `edge`
    /// is a font size of the theme, which the text scale is already in.
    pub(crate) fn beside_text(edge: Pixels, size: FluentSize, cx: &App) -> Self {
        Self::scaled(edge, cx.fluent().text_scale(), size, cx)
    }

    fn scaled(edge: Pixels, scale: f32, size: FluentSize, cx: &App) -> Self {
        if is_compact(size, cx) {
            let edge = edge.min(COMPACT_EDGE * scale);
            Self {
                edge,
                icon: edge,
                drawn: Some(scale),
            }
        } else {
            edge.into()
        }
    }

    /// The same icon centred in a larger square of `edge`, for a control whose
    /// other parts are laid out by it.
    pub(crate) fn room(self, edge: Pixels) -> Self {
        Self {
            edge: self.edge.max(edge),
            ..self
        }
    }

    /// Whether this is the slot of a small control in a compact application.
    pub(crate) fn is_compact(self) -> bool {
        self.drawn.is_some()
    }

    /// The edge of the square.
    pub(crate) fn edge(self) -> Pixels {
        self.edge
    }
}

impl From<Pixels> for IconSlot {
    fn from(edge: Pixels) -> Self {
        Self {
            edge,
            icon: edge,
            drawn: None,
        }
    }
}

/// The cross a control of `size` closes or clears with: the 12px drawing in a
/// compact application, where a larger one outweighs the text beside it, and
/// `otherwise` everywhere else.
pub(crate) fn dismiss_icon(otherwise: IconName, size: FluentSize, cx: &App) -> IconName {
    if is_compact(size, cx) {
        IconName::Dismiss12
    } else {
        otherwise
    }
}

/// The size Fluent drew the icon at `path` for, which its file name ends
/// with: `icons/checkmark-12-filled.svg`,
/// `fluent-icons/people_team_20_regular.svg`. A name without a size is a
/// 20px drawing, but for the caption buttons', which are 10px.
fn drawn_size(path: &str) -> Pixels {
    let name = path.rsplit('/').next().unwrap_or(path);
    let size = name
        .rsplit(['-', '_', '.'])
        .filter_map(|word| word.parse().ok())
        .find(|size| DRAWN_SIZES.contains(size));
    let unnamed = if name.starts_with("window-") { 10 } else { 20 };
    px(f32::from(size.unwrap_or(unnamed)))
}

/// Where an icon's drawing comes from.
#[derive(Clone, PartialEq, Eq)]
pub(crate) enum IconSource {
    /// A path the application's `AssetSource` serves.
    Asset(SharedString),
    /// An SVG document the application holds.
    Svg(&'static [u8]),
    /// A document given to a control at run time: a breadcrumb item's, which
    /// its overflow menu draws as an icon.
    #[cfg_attr(not(feature = "breadcrumb"), allow(dead_code))]
    Shared(Arc<[u8]>),
}

impl IconSource {
    /// A bare `svg()` element that draws this source. It has no size or
    /// colour yet, and paints nothing until it is given a colour.
    pub(crate) fn svg(&self) -> Svg {
        match self {
            Self::Asset(path) => svg().path(path.clone()),
            // GPUI hashes and copies the bytes on each call.
            Self::Svg(data) => svg().data(data),
            Self::Shared(data) => svg().data(data),
        }
    }
}

// Not derived: that would print every byte of a document.
impl fmt::Debug for IconSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Asset(path) => f.debug_tuple("Asset").field(path).finish(),
            Self::Svg(data) => write!(f, "Svg({} bytes)", data.len()),
            Self::Shared(data) => write!(f, "Shared({} bytes)", data.len()),
        }
    }
}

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

/// An icon glyph: a bundled [`IconName`], with the opt-in `all-icons` feature
/// any `FluentIcon` of the full set (see [`IconAsset`]), or an SVG of the
/// application's own, from its bytes with [`Icon::from_svg`] or from an asset
/// path with [`Icon::from_path`].
///
/// The glyph is a square whose edge comes from its size tier, painted in the
/// theme's primary foreground unless a colour is set. Inside a control, set the
/// colour from the control's own resolved state so the glyph follows it.
///
/// # In a compact application
///
/// Once [`change_control_size`](crate::change_control_size) has set
/// [`FluentSize::Small`], icons follow it in every small control, and so does
/// an icon that is given [`small()`](Sizable::small) itself:
///
/// - an icon is drawn at 16px in place of 20px;
/// - a drawing Fluent made for a smaller size, such as
///   [`IconName::Dismiss12`], keeps that size, centred in the square its
///   control keeps for a 16px one;
/// - an edge set with [`with_edge`](Self::with_edge) always wins.
///
/// An icon with no size of its own that is not in a control stays 20px.
#[derive(Clone, Debug, IntoElement)]
#[must_use]
pub struct Icon {
    /// The drawing, resolved once from the icon it was made from.
    source: IconSource,
    /// Whether the path is one of Fluent's, whose name says what size the
    /// drawing was made for.
    fluent: bool,
    edge: Option<Pixels>,
    tier: FluentSize,
    color: Option<Hsla>,
    style: StyleRefinement,
}

impl Icon {
    /// The glyph `name`, at the medium tier's size.
    pub fn new(name: impl IconAsset) -> Self {
        Self {
            fluent: true,
            ..Self::from_path(name.path())
        }
    }

    /// An icon loaded from an application-supplied SVG asset `path`, at the
    /// medium tier's size.
    ///
    /// Use this for custom application icons not bundled in [`IconName`] or
    /// `FluentIcon` (with the opt-in `all-icons` feature). The application's [`gpui_kit::AssetSource`] must
    /// serve `path` — for example, by implementing a composite `AssetSource`
    /// that serves your own SVGs and delegates fallback lookups to
    /// `gpui_fluent_ui::assets::Assets`.
    ///
    /// The path says nothing about the size the drawing was made for: the icon
    /// always fills the edge its control draws icons at. Set
    /// [`with_edge`](Self::with_edge) for a smaller one, where the control
    /// honours it: a breadcrumb item doesn't, and a table or grid cell only
    /// in a compact application.
    pub fn from_path(path: impl Into<SharedString>) -> Self {
        Self::from_source(IconSource::Asset(path.into()))
    }

    /// An icon drawn from the bytes of an application's own SVG document, at
    /// the medium tier's size. It needs no `AssetSource`.
    ///
    /// ```
    /// use fluent_components::Icon;
    ///
    /// // In an application this is `include_bytes!("send.svg")`.
    /// const SEND: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20">
    /// <path d="M2 2l16 8-16 8 3-8z"/></svg>"#;
    ///
    /// let send = Icon::from_svg(SEND);
    /// # #[cfg(feature = "button")]
    /// let button = fluent_components::Button::new("send").icon(send).label("Send");
    /// ```
    ///
    /// Give this to a control's `icon` builder. A control that shows the icon
    /// colours it in each of its states. An `svg()` element given to `icon_element` keeps
    /// its own colour in most controls, also when they are disabled.
    ///
    /// The glyph is drawn in one colour, from the document's shapes and their
    /// opacity; its own colours are not used. A `Breadcrumb` item is the
    /// exception, as with [`from_path`](Self::from_path): there a colour set
    /// on a shape shows. Draw artwork in several colours with `img`.
    ///
    /// The size is as with [`from_path`](Self::from_path).
    /// [`path`](Self::path) is empty.
    pub fn from_svg(svg: &'static [u8]) -> Self {
        Self::from_source(IconSource::Svg(svg))
    }

    fn from_source(source: IconSource) -> Self {
        Self {
            source,
            fluent: false,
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

    /// [`with_edge`](Self::with_edge), unless the icon has an edge already.
    #[cfg(feature = "emptystate")]
    pub(crate) fn or_edge(mut self, edge: Pixels) -> Self {
        self.edge.get_or_insert(edge);
        self
    }

    /// [`with_color`](Self::with_color), unless the icon has a colour already.
    #[cfg(feature = "emptystate")]
    pub(crate) fn or_color(mut self, color: Hsla) -> Self {
        self.color.get_or_insert(color);
        self
    }

    /// The asset path this icon loads, which is empty for an icon made with
    /// [`from_svg`](Self::from_svg): it loads none.
    pub fn path(&self) -> SharedString {
        match &self.source {
            IconSource::Asset(path) => path.clone(),
            IconSource::Svg(_) | IconSource::Shared(_) => SharedString::default(),
        }
    }

    /// The drawing, for code that stores it or draws it itself.
    pub(crate) fn source(&self) -> &IconSource {
        &self.source
    }

    /// Whether the path is one of Fluent's (`Icon::new`), as opposed to an
    /// application-supplied path (`Icon::from_path`).
    pub(crate) fn is_fluent(&self) -> bool {
        self.fluent
    }

    /// The colour the glyph is painted in where its control's is `fallback`.
    pub(crate) fn color_or(&self, fallback: Hsla) -> Hsla {
        self.color.unwrap_or(fallback)
    }

    /// Keeps an explicit edge within `0..=max`, leaving an unsized icon alone.
    pub(crate) fn cap_edge(mut self, max: Pixels) -> Self {
        if let Some(edge) = &mut self.edge {
            *edge = if edge.as_f32().is_finite() {
                (*edge).clamp(px(0.), max)
            } else {
                px(0.)
            };
        }
        self
    }

    /// Rebuilds a plain icon from a stored source and origin, without any
    /// edge, colour or style refinement of its own.
    pub(crate) fn from_stored(source: IconSource, fluent: bool) -> Self {
        Self {
            fluent,
            ..Self::from_source(source)
        }
    }

    /// The edge of the square the glyph takes up where `slot` is the
    /// control's own.
    pub(crate) fn edge_or(&self, slot: IconSlot) -> Pixels {
        self.edge.unwrap_or(slot.edge)
    }

    /// The edge of the drawing itself in `slot`.
    fn drawn_edge(&self, slot: IconSlot) -> Pixels {
        self.edge
            .unwrap_or_else(|| match (slot.drawn, &self.source) {
                (Some(scale), IconSource::Asset(path)) if self.fluent => {
                    slot.icon.min(drawn_size(path) * scale)
                }
                _ => slot.icon,
            })
    }

    /// The glyph as a bare element, for a control that has to restyle it
    /// with its own pointer state.
    ///
    /// GPUI paints a glyph in the colour set on the glyph itself, not one
    /// inherited from an ancestor, so a control whose foreground changes on
    /// hover has to put that change on the glyph too. `slot` and
    /// `fallback_color` are the square and the colour used where the icon sets
    /// none.
    ///
    /// The element always takes up the whole slot, whatever size the drawing
    /// in it is, so that icons stay in line and a second glyph stays on the
    /// first. A smaller drawing is held in the middle by its margin, so what
    /// it is put in has to be a flex container: in a block one the margin
    /// would collapse.
    pub(crate) fn into_svg(self, slot: impl Into<IconSlot>, fallback_color: Hsla) -> Svg {
        use gpui_kit::base::StyledExt as _;

        let slot = slot.into();
        let edge = self.drawn_edge(slot);
        let margin = (slot.edge - edge) / 2.;
        self.source
            .svg()
            .size(edge)
            .when(self.edge.is_none() && margin > px(0.), |svg| svg.m(margin))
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
        // On its own an icon is as large as its drawing: there is no slot for
        // it to be in the middle of.
        let edge = self.drawn_edge(IconSlot::of(self.tier, cx));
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

#[cfg(test)]
mod tests {
    use fluent_assets::Assets;
    use gpui_kit::AssetSource as _;

    use super::*;

    /// The name of every bundled drawing says what its file does.
    #[test]
    fn a_bundled_icons_path_says_what_size_it_was_drawn_for() {
        for name in IconName::ALL {
            let path = name.path();
            let file = Assets
                .load(&path)
                .expect("the assets are served")
                .expect("the icon is bundled");
            let file = std::str::from_utf8(&file).expect("an SVG is text");
            let width: f32 = file
                .split_once("width=\"")
                .and_then(|(_, rest)| rest.split_once('"'))
                .and_then(|(width, _)| width.parse().ok())
                .expect("the SVG has a width");
            assert_eq!(drawn_size(&path), px(width), "{path}");
        }
    }

    #[test]
    fn a_full_set_path_ends_with_its_size_and_style() {
        for (path, size) in [
            ("fluent-icons/people_team_20_regular.svg", 20.),
            ("fluent-icons/dismiss_12_filled.svg", 12.),
            // A number that is part of the icon's name is not its size.
            ("fluent-icons/number_10_24_regular.svg", 24.),
            ("fluent-icons/clock_12_16_regular.svg", 16.),
        ] {
            assert_eq!(drawn_size(path), px(size), "{path}");
        }
    }
}
