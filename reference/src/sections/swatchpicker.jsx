import * as React from 'react';
import {
  ColorSwatch, EmptySwatch, ImageSwatch, SwatchPicker, SwatchPickerRow, renderSwatchPickerGrid, tokens,
} from '@fluentui/react-components';
import { HeartFilled } from '@fluentui/react-icons';
import { CoreCase as Case, Group } from '../shell.jsx';
import { forceFor } from '../force.js';
import picture from '../assets/test-picture.png';

/* SwatchPicker. A row or a grid of swatches, one of which is chosen.
 *
 * A swatch is a <button>: a ColorSwatch paints its colour as its background,
 * an ImageSwatch a picture, an EmptySwatch a dashed frame. The picker gives
 * every swatch its size and shape, and says which one is chosen. Every state a
 * swatch draws is an inset box-shadow over its own background; nothing is
 * painted outside it, so no case is padded.
 *
 * The colours are the stories' own. Single swatches are green (#00B053, the
 * stories' default choice), on a picker that holds that one swatch. */

const SIZES = ['extra-small', 'small', 'medium', 'large'];
const STATES = ['rest', 'hover', 'pressed', 'focus', 'disabled', 'selected', 'selected-hover', 'selected-pressed', 'selected-focus'];
const SHAPE_STATES = ['rest', 'hover', 'selected', 'focus'];
const SHAPES = ['square', 'rounded', 'circular'];

const GREEN = '#00B053';

// The stories' colours, in their order (SwatchPickerSize, SwatchPickerLayout).
const ROW = [
  ['#FF1921', 'red'], ['#FF7A00', 'orange'], ['#90D057', 'light green'], ['#00B053', 'green'],
  ['#00AFED', 'light blue'], ['#006EBD', 'blue'], ['#011F5E', 'dark blue'], ['#712F9E', 'purple'],
];
const GRID = [
  ['#FF1921', 'red'], ['#FF7A00', 'dark orange'], ['#FFC12E', 'orange'], ['#90D057', 'light green'],
  ['#00B053', 'green'], ['#00AFED', 'light blue'], ['#006EBD', 'blue'], ['#011F5E', 'dark blue'],
  ['#712F9E', 'purple'],
];

// A cell of a whole number of pixels for each case, so that every swatch
// starts on a pixel column whatever the length of the name above it.
const CELL = { width: 300, flex: 'none' };

/** The force a state needs on the swatch itself: hover and press on the
 * button, and tabster's own attribute for the keyboard ring, which is inset. */
function force(state) {
  const interaction = state.replace(/^selected-?/, '') || 'rest';
  if (interaction === 'disabled') return {};
  return forceFor('self', interaction, { ringPad: 0 }).root;
}

function cell(name, children) {
  return (
    <div key={name} style={CELL}>
      <Case name={name}>{children}</Case>
    </div>
  );
}

/** One colour swatch alone on a picker, in one state. */
function single(name, { size = 'medium', shape = 'square', state }) {
  const selected = state.startsWith('selected');
  return cell(name, (
    <SwatchPicker aria-label="Colour" size={size} shape={shape} selectedValue={selected ? 'green' : ''}>
      <ColorSwatch data-case={name} color={GREEN} value="green" aria-label="green" disabled={state === 'disabled'}
        disabledIcon={{ 'data-part': 'disabledIcon' }} {...force(state)} />
    </SwatchPicker>
  ));
}

const swatches = (colors) => colors.map(([color, label], index) => (
  <ColorSwatch key={color} color={color} value={color.slice(1)} aria-label={label} data-part={`swatch${index + 1}`} />
));

function Render() {
  return (
    <>
      {SIZES.map((size) => (
        <Group key={size} title={`SwatchPicker · ColorSwatch · size=${size}`}>
          {STATES.map((state) => single(`swatchpicker/color/${size}/${state}`, { size, state }))}
        </Group>
      ))}
      <Group title="SwatchPicker · ColorSwatch · shape (medium)">
        {SHAPES.filter((shape) => shape !== 'square').flatMap((shape) =>
          SHAPE_STATES.map((state) => single(`swatchpicker/shape/${shape}/${state}`, { shape, state })))}
      </Group>
      <Group title="SwatchPicker · the Default story: eight swatches, green chosen, dark blue disabled">
        {cell('swatchpicker/default', (
          <SwatchPicker data-case="swatchpicker/default" aria-label="SwatchPicker default" selectedValue="00B053">
            {ROW.map(([color, label], index) => (
              <ColorSwatch key={color} color={color} value={color.slice(1)} aria-label={label}
                disabled={label === 'dark blue'} data-part={`swatch${index + 1}`} />
            ))}
          </SwatchPicker>
        ))}
      </Group>
      <Group title="SwatchPicker · row at each size (SwatchPickerSize)">
        {SIZES.map((size) => cell(`swatchpicker/row/${size}`, (
          <SwatchPicker data-case={`swatchpicker/row/${size}`} aria-label={`SwatchPicker ${size} size`} size={size}>
            {swatches(ROW)}
          </SwatchPicker>
        )))}
      </Group>
      <Group title="SwatchPicker · grid of three columns at each spacing (SwatchPickerSpacing)">
        {['medium', 'small'].map((spacing) => cell(`swatchpicker/grid/${spacing}`, (
          <SwatchPicker data-case={`swatchpicker/grid/${spacing}`} layout="grid" spacing={spacing}
            aria-label={`SwatchPicker ${spacing} spacing`}>
            {renderSwatchPickerGrid({
              items: GRID.map(([color, label], index) => ({ color, value: color.slice(1), 'aria-label': label, 'data-part': `swatch${index + 1}` })),
              columnCount: 3,
              renderRow: ({ children, rowId }) => (
                <SwatchPickerRow key={rowId} data-part={`row${rowId + 1}`}>{children}</SwatchPickerRow>
              ),
            })}
          </SwatchPicker>
        )))}
      </Group>
      <Group title="SwatchPicker · ColorSwatch variants (ColorSwatchVariants)">
        {cell('swatchpicker/variant/gradient', (
          <SwatchPicker aria-label="Colour">
            <ColorSwatch data-case="swatchpicker/variant/gradient" color="linear-gradient(0deg, #E3008C, #fff232)" value="gradient" aria-label="Gradient yellow pink" />
          </SwatchPicker>
        ))}
        {cell('swatchpicker/variant/icon', (
          <SwatchPicker aria-label="Colour">
            <ColorSwatch data-case="swatchpicker/variant/icon" color="#c8eeff" icon={{ 'data-part': 'icon', children: <HeartFilled color="red" /> }} value="icon" aria-label="heart icon" />
          </SwatchPicker>
        ))}
        {cell('swatchpicker/variant/disabled-light', (
          <SwatchPicker aria-label="Colour">
            <ColorSwatch data-case="swatchpicker/variant/disabled-light" disabled disabledIcon={{ 'data-part': 'disabledIcon' }} color="#c8eeff" value="light-blue" aria-label="light blue" />
          </SwatchPicker>
        ))}
        {cell('swatchpicker/variant/border', (
          <SwatchPicker aria-label="Colour">
            <ColorSwatch data-case="swatchpicker/variant/border" color="#ffffff" borderColor={tokens.colorNeutralStroke1} value="white" aria-label="white" />
          </SwatchPicker>
        ))}
      </Group>
      <Group title="SwatchPicker · ImageSwatch at 120px (SwatchPickerImage sizes its swatches by class)">
        {SHAPE_STATES.map((state) => {
          const name = `swatchpicker/image/${state}`;
          return cell(name, (
            <SwatchPicker aria-label="SwatchPicker with images" selectedValue={state === 'selected' ? 'sail' : ''}>
              <ImageSwatch data-case={name} src={picture} value="sail" aria-label="sail" style={{ width: 120, height: 120 }} {...force(state)} />
            </SwatchPicker>
          ));
        })}
      </Group>
      <Group title="SwatchPicker · EmptySwatch, disabled as the EmptySwatchExample story has it">
        {SHAPES.map((shape) => {
          const name = `swatchpicker/empty/${shape}`;
          return cell(name, (
            <SwatchPicker aria-label="SwatchPicker with empty swatches" shape={shape}>
              <EmptySwatch data-case={name} disabled aria-label="empty swatch" />
            </SwatchPicker>
          ));
        })}
      </Group>
    </>
  );
}

const at = (size, state) => `swatchpicker/color/${size}/${state}`;

export default {
  id: 'swatchpicker',
  component: 'SwatchPicker',
  summary:
    'Single swatches in every state at every size, the two other shapes, whole pickers as the Default, Size and Spacing stories compose them, the swatch variants, an image swatch and the empty swatch. Single swatches are green, `#00B053`, alone on a picker. No case is padded: everything a swatch draws is inside it.',
  parts: {
    // Fluent gives the icon slots no class of their own, so each case
    // marks them, and the swatches and rows of a picker, with `data-part`:
    // `icon`, `disabledIcon`, `swatch<n>`, `row<n>`.
  },
  grammar: [
    ['swatchpicker/color/<size>/<state>', 'One square colour swatch. size ∈ `extra-small`, `small`, `medium`, `large`; state ∈ `rest`, `hover`, `pressed`, `focus`, `disabled`, and `selected` alone or with `-hover`, `-pressed`, `-focus`'],
    ['swatchpicker/shape/<shape>/<state>', 'One medium colour swatch, shape ∈ `rounded`, `circular`; state ∈ `rest`, `hover`, `selected`, `focus`'],
    ['swatchpicker/default', 'The Default story: eight swatches in a row, green chosen, dark blue disabled'],
    ['swatchpicker/row/<size>', 'The SwatchPickerSize story: eight swatches in a row at each size, none chosen'],
    ['swatchpicker/grid/<spacing>', 'The SwatchPickerSpacing story: nine swatches in rows of three, spacing ∈ `medium`, `small`'],
    ['swatchpicker/variant/<variant>', 'From ColorSwatchVariants: `gradient` (bottom #E3008C to top #fff232), `icon` (a red HeartFilled on #c8eeff), `disabled-light` (#c8eeff disabled); and `border`, a white swatch with `borderColor` colorNeutralStroke1'],
    ['swatchpicker/image/<state>', 'An ImageSwatch of the shared test picture, sized 120 by 120 as SwatchPickerImage sizes its swatches; state ∈ `rest`, `hover`, `selected`, `focus`'],
    ['swatchpicker/empty/<shape>', 'A disabled EmptySwatch, as EmptySwatchExample has them, in each shape'],
  ],
  states: 'Hover and press are forced on the swatch (`:hover`, `:hover:active`); keyboard focus is tabster\'s `data-fui-focus-visible` on the swatch. Selected and disabled are the picker\'s `selectedValue` and the swatch\'s `disabled`.',
  fidelity: [{
    rest: at('medium', 'rest'), hover: at('medium', 'hover'), pressed: at('medium', 'pressed'), focus: at('medium', 'focus'),
  }],
  notes: [
    `**Sizes are the swatch's own box, and nothing else.** extra-small {{${at('extra-small', 'rest')}#box.width}}, small {{${at('small', 'rest')}#box.width}}, medium {{${at('medium', 'rest')}#box.width}}, large {{${at('large', 'rest')}#box.width}}. At rest the border is {{${at('medium', 'rest')}#style.borderTopWidth}} \`{{${at('medium', 'rest')}#style.borderTopColor}}\` (\`{{high-contrast:${at('medium', 'rest')}#style.borderTopColor}}\` in high contrast), and the colour is painted under it.`,
    `**Every state is two inset rings, and the border goes.** Hover is \`{{${at('medium', 'hover')}#style.boxShadow}}\`, pressed \`{{${at('medium', 'pressed')}#style.boxShadow}}\`, focus \`{{${at('medium', 'focus')}#style.boxShadow}}\`. Selected is thicker: \`{{${at('medium', 'selected')}#style.boxShadow}}\`, and \`{{${at('medium', 'selected-hover')}#style.boxShadow}}\` hovered, \`{{${at('medium', 'selected-pressed')}#style.boxShadow}}\` pressed.`,
    `**The two smaller sizes have rings of their own.** extra-small hovered is \`{{${at('extra-small', 'hover')}#style.boxShadow}}\` and pressed \`{{${at('extra-small', 'pressed')}#style.boxShadow}}\`; small pressed is \`{{${at('small', 'pressed')}#style.boxShadow}}\`. Selected at either is \`{{${at('small', 'selected')}#style.boxShadow}}\`, hovered \`{{${at('small', 'selected-hover')}#style.boxShadow}}\`.`,
    `**A disabled swatch keeps its colour and gains an icon.** ProhibitedFilled in \`{{${at('medium', 'disabled')}#parts.disabledIcon.style.color}}\` with \`filter: {{${at('medium', 'disabled')}#parts.disabledIcon.style.filter}}\`, {{${at('extra-small', 'disabled')}#parts.disabledIcon.style.fontSize}} at the two smaller sizes, {{${at('medium', 'disabled')}#parts.disabledIcon.style.fontSize}} at medium and {{${at('large', 'disabled')}#parts.disabledIcon.style.fontSize}} at large, centred. Nothing changes on hover.`,
    `**Shapes are radii.** square {{${at('medium', 'rest')}#style.borderTopLeftRadius}}, rounded {{swatchpicker/shape/rounded/rest#style.borderTopLeftRadius}}, circular {{swatchpicker/shape/circular/rest#style.borderTopLeftRadius}}; the rings follow the radius inward.`,
    '**Spacing is the gap between swatches and between rows.** medium {{swatchpicker/grid/medium#style.rowGap}} (the default), small {{swatchpicker/grid/small#style.rowGap}}. A grid is a column of rows: the picker is {{swatchpicker/grid/medium#box.width}}x{{swatchpicker/grid/medium#box.height}} with medium spacing.',
    '**An empty swatch is a dashed frame**: `{{swatchpicker/empty/square#style.borderTopWidth}} {{swatchpicker/empty/square#style.borderTopStyle}} {{swatchpicker/empty/square#style.borderTopColor}}`, on `{{swatchpicker/empty/square#style.backgroundColor}}`. It has no hover or selected state.',
    '**An image swatch covers the box inside its border from the top-left corner** (`background-size: cover`, no position): at rest the 320 by 240 picture fills the 118px inside the border at 118/240 of its size, and its right side is cut off; in a ringed state the border goes and the picture covers all 120px at half its size. At rest the browser\'s own button face, `{{swatchpicker/image/rest#style.backgroundColor}}`, shows through the transparent border: it is Chromium\'s, not Fluent\'s.',
    '**A colour is sized to the box inside the border and repeats under it.** A gradient swatch at rest is the gradient across the inner 26px, with its far ends wrapped round into the opposite edge of the transparent border: the top row is the gradient\'s bottom colour and the bottom row its top colour.',
  ],
  Render,
};
