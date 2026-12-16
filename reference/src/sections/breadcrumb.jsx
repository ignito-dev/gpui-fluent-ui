import * as React from 'react';
import {
  Breadcrumb, BreadcrumbButton, BreadcrumbDivider, BreadcrumbItem, Button, Menu, MenuItemLink,
  MenuList, MenuPopover, MenuTrigger, Tooltip, isTruncatableBreadcrumbContent,
  partitionBreadcrumbItems, truncateBreadcrumbLongName,
} from '@fluentui/react-components';
import {
  CalendarMonthFilled, CalendarMonthRegular, FolderFilled, FolderRegular, MoreHorizontalFilled,
  MoreHorizontalRegular, bundleIcon,
} from '@fluentui/react-icons';
import { CoreCase as Case, Group, Stage } from '../shell.jsx';
import { STATES, forceFor } from '../force.js';

/* Bundled as Fluent's Breadcrumb stories bundle theirs: an ancestor shows
 * the filled glyph while it is hovered or pressed. */
const Folder = bundleIcon(FolderFilled, FolderRegular);
const CalendarMonth = bundleIcon(CalendarMonthFilled, CalendarMonthRegular);
const MoreHorizontal = bundleIcon(MoreHorizontalFilled, MoreHorizontalRegular);

/* Names longer than Fluent's 30 characters, cut by Fluent's own helper as
 * its BreadcrumbWithTooltip story cuts them: a truncated item is wrapped in
 * a tooltip holding its whole name. */
const LONG_ANCESTOR = 'Quarterly plans for every region';
const LONG_CURRENT = 'Reviews of the annual report draft';

/** One item, as the story's `renderItem` draws it. */
function LongItem({ name, current, part, tooltip, partOf }) {
  const button = (
    <BreadcrumbButton data-part={part} {...(partOf ? { 'data-part-of': partOf } : {})} current={current}>
      {isTruncatableBreadcrumbContent(name, 30) ? truncateBreadcrumbLongName(name) : name}
    </BreadcrumbButton>
  );
  return (
    <BreadcrumbItem>
      {isTruncatableBreadcrumbContent(name, 30) ? (
        <Tooltip withArrow relationship="label" {...tooltip} content={{ children: name, ...(tooltip?.content || {}) }}>
          {button}
        </Tooltip>
      ) : button}
    </BreadcrumbItem>
  );
}

/** A path whose last two names are long; `tooltip` is given to the ancestor's tooltip. */
function LongPath({ size, tooltip, partOf, caseProps }) {
  return (
    <Breadcrumb {...caseProps} size={size} aria-label="File path">
      <LongItem name="Files" part="first" />
      <BreadcrumbDivider />
      <LongItem name={LONG_ANCESTOR} part={partOf ? 'trigger' : 'long'} tooltip={tooltip} partOf={partOf} />
      <BreadcrumbDivider />
      <LongItem name={LONG_CURRENT} part="current" current />
    </Breadcrumb>
  );
}

const OVERFLOW_ITEMS = Array.from({ length: 8 }, (_, index) => ({
  index,
  label: `Item ${index}`,
  href: '#file-path',
  icon: index === 1 ? <CalendarMonth /> : index === 5 ? <CalendarMonthRegular /> : undefined,
  disabled: index === 5 || undefined,
}));

function OverflowPath({ size, name, open = false }) {
  const { startDisplayedItems, overflowItems, endDisplayedItems } = partitionBreadcrumbItems({
    items: OVERFLOW_ITEMS, maxDisplayedItems: 5,
  });
  const item = ({ index, label, ...props }) => (
    <React.Fragment key={index}>
      <BreadcrumbItem>
        <BreadcrumbButton current={index === 7} {...props}>{label}</BreadcrumbButton>
      </BreadcrumbItem>
      {index !== 7 && <BreadcrumbDivider />}
    </React.Fragment>
  );
  return (
    <Breadcrumb size={size} aria-label="File path" {...(!open && { 'data-case': name, 'data-case-pad': '4' })}>
      {startDisplayedItems.map(item)}
      <BreadcrumbItem>
        <Menu hasIcons open={open}>
          <MenuTrigger disableButtonEnhancement>
            <Button appearance="subtle" icon={<MoreHorizontal />} aria-label="3 more items"
              data-part={open ? 'trigger' : 'overflow'} data-part-of={open ? name : undefined} />
          </MenuTrigger>
          <MenuPopover data-case={open ? name : undefined} data-case-pad="24">
            <MenuList>
              {overflowItems.map(({ index, label, ...props }) => (
                <MenuItemLink key={index} data-part={`item${index}`} {...props}>{label}</MenuItemLink>
              ))}
            </MenuList>
          </MenuPopover>
        </Menu>
      </BreadcrumbItem>
      <BreadcrumbDivider />
      {endDisplayedItems.map(item)}
    </Breadcrumb>
  );
}

function Render() {
  const sizes = ['small', 'medium', 'large'].map((size) => (
    <Group key={size} title={`Breadcrumb · ${size}`}>
      {['tab', 'arrow'].flatMap((focusMode) => ['ancestor', 'current'].flatMap((item) => STATES.map((state) => {
        const name = `breadcrumb/${size}/${focusMode}/${item}/${state}`;
        const props = { disabled: state === 'disabled', ...forceFor('self', state).root };
        return (
          <Case key={name} name={name}>
            <Breadcrumb data-case={name} data-case-pad="4" size={size} focusMode={focusMode} aria-label="File path">
              <BreadcrumbItem>
                <BreadcrumbButton data-part="ancestor" href="#files" icon={{ children: <Folder />, 'data-part': 'icon' }}
                  {...(item === 'ancestor' ? props : {})}>Files</BreadcrumbButton>
              </BreadcrumbItem>
              <BreadcrumbDivider />
              <BreadcrumbItem>
                <BreadcrumbButton data-part="current" current
                  {...(item === 'current' ? props : {})}>Reports</BreadcrumbButton>
              </BreadcrumbItem>
            </Breadcrumb>
          </Case>
        );
      })))}
    </Group>
  ));
  const tooltip = 'breadcrumb/medium/tooltip/above';
  const overflow = 'breadcrumb/medium/overflow/below';
  return (
    <>
      {sizes}
      <Group title="Breadcrumb · long names, truncated, with a tooltip">
        {['small', 'medium', 'large'].map((size) => {
          const name = `breadcrumb/${size}/truncated/rest`;
          return (
            <Case key={name} name={name}>
              <LongPath size={size} caseProps={{ 'data-case': name, 'data-case-pad': '4' }} />
            </Case>
          );
        })}
        <Stage name={tooltip} width={640} height={96} align="flex-end">
          <LongPath
            size="medium"
            // The stage is below the first screen of this long page, where
            // Floating UI's hide middleware marks the trigger as out of view
            // and Fluent's styles hide the surface; on screen it is shown, so
            // keep it visible. Its position is computed as usual.
            tooltip={{ visible: true, content: { 'data-case': tooltip, 'data-case-pad': '12', style: { visibility: 'visible', pointerEvents: 'none' } } }}
            partOf={tooltip}
            caseProps={{ 'data-part-of': tooltip, 'data-part': 'breadcrumb' }}
          />
        </Stage>
      </Group>
      <Group title="Breadcrumb · overflow menu">
        {['small', 'medium', 'large'].map((size) => {
          const name = `breadcrumb/${size}/overflow/rest`;
          return <Case key={name} name={name}><OverflowPath size={size} name={name} /></Case>;
        })}
        <Stage name={overflow} width={640} height={210}>
          <OverflowPath size="medium" name={overflow} open />
        </Stage>
      </Group>
    </>
  );
}

const sample = 'breadcrumb/medium/tab/ancestor';
export default {
  id: 'breadcrumb',
  component: 'Breadcrumb',
  // The arrow's selectors are the Tooltip section's; only the tooltip case
  // has an element they match.
  parts: {
    list: '.fui-Breadcrumb__list', divider: '.fui-BreadcrumbDivider',
    overflowIcon: '[data-part=overflow] .fui-Button__icon',
    arrow: ':scope > div', arrowShape: ':scope > div::before',
  },
  grammar: [['breadcrumb/<size>/<focus-mode>/<item>/<state>',
    'Small, medium or large. Tab or arrow navigation. The state targets the ancestor link or the current page button.'],
  ['breadcrumb/<size>/truncated/rest',
    'Files, then two names longer than 30 characters, cut by Fluent\'s `truncateBreadcrumbLongName` as its BreadcrumbWithTooltip story cuts them, each in a `Tooltip` holding the whole name: parts `first`, `long` (the ancestor) and `current`'],
  ['breadcrumb/medium/tooltip/above',
    'The tooltip of that ancestor, shown above it as the Tooltip section shows one: the case element is the tooltip, with its `arrow` and `arrowShape`, the ancestor as part `trigger` and the breadcrumb as part `breadcrumb`'],
  ['breadcrumb/<size>/overflow/rest', 'Eight items partitioned at five visible items, as in BreadcrumbWithOverflow. The medium subtle `Button` and its bundled ellipsis are parts `overflow` and `overflowIcon` at all three breadcrumb sizes'],
  ['breadcrumb/medium/overflow/below', 'The overflow menu, open below the same `trigger`, with the three hidden items']],
  states: 'The current page uses current; disabled uses the button’s disabled prop. Hover, press and focus are forced on the element being exercised.',
  fidelity: [{ rest: sample + '/rest', hover: sample + '/hover', pressed: sample + '/pressed', focus: sample + '/focus', target: 'a' }],
  notes: [
    "**The chevron has its own size tier.** Divider widths go from {{breadcrumb/small/tab/ancestor/rest#parts.divider.box.width}} to {{breadcrumb/medium/tab/ancestor/rest#parts.divider.box.width}} to {{breadcrumb/large/tab/ancestor/rest#parts.divider.box.width}}px. It begins at x={{breadcrumb/medium/tab/ancestor/rest#parts.divider.box.x}} in the medium specimen, directly beside the ancestor.",
    "**The current page retains the text colour at rest.** The ancestor and current controls use `{{breadcrumb/medium/tab/ancestor/rest#parts.ancestor.style.color}}` and `{{breadcrumb/medium/tab/ancestor/rest#parts.current.style.color}}`. Disabled ancestor text is `{{breadcrumb/medium/tab/ancestor/disabled#parts.ancestor.style.color}}`.",
    "**A long name is cut, not shrunk.** Fluent's helper keeps the first 30 characters and adds three full stops (\"...\", not an ellipsis character): the ancestor is {{breadcrumb/medium/truncated/rest#parts.long.box.width}}px wide at medium and the current item {{breadcrumb/medium/truncated/rest#parts.current.box.width}}px. The tooltip holds the whole name above the item, with an arrow, and names the item (`relationship=\"label\"`).",
    "**Ancestor feedback is on the button.** The background changes to `{{breadcrumb/medium/tab/ancestor/hover#parts.ancestor.style.backgroundColor}}` on hover and `{{breadcrumb/medium/tab/ancestor/pressed#parts.ancestor.style.backgroundColor}}` under press. The surrounding breadcrumb retains its own palette.",
  ],
  Render,
};
