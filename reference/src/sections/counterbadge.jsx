import * as React from 'react';
import { CounterBadge } from '@fluentui/react-components';
import { CoreCase as Case, Group } from '../shell.jsx';

/* CounterBadge. Not interactive. A Badge whose content is a count: the
 * number, the overflow form of it, a dot, or nothing at all. */

const APPEARANCES = ['filled', 'ghost'];
const COLORS = ['brand', 'danger', 'important', 'informative'];
const SHAPES = ['circular', 'rounded'];
const SIZES = ['tiny', 'extra-small', 'small', 'medium', 'large', 'extra-large'];
// The sizes with room for more than a digit: `tiny` and `extra-small` are
// boxes of a fixed width.
const TEXT_SIZES = SIZES.slice(2);
// What is counted, by the segment that names it: `zero` is a count of 0 that
// `showZero` shows, `100` is past the default `overflowCount` of 99, and
// `10-of-9` is past an `overflowCount` of 9.
const COUNTS = [
  ['zero', { count: 0, showZero: true }],
  ['99', { count: 99 }],
  ['100', { count: 100 }],
  ['10-of-9', { count: 10, overflowCount: 9 }],
];

// A cell of a whole number of pixels for each case: a case is otherwise as
// wide as its name, a fraction of a pixel, and every case after the first in
// a row would then sit between two pixel columns.
const CELL = { width: 340, flex: 'none' };

function Cell({ name, ...props }) {
  return (
    <div style={CELL}>
      <Case name={name}>
        <CounterBadge data-case={name} {...props} />
      </Case>
    </div>
  );
}

function Render() {
  return (
    <>
      {APPEARANCES.map((appearance) => (
        <Group key={appearance} title={`CounterBadge · Appearance, Color, Shapes · appearance=${appearance}`}>
          {COLORS.flatMap((color) =>
            SHAPES.map((shape) => {
              const name = `counterbadge/${appearance}/${color}/${shape}`;
              return <Cell key={name} name={name} count={5} appearance={appearance} color={color} shape={shape} />;
            }),
          )}
        </Group>
      ))}
      <Group title="CounterBadge · Sizes (filled, brand)">
        {SIZES.flatMap((size) =>
          SHAPES.map((shape) => {
            const name = `counterbadge/size/${size}/${shape}`;
            return <Cell key={name} name={name} count={5} size={size} shape={shape} />;
          }),
        )}
      </Group>
      <Group title="CounterBadge · counts (filled, brand, circular)">
        {COUNTS.flatMap(([count, props]) =>
          TEXT_SIZES.map((size) => {
            const name = `counterbadge/count/${count}/${size}`;
            return <Cell key={name} name={name} size={size} {...props} />;
          }),
        )}
      </Group>
      {APPEARANCES.map((appearance) => (
        <Group key={appearance} title={`CounterBadge · Dot · appearance=${appearance}`}>
          {COLORS.flatMap((color) =>
            SHAPES.map((shape) => {
              const name = `counterbadge/dot/${appearance}/${color}/${shape}`;
              return <Cell key={name} name={name} count={0} dot appearance={appearance} color={color} shape={shape} />;
            }),
          )}
        </Group>
      ))}
      <Group title="CounterBadge · Dot at each size (filled, brand, circular)">
        {SIZES.map((size) => {
          const name = `counterbadge/dot-size/${size}`;
          return <Cell key={name} name={name} count={0} dot size={size} />;
        })}
      </Group>
    </>
  );
}

const size = (name) => `counterbadge/size/${name}/circular`;
const count = (name, at = 'medium') => `counterbadge/count/${name}/${at}`;

export default {
  id: 'counterbadge',
  component: 'CounterBadge',
  summary: 'A Badge that holds a count. The appearance × colour × shape grid and the sizes hold the single digit `5`, as Fluent\'s stories do, so every box is at its least width; the counts are the ones that change what is written.',
  parts: {},
  grammar: [
    ['counterbadge/<appearance>/<color>/<shape>', 'medium, a count of 5; appearance ∈ `filled`, `ghost`; color ∈ `brand`, `danger`, `important`, `informative`; shape ∈ `circular`, `rounded`'],
    ['counterbadge/size/<size>/<shape>', 'filled brand, a count of 5; size ∈ `tiny`, `extra-small`, `small`, `medium`, `large`, `extra-large`'],
    ['counterbadge/count/<count>/<size>', 'filled brand circular; count ∈ `zero` (0 with `showZero`), `99`, `100` (past the default `overflowCount`), `10-of-9` (a count of 10 with `overflowCount` 9); size ∈ `small`, `medium`, `large`, `extra-large`'],
    ['counterbadge/dot/<appearance>/<color>/<shape>', 'medium, `dot` set and a count of 0'],
    ['counterbadge/dot-size/<size>', 'filled brand circular, `dot` set, at each size'],
  ],
  states: 'None. A CounterBadge is not interactive.',
  notes: [
    `**It is a Badge, with two of its four appearances, four of its eight colours and two of its three shapes.** The box, the type, the colours and the \`::after\` that draws the stroke are Badge's own (\`reference/measurements/badge.md\`): medium is {{${size('medium')}#box.width}}x{{${size('medium')}#box.height}} with {{${size('medium')}#style.fontSize}}/{{${size('medium')}#style.lineHeight}} text, and \`filled/brand\` is \`{{counterbadge/filled/brand/circular#style.color}}\` on \`{{counterbadge/filled/brand/circular#style.backgroundColor}}\`. The defaults differ from Badge's in nothing: filled, brand, circular, medium.`,
    `**What is written is the count, or the overflow count and a plus sign.** A count greater than \`overflowCount\` (99 unless set) is written as the overflow count followed by \`+\`: 100 is \`99+\`, {{${count('100')}#box.width}}px wide at medium where 99 is {{${count('99')}#box.width}}px, and a count of 10 with \`overflowCount\` 9 is \`9+\` ({{${count('10-of-9')}#box.width}}px). A count equal to the overflow count is written as it is.`,
    `**A count of 0 shows nothing unless \`showZero\` is set.** Without it the badge is \`display: none\`: it takes no room and is not in the page, so it has no case here. With it the badge holds \`0\` ({{${count('zero')}#box.width}}x{{${count('zero')}#box.height}} at medium).`,
    `**\`tiny\` and \`extra-small\` are boxes of a fixed width that still hold the digit.** Fluent's Sizes story shows a count in all six sizes: tiny is {{${size('tiny')}#box.width}}x{{${size('tiny')}#box.height}} with {{${size('tiny')}#style.fontSize}} text and extra-small {{${size('extra-small')}#box.width}}x{{${size('extra-small')}#box.height}} with {{${size('extra-small')}#style.fontSize}} text, their padding {{${size('tiny')}#style.paddingLeft}}. A text wider than the box runs out of both sides of it, so the counts of more than one digit are measured from \`small\` up.`,
    `**A dot is {{counterbadge/dot/filled/brand/circular#box.width}}x{{counterbadge/dot/filled/brand/circular#box.height}} at every size, and holds nothing.** \`dot\` sets the width and height, removes the padding ({{counterbadge/dot/filled/brand/circular#style.paddingLeft}}) and the least width, and writes no count; the size still decides the corners of a \`rounded\` dot, {{counterbadge/dot/filled/brand/rounded#style.borderTopLeftRadius}} at medium, which on a box this small is a circle. A \`ghost\` dot has no fill (\`{{counterbadge/dot/ghost/brand/circular#style.backgroundColor}}\`) and no stroke: nothing of it is painted.`,
    `**\`ghost\` is the count as coloured text**: brand \`{{counterbadge/ghost/brand/circular#style.color}}\`, danger \`{{counterbadge/ghost/danger/circular#style.color}}\`, important \`{{counterbadge/ghost/important/circular#style.color}}\`, informative \`{{counterbadge/ghost/informative/circular#style.color}}\`, on \`{{counterbadge/ghost/brand/circular#style.backgroundColor}}\`.`,
  ],
  Render,
};
