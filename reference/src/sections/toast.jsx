import * as React from 'react';
import {
  Avatar, Link, ProgressBar, Spinner, Text, Toast, ToastBody, ToastFooter, ToastTitle, ToastTrigger, Toaster,
  useToastController,
} from '@fluentui/react-components';
import { CoreCase as Case, Group } from '../shell.jsx';
import { STATES, forceFor } from '../force.js';

const POSITIONS = ['top-start', 'top', 'top-end', 'bottom-start', 'bottom', 'bottom-end'];
const INTENTS = ['info', 'success', 'error', 'warning'];
// Toast has two appearances. Its `appearance` prop is typed with the shared
// background-appearance context, which also admits 'brand', but nothing in
// Toast styles it: the surface stays the default one and only the links take
// the colours of links on a brand background, white on white in the light
// theme. Fluent's stories show the default and the inverted toast alone.
const APPEARANCES = ['default', 'inverted'];
// What a toast holds: the title alone; the title and its Dismiss link over
// a body and its subtitle; those and footer links; the title and its link
// alone, as the DismissToastWithAction story has it; and, as the
// ProgressToast story composes it, the title and its link over a body of a
// line of text and a progress bar, and footer links.
const CONTENTS = ['title', 'body', 'actions', 'title-action', 'progress'];
// The title's media in place of an intent's glyph, as the Intent story
// shows it: a tiny Spinner, and an Avatar 16px across. Both are dispatched
// without an intent, which Fluent's toast container makes `info`: the media
// replaces the info glyph and takes its colour.
const MEDIA = {
  spinner: () => <Spinner size="tiny" />,
  avatar: () => <Avatar name="Mira Okafor" size={16} />,
};

// The title's action is composed as every one of Fluent's Toast stories
// composes it: a Link, which a ToastTrigger makes dismiss the toast. None of
// them passes a button with a glyph.
function Dismiss({ state }) {
  return (
    <ToastTrigger>
      <Link data-part="dismiss" disabled={state === 'disabled'} {...forceFor('self', state).root}>Dismiss</Link>
    </ToastTrigger>
  );
}

function Content({ name, appearance, mode, state, media }) {
  return (
    <Toast data-case={name} data-case-pad="16" appearance={appearance === 'default' ? undefined : appearance}>
      <ToastTitle media={media ? MEDIA[media]() : undefined} action={mode === 'title' ? undefined : <Dismiss state={state} />}>
        Report update
      </ToastTitle>
      {(mode === 'body' || mode === 'actions') && <ToastBody subtitle="Documents">Your changes have been saved.</ToastBody>}
      {mode === 'progress' && <ToastBody><Text>Uploading 3 files.</Text><ProgressBar value={40} max={100} /></ToastBody>}
      {(mode === 'actions' || mode === 'progress') && <ToastFooter><Link href="#report">View report</Link><Link href="#activity">Activity</Link></ToastFooter>}
    </Toast>
  );
}

function Example({ name, position, appearance, intent, mode, state, media }) {
  const toasterId = React.useId();
  const { dispatchToast } = useToastController(toasterId);
  React.useEffect(() => {
    const options = { position, timeout: -1, intent };
    dispatchToast(<Content name={position ? undefined : name} {...{ appearance, mode, state, media }} />, { ...options, toastId: name });
    if (position) dispatchToast(<Content mode="title" />, { ...options, toastId: name + '-second' });
  }, [name, position, appearance, intent, mode, state, media, dispatchToast]);

  return (
    <Case name={name}>
      <div data-case={position ? name : undefined} style={{
        position: 'relative', transform: 'translate(0)', width: position ? 410 : 340, height: position ? 248 : 190,
      }}>
        <Toaster inline data-part="stack" toasterId={toasterId} position={position || 'top-start'} />
      </div>
    </Case>
  );
}

function Render() {
  return (
    <>
      {APPEARANCES.map((appearance) => (
        <Group key={appearance} title={`Toast · ${appearance}`}>
          {INTENTS.flatMap((intent) => CONTENTS.flatMap((mode) =>
            (mode === 'actions' ? STATES : ['rest']).map((state) => {
              const name = `toast/${appearance}/${intent}/${mode}/${state}`;
              return <Example key={name} {...{ name, appearance, intent, mode, state }} />;
            }),
          ))}
          {Object.keys(MEDIA).map((media) => {
            const name = `toast/${appearance}/${media}/title/rest`;
            return <Example key={name} {...{ name, appearance, media }} mode="title" state="rest" />;
          })}
        </Group>
      ))}
      <Group title="Toaster positions">
        {POSITIONS.map((position) => {
          const name = `toast/toaster/${position}/open`;
          return <Example key={name} {...{ name, position }} mode="actions" intent="info" />;
        })}
      </Group>
    </>
  );
}

export default {
  id: 'toast',
  component: 'Toast',
  parts: {
    toast: '.fui-Toast', title: '.fui-ToastTitle', icon: '.fui-ToastTitle__media', titleAction: '.fui-ToastTitle__action',
    body: '.fui-ToastBody', subtitle: '.fui-ToastBody__subtitle', footer: '.fui-ToastFooter', progress: '.fui-ProgressBar',
  },
  grammar: [
    ['toast/<appearance>/<intent>/<content>/<state>', 'Default or inverted. Info, success, error or warning. Title only, title and body with a Dismiss link as the title action, or those with footer links too (`actions`); the title with its Dismiss link alone (`title-action`); or the title and its link over a line of text and a progress bar at 40%, with footer links (`progress`). The actions form exercises the Dismiss link.'],
    ['toast/<appearance>/<media>/title/rest', 'Default or inverted. Dispatched without an intent, which Fluent’s toast container makes info: the title’s media is a tiny Spinner (`spinner`) or a 16px Avatar (`avatar`) instead of the info glyph.'],
    ['toast/toaster/<position>/open', 'Two Toasts in the real Toaster stack, measured relative to a 410×248 application region. All six positions.'],
  ],
  states: 'Toasts are dispatched by Fluent’s controller with timeout -1, so the same messages remain visible. The Dismiss link owns hover, pressed, focus and disabled.',
  notes: [
    "**The intent mostly appears in the title media.** The success, error and warning media colours in the title-only form are `{{toast/default/success/title/rest#parts.icon.style.color}}`, `{{toast/default/error/title/rest#parts.icon.style.color}}` and `{{toast/default/warning/title/rest#parts.icon.style.color}}`.",
    "**Inverted changes both surface and title.** The default and inverted action toasts use `{{toast/default/info/actions/rest#style.backgroundColor}}` and `{{toast/inverted/info/actions/rest#style.backgroundColor}}` backgrounds. Title foreground switches from `{{toast/default/info/actions/rest#parts.title.style.color}}` to `{{toast/inverted/info/actions/rest#parts.title.style.color}}`.",
    "**Media of its own sets where the title starts.** A tiny spinner is {{toast/default/spinner/title/rest#parts.icon.box.width}}px wide with its 8px gap, so the title starts at x={{toast/default/spinner/title/rest#parts.title.box.x}}; the avatar’s media is {{toast/default/avatar/title/rest#parts.icon.box.width}}px wide.",
    "**Body and footer align under the title text.** Their x offsets are {{toast/default/info/actions/rest#parts.body.box.x}} and {{toast/default/info/actions/rest#parts.footer.box.x}}, matching title x={{toast/default/info/actions/rest#parts.title.box.x}}. The intent media sits at x={{toast/default/info/actions/rest#parts.icon.box.x}}.",
  ],
  Render,
};
