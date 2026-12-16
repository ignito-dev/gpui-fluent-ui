import * as React from 'react';
import { Image } from '@fluentui/react-components';
import { CoreCase as Case, Group } from '../shell.jsx';
import picture from '../assets/test-picture.png';

/* Image. One slot, an <img>. Not interactive.
 *
 * Every case shows the shared test picture, 320 by 240. Fluent's stories vary
 * the picture and keep the box; with one picture the box varies instead, and
 * every box is chosen so that the picture's edges land on whole pixels: a
 * scale of 1, 1.25 or 0.5, and offsets that are whole numbers. Only the
 * `shape` cases stretch it to a square, as the stories' `width={200}
 * height={200}` does to any picture that is not square. */

const ALT = 'A sail in front of a low sun';

// Not an image, and not a request: the browser reports it broken at once.
const BROKEN = 'data:image/png;base64,AAAA';

const SHAPES = ['square', 'rounded', 'circular'];
const FRAMES = {
  plain: {},
  bordered: { bordered: true },
  shadow: { shadow: true },
  'bordered-shadow': { bordered: true, shadow: true },
};

/* fit -> [variant, the box the image is in]. With `fit` set and no size of
 * its own the image takes the box's (Fluent's `fitFill`).
 *
 * Every box here and in SIZED puts the frame's corners in a part of the
 * picture that is one colour, and not on an edge in it: a corner's radius
 * is measured from the pixels round it. `cover/wider` at 400x200 would cut
 * the picture exactly along the bottom of its corner squares. */
const FITS = {
  none: [['larger', 240, 160], ['smaller', 400, 300]],
  center: [['larger', 240, 160], ['smaller', 400, 300]],
  contain: [['exact', 400, 300], ['tall', 400, 350], ['wide', 450, 300], ['small', 160, 160]],
  cover: [['wide', 400, 250], ['wider', 400, 220], ['tall', 200, 300], ['small', 120, 120]],
};

/* An image with a size of its own: [name, props]. */
const SIZED = [
  ['width', { width: 200 }],
  ['height', { height: 120 }],
  ['cover/circular-bordered', { width: 200, height: 200, fit: 'cover', shape: 'circular', bordered: true }],
  ['none/rounded-bordered', { width: 200, height: 140, fit: 'none', shape: 'rounded', bordered: true }],
  ['contain/rounded', { width: 200, height: 200, fit: 'contain', shape: 'rounded' }],
];

function image(name, props, box) {
  return (
    <Case key={name} name={name} bodyStyle={{ padding: 8 }}>
      {box ? (
        <div style={{ width: box[0], height: box[1] }}>
          <Image data-case={name} data-case-pad="8" alt={ALT} src={picture} {...props} />
        </div>
      ) : (
        <Image data-case={name} data-case-pad="8" alt={ALT} src={picture} {...props} />
      )}
    </Case>
  );
}

function Render() {
  return (
    <>
      <Group title="Image · default: the picture at its own size">
        {Object.entries(FRAMES)
          .filter(([frame]) => frame !== 'bordered-shadow')
          .map(([frame, props]) => image(`image/default/${frame}`, props))}
      </Group>
      {SHAPES.map((shape) => (
        <Group key={shape} title={`Image · shape=${shape} · width=200 height=200`}>
          {Object.entries(FRAMES).map(([frame, props]) =>
            image(`image/shape/${shape}/${frame}`, { shape, width: 200, height: 200, ...props }),
          )}
        </Group>
      ))}
      {Object.entries(FITS).map(([fit, variants]) => (
        <Group key={fit} title={`Image · fit=${fit} · in a box`}>
          {variants.map(([variant, width, height]) => image(`image/fit/${fit}/${variant}`, { fit }, [width, height]))}
        </Group>
      ))}
      <Group title="Image · with a size of its own">
        {SIZED.map(([name, props]) => image(`image/sized/${name}`, props))}
      </Group>
      <Group title="Image · block: as wide as its box">
        {image('image/block/wide', { block: true }, [400, 'auto'])}
        {image('image/block/narrow', { block: true }, [160, 'auto'])}
      </Group>
      <Group title="Image · a picture that fails to load">
        {image('image/fallback/broken', { bordered: true, width: 200, height: 200, src: BROKEN })}
      </Group>
    </>
  );
}

export default {
  id: 'image',
  component: 'Image',
  summary:
    'Every case shows `reference/src/assets/test-picture.png`, 320 by 240. Every PNG is padded by 8px so a shadow is inside it. The boxes are chosen so that the picture is drawn at a scale of 1, 1.25 or 0.5 with its edges on whole pixels; only the `shape` cases stretch it.',
  parts: {},
  grammar: [
    ['image/default/<frame>', 'No size and no `fit`: the picture at its own size. frame ∈ `plain`, `bordered`, `shadow`'],
    ['image/shape/<shape>/<frame>', '`width={200} height={200}`, as the Shape and Bordered stories. shape ∈ `square`, `rounded`, `circular`; frame ∈ `plain`, `bordered`, `shadow`, `bordered-shadow`. The default fit stretches the picture to the box'],
    ['image/fit/none/<variant>', '`fit="none"` in a box: `larger` is a 240x160 box (the picture is larger), `smaller` a 400x300 one'],
    ['image/fit/center/<variant>', '`fit="center"` in the same two boxes'],
    ['image/fit/contain/<variant>', '`fit="contain"`: `exact` in 400x300, `tall` in 400x350, `wide` in 450x300, `small` in 160x160'],
    ['image/fit/cover/<variant>', '`fit="cover"`: `wide` in 400x250, `wider` in 400x220, `tall` in 200x300, `small` in 120x120'],
    ['image/sized/width', '`width={200}` alone: the height follows the picture'],
    ['image/sized/height', '`height={120}` alone: the width follows the picture'],
    ['image/sized/<fit>/<frame>', 'A fit with a size of the image\'s own: `cover/circular-bordered` at 200x200, `none/rounded-bordered` at 200x140, `contain/rounded` at 200x200'],
    ['image/block/<variant>', '`block`: `wide` in a 400px-wide box, `narrow` in a 160px-wide one'],
    ['image/fallback/broken', '`bordered`, 200x200, with a source that is not a picture'],
  ],
  states: 'None. An Image is not interactive.',
  notes: [
    "**The frame is the `<img>` itself.** `display: {{image/default/plain#style.display}}`, `box-sizing: {{image/default/plain#style.boxSizing}}`. The border is {{image/default/bordered#style.borderTopWidth}} `{{image/default/bordered#style.borderTopColor}}` (`{{high-contrast:image/default/bordered#style.borderTopColor}}` in high contrast) and exists only when `bordered`: without it the width is {{image/default/plain#style.borderTopWidth}}. The shadow is `{{image/default/shadow#style.boxShadow}}`.",
    "**A border is added to a picture's own size and taken out of a stated one.** With no size the bordered image is {{image/default/bordered#box.width}}x{{image/default/bordered#box.height}}, the picture's {{image/default/plain#box.width}}x{{image/default/plain#box.height}} plus the border. With `width={200} height={200}` it is {{image/shape/square/bordered#box.width}}x{{image/shape/square/bordered#box.height}} and the picture is drawn in the 198x198 inside the border.",
    "**The radius is the frame's, and the picture is clipped to the inside of the border**, so the picture's own corners have the frame's radius less the border's width. Radii: square {{image/shape/square/plain#style.borderTopLeftRadius}}, rounded {{image/shape/rounded/plain#style.borderTopLeftRadius}}, circular {{image/shape/circular/plain#style.borderTopLeftRadius}} (clamp it: a circle only when the box is square).",
    "**The default fit stretches.** With both a width and a height and no `fit`, the picture fills the box whatever its proportions: the `shape` cases draw the 320x240 picture in a square. Give a `fit`, or one dimension only, to keep its proportions: `width={200}` alone is {{image/sized/width#box.width}}x{{image/sized/width#box.height}} and `height={120}` alone is {{image/sized/height#box.width}}x{{image/sized/height#box.height}}.",
    "**A `fit` with no size takes the box's.** Fluent adds `width: 100%; height: 100%` when `fit` is not `default` and neither `width` nor `height` is given: `fit=\"contain\"` in a 400x350 box is {{image/fit/contain/tall#box.width}}x{{image/fit/contain/tall#box.height}}. With a size of its own the image keeps it: {{image/sized/contain/rounded#box.width}}x{{image/sized/contain/rounded#box.height}}.",
    "**`none` is the top-left corner, `center` is the middle; neither scales.** In the 240x160 box `none` shows the picture's top-left 240x160 and `center` the 240x160 around its centre. `contain` and `cover` scale and centre.",
    "**`block` is `width: 100%` and nothing else.** The display stays `{{image/block/wide#style.display}}` and the height follows the picture: {{image/block/wide#box.width}}x{{image/block/wide#box.height}} in a 400px box, {{image/block/narrow#box.width}}x{{image/block/narrow#box.height}} in a 160px one.",
    "**A picture that fails keeps the frame.** The broken image is still {{image/fallback/broken#box.width}}x{{image/fallback/broken#box.height}} with its border. What is drawn inside it (an icon and the alt text) is the browser's own, not Fluent's: Fluent's Fallback story says the component \"will result into the native `<img/>` browser fallback\".",
  ],
  Render,
};
