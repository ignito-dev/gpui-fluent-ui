//! Switch: a setting that is on or off, with its label.

use std::rc::Rc;

use fluent_assets::IconName;
use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::base::{
    Easing, LayoutDirection, LogicalStyledExt as _, StyledExt as _, TestSupportExt as _,
    Transition, transition,
};
use gpui_kit::{
    App, ElementId, FocusHandle, Hsla, InteractiveElement as _, IntoElement, ParentElement as _,
    Pixels, RenderOnce, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled,
    Window, div, prelude::FluentBuilder as _, px,
};

use crate::access_key::AccessKey;
use crate::pointer::{GroupPressStyle as _, Hover};
use crate::{
    FluentSize, Icon, Label, Sizable, Text, TextRole,
    focus::{focus_outline, is_focus_visible},
    paint::border_on,
};

type ChangeHandler = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// Group name linking a switch's track and thumb to its root's pointer state.
///
/// One constant is correct for every instance: a group resolves against the
/// nearest ancestor that declares it, which is always the part's own switch.
const SWITCH_GROUP: &str = "fluent-switch";

/// The track's width and height, medium and small.
///
/// 40×20 and 32×16 in `reference/measurements/switch.md`, part `indicator`.
/// Fluent has no size token for a switch's track.
pub(crate) const TRACK_MEDIUM: (Pixels, Pixels) = (px(40.), px(20.));
pub(crate) const TRACK_SMALL: (Pixels, Pixels) = (px(32.), px(16.));

/// The thumb's edge, medium and small.
///
/// The reference's thumb is the `CircleFilled` glyph at the track's font
/// size: 18px and 14px (`reference/measurements/switch.md`, part `thumb`).
/// The glyph's circle is drawn inside that square.
pub(crate) const THUMB_MEDIUM: Pixels = px(18.);
pub(crate) const THUMB_SMALL: Pixels = px(14.);

/// The element ids of a switch's parts, below the switch's own id.
///
/// With `test-support` each part is observed under its id, so a UI test or
/// the reference suite can find the box the part was laid out at. The names
/// are those of `reference/cases/switch.md`.
pub mod part {
    /// The track the thumb slides along.
    pub const INDICATOR: &str = "indicator";
    /// The thumb.
    pub const THUMB: &str = "thumb";
    /// The label's text box, inside the label's padding.
    pub const LABEL: &str = "label";
    /// The required marker, `*`, after the label's text: below
    /// [`LABEL`], on a switch that is [`required`](super::Switch::required).
    pub const REQUIRED: &str = crate::label::part::REQUIRED;
}

/// What a required switch says of itself after its name, as Field does for
/// its control: GPUI has no required flag to set (`docs/accessibility.md`,
/// "Flags and enumerated states with no setter").
const REQUIRED_DESCRIPTION: &str = "Required";

/// Where a switch's label sits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SwitchLabelPosition {
    /// After the track, which is Fluent's default reading order.
    #[default]
    After,
    /// Before the track, for a settings row whose switches line up at the
    /// end.
    Before,
    /// Above the track.
    Above,
}

/// A Fluent 2 switch: a setting that is on or off and takes effect at once.
///
/// Activation, focus, the keyboard and the accessibility role and state belong
/// to [`gpui_kit::base::Switch`]; this type owns Fluent's track, thumb and
/// label. The thumb slides over the theme's normal duration on the easy-ease
/// curve, and the track's colours cross-fade with it; under reduced motion
/// both finish at once.
///
/// The value is controlled: pass `checked` in, and store what `on_change`
/// reports.
///
/// ```ignore
/// Switch::new("wifi")
///     .label("Wi-Fi")
///     .checked(self.wifi)
///     .on_change(cx.listener(|this, on: &bool, _, cx| {
///         this.wifi = *on;
///         cx.notify();
///     }))
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct Switch {
    id: ElementId,
    checked: bool,
    label: Option<SharedString>,
    label_position: SwitchLabelPosition,
    size: Option<FluentSize>,
    disabled: bool,
    required: bool,
    on_change: Option<ChangeHandler>,
    accessibility_label: Option<SharedString>,
    focus_handle: Option<FocusHandle>,
    access_key: Option<AccessKey>,
    tab_index: isize,
    tab_stop: bool,
    style: StyleRefinement,
}

impl Switch {
    /// A switch that is off, with no label.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            checked: false,
            label: None,
            label_position: SwitchLabelPosition::default(),
            size: None,
            disabled: false,
            required: false,
            on_change: None,
            accessibility_label: None,
            focus_handle: None,
            access_key: None,
            tab_index: 0,
            tab_stop: true,
            style: StyleRefinement::default(),
        }
    }

    /// Sets whether the switch is on.
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    /// Whether the switch is on.
    pub fn is_checked(&self) -> bool {
        self.checked
    }

    /// Sets the label.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Puts the label after the track, before it, or above it.
    pub fn with_label_position(mut self, position: SwitchLabelPosition) -> Self {
        self.label_position = position;
        self
    }

    /// Prevents activation.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether the switch is disabled.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// Marks the switch as one that must be answered: its label carries
    /// Fluent's required marker, a `*` after the text, and its accessibility
    /// description says "Required".
    ///
    /// The marker is the label's, so a switch with no label draws none and
    /// only says it. A required label is set on one line.
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    /// Whether the switch is marked as required.
    pub fn is_required(&self) -> bool {
        self.required
    }

    /// Sets the label exposed to accessibility clients, for a switch whose
    /// visible label is not its name, or that has none.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// The access key: Alt and the key focus the switch and flip it from
    /// anywhere in the window, and it is underlined in the label while Alt
    /// is held. Which character to choose, and what comes first where several
    /// controls have it, is as for a Button's access key.
    pub fn access_key(mut self, key: impl Into<AccessKey>) -> Self {
        self.access_key = Some(key.into());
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

    /// Sets whether Tab stops on the switch. A switch that is not a tab stop
    /// can still be focused by the pointer or through its handle.
    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.tab_stop = tab_stop;
        self
    }

    /// Sets the handler that receives the value the switch asks to change
    /// to.
    ///
    /// The switch handles the click that changes it: a clickable row the
    /// switch sits in is not activated as well.
    pub fn on_change(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

/// Fluent's switch has two sizes, medium and small; large is drawn as
/// medium.
impl Sizable for Switch {
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = Some(size);
        self
    }
}

impl Styled for Switch {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// A switch's colours in one pointer state.
#[derive(Clone, Copy)]
struct Tone {
    track: Hsla,
    border: Hsla,
    thumb: Hsla,
}

/// A switch's resolved presentation.
struct Resolved {
    track: (Pixels, Pixels),
    thumb: Pixels,
    stroke: Pixels,
    radius: Pixels,
    margin: Pixels,
    /// The space above and below the track.
    margin_y: Pixels,
    /// How far the thumb is from the track's start when the switch is on.
    travel: Pixels,
    text_role: TextRole,
    /// The label's padding: top, right, bottom, left.
    label_padding: [Pixels; 4],
    label: Hsla,
    rest: Tone,
    hover: Tone,
    pressed: Tone,
}

impl Tone {
    fn on_row(self, theme: &FluentTheme) -> Option<Self> {
        let ink = crate::row::ink()?;
        if self.track.a > 0. && self.track != theme.colors.compound_brand_background {
            return None;
        }
        Some(Self {
            border: ink,
            thumb: if self.track.a == 0. { ink } else { self.thumb },
            ..self
        })
    }
}

impl Resolved {
    fn new(
        checked: bool,
        disabled: bool,
        size: FluentSize,
        position: SwitchLabelPosition,
        compact: bool,
        labelled: bool,
        theme: &FluentTheme,
    ) -> Self {
        let c = &theme.colors;
        let ink = crate::row::ink();
        let tone = |track, border, thumb| Tone {
            track,
            border,
            thumb,
        };
        let (rest, hover, pressed) = match (disabled, checked) {
            (true, false) => {
                let off = tone(
                    c.transparent_background,
                    c.neutral_stroke_disabled,
                    c.neutral_foreground_disabled,
                );
                (off, off, off)
            }
            (true, true) => {
                let on = tone(
                    c.neutral_background_disabled,
                    c.transparent_stroke_disabled,
                    c.neutral_foreground_disabled,
                );
                (on, on, on)
            }
            // Off, the track is an outline and the thumb is the outline's
            // colour; both step darker with the pointer.
            (false, false) => (
                tone(
                    c.transparent_background,
                    c.neutral_stroke_accessible,
                    c.neutral_stroke_accessible,
                ),
                tone(
                    c.transparent_background,
                    c.neutral_stroke_accessible_hover,
                    c.neutral_stroke_accessible_hover,
                ),
                tone(
                    c.transparent_background,
                    c.neutral_stroke_accessible_pressed,
                    c.neutral_stroke_accessible_pressed,
                ),
            ),
            // On, the track is filled with the brand and the thumb is the
            // inverted foreground. The border is transparent, except in high
            // contrast, where it is the window text at rest and the
            // highlight under the pointer.
            (false, true) => (
                tone(
                    c.compound_brand_background,
                    c.transparent_stroke,
                    c.neutral_foreground_inverted,
                ),
                tone(
                    c.compound_brand_background_hover,
                    c.transparent_stroke_interactive,
                    c.neutral_foreground_inverted,
                ),
                tone(
                    c.compound_brand_background_pressed,
                    c.transparent_stroke_interactive,
                    c.neutral_foreground_inverted,
                ),
            ),
        };

        let (track, thumb, text_role, text) = match size {
            FluentSize::Small => (
                TRACK_SMALL,
                THUMB_SMALL,
                TextRole::Caption1,
                theme.typography.caption_1,
            ),
            FluentSize::Medium | FluentSize::Large => (
                TRACK_MEDIUM,
                THUMB_MEDIUM,
                TextRole::Body1,
                theme.typography.body_1,
            ),
        };
        let stroke = theme.stroke.thin;
        let margin = theme.spacing.vertical.s;
        // Fluent's margin makes a small switch 32px tall, a third more than
        // the small controls beside it. In a compact application it is as
        // tall as they are, or as its label's line where that is taller.
        let margin_y = if compact && position != SwitchLabelPosition::Above {
            let line = if labelled { text.line_height } else { px(0.) };
            (size.control_height().max(line) - track.1) / 2.
        } else {
            margin
        };
        let label_padding = match position {
            // Beside the track the label's line is centred on it.
            SwitchLabelPosition::After | SwitchLabelPosition::Before => {
                let y = margin_y + (track.1 - text.line_height) / 2.;
                let (near, far) = (theme.spacing.horizontal.xs, theme.spacing.horizontal.s);
                match position {
                    SwitchLabelPosition::After => [y, far, y, near],
                    _ => [y, near, y, far],
                }
            }
            SwitchLabelPosition::Above => [
                theme.spacing.vertical.xs,
                theme.spacing.horizontal.s,
                theme.spacing.vertical.xs,
                theme.spacing.horizontal.s,
            ],
        };
        Self {
            track,
            thumb,
            stroke,
            radius: theme.radius.circular,
            margin,
            margin_y,
            // The thumb sits inside the track's stroke at both ends.
            travel: track.0 - stroke * 2. - thumb,
            text_role,
            label_padding,
            label: ink.unwrap_or(if disabled {
                c.neutral_foreground_disabled
            } else {
                c.neutral_foreground_1
            }),
            rest,
            hover: hover.on_row(theme).unwrap_or(hover),
            pressed: pressed.on_row(theme).unwrap_or(pressed),
        }
    }
}

impl RenderOnce for Switch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // Base would make this handle itself. It is resolved here, the same
        // way, because the focus outline below is a child element and has to
        // be told when the switch has keyboard focus.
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
        let style = Resolved::new(
            self.checked,
            self.disabled,
            size,
            self.label_position,
            crate::size::is_compact(size, cx),
            self.label.is_some(),
            theme,
        );
        let font_family = theme.font_family.clone();
        let font_features = theme.font_features.clone();
        let outline = focus_visible.then(|| focus_outline(theme, window));
        // The reference moves the thumb with a `transform` over 0.2s on
        // `cubic-bezier(0.33, 0, 0.67, 1)`, and fades the track's background,
        // border and colour with it: the theme's normal duration on its
        // easy-ease curve. `Transition` finishes at once under reduced motion.
        let curve = theme.curve.easy_ease;
        let policy = Transition::new(theme.duration.normal).easing(
            Easing::cubic_bezier(curve.x1, curve.y1, curve.x2, curve.y2).unwrap_or(Easing::Linear),
        );

        let highlighted = style.rest.on_row(theme);
        let channel = |name: &'static str| ElementId::from((self.id.clone(), name));
        let offset = transition(
            channel("thumb-offset"),
            if self.checked { style.travel } else { px(0.) },
            policy.clone(),
            window,
            cx,
        );
        let rest = Tone {
            track: transition(
                channel("track-fill"),
                style.rest.track,
                policy.clone(),
                window,
                cx,
            ),
            border: transition(
                channel("track-border"),
                style.rest.border,
                policy.clone(),
                window,
                cx,
            ),
            thumb: transition(channel("thumb-fill"), style.rest.thumb, policy, window, cx),
        };
        // Do not fade from the old canvas colour into HighlightText.
        let rest = highlighted.unwrap_or(rest);
        let rtl = LayoutDirection::global(cx).is_rtl();
        let interactive = !self.disabled;
        let shortcut = self
            .access_key
            .and_then(|key| crate::access_key::shortcut(key, cx));
        let access_key = self.access_key.filter(|_| interactive);
        let access_target = self.access_key.map(|key| {
            if !interactive {
                return crate::access_key::claim(key).into_any_element();
            }
            let change = crate::access_key::change(self.on_change.as_ref(), !self.checked);
            crate::access_key::target(key, &focus_handle, true, change).into_any_element()
        });
        // The track and the thumb take the pointer's colours from one
        // answer.
        let hover = Hover::of(self.id.clone(), window);
        let hovered = interactive && hover.is_on();
        let look = if hovered { style.hover } else { rest };

        let thumb = Icon::new(IconName::CircleFilled)
            .into_svg(style.thumb, rest.thumb)
            .when(hovered, |thumb| thumb.text_color(look.thumb))
            .id(part::THUMB)
            .test_support()
            .ms(offset, cx)
            .when(interactive, |this| {
                this.group_pressed(SWITCH_GROUP, |pressed| {
                    pressed.text_color(style.pressed.thumb)
                })
            });

        let above = self.label_position == SwitchLabelPosition::Above;
        let track = div()
            .id(part::INDICATOR)
            .test_support()
            .mx(style.margin)
            .my(style.margin_y)
            .when(above, |this| this.mt_0())
            .w(style.track.0)
            .h(style.track.1)
            .flex_row_dir(cx)
            .flex_none()
            .items_center()
            .rounded(style.radius)
            .border(style.stroke)
            .bg(look.track)
            .border_color(border_on(look.track, look.border))
            .when(interactive, |this| {
                this.group_pressed(SWITCH_GROUP, |pressed| {
                    pressed
                        .bg(style.pressed.track)
                        .border_color(border_on(style.pressed.track, style.pressed.border))
                })
            })
            .child(thumb);

        // The explicit name wins; without one the visible label is the name.
        let accessibility_label = self.accessibility_label.or_else(|| self.label.clone());
        let label = self.label.map(|label| {
            let [top, end, bottom, start] = style.label_padding;
            // The label gives way when the switch is narrower than its
            // text, which then wraps under itself; the track does not.
            let padded = div().min_w_0().pt(top).pe(end, cx).pb(bottom).ps(start, cx);
            if self.required {
                // Fluent hands `required` and `disabled` to the switch's
                // Label, which draws the marker; so does this. The label's
                // tiers are the switch's: caption at small, body otherwise.
                return padded.child(
                    Label::new(label)
                        .underline_key(access_key)
                        .with_id(part::LABEL)
                        .with_size(match size {
                            FluentSize::Small => FluentSize::Small,
                            FluentSize::Medium | FluentSize::Large => FluentSize::Medium,
                        })
                        .required(true)
                        .disabled(self.disabled),
                );
            }
            padded.child(
                Text::new(label)
                    .underline_key(access_key)
                    .presentational(true)
                    .with_id(part::LABEL)
                    .with_role(style.text_role)
                    .font_family(font_family.clone())
                    .font_features(font_features.clone()),
            )
        });
        let (first, second) = match self.label_position {
            SwitchLabelPosition::Before => (label, None),
            SwitchLabelPosition::After | SwitchLabelPosition::Above => (None, label),
        };
        let (first, second) = if above {
            (second, first)
        } else {
            (first, second)
        };

        #[cfg(feature = "dialog")]
        let yields_enter = !self.disabled && self.on_change.is_none();
        let switch = gpui_kit::base::Switch::new(self.id)
            .checked(self.checked)
            .disabled(self.disabled)
            .tab_index(self.tab_index)
            .tab_stop(self.tab_stop)
            .track_focus(&focus_handle)
            .map(|el| crate::row::allow_row_keys(el, row_key_focus));
        #[cfg(feature = "dialog")]
        let switch = switch.when(yields_enter, |this| {
            this.on_key_down(crate::dialog::yield_default_action_for(
                focus_handle.clone(),
            ))
        });
        let switch = switch
            .group(SWITCH_GROUP)
            .relative()
            .map(|this| {
                if above {
                    this.flex()
                        .flex_col()
                        .when(rtl, |this| this.items_end())
                        .when(!rtl, |this| this.items_start())
                } else {
                    this.flex_row_dir(cx).items_start()
                }
            })
            .text_color(style.label)
            .when(interactive, |this| this.cursor_pointer())
            .when_some(accessibility_label, |this, label| {
                this.accessibility_label(label)
            })
            .when_some(shortcut, |this, shortcut| this.aria_keyshortcuts(shortcut))
            .when(self.required, |this| {
                this.aria_description(REQUIRED_DESCRIPTION)
            })
            .when_some(self.on_change, |this, handler| {
                this.on_change(move |checked, _, window, cx| {
                    // The click is the switch's: a clickable ancestor does
                    // not also act on it.
                    cx.stop_propagation();
                    handler(&checked, window, cx)
                })
            })
            .children(first)
            .child(track)
            .children(second)
            .children(outline)
            .children(access_target)
            .refine_style(&self.style);
        hover.track(switch)
    }
}
