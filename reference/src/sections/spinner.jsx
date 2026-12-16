import * as React from 'react';
import { Spinner, tokens } from '@fluentui/react-components';
import { CoreCase as Case, Group } from '../shell.jsx';

/* Spinner. Animated: captured with motion on and every animation paused at a
 * stated time (see `freeze`). Built from CSS masks and conic gradients, not SVG. */

const SIZES = ['extra-tiny', 'tiny', 'extra-small', 'small', 'medium', 'large', 'extra-large', 'huge'];
const LABELS = ['no-label', 'label-after', 'label-before', 'label-above', 'label-below'];

function Render() {
  return ['primary', 'inverted'].flatMap((appearance) =>
    SIZES.map((size) => (
      <Group key={`${appearance}-${size}`} title={`Spinner · appearance=${appearance} · size=${size}`}>
        {LABELS.map((labelKind) => {
          const name = `spinner/${appearance}/${size}/${labelKind}`;
          return (
            // `inverted` is drawn for a brand surface; give it one, outside the case element.
            <Case key={name} name={name} bodyStyle={appearance === 'inverted' ? { background: tokens.colorBrandBackground, padding: 8 } : { padding: 8 }}>
              <Spinner
                data-case={name}
                appearance={appearance}
                size={size}
                label={labelKind === 'no-label' ? undefined : 'Loading'}
                labelPosition={labelKind === 'no-label' ? undefined : labelKind.slice(6)}
              />
            </Case>
          );
        })}
      </Group>
    )),
  );
}

export default {
  id: 'spinner',
  component: 'Spinner',
  summary: 'Each `inverted` case sits on a `colorBrandBackground` box with 8px padding, which is not part of the case.',
  parts: {
    spinner: '.fui-Spinner__spinner',
    tail: '.fui-Spinner__spinnerTail',
    tailBefore: '.fui-Spinner__spinnerTail::before',
    tailAfter: '.fui-Spinner__spinnerTail::after',
    label: '.fui-Spinner__label',
  },
  grammar: [
    ['spinner/<appearance>/<size>/<label>', 'appearance ∈ `primary`, `inverted`; size ∈ `extra-tiny`, `tiny`, `extra-small`, `small`, `medium`, `large`, `extra-large`, `huge`; label ∈ `no-label`, `label-after` (the default position), `label-before`, `label-above`, `label-below`'],
  ],
  states: 'None. A Spinner is not interactive.',
  freeze: { atMs: 375, why: 'a quarter of the 1.5s period' },
  notes: [
    "**There is no SVG and no stroke. The ring is a filled square cut to a ring by a radial-gradient mask.** Part `spinner` is {{spinner/primary/medium/no-label#parts.spinner.box.width}}x{{spinner/primary/medium/no-label#parts.spinner.box.height}} with background `{{spinner/primary/medium/no-label#parts.spinner.style.backgroundColor}}` (the track) and `mask-image: {{spinner/primary/medium/no-label#parts.spinner.style.maskImage}}`. The stroke is the opaque band of that mask: about 2px thick up to `small` (`{{spinner/primary/small/no-label#parts.spinner.style.maskImage}}`), 3px from `medium` to `extra-large`, 4px at `huge` (`{{spinner/primary/huge/no-label#parts.spinner.style.maskImage}}`), each inset 1px from the edge with soft 1px edges.",
    "**The moving arc is a child (`tail`) with a conic mask and two conic-gradient wedges.** The tail covers the spinner, is masked by `{{spinner/primary/medium/no-label#parts.tail.style.maskImage}}`, and its `::before` and `::after` each paint `{{spinner/primary/medium/no-label#parts.tailBefore.style.backgroundImage}}`. The arc's length changes because the two wedges rotate at different rates; it is not one arc with a changing dash.",
    "**Four things rotate, all on a 1.5s period.** The spinner turns linearly; the tail and its two pseudo-elements each have their own keyframes and easing, listed in the Motion section with the keyframes themselves. At the frozen instant (375ms, a quarter of the period) the spinner is at `{{spinner/primary/medium/no-label#parts.spinner.style.transform}}` (90°), the tail at `{{spinner/primary/medium/no-label#parts.tail.style.transform}}`, the wedges at `{{spinner/primary/medium/no-label#parts.tailBefore.style.transform}}` and `{{spinner/primary/medium/no-label#parts.tailAfter.style.transform}}`.",
    "**Sizes are four apart**: extra-tiny {{spinner/primary/extra-tiny/no-label#parts.spinner.box.width}}, tiny {{spinner/primary/tiny/no-label#parts.spinner.box.width}}, extra-small {{spinner/primary/extra-small/no-label#parts.spinner.box.width}}, small {{spinner/primary/small/no-label#parts.spinner.box.width}}, medium {{spinner/primary/medium/no-label#parts.spinner.box.width}}, large {{spinner/primary/large/no-label#parts.spinner.box.width}}, extra-large {{spinner/primary/extra-large/no-label#parts.spinner.box.width}}, huge {{spinner/primary/huge/no-label#parts.spinner.box.width}}.",
    "**The label's type depends on the spinner's size.** {{spinner/primary/tiny/label-after#parts.label.style.fontSize|px}}/{{spinner/primary/tiny/label-after#parts.label.style.lineHeight|px}} weight {{spinner/primary/tiny/label-after#parts.label.style.fontWeight}} up to `small`; {{spinner/primary/medium/label-after#parts.label.style.fontSize|px}}/{{spinner/primary/medium/label-after#parts.label.style.lineHeight|px}} weight {{spinner/primary/medium/label-after#parts.label.style.fontWeight}} from `medium` to `extra-large`; {{spinner/primary/huge/label-after#parts.label.style.fontSize|px}}/{{spinner/primary/huge/label-after#parts.label.style.lineHeight|px}} weight {{spinner/primary/huge/label-after#parts.label.style.fontWeight}} at `huge`. The gap to the spinner is {{spinner/primary/medium/label-after#style.columnGap}} in either direction, and the label is centred on the spinner (y={{spinner/primary/medium/label-after#parts.label.box.y}} in a {{spinner/primary/medium/label-after#box.height}}px row).",
    "**`inverted`** is a `{{spinner/inverted/medium/no-label#parts.spinner.style.backgroundColor}}` track with a `{{spinner/inverted/medium/no-label#parts.tail.style.color}}` arc and a `{{spinner/inverted/medium/label-after#parts.label.style.color}}` label; primary is `{{spinner/primary/medium/no-label#parts.spinner.style.backgroundColor}}` and `{{spinner/primary/medium/no-label#parts.tail.style.color}}`.",
    "**In high contrast the track disappears**: it is `{{high-contrast:spinner/primary/medium/no-label#parts.spinner.style.backgroundColor}}`, the page colour, and the arc is `{{high-contrast:spinner/primary/medium/no-label#parts.tail.style.color}}`.",
  ],
  Render,
};
