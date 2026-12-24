//! Turns points that were spoken one after another into a list. Decided from how the words are used:
//! where a marker stands, what surrounds it and whether the others follow on from it. "Number 1, fix
//! the login. Number 2, …" is a list; "we are number 1 in India" is not.
use regex::Regex;
use std::sync::OnceLock;

macro_rules! re {
    ($s:expr) => {{
        static R: OnceLock<Regex> = OnceLock::new();
        R.get_or_init(|| Regex::new($s).unwrap())
    }};
}

const ONES: &[&[&str]] = &[
    &["one", "ek", "एक"], &["two", "do", "दो"], &["three", "teen", "तीन"], &["four", "char", "chaar", "चार"], &["five", "paanch", "panch", "पांच", "पाँच"],
    &["six", "chhe", "che", "छह", "छः"], &["seven", "saat", "सात"], &["eight", "aath", "आठ"], &["nine", "nau", "नौ"], &["ten", "das", "दस"],
    &["eleven"], &["twelve"], &["thirteen"], &["fourteen"], &["fifteen"], &["sixteen"], &["seventeen"], &["eighteen"], &["nineteen"], &["twenty"],
];
/// Words that end a clause without punctuation, so a marker may follow them.
const JOIN: &[&str] = &["and", "then", "also", "next", "aur", "phir", "और", "फिर"];
/// After a bare marker these make it part of a sentence: "number 1 is…", "first point of…".
const PROSE: &[&str] = &[
    "is", "was", "are", "were", "be", "being", "has", "had", "have", "will", "would", "can", "could", "should", "may", "might", "goes", "went", "comes", "came", "gets", "got", "beats", "wins", "won", "lost", "means", "looks", "seems",
    "in", "on", "of", "for", "at", "to", "from", "by", "with", "about", "and", "or", "than", "that", "which", "who", "where", "we", "i", "you", "they", "he", "she",
    "choice", "pick", "priority", "reason", "ranked", "rated", "seller", "fan", "player", "team", "spot", "position", "app", "song", "hai", "hain", "tha", "thi", "the", "pe", "par", "wala", "wali", "ka", "ki", "ke", "ko", "se", "है", "हैं", "था", "का", "की", "के", "को", "पर", "से",
];
/// Before a marker these make it something being talked about: "a bullet point", "my next point".
const MENTION: &[&str] = &["a", "an", "the", "this", "that", "each", "every", "one", "any", "my", "your", "our", "his", "her", "their", "its", "per", "no", "as", "in", "of", "to", "for", "on", "at", "with", "same", "single", "another", "is", "was", "ye", "yeh", "is", "us", "mera", "tumhara"];
/// Words an unpunctuated list can follow: "do these things number one …".
const LEADS: &[&str] = &["things", "points", "items", "tasks", "steps", "changes", "issues", "bugs", "features", "instructions", "following", "this", "these", "are", "here", "do", "list", "kaam", "cheezein", "karo", "karna", "hain", "todo"];
/// Instructions people list, which tell "fix it and update the docs" from "salt and pepper".
const VERBS: &[&str] = &[
    "add", "adjust", "allow", "analyse", "analyze", "ask", "audit", "book", "build", "buy", "call", "change", "check", "clean", "close", "connect", "convert", "copy", "create", "debug", "define", "delete", "deploy", "design", "develop", "disable", "document", "download", "email", "enable", "ensure",
    "explain", "export", "finish", "fix", "format", "generate", "get", "give", "handle", "hide", "implement", "import", "improve", "include", "increase", "install", "integrate", "investigate", "keep", "launch", "limit", "list", "make", "measure", "merge", "migrate", "move", "open", "optimise", "optimize",
    "order", "plan", "polish", "prepare", "publish", "push", "raise", "record", "reduce", "refactor", "release", "remove", "rename", "replace", "reply", "research", "resolve", "restart", "return", "review", "rewrite", "run", "save", "schedule", "send", "set", "share", "ship", "show", "simplify", "sort",
    "speed", "start", "stop", "submit", "support", "switch", "test", "tidy", "track", "translate", "try", "turn", "update", "upgrade", "upload", "use", "validate", "verify", "write",
];
/// A sentence that begins like this after the last point belongs to the message, not the point.
const CLOSERS: &[&str] = &["thanks", "thank you", "that's it", "that’s it", "that's all", "that’s all", "that is all", "let me know", "please let me know", "cheers", "regards", "bas itna", "shukriya", "dhanyavaad", "धन्यवाद", "शुक्रिया"];

struct Mark { start: usize, end: usize, n: u32, /// starts a clause
    bound: bool, /// punctuation follows
    pause: bool, prev: String, next: String }

fn bare(w: &str) -> String { w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase() }
fn has(l: &[&str], w: &str) -> bool { l.contains(&w) }
fn mark(t: &str, start: usize, end: usize, n: u32) -> Mark {
    let (before, after) = (t[..start].trim_end(), &t[end..]);
    let prev = before.split_whitespace().last().map(bare).unwrap_or_default();
    Mark {
        start, end, n,
        bound: before.is_empty() || before.ends_with(['.', ',', ':', ';', '!', '?', '।', '…', '-', '–', '—']) || before.ends_with(pictured) || t[before.len()..start].contains('\n') || has(JOIN, &prev),
        pause: after.trim_start().starts_with(['.', ',', ':', ';', '।', '…', '-', '–', '—', ')']),
        next: after.split_whitespace().map(bare).find(|w| !w.is_empty()).unwrap_or_default(),
        prev,
    }
}
fn number(s: &str) -> Option<u32> {
    let s = s.to_lowercase();
    if let Some(i) = ONES.iter().position(|w| w.contains(&s.as_str())) { return Some(i as u32 + 1); }
    let d: String = s.chars().map(|c| if ('०'..='९').contains(&c) { char::from(b'0' + (c as u32 - '०' as u32) as u8) } else { c }).collect();
    d.parse().ok().filter(|n| (1..=50).contains(n))
}

/// `bullet` is what starts an unnumbered point: "• " in ordinary apps, "- " where Markdown is read.
pub fn format(t: &str, bullet: &str) -> String {
    let (t, closed) = match re!(r"(?i)[\s,.]*\b(?:end (?:of )?(?:the )?list|list (?:ends|khatam))\b[\s,.]*").find(t) {
        Some(m) if m.start() > 0 => (t[..m.start()].to_string(), Some(t[m.end()..].to_string())),
        _ => (t.to_string(), None),
    };
    let t = misheard(&t);
    let done = numbered(&t).or_else(|| pointed(&t, bullet)).or_else(|| announced(&t, bullet));
    match (done, closed) {
        (Some(d), Some(rest)) if !rest.trim().is_empty() => format!("{d}\n\n{}", upper(rest.trim())),
        (Some(d), _) => d,
        (None, Some(rest)) => format!("{t}. {rest}").trim_end_matches([' ', '.']).to_string() + ".",
        (None, None) => t,
    }
}

/// "number to improve …" is "number two" when a number one came before and a three (or a pause) follows.
fn misheard(t: &str) -> String {
    let mut t = t.to_string();
    for (r, n, before, after) in [
        (re!(r"(?i)\bnumber\s+(?:to|too)\b"), "number 2", re!(r"(?i)\bnumber\s+(?:1|one)\b"), re!(r"(?i)\bnumber\s+(?:3|three)\b")),
        (re!(r"(?i)\bnumber\s+(?:for|fore)\b"), "number 4", re!(r"(?i)\bnumber\s+(?:3|three)\b"), re!(r"(?i)\bnumber\s+(?:5|five)\b")),
    ] {
        let Some(m) = r.find(&t) else { continue };
        let rest = &t[m.end()..];
        if t[..m.start()].split_whitespace().last().map(bare).is_some_and(|w| has(MENTION, &w)) { continue; }
        if before.is_match(&t[..m.start()]) && !before.is_match(rest) && (after.is_match(rest) || rest.starts_with([',', '.', ':'])) { t = format!("{}{n}{rest}", &t[..m.start()]); }
    }
    t
}
fn numbered(t: &str) -> Option<String> {
    let words = ONES.iter().flat_map(|w| w.iter()).copied().collect::<Vec<_>>().join("|");
    static R: OnceLock<Regex> = OnceLock::new();
    let r = R.get_or_init(|| Regex::new(&format!(r"(?i)\b(?:(?:point\s+)?(?:number|nambar|num|नंबर|नम्बर)\.?\s*#?\s*(\d{{1,2}}|{words})|no\.?\s*(\d{{1,2}})|(?:point|पॉइंट|प्वाइंट)\s+(\d{{1,2}}|{words}))\b")).unwrap());
    let all: Vec<Mark> = r.captures_iter(t).filter_map(|c| {
        let m = c.get(0)?;
        let rest = &t[m.end()..];
        // 1.5, 1,000, 1%, 1st, 1-2, 10:30
        if re!(r"^(?:[.,:/-]\d|\s?%|(?:st|nd|rd|th)\b)").is_match(rest) || t[..m.start()].ends_with(|c: char| c.is_alphanumeric() || c == '-') { return None; }
        let k = mark(t, m.start(), m.end(), number((1..4).find_map(|i| c.get(i))?.as_str())?);
        // "Number 1 is to fix it" introduces a point; "number 1 is the best" doesn't.
        let is_to = re!(r"(?i)^\s+is\s+to\s+").find(rest).map(|x| x.end());
        if let Some(n) = is_to { return Some(Mark { end: k.end + n, pause: true, ..k }); }
        (k.pause || !has(PROSE, &k.next)).then_some(k)
    }).collect();
    let follow = |ok: &dyn Fn(&Mark, Option<u32>) -> bool| {
        let mut run: Vec<&Mark> = vec![];
        for m in &all {
            let last = run.last().map(|x: &&Mark| x.n);
            if ok(m, last) && last.is_none_or(|l| m.n == l + 1 || (m.n == l + 2 && m.bound && m.pause)) { run.push(m); }
        }
        run
    };
    // Spoken with pauses, or in one breath, where only a run that counts up from 1 is trusted.
    let mut run = follow(&|m, _| m.bound);
    if run.len() < 2 || run.first().is_some_and(|m| m.n != 1 && !m.pause) {
        run = follow(&|m, last| if last.is_some() { !has(MENTION, &m.prev) } else { m.n == 1 && (m.bound || has(LEADS, &m.prev)) });
    }
    if run.len() < 2 {
        // One point per dictation: "Number 2, improve the dashboard."
        let m = all.first().filter(|m| m.start == 0 && m.pause && re!(r"(?i)^(?:point\s+)?(?:number|nambar|नंबर|नम्बर)").is_match(t))?;
        let w: Vec<&str> = t[m.end..].split_whitespace().filter(|w| w.chars().any(char::is_alphanumeric)).collect();
        // Not an address, and not "number 1, 2 and 3".
        if w.len() < 2 || w[0].starts_with(|c: char| c.is_numeric()) || w[1].starts_with(|c: char| c.is_uppercase()) { return None; }
        run = vec![m];
    }
    build(t, &run, |m| format!("({}) ", m.n))
}

fn pointed(t: &str, bullet: &str) -> Option<String> {
    let r = re!(r"(?i)\b(?:((?:first|second|third|fourth|fifth|sixth|next|another|last|final|pehla|pahla|doosra|dusra|teesra|agla|aakhri|akhri)\s+(?:bullet\s+)?point|(?:पहला|दूसरा|तीसरा|चौथा|अगला|आखिरी)\s+(?:पॉइंट|प्वाइंट|बिंदु))|(?:new\s+)?bullet\s+point|बुलेट\s+पॉइंट)\b");
    let mut run: Vec<Mark> = vec![];
    let mut spoken = false; // "bullet point" was said, which is clear even once
    for c in r.captures_iter(t) {
        let Some(g) = c.get(0) else { continue };
        let m = mark(t, g.start(), g.end(), 0);
        let named = c.get(1).is_none();
        if !m.pause && has(PROSE, &m.next) { continue; }
        if m.bound || (!has(MENTION, &m.prev) && (named || !run.is_empty())) { spoken |= named; run.push(m); }
    }
    let first = run.first()?;
    if run.len() < 2 && !spoken && !(first.start == 0 && first.pause) { return None; }
    build(t, &run.iter().collect::<Vec<_>>(), |_| bullet.into())
}

/// Lay out the text between markers. None when something isn't really a point.
fn build(t: &str, run: &[&Mark], label: impl Fn(&Mark) -> String) -> Option<String> {
    let mut out = intro(&t[..run[0].start]);
    let (mut tail, mut points) = (String::new(), vec![]);
    for (i, m) in run.iter().enumerate() {
        let raw = &t[m.end..run.get(i + 1).map_or(t.len(), |n| n.start)];
        let raw = if i + 1 == run.len() { let (a, b) = closing(raw); tail = b; a } else { raw.to_string() };
        points.push(point(&raw)?);
    }
    for (p, m) in even(points).iter().zip(run) {
        if !out.is_empty() { out.push('\n'); }
        out.push_str(&label(m));
        out.push_str(p);
    }
    if !tail.is_empty() { out.push_str("\n\n"); out.push_str(&tail); }
    Some(out)
}

/// "Write this in points: …", "Add the following things: …", or "…, in bullet points" at the end.
fn announced(t: &str, bullet: &str) -> Option<String> {
    let list = |items: Vec<String>| items.iter().map(|x| format!("{bullet}{x}")).collect::<Vec<_>>().join("\n");
    if let Some(m) = re!(r"(?i)[,.;]?\s*(?:(?:please\s+)?(?:write|put|make|format|give|list|note|convert)\s+(?:it|this|that|them|these|all)\s+(?:down\s+)?)?(?:in|as|into)\s+(?:bullet\s+points|bullets|points\s+form|point\s+form)[.!]?\s*$").find(t) {
        if let Some((items, rest)) = split(&t[..m.start()]) { if rest.is_empty() { return Some(list(items)); } }
    }
    let r = re!(r"(?i)\b(?:(?:in|as)\s+(?:bullet\s+|bulleted\s+)?(?:points|bullets)|bullet\s+points|(?:following|these)\s+(?:\w+\s+){0,2}?(?:points|things|items|tasks|steps|changes|features|issues|bugs|ideas|reasons|improvements|updates|fixes|topics|questions|requirements|files|instructions|goals|rules)|(?:points|point)\s+(?:mein|me)|(?:ye|yeh)\s+(?:points|cheezein|kaam))\b|(?:पॉइंट्स|पॉइंट|बिंदुओं)\s+में");
    let m = r.find(t)?;
    let after = &t[m.end()..];
    let from = t[..m.start()].rmatch_indices(['.', '!', '?', '।', '\n']).next().map_or(0, |(i, s)| i + s.len());
    let head = t[from..m.start()].trim();
    let first = head.split_whitespace().map(bare).find(|w| !has(&["please", "so", "ok", "okay", "and", "now", "can", "could", "you", "also", "just", "hey"], w)).unwrap_or_default();
    // Someone asking for a list, not a sentence that happens to use the words.
    let asked = head.is_empty() || has(VERBS, &first) || has(&["note", "put", "do", "tell", "here", "i", "we", "jot", "summarise", "summarize", "likho", "likh", "mujhe", "mujhko", "add"], &first);
    let colon = re!(r"^[^.,:;!?\n]{0,40}:\s").find(after);
    let stop = re!(r"^\s*[.,;।–—-]+\s*").find(after);
    let begin = if let Some(c) = colon { c.end() } else if !asked { return None } else if let Some(s) = stop { s.end() }
        else if after.split_whitespace().next().map(bare).is_some_and(|w| has(VERBS, &w)) { 0 } else { return None };
    let (items, rest) = split(&after[begin..])?;
    // "Write this in points" is an instruction to the app; "Send Raj the following files" is content.
    let said = t[from..m.end() + begin].trim().trim_end_matches(|c: char| !c.is_alphanumeric());
    let order = re!(r"(?i)^(?:(?:please|so|ok|okay|and|now|can you|could you|also|just|hey)[\s,]+)*(?:(?:add|write|note|list|make|put|include|jot|give|do|format|here are|here's)\s*)?(?:down\s+)?(?:me\s+)?(?:(?:the|this|it|that|all|a|these|them)\s+)*(?:(?:in|as)\s+)?(?:(?:following|these|bullet|bulleted|ye|yeh)\s+)*(?:points|point|things|items|bullets)(?:\s+(?:mein|me))?(?:\s+(?:to|in|on)\s+(?:the|my)\s+list)?$").is_match(said);
    let mut out = if order { intro(&t[..from]) } else { intro(&t[..m.end() + begin]) };
    if !out.is_empty() { out.push('\n'); }
    out.push_str(&list(items));
    if !rest.is_empty() { out.push_str("\n\n"); out.push_str(&rest); }
    Some(out)
}

fn sentences(t: &str) -> Vec<&str> {
    let mut v = vec![];
    let mut at = 0;
    for m in re!(r"[.!?।]+(?:\s+|$)").find_iter(t) { v.push(t[at..m.end()].trim()); at = m.end(); }
    if !t[at..].trim().is_empty() { v.push(t[at..].trim()); }
    v
}
/// The points in announced text, and whatever comes after them.
fn split(body: &str) -> Option<(Vec<String>, String)> {
    let (main, tail) = closing(body);
    let s = sentences(&main);
    let bad = |x: &str| x.split_whitespace().next().map(bare).is_none_or(|w| has(&["which", "but", "because", "who", "where", "that", "so", "if", "though", "although"], &w));
    let commas = clauses(s.first()?);
    let (raw, rest) = if s.len() == 1 || commas.len() >= 3 { (commas, s[1..].join(" ")) } else { (s.iter().map(|x| x.to_string()).collect(), String::new()) };
    if raw.len() < 2 || raw.iter().any(|x| bad(x)) { return None; }
    let items = raw.iter().map(|x| point(x)).collect::<Option<Vec<_>>>()?;
    Some((even(items), [rest, tail].iter().filter(|x| !x.is_empty()).cloned().collect::<Vec<_>>().join(" ")))
}
/// "a, b, and c" → a, b, c. A closing "b and c" is only cut when both halves are points themselves.
pub fn clauses(s: &str) -> Vec<String> {
    let s = s.trim().trim_end_matches(['.', '!', '।']);
    let mut v: Vec<String> = re!(r"[,;]\s+").split(s).map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
    if v.len() < 2 { return v; }
    let and = re!(r"(?i)\s+(?:and|aur|और)\s+");
    if let Some(last) = v.pop() {
        let cut = and.find(&last).map(|m| (last[..m.start()].to_string(), last[m.end()..].to_string()));
        let few = |x: &str| x.split_whitespace().count() <= 2;
        match cut {
            Some((a, b)) if has(VERBS, &b.split_whitespace().next().map(bare).unwrap_or_default()) || (v.iter().all(|x| few(x)) && few(&a) && few(&b)) => v.extend([a, b]),
            _ => v.push(last),
        }
    }
    v
}

fn closing(t: &str) -> (String, String) {
    let s = sentences(t);
    let is = |x: &str| { let l = x.to_lowercase(); CLOSERS.iter().any(|c| l.strip_prefix(c).is_some_and(|r| !r.starts_with(char::is_alphanumeric))) };
    match s.iter().enumerate().skip(1).find(|(_, x)| is(x)) {
        Some((i, _)) => (s[..i].join(" "), s[i..].join(" ")),
        None => (t.to_string(), String::new()),
    }
}
fn intro(t: &str) -> String {
    let t = re!(r"(?i)(?:^|[\s,]+)(?:and|then|aur|phir|और|फिर)\s*$").replace(t.trim(), "").trim().trim_end_matches([',', ';', '-', '–', '—']).trim_end().to_string();
    if t.is_empty() || t.ends_with(['.', ':', '!', '?', '।']) { t } else { t + ":" }
}
/// Ready-made points as a list.
pub fn bullets(v: Vec<String>, bullet: &str) -> String { even(v.iter().filter_map(|x| point(x)).collect()).iter().map(|x| format!("{bullet}{x}")).collect::<Vec<_>>().join("\n") }
/// Full stops suit phrases, not a shopping list: all points get them, or none do.
fn even(v: Vec<String>) -> Vec<String> {
    if v.iter().any(|p| p.split_whitespace().count() > 2) { return v; }
    v.into_iter().map(|p| p.trim_end_matches(['.', '।']).to_string()).collect()
}
/// One tidy point: no leftover joining words, a capital, and a full stop.
fn point(raw: &str) -> Option<String> {
    let t = raw.trim().trim_start_matches(|c: char| ".,:;।…-–—)".contains(c) || c.is_whitespace());
    let t = re!(r"(?i)^(?:and|aur|और)\s+").replace(t, "");
    let t = re!(r"(?i)[\s,;]+(?:and|then|and then|aur|phir|और|फिर)[\s,.]*$").replace(&t, "");
    let t = t.trim_end_matches(|c: char| ",;:-–—".contains(c) || c.is_whitespace());
    if !t.chars().any(|c| c.is_alphanumeric() || pictured(c)) { return None; }
    // An emoji ends a point by itself.
    if t.trim_end_matches(['.', '।']).ends_with(pictured) { return Some(upper(t.trim_end_matches(['.', '।']))); }
    let stop = if t.ends_with(['.', '!', '?', '।', '…']) || !t.ends_with(|c: char| c.is_alphanumeric() || ")]\"'”’%`".contains(c) || ('\u{900}'..'\u{97f}').contains(&c)) { "" }
        else if t.chars().any(|c| ('\u{900}'..'\u{97f}').contains(&c)) { "।" } else { "." };
    Some(upper(t) + stop)
}
fn pictured(c: char) -> bool { matches!(c as u32, 0x2600..=0x27BF | 0x2B00..=0x2BFF | 0xFE0F | 0x1F000..=0x1FAFF) }
/// Capital first letter, leaving names such as iPhone or userName alone.
pub fn upper(t: &str) -> String {
    let w = t.split_whitespace().next().unwrap_or("").trim_end_matches(['.', ',', '!', '?', ':']);
    let mut c = t.chars();
    match c.next() {
        Some(f) if f.is_lowercase() && !w.chars().skip(1).any(|c| c.is_uppercase() || "._/@(".contains(c)) => f.to_uppercase().collect::<String>() + c.as_str(),
        _ => t.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn f(t: &str) -> String { format(t, "• ") }
    fn same(t: &str) { assert_eq!(f(t), t); }
    const LOGIN: &str = "(1) Fix the login issue.\n(2) Improve the dashboard.\n(3) Test everything.";

    #[test]
    fn numbers_every_way_they_are_said() {
        for t in [
            "Number 1, fix the login issue. Number 2, improve the dashboard. Number 3, test everything.",
            "number one fix the login issue number two improve the dashboard number three test everything",
            "Number one. Fix the login issue. Number two. Improve the dashboard. Number three. Test everything.",
            "No. 1, fix the login issue. No. 2, improve the dashboard. No. 3, test everything.",
            "no 1 fix the login issue, no 2 improve the dashboard, no 3 test everything",
            "NUMBER ONE: FIX the login issue; Number 2 - improve the dashboard, and number 3... test everything!",
            "Number 1, fix the login issue, number 2, improve the dashboard, and then number 3, test everything.",
            "Point number one, fix the login issue. Point number two, improve the dashboard. Point number three, test everything.",
            "Point 1, fix the login issue. Point 2, improve the dashboard. Point 3, test everything.",
            "Number 1 is to fix the login issue. Number 2 is to improve the dashboard. Number 3 is to test everything.",
            "Number ek, fix the login issue. Number do, improve the dashboard. Number teen, test everything.",
        ] { assert_eq!(f(t).replace("FIX", "Fix").replace('!', "."), LOGIN, "{t}"); }
        assert_eq!(f("Number 1 fix the login issue number to improve the dashboard number 3 test everything."), LOGIN);
        assert_eq!(f("नंबर एक, लॉगिन ठीक करो। नंबर दो, डैशबोर्ड सुधारो।"), "(1) लॉगिन ठीक करो।\n(2) डैशबोर्ड सुधारो।");
        assert_eq!(f("नंबर १ लॉगिन ठीक करो नंबर २ डैशबोर्ड सुधारो"), "(1) लॉगिन ठीक करो।\n(2) डैशबोर्ड सुधारो।");
    }
    #[test]
    fn numbers_keep_what_surrounds_them() {
        assert_eq!(f("Do these things number one call Raj number two send the deck"), "Do these things:\n(1) Call Raj.\n(2) Send the deck.");
        assert_eq!(f("Hi team. Number 1, call Raj at 10.30. Number 2, pay 1,500 rupees. Thanks a lot."), "Hi team.\n(1) Call Raj at 10.30.\n(2) Pay 1,500 rupees.\n\nThanks a lot.");
        assert_eq!(f("Number 1, ship it. It is late. Number 2, stay the number one app."), "(1) Ship it. It is late.\n(2) Stay the number one app.");
        assert_eq!(f("Number 1, a thing. Number 2, b thing. End list. Then we rest."), "(1) A thing\n(2) B thing\n\nThen we rest.");
        assert_eq!(f("Number 2, improve the dashboard."), "(2) Improve the dashboard.");
        assert_eq!(f("Number 4, test it. Number 5, ship it."), "(4) Test it\n(5) Ship it");
        let ten = (1..=12).map(|i| format!("Number {i}, do task {i}. ")).collect::<String>();
        assert_eq!(f(&ten).lines().count(), 12);
        assert!(f(&ten).ends_with("(12) Do task 12."));
    }
    #[test]
    fn ordinary_numbers_stay_put() {
        for t in [
            "We are number 1 in India.", "Number 1 is the best and number 2 is slow.", "Number one is Apple. Number two is Google.", "Compare number 1 and number 2.", "Number 1 and number 2 are broken.",
            "Send number 1 to Raj and number 2 to Priya.", "My number is 9876543210.", "Call number 98765, then 43210.", "On 12 March 2026, we sold 3 cars, 2 bikes, and 1 van.",
            "Number 10, Downing Street.", "No one knows. No two are alike.", "The number one reason is cost. The number two reason is time.", "Number 1, 2 and 3 are done.", "Version 1.2 beats 1.1 by 3 percent.",
            "It costs no 1 anything.", "A number of people came. Two left.", "Room number 1, then room number 2, please.", "Zero point one is less than zero point two.", "Number 1.5, number 2.5.", "No. 1 seller, no doubt.", "Number.", "number one", "", "Give number 1 the number to call.", "Number 1 is busy, so find a number to call and number 3 as backup.",
        ] { same(t); }
    }
    const POINTS: &str = "• Improve the UI.\n• Fix the login system.\n• Optimize performance.\n• Update the documentation.";
    #[test]
    fn points_become_bullets() {
        for t in [
            "Add the following things: improve the UI, fix the login system, optimize performance, and update the documentation.",
            "Add the following things, improve the UI, fix the login system, optimize performance and update the documentation.",
            "add the following things improve the UI, fix the login system, optimize performance, and update the documentation",
            "Write this in points. Improve the UI. Fix the login system. Optimize performance. Update the documentation.",
            "In bullet points: improve the UI, fix the login system, optimize performance, update the documentation.",
            "First point, improve the UI. Second point, fix the login system. Next point, optimize performance. Last point, update the documentation.",
            "First point improve the UI next point fix the login system next point optimize performance and last point update the documentation",
            "Bullet point improve the UI, bullet point fix the login system, bullet point optimize performance, bullet point update the documentation.",
            "Improve the UI, fix the login system, optimize performance, and update the documentation, in bullet points.",
            "Pehla point, improve the UI. Agla point, fix the login system. Agla point, optimize performance. Aakhri point, update the documentation.",
        ] { assert_eq!(f(t), POINTS, "{t}"); }
        assert_eq!(f("Send Raj the following files: the deck, the invoice, and the logo. Do it today."), "Send Raj the following files:\n• The deck\n• The invoice\n• The logo\n\nDo it today.");
        assert_eq!(f("Next point, check the logs."), "• Check the logs.");
        assert_eq!(f("Note the following items: milk, eggs and bread."), "• Milk\n• Eggs\n• Bread");
        assert_eq!(f("Do the following tasks: fix login and logout, test payments. Thanks."), "Do the following tasks:\n• Fix login and logout.\n• Test payments.\n\nThanks.");
        assert_eq!(format("Bullet point milk, bullet point eggs", "- "), "- Milk\n- Eggs");
    }
    #[test]
    fn numbers_win_over_points() {
        assert_eq!(f("Add the following points: number 1, fix login. Number 2, test it."), "Add the following points:\n(1) Fix login\n(2) Test it");
    }
    #[test]
    fn ordinary_sentences_stay_put() {
        for t in [
            "I bought milk, eggs, and bread.", "Fix the login, improve the dashboard, and test everything.", "Add a bullet point about cost.", "At this point, I agree, but we should wait.", "My first point is about cost. My next point is about time.",
            "With these changes, the app is fast, stable, and clean.", "The following day, we went home, ate, and slept.", "He leads in points, rebounds, and assists.", "The first point of contact is Raj, then Priya.", "He raised the following points, which I liked, and left.",
            "These things happen, and we move on.", "What's the point, really?", "The next point is hard. The last point is easy.", "I like these things, but not today.", "Each bullet point should be short.", "In the following steps, we test, build, and ship.", "The bullet points are too long, too dense, and too many.",
        ] { same(t); }
    }
}
