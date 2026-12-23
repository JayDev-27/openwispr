import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import { extname, join, normalize } from 'node:path';
const ui = new URL('../ui/', import.meta.url).pathname, mock = new URL('mock.js', import.meta.url).pathname;
const type = { '.html': 'text/html', '.css': 'text/css', '.js': 'text/javascript', '.woff2': 'font/woff2' };
createServer(async (q, r) => {
  const p = normalize(new URL(q.url, 'http://x').pathname);
  try {
    let b = await readFile(p === '/mock.js' ? mock : join(ui, p === '/' ? 'index.html' : p));
    if (p === '/') b = b.toString().replace('<link', '<script src="mock.js"></script><link');
    r.writeHead(200, { 'content-type': type[extname(p)] || (p === '/' ? 'text/html' : 'text/plain'), 'cache-control': 'no-store' }).end(b);
  } catch { r.writeHead(404).end(); }
}).listen(process.env.PORT || 4611, '127.0.0.1');
