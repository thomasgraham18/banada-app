// Embeds the Banada icon in the Windows exe (Explorer, taskbar, shortcuts).
// And packs in the sounds that may not lie in the public repo.
use std::{env, fs, path::PathBuf};

/// Writes `places.rs`: the recordings found in `BANADA_SOUNDS`, or else in the
/// release PC's `Documents\banada-workspace\sounds`. Without them (a clone,
/// GitHub's checks) the app is built the same and stays quiet.
fn pack_sounds() {
    println!("cargo:rerun-if-env-changed=BANADA_SOUNDS");
    let home = env::var_os("USERPROFILE").or_else(|| env::var_os("HOME"));
    let folder = env::var_os("BANADA_SOUNDS")
        .map(PathBuf::from)
        .or_else(|| home.map(|h| PathBuf::from(h).join("Documents").join("banada-workspace").join("sounds")));
    let places = folder.map(|f| f.join("places")).filter(|f| f.is_dir());
    // Only a folder that is there: watching a missing one rebuilds every time.
    if let Some(places) = &places {
        println!("cargo:rerun-if-changed={}", places.display());
    }
    let file = |name: &str| {
        let path = places.as_ref()?.join(format!("{name}.ogg"));
        path.is_file().then(|| format!("include_bytes!({:?}) as &[u8]", path.display().to_string()))
    };
    let one = |name: &str| file(name).map_or("None".to_owned(), |f| format!("Some({f})"));
    let steps: Vec<String> = (1..=8).filter_map(|n| file(&format!("step-{n}"))).collect();
    let (wind, fire) = (one("wind"), one("campfire"));
    if env::var("PROFILE").as_deref() == Ok("release") && wind == "None" && fire == "None" && steps.is_empty() {
        println!("cargo:warning=no place sounds found: this build's village is silent");
    }
    let code = format!(
        "const WIND: Option<&[u8]> = {wind};\nconst FIRE: Option<&[u8]> = {fire};\nconst STEPS: &[&[u8]] = &[{}];\n",
        steps.join(", ")
    );
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("cargo sets OUT_DIR"));
    fs::write(out.join("places.rs"), code).expect("could not write places.rs");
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
