/**
 * lib/core.mjs — capturing a Core-tier section.
 *
 * The four Phase 0 controls are captured by the code in capture.mjs, which is
 * deliberately left as it was so that reference/manifest.json cannot change.
 * Everything else comes through here. The differences from Phase 0 are:
 *
 *   - a longer property list (CORE_STYLE_PROPS / CORE_PSEUDO_PROPS);
 *   - parts carry their position inside the case (`box.x`, `box.y`), may be a
 *     pseudo-element (`.fui-Slider__thumb::before`), and may live outside the
 *     case element altogether (`data-part-of`, for portalled overlays);
 *   - a pseudo-class can be forced on an element that is not the case element
 *     (the hidden <input> of a Radio or Switch);
 *   - animations can be frozen at a stated time;
 *   - durations and easings are read in a separate pass with reduced motion
 *     switched OFF, because Fluent's reduced-motion rules replace them all
 *     with 0.01ms;
 *   - forcing is verified against a real pointer as well as a real Tab press.
 */

import fsp from 'node:fs/promises';
import path from 'node:path';

/* ------------------------------------------------------- measured properties */

/** The Phase 0 list, verbatim. manifest.json's `styleProps`. */
export const STYLE_PROPS = [
  'width', 'height', 'minWidth',
  'boxSizing',
  'paddingTop', 'paddingRight', 'paddingBottom', 'paddingLeft',
  'marginTop', 'marginRight', 'marginBottom', 'marginLeft',
  'borderTopWidth', 'borderRightWidth', 'borderBottomWidth', 'borderLeftWidth',
  'borderTopStyle',
  'borderTopColor', 'borderRightColor', 'borderBottomColor', 'borderLeftColor',
  'borderTopLeftRadius', 'borderTopRightRadius', 'borderBottomRightRadius', 'borderBottomLeftRadius',
  'backgroundColor', 'color',
  'fontFamily', 'fontSize', 'fontWeight', 'lineHeight', 'letterSpacing',
  'columnGap', 'rowGap',
  'boxShadow',
  'outlineWidth', 'outlineStyle', 'outlineColor',
  'display', 'cursor', 'opacity',
];

/** The Phase 0 pseudo-element list, verbatim. manifest.json's `pseudoProps`. */
export const PSEUDO_PROPS = [
  'content', 'position', 'top', 'right', 'bottom', 'left', 'width', 'height',
  'borderTopWidth', 'borderRightWidth', 'borderBottomWidth', 'borderLeftWidth',
  'borderTopStyle', 'borderBottomStyle',
  'borderTopColor', 'borderRightColor', 'borderBottomColor', 'borderLeftColor',
  'borderTopLeftRadius', 'borderBottomLeftRadius',
  'backgroundColor', 'transform', 'boxSizing',
];

/**
 * Core tier: the Phase 0 list first and unchanged, then what the new
 * components need. Append only.
 */
export const CORE_STYLE_PROPS = [
  ...STYLE_PROPS,
  'minHeight', 'maxWidth', 'maxHeight',
  'borderRightStyle', 'borderBottomStyle', 'borderLeftStyle',
  'outlineOffset',
  'position', 'top', 'right', 'bottom', 'left', 'zIndex',
  'flexDirection', 'flexWrap', 'alignItems', 'justifyContent', 'flexGrow', 'flexShrink',
  'gridTemplateColumns', 'gridTemplateRows',
  'overflowX', 'overflowY', 'textOverflow', 'whiteSpace', 'textAlign', 'verticalAlign',
  'fontStyle', 'textDecorationLine', 'textDecorationStyle', 'textDecorationColor', 'textDecorationThickness',
  'backgroundImage', 'backgroundSize', 'backgroundPosition',
  'maskImage',
  'fill', 'stroke', 'strokeWidth',
  'transform', 'translate', 'rotate', 'scale', 'filter',
  'visibility', 'pointerEvents', 'resize',
  'content',
];

export const CORE_PSEUDO_PROPS = [
  ...PSEUDO_PROPS,
  'borderRightStyle', 'borderLeftStyle',
  'borderTopRightRadius', 'borderBottomRightRadius',
  'marginTop', 'marginRight', 'marginBottom', 'marginLeft',
  'minWidth', 'minHeight', 'flexGrow',
  'display', 'opacity', 'zIndex',
  'boxShadow', 'backgroundImage',
  'outlineWidth', 'outlineStyle', 'outlineColor', 'outlineOffset',
];

/** Read with reduced motion OFF. See collectMotion. */
export const MOTION_PROPS = [
  'transitionProperty', 'transitionDuration', 'transitionTimingFunction', 'transitionDelay',
  'animationName', 'animationDuration', 'animationTimingFunction', 'animationDelay',
  'animationIterationCount', 'animationDirection', 'animationFillMode',
];

/* ---------------------------------------------------------------- page glue */

export function pageUrl(baseUrl, { theme, font, section }) {
  const u = new URL(baseUrl);
  u.searchParams.set('theme', theme);
  u.searchParams.set('font', font);
  u.searchParams.set('section', section);
  return u.toString();
}

export async function waitReady(page) {
  await page.waitForFunction(() => document.documentElement.dataset.ready === '1', null, { timeout: 30000 });
}

/** The same font diagnostics Phase 0 records, with the face list in a stable order. */
export async function readFontDiagnostics(page) {
  return page.evaluate(() => {
    const d = document.documentElement.dataset;
    const provider = document.querySelector('.provider');
    return {
      fontWarning: d.fontWarning || null,
      fontLoadedWeights: d.fontLoaded ? d.fontLoaded.split(',').map(Number) : [],
      fontFingerprint: d.fontFingerprint ? JSON.parse(d.fontFingerprint) : null,
      resolvedFontFamily: provider
        ? getComputedStyle(provider).getPropertyValue('--fontFamilyBase').trim()
        : null,
      // document.fonts iterates in the order the faces finished loading, which
      // is a race. Sort, so two runs write the same bytes.
      registeredFaces: [...document.fonts]
        .map((f) => ({ family: f.family, weight: f.weight, status: f.status }))
        .sort((a, b) => (a.family + a.weight < b.family + b.weight ? -1 : 1)),
    };
  });
}

/** The section's own description of itself (parts, grammar, notes, freeze...). */
export async function readSectionMeta(page) {
  return page.evaluate(() => window.__REFERENCE__);
}

/* ------------------------------------------------------------------ forcing */

/** Set the attributes the page declared. `data-force-attr` may list several. */
export async function applyForcedAttributes(page) {
  return page.evaluate(() => {
    let n = 0;
    for (const el of document.querySelectorAll('[data-force-attr]')) {
      for (const a of el.dataset.forceAttr.split(/\s+/).filter(Boolean)) el.setAttribute(a, '');
      n++;
    }
    return n;
  });
}

/** Dispatch the input events used by Fluent for visual state held in React. */
async function applyStateEvents(page) {
  await page.evaluate(() => {
    for (const el of document.querySelectorAll('[data-force-event]')) {
      for (const type of el.dataset.forceEvent.split(/\s+/)) {
        if (type === 'focusin' || type === 'focus') {
          el.dispatchEvent(new FocusEvent(type, { bubbles: type === 'focusin' }));
        } else if (type === 'mouseover' || type === 'mousedown') {
          el.dispatchEvent(new MouseEvent(type, { bubbles: true, button: 0, buttons: type === 'mousedown' ? 1 : 0 }));
        } else {
          throw new Error(`Unknown visual state event ${type}`);
        }
      }
    }
  });
}

/**
 * Force :hover / :active / :focus / :focus-within through CDP on every element
 * that asks for it — case elements and inner elements alike.
 */
export async function applyForcedPseudoStates(page, cdp) {
  const specs = await page.evaluate(() =>
    Array.from(document.querySelectorAll('[data-force-pseudo]')).map((el, i) => {
      el.setAttribute('data-force-id', String(i));
      const owner = el.closest('[data-case]');
      return {
        id: i,
        case: owner ? owner.dataset.case : null,
        pseudo: el.dataset.forcePseudo.split(/\s+/).filter(Boolean),
      };
    }),
  );
  await cdp.send('DOM.enable');
  await cdp.send('CSS.enable');
  const { root } = await cdp.send('DOM.getDocument', { depth: 0 });
  let applied = 0;
  const failures = [];
  for (const s of specs) {
    const { nodeId } = await cdp.send('DOM.querySelector', {
      nodeId: root.nodeId,
      selector: `[data-force-id="${s.id}"]`,
    });
    if (!nodeId) { failures.push(s.case ?? `#${s.id}`); continue; }
    await cdp.send('CSS.forcePseudoState', { nodeId, forcedPseudoClasses: s.pseudo });
    applied++;
  }
  return { applied, expected: specs.length, failures };
}

/* -------------------------------------------------------------- stabilising */

/**
 * Wait until nothing on the page is still moving: every finite animation has
 * finished and two consecutive geometry samples are identical. Overlays are
 * positioned asynchronously by Fluent's positioning hook, so `load` and two
 * animation frames are not enough for them.
 */
export async function waitStable(page, { timeout = 8000 } = {}) {
  return page.evaluate(async (timeout) => {
    const deadline = performance.now() + timeout;
    const finite = () =>
      document.getAnimations().filter((a) => {
        const t = a.effect?.getComputedTiming?.();
        return t && Number.isFinite(t.endTime) && a.playState !== 'finished' && a.playState !== 'paused' && a.playState !== 'idle';
      });
    while (finite().length && performance.now() < deadline) {
      await new Promise((r) => setTimeout(r, 30));
    }
    const sig = () => {
      const parts = [];
      for (const el of document.querySelectorAll('[data-case],[data-part-of]')) {
        const r = el.getBoundingClientRect();
        parts.push(`${r.x.toFixed(2)},${r.y.toFixed(2)},${r.width.toFixed(2)},${r.height.toFixed(2)},${getComputedStyle(el).opacity}`);
      }
      return parts.join('|') + '#' + document.documentElement.scrollHeight;
    };
    let last = sig();
    let same = 0;
    let samples = 0;
    while (same < 3 && performance.now() < deadline) {
      await new Promise((r) => setTimeout(r, 60));
      const now = sig();
      same = now === last ? same + 1 : 0;
      last = now;
      samples++;
    }
    return { stable: same >= 3, samples, pendingFinite: finite().length };
  }, timeout);
}

/** Grow the viewport to hold the whole page, so no overlay meets its edge. */
export async function fitViewport(page, viewport) {
  let height = viewport.height;
  for (let i = 0; i < 4; i++) {
    const need = await page.evaluate(() => Math.ceil(document.documentElement.scrollHeight));
    if (need <= height) break;
    height = need;
    await page.setViewportSize({ width: viewport.width, height });
    await waitStable(page);
  }
  return { width: viewport.width, height };
}

/* ----------------------------------------------------------------- freezing */

/**
 * Pause every running animation and seek it to `atMs`. Returns what was
 * frozen, so the manifest can say exactly which frame the numbers describe.
 */
export async function freezeAnimations(page, atMs) {
  return page.evaluate((atMs) => {
    const describe = (el, pseudo) => {
      const owner = el.closest('[data-case]');
      const cls = [...el.classList].find((c) => c.startsWith('fui-')) || el.tagName.toLowerCase();
      return { case: owner ? owner.dataset.case : null, target: cls + (pseudo || '') };
    };
    const out = [];
    for (const a of document.getAnimations()) {
      const eff = a.effect;
      const t = eff?.getComputedTiming?.();
      if (!t || !eff.target) continue;
      a.pause();
      a.currentTime = atMs;
      const after = eff.getComputedTiming();
      out.push({
        ...describe(eff.target, eff.pseudoElement),
        animationName: a.animationName ?? null,
        durationMs: t.duration,
        iterations: t.iterations === Infinity ? 'infinite' : t.iterations,
        easing: t.easing,
        currentTimeMs: atMs,
        iterationProgress: after.progress == null ? null : +after.progress.toFixed(6),
      });
    }
    return out;
  }, atMs);
}

/* --------------------------------------------------------------- collecting */

/** Injected as a page function; keep it self-contained. */
function collectInPage(args) {
  const { styleProps, pseudoProps, partSelectors, only } = args;
  const rnd = (n) => +n.toFixed(2);
  const num = (v) => {
    const n = parseFloat(v);
    return Number.isFinite(n) ? n : null;
  };
  const readStyle = (el, pseudo, props) => {
    const cs = getComputedStyle(el, pseudo || null);
    const o = {};
    for (const p of props) o[p] = cs[p];
    return o;
  };
  const hasPseudo = (el, which) => {
    const c = getComputedStyle(el, which).content;
    return !!c && c !== 'none' && c !== 'normal';
  };
  const describe = (el) => [...el.classList].find((c) => c.startsWith('fui-')) || el.tagName.toLowerCase();

  // A pseudo-element has no getBoundingClientRect. Its size is its computed
  // width/height (used values, in px, for anything that generates a box); its
  // position can be derived when it is absolutely positioned against its own
  // originating element. `transform` is NOT applied: read it from the style.
  const pseudoBox = (el, pseudo, rootRect) => {
    const cs = getComputedStyle(el, pseudo);
    const ecs = getComputedStyle(el);
    const box = {};
    let w = num(cs.width);
    let h = num(cs.height);
    if (cs.boxSizing !== 'border-box') {
      if (w != null) w += num(cs.paddingLeft) + num(cs.paddingRight) + num(cs.borderLeftWidth) + num(cs.borderRightWidth);
      if (h != null) h += num(cs.paddingTop) + num(cs.paddingBottom) + num(cs.borderTopWidth) + num(cs.borderBottomWidth);
    }
    if (cs.position === 'absolute' && ecs.position !== 'static' && num(cs.left) != null && num(cs.top) != null) {
      const er = el.getBoundingClientRect();
      box.x = rnd(er.x + num(ecs.borderLeftWidth) + num(cs.left) + (num(cs.marginLeft) || 0) - rootRect.x);
      box.y = rnd(er.y + num(ecs.borderTopWidth) + num(cs.top) + (num(cs.marginTop) || 0) - rootRect.y);
    }
    if (w != null) box.width = rnd(w);
    if (h != null) box.height = rnd(h);
    return box;
  };

  const elementPart = (sub, rootRect) => {
    const sr = sub.getBoundingClientRect();
    return {
      box: { x: rnd(sr.x - rootRect.x), y: rnd(sr.y - rootRect.y), width: rnd(sr.width), height: rnd(sr.height) },
      style: readStyle(sub, null, styleProps),
    };
  };

  // Elements that belong to a case but are not inside it: portalled surfaces
  // and their triggers.
  const external = new Map();
  for (const el of document.querySelectorAll('[data-part-of]')) {
    const key = el.dataset.partOf;
    if (!external.has(key)) external.set(key, []);
    external.get(key).push(el);
  }

  const cases = Array.from(document.querySelectorAll('[data-case]'));
  return cases
    .filter((el) => !only || only.includes(el.dataset.case))
    .map((el) => {
      const r = el.getBoundingClientRect();
      const parts = {};

      for (const [k, spec] of Object.entries(partSelectors)) {
        const m = /^(.*?)(::before|::after)?$/.exec(spec.trim());
        const sel = m[1].trim();
        const pseudo = m[2] || null;
        const sub = !sel ? el : el.matches(sel) ? el : el.querySelector(sel);
        if (!sub) continue;
        // Rendered but display:none (a hidden clear button): there is no box.
        if (!sub.getClientRects().length) continue;
        if (pseudo) {
          if (!hasPseudo(sub, pseudo)) continue;
          parts[k] = { pseudo, box: pseudoBox(sub, pseudo, r), style: readStyle(sub, pseudo, styleProps) };
        } else {
          parts[k] = elementPart(sub, r);
        }
      }
      // Explicitly tagged descendants, and explicitly tagged outsiders.
      for (const sub of el.querySelectorAll('[data-part]:not([data-part-of])')) {
        if (sub.closest('[data-case]') !== el) continue;
        parts[sub.dataset.part] = elementPart(sub, r);
      }
      const outside = [];
      for (const sub of external.get(el.dataset.case) || []) {
        parts[sub.dataset.part] = { ...elementPart(sub, r), outside: true };
        const sr = sub.getBoundingClientRect();
        outside.push({ x: sr.x + window.scrollX, y: sr.y + window.scrollY, width: sr.width, height: sr.height });
      }

      const forcedDescendants = [];
      for (const sub of el.querySelectorAll('[data-force-pseudo],[data-force-attr],[data-force-event]')) {
        if (sub.closest('[data-case]') !== el) continue;
        forcedDescendants.push({
          target: describe(sub),
          ...(sub.dataset.forcePseudo ? { pseudo: sub.dataset.forcePseudo.split(/\s+/).filter(Boolean) } : {}),
          ...(sub.dataset.forceAttr ? { attr: sub.dataset.forceAttr } : {}),
          ...(sub.dataset.forceEvent ? { events: sub.dataset.forceEvent.split(/\s+/) } : {}),
        });
      }

      const after = hasPseudo(el, '::after') ? readStyle(el, '::after', pseudoProps) : null;
      const before = hasPseudo(el, '::before') ? readStyle(el, '::before', pseudoProps) : null;
      return {
        case: el.dataset.case,
        tag: el.tagName.toLowerCase(),
        pad: el.dataset.casePad ? Number(el.dataset.casePad) : 0,
        forcedPseudo: el.dataset.forcePseudo ? el.dataset.forcePseudo.split(/\s+/).filter(Boolean) : [],
        forcedAttr: el.dataset.forceAttr || null,
        forcedDescendants,
        // Document coordinates: scroll-independent, so they are stable to record.
        box: { x: rnd(r.x + window.scrollX), y: rnd(r.y + window.scrollY), width: rnd(r.width), height: rnd(r.height) },
        outside,
        style: readStyle(el, null, styleProps),
        ...(after ? { after } : {}),
        ...(before ? { before } : {}),
        parts,
      };
    });
}

export async function collectCases(page, partSelectors, only = null) {
  return page.evaluate(collectInPage, {
    styleProps: CORE_STYLE_PROPS,
    pseudoProps: CORE_PSEUDO_PROPS,
    partSelectors,
    only,
  });
}

/* ------------------------------------------------------------------- motion */

/** Installed before the page's own script: log every Web Animations call. */
function installAnimateLog() {
  window.__WAAPI__ = [];
  const orig = Element.prototype.animate;
  Element.prototype.animate = function patchedAnimate(keyframes, options) {
    try {
      window.__WAAPI__.push({
        el: this,
        keyframes: JSON.parse(JSON.stringify(keyframes)),
        options: typeof options === 'number' ? { duration: options } : JSON.parse(JSON.stringify(options || {})),
      });
    } catch { /* never let logging break the page */ }
    return orig.call(this, keyframes, options);
  };
}

function collectMotionInPage({ motionProps, partSelectors }) {
  const read = (el, pseudo) => {
    const cs = getComputedStyle(el, pseudo || null);
    const o = {};
    for (const p of motionProps) o[p] = cs[p];
    return o;
  };
  const zero = (v) => String(v).split(',').every((s) => parseFloat(s) === 0);
  const trivial = (o) => zero(o.transitionDuration) && o.animationName === 'none';
  const hasPseudo = (el, which) => {
    const c = getComputedStyle(el, which).content;
    return !!c && c !== 'none' && c !== 'normal';
  };
  const describe = (el) => [...el.classList].find((c) => c.startsWith('fui-')) || el.tagName.toLowerCase();

  const records = [];
  const push = (caseName, target, o) => { if (!trivial(o)) records.push({ case: caseName, target, ...o }); };
  for (const el of document.querySelectorAll('[data-case]')) {
    const name = el.dataset.case;
    push(name, 'root', read(el));
    for (const which of ['::before', '::after']) if (hasPseudo(el, which)) push(name, which, read(el, which));
    for (const [k, spec] of Object.entries(partSelectors)) {
      const m = /^(.*?)(::before|::after)?$/.exec(spec.trim());
      const sel = m[1].trim();
      const pseudo = m[2] || null;
      const sub = !sel ? el : el.matches(sel) ? el : el.querySelector(sel);
      if (!sub) continue;
      if (pseudo && !hasPseudo(sub, pseudo)) continue;
      push(name, `parts.${k}`, read(sub, pseudo));
    }
    // Anything else inside the case that moves and was not declared as a part.
    for (const sub of el.querySelectorAll('*')) {
      if (sub.closest('[data-case]') !== el) continue;
      const o = read(sub);
      if (!trivial(o)) push(name, `descendant ${describe(sub)}`, o);
    }
    for (const sub of document.querySelectorAll(`[data-part-of="${CSS.escape(name)}"]`)) {
      push(name, `parts.${sub.dataset.part}`, read(sub));
    }
  }

  // The @keyframes the animations above name. Griffel inserts them with
  // insertRule, so they are only in the CSSOM.
  const wanted = new Set(records.flatMap((r) => r.animationName.split(',').map((s) => s.trim())).filter((n) => n && n !== 'none'));
  const keyframes = {};
  const walk = (rules) => {
    for (const rule of rules) {
      if (rule.type === CSSRule.KEYFRAMES_RULE && wanted.has(rule.name)) {
        keyframes[rule.name] = [...rule.cssRules].map((kf) => {
          const style = {};
          for (const p of kf.style) style[p] = kf.style.getPropertyValue(p);
          return { offset: kf.keyText, style };
        });
      } else if (rule.cssRules) {
        walk(rule.cssRules);
      }
    }
  };
  for (const sheet of document.styleSheets) {
    try { walk(sheet.cssRules); } catch { /* cross-origin: none here */ }
  }

  // Web Animations calls: this is how @fluentui/react-motion animates overlay
  // surfaces. None of it is visible to getComputedStyle.
  const waapi = (window.__WAAPI__ || []).map((e) => {
    const owner = e.el.closest?.('[data-case]');
    const partOf = e.el.closest?.('[data-part-of]');
    return {
      case: owner ? owner.dataset.case : partOf ? partOf.dataset.partOf : null,
      target: describe(e.el),
      keyframes: e.keyframes,
      options: e.options,
    };
  });
  return { records, keyframes, waapi };
}

/**
 * Durations, easings, keyframes. Loaded in its own context with
 * `prefers-reduced-motion: no-preference`, because under `reduce` Fluent's own
 * rules replace every duration with 0.01ms and @fluentui/react-motion replaces
 * every Web Animation with a 1ms one.
 */
export async function collectMotion({ browser, baseUrl, theme, font, viewport, section, partSelectors, locale }) {
  const context = await browser.newContext({
    viewport, locale, deviceScaleFactor: 1, reducedMotion: 'no-preference', colorScheme: 'light', forcedColors: 'none',
  });
  await context.addInitScript(installAnimateLog);
  const page = await context.newPage();
  await page.goto(pageUrl(baseUrl, { theme, font, section }), { waitUntil: 'load' });
  await waitReady(page);
  await applyForcedAttributes(page);
  const cdp = await context.newCDPSession(page);
  await applyForcedPseudoStates(page, cdp);
  await page.waitForTimeout(700);
  const raw = await page.evaluate(collectMotionInPage, { motionProps: MOTION_PROPS, partSelectors });
  await context.close();
  return groupMotion(raw);
}

/** Collapse per-case motion records into groups of cases that share values. */
function groupMotion({ records, keyframes, waapi }) {
  const groups = new Map();
  for (const r of records) {
    const { case: name, ...values } = r;
    const key = JSON.stringify(values);
    if (!groups.has(key)) groups.set(key, { ...values, cases: [] });
    groups.get(key).cases.push(name);
  }
  const w = new Map();
  for (const e of waapi) {
    const { case: name, ...values } = e;
    const key = JSON.stringify(values);
    if (!w.has(key)) w.set(key, { ...values, cases: [] });
    if (name && !w.get(key).cases.includes(name)) w.get(key).cases.push(name);
  }
  return { computed: [...groups.values()], keyframes, webAnimations: [...w.values()] };
}

/* ---------------------------------------------------------------- capturing */

export function pngPath(outRoot, theme, dpr, caseName) {
  return path.join(outRoot, theme, `${dpr}x`, `${caseName.replace(/\//g, '__')}.png`);
}

/**
 * Capture one Core section in one theme at one scale.
 * Returns { cases, meta, fontDiag, consoleErrors, attrCount, pseudo, frozen, stable }.
 */
export async function captureCoreSection({ browser, baseUrl, theme, section, dpr, font, viewport, outRoot, png }) {
  // The first load only asks the section what it needs.
  const probe = await browser.newContext({ viewport, deviceScaleFactor: 1 });
  const probePage = await probe.newPage();
  await probePage.goto(pageUrl(baseUrl, { theme, font, section }), { waitUntil: 'load' });
  await waitReady(probePage);
  const meta = (await readSectionMeta(probePage)).current;
  await probe.close();
  if (!meta || meta.id !== section) throw new Error(`section "${section}" is not registered on the page`);

  const frozenMode = !!meta.freeze;
  const context = await browser.newContext({
    viewport,
    locale: meta.locale,
    deviceScaleFactor: dpr,
    // Animated components are captured with motion ON and every animation
    // paused at a stated time; everything else as in Phase 0.
    reducedMotion: frozenMode ? 'no-preference' : 'reduce',
    colorScheme: 'light',
    forcedColors: 'none',
  });
  const page = await context.newPage();
  const consoleErrors = [];
  page.on('console', (m) => { if (m.type() === 'error') consoleErrors.push(m.text()); });
  page.on('pageerror', (e) => consoleErrors.push(String(e)));

  await page.goto(pageUrl(baseUrl, { theme, font, section }), { waitUntil: 'load' });
  await waitReady(page);
  const fontDiag = await readFontDiagnostics(page);

  const usedViewport = meta.fitViewport ? await fitViewport(page, viewport) : viewport;

  if (meta.advanced) await applyStateEvents(page);
  const attrCount = await applyForcedAttributes(page);
  const cdp = await context.newCDPSession(page);
  const pseudo = await applyForcedPseudoStates(page, cdp);
  await page.waitForTimeout(250);

  let frozen = null;
  if (frozenMode) {
    // Let entrance effects finish, then stop the clock.
    await page.waitForTimeout(300);
    frozen = { atMs: meta.freeze.atMs, why: meta.freeze.why || null, animations: await freezeAnimations(page, meta.freeze.atMs) };
  }
  // An open Menu or Popover moves real focus into itself. Nothing on these
  // pages is meant to hold real focus (every focus case is forced), so drop it.
  await page.evaluate(() => document.activeElement?.blur?.());
  const stable = await waitStable(page);

  const cases = await collectCases(page, meta.parts);

  if (png) {
    // The whole page, for a person. Not a comparison artefact.
    const pageFile = path.join(outRoot, theme, `${dpr}x`, '_pages', `${section}.png`);
    await fsp.mkdir(path.dirname(pageFile), { recursive: true });
    const raster = await page.screenshot({
      path: pageFile,
      fullPage: !meta.fitViewport,
      animations: frozenMode ? 'allow' : 'disabled',
      // Advanced matrices can have hundreds of composite specimens. At 2x,
      // the whole-page paint and PNG encoding can exceed Playwright's 30s.
      timeout: meta.advanced ? 120_000 : undefined,
    });
    if (meta.advanced && Number.isInteger(dpr)) {
      const { writeAdvancedCrops } = await import('./advanced-crops.mjs');
      await writeAdvancedCrops({
        page, raster, cases, dpr, outRoot, fileFor: (name) => pngPath(outRoot, theme, dpr, name),
      });
      await context.close();
      return { cases, meta, fontDiag, consoleErrors, attrCount, pseudo, frozen, stable, usedViewport };
    }
    if (frozenMode) await freezeAnimations(page, meta.freeze.atMs);

    for (const c of cases) {
      const pad = c.pad || 0;
      const loc = page.locator(`[data-case="${c.case}"]`);
      await loc.scrollIntoViewIfNeeded();
      // page.screenshot({clip}) is VIEWPORT-relative, so measure after scrolling.
      const vp = await loc.evaluate((el) => {
        const r = el.getBoundingClientRect();
        const rects = [r];
        for (const sub of document.querySelectorAll(`[data-part-of="${CSS.escape(el.dataset.case)}"]`)) {
          rects.push(sub.getBoundingClientRect());
        }
        return {
          x: r.x, y: r.y,
          x0: Math.min(...rects.map((q) => q.x)),
          y0: Math.min(...rects.map((q) => q.y)),
          x1: Math.max(...rects.map((q) => q.x + q.width)),
          y1: Math.max(...rects.map((q) => q.y + q.height)),
        };
      });
      // Grow outward to whole CSS pixels so the PNG has stable integer
      // dimensions and no part of the element is sliced off. A case with
      // outside parts (an overlay and its trigger) is cropped to their union.
      const x0 = Math.max(0, Math.floor(vp.x0 - pad));
      const y0 = Math.max(0, Math.floor(vp.y0 - pad));
      const x1 = Math.min(usedViewport.width, Math.ceil(vp.x1 + pad));
      const y1 = Math.min(usedViewport.height, Math.ceil(vp.y1 + pad));
      const clip = { x: x0, y: y0, width: Math.max(1, x1 - x0), height: Math.max(1, y1 - y0) };

      const file = pngPath(outRoot, theme, dpr, c.case);
      await fsp.mkdir(path.dirname(file), { recursive: true });
      await page.screenshot({ path: file, clip, animations: frozenMode ? 'allow' : 'disabled', scale: 'device' });
      c.png = path.relative(outRoot, file);
      // Offset of the case element's own top-left inside the PNG, in CSS px.
      c.pngInset = { left: +(vp.x - x0).toFixed(2), top: +(vp.y - y0).toFixed(2) };
      c.pngSizeCssPx = { width: clip.width, height: clip.height };
      c.pngSizeDevicePx = { width: clip.width * dpr, height: clip.height * dpr };
    }
  }

  await context.close();
  return { cases, meta, fontDiag, consoleErrors, attrCount, pseudo, frozen, stable, usedViewport };
}

/* --------------------------------------------- real-interaction verification */

const flatten = (rec) => {
  const out = {};
  const put = (prefix, obj) => { for (const [k, v] of Object.entries(obj || {})) out[`${prefix}.${k}`] = v; };
  out['box.width'] = rec.box.width;
  out['box.height'] = rec.box.height;
  put('style', rec.style);
  if (rec.after) put('after', rec.after); else out.after = null;
  if (rec.before) put('before', rec.before); else out.before = null;
  for (const [k, p] of Object.entries(rec.parts || {})) {
    put(`parts.${k}.box`, p.box);
    put(`parts.${k}.style`, p.style);
  }
  return out;
};

const diffRecords = (real, forced) => {
  const a = flatten(real);
  const b = flatten(forced);
  const diffs = [];
  for (const k of new Set([...Object.keys(a), ...Object.keys(b)])) {
    // The pointer itself is not part of the appearance.
    if (k.endsWith('.cursor')) continue;
    if (a[k] !== b[k]) diffs.push(`${k}: real=${a[k]} forced=${b[k]}`);
  }
  return diffs;
};

/**
 * Every hover / pressed / focus case in the manifest is produced by forcing.
 * This checks the forcing: it puts a real pointer over, presses a real mouse
 * button on, and really tabs onto the `rest` member of each declared family,
 * and compares the complete measured record with the forced case.
 */
export async function verifyInteractionFidelity({ browser, baseUrl, theme, font, viewport, section, meta }) {
  if (!meta.fidelity?.length) return [];
  const context = await browser.newContext({ viewport, locale: meta.locale, deviceScaleFactor: 1, reducedMotion: 'reduce', colorScheme: 'light', forcedColors: 'none' });
  const page = await context.newPage();
  await page.goto(pageUrl(baseUrl, { theme, font, section }), { waitUntil: 'load' });
  await waitReady(page);
  if (meta.fitViewport) await fitViewport(page, viewport);
  if (meta.advanced) await applyStateEvents(page);
  await applyForcedAttributes(page);
  const cdp = await context.newCDPSession(page);
  await applyForcedPseudoStates(page, cdp);
  await page.waitForTimeout(250);
  await waitStable(page);

  const one = async (name) => (await collectCases(page, meta.parts, [name]))[0] ?? null;
  const results = [];
  // Scrolling a composite into view can bring its layout under the pointer
  // before a focus-only check. Start with the pointer outside the specimens.
  if (meta.advanced) await page.mouse.move(0, 0);

  for (const fam of meta.fidelity) {
    const restLoc = page.locator(`[data-case="${fam.rest}"]`);
    if (!(await restLoc.count())) {
      results.push({ restCase: fam.rest, state: '*', identical: false, differences: [`rest case not found: ${fam.rest}`] });
      continue;
    }
    await restLoc.scrollIntoViewIfNeeded();
    const point = async () =>
      restLoc.evaluate((el, target) => {
        const t = target ? el.querySelector(target) || el : el;
        const r = t.getBoundingClientRect();
        return { x: r.x + r.width / 2, y: r.y + r.height / 2 };
      }, fam.target || null);

    for (const state of ['hover', 'pressed', 'focus']) {
      const forcedName = fam[state];
      if (!forcedName) continue;
      // react-tabster strips its focus attributes from every element whenever
      // keyboard mode ends, which the pointer checks before this one cause.
      // Put the forced ones back before reading a forced case.
      if (meta.advanced) await applyStateEvents(page);
      await applyForcedAttributes(page);
      const forced = await one(forcedName);
      if (!forced) {
        results.push({ restCase: fam.rest, forcedCase: forcedName, state, identical: false, differences: ['forced case not found'] });
        continue;
      }
      let method;
      let landed = true;
      if (state !== 'focus') {
        // A pointer check must start in pointer mode. An earlier Tab leaves
        // tabster in keyboard mode until a mouse button goes down, and in that
        // mode anything that takes focus on hover would get a keyboard ring.
        await page.mouse.click(1, 1);
        await applyForcedAttributes(page);
      }
      if (state === 'hover') {
        const p = await point();
        await page.mouse.move(p.x, p.y);
        method = 'real pointer over the control';
      } else if (state === 'pressed') {
        const p = await point();
        await page.mouse.move(p.x, p.y);
        await page.mouse.down();
        method = 'real pointer over the control, primary button held';
      } else {
        // Real keyboard focus. Tab is what arms tabster's keyboard mode.
        const focusSel = 'button,input,textarea,select,a[href],[tabindex]';
        const selector = fam.focusTarget || focusSel;
        await restLoc.evaluate((el, sel) => (el.matches(sel) ? el : el.querySelector(sel))?.focus(), selector);
        await page.keyboard.press('Shift+Tab');
        await page.keyboard.press('Tab');
        const focusLanded = () => restLoc.evaluate((el, target) => {
          if (target) return el.querySelector(target) === document.activeElement;
          return el === document.activeElement || el.contains(document.activeElement);
        }, fam.focusTarget || null);
        landed = await focusLanded();
        method = 'focus(), Shift+Tab, Tab';
        if (!landed) {
          // Roving tabindex: Tab went elsewhere. Keyboard mode is armed now, so
          // a programmatic focus gets the keyboard ring.
          await restLoc.evaluate((el, sel) => (el.matches(sel) ? el : el.querySelector(sel))?.focus(), selector);
          landed = await focusLanded();
          method = 'Tab to arm keyboard mode, then focus()';
        }
      }
      await page.waitForTimeout(200);
      const real = await one(fam.rest);
      const ignore = fam.ignore?.[state] || [];
      const differences = diffRecords(real, forced).filter((d) => !ignore.some((p) => d.startsWith(p)));
      results.push({
        restCase: fam.rest,
        forcedCase: forcedName,
        state,
        method,
        landed,
        identical: differences.length === 0 && landed,
        differences,
        ...(ignore.length ? { ignored: ignore } : {}),
      });

      if (state === 'pressed') await page.mouse.up();
      await page.mouse.move(0, 0);
      await page.evaluate(() => document.activeElement?.blur?.());
      await page.waitForTimeout(80);
    }
  }
  await context.close();
  return results;
}
