import * as React from 'react';
import { Badge } from '@fluentui/react-components';
import { SaveRegular } from '@fluentui/react-icons';
import { CoreCase as Case, Group } from '../shell.jsx';

/* Badge. Not interactive. */

const APPEARANCES = ['filled', 'ghost', 'outline', 'tint'];
const COLORS = ['brand', 'danger', 'important', 'informative', 'severe', 'subtle', 'success', 'warning'];
const SIZES = ['tiny', 'extra-small', 'small', 'medium', 'large', 'extra-large'];
const SHAPES = ['circular', 'rounded', 'square'];
// tiny and extra-small are dots: Fluent gives them no room for content.
const HAS_CONTENT = (size) => size !== 'tiny' && size !== 'extra-small';

function Render() {
  return (
    <>
      {APPEARANCES.flatMap((appearance) =>
        COLORS.map((color) => (
          <Group key={`${appearance}-${color}`} title={`Badge · appearance=${appearance} · color=${color}`}>
            {SIZES.flatMap((size) =>
              SHAPES.map((shape) => {
                const name = `badge/${appearance}/${color}/${size}/${shape}`;
                return (
                  <Case key={name} name={name}>
                    <Badge data-case={name} appearance={appearance} color={color} size={size} shape={shape}>
                      {HAS_CONTENT(size) ? '1' : null}
                    </Badge>
                  </Case>
                );
              }),
            )}
          </Group>
        )),
      )}
      <Group title="Badge · with text wider than the minimum (filled, brand)">
        {SIZES.filter(HAS_CONTENT).flatMap((size) =>
          SHAPES.map((shape) => {
            const name = `badge/content/text/${size}/${shape}`;
            return (
              <Case key={name} name={name}>
                <Badge data-case={name} size={size} shape={shape}>Badge</Badge>
              </Case>
            );
          }),
        )}
      </Group>
      <Group title="Badge · with an icon (filled, brand, circular)">
        {SIZES.map((size) => {
          const name = `badge/content/icon-only/${size}/circular`;
          return (
            <Case key={name} name={name}>
              <Badge data-case={name} size={size} icon={<SaveRegular />} />
            </Case>
          );
        })}
        {SIZES.filter(HAS_CONTENT).flatMap((size) =>
          ['before', 'after'].map((pos) => {
            const name = `badge/content/icon-${pos}/${size}/circular`;
            return (
              <Case key={name} name={name}>
                <Badge data-case={name} size={size} icon={<SaveRegular />} iconPosition={pos}>Badge</Badge>
              </Case>
            );
          }),
        )}
      </Group>
    </>
  );
}

export default {
  id: 'badge',
  component: 'Badge',
  summary: 'In the appearance × colour × size × shape grid the content is the single character `1` (nothing at `tiny` and `extra-small`, which are dots), so every box is at its minimum width and does not depend on text metrics.',
  parts: { icon: '.fui-Badge__icon' },
  grammar: [
    ['badge/<appearance>/<color>/<size>/<shape>', 'appearance ∈ `filled`, `ghost`, `outline`, `tint`; color ∈ `brand`, `danger`, `important`, `informative`, `severe`, `subtle`, `success`, `warning`; size ∈ `tiny`, `extra-small`, `small`, `medium`, `large`, `extra-large`; shape ∈ `circular`, `rounded`, `square`'],
    ['badge/content/text/<size>/<shape>', 'filled brand, the text `Badge`: wider than the minimum, so the padding shows'],
    ['badge/content/icon-only/<size>/circular', 'filled brand, an icon and no text'],
    ['badge/content/icon-<before\\|after>/<size>/circular', 'filled brand, an icon and the text `Badge`'],
  ],
  states: 'None. A Badge is not interactive.',
  notes: [
    '**The border is not a border. Every badge draws its stroke with an `::after` pseudo-element stretched over the box** (inset {{badge/outline/brand/medium/circular#after.top}}, `border` {{badge/outline/brand/medium/circular#after.borderTopWidth}}), so the root\'s own border width is {{badge/outline/brand/medium/circular#style.borderTopWidth}}. `outline` colours it `{{badge/outline/brand/medium/circular#after.borderTopColor}}` (the stroke uses `currentColor`); `filled` has it too but transparent (`{{badge/filled/brand/medium/circular#after.borderTopColor}}`), which only shows in high contrast; `tint` uses a lighter stroke, `{{badge/tint/brand/medium/circular#after.borderTopColor}}`.',
    '**Height and minimum width are equal, per size**: tiny {{badge/filled/brand/tiny/circular#box.width}}x{{badge/filled/brand/tiny/circular#box.height}}, extra-small {{badge/filled/brand/extra-small/circular#box.width}}x{{badge/filled/brand/extra-small/circular#box.height}}, small {{badge/filled/brand/small/circular#box.width}}x{{badge/filled/brand/small/circular#box.height}}, medium {{badge/filled/brand/medium/circular#box.width}}x{{badge/filled/brand/medium/circular#box.height}}, large {{badge/filled/brand/large/circular#box.width}}x{{badge/filled/brand/large/circular#box.height}}, extra-large {{badge/filled/brand/extra-large/circular#box.width}}x{{badge/filled/brand/extra-large/circular#box.height}}.',
    '**The text has two sizes, not six.** `small` is {{badge/filled/brand/small/circular#style.fontSize}}/{{badge/filled/brand/small/circular#style.lineHeight}}; `medium`, `large` and `extra-large` are all {{badge/filled/brand/medium/circular#style.fontSize}}/{{badge/filled/brand/medium/circular#style.lineHeight}} ({{badge/filled/brand/large/circular#style.fontSize}}, {{badge/filled/brand/extra-large/circular#style.fontSize}}), weight {{badge/filled/brand/medium/circular#style.fontWeight}}; `tiny` and `extra-small` are too small to hold text. Horizontal padding is {{badge/content/text/small/circular#style.paddingLeft}} / {{badge/content/text/medium/circular#style.paddingLeft}} / {{badge/content/text/large/circular#style.paddingLeft}} / {{badge/content/text/extra-large/circular#style.paddingLeft}} for small / medium / large / extra-large, so `Badge` is {{badge/content/text/medium/circular#box.width}}px wide at medium.',
    '**`rounded` is not one radius.** It is {{badge/filled/brand/tiny/rounded#style.borderTopLeftRadius}} at tiny, {{badge/filled/brand/extra-small/rounded#style.borderTopLeftRadius}} at extra-small, {{badge/filled/brand/small/rounded#style.borderTopLeftRadius}} at small, {{badge/filled/brand/medium/rounded#style.borderTopLeftRadius}} at medium, {{badge/filled/brand/large/rounded#style.borderTopLeftRadius}} at large and {{badge/filled/brand/extra-large/rounded#style.borderTopLeftRadius}} at extra-large. `circular` is {{badge/filled/brand/medium/circular#style.borderTopLeftRadius}} (clamp it) and `square` is {{badge/filled/brand/medium/square#style.borderTopLeftRadius}}. The `::after` stroke repeats the same radius.',
    '**`ghost` has no fill and no stroke — it is coloured text.** `ghost/brand` is `{{badge/ghost/brand/medium/circular#style.color}}` on `{{badge/ghost/brand/medium/circular#style.backgroundColor}}`.',
    '**`filled/subtle` and `filled/warning` do not use white text.** Text on fill: brand `{{badge/filled/brand/medium/circular#style.color}}` on `{{badge/filled/brand/medium/circular#style.backgroundColor}}`; subtle `{{badge/filled/subtle/medium/circular#style.color}}` on `{{badge/filled/subtle/medium/circular#style.backgroundColor}}`; warning `{{badge/filled/warning/medium/circular#style.color}}` on `{{badge/filled/warning/medium/circular#style.backgroundColor}}`.',
    '**The icon is sized by the badge and spaced by a margin on the icon, not a gap.** At medium it is {{badge/content/icon-before/medium/circular#parts.icon.box.width}}x{{badge/content/icon-before/medium/circular#parts.icon.box.height}} (font-size {{badge/content/icon-before/medium/circular#parts.icon.style.fontSize}}) with margin-right {{badge/content/icon-before/medium/circular#parts.icon.style.marginRight}} before the text, or margin-left {{badge/content/icon-after/medium/circular#parts.icon.style.marginLeft}} after it; at extra-large it is {{badge/content/icon-before/extra-large/circular#parts.icon.box.width}}px with {{badge/content/icon-before/extra-large/circular#parts.icon.style.marginRight}}. `tiny` gives an icon no room at all: the icon-only tiny badge is still {{badge/content/icon-only/tiny/circular#box.width}}x{{badge/content/icon-only/tiny/circular#box.height}}.',
    '**High contrast inverts the fill and makes the stroke visible.** In `high-contrast`, `filled/brand` is `{{high-contrast:badge/filled/brand/medium/circular#style.backgroundColor}}` with `{{high-contrast:badge/filled/brand/medium/circular#style.color}}` text, and its `::after` stroke, transparent in the other themes, becomes `{{high-contrast:badge/filled/brand/medium/circular#after.borderTopColor}}`.',
  ],
  Render,
};
