import * as React from 'react';
import { SearchBox, Field } from '@fluentui/react-components';
import { CoreCase as Case, Group } from '../shell.jsx';
import { FIELD_STATES, forceFor, realProps } from '../force.js';
import { backdropFor } from '../backdrop.js';

const APPEARANCES = ['outline', 'underline', 'filled-darker', 'filled-lighter', 'filled-darker-shadow', 'filled-lighter-shadow'];
const SIZES = ['small', 'medium', 'large'];

/* The column a search box is laid out in. A box in an error Field is stretched
 * to it; a box on its own is as wide as its content, whatever the column. */
const COLUMN = 246;
/* The room a case has on the page. A medium or a large box is wider than the
 * column, and every box grows when focus opens its trailing slot, the large
 * one to 336px. The room holds all of it, so that no case is painted over by
 * the one after it, as the dismiss button of every focused box used to be. */
const ROOM = 340;

function field(name, size, appearance, content, validation, state) {
  const f = forceFor('field', state);
  const backdrop = backdropFor(appearance);
  const props = {
    size, appearance, value: content === 'empty' ? '' : 'Reports',
    placeholder: 'Search files', 'aria-label': 'Search files',
    root: { 'data-case': name, ...f.root, ...backdrop.root },
    input: { ...f.inner, 'data-force-event': state === 'focus' ? 'focusin' : undefined },
    ...realProps(state),
  };
  const box = <SearchBox {...props} onChange={() => {}} />;
  return (
    <Case key={name} name={name} bodyStyle={{ width: ROOM, ...backdrop.body }}>
      {validation === 'invalid'
        ? (
          <div style={{ width: COLUMN }}>
            <Field validationState="error" {...(backdrop.body ? {} : { label: 'Search files', validationMessage: 'Use letters only.' })}>{box}</Field>
          </div>
        )
        : box}
    </Case>
  );
}

function Render() {
  return (
    <>
      {APPEARANCES.map((appearance) => (
        <Group key={appearance} title={`SearchBox · ${appearance}`}>
          {SIZES.flatMap((size) => ['empty', 'value'].flatMap((content) =>
            ['valid', 'invalid'].flatMap((validation) => FIELD_STATES.map((state) =>
              field(`searchbox/${appearance}/${size}/${content}/${validation}/${state}`,
                size, appearance, content, validation, state),
            )),
          ))}
        </Group>
      ))}
    </>
  );
}

const sample = 'searchbox/outline/medium/empty/valid';
export default {
  id: 'searchbox',
  component: 'SearchBox',
  parts: {
    input: '.fui-SearchBox__input', searchIcon: '.fui-SearchBox__contentBefore',
    clearButton: '.fui-SearchBox__dismiss', trailing: '.fui-SearchBox__contentAfter', focusLine: '::after',
  },
  grammar: [
    ['searchbox/<appearance>/<size>/<content>/<validation>/<state>', 'All Input appearances, with an empty prompt or a fixed value, and either standalone or in an error Field.'],
  ],
  states: 'Focus forces focus-within on the frame and focus on the input. A focusin event also opens the SearchBox trailing slot through its own handler. Hover is on the frame. Disabled, read-only and validation are component or Field props.',
  fidelity: [{ rest: sample + '/rest', hover: sample + '/hover', focus: sample + '/focus', target: 'input' }],
  notes: [
    "**Focus reallocates space to trailing content.** The medium outline input goes from {{searchbox/outline/medium/value/valid/rest#parts.input.box.width}}px at rest to {{searchbox/outline/medium/value/valid/focus#parts.input.box.width}}px with focus. The trailing slot grows from {{searchbox/outline/medium/value/valid/rest#parts.trailing.box.width}} to {{searchbox/outline/medium/value/valid/focus#parts.trailing.box.width}}px, including the clear affordance.",
    "**The search icon and underline belong to the frame.** The icon slot begins at x={{searchbox/outline/medium/value/valid/rest#parts.searchIcon.box.x}}. The focused outline case draws its focus line at bottom {{searchbox/outline/medium/value/valid/focus#parts.focusLine.style.bottom}}.",
    "**Field validation colours the frame.** The normal outline border is `{{searchbox/outline/medium/value/valid/rest#style.borderTopColor}}`; the invalid frame border is `{{searchbox/outline/medium/value/invalid/rest#style.borderTopColor}}`.",
  ],
  Render,
};
