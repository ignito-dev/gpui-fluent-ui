import * as React from 'react';
import { Button, List, ListItem } from '@fluentui/react-components';
import { CoreCase as Case, Group } from '../shell.jsx';
import { STATES, forceFor } from '../force.js';

const sample = 'list/items/multiselect/selected';

function Render() {
  return ['none', 'single', 'multiselect'].map((selection) => (
    <Group key={selection} title={`List · ${selection}`}>
      {['items', 'composite'].flatMap((navigationMode) =>
        (selection === 'none' ? ['unselected'] : ['unselected', 'selected']).flatMap((selected) =>
          STATES.filter((state) => state !== 'disabled' || selection !== 'none').map((state) => {
            const name = `list/${navigationMode}/${selection}/${selected}/${state}`;
            return (
              <Case key={name} name={name} bodyStyle={{ width: 290 }}>
                <List data-case={name} data-case-pad="4" aria-label="Documents" navigationMode={navigationMode}
                  selectionMode={selection === 'none' ? undefined : selection}
                  selectedItems={selected === 'selected' ? ['reports'] : []}>
                  <ListItem data-part="first" value="notes" onAction={() => {}}>Notes</ListItem>
                  <ListItem data-part="target" value="reports" onAction={() => {}} disabledSelection={state === 'disabled'}
                    {...forceFor('self', state).root}>
                    Reports {navigationMode === 'composite' && <Button size="small" data-part="action">Details</Button>}
                  </ListItem>
                  <ListItem data-part="last" value="archive" onAction={() => {}}>Archive</ListItem>
                </List>
              </Case>
            );
          }),
        ),
      )}
    </Group>
  ));
}

export default {
  id: 'list',
  component: 'List',
  parts: {
    checkmark: '[data-part=target] .fui-Checkbox',
    indicator: '[data-part=target] .fui-Checkbox__indicator',
    focusRing: '[data-part=target]::after',
  },
  grammar: [['list/<navigation>/<selection-mode>/<selection>/<state>',
    'Items or composite navigation (the latter has a Details button). No selection, single selection or multiselect. The middle row is the state target.']],
  states: 'List owns selectedItems. Focus and pointer state target the ListItem root. Disabled means disabledSelection on the row, so it still has its action.',
  fidelity: [{ rest: sample + '/rest', focus: sample + '/focus', focusTarget: '[data-part=target]' }],
  notes: [
    "**Both selection modes use a checkbox.** The indicator is {{list/items/single/selected/rest#parts.indicator.box.width}}px wide for single and {{list/items/multiselect/selected/rest#parts.indicator.box.width}}px for multiselect. The selected row stays at `{{list/items/multiselect/selected/rest#parts.target.style.backgroundColor}}` and the indicator fills with `{{list/items/multiselect/selected/rest#parts.indicator.style.backgroundColor}}`.",
    "**Disabled selection changes the indicator without removing the row.** The border becomes `{{list/items/multiselect/selected/disabled#parts.indicator.style.borderTopColor}}`. The target row retains its {{list/items/multiselect/selected/disabled#parts.target.box.height}}px height.",
    "**Composite navigation can contain a separate action.** The fixture Details button starts at x={{list/composite/single/selected/rest#parts.action.box.x}} of the list, with a height of {{list/composite/single/selected/rest#parts.action.box.height}}px.",
    "**High contrast changes the indicator palette.** The checked fill is `{{high-contrast:list/items/multiselect/selected/rest#parts.indicator.style.backgroundColor}}` and the glyph uses `{{high-contrast:list/items/multiselect/selected/rest#parts.indicator.style.color}}`.",
  ],
  Render,
};
