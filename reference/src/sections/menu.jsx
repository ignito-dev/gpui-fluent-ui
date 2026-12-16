import * as React from 'react';
import {
  Menu, MenuTrigger, MenuPopover, MenuList, MenuItem, MenuItemCheckbox, MenuItemRadio, MenuItemLink,
  MenuItemSwitch, MenuDivider, MenuGroup, MenuGroupHeader, MenuSplitGroup, Button, tokens,
} from '@fluentui/react-components';
import {
  bundleIcon, CutFilled, CutRegular, ClipboardPasteFilled, ClipboardPasteRegular, EditFilled, EditRegular,
} from '@fluentui/react-icons';
import { Group, Stage } from '../shell.jsx';
import { STATES, forceFor } from '../force.js';

/* Menu, captured open. The surface (MenuPopover) is one case; each kind of
 * item inside it is a case of its own, in each state that applies. */

/* Bundled as Fluent's "Menu items with icons" story bundles them: the item
 * shows the filled glyph while it is hovered or its submenu is open. */
const CutIcon = bundleIcon(CutFilled, CutRegular);
const PasteIcon = bundleIcon(ClipboardPasteFilled, ClipboardPasteRegular);
const EditIcon = bundleIcon(EditFilled, EditRegular);

const noop = () => {};

/** An item in a given state. `As` is MenuItem, MenuItemCheckbox, ... */
function item(scenario, element, state, As, props, children) {
  const name = `menu/${scenario}/${element}/${state}`;
  const f = forceFor('self', state, { ringPad: 4 });
  // A menu item takes real focus the moment the pointer enters it (Fluent calls
  // focus() from onMouseEnter), so a hovered or pressed item is also :focus.
  // No ring: that needs keyboard mode. Verified against a real pointer.
  if (state === 'hover') f.root = { 'data-force-pseudo': 'hover focus focus-visible' };
  if (state === 'pressed') f.root = { 'data-force-pseudo': 'hover active focus focus-visible' };
  return (
    <As key={name} data-case={name} disabled={state === 'disabled'} {...f.root} {...props}>
      {children}
    </As>
  );
}

function OpenMenu({ scenario, stage, menuProps, children }) {
  const name = `menu/${scenario}/surface/open`;
  return (
    <Stage name={name} width={stage[0]} height={stage[1]}>
      <Menu open {...menuProps}>
        <MenuTrigger disableButtonEnhancement>
          <Button data-part-of={name} data-part="trigger">Menu</Button>
        </MenuTrigger>
        <MenuPopover data-case={name} data-case-pad="24">
          <MenuList data-part="list">{children}</MenuList>
        </MenuPopover>
      </Menu>
    </Stage>
  );
}

/* The box Fluent's MenuList stories put a list in: MenuList draws no surface
 * of its own, so the stories give it a background, a shadow and 4px above
 * and below, and nothing at the sides. */
const LIST_BOX = {
  backgroundColor: tokens.colorNeutralBackground1,
  minWidth: '128px',
  minHeight: '48px',
  maxWidth: '300px',
  width: 'max-content',
  boxShadow: tokens.shadow16,
  paddingTop: '4px',
  paddingBottom: '4px',
};

/** A MenuList drawn in place, in the stories' box. `name` makes the box a
 * case, with the list as its part `list`. */
function ListBox({ name, stage, listProps, boxProps, children }) {
  return (
    <Stage name={name ?? 'menu/list (states)'} width={stage[0]} height={stage[1]} padding={24}>
      <div style={LIST_BOX} {...(name ? { 'data-case': name, 'data-case-pad': '24' } : {})} {...boxProps}>
        <MenuList data-part="list" {...listProps}>{children}</MenuList>
      </div>
    </Stage>
  );
}

function Render() {
  return (
    <>
      <Group title="Menu · basic: text items, a shortcut, a divider">
        <OpenMenu scenario="basic" stage={[300, 400]}>
          {STATES.map((state) => item('basic', 'item', state, MenuItem, {}, 'Menu item'))}
          <MenuDivider data-case="menu/basic/divider/rest" />
          {['rest', 'hover', 'disabled'].map((state) => item('basic', 'item-shortcut', state, MenuItem, { secondaryContent: 'Ctrl+X' }, 'Cut'))}
          {item('basic', 'item-subtext', 'rest', MenuItem, { subText: 'Sub text' }, 'Menu item')}
        </OpenMenu>
      </Group>
      <Group title="Menu · hasIcons: icons, a missing icon, a submenu indicator, a link, a split item">
        <OpenMenu scenario="icons" stage={[320, 580]} menuProps={{ hasIcons: true }}>
          {STATES.map((state) => item('icons', 'item-icon', state, MenuItem, { icon: <CutIcon /> }, 'Cut'))}
          {item('icons', 'item-no-icon', 'rest', MenuItem, {}, 'No icon')}
          {['rest', 'hover', 'disabled'].map((state) => item('icons', 'item-icon-shortcut', state, MenuItem, { icon: <PasteIcon />, secondaryContent: 'Ctrl+V' }, 'Paste'))}
          {['rest', 'hover', 'disabled'].map((state) => (
            // A nested, closed Menu: this is what puts the chevron on the item.
            <Menu key={state}>
              <MenuTrigger disableButtonEnhancement>
                {item('icons', 'item-submenu', state, MenuItem, { icon: <EditIcon /> }, 'More')}
              </MenuTrigger>
              <MenuPopover>
                <MenuList><MenuItem>Nested</MenuItem></MenuList>
              </MenuPopover>
            </Menu>
          ))}
          {['rest', 'hover'].map((state) => item('icons', 'item-link', state, MenuItemLink, { href: '#reference', icon: <EditIcon /> }, 'Link item'))}
          <Menu>
            <MenuSplitGroup data-case="menu/icons/split-group/rest">
              <MenuItem data-part="splitMain" icon={<EditIcon />}>Split</MenuItem>
              <MenuTrigger disableButtonEnhancement>
                <MenuItem data-part="splitTrigger" aria-label="More" />
              </MenuTrigger>
            </MenuSplitGroup>
            <MenuPopover>
              <MenuList><MenuItem>Nested</MenuItem></MenuList>
            </MenuPopover>
          </Menu>
        </OpenMenu>
      </Group>
      <Group title="Menu · hasCheckmarks: checkbox, radio and switch items, a group header">
        <OpenMenu
          scenario="checkmarks"
          stage={[320, 740]}
          menuProps={{ hasCheckmarks: true, checkedValues: { check: ['on'], radio: ['a'], sw: ['on'] }, onCheckedValueChange: noop }}
        >
          <MenuGroup>
            <MenuGroupHeader data-case="menu/checkmarks/group-header/rest">Group header</MenuGroupHeader>
            {STATES.map((state) => item('checkmarks', 'checkbox-checked', state, MenuItemCheckbox, { name: 'check', value: 'on' }, 'Checked'))}
            {['rest', 'hover', 'disabled'].map((state) => item('checkmarks', 'checkbox-unchecked', state, MenuItemCheckbox, { name: 'check', value: `off-${state}` }, 'Unchecked'))}
          </MenuGroup>
          <MenuDivider data-case="menu/checkmarks/divider/rest" />
          {['rest', 'hover', 'disabled'].map((state) => item('checkmarks', 'radio-checked', state, MenuItemRadio, { name: 'radio', value: 'a' }, 'Radio on'))}
          {['rest', 'hover'].map((state) => item('checkmarks', 'radio-unchecked', state, MenuItemRadio, { name: 'radio', value: `b-${state}` }, 'Radio off'))}
          {['rest', 'hover', 'disabled'].map((state) => item('checkmarks', 'switch-checked', state, MenuItemSwitch, { name: 'sw', value: 'on' }, 'Switch on'))}
          {['rest', 'hover'].map((state) => item('checkmarks', 'switch-unchecked', state, MenuItemSwitch, { name: 'sw', value: `off-${state}` }, 'Switch off'))}
          {item('checkmarks', 'item-plain', 'rest', MenuItem, {}, 'Plain item')}
        </OpenMenu>
      </Group>
      <Group title="Menu · a submenu, open">
        <Stage name="menu/submenu/surface/open" width={520} height={240}>
          <Menu open>
            <MenuTrigger disableButtonEnhancement>
              <Button>Menu</Button>
            </MenuTrigger>
            <MenuPopover data-part-of="menu/submenu/surface/open" data-part="parentSurface">
              <MenuList>
                <MenuItem>First</MenuItem>
                <Menu open>
                  <MenuTrigger disableButtonEnhancement>
                    <MenuItem data-case="menu/submenu/parent-item/open" data-part-of="menu/submenu/surface/open" data-part="trigger">More</MenuItem>
                  </MenuTrigger>
                  <MenuPopover data-case="menu/submenu/surface/open" data-case-pad="24">
                    <MenuList data-part="list">
                      <MenuItem>Nested one</MenuItem>
                      <MenuItem>Nested two</MenuItem>
                    </MenuList>
                  </MenuPopover>
                </Menu>
                <MenuItem>Third</MenuItem>
              </MenuList>
            </MenuPopover>
          </Menu>
        </Stage>
      </Group>
      <Group title="MenuList · drawn in place, in the stories' box">
        <ListBox name="menu/list/box/rest" stage={[176, 156]}>
          <MenuItem>Cut</MenuItem>
          <MenuItem>Paste</MenuItem>
          <MenuItem>Edit</MenuItem>
        </ListBox>
        <ListBox stage={[176, 224]}>
          {STATES.map((state) => item('list', 'item', state, MenuItem, {}, 'Menu item'))}
        </ListBox>
      </Group>
      <Group title="MenuList · checkbox and radio items, controlled">
        <ListBox
          name="menu/list-checkbox/box/rest"
          stage={[176, 156]}
          listProps={{ checkedValues: { edit: ['cut', 'paste'] }, onCheckedValueChange: noop }}
        >
          <MenuItemCheckbox data-case="menu/list-checkbox/item-checked/rest" icon={<CutIcon />} name="edit" value="cut">Cut</MenuItemCheckbox>
          <MenuItemCheckbox icon={<PasteIcon />} name="edit" value="paste">Paste</MenuItemCheckbox>
          <MenuItemCheckbox data-case="menu/list-checkbox/item-unchecked/rest" icon={<EditIcon />} name="edit" value="edit">Edit</MenuItemCheckbox>
        </ListBox>
        <ListBox
          name="menu/list-radio/box/rest"
          stage={[176, 156]}
          listProps={{ checkedValues: { font: ['calibri'] }, onCheckedValueChange: noop }}
        >
          <MenuItemRadio data-case="menu/list-radio/item-unchecked/rest" icon={<CutIcon />} name="font" value="segoe">Segoe</MenuItemRadio>
          <MenuItemRadio data-case="menu/list-radio/item-checked/rest" icon={<PasteIcon />} name="font" value="calibri">Calibri</MenuItemRadio>
          <MenuItemRadio icon={<EditIcon />} name="font" value="arial">Arial</MenuItemRadio>
        </ListBox>
      </Group>
      <Group title="MenuList · a nested menu, closed and open">
        <ListBox name="menu/list-submenu/box/rest" stage={[176, 190]}>
          <MenuItem>Cut</MenuItem>
          <MenuItem>Paste</MenuItem>
          <MenuItem>Edit</MenuItem>
          <Menu>
            <MenuTrigger disableButtonEnhancement>
              <MenuItem data-case="menu/list-submenu/item-submenu/rest">Preferences</MenuItem>
            </MenuTrigger>
            <MenuPopover>
              <MenuList><MenuItem>Nested</MenuItem></MenuList>
            </MenuPopover>
          </Menu>
        </ListBox>
        <ListBox stage={[360, 300]} boxProps={{ 'data-part-of': 'menu/list-submenu/surface/open', 'data-part': 'parentBox' }}>
          <MenuItem>Cut</MenuItem>
          <MenuItem>Paste</MenuItem>
          <MenuItem>Edit</MenuItem>
          <Menu open>
            <MenuTrigger disableButtonEnhancement>
              <MenuItem data-part-of="menu/list-submenu/surface/open" data-part="trigger">Preferences</MenuItem>
            </MenuTrigger>
            <MenuPopover data-case="menu/list-submenu/surface/open" data-case-pad="24">
              <MenuList data-part="list">
                <MenuItem>Cut</MenuItem>
                <MenuItem>Paste</MenuItem>
                <MenuItem>Edit</MenuItem>
              </MenuList>
            </MenuPopover>
          </Menu>
        </ListBox>
      </Group>
    </>
  );
}

export default {
  id: 'menu',
  component: 'Menu',
  fitViewport: true,
  summary: 'Four open menus, then MenuLists drawn in place. Each `…/surface/open` case is a `MenuPopover`, with its trigger as part `trigger` and its `MenuList` as part `list`; its PNG is the union of the surface and the trigger, padded by 24px for the shadow. Every other case is one item inside one of those menus. The `menu/list…` cases are a `MenuList` with no `Menu` around it, in the box Fluent\'s MenuList stories give it.',
  parts: {
    icon: '[class*="__icon"]',
    checkmark: '[class*="__checkmark"]',
    content: '[class*="__content"]',
    subText: '[class*="__subText"]',
    secondaryContent: '[class*="__secondaryContent"]',
    submenuIndicator: '.fui-MenuItem__submenuIndicator',
    switchIndicator: '.fui-MenuItemSwitch__switchIndicator',
  },
  grammar: [
    ['menu/<scenario>/surface/open', 'The open `MenuPopover`. scenario ∈ `basic`, `icons` (`hasIcons`), `checkmarks` (`hasCheckmarks`), `submenu` (a nested menu, open; its `trigger` part is the parent item and `parentSurface` the parent menu)'],
    ['menu/<scenario>/<element>/<state>', 'One item in that menu. state ∈ `rest`, `hover`, `pressed`, `focus`, `disabled`, as far as listed below'],
    ['menu/basic/…', '`item` (all five states), `item-shortcut` (`secondaryContent`; rest, hover, disabled), `item-subtext` (rest), `divider` (rest)'],
    ['menu/icons/…', '`item-icon` (all five), `item-no-icon` (rest: shows the reserved icon column), `item-icon-shortcut` (rest, hover, disabled), `item-submenu` (a submenu trigger, closed: rest, hover, disabled), `item-link` (`MenuItemLink`: rest, hover), `split-group` (`MenuSplitGroup`: rest; parts `splitMain`, `splitTrigger`)'],
    ['menu/checkmarks/…', '`group-header` (rest), `checkbox-checked` (all five), `checkbox-unchecked` (rest, hover, disabled), `radio-checked` (rest, hover, disabled), `radio-unchecked` (rest, hover), `switch-checked` (rest, hover, disabled), `switch-unchecked` (rest, hover), `item-plain` (rest: shows the reserved checkmark column), `divider` (rest)'],
    ['menu/submenu/parent-item/open', 'The item whose submenu is open'],
    ['menu/list/box/rest', 'A `MenuList` drawn in place, with no `Menu` and no popover, in the box Fluent\'s MenuList stories give it (background, `shadow16`, 128px to 300px wide, 4px above and below): the case is that box, padded by 24px for the shadow, with the list as part `list`. The same for `menu/list-checkbox/box/rest`, `menu/list-radio/box/rest` and `menu/list-submenu/box/rest`'],
    ['menu/list/item/<state>', 'An item of an in-place list: all five states'],
    ['menu/list-checkbox/…', 'The ControlledCheckboxItems story: `item-checked` and `item-unchecked` (rest), with icons'],
    ['menu/list-radio/…', 'The ControlledRadioItems story: `item-checked` and `item-unchecked` (rest), with icons'],
    ['menu/list-submenu/…', 'The MenuListWithNestedSubmenus story: `item-submenu` (rest, its menu closed), and `surface/open`, the nested menu open from it, with the item as part `trigger` and the stories\' box as part `parentBox`'],
  ],
  states: '`hover` forces `:hover:focus` on the item and `pressed` forces `:hover:active:focus`, because Fluent moves real focus to a menu item as soon as the pointer enters it; `focus` sets `data-fui-focus-visible` (and forces `:focus`), `disabled` is the real prop. The menus are open through the real `open` prop.',
  fidelity: [
    { rest: 'menu/basic/item/rest', hover: 'menu/basic/item/hover', pressed: 'menu/basic/item/pressed', focus: 'menu/basic/item/focus' },
    { rest: 'menu/icons/item-icon/rest', hover: 'menu/icons/item-icon/hover', pressed: 'menu/icons/item-icon/pressed', focus: 'menu/icons/item-icon/focus' },
    { rest: 'menu/checkmarks/checkbox-checked/rest', hover: 'menu/checkmarks/checkbox-checked/hover', pressed: 'menu/checkmarks/checkbox-checked/pressed', focus: 'menu/checkmarks/checkbox-checked/focus' },
  ],
  notes: [
    "**The surface touches its trigger: there is no gap.** The surface is {{menu/basic/surface/open#box.width}}x{{menu/basic/surface/open#box.height}} and its trigger ({{menu/basic/surface/open#parts.trigger.box.width}}x{{menu/basic/surface/open#parts.trigger.box.height}}) is at y={{menu/basic/surface/open#parts.trigger.box.y}} relative to it, left edges aligned (x={{menu/basic/surface/open#parts.trigger.box.x}}).",
    "**Surface.** Padding {{menu/basic/surface/open#style.paddingTop|px}}/{{menu/basic/surface/open#style.paddingRight|px}}/{{menu/basic/surface/open#style.paddingBottom|px}}/{{menu/basic/surface/open#style.paddingLeft|px}} inside a {{menu/basic/surface/open#style.borderTopWidth}} border that is `{{menu/basic/surface/open#style.borderTopColor}}` here and `{{high-contrast:menu/basic/surface/open#style.borderTopColor}}` in high contrast; radius {{menu/basic/surface/open#style.borderTopLeftRadius}}; minimum width {{menu/basic/surface/open#style.minWidth}}, maximum {{menu/basic/surface/open#style.maxWidth}}; a real `box-shadow: {{menu/basic/surface/open#style.boxShadow}}` (Popover and Tooltip use `filter: drop-shadow` instead). The list inside is a column with a {{menu/basic/surface/open#parts.list.style.rowGap}} gap between items.",
    "**Items.** {{menu/basic/item/rest#box.width}}x{{menu/basic/item/rest#box.height}}, minimum height {{menu/basic/item/rest#style.minHeight}}, padding {{menu/basic/item/rest#style.paddingTop|px}}/{{menu/basic/item/rest#style.paddingRight|px}}/{{menu/basic/item/rest#style.paddingBottom|px}}/{{menu/basic/item/rest#style.paddingLeft|px}}, gap {{menu/basic/item/rest#style.columnGap}}, radius {{menu/basic/item/rest#style.borderTopLeftRadius}}; the text has another {{menu/basic/item/rest#parts.content.style.paddingLeft}} of padding each side. An item has its own opaque background, `{{menu/basic/item/rest#style.backgroundColor}}`, and its text is `{{menu/basic/item/rest#style.color}}`, lighter than body text.",
    "**Hover moves focus.** Fluent focuses a menu item when the pointer enters it, so hover and keyboard position are the same thing. Hover: background `{{menu/basic/item/hover#style.backgroundColor}}`, text `{{menu/basic/item/hover#style.color}}`; pressed `{{menu/basic/item/pressed#style.backgroundColor}}`. Keyboard focus draws a ring with the item's `::after`: {{menu/basic/item/focus#after.borderTopWidth}} `{{menu/basic/item/focus#after.borderTopColor}}`, radius {{menu/basic/item/focus#after.borderTopLeftRadius}}, offset {{menu/basic/item/focus#after.top}}, so it lies just outside the item and inside the surface's padding. A disabled item is `{{menu/basic/item/disabled#style.color}}` and keeps cursor `{{menu/basic/item/disabled#style.cursor}}`.",
    "**The divider spans the whole surface, through its padding.** {{menu/basic/divider/rest#box.width}}x{{menu/basic/divider/rest#box.height}} in a {{menu/basic/surface/open#box.width}}px surface: margin {{menu/basic/divider/rest#style.marginTop}} top and bottom and {{menu/basic/divider/rest#style.marginLeft}} left and right, drawn as a {{menu/basic/divider/rest#style.borderBottomWidth}} bottom border `{{menu/basic/divider/rest#style.borderBottomColor}}`.",
    "**Icons, check marks and secondary text.** An icon is {{menu/icons/item-icon/rest#parts.icon.box.width}}x{{menu/icons/item-icon/rest#parts.icon.box.height}} (font-size {{menu/icons/item-icon/rest#parts.icon.style.fontSize}}); in a menu with `hasIcons` an item without one still reserves the column (its text starts at x={{menu/icons/item-no-icon/rest#parts.content.box.x}}, the same as an item with an icon, x={{menu/icons/item-icon/rest#parts.content.box.x}}; in the plain menu text starts at x={{menu/basic/item/rest#parts.content.box.x}}). `hasCheckmarks` reserves a column the same way: the check column is {{menu/checkmarks/checkbox-unchecked/rest#parts.checkmark.box.width}}x{{menu/checkmarks/checkbox-unchecked/rest#parts.checkmark.box.height}} with margin-top {{menu/checkmarks/checkbox-unchecked/rest#parts.checkmark.style.marginTop}} whether or not the item is checked. The shortcut text is {{menu/basic/item-shortcut/rest#parts.secondaryContent.style.fontSize|px}}/{{menu/basic/item-shortcut/rest#parts.secondaryContent.style.lineHeight|px}} in `{{menu/basic/item-shortcut/rest#parts.secondaryContent.style.color}}`; sub-text is {{menu/basic/item-subtext/rest#parts.subText.style.fontSize|px}}/{{menu/basic/item-subtext/rest#parts.subText.style.lineHeight|px}}.",
    "**A group header is not an item**: {{menu/checkmarks/group-header/rest#box.width}}x{{menu/checkmarks/group-header/rest#box.height}}, {{menu/checkmarks/group-header/rest#style.fontSize|px}}/{{menu/checkmarks/group-header/rest#style.lineHeight|px}} weight {{menu/checkmarks/group-header/rest#style.fontWeight}} in `{{menu/checkmarks/group-header/rest#style.color}}`, padding {{menu/checkmarks/group-header/rest#style.paddingTop|px}}/{{menu/checkmarks/group-header/rest#style.paddingRight|px}}/{{menu/checkmarks/group-header/rest#style.paddingBottom|px}}/{{menu/checkmarks/group-header/rest#style.paddingLeft|px}}.",
    "**A MenuItemSwitch puts a full-size switch track at the trailing edge**: {{menu/checkmarks/switch-checked/rest#parts.switchIndicator.box.width}}x{{menu/checkmarks/switch-checked/rest#parts.switchIndicator.box.height}} at x={{menu/checkmarks/switch-checked/rest#parts.switchIndicator.box.x}}, filled `{{menu/checkmarks/switch-checked/rest#parts.switchIndicator.style.backgroundColor}}` when on.",
    "**A submenu overlaps its parent.** The submenu surface starts at the parent item's right edge, not the parent surface's: the parent item (part `trigger`, {{menu/submenu/surface/open#parts.trigger.box.width}}x{{menu/submenu/surface/open#parts.trigger.box.height}}) ends at x=0 of the submenu and the parent surface (part `parentSurface`) runs from x={{menu/submenu/surface/open#parts.parentSurface.box.x}} for {{menu/submenu/surface/open#parts.parentSurface.box.width}}px, so the two surfaces overlap by 5px. The submenu's top is level with the parent item's top (y={{menu/submenu/surface/open#parts.trigger.box.y}}), which puts its first item 5px lower than the parent item. The open parent item keeps its hover colour, `{{menu/submenu/surface/open#parts.trigger.style.backgroundColor}}`.",
    "**A list drawn in place has no surface and no side padding.** In the stories' box an item is {{menu/list/item/rest#box.width}}x{{menu/list/item/rest#box.height}}, the box's whole width (the box is {{menu/list/box/rest#box.width}}x{{menu/list/box/rest#box.height}}, its least width), and the list is at x={{menu/list/box/rest#parts.list.box.x}}, y={{menu/list/box/rest#parts.list.box.y}} with a {{menu/list/box/rest#parts.list.style.rowGap}} gap. A focused item's ring lies outside it, so it reaches past the box's sides. A checkbox or radio item keeps its check mark column without `hasCheckmarks` (text at x={{menu/list-checkbox/item-unchecked/rest#parts.content.box.x}}).",
    "**A nested menu opens from the in-place list's item** as it does from a menu's: the submenu begins at the item's trailing edge, which is the box's, with its top level with the item's (y={{menu/list-submenu/surface/open#parts.trigger.box.y}}), and the open item keeps its hover colour, `{{menu/list-submenu/surface/open#parts.trigger.style.backgroundColor}}`.",
    "**High contrast.** The hovered item is `{{high-contrast:menu/basic/item/hover#style.backgroundColor}}` with `{{high-contrast:menu/basic/item/hover#style.color}}` text; the surface is `{{high-contrast:menu/basic/surface/open#style.backgroundColor}}` and its shadow doubles in strength: `{{high-contrast:menu/basic/surface/open#style.boxShadow}}`.",
  ],
  Render,
};
