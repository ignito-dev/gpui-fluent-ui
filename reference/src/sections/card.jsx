import * as React from 'react';
import {
  Card, CardHeader, CardFooter, CardPreview, Button, Checkbox, Text, Caption1, tokens,
} from '@fluentui/react-components';
import { MoreHorizontalRegular, Share16Regular, ArrowReply16Regular } from '@fluentui/react-icons';
import { CoreCase as Case, Group } from '../shell.jsx';
import { STATES, forceFor } from '../force.js';

/* Card, CardHeader, CardPreview, CardFooter. The card's border is its ::after
 * (so that a CardPreview can run underneath it). */

const APPEARANCES = ['filled', 'filled-alternative', 'outline', 'subtle'];
const SIZES = ['small', 'medium', 'large'];
const ORIENTATIONS = ['vertical', 'horizontal'];
const noop = () => {};

const header = (
  <CardHeader
    header={<Text weight="semibold">Card title</Text>}
    description={<Caption1>Description</Caption1>}
  />
);

/**
 * A selectable card shows its focus ring from React state that is set by the
 * hidden checkbox's onFocus handler, not from a selector alone. Fire that
 * handler: the ring's selector is then forced like every other one.
 */
function FocusedSelectable({ children }) {
  const ref = React.useRef(null);
  React.useEffect(() => {
    const box = ref.current?.querySelector('.fui-Card__checkbox');
    box?.dispatchEvent(new FocusEvent('focusin', { bubbles: true }));
  }, []);
  return <div ref={ref} style={{ display: 'contents' }}>{children}</div>;
}

function card(name, { appearance, size, orientation, kind, state }) {
  const selectable = kind.startsWith('selectable');
  const f = state === 'focus' && selectable
    ? { root: { 'data-force-pseudo': 'focus-within', 'data-force-attr': 'data-fui-focus-within', 'data-case-pad': '6' } }
    : forceFor('self', kind === 'static' ? 'rest' : state, { ringPad: 6 });
  const props = {
    'data-case': name,
    appearance,
    size,
    orientation,
    disabled: state === 'disabled',
    style: { width: 240 },
    ...f.root,
  };
  if (kind === 'interactive') props.onClick = noop;
  if (selectable) {
    props.selected = kind.endsWith('-selected');
    props.onSelectionChange = noop;
  }
  // A really focused checkbox matches :focus; it is invisible, but the record
  // should not differ from the real thing.
  if (state === 'focus' && selectable) props.checkbox = { 'data-force-pseudo': 'focus focus-visible', 'data-force-attr': 'data-fui-focus-visible' };
  if (kind.startsWith('selectable-checkbox')) props.floatingAction = <Checkbox checked={kind.endsWith('-selected')} onChange={noop} />;
  const el = <Card {...props}>{header}</Card>;
  return (
    <Case key={name} name={name}>
      {state === 'focus' && selectable ? <FocusedSelectable>{el}</FocusedSelectable> : el}
    </Case>
  );
}

function layoutCard(name, orientation, size) {
  return (
    <Case key={name} name={name}>
      <Card data-case={name} orientation={orientation} size={size} style={orientation === 'vertical' ? { width: 320 } : { width: 520, height: 128 }}>
        <CardPreview
          data-part="preview"
          style={orientation === 'vertical' ? { height: 120, background: tokens.colorNeutralBackground5 } : { width: 128, height: 128, background: tokens.colorNeutralBackground5 }}
          logo={<div data-part="previewLogoContent" style={{ width: 32, height: 32, background: tokens.colorBrandBackground }} />}
        >
          <div style={{ width: '100%', height: '100%' }} />
        </CardPreview>
        <CardHeader
          data-part="header"
          image={<div data-part="headerImageContent" style={{ width: 32, height: 32, background: tokens.colorBrandBackground2 }} />}
          header={<Text weight="semibold">Card title</Text>}
          description={<Caption1>Description</Caption1>}
          action={<Button appearance="transparent" icon={<MoreHorizontalRegular />} aria-label="More" />}
        />
        {orientation === 'vertical' ? <p data-part="body" style={{ margin: 0 }}>Body text of the card.</p> : null}
        <CardFooter data-part="footer" action={<Button appearance="transparent" icon={<MoreHorizontalRegular />} aria-label="More" />}>
          <Button icon={<ArrowReply16Regular />}>Reply</Button>
          <Button icon={<Share16Regular />}>Share</Button>
        </CardFooter>
      </Card>
    </Case>
  );
}

function Render() {
  return (
    <>
      {APPEARANCES.map((appearance) => (
        <Group key={`static-${appearance}`} title={`Card · appearance=${appearance} · static`}>
          {SIZES.flatMap((size) =>
            ORIENTATIONS.map((orientation) =>
              card(`card/${appearance}/${size}/${orientation}/static/rest`, { appearance, size, orientation, kind: 'static', state: 'rest' }),
            ),
          )}
        </Group>
      ))}
      {APPEARANCES.map((appearance) => (
        <Group key={`interactive-${appearance}`} title={`Card · appearance=${appearance} · interactive (onClick) and selectable`}>
          {['interactive', 'selectable-unselected', 'selectable-selected'].flatMap((kind) =>
            STATES.map((state) =>
              card(`card/${appearance}/medium/vertical/${kind}/${state}`, { appearance, size: 'medium', orientation: 'vertical', kind, state }),
            ),
          )}
        </Group>
      ))}
      <Group title="Card · selectable with a visible Checkbox as floatingAction (filled, medium)">
        {['selectable-checkbox-unselected', 'selectable-checkbox-selected'].map((kind) =>
          card(`card/filled/medium/vertical/${kind}/rest`, { appearance: 'filled', size: 'medium', orientation: 'vertical', kind, state: 'rest' }),
        )}
      </Group>
      <Group title="Card · layout of CardPreview, CardHeader, body, CardFooter (filled)">
        {ORIENTATIONS.flatMap((orientation) => SIZES.map((size) => layoutCard(`card/layout/${size}/${orientation}/static/rest`, orientation, size)))}
      </Group>
    </>
  );
}

export default {
  id: 'card',
  component: 'Card',
  summary: 'Every card in the grid is 240px wide and holds one `CardHeader` (title and description). The `layout` cards are 320px wide (vertical) or 520x128 (horizontal) and hold a `CardPreview`, a full `CardHeader`, body text (vertical only) and a `CardFooter`.',
  parts: {
    header: '.fui-CardHeader',
    headerImage: '.fui-CardHeader__image',
    headerText: '.fui-CardHeader__header',
    headerDescription: '.fui-CardHeader__description',
    headerAction: '.fui-CardHeader__action',
    preview: '.fui-CardPreview',
    previewLogo: '.fui-CardPreview__logo',
    footer: '.fui-CardFooter',
    footerAction: '.fui-CardFooter__action',
    checkbox: '.fui-Card__checkbox',
    floatingAction: '.fui-Card__floatingAction',
  },
  grammar: [
    ['card/<appearance>/<size>/<orientation>/<kind>/<state>', 'appearance ∈ `filled` (the default), `filled-alternative`, `outline`, `subtle`; size ∈ `small`, `medium`, `large`; orientation ∈ `vertical`, `horizontal`; kind ∈ `static` (no handlers), `interactive` (has `onClick`), `selectable-unselected`, `selectable-selected` (has `selected` and `onSelectionChange`), `selectable-checkbox-unselected`, `selectable-checkbox-selected` (the same with a visible `Checkbox` as `floatingAction`); state ∈ `rest`, `hover`, `pressed`, `focus`, `disabled`. `static` exists for every size and orientation, at `rest`; the interactive and selectable kinds exist at `medium/vertical` in all five states; the two checkbox kinds at `filled/medium/vertical/rest`'],
    ['card/layout/<size>/<orientation>/static/rest', 'A `filled` card with CardPreview, CardHeader (image, header, description, action), body text and CardFooter (two buttons and an action)'],
  ],
  states: '`hover` forces `:hover` on the card, `pressed` forces `:hover:active`. `focus` on an interactive card sets `data-fui-focus-visible`; on a selectable card it forces `:focus-within`, sets `data-fui-focus-within`, and fires the hidden checkbox\'s focus handler, because Fluent only adds the ring\'s class while that checkbox has focus. `disabled` is the real prop.',
  fidelity: [
    { rest: 'card/filled/medium/vertical/interactive/rest', hover: 'card/filled/medium/vertical/interactive/hover', pressed: 'card/filled/medium/vertical/interactive/pressed', focus: 'card/filled/medium/vertical/interactive/focus' },
    { rest: 'card/outline/medium/vertical/interactive/rest', hover: 'card/outline/medium/vertical/interactive/hover', pressed: 'card/outline/medium/vertical/interactive/pressed', focus: 'card/outline/medium/vertical/interactive/focus' },
    { rest: 'card/filled/medium/vertical/selectable-selected/rest', hover: 'card/filled/medium/vertical/selectable-selected/hover', pressed: 'card/filled/medium/vertical/selectable-selected/pressed', focus: 'card/filled/medium/vertical/selectable-selected/focus' },
    { rest: 'card/subtle/medium/vertical/selectable-unselected/rest', hover: 'card/subtle/medium/vertical/selectable-unselected/hover', focus: 'card/subtle/medium/vertical/selectable-unselected/focus' },
  ],
  notes: [
    "**The border is an overlay.** The root's own border is {{card/outline/medium/vertical/static/rest#style.borderTopWidth}}; the stroke is the root's `::after`, `position: {{card/outline/medium/vertical/static/rest#after.position}}` over the whole card with a {{card/outline/medium/vertical/static/rest#after.borderTopWidth}} border: `{{card/outline/medium/vertical/static/rest#after.borderTopColor}}` for `outline`, `{{card/filled/medium/vertical/static/rest#after.borderTopColor}}` for `filled` (`{{high-contrast:card/filled/medium/vertical/static/rest#after.borderTopColor}}` in high contrast). The card clips its content (`overflow: {{card/filled/medium/vertical/static/rest#style.overflowX}}`).",
    "**The focus ring is that same `::after`, so it is drawn inside the card.** Focused, its border is {{card/filled/medium/vertical/interactive/focus#after.borderTopWidth}} `{{card/filled/medium/vertical/interactive/focus#after.borderTopColor}}` with radius {{card/filled/medium/vertical/interactive/focus#after.borderTopLeftRadius}} and it still fills the card (content box {{card/filled/medium/vertical/interactive/focus#after.width|px}}x{{card/filled/medium/vertical/interactive/focus#after.height|px}} in a {{card/filled/medium/vertical/interactive/focus#box.width}}x{{card/filled/medium/vertical/interactive/focus#box.height}} card). Nothing extends outside the card's bounds.",
    "**Size sets padding, gap and radius together.** small: padding {{card/filled/small/vertical/static/rest#style.paddingTop}}, gap {{card/filled/small/vertical/static/rest#style.rowGap}}, radius {{card/filled/small/vertical/static/rest#style.borderTopLeftRadius}}. medium: {{card/filled/medium/vertical/static/rest#style.paddingTop}}, {{card/filled/medium/vertical/static/rest#style.rowGap}}, {{card/filled/medium/vertical/static/rest#style.borderTopLeftRadius}}. large: {{card/filled/large/vertical/static/rest#style.paddingTop}}, {{card/filled/large/vertical/static/rest#style.rowGap}}, {{card/filled/large/vertical/static/rest#style.borderTopLeftRadius}}.",
    "**Appearances at rest.** `filled`: `{{card/filled/medium/vertical/static/rest#style.backgroundColor}}` with `box-shadow: {{card/filled/medium/vertical/static/rest#style.boxShadow}}`. `filled-alternative`: `{{card/filled-alternative/medium/vertical/static/rest#style.backgroundColor}}`, same shadow. `outline`: background `{{card/outline/medium/vertical/static/rest#style.backgroundColor}}`, shadow `{{card/outline/medium/vertical/static/rest#style.boxShadow}}`. `subtle`: background `{{card/subtle/medium/vertical/static/rest#style.backgroundColor}}`, shadow `{{card/subtle/medium/vertical/static/rest#style.boxShadow}}`, no stroke.",
    "**Only an interactive card reacts to the pointer, and a filled one lifts.** `filled` hover: background `{{card/filled/medium/vertical/interactive/hover#style.backgroundColor}}` and `box-shadow: {{card/filled/medium/vertical/interactive/hover#style.boxShadow}}`; pressed: `{{card/filled/medium/vertical/interactive/pressed#style.backgroundColor}}`. `outline` hover only changes the stroke, to `{{card/outline/medium/vertical/interactive/hover#after.borderTopColor}}` (its background stays `{{card/outline/medium/vertical/interactive/hover#style.backgroundColor}}`); `subtle` hover is `{{card/subtle/medium/vertical/interactive/hover#style.backgroundColor}}`. A static card (no `onClick`, not selectable) has cursor `{{card/filled/medium/vertical/static/rest#style.cursor}}`; an interactive one `{{card/filled/medium/vertical/interactive/rest#style.cursor}}`.",
    "**Selected is a fill plus a stroke.** `filled` selected: background `{{card/filled/medium/vertical/selectable-selected/rest#style.backgroundColor}}` and the `::after` stroke `{{card/filled/medium/vertical/selectable-selected/rest#after.borderTopColor}}`; hovering it keeps `{{card/filled/medium/vertical/selectable-selected/hover#style.backgroundColor}}`. In high contrast the selected fill is `{{high-contrast:card/filled/medium/vertical/selectable-selected/rest#style.backgroundColor}}`.",
    "**A selectable card with no visible checkbox still has one.** Fluent adds a hidden `<input type=\"checkbox\">` (part `checkbox`), {{card/filled/medium/vertical/selectable-unselected/rest#parts.checkbox.box.width}}x{{card/filled/medium/vertical/selectable-unselected/rest#parts.checkbox.box.height}} and clipped, at ({{card/filled/medium/vertical/selectable-unselected/rest#parts.checkbox.box.x}}, {{card/filled/medium/vertical/selectable-unselected/rest#parts.checkbox.box.y}}); it takes the keyboard focus, and the card draws the ring.",
    "**CardHeader is a grid: image, then header over description, then action.** In the 320px `layout` card: `grid-template-columns: {{card/layout/medium/vertical/static/rest#parts.header.style.gridTemplateColumns}}`, rows `{{card/layout/medium/vertical/static/rest#parts.header.style.gridTemplateRows}}`. The image slot is {{card/layout/medium/vertical/static/rest#parts.headerImage.box.width}}x{{card/layout/medium/vertical/static/rest#parts.headerImage.box.height}} with margin-right {{card/layout/medium/vertical/static/rest#parts.headerImage.style.marginRight}}; the action is {{card/layout/medium/vertical/static/rest#parts.headerAction.box.width}}x{{card/layout/medium/vertical/static/rest#parts.headerAction.box.height}} with margin-left {{card/layout/medium/vertical/static/rest#parts.headerAction.style.marginLeft}}. With no image the first column collapses (`{{card/filled/medium/vertical/static/rest#parts.header.style.gridTemplateColumns}}`).",
    "**CardPreview bleeds to the card's edges with negative margins**: margin {{card/layout/medium/vertical/static/rest#parts.preview.style.marginTop}} top, {{card/layout/medium/vertical/static/rest#parts.preview.style.marginLeft}} left and right, so it is {{card/layout/medium/vertical/static/rest#parts.preview.box.width}}x{{card/layout/medium/vertical/static/rest#parts.preview.box.height}} at ({{card/layout/medium/vertical/static/rest#parts.preview.box.x}}, {{card/layout/medium/vertical/static/rest#parts.preview.box.y}}) in a card with 12px padding; its logo is absolutely placed at ({{card/layout/medium/vertical/static/rest#parts.previewLogo.box.x}}, {{card/layout/medium/vertical/static/rest#parts.previewLogo.box.y}}). Horizontal: margin {{card/layout/medium/horizontal/static/rest#parts.preview.style.marginTop}} top and bottom, {{card/layout/medium/horizontal/static/rest#parts.preview.style.marginLeft}} left, and the card is a row with `align-items: {{card/layout/medium/horizontal/static/rest#style.alignItems}}`.",
    "**CardFooter** is a row with a {{card/layout/medium/vertical/static/rest#parts.footer.style.columnGap}} gap; its `action` slot is pushed to the far end (x={{card/layout/medium/vertical/static/rest#parts.footerAction.box.x}}).",
  ],
  Render,
};
