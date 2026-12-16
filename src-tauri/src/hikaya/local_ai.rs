//! The AI that runs on this computer (ADR 0006): llama.cpp's `llama-server`
//! with Qwen3-4B-Instruct, downloaded once and started on loopback while
//! Hikaya runs. It is offered as a post-processing provider, so cleanup,
//! command mode and summaries use it like any OpenAI-compatible endpoint.

use super::download::{self, Pinned};
use anyhow::{anyhow, bail, Context, Result};
use serde::Serialize;
use specta::Type;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

/// The provider id in Post Processing.
pub const PROVIDER_ID: &str = "hikaya_local";
/// The model name sent in requests; `llama-server` serves one model.
pub const MODEL: &str = "qwen3-4b-instruct-2507";
/// Event with the download's progress.
pub const PROGRESS_EVENT: &str = "hikaya-local-ai-progress";

/// llama.cpp v1.0.0 (build b12359), MIT.
const ENGINE_DIR: &str = "llama-b12359";

#[cfg(windows)]
const ENGINE: Pinned = Pinned {
    url: "https://github.com/ggml-org/llama.cpp/releases/download/b12359/llama-b12359-bin-win-vulkan-x64.zip",
    sha256: "e8d18c6e4210cca87e7307c2ea78363ac8d158e4e1397358ec96ab70b53a0d5e",
    size: 38_090_643,
};
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
const ENGINE: Pinned = Pinned {
    url: "https://github.com/ggml-org/llama.cpp/releases/download/b12359/llama-b12359-bin-ubuntu-x64.tar.gz",
    sha256: "0bc1f091e8916102b6d8f2cf944233a620e90a0f856c72d0ce41150c65c2e72e",
    size: 23_311_084,
};
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
const ENGINE: Pinned = Pinned {
    url: "https://github.com/ggml-org/llama.cpp/releases/download/b12359/llama-b12359-bin-ubuntu-arm64.tar.gz",
    sha256: "dc7aa17a67884619b7223870aca9fd6addbc01717713b04a714add1c31137359",
    size: 18_949_862,
};
/// No build is pinned for other systems; the provider says so.
#[cfg(not(any(windows, target_os = "linux")))]
const ENGINE: Pinned = Pinned {
    url: "",
    sha256: "",
    size: 0,
};

/// Qwen3-4B-Instruct-2507, Q4_K_M (Apache 2.0), at a pinned revision.
const WEIGHTS: Pinned = Pinned {
    url: "https://huggingface.co/unsloth/Qwen3-4B-Instruct-2507-GGUF/resolve/a06e946bb6b655725eafa393f4a9745d460374c9/Qwen3-4B-Instruct-2507-Q4_K_M.gguf",
    sha256: "3605803b982cb64aead44f6c1b2ae36e3acdb41d8e46c8a94c6533bc4c67e597",
    size: 2_497_281_120,
};
const WEIGHTS_FILE: &str = "Qwen3-4B-Instruct-2507-Q4_K_M.gguf";

/// The provider shown in Post Processing. Its address is filled in when the
/// server starts (see [`resolve`]).
pub fn provider() -> crate::settings::PostProcessProvider {
    crate::settings::PostProcessProvider {
        id: PROVIDER_ID.to_string(),
        // Saved in the settings; `super::rename_saved_defaults` updates the
        // label an existing install saved under the old name.
        label: "On this computer (Psst)".to_string(),
        base_url: "http://127.0.0.1/v1".to_string(),
        allow_base_url_edit: false,
        models_endpoint: None,
        supports_structured_output: false,
        api_format: crate::settings::PostProcessApiFormat::OpenAi,
    }
}

/// The provider to call: for the local AI, with the running server's
/// address, starting it first; any other provider unchanged.
pub async fn resolve(
    provider: &crate::settings::PostProcessProvider,
) -> Result<crate::settings::PostProcessProvider, String> {
    if provider.id != PROVIDER_ID {
        return Ok(provider.clone());
    }
    let url = tauri::async_runtime::spawn_blocking(ensure_running)
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("{e:#}"))?;
    let mut local = provider.clone();
    local.base_url = url;
    Ok(local)
}

/// Whether this platform has a pinned engine build.
pub const fn supported() -> bool {
    cfg!(any(windows, target_os = "linux"))
}

/// Context window: a long meeting summary part plus its prompt fits.
const CONTEXT_TOKENS: u32 = 8192;
/// Loading the model can take a while on a slow disk or the CPU.
const START_TIMEOUT: Duration = Duration::from_secs(120);

/// Where everything lives: `<app data>/hikaya-models/local-ai`.
static DIR: OnceLock<PathBuf> = OnceLock::new();
static SERVER: Mutex<Option<Server>> = Mutex::new(None);
static INSTALLING: AtomicBool = AtomicBool::new(false);
/// Set by the Cancel button; the download stops at its next piece.
static CANCEL: AtomicBool = AtomicBool::new(false);
/// Set when the server failed on the GPU, so later starts in this session
/// go straight to the processor.
static CPU_ONLY: AtomicBool = AtomicBool::new(false);

/// All layers on the GPU when there is one, none when it failed.
fn gpu_layers(on_gpu: bool) -> &'static str {
    if on_gpu {
        "999"
    } else {
        "0"
    }
}

struct Server {
    child: Child,
    url: String,
}

/// What the settings screen shows.
#[derive(Clone, Debug, Serialize, Type)]
pub struct LocalAiStatus {
    /// This platform has an engine build.
    pub supported: bool,
    /// The engine and model are downloaded and checked.
    pub installed: bool,
    /// A download is under way.
    pub installing: bool,
    /// The server is up.
    pub running: bool,
    /// Size of the whole download, in bytes.
    pub download_bytes: u64,
}

#[derive(Clone, Serialize, Type)]
pub struct LocalAiProgress {
    pub done: u64,
    pub total: u64,
}

/// Remembers where files go and stops a server left by a crash. Called once
/// at startup.
pub fn init(app_data: &Path) {
    let dir = app_data.join("hikaya-models").join("local-ai");
    let _ = DIR.set(dir);
    if let Err(e) = stop_stale() {
        log::warn!("Could not stop an old local AI server: {e:#}");
    }
}

fn dir() -> Result<&'static PathBuf> {
    DIR.get()
        .ok_or_else(|| anyhow!("the local AI is not set up yet"))
}

fn engine_archive(dir: &Path) -> PathBuf {
    let name = ENGINE.url.rsplit('/').next().unwrap_or("engine");
    dir.join(name)
}

fn weights_path(dir: &Path) -> PathBuf {
    dir.join(WEIGHTS_FILE)
}

/// The `llama-server` binary inside the unpacked engine, wherever the
/// archive put it.
fn server_binary(dir: &Path) -> Option<PathBuf> {
    let name = if cfg!(windows) {
        "llama-server.exe"
    } else {
        "llama-server"
    };
    let mut pending = vec![dir.join(ENGINE_DIR)];
    while let Some(folder) = pending.pop() {
        for entry in std::fs::read_dir(&folder).ok()?.flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else if path.file_name().is_some_and(|n| n == name) {
                return Some(path);
            }
        }
    }
    None
}

fn installed(dir: &Path) -> bool {
    supported()
        && download::is_present(&engine_archive(dir), &ENGINE)
        && server_binary(dir).is_some()
        && download::is_present(&weights_path(dir), &WEIGHTS)
}

pub fn status() -> LocalAiStatus {
    let running = SERVER
        .lock()
        .map(|mut s| s.as_mut().is_some_and(|s| alive(&mut s.child)))
        .unwrap_or(false);
    LocalAiStatus {
        supported: supported(),
        installed: dir().is_ok_and(|d| installed(d)),
        installing: INSTALLING.load(Ordering::SeqCst),
        running,
        download_bytes: ENGINE.size + WEIGHTS.size,
    }
}

/// Clears [`INSTALLING`] however the install ends.
struct Installing;
impl Drop for Installing {
    fn drop(&mut self) {
        INSTALLING.store(false, Ordering::SeqCst);
    }
}

/// Stops a download under way; what arrived is kept, and the next download
/// resumes from it.
pub fn cancel_install() {
    CANCEL.store(true, Ordering::SeqCst);
}

/// Downloads and checks the engine and the model, reporting progress.
/// Returns `false` when the user cancelled it.
pub async fn install(app: &AppHandle) -> Result<bool> {
    match install_files(app).await {
        Ok(()) => Ok(true),
        Err(e) if e.downcast_ref::<download::Cancelled>().is_some() => Ok(false),
        Err(e) => Err(e),
    }
}

async fn install_files(app: &AppHandle) -> Result<()> {
    if !supported() {
        bail!("there is no local AI build for this computer yet");
    }
    if INSTALLING.swap(true, Ordering::SeqCst) {
        bail!("the download is already under way");
    }
    let _installing = Installing;
    CANCEL.store(false, Ordering::SeqCst);
    let dir = dir()?.clone();
    let total = ENGINE.size + WEIGHTS.size;
    let report = |offset: u64| {
        let app = app.clone();
        let mut last = Instant::now() - Duration::from_secs(1);
        move |done: u64, _: u64| -> bool {
            // A few updates a second are enough for a progress bar.
            if last.elapsed() >= Duration::from_millis(250) {
                last = Instant::now();
                let _ = app.emit(
                    PROGRESS_EVENT,
                    LocalAiProgress {
                        done: offset + done,
                        total,
                    },
                );
            }
            !CANCEL.load(Ordering::SeqCst)
        }
    };
    let archive = engine_archive(&dir);
    download::fetch(&ENGINE, &archive, report(0)).await?;
    if server_binary(&dir).is_none() {
        let target = dir.join(ENGINE_DIR);
        download::unpack(&archive, &target)?;
        make_executable(&dir)?;
    }
    download::fetch(&WEIGHTS, &weights_path(&dir), report(ENGINE.size)).await?;
    let _ = app.emit(PROGRESS_EVENT, LocalAiProgress { done: total, total });
    if !installed(&dir) {
        bail!("the download finished but the engine was not found in it");
    }
    Ok(())
}

#[cfg(unix)]
fn make_executable(dir: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    if let Some(binary) = server_binary(dir) {
        std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o755))?;
    }
    Ok(())
}

#[cfg(not(unix))]
fn make_executable(_dir: &Path) -> Result<()> {
    Ok(())
}

fn alive(child: &mut Child) -> bool {
    matches!(child.try_wait(), Ok(None))
}

fn pid_file(dir: &Path) -> PathBuf {
    dir.join("llama-server.pid")
}

/// The server's base URL (`http://127.0.0.1:<port>/v1`), starting it first
/// if needed. Blocks while the model loads.
pub fn ensure_running() -> Result<String> {
    let dir = dir()?;
    if !installed(dir) {
        bail!("the AI on this computer is not downloaded yet (Learning → AI on this computer)");
    }
    let mut server = SERVER
        .lock()
        .map_err(|_| anyhow!("local AI lock poisoned"))?;
    if let Some(running) = server.as_mut() {
        if alive(&mut running.child) {
            return Ok(running.url.clone());
        }
        log::warn!("The local AI server had stopped; starting it again");
    }
    let on_gpu = !CPU_ONLY.load(Ordering::SeqCst);
    let started = match start(dir, on_gpu) {
        Ok(started) => started,
        // A card with too little memory, or a driver the engine cannot use,
        // stops the server while the model loads: try the processor alone.
        Err(e) if on_gpu => {
            log::warn!("The local AI did not start on the GPU ({e:#}); trying the processor");
            CPU_ONLY.store(true, Ordering::SeqCst);
            start(dir, false)?
        }
        Err(e) => return Err(e),
    };
    let url = started.url.clone();
    *server = Some(started);
    Ok(url)
}

fn free_port() -> Result<u16> {
    let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    Ok(listener.local_addr()?.port())
}

fn start(dir: &Path, on_gpu: bool) -> Result<Server> {
    let binary = server_binary(dir).context("llama-server is missing")?;
    let port = free_port()?;
    let log_path = dir.join("llama-server.log");
    let log = std::fs::File::create(&log_path)
        .with_context(|| format!("creating {}", log_path.display()))?;
    let mut command = Command::new(&binary);
    command
        .arg("--model")
        .arg(weights_path(dir))
        .args(["--host", "127.0.0.1", "--port", &port.to_string()])
        .args(["--ctx-size", &CONTEXT_TOKENS.to_string()])
        // On the GPU when there is one, unless it already failed this session.
        .args(["--n-gpu-layers", gpu_layers(on_gpu)])
        .args(["--alias", MODEL])
        .arg("--no-webui")
        .stdin(Stdio::null())
        .stdout(Stdio::from(log.try_clone()?))
        .stderr(Stdio::from(log));
    if let Some(bin_dir) = binary.parent() {
        command.current_dir(bin_dir);
        #[cfg(target_os = "linux")]
        command.env("LD_LIBRARY_PATH", bin_dir);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = command
        .spawn()
        .with_context(|| format!("starting {}", binary.display()))?;
    let _ = std::fs::write(pid_file(dir), child.id().to_string());
    let url = format!("http://127.0.0.1:{port}");
    let began = Instant::now();
    loop {
        if !alive(&mut child) {
            bail!(
                "the local AI server stopped while starting; see {}",
                log_path.display()
            );
        }
        if healthy(&url) {
            log::info!(
                "Local AI ready on port {port} in {:.1} s",
                began.elapsed().as_secs_f64()
            );
            return Ok(Server {
                child,
                url: format!("{url}/v1"),
            });
        }
        if began.elapsed() > START_TIMEOUT {
            let _ = child.kill();
            bail!(
                "the local AI server did not start in {} s; see {}",
                START_TIMEOUT.as_secs(),
                log_path.display()
            );
        }
        std::thread::sleep(Duration::from_millis(300));
    }
}

/// `llama-server` answers 200 on `/health` once the model is loaded.
fn healthy(url: &str) -> bool {
    use std::io::{Read, Write};
    let Some(address) = url.strip_prefix("http://") else {
        return false;
    };
    let Ok(mut stream) = std::net::TcpStream::connect(address) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let request = format!("GET /health HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n");
    if stream.write_all(request.as_bytes()).is_err() {
        return false;
    }
    let mut answer = String::new();
    let _ = stream.read_to_string(&mut answer);
    answer.starts_with("HTTP/1.1 200")
}

/// Stops the server. Called when Hikaya quits.
pub fn shutdown() {
    if let Ok(mut server) = SERVER.lock() {
        if let Some(mut running) = server.take() {
            let _ = running.child.kill();
            let _ = running.child.wait();
        }
    }
    if let Ok(dir) = dir() {
        let _ = std::fs::remove_file(pid_file(dir));
    }
}

/// A server left running by a crash keeps its GPU memory; stop it, but only
/// if that process id is still a `llama-server`.
fn stop_stale() -> Result<()> {
    let dir = dir()?;
    let Ok(text) = std::fs::read_to_string(pid_file(dir)) else {
        return Ok(());
    };
    let _ = std::fs::remove_file(pid_file(dir));
    let pid: u32 = text.trim().parse().context("reading the pid file")?;
    if !is_llama_server(pid) {
        return Ok(());
    }
    log::info!("Stopping a local AI server left running (pid {pid})");
    #[cfg(windows)]
    let status = Command::new("taskkill")
        .args(["/PID", &pid.to_string(), "/F"])
        .creation_flags_no_window()
        .status()?;
    #[cfg(not(windows))]
    let status = Command::new("kill").arg(pid.to_string()).status()?;
    if !status.success() {
        bail!("could not stop process {pid}");
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn is_llama_server(pid: u32) -> bool {
    std::fs::read_to_string(format!("/proc/{pid}/comm")).is_ok_and(|c| c.trim() == "llama-server")
}

#[cfg(windows)]
fn is_llama_server(pid: u32) -> bool {
    Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"])
        .creation_flags_no_window()
        .output()
        .is_ok_and(|out| {
            String::from_utf8_lossy(&out.stdout)
                .to_lowercase()
                .contains("\"llama-server.exe\"")
        })
}

#[cfg(not(any(windows, target_os = "linux")))]
fn is_llama_server(_pid: u32) -> bool {
    false
}

#[cfg(windows)]
trait NoWindow {
    fn creation_flags_no_window(&mut self) -> &mut Self;
}

#[cfg(windows)]
impl NoWindow for Command {
    fn creation_flags_no_window(&mut self) -> &mut Self {
        use std::os::windows::process::CommandExt;
        self.creation_flags(0x0800_0000)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pinned_files_are_complete() {
        if !supported() {
            return;
        }
        for pinned in [ENGINE, WEIGHTS] {
            assert!(pinned.url.starts_with("https://"));
            assert_eq!(pinned.sha256.len(), 64);
            assert!(pinned.sha256.bytes().all(|b| b.is_ascii_hexdigit()));
            assert!(pinned.size > 1_000_000);
        }
        assert!(WEIGHTS.url.ends_with(WEIGHTS_FILE));
        assert!(ENGINE.url.contains(ENGINE_DIR));
    }

    #[test]
    fn the_server_binary_is_found_wherever_the_archive_put_it() {
        let dir = tempfile::tempdir().expect("dir");
        assert!(server_binary(dir.path()).is_none());
        let nested = dir.path().join(ENGINE_DIR).join("build").join("bin");
        std::fs::create_dir_all(&nested).expect("dirs");
        let name = if cfg!(windows) {
            "llama-server.exe"
        } else {
            "llama-server"
        };
        std::fs::write(nested.join(name), b"x").expect("write");
        assert_eq!(server_binary(dir.path()), Some(nested.join(name)));
        assert!(!installed(dir.path()), "nothing downloaded yet");
    }

    #[test]
    fn the_processor_is_the_fallback() {
        assert_eq!(gpu_layers(true), "999");
        assert_eq!(gpu_layers(false), "0");
    }

    #[test]
    fn health_is_false_without_a_server() {
        let port = free_port().expect("port");
        assert!(!healthy(&format!("http://127.0.0.1:{port}")));
    }

    /// Downloads about 2.5 GB, starts the real server and asks it something:
    /// `cargo test --release --lib local_ai -- --ignored`.
    #[test]
    #[ignore = "downloads the engine and the model"]
    fn the_real_server_answers() {
        let home = std::env::var("HIKAYA_LOCAL_AI_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| std::env::temp_dir().join("hikaya-local-ai-test"));
        init(&home);
        let dir = dir().expect("dir").clone();
        tauri::async_runtime::block_on(async {
            download::fetch(&ENGINE, &engine_archive(&dir), |_, _| true)
                .await
                .expect("engine");
            if server_binary(&dir).is_none() {
                download::unpack(&engine_archive(&dir), &dir.join(ENGINE_DIR)).expect("unpack");
                make_executable(&dir).expect("chmod");
            }
            download::fetch(&WEIGHTS, &weights_path(&dir), |_, _| true)
                .await
                .expect("weights");
        });
        let url = ensure_running().expect("server");
        let body = serde_json::json!({
            "model": MODEL,
            "messages": [{"role": "user", "content": "Reply with the single word: bonjour"}],
            "temperature": 0
        });
        let reply: serde_json::Value = tauri::async_runtime::block_on(async {
            reqwest::Client::new()
                .post(format!("{url}/chat/completions"))
                .json(&body)
                .send()
                .await
                .expect("send")
                .json()
                .await
                .expect("json")
        });
        shutdown();
        let text = reply["choices"][0]["message"]["content"]
            .as_str()
            .unwrap_or_default()
            .to_lowercase();
        assert!(text.contains("bonjour"), "{reply}");
    }
}
