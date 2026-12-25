// CPU-only ONNX inference inside IsleCue; no HTTP server, Python or helper executable.
use ort::{session::Session, value::Tensor};
use sha1::Sha1;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::OnceLock,
};
use tokenizers::Tokenizer;

#[derive(Clone, Debug)]
pub struct FileSpec {
    path: String,
    bytes: u64,
    sha256: Option<String>,
    git_sha1: Option<String>,
}
#[derive(Clone, Debug)]
pub struct Model {
    pub pair: String,
    files: Vec<FileSpec>,
}
static CATALOG: OnceLock<Vec<Model>> = OnceLock::new();
pub fn catalog() -> &'static [Model] {
    CATALOG.get_or_init(|| {
        let raw: serde_json::Value = serde_json::from_str(include_str!("offline_models.json"))
            .expect("bundled model catalog");
        raw.as_array()
            .unwrap()
            .iter()
            .filter_map(|m| {
                let files = m["files"]
                    .as_array()?
                    .iter()
                    .filter_map(|f| {
                        Some(FileSpec {
                            path: f["path"].as_str()?.into(),
                            bytes: f["bytes"].as_u64()?,
                            sha256: f["sha256"].as_str().map(str::to_owned),
                            git_sha1: f["git_sha1"].as_str().map(str::to_owned),
                        })
                    })
                    .collect::<Vec<_>>();
                if files.len() != 4 {
                    return None;
                }
                Some(Model {
                    pair: m["pair"].as_str()?.into(),
                    files,
                })
            })
            .collect()
    })
}
fn exact(src: &str, tgt: &str) -> Option<&'static Model> {
    let p = format!("{src}-{tgt}");
    catalog().iter().find(|m| m.pair == p)
}
pub fn plan(src: &str, tgt: &str) -> Option<Vec<&'static Model>> {
    if src == tgt {
        return Some(vec![]);
    }
    if let Some(m) = exact(src, tgt) {
        return Some(vec![m]);
    }
    if src != "en" && tgt != "en" {
        Some(vec![exact(src, "en")?, exact("en", tgt)?])
    } else {
        None
    }
}
pub fn default_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.join("models")))
        .unwrap_or_else(|| "models".into())
}
fn expected(path: &Path, f: &FileSpec) -> bool {
    fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() == f.bytes)
}
pub fn missing_bytes(root: &Path, src: &str, tgt: &str) -> Option<u64> {
    Some(
        plan(src, tgt)?
            .iter()
            .map(|m| {
                m.files
                    .iter()
                    .filter(|f| !expected(&root.join(&m.pair).join(&f.path), f))
                    .map(|f| f.bytes)
                    .sum::<u64>()
            })
            .sum(),
    )
}
fn verify(path: &Path, f: &FileSpec) -> Result<bool, String> {
    if !expected(path, f) {
        return Ok(false);
    }
    let mut file = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut b = [0u8; 65536];
    if let Some(hash) = &f.sha256 {
        let mut sha = Sha256::new();
        loop {
            let n = file.read(&mut b).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            sha.update(&b[..n]);
        }
        Ok(format!("{:x}", sha.finalize()) == *hash)
    } else if let Some(hash) = &f.git_sha1 {
        let mut sha = Sha1::new();
        sha.update(format!("blob {}\0", f.bytes).as_bytes());
        loop {
            let n = file.read(&mut b).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            sha.update(&b[..n]);
        }
        Ok(format!("{:x}", sha.finalize()) == *hash)
    } else {
        Ok(false)
    }
}
// Everything needed for inference must already be next to the application.
// Hash each bundled direction once per process and never use a network fallback.
static VERIFIED: OnceLock<std::sync::Mutex<std::collections::HashSet<PathBuf>>> = OnceLock::new();
pub fn prepare(
    root: &Path,
    model: &Model,
    mut status: impl FnMut(String),
) -> Result<PathBuf, String> {
    let dir = root.join(&model.pair);
    if !model.files.iter().all(|f| expected(&dir.join(&f.path), f)) {
        return Err(format!(
            "Не найдена модель {}. Запусти Install-TranslationModels.cmd.",
            model.pair
        ));
    }
    let set = VERIFIED.get_or_init(Default::default);
    if set
        .lock()
        .map_err(|_| "Не удалось проверить модель.")?
        .contains(&dir)
    {
        return Ok(dir);
    }
    status(format!("Проверяю модель {}…", model.pair));
    for f in &model.files {
        if !verify(&dir.join(&f.path), f)? {
            return Err(format!(
                "Модель {} повреждена. Запусти Install-TranslationModels.cmd.",
                model.pair
            ));
        }
    }
    set.lock()
        .map_err(|_| "Не удалось сохранить проверку.")?
        .insert(dir.clone());
    Ok(dir)
}
static ORT_INIT: OnceLock<Result<(), String>> = OnceLock::new();
fn init(runtime: &Path) -> Result<(), String> {
    ORT_INIT
        .get_or_init(|| {
            if !runtime.is_file() {
                return Err("Не найдена библиотека ONNX Runtime рядом с островком.".into());
            }
            #[cfg(windows)]
            {
                use crate::security::{verify_file, ONNX_SHA256, ONNX_SHARED_SHA256};
                if !runtime.is_absolute()
                    || !verify_file(runtime, 12418080, ONNX_SHA256).unwrap_or(false)
                    || !verify_file(
                        &runtime.with_file_name("onnxruntime_providers_shared.dll"),
                        22064,
                        ONNX_SHARED_SHA256,
                    )
                    .unwrap_or(false)
                {
                    return Err("Библиотеки ONNX Runtime не прошли проверку SHA-256.".into());
                }
            }
            std::panic::catch_unwind(|| {
                ort::init_from(runtime.to_string_lossy())
                    .with_name("IsleCue Offline")
                    .commit()
                    .map(|_| ())
                    .map_err(|e| e.to_string())
            })
            .unwrap_or_else(|_| {
                Err("Не удалось загрузить ONNX Runtime. Проверь библиотеки Windows VC++.".into())
            })
        })
        .clone()
}
fn err(e: impl std::fmt::Display) -> String {
    format!("Ошибка локальной модели: {e}")
        .chars()
        .take(300)
        .collect()
}
pub struct Engine {
    tok: Tokenizer,
    enc: Session,
    dec: Session,
    start: i64,
    eos: i64,
    pad: i64,
}
impl Engine {
    fn load(dir: &Path) -> Result<Self, String> {
        let cfg: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(dir.join("config.json")).map_err(err)?)
                .map_err(err)?;
        let start = cfg["decoder_start_token_id"]
            .as_i64()
            .ok_or("Нет decoder_start_token_id.")?;
        let eos = cfg["eos_token_id"].as_i64().ok_or("Нет eos_token_id.")?;
        let pad = cfg["pad_token_id"].as_i64().unwrap_or(start);
        let raw = fs::read_to_string(dir.join("tokenizer.json")).map_err(err)?;
        let mut json: serde_json::Value = serde_json::from_str(&raw).map_err(err)?;
        // Transformers.js exports a null precompiled SentencePiece map and string unk id.
        // Normalize these representations for the Rust tokenizers parser before constructing it.
        if json["normalizer"]["type"] == "Precompiled"
            && json["normalizer"]["precompiled_charsmap"].is_null()
        {
            json["normalizer"] = serde_json::json!({"type":"NFKC"});
        }
        if json["model"]["type"] == "Unigram" {
            let unknown = json["added_tokens"]
                .as_array()
                .and_then(|a| {
                    a.iter()
                        .find(|t| t["content"] == "<unk>")
                        .and_then(|t| t["id"].as_u64())
                })
                .or_else(|| {
                    json["model"]["unk_id"]
                        .as_str()
                        .and_then(|v| v.parse().ok())
                });
            if let Some(id) = unknown {
                json["model"]["unk_id"] = serde_json::json!(id);
            }
        }
        fn normalize_meta(v: &mut serde_json::Value) {
            if let Some(obj) = v.as_object_mut() {
                if obj.get("type").and_then(|t| t.as_str()) == Some("Metaspace")
                    && obj.get("add_prefix_space").and_then(|v| v.as_bool()) == Some(false)
                    && !obj.contains_key("prepend_scheme")
                {
                    obj.insert("prepend_scheme".into(), serde_json::json!("never"));
                }
                for value in obj.values_mut() {
                    normalize_meta(value);
                }
            } else if let Some(a) = v.as_array_mut() {
                for value in a {
                    normalize_meta(value);
                }
            }
        }
        normalize_meta(&mut json);
        let tok = Tokenizer::from_bytes(serde_json::to_vec(&json).map_err(err)?).map_err(err)?;
        drop(json);
        drop(raw);
        let enc = Session::builder()
            .map_err(err)?
            .with_intra_threads(2)
            .map_err(err)?
            .with_inter_threads(1)
            .map_err(err)?
            .commit_from_file(dir.join("onnx/encoder_model_quantized.onnx"))
            .map_err(err)?;
        let dec = Session::builder()
            .map_err(err)?
            .with_intra_threads(2)
            .map_err(err)?
            .with_inter_threads(1)
            .map_err(err)?
            .commit_from_file(dir.join("onnx/decoder_model_quantized.onnx"))
            .map_err(err)?;
        Ok(Self {
            tok,
            enc,
            dec,
            start,
            eos,
            pad,
        })
    }
    fn translate(&mut self, text: &str, cancel: &impl Fn() -> bool) -> Result<String, String> {
        let Self {
            tok,
            enc,
            dec,
            start,
            eos,
            pad,
        } = self;
        let (start, eos, pad) = (*start, *eos, *pad);
        let mut output = vec![];
        // Short independent pieces keep CPU latency and decoder memory bounded.
        for line in text.lines() {
            if line.trim().is_empty() {
                output.push(String::new());
                continue;
            }
            let mut pieces = Vec::new();
            let mut part = String::new();
            for word in line.split_whitespace() {
                if part.chars().count() + word.chars().count() > 300 && !part.is_empty() {
                    pieces.push(std::mem::take(&mut part));
                }
                if !part.is_empty() {
                    part.push(' ')
                }
                part.push_str(word);
            }
            if !part.is_empty() {
                pieces.push(part)
            }
            let mut translated = vec![];
            for part in pieces {
                if cancel() {
                    return Err("Отменено".into());
                }
                let encoded = tok.encode(part, true).map_err(err)?;
                let mut ids = encoded
                    .get_ids()
                    .iter()
                    .map(|n| i64::from(*n))
                    .collect::<Vec<_>>();
                if ids.last().copied() != Some(eos) {
                    ids.push(eos);
                }
                if ids.len() > 384 {
                    return Err("Слишком длинное слово или фрагмент; разбей текст.".into());
                }
                let mask = vec![1i64; ids.len()];
                let n = ids.len();
                let mut out=enc.run(ort::inputs!["input_ids"=>Tensor::from_array(([1,n],ids)).map_err(err)?,"attention_mask"=>Tensor::from_array(([1,n],mask.clone())).map_err(err)?]).map_err(err)?;
                let hidden = out
                    .remove("last_hidden_state")
                    .ok_or("Модель не вернула encoder state.")?;
                drop(out);
                let mut generated = vec![start];
                let cap = (n * 3 + 20).min(256);
                for _ in 0..cap {
                    if cancel() {
                        return Err("Отменено".into());
                    }
                    let out=dec.run(ort::inputs!["input_ids"=>Tensor::from_array(([1,generated.len()],generated.clone())).map_err(err)?,"encoder_hidden_states"=>&hidden,"encoder_attention_mask"=>Tensor::from_array(([1,n],mask.clone())).map_err(err)?]).map_err(err)?;
                    let logits = out["logits"].try_extract_tensor::<f32>().map_err(err)?;
                    let vocab = *logits.0.last().ok_or("Некорректная форма logits.")? as usize;
                    if vocab == 0 || logits.1.len() < vocab {
                        return Err("Пустой результат модели.".into());
                    }
                    let last = &logits.1[logits.1.len() - vocab..];
                    let next = last
                        .iter()
                        .enumerate()
                        .filter(|(i, v)| **v == **v && *i as i64 != pad)
                        .max_by(|a, b| a.1.total_cmp(b.1))
                        .map(|(i, _)| i as i64)
                        .ok_or("Модель не выбрала токен.")?;
                    if next == eos {
                        break;
                    }
                    generated.push(next);
                }
                let ids = generated
                    .iter()
                    .skip(1)
                    .map(|v| *v as u32)
                    .collect::<Vec<_>>();
                let result = tok.decode(&ids, true).map_err(err)?;
                translated.push(result);
            }
            output.push(translated.join(" "));
        }
        Ok(output.join("\n"))
    }
}
#[derive(Default)]
pub struct EngineCache {
    engine: Option<(String, Engine)>,
}
impl EngineCache {
    pub fn clear(&mut self) {
        self.engine = None;
    }
}
pub fn translate_cached(
    root: &Path,
    runtime: &Path,
    src: &str,
    tgt: &str,
    text: &str,
    mut status: impl FnMut(String),
    cancel: impl Fn() -> bool,
    cache: &mut EngineCache,
) -> Result<String, String> {
    let models = plan(src, tgt).ok_or("Нет модели языковой пары.")?;
    if models.is_empty() {
        return Ok(text.into());
    }
    if cancel() {
        return Err("Отменено".into());
    }
    init(runtime)?;
    let mut data = text.to_owned();
    for model in models {
        if cache
            .engine
            .as_ref()
            .is_none_or(|(pair, _)| pair != &model.pair)
        {
            cache.clear();
            let dir = prepare(root, model, &mut status)?;
            if cancel() {
                return Err("Отменено".into());
            }
            status("Загружаю модель…".into());
            let engine = Engine::load(&dir)?;
            cache.engine = Some((model.pair.clone(), engine));
        }
        if cancel() {
            return Err("Отменено".into());
        }
        status("Перевожу локально…".into());
        data = cache.engine.as_mut().unwrap().1.translate(&data, &cancel)?;
    }
    Ok(data)
}
pub fn translate_local(
    root: &Path,
    runtime: &Path,
    src: &str,
    tgt: &str,
    text: &str,
    status: impl FnMut(String),
) -> Result<(String, Option<String>), String> {
    let mut cache = EngineCache::default();
    translate_cached(root, runtime, src, tgt, text, status, || false, &mut cache)
        .map(|out| (out, Some(src.into())))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_plan() {
        assert_eq!(plan("ru", "en").unwrap().len(), 1);
        assert_eq!(plan("en", "ru").unwrap().len(), 1);
        assert!(plan("ru", "de").is_none());
        assert!(plan("ru", "xx").is_none());
        assert!(missing_bytes(Path::new("/unknown"), "en", "ru").unwrap() > 100_000_000);
    }
    // Integration test using the supplied model directory and runtime (no network access).
    #[test]
    #[ignore]
    fn real_model() {
        let root = PathBuf::from(
            std::env::var_os("ISLECUE_TEST_MODELS").unwrap_or_else(|| "../models".into()),
        );
        let runtime = PathBuf::from(
            std::env::var_os("ISLECUE_TEST_RUNTIME")
                .expect("Set ISLECUE_TEST_RUNTIME to the absolute runtime library path"),
        );
        let (result, _) =
            translate_local(&root, &runtime, "en", "ru", "Hello, how are you?", |s| {
                eprintln!("{s}")
            })
            .unwrap();
        println!("RESULT {result}");
        assert_eq!(result, "Привет, как дела?");
        assert!(result
            .chars()
            .any(|c| ('а'..='я').contains(&c.to_lowercase().next().unwrap_or(c))));
        let (result, _) = translate_local(
            &root,
            &runtime,
            "ru",
            "en",
            "Привет, как дела?",
            |s| eprintln!("{s}"),
        )
        .unwrap();
        println!("RESULT {result}");
        let r = result.to_lowercase();
        assert!(
            r.contains("how") && (r.contains("hello") || r.contains("hi") || r.contains("hey"))
        );
    }
}
