//! Filter theme colours by token name and brand dependency. Group shared
//! and status colours by hue. Keep groups in bounded blocks so the virtual
//! list only builds swatches near the viewport.

use std::rc::Rc;

use gpui_fluent_ui::base::input::{InputEvent, InputState};
use gpui_fluent_ui::base::{Scrollbar, TestSupportExt as _, h_flex, v_flex};
use gpui_fluent_ui::component::layout::{Page as LayoutPage, Space, rhythm};
use gpui_fluent_ui::component::virtual_list::scrollbar_styles;
use gpui_fluent_ui::component::{Input, Switch, Text, TextRole};
use gpui_fluent_ui::theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_fluent_ui::{
    AnyElement, App, AppContext as _, Context, Div, Entity, FocusHandle, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, ListAlignment, ListOffset, ListState,
    ParentElement, Pixels, Render, Role, SharedString, StatefulInteractiveElement as _, Styled,
    Subscription, Window, div, list, prelude::FluentBuilder as _,
};

use crate::brand::{SLOT_STEPS, derived_slots};
use crate::layout;
use crate::pages::Page;
use crate::specimen::{self, PAGE_REGION, ScrollStep, SwatchSize};

pub static PAGE: Page = Page::foundation("colour", "Colour", |window, cx| {
    cx.new(|cx| ColourPage::new(window, cx)).into()
});

/// The element id of the field that filters the roles.
pub const FILTER: &str = "colour/filter";

/// Element ID of the switch that limits results to brand-derived roles.
pub const BRAND_ONLY: &str = "colour/brand-only";

/// The element id of the line that says how many roles are shown.
pub const COUNT: &str = "colour/count";

/// The id of the page around the list. The list's own region, the part
/// that scrolls, is [`PAGE_REGION`], as every other page's is.
pub const COLOUR_PAGE: &str = "colour/page";

/// One of Fluent's families of colour roles.
struct Group {
    title: &'static str,
    /// The token-name prefixes the family is made of.
    prefixes: &'static [&'static str],
    /// Whether the family is shown one row per hue: a shared colour or a
    /// status has the same few roles for each of many hues, which is a table.
    by_hue: bool,
}

/// Fluent's families, in the order its documentation gives them. A role
/// belongs to the first family one of whose prefixes starts its name, and the
/// last family takes whatever the others do not, so a role a later token
/// release adds is shown rather than lost.
const GROUPS: &[Group] = &[
    Group {
        title: "Neutral foreground",
        prefixes: &["colorNeutralForeground"],
        by_hue: false,
    },
    Group {
        title: "Neutral background",
        prefixes: &[
            "colorNeutralBackground",
            "colorNeutralCardBackground",
            "colorNeutralStencil",
        ],
        by_hue: false,
    },
    Group {
        title: "Neutral stroke",
        prefixes: &["colorNeutralStroke"],
        by_hue: false,
    },
    Group {
        title: "Brand",
        prefixes: &["colorBrand"],
        by_hue: false,
    },
    Group {
        title: "Compound brand",
        prefixes: &["colorCompoundBrand"],
        by_hue: false,
    },
    Group {
        title: "Subtle and transparent",
        prefixes: &[
            "colorSubtle",
            "colorTransparent",
            "colorBackgroundOverlay",
            "colorScrollbarOverlay",
        ],
        by_hue: false,
    },
    Group {
        title: "Focus stroke",
        prefixes: &["colorStrokeFocus"],
        by_hue: false,
    },
    Group {
        title: "Neutral shadow",
        prefixes: &["colorNeutralShadow"],
        by_hue: false,
    },
    Group {
        title: "Status",
        prefixes: &["colorStatus"],
        by_hue: true,
    },
    Group {
        title: "Palette",
        prefixes: &["colorPalette"],
        by_hue: true,
    },
    Group {
        title: "Other",
        prefixes: &["color"],
        by_hue: false,
    },
];

/// The words a hue's roles start with, which is where the hue's name ends:
/// `colorPaletteDarkOrangeBackground1` is the dark orange hue's background.
const ROLE_WORDS: &[&str] = &["Background", "Foreground", "Border", "Stroke"];

/// One item of the page's list.
#[derive(Clone, Debug, PartialEq)]
enum Block {
    /// A family's title, and how many of its roles are shown.
    Heading { title: &'static str, roles: usize },
    /// Some of a family's roles, by their index in the palette. A family
    /// shown hue by hue has one block per hue, labelled with it.
    Swatches {
        hue: Option<SharedString>,
        roles: Vec<usize>,
    },
}

impl Block {
    fn roles(&self) -> usize {
        match self {
            Self::Heading { .. } => 0,
            Self::Swatches { roles, .. } => roles.len(),
        }
    }
}

/// The family `name` belongs to: an index into [`GROUPS`].
fn group_of(name: &str) -> usize {
    GROUPS
        .iter()
        .position(|group| group.prefixes.iter().any(|prefix| name.starts_with(prefix)))
        .unwrap_or(GROUPS.len() - 1)
}

/// The hue of a role in a family shown hue by hue, as a label: `Dark orange`
/// for `colorPaletteDarkOrangeBackground1`.
fn hue_of(name: &str, group: &Group) -> SharedString {
    let rest = group
        .prefixes
        .iter()
        .find_map(|prefix| name.strip_prefix(prefix))
        .unwrap_or(name);
    let end = ROLE_WORDS
        .iter()
        .filter_map(|word| rest.find(word))
        .min()
        .unwrap_or(rest.len());
    let mut label = String::new();
    for (index, letter) in rest[..end].chars().enumerate() {
        if letter.is_uppercase() && index > 0 {
            label.push(' ');
            label.extend(letter.to_lowercase());
        } else {
            label.push(letter);
        }
    }
    label.into()
}

/// The page's list: every role whose name contains `filter`, whatever its
/// case, and which `keep` lets through, under its family's heading.
fn blocks(
    names: impl IntoIterator<Item = &'static str>,
    filter: &str,
    keep: impl Fn(usize) -> bool,
) -> Vec<Block> {
    let filter = filter.trim().to_lowercase();
    let mut families: Vec<Vec<Block>> = GROUPS.iter().map(|_| Vec::new()).collect();
    for (role, name) in names.into_iter().enumerate() {
        if !keep(role) || !name.to_lowercase().contains(&filter) {
            continue;
        }
        let index = group_of(name);
        let group = &GROUPS[index];
        let hue = group.by_hue.then(|| hue_of(name, group));
        // Roles for the same hue can appear in nonconsecutive token rows.
        let row = families[index].iter_mut().find_map(|block| match block {
            Block::Swatches { hue: shown, roles } if *shown == hue => Some(roles),
            _ => None,
        });
        match row {
            Some(roles) => roles.push(role),
            None => families[index].push(Block::Swatches {
                hue,
                roles: vec![role],
            }),
        }
    }
    let mut blocks = Vec::new();
    for (group, family) in GROUPS.iter().zip(families) {
        if family.is_empty() {
            continue;
        }
        blocks.push(Block::Heading {
            title: group.title,
            roles: family.iter().map(Block::roles).sum(),
        });
        blocks.extend(family);
    }
    blocks
}

/// Every colour role, with the filter that narrows them.
struct ColourPage {
    /// What the reader typed to narrow the roles.
    filter: Entity<InputState>,
    /// Whether only the roles the brand ramp reaches are shown.
    brand_only: bool,
    /// Cached `(name, colour)` entries for the active theme, refreshed on theme
    /// changes so `render` never allocates a 366-entry `Vec` per frame.
    roles: Rc<[(&'static str, Hsla)]>,
    /// Cached brand-ramp derivation map for the active theme.
    derived: Rc<[Option<usize>]>,
    /// Rebuild visible blocks when either filter or the theme changes.
    /// High contrast derives no roles from the brand ramp.
    blocks: Rc<Vec<Block>>,
    /// Which blocks are laid out, and where the list is scrolled to.
    list: ListState,
    /// The list's own Tab stop, so the keyboard can scroll it.
    focus: FocusHandle,
    _subscriptions: [Subscription; 2],
}

impl ColourPage {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let filter = cx.new(|cx| InputState::new(window, cx).placeholder("Filter by token name"));
        let subscriptions = [
            cx.subscribe(&filter, |page, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    page.refresh_blocks(cx);
                }
            }),
            // A new palette has the same roles in the same families, so this
            // changes nothing and the list stays where it is scrolled to —
            // unless only brand-derived roles are shown and the new palette
            // derives a different set.
            cx.observe_global::<FluentTheme>(Self::on_theme_change),
        ];
        let theme = cx.fluent();
        let roles: Rc<[(&'static str, Hsla)]> = theme.colors.roles().collect();
        let derived: Rc<[Option<usize>]> = derived_slots(theme).into();
        let mut page = Self {
            filter,
            brand_only: false,
            roles,
            derived,
            blocks: Rc::default(),
            // Laid out a viewport or so past each edge, so a block is ready
            // before it scrolls into view.
            list: ListState::new(0, ListAlignment::Top, window.viewport_size().height),
            focus: cx.focus_handle().tab_stop(true),
            _subscriptions: subscriptions,
        };
        page.refresh_blocks(cx);
        page
    }

    fn on_theme_change(&mut self, cx: &mut Context<Self>) {
        let theme = cx.fluent();
        self.roles = theme.colors.roles().collect();
        self.derived = derived_slots(theme).into();
        self.refresh_blocks(cx);
    }

    fn show_brand_only(&mut self, brand_only: bool, cx: &mut Context<Self>) {
        self.brand_only = brand_only;
        self.refresh_blocks(cx);
        cx.notify();
    }

    /// Preserve the scroll position when the visible groups stay the same.
    fn refresh_blocks(&mut self, cx: &mut Context<Self>) {
        let theme = cx.fluent();
        let filter = self.filter.read(cx).value();
        let blocks = blocks(
            theme.colors.roles().map(|(name, _)| name),
            &filter,
            |role| !self.brand_only || self.derived[role].is_some(),
        );
        if blocks != *self.blocks {
            self.list.reset(blocks.len());
            self.blocks = Rc::new(blocks);
            cx.notify();
        }
    }

    fn render_controls(&self, shown: usize, total: usize, cx: &mut Context<Self>) -> Div {
        h_flex()
            .flex_wrap()
            .gap_x(Space::Xxl)
            .gap_y(Space::S)
            .child(
                div()
                    .id(FILTER)
                    .test_support()
                    .w(layout::CASE_NAME_LANE_WIDTH)
                    .child(
                        Input::new(&self.filter)
                            .w_full()
                            .accessibility_label("Filter roles by token name"),
                    ),
            )
            .child(
                Switch::new(BRAND_ONLY)
                    .label("Show only brand colours")
                    .checked(self.brand_only)
                    .on_change(cx.listener(|page, checked: &bool, _, cx| {
                        page.show_brand_only(*checked, cx);
                    })),
            )
            .child(
                Text::new(format!("{shown} of {total} roles"))
                    .with_id(COUNT)
                    .with_role(TextRole::Caption1)
                    .secondary(),
            )
    }

    fn render_empty(&self, cx: &App) -> Div {
        let message = if self.brand_only && cx.fluent().appearance.is_high_contrast() {
            "High contrast has no brand colours. Turn off “Show only brand colours” to search system colours."
        } else if self.brand_only {
            "No brand colours match. Try a different token name or turn off “Show only brand colours”."
        } else {
            "No colour roles match. Try a different token name."
        };
        div().child(Text::new(message).secondary())
    }
}

/// One role: its swatch, its token name, and what it resolves to.
fn swatch_cell(name: &'static str, colour: Hsla, slot: Option<usize>, cx: &App) -> Div {
    let value = match slot {
        Some(slot) => format!(
            "{} · brand {}",
            specimen::colour_value(colour),
            SLOT_STEPS[slot]
        ),
        None => specimen::colour_value(colour),
    };
    h_flex()
        .flex_none()
        .w(layout::SWATCH_CELL_WIDTH)
        .gap(Space::S)
        .child(specimen::swatch(name, colour, SwatchSize::Chip, cx))
        .child(
            v_flex()
                .min_w_0()
                .child(specimen::token_name(name, cx).truncate())
                .child(specimen::token_value(value, cx).truncate()),
        )
}

/// One item of the list.
fn render_block(
    block: &Block,
    first: bool,
    roles: &[(&'static str, Hsla)],
    derived: &[Option<usize>],
    cx: &App,
) -> AnyElement {
    match block {
        Block::Heading { title, roles } => {
            let count = match roles {
                1 => "1 role".to_string(),
                roles => format!("{roles} roles"),
            };
            v_flex()
                .w_full()
                .when(!first, |heading| heading.pt(rhythm::SECTION))
                .pb(rhythm::HEADING)
                .gap(Space::Xxs)
                .child(Text::new(*title).with_role(TextRole::Body1Strong))
                .child(Text::new(count).with_role(TextRole::Caption1).tertiary())
                .into_any_element()
        }
        Block::Swatches { hue, roles: shown } => {
            let cells = shown.iter().map(|role| {
                let (name, colour) = roles[*role];
                swatch_cell(name, colour, derived[*role], cx)
            });
            // A list item is laid out as a root, which takes the width of its
            // content unless told otherwise; the row has to be told the list's
            // width for its cells to wrap in it.
            h_flex()
                .w_full()
                .items_start()
                .pb(Space::S)
                .children(hue.clone().map(|hue| {
                    // The lane every matrix in the gallery labels its rows in.
                    h_flex()
                        .flex_none()
                        .w(layout::HUE_LANE_WIDTH)
                        .pr(Space::M)
                        .h(Space::Xxxl)
                        .child(
                            Text::new(hue)
                                .with_role(TextRole::Caption1Strong)
                                .secondary(),
                        )
                }))
                .child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .flex_wrap()
                        .gap_x(Space::L)
                        .gap_y(Space::S)
                        .children(cells),
                )
                .into_any_element()
        }
    }
}

impl Render for ColourPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let roles = self.roles.clone();
        let derived = self.derived.clone();
        let shown: usize = self.blocks.iter().map(Block::roles).sum();

        let controls = self.render_controls(shown, roles.len(), cx);

        let blocks = self.blocks.clone();
        let rows = list(self.list.clone(), move |index, _, cx| {
            render_block(&blocks[index], index == 0, &roles, &derived, cx)
        })
        .size_full();

        let state = self.list.clone();
        let region = div()
            .id(PAGE_REGION)
            .test_support()
            .role(Role::Region)
            .aria_label(PAGE.label)
            .track_focus(&self.focus)
            .on_key_down(move |event: &KeyDownEvent, window, _| {
                let Some(step) = ScrollStep::for_key(event) else {
                    return;
                };
                let viewport = state.viewport_bounds().size.height;
                match step.distance(viewport, window) {
                    Some(distance) => state.scroll_by(distance),
                    None if step == ScrollStep::Start => state.scroll_to(ListOffset {
                        item_ix: 0,
                        offset_in_item: Pixels::ZERO,
                    }),
                    None => state.scroll_to_end(),
                }
                window.refresh();
            })
            .size_full()
            .child(rows);

        // The page fills its region, and the list scrolls in what the
        // title and the controls leave of it.
        LayoutPage::new(COLOUR_PAGE)
            .title(PAGE.label)
            .description(
                "Filter by token name or show only roles derived from the brand ramp. Each swatch \
                 spans two backgrounds so you can see its opacity.",
            )
            .fill()
            .child(controls)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .map(|body| {
                        if self.blocks.is_empty() {
                            body.child(self.render_empty(cx))
                        } else {
                            body.child(region)
                                .child(Scrollbar::new(&self.list).styles(scrollbar_styles(cx)))
                        }
                    })
                    .children(specimen::region_focus_ring(&self.focus, window, cx)),
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui_fluent_ui::tokens::ColorTokens;

    use super::{Block, GROUPS, blocks, group_of, hue_of};

    fn names() -> Vec<&'static str> {
        ColorTokens::web_light()
            .roles()
            .map(|(name, _)| name)
            .collect()
    }

    fn headings(blocks: &[Block]) -> Vec<(&'static str, usize)> {
        blocks
            .iter()
            .filter_map(|block| match block {
                Block::Heading { title, roles } => Some((*title, *roles)),
                Block::Swatches { .. } => None,
            })
            .collect()
    }

    fn shown(blocks: &[Block]) -> Vec<usize> {
        let mut roles: Vec<usize> = blocks
            .iter()
            .flat_map(|block| match block {
                Block::Heading { .. } => Vec::new(),
                Block::Swatches { roles, .. } => roles.clone(),
            })
            .collect();
        roles.sort_unstable();
        roles
    }

    #[test]
    fn every_role_is_shown_once_under_one_of_fluents_families() {
        let names = names();
        let all = blocks(names.iter().copied(), "", |_| true);

        assert_eq!(shown(&all), (0..names.len()).collect::<Vec<_>>());
        assert_eq!(
            headings(&all),
            [
                ("Neutral foreground", 41),
                ("Neutral background", 45),
                ("Neutral stroke", 25),
                ("Brand", 36),
                ("Compound brand", 9),
                ("Subtle and transparent", 20),
                ("Focus stroke", 2),
                ("Neutral shadow", 6),
                ("Status", 32),
                ("Palette", 150),
            ]
        );
    }

    #[test]
    fn no_published_role_falls_through_to_the_catch_all_family() {
        let other = GROUPS.len() - 1;
        assert_eq!(GROUPS[other].title, "Other");
        for name in names() {
            assert_ne!(group_of(name), other, "{name}");
        }
        assert_eq!(group_of("colorSomethingNew"), other);
    }

    #[test]
    fn a_shared_colour_is_one_row_per_hue() {
        let all = blocks(names(), "colorPalette", |_| true);
        let hues: Vec<(String, usize)> = all
            .iter()
            .filter_map(|block| match block {
                Block::Swatches {
                    hue: Some(hue),
                    roles,
                } => Some((hue.to_string(), roles.len())),
                _ => None,
            })
            .collect();

        assert_eq!(hues[0], ("Red".to_string(), 10));
        assert!(hues.contains(&("Dark orange".to_string(), 9)));
        assert!(hues.contains(&("Light teal".to_string(), 3)));
        let mut names: Vec<&String> = hues.iter().map(|(hue, _)| hue).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), hues.len(), "a hue is split over two rows");
    }

    #[test]
    fn a_hue_ends_where_its_role_begins() {
        let palette = &GROUPS[group_of("colorPaletteRedBackground1")];
        assert_eq!(hue_of("colorPaletteRedBackground1", palette), "Red");
        assert_eq!(
            hue_of("colorPaletteDarkOrangeBorderActive", palette),
            "Dark orange"
        );
        let status = &GROUPS[group_of("colorStatusSuccessForeground1")];
        assert_eq!(hue_of("colorStatusSuccessForeground1", status), "Success");
        assert_eq!(
            hue_of("colorStatusDangerBackground3Hover", status),
            "Danger"
        );
    }

    #[test]
    fn the_filter_matches_any_part_of_a_name_in_any_case() {
        let names = names();
        let stroke = blocks(names.iter().copied(), "  STROKEfocus ", |_| true);
        assert_eq!(headings(&stroke), [("Focus stroke", 2)]);

        let hover = blocks(names.iter().copied(), "hover", |_| true);
        assert!(
            shown(&hover)
                .iter()
                .all(|role| names[*role].contains("Hover"))
        );
        assert!(!shown(&hover).is_empty());

        assert!(blocks(names.iter().copied(), "no such role", |_| true).is_empty());
    }

    #[test]
    fn a_family_with_nothing_to_show_has_no_heading() {
        let names = names();
        let brand = blocks(names.iter().copied(), "", |role| {
            names[role].starts_with("colorBrand")
        });
        assert_eq!(headings(&brand), [("Brand", 36)]);
    }
}
