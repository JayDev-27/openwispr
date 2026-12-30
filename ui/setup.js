// First-run setup: one thing per screen, and it moves on by itself when macOS says yes.
const many = (n, f) => Array.from({ length: n }, (_, i) => f(i)).join('');
const wave = (n = 11) => `<span class="wv">${many(n, (i) => `<i style="--n:${(i * 3) % 7}"></i>`)}</span>`;
const confetti = () => many(34, (i) => { const a = (i / 34) * 6.28, r = 110 + ((i * 37) % 110); return `<i class="cf" style="--c:${['#ffb627', '#9f6ebc', '#369188', '#ee7352', '#2c6d98'][i % 5]};--x:${Math.cos(a) * r}px;--y:${Math.sin(a) * r - 20}px;--r:${(i * 97) % 720}deg"></i>`; });

export function createSetup({ $, esc, icon, LOGO, call, save, sw, size, key, model, activeModel, lang, state, progress }) {
  const root = $('#setup');
  let step = null, last = '', only = false, asked = {}, heard = '', timer = 0;
  const ORDER = ['welcome', 'mic', 'ax', 'voice', 'try', 'prefs', 'done'];
  const btn = (v, t, c = '') => `<button class="btn big ${c}" data-a="setup" data-v="${v}">${t}</button>`;
  const later = (v = 'next', t = 'Not now') => `<button class="skip" data-a="setup" data-v="${v}">${t}</button>`;
  const ok = (t) => `<p class="ok" role="status">${icon('check')}${t}</p>`;
  const cap = (extra = '') => `<span class="cap ${extra}">${esc(key().symbol)} ${esc(key().label)}</span>`;
  const bar = (id) => { const p = progress()[id]; return p ? `<div class="load"><div class="prog"><i data-sp style="width:${(p.progress || 0) * 100}%"></i></div><span data-st>${told(p)}</span></div>` : ''; };
  const told = (p) => `${esc(p.stage)}${p.progress ? ` ${Math.round(p.progress * 100)}%` : ''}`;

  const S = {
    move: () => ({
      tint: ['#e8eefb', '#b5c9f5', '#c9efe6'], art: `<div class="hop"><span class="app">${LOGO}</span><span class="to">${icon('folder-open')}</span></div>`,
      title: 'First, move me to Applications', text: 'Drag Open Wispr into the Applications folder, then open it from there. macOS only remembers permissions for apps that live in a fixed place.',
      foot: btn('applications', 'Open Applications') + later('quit', 'Quit for now'),
    }),
    welcome: () => ({
      tint: ['#fbefe6', '#ffc79e', '#dcb8f5'], art: `<div class="hello"><span class="mark">${LOGO}</span><span class="type"><b>Running ten minutes late, see you soon.</b></span></div>`,
      title: `Welcome, ${esc(state().settings.name)}`, text: 'Hold a key, speak, let go. Your words appear wherever you’re typing. Let’s get you ready, it takes about two minutes.',
      foot: btn('next', 'Get started'),
    }),
    mic: (b) => ({
      tint: ['#e6f3f0', '#a9ddd5', '#cfe3ff'], art: `<div class="mic ${b.mic === 3 ? 'on' : ''}"><i></i><i></i><i></i><span>${icon('mic')}</span></div>`,
      title: 'Let me hear you', text: 'The microphone is open only while you dictate. Your voice is turned into text on this Mac and never uploaded.',
      note: b.mic === 3 ? ok('Microphone is on') : b.mic === 2 ? '<p class="tipline">It was turned off before. Switch Open Wispr on in System Settings.</p>' : '',
      foot: b.mic === 3 ? btn('next', 'Continue') : btn('ask-mic', b.mic === 2 ? 'Open System Settings' : 'Allow microphone') + later(),
    }),
    ax: (b) => ({
      tint: ['#eaf1f8', '#a8cbe6', '#ffd9b0'], art: `<div class="pane"><div class="bars"><i></i><i></i><i></i></div><div class="ln"><s></s><u></u><em></em></div><div class="ln me"><span class="app">${LOGO}</span><b>Open Wispr</b><em class="${b.accessibility ? 'set' : 'flip'}"></em>${b.accessibility ? '' : '<svg class="hand" viewBox="0 0 24 24" aria-hidden="true"><path d="M5 2.500 19 12l-6.200 1.200L16 20l-2.800 1.300-3.200-6.800L5 18.500z" fill="#111" stroke="#fff" stroke-width="1.500" stroke-linejoin="round"/></svg>'}</div><div class="ln"><s></s><u></u><em></em></div></div>`,
      title: only ? 'One switch to turn on' : 'Let me type for you',
      text: only ? 'Open Wispr can’t hear your shortcut or type for you yet. After an update the old switch may still look on, but it belongs to the earlier version, so I’ll clear it and ask again.' : 'macOS calls this Accessibility. It lets Open Wispr notice your shortcut and put the text in the app you’re using. Your keystrokes are never stored.',
      note: b.accessibility ? ok('Accessibility is on') : asked.ax ? '<p class="tipline"><b>Turn on Open Wispr</b> in System Settings. I’ll carry on by myself when it’s done.</p>' : '',
      foot: b.accessibility ? btn('next', 'Continue') : btn('ask-ax', asked.ax ? 'Open System Settings' : 'Allow Accessibility') + later(),
    }),
    voice: (b) => {
      const id = activeModel(), m = model(id), p = progress()[id];
      const now = b.settings.language, main = ['en', 'hi', 'hinglish'];
      const opt = (l, t, eg) => `<button class="opt" role="radio" aria-checked="${now === l}" data-a="setup" data-v="lang" data-l="${l}"><b>${t}</b><span>${eg}</span><small>${model(lang(l).pack).installed ? 'Ready' : size(model(lang(l).pack).download)}</small></button>`;
      const more = b.languages.filter((l) => !main.includes(l.id)), other = !main.includes(now);
      return {
        tint: ['#fff1e0', '#ffcf8f', '#b9e4c9'], art: '<div class="swap"><span style="--n:0">Hello, how are you?</span><span style="--n:1">नमस्ते, कैसे हो?</span><span style="--n:2">Yaar, meeting kab hai?</span></div>',
        title: 'How do you speak?', text: 'Pick one and I’ll fetch its speech model. It downloads once, then works without the internet. You can add more languages later in Settings.',
        note: `<div class="opts" role="radiogroup" aria-label="Languages">${opt('en', 'English', 'Hello, how are you?')}${opt('hi', 'Hindi', 'नमस्ते, कैसे हो?')}${opt('hinglish', 'Hinglish', 'Yaar, meeting kab hai?')}</div>
          <label class="more ${other ? 'on' : ''}"><span>${other ? 'Your language' : 'Another language'}</span><select id="morelang"><option value="" ${other ? '' : 'selected'} disabled>Choose from ${more.length}</option>${more.map((l) => `<option value="${l.id}" ${now === l.id ? 'selected' : ''}>${esc(l.name)} · ${esc(l.own)}</option>`).join('')}</select></label>${p ? bar(id) : m.installed ? ok('Speech model is ready') : ''}`,
        foot: m.installed || p ? btn('next', p ? 'Continue while it loads' : 'Continue') : btn('get', `Download ${size(m.download)}`) + later(),
      };
    },
    try: (b) => {
      const id = activeModel(), ready = model(id).installed, p = progress()[id];
      const block = !ready ? (p ? 'One moment, your speech model is still loading.' : 'Download a speech model first.') : b.mic !== 3 ? 'Allow the microphone first.' : !b.accessibility ? 'Allow Accessibility first, so the shortcut works.' : '';
      return {
        tint: ['#e6f3f0', '#a9ddd5', '#dcc4f5'], art: `<div class="demo">${cap('tap')}<span class="pill">${wave()}</span></div>${heard ? confetti() : ''}`,
        title: heard ? 'That’s it, you’re dictating' : 'Now you try', text: heard ? 'It works the same in every app: messages, email, documents, code.' : `Hold ${cap()} and say <b>“This is my first dictation.”</b> Then let go.`,
        note: `${block ? `<p class="tipline">${block}</p>${p ? bar(id) : ''}` : ''}<textarea id="say" aria-label="Your first dictation" placeholder="Your words will appear here" spellcheck="false" ${block ? 'disabled' : ''}></textarea>
          <div class="keys" role="radiogroup" aria-label="Key to hold"><span>Key</span>${b.keys.map((k) => `<button role="radio" aria-checked="${k.id === key().id}" data-a="setup" data-v="key" data-k="${k.id}">${esc(k.symbol)} ${esc(k.label)}</button>`).join('')}</div>`,
        foot: heard ? btn('next', 'Continue') : block ? btn('fix', !ready ? 'Back to speech model' : 'Go back and allow', 'soft') + later('next', 'Skip') : later('next', 'Skip this step'),
      };
    },
    prefs: (b) => ({
      tint: ['#f6ecfd', '#dcb8f5', '#ffc9ea'], art: `<div class="mini"><div class="cardlet"><i></i><b></b><u></u></div><span class="pill sm"></span></div>`,
      title: 'Make it yours', text: 'You can change all of this later in Settings.',
      note: `<div class="card set">${sw('launch_at_login', 'Open when I log in')}${sw('sounds', 'Play soft sounds')}${sw('suggestions', 'Show tips now and then')}${sw('auto_dictionary', 'Learn names I correct')}
        <div class="r wide"><div>Look</div><div class="seg">${[['light', 'Light'], ['dark', 'Dark'], ['system', 'Auto']].map(([v, t]) => `<button data-a="setup" data-v="theme" data-t="${v}" aria-pressed="${b.settings.theme === v}">${t}</button>`).join('')}</div></div>
        <div class="r wide"><div>Upcoming meetings</div>${b.settings.calendar && b.calendar === 3 ? `<span class="yes">${icon('check')}Connected</span>` : '<button class="btn soft" data-a="calendar">Connect calendar</button>'}</div></div>`,
      foot: btn('next', 'Continue'),
    }),
    done: () => ({
      tint: ['#fff6dd', '#ffd978', '#ffc4a3'], art: `<div class="fin"><span class="mark">${LOGO}</span></div>${confetti()}`,
      title: 'You’re all set', text: 'Look for the small bar at the bottom of your screen. You can drag it to the left or right.',
      note: `<ul class="sum"><li>${cap()}<span>Hold to dictate, double-tap for hands-free</span></li><li><span class="cap">⌥ M</span><span>Take notes in a meeting</span></li><li><span class="cap">⌃ ⌘ V</span><span>Paste your last dictation again</span></li></ul>`,
      foot: btn('finish', 'Start using Open Wispr'),
    }),
  };

  // Redraws only when something changed, so typing and animations aren't interrupted.
  function draw() {
    if (!step) return;
    const b = state(), v = S[step](b), n = ORDER.indexOf(step);
    const sig = JSON.stringify([step, v.title, v.text, v.note?.replace(/style="width[^"]*"|<span data-st>.*?<\/span>/g, ''), v.foot, b.settings.theme, b.mic, b.accessibility]);
    if (sig === last) return;
    const same = root.dataset.step === step, text = $('#say')?.value, focus = document.activeElement?.id === 'say', held = same && document.activeElement?.closest?.('#setup [data-a]')?.dataset;
    const at = held && JSON.stringify(held);
    last = sig; root.dataset.step = step;
    root.innerHTML = `<div class="stop" data-tauri-drag-region>${only || n < 0 ? '' : `<div class="dots" role="progressbar" aria-label="Setup" aria-valuemin="1" aria-valuemax="${ORDER.length}" aria-valuenow="${n + 1}">${ORDER.map((_, i) => `<i class="${i < n ? 'was' : i === n ? 'now' : ''}"></i>`).join('')}</div>`}</div>
      <section class="${same ? 'still' : ''}" role="dialog" aria-modal="true" aria-labelledby="sh"><div class="say">${n > 0 && !only ? `<button class="back" data-a="setup" data-v="back">${icon('chevron-left')}Back</button>` : ''}<h1 id="sh" tabindex="-1">${v.title}</h1><p>${v.text}</p>${v.note ? `<div class="note">${v.note}</div>` : ''}<div class="foot">${v.foot}</div></div>
      <div class="art" aria-hidden="true" style="--tint:${v.tint[0]};--g1:${v.tint[1]};--g2:${v.tint[2]}">${v.art}</div></section>`;
    const t = $('#say');
    if (t && same && text) t.value = text;
    if (t && !t.disabled && (focus || !same)) t.focus();
    else if (at) [...root.querySelectorAll('[data-a]')].find((e) => JSON.stringify(e.dataset) === at)?.focus();
    else if (!same) $('#sh').focus();
  }
  const behind = (v) => ['#top', '#side', '#page'].forEach((q) => { $(q).inert = v; }); // no keyboard or VoiceOver focus behind setup
  function show(s) { behind(true); clearTimeout(timer); step = s; last = ''; root.hidden = false; root.classList.remove('out'); draw(); }
  function hide() { behind(false); step = null; root.classList.add('out'); setTimeout(() => { if (step) return; root.hidden = true; root.innerHTML = ''; delete root.dataset.step; }, 420); }
  function next() {
    if (only) return hide();
    show(ORDER[Math.min(ORDER.indexOf(step) + 1, ORDER.length - 1)]);
  }
  // Leave the tick on screen for a moment, then move on.
  function granted(s) { if (step === s) { clearTimeout(timer); timer = setTimeout(() => step === s && next(), 1300); } }

  // While choosing for the first time, a second choice replaces the first instead of adding to it.
  const pickLang = (l) => { const s = state().settings; return save({ language: l, languages: s.onboarded ? [...new Set([...s.languages, l])] : [l] }); };
  root.addEventListener('change', (e) => { if (e.target.id === 'morelang') pickLang(e.target.value); });

  let was = {};
  return {
    open() {
      const b = state(); was = { mic: b.mic, ax: b.accessibility };
      if (b.notInstalled) show('move');
      else if (!b.settings.onboarded) show('welcome');
      else if (!b.accessibility) { only = true; show('ax'); }
      else root.hidden = true; // it covers the window until here, so nothing flashes behind it
    },
    start() { only = false; heard = ''; asked = {}; show('welcome'); },
    draw() {
      const b = state();
      draw();
      if (b.mic === 3 && was.mic !== 3) granted('mic');
      if (b.accessibility && !was.ax) granted('ax');
      was = { mic: b.mic, ax: b.accessibility };
    },
    progress(p) {
      if (!step || p.id !== activeModel()) return;
      const i = $('[data-sp]', root), t = $('[data-st]', root);
      if (i) { i.style.width = (p.progress || 0) * 100 + '%'; t.textContent = told(p); } else draw();
    },
    recording(v) { root.classList.toggle('rec', !!v); },
    heard(id) { if (step === 'try') { heard = String(id || 1); draw(); } },
    async act(d) {
      if (d.v === 'next') next();
      if (d.v === 'back') show(ORDER[ORDER.indexOf(step) - 1]);
      if (d.v === 'ask-mic') await call('permission', { kind: 'mic' });
      if (d.v === 'ask-ax') { await call('permission', { kind: 'ax' }); asked.ax = true; draw(); }
      if (d.v === 'lang') await pickLang(d.l);
      if (d.v === 'key') { await save({ hotkey: d.k }); $('#say')?.focus(); }
      if (d.v === 'theme') await save({ theme: d.t });
      if (d.v === 'get') { const id = activeModel(); progress()[id] = { stage: 'Starting', progress: 0 }; draw(); await call('model_install', { id }); }
      if (d.v === 'fix') { const b = state(); show(!model(activeModel()).installed ? 'voice' : b.mic !== 3 ? 'mic' : 'ax'); }
      if (d.v === 'finish') { await save({ onboarded: true }); hide(); }
      if (d.v === 'applications') await call('open_link', { name: 'applications' });
      if (d.v === 'quit') await call('quit');
    },
  };
}
