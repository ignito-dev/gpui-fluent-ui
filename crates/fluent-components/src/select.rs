//! Select: Fluent's frame around a list of options to choose one from.
//!
//! Fluent's Select is the browser's own `<select>` in a Fluent frame: the
//! frame is Fluent's and the list is the browser's. GPUI has no native list,
//! so this one opens the [`Dropdown`](crate::Dropdown)'s. What is Select's is
//! the closed control, which differs from a Dropdown's in more than its name:
//! it has no least width, its chevron sits further out and is drawn in the
//! accessible stroke colour, only its top and sides darken under the
//! pointer, every appearance keeps a stroke's room on all four sides, and
//! its focus underline does not darken while pressed.
//!
//! Base's [`Select`](gpui_kit::base::Select) is the trigger's behaviour, as
//! it is the Dropdown's; the option list, its keys and its accessibility are
//! the Dropdown's, taken from `dropdown.rs`.

use std::rc::Rc;

use fluent_assets::IconName;
use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::base::actions::{SelectDown, SelectUp};
use gpui_kit::base::{
    LayoutDirection, LogicalStyledExt as _, Select as BaseSelect, StyledExt as _,
    TestSupportExt as _,
};
use gpui_kit::{
    AnyElement, App, ClickEvent, ElementId, Entity, Focusable as _, Hsla, InteractiveElement as _,
    IntoElement, KeyDownEvent, MouseButton, ParentElement as _, Pixels, RenderOnce, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div,
    prelude::FluentBuilder as _, px, svg, transparent_black,
};

use crate::dropdown::{
    FirstOption, Item, LIST_CONTEXT, LastOption, List, ListboxGroup, ListboxOption, Navigation,
    PickHandler, flat, measure, option_status, typed_text,
};
use crate::input::InputAppearance;
use crate::pointer::{GroupPressStyle as _, Hover};
use crate::{DropdownState, FluentSize, Sizable, TextRole};

/// The element ids of a select's parts.
///
/// With `test-support` each part is observed under its id, so a UI test or
/// the reference suite can find the box it was laid out at. The names are
/// the reference's (`reference/cases/select.md`).
pub mod part {
    /// The box around the bordered control, as wide and as tall: Fluent's
    /// `root`. The bordered control inside it, Fluent's `<select>`, is
    /// Base's `Select` and carries the select's own id, as Fluent's
    /// `<select>` takes the component's `id`: it is the node assistive
    /// technology is given, with the role, the name, the value and the
    /// disabled flag.
    pub const ROOT: &str = "root";
    /// The chevron.
    pub const ICON: &str = "icon";
    /// The open list, as the Dropdown names it.
    pub use crate::dropdown::part::{CHECK_ICON, GROUP_DIVIDER, GROUP_LABEL, LISTBOX};
}

// -- The frame -----------------------------------------------------------------

/// The strokes of a select's frame in one state: its top and sides, and its
/// bottom.
#[derive(Clone, Copy)]
struct Strokes {
    sides: Hsla,
    bottom: Hsla,
}

impl Strokes {
    fn uniform(color: Hsla) -> Self {
        Self {
            sides: color,
            bottom: color,
        }
    }
}

/// A select's frame in one appearance, as Fluent UI React's
/// `useSelectStyles` draws it.
struct Look {
    background: Hsla,
    /// At rest, and whenever it has focus and is not pressed.
    rest: Strokes,
    hover: Strokes,
    pressed: Strokes,
    /// Marked invalid, until it has focus.
    invalid: Option<Strokes>,
    foreground: Hsla,
    icon: Hsla,
    radius: Pixels,
    /// The underline appearance, whose sides' strokes are transparent.
    underline: bool,
}

impl Look {
    fn new(
        appearance: InputAppearance,
        invalid: bool,
        disabled: bool,
        theme: &FluentTheme,
    ) -> Self {
        let c = &theme.colors;
        // Fluent's base border is `1px solid transparent`: every appearance
        // keeps the room of a stroke on all four sides, and a filled select
        // draws none, in high contrast too, where the transparent stroke
        // token would show.
        let none = transparent_black();
        let underline = appearance == InputAppearance::Underline;
        let radius = if underline {
            theme.radius.none
        } else {
            theme.radius.medium
        };
        if disabled {
            // A disabled select is never drawn invalid.
            let strokes = if underline {
                Strokes {
                    sides: c.transparent_stroke_disabled,
                    bottom: c.neutral_stroke_disabled,
                }
            } else {
                Strokes::uniform(c.neutral_stroke_disabled)
            };
            return Self {
                background: c.transparent_background,
                rest: strokes,
                hover: strokes,
                pressed: strokes,
                invalid: None,
                foreground: c.neutral_foreground_disabled,
                icon: c.neutral_foreground_disabled,
                radius,
                underline,
            };
        }
        let background = match appearance {
            InputAppearance::Outline | InputAppearance::FilledLighter => c.neutral_background_1,
            InputAppearance::Underline => c.transparent_background,
            InputAppearance::FilledDarker => c.neutral_background_3,
        };
        let accessible = c.neutral_stroke_accessible;
        let (rest, hover, pressed) = match appearance {
            // The bottom stays the accessible stroke under the pointer.
            InputAppearance::Outline => (
                Strokes {
                    sides: c.neutral_stroke_1,
                    bottom: accessible,
                },
                Strokes {
                    sides: c.neutral_stroke_1_hover,
                    bottom: accessible,
                },
                Strokes {
                    sides: c.neutral_stroke_1_pressed,
                    bottom: accessible,
                },
            ),
            InputAppearance::Underline => {
                let strokes = Strokes {
                    sides: none,
                    bottom: accessible,
                };
                (strokes, strokes, strokes)
            }
            InputAppearance::FilledDarker | InputAppearance::FilledLighter => {
                let strokes = Strokes::uniform(none);
                (strokes, strokes, strokes)
            }
        };
        let red = c.palette_red_border_2;
        let invalid = invalid.then(|| {
            if underline {
                Strokes {
                    sides: none,
                    bottom: red,
                }
            } else {
                Strokes::uniform(red)
            }
        });
        Self {
            background,
            rest,
            hover,
            pressed,
            invalid,
            foreground: c.neutral_foreground_1,
            icon: accessible,
            radius,
            underline,
        }
    }

    /// The strokes, as overlays the size of the frame, in the hover look
    /// while `hovered` and following `group`'s press: see `input.rs` for why
    /// they are not borders. The
    /// bottom is drawn over the sides' stroke all round, as the Dropdown's
    /// is.
    ///
    /// Invalid strokes hold under the pointer and give way to the
    /// appearance's own while the select has focus. A press focuses it, so
    /// a pressed select is never drawn invalid.
    fn strokes(
        &self,
        focused: bool,
        hovered: bool,
        group: &SharedString,
        theme: &FluentTheme,
    ) -> [AnyElement; 2] {
        let thin = theme.stroke.thin;
        let invalid = self.invalid.filter(|_| !focused);
        let (rest, hover) = match invalid {
            Some(invalid) => (invalid, invalid),
            None => (self.rest, self.hover),
        };
        // The look the pointer gives the strokes now; a press restyles them
        // as they paint.
        let rest = if hovered { hover } else { rest };
        let pressed = self.pressed;
        let overlay = |id: &'static str| div().id(id).absolute().inset_0().rounded(self.radius);
        let sides = overlay("strokes")
            .border(thin)
            .border_color(rest.sides)
            .group_pressed(group.clone(), |s| s.border_color(pressed.sides));
        if self.underline {
            // CSS joins the bottom stroke to the transparent side strokes
            // along each corner's diagonal, so the corner pixel at either
            // end is half covered: the line stops a stroke short of each
            // side and ends in a pixel at half strength. An underline
            // select's bottom stroke is one colour in every pointer state.
            let color = rest.bottom;
            let end = |at_left: bool| {
                div()
                    .absolute()
                    .bottom_0()
                    .when(at_left, |end| end.left_0())
                    .when(!at_left, |end| end.right_0())
                    .size(thin)
                    .bg(color.opacity(0.5))
            };
            let bottom = div()
                .id("bottom-stroke")
                .absolute()
                .inset_0()
                .child(
                    div()
                        .absolute()
                        .bottom_0()
                        .left(thin)
                        .right(thin)
                        .h(thin)
                        .bg(color),
                )
                .child(end(true))
                .child(end(false));
            return [sides.into_any_element(), bottom.into_any_element()];
        }
        // In a state where the bottom is the sides' colour, the sides'
        // stroke all round is the whole frame, as one CSS border is, and
        // the bottom stroke is not drawn: a second stroke over the first
        // would add its edge's coverage to the corners' and draw them
        // brighter and squarer than CSS does.
        let bottom_of = |strokes: Strokes| {
            if strokes.bottom == strokes.sides {
                transparent_black()
            } else {
                strokes.bottom
            }
        };
        let (shown_bottom, pressed_bottom) = (bottom_of(rest), bottom_of(pressed));
        let bottom = overlay("bottom-stroke")
            .border_b(thin)
            .border_color(shown_bottom)
            .group_pressed(group.clone(), |s| s.border_color(pressed_bottom));
        [sides.into_any_element(), bottom.into_any_element()]
    }
}

/// The focus underline: Fluent UI React draws it as the root's `::after`, a
/// box as tall as the medium radius with that radius at its bottom corners,
/// whose lower half is a brand gradient stop. Here a box with those bottom
/// corners is drawn and all but its lower half-radius is clipped away by a
/// box of that height (a clip is a rectangle, which is all this needs). The
/// drawn box is twice the radius tall: GPUI holds a corner to half the
/// shorter side, where CSS lets a 4px-tall box have 4px corners. It shows
/// however focus came, as CSS `:focus-within` does, and keeps its colour
/// while pressed, in every appearance: the underline appearance's square
/// stroke shows past its rounded ends, as in Fluent.
fn focus_underline(theme: &FluentTheme, color: Hsla) -> impl IntoElement {
    let radius = theme.radius.medium;
    div()
        .absolute()
        .left_0()
        .right_0()
        .bottom_0()
        .h(radius / 2.)
        .overflow_hidden()
        .child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .bottom_0()
                .h(radius * 2.)
                .rounded_b(radius)
                .bg(color),
        )
}

/// The lengths of a select of one size, from Fluent UI React's
/// `useSelectStyles`. The heights are Input's: 24, 32 and 40 are Fluent's
/// control heights, which are no token.
struct Metrics {
    height: Pixels,
    /// From the stroke to the text.
    start: Pixels,
    /// From the text's end to the stroke: the room the chevron needs.
    end: Pixels,
    /// From the root's right edge to the chevron.
    icon_end: Pixels,
    icon: Pixels,
}

impl Metrics {
    fn new(size: FluentSize, theme: &FluentTheme) -> Self {
        let s = &theme.spacing.horizontal;
        // The `<select>` cannot hold the chevron, so its padding is the
        // field's padding, the chevron and the room around it, added up.
        let metrics = |height: f32, outer: Pixels, inner: Pixels, icon: f32| {
            let icon = px(icon);
            Self {
                height: px(height),
                start: outer + inner,
                end: outer + icon + inner * 2.,
                icon_end: outer,
                icon,
            }
        };
        match size {
            FluentSize::Small => metrics(24., s.s_nudge, s.xxs, 16.),
            FluentSize::Medium => metrics(32., s.m_nudge, s.xxs, 20.),
            FluentSize::Large => metrics(40., s.m, s.s_nudge, 24.),
        }
    }
}

// -- The select ----------------------------------------------------------------

fn navigation(state: &mut DropdownState) -> &mut Navigation {
    &mut state.navigation
}

/// A Fluent 2 select: a closed control showing the chosen option, which
/// opens a list to choose another from.
///
/// Fluent's Select is the browser's own select in a Fluent frame. This one
/// has Fluent's frame, in its four appearances and three sizes, and opens
/// the [`Dropdown`](crate::Dropdown)'s list. A Dropdown is the fuller
/// control: a placeholder, several options chosen at once, a clear button,
/// a text of its own on the button. Choose a Select for one value that is
/// always set, as a form's select is.
///
/// The value is controlled: it comes in through
/// [`selected_value`](Self::selected_value) and the select reports the one it
/// would like next through [`on_change`](Self::on_change). Whether it is open
/// is kept in the [`DropdownState`] the caller retains, so a Select and a
/// Dropdown can stand in for each other:
///
/// ```ignore
/// let state = cx.new(|cx| DropdownState::new(window, cx));
/// Select::new("colour", &state)
///     .options([
///         ListboxOption::new("red", "Red"),
///         ListboxOption::new("green", "Green"),
///     ])
///     .selected_value(self.colour.clone())
///     .on_change(cx.listener(|this, value: &SharedString, _, cx| {
///         this.colour = value.clone();
///         cx.notify();
///     }))
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct Select {
    id: ElementId,
    pub(crate) state: Entity<DropdownState>,
    items: Vec<Item>,
    selected: Option<SharedString>,
    appearance: InputAppearance,
    size: Option<FluentSize>,
    invalid: bool,
    disabled: bool,
    pub(crate) accessibility_label: Option<SharedString>,
    on_change: Option<PickHandler>,
    style: StyleRefinement,
}

impl Select {
    /// A select with no options, over the state the caller retains.
    pub fn new(id: impl Into<ElementId>, state: &Entity<DropdownState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            items: Vec::new(),
            selected: None,
            appearance: InputAppearance::default(),
            size: None,
            invalid: false,
            disabled: false,
            accessibility_label: None,
            on_change: None,
            style: StyleRefinement::default(),
        }
    }

    /// Adds an option to the list.
    pub fn option(mut self, option: ListboxOption) -> Self {
        self.items.push(Item::Option(option));
        self
    }

    /// Adds several options to the list.
    pub fn options(mut self, options: impl IntoIterator<Item = ListboxOption>) -> Self {
        self.items.extend(options.into_iter().map(Item::Option));
        self
    }

    /// Adds a labelled group of options to the list.
    pub fn group(mut self, group: ListboxGroup) -> Self {
        self.items.push(Item::Group(group));
        self
    }

    /// The value of the chosen option. Without one, or with a value no
    /// option has, the select shows its first option that is not disabled,
    /// as a form's select does.
    pub fn selected_value(mut self, value: impl Into<SharedString>) -> Self {
        self.selected = Some(value.into());
        self
    }

    /// The value of the option the select shows: the one
    /// [`selected_value`](Self::selected_value) chose, or else its first
    /// option that is not disabled.
    pub fn value(&self) -> Option<&SharedString> {
        let options = flat(&self.items);
        options
            .iter()
            .find(|option| Some(option.value()) == self.selected.as_ref())
            .or_else(|| options.iter().find(|option| !option.is_disabled()))
            .map(|option| option.value())
    }

    /// The frame's surface treatment; the appearances are the text input's.
    pub fn with_appearance(mut self, appearance: InputAppearance) -> Self {
        self.appearance = appearance;
        self
    }

    /// The frame's surface treatment.
    pub fn appearance(&self) -> InputAppearance {
        self.appearance
    }

    /// Marks the value as failing validation: see
    /// [`Input::invalid`](crate::Input::invalid). A disabled select is not
    /// drawn invalid.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// Whether the value is marked as failing validation.
    pub fn is_invalid(&self) -> bool {
        self.invalid
    }

    /// Shows the select without letting it be opened.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether the select is disabled.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// The name assistive technology reads for the select, and for its
    /// list.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Reports the value of an option that was chosen, when it is not the
    /// one the select shows. It does not apply it: give it back through
    /// [`selected_value`](Self::selected_value).
    pub fn on_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl Sizable for Select {
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = Some(size);
        self
    }
}

impl Styled for Select {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Select {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let disabled = self.disabled;
        if disabled && self.state.read(cx).navigation.open {
            self.state.update(cx, |state, _| state.navigation.close());
        }
        let size = crate::size::resolve_control_size(self.size, cx);
        let theme = cx.fluent();
        let mut look = Look::new(self.appearance, self.invalid, disabled, theme);
        let ink = crate::row::ink().filter(|_| look.background.a == 0.);
        if let Some(ink) = ink {
            look.foreground = ink;
            look.icon = ink;
            look.rest.bottom = ink;
            if look.rest.sides.a > 0. {
                look.rest.sides = ink;
            }
            look.hover = look.rest;
            look.pressed = look.rest;
            look.invalid = None;
        }
        let metrics = Metrics::new(size, theme);
        let text = TextRole::for_control(size).token(theme);
        let font_family = theme.font_family.clone();
        let font_features = theme.font_features.clone();
        let thin = theme.stroke.thin;

        let (focus, open, active, keyboard, scroll, trigger) = {
            let state = self.state.read(cx);
            let navigation = &state.navigation;
            (
                state.focus_handle(cx),
                navigation.open && !disabled,
                navigation.active.clone(),
                navigation.keyboard,
                navigation.scroll.clone(),
                navigation.trigger,
            )
        };
        let focused = !disabled && focus.is_focused(window);

        let options: Vec<ListboxOption> = flat(&self.items).into_iter().cloned().collect();
        let value = self.value().cloned();
        let shown = value
            .as_ref()
            .and_then(|value| options.iter().find(|option| option.value() == value))
            .map(|option| option.text().clone());
        let selected: Rc<Vec<SharedString>> = Rc::new(value.iter().cloned().collect());

        let state = self.state.clone();
        let weak_state = state.downgrade();
        let on_change = self.on_change.clone();

        // Chooses an option, closes the list and keeps focus on the select.
        // The caller hears of it only when it is not the value shown.
        let pick: PickHandler = Rc::new({
            let state = weak_state.clone();
            let options = options.clone();
            let focus = focus.clone();
            let value = value.clone();
            move |chosen, window, cx| {
                let Some(option) = options.iter().find(|option| option.value() == chosen) else {
                    return;
                };
                if option.is_disabled() {
                    return;
                }
                if state
                    .update(cx, |state, cx| {
                        state.navigation.active = Some(chosen.clone());
                        state.navigation.close();
                        cx.notify();
                    })
                    .is_err()
                {
                    return;
                }
                if value.as_ref() != Some(chosen)
                    && let Some(on_change) = on_change.as_ref()
                {
                    on_change(chosen, window, cx);
                }
                focus.focus(window, cx);
            }
        });

        let group: SharedString = format!("fluent-select-{}", self.state.entity_id()).into();
        let pointer = Hover::of(self.id.clone(), window);
        let [sides, bottom] = look.strokes(focused, pointer.is_on(), &group, theme);
        let underline = focused.then(|| {
            focus_underline(theme, ink.unwrap_or(theme.colors.compound_brand_stroke))
                .into_any_element()
        });

        // The texts of every option, laid over each other with no height:
        // the select is as wide as its widest option unless it is given a
        // width, as a form's select is.
        let widest = div().h_0().overflow_hidden().children(
            options
                .iter()
                .map(|option| div().whitespace_nowrap().child(option.text().clone())),
        );
        let rtl = LayoutDirection::global(cx).is_rtl();
        let text_box = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .when(rtl, |this| this.text_right())
                    .text_color(look.foreground)
                    .child(shown.clone().unwrap_or_default()),
            )
            .child(widest);

        let icon = svg()
            .path(IconName::ChevronDown.path())
            .id(part::ICON)
            .test_support()
            .absolute()
            .top((metrics.height - metrics.icon) / 2. - thin)
            .inset_e(metrics.icon_end - thin, cx)
            .size(metrics.icon)
            .text_color(look.icon);

        // Inside the strokes: the text after its padding, and the chevron
        // placed from the frame's end edge over the padding after it. A
        // press here opens the list; Base's frame takes no pointer handlers.
        let button = div()
            .id("button")
            .relative()
            .flex_1()
            .min_w_0()
            .flex_row_dir(cx)
            .items_center()
            .ps(metrics.start, cx)
            .pe(metrics.end, cx)
            .when(!disabled, |this| {
                let state = weak_state.clone();
                let focus = focus.clone();
                let selected = selected.clone();
                let options = options.clone();
                this.cursor_pointer()
                    .on_mouse_down(MouseButton::Left, {
                        let focus = focus.clone();
                        move |_, window, cx| focus.focus(window, cx)
                    })
                    .on_click(move |_: &ClickEvent, window, cx| {
                        // The select handled the click: a clickable row it
                        // sits in does not hear it too.
                        cx.stop_propagation();
                        let options: Vec<&ListboxOption> = options.iter().collect();
                        let _ = state.update(cx, |state, cx| {
                            if state.navigation.open {
                                state.navigation.close();
                            } else {
                                state.navigation.open_on(&options, &selected, false);
                            }
                            cx.notify();
                        });
                        focus.focus(window, cx);
                    })
            })
            .when(disabled, |this| this.cursor_not_allowed())
            .child(text_box)
            .child(icon);

        let status = option_status(&state, &options, &selected, disabled, window, cx);

        let (trigger_hitbox, painted_opening) = {
            let nav = &state.read(cx).navigation;
            (nav.trigger_hitbox.clone(), nav.opening)
        };
        *trigger_hitbox.borrow_mut() = None;
        let list = (open && trigger.is_some()).then(|| List {
            metrics: crate::dropdown::OptionMetrics::new(size, cx),
            owner: ElementId::View(state.entity_id()),
            truncate_labels: false,
            items: self.items.clone(),
            selected: selected.to_vec(),
            multiselect: false,
            active: active.clone(),
            keyboard,
            label: self.accessibility_label.clone(),
            scroll: scroll.clone(),
            width: trigger.map_or(px(0.), |bounds| bounds.size.width),
            trigger_hitbox,
            is_open: Rc::new({
                let weak = weak_state.clone();
                move |cx| {
                    weak.upgrade().is_some_and(|state| {
                        state.read(cx).navigation.is_opening_live(painted_opening)
                    })
                }
            }),
            on_pick: pick.clone(),
            on_dismiss: Rc::new({
                let weak = weak_state.clone();
                move |_, cx| {
                    let _ = weak.update(cx, |state, cx| {
                        state.navigation.close();
                        cx.notify();
                    });
                }
            }),
        });
        let list = list
            .zip(trigger)
            .map(|(list, bounds)| list.popup(bounds, window, cx));

        // Under the select's own id, as the Dropdown's Base `Select` is:
        // the node of every select is then told apart by its id, and Base
        // observes it under that id for tests.
        let control = BaseSelect::new(self.id)
            .open(open)
            .disabled(disabled)
            .focus_handle(&focus)
            // Focus stays on the select while the keyboard is in the list.
            .content_focus_handle(&focus)
            .when_some(self.accessibility_label.clone(), |this, label| {
                this.accessibility_label(label)
            })
            .when_some(shown, |this, text| this.accessibility_value(text))
            .on_open_change({
                let state = weak_state.clone();
                let selected = selected.clone();
                let options = options.clone();
                // Base asks to open only for a key or an accessible
                // activation; a pointer opens the list from the click below.
                move |open, _, cx| {
                    let options: Vec<&ListboxOption> = options.iter().collect();
                    let _ = state.update(cx, |state, cx| {
                        if open {
                            state.navigation.open_on(&options, &selected, true);
                        } else {
                            state.navigation.close();
                        }
                        cx.notify();
                    });
                }
            })
            .on_confirm({
                let state = weak_state.clone();
                let pick = pick.clone();
                move |window, cx| {
                    let Some(strong) = state.upgrade() else {
                        return;
                    };
                    let active = strong.read(cx).navigation.active.clone();
                    match active {
                        Some(value) => pick(&value, window, cx),
                        None => strong.update(cx, |state, cx| {
                            state.navigation.close();
                            cx.notify();
                        }),
                    }
                }
            })
            .relative()
            .flex()
            .flex_1()
            .min_w_0()
            .h(metrics.height)
            .p(thin)
            .rounded(look.radius)
            .bg(look.background)
            .text_size(text.size)
            .line_height(text.line_height)
            .font_family(font_family)
            .font_features(font_features)
            .child(button)
            .child(sides)
            .child(bottom)
            .children(underline)
            .child(measure(&self.state, navigation))
            .children(status)
            .children(list);

        let keys_options = Rc::new(options);
        let root = div()
            .id(part::ROOT)
            .test_support()
            .group(group)
            .key_context(LIST_CONTEXT)
            .flex()
            .child(control)
            .when(!disabled, |this| {
                let step = |delta: isize| {
                    let state = weak_state.clone();
                    let options = keys_options.clone();
                    move |cx: &mut App| {
                        let Some(strong) = state.upgrade() else {
                            return;
                        };
                        let options: Vec<&ListboxOption> = options.iter().collect();
                        if strong.read(cx).navigation.open {
                            strong.update(cx, |state, cx| {
                                state.navigation.step(&options, delta);
                                cx.notify();
                            });
                            cx.stop_propagation();
                        }
                    }
                };
                let up = step(-1);
                let down = step(1);
                let edge = |last: bool| {
                    let state = weak_state.clone();
                    let options = keys_options.clone();
                    move |cx: &mut App| {
                        let options: Vec<&ListboxOption> = options.iter().collect();
                        let _ = state.update(cx, |state, cx| {
                            if state.navigation.open {
                                let index = if last {
                                    options.len().saturating_sub(1)
                                } else {
                                    0
                                };
                                state.navigation.go_to(&options, index);
                                cx.notify();
                            } else {
                                cx.propagate();
                            }
                        });
                    }
                };
                let first = edge(false);
                let last = edge(true);
                let type_state = weak_state.clone();
                let type_options = keys_options.clone();
                let selected = selected.clone();
                // While the list is open, Up and Down move the active option
                // and go no further; closed, they reach Base, which opens it
                // on the chosen option and propagates, so the bubble handlers
                // below consume them after it opens.
                this.capture_action(move |_: &SelectUp, _, cx| up(cx))
                    .capture_action(move |_: &SelectDown, _, cx| down(cx))
                    .on_action(|_: &SelectUp, _, _| {})
                    .on_action(|_: &SelectDown, _, _| {})
                    .on_action(move |_: &FirstOption, _, cx| first(cx))
                    .on_action(move |_: &LastOption, _, cx| last(cx))
                    .on_key_down(move |event: &KeyDownEvent, _, cx| {
                        let Some(typed) = typed_text(event) else {
                            return;
                        };
                        let options: Vec<&ListboxOption> = type_options.iter().collect();
                        let now = cx.background_executor().now();
                        let _ = type_state.update(cx, |state, cx| {
                            if !state.navigation.open {
                                state.navigation.open_on(&options, &selected, true);
                            }
                            state.navigation.type_ahead(&options, typed, now);
                            cx.notify();
                        });
                        cx.stop_propagation();
                    })
            })
            .refine_style(&self.style);
        pointer.track(root)
    }
}
