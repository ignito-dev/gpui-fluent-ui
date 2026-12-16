import * as React from 'react';
import { Slider } from '@fluentui/react-components';
import { CoreCase as Case, Group } from '../shell.jsx';
import { STATES, forceFor, realProps } from '../force.js';

/* Slider. The hidden range <input> covers the control; the rail is a span
 * whose ::before is the filled part and whose ::after is the step marks; the
 * thumb is a span whose ::before is the ring. */

const SIZES = ['medium', 'small'];
const ORIENTATIONS = ['horizontal', 'vertical'];

function slider(name, state, props) {
  const f = forceFor('slider', state);
  return (
    <Case key={name} name={name}>
      <Slider
        root={{ 'data-case': name, ...f.root }}
        input={f.inner}
        min={0}
        max={100}
        value={50}
        onChange={() => {}}
        {...realProps(state)}
        {...props}
      />
    </Case>
  );
}

function Render() {
  return SIZES.flatMap((size) =>
    ORIENTATIONS.map((orientation) => {
      const base = { size, vertical: orientation === 'vertical' };
      return (
        <Group key={`${size}-${orientation}`} title={`Slider · size=${size} · ${orientation}`}>
          {STATES.map((state) => slider(`slider/${size}/${orientation}/value-50/${state}`, state, base))}
          {slider(`slider/${size}/${orientation}/value-0/rest`, 'rest', { ...base, value: 0 })}
          {slider(`slider/${size}/${orientation}/value-100/rest`, 'rest', { ...base, value: 100 })}
          {slider(`slider/${size}/${orientation}/stepped-50/rest`, 'rest', { ...base, step: 25 })}
          {slider(`slider/${size}/${orientation}/stepped-50/disabled`, 'disabled', { ...base, step: 25 })}
        </Group>
      );
    }),
  );
}

export default {
  id: 'slider',
  component: 'Slider',
  summary: 'Range 0–100. Nothing sizes the slider from outside, so every case is at Fluent\'s own minimum length.',
  parts: {
    rail: '.fui-Slider__rail',
    railMarks: '.fui-Slider__rail::before',
    thumb: '.fui-Slider__thumb',
    thumbInner: '.fui-Slider__thumb::before',
    input: '.fui-Slider__input',
  },
  grammar: [
    ['slider/<size>/<orientation>/value-<n>/<state>', 'size ∈ `medium`, `small`; orientation ∈ `horizontal`, `vertical`; n ∈ `0`, `50`, `100` (of 0–100). All five states at `value-50`; `rest` only at `value-0` and `value-100`'],
    ['slider/<size>/<orientation>/stepped-50/<state>', '`step={25}`, which draws step marks; state ∈ `rest`, `disabled`'],
  ],
  states: '`hover` forces `:hover` on the root and the `<input>`; `pressed` forces `:hover:active`; `focus` forces `:focus-within` on the root and sets `data-fui-focus-within`; `disabled` is the real prop.',
  fidelity: [
    { rest: 'slider/medium/horizontal/value-50/rest', hover: 'slider/medium/horizontal/value-50/hover', pressed: 'slider/medium/horizontal/value-50/pressed', focus: 'slider/medium/horizontal/value-50/focus', target: '.fui-Slider__thumb' },
    { rest: 'slider/small/vertical/value-50/rest', hover: 'slider/small/vertical/value-50/hover', pressed: 'slider/small/vertical/value-50/pressed', focus: 'slider/small/vertical/value-50/focus', target: '.fui-Slider__thumb' },
  ],
  notes: [
    "**The root is a three-by-three grid that reserves half a thumb at each end of the rail.** `grid-template-columns: {{slider/medium/horizontal/value-50/rest#style.gridTemplateColumns}}`, `grid-template-rows: {{slider/medium/horizontal/value-50/rest#style.gridTemplateRows}}`: the rail is {{slider/medium/horizontal/value-50/rest#parts.rail.box.width}}x{{slider/medium/horizontal/value-50/rest#parts.rail.box.height}} starting at x={{slider/medium/horizontal/value-50/rest#parts.rail.box.x}} inside a {{slider/medium/horizontal/value-50/rest#box.width}}x{{slider/medium/horizontal/value-50/rest#box.height}} root (minimum width {{slider/medium/horizontal/value-50/rest#style.minWidth}}). Small: {{slider/small/horizontal/value-50/rest#box.width}}x{{slider/small/horizontal/value-50/rest#box.height}}, rail {{slider/small/horizontal/value-50/rest#parts.rail.box.width}}x{{slider/small/horizontal/value-50/rest#parts.rail.box.height}}.",
    "**The filled part of the rail is a gradient, not an element.** The rail's `background-image` is `{{slider/medium/horizontal/value-50/rest#parts.rail.style.backgroundImage}}`: two colours with a hard stop at the value. There is no progress element to size.",
    "**The thumb does not travel the whole rail.** Its centre is clamped to the inner dot's radius from each end: at value 0 the thumb box starts at x={{slider/medium/horizontal/value-0/rest#parts.thumb.box.x}}, at 50 at x={{slider/medium/horizontal/value-50/rest#parts.thumb.box.x}}, at 100 at x={{slider/medium/horizontal/value-100/rest#parts.thumb.box.x}}, in a root {{slider/medium/horizontal/value-0/rest#box.width}}px wide whose rail runs from x={{slider/medium/horizontal/value-0/rest#parts.rail.box.x}}. The gradient still stops at exactly 0% and 100%. Small: x={{slider/small/horizontal/value-0/rest#parts.thumb.box.x}} and x={{slider/small/horizontal/value-100/rest#parts.thumb.box.x}}.",
    "**The thumb is three things drawn on one {{slider/medium/horizontal/value-50/rest#parts.thumb.box.width}}x{{slider/medium/horizontal/value-50/rest#parts.thumb.box.height}} element.** A brand fill (`{{slider/medium/horizontal/value-50/rest#parts.thumb.style.backgroundColor}}`), an inset box-shadow that paints a ring over it (`{{slider/medium/horizontal/value-50/rest#parts.thumb.style.boxShadow}}`), and a `::before` (part `thumbInner`) with a {{slider/medium/horizontal/value-50/rest#parts.thumbInner.style.borderTopWidth}} `{{slider/medium/horizontal/value-50/rest#parts.thumbInner.style.borderTopColor}}` border round the outside. The visible dot is the fill left inside the ring. Small is {{slider/small/horizontal/value-50/rest#parts.thumb.box.width}}x{{slider/small/horizontal/value-50/rest#parts.thumb.box.height}} with `{{slider/small/horizontal/value-50/rest#parts.thumb.style.boxShadow}}`.",
    "**Hover and pressed recolour the dot and the filled rail together.** Dot: `{{slider/medium/horizontal/value-50/hover#parts.thumb.style.backgroundColor}}` hover, `{{slider/medium/horizontal/value-50/pressed#parts.thumb.style.backgroundColor}}` pressed; the rail gradient uses the same colour. Nothing changes size.",
    "**The focus ring is the root's `::after` and lies inside the root.** {{slider/medium/horizontal/value-50/focus#after.borderTopWidth}} `{{slider/medium/horizontal/value-50/focus#after.borderTopColor}}`, radius {{slider/medium/horizontal/value-50/focus#after.borderTopLeftRadius}}, top/bottom {{slider/medium/horizontal/value-50/focus#after.top}}, left/right {{slider/medium/horizontal/value-50/focus#after.left}}. It surrounds the whole slider, not the thumb.",
    "**Disabled.** Dot `{{slider/medium/horizontal/value-50/disabled#parts.thumb.style.backgroundColor}}`, thumb border `{{slider/medium/horizontal/value-50/disabled#parts.thumbInner.style.borderTopColor}}`, rail `{{slider/medium/horizontal/value-50/disabled#parts.rail.style.backgroundImage}}`.",
    "**Step marks are a second gradient on the rail's `::before`** (part `railMarks`), which is 1px longer than the rail at each end (left {{slider/medium/horizontal/stepped-50/rest#parts.railMarks.style.left}}, right {{slider/medium/horizontal/stepped-50/rest#parts.railMarks.style.right}}): `{{slider/medium/horizontal/stepped-50/rest#parts.railMarks.style.backgroundImage}}`. The marks are gaps in the page colour, not drawn ticks.",
    "**Vertical turns everything a quarter.** {{slider/medium/vertical/value-50/rest#box.width}}x{{slider/medium/vertical/value-50/rest#box.height}}, rail {{slider/medium/vertical/value-50/rest#parts.rail.box.width}}x{{slider/medium/vertical/value-50/rest#parts.rail.box.height}}, gradient `{{slider/medium/vertical/value-50/rest#parts.rail.style.backgroundImage}}` (filled from the bottom), thumb `transform: {{slider/medium/vertical/value-50/rest#parts.thumb.style.transform}}`.",
    "**High contrast.** The dot and the filled rail are `{{high-contrast:slider/medium/horizontal/value-50/rest#parts.thumb.style.backgroundColor}}`, the ring between dot and border is `{{high-contrast:slider/medium/horizontal/value-50/rest#parts.thumb.style.boxShadow}}`.",
  ],
  Render,
};
