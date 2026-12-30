import { ICONS, MARKS } from './icons.js';
import { createSetup } from './setup.js';

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (s, r = document) => r.querySelector(s);
const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]);
const icon = (n) => `<svg class="i" viewBox="0 0 24 24" aria-hidden="true">${ICONS[n]}</svg>`;
const LOGO = '<svg viewBox="0 0 564 435" fill="currentColor" aria-hidden="true"><rect x="0" y="0" width="92" height="300" rx="46"/><rect x="118" y="165" width="92" height="270" rx="46"/><rect x="236" y="70" width="92" height="230" rx="46"/><rect x="354" y="165" width="92" height="270" rx="46"/><rect x="472" y="0" width="92" height="300" rx="46"/></svg>';
const DAY = 864e5;
const startOf = (t) => new Date(t).setHours(0, 0, 0, 0);
const today = () => startOf(Date.now());
const addDays = (t, n) => { const d = new Date(t); d.setDate(d.getDate() + n); return +d; };
const clock = (t) => { const d = new Date(t), h = d.getHours(); return `${h % 12 || 12}:${String(d.getMinutes()).padStart(2, '0')}${h < 12 ? 'am' : 'pm'}`; };
const short = (n) => (n < 1000 ? String(n) : n < 1e6 ? (n / 1000).toFixed(n < 1e5 ? 1 : 0).replace(/\.0$/, '') + 'K' : (n / 1e6).toFixed(1) + 'M');
const plural = (n, w) => `${n.toLocaleString('en')} ${w}${n === 1 ? '' : 's'}`;
const dayName = (t) => { const n = Math.round((today() - startOf(t)) / DAY); return n === 0 ? 'Today' : n === 1 ? 'Yesterday' : new Date(t).toLocaleDateString('en', { weekday: 'long', month: 'long', day: 'numeric' }); };
const size = (b) => (b > 1e9 ? (b / 1e9).toFixed(1) + ' GB' : Math.round(b / 1e6) + ' MB');

let B; // everything boot() returns
let page = 'home';
let ui = { notesTab: 'today', find: null, limit: 100, tab: 'personal', q: null, sort: 'new', note: {}, set: 'general', setq: '', langq: '', recording: '', progress: {}, hero: localStorage.hero !== 'off' };
let player;

const HINGLISH = { id: 'hinglish', name: 'Hinglish', own: 'Hindi and English mixed, in Roman letters', pack: 'hinglish' };
const lang = (id) => (id === 'hinglish' ? HINGLISH : B.languages.find((l) => l.id === id));
const langName = () => (B.settings.language === 'detect' ? 'Detect automatically' : lang(B.settings.language).name);
const detectable = () => B.settings.languages.filter((l) => l !== 'hinglish').length > 1;
const key = () => B.keys.find((k) => k.id === B.settings.hotkey) || B.keys[0];
const kbd = () => `<span class="kbd">${esc(key().symbol)} ${esc(key().label)}</span>`;
const PROFILES = [
  ['auto', 'Automatic', 'Coding in editors and terminals, Prompting in AI apps, Normal everywhere else.', 'wand-sparkles', ''],
  ['normal', 'Normal', 'Clean text, as you said it.', 'style', 'Hi Raj, the build is ready.'],
  ['coding', 'Coding', 'Writes symbols, camelCase and tech names.', 'hash', 'Call getUserName() in the API'],
  ['prompting', 'Prompting', 'Drops filler and lays out your prompt in sections.', 'notetaker', 'Role: Senior engineer.\n\nTask: Find the cause.'],
];
const activeModel = () => lang(B.settings.language === 'detect' ? B.settings.languages.find((l) => l !== 'hinglish') : B.settings.language).pack;
const model = (id) => B.models.find((m) => m.id === id);

function toast(t) { const e = $('#toast'); e.textContent = t; e.classList.add('on'); clearTimeout(toast.t); toast.t = setTimeout(() => e.classList.remove('on'), 2600); }
async function call(cmd, args) { try { return await invoke(cmd, args); } catch (e) { toast(String(e)); throw e; } }
async function save(patch) {
  try { await call('set_settings', { patch }); Object.assign(B.settings, patch); } catch { /* the toast explains */ }
  theme(); render(); if ($('.modal')) settings(); setup.draw();
}
function theme() {
  const t = B.settings.theme;
  document.documentElement.dataset.theme = t === 'system' ? (matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light') : t;
  document.documentElement.style.zoom = B.settings.zoom / 100;
}

/* ---------- frame ---------- */
const NAV = [['home', 'Home', 'layout-grid'], ['notetaker', 'Notetaker', 'notetaker'], ['insights', 'Insights', 'insights'], ['dictionary', 'Dictionary', 'book-text'], ['snippets', 'Snippets', 'scissors'], ['style', 'Style', 'style'], ['transforms', 'Transforms', 'wand-sparkles'], ['scratchpad', 'Scratchpad', 'sticky-note']];
const steps = () => [
  ['mic', 'Allow microphone', B.mic === 3], ['ax', 'Allow Accessibility', B.accessibility],
  ['model', 'Get speech model', !!model(activeModel())?.installed], ['try', 'Try a dictation', B.hasDictated],
];
function frame() {
  const dark = document.documentElement.dataset.theme === 'dark', todo = steps().filter((s) => !s[2]);
  $('#top').innerHTML = `<button class="ib" data-a="sidebar" aria-label="Toggle sidebar">${icon('panel-left')}</button><div class="sp" data-tauri-drag-region></div>
    <button class="tag" data-a="settings" data-v="models">Runs on this Mac</button>
    <button class="ib" data-a="theme" aria-label="Switch to ${dark ? 'light' : 'dark'} theme">${icon(dark ? 'sun' : 'moon')}</button>
    <button class="ib" data-a="bell" aria-label="Status">${icon('bell')}${todo.slice(0, 3).some((s) => s[0] !== 'try') ? '<i class="dot"></i>' : ''}</button>
    <button class="ib" data-a="me" aria-label="Account">${icon('circle-user-round')}</button>`;
  const link = ([id, n, i]) => `<button class="nav" data-a="go" data-v="${id}" ${page === id ? 'aria-current="page"' : ''}>${icon(i)}${n}</button>`;
  const s = steps(), done = s.filter((x) => x[2]).length;
  $('#side').innerHTML = `<div class="brand">${LOGO}<span>Open Wispr</span></div>${NAV.map(link).join('')}
    ${done < s.length ? `<div class="setup"><b>Set up Open Wispr</b><div class="prog"><i style="width:${(done / s.length) * 100}%"></i></div>${s.map((x) => `<button class="step ${x[2] ? 'done' : ''}" data-a="step" data-v="${x[0]}" ${x[2] ? 'disabled' : ''}>${x[1]}</button>`).join('')}</div>` : ''}
    <div class="foot"><button class="nav" data-a="settings" data-v="general">${icon('settings')}Settings</button><button class="nav" data-a="help">${icon('circle-question-mark')}Help</button></div>`;
}
let turn = 0;
async function render() {
  frame();
  const mine = ++turn, html = await PAGES[page]();
  if (mine !== turn) return; // a newer render started while this one was loading
  const p = $('#page'), y = p.scrollTop, f = document.activeElement?.id, sel = document.activeElement?.selectionStart;
  p.innerHTML = html;
  p.scrollTop = y;
  if (f && $('#' + f)) { $('#' + f).focus(); try { $('#' + f).setSelectionRange(sel, sel); } catch { /* not a text field */ } }
}
async function go(id) {
  const fresh = id === 'scratchpad' && page !== id && B.settings.scratch_open === 'new';
  page = PAGES[id] ? id : 'home'; ui.q = null; ui.find = null; $('#page').scrollTop = 0;
  if (fresh) { const top = (await call('notes', { kind: 'scratch' }))[0]; ui.note.scratch = top && !top.title && !top.body ? top.id : await call('save_note', { kind: 'scratch', id: null, title: '', body: '' }); }
  render();
}

/* ---------- pages ---------- */
function summary(rows, notes) {
  const days = new Map();
  let words = 0, ms = 0, timed = 0;
  for (const [ts, w, m] of rows) { words += w; if (m > 1500 && w > 2) { ms += m; timed += w; } const d = startOf(ts); days.set(d, (days.get(d) || 0) + w); }
  const sorted = [...days.keys()].sort((a, b) => a - b), runs = [];
  for (const d of sorted) { const r = runs.at(-1); if (r && addDays(r.end, 1) === d) { r.end = d; r.n++; } else runs.push({ end: d, n: 1 }); }
  const last = runs.at(-1), live = last && last.end >= addDays(today(), -1);
  return { days, words, wpm: ms ? Math.round(timed / (ms / 60000)) : 0, streak: live ? last.n : 0, best: Math.max(0, ...(live ? runs.slice(0, -1) : runs).map((r) => r.n)), noteMs: notes.reduce((a, n) => a + n.ms, 0) };
}
function row(d) {
  const acts = d.status === 'ok' ? `<div class="acts">
      ${d.audio ? `<button class="ib" data-a="play" data-id="${d.id}" aria-label="Play recording">${icon(player?.id === d.id ? 'pause' : 'play')}</button>` : ''}
      <button class="ib" data-a="copy" data-t="${esc(d.text)}" aria-label="Copy">${icon('copy')}</button>
      <button class="ib ${d.flagged ? 'flagged' : ''}" data-a="flag" data-id="${d.id}" data-on="${d.flagged ? '' : 1}" aria-label="${d.flagged ? 'Remove flag' : 'Flag a mistake'}">${icon('flag')}</button>
      <button class="ib" data-a="more" data-id="${d.id}" data-audio="${d.audio ? 1 : ''}" data-info="${esc(`${d.app || 'Unknown app'} · ${(d.latency / 1000).toFixed(2)} s after release`)}" aria-label="More">${icon('ellipsis')}</button></div>`
    : `<div class="acts"><button class="ib" data-a="drop" data-id="${d.id}" aria-label="Delete">${icon('trash-2')}</button></div>`;
  const text = d.status === 'ok' ? `<div class="tx" dir="auto">${esc(d.text)}</div>`
    : `<div class="tx off">${d.status === 'dismissed' ? 'This transcription was dismissed.' : "This one couldn't be transcribed."} ${d.audio ? `<button class="link" data-a="redo" data-id="${d.id}">${d.status === 'dismissed' ? 'Recover' : 'Try again'}</button>` : ''}</div>`;
  return `<div class="d"><time>${clock(d.ts)}</time>${text}${acts}</div>`;
}
const meet = (m) => { const min = Math.round((m.start - Date.now()) / 6e4); return `<div class="nrow"><div class="tile">${icon('calendar-days')}</div><div class="t"><div>${esc(m.title || 'Untitled')}</div><p>${startOf(m.start) === today() ? '' : new Date(m.start).toLocaleDateString('en', { weekday: 'long' }) + ', '}${clock(m.start)} – ${clock(m.end)}${min > 0 && min < 60 ? ` · in ${min} min` : min <= 0 ? ' · now' : ''}</p></div>${min <= 10 ? '<button class="btn line" data-a="note">Take notes</button>' : ''}</div>`; };
const soon = () => B.meetings.filter((m) => m.end > Date.now());
const PAGES = {
  async home() {
    const [list, rows, notes] = await Promise.all([call('dictations', { from: 0, to: Date.now() + DAY, q: ui.find || '', limit: ui.limit }), call('stats'), call('notes', { kind: 'notes' })]);
    const s = summary(rows, notes), tn = notes.filter((n) => (n.ts >= today()) === (ui.notesTab === 'today')).slice(0, 3);
    const groups = new Map();
    for (const d of list) { const k = startOf(d.ts); groups.set(k, [...(groups.get(k) || []), d]); }
    if (!ui.find && !groups.has(today())) groups.set(today(), []);
    const search = ui.find === null ? `<button class="ib" data-a="find" aria-label="Search dictations">${icon('search')}</button>` : `<input class="find" id="find" type="search" placeholder="Search dictations" value="${esc(ui.find)}" data-i="find">`;
    const blocks = [...groups].sort((a, b) => b[0] - a[0]).map(([k, v], i) => `<div class="lhead"><span class="label">${k === today() ? 'Today’s dictations' : dayName(k)}</span><small>${i ? '' : 'Transcribed on this Mac'}</small>${i ? '' : search}</div>
      <div class="list">${v.length ? v.map(row).join('') : `<div class="empty"><b>Nothing dictated yet today</b>Hold ${kbd()} in any app and speak. Let go to type it.</div>`}</div>`).join('')
      || `<div class="lhead"><span class="label">Results</span><small></small>${search}</div><div class="list"><div class="empty"><b>No matches</b>Try a different word.</div></div>`;
    return `<div class="wrap"><h1>Welcome back, ${esc(B.settings.name)}</h1><div class="home"><div>
      <div class="card notes-card"><div class="bar"><div class="seg"><button data-a="ntab" data-v="today" aria-pressed="${ui.notesTab === 'today'}">Today</button><button data-a="ntab" data-v="past" aria-pressed="${ui.notesTab === 'past'}">Past</button></div>
        <button class="btn line" data-a="note">${icon(ui.recording === 'note' ? 'square' : 'notetaker')}${ui.recording === 'note' ? 'Stop' : 'Start'}</button></div>
        ${ui.notesTab === 'today' ? soon().filter((m) => startOf(m.start) === today()).slice(0, 2).map(meet).join('') : ''}${tn.length ? tn.map((n) => `<button class="nrow" style="width:100%" data-a="opennote" data-id="${n.id}"><div class="tile">${icon('notetaker')}</div><div class="t"><div>${esc(n.title || 'Untitled')}</div><p>${ui.notesTab === 'past' ? dayName(n.ts) + ', ' : ''}${clock(n.ts)} · ${esc(n.body)}</p></div></button>`).join('')
          : `<div class="nrow"><div class="tile">${icon('mic')}</div><div class="t"><div>${ui.notesTab === 'today' ? 'Record a meeting or a long thought' : 'No earlier notes'}</div><p>Speak as long as you like. It becomes a written note on this Mac.</p></div><button class="btn" data-a="go" data-v="notetaker">Notetaker</button></div>`}
      </div>${blocks}${list.length === ui.limit ? '<div style="text-align:center;margin-top:20px"><button class="btn soft" data-a="older">Show older</button></div>' : ''}</div>
      <aside class="card stats"><div><div class="n">${short(s.words)}<small>total words</small></div><div class="n">${notes.length}<small>${notes.length === 1 ? 'note' : 'notes'} recorded</small></div><div class="n">${s.streak}<small>day streak</small></div></div>
      <div class="free"><b><span>Unlimited</span> words</b><p>No weekly limit and no account. Your voice never leaves this Mac.</p><button class="orange" data-a="settings" data-v="models">Speech models</button></div></aside></div></div>`;
  },
  notetaker: async () => `<div class="wrap" style="margin-bottom:26px"><div class="card notes-card up"><div class="bar"><b>Upcoming meetings</b>${B.settings.calendar ? '' : `<button class="btn line" data-a="calendar">${icon('calendar-days')}Connect calendar</button>`}</div>${B.settings.calendar ? soon().slice(0, 4).map(meet).join('') || '<div class="nrow"><p>Nothing in the next 7 days.</p></div>' : '<div class="nrow"><p>See what’s next, and get notes that are named after your meetings.</p></div>'}</div></div>` + await notebook('notes', 'Notetaker', `<button class="btn" data-a="note">${icon(ui.recording === 'note' ? 'square' : 'notetaker')}${ui.recording === 'note' ? 'Stop recording' : 'Start recording'}</button>`, ['No notes yet', 'Start a recording, talk for as long as you like, and stop when you’re done. Text is saved as you go.']),
  scratchpad: () => notebook('scratch', 'Scratchpad', `<button class="btn" data-a="newpad">${icon('plus')}New page</button>`, ['A place to think out loud', 'Create a page, click into it, and dictate.']),
  async insights() {
    const [rows, notes] = await Promise.all([call('stats'), call('notes', { kind: 'notes' })]);
    const s = summary(rows, notes), t0 = today(), mon = addDays(t0, -((new Date(t0).getDay() + 6) % 7)), first = addDays(mon, -14 * 7);
    let cells = '', months = '', prev = -1;
    for (let w = 0; w < 15; w++) {
      const d = new Date(addDays(first, w * 7));
      if (d.getMonth() !== prev) { if (w < 14) months += `<span style="grid-area:1/${w + 1}">${w === 0 && new Date(addDays(+d, 14)).getMonth() !== d.getMonth() ? '' : d.toLocaleDateString('en', { month: 'short' })}</span>`; prev = d.getMonth(); }
      for (let i = 0; i < 7; i++) { const day = addDays(first, w * 7 + i), n = s.days.get(day) || 0; cells += `<i class="${day > t0 ? 'no' : n > 800 ? 'l4' : n > 400 ? 'l3' : n > 150 ? 'l2' : n ? 'l1' : ''} ${day === t0 ? 'now' : ''}" title="${new Date(day).toLocaleDateString('en', { month: 'short', day: 'numeric' })}: ${plural(n, 'word')}"></i>`; }
    }
    const book = s.words < 500 ? 'A good start.' : s.words < 3000 ? 'You’ve written a long email.' : s.words < 9000 ? 'You’ve written a short story.' : s.words < 40000 ? 'You’ve written a book chapter.' : 'You’ve written a whole book.';
    const h = s.noteMs / 36e5, len = Math.PI * 88, f = Math.min(1, s.wpm / 160);
    const weeks = Array.from({ length: 8 }, (_, i) => { const a = addDays(mon, (i - 7) * 7), z = addDays(a, 7); return [a, rows.reduce((n, r) => n + (r[0] >= a && r[0] < z ? r[1] : 0), 0)]; });
    const apps = new Map(); rows.forEach((r) => apps.set(r[3] || 'Other', (apps.get(r[3] || 'Other') || 0) + r[1]));
    const top = [...apps].sort((a, b) => b[1] - a[1]).slice(0, 5);
    return `<div class="wrap"><div class="head" style="margin-bottom:0"><h1>Insights</h1><button class="sharer" data-a="share" data-t="${esc(`Open Wispr: ${plural(s.words, 'word')} dictated, ${s.wpm} words per minute, ${s.streak}-day streak.`)}" aria-label="Copy a summary to share">
        <svg class="ring" viewBox="0 0 72 72"><defs><path id="c" d="M36 36m-27 0a27 27 0 1 1 54 0a27 27 0 1 1-54 0"/></defs><text><textPath href="#c" textLength="166">SHARE • SHARE • SHARE •</textPath></text></svg>${icon('share')}</button></div>
      <div class="tabs"><button class="tab" aria-selected="true">Your voice</button></div>
      <div class="ins"><div class="card" style="grid-row:span 2">Streak<div class="big">${plural(s.streak, 'day')}</div><small>Previous best: ${plural(s.best, 'day')}</small>${s.streak > s.best && s.streak > 1 ? '<span class="tr">Longest ever!</span>' : ''}
          <div class="heat"><div class="m" style="grid-template-columns:repeat(15,1fr);column-gap:5.5px">${months}</div><div class="g">${cells}</div></div></div>
        <div class="card">Words dictated<div class="big">${s.words.toLocaleString('en')}</div><small>${book}</small>${BOOK}</div>
        <div class="card speed" style="grid-row:span 2;grid-column:3;grid-row:1/3">Dictation speed<svg class="gauge" viewBox="0 0 210 122"><path d="M17 105a88 88 0 0 1 176 0" fill="none" stroke="#2b5450" stroke-width="21" stroke-linecap="round"/>${f ? `<path d="M17 105a88 88 0 0 1 176 0" fill="none" stroke="#9ed9cd" stroke-width="21" stroke-linecap="round" stroke-dasharray="${len * f} 999"/>` : ''}<text x="105" y="82" font-size="33">${s.wpm || '–'}</text><text x="105" y="106" font-size="13.5" style="fill:#a5c4c0;font-weight:450">Words per minute</text></svg>
          <small style="position:absolute;bottom:24px;left:24px;color:#a5c4c0;max-width:none">${s.wpm > 40 ? `${(s.wpm / 40).toFixed(1)}× faster than typing at 40` : 'Dictate a little to see this'}</small></div>
        <div class="card">Hours using Notetaker<div class="big">${h === 0 ? '0' : h < 0.1 ? '<0.1' : h.toFixed(1)}</div><small>${h < 0.1 ? 'Enough time for a song.' : h < 1 ? 'Enough time for an album.' : 'That’s a full playlist.'}</small><span class="tr" style="color:var(--mute);font-weight:450;font-size:13px">${plural(notes.length, 'note')}</span>${DECK}</div></div>
      <h2 style="margin-bottom:14px">Across your apps</h2><div class="two"><div class="card">Words per week${area(weeks)}</div>
        <div class="card">Where you dictate${top.length ? `<div class="rank">${top.map(([a, n]) => `<div><span>${short(n)}</span>${esc(a)}<i style="width:${Math.max(3, (n / top[0][1]) * 100)}%"></i></div>`).join('')}</div>` : '<p style="color:var(--mute);margin-top:12px">Apps appear here after your first dictation.</p>'}</div></div></div>`;
  },
  dictionary: () => pairs('dictionary', 'Dictionary', ['Names it should <i>never</i> misspell.', 'Add people, products and jargon. If a word keeps coming out wrong, add what it hears too.', [['“open whisper”', 'Open Wispr'], ['“cube control”', 'kubectl'], ['“new delhi”', 'New Delhi']], 'Add new word']),
  snippets: () => pairs('snippets', 'Snippets', ['The stuff <i>you</i> shouldn’t have to re-type.', 'Save text you type often — an email, intro, or prompt — then say a word to drop it in instantly.', [['“my LinkedIn”', 'https://www.linkedin.com/in/john-doe/'], ['“rewrite prompt”', 'Rewrite this to be more concise…'], ['“intro email”', 'Hey, would love to find some time to chat later…']], 'Add new snippet']),
  style() {
    const T = { personal: ['Personal messages', 'in personal messengers', ['whatsapp', 'telegram', 'discord', 'instagram']], work: ['Work messages', 'in work chat', ['zoom', 'linear', 'notion']], email: ['Email', 'in email apps', ['gmail', 'icloud', 'protonmail']], other: ['Other', 'everywhere else', ['safari', 'googlechrome', 'obsidian', 'xcode']] };
    const C = { whatsapp: '#25d366', telegram: '#29a9eb', discord: '#5865f2', instagram: 'linear-gradient(45deg,#fd5,#ff543e 45%,#c837ab)', zoom: '#0b5cff', linear: '#5e6ad2', notion: '#1a1a1a', gmail: '#ea4335', icloud: '#3693f3', protonmail: '#6d4aff', safari: '#1b88ca', googlechrome: '#4285f4', obsidian: '#7c3aed', xcode: '#147efb' };
    const tabs = `<div class="tabs" role="tablist">${Object.entries(T).map(([k, v]) => `<button class="tab" role="tab" data-a="tab" data-v="${k}" aria-selected="${ui.tab === k}">${v[0]}</button>`).join('')}<button class="tab" role="tab" data-a="tab" data-v="cleanup" aria-selected="${ui.tab === 'cleanup'}">Auto cleanup</button></div>`;
    const cards = (list, cur, act) => `<div class="styles" role="radiogroup">${list.map(([id, n, sub, ex, c]) => `<button class="style" role="radio" aria-checked="${cur === id}" data-a="${act}" data-v="${id}"><div>${n}</div><div>${sub}</div><div class="bub">${ex}</div><div class="av" style="background:${c}">${esc(B.settings.name[0] || 'J')}</div></button>`).join('')}</div>`;
    if (ui.tab === 'cleanup') return `<div class="wrap slim"><div class="head"><h1>Style</h1></div>${tabs}<div class="hero warm"><div><h2>Say it messy, read it clean</h2><p>Cleanup applies everywhere you dictate.</p></div></div>
      ${cards([['none', 'None', 'Exactly what you said', 'Um, so so I think, you know, we should uh ship it.', '#eed7fe'], ['light', 'Light', 'Removes um, uh and hmm', 'So so I think, you know, we should ship it.', '#febaf3'], ['high', 'High', 'Also stutters and filler phrases', 'So I think, we should ship it.', '#7e1b33']], B.settings.cleanup, 'cleanup')}</div>`;
    const t = T[ui.tab];
    return `<div class="wrap slim"><div class="head"><h1>Style</h1></div>${tabs}<div class="hero warm"><div><h2>This style applies ${t[1]}</h2><p>It picks the style from the app you’re typing in.</p></div><div class="apps" aria-hidden="true">${t[2].map((m) => `<span><b style="background:${C[m]}"><svg viewBox="0 0 24 24"><path d="${MARKS[m]}"/></svg></b></span>`).join('')}</div></div>
      ${cards([['formal', 'Formal.', 'Caps + Punctuation', 'Hey, are you free for lunch tomorrow? Let’s do 12 if that works for you.', '#eed7fe'], ['casual', 'Casual', 'Caps + Less punctuation', 'Hey are you free for lunch tomorrow? Let’s do 12 if that works for you', '#febaf3'], ['very_casual', 'very casual', 'No Caps + Less punctuation', 'hey are you free for lunch tomorrow? let’s do 12 if that works for you', '#7e1b33']], B.settings.styles[ui.tab] || 'formal', 'style')}</div>`;
  },
  transforms() {
    return `<div class="wrap slim"><div class="head"><h1>Transforms</h1></div><div class="hero warm"><div><h2>Turn what you say into what you mean</h2><p>These run on every dictation, right before it’s typed.</p></div></div>
      <h2 class="serif sub">Profile</h2><div class="profiles" role="radiogroup" aria-label="Profile">${PROFILES.map(([id, n, about, ic, eg]) => `<button class="profile" role="radio" aria-checked="${B.settings.profile === id}" data-a="profile" data-v="${id}"><span class="pic">${icon(ic)}</span><b>${n}</b><span>${about}</span>${eg ? `<code>${esc(eg)}</code>` : ''}</button>`).join('')}</div>
      <p class="hint">Change it by voice too: say “switch to coding profile”, or use the menu bar.</p>
      <h2 class="serif sub">Formatting</h2><div class="card set">
      ${sw('spoken_punctuation', 'Spoken punctuation', 'Say “new line”, “new paragraph”, “question mark”, “full stop” or “purn viram”.')}
      ${sw('lists', 'Smart lists', '“Number 1, … number 2, …” becomes (1), (2). “First point, … next point, …” or “in bullet points” becomes bullets.')}
      ${sw('emoji', 'Spoken emoji', 'Say “fire emoji” to type 🔥, or “describe the fire emoji” to get what it means.')}
      ${sw('trailing_space', 'Space after each dictation', 'So the next one doesn’t run into the last word.')}</div></div>`;
  },
};
async function pairs(kind, title, hero) {
  let list = await call('pairs', { kind });
  const q = (ui.q || '').toLowerCase(), total = list.length;
  list = list.filter((p) => (p.a + ' ' + p.b).toLowerCase().includes(q));
  if (ui.sort === 'az') list.sort((x, y) => (x.a || x.b).localeCompare(y.a || y.b));
  return `<div class="wrap slim"><div class="head"><h1>${title}</h1><button class="btn" data-a="import" data-v="${kind}">Import</button><button class="btn" data-a="pair" data-v="${kind}">Add new</button></div>
    <div class="tabs"><button class="tab" aria-selected="true">All${total ? ` ${total}` : ''}</button><span class="sp"></span>${ui.q === null ? `<button class="ib" data-a="pfind" aria-label="Search">${icon('search')}</button>` : `<input class="find" id="pq" type="search" placeholder="Search" value="${esc(ui.q)}" data-i="q">`}
      <button class="ib" data-a="sort" aria-label="Sort: ${ui.sort === 'az' ? 'A to Z' : 'newest first'}" style="margin-left:-12px">${icon('arrow-up-down')}</button></div>
    ${ui.hero ? `<div class="hero"><button class="x" data-a="hero" aria-label="Dismiss">${icon('x')}</button><h2>${hero[0]}</h2><p>${hero[1]}</p>${hero[2].map(([a, b]) => `<div class="pair"><span class="chip"><i>${a}</i></span><span class="chip">${b}</span></div>`).join('')}<button class="btn" data-a="pair" data-v="${kind}">${hero[3]}</button></div>` : ''}
    <div class="list">${list.length ? list.map((p) => `<div class="item"><div class="v">${p.a ? esc(p.a) + ' <span>→</span> ' : ''}${esc(p.b)}</div><button class="ib" data-a="pair" data-v="${kind}" data-id="${p.id}" data-x="${esc(p.a)}" data-y="${esc(p.b)}" aria-label="Edit">${icon('pencil')}</button><button class="ib" data-a="unpair" data-v="${kind}" data-id="${p.id}" aria-label="Delete">${icon('trash-2')}</button></div>`).join('') : `<div class="empty"><b>${q ? 'No matches' : 'Nothing here yet'}</b>${q ? 'Try a different word.' : kind === 'snippets' ? 'Add a phrase and the text it should become.' : 'Add a word to teach its spelling.'}</div>`}</div></div>`;
}
async function notebook(kind, title, action, none) {
  const list = await call('notes', { kind });
  const cur = list.find((n) => n.id === ui.note[kind]) || list[0];
  ui.note[kind] = cur?.id;
  return `<div class="wrap"><div class="head"><h1>${title}</h1>${action}</div>${cur ? `<div class="list editor"><div class="l">${list.map((n) => `<button data-a="pick" data-v="${kind}" data-id="${n.id}" ${n.id === cur.id ? 'aria-current="true"' : ''}><b>${esc(n.title || 'Untitled')}</b><small>${dayName(n.ts)}, ${clock(n.ts)}${n.ms ? ` · ${Math.max(1, Math.round(n.ms / 60000))} min` : ''}</small></button>`).join('')}</div>
    <div class="r"><div class="bar"><span id="count">${plural(cur.body.split(/\s+/).filter(Boolean).length, 'word')}</span><button class="ib" data-a="copynote" aria-label="Copy">${icon('copy')}</button>${kind === 'notes' ? `<button class="ib" data-a="send" aria-label="Send to an app">${icon('send')}</button>` : ''}<button class="ib" data-a="dropnote" data-v="${kind}" data-id="${cur.id}" aria-label="Delete">${icon('trash-2')}</button></div>
    <input id="nt" value="${esc(cur.title)}" placeholder="Untitled" aria-label="Title" data-i="note" data-v="${kind}" data-id="${cur.id}"><textarea id="nb" placeholder="Click here, hold ${esc(key().symbol)} ${esc(key().label)} and speak" aria-label="Text" data-i="note" data-v="${kind}" data-id="${cur.id}">${esc(cur.body)}</textarea></div></div>`
    : `<div class="list"><div class="empty"><b>${none[0]}</b>${none[1]}</div></div>`}</div>`;
}
function area(w) {
  const W = 700, H = 190, max = Math.max(100, ...w.map((x) => x[1])) * 1.1, X = (i) => 34 + (i * (W - 44)) / (w.length - 1), Y = (v) => H - 24 - (v / max) * (H - 40);
  let p = `M${X(0)} ${Y(w[0][1])}`;
  for (let i = 1; i < w.length; i++) { const m = (X(i - 1) + X(i)) / 2; p += `C${m} ${Y(w[i - 1][1])} ${m} ${Y(w[i][1])} ${X(i)} ${Y(w[i][1])}`; }
  const lab = (t) => new Date(t).toLocaleDateString('en', { month: 'short', day: 'numeric' });
  return `<div class="chart"><svg viewBox="0 0 ${W} ${H}" role="img" aria-label="Words per week for the last 8 weeks">${[0, 0.5, 1].map((k) => { const v = (max / 1.1) * k; return `<line x1="34" x2="${W - 10}" y1="${Y(v)}" y2="${Y(v)}" stroke="var(--line)"/><text x="26" y="${Y(v) + 4}" text-anchor="end" font-size="11" fill="var(--mute)">${short(Math.round(v))}</text>`; }).join('')}
    <path d="${p}L${X(w.length - 1)} ${Y(0)}L${X(0)} ${Y(0)}Z" fill="var(--mint)" opacity=".16"/><path d="${p}" fill="none" stroke="var(--mint)" stroke-width="2"/>
    ${w.map(([t, v], i) => `<text x="${X(i)}" y="${H - 4}" text-anchor="middle" font-size="11" fill="var(--mute)">${i % 2 ? '' : lab(t)}</text><circle cx="${X(i)}" cy="${Y(v)}" r="3" fill="var(--mint)"/><rect x="${X(i) - 40}" y="0" width="80" height="${H}" fill="transparent" data-tip="${lab(t)}: ${plural(v, 'word')}" data-px="${(X(i) / W) * 100}" data-py="${(Y(v) / H) * 100}"/>`).join('')}</svg></div>`;
}
const BOOK = `<svg class="art" viewBox="0 0 145 92" aria-hidden="true"><g transform="rotate(-3 72 50)"><path d="M6 16q30-9 62 0q32-14 34-14h12v8q14 0 22 4q4 2 4 8v60q0 6-6 6H12q-7 0-7-7z" fill="#fffef0"/><path d="M11 22q0-3 3-3v58q28-6 56 2q28-8 58-2V19q5 0 5 4v60q-32-4-62 2q-30-6-60-2z" fill="#1a1a1a"/><path d="M15 20q28-7 55 1v56q-27-7-55-1zM71 21q28-8 56-1v56q-28-6-56 1z" fill="#fffef0" stroke="#1a1a1a" stroke-width="2.4" stroke-linejoin="round"/><path d="M23 32q20-3 39 1M23 43q20-3 39 1M23 54q20-3 39 1M23 65q20-3 39 1M80 45q20-4 39-1M80 56q20-4 39-1M80 67q20-4 39-1M80 34q10-2 17-2" fill="none" stroke="#1a1a1a" stroke-width="2.2" stroke-linecap="round"/><path d="M103 9h12v26l-6-6-6 6z" fill="#ee7352" stroke="#1a1a1a" stroke-width="2.2" stroke-linejoin="round"/></g></svg>`;
const DECK = `<svg class="art" viewBox="0 0 145 100" aria-hidden="true"><g transform="rotate(-3.5 72 50)"><rect x="4" y="7" width="134" height="90" rx="12" fill="#fffef0"/><rect x="10" y="13" width="122" height="78" rx="8" fill="#e9d6fb" stroke="#1a1a1a" stroke-width="2.6"/><circle cx="54" cy="52" r="32" fill="#1a1a1a"/><circle cx="54" cy="52" r="10" fill="#ee7352"/><circle cx="54" cy="52" r="2.4" fill="#fffef0"/><path d="M34 42a22 22 0 0 1 11-10M74 62a22 22 0 0 1-11 10" stroke="#fffef0" stroke-width="2" fill="none" stroke-linecap="round"/><path d="M106 30v34" stroke="#1a1a1a" stroke-width="2.6"/><circle cx="106" cy="27" r="8" fill="#f2a951" stroke="#1a1a1a" stroke-width="2.6"/><rect x="100" y="62" width="12" height="17" rx="2" fill="#f2a951" stroke="#1a1a1a" stroke-width="2.6"/><circle cx="121" cy="80" r="5" fill="#fffef0" stroke="#1a1a1a" stroke-width="2.6"/></g></svg>`;

/* ---------- settings ---------- */
const sw = (k, t, p) => `<div class="r"><div>${t}${p ? `<p>${p}</p>` : ''}</div><button class="sw" role="switch" aria-checked="${!!B.settings[k]}" aria-label="${t}" data-a="toggle" data-v="${k}"></button></div>`;
const change = (a, t, p) => `<div class="r wide"><div>${t}<p>${p}</p></div><button class="btn soft" data-a="${a}" aria-label="Change ${t.toLowerCase()}">Change</button></div>`;
const pick = (k, t, v, i, p) => `<div class="r"><div>${t}${p ? `<p>${p}</p>` : ''}</div><button class="sel" data-a="pickset" data-v="${k}" aria-haspopup="menu" aria-label="${t}">${i ? icon(i) : ''}<span>${v}</span>${icon('chevron-down')}</button></div>`;
const THEMES = { dark: ['Dark', 'moon'], light: ['Light', 'sun'], system: ['System', 'monitor'] };
const KEEP = { 0: 'Never', 1: '1 day', 7: '7 days', 30: '30 days', 365: '1 year' };
const micName = () => (B.settings.mic === 'auto' ? `${B.autoMic ? esc(B.autoMic.name) : 'No microphone'} (recommended)` : esc(B.mics.find((m) => m.uid === B.settings.mic)?.name || 'Disconnected mic, using the recommended one'));
const row2 = (t, p, btn) => `<div class="r wide"><div>${t}${p ? `<p>${p}</p>` : ''}</div>${btn}</div>`;
const act = (a, v, t, c = 'soft') => `<button class="btn ${c}" data-a="${a}" data-v="${v}">${t}</button>`;
const mark = (m, bg, fg = '#fff') => `<b class="mk" style="background:${bg};color:${fg}"><svg viewBox="0 0 24 24" aria-hidden="true">${m}</svg></b>`;
const path = (n) => `<path d="${MARKS[n]}"/>`;
const app = (m, t, p, btn) => `<div class="card conn"><div><div class="nm">${m}${t}</div><p>${p}</p></div>${btn}</div>`;
const yes = (t) => `<span class="yes">${icon('check')}${t}</span>`;
const calBtn = (i) => (B.settings.calendar && B.calendar === 3 ? (B.calendars[i] ? yes('Connected') : act('link', 'accounts', 'Add account', 'line')) : act('calendar', '', 'Connect', 'line'));
const sendBtn = (k) => (B.settings.connectors.includes(k) ? act('connector', k, 'Disconnect', 'line') : act('connector', k, 'Connect', 'line'));
const mcpBtn = (k, n) => (B.mcp.includes(k) ? yes('Added') : act('mcp', k, `Add to ${n}`, 'line'));
const SETS = {
  general: ['General', 'sliders-horizontal', () => `<div class="card set">${change('hotkey', 'Shortcuts', `Hold ${kbd()} and speak. Double-tap to go hands-free.`)}${change('mics', 'Microphone', micName())}${change('langs', 'Language', langName())}
    ${pick('theme', 'Theme', THEMES[B.settings.theme][0], THEMES[B.settings.theme][1])}${pick('zoom', 'Zoom', B.settings.zoom + '%', '', 'Make text and controls bigger or smaller')}</div>`],
  languages: ['Languages', 'languages', () => {
    const on = B.settings.languages, all = [HINGLISH, ...B.languages], q = ui.langq.trim().toLowerCase();
    const hit = all.filter((l) => !q || `${l.name} ${l.own}`.toLowerCase().includes(q)), mine = q ? [] : on.map(lang), rest = hit.filter((l) => q || !on.includes(l.id));
    return `<p class="lead">Turn on the languages you speak. Each one is a small download that then works without the internet.</p>
    <div class="card set">${row2('Dictate in', B.settings.language === 'detect' ? 'Listens for any language you turned on, except Hinglish' : detectable() ? 'Or let Open Wispr notice which one you’re speaking' : 'Turn on two or more below to switch between them', `<button class="sel" data-a="langs" aria-haspopup="menu" aria-label="Dictate in"><span>${langName()}</span>${icon('chevron-down')}</button>`)}</div>
    <label class="lq">${icon('search')}<input id="langq" type="search" placeholder="Search ${all.length} languages and variants" value="${esc(ui.langq)}" data-i="langq" aria-label="Search languages"></label>
    ${mine.length ? `<h2>Turned on</h2><div class="card set langs">${mine.map(langRow).join('')}</div><h2>All languages</h2>` : ''}<div class="card set langs">${rest.map(langRow).join('') || '<div class="r"><div>No language by that name</div></div>'}</div>`;
  }],
  system: ['System', 'laptop', () => `<h2 style="margin-top:0">App settings</h2><div class="card set">${sw('launch_at_login', 'Launch app at login')}${sw('show_bar', 'Show Flow Bar at all times')}${pick('bar_position', 'Flow Bar position', { bottom: 'Bottom', left: 'Left', right: 'Right' }[B.settings.bar_position], '', 'You can also drag it')}${sw('show_dock', 'Show app in dock')}</div>
    <h2>Sound</h2><div class="card set">${sw('sounds', 'Dictation and notification sounds')}${sw('mute_while_dictating', 'Mute all audio while dictating', 'Off means your music plays on, untouched.')}</div>
    <h2>Notifications</h2><div class="card set">${sw('suggestions', 'Suggestions', 'Friendly tips above the Flow Bar, once in a while.')}${sw('announcements', 'Announcements', 'New features or capabilities')}${sw('milestones', 'Milestones', 'Word-count milestones and streaks')}${row2('Preview', 'See what a tip looks like', act('card', 'tip', 'Show a tip'))}</div>
    <h2>Scratchpad</h2><div class="card set">${row2('Scratchpad open behavior', B.settings.scratch_open === 'new' ? 'Start a new page' : 'Resume last note', '<button class="btn soft" data-a="scratchopen">Customize</button>')}</div>
    <h2>Extras</h2><div class="card set">${sw('auto_dictionary', 'Auto-add to dictionary', 'Adds names you correct right after dictating. Checked on this Mac only.')}${sw('email_signature', 'Email auto signature', 'Ends longer dictations in email apps with “Dictated with Open Wispr”')}${sw('creator_mode', 'Creator mode', 'Show “Dictating with Open Wispr” when dictating')}
      <div class="r"><div>Smart Formatting<p>Smart Formatting is in the <button class="link strong" data-a="cleanuptab">Auto cleanup</button> tab.</p></div></div>${row2('Share Open Wispr on LinkedIn', 'Tell your network what you dictate with', act('link', 'linkedin', 'Share'))}</div>
    <h2>Memory</h2><div class="card set">${sw('free_memory', 'Free memory when idle', `Unloads the speech model after 10 minutes. It reloads while you speak. This Mac has ${B.ram} GB.`)}</div>
    <h2>Permissions</h2><div class="card set">${perm('mic', 'Microphone', 'To hear you, only while you dictate', B.mic === 3)}${perm('ax', 'Accessibility', 'To notice the shortcut and type for you', B.accessibility)}</div>
    <h2>Data</h2><div class="card set">${row2('Reset app', 'Puts every setting back to default. Your history, notes and models stay.', '<button class="btn soft" data-a="reset">Reset &amp; restart</button>')}${row2('Setup', 'Go through the first steps again', '<button class="btn soft" data-a="resetup">Run setup</button>')}</div>`],
  notetaker: ['Notetaker', 'notetaker', () => `<div class="card set">${sw('note_shortcut', 'Start with <span class="kbd">⌥ M</span>', 'Press it again to stop. Turn this off if you type µ.')}${sw('meeting_reminders', 'Meeting reminders', 'Offers to take notes a minute before a meeting starts')}${sw('next_meeting_in_bar', 'Show next meeting in menu bar')}</div>
    <h2>Calendar</h2><div class="card set">${row2('Your calendar', B.settings.calendar && B.calendar === 3 ? `Connected. ${B.meetings.length ? plural(B.meetings.length, 'meeting') + ' in the next 7 days' : 'Nothing in the next 7 days'}` : 'See upcoming meetings, and name notes after them', B.settings.calendar && B.calendar === 3 ? '<button class="btn soft" data-a="uncal">Disconnect</button>' : act('calendar', '', 'Connect'))}</div>`],
  code: ['Vibe coding', 'hash', () => `<div class="card set">${row2('Variable recognition', B.project ? `${esc(B.project.root.split('/').pop())}: ${plural(B.project.names, 'name')} from ${plural(B.project.files, 'file')}` : 'Say “user profile id”, get <code>userProfileId</code>. Works in VS Code, Cursor, Windsurf, Zed, Xcode and JetBrains.', act('project', '', B.project ? 'Change' : 'Set up'))}
    ${B.project ? row2('Forget this project', 'Stops matching its names and files', act('unproject', '', 'Remove')) : ''}${sw('file_tagging', 'File tagging in chat', 'Say “index dot tsx” in Cursor, Windsurf or Devin to tag <code>@index.tsx</code>. Needs a project set up above.')}</div><p class="hint">Two-word names need a cue, like “variable error message”, so normal sentences stay normal.</p>`],
  connectors: ['Connectors', 'cable', () => `<p class="lead">Connect your apps to see meetings and send finished notes where you work</p>
    ${app(mark(path('googlecalendar'), '#fff', '#4285f4'), 'Google Calendar', 'Reminders for Google meetings before they begin', calBtn(0))}${app(mark('<path d="M2 6a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v.6l-10 6-10-6zm0 3v9a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V9l-10 6z"/>', '#fff', '#0f6cbd'), 'Outlook Calendar', 'Reminders for Outlook meetings before they begin', calBtn(1))}
    ${app(mark(path('slack'), '#fff', '#611f69'), 'Slack', 'Send a finished note to a channel or person', sendBtn('slack'))}${app(mark(path('gmail'), '#fff', '#ea4335'), 'Gmail', 'Turn a note into an email', sendBtn('gmail'))}${app(mark(path('notion'), '#fff', '#111'), 'Notion', 'Put a note on a new page', sendBtn('notion'))}
    <p class="hint">Calendars come from the accounts on this Mac. Slack, Gmail and Notion add a Send button to your notes: the text is copied and the app opens, so nothing is shared until you paste it.</p>`],
  mcp: ['MCP', 'mcp', () => `<p class="lead">Let your favorite AI apps read your meeting notes, so you can ask about them. The Open Wispr MCP has no access to your dictations.</p>
    ${app(mark(path('claude'), '#d97757'), 'Claude', 'Allow Claude to access your meeting notes', mcpBtn('claude', 'Claude'))}${app(mark(path('openai'), '#fff', '#111'), 'ChatGPT Codex', 'Allow Codex to access your meeting notes', mcpBtn('codex', 'Codex'))}${app(mark(path('googlegemini'), '#fff', '#3b7cf5'), 'Gemini CLI', 'Allow Gemini CLI to access your meeting notes', mcpBtn('gemini', 'Gemini'))}${app(mark(path('cursor'), '#14120b'), 'Cursor', 'Allow Cursor to access your meeting notes', mcpBtn('cursor', 'Cursor'))}
    <h2>All other apps:</h2><div class="card steps"><div>1. Copy this configuration <button class="btn line" data-a="copy" data-t="${esc(B.mcpConfig)}">${icon('copy')}Copy</button></div><pre>${esc(B.mcpConfig)}</pre><div>2. Add it to your AI app’s MCP settings</div><div>3. Restart that app and ask about your meetings</div></div>`],
  models: ['Speech models', 'audio-lines', () => `<div class="card set">${B.models.filter((m) => m.id === 'hinglish' || m.installed || m.installing || ui.progress[m.id]).map(modelRow).join('')}</div><p class="hint">Other languages download by themselves when you turn them on in <button class="link strong" data-a="settings" data-v="languages">Languages</button>.</p>`],
  account: ['Account', 'circle-user-round', () => `<div class="card set"><div class="r"><div>Name<p>Used to greet you. There is no online account.</p></div><input type="text" id="name" value="${esc(B.settings.name)}" maxlength="40" aria-label="Name" data-i="name"></div></div>`],
  team: ['Team', 'users', () => `<div class="card set">${row2('Share your words', 'Saves your dictionary and snippets as one file in Downloads, ready to send to teammates', '<button class="btn soft" data-a="export">Export</button>')}${row2('Add a teammate’s words', 'Adds their file to yours. Nothing you have is replaced.', '<button class="btn soft" data-a="importteam">Import</button>')}</div>`],
  plans: ['Plans and Billing', 'credit-card', () => `<div class="card plan"><div class="big serif">Free, for everyone</div><p>Unlimited words, every feature, no account. Open Wispr is open source and runs on your Mac, so there is nothing to bill.</p><ul>${['Unlimited dictation', 'Hinglish, English, Hindi and dozens more', 'Notetaker, snippets and styles', 'MCP and vibe coding'].map((x) => `<li>${icon('check')}${x}</li>`).join('')}</ul><div><button class="btn" data-a="star">${icon('star')}Star on GitHub</button><button class="btn soft" data-a="link" data-v="contribute">Contribute</button></div></div>`],
  privacy: ['Data and Privacy', 'shield-check', () => `<div class="card set"><div class="r"><div>Everything stays on this Mac<p>Audio and text are never uploaded. The internet is used only to download a speech model or when you check for updates.</p></div></div>${pick('keep_audio_days', 'Keep recordings', KEEP[B.settings.keep_audio_days] || B.settings.keep_audio_days + ' days', '', 'For playback, retry and recovering dismissed dictations')}
    <div class="r"><div>Delete dictation history<p>Removes every dictation and recording. Notes and snippets stay.</p></div><button class="btn bad" data-a="wipe">Delete all</button></div></div>`],
};
const perm = (id, t, p, ok) => `<div class="r"><div>${t}<p>${p}</p></div>${ok ? `<span style="color:var(--mint);display:flex;gap:6px;font-weight:500">${icon('check')}Allowed</span>` : `<button class="btn" data-a="step" data-v="${id}">Allow</button>`}</div>`;
const needed = (id) => (id === 'tinylid' ? B.settings.language === 'detect' : B.settings.languages.some((l) => lang(l).pack === id));
function langRow(l) {
  const m = model(l.pack), p = ui.progress[l.pack], on = B.settings.languages.includes(l.id), only = on && B.settings.languages.length === 1;
  const state = !on ? size(m.download) : p || m.installing ? label(p) : m.installed ? (l.id === B.settings.language ? 'In use' : 'Ready') : `<button class="link strong" data-a="mget" data-v="${l.pack}">Download ${size(m.download)}</button>`;
  return `<div class="r"><div>${esc(l.name)}<p dir="auto">${esc(l.own)}</p></div><span class="st" data-s="${l.pack}">${!on && m.installed ? 'Downloaded' : state}</span><button class="sw" role="switch" aria-checked="${on}" aria-label="${esc(l.name)}" ${only ? 'disabled title="Keep at least one language on"' : ''} data-a="lang" data-v="${l.id}"></button></div>`;
}
function modelRow(m) {
  const p = ui.progress[m.id], using = needed(m.id);
  return `<div class="r"><div>${esc(m.name)} ${using ? '<span class="beta">In use</span>' : ''}<p>${esc(m.about)}</p><p style="font-size:12px;color:var(--mute)">${esc(m.source)}</p>${p ? `<div class="prog" style="margin:10px 0 0"><i data-p="${m.id}" style="width:${p.progress * 100}%"></i></div>` : ''}</div>
    ${p || m.installing ? `<span data-s="${m.id}" style="color:var(--mute);font-size:12.5px">${label(p)}</span><button class="btn soft" data-a="mcancel" data-v="${m.id}">Cancel</button>` : m.installed && using && m.id !== 'hinglish' ? '' : m.installed ? `<button class="btn soft" data-a="mdel" data-v="${m.id}">Remove</button>` : `<button class="btn" data-a="mget" data-v="${m.id}">${icon('download')}${size(m.download)}</button>`}</div>`;
}
const label = (p) => (p ? `${p.stage} ${p.progress ? Math.round(p.progress * 100) + '%' : ''}` : 'Starting');
function settings(sec) {
  if (sec) ui.set = SETS[sec] ? sec : 'general';
  const y = sec ? 0 : $('.modal section')?.scrollTop || 0, id = document.activeElement?.id;
  const hit = (k) => (SETS[k][0] + SETS[k][2]().replace(/<[^>]+>/g, ' ')).toLowerCase().includes(ui.setq.toLowerCase());
  const link = (k) => (hit(k) ? `<button class="nav" data-a="settings" data-v="${k}" ${ui.set === k ? 'aria-current="page"' : ''}>${icon(SETS[k][1])}${SETS[k][0]}</button>` : '');
  $('#layer').innerHTML = `<div class="shade ${sec ? '' : 'still'}" data-a="close" style="${$('.modal') ? 'animation:none' : ''}"><div class="modal" role="dialog" aria-modal="true" aria-label="Settings"><aside><label class="q">${icon('search')}<input id="sq" placeholder="Search settings" value="${esc(ui.setq)}" data-i="setq"></label>
    <div class="label">Settings</div>${['general', 'languages', 'system', 'notetaker', 'code', 'connectors', 'mcp', 'models'].map(link).join('')}<hr style="margin-top:14px"><div class="label">Account</div>${['account', 'team', 'plans', 'privacy'].map(link).join('')}<div class="ver"><span>Open Wispr v${esc(B.version)}</span><button data-a="updates" aria-label="Check for updates" title="Check for updates">${icon('cloud-check')}</button></div></aside>
    <section><h1>${SETS[ui.set][0]}</h1>${SETS[ui.set][2]()}</section></div></div>`;
  $('.modal section').scrollTop = y;
  if (id && $('#layer #' + id)) { const e = $('#layer #' + id); e.focus(); e.setSelectionRange?.(e.value.length, e.value.length); }
}
const close = () => { if ($('.pop')) return unpop(); $('#layer').innerHTML = ''; ui.setq = ui.langq = ''; };

/* ---------- popovers and dialogs ---------- */
function unpop() { $('.pop')?.remove(); document.querySelectorAll('[aria-expanded=true]').forEach((e) => e.removeAttribute('aria-expanded')); }
function pop(at, items, note) {
  const was = at.getAttribute('aria-expanded');
  unpop();
  if (was) return;
  at.setAttribute('aria-expanded', 'true');
  const p = document.createElement('div');
  p.className = 'pop'; p.setAttribute('role', 'menu');
  p.innerHTML = (note ? `<p>${note}</p>` : '') + items.map((x, i) => `<button role="menuitem" data-n="${i}" class="${x.bad ? 'bad' : ''}">${x.icon ? icon(x.icon) : ''}<div>${x.t}${x.p ? `<p>${x.p}</p>` : ''}</div>${x.on ? icon('check') : ''}</button>`).join('');
  document.body.append(p);
  p.onclick = (e) => { const b = e.target.closest('[data-n]'); if (b) { unpop(); items[b.dataset.n].do?.(); } };
  p.onkeydown = (e) => { const d = { ArrowDown: 1, ArrowUp: -1 }[e.key]; if (!d) return; e.preventDefault(); const l = [...p.querySelectorAll('button')]; l[(l.indexOf(document.activeElement) + d + l.length) % l.length]?.focus(); };
  const z = B.settings.zoom / 100, r = at.getBoundingClientRect(), k = innerWidth / document.documentElement.clientWidth > 1.001 || z === 1 ? 1 : 1;
  const h = p.offsetHeight, w = p.offsetWidth, vw = innerWidth / z, vh = innerHeight / z;
  p.style.left = Math.max(8, Math.min(r.right * k - w, vw - w - 8)) + 'px';
  p.style.top = (r.bottom + 6 + h > vh ? Math.max(8, r.top - h - 6) : r.bottom + 6) + 'px';
  p.querySelector('button')?.focus({ preventScroll: true });
}
function dialog(title, body, ok, run, bad) {
  const back = $('.modal') ? () => settings() : close;
  $('#layer').innerHTML = `<div class="shade" data-a="close"><form class="dlg" role="dialog" aria-modal="true" aria-label="${esc(title)}"><h1>${esc(title)}</h1>${body}<div class="end"><button type="button" class="btn soft" id="no">Cancel</button><button class="btn ${bad ? 'bad' : ''}">${ok}</button></div></form></div>`;
  $('#no').onclick = back;
  $('.dlg').onsubmit = async (e) => { e.preventDefault(); const d = Object.fromEntries(new FormData(e.target)); if ((await run(d)) !== false) back(); };
  ($('.dlg input, .dlg textarea') || $('#no')).focus();
}
function pairDialog(kind, d) {
  const s = kind === 'snippets';
  dialog(d.id ? 'Edit' : s ? 'Add a snippet' : 'Add a word', s
    ? `<label>When I say<input name="a" required maxlength="80" placeholder="my email address" value="${esc(d.x)}"></label><label>Type this<textarea name="b" rows="4" required placeholder="name@example.com">${esc(d.y)}</textarea></label>`
    : `<label>Correct spelling<input name="b" required maxlength="80" placeholder="Open Wispr" value="${esc(d.y)}"></label><label>What it hears instead (optional)<input name="a" maxlength="80" placeholder="open whisper" value="${esc(d.x)}"></label>`,
  'Save', async (f) => { await call('save_pair', { kind, id: d.id ? +d.id : null, a: f.a, b: f.b }); render(); });
}
async function importFile(kind) {
  const f = document.createElement('input');
  f.type = 'file'; f.accept = '.csv,.json,.txt';
  f.onchange = async () => {
    const t = await f.files[0].text();
    let rows;
    try { const j = JSON.parse(t); rows = Array.isArray(j) ? j.map((x) => (Array.isArray(x) ? x : typeof x === 'string' ? ['', x] : [x.trigger ?? x.from ?? x.a ?? '', x.text ?? x.to ?? x.b ?? ''])) : Object.entries(j); } catch { rows = csv(t); }
    rows = rows.map(([a, b]) => (b === undefined || b === '' ? ['', a] : [a, b]).map((x) => String(x ?? '').trim())).filter(([a, b]) => b && (kind === 'dictionary' || a));
    for (const [a, b] of rows) await call('save_pair', { kind, id: null, a, b });
    toast(rows.length ? `Imported ${rows.length}` : 'Nothing to import. Use two columns: phrase, text');
    render();
  };
  f.click();
}
function csv(t) {
  const out = [[]]; let cell = '', q = false;
  for (let i = 0; i < t.length; i++) {
    const c = t[i];
    if (q) { if (c === '"' && t[i + 1] === '"') { cell += '"'; i++; } else if (c === '"') q = false; else cell += c; } else if (c === '"') q = true;
    else if (c === ',') { out.at(-1).push(cell); cell = ''; } else if (c === '\n') { out.at(-1).push(cell.replace(/\r$/, '')); cell = ''; out.push([]); } else cell += c;
  }
  out.at(-1).push(cell);
  return out.filter((r) => r.some((x) => x.trim()));
}

/* ---------- actions ---------- */
const opts = (k, m) => Object.entries(m).map(([v, t]) => ({ t: Array.isArray(t) ? t[0] : t, icon: k === 'theme' ? t[1] : '', on: String(B.settings[k]) === v, do: () => save({ [k]: typeof B.settings[k] === 'number' ? +v : v }) }));
const A = {
  go: (d) => go(d.v), sidebar: () => document.body.classList.toggle('narrow'), settings: (d) => settings(d.v || 'general'),
  close: (d, el, e) => { if (e.target === el) close(); },
  theme: () => save({ theme: document.documentElement.dataset.theme === 'dark' ? 'light' : 'dark' }),
  toggle: (d) => save({ [d.v]: !B.settings[d.v] }),
  bell: (d, el) => { const t = steps().filter((s) => !s[2]); pop(el, t.map((s) => ({ t: s[1], icon: 'info', do: () => A.step({ v: s[0] }) })), t.length ? 'Still to do' : 'All set. Nothing needs your attention.'); },
  me: (d, el) => pop(el, [{ t: 'Account', icon: 'circle-user-round', do: () => settings('account') }, { t: 'Data and Privacy', icon: 'shield-check', do: () => settings('privacy') }], esc(B.settings.name)),
  help: () => dialog('How it works', `<p>Hold ${kbd()}, speak, and let go. The text lands where your cursor is.</p><br><p><b>Hands-free:</b> double-tap the key, or click the mic on the Flow Bar. Tap once more to finish.</p><br><p><b>Notetaker:</b> press <span class="kbd">⌥ M</span>. <b>Paste the last one again:</b> <span class="kbd">⌃ ⌘ V</span>.</p><br><p><b>Cancel:</b> press Esc. You can recover it from Home.</p><br><p><b>Move the Flow Bar:</b> drag it to the left, right or bottom.</p>`, 'Done', () => {}),
  step: async (d) => { if (d.v === 'model') return settings('models'); if (d.v === 'try') return go('scratchpad'); await call('permission', { kind: d.v }); },
  ntab: (d) => { ui.notesTab = d.v; render(); }, older: () => { ui.limit += 200; render(); },
  find: () => { ui.find = ''; render().then(() => $('#find').focus()); }, pfind: () => { ui.q = ''; render().then(() => $('#pq').focus()); },
  note: () => call('record', { what: 'note' }), opennote: (d) => { ui.note.notes = +d.id; go('notetaker'); },
  copy: (d) => { call('copy', { text: d.t }); toast('Copied'); }, share: (d) => { call('copy', { text: d.t }); toast('Summary copied, ready to paste'); },
  flag: async (d) => { await call('flag', { id: +d.id, on: !!d.on }); render(); },
  redo: async (d, el) => { if (el) el.textContent = 'Transcribing…'; try { await call('redo', { id: +d.id }); } finally { render(); } },
  drop: async (d) => { await call('remove', { id: +d.id }); render(); },
  more: (d, el) => pop(el, [...(d.audio ? [{ t: 'Transcribe again', icon: 'rotate-ccw', do: () => { toast('Transcribing…'); A.redo(d); } }] : []), { t: 'Delete', icon: 'trash-2', bad: 1, do: () => A.drop(d) }], esc(d.info)),
  play: async (d) => {
    const id = +d.id, same = player?.id === id;
    if (player) { player.el.pause(); URL.revokeObjectURL(player.el.src); player = null; }
    if (!same) { const el = new Audio(URL.createObjectURL(new Blob([await call('audio_clip', { id })], { type: 'audio/wav' }))); player = { id, el }; el.onended = () => { player = null; render(); }; el.play(); }
    render();
  },
  tab: (d) => { ui.tab = d.v; render(); }, profile: (d) => save({ profile: d.v }), style: (d) => save({ styles: { ...B.settings.styles, [ui.tab]: d.v } }), cleanup: (d) => save({ cleanup: d.v }),
  hero: () => { ui.hero = false; localStorage.hero = 'off'; render(); }, sort: () => { ui.sort = ui.sort === 'az' ? 'new' : 'az'; toast(ui.sort === 'az' ? 'Sorted A to Z' : 'Newest first'); render(); },
  pair: (d) => pairDialog(d.v, d), unpair: async (d) => { await call('delete_pair', { kind: d.v, id: +d.id }); render(); }, import: (d) => importFile(d.v),
  newpad: async () => { ui.note.scratch = await call('save_note', { kind: 'scratch', id: null, title: '', body: '' }); await render(); $('#nb').focus(); },
  pick: (d) => { ui.note[d.v] = +d.id; render(); }, copynote: () => { call('copy', { text: $('#nb').value }); toast('Copied'); },
  dropnote: (d) => dialog('Delete this note?', '<p>This can’t be undone.</p>', 'Delete', async () => { await call('delete_note', { kind: d.v, id: +d.id }); render(); }, 1),
  hotkey: (d, el) => pop(el, B.keys.map((k) => ({ t: `${k.symbol} ${k.label}`, on: k.id === B.settings.hotkey, do: () => save({ hotkey: k.id }) })), 'Hold this key to dictate'),
  mics: async (d, el) => { Object.assign(B, await call('boot')); pop(el, [{ t: 'Recommended', p: B.autoMic ? esc(B.autoMic.name) + ', keeps music at full quality' : '', on: B.settings.mic === 'auto', do: () => save({ mic: 'auto' }) }, ...B.mics.map((m) => ({ t: esc(m.name), p: m.kind === 'bluetooth' ? 'Lowers music quality while you dictate' : '', on: B.settings.mic === m.uid, do: () => save({ mic: m.uid }) }))]); },
  langs: (d, el) => pop(el, [...(detectable() ? [{ t: 'Detect automatically', p: 'Any language you turned on, except Hinglish', id: 'detect' }] : []), ...B.settings.languages.map((id) => ({ t: lang(id).name, p: lang(id).own, id }))]
    .map((x) => ({ ...x, on: x.id === B.settings.language, do: async () => { await save({ language: x.id }); if (x.id === 'hinglish' && !model('hinglish').installed) settings('models'); } }))
    .concat(ui.set === 'languages' && $('.modal') ? [] : [{ t: 'More languages…', icon: 'languages', do: () => settings('languages') }])),
  lang: async (d) => {
    const on = B.settings.languages, off = on.includes(d.v), next = off ? on.filter((x) => x !== d.v) : [...on, d.v];
    const left = next.filter((x) => x !== 'hinglish'), use = B.settings.language;
    // Turning off the language in use moves to another one; turning on a second one doesn't change what's used.
    await save({ languages: next, ...(use === d.v || (use === 'detect' && left.length < 2) ? { language: left[0] || next[0] } : {}) });
    if (!off && d.v === 'hinglish' && !model('hinglish').installed) settings('models');
  },
  pickset: (d, el) => pop(el, d.v === 'theme' ? opts('theme', THEMES) : d.v === 'zoom' ? opts('zoom', { 80: '80%', 90: '90%', 100: '100%', 110: '110%', 125: '125%' }) : d.v === 'bar_position' ? opts('bar_position', { bottom: 'Bottom', left: 'Left', right: 'Right' }) : opts('keep_audio_days', KEEP)),
  link: (d) => call('open_link', { name: d.v }), star: () => call('star'), card: (d) => call('show_card', { kind: d.v }), updates: () => call('check_updates'), calendar: () => call('connect_calendar'),
  uncal: () => save({ calendar: false, next_meeting_in_bar: false }), cleanuptab: () => { ui.tab = 'cleanup'; close(); go('style'); },
  scratchopen: (d, el) => pop(el, opts('scratch_open', { last: 'Resume last note', new: 'Start a new page' })),
  connector: (d) => { const c = B.settings.connectors; save({ connectors: c.includes(d.v) ? c.filter((x) => x !== d.v) : [...c, d.v] }); },
  mcp: async (d) => { await call('mcp_add', { name: d.v }); B.mcp = [...B.mcp, d.v]; settings(); toast('Added. Restart that app to use it.'); },
  project: async (d, el) => { el.textContent = 'Reading…'; try { if (await call('choose_project')) await refresh(); } finally { settings(); } },
  unproject: async () => { await save({ code_project: '' }); B.project = null; settings(); },
  send: (d, el) => { const c = B.settings.connectors, n = { slack: 'Slack', gmail: 'Gmail', notion: 'Notion' }; pop(el, c.length ? c.map((k) => ({ t: n[k], do: () => { call('send_note', { to: k, title: $('#nt').value, body: $('#nb').value }); toast('Copied. Press ⌘V to paste it.'); } })) : [{ t: 'Choose apps', icon: 'cable', do: () => settings('connectors') }], c.length ? 'Send to' : 'No apps connected yet'); },
  export: async () => toast('Saved to ' + (await call('export_team')).replace(/^\/Users\/[^/]+/, '~')),
  importteam: () => { const f = document.createElement('input'); f.type = 'file'; f.accept = '.json'; f.onchange = async () => {
    let j; try { j = JSON.parse(await f.files[0].text()); } catch { return toast('That file isn’t an Open Wispr export'); }
    let n = 0;
    for (const kind of ['dictionary', 'snippets']) {
      const have = new Set((await call('pairs', { kind })).map((p) => (kind === 'snippets' ? p.a : p.a + '→' + p.b).toLowerCase()));
      for (const x of Array.isArray(j?.[kind]) ? j[kind] : []) { if (!Array.isArray(x) || !x[1]) continue; const [a, b] = x.map(String); if (have.has((kind === 'snippets' ? a : a + '→' + b).toLowerCase())) continue; await call('save_pair', { kind, id: null, a, b }); n++; }
    }
    toast(n ? `Added ${n}` : 'Nothing new in that file'); render();
  }; f.click(); },
  resetup: () => { close(); setup.start(); }, setup: (d, el) => setup.act(d, el),
  reset: () => dialog('Reset all settings?', '<p>Open Wispr restarts with default settings. Your history, notes, dictionary and models stay.</p>', 'Reset &amp; restart', () => call('reset_app'), 1),
  wipe: () => dialog('Delete all dictations?', '<p>Every dictation and recording on this Mac will be removed. This can’t be undone.</p>', 'Delete all', async () => { await call('clear_history'); toast('History deleted'); render(); }, 1),
  mget: async (d) => { ui.progress[d.v] = { stage: 'Starting', progress: 0 }; settings(); await call('model_install', { id: d.v }); }, mcancel: (d) => call('model_cancel', { id: d.v }),
  mdel: (d) => dialog('Remove this model?', '<p>You’ll need to download it again to use it.</p>', 'Remove', async () => { await call('model_delete', { id: d.v }); await refresh(); }, 1),
};
document.addEventListener('click', (e) => {
  if (!e.target.closest('.pop') && !e.target.closest('[aria-expanded]')) unpop();
  const el = e.target.closest('[data-a]');
  if (el && !e.target.closest('.pop')) A[el.dataset.a]?.(el.dataset, el, e);
});
const later = {};
const wait = (k, f, ms) => { clearTimeout(later[k]); later[k] = setTimeout(f, ms); };
document.addEventListener('input', (e) => {
  const d = e.target.dataset, v = e.target.value;
  if (d.i === 'find') { ui.find = v; wait('find', render, 120); }
  if (d.i === 'q') { ui.q = v; wait('q', render, 80); }
  if (d.i === 'langq') { ui.langq = v; settings(); }
  if (d.i === 'setq') { ui.setq = v; settings(); }
  if (d.i === 'name') wait('name', () => { if (v.trim()) { call('set_settings', { patch: { name: v.trim() } }); B.settings.name = v.trim(); render(); } }, 400);
  if (d.i === 'note') {
    $('#count').textContent = plural($('#nb').value.split(/\s+/).filter(Boolean).length, 'word');
    const a = { kind: d.v, id: +d.id, title: $('#nt').value, body: $('#nb').value };
    wait('note', () => call('save_note', a), 300);
  }
});
document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape') { if ($('.pop') || $('#layer').firstChild) close(); else if (ui.find !== null || ui.q !== null) { ui.find = ui.q = null; render(); } }
  if (e.metaKey && e.key === '/') { e.preventDefault(); call('open_link', { name: 'support' }); }
  if (e.metaKey && e.key === ',') { e.preventDefault(); settings('general'); }
  if (e.metaKey && e.key === 'f' && page === 'home') { e.preventDefault(); A.find(); }
});
document.addEventListener('mouseover', (e) => {
  const c = e.target.closest?.('.chart'); $('.tip')?.remove();
  if (c && e.target.dataset.tip) c.insertAdjacentHTML('beforeend', `<div class="tip" style="left:${e.target.dataset.px}%;top:${e.target.dataset.py}%">${esc(e.target.dataset.tip)}</div>`);
});

const setup = createSetup({ $, esc, icon, LOGO, call, save, sw: (...a) => sw(...a), size, key, model, activeModel, lang, state: () => B, progress: () => ui.progress });

/* ---------- start ---------- */
async function refresh() {
  const was = B && JSON.stringify([B.mic, B.accessibility, B.models, B.hasDictated, B.calendar, B.calendars, B.meetings]);
  const [b, s] = await Promise.all([call('boot'), call('stats')]);
  const route = b.route; delete b.route;
  B = { ...B, ...b, hasDictated: s.length > 0 };
  if (was !== JSON.stringify([B.mic, B.accessibility, B.models, B.hasDictated, B.calendar, B.calendars, B.meetings])) { theme(); if (!isTyping()) render(); else frame(); if ($('.modal')) settings(); }
  if (route) follow(route);
  setup.draw();
}
const isTyping = () => ['TEXTAREA', 'INPUT'].includes(document.activeElement?.tagName);
const follow = (r) => { const [p, s] = r.split('/'); if (p === 'help') A.help(); else if (p === 'settings') settings(s || 'general'); else { close(); go(p); } };
listen('meetings', refresh);
listen('permission', refresh);
listen('pairs', () => { if (page === 'dictionary') render(); });
listen('dictations', (e) => { setup.heard(e.payload); B.hasDictated = true; if (page === 'home' || page === 'insights') render(); else frame(); });
listen('notes', (e) => { if (page === 'notetaker' && !isTyping()) { if (e.payload) ui.note.notes = e.payload; render(); } else if (page === 'home') render(); });
listen('recording', (e) => { ui.recording = e.payload; setup.recording(e.payload); if (['home', 'notetaker'].includes(page) && !isTyping()) render(); });
listen('settings', (e) => { B.settings = e.payload; theme(); if (!isTyping()) { render(); if ($('.modal')) settings(); } });
listen('route', (e) => follow(e.payload));
listen('model', async (e) => {
  const p = e.payload;
  if (p.stage === 'done') { delete ui.progress[p.id]; if (p.error) toast(p.error); await refresh(); setup.draw(); if ($('.modal')) settings(); return; }
  const fresh = !ui.progress[p.id]; ui.progress[p.id] = p; setup.progress(p);
  const bar = $(`[data-p="${p.id}"]`);
  if (!fresh && (bar || ui.set === 'languages')) { if (bar) bar.style.width = p.progress * 100 + '%'; document.querySelectorAll(`.st[data-s="${p.id}"]`).forEach((e) => { if (e.nextElementSibling.ariaChecked === 'true') e.textContent = label(p); }); const m = $(`span[data-s="${p.id}"]:not(.st)`); if (m) m.textContent = label(p); } else if ($('.modal') && ['models', 'languages'].includes(ui.set)) settings();
});
matchMedia('(prefers-color-scheme: dark)').addEventListener('change', theme);
addEventListener('focus', refresh);
setInterval(() => { if (document.hasFocus() && steps().some((s) => !s[2])) refresh(); }, 2000); // notice permissions being granted
await refresh();
setup.open();
