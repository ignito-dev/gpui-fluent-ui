import * as React from 'react';
import { Accordion, AccordionItem, AccordionHeader, AccordionPanel } from '@fluentui/react-components';
import { Add20Filled, SettingsRegular, Subtract20Filled } from '@fluentui/react-icons';
import { CoreCase as Case, Group } from '../shell.jsx';
import { STATES, forceFor } from '../force.js';

const SIZES = ['small', 'medium', 'large', 'extra-large'];

/* A custom expand icon. Fluent's ExpandIcon story gives each header
 * `expandIcon={open ? <Subtract20Filled /> : <Add20Filled />}`: the slot's
 * content replaces the chevron, is not turned, and is swapped by the caller.
 * The story's headers have no `icon`. */
function ExpandIcon() {
  return (
    <Group key="expand-icon" title="Accordion · custom expand icon">
      {['start', 'end'].flatMap((position) =>
        ['collapsed', 'expanded'].flatMap((expansion) => ['rest', 'disabled'].map((state) => {
          const name = `accordion/expand-icon/${position}/${expansion}/${state}`;
          const open = expansion === 'expanded';
          return (
            <Case key={name} name={name} bodyStyle={{ width: 290 }}>
              <Accordion collapsible openItems={open ? ['settings'] : []}>
                <AccordionItem data-case={name} data-case-pad="4" value="settings" disabled={state === 'disabled'}>
                  <AccordionHeader as="h3" expandIconPosition={position}
                    expandIcon={open ? <Subtract20Filled /> : <Add20Filled />}>
                    Settings
                  </AccordionHeader>
                  <AccordionPanel>Manage your preferences.</AccordionPanel>
                </AccordionItem>
              </Accordion>
            </Case>
          );
        })),
      )}
    </Group>
  );
}

function Render() {
  return [...Sizes(), ExpandIcon()];
}

function Sizes() {
  return SIZES.map((size) => (
    <Group key={size} title={`Accordion · ${size}`}>
      {['start', 'end'].flatMap((position) => ['block', 'inline'].flatMap((layout) =>
        ['collapsed', 'expanded'].flatMap((expansion) => STATES.map((state) => {
          const name = `accordion/${size}/${position}/${layout}/${expansion}/${state}`;
          return (
            <Case key={name} name={name} bodyStyle={{ width: 290 }}>
              <Accordion collapsible openItems={expansion === 'expanded' ? ['settings'] : []}>
                <AccordionItem data-case={name} data-case-pad="4" value="settings" disabled={state === 'disabled'}>
                  <AccordionHeader as="h3" size={size} expandIconPosition={position} inline={layout === 'inline'}
                    icon={<SettingsRegular />} button={forceFor('self', state).root}>
                    Settings
                  </AccordionHeader>
                  <AccordionPanel>Manage your preferences.</AccordionPanel>
                </AccordionItem>
              </Accordion>
            </Case>
          );
        })),
      ))}
    </Group>
  ));
}

const sample = 'accordion/medium/start/block/collapsed';

export default {
  id: 'accordion',
  component: 'Accordion',
  parts: {
    header: '.fui-AccordionHeader', button: '.fui-AccordionHeader__button',
    expandIcon: '.fui-AccordionHeader__expandIcon', icon: '.fui-AccordionHeader__icon',
    panel: '.fui-AccordionPanel', focusIndicator: '.fui-AccordionHeader__button::after',
  },
  grammar: [
    ['accordion/<size>/<expand-icon-position>/<layout>/<expansion>/<state>',
      'An item with a Settings icon, in a 290px-wide accordion. Sizes are small, medium, large and extra-large. The expand icon is at start or end. Layout selects block or inline header. Expansion is collapsed or expanded.'],
    ['accordion/expand-icon/<expand-icon-position>/<expansion>/<state>',
      'A medium item whose header has a custom expand icon, as Fluent\'s ExpandIcon story composes it: a filled plus while collapsed and a filled minus while expanded, in place of the chevron, with no icon before the label. The expand icon is at start or end. State is rest or disabled.'],
  ],
  states: 'The item receives the real disabled prop and Accordion receives the controlled open items. Pseudo-classes and the keyboard focus attribute are on the header button.',
  fidelity: [{ rest: sample + '/rest', hover: sample + '/hover', pressed: sample + '/pressed', focus: sample + '/focus', target: 'button' }],
  notes: [
    "**Only the button shrinks in an inline header.** The medium item remains {{accordion/medium/start/inline/collapsed/rest#box.width}}px wide. Its button is {{accordion/medium/start/inline/collapsed/rest#parts.button.box.width}}px inline or {{accordion/medium/start/block/collapsed/rest#parts.button.box.width}}px as a block.",
    "**The panel starts at the bottom of the button.** In the medium expanded case the button is {{accordion/medium/start/block/expanded/rest#parts.button.box.height}}px tall and the panel begins at y={{accordion/medium/start/block/expanded/rest#parts.panel.box.y}}, inset {{accordion/medium/start/block/expanded/rest#parts.panel.box.x}}px horizontally.",
    "**The expand icon is a slot with spacing.** Its medium start box is {{accordion/medium/start/block/collapsed/rest#parts.expandIcon.box.width}} × {{accordion/medium/start/block/collapsed/rest#parts.expandIcon.box.height}} and starts at x={{accordion/medium/start/block/collapsed/rest#parts.expandIcon.box.x}}. The same box starts at x={{accordion/medium/end/block/collapsed/rest#parts.expandIcon.box.x}} with end placement.",
    "**A custom expand icon takes the chevron's slot and is not turned.** The slot of `accordion/expand-icon/start/collapsed/rest` is {{accordion/expand-icon/start/collapsed/rest#parts.expandIcon.box.width}} × {{accordion/expand-icon/start/collapsed/rest#parts.expandIcon.box.height}} at x={{accordion/expand-icon/start/collapsed/rest#parts.expandIcon.box.x}}, as the chevron's is; at the end it starts at x={{accordion/expand-icon/end/collapsed/rest#parts.expandIcon.box.x}}, the header having no icon before its label. The glyph is the header's colour, `{{accordion/expand-icon/start/collapsed/rest#parts.expandIcon.style.color}}`, and `{{accordion/expand-icon/start/collapsed/disabled#parts.expandIcon.style.color}}` when the item is disabled.",
  ],
  Render,
};
