//! Card: a surface that groups a header, a preview, body content and a
//! footer, and may be clicked or selected.

use std::rc::Rc;

use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use fluent_tokens::TextStyleToken;
use gpui_kit::base::{LayoutDirection, LogicalStyledExt as _, StyledExt as _, TestSupportExt as _};
use gpui_kit::{
    AnyElement, App, Axis, BoxShadow, ClickEvent, ElementId, FocusHandle, Hsla,
    InteractiveElement as _, IntoElement, ParentElement, Pixels, RenderOnce, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Toggled, Window, div,
    prelude::FluentBuilder, transparent_black,
};

use crate::pointer::{GroupPressStyle as _, Hover, HoverStyle as _};
use crate::{FluentSize, Sizable, focus::is_focus_visible, text::named_content};

/// The element ids of a card's parts.
///
/// With `test-support` each part is observed under its id, so a UI test or
/// the reference suite can find the box the part was laid out at. The names
/// are `reference/cases/card.md`'s.
pub mod part {
    /// A [`CardHeader`](super::CardHeader).
    pub const HEADER: &str = "header";
    /// The header's image slot.
    pub const HEADER_IMAGE: &str = "headerImage";
    /// The header's title slot.
    pub const HEADER_TEXT: &str = "headerText";
    /// The header's description slot.
    pub const HEADER_DESCRIPTION: &str = "headerDescription";
    /// The header's action slot.
    pub const HEADER_ACTION: &str = "headerAction";
    /// A [`CardPreview`](super::CardPreview).
    pub const PREVIEW: &str = "preview";
    /// The preview's logo slot.
    pub const PREVIEW_LOGO: &str = "previewLogo";
    /// A [`CardFooter`](super::CardFooter).
    pub const FOOTER: &str = "footer";
    /// The footer's action slot.
    pub const FOOTER_ACTION: &str = "footerAction";
    /// The slot over the card's top-right corner.
    pub const FLOATING_ACTION: &str = "floatingAction";
    /// The stroke over the card's edge, which is also its focus ring.
    pub const STROKE: &str = "stroke";
}

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type SelectionHandler = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// How a card sets itself off from what it is on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CardAppearance {
    /// The default: a raised surface on the page.
    #[default]
    Filled,
    /// A raised surface one step darker, for a card on a white surface.
    FilledAlternative,
    /// No surface, a stroke round the edge.
    Outline,
    /// No surface and no stroke until it is hovered or selected.
    Subtle,
}

/// What a card holds, in order. A card's own parts are kept apart from the
/// rest so the card can place them: a preview runs out to the card's edges,
/// and the last header or footer of a horizontal card takes the room left.
enum Item {
    Preview(CardPreview),
    Header(CardHeader),
    Footer(CardFooter),
    Other(AnyElement),
}

/// A Fluent 2 card: a surface that groups a header, a preview, body content
/// and a footer.
///
/// A plain card is a container with no role of its own. Given
/// [`on_click`](Self::on_click) it is a button; given
/// [`selected`](Self::selected) it is a toggle button that reports the
/// selection it asks for through
/// [`on_selection_change`](Self::on_selection_change). Either way focus,
/// Enter and Space, the accessibility role and the disabled state are Base
/// [`gpui_kit::base::Button`]'s.
///
/// ```ignore
/// Card::new("report")
///     .selected(self.selected)
///     .on_selection_change(cx.listener(|this, selected: &bool, _, cx| {
///         this.selected = *selected;
///         cx.notify();
///     }))
///     .child(
///         CardHeader::new()
///             .header(Text::new("Quarterly report").with_role(TextRole::Body1Strong))
///             .description(Text::new("Updated today").with_role(TextRole::Caption1)),
///     )
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct Card {
    id: ElementId,
    appearance: CardAppearance,
    size: FluentSize,
    axis: Axis,
    disabled: bool,
    selected: Option<bool>,
    on_click: Option<ClickHandler>,
    on_selection_change: Option<SelectionHandler>,
    focus_handle: Option<FocusHandle>,
    tab_index: isize,
    tab_stop: bool,
    accessibility_label: Option<SharedString>,
    floating_action: Option<AnyElement>,
    items: Vec<Item>,
    style: StyleRefinement,
}

impl Card {
    /// A card whose content runs in a column, with no role until it is
    /// given [`on_click`](Self::on_click) or [`selected`](Self::selected).
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            appearance: CardAppearance::default(),
            size: FluentSize::default(),
            axis: Axis::Vertical,
            disabled: false,
            selected: None,
            on_click: None,
            on_selection_change: None,
            focus_handle: None,
            tab_index: 0,
            tab_stop: true,
            accessibility_label: None,
            floating_action: None,
            items: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// Sets the appearance.
    pub fn with_appearance(mut self, appearance: CardAppearance) -> Self {
        self.appearance = appearance;
        self
    }

    /// Sets which way the card's content runs: `Axis::Vertical` (the
    /// default) in a column, or `Axis::Horizontal` in a row, centred across
    /// it.
    pub fn axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }

    /// Lays the content out in a row: `axis(Axis::Horizontal)`.
    pub fn horizontal(self) -> Self {
        self.axis(Axis::Horizontal)
    }

    /// Whether the content runs in a column, as it does unless told
    /// otherwise.
    pub fn is_vertical(&self) -> bool {
        self.axis == Axis::Vertical
    }

    /// Takes an interactive card out of pointer and keyboard use.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether the card is disabled.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// Makes the card selectable, showing it selected or not. The card does
    /// not change this itself: apply what
    /// [`on_selection_change`](Self::on_selection_change) asks for.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = Some(selected);
        self
    }

    /// Whether the card is selectable and selected.
    pub fn is_selected(&self) -> bool {
        self.selected == Some(true)
    }

    /// Sets the handler that receives the selection a click, Enter or Space
    /// asks for: the opposite of the current one. Only a card given
    /// [`selected`](Self::selected) is selectable.
    pub fn on_selection_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_selection_change = Some(Rc::new(handler));
        self
    }

    /// Makes the card a button that runs `handler` when activated.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// Uses a caller-owned focus handle for an interactive card.
    pub fn track_focus(mut self, handle: &FocusHandle) -> Self {
        self.focus_handle = Some(handle.clone());
        self
    }

    /// Sets an interactive card's place in the window's tab order. The
    /// default is `0`.
    pub fn tab_index(mut self, tab_index: isize) -> Self {
        self.tab_index = tab_index;
        self
    }

    /// Sets whether Tab stops at an interactive card. It does unless told
    /// not to; it can still be focused by a click.
    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.tab_stop = tab_stop;
        self
    }

    /// Sets the name an interactive card is exposed under.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Puts an element over the card's top-right corner, outside the flow
    /// of its content: a visible selection checkbox, or a menu button.
    pub fn floating_action(mut self, element: impl IntoElement) -> Self {
        self.floating_action = Some(element.into_any_element());
        self
    }

    /// Adds a preview at this point of the card's content. A preview at the
    /// start or end of the card runs out to its edges.
    pub fn preview(mut self, preview: CardPreview) -> Self {
        self.items.push(Item::Preview(preview));
        self
    }

    /// Adds a header at this point of the card's content. The last item of
    /// a horizontal card, when it is a header, takes the room left in the
    /// row.
    pub fn header(mut self, header: CardHeader) -> Self {
        self.items.push(Item::Header(header));
        self
    }

    /// Adds a footer at this point of the card's content. The last item of
    /// a horizontal card, when it is a footer, takes the room left in the
    /// row.
    pub fn footer(mut self, footer: CardFooter) -> Self {
        self.items.push(Item::Footer(footer));
        self
    }

    fn is_interactive(&self) -> bool {
        self.on_click.is_some() || self.selected.is_some()
    }
}

impl ParentElement for Card {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.items.extend(elements.into_iter().map(Item::Other));
    }
}

impl Sizable for Card {
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = size;
        self
    }
}

impl Styled for Card {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// A card's geometry at one size.
struct Metrics {
    padding: Pixels,
    gap: Pixels,
    radius: Pixels,
}

impl Metrics {
    fn new(size: FluentSize, theme: &FluentTheme) -> Self {
        let h = &theme.spacing.horizontal;
        let r = &theme.radius;
        match size {
            FluentSize::Small => Self {
                padding: h.s,
                gap: h.s,
                radius: r.small,
            },
            FluentSize::Medium => Self {
                padding: h.m,
                gap: h.m,
                radius: r.medium,
            },
            FluentSize::Large => Self {
                padding: h.l,
                gap: h.l,
                radius: r.large,
            },
        }
    }
}

/// What a card paints in one state.
#[derive(Clone)]
struct Facet {
    background: Hsla,
    foreground: Hsla,
    stroke: Hsla,
    shadow: Vec<BoxShadow>,
}

/// Every state of one card.
struct Palette {
    rest: Facet,
    hover: Facet,
    pressed: Facet,
}

impl Palette {
    fn new(
        appearance: CardAppearance,
        selected: bool,
        disabled: bool,
        theme: &FluentTheme,
    ) -> Self {
        let c = &theme.colors;
        let s = &theme.shadows;
        let raised = matches!(
            appearance,
            CardAppearance::Filled | CardAppearance::FilledAlternative
        );
        if disabled {
            // A disabled card keeps no surface only if it never had one to
            // begin with, as an outline card.
            let outline = appearance == CardAppearance::Outline;
            let facet = Facet {
                background: if outline {
                    c.transparent_background
                } else {
                    c.neutral_background_disabled
                },
                foreground: c.neutral_foreground_disabled,
                stroke: c.neutral_stroke_disabled,
                shadow: if outline {
                    Vec::new()
                } else {
                    s.shadow_2.clone()
                },
            };
            return Self {
                rest: facet.clone(),
                hover: facet.clone(),
                pressed: facet,
            };
        }

        // The surface at rest, hovered, pressed and selected.
        let (rest, hover, pressed, chosen) = match appearance {
            CardAppearance::Filled => (
                c.neutral_background_1,
                c.neutral_background_1_hover,
                c.neutral_background_1_pressed,
                c.neutral_background_1_selected,
            ),
            CardAppearance::FilledAlternative => (
                c.neutral_background_2,
                c.neutral_background_2_hover,
                c.neutral_background_2_pressed,
                c.neutral_background_2_selected,
            ),
            CardAppearance::Outline => (
                c.transparent_background,
                c.transparent_background_hover,
                c.transparent_background_pressed,
                c.transparent_background_selected,
            ),
            CardAppearance::Subtle => (
                c.subtle_background,
                c.subtle_background_hover,
                c.subtle_background_pressed,
                c.subtle_background_selected,
            ),
        };
        // Selection outlasts hover, and pressing shows through it.
        let (rest, hover) = if selected {
            (chosen, chosen)
        } else {
            (rest, hover)
        };

        // An outline card's stroke follows the pointer; any other card's is
        // the selection's, or the role that is only visible in high contrast.
        let stroke = if selected {
            c.neutral_stroke_1_selected
        } else if appearance == CardAppearance::Outline {
            c.neutral_stroke_1
        } else {
            c.transparent_stroke
        };
        let (stroke_hover, stroke_pressed) = if appearance == CardAppearance::Outline {
            (c.neutral_stroke_1_hover, c.neutral_stroke_1_pressed)
        } else {
            (stroke, stroke)
        };

        // A raised card lifts under the pointer.
        let (shadow, lifted) = if raised {
            (s.shadow_4.clone(), s.shadow_8.clone())
        } else {
            (Vec::new(), Vec::new())
        };

        Self {
            rest: Facet {
                background: rest,
                foreground: if theme.appearance.is_high_contrast()
                    && rest == c.subtle_background_selected
                {
                    c.neutral_foreground_1_selected
                } else {
                    c.neutral_foreground_1
                },
                stroke: visible_stroke(stroke, rest),
                shadow,
            },
            hover: Facet {
                background: hover,
                foreground: c.neutral_foreground_1_hover,
                stroke: visible_stroke(stroke_hover, hover),
                shadow: lifted.clone(),
            },
            pressed: Facet {
                background: pressed,
                foreground: c.neutral_foreground_1_pressed,
                stroke: visible_stroke(stroke_pressed, pressed),
                shadow: lifted,
            },
        }
    }
}

/// A stroke as it is drawn over a surface of `background`: not at all when it
/// is the surface's own colour, as a high contrast selected card's is.
///
/// Such a stroke shows only along a rounded corner, where it would be drawn
/// a second time: GPUI paints a box's background and its border as two
/// quads (`Style::paint`, gpui-pre 0.3.16 `src/style.rs:730` and `:748`),
/// each anti-aliased on its own, so the corner's edge pixels would be filled
/// twice over and the corner come out squarer than Fluent's.
fn visible_stroke(stroke: Hsla, background: Hsla) -> Hsla {
    if stroke == background {
        transparent_black()
    } else {
        stroke
    }
}

/// The group a card's stroke follows its press through. The pointer's place
/// is the card's one [`Hover`] answer.
const CARD_GROUP: &str = "fluent-card";

impl RenderOnce for Card {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let interactive = self.is_interactive();
        let enabled = interactive && !self.disabled;
        let selected = self.is_selected();

        // An interactive card is a Base button; its handle is resolved here,
        // the way Base would, so the card can tell when it has keyboard focus
        // and draw its ring.
        let focus_handle = interactive.then(|| {
            self.focus_handle.clone().unwrap_or_else(|| {
                window
                    .use_keyed_state(self.id.clone(), cx, |_, cx| cx.focus_handle())
                    .read(cx)
                    .clone()
            })
        });
        let theme = cx.fluent();
        let metrics = Metrics::new(self.size, theme);
        let palette = Palette::new(self.appearance, selected, self.disabled, theme);
        let pointer = interactive.then(|| Hover::of(self.id.clone(), window));
        let hovered = enabled && pointer.as_ref().is_some_and(Hover::is_on);
        let focus_visible = enabled
            && focus_handle
                .as_ref()
                .is_some_and(|handle| is_focus_visible(handle, window));

        // Fluent's stroke lies inside the card's box and takes no room from
        // its content, and the focus ring is the same stroke thicker and in
        // the focus colour.
        let ink = crate::row::selection::RowInk::new(
            theme,
            [&palette.rest, &palette.hover, &palette.pressed]
                .map(|state| (state.background, state.foreground)),
        );
        let stroke_for = |state: &Facet| {
            if !focus_visible {
                state.stroke
            } else if theme.appearance.is_high_contrast()
                && state.background == theme.colors.subtle_background_selected
            {
                state.foreground
            } else {
                visible_stroke(theme.colors.stroke_focus_2, palette.rest.background)
            }
        };
        let stroke_width = if focus_visible {
            theme.stroke.thick
        } else {
            theme.stroke.thin
        };

        // Fluent draws the stroke as an overlay, its `::after`, so that it
        // lies over a preview that runs out to the card's edges.
        let (rest_stroke, hover_stroke, pressed_stroke) = (
            stroke_for(&palette.rest),
            stroke_for(&palette.hover),
            stroke_for(&palette.pressed),
        );
        let stroke = div()
            .id(part::STROKE)
            .absolute()
            .top_0()
            .right_0()
            .bottom_0()
            .left_0()
            .rounded(metrics.radius)
            .border(stroke_width)
            .border_color(if hovered { hover_stroke } else { rest_stroke })
            .when(enabled, |overlay| {
                overlay.group_pressed(CARD_GROUP, move |style| style.border_color(pressed_stroke))
            });

        // A preview at either end of the content runs out over the padding
        // to the card's edges, and takes the card's corners there; GPUI
        // clips a card's content to its rectangle, not its rounded corners.
        let count = self.items.len();
        let horizontal = !self.is_vertical();
        let items = self.items.into_iter().enumerate().map(|(index, item)| {
            // A preview owns its image surface. Other slots draw on the card.
            let on_card = !matches!(&item, Item::Preview(_));
            let element = match item {
                Item::Preview(preview) => preview
                    .placed(Placement {
                        first: index == 0,
                        last: index + 1 == count,
                        horizontal,
                        padding: metrics.padding,
                        radius: metrics.radius,
                    })
                    .into_any_element(),
                // Fluent grows the last header or footer of a horizontal
                // card, by `:last-of-type`.
                Item::Header(header) => header
                    .grown(horizontal && index + 1 == count)
                    .into_any_element(),
                Item::Footer(footer) => footer
                    .grown(horizontal && index + 1 == count)
                    .into_any_element(),
                Item::Other(element) => element,
            };
            if on_card {
                crate::row::content(element, ink)
            } else {
                element
            }
        });

        // Fluent sets a floating action 4px in from the card's top-right
        // corner at every size.
        let floating_action = self.floating_action.map(|action| {
            div()
                .id(part::FLOATING_ACTION)
                .test_support()
                .absolute()
                .top(theme.spacing.vertical.xs)
                .inset_e(theme.spacing.horizontal.xs, cx)
                .child(crate::row::content(action, ink))
        });

        let body = theme.typography.body_1;
        let rest = palette.rest.clone();
        // Fluent's card root, for a plain div and Base's button alike. Base's
        // button centres its content and sets a line height of one font size;
        // a card is a column or a row of whole parts at Fluent's body line
        // height.
        fn layout<E: Styled + ParentElement + FluentBuilder>(
            card: E,
            horizontal: bool,
            metrics: &Metrics,
            rest: &Facet,
            body: TextStyleToken,
            theme: &FluentTheme,
            cx: &App,
        ) -> E {
            card.relative()
                .when(horizontal, |card| {
                    card.flex_row_dir(cx).items_center().justify_flex_start()
                })
                .when(!horizontal, |card| {
                    card.flex().flex_col().items_stretch().justify_start()
                })
                .gap(metrics.gap)
                .p(metrics.padding)
                .rounded(metrics.radius)
                .overflow_hidden()
                .bg(rest.background)
                .shadow(rest.shadow.clone())
                .text_color(rest.foreground)
                .text_size(body.size)
                .line_height(body.line_height)
                .font_weight(body.weight)
                .font_family(theme.font_family.clone())
                .font_features(theme.font_features.clone())
        }

        if !interactive {
            return layout(div(), horizontal, &metrics, &rest, body, theme, cx)
                .id(self.id)
                .test_support()
                .children(items)
                .children(floating_action)
                .child(stroke)
                .refine_style(&self.style)
                .into_any_element();
        }

        // A card that is a button and has a name is that name to a screen
        // reader, and the text in it is not read again. With no name it is
        // named by the text it holds (`accesskit_consumer` 0.39.3
        // `src/node.rs:731-746`), which is then left in the tree.
        let named = self.accessibility_label.is_some();
        let items = items.map(move |item| match named {
            true => named_content(item).into_any_element(),
            false => item,
        });
        let (hover, pressed) = (palette.hover, palette.pressed);
        let on_click = self.on_click;
        let on_selection_change = self.on_selection_change;
        let selectable = self.selected.is_some();
        let card = gpui_kit::base::Button::new(self.id)
            .disabled(self.disabled)
            // Base draws `selected` and announces nothing for it: a
            // selectable card is a toggle, announced as on or off.
            .when(selectable, |card| {
                card.selected(selected).aria_toggled(if selected {
                    Toggled::True
                } else {
                    Toggled::False
                })
            })
            .when_some(focus_handle.as_ref(), |card, handle| {
                card.track_focus(handle)
            })
            .tab_index(self.tab_index)
            .tab_stop(self.tab_stop)
            .group(CARD_GROUP)
            .cursor_pointer()
            .when(self.disabled, |card| card.cursor_not_allowed())
            .active(move |style| {
                style
                    .bg(pressed.background)
                    .text_color(pressed.foreground)
                    .shadow(pressed.shadow)
            })
            .when_some(self.accessibility_label, |card, label| {
                card.accessibility_label(label)
            })
            .on_click(move |event, window, cx| {
                // The card handles the click: it does not also reach a
                // clickable row or card the card is in.
                cx.stop_propagation();
                if let Some(handler) = on_click.as_ref() {
                    handler(event, window, cx);
                }
                if selectable && let Some(handler) = on_selection_change.as_ref() {
                    handler(&!selected, window, cx);
                }
            });
        let card = layout(card, horizontal, &metrics, &rest, body, theme, cx)
            // After the rest look `layout` gives it, and before the caller's
            // styles.
            .hover_on(hovered, move |style| {
                style
                    .bg(hover.background)
                    .text_color(hover.foreground)
                    .shadow(hover.shadow)
            })
            .children(items)
            .children(floating_action)
            .child(stroke)
            .refine_style(&self.style);
        match pointer {
            Some(pointer) => pointer.track(card).into_any_element(),
            None => card.into_any_element(),
        }
    }
}

/// Where the card put a preview.
#[derive(Clone, Copy)]
struct Placement {
    first: bool,
    last: bool,
    horizontal: bool,
    padding: Pixels,
    radius: Pixels,
}

/// A card's media, run out to the card's edges where it starts or ends the
/// card.
#[derive(IntoElement)]
#[must_use]
pub struct CardPreview {
    logo: Option<AnyElement>,
    children: Vec<AnyElement>,
    placement: Option<Placement>,
    style: StyleRefinement,
}

impl CardPreview {
    /// An empty preview.
    pub fn new() -> Self {
        Self {
            logo: None,
            children: Vec::new(),
            placement: None,
            style: StyleRefinement::default(),
        }
    }

    /// Sets a logo over the preview's bottom-left corner.
    pub fn logo(mut self, logo: impl IntoElement) -> Self {
        self.logo = Some(logo.into_any_element());
        self
    }

    fn placed(mut self, placement: Placement) -> Self {
        self.placement = Some(placement);
        self
    }
}

impl Default for CardPreview {
    fn default() -> Self {
        Self::new()
    }
}

impl ParentElement for CardPreview {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for CardPreview {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for CardPreview {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.fluent();
        let inset = theme.spacing.horizontal.m;
        let logo = self.logo.map(|logo| {
            div()
                .id(part::PREVIEW_LOGO)
                .test_support()
                .absolute()
                .inset_s(inset, cx)
                .bottom(theme.spacing.vertical.m)
                .child(logo)
        });
        let preview = div()
            .id(part::PREVIEW)
            .test_support()
            .relative()
            .flex_none()
            .overflow_hidden();
        let preview = match self.placement {
            Some(place) => {
                let edge = -place.padding;
                if place.horizontal {
                    preview
                        .flex_shrink(1.)
                        .my(edge)
                        .when(place.first, |this| {
                            this.ms(edge, cx).rounded_s(place.radius, cx)
                        })
                        .when(place.last, |this| {
                            this.me(edge, cx).rounded_e(place.radius, cx)
                        })
                } else {
                    preview
                        .mx(edge)
                        .when(place.first, |this| {
                            this.mt(edge)
                                .rounded_tl(place.radius)
                                .rounded_tr(place.radius)
                        })
                        .when(place.last, |this| {
                            this.mb(edge)
                                .rounded_bl(place.radius)
                                .rounded_br(place.radius)
                        })
                }
            }
            None => preview,
        };
        preview
            .children(self.children)
            .children(logo)
            .refine_style(&self.style)
    }
}

/// A card's heading: an image, a title over a description, and an action,
/// each optional.
#[derive(IntoElement)]
#[must_use]
pub struct CardHeader {
    image: Option<AnyElement>,
    header: Option<AnyElement>,
    description: Option<AnyElement>,
    action: Option<AnyElement>,
    grow: bool,
    style: StyleRefinement,
}

impl CardHeader {
    /// An empty header.
    pub fn new() -> Self {
        Self {
            image: None,
            header: None,
            description: None,
            action: None,
            grow: false,
            style: StyleRefinement::default(),
        }
    }

    fn grown(mut self, grow: bool) -> Self {
        self.grow = grow;
        self
    }

    /// Sets the image before the text.
    pub fn image(mut self, image: impl IntoElement) -> Self {
        self.image = Some(image.into_any_element());
        self
    }

    /// Sets the title.
    pub fn header(mut self, header: impl IntoElement) -> Self {
        self.header = Some(header.into_any_element());
        self
    }

    /// Sets the line under the title.
    pub fn description(mut self, description: impl IntoElement) -> Self {
        self.description = Some(description.into_any_element());
        self
    }

    /// Sets the action at the end, such as a menu button.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.action = Some(action.into_any_element());
        self
    }
}

impl Default for CardHeader {
    fn default() -> Self {
        Self::new()
    }
}

impl Styled for CardHeader {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for CardHeader {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.fluent();
        // Fluent lays a header out as a grid: the image and the action each
        // span both rows, 12px clear of the text between them.
        let space = theme.spacing.horizontal.m;
        let image = self.image.map(|image| {
            div()
                .id(part::HEADER_IMAGE)
                .test_support()
                .flex()
                .flex_none()
                .me(space, cx)
                .child(image)
        });
        let action = self.action.map(|action| {
            div()
                .id(part::HEADER_ACTION)
                .test_support()
                .flex_none()
                .ms(space, cx)
                .child(action)
        });
        let text = div()
            .flex()
            .flex_col()
            .flex_grow(1.)
            // The image and the action keep their place: a long title gives
            // way.
            .min_w_0()
            .when_some(self.header, |text, header| {
                text.child(
                    div()
                        .id(part::HEADER_TEXT)
                        .test_support()
                        .flex_row_dir(cx)
                        .child(header),
                )
            })
            .when_some(self.description, |text, description| {
                text.child(
                    div()
                        .id(part::HEADER_DESCRIPTION)
                        .test_support()
                        .flex_row_dir(cx)
                        .child(description),
                )
            });
        div()
            .id(part::HEADER)
            .test_support()
            .flex_row_dir(cx)
            .when(self.grow, |header| header.flex_grow(1.).min_w_0())
            .items_center()
            .children(image)
            .child(text)
            .children(action)
            .refine_style(&self.style)
    }
}

/// A row of actions along the bottom of a card, with an optional action
/// pushed to its far end.
#[derive(IntoElement)]
#[must_use]
pub struct CardFooter {
    action: Option<AnyElement>,
    children: Vec<AnyElement>,
    grow: bool,
    style: StyleRefinement,
}

impl CardFooter {
    /// An empty footer.
    pub fn new() -> Self {
        Self {
            action: None,
            children: Vec::new(),
            grow: false,
            style: StyleRefinement::default(),
        }
    }

    fn grown(mut self, grow: bool) -> Self {
        self.grow = grow;
        self
    }

    /// Sets the action at the footer's far end.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.action = Some(action.into_any_element());
        self
    }
}

impl Default for CardFooter {
    fn default() -> Self {
        Self::new()
    }
}

impl ParentElement for CardFooter {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for CardFooter {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for CardFooter {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let rtl = LayoutDirection::global(cx).is_rtl();
        let theme = cx.fluent();
        let action = self.action.map(|action| {
            div()
                .id(part::FOOTER_ACTION)
                .test_support()
                .flex_none()
                .when(rtl, |this| this.mr_auto())
                .when(!rtl, |this| this.ml_auto())
                .child(action)
        });
        div()
            .id(part::FOOTER)
            .test_support()
            .flex_row_dir(cx)
            .flex_none()
            .when(self.grow, |footer| footer.flex_grow(1.))
            .items_center()
            .gap(theme.spacing.horizontal.m)
            .children(self.children)
            .children(action)
            .refine_style(&self.style)
    }
}
