//! Small macOS services: permissions, frontmost app, paste, sounds, login item.
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2::runtime::ProtocolObject;
use objc2::{class, define_class, msg_send, AnyThread, DefinedClass};
use objc2_app_kit::{NSPasteboard, NSPasteboardItem, NSPasteboardItemDataProvider, NSPasteboardWriting};
use objc2_foundation::{NSArray, NSObject, NSObjectProtocol, NSString};
use std::ffi::{c_char, c_int, c_void};
use std::sync::atomic::{AtomicBool, Ordering};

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
pub fn fast_cores() -> usize {
    let (mut v, mut l) = (0u32, 4usize);
    unsafe { sysctlbyname(c"hw.perflevel0.physicalcpu".as_ptr(), &mut v as *mut u32 as *mut c_void, &mut l, std::ptr::null_mut(), 0) };
    v as usize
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

/// Where dictated text would land.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Spot {
    Text,
    /// Nothing here takes text, so don't paste at all.
    Nowhere,
    /// The app won't say, or a web page has focus. Paste, then see whether the app took it.
    Unsure,
}
fn judge(role: Option<&str>, takes_text: bool) -> Spot {
    match role.unwrap_or("") {
        "AXTextField" | "AXTextArea" | "AXComboBox" | "AXSearchField" => Spot::Text,
        // Browsers also call buttons and radio buttons writable; only trust it on containers.
        "AXGroup" | "AXWebArea" | "AXStaticText" | "AXScrollArea" if takes_text => Spot::Text,
        "AXList" | "AXOutline" | "AXTable" | "AXBrowser" | "AXRow" | "AXCell" | "AXImage" | "AXButton" | "AXPopUpButton" | "AXMenuButton" | "AXCheckBox" | "AXRadioButton" | "AXRadioGroup" | "AXSlider" | "AXTabGroup" | "AXToolbar" => Spot::Nowhere,
        _ => Spot::Unsure,
    }
}
/// What has the keyboard focus in the app in front. The first call also wakes the accessibility
/// tree that browsers keep switched off, so ask once when a dictation starts.
pub fn spot() -> Spot {
    extern "C" {
        fn AXUIElementCreateApplication(pid: i32) -> *const c_void;
        fn AXUIElementSetMessagingTimeout(e: *const c_void, s: f32) -> i32;
        fn AXUIElementIsAttributeSettable(e: *const c_void, a: *const NSString, v: *mut u8) -> i32;
        fn AXUIElementSetAttributeValue(e: *const c_void, a: *const NSString, v: *const AnyObject) -> i32;
    }
    unsafe {
        let ws: Retained<AnyObject> = msg_send![class!(NSWorkspace), sharedWorkspace];
        let front: Option<Retained<AnyObject>> = msg_send![&ws, frontmostApplication];
        let Some(front) = front else { return Spot::Unsure };
        let pid: i32 = msg_send![&front, processIdentifier];
        let app = Field(AXUIElementCreateApplication(pid));
        AXUIElementSetMessagingTimeout(app.0, 0.25);
        let Some(f) = Field::get(app.0, "AXFocusedUIElement").map(Field) else {
            // Electron apps answer once asked this way.
            let yes: Retained<AnyObject> = msg_send![class!(NSNumber), numberWithBool: true];
            AXUIElementSetAttributeValue(app.0, &*NSString::from_str("AXManualAccessibility"), &*yes);
            return Spot::Unsure;
        };
        AXUIElementSetMessagingTimeout(f.0, 0.25);
        let mut w = 0u8;
        AXUIElementIsAttributeSettable(f.0, &*NSString::from_str("AXSelectedText"), &mut w);
        judge(Field::string(f.0, "AXRole").as_deref(), w != 0)
    }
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

const PLAIN: &str = "public.utf8-plain-text";
/// Set once another app has taken the text of the latest `paste` off the clipboard.
static TAKEN: AtomicBool = AtomicBool::new(false);
pub fn taken() -> bool { TAKEN.load(Ordering::Acquire) }

define_class!(
    /// Hands over the dictated text only when an app asks for it, which tells us the paste landed.
    #[unsafe(super(NSObject))]
    #[name = "OpenWisprPromise"]
    #[ivars = String]
    struct Promise;
    unsafe impl NSObjectProtocol for Promise {}
    unsafe impl NSPasteboardItemDataProvider for Promise {
        #[unsafe(method(pasteboard:item:provideDataForType:))]
        fn provide(&self, _pb: Option<&NSPasteboard>, item: &NSPasteboardItem, kind: &NSString) {
            item.setString_forType(&NSString::from_str(self.ivars()), kind);
            TAKEN.store(true, Ordering::Release);
        }
    }
);
/// Put `text` on a clipboard as a promise, marked so clipboard managers don't record it.
fn promise(pb: &NSPasteboard, text: &str) -> bool {
    let p = Promise::alloc().set_ivars(text.to_string());
    let p: Retained<Promise> = unsafe { msg_send![super(p), init] };
    let item = NSPasteboardItem::new();
    item.setDataProvider_forTypes(ProtocolObject::from_ref(&*p), &NSArray::from_retained_slice(&[NSString::from_str(PLAIN)]));
    for t in PRIVATE { item.setString_forType(&NSString::from_str(""), &NSString::from_str(t)); }
    pb.clearContents();
    pb.writeObjects(&NSArray::from_retained_slice(&[ProtocolObject::<dyn NSPasteboardWriting>::from_retained(item)]))
}

/// Ask clipboard managers not to record this.
const PRIVATE: [&str; 2] = ["org.nspasteboard.TransientType", "org.nspasteboard.ConcealedType"];
thread_local! { static PENDING: std::cell::RefCell<Option<(Saved, isize)>> = const { std::cell::RefCell::new(None) }; }

/// Main thread. Paste into the focused app. Call `paste_done` shortly after to restore the clipboard.
/// With `watch`, `taken` then says whether an app took the text.
pub fn paste(text: &str, watch: bool) {
    unsafe {
        let pb = board();
        // If a previous paste hasn't been restored yet, keep the user's original clipboard.
        let saved = PENDING.take().map(|p| p.0).unwrap_or_else(|| snapshot(&pb));
        TAKEN.store(false, Ordering::Release);
        if !watch || !promise(&NSPasteboard::generalPasteboard(), text) {
            copy(text);
            for t in PRIVATE { let _: Bool = msg_send![&pb, setString: &*NSString::from_str(""), forType: &*NSString::from_str(t)]; }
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn knows_when_a_paste_was_taken() {
        let pb = NSPasteboard::pasteboardWithUniqueName();
        TAKEN.store(false, Ordering::Release);
        assert!(promise(&pb, "नमस्ते 👋"));
        let n = pb.changeCount();
        assert!(pb.types().is_some_and(|t| t.len() >= 3)); // looking at what's there isn't taking it
        assert!(!taken());
        assert_eq!(pb.stringForType(&NSString::from_str(PLAIN)).unwrap().to_string(), "नमस्ते 👋");
        assert!(taken());
        assert_eq!(pb.changeCount(), n); // or the user's clipboard would never be put back
        let _: () = unsafe { msg_send![&pb, releaseGlobally] };
    }
    #[test]
    fn finds_text_boxes() {
        assert_eq!(judge(Some("AXTextArea"), true), Spot::Text);
        assert_eq!(judge(Some("AXTextField"), false), Spot::Text); // password fields don't report themselves writable
        assert_eq!(judge(Some("AXGroup"), true), Spot::Text); // rich text editor on a web page
        assert_eq!(judge(Some("AXWebArea"), false), Spot::Unsure);
        assert_eq!(judge(Some("AXRadioButton"), true), Spot::Nowhere);
        assert_eq!(judge(Some("AXList"), false), Spot::Nowhere);
        assert_eq!(judge(None, false), Spot::Unsure);
    }
}
