import * as React from 'react';
import { Field, InfoLabel, Input } from '@fluentui/react-components';
import { Case, CoreCase, Group, Stage } from '../shell.jsx';
import { forceFor } from '../force.js';

/* InfoLabel: a Label followed by an info button that opens a small popover.
 *
 * Composed as Fluent's stories compose it. In its Size story each InfoLabel
 * is an item of a flex container, and in its InField story it is the label
 * of a Field, an item of the field's grid: either way the root `<span>` is a
 * block of one line. The case boxes here are flex containers for that
 * reason. The states of the button are forced on the button; the popover is
 * opened with its real `open` prop. */

const SIZES = ['small', 'medium', 'large'];
const CONTENTS = ['plain', 'required'];
const STATES = ['rest', 'hover', 'pressed', 'focus', 'open'];
const SURFACES = ['short', 'long'];
const ORIENTATIONS = [['vertical', SIZES], ['horizontal', ['medium']]];

const LABEL = 'Paper size';
const INFO = {
  short: 'Used for every page.',
  // Longer than the surface's maximum width, so it wraps.
  long: 'Used for every page of the document and for each page that is added to it later.',
};

/** The label and its button, the button in one state. */
function Labelled({ name, size, content, state }) {
  // The button is the interactive element; the case element is the root.
  const { 'data-case-pad': ringPad, ...forced } = forceFor('self', state).root;
  const label = (
    <InfoLabel
      size={size}
      required={content === 'required'}
      info={INFO.short}
      // The button stands 2px proud of the root's line above and below, and
      // its focus ring 2px further.
      root={{ 'data-case': name, 'data-case-pad': ringPad || '2' }}
      infoButton={{ ...forced, ...(state === 'open' ? { popover: { open: true } } : {}) }}
    >
      {LABEL}
    </InfoLabel>
  );
  if (state !== 'open') return <Case name={name}>{label}</Case>;
  // Room above for the surface, which is not part of this case.
  return <Stage name={name} width={260} height={96} align="flex-end">{label}</Stage>;
}

/** The open surface. The label and its button are parts outside it. */
function Surface({ name, size, text }) {
  return (
    <Stage name={name} width={420} height={size === 'large' ? 176 : 150} padding={24} align="flex-end">
      <InfoLabel
        size={size}
        info={{ children: INFO[text], 'data-case': name, 'data-case-pad': '24' }}
        infoButton={{ popover: { open: true }, 'data-part-of': name, 'data-part': 'trigger' }}
        data-part-of={name}
        data-part="label"
      >
        {LABEL}
      </InfoLabel>
    </Stage>
  );
}

function Render() {
  return [
    ...SIZES.map((size) => (
      <Group key={size} title={`InfoLabel · size=${size}`}>
        {CONTENTS.flatMap((content) =>
          STATES.map((state) => {
            const name = `infolabel/${size}/${content}/${state}`;
            return <Labelled key={name} {...{ name, size, content, state }} />;
          }),
        )}
        {SURFACES.map((text) => {
          const name = `infolabel/${size}/surface/${text}`;
          return <Surface key={name} {...{ name, size, text }} />;
        })}
      </Group>
    )),
    <Group key="field" title="InfoLabel · in a Field">
      {ORIENTATIONS.flatMap(([orientation, sizes]) =>
        sizes.flatMap((size) =>
          CONTENTS.map((content) => {
            const name = `infolabel/field/${orientation}/${size}/${content}`;
            return (
              // Block flow, as the Field section has it: the field fills its box.
              <CoreCase key={name} name={name} bodyStyle={{ width: orientation === 'vertical' ? 320 : 480 }}>
                <Field
                  data-case={name}
                  orientation={orientation}
                  size={size}
                  required={content === 'required'}
                  label={{ children: (_, props) => <InfoLabel {...props} info={INFO.short}>{LABEL}</InfoLabel> }}
                >
                  <Input value="A4" onChange={() => {}} />
                </Field>
              </CoreCase>
            );
          }),
        ),
      )}
    </Group>,
  ];
}

const sample = 'infolabel/medium/plain';
export default {
  id: 'infolabel',
  component: 'InfoLabel',
  fitViewport: true,
  summary: 'Every label reads `Paper size`. A label case is the root `<span>` as an item of a flex container, as in Fluent\'s Size story; its PNG keeps 2px around the root (6px for `focus`), because the button is taller than the root\'s line. A surface case is the open `PopoverSurface`; its PNG is the union of the surface, the button and the label, padded by 24px for the shadow. A field case is a `Field` in a 320px-wide box (480px when horizontal) around an `Input` with the value `A4`.',
  parts: {
    label: '.fui-InfoLabel__label',
    required: '.fui-Label__required',
    infoButton: '.fui-InfoButton',
    // Both glyphs are in the button; the one not shown is `display: none`
    // and is not recorded.
    iconRegular: '.fui-InfoButton > .fui-Icon-regular',
    iconFilled: '.fui-InfoButton > .fui-Icon-filled',
    focusRing: '.fui-InfoButton::after',
    surface: ':scope > .fui-PopoverSurface',
    arrow: ':scope.fui-PopoverSurface > div',
    arrowShape: ':scope.fui-PopoverSurface > div::before',
    infoLabel: ':scope .fui-InfoLabel',
    control: '.fui-Input',
  },
  grammar: [
    ['infolabel/<size>/<content>/<state>', 'size ∈ `small`, `medium`, `large`; content ∈ `plain`, `required` (the asterisk, before the button); state ∈ `rest`, `hover`, `pressed`, `focus`, `open`, all of the info button. The case element is the InfoLabel\'s root; parts `label`, `required`, `infoButton`, and whichever of `iconRegular` and `iconFilled` is shown. In `open` the popover is open and part `surface` is its box, which the PNG does not hold'],
    ['infolabel/<size>/surface/<text>', 'the open popover of a plain label. text ∈ `short` (one line), `long` (wraps at the maximum width). The case element is the `PopoverSurface`; parts `arrow` and `arrowShape`, and outside it `trigger` (the info button) and `label`, with `box.x` / `box.y` giving their offset from the surface\'s top-left corner'],
    ['infolabel/field/<orientation>/<size>/<content>', 'a `Field` whose label is an InfoLabel, as in Fluent\'s InField story. orientation ∈ `vertical` (every size), `horizontal` (`medium` only); content ∈ `plain`, `required`. The case element is the Field; part `infoLabel` is the InfoLabel\'s root, which carries the field label\'s padding and margin, and `control` the Input'],
  ],
  states: '`rest`, `hover`, `pressed` and `focus` are forced on the info button: `:hover`, `:hover:active`, and the `data-fui-focus-visible` attribute react-tabster sets on keyboard focus. `open` is the popover\'s real `open` prop, at rest. A Label has no states of its own.',
  fidelity: [
    { rest: sample + '/rest', hover: sample + '/hover', pressed: sample + '/pressed', target: '.fui-InfoButton' },
    // A press released opens the popover, so focus is verified on a label
    // nothing has been pressed on.
    { rest: 'infolabel/medium/required/rest', focus: 'infolabel/medium/required/focus', focusTarget: '.fui-InfoButton' },
  ],
  notes: [
    "**The root is a line of the text around it, so a small InfoLabel is {{infolabel/small/plain/rest#box.height}}px tall, not 16.** The root `<span>` has no font of its own: its line is the page's {{infolabel/small/plain/rest#style.fontSize|px}}/{{infolabel/small/plain/rest#style.lineHeight|px}}, and the label ({{infolabel/small/plain/rest#parts.label.style.fontSize|px}}/{{infolabel/small/plain/rest#parts.label.style.lineHeight|px}} at small) and the button are set at its top (`vertical-align: top`). Medium is {{infolabel/medium/plain/rest#box.height}}px and large {{infolabel/large/plain/rest#box.height}}px, the label's own line.",
    "**The button is taller than the line and hangs out of it.** It is {{infolabel/medium/plain/rest#parts.infoButton.box.width}}x{{infolabel/medium/plain/rest#parts.infoButton.box.height}} at medium (padding {{infolabel/medium/plain/rest#parts.infoButton.style.paddingTop}} round a {{infolabel/medium/plain/rest#parts.iconRegular.box.width}}px glyph) with margin {{infolabel/medium/plain/rest#parts.infoButton.style.marginTop}} above and below, so it starts at y={{infolabel/medium/plain/rest#parts.infoButton.box.y}} and the line stays {{infolabel/medium/plain/rest#box.height}}px. Small: {{infolabel/small/plain/rest#parts.infoButton.box.width}}x{{infolabel/small/plain/rest#parts.infoButton.box.height}} round a {{infolabel/small/plain/rest#parts.iconRegular.box.width}}px glyph, margin {{infolabel/small/plain/rest#parts.infoButton.style.marginTop}}. Large: {{infolabel/large/plain/rest#parts.infoButton.box.width}}x{{infolabel/large/plain/rest#parts.infoButton.box.height}} round a {{infolabel/large/plain/rest#parts.iconRegular.box.width}}px glyph, padding {{infolabel/large/plain/rest#parts.infoButton.style.paddingTop}} and margin {{infolabel/large/plain/rest#parts.infoButton.style.marginTop}}. Each size has a glyph of its own drawing (Info 12, 16 and 20).",
    "**There is no gap between the label and the button.** The button starts where the label ends (x={{infolabel/medium/plain/rest#parts.infoButton.box.x}} after a {{infolabel/medium/plain/rest#parts.label.box.width}}px label); the space seen is the button's own padding. The required asterisk is the Label's and comes before the button: the label is {{infolabel/medium/required/rest#parts.label.box.width}}px with it.",
    "**Hover swaps the glyph, not only its colour.** The button holds a regular and a filled glyph and shows one: regular at rest and in focus (part `iconRegular`), filled in hover, pressed and while its popover is open (part `iconFilled`). The colour is `{{infolabel/medium/plain/rest#parts.infoButton.style.color}}` at rest, `{{infolabel/medium/plain/hover#parts.infoButton.style.color}}` in hover, `{{infolabel/medium/plain/pressed#parts.infoButton.style.color}}` pressed and `{{infolabel/medium/plain/open#parts.infoButton.style.color}}` open. The background is `{{infolabel/medium/plain/hover#parts.infoButton.style.backgroundColor}}` in every state: only the glyph changes (but see high contrast, below).",
    "**The focus ring is outside the button.** An `::after` of {{infolabel/medium/plain/focus#parts.focusRing.box.width}}x{{infolabel/medium/plain/focus#parts.focusRing.box.height}} round the {{infolabel/medium/plain/focus#parts.infoButton.box.width}}px button, a {{infolabel/medium/plain/focus#parts.focusRing.style.borderTopWidth}} border in `{{infolabel/medium/plain/focus#parts.focusRing.style.borderTopColor}}` with radius {{infolabel/medium/plain/focus#parts.focusRing.style.borderTopLeftRadius}}. The glyph stays regular and `{{infolabel/medium/plain/focus#parts.infoButton.style.color}}`.",
    "**The surface is a small Popover for a small or medium label and a medium one for a large label**, with an arrow. Small and medium: padding {{infolabel/medium/surface/short#style.paddingTop}}, text {{infolabel/medium/surface/short#style.fontSize|px}}/{{infolabel/medium/surface/short#style.lineHeight|px}}, a 6px arrow (its box is {{infolabel/medium/surface/short#parts.arrow.box.width}}px). Large: padding {{infolabel/large/surface/short#style.paddingTop}}, text {{infolabel/large/surface/short#style.fontSize|px}}/{{infolabel/large/surface/short#style.lineHeight|px}}, an 8px arrow ({{infolabel/large/surface/short#parts.arrow.box.width}}px). One line of text gives a surface {{infolabel/medium/surface/short#box.height}}px and {{infolabel/large/surface/short#box.height}}px tall.",
    "**The surface opens above the button and starts near it, with the arrow on the button's centre** (`positioning=\"above-start\"`): it is not centred on the button as a Popover is by default. The arrow's box is at x={{infolabel/medium/surface/short#parts.arrow.box.x}} in the surface (x={{infolabel/large/surface/short#parts.arrow.box.x}} at large): the turned square starts 8px inside the {{infolabel/medium/surface/short#style.borderTopWidth}} border, whatever the surface's width. The button is at x={{infolabel/medium/surface/short#parts.trigger.box.x}}, y={{infolabel/medium/surface/short#parts.trigger.box.y}} under a {{infolabel/medium/surface/short#box.height}}px surface (small: x={{infolabel/small/surface/short#parts.trigger.box.x}}; large: x={{infolabel/large/surface/short#parts.trigger.box.x}}, y={{infolabel/large/surface/short#parts.trigger.box.y}} under {{infolabel/large/surface/short#box.height}}px): the gap is the arrow's height. The browser sets the surface on a whole pixel, so the button's x carries the fraction of the label's width.",
    "**The maximum width is the content's.** `max-width: {{infolabel/medium/surface/long#style.maxWidth}}` with `box-sizing: {{infolabel/medium/surface/long#style.boxSizing}}`, so a surface whose text wraps is {{infolabel/medium/surface/long#box.width}}px wide ({{infolabel/large/surface/long#box.width}}px at large), the padding and the border outside the 264px. The text of `long` is two lines at small and medium ({{infolabel/medium/surface/long#box.height}}px) and three at large ({{infolabel/large/surface/long#box.height}}px).",
    "**In a Field the InfoLabel's root is the field's label**: it takes the label's padding {{infolabel/field/vertical/medium/plain#parts.infoLabel.style.paddingTop}} and margin-bottom {{infolabel/field/vertical/medium/plain#parts.infoLabel.style.marginBottom}} (large: {{infolabel/field/vertical/large/plain#parts.infoLabel.style.paddingTop}} and {{infolabel/field/vertical/large/plain#parts.infoLabel.style.marginBottom}}), and is {{infolabel/field/vertical/medium/plain#parts.infoLabel.box.height}}px tall. At small it is {{infolabel/field/vertical/small/plain#parts.infoLabel.box.height}}px too, 4px more than a plain small label's, because the root's line is {{infolabel/small/plain/rest#box.height}}px: the Input starts at y={{infolabel/field/vertical/small/plain#parts.control.box.y}}. Beside the control (horizontal) the padding is {{infolabel/field/horizontal/medium/plain#parts.infoLabel.style.paddingTop}} and the margin-right {{infolabel/field/horizontal/medium/plain#parts.infoLabel.style.marginRight}}.",
    "**High contrast fills the button.** There the background, transparent in the other themes, is `{{high-contrast:infolabel/medium/plain/hover#parts.infoButton.style.backgroundColor}}` in hover, pressed and open (`{{high-contrast:infolabel/medium/plain/open#parts.infoButton.style.backgroundColor}}`) under a `{{high-contrast:infolabel/medium/plain/hover#parts.infoButton.style.color}}` glyph, and `{{high-contrast:infolabel/medium/plain/rest#parts.infoButton.style.backgroundColor}}` under a `{{high-contrast:infolabel/medium/plain/rest#parts.infoButton.style.color}}` one at rest. The focus ring is `{{high-contrast:infolabel/medium/plain/focus#parts.focusRing.style.borderTopColor}}`, and the surface has a `{{high-contrast:infolabel/medium/surface/short#style.borderTopColor}}` border on `{{high-contrast:infolabel/medium/surface/short#style.backgroundColor}}`.",
  ],
  Render,
};
