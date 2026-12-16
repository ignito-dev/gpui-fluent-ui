import * as React from 'react';

/**
 * Page chrome shared by every section. None of these elements carries a
 * `.fui-*` class, and page.css styles only these, so nothing here can change a
 * measured number.
 */

/** One case: its name above, the control alone in its own box below. */
export function Case({ name, children, bodyStyle, flow }) {
  return (
    <div className="case">
      <code className="case-name">{name}</code>
      <div className={flow ? 'case-body case-body-flow' : 'case-body'} style={bodyStyle}>{children}</div>
    </div>
  );
}

/**
 * The Core tier's case box. The Phase 0 box is a flex container, which turns
 * an inline child into a block and so changes the `display` and the height the
 * browser reports for a Text, a Label or a Link. This one is ordinary block
 * flow: the component keeps whatever display type Fluent gave it.
 */
export function CoreCase(props) {
  return <Case flow {...props} />;
}

/** A titled, wrapping row of cases. */
export function Group({ title, children, column }) {
  return (
    <section className="group">
      <h2>{title}</h2>
      <div className={column ? 'group-body group-body-column' : 'group-body'}>{children}</div>
    </section>
  );
}

/**
 * A fixed-size box that reserves room for something that paints outside its
 * trigger: an open overlay, a shadow, a ring. `width`/`height` are whole CSS
 * px so the trigger inside sits on whole pixels.
 *
 * `backdrop` paints a theme colour behind the case, for appearances that are
 * only legible on a coloured surface (inverted spinners, on-brand links).
 */
export function Stage({ name, width, height, children, align = 'flex-start', justify = 'flex-start', backdrop, padding = 0 }) {
  return (
    <div className="case">
      <code className="case-name">{name}</code>
      <div
        className="stage"
        style={{
          width,
          height,
          alignItems: align,
          justifyContent: justify,
          padding,
          ...(backdrop ? { background: backdrop } : {}),
        }}
      >
        {children}
      </div>
    </div>
  );
}
