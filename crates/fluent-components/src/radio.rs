//! Radio and RadioGroup: one choice out of several.

use std::rc::Rc;

use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::base::{LayoutDirection, LogicalStyledExt as _, StyledExt as _, TestSupportExt as _};
use gpui_kit::{
    App, Axis, ElementId, FocusHandle, InteractiveElement as _, IntoElement, ParentElement as _,
    Pixels, RenderOnce, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled,
    Window, div, prelude::FluentBuilder as _,
};

use crate::access_key::AccessKey;
use crate::pointer::{GroupPressStyle as _, Hover, HoverStyle as _};
use crate::{
    FluentSize, Sizable, Text, TextRole,
    focus::{focus_outline, is_focus_visible},
    row::selection::{self, Indicator, RowInk},
};

type ChangeHandler = Rc<dyn Fn(&bool, &mut Window, &mut App)>;
type GroupChangeHandler = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

/// Group name linking a radio's indicator, dot and label to its root's
/// pointer state.
///
/// One constant is correct for every instance: a group resolves against the
/// nearest ancestor that declares it, which is always the part's own radio.
const RADIO_GROUP: &str = "fluent-radio";

/// How large the dot of a checked radio is, as a part of its circle.
///
/// The reference draws the dot as the indicator's `::after`, the size of the
/// indicator and scaled by `matrix(0.625, 0, 0, 0.625, 0, 0)`
/// (`reference/measurements/radio.md`, part `dot`): 10px across in the 16px
/// circle. No token holds the factor.
const DOT_SCALE: f32 = 0.625;

/// How far below the top of its line a label's second line of text starts.
///
/// Fluent's second line is a 12px/16px `Text` inside the label, whose own
/// 20px line height is the least a line of it can be: the smaller text sits
/// on the baseline a 14px text would have there, which puts its box 3px
/// down the line and leaves 1px under it. Measured: `parts.subtext.box.y` is
/// 29 in `radio/subtext/unchecked/label-after/rest`, whose second line
/// starts at y=26 (`reference/measurements/radio.md`).
const SUBTEXT_DROP: Pixels = gpui_kit::px(3.);

/// The edge of the indicator's circle.
///
/// 16px in `reference/measurements/radio.md`, part `indicator`. The compact
/// tier keeps the same circle and reduces its margins.
const INDICATOR_EDGE: Pixels = gpui_kit::px(16.);

/// What a required group says of itself after its name.
const REQUIRED_DESCRIPTION: &str = "Required";

/// The element ids of a radio's parts, below the radio's own id.
///
/// With `test-support` each part is observed under its id, so a UI test or
/// the reference suite can find the box the part was laid out at. The names
/// are those of `reference/cases/radio.md`.
pub mod part {
    /// The circle.
    pub const INDICATOR: &str = "indicator";
    /// The dot of a checked radio, inside the circle.
    pub const DOT: &str = "dot";
    /// The label's text box, inside the label's padding: both lines of a
    /// label that has a second one.
    pub const LABEL: &str = "label";
    /// The second line's text box, inside [`LABEL`], on a radio with a
    /// [`subtext`](super::Radio::subtext).
    pub const SUBTEXT: &str = "subtext";
}

/// Where a radio's label sits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RadioLabelPosition {
    /// After the circle, which is Fluent's default reading order.
    #[default]
    After,
    /// Below the circle and centred on it, for a row of choices that are
    /// read across.
    Below,
}

/// A Fluent 2 radio: one choice of a set, of which exactly one is checked.
///
/// Activation, focus, keyboard and the accessibility role and state belong to
/// [`gpui_kit::base::Radio`]; this type owns Fluent's circle, dot and label.
/// Put the radios of one choice in a [`RadioGroup`], which makes them one tab
/// stop and moves between them with the arrow keys.
///
/// The value is controlled: pass `checked` in, and check the radio that
/// `on_change` reports. A radio only ever asks to be checked, so the handler
/// receives `true`.
///
/// ```ignore
/// Radio::new("compact")
///     .label("Compact")
///     .checked(self.density == Density::Compact)
///     .on_change(cx.listener(|this, _: &bool, _, cx| {
///         this.density = Density::Compact;
///         cx.notify();
///     }))
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct Radio {
    id: ElementId,
    size: Option<FluentSize>,
    checked: bool,
    label: Option<SharedString>,
    subtext: Option<SharedString>,
    label_position: RadioLabelPosition,
    disabled: bool,
    on_change: Option<ChangeHandler>,
    accessibility_label: Option<SharedString>,
    focus_handle: Option<FocusHandle>,
    access_key: Option<AccessKey>,
    tab_index: isize,
    tab_stop: bool,
    /// The radio's one-based place in its group, and the group's length.
    position_in_set: Option<(usize, usize)>,
    style: StyleRefinement,
}

impl Radio {
    /// An unchecked radio with no label.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            size: None,
            checked: false,
            label: None,
            subtext: None,
            label_position: RadioLabelPosition::default(),
            disabled: false,
            on_change: None,
            accessibility_label: None,
            focus_handle: None,
            access_key: None,
            tab_index: 0,
            tab_stop: true,
            position_in_set: None,
            style: StyleRefinement::default(),
        }
    }

    /// The explicit size, or `None` to inherit the group's size or [`crate::control_size`].
    pub fn size(&self) -> Option<FluentSize> {
        self.size
    }

    /// Sets whether this is the checked radio of its set.
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    /// Whether the radio is checked.
    pub fn is_checked(&self) -> bool {
        self.checked
    }

    /// Sets the label.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Sets a second line under the label, in smaller text: what choosing
    /// this radio means, where the label alone does not say.
    ///
    /// It is drawn in the label's colour and follows it in every state. The
    /// circle stays beside the label's first line. A screen reader hears it
    /// as the radio's description, after its name. A radio with no
    /// [`label`](Self::label) draws no second line and still says it.
    pub fn subtext(mut self, subtext: impl Into<SharedString>) -> Self {
        self.subtext = Some(subtext.into());
        self
    }

    /// The second line under the label.
    pub fn subtext_text(&self) -> Option<&SharedString> {
        self.subtext.as_ref()
    }

    /// Puts the label after the circle or below it.
    pub fn with_label_position(mut self, position: RadioLabelPosition) -> Self {
        self.label_position = position;
        self
    }

    /// Prevents activation.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether the radio is disabled.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// Sets the label exposed to accessibility clients, for a radio whose
    /// visible label is not its name, or that has none.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// The access key: Alt and the key focus the radio and choose it from
    /// anywhere in the window, and it is underlined in the label while Alt
    /// is held. Which character to choose, and what comes first where several
    /// controls have it, is as for a Button's access key.
    /// A radio that is chosen already only takes focus.
    pub fn access_key(mut self, key: impl Into<AccessKey>) -> Self {
        self.access_key = Some(key.into());
        self
    }

    /// Uses a caller-owned focus handle.
    pub fn track_focus(mut self, handle: &FocusHandle) -> Self {
        self.focus_handle = Some(handle.clone());
        self
    }

    /// Sets the focus traversal index of a radio outside a [`RadioGroup`].
    /// Inside one the group decides which radio is its tab stop.
    pub fn tab_index(mut self, tab_index: isize) -> Self {
        self.tab_index = tab_index;
        self
    }

    /// Sets whether Tab stops on a radio outside a [`RadioGroup`]. Inside one
    /// the group decides which radio is its tab stop.
    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.tab_stop = tab_stop;
        self
    }

    /// Sets the radio's one-based place among `len` radios, which is what a
    /// screen reader announces as "2 of 3". A [`RadioGroup`] sets it for the
    /// radios it is given, and announces the set's size on the group instead
    /// of on each radio.
    pub fn with_position_in_set(mut self, position: usize, len: usize) -> Self {
        self.position_in_set = Some((position, len));
        self
    }

    /// Sets the handler that is told the radio asks to be checked. It
    /// receives `true`: a checked radio cannot uncheck itself.
    ///
    /// The radio handles the click that checks it: a clickable row the radio
    /// sits in is not activated as well.
    pub fn on_change(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl Sizable for Radio {
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = Some(size);
        self
    }
}

impl Styled for Radio {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// A radio's resolved presentation.
struct Resolved {
    edge: Pixels,
    dot_edge: Pixels,
    radius: Pixels,
    stroke: Pixels,
    indicator_margin: Pixels,
    indicator_top: Pixels,
    label_role: TextRole,
    subtext_role: TextRole,
    subtext_drop: Pixels,
    /// The label's padding: top, right, bottom, left.
    label_padding: [Pixels; 4],
    rest: Indicator,
    hover: Indicator,
    pressed: Indicator,
}

impl Resolved {
    fn new(
        checked: bool,
        disabled: bool,
        has_label: bool,
        size: FluentSize,
        position: RadioLabelPosition,
        fill: Option<RowInk>,
        theme: &FluentTheme,
    ) -> Self {
        let [rest, hover, pressed] = selection::radio(checked, disabled, fill, theme);
        let edge = INDICATOR_EDGE;
        let (indicator_margin, side, label_role, subtext_role, subtext_drop) = match size {
            FluentSize::Small => (
                theme.spacing.vertical.xs,
                theme.spacing.horizontal.xs,
                TextRole::Caption1,
                TextRole::Caption2,
                (theme.typography.caption_1.line_height - theme.typography.caption_2.line_height)
                    / 2.,
            ),
            FluentSize::Medium | FluentSize::Large => (
                theme.spacing.vertical.s,
                theme.spacing.horizontal.s,
                TextRole::Body1,
                TextRole::Caption1,
                SUBTEXT_DROP,
            ),
        };
        let line_height = label_role.token(theme).line_height;
        let (indicator_top, label_padding) = match position {
            // The label's first line is centred on the circle, which the
            // reference does with 8px of padding and a -2px margin above and
            // below. At large text scales the line is taller than the circle
            // and its margins, so the circle drops instead of giving the label
            // negative padding.
            RadioLabelPosition::After => {
                let y = indicator_margin + (edge - line_height) / 2.;
                if has_label && y < Pixels::ZERO {
                    (
                        (line_height - edge) / 2.,
                        [
                            Pixels::ZERO,
                            side,
                            Pixels::ZERO,
                            theme.spacing.horizontal.xs,
                        ],
                    )
                } else {
                    (indicator_margin, [y, side, y, theme.spacing.horizontal.xs])
                }
            }
            RadioLabelPosition::Below => (
                indicator_margin,
                [theme.spacing.vertical.xs, side, indicator_margin, side],
            ),
        };
        Self {
            edge,
            dot_edge: edge * DOT_SCALE,
            radius: theme.radius.circular,
            stroke: theme.stroke.thin,
            indicator_margin,
            indicator_top,
            label_role,
            subtext_role,
            subtext_drop,
            label_padding,
            rest,
            hover,
            pressed,
        }
    }
}

impl RenderOnce for Radio {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // Base would make this handle itself. It is resolved here, the same
        // way, because the focus outline below is a child element and has to
        // be told when the radio has keyboard focus.
        let focus_handle = self.focus_handle.clone().unwrap_or_else(|| {
            window
                .use_keyed_state(self.id.clone(), cx, |_, cx| cx.focus_handle())
                .read(cx)
                .clone()
        });
        // Base `Radio` attaches `on_click` (Enter/Space) only when `!disabled && !checked && on_change.is_some()`.
        // When checked (or without `on_change`), plain Enter does nothing on the radio and yields to a dialog's default action.
        #[cfg(feature = "dialog")]
        let yields_enter = !self.disabled && (self.checked || self.on_change.is_none());
        let focus_visible = !self.disabled && is_focus_visible(&focus_handle, window);

        let theme = cx.fluent();
        let style = Resolved::new(
            self.checked,
            self.disabled,
            self.label.is_some(),
            crate::size::resolve_control_size(self.size, cx),
            self.label_position,
            RowInk::current(),
            theme,
        );
        let font_family = theme.font_family.clone();
        let font_features = theme.font_features.clone();
        let group = RADIO_GROUP;
        let interactive = !self.disabled;
        let shortcut = self
            .access_key
            .and_then(|key| crate::access_key::shortcut(key, cx));
        let access_key = self.access_key.filter(|_| interactive);
        let access_target = self.access_key.map(|key| {
            if !interactive {
                return crate::access_key::claim(key).into_any_element();
            }
            let on_change = self.on_change.as_ref().filter(|_| !self.checked);
            let change = crate::access_key::change(on_change, true);
            crate::access_key::target(key, &focus_handle, true, change).into_any_element()
        });
        // The circle, the dot and the label take the pointer's colours from
        // one answer.
        let hover = Hover::of(self.id.clone(), window);
        let hovered = interactive && hover.is_on();
        let look = if hovered { style.hover } else { style.rest };
        // Fluent rings the whole control, label included, because the label
        // is part of the hit target.
        let outline = focus_visible.then(|| focus_outline(theme, window));

        // The dot is the circle's own colour scaled down in the reference; it
        // is an element here, a circle of the scaled size centred in the
        // indicator, which paints the same pixels.
        let dot = self.checked.then(|| {
            div()
                .id(part::DOT)
                .test_support()
                .size(style.dot_edge)
                .flex_none()
                .rounded(style.radius)
                .bg(look.glyph)
                .when(interactive, |this| {
                    this.group_pressed(group, |pressed| pressed.bg(style.pressed.glyph))
                })
        });

        // Base has no indicator part for a radio: the circle is this layer's.
        let indicator = div()
            .id(part::INDICATOR)
            .test_support()
            .mt(style.indicator_top)
            .mb(style.indicator_margin)
            .mx(style.indicator_margin)
            .size(style.edge)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .rounded(style.radius)
            .border(style.stroke)
            .border_color(look.border)
            .when(interactive, |this| {
                this.group_pressed(group, |pressed| pressed.border_color(style.pressed.border))
            })
            .children(dot);

        // The label takes no colour of its own: the root below carries it, so
        // it follows the pointer over any part of the control.
        let below = self.label_position == RadioLabelPosition::Below;
        // The explicit name wins; without one the visible label is the name,
        // as it is for a native radio and its `<label>`.
        let accessibility_label = self.accessibility_label.or_else(|| self.label.clone());
        let description = self.subtext.clone();
        let line_height = style.label_role.token(theme).line_height;
        let rtl = LayoutDirection::global(cx).is_rtl();
        let label = self.label.map(|label| {
            let [top, end, bottom, start] = style.label_padding;
            let padded = div().pt(top).pe(end, cx).pb(bottom).ps(start, cx);
            let first_line = Text::new(label)
                .underline_key(access_key)
                .presentational(true)
                .with_role(style.label_role)
                .font_family(font_family.clone())
                .font_features(font_features.clone());
            let Some(subtext) = self.subtext else {
                return padded.min_w_0().child(first_line.with_id(part::LABEL));
            };
            // Two lines: the label's own, and under it a line of the same
            // height that holds the smaller text, dropped to the baseline
            // the label's text would have there. Below the circle both are
            // centred, as the label's `text-align` centres them.
            let second_line = div().h(line_height).pt(style.subtext_drop).child(
                Text::new(subtext)
                    .presentational(true)
                    .with_id(part::SUBTEXT)
                    .with_role(style.subtext_role)
                    .font_family(font_family.clone())
                    .font_features(font_features.clone()),
            );
            padded.child(
                div()
                    .id(part::LABEL)
                    .test_support()
                    .flex()
                    .flex_col()
                    .map(|this| match (below, rtl) {
                        (true, _) => this.items_center(),
                        (false, true) => this.items_end(),
                        (false, false) => this.items_start(),
                    })
                    .child(first_line)
                    .child(second_line),
            )
        });

        let radio = gpui_kit::base::Radio::new(self.id)
            .checked(self.checked)
            .disabled(self.disabled)
            .tab_index(self.tab_index)
            .tab_stop(self.tab_stop)
            .track_focus(&focus_handle)
            .when(description.is_none(), |this| this.min_w_0())
            .group(RADIO_GROUP)
            .relative()
            .map(|this| match below {
                // Below, the circle and the label are a column centred on
                // each other, as wide as the wider of the two.
                true => this.flex().flex_col().items_center(),
                false => this.flex_row_dir(cx).items_start(),
            })
            .text_color(style.rest.label)
            .when(interactive, |this| this.cursor_pointer())
            .when(interactive, |this| {
                this.active(|pressed| pressed.text_color(style.pressed.label))
            })
            .when_some(self.position_in_set, |this, (position, len)| {
                this.set_position(position, len)
            })
            .when_some(accessibility_label, |this, label| {
                this.accessibility_label(label)
            })
            .when_some(shortcut, |this, shortcut| this.aria_keyshortcuts(shortcut))
            // The second line is what there is to say of the choice beyond
            // its name.
            .when_some(description, |this, description| {
                this.aria_description(description)
            })
            .when_some(self.on_change, |this, handler| {
                this.on_change(move |checked, _, window, cx| {
                    // The click is the radio's: a clickable ancestor does
                    // not also act on it.
                    cx.stop_propagation();
                    handler(&checked, window, cx)
                })
            });
        #[cfg(feature = "dialog")]
        let radio = radio.when(yields_enter, |this| {
            this.on_key_down(crate::dialog::yield_default_action_for(
                focus_handle.clone(),
            ))
        });
        let radio = radio
            .child(indicator)
            .children(label)
            .children(outline)
            .children(access_target)
            .refine_style(&self.style)
            // After the caller's style, which GPUI's hover style would win
            // over.
            .hover_on(hovered, |hovered| hovered.text_color(style.hover.label));
        hover.track(radio)
    }
}

/// How a [`RadioGroup`] lays its radios out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RadioGroupLayout {
    /// One radio under another, each label after its circle. The default.
    #[default]
    Vertical,
    /// The radios in a row, each label after its circle.
    Horizontal,
    /// The radios in a row, each label below its circle.
    HorizontalStacked,
}

impl RadioGroupLayout {
    /// The direction the radios run in, which is what a screen reader hears
    /// as the group's orientation.
    pub fn axis(self) -> Axis {
        match self {
            Self::Vertical => Axis::Vertical,
            Self::Horizontal | Self::HorizontalStacked => Axis::Horizontal,
        }
    }
}

/// A Fluent 2 radio group: the radios of one choice.
///
/// The group is one tab stop. Tab enters it on the checked radio, or the
/// first enabled one when none is checked, and leaves it again. The arrow
/// keys move between the enabled radios, wrapping at both ends, and check the
/// radio they land on. All of that, and the group's role and orientation,
/// belong to [`gpui_kit::base::RadioGroup`]; this type lays the radios out as
/// Fluent does, numbers them for a screen reader, and can hold the choice for
/// them.
///
/// The value is controlled. Either check each radio yourself and listen to
/// each, or give the group the checked radio's index and one handler:
///
/// ```ignore
/// RadioGroup::new("density")
///     .accessibility_label("Density")
///     .radio(Radio::new("compact").label("Compact"))
///     .radio(Radio::new("comfortable").label("Comfortable"))
///     .selected_index(self.density)
///     .on_change(cx.listener(|this, index: &usize, _, cx| {
///         this.density = Some(*index);
///         cx.notify();
///     }))
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct RadioGroup {
    id: ElementId,
    size: Option<FluentSize>,
    radios: Vec<Radio>,
    layout: RadioGroupLayout,
    disabled: bool,
    required: bool,
    /// The checked radio, when the group holds the choice: `Some(None)` is a
    /// group that holds it and has none checked.
    selected: Option<Option<usize>>,
    on_change: Option<GroupChangeHandler>,
    accessibility_label: Option<SharedString>,
    style: StyleRefinement,
}

impl RadioGroup {
    /// A group with no radios in it yet.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            size: None,
            radios: Vec::new(),
            layout: RadioGroupLayout::default(),
            disabled: false,
            required: false,
            selected: None,
            on_change: None,
            accessibility_label: None,
            style: StyleRefinement::default(),
        }
    }

    /// The size for radios without an explicit size, or `None` to follow [`crate::control_size`].
    pub fn size(&self) -> Option<FluentSize> {
        self.size
    }

    /// Adds a radio after the ones already there.
    pub fn radio(mut self, radio: Radio) -> Self {
        self.radios.push(radio);
        self
    }

    /// Adds radios after the ones already there.
    pub fn radios(mut self, radios: impl IntoIterator<Item = Radio>) -> Self {
        self.radios.extend(radios);
        self
    }

    /// Sets how the radios are laid out.
    pub fn with_layout(mut self, layout: RadioGroupLayout) -> Self {
        self.layout = layout;
        self
    }

    /// How the radios are laid out.
    pub fn layout(&self) -> RadioGroupLayout {
        self.layout
    }

    /// Disables every radio of the group.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether the whole group is disabled.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// Marks the choice as one that must be made: the group's accessibility
    /// description says "Required".
    ///
    /// Nothing is drawn, as in Fluent, whose `RadioGroup` has no label of its
    /// own to mark. Put the group in a `Field` with
    /// `required(true)`, whose label carries the `*`, and name the group
    /// with the field's `accessible_name()`.
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    /// Whether the choice is marked as required.
    pub fn is_required(&self) -> bool {
        self.required
    }

    /// Checks the radio at `index`, counted from zero, and unchecks the
    /// others; `None` leaves every radio unchecked. A group this is not
    /// called on leaves each radio as it was built.
    pub fn selected_index(mut self, index: impl Into<Option<usize>>) -> Self {
        self.selected = Some(index.into());
        self
    }

    /// The index the group was told is checked.
    pub fn selection(&self) -> Option<usize> {
        self.selected.flatten()
    }

    /// Sets the name exposed to accessibility clients: what the choice is.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Sets the handler that is told which radio asks to be checked, by its
    /// index counted from zero. A radio's own `on_change` runs first.
    pub fn on_change(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl Sizable for RadioGroup {
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = Some(size);
        self
    }
}

impl Styled for RadioGroup {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for RadioGroup {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let rtl = LayoutDirection::global(cx).is_rtl();
        let len = self.radios.len();
        let layout = self.layout;
        let radios = self
            .radios
            .into_iter()
            .enumerate()
            .map(|(index, mut radio)| {
                radio.size = radio.size.or(self.size);
                if self.disabled {
                    radio.disabled = true;
                }
                if let Some(selected) = self.selected {
                    radio.checked = selected == Some(index);
                }
                if layout == RadioGroupLayout::HorizontalStacked {
                    radio.label_position = RadioLabelPosition::Below;
                }
                if radio.position_in_set.is_none() {
                    radio.position_in_set = Some((index + 1, len));
                }
                if let Some(group_handler) = self.on_change.clone() {
                    let own = radio.on_change.take();
                    radio.on_change = Some(Rc::new(move |checked, window, cx| {
                        if let Some(own) = &own {
                            own(checked, window, cx);
                        }
                        group_handler(&index, window, cx);
                    }));
                }
                radio
            });

        // The radios touch: the space between them is each one's own margins
        // and padding, and each is as wide as its own content.
        gpui_kit::base::RadioGroup::new(self.id)
            .map(crate::row::block_row_keys)
            .when(len == 0, |this| this.aria_size_of_set(0))
            .axis(layout.axis())
            .map(|this| match layout {
                RadioGroupLayout::Vertical => this
                    .flex()
                    .flex_col()
                    .when(rtl, |this| this.items_end())
                    .when(!rtl, |this| this.items_start()),
                RadioGroupLayout::Horizontal | RadioGroupLayout::HorizontalStacked => {
                    this.flex_row_dir(cx).items_start()
                }
            })
            .when_some(self.accessibility_label, |this, label| {
                this.aria_label(label)
            })
            // GPUI has no required flag to set (`docs/accessibility.md`,
            // "Flags and enumerated states with no setter"), so it is said in
            // words, as Field says it of its control.
            .when(self.required, |this| {
                this.aria_description(REQUIRED_DESCRIPTION)
            })
            .children(radios)
            .refine_style(&self.style)
    }
}
