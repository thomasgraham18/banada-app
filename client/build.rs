// Embeds the Banada icon in the Windows exe (Explorer, taskbar, shortcuts).
// And packs in the sounds that may not lie in the public repo.
use std::{
    env, fs,
    path::{Path, PathBuf},
};

use sha2::{Digest, Sha256};

/// Writes `places.rs`: the recordings found in `BANADA_SOUNDS`, or else in the
/// release PC's `Documents\banada-workspace\sounds`. Without them (a clone,
/// GitHub's checks) the app is built the same and stays quiet.
fn pack_sounds() {
    let folder = sounds_folder();
    refuse_old(folder.as_deref());
    pack_places(folder.as_deref());
    pack_signatures(folder.as_deref());
    pack_voices(folder.as_deref());
    pack_music(folder.as_deref());
    pack_igloo21(folder.as_deref());
}

// Optional private recordings. Keep the stock files as the fallback for older
// sound libraries. Release builds also check the required list in sounds.txt.
fn variant(folder: Option<&Path>, name: &str) -> Option<PathBuf> {
    let root = folder?;
    let dir = root.join("snowlight");
    let path = dir.join(format!("{name}.ogg"));
    if path.is_file() {
        println!("cargo:rerun-if-changed={}", path.display());
        return Some(path);
    }
    println!("cargo:rerun-if-changed={}", if dir.exists() { dir } else { root.to_owned() }.display());
    None
}

fn pack_signatures(folder: Option<&Path>) {
    let mut code = String::new();
    for name in ["felt", "strings", "hatch", "maple", "rare-hand"] {
        let bytes = variant(folder, name).map_or("None".to_owned(), |p| format!("Some({})", packed(&p)));
        let id = name.to_uppercase().replace('-', "_");
        code.push_str(&format!("pub(super) const {id}: Option<&[u8]> = {bytes};\n"));
    }
    generated("signatures.rs", code);
}

/// Stops the build when a recording that was taken out for good
/// (`old-sounds.txt`) lies in the sounds folder again: it would be packed in
/// without a word.
fn refuse_old(folder: Option<&Path>) {
    println!("cargo:rerun-if-changed=old-sounds.txt");
    let list = fs::read_to_string("old-sounds.txt").expect("client/old-sounds.txt is missing");
    for line in list.lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let mut parts = line.splitn(3, ' ');
        let (Some(sum), Some(file), Some(why)) = (parts.next(), parts.next(), parts.next()) else {
            panic!("client/old-sounds.txt: can't read this line: {line}");
        };
        let Some(path) = folder.map(|f| f.join(file)).filter(|p| p.is_file()) else { continue };
        println!("cargo:rerun-if-changed={}", path.display());
        let bytes = fs::read(&path).unwrap_or_else(|e| panic!("can't read {}: {e}", path.display()));
        let found: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
        assert!(found != sum, "\n\n{} is {why}. It may not be in a build again: put the new recording in its place.\n", path.display());
    }
}

/// `igloo21.rs`: every `igloo21/*.ogg` there is, by its name.
fn pack_igloo21(folder: Option<&Path>) {
    let mut sounds: Vec<PathBuf> = Vec::new();
    if let Some(dir) = folder.map(|f| f.join("igloo21")).filter(|f| f.is_dir()) {
        println!("cargo:rerun-if-changed={}", dir.display());
        sounds = fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
        sounds.retain(|p| p.extension().is_some_and(|e| e == "ogg"));
        sounds.sort();
    }
    let sounds: Vec<String> = sounds
        .iter()
        .map(|path| {
            let name = path.file_stem().and_then(|n| n.to_str()).unwrap_or_default();
            let song = (name == "song").then(|| variant(folder, "song")).flatten();
            format!("({name:?}, {})", packed(song.as_deref().unwrap_or(path)))
        })
        .collect();
    generated("igloo21.rs", format!("const IGLOO21: &[(&str, &[u8])] = &[{}];\n", sounds.join(", ")));
}

/// `music.rs`: the card tables' tracks, `music/table-1.ogg` and on.
fn pack_music(folder: Option<&Path>) {
    let music = folder.map(|f| f.join("music")).filter(|f| f.is_dir());
    if let Some(music) = &music {
        println!("cargo:rerun-if-changed={}", music.display());
    }
    let tracks: Vec<String> = (1..=8)
        .filter_map(|n| {
            let path = music.as_ref()?.join(format!("table-{n}.ogg"));
            path.is_file().then(|| packed(&path))
        })
        .collect();
    generated("music.rs", format!("const MUSIC: &[&[u8]] = &[{}];\n", tracks.join(", ")));
}

fn sounds_folder() -> Option<PathBuf> {
    println!("cargo:rerun-if-env-changed=BANADA_SOUNDS");
    let home = env::var_os("USERPROFILE").or_else(|| env::var_os("HOME"));
    env::var_os("BANADA_SOUNDS")
        .map(PathBuf::from)
        .or_else(|| home.map(|h| PathBuf::from(h).join("Documents").join("banada-workspace").join("sounds")))
}

/// How a file is written into the generated code.
fn packed(path: &Path) -> String {
    format!("include_bytes!({:?}) as &[u8]", path.display().to_string())
}

fn generated(name: &str, code: String) {
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("cargo sets OUT_DIR"));
    fs::write(out.join(name), code).expect("could not write the packed sounds");
}

/// `voices.rs`: every `voices/<voice>/<line>.ogg` there is.
fn pack_voices(folder: Option<&Path>) {
    let mut clips = Vec::new();
    let voices = folder.map(|f| f.join("voices")).filter(|f| f.is_dir());
    let listed = |dir: &Path| {
        println!("cargo:rerun-if-changed={}", dir.display());
        let mut all: Vec<PathBuf> = fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
        all.sort();
        all
    };
    for voice in voices.iter().flat_map(|v| listed(v)).filter(|p| p.is_dir()) {
        let name = voice.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_owned();
        for clip in listed(&voice).into_iter().filter(|p| p.extension().is_some_and(|e| e == "ogg")) {
            let line = clip.file_stem().and_then(|n| n.to_str()).unwrap_or_default();
            clips.push(format!("({name:?}, {line:?}, {})", packed(&clip)));
        }
    }
    // `static`, so that there is one of each: `voices.rs` knows a take by where it lies.
    generated("voices.rs", format!("static CLIPS: &[(&str, &str, &[u8])] = &[{}];\n", clips.join(", ")));
}

fn pack_places(folder: Option<&Path>) {
    let places = folder.map(|f| f.join("places")).filter(|f| f.is_dir());
    // Only a folder that is there: watching a missing one rebuilds every time.
    if let Some(places) = &places {
        println!("cargo:rerun-if-changed={}", places.display());
    }
    let file = |name: &str| {
        let original = places.as_ref()?.join(format!("{name}.ogg"));
        let path = variant(folder, name).unwrap_or(original);
        path.is_file().then(|| packed(&path))
    };
    let one = |name: &str| file(name).map_or("None".to_owned(), |f| format!("Some({f})"));
    let steps: Vec<String> = (1..=8).filter_map(|n| file(&format!("step-{n}"))).collect();
    let (wind, fire, room) = (one("wind"), one("campfire"), one("room"));
    if env::var("PROFILE").as_deref() == Ok("release") && wind == "None" && fire == "None" && steps.is_empty() {
        println!("cargo:warning=no place sounds found: this build's village is silent");
    }
    let code = format!(
        "const WIND: Option<&[u8]> = {wind};\nconst FIRE: Option<&[u8]> = {fire};\npub(super) const ROOM: Option<&[u8]> = {room};\nconst STEPS: &[&[u8]] = &[{}];\n",
        steps.join(", ")
    );
    generated("places.rs", code);
}

fn main() {
    pack_sounds();
    println!("cargo:rerun-if-changed=../assets/icon/banada.ico");
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../assets/icon/banada.ico");
        // What Windows shows for the exe: Task Manager, the taskbar's
        // grouping, Properties > Details.
        res.set("FileDescription", "Banada");
        res.set("ProductName", "Banada");
        res.set("CompanyName", "Banada");
        res.set("LegalCopyright", "Copyright 2026 Banada");
        if let Err(e) = res.compile() {
            panic!("could not embed the exe icon: {e}");
        }
    }
    // Seen by the graphics drivers (`main.rs`): on a PC with two graphics
    // cards, run on the fast one.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        for name in ["NvOptimusEnablement", "AmdPowerXpressRequestHighPerformance"] {
            println!("cargo:rustc-link-arg-bins=/EXPORT:{name},DATA");
        }
    }
}
