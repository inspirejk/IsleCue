// Foreground-game frame counts are derived from PresentMon's ETW Present events,
// partitioned by PID and swap chain. No monitor-refresh or GPU-load guess.
#[derive(Default)]
struct Frames {
    columns: Option<(usize, usize, usize)>,
    chains: std::collections::HashMap<u64, (u32, f64)>,
}
impl Frames {
    fn push(&mut self, line: &str, pid: u32) -> Option<bool> {
        let line = line.trim().trim_start_matches('\u{feff}');
        let field = |value: &str| value.trim().trim_matches('"').trim().to_string();
        let first = line
            .split(',')
            .next()
            .unwrap_or("")
            .trim()
            .trim_matches('"');
        if first.eq_ignore_ascii_case("Application") || first.eq_ignore_ascii_case("ProcessID") {
            // PresentMon 2.6.1 --v1_metrics emits "msBetweenPresents"; other
            // console reports use "MsBetweenPresents". Match the schema, not its casing.
            let index = |label: &str| {
                line.split(',')
                    .position(|v| field(v).eq_ignore_ascii_case(label))
            };
            self.columns = index("ProcessID")
                .zip(index("SwapChainAddress"))
                .zip(index("MsBetweenPresents"))
                .map(|((a, b), c)| (a, b, c));
            return Some(self.columns.is_some());
        }
        let (pid_ix, chain_ix, ms_ix) = self.columns?;
        if line.contains('"') {
            let fields = crate::metrics::csv(line);
            let get = |i: usize| fields.get(i).map(String::as_str);
            self.push_values(get(pid_ix), get(chain_ix), get(ms_ix), pid);
        } else {
            // Fixed indices are small; allocation-free for the common case.
            self.push_values(
                line.split(',').nth(pid_ix),
                line.split(',').nth(chain_ix),
                line.split(',').nth(ms_ix),
                pid,
            );
        }
        None
    }
    fn push_values(
        &mut self,
        found: Option<&str>,
        chain: Option<&str>,
        ms: Option<&str>,
        pid: u32,
    ) {
        if found.and_then(|v| v.trim().parse::<u32>().ok()) != Some(pid) {
            return;
        }
        let Some(ms) = ms
            .and_then(|v| v.trim().parse::<f64>().ok())
            .filter(|v| (0.20..=1000.).contains(v))
        else {
            return;
        };
        let Some(chain) = chain.and_then(|v| {
            u64::from_str_radix(
                v.trim().trim_start_matches("0x").trim_start_matches("0X"),
                16,
            )
            .ok()
        }) else {
            return;
        };
        if self.chains.len() >= 24 && !self.chains.contains_key(&chain) {
            return;
        }
        let entry = self.chains.entry(chain).or_default();
        entry.0 += 1;
        entry.1 += ms;
    }
    fn sample(&mut self) -> Option<u32> {
        let (n, time) = self
            .chains
            .drain()
            .map(|(_, v)| v)
            .filter(|(n, _)| *n >= 2)
            .max_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)))?;
        Some((1000. * f64::from(n) / time).round().max(1.) as u32)
    }
}

#[cfg(windows)]
mod imp {
    use super::Frames;
    use crate::native::Stats;
    use std::{
        io::{BufRead, BufReader, Read},
        os::windows::process::CommandExt,
        path::{Path, PathBuf},
        process::{Child, Command, Stdio},
        sync::{
            mpsc::{self, Receiver, RecvTimeoutError, Sender},
            Arc, Mutex,
        },
        thread::{self, JoinHandle},
        time::{Duration, Instant},
    };
    const HIDDEN_LOW: u32 = 0x08000000 | 0x00004000;
    const IDLE: &str = "Открой игру для замера FPS";
    const WAIT: &str = "Ожидаю поток PresentMon";
    const WAIT_DATA: &str = "PresentMon подключён, жду кадры";
    const NO_STREAM: &str = "PresentMon не отдал таблицу FPS";
    const NO_FRAMES: &str = "Таблица есть, но кадров активной игры нет";
    const BAD_FORMAT: &str = "PresentMon прислал неизвестный формат FPS";
    const MISSING: &str = "Не найден PresentMon.exe";
    const NO_ACCESS: &str = "Windows не дала доступ к замеру FPS";
    const FAILED: &str = "PresentMon не запустился";
    const INTEGRITY: &str = "PresentMon не прошёл проверку SHA-256";
    fn trusted(path: &Path) -> bool {
        path.is_absolute()
            && crate::security::verify_file(path, 980320, crate::security::PRESENTMON_SHA256)
                .unwrap_or(false)
    }

    pub struct Monitor {
        tx: Option<Sender<u32>>,
        worker: Option<JoinHandle<()>>,
        pub pid: u32,
    }
    impl Monitor {
        pub fn new(dir: PathBuf, stats: Arc<Mutex<Stats>>) -> Self {
            let (tx, rx) = mpsc::channel();
            let worker = thread::spawn(move || supervise(dir.join("PresentMon.exe"), rx, stats));
            Self {
                tx: Some(tx),
                worker: Some(worker),
                pid: 0,
            }
        }
        pub fn target(&mut self, pid: u32) {
            if self.pid == pid {
                return;
            }
            self.pid = pid;
            if let Some(tx) = &self.tx {
                let _ = tx.send(pid);
            }
        }
        pub fn stop(&mut self) {
            self.tx.take();
            if let Some(w) = self.worker.take() {
                let _ = w.join();
            }
        }
    }
    impl Drop for Monitor {
        fn drop(&mut self) {
            self.stop();
        }
    }

    fn state(stats: &Mutex<Stats>, pid: u32, status: &'static str) {
        if let Ok(mut s) = stats.lock() {
            s.fps_pid = pid;
            s.fps = None;
            s.fps_at = None;
            s.fps_status = status;
        }
    }
    struct Capture {
        child: Child,
        out: JoinHandle<()>,
        err: JoinHandle<String>,
        started: Instant,
    }
    fn spawn(
        path: &Path,
        session: &str,
        pid: u32,
        stats: &Arc<Mutex<Stats>>,
    ) -> std::io::Result<Capture> {
        let mut child = Command::new(path)
            .args([
                "--process_id",
                &pid.to_string(),
                "--output_stdout",
                "--no_console_stats",
                "--v1_metrics",
                "--no_track_gpu",
                "--no_track_input",
                // Keep display tracking enabled for Vulkan and other presents that
                // rely on the Windows graphics pipeline rather than DXGI events.
                "--session_name",
                session,
                "--stop_existing_session",
                "--terminate_on_proc_exit",
            ])
            .creation_flags(HIDDEN_LOW)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let out = child.stdout.take().unwrap();
        let err = child.stderr.take().unwrap();
        let d = stats.clone();
        let out = thread::spawn(move || {
            let mut raw = Vec::with_capacity(1024);
            let mut reader = BufReader::new(out);
            let mut last = Instant::now();
            let mut frames = Frames::default();
            loop {
                raw.clear();
                if !matches!(reader.read_until(b'\n',&mut raw),Ok(n) if n>0) {
                    break;
                }
                if let Some(schema) = frames.push(&String::from_utf8_lossy(&raw), pid) {
                    if let Ok(mut s) = d.lock() {
                        if s.fps_pid == pid {
                            s.fps_status = if schema { WAIT_DATA } else { BAD_FORMAT };
                        }
                    }
                }
                if last.elapsed() >= Duration::from_millis(700) {
                    last = Instant::now();
                    if let Some(v) = frames.sample() {
                        if let Ok(mut s) = d.lock() {
                            if s.fps_pid == pid {
                                s.fps = Some(v);
                                s.fps_at = Some(last);
                            }
                        }
                    }
                }
            }
        });
        let err = thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = err.take(8192).read_to_end(&mut bytes);
            String::from_utf8_lossy(&bytes).into_owned()
        });
        Ok(Capture {
            child,
            out,
            err,
            started: Instant::now(),
        })
    }

    fn stop_trace(path: &Path, session: &str) {
        if !trusted(path) {
            return;
        }
        let Ok(mut clean) = Command::new(path)
            .args(["--session_name", session, "--terminate_existing_session"])
            .creation_flags(HIDDEN_LOW)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        else {
            return;
        };
        let t = Instant::now();
        while t.elapsed() < Duration::from_millis(650) {
            if matches!(clean.try_wait(), Ok(Some(_))) {
                return;
            }
            thread::sleep(Duration::from_millis(30));
        }
        let _ = clean.kill();
        let _ = clean.wait();
    }
    fn finish(mut c: Capture, path: &Path, session: &str, aborted: bool) -> String {
        if aborted {
            stop_trace(path, session);
            let _ = c.child.kill();
        }
        let _ = c.child.wait();
        let _ = c.out.join();
        c.err.join().unwrap_or_default()
    }

    fn supervise(path: PathBuf, rx: Receiver<u32>, stats: Arc<Mutex<Stats>>) {
        // Only this named capture can be stopped; other PresentMon sessions are left alone.
        let session = format!("IsleCue-FPS-{}", std::process::id());
        let mut wanted = 0;
        let mut capture: Option<Capture> = None;
        let mut retry = Instant::now();
        state(&stats, 0, IDLE);
        loop {
            let request = if wanted == 0 {
                rx.recv().map_err(|_| RecvTimeoutError::Disconnected)
            } else {
                rx.recv_timeout(Duration::from_millis(250))
            };
            match request {
                Ok(mut pid) => {
                    // Drop superseded focus transitions, e.g. rapid Alt+Tab.
                    for newer in rx.try_iter() {
                        pid = newer;
                    }
                    if pid != wanted {
                        if let Some(c) = capture.take() {
                            let _ = finish(c, &path, &session, true);
                        }
                        wanted = pid;
                        retry = Instant::now() + Duration::from_millis(320);
                        state(&stats, wanted, if wanted == 0 { IDLE } else { WAIT });
                    }
                }
                Err(RecvTimeoutError::Disconnected) => {
                    if let Some(c) = capture.take() {
                        let _ = finish(c, &path, &session, true);
                    }
                    return;
                }
                Err(RecvTimeoutError::Timeout) => {}
            }
            if wanted == 0 {
                continue;
            }
            if let Some(c) = capture.as_mut() {
                if c.started.elapsed() >= Duration::from_secs(6) {
                    if let Ok(mut s) = stats.lock() {
                        if s.fps_pid == wanted && s.fps_at.is_none() {
                            if s.fps_status == WAIT {
                                s.fps_status = NO_STREAM;
                            } else if s.fps_status == WAIT_DATA {
                                s.fps_status = NO_FRAMES;
                            }
                        }
                    }
                }
                if !matches!(c.child.try_wait(), Ok(None)) {
                    let c = capture.take().unwrap();
                    let err = finish(c, &path, &session, false).to_ascii_lowercase();
                    state(
                        &stats,
                        wanted,
                        if err.contains("access denied")
                            || err.contains("access is denied")
                            || err.contains("performance log users")
                            || err.contains("administrator")
                        {
                            NO_ACCESS
                        } else {
                            FAILED
                        },
                    );
                    retry = Instant::now() + Duration::from_secs(6);
                }
            } else if Instant::now() >= retry {
                if !path.is_file() {
                    state(&stats, wanted, MISSING);
                    retry = Instant::now() + Duration::from_secs(10);
                    continue;
                }
                if !trusted(&path) {
                    state(&stats, wanted, INTEGRITY);
                    retry = Instant::now() + Duration::from_secs(10);
                    continue;
                }
                state(&stats, wanted, WAIT);
                match spawn(&path, &session, wanted, &stats) {
                    Ok(c) => capture = Some(c),
                    Err(e) => {
                        state(
                            &stats,
                            wanted,
                            if matches!(e.raw_os_error(), Some(5 | 740)) {
                                NO_ACCESS
                            } else {
                                FAILED
                            },
                        );
                        retry = Instant::now() + Duration::from_secs(6);
                    }
                }
            }
        }
    }
}
#[cfg(windows)]
pub use imp::Monitor;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filters_active_pid_and_uses_busiest_swap_chain() {
        let mut f = Frames::default();
        for row in [
            "\u{feff}Application,ProcessID,SwapChainAddress,MsBetweenPresents",
            "dota2.exe,2,0xa,4.166",
            "dota2.exe,2,0xa,4.166",
            "dota2.exe,2,0xa,4.166",
            "dota2.exe,1,0xa,1",
            "dota2.exe,2,0xb,1",
            "dota2.exe,2,0xa,0",
            "\"game, renamed.exe\",2,0xa,4.166",
        ] {
            f.push(row, 2);
        }
        assert_eq!(f.sample(), Some(240));
        assert_eq!(f.sample(), None);
    }
    #[test]
    fn reads_exact_presentmon_2_6_1_legacy_csv() {
        let mut f = Frames::default();
        let header="Application,ProcessID,SwapChainAddress,Runtime,SyncInterval,PresentFlags,Dropped,TimeInSeconds,msInPresentAPI,msBetweenPresents,AllowsTearing,PresentMode,msUntilRenderComplete,msUntilDisplayed,msBetweenDisplayChange,msFlipDelay";
        assert_eq!(f.push(header, 4242), Some(true));
        for row in [
            "dota2.exe,4242,0xAABB,DXGI,0,0,0,1.2000,0.1,5.0,1,Hardware,0.5,2.0,5.0,0",
            "dota2.exe,4242,0xAABB,DXGI,0,0,0,1.2050,0.1,5.0,1,Hardware,0.5,2.0,5.0,0",
        ] {
            f.push(row, 4242);
        }
        assert_eq!(f.sample(), Some(200));
        assert_eq!(
            f.push(
                "\"application\", processid, swapchainaddress, MSBETWEENPRESENTS",
                4242
            ),
            Some(true)
        );
        assert_eq!(
            f.push("Application,ProcessID,SwapChainAddress,FrameTime", 4242),
            Some(false)
        );
    }
    #[test]
    fn handles_empty_and_invalid_output() {
        let mut f = Frames::default();
        for row in [
            "warning: ETW access denied",
            "Application,SwapChainAddress,ProcessID,MsBetweenPresents",
            "fake.exe,0x0,5,NaN",
            "fake.exe,0x0,5,20",
            "fake.exe,0x0,4,20",
        ] {
            f.push(row, 5);
        }
        assert_eq!(f.sample(), None);
    }
}
