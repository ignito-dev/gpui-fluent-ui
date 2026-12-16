import * as React from 'react';
import {
  Button,
  Dialog,
  DialogSurface,
  DialogBody,
  DialogTitle,
  DialogContent,
  DialogActions,
  DialogTrigger,
} from '@fluentui/react-components';
import { Dismiss24Regular } from '@fluentui/react-icons';

/* Dialog — one of the four Phase 0 controls. Its cases live in the checked-in
 * reference/manifest.json: the eight `dialog/modal/<part>` cases are not to be
 * renamed, removed or reordered, and their measurements are not to change.
 *
 * `bare`: a dialog is laid out against the viewport, so this section renders
 * without the page chrome, exactly as `?section=dialog` always has.
 *
 * Each dialog is open in a stage of its own, the size of the viewport, which
 * is the containing block of everything fixed inside it (`contain: layout`):
 * its backdrop fills the stage and its surface is centred in it, as they would
 * be in a window of their own, and capture.mjs scrolls from one to the next.
 *
 * The title's action, which is what the second dialog is here to show:
 *
 *   dialog/modal/…        a modal, composed as the Default story is. Fluent
 *                         gives a modal's title no action unless one is passed
 *                         (`renderByDefault: modalType === 'non-modal'` in
 *                         DialogTitle/useDialogTitle.js).
 *   dialog/modal-close/…  a modal whose title is passed a close action, as the
 *                         "Title custom action" story passes it.
 *
 * A non-modal dialog, whose title Fluent gives a close action of its own, is
 * not here: the Rust side has no non-modal dialog to hold against it.
 *
 * The dialogs after those two were added with the Completion tier, for the
 * two layouts of `DialogActions`:
 *
 *   dialog/actions-start/…  a `DialogActions position="start"` beside the
 *                           usual one, composed as the "Change focus" story
 *                           composes it: one group at each end of the row
 *   dialog/actions-fluid/…  `DialogActions fluid`, composed as the "Fluid
 *                           actions" story composes it: four actions, more
 *                           than half the body's width. The group may take
 *                           the whole row; it stays as wide as its buttons,
 *                           at the row's end
 *
 * Both are at the page's 1200px width. Below 480px Fluent stacks the actions
 * in a column (DIALOG_MEDIA_QUERY_BREAKPOINT_SELECTOR); that layout needs a
 * viewport of its own and is not captured. */

const BODY =
  'This is the dialog body text. It exists to show the surface padding, the gap between ' +
  'title, content and actions, and the body text colour, size and line height.';

function Stage({ hold = false, onOpen, children }) {
  // The dialog is mounted once the stage it is laid out against exists.
  const [stage, setStage] = React.useState(null);
  const open = stage !== null && !hold;
  React.useEffect(() => {
    if (open) onOpen?.();
  }, [open, onOpen]);
  return (
    <div
      ref={setStage}
      style={{ position: 'relative', width: '100vw', height: '100vh', contain: 'layout' }}
    >
      {open && children(stage)}
    </div>
  );
}

function Actions({ name }) {
  return (
    <DialogActions data-case={name && `${name}/actions`}>
      <Button data-case={name && `${name}/action-secondary`} appearance="secondary">
        Cancel
      </Button>
      <Button data-case={name && `${name}/action-primary`} appearance="primary">
        Do it
      </Button>
    </DialogActions>
  );
}

/** One dialog of the Completion cases: a title, a line of content, and the
 * actions it is given. */
function ActionsDialog({ stage, name, children }) {
  return (
    <Dialog open>
      <DialogSurface mountNode={stage} data-case={`${name}/surface`}>
        <DialogBody data-case={`${name}/body`}>
          <DialogTitle>Dialog title</DialogTitle>
          <DialogContent>{BODY}</DialogContent>
          {children}
        </DialogBody>
      </DialogSurface>
    </Dialog>
  );
}

function DialogCases() {
  // A dialog takes focus when it opens. Each stage is opened after the one
  // below it, so that focus rests in the first, on its first action, as it
  // does when it is the only dialog on the page.
  const [opened, setOpened] = React.useState(0);
  const after = React.useCallback((n) => () => setOpened((o) => Math.max(o, n)), []);
  const second = opened >= 3;
  return (
    <>
      {/* The stages make the page several viewports tall. Its scrollbar would be
          painted over the edge of each. */}
      <style>{'html { scrollbar-width: none; }'}</style>
      <Stage hold={!second}>
        {(stage) => (
          <Dialog open>
            <DialogSurface
              mountNode={stage}
              data-case="dialog/modal/surface"
              backdrop={{ 'data-case': 'dialog/modal/backdrop' }}
            >
              <DialogBody data-case="dialog/modal/body">
                <DialogTitle data-case="dialog/modal/title">Dialog title</DialogTitle>
                <DialogContent data-case="dialog/modal/content">{BODY}</DialogContent>
                <Actions name="dialog/modal" />
              </DialogBody>
            </DialogSurface>
          </Dialog>
        )}
      </Stage>
      <Stage hold={opened < 2} onOpen={after(3)}>
        {(stage) => (
          <Dialog open>
            <DialogSurface
              mountNode={stage}
              backdrop={{ 'data-case': 'dialog/modal-close/backdrop' }}
            >
              <DialogBody data-case="dialog/modal-close/body">
                <DialogTitle
                  data-case="dialog/modal-close/title"
                  action={
                    <DialogTrigger action="close">
                      <Button
                        data-case="dialog/modal-close/close"
                        appearance="subtle"
                        aria-label="close"
                        icon={<Dismiss24Regular />}
                      />
                    </DialogTrigger>
                  }
                >
                  Dialog title
                </DialogTitle>
                <DialogContent>{BODY}</DialogContent>
                <Actions />
              </DialogBody>
            </DialogSurface>
          </Dialog>
        )}
      </Stage>
      <Stage hold={opened < 1} onOpen={after(2)}>
        {(stage) => (
          <ActionsDialog stage={stage} name="dialog/actions-start">
            <DialogActions position="start" data-case="dialog/actions-start/actions-start">
              <Button data-case="dialog/actions-start/action-start" appearance="outline">
                Third Action
              </Button>
            </DialogActions>
            <DialogActions position="end" data-case="dialog/actions-start/actions">
              <Button data-case="dialog/actions-start/action-primary" appearance="primary">
                Do Something
              </Button>
              <Button data-case="dialog/actions-start/action-secondary" appearance="secondary">
                Close
              </Button>
            </DialogActions>
          </ActionsDialog>
        )}
      </Stage>
      <Stage onOpen={after(1)}>
        {(stage) => (
          <ActionsDialog stage={stage} name="dialog/actions-fluid">
            <DialogActions fluid data-case="dialog/actions-fluid/actions">
              <Button data-case="dialog/actions-fluid/action-primary" appearance="primary">
                Do Something
              </Button>
              <Button data-case="dialog/actions-fluid/action-second" appearance="secondary">
                Something Else
              </Button>
              <Button data-case="dialog/actions-fluid/action-third" appearance="secondary">
                Something Else
              </Button>
              <Button data-case="dialog/actions-fluid/action-secondary" appearance="secondary">
                Close
              </Button>
            </DialogActions>
          </ActionsDialog>
        )}
      </Stage>
    </>
  );
}

export default {
  id: 'dialog',
  component: 'Dialog',
  legacy: true,
  bare: true,
  Render: DialogCases,
};
