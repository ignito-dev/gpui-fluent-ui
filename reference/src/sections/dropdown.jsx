import * as React from 'react';
import { Dropdown } from '@fluentui/react-components';
import { CoreCase as Case, Group } from '../shell.jsx';
import { backdropFor } from '../backdrop.js';
import { ListboxSections, listboxOptions, groupedOptions, GROUPED_SELECTED, GROUPED_VALUE, listboxParts, listboxGrammar, SELECTED, forceFor } from './_listbox.jsx';

/* Dropdown: a button that opens a Listbox. The frame is the root; the focus
 * underline is its ::after. */

const STATES = ['rest', 'hover', 'pressed', 'focus', 'disabled'];
const noop = () => {};
const TRUNCATED = 'Screaming hairy armadillo (Chaetophractus vellerosus)';
// Matches Fluent's TruncatedValue story: the button slot wraps the value in a
// truncating span inside a constrained container, so the button stays at its
// 250px minimum width and ellipsizes the overflow.
const TRUNCATED_STYLE = { overflowX: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' };

function trigger(name, state, content, props) {
  let f = forceFor('field', state);
  // A press lands on the button and focuses it, so the frame is pressed AND
  // focused for as long as the button is held (verified against a real press).
  if (state === 'pressed') {
    f = {
      root: { 'data-force-pseudo': 'hover active focus-within', 'data-case-pad': '2' },
      inner: { 'data-force-pseudo': 'hover active focus' },
    };
  }
  const valueProps = content === 'placeholder' ? { placeholder: 'Placeholder' } : { value: 'Option', selectedOptions: ['plain'] };
  const backdrop = backdropFor(props.appearance);
  return (
    <Case key={name} name={name} bodyStyle={backdrop.body}>
      <Dropdown
        root={{ 'data-case': name, ...f.root, ...backdrop.root }}
        button={f.inner}
        open={false}
        onOpenChange={noop}
        onOptionSelect={noop}
        disabled={state === 'disabled'}
        aria-invalid={content === 'invalid' ? true : undefined}
        aria-label="Dropdown"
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
    <Dropdown
      root={{ 'data-part-of': name, 'data-part': 'trigger' }}
      listbox={{ 'data-case': name, 'data-case-pad': '24' }}
      open
      size={size}
      multiselect={multiselect}
      value={grouped ? GROUPED_VALUE : multiselect ? 'Selected, Selected' : 'Selected'}
      selectedOptions={grouped ? GROUPED_SELECTED : SELECTED}
      onOpenChange={noop}
      onOptionSelect={noop}
      aria-label="Dropdown"
    >
      {grouped ? groupedOptions(prefix) : listboxOptions(prefix)}
    </Dropdown>
  );
}

function Render() {
  const truncatedName = 'dropdown/outline/medium/truncated/rest';
  return (
    <>
      <ListboxSections id="dropdown" title="Dropdown" states={STATES} renderTrigger={trigger} renderOpen={open} />
      <Group title="Dropdown · truncated value (outline, medium)">
        <Case key={truncatedName} name={truncatedName}>
          <div style={{ display: 'grid', justifyItems: 'start', maxWidth: 200 }}>
            <Dropdown
              root={{ 'data-case': truncatedName }}
              button={<span style={TRUNCATED_STYLE}>{TRUNCATED}</span>}
              open={false}
              onOpenChange={noop}
              onOptionSelect={noop}
              value={TRUNCATED}
              selectedOptions={['truncated']}
              aria-label="Dropdown"
            />
          </div>
        </Case>
      </Group>
    </>
  );
}

export default {
  id: 'dropdown',
  component: 'Dropdown',
  fitViewport: true,
  summary: 'The closed grid holds the value `Option`. The open listboxes hold every kind of option in every state; their PNG is the union of the listbox and its trigger, padded by 24px for the shadow.',
  parts: {
    button: '.fui-Dropdown__button',
    expandIcon: '.fui-Dropdown__expandIcon',
    clearButton: '.fui-Dropdown__clearButton',
    ...listboxParts,
  },
  grammar: [
    ['dropdown/<appearance>/<size>/<content>/<state>', 'The closed control. appearance ∈ `outline`, `underline`, `filled-darker`, `filled-lighter`; size ∈ `small`, `medium`, `large`; content ∈ `value`, `placeholder`, `invalid` (`aria-invalid`), `clearable` (`clearable` with a value), `truncated` (a value longer than the 250px button, ellipsized as in Fluent\'s `TruncatedValue` story); state ∈ `rest`, `hover`, `pressed`, `focus`, `disabled`. `placeholder` and `invalid` exist at `medium` only, `invalid` has no `pressed`, `clearable` exists at `outline/medium` in `rest` and `hover`, and `truncated` exists at `outline/medium` in `rest`'],
    ...listboxGrammar('dropdown'),
  ],
  states: '`hover` forces `:hover` on the root; `focus` forces `:focus-within` on the root and `:focus` on the button; `pressed` forces `:hover:active:focus-within` on the root and `:hover:active:focus` on the button, because a press focuses the button; `disabled` is the real prop. In the open listbox, `hover` / `pressed` are forced on the option and `active` sets `data-activedescendant` and `data-activedescendant-focusvisible`, the attributes Fluent itself puts on the option the keyboard is on.',
  fidelity: [
    { rest: 'dropdown/outline/medium/value/rest', hover: 'dropdown/outline/medium/value/hover', pressed: 'dropdown/outline/medium/value/pressed', focus: 'dropdown/outline/medium/value/focus', target: '.fui-Dropdown__button' },
    { rest: 'dropdown/filled-darker/large/value/rest', hover: 'dropdown/filled-darker/large/value/hover', pressed: 'dropdown/filled-darker/large/value/pressed', focus: 'dropdown/filled-darker/large/value/focus', target: '.fui-Dropdown__button' },
    { rest: 'dropdown/open-single/option/rest', hover: 'dropdown/open-single/option/hover', pressed: 'dropdown/open-single/option/pressed' },
    { rest: 'dropdown/open-multiselect/option-selected/rest', hover: 'dropdown/open-multiselect/option-selected/hover' },
  ],
  notes: [
    "**The trigger is a bordered `<div>` with a borderless `<button>` inside it.** Root: {{dropdown/outline/medium/value/rest#box.width}}x{{dropdown/outline/medium/value/rest#box.height}}, minimum width {{dropdown/outline/medium/value/rest#style.minWidth}}, {{dropdown/outline/medium/value/rest#style.borderTopWidth}} border `{{dropdown/outline/medium/value/rest#style.borderTopColor}}` with a darker `{{dropdown/outline/medium/value/rest#style.borderBottomColor}}` bottom, radius {{dropdown/outline/medium/value/rest#style.borderTopLeftRadius}}. The button is {{dropdown/outline/medium/value/rest#parts.button.box.width}}x{{dropdown/outline/medium/value/rest#parts.button.box.height}} with padding {{dropdown/outline/medium/value/rest#parts.button.style.paddingTop|px}}/{{dropdown/outline/medium/value/rest#parts.button.style.paddingRight|px}}/{{dropdown/outline/medium/value/rest#parts.button.style.paddingBottom|px}}/{{dropdown/outline/medium/value/rest#parts.button.style.paddingLeft|px}}: more on the left than the right.",
    "**The button is a grid, text then chevron**: `grid-template-columns: {{dropdown/outline/medium/value/rest#parts.button.style.gridTemplateColumns}}`. The chevron is {{dropdown/outline/medium/value/rest#parts.expandIcon.box.width}}x{{dropdown/outline/medium/value/rest#parts.expandIcon.box.height}} in `{{dropdown/outline/medium/value/rest#parts.expandIcon.style.color}}` with margin-left {{dropdown/outline/medium/value/rest#parts.expandIcon.style.marginLeft}}.",
    "**Sizes.** small {{dropdown/outline/small/value/rest#box.width}}x{{dropdown/outline/small/value/rest#box.height}} at {{dropdown/outline/small/value/rest#parts.button.style.fontSize|px}}/{{dropdown/outline/small/value/rest#parts.button.style.lineHeight|px}}, padding {{dropdown/outline/small/value/rest#parts.button.style.paddingTop|px}}/{{dropdown/outline/small/value/rest#parts.button.style.paddingRight|px}}/{{dropdown/outline/small/value/rest#parts.button.style.paddingBottom|px}}/{{dropdown/outline/small/value/rest#parts.button.style.paddingLeft|px}}, chevron {{dropdown/outline/small/value/rest#parts.expandIcon.box.width}}px; medium at {{dropdown/outline/medium/value/rest#parts.button.style.fontSize|px}}/{{dropdown/outline/medium/value/rest#parts.button.style.lineHeight|px}}; large {{dropdown/outline/large/value/rest#box.width}}x{{dropdown/outline/large/value/rest#box.height}} at {{dropdown/outline/large/value/rest#parts.button.style.fontSize|px}}/{{dropdown/outline/large/value/rest#parts.button.style.lineHeight|px}}, padding {{dropdown/outline/large/value/rest#parts.button.style.paddingTop|px}}/{{dropdown/outline/large/value/rest#parts.button.style.paddingRight|px}}/{{dropdown/outline/large/value/rest#parts.button.style.paddingBottom|px}}/{{dropdown/outline/large/value/rest#parts.button.style.paddingLeft|px}}, chevron {{dropdown/outline/large/value/rest#parts.expandIcon.box.width}}px with margin-left {{dropdown/outline/large/value/rest#parts.expandIcon.style.marginLeft}}.",
    "**`underline` is 1px shorter.** It has only a bottom border, so the medium trigger is {{dropdown/underline/medium/value/rest#box.width}}x{{dropdown/underline/medium/value/rest#box.height}}, not 32px tall, and has radius {{dropdown/underline/medium/value/rest#style.borderTopLeftRadius}}.",
    "**The placeholder is a colour on the button, not a pseudo-element**: `{{dropdown/outline/medium/placeholder/rest#parts.button.style.color}}` against `{{dropdown/outline/medium/value/rest#parts.button.style.color}}` for a value.",
    "**Focus is the same growing underline as Input**: the root's `::after`, {{dropdown/outline/medium/value/rest#after.height}} tall, {{dropdown/outline/medium/value/rest#after.borderBottomWidth}} `{{dropdown/outline/medium/value/rest#after.borderBottomColor}}`, `transform: {{dropdown/outline/medium/value/rest#after.transform}}` at rest and `{{dropdown/outline/medium/value/focus#after.transform}}` focused. Pressing focuses the button, and while pressed the underline is `{{dropdown/outline/medium/value/pressed#after.borderBottomColor}}`.",
    "**Invalid** is a `{{dropdown/outline/medium/invalid/rest#style.borderTopColor}}` border on all four sides. **Disabled**: border `{{dropdown/outline/medium/value/disabled#style.borderTopColor}}`, background `{{dropdown/outline/medium/value/disabled#style.backgroundColor}}`, text and chevron `{{dropdown/outline/medium/value/disabled#parts.button.style.color}}`.",
    "**`clearable` replaces the chevron with a clear button once there is a value**: {{dropdown/outline/medium/clearable/rest#parts.clearButton.box.width}}x{{dropdown/outline/medium/clearable/rest#parts.clearButton.box.height}} at x={{dropdown/outline/medium/clearable/rest#parts.clearButton.box.x}}, and the main button shrinks to {{dropdown/outline/medium/clearable/rest#parts.button.box.width}}px.",
    "**A value wider than the button truncates with an ellipsis without widening the control**: `dropdown/outline/medium/truncated/rest` holds a 54-character option and stays {{dropdown/outline/medium/truncated/rest#box.width}}x{{dropdown/outline/medium/truncated/rest#box.height}} (button {{dropdown/outline/medium/truncated/rest#parts.button.box.width}}px, chevron at x={{dropdown/outline/medium/truncated/rest#parts.expandIcon.box.x}}).",
    "**The listbox is as wide as its trigger and sits 2px below it.** {{dropdown/open-single/listbox/open#box.width}}x{{dropdown/open-single/listbox/open#box.height}} under a trigger {{dropdown/open-single/listbox/open#parts.trigger.box.width}}x{{dropdown/open-single/listbox/open#parts.trigger.box.height}} whose box is at y={{dropdown/open-single/listbox/open#parts.trigger.box.y}} relative to the listbox. Padding {{dropdown/open-single/listbox/open#style.paddingTop|px}}/{{dropdown/open-single/listbox/open#style.paddingRight|px}}/{{dropdown/open-single/listbox/open#style.paddingBottom|px}}/{{dropdown/open-single/listbox/open#style.paddingLeft|px}}, row gap {{dropdown/open-single/listbox/open#style.rowGap}} between options, radius {{dropdown/open-single/listbox/open#style.borderTopLeftRadius}}, `box-shadow: {{dropdown/open-single/listbox/open#style.boxShadow}}`, minimum width {{dropdown/open-single/listbox/open#style.minWidth}}.",
    "**Options do not follow the trigger's size.** They are {{dropdown/open-single/option/rest#box.height}}px tall with padding {{dropdown/open-single/option/rest#style.paddingTop|px}}/{{dropdown/open-single/option/rest#style.paddingRight|px}}/{{dropdown/open-single/option/rest#style.paddingBottom|px}}/{{dropdown/open-single/option/rest#style.paddingLeft|px}} at {{dropdown/open-single/option/rest#style.fontSize|px}}/{{dropdown/open-single/option/rest#style.lineHeight|px}} under a medium trigger, {{dropdown/open-small/option/rest#box.height}}px at {{dropdown/open-small/option/rest#style.fontSize|px}}/{{dropdown/open-small/option/rest#style.lineHeight|px}} under a small one and {{dropdown/open-large/option/rest#box.height}}px at {{dropdown/open-large/option/rest#style.fontSize|px}}/{{dropdown/open-large/option/rest#style.lineHeight|px}} under a large one. Only their width follows the listbox ({{dropdown/open-single/option/rest#box.width}}px in the {{dropdown/open-single/listbox/open#box.width}}px listbox).",
    "**Every single-select option reserves room for the check mark.** The check icon is {{dropdown/open-single/option/rest#parts.checkIcon.box.width}}x{{dropdown/open-single/option/rest#parts.checkIcon.box.height}} at x={{dropdown/open-single/option/rest#parts.checkIcon.box.x}} with `visibility: {{dropdown/open-single/option/rest#parts.checkIcon.style.visibility}}` when unselected and `{{dropdown/open-single/option-selected/rest#parts.checkIcon.style.visibility}}` when selected, so text never shifts. The selected option has no background of its own (`{{dropdown/open-single/option-selected/rest#style.backgroundColor}}`).",
    "**Multiselect options show a checkbox instead**: {{dropdown/open-multiselect/option/rest#parts.checkIcon.box.width}}x{{dropdown/open-multiselect/option/rest#parts.checkIcon.box.height}}, {{dropdown/open-multiselect/option/rest#parts.checkIcon.style.borderTopWidth}} border `{{dropdown/open-multiselect/option/rest#parts.checkIcon.style.borderTopColor}}`, radius {{dropdown/open-multiselect/option/rest#parts.checkIcon.style.borderTopLeftRadius}}; selected it is filled `{{dropdown/open-multiselect/option-selected/rest#parts.checkIcon.style.backgroundColor}}` with a `{{dropdown/open-multiselect/option-selected/rest#parts.checkIcon.style.color}}` mark at font-size {{dropdown/open-multiselect/option-selected/rest#parts.checkIcon.style.fontSize}}.",
    "**Keyboard navigation does not move focus; the active option draws a ring with its `::after`.** `active` is the option with `data-activedescendant-focusvisible`: {{dropdown/open-single/option/active#after.borderTopWidth}} `{{dropdown/open-single/option/active#after.borderTopColor}}`, radius {{dropdown/open-single/option/active#after.borderTopLeftRadius}}, offset {{dropdown/open-single/option/active#after.top}} (just outside the option). Hover is a background, `{{dropdown/open-single/option/hover#style.backgroundColor}}`; pressed `{{dropdown/open-single/option/pressed#style.backgroundColor}}`; disabled text `{{dropdown/open-single/option/disabled#style.color}}`.",
    "**Group labels** are {{dropdown/open-single/group-label/rest#box.width}}x{{dropdown/open-single/group-label/rest#box.height}}, {{dropdown/open-single/group-label/rest#style.fontSize|px}}/{{dropdown/open-single/group-label/rest#style.lineHeight|px}} weight {{dropdown/open-single/group-label/rest#style.fontWeight}} in `{{dropdown/open-single/group-label/rest#style.color}}`, padding {{dropdown/open-single/group-label/rest#style.paddingTop|px}}/{{dropdown/open-single/group-label/rest#style.paddingRight|px}}/{{dropdown/open-single/group-label/rest#style.paddingBottom|px}}/{{dropdown/open-single/group-label/rest#style.paddingLeft|px}}.",
    "**A line follows a group that is not the listbox's last child, and none follows the last.** It is the group's `::after`: a {{dropdown/open-grouped/group/rest#parts.groupDivider.style.borderBottomWidth}} `{{dropdown/open-grouped/group/rest#parts.groupDivider.style.borderBottomColor}}` bottom border under {{dropdown/open-grouped/group/rest#parts.groupDivider.style.paddingBottom}} of padding, with side margins of {{dropdown/open-grouped/group/rest#parts.groupDivider.style.marginLeft}} that carry it across the listbox's padding and {{dropdown/open-grouped/group/rest#parts.groupDivider.style.marginBottom}} below it. The group's row gap comes before it and the listbox's after it, so a group of two options is {{dropdown/open-grouped/group/rest#box.height}}px tall where the last one is {{dropdown/open-single/group/rest#box.height}}px, and the next group starts at y={{dropdown/open-grouped/listbox/open#parts.groupSecond.box.y}} in a listbox whose first group starts at y={{dropdown/open-grouped/listbox/open#style.paddingTop|px}}. A group followed by an option draws the same line: the option after the second group is at y={{dropdown/open-grouped/listbox/open#parts.optionAfter.box.y}}.",
    "**High contrast.** The listbox is `{{high-contrast:dropdown/open-single/listbox/open#style.backgroundColor}}` with an outline of {{high-contrast:dropdown/open-single/listbox/open#style.outlineWidth}} {{high-contrast:dropdown/open-single/listbox/open#style.outlineStyle}} `{{high-contrast:dropdown/open-single/listbox/open#style.outlineColor}}`; a hovered option is `{{high-contrast:dropdown/open-single/option/hover#style.backgroundColor}}` with `{{high-contrast:dropdown/open-single/option/hover#style.color}}` text.",
  ],
  Render,
};
