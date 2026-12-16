import * as React from 'react';
import { Persona } from '@fluentui/react-components';
import { CoreCase as Case, Group } from '../shell.jsx';

const SIZES = ['extra-small', 'small', 'medium', 'large', 'extra-large', 'huge'];
const TEXT = ['one-line', 'two-lines', 'three-lines', 'four-lines'];
const STATUSES = ['available', 'away', 'busy', 'do-not-disturb', 'offline', 'out-of-office', 'unknown', 'blocked'];

/* Wrapping. A persona's lines are ordinary blocks, not `nowrap`: in a
 * container narrower than its text the persona is as wide as the container
 * and every line wraps. No story of Fluent's shows it; it is what the
 * component does with a long name in a narrow column. */
const WRAP_WIDTH = 200;

function Wrapped() {
  return (
    <Group key="wrapped" title={`Persona · wrapped in ${WRAP_WIDTH}px`}>
      {['medium', 'large'].flatMap((size) =>
        ['after', 'before', 'below'].flatMap((textPosition) =>
          ['start', 'center'].map((textAlignment) => {
            const name = `persona/wrapped/${size}/${textPosition}/${textAlignment}`;
            return (
              <Case key={name} name={name} bodyStyle={{ width: WRAP_WIDTH }}>
                <Persona data-case={name} data-case-pad="4" name="Alexandria Montgomery-Whitfield" size={size}
                  textPosition={textPosition} textAlignment={textAlignment}
                  secondaryText="Principal product designer for design systems" />
              </Case>
            );
          }),
        ),
      )}
    </Group>
  );
}

function Render() {
  return [...Sizes(), Wrapped()];
}

function Sizes() {
  return SIZES.map((size) => (
    <Group key={size} title={`Persona · ${size}`}>
      {['after', 'before', 'below'].flatMap((textPosition) =>
        ['start', 'center'].flatMap((textAlignment) => TEXT.map((lines, i) => {
          const name = `persona/${size}/${textPosition}/${textAlignment}/${lines}`;
          return (
            <Case key={name} name={name}>
              <Persona data-case={name} data-case-pad="4" name="Alex Morgan" size={size}
                textPosition={textPosition} textAlignment={textAlignment}
                secondaryText={i >= 1 ? 'Product design' : undefined}
                tertiaryText={i >= 2 ? 'Design systems' : undefined}
                quaternaryText={i >= 3 ? 'London' : undefined} />
            </Case>
          );
        })),
      )}
      {['with-avatar', 'presence-only'].flatMap((media) => STATUSES.map((status) => {
        const name = `persona/${size}/${media}/${status}`;
        return (
          <Case key={name} name={name}>
            <Persona data-case={name} data-case-pad="4" name="Alex Morgan" size={size}
              presenceOnly={media === 'presence-only'} presence={{ status }} secondaryText="Product design" />
          </Case>
        );
      }))}
    </Group>
  ));
}

export default {
  id: 'persona',
  component: 'Persona',
  parts: {
    avatar: '.fui-Avatar', presence: '.fui-PresenceBadge', presenceIcon: '.fui-PresenceBadge__icon',
    primary: '.fui-Persona__primaryText', secondary: '.fui-Persona__secondaryText',
    tertiary: '.fui-Persona__tertiaryText', quaternary: '.fui-Persona__quaternaryText',
  },
  grammar: [
    ['persona/<size>/<position>/<alignment>/<lines>', 'Text before, after or below the avatar, with start or centre alignment and one to four lines.'],
    ['persona/wrapped/<size>/<position>/<alignment>', 'A persona with a long first line and a long second line in a box ' + WRAP_WIDTH + 'px wide, which both lines wrap in. Size is medium or large; text before, after or below the avatar; start or centre alignment.'],
    ['persona/<size>/<media>/<status>', 'A presence badge alone or on the avatar. Status is available, away, busy, do-not-disturb, offline, out-of-office, unknown or blocked.'],
  ],
  states: 'Persona presents identity and presence. Interaction belongs to any enclosing control.',
  notes: [
    "**Size has distinct effects on media and text.** The extra-small and medium one-line avatars are {{persona/extra-small/after/start/one-line#parts.avatar.box.width}} and {{persona/medium/after/start/one-line#parts.avatar.box.width}}px. Their primary font sizes are {{persona/extra-small/after/start/one-line#parts.primary.style.fontSize}} and {{persona/medium/after/start/one-line#parts.primary.style.fontSize}}.",
    "**The grid aligns text in either axis.** Medium text after the avatar starts at x={{persona/medium/after/start/one-line#parts.primary.box.x}}. Below the avatar it starts at y={{persona/medium/below/start/one-line#parts.primary.box.y}}. With four lines the final line starts at y={{persona/medium/below/start/four-lines#parts.quaternary.box.y}}.",
    "**Presence-only has its own badge size.** The medium busy indicator is {{persona/medium/with-avatar/busy#parts.presence.box.width}}px on the avatar at x={{persona/medium/with-avatar/busy#parts.presence.box.x}}, and {{persona/medium/presence-only/busy#parts.presence.box.width}}px on its own.",
    "**The lines wrap in a narrow container.** In a " + WRAP_WIDTH + "px box the medium persona with its text after the avatar is {{persona/wrapped/medium/after/start#box.width}} × {{persona/wrapped/medium/after/start#box.height}}: the first line's box is {{persona/wrapped/medium/after/start#parts.primary.box.width}} × {{persona/wrapped/medium/after/start#parts.primary.box.height}} (`white-space: {{persona/wrapped/medium/after/start#parts.primary.style.whiteSpace}}`) and the second's {{persona/wrapped/medium/after/start#parts.secondary.box.width}} × {{persona/wrapped/medium/after/start#parts.secondary.box.height}} at y={{persona/wrapped/medium/after/start#parts.secondary.box.y}}. Below the avatar the lines are {{persona/wrapped/medium/below/start#parts.primary.box.width}}px wide and centred (`text-align: {{persona/wrapped/medium/below/start#parts.primary.style.textAlign}}`).",
  ],
  Render,
};
