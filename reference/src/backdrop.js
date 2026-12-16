import { tokens } from '@fluentui/react-components';

/* The surface a field appearance is shown on.
 *
 * Fluent's Appearance stories for Input, SpinButton and Textarea put
 * `filled-lighter` on `colorNeutralBackground3` and `filled-darker` on
 * `colorNeutralBackground1`: a filled-lighter field has the page's own white
 * fill and a transparent border, so on Background 1 its box cannot be seen.
 * The page is Background 1 already (the FluentProvider's own background), so
 * only the filled-lighter cases need a surface.
 *
 * The surface is the case's body, with a little padding, and the case's crop
 * keeps that padding (`data-case-pad`), so a capture shows the field's box on
 * it. Neither changes a number the page measures: the field is laid out by
 * its own size, and a record's boxes are relative to the field.
 */
export const BACKDROP_PAD = 8;

/** `body` for the Case's `bodyStyle`, `root` for the props of the element that carries `data-case`. */
export function backdropFor(appearance) {
  if (!String(appearance).startsWith('filled-lighter')) return { body: undefined, root: {} };
  return {
    body: { background: tokens.colorNeutralBackground3, padding: BACKDROP_PAD },
    root: { 'data-case-pad': String(BACKDROP_PAD) },
  };
}
