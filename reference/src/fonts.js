/**
 * Font wiring for the reference page.
 *
 * The font files are the ones the Rust side bundles, read straight out of
 * <repo>/crates/fluent-assets/assets/fonts/** and served at /fonts/** by the Vite plugin in
 * vite.config.mjs. They are never copied into reference/ and never modified.
 *
 * Faces are registered through the FontFace API rather than a @font-face
 * stylesheet, for one reason: `await face.load()` rejects on a 404 or a parse
 * error, and resolves only once the real glyphs are in memory. A stylesheet
 * fails silently — the page renders in a fallback face and every text
 * measurement is quietly wrong. That exact failure happened during development,
 * so this is checked, not assumed.
 *
 * Families get reference-only names ("InterReference", "SelawikReference") so no
 * installed system font of the same name can be substituted.
 */

export const FONTS = {
  inter: {
    id: 'inter',
    family: 'InterReference',
    // The value substituted for Fluent's fontFamilyBase token. Only a generic
    // fallback, so a missing face shows up as an obvious failure rather than as
    // a silent swap to a system UI font.
    stack: "'InterReference', sans-serif",
    faces: [
      { weight: 400, style: 'normal', url: '/fonts/inter/Inter-Regular.otf' },
      { weight: 500, style: 'normal', url: '/fonts/inter/Inter-Medium.otf' },
      { weight: 600, style: 'normal', url: '/fonts/inter/Inter-SemiBold.otf' },
      { weight: 700, style: 'normal', url: '/fonts/inter/Inter-Bold.otf' },
    ],
  },
  selawik: {
    id: 'selawik',
    family: 'SelawikReference',
    stack: "'SelawikReference', sans-serif",
    // NOTE: Selawik ships no Medium/500 face. Fluent uses fontWeightMedium (500)
    // for e.g. Label and DialogTitle, so under ?font=selawik a 500 request
    // resolves to the 400 face (CSS font matching prefers the lighter face when
    // the requested weight is 400-500 and no exact match exists). That is a real
    // difference from Inter; it is recorded, not hidden.
    faces: [
      { weight: 400, style: 'normal', url: '/fonts/selawik/selawk.ttf' },
      { weight: 600, style: 'normal', url: '/fonts/selawik/selawksb.ttf' },
      { weight: 700, style: 'normal', url: '/fonts/selawik/selawkb.ttf' },
    ],
  },
};

export const DEFAULT_FONT = 'inter';

export function resolveFont(name) {
  return FONTS[name] || FONTS[DEFAULT_FONT];
}

/**
 * Fetch, parse and register every face of `font`.
 * Resolves to { loaded: [weights], failed: [{weight, url, error}] }.
 * Rejecting faces are reported rather than thrown, so the page still renders and
 * the capture script can record exactly what was missing.
 */
export async function loadFont(font) {
  const loaded = [];
  const failed = [];
  await Promise.all(
    font.faces.map(async (f) => {
      const face = new FontFace(font.family, `url('${f.url}')`, {
        weight: String(f.weight),
        style: f.style,
        display: 'block',
      });
      try {
        await face.load();
        document.fonts.add(face);
        loaded.push(f.weight);
      } catch (err) {
        failed.push({ weight: f.weight, url: f.url, error: String(err) });
      }
    }),
  );
  loaded.sort((a, b) => a - b);
  return { loaded, failed };
}

/**
 * Prove the registered faces are what is actually being used for layout, by
 * measuring one string in the reference family and in two generic families.
 * If the reference family had silently fallen back, its width would equal one of
 * the generics. Recorded in the manifest as a fingerprint.
 */
export function measureFontFingerprint(font) {
  const sample = 'Button Checkbox Value 0123456789';
  const measure = (family, weight) => {
    const el = document.createElement('span');
    el.style.cssText = 'position:absolute;left:-9999px;top:0;white-space:pre;';
    el.style.font = `${weight} 14px ${family}`;
    el.textContent = sample;
    document.body.appendChild(el);
    const w = +el.getBoundingClientRect().width.toFixed(3);
    el.remove();
    return w;
  };
  const out = { sample, reference: {}, generic: {} };
  for (const f of font.faces) out.reference[f.weight] = measure(`'${font.family}'`, f.weight);
  out.generic['sans-serif'] = measure('sans-serif', 400);
  out.generic.serif = measure('serif', 400);
  out.generic.monospace = measure('monospace', 400);
  // True when the reference family's own metrics are in use.
  out.distinctFromGenerics = Object.values(out.reference).every(
    (w) => !Object.values(out.generic).includes(w),
  );
  return out;
}
