import * as React from 'react';
import { Menu, MenuItem, MenuList, MenuPopover, MenuTrigger, SplitButton } from '@fluentui/react-components';
import { CalendarMonthRegular, FilterRegular } from '@fluentui/react-icons';
import { Case, Group } from '../shell.jsx';

/* SplitButton: a primary action and a menu button joined into one control.
 *
 * Composed as Fluent's stories compose it: `<SplitButton>Example</SplitButton>`
 * (Default), each appearance (Appearance), a leading and a trailing glyph, a
 * custom menu icon and icon-only (Icon, Size), the shapes (Shape), the sizes
 * (Size) and disabled and disabledFocusable (Disabled). In a story the
 * SplitButton is a `MenuTrigger`'s child and takes the trigger's props as
 * `menuButton`, which gives the menu half `aria-expanded`; here the case
 * passes `aria-expanded` on `menuButton` itself, which is all the trigger does
 * to it, so that `expanded` is the open look without a menu over the next
 * case.
 *
 * A state names the half it is on. Hovering or pressing a half also hovers or
 * presses the root, as a real pointer does: the root's own rules colour the
 * line between the halves on `:hover` and `:hover:active`. */

const APPEARANCES = ['secondary', 'primary', 'outline', 'subtle', 'transparent'];
const SIZES = ['small', 'medium', 'large'];
const STATES = [
  'rest',
  'hover-primary',
  'pressed-primary',
  'focus-primary',
  'hover-menu',
  'pressed-menu',
  'focus-menu',
  'expanded',
  'disabled',
];

const HOVER = { 'data-force-pseudo': 'hover' };
const PRESSED = { 'data-force-pseudo': 'hover active' };
const FOCUS = { 'data-force-pseudo': 'focus focus-visible', 'data-force-attr': 'data-fui-focus-visible' };

/** What a state forces on the root and on each half. */
function forced(state) {
  const none = { root: {}, primary: {}, menu: {} };
  switch (state) {
    case 'hover-primary':
      return { root: HOVER, primary: HOVER, menu: {} };
    case 'pressed-primary':
      return { root: PRESSED, primary: PRESSED, menu: {} };
    case 'hover-menu':
      return { root: HOVER, primary: {}, menu: HOVER };
    case 'pressed-menu':
      return { root: PRESSED, primary: {}, menu: PRESSED };
    // Focus is drawn inside each half's box; 6px of canvas as Button keeps.
    case 'focus-primary':
      return { root: { 'data-case-pad': '6' }, primary: FOCUS, menu: {} };
    case 'focus-menu':
      return { root: { 'data-case-pad': '6' }, primary: {}, menu: FOCUS };
    default:
      return none;
  }
}

function SB({ name, state, label = 'Example', primaryLabel, ...props }) {
  const f = forced(state);
  return (
    <Case name={name}>
      <SplitButton
        data-case={name}
        {...f.root}
        disabled={state === 'disabled' || undefined}
        menuButton={{ 'aria-expanded': state === 'expanded', ...f.menu }}
        primaryActionButton={{ ...(primaryLabel ? { 'aria-label': primaryLabel } : {}), ...f.primary }}
        {...props}
      >
        {label}
      </SplitButton>
    </Case>
  );
}

function Render() {
  const out = [];

  // Every appearance at medium, every state.
  for (const appearance of APPEARANCES) {
    out.push(
      <Group key={`g-${appearance}`} title={`SplitButton · appearance=${appearance}, size=medium`}>
        {STATES.map((state) => {
          const name = `splitbutton/${appearance}/medium/${state}`;
          return <SB key={name} name={name} state={state} appearance={appearance} />;
        })}
      </Group>,
    );
  }

  // The other two sizes, secondary.
  for (const size of ['small', 'large']) {
    out.push(
      <Group key={`g-size-${size}`} title={`SplitButton · size=${size}, appearance=secondary`}>
        {STATES.map((state) => {
          const name = `splitbutton/secondary/${size}/${state}`;
          return <SB key={name} name={name} state={state} size={size} />;
        })}
      </Group>,
    );
  }

  // The Icon story: a glyph before the label, after it, and a custom menu
  // icon. The glyph is CalendarMonthRegular, as the story passes it.
  out.push(
    <Group key="g-icon" title="SplitButton · icon, appearance=secondary, size=medium">
      {[
        ['icon-before', {}, ['rest', 'hover-primary', 'expanded']],
        ['icon-after', { iconPosition: 'after' }, ['rest']],
        ['menu-icon', { menuIcon: <FilterRegular /> }, ['rest', 'hover-menu', 'expanded']],
      ].flatMap(([variant, props, states]) =>
        states.map((state) => {
          const name = `splitbutton/${variant}/medium/${state}`;
          return <SB key={name} name={name} state={state} icon={<CalendarMonthRegular />} {...props} />;
        }),
      )}
    </Group>,
  );

  // Icon only, as the Size stories compose it: the primary half named by its
  // own `aria-label`, no label.
  out.push(
    <Group key="g-icon-only" title="SplitButton · icon only, appearance=secondary">
      {SIZES.flatMap((size) =>
        ['rest', 'focus-primary', 'expanded'].map((state) => {
          const name = `splitbutton/icon-only/${size}/${state}`;
          return (
            <SB
              key={name}
              name={name}
              state={state}
              size={size}
              label={null}
              primaryLabel="Calendar"
              icon={<CalendarMonthRegular />}
            />
          );
        }),
      )}
    </Group>,
  );

  // Shapes. Rounded is the default and is covered above.
  out.push(
    <Group key="g-shape" title="SplitButton · shape, appearance=secondary, size=medium">
      {['circular', 'square'].flatMap((shape) =>
        ['rest', 'focus-primary', 'focus-menu'].map((state) => {
          const name = `splitbutton/shape-${shape}/medium/${state}`;
          return <SB key={name} name={name} state={state} shape={shape} />;
        }),
      )}
    </Group>,
  );

  // disabledFocusable, as the Disabled story passes it, in the two
  // appearances whose line between the halves differs.
  out.push(
    <Group key="g-disabled-focusable" title="SplitButton · disabledFocusable, size=medium">
      {['secondary', 'primary'].flatMap((appearance) =>
        ['rest', 'focus-primary', 'focus-menu'].map((state) => {
          const name = `splitbutton/disabled-focusable-${appearance}/medium/${state}`;
          return <SB key={name} name={name} state={state} appearance={appearance} disabledFocusable />;
        }),
      )}
    </Group>,
  );

  out.push(
    <Group key="g-long-text" title="SplitButton · long text">
      <Case name="splitbutton/long-text/medium/rest">
        <Menu positioning="below-end">
          <MenuTrigger disableButtonEnhancement>
            {(triggerProps) => (
              <SplitButton data-case="splitbutton/long-text/medium/rest"
                primaryActionButton={{ style: { width: '280px' } }} menuButton={triggerProps}>
                Long text wraps after it hits the max width of the component
              </SplitButton>
            )}
          </MenuTrigger>
          <MenuPopover><MenuList><MenuItem>Item a</MenuItem><MenuItem>Item b</MenuItem></MenuList></MenuPopover>
        </Menu>
      </Case>
    </Group>,
  );
  return out;
}

const sample = 'splitbutton/secondary/medium';
export default {
  id: 'splitbutton',
  component: 'SplitButton',
  Render,
  summary: 'The labelled cases read `Example`, as in the Default story, with a separate wrapping label in the long-text case. A case is the SplitButton\'s root `<div>` as an item of a flex container; a `focus-…` state keeps 6px of canvas round it, every other state none. `expanded` is `aria-expanded="true"` on the menu half at rest, which is what an open `MenuTrigger` sets.',
  parts: {
    primaryActionButton: '.fui-SplitButton__primaryActionButton',
    menuButton: '.fui-SplitButton__menuButton',
    icon: '.fui-SplitButton__primaryActionButton > .fui-Button__icon',
    menuIcon: '.fui-SplitButton__menuButton > .fui-MenuButton__menuIcon',
    // The chevron's drawing inside its slot.
    menuIconSvg: '.fui-SplitButton__menuButton > .fui-MenuButton__menuIcon > svg',
  },
  grammar: [
    ['splitbutton/long-text/medium/rest', 'The WithLongText story: the primary half is 280px wide and the menu half grows to its height'],
    ['splitbutton/<appearance>/<size>/<state>', 'appearance ∈ `secondary`, `primary`, `outline`, `subtle`, `transparent` (every appearance at `medium`; `small` and `large` for `secondary` only); state ∈ `rest`, `hover-primary`, `pressed-primary`, `focus-primary`, `hover-menu`, `pressed-menu`, `focus-menu`, `expanded`, `disabled`. Parts `primaryActionButton` and `menuButton` are the halves; `menuIcon`, and `menuIconSvg` inside it, the chevron'],
    ['splitbutton/icon-before/medium/<state>', 'a CalendarMonthRegular glyph before the label (part `icon`). state ∈ `rest`, `hover-primary`, `expanded`'],
    ['splitbutton/icon-after/medium/<state>', 'the glyph after the label (`iconPosition="after"`). state ∈ `rest`'],
    ['splitbutton/menu-icon/medium/<state>', 'the glyph before the label and FilterRegular as the menu half\'s icon (`menuIcon`), as the Icon story passes them. state ∈ `rest`, `hover-menu`, `expanded`'],
    ['splitbutton/icon-only/<size>/<state>', 'no label: the glyph, with `aria-label="Calendar"` on the primary half. state ∈ `rest`, `focus-primary`, `expanded`'],
    ['splitbutton/shape-<shape>/medium/<state>', 'shape ∈ `circular`, `square`; state ∈ `rest`, `focus-primary`, `focus-menu`'],
    ['splitbutton/disabled-focusable-<appearance>/medium/<state>', '`disabledFocusable`: drawn disabled and still two tab stops. appearance ∈ `secondary`, `primary`; state ∈ `rest`, `focus-primary`, `focus-menu`'],
  ],
  states: '`hover-…` and `pressed-…` are forced on the named half and on the root, as a real pointer over the half matches both: `:hover`, and `:hover:active`. `focus-…` is the `data-fui-focus-visible` attribute react-tabster sets on keyboard focus, with `:focus` and `:focus-visible`, on the named half. `disabled` is the real `disabled` prop. `expanded` is the real `aria-expanded` prop on the menu half, at rest.',
  fidelity: [
    {
      rest: sample + '/rest',
      hover: sample + '/hover-primary',
      pressed: sample + '/pressed-primary',
      focus: sample + '/focus-primary',
      target: '.fui-SplitButton__primaryActionButton',
      focusTarget: '.fui-SplitButton__primaryActionButton',
    },
    {
      rest: sample + '/rest',
      hover: sample + '/hover-menu',
      pressed: sample + '/pressed-menu',
      focus: sample + '/focus-menu',
      target: '.fui-SplitButton__menuButton',
      focusTarget: '.fui-SplitButton__menuButton',
    },
  ],
  notes: [
    "**The halves are two buttons in a row, and the line between them is the primary half's right border.** The primary half has square right corners, the menu half square left corners and no left border. Primary draws the line in `{{splitbutton/primary/medium/rest#parts.primaryActionButton.style.borderRightColor}}`, which its other borders do not have; disabled in `{{splitbutton/secondary/medium/disabled#parts.primaryActionButton.style.borderRightColor}}`.",
    "**The menu half is a MenuButton with nothing but its chevron**, {{splitbutton/secondary/medium/rest#parts.menuButton.box.width}}x{{splitbutton/secondary/medium/rest#parts.menuButton.box.height}} at medium: Button's icon-only padding round a {{splitbutton/secondary/medium/rest#parts.menuIcon.box.width}}px chevron with no margin, and a `min-width` of {{splitbutton/secondary/medium/rest#parts.menuButton.style.minWidth}}.",
    "**Each half has its own focus indicator**, squared on the joined side: the focused menu half keeps no left border, so its ring is thinner on that side.",
    "**Expanded is the menu half's alone.** The primary half stays at rest while the menu half takes MenuButton's selected look.",
  ],
};
