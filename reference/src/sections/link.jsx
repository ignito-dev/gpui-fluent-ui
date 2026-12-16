import * as React from 'react';
import { Link } from '@fluentui/react-components';
import { CoreCase as Case, Group } from '../shell.jsx';
import { STATES, forceFor } from '../force.js';

/* Link. The case element is the <a> or <button> itself. */

const APPEARANCES = ['default', 'subtle'];
const KINDS = ['standalone', 'inline', 'button'];

function link(name, appearance, kind, state) {
  const f = forceFor('self', state, { ringPad: 4 });
  const props = {
    'data-case': name,
    appearance,
    inline: kind === 'inline',
    disabled: state === 'disabled',
    ...f.root,
  };
  return (
    <Case key={name} name={name}>
      {kind === 'button' ? (
        <Link as="button" {...props}>Link text</Link>
      ) : (
        <Link href="#reference" {...props}>Link text</Link>
      )}
    </Case>
  );
}

function Render() {
  return APPEARANCES.flatMap((appearance) =>
    KINDS.map((kind) => (
      <Group key={`${appearance}-${kind}`} title={`Link · appearance=${appearance} · ${kind}`}>
        {STATES.map((state) => link(`link/${appearance}/${kind}/${state}`, appearance, kind, state))}
      </Group>
    )),
  );
}

export default {
  id: 'link',
  component: 'Link',
  parts: {},
  grammar: [
    ['link/<appearance>/<kind>/<state>', 'appearance ∈ `default`, `subtle`; kind ∈ `standalone` (an `<a href>`), `inline` (an `<a href>` with `inline`, as used inside a sentence), `button` (`as="button"`, no href); state ∈ `rest`, `hover`, `pressed`, `focus`, `disabled`'],
  ],
  states: '`hover` forces `:hover`, `pressed` forces `:hover:active`, `focus` sets `data-fui-focus-visible`, `disabled` is the real prop (which renders `aria-disabled`, and on an `<a>` removes the `href`).',
  fidelity: [
    { rest: 'link/default/standalone/rest', hover: 'link/default/standalone/hover', pressed: 'link/default/standalone/pressed', focus: 'link/default/standalone/focus' },
    { rest: 'link/subtle/inline/rest', hover: 'link/subtle/inline/hover', pressed: 'link/subtle/inline/pressed', focus: 'link/subtle/inline/focus' },
    { rest: 'link/default/button/rest', hover: 'link/default/button/hover', pressed: 'link/default/button/pressed', focus: 'link/default/button/focus' },
  ],
  notes: [
    '**A standalone link is not underlined at rest; an inline one is.** `standalone/rest` has `text-decoration-line: {{link/default/standalone/rest#style.textDecorationLine}}`, `standalone/hover` has `{{link/default/standalone/hover#style.textDecorationLine}}`, and `inline/rest` already has `{{link/default/inline/rest#style.textDecorationLine}}`. The underline is `{{link/default/inline/rest#style.textDecorationThickness}}` thick.',
    '**Keyboard focus is a double underline, not a ring.** The focused link has `text-decoration: {{link/default/standalone/focus#style.textDecorationLine}} {{link/default/standalone/focus#style.textDecorationStyle}}` in `{{link/default/standalone/focus#style.textDecorationColor}}`, with `outline-style: {{link/default/standalone/focus#style.outlineStyle}}` and no box-shadow. Nothing is drawn around the text.',
    '**Colours step through three brand tokens.** `default`: `{{link/default/standalone/rest#style.color}}` → hover `{{link/default/standalone/hover#style.color}}` → pressed `{{link/default/standalone/pressed#style.color}}`. `subtle` is neutral at rest (`{{link/subtle/standalone/rest#style.color}}`) and only its hover/pressed differ: `{{link/subtle/standalone/hover#style.color}}` / `{{link/subtle/standalone/pressed#style.color}}`.',
    '**A disabled link is never underlined, not even inline.** `inline/disabled` has `text-decoration-line: {{link/default/inline/disabled#style.textDecorationLine}}` where `inline/rest` has `{{link/default/inline/rest#style.textDecorationLine}}`. Its cursor is `{{link/default/standalone/disabled#style.cursor}}` and its colour `{{link/default/standalone/disabled#style.color}}` for both appearances (`{{link/subtle/standalone/disabled#style.color}}` for subtle).',
    '**`as="button"` renders a real `<button>` reset to look identical**: no border ({{link/default/button/rest#style.borderTopWidth}}), no padding ({{link/default/button/rest#style.paddingLeft}}), background `{{link/default/button/rest#style.backgroundColor}}`, `font-size: {{link/default/button/rest#style.fontSize}}`, the same {{link/default/button/rest#box.width}}x{{link/default/button/rest#box.height}} box as the anchor ({{link/default/standalone/rest#box.width}}x{{link/default/standalone/rest#box.height}}). It differs in two computed values that do not show: `display: {{link/default/button/rest#style.display}}` against `{{link/default/standalone/rest#style.display}}`, and `line-height: {{link/default/button/rest#style.lineHeight}}` against `{{link/default/standalone/rest#style.lineHeight}}`. A Link inherits its font size from its surroundings; the {{link/default/standalone/rest#style.fontSize}} here is the page\'s body size.',
  ],
  Render,
};
