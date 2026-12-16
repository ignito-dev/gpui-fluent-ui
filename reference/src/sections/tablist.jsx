import * as React from 'react';
import {
  TabList, Tab, Button, Menu, MenuItem, MenuList, MenuPopover, MenuTrigger,
  Overflow, OverflowItem, useIsOverflowItemVisible, useOverflowMenu, tokens,
} from '@fluentui/react-components';
import {
  CalendarMonthFilled, CalendarMonthRegular, MoreHorizontalFilled, MoreHorizontalRegular, bundleIcon,
} from '@fluentui/react-icons';
import { CoreCase as Case, Group, Stage } from '../shell.jsx';
import { STATES, forceFor } from '../force.js';

/* TabList and Tab. A Tab's look depends on its TabList (size, orientation,
 * appearance), so every Tab case is a one-tab TabList with `data-case` on the
 * Tab. The selection indicator is the Tab's ::after and the hover indicator
 * its ::before. */

const CalendarMonth = bundleIcon(CalendarMonthFilled, CalendarMonthRegular);
const MoreHorizontal = bundleIcon(MoreHorizontalFilled, MoreHorizontalRegular);

const ORIENTATIONS = ['horizontal', 'vertical'];
const APPEARANCES = ['transparent', 'subtle', 'subtle-circular', 'filled-circular'];
const SIZES = ['small', 'medium', 'large'];
const SELECTIONS = ['unselected', 'selected'];

function tab(name, { orientation, appearance, size, content, selection, state }) {
  const f = forceFor('self', state, { ringPad: 4 });
  const icon = content === 'label' ? undefined : <CalendarMonth />;
  return (
    <Case key={name} name={name}>
      <TabList
        vertical={orientation === 'vertical'}
        appearance={appearance}
        size={size}
        selectedValue={selection === 'selected' ? 'tab' : 'none'}
        onTabSelect={() => {}}
      >
        <Tab data-case={name} value="tab" icon={icon} disabled={state === 'disabled'} aria-label="Tab" {...f.root}>
          {content === 'icon-only' ? null : 'Tab'}
        </Tab>
      </TabList>
    </Case>
  );
}

/* A tab list with more tabs than room, composed as Fluent's WithOverflow
 * story composes it: the TabList is the Overflow's container, each Tab is an
 * OverflowItem (priority 2 for the selected tab, 1 for the rest, so the
 * selected tab is the last to go), at least two stay, and a transparent
 * button with `role="tab"` after the tabs opens a Menu of the hidden ones.
 * Every tab carries the same glyph, as the single-tab cases do. */

const OVERFLOW_TABS = [
  ['today', 'Today'], ['agenda', 'Agenda'], ['day', 'Day'], ['three-days', 'Three days'],
  ['work-week', 'Work week'], ['week', 'Week'], ['month', 'Month'], ['search', 'Search'],
  ['messages', 'Messages'],
];

function OverflowMenuItem({ id, label }) {
  const visible = useIsOverflowItemVisible(id);
  if (visible) return null;
  return <MenuItem data-part={`menu-${id}`} icon={<CalendarMonth />}>{label}</MenuItem>;
}

function OverflowMenu({ name, open, state }) {
  const { ref, isOverflowing, overflowCount } = useOverflowMenu();
  if (!isOverflowing) return null;
  return (
    <Menu hasIcons open={open}>
      <MenuTrigger disableButtonEnhancement>
        <Button appearance="transparent" ref={ref} icon={<MoreHorizontal />} style={{ alignSelf: 'center' }}
          aria-label={`${overflowCount} more tabs`} role="tab" data-part="more"
          data-part-of={open ? name : undefined} {...forceFor('self', state).root} />
      </MenuTrigger>
      <MenuPopover data-case={open ? name : undefined} data-case-pad="22">
        <MenuList data-part="menu" style={{ backgroundColor: tokens.colorNeutralBackground1 }}>
          {OVERFLOW_TABS.map(([id, label]) => <OverflowMenuItem key={id} id={id} label={label} />)}
        </MenuList>
      </MenuPopover>
    </Menu>
  );
}

function OverflowList({ name, orientation, size, selected, open, state }) {
  const vertical = orientation === 'vertical';
  return (
    <Overflow minimumVisible={2} overflowAxis={orientation}>
      <TabList data-case={open ? undefined : name} vertical={vertical} size={size}
        selectedValue={selected} onTabSelect={() => {}} style={vertical ? { height: 240 } : { width: 420 }}>
        {OVERFLOW_TABS.map(([id, label]) => (
          <OverflowItem key={id} id={id} priority={id === selected ? 2 : 1}>
            <Tab data-part={`tab-${id}`} value={id} icon={<span><CalendarMonth /></span>}>{label}</Tab>
          </OverflowItem>
        ))}
        <OverflowMenu name={name} open={open} state={state} />
      </TabList>
    </Overflow>
  );
}

const OVERFLOW_CASES = [
  ['horizontal', 'small', 'rest'], ['horizontal', 'medium', 'rest'], ['horizontal', 'large', 'rest'],
  ['horizontal', 'medium', 'hover'], ['horizontal', 'medium', 'pressed'], ['horizontal', 'medium', 'focus'],
  ['horizontal', 'medium', 'selected-end'], ['horizontal', 'medium', 'open'],
  ['vertical', 'medium', 'rest'], ['vertical', 'medium', 'open'],
];

function overflowCase([orientation, size, mode]) {
  const name = `tablist/${orientation}/transparent/${size}/overflow/${mode}`;
  const open = mode === 'open';
  const state = ['hover', 'pressed', 'focus'].includes(mode) ? mode : 'rest';
  const selected = mode === 'selected-end' ? 'messages' : 'today';
  const list = <OverflowList {...{ name, orientation, size, selected, open, state }} />;
  return open
    ? <Stage key={name} name={name} width={orientation === 'vertical' ? 300 : 640} height={orientation === 'vertical' ? 480 : 300} padding={16}>{list}</Stage>
    : <Case key={name} name={name}>{list}</Case>;
}

function Render() {
  const out = [];
  for (const orientation of ORIENTATIONS) {
    for (const appearance of APPEARANCES) {
      out.push(
        <Group key={`${orientation}-${appearance}`} title={`Tab · ${orientation} · appearance=${appearance}`}>
          {SIZES.flatMap((size) =>
            SELECTIONS.flatMap((selection) =>
              STATES.map((state) =>
                tab(`tablist/${orientation}/${appearance}/${size}/label/${selection}/${state}`, { orientation, appearance, size, content: 'label', selection, state }),
              ),
            ),
          )}
          {SIZES.flatMap((size) =>
            ['icon-label', 'icon-only'].flatMap((content) =>
              SELECTIONS.map((selection) =>
                tab(`tablist/${orientation}/${appearance}/${size}/${content}/${selection}/rest`, { orientation, appearance, size, content, selection, state: 'rest' }),
              ),
            ),
          )}
        </Group>,
      );
    }
  }
  out.push(
    <Group key="lists" title="TabList · three tabs, the second selected">
      {ORIENTATIONS.flatMap((orientation) =>
        APPEARANCES.flatMap((appearance) =>
          SIZES.map((size) => {
            const name = `tablist/${orientation}/${appearance}/${size}/list`;
            return (
              <Case key={name} name={name}>
                <TabList data-case={name} vertical={orientation === 'vertical'} appearance={appearance} size={size} selectedValue="b" onTabSelect={() => {}}>
                  <Tab data-part="tab1" value="a">First</Tab>
                  <Tab data-part="tab2" value="b">Second</Tab>
                  <Tab data-part="tab3" value="c">Third</Tab>
                </TabList>
              </Case>
            );
          }),
        ),
      )}
    </Group>,
  );
  out.push(
    <Group key="overflow" title="TabList · overflow: a narrow list, the hidden tabs in a menu">
      {OVERFLOW_CASES.map(overflowCase)}
    </Group>,
  );
  return out;
}

export default {
  id: 'tablist',
  component: 'TabList',
  // The open overflow menus would otherwise be measured flipped above their
  // button, far down a page taller than the viewport.
  fitViewport: true,
  parts: {
    icon: '.fui-Tab__icon',
    content: '.fui-Tab__content',
    indicator: '.fui-Tab::after',
    hoverIndicator: '.fui-Tab::before',
  },
  grammar: [
    ['tablist/<orientation>/<appearance>/<size>/<content>/<selection>/<state>', 'One `Tab` (the case element) in its own `TabList`. orientation ∈ `horizontal`, `vertical`; appearance ∈ `transparent` (the default), `subtle`, `subtle-circular`, `filled-circular`; size ∈ `small`, `medium`, `large`; content ∈ `label`, `icon-label`, `icon-only`; selection ∈ `unselected`, `selected`; state ∈ `rest`, `hover`, `pressed`, `focus`, `disabled`. All five states for `label`; `rest` only for the two icon contents'],
    ['tablist/<orientation>/<appearance>/<size>/list', 'A `TabList` (the case element) of three tabs, the second selected. Parts `tab1`…`tab3` are the tabs; the other parts are the first tab\'s'],
    ['tablist/<orientation>/transparent/<size>/overflow/<mode>', 'Nine tabs with a glyph and a label in an `Overflow` (`minimumVisible` 2), the `TabList` (the case element) 420px wide, or 240px tall when vertical, as Fluent\'s WithOverflow story composes it. Parts `tab-<value>` are the tabs shown and `more` the overflow button (a transparent `Button` with `role="tab"`). mode ∈ `rest`, `hover`, `pressed`, `focus` (forced on `more`), `selected-end` (the last tab selected, so it stays and an earlier one goes) and `open`, where the case element is the menu\'s `MenuPopover`, with parts `menu` (its list) and `menu-<value>` (one item a hidden tab) and the button as an outside part. Horizontal at the three sizes at rest and medium in every mode; vertical medium at rest and open'],
  ],
  states: '`hover` forces `:hover` on the Tab, `pressed` forces `:hover:active`, `focus` sets `data-fui-focus-visible` (and forces `:focus`), `disabled` is the real prop on the Tab. Part `indicator` is the selection indicator (the Tab\'s `::after`) and `hoverIndicator` the Tab\'s `::before`; both are also recorded as the case\'s `after` / `before`.',
  fidelity: [
    { rest: 'tablist/horizontal/transparent/medium/label/unselected/rest', hover: 'tablist/horizontal/transparent/medium/label/unselected/hover', pressed: 'tablist/horizontal/transparent/medium/label/unselected/pressed', focus: 'tablist/horizontal/transparent/medium/label/unselected/focus' },
    { rest: 'tablist/horizontal/transparent/medium/label/selected/rest', hover: 'tablist/horizontal/transparent/medium/label/selected/hover', pressed: 'tablist/horizontal/transparent/medium/label/selected/pressed', focus: 'tablist/horizontal/transparent/medium/label/selected/focus' },
    { rest: 'tablist/vertical/subtle/small/label/selected/rest', hover: 'tablist/vertical/subtle/small/label/selected/hover', pressed: 'tablist/vertical/subtle/small/label/selected/pressed', focus: 'tablist/vertical/subtle/small/label/selected/focus' },
    { rest: 'tablist/horizontal/filled-circular/medium/label/unselected/rest', hover: 'tablist/horizontal/filled-circular/medium/label/unselected/hover', pressed: 'tablist/horizontal/filled-circular/medium/label/unselected/pressed', focus: 'tablist/horizontal/filled-circular/medium/label/unselected/focus' },
  ],
  notes: [
    "**A tab does not change width when it becomes selected, although its text goes from {{tablist/horizontal/transparent/medium/label/unselected/rest#parts.content.style.fontWeight}} to {{tablist/horizontal/transparent/medium/label/selected/rest#parts.content.style.fontWeight}}.** Unselected is {{tablist/horizontal/transparent/medium/label/unselected/rest#box.width}}x{{tablist/horizontal/transparent/medium/label/unselected/rest#box.height}} and selected is {{tablist/horizontal/transparent/medium/label/selected/rest#box.width}}x{{tablist/horizontal/transparent/medium/label/selected/rest#box.height}}: Fluent renders a hidden semibold copy of the label in the same grid cell to reserve the width. Measure the label at semibold to size a tab.",
    "**The selection indicator is the tab's `::after`, and it is as wide as the label's text, not the tab.** {{tablist/horizontal/transparent/medium/label/selected/rest#after.height}} tall, `{{tablist/horizontal/transparent/medium/label/selected/rest#after.backgroundColor}}`, radius {{tablist/horizontal/transparent/medium/label/selected/rest#after.borderTopLeftRadius}}, at left {{tablist/horizontal/transparent/medium/label/selected/rest#after.left}} / right {{tablist/horizontal/transparent/medium/label/selected/rest#after.right}} / bottom {{tablist/horizontal/transparent/medium/label/selected/rest#after.bottom}} of a tab whose padding is {{tablist/horizontal/transparent/medium/label/selected/rest#style.paddingTop|px}}/{{tablist/horizontal/transparent/medium/label/selected/rest#style.paddingRight|px}}/{{tablist/horizontal/transparent/medium/label/selected/rest#style.paddingBottom|px}}/{{tablist/horizontal/transparent/medium/label/selected/rest#style.paddingLeft|px}}. It is {{tablist/horizontal/transparent/medium/label/selected/rest#after.width|px}}px wide in a {{tablist/horizontal/transparent/medium/label/selected/rest#box.width}}px tab: inset by the tab's horizontal padding plus the label's own {{tablist/horizontal/transparent/medium/label/selected/rest#parts.content.style.paddingLeft}}. Small tabs have a thinner one: {{tablist/horizontal/transparent/small/label/selected/rest#after.height}}.",
    "**Hover draws a second, grey indicator with `::before`**, in the same place: `{{tablist/horizontal/transparent/medium/label/unselected/hover#before.backgroundColor}}` on hover, `{{tablist/horizontal/transparent/medium/label/unselected/pressed#before.backgroundColor}}` pressed, {{tablist/horizontal/transparent/medium/label/unselected/hover#before.height}} tall. A selected tab keeps its brand indicator on top, darkened: `{{tablist/horizontal/transparent/medium/label/selected/hover#after.backgroundColor}}` hover, `{{tablist/horizontal/transparent/medium/label/selected/pressed#after.backgroundColor}}` pressed.",
    "**Text colour.** Unselected `{{tablist/horizontal/transparent/medium/label/unselected/rest#parts.content.style.color}}` → hover `{{tablist/horizontal/transparent/medium/label/unselected/hover#parts.content.style.color}}`; selected `{{tablist/horizontal/transparent/medium/label/selected/rest#parts.content.style.color}}`; disabled `{{tablist/horizontal/transparent/medium/label/unselected/disabled#parts.content.style.color}}`, and a disabled selected tab's indicator is `{{tablist/horizontal/transparent/medium/label/selected/disabled#after.backgroundColor}}`. The `transparent` tab never gets a background; `subtle` gets `{{tablist/horizontal/subtle/medium/label/unselected/hover#style.backgroundColor}}` on hover.",
    "**Keyboard focus is a box-shadow ring, not a pseudo-element**: `box-shadow: {{tablist/horizontal/transparent/medium/label/unselected/focus#style.boxShadow}}` plus an outline of {{tablist/horizontal/transparent/medium/label/unselected/focus#style.outlineWidth}} {{tablist/horizontal/transparent/medium/label/unselected/focus#style.outlineStyle}} `{{tablist/horizontal/transparent/medium/label/unselected/focus#style.outlineColor}}`, on a tab with radius {{tablist/horizontal/transparent/medium/label/unselected/focus#style.borderTopLeftRadius}}.",
    "**Sizes.** small {{tablist/horizontal/transparent/small/label/selected/rest#box.width}}x{{tablist/horizontal/transparent/small/label/selected/rest#box.height}} with padding {{tablist/horizontal/transparent/small/label/selected/rest#style.paddingTop|px}}/{{tablist/horizontal/transparent/small/label/selected/rest#style.paddingRight|px}}/{{tablist/horizontal/transparent/small/label/selected/rest#style.paddingBottom|px}}/{{tablist/horizontal/transparent/small/label/selected/rest#style.paddingLeft|px}} and gap {{tablist/horizontal/transparent/small/label/selected/rest#style.columnGap}}; medium {{tablist/horizontal/transparent/medium/label/selected/rest#box.width}}x{{tablist/horizontal/transparent/medium/label/selected/rest#box.height}} with padding {{tablist/horizontal/transparent/medium/label/selected/rest#style.paddingTop|px}}/{{tablist/horizontal/transparent/medium/label/selected/rest#style.paddingRight|px}}/{{tablist/horizontal/transparent/medium/label/selected/rest#style.paddingBottom|px}}/{{tablist/horizontal/transparent/medium/label/selected/rest#style.paddingLeft|px}}; large {{tablist/horizontal/transparent/large/label/selected/rest#box.width}}x{{tablist/horizontal/transparent/large/label/selected/rest#box.height}} with padding {{tablist/horizontal/transparent/large/label/selected/rest#style.paddingTop|px}}/{{tablist/horizontal/transparent/large/label/selected/rest#style.paddingRight|px}}/{{tablist/horizontal/transparent/large/label/selected/rest#style.paddingBottom|px}}/{{tablist/horizontal/transparent/large/label/selected/rest#style.paddingLeft|px}} at {{tablist/horizontal/transparent/large/label/selected/rest#parts.content.style.fontSize|px}}/{{tablist/horizontal/transparent/large/label/selected/rest#parts.content.style.lineHeight|px}}. Small and medium are both {{tablist/horizontal/transparent/medium/label/selected/rest#parts.content.style.fontSize|px}}/{{tablist/horizontal/transparent/medium/label/selected/rest#parts.content.style.lineHeight|px}}. The label has {{tablist/horizontal/transparent/medium/label/selected/rest#parts.content.style.paddingLeft}} of padding each side.",
    "**Icons.** {{tablist/horizontal/transparent/medium/icon-label/selected/rest#parts.icon.box.width}}x{{tablist/horizontal/transparent/medium/icon-label/selected/rest#parts.icon.box.height}} with a {{tablist/horizontal/transparent/medium/icon-label/selected/rest#style.columnGap}} gap before the label; a selected tab's icon is `{{tablist/horizontal/transparent/medium/icon-label/selected/rest#parts.icon.style.color}}` and an unselected one `{{tablist/horizontal/transparent/medium/icon-label/unselected/rest#parts.icon.style.color}}`. Icon-only is {{tablist/horizontal/transparent/medium/icon-only/selected/rest#box.width}}x{{tablist/horizontal/transparent/medium/icon-only/selected/rest#box.height}}.",
    "**Vertical tabs are shorter and the indicator moves to the left edge.** {{tablist/vertical/transparent/medium/label/selected/rest#box.width}}x{{tablist/vertical/transparent/medium/label/selected/rest#box.height}} with padding {{tablist/vertical/transparent/medium/label/selected/rest#style.paddingTop|px}}/{{tablist/vertical/transparent/medium/label/selected/rest#style.paddingRight|px}}/{{tablist/vertical/transparent/medium/label/selected/rest#style.paddingBottom|px}}/{{tablist/vertical/transparent/medium/label/selected/rest#style.paddingLeft|px}}; the indicator is {{tablist/vertical/transparent/medium/label/selected/rest#after.width|px}}x{{tablist/vertical/transparent/medium/label/selected/rest#after.height|px}} at left {{tablist/vertical/transparent/medium/label/selected/rest#after.left}}, top {{tablist/vertical/transparent/medium/label/selected/rest#after.top}}.",
    "**The circular appearances are pills with no indicator.** {{tablist/horizontal/subtle-circular/medium/label/unselected/rest#box.width}}x{{tablist/horizontal/subtle-circular/medium/label/unselected/rest#box.height}}, radius {{tablist/horizontal/subtle-circular/medium/label/unselected/rest#style.borderTopLeftRadius}}, a {{tablist/horizontal/subtle-circular/medium/label/unselected/rest#style.borderTopWidth}} border and padding {{tablist/horizontal/subtle-circular/medium/label/unselected/rest#style.paddingTop|px}}/{{tablist/horizontal/subtle-circular/medium/label/unselected/rest#style.paddingRight|px}}/{{tablist/horizontal/subtle-circular/medium/label/unselected/rest#style.paddingBottom|px}}/{{tablist/horizontal/subtle-circular/medium/label/unselected/rest#style.paddingLeft|px}}. `subtle-circular` selected: background `{{tablist/horizontal/subtle-circular/medium/label/selected/rest#style.backgroundColor}}`, border `{{tablist/horizontal/subtle-circular/medium/label/selected/rest#style.borderTopColor}}`, text `{{tablist/horizontal/subtle-circular/medium/label/selected/rest#parts.content.style.color}}`; unselected hover: background `{{tablist/horizontal/subtle-circular/medium/label/unselected/hover#style.backgroundColor}}`, border `{{tablist/horizontal/subtle-circular/medium/label/unselected/hover#style.borderTopColor}}`. `filled-circular`: unselected `{{tablist/horizontal/filled-circular/medium/label/unselected/rest#style.backgroundColor}}`, selected `{{tablist/horizontal/filled-circular/medium/label/selected/rest#style.backgroundColor}}` with `{{tablist/horizontal/filled-circular/medium/label/selected/rest#parts.content.style.color}}` text. A circular list has a {{tablist/horizontal/subtle-circular/medium/list#style.columnGap}} gap between tabs; the others have none (`{{tablist/horizontal/transparent/medium/list#style.columnGap}}`).",
    "**High contrast.** The indicator is `{{high-contrast:tablist/horizontal/transparent/medium/label/selected/rest#after.backgroundColor}}`; a selected `filled-circular` tab is `{{high-contrast:tablist/horizontal/filled-circular/medium/label/selected/rest#style.backgroundColor}}` with `{{high-contrast:tablist/horizontal/filled-circular/medium/label/selected/rest#parts.content.style.color}}` text.",
  ],
  Render,
};
