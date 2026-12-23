//! Decides when a card appears: tips after a dictation, milestones, news and meeting reminders.
use crate::{app, calendar, card, session, settings, tray};
use chrono::{Local, TimeZone};
use serde_json::json;
use std::collections::BTreeSet;
use std::time::Duration;

/// Every tip and the page it teaches. The words and pictures live in ui/card.html.
pub const TIPS: &[&str] = &["star", "handsfree", "snippets", "dictionary", "style", "notetaker", "move", "paste", "mcp", "languages"];
const HOUR: i64 = 3_600_000;
/// Tips stay rare: at most one in this time.
const GAP: i64 = 3 * HOUR;
const WORDS: &[i64] = &[100, 500, 1_000, 5_000, 10_000, 25_000, 50_000, 100_000, 250_000, 500_000, 1_000_000];
const DAYS: &[usize] = &[3, 7, 14, 30, 50, 100, 200, 365];

/// A tip the user hasn't seen in this round, chosen at random. None when every tip is irrelevant.
fn pick(seen: &[String], skip: &[&str], roll: usize) -> Option<&'static str> {
    let fits: Vec<&str> = TIPS.iter().copied().filter(|t| !skip.contains(t)).collect();
    let fresh: Vec<&str> = fits.iter().copied().filter(|t| !seen.iter().any(|s| s == t)).collect();
    let from = if fresh.is_empty() { fits } else { fresh };
    (!from.is_empty()).then(|| from[roll % from.len()])
}

pub fn show_tip() {
    let s = app().settings.read().clone();
    let has = |k| !app().db.pairs(k).unwrap_or_default().is_empty();
    let mut skip = vec![];
    if s.starred { skip.push("star"); }
    if has("snippets") { skip.push("snippets"); }
    if has("dictionary") { skip.push("dictionary"); }
    if s.bar_position != "bottom" { skip.push("move"); }
    let Some(t) = pick(&s.tips_seen, &skip, session::now() as usize / 7) else { return };
    app().update(|s| {
        if TIPS.iter().all(|t| skip.contains(t) || s.tips_seen.iter().any(|x| x == t)) { s.tips_seen.clear(); }
        s.tips_seen.push(t.into());
        s.last_tip = session::now();
    });
    card::show(t, json!({}));
}

fn streak(days: &BTreeSet<chrono::NaiveDate>, today: chrono::NaiveDate) -> usize {
    std::iter::successors(Some(today), |d| d.pred_opt()).take_while(|d| days.contains(d)).count()
}

/// Called after text has been typed. Waits a moment so it never gets in the way of the text itself.
pub fn after_dictation() {
    std::thread::sleep(Duration::from_millis(3500));
    let s = app().settings.read().clone();
    let rows = app().db.stats().unwrap_or_default();
    let Some(last) = rows.last() else { return };
    if s.milestones {
        let total: i64 = rows.iter().map(|r| r.1).sum();
        if let Some(n) = WORDS.iter().find(|n| total >= **n && total - last.1 < **n) { return card::show("milestone", json!({"n": n, "unit": "words", "line": "All spoken, never typed."})); }
        let day = |ts: i64| Local.timestamp_millis_opt(ts).single().map(|t| t.date_naive());
        let days: BTreeSet<_> = rows.iter().filter_map(|r| day(r.0)).collect();
        let first_today = rows.iter().filter(|r| day(r.0) == day(last.0)).count() == 1;
        if let Some(d) = day(last.0) {
            let n = streak(&days, d);
            if first_today && DAYS.contains(&n) { return card::show("milestone", json!({"n": n, "unit": "day streak", "line": "Your voice is on a roll."})); }
        }
    }
    // Let people settle in before the first tip.
    if s.suggestions && rows.len() >= 3 && session::now() - s.last_tip > GAP && !settings::presenting(&crate::native::frontmost().0) { show_tip(); }
}

pub fn refresh_calendar() {
    let on = app().settings.read().calendar;
    *app().meetings.write() = if on { calendar::upcoming(7.0 * 24.0) } else { vec![] };
    app().emit("meetings", ());
    tray::refresh();
}

/// Background clock: calendar, meeting reminders, and the menu bar title.
pub fn run() {
    let s = app().settings.read().clone();
    let now = env!("CARGO_PKG_VERSION");
    if s.last_version != now {
        app().update(|s| s.last_version = now.into());
        if !s.last_version.is_empty() && s.announcements { std::thread::sleep(Duration::from_secs(5)); card::show("news", json!({"version": now})); }
    }
    let mut reminded: Vec<String> = vec![];
    loop {
        refresh_calendar();
        let (t, s) = (session::now(), app().settings.read().clone());
        let soon = app().meetings.read().iter().find(|m| m.start - t < 75_000 && t - m.start < 60_000 && !reminded.contains(&m.id)).cloned();
        if let Some(m) = soon.filter(|_| s.meeting_reminders) {
            card::show("meeting", json!({"title": m.title, "start": m.start}));
            reminded.push(m.id);
        }
        std::thread::sleep(Duration::from_secs(30));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tips_rotate_without_repeats() {
        let mut seen: Vec<String> = vec![];
        for i in 0..TIPS.len() - 1 { let t = pick(&seen, &["star"], i * 31).unwrap(); assert!(t != "star" && !seen.contains(&t.to_string())); seen.push(t.into()); }
        assert!(pick(&seen, &["star"], 5).is_some());
        assert!(pick(&[], TIPS, 0).is_none());
    }
    #[test]
    fn every_tip_has_a_design() {
        let html = include_str!("../ui/card.html");
        for t in TIPS.iter().chain(&["calendar", "milestone", "news", "meeting", "copy"]) { assert!(html.contains(&format!("\n  {t}: ")), "{t}"); }
    }
    #[test]
    fn counts_streaks() {
        let d = |n| chrono::NaiveDate::from_ymd_opt(2026, 3, n).unwrap();
        assert_eq!(streak(&[d(1), d(3), d(4), d(5)].into(), d(5)), 3);
    }
}
