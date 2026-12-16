import * as React from 'react';
import {
  NavDrawer, NavDrawerBody, NavItem, NavCategory, NavCategoryItem, NavSubItem, NavSubItemGroup, NavSectionHeader, NavDivider,
  NavDrawerHeader, NavDrawerFooter, Hamburger, AppItem, AppItemStatic, SplitNavItem,
  Menu, MenuTrigger, MenuPopover, MenuList, MenuItem,
} from '@fluentui/react-components';
import {
  Folder20Filled, Folder20Regular, Home20Filled, Home20Regular, Settings20Filled, Settings20Regular,
  PersonCircle24Regular, PersonCircle32Regular, Pin20Filled, Pin20Regular, bundleIcon,
} from '@fluentui/react-icons';
import { CoreCase as Case, Group } from '../shell.jsx';
import { STATES, forceFor } from '../force.js';

/* Nav, composed the way Fluent's own stories compose it (`Nav/Basic`): the
 * rows are inside a `NavDrawerBody` in an inline `NavDrawer`, which is what
 * gives a nav its surface, its padding and the gap between its rows, and each
 * icon is a 20px `bundleIcon(Filled, Regular)`, whose filled half a selected
 * row shows in the brand colour.
 *
 * A bare `<Nav>` with unsized, unbundled icons, which this section had
 * before, has none of that: no surface, rows touching each other, 14px
 * glyphs that never change, and the selection marker outside the nav's own
 * box. */

const Home = bundleIcon(Home20Filled, Home20Regular);
const Folder = bundleIcon(Folder20Filled, Folder20Regular);
const Settings = bundleIcon(Settings20Filled, Settings20Regular);
const Pin = bundleIcon(Pin20Filled, Pin20Regular);

const SCENARIOS = ['item', 'item-selected', 'category-collapsed', 'category-selected-child',
  'category-expanded', 'subitem', 'subitem-selected'];

function Render() {
  return [...rows(), ...drawers()];
}

function rows() {
  return ['small', 'medium'].map((density) => (
    <Group key={density} title={`Nav · ${density}`}>
      {SCENARIOS.flatMap((scenario) => STATES.map((state) => {
        const name = `nav/${density}/${scenario}/${state}`;
        const expanded = scenario === 'category-expanded' || scenario.startsWith('subitem');
        const selectedSubitem = scenario === 'subitem-selected' || scenario === 'category-selected-child';
        const selectedValue = selectedSubitem ? 'reports' : scenario === 'item-selected' ? 'home' : '';
        const props = { disabled: state === 'disabled', ...forceFor('self', state).root };
        return (
          <Case key={name} name={name} bodyStyle={{ paddingBlock: 4 }}>
            <NavDrawer data-case={name} data-case-pad="8" open type="inline" density={density} aria-label="Workspace"
              openCategories={expanded ? ['files'] : []} selectedValue={selectedValue}
              selectedCategoryValue={selectedSubitem ? 'files' : ''}>
              <NavDrawerBody data-part="body">
                <NavSectionHeader data-part="section">Workspace</NavSectionHeader>
                <NavItem data-part="item" value="home" icon={<Home />} {...(scenario.startsWith('item') ? props : {})}>Home</NavItem>
                <NavDivider data-part="divider" />
                <NavCategory value="files">
                  <NavCategoryItem data-part="category" icon={<Folder />}
                    {...(scenario.startsWith('category') ? props : {})}>Files</NavCategoryItem>
                  <NavSubItemGroup data-part="subitems">
                    <NavSubItem data-part="subitem" value="reports" {...(scenario.startsWith('subitem') ? props : {})}>Reports</NavSubItem>
                    <NavSubItem value="archive">Archive</NavSubItem>
                  </NavSubItemGroup>
                </NavCategory>
              </NavDrawerBody>
            </NavDrawer>
          </Case>
        );
      }))}
    </Group>
  ));
}

/* The drawer's own parts, composed as Fluent's Basic, VariableDensityItems
 * and SplitNavItems stories compose them: a NavDrawerHeader holding the
 * Hamburger, an AppItem (or an AppItemStatic) first in the body, a
 * NavDrawerFooter, and SplitNavItems, whose buttons show while the row is
 * under the pointer or holds the focus. The stories give the hamburger and
 * each button a tooltip whose relationship is `label`; here each is named
 * with `aria-label` instead, which is the same name and keeps a forced hover
 * from opening a tooltip. */

const FRAME = [
  ['drawer', ['rest']],
  ['hamburger', ['hover', 'pressed', 'focus']],
  ['app-item', ['hover', 'pressed', 'focus']],
  ['app-item-static', ['rest', 'hover']],
  ['app-item-no-icon', ['rest']],
  ['footer-item-selected', ['rest']],
];

const SPLIT = [
  ['split-item', ['rest', 'hover', 'focus']],
  ['split-item-selected', ['rest', 'hover']],
  ['split-item-pinned', ['rest']],
  ['split-toggle', ['hover', 'pressed', 'focus']],
  ['split-menu', ['hover']],
  ['split-subitem', ['hover']],
  ['split-subitem-actions', ['hover']],
];

/** The forced state of the element that is the case's target. */
function own(state) {
  const { 'data-case-pad': _, ...bag } = forceFor('self', state).root;
  return bag;
}

/** What a split row's root matches while its target is in `state`: the
 * pointer is over it, a press is inside it, or the focus is in it. */
function within(state) {
  if (state === 'hover') return { 'data-force-pseudo': 'hover' };
  if (state === 'pressed') return { 'data-force-pseudo': 'hover active' };
  if (state === 'focus') return { 'data-force-pseudo': 'focus-within' };
  return {};
}

function Header({ forced = {} }) {
  return (
    <NavDrawerHeader data-part="header">
      <Hamburger data-part="hamburger" aria-label="Navigation" {...forced} />
    </NavDrawerHeader>
  );
}

function FrameDrawer({ name, density, scenario, state }) {
  const on = (target) => (scenario === target ? own(state) : {});
  const appIcon = scenario === 'app-item-no-icon'
    ? undefined
    : density === 'small' ? <PersonCircle24Regular /> : <PersonCircle32Regular />;
  const App = scenario === 'app-item-static' ? AppItemStatic : AppItem;
  return (
    <NavDrawer data-case={name} data-case-pad="8" open type="inline" density={density} aria-label="Workspace"
      selectedValue={scenario === 'footer-item-selected' ? 'settings' : ''}>
      <Header forced={on('hamburger')} />
      <NavDrawerBody data-part="body">
        <App data-part="appItem" icon={appIcon} {...(scenario.startsWith('app-item') ? own(state) : {})}>Larkspur</App>
        <NavItem data-part="item" value="home" icon={<Home />}>Home</NavItem>
      </NavDrawerBody>
      <NavDrawerFooter data-part="footer">
        <NavItem data-part="footerItem" value="settings" icon={<Settings />}>Settings</NavItem>
      </NavDrawerFooter>
    </NavDrawer>
  );
}

/** The story's toggle: a pin, filled and always shown while it is checked. */
function toggle(pinned, extra = {}) {
  return {
    checked: pinned,
    icon: pinned ? <Pin /> : <Pin20Regular />,
    'aria-label': pinned ? 'Unpin' : 'Pin',
    ...(pinned ? { style: { opacity: 1, transform: 'translate3D(0, 0, 0)' } } : {}),
    ...extra,
  };
}

function SplitDrawer({ name, density, scenario, state }) {
  const home = scenario === 'split-item' || scenario === 'split-item-selected';
  const homeRoot = home || scenario === 'split-toggle' ? within(state) : {};
  const homeItem = home ? (state === 'focus' ? own(state) : within(state)) : {};
  const hovered = (target) => (scenario === target ? within(state) : {});
  return (
    <NavDrawer data-case={name} data-case-pad="8" open type="inline" density={density} aria-label="Workspace"
      openCategories={['files']} selectedValue={scenario === 'split-item-selected' ? 'home' : ''}>
      <Header />
      <NavDrawerBody data-part="body">
        <SplitNavItem data-part="split" {...homeRoot}
          navItem={{ value: 'home', icon: <Home />, children: 'Home', 'data-part': 'item', ...homeItem }}
          toggleButton={toggle(scenario === 'split-item-pinned',
            { 'data-part': 'toggle', ...(scenario === 'split-toggle' ? own(state) : {}) })} />
        <NavCategory value="files">
          <NavCategoryItem data-part="category" icon={<Folder />}>Files</NavCategoryItem>
          <NavSubItemGroup data-part="subitems">
            <Menu>
              <MenuTrigger>
                {(triggerProps) => (
                  <SplitNavItem data-part="subSplit" {...(scenario === 'split-menu' ? within(state) : hovered('split-subitem'))}
                    navItem={{ value: 'reports', children: 'Reports', 'data-part': 'subitem' }}
                    menuButton={{ ...triggerProps, 'aria-label': 'More options', 'data-part': 'menu',
                      ...(scenario === 'split-menu' ? own(state) : {}) }}
                    toggleButton={toggle(false, { 'data-part': 'subToggle' })} />
                )}
              </MenuTrigger>
              <MenuPopover><MenuList><MenuItem>Rename</MenuItem></MenuList></MenuPopover>
            </Menu>
            <Menu>
              <MenuTrigger>
                {(triggerProps) => (
                  <SplitNavItem data-part="actionsSplit" {...hovered('split-subitem-actions')}
                    navItem={{ value: 'archive', children: 'Archive', 'data-part': 'actionsSubitem' }}
                    actionButton={{ 'aria-label': 'Open in a new window', 'data-part': 'action' }}
                    menuButton={{ ...triggerProps, 'aria-label': 'More options', 'data-part': 'actionsMenu' }}
                    toggleButton={toggle(false, { 'data-part': 'actionsToggle' })} />
                )}
              </MenuTrigger>
              <MenuPopover><MenuList><MenuItem>Rename</MenuItem></MenuList></MenuPopover>
            </Menu>
          </NavSubItemGroup>
        </NavCategory>
      </NavDrawerBody>
    </NavDrawer>
  );
}

function drawers() {
  return ['small', 'medium'].map((density) => (
    <Group key={`drawer-${density}`} title={`NavDrawer · ${density}`}>
      {[[FRAME, FrameDrawer], [SPLIT, SplitDrawer]].flatMap(([scenarios, Drawer]) =>
        scenarios.flatMap(([scenario, states]) => states.map((state) => {
          const name = `nav/${density}/${scenario}/${state}`;
          return (
            <Case key={name} name={name} bodyStyle={{ paddingBlock: 4 }}>
              <Drawer name={name} density={density} scenario={scenario} state={state} />
            </Case>
          );
        })))}
    </Group>
  ));
}

const sample = 'nav/medium/item';
export default {
  id: 'nav',
  component: 'NavDrawer',
  parts: {
    itemIcon: '.fui-NavItem__icon', categoryIcon: '.fui-NavCategoryItem__icon',
    expandIcon: '.fui-NavCategoryItem__expandIcon', itemIndicator: '.fui-NavItem::after',
    categoryIndicator: '.fui-NavCategoryItem::after', subitemIndicator: '.fui-NavSubItem::after',
    hamburgerIcon: '.fui-Hamburger__icon', appItemIcon: '.fui-AppItem__icon, .fui-AppItemStatic__icon',
    footerItemIcon: '[data-part=footerItem] .fui-NavItem__icon', footerIndicator: '[data-part=footerItem]::after',
    toggleIcon: '[data-part=toggle] .fui-ToggleButton__icon', menuIcon: '[data-part=menu] .fui-MenuButton__icon',
    menuChevron: '[data-part=menu] .fui-MenuButton__menuIcon', actionIcon: '[data-part=action] .fui-Button__icon',
  },
  grammar: [['nav/<density>/<target-and-selection>/<state>',
    'An inline NavDrawer holding the rows in a NavDrawerBody, with 20px bundled icons. Small or medium density. Exercise the main item, a collapsed or expanded category, or a sub-item. Selected cases include both a selected root item and a selected child with its category open or closed.'],
    ['nav/<density>/<drawer-part>/<state>',
      'An inline NavDrawer with a NavDrawerHeader holding the Hamburger. `drawer`, `hamburger`, `app-item…` and `footer-item-selected` have an AppItem (24px icon in small, 32px in medium; static or without an icon where named), a NavItem and a NavDrawerFooter holding a NavItem. `split-…` has a SplitNavItem with a pin toggle (checked and always shown in `split-item-pinned`), and an open category of two split sub-items: one with a menu button and a toggle, one with an action, a menu button and a toggle. The state is on the part the name gives; a split row is hovered, pressed or holds the focus with it.']],
  states: 'Nav controls selection and expanded categories. Forced pseudo-classes and focus attributes are on the item named in the case. Disabled uses the nav item’s button prop.',
  fidelity: [
    { rest: sample + '/rest', hover: sample + '/hover', pressed: sample + '/pressed', focus: sample + '/focus', target: '[data-part=item]' },
    { rest: 'nav/medium/drawer/rest', hover: 'nav/medium/hamburger/hover', pressed: 'nav/medium/hamburger/pressed', focus: 'nav/medium/hamburger/focus', target: '[data-part=hamburger]' },
    { rest: 'nav/medium/split-item/rest', hover: 'nav/medium/split-item/hover', target: '[data-part=item]' },
  ],
  notes: [
    "**The surface, the padding and the gap between rows are the drawer's.** The NavDrawer is {{nav/medium/item/rest#box.width}}px wide on `{{nav/medium/item/rest#style.backgroundColor}}`. Its body pads the rows by {{nav/medium/item/rest#parts.body.style.paddingLeft}} at the start and {{nav/medium/item/rest#parts.body.style.paddingRight}} at the end and sets them {{nav/medium/item/rest#parts.body.style.rowGap}} apart. A bare `<Nav>` has none of the three.",
    "**A selected row shows the filled half of its icon in the brand colour.** The icon box is {{nav/medium/item-selected/rest#parts.itemIcon.box.width}} × {{nav/medium/item-selected/rest#parts.itemIcon.box.height}}px, and its colour goes from `{{nav/medium/item/rest#parts.itemIcon.style.color}}` to `{{nav/medium/item-selected/rest#parts.itemIcon.style.color}}`; in high contrast it is `{{high-contrast:nav/medium/item-selected/rest#parts.itemIcon.style.color}}` on `{{high-contrast:nav/medium/item-selected/rest#parts.item.style.backgroundColor}}`.",
    "**The selection marker sits outside the item.** The selected medium item draws its ::after at x={{nav/medium/item-selected/rest#parts.itemIndicator.box.x}} relative to the drawer, with a {{nav/medium/item-selected/rest#parts.itemIndicator.box.width}} × {{nav/medium/item-selected/rest#parts.itemIndicator.box.height}} box and {{nav/medium/item-selected/rest#parts.itemIndicator.style.borderTopLeftRadius}} radius. The selected label switches to weight {{nav/medium/item-selected/rest#parts.item.style.fontWeight}}.",
    "**Selection moves between the category and its child.** The closed category marks the selected child on its own indicator at y={{nav/medium/category-selected-child/rest#parts.categoryIndicator.box.y}}. The open category gives the indicator to the child at y={{nav/medium/subitem-selected/rest#parts.subitemIndicator.box.y}}. The child label starts after {{nav/medium/subitem-selected/rest#parts.subitem.style.paddingLeft}} padding.",
    "**Density changes row height.** The same item is {{nav/small/item/rest#parts.item.box.height}}px high in the small Nav and {{nav/medium/item/rest#parts.item.box.height}}px high in the medium Nav. The medium category chevron is {{nav/medium/item/rest#parts.expandIcon.box.width}}px wide.",
    "**The high-contrast marker uses its own token.** It is `{{high-contrast:nav/medium/item-selected/rest#parts.itemIndicator.style.backgroundColor}}` in high contrast and `{{nav/medium/item-selected/rest#parts.itemIndicator.style.backgroundColor}}` in light.",
    "**The header holds the hamburger, a transparent button with no border.** The NavDrawerHeader is {{nav/medium/drawer/rest#parts.header.box.height}}px high; the Hamburger is {{nav/medium/drawer/rest#parts.hamburger.box.width}} × {{nav/medium/drawer/rest#parts.hamburger.box.height}}px at x={{nav/medium/drawer/rest#parts.hamburger.box.x}}, y={{nav/medium/drawer/rest#parts.hamburger.box.y}}, and only its glyph changes colour under the pointer: `{{nav/medium/hamburger/hover#parts.hamburger.style.color}}`. With a header the body has no padding above it.",
    "**The app item reaches past the rows.** It starts at x={{nav/medium/drawer/rest#parts.appItem.box.x}}, before the rows' {{nav/medium/drawer/rest#parts.item.box.x}}, and is {{nav/medium/drawer/rest#parts.appItem.box.width}}px wide. It is {{nav/medium/drawer/rest#parts.appItem.box.height}}px high with a {{nav/medium/drawer/rest#parts.appItemIcon.box.width}}px glyph in the medium density, {{nav/small/drawer/rest#parts.appItem.box.height}}px with a {{nav/small/drawer/rest#parts.appItemIcon.box.width}}px one in the small, and {{nav/medium/app-item-no-icon/rest#parts.appItem.box.height}}px without one, its label then {{nav/medium/app-item-no-icon/rest#parts.appItem.style.paddingLeft}} in. A static one stays `{{nav/medium/app-item-static/hover#parts.appItem.style.backgroundColor}}` under the pointer.",
    "**The footer has no padding.** `useNavDrawerFooterStyles` writes its padding with five lengths, which the browser drops, so its item runs from x={{nav/medium/drawer/rest#parts.footerItem.box.x}} across {{nav/medium/drawer/rest#parts.footerItem.box.width}}px, and a selected one's bar is at x={{nav/medium/footer-item-selected/rest#parts.footerIndicator.box.x}}, outside the drawer, which hides it.",
    "**A split row's buttons keep their place while hidden.** The item is {{nav/medium/split-item/rest#parts.item.box.width}}px of the row's {{nav/medium/split-item/rest#parts.split.box.width}}px beside a hidden toggle (opacity {{nav/medium/split-item/rest#parts.toggle.style.opacity}}). Each button is {{nav/medium/split-item/rest#parts.toggle.box.width}}px wide and as tall as the row, padded {{nav/medium/split-item/rest#parts.toggle.style.paddingTop}} above in the medium density and {{nav/small/split-item/rest#parts.toggle.style.paddingTop}} in the small; its glyph overflows the content box and sits at x={{nav/medium/split-item/rest#parts.toggleIcon.box.x}}. The row, not the item, lights: `{{nav/medium/split-item/hover#parts.split.style.backgroundColor}}` under the pointer and `{{nav/medium/split-toggle/pressed#parts.split.style.backgroundColor}}` pressed. An icon-only menu button shows no chevron.",
  ],
  Render,
};
