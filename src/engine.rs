//! Speech engine: Silero speech check + whisper.cpp on Metal.
use crate::models;
use anyhow::{anyhow, Result};
use parking_lot::Mutex;
use std::path::PathBuf;
use std::time::Instant;
use whisper_rs::{
    FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperState,
    WhisperVadContext, WhisperVadContextParams,
};

pub const RATE: usize = 16_000;
/// Speech needed to tell English from Hindi.
pub const TELLS: usize = RATE * 5 / 2;

/// What the user speaks, and therefore which model and script we use.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    /// English + Hindi + mixed speech, written in Roman letters.
    Hinglish,
    English,
    /// Hindi in Devanagari. Sentences spoken in English stay in English.
    Hindi,
}
impl Lang {
    pub fn parse(s: &str) -> Lang {
        match s {
            "en" => Lang::English,
            "hi" => Lang::Hindi,
            _ => Lang::Hinglish,
        }
    }
    pub fn model(self) -> &'static str {
        if self == Lang::Hinglish { models::HINGLISH } else { models::MULTI }
    }
}

struct Loaded {
    id: &'static str,
    // `state` must drop before `_ctx`; fields drop in declaration order.
    state: WhisperState,
    _ctx: WhisperContext,
}

#[derive(Default)]
pub struct Engine {
    loaded: Mutex<Option<Loaded>>,
    vad: Mutex<Option<WhisperVadContext>>,
    last_used: Mutex<Option<Instant>>,
}

impl Engine {
    pub fn is_loaded(&self) -> bool {
        self.loaded.try_lock().map(|l| l.is_some()).unwrap_or(true)
    }

    /// Load the model for `lang` if it is not the one already in memory.
    pub fn ensure(&self, lang: Lang) -> Result<()> {
        *self.last_used.lock() = Some(Instant::now());
        let mut slot = self.loaded.lock();
        let id = lang.model();
        if slot.as_ref().is_some_and(|l| l.id == id) {
            return Ok(());
        }
        *slot = None; // free the old model first: only one is ever resident
        let path = models::path(id);
        if !path.exists() {
            return Err(anyhow!("The speech model isn't downloaded yet"));
        }
        let mut p = WhisperContextParameters::default();
        p.use_gpu(true).flash_attn(true);
        let ctx = WhisperContext::new_with_params(&path, p)?;
        let mut state = ctx.create_state()?;
        // Warm up so the first real dictation doesn't pay for Metal pipeline setup.
        let _ = state.full(params("en", audio_ctx(0), "", 0.0), &vec![0.0f32; RATE + 1600]);
        *slot = Some(Loaded { id, state, _ctx: ctx });
        Ok(())
    }

    pub fn unload(&self) {
        *self.loaded.lock() = None;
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

    /// With Hindi chosen, notice a sentence spoken in English. A short phrase is always Hindi: a
    /// second or two of speech is too little to tell ("haan, theek hai" was heard as English).
    pub fn detect(&self, audio: &[f32]) -> Result<&'static str> {
        if audio.len() < TELLS { return Ok("hi"); }
        let mut slot = self.loaded.lock();
        let l = slot.as_mut().ok_or_else(|| anyhow!("model not loaded"))?;
        l.state.pcm_to_mel(audio, 4)?;
        let (_, probs) = l.state.lang_detect(0, 4)?;
        let p = |c: &str| whisper_rs::get_lang_id(c).and_then(|i| probs.get(i as usize).copied()).unwrap_or(0.0);
        // Spoken Hindi and Urdu are the same to the detector; count both as Hindi. The user chose
        // Hindi, so English has to be clearly ahead.
        Ok(if 2.0 * (p("hi") + p("ur")) > p("en") { "hi" } else { "en" })
    }

    /// Transcribe up to ~28 s of 16 kHz mono audio. Empty string when there is no speech.
    pub fn transcribe(&self, audio: &[f32], lang: Lang, detected: Option<&'static str>, prompt: &str) -> Result<String> {
        let Some((a, b)) = self.speech_bounds(audio) else { return Ok(String::new()) };
        self.ensure(lang)?;
        let mut pcm = audio[a..b].to_vec();
        normalise(&mut pcm);
        let seconds = pcm.len() as f32 / RATE as f32;
        // whisper.cpp refuses clips under 1 s, and a little trailing silence stops clipped endings.
        pcm.resize((pcm.len() + RATE / 4).max(RATE + RATE / 10), 0.0);
        let code = match lang {
            Lang::Hinglish | Lang::English => "en", // the Hinglish model was trained with the "en" tag
            Lang::Hindi => match detected {
                Some(c) => c,
                None => self.detect(&pcm)?,
            },
        };
        let ctx = audio_ctx(pcm.len());
        let mut slot = self.loaded.lock();
        let state = &mut slot.as_mut().ok_or_else(|| anyhow!("model not loaded"))?.state;
        state.full(params(code, ctx, prompt, 0.0), &pcm)?;
        let mut text = collect(state);
        if confidence(state) < UNSURE || looks_broken(&text, seconds) {
            // The short encoder window sometimes drops or garbles words, and the model's own
            // confidence shows it. Redo those with the full window.
            state.full(params(code, 0, prompt, 0.0), &pcm)?;
            text = collect(state);
            if looks_broken(&text, seconds) {
                state.full(params(code, 0, "", 0.2), &pcm)?;
                text = collapse_loops(&collect(state));
            }
        }
        // The Hinglish model writes "nan" for speech it can't make out.
        if text.trim_matches(|c: char| !c.is_alphanumeric()).eq_ignore_ascii_case("nan") {
            text.clear();
        }
        *self.last_used.lock() = Some(Instant::now());
        Ok(text)
    }

    /// Transcribe audio of any length by cutting it at pauses.
    pub fn transcribe_long(&self, audio: &[f32], lang: Lang, prompt: &str) -> Result<String> {
        self.ensure(lang)?;
        let mut out: Vec<String> = vec![];
        let mut start = 0;
        while start < audio.len() {
            let end = next_cut(&audio[start..], true).map(|n| start + n).unwrap_or(audio.len());
            let t = self.transcribe(&audio[start..end], lang, None, prompt)?;
            if !t.is_empty() {
                out.push(t);
            }
            start = end;
        }
        Ok(out.join(" "))
    }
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

fn params<'a>(lang: &'a str, ctx: i32, prompt: &str, temp_inc: f32) -> FullParams<'a, 'a> {
    let mut p = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    p.set_n_threads(4);
    p.set_language(Some(lang));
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
    if !prompt.is_empty() {
        p.set_initial_prompt(prompt);
    }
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
    fn spots_loops() {
        assert!(looks_broken("ok ok ok ok ok", 4.0));
        assert!(looks_broken("Make no mistakes. Make no mistakes. Make no mistakes.", 1.0));
        assert!(!looks_broken("no no no stop", 2.0));
        assert!(looks_broken("kal ki meeting kal ki meeting kal ki meeting kal ki meeting", 9.0));
        assert!(!looks_broken("Haan haan, dekhe hain.", 1.0));
        assert_eq!(collapse_loops("so so so we go we go"), "so we go");
    }
}
