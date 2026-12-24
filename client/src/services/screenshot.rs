//! Debug builds only: `BANADA_SCREENSHOT=<file.bmp>` saves one picture of
//! the window a few seconds after start, then closes the app. Used to check
//! the look of every page without taking over the screen (the page comes
//! from the "last used page" setting). A plain BMP needs no image library.

use eframe::egui;
use std::{path::PathBuf, time::Duration};

/// How long to let the pages load (catalog, Prism detection) first.
const WAIT: Duration = Duration::from_secs(4);

#[derive(Default)]
pub struct Screenshot {
    target: Option<PathBuf>,
    requested: bool,
}

impl Screenshot {
    pub fn from_env() -> Self {
        Screenshot {
            target: std::env::var_os("BANADA_SCREENSHOT").map(PathBuf::from),
            requested: false,
        }
    }

    /// Call every frame.
    pub fn poll(&mut self, ctx: &egui::Context) {
        if self.requested {
            return;
        }
        let Some(target) = self.target.clone() else {
            return;
        };
        let elapsed = Duration::from_secs_f64(ctx.input(|i| i.time));
        if elapsed < WAIT {
            ctx.request_repaint_after(WAIT - elapsed);
            return;
        }
        self.requested = true;
        let ctx2 = ctx.clone();
        let done = egui::ScreenshotCallback::new(move |image| {
            if let Err(e) = std::fs::write(&target, bmp(&image)) {
                eprintln!("couldn't save the screenshot: {e}");
            }
            ctx2.send_viewport_cmd(egui::ViewportCommand::Close);
            ctx2.request_repaint();
        });
        ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(done));
    }
}

/// A 32-bit top-down BMP of the image.
fn bmp(image: &egui::ColorImage) -> Vec<u8> {
    let [w, h] = image.size;
    let pixels = (w * h * 4) as u32;
    let mut out = Vec::with_capacity(54 + pixels as usize);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&(54 + pixels).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&54u32.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes()); // BITMAPINFOHEADER
    out.extend_from_slice(&(w as i32).to_le_bytes());
    out.extend_from_slice(&(-(h as i32)).to_le_bytes()); // negative: top-down rows
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(&[0; 24]); // no compression, default sizes and palette
    for c in &image.pixels {
        out.extend_from_slice(&[c.b(), c.g(), c.r(), 255]);
    }
    out
}
