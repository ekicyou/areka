//! 一覧の絵の画素作り。

use std::path::Path;
use std::ptr::null_mut;

use windows_core::{GUID, Interface};

use crate::api::IconPixels;
use crate::bindings::{
    CLSCTX_INPROC_SERVER, CLSID_WICImagingFactory, CoCreateInstance, GUID_WICPixelFormat32bppBGRA,
    GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory,
};
use crate::reactor_thread::menu_row::call;
use crate::reactor_thread::tray_picture::{FilePicture, OwnedIcon, read_file};

/// ファイルの絵を、α を掛けた BGRA8 の一辺 `side` の正方形にする（呼ぶスレッドの COM は初期化済み）。
#[cfg_attr(not(test), expect(dead_code, reason = "一覧の絵の読み手がまだ無い"))]
fn read_pixels(
    path: &Path,
    decode: fn(&Path) -> Result<IconPixels, String>,
    side: u32,
) -> Result<Vec<u8>, String> {
    match read_file(path, decode, side)? {
        FilePicture::Icon(icon) => icon_pixels(&icon, side),
        FilePicture::Pixels(mut pixels) => {
            premultiply(&mut pixels);
            Ok(pixels)
        }
    }
}

/// アイコンの取っ手を、α を掛けた BGRA8 に直す。α の無い古い形のアイコンの透明は WIC が抜きの面から作る。
fn icon_pixels(icon: &OwnedIcon, side: u32) -> Result<Vec<u8>, String> {
    let mut factory: Option<IWICImagingFactory> = None;
    // SAFETY: the out slot is an `Option` of the interface whose IID is passed; on success COM
    // writes one owned pointer there and the `Option` releases it.
    unsafe {
        CoCreateInstance(
            &CLSID_WICImagingFactory,
            null_mut(),
            CLSCTX_INPROC_SERVER as u32,
            &IWICImagingFactory::IID,
            (&raw mut factory).cast(),
        )
    }
    .ok()
    .map_err(call("CoCreateInstance"))?;
    let factory = factory.ok_or("CoCreateInstance: no factory")?;
    // SAFETY: the handle is a live icon that `icon` owns for the whole call.
    let bitmap = unsafe { factory.CreateBitmapFromHICON(icon.handle()) }
        .map_err(call("CreateBitmapFromHICON"))?;

    let (mut width, mut height) = (0, 0);
    // SAFETY: both arguments are writable locals.
    unsafe { bitmap.GetSize(&mut width, &mut height) }
        .ok()
        .map_err(call("GetSize"))?;
    if (width, height) != (side, side) {
        return Err(format!("icon is {width}x{height}, expected {side}x{side}"));
    }
    let mut format = GUID::zeroed();
    // SAFETY: the argument is a writable local GUID.
    unsafe { bitmap.GetPixelFormat(&mut format) }
        .ok()
        .map_err(call("GetPixelFormat"))?;
    let straight = format == GUID_WICPixelFormat32bppBGRA;
    if !straight && format != GUID_WICPixelFormat32bppPBGRA {
        return Err(format!("unexpected icon pixel format {format:?}"));
    }

    let stride = side * 4;
    let mut pixels = vec![0u8; stride as usize * side as usize];
    // SAFETY: the buffer holds `side` rows of `stride` bytes, the size just checked against the
    // bitmap; a null rectangle copies the whole bitmap.
    unsafe { bitmap.CopyPixels(None, stride, pixels.len() as u32, pixels.as_mut_ptr()) }
        .ok()
        .map_err(call("CopyPixels"))?;
    if straight {
        premultiply(&mut pixels);
    }
    Ok(pixels)
}

fn premultiply(bgra: &mut [u8]) {
    for [b, g, r, a] in bgra.as_chunks_mut::<4>().0 {
        for c in [b, g, r] {
            *c = ((u32::from(*c) * u32::from(*a) + 127) / 255) as u8;
        }
    }
}

#[cfg(test)]
#[path = "menu_picture_tests.rs"]
mod tests;
