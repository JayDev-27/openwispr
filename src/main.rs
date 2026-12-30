#![allow(clippy::missing_safety_doc)]
mod audio;
mod bar;
mod calendar;
mod card;
mod cli;
mod code;
mod db;
mod emoji;
mod engine;
mod hotkey;
mod langs;
mod lists;
mod mcp;
mod models;
mod native;
mod profile;
mod session;
mod settings;
mod text;
mod tips;
mod tray;
mod updates;

use parking_lot::{Mutex, RwLock};
use serde_json::{json, Value};
use session::Msg;
use settings::Settings;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{mpsc, Arc, OnceLock};
use tauri::{ActivationPolicy, AppHandle, Emitter, Manager, RunEvent, TitleBarStyle, WebviewUrl, WebviewWindowBuilder};

pub const REPO: &str = "https://github.com/JayDev-27/openwispr";

pub struct App {
    pub settings: RwLock<Settings>,
    pub engine: engine::Engine,
    pub db: db::Db,
    pub level: Arc<AtomicU32>,
    pub handle: AppHandle,
    pub meetings: RwLock<Vec<calendar::Meeting>>,
    pub project: RwLock<Option<code::Project>>,
    tx: mpsc::Sender<Msg>,
    installs: Mutex<HashMap<String, Arc<AtomicBool>>>,
    route: Mutex<String>,
}
static APP: OnceLock<App> = OnceLock::new();
pub fn app() -> &'static App { APP.get().expect("app is running") }

impl App {
    pub fn send(&self, m: Msg) { let _ = self.tx.send(m); }
    pub fn emit(&self, event: &str, v: impl serde::Serialize + Clone) { let _ = self.handle.emit(event, v); }
    pub fn update(&self, f: impl FnOnce(&mut Settings)) {
        let s = { let mut s = self.settings.write(); f(&mut s); s.clone() };
        settings::save(&s);
        self.emit("settings", s);
    }
}

type Res<T> = Result<T, String>;
fn e(x: impl std::fmt::Display) -> String { x.to_string() }

fn model_list() -> Value {
    let live = app().installs.lock();
    let mut all: Vec<Value> = models::specs().map(|s| json!({
        "id": s.id, "name": s.name(), "about": s.about(), "source": s.source(), "download": s.download_bytes,
        "installed": models::installed(s.id), "installing": live.contains_key(s.id),
    })).collect();
    if let Ok(f) = std::fs::metadata(models::path(models::OLD)) {
        all.push(json!({"id": models::OLD, "name": "Whisper large-v3-turbo", "about": "Wrote English and Hindi in earlier versions. Nothing uses it now, so you can remove it.", "source": "OpenAI · MIT", "download": f.len(), "installed": true, "installing": false}));
    }
    all.into()
}
#[tauri::command]
fn boot() -> Value {
    json!({
        "languages": langs::ALL.iter().map(|l| json!({"id": l.id, "name": l.name, "own": l.own, "pack": l.pack})).collect::<Vec<_>>(),
        "settings": *app().settings.read(), "models": model_list(), "mics": audio::mics(), "autoMic": audio::choose("auto"),
        "mic": native::mic_status(), "accessibility": native::accessibility(), "ram": native::ram_gb(), "version": env!("CARGO_PKG_VERSION"),
        "keys": hotkey::KEYS.iter().map(|k| json!({"id": k.0, "symbol": k.1, "label": k.2})).collect::<Vec<_>>(),
        "repo": REPO, "calendar": calendar::status(), "calendars": calendar::accounts(), "meetings": *app().meetings.read(),
        "mcp": mcp::APPS.iter().filter(|a| mcp::added(a)).collect::<Vec<_>>(), "mcpConfig": mcp::snippet(),
        "project": app().project.read().as_ref().map(|p| json!({"root": p.root, "files": p.files.len(), "names": p.names()})),
        "notInstalled": native::not_installed(), "route": std::mem::take(&mut *app().route.lock()),
    })
}
#[tauri::command]
fn set_settings(patch: serde_json::Map<String, Value>) -> Res<()> {
    let old = app().settings.read().clone();
    let mut v = serde_json::to_value(&old).map_err(e)?;
    for (k, x) in patch { v[k] = x; }
    let mut new: Settings = serde_json::from_value(v).map_err(e)?;
    new.check_languages();
    if new.launch_at_login != old.launch_at_login { native::set_login_item(new.launch_at_login)?; }
    app().update(|s| *s = new.clone());
    if new.hotkey != old.hotkey { hotkey::set_key(&new.hotkey); }
    if new.show_dock != old.show_dock { dock_icon(new.show_dock); }
    if new.show_bar != old.show_bar || new.bar_position != old.bar_position { bar::refresh(); }
    if new.keep_audio_days != old.keep_audio_days { std::thread::spawn(expire_audio); }
    if new.language != old.language || new.languages != old.languages {
        if new.onboarded { fetch_languages(); }
        preload();
        std::thread::spawn(tray::refresh);
    }
    hotkey::NOTE_KEY.store(new.note_shortcut, Ordering::Relaxed);
    if new.code_project != old.code_project { std::thread::spawn(index_project); }
    std::thread::spawn(tips::refresh_calendar);
    Ok(())
}
#[tauri::command]
fn dictations(from: i64, to: i64, q: String, limit: i64) -> Res<Vec<db::Dictation>> { app().db.list(from, to, &q, limit).map_err(e) }
#[tauri::command]
fn flag(id: i64, on: bool) -> Res<()> { app().db.flag(id, on).map_err(e) }
#[tauri::command]
fn remove(id: i64) -> Res<()> {
    let _ = std::fs::remove_file(session::audio_file(id));
    app().db.delete(id).map_err(e)
}
#[tauri::command]
fn clear_history() -> Res<()> {
    // Only this app's own recordings live in this folder.
    let _ = std::fs::remove_dir_all(models::data_dir().join("audio"));
    app().db.clear().map_err(e)
}
#[tauri::command]
fn audio_clip(id: i64) -> Res<tauri::ipc::Response> { std::fs::read(session::audio_file(id)).map(tauri::ipc::Response::new).map_err(|_| "The audio for this dictation has been deleted".into()) }
#[tauri::command(async)]
fn redo(id: i64) -> Res<String> { session::redo(id).map_err(e) }
#[tauri::command]
fn copy(text: String) { native::copy(&text) }
#[tauri::command]
fn stats() -> Res<Vec<(i64, i64, i64, String)>> { app().db.stats().map_err(e) }
#[tauri::command]
fn notes(kind: String) -> Res<Vec<db::Note>> { app().db.notes(&kind).map_err(e) }
#[tauri::command]
fn save_note(kind: String, id: Option<i64>, title: String, body: String) -> Res<i64> { app().db.save_note(&kind, id, session::now(), &title, &body, 0).map_err(e) }
#[tauri::command]
fn delete_note(kind: String, id: i64) -> Res<()> { app().db.delete_note(&kind, id).map_err(e) }
#[tauri::command]
fn pairs(kind: String) -> Res<Vec<db::Pair>> { app().db.pairs(&kind).map_err(e) }
#[tauri::command]
fn save_pair(kind: String, id: Option<i64>, a: String, b: String) -> Res<()> { app().db.save_pair(&kind, id, a.trim(), b.trim()).map_err(e) }
#[tauri::command]
fn delete_pair(kind: String, id: i64) -> Res<()> { app().db.delete_pair(&kind, id).map_err(e) }
#[tauri::command]
fn record(what: String) {
    app().send(match what.as_str() { "note" => Msg::Note, "finish" => Msg::Finish, "cancel" => Msg::Cancel, _ => Msg::HandsFree });
}
#[tauri::command(async)]
fn permission(kind: String) {
    static ASKED: AtomicBool = AtomicBool::new(false);
    if kind == "mic" {
        if native::mic_status() == 0 { native::ask_mic(|| app().emit("permission", ())); } else { native::open_url("x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone"); }
        return;
    }
    if native::accessibility() { return app().emit("permission", ()); }
    if ASKED.swap(true, Ordering::Relaxed) { return native::open_url("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"); }
    native::ask_accessibility();
    // Come back to the front as soon as the switch is flipped.
    std::thread::spawn(|| for _ in 0..1200 {
        std::thread::sleep(std::time::Duration::from_millis(500));
        if native::accessibility() { app().emit("permission", ()); return open_main(""); }
    });
}
#[tauri::command]
fn quit() { app().handle.exit(0) }
#[tauri::command]
fn model_install(id: String) {
    let cancel = Arc::new(AtomicBool::new(false));
    if app().installs.lock().insert(id.clone(), cancel.clone()).is_some() { return; }
    std::thread::spawn(move || {
        let r = models::install(&id, &cancel, &mut |stage, p| app().emit("model", json!({"id": id, "stage": stage, "progress": p})));
        app().installs.lock().remove(&id);
        let error = r.err().map(|x| x.to_string()).filter(|x| x != "cancelled");
        app().emit("model", json!({"id": id, "stage": "done", "error": error}));
        preload();
    });
}
/// Download what the enabled languages still need. They're about 35 MB each; Hinglish is far bigger, so that one
/// waits for its own button.
pub fn fetch_languages() {
    let s = app().settings.read().clone();
    let mut need = engine::Lang::of(&s).missing();
    for l in s.languages.iter().filter_map(|l| langs::find(l)) { if !models::installed(l.pack) && !need.contains(&l.pack) { need.push(l.pack); } }
    for id in need.into_iter().filter(|id| *id != models::HINGLISH) { model_install(id.into()); }
}
#[tauri::command]
fn model_cancel(id: String) { if let Some(c) = app().installs.lock().get(&id) { c.store(true, Ordering::Relaxed); } }
#[tauri::command(async)]
fn model_delete(id: String) -> Res<()> {
    app().engine.unload();
    std::fs::remove_file(models::path(&id)).map_err(e)
}

#[tauri::command]
fn open_link(name: String) {
    let path = match name.as_str() {
        "support" => "/issues/new/choose", "feedback" => "/discussions", "help" => "#readme", "releases" => "/releases", "contribute" => "/blob/main/CONTRIBUTING.md", "issues" => "/issues",
        "linkedin" => return native::open_url(&format!("https://www.linkedin.com/sharing/share-offsite/?url={REPO}")),
        "applications" => return native::open_url("file:///Applications/"),
        "accounts" => return native::open_url("x-apple.systempreferences:com.apple.Internet-Accounts-Settings.extension"),
        _ => "",
    };
    native::open_url(&format!("{REPO}{path}"));
}
#[tauri::command]
fn star() { app().update(|s| s.starred = true); native::open_url(REPO); }
#[tauri::command]
fn show_card(kind: String) { if kind == "tip" { tips::show_tip() } else { card::show(&kind, json!({})) } }
#[tauri::command]
fn connect_calendar() { card::connect_calendar() }
#[tauri::command]
fn check_updates() { std::thread::spawn(updates::check); }
#[tauri::command]
fn mcp_add(name: String) -> Res<()> { mcp::add(&name) }
#[tauri::command(async)]
fn choose_project() -> Res<bool> {
    let (tx, rx) = mpsc::channel();
    session::on_main(move || { let _ = tx.send(native::choose_folder()); });
    let Some(p) = rx.recv().map_err(e)? else { return Ok(false) };
    app().update(|s| s.code_project = p);
    index_project();
    Ok(true)
}
fn index_project() {
    let p = app().settings.read().code_project.clone();
    *app().project.write() = (!p.is_empty() && std::path::Path::new(&p).is_dir()).then(|| code::Project::index(std::path::Path::new(&p)));
}
/// Hand a note to another app: the text goes on the clipboard, then that app opens.
#[tauri::command]
fn send_note(to: String, title: String, body: String) {
    native::copy(&if to == "gmail" { body } else { format!("{title}\n\n{body}") });
    native::open_url(match to.as_str() { "gmail" => "https://mail.google.com/mail/?view=cm&fs=1", "notion" => "https://notion.new", _ => "slack://open" });
}
#[tauri::command]
fn export_team() -> Res<String> {
    let list = |k| app().db.pairs(k).map(|v| v.into_iter().map(|p| (p.a, p.b)).collect::<Vec<_>>()).map_err(e);
    let v = json!({"dictionary": list("dictionary")?, "snippets": list("snippets")?});
    let p = app().handle.path().download_dir().map_err(e)?.join("open-wispr-team.json");
    std::fs::write(&p, serde_json::to_vec_pretty(&v).map_err(e)?).map_err(e)?;
    Ok(p.display().to_string())
}
/// Back to default settings. History, notes and models stay.
#[tauri::command]
fn reset_app() {
    let name = app().settings.read().name.clone();
    if app().settings.read().launch_at_login { let _ = native::set_login_item(false); }
    app().update(|s| *s = Settings { name, last_version: env!("CARGO_PKG_VERSION").into(), ..Default::default() });
    app().handle.restart();
}

/// Load the active model ahead of the first dictation.
pub fn preload() {
    std::thread::spawn(|| {
        let lang = engine::Lang::of(&app().settings.read());
        if lang.missing().is_empty() { let _ = app().engine.ensure(&lang); }
    });
}
fn expire_audio() {
    let days = app().settings.read().keep_audio_days as i64;
    for id in app().db.expire_audio(session::now() - days * 86_400_000).unwrap_or_default() { let _ = std::fs::remove_file(session::audio_file(id)); }
}
fn dock_icon(on: bool) { let _ = app().handle.set_activation_policy(if on { ActivationPolicy::Regular } else { ActivationPolicy::Accessory }); }

/// Show the main window, creating it if needed. It is destroyed on close to give its memory back.
pub fn open_main(route: &str) {
    let route = route.to_string();
    session::on_main(move || {
        let h = &app().handle;
        if let Some(w) = h.get_webview_window("main") {
            let _ = w.unminimize();
            let _ = w.show();
            let _ = w.set_focus();
            if !route.is_empty() { app().emit("route", route); }
            return;
        }
        *app().route.lock() = route;
        let w = WebviewWindowBuilder::new(h, "main", WebviewUrl::App("index.html".into()))
            .title("Open Wispr").inner_size(1240.0, 780.0).min_inner_size(980.0, 620.0)
            .title_bar_style(TitleBarStyle::Overlay).hidden_title(true)
            .traffic_light_position(tauri::LogicalPosition::new(16.0, 20.0))
            .build();
        if let Ok(w) = w { let _ = w.set_focus(); }
    });
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if cli::run(&args) { return; }
    whisper_rs::install_logging_hooks();
    let snap = args.first().filter(|a| *a == "snapshots").and(args.get(1)).cloned();
    tauri::Builder::default()
        .setup(move |t| {
            let (tx, rx) = mpsc::channel();
            let s = settings::load();
            hotkey::set_key(&s.hotkey);
            let db = db::Db::open(&models::data_dir().join("open-wispr.db"))?;
            let _ = APP.set(App { settings: RwLock::new(s.clone()), engine: Default::default(), db, level: Default::default(), handle: t.handle().clone(), tx: tx.clone(), installs: Default::default(), meetings: Default::default(), project: Default::default(), route: Default::default() });
            if !s.show_dock { dock_icon(false); }
            bar::create();
            if let Some(d) = snap {
                bar::snapshots(std::path::Path::new(&d));
                std::process::exit(0);
            }
            hotkey::NOTE_KEY.store(s.note_shortcut, Ordering::Relaxed);
            tray::create()?;
            std::thread::Builder::new().name("session".into()).spawn(move || session::run(rx))?;
            hotkey::start(tx);
            std::thread::spawn(expire_audio);
            std::thread::spawn(index_project);
            preload();
            open_main("");
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![boot, set_settings, dictations, flag, remove, clear_history, audio_clip, redo, copy, stats, notes, save_note, delete_note, pairs, save_pair, delete_pair, record, permission, model_install, model_cancel, model_delete, open_link, star, show_card, connect_calendar, check_updates, mcp_add, choose_project, send_note, export_team, reset_app, quit])
        .build(tauri::generate_context!())
        .expect("Open Wispr failed to start")
        .run(|_, ev| match ev {
            RunEvent::ExitRequested { code: None, api, .. } => api.prevent_exit(), // closing the window keeps dictation running
            RunEvent::Reopen { .. } => open_main(""),
            RunEvent::Exit => { if let Some(a) = APP.get() { a.engine.unload(); } }
            _ => {}
        });
}
