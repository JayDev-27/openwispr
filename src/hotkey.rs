//! Global push-to-talk key, read with a CGEventTap on its own thread.
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicPtr, AtomicU64, Ordering};
use crate::session::Msg;
use std::sync::mpsc::Sender;
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Key { Down, Up, Escape, Other }

type Cb = unsafe extern "C" fn(*mut c_void, u32, *mut c_void, *mut c_void) -> *mut c_void;
extern "C" {
    fn CGEventTapCreate(tap: u32, place: u32, opts: u32, mask: u64, cb: Cb, info: *mut c_void) -> *mut c_void;
    fn CGEventTapEnable(tap: *mut c_void, on: bool);
    fn CGEventGetFlags(e: *mut c_void) -> u64;
    fn CGEventGetIntegerValueField(e: *mut c_void, f: u32) -> i64;
    fn CFMachPortCreateRunLoopSource(a: *const c_void, p: *mut c_void, o: isize) -> *mut c_void;
    fn CFRunLoopGetCurrent() -> *mut c_void;
    fn CFRunLoopAddSource(rl: *mut c_void, s: *mut c_void, mode: *const c_void);
    fn CFRunLoopRun();
    static kCFRunLoopCommonModes: *const c_void;
}

const SHIFT: u64 = 1 << 17;
const CTRL: u64 = 1 << 18;
const OPT: u64 = 1 << 19;
const CMD: u64 = 1 << 20;

/// id, label parts, key code, device-specific flag
pub static KEYS: &[(&str, &str, &str, i64, u64)] = &[
    ("right_option", "⌥", "Opt →", 61, 0x40),
    ("left_option", "⌥", "← Opt", 58, 0x20),
    ("right_command", "⌘", "Cmd →", 54, 0x10),
    ("right_control", "⌃", "Ctrl →", 62, 0x2000),
    ("fn", "fn", "Globe", 63, 0x80_0000),
];
pub fn label(id: &str) -> (&'static str, &'static str) {
    KEYS.iter().find(|k| k.0 == id).map(|k| (k.1, k.2)).unwrap_or(("⌥", "Opt →"))
}

static CODE: AtomicI64 = AtomicI64::new(61);
static FLAG: AtomicU64 = AtomicU64::new(0x40);
static HELD: AtomicBool = AtomicBool::new(false);
/// True while recording, so Escape cancels instead of reaching the app.
pub static CAPTURE_ESC: AtomicBool = AtomicBool::new(false);
pub static NOTE_KEY: AtomicBool = AtomicBool::new(true);
pub static ACTIVE: AtomicBool = AtomicBool::new(false);
static TAP: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
static TX: OnceLock<Sender<Msg>> = OnceLock::new();

pub fn set_key(id: &str) {
    if let Some(k) = KEYS.iter().find(|k| k.0 == id) {
        CODE.store(k.3, Ordering::Relaxed);
        FLAG.store(k.4, Ordering::Relaxed);
        HELD.store(false, Ordering::Relaxed);
    }
}

unsafe extern "C" fn callback(_: *mut c_void, ty: u32, e: *mut c_void, _: *mut c_void) -> *mut c_void {
    let send = |k| { if let Some(t) = TX.get() { let _ = t.send(Msg::Key(k)); } };
    match ty {
        // macOS switches slow taps off; switch it straight back on.
        0xFFFF_FFFE | 0xFFFF_FFFF => CGEventTapEnable(TAP.load(Ordering::Relaxed), true),
        12 => {
            let code = CGEventGetIntegerValueField(e, 9);
            if code == CODE.load(Ordering::Relaxed) {
                let down = CGEventGetFlags(e) & FLAG.load(Ordering::Relaxed) != 0;
                if HELD.swap(down, Ordering::Relaxed) != down { send(if down { Key::Down } else { Key::Up }); }
            } else if HELD.load(Ordering::Relaxed) { send(Key::Other); }
        }
        10 => {
            let code = CGEventGetIntegerValueField(e, 9);
            if code == 53 && CAPTURE_ESC.load(Ordering::Relaxed) { send(Key::Escape); return std::ptr::null_mut(); }
            if HELD.load(Ordering::Relaxed) { send(Key::Other); }
            let msg = match (code, CGEventGetFlags(e) & (SHIFT | CTRL | OPT | CMD)) {
                (46, OPT) if NOTE_KEY.load(Ordering::Relaxed) => Msg::Note,
                (9, m) if m == (CTRL | CMD) => Msg::PasteLast,
                _ => return e,
            };
            // Field 8 is set while a key auto-repeats; act once but still swallow the rest.
            if CGEventGetIntegerValueField(e, 8) == 0 { if let Some(t) = TX.get() { let _ = t.send(msg); } }
            return std::ptr::null_mut();
        }
        _ => {}
    }
    e
}

/// Waits until Accessibility is granted, then listens for good.
pub fn start(tx: Sender<Msg>) {
    let _ = TX.set(tx);
    let _ = std::thread::Builder::new().name("hotkey".into()).spawn(|| unsafe {
        loop {
            if crate::native::accessibility() {
                let tap = CGEventTapCreate(1, 0, 0, (1 << 12) | (1 << 10), callback, std::ptr::null_mut());
                if !tap.is_null() {
                    TAP.store(tap, Ordering::Relaxed);
                    let src = CFMachPortCreateRunLoopSource(std::ptr::null(), tap, 0);
                    CFRunLoopAddSource(CFRunLoopGetCurrent(), src, kCFRunLoopCommonModes);
                    CGEventTapEnable(tap, true);
                    ACTIVE.store(true, Ordering::Relaxed);
                    CFRunLoopRun();
                }
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    });
}
