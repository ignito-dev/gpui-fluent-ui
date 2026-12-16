/**
 * lib/docs.mjs — cases/<id>.md and measurements/<id>.md for a Core section.
 *
 * Both are generated from the same run that writes manifests/<id>.json. The
 * tables are generic: every component gets the same ones, with columns that
 * carry no information dropped. What is specific to a component — the grammar
 * of its case names and the notes on what is easy to get wrong — is written in
 * its section file (src/sections/<id>.jsx) and merged in here.
 */

const px = (v) => (v == null ? '' : String(v).replace(/(-?\d*\.?\d+)px/g, '$1'));
const code = (v) => (v == null || v === '' ? '—' : `\`${v}\``);

function mdTable(headers, rows) {
  const lines = [`| ${headers.join(' | ')} |`, `|${headers.map(() => '---').join('|')}|`];
  for (const r of rows) lines.push(`| ${r.map((c) => String(c).replace(/\|/g, '\\|')).join(' | ')} |`);
  return lines.join('\n');
}

/** Four sides as one value when they agree, T/R/B/L otherwise. */
const four = (a, b, c, d) => (a === b && b === c && c === d ? px(a) : `${px(a)} / ${px(b)} / ${px(c)} / ${px(d)}`);

const TRIVIAL = new Set(['', '—', '0', 'none', 'normal', 'auto', 'rgba(0, 0, 0, 0)', 'static', 'visible', '0 / 0', 'normal / normal', 'row', 'nowrap', 'start', 'baseline']);

/**
 * A table whose columns are dropped when no row says anything in them.
 * columns: [{ h, get(row) }]. The first `keep` columns always stay.
 */
function adaptiveTable(rows, columns, keep = 1) {
  if (!rows.length) return '_none_';
  const cells = rows.map((r) => columns.map((c) => {
    const v = c.get(r);
    return v == null ? '' : String(v);
  }));
  const live = columns.map((c, i) => i < keep || cells.some((row) => !TRIVIAL.has(row[i])));
  const headers = columns.filter((_, i) => live[i]).map((c) => c.h);
  const body = cells.map((row) => row.filter((_, i) => live[i]).map((v, i) => (v === '' ? '—' : i < keep ? `\`${v}\`` : v)));
  return mdTable(headers, body);
}

/* --------------------------------------------------------------- columns */

const geometryColumns = (s) => [
  { h: 'padding', get: (r) => four(s(r).paddingTop, s(r).paddingRight, s(r).paddingBottom, s(r).paddingLeft) },
  { h: 'margin', get: (r) => four(s(r).marginTop, s(r).marginRight, s(r).marginBottom, s(r).marginLeft) },
  { h: 'border', get: (r) => four(s(r).borderTopWidth, s(r).borderRightWidth, s(r).borderBottomWidth, s(r).borderLeftWidth) },
  { h: 'radius', get: (r) => four(s(r).borderTopLeftRadius, s(r).borderTopRightRadius, s(r).borderBottomRightRadius, s(r).borderBottomLeftRadius) },
  { h: 'min-w', get: (r) => px(s(r).minWidth) },
  { h: 'min-h', get: (r) => px(s(r).minHeight) },
  { h: 'max-w', get: (r) => px(s(r).maxWidth) },
  { h: 'font size/lh/weight', get: (r) => `${px(s(r).fontSize)} / ${px(s(r).lineHeight)} / ${s(r).fontWeight}` },
  { h: 'gap row/col', get: (r) => `${px(s(r).rowGap)} / ${px(s(r).columnGap)}` },
  { h: 'display', get: (r) => s(r).display },
  { h: 'flex-dir', get: (r) => (String(s(r).display).includes('flex') ? s(r).flexDirection : '') },
  { h: 'align / justify', get: (r) => (/flex|grid/.test(String(s(r).display)) ? `${s(r).alignItems} / ${s(r).justifyContent}` : '') },
  { h: 'grid columns', get: (r) => (String(s(r).display).includes('grid') ? px(s(r).gridTemplateColumns) : '') },
  { h: 'grid rows', get: (r) => (String(s(r).display).includes('grid') ? px(s(r).gridTemplateRows) : '') },
  { h: 'position', get: (r) => s(r).position },
  { h: 'transform', get: (r) => s(r).transform },
];

const colourColumns = (s) => [
  { h: 'background', get: (r) => s(r).backgroundColor },
  { h: 'color', get: (r) => s(r).color },
  { h: 'border colour', get: (r) => (px(four(s(r).borderTopWidth, s(r).borderRightWidth, s(r).borderBottomWidth, s(r).borderLeftWidth)) === '0' ? '' : four(s(r).borderTopColor, s(r).borderRightColor, s(r).borderBottomColor, s(r).borderLeftColor)) },
  { h: 'border style', get: (r) => (s(r).borderTopStyle === 'solid' || px(s(r).borderTopWidth) === '0' ? '' : s(r).borderTopStyle) },
  { h: 'box-shadow', get: (r) => s(r).boxShadow },
  { h: 'outline', get: (r) => (px(s(r).outlineWidth) === '0' || s(r).outlineStyle === 'none' ? '' : `${s(r).outlineWidth} ${s(r).outlineStyle} ${s(r).outlineColor}${s(r).outlineOffset && s(r).outlineOffset !== '0px' ? ` offset ${s(r).outlineOffset}` : ''}`) },
  { h: 'text-decoration', get: (r) => (s(r).textDecorationLine && s(r).textDecorationLine !== 'none' ? `${s(r).textDecorationLine} ${s(r).textDecorationStyle} ${s(r).textDecorationThickness}` : '') },
  { h: 'opacity', get: (r) => (s(r).opacity === '1' ? '' : s(r).opacity) },
  { h: 'background-image', get: (r) => s(r).backgroundImage },
  { h: 'mask-image', get: (r) => s(r).maskImage },
  { h: 'filter', get: (r) => s(r).filter },
  { h: 'fill', get: (r) => (r.__svg ? s(r).fill : '') },
];

const pseudoColumns = (which) => [
  { h: 'inset T/R/B/L', get: (r) => four(r[which].top, r[which].right, r[which].bottom, r[which].left) },
  { h: 'size', get: (r) => `${px(r[which].width)}x${px(r[which].height)}` },
  { h: 'position', get: (r) => r[which].position },
  { h: 'border', get: (r) => four(r[which].borderTopWidth, r[which].borderRightWidth, r[which].borderBottomWidth, r[which].borderLeftWidth) },
  { h: 'border colour', get: (r) => (px(four(r[which].borderTopWidth, r[which].borderRightWidth, r[which].borderBottomWidth, r[which].borderLeftWidth)) === '0' ? '' : four(r[which].borderTopColor, r[which].borderRightColor, r[which].borderBottomColor, r[which].borderLeftColor)) },
  { h: 'radius', get: (r) => four(r[which].borderTopLeftRadius, r[which].borderTopRightRadius, r[which].borderBottomRightRadius, r[which].borderBottomLeftRadius) },
  { h: 'background', get: (r) => r[which].backgroundColor },
  { h: 'background-image', get: (r) => r[which].backgroundImage },
  { h: 'box-shadow', get: (r) => r[which].boxShadow },
  { h: 'outline', get: (r) => (px(r[which].outlineWidth) === '0' || r[which].outlineStyle === 'none' ? '' : `${r[which].outlineWidth} ${r[which].outlineStyle} ${r[which].outlineColor}`) },
  { h: 'transform', get: (r) => r[which].transform },
  { h: 'opacity', get: (r) => (r[which].opacity === '1' ? '' : r[which].opacity) },
];

/* ----------------------------------------------------------- row thinning */

const INTERACTION = new Set(['hover', 'pressed', 'focus']);

/**
 * Geometry rarely changes with hover/pressed/focus. Drop an interaction-state
 * row when every cell equals its `rest` sibling's, and say so under the table.
 */
function thinByRest(rows, columns, nameOf) {
  const sig = (r) => columns.map((c) => String(c.get(r) ?? '')).join('\u0001');
  const byName = new Map(rows.map((r) => [nameOf(r), r]));
  let dropped = 0;
  const kept = rows.filter((r) => {
    const segs = nameOf(r).split('/');
    const last = segs[segs.length - 1];
    if (!INTERACTION.has(last) && last !== 'disabled' && last !== 'readonly') return true;
    const rest = byName.get([...segs.slice(0, -1), 'rest'].join('/'));
    if (rest && sig(rest) === sig(r)) { dropped++; return false; }
    return true;
  });
  return { kept, dropped };
}

/* ------------------------------------------------------------ placeholders */

/**
 * `{{case#path}}` or `{{theme:case#path}}`, optionally `{{…|px}}` to strip the
 * unit. `path` walks the full measured record: style.height, box.width,
 * parts.thumb.box.x, parts.thumb.style.width, after.top.
 */
export function fillPlaceholders(text, byTheme, problems) {
  return text.replace(/\{\{([^}]+)\}\}/g, (whole, body) => {
    let filter = null;
    let expr = body.trim();
    const bar = expr.lastIndexOf('|');
    if (bar !== -1) { filter = expr.slice(bar + 1).trim(); expr = expr.slice(0, bar).trim(); }
    let theme = 'light';
    const m = /^(light|dark|high-contrast):(.*)$/.exec(expr);
    if (m) { theme = m[1]; expr = m[2]; }
    const [caseName, pathStr] = expr.split('#');
    const list = byTheme[theme] || Object.values(byTheme)[0];
    const rec = list?.find((c) => c.case === caseName);
    let v = rec;
    for (const key of (pathStr || '').split('.')) v = v == null ? v : v[key];
    if (v == null || typeof v === 'object') {
      problems.push(`unresolved placeholder ${whole}`);
      return `**[UNRESOLVED ${body}]**`;
    }
    return filter === 'px' ? px(v) : String(v);
  });
}

/* ------------------------------------------------------------------ cases */

export function writeCoreCasesMd({ meta, byTheme, info }) {
  const first = byTheme.light || Object.values(byTheme)[0];
  const themes = Object.keys(byTheme);
  let md = `# ${meta.component} — case names

<!-- GENERATED by \`node capture.mjs\` from the rendered page. Do not hand-edit. -->

Fluent UI React v9 \`${info.fluentVersion}\` · generated ${info.when}

Every captured element of \`?section=${meta.id}\` carries a \`data-case\` attribute.
**The Rust gallery must expose the same names.** The numbers for each are in
[\`manifests/${meta.id}.json\`](../manifests/${meta.id}.json), the readable tables in
[\`measurements/${meta.id}.md\`](../measurements/${meta.id}.md), and the PNG of a case is
\`captures/<theme>/<dpr>x/<case with / replaced by __>.png\`.

**${first.length} cases** per theme, captured under ${themes.map((t) => `\`${t}\``).join(', ')}.

`;
  if (meta.summary) md += `${meta.summary}\n\n`;
  md += `## Name grammar\n\n${mdTable(['pattern', 'meaning'], meta.grammar.map(([p, d]) => [`\`${p}\``, d]))}\n\n`;
  if (meta.states) md += `## States\n\n${meta.states}\n\n`;
  const partRows = Object.entries(meta.parts).map(([k, sel]) => [`\`${k}\``, `\`${sel}\``]);
  const tagged = info.partNames.filter((k) => !(k in meta.parts));
  for (const k of tagged) partRows.push([`\`${k}\``, 'tagged on the page with `data-part`']);
  if (partRows.length) {
    md += `## Measured parts\n\nRecorded under \`parts\` for every case that contains them. \`box.x\` / \`box.y\`
are relative to the case element's top-left corner.\n\n${mdTable(['part', 'element'], partRows)}\n\n`;
  }
  md += `## Canonical list\n\n\`\`\`\n${first.map((c) => c.case).join('\n')}\n\`\`\`\n`;
  return md;
}

/* ------------------------------------------------------------ measurements */

export function writeCoreMeasurementsMd({ meta, byTheme, info, motion, frozen, fidelity, problems }) {
  const L = byTheme.light || Object.values(byTheme)[0];
  const themes = Object.keys(byTheme);
  const name = (r) => r.case;
  const rootStyle = (r) => r.style;

  let md = `# ${meta.component} — measured

<!-- GENERATED by \`node capture.mjs\`. Do not hand-edit; re-run the capture. -->

Fluent UI React v9 \`${info.fluentVersion}\`, headless Chromium ${info.chromeVersion}, viewport
${info.viewport.width}x${info.viewport.height}, ${frozen ? '`prefers-reduced-motion: no-preference` with every animation paused (see Motion)' : '`prefers-reduced-motion: reduce`'}.
Generated ${info.when}. **Every number is \`getComputedStyle()\` or \`getBoundingClientRect()\`
on the live element**; none comes from documentation.

Font: \`${info.font}\`, the bundled files, loaded for weights \`${(info.fontDiag?.fontLoadedWeights ?? []).join(', ')}\`.
Text layout: **${info.textLayout.mode}** — \`${info.textLayout.probe.text}\` at ${info.textLayout.probe.font} measures
\`${info.textLayout.probe.width}px\` (${info.textLayout.probe.letters.join(' + ')}).${info.textLayout.mode === 'fractional-advances' ? ' Glyph advances are the font\'s own, not rounded to whole pixels.' : ' Glyph advances are rounded to whole pixels.'}

Lengths are CSS px at 1x. Colours are as the browser serialises them. Boxes are
border boxes. \`x,y\` of a part is its offset from the case element's top-left corner.

`;

  /* Notes first: they are why this file is worth reading. */
  if (meta.source) {
    md += `Source package \`${meta.source.package}\` \`${meta.source.version}\` (${meta.source.stability}).\n\n`;
  }
  if (meta.notes.length) {
    md += `## What is easy to get wrong\n\nEvery figure below is filled in from this run.\n\n`;
    meta.notes.forEach((n, i) => { md += `${i + 1}. ${fillPlaceholders(n, byTheme, problems).replace(/\n/g, '\n   ')}\n\n`; });
  }

  /* Root geometry */
  {
    const cols = [{ h: 'case', get: name }, { h: 'box', get: (r) => `${r.box.width}x${r.box.height}` }, ...geometryColumns(rootStyle)];
    const { kept, dropped } = thinByRest(L, cols.slice(1), name);
    md += `## Geometry — the case element\n\nTheme \`${Object.keys(byTheme)[0]}\`; geometry does not depend on the theme unless a note says so.\n\n${adaptiveTable(kept, cols)}\n\n`;
    if (dropped) md += `${dropped} hover / pressed / focus / disabled / readonly rows are omitted because they are identical to their \`rest\` row.\n\n`;
  }

  /* Parts geometry */
  for (const k of info.partNames) {
    const rows = L.filter((c) => c.parts?.[k]);
    if (!rows.length) continue;
    const ps = (r) => r.parts[k].style;
    const cols = [
      { h: 'case', get: name },
      { h: 'x,y', get: (r) => (r.parts[k].box.x == null ? '' : `${r.parts[k].box.x},${r.parts[k].box.y}`) },
      { h: 'box', get: (r) => (r.parts[k].box.width == null ? '' : `${r.parts[k].box.width}x${r.parts[k].box.height}`) },
      ...geometryColumns(ps),
    ];
    const { kept, dropped } = thinByRest(rows, cols.slice(1), name);
    const sel = meta.parts[k] ? `\`${meta.parts[k]}\`` : 'tagged with `data-part`';
    const isPseudo = rows[0].parts[k].pseudo;
    md += `## Geometry — part \`${k}\`\n\n${sel}.${isPseudo ? ' A pseudo-element: its box is its computed size and inset, **before** any `transform`.' : ''}${rows[0].parts[k].outside ? ' Lives outside the case element (portalled); the offset is still from the case element.' : ''}\n\n${adaptiveTable(kept, cols)}\n\n`;
    if (dropped) md += `${dropped} rows identical to their \`rest\` row are omitted.\n\n`;
  }

  /* Colours, per theme */
  for (const t of themes) {
    const list = byTheme[t];
    md += `## Colours — theme \`${t}\`\n\n### The case element\n\n${adaptiveTable(list, [{ h: 'case', get: name }, ...colourColumns(rootStyle)])}\n\n`;
    for (const k of info.partNames) {
      const rows = list.filter((c) => c.parts?.[k]);
      if (!rows.length) continue;
      const table = adaptiveTable(rows, [{ h: 'case', get: name }, ...colourColumns((r) => r.parts[k].style)]);
      // A part with no colour of its own is not worth a table per theme.
      if (table.split('\n')[0] === '| case |') continue;
      md += `### Part \`${k}\`\n\n${table}\n\n`;
    }
    for (const which of ['after', 'before']) {
      const rows = list.filter((c) => c[which]);
      if (!rows.length) continue;
      const cols = [{ h: 'case', get: name }, ...pseudoColumns(which)];
      const { kept, dropped } = thinByRest(rows, cols.slice(1), name);
      md += `### The case element's \`::${which}\`\n\n${adaptiveTable(kept, cols)}\n\n`;
      if (dropped) md += `${dropped} rows identical to their \`rest\` row are omitted.\n\n`;
    }
  }

  /* Motion */
  md += `## Motion\n\n`;
  if (frozen) {
    const kinds = new Map();
    for (const a of frozen.animations) {
      const key = `${a.target}|${a.animationName}|${a.durationMs}|${a.iterations}|${a.easing}|${a.iterationProgress}`;
      if (!kinds.has(key)) kinds.set(key, { ...a, n: 0 });
      kinds.get(key).n++;
    }
    md += `**Frozen.** This component animates, so it is captured with motion on and every
animation paused at **${frozen.atMs}ms** after its start${frozen.why ? ` (${frozen.why})` : ''}. ${frozen.animations.length} animations
were paused:\n\n${mdTable(
      ['target', 'animation-name', 'duration', 'iterations', 'easing', 'progress through the iteration', 'count'],
      [...kinds.values()].map((a) => [code(a.target), code(a.animationName), `${a.durationMs}ms`, a.iterations, code(a.easing), a.iterationProgress, a.n]),
    )}\n\nThe \`transform\` values in the tables above are therefore the values at that instant.\n\n`;
  }
  if (motion) {
    md += `Read in a separate pass with \`prefers-reduced-motion: no-preference\` (under \`reduce\`
Fluent replaces every duration with 0.01ms).\n\n`;
    const tr = motion.computed.filter((g) => !String(g.transitionDuration).split(',').every((s) => parseFloat(s) === 0));
    if (tr.length) {
      md += `### CSS transitions\n\n${mdTable(
        ['target', 'property', 'duration', 'timing function', 'delay', 'cases'],
        tr.map((g) => [code(g.target), code(g.transitionProperty), code(g.transitionDuration), code(g.transitionTimingFunction), code(g.transitionDelay), `${g.cases.length} — e.g. \`${g.cases[0]}\``]),
      )}\n\n`;
    }
    const an = motion.computed.filter((g) => g.animationName !== 'none');
    if (an.length) {
      md += `### CSS animations\n\n${mdTable(
        ['target', 'animation-name', 'duration', 'timing function', 'iterations', 'direction', 'delay', 'cases'],
        an.map((g) => [code(g.target), code(g.animationName), code(g.animationDuration), code(g.animationTimingFunction), g.animationIterationCount, g.animationDirection, code(g.animationDelay), `${g.cases.length} — e.g. \`${g.cases[0]}\``]),
      )}\n\n`;
      for (const [kn, frames] of Object.entries(motion.keyframes)) {
        md += `\`@keyframes ${kn}\`\n\n${mdTable(['offset', 'declarations'], frames.map((f) => [code(f.offset), Object.entries(f.style).map(([p, v]) => `\`${p}: ${v}\``).join('; ')]))}\n\n`;
      }
    }
    if (motion.webAnimations.length) {
      md += `### Web Animations (\`element.animate\`)\n\nHow \`@fluentui/react-motion\` animates this component as it mounts. Not visible to \`getComputedStyle\`.\n\n${mdTable(
        ['target', 'keyframes', 'options'],
        motion.webAnimations.map((w) => [code(w.target), `\`${JSON.stringify(w.keyframes)}\``, `\`${JSON.stringify(w.options)}\``]),
      )}\n\n`;
    }
    if (!tr.length && !an.length && !motion.webAnimations.length) md += `Nothing in this component transitions or animates.\n\n`;
  }
  for (const m of meta.motion || []) md += `${fillPlaceholders(m, byTheme, problems)}\n\n`;

  /* Fidelity */
  if (fidelity?.length) {
    md += `## Is the forcing honest?\n\nEach hover / pressed / focus case is produced by forcing a pseudo-class or
setting react-tabster's attribute. This run also used a real pointer and a real
Tab press on the \`rest\` case and compared the **whole measured record** — the
element, its pseudo-elements and every part — with the forced case.\n\n${mdTable(
      ['state', 'real interaction on', 'compared with forced', 'how', 'identical', 'differences'],
      fidelity.map((f) => [
        code(f.state), code(f.restCase), code(f.forcedCase), f.method || '—',
        f.identical ? '**yes**' : '**NO**',
        f.differences.length ? f.differences.slice(0, 8).join('; ') + (f.differences.length > 8 ? `; … ${f.differences.length - 8} more` : '') : (f.ignored ? `— (not compared: ${f.ignored.join(', ')})` : '—'),
      ]),
    )}\n\n`;
  }
  return md;
}
