//! Turns raw model output into what gets typed: cleanup, dictionary, snippets, style.
use regex::{NoExpand, Regex, RegexBuilder};
use std::sync::OnceLock;

#[derive(Default, Clone)]
pub struct Rules {
    /// "none" | "light" | "high"
    pub cleanup: String,
    pub spoken_punctuation: bool,
    pub lists: bool,
    pub trailing_space: bool,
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

pub fn finish(raw: &str, r: &Rules) -> String {
    let mut t = strip_noise(raw);
    if t.is_empty() { return t; }
    if r.cleanup != "none" {
        t = re!(r"(?i)(^|[\s,])(?:u+h+m*|u+m+|e+r+m+|h+m+m+)\b[,.]?").replace_all(&t, "$1").into_owned();
    }
    if r.cleanup == "high" {
        t = re!(r"(?i),\s*(?:you know|i mean|matlab)\s*,").replace_all(&t, ",").into_owned();
        t = drop_repeats(&t);
    }
    for (heard, write) in &r.dictionary {
        let from = if heard.trim().is_empty() { write } else { heard };
        if let Some(w) = word(from) { t = w.replace_all(&t, NoExpand(write.trim())).into_owned(); }
    }
    if r.spoken_punctuation { t = punctuation(&t); }
    if r.lists { t = lists(&t); }
    t = tidy(&t);
    // A dictation that is only a snippet's trigger becomes exactly the snippet, unstyled.
    let bare = |s: &str| s.trim().trim_end_matches(['.', ',', '!', '?', '।']).to_lowercase();
    if let Some((_, text)) = r.snippets.iter().find(|(k, _)| bare(k) == bare(&t)) { return text.clone(); }
    t = style(&t, &r.style);
    for (k, text) in &r.snippets {
        if let Some(w) = word(k) { t = w.replace_all(&t, NoExpand(text)).into_owned(); }
    }
    if r.trailing_space && !t.ends_with('\n') { t.push(' '); }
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
        if out.last().is_some_and(|p| p.trim_end_matches(',').eq_ignore_ascii_case(w) && STUTTER.contains(&w.to_lowercase().as_str())) { out.pop(); }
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

fn lists(t: &str) -> String {
    let r = re!(r"(?i)[,.]?\s*\bbullet point\b[,.:]?\s*");
    if !r.is_match(t) { return t.into(); }
    r.replace_all(t, NoExpand("\n• ")).trim_start().to_string()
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

pub fn count_words(t: &str) -> i64 { t.split_whitespace().filter(|w| w.chars().any(char::is_alphanumeric)).count() as i64 }

#[cfg(test)]
mod tests {
    use super::*;
    fn rules(style: &str) -> Rules { Rules { cleanup: "light".into(), spoken_punctuation: true, lists: true, style: style.into(), ..Default::default() } }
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
}
