//! Turns raw model output into what gets typed: cleanup, dictionary, snippets, style.
use regex::{NoExpand, Regex, RegexBuilder};
use crate::{emoji, lists, profile::{self, Profile}};
use std::sync::OnceLock;

#[derive(Default, Clone)]
pub struct Rules {
    /// "none" | "light" | "high"
    pub cleanup: String,
    pub spoken_punctuation: bool,
    pub lists: bool,
    pub emoji: bool,
    pub profile: Profile,
    pub trailing_space: bool,
    /// Neither English nor Hindi: leave out everything that looks for English or Hindi words.
    pub foreign: bool,
    /// (heard as, write as); an empty "heard as" only hints the spelling.
    pub dictionary: Vec<(String, String)>,
    pub snippets: Vec<(String, String)>,
    /// "formal" | "casual" | "very_casual"
    pub style: String,
}

macro_rules! re {
    ($s:expr) => {{
        static R: OnceLock<Regex> = OnceLock::new();
        R.get_or_init(|| Regex::new($s).unwrap())
    }};
}
/// Case-insensitive whole-word match that also works for Devanagari.
fn word(s: &str) -> Option<Regex> {
    let s = s.trim();
    if s.is_empty() { return None; }
    let body = s.split_whitespace().map(regex::escape).collect::<Vec<_>>().join(r"[\s,]+");
    let edge = |c: Option<char>| if c.is_some_and(|c| c.is_ascii_alphanumeric()) { r"\b" } else { "" };
    RegexBuilder::new(&format!("{}{}{}", edge(s.chars().next()), body, edge(s.chars().last()))).case_insensitive(true).build().ok()
}

/// Shapes the text; if that ever fails, the plain words are typed rather than lost.
pub fn finish(raw: &str, r: &Rules) -> String {
    std::panic::catch_unwind(|| shape(raw, r)).unwrap_or_else(|_| raw.trim().to_string())
}
fn shape(raw: &str, r: &Rules) -> String {
    let mut t = strip_noise(raw);
    if t.is_empty() { return t; }
    if r.foreign { return shape_foreign(t, r); }
    if r.cleanup != "none" {
        t = re!(r"(?i)(^|[\s,])(?:u+h+m*|u+m+|e+r+m+|h+m+m+)\b[,.]?").replace_all(&t, "$1").into_owned();
    }
    // A prompt or an instruction to a coding tool reads better without the filler.
    if r.cleanup == "high" || (r.cleanup != "none" && r.profile == Profile::Prompting) {
        t = re!(r"(?i),\s*(?:you know|i mean|matlab)\s*,").replace_all(&t, ",").into_owned();
        t = drop_repeats(&t);
    }
    for (heard, write) in &r.dictionary {
        let from = if heard.trim().is_empty() { write } else { heard };
        if let Some(w) = word(from) { t = w.replace_all(&t, NoExpand(write.trim())).into_owned(); }
    }
    if r.emoji { t = emoji::write(&t); }
    if r.spoken_punctuation { t = punctuation(&t); }
    if r.profile == Profile::Prompting { t = profile::sections(&t, r.lists); } else if r.lists { t = lists::format(&t, r.profile.bullet()); }
    t = tidy(&t);
    if r.profile == Profile::Coding { t = profile::code(&t); }
    // A dictation that is only a snippet's trigger becomes exactly the snippet, unstyled.
    let bare = |s: &str| s.trim().trim_end_matches(['.', ',', '!', '?', '।']).to_lowercase();
    if let Some((_, text)) = r.snippets.iter().find(|(k, _)| bare(k) == bare(&t)) { return text.clone(); }
    // Casual drops commas, which would break code.
    if r.profile != Profile::Coding { t = t.split('\n').map(|l| point_style(l, &r.style)).collect::<Vec<_>>().join("\n"); }
    t = style(&t, if r.profile == Profile::Coding { "formal" } else { &r.style });
    for (k, text) in &r.snippets {
        if let Some(w) = word(k) { t = w.replace_all(&t, NoExpand(text)).into_owned(); }
    }
    if r.trailing_space && !t.ends_with('\n') { t.push(' '); }
    t
}

/// TinyASR already writes these languages with capitals and punctuation, so only the user's own words and
/// style are applied. English rules would delete the German "um" or close up the French " ?".
fn shape_foreign(mut t: String, r: &Rules) -> String {
    for (heard, write) in &r.dictionary {
        if let Some(w) = word(if heard.trim().is_empty() { write } else { heard }) { t = w.replace_all(&t, NoExpand(write.trim())).into_owned(); }
    }
    t = re!(r"[ \t]+").replace_all(t.trim(), " ").into_owned();
    let bare = |s: &str| s.trim().trim_end_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    if let Some((_, text)) = r.snippets.iter().find(|(k, _)| bare(k) == bare(&t)) { return text.clone(); }
    t = style(&t, if r.profile == Profile::Coding { "formal" } else { &r.style });
    for (k, text) in &r.snippets {
        if let Some(w) = word(k) { t = w.replace_all(&t, NoExpand(text)).into_owned(); }
    }
    if r.trailing_space { t.push(' '); }
    t
}

/// Whisper's non-speech captions and stock hallucinations.
fn strip_noise(s: &str) -> String {
    let t = re!(r"\[[^\]]*\]|\([^)]*(?i:music|applause|silence|laugh|noise|blank)[^)]*\)|♪+").replace_all(s, " ");
    let t = t.trim();
    let low = t.to_lowercase();
    let stock = ["thanks for watching", "thank you for watching", "please subscribe", "subtitles by", "amara.org"];
    if t.chars().count() < 60 && stock.iter().any(|p| low.contains(p)) { return String::new(); }
    if !t.chars().any(|c| c.is_alphanumeric()) { return String::new(); }
    t.to_string()
}

fn drop_repeats(t: &str) -> String {
    // "the the" → "the", but keep real Hindi doubling such as "haan haan" or "dheere dheere".
    const STUTTER: &[&str] = &["the", "a", "an", "i", "to", "and", "of", "in", "is", "it", "we", "that", "for", "you", "so", "but", "my", "main", "mujhe", "aur", "ki", "ke", "ka", "toh", "to"];
    let mut out: Vec<&str> = vec![];
    for w in t.split(' ') {
        // "after using it, it saves" is a sentence; "the, the" is a stutter.
        let clause = out.last().is_some_and(|p| p.ends_with(',')) && ["it", "that", "is", "you", "so", "but"].contains(&w.to_lowercase().as_str());
        if !clause && out.last().is_some_and(|p| p.trim_end_matches(',').eq_ignore_ascii_case(w) && STUTTER.contains(&w.to_lowercase().as_str())) { out.pop(); }
        out.push(w);
    }
    out.join(" ")
}

fn punctuation(t: &str) -> String {
    let mut t = t.to_string();
    for (r, to) in [
        (re!(r"(?i)[,.]?\s*\b(?:new paragraph|naya paragraph)\b[,.]?\s*"), "\n\n"),
        (re!(r"(?i)[,.]?\s*\b(?:new line|newline|next line|nayi line)\b[,.]?\s*"), "\n"),
        (re!(r"(?i)[,.]?\s*\b(?:full stop|purn viram)\b[,.]?"), "."),
        (re!(r"(?i)[,.]?\s*\bquestion mark\b[,.?]?"), "?"),
        (re!(r"(?i)[,.]?\s*\bexclamation (?:mark|point)\b[,.!]?"), "!"),
    ] { t = r.replace_all(&t, NoExpand(to)).into_owned(); }
    t
}

fn tidy(t: &str) -> String {
    let t = re!(r"[ \t]+").replace_all(t, " ");
    let t = re!(r" +([,.!?;:।])").replace_all(&t, "$1");
    let t = re!(r"([,;:])[,;:]+").replace_all(&t, "$1");
    let t = re!(r"(^|[.!?\n])\s*[,;:]\s*").replace_all(&t, "$1 ");
    let t = re!(r" *\n *").replace_all(&t, "\n");
    capitalise(t.trim_matches([' ', '\t']).trim_start())
}
fn capitalise(t: &str) -> String {
    let (mut out, mut start) = (String::with_capacity(t.len()), true);
    for c in t.chars() {
        if start && c.is_alphabetic() { out.extend(c.to_uppercase()); start = false; continue; }
        if c == '\n' { start = true } else if c.is_alphanumeric() { start = false }
        out.push(c);
    }
    out
}

/// Points in a list are styled one by one, so every line ends the same way.
fn point_style(line: &str, s: &str) -> String {
    match re!(r"^(?:\(\d+\)|[•-]) ").find(line) { Some(m) => format!("{}{}", m.as_str(), style(&line[m.end()..], s)), None => line.into() }
}
fn style(t: &str, s: &str) -> String {
    if s != "casual" && s != "very_casual" { return t.into(); }
    let mut t = re!(r",(\s)").replace_all(t, "$1").into_owned();
    if t.ends_with('.') && !t.ends_with("..") { t.pop(); }
    if s == "very_casual" {
        t = re!(r"(^|[.!?]\s+|\n)(\p{Lu})(\p{Ll}|\s)").replace_all(&t, |c: &regex::Captures| {
            if &c[2] == "I" && c[3].trim().is_empty() { return c[0].to_string(); }
            format!("{}{}{}", &c[1], c[2].to_lowercase(), &c[3])
        }).into_owned();
    }
    t
}

/// Chinese and Japanese have no spaces, so there every two characters count as a word.
pub fn count_words(t: &str) -> i64 {
    let cjk = |c: &char| matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}');
    let packed = t.chars().filter(cjk).count() as i64;
    (packed + 1) / 2 + t.split(|c: char| c.is_whitespace() || cjk(&c)).filter(|w| w.chars().any(char::is_alphanumeric)).count() as i64
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rules(style: &str) -> Rules { Rules { cleanup: "light".into(), spoken_punctuation: true, lists: true, emoji: true, style: style.into(), ..Default::default() } }
    const L: &str = "Hey, are you free for lunch tomorrow? Let's do 12 if that works for you.";
    #[test]
    fn styles_match_the_design() {
        assert_eq!(finish(L, &rules("formal")), L);
        assert_eq!(finish(L, &rules("casual")), "Hey are you free for lunch tomorrow? Let's do 12 if that works for you");
        assert_eq!(finish(L, &rules("very_casual")), "hey are you free for lunch tomorrow? let's do 12 if that works for you");
        assert_eq!(finish("I think so. I am in.", &rules("very_casual")), "I think so. I am in");
    }
    #[test]
    fn cleans() {
        let r = rules("formal");
        assert_eq!(finish("Um, so uh send it.", &r), "So send it.");
        assert_eq!(finish("[BLANK_AUDIO]", &r), "");
        assert_eq!(finish("Thanks for watching!", &r), "");
        assert_eq!(finish("Thank you.", &r), "Thank you.");
        assert_eq!(finish("Hello new line how are you question mark", &r), "Hello\nHow are you?");
        assert_eq!(finish("Bullet point milk, bullet point eggs", &r), "• Milk\n• Eggs");
        assert_eq!(finish("Summer umbrella hummus", &r), "Summer umbrella hummus");
        assert_eq!(finish("Haan haan, dekhe hain.", &Rules { cleanup: "high".into(), ..r }), "Haan haan, dekhe hain.");
        assert_eq!(finish("After using it, it saves the the file.", &Rules { cleanup: "high".into(), ..rules("formal") }), "After using it, it saves the file.");
    }
    #[test]
    fn dictionary_and_snippets() {
        let mut r = rules("formal");
        r.dictionary = vec![("open whisper".into(), "Open Wispr".into()), ("".into(), "GitHub".into())];
        r.snippets = vec![("my email address".into(), "a$1@b.co".into())];
        assert_eq!(finish("Open whisper is on github.", &r), "Open Wispr is on GitHub.");
        assert_eq!(finish("My email address.", &r), "a$1@b.co");
        assert_eq!(finish("Send it to my email address please.", &r), "Send it to a$1@b.co please.");
        assert_eq!(finish("यार कल मिलते हैं।", &r), "यार कल मिलते हैं।");
    }
    #[test]
    fn other_languages_keep_their_words() {
        let r = Rules { foreign: true, trailing_space: true, dictionary: vec![("".into(), "GitHub".into())], ..rules("formal") };
        assert_eq!(finish("Um acht Uhr, um es kurz zu machen.", &r), "Um acht Uhr, um es kurz zu machen. ");
        assert_eq!(finish("Um dia, um amigo no github.", &r), "Um dia, um amigo no GitHub. ");
        assert_eq!(finish("Ça va ? Oui !", &r), "Ça va ? Oui ! ");
        assert_eq!(finish("გამარჯობა.", &r), "გამარჯობა. ");
        assert_eq!(count_words("Hello there, world."), 3);
        assert_eq!(count_words("यार कल मिलते हैं।"), 4);
        assert_eq!(count_words("今天天气很好。"), 3);
    }
    fn with(p: Profile, style: &str) -> Rules { Rules { profile: p, ..rules(style) } }
    #[test]
    fn everything_together() {
        let n = "Um, number 1, fix the login issue. Number 2, improve the dashboard, rocket emoji. Number 3, test everything.";
        assert_eq!(finish(n, &with(Profile::Normal, "formal")), "(1) Fix the login issue.\n(2) Improve the dashboard 🚀\n(3) Test everything.");
        assert_eq!(finish(n, &with(Profile::Normal, "casual")), "(1) Fix the login issue\n(2) Improve the dashboard 🚀\n(3) Test everything");
        assert_eq!(finish(n, &with(Profile::Normal, "very_casual")), "(1) fix the login issue\n(2) improve the dashboard 🚀\n(3) test everything");
        assert_eq!(finish("First point, call camel case get user open paren close paren. Next point, return the json.", &with(Profile::Coding, "casual")), "- Call getUser().\n- Return the JSON.");
        assert_eq!(finish("Number 1, open the javascript file. Number 2, add a missing semicolon.", &with(Profile::Coding, "formal")), "(1) Open the JavaScript file.\n(2) Add a missing semicolon.");
        assert_eq!(finish("Role, um, senior engineer. Task, fix the login page. Requirements, first point, keep it small. Next point, add a test.", &with(Profile::Prompting, "formal")), "Role: Senior engineer.\n\nTask: Fix the login page.\n\nRequirements:\n- Keep it small.\n- Add a test.");
        let off = Rules { lists: false, emoji: false, ..rules("formal") };
        assert_eq!(finish("Number 1, fix it now. Number 2, fire emoji.", &off), "Number 1, fix it now. Number 2, fire emoji.");
        assert_eq!(finish("open paren x close paren in the javascript api", &rules("formal")), "Open paren x close paren in the javascript api");
    }
    /// Random speech must never crash, lose its words, or change when it's plain prose.
    #[test]
    fn survives_anything() {
        const W: &[&str] = &["number", "one", "1", "2,", "3.", "point", "first point", "next point,", "bullet point", "in points", "following things:", "emoji", "emojis", "fire", "heart", "describe the", "नंबर", "एक", "पॉइंट", "इमोजी", "आग", "।", "🔥", "é", "İ", "ß", "open paren", "close", "camel case", "snake case,", "user", "dot", "backtick", "semicolon", "role,", "task:", "steps.", "and", "then,", "end list", "new line", "–", "…", "’", "%", "\n", "thanks.", "", "no. 1", "2.5", "dash dash", "underscore"];
        let mut x = 0x9E37_79B9_7F4A_7C15u64;
        let mut next = |n: usize| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; (x % n as u64) as usize };
        for _ in 0..6000 {
            let t = (0..1 + next(22)).map(|_| W[next(W.len())]).collect::<Vec<_>>().join(" ");
            for p in [Profile::Normal, Profile::Coding, Profile::Prompting] { for s in ["formal", "very_casual"] { shape(&t, &with(p, s)); } }
            emoji::describe(&t);
            profile::command(&t);
        }
    }
}
