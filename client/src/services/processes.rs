//! Which programs are running on this PC.

/// Is a program with this exe name running right now? `None` when Windows
/// wouldn't say.
#[cfg(windows)]
pub fn running(exe: &str) -> Option<bool> {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
        System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS},
    };
    // SAFETY: plain Win32 calls; the snapshot handle is closed below and the
    // entry is a correctly sized, zeroed PROCESSENTRY32W.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE || snapshot.is_null() {
            return None;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut found = false;
        let mut ok = Process32FirstW(snapshot, &mut entry) != 0;
        while ok {
            let len = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
            let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
            if name.eq_ignore_ascii_case(exe) {
                found = true;
                break;
            }
            ok = Process32NextW(snapshot, &mut entry) != 0;
        }
        CloseHandle(snapshot);
        Some(found)
    }
}

/// See above: only Windows is asked.
#[cfg(not(windows))]
pub fn running(_exe: &str) -> Option<bool> {
    None
}

/// A running program: how it was started, and when (Unix seconds).
#[derive(Clone, Debug, PartialEq)]
pub struct Process {
    pub command_line: String,
    pub started: u64,
}

/// The running programs with one of these exe names, as far as Windows lets
/// us see them (the player's own).
#[cfg(windows)]
pub fn list(exes: &[&str]) -> Vec<Process> {
    let wanted = |name: &str| exes.iter().any(|exe| name.eq_ignore_ascii_case(exe));
    ids(wanted).into_iter().filter_map(look_at).collect()
}

/// The full paths of the running programs, as far as Windows says.
#[cfg(windows)]
pub fn paths() -> Vec<String> {
    use windows_sys::Win32::{
        Foundation::CloseHandle,
        System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION},
    };
    ids(|_| true)
        .into_iter()
        .filter_map(|pid| {
            // SAFETY: the handle is checked and closed here; the buffer's real
            // length is passed, and `len` says how much of it was filled.
            unsafe {
                let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
                if process.is_null() {
                    return None;
                }
                let mut buffer = [0u16; 1024];
                let mut len = buffer.len() as u32;
                let read = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, buffer.as_mut_ptr(), &mut len) != 0;
                CloseHandle(process);
                read.then(|| String::from_utf16_lossy(&buffer[..len as usize]))
            }
        })
        .collect()
}

/// Of the wanted programs, those no other wanted one started: a player's first.
#[cfg(windows)]
pub(crate) fn roots(wanted: impl Fn(&str) -> bool) -> Vec<u32> {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
        System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS},
    };
    let mut found = Vec::new();
    // SAFETY: as in `running`.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE || snapshot.is_null() {
            return Vec::new();
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut ok = Process32FirstW(snapshot, &mut entry) != 0;
        while ok {
            let len = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
            if wanted(&String::from_utf16_lossy(&entry.szExeFile[..len])) {
                found.push((entry.th32ProcessID, entry.th32ParentProcessID));
            }
            ok = Process32NextW(snapshot, &mut entry) != 0;
        }
        CloseHandle(snapshot);
    }
    found.iter().filter(|(_, parent)| !found.iter().any(|(pid, _)| pid == parent)).map(|&(pid, _)| pid).collect()
}

/// The ids of the running programs whose exe name is wanted.
#[cfg(windows)]
pub(crate) fn ids(wanted: impl Fn(&str) -> bool) -> Vec<u32> {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
        System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS},
    };
    let mut pids = Vec::new();
    // SAFETY: as in `running`.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE || snapshot.is_null() {
            return Vec::new();
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut ok = Process32FirstW(snapshot, &mut entry) != 0;
        while ok {
            let len = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
            if wanted(&String::from_utf16_lossy(&entry.szExeFile[..len])) {
                pids.push(entry.th32ProcessID);
            }
            ok = Process32NextW(snapshot, &mut entry) != 0;
        }
        CloseHandle(snapshot);
    }
    pids
}

/// See above: only Windows is asked.
#[cfg(not(windows))]
pub fn paths() -> Vec<String> {
    Vec::new()
}

#[cfg(windows)]
fn look_at(pid: u32) -> Option<Process> {
    use windows_sys::{
        Wdk::System::Threading::{NtQueryInformationProcess, ProcessCommandLineInformation},
        Win32::{
            Foundation::{CloseHandle, FILETIME, UNICODE_STRING},
            System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
        },
    };
    // SAFETY: the handle is checked and closed here. The buffer is aligned for
    // UNICODE_STRING (u64s) and its real size is passed; on success Windows
    // puts that struct first, pointing at the text further on in the buffer.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        // The longest command line there can be is 64 KB.
        let mut buffer = vec![0u64; (64 * 1024 + 64) / 8];
        let mut used = 0;
        let size = (buffer.len() * 8) as u32;
        let read = NtQueryInformationProcess(process, ProcessCommandLineInformation, buffer.as_mut_ptr().cast(), size, &mut used);
        let zero = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
        let (mut created, mut exit, mut kernel, mut user) = (zero, zero, zero, zero);
        let timed = GetProcessTimes(process, &mut created, &mut exit, &mut kernel, &mut user) != 0;
        CloseHandle(process);
        if read < 0 || !timed {
            return None;
        }
        let text = &*buffer.as_ptr().cast::<UNICODE_STRING>();
        if text.Buffer.is_null() {
            return None;
        }
        let command_line = String::from_utf16_lossy(std::slice::from_raw_parts(text.Buffer, usize::from(text.Length) / 2));
        // Windows counts 100 ns steps since 1601.
        let ticks = (u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime);
        Some(Process { command_line, started: (ticks / 10_000_000).saturating_sub(11_644_473_600) })
    }
}

/// See above: only Windows is asked.
#[cfg(not(windows))]
pub fn list(_exes: &[&str]) -> Vec<Process> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    #[cfg(windows)]
    use super::*;

    #[cfg(windows)]
    #[test]
    fn spots_a_running_program() {
        // This test runs inside some exe; a made-up name is never running.
        assert_eq!(running("banada-no-such-program-1234.exe"), Some(false));
        let me = std::env::current_exe().unwrap();
        let me = me.file_name().unwrap().to_str().unwrap();
        assert_eq!(running(me), Some(true));
    }

    #[cfg(windows)]
    #[test]
    fn knows_where_the_running_programs_are() {
        let me = std::env::current_exe().unwrap().to_string_lossy().to_lowercase();
        assert!(paths().iter().any(|p| p.to_lowercase() == me));
    }

    #[cfg(windows)]
    #[test]
    fn reads_how_and_when_a_program_was_started() {
        let me = std::env::current_exe().unwrap();
        let me = me.file_name().unwrap().to_str().unwrap();
        let found = list(&[me]);
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
        let stem = me.trim_end_matches(".exe");
        assert!(found.iter().any(|p| p.command_line.contains(stem) && p.started <= now && now - p.started < 3600), "{found:?}");
    }
}
