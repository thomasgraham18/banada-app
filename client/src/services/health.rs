//! The part of Check my PC that asks Windows itself: updates, crashes, disk
//! errors, antivirus and temperatures. Everything is only read, works without
//! administrator rights, and is left out when Windows won't say.
//!
//! The processor's temperature isn't here: Windows gives it only to a driver
//! of one's own, and antivirus programs flag the well-known ones.

use banada_core::pc::{days_since_1970, Antivirus, Screen, Trouble, Updates, TROUBLE_DAYS};
use std::time::{SystemTime, UNIX_EPOCH};
use windows::{
    core::{w, BSTR, HSTRING, PCWSTR},
    Wdk::Graphics::Direct3D::{
        D3DKMTCloseAdapter, D3DKMTEnumAdapters2, D3DKMTQueryAdapterInfo, D3DKMT_ADAPTERINFO,
        D3DKMT_ADAPTERREGISTRYINFO, D3DKMT_ADAPTER_PERFDATA, D3DKMT_CLOSEADAPTER,
        D3DKMT_ENUMADAPTERS2, D3DKMT_QUERYADAPTERINFO, KMTQAITYPE_ADAPTERPERFDATA,
        KMTQAITYPE_ADAPTERREGISTRYINFO, KMTQUERYADAPTERINFOTYPE,
    },
    Win32::{
        Foundation::{CloseHandle, HANDLE, VARIANT_FALSE},
        Graphics::Gdi::{
            EnumDisplayDevicesW, EnumDisplaySettingsW, DEVMODEW, DISPLAY_DEVICEW,
            DISPLAY_DEVICE_ATTACHED_TO_DESKTOP, ENUM_CURRENT_SETTINGS, ENUM_DISPLAY_SETTINGS_MODE,
        },
        Storage::FileSystem::{
            CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE,
            OPEN_EXISTING,
        },
        System::{
            Com::{
                CoCreateInstance, CoInitializeEx, CoSetProxyBlanket, CLSCTX_INPROC_SERVER,
                COINIT_MULTITHREADED, EOAC_NONE, RPC_C_AUTHN_LEVEL_CALL,
                RPC_C_IMP_LEVEL_IMPERSONATE,
            },
            EventLog::{
                EvtClose, EvtNext, EvtQuery, EvtQueryChannelPath, EvtQueryReverseDirection,
                EvtRender, EvtRenderEventXml, EVT_HANDLE,
            },
            Ioctl::{
                PropertyStandardQuery, StorageDeviceTemperatureProperty,
                IOCTL_STORAGE_GET_DEVICE_NUMBER, IOCTL_STORAGE_QUERY_PROPERTY,
                STORAGE_DEVICE_NUMBER, STORAGE_PROPERTY_QUERY, STORAGE_TEMPERATURE_DATA_DESCRIPTOR,
            },
            Rpc::{RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE},
            UpdateAgent::{AutomaticUpdates, IAutomaticUpdates2, IUpdateSession, UpdateSession},
            Variant::{VARIANT, VT_DATE},
            Wmi::{
                IWbemClassObject, IWbemLocator, WbemLocator, WBEM_FLAG_FORWARD_ONLY,
                WBEM_FLAG_RETURN_IMMEDIATELY,
            },
            IO::DeviceIoControl,
        },
    },
};

/// COM for this thread, for as long as it runs (each caller here gets a
/// thread of its own, see `pc::aside`).
fn com() {
    // SAFETY: allowed on any thread; "already done" is fine too.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
}

/// Windows Update, from what its last own check found (it checks daily), so
/// nothing is downloaded and it takes a few seconds at most.
pub fn updates(restart: bool) -> Option<Updates> {
    com();
    // SAFETY: plain COM calls on interfaces owned here.
    unsafe {
        let session: IUpdateSession =
            CoCreateInstance(&UpdateSession, None, CLSCTX_INPROC_SERVER).ok()?;
        let searcher = session.CreateUpdateSearcher().ok()?;
        searcher.SetOnline(VARIANT_FALSE).ok()?;
        // What Windows would install by itself: no drivers, no optional ones.
        let found = searcher
            .Search(&BSTR::from(
                "IsInstalled=0 and IsHidden=0 and BrowseOnly=0 and Type='Software'",
            ))
            .ok()?
            .Updates()
            .ok()?;
        let mut waiting = Vec::new();
        for i in 0..found.Count().ok()? {
            let title = found.get_Item(i).ok()?.Title().ok()?.to_string();
            if !routine(&title) {
                waiting.push(title);
            }
        }
        let last_installed = CoCreateInstance::<_, IAutomaticUpdates2>(
            &AutomaticUpdates,
            None,
            CLSCTX_INPROC_SERVER,
        )
        .and_then(|a| a.Results()?.LastInstallationSuccessDate())
        .ok()
        .filter(|v| v.vt() == VT_DATE)
        .and_then(|v| date(v.Anonymous.Anonymous.Anonymous.date));
        Some(Updates {
            count: waiting.len() as u32,
            waiting,
            restart,
            last_installed,
        })
    }
}

/// Defender's daily list and the like come and go by themselves.
fn routine(title: &str) -> bool {
    ["KB2267602", "KB890830", "KB5007651"]
        .iter()
        .any(|kb| title.contains(kb))
}

/// "2026-12-20" from Windows' day number (days since 1899-12-30).
fn date(days: f64) -> Option<String> {
    // Zero means never; 2000 to 2200 is the sane range.
    if !(36_526.0..109_575.0).contains(&days) {
        return None;
    }
    // Howard Hinnant's civil_from_days, on days since 0000-03-01.
    let z = days as i64 - 25_569 + 719_468;
    let (era, doe) = (z / 146_097, z % 146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (
        doy - (153 * mp + 2) / 5 + 1,
        if mp < 10 { mp + 3 } else { mp - 9 },
    );
    Some(format!(
        "{:04}-{m:02}-{d:02}",
        yoe + era * 400 + i64::from(m <= 2)
    ))
}

/// The log can hold tens of thousands of one thing; this many says enough.
const COUNT_UP_TO: usize = 1_000;
const NEWEST_FIRST: u32 = EvtQueryReverseDirection.0;
const OLDEST_FIRST: u32 = 0;

/// Recent events of the System log matching `which`, as `each` reads their XML.
fn events<T>(which: &str, each: impl Fn(&str) -> Option<T>) -> Option<Vec<T>> {
    let milliseconds = u64::from(TROUBLE_DAYS) * 86_400_000;
    read_log(
        &format!("*[System[({which}) and TimeCreated[timediff(@SystemTime) <= {milliseconds}]]]"),
        NEWEST_FIRST,
        COUNT_UP_TO,
        each,
    )
}

fn read_log<T>(
    query: &str,
    order: u32,
    up_to: usize,
    each: impl Fn(&str) -> Option<T>,
) -> Option<Vec<T>> {
    let mut out = Vec::new();
    // SAFETY: every handle is closed once; the buffers outlive the calls, and
    // their sizes are passed along (EvtRender counts bytes).
    unsafe {
        let results = EvtQuery(
            None,
            w!("System"),
            &HSTRING::from(query),
            EvtQueryChannelPath.0 | order,
        )
        .ok()?;
        let mut buffer = vec![0u16; 32 * 1024];
        while out.len() < up_to {
            let mut batch = [0isize; 64];
            let mut got = 0;
            if EvtNext(results, &mut batch[..up_to.min(64)], 2_000, 0, &mut got).is_err()
                || got == 0
            {
                break;
            }
            for event in batch.iter().take(got as usize).map(|h| EVT_HANDLE(*h)) {
                let (mut used, mut count) = (0, 0);
                let size = (buffer.len() * 2) as u32;
                if EvtRender(
                    None,
                    event,
                    EvtRenderEventXml.0,
                    size,
                    Some(buffer.as_mut_ptr().cast()),
                    &mut used,
                    &mut count,
                )
                .is_ok()
                {
                    let xml =
                        String::from_utf16_lossy(&buffer[..(used as usize / 2).min(buffer.len())]);
                    out.extend(each(&xml));
                }
                let _ = EvtClose(event);
            }
        }
        let _ = EvtClose(results);
    }
    Some(out)
}

/// How far back the log goes, up to `TROUBLE_DAYS`. A flood of errors pushes
/// everything older out of it.
fn log_days() -> Option<u32> {
    let oldest = *read_log("*", OLDEST_FIRST, 1, |xml| days_since_1970(day_in(xml)?))?.first()?;
    let today = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs() / 86_400;
    Some((today.saturating_sub(oldest) as u32).clamp(1, TROUBLE_DAYS))
}

/// "2026-12-20" from `<TimeCreated SystemTime='2026-12-20T20:38:43.1Z'/>`.
fn day_in(xml: &str) -> Option<&str> {
    xml.split_once("SystemTime=")?.1.get(1..11)
}

pub fn trouble() -> Option<Trouble> {
    let count = |which: &str| events(which, |_| Some(())).map(|e| e.len() as u32);
    Some(Trouble {
        days: log_days()?,
        blue_screens: count("Provider[@Name='Microsoft-Windows-WER-SystemErrorReporting'] and EventID=1001")?,
        sudden_stops: count("Provider[@Name='Microsoft-Windows-Kernel-Power'] and EventID=41")?,
        driver_resets: count("Provider[@Name='Display'] and EventID=4101")?,
        // 18 to 20: processor and memory; 47: memory. (17, a slot's corrected
        // hiccup, is common and harmless.)
        hardware_errors: count("Provider[@Name='Microsoft-Windows-WHEA-Logger'] and (EventID=18 or EventID=19 or EventID=20 or EventID=47)")?,
    })
}

/// The number of the disk each recent error was on: 7 a bad block, 11 a
/// controller error, 51 an error while paging, 52 "it will fail soon", 153 a
/// read or write that had to be repeated.
pub fn disk_errors() -> Vec<u32> {
    events("Provider[@Name='disk'] and (EventID=7 or EventID=11 or EventID=51 or EventID=52 or EventID=153)", disk_number_in).unwrap_or_default()
}

/// 0 from `<Data>\Device\Harddisk0\DR0</Data>`.
fn disk_number_in(xml: &str) -> Option<u32> {
    let rest = xml.split_once(r"\Device\Harddisk")?.1;
    rest[..rest.find(|c: char| !c.is_ascii_digit())?]
        .parse()
        .ok()
}

/// What a WMI query finds: `each` gets a way to read one row's values.
fn wmi<T>(
    namespace: &str,
    query: &str,
    each: impl Fn(&dyn Fn(PCWSTR) -> Option<VARIANT>) -> Option<T>,
) -> Option<Vec<T>> {
    com();
    // SAFETY: plain COM calls on interfaces owned here.
    unsafe {
        let locator: IWbemLocator =
            CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER).ok()?;
        let empty = BSTR::new();
        let services = locator
            .ConnectServer(
                &BSTR::from(namespace),
                &empty,
                &empty,
                &empty,
                0,
                &empty,
                None,
            )
            .ok()?;
        CoSetProxyBlanket(
            &services,
            RPC_C_AUTHN_WINNT,
            RPC_C_AUTHZ_NONE,
            None,
            RPC_C_AUTHN_LEVEL_CALL,
            RPC_C_IMP_LEVEL_IMPERSONATE,
            None,
            EOAC_NONE,
        )
        .ok()?;
        let how = WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY;
        let rows = services
            .ExecQuery(&BSTR::from("WQL"), &BSTR::from(query), how, None)
            .ok()?;
        let mut out = Vec::new();
        loop {
            let mut row: [Option<IWbemClassObject>; 1] = [None];
            let mut got = 0;
            if rows.Next(5_000, &mut row, &mut got).is_err() {
                return None;
            }
            let Some(row) = row[0].take() else { break };
            out.extend(each(&|name| {
                let mut value = VARIANT::default();
                row.Get(name, 0, &mut value, None, None).ok()?;
                Some(value)
            }));
        }
        Some(out)
    }
}

/// WMI's numbers come in whatever size suited it.
fn number(value: Option<VARIANT>) -> Option<u32> {
    i32::try_from(&value?).ok().map(|n| n as u32)
}

fn text(value: Option<VARIANT>) -> Option<String> {
    Some(BSTR::try_from(&value?).ok()?.to_string())
}

pub fn antivirus() -> Option<Antivirus> {
    let all = wmi(
        r"ROOT\SecurityCenter2",
        "SELECT displayName, productState FROM AntiVirusProduct",
        |get| {
            Some((
                text(get(w!("displayName")))?,
                number(get(w!("productState")))?,
            ))
        },
    )?;
    // No rows: Windows isn't keeping track, which says nothing.
    (!all.is_empty()).then(|| judge_antivirus(all))
}

/// `productState` holds "is it on" and "is it up to date" in its digits.
fn judge_antivirus(all: Vec<(String, u32)>) -> Antivirus {
    let on: Vec<_> = all
        .into_iter()
        .filter(|(_, state)| (state >> 12) & 0xF == 1)
        .collect();
    Antivirus {
        outdated: !on.is_empty() && on.iter().all(|(_, state)| (state >> 4) & 0xF != 0),
        on: on.into_iter().map(|(name, _)| name).collect(),
    }
}

/// What Windows knows of a physical disk.
pub struct Drive {
    pub number: u32,
    pub hard_disk: Option<bool>,
    pub failing: bool,
}

pub fn drives() -> Vec<Drive> {
    let query = "SELECT DeviceId, MediaType, HealthStatus FROM MSFT_PhysicalDisk";
    let rows = wmi(r"ROOT\Microsoft\Windows\Storage", query, |get| {
        Some(Drive {
            number: text(get(w!("DeviceId")))?.parse().ok()?,
            hard_disk: match number(get(w!("MediaType"))) {
                Some(3) => Some(true),
                Some(4) => Some(false),
                _ => None,
            },
            // 0 healthy, 1 warning, 2 unhealthy, 5 unknown.
            failing: matches!(number(get(w!("HealthStatus"))), Some(1 | 2)),
        })
    });
    rows.unwrap_or_default()
}

/// The number of the physical disk a drive ("C:") is on, and its temperature.
pub fn disk_of(drive: &str) -> Option<(u32, Option<u8>)> {
    let path = HSTRING::from(format!(r"\\.\{drive}"));
    let share = FILE_SHARE_READ | FILE_SHARE_WRITE;
    // SAFETY: opened without any access (enough to ask, no rights needed) and closed below.
    let handle = unsafe {
        CreateFileW(
            &path,
            0,
            share,
            None,
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            None,
        )
    }
    .ok()?;
    let number = ask::<(), STORAGE_DEVICE_NUMBER>(handle, IOCTL_STORAGE_GET_DEVICE_NUMBER, None)
        .map(|n| n.DeviceNumber);
    let query = STORAGE_PROPERTY_QUERY {
        PropertyId: StorageDeviceTemperatureProperty,
        QueryType: PropertyStandardQuery,
        ..Default::default()
    };
    let temperature = ask::<_, STORAGE_TEMPERATURE_DATA_DESCRIPTOR>(
        handle,
        IOCTL_STORAGE_QUERY_PROPERTY,
        Some(&query),
    )
    .filter(|t| t.InfoCount > 0)
    .and_then(|t| sane(i32::from(t.TemperatureInfo[0].Temperature)));
    // SAFETY: opened above.
    let _ = unsafe { CloseHandle(handle) };
    Some((number?, temperature))
}

/// One question to a disk; `Out` must be the plain Windows struct it answers with.
fn ask<In, Out: Default>(handle: HANDLE, code: u32, question: Option<&In>) -> Option<Out> {
    // Room for more than one sensor; aligned for any of these structs.
    let mut answer = [0u64; 128];
    let mut size = 0;
    let input = question.map(|q| std::ptr::from_ref(q).cast());
    let input_size = question.map_or(0, |_| size_of::<In>() as u32);
    let room = size_of_val(&answer) as u32;
    // SAFETY: both buffers are as long as said, and the answer is only read
    // when Windows filled at least one whole `Out`.
    unsafe {
        DeviceIoControl(
            handle,
            code,
            input,
            input_size,
            Some(answer.as_mut_ptr().cast()),
            room,
            Some(&mut size),
            None,
        )
        .ok()?;
        (size as usize >= size_of::<Out>()).then(|| std::ptr::read(answer.as_ptr().cast()))
    }
}

/// Sensors that don't work say 0 or something silly.
fn sane(degrees: i32) -> Option<u8> {
    (5..=125).contains(&degrees).then_some(degrees as u8)
}

/// Each graphics card's name and temperature, from where Task Manager gets it.
pub fn card_temperatures() -> Vec<(String, u8)> {
    let mut out = Vec::new();
    let mut adapters = [D3DKMT_ADAPTERINFO::default(); 32];
    let mut list = D3DKMT_ENUMADAPTERS2 {
        NumAdapters: adapters.len() as u32,
        pAdapters: adapters.as_mut_ptr(),
    };
    // SAFETY: `list` points at `adapters` and says how many fit; every adapter
    // Windows opened for us is closed.
    unsafe {
        if D3DKMTEnumAdapters2(&mut list).is_err() {
            return out;
        }
        for adapter in adapters.iter().take(list.NumAdapters as usize) {
            let mut names = D3DKMT_ADAPTERREGISTRYINFO::default();
            let mut now = D3DKMT_ADAPTER_PERFDATA::default();
            if card(adapter.hAdapter, KMTQAITYPE_ADAPTERREGISTRYINFO, &mut names)
                && card(adapter.hAdapter, KMTQAITYPE_ADAPTERPERFDATA, &mut now)
            {
                // In tenths of a degree.
                if let Some(t) = sane(now.Temperature as i32 / 10) {
                    out.push((from_wide(&names.AdapterString), t));
                }
            }
            let _ = D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER {
                hAdapter: adapter.hAdapter,
            });
        }
    }
    out
}

/// # Safety
/// `T` must be the struct that belongs to `kind`.
unsafe fn card<T>(adapter: u32, kind: KMTQUERYADAPTERINFOTYPE, answer: &mut T) -> bool {
    let mut query = D3DKMT_QUERYADAPTERINFO {
        hAdapter: adapter,
        Type: kind,
        pPrivateDriverData: std::ptr::from_mut(answer).cast(),
        PrivateDriverDataSize: size_of::<T>() as u32,
    };
    // SAFETY: `query` describes `answer`, which outlives the call.
    unsafe { D3DKMTQueryAdapterInfo(&mut query) }.is_ok()
}

fn from_wide(text: &[u16]) -> String {
    let len = text.iter().position(|c| *c == 0).unwrap_or(text.len());
    String::from_utf16_lossy(&text[..len]).trim().to_owned()
}

/// Every screen in use: its refresh rate, and the best at the same size.
pub fn screens() -> Vec<Screen> {
    let mut out = Vec::new();
    for i in 0..16 {
        let mut device = DISPLAY_DEVICEW {
            cb: size_of::<DISPLAY_DEVICEW>() as u32,
            ..Default::default()
        };
        // SAFETY: the struct says its own size, as asked.
        if !unsafe { EnumDisplayDevicesW(None, i, &mut device, 0) }.as_bool() {
            break;
        }
        if !device
            .StateFlags
            .contains(DISPLAY_DEVICE_ATTACHED_TO_DESKTOP)
        {
            continue;
        }
        let mode = |which| {
            let mut mode = DEVMODEW {
                dmSize: size_of::<DEVMODEW>() as u16,
                ..Default::default()
            };
            // SAFETY: as above; Windows NUL-terminated the name.
            let there = unsafe {
                EnumDisplaySettingsW(PCWSTR(device.DeviceName.as_ptr()), which, &mut mode)
            };
            there.as_bool().then_some(mode)
        };
        let Some(now) = mode(ENUM_CURRENT_SETTINGS) else {
            continue;
        };
        let best = (0..2_000)
            .map_while(|n| mode(ENUM_DISPLAY_SETTINGS_MODE(n)))
            .filter(|m| (m.dmPelsWidth, m.dmPelsHeight) == (now.dmPelsWidth, now.dmPelsHeight))
            .map(|m| m.dmDisplayFrequency)
            .max();
        out.push(Screen {
            hz: now.dmDisplayFrequency,
            best_hz: best.unwrap_or(0),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_day_numbers_become_dates() {
        assert_eq!(date(46_376.4).as_deref(), Some("2026-12-20"));
        assert_eq!(date(36_585.0).as_deref(), Some("2000-02-29"));
        assert_eq!(date(0.0), None);
        assert_eq!(date(f64::NAN), None);
    }

    #[test]
    fn finds_the_disk_in_an_event() {
        assert_eq!(
            disk_number_in(r"<Data>\Device\Harddisk12\DR0</Data>"),
            Some(12)
        );
        assert_eq!(disk_number_in(r"<Data>\Device\CdRom0</Data>"), None);
        assert_eq!(disk_number_in(r"\Device\Harddisk"), None);
    }

    #[test]
    fn finds_the_day_in_an_event() {
        assert_eq!(
            day_in("<TimeCreated SystemTime='2026-12-20T20:38:43.1Z'/>"),
            Some("2026-12-20")
        );
        assert_eq!(day_in("SystemTime='20"), None);
        assert!(log_days().is_some_and(|d| (1..=TROUBLE_DAYS).contains(&d)));
    }

    #[test]
    fn reads_the_antivirus_state() {
        let state = |n| judge_antivirus(vec![("Windows Defender".into(), n)]);
        assert_eq!(
            state(397_568),
            Antivirus {
                on: vec!["Windows Defender".into()],
                outdated: false
            }
        );
        assert!(state(397_584).outdated);
        assert!(state(393_472).on.is_empty());
    }

    #[test]
    fn defenders_daily_list_isnt_a_waiting_update() {
        assert!(routine("Security Intelligence Update for Microsoft Defender Antivirus - KB2267602 (Version 1.4)"));
        assert!(!routine(
            "2026-12 Cumulative Update for Windows 11 (KB5072033)"
        ));
    }
}
