import * as React from 'react';
import { Tooltip, Button } from '@fluentui/react-components';
import { Group, Stage } from '../shell.jsx';

/* Tooltip, captured visible. The case element is the tooltip surface, which
 * Fluent portals to <body>; its trigger is the part `trigger`. */

const POSITIONS = ['above', 'below', 'before', 'after'];
// Where the trigger sits in its stage so the tooltip lands inside it.
const PLACE = {
  above: { align: 'flex-end', justify: 'center' },
  below: { align: 'flex-start', justify: 'center' },
  before: { align: 'center', justify: 'flex-end' },
  after: { align: 'center', justify: 'flex-start' },
};

function Render() {
  return ['normal', 'inverted'].flatMap((appearance) =>
    ['plain', 'arrow'].map((arrow) => (
      <Group key={`${appearance}-${arrow}`} title={`Tooltip · appearance=${appearance} · ${arrow}`}>
        {POSITIONS.map((position) => {
          const name = `tooltip/${appearance}/${arrow}/${position}`;
          return (
            <Stage key={name} name={name} width={260} height={96} {...PLACE[position]}>
              <Tooltip
                visible
                relationship="description"
                appearance={appearance}
                withArrow={arrow === 'arrow'}
                positioning={position}
                content={{ children: 'Tooltip text', 'data-case': name, 'data-case-pad': '12' }}
              >
                <Button data-part-of={name} data-part="trigger">Trigger</Button>
              </Tooltip>
            </Stage>
          );
        })}
      </Group>
    )),
  );
}

export default {
  id: 'tooltip',
  component: 'Tooltip',
  fitViewport: true,
  summary: 'Each tooltip is shown (`visible`) next to a default `Button` labelled `Trigger`. The PNG of a case is the union of the tooltip and its trigger, padded by 12px for the shadow.',
  parts: {
    arrow: ':scope > div',
    arrowShape: ':scope > div::before',
  },
  grammar: [
    ['tooltip/<appearance>/<arrow>/<position>', 'appearance ∈ `normal`, `inverted`; arrow ∈ `plain`, `arrow` (`withArrow`); position ∈ `above` (the default), `below`, `before`, `after`. The case element is the tooltip; part `trigger` is the button it points at, with `box.x` / `box.y` giving the trigger\'s offset from the tooltip\'s top-left corner'],
  ],
  states: 'One: visible. The real `visible` prop; nothing is forced.',
  notes: [
    "**The padding is not symmetric.** {{tooltip/normal/plain/above#style.paddingTop|px}}/{{tooltip/normal/plain/above#style.paddingRight|px}}/{{tooltip/normal/plain/above#style.paddingBottom|px}}/{{tooltip/normal/plain/above#style.paddingLeft|px}} inside a {{tooltip/normal/plain/above#style.borderTopWidth}} border, at {{tooltip/normal/plain/above#style.fontSize|px}}/{{tooltip/normal/plain/above#style.lineHeight|px}}: a one-line tooltip is {{tooltip/normal/plain/above#box.height}}px tall. Radius {{tooltip/normal/plain/above#style.borderTopLeftRadius}}, maximum width {{tooltip/normal/plain/above#style.maxWidth}}.",
    "**The shadow is a filter, not a box-shadow**: `filter: {{tooltip/normal/plain/above#style.filter}}`, with `box-shadow: {{tooltip/normal/plain/above#style.boxShadow}}`. A drop-shadow follows the arrow's outline too; a box-shadow on the rectangle would not.",
    "**4px from the trigger without an arrow, 10px with one.** Above: the tooltip is {{tooltip/normal/plain/above#box.height}}px tall and the trigger's top is at y={{tooltip/normal/plain/above#parts.trigger.box.y}} without an arrow and y={{tooltip/normal/arrow/above#parts.trigger.box.y}} with one. After: the 96px trigger is at x={{tooltip/normal/plain/after#parts.trigger.box.x}} without an arrow and x={{tooltip/normal/arrow/after#parts.trigger.box.x}} with one. The tooltip is centred on the trigger in the other axis (the trigger starts at x={{tooltip/normal/plain/above#parts.trigger.box.x}} under a {{tooltip/normal/plain/above#box.width}}px tooltip).",
    "**The arrow is a rotated square behind the surface, not a triangle.** {{tooltip/normal/arrow/above#parts.arrow.style.width}} square (6px × √2), `transform: {{tooltip/normal/arrow/above#parts.arrow.style.transform}}`, `z-index: {{tooltip/normal/arrow/above#parts.arrow.style.zIndex}}`, one corner rounded ({{tooltip/normal/arrow/above#parts.arrow.style.borderBottomLeftRadius}}), pushed {{tooltip/normal/arrow/above#parts.arrow.style.bottom}} out of the edge it points from. Its rotated bounding box is {{tooltip/normal/arrow/above#parts.arrow.box.width}}x{{tooltip/normal/arrow/above#parts.arrow.box.height}} at ({{tooltip/normal/arrow/above#parts.arrow.box.x}}, {{tooltip/normal/arrow/above#parts.arrow.box.y}}). Its border is a separate `::before` (part `arrowShape`) with margin {{tooltip/normal/arrow/above#parts.arrowShape.style.marginTop}}, which only shows in high contrast.",
    "**It is positioned with a transform.** The surface is `position: {{tooltip/normal/plain/above#style.position}}` at the top-left of a portal and moved by `transform: {{tooltip/normal/plain/above#style.transform}}`; the translate is page coordinates and means nothing outside this page. Use the `trigger` part's box for the offset.",
    "**`inverted`** is `{{tooltip/inverted/arrow/below#style.backgroundColor}}` with `{{tooltip/inverted/arrow/below#style.color}}` text; normal is `{{tooltip/normal/plain/above#style.backgroundColor}}` with `{{tooltip/normal/plain/above#style.color}}`. In high contrast the border becomes `{{high-contrast:tooltip/normal/plain/above#style.borderTopColor}}` on `{{high-contrast:tooltip/normal/plain/above#style.backgroundColor}}`.",
  ],
  Render,
};
