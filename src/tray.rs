//! The menu bar item.
use crate::session::{on_main, Msg};
use crate::engine::DETECT;
use crate::{app, audio, card, langs, open_link, open_main, profile, session, tips, App};
use parking_lot::Mutex;
use tauri::menu::{CheckMenuItem, IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{TrayIcon, TrayIconBuilder};
use tauri::Wry;

static TRAY: Mutex<Option<TrayIcon<Wry>>> = Mutex::new(None);
static SHOWN: Mutex<String> = Mutex::new(String::new());

fn menu(a: &App, last: bool, mics: &[audio::Mic]) -> tauri::Result<Menu<Wry>> {
    let (h, s) = (&a.handle, a.settings.read().clone());
    let item = |id: &str, t: &str, on: bool, k: Option<&str>| MenuItem::with_id(h, id, t, on, k);
    let tick = |id: String, t: &str, on: bool| CheckMenuItem::with_id(h, id, t, true, on, None::<&str>);
    let sep = || PredefinedMenuItem::separator(h);
    let mut m = vec![tick("mic:auto".into(), "Recommended", s.mic == "auto")?];
    for x in mics { m.push(tick(format!("mic:{}", x.uid), &x.name, s.mic == x.uid)?); }
    let mut l = vec![];
    if s.detectable() >= 2 { l.push(tick(format!("lang:{DETECT}"), "Detect automatically", s.language == DETECT)?); }
    for id in &s.languages { l.push(tick(format!("lang:{id}"), langs::find(id).map_or("Hinglish", |l| l.name), s.language == *id)?); }
    let (rule, more) = (sep()?, item("languages", "More languages…", true, None)?);
    let mut lang = refs(&l);
    lang.push(&rule);
    lang.push(&more);
    let p = profile::ALL.iter().map(|(id, t)| tick(format!("profile:{id}"), t, s.profile == *id)).collect::<tauri::Result<Vec<_>>>()?;
    fn refs(v: &[CheckMenuItem<Wry>]) -> Vec<&dyn IsMenuItem<Wry>> { v.iter().map(|x| x as _).collect() }
    Menu::with_items(h, &[
        &item("meetings", "See all upcoming meetings", true, None)?, &sep()?,
        &item("note", "Start Notetaker", true, None)?, &item("open", "Open Open Wispr", true, None)?, &sep()?,
        &item("updates", "Check for updates…", true, None)?, &sep()?,
        &item("paste", "Paste last transcript", last, Some("Ctrl+Cmd+V"))?, &sep()?,
        &item("shortcuts", "Shortcuts", true, None)?,
        &Submenu::with_items(h, "Microphone", true, &refs(&m))?, &Submenu::with_items(h, "Language", true, &lang)?, &Submenu::with_items(h, "Profile", true, &refs(&p))?, &sep()?,
        &item("help", "Help center", true, None)?, &item("support", "Talk to support", true, Some("Cmd+/"))?, &item("feedback", "Share feedback", true, None)?, &sep()?,
        &tick("next".into(), "Show next meeting in menu bar", s.next_meeting_in_bar)?,
        &item("quit", "Quit Open Wispr", true, Some("Cmd+Q"))?,
    ])
}

fn clicked(id: &str) {
    match id {
        "meetings" => { if app().settings.read().calendar { open_main("notetaker") } else { card::show("calendar", serde_json::json!({})) } }
        "note" => app().send(Msg::Note),
        "open" => open_main(""),
        "updates" => { std::thread::spawn(crate::updates::check); }
        "paste" => app().send(Msg::PasteLast),
        "shortcuts" => open_main("settings/general"),
        "languages" => open_main("settings/languages"),
        "help" => open_main("help"),
        "support" | "feedback" => open_link(id.into()),
        "next" => {
            app().update(|s| s.next_meeting_in_bar = !s.next_meeting_in_bar);
            if app().settings.read().calendar { refresh() } else { card::show("calendar", serde_json::json!({})) }
        }
        "quit" => app().handle.exit(0),
        _ => match id.split_once(':') {
            Some(("mic", v)) => app().update(|s| s.mic = v.into()),
            Some(("profile", v)) => app().update(|s| s.profile = v.into()),
            Some(("lang", v)) => { app().update(|s| s.language = v.into()); crate::fetch_languages(); crate::preload(); refresh(); }
            _ => {}
        },
    }
}

/// "Standup in 12 min", shortened to fit the menu bar.
fn title(list: &[crate::calendar::Meeting], now: i64) -> Option<String> {
    let m = list.iter().find(|m| m.start > now && m.start - now < 12 * 3_600_000)?;
    let (min, mut t) = ((m.start - now + 59_999) / 60_000, m.title.chars().take(22).collect::<String>());
    if m.title.chars().count() > 22 { t = t.trim_end().to_string() + "…"; }
    Some(if min < 60 { format!("{t} in {min} min") } else { format!("{t} in {} h", (min + 30) / 60) })
}

/// Callable from any thread. Rebuilds the menu only when something in it changed.
pub fn refresh() {
    let (mics, last) = (audio::mics(), app().db.last_text().is_some());
    on_main(move || {
        let s = app().settings.read().clone();
        let t = TRAY.lock();
        let Some(t) = t.as_ref() else { return };
        let _ = t.set_title(s.next_meeting_in_bar.then(|| title(&app().meetings.read(), session::now())).flatten());
        let sig = format!("{last}{}{}{:?}{}{}{:?}", s.mic, s.language, s.languages, s.profile, s.next_meeting_in_bar, mics.iter().map(|m| &m.name).collect::<Vec<_>>());
        if std::mem::replace(&mut *SHOWN.lock(), sig.clone()) != sig { if let Ok(m) = menu(app(), last, &mics) { let _ = t.set_menu(Some(m)); } }
    });
}

pub fn create() -> tauri::Result<()> {
    let t = TrayIconBuilder::new()
        .icon_templated(tauri::image::Image::from_bytes(include_bytes!("../icons/tray.png"))?)
        .tooltip("Open Wispr").menu(&menu(app(), false, &[])?)
        .on_menu_event(|_, e| clicked(e.id().as_ref()))
        .build(&app().handle)?;
    *TRAY.lock() = Some(t);
    std::thread::spawn(tips::run);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn next_meeting_title() {
        let m = |t: &str, min: i64| crate::calendar::Meeting { id: "".into(), title: t.into(), start: min * 60_000, end: min * 60_000 + 1 };
        assert_eq!(title(&[m("Past", -5), m("Standup", 12)], 0).unwrap(), "Standup in 12 min");
        assert_eq!(title(&[m("A very long planning meeting", 120)], 0).unwrap(), "A very long planning m… in 2 h");
        assert_eq!(title(&[m("Tomorrow", 60 * 20)], 0), None);
    }
}
