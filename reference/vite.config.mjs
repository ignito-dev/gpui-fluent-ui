import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));

// The bundled fonts live in the fluent-assets crate, OUTSIDE reference/. We never copy or modify
// them: we serve them read-only over /fonts/** from their real location so the
// reference page and the Rust app are guaranteed to use the exact same files.
export const FONT_DIR = path.resolve(here, '../crates/fluent-assets/assets/fonts');

const FONT_MIME = {
  '.otf': 'font/otf',
  '.ttf': 'font/ttf',
  '.woff': 'font/woff',
  '.woff2': 'font/woff2',
};

function fontMiddleware(req, res, next) {
  const url = (req.url || '').split('?')[0];
  if (!url.startsWith('/fonts/')) return next();

  const rel = decodeURIComponent(url.slice('/fonts/'.length));
  const full = path.resolve(FONT_DIR, rel);
  // Refuse anything that escapes the font directory.
  if (full !== FONT_DIR && !full.startsWith(FONT_DIR + path.sep)) {
    res.statusCode = 403;
    return res.end('forbidden');
  }
  let stat;
  try {
    stat = fs.statSync(full);
  } catch {
    res.statusCode = 404;
    return res.end(`font not found: ${rel}`);
  }
  if (!stat.isFile()) {
    res.statusCode = 404;
    return res.end(`not a file: ${rel}`);
  }
  res.setHeader('Content-Type', FONT_MIME[path.extname(full).toLowerCase()] || 'application/octet-stream');
  res.setHeader('Content-Length', String(stat.size));
  res.setHeader('Cache-Control', 'no-cache');
  fs.createReadStream(full).pipe(res);
}

function serveRepoFonts() {
  return {
    name: 'gpui-fluent-serve-repo-fonts',
    configureServer(server) {
      server.middlewares.use(fontMiddleware);
    },
    configurePreviewServer(server) {
      server.middlewares.use(fontMiddleware);
    },
  };
}

export default defineConfig({
  root: here,
  plugins: [react(), serveRepoFonts()],
  server: { port: 5319, strictPort: true, host: '127.0.0.1' },
  preview: { port: 5320, strictPort: true, host: '127.0.0.1' },
  build: {
    outDir: 'dist',
    emptyOutDir: true,
    // One bundle: fewer requests, more deterministic first paint for capture.
    rollupOptions: { output: { manualChunks: undefined } },
  },
});
