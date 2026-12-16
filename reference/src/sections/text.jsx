import * as React from 'react';
import {
  Caption2, Caption2Strong, Caption1, Caption1Strong, Caption1Stronger,
  Body1, Body1Strong, Body1Stronger, Body2,
  Subtitle2, Subtitle2Stronger, Subtitle1,
  Title3, Title2, Title1, LargeTitle, Display,
  Text,
} from '@fluentui/react-components';
import { CoreCase as Case, Group } from '../shell.jsx';

/* Text — the typography ramp. No interaction states: text is not interactive. */

// One fixed string for every width measurement. Mixed case, descenders, digits.
export const SAMPLE = 'Hamburgefonstiv 0123456789';
const PARAGRAPH = 'The quick brown fox jumps over the lazy dog and keeps going for a while.';

const PRESETS = [
  ['caption-2', Caption2], ['caption-2-strong', Caption2Strong],
  ['caption-1', Caption1], ['caption-1-strong', Caption1Strong], ['caption-1-stronger', Caption1Stronger],
  ['body-1', Body1], ['body-1-strong', Body1Strong], ['body-1-stronger', Body1Stronger],
  ['body-2', Body2],
  ['subtitle-2', Subtitle2], ['subtitle-2-stronger', Subtitle2Stronger],
  ['subtitle-1', Subtitle1],
  ['title-3', Title3], ['title-2', Title2], ['title-1', Title1],
  ['large-title', LargeTitle], ['display', Display],
];
const SIZES = [100, 200, 300, 400, 500, 600, 700, 800, 900, 1000];
const WEIGHTS = ['regular', 'medium', 'semibold', 'bold'];

function Render() {
  return (
    <>
      <Group title="Text · the 17 presets, inline (the box is the text's own advance width)" column>
        {PRESETS.map(([id, C]) => (
          <Case key={id} name={`text/preset/${id}`}>
            <C data-case={`text/preset/${id}`}>{SAMPLE}</C>
          </Case>
        ))}
      </Group>
      <Group title="Text · the 17 presets, block (the box height is one line box)" column>
        {PRESETS.map(([id, C]) => (
          <Case key={id} name={`text/preset-block/${id}`}>
            <C block data-case={`text/preset-block/${id}`}>{SAMPLE}</C>
          </Case>
        ))}
      </Group>
      <Group title="Text · size" column>
        {SIZES.map((size) => (
          <Case key={size} name={`text/size/${size}`}>
            <Text size={size} data-case={`text/size/${size}`}>{SAMPLE}</Text>
          </Case>
        ))}
      </Group>
      <Group title="Text · weight (size 300)" column>
        {WEIGHTS.map((weight) => (
          <Case key={weight} name={`text/weight/${weight}`}>
            <Text weight={weight} data-case={`text/weight/${weight}`}>{SAMPLE}</Text>
          </Case>
        ))}
      </Group>
      <Group title="Text · decoration (size 300)" column>
        <Case name="text/decoration/italic"><Text italic data-case="text/decoration/italic">{SAMPLE}</Text></Case>
        <Case name="text/decoration/underline"><Text underline data-case="text/decoration/underline">{SAMPLE}</Text></Case>
        <Case name="text/decoration/strikethrough"><Text strikethrough data-case="text/decoration/strikethrough">{SAMPLE}</Text></Case>
        <Case name="text/decoration/underline-strikethrough">
          <Text underline strikethrough data-case="text/decoration/underline-strikethrough">{SAMPLE}</Text>
        </Case>
      </Group>
      <Group title="Text · block in a 320px column: align, wrap, truncate">
        {['start', 'center', 'end', 'justify'].map((align) => (
          <Case key={align} name={`text/align/${align}`} bodyStyle={{ width: 320 }}>
            <Text block align={align} data-case={`text/align/${align}`}>{PARAGRAPH}</Text>
          </Case>
        ))}
        <Case name="text/wrap/off" bodyStyle={{ width: 320 }}>
          <Text block wrap={false} data-case="text/wrap/off">{PARAGRAPH}</Text>
        </Case>
        <Case name="text/wrap/truncate" bodyStyle={{ width: 320, display: 'block' }}>
          <Text block wrap={false} truncate data-case="text/wrap/truncate">{PARAGRAPH}</Text>
        </Case>
      </Group>
    </>
  );
}

export default {
  id: 'text',
  component: 'Text',
  summary: `The sample string for every width is \`${SAMPLE}\`. An inline case's \`box.width\` is the string's advance width in the bundled Inter at 1x; a \`preset-block\` case's \`box.height\` is one line box.`,
  parts: {},
  grammar: [
    ['text/preset/<preset>', 'One of the 17 typography presets, rendered by its own wrapper component (`<Caption2>` … `<Display>`), inline. preset ∈ `caption-2`, `caption-2-strong`, `caption-1`, `caption-1-strong`, `caption-1-stronger`, `body-1`, `body-1-strong`, `body-1-stronger`, `body-2`, `subtitle-2`, `subtitle-2-stronger`, `subtitle-1`, `title-3`, `title-2`, `title-1`, `large-title`, `display`'],
    ['text/preset-block/<preset>', 'The same preset with `block`: a block box, so its height is the line height'],
    ['text/size/<size>', '`<Text size>` — size ∈ `100` … `1000`, weight regular'],
    ['text/weight/<weight>', '`<Text weight>` at size 300 — weight ∈ `regular`, `medium`, `semibold`, `bold`'],
    ['text/decoration/<decoration>', '`italic`, `underline`, `strikethrough`, `underline-strikethrough`, at size 300'],
    ['text/align/<align>', '`<Text block align>` in a 320px column — align ∈ `start`, `center`, `end`, `justify`'],
    ['text/wrap/<off\\|truncate>', '`wrap={false}` and `wrap={false} truncate` in a 320px column'],
  ],
  states: 'None. Text is not interactive and has no disabled appearance.',
  notes: [
    '**The ramp, measured.** Each preset is font-size / line-height / weight, then the width of the sample string: ' +
      PRESETS.map(([id]) => `\`${id}\` {{text/preset/${id}#style.fontSize|px}}/{{text/preset/${id}#style.lineHeight|px}}/{{text/preset/${id}#style.fontWeight}} → {{text/preset/${id}#box.width}}px`).join('; ') + '.',
    '**Inter has no optical-size axis here, so `display` and `large-title` are the same four static faces scaled up.** Fluent on Windows would pick Segoe UI Variable Display for those two presets; the reference deliberately does not.',
    '**`-strong` is always {{text/preset/body-1-strong#style.fontWeight}} and `-stronger` always {{text/preset/body-1-stronger#style.fontWeight}}; neither changes the size or the line height.** `caption-2-strong` {{text/preset/caption-2-strong#style.fontWeight}}, `caption-1-strong` {{text/preset/caption-1-strong#style.fontWeight}}, `caption-1-stronger` {{text/preset/caption-1-stronger#style.fontWeight}}, `subtitle-2-stronger` {{text/preset/subtitle-2-stronger#style.fontWeight}}. `subtitle-2`, `subtitle-1` and every title are already {{text/preset/subtitle-1#style.fontWeight}} with no suffix, so there is no regular-weight text above 16px in the ramp.',
    '**An inline Text is shorter than its line.** The inline `body-1` box is {{text/preset/body-1#box.height}}px tall (the font\'s ascent + descent at {{text/preset/body-1#style.fontSize}}) while its line height is {{text/preset/body-1#style.lineHeight}}: the block case is {{text/preset-block/body-1#box.height}}px. Lay text out by line height, not by glyph box.',
    '**`weight="medium"` is a real 500**, distinct from regular and semibold: the sample is {{text/weight/regular#box.width}}px at 400, {{text/weight/medium#box.width}}px at 500, {{text/weight/semibold#box.width}}px at 600 and {{text/weight/bold#box.width}}px at 700.',
    '**`truncate` needs `wrap={false}` and a block box.** The truncating case is `overflow: {{text/wrap/truncate#style.overflowX}}`, `text-overflow: {{text/wrap/truncate#style.textOverflow}}`, `white-space: {{text/wrap/truncate#style.whiteSpace}}`, and stays one line ({{text/wrap/truncate#box.height}}px) at the column\'s {{text/wrap/truncate#box.width}}px.',
    '**Underline and strikethrough together are one declaration**: `text-decoration-line: {{text/decoration/underline-strikethrough#style.textDecorationLine}}`.',
  ],
  Render,
};
