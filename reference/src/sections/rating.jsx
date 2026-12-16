import * as React from 'react';
import { Rating, RatingDisplay, RatingItem } from '@fluentui/react-components';
import { CircleFilled, HeartFilled, HeartRegular, SquareFilled } from '@fluentui/react-icons';
import { CoreCase as Case, Group } from '../shell.jsx';
import { forceFor } from '../force.js';

const SIZES = ['small', 'medium', 'large', 'extra-large'];
const COLORS = ['neutral', 'brand', 'marigold'];
const VALUES = [0, 2, 2.5, 5];

function Interactive({ name, color, size, value, state, heart }) {
  const pointer = state === 'pressed' || state === 'hover';
  const target = pointer ? 4 : value === 2.5 ? 3 : Math.max(1, value);
  const halfTarget = !pointer && value === 2.5;
  const input = state === 'focus'
    ? forceFor('hidden-input', state).inner
    : { ...forceFor('self', state).root, 'data-force-event': state === 'pressed' ? 'mouseover mousedown' : state === 'hover' ? 'mouseover' : undefined };
  const ring = state === 'focus' ? forceFor('hidden-input', state).root : {};
  return (
    <Rating data-case={name} data-case-pad="5" color={color} size={size} value={value} step={value === 2.5 ? 0.5 : 1}
      aria-label="Rate the report" iconFilled={heart ? HeartFilled : undefined} iconOutline={heart ? HeartRegular : undefined}>
      {[1, 2, 3, 4, 5].map((item) => (
        <RatingItem key={item} value={item} data-part={`star${item}`} {...(item === target ? ring : {})}
          fullValueInput={item === target && !halfTarget ? input : undefined}
          halfValueInput={item === target && halfTarget ? input : undefined}
          selectedIcon={{ 'data-part': `filled${item}` }}
          unselectedIcon={{ 'data-part': `unfilled${item}` }} />
      ))}
    </Rating>
  );
}

// The Max and Shape stories: a display of ten stars, and displays drawn
// with a filled circle and a filled square, each at the default colour and
// size with no count.
const SHAPES = [['circle', CircleFilled], ['square', SquareFilled]];

function Render() {
  return [...COLORS.map((color) => (
    <Group key={color} title={`Rating · ${color}`}>
      {SIZES.flatMap((size) => VALUES.flatMap((value) => ['rest', 'hover', 'pressed', 'focus'].map((state) => {
        const name = `rating/input/${color}/${size}/${value}/${state}`;
        return <Case key={name} name={name}><Interactive {...{ name, color, size, value, state }} /></Case>;
      })))}
      {SIZES.flatMap((size) => VALUES.flatMap((value) => ['full', 'compact'].map((layout) => {
        const name = `rating/display/${color}/${size}/${value}/${layout}`;
        return <Case key={name} name={name}><RatingDisplay data-case={name} {...{ color, size, value }} compact={layout === 'compact'} count={48} /></Case>;
      })))}
      <Case name={`rating/custom/${color}/medium/rest`}>
        <Interactive name={`rating/custom/${color}/medium/rest`} color={color} size="medium" value={2.5} state="rest" heart />
      </Case>
    </Group>
  )),
  <Group key="max-and-shape" title="RatingDisplay · max and shape">
    <Case name="rating/max/medium/5"><RatingDisplay data-case="rating/max/medium/5" max={10} value={5} /></Case>
    {SHAPES.map(([shape, icon]) => {
      const name = `rating/shape/${shape}/medium/3.5`;
      return <Case key={name} name={name}><RatingDisplay data-case={name} icon={icon} value={3.5} /></Case>;
    })}
  </Group>];
}

const sample = 'rating/input/neutral/medium/0';
export default {
  id: 'rating',
  component: 'Rating',
  parts: {
    item: '.fui-RatingItem', fullInput: '.fui-RatingItem__fullValueInput', halfInput: '.fui-RatingItem__halfValueInput',
    valueText: '.fui-RatingDisplay__valueText', countText: '.fui-RatingDisplay__countText',
    focusRing: '.fui-RatingItem[data-fui-focus-within]::after',
    thirdFill: '.fui-RatingItem:nth-child(3) > .fui-RatingItem__selectedIcon',
    thirdOutline: '.fui-RatingItem:nth-child(3) > .fui-RatingItem__unselectedIcon',
  },
  grammar: [
    ['rating/input/<color>/<size>/<value>/<state>', 'Neutral, brand or marigold, small through extra-large. Values 0, 2, 2.5 (half step), 5. The pointer previews a rating of 4. Focus is on the selected value or the first radio when the value is zero.'],
    ['rating/display/<color>/<size>/<value>/<layout>', 'RatingDisplay with compact or full stars and a fixed 48 ratings.'],
    ['rating/custom/<color>/medium/rest', 'Interactive half-step rating with heart icons.'],
    ['rating/max/medium/5', 'RatingDisplay of ten stars with a value of 5 and no count, as the Max story.'],
    ['rating/shape/<circle|square>/medium/3.5', 'RatingDisplay drawn with a filled circle or square, 3.5 and no count, as the Shape story.'],
  ],
  states: 'The radio matching the value supplies checked state. Hover and press send pointer events to the native radio so Fluent calculates the preview itself. The item’s focus-within attribute and its radio are forced for keyboard focus. RatingDisplay is the passive form.',
  fidelity: [{
    rest: sample + '/rest', hover: sample + '/hover', pressed: sample + '/pressed', focus: sample + '/focus',
    target: 'input[value="4"]', focusTarget: 'input[value="1"]',
  }],
  notes: [
    "**The half-step has two hit areas and a clipped fill.** The medium star is {{rating/input/neutral/medium/2.5/rest#parts.star3.box.width}}px wide. Each radio occupies {{rating/input/neutral/medium/2.5/rest#parts.halfInput.box.width}}px, and the full-value radio begins at x={{rating/input/neutral/medium/2.5/rest#parts.fullInput.box.x}} in the whole rating. The filled third star clips to {{rating/input/neutral/medium/2.5/rest#parts.filled3.box.width}}px.",
    "**Compact display retains both numbers.** The value moves from x={{rating/display/neutral/medium/2.5/full#parts.valueText.box.x}} to x={{rating/display/neutral/medium/2.5/compact#parts.valueText.box.x}} when only one star is shown. Value and count weights are {{rating/display/neutral/medium/2.5/compact#parts.valueText.style.fontWeight}} and {{rating/display/neutral/medium/2.5/compact#parts.countText.style.fontWeight}}.",
    "**Hover previews a different fill from the committed value.** In the zero rating case, hovering the fourth star renders its fill at {{rating/input/neutral/medium/0/hover#parts.filled4.box.width}}px.",
  ],
  Render,
};
