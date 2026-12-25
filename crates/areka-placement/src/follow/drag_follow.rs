//! ドラッグ＋バルーン追従（[`BalloonFollow`]・[`on_char_drag`]・[`follow_balloon`] ほか。バルーン単独のドラッグは `balloon_drag`）。

use crate::bindings::CW_USEDEFAULT;
use bevy_ecs::prelude::*;
use tracing::{debug, warn};
use wintf::ecs::drag::{DragEndEvent, DragEvent, DraggingState};
use wintf::ecs::pointer::Phase;
use wintf::ecs::{Point, WindowPos};

use super::super::balloon_lock::balloon_dragged;
use super::super::persist::saved_form_anchor;
use super::super::spawn::GhostWindowMarker;
use super::sticky_follow::{
    CharDragSession, drag_anchor, drag_wintf_moves, finish_char_drag, follow_partners_on_drag,
};
use super::{
    Anchor, BalloonFollow, CharWindowMarker, DESPAWNED_SKIP_TAG, MonitorSnapshot, PlaceCause,
    PlacementRoute, PointPx, SizePx, VISIBILITY_UNRESOLVED_TAG, balloon_shift, char_pos_entries,
    char_pos_to_origin_x, enqueue_window_set_pos, evaluate_visibility_guard, persist_entries,
    place_anchored, rect_at, reset_applied, route_applies_visibility_guard,
};

/// 始めの位置が分からないドラッグで窓を動かさなかった記録の札（決定論テストが逐語で固定する）。
pub(super) const CHAR_DRAG_ORIGIN_UNKNOWN_TAG: &str = "[char-drag] OriginUnknown";

/// `OnDrag` ハンドラ: ドラッグ中のキャラ窓の移動とバルーン追従。
///
/// 冒頭で `ev.target == entity` を検査し、他 entity 宛イベントには何もしない
/// （wintf のドラッグ対象は `DragConfig` を持つ窓 entity 自身なので、実 flow では常に一致する）。
///
/// # areka が書く窓（吸着した窓・組に入った窓・単一ライター）
///
/// 縛りの向きは [`drag_anchor`]（ドラッグの始めに控えた向き）、書き手は
/// [`drag_wintf_moves`]（始めに控えた `DragConfig.move_window`）で決める。吸着した窓と
/// 組に入った窓（吸着なしでも）は `move_window: false` で、wndproc は窓を
/// 動かさない。本ハンドラが唯一のライターとして、[`DraggingState`]＋
/// DragEvent のカーソル座標から生ドラッグ座標を復元し（[`policy_mapped_position`]）、
/// 振り分け口 [`place_anchored`] を通した（`Bottom` は下端吸着・お座りは動かせる範囲へ収めた）座標を
/// **一度だけ**書く——反映段階で既に正しい座標が確定しているため、
/// 「wndproc 移動→事後再釘付け」の毎サイクル振動は原理的に起きない。ドラッグと
/// リサイズが同一の振り分け口を通ることで座標系変換を二重化しない。
/// モニタ跨ぎ再吸着は射影の live 算出が、お座りはカーソルの居るモニタが担う。組に入った Free の窓は射影が恒等。
///
/// # wintf が書く窓（組に無い Free・向き不在）
///
/// `move_window: true` の窓（および安全側フォールバックとして向き不在）は wndproc
/// レベルで移動済み。本ハンドラは `WindowPos.position`（物理 px）を読むだけで窓を書かない。
///
/// どちらの経路でも、**確定後のキャラ窓座標**へバルーンを追従させ（再スケールなし）、
/// その後に組の相手を [`follow_partners_on_drag`] で同じ量だけ動かす。
/// イベントは消費しない（常に `false`＝伝播続行）。
pub(crate) fn on_char_drag(
    world: &mut World,
    _sender: Entity,
    entity: Entity,
    ev: &Phase<DragEvent>,
) -> bool {
    match ev {
        Phase::Tunnel(_) => false,
        Phase::Bubble(ev) => {
            if ev.target != entity {
                return false;
            }

            // 縛りの向きはドラッグの始めの向き、分かれ目はこのドラッグの書き手（始めに控えた値）。
            // areka が書く（吸着か組に入った窓）→ 振り分け口の単一ライター（Free は恒等）／
            // wintf が書く・向き不在 → wndproc 委譲（不在は安全側）。
            let anchor = drag_anchor(world, entity);
            let pos = match anchor {
                Some(anchor) if !drag_wintf_moves(world, entity) => {
                    let Some(mapped) = policy_mapped_position(world, entity, anchor, ev.position)
                    else {
                        return false;
                    };
                    if !enqueue_window_set_pos(world, entity, mapped.x, mapped.y, None, None) {
                        return false;
                    }
                    mapped
                }
                _ => {
                    // Free・Anchored 不在: wndproc（move_window=true）が移動済みの位置を読むだけ
                    let Some(pos) = world.get::<WindowPos>(entity).and_then(|wp| wp.position)
                    else {
                        return false;
                    };
                    pos
                }
            };

            // 引き金はユーザーの明示的なドラッグ＝遷移ガード適用外。
            follow_balloon(world, entity, pos, BalloonFollowTrigger::Drag);
            follow_partners_on_drag(world, entity, PointPx { x: pos.x, y: pos.y });
            false
        }
    }
}

/// `OnDragEnd` ハンドラ: **全アンカー種別**のキャラ窓の最終カーソル位置へ同写像を
/// 適用し、確定位置を永続へ write-through する。分岐は [`drag_anchor`]
/// （ドラッグの始めに控えた向き）で判定する。
///
/// wintf の accumulator は LBUTTONUP で `current_dragging_entity` を先にクリア
/// するため、最終カーソル位置の DragEvent は配送されない。
/// この穴を、`dispatch_drag_events` の Ended 分岐が配送する DragEndEvent
/// （最終カーソル位置持ち）で埋める。[`DraggingState`] はハンドラ配送**後**に
/// remove されるため、ここではまだ読める（実 flow 準拠）。
///
/// cancel（ESC 等・`ev.cancelled=true`）も同写像で確定する。wintf は取り消しの
/// `DragEndEvent.position` に押した位置を載せるので、ここで窓の位置を引き直すと
/// 結果として開始の位置へ戻る（`crates/areka-input/src/drag_tests.rs` の
/// `cancelled_drag_end_reports_the_start_coordinates` が固定）。
///
/// # 全アンカー結線と Free の保存専用アーム
///
/// spawn は Free 含む**全**キャラ窓へ本ハンドラを結線する（吸着はドラッグ中の制約で
/// あって保存条件ではない）。非 Free は振り分け口 [`place_anchored`] でアンカー辺（お座りは座る位置）へ最終
/// 再固定し、Free は射影が identity ゆえ `mapped` = wndproc が動かし切った確定位置と
/// なり（`enqueue_window_set_pos`／`follow_balloon` は identity 再釘付けで無害通過）、
/// 本ハンドラがそのまま**保存専用アーム**として働く。[`Anchored`] 不在（防御）は生
/// ドラッグ座標を復元する基準アンカーが無いため skip する。
///
/// # 組の相手
///
/// 窓を書いた後に [`finish_char_drag`] が最終の量で相手を書いて相手の記憶の束を返し、控えを外し、
/// ドラッグ中に向きが変わっていれば今の向きで当て直す。本ハンドラがその束と動かした窓の束を
/// 合わせて [`persist_entries`] を 1 回だけ呼ぶ（相手の数によらず記憶への書き込みは 1 回）。
///
/// # 保存フック
///
/// `mapped` 確定・`enqueue_window_set_pos`・`follow_balloon` の**後**に、当該窓の
/// [`CharWindowMarker`]`.scope`（`usize`→`u32`）で `mapped` を [`saved_form_anchor`]
/// （descript の向き＝次の起動の読み戻しの向き）の形にして [`char_pos_entries`] で束にし、
/// 組の相手の束と合わせて [`persist_entries`] へ 1 回で渡し、Ghost 永続スコープへ即時 write-through
/// する（fire-and-forget・非ブロッキング）。marker 不在（防御）は「位置を保存しなかった」の `warn!` を
/// 出し、相手の束だけを書く（panic しない）。キャラ窓の位置を記憶に書く時機は、
/// このドラッグの確定と、起動の最後に並べ終えた時点（[`crate::persist::persist_unremembered_char_positions`]）の
/// 2 つ——`on_char_drag`（ドラッグ中）・[`move_window_to`]・[`resize_window_to`]・復元時再射影は書かない。
pub fn on_char_drag_end(
    world: &mut World,
    _sender: Entity,
    entity: Entity,
    ev: &Phase<DragEndEvent>,
) -> bool {
    match ev {
        Phase::Tunnel(_) => false,
        Phase::Bubble(ev) => {
            if ev.target != entity {
                return false;
            }
            // Anchored 不在（防御）は生座標を復元する基準アンカーが無いため skip する。
            let Some(anchor) = drag_anchor(world, entity) else {
                return false;
            };
            // 最終位置の第一義は DraggingState からの生座標再導出（最終 DragEvent 欠落の穴埋め・
            // ev.position が真の最終カーソル）。ただし保存を DraggingState 依存にすると、dispatch が
            // DragEnd 前に DraggingState を落とした場合（多窓時に observed・実 flow の穴）に、連続
            // on_char_drag が既に最終位置へ動かした char の位置保存が丸ごと落ちる——一方 balloon 側は
            // char の WindowPos.position を読んで offset を保存するため、balloon-offset だけが残り
            // window が欠落する（実機の記憶の window.0 欠落／balloon-offset.0 残存）。
            // 位置の単一真実源はキャラ窓なので「ドラッグした char は必ず保存する」が
            // 要る。よって DraggingState 不在時は再導出済みの最終位置＝現 WindowPos.position（非 Free は
            // on_char_drag が振り分け口を通し済み・Free は wndproc 確定位置）へ縮退して保存する。
            let mapped = match policy_mapped_position(world, entity, anchor, ev.position) {
                Some(mapped) => mapped,
                None => {
                    let Some(pos) = world.get::<WindowPos>(entity).and_then(|wp| wp.position)
                    else {
                        warn!(
                            ?entity,
                            "DraggingState も WindowPos.position も無いため位置を保存しなかった"
                        );
                        world.remove_resource::<CharDragSession>(); // 控えを残さない
                        return false;
                    };
                    pos
                }
            };
            if !enqueue_window_set_pos(world, entity, mapped.x, mapped.y, None, None) {
                world.remove_resource::<CharDragSession>();
                return false;
            }
            // 面の move のずれは、利用者が置いた所を元の位置として 0 から。
            reset_applied(world, entity);
            // 引き金はユーザーの明示的なドラッグ＝遷移ガード適用外。
            follow_balloon(world, entity, mapped, BalloonFollowTrigger::Drag);
            // 相手の束は動かした窓の束と合わせて記憶へ 1 回で書く。
            let mut entries = finish_char_drag(
                world,
                entity,
                PointPx {
                    x: mapped.x,
                    y: mapped.y,
                },
            );

            // スコープは CharWindowMarker から逆引き。marker 不在（防御）は
            // warn して相手の束だけを書く。ドラッグ中は書かない（書く時機は doc の 2 つ）。
            match world.get::<CharWindowMarker>(entity).map(|m| m.scope) {
                Some(scope) => {
                    // 原点（下端中央）基準へ移してから保存する。左上 x のまま保存すると、
                    // サーフェス寸が変わったとき「同じ左上」が別の中央を指し、復元で
                    // キャラ・バルーンが横へずれる（実機: むらさき 382 で保存→434 で復元）。
                    // 現寸が読めないときは左上のまま（防御・従来挙動）。
                    let char_size = world
                        .get::<WindowPos>(entity)
                        .and_then(|wp| wp.size)
                        .filter(|s| s.width > 0 && s.height > 0)
                        .map(|s| SizePx {
                            w: s.width,
                            h: s.height,
                        });
                    // 形は descript の向き（次の起動はそれで読み戻す）。
                    let form = saved_form_anchor(world, entity).unwrap_or(anchor);
                    let saved = match char_size {
                        Some(size) => char_pos_to_origin_x(
                            form,
                            PointPx {
                                x: mapped.x,
                                y: mapped.y,
                            },
                            size,
                        ),
                        None => PointPx {
                            x: mapped.x,
                            y: mapped.y,
                        },
                    };
                    // 保存↔復元の座標突合に使う実機診断ログ。char_x/y は左上、
                    // saved_x は実際に永続へ書く原点（下端中央）基準の x。
                    tracing::info!(
                        target: "areka::persist::save",
                        scope,
                        char_x = mapped.x, char_y = mapped.y,
                        saved_x = saved.x, saved_y = saved.y,
                        char_w = ?char_size.map(|s| s.w),
                        ?anchor,
                        "char DragEnd 保存"
                    );
                    entries.extend(char_pos_entries(scope as u32, saved));
                }
                None => {
                    warn!(?entity, "CharWindowMarker が無いため位置を保存しなかった");
                }
            }
            match world.get::<GhostWindowMarker>(entity).map(|m| m.seat) {
                Some(seat) if !entries.is_empty() => persist_entries(world, seat, entries),
                Some(_) => {}
                None => warn!(?entity, "GhostWindowMarker が無いため位置を保存しなかった"),
            }
            false
        }
    }
}

/// 非 Free アンカーのキャラ窓の「カーソル座標→振り分け口を通した窓位置」。
/// `anchor` は呼び出し側が [`Anchored`] から読んだ現在アンカー。
///
/// 生ドラッグ座標（＝move_window=true なら wndproc が書いたであろう位置）を
/// wndproc と同じ式で復元する: `initial_window_pos + (cursor − drag_start)`。
/// 復元した生座標をカーソルの点つきのドラッグの原因で [`place_anchored`] へ通す——リサイズ
/// （[`resize_window_to`]）と同一の振り分け口を通し、座標系変換を二重化しない。お座りの窓は
/// カーソルの居るモニタに座り、離したときのモニタを控え、動かした比率を覚える。
///
/// `None` は生座標を復元できない 2 つの場合: ⑴ [`DraggingState`] 不在（実 flow では
/// dispatch が DragEvent より先に挿入するため起きない）⑵ 始めの窓位置が分からない
/// （`initial_window_pos: None`・[`CHAR_DRAG_ORIGIN_UNKNOWN_TAG`]）。どちらも `debug!` を 1 行残し、
/// `on_char_drag` は書かずに戻り（バルーンも組の相手も動かさない）、`on_char_drag_end` は
/// 今の `WindowPos.position` へ縮退して確定と保存を通す。
/// 寸法不明・snapshot 不在は辺への射影が identity へ縮退し、お座りは座らせずに記録する。
fn policy_mapped_position(
    world: &mut World,
    entity: Entity,
    anchor: Anchor,
    cursor: Point,
) -> Option<Point> {
    let Some(ds) = world.get::<DraggingState>(entity) else {
        debug!(
            ?entity,
            "DraggingState 不在のため生ドラッグ座標を復元できない（写像スキップ）"
        );
        return None;
    };
    let Some(origin) = ds.initial_window_pos else {
        debug!(
            ?entity,
            "{CHAR_DRAG_ORIGIN_UNKNOWN_TAG} ドラッグの始めの窓位置が分からないため生ドラッグ座標を復元できない（写像スキップ・窓は動かさない）"
        );
        return None;
    };
    let raw = PointPx {
        // 実カーソル・窓座標の範囲で溢れないが、極端入力でも panic しない契約
        x: (origin.0 as i32).saturating_add(cursor.x.saturating_sub(ds.drag_start_pos.x)),
        y: (origin.1 as i32).saturating_add(cursor.y.saturating_sub(ds.drag_start_pos.y)),
    };
    let size = world
        .get::<WindowPos>(entity)
        .and_then(|wp| wp.size)
        .map(|s| SizePx {
            w: s.width,
            h: s.height,
        })
        // 不在は非正寸法（＝寸法不明）として振り分け口の縮退へ委ねる
        .unwrap_or(SizePx { w: 0, h: 0 });
    let cursor = PointPx {
        x: cursor.x,
        y: cursor.y,
    };
    let mapped = place_anchored(
        world,
        entity,
        anchor,
        raw,
        size,
        PlaceCause::Drag { cursor },
    )
    .position;
    Some(Point {
        x: mapped.x,
        y: mapped.y,
    })
}

/// 随伴バルーンの**引き金**。
///
/// # なぜ「書込自身の route」では決められないのか
///
/// [`follow_balloon`] の書込は定義上つねに [`PlacementRoute::BalloonFollow`] であり、
/// その語からは「なぜバルーンが動いたのか」——ユーザーがキャラをドラッグしたのか、
/// 配置系（DPI 再射影・再スナップ等）が勝手に動かしたのか——を復元できない。しかし
/// 遷移ガードの発火可否はまさにそこで反転する（ユーザーの明示的なドラッグ以外の要因だけが対象）。ゆえに引き金は**呼出元しか知らない情報**であり、引数で配管するほか
/// ない（[`route_applies_visibility_guard`] を `BalloonFollow` に当てると常に偽＝
/// バルーンのガードが恒久的に無効になり、逆に無条件適用するとドラッグ随伴でバルーンが
/// 引き戻されて明示操作の尊重が壊れる）。
///
/// # 網羅 `match` で書く理由
///
/// [`route_applies_visibility_guard`] と同じ流儀。引き金の種類が増えたとき、既定腕が
/// あると新しい引き金が黙って片側へ倒れる。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BalloonFollowTrigger {
    /// ユーザーの明示的なドラッグ（[`on_char_drag`]／[`on_char_drag_end`]）。
    /// 引き戻しは明示操作の否定ゆえ**ガード適用外**。
    Drag,
    /// 配置系の書込（[`resize_window_to`]）に随伴した。内包する route は**キャラ窓を
    /// 動かした経路**であり、適用可否はキャラ窓と同じ表で決まる。
    Placement(PlacementRoute),
}

impl BalloonFollowTrigger {
    /// この引き金の随伴でバルーン矩形へ遷移ガードを適用するか。
    pub(super) fn applies_visibility_guard(self) -> bool {
        match self {
            BalloonFollowTrigger::Drag => false,
            BalloonFollowTrigger::Placement(route) => route_applies_visibility_guard(route),
        }
    }
}

/// 確定済みキャラ窓座標 `pos` を基準に随伴バルーンを追従させる。
///
/// [`BalloonFollow`] が無いか、利用者がそのバルーンをドラッグ中なら no-op（バルーンを据え直す
/// [`PlacementRoute::Restore`] だけは、ドラッグ中でも書く）。
/// [`on_char_drag`]／[`on_char_drag_end`]／[`resize_window_to`] の共通後段。
///
/// 経路タグは定義上つねに [`PlacementRoute::BalloonFollow`]
/// （経路語彙が関数名そのもの）ゆえ引数で受けない。呼出元がドラッグ経路
/// （route 語彙なし）であっても**随伴バルーンの書込は BalloonFollow として記録される**
/// ——バルーン消失がキャラ追従の随伴かの判別材料になる。
///
/// # 可視性の遷移ガード
///
/// offset 恒等式（`pos + offset`）が出した提案位置は、キャラ窓が可視のままでも
/// offset ぶん外側のバルーンだけを全 work area 非交差へ落とし得る——「キャラは見えて
/// いるのに会話が読めない」状態になる。よって恒等式の
/// **後**に、キャラ窓とまったく同一の純関数（`guard_visibility`）・同一の遷移規則を
/// バルーン矩形へ適用する（[`guard_balloon_position`]）。発火可否は書込自身の route では
/// なく `trigger`（随伴の引き金）が決める。
pub fn follow_balloon(
    world: &mut World,
    entity: Entity,
    pos: Point,
    trigger: BalloonFollowTrigger,
) {
    let Some(follow) = world.get::<BalloonFollow>(entity).copied() else {
        return;
    };
    if trigger != BalloonFollowTrigger::Placement(PlacementRoute::Restore)
        && balloon_dragged(world, follow.balloon)
    {
        // 拡大率が変わった後の追従の値は掴んでいる位置と合わず、随伴させるとバルーンが手から離れる。
        // 値は、次のドラッグの知らせか離したときに、窓の位置から決め直される。
        debug!(
            event = "balloon_follow_skipped",
            entity = ?follow.balloon,
            reason = "balloon_dragging",
            "ドラッグ中のバルーンはキャラクターに随伴させない"
        );
        return;
    }
    // pos は仮想スクリーン座標範囲・offset は配置時確定の有限値のため、
    // 加算が i32 を溢れることはない（溢れは入力源の異常）。
    debug_assert!(
        pos.x.checked_add(follow.offset().x).is_some()
            && pos.y.checked_add(follow.offset().y).is_some(),
        "char window position out of virtual-screen range: {pos:?} + {:?}",
        follow.offset()
    );
    let proposed = follow_proposal(world, &follow, pos);
    // 適用外の引き金では 1 bit も触らない。
    let decided = if trigger.applies_visibility_guard() {
        guard_balloon_position(world, follow.balloon, proposed)
    } else {
        proposed
    };
    enqueue_window_set_pos(
        world,
        follow.balloon,
        decided.x,
        decided.y,
        None,
        Some(PlacementRoute::BalloonFollow),
    );
}

/// 相対位置の恒等式（`balloon_pos − char_pos ≡ offset`）に面の `move` のずれを足した提案位置。
fn follow_proposal(world: &World, follow: &BalloonFollow, pos: Point) -> PointPx {
    let shift = balloon_shift(world, follow.balloon);
    PointPx {
        x: pos
            .x
            .saturating_add(follow.offset().x)
            .saturating_add(shift.x),
        y: pos
            .y
            .saturating_add(follow.offset().y)
            .saturating_add(shift.y),
    }
}

/// 随伴バルーンが提案位置から外れているときだけ、キャラ窓の今の位置で付け直す。
///
/// 大きさの変わりでキャラ窓を先に動かすと、その随伴は変わる前のバルーンの大きさで画面の内へ寄せる。
/// 縮んだ後もその位置に置いたままだと、倍率を元へ戻してもバルーンは元の位置へ戻らない。
pub fn refollow_balloon(world: &mut World, char_window: Entity, route: PlacementRoute) {
    let (Some(follow), Some(pos)) = (
        world.get::<BalloonFollow>(char_window).copied(),
        world
            .get::<WindowPos>(char_window)
            .and_then(|wp| wp.position),
    ) else {
        return;
    };
    let proposed = follow_proposal(world, &follow, pos);
    let at = world
        .get::<WindowPos>(follow.balloon)
        .and_then(|wp| wp.position);
    if at == Some(Point::new(proposed.x, proposed.y)) {
        return;
    }
    follow_balloon(
        world,
        char_window,
        pos,
        BalloonFollowTrigger::Placement(route),
    );
}

/// バルーン矩形へ可視性の遷移ガードを適用する。
///
/// キャラ窓側（[`resize_window_to`] 手順 3a／3c）と**完全に同一の規則・同一の純関数**で
/// あり、違うのは矩形の組み方だけである——バルーンには射影 T が無く、位置は offset 恒等式
/// が決める従属量ゆえ:
///
/// - **旧矩形** = 現在位置（`WindowPos.position`）× 現寸。[`follow_balloon`] は移動専用
///   （`SWP_NOSIZE`）で寸を変えないため、新旧で同じ寸を使うのが正しい。
/// - **`raw`（clamp 先の引き元）** = 提案位置そのもの。キャラ窓では「射影 T が Y に用いた
///   矩形」を貫通させる必要があるが、バルーンには射影段が無く、提案位置以外に clamp 先を
///   決める基準が存在しない（別の矩形から引き直すと `guard_visibility` の事後条件が崩れる）。
///
/// # 縮退（log-first）
///
/// - **バルーン entity 破棄済み**: 終了処理でゴースト窓が破棄された後のフレームでも随伴は
///   走り得る＝**正常終了系**ゆえ [`DESPAWNED_SKIP_TAG`] の `debug!` で打ち切り、提案位置を
///   そのまま返す（ここを `warn!` にすると良性ノイズが本物の異常を埋める）。
/// - **寸が未確定**: 矩形を組めず交差判定が成立しないため、位置には**一切手を入れず**
///   `warn!` を残す。未確定は `Option::None` **だけではない**——`WindowPos::default()` は
///   寸を `Some(SizeI { CW_USEDEFAULT, .. })`（`i32::MIN` センチネル）で持ち、素の矩形として
///   交差判定へ入れると `saturating_add` で逆転矩形になって判定が丸ごと意味を失う
///   （キャラ窓側の手順 3a と同型のガード）。
///
/// # 縮退シーム（美観配置政策の先送り）
///
/// 本ガードが持つのは「完全不可視への遷移を防ぐ安全網」までである。clamp によりバルーンが
/// キャラと部分的に重なり得ることは**許容する**（*見えない会話*より*重なった会話*を優先する）。
/// 画面端での左右反転など SSP 互換の美観配置政策はここでは扱わず、**`ClampX` の `warn!` が
/// その先送りの縮退シーム**である——「安全網が働いた＝本来なら美観政策が要る局面」を
/// 実機ログに残す。
fn guard_balloon_position(world: &World, balloon: Entity, proposed: PointPx) -> PointPx {
    if world.get_entity(balloon).is_err() {
        debug!(
            entity = ?balloon,
            "{DESPAWNED_SKIP_TAG} 随伴バルーンは既に破棄済み（despawn）→ 可視性の遷移ガードを正常系として打ち切り"
        );
        return proposed;
    }

    let window_pos = world.get::<WindowPos>(balloon);
    // 非正寸（`None` と `CW_USEDEFAULT` センチネル＝`i32::MIN` の双方）は
    // 「寸が未確定」＝矩形を組めない＝判定不能。
    let Some(size) = window_pos
        .and_then(|wp| wp.size)
        .filter(|s| s.width > 0 && s.height > 0)
        .map(|s| SizePx {
            w: s.width,
            h: s.height,
        })
    else {
        // `route` は [`evaluate_visibility_guard`] が出す同タグ行と**同じフィールド名**で
        // 載せる（実機では 3 語を接頭辞で一括 grep してから `route=` で窓種別へ振り分ける）。
        // 落とすと当該行だけが「route を持たない行」になり、振り分け規則が静かに崩れる。
        // **`proposed` の有無が本行（良性の判定不能）と装置異常（`MonitorSnapshot`
        // 不在・モニタ 0 台）を分ける唯一の判別子**であり、フィールド集合は檻
        // `balloon_undetermined_size_*`／`missing_monitor_snapshot_*` が固定している。
        warn!(
            entity = ?balloon,
            route = ?PlacementRoute::BalloonFollow,
            ?proposed,
            "{VISIBILITY_UNRESOLVED_TAG} バルーン窓の寸が未確定（窓生成前／CW_USEDEFAULT センチネル）のため可視性を判定できない → 提案位置を変更しない"
        );
        return proposed;
    };

    // 旧矩形＝**現在位置** × 現寸。位置が未確定なら旧矩形不明＝安全側 clamp。
    // 負座標は正当（左モニタは `-1920..0`）ゆえ、位置の未確定は符号ではなく
    // wintf 正典のセンチネル `CW_USEDEFAULT` そのもので判定する
    // （wintf 正典 `window_pos.rs` の `apply_window_pos_changes`／`monitor_systems.rs` の
    // `window_center` と同型——正典が見るのは `position.x` で、ここは位置の両軸を見る点だけが異なる。
    // 素通しすると `WindowPos::default()` 由来の窓が「もともと画面外に留置」と誤判定され安全側の腕が死ぬ）。
    let old_rect = window_pos
        .and_then(known_position)
        .map(|p| rect_at(PointPx { x: p.x, y: p.y }, size));

    evaluate_visibility_guard(
        balloon,
        PlacementRoute::BalloonFollow,
        world.get_resource::<MonitorSnapshot>(),
        old_rect,
        // バルーンには射影段が無く、clamp 先は提案位置からしか引けない（doc 参照）。
        proposed,
        proposed,
        size,
    )
}

/// 窓の位置。`CW_USEDEFAULT` の印（窓生成前・位置未確定）は無いのと同じに扱う。
pub(super) fn known_position(wp: &WindowPos) -> Option<Point> {
    wp.position
        .filter(|p| p.x != CW_USEDEFAULT && p.y != CW_USEDEFAULT)
}
