use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Settings {
    pub name: String,
    pub hotkey: String,
    pub mic: String,
    /// The one in use: "hinglish", an id from `langs`, or "detect" for any enabled one.
    pub language: String,
    /// The ones the user picked to switch between.
    pub languages: Vec<String>,
    pub theme: String,
    pub zoom: u32,
    pub launch_at_login: bool,
    pub show_bar: bool,
    pub show_dock: bool,
    pub sounds: bool,
    pub mute_while_dictating: bool,
    /// "bottom" | "left" | "right"
    pub bar_position: String,
    /// Days to keep dictation audio; 0 keeps none.
    pub keep_audio_days: u32,
    /// Free the model after ten idle minutes.
    pub free_memory: bool,
    pub cleanup: String,
    pub styles: BTreeMap<String, String>,
    pub spoken_punctuation: bool,
    pub lists: bool,
    /// "fire emoji" → 🔥
    pub emoji: bool,
    /// "auto" | "normal" | "coding" | "prompting"
    pub profile: String,
    pub trailing_space: bool,
    pub setup_done: Vec<String>,
    /// Cards above the Flow Bar.
    pub suggestions: bool,
    pub announcements: bool,
    pub milestones: bool,
    pub meeting_reminders: bool,
    /// "last" | "new"
    pub scratch_open: String,
    /// Learn names the user corrects after a dictation.
    pub auto_dictionary: bool,
    pub email_signature: bool,
    pub creator_mode: bool,
    /// ⌥M starts and stops Notetaker.
    pub note_shortcut: bool,
    pub calendar: bool,
    pub calendar_asked: bool,
    pub next_meeting_in_bar: bool,
    /// Apps offered under a note's Send menu.
    pub connectors: Vec<String>,
    pub file_tagging: bool,
    pub code_project: String,
    pub starred: bool,
    /// The first-run setup has been finished.
    pub onboarded: bool,
    pub tips_seen: Vec<String>,
    pub last_tip: i64,
    pub last_version: String,
}
impl Default for Settings {
    fn default() -> Self {
        Settings {
            name: String::new(),
            hotkey: "right_option".into(),
            mic: "auto".into(),
            language: "hinglish".into(),
            languages: vec![],
            theme: "dark".into(),
            zoom: 100,
            launch_at_login: false,
            show_bar: true,
            show_dock: true,
            sounds: true,
            mute_while_dictating: false,
            bar_position: "bottom".into(),
            keep_audio_days: 7,
            free_memory: crate::native::ram_gb() <= 8,
            cleanup: "light".into(),
            styles: [("personal", "casual"), ("work", "formal"), ("email", "formal"), ("other", "formal")].map(|(a, b)| (a.into(), b.into())).into(),
            spoken_punctuation: true,
            lists: true,
            emoji: true,
            profile: "auto".into(),
            trailing_space: true,
            setup_done: vec![],
            suggestions: true,
            announcements: true,
            milestones: true,
            meeting_reminders: true,
            scratch_open: "last".into(),
            auto_dictionary: true,
            email_signature: false,
            creator_mode: false,
            note_shortcut: true,
            calendar: false,
            calendar_asked: false,
            next_meeting_in_bar: false,
            connectors: vec![],
            file_tagging: true,
            code_project: String::new(),
            starred: false,
            onboarded: false,
            tips_seen: vec![],
            last_tip: 0,
            last_version: String::new(),
        }
    }
}
impl Settings {
    /// Drop unknown languages, keep the one in use enabled, and detect only when there are two to choose from.
    pub fn check_languages(&mut self) {
        let known = |l: &str| l == "hinglish" || crate::langs::find(l).is_some();
        let mut seen = vec![];
        self.languages.retain(|l| known(l) && !seen.contains(l) && { seen.push(l.clone()); true });
        let detect = self.language == crate::engine::DETECT;
        if detect && self.detectable() >= 2 { return; }
        if detect || !known(&self.language) { self.language = self.languages.first().cloned().unwrap_or_else(|| "hinglish".into()); }
        if !self.languages.contains(&self.language) { self.languages.push(self.language.clone()); }
    }
    /// Hinglish has its own model, so it takes no part in detection.
    pub fn detectable(&self) -> usize { self.languages.iter().filter(|l| *l != "hinglish").count() }
}
fn file() -> std::path::PathBuf { crate::models::data_dir().join("settings.json") }
pub fn load() -> Settings {
    let mut s: Settings = std::fs::read(file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    if s.language == "auto" { s.language = "hi".into(); } // 0.1.1 and earlier had a separate "English · Hindi"
    s.check_languages();
    if s.name.is_empty() { s.name = crate::native::first_name(); }
    s
}
pub fn save(s: &Settings) {
    let tmp = file().with_extension("tmp");
    if std::fs::write(&tmp, serde_json::to_vec_pretty(s).unwrap_or_default()).is_ok() { let _ = std::fs::rename(tmp, file()); }
}

/// Which writing style applies in an app.
pub fn category(bundle: &str) -> &'static str {
    let b = bundle.to_lowercase();
    let any = |l: &[&str]| l.iter().any(|x| b.contains(x));
    if any(&["whatsapp", "telegram", "mobilesms", "discord", "instagram", "signal", "messenger"]) { "personal" }
    else if any(&["slack", "teams", "zoom", "linear", "notion.id"]) { "work" }
    else if any(&["com.apple.mail", "outlook", "spark", "superhuman", "airmail"]) { "email" }
    else { "other" }
}

fn has(bundle: &str, l: &[&str]) -> bool { let b = bundle.to_lowercase(); l.iter().any(|x| b.contains(x)) }
/// Cursor's bundle id is a generated one.
const TAGGERS: &[&str] = &["todesktop.230313mzl4w4u92", "cursor", "windsurf", "codeium", "devin"];
pub fn is_editor(bundle: &str) -> bool { tags_files(bundle) || has(bundle, &["com.microsoft.vscode", "dev.zed", "jetbrains", "com.apple.dt.xcode", "vscodium"]) }
/// Apps for talking to an AI.
pub fn is_ai(bundle: &str) -> bool { has(bundle, &["com.anthropic.claude", "com.openai.", "com.google.gemini", "perplexity", "ai.x.grok", "lmstudio", "ollama", "poe.app", "copilot"]) }
pub fn is_terminal(bundle: &str) -> bool { has(bundle, &["com.apple.terminal", "iterm2", "kitty", "alacritty", "wezterm", "ghostty", "dev.warp", "co.zeit.hyper"]) }
/// Editors whose chat understands "@file".
pub fn tags_files(bundle: &str) -> bool { has(bundle, TAGGERS) }
/// Apps that take text but never tell macOS where the cursor is.
pub fn hides_focus(bundle: &str) -> bool { is_editor(bundle) || has(bundle, &["kitty", "alacritty", "wezterm", "ghostty", "warp", "hyper", "sublimetext", "emacs", "com.microsoft.rdc", "parallels", "vmware", "utmapp"]) }
/// Apps where a surprise card could end up on a shared screen.
pub fn presenting(bundle: &str) -> bool { has(bundle, &["zoom", "teams", "webex", "facetime", "keynote", "powerpoint", "quicktime", "obsproject"]) }

#[cfg(test)]
mod tests {
    use super::*;
    fn with(language: &str, languages: &[&str]) -> (String, Vec<String>) {
        let mut s = Settings { language: language.into(), languages: languages.iter().map(|l| l.to_string()).collect(), ..Default::default() };
        s.check_languages();
        (s.language, s.languages)
    }
    #[test]
    fn languages_stay_sensible() {
        let r = |a: &str, b: &[&str]| (a.to_string(), b.iter().map(|l| l.to_string()).collect::<Vec<_>>());
        assert_eq!(with("hi", &[]), r("hi", &["hi"])); // settings from 0.1.3
        assert_eq!(with("hinglish", &[]), r("hinglish", &["hinglish"]));
        assert_eq!(with("fr", &["en", "en", "xx"]), r("fr", &["en", "fr"]));
        assert_eq!(with("detect", &["en", "hi"]), r("detect", &["en", "hi"]));
        assert_eq!(with("detect", &["hinglish", "en"]), r("hinglish", &["hinglish", "en"]));
    }
}
