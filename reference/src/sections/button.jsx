import * as React from 'react';
import {
  Button,
  makeStyles,
  Spinner,
  ToggleButton,
  tokens,
} from '@fluentui/react-components';
import {
  bundleIcon,
  CalendarMonthFilled,
  CalendarMonthRegular,
  SaveRegular,
} from '@fluentui/react-icons';
import { Case, Group } from '../shell.jsx';
import { BUTTON_STATES, forceProps, realStateProps } from '../force.js';

/* Button — one of the four Phase 0 controls. Its cases live in the checked-in
 * reference/manifest.json: do not rename, remove or reorder a case here, and
 * add new ones after the existing ones.
 *
 * The first 140 cases are all `Button`. The cases after them were added
 * later, for what those never showed: a glyph on the appearances that colour
 * it apart from the label (outline, subtle, transparent), a glyph after the
 * label, and `ToggleButton`, which is where a button's checked state comes
 * from.
 *
 * The later cases pass icons the way Fluent's own stories do
 * (`Button/Appearance`, `Button/Icon`, `ToggleButton/Appearance`): outline,
 * subtle and transparent take `bundleIcon(Filled, Regular)`, whose filled
 * half shows under the pointer on subtle and transparent and on any checked
 * toggle; default and primary take the regular glyph alone until checked.
 *
 * After those come the parts added with the Completion tier:
 *
 *   button/disabled-focusable…   `disabledFocusable`, as the Disabled story
 *                                passes it: drawn disabled, still a tab stop
 *   button/loading/…             the Loading story's button while it loads:
 *                                a tiny Spinner in the icon slot,
 *                                `disabledFocusable`, and the story's class
 *                                that keeps the resting look and stops the
 *                                pointer
 *   button/toggle-accessible…    `ToggleButton isAccessible`, checked, as the
 *                                AccessibleAppearance story passes it
 *                                (unchecked it is a plain ToggleButton) */

/** The Loading story's `buttonNonInteractive` class, verbatim. */
const useLoadingStyles = makeStyles({
  buttonNonInteractive: {
    backgroundColor: tokens.colorNeutralBackground1,
    border: `${tokens.strokeWidthThin} solid ${tokens.colorNeutralStroke1}`,
    color: tokens.colorNeutralForeground1,
    cursor: 'default',
    pointerEvents: 'none',
    '& .fui-Button__icon': {
      color: tokens.colorStatusSuccessForeground1,
    },
  },
});

/** The stories' icon: both halves, of which CSS shows one. */
const CalendarMonth = bundleIcon(CalendarMonthFilled, CalendarMonthRegular);

const APPEARANCES = ['secondary', 'primary', 'outline', 'subtle', 'transparent'];
const BUTTON_SIZES = ['small', 'medium', 'large'];

function btn(name, state, props, content) {
  return (
    <Case key={name} name={name}>
      <Button
        data-case={name}
        {...forceProps('button', state)}
        {...realStateProps('button', state)}
        {...props}
      >
        {content}
      </Button>
    </Case>
  );
}

function iconBtn(name, state, props) {
  return (
    <Case key={name} name={name}>
      <Button
        data-case={name}
        icon={<SaveRegular />}
        aria-label="Save"
        {...forceProps('button', state)}
        {...realStateProps('button', state)}
        {...props}
      />
    </Case>
  );
}

/** A `ToggleButton`, which is a Button with a `checked` state. */
function toggleBtn(name, state, props, content) {
  return (
    <Case key={name} name={name}>
      <ToggleButton
        data-case={name}
        {...forceProps('button', state)}
        {...realStateProps('button', state)}
        {...props}
      >
        {content}
      </ToggleButton>
    </Case>
  );
}

function ButtonCases() {
  const loading = useLoadingStyles();
  const out = [];

  // Core grid: appearance x size x state. shape=rounded, label-only content.
  for (const appearance of APPEARANCES) {
    out.push(
      <Group key={`g-${appearance}`} title={`Button · appearance=${appearance}`}>
        {BUTTON_SIZES.flatMap((size) =>
          BUTTON_STATES.map((state) =>
            btn(`button/${appearance}/${size}/${state}`, state, { appearance, size }, 'Button'),
          ),
        )}
      </Group>,
    );
  }

  // Shapes. rounded is the default and is already covered by the core grid.
  for (const shape of ['circular', 'square']) {
    out.push(
      <Group key={`g-shape-${shape}`} title={`Button · shape=${shape} (appearance=secondary)`}>
        {BUTTON_SIZES.flatMap((size) =>
          BUTTON_STATES.map((state) =>
            btn(`button/shape-${shape}/${size}/${state}`, state, { shape, size }, 'Button'),
          ),
        )}
      </Group>,
    );
  }

  // Icon only.
  out.push(
    <Group key="g-icon-only" title="Button · icon only (appearance=secondary)">
      {BUTTON_SIZES.flatMap((size) =>
        BUTTON_STATES.map((state) =>
          iconBtn(`button/icon-only/${size}/${state}`, state, { size }),
        ),
      )}
    </Group>,
  );

  // Icon + label.
  out.push(
    <Group key="g-icon-label" title="Button · icon + label (appearance=secondary)">
      {BUTTON_SIZES.flatMap((size) =>
        BUTTON_STATES.map((state) =>
          btn(
            `button/icon-label/${size}/${state}`,
            state,
            { size, icon: <SaveRegular /> },
            'Button',
          ),
        ),
      )}
    </Group>,
  );

  // Icon + label on brand: proves the icon takes the on-brand foreground.
  out.push(
    <Group key="g-icon-label-primary" title="Button · icon + label, appearance=primary, size=medium">
      {BUTTON_STATES.map((state) =>
        btn(
          `button/icon-label-primary/medium/${state}`,
          state,
          { appearance: 'primary', icon: <SaveRegular /> },
          'Button',
        ),
      )}
    </Group>,
  );

  // Icon + label on the appearances that colour the glyph apart from the
  // label: subtle turns it brand-coloured on hover and press, and the bundle
  // shows its filled half there on subtle and transparent.
  for (const appearance of ['outline', 'subtle', 'transparent']) {
    out.push(
      <Group key={`g-icon-label-${appearance}`} title={`Button · icon + label, appearance=${appearance}, size=medium`}>
        {BUTTON_STATES.map((state) =>
          btn(
            `button/icon-label-${appearance}/medium/${state}`,
            state,
            { appearance, icon: <CalendarMonth /> },
            'Button',
          ),
        )}
      </Group>,
    );
  }

  // The glyph after the label.
  out.push(
    <Group key="g-icon-after" title="Button · icon after the label (appearance=secondary), size=medium">
      {BUTTON_STATES.map((state) =>
        btn(
          `button/icon-after/medium/${state}`,
          state,
          { icon: <CalendarMonthRegular />, iconPosition: 'after' },
          'Button',
        ),
      )}
    </Group>,
  );

  // ToggleButton: each appearance, unchecked and checked, with a label and
  // with a glyph and a label. Default and primary get the bundle only while
  // checked, as the stories pass it.
  for (const content of ['toggle', 'toggle-icon']) {
    for (const appearance of APPEARANCES) {
      for (const checked of [false, true]) {
        const variant = `${content}-${appearance}${checked ? '-checked' : ''}`;
        const bundled = checked || !['secondary', 'primary'].includes(appearance);
        const icon =
          content === 'toggle' ? undefined : bundled ? <CalendarMonth /> : <CalendarMonthRegular />;
        out.push(
          <Group key={`g-${variant}`} title={`ToggleButton · appearance=${appearance}, ${checked ? 'checked' : 'unchecked'}${icon ? ', icon + label' : ''}, size=medium`}>
            {BUTTON_STATES.map((state) =>
              toggleBtn(`button/${variant}/medium/${state}`, state, { appearance, checked, icon }, 'Button'),
            )}
          </Group>,
        );
      }
    }
  }

  // disabledFocusable, as the Disabled story passes it: secondary and
  // primary. It is drawn disabled and keeps its focus ring.
  for (const appearance of ['secondary', 'primary']) {
    const variant = appearance === 'secondary' ? 'disabled-focusable' : `disabled-focusable-${appearance}`;
    out.push(
      <Group key={`g-${variant}`} title={`Button · disabledFocusable, appearance=${appearance}, size=medium`}>
        {['rest', 'hover', 'pressed', 'focus'].map((state) =>
          btn(`button/${variant}/medium/${state}`, state, { appearance, disabledFocusable: true }, 'Button'),
        )}
      </Group>,
    );
  }

  // The Loading story's button while it loads. The pointer never reaches it
  // (`pointer-events: none`), so it has no hover or pressed state.
  out.push(
    <Group key="g-loading" title="Button · loading, as the Loading story composes it">
      {BUTTON_SIZES.flatMap((size) =>
        ['rest', 'focus'].map((state) =>
          btn(
            `button/loading/${size}/${state}`,
            state,
            {
              size,
              className: loading.buttonNonInteractive,
              disabledFocusable: true,
              icon: <Spinner size="tiny" />,
            },
            'Loading',
          ),
        ),
      )}
    </Group>,
  );

  // ToggleButton isAccessible, checked: brand fill on every appearance, an
  // inner stroke on primary. Unchecked it is drawn as a plain ToggleButton.
  for (const content of ['toggle-accessible', 'toggle-icon-accessible']) {
    for (const appearance of APPEARANCES) {
      const variant = `${content}-${appearance}-checked`;
      const icon = content === 'toggle-accessible' ? undefined : <CalendarMonth />;
      out.push(
        <Group key={`g-${variant}`} title={`ToggleButton · isAccessible, appearance=${appearance}, checked${icon ? ', icon + label' : ''}, size=medium`}>
          {BUTTON_STATES.map((state) =>
            toggleBtn(
              `button/${variant}/medium/${state}`,
              state,
              { appearance, checked: true, isAccessible: true, icon },
              'Button',
            ),
          )}
        </Group>,
      );
    }
  }

  const longText = 'Long text wraps after it hits the max width of the component';
  const longStyle = { width: '280px' };
  out.push(
    <Group key="g-long-text" title="Button and ToggleButton · long text">
      {btn('button/long-text/medium/rest', 'rest', { style: longStyle }, longText)}
      {toggleBtn('button/toggle-long-text/medium/rest', 'rest', { style: longStyle }, longText)}
    </Group>,
  );

  return out;
}

export default {
  id: 'button',
  component: 'Button',
  legacy: true,
  Render: ButtonCases,
};
