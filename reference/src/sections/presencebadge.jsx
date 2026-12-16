import * as React from 'react';
import { PresenceBadge } from '@fluentui/react-components';
import { CoreCase as Case, Group } from '../shell.jsx';

/* PresenceBadge. Not interactive. A Badge whose only content is a glyph that
 * the status, `outOfOffice` and the size choose between them. */

// The order of Fluent's own Status and OutOfOffice stories.
const STATUSES = ['available', 'away', 'busy', 'do-not-disturb', 'offline', 'out-of-office', 'blocked', 'unknown'];
const SIZES = ['tiny', 'extra-small', 'small', 'medium', 'large', 'extra-large'];
// The second segment is the story: `status` is the badge as it is,
// `out-of-office` the same badge with `outOfOffice` set.
const STORIES = [
  ['status', false, 'Status'],
  ['out-of-office', true, 'OutOfOffice'],
];

// A cell of a whole number of pixels for each case. A case is otherwise as
// wide as its name, which is a fraction of a pixel, and every case after the
// first in a row then sits between two pixel columns: a glyph of 6px drawn
// there is a different picture from the same glyph drawn on whole pixels.
const CELL = { width: 340, flex: 'none' };

function Render() {
  return STORIES.flatMap(([story, outOfOffice, title]) =>
    STATUSES.map((status) => (
      <Group key={`${story}-${status}`} title={`PresenceBadge · ${title} · status=${status}`}>
        {SIZES.map((size) => {
          const name = `presencebadge/${story}/${status}/${size}`;
          return (
            <div key={name} style={CELL}>
              <Case name={name}>
                <PresenceBadge data-case={name} status={status} size={size} outOfOffice={outOfOffice} />
              </Case>
            </div>
          );
        })}
      </Group>
    )),
  );
}

const at = (story, status, size = 'medium') => `presencebadge/${story}/${status}/${size}`;

export default {
  id: 'presencebadge',
  component: 'PresenceBadge',
  summary: 'Every status at every size, as it is and with `outOfOffice` set. The badge is a glyph on a disc in the page\'s colour, and nothing else: no text, no stroke.',
  parts: { icon: '.fui-PresenceBadge__icon' },
  grammar: [
    ['presencebadge/status/<status>/<size>', 'status ∈ `available`, `away`, `busy`, `do-not-disturb`, `offline`, `out-of-office`, `blocked`, `unknown`; size ∈ `tiny`, `extra-small`, `small`, `medium`, `large`, `extra-large`'],
    ['presencebadge/out-of-office/<status>/<size>', 'the same badge with `outOfOffice` set'],
  ],
  states: 'None. A PresenceBadge is not interactive.',
  notes: [
    `**The sizes are not Badge's.** A presence badge is as large as its glyph: tiny {{${at('status', 'available', 'tiny')}#box.width}}, extra-small {{${at('status', 'available', 'extra-small')}#box.width}}, small {{${at('status', 'available', 'small')}#box.width}}, medium {{${at('status', 'available', 'medium')}#box.width}}, large {{${at('status', 'available', 'large')}#box.width}}, extra-large {{${at('status', 'available', 'extra-large')}#box.width}} (a Badge is 6, 10, 16, 20, 24 and 32). It has no minimum width, no text and no stroke: the \`::after\` a Badge draws its stroke with is not there.`,
    '**There are four glyph drawings for six sizes.** Fluent publishes the presence glyphs at 10, 12, 16 and 20px. `tiny` draws the 10px glyph at 6px and `extra-large` the 20px glyph at 28px; `extra-small`, `small`, `medium` and `large` draw the 10, 12, 16 and 20px glyphs at their own size. The glyphs are different drawings, not one drawing scaled: the 10px tick is heavier for its size than the 20px one.',
    `**The colour is the glyph's, and the status decides it**: available \`{{${at('status', 'available')}#style.color}}\`, away \`{{${at('status', 'away')}#style.color}}\`, busy, do-not-disturb and blocked \`{{${at('status', 'busy')}#style.color}}\`, offline and unknown \`{{${at('status', 'offline')}#style.color}}\`, out-of-office \`{{${at('status', 'out-of-office')}#style.color}}\`. The root's fill is the page's own colour, \`{{${at('status', 'available')}#style.backgroundColor}}\`, in every status: it shows only through the hollow of a glyph, and as the disc that keeps whatever is behind the badge out of it.`,
    `**\`outOfOffice\` changes the glyph, and for two statuses the colour.** available, do-not-disturb, blocked and unknown keep their colour and take the hollow form of their glyph (blocked and unknown are hollow already). busy becomes the hollow ring that unknown has, still \`{{${at('out-of-office', 'busy')}#style.color}}\`. away and offline become the out-of-office arrow in the out-of-office colour, \`{{${at('out-of-office', 'away')}#style.color}}\` and \`{{${at('out-of-office', 'offline')}#style.color}}\`, so three badges of that story look the same.`,
    `**The fill stops a pixel short of the edge.** The root has \`padding: {{${at('status', 'available')}#style.paddingLeft}}\` and \`background-clip: content-box\`, and the glyph's box takes the padding back with a margin of {{${at('status', 'available')}#parts.icon.style.marginLeft}}, so the glyph covers the whole {{${at('status', 'available')}#box.width}}px box and the fill a disc two pixels narrower inside it: the fill cannot show round a glyph's anti-aliased edge. \`tiny\` unsets the clip, so its fill covers all {{${at('status', 'available', 'tiny')}#box.width}}px.`,
  ],
  Render,
};
