//! Button: an action a person takes with a click, Enter or Space.

use std::ops::Range;
use std::rc::Rc;

use fluent_assets::IconName;
use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::base::{LogicalStyledExt as _, Selectable, TestSupportExt as _};
use gpui_kit::{
    AnyElement, App, Bounds, ClickEvent, Element, ElementId, FocusHandle, FontWeight,
    GlobalElementId, Hsla, InspectorElementId, InteractiveElement as _, IntoElement, LayoutId,
    ParentElement as _, Pixels, RenderOnce, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, TextAlign, TextRun, Toggled, UnderlineStyle, Window, accesskit,
    canvas, div, prelude::FluentBuilder as _, px,
};
use smallvec::SmallVec;

use crate::access_key::AccessKey;
use crate::icon::IconSlot;
use crate::pointer::{GroupPressStyle as _, Hover, HoverStyle as _};
#[cfg(feature = "splitbutton")]
use crate::splitbutton::{self, Half};
use crate::{
    FluentSize, Icon, IconPosition, Sizable, Spinner, SpinnerSize, Text, TextRole, TextWeight,
    focus::{inner_focus_ring, is_focus_visible, outline},
    paint::border_on,
    text::named_content,
};

/// The group a button's glyphs follow its pointer state through.
///
/// One name serves every button: a group resolves to the nearest ancestor
/// carrying it, which for a glyph is always its own button.
const BUTTON_GROUP: &str = "fluent-button";

/// The element ids of a button's parts, below the button's own id.
///
/// With `test-support` each part is observed under its id, so a UI test or
/// the screenshot harness can find the box the part was laid out at.
pub mod part {
    /// The glyph: the box Fluent UI React calls the button's `icon` slot.
    pub const ICON: &str = "glyph";
    /// The label's text box.
    pub const LABEL: &str = "label";
    /// Inside [`ICON`], on a subtle or transparent button that was given a
    /// [`selected_icon`](super::Button::selected_icon): the glyph shown while
    /// the pointer is away.
    pub const ICON_AT_REST: &str = "glyph-rest";
    /// Beside [`ICON_AT_REST`]: the selected glyph, shown while the button is
    /// hovered or pressed.
    pub const ICON_UNDER_POINTER: &str = "glyph-pointer";
    /// On a [`loading`](super::Button::loading) button, inside [`ICON`]: the
    /// spinner.
    pub const SPINNER: &str = "loading-spinner";
    /// On a [`menu_button`](super::Button::menu_button), after the label:
    /// the chevron's slot, which Fluent UI React calls `menuIcon`.
    pub const MENU_ICON: &str = "menu-icon";
    /// Inside [`MENU_ICON`]: the chevron's drawing.
    pub const MENU_ICON_GLYPH: &str = "menu-icon-glyph";
    /// On a selected primary button drawn in the
    /// [accessible style](super::Button::selected_accessible): the inner
    /// stroke.
    pub const INNER_STROKE: &str = "inner-stroke";
}

pub(crate) type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// How prominent a button is in its decision area.
///
/// Fluent 2 uses appearance to rank actions, not to decorate them: exactly one
/// primary per decision area, and the quieter appearances for everything else.
/// `Subtle` and `Transparent` differ only in what they do on hover — subtle
/// takes a neutral background, transparent keeps none and turns its label
/// brand-coloured.
///
/// Fluent may add an appearance, so a `match` on this outside the library
/// needs a wildcard arm.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ButtonAppearance {
    /// The default: a neutral filled button with a stroke.
    #[default]
    Secondary,
    /// The decision area's commit action, in the brand colour.
    Primary,
    /// A stroke with no fill.
    Outline,
    /// No fill or stroke until hovered.
    Subtle,
    /// No fill or stroke at all.
    Transparent,
}

/// A button's corner treatment.
///
/// Fluent may add a shape, so a `match` on this outside the library needs a
/// wildcard arm.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ButtonShape {
    /// Fluent's medium corner radius.
    #[default]
    Rounded,
    /// A pill, or a circle when the button is icon-only.
    Circular,
    /// Square corners.
    Square,
}

/// A Fluent 2 button.
///
/// Behaviour — pointer and keyboard activation, focus, disabled handling and
/// the accessibility role — belongs to [`gpui_kit::base::Button`]; this type
/// owns only Fluent's presentation. State is supplied by the caller, so a
/// button never holds any.
#[derive(IntoElement)]
#[must_use]
pub struct Button {
    id: ElementId,
    appearance: ButtonAppearance,
    size: Option<FluentSize>,
    /// The size of the control the button is a part of, where that is what
    /// its icons follow in a compact application.
    icon_tier: Option<FluentSize>,
    shape: ButtonShape,
    label: Option<SharedString>,
    wrap_label: bool,
    icon: Option<Icon>,
    icon_element: Option<AnyElement>,
    selected_icon: Option<Icon>,
    icon_position: IconPosition,
    label_weight: Option<TextWeight>,
    /// Labels the button keeps room for, besides its own.
    label_room: SmallVec<[SharedString; 4]>,
    min_width: Option<Pixels>,
    disabled: bool,
    disabled_focusable: bool,
    loading: bool,
    /// `None` for a button that has no selected state to announce.
    selected: Option<bool>,
    selected_accessible: bool,
    menu_button: bool,
    /// `None` for a button that opens nothing.
    expanded: Option<bool>,
    access_key: Option<AccessKey>,
    /// Set on the two halves of a `SplitButton`.
    #[cfg(feature = "splitbutton")]
    split_half: Option<Half>,
    /// On a split button's primary half: whether the pointer is on either
    /// half, which the line between them follows.
    #[cfg(feature = "splitbutton")]
    split_hovered: bool,
    /// A split button's own glyph in place of a menu button's chevron.
    #[cfg(feature = "splitbutton")]
    split_menu_icon: Option<Icon>,
    on_click: Option<ClickHandler>,
    accessibility_label: Option<SharedString>,
    accessibility_description: Option<SharedString>,
    focus_handle: Option<FocusHandle>,
    tab_index: isize,
    tab_stop: bool,
    focus_on_press: bool,
    focus_on_access_key: Option<bool>,
    style: StyleRefinement,
    children: SmallVec<[AnyElement; 1]>,
    /// A child drawn from whether the pointer is on the button, after
    /// `children`: see [`Button::hover_child`].
    hover_child: Option<Box<dyn FnOnce(bool) -> AnyElement>>,
}

impl Button {
    /// A secondary, medium button with no label or glyph yet.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            appearance: ButtonAppearance::default(),
            size: None,
            icon_tier: None,
            shape: ButtonShape::default(),
            label: None,
            wrap_label: false,
            icon: None,
            icon_element: None,
            selected_icon: None,
            icon_position: IconPosition::default(),
            label_weight: None,
            label_room: SmallVec::new(),
            min_width: None,
            disabled: false,
            disabled_focusable: false,
            loading: false,
            selected: None,
            selected_accessible: false,
            menu_button: false,
            expanded: None,
            access_key: None,
            #[cfg(feature = "splitbutton")]
            split_half: None,
            #[cfg(feature = "splitbutton")]
            split_hovered: false,
            #[cfg(feature = "splitbutton")]
            split_menu_icon: None,
            on_click: None,
            accessibility_label: None,
            accessibility_description: None,
            focus_handle: None,
            tab_index: 0,
            tab_stop: true,
            focus_on_press: true,
            focus_on_access_key: None,
            style: StyleRefinement::default(),
            children: SmallVec::new(),
            hover_child: None,
        }
    }

    /// Sets the button's label.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Lets the label wrap and the button grow taller when its width is constrained.
    pub fn wrap_label(mut self, wrap: bool) -> Self {
        self.wrap_label = wrap;
        self
    }

    /// Sets the glyph shown before the label.
    ///
    /// Without a label the button becomes icon-only: a square of the size
    /// tier's control height, and it needs an
    /// [`accessibility_label`](Self::accessibility_label).
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Puts any element in the glyph's place, such as a
    /// [`Spinner`], instead of an [`icon`](Self::icon).
    ///
    /// The element is centred in a square the size of the tier's glyph, and
    /// may be larger than it, as a tiny spinner is on a small button. A
    /// colour set on it stays in every state, also while the button is
    /// disabled, and an `svg()` needs one. An SVG of your own belongs in
    /// [`icon`](Self::icon), as [`Icon::from_svg`] or [`Icon::from_path`].
    /// Without a label the button is icon-only, as with
    /// [`icon`](Self::icon).
    pub fn icon_element(mut self, element: impl IntoElement) -> Self {
        self.icon_element = Some(element.into_any_element());
        self
    }

    /// Sets the glyph that takes the place of [`icon`](Self::icon) while the
    /// button is selected, usually the icon's filled variant.
    ///
    /// A subtle or transparent button also shows it under the pointer and
    /// while pressed. This is what a bundled icon does on a Fluent button
    /// (`bundleIcon(Filled, Regular)`); without it the one glyph stays in
    /// every state. It does nothing on a button with no
    /// [`icon`](Self::icon).
    pub fn selected_icon(mut self, icon: impl Into<Icon>) -> Self {
        self.selected_icon = Some(icon.into());
        self
    }

    /// Puts the glyph before the label, which is the default, or after it.
    ///
    /// Fluent reserves [`IconPosition::After`] for a glyph that describes
    /// what activation does to something else. A
    /// [`menu_button`](Self::menu_button) has its chevron after the label
    /// already, and keeps its glyph before it whatever this says.
    pub fn with_icon_position(mut self, position: IconPosition) -> Self {
        self.icon_position = position;
        self
    }

    /// Which side of the label the glyph is on.
    pub fn icon_position(&self) -> IconPosition {
        self.icon_position
    }

    /// Sets the label in `weight` instead of the size tier's own: semibold,
    /// or regular on a small button.
    ///
    /// For a button that reads as content, such as a row's title, where
    /// Fluent's semibold would make every row shout.
    pub fn label_weight(mut self, weight: TextWeight) -> Self {
        self.label_weight = Some(weight);
        self
    }

    /// Keeps the label's room as wide as the widest of `labels`, measured
    /// in the label's own type, whichever label the button shows.
    ///
    /// For a button whose label names a current choice, such as a menu
    /// button reading "Light" or "Dark": the button stays one width as the
    /// choice changes, so nothing beside it moves. The label sits at the
    /// start of its room.
    pub fn label_room<S: Into<SharedString>>(
        mut self,
        labels: impl IntoIterator<Item = S>,
    ) -> Self {
        self.label_room = labels.into_iter().map(Into::into).collect();
        self
    }

    /// Replaces the size tier's minimum width: 96px, or 64px on a small
    /// button.
    ///
    /// For a button with a short label in a tight row, which the tier's
    /// minimum would pad out. An icon-only button is always a square and
    /// ignores this.
    pub fn with_min_width(mut self, min_width: Pixels) -> Self {
        self.min_width = Some(min_width);
        self
    }

    /// Sets the appearance.
    pub fn with_appearance(mut self, appearance: ButtonAppearance) -> Self {
        self.appearance = appearance;
        self
    }

    /// The decision area's commit action.
    pub fn primary(self) -> Self {
        self.with_appearance(ButtonAppearance::Primary)
    }

    /// A stroke with no fill.
    pub fn outline(self) -> Self {
        self.with_appearance(ButtonAppearance::Outline)
    }

    /// No fill or stroke until hovered.
    pub fn subtle(self) -> Self {
        self.with_appearance(ButtonAppearance::Subtle)
    }

    /// No fill or stroke at all.
    pub fn transparent(self) -> Self {
        self.with_appearance(ButtonAppearance::Transparent)
    }

    /// Sets the corner treatment.
    pub fn with_shape(mut self, shape: ButtonShape) -> Self {
        self.shape = shape;
        self
    }

    /// A pill, or a circle when the button is icon-only.
    pub fn circular(self) -> Self {
        self.with_shape(ButtonShape::Circular)
    }

    /// Prevents pointer and keyboard activation.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether the button is disabled.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// Draws and announces the button as disabled, and refuses activation,
    /// but keeps it a tab stop: Fluent's `disabledFocusable`.
    ///
    /// For a button whose reason for being unavailable is worth finding by
    /// keyboard, such as one a `Tooltip` explains. Focus
    /// shows its ring as usual; Enter, Space and the pointer do nothing.
    pub fn disabled_focusable(mut self, disabled_focusable: bool) -> Self {
        self.disabled_focusable = disabled_focusable;
        self
    }

    /// Whether the button is disabled but still a tab stop.
    pub fn is_disabled_focusable(&self) -> bool {
        self.disabled_focusable
    }

    /// Shows that the button's action is under way: a tiny
    /// [`Spinner`] in the glyph's place, as Fluent's Loading
    /// story composes it.
    ///
    /// The button keeps the look it has at rest and stops answering the
    /// pointer, Enter and Space, but stays a tab stop so focus is not lost
    /// from under the person who pressed it. It is announced as disabled:
    /// GPUI has no "busy" property, so say what is happening in the label
    /// (`"Saving"`). The spinner replaces any [`icon`](Self::icon), and is
    /// named by the button's name, as every spinner must be named.
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// Whether the button is showing that its action is under way.
    pub fn is_loading(&self) -> bool {
        self.loading
    }

    /// Makes this a toggle button and sets whether it is on.
    ///
    /// A selected button keeps Fluent's selected appearance, and assistive
    /// technology hears a toggle button that is pressed or not pressed: what
    /// `aria-pressed` says on the web, where this is Fluent's `ToggleButton`.
    ///
    /// Calling this at all is what makes the button a toggle, so pass the
    /// state both ways, `selected(is_bold)`, and do not call it on a button
    /// that never has a selected state: `selected(false)` is announced as
    /// "not pressed", which a plain button must not be.
    ///
    /// For a button that opens a menu or a popover use
    /// [`expanded`](Self::expanded), which is announced as what it is.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = Some(selected);
        self
    }

    /// Whether the button is a toggle that is on.
    pub fn is_selected(&self) -> bool {
        self.selected == Some(true)
    }

    /// Draws the selected state in Fluent's more contrasting style: the brand
    /// fill in every appearance, and on a primary button an inner stroke.
    ///
    /// This is `ToggleButton`'s `isAccessible`. Use it where the glyph does
    /// not tell selected from not selected, since the usual selected colours
    /// are close to the resting ones. It changes nothing while the button is
    /// not [`selected`](Self::selected).
    pub fn selected_accessible(mut self, accessible: bool) -> Self {
        self.selected_accessible = accessible;
        self
    }

    /// Whether the selected state is drawn in the accessible style.
    pub fn is_selected_accessible(&self) -> bool {
        self.selected_accessible
    }

    /// Says the button opens something, and whether that is open now.
    ///
    /// Assistive technology hears expanded or collapsed: what
    /// `aria-expanded` says on the web. A plain button looks the same either
    /// way, as Fluent's `Button` does: the surface it opened is what shows
    /// that it is open. A [`menu_button`](Self::menu_button) takes its
    /// selected look while expanded. A popover or menu sets this on its
    /// trigger itself, through [`Selectable::open`].
    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = Some(expanded);
        self
    }

    /// Whether the button has opened something that is still open.
    pub fn is_expanded(&self) -> bool {
        self.expanded == Some(true)
    }

    /// Sets the label exposed to accessibility clients.
    ///
    /// Required for an icon-only button, whose glyph has no text.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Sets a description exposed to accessibility clients: more about the
    /// button than its name says, read after the name.
    ///
    /// A `Tooltip` that describes a button sets this
    /// itself.
    pub fn accessibility_description(mut self, description: impl Into<SharedString>) -> Self {
        self.accessibility_description = Some(description.into());
        self
    }

    /// Uses a caller-owned focus handle.
    pub fn track_focus(mut self, handle: &FocusHandle) -> Self {
        self.focus_handle = Some(handle.clone());
        self
    }

    /// Sets the focus traversal index.
    pub fn tab_index(mut self, tab_index: isize) -> Self {
        self.tab_index = tab_index;
        self
    }

    /// Sets whether Tab stops on the button. A button that is not a tab stop
    /// can still be focused by the pointer or through its handle.
    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.tab_stop = tab_stop;
        self
    }

    /// Whether a pointer press — and, unless [`focus_on_access_key`](Self::focus_on_access_key)
    /// says otherwise, the button's [`access_key`](Self::access_key) — moves
    /// focus to the button. It does by default.
    ///
    /// With `false` the button still shows its pressed look and still runs its
    /// click, but focus stays where it was, as WinUI's
    /// `FrameworkElement.AllowFocusOnInteraction` set to `false` does: for a
    /// command that acts on something else, such as a formatting button in a
    /// toolbar that must not take focus from the text it formats. Tab and
    /// Enter/Space activation still focus the button. Use
    /// [`focus_on_access_key`](Self::focus_on_access_key) when only the access
    /// key should leave focus where it is while a click still focuses the
    /// button.
    pub fn focus_on_press(mut self, focus_on_press: bool) -> Self {
        self.focus_on_press = focus_on_press;
        self
    }

    /// Whether activating the button through its [`access_key`](Self::access_key)
    /// moves focus to the button. When unset, follows
    /// [`focus_on_press`](Self::focus_on_press) (`true` by default).
    ///
    /// With `false` the access key runs the button's click handler and leaves
    /// focus where it was, while a pointer click still moves focus to the
    /// button (so Space can press it again): for example, a "Find Next" button
    /// next to a search field. Where several controls share the same letter,
    /// the key still focuses each of them in turn.
    pub fn focus_on_access_key(mut self, focus_on_access_key: bool) -> Self {
        self.focus_on_access_key = Some(focus_on_access_key);
        self
    }

    /// Sets the activation handler for pointer, Enter and Space input.
    ///
    /// The button handles the click that activates it: a clickable row the
    /// button sits in is not activated as well.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// Makes this Fluent's `MenuButton`: a chevron after the content, and
    /// the selected look while [`expanded`](Self::expanded).
    ///
    /// Give it to a `Menu` as its trigger, which marks it
    /// expanded while the menu is open. Its glyph is always before the
    /// label. An icon-only menu button shows no chevron, as Fluent's does
    /// not.
    pub fn menu_button(mut self) -> Self {
        self.menu_button = true;
        self
    }

    /// Whether this is a menu button.
    pub fn is_menu_button(&self) -> bool {
        self.menu_button
    }

    /// Has the button's icons follow the density of the control it is a part
    /// of, which is of `size`, where the button keeps a size of its own.
    pub(crate) fn icon_tier(mut self, size: FluentSize) -> Self {
        self.icon_tier = Some(size);
        self
    }

    /// Makes this one half of a `SplitButton`: square
    /// on the side joined to the other half, and, on the menu half, with no
    /// border there and its chevron alone in Button's icon-only padding.
    #[cfg(feature = "splitbutton")]
    pub(crate) fn split_half(mut self, half: Half) -> Self {
        self.split_half = Some(half);
        self
    }

    /// On a split button's primary half: whether the pointer is on the
    /// split button, as its own [`Hover`] answers.
    #[cfg(feature = "splitbutton")]
    pub(crate) fn split_hovered(mut self, hovered: bool) -> Self {
        self.split_hovered = hovered;
        self
    }

    /// Adds a child drawn by `child` from whether the pointer is on the
    /// button, as the button's own [`Hover`] answers: a child that changes
    /// with the pointer draws from this, never from a `group_hover` of its
    /// own, which GPUI answers apart from the button's look.
    #[cfg(feature = "drawer")]
    pub(crate) fn hover_child(mut self, child: impl FnOnce(bool) -> AnyElement + 'static) -> Self {
        self.hover_child = Some(Box::new(child));
        self
    }

    /// On a split button's menu half: the glyph in place of the chevron.
    #[cfg(feature = "splitbutton")]
    pub(crate) fn split_menu_icon(mut self, icon: Icon) -> Self {
        self.split_menu_icon = Some(icon);
        self
    }

    /// The button's click handler, if any.
    #[cfg(feature = "dialog")]
    pub(crate) fn click_handler(&self) -> Option<ClickHandler> {
        self.on_click.clone()
    }

    /// Whether the button refuses activation (disabled, disabled-focusable, or
    /// loading).
    #[cfg(feature = "dialog")]
    pub(crate) fn is_inert(&self) -> bool {
        self.disabled || self.disabled_focusable || self.loading
    }

    /// The access key: Alt and the key press the button from anywhere in the
    /// window, as a click does. It is underlined in the label while Alt is
    /// held, and in a dialog, drawer or popover that the keyboard opened or
    /// Alt was pressed in, until that closes.
    ///
    /// Choose a character of the label, one no other control nearby has:
    /// where several have it, the key moves between them and presses none.
    /// The first occurrence in any case is underlined; a capital prefers
    /// itself, so `'A'` is the second word's in "Replace All", and a key alone
    /// in brackets, as in "開く(O)...", comes before both. An open
    /// dialog, drawer or popover with focus has its keys to itself or before
    /// the page's, and a `MenuBar`'s come last. The keys of the page and the
    /// bar come after the application's own bindings of the keystroke. Those of
    /// an open surface come before them, unless what has focus inside it
    /// handles the binding itself.
    ///
    /// It needs GPUI Kit's `Root` as the window's root, and does nothing on
    /// macOS, where Option and a letter type a character. Holding Alt
    /// underlines nothing while nothing in the window has focus, though the
    /// key works.
    pub fn access_key(mut self, key: impl Into<AccessKey>) -> Self {
        self.access_key = Some(key.into());
        self
    }

    fn is_icon_only(&self) -> bool {
        self.label.is_none()
            && self.children.is_empty()
            && self.hover_child.is_none()
            && (self.icon.is_some() || self.icon_element.is_some() || self.loading)
    }
}

impl Sizable for Button {
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = Some(size);
        self
    }
}

/// What lets a Base popover, menu or dropdown take a Fluent button as its
/// trigger and mark it while it is open.
///
/// Base's default `open` falls back to `selected`, which would announce every
/// open trigger as a pressed toggle. The two are kept apart here.
impl Selectable for Button {
    fn selected(self, selected: bool) -> Self {
        Button::selected(self, selected)
    }

    fn is_selected(&self) -> bool {
        Button::is_selected(self)
    }

    fn open(self, open: bool) -> Self {
        self.expanded(open)
    }

    fn is_open(&self) -> bool {
        self.is_expanded()
    }
}

impl Styled for Button {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl gpui_kit::ParentElement for Button {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

/// The colours one appearance paints in one interaction state.
///
/// Shared with the buttons built from this one's parts (`SplitButton`,
/// `CompoundButton`), which paint the same appearances.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Facet {
    pub(crate) background: Hsla,
    pub(crate) foreground: Hsla,
    pub(crate) border: Hsla,
    /// The glyph's colour, which is the label's except where Fluent sets the
    /// glyph apart.
    pub(crate) glyph: Hsla,
}

/// Every state of one appearance, resolved from the active theme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Palette {
    pub(crate) rest: Facet,
    pub(crate) hover: Facet,
    pub(crate) pressed: Facet,
    pub(crate) selected: Facet,
    /// A [`menu_button`](Button::menu_button) while its menu is open:
    /// Fluent's `MenuButton` with `aria-expanded`. Its stroke is the
    /// selected stroke token, where a selected toggle keeps the resting one.
    pub(crate) expanded: Facet,
    pub(crate) disabled: Facet,
}

impl Palette {
    /// `toggle` is whether the button is one that can be selected, which is
    /// Fluent's `ToggleButton`: it differs from `Button` in one disabled
    /// surface as well as in its selected state.
    pub(crate) fn new(appearance: ButtonAppearance, toggle: bool, theme: &FluentTheme) -> Self {
        let c = &theme.colors;
        let facet = |background: Hsla, foreground, border: Hsla| {
            let ink = crate::row::ink().filter(|_| background.a == 0.);
            let foreground = ink.unwrap_or(foreground);
            let border = ink.filter(|_| border.a > 0.).unwrap_or(border);
            Facet {
                background,
                foreground,
                // High contrast fills a hovered button with its stroke's colour.
                border: border_on(background, border),
                glyph: foreground,
            }
        };
        // The appearances with no stroke keep a border of the same width so
        // every appearance is the same size, and Fluent makes it literally
        // transparent. `transparent_stroke` is not that: it is a role, and
        // high contrast resolves it to a visible stroke.
        let no_stroke = gpui_kit::transparent_black();
        // Fluent disables every appearance the same way, except that an
        // appearance keeps the stroke and surface it had: none stays none.
        let bare_disabled = facet(
            c.transparent_background,
            c.neutral_foreground_disabled,
            no_stroke,
        );
        match appearance {
            ButtonAppearance::Secondary => Self {
                rest: facet(
                    c.neutral_background_1,
                    c.neutral_foreground_1,
                    c.neutral_stroke_1,
                ),
                hover: facet(
                    c.neutral_background_1_hover,
                    c.neutral_foreground_1_hover,
                    c.neutral_stroke_1_hover,
                ),
                pressed: facet(
                    c.neutral_background_1_pressed,
                    c.neutral_foreground_1_pressed,
                    c.neutral_stroke_1_pressed,
                ),
                selected: facet(
                    c.neutral_background_1_selected,
                    c.neutral_foreground_1_selected,
                    c.neutral_stroke_1,
                ),
                expanded: facet(
                    c.neutral_background_1_selected,
                    c.neutral_foreground_1_selected,
                    c.neutral_stroke_1_selected,
                ),
                disabled: facet(
                    c.neutral_background_disabled,
                    c.neutral_foreground_disabled,
                    c.neutral_stroke_disabled,
                ),
            },
            ButtonAppearance::Primary => Self {
                rest: facet(c.brand_background, c.neutral_foreground_on_brand, no_stroke),
                hover: facet(
                    c.brand_background_hover,
                    c.neutral_foreground_on_brand,
                    no_stroke,
                ),
                pressed: facet(
                    c.brand_background_pressed,
                    c.neutral_foreground_on_brand,
                    no_stroke,
                ),
                selected: facet(
                    c.brand_background_selected,
                    c.neutral_foreground_on_brand,
                    no_stroke,
                ),
                expanded: facet(
                    c.brand_background_selected,
                    c.neutral_foreground_on_brand,
                    no_stroke,
                ),
                disabled: facet(
                    c.neutral_background_disabled,
                    c.neutral_foreground_disabled,
                    no_stroke,
                ),
            },
            ButtonAppearance::Outline => Self {
                rest: facet(
                    c.transparent_background,
                    c.neutral_foreground_1,
                    c.neutral_stroke_1,
                ),
                hover: facet(
                    c.transparent_background_hover,
                    c.neutral_foreground_1_hover,
                    c.neutral_stroke_1_hover,
                ),
                pressed: facet(
                    c.transparent_background_pressed,
                    c.neutral_foreground_1_pressed,
                    c.neutral_stroke_1_pressed,
                ),
                selected: facet(
                    c.transparent_background_selected,
                    c.neutral_foreground_1_selected,
                    c.neutral_stroke_1,
                ),
                // An expanded outline menu button keeps its resting surface.
                expanded: facet(
                    c.transparent_background,
                    c.neutral_foreground_1_selected,
                    c.neutral_stroke_1_selected,
                ),
                // A disabled `ToggleButton` takes the disabled surface in
                // this appearance too, where a `Button` keeps none.
                disabled: facet(
                    if toggle {
                        c.neutral_background_disabled
                    } else {
                        c.transparent_background
                    },
                    c.neutral_foreground_disabled,
                    c.neutral_stroke_disabled,
                ),
            },
            // Subtle marks interaction on its glyph as well as its surface:
            // the glyph alone turns brand-coloured under the pointer, pressed
            // and selected, while the label stays neutral.
            ButtonAppearance::Subtle => Self {
                rest: facet(c.subtle_background, c.neutral_foreground_2, no_stroke),
                hover: Facet {
                    glyph: c.neutral_foreground_2_brand_hover,
                    ..facet(
                        c.subtle_background_hover,
                        c.neutral_foreground_2_hover,
                        no_stroke,
                    )
                },
                pressed: Facet {
                    glyph: c.neutral_foreground_2_brand_pressed,
                    ..facet(
                        c.subtle_background_pressed,
                        c.neutral_foreground_2_pressed,
                        no_stroke,
                    )
                },
                selected: Facet {
                    glyph: c.neutral_foreground_2_brand_selected,
                    ..facet(
                        c.subtle_background_selected,
                        c.neutral_foreground_2_selected,
                        no_stroke,
                    )
                },
                // Fluent gives the expanded glyph no colour of its own: its
                // rule for one is combined with the high-contrast rule by
                // `&&` in `useMenuButtonStyles`, which keeps only the latter.
                expanded: facet(
                    c.subtle_background_selected,
                    c.neutral_foreground_2_selected,
                    no_stroke,
                ),
                disabled: bare_disabled,
            },
            // Transparent never takes a surface. It marks interaction on the
            // label instead, which is why its hover and pressed foregrounds
            // are the brand-tinted neutrals rather than the plain ones.
            ButtonAppearance::Transparent => Self {
                rest: facet(c.transparent_background, c.neutral_foreground_2, no_stroke),
                hover: facet(
                    c.transparent_background_hover,
                    c.neutral_foreground_2_brand_hover,
                    no_stroke,
                ),
                pressed: facet(
                    c.transparent_background_pressed,
                    c.neutral_foreground_2_brand_pressed,
                    no_stroke,
                ),
                selected: facet(
                    c.transparent_background_selected,
                    c.neutral_foreground_2_brand_selected,
                    no_stroke,
                ),
                expanded: facet(
                    c.transparent_background_selected,
                    c.neutral_foreground_2_brand_selected,
                    no_stroke,
                ),
                disabled: bare_disabled,
            },
        }
    }

    /// The selected, hovered and pressed facets of a selected toggle in
    /// Fluent's accessible style (`ToggleButton isAccessible`): the brand
    /// fill whatever the appearance.
    ///
    /// The glyph follows the label, except on a pressed subtle button:
    /// Fluent overrides the subtle glyph's hover colour for this style and
    /// not its pressed one, so `Button`'s brand-tinted pressed glyph stays.
    pub(crate) fn accessible_selected(
        appearance: ButtonAppearance,
        theme: &FluentTheme,
    ) -> (Facet, Facet, Facet) {
        let c = &theme.colors;
        let on_brand = c.neutral_foreground_on_brand;
        let facet = |background| Facet {
            background,
            foreground: on_brand,
            border: gpui_kit::transparent_black(),
            glyph: on_brand,
        };
        let pressed = facet(c.brand_background_pressed);
        (
            facet(c.brand_background),
            facet(c.brand_background_hover),
            if appearance == ButtonAppearance::Subtle {
                Facet {
                    glyph: c.neutral_foreground_2_brand_pressed,
                    ..pressed
                }
            } else {
                pressed
            },
        )
    }
}

/// A button's geometry at one size tier.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Metrics {
    pub(crate) height: Pixels,
    pub(crate) padding_x: Pixels,
    pub(crate) min_width: Pixels,
    pub(crate) gap: Pixels,
    pub(crate) radius: Pixels,
    /// The corner radius while the button has keyboard focus.
    pub(crate) focus_radius: Pixels,
    pub(crate) border: Pixels,
}

impl Metrics {
    pub(crate) fn new(
        size: FluentSize,
        shape: ButtonShape,
        icon_only: bool,
        theme: &FluentTheme,
    ) -> Self {
        let spacing = &theme.spacing.horizontal;
        // Fluent expresses a button's height as padding plus line height; an
        // explicit height reaches the same number and cannot drift when the
        // text box is measured differently.
        let height = size.control_height();
        let (padding_x, min_width) = match size {
            FluentSize::Small => (spacing.s, gpui_kit::px(64.)),
            FluentSize::Medium => (spacing.m, gpui_kit::px(96.)),
            FluentSize::Large => (spacing.l, gpui_kit::px(96.)),
        };
        let radius = match shape {
            ButtonShape::Rounded => theme.radius.medium,
            ButtonShape::Circular => theme.radius.circular,
            ButtonShape::Square => theme.radius.none,
        };
        Self {
            height,
            // An icon-only button is a square: its glyph is centred with no
            // horizontal padding of its own.
            padding_x: if icon_only {
                gpui_kit::px(0.)
            } else {
                padding_x
            },
            min_width: if icon_only { height } else { min_width },
            // The space between glyph and label steps down with the small
            // tier and does not step up with the large one.
            gap: match size {
                FluentSize::Small => spacing.xs,
                FluentSize::Medium | FluentSize::Large => spacing.s_nudge,
            },
            radius,
            // Fluent's focus indicator follows the size tier on a rounded
            // button: tighter on a small one, rounder on a large one. The
            // other shapes keep their own.
            focus_radius: match (shape, size) {
                (ButtonShape::Rounded, FluentSize::Small) => theme.radius.small,
                (ButtonShape::Rounded, FluentSize::Large) => theme.radius.large,
                _ => radius,
            },
            border: theme.stroke.thin,
        }
    }
}

/// Size facts a wrapper reads from a [`Button`] before `cx` is available, so
/// the wrapper does not shrink narrower than the button's own minimum width.
#[cfg(any(
    feature = "menu",
    feature = "popover",
    feature = "teachingpopover",
    feature = "tooltip"
))]
#[derive(Clone, Copy)]
pub(crate) struct ButtonMinInfo {
    size: Option<FluentSize>,
    icon_only: bool,
    min_width: Option<Pixels>,
}

#[cfg(any(
    feature = "menu",
    feature = "popover",
    feature = "teachingpopover",
    feature = "tooltip"
))]
impl Button {
    pub(crate) fn trigger_min_info(&self) -> ButtonMinInfo {
        ButtonMinInfo {
            size: self.size,
            icon_only: self.is_icon_only(),
            min_width: self.min_width,
        }
    }

    pub(crate) fn resolve_min_width(info: ButtonMinInfo, cx: &App) -> Pixels {
        let size = crate::size::resolve_control_size(info.size, cx);
        let mut min_width =
            Metrics::new(size, ButtonShape::default(), info.icon_only, cx.fluent()).min_width;
        if let Some(explicit) = info.min_width.filter(|_| !info.icon_only) {
            min_width = explicit;
        }
        min_width
    }
}

/// The weight of a button's label: the one it was given, or its size's.
/// Fluent sets a label semibold, except at the small tier, where the heavier
/// weight would crowd a 12px label.
pub(crate) fn label_weight(given: Option<TextWeight>, size: FluentSize) -> TextWeight {
    given.unwrap_or(match size {
        FluentSize::Small => TextWeight::Regular,
        FluentSize::Medium | FluentSize::Large => TextWeight::Semibold,
    })
}

/// The width of a button's label on one line.
fn shaped_width(
    label: &SharedString,
    size: Pixels,
    weight: FontWeight,
    theme: &FluentTheme,
    window: &Window,
) -> Pixels {
    let mut run = window.text_style().to_run(label.len());
    run.font.family = theme.font_family.clone();
    run.font.features = theme.font_features.clone();
    run.font.weight = weight;
    window
        .text_system()
        .layout_line(label, size, &[run], None)
        .width
}

/// The least width at which a button with only `label` and `padding_x` on
/// either side shows the whole label: a whole number of device pixels, so
/// layout cannot round it to less.
pub(crate) fn fitted_width(
    label: &SharedString,
    size: FluentSize,
    padding_x: Pixels,
    window: &Window,
    cx: &App,
) -> Pixels {
    let theme = cx.fluent();
    let text = TextRole::for_control(size).token(theme);
    let weight = label_weight(None, size).font_weight(theme);
    let label = shaped_width(label, text.size, weight, theme, window).ceil();
    let scale = window.scale_factor();
    // GPUI rounds measured leaves up, but snaps padding and strokes
    // independently to the nearest device pixel.
    let inset =
        window.pixel_snap(padding_x) + crate::focus::snapped_stroke(window, theme.stroke.thin);
    (label * scale).ceil() / scale + inset * 2.
}

impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        use gpui_kit::base::StyledExt as _;

        // Base would make this handle itself. It is resolved here, the same
        // way, so this layer can also ask whether the button has keyboard
        // focus, which one part of the indicator below needs.
        let focus_handle = self.focus_handle.clone().unwrap_or_else(|| {
            window
                .use_keyed_state(self.id.clone(), cx, |_, cx| cx.focus_handle())
                .read(cx)
                .clone()
        });
        let focus_visible = !self.disabled && is_focus_visible(&focus_handle, window);
        let row_key_focus =
            crate::row::register_row_key_focus(self.id.clone(), &focus_handle, window, cx);

        let size = crate::size::resolve_control_size(self.size, cx);
        let theme = cx.fluent();
        // A split button's menu half is a menu button with nothing but its
        // chevron, which Fluent counts as icon-only.
        #[cfg(feature = "splitbutton")]
        let split_half = self.split_half;
        #[cfg(feature = "splitbutton")]
        let menu_half = split_half == Some(Half::Menu);
        #[cfg(not(feature = "splitbutton"))]
        let menu_half = false;
        let icon_only = self.is_icon_only() || menu_half;
        let mut palette = Palette::new(self.appearance, self.selected.is_some(), theme);
        let mut metrics = Metrics::new(size, self.shape, icon_only, theme);
        let icon_slot = IconSlot::at(size.icon_size(), self.icon_tier.unwrap_or(size), cx);
        if let Some(min_width) = self.min_width.filter(|_| !icon_only) {
            metrics.min_width = min_width;
        }
        // It keeps Button's icon-only padding round the chevron, and may be
        // narrower than it is tall.
        #[cfg(feature = "splitbutton")]
        if menu_half {
            metrics.padding_x = Half::menu_padding(size);
            metrics.min_width = Half::menu_min_width();
        }
        // Drawn disabled: disabled, or disabled and still a tab stop.
        let disabled_look = self.disabled || self.disabled_focusable;
        // Refusing activation and the pointer, whatever it looks like.
        let inert = disabled_look || self.loading;
        // A menu button holding its menu open is drawn selected, in the
        // expanded facet.
        let expanded_look = self.menu_button && self.is_expanded();
        // Fluent's accessible style replaces the selected, hovered and
        // pressed colours of a selected toggle; the outline keeps its thin
        // stroke, there being no longer a reason to thicken it.
        let accessible = self.selected_accessible && self.is_selected();
        // The stroke a selected outline button keeps while focused, which
        // the accessible style keeps too.
        let selected_border = palette.selected.border;
        if accessible {
            (palette.selected, palette.hover, palette.pressed) =
                Palette::accessible_selected(self.appearance, theme);
        }
        // A selected outline button's stroke is thicker, and Fluent lets the
        // button grow by it: the stroke is added outside the same padding.
        // The focus indicator puts the thin stroke back, so the button is
        // its usual size again while it has keyboard focus. An expanded
        // outline menu button does the same.
        let thick_outline = ((self.is_selected() && !accessible) || expanded_look)
            && self.appearance == ButtonAppearance::Outline
            && !focus_visible;
        // A split button's menu half grows only as wide as its chevron and
        // padding make it, and keeps the height of the half beside it.
        if thick_outline {
            let grown = theme.stroke.thicker - metrics.border;
            metrics.border = theme.stroke.thicker;
            if !menu_half {
                metrics.height += grown * 2.;
                if icon_only {
                    metrics.min_width += grown * 2.;
                }
            }
        }
        let role = TextRole::for_control(size);
        let text = role.token(theme);
        let weight = label_weight(self.label_weight, size).font_weight(theme);

        // Fluent draws a button's focus indicator inside its box: the border
        // takes the focus stroke and an inset ring thickens it. On the brand
        // fill a second, contrasting ring keeps the stroke visible, and the
        // button lifts slightly.
        //
        // Here the ring paints the whole stroke, border included, and the
        // border itself is left unpainted while focused. GPUI anti-aliases a
        // border and a ring separately, so painting both in one colour covers
        // a corner's edge pixels twice and the corner comes out tighter than
        // its radius; a browser paints them as one shape.
        //
        // A selected outline button is the exception: Fluent keeps its
        // stroke in the stroke's own colour there, and the ring shows inside.
        let focus_border = if self.is_selected() && self.appearance == ButtonAppearance::Outline {
            selected_border
        } else {
            gpui_kit::transparent_black()
        };
        let contrast = (self.appearance == ButtonAppearance::Primary)
            .then_some(theme.colors.neutral_foreground_on_brand);
        // A split button's primary half paints the line between the halves
        // over its trailing border.
        #[cfg(feature = "splitbutton")]
        let divider = (split_half == Some(Half::Primary))
            .then(|| {
                splitbutton::divider(
                    theme,
                    self.appearance,
                    disabled_look,
                    !inert,
                    self.split_hovered,
                    metrics.border,
                    cx,
                )
            })
            .flatten();

        // A split button's half draws its rings as an element where Fluent's
        // ring does not follow the border all round: the menu half has no
        // border at the join, and the primary half's trailing border is the
        // line between the halves, which stays its own colour while focused.
        #[cfg(feature = "splitbutton")]
        let ring_element = match split_half {
            Some(Half::Menu) => true,
            Some(Half::Primary) => divider.is_some(),
            None => false,
        };
        #[cfg(feature = "splitbutton")]
        let half_focus_ring = split_half
            .filter(|_| ring_element && focus_visible)
            .map(|half| {
                splitbutton::focus_ring(
                    theme,
                    half,
                    metrics.border,
                    metrics.focus_radius,
                    contrast,
                    cx,
                )
            });
        #[cfg(not(feature = "splitbutton"))]
        let (ring_element, divider, half_focus_ring) =
            (false, None::<AnyElement>, None::<gpui_kit::Div>);
        // Fluent also gives a focused button an outline in the transparent
        // stroke role. That is invisible in the light and dark themes and a
        // real second ring in high contrast, which is the point of the role.
        // A selected primary button in the accessible style has none: its
        // inner stroke is Fluent's `outline`, set in its place.
        let inner_outline = accessible && self.appearance == ButtonAppearance::Primary;
        let focus_outline = (focus_visible
            && !inner_outline
            && theme.colors.transparent_stroke.a > 0.)
            .then(|| {
                let width = theme.stroke.thick;
                let radius = if metrics.focus_radius > gpui_kit::px(0.) {
                    metrics.focus_radius + width
                } else {
                    metrics.focus_radius
                };
                let ring = outline(
                    window,
                    metrics.border,
                    width,
                    crate::row::ink().unwrap_or(theme.colors.transparent_stroke),
                    radius,
                );
                // A split button's halves are square where they meet, and the
                // menu half has no border there to push the ring out by.
                #[cfg(not(feature = "splitbutton"))]
                {
                    ring
                }
                #[cfg(feature = "splitbutton")]
                match split_half {
                    Some(Half::Menu) => Half::Menu
                        .square(ring, cx)
                        .inset_s(-crate::focus::snapped_stroke(window, width), cx),
                    Some(half) => half.square(ring, cx),
                    None => ring,
                }
            });

        // A plain button holding something open is drawn as it is at rest.
        let shown_selected = self.is_selected();
        let state = if disabled_look {
            palette.disabled
        } else if expanded_look {
            palette.expanded
        } else if shown_selected {
            palette.selected
        } else {
            palette.rest
        };
        let label = self.label;
        // The widest label the button keeps room for, its own among them.
        let label_room = (!self.label_room.is_empty()).then(|| {
            self.label_room
                .iter()
                .chain(label.as_ref())
                .map(|content| shaped_width(content, text.size, weight, theme, window))
                .fold(px(0.), Pixels::max)
                .ceil()
        });
        // The explicit name wins: it exists for a button whose visible content
        // is not what a listener needs to hear. Without one the label is the
        // name, which is what a browser computes for a labelled button.
        let accessibility_label = self.accessibility_label.or_else(|| label.clone());
        let named = accessibility_label.is_some();
        let interactive = !inert;
        let shortcut = self
            .access_key
            .and_then(|key| crate::access_key::shortcut(key, cx));
        let access_key = self.access_key.filter(|_| interactive);
        let access_target = self.access_key.map(|key| {
            if !interactive {
                return crate::access_key::claim(key).into_any_element();
            }
            #[cfg(feature = "popover")]
            if self.expanded.is_some() && crate::popover::in_trigger(window) {
                let toggle = crate::expand::toggle_popover(&focus_handle);
                return crate::access_key::target(key, &focus_handle, true, Some(toggle))
                    .into_any_element();
            }
            let takes_focus = self.focus_on_access_key.unwrap_or(self.focus_on_press);
            crate::access_key::target(key, &focus_handle, takes_focus, self.on_click.clone())
                .into_any_element()
        });
        // Everything the pointer changes is drawn from this one answer: the
        // fill, the stroke, the label and the glyphs.
        let hover = Hover::of(self.id.clone(), window);
        let hovered = interactive && hover.is_on();
        // A glyph is painted in its own colour rather than its ancestor's, so
        // it is given the button's hover colour, and follows a press through
        // the button's group.
        //
        // A selected transparent button's glyph is the exception that does
        // not follow: Fluent colours it for the selected state alone, and it
        // keeps that colour under the pointer while the label changes.
        let (glyph_hover, glyph_pressed) =
            if shown_selected && self.appearance == ButtonAppearance::Transparent {
                (state.glyph, state.glyph)
            } else {
                (palette.hover.glyph, palette.pressed.glyph)
            };
        // `under_pointer` is whether the glyph shows while the button is
        // hovered or pressed, and `at_rest` whether it shows otherwise.
        let glyph = |icon: Icon, id: &'static str, at_rest: bool, under_pointer: bool| {
            let shown = if hovered { under_pointer } else { at_rest };
            // The hover colour goes over the icon's own, as a hover style
            // does, so an icon given a colour of its own still takes it.
            icon.into_svg(icon_slot, state.glyph)
                .when(hovered, |glyph| glyph.text_color(glyph_hover))
                // Following a press needs element state, which needs an id.
                .id(id)
                .test_support()
                .when(!shown, |glyph| glyph.invisible())
                .when(interactive, |glyph| {
                    glyph.group_pressed(BUTTON_GROUP, move |style| {
                        let style = if under_pointer {
                            style.visible()
                        } else {
                            style.invisible()
                        };
                        style.text_color(glyph_pressed)
                    })
                })
        };
        // Fluent's bundled icon: the second glyph takes the first one's
        // place while the button is selected or expanded, and on a subtle or
        // transparent button while the pointer is on it.
        let swaps_under_pointer = interactive
            && matches!(
                self.appearance,
                ButtonAppearance::Subtle | ButtonAppearance::Transparent
            );
        // Anything else in the glyph's place: the loading spinner, or the
        // caller's element, centred in a square of the glyph's size.
        let element = if self.loading {
            Some(
                Spinner::new(part::SPINNER)
                    // The one that fits the square, 16px in a compact
                    // application and 20px otherwise.
                    .with_spinner_size(if icon_slot.edge() < px(20.) {
                        SpinnerSize::ExtraTiny
                    } else {
                        SpinnerSize::Tiny
                    })
                    // A spinner needs a name, and GPUI cannot keep it out of
                    // the tree as a browser does a button's children: it
                    // takes the button's, which says what is in progress.
                    .when_some(accessibility_label.clone(), |spinner, name| {
                        spinner.accessibility_label(name)
                    })
                    .into_any_element(),
            )
        } else {
            self.icon_element
        };
        let icon = match (element, self.icon, self.selected_icon) {
            (Some(element), _, _) => Some(
                div()
                    .id(part::ICON)
                    .test_support()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(icon_slot.edge())
                    .child(element)
                    .into_any_element(),
            ),
            (None, None, _) => None,
            (None, Some(_), Some(selected)) if shown_selected || expanded_look => {
                Some(glyph(selected, part::ICON, true, true).into_any_element())
            }
            (None, Some(icon), Some(selected)) if swaps_under_pointer => {
                // Both glyphs are in the tree and one is painted: the pointer
                // state that chooses between them is known only at paint.
                let edge = icon.edge_or(icon_slot);
                Some(
                    div()
                        .id(part::ICON)
                        .test_support()
                        .relative()
                        .flex()
                        .flex_none()
                        .size(edge)
                        .child(glyph(icon, part::ICON_AT_REST, true, false))
                        .child(
                            glyph(selected, part::ICON_UNDER_POINTER, false, true)
                                .absolute()
                                .top_0()
                                .left_0(),
                        )
                        .into_any_element(),
                )
            }
            (None, Some(icon), _) => Some(glyph(icon, part::ICON, true, true).into_any_element()),
        };
        // A menu button's glyph is always before its label: the chevron is
        // what comes after.
        let icon_position = if self.menu_button {
            IconPosition::Before
        } else {
            self.icon_position
        };
        let (icon_before, icon_after) = match icon_position {
            IconPosition::Before => (icon, None),
            IconPosition::After => (None, icon),
        };
        // The chevron follows the label's colour through every state: it is
        // not the `icon` slot that Fluent colours apart. A split button's
        // menu half shows it alone, with no margin.
        #[cfg(feature = "splitbutton")]
        let custom_chevron = self.split_menu_icon.is_some();
        #[cfg(not(feature = "splitbutton"))]
        let custom_chevron = false;
        let menu_icon = (self.menu_button && (!icon_only || menu_half)).then(|| {
            let (edge, drop) = menu_icon_metrics(size);
            let margin = if menu_half {
                px(0.)
            } else {
                theme.spacing.horizontal.xs - metrics.gap
            };
            let (hover, pressed) = (palette.hover.foreground, palette.pressed.foreground);
            let chevron = if self.wrap_label && !custom_chevron {
                // Paint the small chevron in colour so the mono-sprite shader
                // does not increase the coverage of its subpixel strokes.
                let phase = if menu_half {
                    let needed = edge + metrics.padding_x * 2. + metrics.border;
                    let inset = (metrics.min_width.max(needed) - metrics.border - edge) / 2.;
                    inset.as_f32().fract()
                } else {
                    0.
                };
                div()
                    .id(part::MENU_ICON_GLYPH)
                    .test_support()
                    .size(edge)
                    .mt(drop)
                    .text_color(if hovered { hover } else { state.foreground })
                    .when(interactive, |chevron| {
                        chevron.group_pressed(BUTTON_GROUP, move |style| style.text_color(pressed))
                    })
                    .child(
                        canvas(
                            |_, _, _| (),
                            move |bounds, (), window, cx| {
                                paint_wrapped_chevron(bounds, phase, window, cx);
                            },
                        )
                        .size(edge),
                    )
                    .into_any_element()
            } else {
                let chevron = Icon::new(IconName::ChevronDown);
                #[cfg(feature = "splitbutton")]
                let chevron = self.split_menu_icon.unwrap_or(chevron);
                chevron
                    .into_svg(edge, state.foreground)
                    .when(hovered, |chevron| chevron.text_color(hover))
                    .id(part::MENU_ICON_GLYPH)
                    .test_support()
                    .mt(drop)
                    .when(interactive, |chevron| {
                        chevron.group_pressed(BUTTON_GROUP, move |style| style.text_color(pressed))
                    })
                    .into_any_element()
            };
            div()
                .id(part::MENU_ICON)
                .test_support()
                .flex_none()
                .size(edge)
                // The row's gap is the glyph's margin in Fluent, which the
                // chevron does not have: it has its own, extra-small one.
                .ms(margin, cx)
                .child(chevron)
        });
        // Fluent's accessible style draws a selected primary button's inner
        // stroke as an outline set inside the box, deeper while focused.
        let inner_stroke = inner_outline.then(|| {
            let offset = if focus_visible {
                theme.stroke.thickest
            } else {
                theme.stroke.thicker
            };
            let width = theme.stroke.thin;
            // An outline is drawn outside the box its offset gives, so its
            // outer edge is `offset - width` inside the border box. Insets
            // here are from the padding box, inside the border.
            let inset = offset - width - metrics.border;
            let radius = if focus_visible {
                metrics.focus_radius
            } else {
                metrics.radius
            };
            div()
                .id(part::INNER_STROKE)
                .test_support()
                .absolute()
                .top(inset)
                .right(inset)
                .bottom(inset)
                .left(inset)
                .border(width)
                .border_color(theme.colors.neutral_foreground_on_brand)
                .rounded((radius - (offset - width)).max(px(0.)))
                // Fluent sets no outline while the button is pressed.
                .when(interactive, |stroke| {
                    stroke.group_pressed(BUTTON_GROUP, |style| {
                        style.border_color(gpui_kit::transparent_black())
                    })
                })
        });

        let wrap_label = self.wrap_label && label_room.is_none();
        let grows = wrap_label && (label.is_some() || menu_half);
        let mut button = gpui_kit::base::Button::new(self.id)
            .disabled(self.disabled)
            .selected(shown_selected)
            .tab_index(self.tab_index)
            .tab_stop(self.tab_stop)
            .track_focus(&focus_handle)
            // Suppress GPUI's automatic mouse-down focus transfer on any mouse
            // button without losing the pressed visual. In GPUI's
            // `Interactivity::paint_mouse_listeners`, the focus listener is
            // registered first, `mouse_down_listeners` next, and the pressed
            // (`active_state`) listener last; bubble dispatch runs in reverse,
            // so the pressed state paints first, this handler calls
            // `prevent_default()` (not capture phase, which would suppress the
            // pressed state), and the focus listener skips the prevented event.
            .when(!self.focus_on_press && !self.disabled, |this| {
                this.on_any_mouse_down(|_, window, _| {
                    window.prevent_default();
                })
            })
            .map(|el| crate::row::allow_row_keys(el, row_key_focus))
            .group(BUTTON_GROUP)
            .relative()
            .flex_row_dir(cx)
            .when(!grows, |this| this.h(metrics.height))
            .when(grows, |this| {
                let padding = match size {
                    FluentSize::Small if icon_before.is_some() || icon_after.is_some() => 1.,
                    FluentSize::Small => 3.,
                    FluentSize::Medium => 5.,
                    FluentSize::Large if icon_before.is_some() || icon_after.is_some() => 7.,
                    FluentSize::Large => 8.,
                };
                this.min_h(metrics.height).py(gpui_kit::px(padding))
            })
            .min_w(metrics.min_width)
            .px(metrics.padding_x)
            .gap(metrics.gap)
            .rounded(metrics.radius)
            .map(|this| {
                #[cfg(feature = "splitbutton")]
                if let Some(half) = split_half {
                    return half.square(this, cx);
                }
                this
            })
            .border(metrics.border)
            .when(menu_half, |this| this.border_s(px(0.), cx))
            .border_color(state.border)
            .bg(state.background)
            .text_color(state.foreground)
            .text_size(text.size)
            // Fluent's button type style carries its own line height, which
            // Base replaces with the font size so an unstyled button can be
            // sized precisely. Putting Fluent's back keeps the label's text
            // box the height the specification gives it.
            .line_height(text.line_height)
            .font_weight(weight)
            .font_family(theme.font_family.clone())
            .font_features(theme.font_features.clone())
            .cursor_pointer()
            .when(disabled_look, |this| this.cursor_not_allowed())
            // The Loading story's class: `cursor: default`, and no pointer.
            .when(self.loading && !disabled_look, |this| this.cursor_default())
            .when(interactive, |this| {
                this.active(|style| {
                    style
                        .bg(palette.pressed.background)
                        .border_color(palette.pressed.border)
                        .text_color(palette.pressed.foreground)
                })
            })
            // Keyboard focus only: a pointer press never paints the indicator.
            // GPUI refreshes the window on input-modality changes (`window.rs:6620`),
            // while focus may still transfer during prepaint (`window.rs:3031-3035`),
            // so gate registration on keyboard modality alone and let GPUI evaluate
            // `focus_handle.is_focused(window)` at paint time.
            .when(window.last_input_was_keyboard(), |this| {
                let focus_shadow = match self.appearance {
                    ButtonAppearance::Primary => {
                        let mut shadows = theme.shadows.shadow_2.clone();
                        if !ring_element {
                            shadows.extend(inner_focus_ring(theme, metrics.border, contrast));
                        }
                        shadows
                    }
                    _ if ring_element => Vec::new(),
                    _ => inner_focus_ring(theme, metrics.border, None),
                };
                this.focus_visible(|style| {
                    let style = style
                        .rounded(metrics.focus_radius)
                        .border_color(focus_border)
                        .shadow(focus_shadow);
                    #[cfg(feature = "splitbutton")]
                    if let Some(half) = split_half {
                        return half.square(style, cx);
                    }
                    style
                })
            })
            .styles(|styles| {
                let disabled = palette.disabled;
                styles.disabled(move |style| {
                    style
                        .bg(disabled.background)
                        .border_color(disabled.border)
                        .text_color(disabled.foreground)
                })
            })
            .when_some(accessibility_label, |this, label| {
                this.accessibility_label(label)
            })
            .when_some(self.accessibility_description, |this, description| {
                this.aria_description(description)
            })
            .when_some(shortcut, |this, shortcut| this.aria_keyshortcuts(shortcut))
            // Base draws `selected` and announces nothing for it, because only
            // the caller knows which of these it means.
            .when_some(self.selected, |this, selected| {
                this.aria_toggled(if selected {
                    Toggled::True
                } else {
                    Toggled::False
                })
            })
            // A wrapper may also contain ordinary buttons. Only the one
            // carrying its expanded state acts on the popover's behalf.
            .when_some(self.expanded, |this, open| {
                #[cfg(feature = "popover")]
                if interactive && crate::popover::in_trigger(window) {
                    return crate::expand::popover(this.aria_expanded(open), open, &focus_handle);
                }
                crate::expand::button(
                    this,
                    open,
                    self.focus_on_press.then_some(&focus_handle),
                    self.on_click.as_ref().filter(|_| interactive),
                )
            })
            .when_some(self.on_click.filter(|_| interactive), |this, handler| {
                this.on_click(move |event, window, cx| {
                    // The click is the button's: a clickable ancestor does
                    // not also act on it.
                    cx.stop_propagation();
                    handler(event, window, cx)
                })
            })
            .when_some(icon_before, |this, icon| this.child(icon))
            // The label takes no colour of its own, so it follows the button's
            // through hover, press and disabled.
            .when_some(label, |this, label| {
                if wrap_label {
                    let underline = crate::access_key::shown(&label, access_key, window, cx)
                        .map(|at| (at, theme.stroke.thin));
                    return this.child(wrapped_label(label, role, weight, underline));
                }
                let label = Text::new(label)
                    .underline_key(access_key)
                    .presentational(true)
                    .with_id(part::LABEL)
                    .with_role(role)
                    .font_weight(weight)
                    .truncate();
                match label_room {
                    Some(room) => this.child(div().flex_none().min_w(room).child(label)),
                    None => this.child(label),
                }
            })
            .when_some(icon_after, |this, icon| this.child(icon))
            .when_some(menu_icon, |this, chevron| this.child(chevron))
            .when_some(inner_stroke, |this, stroke| this.child(stroke))
            .when_some(divider, |this, divider| this.child(divider))
            .when_some(half_focus_ring, |this, ring| this.child(ring))
            .when_some(focus_outline, |this, outline| this.child(outline))
            .children(access_target);
        // A named button's children are part of the button: a text among
        // them is not read a second time. With no name of its own the button
        // is named by the text it holds, which is then left in the tree
        // (`accesskit_consumer` 0.39.3 `src/node.rs:731-746`).
        let mut children = self.children;
        if let Some(child) = self.hover_child {
            children.push(child(hovered));
        }
        if named {
            button.extend(
                children
                    .into_iter()
                    .map(|child| named_content(child).into_any_element()),
            );
        } else {
            button.extend(children);
        }
        // Base marks a disabled button's node itself. A button that refuses
        // activation and stays a tab stop is not disabled to Base, so its
        // node is marked here, on the element Base renders, and so is a
        // menu button's popup, which GPUI has no setter for.
        hover.track(Announced {
            inner: button
                .refine_style(&self.style)
                // After the caller's style, which GPUI's hover style would
                // win over.
                .hover_on(hovered, |style| {
                    style
                        .bg(palette.hover.background)
                        .border_color(palette.hover.border)
                        .text_color(palette.hover.foreground)
                })
                .render(window, cx)
                .into_element(),
            disabled: inert && !self.disabled,
            opens_menu: self.menu_button,
        })
    }
}

/// A label that may take several lines, each centred. `underline` is the
/// character to underline and how thickly.
fn wrapped_label(
    label: SharedString,
    role: TextRole,
    weight: FontWeight,
    underline: Option<(Range<usize>, Pixels)>,
) -> impl IntoElement {
    div()
        .id(part::LABEL)
        .test_support()
        .relative()
        .min_w_0()
        .child(
            Text::new(label.clone())
                .presentational(true)
                .with_role(role)
                .font_weight(weight)
                .opacity(0.),
        )
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, (), window, cx| {
                    let style = window.text_style();
                    let font_size = style.font_size.to_pixels(window.rem_size());
                    let line_height = window.pixel_snap(
                        style
                            .line_height
                            .to_pixels(font_size.into(), window.rem_size()),
                    );
                    let text_system = window.text_system().clone();
                    // The runs of the label's bytes `line`.
                    let runs = |line: Range<usize>| -> SmallVec<[TextRun; 3]> {
                        let mut runs = SmallVec::new();
                        let mut from = line.start;
                        if let Some((at, thickness)) = &underline
                            && line.start <= at.start
                            && at.end <= line.end
                        {
                            if at.start > from {
                                runs.push(style.to_run(at.start - from));
                            }
                            let mut key = style.to_run(at.len());
                            key.underline = Some(UnderlineStyle {
                                thickness: *thickness,
                                color: None,
                                wavy: false,
                            });
                            runs.push(key);
                            from = at.end;
                        }
                        if runs.is_empty() || line.end > from {
                            runs.push(style.to_run(line.end - from));
                        }
                        runs
                    };
                    let all = runs(0..label.len());
                    let Ok(lines) = text_system.shape_text(
                        label,
                        font_size,
                        &all,
                        Some(bounds.size.width),
                        None,
                    ) else {
                        return;
                    };
                    let mut origin = bounds.origin;
                    let mut next_line = 0;
                    for line in lines {
                        let line_start = next_line;
                        // A line break is one byte and in no line.
                        next_line += line.text.len() + 1;
                        let breaks = line
                            .wrap_boundaries()
                            .iter()
                            .map(|boundary| {
                                line.unwrapped_layout.runs[boundary.run_ix].glyphs
                                    [boundary.glyph_ix]
                                    .index
                            })
                            .chain(std::iter::once(line.text.len()));
                        if !breaks.clone().is_sorted() {
                            let _ = line.paint(
                                origin,
                                line_height,
                                TextAlign::Center,
                                Some(bounds),
                                window,
                                cx,
                            );
                            origin.y += line.size(line_height).height;
                            continue;
                        }
                        let mut start = 0;
                        // GPUI includes the space at a soft break in the line's
                        // advance. CSS hangs it beyond the line before centring.
                        for end in breaks {
                            let text = line.text[start..end].trim_end_matches([' ', '\t']);
                            let shaped = text_system.shape_line(
                                text.to_owned().into(),
                                font_size,
                                &runs(line_start + start..line_start + start + text.len()),
                                None,
                            );
                            let _ = shaped.paint(
                                origin,
                                line_height,
                                TextAlign::Center,
                                Some(bounds.size.width),
                                window,
                                cx,
                            );
                            origin.y += line_height;
                            start = end;
                        }
                    }
                },
            )
            .absolute()
            .inset_0(),
        )
}

fn paint_wrapped_chevron(bounds: Bounds<Pixels>, phase: f32, window: &mut Window, cx: &mut App) {
    use crate::raster::{ColorKey, RasterKey, f32_bits, paint_svg_keyed, sized_painted, svg_fill};

    let scale = window.scale_factor();
    // The split menu half has a border on just one side. Its content can
    // centre on a half pixel even though GPUI's flex layout snaps the slot.
    let x = (bounds.origin.x.as_f32().floor() + phase) * scale;
    let left = x.floor();
    let top = (bounds.origin.y.as_f32() * scale).round();
    let edge = bounds.size.width.as_f32() * scale;
    let width = (x + edge).ceil() - left;
    let color = window.text_style().color;
    let shift = x - left;
    let key = RasterKey::WrappedChevron {
        shift: f32_bits(shift),
        edge: f32_bits(edge),
        width: f32_bits(width),
        color: ColorKey::from_hsla(color),
    };
    paint_svg_keyed(
        key,
        left,
        top,
        width,
        edge.ceil(),
        scale,
        |cx| {
            let data = cx
                .asset_source()
                .load(&IconName::ChevronDown.path())
                .ok()??;
            let document = std::str::from_utf8(&data).ok()?;
            let glyph = sized_painted(document, edge, &svg_fill(color));
            Some(format!(
                "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{edge}\"><g transform=\"translate({shift} 0)\">{glyph}</g></svg>",
            ))
        },
        window,
        cx,
    );
}

/// The chevron of a menu button at one size tier: its edge, and how far its
/// drawing sits below the top of its slot.
///
/// Fluent draws `ChevronDownRegular`, the 20px design, at 12px (small and
/// medium) or 16px (large). The slot is a block with the base 200 line
/// height (16px) or, at large, the base 400 one (22px), and the drawing is
/// an inline `<svg>` on its baseline: at large that sets it 1px below the
/// slot's top (`reference/measurements/menubutton.md`, parts `menuIcon` and
/// `menuIconSvg`).
pub(crate) fn menu_icon_metrics(size: FluentSize) -> (Pixels, Pixels) {
    match size {
        FluentSize::Small | FluentSize::Medium => (px(12.), px(0.)),
        FluentSize::Large => (px(16.), px(1.)),
    }
}

/// The element Base renders for a button, with its accessibility node marked
/// disabled while `disabled` is set, and saying that it opens a menu while
/// `opens_menu` is, as Fluent's `aria-haspopup="menu"` does.
///
/// GPUI writes a node from the outermost element of a chain, so this, around
/// what Base rendered, writes the button's node, Base's own facts first.
/// `gpui_kit::base::A11yDisabledExt` does the same for an element it can
/// name; what Base renders is an opaque type, so it cannot be used here.
/// `CompoundButton`, built on Base's button too, uses it the same way.
pub(crate) struct Announced<E> {
    pub(crate) inner: E,
    pub(crate) disabled: bool,
    pub(crate) opens_menu: bool,
}

impl<E: Element> Element for Announced<E> {
    type RequestLayoutState = E::RequestLayoutState;
    type PrepaintState = E::PrepaintState;

    fn id(&self) -> Option<ElementId> {
        self.inner.id()
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        self.inner.source_location()
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.inner.request_layout(id, inspector, window, cx)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.inner
            .prepaint(id, inspector, bounds, layout, window, cx)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.inner
            .paint(id, inspector, bounds, layout, prepaint, window, cx)
    }

    fn a11y_role(&self) -> Option<gpui_kit::Role> {
        self.inner.a11y_role()
    }

    fn write_a11y_info(&self, node: &mut accesskit::Node) {
        self.inner.write_a11y_info(node);
        if self.disabled {
            node.set_disabled();
        }
        if self.opens_menu {
            node.set_has_popup(accesskit::HasPopup::Menu);
        }
    }

    fn a11y_synthetic_children(
        &mut self,
        prepaint: &mut Self::PrepaintState,
        builder: &mut gpui_kit::A11ySubtreeBuilder,
    ) {
        self.inner.a11y_synthetic_children(prepaint, builder);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_highlighted_row_colours_bare_glyphs_and_strokes_only() {
        use super::{ButtonAppearance as A, Palette};
        let theme = fluent_theme::FluentTheme::high_contrast();
        let ink = theme.colors.neutral_foreground_1_selected;
        for appearance in [
            A::Subtle,
            A::Transparent,
            A::Outline,
            A::Primary,
            A::Secondary,
        ] {
            let plain = Palette::new(appearance, false, &theme);
            let on_row =
                crate::row::with_ink(Some(ink), || Palette::new(appearance, false, &theme));
            let states = |p: Palette| {
                [
                    p.rest, p.hover, p.pressed, p.selected, p.expanded, p.disabled,
                ]
            };
            for (facet, original) in states(on_row).into_iter().zip(states(plain)) {
                if original.background.a == 0. {
                    assert_eq!(facet.glyph, ink);
                    assert_eq!(facet.foreground, ink);
                    if original.border.a > 0. {
                        assert_eq!(facet.border, ink);
                    }
                } else {
                    assert_eq!(facet, original);
                }
            }
        }
    }

    #[test]
    fn a_label_is_semibold_except_when_small_or_given_a_weight() {
        use super::{FluentSize, TextWeight, label_weight};

        assert_eq!(label_weight(None, FluentSize::Small), TextWeight::Regular);
        assert_eq!(label_weight(None, FluentSize::Medium), TextWeight::Semibold);
        assert_eq!(label_weight(None, FluentSize::Large), TextWeight::Semibold);
        for size in [FluentSize::Small, FluentSize::Medium, FluentSize::Large] {
            for &weight in TextWeight::ALL {
                assert_eq!(label_weight(Some(weight), size), weight);
            }
        }
    }
}
