// Embeds the app's icon in the Windows exe (Explorer, taskbar, shortcuts).
fn main() {
    println!("cargo:rerun-if-changed=../assets/icon/banada-panel.ico");
    println!("cargo:rerun-if-env-changed=BANADA_PANEL_UPDATE_URL");
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../assets/icon/banada-panel.ico");
        if let Err(e) = res.compile() {
            panic!("could not embed the exe icon: {e}");
        }
    }
}
