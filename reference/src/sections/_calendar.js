import { DayOfWeek, FirstWeekOfYear } from '@fluentui/react-calendar-compat';

// Local calendar dates at noon keep days stable in every browser timezone.
export const day = (date) => new Date(2025, 4, date, 12);
export const TODAY = day(14);
export const SELECTED = day(21);
export const WEEK = {
  firstDayOfWeek: DayOfWeek.Monday,
  firstWeekOfYear: FirstWeekOfYear.FirstFourDayWeek,
};
const format = new Intl.DateTimeFormat('en-GB', { dateStyle: 'medium' });
export const formatDate = (date) => date ? format.format(date) : '';

export const calendarParts = {
  dayPicker: '.fui-CalendarDay', dayHeader: '.fui-CalendarDay__header',
  table: '.fui-CalendarDayGrid__table', weekday: '.fui-CalendarDayGrid__weekDayLabelCell',
  weekNumber: '.fui-CalendarDayGrid__weekNumberCell', divider: '.fui-Calendar__divider',
  monthPicker: '.fui-Calendar__monthPickerWrapper', todayLink: '.fui-Calendar__goTodayButton',
  todayCell: '.fui-CalendarDayGrid__dayCell[aria-current=date]',
  todayButton: '.fui-CalendarDayGrid__dayIsToday', todayMarker: '.fui-CalendarDayGrid__dayTodayMarker',
  selectedDay: '.fui-CalendarDayGrid__daySingleSelected',
  outsideMonth: '.fui-CalendarDayGrid__dayOutsideNavigatedMonth',
  disabledDay: '.fui-CalendarDayGrid__dayOutsideBounds button',
};
