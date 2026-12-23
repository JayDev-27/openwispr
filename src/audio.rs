//! Music-safe microphone capture.
//!
//! Three things make dictation apps wreck music on a Mac, and this file avoids each one:
//! 1. Apple's VoiceProcessingIO unit ducks every other app. We read the device through a plain
//!    CoreAudio IOProc, which leaves other apps' audio alone.
//! 2. Opening a Bluetooth headset's mic flips it from stereo A2DP to low-quality call mode.
//!    In automatic mode we never open a Bluetooth mic when the Mac has another one.
//! 3. Changing a shared device's rate or volume. We never write to any device property,
//!    except the output mute when the user turns on "Mute all audio while dictating".
use anyhow::{anyhow, bail, Result};
use objc2::rc::Retained;
use objc2_foundation::NSString;
use parking_lot::Mutex;
use std::cell::UnsafeCell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

type Id = u32;
type Status = i32;
#[repr(C)]
struct Addr { sel: u32, scope: u32, elem: u32 }
#[repr(C)]
#[derive(Clone, Copy)]
struct AudioBuffer { channels: u32, bytes: u32, data: *mut c_void }
#[repr(C)]
struct BufferList { count: u32, buffers: [AudioBuffer; 1] }
type IoProc = unsafe extern "C" fn(Id, *const c_void, *const BufferList, *const c_void, *mut BufferList, *const c_void, *mut c_void) -> Status;
extern "C" {
    fn AudioObjectGetPropertyDataSize(o: Id, a: *const Addr, qs: u32, q: *const c_void, size: *mut u32) -> Status;
    fn AudioObjectGetPropertyData(o: Id, a: *const Addr, qs: u32, q: *const c_void, size: *mut u32, d: *mut c_void) -> Status;
    fn AudioObjectSetPropertyData(o: Id, a: *const Addr, qs: u32, q: *const c_void, size: u32, d: *const c_void) -> Status;
    fn AudioDeviceCreateIOProcID(d: Id, p: IoProc, c: *mut c_void, out: *mut *mut c_void) -> Status;
    fn AudioDeviceDestroyIOProcID(d: Id, p: *mut c_void) -> Status;
    fn AudioDeviceStart(d: Id, p: *mut c_void) -> Status;
    fn AudioDeviceStop(d: Id, p: *mut c_void) -> Status;
}
const fn cc(s: &[u8; 4]) -> u32 { u32::from_be_bytes(*s) }
const GLOBAL: u32 = cc(b"glob");
const INPUT: u32 = cc(b"inpt");
const OUTPUT: u32 = cc(b"outp");

fn get<T: Copy + Default>(o: Id, sel: &[u8; 4], scope: u32) -> Option<T> {
    let mut v = T::default();
    let mut size = std::mem::size_of::<T>() as u32;
    let a = Addr { sel: cc(sel), scope, elem: 0 };
    (unsafe { AudioObjectGetPropertyData(o, &a, 0, std::ptr::null(), &mut size, &mut v as *mut T as *mut c_void) } == 0).then_some(v)
}
fn get_string(o: Id, sel: &[u8; 4]) -> Option<String> {
    let p: usize = get(o, sel, GLOBAL)?;
    // CoreAudio returns a +1 CFString, which is toll-free bridged to NSString.
    unsafe { Retained::from_raw(p as *mut NSString) }.map(|s| s.to_string())
}
fn input_channels(o: Id) -> u32 {
    let a = Addr { sel: cc(b"slay"), scope: INPUT, elem: 0 };
    let mut size = 0;
    unsafe {
        if AudioObjectGetPropertyDataSize(o, &a, 0, std::ptr::null(), &mut size) != 0 || size < 8 { return 0; }
        let mut buf = vec![0u64; (size as usize).div_ceil(8).max(4)];
        if AudioObjectGetPropertyData(o, &a, 0, std::ptr::null(), &mut size, buf.as_mut_ptr() as *mut c_void) != 0 { return 0; }
        let l = &*(buf.as_ptr() as *const BufferList);
        (0..l.count as usize).map(|i| (*l.buffers.as_ptr().add(i)).channels).sum()
    }
}

#[derive(Clone, serde::Serialize, Debug)]
pub struct Mic { pub uid: String, pub name: String, pub kind: String, pub rate: f64, #[serde(skip)] id: Id }

pub fn mics() -> Vec<Mic> {
    let a = Addr { sel: cc(b"dev#"), scope: GLOBAL, elem: 0 };
    let mut size = 0;
    let mut ids: Vec<Id>;
    unsafe {
        if AudioObjectGetPropertyDataSize(1, &a, 0, std::ptr::null(), &mut size) != 0 { return vec![]; }
        ids = vec![0; size as usize / 4];
        if AudioObjectGetPropertyData(1, &a, 0, std::ptr::null(), &mut size, ids.as_mut_ptr() as *mut c_void) != 0 { return vec![]; }
        ids.truncate(size as usize / 4);
    }
    ids.into_iter().filter(|i| input_channels(*i) > 0).filter_map(|id| {
        let kind = match &get::<u32>(id, b"tran", GLOBAL).unwrap_or(0).to_be_bytes() {
            b"bltn" => "built-in", b"blue" | b"blea" => "bluetooth", b"usb " => "usb",
            b"virt" | b"grup" | b"fgrp" => "virtual", b"ccwd" | b"ccwl" => "iphone", _ => "other",
        };
        Some(Mic { uid: get_string(id, b"uid ")?, name: get_string(id, b"lnam")?, kind: kind.into(), rate: get(id, b"nsrt", GLOBAL).unwrap_or(0.0), id })
    }).collect()
}

/// "auto" picks a mic that leaves music alone: built-in, else the default if it isn't Bluetooth,
/// else any wired mic, and a Bluetooth one only when nothing else exists.
pub fn choose(pref: &str) -> Option<Mic> {
    let all = mics();
    if pref != "auto" {
        if let Some(m) = all.iter().find(|m| m.uid == pref) { return Some(m.clone()); }
    }
    let default: Id = get(1, b"dIn ", GLOBAL).unwrap_or(0);
    let rank = |m: &Mic| match m.kind.as_str() {
        "built-in" => 0,
        "bluetooth" => 5,
        "virtual" => 6,
        _ if m.id == default => 1,
        "usb" => 2,
        "iphone" => 4,
        _ => 3,
    };
    all.iter().min_by_key(|m| rank(m)).cloned()
}

/// Snapshot of the output device, used to prove dictation leaves playback untouched.
#[derive(Debug, PartialEq, Clone, serde::Serialize)]
pub struct OutputState { pub device: String, pub rate: f64, pub volume: Vec<Option<f32>>, pub muted: Option<u32>, pub running: u32 }
pub fn output_state() -> OutputState {
    let d: Id = get(1, b"dOut", GLOBAL).unwrap_or(0);
    let vol = |elem| {
        let (mut v, mut size) = (0f32, 4u32);
        let a = Addr { sel: cc(b"volm"), scope: OUTPUT, elem };
        (unsafe { AudioObjectGetPropertyData(d, &a, 0, std::ptr::null(), &mut size, &mut v as *mut f32 as *mut c_void) } == 0).then_some(v)
    };
    OutputState { device: get_string(d, b"lnam").unwrap_or_default(), rate: get(d, b"nsrt", GLOBAL).unwrap_or(0.0), volume: (0..3).map(vol).collect(), muted: get(d, b"mute", OUTPUT), running: get(d, b"gone", GLOBAL).unwrap_or(0) }
}
fn set_mute(d: Id, on: bool) -> bool {
    let a = Addr { sel: cc(b"mute"), scope: OUTPUT, elem: 0 };
    let v = on as u32;
    unsafe { AudioObjectSetPropertyData(d, &a, 0, std::ptr::null(), 4, &v as *const u32 as *const c_void) == 0 }
}
/// Mutes the current output until dropped. Does nothing if it was already muted.
pub struct MuteGuard(Id);
impl MuteGuard {
    pub fn new() -> Option<MuteGuard> {
        let d: Id = get(1, b"dOut", GLOBAL)?;
        (get::<u32>(d, b"mute", OUTPUT)? == 0 && set_mute(d, true)).then_some(MuteGuard(d))
    }
}
impl Drop for MuteGuard { fn drop(&mut self) { set_mute(self.0, false); } }

/// Single-producer single-consumer ring: the realtime callback never locks or allocates.
struct Ring { buf: Box<[UnsafeCell<f32>]>, head: AtomicUsize, tail: AtomicUsize }
unsafe impl Sync for Ring {}
unsafe impl Send for Ring {}
impl Ring {
    fn new(n: usize) -> Ring { Ring { buf: (0..n.next_power_of_two()).map(|_| UnsafeCell::new(0.0)).collect(), head: AtomicUsize::new(0), tail: AtomicUsize::new(0) } }
    fn push(&self, h: usize, v: f32) { unsafe { *self.buf[h & (self.buf.len() - 1)].get() = v } }
    fn drain(&self, out: &mut Vec<f32>) {
        let (t, h) = (self.tail.load(Ordering::Relaxed), self.head.load(Ordering::Acquire));
        for i in t..h { out.push(unsafe { *self.buf[i & (self.buf.len() - 1)].get() }); }
        self.tail.store(h, Ordering::Release);
    }
}

unsafe extern "C" fn io_proc(_: Id, _: *const c_void, input: *const BufferList, _: *const c_void, _: *mut BufferList, _: *const c_void, ctx: *mut c_void) -> Status {
    let ring = &*(ctx as *const Ring);
    if input.is_null() { return 0; }
    let n = (*input).count as usize;
    let bufs = std::slice::from_raw_parts((*input).buffers.as_ptr(), n);
    let Some(frames) = bufs.iter().filter(|b| b.channels > 0 && !b.data.is_null()).map(|b| b.bytes as usize / 4 / b.channels as usize).min() else { return 0 };
    let head = ring.head.load(Ordering::Relaxed);
    let free = ring.buf.len() - (head - ring.tail.load(Ordering::Acquire));
    let frames = frames.min(free);
    for f in 0..frames {
        // Take the loudest channel: averaging would halve a mic wired to one side of an interface.
        let mut best = 0f32;
        for b in bufs {
            if b.data.is_null() { continue; }
            for c in 0..b.channels as usize {
                let v = *(b.data as *const f32).add(f * b.channels as usize + c);
                if v.abs() > best.abs() { best = v; }
            }
        }
        ring.push(head + f, best);
    }
    ring.head.store(head + frames, Ordering::Release);
    0
}

/// Streaming windowed-sinc resampler to 16 kHz.
pub struct Resampler { step: f64, cutoff: f64, half: isize, pos: f64, hist: Vec<f32>, base: isize }
impl Resampler {
    pub fn new(from: f64) -> Resampler {
        let step = from / 16_000.0;
        let cutoff = (1.0 / step).min(1.0) * 0.94;
        let half = (16.0 * step.max(1.0)).ceil() as isize;
        Resampler { step, cutoff, half, pos: 0.0, hist: vec![0.0; half as usize], base: -half }
    }
    pub fn push(&mut self, input: &[f32], out: &mut Vec<f32>) {
        self.hist.extend_from_slice(input);
        let end = self.base + self.hist.len() as isize;
        while (self.pos.floor() as isize) + self.half + 1 < end {
            let c = self.pos.floor() as isize;
            let mut acc = 0f64;
            for i in c - self.half + 1..=c + self.half {
                let x = i as f64 - self.pos;
                let w = 0.5 + 0.5 * (std::f64::consts::PI * x / (self.half as f64 + 1.0)).cos();
                let a = std::f64::consts::PI * x * self.cutoff;
                let s = if a.abs() < 1e-9 { 1.0 } else { a.sin() / a };
                acc += self.hist[(i - self.base) as usize] as f64 * s * w * self.cutoff;
            }
            out.push(acc as f32);
            self.pos += self.step;
        }
        let drop = ((self.pos.floor() as isize - self.half - self.base).max(0) as usize).min(self.hist.len());
        self.hist.drain(..drop);
        self.base += drop as isize;
    }
}

/// A running capture. Audio arrives in `samples` as 16 kHz mono.
pub struct Recorder {
    pub mic: Mic,
    pub samples: Arc<Mutex<Vec<f32>>>,
    stop: Arc<AtomicBool>,
    pump: Option<std::thread::JoinHandle<()>>,
    proc_id: *mut c_void,
    ring: Arc<Ring>,
}
unsafe impl Send for Recorder {}

impl Recorder {
    pub fn start(pref: &str, level: Arc<AtomicU32>) -> Result<Recorder> {
        let mic = choose(pref).ok_or_else(|| anyhow!("No microphone found"))?;
        // Input stream rate can differ from the nominal rate on Bluetooth devices.
        let rate = get::<[u64; 5]>(mic.id, b"sfmt", INPUT).map(|f| f64::from_bits(f[0])).filter(|r| *r > 1000.0).unwrap_or(mic.rate);
        if rate < 1000.0 { bail!("{} isn't ready", mic.name); }
        let ring = Arc::new(Ring::new(rate as usize * 8));
        let mut proc_id = std::ptr::null_mut();
        unsafe {
            let e = AudioDeviceCreateIOProcID(mic.id, io_proc, Arc::as_ptr(&ring) as *mut c_void, &mut proc_id);
            if e != 0 { bail!("Couldn't open {} ({e})", mic.name); }
            let e = AudioDeviceStart(mic.id, proc_id);
            if e != 0 { AudioDeviceDestroyIOProcID(mic.id, proc_id); bail!("Couldn't start {} ({e})", mic.name); }
        }
        let samples = Arc::new(Mutex::new(Vec::with_capacity(16_000 * 60)));
        let stop = Arc::new(AtomicBool::new(false));
        let pump = {
            let (ring, samples, stop, level) = (ring.clone(), samples.clone(), stop.clone(), level.clone());
            std::thread::Builder::new().name("audio-pump".into()).spawn(move || {
                let mut rs = Resampler::new(rate);
                let (mut raw, mut out) = (Vec::new(), Vec::new());
                loop {
                    let done = stop.load(Ordering::Acquire);
                    raw.clear();
                    out.clear();
                    ring.drain(&mut raw);
                    if done { raw.extend(std::iter::repeat_n(0.0, rate as usize / 100)); } // flush the filter tail
                    rs.push(&raw, &mut out);
                    if !out.is_empty() {
                        let rms = (out.iter().map(|s| s * s).sum::<f32>() / out.len() as f32).sqrt();
                        let db = 20.0 * rms.max(1e-6).log10();
                        level.store(((db + 58.0) / 40.0).clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
                        samples.lock().extend_from_slice(&out);
                    }
                    if done { break; }
                    std::thread::sleep(Duration::from_millis(15));
                }
                level.store(0, Ordering::Relaxed);
            })?
        };
        Ok(Recorder { mic, samples, stop, pump: Some(pump), proc_id, ring })
    }

    /// Close the mic. Everything recorded so far stays in `samples`.
    pub fn halt(&mut self) {
        if self.proc_id.is_null() { return; }
        unsafe {
            AudioDeviceStop(self.mic.id, self.proc_id);
            AudioDeviceDestroyIOProcID(self.mic.id, self.proc_id);
        }
        self.proc_id = std::ptr::null_mut();
        self.stop.store(true, Ordering::Release);
        if let Some(p) = self.pump.take() { let _ = p.join(); }
        let _ = &self.ring; // kept alive until the IOProc is destroyed
    }
}
impl Drop for Recorder { fn drop(&mut self) { self.halt(); } }

pub fn wav_bytes(pcm: &[f32]) -> Vec<u8> {
    let n = (pcm.len() * 2) as u32;
    let mut o = Vec::with_capacity(44 + n as usize);
    o.extend_from_slice(b"RIFF"); o.extend((36 + n).to_le_bytes()); o.extend_from_slice(b"WAVEfmt ");
    o.extend(16u32.to_le_bytes()); o.extend(1u16.to_le_bytes()); o.extend(1u16.to_le_bytes());
    o.extend(16_000u32.to_le_bytes()); o.extend(32_000u32.to_le_bytes()); o.extend(2u16.to_le_bytes()); o.extend(16u16.to_le_bytes());
    o.extend_from_slice(b"data"); o.extend(n.to_le_bytes());
    for s in pcm { o.extend(((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()); }
    o
}
/// Reads the 16 kHz mono 16-bit WAV files this app writes.
pub fn read_wav(p: &std::path::Path) -> Result<Vec<f32>> {
    let b = std::fs::read(p)?;
    let at = b.windows(4).position(|w| w == b"data").ok_or_else(|| anyhow!("Not a WAV file"))? + 8;
    if b.len() < 44 || b[22..24] != [1, 0] || b[24..28] != 16_000u32.to_le_bytes() || b[34..36] != [16, 0] { bail!("Expected 16 kHz mono 16-bit WAV"); }
    Ok(b[at..].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(rate: f64, hz: f64) -> (usize, f32) {
        let input: Vec<f32> = (0..rate as usize).map(|i| (2.0 * std::f64::consts::PI * hz * i as f64 / rate).sin() as f32).collect();
        let mut r = Resampler::new(rate);
        let mut out = vec![];
        for c in input.chunks(511) { r.push(c, &mut out); }
        let mid = &out[2000..out.len() - 2000];
        (out.len(), (mid.iter().map(|s| s * s).sum::<f32>() / mid.len() as f32).sqrt())
    }
    #[test]
    fn resamples_every_common_rate() {
        for rate in [16_000.0, 24_000.0, 44_100.0, 48_000.0, 96_000.0, 8_000.0] {
            let (n, rms) = run(rate, 1000.0);
            assert!((15_900..=16_001).contains(&n), "{rate}: {n}");
            assert!((rms - 0.7071).abs() < 0.02, "{rate}: {rms}");
        }
        assert!(run(48_000.0, 11_000.0).1 < 0.01, "aliasing");
    }
    #[test]
    fn wav_round_trip() {
        let p = std::env::temp_dir().join("ow-test.wav");
        std::fs::write(&p, wav_bytes(&[0.0, 0.5, -0.5])).unwrap();
        let r = read_wav(&p).unwrap();
        assert!(r.len() == 3 && (r[1] - 0.5).abs() < 0.001);
    }
}
