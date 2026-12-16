import * as React from 'react';
import {
  Table, TableHeader, TableHeaderCell, TableBody, TableRow, TableCell, TableCellLayout,
  TableCellActions, TableSelectionCell, Avatar, Button,
} from '@fluentui/react-components';
import {
  ArchiveRegular, DocumentRegular, EditFilled, EditRegular, FolderRegular, MoreHorizontalFilled,
  MoreHorizontalRegular, OpenRegular, PeopleRegular, bundleIcon,
} from '@fluentui/react-icons';
import { CoreCase as Case, Group } from '../shell.jsx';
import { forceFor } from '../force.js';

const EditIcon = bundleIcon(EditFilled, EditRegular);
const MoreHorizontalIcon = bundleIcon(MoreHorizontalFilled, MoreHorizontalRegular);

/* Table. The static table DataGrid is built from: a <table> of rows that are
 * as tall as what is in them.
 *
 * Every case is the table of Fluent's own Table stories: four columns (a
 * file with a glyph, its author with an avatar, a time, and what was last
 * done to it) and three rows. The stories have four rows; three show the
 * same things. The stories' action buttons bundle a filled glyph that shows
 * under the pointer; no case here puts the pointer on a button, so the
 * regular glyph alone is drawn.
 *
 * The fixture is 640px wide, or 684px with a selection column, so that each
 * of the four columns is 160px: Fluent's table is `table-layout: fixed` at
 * `width: 100%`, which shares the width equally. */

const ITEMS = [
  {
    id: 'budget', file: 'Budget review', icon: <DocumentRegular />,
    author: 'Alex Morgan', status: 'available', updated: '2h ago',
    update: 'You edited this', updateIcon: <EditRegular />,
  },
  {
    id: 'launch', file: 'Launch plan', icon: <FolderRegular />,
    author: 'Sam Patel', status: 'busy', updated: 'Yesterday at 1:45 PM',
    update: 'You opened this', updateIcon: <OpenRegular />,
  },
  {
    id: 'survey', file: 'Survey results', icon: <ArchiveRegular />,
    author: 'Robin Green', status: 'away', updated: 'Tue at 9:30 AM',
    update: 'You shared this in a group chat', updateIcon: <PeopleRegular />,
  },
];

const COLUMNS = [
  { id: 'file', label: 'File' },
  { id: 'author', label: 'Author' },
  { id: 'updated', label: 'Last updated' },
  { id: 'update', label: 'Last update' },
];

const SIZES = ['extra-small', 'small', 'medium'];

/** The width of four 160px columns, and of the selection column before them. */
const WIDTH = 640;
const SELECTION = 44;

/* What a three-line cell holds: long enough for three lines of the 116px
 * beside the glyph, with every break well clear of the edge. */
const LONG_UPDATE = 'You shared this with everyone in the planning group';
const LONG_FILE = 'Budget review for the coming financial year';

/**
 * One table.
 *
 *   size        extra-small, small or medium
 *   state       rest, hover, pressed or focus, on `target`
 *   target      what the state is forced on: a row's id, 'header' (the File
 *               header cell) or 'action' (the first row's Edit button)
 *   sort        undefined (headers are not sortable), 'none', 'ascending' or
 *               'descending': the File column's
 *   selection   undefined, 'checkbox' or 'radio': a selection column, with
 *               the first row selected
 *   appearance  the selected row's: brand, neutral or none
 *   subtle      selection cells that show only when needed
 *   primary     the File cell is a primary cell with a description
 *   actions     the File cell has cell actions; 'visible' shows them always
 *   long        'update': the last row's Last update cell runs to three lines;
 *               'file': the first row's file name is long (for `truncate`)
 *   truncate    the File cell's layout truncates
 *   flex        `noNativeElements`
 */
function Fixture({
  name, size = 'medium', state = 'rest', target = 'budget', sort, selection, appearance = 'brand',
  subtle = false, primary = false, actions = false, long, truncate = false, flex = false,
}) {
  const forcedRow = (id) => {
    if ((target === id || target === 'action' && id === ITEMS[0].id) &&
      (state === 'hover' || state === 'pressed')) return forceFor('self', state).root;
    // Keyboard focus on a button inside the row: the row matches
    // `[data-fui-focus-within]:focus-within`, which is what shows its actions.
    if (target === 'action' && state === 'focus' && id === ITEMS[0].id) {
      const { 'data-case-pad': _, ...row } = forceFor('hidden-input', 'focus').root;
      return row;
    }
    return {};
  };
  const forcedAction = target !== 'action' ? {} : state === 'focus'
    ? forceFor('hidden-input', 'focus').inner : forceFor('self', state).root;
  // A header cell's hover and press are its own; its focus ring is drawn on
  // the cell while the button in it has keyboard focus.
  const header = target === 'header' ? forceFor('hidden-input', state) : { root: {}, inner: {} };
  const { 'data-case-pad': _pad, ...headerRoot } = header.root;
  const sortProps = (column) => {
    if (sort === undefined) return {};
    const direction = column.id === 'file' && sort !== 'none' ? sort : undefined;
    return column.id === 'file'
      ? { sortDirection: direction, ...headerRoot, button: header.inner }
      : { sortDirection: direction };
  };
  const selected = (item) => !!selection && item.id === ITEMS[0].id;
  const avatarName = (item) => item.author;

  return (
    <Table data-case={name} data-case-pad="4" aria-label="Files" size={size}
      sortable={sort !== undefined} noNativeElements={flex}>
      <TableHeader data-part="header">
        <TableRow data-part="headerRow">
          {selection === 'checkbox' && (
            <TableSelectionCell data-part="headerSelection" checked="mixed"
              checkboxIndicator={{ 'aria-label': 'Select all rows' }} />
          )}
          {selection === 'radio' && <TableSelectionCell data-part="headerSelection" type="radio" invisible />}
          {COLUMNS.map((column) => (
            <TableHeaderCell key={column.id} data-part={column.id + 'Header'} {...sortProps(column)}>
              {column.label}
            </TableHeaderCell>
          ))}
        </TableRow>
      </TableHeader>
      <TableBody data-part="body">
        {ITEMS.map((item, index) => (
          <TableRow key={item.id} data-part={item.id + 'Row'} {...forcedRow(item.id)}
            aria-selected={selection ? selected(item) : undefined}
            appearance={selected(item) ? appearance : 'none'}>
            {selection && (
              <TableSelectionCell data-part={item.id + 'Selection'} checked={selected(item)}
                type={selection} subtle={subtle}
                {...(selection === 'radio'
                  ? { radioIndicator: { 'aria-label': `Select ${item.file}` } }
                  : { checkboxIndicator: { 'aria-label': `Select ${item.file}` } })} />
            )}
            <TableCell data-part={item.id + '-file'}>
              <TableCellLayout media={item.icon} truncate={truncate}
                appearance={primary ? 'primary' : undefined}
                description={primary ? 'Finance team' : undefined}>
                {long === 'file' && index === 0 ? LONG_FILE : item.file}
              </TableCellLayout>
              {actions && (
                <TableCellActions visible={actions === 'visible'}>
                  <Button icon={<EditIcon />} appearance="subtle" aria-label="Edit"
                    {...(index === 0 ? { 'data-part': 'edit', ...forcedAction } : {})} />
                  <Button icon={<MoreHorizontalIcon />} appearance="subtle" aria-label="More actions"
                    {...(index === 0 ? { 'data-part': 'more' } : {})} />
                </TableCellActions>
              )}
            </TableCell>
            <TableCell data-part={item.id + '-author'}>
              <TableCellLayout
                media={<Avatar aria-label={item.author} name={avatarName(item)} badge={{ status: item.status }} />}>
                {item.author}
              </TableCellLayout>
            </TableCell>
            <TableCell data-part={item.id + '-updated'}>{item.updated}</TableCell>
            <TableCell data-part={item.id + '-update'}>
              <TableCellLayout media={item.updateIcon}>
                {long === 'update' && index === ITEMS.length - 1 ? LONG_UPDATE : item.update}
              </TableCellLayout>
            </TableCell>
          </TableRow>
        ))}
      </TableBody>
    </Table>
  );
}

function specimen(name, props) {
  const width = WIDTH + (props.selection ? SELECTION : 0);
  return <Case key={name} name={name} bodyStyle={{ width }}><Fixture name={name} {...props} /></Case>;
}

function Render() {
  return (
    <>
      {SIZES.map((size) => (
        <Group key={size} title={`Table · ${size}`}>
          {['rest', 'hover', 'pressed'].map((state) =>
            specimen(`table/default/${size}/${state}`, { size, state }))}
          {specimen(`table/wrap/${size}/rest`, { size, long: 'update' })}
        </Group>
      ))}
      <Group title="Table · a primary cell, with a description and cell actions">
        {['rest', 'hover', 'focus'].map((state) =>
          specimen(`table/primary/${state}`, {
            primary: true, actions: true, state, target: state === 'focus' ? 'action' : 'budget',
          }))}
      </Group>
      <Group title="Table · cell actions">
        {['rest', 'hover', 'pressed', 'focus'].map((state) =>
          specimen(`table/cell-actions/${state}`, {
            actions: true, state, target: state === 'focus' ? 'action' : 'budget',
          }))}
        {specimen('table/cell-actions/visible', { actions: 'visible' })}
        {specimen('table/cell-actions/edit-hover', { actions: true, state: 'hover', target: 'action' })}
      </Group>
      <Group title="Table · sortable headers">
        {['none', 'ascending', 'descending'].flatMap((sort) =>
          ['rest', 'hover', 'pressed', 'focus'].map((state) =>
            specimen(`table/sort/${sort}/${state}`, { sort, state, target: 'header' })))}
      </Group>
      {['checkbox', 'radio'].map((selection) => (
        <Group key={selection} title={`Table · selection cells · ${selection}`}>
          {['brand', 'neutral', 'none'].flatMap((appearance) =>
            ['rest', 'hover', 'pressed'].map((state) =>
              specimen(`table/selection/${selection}/${appearance}/${state}`, { selection, appearance, state })))}
        </Group>
      ))}
      <Group title="Table · selection cells · sizes, subtle, and with cell actions">
        {['extra-small', 'small'].map((size) =>
          specimen(`table/selection/size/${size}`, { selection: 'checkbox', size }))}
        {specimen('table/selection/subtle/rest', { selection: 'checkbox', subtle: true })}
        {specimen('table/selection/subtle/hover', { selection: 'checkbox', subtle: true, state: 'hover', target: 'launch' })}
        {specimen('table/selection/cell-actions/rest', { selection: 'checkbox', actions: true })}
        {specimen('table/selection/cell-actions/hover', { selection: 'checkbox', actions: true, state: 'hover' })}
      </Group>
      <Group title="Table · a truncated cell, and a table of plain elements">
        {specimen('table/truncate/rest', { long: 'file', truncate: true })}
        {specimen('table/non-native/rest', { flex: true })}
      </Group>
    </>
  );
}

export default {
  id: 'table',
  component: 'Table',
  summary:
    'Every case is one table: four columns of 160px (File, Author, Last updated, Last update) over three rows, in a box 640px wide, or 684px when the table has a selection column. Every PNG is padded by 4px so a header cell\'s focus outline is inside it.',
  parts: {
    sortButton: '[data-part=fileHeader] .fui-TableHeaderCell__button',
    sortIcon: '[data-part=fileHeader] .fui-TableHeaderCell__sortIcon',
    layout: '[data-part=budget-file] .fui-TableCellLayout',
    media: '[data-part=budget-file] .fui-TableCellLayout__media',
    content: '[data-part=budget-file] .fui-TableCellLayout__content',
    main: '[data-part=budget-file] .fui-TableCellLayout__main',
    description: '[data-part=budget-file] .fui-TableCellLayout__description',
    actions: '[data-part=budget-file] .fui-TableCellActions',
    avatar: '[data-part=budget-author] .fui-Avatar',
    authorMain: '[data-part=budget-author] .fui-TableCellLayout__main',
    updateMedia: '[data-part=survey-update] .fui-TableCellLayout__media',
    updateMain: '[data-part=survey-update] .fui-TableCellLayout__main',
    headerCheckbox: '[data-part=headerSelection] .fui-Checkbox__indicator',
    rowCheckbox: '[data-part=budgetSelection] .fui-Checkbox__indicator',
    rowRadio: '[data-part=budgetSelection] .fui-Radio__indicator',
    otherCheckbox: '[data-part=launchSelection] .fui-Checkbox__indicator',
    otherRadio: '[data-part=launchSelection] .fui-Radio__indicator',
  },
  grammar: [
    ['table/default/<size>/<state>', 'The Default, SizeSmall and SizeExtraSmall stories. size ∈ `extra-small`, `small`, `medium`; state ∈ `rest`, `hover`, `pressed`, on the first row'],
    ['table/wrap/<size>/rest', 'The same table with a last cell that runs to three lines, so its row is taller than the others'],
    ['table/primary/<state>', 'The PrimaryCell story: the File cell is `appearance="primary"` with a description, and has cell actions. state ∈ `rest`, `hover` (the first row), `focus` (keyboard focus on the first row\'s Edit button)'],
    ['table/cell-actions/<state>', 'The CellActions story. state ∈ `rest`, `hover`, `pressed` (the first row), `focus` (keyboard focus on the first row\'s Edit button), `visible` (`TableCellActions visible`, at rest), `edit-hover` (the pointer on Edit, showing its filled glyph)'],
    ['table/sort/<sort>/<state>', 'The Sort story: `sortable`, with the File column sorted `none`, `ascending` or `descending`. state ∈ `rest`, `hover`, `pressed`, `focus`, on the File header cell'],
    ['table/selection/<type>/<appearance>/<state>', 'The MultipleSelect (`checkbox`) and SingleSelect (`radio`) stories: a `TableSelectionCell` before each row, the first row selected with `appearance` ∈ `brand`, `neutral`, `none`. The header\'s cell is a mixed checkbox, or `invisible` for `radio`. state ∈ `rest`, `hover`, `pressed`, on the selected row'],
    ['table/selection/size/<size>', 'The checkbox table with a brand row at `extra-small` and `small`'],
    ['table/selection/subtle/<state>', 'The SubtleSelection story: `subtle` selection cells. `hover` is on the second row, which is not selected'],
    ['table/selection/cell-actions/<state>', 'The SelectionWithCellActions story. `hover` is on the first row, which is selected'],
    ['table/truncate/rest', '`TableCellLayout truncate` on a file name longer than its cell'],
    ['table/non-native/rest', 'The NonNativeElements story: `noNativeElements`, the table DataGrid is built from'],
  ],
  states: 'A row owns hover and press: `:hover` and `:hover:active` are forced on the `<tr>`. A sortable header cell owns its own, and draws the focus outline while the button in it has keyboard focus (`[data-fui-focus-within]:focus-within` on the cell). Cell actions show while their row is under the pointer or holds keyboard focus (`[data-fui-focus-within]:focus-within` on the row). A table has no disabled state.',
  fidelity: [
    { rest: 'table/default/medium/rest', hover: 'table/default/medium/hover', pressed: 'table/default/medium/pressed', target: '[data-part=budgetRow]' },
    { rest: 'table/sort/ascending/rest', hover: 'table/sort/ascending/hover', pressed: 'table/sort/ascending/pressed', focus: 'table/sort/ascending/focus', target: '[data-part=fileHeader]', focusTarget: '[data-part=fileHeader] .fui-TableHeaderCell__button' },
  ],
  notes: [],
  Render,
};
