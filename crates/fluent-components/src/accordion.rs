//! Accordion and AccordionItem: headers that each open and close the content
//! below them.

use std::rc::Rc;

use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::base::{
    AccordionHeader, AccordionPanel, AccordionTrigger, Easing, LayoutDirection,
    LogicalStyledExt as _, StyledExt as _, TestSupportExt as _, Transition, transition,
};
use gpui_kit::{
    AnyElement, App, ElementId, FocusHandle, Hsla, InteractiveElement as _, IntoElement,
    ParentElement, Pixels, RenderOnce, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Window, canvas, div, prelude::FluentBuilder as _, px,
};
use smallvec::SmallVec;

use crate::focus::{focus_outline, is_focus_visible};
use crate::icon::IconSlot;
use crate::raster::{ColorKey, RasterKey, f32_bits, paint_svg_keyed, sized};
use crate::{FluentSize, Icon, Sizable};
use fluent_assets::IconName;
use gpui_kit::{Transformation, radians, svg};

/// The element ids of an accordion item's parts, below the item's own id.
///
/// With `test-support` each part is observed under its id, so a UI test or
/// the reference suite can find the box the part was laid out at. The names
/// the reference measures each under are given with it.
pub mod part {
    /// The heading around the button: `header`.
    pub const HEADER: &str = "fluent-accordion-header";
    /// The button that opens and closes the item: `button`.
    pub const BUTTON: &str = "fluent-accordion-button";
    /// The box of the chevron, or of the glyph given in its place, with the
    /// space beside it: `expandIcon`.
    pub const EXPAND_ICON: &str = "fluent-accordion-expand-icon";
    /// The box of the header's icon, with the space after it: `icon`.
    pub const ICON: &str = "fluent-accordion-icon";
    /// The header's label.
    pub const LABEL: &str = "fluent-accordion-label";
    /// The open item's content: `panel`.
    pub const PANEL: &str = "fluent-accordion-panel";
    /// The keyboard focus ring around the button: `focusIndicator`, the
    /// button's `::after`. Laid out only while it shows.
    pub const FOCUS_INDICATOR: &str = "fluent-accordion-focus-indicator";
}

/// The size of an accordion's headers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum AccordionSize {
    /// 32px headers in 12px text.
    Small,
    /// 44px headers in 14px text.
    #[default]
    Medium,
    /// 44px headers in 16px text.
    Large,
    /// 44px headers in 20px text.
    ExtraLarge,
}

/// Which end of a header the chevron is at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AccordionExpandIconPosition {
    /// Before the label, pointing at it while closed and down while open.
    #[default]
    Start,
    /// At the far end of the header, pointing down while closed and up while
    /// open.
    End,
}

type OpenItemsHandler = Rc<dyn Fn(&[SharedString], &mut Window, &mut App)>;
type ActivateHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// The height of a header's button: Fluent's `minHeight` of 44px, 32px when
/// small, which no token holds. Measured: `parts.button.style.minHeight` of
/// `accordion/<size>/start/block/collapsed/rest`.
const BUTTON_HEIGHT: Pixels = px(44.);
const BUTTON_HEIGHT_SMALL: Pixels = px(32.);

/// A Fluent 2 accordion: headers that each open and close the content below
/// them.
///
/// [`gpui_kit::base`]'s accordion sets the roles and expanded state. This type
/// sets the heading level and owns which items are open, the headers' layout
/// and type, the chevron, and the keyboard focus ring.
///
/// Which items are open is the caller's: [`open_items`](Self::open_items)
/// says, and [`on_open_items_change`](Self::on_open_items_change) is told
/// the open items a header asks for. Unless
/// [`multiple`](Self::multiple), opening one item closes the others; unless
/// [`collapsible`](Self::collapsible), the last open item cannot be closed.
///
/// ```ignore
/// Accordion::new("settings")
///     .item(AccordionItem::new("general", "General").child(general))
///     .item(AccordionItem::new("privacy", "Privacy").child(privacy))
///     .open_items(self.open.clone())
///     .collapsible(true)
///     .on_open_items_change(cx.listener(|this, open: &[SharedString], _, cx| {
///         this.open = open.to_vec();
///         cx.notify();
///     }))
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct Accordion {
    id: ElementId,
    items: Vec<AccordionItem>,
    open_items: Vec<SharedString>,
    multiple: bool,
    collapsible: bool,
    size: Option<AccordionSize>,
    expand_icon_position: AccordionExpandIconPosition,
    expand_icons: Option<(IconName, IconName)>,
    inline: bool,
    heading_level: usize,
    on_open_items_change: Option<OpenItemsHandler>,
    style: StyleRefinement,
}

impl Accordion {
    /// An accordion with no items, all of them closed.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            items: Vec::new(),
            open_items: Vec::new(),
            multiple: false,
            collapsible: false,
            size: None,
            expand_icon_position: AccordionExpandIconPosition::default(),
            expand_icons: None,
            inline: false,
            // Base's default, and the `h3` of the reference's headers.
            heading_level: 3,
            on_open_items_change: None,
            style: StyleRefinement::default(),
        }
    }

    /// Adds an item after the others.
    pub fn item(mut self, item: AccordionItem) -> Self {
        self.items.push(item);
        self
    }

    /// Adds items after the others, in order.
    pub fn items(mut self, items: impl IntoIterator<Item = AccordionItem>) -> Self {
        self.items.extend(items);
        self
    }

    /// Sets the values of the open items.
    pub fn open_items(mut self, values: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.open_items = values.into_iter().map(Into::into).collect();
        self
    }

    /// Lets more than one item be open at once.
    pub fn multiple(mut self, multiple: bool) -> Self {
        self.multiple = multiple;
        self
    }

    /// Lets every item be closed.
    pub fn collapsible(mut self, collapsible: bool) -> Self {
        self.collapsible = collapsible;
        self
    }

    /// Sets the headers' size on Fluent's own four-step scale. [`Sizable`]
    /// sets it by the three common tiers instead.
    pub fn with_accordion_size(mut self, size: AccordionSize) -> Self {
        self.size = Some(size);
        self
    }

    /// Puts the chevron before the label (the default) or at the far end of
    /// the header.
    pub fn with_expand_icon_position(mut self, position: AccordionExpandIconPosition) -> Self {
        self.expand_icon_position = position;
        self
    }

    /// Which end of a header the chevron is at.
    pub fn expand_icon_position(&self) -> AccordionExpandIconPosition {
        self.expand_icon_position
    }

    /// Draws `closed` in place of every header's chevron while its item is
    /// closed, and `open` while it is open: Fluent's `expandIcon` slot, as
    /// its story fills it with a plus and a minus.
    ///
    /// The glyphs are 20px, in the header's colour, at the end
    /// [`with_expand_icon_position`](Self::with_expand_icon_position) says.
    /// Neither is turned: the chevron's turn is the chevron's own. An item
    /// with [`AccordionItem::expand_icons`] of its own keeps those.
    pub fn expand_icons(mut self, closed: IconName, open: IconName) -> Self {
        self.expand_icons = Some((closed, open));
        self
    }

    /// The glyphs drawn in place of the chevron, closed and open, when
    /// [`expand_icons`](Self::expand_icons) gave any.
    pub fn custom_expand_icons(&self) -> Option<(IconName, IconName)> {
        self.expand_icons
    }

    /// Makes each header as wide as its content, where it is otherwise as
    /// wide as the accordion.
    pub fn inline(mut self, inline: bool) -> Self {
        self.inline = inline;
        self
    }

    /// Sets the heading level of each header, counting from 1. Defaults to 3.
    pub fn heading_level(mut self, level: usize) -> Self {
        self.heading_level = level;
        self
    }

    /// Called when a header asks to open or close its item, with the open
    /// items the change would leave: the next value of
    /// [`open_items`](Self::open_items). The accordion does not change it
    /// itself.
    pub fn on_open_items_change(
        mut self,
        handler: impl Fn(&[SharedString], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_items_change = Some(Rc::new(handler));
        self
    }

    /// The values of the open items.
    pub fn open_values(&self) -> &[SharedString] {
        &self.open_items
    }

    /// The open items once the header of `value` is activated: Fluent's
    /// `updateOpenItems`.
    pub fn toggled(&self, value: &SharedString) -> Vec<SharedString> {
        toggled(&self.open_items, value, self.multiple, self.collapsible)
    }
}

fn accordion_size_from_tier(size: FluentSize) -> AccordionSize {
    match size {
        FluentSize::Small => AccordionSize::Small,
        FluentSize::Large => AccordionSize::Large,
        _ => AccordionSize::Medium,
    }
}

/// `Small`, `Medium` and `Large` are the accordion sizes of the same names.
impl Sizable for Accordion {
    fn with_size(self, size: FluentSize) -> Self {
        self.with_accordion_size(accordion_size_from_tier(size))
    }
}

impl Styled for Accordion {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// The open items once the header of `value` is activated.
fn toggled(
    open: &[SharedString],
    value: &SharedString,
    multiple: bool,
    collapsible: bool,
) -> Vec<SharedString> {
    let is_open = open.contains(value);
    if is_open {
        // An open item closes, unless it is the last and closing it is not
        // allowed.
        if !collapsible && open.len() == 1 {
            return open.to_vec();
        }
        return open.iter().filter(|open| *open != value).cloned().collect();
    }
    if multiple {
        let mut open = open.to_vec();
        open.push(value.clone());
        open
    } else {
        vec![value.clone()]
    }
}

/// One item of an [`Accordion`]: a header, and the content it opens.
///
/// The header is the label, with an optional [`icon`](Self::icon) before
/// it; the content is the item's children.
#[derive(IntoElement)]
#[must_use]
pub struct AccordionItem {
    focus_handle: Option<FocusHandle>,
    value: SharedString,
    label: SharedString,
    icon: Option<Icon>,
    expand_icons: Option<(IconName, IconName)>,
    disabled: bool,
    children: SmallVec<[AnyElement; 1]>,
    /// What the accordion decides for every item, set as it renders them.
    context: ItemContext,
}

impl AccordionItem {
    /// An item whose value, the accordion's name for it, is `value`. It is
    /// also the item's element id.
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            focus_handle: None,
            value: value.into(),
            label: label.into(),
            icon: None,
            expand_icons: None,
            disabled: false,
            children: SmallVec::new(),
            context: ItemContext::default(),
        }
    }

    /// Uses a caller-owned handle for the enabled header button.
    pub fn track_focus(mut self, handle: &FocusHandle) -> Self {
        self.focus_handle = Some(handle.clone());
        self
    }

    /// Sets the icon before the label: Fluent's `icon` slot, 20px. It is in
    /// the header's colour, disabled with it, unless it has a colour of its
    /// own.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Draws `closed` in place of this header's chevron while the item is
    /// closed, and `open` while it is open, whatever the accordion's own
    /// [`Accordion::expand_icons`] are.
    pub fn expand_icons(mut self, closed: IconName, open: IconName) -> Self {
        self.expand_icons = Some((closed, open));
        self
    }

    /// The glyphs this item was given in place of its chevron, closed and
    /// open. `None` for an item that takes the accordion's.
    pub fn custom_expand_icons(&self) -> Option<(IconName, IconName)> {
        self.expand_icons
    }

    /// Takes the item's header out of pointer and keyboard use.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// The item's value.
    pub fn value(&self) -> &SharedString {
        &self.value
    }

    /// Whether the item's header is disabled.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }
}

impl ParentElement for AccordionItem {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

/// What an [`Accordion`] tells each of its items.
#[derive(Clone, Default)]
struct ItemContext {
    open: bool,
    size: AccordionSize,
    expand_icon_position: AccordionExpandIconPosition,
    /// The accordion's glyphs in place of the chevron, closed and open.
    expand_icons: Option<(IconName, IconName)>,
    inline: bool,
    heading_level: usize,
    on_activate: Option<ActivateHandler>,
}

impl RenderOnce for Accordion {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let open_items: Rc<[SharedString]> = self.open_items.into();
        let (multiple, collapsible) = (self.multiple, self.collapsible);
        let size = crate::size::resolve_size(
            self.size,
            AccordionSize::default(),
            accordion_size_from_tier,
            cx,
        );
        let items = self.items.into_iter().map(|mut item| {
            let value = item.value.clone();
            let on_activate = self.on_open_items_change.clone().map(|on_change| {
                let open_items = open_items.clone();
                Rc::new(move |window: &mut Window, cx: &mut App| {
                    let next = toggled(&open_items, &value, multiple, collapsible);
                    on_change(&next, window, cx);
                }) as ActivateHandler
            });
            item.context = ItemContext {
                open: open_items.contains(&item.value),
                size,
                expand_icon_position: self.expand_icon_position,
                expand_icons: self.expand_icons,
                inline: self.inline,
                heading_level: self.heading_level,
                on_activate,
            };
            item
        });
        gpui_kit::base::Accordion::new(self.id)
            .flex()
            .flex_col()
            .children(items)
            // Last, so the caller's styles win.
            .refine_style(&self.style)
    }
}

/// A header's type: its size and line height. Fluent sets the button in
/// `body1` and changes the size, and at large and extra large the line
/// height, with the size: the weight stays regular.
fn label_type(size: AccordionSize, theme: &FluentTheme) -> (Pixels, Pixels) {
    let (font, line) = (&theme.font_size, &theme.line_height);
    match size {
        AccordionSize::Small => (font.base_200, line.base_300),
        AccordionSize::Medium => (font.base_300, line.base_300),
        AccordionSize::Large => (font.base_400, line.base_400),
        AccordionSize::ExtraLarge => (font.base_500, line.base_500),
    }
}

impl RenderOnce for AccordionItem {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let context = self.context;
        let open = context.open;
        let disabled = self.disabled;
        let item_id = ElementId::Name(self.value.clone());

        let focus = self
            .focus_handle
            .filter(|_| !disabled)
            .unwrap_or_else(|| {
                window
                    .use_keyed_state((item_id.clone(), "focus"), cx, |_, cx| cx.focus_handle())
                    .read(cx)
                    .clone()
            })
            .tab_stop(!disabled);
        let focus_visible = !disabled && is_focus_visible(&focus, window);
        #[cfg(feature = "dialog")]
        let yields_enter = !disabled && context.on_activate.is_none();

        // Fluent's `transition: transform 200ms ease-out` on the chevron.
        // 200ms is `durationNormal`; `ease-out` is the CSS keyword, which no
        // curve token holds.
        let rtl = LayoutDirection::global(cx).is_rtl();
        let theme = cx.fluent();
        let rotation_transition = Transition::new(theme.duration.normal).easing(Easing::EaseOut);
        let rotation = transition(
            (item_id.clone(), "chevron"),
            chevron_rotation(context.expand_icon_position, open, rtl),
            rotation_transition,
            window,
            cx,
        );

        let theme = cx.fluent();
        let color = if disabled {
            theme.colors.neutral_foreground_disabled
        } else {
            theme.colors.neutral_foreground_1
        };
        let (font_size, line_height) = label_type(context.size, theme);
        let spacing = &theme.spacing.horizontal;
        let end = context.expand_icon_position == AccordionExpandIconPosition::End;
        let has_icon = self.icon.is_some();
        let inline = context.inline;
        // The glyphs' slots: 20px, `fontSizeBase500`, with `spacingHorizontalS`
        // towards the label.
        let icon_slot = IconSlot::beside_text(
            theme.font_size.base_500,
            match context.size {
                AccordionSize::Small => FluentSize::Small,
                _ => FluentSize::Medium,
            },
            cx,
        );
        let glyph_edge = icon_slot.edge();
        let gap = spacing.s;
        // A glyph given in the chevron's place is the one for the item's
        // state, drawn as it is: Fluent's `expandIcon` slot replaces the
        // chevron and its turn with it. The item's own pair wins.
        let custom_glyph = expand_glyph(self.expand_icons, context.expand_icons, open);

        let expand_icon = || {
            div()
                .id(part::EXPAND_ICON)
                .test_support()
                .flex_row_dir(cx)
                .flex_none()
                .items_center()
                .h(glyph_edge)
                .map(|this| {
                    if end && !inline {
                        // Fluent's `flex: 1 1 0%` with the chevron at the end:
                        // the rest of the button.
                        this.flex_grow(1.)
                            .flex_shrink(1.)
                            .flex_basis(px(0.))
                            .justify_flex_end()
                            .ps(gap, cx)
                    } else if end {
                        // In an inline header, whose width is its content's, the
                        // `0%` basis is a percentage of nothing, and the box is
                        // as wide as the chevron and its space.
                        this.ps(gap, cx)
                    } else {
                        this.pe(gap, cx)
                    }
                })
                .child(
                    div()
                        .relative()
                        .flex_none()
                        .size(glyph_edge)
                        .child(match custom_glyph {
                            Some(glyph) => raster_glyph(glyph, color).into_any_element(),
                            // The bundled `chevron-right` is Fluent's
                            // `ChevronRightRegular`, the 20px design, turned as
                            // the item opens. It is drawn as GPUI's mono sprite:
                            // rasterised from its path instead, its 1px diagonal
                            // is a fifth lighter than the reference's, white on
                            // grey.
                            None => svg()
                                .path(IconName::ChevronRight.path())
                                .size_full()
                                .text_color(color)
                                .with_transformation(Transformation::rotate(radians(
                                    rotation.to_radians(),
                                )))
                                .into_any_element(),
                        }),
                )
        };

        let icon = self.icon.map(|icon| {
            div()
                .id(part::ICON)
                .test_support()
                .flex()
                .flex_none()
                .items_center()
                .h(glyph_edge)
                .pe(gap, cx)
                .child(icon.into_svg(icon_slot, color).id("glyph").test_support())
        });

        // The label is drawn as text, which makes no node of its own, so the
        // button that holds it is named by it.
        let name = self.label.clone();
        let label = div()
            .id(part::LABEL)
            .test_support()
            .flex_none()
            .child(self.label);

        let button_height = match context.size {
            AccordionSize::Small => BUTTON_HEIGHT_SMALL,
            _ => BUTTON_HEIGHT,
        };
        let on_activate = context.on_activate.clone();
        let trigger = AccordionTrigger::new(part::BUTTON)
            .open(open)
            .disabled(disabled)
            .aria_label(name)
            .when_some(on_activate.filter(|_| !disabled), |this, on_activate| {
                let activate = on_activate.clone();
                let handle = focus.clone();
                crate::expand::on_change(this, open, move |window, cx| {
                    handle.focus(window, cx);
                    activate(window, cx);
                })
                .on_change(move |_, _, window, cx| {
                    // The header handles the click: it does not also reach a
                    // clickable element the accordion is in.
                    cx.stop_propagation();
                    on_activate(window, cx)
                })
            })
            .track_focus(&focus);
        #[cfg(feature = "dialog")]
        let trigger = trigger.when(yields_enter, |this| {
            this.on_key_down(crate::dialog::yield_default_action_for(focus.clone()))
        });
        let trigger = trigger
            .relative()
            .flex_row_dir(cx)
            .items_center()
            .min_h(button_height)
            .when(!context.inline, |this| this.w_full())
            // Fluent's `padding: 0 M 0 MNudge`; at the end, `MNudge` on the
            // right too, and `M` on the left when there is no icon.
            .ps(
                if end && !has_icon {
                    spacing.m
                } else {
                    spacing.m_nudge
                },
                cx,
            )
            .pe(if end { spacing.m_nudge } else { spacing.m }, cx)
            .text_size(font_size)
            .line_height(line_height)
            .font_weight(theme.font_weight.regular)
            .text_color(color)
            .when(!end, |this| this.child(expand_icon()))
            .children(icon)
            .child(label)
            .when(end, |this| this.child(expand_icon()))
            .when(focus_visible, |this| {
                this.child(
                    focus_outline(theme, window)
                        .id(part::FOCUS_INDICATOR)
                        .test_support(),
                )
            });

        let header = AccordionHeader::new(trigger)
            .id(part::HEADER)
            // Base passes the level on as it is, and AccessKit counts from 0.
            .level(context.heading_level.saturating_sub(1))
            .rounded(theme.radius.medium)
            .text_color(color)
            .when(context.inline && !rtl, |this| this.self_start())
            .when(context.inline && rtl, |this| this.self_end());

        let panel = AccordionPanel::new()
            .id(part::PANEL)
            .open(open)
            .mx(spacing.m)
            .when(rtl, |this| this.text_right())
            .text_size(theme.font_size.base_300)
            .line_height(theme.line_height.base_300)
            .font_weight(theme.font_weight.regular)
            .text_color(theme.colors.neutral_foreground_1)
            .children(self.children);

        // Base's item has no identity; this box gives the item its value as
        // its id, so that each item's parts are found inside it.
        div().id(item_id).test_support().flex().flex_col().child(
            gpui_kit::base::AccordionItem::new()
                .open(open)
                .disabled(disabled)
                .header(header)
                .panel(panel)
                .flex()
                .flex_col(),
        )
    }
}

/// Which way the chevron points, as a turn of `ChevronRightRegular` in
/// degrees: Fluent's `expandIconRotation`. At the start it points at the
/// label while closed and down while open; at the end down while closed and
/// up while open.
fn chevron_rotation(position: AccordionExpandIconPosition, open: bool, rtl: bool) -> f32 {
    match (position, open, rtl) {
        (AccordionExpandIconPosition::Start, false, false) => 0.,
        (AccordionExpandIconPosition::Start, false, true) => 180.,
        (AccordionExpandIconPosition::Start, true, _) => 90.,
        (AccordionExpandIconPosition::End, false, _) => 90.,
        (AccordionExpandIconPosition::End, true, _) => -90.,
    }
}

/// A bundled glyph rasterised from its document and painted as an image in
/// `color`, filling its box.
///
/// A glyph in the chevron's place is not drawn with `svg()`, as the chevron
/// is. GPUI paints an `svg()` as a mono sprite, whose shader on Linux corrects
/// its coverage for contrast (gpui-pre-wgpu 0.3.16 `src/shaders.wgsl:1402`).
/// The story's minus is a bar a pixel and a half thick, so no pixel of it is
/// covered whole, and white on a dark fill the correction draws it a tenth
/// heavier than the reference: 226 of 255 where the reference has 202
/// (`accordion/expand-icon/start/expanded/rest`, dark). Rasterised, it is
/// the reference's.
fn raster_glyph(glyph: IconName, color: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, cx| {
            let scale = window.scale_factor();
            let origin = window.pixel_snap_point(bounds.origin);
            let edge = (f32::from(bounds.size.width) * scale).round();
            let key = RasterKey::AssetGlyph {
                path: glyph.path(),
                edge: f32_bits(edge),
                color: ColorKey::from_hsla(color),
            };
            paint_svg_keyed(
                key,
                f32::from(origin.x) * scale,
                f32::from(origin.y) * scale,
                edge,
                edge,
                scale,
                |cx| {
                    // No such asset, or one that is not text: the box is left
                    // empty.
                    let bytes = cx.asset_source().load(&glyph.path()).ok().flatten()?;
                    let document = String::from_utf8(bytes.into_owned()).ok()?;
                    Some(sized(&document, edge, color))
                },
                window,
                cx,
            );
        },
    )
    .size_full()
}

/// The glyph drawn in place of an item's chevron: of the item's own pair,
/// or else the accordion's, the one for whether the item is open. `None`
/// where neither gave a pair, and the chevron is drawn.
fn expand_glyph(
    item: Option<(IconName, IconName)>,
    accordion: Option<(IconName, IconName)>,
    open: bool,
) -> Option<IconName> {
    let (closed, opened) = item.or(accordion)?;
    Some(if open { opened } else { closed })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_glyph_in_the_chevron_s_place_follows_the_item_s_state() {
        let plus_minus = Some((IconName::AddFilled, IconName::SubtractFilled));
        assert_eq!(expand_glyph(None, None, false), None);
        assert_eq!(expand_glyph(None, None, true), None);
        assert_eq!(
            expand_glyph(None, plus_minus, false),
            Some(IconName::AddFilled)
        );
        assert_eq!(
            expand_glyph(None, plus_minus, true),
            Some(IconName::SubtractFilled)
        );
    }

    #[test]
    fn an_item_s_own_pair_wins_over_the_accordion_s() {
        let plus_minus = Some((IconName::AddFilled, IconName::SubtractFilled));
        let arrows = Some((IconName::ChevronDown, IconName::ChevronUp));
        assert_eq!(
            expand_glyph(arrows, plus_minus, false),
            Some(IconName::ChevronDown)
        );
        assert_eq!(
            expand_glyph(arrows, plus_minus, true),
            Some(IconName::ChevronUp)
        );
        assert_eq!(expand_glyph(arrows, None, true), Some(IconName::ChevronUp));
    }
}
