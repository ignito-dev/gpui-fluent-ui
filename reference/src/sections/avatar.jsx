import * as React from 'react';
import { Avatar } from '@fluentui/react-components';
import { CoreCase as Case, Group } from '../shell.jsx';

/* Avatar. Not interactive. The active ring is the root's ::before and the
 * active shadow its ::after; the badge is a PresenceBadge. */

const SIZES = [16, 20, 24, 28, 32, 36, 40, 48, 56, 64, 72, 96, 120, 128];
const SHAPES = ['circular', 'square'];
const NAMED = [
  'dark-red', 'cranberry', 'red', 'pumpkin', 'peach', 'marigold', 'gold', 'brass', 'brown', 'forest',
  'seafoam', 'dark-green', 'light-teal', 'teal', 'steel', 'blue', 'royal-blue', 'cornflower', 'navy', 'lavender',
  'purple', 'grape', 'lilac', 'pink', 'magenta', 'plum', 'beige', 'mink', 'platinum', 'anchor',
];
const STATUSES = ['available', 'away', 'busy', 'do-not-disturb', 'offline', 'out-of-office', 'unknown', 'blocked'];

// A picture that needs no network and no file: two flat colours.
const IMAGE =
  'data:image/svg+xml;utf8,' +
  encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128"><rect width="128" height="128" fill="#2a6f97"/><circle cx="64" cy="52" r="24" fill="#f4d58d"/><rect x="24" y="84" width="80" height="60" rx="30" fill="#f4d58d"/></svg>');

const contentProps = (content) =>
  content === 'initials' ? { name: 'Ada Lovelace' } : content === 'image' ? { name: 'Ada Lovelace', image: { src: IMAGE } } : {};

function avatar(name, props) {
  return (
    <Case key={name} name={name} bodyStyle={{ padding: 8 }}>
      <Avatar data-case={name} data-case-pad="8" {...props} />
    </Case>
  );
}

function Render() {
  return (
    <>
      {['initials', 'icon', 'image'].flatMap((content) =>
        SHAPES.map((shape) => (
          <Group key={`${content}-${shape}`} title={`Avatar · ${content} · shape=${shape}`}>
            {SIZES.map((size) => avatar(`avatar/${content}/${shape}/${size}`, { ...contentProps(content), shape, size }))}
          </Group>
        )),
      )}
      <Group title="Avatar · color (size 32, initials)">
        {['neutral', 'brand', ...NAMED].map((color) => avatar(`avatar/color/${color}/initials`, { name: 'Ada Lovelace', color }))}
      </Group>
      <Group title="Avatar · color (size 32, icon)">
        {['neutral', 'brand', ...NAMED].map((color) => avatar(`avatar/color/${color}/icon`, { color }))}
      </Group>
      {['ring', 'shadow', 'ring-shadow'].map((appearance) => (
        <Group key={appearance} title={`Avatar · active · activeAppearance=${appearance}`}>
          {SIZES.map((size) => avatar(`avatar/activity/active-${appearance}/${size}`, { name: 'Ada Lovelace', size, active: 'active', activeAppearance: appearance }))}
        </Group>
      ))}
      <Group title="Avatar · inactive">
        {SIZES.map((size) => avatar(`avatar/activity/inactive/${size}`, { name: 'Ada Lovelace', size, active: 'inactive' }))}
      </Group>
      <Group title="Avatar · active, square (ring-shadow)">
        {[32, 64].map((size) => avatar(`avatar/activity/active-ring-shadow-square/${size}`, { name: 'Ada Lovelace', size, shape: 'square', active: 'active', activeAppearance: 'ring-shadow' }))}
      </Group>
      <Group title="Avatar · badge, status=available, every size">
        {SIZES.map((size) => avatar(`avatar/badge/available/${size}`, { name: 'Ada Lovelace', size, badge: { status: 'available' } }))}
      </Group>
      <Group title="Avatar · badge, every status (sizes 32 and 96)">
        {[32, 96].flatMap((size) =>
          STATUSES.filter((s) => s !== 'available').map((status) => avatar(`avatar/badge/${status}/${size}`, { name: 'Ada Lovelace', size, badge: { status } })),
        )}
      </Group>
      <Group title="Avatar · badge and active ring together">
        {[32, 64].map((size) => avatar(`avatar/badge/available-active-ring/${size}`, { name: 'Ada Lovelace', size, active: 'active', badge: { status: 'available' } }))}
        {[32, 64].map((size) => avatar(`avatar/badge/available-square/${size}`, { name: 'Ada Lovelace', size, shape: 'square', badge: { status: 'available' } }))}
      </Group>
    </>
  );
}

export default {
  id: 'avatar',
  component: 'Avatar',
  summary: 'Initials come from the name `Ada Lovelace`. The image is an inline SVG. Every PNG is padded by 8px so the active ring and shadow are inside it.',
  parts: {
    initials: '.fui-Avatar__initials',
    icon: '.fui-Avatar__icon',
    image: '.fui-Avatar__image',
    badge: '.fui-Avatar__badge',
    badgeIcon: '.fui-PresenceBadge__icon',
    ring: '.fui-Avatar::before',
    shadow: '.fui-Avatar::after',
  },
  grammar: [
    ['avatar/<content>/<shape>/<size>', 'content ∈ `initials`, `icon` (the default person icon, no name), `image`; shape ∈ `circular`, `square`; size ∈ `16`, `20`, `24`, `28`, `32`, `36`, `40`, `48`, `56`, `64`, `72`, `96`, `120`, `128`. color = `neutral`'],
    ['avatar/color/<color>/<initials\\|icon>', 'size 32, circular. color ∈ `neutral`, `brand` and the 30 named colours'],
    ['avatar/activity/<activity>/<size>', 'activity ∈ `active-ring`, `active-shadow`, `active-ring-shadow` (`active="active"` with each `activeAppearance`), `inactive` (`active="inactive"`); every size. `active-ring-shadow-square` at 32 and 64'],
    ['avatar/badge/<status>/<size>', 'a `PresenceBadge`. status `available` at every size; `away`, `busy`, `do-not-disturb`, `offline`, `out-of-office`, `unknown`, `blocked` at 32 and 96; `available-active-ring` and `available-square` at 32 and 64'],
  ],
  states: 'None. An Avatar is not interactive. `active` / `inactive` are the real `active` prop.',
  notes: [
    "**The root has no fill. The coloured disc is the `initials` (or `icon`) child, absolutely positioned over it.** Root: `display: {{avatar/initials/circular/32#style.display}}`, {{avatar/initials/circular/32#box.width}}x{{avatar/initials/circular/32#box.height}}, background `{{avatar/initials/circular/32#style.backgroundColor}}`. Initials: {{avatar/initials/circular/32#parts.initials.box.width}}x{{avatar/initials/circular/32#parts.initials.box.height}}, `position: {{avatar/initials/circular/32#parts.initials.style.position}}`, background `{{avatar/initials/circular/32#parts.initials.style.backgroundColor}}`, text `{{avatar/initials/circular/32#parts.initials.style.color}}`, weight {{avatar/initials/circular/32#parts.initials.style.fontWeight}}, with a {{avatar/initials/circular/32#parts.initials.style.borderTopWidth}} border that is `{{avatar/initials/circular/32#parts.initials.style.borderTopColor}}` here and `{{high-contrast:avatar/initials/circular/32#parts.initials.style.borderTopColor}}` in high contrast.",
    "**Initials do not scale with the avatar; they step.** Font size by avatar size: 16 → {{avatar/initials/circular/16#parts.initials.style.fontSize|px}}, 20 → {{avatar/initials/circular/20#parts.initials.style.fontSize|px}}, 24 → {{avatar/initials/circular/24#parts.initials.style.fontSize|px}}, 28 → {{avatar/initials/circular/28#parts.initials.style.fontSize|px}}, 32 → {{avatar/initials/circular/32#parts.initials.style.fontSize|px}}, 36 → {{avatar/initials/circular/36#parts.initials.style.fontSize|px}}, 40 → {{avatar/initials/circular/40#parts.initials.style.fontSize|px}}, 48 → {{avatar/initials/circular/48#parts.initials.style.fontSize|px}}, 56 → {{avatar/initials/circular/56#parts.initials.style.fontSize|px}}, 64 → {{avatar/initials/circular/64#parts.initials.style.fontSize|px}}, 72 → {{avatar/initials/circular/72#parts.initials.style.fontSize|px}}, 96 → {{avatar/initials/circular/96#parts.initials.style.fontSize|px}}, 120 → {{avatar/initials/circular/120#parts.initials.style.fontSize|px}}, 128 → {{avatar/initials/circular/128#parts.initials.style.fontSize|px}}. The line height equals the font size.",
    "**The person icon steps too, on different boundaries**: 16 → {{avatar/icon/circular/16#parts.icon.style.fontSize|px}}, 20 → {{avatar/icon/circular/20#parts.icon.style.fontSize|px}}, 24 → {{avatar/icon/circular/24#parts.icon.style.fontSize|px}}, 28 → {{avatar/icon/circular/28#parts.icon.style.fontSize|px}}, 32 → {{avatar/icon/circular/32#parts.icon.style.fontSize|px}}, 36 → {{avatar/icon/circular/36#parts.icon.style.fontSize|px}}, 40 → {{avatar/icon/circular/40#parts.icon.style.fontSize|px}}, 48 → {{avatar/icon/circular/48#parts.icon.style.fontSize|px}}, 56 → {{avatar/icon/circular/56#parts.icon.style.fontSize|px}}, 64 → {{avatar/icon/circular/64#parts.icon.style.fontSize|px}}, 72 → {{avatar/icon/circular/72#parts.icon.style.fontSize|px}}, 96 → {{avatar/icon/circular/96#parts.icon.style.fontSize|px}}, 120 → {{avatar/icon/circular/120#parts.icon.style.fontSize|px}}, 128 → {{avatar/icon/circular/128#parts.icon.style.fontSize|px}}.",
    "**A square avatar's radius depends on its size**: 16 → {{avatar/initials/square/16#style.borderTopLeftRadius|px}}, 20 → {{avatar/initials/square/20#style.borderTopLeftRadius|px}}, 24 → {{avatar/initials/square/24#style.borderTopLeftRadius|px}}, 28 → {{avatar/initials/square/28#style.borderTopLeftRadius|px}}, 32 → {{avatar/initials/square/32#style.borderTopLeftRadius|px}}, 36 → {{avatar/initials/square/36#style.borderTopLeftRadius|px}}, 40 → {{avatar/initials/square/40#style.borderTopLeftRadius|px}}, 48 → {{avatar/initials/square/48#style.borderTopLeftRadius|px}}, 56 → {{avatar/initials/square/56#style.borderTopLeftRadius|px}}, 64 → {{avatar/initials/square/64#style.borderTopLeftRadius|px}}, 72 → {{avatar/initials/square/72#style.borderTopLeftRadius|px}}, 96 → {{avatar/initials/square/96#style.borderTopLeftRadius|px}}, 120 → {{avatar/initials/square/120#style.borderTopLeftRadius|px}}, 128 → {{avatar/initials/square/128#style.borderTopLeftRadius|px}}. Circular is {{avatar/initials/circular/32#style.borderTopLeftRadius}} (clamp it).",
    "**An image does not replace the initials.** With an image the initials are still rendered underneath (part `initials` is present in the `image` cases) and the `<img>` ({{avatar/image/circular/32#parts.image.box.width}}x{{avatar/image/circular/32#parts.image.box.height}}, `position: {{avatar/image/circular/32#parts.image.style.position}}`) covers them once loaded.",
    "**Colours come in pairs.** `neutral`: `{{avatar/color/neutral/initials#parts.initials.style.backgroundColor}}` with `{{avatar/color/neutral/initials#parts.initials.style.color}}` text. `brand`: `{{avatar/color/brand/initials#parts.initials.style.backgroundColor}}` with `{{avatar/color/brand/initials#parts.initials.style.color}}`. Each named colour is a light tint with a dark shade of the same hue, e.g. `dark-red` `{{avatar/color/dark-red/initials#parts.initials.style.backgroundColor}}` / `{{avatar/color/dark-red/initials#parts.initials.style.color}}`; dark theme swaps them (`{{dark:avatar/color/dark-red/initials#parts.initials.style.backgroundColor}}` / `{{dark:avatar/color/dark-red/initials#parts.initials.style.color}}`). All thirty are in the colour table.",
    "**The active ring is the root's `::before`, separated from the avatar by a gap as wide as the ring.** At 32: a {{avatar/activity/active-ring/32#before.borderTopWidth}} `{{avatar/activity/active-ring/32#before.borderTopColor}}` border with margin {{avatar/activity/active-ring/32#before.marginTop}}, so the ring's outer box is {{avatar/activity/active-ring/32#parts.ring.box.width}}x{{avatar/activity/active-ring/32#parts.ring.box.height}} at ({{avatar/activity/active-ring/32#parts.ring.box.x}}, {{avatar/activity/active-ring/32#parts.ring.box.y}}). Ring width by avatar size: 16 → {{avatar/activity/active-ring/16#before.borderTopWidth|px}}, 48 → {{avatar/activity/active-ring/48#before.borderTopWidth|px}}, 56 → {{avatar/activity/active-ring/56#before.borderTopWidth|px}}, 64 → {{avatar/activity/active-ring/64#before.borderTopWidth|px}}, 72 → {{avatar/activity/active-ring/72#before.borderTopWidth|px}}, 128 → {{avatar/activity/active-ring/128#before.borderTopWidth|px}}.",
    "**The active shadow is the root's `::after`** and grows with size: `{{avatar/activity/active-shadow/32#after.boxShadow}}` at 32, `{{avatar/activity/active-shadow/64#after.boxShadow}}` at 64, `{{avatar/activity/active-shadow/128#after.boxShadow}}` at 128. With ring and shadow together the shadow's box grows to the ring's (margin {{avatar/activity/active-ring-shadow/32#after.marginTop}}).",
    "**Inactive shrinks and fades the whole avatar**: `transform: {{avatar/activity/inactive/32#style.transform}}` (scale 0.875) and opacity {{avatar/activity/inactive/32#style.opacity}}. The measured box of a 32px inactive avatar is {{avatar/activity/inactive/32#box.width}}x{{avatar/activity/inactive/32#box.height}} because the box is read after the transform; its layout size is still {{avatar/activity/inactive/32#style.width}}.",
    "**A presence badge sits in the bottom-right corner and the avatar is cut away around it.** Badge size by avatar size: 16 → {{avatar/badge/available/16#parts.badge.box.width}}, 20 → {{avatar/badge/available/20#parts.badge.box.width}}, 24 → {{avatar/badge/available/24#parts.badge.box.width}}, 28 → {{avatar/badge/available/28#parts.badge.box.width}}, 32 → {{avatar/badge/available/32#parts.badge.box.width}}, 36 → {{avatar/badge/available/36#parts.badge.box.width}}, 40 → {{avatar/badge/available/40#parts.badge.box.width}}, 48 → {{avatar/badge/available/48#parts.badge.box.width}}, 56 → {{avatar/badge/available/56#parts.badge.box.width}}, 64 → {{avatar/badge/available/64#parts.badge.box.width}}, 72 → {{avatar/badge/available/72#parts.badge.box.width}}, 96 → {{avatar/badge/available/96#parts.badge.box.width}}, 120 → {{avatar/badge/available/120#parts.badge.box.width}}, 128 → {{avatar/badge/available/128#parts.badge.box.width}}. At 32 it is at ({{avatar/badge/available/32#parts.badge.box.x}}, {{avatar/badge/available/32#parts.badge.box.y}}). The cut-out is a `mask-image` on the initials, `{{avatar/badge/available/32#parts.initials.style.maskImage}}`: a transparent circle 1px larger than the badge all round. The badge itself is a `{{avatar/badge/available/32#parts.badge.style.backgroundColor}}` disc with a `{{avatar/badge/available/32#parts.badge.style.color}}` icon (`busy` is `{{avatar/badge/busy/32#parts.badge.style.color}}`).",
  ],
  Render,
};
