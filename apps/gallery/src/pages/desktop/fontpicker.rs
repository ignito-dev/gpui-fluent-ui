//! The FontPicker page: a combobox of font families, each name drawn in its
//! own face.
//!
//! Fluent UI React has no font picker, so the cases are this page's own,
//! named `fontpicker/<part>/<state>`: the closed field in its states, the
//! open list (as opened, filtered, matching nothing, loading, and a long list
//! scrolled to the chosen family), and the picker composed with a style and a
//! size.
//!
//! The families are the bundled fonts, Inter and Selawik, so the pictures do
//! not depend on the fonts of the machine that draws them. The long list's
//! names are made up and drawn in the theme's family.

use std::collections::HashMap;

use gpui_fluent_ui::component::layout::{Space, stack};
use gpui_fluent_ui::component::{FontPicker, FontPickerState, Text, TextRole};
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Context, Entity, Focusable as _, IntoElement,
    ParentElement as _, Pixels, Render, ScrollHandle, SharedString, Styled as _, Window, div,
};

use crate::case::{Case, State, Support};
use crate::example;
use crate::examples::fontpicker::FAMILIES;
use crate::pages::{Frame, Isolation, Page};
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page::desktop(
    "fontpicker",
    "Font picker",
    cases,
    |window, cx| {
        cx.new(|cx| FontPickerPage::new(None, false, window, cx))
            .into()
    },
    |case, window, cx| Some(isolated(find(case)?, false, window, cx)),
    isolate,
);

/// Forty made-up families: a list five times as long as the rows in view.
const MANY: [&str; 40] = [
    "Alder Sans",
    "Arbor Serif",
    "Basalt Mono",
    "Birch Text",
    "Cedar Display",
    "Cinder Sans",
    "Coral Serif",
    "Delta Grotesk",
    "Dune Mono",
    "Elm Text",
    "Ember Sans",
    "Fern Serif",
    "Fjord Display",
    "Flint Mono",
    "Garnet Sans",
    "Harbor Serif",
    "Hazel Text",
    "Iris Display",
    "Juniper Sans",
    "Kestrel Serif",
    "Lantern Mono",
    "Linden Text",
    "Maple Sans",
    "Meadow Serif",
    "Nectar Display",
    "Oak Mono",
    "Opal Sans",
    "Pine Serif",
    "Quarry Text",
    "Raven Display",
    "Reed Sans",
    "Sable Serif",
    "Slate Mono",
    "Spruce Text",
    "Tidal Sans",
    "Umber Serif",
    "Vale Display",
    "Willow Mono",
    "Yarrow Sans",
    "Zephyr Serif",
];

/// Which families a specimen is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Families {
    /// The bundled fonts, each in its own face.
    Bundled,
    /// [`MANY`], in the theme's family.
    Many,
    /// None yet: the application is still listing them.
    Loading,
}

impl Families {
    fn names(self) -> &'static [&'static str] {
        match self {
            Self::Bundled => &FAMILIES,
            Self::Many => &MANY,
            Self::Loading => &[],
        }
    }
}

/// Whether a specimen's list is open, and what has been typed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shown {
    Closed,
    Open,
    Typed(&'static str),
}

/// One specimen of the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spec {
    part: &'static str,
    /// What the page calls it. The full page leaves every list closed, so a
    /// list's label says how to open it as its case shows it.
    label: &'static str,
    state: State,
    families: Families,
    selected: &'static str,
    shown: Shown,
    /// Whether the field's text is in the chosen family's face.
    preview: bool,
}

const fn field(part: &'static str, label: &'static str, state: State) -> Spec {
    Spec {
        part,
        label,
        state,
        families: Families::Bundled,
        selected: "Inter",
        shown: Shown::Closed,
        preview: false,
    }
}

const fn list(
    part: &'static str,
    label: &'static str,
    families: Families,
    selected: &'static str,
    shown: Shown,
) -> Spec {
    Spec {
        part,
        label,
        state: State::Focus,
        families,
        selected,
        shown,
        preview: false,
    }
}

/// The closed field's specimens.
const FIELDS: &[Spec] = &[
    field("field", "rest", State::Rest),
    field("field", "focus", State::Focus),
    field("field", "disabled", State::Disabled),
    Spec {
        selected: "Selawik",
        preview: true,
        ..field("preview", "in its own face", State::Rest)
    },
];

/// The open list's specimens.
const LISTS: &[Spec] = &[
    list("open", "Open it", Families::Bundled, "Inter", Shown::Open),
    list(
        "filtered",
        "Type \"sel\"",
        Families::Bundled,
        "Inter",
        Shown::Typed("sel"),
    ),
    list(
        "empty",
        "Type \"mono\"",
        Families::Bundled,
        "Inter",
        Shown::Typed("mono"),
    ),
    list(
        "loading",
        "Still loading, open it",
        Families::Loading,
        "Inter",
        Shown::Open,
    ),
    list(
        "long",
        "Forty families, open it",
        Families::Many,
        "Linden Text",
        Shown::Open,
    ),
];

/// The part of the case that composes the picker with a style and a size.
const COMPOSED: &str = "composed";

impl Spec {
    fn case(self) -> Case {
        Case::new(
            &[PAGE.slug, self.part, self.state.segment()],
            self.state,
            Support::Supported,
        )
    }

    /// Where the picker's state and chosen family are kept on the page.
    fn key(self) -> SharedString {
        self.case().name().clone()
    }

    /// The families the open list shows: those left by what was typed.
    fn rows(self) -> usize {
        let typed = match self.shown {
            Shown::Typed(typed) => Some(typed.to_lowercase()),
            _ => None,
        };
        self.families
            .names()
            .iter()
            .filter(|name| {
                typed
                    .as_ref()
                    .is_none_or(|typed| name.to_lowercase().contains(typed))
            })
            .count()
    }

    /// The height the specimen keeps for its open list, which is drawn in
    /// the window's popup layer and takes no room of its own: the field,
    /// the list 2px below it, and the list's shadow under that.
    fn height(self) -> Option<Pixels> {
        if self.shown == Shown::Closed {
            return None;
        }
        let count = self.rows();
        let rows = count.clamp(1, 8) as f32;
        let arrows = if count > 8 {
            Space::L.pixels() * 2.
        } else {
            Pixels::ZERO
        };
        let row = Space::Xxxl.pixels();
        let gap = Space::Xxs.pixels();
        let list = Space::Xs.pixels() * 2. + row * rows + gap * (rows - 1.);
        Some(row + gap + list + arrows + Space::L.pixels())
    }
}

/// Every case: the fields, the lists, then the composition.
fn cases() -> Vec<Case> {
    FIELDS
        .iter()
        .chain(LISTS)
        .map(|spec| spec.case())
        .chain([Case::new(
            &[PAGE.slug, COMPOSED, State::Rest.segment()],
            State::Rest,
            Support::Supported,
        )])
        .collect()
}

/// What a case shows: one specimen, or the composition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Found {
    Spec(Spec),
    Composed,
}

fn find(case: &Case) -> Option<Found> {
    if case.name().as_ref() == format!("{}/{COMPOSED}/rest", PAGE.slug) {
        return Some(Found::Composed);
    }
    FIELDS
        .iter()
        .chain(LISTS)
        .find(|spec| spec.case() == *case)
        .map(|spec| Found::Spec(*spec))
}

/// One specimen alone; `focused` focuses its field once it is built.
fn isolated(found: Found, focused: bool, window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|cx| FontPickerPage::new(Some(found), focused, window, cx))
        .into()
}

fn isolate(case: &Case, window: &mut Window, cx: &mut App) -> Option<Isolation> {
    let found = find(case).filter(|_| case.is_supported())?;
    let focused = case.state() == State::Focus;
    Some(Isolation {
        view: isolated(found, focused, window, cx),
        frame: Frame::Fit,
        keyboard_focus: focused,
    })
}

/// Every font picker specimen, or one of them, with the state each keeps.
struct FontPickerPage {
    isolated: Option<Found>,
    states: HashMap<SharedString, Entity<FontPickerState>>,
    /// What each specimen has chosen, by the same key.
    chosen: HashMap<SharedString, SharedString>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl FontPickerPage {
    fn new(
        isolated: Option<Found>,
        focused: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let specs: Vec<Spec> = match isolated {
            None => FIELDS.iter().chain(LISTS).copied().collect(),
            Some(Found::Spec(spec)) => vec![spec],
            Some(Found::Composed) => Vec::new(),
        };
        let mut states = HashMap::new();
        let mut chosen = HashMap::new();
        for spec in specs {
            let state = cx.new(|cx| FontPickerState::new(window, cx));
            // A list is opened only for its own case: on the full page,
            // as on Dropdown's, the lists are there to be opened, and an
            // open list there would hold controls Tab never reaches.
            if isolated.is_some() {
                match spec.shown {
                    Shown::Closed => {}
                    Shown::Open => state.update(cx, |state, cx| state.set_open(true, cx)),
                    Shown::Typed(typed) => {
                        state.update(cx, |state, cx| state.set_query(typed, window, cx))
                    }
                }
            }
            if focused {
                let focus = state.read(cx).focus_handle(cx);
                focus.focus(window, cx);
            }
            states.insert(spec.key(), state);
            chosen.insert(spec.key(), SharedString::from(spec.selected));
        }
        Self {
            isolated,
            states,
            chosen,
            scroll: ScrollHandle::new(),
        }
    }

    /// A specimen's picker, which writes what it picks back to the page.
    fn picker(&self, spec: Spec, cx: &mut Context<Self>) -> AnyElement {
        let key = spec.key();
        let Some(state) = self.states.get(&key) else {
            return div().into_any_element();
        };
        let selected = self.chosen.get(&key).cloned().unwrap_or_default();
        let page = cx.entity().downgrade();
        let picker = FontPicker::new(spec.case().element_id(), state)
            .families(spec.families.names().iter().copied())
            .selected_value(selected)
            .loading(spec.families == Families::Loading)
            .preview_in_field(spec.preview)
            .preview_in_list(spec.families == Families::Bundled)
            .disabled(spec.state == State::Disabled)
            .accessibility_label("Font")
            .on_change(move |family: &SharedString, _, cx| {
                let (key, family) = (key.clone(), family.clone());
                page.update(cx, |page, cx| {
                    page.chosen.insert(key, family);
                    cx.notify();
                })
                .ok();
            });
        match spec.height() {
            Some(height) => div().h(height).child(picker).into_any_element(),
            None => picker.into_any_element(),
        }
    }
}

impl Render for FontPickerPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match self.isolated {
            Some(Found::Spec(spec)) => return self.picker(spec, cx),
            Some(Found::Composed) => {
                return crate::examples::fontpicker::with_style_and_size(window, cx)
                    .into_any_element();
            }
            None => {}
        }

        let rows = FIELDS
            .iter()
            .map(|spec| Row::new(spec.label, vec![self.picker(*spec, cx)]))
            .collect();
        let fields = specimen::states("Field", specimen::matrix(&["Inter"], rows, Lane::Field));
        let lists = LISTS.iter().map(|spec| {
            stack(Space::Xs)
                .child(
                    Text::new(spec.label)
                        .with_role(TextRole::Caption1)
                        .secondary(),
                )
                .child(self.picker(*spec, cx))
                .into_any_element()
        });
        let lists: Vec<AnyElement> = lists.collect();
        let lists = specimen::figure(
            "Open list",
            div().flex().flex_wrap().gap(Space::Xxl).children(lists),
        );

        let header = specimen::page_header(
            PAGE.label,
            "Let people preview each font family as they choose a typeface.",
        )
        .examples([
            example!(lead, fontpicker::lead(window, cx)),
            example!(
                "With a style and a size",
                fontpicker::with_style_and_size(window, cx)
            ),
        ]);
        // The composition is the second example: the case pictures that.
        specimen::component_page(&self.scroll, header, [fields, lists]).into_any_element()
    }
}
