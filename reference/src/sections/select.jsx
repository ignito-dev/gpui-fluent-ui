import * as React from 'react';
import { Select } from '@fluentui/react-components';
import { Case, CoreCase, Group } from '../shell.jsx';
import { backdropFor } from '../backdrop.js';

/* Select: Fluent's frame around the browser's own <select>.
 *
 * Composed as Fluent's stories compose it: three options, Red, Green and
 * Blue, and the value chosen among them. The root is a `<span>` with
 * `display: flex`; the bordered element is the `<select>` inside it, which
 * grows to fill it; the chevron is a `<span>` placed over the select's right
 * end. The root carries the focus underline as its `::after`.
 *
 * The open list is the browser's, drawn outside the page, so only the closed
 * control has cases. In the Appearance story each select fills a column at
 * most 400px wide; here each is the block of a 250px-wide box, the least
 * width Fluent gives a Dropdown, so one can be laid beside the other. The
 * `fit` cases are in a box that shrinks to them instead, so the select is as
 * wide as the browser lays it out by itself: as wide as its widest option. */

const APPEARANCES = ['outline', 'underline', 'filled-darker', 'filled-lighter'];
const SIZES = ['small', 'medium', 'large'];
const STATES = ['rest', 'hover', 'pressed', 'focus', 'disabled'];
const WIDTH = 250;

const OPTIONS = ['Red', 'Green', 'Blue'];

/**
 * The attributes that put the control in a state. Hover and press belong to
 * the `<select>`, which owns every rule but the underline. A press focuses
 * the select, as a real one does, so it is pressed and focused at once, and
 * the root shows the underline for it. The invalid strokes stand down under
 * `:focus-within` of the select itself, so focus forces that on it too.
 */
function force(state) {
  switch (state) {
    case 'hover':
      return { root: {}, select: { 'data-force-pseudo': 'hover' } };
    case 'pressed':
      return {
        root: { 'data-force-pseudo': 'focus-within', 'data-case-pad': '2' },
        select: { 'data-force-pseudo': 'hover active focus focus-within' },
      };
    case 'focus':
      return {
        root: { 'data-force-pseudo': 'focus-within', 'data-case-pad': '2' },
        select: { 'data-force-pseudo': 'focus focus-visible focus-within', 'data-force-attr': 'data-fui-focus-visible' },
      };
    default:
      return { root: {}, select: {} };
  }
}

function Control({ name, state, content, appearance, size, value = 'Green' }) {
  const f = force(state);
  const backdrop = backdropFor(appearance);
  return (
    <Select
      root={{ 'data-case': name, ...f.root, ...backdrop.root }}
      select={f.select}
      appearance={appearance}
      size={size}
      value={value}
      onChange={() => {}}
      disabled={state === 'disabled'}
      aria-invalid={content === 'invalid' ? true : undefined}
      aria-label="Colour"
    >
      {OPTIONS.map((option) => <option key={option}>{option}</option>)}
    </Select>
  );
}

function Boxed(props) {
  const backdrop = backdropFor(props.appearance);
  return (
    <CoreCase name={props.name} bodyStyle={{ width: WIDTH, ...backdrop.body }}>
      <Control {...props} />
    </CoreCase>
  );
}

function Render() {
  return (
    <>
      {APPEARANCES.map((appearance) => (
        <Group key={appearance} title={`Select · appearance=${appearance} · with value`}>
          {SIZES.flatMap((size) =>
            STATES.map((state) => {
              const name = `select/${appearance}/${size}/value/${state}`;
              return <Boxed key={name} {...{ name, state, appearance, size }} content="value" />;
            }),
          )}
        </Group>
      ))}
      <Group title="Select · validation error (aria-invalid) · size=medium">
        {APPEARANCES.flatMap((appearance) =>
          STATES.filter((s) => s !== 'pressed').map((state) => {
            const name = `select/${appearance}/medium/invalid/${state}`;
            return <Boxed key={name} {...{ name, state, appearance }} size="medium" content="invalid" />;
          }),
        )}
      </Group>
      <Group title="Select · at its own width, Red chosen (outline)">
        {SIZES.map((size) => {
          const name = `select/outline/${size}/fit/rest`;
          return (
            <Case key={name} name={name}>
              <Control {...{ name, size }} state="rest" content="fit" appearance="outline" value="Red" />
            </Case>
          );
        })}
      </Group>
    </>
  );
}

const c = (appearance, size, state, content = 'value') => `select/${appearance}/${size}/${content}/${state}`;
const rest = c('outline', 'medium', 'rest');

export default {
  id: 'select',
  component: 'Select',
  fitViewport: true,
  summary: `Every select holds the options Red, Green and Blue, as Fluent's stories do, with Green chosen. A case is the root \`<span>\` as the block of a ${WIDTH}px-wide box, except \`fit\`, which is in a box that shrinks to it and has Red chosen. The browser's open list is drawn outside the page and has no case.`,
  parts: {
    select: '.fui-Select__select',
    icon: '.fui-Select__icon',
  },
  grammar: [
    ['select/<appearance>/<size>/<content>/<state>', `The closed control. appearance ∈ \`outline\`, \`underline\`, \`filled-darker\`, \`filled-lighter\`; size ∈ \`small\`, \`medium\`, \`large\`; content ∈ \`value\` (Green chosen), \`invalid\` (\`aria-invalid\`, Green chosen), \`fit\` (Red chosen, at the width the browser gives it); state ∈ \`rest\`, \`hover\`, \`pressed\`, \`focus\`, \`disabled\`. \`invalid\` exists at \`medium\` only and has no \`pressed\`; \`fit\` exists at \`outline\` in \`rest\` only`],
  ],
  states: '`hover` forces `:hover` on the `<select>`; `pressed` forces `:hover:active:focus:focus-within` on the select and `:focus-within` on the root, because a press focuses the select; `focus` forces `:focus:focus-visible:focus-within` on the select and `:focus-within` on the root; `disabled` is the real prop.',
  fidelity: [
    { rest, hover: c('outline', 'medium', 'hover'), pressed: c('outline', 'medium', 'pressed'), focus: c('outline', 'medium', 'focus'), target: '.fui-Select__select', focusTarget: '.fui-Select__select' },
    { rest: c('filled-darker', 'large', 'rest'), hover: c('filled-darker', 'large', 'hover'), focus: c('filled-darker', 'large', 'focus'), target: '.fui-Select__select', focusTarget: '.fui-Select__select' },
  ],
  notes: [
    `**The frame is the \`<select>\`, not the root.** The root is a flex \`<span>\` with no border of its own; the select inside it is {{${rest}#parts.select.box.width}}x{{${rest}#parts.select.box.height}} with a {{${rest}#parts.select.style.borderTopWidth}} border \`{{${rest}#parts.select.style.borderTopColor}}\` and a darker \`{{${rest}#parts.select.style.borderBottomColor}}\` bottom, radius {{${rest}#parts.select.style.borderTopLeftRadius}}, fill \`{{${rest}#parts.select.style.backgroundColor}}\`. There is no least width: unlike a Dropdown, a select is as wide as its box allows.`,
    `**The text starts after padding of {{${rest}#parts.select.style.paddingLeft}} and the chevron is placed from the root's right edge.** The padding on the right, {{${rest}#parts.select.style.paddingRight}}, keeps the text off the chevron, which is {{${rest}#parts.icon.box.width}}x{{${rest}#parts.icon.box.height}} at x={{${rest}#parts.icon.box.x}}, in \`{{${rest}#parts.icon.style.color}}\` (the accessible stroke colour, not a foreground). Small: {{${c('outline', 'small', 'rest')}#parts.select.box.height}}px tall at {{${c('outline', 'small', 'rest')}#parts.select.style.fontSize}}/{{${c('outline', 'small', 'rest')}#parts.select.style.lineHeight}}, padding {{${c('outline', 'small', 'rest')}#parts.select.style.paddingLeft}} and {{${c('outline', 'small', 'rest')}#parts.select.style.paddingRight}}, chevron {{${c('outline', 'small', 'rest')}#parts.icon.box.width}}px at x={{${c('outline', 'small', 'rest')}#parts.icon.box.x}}. Large: {{${c('outline', 'large', 'rest')}#parts.select.box.height}}px at {{${c('outline', 'large', 'rest')}#parts.select.style.fontSize}}/{{${c('outline', 'large', 'rest')}#parts.select.style.lineHeight}}, padding {{${c('outline', 'large', 'rest')}#parts.select.style.paddingLeft}} and {{${c('outline', 'large', 'rest')}#parts.select.style.paddingRight}}, chevron {{${c('outline', 'large', 'rest')}#parts.icon.box.width}}px at x={{${c('outline', 'large', 'rest')}#parts.icon.box.x}}.`,
    `**Only the top and sides darken under the pointer.** Hovered, the outline select's sides are \`{{${c('outline', 'medium', 'hover')}#parts.select.style.borderTopColor}}\` and its bottom stays \`{{${c('outline', 'medium', 'hover')}#parts.select.style.borderBottomColor}}\`; pressed, \`{{${c('outline', 'medium', 'pressed')}#parts.select.style.borderTopColor}}\` over \`{{${c('outline', 'medium', 'pressed')}#parts.select.style.borderBottomColor}}\`. Focus changes no stroke: focused, the sides are \`{{${c('outline', 'medium', 'focus')}#parts.select.style.borderTopColor}}\`.`,
    `**Every appearance has a border on all four sides**, transparent where it is not drawn, so \`underline\` is as tall as the others ({{${c('underline', 'medium', 'rest')}#parts.select.box.height}}px), its text as far in, with only its bottom \`{{${c('underline', 'medium', 'rest')}#parts.select.style.borderBottomColor}}\` and radius {{${c('underline', 'medium', 'rest')}#parts.select.style.borderTopLeftRadius}}. The filled selects' strokes are \`{{${c('filled-darker', 'medium', 'rest')}#parts.select.style.borderTopColor}}\`, in high contrast too (\`{{high-contrast:${c('filled-darker', 'medium', 'rest')}#parts.select.style.borderTopColor}}\`): a Dropdown's are the transparent stroke token, which high contrast draws.`,
    `**Focus is an underline that is a gradient, not a border**: the root's \`::after\`, {{${rest}#after.height}} tall with radius {{${rest}#after.borderBottomLeftRadius}} at the bottom, whose lower half is \`{{${c('outline', 'medium', 'focus')}#after.backgroundImage}}\`; \`transform: {{${rest}#after.transform}}\` at rest and \`{{${c('outline', 'medium', 'focus')}#after.transform}}\` focused or pressed. It does not darken while pressed.`,
    `**Invalid** is a \`{{${c('outline', 'medium', 'rest', 'invalid')}#parts.select.style.borderTopColor}}\` border on all four sides (the bottom only, for \`underline\`: \`{{${c('underline', 'medium', 'rest', 'invalid')}#parts.select.style.borderTopColor}}\` on the others) until the select has focus: focused, its strokes are its appearance's own. A disabled select is not drawn invalid. **Disabled**: border \`{{${c('outline', 'medium', 'disabled')}#parts.select.style.borderTopColor}}\` (\`underline\`: sides \`{{${c('underline', 'medium', 'disabled')}#parts.select.style.borderTopColor}}\`), fill \`{{${c('outline', 'medium', 'disabled')}#parts.select.style.backgroundColor}}\`, text \`{{${c('outline', 'medium', 'disabled')}#parts.select.style.color}}\` and chevron \`{{${c('outline', 'medium', 'disabled')}#parts.icon.style.color}}\`.`,
    `**At its own width a select is as wide as its widest option**, whichever is chosen: with Red chosen it is {{select/outline/medium/fit/rest#box.width}}px at medium, Green's width and the padding on both sides; {{select/outline/small/fit/rest#box.width}}px at small and {{select/outline/large/fit/rest#box.width}}px at large.`,
  ],
  Render,
};
