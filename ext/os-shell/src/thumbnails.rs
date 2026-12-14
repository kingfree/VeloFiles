//! Native Windows Shell thumbnail extraction (video posters, Office documents, PDFs, ...).
//!
//! VeloFiles renders raster images directly through NSH's `<Image>`, but video files have no
//! inline renderer until Quick Look opens them. Windows File Explorer shows a poster frame for
//! those files by asking shell thumbnail providers (`IShellItemImageFactory`) for a bitmap; this
//! module exposes the same bitmap as a base64 JPEG data URI so Grid view and the Details pane can
//! show matching thumbnails.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use crate::icons::base64_encode;

/// Maximum number of extracted thumbnails kept in memory (path + mtime + size keyed).
const MAX_CACHE_ENTRIES: usize = 256;
/// Upper bound for the requested thumbnail edge; larger requests waste shell work and memory.
const MAX_EDGE_PX: u32 = 512;

fn thumbnail_cache() -> &'static Mutex<HashMap<String, Option<String>>> {
    static CACHE: OnceLock<Mutex<HashMap<String, Option<String>>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Releases every cached thumbnail data URI (called when the app trims idle memory).
pub fn trim_thumbnail_cache() {
    if let Ok(mut cache) = thumbnail_cache().lock() {
        cache.clear();
        cache.shrink_to_fit();
    }
}

/// Returns a `data:image/jpeg;base64,...` thumbnail for `path`, or `None` when the shell has no
/// thumbnail provider for the file (or extraction fails).
///
/// The thumbnail is cached in memory, keyed by path, modification time, file size and requested
/// edge length, so revisiting a folder does not wake the shell thumbnail handler again.
pub fn thumbnail_data_uri(path: &str, max_edge: u32) -> Option<String> {
    if path.is_empty() {
        return None;
    }
    let edge = max_edge.clamp(32, MAX_EDGE_PX);
    let key = thumbnail_cache_key(path, edge);

    if let Ok(cache) = thumbnail_cache().lock() {
        if let Some(hit) = cache.get(&key) {
            return hit.clone();
        }
    }

    let result = extract_shell_thumbnail(path, edge);
    if let Ok(mut cache) = thumbnail_cache().lock() {
        if cache.len() >= MAX_CACHE_ENTRIES {
            cache.clear();
        }
        cache.insert(key, result.clone());
    }
    result
}

fn thumbnail_cache_key(path: &str, edge: u32) -> String {
    let (modified_ns, len) = std::fs::metadata(path)
        .ok()
        .map(|meta| {
            let modified_ns = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            (modified_ns, meta.len())
        })
        .unwrap_or((0, 0));
    format!(
        "{}\0{modified_ns}\0{len}\0{edge}",
        path.to_ascii_lowercase()
    )
}

/// Encodes opaque RGBA pixels into a JPEG data URI (video posters are photographic frames,
/// which stay small as JPEG and would be several times larger as lossless PNG).
fn encode_rgba_jpeg_data_uri(width: u32, height: u32, rgba: &[u8]) -> Option<String> {
    if width == 0 || height == 0 || rgba.len() < (width as usize) * (height as usize) * 4 {
        return None;
    }
    let mut rgb = Vec::with_capacity((width as usize) * (height as usize) * 3);
    for px in rgba.chunks_exact(4) {
        let alpha = px[3] as u32;
        for channel in &px[..3] {
            // JPEG has no alpha; composite any transparent pixels over white.
            rgb.push(((*channel as u32 * alpha + 255 * (255 - alpha)) / 255) as u8);
        }
    }
    let mut jpeg = Vec::new();
    jpeg_encoder::Encoder::new(&mut jpeg, 82)
        .encode(
            &rgb,
            width as u16,
            height as u16,
            jpeg_encoder::ColorType::Rgb,
        )
        .ok()?;
    Some(format!("data:image/jpeg;base64,{}", base64_encode(&jpeg)))
}

#[cfg(windows)]
fn extract_shell_thumbnail(path: &str, edge: u32) -> Option<String> {
    use windows::Win32::Foundation::SIZE;
    use windows::Win32::UI::Shell::{
        IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_BIGGERSIZEOK,
        SIIGBF_THUMBNAILONLY,
    };
    use windows::core::PCWSTR;

    struct ComInitGuard {
        should_uninit: bool,
    }

    impl Drop for ComInitGuard {
        fn drop(&mut self) {
            if self.should_uninit {
                unsafe { windows::Win32::System::Com::CoUninitialize() };
            }
        }
    }

    let hr = unsafe {
        windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_APARTMENTTHREADED
                | windows::Win32::System::Com::COINIT_DISABLE_OLE1DDE,
        )
    };
    let _com_guard = ComInitGuard {
        should_uninit: hr.is_ok(),
    };

    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    let factory: IShellItemImageFactory =
        unsafe { SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None).ok()? };
    let hbitmap = unsafe {
        factory
            .GetImage(
                SIZE {
                    cx: edge as i32,
                    cy: edge as i32,
                },
                SIIGBF_THUMBNAILONLY | SIIGBF_BIGGERSIZEOK,
            )
            .ok()?
    };

    let pixels = unsafe { hbitmap_to_rgba(hbitmap) };
    pixels.and_then(|(width, height, rgba)| encode_rgba_jpeg_data_uri(width, height, &rgba))
}

/// Reads a 32-bit shell bitmap into straight (unpremultiplied) RGBA pixels and destroys it.
#[cfg(windows)]
unsafe fn hbitmap_to_rgba(
    hbitmap: windows::Win32::Graphics::Gdi::HBITMAP,
) -> Option<(u32, u32, Vec<u8>)> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAP, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits,
        GetObjectW, HGDIOBJ, ReleaseDC,
    };

    let mut bitmap: BITMAP = unsafe { std::mem::zeroed() };
    let got_bitmap = unsafe {
        GetObjectW(
            hbitmap,
            std::mem::size_of::<BITMAP>() as i32,
            Some((&mut bitmap as *mut BITMAP).cast()),
        )
    };
    let width = bitmap.bmWidth.max(0) as u32;
    let height = bitmap.bmHeight.max(0) as u32;
    if got_bitmap == 0 || width == 0 || height == 0 || width > 512 || height > 512 {
        unsafe {
            let _ = DeleteObject(HGDIOBJ(hbitmap.0));
        };
        return None;
    }

    let mut header: BITMAPINFOHEADER = unsafe { std::mem::zeroed() };
    header.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    header.biWidth = width as i32;
    header.biHeight = -(height as i32);
    header.biPlanes = 1;
    header.biBitCount = 32;
    header.biCompression = BI_RGB.0;

    let mut bgra = vec![0u8; (width as usize) * (height as usize) * 4];
    let hdc = unsafe { GetDC(HWND(std::ptr::null_mut())) };
    let lines = unsafe {
        GetDIBits(
            hdc,
            hbitmap,
            0,
            height,
            Some(bgra.as_mut_ptr().cast()),
            (&mut header as *mut BITMAPINFOHEADER).cast(),
            DIB_RGB_COLORS,
        )
    };
    unsafe { ReleaseDC(HWND(std::ptr::null_mut()), hdc) };
    unsafe {
        let _ = DeleteObject(HGDIOBJ(hbitmap.0));
    };

    if lines == 0 {
        return None;
    }

    // Shell bitmaps occasionally arrive as opaque DDBs with a fully-zero alpha channel.
    if bgra.chunks_exact(4).all(|px| px[3] == 0) {
        for px in bgra.chunks_exact_mut(4) {
            px[3] = 255;
        }
    } else {
        // HBITMAP pixels are premultiplied; JPEG expects straight alpha.
        for px in bgra.chunks_exact_mut(4) {
            let alpha = px[3] as u32;
            if alpha > 0 && alpha < 255 {
                for channel in 0..3 {
                    px[channel] = ((px[channel] as u32 * 255 + alpha / 2) / alpha).min(255) as u8;
                }
            }
        }
    }

    for px in bgra.chunks_exact_mut(4) {
        px.swap(0, 2);
    }

    Some((width, height, bgra))
}

#[cfg(not(windows))]
fn extract_shell_thumbnail(_path: &str, _edge: u32) -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_rgba_pixels_as_jpeg_data_uri() {
        let uri = encode_rgba_jpeg_data_uri(2, 2, &[255u8; 16]).expect("jpeg data uri");
        assert!(uri.starts_with("data:image/jpeg;base64,/9j/"));
        assert!(encode_rgba_jpeg_data_uri(2, 2, &[0u8; 4]).is_none());
    }

    #[test]
    fn cache_key_tracks_path_size_and_edge() {
        let a = thumbnail_cache_key("C:\\clips\\a.mp4", 256);
        let b = thumbnail_cache_key("c:\\clips\\a.mp4", 256);
        assert_eq!(a, b);
        assert_ne!(a, thumbnail_cache_key("C:\\clips\\a.mp4", 128));
    }
}
