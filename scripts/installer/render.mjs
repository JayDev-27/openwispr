// Renders the installer background. Only needed after changing background.html:
//   npm i playwright && node scripts/installer/render.mjs
import { createRequire } from 'node:module';
import { execFileSync } from 'node:child_process';
import { rmSync } from 'node:fs';
const { chromium } = createRequire(process.env.PLAYWRIGHT_FROM || import.meta.url)('playwright');
const dir = new URL('.', import.meta.url).pathname, b = await chromium.launch({ channel: 'chrome' });
for (const s of [1, 2]) {
  const p = await b.newPage({ viewport: { width: 720, height: 460 }, deviceScaleFactor: s });
  await p.goto('file://' + dir + 'background.html'); await p.evaluate(() => document.fonts.ready);
  await p.screenshot({ path: `${dir}bg@${s}.png` });
}
await b.close();
// One TIFF holding both sizes, each marked as 720 x 460 points, so Finder stays sharp on Retina screens.
execFileSync('osascript', ['-l', 'JavaScript', '-e', `ObjC.import('AppKit'); function run([d]) {
  const reps = [1, 2].map((s) => { const r = $.NSBitmapImageRep.imageRepWithContentsOfFile(d + 'bg@' + s + '.png'); r.size = $.NSMakeSize(720, 460); return r; });
  $.NSBitmapImageRep.TIFFRepresentationOfImageRepsInArrayUsingCompressionFactor($(reps), $.NSTIFFCompressionLZW, 0).writeToFileAtomically(d + 'background.tiff', true); }`, dir]);
for (const s of [1, 2]) rmSync(`${dir}bg@${s}.png`);
