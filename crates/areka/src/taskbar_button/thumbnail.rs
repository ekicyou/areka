//! タスクバーの縮小図の題名と、絵を描くか空にするかの判断、縮小図に出すゴーストの選び方。

use areka_emo_present::presenter::ShownPictureChanged;
use areka_interface::exit::FirstExit;
use areka_interface::seat_current::GhostSeatCurrent;
use areka_placement::seat::{GhostSeat, GhostSeatId, GhostSeatNames, in_seat_map};
use areka_placement::seat_windows::{seat_state, seat_windows};
use areka_placement::spawn::GhostWindowMarker;
use areka_runtime::frame::RuntimeWiring;
use areka_runtime::layer_notice_drain::drain_layer_notices;
use areka_runtime::target_map::shell_target;
use areka_session::ghost_session::ghost_seats::orderless_target_seat;
use bevy_ecs::component::Mutable;
use bevy_ecs::prelude::{
    Added, Component, Entity, Insert, IntoScheduleConfigs, On, Query, Remove, ResMut, Resource,
    With, World,
};
use bevy_ecs::schedule::Schedules;
use tracing::{debug, error, info, warn};
use wintf::ecs::{FrameFinalize, WindowHandle, WindowHidden};

use super::TaskbarButtonWindow;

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
pub(crate) trait ThumbnailCalls: Resource + Component<Mutability = Mutable> {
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

/// 縮小図の本物の呼び出しと印を入れ、印を立てる observer と刻みの終わりの系を登録する。
pub(crate) fn install(world: &mut World) {
    world.insert_resource(Win32Thumbnail);
    world.init_resource::<ThumbnailWatch>();
    add_observers(world);
    world.resource_mut::<Schedules>().add_systems(
        FrameFinalize,
        (
            on_thumbnail_window_created::<Win32Thumbnail>,
            sync_thumbnail::<Win32Thumbnail>,
        )
            .chain(),
    );
}

/// 変わった時点で `ThumbnailWatch` に印を立てる observer（OS は呼ばない）。
fn add_observers(world: &mut World) {
    world.add_observer(
        |on: On<ShownPictureChanged>, watch: Option<ResMut<ThumbnailWatch>>| {
            if let Some(mut watch) = watch {
                watch.changed_windows.push(on.window);
            }
        },
    );
    world.add_observer(
        |_: On<Insert<(GhostSeatNames, GhostSeatCurrent)>>,
         watch: Option<ResMut<ThumbnailWatch>>| { raise_reselect(watch) },
    );
    world.add_observer(
        |_: On<Remove<GhostSeat>>, watch: Option<ResMut<ThumbnailWatch>>| raise_reselect(watch),
    );
    world.add_observer(
        |_: On<Insert<WindowHidden>>, watch: Option<ResMut<ThumbnailWatch>>| raise_reselect(watch),
    );
    world.add_observer(
        |_: On<Remove<WindowHidden>>, watch: Option<ResMut<ThumbnailWatch>>| raise_reselect(watch),
    );
    world.add_observer(
        |_: On<Remove<GhostWindowMarker>>, watch: Option<ResMut<ThumbnailWatch>>| {
            raise_reselect(watch)
        },
    );
}

fn raise_reselect(watch: Option<ResMut<ThumbnailWatch>>) {
    if let Some(mut watch) = watch {
        watch.reselect = true;
    }
}

/// 印があれば、縮小図の無効化と題名の書き直しをそれぞれ高々 1 回出す。絵は描かない。
pub(crate) fn sync_thumbnail<C: ThumbnailCalls>(world: &mut World) {
    let Some(mut watch) = world.get_resource_mut::<ThumbnailWatch>() else {
        resource_missing("ThumbnailWatch");
        return;
    };
    if !watch.reselect && watch.changed_windows.is_empty() {
        return;
    }
    let reselect = std::mem::take(&mut watch.reselect);
    push_changes::<C>(world, reselect);
    world
        .resource_mut::<ThumbnailWatch>()
        .changed_windows
        .clear();
}

fn push_changes<C: ThumbnailCalls>(world: &mut World, reselect: bool) {
    if world.contains_resource::<FirstExit>() {
        return;
    }
    let Some(hwnd) = world
        .query_filtered::<&WindowHandle, With<TaskbarButtonWindow>>()
        .iter(world)
        .next()
        .copied()
    else {
        return;
    };
    let ghost = thumbnail_ghost(world);
    let watch = world.resource::<ThumbnailWatch>();
    let main_changed = ghost
        .as_ref()
        .and_then(|g| g.main_window)
        .is_some_and(|w| watch.changed_windows.contains(&w));
    let invalidate = (reselect || main_changed) && watch.requested_since_invalidate;
    let title = ghost
        .as_ref()
        .filter(|_| reselect)
        .map(|g| thumbnail_title(&g.name))
        .filter(|t| watch.title.as_ref() != Some(t));
    if !invalidate && title.is_none() {
        return;
    }
    let seat = ghost.as_ref().map(|g| g.seat.get());
    let Some(mut calls) = world.get_resource_mut::<C>() else {
        resource_missing(std::any::type_name::<C>());
        return;
    };
    let invalidated = invalidate.then(|| calls.invalidate(hwnd));
    let titled = title.map(|t| {
        let result = calls.set_title(hwnd, &t);
        (t, result)
    });

    let mut watch = world.resource_mut::<ThumbnailWatch>();
    match invalidated {
        Some(Ok(())) => watch.requested_since_invalidate = false,
        Some(Err(error)) => warn!(
            event = "taskbar_thumbnail_invalidate_failed",
            seat,
            error = %error,
            "[taskbar_thumbnail] 縮小図の絵の控えを捨てさせられない。次の変化でもう 1 度呼ぶ"
        ),
        None => {}
    }
    match titled {
        Some((title, Ok(()))) => {
            info!(
                event = "taskbar_title_set",
                seat,
                title = title.as_str(),
                "[taskbar_thumbnail] タスクバーの題名を書いた"
            );
            watch.title = Some(title);
        }
        Some((title, Err(error))) => warn!(
            event = "taskbar_title_failed",
            seat,
            title = title.as_str(),
            error = %error,
            "[taskbar_thumbnail] タスクバーの題名を書けない。次の選び直しで書き直す"
        ),
        None => {}
    }
}

/// 変わった時点で立てる印と、この刻みに絵が替わった窓。
#[derive(Resource)]
pub(crate) struct ThumbnailWatch {
    pub reselect: bool,
    pub changed_windows: Vec<Entity>,
    /// 偽の間は DWM が絵の控えを捨てたままで、次に縮小図を出すとき必ず求めてくるので、もう無効化しない。
    pub requested_since_invalidate: bool,
    pub title: Option<String>,
}

impl Default for ThumbnailWatch {
    fn default() -> Self {
        Self {
            reselect: false,
            changed_windows: Vec::new(),
            requested_since_invalidate: true,
            title: None,
        }
    }
}

fn on_thumbnail_window_created<C: ThumbnailCalls>(
    created: Query<&WindowHandle, (With<TaskbarButtonWindow>, Added<WindowHandle>)>,
    mut calls: ResMut<C>,
    mut watch: ResMut<ThumbnailWatch>,
) {
    for &hwnd in &created {
        for attribute in [
            ThumbnailAttribute::ForceIconicRepresentation,
            ThumbnailAttribute::HasIconicBitmap,
            ThumbnailAttribute::DisallowPeek,
        ] {
            if let Err(error) = calls.set_attribute(hwnd, attribute) {
                warn!(
                    event = "taskbar_thumbnail_attribute_failed",
                    attribute = ?attribute,
                    error = %error,
                    "[taskbar_thumbnail] 縮小図の属性を立てられない。残りの属性は試す"
                );
            }
        }
        watch.reselect = true;
    }
}

/// 縮小図の要求に答える（`OnIconicThumbnail` に差す関数・World 借用中に呼ばれる）。
pub(crate) fn answer_thumbnail<C: ThumbnailCalls>(
    world: &mut World,
    entity: Entity,
    max_width: u32,
    max_height: u32,
) {
    answer_with::<C>(world, entity, (max_width, max_height));
    drain_layer_notices(world);
}

fn answer_with<C: ThumbnailCalls>(
    world: &mut World,
    entity: Entity,
    max @ (max_width, max_height): (u32, u32),
) {
    let Some(&hwnd) = world.get::<WindowHandle>(entity) else {
        warn!(
            event = "taskbar_thumbnail_failed",
            stage = "window",
            entity = ?entity,
            "[taskbar_thumbnail] 窓の取っ手が無いので縮小図の絵を渡さない"
        );
        return;
    };
    if max_width == 0 || max_height == 0 {
        warn!(
            event = "taskbar_thumbnail_failed",
            stage = "limit",
            width = max_width,
            height = max_height,
            "[taskbar_thumbnail] 縮小図の上限の辺が 0 なので絵を渡さない"
        );
        return;
    }
    let Some(mut watch) = world.get_resource_mut::<ThumbnailWatch>() else {
        resource_missing("ThumbnailWatch");
        return;
    };
    watch.requested_since_invalidate = true;

    let target = shell_target(0);
    let ghost = thumbnail_ghost(world);
    let wiring = ghost
        .as_ref()
        .and_then(|g| in_seat_map::<RuntimeWiring>(world, g.seat));
    let facts = PictureFacts {
        exiting: world.contains_resource::<FirstExit>(),
        ghost: ghost.is_some(),
        main_window: ghost.as_ref().is_some_and(|g| g.main_window.is_some()),
        wiring: match wiring {
            None => WiringFacts::Missing,
            Some(w) if !w.attached() => WiringFacts::NotAttached,
            Some(w) => WiringFacts::Attached {
                target_visible: w.presenter.target_visible(target),
            },
        },
    };
    let drawn = match decide_picture(&facts) {
        PictureDecision::Empty(reason) => Err(reason.as_str()),
        PictureDecision::Draw => {
            match wiring.and_then(|w| w.presenter.compose_last_shown_within(target, max)) {
                Some(Ok(surface)) => Ok(surface),
                Some(Err(error)) => {
                    warn!(
                        event = "taskbar_thumbnail_failed",
                        stage = "render",
                        seat = ghost.as_ref().map(|g| g.seat.get()),
                        ghost = ghost.as_ref().map(|g| g.name.as_str()),
                        error = %error,
                        "[taskbar_thumbnail] 縮小図の絵を描けない。空の絵を渡す"
                    );
                    Err("render_failed")
                }
                None => Err(EmptyReason::NotShownYet.as_str()),
            }
        }
    };
    let picture = drawn.as_ref().map(|s| ThumbnailPicture {
        width: s.width(),
        height: s.height(),
        bytes: s.bytes(),
    });
    let Some(mut calls) = world.get_resource_mut::<C>() else {
        resource_missing(std::any::type_name::<C>());
        return;
    };
    deliver(
        &mut *calls,
        hwnd,
        max,
        ghost.as_ref(),
        picture.map_err(|r| *r),
    );
}

fn resource_missing(resource: &str) {
    error!(
        event = "taskbar_thumbnail_failed",
        stage = "resource",
        resource,
        "[taskbar_thumbnail] 縮小図の資源が World に無いので OS を呼ばない"
    );
}

/// 絵を渡す。描いた絵を渡せなければ、上限の大きさの空の絵を 1 回だけ渡し直す。
fn deliver<C: ThumbnailCalls>(
    calls: &mut C,
    hwnd: WindowHandle,
    max: (u32, u32),
    ghost: Option<&ThumbnailGhost>,
    drawn: Result<ThumbnailPicture<'_>, &'static str>,
) {
    let seat = ghost.map(|g| g.seat.get());
    let name = ghost.map(|g| g.name.as_str());
    let mut hand = |picture: ThumbnailPicture<'_>, reason: Option<&str>| {
        let (width, height) = (picture.width, picture.height);
        match calls.hand_over(hwnd, picture) {
            Ok(()) => {
                debug!(
                    event = "taskbar_thumbnail_handed",
                    seat,
                    ghost = name,
                    width,
                    height,
                    max_width = max.0,
                    max_height = max.1,
                    empty = reason.is_some(),
                    reason,
                    "[taskbar_thumbnail] 縮小図の絵を渡した"
                );
                true
            }
            Err(e) => {
                warn!(
                    event = "taskbar_thumbnail_failed",
                    stage = e.stage.as_str(),
                    seat,
                    ghost = name,
                    error = %e.error,
                    "[taskbar_thumbnail] 縮小図の絵を渡せない"
                );
                false
            }
        }
    };
    let reason = match drawn {
        Ok(picture) => {
            let centered = centered_picture(&picture, max);
            let padded = ThumbnailPicture {
                width: max.0,
                height: max.1,
                bytes: &centered,
            };
            if hand(padded, None) {
                return;
            }
            "hand_over_failed"
        }
        Err(reason) => reason,
    };
    let clear = clear_picture(max.0, max.1);
    hand(
        ThumbnailPicture {
            width: max.0,
            height: max.1,
            bytes: &clear,
        },
        Some(reason),
    );
}

/// 描いた絵を上限の大きさの透けた絵の中央に置く（はみ出す分は切る）。α が全部 0 なら 1 画素だけ α を 1 にする。
///
/// 上限より小さい絵を渡すと、DWM は絵を描き直すうちに縮小図の箱を上限の大きさへ広げ、絵をその箱へ
/// 引き伸ばすことがある（実機で、動き続ける面の縮小図が横に伸びた）。上限と同じ大きさなら伸ばす余地が無い。
pub(crate) fn centered_picture(picture: &ThumbnailPicture<'_>, max: (u32, u32)) -> Vec<u8> {
    let (w, h) = (picture.width.min(max.0), picture.height.min(max.1));
    let (left, top) = ((max.0 - w) / 2, (max.1 - h) / 2);
    let mut bytes = vec![0u8; max.0 as usize * max.1 as usize * 4];
    let row = w as usize * 4;
    for y in 0..h as usize {
        let from = y * picture.width as usize * 4;
        let to = ((top as usize + y) * max.0 as usize + left as usize) * 4;
        bytes[to..to + row].copy_from_slice(&picture.bytes[from..from + row]);
    }
    if bytes.as_chunks::<4>().0.iter().all(|px| px[3] == 0)
        && let Some(alpha) = bytes.get_mut(3)
    {
        *alpha = 1;
    }
    bytes
}

/// 縮小図の空の絵（上限の大きさ・ほぼ全部透けた乗算済み BGRA）。
pub(crate) fn clear_picture(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = vec![0u8; width as usize * height as usize * 4];
    // DWM は α が全部 0 の絵を α の無い絵として読み、黒い四角で出すので、1 画素だけ α を 1 にする。
    if let Some(alpha) = bytes.get_mut(3) {
        *alpha = 1;
    }
    bytes
}

#[cfg(test)]
#[path = "thumbnail_tests.rs"]
mod tests;
