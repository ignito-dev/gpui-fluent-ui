//! Overflow: a row or column that hides what does not fit behind a menu.
//!
//! Fluent's `Overflow` watches its container with a `ResizeObserver` and
//! hides items, lowest priority first, until the rest and the overflow menu
//! fit. GPUI has no such observer, and none is needed: the container's size
//! is known in the same frame as its items' sizes. So the decision is made
//! while the frame is drawn, by a custom element that holds the items:
//!
//! - In `request_layout` every item and divider is laid out in a strip of its
//!   own at max-content size: a row centred on its cross axis by default, or
//!   a column as wide as its widest item, which stretches every item to that
//!   width as the grid of Fluent's examples does (overridden by `align_items`
//!   on the container). The element's own box asks for the room the strip
//!   takes, and may shrink to whatever its parent gives it.
//! - In `prepaint`, with the element's bounds known, Fluent's algorithm picks
//!   the items to hide. The menu is built from the hidden items' ids and laid
//!   out; its size is part of what has to fit, so when it changes the answer
//!   the algorithm runs again and the menu is rebuilt for the new answer.
//! - The visible items, the dividers of groups that still have a visible
//!   item, and the menu are placed one after another with the gap between
//!   them, aligned on the cross axis. Hidden items are neither prepainted nor
//!   painted, so they take no hitbox, focus or tab stop.
//!
//! Nothing is kept between frames: a frame's result depends only on its
//! sizes, and settles in that frame. Each frame lays every item out once and
//! the menu once, or twice when its own size moves an item into it.
//!
//! The algorithm is Fluent's `overflowManager`, run from every item visible:
//! hide while the occupied length exceeds the available one and more than
//! `minimum_visible` items are visible, then show while there is room or
//! while only one item is hidden (the menu would take its place), and hide
//! again; twice. The occupied length is the visible items, the dividers of
//! groups with a visible item, and the menu when anything is hidden. Gaps are
//! not counted, as Fluent does not count them; its `padding` option is the
//! room kept for them. The available length is the container's less that
//! padding.

use std::rc::Rc;

use gpui_kit::base::{LayoutDirection, StyledExt as _, TestSupportExt as _};
use gpui_kit::{
    AlignItems, AnyElement, App, AvailableSpace, Axis, Bounds, Display, Element, ElementId,
    FlexDirection, GlobalElementId, InspectorElementId, InteractiveElement as _, IntoElement,
    LayoutId, Length, ParentElement as _, Pixels, Point, RenderOnce, Role, SharedString, Size,
    StatefulInteractiveElement as _, Style, StyleRefinement, Styled, Window, div, point,
    prelude::FluentBuilder as _, px, size,
};

/// Which end of the row items leave from first, among items of the same
/// priority.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum OverflowDirection {
    /// The first items go first.
    Start,
    /// The last items go first. The default.
    #[default]
    End,
}

/// One item that may be hidden.
#[must_use]
pub struct OverflowItem {
    id: ElementId,
    priority: i32,
    pinned: bool,
    group: Option<SharedString>,
    element: AnyElement,
}

impl OverflowItem {
    /// `id` names the item to the menu builder; `element` is what is shown.
    pub fn new(id: impl Into<ElementId>, element: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            priority: 0,
            pinned: false,
            group: None,
            element: element.into_any_element(),
        }
    }

    /// Items of higher priority are hidden later. The default is 0.
    pub fn priority(mut self, priority: i32) -> Self {
        self.priority = priority;
        self
    }

    /// A pinned item is never hidden.
    pub fn pinned(mut self, pinned: bool) -> Self {
        self.pinned = pinned;
        self
    }

    /// The group whose divider is shown while any of its items is.
    pub fn group(mut self, group: impl Into<SharedString>) -> Self {
        self.group = Some(group.into());
        self
    }
}

/// A divider that is shown while any item of its group is.
#[must_use]
pub struct OverflowDivider {
    group: SharedString,
    element: AnyElement,
}

impl OverflowDivider {
    /// A divider for the items of `group`; `element` is what is shown.
    pub fn new(group: impl Into<SharedString>, element: impl IntoElement) -> Self {
        Self {
            group: group.into(),
            element: element.into_any_element(),
        }
    }
}

enum Entry {
    Item(OverflowItem),
    Divider(OverflowDivider),
}

impl Entry {
    fn element(&mut self) -> &mut AnyElement {
        match self {
            Self::Item(item) => &mut item.element,
            Self::Divider(divider) => &mut divider.element,
        }
    }
}

impl From<OverflowItem> for Entry {
    fn from(item: OverflowItem) -> Self {
        Self::Item(item)
    }
}

impl From<OverflowDivider> for Entry {
    fn from(divider: OverflowDivider) -> Self {
        Self::Divider(divider)
    }
}

/// Builds the overflow menu from the ids of the hidden items, in their order.
type MenuBuilder = Rc<dyn Fn(&[ElementId]) -> AnyElement>;

/// A row or column of items that hides those that do not fit and shows a
/// menu in their place. Fluent's `Overflow`, with its items, dividers and
/// menu given to it rather than registered from inside them.
#[derive(IntoElement)]
#[must_use]
pub struct Overflow {
    id: ElementId,
    axis: Axis,
    direction: OverflowDirection,
    padding: Pixels,
    minimum_visible: usize,
    item_gap: Pixels,
    entries: Vec<Entry>,
    menu: Option<MenuBuilder>,
    role: Option<Role>,
    accessibility_label: Option<SharedString>,
    style: StyleRefinement,
}

impl Overflow {
    /// A horizontal container with no items and no menu.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            axis: Axis::Horizontal,
            direction: OverflowDirection::End,
            // Fluent's default `padding` option.
            padding: px(10.),
            minimum_visible: 0,
            item_gap: px(0.),
            entries: Vec::new(),
            menu: None,
            role: None,
            accessibility_label: None,
            style: StyleRefinement::default(),
        }
    }

    /// The axis items are laid out and measured along. Horizontal by default.
    pub fn axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }

    /// Lays the items out top to bottom, and measures them that way.
    pub fn vertical(self) -> Self {
        self.axis(Axis::Vertical)
    }

    /// Whether the items are laid out top to bottom.
    pub fn is_vertical(&self) -> bool {
        self.axis == Axis::Vertical
    }

    /// Which end items of the same priority leave from first. The end by
    /// default.
    pub fn direction(mut self, direction: OverflowDirection) -> Self {
        self.direction = direction;
        self
    }

    /// Room kept free at the end of the container, which the gaps between
    /// items are expected to fit in. 10px by default, as in Fluent.
    pub fn padding(mut self, padding: Pixels) -> Self {
        self.padding = padding;
        self
    }

    /// How many items stay visible whatever the room. 0 by default.
    pub fn minimum_visible(mut self, minimum: usize) -> Self {
        self.minimum_visible = minimum;
        self
    }

    /// The space between neighbouring items, the menu included.
    pub fn item_gap(mut self, gap: Pixels) -> Self {
        self.item_gap = gap;
        self
    }

    /// Adds an item that may be hidden.
    pub fn item(mut self, item: OverflowItem) -> Self {
        self.entries.push(item.into());
        self
    }

    /// Adds a divider, shown while any item of its group is.
    pub fn divider(mut self, divider: OverflowDivider) -> Self {
        self.entries.push(divider.into());
        self
    }

    /// What is shown after the visible items while any is hidden, built from
    /// the hidden items' ids. Its box takes part in the room that must fit,
    /// so it should be the menu's trigger, with the surface floating.
    pub fn menu(mut self, build: impl Fn(&[ElementId]) -> AnyElement + 'static) -> Self {
        self.menu = Some(Rc::new(build));
        self
    }

    /// The container's accessibility role. Fluent's container has none of
    /// its own; the caller's element supplies one.
    pub fn role(mut self, role: Role) -> Self {
        self.role = Some(role);
        self
    }

    /// Names the container for accessibility clients.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }
}

impl Styled for Overflow {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Overflow {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let vertical = self.axis == Axis::Vertical;
        let align = self.style.align_items.unwrap_or(match self.axis {
            Axis::Horizontal => AlignItems::Center,
            Axis::Vertical => AlignItems::Stretch,
        });
        div()
            .id(self.id)
            .test_support()
            .flex()
            .when(vertical, |container| container.flex_col())
            .when_some(self.role, |container, role| container.role(role))
            .when_some(self.accessibility_label, |container, label| {
                container.aria_label(label)
            })
            .child(Items {
                axis: self.axis,
                align,
                direction: self.direction,
                padding: self.padding,
                minimum_visible: self.minimum_visible,
                gap: self.item_gap,
                entries: self.entries,
                menu: self.menu,
            })
            .refine_style(&self.style)
    }
}

/// The element that measures the items, decides which to hide and places
/// the rest.
struct Items {
    axis: Axis,
    align: AlignItems,
    direction: OverflowDirection,
    padding: Pixels,
    minimum_visible: usize,
    gap: Pixels,
    entries: Vec<Entry>,
    menu: Option<MenuBuilder>,
}

/// The entries' layout nodes in their strip, and their sizes there.
struct Laid {
    entries: Vec<LayoutId>,
    sizes: Vec<Size<Pixels>>,
}

/// What prepaint decided: which entries are drawn, and the menu.
struct Placed {
    shown: Vec<bool>,
    menu: Option<AnyElement>,
}

const MAX_CONTENT: Size<AvailableSpace> = Size {
    width: AvailableSpace::MaxContent,
    height: AvailableSpace::MaxContent,
};

impl Items {
    fn along(&self, size: Size<Pixels>) -> Pixels {
        match self.axis {
            Axis::Horizontal => size.width,
            Axis::Vertical => size.height,
        }
    }

    /// The hidden items under a menu of length `menu`, as one flag per entry
    /// (always false for a divider).
    fn decide(&self, sizes: &[Size<Pixels>], available: Pixels, menu: Pixels) -> Vec<bool> {
        let mut candidates = Vec::new();
        let mut dividers = Vec::new();
        for (entry, measured) in self.entries.iter().zip(sizes) {
            let length = self.along(*measured).as_f32();
            match entry {
                Entry::Item(item) => candidates.push(Candidate {
                    length,
                    priority: item.priority,
                    pinned: item.pinned,
                    group: item.group.clone(),
                }),
                Entry::Divider(divider) => dividers.push((divider.group.clone(), length)),
            }
        }
        let hidden = hide(
            &candidates,
            &dividers,
            available.as_f32(),
            menu.as_f32(),
            self.direction,
            self.minimum_visible,
        );
        let mut items = hidden.into_iter();
        self.entries
            .iter()
            .map(|entry| match entry {
                Entry::Item(_) => items.next().unwrap_or(false),
                Entry::Divider(_) => false,
            })
            .collect()
    }

    fn build_menu(&self, hidden: &[bool]) -> Option<AnyElement> {
        let build = self.menu.as_ref()?;
        let ids: Vec<ElementId> = self
            .entries
            .iter()
            .zip(hidden)
            .filter_map(|(entry, hidden)| match entry {
                Entry::Item(item) if *hidden => Some(item.id.clone()),
                _ => None,
            })
            .collect();
        (!ids.is_empty()).then(|| build(&ids))
    }
}

impl Element for Items {
    type RequestLayoutState = Laid;
    type PrepaintState = Placed;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        // Every entry in one strip laid out on its own, at its max-content
        // size: a row of items at their own sizes aligned along its cross
        // axis, or a column as wide as its widest item with every item
        // stretched to that width by default, as a grid's max-content track
        // lays them out.
        let entries: Vec<LayoutId> = self
            .entries
            .iter_mut()
            .map(|entry| entry.element().request_layout(window, cx))
            .collect();
        let strip = Style {
            display: Display::Flex,
            flex_direction: match self.axis {
                Axis::Horizontal => FlexDirection::Row,
                Axis::Vertical => FlexDirection::Column,
            },
            align_items: Some(self.align),
            gap: size(self.gap.into(), self.gap.into()),
            ..Style::default()
        };
        let strip = window.request_layout(strip, entries.iter().copied(), cx);
        window.compute_layout(strip, MAX_CONTENT, cx);
        let natural = window.layout_bounds(strip).size;
        let sizes = entries
            .iter()
            .map(|entry| window.layout_bounds(*entry).size)
            .collect();

        // The box asks for the room the whole strip takes, and may be shrunk
        // from it to nothing.
        let style = Style {
            flex_grow: 1.,
            flex_shrink: 1.,
            min_size: size(Length::from(px(0.)), Length::from(px(0.))),
            ..Style::default()
        };
        let layout = window.request_measured_layout(style, move |known, _, _, _| {
            size(
                known.width.unwrap_or(natural.width),
                known.height.unwrap_or(natural.height),
            )
        });
        let sizes = Laid { entries, sizes };
        (layout, sizes)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        laid: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let sizes = &laid.sizes;
        let available = self.along(bounds.size) - self.padding;

        // The menu's length is part of what must fit, and is known only once
        // it is built; the hidden items are what it is built from.
        let mut hidden = self.decide(sizes, available, px(0.));
        let mut menu = self.build_menu(&hidden);
        let mut menu_size = Size::default();
        if let Some(element) = menu.as_mut() {
            menu_size = element.layout_as_root(MAX_CONTENT, window, cx);
            let length = self.along(menu_size);
            let again = self.decide(sizes, available, length);
            if again != hidden {
                hidden = again;
                menu = self.build_menu(&hidden);
                if let Some(element) = menu.as_mut() {
                    menu_size = element.layout_as_root(MAX_CONTENT, window, cx);
                }
            }
        }

        // A divider is shown while an item of its group is.
        let groups_shown: Vec<SharedString> = self
            .entries
            .iter()
            .zip(&hidden)
            .filter_map(|(entry, hidden)| match entry {
                Entry::Item(item) if !hidden => item.group.clone(),
                _ => None,
            })
            .collect();
        let shown: Vec<bool> = self
            .entries
            .iter()
            .zip(&hidden)
            .map(|(entry, hidden)| match entry {
                Entry::Item(_) => !hidden,
                Entry::Divider(divider) => groups_shown.contains(&divider.group),
            })
            .collect();

        // Each shown entry is moved from where the strip put it to where it
        // goes now, past the shown entries before it. Under RTL, horizontal
        // rows lay out from the right edge leftward and place the overflow menu
        // on the left.
        let mut offset = px(0.);
        let horizontal = self.axis == Axis::Horizontal;
        let rtl = horizontal && LayoutDirection::global(cx).is_rtl();
        let align = self.align;
        let cross_offset = |container: Pixels, item: Pixels, strip_offset: Pixels| match align {
            AlignItems::Center => (container - item) * 0.5,
            AlignItems::FlexEnd | AlignItems::End => container - item,
            AlignItems::Baseline => strip_offset,
            _ => px(0.),
        };
        let origin = |offset: Pixels, item_size: Size<Pixels>, strip_origin: Point<Pixels>| {
            if rtl {
                point(
                    bounds.right() - offset - item_size.width,
                    bounds.origin.y
                        + cross_offset(bounds.size.height, item_size.height, strip_origin.y),
                )
            } else if horizontal {
                point(
                    bounds.origin.x + offset,
                    bounds.origin.y
                        + cross_offset(bounds.size.height, item_size.height, strip_origin.y),
                )
            } else {
                point(
                    bounds.origin.x
                        + cross_offset(bounds.size.width, item_size.width, strip_origin.x),
                    bounds.origin.y + offset,
                )
            }
        };
        let (axis, gap) = (self.axis, self.gap);
        for (index, entry) in self.entries.iter_mut().enumerate() {
            if !shown[index] {
                continue;
            }
            let measured = laid.sizes[index];
            let from = window.with_absolute_element_offset(Point::default(), |window| {
                window.layout_bounds(laid.entries[index]).origin
            });
            let target = origin(offset, measured, from);
            window.with_absolute_element_offset(
                point(target.x - from.x, target.y - from.y),
                |window| entry.element().prepaint(window, cx),
            );
            offset += match axis {
                Axis::Horizontal => measured.width,
                Axis::Vertical => measured.height,
            } + gap;
        }
        if let Some(element) = menu.as_mut() {
            element.prepaint_at(origin(offset, menu_size, Point::default()), window, cx);
        }
        Placed { shown, menu }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        placed: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        for (entry, shown) in self.entries.iter_mut().zip(&placed.shown) {
            if *shown {
                entry.element().paint(window, cx);
            }
        }
        if let Some(menu) = placed.menu.as_mut() {
            menu.paint(window, cx);
        }
    }
}

/// An item as the algorithm sees it.
#[derive(Clone, Debug)]
struct Candidate {
    length: f32,
    priority: i32,
    pinned: bool,
    group: Option<SharedString>,
}

/// Fluent's `overflowManager`, from every item visible: one flag per
/// candidate, true when it is hidden.
fn hide(
    candidates: &[Candidate],
    dividers: &[(SharedString, f32)],
    available: f32,
    menu: f32,
    direction: OverflowDirection,
    minimum_visible: usize,
) -> Vec<bool> {
    let mut hidden = vec![false; candidates.len()];

    // The order items are hidden in: lowest priority first, and among equals
    // the last (or, from the start, the first) first. Showing goes the other
    // way. Pinned items are never hidden.
    let rank = |index: usize| {
        let position = match direction {
            OverflowDirection::End => -(index as i64),
            OverflowDirection::Start => index as i64,
        };
        (candidates[index].priority, position)
    };
    let occupied = |hidden: &[bool]| {
        let items: f32 = candidates
            .iter()
            .zip(hidden)
            .filter(|(_, hidden)| !**hidden)
            .map(|(candidate, _)| candidate.length)
            .sum();
        let dividers: f32 = dividers
            .iter()
            .filter(|(group, _)| {
                candidates
                    .iter()
                    .zip(hidden)
                    .any(|(candidate, hidden)| !hidden && candidate.group.as_ref() == Some(group))
            })
            .map(|(_, length)| length)
            .sum();
        let menu = if hidden.contains(&true) { menu } else { 0. };
        items + dividers + menu
    };
    let count = |hidden: &[bool], value: bool| hidden.iter().filter(|h| **h == value).count();

    for _ in 0..2 {
        loop {
            let invisible = count(&hidden, true);
            let room = occupied(&hidden) < available && invisible > 0;
            if !(room || invisible == 1) {
                break;
            }
            let Some(next) = (0..candidates.len())
                .filter(|index| hidden[*index])
                .max_by_key(|index| rank(*index))
            else {
                break;
            };
            hidden[next] = false;
        }
        while occupied(&hidden) > available && count(&hidden, false) > minimum_visible {
            let Some(next) = (0..candidates.len())
                .filter(|index| !hidden[*index] && !candidates[*index].pinned)
                .min_by_key(|index| rank(*index))
            else {
                break;
            };
            hidden[next] = true;
        }
    }
    hidden
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The reference page's bar: New (pinned), Open, a divider, Save
    /// (priority 2), Print and Share, every button 96px along a row.
    fn bar(length: f32) -> (Vec<Candidate>, Vec<(SharedString, f32)>) {
        let item = |priority, pinned, group: &str| Candidate {
            length,
            priority,
            pinned,
            group: Some(group.to_string().into()),
        };
        (
            vec![
                item(1, true, "source"),
                item(1, false, "source"),
                item(2, false, "output"),
                item(1, false, "output"),
                item(1, false, "output"),
            ],
            vec![("output".into(), if length > 50. { 24. } else { 1. })],
        )
    }

    #[test]
    fn a_wide_row_hides_nothing() {
        let (items, dividers) = bar(96.);
        let hidden = hide(&items, &dividers, 566., 32., OverflowDirection::End, 1);
        assert_eq!(hidden, [false; 5]);
    }

    #[test]
    fn a_narrow_row_hides_from_its_end() {
        let (items, dividers) = bar(96.);
        let hidden = hide(&items, &dividers, 371., 32., OverflowDirection::End, 1);
        assert_eq!(hidden, [false, false, false, true, true]);
    }

    #[test]
    fn a_narrow_row_hides_from_its_start() {
        let (items, dividers) = bar(96.);
        let hidden = hide(&items, &dividers, 371., 32., OverflowDirection::Start, 1);
        assert_eq!(hidden, [false, true, false, true, false]);
    }

    #[test]
    fn a_short_column_keeps_the_pinned_and_the_higher_priority() {
        let (items, dividers) = bar(32.);
        for direction in [OverflowDirection::Start, OverflowDirection::End] {
            let hidden = hide(&items, &dividers, 116., 32., direction, 1);
            assert_eq!(hidden, [false, true, false, true, true]);
        }
    }

    #[test]
    fn one_hidden_item_takes_the_menus_place() {
        // Two 40px items in 75px: hiding one for a 40px menu gains nothing,
        // so the second is shown again and hidden again; it ends hidden.
        let items = vec![
            Candidate {
                length: 40.,
                priority: 0,
                pinned: false,
                group: None,
            };
            2
        ];
        let hidden = hide(&items, &[], 75., 30., OverflowDirection::End, 0);
        assert_eq!(hidden, [false, true]);
        // With no room even for one item and the menu, both go.
        let hidden = hide(&items, &[], 35., 30., OverflowDirection::End, 0);
        assert_eq!(hidden, [true, true]);
    }
}
