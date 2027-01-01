//! シェルの差し替えで、新しいシェルの `descript.txt` の見た目の値を走っている窓の部品へ
//! 入れ直す。
//!
//! 起動と同じ純関数を同じ順で通す: 配置の設定（[`build_placement_config`]）→ 作者の空間の
//! バルーンのずらしを物理 px へ換算してバルーンの `windowposition` を合流
//! （[`scale_then_merge`]・起動と同じ 1 つの関数）→ 配置の解決
//! （[`resolve_placement`]・起動と同じく全スコープを昇順で 1 度に通す＝連鎖 P2 を保つ）→
//! 利用者のドラッグの記憶を重ねる（[`apply_restored_placements`]）。
//! 結果からはスコープごとの揃え方（`Anchored`）・バルーンのずらしの基準（`BalloonFollow`）・
//! キーワードの素材（`BalloonKeywordBase`）・画面の内に保つ指定（`BalloonLimit`）と、利用者が
//! 動かした印（記憶から戻したずらしなら付け、標準なら外す）だけを取り、キャラ窓の位置は捨てる。
//!
//! [`apply_shell_descript`] が触らないもの: キャラ窓の位置（`WindowPos`）・スコープの集合（起動時の
//! [`GhostWindows`]）。揃え方が変わったときのキャラ窓の置き直しは、続けて呼ぶ
//! [`reanchor_char_windows`] が今の窓寸のまま行う（窓の大きさとスコープの集合は変えない）。
//! ファイルは読まない（新しいシェルの値・走っているバルーンの `windowposition` と作者の DPI・
//! 位置の記憶は、背景の資産づくりが読んでおいたもの）。

use areka_emo_present::presenter::NativeExtent;
use areka_sylphya::PersistKey;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use tracing::{debug, info, warn};
use wintf::ecs::{DPI, Point, SizeI, WindowPos};

use super::balloon_settled::{BalloonSettled, kept_side, record_settled};
use super::config::{Alignment, build_placement_config};
use super::diag::PlacementRoute;
use super::display_scaling::{ScopeZooms, StandardSizes, char_window_zooms, write_standard_sizes};
use super::dpi_sync::DpiSyncHold;
use super::face_windowposition::{mark_by_base, mark_user_moved};
use super::follow::{
    AnchorSource, Anchored, BalloonFollow, BalloonFollowTrigger, MonitorSnapshot, OsuwariSeat,
    attach_osuwari_unseated, begin_osuwari, end_osuwari, follow_balloon, is_sticky_child, rect_at,
    resize_window_to, sync_drag_writer, work_area_for_window,
};
use super::layout_basis::{LateExtent, layout_dpi, layout_size};
use super::measure::{MeasureScaling, scale_scope_input};
use super::osuwari_args::{OsuwariSpec, parse_descript_osuwari};
use super::persist::apply_restored_placements;
use super::reset_balloon_pos::shift_keys;
use super::reset_pos::DefaultPlacementBasis;
use super::resolver::{
    Anchor, OffsetBase, PointPx, RectPx, ScopeInput, ScopePlacement, SizePx, resolve_placement,
};
use super::script_balloon::{
    ScriptBalloonPlacement, is_script_placed, overlay_align, overlay_offset,
};
use super::seat::GhostSeatId;
use super::seat_windows::seat_state;
use super::source::DescriptSource;
use super::spawn::{BalloonKeywordBase, BalloonLimit, GhostWindowMarker, GhostWindows};
use super::waiting_balloon_ops::{
    WaitingBalloonOp, char_size_before_waiting_ops, defer_op_with, forget_basis_before_swap,
    has_waiting_ops, keep_basis_before_swap, op_waits,
};
use super::{AuthorDpi, ScopeWindowPositions, scale_then_merge, scope_scaling};

/// 走っているバルーンの配置の値（背景の資産づくりがバルーンのフォルダから読んでおいたもの）。
///
/// シェルを替えてもバルーンは替わらないが、配置の設定は新しいシェルから組み直すので、
/// 起動の準備と同じくバルーン側の値をもう一度合流させる必要がある。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BalloonPlacementInputs {
    /// バルーンの作者の DPI（`dpi`）。`windowposition` の換算の分母。
    pub author_dpi: u16,
    /// scope ごとの `windowposition`。読み込みは面 0 の値（[`super::load_scope_windowpositions`]）で、
    /// シェルの切り替えの後始末が今出している面の値へ替え、面の書き手が面ごとに替える。
    pub windowpositions: ScopeWindowPositions,
}

/// 新しいシェルの見た目の値を走っている窓の部品へ入れ直し、バルーン窓を 1 度置き直す。
///
/// - 標準の位置は [`resolve_standard_scopes`] で解き、利用者のドラッグの記憶を重ねてから入れる。
/// - 記憶から戻したずらしを使うスコープに台本の値があれば、その分（台本ありの標準 − descript だけの標準）を足す。
/// - 拡大率の処理を待つスコープは、バルーンを据える部分だけを預け、待ちの終わりに席の材料で当てる
///   （`waiting_balloon_ops`）。揃え方はその場で入れ替える。
/// - 窓の部品が揃わないスコープは `warn!`（`event = "reseed_skipped"`）を残して読み飛ばし、
///   残りのスコープは続ける（差し替えは済んでいるので、配置の値だけが古いまま残る）。
pub fn apply_shell_descript(
    world: &mut World,
    windows: &GhostWindows,
    src: &DescriptSource,
    balloon: &BalloonPlacementInputs,
    restored: &[(PersistKey, String)],
) {
    let config = build_placement_config(&src.ghost_kv, &src.shell_kv);
    let standards = resolve_standard_scopes(world, windows, src, balloon);
    let descript = resolve_script_bases(world, windows, src, balloon, &standards);
    for standard in &standards {
        let scope = standard.running.input.scope;
        let char_window = standard.running.char_window;
        if !defer_shell_balloon(world, windows, standard, src, balloon, restored) {
            forget_basis_before_swap(world, char_window);
            if !place_shell_balloon(world, standard, &descript, restored) {
                continue;
            }
        }
        write_standard_sizes(world, char_window, standard.running.balloon_window);
        // お座りを始めると窓が座る位置へ動くので、バルーンを据え直した後に当てる。
        replace_anchor(
            world,
            char_window,
            scope,
            standard.placement.anchor,
            config.scopes.get(&scope).map(|sc| &sc.alignment),
        );
    }
    // ドラッグで窓を書くのは誰かを、取り替えた向きと組から付け直す。
    sync_drag_writer(world);
}

/// 標準の位置を解けたスコープに台本が置いたものがあれば、descript の値だけの標準の位置を解く（無ければ空）。
fn resolve_script_bases(
    world: &World,
    windows: &GhostWindows,
    src: &DescriptSource,
    balloon: &BalloonPlacementInputs,
    standards: &[StandardScope],
) -> Vec<StandardScope> {
    if standards
        .iter()
        .any(|s| is_script_placed(world, s.running.char_window))
    {
        resolve_descript_scopes(world, windows, src, balloon)
    } else {
        Vec::new()
    }
}

/// 拡大率の処理を待つスコープなら、シェルの切り替えのバルーンを据える部分を預けて真を返す。
fn defer_shell_balloon(
    world: &mut World,
    windows: &GhostWindows,
    standard: &StandardScope,
    src: &DescriptSource,
    balloon: &BalloonPlacementInputs,
    restored: &[(PersistKey, String)],
) -> bool {
    let scope = standard.running.input.scope;
    let char_window = standard.running.char_window;
    let side_auto = standard.settled.by_auto;
    if !has_waiting_ops(world, char_window)
        && !op_waits(world, windows, scope, char_window, side_auto)
    {
        return false;
    }
    let Some(seat) = world.get::<GhostWindowMarker>(char_window).map(|m| m.seat) else {
        warn!(
            event = "reseed_undeferred",
            scope,
            reason = "no_seat",
            "reseed: 窓の席が分からないので、拡大率の処理を待たずにバルーンを据える"
        );
        return false;
    };
    // 席の材料は呼び手がこの後すぐ新しいシェルへ替えるが、バルーンは前の材料で据えたまま残る。
    keep_basis_before_swap(world, seat, char_window);
    let basis = seat_state::<DefaultPlacementBasis>(world, seat).map(|old| DefaultPlacementBasis {
        source: src.clone(),
        balloon: balloon.clone(),
        shiori_kv: old.shiori_kv.clone(),
    });
    let keys = shift_keys(scope);
    let op = WaitingBalloonOp::Shell {
        restored: restored
            .iter()
            .filter(|(key, _)| keys.contains(key))
            .cloned()
            .collect(),
        side_auto,
    };
    defer_op_with(world, seat, scope, char_window, op, basis);
    true
}

/// 預けたシェルの切り替えを当てる。席の材料と今の窓の状態で標準の位置を解き、`scope` のバルーンを据える。
///
/// 標準の位置の材料（`StandardSizes`）には触らない（預けたときに済んでいる）。
pub(crate) fn place_waited_shell_balloon(
    world: &mut World,
    seat: GhostSeatId,
    windows: &GhostWindows,
    scope: usize,
    restored: &[(PersistKey, String)],
) {
    let Some(DefaultPlacementBasis {
        source, balloon, ..
    }) = seat_state(world, seat).cloned()
    else {
        warn!(
            event = "reseed_skipped",
            scope,
            reason = "no_default_basis",
            "reseed: 標準の位置の材料が無いので、預けたシェルの切り替えでバルーンを据えない"
        );
        return;
    };
    // 解けなかった理由は resolve_standard_scopes が warn で残している。
    let standards = resolve_standard_scopes(world, windows, &source, &balloon);
    if let Some(standard) = standards.iter().find(|s| s.running.input.scope == scope) {
        let descript = resolve_script_bases(world, windows, &source, &balloon, &standards);
        place_shell_balloon(world, standard, &descript, restored);
    }
}

/// 新しいシェルの標準に記憶のずらしを重ねてバルーンを据える。据えたら真。
///
/// 標準の位置の材料（`StandardSizes`）は書かない。
fn place_shell_balloon(
    world: &mut World,
    standard: &StandardScope,
    descript: &[StandardScope],
    restored: &[(PersistKey, String)],
) -> bool {
    let StandardScope {
        running,
        placement,
        settled,
    } = standard;
    let scope = running.input.scope;
    let snapshot = monitor_snapshot(world);
    // 1 件を入れて 1 件を返す（`apply_restored_placements` の事後条件）。破れたら黙って進めない。
    let Some(mut p) = apply_restored_placements(vec![*placement], restored, &snapshot).pop() else {
        warn!(
            event = "reseed_skipped",
            scope,
            reason = "restore_empty",
            "reseed: 記憶の重ね合わせが空を返した（見た目の値を入れ直さない）"
        );
        return false;
    };
    // 記憶は「descript の標準＋利用者のずらし」なので、台本の値の分を足して新しいシェルの台本の基準点に乗せる。
    // 台本の分は今の描く倍率の px なので、覚えた％の基準には足さず、足した今のずれを新しい基準にする。
    let mut reshifted = false;
    if p.balloon_offset_base.dpi.is_none() && is_script_placed(world, running.char_window) {
        match descript.iter().find(|d| d.placement.scope == scope) {
            Some(d) => {
                let share = PointPx {
                    x: placement
                        .balloon_offset
                        .x
                        .saturating_sub(d.placement.balloon_offset.x),
                    y: placement
                        .balloon_offset
                        .y
                        .saturating_sub(d.placement.balloon_offset.y),
                };
                let shift = |v: PointPx| PointPx {
                    x: v.x.saturating_add(share.x),
                    y: v.y.saturating_add(share.y),
                };
                p.balloon_offset = shift(p.balloon_offset);
                p.balloon_pos = shift(p.balloon_pos);
                p.balloon_offset_base = OffsetBase {
                    offset: p.balloon_offset,
                    dpi: Some(running.dpi),
                    zoom: running.zooms.shell,
                };
                reshifted = true;
            }
            None => warn!(
                event = "reseed_script_share_unresolved",
                scope, "reseed: 台本の値の分を解けないので記憶のずらしをそのまま使う"
            ),
        }
    }

    install_balloon(world, running, &p, *settled, PlacementRoute::Restore);
    if reshifted {
        // 基準に DPI が付くと据え直しが印を外すので付け直す。
        mark_user_moved(world, running.char_window);
    }
    true
}

/// バルーンを標準の部品で据え直す 5 手（`BalloonFollow` を入れる → `BalloonKeywordBase` を
/// 入れるか外す → 利用者が動かした印を外す（記憶のずらしなら付ける・[`mark_by_base`]） →
/// バルーン窓の `BalloonLimit` を `placement.balloon_limit` で入れ直す →
/// [`follow_balloon`] で置き直す）。`BalloonLimit` は置き直しの書き込みの関門が読むので、
/// 置き直しより先に入れる。標準の位置の材料（`StandardSizes`）は書かない。
///
/// 追従は基準（`balloon_offset_base`）と今のずれ（`balloon_offset`）の 2 つから作る。
/// `placement` の元の標準が居た側 `settled` を控える。`route` は置き直しに可視性の遷移ガードを掛けるかを決める。
pub(crate) fn install_balloon(
    world: &mut World,
    running: &RunningScope,
    placement: &ScopePlacement,
    settled: BalloonSettled,
    route: PlacementRoute,
) {
    let c = running.char_window;
    record_settled(world, c, settled);
    let base = placement.balloon_offset_base;
    world.entity_mut(c).insert(BalloonFollow::placed(
        running.balloon_window,
        base,
        placement.balloon_offset,
    ));
    match placement.balloon_keyword_base {
        Some((mode, adjust)) => {
            let late = [c, running.balloon_window]
                .into_iter()
                .any(|window| world.entity(window).contains::<LateExtent>());
            world
                .entity_mut(c)
                .insert(BalloonKeywordBase { mode, adjust, late });
        }
        None => {
            world.entity_mut(c).remove::<BalloonKeywordBase>();
        }
    }
    mark_by_base(world, c, base);
    world
        .entity_mut(running.balloon_window)
        .insert(BalloonLimit(placement.balloon_limit));
    follow_balloon(
        world,
        c,
        running.char_pos,
        BalloonFollowTrigger::Placement(route),
    );
}

/// 吸着の向きの出どころを新しいシェルの向きにする。台本の辺と free は残し、お座りは出どころによらず止めて
/// descript に従う。descript がお座りなら新しいオプションで始め直す。向きが変われば `alignment_changed` を記録する。
fn replace_anchor(
    world: &mut World,
    c: Entity,
    scope: usize,
    descript: Anchor,
    alignment: Option<&Alignment>,
) {
    let by_script = world.get::<AnchorSource>(c).is_some_and(|s| s.by_script);
    let from = world.get::<Anchored>(c).map(|a| a.0);
    match from {
        Some(Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right | Anchor::Free)
            if by_script =>
        {
            world.entity_mut(c).insert(AnchorSource {
                descript,
                by_script,
            });
            return;
        }
        Some(
            Anchor::Top
            | Anchor::Bottom
            | Anchor::Left
            | Anchor::Right
            | Anchor::Free
            | Anchor::Osuwari,
        )
        | None => {}
    }
    match descript {
        Anchor::Osuwari => {
            restart_descript_osuwari(world, c, scope, alignment);
            return;
        }
        Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right | Anchor::Free => {}
    }
    match from {
        Some(Anchor::Osuwari) => end_osuwari(world, c, descript, false),
        Some(Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right | Anchor::Free) | None => {
        }
    }
    world.entity_mut(c).insert((
        Anchored(descript),
        AnchorSource {
            descript,
            by_script: false,
        },
    ));
    if let Some(from) = from
        && from != descript
    {
        info!(
            event = "alignment_changed",
            scope,
            from = ?from,
            to = ?descript,
            source = "shell_switch",
            "吸着の向きを変えた"
        );
    }
}

/// 新しい descript のお座りのオプションを読んで descript の出どころで始め直す。走っているお座りは先に止めて、直前に座れた窓を忘れる。
/// 組の子には状態の部品だけを付けて座らせない。
fn restart_descript_osuwari(
    world: &mut World,
    c: Entity,
    scope: usize,
    alignment: Option<&Alignment>,
) {
    let (Some(seat), Ok(scope_no)) = (
        world.get::<GhostWindowMarker>(c).map(|m| m.seat),
        u32::try_from(scope),
    ) else {
        warn!(
            event = "reseed_skipped",
            scope,
            reason = "no_seat",
            "reseed: 窓の席が分からないので descript のお座りを始めない"
        );
        return;
    };
    let (spec, notes) = match alignment {
        Some(Alignment::Osuwari(raw)) => parse_descript_osuwari(raw),
        Some(Alignment::Bottom | Alignment::Free | Alignment::Seam(_)) | None => {
            warn!(
                event = "reseed_osuwari_value_missing",
                scope, "reseed: descript のお座りの値が無いので既定のオプションで始める"
            );
            (OsuwariSpec::default(), Vec::new())
        }
    };
    if world.get::<OsuwariSeat>(c).is_some() {
        end_osuwari(world, c, Anchor::Osuwari, false);
    }
    if is_sticky_child(world, seat, scope_no) {
        attach_osuwari_unseated(world, seat, scope_no, c, spec, &notes);
    } else {
        begin_osuwari(world, seat, scope_no, c, spec, false, &notes);
    }
}

/// [`resolve_standard_scopes`] の 1 スコープぶんの結果（記憶は重ねていない標準の位置）。
pub(crate) struct StandardScope {
    pub running: RunningScope,
    pub placement: ScopePlacement,
    /// この標準がバルーンを出す側。
    pub settled: BalloonSettled,
}

/// 台本の値を重ねて標準の位置を解く。
///
/// 走っているスコープごとに、その窓の反映ずみの拡大率で作者の空間のずらしを換算し、バルーンの
/// `windowposition` を合流し、全スコープを昇順で 1 度に解いて自分の要素を取る（記憶は重ねない）。
///
/// - 新しい設定に在って走っている窓に無いスコープは `debug!` で読み飛ばす（窓を作らない）。
/// - 窓の部品が揃わないスコープ・解決が空のスコープは `warn!`（`event = "reseed_skipped"`）を
///   残して結果から外す。
pub(crate) fn resolve_standard_scopes(
    world: &World,
    windows: &GhostWindows,
    src: &DescriptSource,
    balloon: &BalloonPlacementInputs,
) -> Vec<StandardScope> {
    resolve_scopes(
        world,
        windows,
        src,
        balloon,
        Layer::Script,
        SizeSource::Window,
        SideRule::Keep,
    )
}

/// descript の値だけで標準の位置を解く（台本の値を重ねない）。
pub(crate) fn resolve_descript_scopes(
    world: &World,
    windows: &GhostWindows,
    src: &DescriptSource,
    balloon: &BalloonPlacementInputs,
) -> Vec<StandardScope> {
    resolve_scopes(
        world,
        windows,
        src,
        balloon,
        Layer::DescriptOnly,
        SizeSource::Window,
        SideRule::Keep,
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Layer {
    Script,
    DescriptOnly,
}

/// 標準の位置を解くときの窓の大きさの出どころ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SizeSource {
    /// 窓の今の大きさ（後から届く大きさの控えがあれば、その大きさ）。
    Window,
    /// `Window` と同じ大きさで、1 つのスコープのバルーンだけ与えた大きさにする。
    Balloon(usize, SizeI),
    /// 標準の位置を解いたときの元の大きさ（`StandardSizes`）× 今の描く倍率。
    Standard,
}

/// バルーンの左右が自動で決まるときの側の決め方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SideRule {
    /// 利用者が動かしたバルーンは、置いた側の控えを保つ。ほかは決め直す。
    Keep,
    /// 控えがあっても決め直す。
    Decide,
}

/// 標準の位置を `layer` で、大きさを `sizes` から、側を `side` の決め方で解く。
pub(crate) fn resolve_scopes(
    world: &World,
    windows: &GhostWindows,
    src: &DescriptSource,
    balloon: &BalloonPlacementInputs,
    layer: Layer,
    sizes: SizeSource,
    side: SideRule,
) -> Vec<StandardScope> {
    let mut cfg = build_placement_config(&src.ghost_kv, &src.shell_kv);
    for &scope in cfg.scopes.keys() {
        if windows.char_window(scope).is_none() {
            debug!(
                event = "reseed_scope_not_running",
                scope, "reseed: 新しいシェルの設定に在るが走っている窓に無いスコープを読み飛ばす"
            );
        }
    }
    let snapshot = monitor_snapshot(world);
    let shell_author_dpi = src.shell_author_dpi();

    // 1 周目: 窓の部品を集め、スコープごとの構成へその窓の DPI で換算と合流を 1 度ずつ当てる
    // （拡大率は窓ごと・軸ごと＝シェル／バルーン。他のスコープへ漏らさない）。
    let mut running_scopes = Vec::new();
    for scope in windows.scopes() {
        let mut running = match running_scope(world, windows, scope) {
            Ok(running) => running,
            Err(reason) => {
                warn!(
                    event = "reseed_skipped",
                    scope,
                    reason,
                    "reseed: 窓の部品が揃わないので見た目の値を入れ直さない（古い値のまま）"
                );
                continue;
            }
        };
        // 窓の DPI は 0 を弾いてある。順序（シェル軸の換算 → 合流）は起動の準備と同じ関数が持つ。
        let author = AuthorDpi {
            shell: shell_author_dpi,
            balloon: balloon.author_dpi,
        };
        let scaling = scope_scaling(u32::from(running.dpi.dpi_x), author, running.zooms);
        match sizes {
            SizeSource::Window => {}
            SizeSource::Balloon(s, size) => {
                if s == scope {
                    running.input.balloon_size = SizePx {
                        w: size.width,
                        h: size.height,
                    };
                }
            }
            SizeSource::Standard => match standard_input(world, &running, &scaling) {
                Ok(input) => {
                    running.input = input;
                    running.shown_char_size = input.char_size;
                }
                Err(reason) => {
                    warn!(
                        event = "reseed_skipped",
                        scope,
                        reason,
                        "reseed: 標準の位置の材料から大きさを出せないので見た目の値を入れ直さない（古い値のまま）"
                    );
                    continue;
                }
            },
        }
        // 新しい設定に無い走っているスコープは、解決が使うのと同じ既定の構成を置いて合流先にする
        // （起動では設定の全スコープに窓があるので、合流先が無いことは起きない）。
        let script = world
            .get::<ScriptBalloonPlacement>(running.char_window)
            .filter(|_| layer == Layer::Script);
        let sc = cfg.scopes.entry(scope).or_default();
        if let Some(offset) = script.and_then(|s| s.offset.as_ref()) {
            overlay_offset(sc, offset);
        }
        scale_then_merge(&mut cfg, &balloon.windowpositions, &[scope], &|_| scaling);
        if let Some(align) = script.and_then(|s| s.align.as_ref())
            && let Some(sc) = cfg.scopes.get_mut(&scope)
        {
            overlay_align(sc, align);
        }
        if side == SideRule::Keep
            && let Some(sc) = cfg.scopes.get_mut(&scope)
        {
            sc.balloon_kept_side = kept_side(world, running.char_window);
        }
        running_scopes.push(running);
    }
    // 解決は起動と同じく全スコープを昇順に並べて 1 度に通す——スコープ 1 以降の仮の X は前の
    // スコープの X に連なり（P2）、`balloon.alignment,none` の側はその仮の X の中心で決まる（P5）。
    let shown: Vec<ScopeInput> = running_scopes
        .iter()
        .map(|r| ScopeInput {
            char_size: r.shown_char_size,
            ..r.input
        })
        .collect();

    // 2 周目: スコープごとにその窓の作業領域と DPI で解き、自分の要素だけを取る。同じ作業領域と
    // DPI と大きさの窓は 1 度だけ解く（解き直すと、解決の中の知らない値の警告が窓の数だけ重なる）。
    // 預けた操作の分だけ前の面へ直した幅は、そのスコープ自身を解くときだけ使う。ほかのスコープの側は、
    // 今の幅で決めないと、列を当てた後も前の幅で決めた側に残る。
    let mut solved: Vec<(RectPx, DPI, Vec<ScopeInput>, Vec<ScopePlacement>)> = Vec::new();
    let mut resolved = Vec::new();
    for (index, running) in running_scopes.into_iter().enumerate() {
        let mut inputs = shown.clone();
        inputs[index] = running.input;
        let scope = running.input.scope;
        // 引けなければ窓の矩形で代える（架空の矩形は作らない）。
        let work_area = work_area_for_window(&snapshot, running.char_rect).unwrap_or_else(|| {
            warn!(
                event = "reseed_work_area_missing",
                scope, "reseed: 窓の作業領域を引けない（窓の矩形で代える）"
            );
            running.char_rect
        });
        let at = solved
            .iter()
            .position(|(wa, dpi, sizes, _)| {
                *wa == work_area && *dpi == running.dpi && *sizes == inputs
            })
            .unwrap_or_else(|| {
                let out = resolve_placement(&cfg, work_area, &inputs, running.dpi);
                solved.push((work_area, running.dpi, inputs, out));
                solved.len() - 1
            });
        // 自分の要素はちょうど 1 件（resolver・merge の事後条件）。破れたら黙って進めない。
        let Some(mut placement) = solved[at].3.iter().rfind(|p| p.scope == scope).copied() else {
            warn!(
                event = "reseed_skipped",
                scope,
                reason = "resolve_empty",
                "reseed: 配置の解決が空を返した（見た目の値を入れ直さない）"
            );
            continue;
        };
        placement.balloon_offset_base =
            placement.balloon_offset_base.with_zoom(running.zooms.shell);
        let settled = cfg
            .scopes
            .get(&scope)
            .map(|sc| BalloonSettled::of(sc, &placement, work_area))
            .unwrap_or_default();
        resolved.push(StandardScope {
            running,
            placement,
            settled,
        });
    }
    resolved
}

/// 作業領域の写し（無ければ空＝窓の矩形で代える側へ落ちる）。
fn monitor_snapshot(world: &World) -> MonitorSnapshot {
    world
        .get_resource::<MonitorSnapshot>()
        .cloned()
        .unwrap_or(MonitorSnapshot {
            work_areas: Vec::new(),
        })
}

/// 入れ直した揃え方（`Anchored`）でキャラ窓を今の窓寸のまま置き直す。
/// [`apply_shell_descript`] の後に呼ぶ。
///
/// 後段の再スナップは窓寸が変わらないと置き直さないので、揃え方だけが変わった差し替え
/// （bottom → top など）はここで直す。揃え方も窓寸も同じなら [`resize_window_to`] がべき等に
/// 読み飛ばす。窓寸の読めない窓は `warn!`（`event = "reseed_skipped"`）を残して読み飛ばす。
///
/// 整合待ちの札（[`DpiSyncHold`]）のある窓は置き直さず `debug!`（`event = "reseed_held"`・scope）を
/// 残す——札は古い作業領域で射影した位置を書かないためにあり、札が外れるフレームの拡大率の相が
/// 入れ直した揃え方で置く（`PlacementRoute::AnchorChange` は見送りが覆う経路のまま）。
pub fn reanchor_char_windows(world: &mut World, windows: &GhostWindows) {
    for scope in windows.scopes() {
        if let Some(char_window) = windows.char_window(scope)
            && world.get::<DpiSyncHold>(char_window).is_some()
        {
            debug!(
                event = "reseed_held",
                scope,
                "reseed: 整合待ちの札のある窓は置き直さない（札が外れるフレームに新しい揃え方で置く）"
            );
            continue;
        }
        let size = windows
            .char_window(scope)
            .and_then(|c| Some((c, world.get::<WindowPos>(c)?.size?)));
        let Some((char_window, size)) = size else {
            warn!(
                event = "reseed_skipped",
                scope,
                reason = "char_size_unknown",
                "reseed: キャラ窓の窓寸が読めないので新しい揃え方で置き直さない"
            );
            continue;
        };
        resize_window_to(
            world,
            char_window,
            SizePx {
                w: size.width,
                h: size.height,
            },
            PlacementRoute::AnchorChange,
        );
    }
}

/// 走っている 1 スコープの窓から読んだ解決の入力。
///
/// `dpi` と `input` は反映ずみの拡大率と後から届く大きさ、`char_rect` は窓の今の矩形
/// （窓が今どの作業領域に居るかを引くため）。
pub(crate) struct RunningScope {
    pub char_window: Entity,
    pub balloon_window: Entity,
    pub char_pos: Point,
    pub char_rect: RectPx,
    pub input: ScopeInput,
    /// ほかのスコープを解くときのキャラクターの大きさ（預けた操作があっても、今の面の大きさ）。
    pub shown_char_size: SizePx,
    pub dpi: DPI,
    pub zooms: ScopeZooms,
}

/// 標準の位置の材料（`StandardSizes`）を今の描く倍率で掛けた解決の入力。
fn standard_input(
    world: &World,
    running: &RunningScope,
    scaling: &MeasureScaling,
) -> Result<ScopeInput, &'static str> {
    let sizes = world
        .get::<StandardSizes>(running.char_window)
        .ok_or("no_standard_sizes")?;
    let px = |e: NativeExtent| SizePx {
        w: i32::try_from(e.w).unwrap_or(i32::MAX),
        h: i32::try_from(e.h).unwrap_or(i32::MAX),
    };
    let native = ScopeInput {
        scope: running.input.scope,
        char_size: px(sizes.char),
        balloon_size: px(sizes.balloon),
    };
    scale_scope_input(native, scaling).map_err(|_| "standard_size_unscalable")
}

/// スコープの窓の部品を読む。揃わなければその理由を返す。
fn running_scope(
    world: &World,
    windows: &GhostWindows,
    scope: usize,
) -> Result<RunningScope, &'static str> {
    let char_window = windows.char_window(scope).ok_or("no_char_window")?;
    let balloon_window = windows.balloon_window(scope).ok_or("no_balloon_window")?;
    let char_wp = world
        .get::<WindowPos>(char_window)
        .ok_or("char_window_gone")?;
    let char_pos = char_wp.position.ok_or("char_position_unknown")?;
    let char_size = char_wp.size.ok_or("char_size_unknown")?;
    world
        .get::<WindowPos>(balloon_window)
        .ok_or("balloon_window_gone")?;
    let balloon_size = layout_size(world, balloon_window).ok_or("balloon_size_unknown")?;
    let dpi = layout_dpi(world, char_window).ok_or("char_dpi_unknown")?;
    if dpi.dpi_x == 0 {
        return Err("char_dpi_zero");
    }
    world
        .get::<BalloonFollow>(char_window)
        .ok_or("no_balloon_follow")?;
    let shown_char_size = layout_size(world, char_window).ok_or("char_size_unknown")?;
    let layout_char_size = char_size_before_waiting_ops(world, char_window, shown_char_size);
    let px = |size: SizeI| SizePx {
        w: size.width,
        h: size.height,
    };
    Ok(RunningScope {
        char_window,
        balloon_window,
        char_pos,
        char_rect: rect_at(
            PointPx {
                x: char_pos.x,
                y: char_pos.y,
            },
            px(char_size),
        ),
        input: ScopeInput {
            scope,
            char_size: px(layout_char_size),
            balloon_size: px(balloon_size),
        },
        shown_char_size: px(shown_char_size),
        dpi,
        zooms: char_window_zooms(world, char_window),
    })
}

/// `areka-session` のテストも使う補助。
#[cfg(any(test, feature = "test-support"))]
#[path = "reseed_test_support.rs"]
pub mod test_support;
#[cfg(test)]
#[path = "reseed_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "reseed_zoom_tests.rs"]
mod zoom_tests;
