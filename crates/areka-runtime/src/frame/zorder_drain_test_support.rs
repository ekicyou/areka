// =============================================================================
// zorder drain 相の決定論テスト用の道具立て（実機・実ディスプレイ不要）
//
// 兄弟テスト（指令の適用・台帳の射影ほか）が同じ World の組み方を使うので、道具は
// ここへ 1 つだけ置く。二重に持つと、片方だけを直したときに檻の前提が静かにずれる。
// =============================================================================

use super::*;
use areka_placement::seat_windows::SeatWindowsForTest as _;

use bevy_ecs::world::World;
use std::sync::mpsc::{Sender, channel};
use wintf::ecs::window::{ChainPlan, ZOrderChainPlan};

use areka_placement::follow::OffsetBase;
use areka_placement::resolver::{Anchor, PointPx, ScopePlacement, SizePx};
use areka_placement::source::GhostTitles;

/// 1 スコープぶんの合成配置（値は互いに重ならない程度に散らしただけで、意味を持たない）。
///
/// この相は窓を動かさないので、位置も寸法も判定に一切関与しない。
pub(crate) fn placement(scope: usize) -> ScopePlacement {
    let base = 100 * (scope as i32 + 1);
    ScopePlacement {
        scope,
        char_pos: PointPx { x: base, y: base },
        char_size: SizePx { w: 200, h: 300 },
        balloon_pos: PointPx {
            x: base + 220,
            y: base,
        },
        balloon_size: SizePx { w: 180, h: 120 },
        balloon_offset: PointPx { x: 220, y: 0 },
        balloon_offset_base: OffsetBase::unpinned(PointPx { x: 220, y: 0 }),
        balloon_limit: false,
        anchor: Anchor::Bottom,
        balloon_keyword_base: None,
    }
}

/// 指定したスコープの窓だけを持つ World を組む（`GhostWindows` は Resource として載る）。
///
/// 「まだ現れていないスコープ」はこの一覧から外すことで作る——台帳は書かれたスコープを
/// そのまま持ち続けるので、窓の有無だけが射影の入力になる。
pub(in crate::frame) fn world_with_scopes(scopes: &[usize]) -> World {
    let mut world = World::new();
    spawn_scopes(&mut world, scopes);
    world
}

/// 既存の World へスコープ一式を（作り直して）載せる。
///
/// `spawn_ghost_windows` は正本ごと差し替えるので、`scopes` は**その時点で在る窓の全体**
/// である。後から 1 スコープ増やす検証は「前の一覧＋新しいスコープ」を渡して呼ぶ。
pub(crate) fn spawn_scopes(world: &mut World, scopes: &[usize]) {
    let placements: Vec<ScopePlacement> = scopes.iter().map(|s| placement(*s)).collect();
    let titles = GhostTitles::from_scope_titles(
        scopes
            .iter()
            .map(|s| (*s, format!("scope-{s}")))
            .collect::<Vec<_>>(),
    );
    areka_placement::test_support::spawn_first_seat_windows(world, &placements, &titles);
}

/// World に載っている `GhostWindows` の写し（テストが entity を引くための読み口）。
pub(super) fn ghost_windows(world: &World) -> GhostWindows {
    world
        .get_first_seat_windows()
        .expect("GhostWindows が載っていない World で窓を引こうとした")
        .clone()
}

/// スコープのバルーン窓 entity。
pub(in crate::frame) fn balloon_of(world: &World, scope: usize) -> Entity {
    ghost_windows(world)
        .balloon_window(scope)
        .unwrap_or_else(|| panic!("scope {scope} のバルーン窓が無い"))
}

/// スコープのキャラ窓 entity。
pub(in crate::frame) fn char_of(world: &World, scope: usize) -> Entity {
    ghost_windows(world)
        .char_window(scope)
        .unwrap_or_else(|| panic!("scope {scope} のキャラ窓が無い"))
}

/// `\![set,zorder,tokens...]` 相当の指令。
pub(crate) fn set_directive(tokens: &[&str]) -> ZOrderDirective {
    ZOrderDirective::Set {
        tokens: tokens.iter().map(|t| (*t).to_string()).collect(),
    }
}

/// 送信端と受信端の対（送信端は複製できるので、複数の指令を順に流せる）。
pub(super) fn directive_channel() -> (Sender<ZOrderDirective>, Receiver<ZOrderDirective>) {
    channel()
}

/// 受け口（`ZOrderChainPlan`）そのものが World に在るか。
///
/// 「空の受け口が在る」と「受け口が無い」は判定で意味が違うので、
/// 中身とは別の読み口として潰さずに区別する。既定状態（グループ 0 本）では受け口を
/// 作らないことが「1 命令も出さない」の構造的な根拠である。
pub(super) fn receiver_exists(world: &World) -> bool {
    world.get_resource::<ZOrderChainPlan>().is_some()
}

/// 公開されている鎖の計画（受け口が無い、または既定状態へ戻された後は `None`）。
pub(super) fn chain(world: &World) -> Option<ChainPlan> {
    world.get_resource::<ZOrderChainPlan>().and_then(|plan| {
        plan.chains
            .get(&areka_placement::seat::GhostSeatId::FIRST.chain_key())
            .map(|entry| entry.plan.clone())
    })
}

/// 公開されている鎖の窓の列（手前から奥）。鎖が無ければ `None`。
pub(super) fn chain_members(world: &World) -> Option<Vec<Entity>> {
    chain(world).map(|plan| plan.members)
}

/// 公開されている鎖の繋ぎの列を `(手前, 奥)` の対で読む。鎖が無ければ `None`。
pub(super) fn chain_edges(world: &World) -> Option<Vec<(Entity, Entity)>> {
    chain(world).map(|plan| {
        plan.cross_edges
            .iter()
            .map(|edge| (edge.owned, edge.owner))
            .collect()
    })
}

/// 受け口の差分の印（`dirty`）。Resource が無いときは `None`。
pub(super) fn dirty(world: &World) -> Option<bool> {
    world.get_resource::<ZOrderChainPlan>().map(|p| p.dirty)
}

/// 受け口の印を倒す（次の巡で「立ったかどうか」を測るための下ごしらえ——本番では
/// 適用系が読んだ時点で倒す欄である）。
pub(super) fn clear_dirty(world: &mut World) {
    world
        .get_resource_mut::<ZOrderChainPlan>()
        .expect("受け口が無い World で印を倒そうとした")
        .dirty = false;
}

pub(super) use crate::frame::test_support::capture_logs;

/// 捕捉行のうち、指定した字面を含むものだけを返す。
pub(in crate::frame) fn lines_with<'a>(logs: &'a [String], needle: &str) -> Vec<&'a str> {
    logs.iter()
        .filter(|line| line.contains(needle))
        .map(String::as_str)
        .collect()
}

/// 受理・拒否の記録の出力先（実機サインオフの grep 対象と同じ 1 本）。
///
/// `[zorder-group] applied`／`rejected` は `zorder_chain_diag` から出る。タグの字面は変わらず、
/// `tracing` の出力先（module path 既定）だけが違う。サインオフの `RUST_LOG` は
/// `wintf::ecs::window::zorder_chain=debug` を含み、指定は前方一致なのでこの出力先を点灯させる
/// （判定に影響しない）。
pub(in crate::frame) const GROUP_TARGET: &str = "target=wintf::ecs::window::zorder_chain_diag";

/// 宣言した窓が不在だった記録（`[zorder-chain] absent`）の出力先。
///
/// 末尾の空白は**必須**である——`zorder_chain` は `zorder_chain_diag` の前方部分でも
/// あり、空白を落とすと [`GROUP_TARGET`] の行まで拾って照合が恒真になる。
/// 捕捉行の書式（`level= target= message= …`）が欄を空白で区切ることに依る。
pub(super) const CHAIN_TARGET: &str = "target=wintf::ecs::window::zorder_chain ";
