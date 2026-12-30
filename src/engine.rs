//! Speech engine: Silero speech check, then whisper.cpp on Metal for Hinglish or TinyASR for every other language.
use crate::langs::{self, Language};
use crate::models;
use anyhow::{anyhow, Result};
use parking_lot::Mutex;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use std::time::Instant;
use whisper_rs::{
    FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperState,
    WhisperVadContext, WhisperVadContextParams,
};

pub const RATE: usize = 16_000;

/// What the user speaks, and therefore which model and script we use.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Lang {
    /// English + Hindi + mixed speech, written in Roman letters.
    Hinglish,
    /// One language, or several to choose from by ear. Never empty.
    Tiny(Vec<&'static Language>),
}
impl Lang {
    /// `chosen` is a language, "hinglish", or "detect" for any of the `enabled` ones.
    pub fn new(chosen: &str, enabled: &[String]) -> Lang {
        if chosen == models::HINGLISH { return Lang::Hinglish; }
        let mut l: Vec<_> = if chosen == DETECT { enabled.iter().filter_map(|x| langs::find(x)).collect() } else { langs::find(chosen).into_iter().collect() };
        if l.is_empty() { l.push(&langs::ALL[0]); }
        Lang::Tiny(l)
    }
    pub fn of(s: &crate::settings::Settings) -> Lang { Lang::new(&s.language, &s.languages) }
    /// Everything that has to be downloaded first.
    pub fn models(&self) -> Vec<&'static str> {
        let Lang::Tiny(l) = self else { return vec![models::HINGLISH] };
        let mut m: Vec<&str> = vec![];
        for x in l { if !m.contains(&x.pack) { m.push(x.pack); } }
        if l.len() > 1 { m.push(models::LID); }
        m
    }
    pub fn missing(&self) -> Vec<&'static str> { self.models().into_iter().filter(|m| !models::installed(m)).collect() }
}
/// The language setting that listens for any enabled language.
pub const DETECT: &str = "detect";

/// A transcript and what it's written in; `None` is Hinglish.
#[derive(Clone, Default, Debug)]
pub struct Heard { pub text: String, pub lang: Option<&'static Language> }
/// Sentences in order, with a space between them where the script uses one.
pub fn join(parts: &[Heard]) -> String {
    let mut out = String::new();
    let mut tight = true;
    for p in parts.iter().filter(|p| !p.text.is_empty()) {
        let bare = p.lang.is_some_and(|l| l.unspaced());
        if !out.is_empty() && !(tight && bare) { out.push(' '); }
        out.push_str(&p.text);
        tight = bare;
    }
    out
}

struct Loaded {
    // `state` must drop before `_ctx`; fields drop in declaration order.
    state: WhisperState,
    _ctx: WhisperContext,
}

#[derive(Default)]
pub struct Engine {
    loaded: Mutex<Option<Loaded>>,
    /// TinyASR downloads in memory, the latest used last. About 100 MB each.
    packs: Mutex<Vec<(&'static str, Arc<tinyasr::Models>)>>,
    lid: Mutex<Option<tinyasr::lid::Model>>,
    /// The language last heard, for when a phrase is too short to tell.
    last: Mutex<Option<&'static Language>>,
    vad: Mutex<Option<WhisperVadContext>>,
    last_used: Mutex<Option<Instant>>,
}

impl Engine {
    pub fn is_loaded(&self) -> bool {
        self.loaded.try_lock().map(|l| l.is_some()).unwrap_or(true) || self.packs.try_lock().map(|p| !p.is_empty()).unwrap_or(true)
    }

    /// Load what `lang` needs if it is not in memory yet, and free what it doesn't.
    pub fn ensure(&self, lang: &Lang) -> Result<()> {
        *self.last_used.lock() = Some(Instant::now());
        let Lang::Tiny(l) = lang else {
            self.packs.lock().clear();
            *self.lid.lock() = None;
            return self.ensure_whisper();
        };
        *self.loaded.lock() = None;
        if l.len() > 1 { self.ensure_lid()?; } else { *self.lid.lock() = None; }
        self.packs.lock().retain(|p| l.iter().any(|x| x.pack == p.0));
        for x in l {
            // With many languages the others load when they are first heard, in about 0.1 s.
            if self.packs.lock().len() >= PACKS { break; }
            self.pack(x.pack)?;
        }
        // The first speech check after an update takes seconds while macOS prepares Metal, so do it now.
        if self.vad.lock().is_none() { self.speech_bounds(&vec![0.0; RATE]); }
        Ok(())
    }

    fn ensure_whisper(&self) -> Result<()> {
        let mut slot = self.loaded.lock();
        if slot.is_some() { return Ok(()); }
        let path = models::path(models::HINGLISH);
        if !path.exists() { return Err(anyhow!("The speech model isn't downloaded yet")); }
        let mut p = WhisperContextParameters::default();
        p.use_gpu(true).flash_attn(true);
        let ctx = WhisperContext::new_with_params(&path, p)?;
        let mut state = ctx.create_state()?;
        // Warm up so the first real dictation doesn't pay for Metal pipeline setup.
        let _ = state.full(params(audio_ctx(0), 0.0), &vec![0.0f32; RATE + 1600]);
        *slot = Some(Loaded { state, _ctx: ctx });
        Ok(())
    }

    fn ensure_lid(&self) -> Result<()> {
        let mut slot = self.lid.lock();
        if slot.is_some() { return Ok(()); }
        let b = std::fs::read(models::path(models::LID)).map_err(|_| anyhow!("Language detection isn't downloaded yet"))?;
        let mut m = tinyasr::lid::Model::from_bytes(&b).map_err(|e| anyhow!(e))?;
        m.set_vad(silero()).map_err(|e| anyhow!(e))?;
        m.set_threads(threads());
        *slot = Some(m);
        Ok(())
    }

    fn pack(&self, id: &'static str) -> Result<Arc<tinyasr::Models>> {
        let mut packs = self.packs.lock();
        if let Some(i) = packs.iter().position(|p| p.0 == id) {
            let p = packs.remove(i);
            packs.push(p);
        } else {
            let asr = std::fs::read(models::path(id)).map_err(|_| anyhow!("The speech model isn't downloaded yet"))?;
            let mut m = tinyasr::Models::load(tinyasr::Files { asr: &asr, vad: silero() }).map_err(|e| anyhow!(e))?;
            m.set_threads(threads());
            if packs.len() >= PACKS { packs.remove(0); }
            packs.push((id, Arc::new(m)));
        }
        Ok(packs[packs.len() - 1].1.clone())
    }

    pub fn unload(&self) {
        *self.loaded.lock() = None;
        self.packs.lock().clear();
        *self.lid.lock() = None;
    }

    pub fn idle_secs(&self) -> u64 {
        self.last_used.lock().map(|t| t.elapsed().as_secs()).unwrap_or(0)
    }

    /// Start and end (in samples) of the speech in `audio`, or None when nobody spoke.
    pub fn speech_bounds(&self, audio: &[f32]) -> Option<(usize, usize)> {
        const FRAME: usize = 512;
        let mut slot = self.vad.lock();
        if slot.is_none() {
            let mut p = WhisperVadContextParams::default();
            p.set_n_threads(2);
            p.set_use_gpu(false);
            *slot = WhisperVadContext::new(vad_path().to_str()?, p).ok();
        }
        let Some(vad) = slot.as_mut() else { return Some((0, audio.len())) };
        if vad.detect_speech(audio).is_err() {
            return Some((0, audio.len()));
        }
        let probs = vad.probabilities();
        let voiced = probs.iter().filter(|p| **p > 0.5).count();
        if voiced < 3 {
            return None; // under ~100 ms of speech
        }
        let first = probs.iter().position(|p| *p > 0.35)?;
        let last = probs.iter().rposition(|p| *p > 0.35)?;
        let pad = RATE / 5;
        Some(((first * FRAME).saturating_sub(pad), ((last + 1) * FRAME + pad).min(audio.len())))
    }

    /// The enabled languages this may be, best first. When it's hard to tell, the one heard last comes first.
    fn detect(&self, audio: &[f32], among: &[&'static Language]) -> Result<Vec<&'static Language>> {
        if among.len() == 1 { return Ok(among.to_vec()); }
        self.ensure_lid()?;
        let codes: Vec<&str> = among.iter().map(|l| l.code).collect();
        let heard = self.lid.lock().as_ref().and_then(|m| m.detect(audio, &codes));
        let last = self.last.lock().filter(|l| among.contains(l));
        let guess = heard.as_ref().and_then(|(c, _)| among.iter().find(|l| l.code.eq_ignore_ascii_case(c)).copied());
        let sure = heard.is_some_and(|(_, p)| p >= SURE);
        let mut out: Vec<&'static Language> = vec![];
        for l in (if sure { [guess, last] } else { [last, guess] }).into_iter().flatten().chain(among.iter().copied()) { if !out.contains(&l) { out.push(l); } }
        out.truncate(TRIES);
        Ok(out)
    }

    /// Transcribe up to ~28 s of 16 kHz mono audio. Empty when there is no speech. `words` are spellings to prefer.
    pub fn transcribe(&self, audio: &[f32], lang: &Lang, words: &[String]) -> Result<Heard> {
        let Some((a, b)) = self.speech_bounds(audio) else { return Ok(Heard::default()) };
        let mut pcm = audio[a..b].to_vec();
        normalise(&mut pcm);
        let heard = match lang {
            Lang::Hinglish => Heard { text: self.hinglish(pcm)?, lang: None },
            Lang::Tiny(among) => {
                *self.loaded.lock() = None;
                let mut h = Heard::default();
                // The wrong language often hears nothing at all in a short phrase.
                for l in self.detect(&pcm, among)? {
                    h = Heard { text: self.tiny(pcm.clone(), l, words)?, lang: Some(l) };
                    if !h.text.is_empty() { *self.last.lock() = Some(l); break; }
                }
                h
            }
        };
        *self.last_used.lock() = Some(Instant::now());
        Ok(heard)
    }

    fn tiny(&self, speech: Vec<f32>, l: &'static Language, words: &[String]) -> Result<String> {
        let m = self.pack(l.pack)?;
        // Without a moment of quiet first, the model can miss the opening word or a whole short phrase.
        // Of 0 to 1 s, half a second got the fewest letters wrong over 39 clips in 31 languages.
        // It also needs a pause at the end to hear that the sentence is over.
        let mut pcm = vec![0.0; RATE / 2];
        pcm.extend(speech);
        pcm.resize(pcm.len() + RATE / 2, 0.0);
        let mut t = tinyasr::Transcription::new(&m, l.code, tinyasr::DEFAULT_BEAM).map_err(|e| anyhow!(e))?;
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        t.set_context_phrases(&words, NUDGE);
        t.push(&pcm);
        t.finish();
        let mut s = String::new();
        for w in t.flatten() {
            if !w.join && !s.is_empty() { s.push(' '); }
            s.push_str(&w.text);
        }
        Ok(ended(s.trim()))
    }

    fn hinglish(&self, mut pcm: Vec<f32>) -> Result<String> {
        self.ensure(&Lang::Hinglish)?;
        let seconds = pcm.len() as f32 / RATE as f32;
        // whisper.cpp refuses clips under 1 s, and a little trailing silence stops clipped endings.
        pcm.resize((pcm.len() + RATE / 4).max(RATE + RATE / 10), 0.0);
        let ctx = audio_ctx(pcm.len());
        let mut slot = self.loaded.lock();
        let state = &mut slot.as_mut().ok_or_else(|| anyhow!("model not loaded"))?.state;
        state.full(params(ctx, 0.0), &pcm)?;
        let mut text = collect(state);
        if confidence(state) < UNSURE || looks_broken(&text, seconds) {
            // The short encoder window sometimes drops or garbles words, and the model's own
            // confidence shows it. Redo those with the full window.
            state.full(params(0, 0.0), &pcm)?;
            text = collect(state);
            if looks_broken(&text, seconds) {
                state.full(params(0, 0.2), &pcm)?;
                text = collapse_loops(&collect(state));
            }
        }
        // The Hinglish model writes "nan" for speech it can't make out.
        if text.trim_matches(|c: char| !c.is_alphanumeric()).eq_ignore_ascii_case("nan") {
            text.clear();
        }
        Ok(text)
    }

    /// Transcribe audio of any length by cutting it at pauses.
    pub fn transcribe_long(&self, audio: &[f32], lang: &Lang, words: &[String]) -> Result<Vec<Heard>> {
        self.ensure(lang)?;
        let mut out = vec![];
        let mut start = 0;
        while start < audio.len() {
            let end = next_cut(&audio[start..], true).map(|n| start + n).unwrap_or(audio.len());
            let t = self.transcribe(&audio[start..end], lang, words)?;
            if !t.text.is_empty() { out.push(t); }
            start = end;
        }
        Ok(out)
    }
}

/// How many TinyASR downloads stay in memory at once.
const PACKS: usize = 3;
/// How sure the detector has to be before we switch language. On test clips, sentences scored above 0.75, and
/// phrases of about a second it got wrong scored 0.11.
const SURE: f32 = 0.2;
/// How many languages to try on a phrase before deciding that nobody said anything.
const TRIES: usize = 5;
/// How hard to push for the user's own spellings. At 2.5 they change nothing; at 6 they turn up unspoken.
const NUDGE: f32 = 4.0;

/// TinyASR trails off with "..." when it thinks the speaker will go on. Here they let go of the key.
fn ended(t: &str) -> String {
    match t.strip_suffix("...").or(t.strip_suffix('…')) {
        Some(s) if !s.is_empty() => format!("{}.", s.trim_end()),
        _ => t.into(),
    }
}

/// The performance cores, up to the four TinyASR makes good use of.
fn threads() -> usize {
    crate::native::fast_cores().clamp(1, 4)
}

/// TinyASR's copy of Silero, which ships inside the binary.
fn silero() -> &'static [u8] {
    static B: OnceLock<Vec<u8>> = OnceLock::new();
    B.get_or_init(|| {
        let mut v = vec![];
        let _ = std::io::Read::read_to_end(&mut flate2::read::GzDecoder::new(&include_bytes!("../assets/silero-vad.onnx.gz")[..]), &mut v);
        v
    })
}

/// Average token log-probability below which a short-window result is redone. On test clips every
/// result above -0.10 matched the full window, and every one that differed was below -0.16.
const UNSURE: f32 = -0.12;

fn confidence(state: &WhisperState) -> f32 {
    let (mut sum, mut n) = (0.0f32, 0);
    for seg in state.as_iter() {
        for i in 0..seg.n_tokens() {
            if let Some(t) = seg.get_token(i) {
                sum += t.token_probability().max(1e-6).ln();
                n += 1;
            }
        }
    }
    if n == 0 { f32::MIN } else { sum / n as f32 }
}

/// Encoder window cut to the clip's length, about twice as fast as the full 30 s window.
fn audio_ctx(samples: usize) -> i32 {
    let want = (samples as f32 / RATE as f32 * 50.0) as i32 + 128;
    (((want + 63) / 64) * 64).clamp(768, 1500)
}

fn params(ctx: i32, temp_inc: f32) -> FullParams<'static, 'static> {
    let mut p = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    p.set_n_threads(4);
    p.set_language(Some("en")); // the Hinglish model was trained with the "en" tag
    p.set_translate(false);
    p.set_no_context(true);
    p.set_no_timestamps(true);
    p.set_single_segment(true);
    p.set_suppress_blank(true);
    p.set_suppress_nst(true);
    p.set_temperature(0.0);
    p.set_temperature_inc(temp_inc);
    p.set_audio_ctx(ctx);
    p.set_print_progress(false);
    p.set_print_realtime(false);
    p.set_print_timestamps(false);
    p.set_print_special(false);
    p
}

fn collect(state: &WhisperState) -> String {
    let mut s = String::new();
    for seg in state.as_iter() {
        if let Ok(t) = seg.to_str_lossy() {
            s.push_str(&t);
        }
    }
    s.trim().to_string()
}

/// Loops ("the the the…") or far more words than anyone can say in that time.
fn looks_broken(text: &str, seconds: f32) -> bool {
    let w: Vec<String> = text.split_whitespace().map(|w| w.to_lowercase()).collect();
    if w.len() as f32 > seconds * 7.0 + 6.0 {
        return true;
    }
    // One word may honestly repeat three times ("no no no"); a phrase almost never does.
    (1..=8).any(|n| {
        let r = if n == 1 { 5 } else { 3 };
        w.len() >= n * r && (0..=w.len() - n * r).any(|i| (1..r).all(|k| w[i..i + n] == w[i + k * n..i + (k + 1) * n]))
    })
}

fn collapse_loops(text: &str) -> String {
    let mut w: Vec<&str> = text.split_whitespace().collect();
    for n in 1..=6 {
        let mut i = 0;
        while i + 2 * n <= w.len() {
            if (0..n).all(|k| w[i + k].eq_ignore_ascii_case(w[i + n + k])) {
                w.drain(i + n..i + 2 * n);
            } else {
                i += 1;
            }
        }
    }
    w.join(" ")
}

/// Bring quiet microphones up to a sensible level without clipping.
fn normalise(pcm: &mut [f32]) {
    let peak = pcm.iter().fold(0f32, |m, s| m.max(s.abs()));
    if peak > 0.0005 && peak < 0.5 {
        let g = (0.6 / peak).min(20.0);
        pcm.iter_mut().for_each(|s| *s *= g);
    }
}

/// Where to cut `audio` so finished sentences can be transcribed while the user is still talking.
/// Cuts in a pause of 0.5 s or more once there are 8 s; past 24 s, at the quietest recent spot.
pub fn next_cut(audio: &[f32], ended: bool) -> Option<usize> {
    const HOP: usize = RATE / 50;
    const MIN: usize = 8 * 50;
    const MAX: usize = 24 * 50;
    if audio.len() < MIN * HOP || (ended && audio.len() <= 27 * RATE) {
        return None;
    }
    let rms: Vec<f32> = audio.chunks_exact(HOP).map(|c| (c.iter().map(|s| s * s).sum::<f32>() / HOP as f32).sqrt()).collect();
    let mut sorted = rms.clone();
    sorted.sort_by(f32::total_cmp);
    let floor = sorted[sorted.len() / 10];
    let loud = sorted[sorted.len() * 9 / 10];
    let gate = (floor * 2.5).min(loud * 0.25).max(0.0008);
    let mut run = 0;
    for (i, r) in rms.iter().enumerate() {
        run = if *r < gate { run + 1 } else { 0 };
        if i >= MIN && run >= 25 {
            return Some((i - run / 2) * HOP);
        }
        if i >= MAX {
            break;
        }
    }
    if rms.len() > MAX {
        let from = MAX - 6 * 50;
        let k = (from..MAX - 5).min_by(|a, b| {
            rms[*a..*a + 5].iter().sum::<f32>().total_cmp(&rms[*b..*b + 5].iter().sum::<f32>())
        })?;
        return Some((k + 2) * HOP);
    }
    None
}

/// The 0.9 MB Silero model ships inside the binary; whisper.cpp wants a file.
fn vad_path() -> PathBuf {
    static BYTES: &[u8] = include_bytes!("../assets/ggml-silero-v6.2.0.bin");
    let p = models::dir().join("silero-v6.2.0.bin");
    if std::fs::metadata(&p).map(|m| m.len()).ok() != Some(BYTES.len() as u64) {
        let _ = std::fs::write(&p, BYTES);
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tone(sec: f32, amp: f32) -> Vec<f32> {
        (0..(sec * RATE as f32) as usize).map(|i| (i as f32 * 0.2).sin() * amp).collect()
    }
    #[test]
    fn cuts_in_the_pause() {
        let mut a = tone(9.0, 0.3);
        a.extend(tone(1.0, 0.0001));
        a.extend(tone(2.0, 0.3));
        let c = next_cut(&a, false).unwrap() as f32 / RATE as f32;
        assert!((9.0..10.0).contains(&c), "{c}");
        assert!(next_cut(&a, true).is_none());
        assert!(next_cut(&tone(5.0, 0.3), false).is_none());
        let long = next_cut(&tone(26.0, 0.3), false).unwrap() / RATE;
        assert!((17..=24).contains(&long));
    }
    #[test]
    fn picks_models() {
        let on = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(Lang::new("hinglish", &[]).models(), ["hinglish"]);
        assert_eq!(Lang::new("hi", &on(&["en", "hi"])).models(), ["hi-mr-ur"]);
        assert_eq!(Lang::new(DETECT, &on(&["hinglish", "en", "ru", "hi"])).models(), ["en-ru-uk", "hi-mr-ur", "tinylid"]);
        assert_eq!(Lang::new("klingon", &[]).models(), ["en-ru-uk"]);
    }
    #[test]
    fn joins_scripts() {
        let h = |t: &str, l: &str| Heard { text: t.into(), lang: langs::find(l) };
        assert_eq!(join(&[h("Hi.", "en"), h("", "en"), h("Bye.", "en")]), "Hi. Bye.");
        assert_eq!(join(&[h("你好。", "zh-Hans"), h("再见。", "zh-Hans"), h("Bye.", "en")]), "你好。再见。 Bye.");
        assert_eq!(ended("Yes..."), "Yes.");
        assert_eq!(ended("..."), "...");
    }
    #[test]
    fn spots_loops() {
        assert!(looks_broken("ok ok ok ok ok", 4.0));
        assert!(looks_broken("Make no mistakes. Make no mistakes. Make no mistakes.", 1.0));
        assert!(!looks_broken("no no no stop", 2.0));
        assert!(looks_broken("kal ki meeting kal ki meeting kal ki meeting kal ki meeting", 9.0));
        assert!(!looks_broken("Haan haan, dekhe hain.", 1.0));
        assert_eq!(collapse_loops("so so so we go we go"), "so we go");
    }
}
