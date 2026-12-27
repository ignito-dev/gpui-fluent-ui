//! StatusBar: the strip along the bottom of a window that reports current
//! workspace state, selection counts, and view controls, and lets some of
//! them be changed.
//!
//! WinUI has no status bar; the models are Win32's and WPF's status bars and
//! the bottom strip shown in Windows 11 desktop apps such as File Explorer
//! ("24 items │ 3 items selected" at the start, "100% │ Grid view │ Synced"
//! at the end). The bar is a row of [`StatusItem`]s in two groups, one at the
//! start and one at the end. An item is text, or a button that does something
//! or opens a menu above the bar.
//!
//! Nothing here is new drawing. A bar with something to press is Fluent's
//! small [`Toolbar`], whose Base behaviour gives it one tab stop per item and
//! the arrow keys between them. A pressable item is Fluent's subtle small
//! [`Button`] without its minimum width, and an item with a menu is that
//! button as the trigger of a [`Menu`] anchored above the bar. What the bar
//! adds is its 32px strip, the text items and the separators between items.
//!
//! The bar reports; it does not keep. Counts, zoom level and sync status are
//! the application's, given as each item's text, and a press is reported
//! through the item's [`on_click`](StatusItem::on_click) or its menu's items.

use std::rc::Rc;

use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::{LogicalStyledExt as _, StyledExt as _, TestSupportExt as _};
use gpui_kit::{
    AnyElement, App, ClickEvent, ElementId, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Window, div, prelude::FluentBuilder as _, px,
};

use crate::size::resolve_control_size;
use crate::{Button, FluentSize, Icon, Menu, MenuList, Sizable, Text, TextRole, Toolbar};

/// The element ids of a status bar's parts, below the bar's own id.
///
/// With `test-support` each part is observed under its id, so a UI test can
/// find the box the part was laid out at. An item is observed under its own
/// id, inside the group it is in.
pub mod part {
    /// The group of items at the start of the bar.
    pub const START: &str = "start";
    /// The group of items at the end of the bar.
    pub const END: &str = "end";
    /// The line between two items, numbered from 0 within its group:
    /// `(part::SEPARATOR, 0)` is the first of the group's lines.
    pub const SEPARATOR: &str = "separator";
    /// A text item's glyph, below the item's id.
    pub const ICON: &str = "glyph";
    /// A text item's text, below the item's id.
    pub const LABEL: &str = "label";
}

/// What a screen reader calls a bar that is given no name of its own.
const DEFAULT_LABEL: &str = "Status bar";

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// What a status item does when it is pressed.
enum Action {
    /// Nothing: the item is text.
    None,
    /// Calls the application.
    Click(ClickHandler),
    /// Opens a menu.
    Menu(Box<MenuList>),
}

/// One item of a [`StatusBar`]: text, or a button that does something or
/// opens a menu.
///
/// Text items are text and nothing more: not a tab stop, and read as text.
/// An item given [`on_click`](Self::on_click) or [`menu`](Self::menu) is a
/// subtle small button, a tab stop of its bar.
#[derive(IntoElement)]
#[must_use]
pub struct StatusItem {
    id: ElementId,
    text: SharedString,
    icon: Option<Icon>,
    action: Action,
    min_width: Option<Pixels>,
    disabled: bool,
    accessibility_label: Option<SharedString>,
}

impl StatusItem {
    /// An item that shows `text`.
    pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            icon: None,
            action: Action::None,
            min_width: None,
            disabled: false,
            accessibility_label: None,
        }
    }

    /// A glyph before the text: 12px on an informational text item and 20px
    /// (small button size) on a pressable item.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Makes the item a button that calls `handler` when it is pressed, by
    /// the pointer, Enter or Space.
    ///
    /// The item handles the click: a clickable row the bar is in is not
    /// activated as well.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.action = Action::Click(Rc::new(handler));
        self
    }

    /// Makes the item a button that opens `menu` above the bar: a zoom level,
    /// view layout, or sort order to choose from.
    pub fn menu(mut self, menu: MenuList) -> Self {
        self.action = Action::Menu(Box::new(menu));
        self
    }

    /// Sets a minimum width for the item so a readout whose text changes length
    /// does not shift its neighbours. Text keeps its existing alignment within
    /// the item (start-aligned on a text item, centred on a pressable item),
    /// and longer text still expands past the minimum.
    ///
    /// An item with a minimum width does not shrink below it, so on a bar too
    /// narrow for its items it overflows where an item without one would
    /// shrink.
    pub fn with_min_width(mut self, width: Pixels) -> Self {
        self.min_width = Some(width);
        self
    }

    /// Draws a pressable item disabled; it cannot be pressed or focused. A
    /// text item is drawn as it is.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// What a screen reader reads in place of the text, for an item whose
    /// text is terse: "Change zoom level" for "100%".
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// The text shown.
    pub fn text(&self) -> &SharedString {
        &self.text
    }

    /// Whether the item can be pressed: it has a handler or a menu.
    pub fn is_pressable(&self) -> bool {
        !matches!(self.action, Action::None)
    }

    /// Whether the item opens a menu.
    pub fn has_menu(&self) -> bool {
        matches!(self.action, Action::Menu(_))
    }

    /// Whether a pressable item is drawn disabled.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    fn render_with_size(self, effective_size: FluentSize, cx: &mut App) -> AnyElement {
        let theme = cx.fluent();
        let is_small = effective_size == FluentSize::Small;
        // Informational text items use a 12px glyph (caption1 size); pressable
        // items are small subtle buttons and use Button's small 20px glyph,
        // 16px where the bar itself is small in a compact application.
        let glyph_edge = theme.typography.caption_1.size;
        let item_px = if is_small {
            theme.spacing.horizontal.s_nudge
        } else {
            theme.spacing.horizontal.s
        };

        let min_width = self.min_width.map(|w| w.max(px(0.)));

        let button = |id: ElementId, icon: Option<Icon>| {
            Button::new(id)
                .subtle()
                .with_size(FluentSize::Small)
                .icon_tier(effective_size)
                .when(is_small, |button| button.px(item_px))
                // A status bar's items are as wide as their text by default,
                // shrinking rather than overflowing when the bar is narrow,
                // unless `with_min_width` reserves a minimum width.
                .with_min_width(min_width.unwrap_or(px(0.)))
                .when(min_width.is_none(), |button| button.min_w_0())
                .flex_shrink(1.)
                .label(self.text.clone())
                .when_some(icon, |button, icon| button.icon(icon))
                .disabled(self.disabled)
                .when_some(self.accessibility_label.clone(), |button, label| {
                    button.accessibility_label(label)
                })
        };

        match self.action {
            Action::Click(handler) => button(self.id, self.icon)
                .on_click(move |event, window, cx| handler(event, window, cx))
                .into_any_element(),
            Action::Menu(list) => div()
                .flex()
                .flex_shrink(1.)
                .when_some(min_width, |item, width| item.min_w(width))
                .when(min_width.is_none(), |item| item.min_w_0())
                .child(
                    Menu::new(ElementId::from((self.id.clone(), "menu")))
                        .with_size(effective_size)
                        .trigger(button(self.id, self.icon))
                        .list(*list)
                        .open_above(true),
                )
                .into_any_element(),
            Action::None => {
                let foreground = theme.colors.neutral_foreground_2;
                div()
                    .id(self.id)
                    .test_support()
                    .flex_row_dir(cx)
                    .flex_shrink(1.)
                    .when_some(min_width, |item, width| item.min_w(width))
                    .when(min_width.is_none(), |item| item.min_w_0())
                    .overflow_hidden()
                    .items_center()
                    .gap(theme.spacing.horizontal.xs)
                    .px(item_px)
                    .when_some(self.icon, |item, icon| {
                        item.child(
                            div()
                                .id(part::ICON)
                                .test_support()
                                .flex()
                                .flex_none()
                                .child(icon.into_svg(glyph_edge, foreground)),
                        )
                    })
                    // Text is a label node of its own whose value is its
                    // string; a name given in its place is a value too, as
                    // a screen reader names a label by its value.
                    .when_some(self.accessibility_label.clone(), |item, label| {
                        item.role(Role::Label).aria_value(label)
                    })
                    .child(
                        Text::new(self.text)
                            .with_id(part::LABEL)
                            .presentational(self.accessibility_label.is_some())
                            .with_role(TextRole::Caption1)
                            .with_color(foreground)
                            .wrap(false)
                            .truncate()
                            .min_w_0()
                            .flex_shrink(1.),
                    )
                    .into_any_element()
            }
        }
    }
}

impl RenderOnce for StatusItem {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        self.render_with_size(FluentSize::Medium, cx)
    }
}

/// A Fluent status bar: a 32px strip along the bottom of a window, with a
/// group of [`StatusItem`]s at its start and another at its end.
///
/// Give it the window's full width. With a pressable item it is a toolbar
/// to assistive technology, named "Status bar" unless it is given a name,
/// with one tab stop per pressable item and Left and Right between them;
/// with none it is a named group of text. It is not a live region: a
/// status bar that announced every selection or progress tick would interrupt
/// the user. An application that wants a change announced announces it.
///
/// ```ignore
/// StatusBar::new("status")
///     .start(StatusItem::new("items", "24 items")
///         .accessibility_label("Show item summary")
///         .on_click(show_summary))
///     .start(StatusItem::new("selection", "3 items selected"))
///     .end(StatusItem::new("zoom", "100%").menu(zoom_levels))
///     .end(StatusItem::new("sync", "Synced").on_click(open_sync))
///     .separators(true)
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct StatusBar {
    id: ElementId,
    start: Vec<StatusItem>,
    end: Vec<StatusItem>,
    separators: bool,
    size: Option<FluentSize>,
    accessibility_label: Option<SharedString>,
    style: StyleRefinement,
}

impl StatusBar {
    /// An empty bar.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            start: Vec::new(),
            end: Vec::new(),
            separators: false,
            size: None,
            accessibility_label: None,
            style: StyleRefinement::default(),
        }
    }

    /// Adds an item to the group at the start of the bar, after any there.
    pub fn start(mut self, item: StatusItem) -> Self {
        self.start.push(item);
        self
    }

    /// Adds an item to the group at the end of the bar, after any there.
    pub fn end(mut self, item: StatusItem) -> Self {
        self.end.push(item);
        self
    }

    /// Draws a line between each two items of a group.
    pub fn separators(mut self, separators: bool) -> Self {
        self.separators = separators;
        self
    }

    /// Names the bar for assistive technology, in place of "Status bar".
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Whether lines are drawn between items.
    pub fn has_separators(&self) -> bool {
        self.separators
    }

    /// Whether any item can be pressed, which makes the bar a toolbar.
    pub fn has_pressable_items(&self) -> bool {
        self.start
            .iter()
            .chain(&self.end)
            .any(StatusItem::is_pressable)
    }

    /// Explicit size tier set via [`Sizable`], or `None` when the bar follows
    /// [`control_size`](crate::control_size).
    pub fn size(&self) -> Option<FluentSize> {
        self.size
    }
}

impl Sizable for StatusBar {
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = Some(size);
        self
    }
}

impl Styled for StatusBar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for StatusBar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        // StatusBar has Medium (32px strip) and Small (28px strip); Large
        // resolves to Medium as neither Fluent nor WinUI defines a larger
        // status bar tier.
        let effective_size = match resolve_control_size(self.size, cx) {
            FluentSize::Small => FluentSize::Small,
            FluentSize::Medium | FluentSize::Large => FluentSize::Medium,
        };
        let is_small = effective_size == FluentSize::Small;
        let (height, gap, bar_px, separator_height, separator_color, thin, bg) = {
            let theme = cx.fluent();
            let colors = &theme.colors;
            // Medium: 24px small button + 2 × spacingVerticalXS (4px) = 32px.
            // Small:  24px small button + 2 × spacingVerticalXXS (2px) = 28px,
            // centring 24px buttons (2px clear of the 1px top stroke), 16px
            // text and 12px separators on whole pixels.
            let vertical_pad = if is_small {
                theme.spacing.vertical.xxs
            } else {
                theme.spacing.vertical.xs
            };
            let gap = if is_small {
                theme.spacing.horizontal.xxs
            } else {
                theme.spacing.horizontal.xs
            };
            (
                FluentSize::Small.control_height() + vertical_pad * 2.,
                gap,
                theme.spacing.horizontal.xs,
                theme.spacing.vertical.m,
                colors.neutral_stroke_2,
                theme.stroke.thin,
                colors.neutral_background_2,
            )
        };
        let separators = self.separators;
        let toolbar = self.has_pressable_items();
        let label = self
            .accessibility_label
            .unwrap_or_else(|| DEFAULT_LABEL.into());

        let mut group = |id: &'static str, items: Vec<StatusItem>| {
            let count = items.len();
            let mut children = Vec::with_capacity(count * 2);
            for (index, item) in items.into_iter().enumerate() {
                children.push(item.render_with_size(effective_size, cx));
                if separators && index + 1 < count {
                    children.push(
                        div()
                            .id((part::SEPARATOR, index))
                            .test_support()
                            .flex_none()
                            .w(thin)
                            .h(separator_height)
                            .bg(separator_color)
                            .into_any_element(),
                    );
                }
            }
            div()
                .id(id)
                .test_support()
                .flex_row_dir(cx)
                .flex_shrink(1.)
                .min_w_0()
                .items_center()
                .gap(gap)
                .children(children)
        };
        let start = group(part::START, self.start);
        let end = group(part::END, self.end);

        // Drawn as an absolute hairline along the top edge so the row centres
        // 24px buttons, 16px text lines and 12px separators on whole pixels
        // rather than 0.5px halves.
        let top_border = div()
            .id("top-border")
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(thin)
            .bg(separator_color);

        // A bar with something to press is Fluent's small toolbar, which pads
        // its row by spacingHorizontalXS at the ends and nothing above and
        // below; a bar of text is padded the same.
        if toolbar {
            Toolbar::new(self.id)
                .with_size(FluentSize::Small)
                .accessibility_label(label)
                .relative()
                .justify_between()
                .gap(gap)
                .h(height)
                .overflow_hidden()
                .bg(bg)
                .child(top_border)
                .child(start)
                .child(end)
                .refine_style(&self.style)
                .into_any_element()
        } else {
            div()
                .id(self.id)
                .test_support()
                .relative()
                .flex_row_dir(cx)
                .items_center()
                .justify_between()
                .gap(gap)
                .px(bar_px)
                .h(height)
                .overflow_hidden()
                .bg(bg)
                .child(top_border)
                .child(start)
                .child(end)
                .role(Role::Group)
                .aria_label(label)
                .refine_style(&self.style)
                .into_any_element()
        }
    }
}
