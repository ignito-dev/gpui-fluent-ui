import * as React from 'react';
import {
  Toolbar, ToolbarButton, ToolbarToggleButton, ToolbarRadioButton, ToolbarRadioGroup, ToolbarGroup, ToolbarDivider,
} from '@fluentui/react-components';
// The 24px drawings, as Fluent's Toolbar stories pass them: a ToolbarButton's
// icon slot is 20px, so each is scaled into it.
import { Save24Regular, TextBold24Regular, TextAlignLeft24Regular, TextAlignCenter24Regular } from '@fluentui/react-icons';
// The VerticalButton and FarGroup stories pass the unsized glyphs, which are
// the 20px drawings.
import { FontIncreaseRegular, FontDecreaseRegular, TextFontRegular } from '@fluentui/react-icons';
import { CoreCase as Case, Group } from '../shell.jsx';
import { STATES, forceFor } from '../force.js';

const KINDS = ['button', 'toggle-unchecked', 'toggle-checked', 'radio-unchecked', 'radio-checked'];
const APPEARANCES = ['primary', 'subtle', 'transparent'];

/** Fluent's VerticalButton story: three buttons with the label under the
 * glyph. `state` is put on the second, the subtle Decrease. */
function VerticalButtons({ name, size, state }) {
  const props = { disabled: state === 'disabled', ...forceFor('self', state).root };
  return (
    <Toolbar data-case={name} data-case-pad="4" aria-label="Font size" size={size}>
      <ToolbarButton data-part="increase" vertical appearance="primary" icon={<FontIncreaseRegular />}>Increase</ToolbarButton>
      <ToolbarButton data-part="decrease" vertical icon={{ children: <FontDecreaseRegular />, 'data-part': 'icon' }} {...props}>Decrease</ToolbarButton>
      <ToolbarButton data-part="reset" vertical icon={<TextFontRegular />}>Reset</ToolbarButton>
    </Toolbar>
  );
}

/** Fluent's FarGroup story: two groups, the toolbar's items spread between
 * them by `justify-content: space-between`, in a toolbar 480px wide. */
function FarGroup({ name, size }) {
  const buttons = (prefix) => [
    <ToolbarButton key={`${prefix}-increase`} aria-label="Increase font size" appearance="primary" icon={<FontIncreaseRegular />}
      {...(prefix === 'far' ? { 'data-part': 'farFirst' } : {})} />,
    <ToolbarButton key={`${prefix}-decrease`} aria-label="Decrease font size" icon={<FontDecreaseRegular />} />,
    <ToolbarButton key={`${prefix}-reset`} aria-label="Reset font size" icon={<TextFontRegular />}
      {...(prefix === 'far' ? { 'data-part': 'farLast' } : {})} />,
  ];
  return (
    <Toolbar data-case={name} data-case-pad="4" aria-label="Font size" size={size}
      style={{ width: 480, justifyContent: 'space-between' }}>
      <ToolbarGroup data-part="startGroup" role="presentation">
        {buttons('start')}
        <ToolbarDivider data-part="divider" />
        {buttons('middle')}
      </ToolbarGroup>
      <ToolbarGroup data-part="farGroup" role="presentation">
        {buttons('far')}
      </ToolbarGroup>
    </Toolbar>
  );
}

function Render() {
  const kinds = ['horizontal', 'vertical'].map((direction) => (
    <Group key={direction} title={`Toolbar · ${direction}`}>
      {['small', 'medium', 'large'].flatMap((size) => APPEARANCES.flatMap((appearance) => KINDS.flatMap((kind) =>
        STATES.map((state) => {
          const name = `toolbar/${direction}/${size}/${appearance}/${kind}/${state}`;
          const props = { appearance, disabled: state === 'disabled', ...forceFor('self', state).root };
          return (
            <Case key={name} name={name}>
              <Toolbar data-case={name} data-case-pad="4" aria-label="Editing" vertical={direction === 'vertical'} size={size}
                checkedValues={{
                  bold: kind === 'toggle-checked' ? ['bold'] : [],
                  alignment: [kind === 'radio-checked' ? 'center' : 'left'],
                }}>
                <ToolbarGroup data-part="group">
                  <ToolbarButton data-part="save" icon={{ children: <Save24Regular />, 'data-part': 'icon' }}
                    {...(kind === 'button' ? props : {})}>Save</ToolbarButton>
                  <ToolbarToggleButton data-part="bold" name="bold" value="bold" aria-label="Bold"
                    icon={<TextBold24Regular />} {...(kind.startsWith('toggle') ? props : {})} />
                </ToolbarGroup>
                <ToolbarDivider data-part="divider" />
                <ToolbarRadioGroup data-part="radioGroup">
                  <ToolbarRadioButton data-part="left" name="alignment" value="left" aria-label="Align left" icon={<TextAlignLeft24Regular />} />
                  <ToolbarRadioButton data-part="center" name="alignment" value="center" aria-label="Align centre"
                    icon={<TextAlignCenter24Regular />} {...(kind.startsWith('radio') ? props : {})} />
                </ToolbarRadioGroup>
              </Toolbar>
            </Case>
          );
        }),
      )))}
    </Group>
  ));
  return (
    <>
      {kinds}
      <Group title="Toolbar · vertical buttons: the label under the glyph">
        {['small', 'medium', 'large'].flatMap((size) => (size === 'medium' ? STATES : ['rest']).map((state) => {
          const name = `toolbar/vertical-button/${size}/${state}`;
          return <Case key={name} name={name}><VerticalButtons name={name} size={size} state={state} /></Case>;
        }))}
      </Group>
      <Group title="Toolbar · a far group">
        {['small', 'medium', 'large'].map((size) => {
          const name = `toolbar/far-group/${size}/rest`;
          return <Case key={name} name={name}><FarGroup name={name} size={size} /></Case>;
        })}
      </Group>
    </>
  );
}

const sample = 'toolbar/horizontal/medium/subtle/button';
export default {
  id: 'toolbar',
  component: 'Toolbar',
  parts: { dividerLine: '.fui-Divider::before' },
  grammar: [['toolbar/<orientation>/<size>/<appearance>/<control>/<state>',
    'Horizontal or vertical toolbar. Small, medium or large. Primary, subtle or transparent appearance on the target. The target is the Save button, Bold toggle, or Centre radio button. Both checked states are captured for toggle and radio.'],
  ['toolbar/vertical-button/<size>/<state>',
    'Fluent\'s VerticalButton story: a toolbar of three `vertical` buttons (parts `increase`, primary; `decrease`, subtle, with its glyph as part `icon`; `reset`). The state is on Decrease: all five at medium, rest at small and large'],
  ['toolbar/far-group/<size>/rest',
    'Fluent\'s FarGroup story: a toolbar 480px wide with `justify-content: space-between` and two groups (parts `startGroup`, `farGroup`), icon-only buttons, a divider in the first group; `farFirst` and `farLast` are the first and last buttons of the far group']],
  states: 'Toolbar owns checkedValues. The target button owns the hover, pressed, keyboard focus and real disabled states.',
  fidelity: [{ rest: sample + '/rest', hover: sample + '/hover', pressed: sample + '/pressed', focus: sample + '/focus', target: '[data-part=save]' }],
  notes: [
    "**Toolbar size and button kind interact.** In the small horizontal toolbar the icon-only Bold toggle is {{toolbar/horizontal/small/subtle/button/rest#parts.bold.box.height}}px tall and the labelled Save control is {{toolbar/horizontal/small/subtle/button/rest#parts.save.box.height}}px tall. At medium, the icon control grows to {{toolbar/horizontal/medium/subtle/button/rest#parts.bold.box.height}}px.",
    "**Primary differs between controls.** The primary Save button fills with `{{toolbar/horizontal/medium/primary/button/rest#parts.save.style.backgroundColor}}`. The checked primary Bold slot fills with `{{toolbar/horizontal/medium/primary/toggle-checked/rest#parts.bold.style.backgroundColor}}`, which is also the checked subtle Bold fill `{{toolbar/horizontal/medium/subtle/toggle-checked/rest#parts.bold.style.backgroundColor}}`.",
    "**A vertical button is a column with a 24px glyph.** At medium it is {{toolbar/vertical-button/medium/rest#parts.decrease.box.width}}x{{toolbar/vertical-button/medium/rest#parts.decrease.box.height}}, the glyph box {{toolbar/vertical-button/medium/rest#parts.icon.box.width}}x{{toolbar/vertical-button/medium/rest#parts.icon.box.height}} at ({{toolbar/vertical-button/medium/rest#parts.icon.box.x}}, {{toolbar/vertical-button/medium/rest#parts.icon.box.y}}) inside the toolbar, with font size {{toolbar/vertical-button/medium/rest#parts.icon.style.fontSize}} and no margin.",
    "**A far group is the toolbar's own spacing.** Fluent has no prop for it: the story spreads two groups with `justify-content: space-between`, which puts the far group's last button at the toolbar's end padding (x={{toolbar/far-group/medium/rest#parts.farLast.box.x}} in a {{toolbar/far-group/medium/rest#box.width}}px toolbar).",
    "**The focus stroke is inset.** On the subtle Save button the computed shadow is `{{toolbar/horizontal/medium/subtle/button/focus#parts.save.style.boxShadow}}`. Changing orientation switches the toolbar from `{{toolbar/horizontal/medium/subtle/button/rest#style.flexDirection}}` to `{{toolbar/vertical/medium/subtle/button/rest#style.flexDirection}}`.",
  ],
  Render,
};
