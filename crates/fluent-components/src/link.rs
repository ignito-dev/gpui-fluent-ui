//! Link: text that navigates or acts.
//!
//! Behaviour is Base's `Link`: focus, Enter and Space, the pointer, the
//! disabled state and the `Role::Link` node. Base never opens a URL itself,
//! so this component supplies the strategy: an `href` is opened with
//! [`App::open_url`] unless the application injects its own with
//! [`Link::open_with`].
//!
//! The underline is drawn here rather than by the text system. Fluent's
//! keyboard focus is a double underline, which GPUI's text decorations cannot
//! draw, and GPUI places its single underline a row lower than the browser
//! (`underline_y_offset`, gpui 0.3.0 `src/text_system.rs:62`) and starts it at
//! the left edge on every line after the first, however the lines are aligned
//! (`src/text_system/line.rs:592`). The lines the text was set on are read
//! from its layout, and each is given an underline of its own.

use std::rc::Rc;

use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::base::{LayoutDirection, StyledExt as _, TestSupportExt as _};
use gpui_kit::{
    App, Bounds, ClickEvent, ElementId, FocusHandle, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, Refineable as _, RenderOnce, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, StyledText, TextAlign, TextLayout,
    WhiteSpace, Window, canvas, div, point, prelude::FluentBuilder as _, px, size,
};

use crate::focus::is_focus_visible;
use crate::pointer::{GroupPressStyle as _, Hover, HoverStyle as _};

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type OpenHandler = Rc<dyn Fn(&str, &ClickEvent, &mut Window, &mut App)>;

/// Group name linking a link's underline to its root's pointer state.
///
/// One constant is correct for every instance: a group resolves against the
/// nearest ancestor that declares it, which is always the line's own link.
const LINK_GROUP: &str = "fluent-link";

/// How far below the baseline the underline starts. The reference draws a
/// 14px link's 1px underline on the second row under its baseline (row 15 of
/// its glyph box, whose baseline is row 14): one clear row between them.
const UNDERLINE_GAP: f32 = 1.;

/// How far the second line of the focus underline is below the first: the
/// reference draws `text-decoration-style: double` at 1px as rows 15 and 17.
const DOUBLE_UNDERLINE_STEP: f32 = 2.;

/// The longest word a crowded row leaves whole, in ems. A link shrinks no
/// further than its longest word, as in a browser, but a longer run without a
/// space, such as an address, breaks between its characters instead of running
/// off the edge.
const WHOLE_WORD_EMS: f32 = 8.;

/// The element ids of a link's parts, below the link's own id.
///
/// With `test-support` each part is observed under its id, so a UI test can
/// find the box the part was laid out at. A link on several lines has each
/// part once a line: the first line's under the names here, and those after it
/// under the name and the line's index, `(UNDERLINE, 1)` being the second's.
pub mod part {
    /// The underline, or the upper line of the focus underline. It is laid
    /// out in every state, and painted only where Fluent underlines.
    pub const UNDERLINE: &str = "underline";
    /// The lower line of the focus underline.
    pub const SECOND_UNDERLINE: &str = "second-underline";
}

/// A link's colours.
///
/// Fluent may add an appearance, so a `match` on this outside the library
/// needs a wildcard arm.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum LinkAppearance {
    /// Brand-coloured.
    #[default]
    Default,
    /// Neutral, for links among other neutral text.
    Subtle,
}

/// The ground a link is drawn on, where that is not a neutral background.
///
/// Fluent's `backgroundAppearance`. On either ground the link takes that
/// ground's colours whichever [`LinkAppearance`] it has, since the brand and
/// neutral link colours are both made for a neutral background.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum LinkBackgroundAppearance {
    /// An inverted background, such as an inverted toast's: dark in the
    /// light theme and light in the dark one.
    Inverted,
    /// A brand-coloured background.
    Brand,
}

/// A Fluent 2 link.
///
/// The link inherits its font size and line height from the text it sits
/// in, as Fluent's does, and wraps where that text wraps. Under
/// `whitespace_nowrap()`, its own or inherited, it stays on one line.
#[derive(IntoElement)]
#[must_use]
pub struct Link {
    id: ElementId,
    text: SharedString,
    href: Option<SharedString>,
    appearance: LinkAppearance,
    background_appearance: Option<LinkBackgroundAppearance>,
    inline: bool,
    disabled: bool,
    on_click: Option<ClickHandler>,
    open_with: Option<OpenHandler>,
    accessibility_label: Option<SharedString>,
    focus_handle: Option<FocusHandle>,
    tab_index: isize,
    tab_stop: bool,
    style: StyleRefinement,
}

impl Link {
    /// A standalone, brand-coloured link that shows `text`.
    pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            href: None,
            appearance: LinkAppearance::default(),
            background_appearance: None,
            inline: false,
            disabled: false,
            on_click: None,
            open_with: None,
            accessibility_label: None,
            focus_handle: None,
            tab_index: 0,
            tab_stop: true,
            style: StyleRefinement::default(),
        }
    }

    /// The text the link shows.
    pub fn text(&self) -> &SharedString {
        &self.text
    }

    /// Sets where the link goes. It is opened with [`App::open_url`] on
    /// activation unless [`Link::open_with`] says otherwise.
    pub fn href(mut self, href: impl Into<SharedString>) -> Self {
        self.href = Some(href.into());
        self
    }

    /// Where the link goes, if it was given an `href`.
    pub fn href_value(&self) -> Option<&SharedString> {
        self.href.as_ref()
    }

    /// Opens the `href` with `open` instead of [`App::open_url`]: an internal
    /// route, an embedded view.
    pub fn open_with(
        mut self,
        open: impl Fn(&str, &ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.open_with = Some(Rc::new(open));
        self
    }

    /// Runs `handler` on activation, by the pointer, Enter or Space, after
    /// the `href` is opened. A link with a handler and no `href` acts like a
    /// button that looks like a link.
    ///
    /// The link handles the click that activates it, with a handler or an
    /// `href`: a clickable row the link sits in is not activated as well.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// Sets the appearance.
    pub fn with_appearance(mut self, appearance: LinkAppearance) -> Self {
        self.appearance = appearance;
        self
    }

    /// The appearance.
    pub fn appearance(&self) -> LinkAppearance {
        self.appearance
    }

    /// Says the link is drawn on an inverted or a brand-coloured background,
    /// and gives it the colours Fluent has for that ground.
    pub fn with_background_appearance(mut self, background: LinkBackgroundAppearance) -> Self {
        self.background_appearance = Some(background);
        self
    }

    /// The ground the link was told it is drawn on; `None` on a neutral
    /// background.
    pub fn background_appearance(&self) -> Option<LinkBackgroundAppearance> {
        self.background_appearance
    }

    /// Marks the link as part of a sentence, which underlines it at rest so
    /// it is told from the words around it by more than colour.
    pub fn inline(mut self, inline: bool) -> Self {
        self.inline = inline;
        self
    }

    /// Whether the link is part of a sentence.
    pub fn is_inline(&self) -> bool {
        self.inline
    }

    /// Ignores the pointer and the keyboard, leaves the tab order, and greys
    /// the link. A disabled link is never underlined.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether the link is disabled.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// Names the link for assistive technology. Without one, its text is its
    /// name.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Uses a caller-owned focus handle.
    pub fn track_focus(mut self, handle: &FocusHandle) -> Self {
        self.focus_handle = Some(handle.clone());
        self
    }

    /// Sets the focus traversal index. Use this within a GPUI tab group.
    pub fn tab_index(mut self, tab_index: isize) -> Self {
        self.tab_index = tab_index;
        self
    }

    /// Sets whether Tab stops on the link. A link that is not a tab stop can
    /// still be focused by the pointer or through its handle.
    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.tab_stop = tab_stop;
        self
    }
}

impl Styled for Link {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// A link's colours in one appearance.
#[derive(Clone, Copy)]
struct Colors {
    rest: Hsla,
    hover: Hsla,
    pressed: Hsla,
}

impl Colors {
    fn new(
        appearance: LinkAppearance,
        background: Option<LinkBackgroundAppearance>,
        theme: &FluentTheme,
    ) -> Self {
        let c = &theme.colors;
        // Fluent applies the ground's colours after the appearance's, so on
        // an inverted or brand ground both appearances look the same.
        match background {
            Some(LinkBackgroundAppearance::Inverted) => {
                return Self {
                    rest: c.brand_foreground_inverted,
                    hover: c.brand_foreground_inverted,
                    pressed: c.brand_foreground_inverted,
                };
            }
            Some(LinkBackgroundAppearance::Brand) => {
                return Self {
                    rest: c.neutral_foreground_inverted_link,
                    hover: c.neutral_foreground_inverted_link_hover,
                    pressed: c.neutral_foreground_inverted_link_pressed,
                };
            }
            None => {}
        }
        match appearance {
            LinkAppearance::Default => Self {
                rest: c.brand_foreground_link,
                hover: c.brand_foreground_link_hover,
                pressed: c.brand_foreground_link_pressed,
            },
            LinkAppearance::Subtle => Self {
                rest: c.neutral_foreground_2_link,
                hover: c.neutral_foreground_2_link_hover,
                pressed: c.neutral_foreground_2_link_pressed,
            },
        }
    }
}

/// The boxes of the lines `layout`'s text is set on, first to last: each as
/// wide as its words, without the space it was broken at, and as high as the
/// line. The text must have been laid out in this frame.
fn lines(layout: &TextLayout, align: TextAlign) -> Vec<Bounds<Pixels>> {
    let bounds = layout.bounds();
    let line_height = layout.line_height();
    let layouts = layout.line_layouts();
    // Most links fit on one line. Its width is already known, without
    // copying the text or looking up the glyphs at the breaks.
    if align == TextAlign::Left
        && let [line] = layouts.as_slice()
        && line.wrap_boundaries().is_empty()
    {
        return vec![Bounds::new(
            bounds.origin,
            size(line.unwrapped_layout.width.ceil(), line_height),
        )];
    }
    let text = layout.text();
    let mut lines = Vec::new();
    for (text, shaped) in text.split('\n').zip(layouts) {
        let glyphs: Vec<_> = shaped.runs().iter().flat_map(|run| &run.glyphs).collect();
        let x_of = |glyph: usize| {
            glyphs
                .get(glyph)
                .map_or(shaped.unwrapped_layout.width, |glyph| glyph.position.x)
        };
        let is_space = |glyph: usize| {
            text.get(glyphs[glyph].index..)
                .is_some_and(|rest| rest.starts_with(char::is_whitespace))
        };
        let breaks = shaped.wrap_boundaries().iter().map(|boundary| {
            let before = &shaped.runs()[..boundary.run_ix];
            before.iter().map(|run| run.glyphs.len()).sum::<usize>() + boundary.glyph_ix
        });
        let mut start = 0;
        for end in breaks.chain([glyphs.len()]) {
            // The space at a break is not underlined.
            let (mut first, mut last) = (start, end);
            while end < glyphs.len() && last > first && is_space(last - 1) {
                last -= 1;
            }
            while start > 0 && first < last && is_space(first) {
                first += 1;
            }
            // GPUI aligns the line with its spaces. Widths are rounded up as
            // it rounds the text's own.
            let room = bounds.size.width - (x_of(end) - x_of(start));
            let left = match align {
                TextAlign::Left => px(0.),
                TextAlign::Center => room / 2.,
                TextAlign::Right => room,
            };
            lines.push(Bounds::new(
                bounds.origin
                    + point(
                        left + x_of(first) - x_of(start),
                        line_height * lines.len() as f32,
                    ),
                size((x_of(last) - x_of(first)).ceil(), line_height),
            ));
            start = end;
        }
    }
    lines
}

impl RenderOnce for Link {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // Base keeps its link's focus handle to itself: it is keyed state
        // under the link's id, made in Base's own render. A component without
        // an entity renders under its type's name (gpui-pre 0.3.16
        // `src/view.rs:511`), so the same handle is found here by asking under
        // that name, and the focus underline can be told when the link has
        // keyboard focus.
        //
        // A caller-owned handle goes the same way: Base's link has no
        // `track_focus`, so the handle is put where Base will look for its
        // own, before Base renders.
        let tracked = self.focus_handle.clone();
        let focus_handle: FocusHandle = window.with_id(
            ElementId::from(std::any::type_name::<gpui_kit::base::Link>()),
            |window| {
                let state = window.use_keyed_state(self.id.clone(), cx, |_, cx| {
                    tracked.clone().unwrap_or_else(|| cx.focus_handle())
                });
                if let Some(tracked) = tracked
                    && *state.read(cx) != tracked
                {
                    state.update(cx, |handle, _| *handle = tracked);
                }
                state.read(cx).clone()
            },
        );
        let focus_visible = !self.disabled && is_focus_visible(&focus_handle, window);
        let row_key_focus =
            crate::row::register_row_key_focus(self.id.clone(), &focus_handle, window, cx);
        // An enabled link with neither destination nor click handler does
        // nothing on Enter, so it yields Enter to an enclosing dialog's default
        // action.
        #[cfg(feature = "dialog")]
        let yields_enter = !self.disabled && self.href.is_none() && self.on_click.is_none();
        // The text and its line take the pointer's colour from one answer.
        // Under keyboard focus the text stays at rest.
        let hover = Hover::of(self.id.clone(), window);
        let hovered = !self.disabled && !focus_visible && hover.is_on();

        let rtl = LayoutDirection::global(cx).is_rtl();
        let theme = cx.fluent();
        let ink = crate::row::ink();
        let colors = match ink {
            Some(color) => Colors {
                rest: color,
                hover: color,
                pressed: color,
            },
            None => Colors::new(self.appearance, self.background_appearance, theme),
        };
        let thickness = theme.stroke.thin;
        let focus_color = ink.unwrap_or(theme.colors.stroke_focus_2);
        let disabled_color = ink.unwrap_or(theme.colors.neutral_foreground_disabled);

        // The text is set as the surrounding text is, or as the caller says.
        let mut text_style = window.text_style();
        text_style.refine(&self.style.text);
        let rem_size = window.rem_size();
        let font_size = text_style.font_size.to_pixels(rem_size);

        // How far the underline is below the top of its line: under the
        // baseline.
        let underline_top = {
            let line_height = text_style.line_height_in_pixels(rem_size);
            let text_system = window.text_system();
            let font_id = text_system.resolve_font(&text_style.font());
            // The text system's descent is the font's, below the baseline and
            // so negative; the line layout centres the glyphs with its size
            // (gpui-pre 0.3.16 `src/text_system/line.rs:547`). GPUI then sets
            // the baseline on the nearest whole row (`src/window.rs:5618`).
            let ascent = text_system.ascent(font_id, font_size);
            let descent = text_system.descent(font_id, font_size).abs();
            let baseline = ((line_height - ascent - descent) / 2. + ascent).round();
            baseline + Pixels::from(UNDERLINE_GAP)
        };

        // A link given a width, or one the caller wants shortened, may
        // take less than a word. Otherwise GPUI's minimum is the entire
        // unbroken line. Leave room for the longest word instead.
        let sized = self.style.size.width.is_some()
            || self.style.max_size.width.is_some()
            || self.style.min_size.width.is_some();
        let least_width =
            if sized || text_style.text_overflow.is_some() || text_style.line_clamp.is_some() {
                Some(px(0.))
            } else if text_style.white_space == WhiteSpace::Normal {
                // layout_line looks up the borrowed word in GPUI's font and
                // size specific cache before allocating or shaping it.
                let limit = font_size * WHOLE_WORD_EMS;
                let mut width = px(0.);
                for word in self.text.split_whitespace() {
                    let line = window.text_system().layout_line(
                        word,
                        font_size,
                        &[text_style.to_run(word.len())],
                        None,
                    );
                    width = width.max(line.width);
                    if width >= limit {
                        break;
                    }
                }
                Some(width.min(limit))
            } else {
                None
            };

        // The underline is laid out in every state, so the link's parts are
        // the same whatever is painted.
        let (inline, disabled) = (self.inline, self.disabled);
        let underline = move |name: &'static str, line: usize, width: Pixels| {
            let id = match line {
                0 => ElementId::from(name),
                _ => ElementId::from((name, line)),
            };
            let underline = div().id(id).test_support().w(width).h(thickness);
            if disabled {
                // A disabled link is never underlined.
                underline
            } else if focus_visible {
                // Keyboard focus: two lines in the focus colour, the text at
                // rest.
                underline.bg(focus_color)
            } else {
                // A standalone link is underlined under the pointer only; an
                // inline one always. Either way the line is the text's colour.
                underline
                    .when(inline, |this| this.bg(colors.rest))
                    .hover_on(hovered, |style| style.bg(colors.hover))
                    .group_pressed(LINK_GROUP, |style| style.bg(colors.pressed))
            }
        };

        // Where the text broke is known once it is laid out: in the same
        // frame, before anything is painted.
        let text = StyledText::new(self.text.clone());
        let layout = text.layout().clone();
        let underlines = canvas(
            move |_, window, cx| {
                let mut underlines = Vec::new();
                let align = window.text_style().text_align;
                for (ix, line) in lines(&layout, align).into_iter().enumerate() {
                    let second = underline_top + thickness * DOUBLE_UNDERLINE_STEP;
                    let parts = [
                        Some((part::UNDERLINE, underline_top)),
                        focus_visible.then_some((part::SECOND_UNDERLINE, second)),
                    ];
                    for (name, top) in parts.into_iter().flatten() {
                        let mut underline = underline(name, ix, line.size.width).into_any_element();
                        let origin = line.origin + point(px(0.), top);
                        underline.prepaint_as_root(origin, line.size.into(), window, cx);
                        underlines.push(underline);
                    }
                }
                underlines
            },
            |_, mut underlines, window, cx| {
                for underline in &mut underlines {
                    underline.paint(window, cx);
                }
            },
        )
        .absolute()
        .inset_0();

        let open: Option<OpenHandler> = self.href.as_ref().map(|_| {
            self.open_with.clone().unwrap_or_else(|| {
                Rc::new(|href: &str, _: &ClickEvent, _: &mut Window, cx: &mut App| {
                    cx.open_url(href)
                })
            })
        });
        let name = self
            .accessibility_label
            .clone()
            .unwrap_or_else(|| self.text.clone());

        let link = gpui_kit::base::Link::new(self.id)
            .map(|el| crate::row::allow_row_keys(el, row_key_focus))
            .when_some(self.href.clone(), |this, href| this.href(href))
            .when_some(open, |this, open| {
                this.open_with(move |href, event, window, cx| {
                    // The click is the link's: a clickable ancestor does not
                    // also act on it.
                    cx.stop_propagation();
                    open(href, event, window, cx)
                })
            })
            .when_some(self.on_click, |this, handler| {
                this.on_activate(move |event, window, cx| {
                    cx.stop_propagation();
                    handler(event, window, cx)
                })
            });
        #[cfg(feature = "dialog")]
        let link = link.when(yields_enter, |this| {
            this.on_key_down(crate::dialog::yield_default_action_for(
                focus_handle.clone(),
            ))
        });
        let link = link
            .disabled(self.disabled)
            .accessibility_label(name)
            .tab_index(self.tab_index)
            .tab_stop(self.tab_stop)
            .group(LINK_GROUP)
            .relative()
            .map(|this| match least_width {
                Some(width) => this.min_w(width),
                None => this.flex_none(),
            })
            // Lines start where reading does, unless what the link is in
            // aligns its text.
            .when(rtl && text_style.text_align == TextAlign::Left, |this| {
                this.text_right()
            })
            .map(|this| match self.disabled {
                true => this.text_color(disabled_color).cursor_not_allowed(),
                false => this
                    .text_color(colors.rest)
                    .cursor_pointer()
                    // Under keyboard focus the text stays at rest.
                    .when(!focus_visible, |this| {
                        this.active(|style| style.text_color(colors.pressed))
                    }),
            })
            .child(text)
            .child(underlines)
            .refine_style(&self.style)
            // After the caller's style, which GPUI's hover style would win
            // over.
            .hover_on(hovered, |style| style.text_color(colors.hover));
        hover.track(link)
    }
}
