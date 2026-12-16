import * as React from 'react';
import { Switch } from '@fluentui/react-components';
import { CoreCase as Case, Group } from '../shell.jsx';
import { STATES, forceFor, realProps } from '../force.js';

/* Switch. The hidden <input> owns :hover / :active / :checked; the track is
 * `.fui-Switch__indicator` and the thumb is the SVG circle inside it, moved
 * with a transform. */

const VALUES = { unchecked: false, checked: true };
const SIZES = ['medium', 'small'];
const LABELS = ['label-after', 'label-before', 'label-above', 'no-label'];

/* Fluent's LabelWrapping story: a label too long for the 400px the switch
 * may be wide, which wraps to a second line. */
const WRAPPING = 'switch/unchecked/medium/label-wrapping/rest';

/* Required: Fluent's Required story is `<Switch required label="…" />`. The
 * switch hands `required` (and `disabled`) to its Label, which draws the
 * asterisk after the text. It changes nothing else, so the cases are an
 * unchecked switch at rest and disabled, at each size and label position. */
const REQUIRED_LABELS = ['label-after', 'label-before', 'label-above'];
const REQUIRED_STATES = ['rest', 'disabled'];

function Required() {
  return SIZES.map((size) => (
    <Group key={`required-${size}`} title={`Switch · required · size=${size}`}>
      {REQUIRED_LABELS.flatMap((labelKind) =>
        REQUIRED_STATES.map((state) => {
          const name = `switch/required/${size}/${labelKind}/${state}`;
          return (
            <Case key={name} name={name}>
              <Switch
                root={{ 'data-case': name }}
                required
                checked={false}
                onChange={() => {}}
                size={size}
                label="Switch"
                labelPosition={labelKind.slice(6)}
                {...realProps(state)}
              />
            </Case>
          );
        }),
      )}
    </Group>
  ));
}

function Render() {
  return [
    ...Values(),
    ...Required(),
    <Group key="wrapping" title="Switch · label wrapping">
      <Case name={WRAPPING}>
        <Switch
          root={{ 'data-case': WRAPPING }}
          style={{ maxWidth: '400px' }}
          label="Here is an example of a Switch with a long label and it starts to wrap to a second line."
        />
      </Case>
    </Group>,
  ];
}

function Values() {
  return Object.entries(VALUES).flatMap(([valueName, checked]) =>
    SIZES.map((size) => (
      <Group key={`${valueName}-${size}`} title={`Switch · ${valueName} · size=${size}`}>
        {LABELS.flatMap((labelKind) =>
          STATES.map((state) => {
            const name = `switch/${valueName}/${size}/${labelKind}/${state}`;
            const f = forceFor('hidden-input', state);
            return (
              <Case key={name} name={name}>
                <Switch
                  root={{ 'data-case': name, ...f.root }}
                  input={f.inner}
                  checked={checked}
                  onChange={() => {}}
                  size={size}
                  label={labelKind === 'no-label' ? undefined : 'Switch'}
                  labelPosition={labelKind === 'no-label' ? undefined : labelKind.slice(6)}
                  {...realProps(state)}
                />
              </Case>
            );
          }),
        )}
      </Group>
    )),
  );
}

export default {
  id: 'switch',
  component: 'Switch',
  parts: {
    indicator: '.fui-Switch__indicator',
    thumb: '.fui-Switch__indicator > *',
    label: '.fui-Switch__label',
    required: '.fui-Switch__label > .fui-Label__required',
    input: '.fui-Switch__input',
  },
  grammar: [
    ['switch/<value>/<size>/<label>/<state>', 'value ∈ `unchecked`, `checked`; size ∈ `medium`, `small`; label ∈ `label-after` (the default), `label-before`, `label-above`, `no-label`; state ∈ `rest`, `hover`, `pressed`, `focus`, `disabled`'],
    ['switch/required/<size>/<label>/<state>', 'an unchecked switch with `required`, as Fluent\'s Required story composes it; size ∈ `medium`, `small`; label ∈ `label-after`, `label-before`, `label-above`; state ∈ `rest`, `disabled`'],
    ['switch/unchecked/medium/label-wrapping/rest', 'Fluent’s LabelWrapping story: `maxWidth: 400px` on the root and a label too long for it, which wraps to a second line.'],
  ],
  states: '`hover` forces `:hover` on the hidden `<input>` (and the root); `pressed` forces `:hover:active` on both; `focus` forces `:focus-within` on the root and sets `data-fui-focus-within`; `disabled` is the real prop. Part `indicator` is the track and `thumb` is the circle; the thumb\'s `box.x` already includes its transform.',
  fidelity: [
    { rest: 'switch/unchecked/medium/label-after/rest', hover: 'switch/unchecked/medium/label-after/hover', pressed: 'switch/unchecked/medium/label-after/pressed', focus: 'switch/unchecked/medium/label-after/focus', target: '.fui-Switch__input' },
    { rest: 'switch/checked/medium/label-after/rest', hover: 'switch/checked/medium/label-after/hover', pressed: 'switch/checked/medium/label-after/pressed', focus: 'switch/checked/medium/label-after/focus', target: '.fui-Switch__input' },
    { rest: 'switch/checked/small/label-above/rest', hover: 'switch/checked/small/label-above/hover', focus: 'switch/checked/small/label-above/focus', target: '.fui-Switch__input' },
  ],
  notes: [
    "**The track is {{switch/unchecked/medium/label-after/rest#parts.indicator.box.width}}x{{switch/unchecked/medium/label-after/rest#parts.indicator.box.height}} with {{switch/unchecked/medium/label-after/rest#parts.indicator.style.marginTop}} of margin on every side, so the control is {{switch/unchecked/medium/label-after/rest#box.height}}px tall** ({{switch/unchecked/medium/no-label/rest#box.width}}x{{switch/unchecked/medium/no-label/rest#box.height}} with no label). `small` is a {{switch/checked/small/label-after/rest#parts.indicator.box.width}}x{{switch/checked/small/label-after/rest#parts.indicator.box.height}} track in a {{switch/checked/small/label-after/rest#box.height}}px control with a {{switch/checked/small/label-after/rest#parts.label.style.fontSize|px}}/{{switch/checked/small/label-after/rest#parts.label.style.lineHeight|px}} label.",
    "**The thumb is an SVG circle icon sized by the track's font-size, not a styled div.** The track has `font-size: {{switch/unchecked/medium/label-after/rest#parts.indicator.style.fontSize}}`, which makes the thumb {{switch/unchecked/medium/label-after/rest#parts.thumb.box.width}}x{{switch/unchecked/medium/label-after/rest#parts.thumb.box.height}}; it sits at x={{switch/unchecked/medium/label-after/rest#parts.thumb.box.x}}, 1px inside the track at x={{switch/unchecked/medium/label-after/rest#parts.indicator.box.x}}, and is coloured by `currentColor`. Small: `font-size: {{switch/checked/small/label-after/rest#parts.indicator.style.fontSize}}`, a {{switch/checked/small/label-after/rest#parts.thumb.box.width}}x{{switch/checked/small/label-after/rest#parts.thumb.box.height}} thumb.",
    "**Checked moves the thumb with a transform.** `transform: {{switch/checked/medium/label-after/rest#parts.thumb.style.transform}}` (20px) at medium, `{{switch/checked/small/label-after/rest#parts.thumb.style.transform}}` at small. The transition is in the Motion section.",
    "**Unchecked is an outline, checked is a fill.** Unchecked: background `{{switch/unchecked/medium/label-after/rest#parts.indicator.style.backgroundColor}}`, {{switch/unchecked/medium/label-after/rest#parts.indicator.style.borderTopWidth}} border `{{switch/unchecked/medium/label-after/rest#parts.indicator.style.borderTopColor}}`, thumb `{{switch/unchecked/medium/label-after/rest#parts.thumb.style.color}}`. Checked: background `{{switch/checked/medium/label-after/rest#parts.indicator.style.backgroundColor}}`, border `{{switch/checked/medium/label-after/rest#parts.indicator.style.borderTopColor}}` (still {{switch/checked/medium/label-after/rest#parts.indicator.style.borderTopWidth}} wide, so the track does not change size), thumb `{{switch/checked/medium/label-after/rest#parts.thumb.style.color}}`.",
    "**Hover and pressed darken whichever of border or fill is showing.** Unchecked border and thumb: `{{switch/unchecked/medium/label-after/hover#parts.indicator.style.borderTopColor}}` hover, `{{switch/unchecked/medium/label-after/pressed#parts.indicator.style.borderTopColor}}` pressed. Checked fill: `{{switch/checked/medium/label-after/hover#parts.indicator.style.backgroundColor}}` hover, `{{switch/checked/medium/label-after/pressed#parts.indicator.style.backgroundColor}}` pressed.",
    "**Disabled.** Unchecked: border `{{switch/unchecked/medium/label-after/disabled#parts.indicator.style.borderTopColor}}`, thumb `{{switch/unchecked/medium/label-after/disabled#parts.thumb.style.color}}`. Checked: fill `{{switch/checked/medium/label-after/disabled#parts.indicator.style.backgroundColor}}`, thumb `{{switch/checked/medium/label-after/disabled#parts.thumb.style.color}}`. Label `{{switch/unchecked/medium/label-after/disabled#parts.label.style.color}}`.",
    "**The label is part of the control and has its own padding**: {{switch/unchecked/medium/label-after/rest#parts.label.style.paddingTop|px}}/{{switch/unchecked/medium/label-after/rest#parts.label.style.paddingRight|px}}/{{switch/unchecked/medium/label-after/rest#parts.label.style.paddingBottom|px}}/{{switch/unchecked/medium/label-after/rest#parts.label.style.paddingLeft|px}} after the track, {{switch/unchecked/medium/label-before/rest#parts.label.style.paddingTop|px}}/{{switch/unchecked/medium/label-before/rest#parts.label.style.paddingRight|px}}/{{switch/unchecked/medium/label-before/rest#parts.label.style.paddingBottom|px}}/{{switch/unchecked/medium/label-before/rest#parts.label.style.paddingLeft|px}} before it, {{switch/unchecked/medium/label-above/rest#parts.label.style.paddingTop|px}}/{{switch/unchecked/medium/label-above/rest#parts.label.style.paddingRight|px}}/{{switch/unchecked/medium/label-above/rest#parts.label.style.paddingBottom|px}}/{{switch/unchecked/medium/label-above/rest#parts.label.style.paddingLeft|px}} above it. `label-above` is a column {{switch/unchecked/medium/label-above/rest#box.width}}x{{switch/unchecked/medium/label-above/rest#box.height}} whose track margin is {{switch/unchecked/medium/label-above/rest#parts.indicator.style.marginTop}} on top.",
    "**The focus ring is the root's `::after`, around track and label together**: {{switch/checked/medium/label-after/focus#after.borderTopWidth}} `{{switch/checked/medium/label-after/focus#after.borderTopColor}}`, radius {{switch/checked/medium/label-after/focus#after.borderTopLeftRadius}}, offset {{switch/checked/medium/label-after/focus#after.top}}, so it lies just outside the {{switch/checked/medium/label-after/focus#box.width}}x{{switch/checked/medium/label-after/focus#box.height}} root.",
    "**`required` is drawn by the label, and only there.** The label gains a `*` in its own font: a span {{switch/required/medium/label-after/rest#parts.required.box.width}}px wide whose first {{switch/required/medium/label-after/rest#parts.required.style.paddingLeft}} is padding, coloured `{{switch/required/medium/label-after/rest#parts.required.style.color}}` and `{{switch/required/medium/label-after/disabled#parts.required.style.color}}` when the switch is disabled. The switch is {{switch/required/medium/label-after/rest#box.width}}px wide against {{switch/unchecked/medium/label-after/rest#box.width}}px without it; the track, the thumb and the height are those of the plain switch.",
    "**High contrast.** The checked track is `{{high-contrast:switch/checked/medium/label-after/rest#parts.indicator.style.backgroundColor}}` with a `{{high-contrast:switch/checked/medium/label-after/rest#parts.indicator.style.borderTopColor}}` border and a `{{high-contrast:switch/checked/medium/label-after/rest#parts.thumb.style.color}}` thumb; disabled is `{{high-contrast:switch/checked/medium/label-after/disabled#parts.thumb.style.color}}`.",
  ],
  Render,
};
