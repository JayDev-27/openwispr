//! The animated card above the Flow Bar. A small web view in a panel that never takes focus, created
//! for each card and thrown away afterwards so it costs no memory the rest of the time.
use crate::bar::{self, Panel, View};
use crate::session::{on_main, Msg};
use crate::{app, calendar, native, open_main, tips};
use base64::Engine as _;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{define_class, msg_send, sel, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::*;
use objc2_foundation::*;
use objc2_web_kit::*;
use serde_json::{json, Value};
use std::cell::RefCell;

struct Card { panel: Retained<Panel>, web: Retained<Web>, id: u64 }
thread_local! { static TEXT: RefCell<String> = const { RefCell::new(String::new()) }; }
thread_local! { static CARD: RefCell<Option<Card>> = const { RefCell::new(None) }; }

define_class!(
    #[unsafe(super(WKWebView))]
    #[thread_kind = MainThreadOnly]
    #[name = "OpenWisprCardView"]
    struct Web;
    impl Web {
        // The panel is never the key window, so the first click has to count.
        #[unsafe(method(acceptsFirstMouse:))]
        fn first_mouse(&self, _e: Option<&NSEvent>) -> bool { true }
    }
);
define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "OpenWisprCardHandler"]
    struct Handler;
    unsafe impl NSObjectProtocol for Handler {}
    unsafe impl WKScriptMessageHandler for Handler {
        #[unsafe(method(userContentController:didReceiveScriptMessage:))]
        fn receive(&self, _c: &WKUserContentController, m: &WKScriptMessage) {
            let body = unsafe { m.body() };
            if let Ok(s) = body.downcast::<NSString>() { act(&s.to_string()); }
        }
    }
);

const W: f64 = 392.0;

pub fn visible() -> bool { CARD.with(|c| c.try_borrow().map_or(true, |c| c.is_some())) }

/// Callable from any thread. Does nothing while the user is dictating or another card is up.
pub fn show(kind: &str, data: Value) {
    let v = json!({"kind": kind, "data": data, "key": crate::hotkey::label(&app().settings.read().hotkey).1});
    on_main(move || open(v));
}

/// Dictated with no text box selected: show the text with a Copy button.
pub fn copy(t: &str) {
    let v = json!({"kind": "copy", "data": {"text": t}});
    let t = t.to_string();
    on_main(move || { hide(); TEXT.set(t); open(v); });
}

fn html(v: &Value) -> String {
    let b64 = |b: &[u8]| base64::engine::general_purpose::STANDARD.encode(b);
    // "<" is escaped so a meeting title can't close the script tag.
    include_str!("../ui/card.html")
        .replace("fonts/figtree-latin-wght-normal.woff2", &format!("data:font/woff2;base64,{}", b64(include_bytes!("../ui/fonts/figtree-latin-wght-normal.woff2"))))
        .replace("fonts/eb-garamond-latin-wght-normal.woff2", &format!("data:font/woff2;base64,{}", b64(include_bytes!("../ui/fonts/eb-garamond-latin-wght-normal.woff2"))))
        .replace("window.CARD || null", &v.to_string().replace('<', "\\u003c"))
}

fn open(v: Value) {
    if visible() || !bar::resting() || !app().settings.read().onboarded { return; }
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let id = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mtm = MainThreadMarker::new().expect("main thread");
    let panel = bar::panel(mtm, 26, true);
    let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(W, 320.0));
    let web: Retained<Web> = unsafe {
        let cfg = WKWebViewConfiguration::new(mtm);
        cfg.setWebsiteDataStore(&WKWebsiteDataStore::nonPersistentDataStore(mtm));
        let h: Retained<Handler> = msg_send![Handler::alloc(mtm), init];
        cfg.userContentController().addScriptMessageHandler_name(ProtocolObject::from_ref(&*h), &NSString::from_str("card"));
        let w: Retained<Web> = msg_send![Web::alloc(mtm), initWithFrame: frame, configuration: &*cfg];
        let _: () = msg_send![&w, setValue: &*NSNumber::new_bool(false), forKey: &*NSString::from_str("drawsBackground")];
        w.loadHTMLString_baseURL(&NSString::from_str(&html(&v)), None);
        w
    };
    panel.setFrame_display(frame, false);
    panel.setContentView(Some(&web));
    CARD.with(|c| *c.borrow_mut() = Some(Card { panel, web, id }));
    // If the page never reports itself ready or done, clean up anyway.
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(90));
        on_main(move || if CARD.with(|c| c.borrow().as_ref().is_some_and(|c| c.id == id)) { hide() });
    });
}

/// Main thread. Remove the card at once.
pub fn hide() {
    let Some(c) = CARD.with(|c| c.try_borrow_mut().ok().and_then(|mut c| c.take())) else { return };
    unsafe { c.web.configuration().userContentController().removeAllScriptMessageHandlers() };
    c.panel.orderOut(None);
    // Let the web view finish the message it may be delivering before it goes away.
    let web: &AnyObject = &c.web;
    let _: () = unsafe { msg_send![web, performSelector: sel!(description), withObject: None::<&AnyObject>, afterDelay: 0.5f64] };
}

/// The page reports its height once laid out; only then is it placed and shown.
fn place(h: f64) {
    CARD.with(|c| if let Some(c) = c.borrow().as_ref() {
        let (dock, v) = bar::anchor();
        let mid = v.origin.y + v.size.height / 2.0 - h / 2.0;
        let (x, y) = match dock.as_str() {
            "left" => (v.origin.x + 32.0, mid),
            "right" => (v.origin.x + v.size.width - W - 32.0, mid),
            _ => (v.origin.x + (v.size.width - W) / 2.0, v.origin.y + 22.0),
        };
        c.panel.setFrame_display(NSRect::new(NSPoint::new(x.round(), y.round()), NSSize::new(W, h)), true);
        c.panel.orderFrontRegardless();
    });
}

/// Everything a card may ask for. The page only ever sends these words.
fn act(m: &str) {
    let (verb, arg) = m.split_once(':').unwrap_or((m, ""));
    match verb {
        "size" => if let Ok(h) = arg.parse::<f64>() { place(h.clamp(60.0, 600.0)) },
        "close" => hide(),
        "copy" => native::copy(&TEXT.take()), // the page says "Copied", then closes itself
        "go" => { hide(); open_main(arg); }
        "star" => { hide(); app().update(|s| s.starred = true); native::open_url(crate::REPO); }
        "link" => { hide(); crate::open_link(arg.into()); }
        "note" => { hide(); app().send(Msg::Note); }
        "dictate" => { hide(); app().send(Msg::HandsFree); }
        "calendar" => { hide(); connect_calendar(); }
        "mute" => { hide(); app().update(|s| s.suggestions = false); bar::show(View::Message("Tips are off. Turn them on in Settings".into())); }
        _ => {}
    }
}

/// Ask macOS for calendar access, or send the user to the switch if they said no before.
pub fn connect_calendar() {
    if calendar::status() == 2 { native::open_url("x-apple.systempreferences:com.apple.preference.security?Privacy_Calendars"); return; }
    calendar::ask(|ok| {
        app().update(|s| { s.calendar = ok; s.calendar_asked = true; });
        bar::show(View::Message(if ok { "Calendar connected" } else { "Calendar access is off" }.into()));
        std::thread::spawn(tips::refresh_calendar);
    });
}
