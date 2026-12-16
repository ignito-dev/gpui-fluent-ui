import * as React from 'react';
import { Menu, MenuButton, MenuItem, MenuList, MenuPopover, MenuTrigger } from '@fluentui/react-components';
import {
  bundleIcon,
  CalendarMonthFilled,
  CalendarMonthRegular,
} from '@fluentui/react-icons';
import { Case, Group } from '../shell.jsx';
import { forceFor } from '../force.js';

/* MenuButton: a Button with a chevron after its content, which takes the
 * selected look while the menu it opens is open.
 *
 * Composed as Fluent's stories compose it: `<MenuButton>Example</MenuButton>`
 * (Default), each appearance (Appearance), a leading icon and icon-only
 * (Icon), the shapes (Shape), the sizes (Size) and disabled (Disabled). In a
 * story the button is a `MenuTrigger`'s child, which gives it
 * `aria-expanded`; here the case passes `aria-expanded` itself, which is all
 * the trigger does to it, so that `expanded` is the open look without a menu
 * over the next case. Icons are passed as the Appearance story passes them:
 * the regular glyph on default and primary, the bundle (whose filled half
 * shows while expanded, and under the pointer on subtle and transparent) on
 * the others. */

const APPEARANCES = ['secondary', 'primary', 'outline', 'subtle', 'transparent'];
const SIZES = ['small', 'medium', 'large'];
const STATES = ['rest', 'hover', 'pressed', 'focus', 'disabled', 'expanded'];

const CalendarMonth = bundleIcon(CalendarMonthFilled, CalendarMonthRegular);

/** The story's icon for an appearance. */
function iconFor(appearance) {
  return ['secondary', 'primary'].includes(appearance) ? <CalendarMonthRegular /> : <CalendarMonth />;
}

function MB({ name, state, label = 'Example', ...props }) {
  const forced = forceFor('self', state).root;
  return (
    <Case name={name}>
      <MenuButton
        data-case={name}
        {...forced}
        aria-expanded={state === 'expanded'}
        disabled={state === 'disabled' || undefined}
        {...props}
      >
        {label}
      </MenuButton>
    </Case>
  );
}

function Render() {
  const out = [];

  // Every appearance at medium, every state.
  for (const appearance of APPEARANCES) {
    out.push(
      <Group key={`g-${appearance}`} title={`MenuButton · appearance=${appearance}, size=medium`}>
        {STATES.map((state) => {
          const name = `menubutton/${appearance}/medium/${state}`;
          return <MB key={name} name={name} state={state} appearance={appearance} />;
        })}
      </Group>,
    );
  }

  // The other two sizes, secondary.
  for (const size of ['small', 'large']) {
    out.push(
      <Group key={`g-size-${size}`} title={`MenuButton · size=${size}, appearance=secondary`}>
        {STATES.map((state) => {
          const name = `menubutton/secondary/${size}/${state}`;
          return <MB key={name} name={name} state={state} size={size} />;
        })}
      </Group>,
    );
  }

  // A leading icon, every appearance, at rest and expanded.
  out.push(
    <Group key="g-icon-label" title="MenuButton · icon + label, size=medium">
      {APPEARANCES.flatMap((appearance) =>
        ['rest', 'hover', 'expanded'].map((state) => {
          const name = `menubutton/icon-label-${appearance}/medium/${state}`;
          return <MB key={name} name={name} state={state} appearance={appearance} icon={iconFor(appearance)} />;
        }),
      )}
    </Group>,
  );

  // Icon only: the chevron follows the glyph with no margin.
  out.push(
    <Group key="g-icon-only" title="MenuButton · icon only, appearance=secondary">
      {SIZES.flatMap((size) =>
        ['rest', 'focus', 'expanded'].map((state) => {
          const name = `menubutton/icon-only/${size}/${state}`;
          return (
            <MB
              key={name}
              name={name}
              state={state}
              size={size}
              label={null}
              aria-label="Calendar"
              icon={<CalendarMonthRegular />}
            />
          );
        }),
      )}
    </Group>,
  );

  // Shapes. Rounded is the default and is covered above.
  out.push(
    <Group key="g-shape" title="MenuButton · shape, appearance=secondary, size=medium">
      {['circular', 'square'].flatMap((shape) =>
        ['rest', 'focus', 'expanded'].map((state) => {
          const name = `menubutton/shape-${shape}/medium/${state}`;
          return <MB key={name} name={name} state={state} shape={shape} />;
        }),
      )}
    </Group>,
  );

  // disabledFocusable, as the Disabled story passes it.
  out.push(
    <Group key="g-disabled-focusable" title="MenuButton · disabledFocusable, appearance=secondary, size=medium">
      {['rest', 'focus'].map((state) => {
        const name = `menubutton/disabled-focusable/medium/${state}`;
        return <MB key={name} name={name} state={state} disabledFocusable />;
      })}
    </Group>,
  );

  out.push(
    <Group key="g-long-text" title="MenuButton · long text">
      <Case name="menubutton/long-text/medium/rest">
        <Menu>
          <MenuTrigger disableButtonEnhancement>
            <MenuButton data-case="menubutton/long-text/medium/rest" style={{ width: '280px' }}>
              Long text wraps after it hits the max width of the component
            </MenuButton>
          </MenuTrigger>
          <MenuPopover><MenuList><MenuItem>Item a</MenuItem><MenuItem>Item b</MenuItem></MenuList></MenuPopover>
        </Menu>
      </Case>
    </Group>,
  );
  return out;
}

const sample = 'menubutton/secondary/medium';
export default {
  id: 'menubutton',
  component: 'MenuButton',
  Render,
  summary: 'The labelled cases read `Example`, as in the Default story, with a separate wrapping label in the long-text case. A case is the `<button>` as an item of a flex container; `focus` keeps 6px of canvas round it, every other state none. `expanded` is `aria-expanded="true"` at rest, which is what an open `MenuTrigger` sets.',
  parts: {
    icon: '.fui-MenuButton__icon',
    menuIcon: '.fui-MenuButton__menuIcon',
    // The chevron's drawing inside its slot.
    menuIconSvg: '.fui-MenuButton__menuIcon > svg',
  },
  grammar: [
    ['menubutton/long-text/medium/rest', 'The WithLongText story: a 280px-wide menu trigger with a label that wraps'],
    ['menubutton/<appearance>/<size>/<state>', 'appearance ∈ `secondary`, `primary`, `outline`, `subtle`, `transparent` (every appearance at `medium`; `small` and `large` for `secondary` only); state ∈ `rest`, `hover`, `pressed`, `focus`, `disabled`, `expanded`. A label and the chevron: part `menuIcon`, and `menuIconSvg` inside it'],
    ['menubutton/icon-label-<appearance>/medium/<state>', 'a CalendarMonth glyph before the label (part `icon`): regular on secondary and primary, the bundle on the others, as the Appearance story passes them. state ∈ `rest`, `hover`, `expanded`'],
    ['menubutton/icon-only/<size>/<state>', 'no label: the glyph and the chevron. state ∈ `rest`, `focus`, `expanded`'],
    ['menubutton/shape-<shape>/medium/<state>', 'shape ∈ `circular`, `square`; state ∈ `rest`, `focus`, `expanded`'],
    ['menubutton/disabled-focusable/medium/<state>', '`disabledFocusable`: drawn disabled and still a tab stop. state ∈ `rest`, `focus`'],
  ],
  states: '`hover`, `pressed` and `focus` are forced on the button: `:hover`, `:hover:active`, and the `data-fui-focus-visible` attribute react-tabster sets on keyboard focus. `disabled` is the real `disabled` prop. `expanded` is the real `aria-expanded` prop at rest.',
  fidelity: [
    { rest: sample + '/rest', hover: sample + '/hover', pressed: sample + '/pressed', focus: sample + '/focus' },
  ],
  notes: [
    "**The chevron is a slot of its own after the label**, {{menubutton/secondary/medium/rest#parts.menuIcon.box.width}}x{{menubutton/secondary/medium/rest#parts.menuIcon.box.height}} at small and medium and {{menubutton/secondary/large/rest#parts.menuIcon.box.width}}x{{menubutton/secondary/large/rest#parts.menuIcon.box.height}} at large, with `margin-left: {{menubutton/secondary/medium/rest#parts.menuIcon.style.marginLeft}}`, and none when the button is icon-only. It is ChevronDownRegular at the slot's font size.",
    "**Expanded is the selected look.** Secondary fills with `{{menubutton/secondary/medium/expanded#style.backgroundColor}}` and strokes with `{{menubutton/secondary/medium/expanded#style.borderTopColor}}`; primary fills with `{{menubutton/primary/medium/expanded#style.backgroundColor}}`; outline takes a `{{menubutton/outline/medium/expanded#style.borderTopWidth}}` stroke in `{{menubutton/outline/medium/expanded#style.borderTopColor}}`, which makes it {{menubutton/outline/medium/expanded#box.height}}px tall; subtle fills with `{{menubutton/subtle/medium/expanded#style.backgroundColor}}`; transparent keeps no fill and turns its text `{{menubutton/transparent/medium/expanded#style.color}}`.",
    "**An icon-only MenuButton is not square.** It is {{menubutton/icon-only/medium/rest#box.width}}x{{menubutton/icon-only/medium/rest#box.height}} at medium: Button's icon-only padding round the glyph and the chevron side by side.",
  ],
};
