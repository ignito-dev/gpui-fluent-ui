# FindBar

A find and replace bar for documents, messages and other content: a find
field with an in-field match count, grouped toggles for match case, whole word
and regular expression, previous and next match buttons, and a replace row
that a chevron opens. It floats at the top end of the content as a Fluent card
or sits docked above it as a full-width strip.

The bar searches nothing. It shows what the application tells it (the count,
an invalid pattern) and reports what the person typed and pressed, as
`FindEvent`s from its `FindState`. The application runs the search, in its
own content and with its own engine.

![The find bar floating and docked, with its replace row open and closed](images/findbar.png)

## Parts and tokens

Fluent UI React and WinUI have no find bar. The composition follows Windows
desktop find overlays built from Fluent 2 parts: medium `Input` fields, medium
`Button` controls sharing one 32px height, grouped toggles with Fluent's
accessible selected treatment and regular/filled icon pairs, vertical dividers
between command groups, and a floating card with concentric corners. Every
number below is asserted by `crates/fluent-components/tests/findbar.rs`.

| part | state | token | px |
| --- | --- | --- | --- |
| surface fill | | `colorNeutralBackground1` | |
| surface stroke | floating | `strokeWidthThin`, `colorNeutralStroke2` (visible in light, dark and high contrast) | 1 |
| surface corners | floating | `borderRadiusXLarge` (concentric over 4px inner controls with 8px padding) | 8 |
| surface shadow | floating | `shadow16` | |
| surface padding | | `spacingVerticalS`, `spacingHorizontalS` | 8, 8 |
| surface width | floating | no token: leaves ~242px for the fields beside the 32px controls | 520 |
| surface | docked | full width; square corners, no shadow; bottom stroke `strokeWidthThin` `colorNeutralStroke2` | 1 |
| row height | | `FluentSize::Medium` control height | 32 |
| gap between the rows | | `spacingVerticalS` | 8 |
| gap after leading slot | | `spacingHorizontalXS` | 4 |
| gap between field and trailing controls | | `spacingHorizontalS` | 8 |
| expand toggle | replaceable | `Button`, subtle, medium, icon only: 32 × 32, `borderRadiusMedium`; `ChevronRight` 20 closed, `ChevronDown` 20 open | 32 |
| leading search glyph | not replaceable | 20px `Search` in `colorNeutralForeground3`, centred in a 32 × 32 slot so the find field stays on the same spine | 32 |
| find field | | `Input`, outline, medium: 32 tall, `borderRadiusMedium`, bottom stroke `colorNeutralStrokeAccessible`, 2px `colorCompoundBrandStroke` underline on focus; fixed outer width across every count/error state | 32 (242 wide in floating bar) |
| find field | invalid | `Input`'s invalid strokes, `colorPaletteRedBorder2` | |
| count | | inside the find field's `after` slot: caption1 (12/16) with tabular figures (`tnum`), `colorNeutralForeground3` | 16 |
| invalid pattern's message | invalid | caption1, `colorStatusDangerForeground1` (Text's danger tone), inside the find field's `after` slot; reserves 72px for editing and truncates visibly with an ellipsis while keeping the full message for assistive technology | 16 |
| match case, whole word, regular expression | off | `Button`, subtle, medium, icon only, grouped (`Role::Group`) 2px (`spacingHorizontalXXS`) apart; `TextCaseTitle`, `TextWholeWord`, `TextPeriodAsterisk` 20 | 32 |
| the same | on | the same `Button` with `selected(true)` and `selected_accessible(true)` (`colorBrandBackground` + `colorNeutralForegroundOnBrand`) and the filled icon pair (`TextCaseTitleFilled`, `TextWholeWordFilled`, `TextPeriodAsteriskFilled`) | 32 |
| group separator | | `strokeWidthThin` `colorNeutralStroke2`, 20px tall, with `spacingHorizontalXS` (4px) margin on each side | 9 (4 + 1 + 4) |
| previous, next, close | | `Button`, subtle, medium, icon only; `ArrowUp` 20 and `ArrowDown` 20 grouped 2px apart, separator, `Dismiss` 20 | 32 |
| replace field | | medium `Input`, aligned to both the start and end edges of the find field | 32 (242 wide in floating bar) |
| Replace, Replace all | | `Button`, secondary, medium, with a label: 32 tall, equal widths in the 216px trailing column, `spacingHorizontalS` (8px) apart, while both captions fit; see [long captions](#long-captions) | 104 × 32 |
| bar height | | stroke + padding + row + padding + stroke | 1 + 8 + 32 + 8 + 1 = 50 |
| bar height | replace open | and a gap and a row more | 50 + 8 + 32 = 90 |

The part ids are in `findbar::part`: `FIND_ROW`, `EXPAND_TOGGLE`,
`LEADING_ICON`, `FIND_FIELD`, `OPTIONS`, `MATCH_CASE`, `WHOLE_WORD`, `REGEX`,
`COUNT`, `PREVIOUS`, `NEXT`, `CLOSE`, `REPLACE_ROW`, `REPLACE_FIELD`,
`REPLACE` and `REPLACE_ALL`.

## Usage

The view keeps a `FindState`, which holds the two fields' text, the toggles
and the count, and subscribes to its `FindEvent`s. It searches when the query
changes and steps when the person asks for the next or previous match, then
gives the bar the count.

```rust
use gpui_fluent_ui::{
    component::{FindBar, FindEvent, FindState},
    *,
};

struct Messages {
    text: SharedString,
    find: Entity<FindState>,
    found: Vec<usize>,
    current: Option<usize>,
    _find_events: Subscription,
}

impl Messages {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let find = cx.new(|cx| FindState::new(window, cx));
        let _find_events = cx.subscribe(&find, |this: &mut Self, find, event: &FindEvent, cx| {
            match event {
                FindEvent::QueryChange(query) => {
                    // The application's own search: here, literal text only.
                    this.found = this
                        .text
                        .match_indices(query.text().as_ref())
                        .map(|(at, _)| at)
                        .collect();
                    this.current = (!this.found.is_empty()).then_some(0);
                }
                FindEvent::Next(_) if !this.found.is_empty() => {
                    this.current = this.current.map(|at| (at + 1) % this.found.len());
                }
                _ => {}
            }
            let (current, total) = (this.current, this.found.len());
            find.update(cx, |find, cx| find.set_matches(current, total, cx));
        });
        Self {
            text: "Your boarding pass and flight summary for Thursday are ready.".into(),
            find,
            found: Vec::new(),
            current: None,
            _find_events,
        }
    }
}

impl Render for Messages {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .size_full()
            .child(self.text.clone())
            // At the top end of the content, 8px in from its edges.
            .child(div().absolute().top_2().right_2().child(FindBar::new("find", &self.find)))
    }
}
```

## Localizing a bar

Install [`TextOverrides`](../localization.md) to translate all bars. The
fields, placeholders, search options, buttons and counts follow language
changes without replacing the query or replacement draft. The search
landmark uses the find field name unless you set `FindBar::accessibility_label`.
To show full button labels on hover and focus, enable `FindBar::tooltips(true)`.
Truncated **Replace** and **Replace all** captions always have tooltips.

For a single bar, set only the messages that differ from the application
catalogue. Pass `FindBarLabels::default()` to clear the overrides.

```rust
# use gpui_fluent_ui::{component::FindState, Context, Window};
# fn configure(state: &mut FindState, window: &mut Window, cx: &mut Context<FindState>) {
use gpui_fluent_ui::component::FindBarLabels;

let mut labels = FindBarLabels::default();
labels.find = Some("Buscar".into());
labels.find_placeholder = Some("Buscar en el mensaje".into());
labels.close = Some("Cerrar".into());
state.set_labels(labels, window, cx);

// Override the visible and announced count for this result.
state.set_matches_with_label(Some(1), 4, "2 de 4", cx);
# }
```

`set_matches` takes a zero-based match index. Its `BuiltinText::FindCount`
message supplies a one-based position, or `None` when no match is selected.
The numeric total still controls navigation. An invalid pattern message
takes precedence until cleared. `set_matches` restores catalogue formatting
and `clear_matches` removes the count.

### Long captions

**Replace** and **Replace all** share the trailing column equally while both
captions fit in half of it, as the English ones do at the default text size.
A longer caption takes the width it needs from the other button. If the
two need more than the column has, the column widens on both rows and the
two fields narrow together. When space allows, the fields keep 72px for
editing plus five em at the count's text size for a short count such as
“3 of 12”. That space is available for editing until the count appears.
The bar keeps its width and truncates captions that still do not fit.
Line breaks in the button captions appear as spaces.

## Events

`FindState` emits a `FindEvent` for what the person did. The bar never
changes the count or the content it searches: the application does, and says
so with `set_matches` and `set_invalid`.

| Event | When |
| --- | --- |
| `QueryChange(FindQuery)` | The find field's text changed, or a toggle was turned on or off |
| `Next(FindQuery)` | Enter in the find field, the next button, or F3 (⌘G on macOS) in the bar |
| `Previous(FindQuery)` | Shift+Enter in the find field, the previous button, or Shift+F3 (⇧⌘G) |
| `ReplaceDraftChange(SharedString)` | The replacement draft changed after a committed edit, when enabled |
| `Replace(FindReplace)` | Enter in the replace field, or the Replace button |
| `ReplaceAll(FindReplace)` | The Replace all button |
| `ReplaceOpenChange(bool)` | The chevron opened or closed the replace row |
| `Close` | Escape anywhere in the bar, or the close button |

A `FindQuery` has `text()`, `match_case()`, `whole_word()` and `regex()`; a
`FindReplace` has `query()` and `replacement()`.

Enable `state.set_replace_draft_events(true, cx)` to save the unsent replacement
per tab. Handle `ReplaceDraftChange` by updating the saved text alone. Only
`Replace` and `ReplaceAll` request edits to the document. IME composition
produces a draft on commit. Cancelling composition leaves the saved draft
unchanged. Enter during composition does not navigate or replace.
Restoring a tab with `replace_input()` and
`InputState::set_value` is silent. The default is off, so existing input
subscriptions can keep handling drafts.

## Variants

| What | Builder | Values |
| --- | --- | --- |
| Docked | `docked(bool)` | A strip the width of the content pane, above it, in place of the floating card |
| Replace | `replaceable(bool)` | Whether the bar has the chevron and the replace row; it does unless set to `false`, for read-only content |
| Toggles | `options(impl IntoIterator<Item = FindOption>)` | Which of `FindOption::MatchCase`, `WholeWord` and `Regex` are shown; all three (`FindOption::ALL`, a `&'static [FindOption]`) unless set. Leave out what the application's search cannot do. `FindOption` is `#[non_exhaustive]` |
| Focus on close | `return_focus(&FocusHandle)` | Where focus goes when the bar closes: the host view's handle |
| Size | `Sizable` (`small()`, `medium()`, `large()`, `with_size(FluentSize)`) | Unset by default (follows `control_size`); Small uses 24px inputs, buttons and toggles in a 38px floating / 37px docked bar; Large maps to Medium |
| Name | `accessibility_label(impl Into<SharedString>)` | "Find" unless set |

`FindBar` is `Styled`. Readers: `is_docked()`, `is_replaceable()`, `size()`.

## Sizes

`FindBar` implements `Sizable` (`small()`, `medium()`, `large()`,
`with_size(FluentSize)`) and follows `control_size` when no size is set.
Explicit sizing wins, and `FindBar::size(&bar)` returns `Option<FluentSize>`
(`None` when following `control_size`). Neither Fluent UI React v9 nor WinUI
defines a Large find bar tier, so `FluentSize::Large` resolves to `Medium` (and
its child inputs and buttons are explicitly sized to the resolved tier so
global `Large` never grows them past 32px).

| part | Medium (default) | Small (`FluentSize::Small`) | Precedent |
| --- | --- | --- | --- |
| row height & icon buttons | 32px (`FluentSize::Medium.control_height()`) | 24px (`FluentSize::Small.control_height()`) | `Input::small()` and `Button::small()` |
| inputs (find & replace) | `Input::medium()` (32px, `body_1`) | `Input::small()` (24px, `caption_1`) | Fluent UI React `Input` `size="small"` |
| count / invalid status | `caption_1` (12/16, `tnum`) | `caption_1` (12/16, `tnum`) | Matches `Input::small()` inside height |
| icon buttons & toggles | `Button::subtle().medium()` (32 × 32, 20px icons) | `Button::subtle().small()` (24 × 24, 20px icons; in a [compact application](icon.md#in-a-compact-application) 16px, and a 12px cross) | Fluent UI React `Button` `size="small"` icon-only |
| Replace / Replace all buttons | `Button::medium()` (104 × 32, `body_1_strong`, 8px gap) | `Button::small()` (82 × 24, `caption_1`, `spacingHorizontalSNudge` 6px side padding, `spacingHorizontalXS` 4px gap) | `Button::small()` fitting 168px trailing column |
| leading search glyph slot | 32 × 32, 20px `Search` | 24 × 24, 20px `Search`, or 16px in a compact application | Matches `Button::small()` icon-only |
| group separator | 1 × 20 (`FluentSize::Medium.icon_size()`) | 1 × 16 (`spacingVerticalL`) | Matches `Menu::small` split separator |
| surface padding & row gap | `spacingHorizontalS` / `spacingVerticalS` (8px) | `spacingHorizontalSNudge` / `spacingVerticalSNudge` (6px) | Compact spacing step |
| gap before trailing controls | `spacingHorizontalS` (8px) | `spacingHorizontalSNudge` (6px) | Compact spacing step |
| floating surface width & corners | 520px (~242px fields), `borderRadiusXLarge` (8px) | 440px (~224px fields), `borderRadiusLarge` (6px) | Proportional field width beside 168px trailing column |
| outer height (floating) | 50px single / 90px replace open | 38px single / 68px replace open | 1 + 6 + 24 + 6 + 1 (+ 6 + 24) |
| outer height (docked) | 49px single / 89px replace open | 37px single / 67px replace open | 6 + 24 + 6 + 1 (+ 6 + 24) |

What the state holds and the application sets:

| Method | Does |
| --- | --- |
| `FindState::new(window, cx)` | Two empty fields, every toggle off, no count, the replace row closed |
| `set_matches(Option<usize>, usize, cx)` | The count: `Some(2), 17` shows "3 of 17", `None, 17` "17 results", any total of 0 "No results" |
| `clear_matches(cx)` | No count at all, as before the first search |
| `set_invalid(Option<SharedString>, cx)` | Marks the find field invalid and shows the message in the count's place: a regular expression that does not parse |
| `set_option(FindOption, bool, cx)`, `option(FindOption)` | A toggle, without an event |
| `set_replace_open(bool, cx)`, `is_replace_open()` | The replace row, without an event: Ctrl+H opens the bar with it |
| `focus(window, cx)` | Focuses the find field and selects its text: what opening the bar does |
| `query(cx)`, `replacement(cx)` | What the fields and toggles say now |
| `find_input()`, `replace_input()` | The fields' `InputState`s, to put text in them (the selection, when the bar opens) |

## Keyboard and accessibility

The bar is a `Role::Search` landmark named "Find". Its fields are text
fields named "Find" and "Replace". The toggles are grouped in a `Role::Group`
named "Search options" and announced pressed or not pressed; the chevron is
announced expanded or collapsed. The count is a `Role::Status` node inside the
find field, a polite live region, so a screen reader reads "3 of 17" as it
changes.

| Key | Where | Does |
| --- | --- | --- |
| Tab, Shift+Tab | | Chevron, find field, toggles, previous, next, close, then the replace field, Replace and Replace all |
| Enter, Shift+Enter | find field | `Next`, `Previous` |
| Enter | replace field | `Replace` |
| F3, Shift+F3 (⌘G, ⇧⌘G) | anywhere in the bar | `Next`, `Previous` |
| Alt+C, Alt+W, Alt+R (⌥⌘C, ⌥⌘W, ⌥⌘R) | anywhere in the bar | Turn match case, whole word and regular expression on or off, as the buttons do |
| Escape | anywhere in the bar | `Close`, and focus goes to `return_focus` |

The application binds what opens the bar (Ctrl+F, Ctrl+H, ⌘F, ⌥⌘F) and F3
outside it: these are its actions, not the bar's. The bar's own keys are
bound in its key context, `FluentFindBar`. Under `LayoutDirection::Rtl`, both
the find and replace rows mirror so the leading toggle or search glyph sits on
the right (with the closed expand chevron pointing left) and options,
navigation, close and replace actions sit on the left. Both fields default
to the start edge in RTL. Set `.text_left()`, `.text_center()`, or
`.text_right()` on the bar to align both fields together; when the bar has no
alignment style in LTR, each field's `InputState` keeps its own alignment.

## Design decisions

- **The application searches.** Each application supplies its own search
  engine, shows only the toggles it supports, and reports matches back through
  `set_matches`.
- **Every control matches the input height.** Fields, toggles and buttons
  share a 32px row at Medium and a 24px row at Small.
- **Count and error message sit inside the find field's `after` slot.** The
  field's outer width never changes when the count updates or an invalid
  pattern message appears, so the toggles and buttons never shift horizontally.
- **Toggles sit in a dedicated group with Fluent's accessible selected style.**
  Tight 2px internal spacing, vertical `colorNeutralStroke2` separators, the
  brand-fill selected state (`selected_accessible`) and the regular/filled
  Fluent System Icon pairs (including `TextPeriodAsterisk` for regular
  expressions) keep options visually distinct from navigation commands.
- **Find and replace fields align at both edges.** Both rows share the same
  leading slot (chevron when replaceable, non-interactive `Search` glyph when
  not) and the same trailing command width, with secondary `Replace`
  and `Replace all` buttons filling the replace row's trailing column. The
  column is wider than the find row's controls only for long captions.
- **The chevron swaps between `ChevronRight` and `ChevronDown`** instead of
  rotating a transformed glyph, so the `Button` applies its subtle hover and
  pressed colours directly.
- **520px wide at Medium, 440px at Small.** Keeps ~242px for the find and replace fields
  beside the 32px controls while fitting inside a 640px window. A caller sets
  another width with `Styled`.
- **Previous, next, Replace and Replace all are disabled with no matches**,
  and stay focusable (`disabled_focusable`), so a count falling to zero does
  not take focus from under the person.
- **The count is English**: "3 of 17", "17 results", "No results".
