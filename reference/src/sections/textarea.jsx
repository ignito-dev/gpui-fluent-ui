import * as React from 'react';
import { Textarea } from '@fluentui/react-components';
import { CoreCase as Case, Group } from '../shell.jsx';
import { FIELD_STATES, forceFor, realProps } from '../force.js';
import { backdropFor } from '../backdrop.js';

/* Textarea. Same frame as Input, but the root is the bordered element and the
 * focus underline is its ::after. */

const APPEARANCES = ['outline', 'filled-darker', 'filled-lighter', 'filled-darker-shadow', 'filled-lighter-shadow'];
const SIZES = ['small', 'medium', 'large'];

function textarea(name, state, content, props) {
  const f = forceFor('field', state);
  const contentProps =
    content === 'placeholder'
      ? { placeholder: 'Placeholder' }
      : content === 'invalid'
        ? { value: 'Not a valid value', onChange: () => {}, 'aria-invalid': true }
        : { value: 'Value text', onChange: () => {} };
  // The two filled-lighter appearances sit on Background 3, as filled-lighter
  // does in Fluent's Appearance story.
  const backdrop = backdropFor(props.appearance);
  return (
    <Case key={name} name={name} bodyStyle={backdrop.body}>
      <Textarea
        root={{ 'data-case': name, ...f.root, ...backdrop.root }}
        textarea={f.inner}
        {...contentProps}
        {...realProps(state)}
        {...props}
      />
    </Case>
  );
}

function Render() {
  return (
    <>
      {APPEARANCES.map((appearance) => (
        <Group key={appearance} title={`Textarea · appearance=${appearance} · with value`}>
          {SIZES.flatMap((size) =>
            FIELD_STATES.map((state) => textarea(`textarea/${appearance}/${size}/value/${state}`, state, 'value', { appearance, size })),
          )}
        </Group>
      ))}
      <Group title="Textarea · with placeholder · size=medium">
        {APPEARANCES.flatMap((appearance) =>
          FIELD_STATES.map((state) => textarea(`textarea/${appearance}/medium/placeholder/${state}`, state, 'placeholder', { appearance })),
        )}
      </Group>
      <Group title="Textarea · validation error (aria-invalid) · size=medium">
        {APPEARANCES.flatMap((appearance) =>
          ['rest', 'hover', 'focus', 'disabled'].map((state) => textarea(`textarea/${appearance}/medium/invalid/${state}`, state, 'invalid', { appearance })),
        )}
      </Group>
      <Group title="Textarea · resize (outline, medium)">
        {['none', 'both', 'horizontal', 'vertical'].map((resize) => textarea(`textarea/outline/medium/resize-${resize}/rest`, 'rest', 'value', { resize }))}
      </Group>
    </>
  );
}

export default {
  id: 'textarea',
  component: 'Textarea',
  parts: { textarea: '.fui-Textarea__textarea' },
  grammar: [
    ['textarea/<appearance>/<size>/<content>/<state>', 'appearance ∈ `outline`, `filled-darker`, `filled-lighter`, `filled-darker-shadow`, `filled-lighter-shadow` (the two `-shadow` appearances are deprecated in v9 but still shipped); size ∈ `small`, `medium`, `large`; content ∈ `value`, `placeholder`, `invalid` (`aria-invalid`); state ∈ `rest`, `hover`, `focus`, `disabled`, `readonly`. `placeholder` and `invalid` exist at `medium` only; `invalid` has no `readonly`'],
    ['textarea/outline/medium/resize-<none\\|both\\|horizontal\\|vertical>/rest', 'the `resize` prop'],
  ],
  states: '`hover` forces `:hover` on the root; `focus` forces `:focus-within` on the root and `:focus` on the `<textarea>`; `disabled` and `readonly` are the real props. There is no pressed case: Fluent folds `:active` into the focus rule, and a press focuses the field.',
  fidelity: [
    { rest: 'textarea/outline/medium/value/rest', hover: 'textarea/outline/medium/value/hover', focus: 'textarea/outline/medium/value/focus' },
    { rest: 'textarea/filled-darker/medium/value/rest', hover: 'textarea/filled-darker/medium/value/hover', focus: 'textarea/filled-darker/medium/value/focus' },
    { rest: 'textarea/outline/medium/invalid/rest', hover: 'textarea/outline/medium/invalid/hover', focus: 'textarea/outline/medium/invalid/focus' },
  ],
  notes: [
    "**The bordered box is a wrapper `<span>`; the `<textarea>` inside has no border.** The root is `display: {{textarea/outline/medium/value/rest#style.display}}` with a {{textarea/outline/medium/value/rest#style.borderTopWidth}} border, radius {{textarea/outline/medium/value/rest#style.borderTopLeftRadius}} and {{textarea/outline/medium/value/rest#style.paddingBottom}} of bottom padding that keeps text clear of the focus underline. The inner textarea has padding {{textarea/outline/medium/value/rest#parts.textarea.style.paddingTop|px}}/{{textarea/outline/medium/value/rest#parts.textarea.style.paddingRight|px}}/{{textarea/outline/medium/value/rest#parts.textarea.style.paddingBottom|px}}/{{textarea/outline/medium/value/rest#parts.textarea.style.paddingLeft|px}}.",
    "**The bottom border is darker than the other three**: `{{textarea/outline/medium/value/rest#style.borderTopColor}}` on top and sides, `{{textarea/outline/medium/value/rest#style.borderBottomColor}}` on the bottom; hover `{{textarea/outline/medium/value/hover#style.borderTopColor}}` / `{{textarea/outline/medium/value/hover#style.borderBottomColor}}`.",
    "**Focus is an underline that grows from the centre, not a ring.** It is the root's `::after`: `position: {{textarea/outline/medium/value/rest#after.position}}`, {{textarea/outline/medium/value/rest#after.height}} tall with a {{textarea/outline/medium/value/rest#after.borderBottomWidth}} `{{textarea/outline/medium/value/rest#after.borderBottomColor}}` bottom border and bottom radii {{textarea/outline/medium/value/rest#after.borderBottomLeftRadius}}, left/right/bottom {{textarea/outline/medium/value/rest#after.left}}/{{textarea/outline/medium/value/rest#after.right}}/{{textarea/outline/medium/value/rest#after.bottom}} so it sits over the border. At rest it is `transform: {{textarea/outline/medium/value/rest#after.transform}}` (scaleX(0)); focused it is `{{textarea/outline/medium/value/focus#after.transform}}`. The durations are in the Motion section.",
    "**Focus also changes the real border**: sides `{{textarea/outline/medium/value/focus#style.borderTopColor}}`, bottom `{{textarea/outline/medium/value/focus#style.borderBottomColor}}`, plus an outline of {{textarea/outline/medium/value/focus#style.outlineWidth}} {{textarea/outline/medium/value/focus#style.outlineStyle}} `{{textarea/outline/medium/value/focus#style.outlineColor}}` that is invisible here and exists for forced-colors mode.",
    "**Size changes the font and the padding together, and the width is the browser's.** small {{textarea/outline/small/value/rest#box.width}}x{{textarea/outline/small/value/rest#box.height}} at {{textarea/outline/small/value/rest#parts.textarea.style.fontSize|px}}/{{textarea/outline/small/value/rest#parts.textarea.style.lineHeight|px}} with padding {{textarea/outline/small/value/rest#parts.textarea.style.paddingTop|px}}/{{textarea/outline/small/value/rest#parts.textarea.style.paddingRight|px}}/{{textarea/outline/small/value/rest#parts.textarea.style.paddingBottom|px}}/{{textarea/outline/small/value/rest#parts.textarea.style.paddingLeft|px}}; medium {{textarea/outline/medium/value/rest#box.width}}x{{textarea/outline/medium/value/rest#box.height}} at {{textarea/outline/medium/value/rest#parts.textarea.style.fontSize|px}}/{{textarea/outline/medium/value/rest#parts.textarea.style.lineHeight|px}}; large {{textarea/outline/large/value/rest#box.width}}x{{textarea/outline/large/value/rest#box.height}} at {{textarea/outline/large/value/rest#parts.textarea.style.fontSize|px}}/{{textarea/outline/large/value/rest#parts.textarea.style.lineHeight|px}} with padding {{textarea/outline/large/value/rest#parts.textarea.style.paddingTop|px}}/{{textarea/outline/large/value/rest#parts.textarea.style.paddingRight|px}}/{{textarea/outline/large/value/rest#parts.textarea.style.paddingBottom|px}}/{{textarea/outline/large/value/rest#parts.textarea.style.paddingLeft|px}}. Minimum heights of the textarea are {{textarea/outline/small/value/rest#parts.textarea.style.minHeight}} / {{textarea/outline/medium/value/rest#parts.textarea.style.minHeight}} / {{textarea/outline/large/value/rest#parts.textarea.style.minHeight}}. The widths are a `<textarea>`'s default 20 columns in each font; Fluent sets no width.",
    "**Invalid is a red border on all four sides at rest** (`{{textarea/outline/medium/invalid/rest#style.borderTopColor}}` top, `{{textarea/outline/medium/invalid/rest#style.borderBottomColor}}` bottom). Focused and invalid it is `{{textarea/outline/medium/invalid/focus#style.borderTopColor}}` / `{{textarea/outline/medium/invalid/focus#style.borderBottomColor}}`, the same as any focused textarea: the red goes while the field has focus.",
    "**Disabled drops the fill.** Background `{{textarea/outline/medium/value/disabled#style.backgroundColor}}`, border `{{textarea/outline/medium/value/disabled#style.borderTopColor}}` on every side (bottom `{{textarea/outline/medium/value/disabled#style.borderBottomColor}}`), text `{{textarea/outline/medium/value/disabled#parts.textarea.style.color}}`, cursor `{{textarea/outline/medium/value/disabled#parts.textarea.style.cursor}}` on the textarea. Read-only looks like rest: border `{{textarea/outline/medium/value/readonly#style.borderTopColor}}` / `{{textarea/outline/medium/value/readonly#style.borderBottomColor}}`.",
    "**The filled appearances have a transparent border, and the `-shadow` ones add a shadow.** `filled-darker` is `{{textarea/filled-darker/medium/value/rest#style.backgroundColor}}` with border `{{textarea/filled-darker/medium/value/rest#style.borderTopColor}}`; `filled-lighter` is `{{textarea/filled-lighter/medium/value/rest#style.backgroundColor}}`; `filled-darker-shadow` adds `{{textarea/filled-darker-shadow/medium/value/rest#style.boxShadow}}`. The `-shadow` appearances are deprecated in Fluent but still ship.",
    "**`resize` is the CSS property on the textarea** (`{{textarea/outline/medium/resize-none/rest#parts.textarea.style.resize}}`, `{{textarea/outline/medium/resize-both/rest#parts.textarea.style.resize}}`, `{{textarea/outline/medium/resize-horizontal/rest#parts.textarea.style.resize}}`, `{{textarea/outline/medium/resize-vertical/rest#parts.textarea.style.resize}}`); the browser draws the grip, which is in the PNG and is not a Fluent part.",
  ],
  Render,
};
