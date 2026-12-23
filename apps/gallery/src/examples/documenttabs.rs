//! The DocumentTabs page's examples.

use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::component::layout::{Space, stack};
use gpui_fluent_ui::component::{
    DocumentTab, DocumentTabs, DocumentTabsAppearance, DocumentTabsCloseButtonOverlayMode,
    DocumentTabsState, MenuItem, MenuList, Sizable as _, Text,
};
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{
    App, Entity, IntoElement, ParentElement as _, SharedString, Styled as _, Window, div,
};

use crate::layout::desktop::{DOCUMENT_TABS_OVERFLOW_WIDTH, DOCUMENT_TABS_WIDTH};

pub const SOURCE: &str = include_str!("documenttabs.rs");

/// Keep the last tab open in strips that cannot create new documents.
fn strip(
    id: &'static str,
    state: &Entity<DocumentTabsState>,
    docs: &Entity<Vec<DocumentTab>>,
    active: &Entity<SharedString>,
    allow_empty: bool,
    cx: &App,
) -> DocumentTabs {
    let items = docs.read(cx);
    let closable = allow_empty || items.len() > 1;
    let current = active.read(cx).clone();
    let (docs, active, selected) = (docs.clone(), active.clone(), active.clone());
    DocumentTabs::new(id, state)
        .tabs(items.iter().cloned().map(|tab| tab.closable(closable)))
        .selected_value(current)
        .on_select(move |id, _, cx| {
            selected.update(cx, |selected, cx| {
                *selected = id.clone();
                cx.notify();
            });
        })
        .on_close(move |id, _, cx| {
            let next = docs.update(cx, |items, cx| {
                items.retain(|tab| tab.id() != id);
                cx.notify();
                items
                    .first()
                    .map(|tab| tab.id().clone())
                    .unwrap_or_default()
            });
            if active.read(cx) == id {
                active.update(cx, |active, cx| {
                    *active = next;
                    cx.notify();
                });
            }
        })
}

/// Use a counter so new tabs get unique IDs even after other tabs close.
fn add_document(
    docs: Entity<Vec<DocumentTab>>,
    active: Entity<SharedString>,
    counter: Entity<usize>,
    prefix: &'static str,
) -> impl Fn(&(), &mut Window, &mut App) {
    move |_, _, cx| {
        let n = counter.update(cx, |next, _| {
            let n = *next;
            *next += 1;
            n
        });
        let id: SharedString = format!("{prefix}-{n}").into();
        docs.update(cx, |items, cx| {
            items.push(
                DocumentTab::new(id.clone(), format!("Document {n}")).icon(IconName::Document),
            );
            cx.notify();
        });
        active.update(cx, |active, cx| {
            *active = id;
            cx.notify();
        });
    }
}

/// Track the active document by ID so it stays selected when tabs move.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let state = window.use_keyed_state("ex-doc-tabs-lead-state", cx, |_, cx| {
        DocumentTabsState::new(cx)
    });
    let docs = window.use_keyed_state("ex-doc-tabs-lead-docs", cx, |_, _| {
        vec![
            DocumentTab::new("roadmap", "Team roadmap")
                .icon(IconName::Board)
                .pinned(true),
            DocumentTab::new("budget", "Q3 budget")
                .icon(IconName::DataBarVertical)
                .modified(true),
            DocumentTab::new("invoice", "Invoice 1042").icon(IconName::Document),
        ]
    });
    let active = window.use_keyed_state("ex-doc-tabs-lead-active", cx, |_, _| {
        SharedString::from("budget")
    });
    let last = window.use_keyed_state("ex-doc-tabs-lead-dbl", cx, |_, _| None::<SharedString>);
    let counter = window.use_keyed_state("ex-doc-tabs-lead-counter", cx, |_, _| 4usize);

    let title = |id: &SharedString| {
        docs.read(cx)
            .iter()
            .find(|tab| tab.id() == id)
            .map(|tab| tab.title().clone())
    };
    let current = title(active.read(cx)).unwrap_or_else(|| "No document open".into());
    let note = last
        .read(cx)
        .as_ref()
        .and_then(title)
        .map(|title| format!(" · Double-clicked: {title}"))
        .unwrap_or_default();
    let reorder = docs.clone();
    let tabs = strip("ex-doc-tabs-lead", &state, &docs, &active, true, cx)
        .with_appearance(DocumentTabsAppearance::Connected)
        .on_double_click(move |id, _, cx| {
            last.update(cx, |last, cx| {
                *last = Some(id.clone());
                cx.notify();
            });
        })
        .on_reorder(move |mv, _, cx| {
            reorder.update(cx, |items, cx| {
                // TabMove uses visual indices, with pinned tabs first.
                items.sort_by_key(|tab| !tab.is_pinned());
                if mv.from() < items.len() && mv.to() < items.len() {
                    let moved = items.remove(mv.from());
                    items.insert(mv.to(), moved);
                    cx.notify();
                }
            });
        })
        .on_new_tab(add_document(docs.clone(), active, counter, "doc"))
        .context_menu(move |tab, _, _| {
            let id = tab.id().clone();
            let label = if tab.is_pinned() { "Unpin" } else { "Pin" };
            let docs = docs.clone();
            MenuList::new().entry(
                MenuItem::new("pin-toggle", label)
                    .icon(IconName::Pin)
                    .on_click(move |_, _, cx| {
                        docs.update(cx, |items, cx| {
                            if let Some(tab) = items.iter_mut().find(|tab| tab.id() == &id) {
                                *tab = tab.clone().pinned(!tab.is_pinned());
                                cx.notify();
                            }
                        });
                    }),
            )
        })
        .all_tabs_menu(true);

    let theme = cx.fluent();
    div()
        .w_full()
        .max_w(DOCUMENT_TABS_WIDTH)
        .border(theme.stroke.thin)
        .border_color(theme.colors.neutral_stroke_2)
        .rounded(theme.radius.large)
        .overflow_hidden()
        .child(tabs)
        .child(
            div()
                .p(Space::M)
                .bg(theme.colors.neutral_background_1)
                .child(Text::new(format!("Active: {current}{note}"))),
        )
}

/// Underline the selected tab inside a pane and keep the last document open.
pub fn underline(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let state = window.use_keyed_state("ex-doc-tabs-underline-state", cx, |_, cx| {
        DocumentTabsState::new(cx)
    });
    let docs = window.use_keyed_state("ex-doc-tabs-underline-docs", cx, |_, _| {
        vec![
            DocumentTab::new("photos", "Holiday photos").icon(IconName::Image),
            DocumentTab::new("budget", "Q3 budget")
                .icon(IconName::DataBarVertical)
                .modified(true),
            DocumentTab::new("invoice", "Invoice 1042").icon(IconName::Document),
        ]
    });
    let active = window.use_keyed_state("ex-doc-tabs-underline-active", cx, |_, _| {
        SharedString::from("photos")
    });
    div().w_full().max_w(DOCUMENT_TABS_WIDTH).child(
        strip("ex-doc-tabs-underline", &state, &docs, &active, false, cx)
            .with_appearance(DocumentTabsAppearance::Underline)
            .all_tabs_menu(true),
    )
}

/// Pin the overview as an icon and use the all-tabs menu to reach offscreen documents.
pub fn overflow(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let state = window.use_keyed_state("ex-doc-tabs-overflow-state", cx, |_, cx| {
        DocumentTabsState::new(cx)
    });
    let docs = window.use_keyed_state("ex-doc-tabs-overflow-docs", cx, |_, _| {
        vec![
            DocumentTab::new("pin-home", "Overview")
                .icon(IconName::Home)
                .pinned(true),
            DocumentTab::new("roadmap", "Team roadmap").icon(IconName::Board),
            DocumentTab::new("budget", "Q3 budget")
                .icon(IconName::DataBarVertical)
                .modified(true),
            DocumentTab::new("review", "Design review").icon(IconName::SlideLayout),
            DocumentTab::new("photos", "Holiday photos").icon(IconName::Image),
            DocumentTab::new("invoice", "Invoice 1042").icon(IconName::Document),
            DocumentTab::new("travel", "Travel itinerary").icon(IconName::CalendarLtr),
        ]
    });
    let active = window.use_keyed_state("ex-doc-tabs-overflow-active", cx, |_, _| {
        SharedString::from("budget")
    });
    let counter = window.use_keyed_state("ex-doc-tabs-overflow-counter", cx, |_, _| 8usize);
    stack(Space::Xs)
        .w_full()
        .max_w(DOCUMENT_TABS_OVERFLOW_WIDTH)
        .child(
            strip("ex-doc-tabs-overflow", &state, &docs, &active, true, cx)
                .compact_pinned(true)
                .on_new_tab(add_document(docs, active, counter, "item"))
                .all_tabs_menu(true),
        )
}

/// Keep close buttons visible on every tab that can be closed.
pub fn always_show_close(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let state = window.use_keyed_state("ex-doc-tabs-always-close-state", cx, |_, cx| {
        DocumentTabsState::new(cx)
    });
    let docs = window.use_keyed_state("ex-doc-tabs-always-close-docs", cx, |_, _| {
        vec![
            DocumentTab::new("roadmap", "Team roadmap").icon(IconName::Board),
            DocumentTab::new("budget", "Q3 budget").icon(IconName::DataBarVertical),
            DocumentTab::new("photos", "Holiday photos").icon(IconName::Image),
        ]
    });
    let active = window.use_keyed_state("ex-doc-tabs-always-close-active", cx, |_, _| {
        SharedString::from("roadmap")
    });
    div().w_full().max_w(DOCUMENT_TABS_WIDTH).child(
        strip(
            "ex-doc-tabs-always-close",
            &state,
            &docs,
            &active,
            false,
            cx,
        )
        .with_close_button_overlay_mode(DocumentTabsCloseButtonOverlayMode::Always),
    )
}

/// Colour tabs by group, mark read-only documents and make unsaved dots stand
/// out. The first strip has the defaults, for comparison.
pub fn marks(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let states = ["ex-doc-tabs-unmarked-state", "ex-doc-tabs-marked-state"]
        .map(|key| window.use_keyed_state(key, cx, |_, cx| DocumentTabsState::new(cx)));
    let active = window.use_keyed_state("ex-doc-tabs-marks-active", cx, |_, _| {
        SharedString::from("budget")
    });
    let colors = &cx.fluent().colors;
    let (home, work) = (
        colors.palette_teal_border_active,
        colors.palette_berry_border_active,
    );
    let selected = active.read(cx).clone();
    let [unmarked, marked] = states.map(|state| {
        let active = active.clone();
        DocumentTabs::new(("ex-doc-tabs-marks", state.entity_id()), &state)
            .selected_value(selected.clone())
            .on_select(move |id, _, cx| {
                active.update(cx, |active, cx| {
                    *active = id.clone();
                    cx.notify();
                });
            })
    });
    let budget = DocumentTab::new("budget", "Q3 budget")
        .icon(IconName::DataBarVertical)
        .closable(false)
        .modified(true);
    let invoice = DocumentTab::new("invoice", "Invoice 1042")
        .icon(IconName::Document)
        .closable(false);
    let photos = DocumentTab::new("photos", "Holiday photos")
        .icon(IconName::Image)
        .closable(false)
        .modified(true);
    stack(Space::S)
        .w_full()
        .max_w(DOCUMENT_TABS_WIDTH)
        .child(unmarked.tabs([budget.clone(), invoice.clone(), photos.clone()]))
        .child(
            marked
                .brand_unsaved_marks(true)
                // The labels say in words what the colour and the icon mean.
                .tab(budget.color_line(work, "Work"))
                .tab(
                    invoice
                        .color_line(work, "Work")
                        .status_icon(IconName::LockClosed, "Read-only"),
                )
                .tab(photos.color_line(home, "Home")),
        )
}

/// Compare small connected and underlined tabs with independent selections.
pub fn small(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let connected = window.use_keyed_state("ex-doc-tabs-small-connected-state", cx, |_, cx| {
        DocumentTabsState::new(cx)
    });
    let underline = window.use_keyed_state("ex-doc-tabs-small-underline-state", cx, |_, cx| {
        DocumentTabsState::new(cx)
    });
    let docs = window.use_keyed_state("ex-doc-tabs-small-connected-docs", cx, |_, _| {
        vec![
            DocumentTab::new("roadmap", "Team roadmap")
                .icon(IconName::Board)
                .pinned(true),
            DocumentTab::new("budget", "Q3 budget")
                .icon(IconName::DataBarVertical)
                .modified(true),
            DocumentTab::new("invoice", "Invoice 1042").icon(IconName::Document),
        ]
    });
    let photos = window.use_keyed_state("ex-doc-tabs-small-underline-docs", cx, |_, _| {
        vec![
            DocumentTab::new("photos", "Holiday photos").icon(IconName::Image),
            DocumentTab::new("budget", "Q3 budget")
                .icon(IconName::DataBarVertical)
                .modified(true),
            DocumentTab::new("invoice", "Invoice 1042").icon(IconName::Document),
        ]
    });
    let active = window.use_keyed_state("ex-doc-tabs-small-connected-sel", cx, |_, _| {
        SharedString::from("budget")
    });
    let selected = window.use_keyed_state("ex-doc-tabs-small-underline-sel", cx, |_, _| {
        SharedString::from("photos")
    });
    let counter = window.use_keyed_state("ex-doc-tabs-small-counter", cx, |_, _| 4usize);
    stack(Space::S)
        .w_full()
        .max_w(DOCUMENT_TABS_WIDTH)
        .child(
            strip(
                "ex-doc-tabs-small-connected",
                &connected,
                &docs,
                &active,
                true,
                cx,
            )
            .small()
            .with_appearance(DocumentTabsAppearance::Connected)
            .on_new_tab(add_document(docs, active, counter, "doc"))
            .all_tabs_menu(true),
        )
        .child(
            strip(
                "ex-doc-tabs-small-underline",
                &underline,
                &photos,
                &selected,
                false,
                cx,
            )
            .small()
            .with_appearance(DocumentTabsAppearance::Underline),
        )
}
