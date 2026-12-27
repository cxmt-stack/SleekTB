//! Smooth's own white pointers, for as long as it runs. Windows keeps the user's set in the registry,
//! which is never touched: putting it back is asking Windows to read it again.
use crate::util::reg_u32;
use smooth_core::cursor;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::WindowsAndMessaging::*;

/// The size the user chose for pointers, at the scale of the main screen.
fn size() -> u32 {
    let base = reg_u32(HKEY_CURRENT_USER, r"Control Panel\Cursors", "CursorBaseSize").filter(|s| (16..=256).contains(s)).unwrap_or(32);
    let dpi = unsafe { GetDpiForSystem() }.max(96);
    (base * dpi / 96).clamp(16, 256)
}

fn make(s: cursor::Shape, px: u32) -> Option<HCURSOR> {
    let (pixels, (hx, hy)) = cursor::draw(s, px);
    unsafe {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: px as i32,
                biHeight: -(px as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let color = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        // Pointers take their colour as it is, not multiplied by how opaque it is.
        let out = std::slice::from_raw_parts_mut(bits as *mut u8, pixels.len());
        for (o, p) in out.chunks_mut(4).zip(pixels.chunks(4)) {
            let a = p[3] as u32;
            let un = |c: u8| (c as u32 * 255).checked_div(a).map_or(0, |v| v.min(255) as u8);
            o.copy_from_slice(&[un(p[0]), un(p[1]), un(p[2]), p[3]]);
        }
        let mask = CreateBitmap(px as i32, px as i32, 1, 1, None);
        let icon = ICONINFO { fIcon: false.into(), xHotspot: hx, yHotspot: hy, hbmMask: mask, hbmColor: color };
        let c = CreateIconIndirect(&icon).ok();
        let _ = DeleteObject(color.into());
        let _ = DeleteObject(mask.into());
        c.map(|c| HCURSOR(c.0))
    }
}

/// Puts the white set in place of every system pointer.
pub fn apply() -> bool {
    let px = size();
    let mut ok = true;
    for (id, s) in cursor::ALL {
        match make(s, px) {
            // Windows takes the cursor over and destroys it when it is replaced.
            Some(c) => ok &= unsafe { SetSystemCursor(c, SYSTEM_CURSOR_ID(id)).is_ok() },
            None => ok = false,
        }
    }
    ok
}

/// The user's own pointers again, as the registry says.
pub fn restore() {
    unsafe {
        let _ = SystemParametersInfoW(SPI_SETCURSORS, 0, None, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
    }
}
