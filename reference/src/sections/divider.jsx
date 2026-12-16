import * as React from 'react';
import { Divider } from '@fluentui/react-components';
import { CoreCase as Case, Group } from '../shell.jsx';

/* Divider. Not interactive. The two lines are the root's ::before and ::after. */

const APPEARANCES = ['default', 'subtle', 'brand', 'strong'];
const CONTENTS = ['plain', 'text-center', 'text-start', 'text-end'];

function divider(name, { orientation, appearance, content, inset }) {
  const vertical = orientation === 'vertical';
  const align = content.startsWith('text-') ? content.slice(5) : undefined;
  return (
    <Case key={name} name={name} bodyStyle={vertical ? { height: 96 } : { width: 280 }}>
      {content === 'plain' ? (
        // No children at all: passing `null` would still count as content and
        // Fluent would leave a gap for it.
        <Divider data-case={name} vertical={vertical} appearance={appearance} inset={inset} />
      ) : (
        <Divider data-case={name} vertical={vertical} appearance={appearance} alignContent={align} inset={inset}>
          Text
        </Divider>
      )}
    </Case>
  );
}

function Render() {
  return ['horizontal', 'vertical'].flatMap((orientation) =>
    APPEARANCES.map((appearance) => (
      <Group key={`${orientation}-${appearance}`} title={`Divider · ${orientation} · appearance=${appearance}`}>
        {CONTENTS.flatMap((content) =>
          [false, true].map((inset) => {
            const name = `divider/${orientation}/${appearance}/${content}${inset ? '-inset' : ''}`;
            return divider(name, { orientation, appearance, content, inset });
          }),
        )}
      </Group>
    )),
  );
}

export default {
  id: 'divider',
  component: 'Divider',
  summary: 'Horizontal cases sit in a 280px-wide box and vertical cases in a 96px-tall one, so the line lengths are comparable.',
  parts: { wrapper: '.fui-Divider__wrapper' },
  grammar: [
    ['divider/<orientation>/<appearance>/<content>', 'orientation ∈ `horizontal`, `vertical`; appearance ∈ `default`, `subtle`, `brand`, `strong`; content ∈ `plain` (no children), `text-center`, `text-start`, `text-end` (children with `alignContent`)'],
    ['divider/<orientation>/<appearance>/<content>-inset', 'the same with `inset`'],
  ],
  states: 'None. A Divider is not interactive.',
  notes: [
    "**The line is not the element. It is two pseudo-elements, `::before` and `::after`, each a 1px border, laid out as flex items either side of the text.** Horizontal: `border-top` {{divider/horizontal/default/text-center#before.borderTopWidth}} `{{divider/horizontal/default/text-center#before.borderTopColor}}`, each {{divider/horizontal/default/text-center#before.width}} long in a 280px divider. The root itself has no border and no background.",
    "**With no children there are still two lines, meeting in the middle.** `plain` has a `::before` of {{divider/horizontal/default/plain#before.width}} and an `::after` of {{divider/horizontal/default/plain#after.width}} in a {{divider/horizontal/default/plain#box.width}}px divider, with no margin between them.",
    "**The gap around the text is a margin on each line, not padding and not a flex gap**: the `::before` has margin-right {{divider/horizontal/default/text-center#before.marginRight}} and the `::after` margin-left {{divider/horizontal/default/text-center#after.marginLeft}}; the text wrapper's own padding is {{divider/horizontal/default/text-center#parts.wrapper.style.paddingLeft}}. The text is {{divider/horizontal/default/text-center#style.fontSize|px}}/{{divider/horizontal/default/text-center#style.lineHeight|px}} weight {{divider/horizontal/default/text-center#style.fontWeight}} in `{{divider/horizontal/default/text-center#style.color}}`, so a horizontal divider with text is {{divider/horizontal/default/text-center#box.height}}px tall and a plain one is {{divider/horizontal/default/plain#box.height}}px.",
    "**`alignContent=\"start\"` does not put the text at the edge.** It leaves a short stub of line first: the `::before` shrinks to its minimum width, {{divider/horizontal/default/text-start#before.width}} (`min-width: {{divider/horizontal/default/text-start#before.minWidth}}`), and the text starts at x={{divider/horizontal/default/text-start#parts.wrapper.box.x}}. `end` mirrors it with an `::after` of {{divider/horizontal/default/text-end#after.width}}.",
    "**`inset` is padding when horizontal and margin when vertical.** Horizontal: the root gets {{divider/horizontal/default/plain-inset#style.paddingLeft}} of padding at each end, which shortens each line to {{divider/horizontal/default/plain-inset#before.width}}; the box stays {{divider/horizontal/default/plain-inset#box.width}}px. Vertical: the root gets margin {{divider/vertical/default/plain-inset#style.marginTop}} top and bottom and padding {{divider/vertical/default/plain-inset#style.paddingTop}}.",
    "**A vertical divider has a minimum height, larger when it holds text**: `min-height: {{divider/vertical/default/plain#style.minHeight}}` plain ({{divider/vertical/default/plain#box.width}}x{{divider/vertical/default/plain#box.height}}) and `{{divider/vertical/default/text-center#style.minHeight}}` with text ({{divider/vertical/default/text-center#box.width}}x{{divider/vertical/default/text-center#box.height}}). Its lines are `border-right` {{divider/vertical/default/text-center#before.borderRightWidth}} `{{divider/vertical/default/text-center#before.borderRightColor}}` on the pseudo-elements, each {{divider/vertical/default/text-center#before.height}} tall with a {{divider/vertical/default/text-center#before.marginBottom}} margin towards the text.",
    "**Appearance changes the line and the text colour together.** Line / text: `default` `{{divider/horizontal/default/text-center#before.borderTopColor}}` / `{{divider/horizontal/default/text-center#style.color}}`; `subtle` `{{divider/horizontal/subtle/text-center#before.borderTopColor}}` / `{{divider/horizontal/subtle/text-center#style.color}}`; `brand` `{{divider/horizontal/brand/text-center#before.borderTopColor}}` / `{{divider/horizontal/brand/text-center#style.color}}`; `strong` `{{divider/horizontal/strong/text-center#before.borderTopColor}}` / `{{divider/horizontal/strong/text-center#style.color}}`.",
  ],
  Render,
};
