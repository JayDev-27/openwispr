const $ = (s) => document.querySelector(s), still = matchMedia('(prefers-reduced-motion: reduce)');
const near = (el, f) => new IntersectionObserver((e) => f(e[0].isIntersecting), { rootMargin: '80px' }).observe(el);

/* words run along the ribbon: spoken on the left, written on the right */
const RAW = 'umm hey so can we uh move the design review to um thursday at four question mark the mockups are not ready yet uh tell maya i’ll send them tonight ';
const CLEAN = 'Hey, can we move the design review to Thursday at four? The mockups aren’t ready yet. Tell Maya I’ll send them tonight.   ';
const lanes = [[$('#raw'), RAW], [$('#clean'), CLEAN]].map(([el, t]) => { el.textContent = t.repeat(4); return { el, n: t.length }; });
const bars = $('.ribbon .bars'); bars.innerHTML = '<i></i>'.repeat(13);
let on = true, run = 0, prev = 0;
const lay = () => lanes.forEach((l) => { l.w = l.el.getSubStringLength(0, l.n); });
function flow(now) {
  if (!on || still.matches) return;
  run += Math.min(50, now - prev) * 0.055; prev = now;
  for (const l of lanes) l.el.setAttribute('startOffset', -l.w + (run % l.w));
  [...bars.children].forEach((b, i) => { const k = 1 - Math.abs(i - 6) / 8; b.style.transform = `scaleY(${0.12 + k * 0.78 * Math.abs(Math.sin(now / 210 + i * 0.9) * Math.sin(now / 370 + i * 0.4))})`; });
  requestAnimationFrame(flow);
}
document.fonts.ready.then(() => { lay(); lanes.forEach((l) => l.el.setAttribute('startOffset', -l.w / 2)); near($('.ribbon'), (v) => { on = v; if (v) { prev = performance.now(); requestAnimationFrame(flow); } }); });

/* hold-to-talk demo */
const LINES = [['um yes tomorrow at uh ten works for me', 'Yes, tomorrow at ten works for me.'], ['haan bilkul uh kal subah milte hain', 'Haan bilkul, kal subah milte hain.'], ['yeah can you uh bring the blue folder question mark', 'Yeah, can you bring the blue folder?']];
const key = $('#key'), said = $('#said'); let turn = 0, timer = 0, words = 0, held = false, began = 0;
const show = () => { said.innerHTML = LINES[turn][0].split(' ').slice(0, words).map((w) => `<span class="${/^(um|uh)$/.test(w) ? 'um' : 'w'}">${w}</span>`).join(' ') || '<span class="ph">Listening…</span>'; };
function down() { if (held) return; held = true; began = performance.now(); words = 0; key.classList.add('down'); show(); clearInterval(timer); timer = setInterval(() => { if (words < LINES[turn][0].split(' ').length) { words++; show(); } }, 190); }
function up() {
  if (!held) return; held = false;
  const wait = Math.max(0, 1700 - (performance.now() - began)); // a quick tap still shows the whole idea
  setTimeout(() => { if (held) return; clearInterval(timer); key.classList.remove('down'); said.textContent = LINES[turn][1]; turn = (turn + 1) % LINES.length; }, wait);
}
key.addEventListener('pointerdown', (e) => { key.setPointerCapture(e.pointerId); down(); }); for (const t of ['pointerup', 'pointercancel']) key.addEventListener(t, up);
key.addEventListener('contextmenu', (e) => e.preventDefault());
key.addEventListener('keydown', (e) => { if (e.key === ' ' || e.key === 'Enter') { e.preventDefault(); if (!e.repeat) down(); } }); key.addEventListener('keyup', up); key.addEventListener('blur', up);
let seen = false; near($('#try'), (v) => { seen = v; });
addEventListener('keydown', (e) => { if (e.code === 'AltRight' && seen && !e.repeat) down(); }); addEventListener('keyup', (e) => { if (e.code === 'AltRight') up(); });

document.querySelectorAll('[data-tone]').forEach((b) => b.addEventListener('click', () => { document.querySelectorAll('[data-tone]').forEach((x) => x.setAttribute('aria-pressed', x === b)); $('#tone').textContent = b.dataset.tone; }));
const belt = $('.belt div'); belt.innerHTML += belt.innerHTML;

/* counts down to nothing */
const n = $('#count'); let counted = false;
new IntersectionObserver((e, o) => { if (!e[0].isIntersecting || counted || still.matches) return; counted = true; o.disconnect(); const t0 = performance.now(); const tick = (t) => { const p = Math.min(1, (t - t0) / 1500); n.textContent = Math.round(999 * (1 - p) ** 3); if (p < 1) requestAnimationFrame(tick); }; requestAnimationFrame(tick); }, { threshold: 0.6 }).observe(n);

// The film loops silently while it's on screen. A click pauses it, and reduced motion keeps the still.
const film = $('.film video'); let paused = false; film.muted = true;
const roll = (on) => (on && !paused && !still.matches ? film.play().catch(() => {}) : film.pause());
near(film, roll); film.addEventListener('click', () => { paused = !film.paused; paused ? film.pause() : film.play(); });

// The footer logo wakes up as five dots, bounces like a voice, then settles into the W. Hover or tap to replay.
{
const beat = $('.beat'), bars = [...beat.children].map((el, i) => { const a = +el.getAttribute('y1'), b = +el.getAttribute('y2'), m = 217; return { el, wait: [140, 60, 0, 60, 140][i], keys: [[m, m], ...[[75, 45, 70], [130, 60, 95], [165, 135, 80], [115, 70, 110], [60, 125, 65]][i].map((h) => [m - h, m + h]), [a, b]] }; });
const STEP = 430, soft = (p) => p * p * (3 - 2 * p), settle = (p) => 1 - (1 - p) ** 4; let run = 0;
const dance = () => {
  if (run || still.matches) return; const t0 = performance.now();
  const tick = (t) => {
    let busy = false;
    for (const { el, wait, keys } of bars) {
      const n = keys.length - 1, q = Math.max(0, t - t0 - wait) / STEP, i = Math.min(n - 1, Math.floor(q)), last = i === n - 1, p = Math.min(1, last ? (q - i) / 1.6 : q - i), k = last ? settle(p) : soft(p);
      [0, 1].forEach((j) => el.setAttribute(j ? 'y2' : 'y1', keys[i][j] + (keys[i + 1][j] - keys[i][j]) * k)); if (!last || p < 1) busy = true;
    }
    run = busy ? requestAnimationFrame(tick) : 0;
  };
  run = requestAnimationFrame(tick);
};
new IntersectionObserver((e) => e[0].isIntersecting && dance(), { threshold: .5 }).observe(beat);
$('.word').addEventListener('pointerenter', dance); $('.word').addEventListener('click', dance);
}
