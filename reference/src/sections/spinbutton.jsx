import * as React from 'react';
import { SpinButton } from '@fluentui/react-components';
import { CoreCase as Case, Group } from '../shell.jsx';
import { forceFor } from '../force.js';
import { backdropFor } from '../backdrop.js';

/* SpinButton. An Input-like frame (border on ::before, focus underline on
 * ::after) with two step buttons stacked at the trailing edge. */

const APPEARANCES = ['outline', 'underline', 'filled-darker', 'filled-lighter'];
const SIZES = ['small', 'medium'];
const STATES = [
  'rest', 'hover', 'focus', 'disabled', 'readonly', 'invalid',
  'increment-hover', 'increment-pressed', 'decrement-hover', 'decrement-pressed',
  'at-max', 'at-min',
];

const HOVER = { 'data-force-pseudo': 'hover' };
const PRESSED = { 'data-force-pseudo': 'hover active' };
// Pressing a step button puts focus in the field, so the frame is in its
// focused state for as long as the button is held (verified against a real press).
const ROOT_PRESSED = { 'data-force-pseudo': 'hover active focus-within', 'data-case-pad': '2' };

function spin(name, state, props) {
  const f = ['hover', 'focus'].includes(state) ? forceFor('field', state) : { root: {}, inner: {} };
  let root = { ...f.root };
  let inc = {};
  let dec = {};
  // The pointer is over the frame whenever it is over a step button.
  if (state === 'increment-hover') { root = HOVER; inc = HOVER; }
  if (state === 'increment-pressed') { root = ROOT_PRESSED; inc = PRESSED; }
  if (state === 'decrement-hover') { root = HOVER; dec = HOVER; }
  if (state === 'decrement-pressed') { root = ROOT_PRESSED; dec = PRESSED; }
  const value = state === 'at-max' ? 10 : state === 'at-min' ? 0 : 5;
  // filled-lighter sits on Background 3, as in Fluent's Appearance story.
  // Its crop keeps the surface's padding, which is more than a pressed
  // case's own.
  const backdrop = backdropFor(props.appearance);
  return (
    <Case key={name} name={name} bodyStyle={backdrop.body}>
      <SpinButton
        root={{ 'data-case': name, ...root, ...backdrop.root }}
        input={{ ...f.inner, ...(state === 'readonly' ? { readOnly: true } : {}), ...(state === 'invalid' ? { 'aria-invalid': true } : {}) }}
        incrementButton={inc}
        decrementButton={dec}
        min={0}
        max={10}
        value={value}
        onChange={() => {}}
        disabled={state === 'disabled'}
        {...props}
      />
    </Case>
  );
}

function Render() {
  return APPEARANCES.flatMap((appearance) =>
    SIZES.map((size) => (
      <Group key={`${appearance}-${size}`} title={`SpinButton · appearance=${appearance} · size=${size}`}>
        {STATES.map((state) => spin(`spinbutton/${appearance}/${size}/${state}`, state, { appearance, size }))}
      </Group>
    )),
  );
}

export default {
  id: 'spinbutton',
  component: 'SpinButton',
  summary: 'Range 0–10, value 5 (10 in `at-max`, 0 in `at-min`).',
  parts: {
    input: '.fui-SpinButton__input',
    incrementButton: '.fui-SpinButton__incrementButton',
    incrementIcon: '.fui-SpinButton__incrementButton > svg',
    decrementButton: '.fui-SpinButton__decrementButton',
    decrementIcon: '.fui-SpinButton__decrementButton > svg',
  },
  grammar: [
    ['spinbutton/<appearance>/<size>/<state>', 'appearance ∈ `outline`, `underline`, `filled-darker`, `filled-lighter`; size ∈ `small`, `medium` (there is no large); state ∈ `rest`, `hover`, `focus`, `disabled`, `readonly`, `invalid` (`aria-invalid` on the input), `increment-hover`, `increment-pressed`, `decrement-hover`, `decrement-pressed` (the pointer on one step button), `at-max`, `at-min` (the value at a bound, which disables that step button)'],
  ],
  states: '`hover` forces `:hover` on the root; `focus` forces `:focus-within` on the root and `:focus` on the `<input>`; the four step-button states force `:hover` / `:hover:active` on that button and on the root, because the pointer is over both, and the two pressed ones also force `:focus-within` on the root, because pressing a step button focuses the field; `disabled`, `readonly`, `at-max` and `at-min` are real props and values.',
  fidelity: [
    { rest: 'spinbutton/outline/medium/rest', hover: 'spinbutton/outline/medium/hover', focus: 'spinbutton/outline/medium/focus', target: '.fui-SpinButton__input' },
    { rest: 'spinbutton/outline/medium/rest', hover: 'spinbutton/outline/medium/increment-hover', pressed: 'spinbutton/outline/medium/increment-pressed', target: '.fui-SpinButton__incrementButton' },
    { rest: 'spinbutton/filled-darker/small/rest', hover: 'spinbutton/filled-darker/small/decrement-hover', pressed: 'spinbutton/filled-darker/small/decrement-pressed', target: '.fui-SpinButton__decrementButton' },
    { rest: 'spinbutton/underline/medium/rest', hover: 'spinbutton/underline/medium/hover', focus: 'spinbutton/underline/medium/focus', target: '.fui-SpinButton__input' },
  ],
  notes: [
    "**The border is the root's `::before`, not a border on the root.** The root's own border is {{spinbutton/outline/medium/rest#style.borderTopWidth}}; the `::before` is `position: {{spinbutton/outline/medium/rest#before.position}}`, covers the box, and has a {{spinbutton/outline/medium/rest#before.borderTopWidth}} border: `{{spinbutton/outline/medium/rest#before.borderTopColor}}` on top and sides and a darker `{{spinbutton/outline/medium/rest#before.borderBottomColor}}` bottom, radius {{spinbutton/outline/medium/rest#before.borderTopLeftRadius}}. So the input and the step buttons run to the very edge of the {{spinbutton/outline/medium/rest#box.width}}x{{spinbutton/outline/medium/rest#box.height}} box, under the border.",
    "**The focus underline is the root's `::after`**, {{spinbutton/outline/medium/rest#after.height}} tall with a {{spinbutton/outline/medium/rest#after.borderBottomWidth}} `{{spinbutton/outline/medium/rest#after.borderBottomColor}}` bottom border, `transform: {{spinbutton/outline/medium/rest#after.transform}}` at rest and `{{spinbutton/outline/medium/focus#after.transform}}` when focused. Focus also darkens the `::before` border to `{{spinbutton/outline/medium/focus#before.borderTopColor}}` / `{{spinbutton/outline/medium/focus#before.borderBottomColor}}`.",
    "**The two step buttons are stacked, flush with the right edge, and each is half the height.** Increment is {{spinbutton/outline/medium/rest#parts.incrementButton.box.width}}x{{spinbutton/outline/medium/rest#parts.incrementButton.box.height}} at ({{spinbutton/outline/medium/rest#parts.incrementButton.box.x}}, {{spinbutton/outline/medium/rest#parts.incrementButton.box.y}}) with a top-right radius of {{spinbutton/outline/medium/rest#parts.incrementButton.style.borderTopRightRadius}}; decrement is {{spinbutton/outline/medium/rest#parts.decrementButton.box.width}}x{{spinbutton/outline/medium/rest#parts.decrementButton.box.height}} at ({{spinbutton/outline/medium/rest#parts.decrementButton.box.x}}, {{spinbutton/outline/medium/rest#parts.decrementButton.box.y}}) with a bottom-right radius of {{spinbutton/outline/medium/rest#parts.decrementButton.style.borderBottomRightRadius}}. Their padding is not symmetric ({{spinbutton/outline/medium/rest#parts.incrementButton.style.paddingTop|px}}/{{spinbutton/outline/medium/rest#parts.incrementButton.style.paddingRight|px}}/{{spinbutton/outline/medium/rest#parts.incrementButton.style.paddingBottom|px}}/{{spinbutton/outline/medium/rest#parts.incrementButton.style.paddingLeft|px}} and {{spinbutton/outline/medium/rest#parts.decrementButton.style.paddingTop|px}}/{{spinbutton/outline/medium/rest#parts.decrementButton.style.paddingRight|px}}/{{spinbutton/outline/medium/rest#parts.decrementButton.style.paddingBottom|px}}/{{spinbutton/outline/medium/rest#parts.decrementButton.style.paddingLeft|px}}), which pushes the two chevrons towards each other.",
    "**The root is a grid**: `grid-template-columns: {{spinbutton/outline/medium/rest#style.gridTemplateColumns}}`, `grid-template-rows: {{spinbutton/outline/medium/rest#style.gridTemplateRows}}`, column gap {{spinbutton/outline/medium/rest#style.columnGap}}, left padding {{spinbutton/outline/medium/rest#style.paddingLeft}} and no right padding. The width is the `<input>`'s intrinsic width; Fluent sets none.",
    "**Hovering a step button colours only that button, and also puts the field in its hover state.** Button background `{{spinbutton/outline/medium/increment-hover#parts.incrementButton.style.backgroundColor}}`, icon `{{spinbutton/outline/medium/increment-hover#parts.incrementButton.style.color}}`; the other button stays `{{spinbutton/outline/medium/increment-hover#parts.decrementButton.style.color}}`. Pressed: `{{spinbutton/outline/medium/increment-pressed#parts.incrementButton.style.backgroundColor}}`.",
    "**Pressing a step button focuses the field, and the underline turns the pressed brand colour**: `{{spinbutton/outline/medium/increment-pressed#after.borderBottomColor}}` against `{{spinbutton/outline/medium/focus#after.borderBottomColor}}` for plain focus.",
    "**At the bound only one button is disabled.** In `at-max` the increment icon is `{{spinbutton/outline/medium/at-max#parts.incrementButton.style.color}}` with cursor `{{spinbutton/outline/medium/at-max#parts.incrementButton.style.cursor}}` while the decrement stays `{{spinbutton/outline/medium/at-max#parts.decrementButton.style.color}}`; `at-min` is the mirror.",
    "**Invalid** makes the `::before` border `{{spinbutton/outline/medium/invalid#before.borderTopColor}}` on all four sides. **Disabled**: border `{{spinbutton/outline/medium/disabled#before.borderTopColor}}`, background `{{spinbutton/outline/medium/disabled#style.backgroundColor}}`, text `{{spinbutton/outline/medium/disabled#parts.input.style.color}}`.",
    "**Appearances.** `underline`: the `::before` has only a bottom border (top {{spinbutton/underline/medium/rest#before.borderTopWidth}}, bottom {{spinbutton/underline/medium/rest#before.borderBottomWidth}}) and radius {{spinbutton/underline/medium/rest#before.borderTopLeftRadius}}. `filled-darker`: background `{{spinbutton/filled-darker/medium/rest#style.backgroundColor}}`, border `{{spinbutton/filled-darker/medium/rest#before.borderTopColor}}`. `filled-lighter`: background `{{spinbutton/filled-lighter/medium/rest#style.backgroundColor}}`.",
    "**Small** is {{spinbutton/outline/small/rest#box.width}}x{{spinbutton/outline/small/rest#box.height}} at {{spinbutton/outline/small/rest#style.fontSize|px}}/{{spinbutton/outline/small/rest#style.lineHeight|px}}, left padding {{spinbutton/outline/small/rest#style.paddingLeft}}, with {{spinbutton/outline/small/rest#parts.incrementButton.box.width}}x{{spinbutton/outline/small/rest#parts.incrementButton.box.height}} buttons. There is no large.",
  ],
  Render,
};
