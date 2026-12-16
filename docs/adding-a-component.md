# Adding a component

For a component with a Fluent UI React reference, start with four files
and three registry entries. For desktop controls without a web equivalent,
follow the [desktop page guide](approved-images.md#a-desktop-page).

| | file | registered by one line in |
| --- | --- | --- |
| the component | `crates/fluent-components/src/<id>.rs` | `crates/fluent-components/src/registry.rs` |
| its behaviour tests | `crates/fluent-components/tests/<id>.rs` | nothing: cargo finds it |
| its gallery page | `apps/gallery/src/pages/<id>.rs` | `apps/gallery/src/pages/registry.rs` |
| its reference checks | `apps/gallery/tests/reference/<id>.rs` | `apps/gallery/tests/reference/registry.rs` |

`<id>` is the component's id in `reference/`: `switch`, `spinbutton`,
`tablist`, `progressbar`. It is the name of all four files, the first segment
of every case name, and the page's slug. A fifth file,
`apps/gallery/tests/known-differences/<id>.txt`, exists only if the component
has a difference it cannot remove ([below](#known-differences)).

## Before writing anything

Read, in this order:

1. `reference/cases/<id>.md`: the case names, what each segment means, how
   each state was produced, and the parts that were measured.
2. `reference/measurements/<id>.md`, starting with **What is easy to get
   wrong**. It lists what a reimplementation gets wrong by guessing, with the
   measured numbers.
3. The [behaviour table](#where-the-behaviour-comes-from) below. Check which
   interactions `gpui_kit::base` supplies before adding any of your own.
4. The component's row in `docs/accessibility.md` ("What each Core component
   owes"), and that document's rules and gaps.
5. `crates/fluent-components/src/checkbox.rs`, with its page, its tests and
   its reference module. It is the worked example of everything below.

Check the API signatures in the versions of GPUI and GPUI Kit pinned in
`Cargo.lock`. Run `cargo doc -p gpui-kit --open` for the local API reference.

## Where the behaviour comes from

Behaviour belongs to `gpui_kit::base`: activation, focus, keyboard models,
dismissal, editing, accessibility roles. This crate supplies Fluent's
presentation and nothing else, wherever Base has the control.

| component | build it on | write locally |
| --- | --- | --- |
| Text | the existing `text` module (`Text`, `TextRole`, `TextTone`) | the remaining ramp steps and the `text/…` cases |
| Label | nothing | all of it: text style, required marker, disabled colour |
| Field | nothing; Base has no label-and-hint wrapper | all of it: label, hint and validation slots, passing the name and description to the control |
| Link | `base::Link` | colour and underline per state; `open_with`, since Base never opens a URL itself |
| Textarea | `base::input::{TextareaState, Textarea}` | the frame, as `input.rs` does for `Input` |
| Radio | `base::{Radio, RadioGroup}` | indicator and label |
| Switch | `base::{Switch, SwitchTrack, SwitchThumb}` | track and thumb geometry, the thumb's slide |
| Slider | `base::slider::{SliderState, Slider, SliderTrack, SliderIndicator, SliderThumb}` | rail, track and thumb |
| SpinButton | `InputState`, `step_value` and Base buttons | the frame, bounds, page step and the Page Up, Page Down, Home and End bindings |
| Dropdown | `base::Select` for the trigger: open, close, Escape, focus return | **the whole option list**: highlight, Up and Down, Home and End, typeahead, selection, and its accessibility |
| Combobox | `base::Combobox` with an `Entity<InputState>` | the option list as for Dropdown, the filter, and the role and value Base does not set |
| Menu | `base::{Popover, Positioner}` for the surface only | **the whole menu**: items, roving focus, submenus, checkable items, typeahead, roles |
| Tooltip | `base::{TooltipOverlay, Tooltip}` | the bubble and its arrow |
| Popover | `base::{Popover, PopoverState, Positioner}` | surface, arrow, elevation |
| TabList | `base::{Tabs, Tab}` | the indicator, sizes, icon slots |
| Divider, Card, Badge | nothing; a clickable Card is a `base::Button` at the root | all of it |
| Avatar | `base::{Avatar, AvatarImage, AvatarFallback}` | shape, sizes, ring, badge, initials |
| Spinner | nothing | the arc and its rotation, and `Role::ProgressIndicator` |
| ProgressBar | `base::{Progress, ProgressTrack, ProgressIndicator}` | bar geometry, colours, the indeterminate sweep |

When Base lacks a behaviour your component needs, look for an existing
implementation in the Fluent components before writing your own.

- Keep component-specific behaviour with the component.
- State that outlives a frame is an `Entity` the caller creates and retains,
  as Base's `InputState` and `SliderState` are. A `RenderOnce` component holds
  none.
- Keys are bound once at startup: define `pub(crate) fn init(cx: &mut App)` in
  the component's file and register the module as `<id>(init): …;`.
- Give it behaviour tests of its own: every key, the pointer, disabled, and
  focus coming back to where it was.

## What the component looks like in code

- `#[derive(IntoElement)]` and `impl RenderOnce`. `Component::new(id)` takes
  `impl Into<ElementId>`; a component over retained state takes `&Entity<State>`
  as `Input::new` does, with an `id(…)` builder for the id. A component that
  is text and needs no id to work, as `Label` is, takes the text and has
  `with_id(…)`.
- **No public fields.** A builder per setting (`label`, `disabled(bool)`,
  `with_size`, `with_label_position`) and a reader per setting a caller might
  need (`is_disabled`, `is_selected`).
- The value is controlled: it comes in through a builder, and the component
  reports the value it would like next through `on_change` or `on_click`. It
  never keeps the value itself.
- **A handler is `Fn(&V, &mut Window, &mut App)`**: one borrowed value, the
  window, the application, and nothing else. That is what `cx.listener`
  returns, so a view passes a method of its own without a wrapper:
  `Checkbox::on_change(Fn(&CheckboxState, …))`, `Switch::on_change(Fn(&bool,
  …))`, `RadioGroup::on_change(Fn(&usize, …))`, `Input::on_change(Fn(
  &SharedString, …))`, `Button::on_click(Fn(&ClickEvent, …))`. A value is
  borrowed even when it is `Copy`. A handler never takes the value and the
  event that caused it.
- **A control that handles a click keeps it.** The component's own wrapper
  around the caller's handler calls `cx.stop_propagation()` first, so a
  clickable row around the control does not act on the same click. Test it:
  the control in a clickable parent, one click, the parent's handler not
  called.
- A control that takes focus has `track_focus(&FocusHandle)`,
  `tab_index(isize)` and `tab_stop(bool)`, passed to Base.
- Which way a component runs is `axis(Axis)`, with `vertical()` (and
  `horizontal()` where that is not the default) as shorthand and
  `is_vertical()` as the reader. Not a `vertical(bool)` and not an enum of
  the component's own.
- An icon's side of a label is `with_icon_position(IconPosition)`: `Before`,
  the default, or `After`. `IconPosition` is in `icon.rs`; do not add an
  `icon_after(bool)`.
- An enum that Fluent may add to (an appearance, a colour set, a size, an
  event) is `#[non_exhaustive]`. One that is closed by what it is (a side, an
  alignment, a sort direction) is not. Every enum derives `Clone, Copy,
  Debug, PartialEq, Eq, Hash`, and `Default` where one variant is the
  default.
- Every public item has a `///` line, enum variants and `new` included.
- **A control that belongs in a form goes in a `Field`.** `Field::new(id,
  label)` holds one control. `Field::control(…)` takes a control the field
  sets up itself: it gives it the field's size and width, marks it invalid
  while the field's message is an error, and names it. Those controls
  implement `FieldControl`, a sealed trait: a new one joins by a line in
  `field.rs` (`text_field_control!` for a control over an editor state,
  `picker_control!` for one with `with_size`, `invalid` and
  `accessibility_label` builders), and needs nothing in its own file. Any
  other control is a child of the field (`Field` is a `ParentElement`), and
  the caller names it with `field.accessible_name()`.
- Sizes are `FluentSize` through `impl Sizable`. Not every component has all
  three tiers; follow the reference's case names.
- `impl Styled`, applied last with `refine_style(&self.style)`, so a caller's
  styles win.
- **Every length, colour, weight, radius and duration comes from
  `cx.fluent()`** (`fluent_theme::FluentTheme`): `theme.colors`,
  `theme.spacing`, `theme.radius`, `theme.stroke`, `theme.typography`,
  `theme.duration`, `theme.curve`. A number that is in no token is a named
  constant with a comment saying where the reference measured it. Use the
  theme's resolved weights directly. For example, the theme maps Medium
  to Regular on Selawik and keeps weight 500 on Inter.
- Text is `Text` with a `TextRole` and a `TextTone` or colour. Glyphs are
  `Icon::new(IconName::…)`. The glyphs the Core components draw are already
  bundled, in the sizes Fluent designs them at: see the "Core components"
  section of `tools/icon-subset/icons.txt`. Nothing needs downloading.
- Focus: `focus::focus_outline` for a ring outside the box,
  `focus::inner_focus_ring` for one inside, both for keyboard focus only.
  `focus.rs` says which a control wants.
- A `pub mod part` of element ids, one per measured part, each observed with
  `.id(part::NAME).test_support()`. The tests and the reference suite find the
  part's box by it. Name a part as the reference names it.
- Accessibility: let Base announce what it announces, add an
  `accessibility_label` builder, and set only what `docs/accessibility.md`
  lists as yours. Never a setter that is not in GPUI.

## The four files

The examples below use a simplified Divider that draws a single line.
Use them to learn the file structure. See the [full Divider implementation](../crates/fluent-components/src/divider.rs)
for variants and states.

### 1. The component

`crates/fluent-components/src/<id>.rs`:

```rust
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::{StyledExt as _, TestSupportExt as _};
use gpui_kit::{
    App, Axis, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce,
    StyleRefinement, Styled, Window, div, prelude::FluentBuilder as _,
};

/// The element ids of a divider's parts, below the divider's own id.
///
/// With `test-support` each part is observed under its id, so a UI test or
/// the reference suite can find the box the part was laid out at. Name a part
/// as `reference/cases/divider.md` names it.
pub mod part {
    /// The line.
    pub const LINE: &str = "line";
}

/// A Fluent 2 divider.
#[derive(IntoElement)]
pub struct Divider {
    id: ElementId,
    axis: Axis,
    style: StyleRefinement,
}

impl Divider {
    /// A horizontal divider.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            axis: Axis::Horizontal,
            style: StyleRefinement::default(),
        }
    }

    /// Sets which way the line runs.
    pub fn axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }

    /// Draws the line top to bottom, between things laid out in a row.
    pub fn vertical(self) -> Self {
        self.axis(Axis::Vertical)
    }

    /// Whether the line runs top to bottom.
    pub fn is_vertical(&self) -> bool {
        self.axis == Axis::Vertical
    }
}

impl Styled for Divider {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Divider {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        // Every length, colour and weight comes from the theme.
        let theme = cx.fluent();
        let line = div()
            .id(part::LINE)
            .test_support()
            .flex_1()
            .bg(theme.colors.neutral_stroke_2);
        div()
            .id(self.id)
            .test_support()
            .flex()
            .map(|this| match self.axis {
                Axis::Vertical => this.flex_col().child(line.w(theme.stroke.thin)),
                Axis::Horizontal => this.child(line.h(theme.stroke.thin)),
            })
            // Last, so the caller's styles win.
            .refine_style(&self.style)
    }
}
```

Its line in `crates/fluent-components/src/registry.rs`, inside `components! {
… }`:

```rust
    divider: Divider;
```

The module becomes `fluent_components::divider`, and each name after the colon
is re-exported from the crate root, so an application writes
`gpui_fluent_ui::component::Divider`. List the component and the enums its
builders take (`switch: Switch, SwitchLabelPosition;`), and every type of
Base's that its constructor or a handler names: `pub use` it in the
component's file and list it (`input: Input, InputAppearance, InputEvent,
InputState;`). A module with startup work is `menu(init): Menu, MenuItem;`.

`Text` is the exception: its module is declared in `lib.rs` with the other
modules every component is built from, and is not in the registry.

#### Hover

Do not give a component's elements GPUI's `.hover(…)` or `.group_hover(…)`
styles, and never for anything that carries text or a glyph. GPUI resolves them twice in one frame: text is laid out with the
hover state remembered from the pointer's last movement, and the box is
painted with a fresh hit test that turns false after any key press. A
control under a still pointer then shows one state's label on the other
state's fill, which in High Contrast is black on black (for example after a
dialog over it is closed with Escape).

Take hover from the crate's `pointer` module instead, so a control's fill,
border, text and glyphs all come from one answer:

```rust
let pointer = Hover::of(self.id.clone(), window);
let hovered = !disabled && pointer.is_on();
let ink = if hovered { colors.foreground_hover } else { colors.foreground };
pointer.track(
    div()
        .id(self.id)
        // after the base styles and the caller's, before focus styles
        .hover_on(hovered, |s| s.bg(colors.background_hover))
        .child(svg().text_color(ink).group_pressed(GROUP, |s| s.text_color(pressed))),
)
```

- `Hover::of(key, window)` reads the answer kept for a control. A part built
  while its parent renders (a menu row, a list option, a step button) uses
  `Hover::of_part(owner, part, window)`, with the owner's id, so two
  controls never share an answer.
- `track` goes round the control's outermost element. It keeps the answer and
  redraws the control when it changes.
- Pressed looks stay GPUI's `.active(…)`. GPUI records a press only on an
  element with a hitbox, which a hover style used to give it: an element
  with no listener or cursor of its own uses `pressed(…)` in place of
  `active`. For a child that follows its control's press, use
  `group_pressed(group, …)` in place of `group_active`, for the same reason.
- Give a glyph its rest colour through `Icon::into_svg` and set the hover
  colour after it with `text_color`, so the hover colour goes over a colour
  the caller gave the icon, as a hover style did.
- A component that keeps hover in its own state with `on_hover` sets
  `.hover_listener_mode(HoverListenerMode::InputModalityIndependent)`, so a
  key press does not take the hover look away.
- A hover look changes only what is painted: colours, a border's colour,
  corner radii, a shadow, opacity, and `invisible()` for one of a glyph
  pair. It never changes the size, padding or place of the tracked element.
  `track` checks the answer again when the control paints and asks for one
  more frame when content moved under the pointer; a hover look that moved
  the control out from under the pointer would make that a loop of frames.
  Content shown only on hover (a row's actions) goes inside the tracked
  element, which keeps its size.

The result matches the platforms: hover stays under a still pointer while
the user types and after an overlay over it closes by keyboard, and ends when
the pointer leaves the window or after touch input, where a key press does
not bring it back. While a drag is in progress no control shows its hover
look, as GPUI's `on_hover` reports it.

`apps/gallery/tests/source.rs` fails on a `.hover(`, `group_hover(` or
`group_active(` call in `crates/fluent-components/src` outside a test
module, and its message names what to use instead. The few kept on purpose,
the `pointer` module's own, are listed in its `POINTER_CALLS_KEPT` with
their reasons. Two more tests hold every component to the rule. `apps/gallery/tests/hover_agreement.rs`
hovers each hover case of every page the gallery registers, at its centre
and at each part a person operates (a button, a tab, a row, an option of a
list it has open), presses a key, and fails if anything in the picture
changed: a new component is covered once its page has a hover case. `crates/fluent-components/tests/hover_agreement.rs`
reads the fill and the label colour of each control that changes its label
or glyph colour on hover, after keys, dialogs, overlays, removed rows and
scrolling; add a case there for a new one, read at the part whose fill
changes under the pointer (the sweep fails on a case whose fill and label
never both change). `tests/hover_cost.rs` holds the
cost: no redraw while nothing changes, at most one when a row moves under
the pointer.

### 2. Its behaviour tests

`crates/fluent-components/tests/<id>.rs`. A test mounts the real component in
a headless window, drives it with native events, and reads back what the frame
laid out, painted and announced. `tests/common/mod.rs` has the fixtures;
`tests/checkbox.rs` and `tests/input.rs` are the examples to follow.

```rust
//! UI integration tests for [`fluent_components::Divider`].

mod common;

use common::{SMALL_WINDOW, bounds_of, mount, on, reference};
use fluent_components::Divider;
use fluent_components::divider::part;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{IntoElement as _, Styled as _, TestAppContext, px};

#[gpui_kit::test]
fn the_line_is_as_thick_as_the_reference_draws_it(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![Divider::new("divider").w(px(280.)).into_any_element()]
    });
    // What the reference measured, read by the case's name.
    let wanted = reference().case("divider/horizontal/default/plain");
    on(cx, window, |window, _| {
        assert_eq!(bounds_of(window, "divider").size, wanted.rendered());
        // A part is found under the component's id by its own.
        assert_eq!(window.find(part::LINE).bounds().size.height, px(1.));
    });
}
```

These tests are for what the reference suite cannot see:

- **Behaviour**: every key the control answers, the pointer, what a disabled
  control refuses, that `on_change` reports the next value and the control
  does not apply it itself, that a click the control handles does not reach
  a clickable parent, where focus goes and returns to.
- **Accessibility**: the role, name, state and value, read back with
  `ElementSnapshot` as rule 6 of `docs/accessibility.md` says. Announce a state
  both ways, and test both.
- **The builders**: each one changes what it says it changes.

Geometry and colour belong to the reference suite, which checks every case.
Repeat here only what guards a decision of the component's own.

### 3. Its gallery page

`apps/gallery/src/pages/<id>.rs` declares `pub static PAGE: Page`. The page
has two jobs: it lists the component's cases, and it builds the specimen of
any one of them. The gallery window, `--case`, and the reference suite all
build a specimen with the same function.

```rust
//! The Divider page.

use gpui_fluent_ui::component::Divider;
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Axis, Context, IntoElement, ParentElement,
    Render, ScrollHandle, Styled, Window, div, px,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, State, Support};
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page {
    slug: "divider",
    label: "Divider",
    group: Group::Content,
    cases,
    open: |_, cx| cx.new(|_| DividerPage::new(None)).into(),
    specimen: |case, _, cx| Some(isolated(find(case)?, cx)),
    isolate,
};

const ORIENTATIONS: &[(bool, &str, &str)] = &[
    (false, "horizontal", "Horizontal"),
    (true, "vertical", "Vertical"),
];

const APPEARANCES: &[&str] = &["default", "subtle", "brand", "strong"];

/// The last segment of a name: what the divider holds, and whether it is
/// inset. The order is the reference's.
const CONTENTS: &[&str] = &[
    "plain",
    "plain-inset",
    "text-center",
    "text-center-inset",
    "text-start",
    "text-start-inset",
    "text-end",
    "text-end-inset",
];

/// One divider specimen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spec {
    vertical: bool,
    orientation: &'static str,
    appearance: &'static str,
    content: &'static str,
}

impl Spec {
    /// The case's name is its reference name, segment for segment. A divider
    /// has no states, so every case is at rest and a window can show it.
    fn case(self) -> Case {
        Case::new(
            &[PAGE.slug, self.orientation, self.appearance, self.content],
            State::Rest,
            Support::Supported,
        )
    }
}

/// Every specimen, in the order of `reference/cases/divider.md`.
fn specs() -> impl Iterator<Item = Spec> {
    ORIENTATIONS.iter().flat_map(|(vertical, orientation, _)| {
        APPEARANCES.iter().flat_map(move |appearance| {
            CONTENTS.iter().map(move |content| Spec {
                vertical: *vertical,
                orientation,
                appearance,
                content,
            })
        })
    })
}

fn cases() -> Vec<Case> {
    specs().map(Spec::case).collect()
}

/// The specimen a case names.
fn find(case: &Case) -> Option<Spec> {
    specs().find(|spec| spec.case() == *case)
}

/// One specimen alone.
fn isolated(spec: Spec, cx: &mut App) -> AnyView {
    cx.new(|_| DividerPage::new(Some(spec))).into()
}

fn isolate(case: &Case, _: &mut Window, cx: &mut App) -> Option<Isolation> {
    let spec = find(case).filter(|_| case.is_supported())?;
    Some(Isolation {
        view: isolated(spec, cx),
        frame: Frame::Fit,
        keyboard_focus: false,
    })
}

/// Every divider specimen, or one of them.
struct DividerPage {
    isolated: Option<Spec>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl DividerPage {
    fn new(isolated: Option<Spec>) -> Self {
        Self {
            isolated,
            scroll: ScrollHandle::new(),
        }
    }
}

/// The specimen of one case: what the reference page renders under that
/// name, built from the values the name carries. The reference puts a
/// horizontal divider in a 280px-wide box and a vertical one in a 96px-tall
/// one, and so does this.
fn specimen(spec: Spec) -> AnyElement {
    let divider = Divider::new(spec.case().element_id()).axis(if spec.vertical {
        Axis::Vertical
    } else {
        Axis::Horizontal
    });
    match spec.vertical {
        true => div().h(px(96.)).flex().child(divider.h_full()),
        false => div().w(px(280.)).child(divider.w_full()),
    }
    .into_any_element()
}

impl Render for DividerPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(spec) = self.isolated {
            return specimen(spec);
        }

        let groups = ORIENTATIONS.iter().map(|(vertical, orientation, title)| {
            let rows = CONTENTS
                .iter()
                .map(|content| {
                    let cells = APPEARANCES
                        .iter()
                        .map(|appearance| {
                            specimen(Spec {
                                vertical: *vertical,
                                orientation,
                                appearance,
                                content,
                            })
                        })
                        .collect();
                    Row::new(content, cells)
                })
                .collect();
            specimen::group(*title)
                // 18rem: room for the reference's 280px box.
                .child(specimen::matrix(APPEARANCES, rows, Lane::Rems(18.)))
        });

        let header = specimen::page_header(
            PAGE.label,
            "A line between groups of content, with or without a label on it.",
        );
        specimen::page(&self.scroll, header, groups).into_any_element()
    }
}
```

A page reads from the top: the component's name, one sentence on what it is,
then live examples, then the table of states under the heading Reference.
`page_header` takes the name and the sentence and nothing else; a group takes
its title. Neither takes a second line of text.

Examples are optional, and a page with none is whole. One is a function in
`apps/gallery/src/examples/<id>.rs` that returns the element, written as an
application would write it, with realistic content and no reference to the
page's cases. The page frames each in a canvas and can show its code, which
is the text of that function read from the file with `include_str!`, never a
copy:

```rust
        // From `pages/tablist.rs`; the functions are in `examples/tablist.rs`.
        let header = header.examples([
            example!(lead, tablist::lead(window, cx)),
            example!("Icons", tablist::icons(window, cx)),
            example!("Subtle", tablist::subtle(window, cx)),
        ]);
```

`lead` is the one example under the page's sentence; every other has a title.
A new examples file is one more `pub mod` and one more line of `FILES` in
`examples/mod.rs`, whose tests check that every function a page names is in
the file. Lay an example out with the library's layout module
(`row(Space::S)`, `stack(Space::S)`, a `Grid` and its `Span`s; see
[layout.md](layout.md)) and the widths named in the gallery's
`crate::layout`, and write no length of its own: the page's grid, margins
and gaps are the library's, and `tests/layout.rs` holds the result to
them with `LayoutCheck`.

Its line in `apps/gallery/src/pages/registry.rs`, inside `pages![ … ]`:

```rust
    divider,
```

What a page has to get right:

- **The case list is the reference's, name for name and in its order.**
  `cases()` must equal the canonical list of `reference/cases/<id>.md`. The
  page tests fail otherwise and say which name is missing or out of place.
- **A specimen is built from its case's name and nothing else.** Values the
  name carries (appearance, size, checked, disabled, read-only) are set on the
  component. States that come from input (hover, pressed, focus) are not: the
  suite supplies the input. `State::CONTROL` and `State::FIELD` are the usual
  lists, `Row::for_state` and `specimen::state_rows` lay a matrix out by them,
  and `pages/checkbox.rs` shows a focusable specimen and a focus case.
- **A name's last segment is not always a state.** `spinbutton/…/increment-hover`,
  `menu/…/surface/open` and `tablist/…/tab-selected` are `State::Rest` cases
  whose reference module takes over the capture
  ([below](#cases-that-need-more-than-one-control-in-one-state)).
- **A specimen in the reference's own box.** Where `cases/<id>.md` says the
  reference rendered a case inside a box of a fixed size, the specimen does
  the same.
- `group` puts the page under a heading of the navigation: `Group::Actions`,
  `Inputs`, `Navigation`, `Overlays`, `Content` or `Feedback`. The doc
  comments of `Group` in `pages/mod.rs` say which component goes where.
- A matrix column is as wide as its `Lane`. Use `Lane::Rems(width)` for a
  width none of the named lanes has, rather than adding a variant to
  `specimen.rs`.
- `Support::Unsupported(reason)` marks a case `--case` cannot show alone in a
  real window: `State::support()` returns it for hover and pressed. It does
  not excuse the case from the suite, which draws it headlessly.

### 4. Its reference checks

`apps/gallery/tests/reference/<id>.rs` has one function the suite calls for
each case in each theme:

```rust
//! Divider cases.

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use fluent_snapshot::Side;
use fluent_snapshot::reference::Reference;
use gpui_fluent_ui::component::divider::part;
use gpui_fluent_ui::theme::FluentAppearance;

use crate::checks::{
    CaseResult, Expected, Fit, Placing, Recorder, Subject, check_part_box, check_part_paint,
    check_part_text_color,
};
use crate::suite::{self, Worker};

/// One divider case: the specimen at rest, checked whole.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    suite::control(worker, page, case, theme, check)
}

/// Checks one divider against the reference's record of it.
fn check(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    _reference: Option<&Reference>,
) {
    // The box, exactly. `rec.px_text` instead where a text decides a width.
    rec.px("width", expected.size.0, subject.width);
    rec.px("height", expected.size.1, subject.height);

    // A part: where it is and how large, then what it paints. The name is
    // the manifest's, the id the component's. This one holds a text that is
    // centred in the divider, so its place along x moves with the text.
    if expected.part_record("wrapper").is_some()
        && let Some((rect, wrapper)) = check_part_box(
            rec,
            subject,
            expected,
            "wrapper",
            part::LINE,
            Fit::TEXT.x(Placing::ByText),
        )
    {
        check_part_paint(
            rec,
            subject,
            "wrapper",
            &wrapper.style,
            rect,
            subject.ground,
            &Side::ALL,
        );
        check_part_text_color(rec, subject, "wrapper", &wrapper.style, rect, subject.ground);
    }
}
```

Its line in `apps/gallery/tests/reference/registry.rs`, inside `components![ …
]`:

```rust
    divider,
```

The suite then runs every case of the page in the light, dark and
high-contrast themes, each as a test named `<theme>/<case>`.
[Writing the reference checks](#writing-the-reference-checks) has the rest.

### The three lines

Each registry holds one component per line and nothing else, and
`.gitattributes` merges all three by keeping both sides' lines. Two branches
that each add a line therefore merge without a conflict. That holds only if
every branch **adds its own line and edits no other**: a line changed on one
branch and left alone on another comes out of the merge twice. The order of
the lines does not matter, so do not sort them either.

The union merge is git's, on the command line. GitHub's web merge does not
apply it.

## Reading the reference

`reference/README.md` is the full account. What a component needs from it:

- **`cases/<id>.md`**: the name grammar, the states and how each was forced,
  the measured parts with the selector of each, the box a case was rendered
  in, and the canonical list.
- **`measurements/<id>.md`**: "What is easy to get wrong", then tables of
  geometry and colour per case, a Motion section, and a comparison of forced
  against real interaction states. Read the notes first and the tables for
  the numbers.
- **`manifests/<id>.json`**: the same numbers for the suite. It is what a
  check reads through `Expected`; open it by hand only to see exactly what a
  property is called. Its records are sparse over `styleDefaults`:

  ```jsonc
  {
    "case": "switch/checked/medium/label-after/rest",
    "box": { "width": 112.56, "height": 36 },
    "pad": 6,                       // canvas kept around the crop, when padded
    "style": { … },                 // only what differs from styleDefaults.style
    "after": { … },                 // the case element's ::after, when it has one
    "parts": {
      "thumb": { "box": { "x": 29, "y": 9, "width": 18, "height": 18 }, "style": { … } }
    }
  }
  ```

  A part's `x` and `y` are from the case element's top-left corner. A part
  that is a pseudo-element carries `"pseudo"`; one outside the case element (an
  overlay's trigger) carries `"outside": true`. `motion` holds every
  transition and animation with its duration and easing, and `frozen` the
  time an animation was paused at.
- **`captures/<theme>/1x/<case with / replaced by __>.png`**: the picture of a
  case, to look at. It is git-ignored, so it is only where the capture has
  been run; see [In a worktree](#in-a-worktree).

Lengths are CSS pixels at 1x and boxes are border boxes. Text was measured
with the font's own fractional advances, which is how GPUI shapes it, so a
text is the same width in both. Fluent's tokens are the reference's too:
when a measured number is not the token you expected, the measurement is
right and the note in `measurements/<id>.md` usually says why.

## Writing the reference checks

`suite.rs` is what a module captures with and `checks.rs` what it checks with.
Both have doc comments on everything public; this is the map.

### One control in one state

`suite::control(worker, page, case, theme, check)` is the whole `case`
function for most components. It builds the case's specimen, puts it in the
state its `Case::state()` names (the pointer over its centre, a press, a Tab
into it), captures it with 8px of canvas around it, and calls `check` with:

- `rec: &mut Recorder`, which every finding is reported to;
- `subject: &Subject`, the captured control: `width`, `height`, `view` (its
  pixels), `ground` (the canvas colour), `rect()`, and `part(id)` for the box
  of an observed part, relative to the control's corner;
- `expected: &Expected`, the manifest's record of the case: `size`, `style`,
  `before`, `after`, `part(name)`, `part_record(name)`;
- `reference: Option<&Reference>`, the reference PNG where there is one.

What to check, and with what:

| what | how |
| --- | --- |
| a length that follows from lengths | `rec.px(property, expected, actual)`: exact |
| the width of a box its text decides | `rec.px_text`: up to a pixel wider, never narrower |
| a part's place and size | `check_part_box(rec, subject, expected, name, id, fit)` |
| padding, margins and gaps | `rec.px` on the distances between the boxes the frame laid out, as `checkbox.rs` does |
| a box's fill, strokes and corners | `BoxModel::from_style` with `check_fill`, `check_strokes`, `check_radii`; or `check_part_paint` for a part |
| that nothing is painted outside | `check_outside` |
| a focus ring that is a pseudo-element | `has_border`, `pseudo_rect`, `check_ring` |
| a text's colour | `check_part_text_color`, or `check_ink_color` on a region |
| where a text's or glyph's ink is | `check_ink_box`, against the reference PNG |
| the colour of a chevron or other one-pixel-wide glyph | `check_hairline_color`, against the reference PNG: no pixel of a hairline is covered whole, and each renderer covers it a little differently (`HAIRLINE_COVERAGE`), so never list those as known differences |
| anything else | `rec.text(property, expected, actual)`, `rec.color(…)`, `rec.fail(…)` |

Report a finding under the manifest's own property name, prefixed with the
part's name: `indicator.backgroundColor`, `label.paddingLeft`. The report and
the known-differences list both use it.

**Check everything the manifest records for the case**: the box, every part's
box, every fill, stroke and radius, every text colour, the focus ring, and the
ink of every text and glyph. Checking only the outer box can miss changes to the contents.

### How exactly a thing can be compared

GPUI lays out on whole pixels and rounds a text's width up to one; CSS does
neither. Three things follow, and each has a named tolerance with its cause
written beside it at the top of `checks.rs`. Say which applies, and the
tolerance is applied and reported for you:

| the part is | say | tolerance |
| --- | --- | --- |
| as wide as its own text | `Fit::TEXT`, or `rec.px_text` | `TEXT_WIDTH_CEILING`: up to 1px wider |
| centred in a box of a fixed size | `Placing::Centred` | `CENTRING_TOLERANCE`: 0.5px |
| after a text, or a text centred or end-aligned in its box | `Placing::ByText` | `TEXT_SHIFT`: less than 1px |
| anything else | `Fit::EXACT`, `Placing::Exact`, `rec.px` | none |

`Fit::EXACT` and `Fit::TEXT` are the starting points; `.x(placing)` and
`.y(placing)` change one axis: `Fit::TEXT.x(Placing::ByText)`. A height is
always exact. Colours of fills and strokes are exact; text colour, blended
colours and ink edges have their own constants (`TEXT_COLOR_TOLERANCE`,
`BLEND_TOLERANCE`, `INK_TOLERANCE`, `ARC_TOLERANCE`).

**Do not add a tolerance, widen one, or pass a looser one to make a case
pass.** Use the loosest `Placing` only where its cause is really there: a part
that is a whole pixel out has another cause, and the check is written to say
so. If a difference is real and its cause is in GPUI, it is a
[known difference](#known-differences).

### Cases that need more than one control in one state

A `case` function may capture however its case needs. Branch on the case's
name and use `suite::control` for the plain ones.

**Input aimed at a part, keys, or several steps.** `Worker::session` opens the
specimen and hands over a `Session`:

```rust
let capture = worker.session(suite::spec(theme, case), page, case, |session| {
    session.hover(&Target::element(part::INCREMENT))?;
    session.capture()
});
suite::checked(case, theme, capture, check)
```

`Target::element(id)` is an observed part, `Target::within(scope, id)` one of
several with the same id, `Target::point(x, y)` a point from the specimen's
corner. `Session` has `hover`, `press`, `release`, `click`, `key("down")`,
`tab()`, `text("abc")`, `advance(duration)` and `read`. `suite::spec` is the
spec `control` starts from; add `.interaction(Interaction::Rest)` when the
session supplies all the input. `Target` and `Interaction` are
`fluent_snapshot`'s, and so is the `reference` module used below. `fixture.rs`
drives a part this way.

**Something the specimen opens.** A menu's surface, a tooltip or a popover is
laid out in the window's overlay layer, not in the specimen's box. Open it in
a session and crop to it:

```rust
let capture = worker.session(
    suite::spec(theme, case).interaction(Interaction::Rest),
    page,
    case,
    |session| {
        session.click(&Target::element(part::TRIGGER))?;
        session.capture_of(&Target::element(part::SURFACE))
    },
);
suite::checked(case, theme, capture, check)
```

The spec's padding is kept around it; the manifest's `pad` is how much canvas
the reference kept. A tooltip that shows after a delay needs the clock moved:
`session.advance(delay)`.

**Several cases that are parts of one frame.** The items of an open menu or
the tabs of a tab list are one capture. `Worker::shared(theme, key, capture)`
makes it once for all of them, and `suite::checked_in` checks one case's part
of it. `Subject::element(capture, id, ground)` is that part as a subject.
`dialog.rs` is the example.

**An animation the reference froze.** Spinner and the indeterminate
ProgressBar were captured mid-animation, at a time the manifest records
(375ms and 750ms). Captures ask for reduced motion by default, as the
reference page did, so turn it off and move the clock:

```rust
let frozen_at = reference::component("spinner")
    .and_then(|component| component.manifest().frozen_at())
    .unwrap_or_default();
let spec = suite::spec(theme, case)
    .reduce_motion(false)
    .advance(frozen_at);
let capture = worker.capture(spec, page, case);
suite::checked(case, theme, capture, check)
```

The clock is the app's own, so the frame is exact. In the component use
`Animation::repeat()`, not `repeat_synced()`: a synced animation takes its
phase from a clock shared by the whole app, which has been running since the
suite's first case.

Every other transition is captured settled, under reduced motion, so the suite
does not see it. Its duration and easing are in the Motion section of
`measurements/<id>.md`, and `Manifest::motion_of(case, target)` reads them for
a check. Nothing compares them for you: take them from the theme's `duration`
and `curve` tokens, and say in the component which token the measured number
is.

### What the suite does not check

Behaviour, accessibility, and motion over time. Those are the behaviour tests'
job. It also sees one scale and one platform: 1x, headless, on Linux. How each
platform draws the same case, at 1x and 2x, is held by the approved images:
see [approved-images.md](approved-images.md).

## Running it

One cargo command at a time; a second one waits on the first's lock.

```sh
cargo test -p fluent-components --test divider       # the behaviour tests
cargo test -p fluent-gallery --lib                   # the page: its case list is the reference's
cargo test -p fluent-gallery --test reference -- /divider/         # every case, three themes
cargo test -p fluent-gallery --test reference -- light/divider/    # one theme
cargo test -p fluent-gallery --test reference -- light/divider/horizontal/default/
cargo test -p fluent-gallery --test reference -- --exact light/divider/horizontal/subtle/plain
cargo test -p fluent-gallery --test reference -- --list            # every test name
cargo run -q -p fluent-gallery -- --list-cases                     # the cases a window can show
```

A filter is a substring of `<theme>/<case>`; several filters run every test
that matches any. `--skip <substring>` and `--test-threads=<n>` work as they
do in the standard harness.

A failing case prints each mismatch with the line that would list it:

```text
---- light/divider/horizontal/default/text-center ----
new difference from the reference: `height` is 1px, expected 16px
  fix the component, or list it in apps/gallery/tests/known-differences/divider.txt with its cause:
  light divider/horizontal/default/text-center height  # ...
new difference from the reference: `wrapper.x` is 0px, expected 127.88px
  fix the component, or list it in apps/gallery/tests/known-differences/divider.txt with its cause:
  light divider/horizontal/default/text-center wrapper.x  # ...
image: target/fluent-snapshot/mismatches/light/divider__horizontal__default__text-center.png
```

Every run writes, under `target/fluent-snapshot/`:

- **`report.md`**: one row per component and theme (cases, matching,
  mismatches, checks, checks read from a PNG, checks skipped for want of one),
  then every mismatch with its expected and actual value, marked **new** or
  *listed*, then how many checks passed inside a tolerance.
- **`reports/<id>.md`**: the same for one component, with every check that
  was not exact. This is the file to read while building.
- **`report.json`** and **`reports/<id>.json`**: the same as data.
- **`mismatches/<theme>/<case with / replaced by __>.png`**: for each
  mismatching case, the capture, the reference PNG and a map of where they
  differ, side by side and enlarged. Look at it before reasoning about a
  number.

The reports hold the cases of the last invocation only, and `reports/` is
emptied at the start of each. To get the image of a case that passes, or of
every case of a component:

```sh
REFERENCE_IMAGES=all cargo test -p fluent-gallery --test reference -- --exact light/divider/horizontal/subtle/plain
```

The gallery itself (`cargo run -p fluent-gallery -- --page divider`, `--case
<name>`) needs a display. Where there is none, the images above are how a
specimen is looked at.

### In a worktree

`reference/captures/` is git-ignored, so a new worktree has no reference PNGs.
The suite still runs: the checks that read a PNG are skipped and counted in
the report's last column, **Skipped: no reference PNG**. A component is not
done while that column is above zero, because the ink of its text has not
been checked. Point the suite at a checkout that has the captures:

```sh
FLUENT_REFERENCE_DIR=/path/to/main/checkout/reference cargo test -p fluent-gallery --test reference -- /divider/
```

The variable replaces the whole `reference/` directory, including the
manifests. Use captures and manifests from the same revision. Keep Cargo
target directories separate when building multiple worktrees.

## Known differences

A mismatch is fixed in the component. It is recorded instead only when the
component cannot be made to match, because the cause is in GPUI, GPUI Kit or
the platform. Then:

1. Find the cause, to a file and line of GPUI or GPUI Kit. "The text is 1px
   off" is a symptom. "GPUI counts the space that ends a line toward the
   line's width (`gpui` 0.3.0 `src/text_system/line_layout.rs:448`); CSS
   lets it hang" is a cause.
2. Check that no named tolerance already covers it. If one should and does
   not, the check is using the wrong `Placing` or `Fit`.
3. Add `apps/gallery/tests/known-differences/<id>.txt`, one line per theme,
   case and property, copied from the failure message, each with the cause
   after `#`:

   ```text
   light dialog/modal/content text.ink os=linux  # wraps one word early: GPUI counts the space that ends a line toward its width, CSS hangs it
   ```

   A longer explanation goes in a comment block above the lines.
   `known-differences/README.md` has the format and `dialog.txt` is the
   example.

The list is exact both ways: a case fails on a mismatch that is not listed,
and on a listed one that no longer happens. So a fixed difference takes its
line with it. A list that grows by a pattern (every case of a size, every
theme of a part) is a component bug or a wrong check until shown otherwise.
Check the implementation before adding more exceptions.

## Verify a component

Run these checks from a clean checkout. Check the approved images on
Linux, macOS and Windows.

1. **The page carries the reference's cases.** `cargo test -p fluent-gallery
   --lib` passes.
2. **Every case matches in all three themes.** `cargo test -p fluent-gallery
   --test reference -- /<id>/` passes, with `reference/captures/` available.
   In `target/fluent-snapshot/report.md` the component's three rows have
   **Skipped: no reference PNG** at 0, and *Matching* equal to *Cases* apart
   from the cases whose every mismatch is marked *listed*.
3. **The checks are worth passing.** They cover every part, fill, stroke,
   radius, text colour and ink the manifest records for the case, with the
   exact comparison wherever no named tolerance applies.
4. **Every known difference has its cause**, in GPUI, GPUI Kit or the
   platform, with the file and line.
5. **Behaviour and accessibility are tested.** `cargo test -p
   fluent-components --test <id>` passes and covers every key, the pointer,
   disabled, the change callback, and the role, name, state and value the
   component owes by `docs/accessibility.md`.
6. **Its pictures are approved on each platform.** Once the cases match the
   reference, look at them and approve them against the companion
   `gpui-fluent-approved-images` bundle (`FLUENT_APPROVED_IMAGES_DIR`, or a
   local git-ignored `apps/gallery/tests/approved-images/`), on Linux, on
   macOS and on Windows, and commit what each run writes to the companion
   repository:

   ```sh
   export FLUENT_APPROVED_IMAGES_DIR=/path/to/gpui-fluent-approved-images
   export FLUENT_REQUIRE_APPROVED_IMAGES=1
   component=divider
   cargo test -p fluent-gallery --test approved -- "/$component/"
   ```

   After reviewing the output, approve those pictures.

   ```sh
   FLUENT_APPROVE=1 cargo test -p fluent-gallery --test approved -- "/$component/"
   ```

   The test discovers registered components automatically. When the
   companion bundle is present (or `FLUENT_REQUIRE_APPROVED_IMAGES=1` is set),
   `cargo test -p fluent-gallery --test approved` fails on every platform until
   all three platforms have its pictures, and names the one that lacks them.
   Without the bundle, the pixel and atlas-integrity checks skip cleanly while
   `every_page_has_a_module_to_capture_it` still runs.
   [approved-images.md](approved-images.md) has the Windows form of the
   command, how to read a failure, and what approving means. Approve again,
   on each platform, after any later change to how the component is drawn.
7. **The workspace is green.**

   ```sh
   git ls-files '*.rs' | xargs rustfmt --edition 2024 --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace --no-fail-fast
   ```

   The first line is not `cargo fmt --all --check`, which passes without
   looking at a component's files: the registries declare each module from
   inside a macro, and cargo fmt only follows the `mod` lines it can read.
   Drop `--check` to format.

8. **Document the component.** Follow the [component documentation
   guide](components/README.md#writing-a-page) to register the page, capture its
   picture and test its examples. Describe keyboard navigation, any screen
   reader limitations and how the component differs from Fluent UI React.
