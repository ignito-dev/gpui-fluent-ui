import fsp from 'node:fs/promises';
import path from 'node:path';
import { createRequire } from 'node:module';

const require = createRequire(import.meta.url);

// Use the PNG codec bundled with the reference's pinned Chromium driver.
const { PNG } = require(path.join(path.dirname(require.resolve('playwright-core/package.json')), 'lib/utilsBundle.js'));

function collectCropRects() {
  const byCase = new Map();
  const rect = (el) => {
    const box = el.getBoundingClientRect();
    return {
      left: box.left + window.scrollX, top: box.top + window.scrollY,
      right: box.right + window.scrollX, bottom: box.bottom + window.scrollY,
    };
  };
  for (const el of document.querySelectorAll('[data-case]')) {
    const box = rect(el);
    byCase.set(el.dataset.case, { box, bounds: { ...box } });
  }
  for (const el of document.querySelectorAll('[data-part-of]')) {
    const owner = byCase.get(el.dataset.partOf);
    if (!owner) continue;
    const part = rect(el);
    owner.bounds.left = Math.min(owner.bounds.left, part.left);
    owner.bounds.top = Math.min(owner.bounds.top, part.top);
    owner.bounds.right = Math.max(owner.bounds.right, part.right);
    owner.bounds.bottom = Math.max(owner.bounds.bottom, part.bottom);
  }
  return Object.fromEntries(byCase);
}

/** Slice the actual page raster, including shadows and external trigger parts. */
export async function writeAdvancedCrops({ page, raster, cases, dpr, outRoot, fileFor }) {
  const rects = await page.evaluate(collectCropRects);
  const source = PNG.sync.read(raster);
  for (const entry of cases) {
    const { box, bounds } = rects[entry.case];
    const pad = entry.pad || 0;
    const x = Math.max(0, Math.floor(bounds.left - pad) * dpr);
    const y = Math.max(0, Math.floor(bounds.top - pad) * dpr);
    const right = Math.min(source.width, Math.ceil(bounds.right + pad) * dpr);
    const bottom = Math.min(source.height, Math.ceil(bounds.bottom + pad) * dpr);
    const width = right - x;
    const height = bottom - y;
    if (width <= 0 || height <= 0) throw new Error(`Empty page crop for ${entry.case}`);
    if (box.left * dpr < x - 1 || box.top * dpr < y - 1 || box.right * dpr > right + 1 || box.bottom * dpr > bottom + 1) {
      throw new Error(`Case ${entry.case} extends beyond the page image`);
    }

    const crop = new PNG({ width, height });
    PNG.bitblt(source, crop, x, y, width, height, 0, 0);
    const file = fileFor(entry.case);
    await fsp.writeFile(file, PNG.sync.write(crop));
    entry.png = path.relative(outRoot, file);
    entry.pngInset = { left: +(box.left - x / dpr).toFixed(2), top: +(box.top - y / dpr).toFixed(2) };
    entry.pngSizeCssPx = { width: width / dpr, height: height / dpr };
    entry.pngSizeDevicePx = { width, height };
  }
}
