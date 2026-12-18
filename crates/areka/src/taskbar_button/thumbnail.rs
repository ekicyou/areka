//! タスクバーの縮小図の題名と、絵を描くか空にするかの判断、縮小図に出すゴーストの選び方。

use areka_placement::seat::{GhostSeatId, GhostSeatNames};
use areka_placement::seat_windows::{seat_state, seat_windows};
use areka_session::ghost_session::ghost_seats::orderless_target_seat;
use bevy_ecs::prelude::{Entity, Resource, World};
use wintf::ecs::{WindowHandle, WindowHidden};

use crate::bindings::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateDIBSection, DIB_RGB_COLORS, DWMWA_DISALLOW_PEEK,
    DWMWA_FORCE_ICONIC_REPRESENTATION, DWMWA_HAS_ICONIC_BITMAP, DeleteObject,
    DwmInvalidateIconicBitmaps, DwmSetIconicThumbnail, DwmSetWindowAttribute, E_FAIL, HGDIOBJ,
    HWND, SetWindowTextW,
};

/// 縮小図のゴースト（席・名前・本体側の窓）。
pub(crate) struct ThumbnailGhost {
    pub seat: GhostSeatId,
    pub name: String,
    pub main_window: Option<Entity>,
}

/// 縮小図のゴーストを選ぶ。席が無い、または選んだ席の本体側の窓が隠れているときは `None`。
pub(crate) fn thumbnail_ghost(world: &World) -> Option<ThumbnailGhost> {
    let seat = orderless_target_seat(world)?;
    let name = seat_state::<GhostSeatNames>(world, seat)?.name.clone();
    let main_window = seat_windows(world, seat).and_then(|windows| windows.char_window(0));
    if main_window.is_some_and(|window| {
        world
            .get_entity(window)
            .is_ok_and(|e| e.contains::<WindowHidden>())
    }) {
        return None;
    }
    Some(ThumbnailGhost {
        seat,
        name,
        main_window,
    })
}

/// 判断の材料（World から読んだ事実）。
pub(crate) struct PictureFacts {
    pub exiting: bool,
    pub ghost: bool,
    pub main_window: bool,
    pub wiring: WiringFacts,
}

pub(crate) enum WiringFacts {
    Missing,
    NotAttached,
    Attached { target_visible: Option<bool> },
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum PictureDecision {
    Draw,
    Empty(EmptyReason),
}

/// 空の理由。記録の `reason` 欄に `as_str` で載る。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EmptyReason {
    Exiting,
    NoGhost,
    NoWindow,
    NoWiring,
    NotAttached,
    Hidden,
    NotShownYet,
}

impl EmptyReason {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Exiting => "exiting",
            Self::NoGhost => "no_ghost",
            Self::NoWindow => "no_window",
            Self::NoWiring => "no_wiring",
            Self::NotAttached => "not_attached",
            Self::Hidden => "hidden",
            Self::NotShownYet => "not_shown_yet",
        }
    }
}

/// 判断の順は 終了中 → ゴーストなし → 窓なし → 結線なし → 装着前 → 本体が隠れている → 描く。
pub(crate) fn decide_picture(facts: &PictureFacts) -> PictureDecision {
    let empty = PictureDecision::Empty;
    if facts.exiting {
        return empty(EmptyReason::Exiting);
    }
    if !facts.ghost {
        return empty(EmptyReason::NoGhost);
    }
    if !facts.main_window {
        return empty(EmptyReason::NoWindow);
    }
    match facts.wiring {
        WiringFacts::Missing => empty(EmptyReason::NoWiring),
        WiringFacts::NotAttached => empty(EmptyReason::NotAttached),
        WiringFacts::Attached {
            target_visible: Some(true),
        } => PictureDecision::Draw,
        WiringFacts::Attached { .. } => empty(EmptyReason::Hidden),
    }
}

/// 制御文字を除いた名前。除いた結果が空なら "areka"。前置きは付けない。
pub(crate) fn thumbnail_title(name: &str) -> String {
    let title: String = name.chars().filter(|c| !c.is_control()).collect();
    if title.is_empty() {
        "areka".to_owned()
    } else {
        title
    }
}

/// 縮小図へ渡す絵（乗算済み BGRA・1 行＝幅×4 バイト・上から下）。
pub(crate) struct ThumbnailPicture<'a> {
    pub width: u32,
    pub height: u32,
    pub bytes: &'a [u8],
}

/// 渡せなかった段。記録の `stage` 欄に `as_str` で載る。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HandOverStage {
    Bitmap,
    HandOver,
}

impl HandOverStage {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Bitmap => "bitmap",
            Self::HandOver => "hand_over",
        }
    }
}

#[derive(Debug)]
pub(crate) struct HandOverError {
    pub stage: HandOverStage,
    pub error: windows_core::Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ThumbnailAttribute {
    ForceIconicRepresentation,
    HasIconicBitmap,
    DisallowPeek,
}

/// 縮小図と題名の Win32 の呼び出し（試験で差し替える）。
pub(crate) trait ThumbnailCalls: Resource {
    fn set_attribute(
        &mut self,
        hwnd: WindowHandle,
        attribute: ThumbnailAttribute,
    ) -> windows_core::Result<()>;
    fn hand_over(
        &mut self,
        hwnd: WindowHandle,
        picture: ThumbnailPicture<'_>,
    ) -> Result<(), HandOverError>;
    fn invalidate(&mut self, hwnd: WindowHandle) -> windows_core::Result<()>;
    fn set_title(&mut self, hwnd: WindowHandle, title: &str) -> windows_core::Result<()>;
}

/// 本物の Win32 の呼び出し。
#[derive(Resource)]
pub(crate) struct Win32Thumbnail;

impl ThumbnailCalls for Win32Thumbnail {
    fn set_attribute(
        &mut self,
        hwnd: WindowHandle,
        attribute: ThumbnailAttribute,
    ) -> windows_core::Result<()> {
        let attribute = match attribute {
            ThumbnailAttribute::ForceIconicRepresentation => DWMWA_FORCE_ICONIC_REPRESENTATION,
            ThumbnailAttribute::HasIconicBitmap => DWMWA_HAS_ICONIC_BITMAP,
            ThumbnailAttribute::DisallowPeek => DWMWA_DISALLOW_PEEK,
        };
        let on = windows_core::BOOL(1);
        // SAFETY: `on` は呼び出しの間生きている BOOL で、その大きさを添えて渡す。DWM は読むだけで
        // 保持しない。窓が壊れていれば失敗が返る。
        unsafe {
            DwmSetWindowAttribute(
                hwnd.as_raw() as HWND,
                attribute as u32,
                (&raw const on).cast(),
                size_of::<windows_core::BOOL>() as u32,
            )
        }
        .ok()
    }

    fn hand_over(
        &mut self,
        hwnd: WindowHandle,
        picture: ThumbnailPicture<'_>,
    ) -> Result<(), HandOverError> {
        let bitmap_error = |error| HandOverError {
            stage: HandOverStage::Bitmap,
            error,
        };
        let (Ok(width), Ok(height)) = (i32::try_from(picture.width), i32::try_from(picture.height))
        else {
            return Err(bitmap_error(windows_core::Error::from_hresult(E_FAIL)));
        };
        let len = picture.width as usize * picture.height as usize * 4;
        if picture.bytes.len() != len {
            return Err(bitmap_error(windows_core::Error::from_hresult(E_FAIL)));
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB as u32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        // SAFETY: `info` と `bits` は呼び出しの間生きている。DIB_RGB_COLORS なので HDC は null でよく、
        // 区画も null で OS が画素の領域を確保する。失敗すれば null が返る。
        let bitmap = unsafe {
            CreateDIBSection(
                std::ptr::null_mut(),
                &info,
                DIB_RGB_COLORS as u32,
                &mut bits,
                std::ptr::null_mut(),
                0,
            )
        };
        if bitmap.is_null() {
            return Err(bitmap_error(windows_core::Error::from_thread()));
        }
        let handed = if bits.is_null() {
            Err(bitmap_error(windows_core::Error::from_hresult(E_FAIL)))
        } else {
            // SAFETY: `bits` は上下を逆にした 32 ビットの DIB の画素の領域で、大きさは幅×高さ×4＝`len`。
            // `picture.bytes` も `len` バイトで、OS が確保した領域と重ならない。
            unsafe {
                std::ptr::copy_nonoverlapping(picture.bytes.as_ptr(), bits.cast::<u8>(), len)
            };
            // SAFETY: `bitmap` はこの関数が作った有効な絵で、DWM は写しを取るので呼んだ後に捨ててよい。
            // 窓が壊れていれば失敗が返る。
            unsafe { DwmSetIconicThumbnail(hwnd.as_raw() as HWND, bitmap, 0) }
                .ok()
                .map_err(|error| HandOverError {
                    stage: HandOverStage::HandOver,
                    error,
                })
        };
        // SAFETY: `bitmap` はこの関数が作り、どこにも選び込まれていない絵で、ここで 1 回だけ捨てる。
        if !unsafe { DeleteObject(bitmap as HGDIOBJ) }.as_bool() {
            tracing::warn!(
                event = "taskbar_thumbnail_bitmap_leaked",
                "[taskbar_thumbnail] 縮小図の絵を捨てられない（DeleteObject の失敗）"
            );
        }
        handed
    }

    fn invalidate(&mut self, hwnd: WindowHandle) -> windows_core::Result<()> {
        // SAFETY: 窓の取っ手を値で渡すだけで、窓が壊れていれば失敗が返る。
        unsafe { DwmInvalidateIconicBitmaps(hwnd.as_raw() as HWND) }.ok()
    }

    fn set_title(&mut self, hwnd: WindowHandle, title: &str) -> windows_core::Result<()> {
        let title = windows_core::HSTRING::from(title);
        // SAFETY: `title` は NUL 終端の UTF-16 で、呼び出しの間生きている。窓が壊れていれば失敗が返る。
        unsafe { SetWindowTextW(hwnd.as_raw() as HWND, windows_core::PCWSTR(title.as_ptr())) }.ok()
    }
}

#[cfg(test)]
#[path = "thumbnail_tests.rs"]
mod tests;
