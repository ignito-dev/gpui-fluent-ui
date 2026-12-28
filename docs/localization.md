# Translating built-in component text

Install a `TextOverrides` callback at startup or when the language changes.
GPUI refreshes all windows. Each `BuiltinText` variant describes one message
and carries the data needed to format it. Return `None` for English defaults.
An explicit label, placeholder or formatter on a control takes precedence.

```rust
use gpui_fluent_ui::{App, component::{BuiltinText, TextOverrides}};

fn french(cx: &mut App) {
    TextOverrides::new(|message| Some(match message {
        BuiltinText::ClearSelection => "Effacer la sélection".into(),
        BuiltinText::CloseTab(title) => format!("Fermer {title}").into(),
        BuiltinText::ResultCount(0) => "Aucun résultat".into(),
        BuiltinText::ResultCount(1) => "Un résultat".into(),
        BuiltinText::ResultCount(n) => format!("{n} résultats").into(),
        _ => return None,
    })).install(cx);
}
```

The callback runs during rendering. Capture an already loaded catalogue and
install a new callback when it changes. Use `TextOverrides::default().install(cx)`
to restore the defaults. The library ships English text and leaves language
selection, translation and plural rules to the application.

| Component | Messages supplied by the callback |
| --- | --- |
| [Textarea](components/textarea.md) | Resize grip name and keyboard instructions |
| [Calendar](components/calendar.md) | Weekdays, months, spoken grid and day descriptions, week labels, navigation and actions |
| [DatePicker](components/datepicker.md) | Placeholder, displayed date and the embedded calendar |
| CommandPalette | Dialog, query and results names, placeholder, empty state, result count and highlighted option |
| AutoSuggestBox | Suggestion count and highlighted option |
| TimePicker | Field and segment names, empty value and day periods |
| Dropdown and Combobox | Clear selection and highlighted option |
| Select | Highlighted option |
| Dialog and Drawer | Close button |
| MessageBar and Toast | Dismiss button |
| FindBar | Commands, placeholders, options and match counts |
| FontPicker | Loading, empty results and highlighted option |
| TagPicker | Removal action and highlighted option |
| TeachingPopover | Page names, dismissal and carousel buttons |
| DocumentTabs | Tab list, scrolling, creation, closing, overflow and pinned or modified states |

For `OptionAnnouncement`, include the option name, position, count and any
selected or disabled state. If the application omits a newly chosen tag
from the list, it has no position. The picker uses the tag's spoken name
with the English suffix ", selected" for that announcement.

For `CalendarGrid`, preserve the caller's label
and include the displayed month, selection if present and today's date.
Provide compact names for the fixed-width calendar cells. The
[Japanese Calendar example](../apps/gallery/src/examples/calendar.rs)
uses `Calendar::text_overrides` to replace the application catalogue for one
calendar. Its other messages fall back to English.

For editable dates, pair `DateValue` with a matching `DatePicker::parse_date`.
Calendar week rules, layout direction, application content and input parsing
remain separate settings.

Use `Dialog::close_label` for a single dialog. For FindBar, use
`FindState::set_labels` and `set_matches_with_label` to format the
match count with the application’s plural rules.
