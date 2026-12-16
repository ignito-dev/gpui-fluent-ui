//! AvatarGroup: several people as a row of avatars, spread out, stacked or
//! cut into a pie, with the people who do not fit behind an overflow button
//! that lists them in a popover.
//!
//! Fluent splits the people with `partitionAvatarGroupItems`, draws the ones
//! that fit as `AvatarGroupItem`s and puts the rest in an
//! `AvatarGroupPopover`. Here the group does the split itself: it is given
//! every person, as an [`AvatarGroupItem`], and how many to show.
//!
//! The avatars in a row are [`Avatar`]s. The pie's slices are drawn here:
//! Fluent clips each avatar to a slice of the circle and scales two of them
//! to half size, and GPUI clips to rectangles only and scales nothing that
//! is laid out, so each slice paints a disc the size of the whole group
//! under a mask of the slice's rectangle, and what is on it is drawn at the
//! size it would be scaled to. A picture is painted one device row at a
//! time, its whole pixels under a mask and its edge pixels by their cover,
//! and the initials and the person glyph near the circle's edge are cut to
//! the circle one pixel row at a time.

use std::rc::Rc;
use std::sync::Arc;

use fluent_assets::IconName;
use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::base::{LayoutDirection, LogicalStyledExt as _, StyledExt as _, TestSupportExt as _};
use gpui_kit::{
    AnyElement, App, Bounds, ContentMask, Corners, ElementId, Hsla, ImageSource, ImgResourceLoader,
    InteractiveElement as _, IntoElement, ObjectFit, Overflow, ParentElement as _, Pixels, Point,
    RenderImage, RenderOnce, Rgba, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Window, canvas, div, fill, point, prelude::FluentBuilder as _, px,
    size,
};

use crate::pointer::{GroupPressStyle as _, Hover, HoverStyle as _};
use crate::{
    Avatar, AvatarColor, AvatarSize, FluentSize, Icon, Popover, Selectable, Sizable, Tooltip,
    TooltipRelationship,
};

/// The element ids of a group's parts, below the group's own id.
///
/// With `test-support` each part is observed under its id. Each is the name
/// `reference/cases/avatargroup.md` measures the part under; an avatar's own
/// parts (its disc, its picture) are [`crate::avatar::part`]'s, below the
/// item's id.
pub mod part {
    use gpui_kit::SharedString;

    /// The overflow button.
    pub const OVERFLOW: &str = "overflow";
    /// The overflow button's glyph, where it shows one.
    pub const OVERFLOW_ICON: &str = "overflowIcon";
    /// The overflow button's count, where it shows one.
    pub const COUNT: &str = "count";
    /// The ring a stacked avatar, or the stacked overflow button, stands in.
    pub const RING: &str = "ring";
    /// The list of the people who did not fit, on the popover.
    pub const CONTENT: &str = "content";
    /// The avatar of an item, inline or in the list.
    pub const AVATAR: &str = "avatar";
    /// A person's name, beside their avatar in the list.
    pub const LABEL: &str = "label";

    /// The `index`th person shown inline, from 1: the avatar's box, or in
    /// the pie the box Fluent lays the avatar out in before it is clipped.
    pub fn item(index: usize) -> SharedString {
        format!("item{index}").into()
    }

    /// The `index`th slice of the pie, from 1: the part of the circle that
    /// person takes.
    pub fn slice(index: usize) -> SharedString {
        format!("slice{index}").into()
    }

    /// The `index`th row of the list, from 1.
    pub fn row(index: usize) -> SharedString {
        format!("row{index}").into()
    }
}

/// How a group lays its avatars out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AvatarGroupLayout {
    /// In a row with a gap between them: the default.
    #[default]
    Spread,
    /// In a row, each overlapping the one before it, in a ring the colour of
    /// the page.
    Stack,
    /// As slices of one circle: the first person takes the left half and the
    /// next two the right half, or the second the right half where there are
    /// two. Everyone is in the popover, which the whole pie opens.
    Pie,
}

/// What the overflow button shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AvatarGroupIndicator {
    /// How many people it stands for, as `+3`, or `99+` over 99.
    Count,
    /// Three dots.
    Icon,
}

/// One person in a group: their name, and optionally their initials,
/// picture and colour.
///
/// The group makes the avatar: inline at the group's size, in the overflow
/// list at 24px.
#[derive(Clone, Default)]
#[must_use]
pub struct AvatarGroupItem {
    name: Option<SharedString>,
    initials: Option<SharedString>,
    image: Option<ImageSource>,
    color: Option<AvatarColor>,
}

impl AvatarGroupItem {
    /// A person with no name yet: the person glyph.
    pub fn new() -> Self {
        Self::default()
    }

    /// The person's name: it names their avatar, gives its initials and its
    /// colour, and labels them in the overflow list.
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Shows these initials instead of the ones taken from the name.
    pub fn initials(mut self, initials: impl Into<SharedString>) -> Self {
        self.initials = Some(initials.into());
        self
    }

    /// The person's picture, over their initials.
    pub fn image(mut self, source: impl Into<ImageSource>) -> Self {
        self.image = Some(source.into());
        self
    }

    /// Sets the avatar's colour. Without it the colour is Fluent's
    /// `colorful`: one of the thirty named colours, picked by the name.
    pub fn with_color(mut self, color: AvatarColor) -> Self {
        self.color = Some(color);
        self
    }

    /// The person's name, if they have one.
    pub fn person_name(&self) -> Option<&SharedString> {
        self.name.as_ref()
    }

    /// The colour the avatar is drawn in: the one set, or the one Fluent's
    /// `colorful` picks for the name.
    pub fn color(&self) -> AvatarColor {
        self.color
            .unwrap_or_else(|| colorful(self.name.as_deref().unwrap_or("")))
    }

    fn avatar(&self, id: impl Into<ElementId>, size: AvatarSize) -> Avatar {
        Avatar::new(id)
            .with_avatar_size(size)
            .with_color(self.color())
            .when_some(self.name.clone(), Avatar::name)
            .when_some(self.initials.clone(), Avatar::initials)
            .when_some(self.image.clone(), Avatar::image)
    }
}

/// The colour Fluent's `colorful` gives a name: `avatarColors[getHashCode(name)
/// % 30]` (react-avatar `useAvatar.js`), the hash taken over the name's
/// UTF-16 code units as JavaScript takes it.
fn colorful(name: &str) -> AvatarColor {
    const COLORS: [AvatarColor; 30] = [
        AvatarColor::DarkRed,
        AvatarColor::Cranberry,
        AvatarColor::Red,
        AvatarColor::Pumpkin,
        AvatarColor::Peach,
        AvatarColor::Marigold,
        AvatarColor::Gold,
        AvatarColor::Brass,
        AvatarColor::Brown,
        AvatarColor::Forest,
        AvatarColor::Seafoam,
        AvatarColor::DarkGreen,
        AvatarColor::LightTeal,
        AvatarColor::Teal,
        AvatarColor::Steel,
        AvatarColor::Blue,
        AvatarColor::RoyalBlue,
        AvatarColor::Cornflower,
        AvatarColor::Navy,
        AvatarColor::Lavender,
        AvatarColor::Purple,
        AvatarColor::Grape,
        AvatarColor::Lilac,
        AvatarColor::Pink,
        AvatarColor::Magenta,
        AvatarColor::Plum,
        AvatarColor::Beige,
        AvatarColor::Mink,
        AvatarColor::Platinum,
        AvatarColor::Anchor,
    ];
    let units: Vec<u16> = name.encode_utf16().collect();
    let mut hash: i32 = 0;
    for (index, &unit) in units.iter().enumerate().rev() {
        let unit = i32::from(unit);
        let shift = (index % 8) as u32;
        hash ^= (unit << shift).wrapping_add(unit >> (8 - shift));
    }
    COLORS[hash.rem_euclid(30) as usize]
}

type OpenChangeHandler = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// Fluent's default for how many avatars a row shows, the overflow button
/// counted.
const DEFAULT_MAX_INLINE: usize = 5;

/// How many people the pie shows.
const PIE_SLICES: usize = 3;

/// The overflow popover's width, a content-box 220px with Fluent's 8px of
/// padding and 1px border either side.
const SURFACE_WIDTH: f32 = 238.;

/// Its least height: 80px, with the padding and the border.
const SURFACE_MIN_HEIGHT: f32 = 98.;

/// Its greatest height: 220px, with the padding and the border.
const SURFACE_MAX_HEIGHT: f32 = 238.;

/// The size of the avatars in the overflow list.
const OVERFLOW_AVATAR: AvatarSize = AvatarSize::Size24;

/// Fluent's default for the overflow button's tooltip, which also names it.
const DEFAULT_OVERFLOW_LABEL: &str = "View more people.";

/// Fluent's name for the popover surface.
const SURFACE_LABEL: &str = "Overflow";

/// Several people as a row of avatars, or a pie, with an overflow button for
/// those who do not fit.
///
/// ```ignore
/// AvatarGroup::new("reviewers")
///     .with_layout(AvatarGroupLayout::Stack)
///     .items(people.iter().map(|name| AvatarGroupItem::new().name(name)))
///     .accessibility_label("Reviewers")
/// ```
///
/// A row shows at most [`max_inline_items`](Self::max_inline_items) avatars,
/// the overflow button among them: with more people than that, the last
/// ones are shown and the first go in the popover. The pie shows the first
/// three and lists everyone. The overflow button is the group's one tab
/// stop: Enter or Space opens the list, which holds the focus until Escape
/// gives it back.
#[derive(IntoElement)]
#[must_use]
pub struct AvatarGroup {
    id: ElementId,
    layout: AvatarGroupLayout,
    size: AvatarSize,
    items: Vec<AvatarGroupItem>,
    max_inline: usize,
    indicator: Option<AvatarGroupIndicator>,
    count: Option<usize>,
    overflow_label: SharedString,
    tooltip_visible: Option<bool>,
    open: Option<bool>,
    on_open_change: Option<OpenChangeHandler>,
    label: Option<SharedString>,
    style: StyleRefinement,
}

impl AvatarGroup {
    /// An empty spread group of 32px avatars.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            layout: AvatarGroupLayout::default(),
            size: AvatarSize::default(),
            items: Vec::new(),
            max_inline: DEFAULT_MAX_INLINE,
            indicator: None,
            count: None,
            overflow_label: DEFAULT_OVERFLOW_LABEL.into(),
            tooltip_visible: None,
            open: None,
            on_open_change: None,
            label: None,
            style: StyleRefinement::default(),
        }
    }

    /// Sets how the avatars are laid out.
    pub fn with_layout(mut self, layout: AvatarGroupLayout) -> Self {
        self.layout = layout;
        self
    }

    /// Sets the avatars' size on Fluent's fourteen-step scale. [`Sizable`]
    /// sets it by the three common tiers instead.
    pub fn with_avatar_size(mut self, size: AvatarSize) -> Self {
        self.size = size;
        self
    }

    /// Adds a person.
    pub fn item(mut self, item: AvatarGroupItem) -> Self {
        self.items.push(item);
        self
    }

    /// Adds people.
    pub fn items(mut self, items: impl IntoIterator<Item = AvatarGroupItem>) -> Self {
        self.items.extend(items);
        self
    }

    /// Sets how many avatars a row shows, the overflow button counted: five
    /// unless set, and never fewer than one. The pie always shows three.
    pub fn max_inline_items(mut self, max: usize) -> Self {
        self.max_inline = max.max(1);
        self
    }

    /// Sets what the overflow button shows. Without it the button shows the
    /// count from 24px and the dots below, as Fluent's does.
    pub fn with_indicator(mut self, indicator: AvatarGroupIndicator) -> Self {
        self.indicator = Some(indicator);
        self
    }

    /// Shows this count on the overflow button instead of the number of
    /// people in the popover: for a group that lists only some of them.
    pub fn count(mut self, count: usize) -> Self {
        self.count = Some(count);
        self
    }

    /// Sets the overflow button's tooltip, which is also its name: "View
    /// more people." unless set.
    pub fn overflow_label(mut self, label: impl Into<SharedString>) -> Self {
        self.overflow_label = label.into();
        self
    }

    /// Holds the overflow button's tooltip shown or hidden, whatever the
    /// pointer and the focus do: Fluent's `tooltip` slot's `visible`.
    pub fn tooltip_visible(mut self, visible: bool) -> Self {
        self.tooltip_visible = Some(visible);
        self
    }

    /// Holds the overflow popover open or closed. Pair it with
    /// [`on_open_change`](Self::on_open_change).
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// Called with the open state the popover would like next.
    pub fn on_open_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }

    /// Names the group for assistive technology.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// The people shown as avatars, in order.
    pub fn inline_items(&self) -> &[AvatarGroupItem] {
        let (start, end) = self.inline_range();
        &self.items[start..end]
    }

    /// The people in the overflow popover, in order: those who did not fit
    /// in a row, or everyone in a pie.
    pub fn overflow_items(&self) -> &[AvatarGroupItem] {
        match self.layout {
            AvatarGroupLayout::Pie => &self.items,
            _ => &self.items[..self.inline_range().0],
        }
    }

    /// Where the inline people are in the list: Fluent's
    /// `partitionAvatarGroupItems`. A row with more people than fit shows
    /// one avatar fewer than the most, to leave room for the button, and
    /// shows the last people; the pie shows the first three.
    fn inline_range(&self) -> (usize, usize) {
        let len = self.items.len();
        match self.layout {
            AvatarGroupLayout::Pie => (0, len.min(PIE_SLICES)),
            _ if len > self.max_inline => (len - (self.max_inline - 1), len),
            _ => (0, len),
        }
    }

    fn indicator(&self) -> AvatarGroupIndicator {
        self.indicator.unwrap_or(if self.size.edge() < px(24.) {
            AvatarGroupIndicator::Icon
        } else {
            AvatarGroupIndicator::Count
        })
    }
}

/// `Small` is 24px avatars, `Medium` 32px and `Large` 40px.
impl Sizable for AvatarGroup {
    fn with_size(self, size: FluentSize) -> Self {
        self.with_avatar_size(match size {
            FluentSize::Small => AvatarSize::Size24,
            FluentSize::Large => AvatarSize::Size40,
            _ => AvatarSize::Size32,
        })
    }
}

impl Styled for AvatarGroup {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// What scales with a group's avatar size, from
/// `reference/measurements/avatargroup.md`.
struct Metrics {
    edge: f32,
    /// The gap before each avatar but the first: negative in a stack.
    margin: Pixels,
    /// The stack's ring, as wide as the pie's dividers.
    ring: Pixels,
    /// The overflow button's border.
    border: Pixels,
}

impl Metrics {
    fn new(size: AvatarSize, layout: AvatarGroupLayout, theme: &FluentTheme) -> Self {
        let edge = f32::from(size.edge());
        let spacing = &theme.spacing.horizontal;
        let stroke = &theme.stroke;
        // `useGroupChildClassName`.
        let margin = match layout {
            AvatarGroupLayout::Spread => match edge {
                e if e < 20. => spacing.s,
                e if e < 32. => spacing.m_nudge,
                e if e < 64. => spacing.l,
                _ => spacing.xl,
            },
            AvatarGroupLayout::Stack => -match edge {
                e if e < 24. => spacing.xxs,
                e if e < 48. => spacing.xs,
                e if e < 96. => spacing.s,
                _ => spacing.l,
            },
            AvatarGroupLayout::Pie => px(0.),
        };
        let ring = match edge {
            e if e < 56. => stroke.thick,
            e if e < 72. => stroke.thicker,
            _ => stroke.thickest,
        };
        let border = match edge {
            e if e < 36. => stroke.thin,
            e if e < 56. => stroke.thick,
            e if e < 72. => stroke.thicker,
            _ => stroke.thickest,
        };
        Self {
            edge,
            margin,
            ring,
            border,
        }
    }
}

impl RenderOnce for AvatarGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let metrics = Metrics::new(self.size, self.layout, cx.fluent());
        let (start, end) = self.inline_range();
        let overflow: Vec<AvatarGroupItem> = self.overflow_items().to_vec();
        let count = self.count.unwrap_or(overflow.len());
        let content = match (self.layout, self.indicator()) {
            (AvatarGroupLayout::Pie, _) => TriggerContent::Nothing,
            (_, AvatarGroupIndicator::Icon) => TriggerContent::Icon,
            (_, AvatarGroupIndicator::Count) => TriggerContent::Count(count_text(count)),
        };
        let popover = (!overflow.is_empty()).then(|| {
            let trigger = OverflowTrigger {
                layout: self.layout,
                size: self.size,
                content,
                label: self.overflow_label.clone(),
                tooltip_visible: self.tooltip_visible,
                open: false,
            };
            overflow_popover(
                trigger,
                &overflow,
                self.open,
                self.on_open_change,
                cx.fluent(),
                cx,
            )
        });

        let root = div()
            .id(self.id)
            .test_support()
            .role(Role::Group)
            .when_some(self.label, |this, label| this.aria_label(label))
            .relative()
            .flex_none()
            .flex_row_dir(cx);

        let ring_color = cx.fluent().colors.neutral_background_2;
        let stacked = self.layout == AvatarGroupLayout::Stack;
        let ring = move || {
            stacked.then(|| {
                div()
                    .id(part::RING)
                    .test_support()
                    .absolute()
                    .top(-metrics.ring)
                    .left(-metrics.ring)
                    .size(px(metrics.edge) + metrics.ring * 2.)
                    .rounded_full()
                    .border(metrics.ring)
                    .border_color(ring_color)
            })
        };

        let group = match self.layout {
            AvatarGroupLayout::Pie => {
                let slices = pie(&self.items[start..end], self.size, &metrics, window, cx);
                root.size(px(metrics.edge))
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .rounded_full()
                            .bg(cx.fluent().colors.transparent_stroke),
                    )
                    .children(slices)
                    .when_some(popover, |this, popover| {
                        this.child(div().absolute().top_0().left_0().child(popover))
                    })
            }
            _ => {
                let items = self.items[start..end]
                    .iter()
                    .enumerate()
                    .map(|(index, item)| {
                        div()
                            .id(part::item(index + 1))
                            .test_support()
                            .relative()
                            .flex_none()
                            .size(px(metrics.edge))
                            .rounded_full()
                            .when(index > 0, |this| this.ms(metrics.margin, cx))
                            .children(ring())
                            .child(item.avatar(part::AVATAR, self.size))
                    })
                    .collect::<Vec<_>>();
                let first = items.is_empty();
                root.children(items).when_some(popover, |this, popover| {
                    this.child(
                        div()
                            .relative()
                            .flex_none()
                            .size(px(metrics.edge))
                            .when(!first, |this| this.ms(metrics.margin, cx))
                            .children(ring())
                            .child(popover),
                    )
                })
            }
        };
        group.refine_style(&self.style)
    }
}

/// The popover listing `people`, opened by `trigger`.
fn overflow_popover(
    trigger: OverflowTrigger,
    people: &[AvatarGroupItem],
    open: Option<bool>,
    on_open_change: Option<OpenChangeHandler>,
    theme: &FluentTheme,
    cx: &App,
) -> Popover {
    let rtl = LayoutDirection::global(cx).is_rtl();
    let rows = people.iter().enumerate().map(|(index, person)| {
        let label = person.name.clone().unwrap_or_default();
        div()
            .id(part::row(index + 1))
            .test_support()
            .role(Role::ListItem)
            .flex_row_dir(cx)
            .flex_none()
            .items_center()
            .py(theme.spacing.vertical.xs)
            .px(theme.spacing.horizontal.xs)
            .child(person.avatar(part::AVATAR, OVERFLOW_AVATAR))
            .child(
                div()
                    .id(part::LABEL)
                    .test_support()
                    .ms(theme.spacing.horizontal.s, cx)
                    .when(rtl, |this| this.text_right())
                    .text_color(theme.colors.neutral_foreground_1)
                    .child(label),
            )
    });
    let list = div()
        .id(part::CONTENT)
        .test_support()
        .role(Role::List)
        .flex()
        .flex_col()
        .children(rows);
    let mut popover = Popover::new("overflow-popover")
        .trigger(trigger)
        .with_size(FluentSize::Small)
        .trap_focus(true)
        .accessibility_label(SURFACE_LABEL)
        .when_some(open, Popover::open)
        .when_some(on_open_change, |this, handler| {
            this.on_open_change(move |open, window, cx| handler(open, window, cx))
        })
        // Fluent's surface is content-box; GPUI's boxes are border-box.
        .p(theme.spacing.horizontal.s)
        .w(px(SURFACE_WIDTH))
        .min_h(px(SURFACE_MIN_HEIGHT))
        .max_h(px(SURFACE_MAX_HEIGHT))
        .child(list);
    popover.style().overflow.x = Some(Overflow::Hidden);
    popover.style().overflow.y = Some(Overflow::Scroll);
    popover
}

/// The overflow button's count, as Fluent writes it: `+3`, or `99+` over 99.
fn count_text(count: usize) -> SharedString {
    if count > 99 {
        "99+".into()
    } else {
        format!("+{count}").into()
    }
}

/// What is on the overflow button.
#[derive(Clone)]
enum TriggerContent {
    Count(SharedString),
    Icon,
    /// The pie's button, which is transparent over the pie.
    Nothing,
}

/// The overflow button, with its tooltip, as the popover's trigger: Base
/// tells it whether the popover is open.
#[derive(IntoElement)]
struct OverflowTrigger {
    layout: AvatarGroupLayout,
    size: AvatarSize,
    content: TriggerContent,
    label: SharedString,
    tooltip_visible: Option<bool>,
    open: bool,
}

impl Selectable for OverflowTrigger {
    fn selected(mut self, selected: bool) -> Self {
        self.open = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.open
    }
}

/// The group name the overflow button's glyph follows a press by. The
/// pointer's place is the button's one [`Hover`] answer.
const TRIGGER_GROUP: &str = "fluent-avatargroup-overflow";

/// The colours of the overflow button in one state.
#[derive(Clone, Copy)]
struct ButtonColors {
    background: Hsla,
    border: Hsla,
    foreground: Hsla,
}

impl ButtonColors {
    /// The border to paint: none where it is the fill's own colour, as the
    /// high-contrast button's is when hovered, pressed or open.
    ///
    /// GPUI paints a box's background and its border as two quads, each
    /// anti-aliased at the same outer edge (gpui-pre 0.3.16
    /// `src/style.rs:730` and `:748`), so a border in the fill's colour
    /// covers the circle's edge pixels twice and the button looks a pixel
    /// less round than the browser's. Without it the edge is covered once
    /// and looks no different inside: the border keeps its width in the
    /// layout either way.
    fn painted_border(self) -> Hsla {
        if self.border == self.background {
            gpui_kit::transparent_black()
        } else {
            self.border
        }
    }
}

impl RenderOnce for OverflowTrigger {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let pointer = Hover::of(part::OVERFLOW, window);
        let focus = window
            .use_keyed_state(part::OVERFLOW, cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let theme = cx.fluent();
        let c = &theme.colors;
        let metrics = Metrics::new(self.size, self.layout, theme);
        let edge = metrics.edge;
        let pie = self.layout == AvatarGroupLayout::Pie;
        let rest = ButtonColors {
            background: c.neutral_background_1,
            border: c.neutral_stroke_1,
            foreground: c.neutral_foreground_1,
        };
        let hover = ButtonColors {
            background: c.neutral_background_1_hover,
            border: c.neutral_stroke_1_hover,
            foreground: c.neutral_foreground_1_hover,
        };
        let pressed = ButtonColors {
            background: c.neutral_background_1_pressed,
            border: c.neutral_stroke_1_pressed,
            foreground: c.neutral_foreground_1_pressed,
        };
        let selected = ButtonColors {
            background: c.neutral_background_1_selected,
            border: c.neutral_stroke_1_selected,
            foreground: c.neutral_foreground_1_selected,
        };
        // The pie's button has no states of its own: it is transparent over
        // the pie, with a transparent border.
        let base = match (pie, self.open) {
            (true, _) => ButtonColors {
                background: c.transparent_background,
                border: c.transparent_stroke,
                foreground: gpui_kit::transparent_black(),
            },
            (false, true) => selected,
            (false, false) => rest,
        };
        // The pie's button has no hover look.
        let hovered = !pie && pointer.is_on();
        // `triggerButtonStyles`: the count's ramp step and the glyph's edge
        // by the size.
        let ramp = &theme.typography;
        let text = match edge {
            e if e <= 24. => ramp.caption_2_strong,
            e if e <= 28. => ramp.caption_1_strong,
            e if e <= 40. => ramp.body_1_strong,
            e if e <= 56. => ramp.subtitle_2,
            e if e <= 96. => ramp.subtitle_1,
            _ => ramp.title_3,
        };
        let glyph = match edge {
            e if e <= 16. => 12.,
            e if e <= 24. => 16.,
            e if e <= 40. => 20.,
            e if e <= 48. => 24.,
            e if e <= 56. => 28.,
            e if e <= 72. => 32.,
            _ => 48.,
        };
        let content = match self.content {
            // Across the button, centred as text: a box as wide as the text
            // would be centred on a whole pixel, where the browser centres
            // the run itself.
            TriggerContent::Count(count) => Some(
                div()
                    .id(part::COUNT)
                    .test_support()
                    .w_full()
                    .text_center()
                    .child(count)
                    .into_any_element(),
            ),
            TriggerContent::Icon => Some(
                Icon::new(IconName::MoreHorizontal)
                    .into_svg(px(glyph), base.foreground)
                    .when(hovered, |glyph| glyph.text_color(hover.foreground))
                    .id(part::OVERFLOW_ICON)
                    .test_support()
                    .group_pressed(TRIGGER_GROUP, move |style| {
                        style.text_color(pressed.foreground)
                    })
                    .into_any_element(),
            ),
            TriggerContent::Nothing => None,
        };
        let button = gpui_kit::base::Button::new(part::OVERFLOW)
            .group(TRIGGER_GROUP)
            .track_focus(&focus)
            .aria_expanded(self.open)
            .map(|button| crate::expand::popover(button, self.open, &focus))
            .relative()
            .flex_none()
            .size(px(edge))
            .rounded_full()
            .border(metrics.border)
            .border_color(base.painted_border())
            .bg(base.background)
            .text_color(base.foreground)
            .text_size(text.size)
            .line_height(text.line_height)
            .font_weight(text.weight)
            .font_family(theme.font_family.clone())
            .font_features(theme.font_features.clone())
            .cursor_pointer()
            .hover_on(hovered, move |style| {
                style
                    .bg(hover.background)
                    .border_color(hover.painted_border())
                    .text_color(hover.foreground)
            })
            .when(!pie, |this| {
                this.active(move |style| {
                    style
                        .bg(pressed.background)
                        .border_color(pressed.painted_border())
                        .text_color(pressed.foreground)
                })
            })
            // Keyboard focus is a thick border in the focus colour, over the
            // button's own, at every size.
            .focus_visible({
                let width = theme.stroke.thick;
                let color = c.stroke_focus_2;
                move |style| style.border(width).border_color(color)
            })
            .children(content);
        // A tooltip over an open popover would stand on the surface.
        let visible = if self.open {
            Some(false)
        } else {
            self.tooltip_visible
        };
        pointer.track(
            Tooltip::new("overflow-tooltip", self.label)
                .with_relationship(TooltipRelationship::Label)
                .when_some(visible, Tooltip::visible)
                .trigger(button),
        )
    }
}

/// The pie's slices: where each of `people` is cut from the circle, and the
/// box Fluent lays their avatar out in, in the group's coordinates, as
/// `usePieStyles` places them. Where there are two or three people, `divider`
/// is the gap between slices.
fn pie_geometry(people: usize, edge: f32, divider: f32) -> Vec<(Bounds<f32>, Bounds<f32>)> {
    let half = edge / 2.;
    let gap = divider / 2.;
    let rect = |x: f32, y: f32, w: f32, h: f32| Bounds {
        origin: point(x, y),
        size: size(w, h),
    };
    let left = (
        rect(0., 0., half - gap, edge),
        rect(-edge / 4., 0., edge, edge),
    );
    match people {
        0 => Vec::new(),
        1 => vec![(rect(0., 0., edge, edge), rect(0., 0., edge, edge))],
        2 => vec![
            left,
            (
                rect(half + gap, 0., half - gap, edge),
                rect(edge / 4., 0., edge, edge),
            ),
        ],
        _ => vec![
            left,
            (
                rect(half + gap, 0., half - gap, half - gap),
                rect(half, 0., half, half),
            ),
            (
                rect(half + gap, half + gap, half - gap, half - gap),
                rect(half, half, half, half),
            ),
        ],
    }
}

/// The initials' size at each avatar size, which is also their line height:
/// the steps `reference/measurements/avatar.md` measures.
fn initials_size(size: AvatarSize, theme: &FluentTheme) -> f32 {
    let edge = f32::from(size.edge());
    let sizes = &theme.font_size;
    f32::from(match edge {
        e if e < 28. => sizes.base_100,
        e if e < 32. => sizes.base_200,
        e if e < 48. => sizes.base_300,
        e if e < 64. => sizes.base_400,
        e if e < 120. => sizes.base_500,
        _ => sizes.base_600,
    })
}

/// The person glyph's edge at each avatar size, as an avatar draws it.
fn glyph_edge(size: AvatarSize) -> f32 {
    match f32::from(size.edge()) {
        e if e < 20. => 12.,
        e if e < 28. => 16.,
        e if e < 48. => 20.,
        e if e < 56. => 24.,
        e if e < 64. => 28.,
        e if e < 96. => 32.,
        _ => 48.,
    }
}

/// An avatar's disc colour and the colour of what is on it, as
/// [`Avatar`] draws them.
fn disc_colors(color: AvatarColor, theme: &FluentTheme) -> (Hsla, Hsla) {
    let c = &theme.colors;
    match color {
        AvatarColor::Neutral => (c.neutral_background_6, c.neutral_foreground_3),
        AvatarColor::Brand => (
            c.brand_background_static,
            c.neutral_foreground_static_inverted,
        ),
        AvatarColor::DarkRed => (
            c.palette_dark_red_background_2,
            c.palette_dark_red_foreground_2,
        ),
        AvatarColor::Cranberry => (
            c.palette_cranberry_background_2,
            c.palette_cranberry_foreground_2,
        ),
        AvatarColor::Red => (c.palette_red_background_2, c.palette_red_foreground_2),
        AvatarColor::Pumpkin => (
            c.palette_pumpkin_background_2,
            c.palette_pumpkin_foreground_2,
        ),
        AvatarColor::Peach => (c.palette_peach_background_2, c.palette_peach_foreground_2),
        AvatarColor::Marigold => (
            c.palette_marigold_background_2,
            c.palette_marigold_foreground_2,
        ),
        AvatarColor::Gold => (c.palette_gold_background_2, c.palette_gold_foreground_2),
        AvatarColor::Brass => (c.palette_brass_background_2, c.palette_brass_foreground_2),
        AvatarColor::Brown => (c.palette_brown_background_2, c.palette_brown_foreground_2),
        AvatarColor::Forest => (c.palette_forest_background_2, c.palette_forest_foreground_2),
        AvatarColor::Seafoam => (
            c.palette_seafoam_background_2,
            c.palette_seafoam_foreground_2,
        ),
        AvatarColor::DarkGreen => (
            c.palette_dark_green_background_2,
            c.palette_dark_green_foreground_2,
        ),
        AvatarColor::LightTeal => (
            c.palette_light_teal_background_2,
            c.palette_light_teal_foreground_2,
        ),
        AvatarColor::Teal => (c.palette_teal_background_2, c.palette_teal_foreground_2),
        AvatarColor::Steel => (c.palette_steel_background_2, c.palette_steel_foreground_2),
        AvatarColor::Blue => (c.palette_blue_background_2, c.palette_blue_foreground_2),
        AvatarColor::RoyalBlue => (
            c.palette_royal_blue_background_2,
            c.palette_royal_blue_foreground_2,
        ),
        AvatarColor::Cornflower => (
            c.palette_cornflower_background_2,
            c.palette_cornflower_foreground_2,
        ),
        AvatarColor::Navy => (c.palette_navy_background_2, c.palette_navy_foreground_2),
        AvatarColor::Lavender => (
            c.palette_lavender_background_2,
            c.palette_lavender_foreground_2,
        ),
        AvatarColor::Purple => (c.palette_purple_background_2, c.palette_purple_foreground_2),
        AvatarColor::Grape => (c.palette_grape_background_2, c.palette_grape_foreground_2),
        AvatarColor::Lilac => (c.palette_lilac_background_2, c.palette_lilac_foreground_2),
        AvatarColor::Pink => (c.palette_pink_background_2, c.palette_pink_foreground_2),
        AvatarColor::Magenta => (
            c.palette_magenta_background_2,
            c.palette_magenta_foreground_2,
        ),
        AvatarColor::Plum => (c.palette_plum_background_2, c.palette_plum_foreground_2),
        AvatarColor::Beige => (c.palette_beige_background_2, c.palette_beige_foreground_2),
        AvatarColor::Mink => (c.palette_mink_background_2, c.palette_mink_foreground_2),
        AvatarColor::Platinum => (
            c.palette_platinum_background_2,
            c.palette_platinum_foreground_2,
        ),
        AvatarColor::Anchor => (c.palette_anchor_background_2, c.palette_anchor_foreground_2),
    }
}

/// The picture `source` holds, once it has loaded.
fn loaded_image(
    source: &ImageSource,
    window: &mut Window,
    cx: &mut App,
) -> Option<Arc<RenderImage>> {
    match source {
        ImageSource::Resource(resource) => window
            .use_asset::<ImgResourceLoader>(resource, cx)
            .and_then(Result::ok),
        ImageSource::Render(image) => Some(image.clone()),
        ImageSource::Image(image) => image.clone().use_render_image(window, cx),
        ImageSource::Custom(load) => load(window, cx).and_then(Result::ok),
    }
}

/// Paints `image` as the pie's clipped `<img>` shows it: covering the
/// avatar's box `avatar` and cut to `slice` and to the group's circle, `edge`
/// across, all in the group's coordinates from `origin`.
///
/// GPUI rounds a picture only on the part of its own box that shows, with
/// radii no larger than half of that (gpui-pre 0.3.16 `src/window.rs:5952`),
/// and clips to rectangles only. A half-size picture is narrower than the
/// circle it is cut to, so it is drawn a row of device pixels at a time,
/// each row under a content mask as wide as the pixels the circle and the
/// slice wholly cover, and each pixel the circle's edge crosses is a quad
/// of the picture's colour there, as opaque as the circle covers it.
fn paint_pie_picture(
    window: &mut Window,
    origin: Point<Pixels>,
    slice: Bounds<f32>,
    avatar: Bounds<f32>,
    edge: f32,
    image: &Arc<RenderImage>,
) {
    let row = 1. / window.scale_factor();
    let at = |x: f32, y: f32, width: f32, height: f32| Bounds {
        origin: point(origin.x + px(x), origin.y + px(y)),
        size: size(px(width), px(height)),
    };
    let frame = image.size(0);
    let fitted = ObjectFit::Cover.get_bounds(
        at(
            avatar.origin.x,
            avatar.origin.y,
            avatar.size.width,
            avatar.size.height,
        ),
        frame,
    );
    let radius = edge / 2.;
    let (left, top) = (slice.origin.x, slice.origin.y);
    let (right, bottom) = (left + slice.size.width, top + slice.size.height);
    let half_at = |y: f32| (radius * radius - (y - radius).powi(2)).max(0.).sqrt();
    let inside = |x: f32, y: f32| {
        (left..right).contains(&x)
            && (top..bottom).contains(&y)
            && (x - radius).powi(2) + (y - radius).powi(2) <= radius * radius
    };
    let snap_down = |value: f32| (value / row).floor() * row;
    let snap_up = |value: f32| (value / row).ceil() * row;

    let mut y = snap_down(top);
    while y < bottom {
        let (y0, y1) = (y, y + row);
        let whole_row = y0 >= top && y1 <= bottom;
        // The circle is narrowest at the row's edge farther from its middle
        // and widest at the nearer one, or at the middle itself.
        let narrow = half_at(y0).min(half_at(y1));
        let wide = if (y0..=y1).contains(&radius) {
            radius
        } else {
            half_at(y0).max(half_at(y1))
        };
        let (inner_left, inner_right) = (
            snap_up((radius - narrow).max(left)),
            snap_down((radius + narrow).min(right)),
        );
        let whole = whole_row && inner_right > inner_left;
        if whole {
            let mask = ContentMask {
                bounds: at(inner_left, y0, inner_right - inner_left, row),
            };
            window.with_content_mask(Some(mask), |window| {
                let _ =
                    window.paint_image(fitted, fitted, Corners::default(), image.clone(), 0, false);
            });
        }
        let mut x = snap_down((radius - wide).max(left));
        let end = snap_up((radius + wide).min(right));
        while x < end {
            if whole && x >= inner_left && x < inner_right {
                x = inner_right;
                continue;
            }
            // The share of the pixel inside, from four by four samples.
            let mut covered = 0;
            for sy in 0..4 {
                for sx in 0..4 {
                    let sample = |start: f32, step: i32| start + (step as f32 + 0.5) * row / 4.;
                    if inside(sample(x, sx), sample(y0, sy)) {
                        covered += 1;
                    }
                }
            }
            if covered > 0 {
                let centre = point(origin.x + px(x + row / 2.), origin.y + px(y0 + row / 2.));
                if let Some(mut color) = picture_color(image, fitted, centre) {
                    color.a *= covered as f32 / 16.;
                    window.paint_quad(fill(at(x, y0, row, row), color));
                }
            }
            x += row;
        }
        y += row;
    }
}

/// The colour of `image`, drawn over `fitted`, at the point `at`: its texels
/// there filtered linearly, as a sprite samples them.
fn picture_color(image: &RenderImage, fitted: Bounds<Pixels>, at: Point<Pixels>) -> Option<Hsla> {
    let bytes = image.as_bytes(0)?;
    let frame = image.size(0);
    let (width, height) = (frame.width.0 as usize, frame.height.0 as usize);
    if width == 0 || height == 0 || bytes.len() < width * height * 4 {
        return None;
    }
    let u = (at.x - fitted.origin.x) / fitted.size.width * width as f32 - 0.5;
    let v = (at.y - fitted.origin.y) / fitted.size.height * height as f32 - 0.5;
    let (u, v) = (
        u.clamp(0., (width - 1) as f32),
        v.clamp(0., (height - 1) as f32),
    );
    let (x0, y0) = (u.floor() as usize, v.floor() as usize);
    let (x1, y1) = ((x0 + 1).min(width - 1), (y0 + 1).min(height - 1));
    let (fx, fy) = (u - x0 as f32, v - y0 as f32);
    // The texels are BGRA.
    let texel =
        |x: usize, y: usize, channel: usize| f32::from(bytes[(y * width + x) * 4 + channel]);
    let channel = |index: usize| {
        let top = texel(x0, y0, index) * (1. - fx) + texel(x1, y0, index) * fx;
        let bottom = texel(x0, y1, index) * (1. - fx) + texel(x1, y1, index) * fx;
        (top * (1. - fy) + bottom * fy) / 255.
    };
    Some(Hsla::from(Rgba {
        r: channel(2),
        g: channel(1),
        b: channel(0),
        a: channel(3),
    }))
}

/// The slices of a pie of `people`, each with its marker box.
fn pie(
    people: &[AvatarGroupItem],
    avatar_size: AvatarSize,
    metrics: &Metrics,
    window: &mut Window,
    cx: &mut App,
) -> Vec<AnyElement> {
    let edge = metrics.edge;
    let rtl = LayoutDirection::global(cx).is_rtl();
    let mirror = |b: Bounds<f32>| {
        if rtl {
            Bounds {
                origin: point(edge - b.origin.x - b.size.width, b.origin.y),
                size: b.size,
            }
        } else {
            b
        }
    };
    // A device pixel, the height of a row the content is cut to the circle
    // in.
    let row = 1. / window.scale_factor();
    let mut elements = Vec::new();
    for (index, ((slice, avatar), person)) in
        pie_geometry(people.len(), edge, f32::from(metrics.ring))
            .into_iter()
            .map(|(slice, avatar)| (mirror(slice), mirror(avatar)))
            .zip(people)
            .enumerate()
    {
        let (fill_color, foreground) = disc_colors(person.color(), cx.fluent());
        // Two of three people are drawn at half size, as Fluent scales them.
        let scale = avatar.size.width / edge;
        let image = person
            .image
            .as_ref()
            .and_then(|source| loaded_image(source, window, cx));
        let mut strips = Vec::new();
        // The slice's own box carries its person's name; what is drawn in
        // it is the group's: a slice below a divider of an odd width starts
        // at a half pixel, which GPUI's layout rounds, and would move what
        // is placed inside it a pixel with it.
        let slice_div = div()
            .id(part::slice(index + 1))
            .test_support()
            .when_some(person.name.clone(), |this, name| {
                this.role(Role::Image).aria_label(name)
            })
            .absolute()
            .left(px(slice.origin.x))
            .top(px(slice.origin.y))
            .w(px(slice.size.width))
            .h(px(slice.size.height));
        // The disc's fill or the picture, in a canvas over the whole group.
        let picture = image.clone();
        strips.push(
            canvas(
                |_, _, _| {},
                move |bounds, (), window, _| {
                    let origin = bounds.origin;
                    match &picture {
                        // The picture covers the avatar's box and is cut to
                        // the circle, as the clipped `<img>` is.
                        Some(image) => {
                            paint_pie_picture(window, origin, slice, avatar, edge, image);
                        }
                        // The disc, cut to the slice.
                        None => {
                            let mask = ContentMask {
                                bounds: Bounds {
                                    origin: origin + point(px(slice.origin.x), px(slice.origin.y)),
                                    size: size(px(slice.size.width), px(slice.size.height)),
                                },
                            };
                            window.with_content_mask(Some(mask), |window| {
                                let disc = Bounds {
                                    origin,
                                    size: size(px(edge), px(edge)),
                                };
                                window
                                    .paint_quad(fill(disc, fill_color).corner_radii(px(edge / 2.)));
                            });
                        }
                    }
                },
            )
            .absolute()
            .top_0()
            .left_0()
            .size(px(edge))
            .into_any_element(),
        );
        if image.is_none() {
            let glyph = person
                .initials
                .clone()
                .or_else(|| person.avatar("initials", avatar_size).shown_initials());
            // What is on the disc, centred in the avatar's box: a line
            // box as tall as the text, or the glyph's square.
            let (content_box, content): (Bounds<f32>, Rc<dyn Fn() -> AnyElement>) = match glyph {
                Some(initials) => {
                    let theme = cx.fluent();
                    let text = initials_size(avatar_size, theme) * scale;
                    let weight = theme.font_weight.semibold;
                    let family = theme.font_family.clone();
                    let features = theme.font_features.clone();
                    (
                        Bounds {
                            origin: point(
                                avatar.origin.x,
                                avatar.origin.y + (avatar.size.height - text) / 2.,
                            ),
                            size: size(avatar.size.width, text),
                        },
                        Rc::new(move || {
                            div()
                                .size_full()
                                .text_center()
                                .text_size(px(text))
                                .line_height(px(text))
                                .font_weight(weight)
                                .font_family(family.clone())
                                .font_features(features.clone())
                                .text_color(foreground)
                                .child(initials.clone())
                                .into_any_element()
                        }),
                    )
                }
                None => {
                    let glyph = glyph_edge(avatar_size) * scale;
                    (
                        Bounds {
                            origin: point(
                                avatar.origin.x + (avatar.size.width - glyph) / 2.,
                                avatar.origin.y + (avatar.size.height - glyph) / 2.,
                            ),
                            size: size(glyph, glyph),
                        },
                        Rc::new(move || {
                            Icon::new(IconName::Person)
                                .with_edge(px(glyph))
                                .with_color(foreground)
                                .into_any_element()
                        }),
                    )
                }
            };
            // The strips are cut to the slice already, and are the
            // group's children, not the slice's: a slice below a divider
            // of an odd width starts at a half pixel, which GPUI's layout
            // rounds, and would move the content a pixel with it.
            for strip in circle_strips(slice, content_box, edge, row) {
                strips.push(
                    div()
                        .absolute()
                        .left(px(strip.origin.x))
                        .top(px(strip.origin.y))
                        .w(px(strip.size.width))
                        .h(px(strip.size.height))
                        .overflow_hidden()
                        .child(
                            div()
                                .absolute()
                                .left(px(content_box.origin.x - strip.origin.x))
                                .top(px(content_box.origin.y - strip.origin.y))
                                .w(px(content_box.size.width))
                                .h(px(content_box.size.height))
                                .child(content()),
                        )
                        .into_any_element(),
                );
            }
        }
        elements.push(slice_div.into_any_element());
        elements.append(&mut strips);
        // Where Fluent lays the avatar out, for a test to find: it paints
        // nothing.
        elements.push(
            div()
                .id(part::item(index + 1))
                .test_support()
                .absolute()
                .left(px(avatar.origin.x))
                .top(px(avatar.origin.y))
                .w(px(avatar.size.width))
                .h(px(avatar.size.height))
                .into_any_element(),
        );
    }
    elements
}

/// The rectangles to draw `content` (laid out at `content`, in the group's
/// coordinates) in so that it is cut to `slice` and to the group's circle,
/// `edge` across.
///
/// Where the content is inside the circle it is one rectangle, the slice.
/// Where the circle's edge crosses it, it is one rectangle for each row of
/// `row` height, as wide as the circle is at the row's middle: GPUI clips to
/// rectangles only. Rows of the same width are one rectangle.
fn circle_strips(
    slice: Bounds<f32>,
    content: Bounds<f32>,
    edge: f32,
    row: f32,
) -> Vec<Bounds<f32>> {
    let radius = edge / 2.;
    let top = slice.origin.y.max(content.origin.y);
    let bottom = (slice.origin.y + slice.size.height).min(content.origin.y + content.size.height);
    let left = slice.origin.x.max(content.origin.x);
    let right = (slice.origin.x + slice.size.width).min(content.origin.x + content.size.width);
    if bottom <= top || right <= left {
        return Vec::new();
    }
    let inside = |x: f32, y: f32| (x - radius).powi(2) + (y - radius).powi(2) <= radius * radius;
    if inside(left, top) && inside(right, top) && inside(left, bottom) && inside(right, bottom) {
        return vec![Bounds {
            origin: point(slice.origin.x, top),
            size: size(slice.size.width, bottom - top),
        }];
    }
    // Rows on the device pixel grid, so each is one row of pixels.
    let first = (top / row).floor() * row;
    let mut strips: Vec<Bounds<f32>> = Vec::new();
    let mut y = first;
    while y < bottom {
        let (y0, y1) = (y.max(top), (y + row).min(bottom));
        let middle = (y0 + y1) / 2. - radius;
        let half = (radius * radius - middle * middle).max(0.).sqrt();
        let (x0, x1) = (
            (radius - half).max(slice.origin.x),
            (radius + half).min(slice.origin.x + slice.size.width),
        );
        if x1 > x0 {
            match strips.last_mut() {
                Some(last)
                    if (last.origin.x - x0).abs() < 1e-3
                        && (last.size.width - (x1 - x0)).abs() < 1e-3
                        && (last.origin.y + last.size.height - y0).abs() < 1e-3 =>
                {
                    last.size.height = y1 - last.origin.y;
                }
                _ => strips.push(Bounds {
                    origin: point(x0, y0),
                    size: size(x1 - x0, y1 - y0),
                }),
            }
        }
        y += row;
    }
    strips
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colorful_is_fluents_hash() {
        // Fluent's `getHashCode('')` is 0: dark red.
        assert_eq!(colorful(""), AvatarColor::DarkRed);
        // `getHashCode('A')`: 65 ^ ((65 << 0) + (65 >> 8)) = 65; 65 % 30 = 5.
        assert_eq!(colorful("A"), AvatarColor::Marigold);
    }

    #[test]
    fn the_count_stops_at_99() {
        assert_eq!(count_text(7).as_ref(), "+7");
        assert_eq!(count_text(99).as_ref(), "+99");
        assert_eq!(count_text(120).as_ref(), "99+");
    }

    #[test]
    fn strips_inside_the_circle_are_one() {
        let slice = Bounds {
            origin: point(0., 0.),
            size: size(31., 64.),
        };
        let content = Bounds {
            origin: point(8., 26.),
            size: size(16., 12.),
        };
        assert_eq!(circle_strips(slice, content, 64., 1.).len(), 1);
    }

    #[test]
    fn strips_follow_the_circle() {
        let slice = Bounds {
            origin: point(0., 0.),
            size: size(15., 32.),
        };
        let content = Bounds {
            origin: point(-8., 9.),
            size: size(32., 14.),
        };
        let strips = circle_strips(slice, content, 32., 1.);
        // Fourteen rows, of which the two either side of the circle's
        // middle are as wide as each other and are one strip.
        assert_eq!(strips.len(), 13);
        assert_eq!(strips[6].size.height, 2.);
        // The middle rows reach further left than the outer ones.
        assert!(strips[6].origin.x < strips[0].origin.x);
    }
}
