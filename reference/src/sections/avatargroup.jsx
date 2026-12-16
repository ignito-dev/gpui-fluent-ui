import * as React from 'react';
import { AvatarGroup, AvatarGroupItem, AvatarGroupPopover, partitionAvatarGroupItems } from '@fluentui/react-components';
import { CoreCase as Case, Group, Stage } from '../shell.jsx';
import picture from '../assets/test-picture.png';

/* AvatarGroup, composed as Fluent's stories compose it: the caller splits its
 * list with `partitionAvatarGroupItems`, renders the inline items as
 * AvatarGroupItems and hands the rest to an AvatarGroupPopover. The names are
 * invented. */

const SIZES = [16, 20, 24, 28, 32, 36, 40, 48, 56, 64, 72, 96, 120, 128];
// One size for each width of the overflow button's border.
const STATE_SIZES = [32, 40, 64, 96];
const STATES = ['hover', 'pressed', 'focus', 'open'];

const PEOPLE = [
  'Mira Castell', 'Jonas Petrov', 'Aiko Tanabe', 'Lucia Ferrand', 'Omar Haddad', 'Priya Raman',
  'Tomas Lindqvist', 'Nadia Okafor', 'Henrik Voss', 'Carmen Duarte', 'Felix Abernathy',
];

const FORCE = {
  hover: { 'data-force-pseudo': 'hover' },
  pressed: { 'data-force-pseudo': 'hover active' },
  focus: { 'data-force-attr': 'data-fui-focus-visible' },
};

/** What an item shows: initials (from its name), the test picture, or the person glyph (no name). */
const itemProps = (content, name) =>
  content === 'image' ? { name, image: { src: picture } } : content === 'icon' ? {} : { name };

/**
 * One group, as the stories write it. `group` are props of the AvatarGroup,
 * `popover` of the AvatarGroupPopover; `max` is `maxInlineItems`.
 */
function group(name, { people = PEOPLE, layout, size, max, content, group: groupProps = {}, popover = {} }) {
  const { inlineItems, overflowItems } = partitionAvatarGroupItems({ items: people, layout, maxInlineItems: max });
  return (
    <AvatarGroup layout={layout} size={size} {...groupProps}>
      {inlineItems.map((person) => <AvatarGroupItem key={person} {...itemProps(content, person)} />)}
      {overflowItems && (
        <AvatarGroupPopover {...popover}>
          {overflowItems.map((person) => <AvatarGroupItem key={person} {...itemProps(content, person)} />)}
        </AvatarGroupPopover>
      )}
    </AvatarGroup>
  );
}

/** A group whose own box is the case. */
function closed(name, options) {
  return (
    <Case key={name} name={name} bodyStyle={{ padding: 8 }}>
      {group(name, { ...options, group: { 'data-case': name, 'data-case-pad': '8' } })}
    </Case>
  );
}

/** One avatar and the overflow button, which stands for three more people. */
function overflow(name, { indicator, size, state, count }) {
  const options = {
    people: PEOPLE.slice(0, 4),
    max: 2,
    size,
    group: { 'data-case': name, 'data-case-pad': '8' },
    popover: { indicator, count, triggerButton: FORCE[state] },
  };
  if (state !== 'open') {
    return (
      <Case key={name} name={name} bodyStyle={{ padding: 8 }}>
        {group(name, options)}
      </Case>
    );
  }
  // Open: the real `open` prop. The surface opens above the button, so the
  // group is at the foot of a box with room for it.
  return (
    <Stage key={name} name={name} width={380} height={112 + size + 16} align="flex-end" justify="center" padding={8}>
      {group(name, { ...options, popover: { ...options.popover, open: true, trapFocus: false } })}
    </Stage>
  );
}

/** An open group whose popover surface is the case, with the overflow button as the part `trigger`. */
function surface(name, { people, max, layout, height }) {
  return (
    <Stage key={name} name={name} width={380} height={height + 32 + 16} align="flex-end" justify="center" padding={8}>
      {group(name, {
        people,
        max,
        layout,
        popover: {
          open: true,
          trapFocus: false,
          triggerButton: { 'data-part-of': name, 'data-part': 'trigger' },
          popoverSurface: { 'data-case': name, 'data-case-pad': '24' },
        },
      })}
    </Stage>
  );
}

function Render() {
  return (
    <>
      {['spread', 'stack'].map((layout) => (
        <Group key={layout} column title={`AvatarGroup · layout=${layout} · every size (four people and the overflow button)`}>
          {SIZES.map((size) => closed(`avatargroup/${layout}/${size}`, { layout, size }))}
        </Group>
      ))}
      <Group column title="AvatarGroup · no overflow (three people, maxInlineItems 5)">
        {['spread', 'stack'].map((layout) => closed(`avatargroup/${layout}/all-inline`, { layout, people: PEOPLE.slice(0, 3) }))}
      </Group>
      {['count', 'icon'].map((indicator) => (
        <Group key={indicator} column title={`AvatarGroup · overflow button · indicator=${indicator} · every size`}>
          {SIZES.map((size) => overflow(`avatargroup/overflow/${indicator}/${size}/rest`, { indicator, size, state: 'rest' }))}
        </Group>
      ))}
      {['count', 'icon'].map((indicator) => (
        <Group key={indicator} column title={`AvatarGroup · overflow button · indicator=${indicator} · states`}>
          {STATE_SIZES.flatMap((size) =>
            STATES.map((state) => overflow(`avatargroup/overflow/${indicator}/${size}/${state}`, { indicator, size, state })),
          )}
        </Group>
      ))}
      <Group column title="AvatarGroup · overflow button · a count over 99">
        {overflow('avatargroup/overflow/count-over-99/32/rest', { indicator: 'count', size: 32, state: 'rest', count: 120 })}
      </Group>
      {[2, 3].map((slices) => (
        <Group key={slices} column title={`AvatarGroup · layout=pie · ${slices} people · every size`}>
          {SIZES.map((size) => closed(`avatargroup/pie/${slices}/${size}`, { layout: 'pie', size, people: PEOPLE.slice(0, slices) }))}
        </Group>
      ))}
      <Group column title="AvatarGroup · layout=pie · one person, and keyboard focus">
        {closed('avatargroup/pie/1/32', { layout: 'pie', size: 32, people: PEOPLE.slice(0, 1) })}
        {[32, 64].map((size) =>
          closed(`avatargroup/pie/focus/${size}`, { layout: 'pie', size, people: PEOPLE.slice(0, 3), popover: { triggerButton: FORCE.focus } }),
        )}
      </Group>
      <Group column title="AvatarGroup · the test picture and the person glyph (size 32, and 64 for a pie)">
        {['image', 'icon'].flatMap((content) => [
          ...['spread', 'stack'].map((layout) =>
            closed(`avatargroup/content/${layout}/${content}/32`, { layout, content, people: PEOPLE.slice(0, 4), max: 3 }),
          ),
          ...[32, 64].map((size) =>
            closed(`avatargroup/content/pie/${content}/${size}`, { layout: 'pie', size, content, people: PEOPLE.slice(0, 3) }),
          ),
        ])}
      </Group>
      <Group column title="AvatarGroup · the open popover">
        {surface('avatargroup/popover/two', { people: PEOPLE.slice(0, 3), max: 2, height: 80 })}
        {surface('avatargroup/popover/scrolling', { people: PEOPLE, height: 220 })}
      </Group>
      <Group column title="AvatarGroup · the overflow button's tooltip">
        <Stage name="avatargroup/tooltip" width={260} height={96} align="flex-end" justify="center" padding={8}>
          {group('avatargroup/tooltip', {
            people: PEOPLE.slice(0, 4),
            max: 2,
            popover: {
              triggerButton: { 'data-part-of': 'avatargroup/tooltip', 'data-part': 'trigger' },
              // Fluent's own default text and relationship, held visible.
              tooltip: {
                visible: true,
                relationship: 'label',
                content: { children: 'View more people.', 'data-case': 'avatargroup/tooltip', 'data-case-pad': '12' },
              },
            },
          })}
        </Stage>
      </Group>
    </>
  );
}

const item = (n) => `:scope > div.fui-AvatarGroupItem:nth-of-type(${n})`;
const row = (n) => `.fui-AvatarGroupPopover__content > li:nth-of-type(${n})`;

export default {
  id: 'avatargroup',
  component: 'AvatarGroup',
  fitViewport: true,
  summary:
    'Every group is written as Fluent\'s stories write it: `partitionAvatarGroupItems` splits the list, the inline people are `AvatarGroupItem`s and the rest go to an `AvatarGroupPopover`. Eleven invented people; an avatar shows initials unless the case says otherwise. A closed group\'s PNG is padded by 8px for the stack layout\'s rings; the popover\'s is the union of the surface and the overflow button, padded by 24px for the shadow.',
  parts: {
    item1: item(1),
    item2: item(2),
    item3: item(3),
    item4: item(4),
    initials1: `${item(1)} .fui-Avatar__initials`,
    initials2: `${item(2)} .fui-Avatar__initials`,
    initials3: `${item(3)} .fui-Avatar__initials`,
    initials4: `${item(4)} .fui-Avatar__initials`,
    icon1: `${item(1)} .fui-Avatar__icon`,
    icon2: `${item(2)} .fui-Avatar__icon`,
    icon3: `${item(3)} .fui-Avatar__icon`,
    image1: `${item(1)} .fui-Avatar__image`,
    image2: `${item(2)} .fui-Avatar__image`,
    image3: `${item(3)} .fui-Avatar__image`,
    overflow: ':scope > .fui-AvatarGroupPopover__triggerButton',
    overflowIcon: ':scope > .fui-AvatarGroupPopover__triggerButton > svg',
    content: '.fui-AvatarGroupPopover__content',
    row1: row(1),
    row2: row(2),
    row7: row(7),
    rowAvatar1: `${row(1)} .fui-Avatar`,
    rowInitials1: `${row(1)} .fui-Avatar__initials`,
    rowLabel1: `${row(1)} .fui-AvatarGroupItem__overflowLabel`,
    rowLabel2: `${row(2)} .fui-AvatarGroupItem__overflowLabel`,
  },
  grammar: [
    ['avatargroup/<layout>/<size>', 'layout ∈ `spread` (the default), `stack`; size ∈ `16`, `20`, `24`, `28`, `32`, `36`, `40`, `48`, `56`, `64`, `72`, `96`, `120`, `128`. All eleven people with the default `maxInlineItems` of 5: the last four inline (parts `item1` to `item4`, their discs `initials1` to `initials4`) and the overflow button (part `overflow`) for the first seven. The indicator is the default: the icon below size 24, the count from there'],
    ['avatargroup/<layout>/all-inline', 'three people, size 32: no more than `maxInlineItems`, so there is no overflow button'],
    ['avatargroup/overflow/<indicator>/<size>/<state>', 'a spread group of four people with `maxInlineItems` 2: one avatar and the overflow button, which stands for three. indicator ∈ `count`, `icon` (the `indicator` prop, set); state `rest` at every size, and `hover`, `pressed`, `focus`, `open` at 32, 40, 64 and 96, one size for each width of the button\'s border. `count-over-99` is `count={120}` at 32'],
    ['avatargroup/pie/<people>/<size>', 'layout `pie` with `1` (size 32 only), `2` or `3` people at every size. Parts `item1` to `item3` are the slices, as boxes after their clip and transform are **not** applied (see the notes); the transparent button over the pie is the part `overflow`. `pie/focus/<size>` is three people with keyboard focus on that button, at 32 and 64'],
    ['avatargroup/content/<layout>/<content>/<size>', 'content ∈ `image` (every avatar shows the test picture, `reference/src/assets/test-picture.png`), `icon` (no name: the person glyph, in the first of the colourful colours, dark red). Spread and stack: four people, `maxInlineItems` 3, size 32. Pie: three people at 32 and 64'],
    ['avatargroup/popover/<rows>', 'the open popover: the case element is the `PopoverSurface` and the overflow button is the part `trigger`, with `box.x` / `box.y` its offset from the surface\'s corner. rows ∈ `two` (three people, `maxInlineItems` 2: under the surface\'s minimum height) and `scrolling` (all eleven: seven rows, taller than the surface\'s maximum height). A partition never leaves one person over, so there is no case of one row'],
    ['avatargroup/tooltip', 'the overflow button\'s tooltip, held visible with Fluent\'s default text. The case element is the tooltip; the button is the part `trigger`'],
  ],
  states:
    '`hover` forces `:hover` and `pressed` `:hover:active` on the overflow button; `focus` sets `data-fui-focus-visible` on it; `open` is the real `open` prop, with the popover open above the button. The avatars are not interactive.',
  // Each real interaction has a group of its own, keyboard focus first. A real
  // hover brings up the button's tooltip, and while that tooltip is going away
  // tabster does not always mark the next keyboard focus; a real press ends in
  // a click, which opens the popover and leaves the button selected.
  fidelity: [
    {
      rest: 'avatargroup/overflow/count/32/rest',
      focus: 'avatargroup/overflow/count/32/focus',
      focusTarget: '.fui-AvatarGroupPopover__triggerButton',
      // `outline-style` is `none` either way. Its width and colour are the
      // browser's own for a focused element and for one that is not, and the
      // forced button is not focused: nothing of either is painted.
      ignore: { focus: ['parts.overflow.style.outlineWidth', 'parts.overflow.style.outlineColor'] },
    },
    {
      rest: 'avatargroup/overflow/count/40/rest',
      hover: 'avatargroup/overflow/count/40/hover',
      target: '.fui-AvatarGroupPopover__triggerButton',
    },
    {
      rest: 'avatargroup/overflow/icon/32/rest',
      pressed: 'avatargroup/overflow/icon/32/pressed',
      target: '.fui-AvatarGroupPopover__triggerButton',
    },
  ],
  notes: [
    "**The group is a plain row; each item is an avatar of the group's size, laid out by its margin.** Spread puts a gap before every item but the first, stepping with the size: {{avatargroup/spread/16#parts.item2.style.marginLeft}} at 16, {{avatargroup/spread/20#parts.item2.style.marginLeft}} at 20 to 28, {{avatargroup/spread/32#parts.item2.style.marginLeft}} at 32 to 56, {{avatargroup/spread/64#parts.item2.style.marginLeft}} from 64. The overflow button takes the same margin: at 32 it is at x={{avatargroup/spread/32#parts.overflow.box.x}} in a {{avatargroup/spread/32#box.width}}px group.",
    "**Stack overlaps by a negative margin and rings every item in the page's background.** Margin {{avatargroup/stack/16#parts.item2.style.marginLeft}} at 16 and 20, {{avatargroup/stack/32#parts.item2.style.marginLeft}} at 24 to 40, {{avatargroup/stack/48#parts.item2.style.marginLeft}} at 48 to 72, {{avatargroup/stack/96#parts.item2.style.marginLeft}} from 96. The ring is `box-shadow: {{avatargroup/stack/32#parts.item1.style.boxShadow}}` at 32, `{{avatargroup/stack/56#parts.item1.style.boxShadow}}` at 56 and `{{avatargroup/stack/72#parts.item1.style.boxShadow}}` from 72: outside the item, painted over the item before it. In the dark theme it is `{{dark:avatargroup/stack/32#parts.item1.style.boxShadow}}`.",
    "**Items are coloured from their name.** `AvatarGroupItem` passes `color=\"colorful\"`, which picks one of the thirty named colours by a hash of the name (`getHashCode` in react-avatar's `useAvatar.js`), so the same person is the same colour everywhere. At 32 the four discs are `{{avatargroup/spread/32#parts.initials1.style.backgroundColor}}`, `{{avatargroup/spread/32#parts.initials2.style.backgroundColor}}`, `{{avatargroup/spread/32#parts.initials3.style.backgroundColor}}` and `{{avatargroup/spread/32#parts.initials4.style.backgroundColor}}`. With no name the hash is of the empty string, so every such item is the first colour, dark red: the person glyph on `{{avatargroup/content/spread/icon/32#parts.icon1.style.backgroundColor}}`.",
    "**The overflow button is a circle the size of an avatar, with a border that thickens with it.** Border {{avatargroup/overflow/count/32/rest#parts.overflow.style.borderTopWidth}} below 36, {{avatargroup/overflow/count/40/rest#parts.overflow.style.borderTopWidth}} below 56, {{avatargroup/overflow/count/64/rest#parts.overflow.style.borderTopWidth}} below 72, {{avatargroup/overflow/count/96/rest#parts.overflow.style.borderTopWidth}} from 72, `{{avatargroup/overflow/count/32/rest#parts.overflow.style.borderTopColor}}` on `{{avatargroup/overflow/count/32/rest#parts.overflow.style.backgroundColor}}` with `{{avatargroup/overflow/count/32/rest#parts.overflow.style.color}}` text. The count is `+3`, or `99+` above 99, at {{avatargroup/overflow/count/24/rest#parts.overflow.style.fontSize|px}}px to 24, {{avatargroup/overflow/count/28/rest#parts.overflow.style.fontSize|px}}px at 28, {{avatargroup/overflow/count/32/rest#parts.overflow.style.fontSize|px}}px to 40, {{avatargroup/overflow/count/48/rest#parts.overflow.style.fontSize|px}}px to 56, {{avatargroup/overflow/count/64/rest#parts.overflow.style.fontSize|px}}px to 96 and {{avatargroup/overflow/count/120/rest#parts.overflow.style.fontSize|px}}px above, weight {{avatargroup/overflow/count/32/rest#parts.overflow.style.fontWeight}}. The icon is the 20px `MoreHorizontal` drawn at {{avatargroup/overflow/icon/16/rest#parts.overflowIcon.box.width}}px at 16, {{avatargroup/overflow/icon/24/rest#parts.overflowIcon.box.width}} to 24, {{avatargroup/overflow/icon/32/rest#parts.overflowIcon.box.width}} to 40, {{avatargroup/overflow/icon/48/rest#parts.overflowIcon.box.width}} at 48, {{avatargroup/overflow/icon/56/rest#parts.overflowIcon.box.width}} at 56, {{avatargroup/overflow/icon/64/rest#parts.overflowIcon.box.width}} to 72 and {{avatargroup/overflow/icon/96/rest#parts.overflowIcon.box.width}} above. Without an `indicator` the icon is used below 24 (`avatargroup/spread/20` shows it).",
    "**Hover, press and open recolour all three of the button's colours; focus replaces its border.** Hover `{{avatargroup/overflow/count/32/hover#parts.overflow.style.backgroundColor}}` / `{{avatargroup/overflow/count/32/hover#parts.overflow.style.borderTopColor}}`, pressed `{{avatargroup/overflow/count/32/pressed#parts.overflow.style.backgroundColor}}` / `{{avatargroup/overflow/count/32/pressed#parts.overflow.style.borderTopColor}}`, open (selected) `{{avatargroup/overflow/count/32/open#parts.overflow.style.backgroundColor}}` / `{{avatargroup/overflow/count/32/open#parts.overflow.style.borderTopColor}}`. Keyboard focus is a {{avatargroup/overflow/count/32/focus#parts.overflow.style.borderTopWidth}} `{{avatargroup/overflow/count/32/focus#parts.overflow.style.borderTopColor}}` border in place of the button's own, at every size, so at 96 it is thinner ({{avatargroup/overflow/count/96/focus#parts.overflow.style.borderTopWidth}}) than the border it replaces; it is inside the circle.",
    "**The popover is a small surface of fixed width under a list.** Width {{avatargroup/popover/two#style.width}}, min height {{avatargroup/popover/two#style.minHeight}}, max height {{avatargroup/popover/two#style.maxHeight}}, padding {{avatargroup/popover/two#style.paddingTop}}, `box-sizing: {{avatargroup/popover/two#style.boxSizing}}`: the border box is {{avatargroup/popover/two#box.width}}x{{avatargroup/popover/two#box.height}} with two rows and {{avatargroup/popover/scrolling#box.width}}x{{avatargroup/popover/scrolling#box.height}} with seven, whose {{avatargroup/popover/scrolling#parts.content.box.height}}px list scrolls (`overflow-y: {{avatargroup/popover/scrolling#style.overflowY}}`). It opens above the button with no arrow and no gap (the button's box is at y={{avatargroup/popover/two#parts.trigger.box.y}}), centred on it (x={{avatargroup/popover/two#parts.trigger.box.x}}). Each row is {{avatargroup/popover/two#parts.row1.box.height}}px: a {{avatargroup/popover/two#parts.rowAvatar1.box.width}}px avatar {{avatargroup/popover/two#parts.rowAvatar1.box.x}}px in from the surface's edge, then the name in body 1 at x={{avatargroup/popover/two#parts.rowLabel1.box.x}}.",
    "**Pie is a circle clipped out of whole avatars.** The group is `clip-path: circle(50%)` the group's size. With two people each avatar is whole-sized, moved a quarter out (`left` {{avatargroup/pie/2/64#parts.item1.style.left}} and {{avatargroup/pie/2/64#parts.item2.style.left}} at 64) and clipped to its middle half less half a divider; with three the second and third are scaled by 0.5 into the right-hand quarters. The divider between slices is the gap the clips leave, `--fuiAvatarGroupItem__divider--width`: `strokeWidthThick` (2px) below 56, `strokeWidthThicker` (3px) below 72 and `strokeWidthThickest` (4px) from 72 (react-avatar `useAvatarGroupItemStyles.styles.raw.js`; a custom property, so not measured here), and the page shows through it. The boxes of `item1` to `item3` are read before the clip and after the scale. The whole pie is one transparent overflow button over the slices; its focus is the {{avatargroup/pie/focus/32#parts.overflow.style.borderTopWidth}} `{{avatargroup/pie/focus/32#parts.overflow.style.borderTopColor}}` border, and it is never hovered or selected. The popover lists all of the pie's people.",
  ],
  Render,
};
