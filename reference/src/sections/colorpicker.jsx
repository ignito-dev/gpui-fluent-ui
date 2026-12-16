import * as React from 'react';
import { AlphaSlider, ColorArea, ColorPicker, ColorSlider, tokens } from '@fluentui/react-components';
import { CoreCase as Case, Group } from '../shell.jsx';

/* ColorPicker. Three controls over one HSV colour, and the picker that holds
 * them in a column.
 *
 * ColorArea is a square of saturation (across) by value (up) on the hue, with
 * a round thumb; ColorSlider a rail of hues, or of one channel of the colour;
 * AlphaSlider a rail from transparent to the colour over a checker pattern.
 * Each slider is a hidden range <input> over a rail and a thumb; the area
 * holds two hidden range inputs inside its thumb.
 *
 * Every case sits in a column 300px wide, as every story puts them, so the
 * sliders are stretched to 300px and the area is its own 300px minimum. A
 * thumb at an end of its rail, or at an edge of the area, lies half outside
 * the case, and its shadow further: every case keeps 16px of canvas round it.
 *
 * The colours are the stories'. Nothing here hovers or presses: Fluent styles
 * neither state on any of the three. */

const PAD = { 'data-case-pad': '16' };

// The stories' colours.
const AREA_COLOR = { h: 324, s: 0.5, v: 0.5, a: 1 }; // ColorAreaDefault
const HUE_COLOR = { h: 109, s: 1, v: 0.9, a: 1 }; // ColorSliderDefault, Default
const SHAPE_COLOR = { h: 109, s: 1, v: 0.91, a: 1 }; // ColorPickerShape
const ALPHA_COLOR = { h: 96, s: 1, v: 0.9, a: 1 }; // AlphaSliderDefault
// ColorSliderChannels: tinycolor('#2be700').toHsv().
const CHANNEL_COLOR = (() => {
  const [r, g, b] = [0x2b, 0xe7, 0x00];
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  return { h: 60 * ((b - r) / (max - min) + 2), s: (max - min) / max, v: max / 255, a: 1 };
})();

/** tinycolor(hsv).toRgbString(), for the preview square of a story. */
function rgbString({ h, s, v, a }) {
  const i = Math.floor((h / 360) * 6);
  const f = (h / 360) * 6 - i;
  const p = v * (1 - s);
  const q = v * (1 - f * s);
  const t = v * (1 - (1 - f) * s);
  const mod = i % 6;
  const [r, g, b] = [[v, t, p], [q, v, p], [p, v, t], [p, q, v], [t, p, v], [v, p, q]][mod];
  const c = (x) => Math.round(x * 255);
  return a === 1 ? `rgb(${c(r)}, ${c(g)}, ${c(b)})` : `rgba(${c(r)}, ${c(g)}, ${c(b)}, ${a})`;
}

const COLUMN = { width: 300, display: 'flex', flexDirection: 'column', gap: 10 };

// Clear of the case's name and of its neighbours, by more than its canvas.
const CLEAR = { padding: 24 };

function cell(name, children) {
  return (
    <Case key={name} name={name}>
      <div style={CLEAR}>
        <div style={COLUMN}>{children}</div>
      </div>
    </Case>
  );
}

const noop = () => {};

/** Keyboard focus on a slider: Fluent draws the ring on the thumb when the
 * hidden input matches `:focus-visible`. */
const SLIDER_FOCUS = { 'data-force-pseudo': 'focus focus-visible', 'data-force-attr': 'data-fui-focus-visible' };

/** One ColorArea, as ColorAreaDefault composes it. */
function area(name, { color = AREA_COLOR, shape, focus = false } = {}) {
  return cell(name, (
    <ColorArea
      data-case={name}
      {...PAD}
      color={color}
      onChange={noop}
      shape={shape}
      thumb={focus ? { 'data-force-pseudo': 'focus-within', 'data-force-attr': 'data-fui-focus-within' } : undefined}
      inputX={{ 'aria-label': 'Saturation', ...(focus ? SLIDER_FOCUS : {}) }}
      inputY={{ 'aria-label': 'Brightness' }}
    />
  ));
}

/** One ColorSlider, as ColorSliderDefault and ColorSliderChannels compose it. */
function slider(name, { color = HUE_COLOR, channel, vertical, shape, focus = false, label = 'Hue' } = {}) {
  return cell(name, (
    <ColorSlider
      root={{ 'data-case': name, ...PAD }}
      input={focus ? SLIDER_FOCUS : undefined}
      color={color}
      channel={channel}
      vertical={vertical}
      shape={shape}
      onChange={noop}
      aria-label={label}
    />
  ));
}

/** One AlphaSlider, as AlphaSliderDefault composes it. */
function alpha(name, { color = ALPHA_COLOR, vertical, transparency, shape, focus = false } = {}) {
  return cell(name, (
    <AlphaSlider
      root={{ 'data-case': name, ...PAD }}
      input={focus ? SLIDER_FOCUS : undefined}
      color={color}
      vertical={vertical}
      transparency={transparency}
      shape={shape}
      onChange={noop}
      aria-label={vertical ? 'Vertical alpha' : 'Alpha'}
    />
  ));
}

/** A whole picker: the area, the hue and the alpha, in the order the Default
 * story has them, or in the order `children` gives. */
function picker(name, color, { shape, order = ['area', 'hue', 'alpha'] } = {}) {
  const parts = {
    area: <ColorArea key="area" data-part="area" inputX={{ 'aria-label': 'Saturation' }} inputY={{ 'aria-label': 'Brightness' }} />,
    hue: <ColorSlider key="hue" root={{ 'data-part': 'hue' }} aria-label="Hue" />,
    alpha: <AlphaSlider key="alpha" root={{ 'data-part': 'alpha' }} aria-label="Alpha" />,
  };
  return cell(name, (
    <ColorPicker data-case={name} {...PAD} color={color} onColorChange={noop} shape={shape}>
      {order.map((key) => parts[key])}
    </ColorPicker>
  ));
}

/** ColorAndSwatchPicker's picker: the area over a row of the two sliders,
 * 80% wide, and a square of the colour. */
function pickerWithPreview(name) {
  const color = HUE_COLOR;
  return cell(name, (
    <ColorPicker data-case={name} {...PAD} color={color} onColorChange={noop}>
      <ColorArea data-part="area" inputX={{ 'aria-label': 'Saturation' }} inputY={{ 'aria-label': 'Brightness' }} />
      <div data-part="row" style={{ display: 'flex', gap: 10, justifyContent: 'space-between' }}>
        <div data-part="sliders" style={{ display: 'flex', flexDirection: 'column', width: '80%' }}>
          <ColorSlider root={{ 'data-part': 'hue' }} aria-label="Hue" />
          <AlphaSlider root={{ 'data-part': 'alpha' }} aria-label="Alpha" />
        </div>
        <div
          data-part="preview"
          style={{
            width: 50,
            height: 50,
            borderRadius: tokens.borderRadiusMedium,
            border: `1px solid ${tokens.colorNeutralStroke1}`,
            margin: `${tokens.spacingVerticalMNudge} 0`,
            backgroundColor: rgbString(color),
          }}
        />
      </div>
    </ColorPicker>
  ));
}

function Render() {
  return (
    <>
      <Group title="ColorArea (ColorAreaDefault: h 324, s 0.5, v 0.5)">
        {area('colorpicker/area/rounded/rest')}
        {area('colorpicker/area/rounded/focus', { focus: true })}
        {area('colorpicker/area/square/rest', { shape: 'square' })}
        {area('colorpicker/area/square/focus', { shape: 'square', focus: true })}
      </Group>
      <Group title="ColorArea · the thumb at each corner (h 324)">
        {area('colorpicker/area/corner/top-left', { color: { h: 324, s: 0, v: 1, a: 1 } })}
        {area('colorpicker/area/corner/top-right', { color: { h: 324, s: 1, v: 1, a: 1 } })}
        {area('colorpicker/area/corner/bottom-left', { color: { h: 324, s: 0, v: 0, a: 1 } })}
        {area('colorpicker/area/corner/bottom-right', { color: { h: 324, s: 1, v: 0, a: 1 } })}
      </Group>
      <Group title="ColorArea · other hues (s 0.5, v 0.5)">
        {[0, 109, 210].map((h) => area(`colorpicker/area/hue/${h}`, { color: { h, s: 0.5, v: 0.5, a: 1 } }))}
      </Group>
      <Group title="ColorSlider · hue (ColorSliderDefault: h 109, s 1, v 0.9)">
        {slider('colorpicker/hue/horizontal/rest')}
        {slider('colorpicker/hue/horizontal/focus', { focus: true })}
        {slider('colorpicker/hue/horizontal/square', { shape: 'square' })}
        {slider('colorpicker/hue/horizontal/value-0', { color: { ...HUE_COLOR, h: 0 } })}
        {slider('colorpicker/hue/horizontal/value-360', { color: { ...HUE_COLOR, h: 360 } })}
        {slider('colorpicker/hue/vertical/rest', { vertical: true, label: 'Vertical Hue' })}
        {slider('colorpicker/hue/vertical/focus', { vertical: true, focus: true, label: 'Vertical Hue' })}
        {slider('colorpicker/hue/vertical/square', { vertical: true, shape: 'square', label: 'Vertical Hue' })}
      </Group>
      <Group title="ColorSlider · channels (ColorSliderChannels: #2be700)">
        {['saturation', 'value'].flatMap((channel) => [
          slider(`colorpicker/channel/${channel}/horizontal/rest`, { color: CHANNEL_COLOR, channel, label: channel }),
          slider(`colorpicker/channel/${channel}/vertical/rest`, { color: CHANNEL_COLOR, channel, vertical: true, label: channel }),
        ])}
        {slider('colorpicker/channel/saturation/horizontal/focus', { color: CHANNEL_COLOR, channel: 'saturation', focus: true, label: 'saturation' })}
        {slider('colorpicker/channel/saturation/horizontal/square', { color: CHANNEL_COLOR, channel: 'saturation', shape: 'square', label: 'saturation' })}
        {slider('colorpicker/channel/value/horizontal/half', { color: { ...CHANNEL_COLOR, s: 0.5, v: 0.5 }, channel: 'value', label: 'value' })}
      </Group>
      <Group title="AlphaSlider (AlphaSliderDefault: h 96, s 1, v 0.9)">
        {alpha('colorpicker/alpha/horizontal/rest')}
        {alpha('colorpicker/alpha/horizontal/focus', { focus: true })}
        {alpha('colorpicker/alpha/horizontal/square', { shape: 'square' })}
        {alpha('colorpicker/alpha/horizontal/alpha-50', { color: { ...ALPHA_COLOR, a: 0.5 } })}
        {alpha('colorpicker/alpha/horizontal/alpha-0', { color: { ...ALPHA_COLOR, a: 0 } })}
        {alpha('colorpicker/alpha/horizontal/transparency', { transparency: true })}
        {alpha('colorpicker/alpha/horizontal/transparency-alpha-50', { transparency: true, color: { ...ALPHA_COLOR, a: 0.5 } })}
        {alpha('colorpicker/alpha/vertical/rest', { vertical: true })}
        {alpha('colorpicker/alpha/vertical/focus', { vertical: true, focus: true })}
        {alpha('colorpicker/alpha/vertical/transparency', { vertical: true, transparency: true })}
      </Group>
      <Group title="ColorPicker · whole pickers">
        {picker('colorpicker/picker/default', HUE_COLOR)}
        {picker('colorpicker/picker/magenta', AREA_COLOR)}
        {picker('colorpicker/picker/translucent', { h: 210, s: 0.8, v: 0.6, a: 0.5 })}
        {picker('colorpicker/picker/rounded', SHAPE_COLOR, { order: ['hue', 'alpha', 'area'] })}
        {picker('colorpicker/picker/square', SHAPE_COLOR, { shape: 'square' })}
        {pickerWithPreview('colorpicker/picker/preview')}
      </Group>
    </>
  );
}

const A = 'colorpicker/area/rounded/rest';
const H = 'colorpicker/hue/horizontal/rest';
const V = 'colorpicker/hue/vertical/rest';
const AL = 'colorpicker/alpha/horizontal/rest';

export default {
  id: 'colorpicker',
  component: 'ColorPicker',
  summary:
    'ColorArea, ColorSlider (hue and the saturation and value channels) and AlphaSlider alone, each in a 300px column as the stories put them, at rest, with keyboard focus, square, and with the thumb at its ends; then whole pickers as the Default, ColorPickerShape and ColorAndSwatchPicker stories compose them. Every case keeps 16px of canvas, for a thumb half outside it.',
  parts: {
    areaThumb: '.fui-ColorArea__thumb',
    areaThumbInner: '.fui-ColorArea__thumb::before',
    areaThumbRing: '.fui-ColorArea__thumb::after',
    rail: '.fui-ColorSlider__rail',
    thumb: '.fui-ColorSlider__thumb',
    thumbInner: '.fui-ColorSlider__thumb::before',
    // The pieces of a whole picker are tagged with `data-part`: `area`,
    // `hue`, `alpha`, and in the preview case `row`, `sliders`, `preview`.
  },
  grammar: [
    ['colorpicker/area/<shape>/<state>', 'ColorAreaDefault\'s area (h 324, s 0.5, v 0.5); shape ∈ `rounded`, `square`; state ∈ `rest`, `focus`'],
    ['colorpicker/area/corner/<corner>', 'The area at h 324 with the thumb at a corner: `top-left` (s 0, v 1), `top-right` (s 1, v 1), `bottom-left` (s 0, v 0), `bottom-right` (s 1, v 0)'],
    ['colorpicker/area/hue/<h>', 'The area at another hue, h ∈ `0`, `109`, `210`, at s 0.5, v 0.5'],
    ['colorpicker/hue/<orientation>/<variant>', 'A hue ColorSlider at h 109, s 1, v 0.9; orientation ∈ `horizontal`, `vertical`; variant ∈ `rest`, `focus`, `square`, and for horizontal `value-0` and `value-360` (the hue)'],
    ['colorpicker/channel/<channel>/<orientation>/<variant>', 'A channel ColorSlider at #2be700; channel ∈ `saturation`, `value`; `rest` both ways, saturation `focus` and `square` horizontally, and `value/horizontal/half` at s 0.5, v 0.5'],
    ['colorpicker/alpha/<orientation>/<variant>', 'An AlphaSlider at h 96, s 1, v 0.9; variant ∈ `rest`, `focus`, `transparency` both ways, and horizontally `square`, `alpha-50`, `alpha-0`, `transparency-alpha-50`'],
    ['colorpicker/picker/<variant>', 'A whole ColorPicker: `default` (area, hue, alpha at h 109, s 1, v 0.9), `magenta` (h 324, s 0.5, v 0.5), `translucent` (h 210, s 0.8, v 0.6, a 0.5), `rounded` (ColorPickerShape: hue, alpha, area at v 0.91), `square` (its square picker: area, hue, alpha), `preview` (ColorAndSwatchPicker: the sliders 80% wide beside a square of the colour)'],
  ],
  states: 'Keyboard focus forces `:focus` and `:focus-visible` on the hidden range input; for the area also `:focus-within` and tabster\'s `data-fui-focus-within` on the thumb, which holds the inputs. Fluent styles no hover or pressed state on any of the three controls.',
  notes: [
    `**The area is a 300px square with a border, and its colour is three layers.** {{${A}#box.width}}x{{${A}#box.height}}, border {{${A}#style.borderTopWidth}} \`{{${A}#style.borderTopColor}}\`, radius {{${A}#style.borderTopLeftRadius}} (square {{colorpicker/area/square/rest#style.borderTopLeftRadius}}): \`{{${A}#style.backgroundImage}}\` over \`{{${A}#style.backgroundColor}}\`, the hue at full saturation and half lightness. The gradients are sized to the box inside the border.`,
    `**The thumb is centred on the colour's point and may lie half outside.** {{${A}#parts.areaThumb.box.width}}x{{${A}#parts.areaThumb.box.height}} at x={{${A}#parts.areaThumb.box.x}}, y={{${A}#parts.areaThumb.box.y}} for s 0.5, v 0.5; \`transform: {{${A}#parts.areaThumb.style.transform}}\`. Its left is the saturation and its bottom the value, as percentages of the box inside the border.`,
    `**Every thumb is a fill, a border, a ring and a shadow.** Fill \`{{${A}#parts.areaThumb.style.backgroundColor}}\` (the colour), border {{${A}#parts.areaThumb.style.borderTopWidth}} \`{{${A}#parts.areaThumb.style.borderTopColor}}\`, shadow \`{{${A}#parts.areaThumb.style.boxShadow}}\`, and a \`::before\` inside the border with a {{${A}#parts.areaThumbInner.style.borderTopWidth}} \`{{${A}#parts.areaThumbInner.style.borderTopColor}}\` border.`,
    `**The area's focus ring is the thumb's \`::after\`**: {{colorpicker/area/rounded/focus#parts.areaThumbRing.style.borderTopWidth}} \`{{colorpicker/area/rounded/focus#parts.areaThumbRing.style.borderTopColor}}\`, at top {{colorpicker/area/rounded/focus#parts.areaThumbRing.style.top}}, left {{colorpicker/area/rounded/focus#parts.areaThumbRing.style.left}}, radius {{colorpicker/area/rounded/focus#parts.areaThumbRing.style.borderTopLeftRadius}}.`,
    `**A slider is a 3x3 grid round a 20px rail.** Horizontal {{${H}#box.width}}x{{${H}#box.height}}, \`grid-template-rows: {{${H}#style.gridTemplateRows}}\`; rail {{${H}#parts.rail.box.width}}x{{${H}#parts.rail.box.height}} at y={{${H}#parts.rail.box.y}}, radius {{${H}#parts.rail.style.borderTopLeftRadius}}. Vertical {{${V}#box.width}}x{{${V}#box.height}}, rail {{${V}#parts.rail.box.width}}x{{${V}#parts.rail.box.height}} at x={{${V}#parts.rail.box.x}}.`,
    `**The hue rail is a seven-stop gradient**: \`{{${H}#parts.rail.style.backgroundImage}}\`; vertical \`{{${V}#parts.rail.style.backgroundImage}}\`, red at both ends. Its outline is {{${H}#parts.rail.style.outlineWidth}} \`{{${H}#parts.rail.style.outlineColor}}\` (\`{{high-contrast:${H}#parts.rail.style.outlineColor}}\` in high contrast).`,
    `**A slider's thumb is centred on the value, which runs the whole rail.** At hue 109 the thumb is at x={{${H}#parts.thumb.box.x}}; at 0 x={{colorpicker/hue/horizontal/value-0#parts.thumb.box.x}}, at 360 x={{colorpicker/hue/horizontal/value-360#parts.thumb.box.x}}. A hue thumb is filled with the hue alone, \`{{${H}#parts.thumb.style.backgroundColor}}\`.`,
    `**A slider's focus ring replaces the thumb's border**: {{colorpicker/hue/horizontal/focus#parts.thumb.style.borderTopWidth}} \`{{colorpicker/hue/horizontal/focus#parts.thumb.style.borderTopColor}}\`, with an outline {{colorpicker/hue/horizontal/focus#parts.thumb.style.outlineWidth}} \`{{colorpicker/hue/horizontal/focus#parts.thumb.style.outlineColor}}\`.`,
    `**A channel rail runs from the channel at full to the channel at none**: saturation \`{{colorpicker/channel/saturation/horizontal/rest#parts.rail.style.backgroundImage}}\`, value \`{{colorpicker/channel/value/horizontal/rest#parts.rail.style.backgroundImage}}\`. The thumb is the colour, \`{{colorpicker/channel/saturation/horizontal/rest#parts.thumb.style.backgroundColor}}\`.`,
    `**The alpha rail is a gradient over a 10px checker image from Fluent's CDN**, with a border: \`{{${AL}#parts.rail.style.backgroundImage}}\`, {{${AL}#parts.rail.style.borderTopWidth}} \`{{${AL}#parts.rail.style.borderTopColor}}\`. The image's squares are 5px of #eaeaea on transparent, from the corner inside the border. \`transparency\` turns the gradient round: \`{{colorpicker/alpha/horizontal/transparency#parts.rail.style.backgroundImage}}\`.`,
    `**An alpha thumb is the colour over the page's background**: its fill is \`{{${AL}#parts.thumb.style.backgroundColor}}\` and its \`::before\` \`{{colorpicker/alpha/horizontal/alpha-50#parts.thumbInner.style.backgroundColor}}\` at alpha 0.5.`,
    `**A picker is a column with a gap of {{colorpicker/picker/default#style.rowGap}}.** The area keeps a bottom margin of {{${A}#style.marginBottom}}, so the default picker is {{colorpicker/picker/default#box.width}}x{{colorpicker/picker/default#box.height}}.`,
  ],
  Render,
};
