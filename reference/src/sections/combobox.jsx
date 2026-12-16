import * as React from 'react';
import { Combobox } from '@fluentui/react-components';
import { CoreCase as Case } from '../shell.jsx';
import { backdropFor } from '../backdrop.js';
import { ListboxSections, listboxOptions, groupedOptions, GROUPED_SELECTED, GROUPED_VALUE, listboxParts, listboxGrammar, SELECTED, forceFor } from './_listbox.jsx';

/* Combobox: a text input that opens a Listbox. The frame is the root; the
 * focus underline is its ::after. */

const STATES = ['rest', 'hover', 'focus', 'disabled'];
const noop = () => {};

function trigger(name, state, content, props) {
  const f = forceFor('field', state);
  const valueProps = content === 'placeholder' ? { placeholder: 'Placeholder', value: '' } : { value: 'Option', selectedOptions: ['plain'] };
  const backdrop = backdropFor(props.appearance);
  return (
    <Case key={name} name={name} bodyStyle={backdrop.body}>
      <Combobox
        root={{ 'data-case': name, ...f.root, ...backdrop.root }}
        input={f.inner}
        open={false}
        onOpenChange={noop}
        onOptionSelect={noop}
        onChange={noop}
        disabled={state === 'disabled'}
        aria-invalid={content === 'invalid' ? true : undefined}
        aria-label="Combobox"
        {...valueProps}
        {...props}
      />
    </Case>
  );
}

function open(mode, name, size) {
  const multiselect = mode === 'multiselect';
  const grouped = mode === 'grouped';
  const prefix = name.replace(/\/listbox\/open$/, '');
  return (
    <Combobox
      root={{ 'data-part-of': name, 'data-part': 'trigger' }}
      listbox={{ 'data-case': name, 'data-case-pad': '24' }}
      open
      size={size}
      multiselect={multiselect}
      value={grouped ? GROUPED_VALUE : multiselect ? '' : 'Selected'}
      placeholder={multiselect ? 'Placeholder' : undefined}
      selectedOptions={grouped ? GROUPED_SELECTED : SELECTED}
      onOpenChange={noop}
      onOptionSelect={noop}
      onChange={noop}
      aria-label="Combobox"
    >
      {grouped ? groupedOptions(prefix) : listboxOptions(prefix)}
    </Combobox>
  );
}

function Render() {
  return <ListboxSections id="combobox" title="Combobox" states={STATES} renderTrigger={trigger} renderOpen={open} />;
}

export default {
  id: 'combobox',
  component: 'Combobox',
  fitViewport: true,
  summary: 'The closed grid holds the value `Option`. The open listboxes hold every kind of option in every state; their PNG is the union of the listbox and its trigger, padded by 24px for the shadow.',
  parts: {
    input: '.fui-Combobox__input',
    expandIcon: '.fui-Combobox__expandIcon',
    clearIcon: '.fui-Combobox__clearIcon',
    ...listboxParts,
  },
  grammar: [
    ['combobox/<appearance>/<size>/<content>/<state>', 'The closed control. appearance ∈ `outline`, `underline`, `filled-darker`, `filled-lighter`; size ∈ `small`, `medium`, `large`; content ∈ `value`, `placeholder`, `invalid` (`aria-invalid`), `clearable` (`clearable` with a value); state ∈ `rest`, `hover`, `focus`, `disabled`. `placeholder` and `invalid` exist at `medium` only and `clearable` at `outline/medium` in `rest` and `hover`. There is no pressed case: a press focuses the input'],
    ...listboxGrammar('combobox'),
  ],
  states: '`hover` forces `:hover` on the root; `focus` forces `:focus-within` on the root and `:focus` on the input; `disabled` is the real prop. In the open listbox, `hover` / `pressed` are forced on the option and `active` sets `data-activedescendant` and `data-activedescendant-focusvisible`, the attributes Fluent itself puts on the option the keyboard is on.',
  fidelity: [
    { rest: 'combobox/outline/medium/value/rest', hover: 'combobox/outline/medium/value/hover', focus: 'combobox/outline/medium/value/focus', target: '.fui-Combobox__input' },
    { rest: 'combobox/underline/small/value/rest', hover: 'combobox/underline/small/value/hover', focus: 'combobox/underline/small/value/focus', target: '.fui-Combobox__input' },
    { rest: 'combobox/open-single/option/rest', hover: 'combobox/open-single/option/hover', pressed: 'combobox/open-single/option/pressed' },
  ],
  notes: [
    "**A Combobox is a bordered grid with a real `<input>` and a chevron; unlike Dropdown there is no button.** Root: `display: {{combobox/outline/medium/value/rest#style.display}}`, `grid-template-columns: {{combobox/outline/medium/value/rest#style.gridTemplateColumns}}`, right padding {{combobox/outline/medium/value/rest#style.paddingRight}}, {{combobox/outline/medium/value/rest#style.borderTopWidth}} border `{{combobox/outline/medium/value/rest#style.borderTopColor}}` with a `{{combobox/outline/medium/value/rest#style.borderBottomColor}}` bottom. The input is {{combobox/outline/medium/value/rest#parts.input.box.width}}x{{combobox/outline/medium/value/rest#parts.input.box.height}} with left padding {{combobox/outline/medium/value/rest#parts.input.style.paddingLeft}}; the chevron is {{combobox/outline/medium/value/rest#parts.expandIcon.box.width}}x{{combobox/outline/medium/value/rest#parts.expandIcon.box.height}}.",
    "**Its width is not fixed.** The minimum is {{combobox/outline/medium/value/rest#style.minWidth}}, but the `<input>` keeps its intrinsic 20-character width, so the measured boxes are {{combobox/outline/small/value/rest#box.width}}x{{combobox/outline/small/value/rest#box.height}} (small), {{combobox/outline/medium/value/rest#box.width}}x{{combobox/outline/medium/value/rest#box.height}} (medium) and {{combobox/outline/large/value/rest#box.width}}x{{combobox/outline/large/value/rest#box.height}} (large). That is a browser default showing through, not a Fluent size: give a Combobox a width from outside.",
    "**`underline` keeps its height, unlike Dropdown.** {{combobox/underline/medium/value/rest#box.width}}x{{combobox/underline/medium/value/rest#box.height}}: no side borders, so 2px narrower, but still 32px tall because the input grows by 1px ({{combobox/underline/medium/value/rest#parts.input.box.width}}x{{combobox/underline/medium/value/rest#parts.input.box.height}}).",
    "**Sizes.** small at {{combobox/outline/small/value/rest#parts.input.style.fontSize|px}}/{{combobox/outline/small/value/rest#parts.input.style.lineHeight|px}} with input padding-left {{combobox/outline/small/value/rest#parts.input.style.paddingLeft}} and a {{combobox/outline/small/value/rest#parts.expandIcon.box.width}}px chevron; medium at {{combobox/outline/medium/value/rest#parts.input.style.fontSize|px}}/{{combobox/outline/medium/value/rest#parts.input.style.lineHeight|px}}; large at {{combobox/outline/large/value/rest#parts.input.style.fontSize|px}}/{{combobox/outline/large/value/rest#parts.input.style.lineHeight|px}} with padding-left {{combobox/outline/large/value/rest#parts.input.style.paddingLeft}} and a {{combobox/outline/large/value/rest#parts.expandIcon.box.width}}px chevron.",
    "**Focus** is the root's `::after` underline (`{{combobox/outline/medium/value/rest#after.transform}}` → `{{combobox/outline/medium/value/focus#after.transform}}`, {{combobox/outline/medium/value/focus#after.borderBottomWidth}} `{{combobox/outline/medium/value/focus#after.borderBottomColor}}`) plus a darker border, `{{combobox/outline/medium/value/focus#style.borderTopColor}}` / `{{combobox/outline/medium/value/focus#style.borderBottomColor}}`. **Invalid**: `{{combobox/outline/medium/invalid/rest#style.borderTopColor}}` on all sides. **Disabled**: border `{{combobox/outline/medium/value/disabled#style.borderTopColor}}`, background `{{combobox/outline/medium/value/disabled#style.backgroundColor}}`, text `{{combobox/outline/medium/value/disabled#parts.input.style.color}}`.",
    "**`clearable` hides the chevron rather than removing it**: with a value the chevron is {{combobox/outline/medium/clearable/rest#parts.expandIcon.box.width}}x{{combobox/outline/medium/clearable/rest#parts.expandIcon.box.height}} (visually hidden) and a {{combobox/outline/medium/clearable/rest#parts.clearIcon.box.width}}x{{combobox/outline/medium/clearable/rest#parts.clearIcon.box.height}} clear icon takes its place at x={{combobox/outline/medium/clearable/rest#parts.clearIcon.box.x}}.",
    "**The listbox is as wide as its trigger and sits 2px below it.** {{combobox/open-single/listbox/open#box.width}}x{{combobox/open-single/listbox/open#box.height}} under a trigger {{combobox/open-single/listbox/open#parts.trigger.box.width}}x{{combobox/open-single/listbox/open#parts.trigger.box.height}} whose box is at y={{combobox/open-single/listbox/open#parts.trigger.box.y}} relative to the listbox. Padding {{combobox/open-single/listbox/open#style.paddingTop|px}}/{{combobox/open-single/listbox/open#style.paddingRight|px}}/{{combobox/open-single/listbox/open#style.paddingBottom|px}}/{{combobox/open-single/listbox/open#style.paddingLeft|px}}, row gap {{combobox/open-single/listbox/open#style.rowGap}} between options, radius {{combobox/open-single/listbox/open#style.borderTopLeftRadius}}, `box-shadow: {{combobox/open-single/listbox/open#style.boxShadow}}`, minimum width {{combobox/open-single/listbox/open#style.minWidth}}.",
    "**Options do not follow the trigger's size.** They are {{combobox/open-single/option/rest#box.height}}px tall with padding {{combobox/open-single/option/rest#style.paddingTop|px}}/{{combobox/open-single/option/rest#style.paddingRight|px}}/{{combobox/open-single/option/rest#style.paddingBottom|px}}/{{combobox/open-single/option/rest#style.paddingLeft|px}} at {{combobox/open-single/option/rest#style.fontSize|px}}/{{combobox/open-single/option/rest#style.lineHeight|px}} under a medium trigger, {{combobox/open-small/option/rest#box.height}}px at {{combobox/open-small/option/rest#style.fontSize|px}}/{{combobox/open-small/option/rest#style.lineHeight|px}} under a small one and {{combobox/open-large/option/rest#box.height}}px at {{combobox/open-large/option/rest#style.fontSize|px}}/{{combobox/open-large/option/rest#style.lineHeight|px}} under a large one. Only their width follows the listbox ({{combobox/open-single/option/rest#box.width}}px in the {{combobox/open-single/listbox/open#box.width}}px listbox).",
    "**Every single-select option reserves room for the check mark.** The check icon is {{combobox/open-single/option/rest#parts.checkIcon.box.width}}x{{combobox/open-single/option/rest#parts.checkIcon.box.height}} at x={{combobox/open-single/option/rest#parts.checkIcon.box.x}} with `visibility: {{combobox/open-single/option/rest#parts.checkIcon.style.visibility}}` when unselected and `{{combobox/open-single/option-selected/rest#parts.checkIcon.style.visibility}}` when selected, so text never shifts. The selected option has no background of its own (`{{combobox/open-single/option-selected/rest#style.backgroundColor}}`).",
    "**Multiselect options show a checkbox instead**: {{combobox/open-multiselect/option/rest#parts.checkIcon.box.width}}x{{combobox/open-multiselect/option/rest#parts.checkIcon.box.height}}, {{combobox/open-multiselect/option/rest#parts.checkIcon.style.borderTopWidth}} border `{{combobox/open-multiselect/option/rest#parts.checkIcon.style.borderTopColor}}`, radius {{combobox/open-multiselect/option/rest#parts.checkIcon.style.borderTopLeftRadius}}; selected it is filled `{{combobox/open-multiselect/option-selected/rest#parts.checkIcon.style.backgroundColor}}` with a `{{combobox/open-multiselect/option-selected/rest#parts.checkIcon.style.color}}` mark at font-size {{combobox/open-multiselect/option-selected/rest#parts.checkIcon.style.fontSize}}.",
    "**Keyboard navigation does not move focus; the active option draws a ring with its `::after`.** `active` is the option with `data-activedescendant-focusvisible`: {{combobox/open-single/option/active#after.borderTopWidth}} `{{combobox/open-single/option/active#after.borderTopColor}}`, radius {{combobox/open-single/option/active#after.borderTopLeftRadius}}, offset {{combobox/open-single/option/active#after.top}} (just outside the option). Hover is a background, `{{combobox/open-single/option/hover#style.backgroundColor}}`; pressed `{{combobox/open-single/option/pressed#style.backgroundColor}}`; disabled text `{{combobox/open-single/option/disabled#style.color}}`.",
    "**Group labels** are {{combobox/open-single/group-label/rest#box.width}}x{{combobox/open-single/group-label/rest#box.height}}, {{combobox/open-single/group-label/rest#style.fontSize|px}}/{{combobox/open-single/group-label/rest#style.lineHeight|px}} weight {{combobox/open-single/group-label/rest#style.fontWeight}} in `{{combobox/open-single/group-label/rest#style.color}}`, padding {{combobox/open-single/group-label/rest#style.paddingTop|px}}/{{combobox/open-single/group-label/rest#style.paddingRight|px}}/{{combobox/open-single/group-label/rest#style.paddingBottom|px}}/{{combobox/open-single/group-label/rest#style.paddingLeft|px}}.",
    "**A line follows a group that is not the listbox's last child, and none follows the last.** It is the group's `::after`: a {{combobox/open-grouped/group/rest#parts.groupDivider.style.borderBottomWidth}} `{{combobox/open-grouped/group/rest#parts.groupDivider.style.borderBottomColor}}` bottom border under {{combobox/open-grouped/group/rest#parts.groupDivider.style.paddingBottom}} of padding, with side margins of {{combobox/open-grouped/group/rest#parts.groupDivider.style.marginLeft}} that carry it across the listbox's padding and {{combobox/open-grouped/group/rest#parts.groupDivider.style.marginBottom}} below it. The group's row gap comes before it and the listbox's after it, so a group of two options is {{combobox/open-grouped/group/rest#box.height}}px tall where the last one is {{combobox/open-single/group/rest#box.height}}px, and the next group starts at y={{combobox/open-grouped/listbox/open#parts.groupSecond.box.y}} in a listbox whose first group starts at y={{combobox/open-grouped/listbox/open#style.paddingTop|px}}. A group followed by an option draws the same line: the option after the second group is at y={{combobox/open-grouped/listbox/open#parts.optionAfter.box.y}}.",
    "**High contrast.** The listbox is `{{high-contrast:combobox/open-single/listbox/open#style.backgroundColor}}` with an outline of {{high-contrast:combobox/open-single/listbox/open#style.outlineWidth}} {{high-contrast:combobox/open-single/listbox/open#style.outlineStyle}} `{{high-contrast:combobox/open-single/listbox/open#style.outlineColor}}`; a hovered option is `{{high-contrast:combobox/open-single/option/hover#style.backgroundColor}}` with `{{high-contrast:combobox/open-single/option/hover#style.color}}` text.",
  ],
  Render,
};
