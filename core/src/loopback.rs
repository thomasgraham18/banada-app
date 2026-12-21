//! "Is this this PC?", for the UI-testing builds, which must never talk to a
//! real site (see `scripts/ui_test.py`).

use std::{net::IpAddr, path::Path};

fn is_loopback_host(host: &str) -> bool {
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    bare.eq_ignore_ascii_case("localhost") || bare.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

/// An `http(s)` address on this PC. Anything doubtful (a name that only
/// starts like one, a user name before the host) is not.
pub fn is_loopback_url(url: &str) -> bool {
    reqwest::Url::parse(url).is_ok_and(|u| {
        matches!(u.scheme(), "http" | "https") && u.username().is_empty() && u.password().is_none() && u.host_str().is_some_and(is_loopback_host)
    })
}

/// May eframe's inspection port be opened as `EGUI_INSPECTION` says? It lets
/// whoever reaches it drive the app, so only on this PC.
pub fn inspection_stays_here(value: Option<&str>) -> bool {
    match value {
        // Off, or on at the default address, 127.0.0.1.
        None | Some("" | "0" | "false" | "1" | "true") => true,
        Some(address) => address.rsplit_once(':').is_some_and(|(host, port)| port.parse::<u16>().is_ok() && is_loopback_host(host)),
    }
}

/// The scratch folder a UI-testing build was given. `real` is the folder it
/// stands in for, which it must be nowhere near.
pub fn scratch_folder(name: &str, value: Option<std::ffi::OsString>, real: Option<&Path>) -> Result<std::path::PathBuf, String> {
    let dir = value.filter(|v| !v.is_empty()).map(std::path::PathBuf::from).ok_or_else(|| format!("Set {name} to a scratch folder."))?;
    if !dir.is_absolute() || dir.components().any(|c| c == std::path::Component::ParentDir) {
        return Err(format!("{name} must be a full path without \"..\"."));
    }
    if real.is_some_and(|real| dir.starts_with(real) || real.starts_with(&dir)) {
        return Err(format!("{name} points at the real data folder. Use a scratch folder."));
    }
    Ok(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_this_pc_counts() {
        for yes in ["http://127.0.0.1:8791", "http://localhost:8000/app", "https://[::1]:1/", "http://127.9.9.9"] {
            assert!(is_loopback_url(yes), "{yes}");
        }
        for no in [
            "https://banadaapp.thomasg.ca",
            "http://127.0.0.1.example.com",
            "http://localhost.example.com",
            "http://localhost@example.com",
            "http://user@127.0.0.1",
            "http://192.168.1.2:8000",
            "http://0.0.0.0:8000",
            "file:///tmp/x",
            "",
        ] {
            assert!(!is_loopback_url(no), "{no}");
        }
    }

    #[test]
    fn the_inspection_port_stays_on_this_pc() {
        for yes in [None, Some("1"), Some("0"), Some("127.0.0.1:5720"), Some("[::1]:5719")] {
            assert!(inspection_stays_here(yes), "{yes:?}");
        }
        for no in [Some("0.0.0.0:5719"), Some("192.168.0.4:5719"), Some("yes"), Some("example.com:1")] {
            assert!(!inspection_stays_here(no), "{no:?}");
        }
    }

    #[test]
    fn a_scratch_folder_must_be_given_and_be_elsewhere() {
        let base = std::env::temp_dir();
        let real = base.join("real").join("BanadaMods");
        let ask = |value: Option<std::path::PathBuf>| scratch_folder("X", value.map(Into::into), Some(&real));
        assert_eq!(ask(Some(base.join("scratch"))), Ok(base.join("scratch")));
        for bad in [None, Some("".into()), Some("relative".into()), Some(real.clone()), Some(real.join("in")), Some(base.join("real")), Some(base.join("a/../real"))] {
            assert!(ask(bad.clone()).is_err(), "{bad:?}");
        }
    }
}
