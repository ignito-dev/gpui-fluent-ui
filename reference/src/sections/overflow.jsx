import * as React from 'react';
import {
  Button, Menu, MenuItem, MenuList, MenuPopover, MenuTrigger,
  Overflow, OverflowDivider, OverflowItem, useIsOverflowItemVisible, useOverflowMenu, ToolbarDivider,
} from '@fluentui/react-components';
import { MoreHorizontalRegular } from '@fluentui/react-icons';
import { CoreCase as Case, Group, Stage } from '../shell.jsx';
import { forceFor } from '../force.js';

const ITEMS = ['New', 'Open', 'Save', 'Print', 'Share'];

function HiddenItem({ label }) {
  const visible = useIsOverflowItemVisible(label);
  return visible ? null : <MenuItem data-part={`menu${label}`}>{label}</MenuItem>;
}

function OverflowMenu({ name, open, state }) {
  const { ref, isOverflowing, overflowCount } = useOverflowMenu();
  if (!isOverflowing) return null;
  return (
    <Menu open={open} positioning={{ autoSize: false }}>
      <MenuTrigger disableButtonEnhancement>
        <Button ref={ref} data-part="trigger" data-part-of={open ? name : undefined} icon={<MoreHorizontalRegular />}
          aria-label={`${overflowCount} more actions`} {...forceFor('self', state).root} />
      </MenuTrigger>
      <MenuPopover data-case={open ? name : undefined} data-case-pad="22">
        <MenuList data-part="menu">{ITEMS.map((label) => <HiddenItem key={label} label={label} />)}</MenuList>
      </MenuPopover>
    </Menu>
  );
}

function Bar({ name, axis, direction, width, height, open, state }) {
  const vertical = axis === 'vertical';
  return (
    <Overflow overflowAxis={axis} overflowDirection={direction} padding={4} minimumVisible={1}>
      <div data-case={open ? undefined : name} data-case-pad="4" role="group" aria-label="File actions"
        style={{
          display: 'grid', gridAutoFlow: vertical ? 'row' : 'column', gridAutoColumns: 'max-content',
          gridAutoRows: 'max-content', placeContent: 'start', alignItems: 'start', gap: 4, width, height,
        }}>
        {ITEMS.map((label, i) => (
          <React.Fragment key={label}>
            {i === 2 && <OverflowDivider groupId="output"><ToolbarDivider vertical={!vertical} /></OverflowDivider>}
            <OverflowItem id={label} groupId={i < 2 ? 'source' : 'output'} {...(i === 0 ? { pinned: true } : { priority: i === 2 ? 2 : 1 })}>
              <Button data-action={label}>{label}</Button>
            </OverflowItem>
          </React.Fragment>
        ))}
        <OverflowMenu name={name} open={open} state={state} />
      </div>
    </Overflow>
  );
}

function Render() {
  return ['horizontal', 'vertical'].map((axis) => (
    <Group key={axis} title={`Overflow · ${axis}`}>
      {['start', 'end'].flatMap((direction) =>
        ['full', 'collapsed'].flatMap((layout) => (layout === 'full' ? ['rest'] : ['rest', 'hover', 'pressed', 'focus', 'open']).map((state) => {
          const name = `overflow/${axis}/${direction}/${layout}/${state}`;
          const width = axis === 'vertical' ? 130 : layout === 'full' ? 570 : 375;
          const height = axis === 'horizontal' ? 36 : layout === 'full' ? 310 : 120;
          const bar = <Bar {...{ name, axis, direction, width, height, state }} open={state === 'open'} />;
          return state === 'open'
            ? <Stage key={name} name={name} width={axis === 'horizontal' ? 475 : 300} height={325} padding={16}>{bar}</Stage>
            : <Case key={name} name={name}>{bar}</Case>;
        })),
      )}
    </Group>
  ));
}

export default {
  id: 'overflow',
  component: 'Overflow',
  fitViewport: true,
  parts: {
    ...Object.fromEntries(ITEMS.map((label) => [label.toLowerCase(), `[data-action="${label}"]`])),
    divider: '.fui-Divider',
  },
  grammar: [['overflow/<axis>/<direction>/<layout>/<state>',
    'Horizontal or vertical with start or end overflow. Five actions, a pinned New button, a higher-priority Save button and a divider. Full fits all items. In collapsed cases, the menu button owns interaction and the open case measures the MenuPopover.']],
  states: 'Fluent’s overflow manager hides items at the smaller container size. The menu lists the items identified by useIsOverflowItemVisible. Its button is an outside part of the open surface.',
  notes: [
    "**The collapsed trigger is a separate button.** In the horizontal end-collapse specimen it is {{overflow/horizontal/end/collapsed/rest#parts.trigger.box.width}}px wide, starting at x={{overflow/horizontal/end/collapsed/rest#parts.trigger.box.x}}.",
    "**The menu measures its trigger separately.** In the open horizontal end-collapse case the menu is {{overflow/horizontal/end/collapsed/open#box.width}}px wide and the trigger is at y={{overflow/horizontal/end/collapsed/open#parts.trigger.box.y}} relative to it. Only the overflowed actions appear inside the menu.",
  ],
  Render,
};
