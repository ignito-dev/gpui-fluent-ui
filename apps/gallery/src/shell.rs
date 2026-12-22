//! Gallery window with a responsive [`AppFrame`].
//!
//! Keep the render order aligned with keyboard navigation. The title bar
//! comes first, followed by independently scrolling navigation and content.
//! The frame moves navigation into a drawer below `INLINE_NAVIGATION_FROM`.

use std::cell::Cell;
use std::collections::HashMap;

use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::base::animation::{EffectTransition, cubic_bezier};
use gpui_fluent_ui::base::input::{InputEvent, InputState};
use gpui_fluent_ui::base::{Scrollbar, ScrollbarMode, TestSupportExt as _, h_flex};
use gpui_fluent_ui::component::layout::{
    AppFrame, NavigationToggle, SizeClass, Space, is_navigation_folded, is_navigation_shown,
    reveal_navigation, show_navigation,
};
use gpui_fluent_ui::component::virtual_list::scrollbar_styles;
use gpui_fluent_ui::component::{
    Button, Icon, Menu, MenuItem, Nav, NavCategory, NavItem, NavSubItem, SearchBox, Sizable as _,
    SurfacePlacement, Text, TextRole, TitleBar, Toaster, ToasterState, Tooltip,
    TooltipRelationship,
};
use gpui_fluent_ui::theme::{ActiveFluentTheme as _, FluentAppearance, FluentTheme};
use gpui_fluent_ui::{
    AnyElement, App, AppContext as _, Bounds, Context, ElementId, Entity, FocusHandle,
    Focusable as _, Global, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement,
    Pixels, Render, Role, ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled,
    Subscription, Window, div, point, prelude::FluentBuilder as _,
};
use gpui_kit::{Element, Empty, GlobalElementId, InspectorElementId, LayoutId, accesskit};

use crate::brand::{APPEARANCES, Brand};
use crate::layout;
use crate::material;
use crate::pages::{self, Group, Page};

/// Scroll container for both grouped navigation and search results.
pub const NAVIGATION_REGION: &str = "navigation";

/// Reuse the frame's selector for the navigation toggle.
pub use gpui_fluent_ui::component::layout::part::NAVIGATION_TOGGLE;

/// The element id of the search field's wrapper in the title bar.
pub const SEARCH: &str = "search";

/// Theme menu items use `theme/<slug>` with the CLI appearance slug.
pub const THEME_BUTTON: &str = "theme";
pub const THEME_MENU: &str = "theme-menu";

/// Brand menu items use `brand/<slug>`.
pub const BRAND_BUTTON: &str = "brand";
pub const BRAND_MENU: &str = "brand-menu";

/// Explain why the brand selector is disabled in high contrast.
const HIGH_CONTRAST_BRAND: &str = "High contrast takes its colours from the system";

/// Visible empty state for a search with no matches.
pub const SEARCH_EMPTY: &str = "search-empty";

/// The polite live-region status node announcing search result counts and
/// empty-state feedback.
pub const SEARCH_STATUS: &str = "search-status";

/// Brand label when high contrast overrides the ramp.
const NO_BRAND: &str = "None";

/// Window name for the title bar, operating system and screen readers.
pub const WINDOW_TITLE: &str = "Fluent 2 gallery";

/// At 1024px the 260px navigation rail leaves a 764px page. Use a drawer
/// below this breakpoint to preserve the full content width.
const INLINE_NAVIGATION_FROM: SizeClass = SizeClass::XLarge;

/// Consume a page request through a shared borrow. Calling `global_mut`
/// in the global observer would notify that same observer indefinitely.
#[derive(Default)]
struct PageRequest(Cell<Option<&'static Page>>);

impl Global for PageRequest {}

/// Open a page and reveal its navigation entry from outside the shell.
pub fn open_page(page: &'static Page, cx: &mut App) {
    cx.set_global(PageRequest(Cell::new(Some(page))));
}

/// Window state. Read appearance directly from the active [`FluentTheme`].
pub struct Gallery {
    current: &'static Page,
    /// Cache views to preserve scroll positions and interactive examples.
    opened: HashMap<&'static str, gpui_fluent_ui::AnyView>,
    brand: Brand,
    navigation: ScrollHandle,
    search: Entity<InputState>,
    /// Anchor for moving focus from the search field to the first result.
    search_results_focus: FocusHandle,
    /// Trimmed lowercase query. An empty query restores grouped navigation.
    query: SharedString,
    /// Close the drawer on clear only if search opened it.
    search_showed_navigation: bool,
    open_groups: Vec<SharedString>,
    /// Give each page transition a fresh animation key, including revisits.
    arrivals: usize,
    toasts: Entity<ToasterState>,
    _subscriptions: Vec<Subscription>,
    #[cfg(feature = "bench-hooks")]
    bench_hook_armed: bool,
    #[cfg(feature = "bench-hooks")]
    bench_visit_index: Option<usize>,
}

impl Gallery {
    pub fn new(
        page: &'static Page,
        brand: Brand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search pages"));
        let search_results_focus = cx.focus_handle();
        let subscriptions = vec![
            cx.subscribe_in(&search, window, Self::handle_search),
            cx.observe_global_in::<FluentTheme>(window, |_, window, cx| {
                material::sync_backdrop(window, cx);
            }),
            cx.observe_global_in::<PageRequest>(window, |gallery, window, cx| {
                if let Some(page) = cx.global::<PageRequest>().0.take() {
                    gallery.show_page(page, window, cx);
                }
            }),
        ];
        window.set_window_title(WINDOW_TITLE);

        let mut gallery = Self {
            current: page,
            opened: HashMap::new(),
            brand,
            navigation: ScrollHandle::new(),
            search,
            search_results_focus,
            query: SharedString::default(),
            search_showed_navigation: false,
            open_groups: Group::ALL
                .iter()
                .map(|group| SharedString::from(group.label()))
                .collect(),
            arrivals: 0,
            toasts: cx.new(ToasterState::new),
            _subscriptions: subscriptions,
            #[cfg(feature = "bench-hooks")]
            bench_hook_armed: false,
            #[cfg(feature = "bench-hooks")]
            bench_visit_index: None,
        };
        gallery.show_page(page, window, cx);
        gallery
    }

    fn show_page(&mut self, page: &'static Page, window: &mut Window, cx: &mut Context<Self>) {
        self.opened
            .entry(page.slug)
            .or_insert_with(|| (page.open)(window, cx));
        if !std::ptr::eq(self.current, page) || self.arrivals == 0 {
            self.arrivals += 1;
        }
        self.current = page;
        self.search_showed_navigation = false;
        // Selecting a page dismisses the drawer but leaves inline navigation open.
        if is_navigation_folded(window, cx) {
            show_navigation(false, window, cx);
        }
        // Expand the destination group even for links from the home page.
        if page.group != Group::Home {
            let group = SharedString::from(page.group.label());
            if !self.open_groups.contains(&group) {
                self.open_groups.push(group);
            }
        }
        cx.notify();
    }

    fn dismiss_search_drawer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.search_showed_navigation) && is_navigation_folded(window, cx) {
            show_navigation(false, window, cx);
        }
    }

    fn clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.query.is_empty() || !self.search.read(cx).value().is_empty() {
            self.search
                .update(cx, |search, cx| search.set_value("", window, cx));
            self.query = SharedString::default();
        }
    }

    /// Restore grouped navigation before scrolling to the selected result.
    fn open_search_match(
        &mut self,
        page: &'static Page,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.clear_search(window, cx);
        self.show_page(page, window, cx);
    }

    fn show_brand(&mut self, brand: Brand, cx: &mut Context<Self>) {
        if cx.fluent().appearance.is_high_contrast() {
            return;
        }
        self.brand = brand;
        FluentTheme::change_brand(brand.ramp(), cx);
        cx.notify();
    }

    fn handle_search(
        &mut self,
        search: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::Change => {
                let query = search.read(cx).value().trim().to_lowercase();
                if query != self.query.as_ref() {
                    self.query = query.into();
                    // Start each filtered list at its first match.
                    self.navigation
                        .set_offset(point(Pixels::ZERO, Pixels::ZERO));
                    if self.query.is_empty() {
                        self.dismiss_search_drawer(window, cx);
                    } else if !is_navigation_shown(window, cx) {
                        // Reveal results without moving focus away from the input.
                        self.search_showed_navigation = true;
                        reveal_navigation(window, cx);
                    }
                    cx.notify();
                }
            }
            // Enter opens the first match and ends the search.
            InputEvent::PressEnter { .. } => {
                let first = matching_pages(&self.query).next();
                if let Some(page) = first {
                    self.open_search_match(page, window, cx);
                }
            }
            InputEvent::Focus | InputEvent::Blur => {}
        }
    }

    fn render_title_bar(&self, window: &Window, cx: &mut Context<Self>) -> TitleBar {
        // Hide menu labels at the same breakpoint as the navigation rail.
        let named =
            TitleBar::content_bounds(window).size.width >= INLINE_NAVIGATION_FROM.min_width();

        TitleBar::new()
            .tall()
            .child(NavigationToggle::new())
            // The window already announces its title to screen readers.
            .child(
                Text::new(WINDOW_TITLE)
                    .presentational(true)
                    .with_role(TextRole::Body1Strong)
                    .flex_none(),
            )
            .child(div().flex_1())
            .child(
                div()
                    .id(SEARCH)
                    .test_support()
                    .flex_shrink_1()
                    .min_w(layout::SEARCH_LEAST_WIDTH)
                    .w(layout::SEARCH_WIDTH)
                    .capture_key_down(cx.listener(|gallery, event: &KeyDownEvent, window, cx| {
                        if !event.keystroke.modifiers.modified()
                            && event.keystroke.key == "down"
                            && matching_pages(&gallery.query).next().is_some()
                        {
                            gallery.search_results_focus.focus(window, cx);
                            window.focus_next(cx);
                            cx.stop_propagation();
                        }
                    }))
                    .child(
                        SearchBox::new(&self.search)
                            .accessibility_label("Search pages")
                            .clear_label("Clear search")
                            .w_full(),
                    ),
            )
            .child(div().flex_1())
            .child(
                h_flex()
                    .flex_none()
                    .gap(Space::Xxs)
                    .mr(Space::S)
                    .child(self.render_theme_menu(named, cx))
                    .child(self.render_brand_menu(named, cx)),
            )
    }

    fn render_theme_menu(&self, named: bool, cx: &mut Context<Self>) -> Menu {
        let active = cx.fluent().appearance;
        let label = appearance_label(active);
        let name = format!("Theme: {label}");
        let button = Button::new(THEME_BUTTON)
            .subtle()
            .menu_button()
            .icon(theme_icon(active))
            .accessibility_label(name.clone())
            // Reserve the widest label to keep the search field stationary.
            .when(named, |button| {
                button
                    .label(label)
                    .label_room(APPEARANCES.iter().map(|(_, _, label)| *label))
            });
        let items = APPEARANCES.iter().map(|&(appearance, slug, label)| {
            MenuItem::new(format!("theme/{slug}"), label)
                .icon(theme_icon(appearance))
                .radio(active == appearance)
                .on_click(move |_, _, cx| FluentTheme::change(appearance, cx))
        });
        let menu = Menu::new(THEME_MENU).entries(items);
        // Provide a tooltip when the visible label is hidden.
        if named {
            menu.trigger(button)
        } else {
            menu.trigger_with_tooltip(button, title_bar_tip("theme-tip", name))
        }
    }

    /// Keep the selected ramp while high contrast uses system colours.
    /// Leave the disabled trigger focusable so its explanation is available.
    fn render_brand_menu(&self, named: bool, cx: &mut Context<Self>) -> Menu {
        let theme = cx.fluent();
        let applies = !theme.appearance.is_high_contrast();
        let brand = self.brand;
        let name = if applies {
            format!("Brand colour: {}", brand.label())
        } else {
            "Brand colour: none in high contrast".to_owned()
        };
        // An empty ring indicates that no brand colour applies.
        let dot = div()
            .size(theme.spacing.horizontal.m)
            .rounded(theme.radius.circular)
            .map(|dot| {
                if applies {
                    dot.bg(brand.ramp().slot_80)
                } else {
                    dot.border(theme.stroke.thin)
                        .border_color(theme.colors.neutral_foreground_disabled)
                }
            });
        let button = Button::new(BRAND_BUTTON)
            .subtle()
            .menu_button()
            .icon_element(dot)
            .accessibility_label(name.clone())
            .when(named, |button| {
                button
                    .label(if applies { brand.label() } else { NO_BRAND })
                    .label_room(
                        Brand::ALL
                            .iter()
                            .map(|brand| brand.label())
                            .chain([NO_BRAND]),
                    )
            })
            .when(!applies, |button| {
                button
                    .disabled_focusable(true)
                    .accessibility_description(HIGH_CONTRAST_BRAND)
            });
        let items = Brand::ALL.iter().map(|&choice| {
            MenuItem::new(format!("brand/{}", choice.slug()), choice.label())
                .icon(Icon::new(IconName::CircleFilled).with_color(choice.ramp().slot_80))
                .radio(brand == choice)
                .on_click(cx.listener(move |gallery, _, _, cx| gallery.show_brand(choice, cx)))
        });
        let menu = Menu::new(BRAND_MENU).entries(items);
        let tip = if applies {
            name
        } else {
            HIGH_CONTRAST_BRAND.to_owned()
        };
        menu.trigger_with_tooltip(button, title_bar_tip("brand-tip", tip))
    }

    fn render_nav(&self, cx: &mut Context<Self>) -> AnyElement {
        if !self.query.is_empty() {
            return self.render_search_results(cx);
        }
        let on_select = cx.listener(|gallery, value: &SharedString, window, cx| {
            if let Some(page) = pages::page(value) {
                gallery.show_page(page, window, cx);
            }
        });

        let sections = pages::navigation();
        let mut nav = Nav::new("pages")
            .small()
            .reveal_focused(&self.navigation)
            .reveal_selected(&self.navigation)
            .accessibility_label("Pages")
            .selected_value(self.current.slug)
            .open_categories(self.open_groups.iter().cloned())
            .on_select(on_select)
            .on_open_categories_change(cx.listener(|gallery, open: &[SharedString], _, cx| {
                gallery.open_groups = open.to_vec();
                cx.notify();
            }));
        if let Some(home) = home_row(&sections) {
            nav = nav.entry(
                NavItem::new(home.slug, home.label)
                    .icon(IconName::Home)
                    .selected_icon(IconName::HomeFilled)
                    .with_id(format!("page/{}", home.slug)),
            );
        }
        for section in sections {
            let Some(group) = section.pages.first().map(|page| page.group) else {
                continue;
            };
            nav = nav.entry(
                NavCategory::new(section.label, section.label)
                    .icon(group_icon(group))
                    .items(section.pages.into_iter().map(|page| {
                        NavSubItem::new(page.slug, page.label)
                            .with_id(format!("page/{}", page.slug))
                    })),
            );
        }
        nav.into_any_element()
    }

    fn render_search_results(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.fluent();
        let matches: Vec<_> = matching_pages(&self.query).collect();
        if matches.is_empty() {
            let message: SharedString = format!(
                "No page matches \u{201c}{}\u{201d}.",
                self.search.read(cx).value().trim()
            )
            .into();
            // Only the live status should announce the empty state.
            return div()
                .px(theme.spacing.horizontal.m_nudge)
                .py(theme.spacing.vertical.s)
                .child(SearchStatus(message.clone()))
                .child(
                    Text::new(message)
                        .presentational(true)
                        .with_id(SEARCH_EMPTY)
                        .with_role(TextRole::Body1)
                        .secondary(),
                )
                .into_any_element();
        }
        let status: SharedString = if matches.len() == 1 {
            "1 matching page".into()
        } else {
            format!("{} matching pages", matches.len()).into()
        };
        let on_search_select = cx.listener(|gallery, value: &SharedString, window, cx| {
            if let Some(page) = pages::page(value) {
                gallery.open_search_match(page, window, cx);
            }
        });
        div()
            .track_focus(&self.search_results_focus)
            .tab_stop(false)
            .on_key_down(cx.listener(Self::handle_result_key))
            .child(SearchStatus(status))
            .child(
                Nav::new("search-results")
                    .small()
                    .reveal_focused(&self.navigation)
                    .accessibility_label("Pages that match the search")
                    .selected_value(self.current.slug)
                    .on_select(on_search_select)
                    .entries(matches.into_iter().map(|page| {
                        NavItem::new(page.slug, page.label)
                            .icon(group_icon(page.group))
                            .with_id(format!("page/{}", page.slug))
                    })),
            )
            .into_any_element()
    }

    /// Keep arrow navigation inside the results, with Up from the first
    /// item returning to the input. Tab still follows normal focus order.
    fn handle_result_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.keystroke.modifiers.modified() {
            return;
        }
        match event.keystroke.key.as_str() {
            "down" => {
                window.focus_next(cx);
                if !self.search_results_focus.contains_focused(window, cx) {
                    window.focus_prev(cx);
                }
                cx.stop_propagation();
            }
            "up" => {
                window.focus_prev(cx);
                if !self.search_results_focus.contains_focused(window, cx) {
                    self.search.read(cx).focus_handle(cx).focus(window, cx);
                }
                cx.stop_propagation();
            }
            "escape" => {
                self.clear_search(window, cx);
                self.dismiss_search_drawer(window, cx);
                self.search.read(cx).focus_handle(cx).focus(window, cx);
                cx.notify();
                cx.stop_propagation();
            }
            _ => {}
        }
    }

    fn render_pane(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let spacing = cx.fluent().spacing;
        div()
            .relative()
            .size_full()
            .child(
                div()
                    .id(NAVIGATION_REGION)
                    .test_support()
                    .size_full()
                    // Reserve space for the selected row's leading indicator.
                    .px(spacing.horizontal.s)
                    .pt(spacing.vertical.s)
                    .pb(spacing.vertical.l)
                    .overflow_y_scroll()
                    .track_scroll(&self.navigation)
                    .child(self.render_nav(cx)),
            )
            // Avoid time-dependent scrollbar fading in whole-window snapshots.
            .child(
                Scrollbar::new(&self.navigation)
                    .styles(scrollbar_styles(cx))
                    .mode(ScrollbarMode::Always),
            )
    }

    fn render_content(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.fluent();
        let page = div()
            .size_full()
            .children(self.opened.get(self.current.slug).cloned());
        if cx.reduce_motion() {
            page.into_any_element()
        } else {
            let curve = theme.curve.decelerate_mid;
            EffectTransition::new(theme.duration.gentle)
                .ease(cubic_bezier(curve.x1, curve.y1, curve.x2, curve.y2))
                .fade(0., 1.)
                .slide_y(theme.spacing.vertical.s, Pixels::ZERO)
                .apply(page.relative(), ("page-arrival", self.arrivals))
                .into_any_element()
        }
    }
}

/// Search names, slugs and group labels in navigation order. An empty
/// query has no results, so pressing Enter cannot accidentally open Home.
fn matching_pages(query: &str) -> impl Iterator<Item = &'static Page> + '_ {
    pages::destinations().filter(move |page| {
        !query.is_empty()
            && (page.label.to_lowercase().contains(query)
                || page.slug.contains(query)
                || page.group.label().to_lowercase().contains(query))
    })
}

/// Show Home above the categories only when no category includes it.
fn home_row(sections: &[pages::Section]) -> Option<&'static Page> {
    let home = pages::home();
    let listed = sections
        .iter()
        .flat_map(|section| &section.pages)
        .any(|page| std::ptr::eq(*page, home));
    (!listed).then_some(home)
}

fn theme_icon(appearance: FluentAppearance) -> IconName {
    match appearance {
        FluentAppearance::Light => IconName::WeatherSunny,
        FluentAppearance::Dark => IconName::WeatherMoon,
        _ => IconName::DarkTheme,
    }
}

fn appearance_label(appearance: FluentAppearance) -> &'static str {
    APPEARANCES
        .iter()
        .find(|(candidate, _, _)| *candidate == appearance)
        .map_or("Light", |(_, _, label)| label)
}

/// Suppress duplicate announcements of the trigger's accessible name.
fn title_bar_tip(id: &'static str, text: impl Into<SharedString>) -> Tooltip {
    Tooltip::new(id, text)
        .with_relationship(TooltipRelationship::Inaccessible)
        .with_placement(SurfacePlacement::Below)
}

/// Shared navigation and home page icons.
pub fn group_icon(group: Group) -> IconName {
    match group {
        Group::Foundations => IconName::Color,
        Group::Actions => IconName::CursorClick,
        Group::Inputs => IconName::Keyboard,
        Group::Navigation => IconName::CompassNorthwest,
        Group::Overlays => IconName::SquareMultiple,
        Group::Content => IconName::Document,
        Group::Feedback => IconName::Info,
        Group::Upstream => IconName::DataBarVertical,
        Group::Desktop => IconName::Window,
        Group::Home => IconName::Home,
    }
}

/// A polite live-region status node that announces search result counts and
/// empty states without adding a visual row. GPUI's `Div` builders do not
/// expose AccessKit's `Live::Polite` attribute directly.
struct SearchStatus(SharedString);

impl Element for SearchStatus {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(SEARCH_STATUS.into())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        Empty.request_layout(None, None, window, cx)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
    }

    fn a11y_role(&self) -> Option<Role> {
        Some(Role::Status)
    }

    fn write_a11y_info(&self, node: &mut accesskit::Node) {
        node.set_live(accesskit::Live::Polite);
        node.set_label(self.0.to_string());
        node.set_value(self.0.to_string());
    }
}

impl Render for Gallery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(feature = "bench-hooks")]
        self.run_bench_hooks(window, cx);
        AppFrame::new()
            .title_bar(self.render_title_bar(window, cx))
            .translucent_title_bar(material::backdrop_shown(cx))
            .navigation(self.render_pane(cx))
            .fold_navigation_below(INLINE_NAVIGATION_FROM)
            .page(self.render_content(cx))
            // Draw toasts above the page and navigation.
            .child(Toaster::new(&self.toasts))
    }
}

#[cfg(feature = "bench-hooks")]
impl Gallery {
    fn run_bench_hooks(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.bench_hook_armed {
            self.bench_hook_armed = true;
            if std::env::var_os("FLUENT_BENCH_EXIT_AFTER_FIRST_FRAME").is_some() {
                // Runs on the main runloop immediately after this frame finishes
                // `window.draw` and `window.present`.
                cx.spawn(async move |_, cx| {
                    cx.update(|cx| cx.quit());
                })
                .detach();
                return;
            }
            if std::env::var_os("FLUENT_BENCH_VISIT_ALL_PAGES").is_some() {
                self.bench_visit_index = Some(0);
            }
        }
        if let Some(index) = self.bench_visit_index {
            let destinations: Vec<&'static Page> = pages::destinations().collect();
            let entity = cx.entity().downgrade();
            if index < destinations.len() {
                let next_page = destinations[index];
                self.bench_visit_index = Some(index + 1);
                window.on_next_frame(move |window, cx| {
                    let _ = entity.update(cx, |gallery, cx| {
                        gallery.show_page(next_page, window, cx);
                    });
                });
            } else {
                self.bench_visit_index = None;
                cx.spawn(async move |_, cx| {
                    cx.update(|cx| cx.quit());
                })
                .detach();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::matching_pages;

    #[test]
    fn empty_search_has_no_default_destination() {
        assert!(matching_pages("").next().is_none());
    }

    #[test]
    fn search_preserves_navigation_order() {
        assert_eq!(matching_pages("split").next().unwrap().slug, "splitbutton");
    }
}
