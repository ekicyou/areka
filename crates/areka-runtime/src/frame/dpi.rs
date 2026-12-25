//! DPI 追従フェーズ（[`AuthorDpis`]・[`classify_ghost_window`]・[`run_dpi_phase`] ほか）。

use std::collections::{BTreeSet, HashSet};

use bevy_ecs::entity::Entity;
use bevy_ecs::prelude::{Changed, Or, Query, With};
use bevy_ecs::system::SystemState;
use bevy_ecs::world::World;
use tracing::{debug, error, warn};

use areka_emo_present::{DisplayZoom, EmoPresenter, TargetId};
use wintf::ecs::drag::DraggingState;
use wintf::ecs::pointer::PhysicalPoint;
use wintf::ecs::{DPI, SizeI, WindowPos};

use areka_placement::diag::{DESPAWNED_SKIP_TAG, PlacementRoute};
use areka_placement::display_scaling::seat_display_scaling;
use areka_placement::dpi_sync::{self, DpiSyncHold};
use areka_placement::follow::{
    BalloonFollow, ResizeRule, resize_window_by, resize_window_keep_position,
};
use areka_placement::layout_basis::note_settled_dpi;
use areka_placement::reseed_scaling::{
    reseed_for_scaling, scaling_reseed_scopes, take_keyword_bases,
};
use areka_placement::resolver::SizePx;
use areka_placement::script_balloon_rescale::{capture_script_shifts, rebuild_script_balloons};
use areka_placement::seat::{GhostSeatId, seat_ghost_name};
use areka_placement::seat_windows::seat_windows;
use areka_placement::spawn::{BalloonWindowMarker, CharWindowMarker, GhostWindowMarker};
use areka_placement::waiting_balloon_ops::apply_waiting_ops;

use super::display_scaling::note_capped_windows;
use super::rescale::{RescaleWindow, rescale_windows};
use super::{PlannedAttach, RuntimeWiring};

/// 装着時に各 target へ渡す原稿 DPI の対（shell 宣言＋balloon 宣言）。
///
/// shell は `seriko.dpi`・balloon は `dpi` と**別宣言**であり、どちらも `u16` ゆえ取り違えても
/// コンパイルは通る——通ったまま「シェルだけバルーンの縮尺で描かれる」という静かな誤表示になる。
/// ゆえに呼び手に「どちらの `u16` か」を選ばせず、**装着対象 target の同一性**で引き当てる
/// （[`Self::for_target`]）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct AuthorDpis {
    /// shell descript の `seriko.dpi`（無宣言・不正は上流 source.rs が 96 へ正規化済み）。
    pub(super) shell: u16,
    /// balloon descript の `dpi`（同上）。
    pub(super) balloon: u16,
}

impl AuthorDpis {
    /// 装着対象 `target` に対応する author_dpi を引く（shell target＝shell 宣言・balloon target＝
    /// balloon 宣言）。
    ///
    /// `item` の 2 target のいずれでもない値は到達＝結線バグゆえ `warn!`＋既定 96 へ縮退する
    /// （表示を失わない縮退・panic しない・log-first）。
    pub(super) fn for_target(self, item: &PlannedAttach, target: TargetId) -> u16 {
        if target == item.shell_target {
            self.shell
        } else if target == item.balloon_target {
            self.balloon
        } else {
            warn!(
                ?target,
                scope = item.scope,
                "runtime attach: 当該 scope の shell/balloon いずれの target でもない → author_dpi 既定 96 へ縮退"
            );
            96
        }
    }
}

/// ゴースト窓の種別（窓寸 reconcile の**反映口**の選択・`spawn.rs` の marker 由来）。
///
/// キャラ窓とバルーン窓は寸法変更時の位置の決め方が異なる——キャラ窓はアンカー辺へ
/// 釘付けされた接地点を保つため [`resize_window_to`]、バルーン窓は位置がキャラ窓追従で決まる
/// 従属量ゆえ [`resize_window_keep_position`]（同フレームで二重に位置が動かない）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum GhostWindowKind {
    /// キャラ窓（`CharWindowMarker`）→ アンカー保存リサイズ。
    Char,
    /// バルーン窓（`BalloonWindowMarker`）→ 位置維持リサイズ。
    Balloon,
}

/// 窓 entity の marker 照合結果（[`classify_ghost_window`] の 3 分類・純判断）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum GhostWindowClass {
    /// ゴースト窓（scope＋種別が確定）。
    Ghost(usize, GhostWindowKind),
    /// ゴースト窓でない（`GhostWindowMarker` 系を持たない他の窓）＝本フェーズの対象外。
    NotGhost,
    /// char/balloon の marker が同居している（`spawn.rs` の排他付与に反する結線バグ）。
    Ambiguous,
}

/// 窓に付いた marker（scope 付き）から scope と種別を判定する純関数（GPU/World 不要）。
///
/// `spawn_ghost_windows` は 1 窓へ `CharWindowMarker`／`BalloonWindowMarker` の**どちらか一方**
/// だけを付ける。ゆえに両方あり＝結線バグ（[`GhostWindowClass::Ambiguous`]）、どちらも無し＝
/// ゴースト窓ではない（[`GhostWindowClass::NotGhost`]）として呼び手が縮退できるよう 3 分類で返す。
pub(super) fn classify_ghost_window(
    char_scope: Option<usize>,
    balloon_scope: Option<usize>,
) -> GhostWindowClass {
    match (char_scope, balloon_scope) {
        (Some(scope), None) => GhostWindowClass::Ghost(scope, GhostWindowKind::Char),
        (None, Some(scope)) => GhostWindowClass::Ghost(scope, GhostWindowKind::Balloon),
        (None, None) => GhostWindowClass::NotGhost,
        (Some(_), Some(_)) => GhostWindowClass::Ambiguous,
    }
}

/// 報告された新物理寸を窓 client へ反映する（二経路の共通末端）。
///
/// 種別ごとの反映口（char＝[`resize_window_to`]／balloon＝[`resize_window_keep_position`]）へ
/// 振り分ける。戻り値は**書込が起きたか**であり、`false` は失敗とは限らない——同寸のべき等
/// skip（振動しない）も `false` を返す（ゆえに `false` を error として鳴らさない。
/// 実失敗＝`WindowHandle` 未付与等は各反映口が `warn!` 済み）。
///
/// 物理寸は `u32`（表示バッファ外形）で報告されるが窓寸は `i32` 通貨ゆえ、ここで変換し
/// 超過・0 を弾く（panic しない・二重防波堤）。
///
/// # `route` 引数
///
/// **本関数は共通末端であって経路ではない**。呼出元は 2 つあり、両者は消失診断の上で
/// 別物である:
///
/// - [`dpi_phase_handled`]（`Changed<DPI>` エッジ由来）→ [`PlacementRoute::DpiReproject`]
/// - [`reconcile_reported_sizes`]（drain の後段で行う報告回収・**初回表示の k₀ 補正を含み**
///   `Changed<DPI>` 非依存）→ [`PlacementRoute::ReportedSizeReconcile`]
///
/// ゆえに route を本関数の内部で決め打ちしてはならない——決め打つと DPI 変化ゼロの起動でも
/// 「DPI 由来」の偽レコードが毎回出て、受理回数の突合（ドラッグ禁止・
/// OS 側 DPI 変更のみのセッション）が汚染される。バルーン窓は位置据置きリサイズ
/// （[`PlacementRoute::KeepPositionResize`]）へ落ちるため route を消費しない。
pub(super) fn reconcile_window_size(
    world: &mut World,
    window: Entity,
    kind: GhostWindowKind,
    new_size: (u32, u32),
    route: PlacementRoute,
) -> bool {
    reconcile_window_size_by(world, window, kind, new_size, route, ResizeRule::Anchor)
}

/// [`reconcile_window_size`] のキャラ窓の位置の決め方を選べる版。
pub(super) fn reconcile_window_size_by(
    world: &mut World,
    window: Entity,
    kind: GhostWindowKind,
    new_size: (u32, u32),
    route: PlacementRoute,
    rule: ResizeRule,
) -> bool {
    let (Ok(w), Ok(h)) = (i32::try_from(new_size.0), i32::try_from(new_size.1)) else {
        error!(
            entity = ?window,
            ?kind,
            ?new_size,
            "dpi reconcile: 報告された物理寸が i32 域を超える → 窓寸を変えない（前寸維持・log-first）"
        );
        return false;
    };
    if w == 0 || h == 0 {
        warn!(
            entity = ?window,
            ?kind,
            ?new_size,
            "dpi reconcile: 報告された物理寸に 0 軸がある → 窓寸を変えない（前寸維持）"
        );
        return false;
    }
    let new_size = SizePx { w, h };
    match kind {
        // キャラ窓: アンカー射影 T を再適用して接地点（下端中央）を保つ。経路タグは呼出元が渡した route を
        // 透過させる。
        //
        // ドラッグ中なら、書く前の大きさと比べて掴んだ点を置き直す。書込は `WindowPos` をその場で更新するので、
        // 後で読むと新しい大きさしか見えず置き直しが起きない。
        GhostWindowKind::Char => {
            let before = world.get::<WindowPos>(window).and_then(|wp| wp.size);
            let wrote = resize_window_by(world, window, new_size, route, rule);
            if wrote {
                realign_drag_grab(world, window, before, SizeI::new(w, h));
            }
            wrote
        }
        // バルーン窓: 位置は追従で決まる従属量ゆえ据え置き、寸だけ差し替える
        // （経路語彙は関数名そのもの＝KeepPositionResize ゆえ route を消費しない）。
        GhostWindowKind::Balloon => resize_window_keep_position(world, window, new_size),
    }
}

/// 掴んだ点の窓の中の位置 g = drag_start − initial_window_pos を、g' = round(g × after ÷ before)
/// （縦横別・四捨五入）にし、置き直した initial_window_pos = drag_start − g' を返す。
///
/// 返す値は整数の値に揃える——読み手（`drag_follow` と wndproc の式）がどちらも `as i32` で
/// 読むので、端数を持たせると読み手ごとに 1 px 割れる。before の縦か横が 0 以下なら比が
/// 決まらないので initial_window_pos をそのまま返す。
pub(super) fn rescale_drag_grab(
    drag_start: PhysicalPoint,
    initial_window_pos: (f32, f32),
    before: SizeI,
    after: SizeI,
) -> (f32, f32) {
    if before.width <= 0 || before.height <= 0 {
        return initial_window_pos;
    }
    let axis = |start: i32, origin: f32, b: i32, a: i32| -> f32 {
        let grab = f64::from(start) - f64::from(origin);
        let scaled = (grab * f64::from(a) / f64::from(b)).round();
        (f64::from(start) - scaled) as f32
    };
    (
        axis(
            drag_start.x,
            initial_window_pos.0,
            before.width,
            after.width,
        ),
        axis(
            drag_start.y,
            initial_window_pos.1,
            before.height,
            after.height,
        ),
    )
}

/// キャラ窓の大きさを書いた直後、大きさが変わり窓がドラッグ中なら掴んだ点を置き直す。
/// ドラッグ中でない窓・大きさの変わらない書き込みでは何もしない。
/// 書く前の大きさが無い（窓生成前）なら比べる相手が無いので置き直さない。
fn realign_drag_grab(world: &mut World, window: Entity, before: Option<SizeI>, after: SizeI) {
    let Some(before) = before else {
        return;
    };
    if before == after {
        return;
    }
    let Some(mut drag) = world.get_mut::<DraggingState>(window) else {
        return;
    };
    let start = drag.drag_start_pos;
    // 始めの位置が分からない（`None`）なら掴んだ点が無いので置き直さない（`None` のまま）
    let Some(old) = drag.initial_window_pos else {
        debug!(
            entity = ?window,
            ?before,
            ?after,
            "dpi reconcile: ドラッグ中のキャラ窓の始めの位置が分からない → 掴んだ点が無いので置き直さない"
        );
        return;
    };
    let new = rescale_drag_grab(start, old, before, after);
    debug!(
        entity = ?window,
        ?before,
        ?after,
        grab_before = ?(start.x as f32 - old.0, start.y as f32 - old.1),
        grab_after = ?(start.x as f32 - new.0, start.y as f32 - new.1),
        "dpi reconcile: ドラッグ中のキャラ窓の大きさが変わった → 掴んだ点を窓の大きさの比で置き直す"
    );
    drag.initial_window_pos = Some(new);
}

/// 再スケール報告の供給源（本番実装は [`EmoPresenter`]）。
///
/// frame 側の結線が presenter へ求めるのは 2 つの報告だけである——(1) `Changed<DPI>` エッジで
/// 駆動する再表示の結果（[`EmoPresenter::refresh_scale`]）、(2) 表示成立点の状態照合が積んだ
/// 未消費の窓寸要求（[`EmoPresenter::take_pending_resize`]）。両者の**責任分界**（再表示が
/// 成立したら (1) が要求を自ら消費し、ゲート不成立なら一切触れず (2) が拾う）は presenter 側の
/// 契約であり、そちらの檻は emo-present in-crate が所有する。
///
/// この最小トレイトは、**frame 側の結線**（毎フレーム両経路を呼ぶ・`Some` のみ reconcile する・
/// 種別で反映口を振り分ける）を GPU 無しで決定論の檻へ入れるためのシームである
/// （判断分岐は in-crate 純テスト、GPU readback は emo-present 別プロセス）。
// 公開の `FrameHarness::run_dpi_phase`・`run_placement_phases`・`run_reconcile` が名指すので開ける
pub trait ScaleReportSource {
    /// 窓 DPI から k を再導出し、再表示が成立して物理寸が変わったならその新物理寸を返す。
    fn refresh_scale_report(&mut self, world: &mut World, target: TargetId) -> Option<(u32, u32)>;
    /// 表示成立点の状態照合が積んだ未消費の窓寸 reconcile 要求を取り出す（取り出しで消える）。
    fn take_scale_report(&mut self, target: TargetId) -> Option<(u32, u32)>;
    /// 窓を今の倍率で描いたときの大きさを、描く状態を変えずに答える（出せなければ `None`）。
    fn drawn_extent(&self, _world: &World, _target: TargetId) -> Option<(u32, u32)> {
        None
    }
}

impl ScaleReportSource for EmoPresenter {
    fn refresh_scale_report(&mut self, world: &mut World, target: TargetId) -> Option<(u32, u32)> {
        self.refresh_scale(world, target)
    }

    fn take_scale_report(&mut self, target: TargetId) -> Option<(u32, u32)> {
        self.take_pending_resize(target)
    }

    fn drawn_extent(&self, world: &World, target: TargetId) -> Option<(u32, u32)> {
        EmoPresenter::drawn_extent(self, world, target)
    }
}

/// `Changed<DPI>` の窓と整合待ちの札（[`DpiSyncHold`]）を持つ窓、その窓の scope/種別を引くための
/// marker を一度に取る query 型。
///
/// 札の窓は `Changed<DPI>` が立たなくても入れる——前フレームまでに見送った窓は変化を既に
/// 消費済みであり、入れないと札が永遠に外れない。
///
/// `Changed<DPI>` フィルタは `DPI` component を持つ窓のみへ効く（本番は窓生成時に必ず付与され、
/// `WM_DPICHANGED` と生成時の `GetDpiForWindow` 実値補正の双方で変化が発火する）。marker は
/// `Option` で取り、ゴースト窓でない窓（どちらも `None`）を静穏に読み飛ばす。
pub(super) type DpiChangedQuery = Query<
    'static,
    'static,
    (
        Entity,
        Option<&'static CharWindowMarker>,
        Option<&'static BalloonWindowMarker>,
    ),
    Or<(Changed<DPI>, With<DpiSyncHold>)>,
>;

#[cfg(test)]
pub(super) fn dpi_phase_with<S: ScaleReportSource>(
    source: &mut S,
    state: &mut Option<SystemState<DpiChangedQuery>>,
    seat: GhostSeatId,
    world: &mut World,
) {
    dpi_phase_handled(source, state, seat, world);
}

/// DPI の相の後に、そのフレームで扱った窓だけ、合計の上限で下げ始めたかを記録する。
pub(super) fn dpi_phase_noting<S: ScaleReportSource>(
    source: &mut S,
    state: &mut Option<SystemState<DpiChangedQuery>>,
    capped: &mut HashSet<TargetId>,
    seat: GhostSeatId,
    world: &mut World,
) {
    let handled = dpi_phase_handled(source, state, seat, world);
    note_capped_windows(capped, seat, world, &handled);
}

/// DPI フェーズの本体（報告源を抽象化した中核・[`run_dpi_phase`] が本番の presenter を渡す）。
///
/// 永続 `state` で `Changed<DPI>` を観測し（`anchor_changed_system` 先例と同じ流儀）、変化した
/// 各ゴースト窓について対応 target の [`ScaleReportSource::refresh_scale_report`] を呼ぶ。
///
/// # 位置の権威と寸の権威の分離
///
/// **窓寸**を合わせるのは報告が `Some(新物理寸)` のときだけ（[`reconcile_window_size`]）だが、
/// **位置**はその成否に条件付けない——`None` のキャラ窓は
/// [`reproject_char_window_at_current_size`] で**現寸のまま**射影 T を一度通す。位置の再射影が
/// [`resize_window_to`] の内部にしかない以上、`Some` ゲートの下流に置くと「再導出結果が得られ
/// ない経路で位置の再射影ごと欠落する」。正常系は同寸・同 work area
/// ゆえべき等 skip で書込ゼロになる。バルーン窓の `None` は位置据置き
/// （位置は従属量ゆえキャラ窓確定後の追従が随伴させる）。
///
/// # べき等・churn なし
///
/// 初回 run は `SystemState::new` の仕様で全窓へマッチするが、k 差分が無ければ報告は `None`
/// （presenter のゲート）であり、仮に報告があっても同寸なら反映口がべき等 skip する。ゆえに
/// 初回全マッチは無害に吸収される。`Changed<DPI>` も札も無いフレームは query が空＝実質 no-op。
///
/// # 失敗
///
/// 再導出・再表示の失敗は presenter が `error!`＋`None` で前 k・前表示を維持する。本関数は
/// `None` で**窓寸を一切触らない**（前寸維持）——位置だけは上記のとおり現寸で射影を通す
/// （寸が古いまま位置だけ正す瞬間は同一フレームの drain 後段の reconcile が閉じる）。
/// panic しない。
fn dpi_phase_handled<S: ScaleReportSource>(
    source: &mut S,
    state: &mut Option<SystemState<DpiChangedQuery>>,
    seat: GhostSeatId,
    world: &mut World,
) -> Vec<RescaleWindow> {
    // 永続シーム: run を跨いで同一 SystemState を使い回し `last_run` を保つ（毎 run 新規生成は
    // `last_run` が 0 のままとなり全窓へ誤マッチし続ける＝毎フレーム再表示の churn）。
    let state = state.get_or_insert_with(|| SystemState::new(world));
    // 変化窓を collect して World の不変借用を即解放してから `&mut World` のループへ入る
    // （`anchor_changed_system` と同じ collect→release→&mut ループ）。
    let targets: Vec<Entity> = state
        .get(world)
        .expect("DPI changed query validation should succeed")
        .iter()
        .map(|(entity, ..)| entity)
        .collect();

    // 第 1 巡（ゲート）: 全対象の札の付け外しを**処理より前に**済ませる。処理と混ぜて 1 巡に
    // すると、先に解除・処理されたキャラ窓の随伴書込が、まだ札の付いたバルーン窓へ届く
    // （＝待ち札の適用範囲の不変条件を自分で破る）。順序に依らせないための 2 巡である。
    let now = dpi_sync::current_frame(world);
    let mut proceed: Vec<RescaleWindow> = Vec::new();
    for window in targets {
        // ほかの席の窓はその席の相が、その席の表示層で扱う。
        if world.get::<GhostWindowMarker>(window).map(|m| m.seat) != Some(seat) {
            continue;
        }
        let char_scope = world.get::<CharWindowMarker>(window).map(|m| m.scope);
        let balloon_scope = world.get::<BalloonWindowMarker>(window).map(|m| m.scope);
        let (scope, kind) = match classify_ghost_window(char_scope, balloon_scope) {
            GhostWindowClass::Ghost(scope, kind) => (scope, kind),
            // ゴースト窓でない窓の DPI 変化は本フェーズの対象外（正常・静穏に読み飛ばす）。
            // ゲートにも掛けない——待ち札はゴースト窓の持ち物である。
            GhostWindowClass::NotGhost => continue,
            GhostWindowClass::Ambiguous => {
                error!(
                    seat = %seat,
                    ghost = seat_ghost_name(world, seat),
                    entity = ?window,
                    "dpi: char/balloon marker が同居する窓（spawn の排他付与に反する）→ 再スケールを skip"
                );
                continue;
            }
        };
        // 整合ゲート: 窓の拡大率と帰属モニタの表が揃うまで、当該窓の
        // 再導出も窓書込も行わない。**描画は止めない**（drain 相は素通り）。
        if !dpi_sync::apply_dpi_phase_gate(world, window, now) {
            continue;
        }
        proceed.push(RescaleWindow {
            window,
            scope,
            kind,
            rule: ResizeRule::Anchor,
        });
    }

    // 第 2 巡（処理）: 通過した窓を再導出・反映し、台本のバルーンを組み直す。
    settle_proceeding_windows(source, seat, world, &proceed);
    proceed
}

/// 関門を通った窓を、渡された並びの順に再導出・反映し、台本のバルーンを標準の位置から組み直す。
///
/// ずらしは反映ずみの拡大率と窓の大きさが変わる前の材料でしか求まらないので、控えるより先に求める。
/// 待つ間に預けた操作は、ここまでの位置と大きさの上で解くので最後に当てる。
/// 待っていた窓が外されて待ちが終わることもあるので、通った窓が無いときも当てる。
pub(super) fn settle_proceeding_windows<S: ScaleReportSource>(
    source: &mut S,
    seat: GhostSeatId,
    world: &mut World,
    proceed: &[RescaleWindow],
) {
    if !proceed.is_empty() {
        let scopes: BTreeSet<usize> = proceed.iter().map(|w| w.scope).collect();
        let shifts = capture_script_shifts(world, seat, &scopes);
        for w in proceed {
            note_settled_dpi(world, w.window);
        }
        rescale_windows(source, seat, world, proceed, PlacementRoute::DpiReproject);
        rebuild_script_balloons(world, seat, shifts, PlacementRoute::DpiReproject);
        resolve_after_dpi(world, seat, proceed);
    }
    apply_waiting_ops(world, seat);
}

/// 画面を移って合計の上限で下げ方が変わり、シェルとバルーンの描く倍率の変わり方が違ったスコープの標準の位置を解き直す。
///
/// 上限はシェルの表示倍率だけを下げるので、キャラクターの窓の比で付け直したずれにはバルーンの大きさの変わりが入らない。
fn resolve_after_dpi(world: &mut World, seat: GhostSeatId, done: &[RescaleWindow]) {
    let Some(windows) = seat_windows(world, seat) else {
        return;
    };
    let scaling = seat_display_scaling(world, seat);
    let held = |window: Entity| world.get::<DpiSyncHold>(window).is_some();
    let candidates: BTreeSet<usize> = done
        .iter()
        .map(|w| w.scope)
        .filter(|&scope| {
            // 直せない番号は `rescale_windows` が記録済みなので、ここでは黙って外す。
            let (Ok(id), Some(c), Some(b)) = (
                u32::try_from(scope),
                windows.char_window(scope),
                windows.balloon_window(scope),
            ) else {
                return false;
            };
            let zooms = scaling.zooms(id);
            zooms.shell != zooms.balloon && !held(c) && !held(b) && cap_moved(world, c, zooms.shell)
        })
        .collect();
    let reseed = scaling_reseed_scopes(world, seat, &candidates);
    if reseed.is_empty() {
        return;
    }
    let keyword_pending = take_keyword_bases(world, seat, &reseed);
    reseed_for_scaling(world, seat, &reseed, &keyword_pending);
}

/// キャラクターの窓へ掛ける表示倍率が、ずれの基準を測ったときと今の DPI とで違うか。
fn cap_moved(world: &World, char_window: Entity, zoom: DisplayZoom) -> bool {
    let (Some(follow), Some(dpi)) = (
        world.get::<BalloonFollow>(char_window),
        world.get::<DPI>(char_window),
    ) else {
        return false;
    };
    let base = follow.base();
    base.dpi.is_some_and(|base_dpi| {
        base.zoom.applied(u32::from(base_dpi.dpi_x)) != zoom.applied(u32::from(dpi.dpi_x))
    })
}

/// 窓寸の再導出結果が得られなかったキャラ窓を、**現在の寸のまま**射影 T へ通す。
///
/// # なぜ必要か（位置の権威と寸の権威の分離）
///
/// 位置の再射影は [`resize_window_to`] の**内部**にしかないため、`refresh_scale_report` の
/// `Some` ゲートの下流に置くと「再導出結果が得られない経路では位置の再射影ごと欠落する」。
/// `None` を返す経路には**不可視**・**未表示**と
/// 「k は変わったが丸め後の物理寸が同じ」（正常系で日常的に起こる）が含まれ、いずれも
/// **窓の DPI は変わっている＝接地すべき work area が変わっている**。ゆえに寸の成否に
/// 関わらず射影を一度通す。
///
/// # 現状維持との関係——正常系は書込ゼロで抜ける
///
/// 現寸をそのまま渡すので手順 3b（下端中央の付け替え）は恒等、[`project_anchor`] が Y を
/// **変化後の** work area 下端から再導出する。同寸・同 work area なら導出値が現在値と一致し
/// [`resize_window_to`] のべき等 skip が書込ゼロで抜ける。書込が起きるのは**現位置が接地点
/// 規約に違反しているとき**だけであり、それは求められる保全そのものであり、
/// 現状維持とは矛盾せず優先順位の問題である。
///
/// # 縮退
///
/// 窓寸が引けない場合は現状維持のまま打ち切る。水準は 2 分される（[`reconcile_reported_sizes`]
/// と同じ区別・混ぜると終了時ログの良性ノイズが本物の異常を埋める）:
///
/// - **entity 破棄済み**: 終了処理の**正常終了系**ゆえ `debug!`（[`DESPAWNED_SKIP_TAG`]）。
/// - **実在するが `WindowPos.size` 不在**（窓生成前）: 真の異常ゆえ `warn!`。
///
/// # `route` は呼び手が名乗る（1 語＝1 実在トリガ）
///
/// 本関数は「現寸のまま射影 T を一度通す」という**手続き**であって、トリガではない。
/// 呼び手は 2 つあり、実在するトリガが違う——拡大率の相は `Changed<DPI>` エッジ
/// （[`DpiReproject`](PlacementRoute::DpiReproject)）、作業領域変化を契機とする再スナップは
/// 作業領域源の差し替え（[`WorkAreaResnap`](PlacementRoute::WorkAreaResnap)）である。
/// ここで語を固定すると、ログ上で「拡大率が動いたから移した」のか「作業領域が動いたから
/// 移した」のかが切り分けられなくなる。
///
/// 戻り値は**窓へ書込が起きたか**（`false` はべき等 skip・縮退の双方を含み、失敗とは限らない
/// ＝[`reconcile_window_size`] と同じ流儀）。panic しない。
pub(super) fn reproject_char_window_at_current_size(
    world: &mut World,
    window: Entity,
    route: PlacementRoute,
) -> bool {
    reproject_char_window_by(world, window, route, ResizeRule::Anchor)
}

/// [`reproject_char_window_at_current_size`] の位置の決め方を選べる版。
pub(super) fn reproject_char_window_by(
    world: &mut World,
    window: Entity,
    route: PlacementRoute,
    rule: ResizeRule,
) -> bool {
    let Some(current) = world.get::<WindowPos>(window).and_then(|wp| wp.size) else {
        // 経路語を載せる（呼び手が 2 つある）。載せないと、どちらの相が打ち切ったのかがログから判らない。
        if world.get_entity(window).is_err() {
            debug!(
                entity = ?window,
                ?route,
                "{DESPAWNED_SKIP_TAG} reproject: 窓 entity が破棄済み（despawn）→ 位置再射影を正常系として打ち切り"
            );
        } else {
            warn!(
                entity = ?window,
                ?route,
                "reproject: WindowPos.size 未確定（窓生成前）のため現寸を読めず、位置を再射影せず現状維持"
            );
        }
        return false;
    };
    resize_window_by(
        world,
        window,
        SizePx {
            w: current.width,
            h: current.height,
        },
        route,
        rule,
    )
}

/// DPI 追従フェーズ。
///
/// `Changed<DPI>` の窓を永続 [`SystemState`]（`anchor_changed_system` 先例）で観測し、当該窓に
/// 対応する target の `refresh_scale` を呼ぶ。`Some(新物理寸)` なら char 窓は
/// [`resize_window_to`]（アンカー保存）・balloon 窓は [`resize_window_keep_position`] で窓 client を
/// 新物理寸へ reconcile する——**同一フレーム・同一 UI スレッド呼出**で完結するため、フェーズ
/// 終了時点で照会値（`applied_scale`）・表示寸・窓 client が揃う。
///
/// 進行中の talk 再生・SERIKO ループは presenter の**外**に状態を持つため、再表示はキャッシュ
/// ミス 1 回のコストで済み挙動を失わない。本フェーズは target 状態を一切リセットしない。
///
/// # 窓寸 reconcile の第 2 経路
///
/// エッジ（`Changed<DPI>`）観測は「再表示のトリガ」に徹する。窓寸の整合そのものは**表示が成立
/// したという状態**に紐づき、[`frame_system`](super::frame_system) が drain の後段で
/// 直接呼ぶ [`reconcile_reported_sizes`] が同一フレーム内で拾う（初回表示の k₀ 補正はこちらの経路で
/// 着地する）。両者は
/// presenter の消費規約により二重にも取りこぼしにもならない。
///
/// # 文字層の k 追従は本フェーズが担わない
///
/// バルーンの**文字**も新 k へ追従させる必要があるが、その反映点は本フェーズではなく
/// [`run_text_scale_phase`] である——適用 k の更新点は 1 フレームに 2 つ（本フェーズの
/// `refresh_scale` と drain 相の `apply_show`）あり、本フェーズの戻り値だけを見ると後者を取り
/// こぼすためである（詳細は [`run_text_scale_phase`] の doc）。
pub fn run_dpi_phase(wiring: &mut RuntimeWiring, seat: GhostSeatId, world: &mut World) {
    // presenter（報告源）と dpi_state（永続観測器）は互いに素なフィールドゆえ同時に借りられる。
    let RuntimeWiring {
        presenter,
        dpi_state,
        capped,
        ..
    } = wiring;
    dpi_phase_noting(presenter, dpi_state, capped, seat, world);
}

#[cfg(all(test, target_pointer_width = "64"))]
#[path = "dpi_resolve_tests.rs"]
mod resolve_tests;

#[cfg(all(test, target_pointer_width = "64"))]
#[path = "dpi_shrink_follow_tests.rs"]
mod shrink_follow_tests;

#[cfg(all(test, target_pointer_width = "64"))]
#[path = "dpi_balloon_rescale_test_support.rs"]
mod balloon_rescale_test_support;

#[cfg(all(test, target_pointer_width = "64"))]
#[path = "dpi_balloon_rescale_tests.rs"]
mod balloon_rescale_tests;

#[cfg(all(test, target_pointer_width = "64"))]
#[path = "dpi_balloon_hidden_tests.rs"]
mod balloon_hidden_tests;

#[cfg(all(test, target_pointer_width = "64"))]
#[path = "dpi_balloon_first_show_tests.rs"]
mod balloon_first_show_tests;

#[cfg(test)]
#[path = "dpi_balloon_drag_tests.rs"]
mod balloon_drag_tests;

#[cfg(all(test, target_pointer_width = "64"))]
#[path = "dpi_balloon_wait_tests.rs"]
mod balloon_wait_tests;

#[cfg(all(test, target_pointer_width = "64"))]
#[path = "dpi_balloon_wait_sequence_tests.rs"]
mod balloon_wait_sequence_tests;

#[cfg(all(test, target_pointer_width = "64"))]
#[path = "dpi_balloon_wait_matrix_tests.rs"]
mod balloon_wait_matrix_tests;

#[cfg(all(test, target_pointer_width = "64"))]
#[path = "dpi_balloon_two_scope_tests.rs"]
mod balloon_two_scope_tests;

#[cfg(all(test, target_pointer_width = "64"))]
#[path = "dpi_balloon_zoom_tests.rs"]
mod balloon_zoom_tests;

#[cfg(all(test, target_pointer_width = "64"))]
#[path = "dpi_balloon_writes_tests.rs"]
mod balloon_writes_tests;

#[cfg(all(test, target_pointer_width = "64"))]
#[path = "drawn_extent_tests.rs"]
mod drawn_extent_tests;
