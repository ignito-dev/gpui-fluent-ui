#!/usr/bin/env node
/**
 * capture.mjs — drive the reference page through headless Chromium and write,
 * for every element carrying a `data-case` attribute:
 *
 *   captures/<theme>/<dpr>x/<case>.png            a tight crop of that element
 *   captures/<theme>/<dpr>x/_pages/<section>.png  the whole section, for a person
 *   captures/<theme>/manifest-<dpr>x.json         full record, Phase 0 controls
 *   captures/<theme>/manifests/<id>-<dpr>x.json   full record, one component
 *   captures/diagnostics.json                     what was forced, what failed
 *
 * and the checked-in numeric contract:
 *
 *   manifest.json, CASES.md, MEASUREMENTS.md      Button, Input, Checkbox, Dialog
 *   manifests/<id>.json                           one Core or Advanced component
 *   cases/<id>.md, measurements/<id>.md           its case names and tables
 *   manifests/index.json                          what exists, with case counts
 *
 * Every interaction state is forced through the browser itself (see src/force.js):
 * CSS.forcePseudoState over the DevTools Protocol for :hover / :active /
 * :focus-within, and @fluentui/react-tabster's own `data-fui-focus-*` attributes
 * for the keyboard focus ring. This project never declares a hover, pressed or
 * focus colour of its own, so the numbers below are Fluent's.
 *
 * Usage:
 *   node capture.mjs                        # everything: 3 themes, @1x and @2x
 *   node capture.mjs --themes light --dpr 1 # fast subset
 *   node capture.mjs --sections slider,switch   # only these components
 *   node capture.mjs --sections legacy      # only Button, Input, Checkbox, Dialog
 *   node capture.mjs --sections core        # only the Core tier
 *   node capture.mjs --sections advanced    # only the Advanced tier
 *   node capture.mjs --no-png               # numbers and docs only
 *   node capture.mjs --no-build             # reuse the existing dist/
 *   node capture.mjs --contract-out DIR     # write the checked-in files to DIR instead
 *   node capture.mjs --jobs 3               # theme/scale combinations in parallel
 *   node capture.mjs --text-layout whole-pixel  # see README, "Text layout"
 *   node capture.mjs --font selawik --out captures-selawik --no-docs
 *   node capture.mjs --viewport 1440x1000 --dpr 1,2,3
 */

import fs from 'node:fs';
import fsp from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright';
import { build, preview } from 'vite';
import {
  STYLE_PROPS, PSEUDO_PROPS, CORE_STYLE_PROPS, CORE_PSEUDO_PROPS, MOTION_PROPS,
  captureCoreSection, collectMotion, verifyInteractionFidelity, waitReady,
} from './lib/core.mjs';
import { compactCore } from './lib/contract.mjs';
import { writeCoreCasesMd, writeCoreMeasurementsMd } from './lib/docs.mjs';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const CONFIG_FILE = path.join(HERE, 'vite.config.mjs');

/* ----------------------------------------------------------------- options */

function parseArgs(argv) {
  const o = {
    themes: ['light', 'dark', 'high-contrast'],
    sections: ['all'],
    font: 'inter',
    viewport: { width: 1200, height: 900 },
    dprs: [1, 2],
    out: 'captures',
    contractOut: null,
    png: true,
    doBuild: true,
    docs: true,
    jobs: 3,
    // How glyph advances are laid out. See README, "Text layout".
    textLayout: 'fractional',
  };
  for (let i = 2; i < argv.length; i++) {
    const a = argv[i];
    const next = () => argv[++i];
    switch (a) {
      case '--themes': o.themes = next().split(',').map((s) => s.trim()).filter(Boolean); break;
      case '--sections': o.sections = next().split(',').map((s) => s.trim()).filter(Boolean); break;
      case '--font': o.font = next(); break;
      case '--viewport': {
        const [w, h] = next().split('x').map(Number);
        if (!w || !h) throw new Error('--viewport expects WIDTHxHEIGHT, e.g. 1200x900');
        o.viewport = { width: w, height: h };
        break;
      }
      case '--dpr': o.dprs = next().split(',').map(Number); break;
      case '--out': o.out = next(); break;
      case '--contract-out': o.contractOut = next(); break;
      case '--jobs': o.jobs = Math.max(1, Number(next()) || 1); break;
      case '--text-layout': {
        o.textLayout = next();
        if (!['fractional', 'whole-pixel'].includes(o.textLayout)) throw new Error('--text-layout expects fractional or whole-pixel');
        break;
      }
      case '--no-png': o.png = false; break;
      case '--no-build': o.doBuild = false; break;
      case '--no-docs': o.docs = false; break;
      case '--help': case '-h':
        console.log(fs.readFileSync(fileURLToPath(import.meta.url), 'utf8').split('*/')[0].replace(/^#!.*\n/, '').replace(/^\/\*\*?/, ''));
        process.exit(0);
        break;
      default:
        throw new Error(`unknown option: ${a}`);
    }
  }
  return o;
}

const opts = parseArgs(process.argv);
const OUT_ROOT = path.resolve(HERE, opts.out);
const CONTRACT_ROOT = opts.contractOut ? path.resolve(process.cwd(), opts.contractOut) : HERE;

/* ------------------------------------------------------------- text layout
 *
 * Headless Chromium on Linux hints text and, as a consequence, rounds every
 * glyph advance to a whole pixel: "Button" at 16px semibold lays out as
 * 11+10+6+6+10+10 = 53px, where the font's own advances give 50.91px. macOS,
 * Windows and GPUI all use the fractional advances. `--font-render-hinting=none`
 * turns the rounding off. Device scale factor does not: Playwright emulates
 * it, and Chromium takes its font settings from the real screen.
 *
 * The contract — manifest.json and every manifests/<id>.json — is measured
 * with fractional advances. `--text-layout whole-pixel` captures Chromium's
 * own default instead, into files of its own that are never the contract.
 */
const TEXT_MODES = {
  'whole-pixel': { args: [] },
  'fractional-advances': { args: ['--font-render-hinting=none'] },
};
const TEXT = opts.textLayout === 'whole-pixel' ? 'whole-pixel' : 'fractional-advances';

/* ------------------------------------------------------- measured properties */

// STYLE_PROPS and PSEUDO_PROPS — the Phase 0 lists — live in lib/core.mjs,
// verbatim, so the Core tier can extend them without touching them.

/** Sub-elements whose own box the Rust side needs. */
const PART_SELECTORS = {
  icon: '.fui-Button__icon',
  indicator: '.fui-Checkbox__indicator',
  label: '.fui-Checkbox__label',
  inputField: '.fui-Input__input',
  contentBefore: '.fui-Input__contentBefore',
  contentAfter: '.fui-Input__contentAfter',
};

/* ---------------------------------------------------------------- page glue */

function pageUrl(baseUrl, { theme, font, section }) {
  const u = new URL(baseUrl);
  u.searchParams.set('theme', theme);
  u.searchParams.set('font', font);
  u.searchParams.set('section', section);
  return u.toString();
}

const READERS = {
  // Injected as a page function; keep it self-contained.
  collect(args) {
    const { styleProps, pseudoProps, partSelectors } = args;
    const readStyle = (el, pseudo) => {
      const cs = getComputedStyle(el, pseudo || null);
      const props = pseudo ? pseudoProps : styleProps;
      const o = {};
      for (const p of props) o[p] = cs[p];
      return o;
    };
    const readPseudo = (el, which) => {
      const cs = getComputedStyle(el, which);
      if (!cs.content || cs.content === 'none' || cs.content === 'normal') return null;
      return readStyle(el, which);
    };
    const rnd = (n) => +n.toFixed(2);
    return Array.from(document.querySelectorAll('[data-case]')).map((el) => {
      const r = el.getBoundingClientRect();
      const parts = {};
      for (const [k, sel] of Object.entries(partSelectors)) {
        const sub = el.matches(sel) ? el : el.querySelector(sel);
        if (!sub) continue;
        const sr = sub.getBoundingClientRect();
        parts[k] = { box: { width: rnd(sr.width), height: rnd(sr.height) }, style: readStyle(sub) };
      }
      const after = readPseudo(el, '::after');
      const before = readPseudo(el, '::before');
      return {
        case: el.dataset.case,
        tag: el.tagName.toLowerCase(),
        pad: el.dataset.casePad ? Number(el.dataset.casePad) : 0,
        forcedPseudo: el.dataset.forcePseudo ? el.dataset.forcePseudo.split(/\s+/) : [],
        forcedAttr: el.dataset.forceAttr || null,
        // Document coordinates: scroll-independent, so they are stable to record.
        box: { x: rnd(r.x + window.scrollX), y: rnd(r.y + window.scrollY), width: rnd(r.width), height: rnd(r.height) },
        style: readStyle(el),
        ...(after ? { after } : {}),
        ...(before ? { before } : {}),
        parts,
      };
    });
  },
};

async function collectCases(page) {
  return page.evaluate(READERS.collect, {
    styleProps: STYLE_PROPS,
    pseudoProps: PSEUDO_PROPS,
    partSelectors: PART_SELECTORS,
  });
}

/** Set the tabster focus attributes the page declared. */
async function applyForcedAttributes(page) {
  return page.evaluate(() => {
    let n = 0;
    for (const el of document.querySelectorAll('[data-force-attr]')) {
      el.setAttribute(el.dataset.forceAttr, '');
      n++;
    }
    return n;
  });
}

/** Force :hover / :active / :focus-within through CDP, per node. */
async function applyForcedPseudoStates(page, cdp) {
  const specs = await page.evaluate(() =>
    Array.from(document.querySelectorAll('[data-force-pseudo]')).map((el) => ({
      case: el.dataset.case,
      pseudo: el.dataset.forcePseudo.split(/\s+/),
    })),
  );
  await cdp.send('DOM.enable');
  await cdp.send('CSS.enable');
  const { root } = await cdp.send('DOM.getDocument', { depth: -1, pierce: true });
  let applied = 0;
  const failures = [];
  for (const s of specs) {
    const { nodeId } = await cdp.send('DOM.querySelector', {
      nodeId: root.nodeId,
      selector: `[data-case="${s.case}"]`,
    });
    if (!nodeId) { failures.push(s.case); continue; }
    await cdp.send('CSS.forcePseudoState', { nodeId, forcedPseudoClasses: s.pseudo });
    applied++;
  }
  return { applied, expected: specs.length, failures };
}

/* ----------------------------------------------- focus-fidelity verification */

/**
 * The only state produced by setting an attribute rather than by a browser
 * pseudo-class is the keyboard focus ring. This proves, on every run, that the
 * attribute reproduces what a real Tab press does: it tabs onto the `rest`
 * element of a pair and compares its computed style against the `focus` element
 * of the same pair, which was forced via the attribute.
 */
const FIDELITY_PAIRS = [
  {
    control: 'button',
    rest: 'button/secondary/medium/rest',
    forced: 'button/secondary/medium/focus',
    props: ['borderTopColor', 'borderTopWidth', 'boxShadow', 'outlineWidth', 'outlineColor', 'borderTopLeftRadius'],
    pseudo: null,
  },
  {
    control: 'input',
    rest: 'input/outline/medium/value/rest',
    forced: 'input/outline/medium/value/focus',
    props: ['borderBottomColor', 'borderTopColor', 'borderBottomWidth'],
    pseudo: '::after',
    pseudoProps: ['borderBottomWidth', 'borderBottomColor', 'transform', 'bottom', 'left', 'right'],
  },
  {
    control: 'checkbox',
    rest: 'checkbox/unchecked/medium/label-after/rest',
    forced: 'checkbox/unchecked/medium/label-after/focus',
    props: ['color'],
    pseudo: '::after',
    pseudoProps: ['borderTopWidth', 'borderTopColor', 'borderTopLeftRadius', 'top', 'right', 'bottom', 'left'],
  },
];

async function verifyFocusFidelity({ browser, baseUrl, theme, font, viewport }) {
  const context = await browser.newContext({ viewport, deviceScaleFactor: 1, reducedMotion: 'reduce' });
  const page = await context.newPage();
  await page.goto(pageUrl(baseUrl, { theme, font, section: 'controls' }), { waitUntil: 'load' });
  await page.waitForFunction(() => document.documentElement.dataset.ready === '1', null, { timeout: 30000 });

  // Force the `focus` members of each pair exactly the way a capture run does.
  await applyForcedAttributes(page);
  const cdp = await context.newCDPSession(page);
  await applyForcedPseudoStates(page, cdp);
  await page.waitForTimeout(250);

  const read = (sel, pseudo, props) =>
    page.evaluate(
      ({ sel, pseudo, props }) => {
        const el = document.querySelector(`[data-case="${sel}"]`);
        if (!el) return null;
        const cs = getComputedStyle(el, pseudo || null);
        const o = {};
        for (const p of props) o[p] = cs[p];
        return o;
      },
      { sel, pseudo, props },
    );

  const results = [];
  for (const pair of FIDELITY_PAIRS) {
    const forcedRoot = await read(pair.forced, null, pair.props);
    const forcedPseudo = pair.pseudo ? await read(pair.forced, pair.pseudo, pair.pseudoProps) : null;

    // Put real keyboard focus on the `rest` element: focus its focusable node
    // (Input and Checkbox roots are non-focusable spans wrapping an <input>),
    // then step back and forward. Tabster only arms its focus ring on
    // keyboard-driven focus, so the Tab press is what matters.
    const loc = page.locator(`[data-case="${pair.rest}"]`);
    await loc.scrollIntoViewIfNeeded();
    await loc.evaluate((el) => {
      const target = el.matches('button,input,textarea,select,a[href]')
        ? el
        : el.querySelector('button,input,textarea,select,a[href]');
      target?.focus();
    });
    await page.keyboard.press('Shift+Tab');
    await page.keyboard.press('Tab');
    await page.waitForTimeout(250);

    const realState = await page.evaluate(
      (sel) => {
        const el = document.querySelector(`[data-case="${sel}"]`);
        const root = el.matches('input,button') ? el : el;
        const marked = new Set();
        for (const n of [el, ...el.querySelectorAll('*')]) {
          for (const a of n.attributes) if (a.name.startsWith('data-fui-focus')) marked.add(a.name);
        }
        return {
          focused: el.contains(document.activeElement) || document.activeElement === el,
          activeTag: document.activeElement?.tagName.toLowerCase() ?? null,
          tabsterAttrs: [...marked],
          tag: root.tagName.toLowerCase(),
        };
      },
      pair.rest,
    );
    const realRoot = await read(pair.rest, null, pair.props);
    const realPseudo = pair.pseudo ? await read(pair.rest, pair.pseudo, pair.pseudoProps) : null;

    const diff = [];
    for (const p of pair.props) if (realRoot?.[p] !== forcedRoot?.[p]) diff.push(`root.${p}: real=${realRoot?.[p]} forced=${forcedRoot?.[p]}`);
    if (pair.pseudo) for (const p of pair.pseudoProps) if (realPseudo?.[p] !== forcedPseudo?.[p]) diff.push(`${pair.pseudo}.${p}: real=${realPseudo?.[p]} forced=${forcedPseudo?.[p]}`);

    results.push({
      control: pair.control,
      restCase: pair.rest,
      forcedCase: pair.forced,
      realKeyboardFocusLanded: realState.focused,
      activeElementTag: realState.activeTag,
      tabsterAttributesSetByTabster: realState.tabsterAttrs,
      identical: diff.length === 0,
      differences: diff,
      realComputed: { root: realRoot, pseudo: realPseudo },
      forcedComputed: { root: forcedRoot, pseudo: forcedPseudo },
    });

    // Blur so the next pair starts clean.
    await page.evaluate(() => document.activeElement?.blur());
  }

  await context.close();
  return results;
}

/* -------------------------------------------------------------- capturing */

function pngPath(theme, dpr, caseName, outRoot = OUT_ROOT) {
  return path.join(outRoot, theme, `${dpr}x`, `${caseName.replace(/\//g, '__')}.png`);
}

async function captureSection({ browser, baseUrl, theme, section, dpr, font, viewport, outRoot = OUT_ROOT, png = opts.png }) {
  const context = await browser.newContext({
    viewport,
    deviceScaleFactor: dpr,
    // Emulation.setEmulatedMedia(prefers-reduced-motion: reduce). Fluent's own
    // reduced-motion rules only shorten transition-duration to 0.01ms; no
    // resting value changes, so every forced state settles instantly.
    reducedMotion: 'reduce',
    // The FluentProvider theme, not the OS preference, decides the colours here.
    colorScheme: 'light',
    // Deliberately NOT emulated: Fluent ships @media (forced-colors: active)
    // overrides that the Rust side does not implement. See README.
    forcedColors: 'none',
  });
  const page = await context.newPage();
  const consoleErrors = [];
  page.on('console', (m) => { if (m.type() === 'error') consoleErrors.push(m.text()); });
  page.on('pageerror', (e) => consoleErrors.push(String(e)));

  await page.goto(pageUrl(baseUrl, { theme, font, section }), { waitUntil: 'load' });
  await page.waitForFunction(() => document.documentElement.dataset.ready === '1', null, { timeout: 30000 });

  const fontDiag = await page.evaluate(() => {
    const d = document.documentElement.dataset;
    const provider = document.querySelector('.provider');
    return {
      fontWarning: d.fontWarning || null,
      fontLoadedWeights: d.fontLoaded ? d.fontLoaded.split(',').map(Number) : [],
      fontFingerprint: d.fontFingerprint ? JSON.parse(d.fontFingerprint) : null,
      resolvedFontFamily: provider
        ? getComputedStyle(provider).getPropertyValue('--fontFamilyBase').trim()
        : null,
      // document.fonts iterates in load-completion order, which is a race:
      // sort, so two runs write the same bytes.
      registeredFaces: [...document.fonts].map((f) => ({
        family: f.family, weight: f.weight, status: f.status,
      })).sort((a, b) => (a.family + a.weight < b.family + b.weight ? -1 : 1)),
    };
  });
  const { fontWarning, resolvedFontFamily } = fontDiag;

  const attrCount = await applyForcedAttributes(page);
  const cdp = await context.newCDPSession(page);
  const pseudo = await applyForcedPseudoStates(page, cdp);

  // Transitions are already ~0ms under reduced motion; this makes it certain.
  await page.waitForTimeout(250);

  const cases = await collectCases(page);

  if (png) {
    for (const c of cases) {
      const pad = c.pad || 0;
      const loc = page.locator(`[data-case="${c.case}"]`);
      await loc.scrollIntoViewIfNeeded();
      // page.screenshot({clip}) is VIEWPORT-relative, so measure after scrolling.
      const vp = await loc.evaluate((el) => {
        const r = el.getBoundingClientRect();
        return { x: r.x, y: r.y, width: r.width, height: r.height };
      });
      // Grow outward to whole CSS pixels so the PNG has stable integer
      // dimensions and no part of the element is sliced off.
      const x0 = Math.max(0, Math.floor(vp.x - pad));
      const y0 = Math.max(0, Math.floor(vp.y - pad));
      const x1 = Math.min(viewport.width, Math.ceil(vp.x + vp.width + pad));
      const y1 = Math.min(viewport.height, Math.ceil(vp.y + vp.height + pad));
      const clip = { x: x0, y: y0, width: Math.max(1, x1 - x0), height: Math.max(1, y1 - y0) };

      const file = pngPath(theme, dpr, c.case, outRoot);
      await fsp.mkdir(path.dirname(file), { recursive: true });
      await page.screenshot({ path: file, clip, animations: 'disabled', scale: 'device' });
      c.png = path.relative(outRoot, file);
      // Offset of the element's own top-left inside the PNG, in CSS px.
      c.pngInset = { left: +(vp.x - x0).toFixed(2), top: +(vp.y - y0).toFixed(2) };
      c.pngSizeCssPx = { width: clip.width, height: clip.height };
      c.pngSizeDevicePx = { width: clip.width * dpr, height: clip.height * dpr };
    }
  }

  await context.close();
  return { cases, consoleErrors, fontDiag, fontWarning, resolvedFontFamily, attrCount, pseudo };
}

/* ------------------------------------------------------ manifest compaction */

/**
 * The full record is ~1 MB per theme, which is too much to check in. Most
 * property values repeat across hundreds of cases, so the contract manifest
 * stores, per property, the single most common value in `styleDefaults` and
 * then only the properties that DIFFER on each case.
 *
 * Reading it back is one merge:
 *     effective = { ...manifest.styleDefaults.style, ...case.style }
 * and likewise `styleDefaults.parts[partName]` for `case.parts[partName].style`
 * and `styleDefaults.after` / `.before` for the pseudo-element records.
 * Nothing is lost: this is pure deduplication.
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

function compactContract(byTheme) {
  const all = Object.values(byTheme).flat();
  const styleDefaults = {
    style: buildDefaults(all.map((c) => c.style), STYLE_PROPS),
    after: buildDefaults(all.map((c) => c.after).filter(Boolean), PSEUDO_PROPS),
    before: buildDefaults(all.map((c) => c.before).filter(Boolean), PSEUDO_PROPS),
    parts: Object.fromEntries(
      Object.keys(PART_SELECTORS).map((k) => [
        k,
        buildDefaults(all.map((c) => c.parts?.[k]?.style).filter(Boolean), STYLE_PROPS),
      ]),
    ),
  };
  const themes = Object.fromEntries(
    Object.entries(byTheme).map(([t, list]) => [
      t,
      list.map((c) => {
        const o = {
          case: c.case,
          tag: c.tag,
          // Only the element's own size: its x/y on the page is an artefact of
          // the gallery layout and is not part of the contract. The per-theme
          // manifests under captures/ keep the full document coordinates.
          box: { width: c.box.width, height: c.box.height },
          style: sparse(c.style, styleDefaults.style),
        };
        if (c.pad) o.pad = c.pad;
        if (c.forcedPseudo?.length) o.forcedPseudo = c.forcedPseudo;
        if (c.forcedAttr) o.forcedAttr = c.forcedAttr;
        if (c.after) o.after = sparse(c.after, styleDefaults.after);
        if (c.before) o.before = sparse(c.before, styleDefaults.before);
        if (c.parts && Object.keys(c.parts).length) {
          o.parts = Object.fromEntries(
            Object.entries(c.parts).map(([k, v]) => [
              k,
              { box: v.box, style: sparse(v.style, styleDefaults.parts[k]) },
            ]),
          );
        }
        return o;
      }),
    ]),
  );
  return { styleDefaults, themes };
}

/* ----------------------------------------------------------- doc rendering */

const px = (v) => (v == null ? '' : String(v).replace(/px$/, ''));
const findCase = (all, name) => all.find((c) => c.case === name);

function mdTable(headers, rows) {
  const lines = [`| ${headers.join(' | ')} |`, `|${headers.map(() => '---').join('|')}|`];
  for (const r of rows) lines.push(`| ${r.join(' | ')} |`);
  return lines.join('\n');
}

function writeCasesMd(byTheme, meta) {
  const light = byTheme.light || Object.values(byTheme)[0];
  const groups = new Map();
  for (const c of light) {
    const control = c.case.split('/')[0];
    if (!groups.has(control)) groups.set(control, []);
    groups.get(control).push(c);
  }
  let md = `# Case names — the comparison contract

<!-- GENERATED by \`node capture.mjs\` from the rendered page. Do not hand-edit. -->

Fluent UI React v9 \`${meta.fluentVersion}\` · generated ${meta.when}

Every captured element on the reference page carries a \`data-case\` attribute.
**The Rust gallery must expose the same names**, because comparison is by name:
\`reference/captures/<theme>/<dpr>x/<case>.png\` is matched against the Rust
render of the same case, and \`reference/manifest.json\` holds the numbers the
Rust side asserts against.

\`/\` separates segments. In PNG filenames \`/\` becomes \`__\`.

**${light.length} cases** per theme, captured under \`light\`, \`dark\` and
\`high-contrast\`.

| control | cases |
|---|---|
${[...groups].map(([k, v]) => `| \`${k}\` | ${v.length} |`).join('\n')}
| **total** | **${light.length}** |

## Name grammar

| control | pattern |
|---|---|
| Button, core grid | \`button/<appearance>/<size>/<state>\` — appearance ∈ \`secondary\` (v9's default), \`primary\`, \`outline\`, \`subtle\`, \`transparent\`; size ∈ \`small\`, \`medium\`, \`large\`. shape = \`rounded\`, content = label only |
| Button, shapes | \`button/shape-<circular\\|square>/<size>/<state>\` — appearance = \`secondary\`. \`rounded\` is the default and lives in the core grid |
| Button, icon only | \`button/icon-only/<size>/<state>\` |
| Button, icon + label | \`button/icon-label/<size>/<state>\` |
| Button, icon + label on brand | \`button/icon-label-primary/medium/<state>\` |
| Button, icon + label, other appearances | \`button/icon-label-<outline\\|subtle\\|transparent>/medium/<state>\` — the icon is \`bundleIcon(CalendarMonthFilled, CalendarMonthRegular)\`, as Fluent's stories pass it |
| Button, icon after the label | \`button/icon-after/medium/<state>\` — \`iconPosition="after"\`, appearance = \`secondary\` |
| ToggleButton | \`button/toggle-<appearance>/medium/<state>\` unchecked and \`button/toggle-<appearance>-checked/medium/<state>\` checked, with a label; \`button/toggle-icon-<appearance>/medium/<state>\` and \`button/toggle-icon-<appearance>-checked/medium/<state>\` with an icon and a label. appearance as in the core grid |
| Button and ToggleButton, a label that wraps | \`button/long-text/medium/rest\` and \`button/toggle-long-text/medium/rest\` use the WithLongText story's 280px width |
| Input | \`input/<appearance>/<size>/<content>/<state>\` — appearance ∈ \`outline\`, \`underline\`, \`filled-darker\`, \`filled-lighter\`; content ∈ \`value\`, \`placeholder\`, \`invalid\` |
| Input, with content in its slots | \`input/outline/<size>/<content-before\\|content-after\\|content-before-after>/<state>\` — what Fluent's ContentBeforeAfter story passes: an icon in \`contentBefore\`, a small transparent Button in \`contentAfter\`, a \`Text size={400}\` in both. With a value; \`rest\`, and \`disabled\` for the icon and the texts; the icon also at \`small\` and \`large\` |
| Checkbox, a label that wraps | \`checkbox/unchecked/medium/label-wrapping/rest\` — Fluent's LabelWrapping story: \`maxWidth: 400px\` on the root and a label too long for it |
| Checkbox | \`checkbox/<unchecked\\|checked\\|mixed>/<size>/label-<after\\|before>/<state>\` — size ∈ \`medium\`, \`large\` |
| Dialog | \`dialog/modal/<part>\` — a modal as the Default story composes it: its title has no action, which is Fluent's default for a modal. part ∈ \`backdrop\`, \`surface\`, \`body\`, \`title\`, \`content\`, \`actions\`, \`action-secondary\`, \`action-primary\` |
| Dialog, title with a close action | \`dialog/modal-close/<part>\` — a modal whose title is passed the close action of the "Title custom action" story, a subtle Button with \`Dismiss24Regular\`. part ∈ \`backdrop\`, \`body\`, \`title\`, \`close\` |

States:

| control | states |
|---|---|
| Button | \`rest\`, \`hover\`, \`pressed\`, \`focus\`, \`disabled\` |
| Checkbox | \`rest\`, \`hover\`, \`pressed\`, \`focus\`, \`disabled\` |
| Input | \`rest\`, \`hover\`, \`focus\`, \`disabled\`, \`readonly\` — Fluent's Input has no pressed appearance of its own |

## Canonical list

`;
  for (const [control, list] of groups) {
    md += `### \`${control}\` — ${list.length} cases\n\n`;
    md += '```\n' + list.map((c) => c.case).join('\n') + '\n```\n\n';
  }
  return md;
}

function writeMeasurementsMd(byTheme, meta) {
  const L = byTheme.light;
  if (!L) return '# Measured geometry\n\nNo light-theme run in this capture; re-run with `--themes light,...`.\n';

  const sizes = ['small', 'medium', 'large'];
  let md = `# Measured geometry — Fluent UI React v9 \`${meta.fluentVersion}\`

<!-- GENERATED by \`node capture.mjs\`. Do not hand-edit; re-run the capture. -->

Produced on ${meta.when} from the real rendered page in headless Chromium
${meta.chromeVersion}, viewport ${meta.viewport.width}x${meta.viewport.height}, \`prefers-reduced-motion: reduce\`.
**No number here comes from documentation or memory** — every one is
\`getComputedStyle()\` on the live element.

Font: \`${meta.font}\` → \`--fontFamilyBase\` resolved to \`${meta.resolvedFontFamily}\`,
faces loaded for weights \`${(meta.fontDiag?.fontLoadedWeights ?? []).join(', ') || 'none'}\`.
Text-metric fingerprint (width of \`${meta.fontDiag?.fontFingerprint?.sample ?? ''}\` at 14px):
${Object.entries(meta.fontDiag?.fontFingerprint?.reference ?? {}).map(([w, v]) => `weight ${w} → ${v}px`).join(', ')};
generics for comparison: ${Object.entries(meta.fontDiag?.fontFingerprint?.generic ?? {}).map(([k, v]) => `${k} → ${v}px`).join(', ')}.
The reference widths differ from every generic, which is how we know the bundled
face — not a fallback — is what laid the text out.
Lengths are CSS px. Colours are as the browser serialises them.

Text layout: **${meta.textLayout.mode}** — \`${meta.textLayout.probe.text}\` at ${meta.textLayout.probe.font} measures
\`${meta.textLayout.probe.width}px\` (${meta.textLayout.probe.letters.join(' + ')}).${meta.textLayout.mode === 'fractional-advances' ? ' Glyph advances are the font\'s own, not rounded to whole pixels.' : ' Glyph advances are rounded to whole pixels.'}

Every box is \`box-sizing: border-box\`, so **height includes the border** and
padding sits inside it.

Interaction states were produced by forcing the browser to match Fluent's own
rules — \`CSS.forcePseudoState\` for \`:hover\` / \`:hover:active\` /
\`:focus-within\`, and react-tabster's \`data-fui-focus-visible\` /
\`data-fui-focus-within\` attributes for the keyboard ring. See README.md.

---

`;

  /* Button geometry by size */
  md += `## Button — geometry by size

appearance=\`secondary\`, shape=\`rounded\`, label only, state=\`rest\`.

${mdTable(
    ['size', 'height', 'padding T/R/B/L', 'min-width', 'radius', 'border', 'font-size', 'line-height', 'font-weight'],
    sizes.map((size) => {
      const s = findCase(L, `button/secondary/${size}/rest`).style;
      return [
        `\`${size}\``, px(s.height),
        `${px(s.paddingTop)} / ${px(s.paddingRight)} / ${px(s.paddingBottom)} / ${px(s.paddingLeft)}`,
        px(s.minWidth), px(s.borderTopLeftRadius), px(s.borderTopWidth),
        px(s.fontSize), px(s.lineHeight), s.fontWeight,
      ];
    }),
  )}

Horizontal padding is symmetric; the T/B figures above are what produces the
height together with the line height and the border.

`;

  /* Button and ToggleButton wrapping */
  const longButtons = ['long-text', 'toggle-long-text']
    .map((variant) => findCase(L, `button/${variant}/medium/rest`)).filter(Boolean);
  if (longButtons.length) {
    md += `## Button and ToggleButton — wrapping labels

${mdTable(['case', 'width', 'height', 'line-height'], longButtons.map((c) => [
      `\`${c.case}\``, px(c.style.width), px(c.style.height), px(c.style.lineHeight),
    ]))}

`;
  }

  /* Button icon variants */
  md += `## Button — icon variants

appearance=\`secondary\`, state=\`rest\`. \`width\` is the rendered width for the
sample content, so read it next to \`min-width\`. Fluent produces the icon↔label
gap with a **margin on the icon slot**, not a flex gap on the root.

${mdTable(
    ['case', 'height', 'width', 'padding T/R/B/L', 'min-width', 'icon box', 'icon font-size', 'icon margin-right'],
    sizes.flatMap((size) =>
      ['icon-only', 'icon-label'].map((kind) => {
        const c = findCase(L, `button/${kind}/${size}/rest`);
        if (!c) return null;
        const s = c.style;
        const i = c.parts.icon?.style;
        return [
          `\`${kind}/${size}\``, px(s.height), px(s.width),
          `${px(s.paddingTop)} / ${px(s.paddingRight)} / ${px(s.paddingBottom)} / ${px(s.paddingLeft)}`,
          px(s.minWidth),
          i ? `${px(i.width)}x${px(i.height)}` : '—',
          i ? px(i.fontSize) : '—',
          i ? px(i.marginRight) : '—',
        ];
      }).filter(Boolean),
    ),
  )}

`;

  /* Button shapes */
  md += `## Button — shape → border-radius

${mdTable(
    ['size', 'shape', 'border-radius', 'height'],
    sizes.flatMap((size) =>
      [['rounded', `button/secondary/${size}/rest`], ['circular', `button/shape-circular/${size}/rest`], ['square', `button/shape-square/${size}/rest`]]
        .map(([label, name]) => {
          const c = findCase(L, name);
          return c ? [`\`${size}\``, `\`${label}\``, px(c.style.borderTopLeftRadius), px(c.style.height)] : null;
        })
        .filter(Boolean),
    ),
  )}

`;

  /* Button colours per theme */
  for (const [themeId, list] of Object.entries(byTheme)) {
    const rows = [];
    for (const appearance of ['secondary', 'primary', 'outline', 'subtle', 'transparent']) {
      for (const state of ['rest', 'hover', 'pressed', 'focus', 'disabled']) {
        const c = findCase(list, `button/${appearance}/medium/${state}`);
        if (!c) continue;
        rows.push([
          `\`${appearance}\``, `\`${state}\``,
          `\`${c.style.backgroundColor}\``, `\`${c.style.color}\``, `\`${c.style.borderTopColor}\``,
          c.style.boxShadow === 'none' ? '—' : `\`${c.style.boxShadow}\``,
        ]);
      }
    }
    md += `## Button — colours, theme \`${themeId}\` (size=medium)

\`box-shadow\` is non-\`none\` only in \`focus\`: that is Fluent's inset keyboard ring.

${mdTable(['appearance', 'state', 'background-color', 'color', 'border-color', 'box-shadow'], rows)}

`;
  }

  /* Button focus ring */
  const fb = findCase(L, 'button/secondary/medium/focus');
  md += `## Button — keyboard focus ring (theme \`light\`)

Fluent draws the Button ring **inside** the element box: it recolours the border
and adds an inset box-shadow, plus a transparent \`outline\` that only becomes
visible under \`forced-colors\`. Nothing is painted outside, so the tight crop
captures it in full.

| property | value |
|---|---|
| \`border-width\` | \`${fb.style.borderTopWidth}\` |
| \`border-color\` | \`${fb.style.borderTopColor}\` |
| \`border-radius\` | \`${fb.style.borderTopLeftRadius}\` |
| \`box-shadow\` | \`${fb.style.boxShadow}\` |
| \`outline\` | \`${fb.style.outlineWidth} ${fb.style.outlineStyle} ${fb.style.outlineColor}\` |

`;

  /* Input geometry */
  md += `## Input — geometry (content = \`value\`, state = \`rest\`)

\`radius\` is top-left / bottom-left; \`border\` is top / bottom width. The
\`underline\` appearance keeps only a bottom border; \`filled-*\` have a uniform one.

${mdTable(
    ['appearance', 'size', 'height', 'root padding T/R/B/L', 'min-width', 'radius tl/bl', 'border t/b', 'field font-size', 'field line-height', 'field weight', 'field pad l/r'],
    ['outline', 'underline', 'filled-darker', 'filled-lighter'].flatMap((appearance) =>
      sizes.map((size) => {
        const c = findCase(L, `input/${appearance}/${size}/value/rest`);
        if (!c) return null;
        const s = c.style;
        const f = c.parts.inputField?.style;
        return [
          `\`${appearance}\``, `\`${size}\``, px(s.height),
          `${px(s.paddingTop)} / ${px(s.paddingRight)} / ${px(s.paddingBottom)} / ${px(s.paddingLeft)}`,
          px(s.minWidth),
          `${px(s.borderTopLeftRadius)} / ${px(s.borderBottomLeftRadius)}`,
          `${px(s.borderTopWidth)} / ${px(s.borderBottomWidth)}`,
          f ? px(f.fontSize) : '—', f ? px(f.lineHeight) : '—', f ? f.fontWeight : '—',
          f ? `${px(f.paddingLeft)} / ${px(f.paddingRight)}` : '—',
        ];
      }).filter(Boolean),
    ),
  )}

`;

  /* Input colours */
  for (const [themeId, list] of Object.entries(byTheme)) {
    const rows = [];
    for (const appearance of ['outline', 'underline', 'filled-darker', 'filled-lighter']) {
      for (const state of ['rest', 'hover', 'focus', 'disabled', 'readonly']) {
        const c = findCase(list, `input/${appearance}/medium/value/${state}`);
        if (!c) continue;
        rows.push([
          `\`${appearance}\``, `\`${state}\``,
          `\`${c.style.backgroundColor}\``,
          `\`${c.parts.inputField?.style.color ?? c.style.color}\``,
          `\`${c.style.borderTopColor}\``, `\`${c.style.borderBottomColor}\``,
          c.after ? `\`${c.after.borderBottomWidth} ${c.after.borderBottomColor}\`` : '—',
        ]);
      }
      const inv = findCase(list, `input/${appearance}/medium/invalid/rest`);
      if (inv) {
        rows.push([
          `\`${appearance}\``, '`invalid/rest`',
          `\`${inv.style.backgroundColor}\``,
          `\`${inv.parts.inputField?.style.color ?? inv.style.color}\``,
          `\`${inv.style.borderTopColor}\``, `\`${inv.style.borderBottomColor}\``,
          inv.after ? `\`${inv.after.borderBottomWidth} ${inv.after.borderBottomColor}\`` : '—',
        ]);
      }
    }
    md += `## Input — colours, theme \`${themeId}\` (size=medium)

\`focus underline\` is the \`::after\` that Fluent animates in on focus; it sits
1px outside the root box on the left, right and bottom.

${mdTable(['appearance', 'state', 'background', 'text color', 'border-top-color', 'border-bottom-color', 'focus underline'], rows)}

`;
  }

  /* Placeholder colour */
  md += `## Input — placeholder vs value text colour (theme \`light\`, size=medium)

${mdTable(
    ['appearance', 'value text color', 'placeholder-case text color'],
    ['outline', 'underline', 'filled-darker', 'filled-lighter'].map((a) => {
      const v = findCase(L, `input/${a}/medium/value/rest`);
      const p = findCase(L, `input/${a}/medium/placeholder/rest`);
      return [
        `\`${a}\``,
        `\`${v?.parts.inputField?.style.color}\``,
        `\`${p?.parts.inputField?.style.color}\``,
      ];
    }),
  )}

The placeholder glyph colour itself comes from \`::placeholder\`, which
\`getComputedStyle\` cannot read on the \`input\` element, so compare the
\`input/*/placeholder/*\` PNGs for that. The column above is the field's own
\`color\`, which is identical in both cases.

`;

  /* Checkbox geometry */
  md += `## Checkbox — geometry (label after, state=\`rest\`)

\`indicator\` is the box that draws the tick. Fluent produces the gap between
indicator and label with **padding on the label**, not a flex gap on the root.

${mdTable(
    ['value', 'size', 'root height', 'root width', 'indicator', 'ind. radius', 'ind. border', 'ind. font-size', 'ind. margin', 'label pad l/r', 'label font size/lh/weight'],
    ['unchecked', 'checked', 'mixed'].flatMap((value) =>
      ['medium', 'large'].map((size) => {
        const c = findCase(L, `checkbox/${value}/${size}/label-after/rest`);
        if (!c) return null;
        const i = c.parts.indicator?.style;
        const l = c.parts.label?.style;
        return [
          `\`${value}\``, `\`${size}\``, px(c.style.height), px(c.style.width),
          i ? `${px(i.width)}x${px(i.height)}` : '—',
          i ? px(i.borderTopLeftRadius) : '—',
          i ? px(i.borderTopWidth) : '—',
          i ? px(i.fontSize) : '—',
          i ? `${px(i.marginTop)} / ${px(i.marginRight)} / ${px(i.marginBottom)} / ${px(i.marginLeft)}` : '—',
          l ? `${px(l.paddingLeft)} / ${px(l.paddingRight)}` : '—',
          l ? `${px(l.fontSize)} / ${px(l.lineHeight)} / ${l.fontWeight}` : '—',
        ];
      }).filter(Boolean),
    ),
  )}

`;

  /* Checkbox labelPosition */
  md += `## Checkbox — labelPosition

${mdTable(
    ['size', 'label pad l/r, label after', 'label pad l/r, label before', 'root width after / before'],
    ['medium', 'large'].map((size) => {
      const a = findCase(L, `checkbox/unchecked/${size}/label-after/rest`);
      const b = findCase(L, `checkbox/unchecked/${size}/label-before/rest`);
      return [
        `\`${size}\``,
        `${px(a?.parts.label?.style.paddingLeft)} / ${px(a?.parts.label?.style.paddingRight)}`,
        `${px(b?.parts.label?.style.paddingLeft)} / ${px(b?.parts.label?.style.paddingRight)}`,
        `${px(a?.style.width)} / ${px(b?.style.width)}`,
      ];
    }),
  )}

`;

  /* Checkbox colours */
  for (const [themeId, list] of Object.entries(byTheme)) {
    const rows = [];
    for (const value of ['unchecked', 'checked', 'mixed']) {
      for (const state of ['rest', 'hover', 'pressed', 'focus', 'disabled']) {
        const c = findCase(list, `checkbox/${value}/medium/label-after/${state}`);
        if (!c) continue;
        const i = c.parts.indicator?.style;
        rows.push([
          `\`${value}\``, `\`${state}\``,
          i ? `\`${i.backgroundColor}\`` : '—',
          i ? `\`${i.borderTopColor}\`` : '—',
          i ? `\`${i.color}\`` : '—',
          `\`${c.parts.label?.style.color ?? c.style.color}\``,
        ]);
      }
    }
    md += `## Checkbox — colours, theme \`${themeId}\` (size=medium, label after)

The tick / mixed-dash glyph takes the indicator's \`color\`.

${mdTable(['value', 'state', 'indicator background', 'indicator border', 'indicator (glyph) color', 'label color'], rows)}

`;
  }

  /* Checkbox focus ring */
  const cf = findCase(L, 'checkbox/unchecked/medium/label-after/focus');
  if (cf?.after) {
    md += `## Checkbox — keyboard focus ring (theme \`light\`)

Unlike Button, Fluent draws the Checkbox ring as an \`::after\` **outside** the
root box, so the capture of a \`.../focus\` case is padded by
${cf.pad}px (recorded as \`pad\` in the manifest) or the ring would be clipped.

| property | value |
|---|---|
| \`content\` | \`${cf.after.content}\` |
| \`position\` | \`${cf.after.position}\` |
| inset T/R/B/L | \`${cf.after.top} / ${cf.after.right} / ${cf.after.bottom} / ${cf.after.left}\` |
| \`border\` | \`${cf.after.borderTopWidth} ${cf.after.borderTopStyle} ${cf.after.borderTopColor}\` |
| \`border-radius\` | \`${cf.after.borderTopLeftRadius}\` |

`;
  }

  /* Hand-written commentary, but every number is pulled live from the run so
     it can never drift away from what was actually measured. */
  {
    const g = (name) => findCase(L, name);
    const bs = (size) => g(`button/secondary/${size}/rest`).style;
    const io = (size) => g(`button/icon-only/${size}/rest`);
    const il = (size) => g(`button/icon-label/${size}/rest`);
    const inp = (size) => g(`input/outline/${size}/value/rest`);
    const cb = (size) => g(`checkbox/unchecked/${size}/label-after/rest`);
    md += `## Notes — values that are easy to get wrong

These are the places where the measured result differs from what you would
assume. Every figure is read back from this same run.

1. **Small buttons are not semibold.** \`small\` is \`font-weight: ${bs('small').fontWeight}\`
   while \`medium\` and \`large\` are \`${bs('medium').fontWeight}\`. Only the small size drops to regular.

2. **\`min-width\` does not grow with size.** \`small\` is \`${px(bs('small').minWidth)}px\` but
   \`medium\` and \`large\` are both \`${px(bs('medium').minWidth)}px\` — large is not wider.

3. **Icon-only buttons are square and lose the label padding.** min-width collapses
   to the height (${px(io('small').style.minWidth)}/${px(io('medium').style.minWidth)}/${px(io('large').style.minWidth)}px) and padding becomes uniform
   ${px(io('small').style.paddingTop)}/${px(io('medium').style.paddingTop)}/${px(io('large').style.paddingTop)}px — note \`small\` is ${px(io('small').style.paddingTop)}px, not the ${px(bs('small').paddingTop)}px a label-only small button uses.

4. **Adding an icon changes the vertical padding of a labelled button.**
   label-only small is \`${px(bs('small').paddingTop)}px\` top/bottom, icon+label small is \`${px(il('small').style.paddingTop)}px\`;
   large goes \`${px(bs('large').paddingTop)}px\` → \`${px(il('large').style.paddingTop)}px\`. The height is unchanged; the box just
   redistributes around the taller icon.

5. **The icon↔label gap is a margin on the icon, and it is not uniform across
   sizes**: ${px(il('small').parts.icon.style.marginRight)}px at small, ${px(il('medium').parts.icon.style.marginRight)}px at medium, ${px(il('large').parts.icon.style.marginRight)}px at large. There is no flex \`gap\` on the root.

6. **\`shape="circular"\` resolves to \`border-radius: ${px(g('button/shape-circular/medium/rest').style.borderTopLeftRadius)}px\`**, not \`50%\` —
   Fluent's \`borderRadiusCircular\` token is a huge pixel value. Clamp it, do not
   copy it literally into a renderer that cannot cope.

7. **\`primary\` focus carries a different ring from the other appearances.**
   \`secondary\` focus is a single inset ring; \`primary\` focus adds an outer drop
   shadow and a *second* inset ring, so it is
   \`${g('button/primary/medium/focus').style.boxShadow}\`.

8. **\`transparent\` hover recolours the text only** (\`${g('button/transparent/medium/rest').style.color}\` →
   \`${g('button/transparent/medium/hover').style.color}\`) and leaves the background transparent, whereas
   \`subtle\` hover fills the background (\`${g('button/subtle/medium/hover').style.backgroundColor}\`). They look identical at rest and
   diverge completely on hover.

9. **Brand pressed does not change between light and dark.** \`primary\` pressed is
   \`${g('button/primary/medium/pressed').style.backgroundColor}\` in light and \`${(byTheme.dark ? findCase(byTheme.dark, 'button/primary/medium/pressed').style.backgroundColor : 'n/a')}\` in dark, even though rest and
   hover do swap.

10. **The Input root has asymmetric border colours.** At rest, top/left/right are
    \`${inp('medium').style.borderTopColor}\` but the bottom is \`${inp('medium').style.borderBottomColor}\` — a deliberately darker
    "accessible" bottom edge. Drawing one uniform border is wrong.

11. **The Input root has no padding at all** (\`${px(inp('medium').style.paddingLeft)}px\`); all of it lives on the
    inner field: ${px(inp('small').parts.inputField.style.paddingLeft)}px / ${px(inp('medium').parts.inputField.style.paddingLeft)}px / ${px(inp('large').parts.inputField.style.paddingLeft)}px for small/medium/large. Large is **${px(inp('large').parts.inputField.style.paddingLeft)}px**, not 16.

12. **\`readonly\` is visually identical to \`rest\`.** Fluent's Input gives
    \`readOnly\` no styling of its own; compare the two rows in the colour table.

13. **\`outline\` disabled has a transparent background** (\`${g('input/outline/medium/value/disabled').style.backgroundColor}\`), not a grey
    fill — only the border and the text colour change.

14. **Checkbox \`large\` is ${px(cb('large').style.height)}px tall, not 40.** The indicator grows
    ${px(cb('medium').parts.indicator.style.width)}→${px(cb('large').parts.indicator.style.width)}px and keeps its ${px(cb('medium').parts.indicator.style.marginTop)}px margin on every side, so the root is
    indicator + 2x margin.

15. **The Checkbox label does not scale with \`size\`.** It is
    ${px(cb('medium').parts.label.style.fontSize)}px/${px(cb('medium').parts.label.style.lineHeight)}px at both \`medium\` and \`large\`.

16. **The indicator↔label gap is made of two pieces**: ${px(cb('medium').parts.indicator.style.marginRight)}px of indicator margin
    plus ${px(cb('medium').parts.label.style.paddingLeft)}px of label padding. And because the indicator also carries a
    ${px(cb('medium').parts.indicator.style.marginLeft)}px *left* margin, the root box starts ${px(cb('medium').parts.indicator.style.marginLeft)}px to the left of anything visible.

17. **The indicator radius is \`${px(cb('medium').parts.indicator.style.borderTopLeftRadius)}px\`**, not the 4px used by Button and Input.

18. **Button and Checkbox draw their focus ring differently.** Button's is inside
    the box (border recolour + inset box-shadow); Checkbox's is an \`::after\`
    offset ${px(g('checkbox/unchecked/medium/label-after/focus').after.top)}px outside it. A tight crop of a focused Checkbox clips the ring,
    which is why those cases carry \`pad\`.

19. **DialogContent is wider than DialogBody** (${px(g('dialog/modal/content').style.width)}px vs ${px(g('dialog/modal/body').style.width)}px) and has
    \`${px(g('dialog/modal/content').style.paddingTop)}px\` of padding: Fluent widens it with negative margins to leave a
    scrollbar gutter that does not shift the text.

`;
  }

  /* Dialog */
  md += `## Dialog — modal, theme \`light\`

Captured at viewport ${meta.viewport.width}x${meta.viewport.height}. The backdrop fills the viewport; the
surface width is Fluent's \`max-width\` clamp, so it only tracks the viewport
below that clamp.

${mdTable(
    ['part', 'box', 'padding T/R/B/L', 'radius', 'border', 'background', 'color', 'font size/lh/weight', 'gap row/col'],
    ['backdrop', 'surface', 'body', 'title', 'content', 'actions', 'action-secondary', 'action-primary'].map((part) => {
      const c = findCase(L, `dialog/modal/${part}`);
      if (!c) return null;
      const s = c.style;
      return [
        `\`${part}\``, `${px(s.width)}x${px(s.height)}`,
        `${px(s.paddingTop)} / ${px(s.paddingRight)} / ${px(s.paddingBottom)} / ${px(s.paddingLeft)}`,
        px(s.borderTopLeftRadius), px(s.borderTopWidth),
        `\`${s.backgroundColor}\``, `\`${s.color}\``,
        `${px(s.fontSize)} / ${px(s.lineHeight)} / ${s.fontWeight}`,
        s.rowGap === 'normal' ? '—' : `${px(s.rowGap)} / ${px(s.columnGap)}`,
      ];
    }).filter(Boolean),
  )}

## Dialog — surface + backdrop, all captured themes

${mdTable(
    ['theme', 'backdrop background', 'surface background', 'surface border-color', 'surface box-shadow'],
    Object.entries(byTheme).map(([t, list]) => {
      const bd = findCase(list, 'dialog/modal/backdrop');
      const sf = findCase(list, 'dialog/modal/surface');
      return [
        `\`${t}\``,
        bd ? `\`${bd.style.backgroundColor}\`` : '—',
        sf ? `\`${sf.style.backgroundColor}\`` : '—',
        sf ? `\`${sf.style.borderTopColor}\`` : '—',
        sf ? `\`${sf.style.boxShadow}\`` : '—',
      ];
    }),
  )}

---

## Keyboard-focus fidelity check

Every run tabs onto a real element and compares its computed style against the
element whose focus ring was produced by setting react-tabster's attribute.

${mdTable(
    ['control', 'real keyboard focus landed', 'attribute tabster set', 'identical to forced', 'differences'],
    (meta.fidelity || []).map((f) => [
      `\`${f.control}\``,
      f.realKeyboardFocusLanded ? 'yes' : 'NO',
      f.tabsterAttributesSetByTabster.length ? f.tabsterAttributesSetByTabster.map((a) => `\`${a}\``).join(', ') : '—',
      f.identical ? '**yes**' : '**NO**',
      f.differences.length ? f.differences.join('; ') : '—',
    ]),
  )}

`;

  return md;
}

/* -------------------------------------------------------------- text probe */

/** Measured on every run, so each manifest can prove which mode produced it. */
async function probeTextLayout(browser, baseUrl, font) {
  const context = await browser.newContext({ viewport: opts.viewport, deviceScaleFactor: 1 });
  const page = await context.newPage();
  await page.goto(pageUrl(baseUrl, { theme: 'light', font, section: 'button' }), { waitUntil: 'load' });
  await waitReady(page);
  const probe = await page.evaluate(() => {
    const family = getComputedStyle(document.querySelector('.provider')).getPropertyValue('--fontFamilyBase').trim();
    const measure = (text) => {
      const el = document.createElement('span');
      el.style.cssText = `position:absolute;left:-9999px;top:0;white-space:pre;font:600 16px ${family}`;
      el.textContent = text;
      document.body.appendChild(el);
      const w = +el.getBoundingClientRect().width.toFixed(4);
      el.remove();
      return w;
    };
    return { text: 'Button', font: '16px / weight 600', width: measure('Button'), letters: [...'Button'].map(measure) };
  });
  await context.close();
  probe.observed = probe.letters.every((w) => Number.isInteger(w)) ? 'whole-pixel' : 'fractional-advances';
  return probe;
}

/* --------------------------------------------------------------------- pool */

async function runPool(tasks, limit) {
  const results = new Array(tasks.length);
  let next = 0;
  const worker = async () => {
    while (next < tasks.length) {
      const i = next++;
      results[i] = await tasks[i]();
    }
  };
  await Promise.all(Array.from({ length: Math.min(limit, tasks.length) }, worker));
  return results;
}

/* -------------------------------------------------------------------- main */

async function main() {
  const pkg = JSON.parse(await fsp.readFile(path.join(HERE, 'package.json'), 'utf8'));
  const fluentVersion = pkg.dependencies['@fluentui/react-components'];
  const problems = [];

  if (opts.doBuild) {
    console.log('> vite build');
    await build({ configFile: CONFIG_FILE, logLevel: 'warn' });
  }

  console.log('> vite preview');
  const server = await preview({ configFile: CONFIG_FILE, logLevel: 'warn' });
  const baseUrl = server.resolvedUrls.local[0];
  console.log(`  serving ${baseUrl}`);

  // One browser per text-layout mode, started on demand.
  const browsers = {};
  const browserFor = async (mode) => {
    if (!browsers[mode]) {
      try {
        browsers[mode] = await chromium.launch({ args: TEXT_MODES[mode].args });
      } catch (err) {
        await server.close();
        console.error('\nFAILED to launch headless Chromium — nothing was captured.');
        console.error('Install the browser with:  cd reference && npx playwright install chromium');
        console.error(String(err));
        process.exit(2);
      }
    }
    return browsers[mode];
  };

  const legacyBrowser = await browserFor(TEXT);
  const chromeVersion = legacyBrowser.version();
  console.log(`  chromium ${chromeVersion}`);

  // What sections exist is the page's business; ask it.
  const registry = await (async () => {
    const context = await legacyBrowser.newContext({ viewport: opts.viewport });
    const page = await context.newPage();
    await page.goto(pageUrl(baseUrl, { theme: 'light', font: opts.font, section: 'button' }), { waitUntil: 'load' });
    await waitReady(page);
    const r = await page.evaluate(() => window.__REFERENCE__);
    await context.close();
    return r;
  })();
  const legacyIds = registry.sections.filter((s) => s.legacy).map((s) => s.id);
  const coreIds = registry.sections.filter((s) => !s.legacy && !s.advanced).map((s) => s.id);
  const advancedIds = registry.sections.filter((s) => s.advanced).map((s) => s.id);
  const wanted = new Set();
  for (const s of opts.sections) {
    if (s === 'all') registry.order.forEach((id) => wanted.add(id));
    else if (s === 'legacy') legacyIds.forEach((id) => wanted.add(id));
    else if (s === 'core') coreIds.forEach((id) => wanted.add(id));
    else if (s === 'advanced') advancedIds.forEach((id) => wanted.add(id));
    else if (s === 'controls') ['button', 'input', 'checkbox'].forEach((id) => wanted.add(id));
    else if (registry.order.includes(s)) wanted.add(s);
    else throw new Error(`unknown section: ${s} (known: ${registry.order.join(', ')}, legacy, core, advanced, all)`);
  }
  const legacySections = legacyIds.filter((id) => wanted.has(id));
  // Both tiers use the Core measurement and serialization schema.
  const coreSections = [...coreIds, ...advancedIds].filter((id) => wanted.has(id));
  const legacyComplete = legacySections.length === legacyIds.length;
  if (legacySections.length && !legacyComplete) {
    console.log(`  note: ${legacySections.join(', ')} captured, but manifest.json is only written when all of ${legacyIds.join(', ')} are.`);
  }

  // Prove which text layout each browser is really using.
  const textLayout = {};
  if (legacySections.length || coreSections.length) {
    const probe = await probeTextLayout(await browserFor(TEXT), baseUrl, opts.font);
    textLayout[TEXT] = { mode: TEXT, chromiumArgs: TEXT_MODES[TEXT].args, probe };
    console.log(`  text layout ${TEXT}: "Button" 16px/600 = ${probe.width}px (${probe.letters.join(' + ')})`);
    if (probe.observed !== TEXT) problems.push(`text layout: asked for ${TEXT} but the browser produced ${probe.observed}`);
  }

  // Only the default font with fractional advances is the contract. Any
  // other combination gets files of its own and can never clobber it.
  const fontSuffix = opts.font === 'inter' ? '' : `-${opts.font}`;
  const textSuffix = TEXT === 'fractional-advances' ? '' : '-whole-pixel';
  const legacySuffix = fontSuffix + textSuffix;
  const coreSuffix = fontSuffix + textSuffix;
  const legacyOutRoot = `${OUT_ROOT}${textSuffix}`;
  const coreOutRoot = `${OUT_ROOT}${textSuffix}`;

  const byThemeCases = {};          // legacy: theme -> cases, first dpr
  const coreRuns = {};              // id -> { byTheme, meta, frozen, fontDiag }
  const diagnostics = [];
  let fidelity = [];
  const started = Date.now();

  try {
    const combos = opts.dprs.flatMap((dpr) => opts.themes.map((theme) => ({ dpr, theme })));
    const results = await runPool(
      combos.map(({ dpr, theme }) => async () => {
        const out = { dpr, theme, legacy: [], legacyLast: null, core: {}, diagnostics: [] };
        for (const section of legacySections) {
          const r = await captureSection({
            browser: await browserFor(TEXT), baseUrl, theme, section, dpr, font: opts.font, viewport: opts.viewport,
            outRoot: legacyOutRoot,
          });
          out.legacy.push(...r.cases);
          out.legacyLast = r;
          out.diagnostics.push({
            theme, section, dpr,
            cases: r.cases.length,
            forcedAttributes: r.attrCount,
            forcedPseudoStates: r.pseudo,
            font: r.fontDiag,
            resolvedFontFamily: r.resolvedFontFamily,
            consoleErrors: r.consoleErrors,
          });
          console.log(
            `  ${theme} @${dpr}x [${section}] -> ${r.cases.length} cases, ` +
            `${r.pseudo.applied}/${r.pseudo.expected} pseudo forced, ${r.attrCount} focus attrs` +
            (r.pseudo.failures.length ? `  !! FAILED: ${r.pseudo.failures.join(',')}` : '') +
            (r.fontWarning ? `  !! font: ${r.fontWarning}` : '') +
            (r.consoleErrors.length ? `  !! ${r.consoleErrors.length} console error(s)` : ''),
          );
        }
        for (const section of coreSections) {
          const r = await captureCoreSection({
            browser: await browserFor(TEXT), baseUrl, theme, section, dpr, font: opts.font, viewport: opts.viewport,
            outRoot: coreOutRoot, png: opts.png,
          });
          out.core[section] = r;
          out.diagnostics.push({
            theme, section, dpr,
            cases: r.cases.length,
            forcedAttributes: r.attrCount,
            forcedPseudoStates: r.pseudo,
            font: r.fontDiag,
            resolvedFontFamily: r.fontDiag.resolvedFontFamily,
            consoleErrors: r.consoleErrors,
            stable: r.stable,
            frozen: r.frozen ? { atMs: r.frozen.atMs, animations: r.frozen.animations.length } : null,
            viewport: r.usedViewport,
          });
          console.log(
            `  ${theme} @${dpr}x [${section}] -> ${r.cases.length} cases, ` +
            `${r.pseudo.applied}/${r.pseudo.expected} pseudo forced, ${r.attrCount} attrs` +
            (r.frozen ? `, ${r.frozen.animations.length} animations frozen at ${r.frozen.atMs}ms` : '') +
            (r.stable.stable ? '' : '  !! page did not settle') +
            (r.pseudo.failures.length ? `  !! FAILED: ${r.pseudo.failures.join(',')}` : '') +
            (r.fontDiag.fontWarning ? `  !! font: ${r.fontDiag.fontWarning}` : '') +
            (r.consoleErrors.length ? `  !! ${r.consoleErrors.length} console error(s): ${r.consoleErrors[0].slice(0, 160)}` : ''),
          );
        }
        return out;
      }),
      opts.jobs,
    );

    for (const r of results) {
      diagnostics.push(...r.diagnostics);
      const { dpr, theme } = r;
      if (legacyComplete) {
        await fsp.mkdir(path.join(legacyOutRoot, theme), { recursive: true });
        await fsp.writeFile(
          path.join(legacyOutRoot, theme, `manifest-${dpr}x.json`),
          JSON.stringify({
            generatedAt: new Date().toISOString(),
            fluentReactVersion: fluentVersion,
            chromium: chromeVersion,
            theme, font: opts.font,
            viewport: opts.viewport,
            deviceScaleFactor: dpr,
            reducedMotion: 'reduce',
            textLayout: textLayout[TEXT],
            styleProps: STYLE_PROPS,
            pseudoProps: PSEUDO_PROPS,
            partSelectors: PART_SELECTORS,
            resolvedFontFamily: r.legacyLast?.resolvedFontFamily ?? null,
            font: r.legacyLast?.fontDiag ?? null,
            cases: r.legacy,
          }, null, 1),
        );
        if (dpr === opts.dprs[0]) byThemeCases[theme] = r.legacy;
      }
      for (const [id, run] of Object.entries(r.core)) {
        await fsp.mkdir(path.join(coreOutRoot, theme, 'manifests'), { recursive: true });
        await fsp.writeFile(
          path.join(coreOutRoot, theme, 'manifests', `${id}-${dpr}x.json`),
          JSON.stringify({
            generatedAt: new Date().toISOString(),
            fluentReactVersion: fluentVersion,
            chromium: chromeVersion,
            theme, font: opts.font,
            viewport: run.usedViewport,
            deviceScaleFactor: dpr,
            reducedMotion: run.frozen ? 'no-preference' : 'reduce',
            textLayout: textLayout[TEXT],
            styleProps: CORE_STYLE_PROPS,
            pseudoProps: CORE_PSEUDO_PROPS,
            partSelectors: run.meta.parts,
            frozen: run.frozen,
            font: run.fontDiag,
            cases: run.cases,
          }, null, 1),
        );
        if (dpr === opts.dprs[0]) {
          coreRuns[id] ??= { byTheme: {}, meta: run.meta, frozen: run.frozen, fontDiag: run.fontDiag, viewport: run.usedViewport };
          coreRuns[id].byTheme[theme] = run.cases;
        }
      }
    }
    // Keep the themes in the order they were asked for.
    for (const run of Object.values(coreRuns)) {
      run.byTheme = Object.fromEntries(opts.themes.filter((t) => run.byTheme[t]).map((t) => [t, run.byTheme[t]]));
    }

    if (legacyComplete) {
      console.log('> verifying keyboard-focus fidelity');
      fidelity = await verifyFocusFidelity({
        browser: await browserFor(TEXT), baseUrl, theme: opts.themes[0], font: opts.font, viewport: opts.viewport,
      });
      for (const f of fidelity) {
        console.log(
          `  ${f.control}: real kbd focus ${f.realKeyboardFocusLanded ? 'landed' : 'DID NOT LAND'}, ` +
          `tabster set [${f.tabsterAttributesSetByTabster.join(',')}], ` +
          `forced ${f.identical ? 'IDENTICAL' : 'DIFFERS: ' + f.differences.join('; ')}`,
        );
      }
    }

    if (coreSections.length) {
      console.log('> Per-component motion pass and real-interaction check');
      const extra = await runPool(
        coreSections.map((id) => async () => {
          const run = coreRuns[id];
          const common = { browser: await browserFor(TEXT), baseUrl, theme: opts.themes[0], font: opts.font, viewport: opts.viewport, section: id };
          const motion = await collectMotion({ ...common, partSelectors: run.meta.parts, locale: run.meta.locale });
          const fid = await verifyInteractionFidelity({ ...common, meta: run.meta });
          return { id, motion, fid };
        }),
        opts.jobs,
      );
      for (const { id, motion, fid } of extra) {
        coreRuns[id].motion = motion;
        coreRuns[id].fidelity = fid;
        const bad = fid.filter((f) => !f.identical);
        console.log(
          `  ${id}: ${motion.computed.length} motion groups, ${motion.webAnimations.length} web animations, ` +
          `${fid.length - bad.length}/${fid.length} forced states identical to the real interaction` +
          (bad.length ? `  !! ${bad.map((f) => `${f.forcedCase} (${f.differences.length})`).join(', ')}` : ''),
        );
      }
    }
  } finally {
    for (const b of Object.values(browsers)) await b.close();
    await server.close();
  }

  /* ------------------------------------------- Phase 0: the legacy contract */
  if (legacyComplete) {
    const { styleDefaults, themes } = compactContract(
      Object.fromEntries(
        Object.entries(byThemeCases).map(([t, list]) => [
          t,
          // PNG paths/sizes are DPR-specific and regenerable: not part of the contract.
          list.map(({ png, pngInset, pngSizeCssPx, pngSizeDevicePx, ...rest }) => rest),
        ]),
      ),
    );
    const firstLegacyDiag = diagnostics.find((d) => legacyIds.includes(d.section) && d.theme === opts.themes[0] && d.dpr === opts.dprs[0]);
    const contract = {
      $comment:
        'Numeric comparison contract for the gpui-fluent Rust gallery. Lengths are CSS px ' +
        'read with getComputedStyle from the real Fluent UI React v9 render. ' +
        'Per-case `style`/`after`/`before`/`parts[*].style` objects are SPARSE: merge them ' +
        'over the matching object in `styleDefaults` to get the effective value, i.e. ' +
        '`{...styleDefaults.style, ...case.style}`. Regenerate with `node capture.mjs`.',
      generatedAt: new Date().toISOString(),
      fluentReactVersion: fluentVersion,
      chromium: chromeVersion,
      font: opts.font,
      fontDiagnostics: firstLegacyDiag?.font ?? null,
      viewport: opts.viewport,
      deviceScaleFactor: opts.dprs[0],
      emulatedMedia: { 'prefers-reduced-motion': 'reduce', 'forced-colors': 'none' },
      styleProps: STYLE_PROPS,
      pseudoProps: PSEUDO_PROPS,
      partSelectors: PART_SELECTORS,
      focusFidelity: fidelity,
      styleDefaults,
      themes,
      // ---- after the keys the Core manifests share ----
      textLayout: textLayout[TEXT],
    };
    const manifestName = `manifest${legacySuffix}.json`;
    await fsp.mkdir(CONTRACT_ROOT, { recursive: true });
    await fsp.writeFile(path.join(CONTRACT_ROOT, manifestName), JSON.stringify(contract));
    const kib = ((await fsp.stat(path.join(CONTRACT_ROOT, manifestName))).size / 1024).toFixed(0);
    console.log(`> ${manifestName}  ${kib} KiB`);

    if (opts.docs) {
      const meta = {
        fluentVersion, chromeVersion,
        when: new Date().toISOString().slice(0, 10),
        viewport: opts.viewport,
        font: opts.font,
        resolvedFontFamily: firstLegacyDiag?.resolvedFontFamily ?? '(unknown)',
        fontDiag: firstLegacyDiag?.font ?? null,
        fidelity,
        textLayout: textLayout[TEXT],
      };
      await fsp.writeFile(path.join(CONTRACT_ROOT, `CASES${legacySuffix}.md`), writeCasesMd(byThemeCases, meta));
      await fsp.writeFile(path.join(CONTRACT_ROOT, `MEASUREMENTS${legacySuffix}.md`), writeMeasurementsMd(byThemeCases, meta));
      console.log(`> CASES${legacySuffix}.md, MEASUREMENTS${legacySuffix}.md`);
    }
  }

  /* ------------------------------------------- Core tier: one file per component */
  const manifestsDir = path.join(CONTRACT_ROOT, `manifests${coreSuffix}`);
  const casesDir = path.join(CONTRACT_ROOT, `cases${coreSuffix}`);
  const measurementsDir = path.join(CONTRACT_ROOT, `measurements${coreSuffix}`);
  if (coreSections.length) {
    await fsp.mkdir(manifestsDir, { recursive: true });
    if (opts.docs) {
      await fsp.mkdir(casesDir, { recursive: true });
      await fsp.mkdir(measurementsDir, { recursive: true });
    }
  }
  for (const id of coreSections) {
    const run = coreRuns[id];
    const strip = (list) => list.map(({ png, pngInset, pngSizeCssPx, pngSizeDevicePx, outside, ...rest }) => rest);
    const byTheme = Object.fromEntries(Object.entries(run.byTheme).map(([t, list]) => [t, strip(list)]));

    // The names are the contract: check them before writing anything.
    const firstNames = Object.values(byTheme)[0].map((c) => c.case);
    const dup = firstNames.filter((n, i) => firstNames.indexOf(n) !== i);
    if (dup.length) problems.push(`${id}: duplicate case names: ${[...new Set(dup)].slice(0, 5).join(', ')}`);
    const stray = firstNames.filter((n) => !n.startsWith(`${id}/`));
    if (stray.length) problems.push(`${id}: case names outside the section's prefix: ${stray.slice(0, 5).join(', ')}`);
    for (const [t, list] of Object.entries(byTheme)) {
      if (list.map((c) => c.case).join('\n') !== firstNames.join('\n')) problems.push(`${id}: theme ${t} has a different case list`);
    }
    if (!firstNames.length) problems.push(`${id}: no cases`);

    const { styleDefaults, themes, partNames } = compactCore(byTheme, run.meta.parts, CORE_STYLE_PROPS, CORE_PSEUDO_PROPS);
    const focus = (run.fidelity || []).filter((f) => f.state === 'focus').map((f) => ({
      control: id,
      restCase: f.restCase,
      forcedCase: f.forcedCase,
      realKeyboardFocusLanded: f.landed,
      identical: f.identical,
      differences: f.differences,
    }));
    const contract = {
      $comment:
        `Numeric comparison contract for ${run.meta.component} in the gpui-fluent Rust gallery. Same schema as ` +
        'reference/manifest.json: lengths are CSS px read with getComputedStyle from the real Fluent UI React v9 ' +
        'render, and per-case `style`/`after`/`before`/`parts[*].style` objects are SPARSE — merge them over the ' +
        'matching object in `styleDefaults`, i.e. `{...styleDefaults.style, ...case.style}`. Additions over ' +
        'manifest.json: a part `box` also carries `x`/`y` (offset from the case element), a part may be a ' +
        'pseudo-element (`pseudo`) or live outside the case element (`outside`), and the keys after `themes` ' +
        'are new. Regenerate with `node capture.mjs`.',
      generatedAt: new Date().toISOString(),
      fluentReactVersion: fluentVersion,
      chromium: chromeVersion,
      font: opts.font,
      fontDiagnostics: run.fontDiag,
      viewport: opts.viewport,
      deviceScaleFactor: opts.dprs[0],
      emulatedMedia: { 'prefers-reduced-motion': run.frozen ? 'no-preference' : 'reduce', 'forced-colors': 'none' },
      styleProps: CORE_STYLE_PROPS,
      pseudoProps: CORE_PSEUDO_PROPS,
      partSelectors: run.meta.parts,
      focusFidelity: focus,
      styleDefaults,
      themes,
      // ---- not in manifest.json ----
      component: { id, name: run.meta.component },
      caseCount: firstNames.length,
      textLayout: textLayout[TEXT],
      interactionFidelity: run.fidelity || [],
      motion: run.motion
        ? { emulatedMedia: { 'prefers-reduced-motion': 'no-preference' }, theme: opts.themes[0], props: MOTION_PROPS, ...run.motion }
        : null,
      frozen: run.frozen,
    };
    await fsp.writeFile(path.join(manifestsDir, `${id}.json`), JSON.stringify(contract));
    const kib = ((await fsp.stat(path.join(manifestsDir, `${id}.json`))).size / 1024).toFixed(0);

    if (opts.docs) {
      const info = {
        fluentVersion, chromeVersion,
        when: new Date().toISOString().slice(0, 10),
        viewport: opts.viewport,
        font: opts.font,
        fontDiag: run.fontDiag,
        textLayout: textLayout[TEXT],
        partNames,
      };
      const local = [];
      await fsp.writeFile(path.join(casesDir, `${id}.md`), writeCoreCasesMd({ meta: run.meta, byTheme, info }));
      await fsp.writeFile(
        path.join(measurementsDir, `${id}.md`),
        writeCoreMeasurementsMd({ meta: run.meta, byTheme, info, motion: run.motion, frozen: run.frozen, fidelity: run.fidelity, problems: local }),
      );
      problems.push(...local.map((p) => `${id}: ${p}`));
    }
    console.log(`> manifests${coreSuffix}/${id}.json  ${firstNames.length} cases, ${kib} KiB`);
  }

  /* --------------------------------------------------------------- the index */
  // Built from what is on disk, so a run of one component leaves it complete.
  if (opts.docs && (coreSections.length || legacyComplete)) {
    const readJson = async (p) => { try { return JSON.parse(await fsp.readFile(p, 'utf8')); } catch { return null; } };
    const components = [];
    const advanced = [];
    for (const s of registry.sections.filter((x) => !x.legacy)) {
      const m = await readJson(path.join(manifestsDir, `${s.id}.json`));
      if (!m) continue;
      (s.advanced ? advanced : components).push({
        id: s.id,
        component: s.component,
        section: `?section=${s.id}`,
        manifest: `manifests${coreSuffix}/${s.id}.json`,
        cases: `cases${coreSuffix}/${s.id}.md`,
        measurements: `measurements${coreSuffix}/${s.id}.md`,
        caseCount: Object.values(m.themes)[0].length,
        themes: Object.keys(m.themes),
        textLayout: m.textLayout?.mode ?? null,
        frozenAtMs: m.frozen?.atMs ?? null,
      });
    }
    const legacy = await readJson(path.join(CONTRACT_ROOT, `manifest${legacySuffix}.json`))
      ?? await readJson(path.join(HERE, `manifest${legacySuffix}.json`));
    const legacyCounts = {};
    for (const c of legacy ? Object.values(legacy.themes)[0] : []) {
      const k = c.case.split('/')[0];
      legacyCounts[k] = (legacyCounts[k] || 0) + 1;
    }
    const index = {
      $comment:
        'Index of the reference contract. `phase0` is reference/manifest.json (Button, Input, Checkbox, Dialog), ' +
        'one file for four components. `components` is the Core tier, one manifest each, same schema. ' +
        'Paths are relative to reference/. Case counts are per theme.',
      generatedAt: new Date().toISOString(),
      fluentReactVersion: fluentVersion,
      phase0: legacy
        ? {
            manifest: `manifest${legacySuffix}.json`,
            cases: `CASES${legacySuffix}.md`,
            measurements: `MEASUREMENTS${legacySuffix}.md`,
            caseCount: Object.values(legacy.themes)[0].length,
            components: legacyCounts,
            themes: Object.keys(legacy.themes),
            textLayout: legacy.textLayout?.mode ?? 'whole-pixel',
          }
        : null,
      components,
      coreCaseCount: components.reduce((n, c) => n + c.caseCount, 0),
      totalCaseCount: components.reduce((n, c) => n + c.caseCount, 0) + (legacy ? Object.values(legacy.themes)[0].length : 0),
      advanced,
    };
    const indexPath = path.join(manifestsDir, 'index.json');
    // Keep the published Phase 0 and Core index fields byte-for-byte in an
    // Advanced-only run. In particular, their generation date did not change.
    const existing = !legacySections.length && !coreIds.some((id) => wanted.has(id)) && await readJson(indexPath);
    const result = existing ? { ...existing, advanced } : index;
    await fsp.mkdir(manifestsDir, { recursive: true });
    await fsp.writeFile(indexPath, JSON.stringify(result, null, 1) + '\n');
    const advancedCount = advanced.reduce((n, c) => n + c.caseCount, 0);
    console.log(`> manifests${coreSuffix}/index.json  ${result.coreCaseCount} Core cases, ${advancedCount} Advanced cases`);
  }

  await fsp.mkdir(OUT_ROOT, { recursive: true });
  await fsp.writeFile(
    path.join(OUT_ROOT, 'diagnostics.json'),
    JSON.stringify({
      options: opts, textLayout, fidelity,
      interactionFidelity: Object.fromEntries(Object.entries(coreRuns).map(([id, r]) => [id, r.fidelity || []])),
      frozen: Object.fromEntries(Object.entries(coreRuns).filter(([, r]) => r.frozen).map(([id, r]) => [id, r.frozen])),
      problems,
      runs: diagnostics,
    }, null, 1),
  );

  const fontProblems = diagnostics.filter((d) => d.font?.fontWarning);
  if (fontProblems.length) {
    console.error(`\n!! FONT PROBLEM in ${fontProblems.length} run(s): ${fontProblems[0].font.fontWarning}`);
    console.error('   Measurements that depend on text metrics are NOT trustworthy. Fix before using.');
    process.exitCode = 3;
  }

  const errs = diagnostics.flatMap((d) => d.consoleErrors);
  const fails = diagnostics.flatMap((d) => d.forcedPseudoStates.failures);
  const infidelity = fidelity.filter((f) => !f.identical);
  const coreInfidelity = Object.entries(coreRuns).flatMap(([id, r]) => (r.fidelity || []).filter((f) => !f.identical).map((f) => `${id}:${f.state}`));
  const unsettled = diagnostics.filter((d) => d.stable && !d.stable.stable);
  if (errs.length) console.warn(`\n!! ${errs.length} console error(s); see ${path.relative(HERE, OUT_ROOT)}/diagnostics.json`);
  if (fails.length) { console.warn(`\n!! ${fails.length} case(s) could not have pseudo-states forced.`); process.exitCode = 1; }
  if (infidelity.length) console.warn(`\n!! forced focus differs from real keyboard focus for: ${infidelity.map((f) => f.control).join(', ')}`);
  if (coreInfidelity.length) console.warn(`\n!! forced state differs from the real interaction for: ${coreInfidelity.join(', ')}`);
  if (unsettled.length) console.warn(`\n!! ${unsettled.length} page(s) did not settle: ${unsettled.map((d) => `${d.section}/${d.theme}@${d.dpr}x`).join(', ')}`);
  if (problems.length) {
    console.error(`\n!! ${problems.length} problem(s):\n   ${problems.join('\n   ')}`);
    process.exitCode = process.exitCode || 1;
  }
  console.log(`\ndone in ${((Date.now() - started) / 1000).toFixed(0)}s.`);
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
