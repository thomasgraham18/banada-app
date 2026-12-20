// Embeds the Banada icon in the Windows exe (Explorer, taskbar, shortcuts).
fn main() {
    println!("cargo:rerun-if-changed=../assets/icon/banada.ico");
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../assets/icon/banada.ico");
        if let Err(e) = res.compile() {
            panic!("could not embed the exe icon: {e}");
        }
    }
}
