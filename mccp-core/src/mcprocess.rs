//! Running the owner's Minecraft server: finding Java, working out the
//! command line, and owning the `java` process (its console output, commands
//! typed into it, stop, kill). The admin tool's Server page drives it.
//!
//! The process is started with no window; its output is read on two threads
//! into a [`Console`], and a third thread notices when it exits. Stopping is
//! the server's own `stop` command (it saves the world); killing is the last
//! resort and ends the whole process tree.

use std::{
    collections::VecDeque,
    fs,
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};

use crate::{
    mcserver::{Launch, ServerInfo},
    Error, Result,
};

/// Most console lines kept (older ones are dropped).
pub const CONSOLE_LINES: usize = 5000;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

// -------------------------------------------------------------------- Java ---

/// One Java found on this PC.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JavaInstall {
    /// `...\bin\java.exe`.
    pub path: PathBuf,
    /// "21.0.5" as `java -version` says it.
    pub version: Option<String>,
    /// 8, 17, 21...
    pub major: Option<u32>,
}

impl JavaInstall {
    pub fn label(&self) -> String {
        match &self.version {
            Some(v) => format!("Java {v} · {}", self.path.display()),
            None => format!("Java (unknown version) · {}", self.path.display()),
        }
    }
}

/// Every Java this PC seems to have: `JAVA_HOME`, `PATH`, and the usual
/// install folders (Oracle, Adoptium/Temurin, Microsoft, Zulu, Amazon
/// Corretto, BellSoft, Prism Launcher's downloaded runtimes). Each is asked
/// for its version, so this takes a moment: call it off the UI thread.
pub fn find_java() -> Vec<JavaInstall> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    let exe = if cfg!(windows) { "java.exe" } else { "java" };
    if let Some(home) = std::env::var_os("JAVA_HOME") {
        candidates.push(PathBuf::from(home).join("bin").join(exe));
    }
    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            candidates.push(dir.join(exe));
        }
    }
    let mut roots: Vec<PathBuf> = Vec::new();
    for var in ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"] {
        if let Some(pf) = std::env::var_os(var) {
            let pf = PathBuf::from(pf);
            for vendor in ["Java", "Eclipse Adoptium", "Microsoft", "Zulu", "Amazon Corretto", "BellSoft", "Semeru"] {
                roots.push(pf.join(vendor));
            }
        }
    }
    if let Some(appdata) = std::env::var_os("APPDATA") {
        roots.push(PathBuf::from(appdata).join("PrismLauncher").join("java"));
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        roots.push(PathBuf::from(local).join("Programs").join("PrismLauncher").join("java"));
    }
    for root in roots {
        let Ok(entries) = fs::read_dir(&root) else { continue };
        for entry in entries.flatten() {
            candidates.push(entry.path().join("bin").join(exe));
        }
    }

    let mut found: Vec<JavaInstall> = Vec::new();
    for path in candidates {
        if !path.is_file() {
            continue;
        }
        let real = fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
        if found.iter().any(|j| fs::canonicalize(&j.path).unwrap_or_else(|_| j.path.clone()) == real) {
            continue;
        }
        // Windows' "javapath" shims point at an install already listed.
        if path.to_string_lossy().to_ascii_lowercase().contains("common files\\oracle\\java\\javapath") {
            continue;
        }
        let (version, major) = probe_java(&path).map(|(v, m)| (Some(v), Some(m))).unwrap_or((None, None));
        found.push(JavaInstall { path, version, major });
    }
    // Newest first.
    found.sort_by_key(|j| std::cmp::Reverse(j.major.unwrap_or(0)));
    found
}

/// Ask a java for its version (`java -version` writes to stderr).
pub fn probe_java(java: &Path) -> Option<(String, u32)> {
    let mut cmd = Command::new(java);
    cmd.arg("-version").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
    no_window(&mut cmd);
    let mut child = cmd.spawn().ok()?;
    let mut err = String::new();
    child.stderr.take()?.take(64 * 1024).read_to_string(&mut err).ok()?;
    let _ = child.wait();
    parse_java_version(&err)
}

/// `openjdk version "21.0.5" 2024-10-15` -> ("21.0.5", 21); `"1.8.0_402"` -> 8.
pub fn parse_java_version(text: &str) -> Option<(String, u32)> {
    let line = text.lines().find(|l| l.contains(" version \""))?;
    let start = line.find('"')? + 1;
    let end = start + line[start..].find('"')?;
    let version = line[start..end].to_owned();
    let mut parts = version.split(['.', '_', '-', '+']);
    let first: u32 = parts.next()?.parse().ok()?;
    let major = if first == 1 { parts.next()?.parse().ok()? } else { first };
    Some((version, major))
}

/// The oldest Java a Minecraft version runs on.
pub fn required_java(minecraft: &str) -> u32 {
    let nums: Vec<u32> = minecraft.split(['.', '-', ' ']).map_while(|p| p.parse().ok()).collect();
    match nums.as_slice() {
        // Year versions (26.1 and on) need Java 25.
        [year, ..] if *year >= 26 => 25,
        [1, minor, rest @ ..] => {
            let patch = rest.first().copied().unwrap_or(0);
            match (*minor, patch) {
                (m, _) if m >= 21 => 21,
                (20, p) if p >= 5 => 21,
                (m, _) if m >= 18 => 17,
                (17, _) => 16,
                _ => 8,
            }
        }
        _ => 8,
    }
}

// ------------------------------------------------------------------ Launch ---

/// How much memory the server gets, in MB (0 = leave it to the JVM / the
/// server's own args file).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Memory {
    pub min_mb: u32,
    pub max_mb: u32,
}

impl Memory {
    fn args(self) -> Vec<String> {
        let mut args = Vec::new();
        if self.min_mb > 0 {
            let min = if self.max_mb > 0 { self.min_mb.min(self.max_mb) } else { self.min_mb };
            args.push(format!("-Xms{min}M"));
        }
        if self.max_mb > 0 {
            args.push(format!("-Xmx{}M", self.max_mb));
        }
        args
    }
}

/// The exact command that starts the server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchPlan {
    pub program: PathBuf,
    pub args: Vec<String>,
    /// The server folder.
    pub cwd: PathBuf,
    /// False when a script starts it and the memory settings can't be passed.
    pub memory_applied: bool,
}

impl LaunchPlan {
    /// The command as one line, for showing.
    pub fn display(&self) -> String {
        let mut s = format!("\"{}\"", self.program.display());
        for a in &self.args {
            s.push(' ');
            if a.contains(' ') {
                s.push_str(&format!("\"{a}\""));
            } else {
                s.push_str(a);
            }
        }
        s
    }
}

/// Work out the command line. Forge and NeoForge's `run.bat` is read for the
/// args file it uses, so the panel can start `java` itself (with the memory
/// settings, and without the script's `pause`). Other scripts run as they are.
pub fn plan_launch(info: &ServerInfo, java: &Path, memory: Memory) -> Result<LaunchPlan> {
    let cwd = info.folder.clone();
    match &info.launch {
        Some(Launch::Jar(jar)) => {
            let mut args = memory.args();
            args.extend(["-jar".to_owned(), jar.clone(), "nogui".to_owned()]);
            Ok(LaunchPlan { program: java.to_path_buf(), args, cwd, memory_applied: true })
        }
        Some(Launch::Script(script)) => {
            let text = fs::read_to_string(cwd.join(script)).unwrap_or_default();
            if let Some(args_file) = script_args_file(&text) {
                if cwd.join(&args_file).is_file() {
                    let mut args = Vec::new();
                    if cwd.join("user_jvm_args.txt").is_file() {
                        args.push("@user_jvm_args.txt".to_owned());
                    }
                    // After the user's args file: the JVM takes the last -Xmx it sees.
                    args.extend(memory.args());
                    args.push(format!("@{args_file}"));
                    args.push("nogui".to_owned());
                    return Ok(LaunchPlan { program: java.to_path_buf(), args, cwd, memory_applied: true });
                }
            }
            let lower = script.to_ascii_lowercase();
            // The full path: Windows may be set not to look in the current folder.
            let script_path = cwd.join(script).to_string_lossy().into_owned();
            if lower.ends_with(".bat") || lower.ends_with(".cmd") {
                Ok(LaunchPlan {
                    program: PathBuf::from("cmd.exe"),
                    args: vec!["/c".to_owned(), script_path],
                    cwd,
                    memory_applied: false,
                })
            } else if lower.ends_with(".ps1") {
                Ok(LaunchPlan {
                    program: PathBuf::from("powershell.exe"),
                    args: vec!["-NoProfile".into(), "-ExecutionPolicy".into(), "Bypass".into(), "-File".into(), script_path],
                    cwd,
                    memory_applied: false,
                })
            } else {
                Err(Error::Invalid(format!("{script} is a shell script, which Windows can't run. Start the server another way.")))
            }
        }
        None => Err(Error::Invalid("Couldn't find how to start this server: no server jar or start script.".into())),
    }
}

/// `@libraries/net/minecraftforge/forge/1.20.1-47.2.0/win_args.txt` from a
/// Forge/NeoForge run script (Windows args preferred).
pub fn script_args_file(script: &str) -> Option<String> {
    let mut found = None;
    for token in script.split_whitespace() {
        let Some(path) = token.strip_prefix('@') else { continue };
        let path = path.trim_matches(['"', '\'']);
        let lower = path.to_ascii_lowercase();
        if lower.starts_with("libraries/") && lower.ends_with("_args.txt") {
            if lower.ends_with("win_args.txt") {
                return Some(path.to_owned());
            }
            found.get_or_insert(path.to_owned());
        }
    }
    found.map(|p| p.replace("unix_args.txt", "win_args.txt"))
}

/// Accept the Minecraft EULA: set `eula=true` in `<server>/eula.txt`,
/// keeping its comments. Only call this after the owner said so.
pub fn accept_eula(server: &Path) -> Result<()> {
    let path = server.join("eula.txt");
    let old = fs::read_to_string(&path).unwrap_or_default();
    let mut out = String::new();
    let mut set = false;
    for line in old.lines() {
        if line.trim_start().to_ascii_lowercase().starts_with("eula") && !line.trim_start().starts_with('#') {
            if !set {
                out.push_str("eula=true\n");
                set = true;
            }
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    if !set {
        if old.is_empty() {
            out.push_str("#By changing the setting below to TRUE you are indicating your agreement to our EULA (https://aka.ms/MinecraftEULA).\n");
        }
        out.push_str("eula=true\n");
    }
    write_replacing(&path, out.as_bytes())
}

/// Write a file the server owns: to a temporary name beside it first, then
/// swapped in, so a crash never leaves half a file.
pub fn write_replacing(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".banada-tmp");
    let tmp = PathBuf::from(tmp);
    fs::write(&tmp, bytes).map_err(|e| Error::io(&tmp, e))?;
    fs::rename(&tmp, path).map_err(|e| Error::io(path, e))
}

// ----------------------------------------------------------------- Console ---

/// Where a console line came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Out,
    Err,
    /// A command the owner (or the panel) typed.
    Input,
    /// The panel's own notes ("Server stopped").
    Panel,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// Counts up from 1 for the life of the process.
    pub seq: u64,
    pub source: Source,
    pub text: String,
    /// The answer to a question the panel asked by itself.
    pub quiet: bool,
}

/// The newest lines of the server's output.
#[derive(Debug, Default)]
pub struct Console {
    lines: VecDeque<Line>,
    next: u64,
}

impl Console {
    pub fn push(&mut self, source: Source, text: impl Into<String>) {
        self.next += 1;
        self.lines.push_back(Line { seq: self.next, source, text: text.into(), quiet: false });
        while self.lines.len() > CONSOLE_LINES {
            self.lines.pop_front();
        }
    }

    pub fn lines(&self) -> impl DoubleEndedIterator<Item = &Line> {
        self.lines.iter()
    }

    /// Lines after `seq`.
    pub fn since(&self, seq: u64) -> Vec<Line> {
        self.lines.iter().filter(|l| l.seq > seq).cloned().collect()
    }

    pub fn last_seq(&self) -> u64 {
        self.next
    }
}

// ----------------------------------------------------------------- Process ---

/// Where the server is in its life.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    /// Started; not yet "Done".
    Starting,
    /// Said "Done (...)! For help, type "help"".
    Running,
    /// `stop` was sent.
    Stopping,
    /// Ended. `crashed`: it ended without being asked to, or with an error code.
    Stopped { code: Option<i32>, crashed: bool },
}

impl State {
    pub fn is_alive(&self) -> bool {
        !matches!(self, State::Stopped { .. })
    }
}

/// Called (from a reader thread) for every new line, e.g. to repaint the window.
pub type OnLine = Arc<dyn Fn(&Line) + Send + Sync>;

/// How long the answer to a quiet question is waited for.
const ASKED_FOR: Duration = Duration::from_secs(5);

/// A question the panel put by itself: the lines that answer it are kept out
/// of sight.
struct Asked {
    at: Instant,
    /// How many lines it may still hide.
    left: u32,
    answers: Box<dyn Fn(&str) -> bool + Send>,
}

struct Shared {
    asked: Mutex<Vec<Asked>>,
    console: Mutex<Console>,
    state: Mutex<State>,
    stop_requested: AtomicBool,
    ended_at: Mutex<Option<Instant>>,
    on_line: OnLine,
}

impl Shared {
    fn note(&self, source: Source, text: String) {
        let quiet = source == Source::Out && self.is_answer(&text);
        let line = {
            let mut console = self.console.lock().unwrap_or_else(|e| e.into_inner());
            console.push(source, text);
            if let Some(last) = console.lines.back_mut() {
                last.quiet = quiet;
            }
            console.lines.back().cloned()
        };
        if let Some(line) = line {
            if source == Source::Out && is_done_line(&line.text) {
                let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
                if *state == State::Starting {
                    *state = State::Running;
                }
            }
            (self.on_line)(&line);
        }
    }
}

impl Shared {
    /// Is this line the answer to a quiet question still waited for?
    fn is_answer(&self, text: &str) -> bool {
        let mut asked = self.asked.lock().unwrap_or_else(|e| e.into_inner());
        asked.retain(|a| a.left > 0 && a.at.elapsed() < ASKED_FOR);
        let Some(found) = asked.iter_mut().find(|a| (a.answers)(text)) else { return false };
        found.left -= 1;
        true
    }
}

/// The running server.
pub struct ServerProcess {
    pid: u32,
    stdin: Mutex<Option<ChildStdin>>,
    shared: Arc<Shared>,
    started: Instant,
    plan: LaunchPlan,
}

/// The line a Minecraft server prints once it is ready.
pub fn is_done_line(line: &str) -> bool {
    line.contains("Done (") && line.contains("For help, type")
}

/// Harmless lines that would flood the console, so it leaves them out. The
/// server still writes them to its own `logs/latest.log`.
///
/// "Player Bob standing on air - force-sending blocks below": Minecraft 26.4
/// says this whenever a player lands from a jump. Only the server's own
/// message counts, not a player saying the same words in chat.
fn is_noise(line: &str) -> bool {
    line.split_once("]: ").is_some_and(|(_, message)| {
        message
            .strip_prefix("Player ")
            .and_then(|rest| rest.trim_end().strip_suffix(" standing on air - force-sending blocks below"))
            .is_some_and(|name| !name.contains(' '))
    })
}

impl ServerProcess {
    /// Start the server. Its output goes to the console, except harmless
    /// flooding ([`is_noise`]); `on_line` hears every line the console gets.
    pub fn start(plan: LaunchPlan, on_line: OnLine) -> Result<ServerProcess> {
        let mut cmd = Command::new(&plan.program);
        cmd.args(&plan.args)
            .current_dir(&plan.cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        no_window(&mut cmd);
        let mut child = cmd.spawn().map_err(|e| {
            Error::Invalid(format!("Couldn't start the server ({}): {e}", plan.program.display()))
        })?;
        let shared = Arc::new(Shared {
            asked: Mutex::new(Vec::new()),
            console: Mutex::new(Console::default()),
            state: Mutex::new(State::Starting),
            stop_requested: AtomicBool::new(false),
            ended_at: Mutex::new(None),
            on_line,
        });
        shared.note(Source::Panel, format!("Starting: {}", plan.display()));
        if let Some(out) = child.stdout.take() {
            read_lines(out, Source::Out, shared.clone());
        }
        if let Some(err) = child.stderr.take() {
            read_lines(err, Source::Err, shared.clone());
        }
        let stdin = child.stdin.take();
        let pid = child.id();
        watch(child, shared.clone());
        Ok(ServerProcess { pid, stdin: Mutex::new(stdin), shared, started: Instant::now(), plan })
    }

    pub fn pid(&self) -> u32 {
        self.pid
    }

    pub fn plan(&self) -> &LaunchPlan {
        &self.plan
    }

    pub fn state(&self) -> State {
        self.shared.state.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// How long it has been up (until it ended).
    pub fn uptime(&self) -> Duration {
        match *self.shared.ended_at.lock().unwrap_or_else(|e| e.into_inner()) {
            Some(end) => end - self.started,
            None => self.started.elapsed(),
        }
    }

    pub fn started(&self) -> Instant {
        self.started
    }

    /// Read the console.
    pub fn with_console<R>(&self, f: impl FnOnce(&Console) -> R) -> R {
        f(&self.shared.console.lock().unwrap_or_else(|e| e.into_inner()))
    }

    /// Add a note of the panel's own to the console.
    pub fn note(&self, text: impl Into<String>) {
        self.shared.note(Source::Panel, text.into());
    }

    /// Put a question the panel asks by itself: neither it nor up to `lines`
    /// lines `answers` accepts are shown in a console that leaves quiet lines
    /// out. The server's own log still has them.
    pub fn ask(&self, command: &str, lines: u32, answers: impl Fn(&str) -> bool + Send + 'static) -> Result<()> {
        self.shared.asked.lock().unwrap_or_else(|e| e.into_inner()).push(Asked { at: Instant::now(), left: lines, answers: Box::new(answers) });
        self.write(command, true)
    }

    /// Type a command into the server's console (no leading `/` needed).
    pub fn send(&self, command: &str) -> Result<()> {
        self.write(command, false)
    }

    fn write(&self, command: &str, quiet: bool) -> Result<()> {
        let command = command.trim().trim_start_matches('/');
        if command.is_empty() {
            return Ok(());
        }
        if !self.state().is_alive() {
            return Err(Error::Invalid("The server isn't running.".into()));
        }
        let mut stdin = self.stdin.lock().unwrap_or_else(|e| e.into_inner());
        let Some(pipe) = stdin.as_mut() else {
            return Err(Error::Invalid("The server's console is closed.".into()));
        };
        pipe.write_all(format!("{command}\n").as_bytes())
            .and_then(|_| pipe.flush())
            .map_err(|e| Error::Invalid(format!("Couldn't send that to the server: {e}")))?;
        if !quiet {
            self.shared.note(Source::Input, format!("> {command}"));
        }
        if command.eq_ignore_ascii_case("stop") {
            self.mark_stopping();
        }
        Ok(())
    }

    fn mark_stopping(&self) {
        self.shared.stop_requested.store(true, Ordering::SeqCst);
        let mut state = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
        if state.is_alive() {
            *state = State::Stopping;
        }
    }

    /// Ask the server to save and stop (its `stop` command).
    pub fn stop(&self) -> Result<()> {
        self.send("stop")
    }

    /// End it now, with everything it started. The world may lose what
    /// wasn't saved.
    pub fn kill(&self) {
        self.mark_stopping();
        self.shared.note(Source::Panel, "Killing the server…".into());
        kill_tree(self.pid);
    }

    /// Stop and wait up to `wait` for it to end; kill it if it won't. Used
    /// when the admin tool closes.
    pub fn shut_down(&self, wait: Duration) {
        if !self.state().is_alive() {
            return;
        }
        let _ = self.stop();
        let until = Instant::now() + wait;
        while Instant::now() < until {
            if !self.state().is_alive() {
                return;
            }
            thread::sleep(Duration::from_millis(100));
        }
        self.kill();
    }
}

fn read_lines(pipe: impl Read + Send + 'static, source: Source, shared: Arc<Shared>) {
    thread::spawn(move || {
        let mut reader = BufReader::new(pipe);
        let mut buf = Vec::new();
        loop {
            buf.clear();
            match reader.read_until(b'\n', &mut buf) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    let text = String::from_utf8_lossy(&buf);
                    let text = text.trim_end_matches(['\r', '\n']);
                    if !is_noise(text) {
                        shared.note(source, text.to_owned());
                    }
                }
            }
        }
    });
}

fn watch(mut child: Child, shared: Arc<Shared>) {
    thread::spawn(move || {
        let status = child.wait();
        // Give the readers a moment to drain the last lines.
        thread::sleep(Duration::from_millis(200));
        let code = status.ok().and_then(|s| s.code());
        let asked = shared.stop_requested.load(Ordering::SeqCst);
        let crashed = !asked || code.is_some_and(|c| c != 0);
        *shared.ended_at.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
        *shared.state.lock().unwrap_or_else(|e| e.into_inner()) = State::Stopped { code, crashed };
        let text = match (crashed, code) {
            (false, _) => "Server stopped.".to_owned(),
            (true, Some(c)) => format!("The server stopped unexpectedly (exit code {c})."),
            (true, None) => "The server stopped unexpectedly.".to_owned(),
        };
        shared.note(Source::Panel, text);
    });
}

/// End a process and its children.
pub fn kill_tree(pid: u32) {
    #[cfg(windows)]
    {
        let mut cmd = Command::new("taskkill");
        cmd.args(["/T", "/F", "/PID", &pid.to_string()]).stdout(Stdio::null()).stderr(Stdio::null());
        no_window(&mut cmd);
        let _ = cmd.status();
    }
    #[cfg(not(windows))]
    {
        let _ = Command::new("kill").args(["-9", &pid.to_string()]).status();
    }
}

fn no_window(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = cmd;
}

/// "2 h 05 min", "4 min 12 s".
pub fn format_duration(d: Duration) -> String {
    let s = d.as_secs();
    match s {
        0..60 => format!("{s} s"),
        60..3600 => format!("{} min {:02} s", s / 60, s % 60),
        3600..86_400 => format!("{} h {:02} min", s / 3600, s % 3600 / 60),
        _ => format!("{} d {} h", s / 86_400, s % 86_400 / 3600),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcserver::{Eula, Loader};

    fn info(folder: &Path, launch: Option<Launch>) -> ServerInfo {
        ServerInfo {
            folder: folder.to_path_buf(),
            loader: Loader::Fabric,
            loader_version: None,
            minecraft_version: None,
            launch,
            jars: Vec::new(),
            scripts: Vec::new(),
            eula: Eula::Accepted,
            properties: None,
            has_mods_folder: true,
            notes: Vec::new(),
        }
    }

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("banada-mcprocess-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn reads_java_versions() {
        let new = "openjdk version \"21.0.5\" 2024-10-15 LTS\nOpenJDK Runtime Environment Temurin-21.0.5+11";
        assert_eq!(parse_java_version(new), Some(("21.0.5".into(), 21)));
        let old = "java version \"1.8.0_402\"\nJava(TM) SE Runtime Environment";
        assert_eq!(parse_java_version(old), Some(("1.8.0_402".into(), 8)));
        assert_eq!(parse_java_version("openjdk version \"17\" 2021-09-14"), Some(("17".into(), 17)));
        assert_eq!(parse_java_version("nothing here"), None);
    }

    #[test]
    fn knows_which_java_minecraft_needs() {
        assert_eq!(required_java("1.12.2"), 8);
        assert_eq!(required_java("1.17.1"), 16);
        assert_eq!(required_java("1.18.2"), 17);
        assert_eq!(required_java("1.20.4"), 17);
        assert_eq!(required_java("1.20.5"), 21);
        assert_eq!(required_java("1.21.1"), 21);
        assert_eq!(required_java("26.1"), 25);
    }

    #[test]
    fn plans_a_jar_launch_with_memory() {
        let dir = temp("jar");
        let plan = plan_launch(&info(&dir, Some(Launch::Jar("server.jar".into()))), Path::new("java"), Memory { min_mb: 1024, max_mb: 4096 }).unwrap();
        assert_eq!(plan.args, ["-Xms1024M", "-Xmx4096M", "-jar", "server.jar", "nogui"]);
        assert!(plan.memory_applied);
        // A minimum above the maximum is capped.
        let plan = plan_launch(&info(&dir, Some(Launch::Jar("s.jar".into()))), Path::new("java"), Memory { min_mb: 8000, max_mb: 4096 }).unwrap();
        assert_eq!(plan.args[0], "-Xms4096M");
        let plan = plan_launch(&info(&dir, Some(Launch::Jar("s.jar".into()))), Path::new("java"), Memory::default()).unwrap();
        assert_eq!(plan.args, ["-jar", "s.jar", "nogui"]);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn runs_forge_through_its_args_file() {
        let dir = temp("forge");
        let args = "libraries/net/minecraftforge/forge/1.20.1-47.2.0/win_args.txt";
        fs::create_dir_all(dir.join(args).parent().unwrap()).unwrap();
        fs::write(dir.join(args), "").unwrap();
        fs::write(dir.join("user_jvm_args.txt"), "# -Xmx4G\n").unwrap();
        fs::write(
            dir.join("run.bat"),
            format!("REM Forge requires a configured set of both JVM and program arguments.\njava @user_jvm_args.txt @{args} %*\npause\n"),
        )
        .unwrap();
        let plan = plan_launch(&info(&dir, Some(Launch::Script("run.bat".into()))), Path::new("java"), Memory { min_mb: 0, max_mb: 6144 }).unwrap();
        assert_eq!(plan.args, ["@user_jvm_args.txt".to_owned(), "-Xmx6144M".into(), format!("@{args}"), "nogui".into()]);
        assert!(plan.memory_applied);

        // A script with no args file runs as it is.
        fs::write(dir.join("start.bat"), "java -jar something.jar\n").unwrap();
        let plan = plan_launch(&info(&dir, Some(Launch::Script("start.bat".into()))), Path::new("java"), Memory::default()).unwrap();
        assert_eq!(plan.program, PathBuf::from("cmd.exe"));
        assert!(!plan.memory_applied);
        assert!(plan_launch(&info(&dir, Some(Launch::Script("run.sh".into()))), Path::new("java"), Memory::default()).is_err());
        assert!(plan_launch(&info(&dir, None), Path::new("java"), Memory::default()).is_err());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn finds_args_file_in_scripts() {
        assert_eq!(
            script_args_file("java @user_jvm_args.txt @libraries/net/neoforged/neoforge/21.1.77/unix_args.txt \"$@\""),
            Some("libraries/net/neoforged/neoforge/21.1.77/win_args.txt".into())
        );
        assert_eq!(script_args_file("java -jar server.jar"), None);
    }

    #[test]
    fn accepts_the_eula_keeping_comments() {
        let dir = temp("eula");
        fs::write(dir.join("eula.txt"), "#By changing the setting below\n#Sat Dec 20\neula=false\n").unwrap();
        accept_eula(&dir).unwrap();
        assert_eq!(fs::read_to_string(dir.join("eula.txt")).unwrap(), "#By changing the setting below\n#Sat Dec 20\neula=true\n");
        let empty = temp("eula-empty");
        accept_eula(&empty).unwrap();
        assert!(fs::read_to_string(empty.join("eula.txt")).unwrap().ends_with("eula=true\n"));
        assert!(!empty.join("eula.txt.banada-tmp").exists());
        let _ = fs::remove_dir_all(dir);
        let _ = fs::remove_dir_all(empty);
    }

    #[test]
    fn console_keeps_the_newest_lines() {
        let mut c = Console::default();
        for i in 0..CONSOLE_LINES + 10 {
            c.push(Source::Out, format!("line {i}"));
        }
        assert_eq!(c.lines().count(), CONSOLE_LINES);
        assert_eq!(c.lines().next().unwrap().text, "line 10");
        assert_eq!(c.since(c.last_seq() - 2).len(), 2);
    }

    #[test]
    fn knows_the_standing_on_air_noise() {
        assert!(is_noise("[00:05:33] [Server thread/INFO]: Player battlefrontmj standing on air - force-sending blocks below"));
        for shown in [
            "[00:05:33] [Server thread/INFO]: <Bob> Player Bob standing on air - force-sending blocks below",
            "[00:05:33] [Server thread/INFO]: [Not Secure] <Bob> standing on air - force-sending blocks below",
            "[00:05:33] [Server thread/INFO]: Player Bob moved too quickly!",
            "[00:05:33] [Server thread/INFO]: Bob joined the game",
            "",
        ] {
            assert!(!is_noise(shown), "{shown}");
        }
    }

    #[test]
    fn formats_durations() {
        assert_eq!(format_duration(Duration::from_secs(5)), "5 s");
        assert_eq!(format_duration(Duration::from_secs(252)), "4 min 12 s");
        assert_eq!(format_duration(Duration::from_secs(7500)), "2 h 05 min");
        assert_eq!(format_duration(Duration::from_secs(90_000)), "1 d 1 h");
    }

    /// A real process: a script that prints the "Done" line, reads one
    /// command and exits, standing in for a server.
    #[cfg(windows)]
    #[test]
    fn runs_a_process_and_talks_to_it() {
        let dir = temp("proc");
        fs::write(
            dir.join("fake.bat"),
            "@echo off\r\necho [Server thread/INFO]: Player Bob standing on air - force-sending blocks below\r\necho [Server thread/INFO]: Done (1.234s)! For help, type \"help\"\r\nset /p CMD=\r\necho got %CMD%\r\nexit /b 0\r\n",
        )
        .unwrap();
        let plan = LaunchPlan { program: "cmd.exe".into(), args: vec!["/c".into(), dir.join("fake.bat").to_string_lossy().into_owned()], cwd: dir.clone(), memory_applied: false };
        let p = ServerProcess::start(plan, Arc::new(|_| {})).unwrap();
        let wait_for = |want: &dyn Fn(&ServerProcess) -> bool| {
            let until = Instant::now() + Duration::from_secs(10);
            while Instant::now() < until && !want(&p) {
                thread::sleep(Duration::from_millis(50));
            }
        };
        wait_for(&|p| p.state() == State::Running);
        assert_eq!(p.state(), State::Running);
        p.stop().unwrap();
        wait_for(&|p| !p.state().is_alive());
        assert_eq!(p.state(), State::Stopped { code: Some(0), crashed: false });
        let text: Vec<String> = p.with_console(|c| c.lines().map(|l| l.text.clone()).collect());
        assert!(text.iter().any(|t| t == "got stop"), "{text:?}");
        assert!(text.iter().any(|t| t == "> stop"));
        assert!(!text.iter().any(|t| t.contains("standing on air")), "{text:?}");
        assert!(p.send("list").is_err());
        let _ = fs::remove_dir_all(dir);
    }

    #[cfg(windows)]
    #[test]
    fn notices_a_crash() {
        let dir = temp("crash");
        fs::write(dir.join("crash.bat"), "@echo off\r\necho boom 1>&2\r\nexit /b 3\r\n").unwrap();
        let plan = LaunchPlan { program: "cmd.exe".into(), args: vec!["/c".into(), dir.join("crash.bat").to_string_lossy().into_owned()], cwd: dir.clone(), memory_applied: false };
        let p = ServerProcess::start(plan, Arc::new(|_| {})).unwrap();
        let until = Instant::now() + Duration::from_secs(10);
        while Instant::now() < until && p.state().is_alive() {
            thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(p.state(), State::Stopped { code: Some(3), crashed: true });
        assert!(p.with_console(|c| c.lines().any(|l| l.source == Source::Err && l.text == "boom ")));
        let _ = fs::remove_dir_all(dir);
    }
}
