/**
 * The section registry: one source file per Fluent component, one `?section=`
 * per file.
 *
 * A section module default-exports:
 *
 *   id          the `?section=` value, and the first segment of every case name
 *   component   the Fluent UI React v9 component name
 *   Render      a React component that renders every case
 *   legacy      true for the four Phase 0 controls, whose cases live in
 *               reference/manifest.json and must not change
 *   bare        render without the page chrome (a modal covers the viewport)
 *
 * and, for both per-component tiers:
 *
 *   parts       { name: selector } sub-elements to measure inside each case.
 *               A selector may end in `::before` / `::after`; a bare
 *               `::before` / `::after` means the case element's own.
 *   grammar     [[pattern, meaning], ...] for cases/<id>.md
 *   states      one line describing which states exist and how they are made
 *   notes       things an implementer would get wrong by guessing. `{{…}}`
 *               placeholders are filled from the measured run, so a note can
 *               never drift from the numbers. See lib/docs.mjs.
 *   fitViewport grow the viewport to the page so no overlay is repositioned by
 *               the viewport edge
 *   freeze      { atMs, why } pause every running animation at this time
 *   fidelity    [{ rest, hover?, pressed?, focus?, target?, focusTarget? }] cases to verify
 *               against a real pointer and a real Tab press
 *   motion      extra hand-recorded motion facts that cannot be read from CSS
 */
import button from './button.jsx';
import input from './input.jsx';
import checkbox from './checkbox.jsx';
import dialog from './dialog.jsx';
import text from './text.jsx';
import label from './label.jsx';
import link from './link.jsx';
import divider from './divider.jsx';
import badge from './badge.jsx';
import field from './field.jsx';
import textarea from './textarea.jsx';
import radio from './radio.jsx';
import switchSection from './switch.jsx';
import slider from './slider.jsx';
import spinbutton from './spinbutton.jsx';
import tablist from './tablist.jsx';
import card from './card.jsx';
import avatar from './avatar.jsx';
import spinner from './spinner.jsx';
import progressbar from './progressbar.jsx';
import dropdown from './dropdown.jsx';
import combobox from './combobox.jsx';
import menu from './menu.jsx';
import tooltip from './tooltip.jsx';
import popover from './popover.jsx';
import nav from './nav.jsx';
import toolbar from './toolbar.jsx';
import breadcrumb from './breadcrumb.jsx';
import accordion from './accordion.jsx';
import tree from './tree.jsx';
import datagrid from './datagrid.jsx';
import list from './list.jsx';
import drawer from './drawer.jsx';
import toast from './toast.jsx';
import messagebar from './messagebar.jsx';
import persona from './persona.jsx';
import tag from './tag.jsx';
import tagpicker from './tagpicker.jsx';
import searchbox from './searchbox.jsx';
import datepicker from './datepicker.jsx';
import calendar from './calendar.jsx';
import skeleton from './skeleton.jsx';
import overflow from './overflow.jsx';
import rating from './rating.jsx';
// Completion tier: one import a line, added at the end. This file is merged
// with `merge=union` (.gitattributes), so branches that each add a line here
// and a line in the Completion list below merge without a conflict.
import avatargroup from './avatargroup.jsx';
import image from './image.jsx';
import presencebadge from './presencebadge.jsx';
import counterbadge from './counterbadge.jsx';
import infolabel from './infolabel.jsx';
import select from './select.jsx';
import menubutton from './menubutton.jsx';
import table from './table.jsx';
import swatchpicker from './swatchpicker.jsx';
import splitbutton from './splitbutton.jsx';
import compoundbutton from './compoundbutton.jsx';
import teachingpopover from './teachingpopover.jsx';
import carousel from './carousel.jsx';
import colorpicker from './colorpicker.jsx';

export const SECTIONS = {};
export const SECTION_ORDER = [];

function register(section) {
  if (SECTIONS[section.id]) throw new Error(`duplicate section: ${section.id}`);
  SECTIONS[section.id] = section;
  SECTION_ORDER.push(section.id);
}

// Phase 0. Order matters: it is the case order of reference/manifest.json.
[button, input, checkbox, dialog].forEach(register);

// Core tier.
[
  text, label, field, link, textarea, radio, switchSection, slider, spinbutton,
  dropdown, combobox, menu, tooltip, popover,
  tablist, divider, card, avatar, badge, spinner, progressbar,
].forEach(register);

// Advanced specifications are published separately until they have Rust components.
const stableSource = { package: '@fluentui/react-components', version: '9.75.3', stability: 'stable' };
[
  nav, toolbar, breadcrumb, accordion, tree, datagrid, list, drawer, toast,
  messagebar, persona, tag, tagpicker, searchbox, datepicker, calendar, skeleton, overflow, rating,
].forEach((s) => register({ source: stableSource, ...s, advanced: true, locale: 'en-GB' }));

// Completion tier: the rest of Fluent's catalogue. One name a line, added at
// the end, so that branches merge (see the note at the imports).
const completion = [
  avatargroup,
  image,
  presencebadge,
  counterbadge,
  infolabel,
  select,
  menubutton,
  table,
  swatchpicker,
  splitbutton,
  compoundbutton,
  teachingpopover,
  carousel,
  colorpicker,
];
completion.forEach((s) => register({ source: stableSource, ...s, advanced: true, locale: 'en-GB' }));

/** `?section=controls`: the three Phase 0 controls that share a page. */
export const CONTROLS_ALIAS = ['button', 'input', 'checkbox'];

/** The serialisable part of a section, for capture.mjs. */
export function publicMeta(s) {
  return {
    id: s.id,
    component: s.component,
    legacy: !!s.legacy,
    advanced: !!s.advanced,
    source: s.source || null,
    locale: s.locale,
    bare: !!s.bare,
    fitViewport: !!s.fitViewport,
    parts: s.parts || {},
    grammar: s.grammar || [],
    states: s.states || '',
    notes: s.notes || [],
    freeze: s.freeze || null,
    fidelity: s.fidelity || [],
    motion: s.motion || [],
    summary: s.summary || '',
  };
}
