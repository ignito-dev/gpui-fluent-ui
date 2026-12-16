// Dumps the resolved Fluent 2 token objects to JSON, as input for generate.py.
//
// Run: node dump-tokens.mjs <lib-dir> <out.json>
// where <lib-dir> is the `lib` folder of an extracted @fluentui/tokens tarball.
//
// The themes are plain flat maps of token name to CSS value; `typographyStyles`
// holds `var(--token)` references into them. Brand ramps and the role-to-slot
// mapping are not here: they come from dump-brand-slots.mjs, which has to build
// the themes itself to recover them. See README.md.
const [libDir, out] = process.argv.slice(2);
if (!libDir || !out) {
  console.error('usage: node dump-tokens.mjs <lib-dir> <out.json>');
  process.exit(2);
}
const m = await import(new URL('index.js', 'file://' + libDir + '/').href);
const keys = Object.keys(m).sort();
const pick = (name) => {
  if (!(name in m)) throw new Error(`${name} is not exported by this package version`);
  return m[name];
};
const data = {
  exports: keys,
  themes: {
    webLight: pick('webLightTheme'),
    webDark: pick('webDarkTheme'),
    teamsHighContrast: pick('teamsHighContrastTheme'),
  },
  typographyStyles: pick('typographyStyles'),
  tokens: pick('tokens'),
};
await (await import('node:fs/promises')).writeFile(out, JSON.stringify(data, null, 2));
console.log('exports:', keys.join(', '));
