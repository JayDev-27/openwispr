// Open Wispr launch film. Every frame is a pure function of time, so it renders the same on any machine.
import * as THREE from 'three';
import { RoundedBoxGeometry } from '/three/examples/jsm/geometries/RoundedBoxGeometry.js';

export const W = 1920, H = 1080, FPS = 60, LENGTH = 37.5, OPEN = 3.5;
const C = { paper: '#fcf7ec', ink: '#1b1424', hot: '#ff7a3d', peach: '#ffc79e', lilac: '#d9bcf9', mint: '#b9e4da', sun: '#ffdc7c', soft: '#6d6476', white: '#fffdf8' };
const clamp = (x, a = 0, b = 1) => Math.min(b, Math.max(a, x)), lerp = (a, b, p) => a + (b - a) * p;
const P = (t, a, b) => clamp((t - a) / (b - a));
const io = (p) => (p < 0.5 ? 4 * p ** 3 : 1 - (-2 * p + 2) ** 3 / 2), out = (p) => 1 - (1 - p) ** 3, outX = (p) => (p >= 1 ? 1 : 1 - 2 ** (-10 * p)), inn = (p) => p ** 3;
const spring = (d, f = 2.6, z = 0.5) => { if (d <= 0) return 0; const w = 2 * Math.PI * f, q = w * Math.sqrt(1 - z * z); return 1 - Math.exp(-z * w * d) * (Math.cos(q * d) + (z * w / q) * Math.sin(q * d)); };
const rnd = (i) => { const x = Math.sin(i * 127.1 + 311.7) * 43758.5453; return x - Math.floor(x); };
const mk = (w, h) => Object.assign(document.createElement('canvas'), { width: w, height: h });

await Promise.all(['600 80px G', 'italic 600 80px G', '500 40px F', '800 40px F'].map((f) => document.fonts.load(f)));
const stage = mk(W, H), g = stage.getContext('2d');

/* ---------- 2D helpers ---------- */
const font = (s, w = 600, f = 'G', it = '') => `${it} ${w} ${s}px ${f}, "Kohinoor Devanagari", "Devanagari MT", sans-serif`;
const rr = (c, x, y, w, h, r) => { c.beginPath(); c.roundRect(x, y, w, h, r); };
const box = (c, x, y, w, h, r, fill, sh) => { c.save(); if (sh) { c.shadowColor = 'rgba(50,25,60,.22)'; c.shadowBlur = sh; c.shadowOffsetY = sh * 0.45; } c.fillStyle = fill; rr(c, x, y, w, h, r); c.fill(); c.restore(); };
const text = (c, s, x, y, f, col, al = 'left', a = 1) => { c.save(); c.globalAlpha *= a; c.font = f; c.fillStyle = col; c.textAlign = al; c.textBaseline = 'alphabetic'; c.fillText(s, x, y); c.restore(); };
const width = (c, s, f, ls = 0) => { c.save(); c.font = f; c.letterSpacing = ls + 'px'; const w = c.measureText(s).width; c.restore(); return w; };
/** Letters spring up one after another. The last full stop takes the accent colour. */
function pop(c, s, x, y, size, t, t0, o = {}) {
  const f = font(size, o.w ?? 600, o.f ?? 'G', o.it ?? ''), ls = -size * (o.ls ?? 0.035), whole = o.whole;
  const total = width(c, s, f, ls), left = o.al === 'left' ? x : x - total / 2, bits = whole ? [s] : [...s];
  let n = 0;
  bits.forEach((ch, i) => {
    const d = t - t0 - i * (o.st ?? 0.038), px = left + width(c, s.slice(0, n), f, ls); n += ch.length;
    if (d <= 0) return;
    const p = spring(d, 2.5, 0.52), e = o.end ? inn(P(t, o.end + i * 0.012, o.end + 0.28 + i * 0.012)) : 0, w = width(c, ch, f, ls);
    c.save(); c.globalAlpha *= clamp(d / 0.07) * (1 - P(e, 0.75, 1)); c.translate(px + w / 2, y + (1 - p) * size * 0.75 - e * size * 1.5); c.rotate((1 - p) * 0.55 - e * 0.35);
    c.font = f; c.letterSpacing = ls + 'px'; c.textAlign = 'left'; c.fillStyle = ch === '.' && i === bits.length - 1 && o.dot ? o.dot : o.col ?? C.ink; c.fillText(ch, -w / 2, 0); c.restore();
  });
  return { left, right: left + total };
}
function squiggle(c, x0, x1, y, p, col, t) {
  if (p <= 0) return; c.save(); c.strokeStyle = col; c.lineWidth = 11; c.lineCap = 'round'; c.lineJoin = 'round'; c.beginPath();
  for (let x = x0, e = lerp(x0, x1, p); x <= e; x += 4) { const k = (x - x0) / (x1 - x0), a = Math.exp(-((k - 0.55) ** 2) / 0.02) * 20; c.lineTo(x, y + Math.sin(k * 74 + t * 9) * a); }
  c.stroke(); c.restore();
}
function ripple(c, x, y, p, cols) { // rings race out, the last one floods the frame
  if (p <= 0) return; const R = 2250;
  cols.forEach((col, i) => { const q = clamp(p * 1.35 - i * 0.12); if (q > 0) { c.fillStyle = col; c.beginPath(); c.arc(x, y, inn(q) * R * 0.75 + q * R * 0.25, 0, 7); c.fill(); } });
}
function cursor(c, x, y, press = 0) {
  c.save(); c.translate(x, y); c.scale(2.7 * (1 - press * 0.16), 2.7 * (1 - press * 0.16)); c.shadowColor = 'rgba(0,0,0,.35)'; c.shadowBlur = 9; c.shadowOffsetY = 5; c.beginPath(); c.moveTo(0, 0); c.lineTo(0, 17); c.lineTo(4.2, 13.2); c.lineTo(7, 19.6); c.lineTo(10, 18.300); c.lineTo(7.2, 12); c.lineTo(13, 12); c.closePath(); c.fillStyle = C.ink; c.fill(); c.shadowColor = 'transparent'; c.lineWidth = 1.5; c.strokeStyle = '#fff'; c.lineJoin = 'round'; c.stroke(); c.restore();
}
function blobs(c, base, list, t) { c.fillStyle = base; c.fillRect(0, 0, W, H); list.forEach(([x, y, r, col], i) => { const X = x + Math.sin(t * 0.7 + i * 2) * 60, Y = y + Math.cos(t * 0.6 + i) * 45, q = c.createRadialGradient(X, Y, 0, X, Y, r); q.addColorStop(0, col); q.addColorStop(1, col + '00'); c.fillStyle = q; c.fillRect(0, 0, W, H); }); }

/* ---------- 3D ---------- */
const gl = new THREE.WebGLRenderer({ antialias: true, alpha: true, preserveDrawingBuffer: true }); gl.setPixelRatio(1); gl.setSize(W, H, false); gl.setClearColor(0, 0); gl.toneMapping = THREE.ACESFilmicToneMapping; gl.toneMappingExposure = 1.12;
const cam = new THREE.PerspectiveCamera(35, W / H, 0.05, 200), UNIT = 190.3; // pixels per unit at z = 0 from z = 9
const env = (() => { // a small studio of coloured softboxes, reflected by everything shiny
  const s = new THREE.Scene(); s.background = new THREE.Color(0x24192f);
  const lamp = (x, y, z, w, h, col, k) => { const m = new THREE.Mesh(new THREE.PlaneGeometry(w, h), new THREE.MeshBasicMaterial({ color: new THREE.Color(col).multiplyScalar(k), side: 2 })); m.position.set(x, y, z); m.lookAt(0, 0, 0); s.add(m); };
  lamp(0, 9, 2, 13, 5, '#ffffff', 7); lamp(-9, 2, 4, 3, 10, '#ffb27a', 6); lamp(9, 1, 3, 3, 11, '#b98bff', 6); lamp(0, -8, 3, 12, 3, '#7fe0cf', 3); lamp(3, 3, 10, 2, 7, '#ffffff', 5); lamp(-4, 0, 10, 1, 9, '#ff9ec4', 4); lamp(0, 2, -10, 16, 6, '#ffe3b8', 3);
  return new THREE.PMREMGenerator(gl).fromScene(s, 0.02).texture;
})();
const scene = () => { const s = new THREE.Scene(); s.environment = env; const l = new THREE.DirectionalLight(0xffffff, 1.6); l.position.set(-3, 6, 7); s.add(l); return s; };
const gloss = (col, o = {}) => new THREE.MeshPhysicalMaterial({ color: col, roughness: 0.32, clearcoat: 1, clearcoatRoughness: 0.12, envMapIntensity: 0.75, ...o });
const holo = new THREE.MeshPhysicalMaterial({ color: 0xffffff, metalness: 1, roughness: 0.2, iridescence: 0.75, iridescenceIOR: 1.6, iridescenceThicknessRange: [180, 620], envMapIntensity: 1.5 });

const ribbed = (() => { const p = [], n = 150, r = 0.13, h = 0.8; for (let i = 0; i <= n; i++) { const y = lerp(-h, h, i / n), e = Math.max(0, Math.abs(y) - (h - r)) / r; p.push(new THREE.Vector2(Math.max(0.0001, r * Math.sqrt(Math.max(0, 1 - e * e)) * (1 + 0.07 * Math.sin(y * 62))), y)); } return new THREE.LatheGeometry(p, 48); })();
function makePill() {
  const G = new THREE.Group(), body = new THREE.Mesh(new THREE.CapsuleGeometry(1.12, 3.7, 24, 72), gloss(0x120d19, { roughness: 0.2, envMapIntensity: 1 })); body.rotation.z = Math.PI / 2; body.scale.z = 0.42; body.position.z = -0.3; G.add(body);
  G.bars = Array.from({ length: 13 }, (_, i) => { const tint = new THREE.Color(['#ff8a4a', '#ff86ac', '#b27bff'][0]).lerp(new THREE.Color('#ff7fb5'), Math.min(1, i / 6)); if (i > 6) tint.lerp(new THREE.Color('#9d6bff'), (i - 6) / 6); const mat = holo.clone(); mat.color = tint; const m = new THREE.Mesh(ribbed, mat); m.position.set((i - 6) * 0.345, 0, 0.23); G.add(m); return m; });
  G.beat = (t, k = 1) => G.bars.forEach((b, i) => { const e = 1 - Math.abs(i - 6) / 8.6, a = Math.abs(Math.sin(t * 5.1 + i * 0.93) * Math.cos(t * 3.3 - i * 0.47)); b.scale.set(1, lerp(0.2, 0.24 + e * 0.82 * (0.28 + 0.72 * a), k), 1); });
  return G;
}
const label = (draw, s = 512) => { const c = mk(s, s); draw(c.getContext('2d'), s); const t = new THREE.CanvasTexture(c); t.colorSpace = THREE.SRGBColorSpace; t.anisotropy = 8; return t; };
function makeKey(sym, name, col) {
  const G = new THREE.Group(), cap = new THREE.Group(); G.add(cap); G.cap = cap;
  cap.add(new THREE.Mesh(new RoundedBoxGeometry(1.6, 1.6, 0.62, 8, 0.24), gloss(col)));
  const face = new THREE.Mesh(new THREE.PlaneGeometry(1.5, 1.5), new THREE.MeshBasicMaterial({ transparent: true, toneMapped: false, map: label((c, s) => { c.fillStyle = C.ink; c.font = `500 ${name ? 190 : 300}px F`; c.textAlign = name ? 'right' : 'center'; c.textBaseline = 'middle'; c.fillText(sym, name ? s - 60 : s / 2, name ? 150 : s / 2 + 12); if (name) { c.font = '600 84px F'; c.textAlign = 'left'; c.fillText(name, 60, s - 96); } }) })); face.position.z = 0.316; cap.add(face);
  const base = new THREE.Mesh(new RoundedBoxGeometry(1.78, 1.78, 0.4, 6, 0.24), gloss(0x2b2138)); base.position.z = -0.42; G.add(base); return G;
}
function makeDisc(col) {
  const G = new THREE.Group(), p = [new THREE.Vector2(0.0001, 0.035)]; for (let i = 0; i <= 420; i++) p.push(new THREE.Vector2(lerp(0.62, 1.93, i / 420), 0.035 + (i % 4 < 2 ? 0.006 : 0))); p.push(new THREE.Vector2(2, 0.02), new THREE.Vector2(2, -0.035), new THREE.Vector2(0.0001, -0.035));
  const d = new THREE.Mesh(new THREE.LatheGeometry(p, 160), new THREE.MeshPhysicalMaterial({ color: 0x1c1427, metalness: 0.75, roughness: 0.27, iridescence: 1, iridescenceIOR: 1.7, iridescenceThicknessRange: [200, 500], envMapIntensity: 1.3 })); d.rotation.x = Math.PI / 2; G.add(d);
  const lab = new THREE.Mesh(new THREE.CircleGeometry(0.64, 80), new THREE.MeshBasicMaterial({ toneMapped: false, map: label((c, s) => { c.fillStyle = col; c.fillRect(0, 0, s, s); c.fillStyle = C.ink; c.beginPath(); c.arc(s / 2, s / 2, 24, 0, 7); c.fill(); c.font = '700 62px F'; c.textAlign = 'center'; c.fillText('Midnight', s / 2, 160); c.fillText('Chai', s / 2, 400); }) })); lab.position.z = 0.05; G.add(lab); return G;
}
const extrude = (shape, d) => { const e = new THREE.ExtrudeGeometry(shape, { depth: d, bevelEnabled: true, bevelSize: 0.09, bevelThickness: 0.09, bevelSegments: 8, curveSegments: 32 }); e.center(); return e; };
const starShape = () => { const s = new THREE.Shape(); for (let i = 0; i < 10; i++) { const r = i % 2 ? 0.42 : 0.9, a = Math.PI / 2 + (i * Math.PI) / 5; s[i ? 'lineTo' : 'moveTo'](Math.cos(a) * r, Math.sin(a) * r); } s.closePath(); return s; };
const bubbleShape = () => { const s = new THREE.Shape(), w = 1.05, h = 0.68, r = 0.42; s.moveTo(-w + r, -h); s.lineTo(-0.5, -h); s.lineTo(-0.72, -h - 0.46); s.lineTo(0.02, -h); s.lineTo(w - r, -h); s.quadraticCurveTo(w, -h, w, -h + r); s.lineTo(w, h - r); s.quadraticCurveTo(w, h, w - r, h); s.lineTo(-w + r, h); s.quadraticCurveTo(-w, h, -w, h - r); s.lineTo(-w, -h + r); s.quadraticCurveTo(-w, -h, -w + r, -h); return s; };

// 1: the Flow Bar and the key
const s1 = scene(), pill = makePill(), key = makeKey('⌥', 'option', 0xfffaf0); s1.add(pill, key);
const shot = (s, c = cam) => { gl.render(s, c); g.drawImage(gl.domElement, 0, 0); };
const place = (o, x, y, z = 0) => o.position.set((x - W / 2) / UNIT, (H / 2 - y) / UNIT, z);
const front = () => { cam.fov = 35; cam.position.set(0, 0, 9); cam.up.set(0, 1, 0); cam.lookAt(0, 0, 0); cam.updateProjectionMatrix(); };
// 4: rings of voice
const s4 = scene(), RN = 6, RC = 120, ring = new THREE.InstancedMesh(new THREE.CapsuleGeometry(0.036, 1, 6, 12), new THREE.MeshBasicMaterial({ toneMapped: false }), RN * RC); s4.add(ring); ring.frustumCulled = false;
// 5: the record
const s5 = scene(), disc = makeDisc('#ffdc7c'), sleeve = new THREE.Group();
sleeve.add(new THREE.Mesh(new RoundedBoxGeometry(4.2, 4.2, 0.12, 4, 0.05), gloss(0xffffff, { roughness: 0.5, map: label((c, s) => { const q = c.createLinearGradient(0, 0, s, s); q.addColorStop(0, '#ff9a5c'); q.addColorStop(0.5, '#ee86b0'); q.addColorStop(1, '#8f63d8'); c.fillStyle = q; c.fillRect(0, 0, s, s); c.fillStyle = '#ffdc7c'; c.beginPath(); c.arc(s * 0.66, s * 0.36, s * 0.17, 0, 7); c.fill(); c.fillStyle = C.ink; for (let i = 0; i < 9; i++) c.fillRect(0, s * 0.7 + i * 17, s, 2 + i * 1.500); c.font = `700 ${s * 0.12}px F`; c.fillStyle = C.white; c.fillText('Midnight', s * 0.07, s * 0.16); c.fillText('Chai', s * 0.07, s * 0.27); }, 1024) }))); s5.add(sleeve, disc);
const pill5 = makePill(); s5.add(pill5);
// 7: things that float
const s7 = scene(), makers = [() => makeKey('⌥', '', 0xffc79e), () => makePill(), () => new THREE.Mesh(extrude(starShape(), 0.3), gloss(0xffc93d)), () => new THREE.Mesh(extrude(bubbleShape(), 0.24), gloss(0xc79cf7)), () => makeDisc('#b9e4da'), () => makeKey('⌘', '', 0xb9e4da), () => new THREE.Mesh(extrude(bubbleShape(), 0.24), gloss(0xff8a50)), () => makeKey('M', '', 0xd9bcf9), () => new THREE.Mesh(extrude(starShape(), 0.3), gloss(0xff9ec4))];
const SIZE = [0.62, 0.3, 0.62, 0.66, 0.4, 0.55, 0.52, 0.6, 0.5];
const bits = Array.from({ length: 20 }, (_, i) => { const m = makers[i % makers.length](); m.k = SIZE[i % SIZE.length] * (0.85 + rnd(i) * 0.45); const a = (i / 20) * 6.283 + rnd(i + 50) * 0.25; m.to = new THREE.Vector3(Math.cos(a) * (3.65 + rnd(i + 9) * 1.25), Math.sin(a) * (1.95 + rnd(i + 20) * 0.65), -rnd(i + 30) * 1.6); m.to.y = Math.sign(m.to.y || 1) * Math.max(Math.abs(m.to.y), 1.72 + rnd(i + 60) * 0.35); m.spin = [rnd(i + 3) - 0.5, rnd(i + 4) - 0.5, rnd(i + 5) - 0.5]; s7.add(m); return m; });

// Rust: a train of gears that really mesh
const sR = scene(), PITCH = 0.115; // radius per tooth
function gear(n, col, x, y, dir, phase) {
  const R = n * PITCH, s = new THREE.Shape(), st = (Math.PI * 2) / n; for (let i = 0; i < n; i++) { const a = i * st; [[-0.27, -0.13], [-0.14, 0.12], [0.14, 0.12], [0.27, -0.13]].forEach(([d, r], j) => { const q = a + d * st; s[i || j ? 'lineTo' : 'moveTo'](Math.cos(q) * (R + r), Math.sin(q) * (R + r)); }); } s.closePath();
  const hole = (cx, cy, r) => { const h = new THREE.Path(); h.absarc(cx, cy, r, 0, Math.PI * 2, true); s.holes.push(h); }; hole(0, 0, R * 0.2); for (let i = 0; i < 6; i++) { const a = (i * Math.PI) / 3; hole(Math.cos(a) * R * 0.56, Math.sin(a) * R * 0.56, R * 0.17); }
  const e = new THREE.ExtrudeGeometry(s, { depth: 0.36, bevelEnabled: true, bevelSize: 0.025, bevelThickness: 0.04, bevelSegments: 4, curveSegments: 40 }); e.translate(0, 0, -0.18);
  const m = new THREE.Mesh(e, new THREE.MeshPhysicalMaterial({ color: col, metalness: 0.3, roughness: 0.55, clearcoat: 0.12, clearcoatRoughness: 0.4, envMapIntensity: 0.42 })); m.position.set(x, y, 0); m.turn = (a) => { m.rotation.z = phase + (dir * a) / n; }; return m;
}
const gears = new THREE.Group(); sR.add(gears); { // each centre sits one pitch distance from the last; the phase puts a tooth in a gap
  let x = 0, y = 0, n = 16, ph = 0, dir = 1; const list = [[16, 0xc2491d]], add = [[11, 0x3a2a4e, -0.62], [14, 0xff9a5c, 0.72]]; gears.list = [gear(16, 0xd2441a, 0, 0, 1, 0)]; void list;
  for (const [m, col, a] of add) { const D = (n + m) * PITCH; x += Math.cos(a) * D; y += Math.sin(a) * D; const p2 = a + Math.PI + Math.PI / m + ((a - ph) * n) / m; gears.list.push(gear(m, col, x, y, -dir, p2)); n = m; ph = p2; dir = -dir; }
  gears.list.forEach((m) => gears.add(m));
}

/* ---------- 6: feature cards in space ---------- */
const CW = 1280, CH = 800, INK = C.ink;
const chip = (c, s, x, y, bg, fg, size = 40, w = 600, f = 'F') => { const F = font(size, w, f), tw = width(c, s, F); box(c, x, y, tw + size * 1.3, size * 1.9, size * 0.6, bg, 16); text(c, s, x + size * 0.65, y + size * 1.28, F, fg); return tw + size * 1.3; };
const slide = (c, d, f, dy = 60) => { const p = spring(d, 2.4, 0.6); if (d <= 0) return; c.save(); c.globalAlpha *= clamp(d / 0.09); c.translate(0, (1 - p) * dy); f(p); c.restore(); };
const typed = (s, d, cps = 60) => s.slice(0, Math.max(0, Math.floor(d * cps)));
const FEATURES = [
  { bg: C.mint, title: 'Meetings, written.', draw(c, d) { box(c, 80, 270, 1120, 450, 34, C.white, 50); text(c, 'Weekly sync with design', 130, 352, font(54), INK); ['We agreed to ship the new onboarding on Friday.', 'Maya will finish the empty states by Wednesday.', 'Sam will check contrast on the dark theme.'].forEach((s, i) => { const v = typed(s, d - 0.08 - i * 0.16, 170); text(c, v, 130, 442 + i * 70, font(39, 500, 'F'), '#453c50'); }); c.fillStyle = C.hot; c.globalAlpha = 0.6 + 0.4 * Math.sin(d * 12); c.beginPath(); c.arc(1128, 336, 17, 0, 7); c.fill(); c.globalAlpha = 1; chip(c, '⌥ M', 1010, 628, INK, C.white, 36); } },
  { bg: C.peach, title: 'Say less. Type more.', draw(c, d) { slide(c, d - 0.02, () => chip(c, '“my address”', 80, 320, 'rgba(255,255,255,.65)', INK, 52)); slide(c, d - 0.3, () => { box(c, 330, 490, 870, 190, 38, C.white, 44); text(c, '42 Lake View Road,', 382, 575, font(56, 650, 'F'), INK); text(c, 'Pune 411001', 382, 645, font(56, 650, 'F'), INK); }); } },
  { bg: C.sun, title: 'It learns names.', draw(c, d) { const F = font(150, 700, 'F'), w = width(c, 'Aadhya', F), p = out(P(d, 0.1, 0.3)), q = spring(d - 0.36, 2.4, 0.5); c.globalAlpha = 1 - 0.55 * p; text(c, 'Aadhya', 90, 420, F, INK); c.globalAlpha = 1; c.fillStyle = C.hot; c.fillRect(80, 368, (w + 20) * p, 15); if (d > 0.36) { c.save(); c.translate(90, 640); c.scale(q, q); text(c, 'Aadya', 0, 0, font(210, 800, 'F'), INK); c.restore(); } } },
  { bg: C.lilac, title: 'Your tone, per app.', draw(c, d) { const k = d < 0.3 ? 0 : d < 0.58 ? 1 : 2, T = ['Hey, are you free for lunch?', 'Hey are you free for lunch', 'hey are you free for lunch'], N = ['Formal', 'Casual', 'Very casual']; let x = 80; N.forEach((n, i) => { x += chip(c, n, x, 290, i === k ? INK : 'rgba(255,255,255,.6)', i === k ? C.white : INK, 46) + 20; }); box(c, 80, 450, 1120, 240, 38, C.white, 44); text(c, ['Mail', 'Slack', 'WhatsApp'][k], 130, 525, font(34, 600, 'F'), C.soft); text(c, T[k], 130, 622, font(66, 600, 'F'), INK); } },
  { bg: INK, fg: C.white, title: 'Speaks your code.', draw(c, d) { slide(c, d - 0.02, () => chip(c, '“fix user profile id in index dot tsx”', 80, 310, '#3a2e4a', '#e6daf2', 44, 500)); slide(c, d - 0.3, () => { box(c, 80, 470, 1120, 190, 38, '#0f0a15', 30); c.font = '600 50px Menlo, monospace'; let x = 130; [['fix ', '#fff'], ['userProfileId', C.sun], [' in ', '#fff'], ['@index.tsx', '#b9e4da']].forEach(([s, col]) => { c.fillStyle = col; c.fillText(s, x, 583); x += c.measureText(s).width; }); }); } },
  { bg: C.white, title: 'Notes your AI can read.', draw(c, d) { const A = ['Claude', 'Codex', 'Gemini CLI', 'Cursor'], col = [C.peach, C.lilac, C.mint, C.sun]; c.lineWidth = 6; c.strokeStyle = INK; A.forEach((a, i) => { const y = 300 + i * 112, p = out(P(d, 0.05 + i * 0.07, 0.4 + i * 0.07)); c.beginPath(); c.moveTo(500, 500); for (let j = 1; j <= 30 * p; j++) { const q = j / 30; c.lineTo(lerp(500, 780, q), lerp(500, y + 44, io(q))); } c.stroke(); slide(c, d - 0.18 - i * 0.07, () => chip(c, a, 780, y, col[i], INK, 46)); }); box(c, 80, 360, 420, 280, 34, INK, 40); text(c, 'Weekly sync', 122, 440, font(52), C.white); [300, 330, 230].forEach((w, i) => box(c, 122, 482 + i * 42, w, 15, 8, '#6b5a7d')); } },
  { bg: '#ff9a68', title: 'Park it anywhere.', draw(c, d) { const q = c.createLinearGradient(80, 260, 1200, 720); q.addColorStop(0, '#8f63d8'); q.addColorStop(0.6, '#ee86b0'); q.addColorStop(1, '#ffc79e'); box(c, 80, 260, 1120, 540, 40, q, 40); const a = io(P(d, 0.2, 0.42)), b = io(P(d, 0.55, 0.8)); const x = lerp(lerp(640, 140, a), 1140, b), y = lerp(690, 500, a), r = a * Math.PI / 2; c.save(); c.translate(x, y); c.rotate(r); box(c, -130, -32, 260, 64, 32, INK, 24); for (let i = 0; i < 11; i++) { const h = 9 + 24 * Math.abs(Math.sin(d * 9 + i)); c.fillStyle = C.peach; c.beginPath(); c.roundRect(-74 + i * 14, -h / 2, 6, h, 3); c.fill(); } c.restore(); } },
];
const s6 = new THREE.Scene(), T6 = 18.5, N6 = FEATURES.length;
FEATURES.forEach((F, i) => {
  F.c = mk(CW, CH); F.x = F.c.getContext('2d'); F.tex = new THREE.CanvasTexture(F.c); F.tex.colorSpace = THREE.SRGBColorSpace; F.tex.generateMipmaps = true; F.tex.minFilter = THREE.LinearMipmapLinearFilter; F.tex.anisotropy = 16;
  F.m = new THREE.Mesh(new THREE.PlaneGeometry(6.4, 4), new THREE.MeshBasicMaterial({ map: F.tex, transparent: true, toneMapped: false }));
  F.m.position.set(i * 6.3, [0, -2.6, 1.2, -1.8, 2.4, -0.8, 1.6][i], [0, -1.5, 0.6, -1, 0.4, -1.2, 0][i]); F.m.rotation.set([0.05, -0.16, 0.12, -0.1, 0.14, -0.08, 0][i], [0.16, -0.22, 0.2, -0.18, 0.2, -0.16, 0][i], [-0.035, 0.05, -0.06, 0.04, -0.05, 0.045, 0][i]); s6.add(F.m); F.drawn = -1;
});
function paintCard(F, d) {
  const key = clamp(Math.round(d * 240), 0, 300); if (F.drawn === key) return; F.drawn = key; const c = F.x; d = key / 240;
  c.clearRect(0, 0, CW, CH); c.save(); rr(c, 4, 4, CW - 8, CH - 8, 64); c.clip(); c.fillStyle = F.bg; c.fillRect(0, 0, CW, CH); c.save(); F.draw(c, d); c.restore(); text(c, F.title, 78, 190, font(122), F.fg ?? INK); c.restore(); F.tex.needsUpdate = true;
}

/* ---------- the film ---------- */
const RAW = ['um', 'can', 'we', 'do', 'uh', 'Thursday', 'at', 'four', 'question', 'mark'], GONE = new Set([0, 4, 8, 9]);
const chat = (t) => {
  const F = font(38, 550, 'F'), gap = 11, X0 = 484, Y = 672, ws = RAW.map((w) => width(g, w, F)); let x = X0, k = X0; const from = ws.map((w) => { const v = x; x += w + gap; return v; }), to = ws.map((w, i) => { if (GONE.has(i)) return 0; const v = k; k += (i === 1 ? width(g, 'Can', F) : w) + gap; return v; });
  RAW.forEach((w, i) => {
    const t0 = 4.78 + i * 0.145, d = t - t0; if (d <= 0) return; const fly = out(P(d, 0, 0.32)), fix = io(P(t, 6.72, 7.12)), px = lerp(960 - ws[i] / 2, from[i], fly), py = lerp(935, Y, fly) - Math.sin(fly * Math.PI) * 70;
    g.save();
    if (GONE.has(i)) { const s = P(t, 6.42 + i * 0.008, 6.6 + i * 0.008), f = P(t, 6.66 + i * 0.012, 7.25 + i * 0.012); g.globalAlpha = 1 - P(f, 0.6, 1); g.translate(px + ws[i] / 2, py + f * f * 420); g.rotate(f * (i % 2 ? 1 : -1) * 0.9); text(g, w, 0, 0, F, s > 0 ? C.hot : '#8b8094', 'center'); g.fillStyle = C.hot; g.fillRect(-ws[i] / 2 - 4, -15, (ws[i] + 8) * s, 5); }
    else { const s = fix > 0.5 && i === 1 ? 'Can' : w; g.globalAlpha = clamp(d / 0.06); g.translate(lerp(px, to[i], fix), py); g.scale(lerp(0.4, 1, fly), lerp(0.4, 1, fly)); text(g, s, 0, 0, F, t > 6.72 ? C.ink : '#8b8094'); }
    g.restore();
  });
  const q = spring(t - 7.12, 2.8, 0.4); if (q > 0) { g.save(); g.translate(k - gap + 2, Y); g.scale(q, q); text(g, '?', 0, 0, F, C.hot); g.restore(); }
};
const RIB = 'kal meeting hai, please come   ·   let’s ship it on Friday   ·   yaar, sabko email bhej dena   ·   send me the deck when it’s ready   ·   main paanch minute mein aa raha hoon   ·   ';
const ribF = font(46, 600, 'F'), ribW = [...RIB].map((c) => width(g, c, ribF));
function ribbon(t, y0, amp, col, fg, sp) {
  const f = (x) => y0 + Math.sin(x / 330 + t * 0.9) * amp + Math.sin(x / 610 - t * 0.5) * amp * 0.7;
  g.save(); g.lineWidth = 92; g.strokeStyle = col; g.lineJoin = 'round'; g.beginPath(); for (let x = -80; x <= W + 80; x += 16) g.lineTo(x, f(x)); g.stroke(); g.font = ribF; g.fillStyle = fg; g.textAlign = 'center';
  const tot = ribW.reduce((a, b) => a + b); let x = -((t * sp) % tot) - 100, i = 0; while (x < W + 80) { const w = ribW[i % ribW.length], m = x + w / 2; if (m > -60) { g.save(); g.translate(m, f(m)); g.rotate(Math.atan2(f(m + 4) - f(m - 4), 8)); g.fillText(RIB[i % ribW.length], 0, 15); g.restore(); } x += w; i++; } g.restore();
}
const shade = (x, y, w, a) => { g.save(); g.translate(x, y); g.scale(1, 0.16); const q = g.createRadialGradient(0, 0, 0, 0, 0, w); q.addColorStop(0, `rgba(60,30,70,${a})`); q.addColorStop(1, 'rgba(60,30,70,0)'); g.fillStyle = q; g.fillRect(-w, -w, 2 * w, 2 * w); g.restore(); };
const glow = mk(W / 4, H / 4), gx = glow.getContext('2d'), M4 = new THREE.Object3D(), K = new THREE.Color(), K2 = new THREE.Color();

function coldOpen(t) { // the hook: readable from the very first frame
  if (t < 1.5) {
    g.fillStyle = C.sun; g.fillRect(0, 0, W, H); const z = 1 + t * 0.035 + inn(P(t, 1.34, 1.5)) * 0.4, F = font(190, 800, 'F'), sp = width(g, ' ', F); g.save(); g.translate(960, 540); g.scale(z, z);
    [['Tired of', -85, []], ['limits and ads?', 145, [['limits', 0.62], ['ads', 0.92]]]].forEach(([s, y, cut]) => { const x = -width(g, s, F) / 2; text(g, s, x, y, F, C.ink); cut.forEach(([w, at]) => { const x0 = x + (w === 'ads' ? width(g, 'limits and', F) + sp : 0); g.fillStyle = C.hot; g.save(); g.translate(x0 - 14, y - 62); g.rotate(-0.03); rr(g, 0, 0, (width(g, w, F) + 28) * out(P(t, at, at + 0.16)), 25, 12); g.fill(); g.restore(); }); });
    g.restore(); return;
  }
  t -= 1.5;
  if (t < 0.96) {
    blobs(g, C.paper, [[250, 180, 760, '#ffd9bd'], [1720, 950, 820, '#e3cffb']], t); const z = 1 + t * 0.05 + inn(P(t, 0.78, 0.96)) * 0.5;
    g.save(); g.translate(960, 540); g.scale(z, z); text(g, 'Like Wispr Flow?', 0, 72, font(206, 750, 'F'), C.ink, 'center'); g.restore(); return;
  }
  g.fillStyle = C.ink; g.fillRect(0, 0, W, H); const s = 'Here’s the open one.', F = font(206), ls = -206 * 0.035, tot = width(g, s, F, ls), ox = 960 - tot / 2 + width(g, 'Here’s the ', F, ls) + width(g, 'o', F, ls) / 2, z = Math.exp(inn(P(t, 1.52, 2)) * 5.2), q = io(P(t, 1.52, 1.9));
  g.save(); g.translate(lerp(ox, 960, q), lerp(565, 540, q)); g.scale(z, z); g.translate(-ox, -565); pop(g, s, 960, 608, 206, t, 0.95, { col: C.white, dot: C.hot, st: 0.012 }); g.restore();
}
function draw(t) {
  if (t < OPEN) return g.setTransform(1, 0, 0, 1, 0, 0), g.globalAlpha = 1, g.globalCompositeOperation = 'source-over', coldOpen(t);
  t -= OPEN;
  const rust = t >= 25.62 && t < 27.62; if (t >= 27.62) t -= 2; // the Rust beat was cut in here
  g.setTransform(1, 0, 0, 1, 0, 0); g.globalAlpha = 1; g.globalCompositeOperation = 'source-over';
  if (t < 8.62) { // say it, and the message
    blobs(g, C.paper, [[250, 180, 760, '#ffd9bd'], [1720, 950, 820, '#e3cffb'], [1600, 60, 520, '#cdebe4']], t);
    const back = io(P(t, 1.15, 2.05)), fly = io(P(t, 3.62, 4.25)), zoom = io(P(t, 6.9, 8.0));
    if (t > 2.0 && t < 4.3) { const b = pop(g, 'Open Wispr.', 960, 872, 300, t, 1.98, { dot: C.hot, end: 3.45 }); if (t < 3.52) squiggle(g, b.left + 10, b.right - 10, 985, out(P(t, 2.5, 3.05)), C.hot, t); }
    if (t > 3.8) {
      g.save(); const cx = 1330, cy = 660, z = 1 + zoom * 0.33; g.translate(cx, cy); g.scale(z, z); g.translate(-cx, -cy); g.translate(960, 560); g.scale(1.1, 1.1); g.translate(-960, -560);
      const p = spring(t - 3.9, 1.9, 0.62); if (t < 6.95) { pop(g, 'Hold.', 960, 168, 112, t, 4.3, { end: 4.74 }); pop(g, 'Speak.', 960, 168, 112, t, 5.04, { end: 6.06 }); pop(g, 'Let go.', 960, 168, 112, t, 6.36, { dot: C.hot }); } else g.globalAlpha = 1, pop(g, 'Let go.', 960, 168, 112, t, 6.36, { dot: C.hot });
      g.save(); g.globalAlpha = clamp((t - 3.9) / 0.12); g.translate(0, (1 - p) * 420); box(g, 400, 220, 1120, 560, 44, C.white, 90);
      g.fillStyle = C.mint; g.beginPath(); g.arc(488, 300, 36, 0, 7); g.fill(); text(g, 'M', 488, 314, font(38, 700, 'F'), C.ink, 'center'); text(g, 'Maya', 546, 314, font(40, 700, 'F'), C.ink); g.fillStyle = '#eee6d8'; g.fillRect(400, 366, 1120, 3);
      box(g, 450, 410, 596, 96, [38, 38, 38, 10], '#f1e8da'); text(g, 'When’s the design review?', 490, 472, font(42, 500, 'F'), C.ink); rr(g, 450, 596, 1020, 124, 36); g.lineWidth = 4; g.strokeStyle = C.ink; g.stroke();
      const click = Math.sin(P(t, 7.98, 8.16) * Math.PI), on = P(t, 7.1, 7.25); g.save(); g.translate(1408, 658); g.scale(1 - click * 0.16, 1 - click * 0.16); g.fillStyle = on > 0.5 ? C.hot : '#ddd3c5'; g.beginPath(); g.arc(0, 0, 41, 0, 7); g.fill(); g.strokeStyle = '#fff'; g.lineWidth = 7; g.lineCap = g.lineJoin = 'round'; g.beginPath(); g.moveTo(0, 18); g.lineTo(0, -17); g.moveTo(-15, -3); g.lineTo(0, -18); g.lineTo(15, -3); g.stroke(); g.restore(); g.restore();
      chat(t); g.restore();
    }
    // The 3D bar starts as a macro shot and ends as the little bar under the message.
    const a = [new THREE.Vector3(-1.75 + t * 0.62, 0.24 + t * 0.05, 1.05), new THREE.Vector3(0, 0, 9)]; cam.fov = 35; cam.position.lerpVectors(a[0], a[1], back); cam.up.set(lerp(0.34, 0, back), 1, 0); cam.lookAt(lerp(-0.45 + t * 0.62, 0, back), lerp(-0.02, 0, back), 0); cam.updateProjectionMatrix();
    const s = lerp(1, 0.27, fly), hold = P(t, 4.45, 4.6) * (1 - P(t, 6.36, 6.55)), off = inn(P(t, 6.95, 7.5)); pill.visible = off < 1;
    pill.position.set(0, lerp(lerp(0, 0.95, back), (540 - 935) / UNIT - off * 2.2, fly), 0); pill.scale.setScalar(s * (1 + 0.1 * hold)); pill.rotation.set(lerp(0.13 * back + Math.sin(t * 1.7) * 0.05, 0, fly), lerp(-0.34 * back + Math.sin(t * 1.3) * 0.08, 0, fly) + fly * (1 - fly) * 6, lerp(-0.075 * back, 0, fly)); pill.beat(t * 1.15, fly < 1 ? 1 - fly * 0.7 : 0.05 + hold);
    key.visible = t > 3.95 && off < 1; if (key.visible) { const p = spring(t - 4.0, 2, 0.6); place(key, 250, 900 + (1 - p) * 420 + off * 420); key.scale.setScalar(0.92); key.rotation.set(-0.5, 0.42, 0.06); key.cap.position.z = 0.16 - 0.24 * hold; }
    if (t > 1.7 && t < 3.75) shade(960, 640, 520, 0.2 * P(t, 1.7, 2.1) * (1 - fly)); if (key.visible) shade(250, 1000, 190, 0.3 * (1 - off));
    shot(s1);
    if (t > 7.2) { const p = io(P(t, 7.25, 7.92)); cursor(g, lerp(2050, 1490, p), lerp(1200, 674, p), Math.sin(P(t, 7.98, 8.16) * Math.PI)); }
    if (t > 8.04) ripple(g, 1493, 670, P(t, 8.04, 8.62), ['#ffd9bd', '#ffb184', C.hot]);
  } else if (t < 11.62) { // languages
    g.fillStyle = C.hot; g.fillRect(0, 0, W, H); for (let i = 0; i < 7; i++) { g.strokeStyle = 'rgba(255,255,255,.13)'; g.lineWidth = 3; g.beginPath(); g.arc(960, 540, ((t * 210 + i * 230) % 1610), 0, 7); g.stroke(); }
    const en = out(P(t, 8.6, 9.1)); ribbon(t, lerp(1300, 880, en), 58, C.ink, C.peach, 300); ribbon(t + 7, lerp(-240, 175, en), 46, C.paper, C.ink, -0 + 210);
    if (t < 9.7) pop(g, 'English.', 960, 640, 390, t, 8.6, { end: 9.16 }); if (t > 9.45 && t < 10.45) pop(g, 'हिन्दी.', 960, 640, 360, t, 9.5, { end: 9.98, whole: 1, w: 700, ls: 0 });
    if (t > 10.2) pop(g, 'Yaar, both.', 960, 640, 390, t, 10.25, { it: 'italic', st: 0.03 });
    if (t > 11.12) { const w = width(g, 'Yaar, both.', font(390, 600, 'G', 'italic'), -13.65); ripple(g, 960 + w / 2 - 46, 618, P(t, 11.12, 11.62), ['#5b4470', '#35284a', '#0e0a14']); }
  } else if (t < 15.62) { // nothing leaves
    const T = t - 11.5, fall = io(P(t, 12.05, 14.0)), left = 1 - fall; g.fillStyle = '#0e0a14'; g.fillRect(0, 0, W, H); const q = g.createRadialGradient(960, 560, 0, 960, 560, 1050); q.addColorStop(0, '#36244f'); q.addColorStop(1, '#0e0a1400'); g.fillStyle = q; g.fillRect(0, 0, W, H);
    const inn4 = out(P(t, 11.5, 12.5)), tilt = lerp(0.5, 0.98, inn4); cam.fov = 35; cam.position.set(Math.sin(T * 0.16) * 2.4, lerp(4, 9.6, tilt), lerp(9, 10.4, inn4)); cam.up.set(0, 1, 0); cam.lookAt(0, 0.2, 0); cam.updateProjectionMatrix();
    let n = 0; for (let r = 0; r < RN; r++) for (let i = 0; i < RC; i++) {
      const a = (i / RC) * 6.2832 + r * 0.03, R = 3.3 + r * 0.46, born = P(T, 0.02 + (i / RC) * 0.45 + r * 0.03, 0.3 + (i / RC) * 0.45 + r * 0.03), gate = clamp((left - ((i / RC + r * 0.03) % 1) * 0.86) / 0.14), v = 0.25 + 0.75 * Math.abs(Math.sin(a * 5 + T * 3.4 + r) * Math.cos(a * 3 - T * 2.2)); const h = 0.05 + born * gate * v * (1.55 - r * 0.12);
      M4.position.set(Math.cos(a) * R, h / 2, Math.sin(a) * R); M4.scale.set(1, h, 1); M4.updateMatrix(); ring.setMatrixAt(n, M4.matrix); K.set(['#ff7a3d', '#ff9a5c', '#ff8fb8', '#e48cf0', '#b98bff', '#8f7bff'][r]); K2.set(t > 14 ? '#5fd3bd' : '#4a3a5e'); const pulse = t > 14 ? Math.exp(-(((t - 14) * 9 - r) ** 2)) : 0; ring.setColorAt(n++, K2.lerp(K, gate * born).multiplyScalar(0.9 + pulse * 1.6));
    }
    ring.instanceMatrix.needsUpdate = ring.instanceColor.needsUpdate = true; gl.render(s4, cam); gx.clearRect(0, 0, W, H); gx.filter = 'blur(9px)'; gx.drawImage(gl.domElement, 0, 0, W / 4, H / 4); g.globalCompositeOperation = 'lighter'; g.globalAlpha = 0.85; g.drawImage(glow, 0, 0, W, H); g.globalCompositeOperation = 'source-over'; g.globalAlpha = 1; g.drawImage(gl.domElement, 0, 0);
    const num = Math.round(9999 * (1 - io(P(Math.floor(t * 30 + 1e-6) / 30, 12.05, 14.0)))).toLocaleString('en'), a4 = P(t, 11.75, 12.0), big = 1 + 0.34 * spring(t - 14.0, 2.4, 0.4); g.save(); g.globalAlpha = a4; g.translate(960, 560); g.save(); g.scale(big, big); g.shadowColor = 'rgba(255,190,150,.55)'; g.shadowBlur = 46; g.font = font(210, 800, 'F'); g.fontVariantNumeric = 'tabular-nums'; g.textAlign = 'center'; g.fillStyle = '#fff'; g.letterSpacing = '-9px'; g.fillText(num, -4, 40); g.restore(); text(g, 'bytes of your voice sent to the cloud', 0, 122, font(38, 500, 'F'), '#e9dff2', 'center'); g.restore();
    if (t > 15.05) ripple(g, 960, 540, P(t, 15.05, 15.62), [C.hot, C.peach, '#ffe9d3']);
  } else if (t < 18.42) { // music
    const T = t - 15.5, go = inn(P(t, 18.08, 18.42)); blobs(g, '#ffe9d3', [[300, 900, 900, '#ffc08e'], [1750, 140, 760, '#e0c4fb'], [1650, 1000, 600, '#ffd3e2']], t); front(); const p = spring(T - 0.02, 1.5, 0.62), o = spring(T - 0.38, 1.7, 0.62);
    g.save(); g.translate(-go * 2600, 0); shade(600, 985, 620, 0.32 * clamp(p)); g.restore();
    const dx = -go * 14; sleeve.scale.setScalar(0.84); disc.scale.setScalar(0.84); sleeve.position.set(lerp(-9, -2.95, p) + dx, 0.12, -0.35); sleeve.rotation.set(-0.12, 0.42 + Math.sin(T * 1.4) * 0.05, 0.05); disc.position.set(lerp(-9, -2.95 + 1.28 * o, p) + dx, 0.16, -0.1 + 0.12 * o); disc.rotation.set(-0.12, 0.42 + Math.sin(T * 1.4) * 0.05, 0); disc.children.forEach((m, i) => { if (i) m.rotation.z = -T * 3.5; else m.rotation.set(Math.PI / 2, -T * 3.5, 0); }); if (o > 0) disc.position.z = 0.02;
    const q = spring(T - 0.75, 2.2, 0.55); place(pill5, 1420, 880 + (1 - q) * 380); pill5.position.x += dx; pill5.visible = T > 0.75; pill5.scale.setScalar(0.33); pill5.rotation.set(0, Math.sin(T * 1.5) * 0.12, 0); pill5.beat(t * 1.2, 1); shot(s5);
    g.save(); g.translate(-go * 2600, 0); pop(g, 'Your music', 1420, 420, 160, t, 15.85); pop(g, 'keeps playing.', 1420, 582, 160, t, 16.18, { it: 'italic', dot: C.hot });
    const v = P(t, 16.6, 16.8); g.globalAlpha = v; text(g, 'Volume', 1148, 702, font(36, 600, 'F'), C.ink); text(g, 'untouched', 1692, 702, font(36, 600, 'F'), C.soft, 'right'); box(g, 1148, 726, 544, 16, 8, 'rgba(27,20,36,.16)'); box(g, 1148, 726, 410, 16, 8, C.ink); g.restore();
  } else if (t < 25.62) { // seven features, one every two beats
    const T = t - T6; blobs(g, '#efe3fb', [[200, 200, 900, '#ffd9bd'], [1700, 900, 900, '#cdb0f5'], [1000, 1000, 600, '#cdebe4']], t); const at = (i) => FEATURES[clamp(i, 0, N6 - 1)].m, i = clamp(Math.floor(T), 0, N6 - 1), f = T - i, p = i === 0 ? out(P(T, -0.08, 0.34)) : io(P(f, -0.02, 0.36)), A = i === 0 ? null : at(i - 1), B = at(i);
    const n = (m) => new THREE.Vector3(0, 0, 1).applyQuaternion(m.quaternion).multiplyScalar(7.35 - f * 0.32).add(m.position), eye = A ? n(A).lerp(n(B), p) : n(B).add(new THREE.Vector3(-13 * (1 - p), 0, 0)), look = A ? A.position.clone().lerp(B.position, p) : B.position.clone().add(new THREE.Vector3(-13 * (1 - p), 0, 0)); eye.z += Math.sin(p * Math.PI) * (A ? 2.6 : 0);
    cam.fov = 35; cam.up.set(Math.sin(p * Math.PI) * 0.09 * (i % 2 ? 1 : -1), 1, 0); cam.position.copy(eye); cam.lookAt(look); cam.updateProjectionMatrix();
    FEATURES.forEach((F, j) => { F.m.visible = Math.abs(j - i) < 3; if (F.m.visible) paintCard(F, j > i ? 0 : j < i ? 1.2 : f - 0.12); }); shot(s6);
    if (t > 25.2) ripple(g, 960, 560, P(t, 25.2, 25.62), [C.lilac, C.sun, C.paper]);
  } else if (rust) {
    const T = t - 25.5; blobs(g, C.paper, [[1700, 160, 900, '#ffc4a0'], [300, 980, 800, '#f7d3bd'], [1100, 1000, 560, '#e3cffb']], t); front(); const p = spring(T + 0.02, 1.5, 0.66), go = inn(P(t, 27.2, 27.62));
    gears.position.set(lerp(10, 2.25, p), 0.62, -0.4); gears.rotation.set(-0.34, -0.42 + T * 0.09, 0.06); gears.scale.setScalar(0.8 + T * 0.03); gears.list.forEach((m) => m.turn(T * 26 + go * 14)); shot(sR);
    pop(g, 'Built', 150, 500, 280, t, 25.72, { al: 'left' }); pop(g, 'in Rust.', 150, 755, 280, t, 25.98, { al: 'left', dot: C.hot }); slide(g, T - 0.9, () => text(g, 'Native on Apple silicon.', 160, 868, font(58, 600, 'F'), C.soft), 50);
    if (t > 27.2) ripple(g, 960, 560, P(t, 27.2, 27.62), ['#c2491d', C.peach, C.paper]);
  } else if (t < 28.62) { // free
    const T = t - 25.5; blobs(g, C.paper, [[250, 180, 700, '#ffe0c8'], [1720, 950, 760, '#ead9fc']], t); front(); cam.position.z = 9 + T * 0.25;
    const a = spring(T - 0.12, 1.6, 0.6); for (let j = 3; j > 0; j--) for (const s of [-1, 1]) { g.save(); g.globalAlpha = 0.11 - j * 0.022; const q = spring(T - 0.3 - j * 0.05, 1.8, 0.6); g.translate(0, s * j * 172 * q); if (T > 0.3) text(g, 'Free & open source', 960, 610, font(212), C.ink, 'center'); g.restore(); }
    bits.forEach((m, j) => { const p = spring(T - 0.02 - (j % 7) * 0.018, 1.35, 0.66); m.position.copy(m.to).multiplyScalar(p); m.position.y += Math.sin(T * 1.7 + j) * 0.09; m.scale.setScalar(m.k * clamp(p, 0.001, 2)); m.rotation.set(m.spin[0] * 1.1 + Math.sin(T * 1.5 + j) * 0.28 + (1 - p) * 4, m.spin[1] * 1.3 + Math.sin(T * 1.2 + j * 2) * 0.35 + (1 - p) * 5, m.spin[2] * 0.9 + m.spin[2] * T * 0.6); m.beat?.(t, 1); });
    shot(s7); pop(g, 'Free & open source.', 960, 610, 212, t, 25.62, { dot: C.hot, st: 0.024 }); void a;
    if (t > 28.1) ripple(g, 960, 560, P(t, 28.1, 28.62), [C.sun, C.peach, C.hot]);
  } else { // end card
    const T = t - 28.5; g.fillStyle = C.hot; g.fillRect(0, 0, W, H); for (let i = 0; i < 7; i++) { g.strokeStyle = 'rgba(255,255,255,.12)'; g.lineWidth = 3; g.beginPath(); g.arc(960, 400, (T * 90 + i * 230) % 1610, 0, 7); g.stroke(); }
    front(); const p = spring(T - 0.08, 1.7, 0.55); pill.visible = T > 0.08; key.visible = false; pill.position.set(0, 0.98 + (1 - p) * 3, 0); pill.scale.setScalar(0.5 * clamp(p, 0.01, 2)); pill.rotation.set((1 - p) * 3, Math.sin(T * 1.2) * 0.16, 0); pill.beat(t * 1.15, 1); shot(s1);
    pop(g, 'Open Wispr', 960, 745, 236, t, 28.86, { f: 'F', w: 800, ls: 0.05 });
    slide(g, T - 0.95, () => text(g, 'Free dictation for Mac', 960, 860, font(64, 600, 'F'), C.ink, 'center'), 50);
    slide(g, T - 1.5, () => text(g, 'An independent project. Not affiliated with Wispr Flow.', 960, 1056, font(27, 500, 'F'), C.ink, 'center'), 20);
    slide(g, T - 1.25, () => { const F = font(46, 600, 'F'), s = 'github.com/JayDev-27/openwispr', w = width(g, s, F); box(g, 960 - w / 2 - 38, 918, w + 76, 92, 46, C.ink); text(g, s, 960, 979, F, C.peach, 'center'); }, 50);
  }
}

/* ---------- output: average several moments per frame for real motion blur, then add a little grain ---------- */
const canvas = document.querySelector('#out'), o = canvas.getContext('2d');
const noise = mk(512, 512); { const n = noise.getContext('2d'), d = n.createImageData(512, 512); for (let i = 0; i < d.data.length; i += 4) { const v = rnd(i * 0.37) * 255; d.data[i] = d.data[i + 1] = d.data[i + 2] = v; d.data[i + 3] = 255; } n.putImageData(d, 0, 0); }
export function frame(i, samples = 8) {
  const T = i / FPS - OPEN - T6; if (samples >= 8 && T > -0.1 && T < N6 && (T % 1 < 0.42 || T < 0)) samples = 22; // the camera is flying between cards
  o.globalCompositeOperation = 'source-over';
  for (let s = 0; s < samples; s++) { draw((i + (s / samples) * 0.62) / FPS); o.globalAlpha = 1 / (s + 1); o.drawImage(stage, 0, 0); }
  o.globalAlpha = 0.045; o.globalCompositeOperation = 'overlay'; o.save(); o.translate(-rnd(i) * 256, -rnd(i + 0.5) * 256); o.fillStyle = o.createPattern(noise, 'repeat'); o.fillRect(0, 0, W + 256, H + 256); o.restore(); o.globalAlpha = 1; o.globalCompositeOperation = 'source-over';
}
window.film = { frame, FPS, LENGTH, canvas }; window.ready = true;
