//! TagPicker: a field that holds the chosen options as tags, beside a text
//! field or a button that opens the list to choose more from.
//!
//! Fluent's TagPicker is not text with tokens in it. Its control is a group
//! of [`Tag`]s, each a button that removes it, followed by a text field (or,
//! select-only, a button), and the two wrap inside the frame as the tags need
//! room. That is what is built here: a [`TagGroup`] beside Base's editor.
//!
//! Base's [`Combobox`](BaseCombobox) is the text field's behaviour and Base's
//! [`Select`] the button's: the combobox role and its expanded state, Enter
//! choosing the active option, Escape closing the list. The field's frame is
//! Dropdown's (`crate::dropdown`), as are the list's keyboard walk and where
//! it hangs. The list itself is written here, because a picker's option has
//! media before its text (a glyph or an avatar) and may have a second line,
//! where a Dropdown's has a check mark; so are the tags, filtering by what is
//! typed, and Backspace reaching the last tag.
//!
//! A picker may also hold a [secondary action](TagPicker::secondary_action),
//! a control of the caller's beside the chevron, as Fluent's
//! `TagPickerControl` does in its `secondaryAction` slot.

use std::fmt;
use std::rc::Rc;

use fluent_assets::IconName;
use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::base::actions::{SelectDown, SelectUp};
use gpui_kit::base::input::{
    InputAccessibility, InputEditorStyle, InputEvent, InputState, MoveDown, MoveUp,
};
use gpui_kit::base::{
    A11yDisabledExt as _, Combobox as BaseCombobox, LayoutDirection, LogicalStyledExt as _, Select,
    StyledExt as _, TestSupportExt as _,
};
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, ClickEvent, Context, ElementId, Entity, FocusHandle,
    Focusable, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, ParentElement as _,
    Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _, StyleRefinement,
    Styled, Subscription, Window, canvas, div, prelude::FluentBuilder as _, px, svg,
};

use crate::dropdown::{
    ChangeHandler, DismissHandler, FIELD_MIN_WIDTH, FieldLook, FirstOption, LIST_CONTEXT,
    LastOption, ListScroll, ListboxOption, Navigation, OptionDescriptor, OptionMetrics,
    PickHandler, in_foreground, measure, option_status_id, typed_text,
};
use crate::input::InputAppearance;
use crate::live_status::{PoliteStatusSpec, polite_status_anchor};
use crate::menu::HitboxSlot;
use crate::pointer::{GroupPressStyle as _, Hover, HoverStyle as _};
use crate::tag::{Tag, TagAppearance, TagGroup, TagSize};
use crate::{Avatar, FluentSize, Icon, Sizable, Text, TextRole, TextTone};
use crate::{BuiltinText as Msg, TextOverrides};

/// The element ids of a tag picker's parts.
///
/// With `test-support` each part is observed under its id. The names are
/// the reference's (`reference/cases/tagpicker.md`). An option of the open
/// list is observed under its value, and a tag under [`tag`](part::tag) of
/// its value.
pub mod part {
    use gpui_kit::{ElementId, SharedString};

    pub use crate::dropdown::part::{GROUP_DIVIDER, GROUP_LABEL, LISTBOX, TRIGGER};

    /// The text field, from the tags to the frame's padding.
    pub const INPUT: &str = "input";
    /// The select-only picker's button, in the text field's place.
    pub const BUTTON: &str = "button";
    /// The group of tags.
    pub const GROUP: &str = "group";
    /// The chevron.
    pub const EXPAND_ICON: &str = "expandIcon";
    /// The media before an option's text: its glyph or its avatar.
    pub const MEDIA: &str = "media";
    /// An option's second line, under its text.
    pub const SECONDARY_TEXT: &str = "secondaryContent";
    /// The slot the secondary action is in, beside the chevron.
    pub const SECONDARY_ACTION: &str = "secondaryAction";
    /// A labelled group of options in the open list.
    pub const OPTION_GROUP: &str = "optionGroup";

    /// The id of the tag of the option with this value.
    pub fn tag(value: &str) -> ElementId {
        ElementId::Name(SharedString::from(format!("tag-{value}")))
    }
}

/// Fluent's tag picker sizes and the compact desktop tier.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TagPickerSize {
    /// A 24px field including its strokes, with extra small tags.
    Small,
    /// A 32px field with extra small tags: the default. With the outline's
    /// two strokes the control is 34px tall; underlined, with no top stroke,
    /// 33px.
    #[default]
    Medium,
    /// A 40px field with small tags: 42px tall with the outline's strokes.
    Large,
    /// A 44px field with medium tags: 46px tall with the outline's strokes.
    ExtraLarge,
}

/// Each control tier maps to the picker size of the same name.
/// [`TagPickerSize::ExtraLarge`] is set by name only.
impl From<FluentSize> for TagPickerSize {
    fn from(size: FluentSize) -> Self {
        match size {
            FluentSize::Small => Self::Small,
            FluentSize::Medium => Self::Medium,
            FluentSize::Large => Self::Large,
        }
    }
}

/// The height of the frame's content at each size, which is also the height
/// of the text field: Fluent UI React's `minHeight` and its input's heights
/// are these lengths, which are no token.
const HEIGHT_MEDIUM: Pixels = px(32.);
const HEIGHT_LARGE: Pixels = px(40.);
const HEIGHT_EXTRA_LARGE: Pixels = px(44.);

/// The chevron's edge at each size: Fluent UI React's `fontSize` for the
/// expand icon, which is no token.
const CHEVRON_MEDIUM: Pixels = px(16.);
const CHEVRON_LARGE: Pixels = px(20.);
const CHEVRON_EXTRA_LARGE: Pixels = px(24.);

/// The narrowest the text field is before it takes a line of its own:
/// Fluent UI React's `minWidth: '24px'`, which is no token.
const INPUT_MIN_WIDTH: Pixels = px(24.);

/// The padding above and below the text of an extra large select-only
/// button: Fluent UI React's `padding: '7px ...'`, which is no token. The
/// smaller buttons are as tall as the least height, whatever their padding.
const BUTTON_BLOCK_EXTRA_LARGE: Pixels = px(7.);

/// How far below the top of its line an option's glyph sits. The glyph is
/// an inline box as tall as the text's size, standing on the baseline of a
/// taller line, which puts it this far down; no token is that distance.
const MEDIA_DROP: Pixels = px(1.);

// -- Options -----------------------------------------------------------------

/// Makes an option's avatar. The picker draws it twice, in the option's row
/// and on its tag, and an [`Avatar`] is an element, drawn once.
#[derive(Clone)]
struct OptionMedia(Rc<dyn Fn() -> Avatar>);

impl OptionMedia {
    fn avatar(&self) -> Avatar {
        (self.0)()
    }
}

impl fmt::Debug for OptionMedia {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("OptionMedia")
    }
}

/// Two options' media are the same when they are made by the same function.
impl PartialEq for OptionMedia {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for OptionMedia {}

#[derive(Clone, Debug)]
struct OptionIcon(Box<Icon>);

/// Two options' icons are the same when they resolve to the same asset path.
impl PartialEq for OptionIcon {
    fn eq(&self, other: &Self) -> bool {
        self.0.path() == other.0.path()
    }
}

impl Eq for OptionIcon {}

/// One option of a tag picker.
///
/// The value identifies the option to the caller, and is the element id of
/// the option in the open list; the text is what the option and its tag
/// show, and what is read out. An option may lead with
/// [`media`](Self::media), the avatar of the person it stands for, and have
/// a [`secondary_text`](Self::secondary_text) under its text, as Fluent's
/// `TagPickerOption` has `media` and `secondaryContent`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[must_use]
pub struct TagPickerOption {
    value: SharedString,
    text: SharedString,
    icon: Option<OptionIcon>,
    media: Option<OptionMedia>,
    secondary_text: Option<SharedString>,
    disabled: bool,
}

impl TagPickerOption {
    /// An option: `value` is its key, which the selection and the change
    /// callback name it by; `text` is its label, in the list and on its tag.
    pub fn new(value: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            text: text.into(),
            icon: None,
            media: None,
            secondary_text: None,
            disabled: false,
        }
    }

    /// A glyph before the option's text in the list: Fluent's `media`. An
    /// option with [`media`](Self::media) shows that instead.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(OptionIcon(Box::new(icon.into())));
        self
    }

    /// An avatar before the option's text, and on its tag once it is
    /// chosen: Fluent's `media`, which every one of its examples gives an
    /// avatar.
    ///
    /// `avatar` makes it, since it is drawn twice: in the list as it is
    /// made, at its own size and shape (Fluent's examples give a square
    /// 32px one), and on the tag at the tag's size and shape, as
    /// [`Tag::media`] says. It takes the place of an [`icon`](Self::icon).
    pub fn media(mut self, avatar: impl Fn() -> Avatar + 'static) -> Self {
        self.media = Some(OptionMedia(Rc::new(avatar)));
        self
    }

    /// Whether the option has an avatar.
    pub fn has_media(&self) -> bool {
        self.media.is_some()
    }

    /// A second line under the option's text in the list, in a smaller
    /// type (caption 1): Fluent's `secondaryContent`. The option is read by
    /// its text and this line. The tag shows the text alone.
    ///
    /// Beside [`media`](Self::media), the avatar is centred across both
    /// lines. Without media the line stands under the text; Fluent's
    /// option, laid out as a grid of an avatar's column and a text's, would
    /// put it under the text and to its right, which none of its examples
    /// does.
    pub fn secondary_text(mut self, text: impl Into<SharedString>) -> Self {
        self.secondary_text = Some(text.into());
        self
    }

    /// The option's second line, if it has one.
    pub fn secondary(&self) -> Option<&SharedString> {
        self.secondary_text.as_ref()
    }

    /// Shows the option without letting it be chosen.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// The option's key.
    pub fn value(&self) -> &SharedString {
        &self.value
    }

    /// The option's label.
    pub fn text(&self) -> &SharedString {
        &self.text
    }

    /// Whether the option is shown but cannot be chosen.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// The option as the list's keyboard walk knows one.
    fn walked(&self) -> ListboxOption {
        ListboxOption::new(self.value.clone(), self.text.clone()).disabled(self.disabled)
    }

    /// The option's spoken name: its text and second line when present.
    fn spoken_name(&self) -> SharedString {
        match self.secondary_text.as_ref() {
            Some(secondary) => format!("{}, {secondary}", self.text).into(),
            None => self.text.clone(),
        }
    }
}

/// Options under a label.
#[derive(Clone, Debug, PartialEq, Eq)]
#[must_use]
pub struct TagPickerOptionGroup {
    label: SharedString,
    options: Vec<TagPickerOption>,
}

impl TagPickerOptionGroup {
    /// An empty group under `label`.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            options: Vec::new(),
        }
    }

    /// Adds an option to the group.
    pub fn option(mut self, option: TagPickerOption) -> Self {
        self.options.push(option);
        self
    }

    /// Adds options to the group.
    pub fn options(mut self, options: impl IntoIterator<Item = TagPickerOption>) -> Self {
        self.options.extend(options);
        self
    }

    /// The group's label.
    pub fn label(&self) -> &SharedString {
        &self.label
    }
}

/// An entry of the list: an option, or a labelled group of them.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Entry {
    Option(TagPickerOption),
    Group(TagPickerOptionGroup),
}

/// Every option of `entries` in the order the keyboard walks them.
fn flat(entries: &[Entry]) -> Vec<&TagPickerOption> {
    entries
        .iter()
        .flat_map(|entry| match entry {
            Entry::Option(option) => std::slice::from_ref(option).iter(),
            Entry::Group(group) => group.options.iter(),
        })
        .collect()
}

/// `entries` with only the options `keep` keeps, and no group left empty.
fn filtered(entries: &[Entry], keep: impl Fn(&TagPickerOption) -> bool) -> Vec<Entry> {
    entries
        .iter()
        .filter_map(|entry| match entry {
            Entry::Option(option) => keep(option).then(|| entry.clone()),
            Entry::Group(group) => {
                let options: Vec<_> = group.options.iter().filter(|o| keep(o)).cloned().collect();
                (!options.is_empty()).then(|| {
                    Entry::Group(TagPickerOptionGroup {
                        label: group.label.clone(),
                        options,
                    })
                })
            }
        })
        .collect()
}

/// Whether an option survives a query: its text contains it, ignoring case.
fn matches_query(text: &str, query: Option<&SharedString>) -> bool {
    query.is_none_or(|query| text.to_lowercase().contains(&query.to_lowercase()))
}

// -- State -------------------------------------------------------------------

/// What a tag picker keeps between frames: its text field, the focus of its
/// tags and of its button, whether its list is open, the option the keyboard
/// is on, and what has been typed.
///
/// The options and the selection are not here. A tag picker's rows are the
/// caller's: the options are given to [`TagPicker`] through its builders
/// each frame, the selection through
/// [`selected_values`](TagPicker::selected_values), and what the user asks
/// for comes back through [`on_change`](TagPicker::on_change). That is the
/// library's rule for a collection: rows the component retains live in its
/// state and report through events, as a `List`'s and a `Tree`'s do; rows
/// the caller owns are given through builders and report through callbacks,
/// as these and a `DataGrid`'s do. So this state emits no events, and has
/// no selection to read.
pub struct TagPickerState {
    input: Entity<InputState>,
    /// The select-only picker's button.
    button: FocusHandle,
    /// One per tag, by its place in the group. A tag that is removed leaves
    /// its handle to the tag after it, which is where focus should go.
    tags: Vec<FocusHandle>,
    pub(crate) navigation: Navigation,
    /// What the user has typed, which the list is filtered by. `None` shows
    /// every option.
    query: Option<SharedString>,
    /// Whether the text field is to be emptied in the next frame: the query
    /// ended, by an option being chosen or the list closing.
    clear: bool,
    /// The options of the last frame, for the field's events to search.
    options: Vec<ListboxOption>,
    /// Whether the picker was select-only in the last frame, which decides
    /// what [`Focusable`] answers.
    select_only: bool,
    /// How wide the secondary action was in the last frame, which the
    /// frame keeps clear of tags: Fluent measures it too, into
    /// `--fui-TagPickerControl-aside-width`.
    action_width: Pixels,
    _subscriptions: Vec<Subscription>,
}

impl TagPickerState {
    /// The state of a closed picker with an empty text field.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx));
        let events = cx.subscribe(&input, |this, input, event: &InputEvent, cx| match event {
            // Typing filters the list and opens it on the first option left.
            InputEvent::Change => {
                if crate::row::is_unmarking_on_escape(input.entity_id(), cx) {
                    return;
                }
                let text = input.read(cx).value();
                let composing = input.read(cx).is_composing();
                this.query = Some(text);
                this.navigation.mark_open();
                this.navigation.keyboard = true;
                this.navigation.scroll.reset();
                this.navigation.active = this
                    .visible_options()
                    .first()
                    .map(|option| option.value().clone());
                if composing {
                    this.navigation.mute_announcement();
                } else {
                    this.navigation.bump_announcement();
                }
                cx.notify();
            }
            // Leaving the field closes the list and drops what was typed.
            InputEvent::Blur => {
                this.close();
                cx.notify();
            }
            InputEvent::PressEnter { .. } | InputEvent::Focus => {}
        });
        let button = cx.focus_handle();
        let blur = cx.on_blur(&button, window, |this, window, cx| {
            if this.navigation.open {
                this.close();
                cx.notify();
                // A blur delivered by the focus phase of a draw cannot
                // schedule one; this refresh runs after that draw and paints
                // the closed list. It is one-shot.
                window.defer(cx, |window, _| window.refresh());
            }
        });
        Self {
            input,
            button,
            tags: Vec::new(),
            navigation: Navigation::default(),
            query: None,
            clear: false,
            options: Vec::new(),
            select_only: false,
            action_width: px(0.),
            _subscriptions: vec![events, blur],
        }
    }

    /// The text field.
    pub fn input(&self) -> &Entity<InputState> {
        &self.input
    }

    /// Whether the list is open.
    pub fn is_open(&self) -> bool {
        self.navigation.open
    }

    /// Opens or closes the list. Opened this way no option is active until
    /// the keyboard moves to one; closing it drops what was typed.
    pub fn set_open(&mut self, open: bool, cx: &mut Context<Self>) {
        if open {
            self.navigation.mark_open();
        } else {
            self.close();
        }
        cx.notify();
    }

    /// The value of the option the keyboard is on.
    pub fn active(&self) -> Option<&SharedString> {
        self.navigation.active.as_ref()
    }

    /// What has been typed into the text field.
    pub fn query(&self) -> Option<&SharedString> {
        self.query.as_ref()
    }

    fn close(&mut self) {
        self.navigation.close();
        self.end_query();
    }

    /// Ends the query: the list shows every option and the field is emptied.
    fn end_query(&mut self) {
        if self.query.take().is_some() {
            self.clear = true;
        }
    }

    /// The options the query leaves, in the keyboard's order.
    fn visible_options(&self) -> Vec<ListboxOption> {
        self.options
            .iter()
            .filter(|option| matches_query(option.text(), self.query.as_ref()))
            .cloned()
            .collect()
    }

    fn navigation(&mut self) -> &mut Navigation {
        &mut self.navigation
    }
}

impl Focusable for TagPickerState {
    /// The text field's focus, or the button's in a select-only picker.
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.focus_for(self.select_only, cx)
    }
}

impl TagPickerState {
    fn focus_for(&self, select_only: bool, cx: &App) -> FocusHandle {
        if select_only {
            self.button.clone()
        } else {
            self.input.read(cx).presentation().focus_handle().clone()
        }
    }
}

// -- Lengths -----------------------------------------------------------------

/// The lengths of a picker of one size.
struct Metrics {
    /// The least height of the frame's content, and the height of the text
    /// field and of the strip the chevron is centred in.
    height: Pixels,
    /// From the frame's stroke to the tags or the text.
    start: Pixels,
    /// From the content to the frame's stroke: room for the chevron.
    end: Pixels,
    /// From the chevron to the frame's stroke.
    chevron_end: Pixels,
    chevron: Pixels,
    /// Before the chevron: from the content, or from a secondary action.
    chevron_gap: Pixels,
    /// Between the group of tags and the text field.
    gap: Pixels,
    tag: TagSize,
    /// Above and below the tags.
    group_block: Pixels,
    /// Between two lines of tags.
    tag_row_gap: Pixels,
    /// The select-only button: its height, its padding either side, and its
    /// text.
    button_height: Pixels,
    button_start: Pixels,
    button_end: Pixels,
    button_text: TextRole,
}

impl Metrics {
    fn new(size: TagPickerSize, theme: &FluentTheme) -> Self {
        let s = &theme.spacing.horizontal;
        let v = &theme.spacing.vertical;
        let (height, chevron) = match size {
            TagPickerSize::Small => (FluentSize::Small.control_height(), CHEVRON_MEDIUM),
            TagPickerSize::Medium => (HEIGHT_MEDIUM, CHEVRON_MEDIUM),
            TagPickerSize::Large => (HEIGHT_LARGE, CHEVRON_LARGE),
            TagPickerSize::ExtraLarge => (HEIGHT_EXTRA_LARGE, CHEVRON_EXTRA_LARGE),
        };
        // Fluent states the end padding as the chevron's inset, its size
        // and the space before it.
        let before_chevron = match size {
            TagPickerSize::Small | TagPickerSize::Medium | TagPickerSize::Large => s.xxs,
            TagPickerSize::ExtraLarge => s.s_nudge,
        };
        let base = Self {
            height,
            start: s.m,
            end: s.m + chevron + before_chevron,
            chevron_end: s.m,
            chevron,
            chevron_gap: before_chevron,
            gap: s.xxs,
            tag: TagSize::ExtraSmall,
            group_block: v.s_nudge,
            tag_row_gap: v.xs,
            button_height: HEIGHT_MEDIUM,
            button_start: s.s,
            button_end: s.s_nudge,
            button_text: TextRole::Caption1,
        };
        match size {
            TagPickerSize::Small => Self {
                start: s.s,
                end: s.s_nudge + chevron + before_chevron,
                chevron_end: s.s_nudge,
                // A 20px tag with 2px above and below shares the editor's line.
                group_block: v.xxs,
                tag_row_gap: v.xxs,
                button_height: height,
                button_start: px(0.),
                button_end: s.xxs,
                ..base
            },
            TagPickerSize::Medium => base,
            TagPickerSize::Large => Self {
                tag: TagSize::Small,
                group_block: v.s,
                tag_row_gap: v.s_nudge,
                button_start: s.m,
                button_end: s.m_nudge,
                button_text: TextRole::Body1,
                ..base
            },
            TagPickerSize::ExtraLarge => {
                let text = TextRole::Body2;
                Self {
                    tag: TagSize::Medium,
                    group_block: v.s,
                    tag_row_gap: v.s_nudge,
                    // As tall as its line and Fluent's padding above and
                    // below it, which is more than the least height.
                    button_height: text.token(theme).line_height + BUTTON_BLOCK_EXTRA_LARGE * 2.,
                    button_start: s.m + s.s_nudge,
                    button_end: s.m,
                    button_text: text,
                    ..base
                }
            }
        }
    }
}

// -- The picker --------------------------------------------------------------

/// A Fluent 2 tag picker: the chosen options as tags, and a text field that
/// filters the list the rest are chosen from.
///
/// The selection is controlled: the picker reports the selection it would
/// like through [`on_change`](Self::on_change) and shows the one given to
/// [`selected_values`](Self::selected_values). Its text field, the focus of its tags and
/// whether its list is open are kept in the [`TagPickerState`] the caller
/// retains.
///
/// Every option given is listed, chosen or not, and choosing a chosen one
/// removes it; a caller that wants the chosen options out of the list leaves
/// them out, as Fluent's examples do.
///
/// Unsized, it is as wide as Fluent's minimum, 250px; give it a width for
/// more room. It grows taller as its tags take more lines.
///
/// ```
/// use fluent_components::{
///     Avatar, AvatarShape, Button, ButtonShape, Sizable as _, TagPicker, TagPickerOption,
///     TagPickerState,
/// };
/// use gpui_kit::{Entity, IntoElement};
///
/// fn people(state: &Entity<TagPickerState>) -> impl IntoElement {
///     let person = |value: &'static str, name: &'static str| {
///         TagPickerOption::new(value, name)
///             .media(move || Avatar::new(value).name(name).with_shape(AvatarShape::Square))
///             .secondary_text("Full time")
///     };
///     TagPicker::new("people", state)
///         .options([person("mira", "Mira Castell"), person("tomas", "Tomas Reyes")])
///         .selected_values(["mira"])
///         .secondary_action(
///             Button::new("clear")
///                 .label("Clear all")
///                 .small()
///                 .transparent()
///                 .with_shape(ButtonShape::Rounded),
///         )
///         .accessibility_label("People")
/// }
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct TagPicker {
    id: ElementId,
    state: Entity<TagPickerState>,
    entries: Vec<Entry>,
    selected: Vec<SharedString>,
    placeholder: Option<SharedString>,
    select_only: bool,
    appearance: InputAppearance,
    size: Option<TagPickerSize>,
    invalid: bool,
    disabled: bool,
    read_only: bool,
    accessibility_label: Option<SharedString>,
    tags_label: Option<SharedString>,
    on_change: Option<ChangeHandler>,
    secondary_action: Option<AnyElement>,
    min_width: Pixels,
    style: StyleRefinement,
}

impl TagPicker {
    /// The field is laid out before this picker copies its mode into the state.
    #[cfg(feature = "field")]
    pub(crate) fn field_focus(&self, cx: &App) -> FocusHandle {
        self.state.read(cx).focus_for(self.select_only, cx)
    }

    /// An outlined picker with no options and nothing chosen, whose
    /// text field, focus and open list are kept in `state`.
    pub fn new(id: impl Into<ElementId>, state: &Entity<TagPickerState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            entries: Vec::new(),
            selected: Vec::new(),
            placeholder: None,
            select_only: false,
            appearance: InputAppearance::default(),
            size: None,
            invalid: false,
            disabled: false,
            read_only: false,
            accessibility_label: None,
            tags_label: None,
            on_change: None,
            secondary_action: None,
            min_width: FIELD_MIN_WIDTH,
            style: StyleRefinement::default(),
        }
    }

    /// Adds an option to the list.
    pub fn option(mut self, option: TagPickerOption) -> Self {
        self.entries.push(Entry::Option(option));
        self
    }

    /// Adds options to the list.
    pub fn options(mut self, options: impl IntoIterator<Item = TagPickerOption>) -> Self {
        self.entries.extend(options.into_iter().map(Entry::Option));
        self
    }

    /// Adds a labelled group of options to the list.
    pub fn group(mut self, group: TagPickerOptionGroup) -> Self {
        self.entries.push(Entry::Group(group));
        self
    }

    /// Sets the values of the chosen options, in the order their tags
    /// stand.
    pub fn selected_values(
        mut self,
        values: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        self.selected = values.into_iter().map(Into::into).collect();
        self
    }

    /// The values of the chosen options, in the order their tags stand.
    pub fn selection(&self) -> &[SharedString] {
        &self.selected
    }

    /// What the text field shows while it is empty, or what the select-only
    /// button says.
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    /// Puts a button in the text field's place: the list is opened and
    /// walked, and nothing is typed. Fluent's `TagPickerButton`.
    pub fn select_only(mut self, select_only: bool) -> Self {
        self.select_only = select_only;
        self
    }

    /// Whether a button stands in the text field's place.
    pub fn is_select_only(&self) -> bool {
        self.select_only
    }

    /// Sets how the field's frame is painted.
    pub fn with_appearance(mut self, appearance: InputAppearance) -> Self {
        self.appearance = appearance;
        self
    }

    /// How the field's frame is painted.
    pub fn appearance(&self) -> InputAppearance {
        self.appearance
    }

    /// Sets the size on Fluent's scale for tag pickers.
    /// [`Sizable::with_size`] sets it from a control tier.
    pub fn with_tag_picker_size(mut self, size: TagPickerSize) -> Self {
        self.size = Some(size);
        self
    }

    /// The size set on this component; `None` when it follows
    /// [`control_size`](crate::control_size).
    pub fn tag_picker_size(&self) -> Option<TagPickerSize> {
        self.size
    }

    /// Marks the selection as failing validation: see [`Input::invalid`](crate::Input::invalid).
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// Whether the selection is marked as failing validation.
    pub fn is_invalid(&self) -> bool {
        self.invalid
    }

    /// Keeps the picker from being focused, opened or changed.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether the picker is disabled.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// Keeps the text field from being typed in. The tags can still be
    /// removed, as Fluent's can: `readOnly` is the input's alone.
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    /// Whether the text field is kept from being typed in.
    pub fn is_read_only(&self) -> bool {
        self.read_only
    }

    /// The name assistive technology reads for the field and its list.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// The name assistive technology reads for the group of tags.
    pub fn tags_label(mut self, label: impl Into<SharedString>) -> Self {
        self.tags_label = Some(label.into());
        self
    }

    /// Puts a control of the caller's in the frame, at its end beside the
    /// chevron: Fluent's `secondaryAction`, which its example fills with a
    /// small, transparent, rounded [`Button`](crate::Button) that clears
    /// the selection.
    ///
    /// The frame keeps clear of it: the tags and the text field take what
    /// is left of each line. It is as tall as the frame's content, its own
    /// contents centred in that, and it stays at the frame's end as the
    /// tags take more lines. It is a tab stop after the text field, and a
    /// press on it is its own, not the field's. It is the caller's to
    /// disable with the picker.
    pub fn secondary_action(mut self, action: impl IntoElement) -> Self {
        self.secondary_action = Some(action.into_any_element());
        self
    }

    /// Whether the picker holds a secondary action.
    pub fn has_secondary_action(&self) -> bool {
        self.secondary_action.is_some()
    }

    /// The narrowest the control may be laid out: see
    /// `Combobox::with_min_width`.
    pub fn with_min_width(mut self, width: Pixels) -> Self {
        self.min_width = width;
        self
    }

    /// Reports the selection the picker would like next: with an option
    /// chosen, or with a tag removed. It does not apply it: give it back
    /// through [`selected_values`](Self::selected_values).
    pub fn on_change(
        mut self,
        handler: impl Fn(&[SharedString], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl Styled for TagPicker {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl Sizable for TagPicker {
    fn with_size(self, size: FluentSize) -> Self {
        self.with_tag_picker_size(size.into())
    }
}

/// The appearance Fluent gives the tags of a picker: outlined on the darker
/// fill, where a filled tag would not show, and filled on the others.
fn tag_appearance(appearance: InputAppearance) -> TagAppearance {
    match appearance {
        InputAppearance::FilledDarker => TagAppearance::Outline,
        InputAppearance::Outline | InputAppearance::Underline | InputAppearance::FilledLighter => {
            TagAppearance::Filled
        }
    }
}

/// The selection after `value` is chosen from the list: added at the end, or
/// taken out if it was there.
fn toggled(selected: &[SharedString], value: &SharedString) -> Vec<SharedString> {
    if selected.contains(value) {
        selected.iter().filter(|v| *v != value).cloned().collect()
    } else {
        let mut next = selected.to_vec();
        next.push(value.clone());
        next
    }
}

impl RenderOnce for TagPicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.fluent();
        let size =
            crate::size::resolve_size(self.size, TagPickerSize::default(), TagPickerSize::from, cx);
        let look = FieldLook::new(self.appearance, self.invalid, theme);
        let metrics = Metrics::new(size, theme);
        // The compact row includes the overlay strokes. Its input and any
        // small secondary action have the full 24px to centre themselves in.
        let (text_size, top_inset, bottom_inset) = match size {
            TagPickerSize::Small => (FluentSize::Small, px(0.), px(0.)),
            _ => (FluentSize::Medium, look.side_stroke(), look.stroke_thin),
        };
        let text = text_size.text(theme);
        let option_metrics = OptionMetrics::new(text_size, cx);
        let button_text = metrics.button_text.token(theme);
        let font_family = theme.font_family.clone();
        let font_features = theme.font_features.clone();
        let mut selection_color = theme.colors.brand_background;
        selection_color.a = 0.4;
        let surface = theme.colors.neutral_background_1;
        let tag_gap = match metrics.tag {
            TagSize::ExtraSmall => theme.spacing.horizontal.xs,
            TagSize::Small => theme.spacing.horizontal.s_nudge,
            TagSize::Medium => theme.spacing.horizontal.s,
        };

        let disabled = self.disabled;
        let select_only = self.select_only;
        let options: Vec<TagPickerOption> = flat(&self.entries).into_iter().cloned().collect();
        let walked: Vec<ListboxOption> = options.iter().map(TagPickerOption::walked).collect();
        // The tags, in the selection's order: the options it names.
        let chosen: Vec<TagPickerOption> = self
            .selected
            .iter()
            .filter_map(|value| options.iter().find(|option| option.value() == value))
            .cloned()
            .collect();
        let chosen_text: SharedString = chosen
            .iter()
            .map(|option| option.text.as_ref())
            .collect::<Vec<_>>()
            .join(", ")
            .into();
        let placeholder = self.placeholder.clone().unwrap_or_default();

        // Bring the state up to this frame: its options, a focus handle for
        // every tag, and a field emptied if the query has ended.
        let state = self.state.clone();
        let (input, querying, clear, tag_focus, button_focus) = state.update(cx, |state, cx| {
            state.options = walked.clone();
            state.select_only = select_only;
            while state.tags.len() < chosen.len() {
                state.tags.push(cx.focus_handle());
            }
            (
                state.input.clone(),
                state.query.clone(),
                std::mem::take(&mut state.clear),
                state.tags[..chosen.len()].to_vec(),
                state.button.clone(),
            )
        });
        let read_only = self.read_only;
        input.update(cx, |input, cx| {
            if clear && !input.value().is_empty() {
                input.set_value(SharedString::default(), window, cx);
            }
            if input.presentation().placeholder() != &placeholder {
                input.set_placeholder(placeholder.clone(), window, cx);
            }
            input.set_readonly(read_only, cx);
        });

        if disabled && state.read(cx).navigation.open {
            state.update(cx, |state, _| state.close());
        }
        let (focus, open, active, keyboard, scroll, trigger) = {
            let state = state.read(cx);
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
        // Focus anywhere in the control shows on its frame, as CSS
        // `:focus-within` does: in the field, the button or a tag.
        let field_focused = !disabled && focus.is_focused(window);
        let focused =
            field_focused || (!disabled && tag_focus.iter().any(|tag| tag.is_focused(window)));

        let shown_entries = filtered(&self.entries, |option| {
            matches_query(&option.text, querying.as_ref())
        });
        let shown_walked: Rc<Vec<ListboxOption>> = Rc::new(
            flat(&shown_entries)
                .into_iter()
                .map(TagPickerOption::walked)
                .collect(),
        );
        let selected = Rc::new(self.selected.clone());
        let on_change = self.on_change.clone();

        let weak_state = state.downgrade();

        // Chooses an option: adds it to the selection or takes it out, and
        // ends the query. The list stays open for the next one.
        let pick: PickHandler = Rc::new({
            let state = weak_state.clone();
            let selected = selected.clone();
            let walked = walked.clone();
            let on_change = on_change.clone();
            let focus = focus.clone();
            move |value, window, cx| {
                let Some(option) = walked.iter().find(|option| option.value() == value) else {
                    return;
                };
                if option.is_disabled() {
                    return;
                }
                if state
                    .update(cx, |state, cx| {
                        state.navigation.active = Some(value.clone());
                        state.navigation.mute_announcement();
                        state.end_query();
                        cx.notify();
                    })
                    .is_err()
                {
                    return;
                }
                if let Some(on_change) = on_change.as_ref() {
                    on_change(&toggled(&selected, value), window, cx);
                }
                focus.focus(window, cx);
            }
        });

        // Opens the list, or closes it, from the pointer.
        let toggle = {
            let state = weak_state.clone();
            let selected = selected.clone();
            let options = shown_walked.clone();
            let focus = focus.clone();
            move |window: &mut Window, cx: &mut App| {
                let options: Vec<&ListboxOption> = options.iter().collect();
                let _ = state.update(cx, |state, cx| {
                    if state.navigation.open {
                        state.close();
                    } else {
                        state.navigation.open_on(&options, &selected, false);
                    }
                    cx.notify();
                });
                focus.focus(window, cx);
            }
        };

        let foreground = if disabled {
            look.disabled_foreground
        } else {
            look.foreground
        };
        let icon_color = if disabled {
            look.disabled_foreground
        } else {
            look.icon
        };
        let group: SharedString = format!("fluent-tagpicker-{}", self.state.entity_id()).into();
        let pointer = Hover::of(self.id.clone(), window);
        let (sides, bottom) = look.overlays(disabled, focused, pointer.is_on(), &group);

        // -- The tags --------------------------------------------------------
        let count = chosen.len();
        let tags = (count > 0).then(|| {
            let tags = chosen.iter().enumerate().map(|(index, option)| {
                let remaining: Vec<SharedString> = selected
                    .iter()
                    .filter(|value| *value != option.value())
                    .cloned()
                    .collect();
                let on_change = on_change.clone();
                let field = focus.clone();
                // The last tag's handle is not drawn again once it is gone,
                // so focus goes to the tag before it, or with no tag left to
                // the field. Any other tag leaves its handle to the next.
                let neighbour = (index + 1 == count).then(|| match index.checked_sub(1) {
                    Some(before) => tag_focus[before].clone(),
                    None => field,
                });
                Tag::new(part::tag(option.value()), option.text.clone())
                    .value(option.value.clone())
                    // The option's avatar, which the tag sizes and shapes.
                    .when_some(option.media.as_ref(), |tag, media| {
                        tag.media(media.avatar())
                    })
                    .track_focus(&tag_focus[index])
                    .dismiss_label(
                        TextOverrides::current(cx).get(Msg::RemoveTag(&option.text), || {
                            format!("Remove {}", option.text).into()
                        }),
                    )
                    .on_dismiss(move |_: &(), window, cx| {
                        if let Some(neighbour) = neighbour.as_ref() {
                            neighbour.focus(window, cx);
                        }
                        if let Some(on_change) = on_change.as_ref() {
                            on_change(&remaining, window, cx);
                        }
                    })
            });
            div()
                .id(part::GROUP)
                .test_support()
                .flex_row_dir(cx)
                .min_w_0()
                .py(metrics.group_block)
                // A press on a tag, or between two, is not one on the field.
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    TagGroup::new("tags")
                        .tags(tags)
                        .with_tag_size(metrics.tag)
                        .with_appearance(tag_appearance(self.appearance))
                        .disabled(disabled)
                        .when_some(self.tags_label.clone(), |this, label| {
                            this.accessibility_label(label)
                        })
                        .flex_shrink(1.)
                        .min_w_0()
                        .flex_wrap()
                        .gap_x(tag_gap)
                        .gap_y(metrics.tag_row_gap),
                )
        });

        // -- The text field, or the button -----------------------------------
        let open_on_press = {
            let state = weak_state.clone();
            let selected = selected.clone();
            let options = shown_walked.clone();
            move |cx: &mut App| {
                let options: Vec<&ListboxOption> = options.iter().collect();
                let _ = state.update(cx, |state, cx| {
                    if !state.navigation.open {
                        state.navigation.open_on(&options, &selected, false);
                        cx.notify();
                    }
                });
            }
        };
        let on_open_change = {
            let state = weak_state.clone();
            let selected = selected.clone();
            let options = shown_walked.clone();
            move |open: bool, _: &mut Window, cx: &mut App| {
                let options: Vec<&ListboxOption> = options.iter().collect();
                let _ = state.update(cx, |state, cx| {
                    if open {
                        state.navigation.open_on(&options, &selected, true);
                    } else {
                        state.close();
                    }
                    cx.notify();
                });
            }
        };
        let on_confirm = {
            let state = weak_state.clone();
            let pick = pick.clone();
            move |window: &mut Window, cx: &mut App| {
                let Some(strong) = state.upgrade() else {
                    return;
                };
                let active = strong.read(cx).navigation.active.clone();
                match active {
                    Some(value) => pick(&value, window, cx),
                    None => strong.update(cx, |state, cx| {
                        state.close();
                        cx.notify();
                    }),
                }
            }
        };

        let rtl = LayoutDirection::global(cx).is_rtl();
        let control: AnyElement = if select_only {
            let label = div()
                .id(part::BUTTON)
                .test_support()
                .flex_1()
                .min_w_0()
                .h(metrics.button_height)
                .flex_row_dir(cx)
                .items_center()
                .ps(metrics.button_start, cx)
                .pe(metrics.button_end, cx)
                .text_size(button_text.size)
                .line_height(button_text.line_height)
                // Fluent's button keeps its text colour when it is disabled:
                // the frame and the chevron say so, the prompt does not dim
                // (`tagpicker/button/<size>/disabled`).
                .text_color(look.foreground)
                .when(disabled, |this| this.cursor_not_allowed())
                .when(!disabled, |this| {
                    let toggle = toggle.clone();
                    let focus = focus.clone();
                    this.cursor_pointer()
                        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                            // The press is the button's, not the frame's.
                            cx.stop_propagation();
                            focus.focus(window, cx);
                        })
                        .on_click(move |_: &ClickEvent, window, cx| toggle(window, cx))
                })
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .when(rtl, |this| this.text_right())
                        // A picker with tags says nothing here: the tags
                        // are what is chosen.
                        .when(count == 0, |this| this.child(placeholder.clone())),
                );
            Select::new(self.id)
                .open(open)
                .disabled(disabled)
                .focus_handle(&button_focus)
                // Focus stays on the button while the keyboard is in the list.
                .content_focus_handle(&button_focus)
                .when_some(self.accessibility_label.clone(), |this, label| {
                    this.accessibility_label(label)
                })
                .when(!chosen_text.is_empty(), |this| {
                    this.accessibility_value(chosen_text.clone())
                })
                .on_open_change(on_open_change)
                .on_confirm(on_confirm)
                .flex()
                .flex_grow(1.)
                .flex_shrink_0()
                .flex_basis(px(0.))
                .min_w(INPUT_MIN_WIDTH)
                .child(label)
                .into_any_element()
        } else {
            // The editor's colours, from the frame's state. Base paints the
            // placeholder, the selection and the caret; `set_editor_style`
            // does not notify, so this is safe during render.
            input.update(cx, |input, _| {
                input.set_editor_style(InputEditorStyle {
                    foreground,
                    muted_foreground: if disabled {
                        look.disabled_foreground
                    } else {
                        look.placeholder
                    },
                    background: surface,
                    border: look.rest.sides,
                    selection: selection_color,
                    caret: look.foreground,
                    ..Default::default()
                });
                // The field is the element focus is in, so it is the
                // combobox a screen reader is on: it carries the name and
                // whether the list is expanded.
                let role = if read_only {
                    Role::ComboBox
                } else {
                    Role::EditableComboBox
                };
                input.set_accessibility(
                    InputAccessibility::new(Some(role))
                        .with_label(self.accessibility_label.clone())
                        .with_placeholder(Some(placeholder.clone()).filter(|p| !p.is_empty()))
                        .with_expanded(Some(open)),
                );
            });
            let text_align =
                crate::input::sync_text_align(&self.id, &self.style, &input, window, cx);
            let field = div()
                .id(part::INPUT)
                .test_support()
                .flex_1()
                .min_w_0()
                .h(metrics.height)
                .flex_row_dir(cx)
                .items_start()
                // The line, centred in the field: the paddings are equal at
                // every size.
                .pt((metrics.height - text.line_height) / 2.)
                .map(|field| {
                    if disabled {
                        // Base's editor is a tab stop whether or not it is
                        // disabled: a disabled field is its text alone, as
                        // Input's is.
                        field.cursor_not_allowed().child(
                            div()
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .text_ellipsis()
                                .when_some(text_align, |this, align| {
                                    crate::input::apply_text_align(this.w_full(), align)
                                })
                                .text_color(look.disabled_foreground)
                                .child(placeholder.clone()),
                        )
                    } else {
                        let open_on_press = open_on_press.clone();
                        field
                            .cursor_text()
                            // A press in the field opens the list, as
                            // Fluent's does; the editor still places the
                            // caret.
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                cx.stop_propagation();
                                open_on_press(cx);
                            })
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(gpui_kit::base::input::Input::new(&input)),
                            )
                    }
                });
            if disabled {
                // The field is out of the tree, so this is a disabled Select
                // that says what the field would have said.
                Select::new(self.id)
                    .disabled(true)
                    .when_some(self.accessibility_label.clone(), |this, label| {
                        this.accessibility_label(label)
                    })
                    .when(!chosen_text.is_empty(), |this| {
                        this.accessibility_value(chosen_text.clone())
                    })
                    .flex()
                    .flex_grow(1.)
                    .flex_shrink_0()
                    .flex_basis(px(0.))
                    .min_w(INPUT_MIN_WIDTH)
                    .child(field)
                    .into_any_element()
            } else {
                BaseCombobox::new(self.id)
                    .open(open)
                    .content_focus_handle(&focus)
                    .when_some(self.accessibility_label.clone(), |this, label| {
                        this.accessibility_label(label)
                    })
                    .when(!chosen_text.is_empty(), |this| {
                        this.accessibility_value(chosen_text.clone())
                    })
                    .on_open_change(on_open_change)
                    .on_confirm(on_confirm)
                    .flex()
                    .flex_grow(1.)
                    .flex_shrink_0()
                    .flex_basis(px(0.))
                    .min_w(INPUT_MIN_WIDTH)
                    .child(field)
                    .into_any_element()
            }
        };

        // The secondary action, in a slot as tall as the frame's content.
        // Its width is measured each frame for the next to keep clear.
        let has_action = self.secondary_action.is_some();
        let action_width = if has_action {
            state.read(cx).action_width
        } else {
            px(0.)
        };
        let action = self.secondary_action.map(|action| {
            let state = weak_state.clone();
            div()
                .id(part::SECONDARY_ACTION)
                .test_support()
                .relative()
                .flex()
                .flex_none()
                .items_center()
                // A press on the action is the action's, not the field's.
                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                })
                .child(action)
                .child(
                    canvas(
                        move |bounds, window, cx| {
                            let width = bounds.size.width;
                            let changed = state
                                .update(cx, |state, _| {
                                    std::mem::replace(&mut state.action_width, width) != width
                                })
                                .unwrap_or(false);
                            if changed {
                                window.request_animation_frame();
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
                )
        });

        // The chevron, in a strip as tall as one line of the frame, at the
        // frame's top: it stays there as the tags take more lines. With a
        // secondary action the two stand side by side, as Fluent's aside
        // holds them: the action as tall as the frame's content, the
        // chevron's strip at its top.
        let chevron = div()
            .absolute()
            .top(top_inset)
            .inset_e(look.side_stroke() + metrics.chevron_end, cx)
            .when(has_action, |aside| aside.bottom(bottom_inset))
            .flex_row_dir(cx)
            .children(action)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .h(metrics.height)
                    .when(has_action, |strip| strip.ms(metrics.chevron_gap, cx))
                    .child(
                        svg()
                            .path(IconName::ChevronDown.path())
                            .id(part::EXPAND_ICON)
                            .test_support()
                            .flex_none()
                            .size(metrics.chevron)
                            .text_color(icon_color)
                            .when(!disabled, |icon| {
                                let toggle = toggle.clone();
                                icon.cursor_pointer().on_mouse_down(
                                    MouseButton::Left,
                                    move |_, window, cx| {
                                        // The press is the chevron's, not the frame's.
                                        cx.stop_propagation();
                                        window.prevent_default();
                                        toggle(window, cx);
                                    },
                                )
                            }),
                    ),
            );

        let composing = !disabled && !select_only && input.read(cx).is_composing();
        let eligible = !disabled
            && field_focused
            && trigger.is_some()
            && !composing
            && in_foreground(window, cx);
        let active_descriptor = {
            let shown_options = flat(&shown_entries);
            active.as_ref().and_then(|active_key| {
                shown_options
                    .iter()
                    .enumerate()
                    .find(|(_, option)| option.value() == active_key)
                    .map(|(index, option)| {
                        (
                            option.value().clone(),
                            option.spoken_name(),
                            index + 1,
                            shown_options.len(),
                            self.selected.contains(option.value()),
                            option.is_disabled(),
                        )
                    })
            })
        };
        let status_message = state.update(cx, |state, cx| {
            let descriptor = active_descriptor.as_ref().map(
                |(key, name, position, count, selected, disabled)| OptionDescriptor {
                    key,
                    name: name.as_ref(),
                    position: *position,
                    count: *count,
                    selected: *selected,
                    disabled: *disabled,
                },
            );
            state
                .navigation
                .resolve_announcement(TextOverrides::current(cx), eligible, descriptor)
        });
        let status = polite_status_anchor(
            PoliteStatusSpec {
                key: self.state.entity_id(),
                element_id: option_status_id(self.state.entity_id()),
                owner_layer: crate::layer::current(),
                focus: Some(focus.clone()),
                is_open: Rc::new({
                    let weak = weak_state.clone();
                    move |cx| weak.upgrade().is_some_and(|s| s.read(cx).navigation.open)
                }),
                keep_node: Rc::new({
                    let weak = weak_state.clone();
                    move |_| weak.upgrade().is_some()
                }),
                message: status_message,
            },
            window,
            cx,
        );

        let (trigger_hitbox, painted_opening) = {
            let nav = &state.read(cx).navigation;
            (nav.trigger_hitbox.clone(), nav.opening)
        };
        *trigger_hitbox.borrow_mut() = None;
        let list = (open && trigger.is_some() && !shown_walked.is_empty()).then(|| List {
            owner: ElementId::View(self.state.entity_id()),
            metrics: option_metrics,
            entries: shown_entries,
            selected: self.selected.clone(),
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
                        state.close();
                        cx.notify();
                    });
                }
            }),
        });
        let list = list
            .zip(trigger)
            .map(|(list, bounds)| list.popup(bounds, window, cx));

        let frame = div()
            .id("frame")
            .relative()
            .flex_row_dir(cx)
            .flex_wrap()
            .items_center()
            .flex_1()
            .min_w(self.min_width)
            // The least height is the frame's own, strokes and all, as
            // Fluent's `minHeight` on a border box is.
            .min_h(metrics.height)
            .pt(top_inset)
            .ps(look.side_stroke() + metrics.start, cx)
            .pe(look.side_stroke() + metrics.end + action_width, cx)
            .pb(bottom_inset)
            .gap_x(metrics.gap)
            .rounded(look.radius)
            .bg(if disabled {
                look.disabled_background
            } else {
                look.background
            })
            .text_color(foreground)
            .text_size(text.size)
            .line_height(text.line_height)
            .font_family(font_family)
            .font_features(font_features)
            .when(disabled, |this| this.cursor_not_allowed())
            .when(!disabled, |this| {
                // A press on the frame, between its parts, is a press on
                // the field: it takes focus and opens the list.
                let open_on_press = open_on_press.clone();
                let focus = focus.clone();
                this.cursor_text()
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        window.prevent_default();
                        focus.focus(window, cx);
                        open_on_press(cx);
                    })
            })
            .children(tags)
            .child(control)
            .child(chevron)
            .children(sides)
            .child(bottom)
            .child(measure(&self.state, TagPickerState::navigation))
            .child(status)
            .children(list);

        let root = div()
            .id(part::TRIGGER)
            .test_support()
            .group(group)
            .key_context(LIST_CONTEXT)
            .flex()
            .when(!disabled, |this| {
                let step = |delta: isize, open_closed: bool| {
                    let state = weak_state.clone();
                    let options = shown_walked.clone();
                    let selected = selected.clone();
                    move |cx: &mut App| {
                        let Some(strong) = state.upgrade() else {
                            return;
                        };
                        let options: Vec<&ListboxOption> = options.iter().collect();
                        let open = strong.read(cx).navigation.open;
                        if !open && !open_closed {
                            return;
                        }
                        strong.update(cx, |state, cx| {
                            if open {
                                state.navigation.step(&options, delta);
                            } else {
                                state.navigation.open_on(&options, &selected, true);
                            }
                            cx.notify();
                        });
                        cx.stop_propagation();
                    }
                };
                if select_only {
                    // While the list is open, Up and Down move the active
                    // option and go no further; closed, they reach Select,
                    // which opens it.
                    let up = step(-1, false);
                    let down = step(1, false);
                    let edge = |last: bool| {
                        let state = weak_state.clone();
                        let options = shown_walked.clone();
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
                    let type_options = shown_walked.clone();
                    let selected = selected.clone();
                    let button_focus_up = button_focus.clone();
                    let button_focus_down = button_focus.clone();
                    let button_focus = button_focus.clone();
                    this.capture_action(move |_: &SelectUp, _, cx| up(cx))
                        .capture_action(move |_: &SelectDown, _, cx| down(cx))
                        // Base's Select opens the list on Up/Down and then
                        // propagates; consume it here so an enclosing row
                        // collection does not also move.
                        .on_action(move |_: &SelectUp, window, cx| {
                            if !button_focus_up.is_focused(window) {
                                cx.propagate();
                            }
                        })
                        .on_action(move |_: &SelectDown, window, cx| {
                            if !button_focus_down.is_focused(window) {
                                cx.propagate();
                            }
                        })
                        .on_action(move |_: &FirstOption, _, cx| first(cx))
                        .on_action(move |_: &LastOption, _, cx| last(cx))
                        .on_key_down(move |event: &KeyDownEvent, window, cx| {
                            // Typeahead is the button's: a key in a tag is
                            // that tag's.
                            if !button_focus.is_focused(window) {
                                return;
                            }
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
                } else {
                    let this =
                        crate::row::guard_composing(this, &input, &[LIST_CONTEXT], window, cx);
                    let this = crate::row::guard_composing_confirm(this, &input);
                    // The editor keeps Up and Down for its caret and goes no
                    // further, so they are taken before it: they open the
                    // list, then move the active option.
                    let up = step(-1, true);
                    let down = step(1, true);
                    let field = focus.clone();
                    let last_tag = tag_focus.last().cloned();
                    let input = input.clone();
                    this.capture_action(move |_: &MoveUp, _, cx| up(cx))
                        .capture_action(move |_: &MoveDown, _, cx| down(cx))
                        // Backspace in an empty field goes to the last tag,
                        // where a second one removes it: Fluent's two steps.
                        .capture_key_down(move |event: &KeyDownEvent, window, cx| {
                            if event.keystroke.key != "backspace" || !field.is_focused(window) {
                                return;
                            }
                            let Some(last_tag) = last_tag.as_ref() else {
                                return;
                            };
                            let state = input.read(cx);
                            if !state.is_composing() && state.value().is_empty() {
                                last_tag.focus(window, cx);
                                cx.stop_propagation();
                            }
                        })
                }
            })
            .child(frame)
            .refine_style(&self.style);
        pointer.track(root)
    }
}

// -- The open list -----------------------------------------------------------

/// What the list needs to draw itself.
struct List {
    /// What the options' pointer states are kept under: unique to the
    /// picker.
    owner: ElementId,
    metrics: OptionMetrics,
    entries: Vec<Entry>,
    selected: Vec<SharedString>,
    active: Option<SharedString>,
    keyboard: bool,
    label: Option<SharedString>,
    scroll: ListScroll,
    width: Pixels,
    /// Trigger hitbox for outside-press exemption.
    trigger_hitbox: HitboxSlot,
    /// Whether this picker is still open.
    is_open: Rc<dyn Fn(&App) -> bool>,
    /// Chooses an option, by value.
    on_pick: PickHandler,
    /// Closes the list, for a press outside it and its trigger.
    on_dismiss: DismissHandler,
}

/// The group name each option registers, so its glyph follows its own
/// press. The nearest ancestor of a name wins, so one name serves every
/// option. The pointer's place is the option's one [`Hover`] answer.
const OPTION_HOVER: &str = "fluent-tagpicker-option";

impl List {
    /// The open list, hung below `trigger` and as wide as it, in the
    /// window's popup layer.
    fn popup(self, trigger: Bounds<Pixels>, window: &mut Window, cx: &App) -> AnyElement {
        let list = self.render(window, cx);
        crate::dropdown::hang_below(trigger, list, window, cx)
    }

    fn render(self, window: &mut Window, cx: &App) -> impl IntoElement + use<> {
        let theme = cx.fluent();
        let c = &theme.colors;
        let options = flat(&self.entries);
        let count = options.len();
        let active = self.active.as_ref();
        let active = active.and_then(|active| options.iter().position(|o| o.value == *active));
        self.scroll
            .follow_pitch(self.metrics.pitch(theme), active, count);
        let mut position = 0;
        let mut groups = 0;
        let mut entries = Vec::with_capacity(self.entries.len());
        let last = self.entries.len().saturating_sub(1);
        for (at, entry) in self.entries.iter().enumerate() {
            match entry {
                Entry::Option(option) => {
                    position += 1;
                    entries.push(self.option(option, position, count, theme, window, cx));
                }
                Entry::Group(group) => {
                    let label = div()
                        .id(part::GROUP_LABEL)
                        .test_support()
                        .px(theme.spacing.horizontal.s_nudge)
                        .py(self.metrics.group_padding_y)
                        .child(
                            Text::new(group.label.clone())
                                .presentational(true)
                                .with_role(TextRole::Caption1Strong)
                                .with_color(c.neutral_foreground_3),
                        )
                        .into_any_element();
                    let first = group.options.first().map(|option| &option.value);
                    let label = if first.is_some() && first == self.active.as_ref() {
                        self.scroll.active_label(label)
                    } else {
                        label
                    };
                    let options: Vec<AnyElement> = group
                        .options
                        .iter()
                        .map(|option| {
                            position += 1;
                            self.option(option, position, count, theme, window, cx)
                        })
                        .collect();
                    // The first group is found by the part's name alone.
                    let id = if groups == 0 {
                        ElementId::Name(part::OPTION_GROUP.into())
                    } else {
                        ElementId::Name(format!("{}-{groups}", part::OPTION_GROUP).into())
                    };
                    entries.push(
                        div()
                            .id(id)
                            .test_support()
                            .role(Role::Group)
                            .aria_label(group.label.clone())
                            .flex()
                            .flex_col()
                            .gap(self.metrics.gap)
                            .child(label)
                            .children(options)
                            // The line Fluent draws after a group that is
                            // not the list's last entry.
                            .when(at != last, |this| {
                                crate::dropdown::end_with_divider(this, self.metrics.gap, theme)
                            })
                            .into_any_element(),
                    );
                    groups += 1;
                }
            }
        }

        let radius = theme.radius.medium;
        // As tall as the window allows; Fluent sizes its list to the room
        // there is, and so does the positioner's clamp.
        let room = window.viewport_size().height - theme.spacing.vertical.s * 2.;
        div()
            .id(part::LISTBOX)
            .test_support()
            .relative()
            .w(self.width)
            .rounded(radius)
            .bg(c.neutral_background_1)
            .shadow(theme.shadows.shadow_16.clone())
            .font_family(theme.font_family.clone())
            .font_features(theme.font_features.clone())
            // A press anywhere outside the list closes it (a primary press on
            // the trigger toggles or focuses it; a middle or secondary press on
            // the trigger closes it and passes through). Primary and middle
            // outside presses are consumed once unless they land in another
            // open popup; a secondary press always passes through so a context
            // menu can open in one press.
            .child(crate::menu::light_dismiss_popup(
                px(0.),
                self.trigger_hitbox,
                {
                    let is_open = self.is_open.clone();
                    move |cx| is_open(cx)
                },
                {
                    let dismiss = self.on_dismiss.clone();
                    move |window, cx| dismiss(window, cx)
                },
            ))
            .child(
                self.scroll.scroller(
                    div()
                        .id("listbox-scroll")
                        .test_support()
                        .role(Role::ListBox)
                        .when_some(self.label, |this, label| this.aria_label(label))
                        .max_h(room)
                        .flex()
                        .flex_col()
                        .gap(self.metrics.gap)
                        .p(theme.spacing.horizontal.xs)
                        .children(entries),
                ),
            )
            // Fluent outlines the list in the transparent stroke, which only
            // high contrast paints. A CSS outline follows the box's corners
            // from outside, so its own corners are wider by its width.
            .child(crate::focus::outline(
                window,
                px(0.),
                theme.stroke.thin,
                c.transparent_stroke,
                radius + theme.stroke.thin,
            ))
    }

    fn option(
        &self,
        option: &TagPickerOption,
        position: usize,
        count: usize,
        theme: &FluentTheme,
        window: &mut Window,
        cx: &App,
    ) -> AnyElement {
        let c = &theme.colors;
        let selected = self.selected.contains(&option.value);
        let active = self.active.as_ref() == Some(&option.value);
        let disabled = option.disabled;
        let pointer = Hover::of_part(
            self.owner.clone(),
            ElementId::Name(option.value.clone()),
            window,
        );
        let hovered = !disabled && pointer.is_on();
        let (foreground, hover_foreground, pressed_foreground) = if disabled {
            let color = c.neutral_foreground_disabled;
            (color, color, color)
        } else {
            (
                c.neutral_foreground_1,
                c.neutral_foreground_1_hover,
                c.neutral_foreground_1_pressed,
            )
        };
        let body = self.metrics.role.token(theme);
        // An avatar as it was made; or a glyph as large as the text, in a
        // box one line tall.
        let avatar = option.media.as_ref().map(|media| {
            div()
                .id(part::MEDIA)
                .test_support()
                .flex()
                .flex_none()
                .child(media.avatar())
                .into_any_element()
        });
        let glyph = option
            .icon
            .as_ref()
            .filter(|_| avatar.is_none())
            .map(|icon| {
                div()
                    .id(part::MEDIA)
                    .test_support()
                    .flex_none()
                    .w(body.size)
                    .h(body.line_height)
                    .pt(MEDIA_DROP)
                    .child(
                        (*icon.0)
                            .clone()
                            .into_svg(body.size, foreground)
                            // Over the icon's own colour, as a hover style is.
                            .when(hovered, |glyph| glyph.text_color(hover_foreground))
                            .id("glyph")
                            .when(!disabled, |glyph| {
                                glyph.group_pressed(OPTION_HOVER, |s| {
                                    s.text_color(pressed_foreground)
                                })
                            }),
                    )
                    .into_any_element()
            });
        let media = avatar.or(glyph);
        // The text, and under it the second line in the option's own
        // colour: Fluent's `secondaryContent` sets only its type.
        let text = Text::new(option.text.clone())
            .presentational(true)
            .with_role(self.metrics.role)
            .with_tone(TextTone::Inherit);
        let text = match option.secondary_text.clone() {
            None => div().flex_1().min_w_0().child(text),
            Some(secondary) => div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(text)
                .child(
                    div().id(part::SECONDARY_TEXT).test_support().child(
                        Text::new(secondary)
                            .presentational(true)
                            .with_role(TextRole::Caption1)
                            .with_tone(TextTone::Inherit),
                    ),
                ),
        };
        // Read as its text and its second line, as Fluent's option is named
        // by what it holds.
        let name = option.spoken_name();

        let on_pick = self.on_pick.clone();
        let is_open = self.is_open.clone();
        let value = option.value.clone();
        let row = div()
            .id(ElementId::Name(option.value.clone()))
            .test_support()
            .group(OPTION_HOVER)
            .role(Role::ListBoxOption)
            .aria_label(name)
            .aria_selected(selected)
            .aria_position_in_set(position)
            .aria_size_of_set(count)
            // Focus stays in the field; this is the option it is on.
            .when(active, |this| this.aria_active_descendant())
            .relative()
            .flex_row_dir(cx)
            .items_center()
            .gap(theme.spacing.horizontal.xs)
            .px(self.metrics.padding_x)
            .py(self.metrics.padding_y)
            .rounded(theme.radius.medium)
            .text_size(body.size)
            .line_height(body.line_height)
            .text_color(foreground)
            .hover_on(hovered, |s| {
                s.bg(c.neutral_background_1_hover)
                    .text_color(hover_foreground)
            })
            .when(!disabled, |this| {
                this.cursor_pointer()
                    .active(|s| {
                        s.bg(c.neutral_background_1_pressed)
                            .text_color(pressed_foreground)
                    })
                    .on_click(move |_: &ClickEvent, window, cx| {
                        if !is_open(cx) {
                            return;
                        }
                        on_pick(&value, window, cx)
                    })
            })
            .children(media)
            .child(text)
            // The ring is the option's own, not focus: the keyboard is on
            // this option while focus stays in the field. Fluent draws it
            // just outside the option.
            .when(active && self.keyboard, |this| {
                this.child(self.metrics.ring(window, theme))
            })
            .a11y_disabled(disabled);
        let row = pointer.track(row).into_any_element();
        if active {
            self.scroll.active_row(row)
        } else {
            row
        }
    }
}
