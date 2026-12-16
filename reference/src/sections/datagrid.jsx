import * as React from 'react';
import {
  DataGrid, DataGridHeader, DataGridBody, DataGridRow, DataGridHeaderCell, DataGridCell,
  TableCellLayout, createTableColumn,
} from '@fluentui/react-components';
import { DocumentRegular } from '@fluentui/react-icons';
import { CoreCase as Case, Group } from '../shell.jsx';
import { forceFor } from '../force.js';

const ITEMS = [
  { file: 'Reports', owner: 'Alex Morgan' },
  { file: 'Archive', owner: 'Sam Patel' },
  { file: 'Notes', owner: 'Robin Green' },
];
const COLUMNS = [
  createTableColumn({
    columnId: 'file', compare: (a, b) => a.file.localeCompare(b.file, 'en-GB'),
    renderHeaderCell: () => 'File',
    renderCell: (item) => <TableCellLayout media={<DocumentRegular />}>{item.file}</TableCellLayout>,
  }),
  createTableColumn({
    columnId: 'owner', compare: (a, b) => a.owner.localeCompare(b.owner, 'en-GB'),
    renderHeaderCell: () => 'Owner', renderCell: (item) => item.owner,
  }),
];

function Grid({ name, size, selectionMode, appearance, sort, state, focusMode = 'cell', subtle = false, resizable = false }) {
  const rowState = state === 'hover' || state === 'pressed' ? forceFor('self', state).root : {};
  const cellState = state === 'focus' ? forceFor('self', state).root : {};
  return (
    <DataGrid data-case={name} data-case-pad="4" aria-label="Files" size={size} items={ITEMS} columns={COLUMNS}
      getRowId={(item) => item.file} sortable sortState={{ sortColumn: sort === 'none' ? undefined : 'file', sortDirection: sort === 'descending' ? 'descending' : 'ascending' }}
      selectionMode={selectionMode === 'none' ? undefined : selectionMode} selectionAppearance={appearance}
      selectedItems={new Set(selectionMode === 'none' ? [] : ['Reports'])}
      subtleSelection={subtle} focusMode={focusMode} resizableColumns={resizable}>
      <DataGridHeader data-part="header">
        <DataGridRow selectionCell={selectionMode === 'none' ? null : { 'aria-label': 'Select all rows', 'data-part': 'headerSelection' }}>
          {({ renderHeaderCell, columnId }) => <DataGridHeaderCell data-part={columnId + 'Header'}>{renderHeaderCell()}</DataGridHeaderCell>}
        </DataGridRow>
      </DataGridHeader>
      <DataGridBody data-part="body">
        {({ item, rowId }) => (
          <DataGridRow key={rowId} data-part={rowId + 'Row'} {...(rowId === 'Reports' ? rowState : {})}
            selectionCell={selectionMode === 'none' ? null : { 'aria-label': `Select ${item.file}`, 'data-part': rowId + 'Selection' }}>
            {({ renderCell, columnId }) => <DataGridCell data-part={rowId + '-' + columnId}
              {...(rowId === 'Reports' && columnId === 'file' ? cellState : {})}>{renderCell(item)}</DataGridCell>}
          </DataGridRow>
        )}
      </DataGridBody>
    </DataGrid>
  );
}

function specimen(name, props) {
  return <Case key={name} name={name} bodyStyle={{ width: 480 }}><Grid name={name} {...props} /></Case>;
}

function Render() {
  return (
    <>
      {['extra-small', 'small', 'medium'].map((size) => (
        <Group key={size} title={`DataGrid · ${size}`}>
          {['none', 'single', 'multiselect'].flatMap((selectionMode) =>
            (selectionMode === 'none' ? ['none'] : ['brand', 'neutral', 'none']).flatMap((appearance) =>
              ['none', 'ascending', 'descending'].flatMap((sort) => ['rest', 'hover', 'pressed', 'focus'].map((state) => {
                const name = `datagrid/${size}/${selectionMode}/${appearance}/${sort}/${state}`;
                return specimen(name, { size, selectionMode, appearance, sort, state });
              })),
            ),
          )}
        </Group>
      ))}
      <Group title="Grid navigation and selection variants">
        {['none', 'cell', 'row_unstable', 'composite'].map((focusMode) => specimen(
          `datagrid/navigation/${focusMode.replace('_unstable', '')}/rest`,
          { size: 'medium', selectionMode: 'multiselect', appearance: 'brand', sort: 'ascending', focusMode },
        ))}
        {specimen('datagrid/subtle-selection/rest', { size: 'medium', selectionMode: 'multiselect', appearance: 'brand', sort: 'ascending', subtle: true })}
        {specimen('datagrid/resizable/rest', { size: 'medium', selectionMode: 'multiselect', appearance: 'brand', sort: 'ascending', resizable: true })}
      </Group>
    </>
  );
}

export default {
  id: 'datagrid',
  component: 'DataGrid',
  parts: {
    sortIcon: '[data-part=fileHeader] .fui-DataGridHeaderCell__sortIcon',
    sortButton: '[data-part=fileHeader] .fui-DataGridHeaderCell__button',
    rowCheckbox: '[data-part=ReportsSelection] .fui-Checkbox__indicator',
    headerCheckbox: '[data-part=headerSelection] .fui-Checkbox__indicator',
    media: '[data-part=Reports-file] .fui-TableCellLayout__media',
    resizeHandle: '.fui-TableResizeHandle',
  },
  grammar: [
    ['datagrid/<size>/<selection>/<selection-appearance>/<sort>/<state>',
      'Two columns in a 480px fixture with three rows. Sizes extra-small, small and medium. Selection is none, single or multiselect, with brand, neutral or none appearance. Reports is the selected row when selection is enabled. File sort is none, ascending or descending.'],
    ['datagrid/navigation/<focus-mode>/rest', 'None, cell, row (row_unstable), or composite grid navigation.'],
    ['datagrid/<subtle-selection|resizable>/rest', 'Ascending multiselect grid with subtle indicators or resizable columns.'],
  ],
  states: 'The Reports row owns hover and press. Keyboard focus is on the File cell in that row. Sort state and selection are controlled DataGrid props. Grid rows and cells have no disabled prop.',
  fidelity: [{
    rest: 'datagrid/medium/multiselect/brand/ascending/rest', focus: 'datagrid/medium/multiselect/brand/ascending/focus',
    focusTarget: '[data-part=Reports-file]',
  }],
  notes: [
    "**Single selection reserves a header column even with its control hidden.** The header cell has width {{datagrid/medium/single/brand/ascending/rest#parts.headerSelection.box.width}} and opacity {{datagrid/medium/single/brand/ascending/rest#parts.headerSelection.style.opacity}}. Multiselect uses the same width and paints a mixed checkbox, {{datagrid/medium/multiselect/brand/ascending/rest#parts.headerCheckbox.box.width}}px wide.",
    "**Hover changes the full selected row.** Brand selection paints `{{datagrid/medium/multiselect/brand/ascending/rest#parts.ReportsRow.style.backgroundColor}}` and the hovered selected row paints `{{datagrid/medium/multiselect/brand/ascending/hover#parts.ReportsRow.style.backgroundColor}}`. The row checkbox retains `{{datagrid/medium/multiselect/brand/ascending/hover#parts.rowCheckbox.style.backgroundColor}}`.",
    "**The sort glyph and focus outline are local to cells.** The File sort glyph is {{datagrid/medium/multiselect/brand/ascending/rest#parts.sortIcon.box.width}} × {{datagrid/medium/multiselect/brand/ascending/rest#parts.sortIcon.box.height}}. The focused File cell uses a {{datagrid/medium/multiselect/brand/ascending/focus#parts.Reports-file.style.outlineStyle}} outline and radius {{datagrid/medium/multiselect/brand/ascending/focus#parts.Reports-file.style.borderTopLeftRadius}}.",
  ],
  Render,
};
