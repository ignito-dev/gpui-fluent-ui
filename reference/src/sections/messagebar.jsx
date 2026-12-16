import * as React from 'react';
import { Button, Link, MessageBar, MessageBarActions, MessageBarBody, MessageBarGroup, MessageBarTitle } from '@fluentui/react-components';
import { DismissRegular } from '@fluentui/react-icons';
import { CoreCase as Case, Group } from '../shell.jsx';
import { STATES, forceFor } from '../force.js';

const INTENTS = ['info', 'success', 'warning', 'error'];
const LAYOUTS = [['singleline', 'wide', 620], ['multiline', 'wide', 620], ['auto', 'wide', 620], ['auto', 'narrow', 290]];

function bar(intent, shape, layout, widthName, width, action, state) {
  const name = `messagebar/${intent}/${shape}/${layout}-${widthName}/${action}/${state}`;
  const props = { disabled: state === 'disabled', ...forceFor('self', state).root };
  return (
    <Case key={name} name={name} bodyStyle={{ width }}>
      <MessageBar data-case={name} data-case-pad="4" intent={intent} shape={shape} layout={layout}>
        <MessageBarBody>
          <MessageBarTitle>Sync update</MessageBarTitle>
          Review the latest changes. <Link href="#details" data-part="link">Details</Link>
        </MessageBarBody>
        {action !== 'none' && <MessageBarActions containerAction={
          <Button data-part="dismiss" appearance="transparent" aria-label="Dismiss"
            icon={<DismissRegular />} {...(action === 'dismiss' ? props : {})} />
        }>
          <Button data-part="action" size="small" {...(action === 'action' ? props : {})}>Review</Button>
        </MessageBarActions>}
      </MessageBar>
    </Case>
  );
}

/* A MessageBarGroup of two bars, as Fluent's Animation story composes one:
 * each bar a title, the message, a link and a dismiss button as its
 * container action. The group has no styles of its own; the story's border,
 * padding and gap are its own `className`, left out here, so these cases
 * hold how the group stacks its bars. */
function group(layout, widthName, width) {
  const name = `messagebar/group/${layout}-${widthName}`;
  return (
    <Case key={name} name={name} bodyStyle={{ width }}>
      <MessageBarGroup data-case={name} data-case-pad="4">
        {[['first', 'info'], ['second', 'warning']].map(([part, intent]) => (
          <MessageBar key={part} data-part={part} intent={intent} layout={layout}>
            <MessageBarBody>
              <MessageBarTitle>Sync update</MessageBarTitle>
              Review the latest changes. <Link href="#details">Details</Link>
            </MessageBarBody>
            <MessageBarActions containerAction={
              <Button data-part={`${part}Dismiss`} appearance="transparent" aria-label="Dismiss" icon={<DismissRegular />} />
            } />
          </MessageBar>
        ))}
      </MessageBarGroup>
    </Case>
  );
}

function Render() {
  return [...INTENTS.map((intent) => (
    <Group key={intent} title={`MessageBar · ${intent}`}>
      {['rounded', 'square'].flatMap((shape) => LAYOUTS.flatMap(([layout, widthName, width]) =>
        ['none', 'action'].map((action) => bar(intent, shape, layout, widthName, width, action, 'rest')),
      ))}
      {['action', 'dismiss'].flatMap((action) => STATES.filter((state) => action === 'dismiss' || state !== 'rest').map((state) =>
        bar(intent, 'rounded', 'singleline', 'wide', 620, action, state),
      ))}
    </Group>
  )), (
    <Group key="group" title="MessageBarGroup · two bars">
      {group('auto', 'wide', 620)}
      {group('auto', 'narrow', 290)}
    </Group>
  )];
}

export default {
  id: 'messagebar',
  component: 'MessageBar',
  parts: {
    icon: '.fui-MessageBar__icon', title: '.fui-MessageBarTitle', body: '.fui-MessageBarBody',
    actions: '.fui-MessageBarActions', spacer: '.fui-MessageBar__bottomReflowSpacer',
  },
  grammar: [['messagebar/<intent>/<shape>/<layout-and-width>/<target>/<state>',
    'Info, success, warning or error, with rounded or square shape. Singleline and multiline use 620px. Auto is captured at 620px and 290px. Each includes a body-only case and a case with actions. Action and dismiss button interactions use the wide rounded singleline form.'],
    ['messagebar/group/<layout-and-width>', 'A `MessageBarGroup` (the case element) holding two auto-layout bars, info then warning (parts `first` and `second`), each with a title, the message, a link and a dismiss button (parts `firstDismiss`, `secondDismiss`), at 620px and 290px.']],
  states: 'The bar owns intent, shape and layout. Any forced interaction is on the Review or Dismiss button. Auto reflows through Fluent’s own layout.',
  notes: [
    "**Auto layout changes the action row.** In the wide singleline bar the actions start at x={{messagebar/info/rounded/singleline-wide/action/rest#parts.actions.box.x}}, y={{messagebar/info/rounded/singleline-wide/action/rest#parts.actions.box.y}}. The narrow auto bar puts them at x={{messagebar/info/rounded/auto-narrow/action/rest#parts.actions.box.x}}, y={{messagebar/info/rounded/auto-narrow/action/rest#parts.actions.box.y}}.",
    "**Rounded and square share the same body positions.** The rounded radius is {{messagebar/info/rounded/singleline-wide/action/rest#style.borderTopLeftRadius}} and the square radius is {{messagebar/info/square/singleline-wide/action/rest#style.borderTopLeftRadius}}. The text begins at x={{messagebar/info/square/singleline-wide/action/rest#parts.body.box.x}} in the square layout.",
    "**Intent colours reach the whole bar.** Info uses `{{messagebar/info/rounded/singleline-wide/action/rest#style.backgroundColor}}` with a `{{messagebar/info/rounded/singleline-wide/action/rest#parts.icon.style.color}}` icon. Error uses `{{messagebar/error/rounded/singleline-wide/action/rest#style.backgroundColor}}` and `{{messagebar/error/rounded/singleline-wide/action/rest#parts.icon.style.color}}`.",
    "**Read the high-contrast stroke separately from the fill.** For error the fill is `{{high-contrast:messagebar/error/rounded/singleline-wide/action/rest#style.backgroundColor}}` and the boundary is `{{high-contrast:messagebar/error/rounded/singleline-wide/action/rest#style.borderTopColor}}`.",
  ],
  Render,
};
