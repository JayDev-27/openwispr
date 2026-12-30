//! Commands: `open-wispr mcp` serves notes to AI apps; `convert|install|bench|mics|capture-check` are for development.
use crate::{audio, engine::*, models};
use std::path::Path;
use std::sync::{atomic::AtomicU32, Arc};
use std::time::{Duration, Instant};

pub fn run(a: &[String]) -> bool {
    let s: Vec<&str> = a.iter().map(String::as_str).collect();
    match s.as_slice() {
        ["mcp"] => crate::mcp::serve(),
        ["convert", src] => {
            let t = Instant::now();
            let dst = models::path(models::HINGLISH);
            models::convert(Path::new(src), &dst, &mut |_| {}).expect("convert");
            println!("wrote {} in {:?}", dst.display(), t.elapsed());
        }
        ["bench", lang, files @ ..] => {
            whisper_rs::install_logging_hooks();
            // "en", "hinglish", or several to detect between: "en,hi,fr"
            let on: Vec<String> = lang.split(',').map(String::from).collect();
            let (e, lang) = (Engine::default(), Lang::new(if on.len() > 1 { DETECT } else { lang }, &on));
            let t = Instant::now();
            e.ensure(&lang).expect("load");
            println!("load+warm {:?}", t.elapsed());
            let words: Vec<String> = std::env::var("OW_WORDS").map(|w| w.split(',').map(String::from).collect()).unwrap_or_default();
            for f in files {
                let pcm = audio::read_wav(Path::new(f)).expect("wav");
                let mut ms = vec![];
                let mut out = String::new();
                for _ in 0..std::env::var("OW_RUNS").ok().and_then(|v| v.parse().ok()).unwrap_or(3) {
                    let t = Instant::now();
                    let h = e.transcribe_long(&pcm, &lang, &words).expect("transcribe");
                    out = format!("[{}] {}", h.last().and_then(|h| h.lang).map_or("-", |l| l.id), join(&h));
                    ms.push(t.elapsed().as_millis());
                }
                println!("{:5.1}s audio  {:?} ms  {}\n    {out}", pcm.len() as f32 / RATE as f32, ms, f.rsplit('/').next().unwrap());
            }
        }
        ["install", ids @ ..] => for id in ids {
            models::install(id, &Default::default(), &mut |_, _| {}).unwrap_or_else(|e| panic!("{id}: {e}"));
            println!("{id} installed");
        },
        // Runs each line of standard input through the text pipeline.
        ["format", profile] => {
            let r = crate::text::Rules { cleanup: "light".into(), spoken_punctuation: true, lists: true, emoji: true, profile: crate::profile::active(profile, ""), style: "formal".into(), ..Default::default() };
            for l in std::io::stdin().lines().map_while(Result::ok) { println!("{}\n", crate::text::finish(&l, &r)); }
        }
        ["mics"] => {
            for m in audio::mics() { println!("{m:?}"); }
            println!("auto → {:?}", audio::choose("auto").map(|m| m.name));
        }
        // Opens the chosen mic for two seconds and reports whether playback was disturbed.
        ["capture-check", pref] => {
            let before = audio::output_state();
            let t = Instant::now();
            let level = Arc::new(AtomicU32::new(0));
            let mut r = audio::Recorder::start(pref, level).expect("start");
            let opened = t.elapsed();
            let first = loop {
                if !r.samples.lock().is_empty() || t.elapsed() > Duration::from_secs(3) { break t.elapsed(); }
                std::thread::sleep(Duration::from_millis(1));
            };
            std::thread::sleep(Duration::from_secs(2));
            let during = audio::output_state();
            let mic = r.mic.name.clone();
            r.halt();
            let n = r.samples.lock().len();
            std::thread::sleep(Duration::from_millis(300));
            let after = audio::output_state();
            println!("mic {mic}: open {opened:?}, first audio {first:?}, {n} samples\nbefore {before:?}\nduring {during:?}\nafter  {after:?}");
            println!("playback untouched: {}", before.rate == during.rate && before.volume == during.volume && before.muted == during.muted && before.rate == after.rate && before.volume == after.volume);
        }
        _ => return false,
    }
    true
}
