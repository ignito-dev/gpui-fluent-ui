import * as React from 'react';
import { Popover, PopoverTrigger, PopoverSurface, Button } from '@fluentui/react-components';
import { Group, Stage } from '../shell.jsx';

/* Popover, captured open. The case element is the PopoverSurface, which Fluent
 * portals to <body>; its trigger is the part `trigger`. */

const APPEARANCES = ['default', 'brand', 'inverted'];
const SIZES = ['small', 'medium', 'large'];
const POSITIONS = ['above', 'below', 'before', 'after'];
const PLACE = {
  above: { align: 'flex-end', justify: 'center' },
  below: { align: 'flex-start', justify: 'center' },
  before: { align: 'center', justify: 'flex-end' },
  after: { align: 'center', justify: 'flex-start' },
};

function Render() {
  return APPEARANCES.flatMap((appearance) =>
    SIZES.map((size) => (
      <Group key={`${appearance}-${size}`} title={`Popover · appearance=${appearance} · size=${size}`}>
        {['plain', 'arrow'].flatMap((arrow) =>
          POSITIONS.map((position) => {
            const name = `popover/${appearance}/${size}/${arrow}/${position}`;
            return (
              <Stage key={name} name={name} width={270} height={160} {...PLACE[position]}>
                <Popover
                  open
                  size={size}
                  appearance={appearance === 'default' ? undefined : appearance}
                  withArrow={arrow === 'arrow'}
                  positioning={position}
                >
                  <PopoverTrigger disableButtonEnhancement>
                    <Button data-part-of={name} data-part="trigger">Trigger</Button>
                  </PopoverTrigger>
                  <PopoverSurface data-case={name} data-case-pad="24">
                    {/* Our content is a fixed 120x40 box, so the surface's own padding is what is measured. */}
                    <section data-part="content" style={{ width: 120, height: 40 }}>Popover content</section>
                  </PopoverSurface>
                </Popover>
              </Stage>
            );
          }),
        )}
      </Group>
    )),
  );
}

export default {
  id: 'popover',
  component: 'Popover',
  fitViewport: true,
  summary: 'Each popover is open next to a default `Button` labelled `Trigger` and holds a fixed 120x40 content box (part `content`), so the surface size is that box plus Fluent\'s padding and border. The PNG of a case is the union of the surface and its trigger, padded by 24px for the shadow.',
  parts: {
    arrow: ':scope > div',
    arrowShape: ':scope > div::before',
  },
  grammar: [
    ['popover/<appearance>/<size>/<arrow>/<position>', 'appearance ∈ `default` (no `appearance` prop), `brand`, `inverted`; size ∈ `small`, `medium`, `large`; arrow ∈ `plain`, `arrow` (`withArrow`); position ∈ `above` (the default), `below`, `before`, `after`. The case element is the `PopoverSurface`; part `trigger` is the button, with `box.x` / `box.y` giving its offset from the surface\'s top-left corner'],
  ],
  states: 'One: open. The real `open` prop; nothing is forced.',
  notes: [
    "**Without an arrow a popover touches its trigger.** Above: the surface is {{popover/default/medium/plain/above#box.height}}px tall and the trigger's top is at y={{popover/default/medium/plain/above#parts.trigger.box.y}}: no gap. With an arrow the trigger is at y={{popover/default/medium/arrow/above#parts.trigger.box.y}}: the gap is the arrow's height, 8px at medium and large and 6px at small (trigger at y={{popover/default/small/arrow/above#parts.trigger.box.y}} under a {{popover/default/small/arrow/above#box.height}}px surface).",
    "**Padding is the size.** small {{popover/default/small/arrow/above#style.paddingTop}}, medium {{popover/default/medium/arrow/above#style.paddingTop}}, large {{popover/default/large/arrow/above#style.paddingTop}}, each inside a {{popover/default/medium/arrow/above#style.borderTopWidth}} border, so the fixed {{popover/default/medium/arrow/above#parts.content.box.width}}x{{popover/default/medium/arrow/above#parts.content.box.height}} content gives surfaces of {{popover/default/small/arrow/above#box.width}}x{{popover/default/small/arrow/above#box.height}}, {{popover/default/medium/arrow/above#box.width}}x{{popover/default/medium/arrow/above#box.height}} and {{popover/default/large/arrow/above#box.width}}x{{popover/default/large/arrow/above#box.height}}. Radius {{popover/default/medium/arrow/above#style.borderTopLeftRadius}} at every size. The text is {{popover/default/medium/arrow/above#style.fontSize|px}}/{{popover/default/medium/arrow/above#style.lineHeight|px}}.",
    "**The shadow is a filter**: `filter: {{popover/default/medium/plain/above#style.filter}}`, `box-shadow: {{popover/default/medium/plain/above#style.boxShadow}}`. Menu, at the same elevation, uses a box-shadow.",
    "**The arrow is a rotated square**: {{popover/default/medium/arrow/above#parts.arrow.style.width}} (8px × √2) at medium and large, {{popover/default/small/arrow/above#parts.arrow.style.width}} (6px × √2) at small, `transform: {{popover/default/medium/arrow/above#parts.arrow.style.transform}}`, `z-index: {{popover/default/medium/arrow/above#parts.arrow.style.zIndex}}`, corner radius {{popover/default/medium/arrow/above#parts.arrow.style.borderBottomLeftRadius}}, offset {{popover/default/medium/arrow/above#parts.arrow.style.bottom}} from the edge. Its bounding box is {{popover/default/medium/arrow/above#parts.arrow.box.width}}x{{popover/default/medium/arrow/above#parts.arrow.box.height}} at ({{popover/default/medium/arrow/above#parts.arrow.box.x}}, {{popover/default/medium/arrow/above#parts.arrow.box.y}}).",
    "**Appearances.** default `{{popover/default/medium/arrow/above#style.backgroundColor}}` / `{{popover/default/medium/arrow/above#style.color}}`; brand `{{popover/brand/medium/arrow/above#style.backgroundColor}}` / `{{popover/brand/medium/arrow/above#style.color}}`; inverted `{{popover/inverted/medium/arrow/above#style.backgroundColor}}` / `{{popover/inverted/medium/arrow/above#style.color}}`. The arrow takes the same fill.",
    "**High contrast** shows the border: `{{high-contrast:popover/default/medium/arrow/above#style.borderTopColor}}` on `{{high-contrast:popover/default/medium/arrow/above#style.backgroundColor}}`, and the arrow's `::before` gets `{{high-contrast:popover/default/medium/arrow/above#parts.arrowShape.style.borderTopColor}}` too.",
  ],
  Render,
};
