import * as React from 'react';
import { Field } from '@fluentui/react-components';
import { DatePicker } from '@fluentui/react-datepicker-compat';
import { CoreCase as Case, Group, Stage } from '../shell.jsx';
import { FIELD_STATES, forceFor } from '../force.js';
import { day, TODAY, SELECTED, WEEK, formatDate, calendarParts } from './_calendar.js';

const APPEARANCES = ['outline', 'underline', 'borderless'];

function Picker({ name, size = 'medium', appearance = 'outline', content = 'date', state, invalid, popup, view }) {
  const f = forceFor('field', state);
  const picker = (
    <DatePicker
      root={{
        'data-case': popup ? undefined : name, 'data-part': popup ? 'trigger' : undefined,
        'data-part-of': popup ? name : undefined, ...f.root,
      }}
      input={f.inner} size={size} underlined={appearance === 'underline'} borderless={appearance === 'borderless'}
      disabled={state === 'disabled'} allowTextInput={state !== 'readonly'} aria-invalid={invalid || undefined}
      today={TODAY} initialPickerDate={TODAY} value={content === 'date' ? SELECTED : undefined}
      minDate={day(4)} maxDate={day(27)} {...WEEK} formatDate={formatDate}
      placeholder="Choose a date" aria-label="Report date" open={!!popup} inlinePopup={popup === 'inline'}
      isMonthPickerVisible={view !== 'day-only'} showMonthPickerAsOverlay={view === 'overlay'}
      showWeekNumbers={view === 'side-by-side'} showCloseButton
      highlightCurrentMonth highlightSelectedMonth positioning={{ autoSize: false }}
      popupSurface={{ 'data-case': popup ? name : undefined, 'data-case-pad': '20' }} />
  );
  return invalid
    ? <Field label="Report date" validationState="error" validationMessage="Choose a date in May.">{picker}</Field>
    : picker;
}

function Render() {
  return (
    <>
      {APPEARANCES.map((appearance) => (
        <Group key={appearance} title={`DatePicker · ${appearance}`}>
          {['small', 'medium', 'large'].flatMap((size) => ['empty', 'date'].flatMap((content) =>
            ['valid', 'invalid'].flatMap((validation) => FIELD_STATES.map((state) => {
              const name = `datepicker/${appearance}/${size}/${content}/${validation}/${state}`;
              return <Case key={name} name={name} bodyStyle={{ width: 330 }}>
                <Picker {...{ name, appearance, size, content, state }} invalid={validation === 'invalid'} />
              </Case>;
            })),
          ))}
        </Group>
      ))}
      <Group title="Open DatePicker">
        {['portal', 'inline'].flatMap((popup) => ['side-by-side', 'day-only', 'overlay'].map((view) => {
          const name = `datepicker/popup/${popup}/${view}/open`;
          return <Stage key={name} name={name} width={525} height={324} padding={18}>
            <div style={{ width: 250 }}><Picker {...{ name, popup, view }} /></div>
          </Stage>;
        }))}
      </Group>
    </>
  );
}

const sample = 'datepicker/outline/medium/date/valid';
export default {
  id: 'datepicker',
  component: 'DatePicker',
  source: { package: '@fluentui/react-datepicker-compat', version: '0.6.42', stability: 'compat' },
  fitViewport: true,
  parts: {
    input: '.fui-Input__input', icon: '.fui-Input__contentAfter', focusLine: '.fui-DatePicker::after',
    calendar: '.fui-DatePicker__calendar', ...calendarParts,
  },
  grammar: [
    ['datepicker/<appearance>/<size>/<content>/<validation>/<state>', 'Closed input. Outline, underline or borderless. Small, medium or large. Empty or 21 May 2025, valid or invalid.'],
    ['datepicker/popup/<mount>/<view>/open', 'Portal or inline popup, with day and month side-by-side, day only, or the month selector available as a calendar overlay. The trigger is an outside part.'],
  ],
  states: 'The input uses fixed en-GB date formatting and a fixed May 2025 calendar. Read-only is the picker-only input (allowTextInput=false). Invalid comes from Field validation. Open is controlled and focus-within is forced on the closed input.',
  fidelity: [{ rest: sample + '/rest', hover: sample + '/hover', focus: sample + '/focus', target: 'input' }],
  notes: [
    "**The popup width follows its calendar.** The portalled side-by-side surface is {{datepicker/popup/portal/side-by-side/open#box.width}}px wide. The day-only surface is {{datepicker/popup/portal/day-only/open#box.width}}px. Its anchor is the whole field frame, recorded as the external trigger.",
    "**Borderless keeps border space.** It leaves {{datepicker/borderless/medium/date/valid/rest#style.borderTopWidth}} at the edge with `{{datepicker/borderless/medium/date/valid/rest#style.borderTopColor}}` paint. The outline border is `{{datepicker/outline/medium/date/valid/rest#style.borderTopColor}}`. The calendar glyph lives in the trailing slot, {{datepicker/outline/medium/date/valid/rest#parts.icon.box.width}}px wide.",
    "**Keyboard focus draws the input’s focus line.** The outline case uses a bottom offset of {{datepicker/outline/medium/date/valid/focus#parts.focusLine.style.bottom}} and a border width of {{datepicker/outline/medium/date/valid/focus#parts.focusLine.style.borderBottomWidth}}.",
  ],
  Render,
};
