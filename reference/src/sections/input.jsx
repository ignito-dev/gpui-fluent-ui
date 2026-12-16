import * as React from 'react';
import { Input, Button, Text } from '@fluentui/react-components';
import { PersonRegular, MicRegular } from '@fluentui/react-icons';
import { Case, Group } from '../shell.jsx';
import { INPUT_STATES, forceProps, realStateProps } from '../force.js';
import { backdropFor } from '../backdrop.js';

/* Input — one of the four Phase 0 controls. Its cases live in the checked-in
 * reference/manifest.json, which is written only when all four are captured
 * together (`--sections legacy`): a change here is captured that way. */

const INPUT_APPEARANCES = ['outline', 'underline', 'filled-darker', 'filled-lighter'];
const INPUT_SIZES = ['small', 'medium', 'large'];

/* What Fluent's ContentBeforeAfter story puts in the two slots: a decorative
 * icon before, a small transparent button after, and a presentational text
 * (`Text size={400}`) on both sides. The icons are the unsized drawings, as
 * the story passes them, which the slot sizes: 16, 20 and 24px by the
 * field's size. */
const SLOTS = {
  'content-before': { contentBefore: <PersonRegular /> },
  'content-after': {
    contentAfter: <Button appearance="transparent" icon={<MicRegular />} size="small" aria-label="Enter by voice" />,
  },
  'content-before-after': { contentBefore: <Text size={400}>$</Text>, contentAfter: <Text size={400}>.00</Text> },
};
// size, what is in the slots, state.
const SLOT_CASES = [
  ['medium', 'content-before', 'rest'],
  ['medium', 'content-before', 'disabled'],
  ['medium', 'content-after', 'rest'],
  ['medium', 'content-before-after', 'rest'],
  ['medium', 'content-before-after', 'disabled'],
  ['small', 'content-before', 'rest'],
  ['large', 'content-before', 'rest'],
];

function inputCase(name, state, content, props = {}) {
  const contentProps =
    content === 'placeholder'
      ? { placeholder: 'Placeholder' }
      : content === 'invalid'
        ? { value: 'Not a valid value', onChange: () => {} }
        : { value: 'Value text', onChange: () => {} };
  const invalid = content === 'invalid' ? { 'aria-invalid': true } : {};
  // filled-lighter sits on Background 3, as in Fluent's Appearance story.
  const backdrop = backdropFor(props.appearance);
  return (
    <Case key={name} name={name} bodyStyle={backdrop.body}>
      <Input
        root={{
          'data-case': name,
          ...forceProps('input', state),
          ...backdrop.root,
        }}
        {...contentProps}
        {...invalid}
        {...realStateProps('input', state)}
        {...props}
      />
    </Case>
  );
}

function InputCases() {
  const out = [];

  for (const appearance of INPUT_APPEARANCES) {
    out.push(
      <Group key={`gi-${appearance}`} title={`Input · appearance=${appearance} · with value`}>
        {INPUT_SIZES.flatMap((size) =>
          INPUT_STATES.map((state) =>
            inputCase(`input/${appearance}/${size}/value/${state}`, state, 'value', {
              appearance,
              size,
            }),
          ),
        )}
      </Group>,
    );
  }

  out.push(
    <Group key="gi-placeholder" title="Input · with placeholder · size=medium">
      {INPUT_APPEARANCES.flatMap((appearance) =>
        INPUT_STATES.map((state) =>
          inputCase(`input/${appearance}/medium/placeholder/${state}`, state, 'placeholder', {
            appearance,
          }),
        ),
      )}
    </Group>,
  );

  out.push(
    <Group key="gi-invalid" title="Input · validation error (aria-invalid) · size=medium">
      {INPUT_APPEARANCES.flatMap((appearance) =>
        ['rest', 'hover', 'focus', 'disabled'].map((state) =>
          inputCase(`input/${appearance}/medium/invalid/${state}`, state, 'invalid', { appearance }),
        ),
      )}
    </Group>,
  );

  out.push(
    <Group key="gi-sizes-extra" title="Input · appearance=outline · placeholder / invalid at small + large">
      {['small', 'large'].flatMap((size) => [
        inputCase(`input/outline/${size}/placeholder/rest`, 'rest', 'placeholder', { size }),
        inputCase(`input/outline/${size}/invalid/rest`, 'rest', 'invalid', { size }),
      ])}
    </Group>,
  );

  out.push(
    <Group key="gi-slots" title="Input · appearance=outline · contentBefore / contentAfter">
      {SLOT_CASES.map(([size, slots, state]) =>
        inputCase(`input/outline/${size}/${slots}/${state}`, state, 'value', { size, ...SLOTS[slots] }),
      )}
    </Group>,
  );

  return out;
}

export default {
  id: 'input',
  component: 'Input',
  legacy: true,
  Render: InputCases,
};
