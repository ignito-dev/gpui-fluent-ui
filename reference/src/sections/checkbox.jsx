import * as React from 'react';
import { Checkbox } from '@fluentui/react-components';
import { Case, Group } from '../shell.jsx';
import { CHECKBOX_STATES, forceProps, realStateProps } from '../force.js';

/* Checkbox — one of the four Phase 0 controls. Its cases live in the
 * checked-in reference/manifest.json: do not rename, remove or reorder a case
 * here, and add new ones after the existing ones.
 *
 * The cases after the first 60 were added with the Completion tier:
 *
 *   checkbox/required/…          `required`, as the Required story passes it:
 *                                the label gets the Label's asterisk
 *   checkbox/circular-<value>/…  `shape="circular"`, as the Circular story
 *                                passes it: a round indicator
 *   checkbox/unchecked/medium/label-wrapping/rest
 *                                the LabelWrapping story: a label too long
 *                                for the 400px the checkbox may be wide */

const CHECK_VALUES = { unchecked: false, checked: true, mixed: 'mixed' };
const CHECK_SIZES = ['medium', 'large'];
const LABEL_POSITIONS = ['after', 'before'];

function CheckboxCases() {
  const out = [];
  for (const [valueName, checked] of Object.entries(CHECK_VALUES)) {
    out.push(
      <Group key={`gc-${valueName}`} title={`Checkbox · ${valueName}`}>
        {CHECK_SIZES.flatMap((size) =>
          LABEL_POSITIONS.flatMap((labelPosition) =>
            CHECKBOX_STATES.map((state) => {
              const name = `checkbox/${valueName}/${size}/label-${labelPosition}/${state}`;
              return (
                <Case key={name} name={name}>
                  <Checkbox
                    root={{
                      'data-case': name,
                      ...forceProps('checkbox', state),
                    }}
                    checked={checked}
                    onChange={() => {}}
                    size={size}
                    labelPosition={labelPosition}
                    label="Checkbox"
                    {...realStateProps('checkbox', state)}
                  />
                </Case>
              );
            }),
          ),
        )}
      </Group>,
    );
  }

  const one = (name, state, props) => (
    <Case key={name} name={name}>
      <Checkbox
        root={{ 'data-case': name, ...forceProps('checkbox', state) }}
        onChange={() => {}}
        label="Checkbox"
        {...realStateProps('checkbox', state)}
        {...props}
      />
    </Case>
  );

  // Required: unchecked, each size and label position, at rest and disabled.
  out.push(
    <Group key="gc-required" title="Checkbox · required">
      {CHECK_SIZES.flatMap((size) =>
        LABEL_POSITIONS.flatMap((labelPosition) =>
          ['rest', 'disabled'].map((state) =>
            one(`checkbox/required/${size}/label-${labelPosition}/${state}`, state, {
              required: true,
              checked: false,
              size,
              labelPosition,
            }),
          ),
        ),
      )}
    </Group>,
  );

  // Circular: every value, every state at medium, at rest at large.
  for (const [valueName, checked] of Object.entries(CHECK_VALUES)) {
    out.push(
      <Group key={`gc-circular-${valueName}`} title={`Checkbox · shape=circular, ${valueName}`}>
        {CHECK_SIZES.flatMap((size) =>
          (size === 'medium' ? CHECKBOX_STATES : ['rest']).map((state) =>
            one(`checkbox/circular-${valueName}/${size}/label-after/${state}`, state, {
              shape: 'circular',
              checked,
              size,
            }),
          ),
        )}
      </Group>,
    );
  }

  // Fluent's LabelWrapping story: a label too long for the 400px the
  // checkbox may be wide, which wraps to a second line.
  const wrapping = 'checkbox/unchecked/medium/label-wrapping/rest';
  out.push(
    <Group key="gc-wrapping" title="Checkbox · label wrapping">
      <Case name={wrapping}>
        <Checkbox
          root={{ 'data-case': wrapping }}
          style={{ maxWidth: '400px' }}
          label="Here is an example of a checkbox with a long label and it starts to wrap to a second line"
        />
      </Case>
    </Group>,
  );
  return out;
}

export default {
  id: 'checkbox',
  component: 'Checkbox',
  legacy: true,
  Render: CheckboxCases,
};
