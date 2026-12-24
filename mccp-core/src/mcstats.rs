//! How hard the server's process is working (memory, CPU), the local clock
//! for scheduled restarts, and the TPS command for each kind of server.

use std::time::Duration;

use crate::mcserver::Loader;

/// One reading of the process.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    /// Memory in use (working set), bytes.
    pub memory: u64,
    /// CPU time used so far (all threads), for working out a percentage.
    pub cpu_time: Duration,
}

/// CPU use between two samples taken `wall` apart, as a percentage of the
/// whole PC (all cores).
pub fn cpu_percent(before: &Sample, after: &Sample, wall: Duration) -> f32 {
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1) as f32;
    let used = after.cpu_time.saturating_sub(before.cpu_time).as_secs_f32();
    let wall = wall.as_secs_f32();
    if wall <= 0.0 {
        return 0.0;
    }
    (used / wall / cores * 100.0).clamp(0.0, 100.0)
}

/// The command that reports ticks per second, by kind of server
/// (vanilla's `tick query` needs 1.20.3 or newer).
pub fn tps_command(loader: Loader) -> &'static str {
    match loader {
        Loader::NeoForge => "neoforge tps",
        Loader::Forge => "forge tps",
        Loader::Paper => "tps",
        _ => "tick query",
    }
}

/// The process doing the work: `pid` itself, or (when a script started the
/// server) the `java` it started.
pub fn java_pid(pid: u32) -> u32 {
    #[cfg(windows)]
    {
        win::find_child_java(pid).unwrap_or(pid)
    }
    #[cfg(not(windows))]
    {
        pid
    }
}

/// Read a process's memory and CPU time.
pub fn sample(pid: u32) -> Option<Sample> {
    #[cfg(windows)]
    {
        win::sample(pid)
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        None
    }
}

/// The local time of day, as (hour, minute, second).
pub fn local_time() -> (u32, u32, u32) {
    #[cfg(windows)]
    {
        win::local_time()
    }
    #[cfg(not(windows))]
    {
        let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let rem = (secs % 86_400) as u32;
        (rem / 3600, rem % 3600 / 60, rem % 60)
    }
}

/// "05:00" -> (5, 0).
pub fn parse_clock(text: &str) -> Option<(u32, u32)> {
    let (h, m) = text.trim().split_once(':')?;
    let (h, m): (u32, u32) = (h.trim().parse().ok()?, m.trim().parse().ok()?);
    (h < 24 && m < 60).then_some((h, m))
}

/// How long from `now` (h, m, s) until the next `at` (h, m); a full day when
/// it is exactly now.
pub fn until(now: (u32, u32, u32), at: (u32, u32)) -> Duration {
    let now_s = now.0 * 3600 + now.1 * 60 + now.2;
    let at_s = at.0 * 3600 + at.1 * 60;
    let wait = if at_s > now_s { at_s - now_s } else { at_s + 86_400 - now_s };
    Duration::from_secs(u64::from(wait))
}

/// Is a program with this file name running (`java.exe`)? `None` when
/// Windows wouldn't say.
#[cfg(windows)]
pub fn is_running(exe: &str) -> Option<bool> {
    win::is_running(exe)
}

#[cfg(not(windows))]
pub fn is_running(_exe: &str) -> Option<bool> {
    None
}

/// The memory in this PC, in bytes. `None` when it wouldn't say.
pub fn total_memory() -> Option<u64> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
        // SAFETY: the structure is ours, zeroed, with its size set.
        unsafe {
            let mut status: MEMORYSTATUSEX = std::mem::zeroed();
            status.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
            (GlobalMemoryStatusEx(&mut status) != 0).then_some(status.ullTotalPhys)
        }
    }
    #[cfg(not(windows))]
    {
        let text = std::fs::read_to_string("/proc/meminfo").ok()?;
        let kb: u64 = text.lines().find_map(|l| l.strip_prefix("MemTotal:"))?.trim().strip_suffix(" kB")?.parse().ok()?;
        Some(kb * 1024)
    }
}

/// Do these lines say Java ran out of memory?
pub fn out_of_memory<'a>(lines: impl IntoIterator<Item = &'a str>) -> bool {
    lines.into_iter().any(|l| l.contains("java.lang.OutOfMemoryError"))
}

/// Left for Windows and everything else when more memory is suggested.
const KEEP_FOR_PC_MB: u64 = 2048;

/// More memory to start a server with that ran out of `now_mb`: 2 GB more, in
/// whole GB, never past what this PC has less what it needs itself. `None`:
/// there is no more to give.
pub fn more_memory(now_mb: u32, total: u64) -> Option<u32> {
    // A PC of "16 GB" reports a little less: count it as 16.
    let pc_mb = (total as f64 / (1024.0 * 1024.0 * 1024.0)).round() as u64 * 1024;
    let most = pc_mb.saturating_sub(KEEP_FOR_PC_MB) / 1024 * 1024;
    let want = (u64::from(now_mb) / 1024 + 2) * 1024;
    let more = want.min(most);
    (now_mb > 0 && more > u64::from(now_mb)).then_some(more as u32)
}

#[cfg(windows)]
mod win {
    use std::{mem::size_of, time::Duration};

    use windows_sys::Win32::{
        Foundation::{CloseHandle, FILETIME, HANDLE, INVALID_HANDLE_VALUE},
        System::{
            Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS},
            ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
            SystemInformation::GetLocalTime,
            Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
        },
    };

    use super::Sample;

    struct Handle(HANDLE);
    impl Drop for Handle {
        fn drop(&mut self) {
            // SAFETY: the handle came from OpenProcess / CreateToolhelp32Snapshot and is closed once.
            unsafe { CloseHandle(self.0) };
        }
    }

    fn filetime(t: FILETIME) -> Duration {
        let ticks = (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
        Duration::from_nanos(ticks * 100)
    }

    pub fn sample(pid: u32) -> Option<Sample> {
        // SAFETY: plain Win32 calls with owned, zeroed out-structures; the handle is closed by `Handle`.
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h.is_null() {
                return None;
            }
            let h = Handle(h);
            let mut mem: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
            mem.cb = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
            if GetProcessMemoryInfo(h.0, &mut mem, mem.cb) == 0 {
                return None;
            }
            let zero = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
            let (mut created, mut exited, mut kernel, mut user) = (zero, zero, zero, zero);
            if GetProcessTimes(h.0, &mut created, &mut exited, &mut kernel, &mut user) == 0 {
                return None;
            }
            Some(Sample { memory: mem.WorkingSetSize as u64, cpu_time: filetime(kernel) + filetime(user) })
        }
    }

    /// Every process: its id, its parent's id and its program in lowercase.
    fn processes() -> Option<Vec<(u32, u32, String)>> {
        // SAFETY: a ToolHelp snapshot walked with a correctly sized entry; closed by `Handle`.
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap == INVALID_HANDLE_VALUE {
                return None;
            }
            let snap = Handle(snap);
            let mut entry: PROCESSENTRY32W = std::mem::zeroed();
            entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
            let mut out = Vec::new();
            if Process32FirstW(snap.0, &mut entry) != 0 {
                loop {
                    let len = entry.szExeFile.iter().position(|c| *c == 0).unwrap_or(entry.szExeFile.len());
                    let name = String::from_utf16_lossy(&entry.szExeFile[..len]).to_ascii_lowercase();
                    out.push((entry.th32ProcessID, entry.th32ParentProcessID, name));
                    if Process32NextW(snap.0, &mut entry) == 0 {
                        break;
                    }
                }
            }
            Some(out)
        }
    }

    pub fn is_running(exe: &str) -> Option<bool> {
        let exe = exe.to_ascii_lowercase();
        Some(processes()?.iter().any(|(_, _, name)| *name == exe))
    }

    /// A `java.exe` / `javaw.exe` below `pid` (searching a few levels down).
    pub fn find_child_java(pid: u32) -> Option<u32> {
        let procs = processes()?;
        let mut level = vec![pid];
        for _ in 0..4 {
            let children: Vec<&(u32, u32, String)> = procs.iter().filter(|(_, parent, _)| level.contains(parent)).collect();
            if let Some((id, _, _)) = children.iter().find(|(_, _, n)| n == "java.exe" || n == "javaw.exe") {
                return Some(*id);
            }
            level = children.iter().map(|(id, _, _)| *id).collect();
            if level.is_empty() {
                break;
            }
        }
        None
    }

    pub fn local_time() -> (u32, u32, u32) {
        // SAFETY: GetLocalTime fills the structure it is given.
        let t = unsafe {
            let mut t = std::mem::zeroed();
            GetLocalTime(&mut t);
            t
        };
        (u32::from(t.wHour), u32::from(t.wMinute), u32::from(t.wSecond))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn works_out_cpu_percent() {
        let a = Sample { memory: 0, cpu_time: Duration::from_secs(10) };
        let b = Sample { memory: 0, cpu_time: Duration::from_secs(11) };
        let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1) as f32;
        let p = cpu_percent(&a, &b, Duration::from_secs(1));
        assert!((p - 100.0 / cores).abs() < 0.01, "{p}");
        assert_eq!(cpu_percent(&b, &a, Duration::from_secs(1)), 0.0);
    }

    #[test]
    #[cfg(windows)]
    fn sees_which_programs_run() {
        let me = std::env::current_exe().unwrap();
        let name = me.file_name().unwrap().to_string_lossy().to_uppercase();
        assert_eq!(is_running(&name), Some(true));
        assert_eq!(is_running("no-such-program-banada.exe"), Some(false));
    }

    #[test]
    fn more_memory_stays_inside_the_pc() {
        const GB: u64 = 1024 * 1024 * 1024;
        assert_eq!(more_memory(6144, 16 * GB), Some(8192));
        assert_eq!(more_memory(6144, 16 * GB - 200_000_000), Some(8192));
        assert_eq!(more_memory(6144, 8 * GB), None);
        assert_eq!(more_memory(5120, 8 * GB), Some(6144));
        assert_eq!(more_memory(0, 16 * GB), None);
        assert!(out_of_memory(["x", "java.lang.OutOfMemoryError: Java heap space"]));
        assert!(!out_of_memory(["Can't keep up!"]));
    }

    #[test]
    fn reads_clock_times() {
        assert_eq!(parse_clock("05:00"), Some((5, 0)));
        assert_eq!(parse_clock(" 23:59 "), Some((23, 59)));
        assert_eq!(parse_clock("24:00"), None);
        assert_eq!(parse_clock("5"), None);
        assert_eq!(until((4, 0, 0), (5, 0)), Duration::from_secs(3600));
        assert_eq!(until((5, 0, 30), (5, 0)), Duration::from_secs(86_400 - 30));
        assert_eq!(until((23, 0, 0), (1, 0)), Duration::from_secs(7200));
        let (h, m, s) = local_time();
        assert!(h < 24 && m < 60 && s < 61);
    }

    #[cfg(windows)]
    #[test]
    fn samples_this_process() {
        let me = std::process::id();
        let s = sample(me).expect("can read our own process");
        assert!(s.memory > 0);
        assert_eq!(java_pid(me), me, "no java below the test");
        assert_eq!(tps_command(Loader::NeoForge), "neoforge tps");
    }
}
