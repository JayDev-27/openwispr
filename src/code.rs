//! Vibe coding: turns spoken names into the real variables and files of a chosen project.
use regex::{Regex, RegexBuilder};
use std::collections::HashMap;
use std::path::Path;
use std::sync::OnceLock;

const EXT: &[&str] = &["rs", "ts", "tsx", "js", "jsx", "mjs", "py", "go", "java", "kt", "swift", "c", "h", "cc", "cpp", "hpp", "cs", "rb", "php", "vue", "svelte", "css", "scss", "html", "sql", "sh", "json", "toml", "yaml", "yml", "md"];
const SKIP: &[&str] = &["node_modules", "target", "dist", "build", "vendor", "venv", "__pycache__", "Pods", "DerivedData", "coverage"];

#[derive(Default)]
pub struct Project { pub root: String, pub files: Vec<String>, names: HashMap<String, String> }

fn split(id: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut prev = '_';
    for c in id.chars() {
        if c == '_' || c == '-' { prev = '_'; continue; }
        if prev == '_' || (c.is_uppercase() && !prev.is_uppercase()) { out.push(String::new()); }
        if let Some(w) = out.last_mut() { w.extend(c.to_lowercase()); }
        prev = c;
    }
    out
}

impl Project {
    pub fn names(&self) -> usize { self.names.len() }

    /// Reads source files only, skipping dependencies and hidden folders. Kept in memory, never stored.
    pub fn index(root: &Path) -> Project {
        static ID: OnceLock<Regex> = OnceLock::new();
        let id = ID.get_or_init(|| Regex::new(r"\b[A-Za-z_][A-Za-z0-9_]{4,39}\b").unwrap());
        let mut p = Project { root: root.display().to_string(), ..Default::default() };
        let mut seen: HashMap<String, usize> = HashMap::new();
        let mut dirs = vec![root.to_path_buf()];
        while let Some(d) = dirs.pop() {
            for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
                let (path, name) = (e.path(), e.file_name().to_string_lossy().into_owned());
                let Ok(kind) = e.file_type() else { continue };
                if name.starts_with('.') || kind.is_symlink() { continue; }
                if kind.is_dir() { if !SKIP.contains(&name.as_str()) { dirs.push(path); } continue; }
                if !path.extension().and_then(|x| x.to_str()).is_some_and(|x| EXT.contains(&x)) || p.files.len() >= 4000 { continue; }
                p.files.push(name.clone());
                if e.metadata().map_or(true, |m| m.len() > 400_000) || name.ends_with(".json") || name.ends_with(".md") { continue; }
                if let Ok(t) = std::fs::read_to_string(&path) { for m in id.find_iter(&t) { *seen.entry(m.as_str().into()).or_default() += 1; } }
            }
        }
        p.files.sort_unstable();
        p.files.dedup();
        let mut all: Vec<_> = seen.into_iter().filter(|(k, _)| k.chars().any(|c| c.is_lowercase())).collect();
        all.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        // The most used spelling wins when two names sound the same.
        for (k, _) in all.into_iter().take(20_000) { let w = split(&k); if (2..=6).contains(&w.len()) { p.names.entry(w.join(" ")).or_insert(k); } }
        p
    }

    /// Three words or more match on their own; two need a cue such as "variable" so prose is left alone.
    pub fn apply(&self, text: &str, tag: bool) -> String {
        let words: Vec<(usize, &str)> = text.split_inclusive(char::is_whitespace).scan(0, |at, w| { let s = *at; *at += w.len(); Some((s, w)) }).collect();
        let bare = |w: &str| w.trim().trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
        const CUES: &[&str] = &["variable", "function", "class", "method", "constant", "component", "hook", "struct", "field", "const"];
        let (mut out, mut i) = (String::with_capacity(text.len()), 0);
        'next: while i < words.len() {
            let cued = i > 0 && CUES.contains(&bare(words[i - 1].1).as_str());
            for n in (if cued { 2 } else { 3 }..=6).rev() {
                let Some(run) = words.get(i..i + n) else { continue };
                // Punctuation inside the run means it isn't one name.
                if run[..n - 1].iter().any(|w| w.1.trim().ends_with(|c: char| !c.is_alphanumeric())) { continue; }
                if let Some(id) = self.names.get(&run.iter().map(|w| bare(w.1)).collect::<Vec<_>>().join(" ")) {
                    let last = run[n - 1].1;
                    out.push_str(id);
                    out.push_str(last.trim_start_matches(|c: char| c.is_alphanumeric()));
                    i += n;
                    continue 'next;
                }
            }
            out.push_str(words[i].1);
            i += 1;
        }
        if tag { self.tag(&out) } else { out }
    }

    /// "index dot tsx" or "index.tsx" → "@index.tsx", for files that exist in the project.
    fn tag(&self, text: &str) -> String {
        static R: OnceLock<Regex> = OnceLock::new();
        let r = R.get_or_init(|| RegexBuilder::new(&format!(r"(@?)\b([\w-]+(?: [\w-]+)?)(?: dot |\.)({})\b", EXT.join("|"))).case_insensitive(true).build().unwrap());
        r.replace_all(text, |c: &regex::Captures| {
            let flat = |s: &str| s.to_lowercase().replace([' ', '-', '_'], "");
            let find = |stem: &str| self.files.iter().find(|f| flat(f) == flat(&format!("{stem}.{}", &c[3])));
            if let Some(f) = find(&c[2]) { return format!("@{f}"); }
            if let Some((a, b)) = c[2].rsplit_once(' ') { if let Some(f) = find(b) { return format!("{}{a} @{f}", &c[1]); } }
            c[0].to_string()
        }).into_owned()
    }
}

/// Words the user corrected after a dictation was typed: (what was typed, what they changed it to).
/// Only names and jargon count, so ordinary rewording never becomes a rule.
pub fn corrections(typed: &str, now: &str) -> Vec<(String, String)> {
    let cut = |s: &str| -> Vec<String> { s.split_whitespace().map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).to_string()).filter(|w| !w.is_empty()).collect() };
    let (a, b) = (cut(typed), cut(now));
    if a.is_empty() || a.len() > 400 || b.len() > 5000 { return vec![]; }
    let mut l = vec![vec![0u16; b.len() + 1]; a.len() + 1];
    for i in (0..a.len()).rev() { for j in (0..b.len()).rev() { l[i][j] = if a[i] == b[j] { l[i + 1][j + 1] + 1 } else { l[i + 1][j].max(l[i][j + 1]) }; } }
    // Most of the dictation must still be there.
    if (l[0][0] as usize) * 2 < a.len() { return vec![]; }
    let (mut i, mut j, mut pairs) = (0, 0, vec![(usize::MAX, usize::MAX)]);
    while i < a.len() && j < b.len() { if a[i] == b[j] { pairs.push((i, j)); i += 1; j += 1; } else if l[i + 1][j] >= l[i][j + 1] { i += 1 } else { j += 1 } }
    pairs.windows(2).filter(|w| w[0].0 != usize::MAX && w[1].0 == w[0].0 + 2 && w[1].1 == w[0].1 + 2).map(|w| (a[w[0].0 + 1].clone(), b[w[0].1 + 1].clone()))
        .filter(|(x, y)| y.chars().count() >= 3 && y.chars().any(|c| c.is_uppercase() || c.is_ascii_digit()) && !x.chars().any(|c| c.is_ascii_digit()) && near(&x.to_lowercase(), &y.to_lowercase())).collect()
}
fn near(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut d: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut last = d[0];
        d[0] = i;
        for j in 1..=b.len() { let t = d[j]; d[j] = (d[j] + 1).min(d[j - 1] + 1).min(last + (a[i - 1] != b[j - 1]) as usize); last = t; }
    }
    d[b.len()] * 5 <= a.len().max(b.len()) * 2
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_and_files() {
        let d = std::env::temp_dir().join(format!("ow-code-{}", std::process::id()));
        std::fs::create_dir_all(d.join("node_modules")).unwrap();
        std::fs::write(d.join("index.tsx"), "const userProfileId = 1; let error_message = userProfileId;").unwrap();
        std::fs::write(d.join("node_modules/x.js"), "const shouldNotAppear = 1").unwrap();
        let p = Project::index(&d);
        std::fs::remove_dir_all(&d).unwrap();
        assert_eq!((p.files.len(), p.names()), (1, 2));
        assert_eq!(p.apply("Rename user profile id, please.", true), "Rename userProfileId, please.");
        assert_eq!(p.apply("Show the error message here", true), "Show the error message here");
        assert_eq!(p.apply("Set the variable error message.", true), "Set the variable error_message.");
        assert_eq!(p.apply("Open index dot TSX and fix it.", true), "Open @index.tsx and fix it.");
        assert_eq!(p.apply("See index.tsx and other.tsx", true), "See @index.tsx and other.tsx");
        assert_eq!(p.apply("See index.tsx", false), "See index.tsx");
    }
    #[test]
    fn learns_only_names() {
        let pair = |a: &str, b: &str| vec![(a.to_string(), b.to_string())];
        assert_eq!(corrections("Please ask kubernetis about it.", "Hi. Please ask Kubernetes about it. Thanks"), pair("kubernetis", "Kubernetes"));
        assert_eq!(corrections("I have a cat here now", "I have a car here now"), vec![]);
        assert_eq!(corrections("we deploy on versel every day", "we deploy on Vercel every day"), pair("versel", "Vercel"));
        assert_eq!(corrections("we deploy on Monday every day", "we deploy on Friday every day"), vec![]);
        assert_eq!(corrections("hello there my friend", "something else entirely now"), vec![]);
    }
}
