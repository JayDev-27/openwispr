//! Speech model files: where they live, how they are fetched, and how the
//! Hinglish model is converted locally from its publisher's original weights.
use crate::langs;
use anyhow::{anyhow, bail, Context, Result};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

pub const HINGLISH: &str = "hinglish";
/// Tells which language is being spoken.
pub const LID: &str = "tinylid";
/// The Whisper model that wrote English and Hindi up to 0.1.3. Only ever removed, when the user asks.
pub const OLD: &str = "multilingual";
const OLD_FILE: &str = "ggml-large-v3-turbo-q5_0.bin";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Whisper weights, converted on this Mac.
    Whisper,
    /// One TinyASR download, for one or more languages.
    Pack,
    /// TinyASR's language detector.
    Lid,
}
pub struct Spec {
    pub id: &'static str,
    pub kind: Kind,
    pub download_bytes: u64,
    pub sha256: &'static str,
}
impl Spec {
    fn file(&self) -> String {
        match self.kind {
            Kind::Whisper => "hinglish-apex-q5_0.bin".into(),
            Kind::Pack => format!("tinyasr-{}.tzf", self.id),
            Kind::Lid => "tinylid.bin".into(),
        }
    }
    fn url(&self) -> String {
        const TINY: &str = "https://huggingface.co/TelegramMessenger/TinyASR/resolve/0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models";
        match self.kind {
            Kind::Whisper => "https://huggingface.co/Oriserve/Whisper-Hindi2Hinglish-Apex/resolve/f3214eed20b4e4d4144e739982d911f87b9cb223/model.safetensors".into(),
            Kind::Pack => format!("{TINY}/{}.tzf.gz", self.id),
            Kind::Lid => format!("{TINY}/tinylid.bin.gz"),
        }
    }
    pub fn name(&self) -> String {
        match self.kind {
            Kind::Whisper => "Hinglish + English".into(),
            Kind::Pack => {
                // "Arabic (Egypt)" and "Arabic" are one language here.
                let mut n: Vec<&str> = langs::within(self.id).map(|l| l.name.split(" (").next().unwrap_or(l.name)).collect();
                n.dedup();
                n.join(", ")
            }
            Kind::Lid => "Language detection".into(),
        }
    }
    pub fn about(&self) -> &'static str {
        match self.kind {
            Kind::Whisper => "Understands Hindi, English and both mixed. Writes in Roman letters.",
            Kind::Pack => "",
            Kind::Lid => "Notices which of your languages you’re speaking.",
        }
    }
    pub fn source(&self) -> &'static str {
        if self.kind == Kind::Whisper { "Oriserve Whisper-Hindi2Hinglish-Apex · Apache 2.0" } else { "TinyASR · Apache 2.0" }
    }
}

const fn pack(id: &'static str, download_bytes: u64, sha256: &'static str) -> Spec { Spec { id, kind: Kind::Pack, download_bytes, sha256 } }
#[rustfmt::skip]
static SPECS: &[Spec] = &[
    Spec { id: HINGLISH, kind: Kind::Whisper, download_bytes: 1_617_825_448, sha256: "5560830fe8fa09b8cdf1b5926d0cc39a2586eadaad685d809e156432c4ebca80" },
    Spec { id: LID, kind: Kind::Lid, download_bytes: 3_877_996, sha256: "40237963d6012b31ac8a62a3efe887f0a1a1a07ed6dd99bf0b3e48b739029876" },
    pack("am", 36_730_123, "51a75b6df8bdc1b1d220015c5a9849499dfe63b8e1c59b7e9d4fa5777f6bb827"),
    pack("ar", 31_288_180, "ab77dcb6a17fd2b4b0d0ecf1534f6b1147ab28dbabcd6e5a4c4340bdd5eeb4e3"),
    pack("be", 36_771_925, "550c75a2e67f7d9a8f9a294a30d174ea3d4e6823035ce7905581f034c406f744"),
    pack("bg-sr-hr-bs-sl-mk", 36_792_910, "5a0818f88129b4ca15a6e5684901329a056661d9b8b8025d69ac8bb242d9d189"),
    pack("bn", 35_834_382, "acf676cdf33b97072f83224a5af7af105f1a4d86d7e448b6a4afc5d387cba791"),
    pack("el", 35_845_004, "d3f8672c1908d2bcc34c92ee33b32ea89deea0c0e94559b923d5b4a7f3cc2361"),
    pack("en-es-it-pt", 32_201_841, "7f2dcfcf16abd076769291aff538afa48ae08697c1ec69b90c7b9896f28b2e20"),
    pack("en-km", 30_127_841, "3c967ecf85208ef859f8610084df306b844f01a82f072aeda1413f960774d590"),
    pack("en-ru-uk", 33_400_935, "5215d4e6c90b9c119f1267862d83833ba5b6ea9c28c5df4ebefe4265e26f2f53"),
    pack("fa", 35_815_690, "88dce8f9af55e337f325834222808017fe5764a35e5a8ac52375b4779808e71f"),
    pack("fr-de", 32_274_593, "bad824503ae2250abab9004e36e863746e540209e01200a2294314e185a6b226"),
    pack("gu-bn-pa-si-or-as", 38_290_793, "5199fb8981ed019731d7baa1b078043607814b9c10ee76f0ef741a4583d9c83d"),
    pack("he", 37_799_563, "dcda824d137c690816796803af6dfccaab82beb3a1d9387e446803b12aa2d365"),
    pack("hi-mr-ur", 31_845_582, "e3e961db0dfb0fc7508b70015280a1e7aae97d5a458840ca08b7d475e59a94ed"),
    pack("hu-fi-et", 37_774_766, "1a9748a89206e1dd0d34111d36e9c26e6ce81118da9258287601adcaaebca353"),
    pack("id-ms", 31_307_736, "5f4dc3a9a59b4ffbac3dfcef3cbd487c1859cb3967f38c1400e7a85230ae7eac"),
    pack("ja", 38_764_152, "a45ae9ceefd835f445129186d305162ee40a2c7603b2c8bd762e4a51cbb303d7"),
    pack("ka-hy", 36_813_389, "28977ea8f4dae34968e1bc8f717dc8c34773fdbad97e5991c4fa369e22e5d73b"),
    pack("kk-ky", 37_766_858, "9af0bc3bb49824d7c5e02a9f81118b19d5d8984af75479a8ab18e8e0ccc7bd12"),
    pack("ko", 37_771_646, "90628502ceb88b0d06f7d47a0d01f2a2c5be7ff5df940050c8a58837396a24f0"),
    pack("ku", 36_787_158, "142e1985f19571e75761fecd7d40d27d67f6c21090e4245cdebbb28205b08ae8"),
    pack("lt-lv", 36_807_639, "908d833e27a77289c20ff114b9567e45836d33eb7b79af037df649906b7d6991"),
    pack("mn", 36_715_471, "4ad0c074a4996f2e7de27a96504b5967fb53dc218b1c701c7c7b34d87f50f295"),
    pack("my", 35_838_550, "d0deec7b8c745e5f66424c3b98e745d300b0c5f881372a040216dfcbdffda7ce"),
    pack("nl-sv-no-da-is-af", 38_278_216, "f3953e13b986071c11fc333ae6d9ca973fc0a67e9364fb5203e4ac7082e8d234"),
    pack("pl-cs-sk", 31_813_763, "66ecf9a7b787e9dc77e8b1eb56357e38f309101ea8c531825b34961f8da891fd"),
    pack("ro-sq", 36_809_390, "3ded1e7a2330cf38ebabbf1521d90f91ab6f3c32fbf01be009910fc190546d91"),
    pack("ta-te-kn-ml", 38_749_394, "650a602c38c3472f0edc7aed79419fa059dc1b8887dc2e49e2333503add04853"),
    pack("tg", 36_742_394, "362f72d70df36b7c7dfeb78b440165d2c3035468dcb39eed0997aa371ebe2f69"),
    pack("th-lo", 36_804_870, "0293cfe94a3a344c308365e348570427d6436f7bcc737da961d69eedc4c2b7d8"),
    pack("tk", 36_778_359, "17c8a03f92f6a80f3d20536fea81b685b8fe801f7b2226c767cf0f27fb27c967"),
    pack("tr-az", 31_313_496, "8c24de3262e4615cb0734a32be7ebf9e48eaddf60d9a9bfd4f95d16bb0691a78"),
    pack("tt-ba", 37_754_681, "3417ec872ce7cd9fff0935534a01d788d05b66d5c3e1b6c84f2b46d020442052"),
    pack("uz", 34_192_838, "28593eb4d94907077162a508c3953913e25ee1ae7e1c49888812e86e4a955546"),
    pack("vi", 36_794_068, "57435cb0ccc03aabd571b15fe550dcb5474f7abc75d4e7f541aaa7d5cf6d25fe"),
    pack("yue", 39_728_127, "8e7cce5aed5c546930259bb7f0eb5073b72194c2a403775b5b30e00c32fec29e"),
    pack("zh", 37_248_428, "533cd1ccf30fc6f4e0308dfa81f80f0323bacc51a927c1850a24e7a8e176bb59"),
];

pub fn specs() -> impl Iterator<Item = &'static Spec> { SPECS.iter() }
pub fn spec(id: &str) -> Option<&'static Spec> {
    SPECS.iter().find(|s| s.id == id)
}
pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("OPEN_WISPR_DATA").map(PathBuf::from).unwrap_or_else(|| {
        PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("Library/Application Support/app.openwispr.desktop")
    });
    let _ = std::fs::create_dir_all(&base);
    base
}
pub fn dir() -> PathBuf {
    let d = data_dir().join("models");
    let _ = std::fs::create_dir_all(&d);
    d
}
pub fn path(id: &str) -> PathBuf {
    dir().join(match spec(id) { Some(s) => s.file(), None if id == OLD => OLD_FILE.into(), None => "none".into() })
}
pub fn installed(id: &str) -> bool { path(id).exists() }

/// Download (resumable), verify against the pinned hash, convert or unzip, then move into place.
pub fn install(id: &str, cancel: &AtomicBool, progress: &mut dyn FnMut(&str, f32)) -> Result<()> {
    let s = spec(id).ok_or_else(|| anyhow!("Unknown model"))?;
    let part = dir().join(format!("{}.part", s.id));
    let mut have = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    if have > s.download_bytes {
        std::fs::remove_file(&part)?;
        have = 0;
    }
    if have < s.download_bytes {
        let mut req = ureq::get(s.url());
        if have > 0 {
            req = req.header("Range", format!("bytes={have}-"));
        }
        let mut res = req.call().context("Couldn't reach Hugging Face")?;
        let resumed = res.status().as_u16() == 206;
        let mut f = std::fs::OpenOptions::new().create(true).write(true).truncate(!resumed).append(false).open(&part)?;
        if resumed { f.seek(SeekFrom::End(0))?; } else { have = 0; }
        let mut body = res.body_mut().as_reader();
        let mut buf = vec![0u8; 1 << 18];
        let mut last = 0;
        loop {
            if cancel.load(Ordering::Relaxed) {
                bail!("cancelled");
            }
            let n = body.read(&mut buf).context("The download was interrupted")?;
            if n == 0 { break; }
            f.write_all(&buf[..n])?;
            have += n as u64;
            if have - last > (s.download_bytes / 100).min(4_000_000) {
                last = have;
                progress("Downloading", have as f32 / s.download_bytes as f32);
            }
        }
        f.flush()?;
    }
    progress("Checking", 0.0);
    if sha256(&part, cancel)? != s.sha256 {
        let _ = std::fs::remove_file(&part);
        bail!("The downloaded file didn't match its checksum, so it was discarded. Try again.");
    }
    let tmp = dir().join(format!("{}.tmp", s.file()));
    if s.kind == Kind::Whisper {
        convert(&part, &tmp, &mut |p| progress("Optimising for this Mac", p))?;
    } else {
        std::io::copy(&mut flate2::read::GzDecoder::new(File::open(&part)?), &mut File::create(&tmp)?)?;
    }
    std::fs::rename(&tmp, path(id))?;
    std::fs::remove_file(&part)?;
    Ok(())
}

pub fn sha256(p: &Path, cancel: &AtomicBool) -> Result<String> {
    let mut f = File::open(p)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        if cancel.load(Ordering::Relaxed) { bail!("cancelled"); }
        let n = f.read(&mut buf)?;
        if n == 0 { break; }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

extern "C" {
    // Exported by the ggml that whisper-rs links in.
    fn ggml_quantize_chunk(ty: i32, src: *const f32, dst: *mut u8, start: i64, nrows: i64, per_row: i64, imatrix: *const f32) -> usize;
}

/// Hyper-parameters, mel filters and vocabulary shared by every large-v3-turbo model.
static HEADER: &[u8] = include_bytes!("../assets/turbo-header.bin");
/// `name<TAB>ggml type<TAB>dims` for each tensor, in file order.
static LAYOUT: &str = include_str!("../assets/turbo-tensors.tsv");

fn hf_name(n: &str) -> String {
    let fixed = match n {
        "encoder.positional_embedding" => "encoder.embed_positions.weight",
        "decoder.positional_embedding" => "decoder.embed_positions.weight",
        "decoder.token_embedding.weight" => "decoder.embed_tokens.weight",
        "encoder.ln_post.weight" => "encoder.layer_norm.weight",
        "encoder.ln_post.bias" => "encoder.layer_norm.bias",
        "decoder.ln.weight" => "decoder.layer_norm.weight",
        "decoder.ln.bias" => "decoder.layer_norm.bias",
        _ => "",
    };
    if !fixed.is_empty() {
        return format!("model.{fixed}");
    }
    let mut s = n.replace(".blocks.", ".layers.");
    for (a, b) in [
        (".cross_attn_ln.", ".encoder_attn_layer_norm."), (".cross_attn.", ".encoder_attn."),
        (".attn_ln.", ".self_attn_layer_norm."), (".attn.", ".self_attn."),
        (".mlp_ln.", ".final_layer_norm."), (".mlp.0.", ".fc1."), (".mlp.2.", ".fc2."),
        (".query.", ".q_proj."), (".key.", ".k_proj."), (".value.", ".v_proj."), (".out.", ".out_proj."),
    ] {
        s = s.replace(a, b);
    }
    format!("model.{s}")
}

fn half_to_f32(h: u16) -> f32 {
    let (s, e, m) = ((h >> 15) as u32, ((h >> 10) & 31) as i32, (h & 1023) as f32);
    let v = match e { 0 => m * 2f32.powi(-24), 31 => f32::INFINITY, _ => (1.0 + m / 1024.0) * 2f32.powi(e - 15) };
    if s == 1 { -v } else { v }
}
fn f32_to_half(v: f32) -> u16 {
    let s = ((v.to_bits() >> 16) & 0x8000) as u16;
    let a = v.abs();
    if a >= 65504.0 { return s | 0x7bff; }
    if a < 6.103_515_6e-5 { return s | (a * 16_777_216.0).round() as u16; }
    let e = ((a.to_bits() >> 23) as i32) - 127;
    let m = ((a / 2f32.powi(e) - 1.0) * 1024.0).round() as u16;
    s | ((((e + 15) as u16) << 10) + m)
}

/// Turn the publisher's safetensors file into a 5-bit whisper.cpp model.
pub fn convert(src: &Path, dst: &Path, progress: &mut dyn FnMut(f32)) -> Result<()> {
    let mut f = File::open(src)?;
    let mut n = [0u8; 8];
    f.read_exact(&mut n)?;
    let hlen = u64::from_le_bytes(n);
    if hlen > 50_000_000 { bail!("Not a safetensors file"); }
    let mut hj = vec![0u8; hlen as usize];
    f.read_exact(&mut hj)?;
    let index: HashMap<String, serde_json::Value> = serde_json::from_slice(&hj)?;
    let base = 8 + hlen;
    let mut out = BufWriter::with_capacity(1 << 20, File::create(dst)?);
    out.write_all(HEADER)?;
    let rows: Vec<&str> = LAYOUT.lines().filter(|l| !l.is_empty()).collect();
    for (i, line) in rows.iter().enumerate() {
        let c: Vec<&str> = line.split('\t').collect();
        let (name, ty) = (c[0], c[1].parse::<i32>()?);
        let dims: Vec<i32> = c[2].split(',').map(|d| d.parse()).collect::<Result<_, _>>()?;
        let count: usize = dims.iter().map(|d| *d as usize).product();
        let t = index.get(&hf_name(name)).ok_or_else(|| anyhow!("Tensor missing: {name}"))?;
        let off: Vec<u64> = serde_json::from_value(t["data_offsets"].clone())?;
        let mut raw = vec![0u8; (off[1] - off[0]) as usize];
        f.seek(SeekFrom::Start(base + off[0]))?;
        f.read_exact(&mut raw)?;
        let v: Vec<f32> = match t["dtype"].as_str() {
            Some("BF16") => raw.chunks_exact(2).map(|b| f32::from_bits((u16::from_le_bytes([b[0], b[1]]) as u32) << 16)).collect(),
            Some("F16") => raw.chunks_exact(2).map(|b| half_to_f32(u16::from_le_bytes([b[0], b[1]]))).collect(),
            Some("F32") => raw.chunks_exact(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect(),
            other => bail!("Unsupported weights: {other:?}"),
        };
        if v.len() != count { bail!("Tensor {name} has the wrong size"); }
        out.write_all(&(dims.len() as i32).to_le_bytes())?;
        out.write_all(&(name.len() as i32).to_le_bytes())?;
        out.write_all(&ty.to_le_bytes())?;
        for d in &dims { out.write_all(&d.to_le_bytes())?; }
        out.write_all(name.as_bytes())?;
        match ty {
            0 => for x in &v { out.write_all(&x.to_le_bytes())?; },
            1 => for x in &v { out.write_all(&f32_to_half(*x).to_le_bytes())?; },
            _ => {
                let per_row = dims[0] as i64;
                let mut q = vec![0u8; count * 4];
                let bytes = unsafe { ggml_quantize_chunk(ty, v.as_ptr(), q.as_mut_ptr(), 0, count as i64 / per_row, per_row, std::ptr::null()) };
                out.write_all(&q[..bytes])?;
            }
        }
        progress((i + 1) as f32 / rows.len() as f32);
    }
    out.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn half_round_trips() {
        for v in [0.0f32, 1.0, -2.5, 0.000_01, 0.333_251_95, 1000.0] {
            assert!((half_to_f32(f32_to_half(v)) - v).abs() <= v.abs() * 0.001 + 1e-7, "{v}");
        }
    }
    #[test]
    fn names_map() {
        assert_eq!(hf_name("decoder.blocks.3.cross_attn.query.weight"), "model.decoder.layers.3.encoder_attn.q_proj.weight");
        assert_eq!(hf_name("encoder.blocks.0.attn_ln.bias"), "model.encoder.layers.0.self_attn_layer_norm.bias");
        assert_eq!(hf_name("encoder.blocks.0.mlp.2.weight"), "model.encoder.layers.0.fc2.weight");
    }
}
