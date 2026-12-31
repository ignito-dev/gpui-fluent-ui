//! SearchBox: a text field with a search glyph before the text and, while it
//! has focus, a button after it that clears it.
//!
//! The field is this crate's [`Input`]: its frame, strokes, focus underline,
//! editor colours and accessibility. Editing, the caret, history and Escape
//! clearing the text belong to Base's [`InputState`], which the caller keeps,
//! as it does for an `Input`. What this file adds is Fluent's SearchBox
//! layout around the text (its own insets, which differ from an `Input`'s),
//! the search glyph, the trailing slot that opens on focus, and the clear
//! button in it.
//!
//! The numbers are `reference/measurements/searchbox.md`.

use std::rc::Rc;

use fluent_assets::IconName;
use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::base::input::InputState;
use gpui_kit::base::{LogicalStyledExt as _, StyledExt as _, TestSupportExt as _};
use gpui_kit::{
    App, ClickEvent, ElementId, Entity, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, Role, SharedString, StyleRefinement, Styled, Window,
    div, prelude::FluentBuilder as _, px,
};

use crate::icon::{IconSlot, dismiss_icon};
use crate::{FluentSize, Icon, Input, InputAppearance, InputEnter, Sizable};

/// The element ids of a search box's parts, inside its field's frame.
///
/// With `test-support` each part is observed under its id, so a UI test or
/// the reference suite can find the box the part was laid out at. Named as
/// `reference/cases/searchbox.md` names them.
pub mod part {
    /// The search glyph before the text: Fluent's `contentBefore` slot.
    pub const SEARCH_ICON: &str = "search-icon";
    /// The box the text is laid out in: the content box of Fluent's `input`
    /// slot, which is the field's own part.
    pub const FIELD: &str = crate::input::part::FIELD;
    /// The slot after the text, empty and zero-sized until the field has
    /// focus: Fluent's `contentAfter`.
    pub const TRAILING: &str = "trailing";
    /// The button in the trailing slot that clears the text: Fluent's
    /// `dismiss`.
    pub const CLEAR_BUTTON: &str = "clear-button";
}

type ClearHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type ChangeHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type EnterHandler = Rc<dyn Fn(&InputEnter, &mut Window, &mut App)>;

/// How a search box's surface is drawn: the four of [`Input`], and the two
/// filled ones lifted on a shadow.
///
/// Fluent may add an appearance, so a `match` on this outside the library
/// needs a wildcard arm.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SearchBoxAppearance {
    /// A stroke on all four sides, with the bottom stroke darker. The default.
    #[default]
    Outline,
    /// Only the bottom stroke, and square corners.
    Underline,
    /// A filled field on the darker neutral.
    FilledDarker,
    /// A filled field on the lighter neutral.
    FilledLighter,
    /// The darker filled field, raised on the theme's second elevation.
    FilledDarkerShadow,
    /// The lighter filled field, raised on the theme's second elevation.
    FilledLighterShadow,
}

impl SearchBoxAppearance {
    /// The field appearance it is drawn with.
    fn field(self) -> InputAppearance {
        match self {
            Self::Outline => InputAppearance::Outline,
            Self::Underline => InputAppearance::Underline,
            Self::FilledDarker | Self::FilledDarkerShadow => InputAppearance::FilledDarker,
            Self::FilledLighter | Self::FilledLighterShadow => InputAppearance::FilledLighter,
        }
    }

    /// Whether the field is raised on a shadow.
    fn has_shadow(self) -> bool {
        matches!(self, Self::FilledDarkerShadow | Self::FilledLighterShadow)
    }
}

/// A Fluent 2 search box.
///
/// A single-line field over the caller's [`InputState`], with a search
/// glyph before the text. While the field has focus the slot after the text
/// opens and holds a button that clears it; the field grows by that slot
/// rather than giving up room for text. Escape clears the text too. Both
/// clear through [`InputState::clean`], so the state announces the change
/// as it does an edit.
///
/// ```ignore
/// let query = cx.new(|cx| InputState::new(window, cx).placeholder("Search files"));
/// SearchBox::new(&query).accessibility_label("Search files")
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct SearchBox {
    id: Option<ElementId>,
    state: Entity<InputState>,
    appearance: SearchBoxAppearance,
    size: Option<FluentSize>,
    invalid: bool,
    pub(crate) accessibility_label: Option<SharedString>,
    clear_label: SharedString,
    clear_on_escape: bool,
    on_clear: Option<ClearHandler>,
    on_change: Option<ChangeHandler>,
    on_enter: Option<EnterHandler>,
    style: StyleRefinement,
}

impl SearchBox {
    /// An outline, medium search box over `state`.
    pub fn new(state: &Entity<InputState>) -> Self {
        Self {
            id: None,
            state: state.clone(),
            appearance: SearchBoxAppearance::default(),
            size: None,
            invalid: false,
            accessibility_label: None,
            clear_label: "Clear".into(),
            clear_on_escape: true,
            on_clear: None,
            on_change: None,
            on_enter: None,
            style: StyleRefinement::default(),
        }
    }

    /// The state the field edits, for a wrapper that has to ask it something.
    pub(crate) fn state(&self) -> &Entity<InputState> {
        &self.state
    }

    /// Gives the field's frame an id of the caller's, as [`Input::id`] does.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// Sets the surface treatment.
    pub fn with_appearance(mut self, appearance: SearchBoxAppearance) -> Self {
        self.appearance = appearance;
        self
    }

    /// The surface treatment.
    pub fn appearance(&self) -> SearchBoxAppearance {
        self.appearance
    }

    /// Marks the value as failing validation, as [`Input::invalid`] does.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// Whether the value is marked invalid.
    pub fn is_invalid(&self) -> bool {
        self.invalid
    }

    /// Sets the field's name for accessibility clients. Without one the
    /// placeholder is the name, as it is for an [`Input`].
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Sets the clear button's name for accessibility clients: "Clear"
    /// unless set, as Fluent's is "clear".
    pub fn clear_label(mut self, label: impl Into<SharedString>) -> Self {
        self.clear_label = label.into();
        self
    }

    /// Whether Escape clears the text while the field is non-empty, which it
    /// does unless set to `false`. While the field has text, Escape clears it
    /// and is consumed; when the field is already empty, Escape propagates to
    /// enclosing key bindings such as a `Dialog`. With
    /// `false`, the field never clears on Escape and always leaves the key to
    /// the bindings around it.
    pub fn clear_on_escape(mut self, clear_on_escape: bool) -> Self {
        self.clear_on_escape = clear_on_escape;
        self
    }

    /// Whether Escape clears the text.
    pub fn is_cleared_on_escape(&self) -> bool {
        self.clear_on_escape
    }

    /// Called when the clear button is clicked, after the text was cleared
    /// and the field focused. Not called when the field is read-only, which
    /// the button cannot clear.
    pub fn on_clear(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_clear = Some(Rc::new(handler));
        self
    }

    /// Sets the handler that is called with the text after each edit, as
    /// [`Input::on_change`] does; clearing the text is an edit.
    pub fn on_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Sets the handler that is called when Enter is pressed in the search
    /// box, with the press's modifiers, as [`Input::on_enter`] does.
    ///
    /// A search box keeps Enter for itself: it is built with
    /// [`Input::default_action_on_enter(false)`](Input::default_action_on_enter), so even inside a
    /// `Dialog` with a default action this handler runs and
    /// the dialog's default action does not. The handler runs once, before any
    /// dialog default action, and the composition, disabled and read-only
    /// rules are [`Input::on_enter`]'s, including its rule for several fields
    /// over one state: each drawn one is told once (give siblings under the
    /// same parent distinct [`id`](Self::id)s or keyed parents so they do not
    /// share the default id), and one not drawn is not told.
    pub fn on_enter(
        mut self,
        handler: impl Fn(&InputEnter, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_enter = Some(Rc::new(handler));
        self
    }
}

impl Sizable for SearchBox {
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = Some(size);
        self
    }
}

impl Styled for SearchBox {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// A search box's insets at one size, from Fluent's SearchBox styles.
struct Metrics {
    /// The frame's padding inside its side stroke, before the glyph and,
    /// while focused, after the trailing slot.
    frame_inset: Pixels,
    /// The `input` slot's padding before the text.
    text_before: Pixels,
    /// The `input` slot's padding after the text while the field is not
    /// focused, which is when the frame has none of its own there.
    text_after: Pixels,
    /// The trailing slot's padding before the clear button.
    trailing_inset: Pixels,
    /// The edge of the search glyph and of the clear glyph.
    glyph: Pixels,
}

impl Metrics {
    fn new(size: FluentSize, theme: &FluentTheme) -> Self {
        let spacing = &theme.spacing.horizontal;
        // Fluent's root padding steps a half step at a time: small and large
        // take the nudged steps, `spacingHorizontalSNudge` and
        // `spacingHorizontalMNudge`. The text's trailing padding is the same
        // step.
        let frame_inset = match size {
            FluentSize::Small => spacing.s_nudge,
            FluentSize::Medium => spacing.s,
            FluentSize::Large => spacing.m_nudge,
        };
        // The glyphs are Fluent's 20px designs at the size the field's text
        // calls for: 16px in a small field, as the dismiss slot's own small
        // style sets, and the tier's icon size otherwise.
        let glyph = match size {
            FluentSize::Small => px(16.),
            FluentSize::Medium | FluentSize::Large => size.icon_size(),
        };
        Self {
            frame_inset,
            text_before: spacing.s_nudge,
            text_after: frame_inset,
            trailing_inset: spacing.m,
            glyph,
        }
    }
}

impl RenderOnce for SearchBox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // Escape clears a search field only while it has text, unless the
        // caller disables it. Base's `InputBaseState::escape` propagates
        // Escape when the input is already empty.
        let clear_on_escape = self.clear_on_escape;
        self.state.update(cx, |state, _| {
            state.set_clean_on_escape(clear_on_escape);
        });
        let (disabled, read_only, focused) = {
            let presentation = self.state.read(cx).presentation();
            let disabled = presentation.is_disabled();
            let focused = !disabled && presentation.focus_handle().is_focused(window);
            (disabled, presentation.is_readonly(), focused)
        };

        let size = crate::size::resolve_control_size(self.size, cx);
        let theme = cx.fluent();
        let metrics = Metrics::new(size, theme);
        // The underline field has no side strokes for the insets to clear.
        let side_stroke = match self.appearance {
            SearchBoxAppearance::Underline => px(0.),
            _ => theme.stroke.thin,
        };
        let glyph_color: Hsla = theme.colors.neutral_foreground_3;
        let disabled_color: Hsla = theme.colors.neutral_foreground_disabled;

        // Fluent keeps the shadow on a disabled field, whose fill is
        // transparent. A browser paints a shadow outside the box only, and
        // GPUI under all of it, where it would show through that fill
        // (gpui-pre-wgpu 0.3.16 `src/shaders.wgsl:1120`): a disabled field is
        // drawn flat instead. See `known-differences/searchbox.txt`.
        let shadow =
            (self.appearance.has_shadow() && !disabled).then(|| theme.shadows.shadow_2.clone());
        let glyph_color = if let Some(ink) = crate::row::ink()
            .filter(|_| disabled || self.appearance == SearchBoxAppearance::Underline)
        {
            ink
        } else if disabled {
            disabled_color
        } else {
            glyph_color
        };

        let search_icon = div()
            .id(part::SEARCH_ICON)
            .test_support()
            .flex()
            .flex_none()
            .size(metrics.glyph)
            // The `input` slot's own padding before the text, which the
            // field's text box does not have.
            .me(metrics.text_before, cx)
            .child(
                Icon::new(IconName::Search)
                    .with_edge(metrics.glyph)
                    .with_color(glyph_color),
            );

        // The clear button exists only while the field has focus: Fluent
        // collapses the trailing slot to nothing at rest, and its button
        // with it.
        let clear_button = focused.then(|| {
            let state = self.state.clone();
            let on_clear = self.on_clear.clone();
            let can_clear = !read_only;
            gpui_kit::base::Button::new(part::CLEAR_BUTTON)
                // Fluent's is a span with `tabIndex=-1`: reachable by the
                // pointer only, and pressing it leaves focus in the field.
                .tab_stop(false)
                .focusable(false)
                .disabled(!can_clear)
                .accessibility_label(self.clear_label.clone())
                .flex()
                .flex_none()
                .size(metrics.glyph)
                .cursor_pointer()
                .child(
                    Icon::new(dismiss_icon(IconName::Dismiss, size, cx))
                        .into_svg(IconSlot::at(metrics.glyph, size, cx), glyph_color)
                        .id("glyph")
                        .test_support(),
                )
                .on_click(move |event, window, cx| {
                    if !can_clear {
                        return;
                    }
                    state.update(cx, |state, cx| {
                        state.clean(window, cx);
                        state.focus(window, cx);
                    });
                    if let Some(on_clear) = &on_clear {
                        on_clear(event, window, cx);
                    }
                })
        });
        let trailing = div()
            .id(part::TRAILING)
            .test_support()
            .flex()
            .flex_none()
            .items_center()
            .map(|slot| match clear_button {
                Some(button) => slot.ps(metrics.trailing_inset, cx).child(button),
                None => slot.size_0().overflow_hidden(),
            });
        let after = div()
            .flex()
            .flex_none()
            .items_center()
            // At rest the `input` slot keeps a padding after the text and the
            // frame none; with focus it is the other way round.
            .when(!focused, |after| after.ps(metrics.text_after, cx))
            .child(trailing);

        let mut input = Input::new(&self.state)
            .default_action_on_enter(false)
            .with_appearance(self.appearance.field())
            .with_size(size)
            .invalid(self.invalid)
            // A search field, as Fluent's `<input type="search">` is.
            .with_role(Role::SearchInput)
            .before(search_icon)
            .after(after);
        if let Some(id) = self.id {
            input = input.id(id);
        }
        if let Some(label) = self.accessibility_label {
            input = input.accessibility_label(label);
        }
        if let Some(on_change) = self.on_change {
            input = input.on_change(move |value, window, cx| on_change(value, window, cx));
        }
        if let Some(on_enter) = self.on_enter {
            input = input.on_enter(move |modifiers, window, cx| on_enter(modifiers, window, cx));
        }
        input
            // Fluent's SearchBox puts no gap between its slots and keeps its
            // own insets, which replace the field's.
            .gap(px(0.))
            .ps(side_stroke + metrics.frame_inset, cx)
            .pe(
                side_stroke + if focused { metrics.frame_inset } else { px(0.) },
                cx,
            )
            .when_some(shadow, |input, shadow| input.shadow(shadow))
            .refine_style(&self.style)
    }
}
