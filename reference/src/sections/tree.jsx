import * as React from 'react';
import {
  Tree, TreeItem, TreeItemLayout, TreeItemPersonaLayout, FlatTree, FlatTreeItem, useHeadlessFlatTree_unstable, Avatar, Button,
  CounterBadge,
} from '@fluentui/react-components';
import {
  DocumentRegular, FolderRegular, MoreHorizontalRegular, Important16Regular, Image20Regular, LockClosed20Regular,
  Person20Regular, Warning20Regular, Edit20Regular, MoreHorizontal20Regular,
} from '@fluentui/react-icons';
import { CoreCase as Case, Group } from '../shell.jsx';
import { forceFor } from '../force.js';

const ITEMS = [
  { value: 'files' }, { value: 'reports', parentValue: 'files' },
  { value: 'archive', parentValue: 'files' }, { value: 'notes' },
];
const VARIANTS = [
  ['none', 'collapsed', 'branch'], ['none', 'expanded', 'branch'], ['none', 'expanded', 'leaf'],
  ['single', 'expanded', 'selected'], ['single', 'expanded', 'unchecked'],
  ['multiselect', 'expanded', 'checked'], ['multiselect', 'expanded', 'mixed'], ['multiselect', 'expanded', 'unchecked'],
];

function layout(value, persona, state) {
  const layoutProps = state === 'hover' || state === 'pressed' ? forceFor('self', state).root : {};
  if (value === 'files') {
    return <TreeItemLayout data-part="branchLayout" iconBefore={<FolderRegular />} {...layoutProps}>Files</TreeItemLayout>;
  }
  if (value === 'notes' || value === 'archive') {
    return <TreeItemLayout iconBefore={<DocumentRegular />}>{value === 'notes' ? 'Notes' : 'Archive'}</TreeItemLayout>;
  }
  return persona
    ? <TreeItemPersonaLayout data-part="leafLayout" media={<Avatar name="Alex Morgan" />} description="Product design">Alex Morgan</TreeItemPersonaLayout>
    : <TreeItemLayout data-part="leafLayout" iconBefore={<DocumentRegular />} {...layoutProps}
        actions={<Button appearance="subtle" size="small" icon={<MoreHorizontalRegular />} aria-label="More actions" />}>Reports</TreeItemLayout>;
}

function Flat({ treeProps, itemProps, renderLayout }) {
  const tree = useHeadlessFlatTree_unstable(ITEMS, treeProps);
  return (
    <FlatTree {...treeProps} {...tree.getTreeProps()}>
      {Array.from(tree.items(), (item) => {
        const props = item.getTreeItemProps();
        return <FlatTreeItem key={props.value} {...props} {...itemProps(props.value)}>{renderLayout(props.value)}</FlatTreeItem>;
      })}
    </FlatTree>
  );
}

function Specimen({ name, kind, size, appearance, selection, expansion, target, state, persona = false }) {
  const treeProps = {
    'data-case': name, 'data-case-pad': '4', 'aria-label': 'Files', size, appearance,
    openItems: expansion === 'expanded' ? ['files'] : [],
    selectionMode: selection === 'none' ? undefined : selection,
    checkedItems: target === 'checked' || target === 'selected' ? ['reports'] : target === 'mixed' ? [['files', 'mixed'], 'reports'] : [],
  };
  const selectedTarget = target === 'branch' || target === 'mixed' ? 'files' : 'reports';
  const renderLayout = (value) => layout(value, persona, value === selectedTarget ? state : undefined);
  const itemProps = (value) => ({
    'data-part': value,
    ...(value === selectedTarget ? forceFor('self', state).root : {}),
    'data-force-event': value === selectedTarget && value === 'reports'
      ? { hover: 'mouseover', pressed: 'mouseover', focus: 'focus' }[state]
      : undefined,
  });
  return kind === 'flat'
    ? <Flat treeProps={treeProps} itemProps={itemProps} renderLayout={renderLayout} />
    : (
      <Tree {...treeProps}>
        <TreeItem itemType="branch" value="files" {...itemProps('files')}>
          {renderLayout('files')}
          <Tree data-part="subtree">
            <TreeItem itemType="leaf" value="reports" {...itemProps('reports')}>{renderLayout('reports')}</TreeItem>
            <TreeItem itemType="leaf" value="archive" {...itemProps('archive')}>{renderLayout('archive')}</TreeItem>
          </Tree>
        </TreeItem>
        <TreeItem itemType="leaf" value="notes" {...itemProps('notes')}>{renderLayout('notes')}</TreeItem>
      </Tree>
    );
}

/* The trees of three of Fluent's stories, with their branches open: Aside,
 * IconBeforeAndAfter and Actions, the last without the menus its buttons
 * open and with its second branch closed. A row's layout is tagged `rowN`, in
 * the order the rows are drawn, and a slot the story fills `rowN<Slot>`;
 * that tag is why a slot is given as an object here and as its children in
 * the story. */
const AsideContent = ({ isImportant, messageCount }) => (
  <>
    {isImportant && <Important16Regular primaryFill="red" />}
    {messageCount && messageCount > 0 && <CounterBadge count={messageCount} color="danger" size="small" />}
  </>
);
const STORY_ICONS = {
  image: <Image20Regular />, lock: <LockClosed20Regular />, person: <Person20Regular />, warning: <Warning20Regular />,
};
const row = (id, text, slots = {}, items) => ({ id, text, ...slots, items });
const STORIES = {
  aside: {
    label: 'Aside',
    open: ['row1', 'row4', 'row5'],
    states: ['rest'],
    rows: [
      row('row1', 'level 1, item 1', { aside: { isImportant: true, messageCount: 3 } }, [
        row('row2', 'level 2, item 1', { aside: { isImportant: true } }),
        row('row3', 'level 2, item 2', { aside: { messageCount: 2 } }),
      ]),
      row('row4', 'level 1, item 2', { aside: { isImportant: true, messageCount: 1 } }, [
        row('row5', 'level 2, item 1', { aside: { messageCount: 1 } }, [
          row('row6', 'level 3, item 1', { aside: {} }),
        ]),
      ]),
    ],
  },
  'icon-before-and-after': {
    label: 'Icon Before & After',
    open: ['row1', 'row4'],
    states: ['rest'],
    rows: [
      row('row1', 'level 1, item 1', { before: 'image', after: 'lock' }, [
        row('row2', 'icon before', { before: 'person' }),
        row('row3', 'icon before', { before: 'person' }),
      ]),
      row('row4', 'level 1, item 2', { before: 'image', after: 'lock' }, [
        row('row5', 'icon after', { after: 'warning' }),
      ]),
    ],
  },
  actions: {
    label: 'Actions',
    open: ['row1', 'row2'],
    // The pointer and the keyboard are on a branch: item 1-1.
    states: ['rest', 'hover', 'focus'],
    target: 'row2',
    rows: [
      row('row1', 'item 1', { actions: true }, [
        row('row2', 'item 1-1', { actions: true }, [
          row('row3', 'item 1-1-1', { actions: true }),
          row('row4', 'item 1-1-2', { actions: true }),
          row('row5', 'item 1-1-3', { actions: true }),
        ]),
        row('row6', 'item 1-2', { actions: true }),
        row('row7', 'item 1-3', { actions: true }),
      ]),
      row('row8', 'item 2', { actions: true }, [
        row('row9', 'item 2-1', { actions: true }),
      ]),
    ],
  },
};

function StoryItem({ item, target, state }) {
  const tagged = (name, children) => ({ children, 'data-part': `${item.id}${name}` });
  const forced = item.id === target ? forceFor('self', state).root : {};
  const slots = {
    ...(item.before ? { iconBefore: tagged('Icon', STORY_ICONS[item.before]) } : {}),
    ...(item.after ? { iconAfter: tagged('IconAfter', STORY_ICONS[item.after]) } : {}),
    ...(item.aside ? { aside: tagged('Aside', <AsideContent {...item.aside} />) } : {}),
    ...(item.actions ? {
      actions: tagged('Actions', (
        <>
          <Button aria-label="Edit" appearance="subtle" icon={<Edit20Regular />} />
          <Button aria-label="More options" appearance="subtle" icon={<MoreHorizontal20Regular />} />
        </>
      )),
    } : {}),
  };
  return (
    <TreeItem itemType={item.items ? 'branch' : 'leaf'} value={item.id} {...forced}
      data-force-event={item.id === target ? { hover: 'mouseover', focus: 'focus' }[state] : undefined}>
      <TreeItemLayout data-part={item.id} {...(state === 'hover' ? forced : {})} {...slots}>{item.text}</TreeItemLayout>
      {item.items && (
        <Tree>{item.items.map((child) => <StoryItem key={child.id} item={child} target={target} state={state} />)}</Tree>
      )}
    </TreeItem>
  );
}

function Story({ name, story, state }) {
  return (
    <Tree data-case={name} data-case-pad="4" aria-label={story.label} defaultOpenItems={story.open}>
      {story.rows.map((item) => <StoryItem key={item.id} item={item} target={story.target} state={state} />)}
    </Tree>
  );
}

function Stories() {
  return (
    <Group key="stories" title="Tree · the slots of a row, as Fluent's stories fill them">
      {Object.entries(STORIES).flatMap(([id, story]) => story.states.map((state) => {
        const name = `tree/nested/${id}/${state}`;
        return (
          <Case key={name} name={name} bodyStyle={{ width: 270 }}>
            <Story name={name} story={story} state={state} />
          </Case>
        );
      }))}
    </Group>
  );
}

function Render() {
  return [...Groups(), <Stories key="stories" />];
}

function Groups() {
  return ['nested', 'flat'].map((kind) => (
    <Group key={kind} title={`Tree · ${kind}`}>
      {['small', 'medium'].flatMap((size) => ['subtle', 'subtle-alpha', 'transparent'].flatMap((appearance) =>
        VARIANTS.flatMap(([selection, expansion, target]) => ['rest', 'hover', 'pressed', 'focus'].map((state) => {
          const name = `tree/${kind}/${size}/${appearance}/${selection}/${expansion}/${target}/${state}`;
          return (
            <Case key={name} name={name} bodyStyle={{ width: 270 }}>
              <Specimen {...{ name, kind, size, appearance, selection, expansion, target, state }} />
            </Case>
          );
        })),
      ))}
      <Case name={`tree/${kind}/persona/rest`} bodyStyle={{ width: 270 }}>
        <Specimen name={`tree/${kind}/persona/rest`} kind={kind} size="medium" appearance="subtle"
          selection="none" expansion="expanded" target="leaf" state="rest" persona />
      </Case>
    </Group>
  ));
}

export default {
  id: 'tree',
  component: 'Tree',
  parts: {
    expandIcon: '.fui-TreeItemLayout__expandIcon', icon: '.fui-TreeItemLayout__iconBefore',
    selector: '.fui-TreeItemLayout__selector', leafSelector: '[data-part=leafLayout] .fui-TreeItemLayout__selector',
    actions: '.fui-TreeItemLayout__actions', avatar: '.fui-TreeItemPersonaLayout__media .fui-Avatar',
    description: '.fui-TreeItemPersonaLayout__description',
    branchCheckbox: '[data-part=branchLayout] .fui-Checkbox__indicator',
    leafCheckbox: '[data-part=leafLayout] .fui-Checkbox__indicator',
    leafRadio: '[data-part=leafLayout] .fui-Radio__indicator',
  },
  grammar: [
    ['tree/<form>/<size>/<appearance>/<selection>/<expansion>/<target>/<state>',
      'Nested or FlatTree. Small or medium, subtle, subtle-alpha or transparent. The Files branch can be collapsed or expanded, exposing Reports and Archive. Selection is none, single or multiselect, with unchecked, checked, selected or mixed cases. Mixed targets the branch with only Reports checked.'],
    ['tree/<form>/persona/rest', 'Expanded branch with a TreeItemPersonaLayout leaf.'],
    ['tree/nested/aside/rest', 'The tree of Fluent’s Aside story, every branch open: a red Important16Regular, a small danger CounterBadge, both, or an empty aside. Each row’s layout is the part `rowN` and its aside `rowNAside`.'],
    ['tree/nested/icon-before-and-after/rest', 'The tree of Fluent’s IconBeforeAndAfter story, both branches open: 20px glyphs in `iconBefore` (`rowNIcon`) and `iconAfter` (`rowNIconAfter`).'],
    ['tree/nested/actions/<state>', 'The first branch of Fluent’s Actions story, open, and its second closed: two subtle medium Buttons in the `actions` of every row, branches too, without the menus they open. `hover` and `focus` are on the branch item 1-1 (`row2`), whose actions (`row2Actions`) are then shown.'],
  ],
  states: 'Open and checked items are Tree props. Hover and press match the item and its layout. Focus targets the TreeItem. Pointer and focus events reveal the leaf actions through Fluent’s own event listeners. TreeItem has no disabled prop.',
  fidelity: [{
    rest: 'tree/nested/medium/subtle/none/expanded/leaf/rest', hover: 'tree/nested/medium/subtle/none/expanded/leaf/hover',
    focus: 'tree/nested/medium/subtle/none/expanded/leaf/focus', target: '[data-part=leafLayout]', focusTarget: '[data-part=reports]',
  }],
  notes: [
    "**Indentation is inside the row layout.** The mixed branch selector starts at x={{tree/nested/medium/subtle/multiselect/expanded/mixed/rest#parts.selector.box.x}} and its child selector at x={{tree/nested/medium/subtle/multiselect/expanded/mixed/rest#parts.leafSelector.box.x}}. The leaf layout itself still starts at x={{tree/nested/medium/subtle/multiselect/expanded/mixed/rest#parts.leafLayout.box.x}}.",
    "**Flat and nested rows share the same visible geometry.** The first expanded child starts at y={{tree/flat/medium/subtle/none/expanded/leaf/rest#parts.leafLayout.box.y}} in FlatTree and at y={{tree/nested/medium/subtle/none/expanded/leaf/rest#parts.leafLayout.box.y}} in Tree.",
    "**The persona row changes vertical rhythm.** The simple leaf is {{tree/nested/medium/subtle/none/expanded/leaf/rest#parts.leafLayout.box.height}}px tall. The two-line persona leaf is {{tree/nested/persona/rest#parts.leafLayout.box.height}}px tall.",
  ],
  Render,
};
