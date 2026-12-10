use base64::{engine::general_purpose::STANDARD, Engine as _};
use image::{ImageFormat, RgbaImage};
use std::ffi::OsStr;
use std::fs;
use std::io::Cursor;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetObjectW, SelectObject, BITMAP,
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
};
use windows_sys::Win32::UI::Shell::ExtractIconExW;
use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO};

fn to_wide_null(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

/// Extract primary icon from a Windows executable (.exe) as a PNG data URL.
pub fn extract_exe_icon_data_url(exe_path: &str) -> Option<String> {
    if exe_path.is_empty() || !Path::new(exe_path).exists() {
        return None;
    }

    let wide = to_wide_null(exe_path);
    unsafe {
        let mut large_icon: HICON = std::ptr::null_mut();
        let count = ExtractIconExW(wide.as_ptr(), 0, &mut large_icon, std::ptr::null_mut(), 1);
        if count == 0 || large_icon.is_null() {
            return None;
        }

        let result = hicon_to_png_data_url(large_icon);
        DestroyIcon(large_icon);
        result
    }
}

unsafe fn hicon_to_png_data_url(hicon: HICON) -> Option<String> {
    let mut icon_info: ICONINFO = std::mem::zeroed();
    if GetIconInfo(hicon, &mut icon_info) == 0 {
        return None;
    }

    let hbm_color = icon_info.hbmColor;
    let hbm_mask = icon_info.hbmMask;

    let mut bmp: BITMAP = std::mem::zeroed();
    let target_bm = if !hbm_color.is_null() {
        hbm_color
    } else {
        hbm_mask
    };

    if target_bm.is_null()
        || GetObjectW(
            target_bm,
            std::mem::size_of::<BITMAP>() as i32,
            &mut bmp as *mut _ as *mut std::ffi::c_void,
        ) == 0
    {
        if !hbm_color.is_null() {
            DeleteObject(hbm_color);
        }
        if !hbm_mask.is_null() {
            DeleteObject(hbm_mask);
        }
        return None;
    }

    let width = bmp.bmWidth.max(1) as u32;
    let height = if hbm_color.is_null() {
        (bmp.bmHeight / 2).max(1) as u32
    } else {
        bmp.bmHeight.max(1) as u32
    };

    let hdc = CreateCompatibleDC(std::ptr::null_mut());
    if hdc.is_null() {
        if !hbm_color.is_null() {
            DeleteObject(hbm_color);
        }
        if !hbm_mask.is_null() {
            DeleteObject(hbm_mask);
        }
        return None;
    }

    let mut bmi: BITMAPINFO = std::mem::zeroed();
    bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = width as i32;
    bmi.bmiHeader.biHeight = -(height as i32); // top-down DIB
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB;

    let mut pixels = vec![0u8; (width * height * 4) as usize];
    let old = SelectObject(hdc, target_bm);
    let scanlines = GetDIBits(
        hdc,
        target_bm,
        0,
        height,
        pixels.as_mut_ptr() as *mut std::ffi::c_void,
        &mut bmi,
        DIB_RGB_COLORS,
    );
    SelectObject(hdc, old);
    DeleteDC(hdc);

    if !hbm_color.is_null() {
        DeleteObject(hbm_color);
    }
    if !hbm_mask.is_null() {
        DeleteObject(hbm_mask);
    }

    if scanlines == 0 {
        return None;
    }

    // Check if alpha channel is all zero (legacy icons without alpha)
    let has_alpha = pixels.chunks_exact(4).any(|px| px[3] != 0);
    for px in pixels.chunks_exact_mut(4) {
        // BGRA -> RGBA
        px.swap(0, 2);
        if !has_alpha {
            px[3] = 255;
        }
    }

    let img = RgbaImage::from_raw(width, height, pixels)?;
    let mut buf = Cursor::new(Vec::new());
    img.write_to(&mut buf, ImageFormat::Png).ok()?;
    let encoded = STANDARD.encode(buf.into_inner());
    Some(format!("data:image/png;base64,{}", encoded))
}

/// Load a local image file (jpg/png/webp/bmp/ico) into a data URL for secure webview display.
pub fn load_local_image_data_url(path_str: &str) -> Result<String, String> {
    let path = Path::new(path_str);
    if !path.exists() {
        return Err(format!("Imagem não encontrada: {}", path_str));
    }

    let metadata = fs::metadata(path).map_err(|e| format!("Erro ao ler imagem: {}", e))?;
    if metadata.len() > 15 * 1024 * 1024 {
        return Err("Imagem excede o limite de 15 MB".to_string());
    }

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    let bytes = fs::read(path).map_err(|e| format!("Erro ao abrir imagem: {}", e))?;
    let mime = match ext.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "ico" => "image/x-icon",
        _ => "application/octet-stream",
    };

    Ok(format!("data:{};base64,{}", mime, STANDARD.encode(bytes)))
}

/// Inspect image dimensions without needing to allocate full decoded pixel buffers.
pub fn inspect_image_dimensions(path_str: &str) -> Option<(u32, u32)> {
    let path = Path::new(path_str);
    if !path.exists() {
        return None;
    }
    image::image_dimensions(path).ok()
}
