/**
 * Deterministic interaction states.
 *
 * A screenshot cannot hover, press or tab. Rather than re-implement Fluent's
 * hover/pressed/focus colours by hand (which would drift from Fluent the moment
 * it changes a token), every interaction state here is produced by making the
 * browser match Fluent's OWN generated rules. Two mechanisms, both declared on
 * the element as data-attributes and applied by capture.mjs:
 *
 *   data-force-pseudo="<space separated CSS pseudo-classes>"
 *        -> applied with the Chrome DevTools Protocol's CSS.forcePseudoState.
 *           The browser genuinely matches `:hover` / `:active` / `:focus-within`,
 *           so Fluent's own rules win or lose by their own specificity and
 *           source order. Nothing is re-declared by us.
 *
 *   data-force-attr="<attribute name>"
 *        -> the attribute is set on the element. Fluent's keyboard focus ring is
 *           NOT `:focus-visible`: @fluentui/react-tabster keys it off the
 *           attributes `data-fui-focus-visible` (selector: 'focus') and
 *           `data-fui-focus-within` (selector: 'focus-within'), which tabster
 *           itself sets at runtime on real keyboard focus. Setting the same
 *           attribute reproduces exactly the rule tabster would have activated.
 *
 * Verified selector shapes in @fluentui/react-components 9.75.3:
 *   Button    rest     .r1f29ykk{...}
 *             hover    .r1f29ykk:hover{...}
 *             pressed  .r1f29ykk:hover:active, .r1f29ykk:active:focus-visible{...}
 *             focus    .r1f29ykk[data-fui-focus-visible]{...}
 *   Input     hover    .<root>:hover{...}
 *             focus    .<root>:focus-within{...} and .<root>:focus-within::after{...}
 *   Checkbox  hover    .<root>:hover{...}        (sets --fui-Checkbox__indicator--*)
 *             pressed  .<root>:active{...}
 *             focus    .<root>[data-fui-focus-within]:focus-within::after{...}
 *
 * `pressed` forces BOTH :hover and :active, because that is what a real press is
 * (the pointer is over the element) and because Button's pressed rule is
 * literally `:hover:active`.
 */

export const BUTTON_STATES = ['rest', 'hover', 'pressed', 'focus', 'disabled'];
export const INPUT_STATES = ['rest', 'hover', 'focus', 'disabled', 'readonly'];
export const CHECKBOX_STATES = ['rest', 'hover', 'pressed', 'focus', 'disabled'];

/** Extra DOM props that make `state` render deterministically for `control`. */
export function forceProps(control, state) {
  if (control === 'button') {
    switch (state) {
      case 'hover':
        return { 'data-force-pseudo': 'hover' };
      case 'pressed':
        return { 'data-force-pseudo': 'hover active' };
      case 'focus':
        // Button's focus ring is an inset box-shadow + border recolour: it is
        // painted inside the element box, so the tight crop still shows it.
        return { 'data-force-attr': 'data-fui-focus-visible' };
      default:
        return {};
    }
  }
  if (control === 'input') {
    switch (state) {
      case 'hover':
        return { 'data-force-pseudo': 'hover' };
      case 'focus':
        // Input's focus underline is a ::after that sits on the bottom edge;
        // 2px of slack keeps it out of the crop boundary.
        return { 'data-force-pseudo': 'focus-within', 'data-case-pad': '2' };
      default:
        return {};
    }
  }
  if (control === 'checkbox') {
    switch (state) {
      case 'hover':
        return { 'data-force-pseudo': 'hover' };
      case 'pressed':
        return { 'data-force-pseudo': 'hover active' };
      case 'focus':
        // Checkbox's focus ring is a ::after inset -2px, i.e. painted OUTSIDE
        // the root box, so the crop has to be grown or the ring is clipped.
        return {
          'data-force-pseudo': 'focus-within',
          'data-force-attr': 'data-fui-focus-within',
          'data-case-pad': '6',
        };
      default:
        return {};
    }
  }
  return {};
}

/** React props on the component itself (not forcing: these are real states). */
export function realStateProps(control, state) {
  if (state === 'disabled') return { disabled: true };
  if (state === 'readonly' && control === 'input') return { readOnly: true };
  return {};
}

/* ------------------------------------------------------------- Core tier ---
 *
 * The same two mechanisms, generalised. The four Phase 0 controls above keep
 * their own table untouched; everything added later goes through `forceFor`.
 *
 * What changed for the Core tier is WHERE the pseudo-class has to match. Many
 * Fluent controls hide a native <input> over the whole control and write their
 * rules as `input:hover ~ .indicator`, so forcing the root would do nothing.
 * `forceFor` therefore returns two attribute bags:
 *
 *   root   -> spread onto the element that carries `data-case`
 *   inner  -> spread onto the element that owns the pseudo-class (the hidden
 *             input, a step button, ...). capture.mjs forces every element that
 *             carries `data-force-pseudo`, whether or not it is a case.
 *
 * `data-force-attr` may list several attributes separated by spaces.
 *
 * Kinds:
 *   self          the case element is the interactive element (Link, Tab,
 *                 MenuItem, Option, interactive Card). Ring: data-fui-focus-visible.
 *   hidden-input  a hidden <input> owns hover/active; the ring is an ::after on
 *                 the root keyed by [data-fui-focus-within]:focus-within
 *                 (Radio, Switch).
 *   field         a text-entry frame: hover/active on the root, focus is
 *                 :focus-within on the root and paints an underline 1px proud
 *                 (Textarea, SpinButton, Combobox, Dropdown).
 *   slider        hover/active on the root (they set CSS variables); the ring
 *                 is [data-fui-focus-within]:focus-within::after on the root.
 *
 * Every mapping below is checked against a real pointer and a real Tab press
 * by capture.mjs (`interactionFidelity` in each component manifest).
 */

export const STATES = ['rest', 'hover', 'pressed', 'focus', 'disabled'];
export const FIELD_STATES = ['rest', 'hover', 'focus', 'disabled', 'readonly'];

const HOVER = { 'data-force-pseudo': 'hover' };
const PRESSED = { 'data-force-pseudo': 'hover active' };

export function forceFor(kind, state, { ringPad = 6 } = {}) {
  const none = { root: {}, inner: {} };
  switch (kind) {
    case 'self':
      if (state === 'hover') return { root: HOVER, inner: {} };
      if (state === 'pressed') return { root: PRESSED, inner: {} };
      if (state === 'focus') {
        // The attribute is what Fluent's ring keys off. :focus and
        // :focus-visible are forced as well because a really focused element
        // matches them, and some components (Link) style them too.
        return {
          root: {
            'data-force-pseudo': 'focus focus-visible',
            'data-force-attr': 'data-fui-focus-visible',
            'data-case-pad': String(ringPad),
          },
          inner: {},
        };
      }
      return none;
    case 'hidden-input':
      if (state === 'hover') return { root: HOVER, inner: HOVER };
      if (state === 'pressed') return { root: PRESSED, inner: PRESSED };
      if (state === 'focus') {
        return {
          root: {
            'data-force-pseudo': 'focus-within',
            'data-force-attr': 'data-fui-focus-within',
            'data-case-pad': String(ringPad),
          },
          inner: { 'data-force-pseudo': 'focus focus-visible', 'data-force-attr': 'data-fui-focus-visible' },
        };
      }
      return none;
    case 'field':
      if (state === 'hover') return { root: HOVER, inner: {} };
      if (state === 'pressed') return { root: PRESSED, inner: {} };
      if (state === 'focus') {
        return {
          root: { 'data-force-pseudo': 'focus-within', 'data-case-pad': '2' },
          inner: { 'data-force-pseudo': 'focus focus-visible', 'data-force-attr': 'data-fui-focus-visible' },
        };
      }
      return none;
    case 'slider':
      if (state === 'hover') return { root: HOVER, inner: HOVER };
      if (state === 'pressed') return { root: PRESSED, inner: PRESSED };
      if (state === 'focus') {
        return {
          root: {
            'data-force-pseudo': 'focus-within',
            'data-force-attr': 'data-fui-focus-within',
            'data-case-pad': String(ringPad),
          },
          inner: { 'data-force-pseudo': 'focus focus-visible', 'data-force-attr': 'data-fui-focus-visible' },
        };
      }
      return none;
    default:
      throw new Error(`forceFor: unknown kind ${kind}`);
  }
}

/** Real props for a state: these are not forced, they are the component's own. */
export function realProps(state) {
  if (state === 'disabled') return { disabled: true };
  if (state === 'readonly') return { readOnly: true };
  return {};
}
