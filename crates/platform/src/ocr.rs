//! Reading the text in a picture with the recognizer that comes with Windows. It runs on this PC: nothing goes online.
use crate::image::Pixels;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;
use windows::Win32::System::SystemInformation::GetTickCount64;

/// Until when, in ticks, the next picture on the clipboard is for its text. 0: it is not.
static WANTED: AtomicU64 = AtomicU64::new(0);
/// How long a snip may take to be drawn.
const WAIT_MS: u64 = 60_000;
/// Below this many pixels on the longer side a snip is enlarged before it is read.
const SMALL: u32 = 800;

/// The next picture copied is read for its text rather than kept.
pub fn want() {
    WANTED.store(unsafe { GetTickCount64() } + WAIT_MS, Relaxed);
}
/// Whether a picture just copied is wanted for its text; only the first one is.
pub fn take_wanted() -> bool {
    let until = WANTED.swap(0, Relaxed);
    until != 0 && unsafe { GetTickCount64() } <= until
}

/// The lines of text in a picture, top to bottom. Empty when there is none.
pub fn read(p: &Pixels) -> Result<String, &'static str> {
    let engine = OcrEngine::TryCreateFromUserProfileLanguages().map_err(|_| "Windows has no text recognition for your languages")?;
    let max = OcrEngine::MaxImageDimension().unwrap_or(10_000);
    if p.w == 0 || p.h == 0 || p.w > max || p.h > max {
        return Err("The picture is too big to read");
    }
    // A small snip, a line or a button, is read better twice as large; a big one is read better as it is.
    let big;
    let p = if p.w.max(p.h) < SMALL && p.w.max(p.h) * 2 <= max {
        big = twice(p);
        &big
    } else {
        p
    };
    let go = || -> windows::core::Result<String> {
        let w = DataWriter::new()?;
        w.WriteBytes(&p.bgra)?;
        let bitmap = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(&w.DetachBuffer()?, BitmapPixelFormat::Bgra8, p.w as i32, p.h as i32, BitmapAlphaMode::Premultiplied)?;
        let result = engine.RecognizeAsync(&bitmap)?.join()?;
        let mut lines = vec![];
        for line in result.Lines()? {
            lines.push(line.Text()?.to_string_lossy());
        }
        Ok(lines.join("\n"))
    };
    go().map_err(|_| "The text could not be read")
}

/// Each pixel as four.
fn twice(p: &Pixels) -> Pixels {
    let (w, h) = (p.w as usize, p.h as usize);
    let mut out = Vec::with_capacity(w * h * 16);
    for row in p.bgra.chunks_exact(w * 4).take(h) {
        let wide: Vec<u8> = row.as_chunks::<4>().0.iter().flat_map(|px| [*px, *px]).flatten().collect();
        out.extend_from_slice(&wide);
        out.extend_from_slice(&wide);
    }
    Pixels { w: p.w * 2, h: p.h * 2, bgra: out }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn twice_as_large() {
        let p = Pixels { w: 2, h: 1, bgra: vec![1, 2, 3, 4, 5, 6, 7, 8] };
        let t = twice(&p);
        assert_eq!((t.w, t.h), (4, 2));
        assert_eq!(&t.bgra[..16], &[1, 2, 3, 4, 1, 2, 3, 4, 5, 6, 7, 8, 5, 6, 7, 8]);
        assert_eq!(t.bgra[..16], t.bgra[16..]);
    }
    #[test]
    fn only_the_next_picture() {
        assert!(!take_wanted());
        want();
        assert!(take_wanted());
        assert!(!take_wanted());
    }
}
