//! Ícones do shell do Windows -> data URL PNG (com cache em memória).

use crate::util::{base64, png_rgba};
use std::{
    collections::HashMap,
    ffi::c_void,
    mem::size_of,
    sync::{Mutex, OnceLock},
};
use windows::{
    core::PCWSTR,
    Win32::{
        Foundation::HWND,
        Graphics::Gdi::*,
        Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES,
        UI::{Controls::*, Shell::*, WindowsAndMessaging::*},
    },
};

static CACHE: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();

pub fn data_url(path: &str) -> Option<String> {
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(v) = cache.lock().ok()?.get(path) {
        return Some(v.clone());
    }
    let (w, h, rgba) = extract(path)?;
    let url = format!("data:image/png;base64,{}", base64(&png_rgba(w, h, &rgba)));
    cache.lock().ok()?.insert(path.to_string(), url.clone());
    Some(url)
}

fn extract(path: &str) -> Option<(u32, u32, Vec<u8>)> {
    unsafe {
        let wide: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();
        let mut sfi = SHFILEINFOW::default();
        let r = SHGetFileInfoW(
            PCWSTR(wide.as_ptr()),
            FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut sfi as *mut SHFILEINFOW),
            size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        );
        if r == 0 || sfi.hIcon.is_invalid() {
            return None;
        }
        let mut hicon = sfi.hIcon;
        if let Some(big) = big_icon(path) {
            let _ = DestroyIcon(hicon);
            hicon = big;
        }
        let mut ii = ICONINFO::default();
        if GetIconInfo(hicon, &mut ii).is_err() {
            let _ = DestroyIcon(hicon);
            return None;
        }

        let mut result = None;
        let mut bmp = BITMAP::default();
        let got = GetObjectW(
            HGDIOBJ(ii.hbmColor.0),
            size_of::<BITMAP>() as i32,
            Some(&mut bmp as *mut BITMAP as *mut c_void),
        );
        if got > 0 && bmp.bmWidth > 0 && bmp.bmHeight > 0 {
            let (w, h) = (bmp.bmWidth, bmp.bmHeight);
            let mut bi = BITMAPINFO::default();
            bi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            bi.bmiHeader.biWidth = w;
            bi.bmiHeader.biHeight = -h; // top-down
            bi.bmiHeader.biPlanes = 1;
            bi.bmiHeader.biBitCount = 32;
            bi.bmiHeader.biCompression = 0; // BI_RGB
            let mut buf = vec![0u8; (w * h * 4) as usize];
            let hdc = GetDC(HWND::default());
            let lines = GetDIBits(
                hdc,
                ii.hbmColor,
                0,
                h as u32,
                Some(buf.as_mut_ptr() as *mut c_void),
                &mut bi,
                DIB_RGB_COLORS,
            );
            ReleaseDC(HWND::default(), hdc);
            if lines > 0 {
                let mut any_alpha = false;
                for px in buf.chunks_exact_mut(4) {
                    px.swap(0, 2); // BGRA -> RGBA
                    any_alpha |= px[3] != 0;
                }
                if !any_alpha {
                    for px in buf.chunks_exact_mut(4) {
                        px[3] = 255;
                    }
                }
                result = Some((w as u32, h as u32, buf));
            }
        }
        let _ = DeleteObject(HGDIOBJ(ii.hbmColor.0));
        let _ = DeleteObject(HGDIOBJ(ii.hbmMask.0));
        let _ = DestroyIcon(hicon);
        result
    }
}

/// Ícone de 48 px da lista de imagens do sistema (mais nítido que os 32 px).
unsafe fn big_icon(path: &str) -> Option<HICON> {
    let wide: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();
    let mut sfi = SHFILEINFOW::default();
    let r = SHGetFileInfoW(
        PCWSTR(wide.as_ptr()),
        FILE_FLAGS_AND_ATTRIBUTES(0),
        Some(&mut sfi as *mut SHFILEINFOW),
        size_of::<SHFILEINFOW>() as u32,
        SHGFI_SYSICONINDEX,
    );
    if r == 0 {
        return None;
    }
    let list: IImageList = SHGetImageList(SHIL_EXTRALARGE as i32).ok()?;
    list.GetIcon(sfi.iIcon, ILD_TRANSPARENT.0 as u32).ok()
}
