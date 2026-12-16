/**
 * lib/contract.mjs — the checked-in encoding of a Core-tier manifest.
 *
 * Same idea, and the same reading rule, as reference/manifest.json: per
 * property, `styleDefaults` holds the most common value and each case holds
 * only what differs.
 *
 *     effective = { ...manifest.styleDefaults.style, ...case.style }
 *     effective = { ...manifest.styleDefaults.parts[name], ...case.parts[name].style }
 *     effective = { ...manifest.styleDefaults.after, ...case.after }
 *
 * Defaults are computed per file, so a component's manifest is sparse against
 * its own most common values, not Button's.
 */

function modeOf(values) {
  const counts = new Map();
  for (const v of values) counts.set(v, (counts.get(v) || 0) + 1);
  let best = null;
  let bestN = -1;
  for (const [v, n] of counts) if (n > bestN) { best = v; bestN = n; }
  return best;
}

function buildDefaults(objects, props) {
  const d = {};
  for (const p of props) {
    const vals = objects.map((o) => o?.[p]).filter((v) => v !== undefined);
    if (vals.length) d[p] = modeOf(vals);
  }
  return d;
}

function sparse(obj, defaults) {
  if (!obj) return obj;
  const o = {};
  for (const [k, v] of Object.entries(obj)) if (defaults[k] !== v) o[k] = v;
  return o;
}

/** Part names in a stable order: declared selectors first, then tagged parts as first seen. */
export function partNamesOf(byTheme, declared) {
  const names = [...Object.keys(declared)];
  for (const list of Object.values(byTheme)) {
    for (const c of list) for (const k of Object.keys(c.parts || {})) if (!names.includes(k)) names.push(k);
  }
  return names;
}

export function compactCore(byTheme, declaredParts, styleProps, pseudoProps) {
  const all = Object.values(byTheme).flat();
  const names = partNamesOf(byTheme, declaredParts);
  const styleDefaults = {
    style: buildDefaults(all.map((c) => c.style), styleProps),
    after: buildDefaults(all.map((c) => c.after).filter(Boolean), pseudoProps),
    before: buildDefaults(all.map((c) => c.before).filter(Boolean), pseudoProps),
    parts: Object.fromEntries(
      names.map((k) => [k, buildDefaults(all.map((c) => c.parts?.[k]?.style).filter(Boolean), styleProps)]),
    ),
  };
  const themes = Object.fromEntries(
    Object.entries(byTheme).map(([t, list]) => [
      t,
      list.map((c) => {
        const o = {
          case: c.case,
          tag: c.tag,
          // Only the element's own size: where it sits on the gallery page is
          // not part of the contract.
          box: { width: c.box.width, height: c.box.height },
          style: sparse(c.style, styleDefaults.style),
        };
        if (c.pad) o.pad = c.pad;
        if (c.forcedPseudo?.length) o.forcedPseudo = c.forcedPseudo;
        if (c.forcedAttr) o.forcedAttr = c.forcedAttr;
        if (c.forcedDescendants?.length) o.forcedDescendants = c.forcedDescendants;
        if (c.after) o.after = sparse(c.after, styleDefaults.after);
        if (c.before) o.before = sparse(c.before, styleDefaults.before);
        const keys = names.filter((k) => c.parts?.[k]);
        if (keys.length) {
          o.parts = Object.fromEntries(
            keys.map((k) => {
              const v = c.parts[k];
              return [
                k,
                {
                  // x/y are relative to the case element's top-left corner.
                  box: v.box,
                  ...(v.pseudo ? { pseudo: v.pseudo } : {}),
                  ...(v.outside ? { outside: true } : {}),
                  style: sparse(v.style, styleDefaults.parts[k]),
                },
              ];
            }),
          );
        }
        return o;
      }),
    ]),
  );
  return { styleDefaults, themes, partNames: names };
}
