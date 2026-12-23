//! Upcoming meetings from the Mac's own calendar store (EventKit). Nothing goes online: Google and
//! Outlook calendars appear here once the account is added in System Settings.
use objc2::rc::{autoreleasepool, Retained};
use objc2::runtime::{AnyObject, Bool};
use objc2::{class, msg_send, sel};
use objc2_foundation::NSString;
use serde::Serialize;

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Meeting { pub id: String, pub title: String, pub start: i64, pub end: i64 }

/// 0 not asked, 1 restricted, 2 denied, 3 allowed (4 is "add events only", which can't read)
pub fn status() -> isize {
    let s: isize = unsafe { msg_send![class!(EKEventStore), authorizationStatusForEntityType: 0usize] };
    if s == 4 { 2 } else { s }
}

pub fn ask(done: impl Fn(bool) + 'static) {
    unsafe {
        let store: Retained<AnyObject> = msg_send![class!(EKEventStore), new];
        let keep = store.clone();
        let cb = block2::RcBlock::new(move |ok: Bool, _e: *mut AnyObject| { let _alive = &keep; done(ok.as_bool()); });
        let full: Bool = msg_send![&store, respondsToSelector: sel!(requestFullAccessToEventsWithCompletion:)];
        if full.as_bool() { let _: () = msg_send![&store, requestFullAccessToEventsWithCompletion: &*cb]; }
        else { let _: () = msg_send![&store, requestAccessToEntityType: 0usize, completion: &*cb]; }
    }
}

unsafe fn items(a: &AnyObject) -> Vec<Retained<AnyObject>> {
    let n: usize = msg_send![a, count];
    (0..n).map(|i| msg_send![a, objectAtIndex: i]).collect()
}
unsafe fn text(o: &AnyObject, title: bool) -> String {
    let s: Option<Retained<NSString>> = if title { msg_send![o, title] } else { msg_send![o, eventIdentifier] };
    s.map(|s| s.to_string()).unwrap_or_default()
}

/// Timed events that end after now and start within `hours`, soonest first.
pub fn upcoming(hours: f64) -> Vec<Meeting> {
    if status() != 3 { return vec![]; }
    autoreleasepool(|_| unsafe {
        let store: Retained<AnyObject> = msg_send![class!(EKEventStore), new];
        let from: Retained<AnyObject> = msg_send![class!(NSDate), date];
        let to: Retained<AnyObject> = msg_send![class!(NSDate), dateWithTimeIntervalSinceNow: hours * 3600.0];
        let none: *const AnyObject = std::ptr::null();
        let p: Retained<AnyObject> = msg_send![&store, predicateForEventsWithStartDate: &*from, endDate: &*to, calendars: none];
        let ev: Option<Retained<AnyObject>> = msg_send![&store, eventsMatchingPredicate: &*p];
        let Some(ev) = ev else { return vec![] };
        let mut v: Vec<Meeting> = items(&ev).iter().filter_map(|e| {
            let all_day: Bool = msg_send![&**e, isAllDay];
            if all_day.as_bool() { return None; }
            let (s, f): (Retained<AnyObject>, Retained<AnyObject>) = (msg_send![&**e, startDate], msg_send![&**e, endDate]);
            let (s, f): (f64, f64) = (msg_send![&s, timeIntervalSince1970], msg_send![&f, timeIntervalSince1970]);
            let start = (s * 1000.0) as i64;
            Some(Meeting { id: format!("{}@{start}", text(e, false)), title: text(e, true), start, end: (f * 1000.0) as i64 })
        }).collect();
        v.sort_by_key(|m| m.start);
        v
    })
}

/// Which online calendars this Mac already syncs: (Google, Outlook).
pub fn accounts() -> (bool, bool) {
    if status() != 3 { return (false, false); }
    autoreleasepool(|_| unsafe {
        let store: Retained<AnyObject> = msg_send![class!(EKEventStore), new];
        let src: Retained<AnyObject> = msg_send![&store, sources];
        items(&src).iter().fold((false, false), |(g, o), s| {
            let (kind, name): (isize, String) = (msg_send![&**s, sourceType], text(s, true).to_lowercase());
            (g || (kind == 2 && (name.contains("google") || name.contains("gmail"))), o || kind == 1 || name.contains("outlook"))
        })
    })
}

/// The meeting going on now, or about to start.
pub fn current(list: &[Meeting], now: i64) -> Option<&Meeting> {
    list.iter().filter(|m| m.start - 10 * 60_000 <= now && now < m.end).max_by_key(|m| m.start)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn picks_the_current_meeting() {
        let m = |id: &str, s: i64, e: i64| Meeting { id: id.into(), title: id.into(), start: s * 60_000, end: e * 60_000 };
        let l = [m("long", 0, 120), m("next", 60, 90)];
        assert_eq!(current(&l, 20 * 60_000).unwrap().id, "long");
        assert_eq!(current(&l, 55 * 60_000).unwrap().id, "next");
        assert_eq!(current(&l, 130 * 60_000), None);
    }
}
