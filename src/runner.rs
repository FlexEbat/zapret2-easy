//! Runs external processes in the background and streams their output to the interface.

use crate::parse::clean_line;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Task {
    Download,
    Sweep,
    ConfCheck,
    Trial,
    ServiceInstall,
    ServiceCtl,
    Update,
    Uninstall,
    Probe,
    SiteCheck,
    SelfCheck,
    SelfUpdate,
    Diagnostics,
    ImportUrl,
    Ssh,
}

impl Task {
    pub fn title(&self, en: bool) -> &'static str {
        match self {
            Task::Download => crate::i18n::tr(en, "Загрузка комплекта", "Downloading the bundle"),
            Task::Sweep => crate::i18n::tr(en, "Подбор стратегий", "Strategy sweep"),
            Task::ConfCheck => crate::i18n::tr(en, "Проверка конфигурации", "Config check"),
            Task::Trial => crate::i18n::tr(en, "Пробный запуск", "Trial run"),
            Task::ServiceInstall => {
                crate::i18n::tr(en, "Установка службы", "Installing the service")
            }
            Task::ServiceCtl => crate::i18n::tr(en, "Управление службой", "Service control"),
            Task::Update => crate::i18n::tr(en, "Обновление", "Update"),
            Task::Uninstall => crate::i18n::tr(en, "Удаление", "Uninstall"),
            Task::Probe => crate::i18n::tr(en, "Проверка состояния", "Status check"),
            Task::SiteCheck => crate::i18n::tr(en, "Проверка сайтов", "Site check"),
            Task::SelfCheck => {
                crate::i18n::tr(en, "Поиск обновлений программы", "Checking for app updates")
            }
            Task::SelfUpdate => crate::i18n::tr(en, "Обновление программы", "Updating the app"),
            Task::Diagnostics => crate::i18n::tr(en, "Сбор диагностики", "Collecting diagnostics"),
            Task::ImportUrl => {
                crate::i18n::tr(en, "Загрузка списка доменов", "Downloading the domain list")
            }
            Task::Ssh => crate::i18n::tr(en, "Команда по SSH", "SSH command"),
        }
    }
}

pub enum Msg {
    Line(Task, String),
    Done(Task, bool),
}

pub struct Runner {
    tx: Sender<Msg>,
    pub rx: Receiver<Msg>,
    child: Arc<Mutex<Option<u32>>>,
    stop_flag: Arc<AtomicBool>,
    pub busy: Option<Task>,
}

impl Runner {
    pub fn new() -> Self {
        let (tx, rx) = channel();
        Self {
            tx,
            rx,
            child: Arc::new(Mutex::new(None)),
            stop_flag: Arc::new(AtomicBool::new(false)),
            busy: None,
        }
    }

    /// Runs a PowerShell script. The script is written to a temporary UTF-8 file with a BOM.
    pub fn run_ps(&mut self, task: Task, script: &str, ctx: &eframe::egui::Context) {
        let path = std::env::temp_dir().join(format!("zapret2-easy-{task:?}.ps1"));
        let mut data = vec![0xEF, 0xBB, 0xBF];
        data.extend_from_slice(script.as_bytes());
        if let Err(e) = std::fs::write(&path, data) {
            let _ = self
                .tx
                .send(Msg::Line(task, format!("Could not write the script: {e}")));
            let _ = self.tx.send(Msg::Done(task, false));
            return;
        }
        let mut cmd = Command::new(if cfg!(windows) {
            "powershell.exe"
        } else {
            "pwsh"
        });
        cmd.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(&path);
        self.spawn(task, cmd, None, ctx);
    }

    /// Starts the strategy sweep in a background thread.
    pub fn run_sweep(&mut self, params: crate::sweep::Params, ctx: &eframe::egui::Context) {
        self.stop_flag.store(false, Ordering::Relaxed);
        self.busy = Some(Task::Sweep);
        let tx = self.tx.clone();
        let flag = self.stop_flag.clone();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let ok = crate::sweep::run(params, tx.clone(), flag, ctx.clone());
            let _ = tx.send(Msg::Done(Task::Sweep, ok));
            ctx.request_repaint();
        });
    }

    /// Runs a script on the router through ssh.exe (key login, no password prompt).
    pub fn run_ssh(
        &mut self,
        task: Task,
        args: &[String],
        script: String,
        ctx: &eframe::egui::Context,
    ) {
        let mut cmd = Command::new("ssh");
        cmd.args(args);
        self.spawn(task, cmd, Some(script), ctx);
    }

    /// Runs any program with arguments.
    pub fn run_program(
        &mut self,
        task: Task,
        program: &str,
        args: &[String],
        cwd: Option<&str>,
        ctx: &eframe::egui::Context,
    ) {
        let mut cmd = Command::new(program);
        cmd.args(args);
        if let Some(c) = cwd {
            cmd.current_dir(c);
        }
        self.spawn(task, cmd, None, ctx);
    }

    fn spawn(
        &mut self,
        task: Task,
        mut cmd: Command,
        stdin: Option<String>,
        ctx: &eframe::egui::Context,
    ) {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
        cmd.stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        });

        let mut child: Child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                let _ = self
                    .tx
                    .send(Msg::Line(task, format!("Could not start the process: {e}")));
                let _ = self.tx.send(Msg::Done(task, false));
                return;
            }
        };
        if let (Some(text), Some(mut si)) = (stdin, child.stdin.take()) {
            let _ = si.write_all(text.as_bytes());
        }
        *self.child.lock().unwrap() = Some(child.id());
        self.busy = Some(task);

        let out = child.stdout.take();
        let err = child.stderr.take();
        let tx = self.tx.clone();
        let slot = self.child.clone();
        let ctx = ctx.clone();

        thread::spawn(move || {
            let pump = |stream: Option<Box<dyn std::io::Read + Send>>,
                        tx: Sender<Msg>,
                        ctx: eframe::egui::Context| {
                thread::spawn(move || {
                    if let Some(s) = stream {
                        let mut r = BufReader::new(s);
                        let mut buf = Vec::new();
                        while r.read_until(b'\n', &mut buf).unwrap_or(0) > 0 {
                            let line = clean_line(String::from_utf8_lossy(&buf).trim_end());
                            buf.clear();
                            if tx.send(Msg::Line(task, line)).is_err() {
                                break;
                            }
                            ctx.request_repaint();
                        }
                    }
                })
            };
            let h1 = pump(
                out.map(|o| Box::new(o) as Box<dyn std::io::Read + Send>),
                tx.clone(),
                ctx.clone(),
            );
            let h2 = pump(
                err.map(|e| Box::new(e) as Box<dyn std::io::Read + Send>),
                tx.clone(),
                ctx.clone(),
            );
            let status = child.wait();
            let _ = h1.join();
            let _ = h2.join();
            *slot.lock().unwrap() = None;
            let ok = status.map(|s| s.success()).unwrap_or(false);
            let _ = tx.send(Msg::Done(task, ok));
            ctx.request_repaint();
        });
    }

    /// Stops the current process together with its children.
    pub fn stop(&self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        if let Some(pid) = *self.child.lock().unwrap() {
            kill_tree(pid);
        }
    }

    pub fn is_busy(&self) -> bool {
        self.busy.is_some()
    }
}

#[cfg(windows)]
fn kill_tree(pid: u32) {
    use std::os::windows::process::CommandExt;
    let _ = Command::new("taskkill")
        .args(["/PID", &pid.to_string(), "/T", "/F"])
        .creation_flags(0x0800_0000)
        .status();
}

#[cfg(not(windows))]
fn kill_tree(pid: u32) {
    let _ = Command::new("kill").arg(pid.to_string()).status();
}

/// Administrator rights check (Windows only).
pub fn is_admin() -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        Command::new("net")
            .arg("session")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(0x0800_0000)
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Restarts the application with a UAC prompt.
pub fn relaunch_as_admin() {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        if let Ok(exe) = std::env::current_exe() {
            let _ = Command::new("powershell.exe")
                .args(["-NoProfile", "-Command"])
                .arg(format!(
                    "Start-Process -FilePath {} -Verb RunAs",
                    crate::cmds::ps_quote(&exe.to_string_lossy())
                ))
                .creation_flags(0x0800_0000)
                .spawn();
        }
    }
}

/// Opens an SSH terminal window.
pub fn open_ssh_terminal(cmdline: &str) {
    #[cfg(windows)]
    {
        let _ = Command::new("cmd")
            .args(["/C", "start", "SSH", "cmd", "/K", cmdline])
            .spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = Command::new("x-terminal-emulator")
            .args(["-e", cmdline])
            .spawn();
    }
}

/// Opens the file manager with the file selected.
pub fn show_in_folder(path: &str) {
    let _ = Command::new("explorer")
        .arg(format!("/select,{path}"))
        .spawn();
}

// ------------------------------------------------------------------ the sweep on a real machine

#[cfg(windows)]
const NULL: &str = "NUL";
#[cfg(not(windows))]
const NULL: &str = "/dev/null";
#[cfg(windows)]
const CURL: &str = "curl.exe";
#[cfg(not(windows))]
const CURL: &str = "curl";

pub(crate) fn hide(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    #[cfg(not(windows))]
    {
        let _ = cmd;
    }
}

fn curl_ok(domain: &str, http3: bool) -> bool {
    let mut cmd = Command::new(CURL);
    cmd.args(["-s", "-o", NULL, "-4", "--connect-timeout", "4", "-m", "8"]);
    if http3 {
        cmd.arg("--http3-only");
    }
    cmd.arg(format!("https://{domain}/"))
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    hide(&mut cmd);
    cmd.status().map(|s| s.success()).unwrap_or(false)
}

/// Checks all domains in parallel, 32 at a time.
fn test_all_domains(domains: &[String], http3: bool) -> Vec<bool> {
    let mut out = Vec::with_capacity(domains.len());
    for chunk in domains.chunks(32) {
        let part: Vec<bool> = std::thread::scope(|sc| {
            let hs: Vec<_> = chunk
                .iter()
                .map(|d| sc.spawn(move || curl_ok(d, http3)))
                .collect();
            hs.into_iter().map(|h| h.join().unwrap_or(false)).collect()
        });
        out.extend(part);
    }
    out
}

fn curl_has_http3() -> bool {
    let mut cmd = Command::new(CURL);
    cmd.arg("--version")
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    hide(&mut cmd);
    cmd.output()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains("HTTP3"))
        .unwrap_or(false)
}

fn sc(args: &[&str]) -> String {
    let mut cmd = Command::new("sc.exe");
    cmd.args(args).stdout(Stdio::piped()).stderr(Stdio::null());
    hide(&mut cmd);
    cmd.output()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default()
}

fn kill_winws_processes() {
    let mut cmd = Command::new("taskkill");
    cmd.args(["/F", "/IM", "winws2.exe", "/T"])
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    hide(&mut cmd);
    let _ = cmd.status();
}

/// `SweepEnv` backed by `winws2.exe`, `curl.exe` and `sc.exe`.
pub struct RealSweepEnv {
    s: crate::settings::AppSettings,
}

impl RealSweepEnv {
    pub fn new(s: crate::settings::AppSettings) -> Self {
        Self { s }
    }
}

impl crate::sweep::SweepEnv for RealSweepEnv {
    fn winws_exists(&self) -> bool {
        std::path::Path::new(&crate::cmds::winws_exe(&self.s)).exists() || !cfg!(windows)
    }

    fn service_running(&self) -> bool {
        sc(&["query", "winws2"]).contains("RUNNING")
    }

    fn stop_service(&self) {
        sc(&["stop", "winws2"]);
    }

    fn start_service(&self) {
        sc(&["start", "winws2"]);
    }

    fn kill_winws(&self) {
        kill_winws_processes();
    }

    fn has_http3(&self) -> bool {
        curl_has_http3()
    }

    fn test_all(&self, domains: &[String], http3: bool) -> Vec<bool> {
        test_all_domains(domains, http3)
    }

    fn try_strategy(&self, args: &str, quic: bool, domains: &[String]) -> Option<Vec<bool>> {
        let conf = crate::cmds::sweep_conf(&self.s, args, quic);
        let path = std::env::temp_dir().join("zapret2-easy-sweep.conf");
        std::fs::write(&path, conf).ok()?;
        let mut cmd = Command::new(crate::cmds::winws_exe(&self.s));
        cmd.arg(format!("@{}", path.to_string_lossy()))
            .current_dir(crate::cmds::winws_dir(&self.s))
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        hide(&mut cmd);
        let mut child = cmd.spawn().ok()?;
        std::thread::sleep(std::time::Duration::from_millis(1600));
        if let Ok(Some(_)) = child.try_wait() {
            return None;
        }
        let res = test_all_domains(domains, quic);
        let _ = child.kill();
        let _ = child.wait();
        kill_winws_processes();
        Some(res)
    }

    fn pause(&self, secs: u64) {
        std::thread::sleep(std::time::Duration::from_secs(secs));
    }
}
