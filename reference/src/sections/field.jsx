import * as React from 'react';
import {
  Field, Input, Checkbox, Combobox, Option, Radio, RadioGroup, Slider, SpinButton, Switch, Textarea,
} from '@fluentui/react-components';
import { CoreCase as Case, Group } from '../shell.jsx';

/* Field — label, control, validation message and hint around an Input.
 * Field itself is not interactive; the control inside it is Input, whose own
 * states are in manifest.json. */

const SIZES = ['small', 'medium', 'large'];
const CONTENTS = {
  plain: {},
  required: { required: true },
  hint: { hint: 'Hint text' },
  error: { validationState: 'error', validationMessage: 'Error message' },
  warning: { validationState: 'warning', validationMessage: 'Warning message' },
  success: { validationState: 'success', validationMessage: 'Success message' },
  none: { validationState: 'none', validationMessage: 'Neutral message' },
  'error-hint': { validationState: 'error', validationMessage: 'Error message', hint: 'Hint text' },
  'required-error-hint': { required: true, validationState: 'error', validationMessage: 'Error message', hint: 'Hint text' },
};

/* The fields of Fluent's ComponentExamples story, one case each, in the
 * 320px box of the vertical cases: a Field around each control it is shown
 * with. The control's root is tagged `control`, which the story does not do
 * and which draws nothing. */
const CONTROL = { 'data-part': 'control' };
const EXAMPLES = {
  input: <Field label="Input"><Input root={CONTROL} /></Field>,
  textarea: <Field label="Textarea"><Textarea root={CONTROL} /></Field>,
  combobox: (
    <Field label="Combobox">
      <Combobox root={CONTROL}>
        <Option>Option 1</Option>
        <Option>Option 2</Option>
        <Option>Option 3</Option>
      </Combobox>
    </Field>
  ),
  spinbutton: <Field label="SpinButton"><SpinButton root={CONTROL} /></Field>,
  checkbox: (
    <Field hint="Checkboxes use their own label instead of the Field label.">
      <Checkbox root={CONTROL} label="Checkbox" />
    </Field>
  ),
  slider: <Field label="Slider"><Slider root={CONTROL} defaultValue={25} /></Field>,
  switch: <Field label="Switch"><Switch root={CONTROL} /></Field>,
  radiogroup: (
    <Field label="RadioGroup">
      <RadioGroup {...CONTROL}>
        <Radio label="Option 1" />
        <Radio label="Option 2" />
        <Radio label="Option 3" />
      </RadioGroup>
    </Field>
  ),
};

function Examples() {
  return (
    <Group key="examples" title="Field · around each control, as Fluent's ComponentExamples story has them">
      {Object.entries(EXAMPLES).map(([control, field]) => {
        const name = `field/component-examples/${control}`;
        return (
          <Case key={name} name={name} bodyStyle={{ width: 320 }}>
            {React.cloneElement(field, { 'data-case': name })}
          </Case>
        );
      })}
    </Group>
  );
}

function Render() {
  return [...Matrix(), <Examples key="examples" />];
}

function Matrix() {
  return ['vertical', 'horizontal'].flatMap((orientation) =>
    SIZES.map((size) => (
      <Group key={`${orientation}-${size}`} title={`Field · orientation=${orientation} · size=${size}`}>
        {Object.entries(CONTENTS).map(([content, props]) => {
          const name = `field/${orientation}/${size}/${content}`;
          return (
            <Case key={name} name={name} bodyStyle={{ width: orientation === 'vertical' ? 320 : 480 }}>
              <Field data-case={name} label="Field label" orientation={orientation} size={size} {...props}>
                <Input value="Value text" onChange={() => {}} />
              </Field>
            </Case>
          );
        })}
      </Group>
    )),
  );
}

export default {
  id: 'field',
  component: 'Field',
  summary: 'Vertical fields sit in a 320px-wide box and horizontal ones in a 480px-wide box. The control is an `Input` with the value `Value text`.',
  parts: {
    label: '.fui-Field__label',
    required: '.fui-Label__required',
    control: '.fui-Input',
    controlInput: '.fui-Input__input',
    validationMessage: '.fui-Field__validationMessage',
    validationMessageIcon: '.fui-Field__validationMessageIcon',
    hint: '.fui-Field__hint',
  },
  grammar: [
    ['field/component-examples/<control>', 'The fields of Fluent’s ComponentExamples story, one case each, in a 320px box: a medium vertical Field around `input`, `textarea`, `combobox`, `spinbutton`, `checkbox` (a hint and no label: the checkbox has its own), `slider` (value 25), `switch` and `radiogroup` (three radios). The control’s root is the part `control`.'],
    ['field/<orientation>/<size>/<content>', 'orientation ∈ `vertical`, `horizontal`; size ∈ `small`, `medium`, `large`; content ∈ `plain` (label and control), `required`, `hint`, `error`, `warning`, `success`, `none` (a validation message with `validationState="none"`: no icon), `error-hint` (message and hint together), `required-error-hint`'],
  ],
  states: 'None of its own. `error` / `warning` / `success` / `none` are the real `validationState` prop; `required` is the real prop. The Input inside takes `aria-invalid` from Field in the `error` cases.',
  notes: [
    "**Field is a CSS grid whose rows are its children; there is no row gap** (`display: {{field/vertical/medium/plain#style.display}}`, `row-gap: {{field/vertical/medium/plain#style.rowGap}}`). A medium vertical field is {{field/vertical/medium/plain#box.height}}px tall with a label and an Input, {{field/vertical/medium/error#box.height}}px with a validation message, {{field/vertical/medium/error-hint#box.height}}px with a message and a hint. All of the spacing is padding and margin on the label, the message and the hint.",
    "**The label carries the space above the control.** Medium: {{field/vertical/medium/plain#parts.label.style.fontSize|px}}/{{field/vertical/medium/plain#parts.label.style.lineHeight|px}} weight {{field/vertical/medium/plain#parts.label.style.fontWeight}}, padding {{field/vertical/medium/plain#parts.label.style.paddingTop}} top and {{field/vertical/medium/plain#parts.label.style.paddingBottom}} bottom, margin-bottom {{field/vertical/medium/plain#parts.label.style.marginBottom}}. Small: {{field/vertical/small/plain#parts.label.style.fontSize|px}}/{{field/vertical/small/plain#parts.label.style.lineHeight|px}}, padding {{field/vertical/small/plain#parts.label.style.paddingTop}}, margin-bottom {{field/vertical/small/plain#parts.label.style.marginBottom}}. Large: {{field/vertical/large/plain#parts.label.style.fontSize|px}}/{{field/vertical/large/plain#parts.label.style.lineHeight|px}} weight {{field/vertical/large/plain#parts.label.style.fontWeight}}, padding {{field/vertical/large/plain#parts.label.style.paddingTop}}, margin-bottom {{field/vertical/large/plain#parts.label.style.marginBottom}}. A large Field label is semibold and has the larger margin.",
    "**Field does not size the control.** The Input is {{field/vertical/medium/plain#parts.control.box.width}}x{{field/vertical/medium/plain#parts.control.box.height}} at medium, {{field/vertical/small/plain#parts.control.box.width}}x{{field/vertical/small/plain#parts.control.box.height}} at small and {{field/vertical/large/plain#parts.control.box.width}}x{{field/vertical/large/plain#parts.control.box.height}} at large because Field passes its `size` down; the control stretches to the field's width.",
    "**The validation icon hangs in the message's own left padding.** The message is {{field/vertical/medium/error#parts.validationMessage.style.fontSize|px}}/{{field/vertical/medium/error#parts.validationMessage.style.lineHeight|px}}, margin-top {{field/vertical/medium/error#parts.validationMessage.style.marginTop}}, padding-left {{field/vertical/medium/error#parts.validationMessage.style.paddingLeft}}; the icon is {{field/vertical/medium/error#parts.validationMessageIcon.box.width}}x{{field/vertical/medium/error#parts.validationMessageIcon.box.height}} with margin-left {{field/vertical/medium/error#parts.validationMessageIcon.style.marginLeft}} and margin-right {{field/vertical/medium/error#parts.validationMessageIcon.style.marginRight}}, so the icon starts at x={{field/vertical/medium/error#parts.validationMessageIcon.box.x}} and wrapped lines of the message align with the first line's text. `validationState=\"none\"` has no icon and padding-left {{field/vertical/medium/none#parts.validationMessage.style.paddingLeft}}.",
    "**Only `error` colours the message text.** Error text is `{{field/vertical/medium/error#parts.validationMessage.style.color}}` with a `{{field/vertical/medium/error#parts.validationMessageIcon.style.color}}` icon. Warning and success text stay neutral (`{{field/vertical/medium/warning#parts.validationMessage.style.color}}`, `{{field/vertical/medium/success#parts.validationMessage.style.color}}`) and only their icons are coloured: `{{field/vertical/medium/warning#parts.validationMessageIcon.style.color}}` and `{{field/vertical/medium/success#parts.validationMessageIcon.style.color}}`.",
    "**`error` turns the whole Input border red, including the darker bottom edge**: `{{field/vertical/medium/error#parts.control.style.borderTopColor}}` top and `{{field/vertical/medium/error#parts.control.style.borderBottomColor}}` bottom, against `{{field/vertical/medium/plain#parts.control.style.borderTopColor}}` / `{{field/vertical/medium/plain#parts.control.style.borderBottomColor}}` normally. Field draws nothing itself: it sets `aria-invalid` on the control. `warning` and `success` leave the border alone (`{{field/vertical/medium/warning#parts.control.style.borderTopColor}}`).",
    "**The hint is plain small text below everything**: {{field/vertical/medium/hint#parts.hint.style.fontSize|px}}/{{field/vertical/medium/hint#parts.hint.style.lineHeight|px}} in `{{field/vertical/medium/hint#parts.hint.style.color}}`, margin-top {{field/vertical/medium/hint#parts.hint.style.marginTop}}. With a message and a hint the message comes first (y={{field/vertical/medium/error-hint#parts.validationMessage.box.y}}) and the hint second (y={{field/vertical/medium/error-hint#parts.hint.box.y}}).",
    "**Horizontal is a two-column grid at 33% / 67%, not a flex row**: `grid-template-columns: {{field/horizontal/medium/plain#style.gridTemplateColumns}}` in the {{field/horizontal/medium/plain#box.width}}px box. The label gets padding {{field/horizontal/medium/plain#parts.label.style.paddingTop}} top and bottom (so its text lines up with the Input's text) and margin-right {{field/horizontal/medium/plain#parts.label.style.marginRight}}; the message and the hint sit under the control in the second column (the message starts at x={{field/horizontal/medium/error#parts.validationMessage.box.x}}).",
    "**In high contrast the red is gone.** The error message is `{{high-contrast:field/vertical/medium/error#parts.validationMessage.style.color}}` and the Input border `{{high-contrast:field/vertical/medium/error#parts.control.style.borderTopColor}}`; only the icon shape tells error from success.",
  ],
  Render,
};
