//! Speech model files: where they live, how they are fetched, and how the
//! Hinglish model is converted locally from its publisher's original weights.
use anyhow::{anyhow, bail, Context, Result};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

pub const HINGLISH: &str = "hinglish";
pub const MULTI: &str = "multilingual";

pub struct Spec {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    pub source: &'static str,
    pub file: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
    pub download_bytes: u64,
    pub convert: bool,
}

pub static SPECS: &[Spec] = &[
    Spec {
        id: HINGLISH,
        name: "Hinglish + English",
        about: "Understands Hindi, English and both mixed. Writes in Roman letters.",
        source: "Oriserve Whisper-Hindi2Hinglish-Apex · Apache 2.0",
        file: "hinglish-apex-q5_0.bin",
        url: "https://huggingface.co/Oriserve/Whisper-Hindi2Hinglish-Apex/resolve/f3214eed20b4e4d4144e739982d911f87b9cb223/model.safetensors",
        sha256: "5560830fe8fa09b8cdf1b5926d0cc39a2586eadaad685d809e156432c4ebca80",
        download_bytes: 1_617_825_448,
        convert: true,
    },
    Spec {
        id: MULTI,
        name: "Hindi (हिन्दी) + English",
        about: "Writes Hindi in Devanagari and English in English.",
        source: "OpenAI Whisper large-v3-turbo · MIT",
        file: "ggml-large-v3-turbo-q5_0.bin",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-large-v3-turbo-q5_0.bin",
        sha256: "394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2",
        download_bytes: 574_041_195,
        convert: false,
    },
];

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
    dir().join(spec(id).map(|s| s.file).unwrap_or("none"))
}

/// Download (resumable), verify against the pinned hash, convert if needed, then move into place.
pub fn install(id: &str, cancel: &AtomicBool, progress: &mut dyn FnMut(&str, f32)) -> Result<()> {
    let s = spec(id).ok_or_else(|| anyhow!("Unknown model"))?;
    let part = dir().join(format!("{}.part", s.id));
    let mut have = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    if have > s.download_bytes {
        std::fs::remove_file(&part)?;
        have = 0;
    }
    if have < s.download_bytes {
        let mut req = ureq::get(s.url);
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
            if have - last > 4_000_000 {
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
    if s.convert {
        let tmp = dir().join(format!("{}.tmp", s.file));
        convert(&part, &tmp, &mut |p| progress("Optimising for this Mac", p))?;
        std::fs::rename(&tmp, path(id))?;
        std::fs::remove_file(&part)?;
    } else {
        std::fs::rename(&part, path(id))?;
    }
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
