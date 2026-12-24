//! Profiles shape a dictation for what it's for. Coding writes spoken symbols, identifiers and tech
//! names; Prompting lays a prompt out in sections. Automatic picks one from the app being typed in.
use crate::{lists, settings};
use regex::Regex;
use std::sync::OnceLock;

macro_rules! re {
    ($s:expr) => {{
        static R: OnceLock<Regex> = OnceLock::new();
        R.get_or_init(|| Regex::new($s).unwrap())
    }};
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Profile { #[default] Normal, Coding, Prompting }
/// setting, name
pub const ALL: &[(&str, &str)] = &[("auto", "Automatic"), ("normal", "Normal"), ("coding", "Coding"), ("prompting", "Prompting")];

pub fn name(id: &str) -> &'static str { ALL.iter().find(|p| p.0 == id).map_or("Automatic", |p| p.1) }
pub fn active(setting: &str, bundle: &str) -> Profile {
    match setting {
        "coding" => Profile::Coding,
        "prompting" => Profile::Prompting,
        "auto" if settings::is_editor(bundle) || settings::is_terminal(bundle) => Profile::Coding,
        "auto" if settings::is_ai(bundle) => Profile::Prompting,
        _ => Profile::Normal,
    }
}
impl Profile {
    /// Markdown bullets where Markdown is read.
    pub fn bullet(self) -> &'static str { if self == Profile::Normal { "• " } else { "- " } }
}

/// "Switch to coding profile", said on its own.
pub fn command(t: &str) -> Option<&'static str> {
    let t = t.trim().trim_end_matches(['.', '!', '।', ' ']);
    let c = re!(r"(?i)^(?:please\s+)?(?:switch\s+(?:to|on)|change\s+to|turn\s+on|use|activate|enable|start|go\s+to|set)\s+(?:the\s+|my\s+)?(coding|code|programming|prompting|prompt|normal|default|regular|automatic|auto)\s+(?:profile|mode)(?:\s+please)?$").captures(t)?;
    Some(match c[1].to_lowercase().as_str() { "coding" | "code" | "programming" => "coding", "prompting" | "prompt" => "prompting", "automatic" | "auto" => "auto", _ => "normal" })
}

// ---- Prompting

/// Spoken headings, as they're written.
const HEADS: &[(&str, &str)] = &[
    ("role", "Role"), ("context", "Context"), ("background", "Background"), ("task", "Task"), ("goal", "Goal"), ("objective", "Objective"), ("instructions", "Instructions"), ("requirements", "Requirements"), ("constraints", "Constraints"), ("rules", "Rules"),
    ("steps", "Steps"), ("input", "Input"), ("output format", "Output format"), ("output", "Output"), ("format", "Format"), ("examples", "Examples"), ("example", "Example"), ("audience", "Audience"), ("tone", "Tone"),
];
const LISTY: &[&str] = &["Instructions", "Requirements", "Constraints", "Rules", "Steps", "Examples"];

/// "Role, senior engineer. Task, fix the login." → headed sections. Needs two headings, each said as
/// one: at the start of a sentence with a pause after it.
pub fn sections(t: &str, lists: bool) -> String {
    let plain = |t: &str| if lists { lists::format(t, "- ") } else { t.to_string() };
    let r = re!(r"(?i)(^|[.!?।:;,\n]\s*)(?:the\s+)?(role|context|background|task|goal|objective|instructions|requirements|constraints|rules|steps|input|output format|output|format|examples|example|audience|tone)(?:\s+is)?\s*(?:[:,.]|\s-|–|—)\s+");
    // "Role" is often heard as "roll".
    let said = t;
    let t = &*re!(r"(?i)^roll([,.:])").replace(t, "Role$1");
    let mut found: Vec<(usize, usize, &str)> = vec![];
    for c in r.captures_iter(t) {
        let (Some(all), Some(lead), Some(w)) = (c.get(0), c.get(1), c.get(2)) else { continue };
        let name = HEADS.iter().find(|h| h.0 == w.as_str().to_lowercase()).map_or("", |h| h.1);
        // "input, output, and format" is a list of words, not three headings.
        let strong = lead.as_str().trim() != "," || (name.contains(' ') && !found.is_empty());
        if strong && !found.iter().any(|f| f.2 == name) { found.push((lead.end(), all.end(), name)); }
    }
    if found.len() < 2 { return plain(said); }
    let mut out = vec![];
    let head = t[..found[0].0].trim();
    if !head.is_empty() { out.push(plain(head)); }
    for (i, (_, end, name)) in found.iter().enumerate() {
        let body = t[*end..found.get(i + 1).map_or(t.len(), |f| f.0)].trim().trim_end_matches([',', ';', ':']);
        if !body.chars().any(char::is_alphanumeric) { return plain(said); }
        let body = &if i + 1 < found.len() && body.ends_with(char::is_alphanumeric) { format!("{body}.") } else { body.to_string() };
        let done = plain(body);
        let items = lists::clauses(body);
        out.push(if done.contains('\n') { format!("{name}:\n{done}") }
            else if lists && LISTY.contains(name) && items.len() >= 3 && !body.trim_end_matches('.').contains(". ") { format!("{name}:\n{}", lists::bullets(items, "- ")) }
            else { format!("{name}: {}", lists::upper(&done)) });
    }
    out.join("\n\n")
}

// ---- Coding

const TERMS: &[(&str, &str)] = &[
    ("java script", "JavaScript"), ("javascript", "JavaScript"), ("type script", "TypeScript"), ("typescript", "TypeScript"), ("github", "GitHub"), ("git hub", "GitHub"), ("gitlab", "GitLab"), ("node js", "Node.js"), ("nodejs", "Node.js"), ("node.js", "Node.js"), ("next js", "Next.js"), ("next.js", "Next.js"), ("nextjs", "Next.js"), ("vue js", "Vue.js"),
    ("api", "API"), ("apis", "APIs"), ("json", "JSON"), ("html", "HTML"), ("css", "CSS"), ("sql", "SQL"), ("url", "URL"), ("urls", "URLs"), ("http", "HTTP"), ("https", "HTTPS"), ("ui", "UI"), ("ux", "UX"), ("cli", "CLI"), ("sdk", "SDK"), ("xml", "XML"), ("yaml", "YAML"), ("csv", "CSV"), ("jwt", "JWT"), ("dom", "DOM"), ("orm", "ORM"), ("crud", "CRUD"), ("cors", "CORS"), ("aws", "AWS"), ("ci cd", "CI/CD"), ("graphql", "GraphQL"), ("graph ql", "GraphQL"),
    ("mysql", "MySQL"), ("my sql", "MySQL"), ("postgres", "Postgres"), ("postgresql", "PostgreSQL"), ("mongodb", "MongoDB"), ("mongo db", "MongoDB"), ("sqlite", "SQLite"), ("redis", "Redis"), ("kubernetes", "Kubernetes"), ("oauth", "OAuth"), ("vs code", "VS Code"), ("ios", "iOS"), ("macos", "macOS"), ("fastapi", "FastAPI"), ("fast api", "FastAPI"), ("numpy", "NumPy"), ("web socket", "WebSocket"), ("websocket", "WebSocket"), ("regex", "regex"), ("npm", "npm"),
];
/// Before a symbol's name these mean it's being talked about: "a missing semicolon".
const MENTION: &[&str] = &["a", "an", "the", "this", "that", "missing", "extra", "no", "each", "every", "any", "another", "wrong", "single", "one", "first", "last", "trailing", "unmatched", "remove", "with", "without", "or", "of"];
/// Words that end a spoken identifier: "camel case get user name and return it".
const ENDS: &[&str] = &["and", "or", "in", "to", "with", "that", "which", "from", "for", "is", "are", "as", "on", "at", "into", "function", "variable", "class", "method", "equals", "open", "close", "then", "should", "will", "so", "because", "when", "if", "but", "returns", "takes", "please"];

pub fn code(t: &str) -> String {
    let mut t = identifiers(t);
    t = re!(r"(?i)\b(?:back\s?tick|back\s?quote)s?[,.]?\s+(\S(?:[^`\n]{0,60}?\S)?)[,.]?\s+(?:close\s+|end\s+)?(?:back\s?tick|back\s?quote)\b").replace_all(&t, "`$1`").into_owned();
    // name, what it writes, joins the word before it, joins the word after it
    let table: [(&Regex, &str, bool, bool); 21] = [
        (re!(r"(?i)[,.]?\s*\b(?:open|left)\s+(?:parens?|parenthesis|parentheses|parain|parant|par\s?in|peren)\b[,.]?\s*"), "(", true, true), (re!(r"(?i)[,.]?\s*\b(?:close|closed|right)\s+(?:parens?|parenthesis|parentheses|parain|parant|par\s?in|peren)\b"), ")", true, false),
        (re!(r"(?i)[,.]?\s*\b(?:open|left)\s+(?:square\s+)?bracket\b[,.]?\s*"), "[", true, true), (re!(r"(?i)[,.]?\s*\b(?:close|closed|right)\s+(?:square\s+)?bracket\b"), "]", true, false),
        (re!(r"(?i)[,.]?\s*\b(?:open|left)\s+(?:curly\s+)?brace\b[,.]?\s*"), "{", false, false), (re!(r"(?i)[,.]?\s*\b(?:close|closed|right)\s+(?:curly\s+)?brace\b"), "}", false, false),
        (re!(r"(?i)[,.]?\s*\b(?:open|left)\s+curly(?:\s+bracket)?\b[,.]?\s*"), "{", false, false), (re!(r"(?i)[,.]?\s*\b(?:close|closed|right)\s+curly(?:\s+bracket)?\b"), "}", false, false),
        (re!(r"(?i)[,.]?\s*\btriple\s+equals?\b[,.]?\s*"), "===", false, false), (re!(r"(?i)[,.]?\s*\bdouble\s+equals?\b[,.]?\s*"), "==", false, false), (re!(r"(?i)[,.]?\s*\b(?:not\s+equals?|bang\s+equals?)(?:\s+to)?\b[,.]?\s*"), "!=", false, false),
        (re!(r"(?i)[,.]?\s*\bfat\s+arrow\b[,.]?\s*"), "=>", false, false), (re!(r"(?i)[,.]?\s*\bthin\s+arrow\b[,.]?\s*"), "->", false, false), (re!(r"(?i)[,.]?\s*\b(?:equals|equal)\s+sign\b[,.]?\s*"), "=", false, false),
        (re!(r"(?i)[,.]?\s*\b(?:greater\s+than\s+or\s+equal\s+to)\b[,.]?\s*"), ">=", false, false), (re!(r"(?i)[,.]?\s*\b(?:less\s+than\s+or\s+equal\s+to)\b[,.]?\s*"), "<=", false, false),
        (re!(r"(?i)[,.]?\s*\bdouble\s+ampersand\b[,.]?\s*"), "&&", false, false), (re!(r"(?i)[,.]?\s*\bdouble\s+pipe\b[,.]?\s*"), "||", false, false),
        (re!(r"(?i)[,.]?\s*\bsemi\s?colon\b[,.]?"), ";", true, false), (re!(r"(?i)[,.]?\s+underscore\s+"), "_", true, true), (re!(r"(?i)[,.]?\s*\b(?:dash\s+dash|double\s+dash)\b[,.]?\s+"), "--", false, true),
    ];
    for (r, to, left, right) in table { t = symbol(&t, r, to, left, right); }
    // "user dot name", but not "the dot product".
    t = re!(r"(?i)\b(\w+)\s+dot\s+(\w{2,})").replace_all(&t, |c: &regex::Captures| {
        if MENTION.contains(&c[1].to_lowercase().as_str()) || ["product", "matrix", "plot", "is", "in", "on", "and", "at", "to"].contains(&c[2].to_lowercase().as_str()) { c[0].to_string() } else { format!("{}.{}", &c[1], &c[2]) }
    }).into_owned();
    terms(&t)
}

fn symbol(t: &str, r: &Regex, to: &str, left: bool, right: bool) -> String {
    let (mut out, mut at) = (String::new(), 0);
    for m in r.find_iter(t) {
        let (before, after) = (&t[at..m.start()], &t[m.end()..]);
        let prev = t[..m.start()].split_whitespace().last().unwrap_or("").trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
        // Talked about, not dictated.
        if MENTION.contains(&prev.as_str()) || (to == ";" && re!(r"(?i)^\s*(?:is|was|at|on|in|here|there|error|key)\b").is_match(after)) { out.push_str(&t[at..m.end()]); at = m.end(); continue; }
        out.push_str(before);
        if !left && !out.is_empty() && !out.ends_with(|c: char| c.is_whitespace() || "([{".contains(c)) { out.push(' '); }
        out.push_str(to);
        if !right && after.starts_with(|c: char| c.is_alphanumeric() || "\"'`({[".contains(c)) { out.push(' '); }
        at = m.end();
    }
    out + &t[at..]
}

/// "camel case get user name" → getUserName; also snake, pascal, kebab and constant case.
fn identifiers(t: &str) -> String {
    let r = re!(r"(?i)\b(camel|snake|pascal|kebab|constant|screaming\s+snake)[\s-]?case\b[,:]?\s+");
    let (mut out, mut at) = (String::new(), 0);
    for c in r.captures_iter(t) {
        let (Some(m), Some(kind)) = (c.get(0), c.get(1)) else { continue };
        if m.start() < at { continue; }
        let prev = t[..m.start()].split_whitespace().last().unwrap_or("").to_lowercase();
        let (mut words, mut end) = (vec![], m.end());
        for w in t[m.end()..].split_inclusive(char::is_whitespace) {
            let b = w.trim();
            let core = b.trim_end_matches(|c: char| !c.is_alphanumeric());
            if core.is_empty() || !core.chars().all(char::is_alphanumeric) || ENDS.contains(&core.to_lowercase().as_str()) || words.len() == 5 { break; }
            words.push(core.to_lowercase());
            let at_word = end;
            end += w.len();
            if core.len() < b.len() || w.contains('\n') { end = at_word + core.len(); break; }
        }
        // "use camel case for names" and "the snake case style" are about the convention.
        if words.is_empty() || ["in", "to", "the", "a", "not"].contains(&prev.as_str()) || ["style", "names", "naming", "convention", "everywhere", "here", "instead"].contains(&words[0].as_str()) { continue; }
        let cap = |w: &String| { let mut c = w.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() };
        let id = match kind.as_str().to_lowercase().as_str() {
            "camel" => words[0].clone() + &words[1..].iter().map(cap).collect::<String>(),
            "pascal" => words.iter().map(cap).collect(),
            "snake" => words.join("_"),
            "kebab" => words.join("-"),
            _ => words.join("_").to_uppercase(),
        };
        out.push_str(&t[at..m.start()]);
        out.push_str(&id);
        if t[..end].ends_with(char::is_whitespace) { out.push(' '); }
        at = end;
    }
    out + &t[at..]
}

fn terms(t: &str) -> String {
    static R: OnceLock<Regex> = OnceLock::new();
    let r = R.get_or_init(|| {
        let mut v: Vec<&str> = TERMS.iter().map(|x| x.0).collect();
        v.sort_by_key(|x| std::cmp::Reverse(x.len()));
        Regex::new(&format!(r"(?i)\b(?:{})\b", v.iter().map(|x| regex::escape(x).replace(' ', r"\s"))
            .collect::<Vec<_>>().join("|"))).unwrap()
    });
    r.replace_all(t, |c: &regex::Captures| {
        let m = c.get(0).unwrap();
        // Inside a file name, address or identifier it's already written the way it should be.
        let glued = t[..m.start()].ends_with(['.', '/', '-', '_', '@', '#', ':', '`']) || re!(r"^(?:[/_@-]|\.\w|:/|\()").is_match(&t[m.end()..]);
        let key = m.as_str().to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ");
        if glued { m.as_str().to_string() } else { TERMS.iter().find(|x| x.0 == key).map_or(m.as_str(), |x| x.1).to_string() }
    }).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn picks_from_the_app() {
        for (s, b, p) in [
            ("auto", "com.microsoft.VSCode", Profile::Coding), ("auto", "com.googlecode.iterm2", Profile::Coding), ("auto", "com.apple.Terminal", Profile::Coding), ("auto", "com.anthropic.claudefordesktop", Profile::Prompting), ("auto", "com.openai.chat", Profile::Prompting),
            ("auto", "com.apple.Notes", Profile::Normal), ("auto", "", Profile::Normal), ("normal", "com.microsoft.VSCode", Profile::Normal), ("coding", "com.apple.Notes", Profile::Coding), ("prompting", "com.microsoft.VSCode", Profile::Prompting), ("nonsense", "com.apple.dt.Xcode", Profile::Normal),
        ] { assert_eq!(active(s, b), p, "{s} {b}"); }
    }
    #[test]
    fn switches_by_voice() {
        for (t, p) in [("Switch to coding profile.", "coding"), ("switch to the prompting mode", "prompting"), ("Use normal profile", "normal"), ("Turn on code mode.", "coding"), ("Change to automatic profile", "auto"), ("Please activate prompt mode please", "prompting")] { assert_eq!(command(t), Some(p), "{t}"); }
        for t in ["Switch to coding profile and fix the bug.", "The coding profile is on.", "Use dark mode", "Coding", "Switch to coding", "Should I use normal mode?"] { assert_eq!(command(t), None, "{t}"); }
    }
    #[test]
    fn writes_code() {
        for (a, b) in [
            ("Call camel case get user name open paren close paren.", "Call getUserName()."), ("Rename it as snake case user id and test it.", "Rename it as user_id and test it."), ("Create a class pascal case user profile.", "Create a class UserProfile."), ("Set constant case max retry count to five.", "Set MAX_RETRY_COUNT to five."),
            ("Use kebab case primary button in the css.", "Use primary-button in the CSS."), ("if x double equals y", "if x == y"), ("if x triple equals y open curly return x semicolon close curly", "if x === y { return x; }"), ("items open bracket 0 close bracket", "items[0]"),
            ("The user dot name field is empty", "The user.name field is empty"), ("Run npm install dash dash save", "Run npm install --save"), ("open paren, x, close paren, fat arrow, x", "(x) => x"), ("user underscore id", "user_id"), ("Wrap backtick npm install backtick in the docs", "Wrap `npm install` in the docs"),
            ("the javascript api returns json", "the JavaScript API returns JSON"), ("Push the typescript code to github", "Push the TypeScript code to GitHub"), ("Call camelcase get user. Open Parain. Close Parain.", "Call getUser()."), ("Call open par in x close par in", "Call(x)"), ("if x not equal to y", "if x != y"),
        ] { assert_eq!(code(a), b, "{a}"); }
    }
    #[test]
    fn code_leaves_prose_alone() {
        for t in ["You have a missing semicolon on line 3.", "Add the semicolon here.", "Use camel case for names.", "Name it in snake case.", "The dot product is wrong.", "Redmi dot m t update.", "Open the bracket file.", "Remove the open bracket.", "See src/api/url.json and api.js.", "Visit https://example.com/api now.", "Fix the login and test it.", "This equals that.", "There is a fat arrow.", ""] { assert_eq!(code(t), t); }
    }
    #[test]
    fn lays_out_prompts() {
        assert_eq!(sections("Role, you are a senior engineer. Context: the login fails on Safari. Task, find the cause. Requirements, keep it small, add a test, and explain the fix. Output format, a short table.", true),
            "Role: You are a senior engineer.\n\nContext: The login fails on Safari.\n\nTask: Find the cause.\n\nRequirements:\n- Keep it small.\n- Add a test.\n- Explain the fix.\n\nOutput format: A short table.");
        assert_eq!(sections("Role: tester. Steps: number 1, open the app. Number 2, log in now.", true), "Role: Tester.\n\nSteps:\n(1) Open the app.\n(2) Log in now.");
        assert_eq!(sections("Roll, you are an engineer. Task, find the bug, output format, a short table.", true), "Role: You are an engineer.\n\nTask: Find the bug.\n\nOutput format: A short table.");
        for t in ["Roll, then rest.", "The task is hard. The goal is clear.", "Write about context, tone, and format.", "Task, fix the login.", "Give me input, output, and examples.", "Explain the role of context in a prompt.", "My goal is simple. My task is not."] { assert_eq!(sections(t, true), t); }
    }
}
