import * as React from 'react';
import { createRoot } from 'react-dom/client';
import {
  FluentProvider,
  webLightTheme,
  webDarkTheme,
  teamsHighContrastTheme,
} from '@fluentui/react-components';
import { resolveFont, loadFont, measureFontFingerprint, DEFAULT_FONT } from './fonts.js';
import { SECTIONS, SECTION_ORDER, CONTROLS_ALIAS, publicMeta } from './sections/index.js';
import './page.css';

/* ------------------------------------------------------------------ themes */

const THEMES = {
  light: { id: 'light', label: 'webLightTheme', theme: webLightTheme },
  dark: { id: 'dark', label: 'webDarkTheme', theme: webDarkTheme },
  'high-contrast': { id: 'high-contrast', label: 'teamsHighContrastTheme', theme: teamsHighContrastTheme },
};

const params = new URLSearchParams(window.location.search);
const themeKey = THEMES[params.get('theme')] ? params.get('theme') : 'light';
const fontKey = params.get('font') || DEFAULT_FONT;

// `?section=` names one component. `controls` is kept from Phase 0 as an alias
// for Button + Input + Checkbox on one page; it is also the default, so the
// bare URL shows what it always showed.
const requested = params.get('section') || 'controls';
const sectionKey = requested === 'controls' || SECTIONS[requested] ? requested : 'controls';
const active = sectionKey === 'controls' ? CONTROLS_ALIAS.map((id) => SECTIONS[id]) : [SECTIONS[sectionKey]];

const font = resolveFont(fontKey);

// Override Fluent's font tokens so every component renders in the font the Rust
// side bundles. fontFamilyBase covers all component text; fontFamilyNumeric is
// overridden too so digits cannot fall back to a different face.
const theme = {
  ...THEMES[themeKey].theme,
  fontFamilyBase: font.stack,
  fontFamilyNumeric: font.stack,
};

// What capture.mjs needs to know about this page, read with page.evaluate.
window.__REFERENCE__ = {
  section: sectionKey,
  theme: themeKey,
  font: font.id,
  order: SECTION_ORDER,
  sections: SECTION_ORDER.map((id) => publicMeta(SECTIONS[id])),
  current: sectionKey === 'controls' ? null : publicMeta(SECTIONS[sectionKey]),
};

/* --------------------------------------------------------------------- app */

function App() {
  const bare = active.length === 1 && active[0].bare;
  return (
    <FluentProvider theme={theme} className="provider" data-theme={themeKey} data-font={font.id}>
      {bare ? (
        active.map((s) => <s.Render key={s.id} />)
      ) : (
        <main>
          <header className="page-header">
            <h1>gpui-fluent reference</h1>
            <p>
              Fluent UI React v9 · theme <b>{THEMES[themeKey].label}</b> · font <b>{font.family}</b>
            </p>
          </header>
          {active.map((s) => (
            <s.Render key={s.id} />
          ))}
        </main>
      )}
    </FluentProvider>
  );
}

/* --------------------------------------------- bootstrap + capture readiness
 *
 * The font faces are fetched and registered BEFORE React mounts, so the very
 * first paint already uses the real typeface. capture.mjs then waits for
 * document.documentElement.dataset.ready === '1' and reads the diagnostics
 * stashed on the same element. This is the same for every section.
 */

(async () => {
  const root = document.documentElement;
  const result = await loadFont(font);

  root.dataset.fontLoaded = result.loaded.join(',');
  if (result.failed.length) {
    root.dataset.fontWarning =
      'faces failed to load: ' + result.failed.map((f) => `${f.weight} ${f.url} (${f.error})`).join(' | ');
  }

  createRoot(document.getElementById('root')).render(<App />);

  // Two frames: React has committed and Griffel has flushed its stylesheet.
  await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
  await document.fonts.ready;
  await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));

  const fingerprint = measureFontFingerprint(font);
  root.dataset.fontFingerprint = JSON.stringify(fingerprint);
  if (!fingerprint.distinctFromGenerics) {
    root.dataset.fontWarning =
      (root.dataset.fontWarning ? root.dataset.fontWarning + ' | ' : '') +
      'text metrics match a generic family: the reference face is NOT being used for layout';
  }

  root.dataset.ready = '1';
})();
