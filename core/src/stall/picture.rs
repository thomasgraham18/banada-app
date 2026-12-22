//! A stall picture: a PNG with a see-through channel (8-bit RGBA), at most
//! `MAX_SIDE` a side and `MAX_PICTURE` bytes. It is measured from its first
//! bytes before the decoder sees it, so a huge one costs nothing.

use std::io::Cursor;

use super::{MAX_PICTURE, MAX_SIDE};

/// What the decoder may set aside beyond the picture itself.
const DECODER_ROOM: usize = 4 * 1024 * 1024;

/// A decoded picture, four bytes a pixel, not premultiplied.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Why a picture isn't taken.
enum Fault {
    Bytes,
    NotPng,
    Sides,
    NoAlpha,
    Broken,
}

impl Fault {
    /// In the words of the stall's own limits.
    fn words(self) -> &'static str {
        match self {
            Fault::Bytes => "The picture's file is bigger than 512 KB.",
            Fault::NotPng => "That isn't a PNG picture.",
            Fault::Sides => "The picture has to be at most 512 by 512.",
            Fault::NoAlpha => "The picture needs a see-through background: save it as a PNG with transparency (RGBA).",
            Fault::Broken => "The picture is damaged.",
        }
    }
}

fn measured(bytes: &[u8], side: u32, most: u64) -> Result<(u32, u32), Fault> {
    if bytes.len() as u64 > most {
        return Err(Fault::Bytes);
    }
    // The signature, then the first chunk, which must be the 13-byte header.
    let header = bytes.get(..33).filter(|h| h.starts_with(b"\x89PNG\r\n\x1a\n") && &h[8..16] == b"\0\0\0\x0dIHDR");
    let Some(header) = header else { return Err(Fault::NotPng) };
    let number = |at: usize| u32::from_be_bytes([header[at], header[at + 1], header[at + 2], header[at + 3]]);
    let (width, height) = (number(16), number(20));
    if width == 0 || height == 0 || width > side || height > side {
        return Err(Fault::Sides);
    }
    // Eight bits a colour, colour type 6: red, green, blue and see-through.
    if header[24] != 8 || header[25] != 6 {
        return Err(Fault::NoAlpha);
    }
    Ok((width, height))
}

fn decoded(bytes: &[u8], side: u32, most: u64) -> Result<Picture, Fault> {
    let (width, height) = measured(bytes, side, most)?;
    let length = width as usize * height as usize * 4;
    let mut decoder = png::Decoder::new_with_limits(Cursor::new(bytes), png::Limits { bytes: length + DECODER_ROOM });
    decoder.set_ignore_text_chunk(true);
    decoder.set_ignore_iccp_chunk(true);
    let mut reader = decoder.read_info().map_err(|_| Fault::Broken)?;
    if reader.output_buffer_size() != Some(length) {
        return Err(Fault::Broken);
    }
    let mut rgba = vec![0; length];
    let out = reader.next_frame(&mut rgba).map_err(|_| Fault::Broken)?;
    if (out.width, out.height, out.color_type, out.bit_depth) != (width, height, png::ColorType::Rgba, png::BitDepth::Eight) {
        return Err(Fault::Broken);
    }
    Ok(Picture { width, height, rgba })
}

/// The size of a picture that is of the allowed kind, from its header alone.
pub fn measure(bytes: &[u8]) -> Result<(u32, u32), &'static str> {
    measured(bytes, MAX_SIDE, MAX_PICTURE).map_err(Fault::words)
}

/// A stall picture, within the stall's limits.
pub fn decode(bytes: &[u8]) -> Result<Picture, &'static str> {
    decoded(bytes, MAX_SIDE, MAX_PICTURE).map_err(Fault::words)
}

/// The same careful decode with other limits, for a picture that Banada Admin
/// is going to make smaller. Nothing decoded this way goes on the stall
/// without passing `decode`.
pub fn decode_within(bytes: &[u8], side: u32, most: u64) -> Option<Picture> {
    decoded(bytes, side, most).ok()
}

impl Picture {
    fn alpha(&self, x: u32, y: u32) -> u8 {
        self.rgba[(y * self.width + x) as usize * 4 + 3]
    }

    /// What the owner should know before publishing it, in plain words.
    pub fn warnings(&self) -> Vec<&'static str> {
        let (w, h) = (self.width, self.height);
        let edge = (0..w).flat_map(|x| [(x, 0), (x, h - 1)]).chain((0..h).flat_map(|y| [(0, y), (w - 1, y)]));
        let (mut all, mut solid) = (0u32, 0u32);
        for (x, y) in edge {
            all += 1;
            solid += u32::from(self.alpha(x, y) > 32);
        }
        let mut out = Vec::new();
        if solid * 2 > all {
            out.push("The background isn't see-through, so it will show as a box by the igloo.");
        }
        if self.drawn().is_none() {
            out.push("The picture is empty: everything in it is see-through.");
        }
        out
    }

    /// Where the drawing is: left, top, right and bottom (one past).
    fn drawn(&self) -> Option<(u32, u32, u32, u32)> {
        let mut found: Option<(u32, u32, u32, u32)> = None;
        for y in 0..self.height {
            for x in 0..self.width {
                if self.alpha(x, y) > 16 {
                    let (l, t, r, b) = found.unwrap_or((x, y, x + 1, y + 1));
                    found = Some((l.min(x), t.min(y), r.max(x + 1), b.max(y + 1)));
                }
            }
        }
        found
    }

    /// Without the empty space around the drawing, so it stands on the
    /// ground and is as tall as it is drawn.
    pub fn trimmed(self) -> Picture {
        let Some((left, top, right, bottom)) = self.drawn() else { return self };
        let (width, height) = (right - left, bottom - top);
        let rgba = (top..bottom).flat_map(|y| {
            let from = (y * self.width + left) as usize * 4;
            self.rgba[from..from + width as usize * 4].iter().copied()
        });
        Picture { width, height, rgba: rgba.collect() }
    }

    /// Halved until it is at most `side` a side (see-through pixels lend no
    /// colour).
    pub fn shrunk(mut self, side: u32) -> Picture {
        while self.width.max(self.height) > side.max(1) {
            let (w, h) = (self.width.div_ceil(2), self.height.div_ceil(2));
            let mut rgba = Vec::with_capacity((w * h * 4) as usize);
            for y in 0..h {
                for x in 0..w {
                    let (mut sum, mut alpha) = ([0u32; 3], 0u32);
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        let at = ((y * 2 + dy).min(self.height - 1) * self.width + (x * 2 + dx).min(self.width - 1)) as usize * 4;
                        let a = u32::from(self.rgba[at + 3]);
                        for (c, total) in sum.iter_mut().enumerate() {
                            *total += u32::from(self.rgba[at + c]) * a;
                        }
                        alpha += a;
                    }
                    rgba.extend(sum.map(|c| c.checked_div(alpha).unwrap_or(0) as u8));
                    rgba.push((alpha / 4) as u8);
                }
            }
            self = Picture { width: w, height: h, rgba };
        }
        self
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub(crate) fn png(w: u32, h: u32, color: png::ColorType, pixel: impl Fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, w, h);
        encoder.set_color(color);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        let channels = color.samples();
        let data: Vec<u8> = (0..h).flat_map(|y| (0..w).flat_map({
            let pixel = &pixel;
            move |x| pixel(x, y).into_iter().take(channels)
        })).collect();
        writer.write_image_data(&data).unwrap();
        writer.finish().unwrap();
        out
    }

    #[test]
    fn only_an_rgba_png_within_the_limits_is_decoded() {
        let good = png(512, 3, png::ColorType::Rgba, |x, _| [x as u8, 0, 0, 255]);
        let got = decode(&good).unwrap();
        assert_eq!((got.width, got.height, got.rgba.len()), (512, 3, 512 * 3 * 4));
        assert!(decode(&png(513, 1, png::ColorType::Rgba, |_, _| [0; 4])).is_err());
        assert!(decode(&png(4, 4, png::ColorType::Rgb, |_, _| [0; 4])).is_err(), "no see-through channel");
        assert!(decode(b"GIF89a, or anything else at all, long enough").is_err());
        assert!(decode(&good[..40]).is_err(), "cut off");
        assert!(decode(&[good.clone(), vec![0; MAX_PICTURE as usize]].concat()).is_err(), "too many bytes");
    }

    #[test]
    fn other_limits_leave_the_stalls_own_alone() {
        let big = png(1024, 2, png::ColorType::Rgba, |_, _| [1, 2, 3, 255]);
        assert!(decode(&big).is_err() && measure(&big).is_err());
        assert_eq!(decode_within(&big, 1024, MAX_PICTURE).map(|p| p.width), Some(1024));
        assert!(decode_within(&big, 1023, MAX_PICTURE).is_none());
        assert!(decode_within(&big, 1024, big.len() as u64 - 1).is_none());
    }

    #[test]
    fn a_huge_size_in_the_header_is_refused_before_anything_is_set_aside() {
        // A tiny file that claims to be 100000 by 100000 (40 GB decoded).
        let mut bomb = png(1, 1, png::ColorType::Rgba, |_, _| [0; 4]);
        bomb[16..20].copy_from_slice(&100_000u32.to_be_bytes());
        bomb[20..24].copy_from_slice(&100_000u32.to_be_bytes());
        assert_eq!(measure(&bomb), Err("The picture has to be at most 512 by 512."));
        assert!(decode(&bomb).is_err());
        bomb[16..24].copy_from_slice(&[0xff; 8]);
        assert!(decode(&bomb).is_err());
    }

    #[test]
    fn a_solid_or_mostly_empty_picture_is_pointed_out() {
        let of = |f: fn(u32, u32) -> [u8; 4]| decode(&png(20, 20, png::ColorType::Rgba, f)).unwrap().warnings().len();
        assert_eq!(of(|x, y| [9, 9, 9, if x > 0 && x < 19 && y > 0 { 255 } else { 0 }]), 0);
        assert_eq!(of(|_, _| [9, 9, 9, 255]), 1, "a box");
        let dot = decode(&png(20, 20, png::ColorType::Rgba, |x, y| [9, 9, 9, if x == 10 && (7..10).contains(&y) { 255 } else { 0 }])).unwrap();
        assert_eq!(dot.warnings().len(), 0, "room around it is cut away");
        let dot = dot.trimmed();
        assert_eq!((dot.width, dot.height, dot.rgba.len()), (1, 3, 12));
        assert_eq!(of(|_, _| [0; 4]), 1, "nothing there");
    }

    #[test]
    fn halving_keeps_colours_clean_at_see_through_edges() {
        let picture = decode(&png(4, 2, png::ColorType::Rgba, |x, _| if x % 2 == 0 { [200, 0, 0, 255] } else { [0, 255, 0, 0] })).unwrap();
        let half = picture.shrunk(2);
        assert_eq!((half.width, half.height, &half.rgba[..4]), (2, 1, &[200, 0, 0, 127][..]));
    }
}
