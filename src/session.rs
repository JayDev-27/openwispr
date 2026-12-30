//! Dictation lifecycle: key events in, typed text out.
use crate::audio::{self, MuteGuard, Recorder};
use crate::bar::{self, View};
use crate::db::Dictation;
use crate::engine::{join, next_cut, Heard, Lang, RATE};
use crate::hotkey::{self, Key};
use crate::native::Spot;
use crate::{app, calendar, card, code, emoji, models, native, profile, settings, text, tips, tray};
use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Debug)]
pub enum Msg {
    Key(Key),
    /// Start hands-free dictation (mic button).
    HandsFree,
    /// Start or stop a note.
    Note,
    PasteLast,
    Finish,
    Cancel,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Mode { Hold, TapWait(Instant), HandsFree, Note }

/// Shared between the controller and one recording's transcriber thread.
#[derive(Default)]
struct Ctl { done: AtomicBool, cancel: AtomicBool, released: Mutex<Option<Instant>> }

struct Active { rec: Recorder, ctl: Arc<Ctl>, mode: Mode, started: Instant, _mute: Option<MuteGuard>, target: (String, String) }

const TAP: Duration = Duration::from_millis(250);
const DOUBLE: Duration = Duration::from_millis(350);
const LONGEST: Duration = Duration::from_secs(15 * 60);

/// A recording is running; background jobs mustn't change what the bar shows.
static LIVE: AtomicBool = AtomicBool::new(false);
fn report(v: View) { if !LIVE.load(Ordering::Relaxed) { bar::show(v) } }

pub fn now() -> i64 { chrono::Utc::now().timestamp_millis() }
pub fn audio_file(id: i64) -> std::path::PathBuf {
    let d = models::data_dir().join("audio");
    let _ = std::fs::create_dir_all(&d);
    d.join(format!("{id}.wav"))
}

pub fn run(rx: Receiver<Msg>) {
    let mut active: Option<Active> = None;
    loop {
        let wait = match &active {
            Some(Active { mode: Mode::TapWait(t), .. }) => t.saturating_duration_since(Instant::now()),
            Some(_) => Duration::from_secs(1),
            None => Duration::from_secs(30),
        };
        let msg = match rx.recv_timeout(wait) {
            Ok(m) => Some(m),
            Err(RecvTimeoutError::Timeout) => None,
            Err(_) => return,
        };
        active = step(active, msg);
        LIVE.store(active.is_some(), Ordering::Relaxed);
        hotkey::CAPTURE_ESC.store(active.as_ref().is_some_and(|a| a.mode != Mode::Note), Ordering::Relaxed);
        if active.is_none() && app().settings.read().free_memory && app().engine.idle_secs() > 600 { app().engine.unload(); }
    }
}

fn step(active: Option<Active>, msg: Option<Msg>) -> Option<Active> {
    let Some(mut a) = active else {
        return match msg? {
            Msg::Key(Key::Down) => begin(Mode::Hold),
            Msg::HandsFree => begin(Mode::HandsFree),
            Msg::Note => begin(Mode::Note),
            Msg::PasteLast => { paste_last(); None }
            _ => None,
        };
    };
    match (msg, a.mode) {
        (None, Mode::TapWait(t)) if Instant::now() >= t => { discard(a); None }
        (None, Mode::Hold | Mode::HandsFree) if a.started.elapsed() > LONGEST => { finish(a); None }
        (Some(Msg::Key(Key::Up)), Mode::Hold) => {
            if a.started.elapsed() < TAP { a.mode = Mode::TapWait(Instant::now() + DOUBLE); return Some(a); }
            finish(a);
            None
        }
        (Some(Msg::Key(Key::Down)), Mode::TapWait(_)) => {
            a.mode = Mode::HandsFree;
            bar::show(View::HandsFree);
            Some(a)
        }
        // Option was being used to type a symbol or as part of a shortcut.
        (Some(Msg::Key(Key::Other)), Mode::Hold) if a.started.elapsed() < Duration::from_secs(1) => { discard(a); None }
        (Some(Msg::Key(Key::Down) | Msg::HandsFree), Mode::HandsFree) => { finish(a); None }
        (Some(Msg::Finish | Msg::Note), Mode::Note | Mode::HandsFree) => { finish(a); None }
        (Some(Msg::Cancel | Msg::Key(Key::Escape)), Mode::Hold | Mode::HandsFree | Mode::TapWait(_)) => { dismiss(a); None }
        _ => Some(a),
    }
}

fn paste_last() {
    match app().db.last_text() {
        Some(t) if native::accessibility() => { std::thread::spawn(move || put(t, &native::frontmost().0)); }
        Some(t) => { on_main(move || native::copy(&t)); report(View::Message("Copied. Allow Accessibility to auto-paste".into())); }
        None => report(View::Message("Nothing dictated yet".into())),
    }
}
/// Type the text where the cursor is. When there's no text box to type into, offer it on a card
/// instead. True when it went into a text box.
fn put(t: String, bundle: &str) -> bool {
    let mut at = native::spot();
    // The app in front may only just have woken up.
    for _ in 0..3 { if at != Spot::Unsure { break } std::thread::sleep(Duration::from_millis(40)); at = native::spot(); }
    if at == Spot::Unsure {
        // Finder would save the text as a file on the desktop.
        if bundle == "com.apple.finder" { at = Spot::Nowhere } else if settings::hides_focus(bundle) || !app().settings.read().onboarded { at = Spot::Text }
    }
    let landed = match at {
        Spot::Text => { type_out(t.clone(), false); true }
        Spot::Unsure => { type_out(t.clone(), true); was_taken() }
        Spot::Nowhere => false,
    };
    if !landed { card::copy(t.trim_end()); }
    landed
}
/// How long the text stays on the clipboard for the app to take.
const PASTE: Duration = Duration::from_millis(400);
/// Paste into the focused app, then put the clipboard back.
fn type_out(t: String, watch: bool) {
    let (tx, rx) = std::sync::mpsc::channel();
    on_main(move || { native::paste(&t, watch); let _ = tx.send(()); });
    let _ = rx.recv_timeout(Duration::from_secs(1)); // `taken` is about this paste from here on
    std::thread::spawn(|| { std::thread::sleep(PASTE); on_main(native::paste_done); });
}
/// Some apps take text without ever telling macOS that a text box has the cursor. They still have to
/// read the clipboard to paste, so that settles it.
fn was_taken() -> bool {
    let until = Instant::now() + PASTE;
    while Instant::now() < until {
        if native::taken() { return true; }
        std::thread::sleep(Duration::from_millis(10));
    }
    native::taken()
}

fn begin(mode: Mode) -> Option<Active> {
    let s = app().settings.read().clone();
    let lang = Lang::of(&s);
    if lang != Lang::Hinglish && !lang.missing().is_empty() {
        crate::fetch_languages();
        bar::show(View::Message("Getting your language ready, try again shortly".into()));
        return None;
    }
    if !lang.missing().is_empty() {
        bar::show(View::Message("Download a speech model first".into()));
        crate::open_main("settings/models");
        return None;
    }
    match native::mic_status() {
        0 => { native::ask_mic(|| app().emit("permission", ())); bar::show(View::Message("Allow the microphone, then try again".into())); return None; }
        1 | 2 => {
            bar::show(View::Message("Microphone access is off".into()));
            native::open_url("x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone");
            return None;
        }
        _ => {}
    }
    bar::show(match mode { Mode::Note => View::Note(Instant::now()), Mode::HandsFree => View::HandsFree, _ => View::Hold });
    let target = native::frontmost();
    let rec = match Recorder::start(&s.mic, app().level.clone()) {
        Ok(r) => r,
        Err(e) => { bar::show(View::Message(e.to_string())); return None; }
    };
    if s.sounds { on_main(|| native::play("Tink")); }
    let _mute = if s.mute_while_dictating && mode != Mode::Note { MuteGuard::new() } else { None };
    let ctl = Arc::new(Ctl::default());
    let started = Instant::now();
    let job = Job { samples: rec.samples.clone(), ctl: ctl.clone(), lang, note: mode == Mode::Note, target: target.clone(), started, ts: now() };
    std::thread::Builder::new().name("transcribe".into()).spawn(move || job.run()).ok()?;
    app().emit("recording", if mode == Mode::Note { "note" } else { "dictation" });
    Some(Active { rec, ctl, mode, started, _mute, target })
}

fn finish(mut a: Active) {
    *a.ctl.released.lock() = Some(Instant::now());
    std::thread::sleep(Duration::from_millis(50)); // the last syllable is still in the device buffer
    a.rec.halt();
    a.ctl.done.store(true, Ordering::Release);
    bar::show(View::Busy);
    app().emit("recording", "");
}
fn discard(mut a: Active) {
    a.ctl.cancel.store(true, Ordering::Release);
    a.rec.halt();
    bar::show(View::Idle);
    app().emit("recording", "");
}
/// Cancelled on purpose: keep the audio so it can be recovered from Home.
fn dismiss(mut a: Active) {
    let ms = a.started.elapsed().as_millis() as i64;
    a.ctl.cancel.store(true, Ordering::Release);
    a.rec.halt();
    bar::show(View::Idle);
    app().emit("recording", "");
    if ms > 800 { store(&a.rec.samples.lock(), "", "dismissed", now() - ms, ms, 0, &a.target.1); }
}

fn store(pcm: &[f32], text: &str, status: &str, ts: i64, ms: i64, latency: i64, target: &str) {
    let keep = app().settings.read().keep_audio_days > 0 && !pcm.is_empty();
    if !keep && status != "ok" { return; }
    let d = Dictation { id: 0, ts, text: text.into(), status: status.into(), words: text::count_words(text), ms, latency, app: target.into(), flagged: false, audio: keep };
    if let Ok(id) = app().db.add(&d) {
        if keep { let _ = std::fs::write(audio_file(id), audio::wav_bytes(pcm)); }
        app().emit("dictations", id);
    }
}

pub fn rules(bundle: &str, heard: &[Heard]) -> text::Rules {
    let s = app().settings.read();
    let pairs = |k| app().db.pairs(k).unwrap_or_default().into_iter().map(|p| (p.a, p.b)).collect();
    text::Rules {
        cleanup: s.cleanup.clone(), spoken_punctuation: s.spoken_punctuation, lists: s.lists, emoji: s.emoji, profile: profile::active(&s.profile, bundle), trailing_space: s.trailing_space && !heard.last().and_then(|h| h.lang).is_some_and(|l| l.unspaced()),
        foreign: heard.iter().any(|h| h.lang.is_some_and(|l| l.foreign())),
        dictionary: pairs("dictionary"), snippets: pairs("snippets"),
        style: s.styles.get(settings::category(bundle)).cloned().unwrap_or_default(),
    }
}
/// Dictionary spellings nudge TinyASR; the Hinglish fine-tune ignores them.
pub fn words() -> Vec<String> { app().db.pairs("dictionary").unwrap_or_default().into_iter().take(40).map(|p| p.b).collect() }

struct Job { samples: Arc<Mutex<Vec<f32>>>, ctl: Arc<Ctl>, lang: Lang, note: bool, target: (String, String), started: Instant, ts: i64 }

impl Job {
    fn run(self) {
        match self.transcribe() {
            Ok(Some(heard)) => self.deliver(heard),
            Ok(None) => {}
            Err(e) => {
                let ms = self.started.elapsed().as_millis() as i64;
                if !self.note { store(&self.samples.lock(), "", "failed", self.ts, ms, 0, &self.target.1); }
                report(View::Message(format!("Couldn't transcribe: {e}")));
            }
        }
    }

    /// Works while the user is still speaking, so little is left when the key is released.
    fn transcribe(&self) -> anyhow::Result<Option<Vec<Heard>>> {
        let e = &app().engine;
        if !self.note && native::accessibility() { std::thread::spawn(native::spot); }
        e.ensure(&self.lang)?;
        let words = words();
        let mut parts: Vec<Heard> = vec![];
        let mut start = 0; // first sample not yet committed
        let mut guess: Option<(usize, Heard)> = None; // transcript of start..n made during a pause
        let mut note_id = None;
        loop {
            if self.ctl.cancel.load(Ordering::Acquire) { return Ok(None); }
            let done = self.ctl.done.load(Ordering::Acquire);
            let seg: Vec<f32> = self.samples.lock()[start..].to_vec();
            if let Some(n) = next_cut(&seg, done) {
                let t = match guess.take() {
                    Some((g, t)) if g <= n && e.speech_bounds(&seg[g..n]).is_none() => t,
                    _ => e.transcribe(&seg[..n], &self.lang, &words)?,
                };
                if !t.text.is_empty() { parts.push(t); }
                if self.note {
                    self.samples.lock().drain(..start + n); // a long note mustn't pile up audio
                    start = 0;
                    note_id = self.save_note(note_id, &parts);
                } else { start += n; }
                continue;
            }
            if done {
                let t = match guess {
                    Some((g, t)) if seg.len() - g < RATE / 10 || e.speech_bounds(&seg[g..]).is_none() => t,
                    _ => e.transcribe(&seg, &self.lang, &words)?,
                };
                if !t.text.is_empty() { parts.push(t); }
                if self.note { self.save_note(note_id, &parts); }
                return Ok(Some(parts));
            }
            let fresh = seg.len() - guess.as_ref().map_or(0, |g| g.0);
            if !self.note && fresh > RATE * 6 / 10 && paused(&seg) {
                let t = e.transcribe(&seg, &self.lang, &words)?;
                guess = Some((seg.len(), t));
                continue;
            }
            std::thread::sleep(Duration::from_millis(30));
        }
    }

    fn save_note(&self, id: Option<i64>, parts: &[Heard]) -> Option<i64> {
        if parts.is_empty() { return id; }
        let done: Vec<Heard> = parts.iter().map(|p| {
            let r = text::Rules { snippets: vec![], trailing_space: false, style: "formal".into(), profile: Default::default(), ..rules("", std::slice::from_ref(p)) };
            Heard { text: text::finish(&p.text, &r), lang: p.lang }
        }).collect();
        let body = if done.iter().any(|p| p.text.contains('\n')) { done.iter().map(|p| p.text.as_str()).collect::<Vec<_>>().join("\n") } else { join(&done) };
        let meeting = calendar::current(&app().meetings.read(), self.ts).map(|m| m.title.clone()).filter(|t| !t.is_empty());
        let title = meeting.unwrap_or_else(|| body.split_whitespace().take(7).collect::<Vec<_>>().join(" "));
        let id = app().db.save_note("notes", id, self.ts, title.trim_end_matches(['.', ',']), &body, self.started.elapsed().as_millis() as i64).ok();
        app().emit("notes", id);
        id
    }

    fn deliver(self, heard: Vec<Heard>) {
        let raw = join(&heard);
        if self.note {
            report(View::Message(if raw.is_empty() { "No speech heard" } else { "Note saved" }.into()));
            return;
        }
        let spoken = raw.trim();
        if let Some(p) = profile::command(spoken) {
            app().update(|s| s.profile = p.into());
            tray::refresh();
            report(View::Message(format!("{} profile is on", profile::name(p))));
            return;
        }
        let asked = if app().settings.read().emoji { emoji::describe(spoken) } else { None };
        if asked == Some(emoji::Ask::Which) {
            report(View::Message("Say which one, like “fire emoji”".into()));
            store(&self.samples.lock(), spoken, "ok", self.ts, self.started.elapsed().as_millis() as i64, 0, &self.target.1);
            return;
        }
        let out = if let Some(emoji::Ask::Text(t)) = asked { if app().settings.read().trailing_space { t + " " } else { t } } else { extras(text::finish(&raw, &rules(&self.target.0, &heard)), &self.target.0) };
        let released = self.ctl.released.lock().unwrap_or_else(Instant::now);
        let ms = released.duration_since(self.started).as_millis() as i64;
        if out.trim().is_empty() {
            report(View::Message("Didn't catch that".into()));
            return;
        }
        let mut typed = true;
        if native::accessibility() {
            report(View::Idle);
            typed = put(out.clone(), &native::frontmost().0);
            if typed && app().settings.read().auto_dictionary { let t = out.clone(); std::thread::spawn(move || learn(&t)); }
        } else {
            let t = out.trim_end().to_string();
            on_main(move || native::copy(&t));
            report(View::Message("Copied. Allow Accessibility to auto-paste".into()));
        }
        let latency = released.elapsed().as_millis() as i64;
        store(&self.samples.lock(), out.trim_end(), "ok", self.ts, ms, latency, &self.target.1);
        tray::refresh();
        if typed && app().settings.read().onboarded { tips::after_dictation(); }
    }
}

/// Steps that depend on the app being typed into: project names in editors, a signature in email.
fn extras(mut t: String, bundle: &str) -> String {
    let s = app().settings.read();
    if settings::is_editor(bundle) { if let Some(p) = app().project.read().as_ref() { t = p.apply(&t, s.file_tagging && settings::tags_files(bundle)); } }
    // Short dictations in a mail app are usually edits, not whole emails.
    if s.email_signature && settings::category(bundle) == "email" && text::count_words(&t) >= 20 { t = format!("{}\n\nDictated with Open Wispr", t.trim_end()); }
    t
}

/// Watch the text just typed for a while; if the user fixes a name in it, remember the fix.
fn learn(typed: &str) {
    std::thread::sleep(Duration::from_millis(900));
    let Some(field) = native::Field::focused() else { return };
    let Some(first) = field.text().filter(|t| t.contains(typed.trim())) else { return };
    let mut last = first.clone();
    for _ in 0..15 {
        std::thread::sleep(Duration::from_secs(2));
        // Sending a message empties the field; keep what was there before.
        match field.text() { Some(t) if t.len() * 2 > first.len() => last = t, _ => break }
    }
    if last == first { return; }
    for (heard, right) in code::corrections(typed, &last).into_iter().take(3) {
        let known = app().db.pairs("dictionary").unwrap_or_default().iter().any(|p| p.a.eq_ignore_ascii_case(&heard) || p.b == right);
        if !known && app().db.save_pair("dictionary", None, &heard, &right).is_ok() {
            report(View::Message(format!("Added “{right}” to your dictionary")));
            app().emit("pairs", ());
        }
    }
}

/// The speaker has gone quiet for the last 0.3 s, judged against how loud they just were.
fn paused(seg: &[f32]) -> bool {
    let tail = RATE * 3 / 10;
    if seg.len() < tail * 2 { return false; }
    let rms = |s: &[f32]| (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt();
    let recent = &seg[seg.len().saturating_sub(4 * RATE)..seg.len() - tail];
    let loud = recent.chunks(RATE / 20).map(rms).fold(0.0, f32::max);
    loud > 0.003 && rms(&seg[seg.len() - tail..]) < loud * 0.12
}

pub fn on_main(f: impl FnOnce() + Send + 'static) { let _ = app().handle.run_on_main_thread(f); }

/// Re-run a stored recording (Recover, Retry).
pub fn redo(id: i64) -> anyhow::Result<String> {
    let pcm = audio::read_wav(&audio_file(id))?;
    let lang = Lang::of(&app().settings.read());
    let heard = app().engine.transcribe_long(&pcm, &lang, &words())?;
    let raw = join(&heard);
    let mut r = rules("", &heard);
    r.trailing_space = false;
    let t = text::finish(&raw, &r);
    if t.is_empty() { anyhow::bail!("No speech found in this recording"); }
    app().db.set_text(id, &t, text::count_words(&t))?;
    app().emit("dictations", id);
    Ok(t)
}
