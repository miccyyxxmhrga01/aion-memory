use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use sha2::{Digest, Sha256};

pub const MODEL_DIR: &str = "potion-base-8M";
pub const REVISION_PREFIX: &str = "bf8b056651a2";

const EXPECTED_FILES: &[(&str, &str)] = &[
    (
        "config.json",
        "2a6ac0e9aaa356a68a5688070db78fc3a464fefe85d2f06a1905ce3718687553",
    ),
    (
        "tokenizer.json",
        "e67e803f624fb4d67dea1c730d06e1067e1b14d830e2c2202569e3ef0f70bb50",
    ),
    (
        "model.safetensors",
        "f65d0f325faadc1e121c319e2faa41170d3fa07d8c89abd48ca5358d9a223de2",
    ),
];

pub struct StaticModel {
    vocab: HashMap<String, usize>,
    dim: usize,
    rows: usize,
    weights: Vec<f32>,
}

impl StaticModel {
    /// Load a Model2Vec StaticModel from a directory containing `tokenizer.json` and `model.safetensors`.
    pub fn from_dir(dir: &Path) -> Option<Self> {
        let tok_bytes = fs::read(dir.join("tokenizer.json")).ok()?;
        let vocab = parse_vocab(&tok_bytes)?;
        let st_bytes = fs::read(dir.join("model.safetensors")).ok()?;
        let (rows, dim, weights) = parse_safetensors_f32(&st_bytes, "embeddings")?;
        if rows == 0 || dim == 0 || weights.len() != rows * dim {
            return None;
        }
        Some(Self {
            vocab,
            dim,
            rows,
            weights,
        })
    }

    pub fn tokenize(&self, text: &str) -> Vec<usize> {
        let mut ids = Vec::new();
        for token in split_basic_tokens(text) {
            if let Some(&id) = self.vocab.get(&token) {
                if id < self.rows {
                    ids.push(id);
                }
                continue;
            }
            // Greedy longest-prefix WordPiece match.
            let chars: Vec<char> = token.chars().collect();
            let mut start = 0usize;
            let mut sub_ids = Vec::new();
            let mut ok = true;
            while start < chars.len() {
                let mut end = chars.len();
                let mut found = None;
                while end > start {
                    let mut cand = String::new();
                    if start > 0 {
                        cand.push_str("##");
                    }
                    for &c in &chars[start..end] {
                        cand.push(c);
                    }
                    if let Some(&id) = self.vocab.get(&cand) {
                        if id < self.rows {
                            found = Some(id);
                            break;
                        }
                    }
                    end -= 1;
                }
                if let Some(id) = found {
                    sub_ids.push(id);
                    start = end;
                } else {
                    ok = false;
                    break;
                }
            }
            if ok {
                ids.extend(sub_ids);
            }
        }
        ids
    }

    pub fn encode(&self, text: &str) -> Vec<f32> {
        let mut out = vec![0.0_f32; self.dim];
        let ids = self.tokenize(text);
        if ids.is_empty() {
            return out;
        }
        for id in &ids {
            let off = id * self.dim;
            let row = &self.weights[off..off + self.dim];
            for (dst, &val) in out.iter_mut().zip(row.iter()) {
                *dst += val;
            }
        }
        let inv_n = 1.0_f32 / ids.len() as f32;
        let mut norm_sq = 0.0_f32;
        for v in &mut out {
            *v *= inv_n;
            norm_sq += *v * *v;
        }
        let norm = norm_sq.sqrt();
        if norm > 1e-8 {
            let inv = 1.0_f32 / norm;
            for v in &mut out {
                *v *= inv;
            }
        }
        out
    }

    pub fn cosine(a: &[f32], b: &[f32]) -> f32 {
        a.iter().zip(b.iter()).map(|(x, y)| x * y).sum()
    }
}

fn split_basic_tokens(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for ch in text.chars() {
        if ch.is_whitespace() || ch.is_control() {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        } else if ch.is_ascii_punctuation() {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            out.push(ch.to_string());
        } else {
            for lc in ch.to_lowercase() {
                cur.push(lc);
            }
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn parse_vocab(bytes: &[u8]) -> Option<HashMap<String, usize>> {
    let val: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    let vocab_obj = val.get("model")?.get("vocab")?.as_object()?;
    let mut map = HashMap::with_capacity(vocab_obj.len());
    for (k, v) in vocab_obj {
        if let Some(id) = v.as_u64() {
            map.insert(k.clone(), id as usize);
        }
    }
    if map.is_empty() {
        None
    } else {
        Some(map)
    }
}

pub(crate) fn parse_safetensors_f32(
    bytes: &[u8],
    tensor_name: &str,
) -> Option<(usize, usize, Vec<f32>)> {
    if bytes.len() < 8 {
        return None;
    }
    let header_len = u64::from_le_bytes(bytes[..8].try_into().ok()?) as usize;
    let data_start = 8usize.checked_add(header_len)?;
    if data_start > bytes.len() {
        return None;
    }
    let header: serde_json::Value = serde_json::from_slice(&bytes[8..data_start]).ok()?;
    let info = header.get(tensor_name)?;
    if info.get("dtype")?.as_str()? != "F32" {
        return None;
    }
    let shape = info.get("shape")?.as_array()?;
    if shape.len() != 2 {
        return None;
    }
    let rows = shape[0].as_u64()? as usize;
    let dim = shape[1].as_u64()? as usize;
    let offsets = info.get("data_offsets")?.as_array()?;
    let start = offsets.first()?.as_u64()? as usize;
    let end = offsets.get(1)?.as_u64()? as usize;
    let slice = bytes.get(data_start.checked_add(start)?..data_start.checked_add(end)?)?;
    if slice.len() != rows.checked_mul(dim)?.checked_mul(4)? {
        return None;
    }
    let mut weights = Vec::with_capacity(rows * dim);
    for chunk in slice.chunks_exact(4) {
        weights.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
    }
    Some((rows, dim, weights))
}

pub fn model_location() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|_| std::env::var("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .unwrap_or_else(|_| PathBuf::from("."));
    base.join("Aion")
        .join("models")
        .join(MODEL_DIR)
        .join(REVISION_PREFIX)
}

fn sha256_file_hex(path: &Path) -> Option<String> {
    let meta = fs::symlink_metadata(path).ok()?;
    if !meta.is_file() || meta.file_type().is_symlink() {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    let digest = Sha256::digest(&bytes);
    let mut out = String::with_capacity(64);
    for b in digest {
        out.push_str(&format!("{b:02x}"));
    }
    Some(out)
}

fn verify_model_dir(dir: &Path) -> bool {
    EXPECTED_FILES
        .iter()
        .all(|&(name, expected)| sha256_file_hex(&dir.join(name)).as_deref() == Some(expected))
}

static MODEL_CACHE: OnceLock<Mutex<Option<(PathBuf, StaticModel)>>> = OnceLock::new();

pub fn is_available() -> bool {
    let dir = model_location();
    EXPECTED_FILES.iter().all(|&(name, _)| dir.join(name).is_file())
}

fn with_model<T>(f: impl FnOnce(&StaticModel) -> T) -> Option<T> {
    let dir = model_location();
    let cache = MODEL_CACHE.get_or_init(|| Mutex::new(None));
    let mut guard = cache.lock().ok()?;
    if let Some((ref loaded_dir, ref model)) = *guard {
        if loaded_dir == &dir {
            return Some(f(model));
        }
    }
    if !verify_model_dir(&dir) {
        return None;
    }
    let model = StaticModel::from_dir(&dir)?;
    *guard = Some((dir, model));
    guard.as_ref().map(|(_, m)| f(m))
}

/// Compute cosine similarity between `query` and each document using the offline Potion-8M model.
/// Returns `None` if the optional model is not installed or fails verification.
pub fn similarities(query: &str, documents: &[String]) -> Option<Vec<f32>> {
    if documents.is_empty() {
        return Some(Vec::new());
    }
    with_model(|model| {
        let qv = model.encode(query);
        documents
            .iter()
            .map(|doc| {
                let dv = model.encode(doc);
                StaticModel::cosine(&qv, &dv)
            })
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_synthetic_safetensors_and_encodes_normalized() {
        let header = r#"{"embeddings":{"dtype":"F32","shape":[3,2],"data_offsets":[0,24]}}"#;
        let mut buf = Vec::new();
        buf.extend_from_slice(&(header.len() as u64).to_le_bytes());
        buf.extend_from_slice(header.as_bytes());
        for v in [1.0_f32, 0.0, 0.0, 1.0, 0.5, 0.5] {
            buf.extend_from_slice(&v.to_le_bytes());
        }
        let (rows, dim, weights) = parse_safetensors_f32(&buf, "embeddings").unwrap();
        assert_eq!((rows, dim), (3, 2));
        let mut vocab = HashMap::new();
        vocab.insert("hello".into(), 0);
        vocab.insert("world".into(), 1);
        vocab.insert("##s".into(), 2);
        let model = StaticModel {
            vocab,
            dim,
            rows,
            weights,
        };
        assert_eq!(model.tokenize("Hello, worlds!"), vec![0, 1, 2]);
        let v1 = model.encode("hello");
        let v2 = model.encode("hello world");
        assert!((StaticModel::cosine(&v1, &v1) - 1.0).abs() < 1e-5);
        assert!(StaticModel::cosine(&v1, &v2) > 0.6);
    }

    #[test]
    fn live_potion_model_smoke_if_installed() {
        if !is_available() {
            return;
        }
        let docs = vec![
            "Rust uses very little RAM and CPU on laptops.".to_string(),
            "Chocolate cake baking recipe with sugar and butter.".to_string(),
        ];
        let scores = similarities("lightweight low memory desktop app", &docs).unwrap();
        assert_eq!(scores.len(), 2);
        assert!(scores[0] > scores[1], "scores={scores:?}");
    }
}
