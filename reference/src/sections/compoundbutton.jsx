import * as React from 'react';
import { CompoundButton } from '@fluentui/react-components';
import {
  bundleIcon,
  CalendarMonthFilled,
  CalendarMonthRegular,
} from '@fluentui/react-icons';
import { Case, Group } from '../shell.jsx';
import { forceFor } from '../force.js';

/* CompoundButton: a Button with a second line of text under its label, and a
 * large glyph.
 *
 * Composed as Fluent's stories compose it: `<CompoundButton icon={…}
 * secondaryContent="Secondary content">Example</CompoundButton>` (Default),
 * each appearance with the Appearance story's glyphs (Appearance), the sizes
 * (Size), the glyph after the content and icon-only (Icon), the shapes
 * (Shape), disabled and disabledFocusable with no glyph (Disabled), and a
 * label that wraps in a 280px button (WithLongText). Icons are passed as the
 * Appearance story passes them: the regular glyph on secondary and primary,
 * the bundle (whose filled half shows under the pointer on subtle and
 * transparent) on the others. */

const APPEARANCES = ['secondary', 'primary', 'outline', 'subtle', 'transparent'];
const SIZES = ['small', 'medium', 'large'];
const STATES = ['rest', 'hover', 'pressed', 'focus', 'disabled'];
const SECONDARY = 'Secondary content';

const CalendarMonth = bundleIcon(CalendarMonthFilled, CalendarMonthRegular);

/** The story's icon for an appearance. */
function iconFor(appearance) {
  return ['secondary', 'primary'].includes(appearance) ? <CalendarMonthRegular /> : <CalendarMonth />;
}

function CB({ name, state, label = 'Example', secondaryContent = SECONDARY, ...props }) {
  const forced = forceFor('self', state).root;
  return (
    <Case name={name}>
      <CompoundButton
        data-case={name}
        {...forced}
        disabled={state === 'disabled' || undefined}
        secondaryContent={secondaryContent}
        {...props}
      >
        {label}
      </CompoundButton>
    </Case>
  );
}

function Render() {
  const out = [];

  // Every appearance at medium, every state, with the Appearance story's
  // glyph.
  for (const appearance of APPEARANCES) {
    out.push(
      <Group key={`g-${appearance}`} title={`CompoundButton · appearance=${appearance}, size=medium`}>
        {STATES.map((state) => {
          const name = `compoundbutton/${appearance}/medium/${state}`;
          return <CB key={name} name={name} state={state} appearance={appearance} icon={iconFor(appearance)} />;
        })}
      </Group>,
    );
  }

  // The other two sizes, secondary, as the Size story composes them.
  for (const size of ['small', 'large']) {
    out.push(
      <Group key={`g-size-${size}`} title={`CompoundButton · size=${size}, appearance=secondary`}>
        {STATES.map((state) => {
          const name = `compoundbutton/secondary/${size}/${state}`;
          return <CB key={name} name={name} state={state} size={size} icon={<CalendarMonthRegular />} />;
        })}
      </Group>,
    );
  }

  // The Icon story: the glyph after the content.
  out.push(
    <Group key="g-icon-after" title="CompoundButton · iconPosition=after, size=medium">
      {['rest', 'hover'].map((state) => {
        const name = `compoundbutton/icon-after/medium/${state}`;
        return <CB key={name} name={name} state={state} icon={<CalendarMonthRegular />} iconPosition="after" />;
      })}
    </Group>,
  );

  // The Disabled story: no glyph, secondary and primary, enabled, disabled
  // and disabledFocusable.
  out.push(
    <Group key="g-no-icon" title="CompoundButton · no icon, size=medium">
      {['secondary', 'primary'].flatMap((appearance) =>
        ['rest', 'disabled'].map((state) => {
          const name = `compoundbutton/no-icon-${appearance}/medium/${state}`;
          return <CB key={name} name={name} state={state} appearance={appearance} />;
        }),
      )}
      {['secondary', 'primary'].flatMap((appearance) =>
        ['rest', 'focus'].map((state) => {
          const name = `compoundbutton/disabled-focusable-${appearance}/medium/${state}`;
          return <CB key={name} name={name} state={state} appearance={appearance} disabledFocusable />;
        }),
      )}
    </Group>,
  );

  // Icon only: no label and no second line. The story names it by a
  // tooltip; here it is `aria-label`, which is what that tooltip sets.
  out.push(
    <Group key="g-icon-only" title="CompoundButton · icon only, appearance=secondary">
      {SIZES.flatMap((size) =>
        ['rest', 'hover', 'focus'].map((state) => {
          const name = `compoundbutton/icon-only/${size}/${state}`;
          return (
            <CB
              key={name}
              name={name}
              state={state}
              size={size}
              label={null}
              secondaryContent={null}
              aria-label="Calendar"
              icon={<CalendarMonthRegular />}
            />
          );
        }),
      )}
    </Group>,
  );

  // Shapes, with no glyph as the Shape story has them. Rounded is the
  // default and is covered above.
  out.push(
    <Group key="g-shape" title="CompoundButton · shape, appearance=secondary, size=medium">
      {['circular', 'square'].flatMap((shape) =>
        ['rest', 'focus'].map((state) => {
          const name = `compoundbutton/shape-${shape}/medium/${state}`;
          return <CB key={name} name={name} state={state} shape={shape} />;
        }),
      )}
    </Group>,
  );

  // WithLongText: a 280px button whose label wraps.
  out.push(
    <Group key="g-long-text" title="CompoundButton · long text, width 280px">
      <CB
        name="compoundbutton/long-text/medium/rest"
        state="rest"
        label="Long text wraps after it hits the max width of the component"
        style={{ width: '280px' }}
      />
    </Group>,
  );

  return out;
}

const sample = 'compoundbutton/secondary/medium';
export default {
  id: 'compoundbutton',
  component: 'CompoundButton',
  Render,
  summary: 'Every labelled case reads `Example` over `Secondary content`, as the Default story does. A case is the `<button>` as an item of a flex container; `focus` keeps 6px of canvas round it, every other state none.',
  parts: {
    icon: '.fui-CompoundButton__icon',
    contentContainer: '.fui-CompoundButton__contentContainer',
    secondaryContent: '.fui-CompoundButton__secondaryContent',
  },
  grammar: [
    ['compoundbutton/<appearance>/<size>/<state>', 'appearance ∈ `secondary`, `primary`, `outline`, `subtle`, `transparent` (every appearance at `medium`; `small` and `large` for `secondary` only); state ∈ `rest`, `hover`, `pressed`, `focus`, `disabled`. A CalendarMonth glyph before the content (part `icon`): regular on secondary and primary, the bundle on the others, as the Appearance story passes them. Part `contentContainer` holds the label and part `secondaryContent`'],
    ['compoundbutton/icon-after/medium/<state>', 'the glyph after the content (`iconPosition="after"`). state ∈ `rest`, `hover`'],
    ['compoundbutton/no-icon-<appearance>/medium/<state>', 'no glyph, as the Disabled story has it. appearance ∈ `secondary`, `primary`; state ∈ `rest`, `disabled`'],
    ['compoundbutton/disabled-focusable-<appearance>/medium/<state>', '`disabledFocusable`, no glyph: drawn disabled and still a tab stop. appearance ∈ `secondary`, `primary`; state ∈ `rest`, `focus`'],
    ['compoundbutton/icon-only/<size>/<state>', 'the glyph alone, no label and no second line, with `aria-label="Calendar"`. state ∈ `rest`, `hover`, `focus`'],
    ['compoundbutton/shape-<shape>/medium/<state>', 'no glyph. shape ∈ `circular`, `square`; state ∈ `rest`, `focus`'],
    ['compoundbutton/long-text/medium/rest', 'no glyph; the WithLongText story\'s label in a button 280px wide, where it wraps'],
  ],
  states: '`hover`, `pressed` and `focus` are forced on the button: `:hover`, `:hover:active`, and the `data-fui-focus-visible` attribute react-tabster sets on keyboard focus. `disabled` is the real `disabled` prop.',
  fidelity: [
    { rest: sample + '/rest', hover: sample + '/hover', pressed: sample + '/pressed', focus: sample + '/focus' },
  ],
  notes: [
    "**The height is the content's.** Padding is {{compoundbutton/secondary/medium/rest#style.paddingTop}} {{compoundbutton/secondary/medium/rest#style.paddingRight}} {{compoundbutton/secondary/medium/rest#style.paddingBottom}} {{compoundbutton/secondary/medium/rest#style.paddingLeft}} at medium, round a {{compoundbutton/secondary/medium/rest#parts.icon.box.width}}px glyph, so the button is {{compoundbutton/secondary/medium/rest#box.height}}px tall; {{compoundbutton/secondary/small/rest#box.height}}px at small and {{compoundbutton/secondary/large/rest#box.height}}px at large.",
    "**The second line's box is as tall as its font size** (`line-height: 100%`): {{compoundbutton/secondary/medium/rest#parts.secondaryContent.box.height}}px at medium, in `{{compoundbutton/secondary/medium/rest#parts.secondaryContent.style.fontWeight}}` weight and `{{compoundbutton/secondary/medium/rest#parts.secondaryContent.style.color}}`.",
    "**The glyph has a margin, not a gap**: `{{compoundbutton/secondary/medium/rest#parts.icon.style.marginRight}}` on the side of the content, and none when the button is icon-only.",
    "**An icon-only CompoundButton is wider than it is tall at small**: {{compoundbutton/icon-only/small/rest#box.width}}x{{compoundbutton/icon-only/small/rest#box.height}}, {{compoundbutton/icon-only/medium/rest#box.width}}x{{compoundbutton/icon-only/medium/rest#box.height}} at medium and {{compoundbutton/icon-only/large/rest#box.width}}x{{compoundbutton/icon-only/large/rest#box.height}} at large.",
  ],
};
