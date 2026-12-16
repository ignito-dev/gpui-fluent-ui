import * as React from 'react';
import { Label } from '@fluentui/react-components';
import { CoreCase as Case, Group } from '../shell.jsx';

/* Label. Not interactive: it has rest and disabled only. */

const SIZES = ['small', 'medium', 'large'];
const WEIGHTS = ['regular', 'semibold'];

function Render() {
  return SIZES.map((size) => (
    <Group key={size} title={`Label · size=${size}`}>
      {WEIGHTS.flatMap((weight) =>
        ['plain', 'required'].flatMap((content) =>
          ['rest', 'disabled'].map((state) => {
            const name = `label/${size}/${weight}/${content}/${state}`;
            return (
              <Case key={name} name={name}>
                <Label data-case={name} size={size} weight={weight} required={content === 'required'} disabled={state === 'disabled'}>
                  Label
                </Label>
              </Case>
            );
          }),
        ),
      )}
    </Group>
  ));
}

export default {
  id: 'label',
  component: 'Label',
  parts: { required: '.fui-Label__required' },
  grammar: [
    ['label/<size>/<weight>/<content>/<state>', 'size ∈ `small`, `medium`, `large`; weight ∈ `regular`, `semibold`; content ∈ `plain`, `required` (the asterisk); state ∈ `rest`, `disabled`'],
  ],
  states: '`rest` and `disabled` (the real `disabled` prop). A Label has no hover, pressed or focus appearance.',
  notes: [
    '**The required asterisk is a separate span with its own colour and a left padding, not a character in the label.** It is `{{label/medium/regular/required/rest#parts.required.style.color}}` (the label is `{{label/medium/regular/required/rest#style.color}}`), padded {{label/medium/regular/required/rest#parts.required.style.paddingLeft}} on the left, and starts {{label/medium/regular/required/rest#parts.required.box.x}}px in. It makes a medium label {{label/medium/regular/required/rest#box.width}}px wide against {{label/medium/regular/plain/rest#box.width}}px.',
    '**A disabled label greys its asterisk too.** Disabled text is `{{label/medium/regular/required/disabled#style.color}}` and the asterisk becomes `{{label/medium/regular/required/disabled#parts.required.style.color}}`, not red.',
    '**`large` is semibold whatever `weight` says.** `large/regular` is font-weight {{label/large/regular/plain/rest#style.fontWeight}} at {{label/large/regular/plain/rest#style.fontSize}}/{{label/large/regular/plain/rest#style.lineHeight}}; `small` is {{label/small/regular/plain/rest#style.fontSize}}/{{label/small/regular/plain/rest#style.lineHeight}} at {{label/small/regular/plain/rest#style.fontWeight}} and `medium` {{label/medium/regular/plain/rest#style.fontSize}}/{{label/medium/regular/plain/rest#style.lineHeight}} at {{label/medium/regular/plain/rest#style.fontWeight}}.',
    '**A Label is an inline `<label>` with no padding or margin** (`display: {{label/medium/regular/plain/rest#style.display}}`), so its box is {{label/medium/regular/plain/rest#box.height}}px tall, not its {{label/medium/regular/plain/rest#style.lineHeight}} line height. The spacing around a label always comes from its parent (Field, Checkbox, Switch).',
  ],
  Render,
};
