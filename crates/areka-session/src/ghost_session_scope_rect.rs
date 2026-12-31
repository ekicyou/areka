//! 窓の矩形の読み手。
//!
//! `currentghost.scope(ID).rect`・`currentghost.balloon.scope(ID).rect` は、読まれた時に
//! スコープ → 窓の印の表で窓を引き、今の矩形を 1 回だけ読んで「左,上,右,下」で答える。
//! 余白で広げた窓は立つ矩形を答え、余白の無い窓は OS に聞く。
//! `currentghost.balloon.scope(ID).x`・`.y` は同じ 1 回の読みの左・上だけを答える。
//! `currentghost.balloon.count` は表のバルーンの窓の印の数を答える。
//! 値は写しにも保存にも載せない（プル）。画面に出ているかは見ない。

use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

use areka_ghost::GhostRuntime;
use areka_sylphya::{PropPath, PullShape, PullSource, Selector, SylphyaReader};
use bevy_ecs::prelude::*;
use wintf::ecs::window::standing_rect;
use wintf::ecs::{FrameFinalize, WindowHandle};

use areka_placement::seat::{GhostSeat, GhostSeatId, GhostSeatNames};
use areka_placement::seat_windows::{put_seat_state, seat_windows};
use areka_placement::spawn::GhostWindows;

/// 窓の印（HWND の生の値）。HWND はスレッドをまたいで送れないので値で持つ。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowKey(pub isize);

/// 画面の矩形（物理の画素・仮想画面の座標・右と下は外の最初の画素）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// 窓の印から今の矩形を 1 回で読む関数。`None` は窓が無い（壊れた・読めない）。
pub(crate) type WindowRectFn = Arc<dyn Fn(WindowKey) -> Option<ScreenRect> + Send + Sync>;

/// 読み手が答える窓の種類。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RectTarget {
    Character,
    Balloon,
}

/// 読み手が答える矩形の部分。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RectPart {
    /// `左,上,右,下` の 4 つ。
    Whole,
    Left,
    Top,
}

/// スコープ 1 つの窓の印（印が無い＝窓ができる前）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ScopeWindowKeys {
    pub character: Option<WindowKey>,
    pub balloon: Option<WindowKey>,
}

/// スコープ → 窓の印の表（可視の欄は持たない）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ScopeWindowTable(pub(crate) BTreeMap<usize, ScopeWindowKeys>);

impl ScopeWindowTable {
    /// `GhostWindows` の各スコープについて、窓の entity から窓の印を引いて組む（純粋）。
    pub(crate) fn build(
        windows: &GhostWindows,
        key_of: impl Fn(Entity) -> Option<WindowKey>,
    ) -> Self {
        Self(
            windows
                .scopes()
                .map(|scope| {
                    let keys = ScopeWindowKeys {
                        character: windows.char_window(scope).and_then(&key_of),
                        balloon: windows.balloon_window(scope).and_then(&key_of),
                    };
                    (scope, keys)
                })
                .collect(),
        )
    }
}

/// 窓の印を値で写す。
fn window_key(handle: &WindowHandle) -> WindowKey {
    WindowKey(handle.as_raw() as isize)
}

/// 今の実行系の読み手と共有する置き場（席の entity に付き、`wire` が実行系ごとに作り直す）。
#[derive(Component)]
pub(crate) struct ScopeRectWiring {
    table: Arc<RwLock<ScopeWindowTable>>,
}

/// テスト用の OS の読み取りの差し替え口（本番は入れない＝本物の `os_window_rect`）。
#[cfg(any(test, feature = "test-support"))]
#[derive(Resource, Clone)]
pub struct ScopeRectReadSeam(pub WindowRectFn);

/// 実行系に読み手を登録し、席の今の窓の一式から表を組む（席を据えたときと `rewire_runtime_consumers` から・同期）。
pub(crate) fn wire(world: &mut World, seat: GhostSeatId, runtime: &GhostRuntime) {
    wire_reader(world, seat, runtime.sylphya_reader());
}

/// `wire` の中身（テストは sylphya の読み口を直に渡せる）。
pub(crate) fn wire_reader(world: &mut World, seat: GhostSeatId, reader: &SylphyaReader) {
    let table = match seat_windows(world, seat) {
        Some(windows) => {
            ScopeWindowTable::build(windows, |e| world.get::<WindowHandle>(e).map(window_key))
        }
        None => ScopeWindowTable::default(),
    };
    let table = Arc::new(RwLock::new(table));
    let read_rect: WindowRectFn = Arc::new(os_window_rect);
    #[cfg(any(test, feature = "test-support"))]
    let read_rect = world
        .get_resource::<ScopeRectReadSeam>()
        .map_or(read_rect, |seam| seam.0.clone());
    for (target, part, pattern) in [
        (
            RectTarget::Character,
            RectPart::Whole,
            "currentghost.scope(*).rect",
        ),
        (
            RectTarget::Balloon,
            RectPart::Whole,
            "currentghost.balloon.scope(*).rect",
        ),
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#currentghost.balloon.scope_28ID_29.x:1
        (
            RectTarget::Balloon,
            RectPart::Left,
            "currentghost.balloon.scope(*).x",
        ),
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#currentghost.balloon.scope_28ID_29.y:1
        (
            RectTarget::Balloon,
            RectPart::Top,
            "currentghost.balloon.scope(*).y",
        ),
    ] {
        let shape = PullShape::parse(pattern).expect("固定の形は読める");
        let source = ScopeRectSource::new(target, part, table.clone(), read_rect.clone());
        reader.register_pull(shape, Arc::new(source));
    }
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#currentghost.balloon.count:1
    reader.register_pull(
        PullShape::parse("currentghost.balloon.count").expect("固定の形は読める"),
        Arc::new(BalloonCountSource::new(table.clone())),
    );
    crate::ghost_session::ghost_session_scope_monitor::wire(world, reader, &table, &read_rect);
    put_seat_state(world, seat, ScopeRectWiring { table });
}

/// 表を出す系（`FrameFinalize`）。窓の一式の入れ直し・窓の印の付け外しの時だけ組む（プッシュ）。
pub(crate) fn sync_scope_window_table(
    seats: Query<(
        &GhostSeat,
        Option<&GhostSeatNames>,
        Option<Ref<GhostWindows>>,
        &ScopeRectWiring,
    )>,
    handles: Query<&WindowHandle>,
    added: Query<(), Added<WindowHandle>>,
    mut removed: RemovedComponents<WindowHandle>,
) {
    // 外れた印は毎回読み捨てる（置き場が無い間の分を後へ持ち越さない）。
    let any_removed = removed.read().count() > 0;
    // 外れた印がどの席の窓のものかは引けないので、印の付け外しでは全部の席の表を組み直す。
    let handles_changed = any_removed || !added.is_empty();
    for (seat, names, windows, wiring) in &seats {
        let changed = windows.as_ref().is_some_and(|w| w.is_changed());
        if !(changed || handles_changed) {
            continue;
        }
        let table = match windows.as_deref() {
            Some(windows) => {
                ScopeWindowTable::build(windows, |e| handles.get(e).ok().map(window_key))
            }
            None => ScopeWindowTable::default(),
        };
        let mut current = wiring.table.write().unwrap_or_else(|e| e.into_inner());
        if *current != table {
            tracing::debug!(
                event = "scope_rect_table_updated",
                seat = %seat.id,
                ghost = names.map_or("", |n| n.name.as_str()),
                scopes = table.0.len(),
                "スコープ → 窓の印の表を差し替えた"
            );
            *current = table;
        }
    }
}

/// 系をプロセスに 1 回だけ載せる（`ghost_session::register_systems` から）。
pub(crate) fn register(world: &mut World) {
    world
        .resource_mut::<Schedules>()
        .add_systems(FrameFinalize, sync_scope_window_table);
}

/// 窓の矩形の読み手（キャラクター用とバルーン用で 1 つずつ登録する）。
pub(crate) struct ScopeRectSource {
    target: RectTarget,
    part: RectPart,
    table: Arc<RwLock<ScopeWindowTable>>,
    read_rect: WindowRectFn,
}

impl ScopeRectSource {
    pub(crate) fn new(
        target: RectTarget,
        part: RectPart,
        table: Arc<RwLock<ScopeWindowTable>>,
        read_rect: WindowRectFn,
    ) -> Self {
        Self {
            target,
            part,
            table,
            read_rect,
        }
    }

    /// 窓を持たないスコープの答え（キャラクターの矩形は `0,0,0,0`・ほかは値なし）。
    fn no_window(&self) -> Option<String> {
        match (self.target, self.part) {
            (RectTarget::Character, RectPart::Whole) => Some("0,0,0,0".to_string()),
            _ => None,
        }
    }
}

/// 名前の選択子の読み。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ScopeSelector {
    /// 番号のスコープ。
    Index(usize),
    /// 負の番号＝窓を持たないスコープ。
    Negative,
}

/// 区切り「scope」の選択子を読む。`None` は書式の誤り（`x`・空・`+1` など）。
pub(crate) fn scope_selector(path: &PropPath) -> Option<ScopeSelector> {
    let seg = path.segs.iter().find(|seg| seg.name == "scope")?;
    match seg.selector.as_ref()? {
        Selector::ByIndex(n) => Some(ScopeSelector::Index(*n as usize)),
        Selector::ByName(s) => {
            let digits = s.strip_prefix('-')?;
            (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
                .then_some(ScopeSelector::Negative)
        }
    }
}

impl PullSource for ScopeRectSource {
    fn read(&self, path: &PropPath) -> Option<String> {
        let ScopeSelector::Index(scope) = scope_selector(path)? else {
            return self.no_window();
        };
        // 表の鍵は窓の印を写す間だけ持つ（OS は鍵の外で呼ぶ）。poison でも中身で続ける。
        let key = {
            let table = self.table.read().unwrap_or_else(|e| e.into_inner());
            table.0.get(&scope).and_then(|keys| match self.target {
                RectTarget::Character => keys.character,
                RectTarget::Balloon => keys.balloon,
            })
        };
        let Some(key) = key else {
            return self.no_window();
        };
        match (self.read_rect)(key) {
            Some(rect) => Some(match self.part {
                RectPart::Whole => rect_text(rect),
                RectPart::Left => rect.left.to_string(),
                RectPart::Top => rect.top.to_string(),
            }),
            None => {
                tracing::debug!(
                    event = "scope_rect_window_gone",
                    scope,
                    target = ?self.target,
                    "窓の矩形を OS から読めなかった"
                );
                self.no_window()
            }
        }
    }
}

/// バルーンの窓の印を持つスコープの数の読み手（番号の最大でなく数）。
pub(crate) struct BalloonCountSource {
    table: Arc<RwLock<ScopeWindowTable>>,
}

impl BalloonCountSource {
    pub(crate) fn new(table: Arc<RwLock<ScopeWindowTable>>) -> Self {
        Self { table }
    }
}

impl PullSource for BalloonCountSource {
    fn read(&self, _path: &PropPath) -> Option<String> {
        let table = self.table.read().unwrap_or_else(|e| e.into_inner());
        let count = table.0.values().filter(|k| k.balloon.is_some()).count();
        Some(count.to_string())
    }
}

/// 4 つの数を `左,上,右,下` にする（`i32` の 10 進・空白なし）。
pub(crate) fn rect_text(rect: ScreenRect) -> String {
    format!("{},{},{},{}", rect.left, rect.top, rect.right, rect.bottom)
}

/// 窓の印から今の立つ矩形を読む（本物・読み手の既定の読み取り）。
// ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#currentghost.scope_28ID_29.rect:1
// ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#currentghost.balloon.scope_28ID_29.rect:1
pub(crate) fn os_window_rect(key: WindowKey) -> Option<ScreenRect> {
    window_rect(key, get_window_rect)
}

fn window_rect(
    key: WindowKey,
    read_os: impl FnOnce(WindowKey) -> Option<ScreenRect>,
) -> Option<ScreenRect> {
    standing(key).or_else(|| {
        let os = read_os(key)?;
        // 初めての余白が上の 2 つの読みの間に当たると、OS は広げた矩形を答える。
        standing(key).or(Some(os))
    })
}

/// 余白のある窓の立つ矩形。余白の無い窓と、立っていない最小化した窓は `None`。
fn standing(key: WindowKey) -> Option<ScreenRect> {
    use crate::bindings::{HWND, IsIconic};

    let r = standing_rect(WindowHandle::from_raw(key.0 as *mut _))?;
    // SAFETY: Win32 境界。取っ手の値を渡すだけの読みで、無効な取っ手には偽が返る。
    if unsafe { IsIconic(key.0 as HWND) }.as_bool() {
        return None;
    }
    Some(ScreenRect {
        left: r.left,
        top: r.top,
        right: r.right,
        bottom: r.bottom,
    })
}

/// OS の今の窓の矩形を 1 回で読む。
///
/// `GetWindowRect` は呼んだスレッドの DPI の扱いで値が変わるので、呼ぶ間だけ
/// モニタごとの v2 にして物理の画素で読む。窓のスレッドは待たない。
fn get_window_rect(key: WindowKey) -> Option<ScreenRect> {
    use crate::bindings::{
        DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetWindowRect, HWND, RECT,
        SetThreadDpiAwarenessContext,
    };

    let mut r = RECT::default();
    // SAFETY: Win32 境界。`r` はこの関数の局所変数で書き込み先として有効であり、呼んだスレッドの DPI の扱いは読み終えたら前の値へ戻す。
    let read = unsafe {
        let previous = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let read = GetWindowRect(key.0 as HWND, &mut r);
        if previous.is_null() {
            tracing::debug!(
                event = "scope_rect_dpi_context_unchanged",
                "DPI の扱いを変えられなかった（今の扱いのまま読んだ）"
            );
        } else {
            SetThreadDpiAwarenessContext(previous);
        }
        read
    };
    read.as_bool().then_some(ScreenRect {
        left: r.left,
        top: r.top,
        right: r.right,
        bottom: r.bottom,
    })
}

#[cfg(any(test, feature = "test-support"))]
#[path = "ghost_session_scope_rect_test_support.rs"]
pub mod test_support;

#[cfg(test)]
#[path = "ghost_session_scope_rect_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "ghost_session_scope_rect_standing_tests.rs"]
mod standing_tests;
