//! "Fire emoji" → 🔥, and "Describe the fire emoji" → what it is and what people mean by it.
//! Names come from the Unicode list; the ones people say differently are listed here.
use regex::Regex;
use std::collections::HashMap;
use std::sync::OnceLock;

/// emoji, what people call it, what it's used for
const KNOWN: &[(&str, &str, &str)] = &[
    ("😂", "laughing|crying laughing|laughing crying|laugh|laughter|lol|tears of joy|laughing with tears|hansne wala|hasne wala|hansi|हंसने वाला", "something is very funny"),
    ("🤣", "rolling on the floor|rolling|rofl|rolling on the floor laughing", "something is so funny you can't stop laughing"),
    ("😊", "smile|smiling|smiley|blush|blushing|happy|khush|khushi", "warm, friendly happiness"),
    ("😀", "grin|grinning|big smile", "plain, cheerful happiness"),
    ("🙂", "slight smile|slightly smiling", "mild friendliness, and sometimes politeness hiding annoyance"),
    ("😅", "nervous laugh|sweat smile|awkward|sweating", "relief or an awkward, nervous laugh"),
    ("😍", "heart eyes|love eyes|in love", "loving how someone or something looks"),
    ("🥰", "smiling with hearts|loved|hearts", "feeling loved or full of affection"),
    ("😘", "kiss|kissing|blowing a kiss|flying kiss", "sending a kiss or affection"),
    ("😉", "wink|winking", "a joke, a hint or light flirting"),
    ("😎", "cool|sunglasses|swag", "feeling cool or confident"),
    ("🤔", "thinking|think|hmm|confused thinking|soch", "thinking something over, or doubting it"),
    ("😢", "sad|crying|cry|tear|dukhi|rona", "sadness or hurt"),
    ("😭", "sobbing|loudly crying|crying loudly|bawling|rone wala|रोने वाला", "strong sadness, or being overwhelmed, often as a joke"),
    ("😡", "angry|anger|mad|gussa|rage|red angry|गुस्सा", "real anger"),
    ("😱", "scream|screaming|shocked|scared", "shock or fear"),
    ("😮", "surprised|wow|open mouth|surprise", "surprise"),
    ("🤯", "mind blown|exploding head|mindblown", "amazement at something hard to believe"),
    ("😴", "sleeping|sleepy|sleep|neend", "being asleep, tired or bored"),
    ("🙄", "eye roll|rolling eyes|eyeroll", "annoyance or not believing it"),
    ("😏", "smirk|smirking", "being smug, or hinting at something"),
    ("😬", "grimace|grimacing|cringe", "awkwardness or nerves"),
    ("🥺", "pleading|puppy eyes|please|begging", "asking nicely, or being touched"),
    ("🥳", "party face|partying|celebrating", "celebrating"),
    ("🤗", "hug|hugging|hugs", "a hug, thanks or support"),
    ("🤷", "shrug|shrugging|dont know|i dont know", "not knowing, or not minding"),
    ("🤦", "facepalm|face palm", "disbelief at a silly mistake"),
    ("🤮", "vomit|vomiting|puke", "disgust"),
    ("🤡", "clown|joker", "calling someone, or yourself, foolish"),
    ("💀", "skull|dead|im dead", "finding something so funny you're “dead”"),
    ("👻", "ghost|bhoot", "Halloween, or something silly and spooky"),
    ("🤖", "robot|bot", "bots, AI or automation"),
    ("💩", "poop|poo|shit", "something bad or silly"),
    ("👍", "thumbs up|thumb up|like|approve", "agreement or approval"),
    ("👎", "thumbs down|thumb down|dislike", "disagreement or disapproval"),
    ("👌", "ok|okay|ok hand|perfect", "all good, or done perfectly"),
    ("🙏", "folded hands|praying|prayer|pray|namaste|thank you|thanks|please hands|namaskar|नमस्ते", "thanks, a request, a prayer or namaste"),
    ("👏", "clap|clapping|applause|taali", "applause or praise"),
    ("🙌", "raised hands|raising hands|hands up|hooray", "celebrating a success"),
    ("🤝", "handshake|shake hands|deal", "an agreement or a deal"),
    ("👋", "wave|waving|waving hand|hello|hi|bye", "hello or goodbye"),
    ("✌️", "peace|peace sign|victory", "peace or victory"),
    ("🤞", "fingers crossed|crossed fingers", "hoping for good luck"),
    ("💪", "muscle|flexed biceps|strong|biceps|strength|flex", "strength or effort"),
    ("👉", "pointing right|point right", "pointing at what comes next"),
    ("👇", "pointing down|point down", "look below"),
    ("👆", "pointing up|point up", "look above"),
    ("👀", "eyes|looking", "watching closely, or being curious"),
    ("🧠", "brain|dimaag|dimag", "thinking, or being clever"),
    ("❤️", "heart|red heart|love|dil|pyaar|pyar|दिल", "love or deep appreciation"),
    ("💔", "broken heart|heartbreak|heart broken", "heartbreak or loss"),
    ("🔥", "fire|flame|lit|aag|आग", "something exciting, impressive or popular"),
    ("✨", "sparkles|sparkle|magic|stars", "something new, clean or special, and often AI features"),
    ("⭐", "star|gold star", "a favourite, a rating or good work"),
    ("💯", "hundred|100|one hundred|hundred percent|hundred points", "full agreement, or a perfect score"),
    ("🎉", "party|party popper|celebration|tada|confetti|congratulations|congrats", "congratulations or a celebration"),
    ("🎂", "birthday|birthday cake", "a birthday"),
    ("🎁", "gift|present|wrapped gift", "a gift or surprise"),
    ("🚀", "rocket|launch|rocket ship", "a launch, or fast progress"),
    ("💡", "light bulb|bulb|idea|lightbulb", "an idea"),
    ("⚡", "lightning|lightning bolt|zap|bijli|high voltage", "speed or power"),
    ("✅", "check mark|green check|tick|check|green tick|done|checkmark|tick mark", "done or correct"),
    ("❌", "cross|cross mark|red cross|wrong|x mark", "wrong, or not allowed"),
    ("⚠️", "warning|caution|alert", "a warning"),
    ("❓", "question mark|question", "a question"),
    ("❗", "exclamation mark|exclamation point|exclamation", "something important or urgent"),
    ("🐛", "bug|insect", "a software bug, or the insect"),
    ("🛠️", "tools|hammer and wrench", "building or fixing"),
    ("🔒", "lock|locked", "something private or secure"),
    ("🔑", "key", "access, or the main point"),
    ("📌", "pin|pushpin", "something to remember"),
    ("📈", "chart|growth|graph|chart up|chart increasing", "growth"),
    ("💻", "laptop|computer", "computers or work"),
    ("📱", "phone|mobile", "a phone, or an app"),
    ("📧", "email|mail", "email"),
    ("📅", "calendar", "a date or an event"),
    ("⏰", "alarm|alarm clock|clock", "a reminder, or time running out"),
    ("💰", "money|money bag|paisa|cash", "money or profit"),
    ("☕", "coffee|tea|chai|hot drink", "coffee, tea or a break"),
    ("🍕", "pizza", "pizza, or casual food"),
    ("🌹", "rose|gulab", "love or romance"),
    ("🌙", "moon|crescent moon|chand", "night, or good night"),
    ("☀️", "sun|sunny|suraj", "sunshine or good morning"),
    ("🌈", "rainbow", "hope, or LGBTQ+ pride"),
    ("🇮🇳", "india|indian|indian flag|india flag|flag of india|tiranga", "India"),
];
/// Official names too vague to act on: "a new emoji" is not 🆕.
const VAGUE: &[&str] = &["new", "free", "top", "on", "back", "end", "soon", "id", "up", "a", "b", "o", "m", "i", "v", "ng", "vs", "sa", "no", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "it", "us", "right", "left", "down", "person", "copyright", "registered", "custom", "man", "woman", "boy", "girl", "sos", "abc"];
/// Before a name these mean the emoji is being talked about, not asked for.
const MENTION: &[&str] = &["the", "this", "that", "which", "each", "every", "any", "no", "whose", "my", "your", "our", "their"];

fn clean(s: &str) -> String {
    s.to_lowercase().replace(['’', '\''], "").chars().map(|c| if c.is_alphanumeric() || ('\u{900}'..='\u{97f}').contains(&c) { c } else { ' ' }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ")
}
fn names() -> &'static HashMap<String, &'static str> {
    static M: OnceLock<HashMap<String, &'static str>> = OnceLock::new();
    M.get_or_init(|| {
        let mut m = HashMap::new();
        for (e, said, _) in KNOWN { for s in said.split('|') { m.entry(clean(s)).or_insert(*e); } }
        for e in emojis::iter() {
            for n in std::iter::once(e.name()).chain(e.shortcodes()) {
                let n = clean(n);
                if VAGUE.contains(&n.as_str()) || n.len() < 2 { continue; }
                for short in [n.strip_suffix(" face"), n.strip_prefix("face with "), n.strip_prefix("smiling face with "), n.strip_prefix("flag ").filter(|x| x.len() > 3)].into_iter().flatten() {
                    if !VAGUE.contains(&short) { m.entry(short.to_string()).or_insert(e.as_str()); }
                }
                m.entry(n).or_insert(e.as_str());
            }
        }
        m
    })
}
fn find(name: &str) -> Option<&'static str> {
    let n = clean(name);
    let n = n.strip_prefix("a ").or(n.strip_prefix("an ")).or(n.strip_prefix("the ")).unwrap_or(&n).to_string();
    let m = names();
    let tries = [n.clone(), n.trim_end_matches(" face").into(), n.trim_end_matches(" sign").into(), n.trim_end_matches(" symbol").into(), n.replacen("person ", "", 1), n.replacen("face with ", "", 1)];
    tries.iter().find_map(|t| m.get(t.as_str()).copied())
}

const WORD: &str = r"(?:[eia]-?m+[oau]\s?j(?:i|ee|y)s?|emoticons?|इमोजी)";
fn re(cell: &'static OnceLock<Regex>, s: &str) -> &'static Regex { cell.get_or_init(|| Regex::new(&s.replace("EMOJI", WORD)).unwrap()) }

/// What to do with a dictation that is only a question about an emoji.
#[derive(Debug, PartialEq)]
pub enum Ask { Text(String), Which }
pub fn describe(t: &str) -> Option<Ask> {
    static A: OnceLock<Regex> = OnceLock::new();
    static B: OnceLock<Regex> = OnceLock::new();
    let t = t.trim().trim_end_matches(['.', '?', '!', '।', ' ']);
    if re(&A, r"(?i)^(?:please\s+)?(?:describe|explain|identify)\s+(?:an?|any|the|this|that|some)?\s*EMOJI$").is_match(t) { return Some(Ask::Which); }
    let c = re(&B, r"(?i)^(?:(?:can|could)\s+you\s+)?(?:please\s+)?(?:(?:describe|explain|identify)\s+(?:the\s+meaning\s+of\s+)?|what(?:'s|’s|\s+is|\s+does)\s+)(?:an?\s+|the\s+|this\s+)?(.{1,40}?)\s*(EMOJI)?(?:\s+(?:mean|means|for|stand for))?(?:\s+(?:to me|please))?$").captures(t)?;
    let said = c.get(1)?.as_str().trim();
    // Without the word "emoji" it only counts when the character itself was given.
    let e = match emojis::get(said) { Some(e) => e.as_str(), None if c.get(2).is_some() => find(said)?, None => return None };
    let name = emojis::get(e).map_or(said, |x| x.name());
    let about = KNOWN.iter().find(|k| k.0 == e).map(|k| format!(". People use it for {}.", k.2)).unwrap_or_else(|| ".".into());
    let mut n = name.to_string();
    if let Some(f) = n.get_mut(0..1) { f.make_ascii_uppercase(); }
    Some(Ask::Text(format!("{e} {n}{about}")))
}

/// Put emoji where they were asked for by name.
pub fn write(t: &str) -> String {
    static R: OnceLock<Regex> = OnceLock::new();
    let r = re(&R, r"(?i)\bEMOJI\b|इमोजी");
    if !r.is_match(t) { return t.into(); }
    let (mut out, mut at) = (String::new(), 0);
    for m in r.find_iter(t) {
        if m.start() < at { continue; }
        let many = m.as_str().to_lowercase().ends_with('s');
        // The longest name that ends right here, within the same clause.
        let clause = t[at..m.start()].rfind(['.', ',', '!', '?', ';', ':', '\n', '।']).map_or(at, |i| at + i + t[at + i..].chars().next().map_or(1, char::len_utf8));
        let starts: Vec<usize> = t[clause..m.start()].split_word_starts().into_iter().map(|i| i + clause).collect();
        let hit = starts.iter().rev().take(7).rev().find_map(|&s| find(&t[s..m.start()]).map(|e| (s, e)));
        if let Some((s, e)) = hit.filter(|_| t[m.end()..].chars().next().is_none_or(|c| !c.is_alphanumeric() && c != '-')) {
            let before = t[at..s].trim_end();
            let prev = clean(before.split_whitespace().last().unwrap_or(""));
            let inside = clean(&t[s..m.start()]);
            let count = ["two", "three", "four", "five"].iter().position(|w| *w == prev).map(|i| i + 2).or_else(|| prev.parse().ok().filter(|n| (2..=5).contains(n)));
            let talked = MENTION.contains(&prev.as_str()) || inside.starts_with("the ") || (many && count.is_none());
            if !talked {
                let before = match count { Some(_) => before.rsplit_once(char::is_whitespace).map_or("", |x| x.0), None => before };
                // "a fire emoji" → 🔥, and the pause before it isn't a comma.
                let before = if ["a", "an"].contains(&prev.as_str()) { before.rsplit_once(char::is_whitespace).map_or("", |x| x.0) } else { before };
                out.push_str(before.trim_end().trim_end_matches(','));
                if !out.is_empty() && !out.ends_with(char::is_whitespace) { out.push(' '); }
                out.push_str(&e.repeat(count.unwrap_or(1)));
                at = m.end();
                // An emoji ends a sentence by itself.
                if t[at..].starts_with('.') && !t[at..].starts_with("..") { at += 1; } else if t[at..].starts_with('।') { at += '।'.len_utf8(); }
                continue;
            }
        }
        out.push_str(&t[at..m.end()]);
        at = m.end();
    }
    out + &t[at..]
}
trait Starts { fn split_word_starts(&self) -> Vec<usize>; }
impl Starts for str {
    fn split_word_starts(&self) -> Vec<usize> {
        let mut gap = true;
        self.char_indices().filter_map(|(i, c)| { let s = gap && !c.is_whitespace(); gap = c.is_whitespace(); s.then_some(i) }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn writes_emoji_by_name() {
        for (a, b) in [
            ("Fire emoji.", "🔥"), ("Great work, fire emoji.", "Great work 🔥"), ("Great work fire emoji, see you soon.", "Great work 🔥, see you soon."), ("I love it heart emoji heart emoji", "I love it ❤️ ❤️"),
            ("Thumbs up emoji, will do.", "👍, will do."), ("That is hilarious, face with tears of joy emoji", "That is hilarious 😂"), ("Send him a red heart emoji.", "Send him ❤️"), ("Three fire emojis.", "🔥🔥🔥"),
            ("Namaste emoji good morning", "🙏 good morning"), ("Bahut badhiya aag emoji", "Bahut badhiya 🔥"), ("बहुत बढ़िया आग इमोजी", "बहुत बढ़िया 🔥"), ("ROCKET EMOJI we shipped", "🚀 we shipped"), ("Crying laughing emoji!", "😂!"),
            ("flag of India emoji", "🇮🇳"), ("unicorn emoji", "🦄"), ("Exclamation mark emoji", "❗"), ("rolling on the floor laughing emoji", "🤣"), ("100 emoji", "💯"), ("Thank you so much. Folded hands Emaji. See you tomorrow.", "Thank you so much. 🙏 See you tomorrow."), ("Fire immoji", "🔥"),
        ] { assert_eq!(write(a), b, "{a}"); }
    }
    #[test]
    fn leaves_talk_about_emoji_alone() {
        for t in ["Describe an emoji.", "I need a new emoji.", "Which emoji should I use?", "The fire emoji looks better.", "Add an emoji picker to the app.", "Emoji support is broken.", "Do not use emojis.", "We tested the heart emoji and the star emoji.", "Remove all fire emojis.", "Fix the emoji.", "emoji", "The best emoji wins.", "Put out the fire. Emoji are fun.", "Great work everyone, fire emergency."] { assert_eq!(write(t), t); }
    }
    #[test]
    fn describes_emoji() {
        let is = |t: &str, s: &str| match describe(t) { Some(Ask::Text(x)) => assert!(x.starts_with(s), "{t} → {x}"), x => panic!("{t} → {x:?}") };
        for t in ["Describe the fire emoji.", "describe fire emoji", "What does the fire emoji mean?", "Explain the fire emoji", "Can you describe the fire emoji?", "What is the fire emoji?", "Identify the fire emoji", "Describe 🔥"] {
            is(t, "🔥 Fire. People use it for something exciting");
        }
        is("Describe the unicorn emoji", "🦄 Unicorn.");
        assert_eq!(describe("Describe an emoji."), Some(Ask::Which));
        assert_eq!(describe("Please describe the emoji"), Some(Ask::Which));
        for t in ["Describe the login page.", "Describe the fire.", "What is the plan?", "Describe the fire emoji button in our toolbar and why it breaks", "Describe the blorptastic emoji", "", "What does this mean?"] { assert_eq!(describe(t), None, "{t}"); }
    }
    #[test]
    fn known_names_are_real() { for (e, n, _) in KNOWN { assert!(emojis::get(e).is_some(), "{n}"); } }
}
