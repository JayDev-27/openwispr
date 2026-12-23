//! `open-wispr mcp`: a local MCP server over stdin/stdout, so AI apps can read Notetaker notes.
//! It opens the database read-only and never touches dictations.
use crate::db::{Db, Note};
use crate::models;
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

pub const APPS: &[&str] = &["claude", "codex", "gemini", "cursor"];
const KEY: &str = "open-wispr";
const VERSIONS: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

pub fn serve() {
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        if line.trim().is_empty() { continue; }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(q) => handle(&q, || Db::open_readonly(&models::data_dir().join("open-wispr.db"))?.notes("notes")),
            Err(_) => Some(json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": "Parse error"}})),
        };
        if let Some(r) = reply { if writeln!(out, "{r}").and_then(|_| out.flush()).is_err() { return; } }
    }
}

fn when(ms: i64) -> String {
    chrono::DateTime::from_timestamp_millis(ms).map(|t| t.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M").to_string()).unwrap_or_default()
}

fn handle(q: &Value, notes: impl Fn() -> anyhow::Result<Vec<Note>>) -> Option<Value> {
    let id = q.get("id")?.clone(); // notifications get no answer
    let result = match q["method"].as_str().unwrap_or("") {
        "initialize" => {
            let asked = q["params"]["protocolVersion"].as_str().unwrap_or("");
            json!({
                "protocolVersion": VERSIONS.iter().find(|v| **v == asked).unwrap_or(&VERSIONS[1]),
                "capabilities": {"tools": {}},
                "serverInfo": {"name": KEY, "title": "Open Wispr", "version": env!("CARGO_PKG_VERSION")},
                "instructions": "Reads the user's meeting notes recorded with Open Wispr on this Mac. Dictations are not available here.",
            })
        }
        "ping" => json!({}),
        "tools/list" => {
            let read = json!({"readOnlyHint": true, "openWorldHint": false});
            json!({"tools": [
                {"name": "list_notes", "description": "List meeting notes, newest first, with their ids, dates and titles.", "annotations": read, "inputSchema": {"type": "object", "properties": {"limit": {"type": "integer", "minimum": 1, "maximum": 200, "default": 20}}}},
                {"name": "search_notes", "description": "Find meeting notes whose title or transcript contains every given word.", "annotations": read, "inputSchema": {"type": "object", "properties": {"query": {"type": "string"}}, "required": ["query"]}},
                {"name": "get_note", "description": "Read the full transcript of one meeting note.", "annotations": read, "inputSchema": {"type": "object", "properties": {"id": {"type": "integer"}}, "required": ["id"]}},
            ]})
        }
        "tools/call" => {
            let (name, a) = (q["params"]["name"].as_str().unwrap_or(""), &q["params"]["arguments"]);
            let line = |n: &Note| format!("#{} · {} · {}", n.id, when(n.ts), n.title);
            let text = notes().map_err(|e| e.to_string()).and_then(|l| match name {
                "list_notes" => Ok(l.iter().take(a["limit"].as_u64().unwrap_or(20).clamp(1, 200) as usize).map(line).collect::<Vec<_>>().join("\n")),
                "search_notes" => {
                    let words: Vec<String> = a["query"].as_str().unwrap_or("").to_lowercase().split_whitespace().map(str::to_string).collect();
                    if words.is_empty() { return Err("Give at least one word to search for".into()); }
                    Ok(l.iter().filter(|n| { let t = format!("{} {}", n.title, n.body).to_lowercase(); words.iter().all(|w| t.contains(w)) }).take(50).map(line).collect::<Vec<_>>().join("\n"))
                }
                "get_note" => l.iter().find(|n| Some(n.id) == a["id"].as_i64()).map(|n| format!("{}\n{}\n\n{}", n.title, when(n.ts), n.body)).ok_or("No note has that id".into()),
                _ => Err(format!("Unknown tool: {name}")),
            });
            let (text, bad) = match text { Ok(t) if t.is_empty() => ("No notes found".into(), false), Ok(t) => (t, false), Err(e) => (e, true) };
            json!({"content": [{"type": "text", "text": text}], "isError": bad})
        }
        _ => return Some(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "Method not found"}})),
    };
    Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
}

fn exe() -> String { std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default() }
pub fn snippet() -> String { serde_json::to_string_pretty(&json!({"mcpServers": {KEY: {"command": exe(), "args": ["mcp"]}}})).unwrap_or_default() }

fn home() -> PathBuf { std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default() }
fn config(app: &str) -> Option<PathBuf> {
    Some(home().join(match app {
        "claude" => "Library/Application Support/Claude/claude_desktop_config.json",
        "codex" => ".codex/config.toml",
        "gemini" => ".gemini/settings.json",
        "cursor" => ".cursor/mcp.json",
        _ => return None,
    }))
}
/// Whether an app's config already points at this copy of Open Wispr.
pub fn added(app: &str) -> bool { config(app).and_then(|p| std::fs::read_to_string(p).ok()).is_some_and(|t| t.contains(&exe()) && t.contains(KEY)) }

/// Add this server to an app's config, leaving everything else in the file as it was.
pub fn add(app: &str) -> Result<(), String> {
    let p = config(app).ok_or("Unknown app")?;
    write(&p, &exe(), app == "codex")
}
fn write(p: &Path, exe: &str, toml: bool) -> Result<(), String> {
    let dir = p.parent().ok_or("No folder")?;
    if !dir.exists() { return Err("Install and open that app once, then try again".into()); }
    let old = match std::fs::read_to_string(p) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("Couldn't read {}: {e}", p.display())),
    };
    let new = if toml {
        let head = format!("[mcp_servers.{KEY}]");
        // Drop our own earlier table, up to the next one, then add the current one.
        let (mut kept, mut ours) = (vec![], false);
        for l in old.lines() {
            if l.trim_start().starts_with('[') { ours = l.trim() == head; }
            if !ours { kept.push(l); }
        }
        format!("{}\n\n{head}\ncommand = {}\nargs = [\"mcp\"]\n", kept.join("\n").trim_end(), json!(exe)).trim_start().to_string()
    } else {
        let mut v: Value = if old.trim().is_empty() { json!({}) } else { serde_json::from_str(&old).map_err(|_| format!("{} isn't valid JSON, so it was left alone", p.display()))? };
        let root = v.as_object_mut().ok_or("Unexpected config format, so it was left alone")?;
        let servers = root.entry("mcpServers").or_insert_with(|| json!({})).as_object_mut().ok_or("Unexpected config format, so it was left alone")?;
        servers.insert(KEY.into(), json!({"command": exe, "args": ["mcp"]}));
        serde_json::to_string_pretty(&v).map_err(|e| e.to_string())? + "\n"
    };
    if !old.is_empty() { std::fs::write(p.with_extension("open-wispr-backup"), &old).map_err(|e| e.to_string())?; }
    std::fs::write(p, new).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ask(q: Value) -> Option<Value> {
        handle(&q, || Ok(vec![Note { id: 7, ts: 0, title: "Weekly sync".into(), body: "Ship on Friday".into(), ms: 0 }]))
    }
    #[test]
    fn speaks_mcp() {
        let r = ask(json!({"id": 1, "method": "initialize", "params": {"protocolVersion": "2025-03-26"}})).unwrap();
        assert_eq!(r["result"]["protocolVersion"], "2025-03-26");
        assert!(ask(json!({"method": "notifications/initialized"})).is_none());
        let call = |n: &str, a: Value| ask(json!({"id": 2, "method": "tools/call", "params": {"name": n, "arguments": a}})).unwrap()["result"].clone();
        assert!(call("search_notes", json!({"query": "friday SYNC"}))["content"][0]["text"].as_str().unwrap().starts_with("#7"));
        assert!(call("get_note", json!({"id": 7}))["content"][0]["text"].as_str().unwrap().ends_with("Ship on Friday"));
        assert_eq!(call("get_note", json!({"id": 8}))["isError"], true);
        assert_eq!(ask(json!({"id": 3, "method": "nope"})).unwrap()["error"]["code"], -32601);
    }
    #[test]
    fn config_edits_keep_everything_else() {
        let d = std::env::temp_dir().join(format!("ow-mcp-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (j, t) = (d.join("a.json"), d.join("b.toml"));
        std::fs::write(&j, r#"{"z":1,"mcpServers":{"other":{"command":"x"}},"a":2}"#).unwrap();
        write(&j, "/A b/ow", false).unwrap();
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&j).unwrap()).unwrap();
        assert_eq!((v["mcpServers"]["other"]["command"].as_str(), v["mcpServers"][KEY]["command"].as_str()), (Some("x"), Some("/A b/ow")));
        assert_eq!(v.as_object().unwrap().keys().collect::<Vec<_>>(), ["z", "mcpServers", "a"]);
        std::fs::write(&j, "{ broken").unwrap();
        assert!(write(&j, "/x", false).is_err());
        assert_eq!(std::fs::read_to_string(&j).unwrap(), "{ broken");
        std::fs::write(&t, "model = \"m\"\n\n[mcp_servers.z]\ncommand = \"z\"\n").unwrap();
        write(&t, "/old", true).unwrap();
        write(&t, "/new", true).unwrap();
        let s = std::fs::read_to_string(&t).unwrap();
        assert!(s.contains("[mcp_servers.z]") && s.contains("\"/new\"") && !s.contains("/old") && s.matches("open-wispr]").count() == 1);
        std::fs::remove_dir_all(d).unwrap();
    }
}
