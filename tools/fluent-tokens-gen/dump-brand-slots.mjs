// Discovers which Fluent colour tokens derive from which brand ramp slot, by
// building each theme twice: once with the real brand ramp and once with a
// sentinel ramp of 16 unmistakable colours. Any token whose channels match
// sentinel slot N is derived from brand slot N.
//
// Run: node dump-brand-slots.mjs <lib-dir> <out.json>
// where <lib-dir> is the `lib` folder of an extracted @fluentui/tokens tarball.
const [libDir, out] = process.argv.slice(2);
if (!libDir || !out) {
  console.error('usage: node dump-brand-slots.mjs <lib-dir> <out.json>');
  process.exit(2);
}
const base = new URL('./', 'file://' + libDir + '/');
const mod = (p) => import(new URL(p, base).href);

const { createLightTheme, createDarkTheme, createHighContrastTheme } = await mod('utils/index.js');
const { brandWeb } = await mod('global/brandColors.js');
const pkg = JSON.parse(
  await (await import('node:fs/promises')).readFile(new URL('../package.json', base), 'utf8'),
);

const SLOTS = [10, 20, 30, 40, 50, 60, 70, 80, 90, 100, 110, 120, 130, 140, 150, 160];

// One unmistakable colour per slot: #ff0001 … #ff0010. Red stays saturated so
// no neutral grey or status colour in the palette can collide with it.
const sentinel = Object.fromEntries(
  SLOTS.map((slot, i) => [slot, '#ff00' + (i + 1).toString(16).padStart(2, '0')]),
);
const sentinelBySlot = new Map(SLOTS.map((slot) => [sentinel[slot].toLowerCase(), slot]));

// Matches the hex and rgba() spellings the token pipeline emits, including the
// `rgba(r, g, b, a)` form used wherever a role applies transparency.
const parse = (value) => {
  if (typeof value !== 'string') return undefined;
  const v = value.trim().toLowerCase();
  let m = /^#([0-9a-f]{6})([0-9a-f]{2})?$/.exec(v);
  if (m) return { rgb: '#' + m[1], alpha: m[2] === undefined ? 1 : parseInt(m[2], 16) / 255 };
  m = /^rgba\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)\s*(?:,\s*([0-9.]+)\s*)?\)$/.exec(v);
  if (m) {
    const hex = [1, 2, 3].map((i) => Number(m[i]).toString(16).padStart(2, '0')).join('');
    return { rgb: '#' + hex, alpha: m[4] === undefined ? 1 : Number(m[4]) };
  }
  return undefined;
};

const appearances = {
  light: { real: () => createLightTheme(brandWeb), sentinel: () => createLightTheme(sentinel) },
  dark: { real: () => createDarkTheme(brandWeb), sentinel: () => createDarkTheme(sentinel) },
  // `createHighContrastTheme` takes no ramp: the Windows high contrast palette
  // is fixed by the system, so the theme is built both ways to prove that.
  highContrast: { real: () => createHighContrastTheme(), sentinel: () => createHighContrastTheme() },
};

const result = {
  upstream: { package: pkg.name, version: pkg.version },
  generatedBy: 'tools/fluent-tokens-gen/dump-brand-slots.mjs',
  sentinelRamp: sentinel,
  brandRamps: { web: brandWeb },
  slots: SLOTS,
  appearances: {},
};

for (const [name, build] of Object.entries(appearances)) {
  const real = build.real();
  const sent = build.sentinel();
  const derived = {};
  const unmatchedSentinelHits = [];
  for (const key of Object.keys(sent).sort()) {
    if (!key.startsWith('color')) continue;
    const s = parse(sent[key]);
    if (!s) continue;
    const slot = sentinelBySlot.get(s.rgb);
    if (slot === undefined) continue;
    const r = parse(real[key]);
    if (!r) {
      unmatchedSentinelHits.push(key);
      continue;
    }
    derived[key] = { slot, alpha: s.alpha };
    // The real theme must carry the same alpha for the mapping to be a pure
    // slot substitution; flag anything that does not.
    if (Math.abs(r.alpha - s.alpha) > 1e-6) unmatchedSentinelHits.push(key);
  }
  result.appearances[name] = { derived, anomalies: unmatchedSentinelHits };
  console.error(`${name}: ${Object.keys(derived).length} brand-derived tokens` +
    (unmatchedSentinelHits.length ? `, ${unmatchedSentinelHits.length} anomalies` : ''));
}

await (await import('node:fs/promises')).writeFile(out, JSON.stringify(result, null, 2) + '\n');
console.error('wrote', out);
