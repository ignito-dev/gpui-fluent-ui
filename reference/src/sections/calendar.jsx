import * as React from 'react';
import { Calendar, DateRangeType } from '@fluentui/react-calendar-compat';
import { CoreCase as Case, Group } from '../shell.jsx';
import { forceFor } from '../force.js';
import { day, TODAY, SELECTED, WEEK, calendarParts } from './_calendar.js';

const RANGES = {
  day: DateRangeType.Day, week: DateRangeType.Week, month: DateRangeType.Month, 'work-week': DateRangeType.WorkWeek,
};
const TARGETS = { today: 14, selected: 21, ordinary: 16, disabled: 17 };

function Specimen({ name, view = 'side-by-side', range = 'day', target, state, bounded = true }) {
  const calendar = React.useRef(null);
  React.useLayoutEffect(() => {
    if (view === 'overlay-open') {
      calendar.current.querySelector('.fui-CalendarDay__monthAndYear').click();
    }
    if (view === 'year') {
      calendar.current.querySelector('.fui-CalendarPicker__currentItemButton').click();
    }
  }, [view]);
  const tagDay = (cell, date) => {
    if (!cell || date.getMonth() !== 4 || date.getDate() !== TARGETS[target]) return;
    cell.dataset.part = 'targetDay';
    const { root } = forceFor('self', state);
    if (root['data-force-pseudo']) {
      cell.dataset.forcePseudo = root['data-force-pseudo'];
      if (state !== 'focus') cell.querySelector('button').dataset.forcePseudo = root['data-force-pseudo'];
    }
    if (root['data-force-attr']) cell.dataset.forceAttr = root['data-force-attr'];
    if (state === 'hover') cell.dataset.forceEvent = 'mouseover';
    if (state === 'pressed') cell.dataset.forceEvent = 'mouseover mousedown';
  };
  return (
    <div data-case={name} data-case-pad="4" ref={calendar}>
      <Calendar today={TODAY} value={SELECTED} {...WEEK} dateRangeType={RANGES[range]}
        minDate={bounded ? day(4) : undefined} maxDate={bounded ? day(27) : undefined}
        restrictedDates={bounded ? [day(17)] : undefined}
        showWeekNumbers={view !== 'day-only'} showSixWeeksByDefault
        isDayPickerVisible={view !== 'month-only' && view !== 'year'} isMonthPickerVisible={view !== 'day-only'}
        showMonthPickerAsOverlay={view.startsWith('overlay')} showGoToToday showCloseButton
        highlightSelectedMonth highlightCurrentMonth calendarDayProps={{ customDayCellRef: tagDay }} />
    </div>
  );
}

function Render() {
  return (
    <>
      <Group title="Calendar views">
        {['side-by-side', 'day-only', 'month-only', 'overlay-closed', 'overlay-open', 'year'].map((view) => {
          const name = `calendar/view/${view}/rest`;
          return <Case key={name} name={name}><Specimen name={name} view={view} bounded={view !== 'year'} /></Case>;
        })}
      </Group>
      {Object.keys(RANGES).map((range) => (
        <Group key={range} title={`Calendar · ${range} selection`}>
          {Object.keys(TARGETS).flatMap((target) => (target === 'disabled' ? ['disabled'] : ['rest', 'hover', 'pressed', 'focus']).map((state) => {
            const name = `calendar/${range}/${target}/${state}`;
            return <Case key={name} name={name}><Specimen {...{ name, range, target, state }} /></Case>;
          }))}
        </Group>
      ))}
    </>
  );
}

const sample = 'calendar/day/ordinary';
export default {
  id: 'calendar',
  component: 'Calendar',
  source: { package: '@fluentui/react-calendar-compat', version: '0.4.9', stability: 'compat' },
  parts: {
    calendar: '.fui-Calendar', ...calendarParts, targetButton: '[data-part=targetDay] button',
    inRange: '.fui-CalendarDayGrid__daySelected',
    targetFocus: '[data-part=targetDay]::after', currentPickerButton: '.fui-CalendarPicker__currentItemButton',
    pickerItem: '.fui-CalendarPicker__itemButton', pickerSelection: '.fui-CalendarPicker__selected',
  },
  grammar: [
    ['calendar/view/<view>/rest', 'Side-by-side day and month grids, day only, month only, overlay closed, overlay open, or the year picker.'],
    ['calendar/<range>/<day>/<state>', 'Day, week, month or work-week selection. Targets 14 May (today), 21 May (selected), 16 May (ordinary) and 17 May (restricted). Bounds are 4–27 May 2025.']],
  states: 'Fixed May 2025 with a Monday week start and the four-day first-week rule. The overlay and year views click the real picker controls. Pointer events visit the grid cell so Fluent applies its range styles, while CSS hover and press also match on its button. Keyboard focus is on the grid cell.',
  fidelity: [{
    rest: sample + '/rest', hover: sample + '/hover', pressed: sample + '/pressed', focus: sample + '/focus',
    target: '[data-part=targetDay] button', focusTarget: '[data-part=targetDay]',
  }],
  notes: [
    "**Today lives inside the grid cell.** The today button is {{calendar/day/today/rest#parts.todayButton.box.width}}px wide inside a {{calendar/day/today/rest#parts.todayCell.box.width}}px-wide grid cell. The current date marker and the selected date use separate parts.",
    "**A single selection paints the button. A range paints the cells.** The single-day selection paints the button `{{calendar/day/selected/rest#parts.targetButton.style.backgroundColor}}` inside a cell filled with `{{calendar/day/selected/rest#parts.selectedDay.style.backgroundColor}}`. Week selection paints the inRange cell itself `{{calendar/week/selected/rest#parts.inRange.style.backgroundColor}}`.",
    "**Month and week layout occupy real columns.** The side-by-side Calendar puts the month picker at x={{calendar/view/side-by-side/rest#parts.monthPicker.box.x}} and reserves {{calendar/view/side-by-side/rest#parts.weekNumber.box.width}}px for the week-number column. Out-of-bounds days retain their {{calendar/day/disabled/disabled#parts.targetButton.box.width}}px button boxes.",
  ],
  Render,
};
