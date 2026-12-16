//! Register pages here so navigation, search and the screenshot harness
//! share the same slugs and specimen builders.
//!
//! - For a reference component, declare `pub static PAGE: Page` in `<id>.rs`
//!   and add its id to `registry.rs`. Put runnable examples in [`crate::examples`]
//!   so the gallery can display their source.
//! - Add token pages to `foundations/` and [`FOUNDATIONS`] in reading order.
//! - Register themed GPUI Kit pages in [`upstream::PAGES`]. They can supply
//!   picture cases without a React reference.
//! - Register desktop controls in [`desktop::PAGES`] and define their cases
//!   locally. See the desktop page instructions in `docs/approved-images.md`.

pub mod desktop;
pub mod foundations;
pub mod home;
mod stickers;
pub mod upstream;

use gpui_fluent_ui::base::TestSupportExt as _;
use gpui_fluent_ui::component::layout::Space;
use gpui_fluent_ui::{
    AnyElement, AnyView, App, Hsla, InteractiveElement as _, IntoElement, ParentElement as _,
    Pixels, Size, Styled as _, Window, div,
};

use crate::case::Case;

/// Wait for layout to register the isolated specimen's tab stops before
/// moving focus. Use this only when the target is the first tab stop.
fn focus_first_tab_stop(window: &mut Window) {
    window.on_next_frame(|window, cx| window.focus_next(cx));
}

/// Match the padding included in reference crops of filled fields.
pub const SURFACE_PADDING: Pixels = Space::S.pixels();

/// Place a filled-lighter field on `colorNeutralBackground3` so its
/// Background 1 fill remains visible. Attach the case id to the inner box
/// to exclude surface padding from control measurements.
pub fn on_surface(case: &Case, control: impl IntoElement, surface: Hsla) -> AnyElement {
    div()
        .flex()
        .flex_none()
        .p(SURFACE_PADDING)
        .bg(surface)
        .child(
            div()
                .id(case.element_id())
                .test_support()
                .flex()
                .flex_none()
                .child(control),
        )
        .into_any_element()
}

/// Declares the module of every registered component page and lists the
/// pages.
macro_rules! pages {
    ($($id:ident),* $(,)?) => {
        $(pub mod $id;)*

        /// Every component page: the pages that carry the case table, in the
        /// order of `registry.rs`. [`navigation`] is the order they are shown
        /// in.
        pub const ALL: &[&Page] = &[$(&$id::PAGE),*];
    };
}

include!("registry.rs");

/// One page of the gallery.
pub struct Page {
    /// The first segment of every case name on the page, the page's name on
    /// the command line, and the component's id in `reference/`.
    pub slug: &'static str,
    /// The navigation label: the component's name, or the foundation's.
    pub label: &'static str,
    /// The group of the navigation the page is listed under.
    pub group: Group,
    /// Reference cases in published order, followed by native variants.
    /// Desktop pages supply their own cases and foundations pages have none.
    pub cases: fn() -> Vec<Case>,
    /// Builds the view that shows every specimen. The view owns whatever the
    /// specimens retain — input states, dialog handles.
    pub open: fn(&mut Window, &mut App) -> AnyView,
    /// Builds a view of one case's specimen and nothing else, or `None` if
    /// the case is not one of this page's.
    ///
    /// Every case has one, hover and pressed included. The specimen is built
    /// with the values its case names — its appearance, its size, disabled,
    /// readonly, checked — and without the states that come from input: the
    /// caller hovers it, presses it or tabs to it. A region of the dialog
    /// gives the whole open dialog, which is the frame the region is part of.
    pub specimen: fn(&Case, &mut Window, &mut App) -> Option<AnyView>,
    /// Builds the same view for `--case`: focused if the case is a focus
    /// case, with the way its window should be sized. `None` if the case is
    /// not one a real window can show; see [`Case::support`].
    pub isolate: fn(&Case, &mut Window, &mut App) -> Option<Isolation>,
}

impl Page {
    /// Cases with a React counterpart, for a reference component page.
    /// Native variants still participate in the approved-image suite.
    pub fn reference_cases(&self) -> impl Iterator<Item = Case> {
        (self.cases)()
            .into_iter()
            .filter(|case| !case.is_picture_only())
    }

    /// A page of tokens. The reference page publishes controls, so a
    /// foundation has no case and nothing to render alone.
    pub const fn foundation(
        slug: &'static str,
        label: &'static str,
        open: fn(&mut Window, &mut App) -> AnyView,
    ) -> Self {
        Self {
            slug,
            label,
            group: Group::Foundations,
            cases: Vec::new,
            open,
            specimen: |_, _, _| None,
            isolate: |_, _, _| None,
        }
    }

    /// A page of a component restyled from upstream. Pages that supply
    /// their own picture cases can also set `cases` and `specimen`.
    pub const fn upstream(
        slug: &'static str,
        label: &'static str,
        open: fn(&mut Window, &mut App) -> AnyView,
    ) -> Self {
        Self {
            slug,
            label,
            group: Group::Upstream,
            cases: Vec::new,
            open,
            specimen: |_, _, _| None,
            isolate: |_, _, _| None,
        }
    }

    /// A page of the desktop application tier. Fluent UI React has no such
    /// component, so the page declares its own cases, named as a reference
    /// case is (`<slug>/<part>/<state>`), and builds a specimen of each as a
    /// component page does. The approved-image suite pictures them; nothing
    /// compares them with a reference.
    pub const fn desktop(
        slug: &'static str,
        label: &'static str,
        cases: fn() -> Vec<Case>,
        open: fn(&mut Window, &mut App) -> AnyView,
        specimen: fn(&Case, &mut Window, &mut App) -> Option<AnyView>,
        isolate: fn(&Case, &mut Window, &mut App) -> Option<Isolation>,
    ) -> Self {
        Self {
            slug,
            label,
            group: Group::Desktop,
            cases,
            open,
            specimen,
            isolate,
        }
    }
}

/// Navigation sections group pages by purpose. Home has its own row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Group {
    Home,
    Foundations,
    Actions,
    Inputs,
    Navigation,
    Overlays,
    Content,
    Feedback,
    Upstream,
    Desktop,
}

impl Group {
    /// Every group of the navigation, in its order.
    pub const ALL: [Group; 9] = [
        Group::Foundations,
        Group::Actions,
        Group::Inputs,
        Group::Navigation,
        Group::Overlays,
        Group::Content,
        Group::Feedback,
        Group::Upstream,
        Group::Desktop,
    ];

    /// The group's heading in the navigation.
    pub fn label(self) -> &'static str {
        match self {
            Group::Home => "Home",
            Group::Foundations => "Foundations",
            Group::Actions => "Actions",
            Group::Inputs => "Inputs",
            Group::Navigation => "Navigation",
            Group::Overlays => "Overlays",
            Group::Content => "Content",
            Group::Feedback => "Feedback",
            Group::Upstream => "Data and workspace",
            Group::Desktop => "Desktop application",
        }
    }
}

/// One specimen on its own, for a screenshot.
pub struct Isolation {
    /// The specimen. It owns the state the specimen retains.
    pub view: AnyView,
    /// How the window is sized around it.
    pub frame: Frame,
    /// Whether the specimen was focused and needs the window to treat its last
    /// input as a key, so the focus indicator shows.
    pub keyboard_focus: bool,
}

/// How an isolated specimen's window is sized.
pub enum Frame {
    /// The window shrinks to the specimen plus a fixed padding.
    Fit,
    /// The specimen is the whole viewport at this size, for a modal surface
    /// that is laid out against the window.
    Viewport(Size<Pixels>),
}

/// Every foundations page, in navigation order: the order Fluent 2 lists the
/// topics of its design language in, with the brand ramp beside the colours
/// it is the source of.
pub const FOUNDATIONS: &[&Page] = &[
    &foundations::colour::PAGE,
    &foundations::brand_ramp::PAGE,
    &foundations::elevation::PAGE,
    &foundations::icons::PAGE,
    &foundations::layout::PAGE,
    &foundations::material::PAGE,
    &foundations::motion::PAGE,
    &foundations::shape::PAGE,
    &foundations::typography::PAGE,
];

/// One labelled group of the navigation.
pub struct Section {
    pub label: &'static str,
    pub pages: Vec<&'static Page>,
}

/// List nonempty sections in the order used by the sidebar.
pub fn navigation() -> Vec<Section> {
    Group::ALL
        .into_iter()
        .filter_map(|group| {
            let pages = pages_of(group);
            (!pages.is_empty()).then(|| Section {
                label: group.label(),
                pages,
            })
        })
        .collect()
}

/// Preserve the reading order of foundations and sort components by label.
/// Home is a standalone destination outside the grouped navigation.
pub fn pages_of(group: Group) -> Vec<&'static Page> {
    let mut pages = match group {
        Group::Home => return Vec::new(),
        Group::Foundations => return FOUNDATIONS.to_vec(),
        Group::Upstream => upstream::PAGES.to_vec(),
        Group::Desktop => desktop::PAGES.to_vec(),
        _ => ALL
            .iter()
            .copied()
            .filter(|page| page.group == group)
            .collect(),
    };
    pages.sort_unstable_by_key(|page| page.label);
    pages
}

/// Every page the window can show, in navigation order: Home, then the
/// groups.
pub fn destinations() -> impl Iterator<Item = &'static Page> {
    std::iter::once(home()).chain(navigation().into_iter().flat_map(|section| section.pages))
}

/// The page the gallery opens on when it is not told which.
pub fn home() -> &'static Page {
    &home::PAGE
}

/// The page named `slug`.
pub fn page(slug: &str) -> Option<&'static Page> {
    destinations().find(|page| page.slug == slug)
}

/// Every case of every component page: the gallery's side of the
/// reference's case lists, `reference/CASES.md` and
/// `reference/cases/<id>.md`. A desktop page's cases are not among them:
/// see [`pictured`].
pub fn all_cases() -> Vec<Case> {
    ALL.iter().flat_map(|page| page.reference_cases()).collect()
}

/// The component and desktop pages, plus upstream pages that supply their
/// own picture cases. Supported cases can also be drawn with `--case`.
pub fn pictured() -> impl Iterator<Item = &'static Page> {
    ALL.iter().chain(desktop::PAGES).copied().chain(
        upstream::PAGES
            .iter()
            .copied()
            .filter(|page| !(page.cases)().is_empty()),
    )
}

/// The case named `name` and the page it belongs to.
pub fn find_case(name: &str) -> Option<(&'static Page, Case)> {
    // A case's first segment is its page's slug, so one page is searched.
    let slug = name.split('/').next()?;
    let page = pictured().find(|page| page.slug == slug)?;
    (page.cases)()
        .into_iter()
        .find(|case| case.name().as_ref() == name)
        .map(|case| (page, case))
}

/// How many of `cases` `--case` renders alone.
pub fn supported_count(cases: &[Case]) -> usize {
    cases.iter().filter(|case| case.is_supported()).count()
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use fluent_snapshot::reference::{self, Tier};

    use super::{
        ALL, FOUNDATIONS, Group, all_cases, desktop, destinations, find_case, home, navigation,
        page, pages_of, pictured, upstream,
    };
    use crate::case::{State, Support};

    /// The names in the fenced blocks of one of the reference's case lists.
    fn listed(path: &str) -> Vec<String> {
        let path = reference::root().join(path);
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("{} is not readable: {error}", path.display()));
        let mut names = Vec::new();
        let mut fenced = false;
        for line in text.lines() {
            if line.starts_with("```") {
                fenced = !fenced;
            } else if fenced && !line.trim().is_empty() {
                names.push(line.trim().to_string());
            }
        }
        names
    }

    /// The canonical names of one component, in the reference's order.
    ///
    /// A Core or Advanced component has a list of its own,
    /// `reference/cases/<id>.md`.
    /// The four Phase 0 components share `reference/CASES.md`, one fenced
    /// block each, and every name starts with its component's id.
    fn reference_cases(slug: &str) -> Vec<String> {
        let component = reference::component(slug)
            .unwrap_or_else(|| panic!("`{slug}` is not in reference/manifests/index.json"));
        let prefix = format!("{slug}/");
        let names: Vec<String> = listed(component.cases_path())
            .into_iter()
            .filter(|name| component.tier() != Tier::Phase0 || name.starts_with(&prefix))
            .collect();
        assert_eq!(
            names.len(),
            component.case_count(),
            "{} lists a different number of `{slug}` cases than the index records",
            component.cases_path()
        );
        names
    }

    #[test]
    fn every_page_is_a_component_of_the_reference() {
        for page in ALL {
            assert!(
                reference::component(page.slug).is_some(),
                "`{}` is not a component id of reference/manifests/index.json",
                page.slug
            );
            assert_ne!(page.group, Group::Foundations, "{}", page.slug);
            assert_ne!(page.group, Group::Upstream, "{}", page.slug);
            assert_ne!(page.group, Group::Desktop, "{}", page.slug);
        }
    }

    #[test]
    fn every_page_carries_its_components_case_list_in_the_reference_order() {
        for page in ALL {
            let gallery: Vec<String> = page
                .reference_cases()
                .map(|case| case.name().to_string())
                .collect();
            let reference = reference_cases(page.slug);
            // Compared name by name first: the first name that differs says
            // more than two lists of hundreds.
            for (index, (ours, theirs)) in gallery.iter().zip(&reference).enumerate() {
                assert_eq!(
                    ours, theirs,
                    "case {index} of the `{}` page is not the reference's",
                    page.slug
                );
            }
            assert_eq!(
                gallery.len(),
                reference.len(),
                "the `{}` page has a different number of cases than the reference",
                page.slug
            );
        }
    }

    #[test]
    fn the_phase_0_pages_carry_all_of_cases_md() {
        let reference = listed("CASES.md");
        assert_eq!(reference.len(), 546, "CASES.md changed its case count");
        let gallery: HashSet<String> = all_cases()
            .iter()
            .map(|case| case.name().to_string())
            .collect();
        for name in &reference {
            assert!(gallery.contains(name), "{name}");
        }
    }

    #[test]
    fn the_case_list_and_the_manifest_of_a_page_name_the_same_cases() {
        for page in ALL {
            let component = reference::component(page.slug).expect("a reference component");
            let manifest: Vec<String> = component
                .case_names()
                .into_iter()
                .map(str::to_string)
                .collect();
            assert_eq!(reference_cases(page.slug), manifest, "{}", page.slug);
        }
    }

    #[test]
    fn every_destination_has_its_own_slug_and_label_and_is_found_by_its_slug() {
        let slugs: HashSet<&str> = destinations().map(|page| page.slug).collect();
        // Home, and every page of the navigation.
        assert_eq!(
            slugs.len(),
            1 + ALL.len() + FOUNDATIONS.len() + upstream::PAGES.len() + desktop::PAGES.len()
        );
        assert!(std::ptr::eq(
            destinations().next().expect("the gallery has pages"),
            home()
        ));
        let labels: HashSet<&str> = destinations().map(|page| page.label).collect();
        assert_eq!(labels.len(), slugs.len());
        for destination in destinations() {
            let found = page(destination.slug).expect("a destination is found by its slug");
            assert!(std::ptr::eq(found, destination), "{}", destination.slug);
        }
        assert!(page("no-such-page").is_none());
    }

    #[test]
    fn the_navigation_lists_every_page_once_under_its_group() {
        let sections = navigation();
        assert_eq!(sections[0].label, Group::Foundations.label());
        let listed: usize = sections.iter().map(|section| section.pages.len()).sum();
        assert_eq!(
            listed,
            ALL.len() + FOUNDATIONS.len() + upstream::PAGES.len() + desktop::PAGES.len()
        );
        for section in &sections {
            assert!(!section.pages.is_empty(), "{}", section.label);
            for page in &section.pages {
                assert_eq!(page.group.label(), section.label, "{}", page.slug);
            }
        }
        for section in sections.iter().skip(1) {
            let labels: Vec<&str> = section.pages.iter().map(|page| page.label).collect();
            let mut sorted = labels.clone();
            sorted.sort_unstable();
            assert_eq!(labels, sorted, "{}", section.label);
        }
    }

    #[test]
    fn home_is_above_the_groups_and_every_group_has_pages() {
        assert_eq!(home().group, Group::Home);
        assert!((home().cases)().is_empty());
        assert!(!Group::ALL.contains(&Group::Home));
        assert!(pages_of(Group::Home).is_empty());
        for section in navigation() {
            assert!(!section.pages.iter().any(|page| std::ptr::eq(*page, home())));
        }
        for group in Group::ALL {
            assert!(!pages_of(group).is_empty(), "{group:?}");
        }
    }

    #[test]
    fn a_foundations_page_publishes_no_case() {
        for foundation in FOUNDATIONS {
            assert!((foundation.cases)().is_empty(), "{}", foundation.slug);
        }
    }

    #[test]
    fn a_page_restyled_from_upstream_is_not_in_the_reference() {
        for page in upstream::PAGES {
            assert_eq!(page.group, Group::Upstream, "{}", page.slug);
            assert!(
                reference::component(page.slug).is_none(),
                "`{}` has reference cases: register it in `registry.rs` instead",
                page.slug
            );
        }
    }

    #[test]
    fn a_desktop_page_names_its_own_cases_and_is_not_in_the_reference() {
        assert!(!desktop::PAGES.is_empty());
        for page in desktop::PAGES {
            let slug = page.slug;
            assert_eq!(page.group, Group::Desktop, "{slug}");
            assert!(
                reference::component(slug).is_none(),
                "`{slug}` is in reference/manifests/index.json: register it in `registry.rs` \
                 as a component page instead"
            );
            assert!(
                ALL.iter().all(|other| other.slug != slug),
                "`{slug}` is a component page too"
            );
            let cases = (page.cases)();
            assert!(!cases.is_empty(), "the `{slug}` page has no case");
            let prefix = format!("{slug}/");
            let mut names = HashSet::new();
            for case in &cases {
                let name = case.name();
                assert!(
                    name.starts_with(&prefix),
                    "`{name}` does not start with `{prefix}`"
                );
                assert!(
                    name.split('/').all(|segment| !segment.is_empty()),
                    "`{name}` has an empty segment"
                );
                assert!(names.insert(name.clone()), "`{name}` is listed twice");
            }
        }
    }

    #[test]
    fn every_case_name_is_unique() {
        let cases = all_cases();
        let names: HashSet<_> = cases.iter().map(|case| case.name().clone()).collect();
        assert_eq!(names.len(), cases.len());
    }

    #[test]
    fn every_case_parses_back_from_its_name_to_its_own_page() {
        for case in pictured().flat_map(|page| (page.cases)()) {
            let (page, found) = find_case(case.name()).expect("a listed case is found by name");
            assert_eq!(found, case);
            assert_eq!(Some(page.slug), case.name().split('/').next());
        }
        assert!(find_case("button/primary/medium").is_none());
        assert!(find_case("button/primary/medium/rest/").is_none());
        assert!(find_case("").is_none());
    }

    /// A case says what it is with its typed state and its support, never
    /// with the spelling of its name: a name's last segment may be a state
    /// (`rest`), a state of one part (`increment-hover`), a value (`open`,
    /// `at-max`), a size (`16`) or a preset (`caption-1`).
    #[test]
    fn a_case_the_pointer_makes_has_no_isolated_render_and_says_why() {
        for case in pictured().flat_map(|page| (page.cases)()) {
            let name = case.name();
            if matches!(case.state(), State::Hover | State::Pressed) {
                assert!(!case.is_supported(), "{name}");
            }
            if let Support::Unsupported(reason) = case.support() {
                assert!(!reason.is_empty(), "{name}");
            }
        }
    }

    #[test]
    fn the_phase_0_split_of_supported_and_unsupported_cases_is_the_documented_one() {
        // Hover and pressed belong to the pointer, and a part of the open
        // dialog is not a window of its own.
        for (slug, supported, unsupported) in [
            ("button", 198, 128),
            ("input", 87, 20),
            ("checkbox", 57, 30),
            ("dialog", 4, 22),
        ] {
            let cases = (page(slug).expect("a Phase 0 page").cases)();
            let found = super::supported_count(&cases);
            assert_eq!(
                (found, cases.len() - found),
                (supported, unsupported),
                "{slug}"
            );
        }
        for case in all_cases() {
            let name = case.name();
            let phase_0 = ["button/", "input/", "checkbox/", "dialog/"]
                .iter()
                .any(|prefix| name.starts_with(prefix));
            if !phase_0 {
                continue;
            }
            let pointer = matches!(case.state(), State::Hover | State::Pressed);
            // Each modal's frame is its backdrop, or its surface where the
            // reference records no backdrop.
            let frame = name.ends_with("/backdrop")
                || (name.starts_with("dialog/actions-") && name.ends_with("/surface"));
            let dialog_part = name.starts_with("dialog/") && !frame;
            assert_eq!(case.is_supported(), !pointer && !dialog_part, "{name}");
        }
    }
}
