import * as React from 'react';
import { Field, Radio, RadioGroup, Text } from '@fluentui/react-components';
import { CoreCase as Case, Group } from '../shell.jsx';
import { STATES, forceFor, realProps } from '../force.js';

/* Radio and RadioGroup. The hidden <input> covers the whole control and owns
 * :hover / :active / :checked; the circle is `.fui-Radio__indicator` and the
 * dot is its ::after. */

const VALUES = { unchecked: false, checked: true };
const LABELS = ['label-after', 'label-below', 'no-label'];

function radio(name, checked, labelKind, state) {
  const f = forceFor('hidden-input', state);
  return (
    <Case key={name} name={name}>
      <Radio
        root={{ 'data-case': name, ...f.root }}
        input={f.inner}
        // Each radio gets its own group name, so one being checked never
        // affects another and Tab reaches every one.
        name={name}
        value="a"
        checked={checked}
        onChange={() => {}}
        label={labelKind === 'no-label' ? undefined : 'Radio'}
        labelPosition={labelKind === 'label-below' ? 'below' : 'after'}
        {...realProps(state)}
      />
    </Case>
  );
}

/* A second line under the label. Fluent has no prop for it: the LabelSubtext
 * story gives `label` the text, a line break and a `<Text size={200}>`. */
function subtext(first, second) {
  return (
    <>
      {first}
      <br />
      <Text size={200}>{second}</Text>
    </>
  );
}

function subtextRadio(name, checked, labelKind, state) {
  return (
    <Case key={name} name={name}>
      <Radio
        root={{ 'data-case': name }}
        name={name}
        value="a"
        checked={checked}
        onChange={() => {}}
        label={subtext('Radio', 'A second line of text')}
        labelPosition={labelKind === 'label-below' ? 'below' : 'after'}
        {...realProps(state)}
      />
    </Case>
  );
}

function Render() {
  return (
    <>
      {Values()}
      <Group title="Radio · subtext">
        {Object.entries(VALUES).flatMap(([valueName, checked]) =>
          ['label-after', 'label-below'].flatMap((labelKind) =>
            ['rest', 'disabled'].map((state) =>
              subtextRadio(`radio/subtext/${valueName}/${labelKind}/${state}`, checked, labelKind, state)),
          ),
        )}
      </Group>
      <Group title="RadioGroup · subtext and required">
        <Case name="radio/group/subtext/rest">
          <RadioGroup data-case="radio/group/subtext/rest" name="radio/group/subtext/rest" value="b" onChange={() => {}}>
            <Radio root={{ 'data-part': 'item1' }} value="a" label={subtext('First', 'The first of two choices')} />
            <Radio root={{ 'data-part': 'item2' }} value="b" label={subtext('Second', 'The other one')} />
          </RadioGroup>
        </Case>
        {/* Fluent's Required story: RadioGroup draws nothing for `required`;
          * the mark is on the label of the Field the group is in. */}
        <Case name="radio/group/required/rest" bodyStyle={{ width: 280 }}>
          <Field data-case="radio/group/required/rest" label="Choice" required>
            <RadioGroup name="radio/group/required/rest" value="b" onChange={() => {}} required>
              <Radio root={{ 'data-part': 'item1' }} value="a" label="First" />
              <Radio root={{ 'data-part': 'item2' }} value="b" label="Second" />
              <Radio root={{ 'data-part': 'item3' }} value="c" label="Third" />
            </RadioGroup>
          </Field>
        </Case>
      </Group>
    </>
  );
}

function Values() {
  return (
    <>
      {Object.entries(VALUES).map(([valueName, checked]) => (
        <Group key={valueName} title={`Radio · ${valueName}`}>
          {LABELS.flatMap((labelKind) =>
            STATES.map((state) => radio(`radio/${valueName}/${labelKind}/${state}`, checked, labelKind, state)),
          )}
        </Group>
      ))}
      <Group title="RadioGroup · layout">
        {['vertical', 'horizontal', 'horizontal-stacked'].flatMap((layout) =>
          ['rest', 'disabled'].map((state) => {
            const name = `radio/group/${layout}/${state}`;
            return (
              <Case key={name} name={name}>
                <RadioGroup data-case={name} layout={layout} name={name} value="b" onChange={() => {}} disabled={state === 'disabled'}>
                  <Radio root={{ 'data-part': 'item1' }} value="a" label="First" />
                  <Radio root={{ 'data-part': 'item2' }} value="b" label="Second" />
                  <Radio root={{ 'data-part': 'item3' }} value="c" label="Third" />
                </RadioGroup>
              </Case>
            );
          }),
        )}
      </Group>
    </>
  );
}

export default {
  id: 'radio',
  component: 'Radio',
  parts: {
    indicator: '.fui-Radio__indicator',
    dot: '.fui-Radio__indicator::after',
    label: '.fui-Radio__label',
    input: '.fui-Radio__input',
    subtext: '.fui-Radio__label > .fui-Text',
    fieldLabel: '.fui-Field__label',
    fieldRequired: '.fui-Field__label > .fui-Label__required',
  },
  grammar: [
    ['radio/<value>/<label>/<state>', 'value ∈ `unchecked`, `checked`; label ∈ `label-after` (the default), `label-below`, `no-label`; state ∈ `rest`, `hover`, `pressed`, `focus`, `disabled`. Radio has no `size`'],
    ['radio/subtext/<value>/<label>/<state>', 'a radio whose label has a second line, as Fluent\'s LabelSubtext story composes it: the text, a line break and a `Text` of size 200. value ∈ `unchecked`, `checked`; label ∈ `label-after`, `label-below`; state ∈ `rest`, `disabled`. Part `subtext` is the second line\'s inline box'],
    ['radio/group/subtext/rest', 'a `RadioGroup` of two radios with a second line each, the second checked. Parts `item1` and `item2` are the radios; `subtext` is the first radio\'s second line'],
    ['radio/group/required/rest', 'Fluent\'s Required story: a `RadioGroup` with `required`, three radios and the second checked, in a required `Field` 280px wide. The case is the field; parts `fieldLabel` and `fieldRequired` are its label and the label\'s mark, `item1`…`item3` the radios'],
    ['radio/group/<layout>/<state>', 'a `RadioGroup` of three radios, the second checked. layout ∈ `vertical`, `horizontal`, `horizontal-stacked` (horizontal with each label below its circle); state ∈ `rest`, `disabled`. Parts `item1`…`item3` are the three radios; the other parts are the first radio\'s'],
  ],
  states: '`hover` forces `:hover` on the hidden `<input>` (and the root); `pressed` forces `:hover:active` on both; `focus` forces `:focus-within` on the root and sets `data-fui-focus-within`, which is what draws the ring; `disabled` is the real prop.',
  fidelity: [
    { rest: 'radio/unchecked/label-after/rest', hover: 'radio/unchecked/label-after/hover', pressed: 'radio/unchecked/label-after/pressed', focus: 'radio/unchecked/label-after/focus', target: '.fui-Radio__input' },
    { rest: 'radio/checked/label-after/rest', hover: 'radio/checked/label-after/hover', pressed: 'radio/checked/label-after/pressed', focus: 'radio/checked/label-after/focus', target: '.fui-Radio__input' },
    { rest: 'radio/checked/label-below/rest', hover: 'radio/checked/label-below/hover', focus: 'radio/checked/label-below/focus', target: '.fui-Radio__input' },
  ],
  notes: [
    "**The circle is 16px but the control is 32px.** The indicator is {{radio/unchecked/label-after/rest#parts.indicator.box.width}}x{{radio/unchecked/label-after/rest#parts.indicator.box.height}} with {{radio/unchecked/label-after/rest#parts.indicator.style.marginTop}} of margin on every side, which makes the root {{radio/unchecked/label-after/rest#box.height}}px tall; a radio with no label is {{radio/unchecked/no-label/rest#box.width}}x{{radio/unchecked/no-label/rest#box.height}}. The real `<input>` is invisible (opacity {{radio/unchecked/label-after/rest#parts.input.style.opacity}}) and is the hit target.",
    "**The dot is the indicator's `::after`, full size and scaled down, not a small element.** It is {{radio/checked/label-after/rest#parts.dot.box.width}}x{{radio/checked/label-after/rest#parts.dot.box.height}} before the transform, `position: {{radio/checked/label-after/rest#parts.dot.style.position}}`, `transform: {{radio/checked/label-after/rest#parts.dot.style.transform}}` (scale 0.625, so 10px across), filled with `{{radio/checked/label-after/rest#parts.dot.style.backgroundColor}}`, which is the indicator's `currentColor`. Unchecked there is no dot at all.",
    "**The ring is a {{radio/unchecked/label-after/rest#parts.indicator.style.borderTopWidth}} border that changes colour with state, and checked changes it to brand.** Unchecked: `{{radio/unchecked/label-after/rest#parts.indicator.style.borderTopColor}}` → hover `{{radio/unchecked/label-after/hover#parts.indicator.style.borderTopColor}}` → pressed `{{radio/unchecked/label-after/pressed#parts.indicator.style.borderTopColor}}`. Checked: `{{radio/checked/label-after/rest#parts.indicator.style.borderTopColor}}` → `{{radio/checked/label-after/hover#parts.indicator.style.borderTopColor}}` → `{{radio/checked/label-after/pressed#parts.indicator.style.borderTopColor}}`, and the dot follows.",
    "**The label of an unchecked radio is lighter than a checked one, and darkens on hover.** Unchecked `{{radio/unchecked/label-after/rest#parts.label.style.color}}` → hover `{{radio/unchecked/label-after/hover#parts.label.style.color}}` → pressed `{{radio/unchecked/label-after/pressed#parts.label.style.color}}`; checked `{{radio/checked/label-after/rest#parts.label.style.color}}`.",
    "**The label is taller than the control.** It has padding {{radio/unchecked/label-after/rest#parts.label.style.paddingTop|px}}/{{radio/unchecked/label-after/rest#parts.label.style.paddingRight|px}}/{{radio/unchecked/label-after/rest#parts.label.style.paddingBottom|px}}/{{radio/unchecked/label-after/rest#parts.label.style.paddingLeft|px}} and margin {{radio/unchecked/label-after/rest#parts.label.style.marginTop}} top and bottom, so its box is {{radio/unchecked/label-after/rest#parts.label.box.height}}px at y={{radio/unchecked/label-after/rest#parts.label.box.y}} inside a {{radio/unchecked/label-after/rest#box.height}}px root. The gap between circle and text is the indicator's 8px margin plus the label's {{radio/unchecked/label-after/rest#parts.label.style.paddingLeft}} left padding.",
    "**The focus ring is the root's `::after`, outside the control, around circle and label together.** {{radio/checked/label-after/focus#after.borderTopWidth}} `{{radio/checked/label-after/focus#after.borderTopColor}}`, radius {{radio/checked/label-after/focus#after.borderTopLeftRadius}}, offset {{radio/checked/label-after/focus#after.top}} on every side: its inner edge is the root's edge and its outer edge is 2px beyond it. It is not around the circle.",
    "**Disabled.** Ring `{{radio/unchecked/label-after/disabled#parts.indicator.style.borderTopColor}}`, label `{{radio/unchecked/label-after/disabled#parts.label.style.color}}`; a disabled checked radio has a `{{radio/checked/label-after/disabled#parts.dot.style.backgroundColor}}` dot and ring `{{radio/checked/label-after/disabled#parts.indicator.style.borderTopColor}}`.",
    "**`labelPosition=\"below\"` is a column**: {{radio/unchecked/label-below/rest#box.width}}x{{radio/unchecked/label-below/rest#box.height}}, `flex-direction: {{radio/unchecked/label-below/rest#style.flexDirection}}`, label padding {{radio/unchecked/label-below/rest#parts.label.style.paddingTop|px}}/{{radio/unchecked/label-below/rest#parts.label.style.paddingRight|px}}/{{radio/unchecked/label-below/rest#parts.label.style.paddingBottom|px}}/{{radio/unchecked/label-below/rest#parts.label.style.paddingLeft|px}}, centred under the circle.",
    "**RadioGroup adds no gap.** Vertical items are stacked edge to edge: item 2 starts at y={{radio/group/vertical/rest#parts.item2.box.y}} and item 3 at y={{radio/group/vertical/rest#parts.item3.box.y}}. Horizontal items touch too (item 2 at x={{radio/group/horizontal/rest#parts.item2.box.x}}, item 1 being {{radio/group/horizontal/rest#parts.item1.box.width}}px wide); the visible spacing is each item's own margins and padding. `horizontal-stacked` items are {{radio/group/horizontal-stacked/rest#parts.item1.box.height}}px tall.",
    "**A second line is a smaller text on a line of the label's own height.** The label of `radio/subtext/unchecked/label-after/rest` is {{radio/subtext/unchecked/label-after/rest#parts.label.box.height}}px tall against {{radio/unchecked/label-after/rest#parts.label.box.height}}px for one line: the second line's box is as tall as the first, although its text is {{radio/subtext/unchecked/label-after/rest#parts.subtext.style.fontSize|px}}/{{radio/subtext/unchecked/label-after/rest#parts.subtext.style.lineHeight|px}}, because the label's own {{radio/subtext/unchecked/label-after/rest#parts.label.style.lineHeight|px}} line height is the least a line of it can be. The inline box of the second line is {{radio/subtext/unchecked/label-after/rest#parts.subtext.box.height}}px tall at y={{radio/subtext/unchecked/label-after/rest#parts.subtext.box.y}}. It takes the label's colour in every state: `{{radio/subtext/unchecked/label-after/rest#parts.subtext.style.color}}` unchecked, `{{radio/subtext/checked/label-after/rest#parts.subtext.style.color}}` checked, `{{radio/subtext/unchecked/label-after/disabled#parts.subtext.style.color}}` disabled. The circle stays on the first line: the indicator is at y={{radio/subtext/unchecked/label-after/rest#parts.indicator.box.y}} in a {{radio/subtext/unchecked/label-after/rest#box.height}}px control.",
    "**`required` on a RadioGroup draws nothing.** The group of `radio/group/required/rest` is the three radios of `radio/group/vertical/rest`, {{radio/group/required/rest#parts.item1.box.height}}px each; the `*` is the Field's label's ({{radio/group/required/rest#parts.fieldRequired.box.width}}px wide, `{{radio/group/required/rest#parts.fieldRequired.style.color}}`), and the label is {{radio/group/required/rest#parts.fieldLabel.box.height}}px tall with {{radio/group/required/rest#parts.fieldLabel.style.marginBottom}} under it.",
    "**High contrast.** The checked ring and dot are `{{high-contrast:radio/checked/label-after/rest#parts.indicator.style.borderTopColor}}`; disabled is `{{high-contrast:radio/checked/label-after/disabled#parts.label.style.color}}`.",
  ],
  Render,
};
