//! `check_script` の処理——事実を写し取り、別のスレッドで判断して答える。
//!
//! 入口は `dump_surface` の [`start`] をそのまま使う（装着の相がまだ → [`super::later`] へ預けて、装着の
//! 後のフレームで答える・スレッドを起こせなければ `error!` を残して `NG:` で答える）。UI スレッドでするのは
//! 事実の写し取り（シェルとバルーンの面の ID の集合・scope 0 の別名の表）までで、量はシェルの大きさで
//! 決まり台本の長さに依らない。読む段・`\!` の表・判断・結果の組み立ては別のスレッドで行う。
//! World は読むだけで、SHIORI・再生・表示・ファイル・ネットへ進む呼び出しを持たない。

use std::time::Instant;

use areka_mcp::tools::ReplyTo;
use areka_mcp::tools::check_script::{Args, NO_WINDOW_NOTE, render};
use areka_parsers::sakura::parse_noted;
use areka_seriko::{SkinFacts, SkinLookup};
use bevy_ecs::world::World;
use tracing::debug;

use super::check_script_impact::impact_lines;
use super::check_script_judge::diagnose;
use super::dump_surface::{Job, Step, start};
use super::resolve::ActiveGhost;
use areka_placement::seat::{GhostSeatId, in_seat_map};
use areka_placement::seat_windows::seat_windows;
use areka_placement::spawn::GhostWindows;
use areka_runtime::frame::RuntimeWiring;
use areka_runtime::skin_facts_copy;
use areka_runtime::strict_judges::ArekaStrictJudges;

const TOOL: &str = "check_script";

/// 写しまで済んだら別のスレッドで判断して答え、装着の相がまだなら `later` に預けて答える。
pub(super) fn handle(world: &mut World, ghost: &ActiveGhost, args: Args, reply: ReplyTo) {
    // 台本は写さずに 1 度だけ仕事へ移す（UI スレッドの仕事を台本の長さに依らせない）。
    let mut script = args.script;
    let seat = ghost.seat;
    start(world, TOOL, ghost, reply, move |w| {
        answer(w, seat, &mut script)
    });
}

/// 今答えられるなら `Some`。装着の相がまだなら `None`（`later` が次のフレームでもう 1 度呼ぶ）。
/// `Some` を返すのは 1 度だけなので、そこで台本を取り出す。
fn answer(world: &World, seat: GhostSeatId, script: &mut String) -> Option<Step> {
    // 表示の結線が無い＝窓の無いゴースト。surface とバルーンは診ない。
    let facts = match in_seat_map::<RuntimeWiring>(world, seat) {
        None => None,
        Some(wiring) if !wiring.attached() => return None,
        Some(wiring) => {
            let scopes = seat_windows(world, seat)
                .into_iter()
                .flat_map(GhostWindows::scopes)
                .filter_map(|s| u32::try_from(s).ok());
            Some(skin_facts_copy::copy(wiring.presenter(), scopes))
        }
    };
    Some(Step::Encode(0, job(std::mem::take(script), facts)))
}

/// 別のスレッドでする仕事（読む段・`\!` の表・判断・結果の組み立て）。どれも World に触らない。
pub(super) fn job(script: String, facts: Option<SkinFacts>) -> Job {
    Box::new(move |ui| {
        let started = Instant::now();
        let reads = parse_noted(&script);
        let judges = ArekaStrictJudges::canonical();
        let facts_ref = facts.as_ref().map(|f| f as &dyn SkinLookup);
        let list = diagnose(&script, &reads, &judges, facts_ref);
        let impacts = impact_lines(&script, &reads);
        let unchecked = facts.is_none().then_some(NO_WINDOW_NOTE);
        debug!(
            tool = TOOL,
            diagnostics = list.len(),
            script_bytes = script.len(),
            ui_us = ui.as_micros() as u64,
            worker_us = started.elapsed().as_micros() as u64,
            "[mcp] 台本を確かめた"
        );
        render(&list, &impacts, unchecked)
    })
}

#[cfg(test)]
#[path = "check_script_tests.rs"]
mod check_script_tests;
