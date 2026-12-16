//! The Calendar page's examples.

use gpui_fluent_ui::component::layout::{Space, row, stack};
use gpui_fluent_ui::component::{Calendar, CalendarSelection, Date, DateRangeType, Text, Weekday};
use gpui_fluent_ui::{App, IntoElement, ParentElement, Styled as _, Window};

pub const SOURCE: &str = include_str!("calendar.rs");

/// Spell out the weekday and month in the delivery date.
fn spoken(day: Date) -> String {
    day.strftime("%A %-d %B %Y").to_string()
}

/// Store the date from `on_select` and pass it back to `value`.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let chosen = window.use_keyed_state("calendar-example/day", cx, |_, _| None::<Date>);
    let day = *chosen.read(cx);
    row(Space::L)
        .flex_wrap()
        .items_start()
        .child(
            Calendar::new("calendar-example/calendar")
                .accessibility_label("Delivery day")
                .value(day)
                .on_select(move |selection: &CalendarSelection, _, cx| {
                    let day = selection.date();
                    chosen.update(cx, |chosen, cx| {
                        *chosen = Some(day);
                        cx.notify();
                    })
                }),
        )
        .child(Text::new(match day {
            Some(day) => format!("Delivery on {}", spoken(day)),
            None => "Choose a delivery day".to_string(),
        }))
}

/// Choose any day to select the week starting on Monday.
pub fn weeks(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let week = window.use_keyed_state("calendar-example/week", cx, |_, _| Vec::<Date>::new());
    let days = week.read(cx).clone();
    let first = days.first().copied();
    stack(Space::M)
        .items_start()
        .child(
            Calendar::new("calendar-example/weeks")
                .accessibility_label("Rota week")
                .date_range_type(DateRangeType::Week)
                .first_day_of_week(Weekday::Monday)
                .show_week_numbers(true)
                .day_picker(true)
                .month_picker(false)
                .value(first)
                .on_select(move |selection: &CalendarSelection, _, cx| {
                    let days = selection.range().to_vec();
                    week.update(cx, |week, cx| {
                        *week = days;
                        cx.notify();
                    })
                }),
        )
        .child(Text::new(match (days.first(), days.last()) {
            (Some(first), Some(last)) => format!(
                "The rota for {} to {}",
                first.strftime("%-d %B"),
                last.strftime("%-d %B")
            ),
            _ => "Choose a week for the rota".to_string(),
        }))
}

/// Hide the day picker to let users select a whole reporting month.
pub fn months(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let month = window.use_keyed_state("calendar-example/month", cx, |_, _| None::<Date>);
    let shown = *month.read(cx);
    stack(Space::M)
        .items_start()
        .child(
            Calendar::new("calendar-example/months")
                .accessibility_label("Report month")
                .date_range_type(DateRangeType::Month)
                .day_picker(false)
                .month_picker(true)
                .value(shown)
                .on_select(move |selection: &CalendarSelection, _, cx| {
                    let day = selection.date();
                    month.update(cx, |month, cx| {
                        *month = Some(day);
                        cx.notify();
                    })
                }),
        )
        .child(Text::new(match shown {
            Some(day) => format!("The report for {}", day.strftime("%B %Y")),
            None => "Choose the report's month".to_string(),
        }))
}

/// Scope translations to one calendar. Use `text.install(cx)` for the whole app.
pub fn localized(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use gpui_fluent_ui::component::{BuiltinText as Msg, TextOverrides};

    let chosen = window.use_keyed_state("calendar-example/ja", cx, |_, _| None::<Date>);
    let text = TextOverrides::new(|key| {
        let japanese_date = |day: Date| day.strftime("%Y年%-m月%-d日").to_string();
        let weekday = |day: Weekday| {
            ["日", "月", "火", "水", "木", "金", "土"][day.to_sunday_zero_offset() as usize]
        };
        Some(match key {
            Msg::ShortWeekday(day) => weekday(day).into(),
            Msg::Weekday(day) => format!("{}曜日", weekday(day)).into(),
            Msg::MonthYear(day) => format!("{}年{}月", day.year(), day.month()).into(),
            Msg::Day(day) => japanese_date(day).into(),
            Msg::PreviousMonth(day) => format!("前の月、{}月", day.month()).into(),
            Msg::NextMonth(day) => format!("次の月、{}月", day.month()).into(),
            Msg::GoToToday => "今日に移動".into(),
            Msg::CalendarGrid {
                label,
                month,
                selected,
                today,
                ..
            } => {
                let label = label.map(|name| format!("{name}、")).unwrap_or_default();
                let selection = selected
                    .map(|d| format!("、選択日 {}", japanese_date(d)))
                    .unwrap_or_default();
                format!(
                    "{label}{}年{}月{selection}、今日 {}",
                    month.year(),
                    month.month(),
                    japanese_date(today)
                )
                .into()
            }
            _ => return None,
        })
    });
    Calendar::new("delivery-date-ja")
        .accessibility_label("配達日")
        .text_overrides(text)
        .month_picker(false)
        .value(*chosen.read(cx))
        .on_select(move |selection, _, cx| {
            chosen.update(cx, |day, cx| {
                *day = Some(selection.date());
                cx.notify();
            })
        })
}
