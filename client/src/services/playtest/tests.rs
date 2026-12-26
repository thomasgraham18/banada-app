use banada_core::appdirs::Mode;

use super::*;

const CODE: &str = "ABCDEFGHJK";

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("banada-playtest-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn code() -> Option<Code> {
    Code::parse(CODE)
}

fn snapshot(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut all: Vec<_> = fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).filter(|p| p.is_file()).map(|p| (p.clone(), fs::read(p).unwrap())).collect();
    all.sort();
    all
}

#[test]
fn only_a_code_is_read_from_the_line_or_the_file() {
    let exe = folder("codes");
    let args = |a: &[&str]| a.iter().map(OsString::from).collect::<Vec<_>>();
    assert_eq!(codes(args(&[ARG, "abcdefghjk"]), None).0, code());
    for bad in [&[ARG][..], &[ARG, "C:\\x"], &[ARG, "ABCDEFGHJK/.."], &["--other", CODE]] {
        assert_eq!(codes(args(bad), None), (None, None), "{bad:?}");
    }
    assert_eq!(codes(args(&[]), Some(&exe)).1, None);
    fs::write(exe.join(CODE_FILE), format!("\u{feff}{CODE}\r\n")).unwrap();
    assert_eq!(codes(args(&[]), Some(&exe)).1, code());
    for bad in ["https://x", "ABCDEFGHJK ABCDEFGHJK", &"A".repeat(1000)] {
        fs::write(exe.join(CODE_FILE), bad).unwrap();
        assert_eq!(codes(args(&[]), Some(&exe)).1, None, "{bad}");
    }
}

#[test]
fn a_pc_never_used_plays_in_the_normal_folder_and_stays_so_until_a_sign_in() {
    let data = folder("fresh").join("BanadaMods");
    let normal = AppDirs::at(Mode::Installed, data.clone());
    assert!(decide(&normal, None, None).is_none(), "no code, no playtest");
    let start = decide(&normal, None, code()).unwrap();
    assert!(!start.aside && start.dirs.data() == data);
    assert_eq!(Kept::read(&data).unwrap().code, CODE);
    // Once begun there is a buddy and an igloo; it is still the playtest.
    fs::write(data.join("igloo.json"), "{}").unwrap();
    fs::write(data.join("settings.json"), r#"{"buddy":{"name":"Dex"}}"#).unwrap();
    assert!(decide(&normal, None, None).is_some());
    // Signed in: Banada as always.
    fs::write(data.join("signin.dat"), "x").unwrap();
    assert!(decide(&normal, None, None).is_none());
    assert!(decide(&normal, None, code()).is_none());
}

#[test]
fn a_banada_in_use_is_never_touched() {
    for (i, (file, settings)) in [
        ("igloo.json", "{}"),
        ("signin.dat", "x"),
        ("settings.json", r#"{"buddy":{"name":"Pixel"}}"#),
        ("settings.json", r#"{"account":{"key":"k"}}"#),
        ("settings.json", r#"{"wants_buddy":true}"#),
        ("settings.json", r#"{"just_useful":true}"#),
        ("settings.json", r#"{"door_later":true}"#),
        ("settings.json", "not json"),
    ]
    .into_iter()
    .enumerate()
    {
        let data = folder(&format!("used{i}")).join("BanadaMods");
        fs::create_dir_all(&data).unwrap();
        fs::write(data.join(file), settings).unwrap();
        let before = snapshot(&data);
        let normal = AppDirs::at(Mode::Installed, data.clone());
        // The installer's file is ignored.
        assert!(decide(&normal, None, code()).is_none(), "{file} {settings}");
        // The command line plays in a folder of its own.
        let start = decide(&normal, code(), None).unwrap();
        assert!(start.aside);
        let side = data.with_file_name("BanadaMods-playtest");
        assert_eq!(start.dirs.data(), side);
        // All a playtest keeps goes there.
        let mut kept = Kept::read(&side).unwrap();
        kept.name = "Dex".into();
        kept.write(&side).unwrap();
        keep_token(&side, Some("t"));
        assert_eq!(snapshot(&data), before, "{file} {settings}");
    }
}

#[test]
fn a_fresh_first_launch_counts_as_never_used() {
    let data = folder("opened-once").join("BanadaMods");
    fs::create_dir_all(data.join("receipts")).unwrap();
    fs::write(data.join("settings.json"), r#"{"install_id":"x","buddy":{"name":""},"wants_buddy":false}"#).unwrap();
    assert!(!used(&data));
    fs::write(data.join("receipts/a.json"), "{}").unwrap();
    assert!(used(&data));
}

/// `PlaytestCode` of `installer/banada.iss`, the same rule: what the setup's
/// own name carries.
fn installer_code(name: &str) -> Option<String> {
    let name = name.to_ascii_uppercase();
    let rest = name.strip_prefix("BANADA-SETUP-")?.strip_suffix(".EXE")?;
    let (code, more) = rest.split_at_checked(10)?;
    Code::parse(code)?;
    if !more.is_empty() {
        let digits = more.strip_prefix(' ').unwrap_or(more).strip_prefix('(')?.strip_suffix(')')?;
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
    }
    Some(code.to_owned())
}

#[test]
fn the_installer_takes_the_code_from_its_own_name_and_nothing_else() {
    for name in ["Banada-setup-ABCDEFGHJK.exe", "banada-setup-abcdefghjk.EXE", "Banada-setup-ABCDEFGHJK (1).exe", "Banada-setup-ABCDEFGHJK(23).exe"] {
        assert_eq!(installer_code(name).as_deref(), Some(CODE), "{name}");
    }
    for name in [
        "banada-0.141.0-setup.exe",
        "Banada-setup.exe",
        "Banada-setup-ABCDEFGHJ.exe",
        "Banada-setup-ABCDEFGHJKL.exe",
        "Banada-setup-ABCDEFGHJ0.exe",
        "Banada-setup-ABCDEFGHJI.exe",
        "Banada-setup-ABCDE FGHJ.exe",
        "Banada-setup-ABCDEFGHJK ().exe",
        "Banada-setup-ABCDEFGHJK (a).exe",
        "Banada-setup-ABCDEFGHJK  (1).exe",
        "Banada-setup-ABCDEFGHJK (1) x.exe",
        "Banada-setup-ABCDEFGHJK.exe.txt",
        "xBanada-setup-ABCDEFGHJK.exe",
        "Banada-setup-ABCDEFGHJ\u{e9}.exe",
        "",
    ] {
        assert_eq!(installer_code(name), None, "{name}");
    }
    let script = include_str!("../../../../installer/banada.iss");
    assert!(script.contains("'23456789ABCDEFGHJKLMNPQRSTUVWXYZ'") && script.contains("AfterInstall: KeepPlaytestCode"));
    assert!(script.contains(CODE_FILE));
}
