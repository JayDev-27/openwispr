//! Small macOS services: permissions, frontmost app, paste, sounds, login item.
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2::{class, msg_send};
use objc2_foundation::NSString;
use std::ffi::{c_char, c_int, c_void};

extern "C" {
    fn AXIsProcessTrusted() -> bool;
    fn CGEventCreateKeyboardEvent(src: *const c_void, key: u16, down: bool) -> *mut c_void;
    fn CGEventSetFlags(e: *mut c_void, f: u64);
    fn CGEventPost(tap: u32, e: *mut c_void);
    fn CGEventSourceCreate(state: i32) -> *mut c_void;
    fn CFRelease(o: *const c_void);
    fn sysctlbyname(n: *const c_char, o: *mut c_void, l: *mut usize, nw: *mut c_void, nl: usize) -> c_int;
}
pub fn ram_gb() -> u64 {
    let (mut v, mut l) = (0u64, 8usize);
    unsafe { sysctlbyname(c"hw.memsize".as_ptr(), &mut v as *mut u64 as *mut c_void, &mut l, std::ptr::null_mut(), 0) };
    v >> 30
}
pub fn first_name() -> String {
    extern "C" { fn NSFullUserName() -> *mut NSString; }
    let n = unsafe { Retained::retain(NSFullUserName()) }.map(|s| s.to_string()).unwrap_or_default();
    n.split_whitespace().next().unwrap_or("there").to_string()
}

pub fn accessibility() -> bool { unsafe { AXIsProcessTrusted() } }
/// macOS ties this permission to one exact build. After an update the old entry still looks switched
/// on in System Settings but does nothing, so clear our own entry before asking again.
pub fn ask_accessibility() {
    if std::env::current_exe().is_ok_and(|p| p.to_string_lossy().contains(".app/Contents/MacOS/")) {
        let _ = std::process::Command::new("/usr/bin/tccutil").args(["reset", "Accessibility", "app.openwispr.desktop"]).output();
    }
    crate::session::on_main(|| {
        extern "C" { fn AXIsProcessTrustedWithOptions(o: *const AnyObject) -> bool; }
        unsafe {
            let yes: Retained<AnyObject> = msg_send![class!(NSNumber), numberWithBool: true];
            let o: Retained<AnyObject> = msg_send![class!(NSDictionary), dictionaryWithObject: &*yes, forKey: &*NSString::from_str("AXTrustedCheckOptionPrompt")];
            AXIsProcessTrustedWithOptions(&*o);
        }
    });
}
/// Running straight from the disk image or a quarantined copy, where macOS won't keep permissions.
pub fn not_installed() -> bool {
    std::env::current_exe().is_ok_and(|p| p.starts_with("/Volumes") || p.to_string_lossy().contains("/AppTranslocation/"))
}
/// 0 not asked, 1 restricted, 2 denied, 3 allowed
pub fn mic_status() -> isize {
    unsafe { msg_send![class!(AVCaptureDevice), authorizationStatusForMediaType: &*NSString::from_str("soun")] }
}
pub fn ask_mic(done: impl Fn() + 'static) {
    let done = block2::RcBlock::new(move |_: Bool| done());
    unsafe { let _: () = msg_send![class!(AVCaptureDevice), requestAccessForMediaType: &*NSString::from_str("soun"), completionHandler: &*done]; }
}
pub fn open_url(u: &str) {
    unsafe {
        let url: Option<Retained<AnyObject>> = msg_send![class!(NSURL), URLWithString: &*NSString::from_str(u)];
        let ws: Retained<AnyObject> = msg_send![class!(NSWorkspace), sharedWorkspace];
        if let Some(url) = url { let _: Bool = msg_send![&ws, openURL: &*url]; }
    }
}

/// A text field in another app, read through Accessibility.
pub struct Field(*const c_void);
unsafe impl Send for Field {}
impl Drop for Field { fn drop(&mut self) { unsafe { CFRelease(self.0) } } }
impl Field {
    fn get(el: *const c_void, name: &str) -> Option<*const c_void> {
        extern "C" { fn AXUIElementCopyAttributeValue(e: *const c_void, a: *const NSString, v: *mut *const c_void) -> i32; }
        let mut v = std::ptr::null();
        (unsafe { AXUIElementCopyAttributeValue(el, &*NSString::from_str(name), &mut v) } == 0 && !v.is_null()).then_some(v)
    }
    fn string(el: *const c_void, name: &str) -> Option<String> {
        let v: Retained<AnyObject> = unsafe { Retained::from_raw(Self::get(el, name)? as *mut AnyObject) }?;
        v.downcast::<NSString>().ok().map(|s| s.to_string())
    }
    /// The field with the keyboard focus, never a password field.
    pub fn focused() -> Option<Field> {
        extern "C" { fn AXUIElementCreateSystemWide() -> *const c_void; }
        let all = Field(unsafe { AXUIElementCreateSystemWide() });
        let f = Field(Self::get(all.0, "AXFocusedUIElement")?);
        (Self::string(f.0, "AXSubrole").as_deref() != Some("AXSecureTextField")).then_some(f)
    }
    pub fn text(&self) -> Option<String> { Self::string(self.0, "AXValue").filter(|t| t.len() < 60_000) }
}

/// Ask for a folder. Main thread; returns when the user has chosen.
pub fn choose_folder() -> Option<String> {
    unsafe {
        let p: Retained<AnyObject> = msg_send![class!(NSOpenPanel), openPanel];
        let _: () = msg_send![&p, setCanChooseDirectories: true];
        let _: () = msg_send![&p, setCanChooseFiles: false];
        let _: () = msg_send![&p, setMessage: &*NSString::from_str("Choose the project you're coding in")];
        let r: isize = msg_send![&p, runModal];
        if r != 1 { return None; }
        let u: Option<Retained<AnyObject>> = msg_send![&p, URL];
        let s: Option<Retained<NSString>> = msg_send![&*u?, path];
        s.map(|s| s.to_string())
    }
}

/// (bundle id, name) of the app the user is typing in.
pub fn frontmost() -> (String, String) {
    unsafe {
        let ws: Retained<AnyObject> = msg_send![class!(NSWorkspace), sharedWorkspace];
        let app: Option<Retained<AnyObject>> = msg_send![&ws, frontmostApplication];
        let Some(app) = app else { return Default::default() };
        let id: Option<Retained<NSString>> = msg_send![&app, bundleIdentifier];
        let name: Option<Retained<NSString>> = msg_send![&app, localizedName];
        (id.map(|s| s.to_string()).unwrap_or_default(), name.map(|s| s.to_string()).unwrap_or_default())
    }
}

pub fn play(name: &str) {
    unsafe {
        let s: Option<Retained<AnyObject>> = msg_send![class!(NSSound), soundNamed: &*NSString::from_str(name)];
        if let Some(s) = s {
            let _: () = msg_send![&s, setVolume: 0.25f32];
            let _: Bool = msg_send![&s, stop];
            let _: Bool = msg_send![&s, play];
        }
    }
}

pub fn set_login_item(on: bool) -> Result<(), String> {
    let Some(c) = AnyClass::get(c"SMAppService") else { return Err("Needs macOS 13 or later".into()) };
    unsafe {
        let s: Retained<AnyObject> = msg_send![c, mainAppService];
        let mut err: *mut AnyObject = std::ptr::null_mut();
        let ok: Bool = if on { msg_send![&s, registerAndReturnError: &mut err] } else { msg_send![&s, unregisterAndReturnError: &mut err] };
        if ok.as_bool() || !on { Ok(()) } else { Err("macOS refused to add the login item. Move Open Wispr to Applications and try again.".into()) }
    }
}

type Saved = Vec<Vec<(Retained<NSString>, Retained<AnyObject>)>>;
unsafe fn board() -> Retained<AnyObject> { msg_send![class!(NSPasteboard), generalPasteboard] }
unsafe fn list(a: &AnyObject) -> Vec<Retained<AnyObject>> {
    let n: usize = msg_send![a, count];
    (0..n).map(|i| msg_send![a, objectAtIndex: i]).collect()
}
unsafe fn snapshot(pb: &AnyObject) -> Saved {
    let items: Option<Retained<AnyObject>> = msg_send![pb, pasteboardItems];
    let Some(items) = items else { return vec![] };
    list(&items).iter().map(|it| {
        let types: Retained<AnyObject> = msg_send![it, types];
        list(&types).into_iter().filter_map(|t| {
            let t: Retained<NSString> = Retained::cast_unchecked(t);
            let d: Option<Retained<AnyObject>> = msg_send![it, dataForType: &*t];
            d.map(|d| (t, d))
        }).collect()
    }).collect()
}
unsafe fn restore(pb: &AnyObject, saved: &Saved) {
    let _: isize = msg_send![pb, clearContents];
    let arr: Retained<AnyObject> = msg_send![class!(NSMutableArray), array];
    for it in saved {
        let o: Retained<AnyObject> = msg_send![class!(NSPasteboardItem), new];
        for (t, d) in it { let _: Bool = msg_send![&o, setData: &**d, forType: &**t]; }
        let _: () = msg_send![&arr, addObject: &*o];
    }
    let _: Bool = msg_send![pb, writeObjects: &*arr];
}

/// Put text on the clipboard for the user to keep.
pub fn copy(text: &str) {
    unsafe {
        let pb = board();
        let _: isize = msg_send![&pb, clearContents];
        let _: Bool = msg_send![&pb, setString: &*NSString::from_str(text), forType: &*NSString::from_str("public.utf8-plain-text")];
    }
}

thread_local! { static PENDING: std::cell::RefCell<Option<(Saved, isize)>> = const { std::cell::RefCell::new(None) }; }

/// Main thread. Paste into the focused app. Call `paste_done` shortly after to restore the clipboard.
pub fn paste(text: &str) {
    unsafe {
        let pb = board();
        // If a previous paste hasn't been restored yet, keep the user's original clipboard.
        let saved = PENDING.take().map(|p| p.0).unwrap_or_else(|| snapshot(&pb));
        copy(text);
        // Ask clipboard managers not to record this.
        for t in ["org.nspasteboard.TransientType", "org.nspasteboard.ConcealedType"] {
            let _: Bool = msg_send![&pb, setString: &*NSString::from_str(""), forType: &*NSString::from_str(t)];
        }
        let n: isize = msg_send![&pb, changeCount];
        PENDING.set(Some((saved, n)));
        const V: u16 = 9;
        const CMD: u64 = 1 << 20;
        let src = CGEventSourceCreate(-1); // private state, so a held Option key can't leak in
        for down in [true, false] {
            let e = CGEventCreateKeyboardEvent(src, V, down);
            if !e.is_null() { CGEventSetFlags(e, CMD); CGEventPost(0, e); CFRelease(e); }
        }
        if !src.is_null() { CFRelease(src); }
    }
}
pub fn paste_done() {
    if let Some((saved, n)) = PENDING.take() {
        unsafe {
            let pb = board();
            let now: isize = msg_send![&pb, changeCount];
            if now == n { restore(&pb, &saved); } // the user copied something else meanwhile: leave it
        }
    }
}
