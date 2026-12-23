//! The Flow Bar: a native, never-focused panel that can be dragged to three docks.
use crate::session::{on_main, Msg};
use crate::{app, card, hotkey};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, define_class, msg_send, sel, AnyThread, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::*;
use objc2_foundation::*;
use std::cell::RefCell;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub enum View { Idle, Hover, Hold, HandsFree, Note(Instant), Busy, Message(String) }

struct Bar {
    panel: Retained<Panel>, view: Retained<BarView>, overlay: Retained<Panel>, zones: Retained<ZoneView>,
    state: View, since: Instant, size: (f64, f64), levels: [f32; 13], phase: f64,
    timer: Option<Retained<NSTimer>>, down: Option<NSPoint>, dragging: bool, target: &'static str, hot: u8,
}
thread_local! { static BAR: RefCell<Option<Bar>> = const { RefCell::new(None) }; }
fn with<R>(f: impl FnOnce(&mut Bar) -> R) -> Option<R> { BAR.with(|b| b.try_borrow_mut().ok()?.as_mut().map(f)) }

fn r(x: f64, y: f64, w: f64, h: f64) -> NSRect { NSRect::new(NSPoint::new(x, y), NSSize::new(w, h)) }
fn grey(w: f64, a: f64) -> Retained<NSColor> { NSColor::colorWithSRGBRed_green_blue_alpha(w, w, w, a) }
fn pill(b: NSRect, fill: &NSColor, stroke: Option<&NSColor>) {
    let rad = b.size.width.min(b.size.height) / 2.0;
    let p = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(b, rad, rad);
    fill.setFill();
    p.fill();
    if let Some(s) = stroke {
        let i = r(b.origin.x + 0.5, b.origin.y + 0.5, b.size.width - 1.0, b.size.height - 1.0);
        let p = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(i, rad - 0.5, rad - 0.5);
        p.setLineWidth(1.0);
        s.setStroke();
        p.stroke();
    }
}
fn lines(pts: &[&[(f64, f64)]], width: f64, c: &NSColor) {
    let p = NSBezierPath::bezierPath();
    p.setLineWidth(width);
    p.setLineCapStyle(NSLineCapStyle::Round);
    p.setLineJoinStyle(NSLineJoinStyle::Round);
    for l in pts {
        for (i, (x, y)) in l.iter().enumerate() {
            if i == 0 { p.moveToPoint(NSPoint::new(*x, *y)) } else { p.lineToPoint(NSPoint::new(*x, *y)) }
        }
    }
    c.setStroke();
    p.stroke();
}
/// The Open Wispr mark: five bars that step into a W. Same shapes as icons/logo.svg.
fn logo(cx: f64, cy: f64, w: f64, c: &NSColor) {
    let k = w / 564.0;
    for (x, y, bw, h) in [(0.0, 0.0, 92.0, 300.0), (118.0, 165.0, 92.0, 270.0), (236.0, 70.0, 92.0, 230.0), (354.0, 165.0, 92.0, 270.0), (472.0, 0.0, 92.0, 300.0)] {
        pill(r(cx + (x - 282.0) * k, cy + (y - 217.5) * k, bw * k, h * k), c, None);
    }
}
fn mic(cx: f64, cy: f64, c: &NSColor) {
    pill(r(cx - 2.6, cy - 7.6, 5.2, 9.6), c, None);
    let p = NSBezierPath::bezierPath();
    p.setLineWidth(1.5);
    p.setLineCapStyle(NSLineCapStyle::Round);
    p.appendBezierPathWithArcWithCenter_radius_startAngle_endAngle(NSPoint::new(cx, cy - 0.6), 5.1, 0.0, 180.0);
    p.moveToPoint(NSPoint::new(cx, cy + 4.6));
    p.lineToPoint(NSPoint::new(cx, cy + 7.2));
    c.setStroke();
    p.stroke();
}

/// Figtree, the interface typeface, at a given weight; the system font if it can't be read.
fn font(size: f64, weight: f64) -> Retained<NSFont> {
    extern "C" { fn CTFontManagerCreateFontDescriptorFromData(d: *const NSData) -> *mut NSFontDescriptor; }
    thread_local! { static D: Option<Retained<NSFontDescriptor>> = {
        let d = NSData::with_bytes(include_bytes!("../ui/fonts/figtree-latin-wght-normal.woff2"));
        unsafe { Retained::from_raw(CTFontManagerCreateFontDescriptorFromData(&*d)) }
    }; }
    D.with(|d| -> Option<Retained<NSFont>> { unsafe {
        let d = d.as_ref()?;
        let axis = NSNumber::new_u32(u32::from_be_bytes(*b"wght"));
        let var: Retained<AnyObject> = msg_send![class!(NSDictionary), dictionaryWithObject: &*NSNumber::new_f64(weight), forKey: &*axis];
        let attrs: Retained<AnyObject> = msg_send![class!(NSDictionary), dictionaryWithObject: &*var, forKey: &*NSString::from_str("NSCTFontVariationAttribute")];
        let d: Retained<NSFontDescriptor> = msg_send![&**d, fontDescriptorByAddingAttributes: &*attrs];
        msg_send![class!(NSFont), fontWithDescriptor: &*d, size: size]
    } }).unwrap_or_else(|| NSFont::systemFontOfSize_weight(size, if weight > 600.0 { 0.4 } else { 0.0 }))
}
fn label(s: &str, size: f64, weight: f64) -> Retained<NSMutableAttributedString> {
    let a = NSMutableAttributedString::initWithString(NSMutableAttributedString::alloc(), &NSString::from_str(s));
    let all = NSRange::new(0, a.length());
    unsafe {
        a.addAttribute_value_range(NSFontAttributeName, &font(size, weight), all);
        a.addAttribute_value_range(NSForegroundColorAttributeName, &grey(1.0, 1.0), all);
    }
    a
}
fn put(a: &NSAttributedString, cx: f64, cy: f64) {
    let s = a.size();
    a.drawAtPoint(NSPoint::new(cx - s.width / 2.0, cy - s.height / 2.0));
}
/// What the hovered button does: 0 mic, 1 Notetaker, 2 more.
fn tooltip(hot: u8) -> Retained<NSMutableAttributedString> {
    let s = app().settings.read();
    let (sym, key) = hotkey::label(&s.hotkey);
    let (what, key) = match hot {
        0 => (format!("Dictate {sym} "), key),
        1 => ("Start Notetaker ".into(), if s.note_shortcut { "Opt+M" } else { "" }),
        _ => ("More options".into(), ""),
    };
    let a = label(&what, 14.0, 420.0);
    a.appendAttributedString(&label(key, 14.0, 700.0));
    a
}
fn tip_width(hot: u8) -> f64 { tooltip(hot).size().width.ceil() + 32.0 }
const CREATOR: &str = "Dictating with Open Wispr";
fn creator() -> bool { app().settings.read().creator_mode }

/// Free for a card to appear above it.
pub fn resting() -> bool { with(|b| matches!(b.state, View::Idle | View::Hover | View::Message(_)) && !b.dragging) == Some(true) }
/// Dock side and the usable screen area, for placing a card next to the bar.
pub fn anchor() -> (String, NSRect) { (dock(), screen().1) }

fn dock() -> String { app().settings.read().bar_position.clone() }
fn mouse() -> NSPoint { NSEvent::mouseLocation() }
fn inside(p: NSPoint, b: NSRect) -> bool { p.x >= b.origin.x && p.x < b.origin.x + b.size.width && p.y >= b.origin.y && p.y < b.origin.y + b.size.height }
/// (full frame, frame without menu bar and Dock) of the screen under the pointer.
fn screen() -> (NSRect, NSRect) {
    let mtm = MainThreadMarker::new().unwrap();
    let all = NSScreen::screens(mtm);
    let m = mouse();
    let s = all.iter().find(|s| inside(m, s.frame())).or_else(|| NSScreen::mainScreen(mtm));
    s.map(|s| (s.frame(), s.visibleFrame())).unwrap_or((r(0., 0., 1440., 900.), r(0., 0., 1440., 875.)))
}

const PAD: f64 = 4.0;
/// How long the active pill is. It runs up and down when docked at a side.
fn length(v: &View) -> f64 { if matches!(v, View::HandsFree | View::Note(_)) { 103.0 } else { 73.0 } }
/// The creator label is showing next to the pill.
fn labelled(v: &View) -> bool { matches!(v, View::Hold | View::HandsFree) && creator() }
/// Size of the pill (or button cluster) for a state.
fn want(v: &View, side: bool) -> (f64, f64) {
    match v {
        View::Idle => if side { (8.0, 40.0) } else { (40.0, 8.0) },
        View::Hover => {
            let w = tip_width(0).max(tip_width(1));
            // A card already says enough, so the tooltip makes room for it.
            if side { (29.0 + 6.0 + w, 106.0) } else if card::visible() { (164.0, 29.0) } else { (w.max(164.0), 33.0 + 4.0 + 29.0) }
        }
        View::Hold | View::HandsFree if creator() => {
            let w = label(CREATOR, 12.0, 500.0).size().width.ceil() + 26.0;
            if side { (30.0 + 6.0 + w, length(v)) } else { (w, 62.0) }
        }
        View::Hold | View::Busy | View::HandsFree | View::Note(_) => if side { (30.0, length(v)) } else { (length(v), 30.0) },
        View::Message(m) => (label(m, 13.0, 500.0).size().width.ceil() + 32.0, 32.0),
    }
}
/// The recording pill inside the view. The creator label sits above it, or beside it at a side.
fn core(v: &View, w: f64, h: f64, pos: &str) -> NSRect {
    if !labelled(v) { return r(PAD, PAD, w - 2.0 * PAD, h - 2.0 * PAD); }
    let n = length(v);
    match pos {
        "left" => r(PAD, PAD, 30.0, n),
        "right" => r(w - PAD - 30.0, PAD, 30.0, n),
        _ => r((w - n) / 2.0, h - PAD - 30.0, n, 30.0),
    }
}
/// Hover buttons in view coordinates: (tooltip, mic, note, more). Note and more share one pill.
fn cluster(w: f64, h: f64, pos: &str, hot: u8) -> (NSRect, [NSRect; 3]) {
    let (iw, ih) = (w - 2.0 * PAD, h - 2.0 * PAD);
    match pos {
        "left" | "right" => {
            let x = if pos == "left" { PAD } else { PAD + iw - 29.0 };
            let tw = tip_width(hot);
            let ty = PAD + [8.0, 50.0, 77.0][hot as usize];
            (r(if pos == "left" { x + 35.0 } else { x - 6.0 - tw }, ty.min(h - PAD - 33.0), tw, 33.0), [r(x, PAD, 29.0, 49.0), r(x, PAD + 52.0, 29.0, 29.0), r(x, PAD + 81.0, 29.0, 25.0)])
        }
        _ => {
            let (tw, y) = (tip_width(hot), PAD + ih - 29.0);
            (r((w - tw) / 2.0, PAD, tw, 33.0), [r(w / 2.0 - 24.5, y, 49.0, 29.0), r(w / 2.0 + 27.5, y, 29.0, 29.0), r(w / 2.0 + 56.5, y, 25.0, 29.0)])
        }
    }
}

fn place() {
    let Some((panel, view, size, side_msg, shown, dragging)) = with(|b| {
        (b.panel.clone(), b.view.clone(), b.size, matches!(b.state, View::Hover), !matches!(b.state, View::Idle) || app().settings.read().show_bar, b.dragging)
    }) else { return };
    if dragging {
        let m = mouse();
        panel.setFrame_display(r(m.x - 18.0, m.y - 18.0, 36.0, 36.0), false);
        view.setNeedsDisplay(true);
        card::hide();
        return;
    }
    if !shown { panel.orderOut(None); return; }
    let (_, v) = screen();
    let (w, h) = (size.0 + 2.0 * PAD, size.1 + 2.0 * PAD);
    let (x, y) = match dock().as_str() {
        // Keep the mic button on the spot where the idle pill was.
        "left" => (v.origin.x + 2.0, v.origin.y + v.size.height / 2.0 - if side_msg { h - PAD - 24.5 } else { h / 2.0 }),
        "right" => (v.origin.x + v.size.width - w - 2.0, v.origin.y + v.size.height / 2.0 - if side_msg { h - PAD - 24.5 } else { h / 2.0 }),
        _ => (v.origin.x + (v.size.width - w) / 2.0, v.origin.y + 2.0),
    };
    let f = r(x.round(), y.round(), w, h);
    if panel.frame() != f { panel.setFrame_display(f, false); }
    view.setNeedsDisplay(true);
    if !panel.isVisible() { panel.orderFrontRegardless(); }
}

fn set(v: View) {
    if !matches!(v, View::Idle | View::Hover | View::Message(_)) { card::hide(); }
    let idle = matches!(v, View::Idle);
    let side = dock() != "bottom";
    let goal = want(&v, side);
    let Some(view) = with(|b| {
        if !matches!(v, View::Hold | View::HandsFree) || !matches!(b.state, View::Hold | View::HandsFree) { b.levels = [0.0; 13]; }
        // Clusters and text appear at full size; plain pills grow and shrink smoothly.
        if matches!(v, View::Hover | View::Message(_)) || matches!(b.state, View::Hover | View::Message(_)) || labelled(&v) || labelled(&b.state) { b.size = goal; }
        b.hot = 0;
        b.state = v;
        b.since = Instant::now();
        if let Some(t) = b.timer.take() { t.invalidate(); }
        b.view.clone()
    }) else { return };
    let settled = with(|b| b.size == goal).unwrap_or(true);
    if !(idle && settled) {
        let t = unsafe { NSTimer::timerWithTimeInterval_target_selector_userInfo_repeats(1.0 / 60.0, &view, sel!(tick:), None, true) };
        unsafe { NSRunLoop::mainRunLoop().addTimer_forMode(&t, NSRunLoopCommonModes) };
        with(|b| b.timer = Some(t));
    }
    place();
}

/// Callable from any thread.
pub fn show(v: View) { on_main(move || set(v)); }
pub fn refresh() { on_main(|| { if with(|b| matches!(b.state, View::Idle)) == Some(true) { set(View::Idle) } else { place() } }); }

fn tick() {
    let side = dock() != "bottom";
    let Some((next, moved, hover)) = with(|b| {
        let goal = want(&b.state, side);
        let old = b.size;
        let ease = |a: f64, g: f64| if (a - g).abs() < 0.6 { g } else { a + (g - a) * 0.34 };
        b.size = (ease(b.size.0, goal.0), ease(b.size.1, goal.1));
        b.phase += 0.11;
        let l = f32::from_bits(app().level.load(Ordering::Relaxed));
        for (i, v) in b.levels.iter_mut().enumerate() {
            let shape = 1.0 - ((i as f32 - 6.0).abs() / 6.0).powi(2) * 0.55;
            let sway = 0.62 + 0.38 * ((b.phase * 1.9 + i as f64 * 1.35).sin() as f32);
            let g = l * shape * sway;
            *v += (g - *v) * if g > *v { 0.45 } else { 0.18 };
        }
        let expired = match &b.state { View::Message(_) => b.since.elapsed() > Duration::from_millis(2600), _ => false };
        let still = matches!(b.state, View::Idle) && b.size == goal;
        if still { if let Some(t) = b.timer.take() { t.invalidate(); } }
        (if expired { Some(View::Idle) } else { None }, old != b.size, (matches!(b.state, View::Hover) && b.down.is_none()).then(|| b.panel.clone()))
    }) else { return };
    if let Some(p) = hover {
        let (m, f) = (mouse(), p.frame());
        if !inside(m, f) { set(View::Idle); return; }
        let (_, q) = cluster(f.size.width, f.size.height, &dock(), 0);
        let at = NSPoint::new(m.x - f.origin.x, f.size.height - (m.y - f.origin.y));
        if let Some(i) = q.iter().position(|q| inside(at, *q)) { with(|b| b.hot = i as u8); }
    }
    if let Some(v) = next { set(v); return; }
    if moved { place(); } else if let Some(v) = with(|b| (!matches!(b.state, View::Hover)).then(|| b.view.clone())).flatten() { v.setNeedsDisplay(true); }
}

fn draw(b: &Bar, w: f64, h: f64) {
    let (white, black, edge) = (grey(1.0, 1.0), grey(0.0, 1.0), grey(1.0, 0.2));
    if b.dragging {
        pill(r(3.0, 3.0, 30.0, 30.0), &black, Some(&edge));
        logo(18.0, 18.0, 15.0, &white);
        return;
    }
    let pos = dock();
    let side = pos != "bottom";
    let body = core(&b.state, w, h, &pos);
    let (cx, cy) = (body.origin.x + body.size.width / 2.0, body.origin.y + body.size.height / 2.0);
    // A point this far along the pill from its middle, and whether the pill has grown enough for its buttons.
    let at = |d: f64| if side { (cx, cy + d) } else { (cx + d, cy) };
    let long = body.size.width.max(body.size.height);
    if labelled(&b.state) {
        let t = match pos.as_str() {
            "left" => r(PAD + 36.0, cy - 13.0, w - 2.0 * PAD - 36.0, 26.0),
            "right" => r(PAD, cy - 13.0, w - 2.0 * PAD - 36.0, 26.0),
            _ => r(PAD, PAD, w - 2.0 * PAD, 26.0),
        };
        pill(t, &black, Some(&edge));
        put(&label(CREATOR, 12.0, 500.0), t.origin.x + t.size.width / 2.0, t.origin.y + 13.0);
    }
    let wave = |n: usize| {
        let from = (13 - n) / 2;
        for i in 0..n {
            let l = 2.0 + b.levels[from + i] as f64 * 16.0;
            let (x, y) = at((i as f64 - (n as f64 - 1.0) / 2.0) * 3.6);
            pill(if side { r(x - l / 2.0, y - 1.0, l, 2.0) } else { r(x - 1.0, y - l / 2.0, 2.0, l) }, &white, None);
        }
    };
    match &b.state {
        View::Idle => {
            let near = (body.size.width.min(body.size.height) - 8.0).max(0.0) / 22.0;
            pill(body, &grey(0.0, 0.45 + 0.55 * near), Some(&grey(1.0, 0.55 - 0.35 * near.min(1.0))));
        }
        View::Hover => {
            let (tip, q) = cluster(w, h, &pos, b.hot);
            if h > 60.0 {
                pill(tip, &black, Some(&edge));
                put(&tooltip(b.hot), tip.origin.x + tip.size.width / 2.0, tip.origin.y + tip.size.height / 2.0);
            }
            let p = b.panel.frame();
            let mp = NSPoint::new(mouse().x - p.origin.x, h - (mouse().y - p.origin.y));
            let mid = |q: NSRect| (q.origin.x + q.size.width / 2.0, q.origin.y + q.size.height / 2.0);
            pill(q[0], &grey(if inside(mp, q[0]) { 0.17 } else { 0.0 }, 1.0), Some(&edge));
            let (x, y) = mid(q[0]);
            mic(x, y, &white);
            // Notetaker and its menu.
            let both = r(q[1].origin.x, q[1].origin.y, q[2].origin.x + q[2].size.width - q[1].origin.x, q[2].origin.y + q[2].size.height - q[1].origin.y);
            pill(both, &grey(0.09, 1.0), Some(&edge));
            pill(q[1], &grey(if b.hot == 1 { 0.24 } else { 0.0 }, 1.0), Some(&edge));
            let (x, y) = mid(q[1]);
            pill(r(x - 7.0, y - 7.0, 14.0, 14.0), &grey(0.0, 0.0), Some(&white));
            pill(r(x - 3.8, y - 3.8, 7.6, 7.6), &white, None);
            let (x, y) = mid(q[2]);
            let (x, y) = if pos == "bottom" { (x - 1.0, y) } else { (x, y - 1.0) };
            lines(&[&[(x - 4.0, y + 2.0), (x, y - 2.0), (x + 4.0, y + 2.0)]], 1.5, &grey(1.0, if b.hot == 2 { 1.0 } else { 0.6 }));
        }
        View::Hold => { pill(body, &black, Some(&edge)); wave(13); }
        View::HandsFree => {
            pill(body, &black, Some(&edge));
            if long < 90.0 { return; }
            let (x, y) = at(15.0 - long / 2.0);
            pill(r(x - 9.5, y - 9.5, 19.0, 19.0), &grey(0.36, 1.0), None);
            lines(&[&[(x - 3.0, y - 3.0), (x + 3.0, y + 3.0)], &[(x + 3.0, y - 3.0), (x - 3.0, y + 3.0)]], 1.6, &white);
            let (x, y) = at(long / 2.0 - 15.0);
            pill(r(x - 9.5, y - 9.5, 19.0, 19.0), &white, None);
            lines(&[&[(x - 3.8, y + 0.3), (x - 1.0, y + 3.0), (x + 4.0, y - 2.8)]], 1.7, &black);
            wave(11);
        }
        View::Note(t) => {
            pill(body, &black, Some(&edge));
            if long < 90.0 { return; }
            let red = NSColor::colorWithSRGBRed_green_blue_alpha(0.98, 0.33, 0.3, 0.6 + 0.4 * (b.phase * 0.6).sin().abs());
            let (x, y) = at(17.0 - long / 2.0);
            pill(r(x - 4.0, y - 4.0, 8.0, 8.0), &red, None);
            let s = t.elapsed().as_secs();
            let time = format!("{}:{:02}", s / 60, s % 60);
            let mut text = label(&time, 13.0, 600.0);
            // Upright digits have to fit across the narrow pill.
            let wide = text.size().width;
            if side && wide > 24.0 { text = label(&time, 13.0 * 24.0 / wide, 600.0); }
            let (x, y) = at(-1.0);
            put(&text, x, y);
            let (x, y) = at(long / 2.0 - 15.0);
            pill(r(x - 9.5, y - 9.5, 19.0, 19.0), &white, None);
            black.setFill();
            NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(r(x - 3.2, y - 3.2, 6.4, 6.4), 1.4, 1.4).fill();
        }
        View::Busy => {
            pill(body, &black, Some(&edge));
            for i in 0..9 {
                let a = 0.28 + 0.72 * (0.5 + 0.5 * (b.phase * 1.6 - i as f64 * 0.65).sin()).powi(3);
                let (x, y) = at((i as f64 - 4.0) * 5.0);
                pill(r(x - 1.25, y - 1.25, 2.5, 2.5), &grey(1.0, a), None);
            }
        }
        View::Message(m) => { pill(body, &black, Some(&edge)); put(&label(m, 13.0, 500.0), cx, cy); }
    }
}

/// Drop targets, in screen coordinates.
fn drop_zones() -> [(&'static str, NSRect); 3] {
    let (f, v) = screen();
    let mid = f.origin.y + f.size.height * 0.48 - 61.5;
    [("left", r(v.origin.x + 10.0, mid, 85.0, 123.0)), ("right", r(v.origin.x + v.size.width - 95.0, mid, 85.0, 123.0)), ("bottom", r(f.origin.x + f.size.width / 2.0 - 66.5, v.origin.y + 3.0, 133.0, 92.0))]
}
fn nearest(p: NSPoint) -> &'static str {
    let d = |b: NSRect| (p.x - b.origin.x - b.size.width / 2.0).hypot(p.y - b.origin.y - b.size.height / 2.0);
    drop_zones().into_iter().min_by(|a, b| d(a.1).total_cmp(&d(b.1))).unwrap().0
}

fn press() { let m = mouse(); with(|b| b.down = Some(m)); }
fn drag() {
    let m = mouse();
    let Some((begin, dragging)) = with(|b| {
        let far = b.down.is_some_and(|d| (d.x - m.x).hypot(d.y - m.y) > 4.0);
        let begin = far && !b.dragging && matches!(b.state, View::Idle | View::Hover);
        if begin { b.dragging = true; }
        (begin, b.dragging)
    }) else { return };
    if !dragging { return; }
    let (f, _) = screen();
    let Some((overlay, zones)) = with(|b| (b.overlay.clone(), b.zones.clone())) else { return };
    if overlay.frame() != f { overlay.setFrame_display(f, false); }
    if begin { overlay.orderFrontRegardless(); with(|b| b.panel.clone()).unwrap().orderFrontRegardless(); }
    let t = nearest(m);
    with(|b| b.target = t);
    zones.setNeedsDisplay(true);
    place();
}
fn release() {
    let Some((was_drag, target, overlay, state, frame)) = with(|b| {
        let d = std::mem::take(&mut b.dragging);
        b.down = None;
        (d, b.target, b.overlay.clone(), b.state.clone(), b.panel.frame())
    }) else { return };
    if was_drag {
        overlay.orderOut(None);
        app().update(|s| s.bar_position = target.into());
        with(|b| b.size = want(&View::Idle, target != "bottom"));
        set(View::Idle);
        return;
    }
    let m = mouse();
    let (w, h) = (frame.size.width, frame.size.height);
    let p = NSPoint::new(m.x - frame.origin.x, h - (m.y - frame.origin.y));
    match state {
        View::Hover => {
            let (_, q) = cluster(w, h, &dock(), 0);
            if inside(p, q[0]) { app().send(Msg::HandsFree) } else if inside(p, q[1]) { app().send(Msg::Note) } else if inside(p, q[2]) { more() }
        }
        View::HandsFree | View::Note(_) => {
            let c = core(&state, w, h, &dock());
            if !inside(p, r(c.origin.x - PAD, c.origin.y - PAD, c.size.width + 2.0 * PAD, c.size.height + 2.0 * PAD)) { return; }
            let (d, long) = if dock() == "bottom" { (p.x - c.origin.x, c.size.width) } else { (p.y - c.origin.y, c.size.height) };
            if d > long - 30.0 { app().send(Msg::Finish) } else if d < 30.0 && matches!(state, View::HandsFree) { app().send(Msg::Cancel) }
        }
        View::Idle => set(View::Hover),
        _ => {}
    }
}

/// The menu behind the small arrow.
fn more() {
    let Some((view, frame)) = with(|b| (b.view.clone(), b.panel.frame())) else { return };
    let mtm = MainThreadMarker::new().unwrap();
    let menu = NSMenu::new(mtm);
    let cal = if app().settings.read().calendar { "See upcoming meetings" } else { "Connect your calendar" };
    for (tag, t) in [(0, "Start Notetaker"), (1, "Open notes"), (2, "Paste last transcript"), (3, cal), (-1, ""), (4, "Settings…")] {
        if tag < 0 { menu.addItem(&NSMenuItem::separatorItem(mtm)); continue; }
        let i = unsafe { menu.addItemWithTitle_action_keyEquivalent(&NSString::from_str(t), Some(sel!(menuPicked:)), &NSString::new()) };
        i.setTag(tag);
        unsafe { i.setTarget(Some(&view)) };
    }
    let (_, q) = cluster(frame.size.width, frame.size.height, &dock(), 0);
    let at = NSPoint::new(q[2].origin.x, q[2].origin.y - menu.size().height - 6.0);
    menu.popUpMenuPositioningItem_atLocation_inView(None, at, Some(&view));
}

define_class!(
    #[unsafe(super(NSPanel))]
    #[thread_kind = MainThreadOnly]
    #[name = "OpenWisprPanel"]
    pub struct Panel;
    impl Panel {
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_key(&self) -> bool { false }
        #[unsafe(method(canBecomeMainWindow))]
        fn can_main(&self) -> bool { false }
    }
);
define_class!(
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "OpenWisprBarView"]
    struct BarView;
    impl BarView {
        #[unsafe(method(isFlipped))]
        fn flipped(&self) -> bool { true }
        #[unsafe(method(acceptsFirstMouse:))]
        fn first_mouse(&self, _e: Option<&NSEvent>) -> bool { true }
        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _r: NSRect) {
            let b = self.bounds().size;
            BAR.with(|x| if let Ok(x) = x.try_borrow() { if let Some(x) = x.as_ref() { draw(x, b.width, b.height) } });
        }
        #[unsafe(method(mouseEntered:))]
        fn entered(&self, _e: &NSEvent) { if with(|b| matches!(b.state, View::Idle) && !b.dragging) == Some(true) { set(View::Hover) } }
        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, _e: &NSEvent) { press() }
        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, _e: &NSEvent) { drag() }
        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, _e: &NSEvent) { release() }
        #[unsafe(method(tick:))]
        fn on_tick(&self, _t: &AnyObject) { tick(); if with(|b| matches!(b.state, View::Hover)) == Some(true) { self.setNeedsDisplay(true) } }
        #[unsafe(method(menuPicked:))]
        fn menu_picked(&self, i: &NSMenuItem) {
            match i.tag() {
                0 => app().send(Msg::Note),
                1 => crate::open_main("notetaker"),
                2 => app().send(Msg::PasteLast),
                3 => if app().settings.read().calendar { crate::open_main("notetaker") } else { card::show("calendar", serde_json::json!({})) },
                _ => crate::open_main("settings/general"),
            }
        }
        #[unsafe(method(screensChanged:))]
        fn screens(&self, _n: &AnyObject) { place() }
    }
);
define_class!(
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "OpenWisprZoneView"]
    struct ZoneView;
    impl ZoneView {
        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _r: NSRect) {
            grey(0.06, 0.62).setFill();
            NSBezierPath::fillRect(self.bounds());
            let o = self.window().map(|w| w.frame().origin).unwrap_or(NSPoint::new(0.0, 0.0));
            let t = with(|b| b.target).unwrap_or("bottom");
            for (n, z) in drop_zones() {
                pill(r(z.origin.x - o.x, z.origin.y - o.y, z.size.width, z.size.height), &grey(if n == t { 0.83 } else { 0.42 }, 1.0), None);
            }
        }
    }
);

pub fn panel(mtm: MainThreadMarker, level: isize, clicks: bool) -> Retained<Panel> {
    let style = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel;
    let p: Retained<Panel> = unsafe { msg_send![Panel::alloc(mtm), initWithContentRect: r(0.0, 0.0, 48.0, 16.0), styleMask: style, backing: NSBackingStoreType::Buffered, defer: false] };
    unsafe { p.setReleasedWhenClosed(false) };
    p.setOpaque(false);
    p.setBackgroundColor(Some(&NSColor::clearColor()));
    p.setHasShadow(false);
    p.setHidesOnDeactivate(false);
    p.setLevel(level);
    p.setIgnoresMouseEvents(!clicks);
    p.setAnimationBehavior(NSWindowAnimationBehavior::None);
    p.setCollectionBehavior(NSWindowCollectionBehavior::CanJoinAllSpaces | NSWindowCollectionBehavior::Stationary | NSWindowCollectionBehavior::FullScreenAuxiliary | NSWindowCollectionBehavior::IgnoresCycle);
    p
}

/// Main thread, once.
pub fn create() {
    let mtm = MainThreadMarker::new().expect("main thread");
    let (p, o) = (panel(mtm, 26, true), panel(mtm, 25, false));
    let z = r(0.0, 0.0, 48.0, 16.0);
    let view: Retained<BarView> = unsafe { msg_send![BarView::alloc(mtm), initWithFrame: z] };
    let zones: Retained<ZoneView> = unsafe { msg_send![ZoneView::alloc(mtm), initWithFrame: z] };
    let opts = NSTrackingAreaOptions::MouseEnteredAndExited | NSTrackingAreaOptions::ActiveAlways | NSTrackingAreaOptions::InVisibleRect;
    let area = unsafe { NSTrackingArea::initWithRect_options_owner_userInfo(NSTrackingArea::alloc(), z, opts, Some(&view), None) };
    view.addTrackingArea(&area);
    p.setContentView(Some(&view));
    o.setContentView(Some(&zones));
    unsafe {
        NSNotificationCenter::defaultCenter().addObserver_selector_name_object(&view, sel!(screensChanged:), Some(NSApplicationDidChangeScreenParametersNotification), None);
    }
    let bar = Bar { panel: p, view, overlay: o, zones, state: View::Idle, since: Instant::now(), size: want(&View::Idle, dock() != "bottom"), levels: [0.0; 13], phase: 0.0, timer: None, down: None, dragging: false, target: "bottom", hot: 0 };
    BAR.with(|b| *b.borrow_mut() = Some(bar));
    set(View::Idle);
}

/// Render every state to PNG files, for checking the design without touching the screen.
pub fn snapshots(dir: &std::path::Path) {
    let states = [("idle", View::Idle), ("hover-note", View::Hover), ("hover", View::Hover), ("hold", View::Hold), ("handsfree", View::HandsFree), ("note", View::Note(Instant::now() - Duration::from_secs(74))), ("long", View::Note(Instant::now() - Duration::from_secs(3754))), ("busy", View::Busy), ("creator", View::HandsFree), ("message", View::Message("Didn't catch that".into()))];
    for pos in ["bottom", "left", "right"] {
        app().settings.write().bar_position = pos.into();
        for (name, v) in &states {
            app().settings.write().creator_mode = *name == "creator";
            set(v.clone());
            with(|b| { b.size = want(v, pos != "bottom"); b.levels = [0.1, 0.25, 0.5, 0.35, 0.8, 0.95, 0.7, 1.0, 0.6, 0.75, 0.4, 0.2, 0.1]; b.phase = 2.0; if *name == "hover-note" { b.hot = 1; } });
            place();
            let view = with(|b| b.view.clone()).unwrap();
            let b = view.bounds();
            if let Some(rep) = view.bitmapImageRepForCachingDisplayInRect(b) {
                view.cacheDisplayInRect_toBitmapImageRep(b, &rep);
                let d: Option<Retained<NSData>> = unsafe { msg_send![&rep, representationUsingType: 4usize, properties: &*NSDictionary::<NSString, AnyObject>::new()] };
                if let Some(d) = d { let _ = std::fs::write(dir.join(format!("bar-{pos}-{name}.png")), d.to_vec()); }
            }
        }
    }
}
