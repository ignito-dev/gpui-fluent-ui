import * as React from 'react';
import { ProgressBar } from '@fluentui/react-components';
import { CoreCase as Case, Group } from '../shell.jsx';

/* ProgressBar. The indeterminate bar animates: captured with motion on and the
 * animation paused at a stated time (see `freeze`). */

const THICKNESSES = ['medium', 'large'];
const SHAPES = ['rounded', 'square'];
const COLORS = ['brand', 'error', 'warning', 'success'];
const VALUES = { 'determinate-0': 0, 'determinate-40': 0.4, 'determinate-100': 1, indeterminate: undefined };

function Render() {
  return THICKNESSES.flatMap((thickness) =>
    SHAPES.map((shape) => (
      <Group key={`${thickness}-${shape}`} title={`ProgressBar · thickness=${thickness} · shape=${shape}`}>
        {COLORS.flatMap((color) =>
          Object.entries(VALUES).map(([valueName, value]) => {
            const name = `progressbar/${thickness}/${shape}/${color}/${valueName}`;
            return (
              <Case key={name} name={name} bodyStyle={{ width: 240 }}>
                <ProgressBar data-case={name} thickness={thickness} shape={shape} color={color} value={value} max={1} />
              </Case>
            );
          }),
        )}
      </Group>
    )),
  );
}

export default {
  id: 'progressbar',
  component: 'ProgressBar',
  summary: 'Every bar sits in a 240px-wide box.',
  parts: { bar: '.fui-ProgressBar__bar' },
  grammar: [
    ['progressbar/<thickness>/<shape>/<color>/<value>', 'thickness ∈ `medium`, `large`; shape ∈ `rounded`, `square`; color ∈ `brand`, `error`, `warning`, `success`; value ∈ `determinate-0`, `determinate-40`, `determinate-100` (`value` 0, 0.4, 1 of `max` 1), `indeterminate` (no `value`)'],
  ],
  states: 'None. A ProgressBar is not interactive.',
  freeze: { atMs: 750, why: 'a quarter of the indeterminate bar\'s 3s period, where its `translate` is exactly 0% and it sits at the left end of the track' },
  notes: [
    "**The bar is {{progressbar/medium/rounded/brand/determinate-40#box.height}}px thick, {{progressbar/large/rounded/brand/determinate-40#box.height}}px at `large`.** The track is `{{progressbar/medium/rounded/brand/determinate-40#style.backgroundColor}}` and clips the bar (`overflow: {{progressbar/medium/rounded/brand/determinate-40#style.overflowX}}`); `rounded` is radius {{progressbar/medium/rounded/brand/determinate-40#style.borderTopLeftRadius}} on both track and bar, `square` is {{progressbar/medium/square/brand/determinate-40#style.borderTopLeftRadius}}.",
    "**Determinate is a width.** At 40% the bar is {{progressbar/medium/rounded/brand/determinate-40#parts.bar.box.width}}px of {{progressbar/medium/rounded/brand/determinate-40#box.width}}; at 0 it is {{progressbar/medium/rounded/brand/determinate-0#parts.bar.box.width}}px and at 100 {{progressbar/medium/rounded/brand/determinate-100#parts.bar.box.width}}px. Changes animate the width; the transition is in the Motion section.",
    "**Indeterminate is a fixed-width bar that slides, with soft ends.** The bar is `max-width: {{progressbar/medium/rounded/brand/indeterminate#parts.bar.style.maxWidth}}` ({{progressbar/medium/rounded/brand/indeterminate#parts.bar.box.width}}px here), brand-filled, with `background-image: {{progressbar/medium/rounded/brand/indeterminate#parts.bar.style.backgroundImage}}` painted over the fill: the track colour at both ends fading to clear in the middle, which is what makes the ends look faded.",
    "**The slide is a Web Animation on the `translate` property, not a CSS keyframe animation and not `left`.** It runs from `translate: -100%` to `300%` of the bar's own width over 3000ms, linear, forever (recorded in the Motion section from the page's `element.animate` calls). The reference freezes it at 750ms, where `translate` is `{{progressbar/medium/rounded/brand/indeterminate#parts.bar.style.translate}}` (zero, but for the rounding of the easing solver) and the bar's left edge is at x={{progressbar/medium/rounded/brand/indeterminate#parts.bar.box.x}}.",
    "**Colours.** brand `{{progressbar/medium/rounded/brand/determinate-40#parts.bar.style.backgroundColor}}`, error `{{progressbar/medium/rounded/error/determinate-40#parts.bar.style.backgroundColor}}`, warning `{{progressbar/medium/rounded/warning/determinate-40#parts.bar.style.backgroundColor}}`, success `{{progressbar/medium/rounded/success/determinate-40#parts.bar.style.backgroundColor}}`. The track never changes.",
    "**In high contrast the track is the page colour**: track `{{high-contrast:progressbar/medium/rounded/brand/determinate-40#style.backgroundColor}}`, bar `{{high-contrast:progressbar/medium/rounded/brand/determinate-40#parts.bar.style.backgroundColor}}`. Only the filled part is visible.",
  ],
  Render,
};
