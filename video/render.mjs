// node video/render.mjs sheet 0 4 25          -> contact sheet of frames (seconds from, to, count)
// node video/render.mjs film out.mp4 [audio]   -> the finished film
import { createServer } from 'node:http';
import { createRequire } from 'node:module';
import { spawn } from 'node:child_process';
import { readFile, writeFile } from 'node:fs/promises';
import { extname, join, normalize } from 'node:path';
const MODULES = process.env.NODE_MODULES || new URL('../node_modules/', import.meta.url).pathname; // needs three and playwright
const { chromium } = createRequire(MODULES)('playwright'), root = new URL('..', import.meta.url).pathname;
const TYPES = { '.js': 'text/javascript', '.html': 'text/html', '.woff2': 'font/woff2' };
const srv = createServer(async (q, r) => { const u = normalize(decodeURIComponent(new URL(q.url, 'http://x').pathname)); try { const b = await readFile(u.startsWith('/three/') ? join(MODULES, u) : join(root, u)); r.setHeader('content-type', TYPES[extname(u)] || 'application/octet-stream'); r.end(b); } catch { r.statusCode = 404; r.end(); } }).listen(0, '127.0.0.1');
await new Promise((f) => srv.once('listening', f));
const browser = await chromium.launch({ channel: 'chrome', args: ['--use-angle=metal', '--enable-gpu', '--ignore-gpu-blocklist'] });
const open = async () => { const p = await browser.newPage({ viewport: { width: 1920, height: 1080 } }); p.on('pageerror', (e) => console.error('PAGE', e.message)); p.on('console', (m) => m.type() === 'error' && console.error(m.text())); await p.goto(`http://127.0.0.1:${srv.address().port}/video/index.html`); await p.waitForFunction('window.ready', null, { timeout: 60000 }); return p; };
const [mode, a, b, c] = process.argv.slice(2);
if (mode === 'sheet') {
  const p = await open(), data = await p.evaluate(async ([from, to, n]) => { const cols = 5, w = 384, h = 216, s = Object.assign(document.createElement('canvas'), { width: cols * w, height: Math.ceil(n / cols) * h }), x = s.getContext('2d'); for (let i = 0; i < n; i++) { const t = n > 1 ? from + ((to - from) * i) / (n - 1) : from; film.frame(Math.round(t * 60), 4); x.drawImage(film.canvas, (i % cols) * w, Math.floor(i / cols) * h, w, h); x.fillStyle = '#f0f'; x.font = '15px sans-serif'; x.fillText(t.toFixed(2), (i % cols) * w + 5, Math.floor(i / cols) * h + 16); } return s.toDataURL('image/jpeg', 0.88); }, [+a, +b, +c]);
  await writeFile(process.env.OUT || 'sheet.jpg', Buffer.from(data.split(',')[1], 'base64'));
} else if (mode === 'still') {
  const p = await open(), d = await p.evaluate((t) => { film.frame(Math.round(t * 60), 12); return film.canvas.toDataURL('image/jpeg', 0.92); }, +a); await writeFile(b, Buffer.from(d.split(',')[1], 'base64'));
} else {
  const N = 37.5 * 60, WORK = 3, pages = await Promise.all(Array.from({ length: WORK }, open));
  const ff = spawn('ffmpeg', ['-y', '-loglevel', 'error', '-f', 'image2pipe', '-framerate', '60', '-c:v', 'mjpeg', '-i', '-', ...(b ? ['-i', b, '-c:a', 'aac', '-b:a', '256k'] : []), '-c:v', 'libx264', '-preset', 'slow', '-crf', process.env.CRF || '16', '-pix_fmt', 'yuv420p', '-color_primaries', 'bt709', '-color_trc', 'bt709', '-colorspace', 'bt709', '-vf', 'scale=in_range=full:out_range=tv:out_color_matrix=bt709', '-movflags', '+faststart', '-shortest', a], { stdio: ['pipe', 'inherit', 'inherit'] });
  const shot = (p, i) => p.evaluate(async (k) => { film.frame(k, 8); const bl = await new Promise((r) => film.canvas.toBlob(r, 'image/jpeg', 0.96)); const u = new Uint8Array(await bl.arrayBuffer()); let s = ''; for (let j = 0; j < u.length; j += 32768) s += String.fromCharCode.apply(null, u.subarray(j, j + 32768)); return btoa(s); }, i);
  const t0 = Date.now(); for (let i = 0; i < N; i += WORK) { const got = await Promise.all(pages.map((p, k) => (i + k < N ? shot(p, i + k) : null))); for (const s of got) if (s && !ff.stdin.write(Buffer.from(s, 'base64'))) await new Promise((r) => ff.stdin.once('drain', r)); if (i % 240 === 0) console.log(i, ((Date.now() - t0) / 1000).toFixed(0) + 's'); }
  ff.stdin.end(); await new Promise((r) => ff.on('close', r));
}
await browser.close(); srv.close();
