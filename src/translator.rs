// Exactly two bundled offline translation languages. No online transport.
#[derive(Clone, Default)]
pub struct ResultView {
    pub output: String,
    pub status: String,
    pub busy: bool,
}
pub fn language_name(code: &str) -> &'static str {
    match code {
        "en" => "Английский",
        "ru" => "Русский",
        _ => "—",
    }
}
pub fn swap(source: &mut String, target: &mut String) {
    std::mem::swap(source, target)
}
pub fn validate(source: &str, target: &str, text: &str) -> Result<(), String> {
    if text.trim().is_empty() {
        return Err("Введи или вставь текст.".into());
    }
    if !matches!((source, target), ("en", "ru") | ("ru", "en")) {
        return Err("Выбери русский или английский язык.".into());
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn two_directions() {
        let (mut a, mut b) = ("en".to_string(), "ru".to_string());
        assert!(validate(&a, &b, "Hello").is_ok());
        swap(&mut a, &mut b);
        assert_eq!((&*a, &*b), ("ru", "en"));
        assert!(validate(&a, &b, "Привет").is_ok());
        assert!(validate("fr", "ru", "Bonjour").is_err());
        assert!(validate("ru", "ru", "Привет").is_err());
        assert!(validate("ru", "en", "").is_err());
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ClipboardMode {
    Both,
    System,
    Off,
}
impl ClipboardMode {
    pub fn next(self) -> Self {
        match self {
            Self::Both => Self::System,
            Self::System => Self::Off,
            Self::Off => Self::Both,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Both => "Оба направления",
            Self::System => "В язык Windows",
            Self::Off => "Выкл.",
        }
    }
    pub fn path() -> std::path::PathBuf {
        crate::offline::default_dir().with_file_name("clipboard-translation.ini")
    }
    pub fn load() -> Self {
        match std::fs::read_to_string(Self::path())
            .unwrap_or_default()
            .trim()
        {
            "system" => Self::System,
            "both" => Self::Both,
            _ => Self::Off,
        }
    }
    pub fn save(self) {
        let _ = std::fs::write(
            Self::path(),
            match self {
                Self::Both => "both",
                Self::System => "system",
                Self::Off => "off",
            },
        );
    }
}
pub fn clipboard_pair(
    text: &str,
    mode: ClipboardMode,
    system: Option<&str>,
) -> Option<(&'static str, &'static str)> {
    if (!text.contains(char::is_whitespace)
        && text.chars().any(|c| c.is_ascii_digit())
        && text.chars().any(|c| c.is_alphabetic()))
        || mode == ClipboardMode::Off
        || text.chars().count() > 500
        || text.trim().len() < 3
        || text.contains("://")
        || text.starts_with("C:\\")
        || text.starts_with("https:")
        || text.contains('@')
    {
        return None;
    }
    let mut ru = 0;
    let mut en = 0;
    let mut other = 0;
    for c in text.chars().filter(|c| c.is_alphabetic()) {
        if ('\u{0400}'..='\u{04ff}').contains(&c) {
            ru += 1
        } else if c.is_ascii_alphabetic() {
            en += 1
        } else {
            other += 1
        }
    }
    if ru + en < 3 || other > 0 {
        return None;
    }
    let pair = if ru > 0 && ru >= en * 2 {
        ("ru", "en")
    } else if en > 0 && en >= ru * 2 {
        ("en", "ru")
    } else {
        return None;
    };
    if mode == ClipboardMode::System && system != Some(pair.1) {
        return None;
    }
    Some(pair)
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum JobKind {
    Manual,
    Clipboard,
}
#[derive(Clone)]
pub struct Job {
    pub kind: JobKind,
    pub id: u64,
    pub source: String,
    pub target: String,
    pub text: String,
}
#[derive(Clone)]
pub struct ClipResult {
    pub job: Job,
    pub output: String,
}
use std::sync::{
    atomic::{AtomicU64, Ordering},
    mpsc, Arc, Mutex,
};
pub struct Worker {
    tx: mpsc::Sender<Job>,
    manual_gen: Arc<AtomicU64>,
    clip_gen: Arc<AtomicU64>,
    pub revision: Arc<AtomicU64>,
    pub result: Arc<Mutex<ResultView>>,
    pub clipboard: Arc<Mutex<Option<ClipResult>>>,
}
impl Worker {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel::<Job>();
        let manual_gen = Arc::new(AtomicU64::new(0));
        let clip_gen = Arc::new(AtomicU64::new(0));
        let revision = Arc::new(AtomicU64::new(0));
        let result = Arc::new(Mutex::new(ResultView::default()));
        let clipboard = Arc::new(Mutex::new(None));
        let (m, c, r, o, rev) = (
            manual_gen.clone(),
            clip_gen.clone(),
            result.clone(),
            clipboard.clone(),
            revision.clone(),
        );
        std::thread::spawn(move || {
            let root = crate::offline::default_dir();
            let runtime = std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|d| d.join("onnxruntime.dll")))
                .unwrap_or_else(|| "onnxruntime.dll".into());
            let mut cache = crate::offline::EngineCache::default();
            let mut pending: [Option<Job>; 2] = [None, None];
            let index = |kind| if kind == JobKind::Manual { 0 } else { 1 };
            loop {
                if pending.iter().all(Option::is_none) {
                    match rx.recv_timeout(std::time::Duration::from_secs(12)) {
                        Ok(j) => {
                            let i = index(j.kind);
                            pending[i] = Some(j)
                        }
                        Err(mpsc::RecvTimeoutError::Timeout) => {
                            cache.clear();
                            continue;
                        }
                        Err(_) => break,
                    }
                }
                while let Ok(j) = rx.try_recv() {
                    let i = index(j.kind);
                    pending[i] = Some(j)
                }
                let job = pending[0].take().or_else(|| pending[1].take()).unwrap();
                let gen = if job.kind == JobKind::Manual { &m } else { &c };
                let current = || gen.load(Ordering::Acquire) == job.id;
                if !current() {
                    continue;
                }
                let status = |status: String| {
                    if job.kind == JobKind::Manual && current() {
                        if let Ok(mut a) = r.lock() {
                            if current() {
                                a.status = status;
                                a.busy = true;
                                rev.fetch_add(1, Ordering::Release);
                            }
                        }
                    }
                };
                let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    crate::offline::translate_cached(
                        &root,
                        &runtime,
                        &job.source,
                        &job.target,
                        &job.text,
                        status,
                        || !current(),
                        &mut cache,
                    )
                }))
                .unwrap_or_else(|_| {
                    cache.clear();
                    Err("Локальный движок не смог завершить перевод.".into())
                });
                if current() {
                    if job.kind == JobKind::Manual {
                        if let Ok(mut a) = r.lock() {
                            if current() {
                                *a = match out {
                                    Ok(output) => ResultView {
                                        output,
                                        ..Default::default()
                                    },
                                    Err(status) => ResultView {
                                        status,
                                        ..Default::default()
                                    },
                                };
                                rev.fetch_add(1, Ordering::Release);
                            }
                        }
                    } else if let Ok(output) = out {
                        if let Ok(mut a) = o.lock() {
                            if current() {
                                *a = Some(ClipResult { job, output });
                            }
                        }
                    }
                }
            }
        });
        Self {
            tx,
            manual_gen,
            clip_gen,
            revision,
            result,
            clipboard,
        }
    }
    pub fn invalidate(&self, kind: JobKind) -> u64 {
        let gen = if kind == JobKind::Manual {
            &self.manual_gen
        } else {
            &self.clip_gen
        };
        gen.fetch_add(1, Ordering::AcqRel) + 1
    }
    pub fn current(&self, kind: JobKind) -> u64 {
        (if kind == JobKind::Manual {
            &self.manual_gen
        } else {
            &self.clip_gen
        })
        .load(Ordering::Acquire)
    }
    pub fn submit(&self, job: Job) {
        let _ = self.tx.send(job);
    }
}
#[cfg(test)]
mod clip_tests {
    use super::*;
    #[test]
    fn clipboard_both() {
        assert_eq!(
            clipboard_pair("Привет, как дела?", ClipboardMode::Both, Some("ru")),
            Some(("ru", "en"))
        );
        assert_eq!(
            clipboard_pair("How are you?", ClipboardMode::Both, Some("en")),
            Some(("en", "ru"))
        );
        assert_eq!(
            clipboard_pair("Hello", ClipboardMode::System, Some("en")),
            None
        );
        assert_eq!(
            clipboard_pair("Hello", ClipboardMode::System, Some("ru")),
            Some(("en", "ru"))
        );
        assert_eq!(
            clipboard_pair("https://example.com", ClipboardMode::Both, None),
            None
        );
        assert_eq!(
            clipboard_pair("MySecret123", ClipboardMode::Both, None),
            None
        );
        assert_eq!(clipboard_pair("Привет", ClipboardMode::Off, None), None);
    }
}
