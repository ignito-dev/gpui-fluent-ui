//! The FindBar page's examples.
//!
//! Handle search in the view and report the match count to the bar.

use gpui_fluent_ui::component::{
    Button, FindBar, FindBarLabels, FindEvent, FindOption, FindQuery, FindState, Sizable as _, Text,
};
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{
    App, AppContext as _, Context, Entity, FocusHandle, HighlightStyle, IntoElement, ParentElement,
    Render, SharedString, Styled as _, StyledText, Subscription, Window, div,
};

use crate::layout::{FIND_EDITOR_HEIGHT, FIND_FLOATING_TOP};

pub const SOURCE: &str = include_str!("findbar.rs");

const TEXT: &str = "Subject: Autumn flight itinerary. Your boarding pass and flight summary for \
                    Thursday are ready. Reply to update seat or flight preferences.";

/// Match literal text with optional case and whole-word checks.
/// ASCII case folding preserves byte offsets into the original text.
fn search(text: &str, query: &FindQuery) -> Vec<std::ops::Range<usize>> {
    let needle = query.text().as_ref();
    if needle.is_empty() {
        return Vec::new();
    }
    let fold = |s: &str| {
        if query.match_case() {
            s.to_string()
        } else {
            s.to_ascii_lowercase()
        }
    };
    let (haystack, needle) = (fold(text), fold(needle));
    let is_word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric());
    haystack
        .match_indices(&needle)
        .map(|(at, found)| at..at + found.len())
        .filter(|range| {
            !query.whole_word()
                || (!is_word(text[..range.start].chars().last())
                    && !is_word(text[range.end..].chars().next()))
        })
        .collect()
}

/// Replace matches from the end so each earlier range keeps its byte offsets.
fn replace_matches(
    text: &mut String,
    matches: &[std::ops::Range<usize>],
    current: Option<usize>,
    all: bool,
    replacement: &str,
) {
    if all {
        for range in matches.iter().rev() {
            text.replace_range(range.clone(), replacement);
        }
    } else if let Some(range) = current.and_then(|index| matches.get(index)) {
        text.replace_range(range.clone(), replacement);
    }
}

/// Keep match offsets and the current result together with the searchable text.
struct Messages {
    find: Entity<FindState>,
    text: String,
    draft: SharedString,
    open: bool,
    reopen: FocusHandle,
    found: Vec<std::ops::Range<usize>>,
    current: Option<usize>,
    docked: bool,
    small: bool,
    _find_events: Subscription,
}

impl Messages {
    fn new(docked: bool, small: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let find = cx.new(|cx| {
            let mut state = FindState::new(window, cx);
            if docked {
                // Translate only the controls this read-only bar exposes.
                let mut labels = FindBarLabels::default();
                labels.find = Some("Buscar".into());
                labels.find_placeholder = Some("Buscar en el mensaje".into());
                labels.options = Some("Opciones de búsqueda".into());
                labels.match_case = Some("Distinguir mayúsculas y minúsculas".into());
                labels.previous = Some("Coincidencia anterior".into());
                labels.next = Some("Coincidencia siguiente".into());
                labels.close = Some("Cerrar".into());
                state.set_labels(labels, window, cx);
            } else {
                state.set_replace_draft_events(true, cx);
            }
            state
        });
        let _find_events = cx.subscribe(&find, |this: &mut Self, find, event: &FindEvent, cx| {
            let step = |this: &mut Self, forward: bool| {
                let total = this.found.len();
                this.current = this.current.map(|at| {
                    if forward {
                        (at + 1) % total
                    } else {
                        (at + total - 1) % total
                    }
                });
            };
            match event {
                FindEvent::QueryChange(query) => {
                    this.found = search(&this.text, query);
                    this.current = (!this.found.is_empty()).then_some(0);
                }
                FindEvent::Next(_) => step(this, true),
                FindEvent::Previous(_) => step(this, false),
                // Save the draft without searching or changing the message.
                FindEvent::ReplaceDraftChange(text) => {
                    this.draft = text.clone();
                    cx.notify();
                    return;
                }
                FindEvent::Replace(request) | FindEvent::ReplaceAll(request) => {
                    replace_matches(
                        &mut this.text,
                        &this.found,
                        this.current,
                        matches!(event, FindEvent::ReplaceAll(_)),
                        request.replacement(),
                    );
                    this.found = search(&this.text, request.query());
                    this.current = this
                        .current
                        .filter(|&i| i < this.found.len())
                        .or_else(|| (!this.found.is_empty()).then_some(0));
                }
                FindEvent::Close => {
                    this.open = false;
                    cx.notify();
                    return;
                }
                _ => return,
            }
            let (current, total) = (this.current, this.found.len());
            find.update(cx, |find, cx| {
                if find.query(cx).text().is_empty() {
                    find.clear_matches(cx);
                } else if this.docked {
                    // Match indices start at zero. Display them starting at one.
                    let count = current.map_or_else(
                        || "Sin resultados".to_owned(),
                        |at| format!("{} de {total}", at + 1),
                    );
                    find.set_matches_with_label(current, total, count, cx);
                } else {
                    find.set_matches(current, total, cx);
                }
            });
            cx.notify();
        });
        Self {
            find,
            text: TEXT.to_owned(),
            draft: SharedString::default(),
            open: true,
            reopen: cx.focus_handle(),
            found: Vec::new(),
            current: None,
            docked,
            small,
            _find_events,
        }
    }
}

impl Render for Messages {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let id = if self.docked {
            "docked-find"
        } else if self.small {
            "small-find"
        } else {
            "find"
        };
        let theme = cx.fluent();
        let editor = div()
            .flex()
            .flex_col()
            .w_full()
            .min_h(FIND_EDITOR_HEIGHT)
            .bg(theme.colors.neutral_background_1)
            .border(theme.stroke.thin)
            .border_color(theme.colors.neutral_stroke_2)
            .rounded(theme.radius.medium);
        if !self.open {
            return editor
                .items_start()
                .gap(theme.spacing.vertical.s)
                .p(theme.spacing.horizontal.l)
                .child(
                    Button::new((id, 0usize))
                        .label(if self.docked { "Buscar" } else { "Find" })
                        .track_focus(&self.reopen)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.open = true;
                            this.find.update(cx, |find, cx| find.focus(window, cx));
                            cx.notify();
                        })),
                )
                .children(
                    (!self.draft.is_empty()).then(|| {
                        Text::new(format!("Replacement draft: {}", self.draft)).secondary()
                    }),
                )
                .child(StyledText::new(SharedString::from(self.text.clone())));
        }
        // Use a stronger fill for the current match.
        let highlights = self.found.iter().enumerate().map(|(index, range)| {
            let background = if Some(index) == self.current {
                theme.colors.brand_background_2_pressed
            } else {
                theme.colors.brand_background_2
            };
            (
                range.clone(),
                HighlightStyle {
                    background_color: Some(background),
                    ..HighlightStyle::default()
                },
            )
        });
        let text = div().p(theme.spacing.horizontal.l).child(
            StyledText::new(SharedString::from(self.text.clone())).with_highlights(highlights),
        );
        let bar = FindBar::new(id, &self.find)
            .tooltips(true)
            .return_focus(&self.reopen)
            .options([FindOption::MatchCase, FindOption::WholeWord]);
        let bar = if self.small { bar.small() } else { bar };
        if self.docked {
            editor
                .child(
                    bar.docked(true)
                        .options([FindOption::MatchCase])
                        .replaceable(false),
                )
                .child(text)
        } else {
            // Let the floating card grow when the replacement row opens.
            editor
                .child(
                    div()
                        .flex()
                        .items_start()
                        .justify_end()
                        .min_h(FIND_FLOATING_TOP)
                        .pt(theme.spacing.vertical.s)
                        .pr(theme.spacing.horizontal.s)
                        .child(bar),
                )
                .child(text)
        }
    }
}

/// Type a replacement and close the bar to see the unsent draft.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    window.use_keyed_state("findbar-example/lead", cx, |window, cx| {
        Messages::new(false, false, window, cx)
    })
}

/// Search for “flight” to see the Spanish match count.
pub fn docked(window: &mut Window, cx: &mut App) -> impl IntoElement {
    window.use_keyed_state("findbar-example/docked", cx, |window, cx| {
        Messages::new(true, false, window, cx)
    })
}

/// Use the small floating bar when space above the text is limited.
pub fn small(window: &mut Window, cx: &mut App) -> impl IntoElement {
    window.use_keyed_state("findbar-example/small", cx, |window, cx| {
        Messages::new(false, true, window, cx)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_word_search_preserves_byte_offsets_around_non_ascii_text() {
        let query = FindQuery::new("flight").with_option(FindOption::WholeWord, true);
        let mut text = "✈ Flight, inflight, flight".to_owned();
        let results = search(&text, &query);
        assert_eq!(results.len(), 2);
        replace_matches(&mut text, &results, Some(1), false, "train");
        assert_eq!(text, "✈ Flight, inflight, train");
    }

    #[test]
    fn replace_all_handles_different_lengths_and_an_empty_query() {
        let mut text = "Flight, flight".to_owned();
        let results = search(&text, &FindQuery::new("flight"));
        replace_matches(&mut text, &results, Some(0), true, "train");
        assert_eq!(text, "train, train");
        assert!(search(&text, &FindQuery::new("")).is_empty());
    }
}
