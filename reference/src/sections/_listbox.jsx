import * as React from 'react';
import { Option, OptionGroup } from '@fluentui/react-components';
import { Group, Stage } from '../shell.jsx';
import { forceFor, realProps } from '../force.js';

/* Shared by dropdown.jsx and combobox.jsx: the two components differ in their
 * trigger and share Listbox, Option and OptionGroup. */

export const APPEARANCES = ['outline', 'underline', 'filled-darker', 'filled-lighter'];
export const SIZES = ['small', 'medium', 'large'];

const HOVER = { 'data-force-pseudo': 'hover' };
const PRESSED = { 'data-force-pseudo': 'hover active' };
// The option the keyboard is on. Focus stays in the trigger: Fluent marks the
// active option with these two attributes and draws its ring from the second.
const ACTIVE = { 'data-force-attr': 'data-activedescendant data-activedescendant-focusvisible' };

const optionForce = (state) => (state === 'hover' ? HOVER : state === 'pressed' ? PRESSED : state === 'active' ? ACTIVE : {});

function option(prefix, element, state, value, text) {
  const name = `${prefix}/${element}/${state}`;
  return (
    <Option key={name} data-case={name} value={value} disabled={state === 'disabled'} {...optionForce(state)}>
      {text}
    </Option>
  );
}

/** The options of an open listbox, each kind in each state that applies. */
export function listboxOptions(prefix) {
  return (
    <>
      {['rest', 'hover', 'pressed', 'active', 'disabled'].map((state) => option(prefix, 'option', state, `plain-${state}`, 'Option'))}
      {['rest', 'hover', 'active', 'disabled'].map((state) => option(prefix, 'option-selected', state, `selected-${state}`, 'Selected'))}
      <OptionGroup label={{ children: 'Group label', 'data-case': `${prefix}/group-label/rest` }} data-case={`${prefix}/group/rest`}>
        <Option value="grouped-1">Grouped one</Option>
        <Option value="grouped-2">Grouped two</Option>
      </OptionGroup>
    </>
  );
}

/**
 * Two groups and then an option. Fluent draws a line after an `OptionGroup`
 * that is not its listbox's last child, so the first group here (the case)
 * and the second (the part `groupSecond`) each have one, and the lists above,
 * whose only group comes last, have none.
 */
export function groupedOptions(prefix) {
  return (
    <>
      <OptionGroup label="First group" data-case={`${prefix}/group/rest`}>
        <Option value="first-1">First one</Option>
        <Option value="first-2">First two</Option>
      </OptionGroup>
      <OptionGroup label="Second group" data-part="groupSecond">
        <Option value="second-1">Second one</Option>
        <Option value="second-2">Second two</Option>
      </OptionGroup>
      <Option value="after" data-part="optionAfter">After the groups</Option>
    </>
  );
}

/** The option the grouped list starts with chosen, and its text. */
export const GROUPED_SELECTED = ['first-1'];
export const GROUPED_VALUE = 'First one';

export const SELECTED = ['selected-rest', 'selected-hover', 'selected-active', 'selected-disabled'];

/**
 * The closed-trigger grid and the two open listboxes, for either component.
 * `renderTrigger(name, state, content, props)` returns the Dropdown / Combobox.
 * `renderOpen(mode, name)` returns the open one for `single` / `multiselect`.
 */
export function ListboxSections({ id, title, states, renderTrigger, renderOpen }) {
  return (
    <>
      {APPEARANCES.map((appearance) => (
        <Group key={appearance} title={`${title} · appearance=${appearance} · with value`}>
          {SIZES.flatMap((size) => states.map((state) => renderTrigger(`${id}/${appearance}/${size}/value/${state}`, state, 'value', { appearance, size })))}
        </Group>
      ))}
      <Group title={`${title} · with placeholder · size=medium`}>
        {APPEARANCES.flatMap((appearance) => states.map((state) => renderTrigger(`${id}/${appearance}/medium/placeholder/${state}`, state, 'placeholder', { appearance })))}
      </Group>
      <Group title={`${title} · validation error (aria-invalid) · size=medium`}>
        {APPEARANCES.flatMap((appearance) =>
          states.filter((s) => s !== 'pressed').map((state) => renderTrigger(`${id}/${appearance}/medium/invalid/${state}`, state, 'invalid', { appearance })),
        )}
      </Group>
      <Group title={`${title} · clearable, with a value (outline, medium)`}>
        {['rest', 'hover'].map((state) => renderTrigger(`${id}/outline/medium/clearable/${state}`, state, 'value', { clearable: true }))}
      </Group>
      <Group title={`${title} · open`}>
        {['single', 'multiselect'].map((mode) => {
          const name = `${id}/open-${mode}/listbox/open`;
          return (
            <Stage key={name} name={name} width={360} height={520}>
              {renderOpen(mode, name)}
            </Stage>
          );
        })}
        {SIZES.filter((s) => s !== 'medium').map((size) => {
          const name = `${id}/open-${size}/listbox/open`;
          return (
            <Stage key={name} name={name} width={360} height={520}>
              {renderOpen('single', name, size)}
            </Stage>
          );
        })}
        {['grouped'].map((mode) => {
          const name = `${id}/open-${mode}/listbox/open`;
          return (
            <Stage key={name} name={name} width={360} height={520}>
              {renderOpen(mode, name)}
            </Stage>
          );
        })}
      </Group>
    </>
  );
}

export const listboxParts = {
  checkIcon: '.fui-Option__checkIcon',
  groupLabel: '.fui-OptionGroup__label',
  // The line after a group that is not the listbox's last child.
  groupDivider: '.fui-OptionGroup::after',
};

export const listboxGrammar = (id) => [
  [`${id}/open-<mode>/listbox/open`, 'The open `Listbox` (the case element), portalled. mode ∈ `single`, `multiselect` (both at size medium), `small`, `large` (single-select at that size), `grouped` (single-select at size medium, holding two groups and then an option). Part `trigger` is the closed control it hangs from, with `box.x` / `box.y` its offset from the listbox\'s top-left corner. In `grouped`, part `groupSecond` is the second group and `optionAfter` the option after it'],
  [`${id}/open-<mode>/option/<state>`, 'An unselected `Option` in that listbox. state ∈ `rest`, `hover`, `pressed`, `active` (the option the keyboard is on), `disabled`'],
  [`${id}/open-<mode>/option-selected/<state>`, 'A selected `Option`. state ∈ `rest`, `hover`, `active`, `disabled`'],
  [`${id}/open-<mode>/group/rest`, 'An `OptionGroup` of two options. It is the listbox\'s last child, except in `grouped`, where it is the first of two groups and part `groupDivider` is the line Fluent draws after a group that is not last'],
  [`${id}/open-<mode>/group-label/rest`, 'Its label. Not in `grouped`'],
];

export { forceFor, realProps };
