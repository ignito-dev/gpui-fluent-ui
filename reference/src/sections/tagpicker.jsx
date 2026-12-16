import * as React from 'react';
import {
  Avatar, Button, Field, Tag, TagPicker, TagPickerButton, TagPickerControl, TagPickerGroup, TagPickerInput,
  TagPickerList, TagPickerOption, TagPickerOptionGroup,
} from '@fluentui/react-components';
import { ChevronDownRegular } from '@fluentui/react-icons';
import { CoreCase as Case, Group, Stage } from '../shell.jsx';
import { FIELD_STATES, forceFor } from '../force.js';
import { backdropFor } from '../backdrop.js';

const APPEARANCES = ['outline', 'underline', 'filled-darker', 'filled-lighter'];
const SIZES = ['medium', 'large', 'extra-large'];
const OPTIONS = [['alex', 'Alex Morgan'], ['sam', 'Sam Patel'], ['robin', 'Robin Green'], ['casey', 'Casey Lee']];
// Fluent's stories give every avatar `color="colorful"`, a colour picked by a
// hash of the name. These are named colours instead, one a person, so the
// cases do not rest on the hash.
const COLORS = { alex: 'lavender', sam: 'marigold', robin: 'seafoam', casey: 'cranberry' };
const SECONDARY = 'Full time';
const SELECTED = { tags: ['alex', 'sam'], tag: ['alex'], wrapped: ['alex', 'sam', 'robin', 'casey'] };

/*
 * `media` and `secondary` give each option an Avatar and a second line, as
 * Fluent's TagPicker stories compose their options (a square Avatar; the
 * Grouped story adds a second line), and `media` gives each tag an Avatar, as
 * every story's selected Tag has. `action` is the SecondaryAction story's
 * small transparent Button in the control's `secondaryAction` slot. `grouped`
 * splits the options into two `TagPickerOptionGroup`s; otherwise they sit
 * directly in `TagPickerList`, as the Default story lists them.
 */
function Picker({ name, appearance, size, content, validation, state, variant = 'editable', popup, optionState, grouped, media, secondary, action }) {
  const f = forceFor('field', state);
  const backdrop = popup ? { body: undefined, root: {} } : backdropFor(appearance);
  const selected = SELECTED[content] || [];
  const renderOption = ([value, text], i) => (
    <TagPickerOption key={value} value={value} data-part={`option${i + 1}`}
      media={media ? <Avatar shape="square" aria-hidden name={text} color={COLORS[value]} /> : undefined}
      secondaryContent={secondary ? SECONDARY : undefined}
      {...(i === 2 ? forceFor('self', optionState).root : {})}
      data-force-attr={i === 2 && optionState === 'focus' ? 'data-activedescendant-focusvisible' : undefined}>
      {text}
    </TagPickerOption>
  );
  const control = (
    <TagPicker open={!!popup} disableAutoFocus appearance={appearance} size={size} selectedOptions={selected} disabled={state === 'disabled'}>
      <TagPickerControl {...f.root} {...backdrop.root} data-case={popup ? undefined : name} data-part={popup ? 'trigger' : undefined}
        data-part-of={popup ? name : undefined} aria-invalid={validation === 'invalid' ? true : undefined}
        {...(action ? {
          secondaryAction: <Button appearance="transparent" size="small" shape="rounded">Clear all</Button>,
          // A slot object replaces the chevron Fluent puts in by default, so it
          // is given again.
          expandIcon: { 'data-part': 'chevron', children: <ChevronDownRegular /> },
        } : {})}>
        <TagPickerGroup aria-label="Selected people">
          {selected.map((value, i) => (
            <Tag key={value} shape="rounded" data-part={`tag${i + 1}`} value={value} dismissible
              media={media ? <Avatar aria-hidden name={OPTIONS[i][1]} color={COLORS[value]} /> : undefined}
              dismissIcon={{ 'aria-label': `Remove ${OPTIONS[i][1]}` }}>{OPTIONS[i][1]}</Tag>
          ))}
        </TagPickerGroup>
        {variant === 'select-only'
          ? <TagPickerButton aria-label="People" {...f.inner}>{selected.length ? null : 'Choose people'}</TagPickerButton>
          : <TagPickerInput aria-label="People" placeholder={selected.length ? '' : 'Add people'} readOnly={state === 'readonly'}
              aria-invalid={validation === 'invalid' ? true : undefined} {...f.inner} />}
      </TagPickerControl>
      <TagPickerList data-case={popup ? name : undefined} data-case-pad="18">
        {grouped
          ? [['People', 0, 2], ['Guests', 2, 4]].map(([label, from, to], group) => (
            <TagPickerOptionGroup key={label} label={label} data-part={group ? 'optionGroupSecond' : undefined}>
              {OPTIONS.slice(from, to).map((entry, at) => renderOption(entry, from + at))}
            </TagPickerOptionGroup>
          ))
          : OPTIONS.map(renderOption)}
      </TagPickerList>
    </TagPicker>
  );
  return validation === 'invalid'
    ? <Field validationState="error" {...(backdrop.body ? {} : { label: 'People', validationMessage: 'Choose a person.' })}>{control}</Field>
    : control;
}

function Render() {
  return (
    <>
      {APPEARANCES.map((appearance) => (
        <Group key={appearance} title={`TagPicker · ${appearance}`}>
          {SIZES.flatMap((size) => ['empty', 'tags'].flatMap((content) => ['valid', 'invalid'].flatMap((validation) =>
            FIELD_STATES.map((state) => {
              const name = `tagpicker/${appearance}/${size}/${content}/${validation}/${state}`;
              const backdrop = backdropFor(appearance);
              return <Case key={name} name={name} bodyStyle={{ width: 300, ...backdrop.body }}><Picker {...{ name, appearance, size, content, validation, state }} /></Case>;
            }),
          )))}
        </Group>
      ))}
      <Group title="Select-only button">
        {SIZES.flatMap((size) => FIELD_STATES.filter((state) => state !== 'readonly').map((state) => {
          const name = `tagpicker/button/${size}/${state}`;
          return <Case key={name} name={name} bodyStyle={{ width: 300 }}><Picker name={name} appearance="outline" variant="select-only" {...{ size, state }} /></Case>;
        }))}
      </Group>
      <Group title="Open listbox">
        {SIZES.flatMap((size) => ['rest', 'hover', 'pressed', 'focus'].map((optionState) => {
          const name = `tagpicker/listbox/${size}/${optionState}`;
          return <Stage key={name} name={name} width={338} height={360} padding={18}>
            <div style={{ width: 300 }}>
              <Picker name={name} appearance="outline" content="tags" popup media {...{ size, optionState }} />
            </div>
          </Stage>;
        }))}
        {['medium'].map((size) => {
          // Two groups, composed as Fluent's Grouped story (square Avatars and
          // a second line): Fluent draws a line after a group that is not the
          // list's last child.
          const name = `tagpicker/listbox-grouped/${size}/rest`;
          return <Stage key={name} name={name} width={338} height={420} padding={18}>
            <div style={{ width: 300 }}>
              <Picker name={name} appearance="outline" content="tags" popup grouped media secondary optionState="rest" {...{ size }} />
            </div>
          </Stage>;
        })}
      </Group>
      <Group title="Secondary action">
        {[...SIZES.map((size) => [size, 'tag']), ['medium', 'wrapped']].map(([size, content]) => {
          const name = `tagpicker/secondary-action/${size}/${content}/rest`;
          return <Case key={name} name={name} bodyStyle={{ width: 400 }}>
            <Picker name={name} appearance="outline" media action {...{ size, content }} />
          </Case>;
        })}
      </Group>
      <Group title="Options with media and a second line">
        {/* No story gives an option a second line without media, and
            Fluent's grid would put it beside the text, not under it. */}
        {[
          ['media', ['rest', 'hover']],
          ['media-secondary', ['rest', 'hover', 'pressed', 'focus']],
        ].flatMap(([form, states]) => states.map((optionState) => {
          const name = `tagpicker/listbox-option/${form}/${optionState}`;
          const media = true;
          const secondary = form === 'media-secondary';
          return <Stage key={name} name={name} width={338} height={360} padding={18}>
            <div style={{ width: 300 }}>
              <Picker name={name} appearance="outline" size="medium" content="tags" popup {...{ optionState, media, secondary }} />
            </div>
          </Stage>;
        }))}
      </Group>
    </>
  );
}

const sample = 'tagpicker/outline/medium/empty/valid';
export default {
  id: 'tagpicker',
  component: 'TagPicker',
  fitViewport: true,
  parts: {
    input: '.fui-TagPickerInput', button: '.fui-TagPickerButton', group: '.fui-TagPickerGroup',
    focusLine: '.fui-TagPickerControl::after', dismiss: '.fui-Tag__dismissIcon',
    optionGroup: '.fui-TagPickerOptionGroup', media: '.fui-TagPickerOption__media',
    optionFocus: '[data-part=option3]::after',
    groupDivider: '.fui-TagPickerOptionGroup::after',
    // Only the cases below that compose them have these.
    secondaryAction: '.fui-TagPickerControl__secondaryAction', tagMedia: '.fui-Tag__media',
    avatar: '.fui-Avatar', secondaryContent: '.fui-TagPickerOption__secondaryContent',
  },
  grammar: [
    ['tagpicker/<appearance>/<size>/<content>/<validation>/<state>', 'An editable control at 300px. Outline, underline, filled-darker or filled-lighter; medium, large or extra-large; empty or two selected tags; valid or invalid.'],
    ['tagpicker/button/<size>/<state>', 'The select-only TagPickerButton inside the control.'],
    ['tagpicker/listbox/<size>/<state>', 'An open surface composed as the Default story: four flat options with square Avatars, two selected tags with Avatars in the trigger (outside part `trigger`), and the third option taking the state.'],
    ['tagpicker/secondary-action/<size>/<content>/rest', 'The SecondaryAction story at 400px: a small transparent rounded Button reading Clear all in the control’s `secondaryAction` slot, beside the expand icon (part `chevron`), and tags with an Avatar as media. Content `tag` is one tag at every size; `wrapped` is four, on two lines, at medium.'],
    ['tagpicker/listbox-option/<form>/<state>', 'An open surface of four options with no group, as the stories list them, at medium, the third taking the state. Form `media` gives each option a square Avatar; `media-secondary` adds a second line (part `secondaryContent`, the first option’s), as most stories do. Part `avatar` is the first option’s Avatar. The two selected tags have avatars where the options do.'],
    ['tagpicker/listbox-grouped/<size>/rest', 'The Grouped story at medium: two groups of two options, each option with a square Avatar and a second line (`secondaryContent`). Part `groupDivider` is the line Fluent draws after a group that is not the list’s last child, and `optionGroupSecond` the group after it.'],
  ],
  states: 'Focus within paints the control underline. Open, selected and disabled state use Fluent props. The option focus case uses Fluent’s active-descendant focus attribute. Read-only applies to the editable input.',
  fidelity: [{ rest: sample + '/rest', hover: sample + '/hover', focus: sample + '/focus', target: 'input', focusTarget: 'input' }],
  notes: [
    "**The tags consume space inside the input frame.** The medium outline input goes from {{tagpicker/outline/medium/empty/valid/rest#parts.input.box.width}}px empty to {{tagpicker/outline/medium/tags/valid/rest#parts.input.box.width}}px with two tags. The first tag starts at x={{tagpicker/outline/medium/tags/valid/rest#parts.tag1.box.x}} and is {{tagpicker/outline/medium/tags/valid/rest#parts.tag1.box.height}}px tall.",
    "**The popup is sized against the full control.** Its width is {{tagpicker/listbox/medium/rest#box.width}}px and the control width is {{tagpicker/listbox/medium/rest#parts.trigger.box.width}}px. The trigger top is y={{tagpicker/listbox/medium/rest#parts.trigger.box.y}} relative to the popup.",
    "**Active-descendant focus belongs to the option.** It draws a {{tagpicker/listbox/medium/focus#parts.optionFocus.style.borderTopWidth}} stroke in `{{tagpicker/listbox/medium/focus#parts.optionFocus.style.borderTopColor}}`, offset {{tagpicker/listbox/medium/focus#parts.optionFocus.style.left}} from the option.",
    "**A line follows a group that is not the list’s last child, and none follows the last.** It is the group’s `::after`: a {{tagpicker/listbox-grouped/medium/rest#parts.groupDivider.style.borderBottomWidth}} `{{tagpicker/listbox-grouped/medium/rest#parts.groupDivider.style.borderBottomColor}}` bottom border under {{tagpicker/listbox-grouped/medium/rest#parts.groupDivider.style.paddingBottom}} of padding, with side margins of {{tagpicker/listbox-grouped/medium/rest#parts.groupDivider.style.marginLeft}} that carry it across the list’s padding and {{tagpicker/listbox-grouped/medium/rest#parts.groupDivider.style.marginBottom}} below it. The first group is {{tagpicker/listbox-grouped/medium/rest#parts.optionGroup.box.height}}px tall and the second starts at y={{tagpicker/listbox-grouped/medium/rest#parts.optionGroupSecond.box.y}}.",
    "**The secondary action takes room from the tags.** Fluent measures the aside (the action and the expand icon) and pads the control's end by its width: at medium the input is {{tagpicker/secondary-action/medium/tag/rest#parts.input.box.width}}px wide beside an action {{tagpicker/secondary-action/medium/tag/rest#parts.secondaryAction.box.width}}px wide at x={{tagpicker/secondary-action/medium/tag/rest#parts.secondaryAction.box.x}}. The action is as tall as the control's content ({{tagpicker/secondary-action/medium/tag/rest#parts.secondaryAction.box.height}}px), and with two lines of tags it is {{tagpicker/secondary-action/medium/wrapped/rest#parts.secondaryAction.box.height}}px, its text centred in it, while the chevron stays on the first line.",
    "**A second line turns the option into a grid.** The media spans both rows and the second line is caption 1 under the text: an option with a 32px avatar is {{tagpicker/listbox-option/media/rest#parts.option1.box.height}}px tall, and with a second line {{tagpicker/listbox-option/media-secondary/rest#parts.option1.box.height}}px, the avatar centred across both lines.",
  ],
  Render,
};
