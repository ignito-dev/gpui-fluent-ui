import * as React from 'react';
import {
  Tag, TagGroup, InteractionTag, InteractionTagPrimary, InteractionTagSecondary, Avatar,
  Menu, MenuItem, MenuList, MenuPopover, MenuTrigger, Overflow, OverflowItem, useIsOverflowItemVisible, useOverflowMenu,
} from '@fluentui/react-components';
import { DocumentFilled, DocumentRegular, bundleIcon } from '@fluentui/react-icons';
import { CoreCase as Case, Group } from '../shell.jsx';
import { STATES, forceFor } from '../force.js';

const SIZES = ['extra-small', 'small', 'medium'];
const APPEARANCES = ['filled', 'outline', 'brand'];

/* An InteractionTag's icon is bundled, as Fluent's Appearance and Selected
 * stories bundle theirs: an outline tag's primary button shows the filled
 * glyph while it is hovered or pressed. A plain Tag's icon is not, as in
 * every Tag story. */
const Document = bundleIcon(DocumentFilled, DocumentRegular);

/* The parts Fluent's own stories add to a tag (Tag and InteractionTag,
 * stories Media, SecondaryText and Selected; TagGroup, story WithOverflow),
 * composed as those stories compose them. The names are invented. */
const PERSON = 'Mira Castell';
const ROLE = 'Designer';
const DETAIL = '12 files';
const SHAPES = ['rounded', 'circular'];

/** The avatar of the Media story: a person by their initials, with a presence badge. */
const avatar = (name, status) => <Avatar name={name} badge={{ status }} />;

/**
 * One case of a tag with media, a second line, or both. `form` is what the
 * tag is: `tag`, `dismissible` (a Tag that removes itself), `interaction`
 * (an InteractionTag of one button) or `split` (one with a secondary button,
 * whose primary takes the state).
 */
function partsCase(name, { form, size = 'medium', shape = 'rounded', state = 'rest', media, secondaryText, label }) {
  const disabled = state === 'disabled';
  const f = forceFor('self', state).root;
  const slots = {
    media: media ? avatar(PERSON, 'busy') : undefined,
    secondaryText,
  };
  if (form === 'tag' || form === 'dismissible') {
    return (
      <Case key={name} name={name}>
        <Tag data-case={name} size={size} shape={shape} disabled={disabled} {...slots} {...f}
          {...(form === 'dismissible' ? { dismissible: true, dismissIcon: { 'aria-label': `Remove ${label}` } } : {})}>{label}</Tag>
      </Case>
    );
  }
  return (
    <Case key={name} name={name}>
      <InteractionTag data-case={name} data-case-pad="4" size={size} shape={shape} disabled={disabled}>
        <InteractionTagPrimary hasSecondaryAction={form === 'split'} {...slots} {...f}>{label}</InteractionTagPrimary>
        {form === 'split' && <InteractionTagSecondary aria-label={`Remove ${label}`} />}
      </InteractionTag>
    </Case>
  );
}

const MEDIA_STATES = ['hover', 'pressed', 'focus', 'disabled'];

function MediaCases() {
  const sized = SIZES.flatMap((size) => SHAPES.flatMap((shape) => ['tag', 'interaction'].map((form) =>
    partsCase(`tag/media/${size}/${shape}/${form}/rest`, { form, size, shape, media: true, label: PERSON }))));
  const forms = [
    ...['rest', 'focus'].map((state) => ['dismissible', state]),
    ...MEDIA_STATES.map((state) => ['interaction', state]),
    ['split', 'rest'],
  ].map(([form, state]) => partsCase(`tag/media/medium/rounded/${form}/${state}`, { form, state, media: true, label: PERSON }));
  return [...sized, ...forms];
}

/** A second line, under the label: alone, after media, and in each dismissible form. */
const SECONDARY_FORMS = [
  ['tag', 'tag', false],
  ['tag-media', 'tag', true],
  ['dismissible-media', 'dismissible', true],
  ['interaction', 'interaction', false],
  ['interaction-media', 'interaction', true],
  ['split-media', 'split', true],
];

function SecondaryTextCases() {
  return SECONDARY_FORMS.map(([segment, form, media]) =>
    partsCase(`tag/secondary-text/medium/rounded/${segment}/rest`, {
      form, media, secondaryText: media ? ROLE : DETAIL, label: media ? PERSON : 'Reports',
    }));
}

/** The Selected story: a selected Tag with a glyph, a second line and its dismiss glyph, in each appearance. */
function SelectedCases() {
  return [
    ...APPEARANCES.map((appearance) => [appearance, 'rest']),
    ['filled', 'focus'],
  ].map(([appearance, state]) => {
    const name = `tag/selected/${appearance}/${state}`;
    return (
      <Case key={name} name={name}>
        <Tag data-case={name} selected appearance={appearance} secondaryText={DETAIL} icon={<DocumentRegular />}
          dismissible dismissIcon={{ 'aria-label': 'Remove Reports' }} {...forceFor('self', state).root}>Reports</Tag>
      </Case>
    );
  });
}

/* The WithOverflow story: InteractionTags with media and a second line in a
 * TagGroup under Overflow, the hidden ones listed by a Menu whose trigger is
 * an InteractionTag reading "+N". The group is the case, in a box of a fixed
 * width; the "+N" button is the part `trigger` and takes the case's state,
 * and each tag is the part `person-<index>`, which a hidden tag has no box
 * for. */
const PEOPLE = [
  'Mira Castell', 'Jonas Petrov', 'Aiko Tanabe', 'Lucia Ferrand', 'Omar Haddad', 'Priya Raman',
  'Tomas Lindqvist', 'Nadia Okafor', 'Henrik Voss', 'Carmen Duarte', 'Felix Abernathy',
];
const OVERFLOW_WIDTH = 560;

function OverflowMenuItem({ name }) {
  const visible = useIsOverflowItemVisible(name);
  if (visible) return null;
  return (
    <MenuItem>
      <Tag as="span" media={avatar(name, 'available')} secondaryText="Available">{name}</Tag>
    </MenuItem>
  );
}

function OverflowMenu({ state }) {
  const { ref, isOverflowing, overflowCount } = useOverflowMenu();
  if (!isOverflowing) return null;
  return (
    <InteractionTag>
      <Menu>
        <MenuTrigger disableButtonEnhancement>
          <InteractionTagPrimary ref={ref} data-part="trigger" aria-label={`${overflowCount} more tags`}
            {...forceFor('self', state).root}>{`+${overflowCount}`}</InteractionTagPrimary>
        </MenuTrigger>
        <MenuPopover>
          <MenuList>{PEOPLE.map((name) => <OverflowMenuItem key={name} name={name} />)}</MenuList>
        </MenuPopover>
      </Menu>
    </InteractionTag>
  );
}

function OverflowCases() {
  return ['rest', 'hover', 'pressed', 'focus'].map((state) => {
    const name = `tag/overflow/${state}`;
    return (
      <Case key={name} name={name}>
        <div style={{ width: OVERFLOW_WIDTH }}>
          <Overflow minimumVisible={2} padding={60}>
            <TagGroup data-case={name} data-case-pad="4" style={{ display: 'flex' }} aria-label="People">
              {PEOPLE.map((person, index) => (
                <OverflowItem key={person} id={person}>
                  <InteractionTag data-part={`person-${index}`}>
                    <InteractionTagPrimary media={avatar(person, 'available')} secondaryText="Available">{person}</InteractionTagPrimary>
                  </InteractionTag>
                </OverflowItem>
              ))}
              <OverflowMenu state={state} />
            </TagGroup>
          </Overflow>
        </div>
      </Case>
    );
  });
}

function Render() {
  return [...APPEARANCES.map((appearance) => (
    <Group key={appearance} title={`Tag · ${appearance}`}>
      {SIZES.flatMap((size) => ['rounded', 'circular'].flatMap((shape) =>
        ['label', 'icon', 'dismissible', 'primary', 'secondary', 'selected'].flatMap((kind) => {
          const passive = kind === 'label' || kind === 'icon';
          return (passive ? ['rest', 'disabled'] : STATES).map((state) => {
            const name = `tag/${appearance}/${size}/${shape}/${kind}/${state}`;
            const disabled = state === 'disabled';
            const f = forceFor('self', state).root;
            return (
              <Case key={name} name={name}>
                {passive || kind === 'dismissible'
                  ? <Tag data-case={name} appearance={appearance} size={size} shape={shape}
                      disabled={disabled} icon={kind === 'icon' ? <DocumentRegular /> : undefined}
                      dismissible={kind === 'dismissible'} dismissIcon={{ 'aria-label': 'Remove Reports' }} {...f}>Reports</Tag>
                  : <InteractionTag data-case={name} data-case-pad="4" appearance={appearance} size={size} shape={shape}
                      disabled={disabled} selected={kind === 'selected'}>
                      <InteractionTagPrimary icon={<Document />} hasSecondaryAction={kind !== 'primary'}
                        {...(kind !== 'secondary' ? f : {})}>Reports</InteractionTagPrimary>
                      {kind !== 'primary' && <InteractionTagSecondary aria-label="Remove Reports" {...(kind === 'secondary' ? f : {})} />}
                    </InteractionTag>}
              </Case>
            );
          });
        }),
      ))}
      {SIZES.map((size) => {
        const name = `tag/group/${appearance}/${size}/rest`;
        return (
          <Case key={name} name={name}>
            <TagGroup data-case={name} data-case-pad="4" appearance={appearance} size={size} aria-label="Labels"
              onDismiss={() => {}}>
              <Tag data-part="first" value="draft" dismissible dismissIcon={{ 'aria-label': 'remove' }}>Draft</Tag>
              <Tag data-part="second" value="reports" dismissible dismissIcon={{ 'aria-label': 'remove' }} icon={<DocumentRegular />}>Reports</Tag>
              <Tag data-part="third" value="archive" dismissible dismissIcon={{ 'aria-label': 'remove' }} disabled>Archive</Tag>
            </TagGroup>
          </Case>
        );
      })}
    </Group>
  )),
  <Group key="media" title="Tag · media (an Avatar)">{MediaCases()}</Group>,
  <Group key="secondary-text" title="Tag · secondary text">{SecondaryTextCases()}</Group>,
  <Group key="selected" title="Tag · selected (the Selected story)">{SelectedCases()}</Group>,
  <Group key="overflow" column title="TagGroup · overflow (the WithOverflow story)">{OverflowCases()}</Group>,
  ];
}

const sample = 'tag/filled/medium/rounded/dismissible';
export default {
  id: 'tag',
  component: 'Tag',
  parts: {
    icon: '.fui-Tag__icon, .fui-InteractionTagPrimary__icon', primaryText: '.fui-Tag__primaryText, .fui-InteractionTagPrimary__primaryText',
    dismissIcon: '.fui-Tag__dismissIcon', primary: '.fui-InteractionTagPrimary', secondary: '.fui-InteractionTagSecondary',
    media: '.fui-Tag__media, .fui-InteractionTagPrimary__media', avatar: '.fui-Avatar', initials: '.fui-Avatar__initials',
    badge: '.fui-PresenceBadge',
    secondaryText: '.fui-Tag__secondaryText, .fui-InteractionTagPrimary__secondaryText',
  },
  grammar: [
    ['tag/<appearance>/<size>/<shape>/<form>/<state>', 'Filled, outline or brand, from extra-small through medium, rounded or circular. Tag forms are label, icon and dismissible. InteractionTag cases target the primary or secondary button or the primary of a selected split tag.'],
    ['tag/group/<appearance>/<size>/rest', 'A TagGroup with two removable tags and a disabled tag.'],
    ['tag/media/<size>/<shape>/<form>/<state>', 'A filled tag whose media is an Avatar with a busy presence badge, as the Media stories compose it. Form tag or interaction at every size and shape; at medium rounded also dismissible, split (an InteractionTag with a secondary button) and the interaction states.'],
    ['tag/secondary-text/medium/rounded/<form>/rest', 'A second line under the label, as the SecondaryText stories compose it: tag, tag-media, dismissible-media, interaction, interaction-media, split-media.'],
    ['tag/selected/<appearance>/<state>', 'The Selected story: a selected dismissible Tag with an icon and a second line.'],
    ['tag/overflow/<state>', 'The TagGroup WithOverflow story in a 560px box: InteractionTags with media and a second line, the hidden ones behind an InteractionTag reading +N (part trigger), which takes the state.'],
  ],
  states: 'Media, secondary-text and selected cases take their state on the root of a Tag or the primary button of an InteractionTag; overflow cases on the +N button. Passive tags have rest and disabled appearances. Dismissible Tag takes pointer and keyboard state on the root. InteractionTag takes them on the named button, and propagates its real disabled and selected props.',
  fidelity: [{ rest: sample + '/rest', hover: sample + '/hover', pressed: sample + '/pressed', focus: sample + '/focus' }],
  notes: [
    "**A dismissible Tag and a split InteractionTag have different targets.** The dismissible Tag is {{tag/filled/medium/rounded/dismissible/rest#box.width}}px wide with the glyph inside the root button. The split form has a {{tag/filled/medium/rounded/secondary/rest#parts.primary.box.width}}px primary button and a {{tag/filled/medium/rounded/secondary/rest#parts.secondary.box.width}}px secondary button.",
    "**Selection paints both sides of the split.** A selected filled InteractionTag uses `{{tag/filled/medium/rounded/selected/rest#parts.primary.style.backgroundColor}}` on the primary and `{{tag/filled/medium/rounded/selected/rest#parts.secondary.style.backgroundColor}}` on the secondary. The icon inherits `{{tag/filled/medium/rounded/selected/rest#parts.icon.style.color}}`.",
    "**Media sits flush.** With an Avatar the tag drops its start padding: the media slot is {{tag/media/medium/rounded/tag/rest#parts.media.box.width}}px wide at medium, a {{tag/media/medium/rounded/tag/rest#parts.avatar.box.width}}px avatar after 1px, and {{tag/media/extra-small/rounded/tag/rest#parts.avatar.box.width}}px at extra small. A rounded tag's avatar is square, radius {{tag/media/medium/rounded/tag/rest#parts.avatar.style.borderTopLeftRadius}}.",
    "**A second line shrinks the first.** With secondary text the label is caption 1, {{tag/secondary-text/medium/rounded/tag/rest#parts.primaryText.style.fontSize}} on {{tag/secondary-text/medium/rounded/tag/rest#parts.primaryText.style.lineHeight}}, pulled up by {{tag/secondary-text/medium/rounded/tag/rest#parts.primaryText.style.marginTop}}; the second line is {{tag/secondary-text/medium/rounded/tag/rest#parts.secondaryText.style.fontSize}} on {{tag/secondary-text/medium/rounded/tag/rest#parts.secondaryText.style.lineHeight}} at y={{tag/secondary-text/medium/rounded/tag/rest#parts.secondaryText.box.y}}.",
    "**Corners come from shape and size.** A medium rounded label has radius {{tag/filled/medium/rounded/label/rest#style.borderTopLeftRadius}} and its circular counterpart has {{tag/filled/medium/circular/label/rest#style.borderTopLeftRadius}}. The icon slot spans {{tag/filled/medium/rounded/icon/rest#parts.icon.box.width}}px including its spacing.",
  ],
  Render,
};
